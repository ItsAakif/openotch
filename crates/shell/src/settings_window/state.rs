//! Settings window state and the OS writers it drives.
//!
//! The state is plain data. The view reads it, and the persistence, appbar and
//! startup workers are handed off from the setters so the window never blocks
//! on the registry or the work area.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use openotch_platform::appbar::AppBarError;
use openotch_platform::clipboard::ClipboardWrite;
use openotch_platform::hotkey::HotkeyRegistration;
use openotch_platform::search::{
    FixedDrive, FolderPick, IndexStatus, MAX_FILE_LIMIT, MIN_FILE_LIMIT, SearchEngine,
    SearchSettings, UninstallMode,
};
use openotch_platform::wallpaper::WallpaperFit;
use openotch_ui::rune::{Display, DisplayTarget, OverlayHandle, OverlayPlacement, TextEdit, Tx};
use openotch_ui::{settings_tokens as st, tokens};

use crate::clipboard::ClipboardCount;
use crate::config::{
    AccentSource, BarTheme, MAX_HOVER_LEAVE_DELAY_MS, MAX_HOVER_OPEN_DELAY_MS, OpenTrigger,
    ProgressStyle, SearchAffordance, Settings, Theme, clamp_clipboard_limit,
};
use crate::notch::{CollapsedStyle, DisplayChoice, LastTool, NotchState, PanelTab, Shape, Surface};
use crate::panel::links::SavedLink;

use super::pages::Page;
use super::rows::nav_key;
use super::search::{Hit, SearchIndex};
use super::wallpaper::{
    WallpaperBackend, WallpaperCard, WallpaperLoad, WallpaperLoadPending, WallpaperNotice,
    WallpaperSetPending, WallpaperWriteReply, default_wallpaper_backend,
};

/// How often the settings window checks a pending top-space worker result.
pub(super) const RESERVE_POLL_MS: u64 = 16;
/// How long a first Reset press waits for its confirming second press.
pub const RESET_CONFIRM_MS: u64 = 3_000;
/// How long the `Settings reset` confirmation stays visible.
pub const RESET_NOTICE_MS: u64 = 2_000;

/// The explicit two-press reset state machine.
///
/// A deadline is an absolute frame clock in seconds. `Idle` is the only state
/// that accepts a first press without changing a setting.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ResetState {
    /// Not armed; the next press only arms the action.
    #[default]
    Idle,
    /// Armed until the deadline; a second press resets, the clock cancels.
    Armed {
        /// Absolute frame clock when the arm expires.
        deadline: f64,
    },
    /// The reset happened; the notice clears at `until`.
    Confirmed {
        /// Absolute frame clock when the notice clears.
        until: f64,
    },
}

/// The live display targets built from the current displays list.
///
/// [`DisplayTarget::Id`] values are only valid for the event-loop session that
/// produced them, so these are rebuilt on every live launch. Headless runs use
/// [`Default`], which resolves every choice to the virtual Primary display.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonitorTargets {
    /// The primary display.
    pub primary: DisplayTarget,
    /// The first non-primary display, when the machine has one.
    pub secondary: Option<DisplayTarget>,
    /// The display under the pointer.
    pub follow: DisplayTarget,
}

impl Default for MonitorTargets {
    fn default() -> Self {
        Self {
            primary: DisplayTarget::Primary,
            secondary: None,
            follow: DisplayTarget::UnderPointer,
        }
    }
}

/// Shared live display choice and display list for runtime notch placement.
///
/// The composition root owns one value: the settings path writes the chosen
/// [`DisplayChoice`] and recomputes placement, while the notch's display-change
/// handler replaces the display list and recomputes placement for the current
/// choice.
pub type NotchLive = Arc<Mutex<(DisplayChoice, Vec<Display>)>>;

impl MonitorTargets {
    /// The overlay target for `choice`.
    ///
    /// A stale `Secondary` choice falls back to the primary display instead of
    /// panicking or placing the overlay nowhere.
    pub fn target_for(&self, choice: DisplayChoice) -> DisplayTarget {
        match choice {
            DisplayChoice::Primary => self.primary.clone(),
            DisplayChoice::Secondary => self
                .secondary
                .clone()
                .unwrap_or_else(|| self.primary.clone()),
            DisplayChoice::FollowCursor => self.follow.clone(),
        }
    }

    /// Whether a secondary display exists, so its button can be enabled.
    pub fn has_secondary(&self) -> bool {
        self.secondary.is_some()
    }

    /// Build the live monitor targets from one display list.
    ///
    /// Secondary is the first non-primary display; its id is valid only for
    /// the event-loop session that reported it.
    #[must_use]
    pub fn from_displays(displays: &[Display]) -> Self {
        Self {
            primary: DisplayTarget::Primary,
            secondary: displays
                .iter()
                .find(|display| !display.primary)
                .and_then(|display| display.id.clone())
                .map(DisplayTarget::Id),
            follow: DisplayTarget::UnderPointer,
        }
    }

    /// The notch overlay placement for `choice` against `displays`.
    ///
    /// Primary and Secondary anchor a bounded top-center
    /// [`OverlayPlacement::Rect`] to the chosen display's full bounds, not its
    /// work area: the top AppBar reservation shrinks the work area, while the
    /// flush notch must stay on the display edge. The rect is in display-local
    /// logical points with `x = clamp(center - width / 2, 0, display_width -
    /// width)` and `y = 0`, clamped to a narrower or shorter display. A
    /// missing or offline secondary display falls back to the primary display.
    /// FollowCursor keeps [`OverlayPlacement::FullScreen`] so Rune can move
    /// the overlay between displays of differing widths while keeping it
    /// centered.
    #[must_use]
    pub fn notch_placement(&self, displays: &[Display], choice: DisplayChoice) -> OverlayPlacement {
        match choice {
            DisplayChoice::FollowCursor => OverlayPlacement::FullScreen,
            DisplayChoice::Primary => notch_rect(primary_display(displays)),
            DisplayChoice::Secondary => match (
                displays.iter().find(|display| !display.primary),
                self.secondary.as_ref(),
            ) {
                (Some(display), Some(_)) => notch_rect(Some(display)),
                _ => notch_rect(primary_display(displays)),
            },
        }
    }
}

/// The primary display in `displays`, falling back to the first reported one.
fn primary_display(displays: &[Display]) -> Option<&Display> {
    displays
        .iter()
        .find(|display| display.primary)
        .or_else(|| displays.first())
}

/// A bounded top-center notch rect on `display`'s full bounds, in local points.
fn notch_rect(display: Option<&Display>) -> OverlayPlacement {
    let (display_width, display_height) = match display {
        Some(display) => {
            let scale = if display.scale.is_finite() && display.scale > 0.0 {
                display.scale as f32
            } else {
                1.0
            };
            (
                (display.size.0 as f32 / scale).max(1.0),
                (display.size.1 as f32 / scale).max(1.0),
            )
        }
        None => (tokens::NOTCH_OVERLAY_WIDTH, tokens::NOTCH_OVERLAY_HEIGHT),
    };
    let width = tokens::NOTCH_OVERLAY_WIDTH.clamp(1.0, display_width);
    let height = tokens::NOTCH_OVERLAY_HEIGHT.clamp(1.0, display_height);
    let x = ((display_width - width) / 2.0).max(0.0);
    OverlayPlacement::Rect {
        x,
        y: 0.0,
        width,
        height,
    }
}

/// Clamp the fixed settings window to a monitor work area, in points.
///
/// On a tiny display the window uses the work area minus the margin; the
/// content and nav scroll instead of clipping. The floor never exceeds the
/// available work area, so Rune never rejects the min/max pair.
pub fn clamped_size(work_width: f32, work_height: f32) -> (f32, f32) {
    let avail_w = (work_width - st::WINDOW_MARGIN).max(0.0);
    let avail_h = (work_height - st::WINDOW_MARGIN).max(0.0);
    let width = st::WINDOW_WIDTH.min(avail_w.max(st::WINDOW_MIN_WIDTH.min(avail_w)));
    let height = st::WINDOW_HEIGHT.min(avail_h.max(st::WINDOW_MIN_HEIGHT.min(avail_h)));
    (width, height)
}

/// Applies a top-space reservation change away from the UI thread.
///
/// The live writer starts one short worker; tests use a fake that reports a
/// result without touching the Windows work area.
pub trait AppBarWriter: Send + Sync {
    /// Request `enabled` and deliver the result on `reply`.
    fn apply(&self, enabled: bool, reply: Sender<Result<(), AppBarError>>);
}

/// Live writer: runs [`openotch_platform::appbar::set_enabled`] on a worker.
#[derive(Clone, Copy, Debug, Default)]
pub struct LiveAppBarWriter;

impl AppBarWriter for LiveAppBarWriter {
    fn apply(&self, enabled: bool, reply: Sender<Result<(), AppBarError>>) {
        let worker_reply = reply.clone();
        let spawned = std::thread::Builder::new()
            .name(String::from("openotch-appbar-setting"))
            .spawn(move || {
                let result =
                    openotch_platform::appbar::set_enabled(enabled, tokens::NOTCH_COLLAPSED_HEIGHT);
                // The settings window may have closed; the OS result still stands.
                let _ = worker_reply.send(result);
            });
        if let Err(error) = spawned {
            // The settings window reports and logs the typed failure.
            eprintln!("openotch: top-space worker unavailable: {error}");
            let _ = reply.send(Err(AppBarError::Spawn));
        }
    }
}

/// A top-space request already handed to a worker.
pub struct ReservePending {
    /// The value the user asked for.
    pub next: bool,
    /// The worker's result, settled by [`super::poll`].
    pub reply: Receiver<Result<(), AppBarError>>,
}

/// Applies the Taskbar page to the live [`crate::taskbar`] overlay and work area.
///
/// The window only holds this trait object, so its unit tests never need an
/// `AppHandle`, a GPU surface or the real AppBar. The live implementation owns
/// the optional `OpenotchBar` overlay and starts or closes it without a restart.
pub trait TaskbarWriter: Send + Sync {
    /// Create, show or close the replacing bar for `mode`.
    ///
    /// A live failure is returned so the settings row can stay honest: the
    /// switch reports the reason and does not pretend the mode changed.
    fn set_mode(&self, mode: crate::config::BarMode) -> Result<(), String>;
    /// Re-skin the bar and resolve its accent.
    fn set_theme(&self, theme: BarTheme, resolved: Theme);
    /// Turn the pointer-leave slide-away on or off.
    fn set_auto_hide(&self, enabled: bool);
    /// Draw the bar search entry as a field, an icon, or not at all.
    fn set_search_affordance(&self, affordance: SearchAffordance);
    /// Arrange the controls and apps centred or split.
    fn set_layout(&self, layout: crate::config::TaskbarLayout);
    /// Resize the iOS dock's resting tiles.
    fn set_dock_size(&self, size: crate::config::DockSize);
    /// Keep or drop the Windows tray cluster beside the iOS dock.
    fn set_tray(&self, enabled: bool);
    /// Split the iOS dock into three floating islands, or join the pill.
    fn set_islands(&self, enabled: bool);
    /// Add or remove one surface per connected display.
    fn set_all_displays(&self, enabled: bool);
    /// Record the replacement confirmation without changing the mode.
    fn set_takeover_ack(&self, ack: bool);
    /// Turn the beta acrylic opt-in on or off.
    fn set_acrylic(&self, enabled: bool);
    /// Apply the live accent source, custom bytes and dynamic-tint preference
    /// to every bar surface for the resolved bar theme.
    fn set_accent(
        &self,
        _source: AccentSource,
        _secondary: [u8; 3],
        _dynamic: bool,
        _windows: [u8; 3],
        _resolved: Theme,
    ) {
    }
    /// Start or stop Win-key capture for an active takeover.
    fn set_capture_windows_key(&self, _enabled: bool) {}
    /// The Win-key hook status shown on the Search page; Disabled by default.
    fn win_key_status(&self) -> HotkeyRegistration {
        HotkeyRegistration::Disabled
    }
    /// Turn hover window previews on or off.
    fn set_preview_enabled(&self, _enabled: bool) {}
    /// Set the hover-preview card scale percent (60..=200).
    fn set_preview_size_percent(&self, _percent: u8) {}
    /// Turn middle-click window closing on preview cards on or off.
    fn set_preview_middle_click(&self, _enabled: bool) {}
    /// Record whether a fullscreen foreground window currently hides previews.
    fn set_fullscreen(&self, _fullscreen: bool) {}
    /// Persist and apply the dock's pinned app ids.
    fn set_taskbar_pins(&self, pins: &[String]);
    /// Remove every live taskbar effect, used by the tray Quit path.
    fn shutdown(&self) {
        if let Err(reason) = self.set_mode(crate::config::BarMode::Off) {
            eprintln!("openotch: could not shut down the taskbar: {reason}");
        }
    }
    /// Return the writer to the settings defaults after a Reset.
    fn reset(&self) {
        self.shutdown();
        self.set_theme(BarTheme::default(), Theme::default());
        self.set_layout(crate::config::TaskbarLayout::default());
        self.set_dock_size(crate::config::DockSize::default());
        self.set_islands(true);
        self.set_tray(crate::config::default_taskbar_tray());
        self.set_capture_windows_key(crate::config::default_capture_windows_key());
        self.set_all_displays(true);
        self.set_takeover_ack(false);
        self.set_auto_hide(crate::config::default_taskbar_auto_hide());
        self.set_search_affordance(SearchAffordance::default());
        self.set_acrylic(false);
        self.set_preview_enabled(true);
        self.set_preview_size_percent(crate::config::DEFAULT_PREVIEW_SIZE_PERCENT);
        self.set_preview_middle_click(false);
        self.set_taskbar_pins(&[]);
    }
}

/// Reply from a drive-list request: detected drives or an honest reason.
pub type DriveListReply = Result<Vec<FixedDrive>, String>;
/// Reply from a folder-picker request: a cancelled or picked folder.
pub type PickFolderReply = Result<FolderPick, String>;

/// Applies Search page changes to the live search worker, shortcut and bar.
///
/// The settings window only holds this trait object; tests inject a fake that
/// records calls. The live implementation in the app search host sends
/// `ApplySettings` to the search worker, registers/unregisters the global
/// shortcut and pushes the bar entry mode to every bar surface. `apply`
/// returns the shortcut status the Search page shows. The Search index
/// callbacks deliver worker results on their own threads without blocking the
/// UI; the defaults are honest no-ops for fakes that only record `apply`.
pub trait SearchSettingsApplier: Send + Sync {
    /// Push one normalized settings snapshot and return the shortcut status.
    fn apply(&self, settings: &SearchSettings) -> HotkeyRegistration;

    /// Retry the global shortcut after a conflict or failure.
    fn retry_hotkey(&self, settings: &SearchSettings) -> HotkeyRegistration {
        self.apply(settings)
    }

    /// The shortcut status currently held by the live applier.
    ///
    /// A settings window rebuilt after a retry reads this instead of a
    /// stale startup snapshot.
    fn status(&self, _settings: &SearchSettings) -> HotkeyRegistration {
        HotkeyRegistration::Disabled
    }

    /// Request the detected fixed drives for the Search index page.
    fn list_drives(&self, _reply: Sender<DriveListReply>) {}

    /// Open the native folder picker for Add folder.
    fn pick_folder(&self, _reply: Sender<PickFolderReply>) {}

    /// Force the filename index to rebuild with the current settings.
    fn rebuild_index(&self, _settings: &SearchSettings) {}

    /// Read the latest known index status without blocking, when available.
    fn index_status(&self) -> Option<IndexStatus> {
        None
    }

    /// Tell the live feed whether the Search index page is mounted and visible.
    fn watch_index_status(&self, _watching: bool) {}

    /// Ask the index worker for one fresh status emission.
    fn refresh_index_status(&self) {}
}

/// Writes launch-at-login changes on a short worker thread.
///
/// Present only in a live run. Keeping the OS write out of the view handler
/// means the settings window never blocks on the registry, and tests can drive
/// the toggle without touching the real Run key.
#[derive(Clone, Copy, Debug, Default)]
pub struct StartupWriter;

impl StartupWriter {
    /// Spawn a short worker that writes or removes the current user's Run entry.
    ///
    /// A failure is logged once on stderr; the in-app toggle still reflects the
    /// user's choice because the registry is only its mirror, not its source.
    pub fn apply(self, enabled: bool) {
        let spawned = std::thread::Builder::new()
            .name(String::from("openotch-startup-write"))
            .spawn(move || {
                if let Err(error) = openotch_platform::startup::set_enabled(enabled) {
                    eprintln!("openotch: could not update launch at login: {error}");
                }
            });
        if let Err(error) = spawned {
            eprintln!("openotch: launch-at-login worker unavailable: {error}");
        }
    }
}

/// State for the separate settings window.
pub struct SettingsWindowState {
    /// The silhouette currently selected in this window.
    pub shape: Shape,
    /// The saved Material body preset. The iOS shell always renders glass;
    /// live runs normalize this to [`Surface::Glass`].
    pub surface: Surface,
    /// The shell theme selected in this window.
    pub theme: Theme,
    /// How the collapsed silhouette is drawn.
    pub collapsed_style: CollapsedStyle,
    /// The configured focus timer duration in whole seconds.
    pub timer_duration_secs: u32,
    /// The persisted Shelf file paths, preserved across settings writes.
    pub shelf_files: Vec<PathBuf>,
    /// The persisted Quick links, preserved across settings writes.
    pub links: Vec<SavedLink>,
    /// Where the shell takes its accent from.
    pub accent_source: AccentSource,
    /// The custom accent as straight sRGB bytes.
    pub material_secondary: [u8; 3],
    /// The live Windows accent read at startup, shown by the swatch when the
    /// source follows Windows.
    pub windows_accent: [u8; 3],
    /// The custom accent hex field model.
    pub accent_hex: TextEdit,
    /// The inline invalid-colour message, when the last Apply was rejected.
    pub accent_hex_error: Option<String>,
    /// Whether the surface takes a dynamic tint where the theme supports it.
    pub material_dynamic: bool,
    /// Whether the Win-key hook should capture Win, Win+S and Win+Q during
    /// taskbar takeover.
    pub capture_windows_key: bool,
    /// The last known Win-key hook status shown on the Search page.
    pub capture_status: HotkeyRegistration,
    /// The monitor choice selected in this window.
    pub display: DisplayChoice,
    /// Whether hovering or a press opens the notch.
    pub open_on: OpenTrigger,
    /// Delay before a hover opens the notch, in milliseconds.
    pub hover_open_delay_ms: u32,
    /// Delay before a hover that left collapses the notch, in milliseconds.
    pub hover_leave_delay_ms: u32,
    /// Whether shape motion is instant.
    pub reduce_motion: bool,
    /// Whether the panel restores the last used tool on boot.
    pub remember_last_tool: bool,
    /// The shared remembered tool, read when this window persists any change.
    pub last_tool: LastTool,
    /// Whether the collapsed clock shows seconds.
    pub clock_seconds: bool,
    /// How the Media tab draws its progress bar.
    pub media_progress: ProgressStyle,
    /// How many text clipboard entries stay in memory.
    pub clipboard_limit: u16,
    /// The short Nothing footer name plate, preserved across settings writes.
    pub nothing_name: String,
    /// Search and HyperSearch preferences (D8 defaults; schema 13).
    pub search_settings: SearchSettings,
    /// The live registration status of the HyperSearch shortcut.
    pub hotkey_status: HotkeyRegistration,
    /// Applies Search page changes to live workers; `None` in headless runs.
    pub search_applier: Option<Arc<dyn SearchSettingsApplier>>,
    /// Latest filename index status shown on the Search index page.
    pub index_status: IndexStatus,
    /// Detected fixed local drives: fixture in tests/headless, worker live.
    pub detected_drives: Vec<FixedDrive>,
    /// Why the drive list could not be read, when it failed.
    pub drives_error: Option<String>,
    /// Whether the drive list was requested or supplied by a fixture.
    pub drives_loaded: bool,
    /// Pending drive-list worker reply, settled by `poll` while mounted.
    pub drives_pending: Option<Receiver<DriveListReply>>,
    /// Pending folder-picker worker reply, settled by `poll` while mounted.
    pub pick_pending: Option<Receiver<PickFolderReply>>,
    /// Last Add folder rejection or picker error shown on the page.
    pub pick_error: Option<String>,
    /// Whether the Search index page is mounted, visible and watching status.
    pub index_page_active: bool,
    /// Whether the settings window is visible; headless runs stay visible.
    pub window_visible: bool,
    /// Whether the first hard-drive enable still needs default selection.
    pub pending_default_drives: bool,
    /// Whether the taskbar replacement is enabled. This page does not edit the
    /// bar yet, but it must preserve the saved choice when any other row writes.
    pub taskbar_mode: crate::config::BarMode,
    /// Whether the bar asks for one surface per connected display.
    pub taskbar_all_displays: bool,
    /// Whether the user confirmed replacing the Windows taskbar.
    pub takeover_ack: bool,
    /// Which theme the replacing bar draws.
    pub taskbar_theme: crate::config::BarTheme,
    /// How Start, Search, the apps and the tray are arranged.
    pub taskbar_layout: crate::config::TaskbarLayout,
    /// The iOS dock's resting tile size.
    pub taskbar_dock_size: crate::config::DockSize,
    /// Whether the iOS dock keeps the Windows tray cluster beside it.
    pub taskbar_tray: bool,
    /// Whether the iOS dock is three floating islands.
    pub taskbar_islands: bool,
    /// Whether the bar reserves its own work-area strip.
    pub taskbar_reserve_space: bool,
    /// Whether the bar slides away after the pointer leaves.
    pub taskbar_auto_hide: bool,
    /// How the bar draws its search entry: field, icon or hidden.
    pub taskbar_search_affordance: SearchAffordance,
    /// Beta acrylic opt-in for the glass bar.
    pub taskbar_acrylic: bool,
    /// The dock's persisted pinned app ids, preserved across saves and cleared
    /// by Reset through [`TaskbarWriter::set_taskbar_pins`].
    pub taskbar_pins: Vec<String>,
    /// Pinned Start app ids, preserved across R3 saves until the R5 UI.
    pub start_pins: Vec<String>,
    /// Whether hover window previews are enabled, preserved until R12.
    pub preview_enabled: bool,
    /// Hover-preview scale percent (60..=200), preserved until R12.
    pub preview_size_percent: u8,
    /// Whether middle-clicking a preview closes its window, preserved until R12.
    pub preview_middle_click_close: bool,
    /// Why the last live replacement request was refused, if any.
    ///
    /// The switch stays off on a failure and the row shows this reason instead
    /// of pretending the native taskbar was replaced.
    pub taskbar_error: Option<String>,
    /// The live clipboard entry count shared with the panel; `None` headless.
    pub clipboard_count: Option<ClipboardCount>,
    /// The live display targets built from the displays list.
    pub monitors: MonitorTargets,
    /// Shared live display choice and display list for runtime notch placement.
    ///
    /// The composition root updates the list when displays change; this
    /// window's display choice setter updates the choice, so both recompute the
    /// notch rect from the current geometry. `None` in headless runs and tests.
    pub notch_live: Option<NotchLive>,
    /// Whether launch at login is currently on.
    pub launch_at_startup: bool,
    /// Whether a top strip is reserved below the notch.
    pub reserve_space: bool,
    /// Whether screen captures and recordings leave the notch out.
    pub exclude_from_capture: bool,
    /// The selected page.
    pub page: Page,
    /// The search field model.
    pub search: TextEdit,
    /// The static search index.
    pub search_index: SearchIndex,
    /// The row a search result asked to highlight.
    pub highlight: Option<&'static str>,
    /// Whether the highlight has already armed its clear wake.
    pub highlight_armed: bool,
    /// Forwards a settings change to the persistence worker; `None` in headless runs.
    pub settings_tx: Option<Sender<Settings>>,
    /// Forwards a clipboard write to the live copy worker; `None` in headless runs.
    pub copy_tx: Option<Sender<ClipboardWrite>>,
    /// The two-press reset state shown on Advanced.
    pub reset: ResetState,
    /// Mirrors a change onto the live notch; `None` in headless runs.
    pub overlay: Option<OverlayHandle<NotchState>>,
    /// Applies a launch-at-login change to the OS; `None` in headless runs and tests.
    pub startup: Option<StartupWriter>,
    /// Applies a top-space change to the OS; `None` in headless runs and tests.
    pub appbar: Option<Arc<dyn AppBarWriter>>,
    /// Applies the Taskbar page to the live bar; `None` in headless runs and tests.
    pub taskbar: Option<Arc<dyn TaskbarWriter>>,
    /// A top-space request whose worker result has not arrived yet.
    pub reserve_pending: Option<ReservePending>,
    /// Extra feature gates preserved across saves; all off by default.
    pub extras: crate::config::Extras,
    /// The Extras weather city field model.
    pub weather_city_input: TextEdit,
    /// The Extras GitHub user field model.
    pub github_user_input: TextEdit,
    /// How Windows scales the wallpaper chosen on the Wallpaper page.
    pub wallpaper_fit: WallpaperFit,
    /// The Wallpaper page folder field model.
    pub wallpaper_folder_input: TextEdit,
    /// What the Wallpaper page currently shows for its folder.
    pub wallpaper_load: WallpaperLoad,
    /// Loaded wallpaper picture cards.
    pub wallpaper_cards: Vec<WallpaperCard>,
    /// The desktop wallpaper path marked as current on the grid.
    pub wallpaper_current: Option<PathBuf>,
    /// The last wallpaper status notice: set, or a typed error.
    pub wallpaper_notice: Option<WallpaperNotice>,
    /// Pending folder loader reply, settled by `poll_wallpaper`.
    pub wallpaper_load_pending: Option<WallpaperLoadPending>,
    /// Pending wallpaper setter request, settled by `poll_wallpaper`.
    pub wallpaper_set_pending: Option<WallpaperSetPending>,
    /// Pending fit-registry worker reply, settled by `poll_wallpaper`.
    pub wallpaper_fit_pending: Option<Receiver<WallpaperWriteReply>>,
    /// Wallpaper worker backend; live runs use the platform worker.
    pub wallpaper_backend: Option<Arc<dyn WallpaperBackend>>,
}

impl Default for SettingsWindowState {
    fn default() -> Self {
        Self {
            shape: Shape::default(),
            surface: Surface::default(),
            theme: Theme::default(),
            collapsed_style: crate::config::default_collapsed_style(),
            timer_duration_secs: crate::config::default_timer_duration_secs(),
            shelf_files: Vec::new(),
            links: Vec::new(),
            accent_source: AccentSource::default(),
            material_secondary: crate::config::default_material_secondary(),
            windows_accent: tokens::ACCENT_CYAN_RGB,
            accent_hex: TextEdit::default(),
            accent_hex_error: None,
            material_dynamic: false,
            capture_windows_key: crate::config::default_capture_windows_key(),
            capture_status: HotkeyRegistration::Disabled,
            display: DisplayChoice::default(),
            open_on: OpenTrigger::default(),
            hover_open_delay_ms: crate::config::default_hover_open_delay_ms(),
            hover_leave_delay_ms: crate::config::default_hover_leave_delay_ms(),
            reduce_motion: false,
            remember_last_tool: true,
            last_tool: LastTool::new(),
            clock_seconds: false,
            media_progress: ProgressStyle::Line,
            clipboard_limit: crate::config::DEFAULT_CLIPBOARD_LIMIT,
            nothing_name: String::new(),
            search_settings: SearchSettings::default(),
            hotkey_status: HotkeyRegistration::Disabled,
            search_applier: None,
            index_status: IndexStatus::default(),
            detected_drives: Vec::new(),
            drives_error: None,
            drives_loaded: false,
            drives_pending: None,
            pick_pending: None,
            pick_error: None,
            index_page_active: false,
            window_visible: true,
            pending_default_drives: false,
            taskbar_mode: crate::config::BarMode::default(),
            taskbar_all_displays: true,
            takeover_ack: false,
            taskbar_theme: crate::config::BarTheme::default(),
            taskbar_layout: crate::config::TaskbarLayout::default(),
            taskbar_dock_size: crate::config::DockSize::Medium,
            taskbar_tray: crate::config::default_taskbar_tray(),
            taskbar_islands: true,
            taskbar_reserve_space: false,
            taskbar_auto_hide: true,
            taskbar_search_affordance: SearchAffordance::Field,
            taskbar_acrylic: false,
            taskbar_pins: Vec::new(),
            start_pins: Vec::new(),
            preview_enabled: true,
            preview_size_percent: crate::config::DEFAULT_PREVIEW_SIZE_PERCENT,
            preview_middle_click_close: false,
            taskbar_error: None,
            clipboard_count: None,
            monitors: MonitorTargets::default(),
            notch_live: None,
            launch_at_startup: false,
            reserve_space: false,
            exclude_from_capture: false,
            page: Page::default(),
            search: TextEdit::default(),
            search_index: SearchIndex::default(),
            highlight: None,
            highlight_armed: false,
            settings_tx: None,
            copy_tx: None,
            reset: ResetState::default(),
            overlay: None,
            startup: None,
            appbar: None,
            taskbar: None,
            reserve_pending: None,
            extras: crate::config::Extras::default(),
            weather_city_input: TextEdit::default(),
            github_user_input: TextEdit::default(),
            wallpaper_fit: WallpaperFit::Fill,
            wallpaper_folder_input: TextEdit::default(),
            wallpaper_load: WallpaperLoad::Idle,
            wallpaper_cards: Vec::new(),
            wallpaper_current: None,
            wallpaper_notice: None,
            wallpaper_load_pending: None,
            wallpaper_set_pending: None,
            wallpaper_fit_pending: None,
            wallpaper_backend: default_wallpaper_backend(),
        }
    }
}

/// Zero the Extras flags whose settings rows ship disabled as "coming soon",
/// so they can never be switched on or persisted on from this window.
fn normalize_coming_soon(extras: &mut crate::config::Extras) {
    extras.clipboard_manager = false;
    extras.quick_look = false;
    extras.live_wallpaper = false;
    extras.system_widgets = false;
    extras.weather = false;
    extras.github = false;
    extras.ai_usage = false;
    extras.media_lyrics = false;
    extras.todo = false;
    extras.dock_extras = false;
}

impl SettingsWindowState {
    /// The full settings snapshot this window would persist.
    pub fn current_settings(&self) -> Settings {
        let mut extras = self.extras.clone();
        normalize_coming_soon(&mut extras);
        Settings {
            schema: crate::config::CURRENT_SCHEMA,
            shape: self.shape,
            surface: self.surface,
            theme: self.theme,
            collapsed_style: self.collapsed_style,
            accent_source: self.accent_source,
            material_secondary: self.material_secondary,
            material_dynamic: self.material_dynamic,
            display: self.display,
            launch_at_startup: self.launch_at_startup,
            reserve_space: self.reserve_space,
            exclude_from_capture: self.exclude_from_capture,
            open_on: self.open_on,
            hover_open_delay_ms: self.hover_open_delay_ms,
            hover_leave_delay_ms: self.hover_leave_delay_ms,
            reduce_motion: self.reduce_motion,
            remember_last_tool: self.remember_last_tool,
            last_tool: String::from(self.last_tool.get().key()),
            clock_seconds: self.clock_seconds,
            timer_duration_secs: self.timer_duration_secs,
            shelf_files: self.shelf_files.clone(),
            links: self.links.clone(),
            media_progress: self.media_progress,
            clipboard_limit: self.clipboard_limit,
            nothing_name: self.nothing_name.clone(),
            // Normalized at the single write boundary so reserved fields such
            // as the disabled Windows Search content flag can never persist.
            search: self.search_settings.clone().normalize(),
            taskbar_enabled: !matches!(self.taskbar_mode, crate::config::BarMode::Off),
            taskbar_mode: self.taskbar_mode,
            taskbar_all_displays: self.taskbar_all_displays,
            takeover_ack: self.takeover_ack,
            taskbar_theme: self.taskbar_theme,
            taskbar_layout: self.taskbar_layout,
            taskbar_dock_size: self.taskbar_dock_size,
            taskbar_tray: self.taskbar_tray,
            taskbar_islands: self.taskbar_islands,
            // The reservation is a consequence of auto-hide, not an
            // independent switch. Persist the derived value for older builds.
            taskbar_reserve_space: !self.taskbar_auto_hide,
            taskbar_auto_hide: self.taskbar_auto_hide,
            taskbar_search_affordance: self.taskbar_search_affordance,
            taskbar_search_bar: self.taskbar_search_affordance == SearchAffordance::Field,
            taskbar_acrylic: self.taskbar_acrylic,
            taskbar_pins: self.taskbar_pins.clone(),
            start_pins: self.start_pins.clone(),
            preview_enabled: self.preview_enabled,
            preview_size_percent: self.preview_size_percent,
            preview_middle_click_close: self.preview_middle_click_close,
            capture_windows_key: self.capture_windows_key,
            extras,
        }
    }

    /// The surface the theme actually renders.
    ///
    /// The iOS shell is always glass; the saved surface only applies to the
    /// Material shell. Old files keep their `surface` value on disk, so the field
    /// still deserialises harmlessly, but iOS never shows Black or Graphite.
    pub fn effective_surface(&self) -> Surface {
        if matches!(self.theme, Theme::Ios) {
            Surface::Glass
        } else {
            self.surface
        }
    }

    /// The accent colour shown by the Appearance swatch.
    ///
    /// A custom pick shows its stored bytes; following Windows shows the live
    /// DWM accent read at startup (the deterministic cyan in headless runs).
    #[must_use]
    pub fn accent_color(&self) -> openotch_ui::rune::Color {
        let rgb = if self.accent_source == AccentSource::Custom {
            self.material_secondary
        } else {
            self.windows_accent
        };
        openotch_ui::srgb8(rgb[0], rgb[1], rgb[2])
    }

    /// The trimmed search query.
    pub fn query(&self) -> &str {
        self.search.text.trim()
    }

    /// Clear the query and any highlight without changing the page.
    pub fn clear_search(&mut self) {
        self.search.clear();
        self.highlight = None;
        self.highlight_armed = false;
    }

    /// Open a page, clear the query and drop any highlight.
    ///
    /// Leaving Advanced also cancels an armed reset, as the contract requires.
    /// The Wallpaper page falls back to Extras while its extras gate is off.
    pub fn select_page(&mut self, page: Page) -> bool {
        let page = super::pages::effective_page(page, &self.extras);
        if self.page == Page::Wallpaper && page != Page::Wallpaper {
            self.cancel_wallpaper_work();
        }
        if page != Page::Advanced {
            self.cancel_reset();
        }
        let changed = self.page != page || !self.query().is_empty() || self.highlight.is_some();
        self.page = page;
        self.sync_index_page();
        self.clear_search();
        changed
    }

    /// Navigate to a search hit, focus its nav item and reveal its row.
    pub fn open_hit(&mut self, hit: Hit, tx: &mut Tx) -> bool {
        let page = super::pages::effective_page(hit.page, &self.extras);
        let gated = page != hit.page;
        if self.page == Page::Wallpaper && page != Page::Wallpaper {
            self.cancel_wallpaper_work();
        }
        if page != Page::Advanced {
            self.cancel_reset();
        }
        self.page = page;
        self.sync_index_page();
        self.search.clear();
        self.highlight = if gated { None } else { Some(hit.row) };
        self.highlight_armed = false;
        tx.focus(nav_key(page), true);
        if gated {
            return true;
        }
        tx.scroll_into_view(format!("settings-row-{}", hit.row));
        true
    }

    /// Persist the full current settings once.
    fn persist(&self) {
        if let Some(tx) = &self.settings_tx {
            // The worker may have exited; the in-memory choice still stands.
            let _ = tx.send(self.current_settings());
        }
    }

    /// Select a silhouette, persist it once, and mirror it onto the live notch.
    ///
    /// Choosing the shape already selected is a no-op. A real change sends at
    /// most one [`Settings`] message and updates the overlay directly, so the
    /// notch does not persist the same choice again.
    pub fn set_shape(&mut self, shape: Shape) -> bool {
        if self.shape == shape {
            return false;
        }
        self.shape = shape;
        self.persist();
        if let Some(overlay) = &self.overlay {
            overlay.update(move |state, _| {
                state.shape = shape;
                state.settings.shape = shape;
            });
        }
        true
    }

    /// Select a shell theme, persist it once, and mirror it onto the live notch.
    ///
    /// The iOS shell always renders glass, so selecting it also lands the stored
    /// surface on glass; switching back to Material keeps that value.
    pub fn set_theme(&mut self, theme: Theme) -> bool {
        if self.theme == theme {
            return false;
        }
        self.theme = theme;
        if matches!(theme, Theme::Ios) {
            self.surface = Surface::Glass;
        }
        let surface = self.effective_surface();
        self.persist();
        if let Some(overlay) = &self.overlay {
            overlay.update(move |state, _| {
                state.theme = theme;
                state.surface = surface;
                state.settings.theme = theme;
                state.settings.surface = surface;
            });
        }
        if let Some(taskbar) = &self.taskbar {
            taskbar.set_theme(self.taskbar_theme, self.taskbar_theme.resolve(theme));
        }
        true
    }

    /// Select the collapsed silhouette, persist it once and mirror it onto
    /// the live notch.
    pub fn set_collapsed_style(&mut self, style: CollapsedStyle) -> bool {
        if self.collapsed_style == style {
            return false;
        }
        self.collapsed_style = style;
        self.persist();
        if let Some(overlay) = &self.overlay {
            overlay.update(move |state, _| {
                state.set_collapsed_style(style);
                state.settings.collapsed_style = style;
            });
        }
        true
    }

    /// Select where the shell takes its accent from.
    ///
    /// Every shell accepts the accent, so a press only changes nothing when it
    /// repeats the current source.
    pub fn set_accent_source(&mut self, source: AccentSource) -> bool {
        if self.accent_source == source {
            return false;
        }
        self.accent_source = source;
        self.persist();
        if let Some(overlay) = &self.overlay {
            overlay.update(move |state, _| state.settings.accent_source = source);
        }
        self.sync_taskbar_accent();
        true
    }

    /// Pick a custom accent colour for any shell.
    ///
    /// A pick also selects the custom accent source, so the swatch and the live
    /// notch agree on the colour the user just chose.
    pub fn set_material_secondary(&mut self, rgb: [u8; 3]) -> bool {
        if self.material_secondary == rgb && self.accent_source == AccentSource::Custom {
            return false;
        }
        self.material_secondary = rgb;
        self.accent_source = AccentSource::Custom;
        self.accent_hex_error = None;
        self.persist();
        if let Some(overlay) = &self.overlay {
            overlay.update(move |state, _| {
                state.settings.material_secondary = rgb;
                state.settings.accent_source = AccentSource::Custom;
            });
        }
        self.sync_taskbar_accent();
        true
    }

    /// Toggle the dynamic surface tint where the theme honours it.
    ///
    /// Material and Haze own a tonal body; iOS and Nothing ignore the flag, so
    /// a press there changes nothing and persists nothing.
    pub fn set_material_dynamic(&mut self, tint: bool) -> bool {
        if !self.theme.uses_dynamic_color() || self.material_dynamic == tint {
            return false;
        }
        self.material_dynamic = tint;
        self.persist();
        if let Some(overlay) = &self.overlay {
            overlay.update(move |state, _| state.settings.material_dynamic = tint);
        }
        self.sync_taskbar_accent();
        true
    }

    /// Replace the custom accent hex field text and clear any old error.
    pub fn set_accent_hex_input(&mut self, value: String) -> bool {
        if self.accent_hex.text == value {
            return false;
        }
        self.accent_hex = TextEdit::new(value);
        self.accent_hex_error = None;
        true
    }

    /// Apply the hex field as a custom accent.
    ///
    /// Accepts `#RRGGBB` or `RRGGBB`; an invalid value leaves the accent
    /// untouched and stores an honest inline error. Returns whether the text
    /// was a valid colour and was applied.
    pub fn apply_accent_hex(&mut self) -> bool {
        let Some(rgb) = parse_hex_color(&self.accent_hex.text) else {
            self.accent_hex_error = Some(String::from("Enter a colour as #RRGGBB"));
            return false;
        };
        self.accent_hex_error = None;
        self.set_material_secondary(rgb);
        true
    }

    /// Toggle Win-key capture for Openotch taskbar takeover.
    ///
    /// Persists the choice, mirrors it onto the live notch and asks the taskbar
    /// writer to start or stop the hook immediately.
    pub fn set_capture_windows_key(&mut self, enabled: bool) -> bool {
        if self.capture_windows_key == enabled {
            return false;
        }
        self.capture_windows_key = enabled;
        self.persist();
        if let Some(overlay) = &self.overlay {
            overlay.update(move |state, _| state.settings.capture_windows_key = enabled);
        }
        if let Some(taskbar) = &self.taskbar {
            taskbar.set_capture_windows_key(enabled);
            self.capture_status = taskbar.win_key_status();
        } else {
            self.capture_status = HotkeyRegistration::Disabled;
        }
        true
    }

    /// Push the current accent preference to the live bar surfaces.
    fn sync_taskbar_accent(&self) {
        if let Some(taskbar) = &self.taskbar {
            taskbar.set_accent(
                self.accent_source,
                self.material_secondary,
                self.material_dynamic,
                self.windows_accent,
                self.resolved_bar_theme(),
            );
        }
    }

    /// Re-read the taskbar writer's Win-key hook status after a mode change.
    fn refresh_capture_status(&mut self) {
        self.capture_status = self.win_key_status();
    }

    /// The current Win-key hook status: the live writer when attached, else
    /// the last known status (Disabled in headless runs).
    #[must_use]
    pub fn win_key_status(&self) -> HotkeyRegistration {
        self.taskbar.as_ref().map_or_else(
            || self.capture_status.clone(),
            |taskbar| taskbar.win_key_status(),
        )
    }

    /// Point the live notch at `choice`, recomputing its placement from the
    /// shared display list when the composition root supplied one.
    fn apply_notch_display(&self, overlay: &OverlayHandle<NotchState>, choice: DisplayChoice) {
        let live = self.notch_live.as_ref().map(|shared| {
            let mut live = lock(shared);
            live.0 = choice;
            let targets = MonitorTargets::from_displays(&live.1);
            (
                targets.target_for(choice),
                targets.notch_placement(&live.1, choice),
            )
        });
        if let Some((target, placement)) = live {
            overlay.set_display(target);
            overlay.set_placement(Some(placement));
        } else {
            overlay.set_display(self.monitors.target_for(choice));
        }
        overlay.set_follow_pointer(matches!(choice, DisplayChoice::FollowCursor));
    }

    /// Select a monitor, persist it once, and point the live overlay at it.
    pub fn set_display(&mut self, choice: DisplayChoice) -> bool {
        if choice == DisplayChoice::Secondary && !self.monitors.has_secondary() {
            return false;
        }
        if self.display == choice {
            return false;
        }
        self.display = choice;
        self.persist();
        if let Some(overlay) = &self.overlay {
            self.apply_notch_display(overlay, choice);
            overlay.update(move |state, _| state.settings.display = choice);
        }
        true
    }

    /// Select hover or click opening, persist it once, and mirror it.
    pub fn set_open_on(&mut self, open_on: OpenTrigger) -> bool {
        if self.open_on == open_on {
            return false;
        }
        self.open_on = open_on;
        self.persist();
        if let Some(overlay) = &self.overlay {
            overlay.update(move |state, _| {
                state.open_on = open_on;
                state.settings.open_on = open_on;
            });
        }
        true
    }

    /// Set the hover-open delay, persist it once, and mirror it.
    pub fn set_hover_open_delay_ms(&mut self, value: u32) -> bool {
        let value = value.min(MAX_HOVER_OPEN_DELAY_MS);
        if self.hover_open_delay_ms == value {
            return false;
        }
        self.hover_open_delay_ms = value;
        self.persist();
        if let Some(overlay) = &self.overlay {
            overlay.update(move |state, _| {
                state.hover_open_delay_ms = value;
                state.settings.hover_open_delay_ms = value;
            });
        }
        true
    }

    /// Set the hover-leave delay, persist it once, and mirror it.
    pub fn set_hover_leave_delay_ms(&mut self, value: u32) -> bool {
        let value = value.min(MAX_HOVER_LEAVE_DELAY_MS);
        if self.hover_leave_delay_ms == value {
            return false;
        }
        self.hover_leave_delay_ms = value;
        self.persist();
        if let Some(overlay) = &self.overlay {
            overlay.update(move |state, _| {
                state.hover_leave_delay_ms = value;
                state.settings.hover_leave_delay_ms = value;
            });
        }
        true
    }

    /// Step the open delay by `delta * 20 ms`, capped at 0..=500.
    pub fn step_open_delay(&mut self, delta: i32) -> bool {
        let next = (i64::from(self.hover_open_delay_ms)
            + i64::from(delta) * i64::from(tokens::SETTINGS_STEPPER_STEP_MS))
        .clamp(0, i64::from(tokens::SETTINGS_STEPPER_OPEN_MAX_MS)) as u32;
        self.set_hover_open_delay_ms(next)
    }

    /// Step the close delay by `delta * 20 ms`, capped at 0..=800.
    pub fn step_close_delay(&mut self, delta: i32) -> bool {
        let next = (i64::from(self.hover_leave_delay_ms)
            + i64::from(delta) * i64::from(tokens::SETTINGS_STEPPER_STEP_MS))
        .clamp(0, i64::from(tokens::SETTINGS_STEPPER_CLOSE_MAX_MS)) as u32;
        self.set_hover_leave_delay_ms(next)
    }

    /// Toggle reduced motion, persist it once, and mirror it.
    pub fn set_reduce_motion(&mut self, reduce_motion: bool) -> bool {
        if self.reduce_motion == reduce_motion {
            return false;
        }
        self.reduce_motion = reduce_motion;
        self.persist();
        if let Some(overlay) = &self.overlay {
            overlay.update(move |state, _| {
                state.reduce_motion = reduce_motion;
                state.settings.reduce_motion = reduce_motion;
            });
        }
        true
    }

    /// Toggle last-tool restore, persist it once, and mirror the flag.
    ///
    /// Off leaves the current tab in place and stops the panel's automatic
    /// `last_tool` writes; the shared handle still follows the tab so enabling
    /// again persists the current tool rather than a stale one.
    pub fn set_remember_last_tool(&mut self, remember: bool) -> bool {
        if self.remember_last_tool == remember {
            return false;
        }
        self.remember_last_tool = remember;
        self.persist();
        if let Some(overlay) = &self.overlay {
            overlay.update(move |state, _| {
                state.remember_last_tool = remember;
                state.settings.remember_last_tool = remember;
            });
        }
        true
    }

    /// Toggle the collapsed clock's seconds. This opts into a 1 s repaint.
    pub fn set_clock_seconds(&mut self, seconds: bool) -> bool {
        if self.clock_seconds == seconds {
            return false;
        }
        self.clock_seconds = seconds;
        self.persist();
        if let Some(overlay) = &self.overlay {
            overlay.update(move |state, _| {
                state.clock_seconds = seconds;
                state.settings.clock_seconds = seconds;
                // The next poll rebuilds the label with or without seconds.
                state.clock_hhmm = u16::MAX;
            });
        }
        true
    }

    /// Select how the Media progress bar is drawn, persist it once, and mirror
    /// it onto the running overlay.
    pub fn set_media_progress(&mut self, style: ProgressStyle) -> bool {
        if self.media_progress == style {
            return false;
        }
        self.media_progress = style;
        self.persist();
        if let Some(overlay) = &self.overlay {
            overlay.update(move |state, _| {
                state.media_progress = style;
                state.settings.media_progress = style;
            });
        }
        true
    }

    /// Change the clipboard history limit, persist it once, and trim the live
    /// history immediately.
    pub fn set_clipboard_limit(&mut self, limit: u16) -> bool {
        let limit = clamp_clipboard_limit(limit);
        if self.clipboard_limit == limit {
            return false;
        }
        self.clipboard_limit = limit;
        self.persist();
        if let Some(overlay) = &self.overlay {
            overlay.update(move |state, _| {
                state.clipboard_limit = limit;
                state.settings.clipboard_limit = limit;
                state.clipboard.set_limit(limit);
                state.clipboard_count.set(state.clipboard.len());
            });
        }
        true
    }

    /// Step the clipboard limit by `delta * 10 entries`, capped at 10..=200.
    pub fn step_clipboard_limit(&mut self, delta: i32) -> bool {
        let next = (i64::from(self.clipboard_limit)
            + i64::from(delta) * i64::from(tokens::SETTINGS_STEPPER_CLIPBOARD_STEP))
        .clamp(
            i64::from(crate::config::MIN_CLIPBOARD_LIMIT),
            i64::from(crate::config::MAX_CLIPBOARD_LIMIT),
        ) as u16;
        self.set_clipboard_limit(next)
    }

    /// The live clipboard entry count, or zero in a headless run.
    #[must_use]
    pub fn clipboard_items(&self) -> usize {
        self.clipboard_count.as_ref().map_or(0, ClipboardCount::get)
    }

    /// Empty the panel's clipboard history through the overlay.
    ///
    /// Returns false when the history is already empty, so the page's Clear
    /// button stays disabled.
    pub fn clear_clipboard(&mut self) -> bool {
        if self.clipboard_items() == 0 {
            return false;
        }
        if let Some(overlay) = &self.overlay {
            overlay.update(|state, _| state.clipboard.clear());
        }
        if let Some(count) = &self.clipboard_count {
            count.clear();
        }
        true
    }

    /// The short plain-text block copied by Advanced's diagnostics button.
    ///
    /// It deliberately carries no machine name, user name or file path.
    #[must_use]
    pub fn diagnostics_text(&self) -> String {
        format!(
            "Openotch diagnostics\nVersion: {}\nSchema: {}\nShape: {}\nSurface: {}\nDisplay: {}\nMedia progress: {}\nPlatform: windows",
            env!("CARGO_PKG_VERSION"),
            crate::config::CURRENT_SCHEMA,
            shape_key(self.shape),
            surface_key(self.effective_surface()),
            display_key(self.display),
            progress_key(self.media_progress),
        )
    }

    /// Send the diagnostics block through the live copy worker.
    ///
    /// Returns false when this build has no copy worker, so the button can stay
    /// disabled instead of pretending it copied.
    pub fn copy_diagnostics(&mut self) -> bool {
        let Some(tx) = self.copy_tx.as_ref() else {
            return false;
        };
        // The worker may have exited; the button still reports its best effort.
        let _ = tx.send(ClipboardWrite::Text(self.diagnostics_text()));
        true
    }

    /// The Reset button handler: arm, confirm, or re-arm after the deadline.
    pub fn press_reset(&mut self, tx: &mut Tx) {
        let wake = self.press_reset_at(tx.clock());
        tx.wake_after(wake);
    }

    /// Advance the two-press reset machine at `now`, returning the one wake the
    /// new state needs.
    ///
    /// Tests call this directly; the button handler supplies `Tx::clock`.
    pub fn press_reset_at(&mut self, now: f64) -> Duration {
        match self.reset {
            ResetState::Armed { deadline } if now < deadline => {
                self.apply_default_settings();
                self.reset = ResetState::Confirmed {
                    until: now + (RESET_NOTICE_MS as f64) / 1000.0,
                };
                Duration::from_millis(RESET_NOTICE_MS)
            }
            _ => {
                self.reset = ResetState::Armed {
                    deadline: now + (RESET_CONFIRM_MS as f64) / 1000.0,
                };
                Duration::from_millis(RESET_CONFIRM_MS)
            }
        }
    }

    /// Clear an expired arm or confirmation. Returns whether the visible state
    /// changed, so `poll` only requests a frame when something did.
    pub fn poll_reset(&mut self, now: f64) -> bool {
        let expired = match self.reset {
            ResetState::Armed { deadline } => now >= deadline,
            ResetState::Confirmed { until } => now >= until,
            ResetState::Idle => false,
        };
        if expired {
            self.reset = ResetState::Idle;
        }
        expired
    }

    /// Cancel any armed or confirmed reset, e.g. on Escape or a page change.
    pub fn cancel_reset(&mut self) -> bool {
        if self.reset == ResetState::Idle {
            return false;
        }
        self.reset = ResetState::Idle;
        true
    }

    /// Write and live-apply [`Settings::default`] without touching the page or
    /// the search field, which belong to this window rather than the file.
    fn apply_default_settings(&mut self) {
        // Normalize so the iOS default lands on glass rather than the old black
        // struct default, matching a fresh launch.
        let defaults = Settings::default().normalize();
        self.shape = defaults.shape;
        self.surface = defaults.surface;
        self.theme = defaults.theme;
        self.collapsed_style = defaults.collapsed_style;
        self.timer_duration_secs = defaults.timer_duration_secs;
        self.shelf_files = defaults.shelf_files.clone();
        self.links = defaults.links.clone();
        self.accent_source = defaults.accent_source;
        self.material_secondary = defaults.material_secondary;
        self.material_dynamic = defaults.material_dynamic;
        self.accent_hex = TextEdit::default();
        self.accent_hex_error = None;
        self.capture_windows_key = defaults.capture_windows_key;
        self.display = defaults.display;
        self.open_on = defaults.open_on;
        self.hover_open_delay_ms = defaults.hover_open_delay_ms;
        self.hover_leave_delay_ms = defaults.hover_leave_delay_ms;
        self.reduce_motion = defaults.reduce_motion;
        self.remember_last_tool = defaults.remember_last_tool;
        self.last_tool
            .set(PanelTab::from_key(&defaults.last_tool).unwrap_or_default());
        self.clock_seconds = defaults.clock_seconds;
        self.media_progress = defaults.media_progress;
        self.clipboard_limit = defaults.clipboard_limit;
        self.search_settings = defaults.search.clone();
        self.pending_default_drives = false;
        self.pick_error = None;
        self.launch_at_startup = defaults.launch_at_startup;
        self.reserve_space = defaults.reserve_space;
        self.exclude_from_capture = defaults.exclude_from_capture;
        self.taskbar_mode = defaults.taskbar_mode;
        self.taskbar_all_displays = defaults.taskbar_all_displays;
        self.takeover_ack = defaults.takeover_ack;
        self.taskbar_theme = defaults.taskbar_theme;
        self.taskbar_layout = defaults.taskbar_layout;
        self.taskbar_dock_size = defaults.taskbar_dock_size;
        self.taskbar_tray = defaults.taskbar_tray;
        self.taskbar_islands = defaults.taskbar_islands;
        self.taskbar_reserve_space = !defaults.taskbar_auto_hide;
        self.taskbar_auto_hide = defaults.taskbar_auto_hide;
        self.taskbar_search_affordance = defaults.taskbar_search_affordance;
        self.taskbar_acrylic = defaults.taskbar_acrylic;
        // Start pins and preview settings are preserved across R3 saves; Reset
        // restores the documented defaults instead of carrying them forward.
        self.start_pins = defaults.start_pins.clone();
        self.preview_enabled = defaults.preview_enabled;
        self.preview_size_percent = defaults.preview_size_percent;
        self.preview_middle_click_close = defaults.preview_middle_click_close;
        self.taskbar_pins = defaults.taskbar_pins.clone();
        self.taskbar_error = None;
        self.extras = defaults.extras.clone();
        self.weather_city_input = TextEdit::new(defaults.extras.weather_city.clone());
        self.github_user_input = TextEdit::new(defaults.extras.github_user.clone());
        self.reset_wallpaper();
        if self.page == Page::Wallpaper && !self.extras.wallpaper_picker {
            self.page = Page::Extras;
        }
        self.persist();
        let default_accent = (
            defaults.accent_source,
            defaults.material_secondary,
            defaults.material_dynamic,
            defaults.resolved_bar_theme(),
        );
        if let Some(overlay) = &self.overlay {
            self.apply_notch_display(overlay, defaults.display);
            overlay.set_exclude_from_capture(defaults.exclude_from_capture);
            overlay.update(move |state, _| state.apply_settings(&defaults));
        }
        if let Some(taskbar) = &self.taskbar {
            taskbar.reset();
            taskbar.set_accent(
                default_accent.0,
                default_accent.1,
                default_accent.2,
                self.windows_accent,
                default_accent.3,
            );
        }
        self.refresh_capture_status();
        self.hotkey_status = match &self.search_applier {
            Some(applier) => applier.apply(&self.search_settings),
            None => HotkeyRegistration::Disabled,
        };
    }

    /// Flip launch at login, persist the full settings once, and return the new
    /// value.
    pub fn toggle_startup(&mut self) -> bool {
        self.launch_at_startup = !self.launch_at_startup;
        self.persist();
        let next = self.launch_at_startup;
        if let Some(overlay) = &self.overlay {
            overlay.update(move |state, _| state.settings.launch_at_startup = next);
        }
        self.launch_at_startup
    }

    /// Flip capture exclusion, persist the full settings once, and mirror it onto
    /// the live notch.
    pub fn toggle_capture_exclusion(&mut self) -> bool {
        let next = !self.exclude_from_capture;
        self.exclude_from_capture = next;
        self.persist();
        if let Some(overlay) = &self.overlay {
            overlay.set_exclude_from_capture(next);
            overlay.update(move |state, _| state.settings.exclude_from_capture = next);
        }
        next
    }

    /// Start one top-space change on the writer and park its result for `poll`.
    pub fn begin_toggle_reserve(&mut self) -> bool {
        if self.reserve_pending.is_some() {
            return false;
        }
        let Some(writer) = self.appbar.as_ref() else {
            return false;
        };
        let next = !self.reserve_space;
        let (tx, rx) = mpsc::channel();
        writer.apply(next, tx);
        self.reserve_pending = Some(ReservePending { next, reply: rx });
        true
    }

    /// Apply a worker result that has arrived, returning whether the setting
    /// visibly changed. A failure is logged and leaves the setting untouched.
    pub(super) fn settle_reserve(&mut self) -> bool {
        let Some(pending) = self.reserve_pending.as_ref() else {
            return false;
        };
        let next = pending.next;
        let result = match pending.reply.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err(AppBarError::Worker),
        };
        self.reserve_pending = None;
        match result {
            Ok(()) => {
                self.reserve_space = next;
                self.persist();
                if let Some(overlay) = &self.overlay {
                    overlay.update(move |state, _| state.settings.reserve_space = next);
                }
                true
            }
            Err(error) => {
                eprintln!("openotch: could not update top-space reservation: {error}");
                false
            }
        }
    }

    /// Whether the replacement is actually on.
    ///
    /// The persisted mode is only a preference: it selects a bar once the user
    /// has turned it on, which also records the implicit acknowledgement.
    #[must_use]
    pub fn taskbar_on(&self) -> bool {
        self.taskbar_mode == crate::config::BarMode::Takeover && self.takeover_ack
    }

    /// Turn the replacement on or off.
    ///
    /// Turning it on acknowledges the takeover implicitly, reserves the bottom
    /// strip, hides the native taskbar behind the watchdog and shows the
    /// Openotch bar. Turning it off restores the native taskbar first. The live
    /// writer may refuse; the switch then stays off and
    /// [`Self::takeover_block_reason`] carries the honest reason. The preference
    /// persists even when no live writer exists, so a headless export or a test
    /// still reads the choice.
    pub fn set_taskbar_mode(&mut self, mode: crate::config::BarMode) -> bool {
        use crate::config::BarMode;
        let enabling = mode == BarMode::Takeover;
        if enabling {
            if self.taskbar_on() {
                return false;
            }
            // Every display must be covered before the native taskbar may be
            // hidden. A guard failure is reported by the writer below instead.
            if !self.takeover_selectable() {
                self.taskbar_error = None;
                return false;
            }
            if let Some(taskbar) = &self.taskbar {
                // The live writer reads the acknowledgement before it hides
                // anything, so record it first.
                taskbar.set_takeover_ack(true);
                if let Err(reason) = taskbar.set_mode(BarMode::Takeover) {
                    self.taskbar_mode = BarMode::Off;
                    self.takeover_ack = false;
                    self.taskbar_error = Some(reason);
                    return true;
                }
            }
            self.taskbar_mode = BarMode::Takeover;
            self.takeover_ack = true;
            self.taskbar_error = None;
            self.refresh_capture_status();
            self.persist();
            true
        } else {
            if self.taskbar_mode == BarMode::Off && !self.takeover_ack {
                return false;
            }
            if let Some(taskbar) = &self.taskbar {
                // Restore first: a failed restore keeps the switch on and the
                // bar visible rather than claiming the native taskbar returned.
                if let Err(reason) = taskbar.set_mode(BarMode::Off) {
                    self.taskbar_mode = BarMode::Takeover;
                    self.takeover_ack = true;
                    self.taskbar_error = Some(reason);
                    return true;
                }
                taskbar.set_takeover_ack(false);
            }
            self.taskbar_mode = BarMode::Off;
            self.takeover_ack = false;
            self.taskbar_error = None;
            self.refresh_capture_status();
            self.persist();
            true
        }
    }

    /// Why the replacement cannot run right now, or `None` when it can.
    ///
    /// A guard or restore failure is remembered from the last live attempt. The
    /// acknowledgement itself is implicit in turning the switch on, and the
    /// multi-display rule is the other honest blocker.
    #[must_use]
    pub fn takeover_block_reason(&self) -> Option<&str> {
        if let Some(reason) = self.taskbar_error.as_deref() {
            Some(reason)
        } else if self.monitors.has_secondary() && !self.taskbar_all_displays {
            Some("Replacement needs a bar on every connected display")
        } else {
            None
        }
    }

    /// Whether the replacement environment allows a new attempt.
    ///
    /// A remembered failure does not block a retry; pressing the switch again
    /// runs the live path and either clears or replaces the reason.
    #[must_use]
    pub fn takeover_selectable(&self) -> bool {
        !(self.monitors.has_secondary() && !self.taskbar_all_displays)
    }

    /// Choose whether the bar appears on every connected display.
    ///
    /// A replacement hides the native taskbar on every display, so it may not
    /// be narrowed to one display while active: that would leave a coverless
    /// monitor. The row disables this switch in that state and says why.
    pub fn set_taskbar_all_displays(&mut self, enabled: bool) -> bool {
        if self.taskbar_all_displays == enabled {
            return false;
        }
        if !enabled && self.taskbar_on() && self.monitors.has_secondary() {
            return false;
        }
        self.taskbar_all_displays = enabled;
        self.persist();
        if let Some(taskbar) = &self.taskbar {
            taskbar.set_all_displays(enabled);
            // Re-covering every display can unblock a replacement that was
            // held off by the multi-display rule.
            if enabled && self.taskbar_on() && self.takeover_selectable() {
                let _ = taskbar.set_mode(crate::config::BarMode::Takeover);
            }
        }
        true
    }

    /// Choose the centred or split Windows layout.
    pub fn set_taskbar_layout(&mut self, layout: crate::config::TaskbarLayout) -> bool {
        if self.taskbar_layout == layout {
            return false;
        }
        self.taskbar_layout = layout;
        self.persist();
        if let Some(taskbar) = &self.taskbar {
            taskbar.set_layout(layout);
        }
        true
    }

    /// The shell the bar currently resolves to, including Follow notch.
    #[must_use]
    pub fn resolved_bar_theme(&self) -> Theme {
        self.taskbar_theme.resolve(self.theme)
    }

    /// Choose the iOS dock's resting tile size.
    pub fn set_taskbar_dock_size(&mut self, size: crate::config::DockSize) -> bool {
        if self.taskbar_dock_size == size {
            return false;
        }
        self.taskbar_dock_size = size;
        self.persist();
        if let Some(taskbar) = &self.taskbar {
            taskbar.set_dock_size(size);
        }
        true
    }

    /// Keep or drop the Windows tray cluster beside the iOS dock.
    pub fn set_taskbar_tray(&mut self, enabled: bool) -> bool {
        if self.taskbar_tray == enabled {
            return false;
        }
        self.taskbar_tray = enabled;
        self.persist();
        if let Some(taskbar) = &self.taskbar {
            taskbar.set_tray(enabled);
        }
        true
    }

    /// Split the iOS dock into three floating islands and persist once.
    pub fn set_taskbar_islands(&mut self, enabled: bool) -> bool {
        if self.taskbar_islands == enabled {
            return false;
        }
        self.taskbar_islands = enabled;
        self.persist();
        if let Some(taskbar) = &self.taskbar {
            taskbar.set_islands(enabled);
        }
        true
    }

    /// Select the bar theme, persist once, and re-skin a running bar.
    ///
    /// `FollowNotch` resolves against the notch theme at this moment; changing
    /// the notch theme later re-resolves it through [`Self::set_theme`].
    pub fn set_taskbar_theme(&mut self, theme: BarTheme) -> bool {
        if self.taskbar_theme == theme {
            return false;
        }
        self.taskbar_theme = theme;
        self.persist();
        if let Some(taskbar) = &self.taskbar {
            taskbar.set_theme(theme, theme.resolve(self.theme));
        }
        true
    }

    /// Turn the dock's pointer-leave peek on or off and persist it once.
    ///
    /// Auto-hide owns the reservation: on releases the bottom strip, off keeps
    /// the dock visible and reserves its height. The live writer performs the
    /// AppBar change, so this window never blocks on the work area.
    pub fn set_taskbar_auto_hide(&mut self, enabled: bool) -> bool {
        if self.taskbar_auto_hide == enabled {
            return false;
        }
        self.taskbar_auto_hide = enabled;
        self.taskbar_reserve_space = !enabled;
        self.persist();
        if let Some(taskbar) = &self.taskbar {
            taskbar.set_auto_hide(enabled);
        }
        true
    }

    /// Choose the bar search affordance: field, icon or hidden.
    pub fn set_taskbar_search_affordance(&mut self, affordance: SearchAffordance) -> bool {
        if self.taskbar_search_affordance == affordance {
            return false;
        }
        self.taskbar_search_affordance = affordance;
        self.persist();
        if let Some(taskbar) = &self.taskbar {
            taskbar.set_search_affordance(affordance);
        }
        true
    }

    /// Choose which engine handles the bar search entry.
    ///
    /// Persists the full snapshot and pushes it through the search applier so
    /// the live engine atomic and every bar surface follow.
    pub fn set_search_engine(&mut self, engine: SearchEngine) -> bool {
        if self.search_settings.bar_search_engine == engine {
            return false;
        }
        self.search_settings.bar_search_engine = engine;
        self.hotkey_status = self.apply_search_settings();
        true
    }

    /// Choose how confirmed uninstall actions run; persists and applies once.
    pub fn set_search_uninstall_mode(&mut self, mode: UninstallMode) -> bool {
        if self.search_settings.uninstall_mode == mode {
            return false;
        }
        self.search_settings.uninstall_mode = mode;
        self.hotkey_status = self.apply_search_settings();
        true
    }

    /// Turn the beta acrylic opt-in on or off and persist it once.
    pub fn set_taskbar_acrylic(&mut self, enabled: bool) -> bool {
        if self.taskbar_acrylic == enabled {
            return false;
        }
        self.taskbar_acrylic = enabled;
        self.persist();
        if let Some(taskbar) = &self.taskbar {
            taskbar.set_acrylic(enabled);
        }
        true
    }

    /// Push the current search settings through the writer and live applier.
    pub(super) fn apply_search_settings(&mut self) -> HotkeyRegistration {
        self.search_settings = self.search_settings.clone().normalize();
        self.persist();
        match &self.search_applier {
            Some(applier) => applier.apply(&self.search_settings),
            None => HotkeyRegistration::Disabled,
        }
    }

    /// The shortcut registration status shown on the Search page.
    ///
    /// HyperSearch or the shortcut being off always reads Disabled, even if a
    /// stale live status is still stored.
    #[must_use]
    pub fn effective_hotkey_status(&self) -> HotkeyRegistration {
        if !self.search_settings.hypersearch_enabled
            || !self.search_settings.global_shortcut_enabled
        {
            HotkeyRegistration::Disabled
        } else {
            self.hotkey_status.clone()
        }
    }

    /// Turn HyperSearch on or off; disabling also unregisters the shortcut.
    pub fn set_hypersearch_enabled(&mut self, enabled: bool) -> bool {
        if self.search_settings.hypersearch_enabled == enabled {
            return false;
        }
        self.search_settings.hypersearch_enabled = enabled;
        self.hotkey_status = self.apply_search_settings();
        true
    }

    /// Turn the global Alt+Space shortcut on or off.
    pub fn set_global_shortcut_enabled(&mut self, enabled: bool) -> bool {
        if self.search_settings.global_shortcut_enabled == enabled {
            return false;
        }
        self.search_settings.global_shortcut_enabled = enabled;
        self.hotkey_status = self.apply_search_settings();
        true
    }

    /// Toggle hover window previews, persist once and notify the live bar.
    pub fn set_preview_enabled(&mut self, enabled: bool) -> bool {
        if self.preview_enabled == enabled {
            return false;
        }
        self.preview_enabled = enabled;
        self.persist();
        if let Some(taskbar) = &self.taskbar {
            taskbar.set_preview_enabled(enabled);
        }
        self.mirror_preview_settings();
        true
    }

    /// Set the preview card scale percent, clamped to 60..=200.
    pub fn set_preview_size_percent(&mut self, percent: u8) -> bool {
        let percent = crate::config::clamp_preview_size_percent(percent);
        if self.preview_size_percent == percent {
            return false;
        }
        self.preview_size_percent = percent;
        self.persist();
        if let Some(taskbar) = &self.taskbar {
            taskbar.set_preview_size_percent(percent);
        }
        self.mirror_preview_settings();
        true
    }

    /// Step the preview size by the 10% stepper within 60..=200.
    pub fn step_preview_size(&mut self, delta: i32) -> bool {
        let step = i32::from(crate::config::PREVIEW_SIZE_STEP_PERCENT);
        let next = (i32::from(self.preview_size_percent) + delta * step).clamp(
            i32::from(crate::config::MIN_PREVIEW_SIZE_PERCENT),
            i32::from(crate::config::MAX_PREVIEW_SIZE_PERCENT),
        ) as u8;
        self.set_preview_size_percent(next)
    }

    /// Toggle middle-click closing of preview cards, persist once and notify.
    pub fn set_preview_middle_click(&mut self, enabled: bool) -> bool {
        if self.preview_middle_click_close == enabled {
            return false;
        }
        self.preview_middle_click_close = enabled;
        self.persist();
        if let Some(taskbar) = &self.taskbar {
            taskbar.set_preview_middle_click(enabled);
        }
        self.mirror_preview_settings();
        true
    }

    fn mirror_preview_settings(&self) {
        let enabled = self.preview_enabled;
        let size_percent = self.preview_size_percent;
        let middle_click_close = self.preview_middle_click_close;
        if let Some(overlay) = &self.overlay {
            overlay.update(move |state, _| {
                state.settings.preview_enabled = enabled;
                state.settings.preview_size_percent = size_percent;
                state.settings.preview_middle_click_close = middle_click_close;
            });
        }
    }

    /// Set the Files section limit, clamped to 1..=14.
    pub fn set_search_file_limit(&mut self, limit: u8) -> bool {
        let limit = limit.clamp(MIN_FILE_LIMIT, MAX_FILE_LIMIT);
        if self.search_settings.file_limit == limit {
            return false;
        }
        self.search_settings.file_limit = limit;
        self.hotkey_status = self.apply_search_settings();
        true
    }

    /// Step the Files section limit by one row within 1..=14.
    pub fn step_search_file_limit(&mut self, delta: i32) -> bool {
        let next = (i32::from(self.search_settings.file_limit) + delta)
            .clamp(i32::from(MIN_FILE_LIMIT), i32::from(MAX_FILE_LIMIT)) as u8;
        self.set_search_file_limit(next)
    }

    /// Toggle browser bookmarks in the search corpus.
    pub fn set_search_bookmarks(&mut self, enabled: bool) -> bool {
        if self.search_settings.search_bookmarks == enabled {
            return false;
        }
        self.search_settings.search_bookmarks = enabled;
        self.hotkey_status = self.apply_search_settings();
        true
    }

    /// Toggle Recent rows for an empty query.
    pub fn set_search_show_recent(&mut self, enabled: bool) -> bool {
        if self.search_settings.show_recent_when_empty == enabled {
            return false;
        }
        self.search_settings.show_recent_when_empty = enabled;
        self.hotkey_status = self.apply_search_settings();
        true
    }

    /// Retry the global shortcut after a conflict or registration failure.
    pub fn retry_search_hotkey(&mut self) -> HotkeyRegistration {
        let Some(applier) = &self.search_applier else {
            return self.hotkey_status.clone();
        };
        self.hotkey_status = applier.retry_hotkey(&self.search_settings);
        self.hotkey_status.clone()
    }

    /// Replace the Extras block with a normalized copy, persist once and
    /// mirror it onto the live notch.
    ///
    /// The threshold clamps to 50..=95 and both text fields are trimmed,
    /// stripped of control characters and capped at 64 characters before they
    /// reach the settings writer. A changed text value refreshes its field
    /// model; an unchanged committed value leaves in-progress typing alone.
    pub fn set_extras(&mut self, extras: crate::config::Extras) -> bool {
        let mut next = extras;
        normalize_coming_soon(&mut next);
        next.memory_auto_threshold =
            crate::config::clamp_memory_auto_threshold(next.memory_auto_threshold);
        next.weather_city = crate::config::sanitize_extra_text(&next.weather_city);
        next.github_user = crate::config::sanitize_extra_text(&next.github_user);
        if self.extras == next {
            return false;
        }
        let weather_changed = self.extras.weather_city != next.weather_city;
        let github_changed = self.extras.github_user != next.github_user;
        self.extras = next.clone();
        if weather_changed {
            self.weather_city_input = TextEdit::new(next.weather_city.clone());
        }
        if github_changed {
            self.github_user_input = TextEdit::new(next.github_user.clone());
        }
        if !self.extras.wallpaper_picker {
            self.cancel_wallpaper_work();
            if self.page == Page::Wallpaper {
                self.page = Page::Extras;
            }
        }
        self.persist();
        if let Some(overlay) = &self.overlay {
            overlay.update(move |state, _| {
                state.extras = next.clone();
                state.settings.extras = next.clone();
            });
        }
        true
    }

    /// Edit the Extras block in place and persist once when anything changed.
    pub fn update_extras(&mut self, change: impl FnOnce(&mut crate::config::Extras)) -> bool {
        let mut next = self.extras.clone();
        change(&mut next);
        self.set_extras(next)
    }

    /// Set the memory auto-clean threshold, clamped to 50..=95.
    pub fn set_memory_auto_threshold(&mut self, value: u8) -> bool {
        self.update_extras(|extras| extras.memory_auto_threshold = value)
    }

    /// Step the memory auto-clean threshold by `delta` percentage points.
    pub fn step_memory_auto_threshold(&mut self, delta: i32) -> bool {
        let next = (i32::from(self.extras.memory_auto_threshold) + delta).clamp(
            i32::from(crate::config::MIN_MEMORY_AUTO_THRESHOLD),
            i32::from(crate::config::MAX_MEMORY_AUTO_THRESHOLD),
        ) as u8;
        self.set_memory_auto_threshold(next)
    }

    /// Replace the weather city field model text without committing it.
    pub fn set_weather_city_input(&mut self, value: impl Into<String>) -> bool {
        let value = value.into();
        if self.weather_city_input.text == value {
            return false;
        }
        self.weather_city_input = TextEdit::new(value);
        true
    }

    /// Commit the weather city field: trim, strip controls, cap at 64 and save.
    pub fn commit_weather_city(&mut self) -> bool {
        let mut next = self.extras.clone();
        next.weather_city = self.weather_city_input.text.clone();
        let saved = self.set_extras(next);
        let sanitized = self.extras.weather_city.clone();
        let field_changed = self.weather_city_input.text != sanitized;
        if field_changed {
            self.weather_city_input = TextEdit::new(sanitized);
        }
        saved || field_changed
    }

    /// Replace the GitHub user field model text without committing it.
    pub fn set_github_user_input(&mut self, value: impl Into<String>) -> bool {
        let value = value.into();
        if self.github_user_input.text == value {
            return false;
        }
        self.github_user_input = TextEdit::new(value);
        true
    }

    /// Commit the GitHub user field: trim, strip controls, cap at 64 and save.
    pub fn commit_github_user(&mut self) -> bool {
        let mut next = self.extras.clone();
        next.github_user = self.github_user_input.text.clone();
        let saved = self.set_extras(next);
        let sanitized = self.extras.github_user.clone();
        let field_changed = self.github_user_input.text != sanitized;
        if field_changed {
            self.github_user_input = TextEdit::new(sanitized);
        }
        saved || field_changed
    }
}

/// Lock one mutex without panicking on poisoning.
fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Parse a `#RRGGBB` or `RRGGBB` hex colour into straight sRGB bytes.
pub(super) fn parse_hex_color(raw: &str) -> Option<[u8; 3]> {
    let trimmed = raw.trim();
    let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let mut rgb = [0u8; 3];
    for (index, slot) in rgb.iter_mut().enumerate() {
        let start = index * 2;
        *slot = u8::from_str_radix(&hex[start..start + 2], 16).ok()?;
    }
    Some(rgb)
}

/// The persisted lower-case shape name used in diagnostics.
const fn shape_key(shape: Shape) -> &'static str {
    match shape {
        Shape::Notch => "notch",
        Shape::Island => "island",
    }
}

/// The persisted lower-case surface name used in diagnostics.
const fn surface_key(surface: Surface) -> &'static str {
    match surface {
        Surface::Black => "black",
        Surface::Graphite => "graphite",
        Surface::Glass => "glass",
    }
}

/// The persisted lower-case display name used in diagnostics.
const fn display_key(display: DisplayChoice) -> &'static str {
    match display {
        DisplayChoice::Primary => "primary",
        DisplayChoice::Secondary => "secondary",
        DisplayChoice::FollowCursor => "followcursor",
    }
}

/// The persisted lower-case progress style name used in diagnostics.
const fn progress_key(style: ProgressStyle) -> &'static str {
    match style {
        ProgressStyle::Line => "line",
        ProgressStyle::Segments => "segments",
        ProgressStyle::Slim => "slim",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openotch_ui::rune::NativeDisplayId;

    fn display(position: (i32, i32), size: (u32, u32), scale: f64, primary: bool) -> Display {
        Display {
            id: None,
            name: None,
            position,
            size,
            scale,
            primary,
        }
    }

    fn rect(x: f32, y: f32, width: f32, height: f32) -> OverlayPlacement {
        OverlayPlacement::Rect {
            x,
            y,
            width,
            height,
        }
    }

    fn fake_secondary() -> DisplayTarget {
        DisplayTarget::Native(NativeDisplayId::Windows(42))
    }

    #[test]
    fn notch_placement_centers_the_rect_on_the_primary_display() {
        let displays = [display((0, 0), (1920, 1080), 1.0, true)];
        let targets = MonitorTargets::from_displays(&displays);
        let placement = targets.notch_placement(&displays, DisplayChoice::Primary);
        assert_eq!(
            placement,
            rect(
                (1920.0 - tokens::NOTCH_OVERLAY_WIDTH) / 2.0,
                0.0,
                tokens::NOTCH_OVERLAY_WIDTH,
                tokens::NOTCH_OVERLAY_HEIGHT,
            )
        );
        assert_eq!(
            targets.target_for(DisplayChoice::Primary),
            DisplayTarget::Primary
        );
    }

    #[test]
    fn notch_placement_centers_on_an_offset_secondary_display_in_local_points() {
        // The secondary is 5120 px at 200% = 2560 pt wide and sits left and up
        // in desktop pixels. Rect x/y are display-local points, so the desktop
        // offset never shifts the centered rect.
        let displays = [
            display((0, 0), (1920, 1080), 1.0, true),
            display((-2560, -360), (5120, 2880), 2.0, false),
        ];
        let targets = MonitorTargets {
            primary: DisplayTarget::Primary,
            secondary: Some(fake_secondary()),
            follow: DisplayTarget::UnderPointer,
        };
        assert_eq!(
            targets.notch_placement(&displays, DisplayChoice::Secondary),
            rect(
                (2560.0 - tokens::NOTCH_OVERLAY_WIDTH) / 2.0,
                0.0,
                tokens::NOTCH_OVERLAY_WIDTH,
                tokens::NOTCH_OVERLAY_HEIGHT,
            )
        );
        assert_eq!(
            targets.target_for(DisplayChoice::Secondary),
            fake_secondary()
        );
    }

    #[test]
    fn notch_placement_clamps_to_a_narrow_or_short_display() {
        let narrow = [display((0, 0), (480, 1080), 1.0, true)];
        let narrow_targets = MonitorTargets::from_displays(&narrow);
        assert_eq!(
            narrow_targets.notch_placement(&narrow, DisplayChoice::Primary),
            rect(0.0, 0.0, 480.0, tokens::NOTCH_OVERLAY_HEIGHT)
        );

        let short = [display((0, 0), (1920, 240), 1.0, true)];
        let short_targets = MonitorTargets::from_displays(&short);
        assert_eq!(
            short_targets.notch_placement(&short, DisplayChoice::Primary),
            rect(
                (1920.0 - tokens::NOTCH_OVERLAY_WIDTH) / 2.0,
                0.0,
                tokens::NOTCH_OVERLAY_WIDTH,
                240.0,
            )
        );

        // Logical width follows DPI: 800 px at 200% is 400 pt.
        let scaled = [display((0, 0), (800, 400), 2.0, true)];
        let scaled_targets = MonitorTargets::from_displays(&scaled);
        assert_eq!(
            scaled_targets.notch_placement(&scaled, DisplayChoice::Primary),
            rect(0.0, 0.0, 400.0, 200.0)
        );
    }

    #[test]
    fn notch_placement_falls_back_to_primary_when_secondary_is_absent_or_offline() {
        let primary_only = [display((0, 0), (1920, 1080), 1.0, true)];
        let expected = rect(
            (1920.0 - tokens::NOTCH_OVERLAY_WIDTH) / 2.0,
            0.0,
            tokens::NOTCH_OVERLAY_WIDTH,
            tokens::NOTCH_OVERLAY_HEIGHT,
        );

        // No secondary display reported: targets built from the list resolve to
        // Primary and the rect centers on the primary display.
        let targets = MonitorTargets::from_displays(&primary_only);
        assert!(!targets.has_secondary());
        assert_eq!(
            targets.target_for(DisplayChoice::Secondary),
            DisplayTarget::Primary
        );
        assert_eq!(
            targets.notch_placement(&primary_only, DisplayChoice::Secondary),
            expected
        );

        // A stale secondary target with no matching display also falls back to
        // the primary rect instead of placing a rect on a missing monitor.
        let stale = MonitorTargets {
            primary: DisplayTarget::Primary,
            secondary: Some(fake_secondary()),
            follow: DisplayTarget::UnderPointer,
        };
        assert_eq!(
            stale.notch_placement(&primary_only, DisplayChoice::Secondary),
            expected
        );

        // A secondary display reported without a secondary target entry falls
        // back to primary as well.
        let both = [
            display((0, 0), (1920, 1080), 1.0, true),
            display((1920, 0), (2560, 1440), 1.0, false),
        ];
        assert_eq!(
            MonitorTargets::default().notch_placement(&both, DisplayChoice::Secondary),
            expected
        );
    }

    #[test]
    fn notch_placement_follows_the_cursor_with_a_full_screen_surface() {
        let displays = [display((0, 0), (1920, 1080), 1.0, true)];
        let targets = MonitorTargets::from_displays(&displays);
        assert_eq!(
            targets.notch_placement(&displays, DisplayChoice::FollowCursor),
            OverlayPlacement::FullScreen
        );
        assert_eq!(
            targets.target_for(DisplayChoice::FollowCursor),
            DisplayTarget::UnderPointer
        );
    }
}
