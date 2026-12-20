//! Running-window app enumeration, icons and activation.
//!
//! This is the headless Stage A port behind the panel's Apps tab. One worker
//! thread owns `EnumWindows`, the Shell property store, icon extraction and
//! the bounded icon cache; the UI thread only receives immutable snapshots and
//! sends short commands. Nothing here hides, moves or restyles the native
//! taskbar.
//!
//! The public contract uses no Win32 type: a window is an `i64` handle kept
//! opaque by the shell, and every failure is a typed `TaskbarError`. Callers
//! must never run enumeration or icon extraction on the UI thread; use
//! [`spawn`] and send [`AppsCommand`] values instead.

#![allow(unsafe_code)]

use std::fmt;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, SyncSender};

mod activate;
pub mod app_menu;
pub mod catalog;
pub(crate) mod enumerate;
pub mod guard;
pub(crate) mod icon_cache;
pub(crate) mod icons;
pub mod native;
pub mod shell;
pub(crate) mod shortcut;
pub mod takeover;

pub use app_menu::{
    AppJumpItem, AppJumpList, AppJumpSection, AppJumpTarget, AppMenuAction, AppMenuActionKind,
    AppMenuCommand, AppMenuEvent, AppMenuService, MAX_JUMP_ITEMS, MAX_JUMP_SECTIONS,
    normalize_jump_sections,
};
pub use catalog::{
    CatalogCommand, CatalogEntry, CatalogError, CatalogEvent, CatalogLauncher, CatalogService,
    CatalogSnapshot, MAX_CATALOG,
};
pub use native::NativeTaskbar;
pub use shell::{
    open_accessibility_settings, open_account_settings, open_bluetooth_settings, open_cast,
    open_location_privacy_settings, open_night_light_settings, open_notification_center,
    open_personal_folder, open_quick_settings, open_search, open_search_with_text, open_start_menu,
    open_wifi_settings, show_desktop, type_text,
};

/// Longest app roster sent to the shell, including pinned entries.
pub const MAX_APPS: usize = 48;
/// Longest window list kept per app; the most recent windows win.
pub const MAX_WINDOWS_PER_APP: usize = 8;
/// Command queue bound. A full queue means the worker is already busy.
const COMMAND_QUEUE: usize = 8;
/// Event queue bound. Snapshots are replaced, never accumulated.
const EVENT_QUEUE: usize = 4;

/// A stable app identity.
///
/// Normal apps use the lowercase executable path; packaged and web apps use
/// `shell:AppsFolder\\<AUMID>`. The value is opaque to the shell.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AppId(String);

impl AppId {
    /// Wrap an already-normalized identity string.
    #[must_use]
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// The identity as a string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AppId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// One top-level window owned by an app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppWindow {
    /// Opaque native window handle. Pass it back to an activation command.
    pub hwnd: i64,
    /// The visible window title at enumeration time.
    pub title: String,
    /// The monitor device name, lowercased (for example `\\\\.\\display1`).
    pub monitor: String,
    /// Whether the window is minimized.
    pub minimized: bool,
}

/// One app in the snapshot, with its windows in foreground/z-order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppEntry {
    /// Stable identity.
    pub id: AppId,
    /// Human-readable app name.
    pub name: String,
    /// Whether the user pinned the app. Stage A has no pin port, so live
    /// entries are always `false`; the headless fixture exercises the flag.
    pub pinned: bool,
    /// Whether the app has at least one open window.
    pub running: bool,
    /// Whether one of this app's windows is the true Win32 foreground window
    /// (`GetForegroundWindow`) at enumeration time.
    pub foreground: bool,
    /// Open windows, most recent first.
    pub windows: Vec<AppWindow>,
    /// The extracted 192 px program icon, or `None` for the view's neutral glyph.
    pub icon: Option<IconImage>,
}

/// A straight-alpha sRGB icon, top row first.
#[derive(Clone, Default)]
pub struct IconImage {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Row-major RGBA bytes.
    pub rgba: Arc<[u8]>,
}

impl IconImage {
    /// Build an icon when the byte length matches `width * height * 4`.
    #[must_use]
    pub fn new(width: u32, height: u32, rgba: impl Into<Arc<[u8]>>) -> Option<Self> {
        let rgba = rgba.into();
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|pixels| pixels.checked_mul(4))?;
        (expected == rgba.len()).then_some(Self {
            width,
            height,
            rgba,
        })
    }

    /// The RGBA bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.rgba
    }

    /// Bytes this icon occupies as RGBA8.
    #[must_use]
    pub fn byte_len(&self) -> usize {
        self.rgba.len()
    }
}

impl fmt::Debug for IconImage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("IconImage")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("bytes", &self.rgba.len())
            .finish()
    }
}

impl PartialEq for IconImage {
    fn eq(&self, other: &Self) -> bool {
        self.width == other.width && self.height == other.height && self.rgba == other.rgba
    }
}

impl Eq for IconImage {}

/// An immutable app roster generated by one enumeration pass.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppsSnapshot {
    /// Apps in first-seen z-order; pinned entries sort first.
    pub apps: Vec<AppEntry>,
    /// Milliseconds since the Unix epoch, or `0` for a deterministic fixture.
    pub generated_at: u64,
    /// Why the roster could not be read, when it could not.
    pub unavailable: Option<String>,
}

impl AppsSnapshot {
    /// Whether the roster names no app.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.apps.is_empty()
    }

    /// The number of apps that currently have a window.
    #[must_use]
    pub fn running_count(&self) -> usize {
        self.apps.iter().filter(|app| app.running).count()
    }

    /// The number of pinned apps.
    #[must_use]
    pub fn pinned_count(&self) -> usize {
        self.apps.iter().filter(|app| app.pinned).count()
    }

    /// The app that owns the true foreground window, when one is present.
    #[must_use]
    pub fn foreground_app(&self) -> Option<&AppEntry> {
        self.apps.iter().find(|app| app.foreground)
    }
}

/// A short UI request handled on the worker thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppsCommand {
    /// Re-read the desktop and send a fresh snapshot.
    Refresh,
    /// Focus the app's most recent window, or minimize it when it is already
    /// foreground. The worker sends the refreshed roster afterwards.
    Activate {
        /// The app whose window is targeted.
        app: AppId,
        /// The opaque window handle from the snapshot.
        hwnd: i64,
    },
    /// Post the window's close request. The app keeps its prompts and may
    /// refuse; the worker always sends the refreshed roster afterwards.
    Close {
        /// The app whose window is targeted.
        app: AppId,
        /// The opaque window handle from the snapshot.
        hwnd: i64,
    },
    /// Stop the worker and release COM on its thread.
    Shutdown,
}

/// What happened after an activation command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActivationReport {
    /// The app that was targeted.
    pub app: AppId,
    /// Whether the press minimized an already-foreground window.
    pub minimized: bool,
}

/// A message from the worker back to the shell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppsEvent {
    /// A fresh or refreshed roster.
    Snapshot(AppsSnapshot),
    /// An activation completed.
    Activated(ActivationReport),
    /// A command or refresh failed; the shell keeps the last good roster.
    Failed(String),
}

/// Why the taskbar port could not complete an operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TaskbarError {
    /// The worker thread could not start or communicate.
    Thread(String),
    /// The OS or the target window refused the request.
    Unavailable(String),
}

impl TaskbarError {
    /// A typed reason for an OS refusal.
    #[must_use]
    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self::Unavailable(reason.into())
    }
}

impl fmt::Display for TaskbarError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Thread(reason) => write!(formatter, "{reason}"),
            Self::Unavailable(reason) => formatter.write_str(reason),
        }
    }
}

impl std::error::Error for TaskbarError {}

/// Start the one app worker and return its bound request channel and events.
///
/// The worker thread ends when the returned request sender is dropped; it owns
/// every Win32 and Shell call, so a caller never enumerates or loads an icon on
/// the UI thread.
///
/// # Errors
///
/// Returns [`TaskbarError::Thread`] when the worker thread cannot start.
pub fn spawn() -> Result<(SyncSender<AppsCommand>, Receiver<AppsEvent>), TaskbarError> {
    let (commands_tx, commands_rx) = mpsc::sync_channel(COMMAND_QUEUE);
    let (events_tx, events_rx) = mpsc::sync_channel(EVENT_QUEUE);
    std::thread::Builder::new()
        .name(String::from("openotch-apps"))
        .spawn(move || worker(commands_rx, events_tx))
        .map_err(|error| {
            TaskbarError::Thread(format!("the app worker thread could not start: {error}"))
        })?;
    Ok((commands_tx, events_rx))
}

/// Enumerate the desktop once on a dedicated thread.
///
/// This is the evidence path for `--apps-dump`; live UI code uses [`spawn`].
///
/// # Errors
///
/// Returns a typed error when the thread cannot start or Windows refuses the
/// enumeration.
pub fn enumerate_snapshot() -> Result<AppsSnapshot, TaskbarError> {
    let (sender, receiver) = mpsc::sync_channel(1);
    std::thread::Builder::new()
        .name(String::from("openotch-apps-dump"))
        .spawn(move || {
            let mut cache = icon_cache::IconCache::new();
            let _ = sender.send(enumerate_with_cache(&mut cache));
        })
        .map_err(|error| {
            TaskbarError::Thread(format!("the app dump thread could not start: {error}"))
        })?;
    receiver.recv().map_err(|_| {
        TaskbarError::Thread(String::from("the app dump thread stopped without a result"))
    })?
}

/// Enumerate once and serialise a JSON snapshot for `openotch --apps-dump`.
///
/// The JSON contains ids, names, window titles, monitors, minimized flags and
/// icon dimensions; it never contains raw pixels.
///
/// # Errors
///
/// Returns a typed error when enumeration fails or JSON encoding fails.
pub fn dump_json() -> Result<String, TaskbarError> {
    let snapshot = enumerate_snapshot()?;
    let apps: Vec<serde_json::Value> = snapshot
        .apps
        .iter()
        .map(|app| {
            let windows: Vec<serde_json::Value> = app
                .windows
                .iter()
                .map(|window| {
                    serde_json::json!({
                        "hwnd": window.hwnd,
                        "title": window.title,
                        "monitor": window.monitor,
                        "minimized": window.minimized,
                    })
                })
                .collect();
            serde_json::json!({
                "id": app.id.as_str(),
                "name": app.name,
                "pinned": app.pinned,
                "running": app.running,
                "windows": windows,
                "icon": app.icon.as_ref().map(|icon| serde_json::json!({
                    "width": icon.width,
                    "height": icon.height,
                })),
            })
        })
        .collect();
    let value = serde_json::json!({
        "generated_at": snapshot.generated_at,
        "unavailable": snapshot.unavailable,
        "apps": apps,
    });
    serde_json::to_string_pretty(&value).map_err(|error| {
        TaskbarError::Unavailable(format!("could not encode the app snapshot: {error}"))
    })
}

/// The worker loop: refresh, activate, refresh, or stop.
fn worker(commands: Receiver<AppsCommand>, events: SyncSender<AppsEvent>) {
    let mut cache = icon_cache::IconCache::new();
    let mut last = AppsSnapshot::default();
    while let Ok(command) = commands.recv() {
        match command {
            AppsCommand::Refresh => refresh(&mut cache, &mut last, &events),
            AppsCommand::Activate { app, hwnd } => {
                match activate::activate_window(hwnd) {
                    Ok(minimized) => {
                        // A full event queue means the shell will refresh again;
                        // dropping the report never changes the OS state.
                        let _ = events
                            .try_send(AppsEvent::Activated(ActivationReport { app, minimized }));
                    }
                    Err(error) => {
                        let _ = events.try_send(AppsEvent::Failed(error.to_string()));
                    }
                }
                refresh(&mut cache, &mut last, &events);
            }
            AppsCommand::Close { app: _app, hwnd } => {
                match activate::close_window(hwnd) {
                    // The refresh below removes the closed app and proves the
                    // request took effect; no separate report is invented.
                    Ok(()) => {}
                    Err(error) => {
                        let _ = events.try_send(AppsEvent::Failed(error.to_string()));
                    }
                }
                refresh(&mut cache, &mut last, &events);
            }
            AppsCommand::Shutdown => break,
        }
    }
}

/// One refresh, keeping the last good roster when this pass fails.
fn refresh(
    cache: &mut icon_cache::IconCache,
    last: &mut AppsSnapshot,
    events: &SyncSender<AppsEvent>,
) {
    match enumerate_with_cache(cache) {
        Ok(snapshot) => {
            *last = snapshot.clone();
            let _ = events.try_send(AppsEvent::Snapshot(snapshot));
        }
        Err(error) => {
            let mut stale = last.clone();
            stale.unavailable = Some(error.to_string());
            let _ = events.try_send(AppsEvent::Snapshot(stale));
        }
    }
}

/// Enumerate the desktop with COM initialised on this thread.
fn enumerate_with_cache(cache: &mut icon_cache::IconCache) -> Result<AppsSnapshot, TaskbarError> {
    let _com = icons::ComGuard::new();
    enumerate::enumerate(cache)
}
