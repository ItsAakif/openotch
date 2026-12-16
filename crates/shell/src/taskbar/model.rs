//! The bar's app model: an immutable snapshot plus pinned-first ordering.
//!
//! The view never enumerates a window or reads a file. It reads the last good
//! roster, uploads each program icon once and draws the deterministic order the
//! model returns: pinned apps first, then running apps in snapshot order.

use std::sync::mpsc::Sender;

use openotch_platform::audio::{AudioCommand, AudioSnapshot};
use openotch_platform::brightness::{BrightnessCommand, BrightnessSnapshot};
use openotch_platform::media::{MediaCommand, MediaSnapshot};
use openotch_platform::notifications::{
    NotificationAccess, NotificationCommand, NotificationItem, NotificationSnapshot,
};
use openotch_platform::power::PowerAction;
use openotch_platform::radios::{RadioCommand, RadioSnapshot};
use openotch_platform::recent::{FIXTURE_NOW_UNIX_SECS, RecentEntry, RecentSnapshot};
use openotch_platform::system::SystemSnapshot;
use openotch_platform::taskbar::{
    AppEntry, AppId, AppWindow, AppsEvent, AppsSnapshot, CatalogEntry, CatalogLauncher,
    CatalogSnapshot, IconImage,
};
use openotch_ui::rune::Pixels;

use super::fixture_icons::FixtureIcon;
use crate::system::SystemState;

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

    /// The deterministic fixture shared by the four headless bar scenes.
    ///
    /// It covers two pinned apps (one written after a running app so the view
    /// proves the regrouping), a multi-window app with one minimized window, a
    /// packaged identity, a long name and an app without an icon.
    #[must_use]
    pub fn fixture() -> Self {
        let mut state = Self::default();
        let apps = vec![
            fixture_entry(
                r"c:\windows\explorer.exe",
                "File Explorer",
                false,
                false,
                &[(102, "Projects", false), (103, "Downloads", true)],
                Some(FixtureIcon::Explorer.art()),
            ),
            fixture_entry(
                r"c:\windows\system32\notepad.exe",
                "Notepad",
                true,
                true,
                &[(101, "Untitled - Notepad", false)],
                Some(FixtureIcon::Notepad.art()),
            ),
            fixture_entry(
                "shell:AppsFolder\\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App",
                "Calculator",
                false,
                false,
                &[(104, "Calculator", false)],
                Some(FixtureIcon::Calculator.art()),
            ),
            fixture_entry(
                r"c:\openotch\apps\media player.exe",
                "Media Player",
                true,
                false,
                &[(105, "Now playing", false)],
                Some(FixtureIcon::MediaPlayer.art()),
            ),
            fixture_entry(
                r"c:\windows\system32\wt.exe",
                "Windows Terminal",
                false,
                false,
                &[(106, "Windows PowerShell", true)],
                Some(FixtureIcon::Terminal.art()),
            ),
            fixture_entry(
                r"lnk:c:\openotch\apps\design review.lnk",
                "Design Review Studio",
                false,
                false,
                &[(107, "Weekly review", false)],
                None,
            ),
        ];
        state.apply(AppsSnapshot {
            apps,
            generated_at: 0,
            unavailable: None,
        });
        state
    }

    /// A wider fixture that forces the `...` overflow button: twelve apps when
    /// the bar fits eight slots.
    #[must_use]
    pub fn fixture_overflow() -> Self {
        let mut state = Self::fixture();
        let mut apps = state.snapshot.apps.clone();
        for offset in 0..6 {
            let number = offset + 7;
            let name = format!("Extra App {number}");
            let id = format!("extra-app-{number}");
            let title = format!("Window {number}");
            apps.push(fixture_entry(
                &id,
                &name,
                false,
                false,
                &[(200 + offset as i64, title.as_str(), false)],
                Some(FixtureIcon::Extra(offset).art()),
            ));
        }
        state.apply(AppsSnapshot {
            apps,
            generated_at: 0,
            unavailable: None,
        });
        state
    }

    /// The snapshot position that owns the true foreground window, if any.
    #[must_use]
    pub fn foreground(&self) -> Option<usize> {
        self.snapshot.apps.iter().position(|app| app.foreground)
    }

    /// The deterministic installed-app fixture: twenty A-Z entries, one New.
    ///
    /// Icons reuse the painted fixture marks so the fixture renders without
    /// the Shell. Exactly one entry ("Photos") was installed two days before
    /// [`FIXTURE_NOW_UNIX_SECS`]; the others are unknown or older than the
    /// seven-day New window.
    #[must_use]
    pub fn fixture_catalog() -> CatalogSnapshot {
        let new_at = FIXTURE_NOW_UNIX_SECS.saturating_sub(2 * 86_400);
        let old_at = FIXTURE_NOW_UNIX_SECS.saturating_sub(30 * 86_400);
        let explorer = FixtureIcon::Explorer.art();
        let notepad = FixtureIcon::Notepad.art();
        let calculator = FixtureIcon::Calculator.art();
        let media = FixtureIcon::MediaPlayer.art();
        let terminal = FixtureIcon::Terminal.art();
        let extra0 = FixtureIcon::Extra(0).art();
        let extra1 = FixtureIcon::Extra(1).art();
        let extra2 = FixtureIcon::Extra(2).art();
        let extra3 = FixtureIcon::Extra(3).art();
        let extra4 = FixtureIcon::Extra(4).art();
        let extra5 = FixtureIcon::Extra(5).art();
        let entries = vec![
            catalog_aumid(
                "Alarms",
                "Microsoft.WindowsAlarms_8wekyb3d8bbwe!App",
                0,
                &extra0,
            ),
            catalog_aumid(
                "Calculator",
                "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App",
                old_at,
                &calculator,
            ),
            catalog_shortcut("Calendar", r"C:\Openotch\Apps\Calendar.lnk", 0, &extra1),
            catalog_aumid(
                "Camera",
                "Microsoft.WindowsCamera_8wekyb3d8bbwe!App",
                0,
                &extra2,
            ),
            catalog_aumid(
                "Clock",
                "Microsoft.WindowsAlarms_8wekyb3d8bbwe!ClockApp",
                0,
                &extra3,
            ),
            catalog_exe(
                "Command Prompt",
                r"C:\Windows\System32\cmd.exe",
                0,
                &terminal,
            ),
            catalog_shortcut(
                "Design Review",
                r"C:\Openotch\Apps\Design Review.lnk",
                0,
                &extra4,
            ),
            catalog_exe("File Explorer", r"C:\Windows\explorer.exe", 0, &explorer),
            catalog_exe(
                "Media Player",
                r"C:\Openotch\Apps\Media Player.exe",
                0,
                &media,
            ),
            catalog_aumid(
                "Microsoft Store",
                "Microsoft.WindowsStore_8wekyb3d8bbwe!App",
                0,
                &extra5,
            ),
            catalog_exe(
                "Notepad",
                r"C:\Windows\System32\Notepad.exe",
                old_at,
                &notepad,
            ),
            catalog_shortcut("Paint", r"C:\Openotch\Apps\Paint.lnk", 0, &extra0),
            catalog_aumid(
                "Photos",
                "Microsoft.Windows.Photos_8wekyb3d8bbwe!App",
                new_at,
                &extra1,
            ),
            catalog_shortcut("Settings", r"C:\Openotch\Apps\Settings.lnk", 0, &extra2),
            catalog_exe(
                "Snipping Tool",
                r"C:\Openotch\Apps\Snipping Tool.exe",
                0,
                &extra3,
            ),
            catalog_aumid(
                "Sticky Notes",
                "Microsoft.MicrosoftStickyNotes_8wekyb3d8bbwe!App",
                0,
                &extra4,
            ),
            catalog_exe("Terminal", r"C:\Windows\System32\wt.exe", 0, &terminal),
            catalog_aumid(
                "Weather",
                "Microsoft.BingWeather_8wekyb3d8bbwe!App",
                0,
                &extra5,
            ),
            catalog_shortcut(
                "Windows Security",
                r"C:\Openotch\Apps\Windows Security.lnk",
                0,
                &extra0,
            ),
            catalog_exe("WordPad", r"C:\Openotch\Apps\WordPad.exe", 0, &extra1),
        ];
        CatalogSnapshot {
            entries,
            unavailable: None,
        }
    }

    /// The deterministic twenty-app pinned fixture: the installed A-Z names.
    ///
    /// Every entry reuses a catalog id, name and artwork so the pinned grid,
    /// All apps and search dedupe against the installed catalog; all twenty
    /// are pinned and none is running. "Photos" stays the catalog's New entry.
    #[must_use]
    pub fn fixture_pinned_many() -> Self {
        let mut state = Self::default();
        let apps = Self::fixture_catalog()
            .entries
            .into_iter()
            .map(|entry| AppEntry {
                id: entry.id,
                name: entry.name,
                pinned: true,
                running: false,
                foreground: false,
                windows: Vec::new(),
                icon: entry.icon,
            })
            .collect();
        state.apply(AppsSnapshot {
            apps,
            generated_at: 0,
            unavailable: None,
        });
        state
    }
}

/// One packaged fixture catalog entry.
fn catalog_aumid(name: &str, aumid: &str, installed_at: u64, icon: &IconImage) -> CatalogEntry {
    CatalogEntry {
        id: AppId::new(format!("shell:AppsFolder\\{aumid}")),
        name: String::from(name),
        installed_at,
        launcher: CatalogLauncher::Aumid(String::from(aumid)),
        icon: Some(icon.clone()),
    }
}

/// One executable fixture catalog entry.
fn catalog_exe(name: &str, path: &str, installed_at: u64, icon: &IconImage) -> CatalogEntry {
    CatalogEntry {
        id: AppId::new(path.to_lowercase()),
        name: String::from(name),
        installed_at,
        launcher: CatalogLauncher::Exe(std::path::PathBuf::from(path)),
        icon: Some(icon.clone()),
    }
}

/// One shortcut fallback fixture catalog entry.
fn catalog_shortcut(name: &str, path: &str, installed_at: u64, icon: &IconImage) -> CatalogEntry {
    let lower = path.to_lowercase();
    CatalogEntry {
        id: AppId::new(format!("lnk:{lower}")),
        name: String::from(name),
        installed_at,
        launcher: CatalogLauncher::Shortcut(std::path::PathBuf::from(path)),
        icon: Some(icon.clone()),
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
    /// Display brightness for the control centre.
    pub brightness: BrightnessSnapshot,
    /// Toast notification history and listener access.
    pub notifications: NotificationSnapshot,
    /// Now-playing track and transport state.
    pub media: MediaSnapshot,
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
            brightness: BrightnessSnapshot::empty(),
            notifications: NotificationSnapshot::empty(),
            media: MediaSnapshot::empty(),
            power_error: None,
            audio_tx: None,
            radios_tx: None,
            notifications_tx: None,
            brightness_tx: None,
            media_tx: None,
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
            let changed = self.media != MediaSnapshot::empty();
            self.media = MediaSnapshot::empty();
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
            self.media = MediaSnapshot::empty();
            return false;
        }
        true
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

    /// The deterministic playing-media fixture shared by the panel scenes and
    /// tests.
    ///
    /// It carries a fixed track, position and duration with no artwork and
    /// performs no disk, network or OS read. [`Self::fixture`] keeps
    /// [`MediaSnapshot::empty`] so the default control centre still shows its
    /// honest nothing-playing state.
    #[must_use]
    pub fn fixture_media() -> MediaSnapshot {
        MediaSnapshot {
            title: String::from("Headless Fixture"),
            artist: String::from("Openotch Scene"),
            playing: true,
            position_secs: 46,
            duration_secs: 180,
            available: true,
            artwork: None,
        }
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

    /// The deterministic fixture shared by the four headless scenes.
    #[must_use]
    pub fn fixture() -> Self {
        Self {
            radios: RadioSnapshot {
                wifi: Some(true),
                bluetooth: Some(true),
                reason: None,
            },
            audio: AudioSnapshot {
                volume_percent: 62,
                muted: false,
                available: true,
                output_name: Some(String::from("Speakers")),
            },
            brightness: BrightnessSnapshot {
                percent: Some(74),
                supported: true,
                reason: None,
            },
            system: SystemState {
                snapshot: SystemSnapshot {
                    cpu_percent: 12.0,
                    memory_used_bytes: 0,
                    memory_total_bytes: 0,
                    battery_percent: Some(87),
                    charging: Some(true),
                },
                ..SystemState::default()
            },
            notifications: NotificationSnapshot {
                access: NotificationAccess::Allowed,
                items: vec![
                    fixture_notification(
                        2,
                        "Design review",
                        "Weekly review starts in 10 minutes",
                        41,
                    ),
                    fixture_notification(1, "Downloads", "Windows Terminal finished copying", 8),
                ],
                reason: None,
            },
            ..Self::default()
        }
    }
}

/// One deterministic toast fixture.
fn fixture_notification(id: u32, app: &str, title: &str, minute: u8) -> NotificationItem {
    NotificationItem {
        id,
        app_id: String::from(app),
        app_name: String::from(app),
        title: String::from(title),
        detail: String::new(),
        created_unix_secs: 0,
        age_secs: 0,
        clock_hour: 9,
        clock_minute: minute,
        icon: None,
    }
}

/// One fixture app.
fn fixture_entry(
    id: &str,
    name: &str,
    pinned: bool,
    foreground: bool,
    windows: &[(i64, &str, bool)],
    icon: Option<IconImage>,
) -> AppEntry {
    AppEntry {
        id: AppId::new(id),
        name: String::from(name),
        pinned,
        running: true,
        foreground,
        windows: windows
            .iter()
            .map(|&(hwnd, title, minimized)| AppWindow {
                hwnd,
                title: String::from(title),
                monitor: String::from(r"\\.\display1"),
                minimized,
            })
            .collect(),
        icon,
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
