//! The bar's app model: an immutable snapshot plus pinned-first ordering.
//!
//! The view never enumerates a window or reads a file. It reads the last good
//! roster, uploads each program icon once and draws the deterministic order the
//! model returns: pinned apps first, then running apps in snapshot order.

use std::sync::mpsc::Sender;

use openotch_platform::audio::{AudioCommand, AudioSnapshot};
use openotch_platform::notifications::{
    NotificationAccess, NotificationCommand, NotificationItem, NotificationSnapshot,
};
use openotch_platform::radios::{RadioCommand, RadioSnapshot};
use openotch_platform::system::SystemSnapshot;
use openotch_platform::taskbar::{AppEntry, AppId, AppWindow, AppsEvent, AppsSnapshot, IconImage};
use openotch_ui::rune::Pixels;

use crate::system::SystemState;

/// Longest roster whose program icons are uploaded once. The platform caps the
/// roster at 48; later entries fall back to a monogram, so the GPU cache stays
/// bounded even on a desktop with many windows.
pub const MAX_BAR_ICONS: usize = 16;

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
    pub fn apply(&mut self, snapshot: AppsSnapshot) {
        self.error = snapshot.unavailable.clone();
        self.icons = snapshot
            .apps
            .iter()
            .take(MAX_BAR_ICONS)
            .map(|app| app.icon.as_ref().and_then(upload))
            .collect();
        self.snapshot = snapshot;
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
    /// The order inside each group is the snapshot's own z-order, so it is
    /// stable between renders and a refresh never shuffles equal apps.
    #[must_use]
    pub fn ordered(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.snapshot.apps.len()).collect();
        order.sort_by_key(|&index| !self.snapshot.apps[index].pinned);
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
                "explorer",
                "File Explorer",
                false,
                false,
                &[(102, "Projects", false), (103, "Downloads", true)],
                Some(fixture_icon([0xF2, 0xB4, 0x4C])),
            ),
            fixture_entry(
                "notepad",
                "Notepad",
                true,
                true,
                &[(101, "Untitled - Notepad", false)],
                Some(fixture_icon([0x5B, 0xD7, 0xE8])),
            ),
            fixture_entry(
                "shell:AppsFolder\\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App",
                "Calculator",
                false,
                false,
                &[(104, "Calculator", false)],
                Some(fixture_icon([0x7A, 0xD1, 0x7A])),
            ),
            fixture_entry(
                "media-player",
                "Media Player",
                true,
                false,
                &[(105, "Now playing", false)],
                Some(fixture_icon([0xB9, 0x8A, 0xF0])),
            ),
            fixture_entry(
                "terminal",
                "Windows Terminal",
                false,
                false,
                &[(106, "Windows PowerShell", true)],
                Some(fixture_icon([0x8F, 0xB4, 0xF2])),
            ),
            fixture_entry(
                "design-review",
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
        let tints = [
            [0xF2, 0xB4, 0x4C],
            [0x5B, 0xD7, 0xE8],
            [0x7A, 0xD1, 0x7A],
            [0xB9, 0x8A, 0xF0],
            [0x8F, 0xB4, 0xF2],
            [0xE8, 0x8A, 0x9A],
            [0x9A, 0xE8, 0xC8],
            [0xD7, 0xC8, 0x8A],
            [0x8A, 0xB9, 0xE8],
            [0xC8, 0x8A, 0xD7],
            [0xE8, 0xC8, 0x8A],
            [0x8A, 0xE8, 0xB4],
        ];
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
                Some(fixture_icon(tints[offset % tints.len()])),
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

/// The right-click menu's press point in window points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuState {
    /// Horizontal press point.
    pub x: f32,
    /// Vertical press point.
    pub y: f32,
}

/// The read-only tray indicators and their worker channels.
///
/// The four snapshots are the same values the notch panel reads; the bar never
/// invents a percentage. A missing endpoint or listener leaves its snapshot in
/// the honest unavailable state and the view names the reason instead of
/// drawing a fake value.
#[derive(Clone)]
pub struct BarTray {
    /// Wi-Fi and Bluetooth radio state.
    pub radios: RadioSnapshot,
    /// Output volume and mute state.
    pub audio: AudioSnapshot,
    /// CPU, memory and battery sample.
    pub system: SystemState,
    /// Toast notification history and listener access.
    pub notifications: NotificationSnapshot,
    /// Requests an audio refresh while the bar is visible.
    pub audio_tx: Option<Sender<AudioCommand>>,
    /// Requests a radio refresh while the bar is visible.
    pub radios_tx: Option<Sender<RadioCommand>>,
    /// Requests a notification refresh while the bar is visible.
    pub notifications_tx: Option<Sender<NotificationCommand>>,
    /// Whether this showing has already asked the workers once.
    pub requested: bool,
}

impl Default for BarTray {
    fn default() -> Self {
        Self {
            radios: RadioSnapshot::empty(),
            audio: AudioSnapshot::unavailable(),
            system: SystemState::default(),
            notifications: NotificationSnapshot::empty(),
            audio_tx: None,
            radios_tx: None,
            notifications_tx: None,
            requested: false,
        }
    }
}

impl BarTray {
    /// Ask every live worker once and sample the machine.
    ///
    /// Returns whether the synchronous battery sample changed a visible value;
    /// worker snapshots wake the view themselves. A stopped worker leaves the
    /// loud state at its honest unavailable value.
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
        changed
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

/// A deterministic 32 px fixture icon: a rounded disc with a lighter inset.
fn fixture_icon(rgb: [u8; 3]) -> IconImage {
    const SIZE: u32 = 32;
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as i32 - 16;
            let dy = y as i32 - 16;
            if dx * dx + dy * dy > 14 * 14 {
                continue;
            }
            let offset = ((y * SIZE + x) * 4) as usize;
            let inset = dx.abs() < 8 && dy.abs() < 4;
            let lift = if inset { 40 } else { 0 };
            rgba[offset] = rgb[0].saturating_add(lift);
            rgba[offset + 1] = rgb[1].saturating_add(lift);
            rgba[offset + 2] = rgb[2].saturating_add(lift);
            rgba[offset + 3] = 255;
        }
    }
    IconImage::new(SIZE, SIZE, rgba).unwrap_or_default()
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
