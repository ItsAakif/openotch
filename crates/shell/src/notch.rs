//! The notch shell: two silhouettes, visibility, metrics and the view.
//!
//! The Notch sits flush with the top edge and squares its top corners; the
//! Island floats below the edge with an all-round radius. Both open into the
//! same 680 x 360 panel. Hover opens, leaving collapses unless pinned, and a
//! click opens a collapsed notch transiently without pinning it. The view is
//! pure: it reads state and returns an element tree, with no I/O and no direct
//! platform access.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::Sender;
use std::time::Duration;

use openotch_platform::audio::AudioCommand;
use openotch_platform::brightness::{BrightnessCommand, BrightnessSnapshot};
use openotch_platform::clipboard::ClipboardWrite;
use openotch_platform::clock;
use openotch_platform::media::{MediaCommand, MediaSnapshot};
use openotch_platform::memory_service::MemoryCommand;
use openotch_platform::notifications::{NotificationCommand, NotificationSnapshot};
use openotch_platform::radios::{RadioCommand, RadioSnapshot};
use openotch_platform::taskbar::AppsCommand;
use openotch_ui::art::ArtworkCache;
use openotch_ui::rune::{
    AppSpec, Color, Cx, El, TextEdit, Tx, WindowHandle, col, el, is_headless, row, text,
};
use openotch_ui::theme::{IconSet, ThemeTokens};
use openotch_ui::{components, fonts, tokens};
use serde::{Deserialize, Serialize};

use crate::audio::AudioState;
use crate::calculator::{self, CalculatorState};
use crate::clipboard::{ClipboardCount, ClipboardFilter, ClipboardHistory};
use crate::config::AccentSource;
use crate::config::{OpenTrigger, ProgressStyle, Theme};
use crate::media::MediaState;
use crate::panel::links::SavedLink;
use crate::system::SystemState;
use crate::timer::TimerState;

// The settings contract lives in `config`; the re-export keeps the historical
// `shell::notch::Settings` path working for callers.
pub use crate::config::Settings;

/// How long the poll waits before draining capture worker events again while a
/// screenshot or refresh is still in flight. Only armed while busy.
const CAPTURE_POLL_WAKE_MS: u64 = 120;

/// Which open-panel tab is showing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PanelTab {
    /// The configurable focus countdown, 25 minutes by default.
    #[default]
    Timer,
    /// The current Windows media session.
    Media,
    /// CPU, memory and battery for this machine.
    System,
    /// Output volume and mute controls.
    Controls,
    /// The immediate-execution calculator.
    Calculator,
    /// The iOS Quick links tab: saved pages in memory.
    Links,
    /// The iOS notification history: bounded, currently no port.
    Notifications,
    /// The Shelf: dropped files plus the clipboard history, with open, reveal,
    /// remove, copy, pin and drag-out actions.
    Shelf,
    /// The iOS Calls tab: the mic test and device checks.
    Calls,
    /// Running windows enumerated from the Windows shell.
    Apps,
    /// The gated Quick Launcher & Capture tab: screenshot, quick launch slots
    /// and recent captures. Hidden from the rail unless `extras.capture_tools`
    /// is on.
    Capture,
}

impl PanelTab {
    /// The stable lower-case name persisted as `last_tool`.
    pub const fn key(self) -> &'static str {
        match self {
            PanelTab::Timer => "timer",
            PanelTab::Media => "media",
            PanelTab::System => "system",
            PanelTab::Controls => "controls",
            PanelTab::Calculator => "calculator",
            PanelTab::Links => "links",
            PanelTab::Notifications => "notifications",
            PanelTab::Shelf => "shelf",
            PanelTab::Calls => "calls",
            PanelTab::Apps => "apps",
            PanelTab::Capture => "capture",
        }
    }

    /// Resolve a persisted tool name, or `None` for an unknown name.
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "timer" => Some(PanelTab::Timer),
            "media" => Some(PanelTab::Media),
            "system" => Some(PanelTab::System),
            "controls" => Some(PanelTab::Controls),
            "calculator" => Some(PanelTab::Calculator),
            // The removed More drawer name is stale; callers fall back to Timer.
            // The old iOS names load into their implemented tabs so a saved
            // last-tool choice survives the rename.
            "links" | "globe" => Some(PanelTab::Links),
            "notifications" => Some(PanelTab::Notifications),
            // Clipboard merged into the Shelf; a persisted clipboard choice
            // opens the Shelf, where the clipboard history now lives.
            "shelf" | "folder" | "clipboard" => Some(PanelTab::Shelf),
            "calls" => Some(PanelTab::Calls),
            "apps" => Some(PanelTab::Apps),
            // The gated Capture tab keeps its own name; `apply_settings` and the
            // panel fall back to the theme default while its gate is off.
            "capture" => Some(PanelTab::Capture),
            _ => None,
        }
    }

    /// The stable code shared by [`LastTool`].
    const fn code(self) -> u8 {
        match self {
            PanelTab::Timer => 0,
            PanelTab::Media => 2,
            PanelTab::System => 3,
            PanelTab::Controls => 4,
            PanelTab::Calculator => 5,
            PanelTab::Links => 7,
            PanelTab::Notifications => 8,
            PanelTab::Shelf => 9,
            PanelTab::Calls => 10,
            PanelTab::Apps => 11,
            PanelTab::Capture => 12,
        }
    }

    /// Resolve a shared-memory code.
    fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(PanelTab::Timer),
            2 => Some(PanelTab::Media),
            3 => Some(PanelTab::System),
            4 => Some(PanelTab::Controls),
            5 => Some(PanelTab::Calculator),
            7 => Some(PanelTab::Links),
            8 => Some(PanelTab::Notifications),
            9 => Some(PanelTab::Shelf),
            10 => Some(PanelTab::Calls),
            11 => Some(PanelTab::Apps),
            12 => Some(PanelTab::Capture),
            _ => None,
        }
    }

    /// The tool a theme opens on when no tool has been remembered.
    ///
    /// Material opens on its first rail entry, Timer. iOS opens on Music, the
    /// first entry of its rail. The persisted default name stays `"timer"`; the
    /// mapping happens when settings are applied, so Material keeps its order.
    pub const fn default_for(theme: Theme) -> Self {
        match theme {
            Theme::Ios => PanelTab::Media,
            Theme::Material | Theme::Haze | Theme::Nthing => PanelTab::Timer,
        }
    }
}

/// Which section of the merged Shelf tab is showing.
///
/// The Shelf hosts the dropped files and the clipboard history; the segmented
/// switch remembers the last section only in memory, while `last_tool` keeps
/// persisting the single `"shelf"` tab name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShelfSection {
    /// Dropped files, the drop target and the phone handoff.
    #[default]
    Files,
    /// The bounded clipboard history with copy, pin and drag-out.
    Clipboard,
}

/// The remembered tool shared by the notch and the settings window.
///
/// The panel records a committed tab change into this handle; the settings
/// window reads it when it persists any other field, so a later settings write
/// can never clobber a newer `last_tool`. An atomic keeps the read lock-free on
/// the UI thread.
#[derive(Clone, Debug, Default)]
pub struct LastTool(Arc<AtomicU8>);

impl LastTool {
    /// Create a handle that starts on Timer.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a handle from a persisted tool name, falling back to Timer.
    #[must_use]
    pub fn from_name(name: &str) -> Self {
        let handle = Self::new();
        handle.set(PanelTab::from_key(name).unwrap_or_default());
        handle
    }

    /// The currently remembered tool.
    #[must_use]
    pub fn get(&self) -> PanelTab {
        PanelTab::from_code(self.0.load(Ordering::Relaxed)).unwrap_or_default()
    }

    /// Remember `tab` for the next boot and settings writes.
    pub fn set(&self, tab: PanelTab) {
        self.0.store(tab.code(), Ordering::Relaxed);
    }
}

/// Which silhouette the surface uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    /// Flush with the top edge: square top corners, rounded bottom corners.
    #[default]
    Notch,
    /// The floating rounded island below the top edge.
    Island,
}

/// Which material preset the Material shell uses.
///
/// The iOS shell always renders glass, so this value only reaches the body in
/// the Material shell and in explicit snapshot fixtures. Glass is pure
/// translucency: no blur or material shader.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Surface {
    /// The near-black `#0B0B0C` body.
    #[default]
    Black,
    /// A lighter opaque graphite body.
    Graphite,
    /// A translucent black body at 86% alpha, with no blur.
    Glass,
}

impl Surface {
    /// The notch body fill for this preset.
    pub fn base(self) -> Color {
        match self {
            Surface::Black => tokens::SURFACE_BASE,
            Surface::Graphite => tokens::GRAPHITE_BASE,
            Surface::Glass => tokens::GLASS_BASE,
        }
    }

    /// The opaque base under the body gradient.
    ///
    /// Black and Graphite fill with their bottom colour before the vertical
    /// gradient paints over it. Glass keeps its translucency by leaving the fill
    /// transparent and carrying the 86% alpha in the gradient itself.
    pub fn body_fill(self) -> Color {
        match self {
            Surface::Black => tokens::BODY_BOTTOM_BLACK,
            Surface::Graphite => tokens::BODY_BOTTOM_GRAPHITE,
            Surface::Glass => tokens::TRANSPARENT,
        }
    }

    /// The body's vertical gradient, top to bottom.
    ///
    /// - Black: `#101012` to `#0B0B0C`.
    /// - Graphite: `#1C1C20` to `#0F0F10`.
    /// - Glass: the Black gradient at the 86% body alpha.
    pub fn body_gradient(self) -> (Color, Color) {
        match self {
            Surface::Black => (tokens::BODY_TOP_BLACK, tokens::BODY_BOTTOM_BLACK),
            Surface::Graphite => (tokens::BODY_TOP_GRAPHITE, tokens::BODY_BOTTOM_GRAPHITE),
            Surface::Glass => (
                tokens::BODY_TOP_BLACK.alpha(tokens::GLASS_BASE.a),
                tokens::BODY_BOTTOM_BLACK.alpha(tokens::GLASS_BASE.a),
            ),
        }
    }

    /// The raised fill for this preset.
    pub fn raised(self) -> Color {
        match self {
            Surface::Black => tokens::SURFACE_RAISED,
            Surface::Graphite => tokens::GRAPHITE_RAISED,
            Surface::Glass => tokens::GLASS_RAISED,
        }
    }

    /// The hover and selected fill for this preset.
    pub fn hover(self) -> Color {
        match self {
            Surface::Black => tokens::SURFACE_HOVER,
            Surface::Graphite => tokens::GRAPHITE_HOVER,
            Surface::Glass => tokens::GLASS_HOVER,
        }
    }
}

/// Which monitor the notch overlay is placed on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DisplayChoice {
    /// The primary display.
    #[default]
    Primary,
    /// The first non-primary display; disabled and resolved to Primary when absent.
    Secondary,
    /// The display under the pointer.
    FollowCursor,
}

/// Whether the surface is resting closed or showing the open panel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Visibility {
    /// The thin collapsed bar.
    #[default]
    Collapsed,
    /// The open 680 x 360 panel.
    Open,
}

/// How the collapsed silhouette is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CollapsedStyle {
    /// The full collapsed bar: clock, battery and the running countdown.
    #[default]
    Bar,
    /// Only a small centered line at the top edge with a transparent hover target.
    MinimalLine,
}

/// What the shape reacts to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotchEvent {
    /// The pointer entered (`true`) or left (`false`) the shape after Rune's hover delays.
    Hover(bool),
    /// The pointer left the shape without waiting for the hover leave delay.
    ///
    /// A press clears Rune's pending hover enter and pauses hover until the next
    /// pointer move, so the delayed hover leave never fires for a notch opened by
    /// a press. This raw leave collapses that press-opened transient at once; a
    /// hover-opened notch ignores it and keeps the configured leave delay.
    PointerLeave,
    /// A click on the shape opens a collapsed notch without pinning it.
    /// While the notch is already open, a press changes nothing.
    Press,
    /// The global shortcut asks for the opposite of the current open/collapsed state.
    Toggle,
}

/// Current notch state.
#[derive(Clone)]
pub struct NotchState {
    /// Which silhouette is drawn.
    pub shape: Shape,
    /// Which material preset the notch body uses.
    pub surface: Surface,
    /// Which shell the open panel and collapsed bar draw.
    pub theme: Theme,
    /// The state accent used for rings, progress, operator keys and volume fill.
    ///
    /// Live runs set this from the Windows accent; headless runs keep
    /// [`tokens::ACCENT_CYAN`] so snapshots stay deterministic.
    pub accent: Color,
    /// Collapsed or open.
    pub visibility: Visibility,
    /// Whether the surface is explicitly pinned open.
    pub pinned: bool,
    /// Whether the open notch came from a press and no hover has claimed it yet.
    ///
    /// Cleared when a delayed hover reports the pointer inside, on collapse, and
    /// when the shortcut toggles the notch. While set, the raw pointer leave
    /// collapses the notch without waiting for the delayed hover leave.
    pub transient_open: bool,
    /// Whether the shortcut just closed an open notch and its snooze deadline
    /// still has to be started by [`poll_snooze`].
    pub snooze_pending: bool,
    /// Poll time in seconds when a snooze ends, or `None` when not snoozed.
    ///
    /// While snoozed, hover and press opening are ignored; the shortcut cancels
    /// the snooze and opens the notch.
    pub snoozed_until: Option<f64>,
    /// Whether hovering or a press opens the notch.
    pub open_on: OpenTrigger,
    /// Delay before a hover opens the notch, in milliseconds.
    pub hover_open_delay_ms: u32,
    /// Delay before a hover that left collapses the notch, in milliseconds.
    pub hover_leave_delay_ms: u32,
    /// Whether shape motion is instant.
    pub reduce_motion: bool,
    /// Whether the panel restores [`Self::last_tool`] on boot.
    pub remember_last_tool: bool,
    /// The lower-case tool name the panel last showed.
    pub last_tool: LastTool,
    /// Whether the collapsed clock shows seconds. This is an explicit opt-in to
    /// a one-second repaint; the default keeps the minute wake.
    pub clock_seconds: bool,
    /// How many text clipboard entries stay in memory.
    pub clipboard_limit: u16,
    /// The 12-hour clock text shown in the collapsed bar.
    pub clock_label: String,
    /// The same minute with an `AM`/`PM` suffix, used by the iOS shell.
    pub clock_ampm: String,
    /// The local date under the iOS clock face.
    pub date_label: String,
    /// Packed `hour << 8 | minute` behind `clock_label`; `u16::MAX` forces the
    /// first live poll to take a reading.
    pub clock_hhmm: u16,
    /// The last second rendered when [`Self::clock_seconds`] is on.
    pub clock_second: u8,
    /// The configurable focus countdown shown in the open panel and collapsed bar.
    pub timer: TimerState,
    /// The text clipboard history shown in the Shelf's Clipboard section.
    pub clipboard: ClipboardHistory,
    /// Which clipboard filter the Shelf's Clipboard section shows.
    pub clipboard_filter: ClipboardFilter,
    /// Which Shelf section shows: dropped files or clipboard history.
    pub shelf_section: ShelfSection,
    /// The current Windows media session shown in the Media tab.
    pub media: MediaState,
    /// How the Media tab draws its progress bar.
    pub media_progress: ProgressStyle,
    /// The pending scrub target as a `0.0..=1.0` fraction of the track.
    ///
    /// `Some` while the progress bar is being dragged and after a release until
    /// the worker's next snapshot arrives; the view then draws the knob and
    /// label at this target instead of the playing position. Cleared by
    /// [`Self::apply_media`] on the seek completion, so the next snapshot is the
    /// source of truth again.
    pub media_scrub: Option<f32>,
    /// The Rune image cache that owns uploaded album art; `None` headless.
    pub art_cache: Option<ArtworkCache>,
    /// The uploaded album-art handle drawn behind the collapsed bar and the bleed.
    pub art: Option<openotch_ui::art::Artwork>,
    /// The album art's dominant-colour tint, when [`Self::art`] is present.
    pub palette: Option<[u8; 3]>,
    /// HyperGlass stage 0: the native surface a D3D11 shared texture is pushed
    /// into. `None` elsewhere, so every existing scene keeps its painted body.
    #[cfg(all(feature = "glass-spike", target_os = "windows"))]
    pub glass: Option<openotch_ui::rune::NativeSurface>,
    /// Whether at least one shared frame has been pushed; until then the view
    /// keeps the painted fallback so a failed producer cannot blank the notch.
    #[cfg(all(feature = "glass-spike", target_os = "windows"))]
    pub glass_ready: Arc<std::sync::atomic::AtomicBool>,
    /// Keeps the producer worker and its D3D11 device alive with the state.
    #[cfg(all(feature = "glass-spike", target_os = "windows"))]
    pub glass_spike: Option<Arc<openotch_platform::glass::GlassSpike>>,
    /// The CPU, memory and battery snapshot shown in the System tab.
    pub system: SystemState,
    /// The gated Memory & storage System panel: status, top apps, storage and
    /// the worker channels. Dormant while `extras.memory_panel` is off.
    pub memory_panel: crate::panel::memory::MemoryPanelState,
    /// The gated Quick Launcher & Capture panel: recent captures, notice and
    /// the worker channels. Dormant while `extras.capture_tools` is off.
    pub capture: crate::panel::capture::CapturePanelState,
    /// How the collapsed silhouette is drawn: the full bar or the minimal line.
    pub collapsed_style: CollapsedStyle,
    /// The battery charge shown in the collapsed bar, or `None` when absent.
    pub battery_percent: Option<u8>,
    /// Whether the collapsed bar's battery is charging, when known.
    pub battery_charging: Option<bool>,
    /// The visibility last sampled for battery; a change re-reads the battery.
    pub battery_last_visibility: Option<Visibility>,
    /// Whether the configured timer duration changed and awaits persistence.
    pub timer_duration_dirty: bool,
    /// The output mute state shown in the Controls tab.
    pub audio: AudioState,
    /// The display brightness shown in the Controls tab.
    pub brightness: BrightnessSnapshot,
    /// The Wi-Fi and Bluetooth radios shown in the Controls tab.
    pub radios: RadioSnapshot,
    /// The keypad calculator shown in the Calculator tab.
    pub calculator: CalculatorState,
    /// Which open-panel tab is showing.
    pub panel: PanelTab,
    /// The saved Quick links, validated and bounded by the link book.
    pub links: crate::panel::links::LinkBook,
    /// The files dropped on the Shelf, oldest to newest.
    pub shelf_files: Vec<PathBuf>,
    /// The cached size in bytes for each entry of [`Self::shelf_files`].
    pub shelf_sizes: Vec<u64>,
    /// Whether a file drag is hovering a Shelf drop target.
    pub shelf_hover: bool,
    /// The index of the Shelf file row currently being dragged out.
    pub shelf_dragging: Option<usize>,
    /// Whether a Shelf user edit awaits persistence.
    pub shelf_dirty: bool,
    /// Current page of the Shelf tile layout, five files per page.
    pub shelf_page: usize,
    /// The stable id of the clipboard row currently being dragged out.
    pub clipboard_dragging: Option<u64>,
    /// The local Calls tab mic-test state.
    pub calls: crate::panel::calls::CallsState,
    /// The bounded notification history shown in the Notifications tab.
    pub notifications: crate::panel::notifications::NotificationFeed,
    /// Whether the Notifications tab shows wall-clock times instead of ages.
    pub notifications_clock_times: bool,
    /// Forwards notification refreshes to the worker; `None` in headless runs.
    pub notifications_tx: Option<Sender<NotificationCommand>>,
    /// Clock time of the next notification refresh; `0.0` refreshes on the first poll.
    pub notifications_next_refresh: f64,
    /// Running windows shown by the Apps tab, with their uploaded icons.
    pub apps: crate::panel::apps::AppsState,
    /// Forwards refresh and activation requests to the app worker; `None` headless.
    pub apps_tx: Option<std::sync::mpsc::SyncSender<AppsCommand>>,
    /// The in-progress text in the Nothing footer name plate.
    pub nothing_name: TextEdit,
    /// Whether the Nothing footer name plate is in edit mode.
    pub nothing_name_editing: bool,
    /// The full persisted snapshot used when a committed tab change writes
    /// `last_tool` off the UI thread.
    pub settings: Settings,
    /// Opt-in round-16 feature gates copied from settings.
    pub extras: crate::config::Extras,
    /// Forwards a committed tab change to the settings writer; `None` headless.
    pub settings_tx: Option<Sender<Settings>>,
    /// Shared count of live clipboard entries for the settings page. `None`
    /// headless, where the history starts empty.
    pub clipboard_count: ClipboardCount,
    /// Forwards a clipboard row press to the copy worker; `None` headless.
    pub clipboard_copy_tx: Option<Sender<ClipboardWrite>>,
    /// Forwards media commands to the worker; `None` in headless runs.
    pub media_tx: Option<Sender<MediaCommand>>,
    /// Forwards audio commands to the worker; `None` when it could not start.
    pub audio_tx: Option<Sender<AudioCommand>>,
    /// Forwards brightness commands to the worker; `None` when it could not start.
    pub brightness_tx: Option<Sender<BrightnessCommand>>,
    /// Forwards radio commands to the worker; `None` when it could not start.
    pub radios_tx: Option<Sender<RadioCommand>>,
    /// Clock time of the next media refresh; `0.0` refreshes on the first poll.
    pub media_next_refresh: f64,
    /// Clock time of the next audio refresh; `0.0` refreshes on the first poll.
    pub audio_next_refresh: f64,
    /// Clock time of the next brightness refresh; `0.0` refreshes on the first poll.
    pub brightness_next_refresh: f64,
    /// Clock time of the next radio refresh; `0.0` refreshes on the first poll.
    pub radios_next_refresh: f64,
    /// Clock time of the next system sample; `0.0` samples on the first poll.
    pub system_next_sample: f64,
    /// The separate settings window, when this is a live run; `None` headless.
    pub settings_window: Option<WindowHandle>,
    /// Host opener for the separate settings window; `None` headless.
    ///
    /// Live runs install the lazy opener so every "open settings" control
    /// routes through the same safe create-or-show path. The stored handle is
    /// only a guarded fallback for hosts that attach a window directly.
    pub settings_open: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Headless fixture wallpaper blur sigma; live runs keep `0.0`.
    ///
    /// Glass theme slices pass this to `ui::glass::glass_surface` as the
    /// fixture blur so in-window wallpaper is frosted. Scenes set it through
    /// [`Self::with_fixture_wallpaper`] / [`Self::set_fixture_wallpaper`];
    /// live code leaves it zero and no wallpaper is drawn.
    pub fixture_glass_blur: f32,
    /// Explicit native host-glass override; live views scope the real
    /// `Cx::window_backdrop_supported` answer instead.
    ///
    /// Read [`Self::native_glass_available`] rather than this field so both
    /// explicit fixtures and the live view build are honoured.
    pub native_glass: bool,
}

impl Default for NotchState {
    fn default() -> Self {
        Self {
            shape: Shape::default(),
            surface: Surface::default(),
            theme: Theme::default(),
            accent: tokens::ACCENT_CYAN,
            visibility: Visibility::default(),
            pinned: false,
            transient_open: false,
            snooze_pending: false,
            snoozed_until: None,
            open_on: OpenTrigger::default(),
            hover_open_delay_ms: tokens::HOVER_OPEN_DELAY_MS as u32,
            hover_leave_delay_ms: tokens::HOVER_LEAVE_DELAY_MS as u32,
            reduce_motion: false,
            remember_last_tool: true,
            last_tool: LastTool::new(),
            clock_seconds: false,
            clipboard_limit: crate::config::DEFAULT_CLIPBOARD_LIMIT,
            clock_label: "9:41".to_string(),
            clock_ampm: "9:41 AM".to_string(),
            date_label: "Sunday, December 6".to_string(),
            clock_hhmm: u16::MAX,
            clock_second: 0,
            timer: TimerState::default(),
            clipboard: ClipboardHistory::default(),
            clipboard_filter: ClipboardFilter::default(),
            shelf_section: ShelfSection::default(),
            media: MediaState::default(),
            media_progress: ProgressStyle::Line,
            media_scrub: None,
            art_cache: None,
            art: None,
            palette: None,
            #[cfg(all(feature = "glass-spike", target_os = "windows"))]
            glass: None,
            #[cfg(all(feature = "glass-spike", target_os = "windows"))]
            glass_ready: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            #[cfg(all(feature = "glass-spike", target_os = "windows"))]
            glass_spike: None,
            fixture_glass_blur: 0.0,
            native_glass: false,
            system: SystemState::default(),
            memory_panel: crate::panel::memory::MemoryPanelState::default(),
            capture: crate::panel::capture::CapturePanelState::default(),
            collapsed_style: CollapsedStyle::default(),
            battery_percent: None,
            battery_charging: None,
            battery_last_visibility: None,
            timer_duration_dirty: false,
            audio: AudioState::default(),
            brightness: BrightnessSnapshot::empty(),
            radios: RadioSnapshot::empty(),
            calculator: CalculatorState::default(),
            panel: PanelTab::default_for(Theme::default()),
            links: crate::panel::links::LinkBook::default(),
            shelf_files: Vec::new(),
            shelf_sizes: Vec::new(),
            shelf_hover: false,
            shelf_dragging: None,
            shelf_dirty: false,
            shelf_page: 0,
            clipboard_dragging: None,
            calls: crate::panel::calls::CallsState::default(),
            notifications: crate::panel::notifications::NotificationFeed::default(),
            notifications_clock_times: false,
            notifications_tx: None,
            notifications_next_refresh: 0.0,
            apps: crate::panel::apps::AppsState::default(),
            apps_tx: None,
            nothing_name: TextEdit::default(),
            nothing_name_editing: false,
            settings: Settings::default(),
            extras: crate::config::Extras::default(),
            settings_tx: None,
            clipboard_count: ClipboardCount::default(),
            clipboard_copy_tx: None,
            media_tx: None,
            audio_tx: None,
            brightness_tx: None,
            radios_tx: None,
            media_next_refresh: 0.0,
            audio_next_refresh: 0.0,
            brightness_next_refresh: 0.0,
            radios_next_refresh: 0.0,
            system_next_sample: 0.0,
            settings_window: None,
            settings_open: None,
        }
    }
}

/// The colours and geometry one panel renders with.
///
/// The iOS value is read from the per-run [`Surface`] so the headless Black
/// fixtures and the live Glass shell both keep their exact bytes. The Material
/// value is derived from the active accent and the wallpaper-tint preference.
#[derive(Clone, Copy, Debug)]
pub struct PanelPalette {
    /// The body surface.
    pub surface: Color,
    /// The raised card or row fill.
    pub raised: Color,
    /// The hovered card, row or chip fill.
    pub hover: Color,
    /// The selected control fill (a light tonal container in Material).
    pub selected: Color,
    /// Text and glyphs drawn on [`Self::selected`].
    pub on_selected: Color,
    /// The state accent.
    pub accent: Color,
    /// Primary text and outline glyphs.
    pub outline: Color,
    /// Secondary text and idle glyphs.
    pub outline_secondary: Color,
    /// Faint text for disabled labels and units.
    pub outline_faint: Color,
    /// The rail's unselected glyph colour.
    pub icon_idle: Color,
    /// The progress and slider track.
    pub track: Color,
    /// The card corner radius.
    pub card_radius: f32,
    /// The tile corner radius.
    pub tile_radius: f32,
    /// The chip corner radius.
    pub chip_radius: f32,
    /// The tile height.
    pub tile_height: f32,
    /// Whether Material's no-border rule is active.
    pub no_border: bool,
}

impl NotchState {
    /// The headless fixture blur sigma; zero in live runs.
    #[must_use]
    pub fn fixture_glass(&self) -> f32 {
        self.fixture_glass_blur
    }

    /// Whether host Glass is available for this notch build.
    ///
    /// True for an explicit scene/test override or the live capability scoped
    /// by [`crate::glass::glass_native`] while the view builds. Headless
    /// fixture scenes leave it false and use the dense fallback plus wallpaper.
    #[must_use]
    pub fn native_glass_available(&self) -> bool {
        self.native_glass || crate::glass::current_native_glass()
    }

    /// Opt this state into the headless fixture wallpaper with `blur` sigma.
    ///
    /// Headless fixture scenes call this (or [`Self::with_fixture_wallpaper`]);
    /// the view then draws `scenes::backdrop::fixture_wallpaper()` behind the
    /// overlay and glass surfaces frost it with the same sigma.
    pub fn set_fixture_wallpaper(&mut self, blur: f32) {
        self.fixture_glass_blur = if blur.is_finite() { blur.max(0.0) } else { 0.0 };
        self.native_glass = false;
    }

    /// Builder form of [`Self::set_fixture_wallpaper`].
    #[must_use]
    pub fn with_fixture_wallpaper(mut self, blur: f32) -> Self {
        self.set_fixture_wallpaper(blur);
        self
    }
    /// Ask the host to open the separate settings window.
    ///
    /// The live host installs [`Self::settings_open`], the same lazy opener the
    /// bar's Settings action uses, so a closed or stale window is recreated or
    /// reopened safely. Without an opener the stored handle is only used when
    /// it is attached to a live window; headless state has neither and the
    /// press stays inert.
    pub fn open_settings(&mut self) {
        if let Some(open) = &self.settings_open {
            open();
            return;
        }
        if let Some(window) = &self.settings_window
            && window.display().is_some()
        {
            window.show();
            window.focus();
        }
    }

    /// The accent the Material skin uses: the custom colour when selected,
    /// otherwise the live Windows accent captured at startup.
    #[must_use]
    pub fn resolved_accent(&self) -> Color {
        match self.settings.accent_source {
            AccentSource::Custom => openotch_ui::srgb8(
                self.settings.material_secondary[0],
                self.settings.material_secondary[1],
                self.settings.material_secondary[2],
            ),
            // Nothing keeps its signature red when following Windows; only an
            // explicit custom pick replaces it.
            AccentSource::Windows if self.theme == Theme::Nthing => tokens::NOTHING_ACCENT,
            // iOS Liquid Glass is monochrome: selected pills, slider fills and
            // active tiles use the primary ink instead of the Windows accent.
            AccentSource::Windows if self.theme == Theme::Ios => tokens::TEXT_PRIMARY,
            AccentSource::Windows => self.accent,
        }
    }

    /// The full theme tokens for this state, including the accent tint.
    #[must_use]
    pub fn theme_tokens(&self) -> ThemeTokens {
        let dynamic = self.settings.material_dynamic && self.theme.uses_dynamic_color();
        ThemeTokens::for_accent(self.theme, self.resolved_accent(), dynamic)
    }

    /// The panel palette for this theme.
    #[must_use]
    pub fn palette(&self) -> PanelPalette {
        if matches!(self.theme, Theme::Ios) {
            return PanelPalette {
                surface: openotch_ui::ios_tokens::IOS_PANEL_BASE,
                raised: openotch_ui::ios_tokens::IOS_RAISED_FILL,
                hover: openotch_ui::ios_tokens::IOS_CARD_FILL,
                selected: openotch_ui::ios_tokens::IOS_CHIP_SELECTED,
                on_selected: tokens::PILL_INK,
                accent: self.resolved_accent(),
                outline: tokens::TEXT_PRIMARY,
                outline_secondary: tokens::TEXT_SECONDARY,
                outline_faint: tokens::TEXT_FAINT,
                icon_idle: tokens::RAIL_IDLE,
                track: tokens::TRACK,
                card_radius: tokens::CARD_RADIUS,
                tile_radius: tokens::TILE_RADIUS,
                chip_radius: tokens::CHIP_LABEL_RADIUS,
                tile_height: tokens::TAB_BUTTON_HEIGHT,
                no_border: false,
            };
        }
        let theme = self.theme_tokens();
        PanelPalette {
            surface: theme.surface,
            raised: theme.raised,
            hover: theme.hover,
            selected: theme.selected,
            on_selected: theme.on_selected,
            accent: theme.accent,
            outline: theme.outline,
            outline_secondary: theme.outline_secondary,
            outline_faint: theme.outline_faint,
            icon_idle: theme.outline_secondary,
            track: theme.track,
            card_radius: theme.card_radius,
            tile_radius: theme.tile_radius,
            chip_radius: theme.chip_radius,
            tile_height: theme.tile_height,
            no_border: true,
        }
    }

    /// The body fill and gradient this theme renders with.
    ///
    /// The iOS shell keeps the per-run [`Surface`]; Material and Haze take the
    /// accent-tinted near-black body from their tokens and add the shared sheet
    /// light model in [`view`]. Nothing keeps its flat hairline body.
    #[must_use]
    pub fn body_colors(&self) -> (Color, Color, Color) {
        if matches!(self.theme, Theme::Ios) {
            let (top, bottom) = self.surface.body_gradient();
            return (self.surface.body_fill(), top, bottom);
        }
        let theme = self.theme_tokens();
        (theme.body_fill, theme.body_top, theme.body_bottom)
    }

    /// Copy the persisted appearance, motion, clock and clipboard values onto
    /// the live state.
    ///
    /// The settings window mirrors each field on a commit; this boot call also
    /// restores the last tool when the user asked for it. The view never reads
    /// the file.
    pub fn apply_settings(&mut self, settings: &Settings) {
        self.shape = settings.shape;
        self.surface = settings.surface;
        self.theme = settings.theme;
        self.open_on = settings.open_on;
        self.hover_open_delay_ms = settings.hover_open_delay_ms;
        self.hover_leave_delay_ms = settings.hover_leave_delay_ms;
        self.reduce_motion = settings.reduce_motion;
        self.remember_last_tool = settings.remember_last_tool;
        self.clock_seconds = settings.clock_seconds;
        self.clipboard_limit = settings.clipboard_limit;
        self.media_progress = settings.media_progress;
        // The persisted default name is "timer". Mapping that default through
        // the theme gives Material Timer and iOS Music; any explicit non-default
        // tool still wins, so a remembered choice is never overridden. The
        // removed "more" tool falls back to Clock/Timer, and the persisted
        // "clipboard" tool resolves to the Shelf where clipboard history lives.
        let tab = match PanelTab::from_key(&settings.last_tool) {
            Some(PanelTab::Timer) => PanelTab::default_for(settings.theme),
            // The gated Capture tab falls back to the theme default while its
            // gate is off, so a remembered capture choice never opens a tab
            // that is hidden from the rail.
            Some(PanelTab::Capture) if !settings.extras.capture_tools => {
                PanelTab::default_for(settings.theme)
            }
            Some(tab) => tab,
            None if settings.last_tool == "more" => PanelTab::Timer,
            None => PanelTab::default_for(settings.theme),
        };
        self.last_tool.set(tab);
        self.clipboard.set_limit(settings.clipboard_limit);
        self.set_collapsed_style(settings.collapsed_style);
        self.set_timer_duration_secs(settings.timer_duration_secs);
        self.set_links(settings.links.clone());
        self.set_shelf_files(settings.shelf_files.clone());
        if !self.nothing_name_editing {
            self.nothing_name = TextEdit::new(settings.nothing_name.clone());
        }
        self.settings.clone_from(settings);
        self.extras = settings.extras.clone();
        // Force the next poll to rebuild the clock text with or without seconds.
        self.clock_hhmm = u16::MAX;
        if settings.remember_last_tool {
            self.panel = tab;
        }
    }

    /// Record a committed tab change and queue the one atomic settings write.
    ///
    /// Called from `poll`, not from the view: a press changes `panel` and the
    /// next frame records it once. The in-memory handle always follows the tab
    /// so a later settings write stays correct, but the disk write is queued
    /// only while `remember_last_tool` is on. Hover, scroll and repeated frames
    /// with the same tab write nothing.
    pub fn record_last_tool(&mut self) {
        if self.last_tool.get() == self.panel {
            return;
        }
        self.last_tool.set(self.panel);
        self.settings.last_tool = String::from(self.panel.key());
        if !self.remember_last_tool {
            return;
        }
        if let Some(tx) = &self.settings_tx {
            // The writer thread may have exited; the in-memory tab still stands.
            let _ = tx.send(self.settings.clone());
        }
    }

    /// Enter the inline Nothing name-plate editor.
    pub fn begin_nothing_name(&mut self) {
        self.nothing_name = TextEdit::new(self.settings.nothing_name.clone());
        self.nothing_name_editing = true;
    }

    /// Commit the Nothing name plate, clamp it and queue the one settings write.
    ///
    /// An empty value is valid and keeps the default "NOTHING" wordmark. The
    /// in-memory settings always follow the visible plate, but the disk write
    /// only happens when a writer is installed (live runs).
    pub fn commit_nothing_name(&mut self) {
        let value = crate::config::clamp_nothing_name(&self.nothing_name.text);
        self.nothing_name_editing = false;
        if self.settings.nothing_name == value {
            return;
        }
        self.settings.nothing_name = value;
        if let Some(tx) = &self.settings_tx {
            let _ = tx.send(self.settings.clone());
        }
    }

    /// Apply one media snapshot, uploading its artwork at most once per track.
    ///
    /// The platform worker shares the same `Arc` for repeated snapshots of one
    /// track, so a one-second refresh uploads nothing and keeps the current
    /// handle. A different buffer, or no artwork, replaces or clears it. The
    /// visible [`MediaState`] is applied last so a failed upload still shows the
    /// track text.
    pub fn apply_media(&mut self, snapshot: MediaSnapshot) {
        let (art, palette) = match (&snapshot.artwork, &self.art_cache) {
            (Some(artwork), Some(cache)) => (
                Some(cache.upload(artwork.width, artwork.height, artwork.rgba.clone())),
                Some(artwork.accent),
            ),
            _ => (None, None),
        };
        self.art = art;
        self.palette = palette;
        self.media.apply(snapshot);
        // The worker sends exactly one snapshot per command, so a snapshot that
        // arrives after a release is the seek completion: it replaces the
        // optimistic scrub target with the real session state.
        self.media_scrub = None;
    }

    /// Apply one notification snapshot, reusing app-logo uploads by buffer.
    ///
    /// The platform shares one `Arc` per app logo, so a repeat refresh uploads
    /// nothing. Denied or unspecified access keeps the exact reason for the
    /// panel's honest empty state. Returns whether a visible row changed.
    pub fn apply_notifications(&mut self, snapshot: NotificationSnapshot) -> bool {
        self.notifications.apply(snapshot, self.art_cache.as_ref())
    }

    /// Record the system battery for the collapsed bar.
    ///
    /// Called on the clock's minute wake, on a visibility transition and when
    /// collapsing, so the bar never samples the battery on its own. Returns
    /// whether the visible pill changed.
    pub fn set_battery(&mut self, percent: Option<u8>, charging: Option<bool>) -> bool {
        if self.battery_percent == percent && self.battery_charging == charging {
            return false;
        }
        self.battery_percent = percent;
        self.battery_charging = charging;
        true
    }

    /// How the collapsed silhouette is drawn.
    #[must_use]
    pub fn collapsed_style(&self) -> CollapsedStyle {
        self.collapsed_style
    }

    /// Choose the collapsed silhouette; returns whether the visible style changed.
    pub fn set_collapsed_style(&mut self, style: CollapsedStyle) -> bool {
        if self.collapsed_style == style {
            return false;
        }
        self.collapsed_style = style;
        true
    }

    /// The silhouette metrics for this state, including the minimal-line style.
    #[must_use]
    pub fn metrics(&self) -> NotchMetrics {
        metrics_for_style(self.collapsed_style, self.shape, self.visibility)
    }

    /// Whether automatic opening is suppressed by a snooze.
    ///
    /// True from the shortcut that closes an open notch until [`poll_snooze`]
    /// expires its deadline or the shortcut cancels it.
    #[must_use]
    pub fn is_snoozed(&self) -> bool {
        self.snooze_pending || self.snoozed_until.is_some()
    }

    /// The configured timer duration in whole seconds (60..=10800).
    #[must_use]
    pub fn timer_duration_secs(&self) -> u32 {
        self.timer.duration_secs()
    }

    /// Change the configured timer duration, clamped to 1..=180 whole minutes.
    ///
    /// The countdown resets to the new paused duration. This is the restore and
    /// settings-apply entry point, so it never marks the duration dirty; the
    /// panel stepper's [`Self::add_timer_minutes`] arms persistence.
    pub fn set_timer_duration_secs(&mut self, secs: u32) -> bool {
        self.timer.set_duration(secs)
    }

    /// Add `delta` minutes to the configured duration, clamped to 1..=180.
    ///
    /// Used by the panel stepper; a visible change arms the duration dirty hook.
    pub fn add_timer_minutes(&mut self, delta: i32) -> bool {
        let changed = self.timer.add_minutes(delta);
        if changed {
            self.timer_duration_dirty = true;
        }
        changed
    }

    /// Take the pending timer-duration edit signal once, for persistence.
    pub fn take_timer_duration_dirty(&mut self) -> bool {
        std::mem::take(&mut self.timer_duration_dirty)
    }

    /// The saved links as persisted `(title, url)` data, newest first.
    #[must_use]
    pub fn links_snapshot(&self) -> Vec<SavedLink> {
        self.links.snapshot()
    }

    /// Restore saved links from persistence, sanitising and bounding them.
    ///
    /// Restoring is not a user edit; invalid URLs and duplicates are dropped.
    pub fn set_links(&mut self, links: Vec<SavedLink>) -> bool {
        self.links.restore(links)
    }

    /// Add one validated link from the runtime API.
    pub fn add_link(&mut self, url: &str, title: Option<&str>) -> bool {
        self.links.add(url, title)
    }

    /// Edit one saved link's address and title; invalid URLs are rejected.
    pub fn edit_link(&mut self, index: usize, url: &str, title: Option<&str>) -> bool {
        self.links.edit(index, url, title)
    }

    /// Change one saved link's title; an empty title falls back to the host.
    pub fn set_link_title(&mut self, index: usize, title: &str) -> bool {
        self.links.set_title(index, title)
    }

    /// Remove the saved link at `index`.
    pub fn remove_link(&mut self, index: usize) -> bool {
        self.links.remove(index)
    }

    /// Take the pending links edit signal once, for persistence.
    pub fn take_links_dirty(&mut self) -> bool {
        self.links.take_dirty()
    }

    /// The Shelf file paths in drop order.
    #[must_use]
    pub fn shelf_files(&self) -> Vec<PathBuf> {
        self.shelf_files.clone()
    }

    /// Restore the Shelf from persisted paths, dropping missing files,
    /// directories and duplicates and bounding the list.
    ///
    /// Restoring is not a user edit and never marks the Shelf dirty.
    pub fn set_shelf_files(&mut self, files: Vec<PathBuf>) -> bool {
        let mut paths = Vec::new();
        let mut sizes = Vec::new();
        for path in files {
            if paths.len() >= crate::panel::shelf::MAX_SHELF_FILES {
                break;
            }
            if paths.iter().any(|existing| existing == &path) {
                continue;
            }
            let Some((path, _name, size)) = crate::panel::shelf::inspect_file(&path) else {
                continue;
            };
            paths.push(path);
            sizes.push(size);
        }
        if paths == self.shelf_files && sizes == self.shelf_sizes {
            return false;
        }
        self.shelf_files = paths;
        self.shelf_sizes = sizes;
        self.shelf_page =
            crate::panel::shelf::clamp_shelf_page(self.shelf_page, self.shelf_files.len());
        true
    }

    /// Add dropped files, keeping existing regular files, deduplicating and
    /// bounding the list. Returns how many files were added and marks the Shelf
    /// dirty when at least one was added.
    pub fn add_shelf_files(&mut self, files: &[PathBuf]) -> usize {
        let mut added = 0;
        for path in files {
            if self.shelf_files.len() >= crate::panel::shelf::MAX_SHELF_FILES {
                break;
            }
            if self.shelf_files.iter().any(|existing| existing == path) {
                continue;
            }
            let Some((path, _name, size)) = crate::panel::shelf::inspect_file(path) else {
                continue;
            };
            self.shelf_files.push(path);
            self.shelf_sizes.push(size);
            added += 1;
        }
        if added > 0 {
            self.shelf_dirty = true;
            self.shelf_page =
                crate::panel::shelf::clamp_shelf_page(self.shelf_page, self.shelf_files.len());
        }
        added
    }

    /// Remove the Shelf file at `index`, returning whether one was removed.
    pub fn remove_shelf_file(&mut self, index: usize) -> bool {
        if index >= self.shelf_files.len() {
            return false;
        }
        self.shelf_files.remove(index);
        if index < self.shelf_sizes.len() {
            self.shelf_sizes.remove(index);
        }
        match self.shelf_dragging {
            Some(dragging) if dragging == index => self.shelf_dragging = None,
            Some(dragging) if dragging > index => self.shelf_dragging = Some(dragging - 1),
            _ => {}
        }
        self.shelf_page =
            crate::panel::shelf::clamp_shelf_page(self.shelf_page, self.shelf_files.len());
        self.shelf_dirty = true;
        true
    }

    /// Remove every Shelf file, returning whether the Shelf had any.
    pub fn clear_shelf_files(&mut self) -> bool {
        if self.shelf_files.is_empty() {
            return false;
        }
        self.shelf_files.clear();
        self.shelf_sizes.clear();
        self.shelf_dragging = None;
        self.shelf_page = 0;
        self.shelf_dirty = true;
        true
    }

    /// Take the pending Shelf edit signal once, for persistence.
    pub fn take_shelf_dirty(&mut self) -> bool {
        std::mem::take(&mut self.shelf_dirty)
    }
}

impl calculator::CalculatorHost for NotchState {
    fn calculator_mut(&mut self) -> &mut CalculatorState {
        &mut self.calculator
    }
}

/// Size, bottom radius and top gap of the shape in points.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NotchMetrics {
    /// Width in points.
    pub width: f32,
    /// Height in points.
    pub height: f32,
    /// Bottom corner radius in points (all corners for the Island).
    pub radius: f32,
    /// Distance from the top edge in points.
    pub top_gap: f32,
}

/// Apply one input event to `state` and report whether the visible shape changed.
///
/// Pure: it never reads the clock or performs I/O. Rune supplies the hover
/// delays and its own virtual clock. A press opens a collapsed notch
/// transiently without pinning it. The global shortcut sends
/// [`NotchEvent::Toggle`]: it opens a collapsed notch, and closing an open
/// notch snoozes automatic opening until [`poll_snooze`] expires the deadline.
/// While snoozed, hover and press opening are ignored; the shortcut cancels the
/// snooze and opens the notch.
pub fn step(state: &mut NotchState, event: NotchEvent) -> bool {
    let before = state.visibility;
    match event {
        // Click mode previews nothing on hover; a press still opens the notch
        // transiently. A completed hover claims a press-opened transient. A
        // snoozed notch ignores hover opening.
        NotchEvent::Hover(true) if state.open_on == OpenTrigger::Hover && !state.is_snoozed() => {
            state.visibility = Visibility::Open;
            state.transient_open = false;
        }
        NotchEvent::Hover(true) => {}
        // A pinned surface stays open when the pointer leaves; unpinning lets the
        // next leave decide, and unpinning while the pointer is inside stays open.
        NotchEvent::Hover(false) if !state.pinned => {
            state.visibility = Visibility::Collapsed;
            state.transient_open = false;
        }
        NotchEvent::Hover(false) => {}
        // The raw pointer leave only ends a press-opened transient; hover-opened
        // and pinned shapes keep the configured leave delay.
        NotchEvent::PointerLeave => {
            let transient = state.transient_open;
            state.transient_open = false;
            if transient && !state.pinned {
                state.visibility = Visibility::Collapsed;
            }
        }
        // A shape press opens a collapsed notch without pinning it; while open
        // or snoozed it is a no-op. Leaving or the shortcut still collapses it
        // as usual.
        NotchEvent::Press if state.visibility == Visibility::Collapsed && !state.is_snoozed() => {
            state.visibility = Visibility::Open;
            state.transient_open = true;
        }
        NotchEvent::Press => {}
        // The shortcut is an explicit open/collapse, not a pin: it always
        // produces a visible change and clears a stale pin so a collapsed
        // notch cannot be held open by one. Closing an open notch arms the
        // snooze so the top edge stays usable; pressing it again while snoozed
        // cancels the snooze and opens the notch.
        NotchEvent::Toggle => {
            state.pinned = false;
            state.transient_open = false;
            if state.is_snoozed() {
                state.snooze_pending = false;
                state.snoozed_until = None;
                state.visibility = Visibility::Open;
            } else if state.visibility == Visibility::Open {
                state.visibility = Visibility::Collapsed;
                state.snooze_pending = true;
            } else {
                state.visibility = Visibility::Open;
            }
        }
    }
    state.visibility != before
}

/// Collapse an unpinned notch because its overlay is no longer on screen.
///
/// A hidden overlay never receives the hover leave that would collapse the
/// notch, so the visibility policy calls this before hiding. A pinned notch
/// keeps its open state: the pin is an explicit state flag, and hiding the
/// overlay (a fullscreen app or the tray) must not silently unpin it. Returns
/// whether the visible shape changed.
#[must_use]
pub fn collapse_unpinned(state: &mut NotchState) -> bool {
    if state.pinned || state.visibility == Visibility::Collapsed {
        state.transient_open = false;
        return false;
    }
    state.visibility = Visibility::Collapsed;
    state.transient_open = false;
    true
}

/// Point the collapsed clock at `hour:minute` (24-hour) and report whether the
/// visible text changed.
///
/// The label is rebuilt only when the packed pair changes, so a per-frame call
/// with the same minute allocates nothing. A pair change that formats the same
/// (for example `1:08` to `13:08`) is not a visible change.
pub fn set_clock(state: &mut NotchState, hour: u8, minute: u8) -> bool {
    let packed = (u16::from(hour) << 8) | u16::from(minute);
    if state.clock_hhmm == packed {
        return false;
    }
    let label = clock::format_hhmm(hour, minute);
    let changed = label != state.clock_label;
    state.clock_label = label;
    state.clock_ampm = clock::format_hm_ampm(hour, minute);
    state.clock_hhmm = packed;
    changed
}

/// Point the collapsed clock at `hour:minute:second` and report whether the
/// visible text changed.
///
/// With [`NotchState::clock_seconds`] off this delegates to [`set_clock`], so
/// the default minute label is untouched. With it on the label gains a
/// zero-padded second and the caller wakes every second.
#[must_use]
pub fn set_clock_hms(state: &mut NotchState, hour: u8, minute: u8, second: u8) -> bool {
    if !state.clock_seconds {
        return set_clock(state, hour, minute);
    }
    let packed = (u16::from(hour) << 8) | u16::from(minute);
    if state.clock_hhmm == packed && state.clock_second == second {
        return false;
    }
    let label = format!("{}:{second:02}", clock::format_hhmm(hour, minute));
    let changed = label != state.clock_label;
    state.clock_label = label;
    state.clock_ampm = clock::format_hm_ampm(hour, minute);
    state.clock_hhmm = packed;
    state.clock_second = second;
    changed
}

/// Start or expire the shortcut snooze at poll time `t` and arm its one-shot wake.
///
/// Pure: it reads no clock besides `t`, updates only the snooze fields and asks
/// `tx` to wake once at the remaining time. A pending snooze starts at `t`; an
/// active one re-arms the remaining time until `t` reaches its deadline, then
/// clears itself and returns `true` so the next frame commits the clean state.
/// Not snoozed, it schedules nothing.
pub fn poll_snooze(state: &mut NotchState, t: f64, tx: &mut Tx) -> bool {
    if state.snooze_pending {
        state.snooze_pending = false;
        state.snoozed_until = Some(t + tokens::NOTCH_SNOOZE_SECS);
    }
    let Some(until) = state.snoozed_until else {
        return false;
    };
    if t >= until {
        state.snoozed_until = None;
        return true;
    }
    tx.wake_after(Duration::from_secs_f64((until - t).max(0.001)));
    false
}

/// Read the local clock, step the timer, refresh media, and re-arm the next wake.
///
/// Headless runs render fixed snapshots, so they stay on the deterministic
/// `9:41` clock and a paused 25:00 timer and schedule nothing. A running timer
/// wakes at its next whole-second boundary while open or collapsed, and
/// reaching zero opens the notch once on the Timer tab with its notice; a
/// paused timer arms no wake, so the only remaining wake is the clock's minute.
/// Seconds `0` waits a full 60 seconds rather than spinning on the boundary.
/// The collapsed bar's battery is sampled on the minute wake and whenever the
/// visibility changes, including collapsing.
///
/// While the Media tab is open and a worker is connected, a `Refresh` is sent at
/// most once per second and the next second is armed. A pending scrub suppresses
/// the refresh, so the snapshot that arrives after a release is the seek's
/// answer and cannot snap the label back mid-drag. A collapsed surface, or any
/// other tab, arms no media wake, so an idle overlay still does no periodic
/// media work.
///
/// While the Controls or Calls tab is open and an audio worker is connected, the
/// mute state is refreshed at most once per second and the next second is armed.
/// A collapsed surface, or any other tab, arms no audio wake. A connected
/// brightness worker follows a narrower rule, so only Controls reads the display
/// once a second and no other tab arms a brightness wake. A connected radio
/// worker follows it too, so Wi-Fi and Bluetooth are re-read once a second while
/// Controls is open and nothing wakes for them elsewhere.
///
/// While the System tab is open, the in-state sampler takes one reading at most
/// once per second and the next second is armed. A collapsed surface, or any
/// other tab, samples nothing, and headless runs return before any OS read.
/// With `extras.memory_panel` on, worker events drain non-blocking every poll
/// and opening the System tab sends one `MemoryCommand::Refresh`; no timer or
/// wake is armed for it.
///
/// After the shortcut closes an open notch, [`poll_snooze`] starts the snooze
/// deadline here and arms one `wake_after` for the remaining time; reaching
/// the deadline clears the snooze and reports a change. Outside a snooze this
/// adds no wake and no work.
pub fn poll(state: &mut NotchState, t: f64, tx: &mut Tx) -> bool {
    if is_headless() {
        return false;
    }
    let mut changed = poll_snooze(state, t, tx);
    let (hour, minute, second) = clock::now_hms();
    let clock_changed = set_clock_hms(state, hour, minute, second);
    changed |= clock_changed;
    if clock_changed {
        state.date_label = clock::today_label();
    }
    // The battery rides the minute wake and every visibility transition, so
    // collapsing re-reads it without adding a polling timer. A machine without
    // a battery stores None and every collapsed bar falls back to its clock.
    let visibility_changed = state.battery_last_visibility != Some(state.visibility);
    if clock_changed || visibility_changed {
        let (percent, charging) = openotch_platform::system::battery();
        changed |= state.set_battery(percent, charging);
        state.battery_last_visibility = Some(state.visibility);
    }
    changed |= state.timer.tick(t);
    // A remembered Capture tab whose gate is off falls back to the theme's
    // default tab before the committed tab change is recorded.
    if state.panel == PanelTab::Capture && !state.extras.capture_tools {
        state.panel = PanelTab::default_for(state.theme);
        changed = true;
    }
    if state.timer.take_just_finished() {
        // Completion opens the notch once and shows the Timer's notice. A
        // pinned or already-open surface keeps its open state.
        if state.panel != PanelTab::Timer {
            state.panel = PanelTab::Timer;
        }
        // A snoozed notch stays collapsed; the notice waits for the next open.
        if state.visibility == Visibility::Collapsed && !state.is_snoozed() {
            state.visibility = Visibility::Open;
        }
        changed = true;
    }
    // A committed tab change is recorded once here, never from hover or view.
    state.record_last_tool();
    // The Apps tab asks the worker once per open. There is no refresh timer:
    // activation and the next open are the only things that wake the worker.
    let apps_open = state.visibility == Visibility::Open && state.panel == PanelTab::Apps;
    if apps_open {
        if !state.apps.requested {
            state.apps.requested = true;
            match &state.apps_tx {
                Some(tx) => {
                    if tx.send(AppsCommand::Refresh).is_err() {
                        changed |= state.apps.set_unavailable("The app worker has stopped");
                    }
                }
                None if state.apps.snapshot.is_empty()
                    && state.apps.snapshot.unavailable.is_none() =>
                {
                    changed |= state
                        .apps
                        .set_unavailable("App enumeration is unavailable in this run");
                }
                None => {}
            }
        }
    } else if state.apps.requested {
        state.apps.requested = false;
    }
    if let Some(wait) = state.timer.next_tick_in(t) {
        // The countdown arms its next whole-second boundary while running,
        // whether the notch is open or collapsed.
        tx.wake_after(wait);
    }
    if state.visibility == Visibility::Open
        && state.panel == PanelTab::Media
        && state.media_scrub.is_none()
        && let Some(media_tx) = &state.media_tx
    {
        if t >= state.media_next_refresh {
            // The worker may have exited; the last snapshot still stands.
            let _ = media_tx.send(MediaCommand::Refresh);
            state.media_next_refresh = t + 1.0;
        }
        tx.wake_after(Duration::from_secs_f64(
            (state.media_next_refresh - t).max(0.001),
        ));
    }
    let notifications_open =
        state.visibility == Visibility::Open && state.panel == PanelTab::Notifications;
    if notifications_open && let Some(notifications_tx) = &state.notifications_tx {
        if t >= state.notifications_next_refresh {
            // The worker may have exited; the last snapshot still stands.
            let _ = notifications_tx.send(NotificationCommand::Refresh);
            state.notifications_next_refresh = t + 2.0;
        }
        tx.wake_after(Duration::from_secs_f64(
            (state.notifications_next_refresh - t).max(0.001),
        ));
    }
    if !notifications_open {
        // Leaving the bell marks its rows read, so the rail badge counts only
        // notifications that arrived since the last visit.
        changed |= state.notifications.mark_all_seen();
    }
    if state.visibility == Visibility::Open && state.panel == PanelTab::System {
        if t >= state.system_next_sample {
            changed |= state.system.sample();
            state.system_next_sample = t + 1.0;
        }
        tx.wake_after(Duration::from_secs_f64(
            (state.system_next_sample - t).max(0.001),
        ));
    }
    // The gated Memory & storage panel drains worker events non-blocking and
    // asks for one refresh when the System tab opens. It arms no wake and no
    // periodic request: the worker's overlay waker brings the next frame.
    if state.extras.memory_panel {
        changed |= state.memory_panel.drain();
        let open = state.visibility == Visibility::Open && state.panel == PanelTab::System;
        if open {
            if !state.memory_panel.refresh_requested {
                state.memory_panel.refresh_requested = true;
                changed |= state.memory_panel.send(MemoryCommand::Refresh);
            }
        } else {
            state.memory_panel.refresh_requested = false;
        }
    } else {
        state.memory_panel.refresh_requested = false;
    }
    changed |= poll_capture(state, tx);
    if state.visibility == Visibility::Open
        && matches!(state.panel, PanelTab::Controls | PanelTab::Calls)
        && let Some(audio_tx) = &state.audio_tx
    {
        if t >= state.audio_next_refresh {
            // The worker may have exited; the last snapshot still stands.
            let _ = audio_tx.send(AudioCommand::Refresh);
            state.audio_next_refresh = t + 1.0;
        }
        tx.wake_after(Duration::from_secs_f64(
            (state.audio_next_refresh - t).max(0.001),
        ));
    }
    if state.visibility == Visibility::Open
        && state.panel == PanelTab::Controls
        && let Some(brightness_tx) = &state.brightness_tx
    {
        if t >= state.brightness_next_refresh {
            // The worker may have exited; the last snapshot still stands.
            let _ = brightness_tx.send(BrightnessCommand::Refresh);
            state.brightness_next_refresh = t + 1.0;
        }
        tx.wake_after(Duration::from_secs_f64(
            (state.brightness_next_refresh - t).max(0.001),
        ));
    }
    if state.visibility == Visibility::Open
        && state.panel == PanelTab::Controls
        && let Some(radios_tx) = &state.radios_tx
    {
        if t >= state.radios_next_refresh {
            // The worker may have exited; the last snapshot still stands.
            let _ = radios_tx.send(RadioCommand::Refresh);
            state.radios_next_refresh = t + 1.0;
        }
        tx.wake_after(Duration::from_secs_f64(
            (state.radios_next_refresh - t).max(0.001),
        ));
    }
    let seconds = u64::from(second);
    let wait_seconds = if state.clock_seconds {
        1
    } else if seconds == 0 {
        60
    } else {
        60 - seconds
    };
    tx.wake_after(Duration::from_secs(wait_seconds));
    changed
}

/// Keep the gated Capture worker attached and drain its events.
///
/// With `extras.capture_tools` off this spawns nothing and drops any attached
/// channels so the worker exits. With the gate on, worker events drain
/// non-blocking every poll and opening the Capture tab sends one `Refresh`;
/// the next recent list then clears the pending label. While a request is in
/// flight the poll arms one short wake so the completion is drained promptly;
/// an idle Capture tab or any other tab arms no capture wake, and the worker
/// sends no waker of its own. Unit tests never spawn the real worker.
fn poll_capture(state: &mut NotchState, tx: &mut Tx) -> bool {
    if !state.extras.capture_tools {
        return state
            .capture
            .ensure_service(false, || Err(String::from("capture tools are disabled")));
    }
    let mut changed = false;
    if !cfg!(test) {
        changed |= state.capture.ensure_service(true, || {
            openotch_platform::capture::CaptureService::start(Arc::new(|| {}))
                .map_err(|error| error.to_string())
        });
    }
    changed |= state.capture.drain(&mut state.art_cache);
    let open = state.visibility == Visibility::Open && state.panel == PanelTab::Capture;
    if open {
        if !state.capture.refresh_requested {
            state.capture.refresh_requested = true;
            changed |= state.capture.request_refresh();
        }
    } else {
        state.capture.refresh_requested = false;
    }
    if state.capture.busy.is_busy() {
        tx.wake_after(Duration::from_millis(CAPTURE_POLL_WAKE_MS));
    }
    changed
}

/// Size, radius and top gap for `shape` showing `visibility`, in points.
pub fn metrics(shape: Shape, visibility: Visibility) -> NotchMetrics {
    match (shape, visibility) {
        (Shape::Notch, Visibility::Collapsed) => NotchMetrics {
            width: tokens::NOTCH_COLLAPSED_WIDTH,
            height: tokens::NOTCH_COLLAPSED_HEIGHT,
            radius: tokens::NOTCH_COLLAPSED_RADIUS,
            top_gap: tokens::NOTCH_TOP_GAP,
        },
        (Shape::Notch, Visibility::Open) => NotchMetrics {
            width: tokens::PANEL_WIDTH,
            height: tokens::PANEL_HEIGHT,
            radius: tokens::PANEL_RADIUS,
            top_gap: tokens::NOTCH_TOP_GAP,
        },
        (Shape::Island, Visibility::Collapsed) => NotchMetrics {
            width: tokens::PILL_WIDTH,
            height: tokens::PILL_HEIGHT,
            radius: tokens::PILL_RADIUS,
            top_gap: tokens::ISLAND_TOP_GAP,
        },
        (Shape::Island, Visibility::Open) => NotchMetrics {
            width: tokens::PANEL_WIDTH,
            height: tokens::PANEL_HEIGHT,
            radius: tokens::PANEL_RADIUS,
            top_gap: tokens::ISLAND_TOP_GAP,
        },
    }
}

/// Size, radius and top gap for `style` when collapsed; open metrics are the
/// same panel for both styles.
///
/// The minimal line borrows the silhouette's own collapsed top gap, so a
/// floating Island's line and hover target sit where the open panel starts and
/// the pointer never leaves the shape as it opens.
pub fn metrics_for_style(
    style: CollapsedStyle,
    shape: Shape,
    visibility: Visibility,
) -> NotchMetrics {
    if visibility == Visibility::Collapsed && style == CollapsedStyle::MinimalLine {
        return NotchMetrics {
            width: tokens::NOTCH_COLLAPSED_WIDTH,
            height: tokens::PILL_HEIGHT,
            radius: 0.0,
            top_gap: metrics(shape, Visibility::Collapsed).top_gap,
        };
    }
    metrics(shape, visibility)
}

/// Whether the collapsed bar shows the countdown.
fn collapsed_timer_visible(state: &NotchState) -> bool {
    state.timer.is_running()
}

/// The collapsed countdown text while the timer runs.
fn collapsed_timer(
    state: &NotchState,
    font: openotch_ui::rune::TextStyle,
    color: Color,
) -> Option<El> {
    if !collapsed_timer_visible(state) {
        return None;
    }
    Some(
        text(state.timer.label())
            .key("collapsed-timer")
            .font(font)
            .color(color),
    )
}

/// The collapsed battery glyph and percentage, or `None` without a battery.
///
/// `compact` keeps only the glyph (with its charging bolt) so a narrow Island
/// bar with a running countdown never clips; the glyph still carries charge and
/// charging state. `icon_color` draws the outline and level fill and
/// `charging_color` the charging mark.
fn collapsed_battery(
    state: &NotchState,
    icon_color: Color,
    charging_color: Color,
    text_font: openotch_ui::rune::TextStyle,
    text_color: Color,
    compact: bool,
) -> Option<El> {
    let percent = state.battery_percent?;
    let charging = state.battery_charging == Some(true);
    let mut group = row()
        .key("battery-group")
        .gap(tokens::IOS_BAR_GAP)
        .items_center()
        .child(
            components::battery_icon(
                Some(percent),
                charging,
                tokens::IOS_BATTERY_GLYPH,
                tokens::IOS_BATTERY_GLYPH,
                icon_color,
                icon_color,
                charging_color,
            )
            .key("battery-icon"),
        );
    if !compact {
        group = group.child(
            text(format!("{percent}%"))
                .key("battery")
                .font(text_font)
                .color(text_color),
        );
    }
    Some(group)
}

/// Lay out the collapsed bar: a lone centred clock, or clock plus the running
/// countdown and battery distributed across the bar.
fn collapsed_bar_row(clock: El, timer: Option<El>, battery: Option<El>, padding: f32) -> El {
    if timer.is_none() && battery.is_none() {
        return col()
            .w_full()
            .h_full()
            .items_center()
            .justify_center()
            .child(clock);
    }
    let mut bar = row()
        .w_full()
        .h_full()
        .px(padding)
        .gap(tokens::IOS_BAR_GAP)
        .items_center()
        .justify_between()
        .child(clock);
    if let Some(timer) = timer {
        bar = bar.child(timer);
    }
    if let Some(battery) = battery {
        bar = bar.child(battery);
    }
    bar
}

/// The collapsed bar's content for every theme: clock, running countdown and
/// battery, falling back to the clock alone when there is no battery.
fn collapsed_content(state: &NotchState) -> El {
    let theme = state.theme_tokens();
    match theme.icon_set {
        IconSet::Material | IconSet::Haze => {
            let clock = text(state.clock_label.clone())
                .key("clock")
                .font(theme.type_scale.clock)
                .color(theme.outline);
            let timer_shown = collapsed_timer_visible(state);
            let compact = state.shape == Shape::Island && timer_shown;
            let timer = collapsed_timer(state, tokens::MEDIA_TIME_TEXT, theme.outline_secondary);
            let battery = collapsed_battery(
                state,
                if state.battery_charging == Some(true) {
                    tokens::ACCENT_GREEN
                } else {
                    theme.outline_secondary
                },
                theme.outline,
                tokens::IOS_BATTERY_TEXT,
                theme.outline_secondary,
                compact,
            );
            collapsed_bar_row(
                clock,
                timer,
                battery,
                if compact {
                    tokens::IOS_BAR_GAP
                } else {
                    tokens::IOS_BAR_PADDING
                },
            )
        }
        IconSet::Nothing => {
            let clock_el = text(state.clock_label.clone())
                .key("clock")
                .font(tokens::NOTHING_CLOCK_TEXT)
                .color(tokens::NOTHING_TEXT);
            // The collapsed state dot is white; it turns red only while the
            // timer is running. A paused or playing media row stays white.
            let running = state.timer.is_running();
            let playing = state.media.available && state.media.playing;
            let clock = if running || playing {
                row()
                    .gap(tokens::NOTHING_TILE_GAP)
                    .items_center()
                    .child(
                        el().size(tokens::NOTHING_COLLAPSED_DOT, tokens::NOTHING_COLLAPSED_DOT)
                            .radius(tokens::NOTHING_COLLAPSED_DOT / 2.0)
                            .fill(if running {
                                theme.accent
                            } else {
                                tokens::NOTHING_TEXT
                            }),
                    )
                    .child(clock_el)
            } else {
                clock_el
            };
            let timer_shown = collapsed_timer_visible(state);
            let compact = state.shape == Shape::Island && timer_shown;
            let timer = collapsed_timer(state, tokens::NOTHING_BODY_TEXT, tokens::NOTHING_TEXT);
            let battery = collapsed_battery(
                state,
                tokens::NOTHING_TEXT,
                tokens::NOTHING_TEXT,
                tokens::NOTHING_BODY_TEXT,
                tokens::NOTHING_TEXT_SECONDARY,
                compact,
            );
            collapsed_bar_row(
                clock,
                timer,
                battery,
                if compact {
                    tokens::IOS_BAR_GAP
                } else {
                    tokens::IOS_BAR_PADDING
                },
            )
        }
        IconSet::Ios => ios_collapsed_bar(state),
    }
}

/// The iOS collapsed bar: `h:mm AM/PM` on the left, the running countdown in
/// the middle and a green battery pill on the right. With no battery or timer
/// the remaining items keep their place and a lone clock stays centred.
fn ios_collapsed_bar(state: &NotchState) -> El {
    let clock = text(state.clock_ampm.clone())
        .key("clock")
        .font(tokens::IOS_CLOCK_TEXT)
        .color(tokens::TEXT_PRIMARY);
    let timer_shown = collapsed_timer_visible(state);
    let compact = state.shape == Shape::Island && timer_shown;
    let timer = collapsed_timer(state, tokens::IOS_BATTERY_TEXT, tokens::TEXT_PRIMARY);
    let battery = collapsed_battery(
        state,
        tokens::ACCENT_GREEN,
        tokens::TEXT_PRIMARY,
        tokens::IOS_BATTERY_TEXT,
        tokens::TEXT_SECONDARY,
        compact,
    );
    collapsed_bar_row(
        clock,
        timer,
        battery,
        if compact {
            tokens::IOS_BAR_GAP
        } else {
            tokens::IOS_BAR_PADDING
        },
    )
}

/// Wrap `child` in the raw (undelayed) pointer observer that matches its bounds.
///
/// Rune pauses hover after a press until the pointer moves, and the press also
/// clears a pending hover enter. A notch opened by a press therefore has no
/// shown hover to deliver the delayed leave. This wrapper is an ancestor of the
/// shape, so it stays inside hover over any content and hears the raw pointer
/// leave at once; [`step`] then collapses only that press-opened transient. It
/// carries no `.hit()` flag, so the shape stays the only native input region
/// and the only press target. Both views reuse the same key so the wrapper is
/// never pruned while the shape swaps between the minimal line and the panel.
fn pointer_leave_shell(child: El, reduce_motion: bool) -> El {
    col()
        .key("notch-pointer")
        .on_hover_change(move |s: &mut NotchState, inside, tx| {
            if !inside && step(s, NotchEvent::PointerLeave) && !reduce_motion {
                tx.animated();
            }
        })
        .child(child)
}

/// A hover-only strip that extends a MinimalLine Island's open hover surface up
/// to the screen's top edge.
///
/// The collapsed minimal-line target starts at y = 0 while the floating Island
/// panel starts one top gap lower. Without this strip the pointer that opened
/// the notch at y = 0..5 would sit outside the open panel and collapse it. It is
/// a child of the shape, so the shape's delayed hover and the raw pointer
/// wrapper both stay inside while the pointer is over the strip; it carries no
/// `.hit()` flag, so the native input region stays the visible panel, and no
/// primary handler, so a press there still targets the shape.
fn top_hover_strip(top_gap: f32) -> Option<El> {
    if top_gap <= 0.0 {
        return None;
    }
    Some(
        el().key("notch-top-strip")
            .pin(Some(0.0), Some(-top_gap), Some(0.0), None)
            .h(top_gap)
            .on_hover_change(|_: &mut NotchState, _, _| {}),
    )
}

/// The MinimalLine collapsed style: one small centered line at the top edge
/// over an invisible hover target. It uses the same configured open and leave
/// delays as the bar. The target covers the full top strip from y = 0 through
/// the line's hit area for both silhouettes, so aiming at the screen's top edge
/// always opens the notch; the line is inset by the silhouette's collapsed top
/// gap so the floating Island's line stays where the open panel starts. The GPU
/// overlay derives native input regions from `.hit()` alone, so the target needs
/// no fill.
fn minimal_line_view(state: &NotchState, cx: &mut Cx<NotchState>) -> El {
    let reduce_motion = state.reduce_motion;
    cx.reduced_motion(reduce_motion);
    let metrics = state.metrics();
    let line = el()
        .key("minimal-line")
        .size(
            tokens::HAZE_ISLAND_INDICATOR_WIDTH,
            tokens::HAZE_ISLAND_INDICATOR_HEIGHT,
        )
        .radius(tokens::HAZE_ISLAND_INDICATOR_HEIGHT / 2.0)
        .fill(tokens::TEXT_SECONDARY);
    let hit = col()
        .key("notch")
        .w(metrics.width)
        .h(metrics.height + metrics.top_gap)
        .pt(metrics.top_gap)
        .hit()
        .items_center()
        .justify_start()
        .hover_delays(
            Duration::from_millis(u64::from(state.hover_open_delay_ms)),
            Duration::from_millis(u64::from(state.hover_leave_delay_ms)),
        )
        .on_hover_change(move |s: &mut NotchState, inside, tx| {
            if step(s, NotchEvent::Hover(inside)) && !reduce_motion {
                tx.animated();
            }
        })
        .on_press_tx(move |s: &mut NotchState, tx| {
            if step(s, NotchEvent::Press) && !reduce_motion {
                tx.animated();
            }
        })
        .child(line);
    let mut root = col().w_full().h_full().items_center().justify_start();
    if state.fixture_glass_blur > 0.0 {
        root = root.child(crate::taskbar::scenes::backdrop::fixture_wallpaper());
    }
    root.child(pointer_leave_shell(hit, reduce_motion))
}

/// Build the notch view for the full-display transparent surface.
pub fn view(state: &NotchState, cx: &mut Cx<NotchState>) -> El {
    let _glass_scope = crate::glass::scope_glass_native(crate::glass::glass_native(cx));
    if state.visibility == Visibility::Collapsed
        && state.collapsed_style == CollapsedStyle::MinimalLine
    {
        return minimal_line_view(state, cx);
    }
    let reduce_motion = state.reduce_motion;
    cx.reduced_motion(reduce_motion);
    let metrics = state.metrics();
    let content = match state.visibility {
        Visibility::Open => crate::panel::view(state),
        Visibility::Collapsed => collapsed_content(state),
    };

    let (body_fill, body_top, body_bottom) = state.body_colors();
    // HyperGlass stage 0: once the producer has pushed a frame, the shared
    // texture replaces the painted body so its transparent texels show the
    // desktop through the transparent overlay. Until then the painted body is
    // the fallback.
    #[cfg(all(feature = "glass-spike", target_os = "windows"))]
    let glass = state
        .glass
        .as_ref()
        .filter(|_| state.glass_ready.load(Ordering::Acquire));
    #[cfg(not(all(feature = "glass-spike", target_os = "windows")))]
    let glass: Option<&openotch_ui::rune::NativeSurface> = None;
    let ios = state.theme == Theme::Ios;
    let nothing = state.theme == Theme::Nthing;
    let material = state.theme == Theme::Material;
    let haze = state.theme == Theme::Haze;
    let haze_collapsed = haze && state.visibility == Visibility::Collapsed;
    let haze_open = haze && state.visibility == Visibility::Open;
    // Material paints the Smooth glass recipe on the shell in both states;
    // Haze's open panel paints its glass sheet inside `panel::haze`, so the
    // collapsed Haze pill is the only Haze shell using the recipe here.
    let material_recipe = material.then(openotch_ui::glass::material::glass);
    let shape_radius = material_recipe.map_or(metrics.radius, |recipe| {
        if state.visibility == Visibility::Open {
            recipe.radius
        } else {
            metrics.radius
        }
    });
    let lit = matches!(state.theme, Theme::Material | Theme::Haze);
    let mut shape = el()
        .key("notch")
        .size(metrics.width, metrics.height)
        // Only this element is a native input region. With OverlayInput::Regions
        // every click outside it passes through the full-display host.
        .hit()
        .center()
        .hover_delays(
            Duration::from_millis(u64::from(state.hover_open_delay_ms)),
            Duration::from_millis(u64::from(state.hover_leave_delay_ms)),
        )
        .on_hover_change(move |s: &mut NotchState, inside, tx| {
            if step(s, NotchEvent::Hover(inside)) && !reduce_motion {
                tx.animated();
            }
        })
        .on_press_tx(move |s: &mut NotchState, tx| {
            if step(s, NotchEvent::Press) && !reduce_motion {
                tx.animated();
            }
        });
    if !ios || glass.is_some() {
        shape = shape.fill(if glass.is_some() || haze_open {
            Color::TRANSPARENT
        } else {
            body_fill
        });
    }
    if glass.is_none() {
        // iOS paints the Liquid Glass recipe, Material the Smooth glass recipe
        // and the collapsed Haze pill the Haze recipe; open Haze adds the
        // shared sheet light model below and Nothing keeps its flat hairline
        // body.
        let recipe = if ios {
            Some(openotch_ui::glass::ios::glass())
        } else if let Some(recipe) = material_recipe {
            Some(recipe)
        } else if haze_collapsed {
            Some(openotch_ui::glass::haze::glass())
        } else {
            None
        };
        if let Some(recipe) = recipe {
            let native = state.native_glass_available();
            // The flush Notch cannot carry the host material on its own node:
            // Rune blurs under the node's rect with one radius (the largest
            // corner), which rounded the square top pair inside the
            // silhouette. The all-round Island is already exact.
            if state.shape == Shape::Notch && native && recipe.material.is_some() {
                shape = notch_host_glass(shape, &recipe, shape_radius);
                if state.fixture_glass_blur > 0.0 {
                    shape = shape.backdrop_blur(state.fixture_glass());
                }
            } else if ios || material_recipe.is_some() {
                shape = openotch_ui::glass::glass_surface(
                    shape,
                    &recipe,
                    native,
                    state.fixture_glass(),
                );
            } else {
                // The collapsed Haze pill keeps its measured pill radius.
                shape = openotch_ui::glass::glass_surface(
                    shape,
                    &recipe,
                    native,
                    state.fixture_glass(),
                )
                .radius(metrics.radius);
            }
        } else if !haze_open {
            shape = shape.gradient(body_top, body_bottom);
        }
    }
    if !reduce_motion {
        // Nothing is deliberately springless: the silhouette and its opacity
        // share one 120 ms eased fade. Every other shell keeps the measured
        // opening spring.
        shape = if nothing {
            shape
                .frame_motion(tokens::NOTHING_FADE)
                .opacity_motion(tokens::NOTHING_FADE)
                .transition_motion(tokens::NOTHING_FADE, tokens::NOTHING_FADE)
        } else {
            shape.motion(tokens::SHAPE_OPEN_SPRING)
        };
    }

    // HyperGlass stage 0: the imported shared texture is the body layer. It is
    // pinned to the silhouette and clipped to the shape's own corners so no
    // texel leaks past the rim. `glass_ready` gates it, so a producer that never
    // pushed a frame leaves the painted body below untouched.
    if let Some(surface) = glass {
        let layer = el()
            .key("glass-spike")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .native_surface(surface, openotch_ui::rune::SurfaceFit::Fill);
        shape = shape.child(clip_to_shape(layer, state.shape, metrics.radius));
    }
    // Artwork sits under the edge band and the content: the collapsed cover on
    // the bar, the Media bleed in the open panel. Both are absent without art,
    // so the previous surfaces stay byte-identical. The shared-texture spike
    // replaces the artwork so the imported texels are what shows through.
    if glass.is_none() {
        match state.visibility {
            Visibility::Collapsed => {
                if let Some(cover) = collapsed_cover(state, metrics) {
                    shape = shape.child(cover);
                }
            }
            Visibility::Open => {
                if let Some(backdrop) = crate::panel::backdrop(state) {
                    shape = shape.child(backdrop);
                }
            }
        }
    }
    if glass.is_none() {
        // Top-lit sheen over the glass body and any artwork bleed, under the
        // content: white fading to clear over the top 35% of the shape.
        let sheen_layer = if ios {
            let recipe = openotch_ui::glass::ios::glass();
            Some((recipe.sheen, metrics.radius))
        } else if let Some(recipe) = material_recipe {
            Some((recipe.sheen, shape_radius))
        } else if haze_collapsed {
            let recipe = openotch_ui::glass::haze::glass();
            Some((recipe.sheen, metrics.radius))
        } else {
            None
        };
        if let Some((sheen_color, radius)) = sheen_layer {
            let layer = openotch_ui::glass::sheen(radius, sheen_color);
            let layer = if state.shape == Shape::Notch {
                layer.clip_corners(clip_radii(state.shape, radius))
            } else {
                layer
            };
            shape = shape.child(layer.key("notch-sheen"));
        }
    }
    shape = shape.child(content);

    if state.visibility == Visibility::Collapsed
        && let Some(progress) = collapsed_progress(state, metrics)
    {
        shape = shape.child(progress);
    }
    // A MinimalLine Island opens from the screen's top edge while its panel sits
    // one top gap lower: the strip keeps the open hover surface over that gap so
    // the pointer that opened it does not immediately leave and collapse it.
    if state.collapsed_style == CollapsedStyle::MinimalLine
        && state.visibility == Visibility::Open
        && let Some(strip) = top_hover_strip(metrics.top_gap)
    {
        shape = shape.child(strip);
    }

    if nothing && state.visibility == Visibility::Open {
        // The open Nothing surface is deep black glass: the panel tokens give
        // it the bar drop shadow, a solid 1 px hairline rim and the 24 pt
        // panel radius, so the shell and the hosted panels read as one object.
        shape = shape.box_shadow(tokens::BAR_DROP_SHADOW);
    }
    let nothing_radius = if state.visibility == Visibility::Open {
        tokens::NOTHING_RADIUS_PANEL
    } else {
        metrics.radius
    };
    let shape = match state.shape {
        Shape::Notch if nothing => shape
            .border(tokens::NOTHING_HAIRLINE_WIDTH, tokens::NOTHING_HAIRLINE)
            .corners([0.0, 0.0, nothing_radius, nothing_radius]),
        Shape::Notch if lit || ios => shape.corners([0.0, 0.0, shape_radius, shape_radius]),
        Shape::Notch => shape
            .border(tokens::NOTCH_RIM_WIDTH, tokens::NOTCH_RIM)
            .corners([0.0, 0.0, metrics.radius, metrics.radius]),
        Shape::Island if nothing => shape
            .border(tokens::NOTHING_HAIRLINE_WIDTH, tokens::NOTHING_HAIRLINE)
            .radius(nothing_radius),
        Shape::Island if lit || ios => shape.radius(shape_radius),
        Shape::Island => shape
            .border(tokens::ISLAND_RIM_WIDTH, tokens::ISLAND_RIM)
            .radius(metrics.radius),
    };

    let mut root = col()
        .w_full()
        .h_full()
        .items_center()
        .justify_start()
        .pt(metrics.top_gap);
    if state.fixture_glass_blur > 0.0 {
        root = root.child(crate::taskbar::scenes::backdrop::fixture_wallpaper());
    }
    root.child(pointer_leave_shell(shape, reduce_motion))
}

/// Paint the flush Notch's host glass so the native blur matches the silhouette.
///
/// Rune's `SystemMaterial::Glass` blurs under the element's rect with one
/// radius (the largest corner), so a material on the square-top Notch node
/// rounded the top pair inside the silhouette and left a lighter cutout arc.
/// The outer shape keeps the gradient, rim and shadows; the material lives on
/// a full-width child inside a wrapper clipped to the notch corners. The
/// child's rect starts one radius above the shape with the silhouette radius,
/// so the top pair falls outside the window and the visible blur is square on
/// the square top and round only on the bottom pair.
fn notch_host_glass(shape: El, recipe: &openotch_ui::glass::GlassRecipe, radius: f32) -> El {
    let mut outer = shape.fill(Color::TRANSPARENT);
    if let Some((top, bottom)) = recipe.gradient {
        outer = outer.gradient(top, bottom);
    }
    if recipe.rim_width > 0.0 {
        outer = outer.border_gradient(recipe.rim_width, recipe.rim_top, recipe.rim_bottom);
    }
    for shadow in recipe.shadows {
        outer = outer.box_shadow(*shadow);
    }
    let mut layer = el()
        .key("notch-material")
        .pin(Some(0.0), Some(-radius), Some(0.0), Some(0.0))
        .radius(radius)
        .fill(recipe.tint);
    if let Some(params) = recipe.material {
        layer = layer.system_material_with(openotch_ui::rune::SystemMaterial::Glass, params);
    }
    let clip = el()
        .key("notch-material-clip")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .radius(0.0)
        .clip_corners(clip_radii(Shape::Notch, radius));
    outer.child(clip.child(layer))
}

/// Per-corner clip radii `[top_left, top_right, bottom_right, bottom_left]` for
/// the silhouette.
///
/// The flush Notch squares its top corners and rounds its bottom pair; the
/// floating Island uses one radius on all four. [`clip_to_shape`] gives the
/// Notch these per-corner radii and the Island the equivalent uniform rounded
/// clip, so the collapsed cover and the open bleed share the same silhouette and
/// nothing leaks past it.
#[must_use]
pub(crate) fn clip_radii(shape: Shape, radius: f32) -> [f32; 4] {
    match shape {
        Shape::Notch => [0.0, 0.0, radius, radius],
        Shape::Island => [radius; 4],
    }
}

/// Clip a full-shape layer with the silhouette's own corners.
pub(crate) fn clip_to_shape(layer: El, shape: Shape, radius: f32) -> El {
    match shape {
        Shape::Notch => layer.clip_corners(clip_radii(shape, radius)),
        Shape::Island => layer.clip_rounded(radius),
    }
}

/// The collapsed bar's artwork background: the cover image plus a black scrim.
///
/// Both layers are pinned to the full shape and clipped to its silhouette, so
/// no art leaks past the rounded bottom corners or the flat top edge.
fn collapsed_cover(state: &NotchState, metrics: NotchMetrics) -> Option<El> {
    if !state.media.available {
        return None;
    }
    let art = state.art.as_ref()?;
    let pinned = |layer: El| layer.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    let cover = clip_to_shape(pinned(art.el()), state.shape, metrics.radius);
    let scrim = clip_to_shape(
        pinned(el().gradient(
            tokens::MEDIA_COVER_SCRIM_TOP,
            tokens::MEDIA_COVER_SCRIM_BOTTOM,
        )),
        state.shape,
        metrics.radius,
    );
    Some(
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .child(cover)
            .child(scrim),
    )
}

/// The collapsed bar's 2 pt accent progress line at the bottom edge.
fn collapsed_progress(state: &NotchState, metrics: NotchMetrics) -> Option<El> {
    if state.media.duration_secs == 0 {
        return None;
    }
    let fraction =
        components::progress_fraction(state.media.position_secs, state.media.duration_secs);
    let inset = metrics.radius;
    let width = (metrics.width - 2.0 * inset).max(0.0);
    let fill_width = width * fraction;
    if fill_width <= 0.0 {
        return None;
    }
    Some(
        el().key("media-progress")
            .pin(Some(inset), None, Some(inset), Some(0.0))
            .h(tokens::COLLAPSED_PROGRESS_HEIGHT)
            .child(
                el().w(fill_width)
                    .h_full()
                    .radius(tokens::COLLAPSED_PROGRESS_HEIGHT / 2.0)
                    .fill(state.resolved_accent()),
            ),
    )
}

/// Generate the deterministic headless artwork fixture: a 32x32 diagonal
/// teal-to-amber gradient with a soft light disc. It is a scene helper, not a
/// shipped asset, and is intentionally obvious so no headless run fakes a real
/// session.
fn media_fixture_rgba() -> (u32, u32, Arc<[u8]>, [u8; 3]) {
    const SIZE: u32 = 32;
    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let t = (x + y) as f32 / (2.0 * (SIZE - 1) as f32);
            let mut r = lerp(0x2A, 0xF2, t);
            let mut g = lerp(0xC8, 0xB4, t);
            let mut b = lerp(0xC0, 0x4C, t);
            // A soft light disc low-left, so the cover has a readable subject.
            let dx = x as f32 - 10.0;
            let dy = y as f32 - 22.0;
            let distance = (dx * dx + dy * dy).sqrt();
            let glow = (1.0 - distance / 15.0).clamp(0.0, 1.0);
            let lift = glow * glow * 46.0;
            r = (r + lift).clamp(0.0, 255.0);
            g = (g + lift).clamp(0.0, 255.0);
            b = (b + lift).clamp(0.0, 255.0);
            rgba.extend_from_slice(&[r as u8, g as u8, b as u8, 255]);
        }
    }
    (SIZE, SIZE, Arc::from(rgba), [0xF2, 0xB4, 0x4C])
}

/// Linear interpolation between two 8-bit channel values.
fn lerp(from: u8, to: u8, t: f32) -> f32 {
    f32::from(from) + (f32::from(to) - f32::from(from)) * t
}

/// Configure one of the four headless media scenes.
fn media_scene(state: &mut NotchState, shape: Shape, visibility: Visibility) {
    state.shape = shape;
    state.visibility = visibility;
    state.pinned = false;
    state.panel = PanelTab::Media;
    state.clock_label = "9:41".to_string();
    state.clock_ampm = "9:41 AM".to_string();
    state.clock_hhmm = u16::MAX;
    if visibility == Visibility::Collapsed {
        state.battery_percent = Some(100);
        state.battery_charging = Some(true);
    }
    state.media = MediaState {
        title: String::from("Headless Fixture"),
        artist: String::from("Openotch Scene"),
        playing: true,
        position_secs: 46,
        duration_secs: 180,
        available: true,
    };
    let cache = ArtworkCache::detached();
    let (width, height, rgba, accent) = media_fixture_rgba();
    state.art = Some(cache.upload(width, height, rgba));
    state.palette = Some(accent);
    state.art_cache = Some(cache);
}

/// Configure the Shelf's Clipboard section for a headless scene.
fn shelf_clipboard_scene(state: &mut NotchState, shape: Shape, theme: Theme) {
    state.shape = shape;
    state.visibility = Visibility::Open;
    state.pinned = false;
    state.theme = theme;
    state.surface = Surface::Black;
    state.panel = PanelTab::Shelf;
    state.shelf_section = ShelfSection::Clipboard;
    state.clock_label = "9:41".to_string();
    state.clock_ampm = "9:41 AM".to_string();
    state.clock_hhmm = u16::MAX;
    state.settings.material_dynamic = false;
    state.settings.accent_source = AccentSource::Windows;
}

/// Configure one headless Shelf Clipboard scene with three text entries.
fn shelf_clipboard_text_scene(state: &mut NotchState, shape: Shape, theme: Theme) {
    shelf_clipboard_scene(state, shape, theme);
    state.clipboard.clear();
    state.clipboard_filter = ClipboardFilter::All;
    state.clipboard.push(String::from("Design tokens"));
    state.clipboard.push(String::from("Ship round four"));
    state
        .clipboard
        .push(String::from("https://doc.rust-lang.org"));
}

/// Configure one headless Shelf Clipboard scene with three image entries.
///
/// The DIB bytes are opaque fixtures; the panel only reads dimensions and the
/// uploaded 32x32 thumbnail, while a live row press would send the exact bytes.
fn shelf_clipboard_images_scene(state: &mut NotchState, shape: Shape, theme: Theme) {
    shelf_clipboard_scene(state, shape, theme);
    state.clipboard.clear();
    state.clipboard_filter = ClipboardFilter::All;

    let cache = ArtworkCache::detached();
    let (width, height, rgba, _accent) = media_fixture_rgba();
    let thumb = cache.upload(width, height, rgba);
    let oldest = state
        .clipboard
        .push_image(640, 480, Arc::from(vec![0x33u8; 80]));
    state.clipboard.attach_thumb(oldest, thumb.clone());
    let older = state
        .clipboard
        .push_image(1280, 720, Arc::from(vec![0x11u8; 64]));
    state.clipboard.attach_thumb(older, thumb.clone());
    let newer = state
        .clipboard
        .push_image(1920, 1080, Arc::from(vec![0x22u8; 96]));
    state.clipboard.attach_thumb(newer, thumb);
    state.art_cache = Some(cache);
}

/// Configure one headless Shelf Clipboard scene with a pinned image and two
/// text entries, showing only the pinned image under the Pinned filter.
fn shelf_clipboard_pinned_scene(state: &mut NotchState, shape: Shape, theme: Theme) {
    shelf_clipboard_scene(state, shape, theme);
    state.clipboard.clear();
    state.clipboard_filter = ClipboardFilter::Pinned;

    let cache = ArtworkCache::detached();
    let (width, height, rgba, _accent) = media_fixture_rgba();
    let thumb = cache.upload(width, height, rgba);
    state.clipboard.push(String::from("Roadmap notes"));
    state.clipboard.push(String::from("Design tokens"));
    let pinned = state
        .clipboard
        .push_image(1920, 1080, Arc::from(vec![0x33u8; 96]));
    state.clipboard.attach_thumb(pinned, thumb);
    let newest_id = state.clipboard.recent(1).next().map(|entry| entry.id());
    if let Some(id) = newest_id {
        state.clipboard.toggle_pin(id);
    }
    state.art_cache = Some(cache);
}

/// The deterministic Controls fixture for the Material scenes.
///
/// The reference shows a full brightness slab, a 52% volume slab, and both
/// radios on, so the headless baselines exercise the same values the design was
/// measured from.
fn reference_controls(state: &mut NotchState) {
    state.audio = AudioState {
        volume_percent: 52,
        muted: false,
        available: true,
        has_sample: true,
    };
    state.audio_next_refresh = 0.0;
    state.brightness = BrightnessSnapshot {
        percent: Some(100),
        supported: true,
        reason: None,
    };
    state.radios = RadioSnapshot {
        wifi: Some(true),
        bluetooth: Some(true),
        reason: None,
    };
}

/// Configure one open Material scene for `tab`.
///
/// The theme switch is explicit so the same tab can be rendered by both shells;
/// the headless accent stays deterministic and the wallpaper tint starts off.
fn material_scene(state: &mut NotchState, tab: PanelTab) {
    state.shape = Shape::Notch;
    state.visibility = Visibility::Open;
    state.pinned = false;
    state.theme = Theme::Material;
    state.surface = Surface::Black;
    state.panel = tab;
    state.clock_label = "9:41".to_string();
    state.clock_ampm = "9:41 AM".to_string();
    state.clock_hhmm = u16::MAX;
    state.settings.material_dynamic = false;
    state.settings.accent_source = AccentSource::Windows;
    state.settings.material_secondary = tokens::MATERIAL_SECONDARY_RGB;
    state.accent = tokens::MATERIAL_SECONDARY;
}

/// Configure one open Haze scene for `tab`.
///
/// Haze uses the same deterministic clock and accent as the other skins; the
/// wallpaper tint starts off so the page keeps the measured `#0E0E10`.
fn haze_scene(state: &mut NotchState, tab: PanelTab) {
    state.shape = Shape::Notch;
    state.visibility = Visibility::Open;
    state.pinned = false;
    state.theme = Theme::Haze;
    state.surface = Surface::Black;
    state.panel = tab;
    state.clock_label = "9:41".to_string();
    state.clock_ampm = "9:41 AM".to_string();
    state.clock_hhmm = u16::MAX;
    state.settings.material_dynamic = false;
    state.settings.accent_source = AccentSource::Windows;
}

/// Configure the collapsed Haze bar.
fn haze_collapsed(state: &mut NotchState) {
    state.shape = Shape::Notch;
    state.visibility = Visibility::Collapsed;
    state.pinned = false;
    state.theme = Theme::Haze;
    state.surface = Surface::Black;
    state.clock_label = "9:41".to_string();
    state.clock_ampm = "9:41 AM".to_string();
    state.clock_hhmm = u16::MAX;
    state.battery_percent = Some(100);
    state.battery_charging = Some(true);
    state.settings.material_dynamic = false;
    state.settings.accent_source = AccentSource::Windows;
}

/// Configure one open Nothing scene for `tab`.
///
/// The scene is deterministic: the legacy black body, the fixed `9:41` clock,
/// the Windows accent and no wallpaper tint. The Nothing skin ignores the tint
/// flag anyway, so this also pins the "no tint" contract.
fn nothing_scene(state: &mut NotchState, tab: PanelTab) {
    state.shape = Shape::Notch;
    state.visibility = Visibility::Open;
    state.pinned = false;
    state.theme = Theme::Nthing;
    state.surface = Surface::Black;
    state.panel = tab;
    state.clock_label = "9:41".to_string();
    state.clock_ampm = "9:41 AM".to_string();
    state.clock_hhmm = u16::MAX;
    state.settings.material_dynamic = false;
    state.settings.accent_source = AccentSource::Windows;
}

/// Configure the collapsed Nothing bar.
fn nothing_collapsed(state: &mut NotchState) {
    state.shape = Shape::Notch;
    state.visibility = Visibility::Collapsed;
    state.pinned = false;
    state.theme = Theme::Nthing;
    state.surface = Surface::Black;
    state.clock_label = "9:41".to_string();
    state.clock_ampm = "9:41 AM".to_string();
    state.clock_hhmm = u16::MAX;
    state.battery_percent = Some(100);
    state.battery_charging = Some(true);
    state.settings.material_dynamic = false;
    state.settings.accent_source = AccentSource::Windows;
}

/// Configure a collapsed bar with a running countdown and a charging battery.
fn timer_collapsed_scene(state: &mut NotchState, shape: Shape, theme: Theme) {
    state.shape = shape;
    state.visibility = Visibility::Collapsed;
    state.pinned = false;
    state.theme = theme;
    state.surface = Surface::Black;
    state.clock_label = "9:41".to_string();
    state.clock_ampm = "9:41 AM".to_string();
    state.clock_hhmm = u16::MAX;
    state.collapsed_style = CollapsedStyle::Bar;
    state.battery_percent = Some(80);
    state.battery_charging = Some(true);
    state.timer = TimerState::default();
    state.timer.toggle(0.0);
    state.timer.tick(1.0);
    state.settings.material_dynamic = false;
    state.settings.accent_source = AccentSource::Windows;
}

/// Configure the collapsed MinimalLine scene.
fn minimal_scene(state: &mut NotchState, shape: Shape) {
    state.shape = shape;
    state.visibility = Visibility::Collapsed;
    state.pinned = false;
    state.collapsed_style = CollapsedStyle::MinimalLine;
    state.clock_label = "9:41".to_string();
    state.clock_ampm = "9:41 AM".to_string();
    state.clock_hhmm = u16::MAX;
    state.battery_percent = Some(80);
    state.battery_charging = Some(true);
}

/// Configure the gated iOS Shelf tile scene with seven fixture files.
fn shelf_tiles_scene(state: &mut NotchState) {
    shelf_files_scene(state, Theme::Ios);
    state.extras.shelf_tiles = true;
    state.shelf_page = 0;
    state.shelf_files = vec![
        PathBuf::from("Design brief.pdf"),
        PathBuf::from("Budget FY27.xlsx"),
        PathBuf::from("team-photo.png"),
        PathBuf::from("Release notes.md"),
        PathBuf::from("Invoice 0426.pdf"),
        PathBuf::from("onboarding-flow.jpg"),
        PathBuf::from("launch-plan.pptx"),
    ];
    state.shelf_sizes = vec![
        2_411_724, 18_432, 3_145_728, 4_096, 512_000, 1_842_000, 96_000,
    ];
}

/// Configure the gated iOS Clipboard categories scene: text, an image with a
/// thumbnail, and one pinned entry that sorts first.
fn shelf_clipboard_categories_scene(state: &mut NotchState) {
    shelf_clipboard_scene(state, Shape::Notch, Theme::Ios);
    state.extras.clipboard_categories = true;
    state.clipboard.clear();
    state.clipboard_filter = ClipboardFilter::All;
    let cache = ArtworkCache::detached();
    let (width, height, rgba, _accent) = media_fixture_rgba();
    let thumb = cache.upload(width, height, rgba);
    state.clipboard.push(String::from("Design tokens"));
    let image = state
        .clipboard
        .push_image(1920, 1080, Arc::from(vec![0x33u8; 96]));
    state.clipboard.attach_thumb(image, thumb);
    state.clipboard.push(String::from("Ship round four"));
    state
        .clipboard
        .push(String::from("https://doc.rust-lang.org"));
    // Pin the image so the first visible categorized row shows the 32 pt
    // thumbnail, kind/size meta and active pin treatment together.
    let pinned = state
        .clipboard
        .recent(5)
        .find(|entry| entry.text().is_none())
        .map(|entry| entry.id());
    if let Some(id) = pinned {
        state.clipboard.toggle_pin(id);
    }
    state.art_cache = Some(cache);
}

/// Configure the redesigned Shelf scene: five fixture files in the gated glass
/// tile pager, one page, so the header, tiles and names show together.
fn shelf_redesign_scene(state: &mut NotchState) {
    shelf_files_scene(state, Theme::Ios);
    state.extras.shelf_tiles = true;
    state.shelf_page = 0;
    state.shelf_files = vec![
        PathBuf::from("Design brief.pdf"),
        PathBuf::from("Budget FY27.xlsx"),
        PathBuf::from("team-photo.png"),
        PathBuf::from("Release notes.md"),
        PathBuf::from("Invoice 0426.pdf"),
    ];
    state.shelf_sizes = vec![2_411_724, 18_432, 3_145_728, 4_096, 512_000];
}

/// Configure the redesigned Clipboard scene: a pinned 1022 x 355 image clip
/// card with its thumbnail first, then text clip cards, under the Snippets
/// filter track.
fn clipboard_redesign_scene(state: &mut NotchState) {
    shelf_clipboard_scene(state, Shape::Notch, Theme::Ios);
    state.extras.clipboard_categories = true;
    state.clipboard.clear();
    state.clipboard_filter = ClipboardFilter::All;
    let cache = ArtworkCache::detached();
    let (width, height, rgba, _accent) = media_fixture_rgba();
    let thumb = cache.upload(width, height, rgba);
    state.clipboard.push(String::from("Design tokens"));
    let image = state
        .clipboard
        .push_image(1022, 355, Arc::from(vec![0x33u8; 96]));
    state.clipboard.attach_thumb(image, thumb);
    state.clipboard.push(String::from("Ship round four"));
    state
        .clipboard
        .push(String::from("https://doc.rust-lang.org"));
    let pinned = state
        .clipboard
        .recent(5)
        .find(|entry| entry.text().is_none())
        .map(|entry| entry.id());
    if let Some(id) = pinned {
        state.clipboard.toggle_pin(id);
    }
    state.art_cache = Some(cache);
}

/// Configure the gated Capture scene: the gate on, four saved links filling
/// four quick-launch slots, and four recent captures with thumbnails.
fn capture_panel_scene(state: &mut NotchState) {
    state.shape = Shape::Notch;
    state.visibility = Visibility::Open;
    state.pinned = false;
    state.theme = Theme::Ios;
    state.surface = Surface::Black;
    state.panel = PanelTab::Capture;
    state.clock_label = "9:41".to_string();
    state.clock_ampm = "9:41 AM".to_string();
    state.clock_hhmm = u16::MAX;
    state.settings.material_dynamic = false;
    state.settings.accent_source = AccentSource::Windows;
    state.extras.capture_tools = true;
    let _ = state.set_links(vec![
        SavedLink {
            title: String::from("Rust Docs"),
            url: String::from("https://doc.rust-lang.org"),
        },
        SavedLink {
            title: String::from("GitHub"),
            url: String::from("https://github.com"),
        },
        SavedLink {
            title: String::from("Figma"),
            url: String::from("https://www.figma.com"),
        },
        SavedLink {
            title: String::from("Notion"),
            url: String::from("https://www.notion.so"),
        },
    ]);
    state.capture = crate::panel::capture::CapturePanelState::scene_fixture();
}

/// Configure an open Shelf scene holding four fixture files.
fn shelf_files_scene(state: &mut NotchState, theme: Theme) {
    state.shape = Shape::Notch;
    state.visibility = Visibility::Open;
    state.pinned = false;
    state.theme = theme;
    state.surface = Surface::Black;
    state.panel = PanelTab::Shelf;
    state.clock_label = "9:41".to_string();
    state.clock_ampm = "9:41 AM".to_string();
    state.clock_hhmm = u16::MAX;
    state.settings.material_dynamic = false;
    state.settings.accent_source = AccentSource::Windows;
    state.shelf_files = vec![
        PathBuf::from("Design brief.pdf"),
        PathBuf::from("Budget FY27.xlsx"),
        PathBuf::from("team-photo.png"),
        PathBuf::from("Release notes.md"),
    ];
    state.shelf_sizes = vec![2_411_724, 18_432, 3_145_728, 4_096];
    state.shelf_hover = false;
}

/// Configure an open Links scene with four saved pages.
fn saved_links_scene(state: &mut NotchState, theme: Theme) {
    state.shape = Shape::Notch;
    state.visibility = Visibility::Open;
    state.pinned = false;
    state.theme = theme;
    state.surface = Surface::Black;
    state.panel = PanelTab::Links;
    state.clock_label = "9:41".to_string();
    state.clock_ampm = "9:41 AM".to_string();
    state.clock_hhmm = u16::MAX;
    state.settings.material_dynamic = false;
    state.settings.accent_source = AccentSource::Windows;
    // The fixture list validates; the restored rows are the visible result.
    let _ = state.set_links(vec![
        SavedLink {
            title: String::from("Rust Docs"),
            url: String::from("https://doc.rust-lang.org"),
        },
        SavedLink {
            title: String::from("Example"),
            url: String::from("https://example.com/guides"),
        },
        SavedLink {
            title: String::from("MDN Web Docs"),
            url: String::from("https://developer.mozilla.org"),
        },
        SavedLink {
            title: String::from("Rust Playground"),
            url: String::from("https://play.rust-lang.org"),
        },
    ]);
}

/// The honest reason shown by the headless notification scenes.
///
/// No worker runs in a snapshot render, so the scene shows the denied state
/// instead of a fabricated list.
const HEADLESS_NOTIFICATIONS: &str =
    "Windows notification access is unavailable in this headless scene";

/// Configure the gated Memory & storage System scene from fixture data.
///
/// No worker runs in a headless render, so the scene supplies the status, app
/// rows and storage report itself and turns both gates on.
fn memory_panel_scene(state: &mut NotchState) {
    state.shape = Shape::Notch;
    state.visibility = Visibility::Open;
    state.pinned = false;
    state.panel = PanelTab::System;
    state.clock_label = "9:41".to_string();
    state.clock_hhmm = u16::MAX;
    state.extras.memory_panel = true;
    state.extras.storage_cleaner = true;
    state.extras.memory_auto_clean = true;
    state.extras.memory_auto_threshold = crate::config::DEFAULT_MEMORY_AUTO_THRESHOLD;
    state.memory_panel = crate::panel::memory::MemoryPanelState::scene_fixture();
}

/// The Rune application specification, including every snapshot scene.
pub fn app_spec() -> AppSpec<NotchState> {
    macro_rules! scene_s {
        ($name:literal, |$s:ident| $body:block) => {
            (
                $name,
                (|$s: &mut NotchState| {
                    $body
                    $s.set_fixture_wallpaper(crate::glass::FIXTURE_GLASS_BLUR);
                }) as fn(&mut NotchState),
            )
        };
    }
    AppSpec {
        scenes: &[
            scene_s!("notch-collapsed", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Collapsed;
                s.pinned = false;
                s.clock_label = "9:41".to_string();
                s.clock_ampm = "9:41 AM".to_string();
                s.clock_hhmm = u16::MAX;
                s.battery_percent = Some(100);
                s.battery_charging = Some(true);
            }),
            scene_s!("notch-open", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Timer;
                s.clipboard.clear();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            scene_s!("island-collapsed", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Collapsed;
                s.pinned = false;
                s.clock_label = "9:41".to_string();
                s.clock_ampm = "9:41 AM".to_string();
                s.clock_hhmm = u16::MAX;
                s.battery_percent = Some(100);
                s.battery_charging = Some(true);
            }),
            scene_s!("island-open", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Timer;
                s.clipboard.clear();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            scene_s!("notch-graphite", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Timer;
                s.surface = Surface::Graphite;
                s.clipboard.clear();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            scene_s!("notch-glass", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Timer;
                s.surface = Surface::Glass;
                s.clipboard.clear();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            scene_s!("island-graphite", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Timer;
                s.surface = Surface::Graphite;
                s.clipboard.clear();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            scene_s!("island-glass", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Timer;
                s.surface = Surface::Glass;
                s.clipboard.clear();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            scene_s!("notch-shelf-clipboard", |s| {
                shelf_clipboard_text_scene(s, Shape::Notch, Theme::Ios);
            }),
            scene_s!("island-shelf-clipboard", |s| {
                shelf_clipboard_text_scene(s, Shape::Island, Theme::Ios);
            }),
            scene_s!("notch-shelf-clipboard-images", |s| {
                shelf_clipboard_images_scene(s, Shape::Notch, Theme::Ios);
            }),
            scene_s!("notch-shelf-clipboard-pinned", |s| {
                shelf_clipboard_pinned_scene(s, Shape::Notch, Theme::Ios);
            }),
            scene_s!("notch-shelf-tiles", |s| {
                shelf_tiles_scene(s);
            }),
            scene_s!("notch-clipboard-categories", |s| {
                shelf_clipboard_categories_scene(s);
            }),
            scene_s!("notch-shelf-redesign", |s| {
                shelf_redesign_scene(s);
            }),
            scene_s!("notch-clipboard-redesign", |s| {
                clipboard_redesign_scene(s);
            }),
            scene_s!("notch-capture-panel", |s| {
                capture_panel_scene(s);
            }),
            scene_s!("notch-media", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Media;
                s.media = MediaState::default();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            scene_s!("island-media", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Media;
                s.media = MediaState::default();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            scene_s!("notch-media-playing", |s| {
                media_scene(s, Shape::Notch, Visibility::Open);
            }),
            scene_s!("island-media-playing", |s| {
                media_scene(s, Shape::Island, Visibility::Open);
            }),
            scene_s!("notch-media-segments", |s| {
                media_scene(s, Shape::Notch, Visibility::Open);
                s.media_progress = ProgressStyle::Segments;
            }),
            scene_s!("island-media-segments", |s| {
                media_scene(s, Shape::Island, Visibility::Open);
                s.media_progress = ProgressStyle::Segments;
            }),
            scene_s!("notch-media-seek", |s| {
                media_scene(s, Shape::Notch, Visibility::Open);
                s.media_scrub = Some(0.65);
            }),
            scene_s!("island-media-seek", |s| {
                media_scene(s, Shape::Island, Visibility::Open);
                s.media_scrub = Some(0.65);
            }),
            scene_s!("notch-media-collapsed", |s| {
                media_scene(s, Shape::Notch, Visibility::Collapsed);
            }),
            scene_s!("island-media-collapsed", |s| {
                media_scene(s, Shape::Island, Visibility::Collapsed);
            }),
            scene_s!("notch-system", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::System;
                s.system = SystemState::default();
                s.system_next_sample = 0.0;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            scene_s!("island-system", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::System;
                s.system = SystemState::default();
                s.system_next_sample = 0.0;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            scene_s!("notch-memory-panel", |s| {
                memory_panel_scene(s);
            }),
            scene_s!("notch-controls", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Controls;
                s.audio = AudioState::default();
                s.audio_next_refresh = 0.0;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            scene_s!("island-controls", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Controls;
                s.audio = AudioState::default();
                s.audio_next_refresh = 0.0;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            scene_s!("notch-controls-bright", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Controls;
                s.audio = AudioState::default();
                s.audio_next_refresh = 0.0;
                s.brightness = BrightnessSnapshot {
                    percent: Some(80),
                    supported: true,
                    reason: None,
                };
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            scene_s!("island-controls-bright", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Controls;
                s.audio = AudioState::default();
                s.audio_next_refresh = 0.0;
                s.brightness = BrightnessSnapshot {
                    percent: Some(80),
                    supported: true,
                    reason: None,
                };
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            scene_s!("notch-controls-radio", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Controls;
                s.audio = AudioState::default();
                s.audio_next_refresh = 0.0;
                s.radios = RadioSnapshot {
                    wifi: Some(true),
                    bluetooth: Some(false),
                    reason: None,
                };
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            scene_s!("island-controls-radio", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Controls;
                s.audio = AudioState::default();
                s.audio_next_refresh = 0.0;
                s.radios = RadioSnapshot {
                    wifi: Some(true),
                    bluetooth: Some(false),
                    reason: None,
                };
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            scene_s!("notch-calc", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Calculator;
                s.calculator = CalculatorState::default();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            scene_s!("island-calc", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Calculator;
                s.calculator = CalculatorState::default();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            scene_s!("notch-links", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Links;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            scene_s!("island-links", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Links;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            scene_s!("notch-shelf", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Shelf;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            scene_s!("island-shelf", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Shelf;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            scene_s!("notch-calls", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Calls;
                s.audio = AudioState::default();
                s.audio_next_refresh = 0.0;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            scene_s!("island-calls", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Calls;
                s.audio = AudioState::default();
                s.audio_next_refresh = 0.0;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            scene_s!("notch-notifications", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Notifications;
                s.notifications =
                    crate::panel::notifications::NotificationFeed::denied(HEADLESS_NOTIFICATIONS);
                s.notifications_clock_times = false;
                s.notifications_tx = None;
                s.notifications_next_refresh = 0.0;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            scene_s!("island-notifications", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Notifications;
                s.notifications =
                    crate::panel::notifications::NotificationFeed::denied(HEADLESS_NOTIFICATIONS);
                s.notifications_clock_times = false;
                s.notifications_tx = None;
                s.notifications_next_refresh = 0.0;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            // Material 3 Expressive skin scenes. The iOS scenes above stay
            // untouched; these set the theme explicitly for every tab.
            scene_s!("notch-collapsed-material", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Collapsed;
                s.pinned = false;
                s.theme = Theme::Material;
                s.surface = Surface::Black;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
                s.battery_percent = Some(100);
                s.battery_charging = Some(true);
            }),
            scene_s!("notch-timer-material", |s| {
                material_scene(s, PanelTab::Timer);
            }),
            scene_s!("notch-shelf-clipboard-material", |s| {
                shelf_clipboard_text_scene(s, Shape::Notch, Theme::Material);
            }),
            scene_s!("notch-media-material", |s| {
                material_scene(s, PanelTab::Media);
                s.media = MediaState::default();
                s.media_progress = ProgressStyle::Line;
            }),
            scene_s!("notch-media-playing-material", |s| {
                media_scene(s, Shape::Notch, Visibility::Open);
                s.theme = Theme::Material;
                s.surface = Surface::Black;
                s.settings.material_dynamic = false;
            }),
            scene_s!("notch-system-material", |s| {
                material_scene(s, PanelTab::System);
                s.system = SystemState::default();
                s.system_next_sample = 0.0;
            }),
            scene_s!("notch-controls-material", |s| {
                material_scene(s, PanelTab::Controls);
                reference_controls(s);
            }),
            scene_s!("island-controls-material", |s| {
                material_scene(s, PanelTab::Controls);
                s.shape = Shape::Island;
                reference_controls(s);
            }),
            scene_s!("notch-controls-material-tint", |s| {
                material_scene(s, PanelTab::Controls);
                s.accent = tokens::ACCENT_AMBER;
                s.settings.material_dynamic = true;
                reference_controls(s);
            }),
            scene_s!("notch-calc-material", |s| {
                material_scene(s, PanelTab::Calculator);
                s.calculator = CalculatorState::default();
            }),
            scene_s!("notch-links-material", |s| {
                material_scene(s, PanelTab::Links);
            }),
            scene_s!("notch-shelf-material", |s| {
                material_scene(s, PanelTab::Shelf);
            }),
            scene_s!("notch-calls-material", |s| {
                material_scene(s, PanelTab::Calls);
                s.audio = AudioState {
                    volume_percent: 62,
                    muted: false,
                    available: true,
                    has_sample: true,
                };
                s.audio_next_refresh = 0.0;
            }),
            scene_s!("notch-notifications-material", |s| {
                material_scene(s, PanelTab::Notifications);
                s.notifications =
                    crate::panel::notifications::NotificationFeed::denied(HEADLESS_NOTIFICATIONS);
                s.notifications_clock_times = false;
                s.notifications_tx = None;
                s.notifications_next_refresh = 0.0;
            }),
            // Haze bento skin scenes. The iOS and Material scenes above keep
            // their exact bytes; these set the Haze theme explicitly.
            scene_s!("notch-collapsed-haze", |s| {
                haze_collapsed(s);
            }),
            scene_s!("notch-timer-haze", |s| {
                haze_scene(s, PanelTab::Timer);
            }),
            scene_s!("notch-shelf-clipboard-haze", |s| {
                shelf_clipboard_text_scene(s, Shape::Notch, Theme::Haze);
            }),
            scene_s!("notch-media-haze", |s| {
                haze_scene(s, PanelTab::Media);
                s.media = MediaState::default();
                s.media_progress = ProgressStyle::Line;
            }),
            scene_s!("notch-media-playing-haze", |s| {
                media_scene(s, Shape::Notch, Visibility::Open);
                s.theme = Theme::Haze;
                s.surface = Surface::Black;
                s.settings.material_dynamic = false;
                s.settings.accent_source = AccentSource::Windows;
            }),
            scene_s!("notch-system-haze", |s| {
                haze_scene(s, PanelTab::System);
                s.system = SystemState::default();
                s.system_next_sample = 0.0;
            }),
            scene_s!("notch-controls-haze", |s| {
                haze_scene(s, PanelTab::Controls);
                s.audio = AudioState {
                    volume_percent: 62,
                    muted: false,
                    available: true,
                    has_sample: true,
                };
                s.audio_next_refresh = 0.0;
                s.brightness = BrightnessSnapshot {
                    percent: Some(100),
                    supported: true,
                    reason: None,
                };
                s.radios = RadioSnapshot {
                    wifi: Some(true),
                    bluetooth: Some(false),
                    reason: None,
                };
            }),
            scene_s!("notch-controls-haze-tint", |s| {
                haze_scene(s, PanelTab::Controls);
                s.accent = tokens::ACCENT_AMBER;
                s.settings.material_dynamic = true;
                s.audio = AudioState {
                    volume_percent: 62,
                    muted: false,
                    available: true,
                    has_sample: true,
                };
                s.audio_next_refresh = 0.0;
                s.brightness = BrightnessSnapshot {
                    percent: Some(100),
                    supported: true,
                    reason: None,
                };
                s.radios = RadioSnapshot {
                    wifi: Some(true),
                    bluetooth: Some(false),
                    reason: None,
                };
            }),
            scene_s!("notch-calc-haze", |s| {
                haze_scene(s, PanelTab::Calculator);
                s.calculator = CalculatorState::default();
            }),
            scene_s!("notch-links-haze", |s| {
                haze_scene(s, PanelTab::Links);
            }),
            scene_s!("notch-shelf-haze", |s| {
                haze_scene(s, PanelTab::Shelf);
            }),
            scene_s!("notch-calls-haze", |s| {
                haze_scene(s, PanelTab::Calls);
                s.audio = AudioState {
                    volume_percent: 62,
                    muted: false,
                    available: true,
                    has_sample: true,
                };
                s.audio_next_refresh = 0.0;
            }),
            scene_s!("notch-notifications-haze", |s| {
                haze_scene(s, PanelTab::Notifications);
                s.notifications =
                    crate::panel::notifications::NotificationFeed::denied(HEADLESS_NOTIFICATIONS);
                s.notifications_clock_times = false;
                s.notifications_tx = None;
                s.notifications_next_refresh = 0.0;
            }),
            // Nothing skin scenes. The iOS, Material and Haze scenes above keep
            // their exact bytes; these set the Nothing theme explicitly.
            scene_s!("notch-collapsed-nothing", |s| {
                nothing_collapsed(s);
            }),
            scene_s!("notch-timer-nothing", |s| {
                nothing_scene(s, PanelTab::Timer);
            }),
            scene_s!("notch-shelf-clipboard-nothing", |s| {
                shelf_clipboard_text_scene(s, Shape::Notch, Theme::Nthing);
            }),
            scene_s!("notch-media-nothing", |s| {
                nothing_scene(s, PanelTab::Media);
                s.media = MediaState::default();
                s.media_progress = ProgressStyle::Line;
            }),
            scene_s!("notch-media-playing-nothing", |s| {
                media_scene(s, Shape::Notch, Visibility::Open);
                s.theme = Theme::Nthing;
                s.surface = Surface::Black;
                s.settings.material_dynamic = false;
                s.settings.accent_source = AccentSource::Windows;
            }),
            scene_s!("notch-system-nothing", |s| {
                nothing_scene(s, PanelTab::System);
                s.system = SystemState::default();
                s.system_next_sample = 0.0;
            }),
            scene_s!("notch-controls-nothing", |s| {
                nothing_scene(s, PanelTab::Controls);
                s.audio = AudioState {
                    volume_percent: 62,
                    muted: false,
                    available: true,
                    has_sample: true,
                };
                s.audio_next_refresh = 0.0;
                s.brightness = BrightnessSnapshot {
                    percent: Some(80),
                    supported: true,
                    reason: None,
                };
                s.radios = RadioSnapshot {
                    wifi: Some(true),
                    bluetooth: Some(false),
                    reason: None,
                };
            }),
            scene_s!("notch-controls-nothing-accent", |s| {
                nothing_scene(s, PanelTab::Controls);
                s.settings.accent_source = AccentSource::Custom;
                s.settings.material_secondary = [0xF2, 0xB4, 0x4C];
                s.settings.material_dynamic = true;
                s.audio = AudioState {
                    volume_percent: 62,
                    muted: false,
                    available: true,
                    has_sample: true,
                };
                s.audio_next_refresh = 0.0;
                s.brightness = BrightnessSnapshot {
                    percent: Some(80),
                    supported: true,
                    reason: None,
                };
                s.radios = RadioSnapshot {
                    wifi: Some(true),
                    bluetooth: Some(false),
                    reason: None,
                };
            }),
            scene_s!("notch-calc-nothing", |s| {
                nothing_scene(s, PanelTab::Calculator);
                s.calculator = CalculatorState::default();
            }),
            scene_s!("notch-links-nothing", |s| {
                nothing_scene(s, PanelTab::Links);
            }),
            scene_s!("notch-shelf-nothing", |s| {
                nothing_scene(s, PanelTab::Shelf);
            }),
            scene_s!("notch-calls-nothing", |s| {
                nothing_scene(s, PanelTab::Calls);
                s.audio = AudioState {
                    volume_percent: 62,
                    muted: false,
                    available: true,
                    has_sample: true,
                };
                s.audio_next_refresh = 0.0;
            }),
            scene_s!("notch-notifications-nothing", |s| {
                nothing_scene(s, PanelTab::Notifications);
                s.notifications =
                    crate::panel::notifications::NotificationFeed::denied(HEADLESS_NOTIFICATIONS);
                s.notifications_clock_times = false;
                s.notifications_tx = None;
                s.notifications_next_refresh = 0.0;
            }),
            // Stage A Apps scenes: the same deterministic fixture under every
            // theme, so the four baselines differ only by the theme language.
            scene_s!("notch-apps-ios", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.theme = Theme::Ios;
                s.surface = Surface::Black;
                s.panel = PanelTab::Apps;
                s.apps = crate::panel::apps::AppsState::fixture();
                s.clock_label = "9:41".to_string();
                s.clock_ampm = "9:41 AM".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            scene_s!("notch-apps-material", |s| {
                material_scene(s, PanelTab::Apps);
                s.apps = crate::panel::apps::AppsState::fixture();
            }),
            scene_s!("notch-apps-haze", |s| {
                haze_scene(s, PanelTab::Apps);
                s.apps = crate::panel::apps::AppsState::fixture();
            }),
            scene_s!("notch-apps-nothing", |s| {
                nothing_scene(s, PanelTab::Apps);
                s.apps = crate::panel::apps::AppsState::fixture();
            }),
            // Round-3 collapsed styles, running countdowns, Shelf files and saved links.
            scene_s!("notch-minimal", |s| {
                minimal_scene(s, Shape::Notch);
            }),
            scene_s!("island-minimal", |s| {
                minimal_scene(s, Shape::Island);
            }),
            scene_s!("notch-collapsed-timer", |s| {
                timer_collapsed_scene(s, Shape::Notch, Theme::Ios);
            }),
            scene_s!("island-collapsed-timer", |s| {
                timer_collapsed_scene(s, Shape::Island, Theme::Ios);
            }),
            scene_s!("notch-collapsed-timer-material", |s| {
                timer_collapsed_scene(s, Shape::Notch, Theme::Material);
            }),
            scene_s!("notch-collapsed-timer-haze", |s| {
                timer_collapsed_scene(s, Shape::Notch, Theme::Haze);
            }),
            scene_s!("notch-collapsed-timer-nothing", |s| {
                timer_collapsed_scene(s, Shape::Notch, Theme::Nthing);
            }),
            scene_s!("notch-shelf-files", |s| {
                shelf_files_scene(s, Theme::Ios);
            }),
            scene_s!("notch-shelf-files-material", |s| {
                shelf_files_scene(s, Theme::Material);
            }),
            scene_s!("notch-shelf-files-haze", |s| {
                shelf_files_scene(s, Theme::Haze);
            }),
            scene_s!("notch-shelf-files-nothing", |s| {
                shelf_files_scene(s, Theme::Nthing);
            }),
            scene_s!("notch-links-saved", |s| {
                saved_links_scene(s, Theme::Ios);
            }),
            scene_s!("notch-links-saved-material", |s| {
                saved_links_scene(s, Theme::Material);
            }),
            scene_s!("notch-links-saved-haze", |s| {
                saved_links_scene(s, Theme::Haze);
            }),
            scene_s!("notch-links-saved-nothing", |s| {
                saved_links_scene(s, Theme::Nthing);
            }),
            // Older scene names keep working as Notch aliases.
            scene_s!("collapsed", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Collapsed;
                s.pinned = false;
                s.clock_label = "9:41".to_string();
                s.clock_ampm = "9:41 AM".to_string();
                s.clock_hhmm = u16::MAX;
                s.battery_percent = Some(100);
                s.battery_charging = Some(true);
            }),
            scene_s!("open", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Timer;
                s.clipboard.clear();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
        ],
        fonts: fonts::FONTS,
        families: (fonts::SANS_FAMILY, fonts::MONO_FAMILY),
        poll: Some(poll),
        ..AppSpec::new(
            "Openotch",
            (tokens::PANEL_WIDTH, tokens::PANEL_HEIGHT),
            NotchState::default,
            view,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openotch_ui::rune::{App, Env, Runtime};

    #[test]
    fn app_spec_registers_the_bundled_geist_families() {
        let spec = app_spec();
        assert_eq!(
            spec.fonts.len(),
            3,
            "the sans, mono and Nthing display faces are bundled"
        );
        assert_eq!(spec.families, ("Geist", "Geist Mono"));
        for font in spec.fonts {
            assert!(
                font.starts_with(&[0, 1, 0, 0]) || font.starts_with(b"OTTO"),
                "every bundled face is a TrueType or OpenType file"
            );
        }
    }

    #[test]
    fn metrics_for_all_shape_and_visibility_combinations() {
        assert_eq!(
            metrics(Shape::Notch, Visibility::Collapsed),
            NotchMetrics {
                width: 220.0,
                height: 28.0,
                radius: 14.0,
                top_gap: 0.0,
            }
        );
        assert_eq!(
            metrics(Shape::Notch, Visibility::Open),
            NotchMetrics {
                width: 500.0,
                height: 250.0,
                radius: 22.0,
                top_gap: 0.0,
            }
        );
        assert_eq!(
            metrics(Shape::Island, Visibility::Collapsed),
            NotchMetrics {
                width: 132.0,
                height: 30.0,
                radius: 15.0,
                top_gap: 6.0,
            }
        );
        assert_eq!(
            metrics(Shape::Island, Visibility::Open),
            NotchMetrics {
                width: 500.0,
                height: 250.0,
                radius: 22.0,
                top_gap: 6.0,
            }
        );
    }

    #[test]
    fn shape_uses_the_ios_liquid_glass_surface_and_sheen() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        for shape in [Shape::Notch, Shape::Island] {
            let mut rt = Runtime::new(
                NotchState {
                    shape,
                    ..Default::default()
                },
                view,
                viewport,
                Env::new(true, 1.0),
            );
            rt.frame(0.0);

            let notch = rt
                .elements()
                .into_iter()
                .find(|element| element.key.as_deref() == Some("notch"))
                .expect("the shape lays out");
            assert_eq!(
                notch.fill,
                openotch_ui::ios_tokens::IOS_GLASS_FALLBACK,
                "{shape:?} headless paints the dense glass fallback"
            );
            assert_eq!(
                notch.border_color,
                Some(openotch_ui::ios_tokens::IOS_GLASS_RIM_TOP),
                "{shape:?} draws the top stop of the gradient glass rim"
            );
            assert_eq!(
                notch.backdrop_blur, 0.0,
                "{shape:?} has no fixture wallpaper"
            );
            assert!(
                rt.find("notch-inner").is_none(),
                "{shape:?} drops the old inner edge band"
            );
            assert!(
                rt.find("notch-sheen").is_some(),
                "{shape:?} paints the top sheen layer"
            );
            assert!(
                rt.find("notch-lip").is_none(),
                "{shape:?} must not draw the old top lip"
            );
            assert!(
                rt.system_materials().is_empty(),
                "{shape:?} headless never requests a native material"
            );
        }
    }

    #[test]
    fn ios_notch_glass_uses_native_glass_and_fixture_blur() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let native_state = NotchState {
            native_glass: true,
            ..NotchState::default()
        };
        let mut native = Runtime::new(native_state, view, viewport, Env::new(true, 1.0));
        native.frame(0.0);
        let notch = element(&native, "notch").expect("the shape lays out");
        assert_eq!(
            notch.fill,
            Color::TRANSPARENT,
            "the outer notch leaves the tint to the host material layer"
        );
        let layer = element(&native, "notch-material").expect("the host material layer lays out");
        assert_eq!(
            layer.fill,
            openotch_ui::ios_tokens::IOS_GLASS_TINT,
            "native glass keeps the translucent tint"
        );
        assert!(layer.fill.a < 0.5, "the native fill stays translucent");
        let clip = element(&native, "notch-material-clip").expect("the corner clip wrapper");
        assert!(
            clip.clips,
            "the material layer sits inside a wrapper clipped to the notch corners"
        );
        let radius = metrics(Shape::Notch, Visibility::Collapsed).radius;
        assert_eq!(
            layer.radius, radius,
            "the material layer carries the notch radius"
        );
        assert_eq!(
            layer.rect[1],
            notch.rect[1] - radius,
            "the material rect starts one radius above the notch so its top pair falls outside the window"
        );
        assert_eq!(
            layer.rect[3],
            notch.rect[3] + radius,
            "the material layer reaches the notch bottom with the bottom pair rounded"
        );
        let draws = native.system_materials();
        assert_eq!(draws.len(), 1, "the iOS shell requests one Glass material");
        assert_eq!(draws[0].material, openotch_ui::rune::SystemMaterial::Glass);
        assert_eq!(
            draws[0].radius, radius,
            "the host blur rounds only the bottom pair, never the square top"
        );
        let params = draws[0].params();
        assert_eq!(
            params.get_tint_opacity(),
            Some(openotch_ui::ios_tokens::IOS_GLASS_TINT_OPACITY)
        );
        assert_eq!(
            params.get_luminosity_opacity(),
            Some(openotch_ui::ios_tokens::IOS_GLASS_LUMINOSITY)
        );
        assert_eq!(
            params.get_saturation(),
            Some(openotch_ui::ios_tokens::IOS_GLASS_SATURATION)
        );

        let fixture =
            NotchState::default().with_fixture_wallpaper(crate::glass::FIXTURE_GLASS_BLUR);
        let mut rt = Runtime::new(fixture, view, viewport, Env::new(true, 1.0));
        rt.frame(0.0);
        let notch = element(&rt, "notch").expect("the shape lays out");
        assert_eq!(
            notch.fill,
            openotch_ui::ios_tokens::IOS_GLASS_FALLBACK,
            "the fixture scene paints the dense fallback"
        );
        assert!(
            notch.fill.a > openotch_ui::ios_tokens::IOS_GLASS_TINT.a,
            "the dense fallback is more opaque than the native tint"
        );
        assert_eq!(
            notch.backdrop_blur,
            crate::glass::FIXTURE_GLASS_BLUR,
            "the fixture blur frosts the wallpaper behind the notch"
        );
    }

    #[test]
    fn material_and_collapsed_haze_notch_use_the_glass_recipes() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let material = openotch_ui::glass::material::glass();
        let haze = openotch_ui::glass::haze::glass();
        for (name, state, recipe) in [
            (
                "material-open",
                NotchState {
                    theme: Theme::Material,
                    visibility: Visibility::Open,
                    ..Default::default()
                },
                material,
            ),
            (
                "material-collapsed",
                NotchState {
                    theme: Theme::Material,
                    visibility: Visibility::Collapsed,
                    ..Default::default()
                },
                material,
            ),
            (
                "haze-collapsed",
                NotchState {
                    theme: Theme::Haze,
                    visibility: Visibility::Collapsed,
                    ..Default::default()
                },
                haze,
            ),
        ] {
            let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
            rt.frame(0.0);
            let notch = element(&rt, "notch").expect("{name}: the shape lays out");
            assert_eq!(notch.fill, recipe.fallback, "{name}: dense fallback fill");
            assert_eq!(
                notch.border_color,
                Some(recipe.rim_top),
                "{name}: gradient rim top stop"
            );
            assert_eq!(notch.backdrop_blur, 0.0, "{name}: no fixture wallpaper");
            assert!(
                rt.find("notch-sheen").is_some(),
                "{name}: paints the top sheen layer"
            );
            assert!(
                rt.system_materials().is_empty(),
                "{name}: headless never requests host Glass"
            );
        }

        for (name, theme, visibility, recipe) in [
            ("material", Theme::Material, Visibility::Open, material),
            ("haze", Theme::Haze, Visibility::Collapsed, haze),
        ] {
            let state = NotchState {
                theme,
                visibility,
                native_glass: true,
                ..Default::default()
            };
            let mut native = Runtime::new(state, view, viewport, Env::new(true, 1.0));
            native.frame(0.0);
            let notch = element(&native, "notch").expect("{name}: the shape lays out");
            let layer = element(&native, "notch-material")
                .unwrap_or_else(|| panic!("{name}: the host material layer lays out"));
            assert_eq!(layer.fill, recipe.tint, "{name}: native translucent tint");
            let expected_radius = if theme == Theme::Material {
                material.radius
            } else {
                metrics(Shape::Notch, visibility).radius
            };
            assert_eq!(
                layer.radius, expected_radius,
                "{name}: the material layer carries the notch radius"
            );
            assert_eq!(
                layer.rect[1],
                notch.rect[1] - expected_radius,
                "{name}: the material rect starts one radius above the notch"
            );
            let draws = native.system_materials();
            assert_eq!(draws.len(), 1, "{name}: requests one Glass material");
            assert_eq!(draws[0].material, openotch_ui::rune::SystemMaterial::Glass);
            assert_eq!(
                draws[0].radius, expected_radius,
                "{name}: the host blur keeps the bottom-pair radius only"
            );
            assert_eq!(
                draws[0].params().get_saturation(),
                recipe
                    .material
                    .expect("recipe carries Material params")
                    .get_saturation()
            );

            let fixture = NotchState {
                theme,
                visibility,
                ..NotchState::default().with_fixture_wallpaper(crate::glass::FIXTURE_GLASS_BLUR)
            };
            let mut rt = Runtime::new(fixture, view, viewport, Env::new(true, 1.0));
            rt.frame(0.0);
            let notch = element(&rt, "notch").expect("{name}: the shape lays out");
            assert_eq!(
                notch.fill, recipe.fallback,
                "{name}: fixture dense fallback"
            );
            assert_eq!(
                notch.backdrop_blur,
                crate::glass::FIXTURE_GLASS_BLUR,
                "{name}: fixture blur frosts the wallpaper"
            );
        }

        let open = NotchState {
            theme: Theme::Haze,
            visibility: Visibility::Open,
            ..Default::default()
        };
        let mut rt = Runtime::new(open, view, viewport, Env::new(true, 1.0));
        rt.frame(0.0);
        let notch = element(&rt, "notch").expect("open Haze shape lays out");
        let sheet = element(&rt, "haze-glass").expect("open Haze sheet lays out");
        assert_eq!(
            notch.fill,
            Color::TRANSPARENT,
            "the open Haze shell paints no competing body fill"
        );
        assert_eq!(
            notch.border_color, None,
            "the open Haze shell paints no competing rim"
        );
        assert_eq!(
            sheet.rect, notch.rect,
            "the Haze sheet is flush with the notch silhouette, never inset"
        );
        assert_eq!(
            sheet.radius, 0.0,
            "the notch sheet squares its top corners (top-left radius 0)"
        );
        assert_eq!(
            sheet.fill, haze.fallback,
            "the one sheet paints the dense fallback in headless scenes"
        );
        assert_eq!(
            notch.backdrop_blur, 0.0,
            "the fixture blur belongs to the panel sheet"
        );
    }

    #[test]
    fn the_notch_clips_square_top_corners_and_the_island_a_uniform_radius() {
        let radius = 22.0;
        assert_eq!(
            clip_radii(Shape::Notch, radius),
            [0.0, 0.0, radius, radius],
            "the flush Notch squares its top corners and rounds only the bottom"
        );
        let island = clip_radii(Shape::Island, radius);
        assert_eq!(
            island, [radius; 4],
            "the floating Island rounds all four corners"
        );
        assert!(
            island.iter().all(|&corner| corner == island[0]),
            "the Island uses one radius on every corner"
        );
    }

    #[test]
    fn notch_host_glass_squares_the_top_pair_and_the_island_keeps_one_material_node() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        // The flush Notch puts the host material on a clipped child with the
        // silhouette radius, one radius above the shape: Rune's single blur
        // radius then rounds only the bottom pair.
        let notch_state = NotchState {
            shape: Shape::Notch,
            visibility: Visibility::Open,
            theme: Theme::Ios,
            native_glass: true,
            ..Default::default()
        };
        let mut notch = Runtime::new(notch_state, view, viewport, Env::new(true, 1.0));
        notch.frame(0.0);
        let shape = element(&notch, "notch").expect("the notch lays out");
        let radius = metrics(Shape::Notch, Visibility::Open).radius;
        let layer = element(&notch, "notch-material").expect("the material child lays out");
        let clip = element(&notch, "notch-material-clip").expect("the clip wrapper lays out");
        assert!(
            clip.clips,
            "the wrapper clips the material to the notch corners"
        );
        assert_eq!(clip.radius, 0.0, "the wrapper paints no radius of its own");
        assert_eq!(
            shape.fill,
            Color::TRANSPARENT,
            "the outer notch paints no fill"
        );
        assert_eq!(
            shape.border_color,
            Some(openotch_ui::ios_tokens::IOS_GLASS_RIM_TOP),
            "the outer notch keeps the rim"
        );
        assert_eq!(
            layer.radius, radius,
            "the material layer carries the notch radius"
        );
        assert_eq!(layer.rect[0], shape.rect[0], "full width");
        assert_eq!(layer.rect[2], shape.rect[2], "full width");
        assert_eq!(
            layer.rect[1],
            shape.rect[1] - radius,
            "one radius above the shape: the top pair falls outside the window"
        );
        assert_eq!(
            layer.rect[3],
            shape.rect[3] + radius,
            "the layer covers the silhouette to the rounded bottom"
        );
        let draws = notch.system_materials();
        assert_eq!(draws.len(), 1, "one host material draw");
        assert_eq!(
            draws[0].radius, radius,
            "the host blur takes the bottom-pair radius, not a rounded top"
        );
        assert_eq!(
            draws[0].rect[1], layer.rect[1],
            "the blur starts above the shape"
        );
        assert_eq!(
            draws[0].rect[3], layer.rect[3],
            "the blur reaches the shape bottom"
        );

        // The all-round Island keeps the single-node material at its radius.
        let island_state = NotchState {
            shape: Shape::Island,
            visibility: Visibility::Open,
            theme: Theme::Ios,
            native_glass: true,
            ..Default::default()
        };
        let mut island = Runtime::new(island_state, view, viewport, Env::new(true, 1.0));
        island.frame(0.0);
        let shape = element(&island, "notch").expect("the island lays out");
        let radius = metrics(Shape::Island, Visibility::Open).radius;
        assert!(
            island.find("notch-material").is_none(),
            "the Island has no split material child"
        );
        assert_eq!(
            shape.fill,
            openotch_ui::ios_tokens::IOS_GLASS_TINT,
            "the Island node keeps the translucent tint"
        );
        assert_eq!(shape.radius, radius, "the Island keeps its uniform radius");
        let draws = island.system_materials();
        assert_eq!(draws.len(), 1, "one host material draw");
        assert_eq!(draws[0].radius, radius, "the Island blur stays all-round");
    }

    #[test]
    fn ios_default_accent_is_primary_ink_and_custom_accent_is_respected() {
        let mut ios = NotchState {
            theme: Theme::Ios,
            accent: tokens::ACCENT_CYAN,
            ..Default::default()
        };
        ios.settings.accent_source = AccentSource::Windows;
        assert_eq!(
            ios.resolved_accent(),
            tokens::TEXT_PRIMARY,
            "iOS does not follow the Windows accent"
        );
        assert_eq!(
            ios.palette().accent,
            tokens::TEXT_PRIMARY,
            "the iOS palette uses the white accent"
        );
        assert_eq!(
            ios.theme_tokens().accent,
            tokens::TEXT_PRIMARY,
            "the iOS theme tokens use the white accent"
        );
        ios.settings.accent_source = AccentSource::Custom;
        ios.settings.material_secondary = [0x7A, 0x9B, 0xFF];
        assert_eq!(
            ios.resolved_accent(),
            openotch_ui::srgb8(0x7A, 0x9B, 0xFF),
            "a custom accent is still respected"
        );
        // Material and Haze keep following the live Windows accent.
        for theme in [Theme::Material, Theme::Haze] {
            let state = NotchState {
                theme,
                accent: tokens::ACCENT_CYAN,
                ..Default::default()
            };
            assert_eq!(state.resolved_accent(), tokens::ACCENT_CYAN, "{theme:?}");
        }
    }

    #[test]
    fn body_gradients_and_fills_match_the_measured_materials() {
        assert_eq!(
            Surface::Black.body_gradient(),
            (tokens::BODY_TOP_BLACK, tokens::BODY_BOTTOM_BLACK)
        );
        assert_eq!(
            Surface::Graphite.body_gradient(),
            (tokens::BODY_TOP_GRAPHITE, tokens::BODY_BOTTOM_GRAPHITE)
        );
        assert_eq!(Surface::Black.body_fill(), tokens::BODY_BOTTOM_BLACK);
        assert_eq!(
            Surface::Glass.body_fill(),
            tokens::TRANSPARENT,
            "Glass carries its alpha in the gradient"
        );

        let (top, bottom) = Surface::Glass.body_gradient();
        assert_eq!(top.a, 0.86);
        assert_eq!(bottom.a, 0.86);
        assert_eq!(top.r, tokens::BODY_TOP_BLACK.r);
        assert_eq!(bottom.r, tokens::BODY_BOTTOM_BLACK.r);
    }

    #[test]
    fn settings_default_to_notch_with_launch_off() {
        assert_eq!(
            Settings::default(),
            Settings {
                schema: crate::config::CURRENT_SCHEMA,
                shape: Shape::Notch,
                surface: Surface::Black,
                theme: Theme::Ios,
                collapsed_style: crate::notch::CollapsedStyle::Bar,
                accent_source: crate::config::AccentSource::Windows,
                material_secondary: tokens::MATERIAL_SECONDARY_RGB,
                material_dynamic: false,
                display: DisplayChoice::Primary,
                launch_at_startup: false,
                reserve_space: false,
                exclude_from_capture: false,
                open_on: OpenTrigger::Hover,
                hover_open_delay_ms: tokens::HOVER_OPEN_DELAY_MS as u32,
                hover_leave_delay_ms: tokens::HOVER_LEAVE_DELAY_MS as u32,
                reduce_motion: false,
                remember_last_tool: true,
                last_tool: String::from("timer"),
                clock_seconds: false,
                timer_duration_secs: crate::timer::DEFAULT_TIMER_DURATION_SECS,
                shelf_files: Vec::new(),
                links: Vec::new(),
                media_progress: ProgressStyle::Line,
                clipboard_limit: crate::config::DEFAULT_CLIPBOARD_LIMIT,
                nothing_name: String::new(),
                search: openotch_platform::search::SearchSettings::default(),
                taskbar_enabled: true,
                taskbar_mode: crate::config::BarMode::Takeover,
                taskbar_all_displays: true,
                takeover_ack: false,
                taskbar_theme: crate::config::BarTheme::FollowNotch,
                taskbar_layout: crate::config::TaskbarLayout::Centered,
                taskbar_dock_size: crate::config::DockSize::Medium,
                taskbar_tray: true,
                taskbar_islands: true,
                taskbar_reserve_space: false,
                taskbar_auto_hide: true,
                taskbar_search_affordance: crate::config::SearchAffordance::Field,
                taskbar_search_bar: true,
                taskbar_acrylic: false,
                taskbar_pins: Vec::new(),
                start_pins: Vec::new(),
                preview_enabled: true,
                preview_size_percent: crate::config::DEFAULT_PREVIEW_SIZE_PERCENT,
                preview_middle_click_close: false,
                capture_windows_key: true,
                extras: crate::config::Extras::default(),
            }
        );
        assert_eq!(
            Settings::default().schema,
            crate::config::CURRENT_SCHEMA,
            "schema is current"
        );
    }

    #[test]
    fn display_defaults_to_primary_and_round_trips() {
        assert_eq!(
            Settings::default().display,
            DisplayChoice::Primary,
            "monitor selection starts on Primary"
        );

        let old: Settings = serde_json::from_str(r#"{"schema":1,"shape":"notch"}"#)
            .expect("an old settings file must still load");
        assert_eq!(
            old.display,
            DisplayChoice::Primary,
            "a file without display defaults to Primary"
        );

        let secondary: Settings =
            serde_json::from_str(r#"{"schema":1,"shape":"notch","display":"secondary"}"#)
                .expect("a saved Secondary choice must load");
        assert_eq!(secondary.display, DisplayChoice::Secondary);

        let follow: Settings =
            serde_json::from_str(r#"{"schema":1,"shape":"notch","display":"followcursor"}"#)
                .expect("a saved FollowCursor choice must load");
        assert_eq!(follow.display, DisplayChoice::FollowCursor);

        assert_eq!(
            serde_json::to_string(&DisplayChoice::Primary).expect("display serialises"),
            r#""primary""#
        );
        assert_eq!(
            serde_json::to_string(&DisplayChoice::FollowCursor).expect("display serialises"),
            r#""followcursor""#
        );
    }

    #[test]
    fn exclude_from_capture_defaults_off_and_round_trips() {
        assert!(
            !Settings::default().exclude_from_capture,
            "capture exclusion starts off"
        );

        let old: Settings = serde_json::from_str(r#"{"schema":1,"shape":"notch"}"#)
            .expect("an old settings file must still load");
        assert!(
            !old.exclude_from_capture,
            "a file without the field defaults off"
        );

        let saved: Settings =
            serde_json::from_str(r#"{"schema":1,"shape":"notch","exclude_from_capture":true}"#)
                .expect("a saved capture choice must round-trip");
        assert!(saved.exclude_from_capture);
    }

    #[test]
    fn surface_serialises_lowercase_and_defaults_to_black() {
        assert_eq!(Surface::default(), Surface::Black);
        assert_eq!(
            serde_json::to_string(&Surface::Black).expect("a surface serialises"),
            r#""black""#
        );
        assert_eq!(
            serde_json::to_string(&Surface::Graphite).expect("a surface serialises"),
            r#""graphite""#
        );
        assert_eq!(
            serde_json::to_string(&Surface::Glass).expect("a surface serialises"),
            r#""glass""#
        );
        let glass: Surface = serde_json::from_str(r#""glass""#).expect("a surface loads");
        assert_eq!(glass, Surface::Glass);
    }

    #[test]
    fn surface_helpers_return_the_token_colours() {
        assert_eq!(Surface::Black.base(), tokens::SURFACE_BASE);
        assert_eq!(Surface::Black.raised(), tokens::SURFACE_RAISED);
        assert_eq!(Surface::Black.hover(), tokens::SURFACE_HOVER);

        assert_eq!(Surface::Graphite.base(), tokens::GRAPHITE_BASE);
        assert_eq!(Surface::Graphite.raised(), tokens::GRAPHITE_RAISED);
        assert_eq!(Surface::Graphite.hover(), tokens::GRAPHITE_HOVER);

        assert_eq!(Surface::Glass.base(), tokens::GLASS_BASE);
        assert_eq!(Surface::Glass.raised(), tokens::GLASS_RAISED);
        assert_eq!(Surface::Glass.hover(), tokens::GLASS_HOVER);

        assert_eq!(Surface::Glass.base().a, 0.86, "Glass body is 86% opaque");
        assert_eq!(Surface::Glass.raised().a, 0.90);
        assert_eq!(Surface::Glass.hover().a, 0.92);
        assert_eq!(
            Surface::Glass.base().r,
            Surface::Black.base().r,
            "Glass keeps the Black body hue"
        );
        assert!(
            Surface::Graphite.base().r > Surface::Black.base().r,
            "Graphite is lighter than Black"
        );
    }

    #[test]
    fn deserialising_an_old_settings_file_defaults_launch_and_reserve_off() {
        let settings: Settings = serde_json::from_str(r#"{"schema":1,"shape":"notch"}"#)
            .expect("an old settings file must still load");
        assert_eq!(settings.shape, Shape::Notch);
        assert_eq!(
            settings.surface,
            Surface::Black,
            "the legacy serde default stays black"
        );
        assert_eq!(
            settings.clone().normalize().surface,
            Surface::Glass,
            "an old file maps to glass for the iOS shell"
        );
        assert!(!settings.launch_at_startup);
        assert!(!settings.reserve_space, "reserve_space defaults off");

        let island: Settings = serde_json::from_str(r#"{"schema":1,"shape":"island"}"#)
            .expect("an old island file must still load");
        assert_eq!(island.shape, Shape::Island);
        assert_eq!(island.surface, Surface::Black);
        assert!(!island.launch_at_startup);
        assert!(!island.reserve_space);

        let reserved: Settings =
            serde_json::from_str(r#"{"schema":1,"shape":"notch","reserve_space":true}"#)
                .expect("a saved reservation must round-trip");
        assert!(reserved.reserve_space);

        let glass: Settings =
            serde_json::from_str(r#"{"schema":1,"shape":"notch","surface":"glass"}"#)
                .expect("a saved surface must round-trip");
        assert_eq!(glass.surface, Surface::Glass);
    }

    #[test]
    fn hover_in_opens_and_hover_out_collapses() {
        let mut state = NotchState::default();
        assert!(step(&mut state, NotchEvent::Hover(true)));
        assert_eq!(state.visibility, Visibility::Open);
        assert!(step(&mut state, NotchEvent::Hover(false)));
        assert_eq!(state.visibility, Visibility::Collapsed);
    }

    #[test]
    fn hover_out_while_pinned_stays_open() {
        let mut state = NotchState {
            visibility: Visibility::Open,
            pinned: true,
            ..Default::default()
        };
        assert!(!step(&mut state, NotchEvent::Hover(false)));
        assert_eq!(state.visibility, Visibility::Open);
    }

    #[test]
    fn press_opens_a_collapsed_notch_without_pinning() {
        let mut state = NotchState::default();
        assert!(step(&mut state, NotchEvent::Press));
        assert!(!state.pinned, "a shape press never pins the notch");
        assert_eq!(state.visibility, Visibility::Open);
        assert!(step(&mut state, NotchEvent::Hover(false)));
        assert_eq!(
            state.visibility,
            Visibility::Collapsed,
            "leaving after a press collapses the transient open"
        );
    }

    #[test]
    fn press_while_open_is_a_noop_and_keeps_pin() {
        let mut open = NotchState {
            visibility: Visibility::Open,
            ..Default::default()
        };
        assert!(!step(&mut open, NotchEvent::Press));
        assert!(!open.pinned);
        assert_eq!(open.visibility, Visibility::Open);

        let mut pinned = NotchState {
            visibility: Visibility::Open,
            pinned: true,
            ..Default::default()
        };
        assert!(!step(&mut pinned, NotchEvent::Press));
        assert!(pinned.pinned, "a press does not clear an explicit pin");
        assert_eq!(pinned.visibility, Visibility::Open);
    }

    #[test]
    fn raw_pointer_leave_only_collapses_a_press_opened_transient() {
        // A press opens transiently; the raw leave ends it at once.
        let mut state = NotchState::default();
        assert!(step(&mut state, NotchEvent::Press));
        assert!(state.transient_open);
        assert!(step(&mut state, NotchEvent::PointerLeave));
        assert_eq!(state.visibility, Visibility::Collapsed);
        assert!(!state.transient_open);
        // It stays collapsed while the pointer is outside.
        assert!(!step(&mut state, NotchEvent::PointerLeave));
        assert_eq!(state.visibility, Visibility::Collapsed);

        // A hover-opened notch ignores the raw leave and keeps the leave delay.
        let mut hovered = NotchState::default();
        assert!(step(&mut hovered, NotchEvent::Hover(true)));
        assert!(!hovered.transient_open);
        assert!(!step(&mut hovered, NotchEvent::PointerLeave));
        assert_eq!(hovered.visibility, Visibility::Open);
        assert!(step(&mut hovered, NotchEvent::Hover(false)));
        assert_eq!(hovered.visibility, Visibility::Collapsed);

        // A completed hover claims a press-opened transient before the raw leave.
        let mut claimed = NotchState::default();
        assert!(step(&mut claimed, NotchEvent::Press));
        assert!(!step(&mut claimed, NotchEvent::Hover(true)));
        assert!(!claimed.transient_open);
        assert!(!step(&mut claimed, NotchEvent::PointerLeave));
        assert_eq!(
            claimed.visibility,
            Visibility::Open,
            "the hover owns the leave delay after claiming the press-open"
        );

        // A pin still wins over the transient leave.
        let mut pinned = NotchState::default();
        assert!(step(&mut pinned, NotchEvent::Press));
        pinned.pinned = true;
        assert!(!step(&mut pinned, NotchEvent::PointerLeave));
        assert_eq!(pinned.visibility, Visibility::Open);
        assert!(!pinned.transient_open);

        // The shortcut toggle clears the transient marker and collapses.
        let mut toggled = NotchState::default();
        assert!(step(&mut toggled, NotchEvent::Press));
        assert!(step(&mut toggled, NotchEvent::Toggle));
        assert_eq!(toggled.visibility, Visibility::Collapsed);
        assert!(!toggled.transient_open);
    }

    #[test]
    fn collapse_unpinned_clears_a_press_transient() {
        let mut state = NotchState::default();
        assert!(step(&mut state, NotchEvent::Press));
        assert!(state.transient_open);
        assert!(collapse_unpinned(&mut state));
        assert_eq!(state.visibility, Visibility::Collapsed);
        assert!(
            !state.transient_open,
            "a hidden overlay forgets the transient"
        );
    }

    #[test]
    fn toggle_opens_a_collapsed_notch_and_collapses_an_open_one() {
        let mut state = NotchState::default();
        assert!(step(&mut state, NotchEvent::Toggle));
        assert_eq!(state.visibility, Visibility::Open, "toggle opens");
        assert!(step(&mut state, NotchEvent::Toggle));
        assert_eq!(state.visibility, Visibility::Collapsed, "toggle collapses");
    }

    #[test]
    fn toggle_clears_a_pin_before_changing_visibility() {
        let mut state = NotchState {
            visibility: Visibility::Open,
            pinned: true,
            ..Default::default()
        };
        assert!(step(&mut state, NotchEvent::Toggle));
        assert!(!state.pinned, "the shortcut never leaves a stale pin");
        assert_eq!(state.visibility, Visibility::Collapsed);

        assert!(step(&mut state, NotchEvent::Toggle));
        assert!(!state.pinned, "opening from the shortcut is not a pin");
        assert_eq!(state.visibility, Visibility::Open);
        assert!(!state.is_snoozed(), "the escape press clears the snooze");
    }

    #[test]
    fn toggle_while_open_collapses_and_snoozes_automatic_opening() {
        for style in [CollapsedStyle::Bar, CollapsedStyle::MinimalLine] {
            let mut state = NotchState {
                collapsed_style: style,
                visibility: Visibility::Open,
                ..Default::default()
            };
            assert!(step(&mut state, NotchEvent::Toggle));
            assert_eq!(state.visibility, Visibility::Collapsed, "{style:?} closes");
            assert!(state.is_snoozed(), "{style:?} closing arms the snooze");
            assert!(state.snooze_pending);
            assert!(!state.pinned && !state.transient_open);

            // While snoozed, hover and press opening are ignored.
            assert!(!step(&mut state, NotchEvent::Hover(true)));
            assert_eq!(state.visibility, Visibility::Collapsed);
            assert!(!step(&mut state, NotchEvent::Press));
            assert_eq!(state.visibility, Visibility::Collapsed);
            assert!(!step(&mut state, NotchEvent::Hover(false)));
            assert!(!step(&mut state, NotchEvent::PointerLeave));
            assert_eq!(state.visibility, Visibility::Collapsed);
            assert!(state.is_snoozed(), "ignored input keeps the snooze");

            // The shortcut is the escape hatch: it cancels the snooze and opens.
            assert!(step(&mut state, NotchEvent::Toggle));
            assert_eq!(state.visibility, Visibility::Open);
            assert!(!state.is_snoozed() && !state.snooze_pending);
            assert_eq!(state.snoozed_until, None);
        }

        // A press-opened notch snoozes on the shortcut just the same.
        let mut pressed = NotchState::default();
        assert!(step(&mut pressed, NotchEvent::Press));
        assert!(
            !step(&mut pressed, NotchEvent::Hover(true)),
            "hover claims it"
        );
        assert!(step(&mut pressed, NotchEvent::Toggle));
        assert_eq!(pressed.visibility, Visibility::Collapsed);
        assert!(pressed.is_snoozed());
        assert!(!step(&mut pressed, NotchEvent::Press));
        assert_eq!(pressed.visibility, Visibility::Collapsed);
    }

    #[test]
    fn snooze_deadline_suppresses_opening_until_poll_clears_it() {
        let mut state = NotchState::default();
        assert!(step(&mut state, NotchEvent::Hover(true)));
        assert!(step(&mut state, NotchEvent::Toggle));
        assert!(state.snooze_pending);
        let mut tx = Tx::default();
        assert!(!poll_snooze(&mut state, 10.0, &mut tx));
        assert!(!state.snooze_pending);
        assert_eq!(state.snoozed_until, Some(10.0 + tokens::NOTCH_SNOOZE_SECS));
        assert!(!step(&mut state, NotchEvent::Hover(true)));
        assert!(!step(&mut state, NotchEvent::Press));
        assert_eq!(state.visibility, Visibility::Collapsed);
        assert!(!poll_snooze(&mut state, 44.9, &mut tx));
        assert!(state.is_snoozed());
        assert!(
            poll_snooze(&mut state, 45.0, &mut tx),
            "the deadline clears and reports a change"
        );
        assert!(!state.is_snoozed());
        assert_eq!(state.snoozed_until, None);
        assert!(
            !poll_snooze(&mut state, 46.0, &mut tx),
            "cleared snoozes arm nothing"
        );
        assert!(
            step(&mut state, NotchEvent::Hover(true)),
            "hover opens again after the snooze"
        );
        assert_eq!(state.visibility, Visibility::Open);

        // Press opens again after expiry too.
        let mut pressed = NotchState::default();
        assert!(step(&mut pressed, NotchEvent::Press));
        assert!(step(&mut pressed, NotchEvent::Toggle));
        let mut tx = Tx::default();
        poll_snooze(&mut pressed, 0.0, &mut tx);
        assert!(!step(&mut pressed, NotchEvent::Press));
        assert!(!poll_snooze(
            &mut pressed,
            tokens::NOTCH_SNOOZE_SECS - 0.1,
            &mut tx
        ));
        assert!(poll_snooze(
            &mut pressed,
            tokens::NOTCH_SNOOZE_SECS,
            &mut tx
        ));
        assert!(step(&mut pressed, NotchEvent::Press));
        assert_eq!(pressed.visibility, Visibility::Open);

        // Toggle while snoozed cancels the deadline and opens.
        let mut escape = NotchState::default();
        assert!(step(&mut escape, NotchEvent::Hover(true)));
        assert!(step(&mut escape, NotchEvent::Toggle));
        poll_snooze(&mut escape, 1.0, &mut tx);
        assert!(escape.snoozed_until.is_some());
        assert!(step(&mut escape, NotchEvent::Toggle));
        assert_eq!(escape.visibility, Visibility::Open);
        assert!(!escape.is_snoozed());
        assert_eq!(escape.snoozed_until, None);

        // Hiding the overlay clears only the transient; the snooze deadline survives.
        let mut hidden = NotchState::default();
        assert!(step(&mut hidden, NotchEvent::Hover(true)));
        assert!(step(&mut hidden, NotchEvent::Toggle));
        poll_snooze(&mut hidden, 0.0, &mut tx);
        assert!(hidden.snoozed_until.is_some());
        assert!(!collapse_unpinned(&mut hidden));
        assert_eq!(hidden.visibility, Visibility::Collapsed);
        assert!(hidden.is_snoozed(), "collapse_unpinned keeps the snooze");
        assert!(!step(&mut hidden, NotchEvent::Hover(true)));
        assert_eq!(hidden.visibility, Visibility::Collapsed);
    }

    #[test]
    fn snoozed_minimal_line_ignores_hover_and_press_in_the_view() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let open_delay = tokens::HOVER_OPEN_DELAY_MS as f64 / 1_000.0;
        let leave_delay = tokens::HOVER_LEAVE_DELAY_MS as f64 / 1_000.0;
        let state = NotchState {
            shape: Shape::Island,
            theme: Theme::Ios,
            visibility: Visibility::Collapsed,
            collapsed_style: CollapsedStyle::MinimalLine,
            snoozed_until: Some(100.0),
            ..Default::default()
        };
        let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
        rt.frame(0.0);
        let hit = element(&rt, "notch").expect("the hover target lays out");
        let x = hit.rect[0] + hit.rect[2] / 2.0;
        let (top_x, top_y) = (x, 0.5);
        rt.pointer_move(top_x, top_y);
        rt.frame(open_delay + 0.05);
        assert_eq!(
            rt.state.visibility,
            Visibility::Collapsed,
            "a snoozed minimal line ignores hover at the top edge"
        );
        rt.pointer_down(top_x, top_y);
        rt.pointer_up(top_x, top_y);
        rt.frame(0.0);
        assert_eq!(
            rt.state.visibility,
            Visibility::Collapsed,
            "a snoozed minimal line ignores a press"
        );
        rt.pointer_move(1.0, top_y);
        rt.frame(leave_delay + 0.03);

        // The poll deadline clears the snooze and a fresh hover opens normally.
        let mut tx = Tx::default();
        assert!(poll_snooze(&mut rt.state, 100.0, &mut tx));
        assert!(!rt.state.is_snoozed());
        rt.invalidate();
        rt.frame(0.0);
        rt.pointer_move(top_x, top_y);
        rt.frame(open_delay * 0.5);
        assert_eq!(rt.state.visibility, Visibility::Collapsed);
        rt.frame(open_delay * 0.5 + 0.03);
        assert_eq!(
            rt.state.visibility,
            Visibility::Open,
            "hover opens after the snooze deadline cleared"
        );
    }

    #[test]
    fn snooze_arms_one_wake_and_clears_without_idle_polling() {
        fn empty_view(_: &NotchState, _: &mut Cx<NotchState>) -> El {
            el()
        }
        let mut closed = NotchState::default();
        assert!(step(&mut closed, NotchEvent::Hover(true)));
        assert!(step(&mut closed, NotchEvent::Toggle));
        assert!(closed.snooze_pending);
        let spec = AppSpec {
            poll: Some(poll_snooze),
            ..AppSpec::new("snooze", (100.0, 100.0), NotchState::default, empty_view)
        };
        let mut rt = App::new(spec)
            .init(move || closed.clone())
            .headless_runtime((100.0, 100.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(
            !rt.state.snooze_pending,
            "the first poll starts the deadline"
        );
        let until = rt
            .state
            .snoozed_until
            .expect("poll sets the snooze deadline");
        assert!(
            (until - tokens::NOTCH_SNOOZE_SECS).abs() < 1e-6,
            "the deadline is poll t + {} s, got {until}",
            tokens::NOTCH_SNOOZE_SECS
        );
        let wake = rt.wake_deadline().expect("the snooze arms one wake");
        assert!(
            (wake - until).abs() < 0.05,
            "wake {wake} must land on the snooze deadline {until}"
        );
        rt.frame(10.0);
        assert!(rt.state.is_snoozed());
        let wake = rt.wake_deadline().expect("the remaining time stays armed");
        assert!(
            (wake - until).abs() < 0.05,
            "re-armed wake {wake} keeps the same deadline {until}"
        );
        rt.frame(tokens::NOTCH_SNOOZE_SECS - 10.0 + 0.1);
        assert!(!rt.state.is_snoozed(), "the deadline clears the snooze");
        assert_eq!(rt.state.snoozed_until, None);
        assert_eq!(
            rt.wake_deadline(),
            None,
            "no wake remains once the snooze cleared"
        );
        rt.frame(5.0);
        assert_eq!(rt.wake_deadline(), None, "not snoozed adds no timer");
    }

    #[test]
    fn timer_completion_does_not_open_a_snoozed_notch() {
        let mut timer = TimerState::default();
        timer.set_duration(60);
        timer.toggle(0.0);
        let mut state = NotchState {
            timer,
            visibility: Visibility::Open,
            ..Default::default()
        };
        assert!(step(&mut state, NotchEvent::Toggle));
        assert!(state.is_snoozed());
        assert_eq!(state.visibility, Visibility::Collapsed);
        let mut tx = Tx::default();
        poll(&mut state, 60.0, &mut tx);
        assert!(state.timer.is_finished());
        assert_eq!(
            state.visibility,
            Visibility::Collapsed,
            "a snoozed notch stays closed when the timer finishes"
        );
        assert_eq!(state.panel, PanelTab::Timer, "the notice waits on Timer");
        // The completion still forces the snooze deadline to start at this poll.
        assert_eq!(state.snoozed_until, Some(60.0 + tokens::NOTCH_SNOOZE_SECS));
    }

    #[test]
    fn collapse_unpinned_handles_hide_and_respects_a_pin() {
        let mut collapsed = NotchState::default();
        assert!(!collapse_unpinned(&mut collapsed), "already collapsed");
        assert_eq!(collapsed.visibility, Visibility::Collapsed);

        let mut open = NotchState {
            visibility: Visibility::Open,
            ..Default::default()
        };
        assert!(collapse_unpinned(&mut open), "an unpinned open notch hides");
        assert_eq!(open.visibility, Visibility::Collapsed);

        let mut pinned = NotchState {
            visibility: Visibility::Open,
            pinned: true,
            ..Default::default()
        };
        assert!(!collapse_unpinned(&mut pinned), "a pin wins over hide");
        assert_eq!(pinned.visibility, Visibility::Open);
    }

    /// The text of the element keyed `timer-value`, if it is mounted.
    fn timer_text(rt: &Runtime<NotchState>) -> Option<String> {
        rt.elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("timer-value"))
            .and_then(|element| element.text)
    }

    #[test]
    fn open_panel_has_the_timer_and_no_shape_selector() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                panel: PanelTab::Timer,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        for key in ["timer-value", "timer-toggle", "timer-reset"] {
            assert!(rt.find(key).is_some(), "the open panel must contain {key}");
        }
        assert!(
            rt.find("shape-notch").is_none() && rt.find("shape-island").is_none(),
            "the shape selector now lives only in the settings window"
        );
        assert_eq!(timer_text(&rt).as_deref(), Some("25:00"));
    }

    /// A headless runtime attached to the real app spec, so `poll` runs each
    /// frame as it does in the app. The state opens the panel with a fresh timer.
    fn timer_runtime() -> Runtime<NotchState> {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        App::new(app_spec())
            .init(|| NotchState {
                visibility: Visibility::Open,
                panel: PanelTab::Timer,
                ..NotchState::default()
            })
            .headless_runtime(viewport, Env::new(true, 1.0))
    }

    #[cfg(all(feature = "glass-spike", target_os = "windows"))]
    #[test]
    fn glass_spike_layer_draws_only_after_a_frame_is_ready() {
        let state = NotchState {
            glass: Some(openotch_ui::rune::NativeSurface::new()),
            ..NotchState::default()
        };
        let viewport = (
            tokens::NOTCH_COLLAPSED_WIDTH * 2.0,
            tokens::NOTCH_COLLAPSED_HEIGHT * 2.0,
        );
        let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(
            rt.find("glass-spike").is_none(),
            "without a pushed frame the painted fallback stays"
        );

        rt.state.glass_ready.store(true, Ordering::Release);
        rt.invalidate();
        rt.frame(0.1);
        assert!(
            rt.find("glass-spike").is_some(),
            "a ready shared frame is the body layer"
        );
    }

    #[test]
    fn timer_controls_start_pause_and_reset() {
        let mut rt = timer_runtime();
        rt.frame(0.0);
        assert_eq!(timer_text(&rt).as_deref(), Some("25:00"));

        // Start.
        let (x, y) = rt.find("timer-toggle").expect("toggle button");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(rt.state.timer.is_running());
        assert!(!rt.state.pinned, "a timer press must not pin the shape");

        // One virtual second later the countdown shows 24:59.
        rt.frame(1.0);
        assert_eq!(
            timer_text(&rt).as_deref(),
            Some("24:59"),
            "timer state {:?}",
            rt.state.timer
        );

        // Pause.
        let (x, y) = rt.find("timer-toggle").expect("toggle button");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(!rt.state.timer.is_running());

        // Reset returns to 25:00 and stays paused.
        let (x, y) = rt.find("timer-reset").expect("reset button");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(timer_text(&rt).as_deref(), Some("25:00"));
        assert!(!rt.state.timer.is_running());
        assert_eq!(rt.state.timer.remaining_secs(), 1500);
    }

    #[test]
    fn set_clock_formats_and_only_reports_visible_changes() {
        let mut state = NotchState::default();
        assert_eq!(state.clock_label, "9:41");
        assert_eq!(state.clock_hhmm, u16::MAX);

        // The first reading replaces the placeholder pair and text.
        assert!(set_clock(&mut state, 13, 7));
        assert_eq!(state.clock_label, "1:07");
        assert_eq!(state.clock_hhmm, (13u16 << 8) | 7);

        // The same minute is a no-op: no relabel, not visible.
        assert!(!set_clock(&mut state, 13, 7));
        assert_eq!(state.clock_label, "1:07");

        // A new minute is visible.
        assert!(set_clock(&mut state, 13, 8));
        assert_eq!(state.clock_label, "1:08");

        // A different pair that formats the same is not a visible change.
        assert!(!set_clock(&mut state, 1, 8));
        assert_eq!(state.clock_label, "1:08");
        assert_eq!(state.clock_hhmm, (1u16 << 8) | 8);

        // Midnight renders as 12 and counts as a visible change.
        assert!(set_clock(&mut state, 0, 5));
        assert_eq!(state.clock_label, "12:05");
    }

    #[test]
    fn collapsed_scenes_show_the_clock_and_open_scene_shows_the_panel_title() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        for shape in [Shape::Notch, Shape::Island] {
            let mut rt = Runtime::new(
                NotchState {
                    shape,
                    ..Default::default()
                },
                view,
                viewport,
                Env::new(true, 1.0),
            );
            rt.frame(0.0);
            assert!(
                rt.find("clock").is_some(),
                "{shape:?} collapsed must contain the clock"
            );
            assert!(
                rt.elements().iter().any(|element| {
                    element.key.as_deref() == Some("clock")
                        && element.text.as_deref() == Some("9:41 AM")
                }),
                "{shape:?} collapsed must show the deterministic 9:41 AM iOS clock"
            );
        }

        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        assert!(
            rt.find("tab-timer").is_some(),
            "open scene must contain the Timer tab"
        );
        assert!(
            rt.find("tab-clipboard").is_none(),
            "the Clipboard tab merged into the Shelf"
        );
        assert!(
            rt.find("tab-shelf").is_some(),
            "open scene must contain the Shelf tab"
        );
        assert!(
            rt.find("tab-media").is_some(),
            "open scene must contain the Music tab"
        );
        assert!(
            rt.find("tab-links").is_some(),
            "open scene must contain the Links tab"
        );
        assert!(
            rt.elements().iter().any(|element| {
                element.key.as_deref() == Some("tab-timer")
                    && element.role == "tab"
                    && element.label.as_deref() == Some("Clock")
            }),
            "the selected Clock tab carries its accessible name and role"
        );
        assert!(
            rt.find("open-settings").is_some(),
            "the rail always draws the gear at its right edge"
        );
    }

    #[test]
    fn panel_tab_defaults_to_timer() {
        assert_eq!(PanelTab::default(), PanelTab::Timer);
    }

    #[test]
    fn open_panel_has_no_card_and_a_full_width_rail() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        assert!(
            rt.find("panel-card").is_none(),
            "the single raised card wrapper is gone"
        );
        let rail = rt
            .elements()
            .into_iter()
            .find(|element| element.role == "tablist")
            .expect("the rail lays out");
        let content_width = tokens::PANEL_WIDTH - 2.0 * tokens::PANEL_PADDING;
        assert!(
            (rail.rect[2] - content_width).abs() < 0.5,
            "rail width {} must span the content width {content_width}",
            rail.rect[2]
        );
        let gear = rt.find("open-settings").expect("the rail gear lays out");
        assert!(
            gear.0 > rail.rect[0] + rail.rect[2] * 0.75,
            "gear centre {} must sit at the right of the rail {:?}",
            gear.0,
            rail.rect
        );
    }

    #[test]
    fn timer_ring_is_compact() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                panel: PanelTab::Timer,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        let ring = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("timer-ring"))
            .expect("the timer ring lays out");
        assert!(
            (ring.rect[2] - tokens::TIMER_DIAL_SIZE).abs() < 0.5
                && (ring.rect[3] - tokens::TIMER_DIAL_SIZE).abs() < 0.5,
            "the ring must be the compact {} pt dial, got {:?}",
            tokens::TIMER_DIAL_SIZE,
            ring.rect
        );
    }

    #[test]
    fn timer_ring_follows_the_resolved_custom_accent_for_every_theme() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let custom = [0x7A, 0x9B, 0xFF];
        let expected = openotch_ui::srgb8(custom[0], custom[1], custom[2]);
        // The iOS Clock tab draws the 72 pt ring; the Nothing timer keeps its
        // primary Start action in white ink, so only iOS rings take the accent.
        let accent_mark = |rt: &Runtime<NotchState>| -> Option<Color> {
            if rt.state.theme == Theme::Nthing {
                rt.elements()
                    .into_iter()
                    .find(|element| element.text.as_deref() == Some("START") && !element.exiting)
                    .and_then(|element| element.text_color)
            } else {
                element(rt, "timer-ring").and_then(|ring| ring.border_color)
            }
        };
        for (theme, default_accent) in [
            (Theme::Ios, tokens::TEXT_PRIMARY),
            (Theme::Nthing, tokens::NOTHING_ACCENT),
        ] {
            let mut state = NotchState {
                visibility: Visibility::Open,
                panel: PanelTab::Timer,
                theme,
                ..Default::default()
            };
            state.settings.accent_source = AccentSource::Custom;
            state.settings.material_secondary = custom;
            let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
            rt.frame(0.0);
            assert_eq!(rt.state.resolved_accent(), expected, "{theme:?}");
            let wanted = if theme == Theme::Nthing {
                tokens::NOTHING_TEXT
            } else {
                expected
            };
            assert_eq!(
                accent_mark(&rt),
                Some(wanted),
                "{theme:?} timer ink follows the theme"
            );

            let mut plain = rt.state.clone();
            plain.settings.accent_source = AccentSource::Windows;
            plain.accent = default_accent;
            let mut plain_rt = Runtime::new(plain, view, viewport, Env::new(true, 1.0));
            plain_rt.frame(0.0);
            let wanted_plain = if theme == Theme::Nthing {
                tokens::NOTHING_TEXT
            } else {
                default_accent
            };
            assert_eq!(
                accent_mark(&plain_rt),
                Some(wanted_plain),
                "{theme:?} default timer ink stays theme-owned"
            );
        }
    }

    #[test]
    fn controls_tab_has_sliders_and_honest_unavailable_tiles() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                panel: PanelTab::Controls,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        for key in [
            "mute-toggle",
            "volume-slab",
            "audio-volume",
            "audio-state",
            "brightness-note",
            "controls-wifi",
            "controls-bluetooth",
            "controls-nightlight",
            "controls-focus",
            "controls-powermode",
        ] {
            assert!(
                rt.find(key).is_some(),
                "the Controls pane must contain {key}"
            );
        }
        assert!(
            has_text(&rt, "Unavailable"),
            "honest controls say Unavailable"
        );
    }

    #[test]
    fn material_controls_keep_every_real_port_and_honest_unavailable_tile() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                theme: Theme::Material,
                panel: PanelTab::Controls,
                brightness: BrightnessSnapshot {
                    percent: Some(100),
                    supported: true,
                    reason: None,
                },
                audio: AudioState {
                    volume_percent: 52,
                    muted: false,
                    available: true,
                    has_sample: true,
                },
                radios: RadioSnapshot {
                    wifi: Some(true),
                    bluetooth: Some(true),
                    reason: None,
                },
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        for key in [
            "brightness-slider",
            "brightness-value",
            "volume-slab",
            "audio-volume",
            "controls-wifi",
            "controls-bluetooth",
            "qs-wifi",
            "qs-bluetooth",
            "controls-nightlight",
            "qs-nightlight",
            "controls-focus",
            "qs-focus",
            "mute-toggle",
            "qs-mute",
            "controls-battery",
            "qs-battery",
            "controls-powermode",
            "qs-power-battery",
            "qs-power-balanced",
            "qs-power-performance",
        ] {
            assert!(
                rt.find(key).is_some(),
                "the Material Controls pane must contain {key}"
            );
        }
        let brightness = element(&rt, "brightness-value").expect("brightness value");
        assert_eq!(brightness.text.as_deref(), Some("100%"));
        let volume = element(&rt, "audio-volume").expect("volume value");
        assert_eq!(volume.text.as_deref(), Some("52%"));
        assert_eq!(
            element(&rt, "controls-nightlight")
                .expect("the night light tile")
                .label
                .as_deref(),
            Some("Night light (unavailable)")
        );
        assert_eq!(
            element(&rt, "controls-focus")
                .expect("the focus tile")
                .label
                .as_deref(),
            Some("Focus (unavailable)")
        );

        // The measured reference: two 73 pt tall capsules, two wide pills,
        // four equal squircle tiles and the segmented power tray.
        for key in ["brightness-slider", "volume-slab"] {
            let slab = element(&rt, key).expect("the capsule lays out");
            assert!(
                (slab.rect[2] - tokens::MATERIAL_SLAB_WIDTH).abs() < 0.6,
                "{key} width {} must be the 73 pt capsule",
                slab.rect[2]
            );
            assert!(
                slab.rect[3] >= 120.0,
                "{key} height {} must fill the tall content band",
                slab.rect[3]
            );
        }
        for key in ["qs-wifi", "qs-bluetooth"] {
            let pill = element(&rt, key).expect("the pill lays out");
            assert!(
                (pill.rect[3] - tokens::MATERIAL_PILL_HEIGHT).abs() < 0.6,
                "{key} height {}, want {}",
                pill.rect[3],
                tokens::MATERIAL_PILL_HEIGHT
            );
        }
        for key in [
            "controls-nightlight",
            "controls-focus",
            "mute-toggle",
            "controls-battery",
        ] {
            let tile = element(&rt, key).expect("the squircle lays out");
            assert!(
                tile.rect[2] >= 40.0 && tile.rect[3] >= 40.0,
                "{key} must stay at least 40 x 40, got {:?}",
                tile.rect
            );
        }
        let wifi = element(&rt, "qs-wifi").expect("wifi pill");
        let nightlight = element(&rt, "controls-nightlight").expect("tile row");
        let row_gap = nightlight.rect[1] - (wifi.rect[1] + wifi.rect[3]);
        assert!(
            (row_gap - tokens::MATERIAL_QS_ROW_GAP).abs() < 0.6,
            "the tile row sits {row_gap} pt under the pills, want {}",
            tokens::MATERIAL_QS_ROW_GAP
        );

        let footer = element(&rt, "controls-powermode").expect("the power tray");
        let content_width = tokens::PANEL_WIDTH - 2.0 * tokens::MATERIAL_PANEL_PADDING;
        assert!(
            (footer.rect[3] - tokens::MATERIAL_POWER_TRAY_HEIGHT).abs() < 0.6,
            "the power tray height {}, want {}",
            footer.rect[3],
            tokens::MATERIAL_POWER_TRAY_HEIGHT
        );
        assert!(
            (footer.rect[2] - (content_width - 2.0 * tokens::MATERIAL_POWER_TRAY_INSET)).abs()
                < 0.6,
            "power tray width {} must be the {content_width} pt content less {} pt each side",
            footer.rect[2],
            tokens::MATERIAL_POWER_TRAY_INSET
        );
        let tile = element(&rt, "controls-battery").expect("battery tile");
        let gap = footer.rect[1] - (tile.rect[1] + tile.rect[3]);
        assert!(
            (gap - tokens::PANEL_GAP).abs() < 0.6,
            "the power tray sits {gap} pt under the tiles, want {}",
            tokens::PANEL_GAP
        );
        for key in [
            "qs-power-battery",
            "qs-power-balanced",
            "qs-power-performance",
        ] {
            let segment = element(&rt, key).expect("power segment");
            assert!(
                (segment.rect[3] - tokens::MATERIAL_POWER_SEGMENT_HEIGHT).abs() < 0.6,
                "{key} height {}, want {}",
                segment.rect[3],
                tokens::MATERIAL_POWER_SEGMENT_HEIGHT
            );
        }
    }

    #[test]
    fn material_dynamic_uses_the_live_theme_not_the_stale_settings_copy() {
        let state = NotchState {
            theme: Theme::Material,
            accent: tokens::MATERIAL_SECONDARY,
            settings: Settings {
                material_dynamic: true,
                ..Settings::default()
            },
            ..Default::default()
        };
        assert_eq!(
            state.settings.theme,
            Theme::Ios,
            "the scene keeps the persisted copy at the default"
        );
        assert_ne!(
            state.theme_tokens().surface,
            tokens::MATERIAL_PAGE,
            "the live Material theme takes the dynamic tint"
        );
    }

    #[test]
    fn material_rail_selects_with_inverse_surface_and_no_dot() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                theme: Theme::Material,
                panel: PanelTab::Timer,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        let selected = element(&rt, "tab-timer").expect("the selected tab lays out");
        let theme = rt.state.theme_tokens();
        assert_eq!(
            selected.fill, theme.rail_selected,
            "the selected Material tab takes the inverse surface"
        );
        assert_eq!(
            selected.fill,
            tokens::MATERIAL_INVERSE_SURFACE,
            "the Material rail role is the measured inverse surface"
        );
        assert_ne!(
            selected.fill, theme.accent,
            "the selected Material tab is not a filled accent pill"
        );
        assert_ne!(
            selected.fill,
            tokens::PILL_BONE,
            "the selected Material tab is not bone"
        );
        assert!(
            (selected.rect[2] - tokens::MATERIAL_RAIL_WIDTH).abs() < 0.5
                && (selected.rect[3] - tokens::MATERIAL_RAIL_HEIGHT).abs() < 0.5,
            "the selected tab must be a 40 x 30 stadium, got {:?}",
            selected.rect
        );

        let idle = element(&rt, "tab-media").expect("an idle tab lays out");
        assert_eq!(
            idle.fill,
            tokens::TRANSPARENT,
            "an idle Material tab is transparent on the dark body"
        );

        // Material drops the iOS 3 pt selection dot.
        assert!(
            rt.elements().iter().all(|candidate| {
                !((candidate.rect[2] - tokens::TAB_DOT_SIZE).abs() < 0.1
                    && (candidate.rect[3] - tokens::TAB_DOT_SIZE).abs() < 0.1
                    && candidate.fill == tokens::TEXT_PRIMARY)
            }),
            "the Material rail must not draw the iOS selection dot"
        );
    }

    #[test]
    fn system_tiles_fill_the_content_width() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                panel: PanelTab::System,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        let mut total = 2.0 * tokens::PANEL_GAP;
        for key in [
            "system-cpu-tile",
            "system-memory-tile",
            "system-battery-tile",
        ] {
            let tile = rt
                .elements()
                .into_iter()
                .find(|element| element.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("the System pane must contain {key}"));
            assert!(
                (92.0..=148.0).contains(&tile.rect[2]),
                "{key} width {} must sit in the measured 92-148 range",
                tile.rect[2]
            );
            assert!(
                (64.0..=132.0).contains(&tile.rect[3]),
                "{key} height {} must sit in the measured 64-132 range",
                tile.rect[3]
            );
            total += tile.rect[2];
        }
        let content_width = tokens::PANEL_WIDTH - 2.0 * tokens::PANEL_PADDING;
        assert!(
            (total - content_width).abs() < 1.0,
            "the three tiles plus gaps {total} must fill the content width {content_width}"
        );
    }

    #[test]
    fn material_tab_rail_exposes_tab_roles_and_accessible_names() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                theme: Theme::Material,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        for (key, label) in [
            ("tab-media", "Music"),
            ("tab-timer", "Clock"),
            ("tab-links", "Links"),
            ("tab-notifications", "Notifications"),
            ("tab-shelf", "Shelf"),
            ("tab-calculator", "Calculator"),
            ("tab-controls", "Controls"),
            ("tab-system", "System"),
            ("tab-apps", "Apps"),
            ("tab-calls", "Calls"),
        ] {
            let tab = rt
                .elements()
                .into_iter()
                .find(|element| element.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("the tab rail must contain {key}"));
            assert_eq!(tab.role, "tab", "{key} must expose the tab role");
            assert_eq!(
                tab.label.as_deref(),
                Some(label),
                "{key} must carry its accessible name"
            );
            assert!(tab.focusable, "{key} must be keyboard focusable");
        }

        let rail = rt
            .elements()
            .into_iter()
            .find(|element| element.role == "tablist")
            .expect("the tab rail must expose the tablist role");
        assert_eq!(rail.label.as_deref(), Some("Panel"));
    }

    /// Whether any element in `rt` renders exactly `wanted`.
    fn has_text(rt: &Runtime<NotchState>, wanted: &str) -> bool {
        rt.elements()
            .iter()
            .any(|element| element.text.as_deref() == Some(wanted))
    }

    /// The laid-out element keyed `key`.
    fn element(rt: &Runtime<NotchState>, key: &str) -> Option<openotch_ui::rune::ElementInfo> {
        rt.elements()
            .into_iter()
            .find(|candidate| candidate.key.as_deref() == Some(key))
    }

    /// Whether `rt.hit_regions()` holds a native region matching `rect` (x, y, w, h).
    fn has_hit_region(rt: &Runtime<NotchState>, rect: [f32; 4]) -> bool {
        let want = [rect[0], rect[1], rect[0] + rect[2], rect[1] + rect[3]];
        rt.hit_regions().iter().any(|region| {
            region
                .iter()
                .zip(want.iter())
                .all(|(got, want)| (got - want).abs() < 1.0)
        })
    }

    #[test]
    fn system_and_apps_live_on_the_rail_after_more_is_removed() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                theme: Theme::Material,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        assert!(
            rt.find("tab-more").is_none(),
            "the More tab and its drawer are gone"
        );
        let controls = rt.find("tab-controls").expect("controls tab");
        let system = element(&rt, "tab-system").expect("system tab");
        let apps = element(&rt, "tab-apps").expect("apps tab");
        let calls = element(&rt, "tab-calls").expect("calls tab");
        let gear = rt.find("open-settings").expect("settings gear");
        for (tab, label) in [(&system, "System"), (&apps, "Apps")] {
            assert_eq!(tab.role, "tab");
            assert_eq!(tab.label.as_deref(), Some(label));
            assert!(tab.focusable, "{label} takes focus");
            assert!(tab.rect[2] > 0.0 && tab.rect[3] > 0.0);
        }
        assert!(
            controls.0 < system.rect[0]
                && system.rect[0] < apps.rect[0]
                && apps.rect[0] < calls.rect[0]
                && apps.rect[0] + apps.rect[2] <= gear.0,
            "rail order is Controls < System < Apps < Calls < gear"
        );

        press(&mut rt, "tab-system");
        assert_eq!(rt.state.panel, PanelTab::System);
        for key in ["system-cpu", "system-memory", "system-battery"] {
            assert!(rt.find(key).is_some(), "the System pane mounts {key}");
        }

        press(&mut rt, "tab-apps");
        assert_eq!(rt.state.panel, PanelTab::Apps);
        assert!(rt.find("apps-empty").is_some());
        assert!(
            rt.elements().iter().all(|candidate| {
                candidate.key.as_deref() != Some("more-timer")
                    && candidate.key.as_deref() != Some("more-apps")
            }),
            "no More tiles remain in any pane"
        );
    }

    /// The text of the clipboard row keyed `clipboard-{index}`, if mounted.
    fn clipboard_row(rt: &Runtime<NotchState>, index: usize) -> Option<String> {
        let key = format!("clipboard-{index}");
        rt.elements()
            .into_iter()
            .find(|element| !element.exiting && element.key.as_deref() == Some(key.as_str()))
            .and_then(|element| element.text)
    }

    #[test]
    fn shelf_tab_hosts_the_clipboard_section_and_clears() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                panel: PanelTab::Timer,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        assert!(rt.find("timer-value").is_some(), "Timer is the default tab");

        let (x, y) = rt.find("tab-shelf").expect("shelf tab");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.panel, PanelTab::Shelf);
        assert_eq!(
            rt.state.shelf_section,
            ShelfSection::Files,
            "the Shelf opens on its Files section"
        );
        assert!(!rt.state.pinned, "a tab press must not pin the shape");
        assert!(
            rt.find("timer-value").is_none(),
            "the Timer pane is unmounted"
        );
        assert!(
            rt.find("shelf-drop").is_some(),
            "Files shows the drop target"
        );
        let palette = rt.state.palette();
        assert_eq!(
            element(&rt, "shelf-section-files").map(|chip| chip.fill),
            Some(palette.selected),
            "the Files chip starts on the selected fill"
        );
        assert_eq!(
            element(&rt, "shelf-section-clipboard").map(|chip| chip.fill),
            Some(palette.hover),
            "the Clipboard chip starts idle"
        );

        press(&mut rt, "shelf-section-clipboard");
        assert_eq!(rt.state.shelf_section, ShelfSection::Clipboard);
        // A fresh runtime with the switched state renders the chips without the
        // press pointer's hover layer masking the selected fill.
        let mut switched = Runtime::new(rt.state.clone(), view, viewport, Env::new(true, 1.0));
        switched.frame(0.0);
        assert_eq!(
            element(&switched, "shelf-section-clipboard").map(|chip| chip.fill),
            Some(palette.selected),
            "the Clipboard chip becomes selected"
        );
        assert_eq!(
            element(&switched, "shelf-section-files").map(|chip| chip.fill),
            Some(palette.hover),
            "the Files chip becomes idle"
        );
        assert!(has_text(&rt, "Nothing copied yet"));
        assert!(has_text(&rt, "Copy text in any app"));

        rt.state.clipboard.push(String::from("hello world"));
        rt.invalidate();
        rt.frame(0.0);
        assert_eq!(clipboard_row(&rt, 0).as_deref(), Some("hello world"));

        let (x, y) = rt.find("clipboard-clear").expect("clear button");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(rt.state.clipboard.is_empty());
        assert!(has_text(&rt, "Nothing copied yet"));

        let (x, y) = rt.find("tab-timer").expect("timer tab");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.panel, PanelTab::Timer);
        assert!(rt.find("timer-value").is_some());
    }

    #[test]
    fn clipboard_row_press_sends_one_copy_message_with_the_entry_text() {
        let (tx, rx) = std::sync::mpsc::channel();
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut state = NotchState {
            visibility: Visibility::Open,
            panel: PanelTab::Shelf,
            shelf_section: ShelfSection::Clipboard,
            clipboard_copy_tx: Some(tx),
            ..Default::default()
        };
        // Newest first: row 0 is "newest" and row 1 is "older".
        state.clipboard.push(String::from("older"));
        state.clipboard.push(String::from("newest"));
        let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
        rt.frame(0.0);

        let row = element(&rt, "clipboard-row-0").expect("the newest row must mount");
        assert_eq!(row.role, "button", "a clipboard row is a button");
        assert!(row.focusable, "a clipboard row takes focus");

        press(&mut rt, "clipboard-row-0");
        match rx.try_recv() {
            Ok(ClipboardWrite::Text(text)) => {
                assert_eq!(text, "newest", "the row copies its own entry text");
            }
            other => panic!("a text row press must send ClipboardWrite::Text, got {other:?}"),
        }
        assert!(rx.try_recv().is_err(), "one press sends one message");
        assert!(!rt.state.pinned, "a row press must not pin the shape");
        assert_eq!(rt.state.panel, PanelTab::Shelf);
        assert_eq!(rt.state.shelf_section, ShelfSection::Clipboard);
    }

    #[test]
    fn clipboard_image_row_shows_a_thumbnail_and_copies_the_original_dib() {
        let (tx, rx) = std::sync::mpsc::channel();
        let cache = ArtworkCache::detached();
        let thumb = cache.upload(32, 32, Arc::from(vec![0u8; 32 * 32 * 4]));
        let dib: Arc<[u8]> = Arc::from(vec![7u8; 96]);
        let mut state = NotchState {
            visibility: Visibility::Open,
            panel: PanelTab::Shelf,
            shelf_section: ShelfSection::Clipboard,
            art_cache: Some(cache),
            clipboard_copy_tx: Some(tx),
            ..Default::default()
        };
        // Newest first: row 0 has a thumbnail, row 1 falls back to the icon.
        let older = state
            .clipboard
            .push_image(1280, 720, Arc::from(vec![9u8; 64]));
        let newer = state.clipboard.push_image(1920, 1080, dib.clone());
        state.clipboard.attach_thumb(newer, thumb);
        assert_ne!(older, newer, "the fixtures hash differently");

        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
        rt.frame(0.0);

        assert_eq!(clipboard_row(&rt, 0).as_deref(), Some("Image"));
        assert!(has_text(&rt, "1920 x 1080"));
        assert!(
            element(&rt, "clipboard-thumb-0").is_some(),
            "the uploaded thumbnail mounts"
        );
        assert!(
            element(&rt, "clipboard-thumb-1").is_some(),
            "a missing thumbnail keeps the fallback icon"
        );

        press(&mut rt, "clipboard-row-0");
        match rx.try_recv() {
            Ok(ClipboardWrite::Dib(bytes)) => {
                assert_eq!(&bytes[..], &dib[..], "the original DIB bytes are copied");
            }
            other => panic!("an image row press must send ClipboardWrite::Dib, got {other:?}"),
        }
        assert!(rx.try_recv().is_err(), "one press sends one message");
        assert!(!rt.state.pinned, "a row press must not pin the shape");
    }

    #[test]
    fn clipboard_pin_button_toggles_without_copying() {
        let (tx, rx) = std::sync::mpsc::channel();
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut state = NotchState {
            visibility: Visibility::Open,
            panel: PanelTab::Shelf,
            shelf_section: ShelfSection::Clipboard,
            clipboard_copy_tx: Some(tx),
            ..Default::default()
        };
        state.clipboard.push(String::from("older"));
        state.clipboard.push(String::from("newest"));
        let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
        rt.frame(0.0);

        let pin = element(&rt, "clipboard-pin-0").expect("the newest row has a pin");
        assert_eq!(pin.role, "button");
        assert_eq!(pin.label.as_deref(), Some("Pin"));
        assert!(pin.focusable, "the pin takes focus");

        press(&mut rt, "clipboard-pin-0");
        assert!(
            rx.try_recv().is_err(),
            "a pin press must not copy the entry"
        );
        assert!(
            rt.state
                .clipboard
                .recent(1)
                .next()
                .expect("the newest entry is present")
                .is_pinned(),
            "the pin press toggles the entry"
        );

        // A newer copy arrives: the pinned entry keeps its pin and stable id.
        rt.state.clipboard.push(String::from("newer"));
        rt.invalidate();
        rt.frame(0.0);
        let pinned = rt
            .state
            .clipboard
            .recent(3)
            .find(|entry| entry.text() == Some("newest"))
            .expect("the pinned entry survives a newer copy");
        assert!(pinned.is_pinned(), "the pin survives another copy");
        assert_eq!(
            pinned.id(),
            rt.state
                .clipboard
                .recent(3)
                .find(|entry| entry.text() == Some("newest"))
                .expect("the pinned entry is present")
                .id(),
            "the pin keeps targeting the same stable id"
        );
        let moved = element(&rt, "clipboard-pin-1").expect("the pinned row moved down");
        assert_eq!(moved.label.as_deref(), Some("Unpin"));
    }

    #[test]
    fn clipboard_filter_chips_select_and_explain_an_empty_filter() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut state = NotchState {
            visibility: Visibility::Open,
            panel: PanelTab::Shelf,
            shelf_section: ShelfSection::Clipboard,
            ..Default::default()
        };
        state.clipboard.push(String::from("only text"));
        let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
        rt.frame(0.0);

        for key in [
            "clipboard-filter-all",
            "clipboard-filter-text",
            "clipboard-filter-images",
            "clipboard-filter-pinned",
        ] {
            let chip = element(&rt, key).unwrap_or_else(|| panic!("missing {key}"));
            assert_eq!(chip.role, "button");
            assert!(chip.focusable, "{key} takes focus");
        }
        assert_eq!(
            element(&rt, "clipboard-filter-all").map(|chip| chip.fill),
            Some(openotch_ui::ios_tokens::IOS_CHIP_SELECTED),
            "All starts selected on the neutral iOS chip fill"
        );

        press(&mut rt, "clipboard-filter-images");
        assert_eq!(rt.state.clipboard_filter, ClipboardFilter::Images);
        assert!(
            has_text(&rt, "Nothing in this filter"),
            "an empty type filter says so"
        );
        assert_eq!(clipboard_row(&rt, 0), None, "the text row is filtered out");

        press(&mut rt, "clipboard-filter-all");
        assert_eq!(rt.state.clipboard_filter, ClipboardFilter::All);
        assert_eq!(clipboard_row(&rt, 0).as_deref(), Some("only text"));
    }

    /// The text of the element keyed `key`, if it is mounted.
    fn key_text(rt: &Runtime<NotchState>, key: &str) -> Option<String> {
        rt.elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some(key))
            .and_then(|element| element.text)
    }

    #[test]
    fn media_tab_shows_the_empty_state_and_switches_back() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        let (x, y) = rt.find("tab-media").expect("media tab");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.panel, PanelTab::Media);
        assert!(!rt.state.pinned, "a tab press must not pin the shape");
        assert!(has_text(&rt, "Nothing playing"));
        assert!(has_text(&rt, "Play something in any app"));
        assert!(
            rt.find("media-toggle").is_none(),
            "the empty state has no transport"
        );

        let (x, y) = rt.find("tab-timer").expect("timer tab");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.panel, PanelTab::Timer);
        assert!(rt.find("timer-value").is_some());
    }

    #[test]
    fn media_snapshot_renders_track_position_and_transport() {
        use openotch_platform::media::MediaSnapshot;

        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                panel: PanelTab::Media,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        let snapshot = MediaSnapshot {
            title: String::from("Track"),
            artist: String::from("Artist"),
            playing: false,
            position_secs: 63,
            duration_secs: 225,
            available: true,
            artwork: None,
        };
        assert!(rt.state.media.apply(snapshot));
        rt.invalidate();
        rt.frame(0.0);

        assert_eq!(key_text(&rt, "media-title").as_deref(), Some("Track"));
        assert_eq!(key_text(&rt, "media-artist").as_deref(), Some("Artist"));
        let art = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("media-art"))
            .expect("the album placeholder lays out");
        assert!(
            (art.rect[2] - 88.0).abs() < 0.5 && (art.rect[3] - 88.0).abs() < 0.5,
            "the album placeholder must be the measured 88 pt art, got {:?}",
            art.rect
        );
        let title = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("media-title"))
            .expect("the media title lays out");
        let title_style = title.text_style.expect("the title resolves its type");
        assert_eq!(title_style.size, tokens::MEDIA_TITLE_TEXT.size);
        assert_eq!(title_style.weight, tokens::MEDIA_TITLE_TEXT.weight);
        assert_eq!(
            key_text(&rt, "media-position").as_deref(),
            Some("1:03 / 3:45")
        );
        assert!(has_text(&rt, "Play"), "a paused track shows Play");
        for key in ["media-prev", "media-toggle", "media-next"] {
            assert!(rt.find(key).is_some(), "the Media pane must contain {key}");
        }

        rt.state.media.playing = true;
        rt.invalidate();
        rt.frame(0.0);
        assert!(has_text(&rt, "Pause"), "a playing track shows Pause");
        assert_eq!(
            key_text(&rt, "media-title").as_deref(),
            Some("Track"),
            "the track stays mounted across a playback change"
        );
    }

    /// A headless runtime on the Media tab with a seekable track and a channel.
    fn media_runtime_with_commands()
    -> (Runtime<NotchState>, std::sync::mpsc::Receiver<MediaCommand>) {
        let (tx, rx) = std::sync::mpsc::channel();
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                panel: PanelTab::Media,
                media: MediaState {
                    title: String::from("Track"),
                    artist: String::from("Artist"),
                    playing: true,
                    position_secs: 46,
                    duration_secs: 180,
                    available: true,
                },
                media_tx: Some(tx),
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        (rt, rx)
    }

    #[test]
    fn media_seek_sends_one_command_on_release_and_sets_the_target_position() {
        let (mut rt, rx) = media_runtime_with_commands();
        assert!(
            rt.find("media-progress-hit").is_some(),
            "a seekable bar must expose its drag target"
        );

        let (x, y) = rt.find("media-progress-hit").expect("drag target");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);

        match rx.try_recv() {
            Ok(MediaCommand::SeekTo { fraction_bp }) => assert!(
                (4_900..=5_100).contains(&fraction_bp),
                "the centre press must map to about 50%, got {fraction_bp}"
            ),
            other => panic!("a release must send one SeekTo, got {other:?}"),
        }
        assert!(rx.try_recv().is_err(), "one release sends one seek");
        assert_eq!(
            rt.state.media.position_secs, 90,
            "the optimistic position is the target (50% of 180)"
        );
        assert_eq!(
            rt.state.media_scrub,
            Some(0.5),
            "the scrub stays pending until the worker's snapshot"
        );
        assert!(!rt.state.pinned, "a seek press must not pin the shape");
    }

    #[test]
    fn media_scrub_shows_the_target_time_until_a_snapshot_clears_it() {
        let (mut rt, _rx) = media_runtime_with_commands();
        rt.state.media_scrub = Some(0.65);
        rt.invalidate();
        rt.frame(0.0);
        assert_eq!(
            key_text(&rt, "media-position").as_deref(),
            Some("1:57 / 3:00"),
            "the scrub label shows the target time",
        );

        rt.state.apply_media(MediaSnapshot {
            title: String::from("Track"),
            artist: String::from("Artist"),
            playing: true,
            position_secs: 117,
            duration_secs: 180,
            available: true,
            artwork: None,
        });
        assert_eq!(
            rt.state.media_scrub, None,
            "the seek completion clears the pending scrub"
        );
    }

    #[test]
    fn media_progress_does_not_seek_without_a_duration() {
        let (tx, rx) = std::sync::mpsc::channel();
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                panel: PanelTab::Media,
                media: MediaState {
                    title: String::from("Track"),
                    artist: String::from("Artist"),
                    playing: true,
                    position_secs: 0,
                    duration_secs: 0,
                    available: true,
                },
                media_tx: Some(tx),
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        let (x, y) = rt
            .find("media-progress-hit")
            .expect("the static bar still lays out its hit box");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(
            rx.try_recv().is_err(),
            "a zero-duration track must never send a seek"
        );
        assert_eq!(rt.state.media_scrub, None, "no scrub is recorded");
    }

    #[test]
    fn system_tab_shows_the_three_rows_without_sampling() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                theme: Theme::Material,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        // System now has its own rail slot directly.
        let (x, y) = rt.find("tab-system").expect("system tab");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.panel, PanelTab::System);
        assert!(!rt.state.pinned, "a tab press must not pin the shape");
        assert!(
            !rt.state.system.has_sample,
            "unit tests never touch the real sampler"
        );

        for key in ["system-cpu", "system-memory", "system-battery"] {
            assert!(rt.find(key).is_some(), "the System pane must contain {key}");
        }
        assert_eq!(key_text(&rt, "system-cpu").as_deref(), Some("0%"));
        assert_eq!(
            key_text(&rt, "system-memory").as_deref(),
            Some("0.0 / 0.0 GB")
        );
        assert_eq!(
            key_text(&rt, "system-battery").as_deref(),
            Some("No battery")
        );
        assert!(
            rt.find("timer-value").is_none(),
            "the Timer pane is unmounted"
        );

        let (x, y) = rt.find("tab-timer").expect("timer tab");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.panel, PanelTab::Timer);
        assert!(rt.find("timer-value").is_some());
    }

    #[test]
    fn controls_tab_shows_the_volume_mute_and_brightness_rows() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        let (x, y) = rt.find("tab-controls").expect("controls tab");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.panel, PanelTab::Controls);
        assert!(!rt.state.pinned, "a tab press must not pin the shape");

        for key in ["mute-toggle", "volume-slab"] {
            assert!(
                rt.find(key).is_some(),
                "the Controls pane must contain {key}"
            );
        }
        assert!(has_text(&rt, "Not available yet"));
        assert_eq!(key_text(&rt, "audio-state").as_deref(), Some("Unavailable"));
        assert_eq!(key_text(&rt, "audio-volume").as_deref(), Some("0%"));
        assert!(
            has_text(&rt, "Mute"),
            "the mute control is present even when the endpoint is unavailable"
        );
        assert!(
            rt.find("timer-value").is_none(),
            "the Timer pane is unmounted"
        );
    }

    /// A headless runtime opened on Controls with a command channel attached.
    fn controls_runtime_with_audio()
    -> (Runtime<NotchState>, std::sync::mpsc::Receiver<AudioCommand>) {
        let (tx, rx) = std::sync::mpsc::channel();
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                panel: PanelTab::Controls,
                audio_tx: Some(tx),
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        (rt, rx)
    }

    #[test]
    fn mute_toggle_sends_exactly_one_command_per_press() {
        let (mut rt, rx) = controls_runtime_with_audio();
        rt.frame(0.0);

        let (x, y) = rt.find("mute-toggle").expect("mute button");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rx.try_recv(), Ok(AudioCommand::ToggleMute));
        assert!(rx.try_recv().is_err(), "one press sends one command");
    }

    #[test]
    fn volume_slider_sends_one_set_on_release() {
        let (mut rt, rx) = controls_runtime_with_audio();
        rt.frame(0.0);

        let (x, y) = rt.find("volume-slab").expect("the volume track lays out");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        match rx.try_recv() {
            Ok(AudioCommand::SetPercent(percent)) => {
                assert!(percent <= 100, "a release maps into 0..=100, got {percent}");
            }
            other => panic!("a release must send one SetPercent, got {other:?}"),
        }
        assert!(rx.try_recv().is_err(), "one release sends one command");
    }

    #[test]
    fn supported_brightness_shows_its_value_and_sends_one_set_on_release() {
        let (tx, rx) = std::sync::mpsc::channel();
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                panel: PanelTab::Controls,
                brightness: BrightnessSnapshot {
                    percent: Some(80),
                    supported: true,
                    reason: None,
                },
                brightness_tx: Some(tx),
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        assert_eq!(
            key_text(&rt, "brightness-value").as_deref(),
            Some("80%"),
            "the supported slider shows the reported percentage under the track"
        );
        assert!(
            rt.find("brightness-note").is_none(),
            "a supported display has no unavailable note"
        );

        let (x, y) = rt
            .find("brightness-slider")
            .expect("the brightness track lays out");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        match rx.try_recv() {
            Ok(BrightnessCommand::SetPercent(percent)) => {
                assert!(percent <= 100, "a release maps into 0..=100, got {percent}");
            }
            other => panic!("a release must send one SetPercent, got {other:?}"),
        }
        assert!(rx.try_recv().is_err(), "one release sends one command");
    }

    /// Press the element keyed `key` once and render the resulting frame.
    fn press(rt: &mut Runtime<NotchState>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
    }

    /// A headless runtime opened on the Calculator tab.
    fn calculator_runtime() -> Runtime<NotchState> {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                panel: PanelTab::Calculator,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        )
    }

    #[test]
    fn calculator_tab_evaluates_one_plus_two_and_clears() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        press(&mut rt, "tab-calculator");
        assert_eq!(rt.state.panel, PanelTab::Calculator);
        assert!(!rt.state.pinned, "a tab press must not pin the shape");
        assert_eq!(key_text(&rt, "calc-value").as_deref(), Some("0"));

        press(&mut rt, "calc-1");
        assert_eq!(key_text(&rt, "calc-value").as_deref(), Some("1"));
        press(&mut rt, "calc-add");
        press(&mut rt, "calc-2");
        press(&mut rt, "calc-eq");
        assert_eq!(key_text(&rt, "calc-value").as_deref(), Some("3"));

        press(&mut rt, "calc-clear");
        assert_eq!(key_text(&rt, "calc-value").as_deref(), Some("0"));
        assert!(!rt.state.pinned, "a keypad press must not pin the shape");
    }

    #[test]
    fn calculator_division_by_zero_errors_until_clear() {
        let mut rt = calculator_runtime();
        rt.frame(0.0);

        press(&mut rt, "calc-8");
        press(&mut rt, "calc-div");
        press(&mut rt, "calc-0");
        press(&mut rt, "calc-eq");
        assert_eq!(key_text(&rt, "calc-value").as_deref(), Some("Error"));

        // Keys other than Clear are inert while the error stands.
        press(&mut rt, "calc-5");
        press(&mut rt, "calc-add");
        press(&mut rt, "calc-eq");
        assert_eq!(key_text(&rt, "calc-value").as_deref(), Some("Error"));

        press(&mut rt, "calc-clear");
        assert_eq!(key_text(&rt, "calc-value").as_deref(), Some("0"));
    }

    #[test]
    fn calculator_tab_mounts_every_key_and_the_display() {
        let mut rt = calculator_runtime();
        rt.frame(0.0);

        for key in [
            "calc-clear",
            "calc-sign",
            "calc-percent",
            "calc-div",
            "calc-7",
            "calc-8",
            "calc-9",
            "calc-mul",
            "calc-4",
            "calc-5",
            "calc-6",
            "calc-sub",
            "calc-1",
            "calc-2",
            "calc-3",
            "calc-add",
            "calc-0",
            "calc-dot",
            "calc-eq",
        ] {
            assert!(
                rt.find(key).is_some(),
                "the Calculator pane must contain {key}"
            );
        }
        assert_eq!(key_text(&rt, "calc-value").as_deref(), Some("0"));
        assert!(
            rt.find("timer-value").is_none(),
            "the Timer pane is unmounted"
        );

        let tab = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("tab-calculator"))
            .expect("the tab rail must contain the Calculator tab");
        assert_eq!(tab.role, "tab");
        assert_eq!(tab.label.as_deref(), Some("Calculator"));
        assert!(tab.focusable, "the Calculator tab is keyboard focusable");
    }

    #[test]
    fn calculator_keys_meet_the_hit_target_and_fit_the_pane() {
        let mut rt = calculator_runtime();
        rt.frame(0.0);

        let pane_bottom = tokens::PANEL_HEIGHT - tokens::PANEL_PADDING;
        for key in ["calc-clear", "calc-7", "calc-4", "calc-1", "calc-0"] {
            let (_, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
            let element = rt
                .elements()
                .into_iter()
                .find(|element| element.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("missing {key}"));
            assert!(
                element.rect[3] >= tokens::CONTROL_HEIGHT,
                "{key} must be at least {} pt tall",
                tokens::CONTROL_HEIGHT
            );
            assert!(
                y + element.rect[3] / 2.0 <= pane_bottom,
                "{key} must stay inside the panel"
            );
        }
    }

    #[test]
    fn type_scale_uses_mono_for_time_and_sans_for_system_words() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                theme: Theme::Material,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        let clock = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("clock"))
            .expect("the collapsed clock lays out");
        let clock_style = clock.text_style.expect("the clock resolves its type");
        assert_eq!(clock_style.size, tokens::CLOCK_TEXT.size);
        assert_eq!(clock_style.weight, tokens::CLOCK_TEXT.weight);
        let clock_family = clock_style.family.as_deref().unwrap_or_default();
        assert!(
            clock_family.contains("Mono"),
            "the clock is tabular mono so its digits never jitter, got {clock_family}"
        );

        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                panel: PanelTab::System,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        let memory = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("system-memory"))
            .expect("the memory value lays out");
        let value_style = memory.text_style.expect("the value resolves its type");
        assert_eq!(value_style.size, tokens::TILE_VALUE_TEXT.size);
        assert_eq!(value_style.weight, tokens::TILE_VALUE_TEXT.weight);
        let value_family = value_style.family.as_deref().unwrap_or_default();
        assert!(
            !value_family.contains("Mono"),
            "system words use the proportional UI face, got {value_family}"
        );
    }

    #[test]
    fn panel_surface_is_hit_and_consumes_press() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        for theme in [Theme::Ios, Theme::Material, Theme::Haze, Theme::Nthing] {
            let mut rt = Runtime::new(
                NotchState {
                    visibility: Visibility::Open,
                    theme,
                    ..NotchState::default()
                },
                view,
                viewport,
                Env::new(true, 1.0),
            );
            rt.frame(0.0);
            let shape = element(&rt, "notch").expect("the notch shape lays out");
            let (surface, opacity) = rt
                .presented("notch-panel-surface")
                .unwrap_or_else(|| panic!("{theme:?} panel surface lays out"));
            assert!(opacity > 0.0, "{theme:?} panel surface must be visible");
            assert!(
                rt.hit_regions().len() >= 2,
                "{theme:?} panel surface must add its own native hit region: {:?}",
                rt.hit_regions()
            );
            assert!(
                (surface[2] - shape.rect[2]).abs() < 0.5
                    && (surface[3] - shape.rect[3]).abs() < 0.5,
                "{theme:?} panel surface {surface:?} must fill the shape {:?}",
                shape.rect
            );
            // The right-edge gutter is panel padding: a blank surface press.
            let (x, y) = (surface[0] + surface[2] - 4.0, surface[1] + surface[3] * 0.5);
            rt.pointer_move(x, y);
            rt.frame(0.0);
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(0.0);
            assert!(
                !rt.state.pinned,
                "{theme:?}: a blank panel press must not reach the shape"
            );
            assert_eq!(rt.state.visibility, Visibility::Open);
        }
    }

    #[test]
    fn blank_panel_press_then_hover_leave_collapses() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                ..NotchState::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        let shape = element(&rt, "notch").expect("the notch shape lays out");
        // The right-edge gutter is panel padding: a blank surface press.
        let (x, y) = (
            shape.rect[0] + shape.rect[2] - 4.0,
            shape.rect[1] + shape.rect[3] * 0.5,
        );
        rt.pointer_move(x, y);
        rt.frame(tokens::HOVER_OPEN_DELAY_MS as f64 / 1_000.0 + 0.01);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(!rt.state.pinned, "a blank panel press never pins the notch");

        rt.pointer_move(x, viewport.1 - 1.0);
        rt.frame(tokens::HOVER_LEAVE_DELAY_MS as f64 / 1_000.0 + 0.01);
        assert_eq!(
            rt.state.visibility,
            Visibility::Collapsed,
            "leaving after a blank panel press collapses the unpinned notch"
        );
    }

    #[test]
    fn hovering_opens_then_leaving_collapses_after_the_leave_delay() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(NotchState::default(), view, viewport, Env::new(true, 1.0));
        rt.frame(0.0);

        let (x, y) = (viewport.0 / 2.0, tokens::NOTCH_COLLAPSED_HEIGHT / 2.0);
        rt.pointer_move(x, y);
        rt.frame(tokens::HOVER_OPEN_DELAY_MS as f64 / 1_000.0 + 0.01);
        assert_eq!(rt.state.visibility, Visibility::Open);

        // Far below the open panel, still inside the virtual window.
        rt.pointer_move(x, viewport.1 - 1.0);
        rt.frame(tokens::HOVER_LEAVE_DELAY_MS as f64 / 1_000.0 + 0.01);
        assert_eq!(rt.state.visibility, Visibility::Collapsed);
    }

    #[test]
    fn click_mode_ignores_hover_but_a_press_opens() {
        let mut state = NotchState {
            open_on: OpenTrigger::Click,
            ..NotchState::default()
        };
        assert!(!step(&mut state, NotchEvent::Hover(true)));
        assert_eq!(state.visibility, Visibility::Collapsed);
        assert!(step(&mut state, NotchEvent::Press));
        assert!(
            !state.pinned,
            "click mode opens transiently without pinning"
        );
        assert_eq!(state.visibility, Visibility::Open);

        // A second press while open changes nothing; leaving still collapses.
        assert!(!step(&mut state, NotchEvent::Press));
        assert!(!state.pinned);
        assert_eq!(state.visibility, Visibility::Open);
        assert!(step(&mut state, NotchEvent::Hover(false)));
        assert_eq!(state.visibility, Visibility::Collapsed);
    }

    #[test]
    fn apply_settings_copies_shape_surface_and_motion() {
        let mut state = NotchState::default();
        let settings = Settings {
            shape: Shape::Island,
            surface: Surface::Glass,
            open_on: OpenTrigger::Click,
            hover_open_delay_ms: 400,
            hover_leave_delay_ms: 600,
            reduce_motion: true,
            ..Settings::default()
        };
        state.apply_settings(&settings);
        assert_eq!(state.shape, Shape::Island);
        assert_eq!(state.surface, Surface::Glass);
        assert_eq!(state.open_on, OpenTrigger::Click);
        assert_eq!(state.hover_open_delay_ms, 400);
        assert_eq!(state.hover_leave_delay_ms, 600);
        assert!(state.reduce_motion);
    }

    #[test]
    fn normalized_settings_map_ios_surfaces_to_glass() {
        let ios = Settings {
            theme: Theme::Ios,
            surface: Surface::Graphite,
            ..Settings::default()
        }
        .normalize();
        assert_eq!(
            ios.surface,
            Surface::Glass,
            "the iOS theme ignores a saved black or graphite body"
        );

        let material = Settings {
            theme: Theme::Material,
            surface: Surface::Graphite,
            ..Settings::default()
        }
        .normalize();
        assert_eq!(
            material.surface,
            Surface::Graphite,
            "the Material theme keeps its saved surface"
        );
    }

    #[test]
    fn apply_settings_restores_the_last_tool_and_clipboard_limit() {
        let mut state = NotchState::default();
        assert_eq!(
            state.panel,
            PanelTab::Media,
            "the iOS shell opens on Music by default"
        );
        let settings = Settings {
            remember_last_tool: true,
            last_tool: String::from("media"),
            clock_seconds: true,
            clipboard_limit: 10,
            ..Settings::default()
        };
        state.apply_settings(&settings);
        assert_eq!(state.panel, PanelTab::Media);
        assert_eq!(state.last_tool.get(), PanelTab::Media);
        assert!(state.clock_seconds);
        assert_eq!(state.clipboard.limit(), 10);

        for index in 0..12 {
            state.clipboard.push(format!("item-{index}"));
        }
        assert_eq!(
            state.clipboard.len(),
            10,
            "the boot limit trims the history"
        );
    }

    #[test]
    fn the_default_tool_maps_through_the_theme() {
        assert_eq!(
            PanelTab::default_for(Theme::Ios),
            PanelTab::Media,
            "iOS opens on Music, its first rail entry"
        );
        assert_eq!(
            PanelTab::default_for(Theme::Material),
            PanelTab::Timer,
            "Material opens on Timer, its first rail entry"
        );

        // The persisted default name stays "timer"; the iOS mapping turns it
        // into Music, while Material keeps Timer.
        let mut state = NotchState::default();
        state.apply_settings(&Settings::default());
        assert_eq!(
            state.panel,
            PanelTab::Media,
            "iOS maps the default to Music"
        );

        let mut material = NotchState::default();
        material.apply_settings(&Settings {
            theme: Theme::Material,
            ..Settings::default()
        });
        assert_eq!(
            material.panel,
            PanelTab::Timer,
            "Material maps the default to Timer"
        );

        // A remembered non-default tool is never overridden; the removed
        // Clipboard tool loads into the Shelf where clipboard history lives.
        let mut remembered = NotchState::default();
        remembered.apply_settings(&Settings {
            last_tool: String::from("clipboard"),
            ..Settings::default()
        });
        assert_eq!(remembered.panel, PanelTab::Shelf);
        assert_eq!(remembered.last_tool.get(), PanelTab::Shelf);

        let mut media = NotchState::default();
        media.apply_settings(&Settings {
            last_tool: String::from("media"),
            ..Settings::default()
        });
        assert_eq!(media.panel, PanelTab::Media);
    }

    #[test]
    fn a_committed_tab_change_writes_once_and_only_when_remembered() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut state = NotchState {
            remember_last_tool: false,
            settings_tx: Some(tx),
            ..NotchState::default()
        };
        state.panel = PanelTab::Shelf;
        state.record_last_tool();
        assert!(
            rx.try_recv().is_err(),
            "off stops the disk write and leaves the tab"
        );
        assert_eq!(state.panel, PanelTab::Shelf);
        assert_eq!(
            state.last_tool.get(),
            PanelTab::Shelf,
            "the in-memory tool still follows the tab so a later write is correct"
        );

        state.remember_last_tool = true;
        state.record_last_tool();
        assert!(
            rx.try_recv().is_err(),
            "enabling does not rewrite the tab it already tracks"
        );

        state.panel = PanelTab::Media;
        state.record_last_tool();
        let written = rx.try_recv().expect("one settings write");
        assert_eq!(written.last_tool, "media");
        assert!(rx.try_recv().is_err(), "a repeated frame writes nothing");

        state.record_last_tool();
        assert!(rx.try_recv().is_err(), "the same tab writes nothing again");
    }

    #[test]
    fn clock_seconds_adds_the_second_column_and_reverts_when_off() {
        let mut state = NotchState {
            clock_seconds: true,
            ..NotchState::default()
        };
        assert!(set_clock_hms(&mut state, 9, 41, 5));
        assert_eq!(state.clock_label, "9:41:05");
        assert!(
            !set_clock_hms(&mut state, 9, 41, 5),
            "the same second is a no-op"
        );
        assert!(set_clock_hms(&mut state, 9, 41, 6));
        assert_eq!(state.clock_label, "9:41:06");

        state.clock_seconds = false;
        state.clock_hhmm = u16::MAX;
        assert!(set_clock_hms(&mut state, 9, 41, 6));
        assert_eq!(state.clock_label, "9:41", "off keeps today's minute label");
    }

    #[test]
    fn configured_hover_delays_drive_the_view() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                hover_open_delay_ms: 400,
                hover_leave_delay_ms: 600,
                ..NotchState::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        let (x, y) = (viewport.0 / 2.0, tokens::NOTCH_COLLAPSED_HEIGHT / 2.0);
        rt.pointer_move(x, y);
        rt.frame(0.2);
        assert_eq!(
            rt.state.visibility,
            Visibility::Collapsed,
            "the configured 400 ms open delay has not elapsed"
        );
        rt.frame(0.25);
        assert_eq!(rt.state.visibility, Visibility::Open);

        rt.pointer_move(x, viewport.1 - 1.0);
        rt.frame(0.5);
        assert_eq!(
            rt.state.visibility,
            Visibility::Open,
            "the configured 600 ms leave delay has not elapsed"
        );
        rt.frame(0.15);
        assert_eq!(rt.state.visibility, Visibility::Collapsed);
    }

    #[test]
    fn reduced_motion_keeps_the_same_hover_state() {
        let mut state = NotchState {
            reduce_motion: true,
            ..NotchState::default()
        };
        assert!(step(&mut state, NotchEvent::Hover(true)));
        assert_eq!(state.visibility, Visibility::Open);
        assert!(step(&mut state, NotchEvent::Hover(false)));
        assert_eq!(state.visibility, Visibility::Collapsed);
    }

    /// A state with live reader channels attached, so a test can prove exactly
    /// which tab `poll` refreshed.
    fn reader_state(
        visibility: Visibility,
        panel: PanelTab,
    ) -> (
        NotchState,
        std::sync::mpsc::Receiver<MediaCommand>,
        std::sync::mpsc::Receiver<AudioCommand>,
        std::sync::mpsc::Receiver<BrightnessCommand>,
        std::sync::mpsc::Receiver<NotificationCommand>,
    ) {
        let (media_tx, media_rx) = std::sync::mpsc::channel();
        let (audio_tx, audio_rx) = std::sync::mpsc::channel();
        let (brightness_tx, brightness_rx) = std::sync::mpsc::channel();
        let (notifications_tx, notifications_rx) = std::sync::mpsc::channel();
        let state = NotchState {
            visibility,
            panel,
            media_tx: Some(media_tx),
            audio_tx: Some(audio_tx),
            brightness_tx: Some(brightness_tx),
            notifications_tx: Some(notifications_tx),
            ..Default::default()
        };
        (state, media_rx, audio_rx, brightness_rx, notifications_rx)
    }

    #[test]
    fn collapsed_tabs_send_no_reader_command_and_arm_no_refresh() {
        for panel in [
            PanelTab::Media,
            PanelTab::System,
            PanelTab::Controls,
            PanelTab::Calls,
        ] {
            let (mut state, media_rx, audio_rx, brightness_rx, notifications_rx) =
                reader_state(Visibility::Collapsed, panel);
            let mut tx = Tx::default();
            poll(&mut state, 0.0, &mut tx);

            assert!(
                media_rx.try_recv().is_err(),
                "{panel:?} collapsed must not wake the media worker"
            );
            assert!(
                audio_rx.try_recv().is_err(),
                "{panel:?} collapsed must not wake the audio worker"
            );
            assert!(
                brightness_rx.try_recv().is_err(),
                "{panel:?} collapsed must not wake the brightness worker"
            );
            assert!(
                notifications_rx.try_recv().is_err(),
                "{panel:?} collapsed must not wake the notification worker"
            );
            assert_eq!(
                state.media_next_refresh, 0.0,
                "{panel:?} collapsed must not move the media deadline"
            );
            assert_eq!(
                state.audio_next_refresh, 0.0,
                "{panel:?} collapsed must not move the audio deadline"
            );
            assert_eq!(
                state.brightness_next_refresh, 0.0,
                "{panel:?} collapsed must not move the brightness deadline"
            );
            assert_eq!(
                state.notifications_next_refresh, 0.0,
                "{panel:?} collapsed must not move the notification deadline"
            );
            assert_eq!(
                state.system_next_sample, 0.0,
                "{panel:?} collapsed must not move the sample deadline"
            );
            assert!(
                !state.system.has_sample,
                "{panel:?} collapsed must not read the machine"
            );
            // `Tx` keeps its wake list private, so the wake deadline cannot be
            // inspected from this crate. The channels and the deadlines above
            // are the state `poll` turns into those wakes, and they must stay
            // untouched while collapsed.
        }
    }

    #[test]
    fn open_tabs_send_the_expected_reader_command() {
        let (mut state, media_rx, _, _, _) = reader_state(Visibility::Open, PanelTab::Media);
        let mut tx = Tx::default();
        poll(&mut state, 0.0, &mut tx);
        assert_eq!(
            media_rx.try_recv(),
            Ok(MediaCommand::Refresh),
            "the open Media tab refreshes once"
        );
        assert!(
            media_rx.try_recv().is_err(),
            "one poll sends one media refresh"
        );
        assert_eq!(state.media_next_refresh, 1.0);

        let (mut state, _, audio_rx, brightness_rx, _) =
            reader_state(Visibility::Open, PanelTab::Controls);
        let mut tx = Tx::default();
        poll(&mut state, 0.0, &mut tx);
        assert_eq!(
            audio_rx.try_recv(),
            Ok(AudioCommand::Refresh),
            "the open Controls tab refreshes audio once"
        );
        assert!(
            audio_rx.try_recv().is_err(),
            "one poll sends one audio refresh"
        );
        assert_eq!(state.audio_next_refresh, 1.0);
        assert_eq!(
            brightness_rx.try_recv(),
            Ok(BrightnessCommand::Refresh),
            "the open Controls tab refreshes brightness once"
        );
        assert!(
            brightness_rx.try_recv().is_err(),
            "one poll sends one brightness refresh"
        );
        assert_eq!(state.brightness_next_refresh, 1.0);

        // Calls reads the same real output endpoint once a second, but never
        // wakes the brightness worker.
        let (mut state, media_rx, audio_rx, brightness_rx, _) =
            reader_state(Visibility::Open, PanelTab::Calls);
        let mut tx = Tx::default();
        poll(&mut state, 0.0, &mut tx);
        assert_eq!(
            audio_rx.try_recv(),
            Ok(AudioCommand::Refresh),
            "the open Calls tab refreshes audio once"
        );
        assert_eq!(state.audio_next_refresh, 1.0);
        assert!(
            media_rx.try_recv().is_err() && brightness_rx.try_recv().is_err(),
            "the Calls tab must not wake the media or brightness worker"
        );

        let (mut state, media_rx, audio_rx, brightness_rx, _) =
            reader_state(Visibility::Open, PanelTab::System);
        let mut tx = Tx::default();
        poll(&mut state, 0.0, &mut tx);
        assert!(
            state.system.has_sample,
            "the open System tab takes one sample"
        );
        assert_eq!(state.system_next_sample, 1.0);
        assert!(
            media_rx.try_recv().is_err()
                && audio_rx.try_recv().is_err()
                && brightness_rx.try_recv().is_err(),
            "the System tab must not wake any worker"
        );
    }

    #[test]
    fn only_the_open_notifications_tab_refreshes_the_notification_worker() {
        let (mut state, _, _, _, notifications_rx) =
            reader_state(Visibility::Open, PanelTab::Notifications);
        let mut tx = Tx::default();
        poll(&mut state, 0.0, &mut tx);
        assert_eq!(
            notifications_rx.try_recv(),
            Ok(NotificationCommand::Refresh),
            "the open Notifications tab refreshes once"
        );
        assert!(
            notifications_rx.try_recv().is_err(),
            "one poll sends one notification refresh"
        );
        assert_eq!(state.notifications_next_refresh, 2.0);

        let (mut state, _, _, _, notifications_rx) =
            reader_state(Visibility::Open, PanelTab::Timer);
        let mut tx = Tx::default();
        poll(&mut state, 0.0, &mut tx);
        assert!(
            notifications_rx.try_recv().is_err(),
            "another open tab must not wake the notification worker"
        );
        assert_eq!(state.notifications_next_refresh, 0.0);
    }

    #[test]
    fn only_the_open_apps_tab_asks_the_app_worker_once() {
        let (tx, rx) = std::sync::mpsc::sync_channel(4);
        let mut state = NotchState {
            visibility: Visibility::Open,
            panel: PanelTab::Apps,
            apps_tx: Some(tx),
            ..Default::default()
        };
        let mut wake = Tx::default();
        poll(&mut state, 0.0, &mut wake);
        assert_eq!(
            rx.try_recv(),
            Ok(AppsCommand::Refresh),
            "opening Apps asks once"
        );
        assert!(state.apps.requested);
        poll(&mut state, 0.5, &mut wake);
        assert!(
            rx.try_recv().is_err(),
            "an already-open Apps tab arms no extra refresh"
        );

        state.visibility = Visibility::Collapsed;
        poll(&mut state, 1.0, &mut wake);
        assert!(!state.apps.requested, "closing resets the one-shot request");
        assert!(
            rx.try_recv().is_err(),
            "a collapsed Apps tab never wakes the worker"
        );
    }

    #[test]
    fn leaving_the_notifications_tab_marks_rows_read() {
        let mut state = NotchState {
            visibility: Visibility::Open,
            panel: PanelTab::Notifications,
            ..Default::default()
        };
        state
            .notifications
            .push(crate::panel::notifications::NotificationEntry::new(
                9,
                "App",
                "Title",
                "Body",
                60,
                String::from("14:32"),
            ));
        assert_eq!(state.notifications.unread_count(), 1);
        state.panel = PanelTab::Timer;
        let mut tx = Tx::default();
        poll(&mut state, 0.0, &mut tx);
        assert_eq!(state.notifications.unread_count(), 0);
    }

    #[test]
    fn a_pending_scrub_suppresses_the_media_refresh() {
        let (mut state, media_rx, _, _, _) = reader_state(Visibility::Open, PanelTab::Media);
        state.media_scrub = Some(0.5);
        let mut tx = Tx::default();
        poll(&mut state, 0.0, &mut tx);
        assert!(
            media_rx.try_recv().is_err(),
            "a pending scrub must not be interrupted by a refresh"
        );
        assert_eq!(
            state.media_next_refresh, 0.0,
            "the suppressed refresh arms no deadline"
        );
    }

    /// Write a small temp file for Shelf tests and return its path.
    fn temp_shelf_file(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("openotch-r3-shelf-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp shelf dir");
        let path = dir.join(name);
        std::fs::write(&path, bytes).expect("write temp shelf fixture");
        path
    }

    /// A collapsed state with a running timer and a charging battery.
    fn running_collapsed_state(theme: Theme, shape: Shape) -> NotchState {
        let mut timer = TimerState::default();
        timer.toggle(0.0);
        let _ = timer.tick(1.0);
        NotchState {
            shape,
            theme,
            visibility: Visibility::Collapsed,
            timer,
            battery_percent: Some(80),
            battery_charging: Some(true),
            clock_label: "9:41".to_string(),
            clock_ampm: "9:41 AM".to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn the_removed_more_tool_falls_back_to_clock() {
        assert_eq!(PanelTab::from_key("more"), None);
        assert_eq!(LastTool::from_name("more").get(), PanelTab::Timer);
        for theme in [Theme::Ios, Theme::Material, Theme::Haze, Theme::Nthing] {
            let mut state = NotchState::default();
            state.apply_settings(&Settings {
                theme,
                last_tool: String::from("more"),
                remember_last_tool: true,
                ..Settings::default()
            });
            assert_eq!(
                state.panel,
                PanelTab::Timer,
                "{theme:?} more falls back to Clock"
            );
            assert_eq!(state.last_tool.get(), PanelTab::Timer);
        }

        // The persisted "timer" default still maps through the theme.
        let mut ios = NotchState::default();
        ios.apply_settings(&Settings::default());
        assert_eq!(ios.panel, PanelTab::Media);
    }

    #[test]
    fn collapsed_style_swaps_between_bar_and_minimal_line_metrics() {
        let mut state = NotchState::default();
        assert_eq!(state.collapsed_style(), CollapsedStyle::Bar);
        assert_eq!(
            state.metrics(),
            metrics(Shape::Notch, Visibility::Collapsed)
        );
        assert!(state.set_collapsed_style(CollapsedStyle::MinimalLine));
        assert!(!state.set_collapsed_style(CollapsedStyle::MinimalLine));
        assert_eq!(state.collapsed_style(), CollapsedStyle::MinimalLine);
        for shape in [Shape::Notch, Shape::Island] {
            state.shape = shape;
            let minimal = state.metrics();
            assert_eq!(minimal.width, tokens::NOTCH_COLLAPSED_WIDTH);
            assert_eq!(minimal.height, tokens::PILL_HEIGHT);
            assert!(
                minimal.height >= 24.0,
                "the hover target is at least 24 pt tall"
            );
            assert_eq!(minimal.radius, 0.0);
            let collapsed_gap = metrics(shape, Visibility::Collapsed).top_gap;
            assert_eq!(
                minimal.top_gap, collapsed_gap,
                "the minimal line sits at the silhouette's collapsed top gap"
            );
            assert_eq!(
                minimal.top_gap,
                match shape {
                    Shape::Notch => tokens::NOTCH_TOP_GAP,
                    Shape::Island => tokens::ISLAND_TOP_GAP,
                }
            );
            assert_eq!(
                minimal,
                metrics_for_style(CollapsedStyle::MinimalLine, shape, Visibility::Collapsed)
            );
        }
        state.visibility = Visibility::Open;
        assert_eq!(state.metrics(), metrics(Shape::Island, Visibility::Open));
        assert_eq!(
            serde_json::to_string(&CollapsedStyle::MinimalLine).expect("serialises"),
            "\"minimalline\""
        );
        assert_eq!(
            serde_json::from_str::<CollapsedStyle>("\"bar\"").expect("loads"),
            CollapsedStyle::Bar
        );
    }

    #[test]
    fn minimal_line_draws_only_a_small_top_line_and_honours_the_open_delay() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        // The minimal line uses the same configured open delay as the bar, so
        // a 400 ms delay never opens on an early hover frame.
        let configured_open_delay_ms = 400;
        for theme in [Theme::Ios, Theme::Material, Theme::Haze, Theme::Nthing] {
            for shape in [Shape::Notch, Shape::Island] {
                let state = NotchState {
                    shape,
                    theme,
                    visibility: Visibility::Collapsed,
                    collapsed_style: CollapsedStyle::MinimalLine,
                    hover_open_delay_ms: configured_open_delay_ms,
                    battery_percent: Some(80),
                    battery_charging: Some(true),
                    ..Default::default()
                };
                let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
                rt.frame(0.0);
                for forbidden in [
                    "clock",
                    "collapsed-timer",
                    "battery",
                    "battery-icon",
                    "battery-group",
                ] {
                    assert!(
                        rt.find(forbidden).is_none(),
                        "{theme:?} {shape:?} minimal line draws no {forbidden}"
                    );
                }
                let hit = element(&rt, "notch").expect("the hover target lays out");
                assert_eq!(
                    hit.fill,
                    Color::TRANSPARENT,
                    "{theme:?} {shape:?} the minimal line target paints no CPU-era hit coat"
                );
                assert!(
                    has_hit_region(&rt, hit.rect),
                    "{theme:?} {shape:?} the transparent hit target still publishes a native input region"
                );
                assert_eq!(hit.border_color, None);
                assert_eq!(hit.radius, 0.0);
                let collapsed_gap = metrics(shape, Visibility::Collapsed).top_gap;
                assert!((hit.rect[2] - tokens::NOTCH_COLLAPSED_WIDTH).abs() < 0.5);
                assert!(
                    (hit.rect[3] - (tokens::PILL_HEIGHT + collapsed_gap)).abs() < 0.5
                        && hit.rect[3] >= 24.0,
                    "{theme:?} {shape:?} hit height {} must cover the {collapsed_gap} pt top gap and the pill",
                    hit.rect[3]
                );
                assert!(
                    hit.rect[1].abs() < 0.6,
                    "{theme:?} {shape:?} minimal-line hit must start at the screen top, got {:?}",
                    hit.rect
                );
                let line = element(&rt, "minimal-line").expect("the line lays out");
                assert!(
                    (line.rect[2] - tokens::HAZE_ISLAND_INDICATOR_WIDTH).abs() < 0.5
                        && (line.rect[3] - tokens::HAZE_ISLAND_INDICATOR_HEIGHT).abs() < 0.5,
                    "{theme:?} {shape:?} line must be the small indicator, got {:?}",
                    line.rect
                );
                let observer =
                    element(&rt, "notch-pointer").expect("the raw pointer observer lays out");
                assert!(
                    (observer.rect[0] - hit.rect[0]).abs() < 0.5
                        && (observer.rect[1] - hit.rect[1]).abs() < 0.5
                        && (observer.rect[2] - hit.rect[2]).abs() < 0.5
                        && (observer.rect[3] - hit.rect[3]).abs() < 0.5,
                    "{theme:?} {shape:?} raw pointer observer {:?} must cover the hit target {:?}",
                    observer.rect,
                    hit.rect
                );
                assert_eq!(line.fill, tokens::TEXT_SECONDARY);
                let line_center = line.rect[0] + line.rect[2] / 2.0;
                assert!(
                    (line_center - viewport.0 / 2.0).abs() < 0.6,
                    "{theme:?} {shape:?} line is centred"
                );
                assert!(
                    (line.rect[1] - (hit.rect[1] + collapsed_gap)).abs() < 0.6,
                    "{theme:?} {shape:?} line at {:?} must sit at the collapsed top gap {collapsed_gap} inside the hit target {:?}",
                    line.rect,
                    hit.rect
                );
                if let Some(pose) = rt.presented_pose("notch") {
                    assert!(pose.shadows().is_empty(), "no shadow on the minimal line");
                }

                let (x, y) = (line_center, line.rect[1] + line.rect[3] / 2.0);
                rt.pointer_move(x, y);
                rt.frame(f64::from(configured_open_delay_ms) / 2_000.0);
                assert_eq!(
                    rt.state.visibility,
                    Visibility::Collapsed,
                    "{theme:?} {shape:?} minimal line opens only after the {configured_open_delay_ms} ms hover delay"
                );
                rt.frame(f64::from(configured_open_delay_ms) / 2_000.0 + 0.03);
                assert_eq!(
                    rt.state.visibility,
                    Visibility::Open,
                    "{theme:?} {shape:?} minimal line opens once the configured hover delay elapsed"
                );
            }
        }
    }

    #[test]
    fn minimal_line_and_bar_share_the_configured_hover_timing() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let open_delay_ms = 400;
        let leave_delay_ms = 600;
        for shape in [Shape::Notch, Shape::Island] {
            let mut opened_at = Vec::new();
            for style in [CollapsedStyle::Bar, CollapsedStyle::MinimalLine] {
                let state = NotchState {
                    shape,
                    visibility: Visibility::Collapsed,
                    collapsed_style: style,
                    hover_open_delay_ms: open_delay_ms,
                    hover_leave_delay_ms: leave_delay_ms,
                    ..Default::default()
                };
                let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
                rt.frame(0.0);
                let top_gap = metrics(shape, Visibility::Collapsed).top_gap;
                let x = viewport.0 / 2.0;
                let y = top_gap + tokens::HAZE_ISLAND_INDICATOR_HEIGHT / 2.0;
                rt.pointer_move(x, y);
                rt.frame(f64::from(open_delay_ms) / 2_000.0);
                assert_eq!(
                    rt.state.visibility,
                    Visibility::Collapsed,
                    "{shape:?} {style:?} must not open early"
                );
                rt.frame(f64::from(open_delay_ms) / 2_000.0 + 0.03);
                assert_eq!(
                    rt.state.visibility,
                    Visibility::Open,
                    "{shape:?} {style:?} opens after the configured delay"
                );
                rt.pointer_move(x, viewport.1 - 1.0);
                rt.frame(f64::from(leave_delay_ms) / 2_000.0);
                assert_eq!(
                    rt.state.visibility,
                    Visibility::Open,
                    "{shape:?} {style:?} keeps the leave delay"
                );
                rt.frame(f64::from(leave_delay_ms) / 2_000.0 + 0.03);
                assert_eq!(rt.state.visibility, Visibility::Collapsed);
                opened_at.push(rt.state.visibility);
            }
            assert_eq!(opened_at.len(), 2);
        }
    }

    #[test]
    fn hover_reopens_the_notch_across_repeated_open_leave_cycles() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let open_delay = tokens::HOVER_OPEN_DELAY_MS as f64 / 1_000.0;
        let leave_delay = tokens::HOVER_LEAVE_DELAY_MS as f64 / 1_000.0;
        for theme in [Theme::Ios, Theme::Material, Theme::Haze, Theme::Nthing] {
            for shape in [Shape::Notch, Shape::Island] {
                for style in [CollapsedStyle::Bar, CollapsedStyle::MinimalLine] {
                    let state = NotchState {
                        shape,
                        theme,
                        visibility: Visibility::Collapsed,
                        collapsed_style: style,
                        ..Default::default()
                    };
                    let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
                    rt.frame(0.0);
                    let hit = element(&rt, "notch").expect("the hover target lays out");
                    let x = hit.rect[0] + hit.rect[2] / 2.0;
                    let y = if style == CollapsedStyle::MinimalLine {
                        let line = element(&rt, "minimal-line").expect("the line lays out");
                        line.rect[1] + line.rect[3] / 2.0
                    } else {
                        hit.rect[1] + hit.rect[3] / 2.0
                    };
                    let outside_y = viewport.1 - 1.0;
                    for cycle in 0..3 {
                        rt.pointer_move(x, y);
                        rt.frame(open_delay * 0.5);
                        assert_eq!(
                            rt.state.visibility,
                            Visibility::Collapsed,
                            "{theme:?} {shape:?} {style:?} cycle {cycle} must not open early"
                        );
                        rt.frame(open_delay * 0.5 + 0.03);
                        assert_eq!(
                            rt.state.visibility,
                            Visibility::Open,
                            "{theme:?} {shape:?} {style:?} cycle {cycle} opens after the delay"
                        );
                        // Dwell inside the open panel: no leave or flicker may fire.
                        for extra in 0..4 {
                            rt.frame(leave_delay / 4.0);
                            assert_eq!(
                                rt.state.visibility,
                                Visibility::Open,
                                "{theme:?} {shape:?} {style:?} cycle {cycle} extra frame {extra} closed while hovering"
                            );
                        }
                        // Once the opening spring settles, the raw pointer wrapper and the
                        // open shape share one rect, so leaving the shape leaves the wrapper.
                        rt.frame(1.0);
                        assert_eq!(
                            rt.state.visibility,
                            Visibility::Open,
                            "{theme:?} {shape:?} {style:?} cycle {cycle} stays open after settling"
                        );
                        let open_hit = element(&rt, "notch").expect("the open shape lays out");
                        let observer = element(&rt, "notch-pointer")
                            .expect("the open raw pointer observer lays out");
                        assert!(
                            (observer.rect[0] - open_hit.rect[0]).abs() < 0.5
                                && (observer.rect[1] - open_hit.rect[1]).abs() < 0.5
                                && (observer.rect[2] - open_hit.rect[2]).abs() < 0.5
                                && (observer.rect[3] - open_hit.rect[3]).abs() < 0.5,
                            "{theme:?} {shape:?} {style:?} open observer {:?} must cover the shape {:?}",
                            observer.rect,
                            open_hit.rect
                        );
                        rt.pointer_move(x, outside_y);
                        rt.frame(leave_delay * 0.5);
                        assert_eq!(
                            rt.state.visibility,
                            Visibility::Open,
                            "{theme:?} {shape:?} {style:?} cycle {cycle} keeps the leave delay"
                        );
                        rt.frame(leave_delay * 0.5 + 0.03);
                        assert_eq!(
                            rt.state.visibility,
                            Visibility::Collapsed,
                            "{theme:?} {shape:?} {style:?} cycle {cycle} collapses after the leave delay"
                        );
                        rt.frame(0.25);
                        assert_eq!(
                            rt.state.visibility,
                            Visibility::Collapsed,
                            "{theme:?} {shape:?} {style:?} cycle {cycle} stays collapsed outside"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn press_open_then_leave_then_hover_reopens_the_collapsed_shape() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let open_delay = tokens::HOVER_OPEN_DELAY_MS as f64 / 1_000.0;
        let leave_delay = tokens::HOVER_LEAVE_DELAY_MS as f64 / 1_000.0;
        for theme in [Theme::Ios, Theme::Material, Theme::Haze, Theme::Nthing] {
            for shape in [Shape::Notch, Shape::Island] {
                for style in [CollapsedStyle::Bar, CollapsedStyle::MinimalLine] {
                    let state = NotchState {
                        shape,
                        theme,
                        visibility: Visibility::Collapsed,
                        collapsed_style: style,
                        ..Default::default()
                    };
                    let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
                    rt.frame(0.0);
                    let hit = element(&rt, "notch").expect("the hover target lays out");
                    let x = hit.rect[0] + hit.rect[2] / 2.0;
                    let y = if style == CollapsedStyle::MinimalLine {
                        let line = element(&rt, "minimal-line").expect("the line lays out");
                        line.rect[1] + line.rect[3] / 2.0
                    } else {
                        hit.rect[1] + hit.rect[3] / 2.0
                    };
                    let outside_y = viewport.1 - 1.0;
                    for cycle in 0..2 {
                        // A press opens transiently; Rune pauses hover until the pointer moves.
                        rt.pointer_move(x, y);
                        rt.pointer_down(x, y);
                        rt.pointer_up(x, y);
                        rt.frame(0.0);
                        assert_eq!(
                            rt.state.visibility,
                            Visibility::Open,
                            "{theme:?} {shape:?} {style:?} cycle {cycle} click opens"
                        );
                        assert!(
                            rt.state.transient_open,
                            "{theme:?} {shape:?} {style:?} cycle {cycle} a press marks the open transient"
                        );
                        rt.frame(leave_delay + 0.05);
                        assert_eq!(
                            rt.state.visibility,
                            Visibility::Open,
                            "{theme:?} {shape:?} {style:?} cycle {cycle} a press without leaving stays open"
                        );
                        // A press clears Rune's pending hover enter and pauses hover
                        // until the pointer moves, so the delayed hover leave never
                        // fires here. The raw pointer leave must collapse the transient.
                        rt.pointer_move(x, outside_y);
                        rt.frame(0.0);
                        assert_eq!(
                            rt.state.visibility,
                            Visibility::Collapsed,
                            "{theme:?} {shape:?} {style:?} cycle {cycle} leaving after a click collapses at once"
                        );
                        assert!(
                            !rt.state.transient_open,
                            "{theme:?} {shape:?} {style:?} cycle {cycle} the transient clears on leave"
                        );
                        rt.frame(leave_delay + 0.03);
                        assert_eq!(
                            rt.state.visibility,
                            Visibility::Collapsed,
                            "{theme:?} {shape:?} {style:?} cycle {cycle} stays collapsed after the transient leave"
                        );
                        rt.frame(0.25);
                        rt.pointer_move(x, y);
                        rt.frame(open_delay * 0.5);
                        assert_eq!(
                            rt.state.visibility,
                            Visibility::Collapsed,
                            "{theme:?} {shape:?} {style:?} cycle {cycle} hover waits the open delay after a click"
                        );
                        rt.frame(open_delay * 0.5 + 0.03);
                        assert_eq!(
                            rt.state.visibility,
                            Visibility::Open,
                            "{theme:?} {shape:?} {style:?} cycle {cycle} hover reopens after a click"
                        );
                        assert!(
                            !rt.state.transient_open,
                            "{theme:?} {shape:?} {style:?} cycle {cycle} the hover claims the reopened notch"
                        );
                        rt.pointer_move(x, outside_y);
                        rt.frame(leave_delay * 0.5);
                        assert_eq!(
                            rt.state.visibility,
                            Visibility::Open,
                            "{theme:?} {shape:?} {style:?} cycle {cycle} a hover-opened notch keeps the leave delay"
                        );
                        rt.frame(leave_delay * 0.5 + 0.03);
                        assert_eq!(
                            rt.state.visibility,
                            Visibility::Collapsed,
                            "{theme:?} {shape:?} {style:?} cycle {cycle} collapses before the next cycle"
                        );
                        rt.frame(0.25);
                    }
                }
            }
        }
    }

    #[test]
    fn minimal_line_island_stays_open_while_the_pointer_rests_at_the_line_top() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        for theme in [Theme::Ios, Theme::Material, Theme::Haze, Theme::Nthing] {
            let state = NotchState {
                shape: Shape::Island,
                theme,
                visibility: Visibility::Collapsed,
                collapsed_style: CollapsedStyle::MinimalLine,
                ..Default::default()
            };
            let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
            rt.frame(0.0);
            let hit = element(&rt, "notch").expect("the hover target lays out");
            let line = element(&rt, "minimal-line").expect("the line lays out");
            assert!(
                hit.rect[1].abs() < 0.6 && (line.rect[1] - tokens::ISLAND_TOP_GAP).abs() < 0.6,
                "{theme:?} island hit {:?} must start at the screen top and the line {:?} at the open island's top gap",
                hit.rect,
                line.rect
            );
            let x = line.rect[0] + line.rect[2] / 2.0;
            let y = line.rect[1] + tokens::HAZE_ISLAND_INDICATOR_HEIGHT / 2.0;
            rt.pointer_move(x, y);
            rt.frame(tokens::HOVER_OPEN_DELAY_MS as f64 / 1_000.0 + 0.02);
            assert_eq!(
                rt.state.visibility,
                Visibility::Open,
                "{theme:?} hovering the island line opens the panel"
            );
            // Hold the pointer at the line's top edge for twice the leave delay:
            // the open panel starts at the same top gap, so no leave can fire.
            let step = tokens::HOVER_LEAVE_DELAY_MS as f64 / 1_000.0 / 6.0;
            for frame in 0..12 {
                rt.frame(step);
                assert_eq!(
                    rt.state.visibility,
                    Visibility::Open,
                    "{theme:?} island collapsed on frame {frame} while the pointer rested at the line top"
                );
            }
        }
    }

    #[test]
    fn minimal_line_top_edge_opens_and_open_panel_keeps_the_top_strip() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let open_delay = tokens::HOVER_OPEN_DELAY_MS as f64 / 1_000.0;
        let leave_delay = tokens::HOVER_LEAVE_DELAY_MS as f64 / 1_000.0;
        for theme in [Theme::Ios, Theme::Material, Theme::Haze, Theme::Nthing] {
            for shape in [Shape::Notch, Shape::Island] {
                let state = NotchState {
                    shape,
                    theme,
                    visibility: Visibility::Collapsed,
                    collapsed_style: CollapsedStyle::MinimalLine,
                    ..Default::default()
                };
                let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
                rt.frame(0.0);
                let hit = element(&rt, "notch").expect("the hover target lays out");
                let line = element(&rt, "minimal-line").expect("the line lays out");
                let x = line.rect[0] + line.rect[2] / 2.0;
                let top_gap = metrics(shape, Visibility::Collapsed).top_gap;
                assert!(
                    hit.rect[1].abs() < 0.6,
                    "{theme:?} {shape:?} minimal-line target must start at y=0, got {:?}",
                    hit.rect
                );
                let line_top = line.rect[1];
                let line_bottom = line.rect[1] + line.rect[3];
                let points = [
                    0.5,
                    2.0,
                    line_top + line.rect[3] / 2.0,
                    line_bottom - 0.25,
                    hit.rect[1] + hit.rect[3] - 0.5,
                ];
                for (point, y) in points.into_iter().enumerate() {
                    for cycle in 0..3 {
                        rt.pointer_move(x, y);
                        rt.frame(open_delay * 0.5);
                        assert_eq!(
                            rt.state.visibility,
                            Visibility::Collapsed,
                            "{theme:?} {shape:?} point {point} cycle {cycle} must not open early"
                        );
                        rt.frame(open_delay * 0.5 + 0.03);
                        assert_eq!(
                            rt.state.visibility,
                            Visibility::Open,
                            "{theme:?} {shape:?} point {point} (y={y}) cycle {cycle} opens after the delay"
                        );
                        // Dwell at the same top point for three leave delays: the
                        // open hover surface must cover the strip above a floating panel.
                        for extra in 0..3 {
                            rt.frame(leave_delay);
                            assert_eq!(
                                rt.state.visibility,
                                Visibility::Open,
                                "{theme:?} {shape:?} point {point} cycle {cycle} dwell frame {extra} closed at y={y}"
                            );
                        }
                        if shape == Shape::Island && top_gap > 0.0 && y < top_gap {
                            let strip = element(&rt, "notch-top-strip")
                                .expect("the open island minimal-line strip lays out");
                            assert!(
                                strip.rect[1].abs() < 0.6
                                    && (strip.rect[1] + strip.rect[3] - top_gap).abs() < 0.6,
                                "{theme:?} top strip {:?} must cover y=0..{top_gap}",
                                strip.rect
                            );
                        }
                        if shape == Shape::Notch {
                            assert!(
                                rt.find("notch-top-strip").is_none(),
                                "a flush Notch needs no top strip"
                            );
                        }
                        // Leaving sideways from the top strip, or below the panel,
                        // collapses after the configured leave delay.
                        let leave = if y < top_gap && shape == Shape::Island {
                            (1.0, y)
                        } else {
                            (x, viewport.1 - 1.0)
                        };
                        rt.pointer_move(leave.0, leave.1);
                        rt.frame(leave_delay * 0.5);
                        assert_eq!(
                            rt.state.visibility,
                            Visibility::Open,
                            "{theme:?} {shape:?} point {point} cycle {cycle} keeps the leave delay"
                        );
                        rt.frame(leave_delay * 0.5 + 0.03);
                        assert_eq!(
                            rt.state.visibility,
                            Visibility::Collapsed,
                            "{theme:?} {shape:?} point {point} cycle {cycle} collapses after the leave delay"
                        );
                        rt.frame(0.25);
                    }
                }
                // Pressing the top edge opens transiently, leaving ends it at once,
                // and a fresh hover at the top edge reopens after the open delay.
                rt.pointer_move(x, 0.5);
                rt.pointer_down(x, 0.5);
                rt.pointer_up(x, 0.5);
                rt.frame(0.0);
                assert_eq!(
                    rt.state.visibility,
                    Visibility::Open,
                    "{theme:?} {shape:?} pressing the top edge opens"
                );
                rt.frame(leave_delay * 2.0);
                assert_eq!(
                    rt.state.visibility,
                    Visibility::Open,
                    "{theme:?} {shape:?} a press at the top edge stays open while the pointer rests"
                );
                rt.pointer_move(1.0, 0.5);
                rt.frame(0.0);
                assert_eq!(
                    rt.state.visibility,
                    Visibility::Collapsed,
                    "{theme:?} {shape:?} leaving after a top-edge press collapses at once"
                );
                rt.frame(0.25);
                rt.pointer_move(x, 0.5);
                rt.frame(open_delay * 0.5);
                assert_eq!(
                    rt.state.visibility,
                    Visibility::Collapsed,
                    "{theme:?} {shape:?} hover at the top edge waits the open delay"
                );
                rt.frame(open_delay * 0.5 + 0.03);
                assert_eq!(
                    rt.state.visibility,
                    Visibility::Open,
                    "{theme:?} {shape:?} hover at the top edge reopens after the open delay"
                );
                rt.pointer_move(1.0, 0.5);
                rt.frame(leave_delay + 0.03);
                assert_eq!(
                    rt.state.visibility,
                    Visibility::Collapsed,
                    "{theme:?} {shape:?} leaving the reopened top edge collapses"
                );
            }
        }
    }

    #[test]
    fn bar_targets_open_at_the_centre_and_lower_edge_across_themes() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let open_delay = tokens::HOVER_OPEN_DELAY_MS as f64 / 1_000.0;
        let leave_delay = tokens::HOVER_LEAVE_DELAY_MS as f64 / 1_000.0;
        for theme in [Theme::Ios, Theme::Material, Theme::Haze, Theme::Nthing] {
            for shape in [Shape::Notch, Shape::Island] {
                let state = NotchState {
                    shape,
                    theme,
                    visibility: Visibility::Collapsed,
                    collapsed_style: CollapsedStyle::Bar,
                    ..Default::default()
                };
                let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
                rt.frame(0.0);
                let hit = element(&rt, "notch").expect("the collapsed bar lays out");
                let x = hit.rect[0] + hit.rect[2] / 2.0;
                for (point, y) in [
                    hit.rect[1] + hit.rect[3] / 2.0,
                    hit.rect[1] + hit.rect[3] - 0.75,
                ]
                .into_iter()
                .enumerate()
                {
                    for cycle in 0..3 {
                        rt.pointer_move(x, y);
                        rt.frame(open_delay * 0.5);
                        assert_eq!(
                            rt.state.visibility,
                            Visibility::Collapsed,
                            "{theme:?} {shape:?} bar point {point} cycle {cycle} must not open early"
                        );
                        rt.frame(open_delay * 0.5 + 0.03);
                        assert_eq!(
                            rt.state.visibility,
                            Visibility::Open,
                            "{theme:?} {shape:?} bar point {point} cycle {cycle} opens after the delay"
                        );
                        for extra in 0..3 {
                            rt.frame(leave_delay);
                            assert_eq!(
                                rt.state.visibility,
                                Visibility::Open,
                                "{theme:?} {shape:?} bar point {point} cycle {cycle} dwell frame {extra} closed"
                            );
                        }
                        rt.pointer_move(x, viewport.1 - 1.0);
                        rt.frame(leave_delay * 0.5);
                        assert_eq!(
                            rt.state.visibility,
                            Visibility::Open,
                            "{theme:?} {shape:?} bar point {point} cycle {cycle} keeps the leave delay"
                        );
                        rt.frame(leave_delay * 0.5 + 0.03);
                        assert_eq!(
                            rt.state.visibility,
                            Visibility::Collapsed,
                            "{theme:?} {shape:?} bar point {point} cycle {cycle} collapses"
                        );
                        // Let the collapsing frame spring settle before aiming at an edge
                        // again; its animated hit rect dips just under the target height.
                        rt.frame(1.0);
                    }
                }
            }
        }
    }

    #[test]
    fn collapsed_bar_shows_the_running_timer_for_every_theme_and_shape() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        for theme in [Theme::Ios, Theme::Material, Theme::Haze, Theme::Nthing] {
            for shape in [Shape::Notch, Shape::Island] {
                let state = running_collapsed_state(theme, shape);
                let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
                rt.frame(0.0);
                let bar = element(&rt, "notch").expect("collapsed bar").rect;
                let timer = element(&rt, "collapsed-timer").expect("collapsed timer");
                assert_eq!(
                    timer.text.as_deref(),
                    Some("24:59"),
                    "{theme:?} {shape:?} shows the running countdown"
                );
                let clock = element(&rt, "clock").expect("clock").rect;
                let timer_rect = timer.rect;
                let icon = element(&rt, "battery-icon").expect("battery icon").rect;
                for (key, rect) in [
                    ("clock", clock),
                    ("collapsed-timer", timer_rect),
                    ("battery-icon", icon),
                ] {
                    assert!(
                        rect[0] >= bar[0] - 0.1 && rect[0] + rect[2] <= bar[0] + bar[2] + 0.1,
                        "{theme:?} {shape:?} {key} {:?} must stay inside the bar {:?}",
                        rect,
                        bar
                    );
                    assert!(
                        rect[1] >= bar[1] - 0.1 && rect[1] + rect[3] <= bar[1] + bar[3] + 0.1,
                        "{theme:?} {shape:?} {key} {:?} must stay inside the bar height {:?}",
                        rect,
                        bar
                    );
                }
                assert!(
                    clock[0] + clock[2] <= timer_rect[0] + 0.6,
                    "{theme:?} {shape:?} clock {:?} overlaps timer {:?}",
                    clock,
                    timer_rect
                );
                assert!(
                    timer_rect[0] + timer_rect[2] <= icon[0] + 0.6,
                    "{theme:?} {shape:?} timer {:?} overlaps battery {:?}",
                    timer_rect,
                    icon
                );
                if shape == Shape::Island {
                    assert!(
                        rt.find("battery").is_none(),
                        "{theme:?} island drops the percent label to fit the timer"
                    );
                } else {
                    assert!(
                        rt.find("battery").is_some(),
                        "{theme:?} notch keeps the percent label beside the timer"
                    );
                }
            }
        }
    }

    #[test]
    fn notch_collapsed_bar_keeps_battery_percent_with_the_running_timer() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        for theme in [Theme::Ios, Theme::Material, Theme::Haze, Theme::Nthing] {
            let state = running_collapsed_state(theme, Shape::Notch);
            let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
            rt.frame(0.0);
            assert_eq!(
                element(&rt, "battery")
                    .and_then(|element| element.text)
                    .as_deref(),
                Some("80%"),
                "{theme:?} notch shows percent beside the running timer"
            );
            assert!(
                element(&rt, "collapsed-timer")
                    .expect("collapsed timer")
                    .text
                    .is_some()
            );
        }
    }

    #[test]
    fn collapsed_battery_fill_tracks_percent_and_charging_for_every_theme() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        for theme in [Theme::Ios, Theme::Material, Theme::Haze, Theme::Nthing] {
            let mut full_width = 0.0;
            for percent in [100u8, 0, 31, 87] {
                let state = NotchState {
                    shape: Shape::Notch,
                    theme,
                    visibility: Visibility::Collapsed,
                    battery_percent: Some(percent),
                    battery_charging: Some(false),
                    ..Default::default()
                };
                let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
                rt.frame(0.0);
                assert!(
                    element(&rt, "battery-icon").is_some(),
                    "{theme:?} draws the shared battery glyph"
                );
                assert!(
                    element(&rt, "battery-nub").is_some(),
                    "{theme:?} draws the battery terminal"
                );
                let fill = element(&rt, "battery-fill");
                if percent == 0 {
                    assert!(
                        fill.is_none(),
                        "{theme:?} an empty battery draws the outline only"
                    );
                } else {
                    let fill = fill.expect("a charged battery draws its fill");
                    if percent == 100 {
                        full_width = fill.rect[2];
                        assert!(full_width > 0.0, "{theme:?} full fill has width");
                    } else {
                        let ratio = fill.rect[2] / full_width;
                        let want = f32::from(percent) / 100.0;
                        assert!(
                            (ratio - want).abs() < 0.01,
                            "{theme:?} {percent}% fill ratio {ratio} must be {want}"
                        );
                    }
                }
                assert!(
                    element(&rt, "battery-charging").is_none(),
                    "{theme:?} an idle battery draws no charging mark"
                );
            }

            let state = NotchState {
                shape: Shape::Notch,
                theme,
                visibility: Visibility::Collapsed,
                battery_percent: Some(80),
                battery_charging: Some(true),
                ..Default::default()
            };
            let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
            rt.frame(0.0);
            assert!(
                element(&rt, "battery-fill").is_some(),
                "{theme:?} a charging battery keeps its level fill"
            );
            let mark = element(&rt, "battery-charging").expect("charging mark");
            assert!(
                mark.rect[2] > 0.0 && mark.rect[3] > 0.0,
                "{theme:?} charging mark has size {:?}",
                mark.rect
            );
        }

        // The compact Island bar keeps the charging mark without the percent label.
        let state = running_collapsed_state(Theme::Ios, Shape::Island);
        let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("battery").is_none());
        assert!(element(&rt, "battery-charging").is_some());
    }

    #[test]
    fn timer_completion_opens_the_notch_once_on_the_timer_panel() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut timer = TimerState::default();
        timer.set_duration(2 * 60);
        timer.toggle(0.0);
        let state = NotchState {
            visibility: Visibility::Collapsed,
            panel: PanelTab::Media,
            theme: Theme::Material,
            timer,
            battery_percent: None,
            battery_charging: None,
            ..Default::default()
        };
        let mut rt = App::new(app_spec())
            .init(move || state.clone())
            .headless_runtime(viewport, Env::new(true, 1.0));
        rt.frame(0.0);
        assert_eq!(rt.state.timer.label(), "02:00");
        assert!(rt.state.timer.next_tick_in(0.0).is_some());
        rt.frame(1.01);
        assert_eq!(
            element(&rt, "collapsed-timer")
                .and_then(|element| element.text)
                .as_deref(),
            Some("01:59")
        );
        rt.frame(59.0);
        assert_eq!(
            element(&rt, "collapsed-timer")
                .and_then(|element| element.text)
                .as_deref(),
            Some("01:00")
        );
        assert_eq!(rt.state.visibility, Visibility::Collapsed);
        rt.frame(59.0);
        assert_eq!(
            element(&rt, "collapsed-timer")
                .and_then(|element| element.text)
                .as_deref(),
            Some("00:01")
        );
        rt.frame(1.5);
        assert_eq!(rt.state.timer.remaining_secs(), 0);
        assert!(rt.state.timer.is_finished());
        assert_eq!(rt.state.visibility, Visibility::Open);
        assert_eq!(rt.state.panel, PanelTab::Timer);
        assert_eq!(timer_text(&rt).as_deref(), Some("00:00"));
        assert_eq!(
            key_text(&rt, "timer-notice").as_deref(),
            Some("Time's up"),
            "the open Timer tab carries the visible completion notice"
        );

        // Collapsing after completion must not pop the notch open again.
        rt.state.visibility = Visibility::Collapsed;
        rt.state.panel = PanelTab::Media;
        rt.invalidate();
        rt.frame(1.0);
        assert_eq!(
            rt.state.visibility,
            Visibility::Collapsed,
            "completion opens once, not on every later tick"
        );
        assert_eq!(rt.state.panel, PanelTab::Media);
    }

    #[test]
    fn timer_completion_respects_a_pinned_open_notch() {
        let mut timer = TimerState::default();
        timer.set_duration(60);
        timer.toggle(0.0);
        let mut state = NotchState {
            visibility: Visibility::Open,
            pinned: true,
            panel: PanelTab::System,
            timer,
            ..Default::default()
        };
        let mut tx = Tx::default();
        poll(&mut state, 60.0, &mut tx);
        assert!(state.timer.is_finished());
        assert!(state.pinned, "a pin survives timer completion");
        assert_eq!(state.visibility, Visibility::Open);
        assert_eq!(state.panel, PanelTab::Timer, "the notice is shown on Timer");

        // Once finished, a later poll neither reopens nor changes the panel.
        state.visibility = Visibility::Collapsed;
        state.panel = PanelTab::Media;
        poll(&mut state, 61.0, &mut tx);
        assert_eq!(state.visibility, Visibility::Collapsed);
        assert_eq!(state.panel, PanelTab::Media);
    }

    #[test]
    fn timer_duration_stepper_edits_clamps_and_reset_returns_to_it() {
        let mut rt = timer_runtime();
        rt.frame(0.0);
        assert_eq!(
            key_text(&rt, "timer-duration").as_deref(),
            Some("Duration 25 min")
        );
        let minus = element(&rt, "timer-duration-minus").expect("minus button");
        let plus = element(&rt, "timer-duration-plus").expect("plus button");
        assert_eq!(minus.label.as_deref(), Some("Decrease duration"));
        assert_eq!(plus.label.as_deref(), Some("Increase duration"));
        assert!(
            minus.focusable && plus.focusable,
            "stepper buttons take focus"
        );

        press(&mut rt, "timer-duration-plus");
        assert_eq!(
            key_text(&rt, "timer-duration").as_deref(),
            Some("Duration 26 min")
        );
        assert_eq!(timer_text(&rt).as_deref(), Some("26:00"));
        assert_eq!(rt.state.timer_duration_secs(), 26 * 60);
        assert!(rt.state.take_timer_duration_dirty());
        assert!(!rt.state.take_timer_duration_dirty());

        press(&mut rt, "timer-duration-minus");
        press(&mut rt, "timer-duration-minus");
        assert_eq!(
            key_text(&rt, "timer-duration").as_deref(),
            Some("Duration 24 min")
        );
        assert_eq!(timer_text(&rt).as_deref(), Some("24:00"));

        press(&mut rt, "timer-toggle");
        rt.frame(30.0);
        assert_eq!(timer_text(&rt).as_deref(), Some("23:30"));
        press(&mut rt, "timer-reset");
        assert_eq!(
            timer_text(&rt).as_deref(),
            Some("24:00"),
            "Reset returns to the configured duration, not 25:00"
        );
        assert!(!rt.state.timer.is_running());

        let mut state = NotchState::default();
        assert!(state.set_timer_duration_secs(1));
        assert_eq!(state.timer_duration_secs(), 60);
        assert!(
            !state.take_timer_duration_dirty(),
            "restoring the duration is not a panel edit"
        );
        assert!(
            !state.set_timer_duration_secs(0),
            "already at the lower bound"
        );
        assert!(state.add_timer_minutes(1));
        assert_eq!(state.timer_duration_secs(), 120);
        assert!(
            state.take_timer_duration_dirty(),
            "the panel stepper marks the duration dirty"
        );
        assert!(state.set_timer_duration_secs(u32::MAX));
        assert_eq!(state.timer_duration_secs(), 180 * 60);
        assert!(!state.take_timer_duration_dirty());
        assert!(!state.add_timer_minutes(1), "clamped at 180 minutes");
        assert!(!state.take_timer_duration_dirty());
    }

    #[test]
    fn shelf_state_adds_existing_files_dedupes_restores_and_marks_dirty() {
        let first = temp_shelf_file("notes-one.txt", b"hello shelf");
        let second = temp_shelf_file("report-two.bin", &vec![7u8; 2048]);
        let missing = std::env::temp_dir().join("openotch-r3-shelf-missing.tmp");
        let dir = std::env::temp_dir();

        let mut state = NotchState::default();
        assert_eq!(
            state.add_shelf_files(&[
                missing.clone(),
                dir.clone(),
                first.clone(),
                second.clone(),
                first.clone()
            ]),
            2
        );
        assert_eq!(state.shelf_files(), vec![first.clone(), second.clone()]);
        assert_eq!(state.shelf_sizes, vec![11, 2048]);
        assert!(state.shelf_dirty && state.take_shelf_dirty());
        assert!(!state.take_shelf_dirty());
        assert_eq!(state.add_shelf_files(&[first.clone(), missing.clone()]), 0);
        assert!(!state.take_shelf_dirty(), "a duplicate is not an edit");

        assert!(state.remove_shelf_file(0));
        assert_eq!(state.shelf_files(), vec![second.clone()]);
        assert!(state.take_shelf_dirty());
        assert!(!state.remove_shelf_file(9));
        assert!(state.clear_shelf_files());
        assert!(state.shelf_files.is_empty());
        assert!(state.take_shelf_dirty());
        assert!(!state.clear_shelf_files());

        assert!(state.set_shelf_files(vec![
            first.clone(),
            missing.clone(),
            dir.clone(),
            first.clone()
        ]));
        assert_eq!(state.shelf_files(), vec![first.clone()]);
        assert_eq!(state.shelf_sizes, vec![11]);
        assert!(
            !state.take_shelf_dirty(),
            "restoring persisted paths is not a user edit"
        );
        assert!(!state.set_shelf_files(vec![first.clone()]));
        let _ = std::fs::remove_file(first);
        let _ = std::fs::remove_file(second);
    }

    #[test]
    fn shelf_caps_the_list_at_64_files() {
        let dir =
            std::env::temp_dir().join(format!("openotch-r3-shelf-cap-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp cap dir");
        let mut paths = Vec::new();
        for index in 0..(crate::panel::shelf::MAX_SHELF_FILES + 3) {
            let path = dir.join(format!("file-{index}.txt"));
            std::fs::write(&path, [index as u8; 1]).expect("write temp cap file");
            paths.push(path);
        }
        let mut state = NotchState::default();
        let added = state.add_shelf_files(&paths);
        assert_eq!(added, crate::panel::shelf::MAX_SHELF_FILES);
        assert_eq!(
            state.shelf_files().len(),
            crate::panel::shelf::MAX_SHELF_FILES
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn shelf_drop_adds_files_renders_rows_and_opens_reveals_and_removes() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        for theme in [Theme::Ios, Theme::Material, Theme::Haze, Theme::Nthing] {
            let file = temp_shelf_file(&format!("drop-{theme:?}.txt"), b"shelf payload");
            let state = NotchState {
                visibility: Visibility::Open,
                panel: PanelTab::Shelf,
                theme,
                ..Default::default()
            };
            let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
            rt.frame(0.0);
            assert!(has_text(&rt, "Drop files here") || has_text(&rt, "DROP FILES HERE"));
            assert!(
                rt.elements().iter().any(|element| {
                    element
                        .label
                        .as_deref()
                        .is_some_and(|label| label.contains("unavailable"))
                }),
                "{theme:?} keeps the honest disabled phone handoff"
            );
            assert!(
                has_text(&rt, "Send to phone unavailable")
                    || has_text(&rt, "UNAVAILABLE")
                    || has_text(&rt, "unavailable")
            );

            let (x, y) = rt.find("shelf-drop").expect("shelf drop target");
            let drop_rect = element(&rt, "shelf-drop").expect("shelf drop target").rect;
            assert!(
                has_hit_region(&rt, drop_rect),
                "{theme:?} shelf drop zone {drop_rect:?} must be a native hit region: {:?}",
                rt.hit_regions()
            );
            rt.drag_files(vec![file.clone()], Some((x, y)));
            rt.frame(0.1);
            assert!(
                rt.state.shelf_hover,
                "{theme:?} drop hover highlights the shelf"
            );
            rt.drop_files(vec![file.clone()], Some((x, y)));
            rt.frame(0.2);
            assert_eq!(
                rt.state.shelf_files(),
                vec![file.clone()],
                "{theme:?} drop adds the file"
            );
            assert!(rt.state.take_shelf_dirty());
            assert!(!rt.state.shelf_hover);
            let list_rect = element(&rt, "shelf-drop-list")
                .expect("shelf drop list")
                .rect;
            assert!(
                has_hit_region(&rt, list_rect),
                "{theme:?} shelf drop list {list_rect:?} must be a native hit region: {:?}",
                rt.hit_regions()
            );
            assert_eq!(
                element(&rt, "shelf-name-0")
                    .and_then(|element| element.text)
                    .as_deref(),
                file.file_name().and_then(|name| name.to_str()),
                "{theme:?} row shows the file name"
            );
            assert_eq!(
                element(&rt, "shelf-size-0")
                    .and_then(|element| element.text)
                    .as_deref(),
                Some("13 B"),
                "{theme:?} row shows the file size"
            );

            press(&mut rt, "shelf-file-0");
            let requests = rt.take_path_requests();
            assert!(
                requests.iter().any(|request| request.path == file
                    && request.action == openotch_ui::rune::PathAction::Open),
                "{theme:?} row press opens the file: {requests:?}"
            );

            press(&mut rt, "shelf-reveal-0");
            let requests = rt.take_path_requests();
            assert!(
                requests.iter().any(|request| request.path == file
                    && request.action == openotch_ui::rune::PathAction::Reveal),
                "{theme:?} Reveal asks Explorer to select the file: {requests:?}"
            );

            let _ = rt.state.take_shelf_dirty();
            press(&mut rt, "shelf-remove-0");
            assert!(
                rt.state.shelf_files.is_empty(),
                "{theme:?} Remove drops the row"
            );
            assert!(rt.state.take_shelf_dirty());
            assert!(has_text(&rt, "Drop files here") || has_text(&rt, "DROP FILES HERE"));
            let _ = std::fs::remove_file(file);
        }
    }

    #[test]
    fn shelf_file_rows_expose_drag_out_and_keep_click_to_open() {
        let first = temp_shelf_file("shelf-drag-one.txt", b"shelf drag payload");
        let second = temp_shelf_file("shelf-drag-two.txt", b"second shelf payload");
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut state = NotchState {
            visibility: Visibility::Open,
            panel: PanelTab::Shelf,
            shelf_section: ShelfSection::Files,
            ..Default::default()
        };
        let _ = state.set_shelf_files(vec![first.clone(), second.clone()]);
        let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
        rt.frame(0.0);
        for index in 0..2 {
            let row = element(&rt, &format!("shelf-file-{index}")).expect("shelf file row");
            assert!(row.drag_out, "shelf file row {index} is a drag-out source");
        }
        assert!(
            !element(&rt, "shelf-reveal-0")
                .expect("reveal button")
                .drag_out,
            "Reveal stays a click target, not a drag source"
        );
        assert!(
            !element(&rt, "shelf-remove-0")
                .expect("remove button")
                .drag_out,
            "Remove stays a click target, not a drag source"
        );
        let list = element(&rt, "shelf-drop-list").expect("shelf drop list");
        assert!(!list.drag_out, "the file list stays a drop target");

        press(&mut rt, "shelf-file-0");
        let requests = rt.take_path_requests();
        assert!(
            requests.iter().any(|request| request.path == first
                && request.action == openotch_ui::rune::PathAction::Open),
            "a plain click still opens the file: {requests:?}"
        );

        // Dragging past Rune's threshold starts a drag-out instead of opening the
        // file; the headless session is cancelled, so the source marker ends clear.
        let (x, y) = rt.find("shelf-file-0").expect("shelf file row");
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_move(x + 20.0, y);
        rt.pointer_up(x + 20.0, y);
        rt.frame(0.0);
        assert!(
            rt.take_path_requests().is_empty(),
            "a drag past the threshold does not open the file"
        );
        assert_eq!(
            rt.state.shelf_dragging, None,
            "the cancelled headless drag leaves no source marker"
        );

        // The dragged source row is tinted while its drag is active, while a
        // fresh, unhovered render isolates the row's state fill.
        let mut dragged = NotchState {
            visibility: Visibility::Open,
            panel: PanelTab::Shelf,
            shelf_section: ShelfSection::Files,
            ..Default::default()
        };
        let _ = dragged.set_shelf_files(vec![first.clone(), second.clone()]);
        dragged.shelf_dragging = Some(0);
        let mut rt = Runtime::new(dragged, view, viewport, Env::new(true, 1.0));
        rt.frame(0.0);
        let palette = rt.state.palette();
        assert_eq!(
            element(&rt, "shelf-file-0").expect("row 0").fill,
            palette.accent.alpha(tokens::CHIP_TINT_ALPHA)
        );
        assert_eq!(
            element(&rt, "shelf-file-1").expect("row 1").fill,
            palette.hover
        );
        let _ = std::fs::remove_file(first);
        let _ = std::fs::remove_file(second);
    }

    #[test]
    fn saved_links_restore_sanitise_and_ui_opens_and_removes() {
        let mut state = NotchState::default();
        let initial = vec![
            SavedLink {
                title: String::from("Bad"),
                url: String::from("ftp://example.com"),
            },
            SavedLink {
                title: String::from("Docs"),
                url: String::from("https://docs.rs"),
            },
            SavedLink {
                title: String::from("Duplicate"),
                url: String::from("https://docs.rs"),
            },
        ];
        assert!(state.set_links(initial));
        assert_eq!(
            state.links_snapshot(),
            vec![SavedLink {
                title: String::from("Docs"),
                url: String::from("https://docs.rs"),
            }]
        );
        assert!(!state.take_links_dirty(), "restoring is not a user edit");

        assert!(state.add_link("example.com/guide", Some("Example Guide")));
        assert!(state.take_links_dirty());
        assert!(!state.add_link("javascript:alert(1)", None));
        assert!(!state.take_links_dirty());
        assert!(state.edit_link(0, "https://example.org/a", Some("Edited")));
        assert_eq!(state.links_snapshot()[0].title, "Edited");
        assert!(state.set_link_title(0, "Renamed"));
        assert_eq!(state.links_snapshot()[0].title, "Renamed");
        assert!(state.take_links_dirty());

        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        for theme in [Theme::Ios, Theme::Material, Theme::Haze, Theme::Nthing] {
            let mut rt = Runtime::new(
                NotchState {
                    visibility: Visibility::Open,
                    panel: PanelTab::Links,
                    theme,
                    ..Default::default()
                },
                view,
                viewport,
                Env::new(true, 1.0),
            );
            rt.frame(0.0);
            press(&mut rt, "links-add");
            assert!(rt.state.links.editing, "{theme:?} opens the inline editor");
            let input = element(&rt, "links-input").expect("links input");
            assert!(input.rect[3] > 0.0, "{theme:?} address input lays out");
            rt.state.links.draft = TextEdit::new("https://example.com/new");
            rt.invalidate();
            rt.frame(0.0);
            press(&mut rt, "links-add-site");
            assert_eq!(
                rt.state.links_snapshot()[0].url,
                "https://example.com/new",
                "{theme:?} editor adds the link"
            );
            assert!(rt.state.take_links_dirty());
            assert!(rt.find("link-card-0").is_some());

            press(&mut rt, "link-card-0");
            let urls = rt.take_url_requests();
            assert!(
                urls.iter().any(|url| url == "https://example.com/new"),
                "{theme:?} row press opens the saved URL: {urls:?}"
            );
            press(&mut rt, "link-remove-0");
            assert_eq!(
                rt.state.links_snapshot().len(),
                0,
                "{theme:?} Remove drops the row"
            );
            assert!(rt.state.take_links_dirty());
            assert!(rt.find("links-add").is_some());
        }
    }

    #[test]
    fn clipboard_rows_expose_drag_out_and_keep_click_to_copy() {
        let (tx, rx) = std::sync::mpsc::channel();
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut state = NotchState {
            visibility: Visibility::Open,
            panel: PanelTab::Shelf,
            shelf_section: ShelfSection::Clipboard,
            clipboard_copy_tx: Some(tx),
            ..Default::default()
        };
        state.clipboard.push(String::from("older"));
        state.clipboard.push(String::from("newest"));
        let newest_id = state.clipboard.recent(1).next().expect("newest entry").id();
        let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
        rt.frame(0.0);
        for index in 0..2 {
            let row = element(&rt, &format!("clipboard-row-{index}")).expect("clipboard row");
            assert!(row.drag_out, "clipboard row {index} is a drag-out source");
        }
        assert!(
            !element(&rt, "clipboard-pin-0")
                .expect("pin button")
                .drag_out,
            "the pin button stays a click target, not a drag source"
        );
        press(&mut rt, "clipboard-row-0");
        match rx.try_recv() {
            Ok(ClipboardWrite::Text(text)) => assert_eq!(text, "newest"),
            other => panic!("click-to-copy still sends the text, got {other:?}"),
        }

        // The dragged source row is tinted while its drag is active, while a
        // fresh, unhovered render isolates the row's state fill.
        let mut dragged = NotchState {
            visibility: Visibility::Open,
            panel: PanelTab::Shelf,
            shelf_section: ShelfSection::Clipboard,
            clipboard_dragging: Some(newest_id),
            ..Default::default()
        };
        dragged.clipboard.push(String::from("older"));
        dragged.clipboard.push(String::from("newest"));
        let mut rt = Runtime::new(dragged, view, viewport, Env::new(true, 1.0));
        rt.frame(0.0);
        let palette = rt.state.palette();
        assert_eq!(
            element(&rt, "clipboard-row-0").expect("row 0").fill,
            palette.accent.alpha(tokens::CHIP_TINT_ALPHA)
        );
        assert_eq!(
            element(&rt, "clipboard-row-1").expect("row 1").fill,
            palette.hover
        );
    }

    /// Fixture Shelf paths for the tile pager tests; no filesystem access.
    fn fixture_tile_files(count: usize) -> Vec<PathBuf> {
        (0..count)
            .map(|index| PathBuf::from(format!("fixture-{index}.txt")))
            .collect()
    }

    #[test]
    fn apply_settings_copies_extras() {
        let mut state = NotchState::default();
        assert!(!state.extras.shelf_tiles);
        assert!(!state.extras.clipboard_categories);
        let settings = Settings {
            extras: crate::config::Extras {
                shelf_tiles: true,
                clipboard_categories: true,
                ..crate::config::Extras::default()
            },
            ..Settings::default()
        };
        state.apply_settings(&settings);
        assert_eq!(state.extras, settings.extras);
        assert!(state.extras.shelf_tiles && state.extras.clipboard_categories);
        state.apply_settings(&Settings::default());
        assert!(!state.extras.shelf_tiles);
        assert!(!state.extras.clipboard_categories);
    }

    #[test]
    fn shelf_page_clamps_when_files_shrink_or_clear() {
        let mut state = NotchState {
            shelf_files: fixture_tile_files(12),
            shelf_sizes: vec![1; 12],
            shelf_page: 2,
            ..Default::default()
        };
        assert!(state.remove_shelf_file(11));
        assert_eq!(state.shelf_files.len(), 11);
        assert_eq!(state.shelf_page, 2, "eleven files still need three pages");
        assert!(state.remove_shelf_file(10));
        assert_eq!(state.shelf_files.len(), 10);
        assert_eq!(state.shelf_page, 1, "ten files clamp from page 2 to page 1");
        for _ in 0..5 {
            assert!(state.remove_shelf_file(0));
        }
        assert_eq!(state.shelf_files.len(), 5);
        assert_eq!(state.shelf_page, 0, "one page clamps the page to zero");
        state.shelf_files = fixture_tile_files(6);
        state.shelf_sizes = vec![1; 6];
        state.shelf_page = 1;
        assert!(state.clear_shelf_files());
        assert_eq!(state.shelf_page, 0);
    }

    #[test]
    fn shelf_tile_view_shows_five_tiles_and_pages() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let state = NotchState {
            visibility: Visibility::Open,
            panel: PanelTab::Shelf,
            shelf_section: ShelfSection::Files,
            extras: crate::config::Extras {
                shelf_tiles: true,
                ..crate::config::Extras::default()
            },
            shelf_files: fixture_tile_files(7),
            shelf_sizes: vec![1024; 7],
            ..Default::default()
        };
        let mut rt = Runtime::new(state.clone(), view, viewport, Env::new(true, 1.0));
        rt.frame(0.0);
        let card = element(&rt, "shelf-drop-list").expect("tile card");
        assert!(
            (card.rect[3] - tokens::SHELF_TILE_CARD_HEIGHT).abs() < 0.6,
            "tile card height {} must be 156",
            card.rect[3]
        );
        for index in 0..5 {
            let tile = element(&rt, &format!("shelf-tile-{index}")).expect("tile column");
            let square = element(&rt, &format!("shelf-file-{index}")).expect("tile square");
            assert!(
                (square.rect[2] - tokens::SHELF_TILE_SIZE).abs() < 0.6
                    && (square.rect[3] - tokens::SHELF_TILE_SIZE).abs() < 0.6,
                "tile {index} is not 76x76: {:?}",
                square.rect
            );
            assert!(
                (square.radius - tokens::SHELF_TILE_RADIUS).abs() < 0.01,
                "tile {index} radius {} must be 14",
                square.radius
            );
            assert!(
                (tile.rect[2] - tokens::SHELF_TILE_SIZE).abs() < 0.6,
                "tile column {index} width {} must be 76",
                tile.rect[2]
            );
            let name = element(&rt, &format!("shelf-name-{index}")).expect("tile name");
            assert!(
                name.rect[2] <= tokens::SHELF_TILE_SIZE + 0.6,
                "tile name {index} width {} must stay within 76",
                name.rect[2]
            );
        }
        assert!(
            element(&rt, "shelf-tile-5").is_none(),
            "page 0 shows five tiles"
        );
        let prev = element(&rt, "shelf-page-prev").expect("previous page");
        let next = element(&rt, "shelf-page-next").expect("next page");
        assert_eq!(prev.role, "button");
        assert_eq!(next.role, "button");
        assert!((prev.rect[2] - 28.0).abs() < 0.6 && (prev.rect[3] - 28.0).abs() < 0.6);
        assert!((next.rect[2] - 28.0).abs() < 0.6 && (next.rect[3] - 28.0).abs() < 0.6);
        assert!(!prev.focusable, "previous is disabled on the first page");
        assert!(next.focusable, "next is enabled while another page remains");
        assert!(element(&rt, "shelf-page-dot-0").is_some());
        assert!(element(&rt, "shelf-page-dot-1").is_some());

        press(&mut rt, "shelf-page-prev");
        assert_eq!(rt.state.shelf_page, 0, "disabled previous never wraps");
        press(&mut rt, "shelf-page-next");
        assert_eq!(rt.state.shelf_page, 1);
        assert!(
            element(&rt, "shelf-tile-5").is_some(),
            "page 1 shows file 6"
        );
        assert!(
            element(&rt, "shelf-tile-6").is_some(),
            "page 1 shows file 7"
        );
        assert!(rt.find("shelf-tile-0").is_none(), "page 0 tiles unmount");
        let prev = element(&rt, "shelf-page-prev").expect("previous page");
        let next = element(&rt, "shelf-page-next").expect("next page");
        assert!(prev.focusable, "previous is enabled on page 1");
        assert!(!next.focusable, "next is disabled on the last page");
        press(&mut rt, "shelf-page-next");
        assert_eq!(rt.state.shelf_page, 1, "disabled next never wraps");
        press(&mut rt, "shelf-page-prev");
        assert_eq!(rt.state.shelf_page, 0);

        let mut single = state;
        single.shelf_files = fixture_tile_files(4);
        single.shelf_sizes = vec![1; 4];
        let mut rt = Runtime::new(single, view, viewport, Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(
            rt.find("shelf-page-prev").is_none(),
            "one page hides previous"
        );
        assert!(rt.find("shelf-page-next").is_none(), "one page hides next");
        assert!(rt.find("shelf-file-3").is_some());
    }

    #[test]
    fn shelf_tile_view_keeps_drag_open_reveal_remove_and_highlight_across_skins() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        for theme in [Theme::Ios, Theme::Material, Theme::Haze, Theme::Nthing] {
            let file = temp_shelf_file(&format!("tile-{theme:?}.txt"), b"tile payload");
            let mut state = NotchState {
                visibility: Visibility::Open,
                panel: PanelTab::Shelf,
                shelf_section: ShelfSection::Files,
                theme,
                extras: crate::config::Extras {
                    shelf_tiles: true,
                    ..crate::config::Extras::default()
                },
                ..Default::default()
            };
            let _ = state.set_shelf_files(vec![file.clone()]);
            let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
            rt.frame(0.0);
            assert!(
                rt.find("shelf-tile-0").is_some(),
                "{theme:?} mounts shelf-tile-0"
            );
            let square = element(&rt, "shelf-file-0").expect("tile square");
            assert!(square.drag_out, "{theme:?} tile stays a drag source");
            let card = element(&rt, "shelf-drop-list").expect("drop card");
            assert!(!card.drag_out, "{theme:?} card stays a drop target");
            assert!(
                !element(&rt, "shelf-reveal-0").expect("reveal").drag_out,
                "{theme:?} Reveal is a click target"
            );
            assert!(
                !element(&rt, "shelf-remove-0").expect("remove").drag_out,
                "{theme:?} Remove is a click target"
            );

            press(&mut rt, "shelf-file-0");
            let requests = rt.take_path_requests();
            assert!(
                requests.iter().any(|request| request.path == file
                    && request.action == openotch_ui::rune::PathAction::Open),
                "{theme:?} tile tap opens the file: {requests:?}"
            );
            press(&mut rt, "shelf-reveal-0");
            let requests = rt.take_path_requests();
            assert!(
                requests.iter().any(|request| request.path == file
                    && request.action == openotch_ui::rune::PathAction::Reveal),
                "{theme:?} Reveal selects the file in Explorer: {requests:?}"
            );

            let (x, y) = rt.find("shelf-file-0").expect("tile square");
            rt.pointer_move(x, y);
            rt.pointer_down(x, y);
            rt.pointer_move(x + 20.0, y);
            rt.pointer_up(x + 20.0, y);
            rt.frame(0.0);
            assert!(
                rt.take_path_requests().is_empty(),
                "{theme:?} a drag past the threshold does not open the file"
            );
            assert_eq!(
                rt.state.shelf_dragging, None,
                "{theme:?} a cancelled drag clears the source marker"
            );

            let dragged = NotchState {
                visibility: Visibility::Open,
                panel: PanelTab::Shelf,
                shelf_section: ShelfSection::Files,
                theme,
                extras: crate::config::Extras {
                    shelf_tiles: true,
                    ..crate::config::Extras::default()
                },
                shelf_files: vec![PathBuf::from("one.txt"), PathBuf::from("two.txt")],
                shelf_sizes: vec![1, 2],
                shelf_dragging: Some(0),
                ..Default::default()
            };
            let mut rt_dragged = Runtime::new(dragged, view, viewport, Env::new(true, 1.0));
            rt_dragged.frame(0.0);
            let palette = rt_dragged.state.palette();
            assert_eq!(
                element(&rt_dragged, "shelf-file-0").expect("tile 0").fill,
                palette.accent.alpha(tokens::CHIP_TINT_ALPHA),
                "{theme:?} dragged tile takes the accent tint"
            );
            assert_eq!(
                element(&rt_dragged, "shelf-file-1").expect("tile 1").fill,
                palette.hover,
                "{theme:?} idle tile keeps the tonal fill"
            );

            let _ = rt.state.take_shelf_dirty();
            press(&mut rt, "shelf-remove-0");
            assert!(
                rt.state.shelf_files.is_empty(),
                "{theme:?} Remove drops the tile and file"
            );
            assert!(rt.state.take_shelf_dirty());
            let _ = std::fs::remove_file(file);
        }
    }

    #[test]
    fn shelf_tile_gate_off_keeps_the_existing_list() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let state = NotchState {
            visibility: Visibility::Open,
            panel: PanelTab::Shelf,
            shelf_section: ShelfSection::Files,
            shelf_files: fixture_tile_files(3),
            shelf_sizes: vec![1; 3],
            ..Default::default()
        };
        let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(element(&rt, "shelf-file-0").is_some());
        assert!(
            element(&rt, "shelf-tile-0").is_none(),
            "flag off keeps list rows"
        );
        assert!(
            rt.find("shelf-page-next").is_none(),
            "flag off has no tile pager"
        );
    }

    #[test]
    fn clipboard_categories_render_chips_thumbnails_meta_and_pinned_first() {
        let (tx, rx) = std::sync::mpsc::channel();
        let cache = ArtworkCache::detached();
        let thumb = cache.upload(32, 32, Arc::from(vec![0u8; 32 * 32 * 4]));
        let mut state = NotchState {
            visibility: Visibility::Open,
            panel: PanelTab::Shelf,
            shelf_section: ShelfSection::Clipboard,
            clipboard_copy_tx: Some(tx),
            art_cache: Some(cache),
            extras: crate::config::Extras {
                clipboard_categories: true,
                ..crate::config::Extras::default()
            },
            ..Default::default()
        };
        state.clipboard.push(String::from("oldest"));
        state.clipboard.push(String::from("pinned"));
        let pinned_id = state
            .clipboard
            .recent(3)
            .find(|entry| entry.text() == Some("pinned"))
            .expect("pinned fixture")
            .id();
        state.clipboard.toggle_pin(pinned_id);
        let hash = state
            .clipboard
            .push_image(1920, 1080, Arc::from(vec![0x33u8; 96]));
        state.clipboard.attach_thumb(hash, thumb);
        state.clipboard.push(String::from("newest"));

        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
        rt.frame(0.0);
        for key in [
            "clipboard-filter-all",
            "clipboard-filter-text",
            "clipboard-filter-images",
            "clipboard-filter-pinned",
        ] {
            let chip = element(&rt, key).unwrap_or_else(|| panic!("missing {key}"));
            assert_eq!(chip.role, "button");
            assert!(chip.focusable, "{key} takes focus");
        }
        assert!(
            rt.find("clipboard-filter-files").is_none(),
            "no Files category exists without CF_HDROP clipboard payloads"
        );
        let palette = rt.state.palette();
        assert_eq!(
            element(&rt, "clipboard-filter-all").map(|chip| chip.fill),
            Some(palette.selected),
            "All is selected with the neutral white/raised chip fill"
        );
        assert_eq!(
            element(&rt, "clipboard-filter-pinned")
                .and_then(|chip| chip.label)
                .as_deref(),
            Some("Pinned"),
            "the iOS pinned filter is labelled Pinned"
        );
        assert_eq!(clipboard_row(&rt, 0).as_deref(), Some("pinned"));
        assert_eq!(clipboard_row(&rt, 1).as_deref(), Some("newest"));
        assert_eq!(clipboard_row(&rt, 2).as_deref(), Some("Image"));
        assert_eq!(clipboard_row(&rt, 3).as_deref(), Some("oldest"));
        for index in 0..4 {
            let row = element(&rt, &format!("clipboard-row-{index}")).expect("category row");
            // Text clip cards stay compact (48..=56 with the iOS horizontal
            // padding); the image clip card adds its 28 pt thumbnail strip and
            // dimension pill.
            let (low, high) = if index == 2 {
                (72.0, 92.0)
            } else {
                (48.0, 56.0)
            };
            assert!(
                (low..=high).contains(&row.rect[3]),
                "row {index} height {} must sit in {low}..={high}",
                row.rect[3]
            );
        }
        assert_eq!(
            element(&rt, "clipboard-meta-0")
                .and_then(|entry| entry.text)
                .as_deref(),
            Some("Text")
        );
        assert_eq!(
            element(&rt, "clipboard-meta-2")
                .and_then(|entry| entry.text)
                .as_deref(),
            Some("1920 x 1080")
        );
        let thumb_el = element(&rt, "clipboard-thumb-2").expect("image thumbnail");
        assert!(thumb_el.clips, "the card thumbnail clips to its radius");
        let card = element(&rt, "clipboard-row-2").expect("image card");
        assert!(
            (thumb_el.rect[2] - (card.rect[2] - 32.0)).abs() < 0.6
                && (24.0..=32.0).contains(&thumb_el.rect[3]),
            "thumbnail spans the card width at 28 pt high: {:?}",
            thumb_el.rect
        );

        press(&mut rt, "clipboard-filter-images");
        assert_eq!(rt.state.clipboard_filter, ClipboardFilter::Images);
        assert_eq!(clipboard_row(&rt, 0).as_deref(), Some("Image"));
        assert!(clipboard_row(&rt, 1).is_none());
        press(&mut rt, "clipboard-filter-pinned");
        assert_eq!(rt.state.clipboard_filter, ClipboardFilter::Pinned);
        assert_eq!(clipboard_row(&rt, 0).as_deref(), Some("pinned"));
        assert!(clipboard_row(&rt, 1).is_none());
        press(&mut rt, "clipboard-filter-all");
        press(&mut rt, "clipboard-row-1");
        match rx.try_recv() {
            Ok(ClipboardWrite::Text(text)) => assert_eq!(text, "newest"),
            other => panic!("category row press copies its own entry, got {other:?}"),
        }
        press(&mut rt, "clipboard-pin-1");
        assert!(rx.try_recv().is_err(), "a pin press never copies");
        let newest = rt
            .state
            .clipboard
            .recent(5)
            .find(|entry| entry.text() == Some("newest"))
            .expect("newest entry");
        assert!(
            newest.is_pinned(),
            "the category row pin still toggles by id"
        );
    }

    #[test]
    fn clipboard_categories_apply_in_haze_and_nothing_rows() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        for theme in [Theme::Haze, Theme::Nthing] {
            let mut state = NotchState {
                visibility: Visibility::Open,
                panel: PanelTab::Shelf,
                shelf_section: ShelfSection::Clipboard,
                theme,
                extras: crate::config::Extras {
                    clipboard_categories: true,
                    ..crate::config::Extras::default()
                },
                ..Default::default()
            };
            state.clipboard.push(String::from("older"));
            state.clipboard.push(String::from("pinned"));
            state.clipboard.push(String::from("newer"));
            let pinned_id = state
                .clipboard
                .recent(3)
                .find(|entry| entry.text() == Some("pinned"))
                .expect("pinned fixture")
                .id();
            state.clipboard.toggle_pin(pinned_id);
            let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
            rt.frame(0.0);
            assert_eq!(
                clipboard_row(&rt, 0).as_deref(),
                Some("pinned"),
                "{theme:?} puts pinned entries first"
            );
            let row = element(&rt, "clipboard-row-0").expect("category row");
            assert!(
                (48.0..=56.0).contains(&row.rect[3]),
                "{theme:?} row height {} must sit in 48..=56",
                row.rect[3]
            );
            assert!(element(&rt, "clipboard-meta-0").is_some());
            assert!(rt.find("clipboard-filter-files").is_none());
        }
    }

    #[test]
    fn round16_memory_panel_scene_renders_with_gates_on() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let spec = app_spec();
        let (_, apply) = spec
            .scenes
            .iter()
            .find(|(scene, _)| *scene == "notch-memory-panel")
            .expect("missing notch-memory-panel scene");
        let mut state = NotchState::default();
        apply(&mut state);
        assert!(state.extras.memory_panel);
        assert!(state.extras.storage_cleaner);
        let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.state.extras.memory_panel);
        assert!(element(&rt, "memory-panel-scroll-area").is_some());
        assert!(element(&rt, "memory-panel").is_some());
        assert_eq!(
            element(&rt, "memory-usage")
                .and_then(|entry| entry.text)
                .as_deref(),
            Some("63% RAM")
        );
        for key in [
            "memory-clean",
            "memory-deep-clean",
            "memory-apps",
            "memory-app-0",
            "memory-app-4",
            "memory-storage",
            "storage-scan",
            "storage-clean",
            "memory-notice",
        ] {
            assert!(element(&rt, key).is_some(), "scene mounts {key}");
        }
        assert!(rt.find("memory-app-5").is_none(), "five app rows at most");
    }

    #[test]
    fn round16_shelf_tiles_and_clipboard_categories_scenes_render() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let spec = app_spec();
        for name in ["notch-shelf-tiles", "notch-clipboard-categories"] {
            let (_, apply) = spec
                .scenes
                .iter()
                .find(|(scene, _)| *scene == name)
                .unwrap_or_else(|| panic!("missing scene {name}"));
            let mut state = NotchState::default();
            apply(&mut state);
            let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
            rt.frame(0.0);
            match name {
                "notch-shelf-tiles" => {
                    assert!(rt.state.extras.shelf_tiles);
                    assert_eq!(rt.state.shelf_files.len(), 7);
                    assert!(rt.find("shelf-tile-0").is_some());
                    assert!(rt.find("shelf-file-4").is_some());
                    assert!(rt.find("shelf-tile-5").is_none());
                    assert!(rt.find("shelf-page-next").is_some());
                }
                "notch-clipboard-categories" => {
                    assert!(rt.state.extras.clipboard_categories);
                    assert!(rt.find("clipboard-filter-all").is_some());
                    assert!(rt.find("clipboard-row-0").is_some());
                    assert_eq!(
                        element(&rt, "clipboard-meta-0")
                            .and_then(|entry| entry.text)
                            .as_deref(),
                        Some("1920 x 1080")
                    );
                    assert!(rt.find("clipboard-thumb-0").is_some());
                }
                _ => {}
            }
        }
    }

    #[test]
    fn capture_tab_key_code_and_last_tool_round_trip() {
        assert_eq!(PanelTab::Capture.key(), "capture");
        assert_eq!(PanelTab::from_key("capture"), Some(PanelTab::Capture));
        assert_eq!(PanelTab::Capture.code(), 12);
        assert_eq!(PanelTab::from_code(12), Some(PanelTab::Capture));
        let handle = LastTool::new();
        handle.set(PanelTab::Capture);
        assert_eq!(handle.get(), PanelTab::Capture);
        assert_eq!(LastTool::from_name("capture").get(), PanelTab::Capture);
        // The default tab for every theme is unchanged by the gated tab.
        assert_eq!(PanelTab::default_for(Theme::Ios), PanelTab::Media);
        assert_eq!(PanelTab::default_for(Theme::Material), PanelTab::Timer);
        assert_eq!(PanelTab::default_for(Theme::Haze), PanelTab::Timer);
        assert_eq!(PanelTab::default_for(Theme::Nthing), PanelTab::Timer);
    }

    #[test]
    fn capture_tab_is_hidden_from_every_rail_until_the_gate_is_on() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        for theme in [Theme::Ios, Theme::Material, Theme::Haze, Theme::Nthing] {
            let off = Runtime::new(
                NotchState {
                    visibility: Visibility::Open,
                    theme,
                    ..Default::default()
                },
                view,
                viewport,
                Env::new(true, 1.0),
            );
            let mut off = off;
            off.frame(0.0);
            assert!(
                off.find("tab-capture").is_none(),
                "{theme:?} hides the Capture tab while the gate is off"
            );
            assert!(
                off.find("capture-panel").is_none(),
                "{theme:?} mounts no Capture body while the gate is off"
            );

            let mut state = NotchState {
                visibility: Visibility::Open,
                theme,
                panel: PanelTab::Capture,
                ..Default::default()
            };
            state.extras.capture_tools = true;
            let mut on = Runtime::new(state, view, viewport, Env::new(true, 1.0));
            on.frame(0.0);
            let tab = element(&on, "tab-capture")
                .unwrap_or_else(|| panic!("{theme:?} shows the Capture tab with the gate on"));
            assert_eq!(tab.role, "tab");
            assert_eq!(tab.label.as_deref(), Some("Capture"));
            assert!(tab.focusable, "{theme:?} Capture tab takes focus");
            let shelf = element(&on, "tab-shelf").expect("shelf tab");
            let calc = element(&on, "tab-calculator").expect("calculator tab");
            let gear = element(&on, "open-settings").expect("gear");
            assert!(
                tab.rect[0] >= shelf.rect[0] + shelf.rect[2] - 0.1,
                "{theme:?} Capture follows Shelf"
            );
            assert!(
                tab.rect[0] + tab.rect[2] <= calc.rect[0] + 0.1,
                "{theme:?} Capture sits before Calculator"
            );
            assert!(
                calc.rect[0] + calc.rect[2] <= gear.rect[0] + 0.1,
                "{theme:?} the rail stays clear of the gear"
            );
            assert!(
                on.find("capture-panel").is_some(),
                "{theme:?} mounts the Capture body"
            );
            assert!(on.find("capture-shot").is_some());
            assert!(on.find("capture-snip").is_some());
            assert!(on.find("capture-record").is_some());
            for slot in 0..crate::panel::capture::QUICK_LAUNCH_SLOTS {
                assert!(
                    on.find(&format!("capture-slot-{slot}")).is_some(),
                    "{theme:?} mounts quick-launch slot {slot}"
                );
            }
        }
    }

    #[test]
    fn capture_tab_falls_back_to_the_theme_default_when_the_gate_is_off() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut state = NotchState {
            visibility: Visibility::Open,
            theme: Theme::Ios,
            panel: PanelTab::Capture,
            ..Default::default()
        };
        let mut rt = Runtime::new(state.clone(), view, viewport, Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(
            rt.find("capture-panel").is_none(),
            "a stale Capture selection mounts no Capture body while gated off"
        );
        assert!(
            has_text(&rt, "Nothing playing"),
            "iOS falls back to its default Music tab"
        );

        // poll moves the stale selection to the theme default before recording.
        let mut tx = Tx::default();
        poll(&mut state, 0.0, &mut tx);
        assert_eq!(state.panel, PanelTab::Media);

        // Restoring a remembered capture tool with the gate off also falls back.
        let mut restored = NotchState::default();
        restored.apply_settings(&Settings {
            last_tool: String::from("capture"),
            ..Settings::default()
        });
        assert_eq!(restored.panel, PanelTab::Media);
        let mut restored = NotchState::default();
        restored.apply_settings(&Settings {
            last_tool: String::from("capture"),
            extras: crate::config::Extras {
                capture_tools: true,
                ..crate::config::Extras::default()
            },
            ..Settings::default()
        });
        assert_eq!(restored.panel, PanelTab::Capture);
    }

    #[test]
    fn capture_panel_scene_renders_with_gate_on() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let spec = app_spec();
        let (_, apply) = spec
            .scenes
            .iter()
            .find(|(scene, _)| *scene == "notch-capture-panel")
            .expect("missing notch-capture-panel scene");
        let mut state = NotchState::default();
        apply(&mut state);
        assert!(state.extras.capture_tools);
        assert_eq!(state.panel, PanelTab::Capture);
        let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(element(&rt, "capture-actions").is_some());
        assert_eq!(
            element(&rt, "capture-shot")
                .and_then(|entry| entry.label)
                .as_deref(),
            Some("Screenshot")
        );
        let snip = element(&rt, "capture-snip").expect("snip pill");
        assert!(
            !snip.focusable,
            "Snip is honestly disabled and takes no focus"
        );
        assert!(
            snip.label
                .as_deref()
                .is_some_and(|label| label.contains("Snip is not available yet")),
            "Snip names its honest reason: {:?}",
            snip.label
        );
        let record = element(&rt, "capture-record").expect("record pill");
        assert!(
            !record.focusable,
            "Record is honestly disabled and takes no focus"
        );
        assert!(
            record
                .label
                .as_deref()
                .is_some_and(|label| label.contains("Screen recording is not available yet")),
            "Record names its honest reason: {:?}",
            record.label
        );

        // Four saved links fill the first four slots; the last two stay Add.
        for index in 0..4 {
            let slot = element(&rt, &format!("capture-slot-{index}")).expect("filled slot");
            assert_eq!(slot.role, "button");
            assert!(
                slot.label
                    .as_deref()
                    .is_some_and(|l| l.starts_with("Open "))
            );
        }
        for index in 4..6 {
            let slot = element(&rt, &format!("capture-slot-{index}")).expect("empty slot");
            assert_eq!(slot.label.as_deref(), Some("Add quick launch"));
        }
        assert_eq!(
            element(&rt, "capture-slot-title-0")
                .and_then(|entry| entry.text)
                .as_deref(),
            Some("Rust Docs")
        );

        // Four recent captures with thumbnails and the honest footer line.
        for index in 0..4 {
            assert!(
                element(&rt, &format!("capture-recent-{index}")).is_some(),
                "recent chip {index}"
            );
            assert!(
                element(&rt, &format!("capture-thumb-{index}")).is_some(),
                "recent thumb {index}"
            );
        }
        assert_eq!(
            element(&rt, "capture-notice")
                .and_then(|entry| entry.text)
                .as_deref(),
            Some("Screenshots save to your captures folder")
        );
        assert!(has_text(&rt, "Snip and recording unavailable"));

        // Pressing a filled slot opens its validated URL.
        press(&mut rt, "capture-slot-0");
        let urls = rt.take_url_requests();
        assert!(
            urls.iter().any(|url| url == "https://doc.rust-lang.org"),
            "slot press opens the saved URL: {urls:?}"
        );

        // Pressing a recent chip opens the capture file.
        press(&mut rt, "capture-recent-0");
        let requests = rt.take_path_requests();
        assert!(
            requests
                .iter()
                .any(|request| request.action == openotch_ui::rune::PathAction::Open),
            "recent chip press opens the capture: {requests:?}"
        );

        // Pressing an empty slot opens the Links panel editor to add one.
        press(&mut rt, "capture-slot-4");
        assert_eq!(rt.state.panel, PanelTab::Links);
        assert!(rt.state.links.editing);
    }

    #[test]
    fn capture_screenshot_press_without_a_worker_reports_honestly() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut state = NotchState {
            visibility: Visibility::Open,
            panel: PanelTab::Capture,
            ..Default::default()
        };
        state.extras.capture_tools = true;
        let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
        rt.frame(0.0);
        press(&mut rt, "capture-shot");
        assert!(rt.state.capture.notice_error);
        assert_eq!(
            rt.state.capture.notice.as_deref(),
            Some("Capture service is not running")
        );
        assert_eq!(
            rt.state.capture.busy,
            crate::panel::capture::CaptureBusy::Idle
        );
        assert_eq!(
            element(&rt, "capture-notice")
                .and_then(|entry| entry.text)
                .as_deref(),
            Some("Capture service is not running")
        );
    }

    #[test]
    fn capture_worker_events_update_the_panel_and_busy_state() {
        use openotch_platform::capture::{CaptureCommand, CaptureEvent, CaptureItem};

        let (cmd_tx, cmd_rx) = std::sync::mpsc::sync_channel(4);
        let (ev_tx, ev_rx) = std::sync::mpsc::sync_channel(4);
        let cache = ArtworkCache::detached();
        let mut state = NotchState {
            art_cache: Some(cache),
            ..Default::default()
        };
        state.capture.attach(cmd_tx, ev_rx);
        assert!(state.capture.request_screenshot());
        assert_eq!(cmd_rx.try_recv(), Ok(CaptureCommand::Screenshot));
        assert_eq!(
            state.capture.busy,
            crate::panel::capture::CaptureBusy::Capturing
        );

        ev_tx
            .send(CaptureEvent::Saved {
                name: String::from("shot-20261230-094108.png"),
                recent: vec![CaptureItem {
                    name: String::from("shot-20261230-094108.png"),
                    path: PathBuf::from("shot-20261230-094108.png"),
                    thumb: Some(openotch_platform::capture::CaptureThumb {
                        width: 2,
                        height: 2,
                        rgba: Arc::from(vec![255u8; 16]),
                    }),
                }],
            })
            .expect("send saved");
        assert!(state.capture.drain(&mut state.art_cache));
        assert_eq!(state.capture.busy, crate::panel::capture::CaptureBusy::Idle);
        assert_eq!(state.capture.recent.len(), 1);
        assert!(state.capture.recent[0].thumb.is_some());
        assert_eq!(
            state.capture.notice.as_deref(),
            Some("Saved shot-20261230-094108.png")
        );
        assert!(!state.capture.notice_error);

        assert!(state.capture.request_refresh());
        assert_eq!(cmd_rx.try_recv(), Ok(CaptureCommand::Refresh));
        assert_eq!(
            state.capture.busy,
            crate::panel::capture::CaptureBusy::Refreshing
        );
        ev_tx
            .send(CaptureEvent::Failed {
                operation: openotch_platform::capture::CaptureOperation::Refresh,
                message: String::from("the folder is unavailable"),
            })
            .expect("send failed");
        assert!(state.capture.drain(&mut state.art_cache));
        assert!(state.capture.notice_error);
        assert_eq!(
            state.capture.notice.as_deref(),
            Some("Could not refresh captures: the folder is unavailable")
        );
        assert_eq!(state.capture.busy, crate::panel::capture::CaptureBusy::Idle);

        // Dropping the worker closes the channel: the next drain clears it.
        drop(ev_tx);
        drop(cmd_rx);
        assert!(state.capture.drain(&mut state.art_cache));
        assert!(state.capture.command_tx.is_none());
    }

    #[test]
    fn capture_gate_off_releases_the_worker_without_spawning() {
        let mut state = NotchState::default();
        let (cmd_tx, _cmd_rx) = std::sync::mpsc::sync_channel(1);
        let (_ev_tx, ev_rx) = std::sync::mpsc::sync_channel(1);
        state.capture.attach(cmd_tx, ev_rx);
        let mut tx = Tx::default();
        poll(&mut state, 0.0, &mut tx);
        assert!(
            state.capture.command_tx.is_none(),
            "gate off drops the worker channels"
        );
        let started = std::cell::Cell::new(false);
        let changed = state.capture.ensure_service(false, || {
            started.set(true);
            Err(String::from("must not start"))
        });
        assert!(!started.get(), "gate off never starts a worker");
        assert!(!changed);
    }

    #[test]
    fn round17_redesign_scenes_render() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let spec = app_spec();
        for name in ["notch-shelf-redesign", "notch-clipboard-redesign"] {
            let (_, apply) = spec
                .scenes
                .iter()
                .find(|(scene, _)| *scene == name)
                .unwrap_or_else(|| panic!("missing scene {name}"));
            let mut state = NotchState::default();
            apply(&mut state);
            let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
            rt.frame(0.0);
            match name {
                "notch-shelf-redesign" => {
                    assert!(rt.state.extras.shelf_tiles);
                    assert_eq!(rt.state.shelf_files.len(), 5);
                    assert!(
                        rt.find("shelf-header").is_none(),
                        "tiles use the section row"
                    );
                    assert!(rt.find("shelf-tile-0").is_some());
                    assert!(rt.find("shelf-file-4").is_some());
                    assert!(rt.find("shelf-tile-5").is_none());
                    assert!(
                        rt.find("shelf-page-next").is_none(),
                        "five files fit one page"
                    );
                    assert!(element(&rt, "shelf-clear").is_some());
                    assert!(element(&rt, "shelf-section-files").is_some());
                }
                "notch-clipboard-redesign" => {
                    assert!(rt.state.extras.clipboard_categories);
                    assert_eq!(clipboard_row(&rt, 0).as_deref(), Some("Image"));
                    assert_eq!(
                        element(&rt, "clipboard-meta-0")
                            .and_then(|entry| entry.text)
                            .as_deref(),
                        Some("1022 x 355")
                    );
                    assert!(rt.find("clipboard-thumb-0").is_some());
                    assert!(rt.find("clipboard-row-1").is_some());
                    assert_eq!(
                        element(&rt, "clipboard-filter-pinned")
                            .and_then(|entry| entry.label)
                            .as_deref(),
                        Some("Pinned")
                    );
                    assert!(rt.find("clipboard-clear-icon").is_some());
                }
                _ => {}
            }
        }
    }
}
