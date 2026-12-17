//! The bar's app model: an immutable snapshot plus pinned-first ordering.
//!
//! The view never enumerates a window or reads a file. It reads the last good
//! roster, uploads each program icon once and draws the deterministic order the
//! model returns: pinned apps first, then running apps in snapshot order.

use std::sync::Arc;
use std::sync::mpsc::Sender;

use openotch_platform::audio::{AudioCommand, AudioSnapshot};
use openotch_platform::bluetooth::{BluetoothCommand, BluetoothSnapshot};
use openotch_platform::brightness::{BrightnessCommand, BrightnessSnapshot};
use openotch_platform::media::{Artwork, MediaCommand, MediaSnapshot};
use openotch_platform::network::{EthernetState, NetworkCommand, NetworkSnapshot};
use openotch_platform::notifications::{
    NotificationAccess, NotificationCommand, NotificationSnapshot,
};
use openotch_platform::power::PowerAction;
use openotch_platform::radios::{RadioCommand, RadioSnapshot};
use openotch_platform::recent::{RecentEntry, RecentSnapshot};
use openotch_platform::taskbar::{
    AppId, AppsEvent, AppsSnapshot, CatalogEntry, CatalogSnapshot, IconImage,
};
use openotch_platform::wifi::{WifiCommand, WifiNetwork, WifiSnapshot};
use openotch_ui::rune::Pixels;

use crate::system::{SystemState, format_battery_status};

mod bluetooth;
mod fixtures;

pub use bluetooth::{
    BLUETOOTH_DEVICE_MAX_CHARS, BLUETOOTH_TILE_MAX_CHARS, bluetooth_battery_label,
    bluetooth_device_accessible_label, bluetooth_device_battery_label, bluetooth_device_label,
    bluetooth_device_state_label,
};

/// Longest roster whose program icons are uploaded once. The platform caps the
/// roster at 48, and every one of those apps can appear in Start or the
/// overflow panel, so the whole roster keeps its extracted artwork.
pub const MAX_BAR_ICONS: usize = 48;
/// Longest catalog prefix whose icons are uploaded on the UI thread.
pub const MAX_BAR_CATALOG_ICONS: usize = 64;
/// Longest recent-file list whose icons are uploaded on the UI thread.
pub const MAX_BAR_RECENT_ICONS: usize = 8;
/// How long an installed app counts as new for the Start chip, in seconds.
pub const NEW_APP_WINDOW_SECS: u64 = 7 * 86_400;
/// Longest side of an album-art upload accepted from the media snapshot.
///
/// The platform decoder already bounds thumbnails to 384 pt; the shell repeats
/// the bound before allocating a pixel handle so a malformed snapshot cannot
/// claim an unbounded buffer.
pub const MAX_MEDIA_ART_SIDE: u32 = 384;

/// Whether an app installed at `installed_at` still carries the New chip.
///
/// A zero install time (packaged apps and unknown times) is never new; a
/// future timestamp relative to `now` counts as new because it is inside the
/// seven-day window. The boundary is strict: exactly seven days is not new.
#[must_use]
pub fn is_new_app(installed_at: u64, now: u64) -> bool {
    installed_at != 0 && now.saturating_sub(installed_at) < NEW_APP_WINDOW_SECS
}

/// The bar's view state for the app worker.
#[derive(Clone, Default)]
pub struct BarApps {
    /// The most recent roster.
    pub snapshot: AppsSnapshot,
    /// Whether this showing has already asked the worker for a refresh.
    pub requested: bool,
    /// The last failure, kept over the last good roster.
    pub error: Option<String>,
    /// Uploaded icons, aligned with the first [`MAX_BAR_ICONS`] snapshot entries.
    icons: Vec<Option<Pixels>>,
    /// The dock's own pinned ids, persisted by the caller. A pinned app keeps
    /// its flag across a snapshot that only knows running windows.
    local_pins: Vec<AppId>,
    /// The manual drag order. Empty means the pinned-first stable order;
    /// after one drag the full order is explicit.
    manual: Vec<AppId>,
    /// First-seen app order, kept across snapshots. A foreground change never
    /// moves an app: pinned apps stay in their pinned order and running apps in
    /// the order they first appeared.
    stable: Vec<AppId>,
}

impl BarApps {
    /// The roster filtered to one display, with the same pinned-first rules.
    ///
    /// A pinned app appears on every display. A running app appears only where
    /// it owns a window; its window list is narrowed to that display so a press
    /// activates a window on the bar's own monitor. An empty `monitor_name`
    /// keeps the whole fixture, which is what the headless scenes use.
    #[must_use]
    pub fn filtered(&self, monitor_name: &str) -> Self {
        let mut filtered = self.clone();
        filtered.apply(self.filtered_snapshot(monitor_name));
        filtered
    }

    /// The snapshot form of [`Self::filtered`], for a fan-out worker that must
    /// upload the icons later on the UI thread.
    #[must_use]
    pub fn filtered_snapshot(&self, monitor_name: &str) -> AppsSnapshot {
        filter_snapshot(&self.snapshot, monitor_name)
    }

    /// Replace the roster and upload its icons once on the UI thread.
    ///
    /// The dock's own pin list is applied first, so a pinned app keeps its flag
    /// even though the Windows port does not report pins.
    pub fn apply(&mut self, mut snapshot: AppsSnapshot) {
        for app in &mut snapshot.apps {
            if self.local_pins.iter().any(|id| id == &app.id) {
                app.pinned = true;
            }
        }
        self.error = snapshot.unavailable.clone();
        self.icons = snapshot
            .apps
            .iter()
            .take(MAX_BAR_ICONS)
            .map(|app| app.icon.as_ref().and_then(upload))
            .collect();
        self.remember_order(&snapshot);
        self.snapshot = snapshot;
    }

    /// Keep the first-seen order across a new snapshot: known apps keep their
    /// place and an app that just appeared goes to the end. This is what makes
    /// a click a foreground change instead of a reorder.
    fn remember_order(&mut self, snapshot: &AppsSnapshot) {
        self.stable
            .retain(|id| snapshot.apps.iter().any(|app| &app.id == id));
        for app in &snapshot.apps {
            if !self.stable.iter().any(|id| id == &app.id) {
                self.stable.push(app.id.clone());
            }
        }
    }

    /// Mark one app as the foreground app without touching the order.
    pub fn set_foreground(&mut self, id: &AppId) {
        for app in &mut self.snapshot.apps {
            app.foreground = &app.id == id;
        }
    }

    /// Whether the dock's own list pins this app.
    #[must_use]
    pub fn is_pinned(&self, id: &AppId) -> bool {
        self.local_pins.iter().any(|pin| pin == id)
    }

    /// Pin or unpin one app on the dock's own list, returning the new state.
    ///
    /// The snapshot entry is updated in place so the visible order changes on
    /// the same frame; the local list survives every later snapshot.
    pub fn toggle_pin(&mut self, id: &AppId) -> bool {
        let pinned = if let Some(position) = self.local_pins.iter().position(|pin| pin == id) {
            self.local_pins.remove(position);
            false
        } else {
            self.local_pins.push(id.clone());
            true
        };
        if let Some(app) = self.snapshot.apps.iter_mut().find(|app| &app.id == id) {
            app.pinned = pinned;
        }
        pinned
    }

    /// Replace the dock's own pin list from persisted settings.
    ///
    /// The list is sanitized first, then rebuilt as [`AppId`] values and
    /// re-applied to the current snapshot so pinned flags match the saved list
    /// without waiting for a new two-phase roster.
    pub fn set_pins(&mut self, pins: &[String]) {
        let sanitized = crate::config::sanitize_taskbar_pins(pins);
        self.local_pins = sanitized.into_iter().map(AppId::new).collect();
        for app in &mut self.snapshot.apps {
            app.pinned = self.local_pins.iter().any(|id| id == &app.id);
        }
    }

    /// The dock's own pinned ids, in pin order, for persistence.
    #[must_use]
    pub fn pin_ids(&self) -> Vec<String> {
        self.local_pins
            .iter()
            .map(|id| id.as_str().to_owned())
            .collect()
    }

    /// Move the app at `from` in the visible order to `to`, clamping both.
    ///
    /// The manual order is the full ordered id list after the move, so a later
    /// snapshot keeps every app in the user's order.
    pub fn reorder(&mut self, from: usize, to: usize) {
        let mut order = self.ordered_ids();
        if order.is_empty() || from >= order.len() {
            return;
        }
        let id = order.remove(from);
        let target = to.min(order.len());
        order.insert(target, id);
        self.manual = order;
    }

    /// The apps pinned in Start, in their stable order.
    #[must_use]
    pub fn pinned_indices(&self) -> Vec<usize> {
        self.ordered()
            .into_iter()
            .filter(|&index| self.snapshot.apps[index].pinned)
            .collect()
    }

    /// The running, unpinned apps in their stable order, for Start's recents.
    #[must_use]
    pub fn recent_indices(&self) -> Vec<usize> {
        self.ordered()
            .into_iter()
            .filter(|&index| {
                let app = &self.snapshot.apps[index];
                app.running && !app.pinned
            })
            .collect()
    }

    /// The visible order as app ids, pinned first unless a manual order exists.
    #[must_use]
    pub fn ordered_ids(&self) -> Vec<AppId> {
        self.ordered()
            .into_iter()
            .filter_map(|index| self.snapshot.apps.get(index).map(|app| app.id.clone()))
            .collect()
    }

    /// The ordered snapshot indices whose name contains `query`, ignoring case.
    ///
    /// An empty query returns the whole order, so the Start panel shows every
    /// app and the search panel shows the same list before any typed text.
    #[must_use]
    pub fn search(&self, query: &str) -> Vec<usize> {
        let needle = query.trim().to_lowercase();
        self.ordered()
            .into_iter()
            .filter(|&index| {
                self.snapshot.apps.get(index).is_some_and(|app| {
                    needle.is_empty() || app.name.to_lowercase().contains(&needle)
                })
            })
            .collect()
    }

    /// The ordered position of one app id, if the roster still holds it.
    #[must_use]
    pub fn position_of(&self, id: &AppId) -> Option<usize> {
        self.ordered_ids()
            .iter()
            .position(|candidate| candidate == id)
    }

    /// Apply one worker event. A failure keeps the last good roster visible.
    pub fn apply_event(&mut self, event: AppsEvent) {
        match event {
            AppsEvent::Snapshot(snapshot) => self.apply(snapshot),
            AppsEvent::Activated(_) => self.error = None,
            AppsEvent::Failed(reason) => {
                let _ = self.set_unavailable(reason);
            }
        }
    }

    /// Record a failure under the last good roster; returns whether the visible
    /// reason changed.
    pub fn set_unavailable(&mut self, reason: impl Into<String>) -> bool {
        let reason = reason.into();
        if self.error.as_deref() == Some(reason.as_str()) {
            return false;
        }
        self.error = Some(reason.clone());
        self.snapshot.unavailable = Some(reason);
        true
    }

    /// The uploaded icon for the app at snapshot `index`.
    #[must_use]
    pub fn icon(&self, index: usize) -> Option<&Pixels> {
        self.icons.get(index).and_then(Option::as_ref)
    }

    /// Snapshot indices in draw order: pinned apps first, then running apps.
    ///
    /// Without a manual drag order, each group keeps the first-seen stable
    /// order, so activating an app changes only its foreground flag. The
    /// snapshot's own z-order is deliberately not used: Windows reports the
    /// foreground window first, and following that would reorder the dock on
    /// every click.
    #[must_use]
    pub fn ordered(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.snapshot.apps.len()).collect();
        if !self.manual.is_empty() {
            order.sort_by_key(|&index| {
                let id = &self.snapshot.apps[index].id;
                self.manual
                    .iter()
                    .position(|pinned| pinned == id)
                    .unwrap_or(usize::MAX)
            });
            return order;
        }
        order.sort_by_key(|&index| {
            let app = &self.snapshot.apps[index];
            let rank = self
                .stable
                .iter()
                .position(|id| id == &app.id)
                .unwrap_or(usize::MAX);
            (!app.pinned, rank)
        });
        order
    }

    /// The snapshot position that owns the true foreground window, if any.
    #[must_use]
    pub fn foreground(&self) -> Option<usize> {
        self.snapshot.apps.iter().position(|app| app.foreground)
    }
}

/// The installed-app catalog and its uploaded icons.
#[derive(Clone, Default)]
pub struct BarCatalog {
    /// The most recent catalog snapshot.
    pub snapshot: CatalogSnapshot,
    /// Whether this showing has already asked the worker for a refresh.
    pub requested: bool,
    /// The last failure, kept over the last good snapshot.
    pub error: Option<String>,
    /// Uploaded icons, aligned with the first [`MAX_BAR_CATALOG_ICONS`] entries.
    icons: Vec<Option<Pixels>>,
}

impl BarCatalog {
    /// Replace the catalog and upload its first icon window once on the UI thread.
    pub fn apply(&mut self, snapshot: CatalogSnapshot) {
        self.error = snapshot.unavailable.clone();
        self.icons = snapshot
            .entries
            .iter()
            .take(MAX_BAR_CATALOG_ICONS)
            .map(|entry| entry.icon.as_ref().and_then(upload))
            .collect();
        self.snapshot = snapshot;
    }

    /// Record a failure under the last good snapshot; returns whether the
    /// visible reason changed.
    pub fn set_unavailable(&mut self, reason: impl Into<String>) -> bool {
        let reason = reason.into();
        if self.error.as_deref() == Some(reason.as_str()) {
            return false;
        }
        self.error = Some(reason.clone());
        self.snapshot.unavailable = Some(reason);
        true
    }

    /// The uploaded icon for the entry at snapshot `index`.
    #[must_use]
    pub fn icon(&self, index: usize) -> Option<&Pixels> {
        self.icons.get(index).and_then(Option::as_ref)
    }

    /// The entry at snapshot `index`.
    #[must_use]
    pub fn entry(&self, index: usize) -> Option<&CatalogEntry> {
        self.snapshot.entries.get(index)
    }

    /// The entry with `id`, if the catalog still holds it.
    #[must_use]
    pub fn entry_by_id(&self, id: &AppId) -> Option<&CatalogEntry> {
        self.snapshot.entries.iter().find(|entry| &entry.id == id)
    }

    /// Whether the snapshot names no installed app.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.snapshot.entries.is_empty()
    }

    /// Snapshot indices whose name contains `query`, in A-Z order.
    ///
    /// An empty query returns every entry in A-Z order. The platform already
    /// sorts snapshots; the explicit sort here keeps the contract true for
    /// fixtures and hand-built snapshots too.
    #[must_use]
    pub fn search(&self, query: &str) -> Vec<usize> {
        let needle = query.trim().to_lowercase();
        let mut indices: Vec<usize> = self
            .snapshot
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| needle.is_empty() || entry.name.to_lowercase().contains(&needle))
            .map(|(index, _)| index)
            .collect();
        indices.sort_by_cached_key(|&index| {
            let entry = &self.snapshot.entries[index];
            (entry.name.to_lowercase(), entry.id.as_str().to_owned())
        });
        indices
    }

    /// The deterministic catalog fixture applied through [`Self::apply`].
    #[must_use]
    pub fn fixture() -> Self {
        let mut catalog = Self::default();
        catalog.apply(BarApps::fixture_catalog());
        catalog
    }
}

/// The recent-file list and its uploaded icons.
#[derive(Clone, Default)]
pub struct BarRecent {
    /// The most recent recent-files snapshot.
    pub snapshot: RecentSnapshot,
    /// Whether this showing has already asked the worker for a refresh.
    pub requested: bool,
    /// The last failure, kept over the last good snapshot.
    pub error: Option<String>,
    /// Uploaded icons, aligned with the first [`MAX_BAR_RECENT_ICONS`] entries.
    icons: Vec<Option<Pixels>>,
}

impl BarRecent {
    /// Replace the recent list and upload its icons once on the UI thread.
    pub fn apply(&mut self, snapshot: RecentSnapshot) {
        self.error = snapshot.unavailable.clone();
        self.icons = snapshot
            .entries
            .iter()
            .take(MAX_BAR_RECENT_ICONS)
            .map(|entry| entry.icon.as_ref().and_then(upload))
            .collect();
        self.snapshot = snapshot;
    }

    /// Record a failure under the last good snapshot; returns whether the
    /// visible reason changed.
    pub fn set_unavailable(&mut self, reason: impl Into<String>) -> bool {
        let reason = reason.into();
        if self.error.as_deref() == Some(reason.as_str()) {
            return false;
        }
        self.error = Some(reason.clone());
        self.snapshot.unavailable = Some(reason);
        true
    }

    /// The uploaded icon for the entry at snapshot `index`.
    #[must_use]
    pub fn icon(&self, index: usize) -> Option<&Pixels> {
        self.icons.get(index).and_then(Option::as_ref)
    }

    /// The entry at snapshot `index`.
    #[must_use]
    pub fn entry(&self, index: usize) -> Option<&RecentEntry> {
        self.snapshot.entries.get(index)
    }

    /// Whether the snapshot names no recent file.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.snapshot.entries.is_empty()
    }

    /// The deterministic recent-files fixture applied through [`Self::apply`].
    #[must_use]
    pub fn fixture() -> Self {
        let mut recent = Self::default();
        recent.apply(RecentSnapshot::fixture());
        recent
    }
}

/// One search result across the running roster and the installed catalog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppHit {
    /// An index into [`BarApps::snapshot`]'s apps.
    Running(usize),
    /// An index into [`BarCatalog::snapshot`]'s entries.
    Catalog(usize),
}

/// Keep the pinned apps and the apps that own a window on `monitor_name`.
///
/// The monitor names in the snapshot are already lowercased Windows device
/// names; an empty filter keeps the whole roster for deterministic scenes.
#[must_use]
pub fn filter_snapshot(snapshot: &AppsSnapshot, monitor_name: &str) -> AppsSnapshot {
    let mut filtered = snapshot.clone();
    if monitor_name.is_empty() {
        return filtered;
    }
    filtered.apps.retain_mut(|app| {
        if app.pinned {
            return true;
        }
        app.windows
            .retain(|window| window.monitor.eq_ignore_ascii_case(monitor_name));
        !app.windows.is_empty()
    });
    filtered
}

/// The app drag in flight on the middle island.
///
/// The source app and its ordered slots are captured on the drag's first
/// phase; the target is recomputed from the pointer until release. Nothing is
/// reordered until the release commits, so a cancelled gesture changes nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct DockDrag {
    /// The app being dragged.
    pub app: AppId,
    /// The ordered slot the app started in.
    pub from: usize,
    /// The ordered slot the pointer currently names.
    pub target: usize,
}

/// The right-click menu's press point in window points.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuState {
    /// Horizontal press point.
    pub x: f32,
    /// Vertical press point.
    pub y: f32,
    /// The app whose jump menu is open, or `None` for the bar's own menu.
    pub app: Option<AppId>,
}

/// The name the bar shows when the environment carries no real user name.
pub const DEFAULT_USER_NAME: &str = "Openotch";

/// Resolve the bar's display name from a raw `USERNAME` environment value.
///
/// A missing, empty or whitespace-only value falls back to
/// [`DEFAULT_USER_NAME`]; a real value is trimmed. The helper is pure so the
/// headless scenes and tests never touch the process environment.
#[must_use]
pub fn user_name_from(value: Option<&str>) -> String {
    value
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or(DEFAULT_USER_NAME)
        .to_owned()
}

/// Longest SSID heading the Wi-Fi tile shows before truncation.
pub const WIFI_TILE_MAX_CHARS: usize = 16;
/// Longest SSID a Wi-Fi network row shows before truncation.
pub const WIFI_NETWORK_MAX_CHARS: usize = 28;
/// Truncate a display label to `max_chars` characters including `...`.
#[must_use]
pub fn truncate_wifi_label(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_owned();
    }
    let keep = max_chars.saturating_sub(3);
    let mut shortened: String = text.chars().take(keep).collect();
    let trimmed = shortened.trim_end().len();
    shortened.truncate(trimmed);
    shortened.push_str("...");
    shortened
}

/// The visible title of one Wi-Fi network row (bounded SSID).
#[must_use]
pub fn wifi_network_label(network: &WifiNetwork) -> String {
    truncate_wifi_label(network.ssid.trim(), WIFI_NETWORK_MAX_CHARS)
}

/// The visible detail line of one Wi-Fi network row.
#[must_use]
pub fn wifi_network_detail(network: &WifiNetwork) -> String {
    match (network.connected, network.saved, network.secured) {
        (true, _, true) => String::from("Connected - Secured"),
        (true, _, false) => String::from("Connected - Open"),
        (false, true, true) => String::from("Saved - Secured"),
        (false, true, false) => String::from("Saved - Open"),
        (false, false, true) => String::from("Join in Windows Settings"),
        (false, false, false) => String::from("Open - not saved"),
    }
}

/// Whether one network row offers the saved-profile Connect button.
#[must_use]
pub fn wifi_network_connectable(network: &WifiNetwork) -> bool {
    !network.connected
        && network.saved
        && network
            .profile
            .as_deref()
            .is_some_and(|profile| !profile.trim().is_empty())
}

/// The accessible label for one network row, including its security state.
#[must_use]
pub fn wifi_network_accessible_label(network: &WifiNetwork) -> String {
    let ssid = network.ssid.trim();
    let state = if network.connected {
        "Connected"
    } else if network.saved {
        "Saved"
    } else {
        "Available"
    };
    let security = if network.secured { "Secured" } else { "Open" };
    let signal = network
        .signal
        .map(|signal| format!(", signal {signal}%"))
        .unwrap_or_default();
    let join = if !network.saved && network.secured {
        ", join in Windows Settings"
    } else {
        ""
    };
    format!("{ssid}: {state}, {security}{signal}{join}")
}

/// The read-only tray indicators and their worker channels.
///
/// The snapshots are the same values the notch panel reads; the bar never
/// invents a percentage. A missing endpoint or listener leaves its snapshot in
/// the honest unavailable state and the view names the reason instead of
/// drawing a fake value.
#[derive(Clone)]
pub struct BarTray {
    /// Wi-Fi and Bluetooth radio state.
    pub radios: RadioSnapshot,
    /// Output volume, mute state and output device name.
    pub audio: AudioSnapshot,
    /// CPU, memory and battery sample.
    pub system: SystemState,
    /// Ethernet adapter summary for the Quick Settings status strip.
    pub network: NetworkSnapshot,
    /// Wi-Fi connection, available networks and failure reason.
    pub wifi: WifiSnapshot,
    /// Paired and connected Bluetooth devices and failure reason.
    pub bluetooth: BluetoothSnapshot,
    /// Display brightness for the control centre.
    pub brightness: BrightnessSnapshot,
    /// Toast notification history and listener access.
    pub notifications: NotificationSnapshot,
    /// Now-playing track and transport state.
    pub media: MediaSnapshot,
    /// The uploaded album art for the current media snapshot, when one exists.
    ///
    /// Replaced only when the platform artwork buffer changes and cleared on
    /// an empty or unavailable snapshot, so a repeated snapshot reuses the
    /// pixel handle without a per-frame allocation.
    pub media_art: Option<Pixels>,
    /// The last power failure notice shown, kept so a later success clears only
    /// its own notice and never clobbers an unrelated one.
    pub power_error: Option<String>,
    /// Requests an audio refresh while the bar is visible.
    pub audio_tx: Option<Sender<AudioCommand>>,
    /// Requests a radio refresh while the bar is visible.
    pub radios_tx: Option<Sender<RadioCommand>>,
    /// Requests a notification refresh while the bar is visible.
    pub notifications_tx: Option<Sender<NotificationCommand>>,
    /// Requests a brightness refresh or change.
    pub brightness_tx: Option<Sender<BrightnessCommand>>,
    /// Requests a media refresh or transport change.
    pub media_tx: Option<Sender<MediaCommand>>,
    /// Requests an Ethernet summary refresh.
    pub network_tx: Option<Sender<NetworkCommand>>,
    /// Requests a Wi-Fi refresh, saved-profile connect or disconnect.
    pub wifi_tx: Option<Sender<WifiCommand>>,
    /// Requests a Bluetooth device refresh.
    pub bluetooth_tx: Option<Sender<BluetoothCommand>>,
    /// Requests a system power action.
    pub power_tx: Option<Sender<PowerAction>>,
    /// Whether this showing has already asked the workers once.
    pub requested: bool,
}

impl Default for BarTray {
    fn default() -> Self {
        Self {
            radios: RadioSnapshot::empty(),
            audio: AudioSnapshot::unavailable(),
            system: SystemState::default(),
            network: NetworkSnapshot::empty(),
            wifi: WifiSnapshot::empty(),
            bluetooth: BluetoothSnapshot::empty(),
            brightness: BrightnessSnapshot::empty(),
            notifications: NotificationSnapshot::empty(),
            media: MediaSnapshot::empty(),
            media_art: None,
            power_error: None,
            audio_tx: None,
            radios_tx: None,
            notifications_tx: None,
            brightness_tx: None,
            media_tx: None,
            network_tx: None,
            wifi_tx: None,
            bluetooth_tx: None,
            power_tx: None,
            requested: false,
        }
    }
}

impl BarTray {
    /// Ask the audio, radio, notification and brightness workers once and
    /// sample the machine.
    ///
    /// Media is refreshed through [`Self::request_media`] when Quick Settings
    /// opens, not by this minute poll; power actions are sent on demand through
    /// the power channel and have no refresh. Returns whether the synchronous
    /// battery sample changed a visible value; worker snapshots wake the view
    /// themselves. A stopped worker leaves the loud state at its honest
    /// unavailable value.
    pub fn request_refresh(&mut self) -> bool {
        let mut changed = self.system.sample();
        if let Some(tx) = &self.audio_tx
            && tx.send(AudioCommand::Refresh).is_err()
        {
            self.audio = AudioSnapshot::unavailable();
            changed = true;
        }
        if let Some(tx) = &self.radios_tx
            && tx.send(RadioCommand::Refresh).is_err()
        {
            self.radios = RadioSnapshot::empty();
            changed = true;
        }
        if let Some(tx) = &self.notifications_tx
            && tx.send(NotificationCommand::Refresh).is_err()
        {
            self.notifications = NotificationSnapshot::empty();
            changed = true;
        }
        if let Some(tx) = &self.brightness_tx
            && tx.send(BrightnessCommand::Refresh).is_err()
        {
            self.brightness = BrightnessSnapshot::unsupported();
            changed = true;
        }
        changed
    }

    /// Ask the network worker for one fresh Ethernet summary.
    ///
    /// Sends [`NetworkCommand::Refresh`] only when a worker channel exists. With
    /// no worker attached it changes nothing; a stopped worker replaces the
    /// summary with the honest unavailable reason and reports that change.
    pub fn request_network(&mut self) -> bool {
        let Some(tx) = &self.network_tx else {
            return false;
        };
        if tx.send(NetworkCommand::Refresh).is_err() {
            let next = NetworkSnapshot::unavailable_reason("The network worker has stopped");
            let changed = self.network != next;
            self.network = next;
            return changed;
        }
        false
    }

    /// Ask the Wi-Fi worker for one fresh snapshot.
    ///
    /// Sends [`WifiCommand::Refresh`] only when a worker channel exists. With
    /// no worker attached it changes nothing so headless fixtures stay put; a
    /// stopped worker resets the snapshot to the honest unavailable reason and
    /// reports whether that changed a visible value.
    pub fn request_wifi(&mut self) -> bool {
        let Some(tx) = &self.wifi_tx else {
            return false;
        };
        if tx.send(WifiCommand::Refresh).is_err() {
            let next = WifiSnapshot::unavailable("The Wi-Fi worker has stopped");
            let changed = self.wifi != next;
            self.wifi = next;
            return changed;
        }
        false
    }

    /// Ask the media worker for one fresh snapshot.
    ///
    /// Sends [`MediaCommand::Refresh`] only when a worker channel exists. A
    /// stopped worker resets the snapshot to the honest empty value and reports
    /// whether that changed a visible value; a successful send returns `false`
    /// because the worker's snapshot wakes the view itself. No sender is a
    /// headless or unavailable run and changes nothing.
    pub fn request_media(&mut self) -> bool {
        let Some(tx) = &self.media_tx else {
            return false;
        };
        if tx.send(MediaCommand::Refresh).is_err() {
            let changed = self.media != MediaSnapshot::empty() || self.media_art.is_some();
            self.clear_media();
            return changed;
        }
        false
    }

    /// Forward one transport command to the media worker.
    ///
    /// Returns `true` when the command reached the worker. With no attached
    /// worker it returns `false` without inventing state; if the worker
    /// stopped it clears the snapshot to the honest empty value and returns
    /// `false` so the caller can report the failure.
    pub fn send_media(&mut self, command: MediaCommand) -> bool {
        let Some(tx) = &self.media_tx else {
            return false;
        };
        if tx.send(command).is_err() {
            self.clear_media();
            return false;
        }
        true
    }

    /// Apply one media snapshot, uploading its artwork once on the UI thread.
    ///
    /// The platform worker shares one `Arc` for repeated snapshots of the same
    /// track, so a refresh with the same buffer keeps the existing pixel handle.
    /// A changed buffer uploads a new bounded RGBA image; an empty, unavailable
    /// or artwork-less snapshot clears it. The call runs from an overlay
    /// `update_state` closure on the UI thread; the worker only enqueues it.
    pub fn apply_media(&mut self, snapshot: MediaSnapshot) {
        let empty = !snapshot.available || snapshot.title.is_empty();
        match snapshot.artwork.as_ref() {
            Some(art) if !empty => {
                let unchanged = self.media_art.is_some()
                    && self.media.artwork.as_ref().is_some_and(|previous| {
                        previous.width == art.width
                            && previous.height == art.height
                            && Arc::ptr_eq(&previous.rgba, &art.rgba)
                    });
                if !unchanged && valid_media_art(art) {
                    let pixels = Pixels::new();
                    pixels.set(art.width, art.height, art.rgba.to_vec());
                    self.media_art = Some(pixels);
                } else if !valid_media_art(art) {
                    self.media_art = None;
                }
            }
            _ => self.media_art = None,
        }
        self.media = snapshot;
    }

    /// Clear the media snapshot and its uploaded artwork together.
    fn clear_media(&mut self) {
        self.media = MediaSnapshot::empty();
        self.media_art = None;
    }

    /// Whether a power worker channel is attached to this tray.
    ///
    /// Headless scenes and secondary displays have no channel, so the power
    /// menu draws its disabled reason. A present channel does not promise the
    /// worker is still alive; a failed send sets an honest notice.
    #[must_use]
    pub fn power_available(&self) -> bool {
        self.power_tx.is_some()
    }

    /// Ask the notification worker to clear every toast and send a fresh snapshot.
    ///
    /// Returns `true` when the request reached the worker. With no worker
    /// attached it returns `false` and changes nothing; a stopped worker resets
    /// the snapshot to the honest empty value and returns `false`. The worker's
    /// next snapshot reports the remaining rows or an honest failure reason, so
    /// F8/F11 call this from the Clear all button while items and a sender exist.
    pub fn clear_notifications(&mut self) -> bool {
        let Some(tx) = &self.notifications_tx else {
            return false;
        };
        if tx.send(NotificationCommand::ClearAll).is_err() {
            self.notifications = NotificationSnapshot::empty();
            return false;
        }
        true
    }

    /// The number of toasts that count as unread for the dot.
    ///
    /// A listener without access has no rows and therefore no dot; the caller
    /// still shows the bell in its unavailable tone.
    #[must_use]
    pub fn unread_notifications(&self) -> usize {
        if self.notifications.access == NotificationAccess::Allowed {
            self.notifications.items.len()
        } else {
            0
        }
    }

    /// The Wi-Fi tray label.
    #[must_use]
    pub fn wifi_label(&self) -> String {
        match self.radios.wifi {
            Some(true) => String::from("Wi-Fi on"),
            Some(false) => String::from("Wi-Fi off"),
            None => String::from("Wi-Fi unavailable"),
        }
    }

    /// The Bluetooth tray label.
    #[must_use]
    pub fn bluetooth_label(&self) -> String {
        match self.radios.bluetooth {
            Some(true) => String::from("Bluetooth on"),
            Some(false) => String::from("Bluetooth off"),
            None => String::from("Bluetooth unavailable"),
        }
    }

    /// The output-volume tray label.
    #[must_use]
    pub fn audio_label(&self) -> String {
        if !self.audio.available {
            String::from("Volume unavailable")
        } else if self.audio.muted {
            String::from("Volume muted")
        } else {
            format!("Volume {} percent", self.audio.volume_percent)
        }
    }

    /// The Ethernet status value for the Quick Settings strip.
    ///
    /// Connected adapters read `Connected`; `Not connected` is only reported
    /// when Windows answered the adapter list. An unavailable read shows its
    /// human-readable reason instead, or `Unavailable` when none was given.
    #[must_use]
    pub fn ethernet_label(&self) -> String {
        match &self.network.ethernet {
            EthernetState::Connected { .. } => String::from("Connected"),
            EthernetState::NotConnected => String::from("Not connected"),
            EthernetState::Unavailable => self
                .network
                .reason
                .as_deref()
                .map(str::trim)
                .filter(|reason| !reason.is_empty())
                .map_or_else(|| String::from("Unavailable"), str::to_owned),
        }
    }

    /// The connected Ethernet adapter's name, when one is connected.
    #[must_use]
    pub fn ethernet_adapter(&self) -> Option<&str> {
        match &self.network.ethernet {
            EthernetState::Connected { name } if !name.trim().is_empty() => Some(name.trim()),
            _ => None,
        }
    }

    /// Whether the Wi-Fi device page can be opened from its tile.
    ///
    /// True when either the radio snapshot or the Wi-Fi worker snapshot
    /// reports a state; a headless default with neither stays disabled.
    #[must_use]
    pub fn wifi_available(&self) -> bool {
        self.radios.wifi.is_some()
            || self.wifi.available
            || self.wifi.connected.is_some()
            || !self.wifi.networks.is_empty()
    }

    /// The connected SSID when Wi-Fi is on and associated.
    fn wifi_connected_ssid(&self) -> Option<&str> {
        if self.radios.wifi == Some(false) {
            return None;
        }
        self.wifi
            .connected
            .as_ref()
            .map(|connection| connection.ssid.trim())
            .filter(|ssid| !ssid.is_empty())
    }

    /// The Wi-Fi tile heading: the connected SSID (bounded) or "Wi-Fi".
    #[must_use]
    pub fn wifi_tile_label(&self) -> String {
        match self.wifi_connected_ssid() {
            Some(ssid) => truncate_wifi_label(ssid, WIFI_TILE_MAX_CHARS),
            None => String::from("Wi-Fi"),
        }
    }

    /// The Wi-Fi tile secondary state: Connected, On, Off or Unavailable.
    #[must_use]
    pub fn wifi_tile_detail(&self) -> String {
        if self.wifi_connected_ssid().is_some() {
            return String::from("Connected");
        }
        if self.radios.wifi == Some(false) {
            return String::from("Off");
        }
        if !self.wifi.available {
            return String::from("Unavailable");
        }
        match self.radios.wifi {
            Some(true) => String::from("On"),
            Some(false) => String::from("Off"),
            None => String::from("Unavailable"),
        }
    }

    /// The accessible Wi-Fi tile label joining the heading and state.
    #[must_use]
    pub fn wifi_tile_accessible_label(&self) -> String {
        let detail = self.wifi_tile_detail().to_ascii_lowercase();
        match self.wifi_connected_ssid() {
            Some(_) => format!("Wi-Fi: {}, {detail}", self.wifi_tile_label()),
            None => format!("Wi-Fi: {detail}"),
        }
    }

    /// The connected card heading: the SSID when associated, or honest state.
    #[must_use]
    pub fn wifi_connection_label(&self) -> String {
        match self.wifi_connected_ssid() {
            Some(ssid) => truncate_wifi_label(ssid, WIFI_NETWORK_MAX_CHARS),
            None if self.radios.wifi == Some(false) => String::from("Wi-Fi is off"),
            None if !self.wifi.available => String::from("Wi-Fi unavailable"),
            None => String::from("Not connected"),
        }
    }

    /// The connected card detail: connection and signal, or honest state.
    ///
    /// Security and saved state live on the network rows so the card detail
    /// stays inside the narrowest panel beside the Disconnect action.
    #[must_use]
    pub fn wifi_connection_detail(&self) -> String {
        let Some(connection) = self
            .wifi
            .connected
            .as_ref()
            .filter(|_| self.radios.wifi != Some(false))
        else {
            if self.radios.wifi == Some(false) {
                return String::from("Turn Wi-Fi on to see networks");
            }
            if !self.wifi.available {
                return String::from("Windows could not read Wi-Fi networks");
            }
            return String::from("Not connected");
        };
        let mut detail = String::from("Connected");
        if let Some(signal) = connection.signal {
            detail.push_str(&format!(" - Signal {signal}%"));
        }
        detail
    }

    /// The battery value for the Quick Settings strip.
    ///
    /// Percent on AC power reads `87% - Plugged in`; other states reuse the
    /// system formatter and distinguish no battery from an unreadable charge.
    #[must_use]
    pub fn battery_status_label(&self) -> String {
        let snapshot = &self.system.snapshot;
        format_battery_status(snapshot.battery_percent, snapshot.charging)
    }

    /// The battery tray label, including the charging suffix.
    #[must_use]
    pub fn battery_label(&self) -> String {
        match (
            self.system.snapshot.battery_percent,
            self.system.snapshot.charging,
        ) {
            (Some(percent), Some(true)) => format!("Battery {percent} percent, charging"),
            (Some(percent), _) => format!("Battery {percent} percent"),
            (None, Some(true)) => String::from("Battery charging"),
            (None, _) => String::from("Battery unavailable"),
        }
    }

    /// The notifications tray label.
    #[must_use]
    pub fn notifications_label(&self) -> String {
        if self.notifications.access != NotificationAccess::Allowed {
            return String::from("Notifications unavailable");
        }
        match self.unread_notifications() {
            0 => String::from("No unread notifications"),
            count => format!("{count} unread notifications"),
        }
    }

    /// The most specific honest reason a tray port is unavailable.
    #[must_use]
    pub fn reason(&self) -> Option<&str> {
        if let Some(reason) = self.radios.reason.as_deref() {
            return Some(reason);
        }
        if !self.audio.available {
            return Some("The default output endpoint is unavailable");
        }
        if self.system.snapshot.battery_percent.is_none() && self.system.snapshot.charging.is_none()
        {
            return Some("Windows reports no battery on this machine");
        }
        self.notifications.reason.as_deref()
    }
}

/// Upload one icon into a Rune pixel handle; a malformed image is ignored.
fn upload(image: &IconImage) -> Option<Pixels> {
    if image.width == 0 || image.height == 0 {
        return None;
    }
    let expected = (image.width as usize)
        .checked_mul(image.height as usize)?
        .checked_mul(4)?;
    if image.as_bytes().len() != expected {
        return None;
    }
    let pixels = Pixels::new();
    pixels.set(image.width, image.height, image.as_bytes().to_vec());
    Some(pixels)
}

/// Whether one decoded artwork buffer fits the bounded RGBA upload window.
fn valid_media_art(art: &Artwork) -> bool {
    if art.width == 0
        || art.height == 0
        || art.width > MAX_MEDIA_ART_SIDE
        || art.height > MAX_MEDIA_ART_SIDE
    {
        return false;
    }
    let Some(expected) = (art.width as usize)
        .checked_mul(art.height as usize)
        .and_then(|pixels| pixels.checked_mul(4))
    else {
        return false;
    };
    art.rgba.len() == expected
}
