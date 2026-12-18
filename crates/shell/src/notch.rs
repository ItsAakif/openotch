//! The notch shell: two silhouettes, visibility, metrics and the view.
//!
//! The Notch sits flush with the top edge and squares its top corners; the
//! Island floats below the edge with an all-round radius. Both open into the
//! same 680 x 360 panel. Hover opens, leaving collapses unless pinned, and a
//! click opens a collapsed notch transiently without pinning it. The view is
//! pure: it reads state and returns an element tree, with no I/O and no direct
//! platform access.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::Sender;
use std::time::Duration;

use openotch_platform::audio::AudioCommand;
use openotch_platform::brightness::{BrightnessCommand, BrightnessSnapshot};
use openotch_platform::clipboard::ClipboardWrite;
use openotch_platform::clock;
use openotch_platform::media::{MediaCommand, MediaSnapshot};
use openotch_platform::notifications::{NotificationCommand, NotificationSnapshot};
use openotch_platform::radios::{RadioCommand, RadioSnapshot};
use openotch_platform::taskbar::AppsCommand;
use openotch_ui::art::ArtworkCache;
use openotch_ui::rune::{
    AppSpec, Color, Cx, El, TextEdit, Tx, WindowHandle, col, el, icon, is_headless, row, text,
};
use openotch_ui::theme::{IconSet, ThemeTokens};
use openotch_ui::{components, fonts, grain, icons_ios, tokens};
use serde::{Deserialize, Serialize};

use crate::audio::AudioState;
use crate::calculator::{self, CalculatorState};
use crate::clipboard::{ClipboardCount, ClipboardFilter, ClipboardHistory};
use crate::config::AccentSource;
use crate::config::{OpenTrigger, ProgressStyle, Theme};
use crate::media::MediaState;
use crate::system::SystemState;
use crate::timer::TimerState;

// The settings contract lives in `config`; the re-export keeps the historical
// `shell::notch::Settings` path working for callers.
pub use crate::config::Settings;

/// Which open-panel tab is showing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PanelTab {
    /// The 25 minute countdown.
    #[default]
    Timer,
    /// Recently copied text.
    Clipboard,
    /// The current Windows media session.
    Media,
    /// CPU, memory and battery for this machine.
    System,
    /// Output volume and mute controls.
    Controls,
    /// The immediate-execution calculator.
    Calculator,
    /// The More drawer: every shipped and planned tool in a 3 x 3 grid.
    More,
    /// The iOS Quick links tab: saved pages in memory.
    Links,
    /// The iOS notification history: bounded, currently no port.
    Notifications,
    /// The iOS Shelf: the drop target, currently no file or LAN port.
    Shelf,
    /// The iOS Calls tab: the mic test and device checks.
    Calls,
    /// Running windows enumerated from the Windows shell.
    Apps,
}

impl PanelTab {
    /// The stable lower-case name persisted as `last_tool`.
    pub const fn key(self) -> &'static str {
        match self {
            PanelTab::Timer => "timer",
            PanelTab::Clipboard => "clipboard",
            PanelTab::Media => "media",
            PanelTab::System => "system",
            PanelTab::Controls => "controls",
            PanelTab::Calculator => "calculator",
            PanelTab::More => "more",
            PanelTab::Links => "links",
            PanelTab::Notifications => "notifications",
            PanelTab::Shelf => "shelf",
            PanelTab::Calls => "calls",
            PanelTab::Apps => "apps",
        }
    }

    /// Resolve a persisted tool name, or `None` for an unknown name.
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "timer" => Some(PanelTab::Timer),
            "clipboard" => Some(PanelTab::Clipboard),
            "media" => Some(PanelTab::Media),
            "system" => Some(PanelTab::System),
            "controls" => Some(PanelTab::Controls),
            "calculator" => Some(PanelTab::Calculator),
            "more" => Some(PanelTab::More),
            // The old iOS names load into their implemented tabs so a saved
            // last-tool choice survives the rename.
            "links" | "globe" => Some(PanelTab::Links),
            "notifications" => Some(PanelTab::Notifications),
            "shelf" | "folder" => Some(PanelTab::Shelf),
            "calls" => Some(PanelTab::Calls),
            "apps" => Some(PanelTab::Apps),
            _ => None,
        }
    }

    /// The stable code shared by [`LastTool`].
    const fn code(self) -> u8 {
        match self {
            PanelTab::Timer => 0,
            PanelTab::Clipboard => 1,
            PanelTab::Media => 2,
            PanelTab::System => 3,
            PanelTab::Controls => 4,
            PanelTab::Calculator => 5,
            PanelTab::More => 6,
            PanelTab::Links => 7,
            PanelTab::Notifications => 8,
            PanelTab::Shelf => 9,
            PanelTab::Calls => 10,
            PanelTab::Apps => 11,
        }
    }

    /// Resolve a shared-memory code.
    fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(PanelTab::Timer),
            1 => Some(PanelTab::Clipboard),
            2 => Some(PanelTab::Media),
            3 => Some(PanelTab::System),
            4 => Some(PanelTab::Controls),
            5 => Some(PanelTab::Calculator),
            6 => Some(PanelTab::More),
            7 => Some(PanelTab::Links),
            8 => Some(PanelTab::Notifications),
            9 => Some(PanelTab::Shelf),
            10 => Some(PanelTab::Calls),
            11 => Some(PanelTab::Apps),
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

/// What the shape reacts to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotchEvent {
    /// The pointer entered (`true`) or left (`false`) the shape after Rune's hover delays.
    Hover(bool),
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
    /// The 25 minute countdown shown in the open panel.
    pub timer: TimerState,
    /// The text clipboard history shown in the Clipboard tab.
    pub clipboard: ClipboardHistory,
    /// Which clipboard filter the Clipboard tab shows.
    pub clipboard_filter: ClipboardFilter,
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
    /// The battery charge shown in the iOS collapsed bar, or `None` when absent.
    pub battery_percent: Option<u8>,
    /// Whether the iOS collapsed bar's battery is charging, when known.
    pub battery_charging: Option<bool>,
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
    /// The in-memory Quick links cards and their inline address field.
    pub links: crate::panel::links::LinkBook,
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
            system: SystemState::default(),
            battery_percent: None,
            battery_charging: None,
            audio: AudioState::default(),
            brightness: BrightnessSnapshot::empty(),
            radios: RadioSnapshot::empty(),
            calculator: CalculatorState::default(),
            panel: PanelTab::default_for(Theme::default()),
            links: crate::panel::links::LinkBook::default(),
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
                surface: self.surface.base(),
                raised: self.surface.raised(),
                hover: self.surface.hover(),
                selected: tokens::PILL_BONE,
                on_selected: tokens::PILL_INK,
                accent: self.accent,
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
        // tool still wins, so a remembered choice is never overridden.
        let stored = PanelTab::from_key(&settings.last_tool).unwrap_or_default();
        let tab = if stored == PanelTab::Timer {
            PanelTab::default_for(settings.theme)
        } else {
            stored
        };
        self.last_tool.set(tab);
        self.clipboard.set_limit(settings.clipboard_limit);
        if !self.nothing_name_editing {
            self.nothing_name = TextEdit::new(settings.nothing_name.clone());
        }
        self.settings.clone_from(settings);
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

    /// Record the system battery for the iOS collapsed bar.
    ///
    /// Called on the clock's minute wake, so the bar never samples the battery
    /// on its own. Returns whether the visible pill changed.
    pub fn set_battery(&mut self, percent: Option<u8>, charging: Option<bool>) -> bool {
        if self.battery_percent == percent && self.battery_charging == charging {
            return false;
        }
        self.battery_percent = percent;
        self.battery_charging = charging;
        true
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
/// [`NotchEvent::Toggle`], which never leaves the notch hidden.
pub fn step(state: &mut NotchState, event: NotchEvent) -> bool {
    let before = state.visibility;
    match event {
        // Click mode previews nothing on hover; a press still opens the notch
        // transiently.
        NotchEvent::Hover(true) if state.open_on == OpenTrigger::Hover => {
            state.visibility = Visibility::Open;
        }
        NotchEvent::Hover(true) => {}
        // A pinned surface stays open when the pointer leaves; unpinning lets the
        // next leave decide, and unpinning while the pointer is inside stays open.
        NotchEvent::Hover(false) if !state.pinned => state.visibility = Visibility::Collapsed,
        NotchEvent::Hover(false) => {}
        // A shape press opens a collapsed notch without pinning it; while open
        // it is a no-op. Leaving or the shortcut still collapses it as usual.
        NotchEvent::Press if state.visibility == Visibility::Collapsed => {
            state.visibility = Visibility::Open;
        }
        NotchEvent::Press => {}
        // The shortcut is an explicit open/collapse, not a pin: it always
        // produces a visible change and clears a stale pin so a collapsed
        // notch cannot be held open by one.
        NotchEvent::Toggle => {
            state.pinned = false;
            state.visibility = match state.visibility {
                Visibility::Collapsed => Visibility::Open,
                Visibility::Open => Visibility::Collapsed,
            };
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
        return false;
    }
    state.visibility = Visibility::Collapsed;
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

/// Read the local clock, step the timer, refresh media, and re-arm the next wake.
///
/// Headless runs render fixed snapshots, so they stay on the deterministic
/// `9:41` clock and a paused 25:00 timer and schedule nothing. A running timer
/// wakes at its next whole-second boundary; a paused one arms no timer wake, so
/// the only remaining wake is the clock's minute. Seconds `0` waits a full 60
/// seconds rather than spinning on the boundary.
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
pub fn poll(state: &mut NotchState, t: f64, tx: &mut Tx) -> bool {
    if is_headless() {
        return false;
    }
    let (hour, minute, second) = clock::now_hms();
    let clock_changed = set_clock_hms(state, hour, minute, second);
    let mut changed = clock_changed;
    if clock_changed {
        // The date and the iOS battery ride the minute wake; no extra timer.
        state.date_label = clock::today_label();
        if matches!(state.theme, Theme::Ios) {
            let (percent, charging) = openotch_platform::system::battery();
            changed |= state.set_battery(percent, charging);
        }
    }
    changed |= state.timer.tick(t);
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
    if let Some(started_at) = state.timer.started_at
        && state.timer.is_running()
    {
        // The label rounds up, so it changes when the fraction crosses an
        // integer: wake then, not on a fixed one-second grid.
        let remaining = (state.timer.remaining_at_start - (t - started_at)).max(0.0);
        let seconds = if remaining > 0.0 {
            remaining - (remaining.ceil() - 1.0)
        } else {
            0.0
        };
        tx.wake_after(Duration::from_secs_f64(seconds.max(0.001)));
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

/// The collapsed bar's content: the plain clock for Material and Haze, the
/// clock and battery pill for iOS.
fn collapsed_content(state: &NotchState) -> El {
    let theme = state.theme_tokens();
    match theme.icon_set {
        IconSet::Material | IconSet::Haze => col().child(
            text(state.clock_label.clone())
                .key("clock")
                .font(theme.type_scale.clock)
                .color(theme.outline),
        ),
        IconSet::Nothing => {
            let clock = text(state.clock_label.clone())
                .key("clock")
                .font(tokens::NOTHING_CLOCK_TEXT)
                .color(tokens::NOTHING_TEXT);
            if state.media.available && state.media.playing {
                row()
                    .gap(6.0)
                    .items_center()
                    .child(el().size(5.0, 5.0).radius(2.5).fill(tokens::NOTHING_ACCENT))
                    .child(clock)
            } else {
                col().child(clock)
            }
        }
        IconSet::Ios => ios_collapsed_bar(state),
    }
}

/// The iOS collapsed bar: `h:mm AM/PM` on the left and a green battery pill on
/// the right. With no battery the clock stays alone and centred.
fn ios_collapsed_bar(state: &NotchState) -> El {
    let clock = text(state.clock_ampm.clone())
        .key("clock")
        .font(tokens::IOS_CLOCK_TEXT)
        .color(tokens::TEXT_PRIMARY);
    let Some(percent) = state.battery_percent else {
        return col().child(clock);
    };
    let glyph = if state.battery_charging == Some(true) {
        &icons_ios::BATTERY_CHARGING_ICON
    } else {
        &icons_ios::BATTERY_ICON
    };
    row()
        .w_full()
        .h_full()
        .px(tokens::IOS_BAR_PADDING)
        .gap(tokens::IOS_BAR_GAP)
        .items_center()
        .justify_between()
        .child(clock)
        .child(
            row()
                .gap(tokens::IOS_BAR_GAP)
                .items_center()
                .child(
                    icon(glyph, tokens::IOS_BATTERY_GLYPH)
                        .key("battery-icon")
                        .color(tokens::ACCENT_GREEN),
                )
                .child(
                    text(format!("{percent}%"))
                        .key("battery")
                        .font(tokens::IOS_BATTERY_TEXT)
                        .color(tokens::TEXT_SECONDARY),
                ),
        )
}

/// Build the notch view for the full-display transparent surface.
pub fn view(state: &NotchState, cx: &mut Cx<NotchState>) -> El {
    let reduce_motion = state.reduce_motion;
    cx.reduced_motion(reduce_motion);
    let metrics = metrics(state.shape, state.visibility);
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
    let material = !matches!(state.theme, Theme::Ios);
    let nothing = state.theme == Theme::Nthing;
    // Material and Haze share the sheet light model. iOS keeps its measured
    // glass rim and Nothing its hairline, so both stay untouched.
    let lit = matches!(state.theme, Theme::Material | Theme::Haze);
    let mut shape = el()
        .key("notch")
        .size(metrics.width, metrics.height)
        // Only this element is a native input region. With OverlayInput::Regions
        // every click outside it passes through the full-display host.
        .hit()
        .fill(if glass.is_some() { Color::TRANSPARENT } else { body_fill })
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
    if glass.is_none() {
        // A vertical body gradient carries the painted surface. iOS adds its
        // measured rim and inner band; Material and Haze add the shared sheet
        // light model below, while Nothing keeps its flat hairline body.
        shape = shape.gradient(body_top, body_bottom);
    }
    if lit {
        shape = shape.border_gradient(
            tokens::PANEL_EDGE_WIDTH,
            tokens::PANEL_EDGE_TOP,
            tokens::PANEL_EDGE_BOTTOM,
        );
        // The contact shadow reads as a plate/step under the 28 pt collapsed
        // bar, so only the open sheet casts it. Collapsed keeps the rim and
        // crown light, leaving the pill silhouette and nothing below it.
        if state.visibility == Visibility::Open {
            shape = shape.box_shadow(tokens::PANEL_DROP_SHADOW);
        }
        shape = shape.box_shadow(tokens::PANEL_CROWN_LIGHT);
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
    // The static Haze grain sits under every other layer; it never animates and
    // adds no per-frame work. Keep it beneath the media cover so the bleed stays
    // a clean image, and clip it to the same silhouette as the content.
    if state.theme == Theme::Haze {
        let layer = grain::grain_layer().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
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
    if material {
        shape = shape.child(content);
    } else {
        shape = shape.child(edge_inner(state.shape, metrics)).child(content);
    }

    if state.visibility == Visibility::Collapsed
        && let Some(progress) = collapsed_progress(state, metrics)
    {
        shape = shape.child(progress);
    }

    let shape = match state.shape {
        Shape::Notch if nothing => shape
            .border(tokens::NOTHING_HAIRLINE_WIDTH, tokens::NOTHING_HAIRLINE)
            .corners([0.0, 0.0, metrics.radius, metrics.radius]),
        Shape::Notch if lit => shape.corners([0.0, 0.0, metrics.radius, metrics.radius]),
        Shape::Notch => shape
            .border(tokens::NOTCH_RIM_WIDTH, tokens::NOTCH_RIM)
            .corners([0.0, 0.0, metrics.radius, metrics.radius]),
        Shape::Island if nothing => shape
            .border(tokens::NOTHING_HAIRLINE_WIDTH, tokens::NOTHING_HAIRLINE)
            .radius(metrics.radius),
        Shape::Island if lit => shape.radius(metrics.radius),
        Shape::Island => shape
            .border(tokens::ISLAND_RIM_WIDTH, tokens::ISLAND_RIM)
            .radius(metrics.radius),
    };

    col()
        .w_full()
        .h_full()
        .items_center()
        .justify_start()
        .pt(metrics.top_gap)
        .child(shape)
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
                    .fill(state.accent),
            ),
    )
}

/// The inner edge band, drawn as a pinned ring inside the shape's own rim.
///
/// The Island reads as glass: a desaturated 4 pt band inside its 2 pt bone rim.
/// The Notch reads as a flush bar: a 1 pt bone highlight inside its 1 pt dark
/// rim. The band takes no layout space, so the silhouette never grows.
fn edge_inner(shape: Shape, metrics: NotchMetrics) -> El {
    match shape {
        Shape::Island => el()
            .key("notch-inner")
            .pin(
                Some(tokens::ISLAND_RIM_WIDTH),
                Some(tokens::ISLAND_RIM_WIDTH),
                Some(tokens::ISLAND_RIM_WIDTH),
                Some(tokens::ISLAND_RIM_WIDTH),
            )
            .radius((metrics.radius - tokens::ISLAND_RIM_WIDTH).max(0.0))
            .border(tokens::ISLAND_BAND_WIDTH, tokens::ISLAND_BAND),
        Shape::Notch => el()
            .key("notch-inner")
            .pin(
                Some(tokens::NOTCH_RIM_WIDTH),
                Some(tokens::NOTCH_RIM_WIDTH),
                Some(tokens::NOTCH_RIM_WIDTH),
                Some(tokens::NOTCH_RIM_WIDTH),
            )
            .corners([
                0.0,
                0.0,
                (metrics.radius - tokens::NOTCH_RIM_WIDTH).max(0.0),
                (metrics.radius - tokens::NOTCH_RIM_WIDTH).max(0.0),
            ])
            .border(tokens::NOTCH_INNER_WIDTH, tokens::NOTCH_INNER),
    }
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

/// Configure one headless clipboard scene with three image entries.
///
/// The DIB bytes are opaque fixtures; the panel only reads dimensions and the
/// uploaded 32x32 thumbnail, while a live row press would send the exact bytes.
/// Three rows is the panel maximum, so the scene also proves the list fits above
/// the footer without painting past the silhouette.
fn clipboard_images_scene(state: &mut NotchState, shape: Shape) {
    state.shape = shape;
    state.visibility = Visibility::Open;
    state.pinned = false;
    state.panel = PanelTab::Clipboard;
    state.clipboard.clear();
    state.clipboard_filter = ClipboardFilter::All;
    state.clock_label = "9:41".to_string();
    state.clock_hhmm = u16::MAX;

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

/// Configure one headless clipboard scene with a pinned image and two text
/// entries, showing only the pinned image under the Pinned filter.
fn clipboard_pinned_scene(state: &mut NotchState, shape: Shape) {
    state.shape = shape;
    state.visibility = Visibility::Open;
    state.pinned = false;
    state.panel = PanelTab::Clipboard;
    state.clipboard.clear();
    state.clipboard_filter = ClipboardFilter::Pinned;
    state.clock_label = "9:41".to_string();
    state.clock_hhmm = u16::MAX;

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
    state.settings.material_dynamic = false;
    state.settings.accent_source = AccentSource::Windows;
}

/// The honest reason shown by the headless notification scenes.
///
/// No worker runs in a snapshot render, so the scene shows the denied state
/// instead of a fabricated list.
const HEADLESS_NOTIFICATIONS: &str =
    "Windows notification access is unavailable in this headless scene";

/// The Rune application specification, including every snapshot scene.
pub fn app_spec() -> AppSpec<NotchState> {
    AppSpec {
        scenes: &[
            ("notch-collapsed", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Collapsed;
                s.pinned = false;
                s.clock_label = "9:41".to_string();
                s.clock_ampm = "9:41 AM".to_string();
                s.clock_hhmm = u16::MAX;
                s.battery_percent = Some(100);
                s.battery_charging = Some(true);
            }),
            ("notch-open", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Timer;
                s.clipboard.clear();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("island-collapsed", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Collapsed;
                s.pinned = false;
                s.clock_label = "9:41".to_string();
                s.clock_ampm = "9:41 AM".to_string();
                s.clock_hhmm = u16::MAX;
                s.battery_percent = Some(100);
                s.battery_charging = Some(true);
            }),
            ("island-open", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Timer;
                s.clipboard.clear();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("notch-graphite", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Timer;
                s.surface = Surface::Graphite;
                s.clipboard.clear();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("notch-glass", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Timer;
                s.surface = Surface::Glass;
                s.clipboard.clear();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("island-graphite", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Timer;
                s.surface = Surface::Graphite;
                s.clipboard.clear();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("island-glass", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Timer;
                s.surface = Surface::Glass;
                s.clipboard.clear();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("notch-clipboard", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Clipboard;
                s.clipboard.clear();
                s.clipboard_filter = ClipboardFilter::All;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("island-clipboard", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Clipboard;
                s.clipboard.clear();
                s.clipboard_filter = ClipboardFilter::All;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("notch-clipboard-images", |s| {
                clipboard_images_scene(s, Shape::Notch);
            }),
            ("island-clipboard-images", |s| {
                clipboard_images_scene(s, Shape::Island);
            }),
            ("notch-clipboard-pinned", |s| {
                clipboard_pinned_scene(s, Shape::Notch);
            }),
            ("island-clipboard-pinned", |s| {
                clipboard_pinned_scene(s, Shape::Island);
            }),
            ("notch-media", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Media;
                s.media = MediaState::default();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("island-media", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Media;
                s.media = MediaState::default();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("notch-media-playing", |s| {
                media_scene(s, Shape::Notch, Visibility::Open);
            }),
            ("island-media-playing", |s| {
                media_scene(s, Shape::Island, Visibility::Open);
            }),
            ("notch-media-segments", |s| {
                media_scene(s, Shape::Notch, Visibility::Open);
                s.media_progress = ProgressStyle::Segments;
            }),
            ("island-media-segments", |s| {
                media_scene(s, Shape::Island, Visibility::Open);
                s.media_progress = ProgressStyle::Segments;
            }),
            ("notch-media-seek", |s| {
                media_scene(s, Shape::Notch, Visibility::Open);
                s.media_scrub = Some(0.65);
            }),
            ("island-media-seek", |s| {
                media_scene(s, Shape::Island, Visibility::Open);
                s.media_scrub = Some(0.65);
            }),
            ("notch-media-collapsed", |s| {
                media_scene(s, Shape::Notch, Visibility::Collapsed);
            }),
            ("island-media-collapsed", |s| {
                media_scene(s, Shape::Island, Visibility::Collapsed);
            }),
            ("notch-system", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::System;
                s.system = SystemState::default();
                s.system_next_sample = 0.0;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("island-system", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::System;
                s.system = SystemState::default();
                s.system_next_sample = 0.0;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("notch-controls", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Controls;
                s.audio = AudioState::default();
                s.audio_next_refresh = 0.0;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("island-controls", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Controls;
                s.audio = AudioState::default();
                s.audio_next_refresh = 0.0;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("notch-controls-bright", |s| {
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
            ("island-controls-bright", |s| {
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
            ("notch-controls-radio", |s| {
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
            ("island-controls-radio", |s| {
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
            ("notch-calc", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Calculator;
                s.calculator = CalculatorState::default();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("island-calc", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Calculator;
                s.calculator = CalculatorState::default();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("notch-more", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::More;
                s.clipboard.clear();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("island-more", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::More;
                s.clipboard.clear();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("notch-links", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Links;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("island-links", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Links;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("notch-shelf", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Shelf;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("island-shelf", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Shelf;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("notch-calls", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Calls;
                s.audio = AudioState::default();
                s.audio_next_refresh = 0.0;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("island-calls", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Calls;
                s.audio = AudioState::default();
                s.audio_next_refresh = 0.0;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("notch-notifications", |s| {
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
            ("island-notifications", |s| {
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
            ("notch-collapsed-material", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Collapsed;
                s.pinned = false;
                s.theme = Theme::Material;
                s.surface = Surface::Black;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("notch-timer-material", |s| {
                material_scene(s, PanelTab::Timer);
            }),
            ("notch-clipboard-material", |s| {
                material_scene(s, PanelTab::Clipboard);
                s.clipboard.clear();
                s.clipboard_filter = ClipboardFilter::All;
            }),
            ("notch-clipboard-images-material", |s| {
                clipboard_images_scene(s, Shape::Notch);
                s.theme = Theme::Material;
                s.surface = Surface::Black;
                s.settings.material_dynamic = false;
            }),
            ("notch-media-material", |s| {
                material_scene(s, PanelTab::Media);
                s.media = MediaState::default();
                s.media_progress = ProgressStyle::Line;
            }),
            ("notch-media-playing-material", |s| {
                media_scene(s, Shape::Notch, Visibility::Open);
                s.theme = Theme::Material;
                s.surface = Surface::Black;
                s.settings.material_dynamic = false;
            }),
            ("notch-system-material", |s| {
                material_scene(s, PanelTab::System);
                s.system = SystemState::default();
                s.system_next_sample = 0.0;
            }),
            ("notch-controls-material", |s| {
                material_scene(s, PanelTab::Controls);
                reference_controls(s);
            }),
            ("island-controls-material", |s| {
                material_scene(s, PanelTab::Controls);
                s.shape = Shape::Island;
                reference_controls(s);
            }),
            ("notch-controls-material-tint", |s| {
                material_scene(s, PanelTab::Controls);
                s.accent = tokens::ACCENT_AMBER;
                s.settings.material_dynamic = true;
                reference_controls(s);
            }),
            ("notch-calc-material", |s| {
                material_scene(s, PanelTab::Calculator);
                s.calculator = CalculatorState::default();
            }),
            ("notch-more-material", |s| {
                material_scene(s, PanelTab::More);
                s.clipboard.clear();
            }),
            ("notch-links-material", |s| {
                material_scene(s, PanelTab::Links);
            }),
            ("notch-shelf-material", |s| {
                material_scene(s, PanelTab::Shelf);
            }),
            ("notch-calls-material", |s| {
                material_scene(s, PanelTab::Calls);
                s.audio = AudioState {
                    volume_percent: 62,
                    muted: false,
                    available: true,
                    has_sample: true,
                };
                s.audio_next_refresh = 0.0;
            }),
            ("notch-notifications-material", |s| {
                material_scene(s, PanelTab::Notifications);
                s.notifications =
                    crate::panel::notifications::NotificationFeed::denied(HEADLESS_NOTIFICATIONS);
                s.notifications_clock_times = false;
                s.notifications_tx = None;
                s.notifications_next_refresh = 0.0;
            }),
            // Haze bento skin scenes. The iOS and Material scenes above keep
            // their exact bytes; these set the Haze theme explicitly.
            ("notch-collapsed-haze", |s| {
                haze_collapsed(s);
            }),
            ("notch-timer-haze", |s| {
                haze_scene(s, PanelTab::Timer);
            }),
            ("notch-clipboard-haze", |s| {
                haze_scene(s, PanelTab::Clipboard);
                s.clipboard.clear();
                s.clipboard_filter = ClipboardFilter::All;
            }),
            ("notch-clipboard-images-haze", |s| {
                clipboard_images_scene(s, Shape::Notch);
                s.theme = Theme::Haze;
                s.surface = Surface::Black;
                s.settings.material_dynamic = false;
                s.settings.accent_source = AccentSource::Windows;
            }),
            ("notch-media-haze", |s| {
                haze_scene(s, PanelTab::Media);
                s.media = MediaState::default();
                s.media_progress = ProgressStyle::Line;
            }),
            ("notch-media-playing-haze", |s| {
                media_scene(s, Shape::Notch, Visibility::Open);
                s.theme = Theme::Haze;
                s.surface = Surface::Black;
                s.settings.material_dynamic = false;
                s.settings.accent_source = AccentSource::Windows;
            }),
            ("notch-system-haze", |s| {
                haze_scene(s, PanelTab::System);
                s.system = SystemState::default();
                s.system_next_sample = 0.0;
            }),
            ("notch-controls-haze", |s| {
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
            ("notch-controls-haze-tint", |s| {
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
            ("notch-calc-haze", |s| {
                haze_scene(s, PanelTab::Calculator);
                s.calculator = CalculatorState::default();
            }),
            ("notch-more-haze", |s| {
                haze_scene(s, PanelTab::More);
                s.clipboard.clear();
            }),
            ("notch-links-haze", |s| {
                haze_scene(s, PanelTab::Links);
            }),
            ("notch-shelf-haze", |s| {
                haze_scene(s, PanelTab::Shelf);
            }),
            ("notch-calls-haze", |s| {
                haze_scene(s, PanelTab::Calls);
                s.audio = AudioState {
                    volume_percent: 62,
                    muted: false,
                    available: true,
                    has_sample: true,
                };
                s.audio_next_refresh = 0.0;
            }),
            ("notch-notifications-haze", |s| {
                haze_scene(s, PanelTab::Notifications);
                s.notifications =
                    crate::panel::notifications::NotificationFeed::denied(HEADLESS_NOTIFICATIONS);
                s.notifications_clock_times = false;
                s.notifications_tx = None;
                s.notifications_next_refresh = 0.0;
            }),
            // Nothing skin scenes. The iOS, Material and Haze scenes above keep
            // their exact bytes; these set the Nothing theme explicitly.
            ("notch-collapsed-nothing", |s| {
                nothing_collapsed(s);
            }),
            ("notch-timer-nothing", |s| {
                nothing_scene(s, PanelTab::Timer);
            }),
            ("notch-clipboard-nothing", |s| {
                nothing_scene(s, PanelTab::Clipboard);
                s.clipboard.clear();
                s.clipboard_filter = ClipboardFilter::All;
            }),
            ("notch-clipboard-images-nothing", |s| {
                clipboard_images_scene(s, Shape::Notch);
                s.theme = Theme::Nthing;
                s.surface = Surface::Black;
                s.settings.material_dynamic = false;
                s.settings.accent_source = AccentSource::Windows;
            }),
            ("notch-media-nothing", |s| {
                nothing_scene(s, PanelTab::Media);
                s.media = MediaState::default();
                s.media_progress = ProgressStyle::Line;
            }),
            ("notch-media-playing-nothing", |s| {
                media_scene(s, Shape::Notch, Visibility::Open);
                s.theme = Theme::Nthing;
                s.surface = Surface::Black;
                s.settings.material_dynamic = false;
                s.settings.accent_source = AccentSource::Windows;
            }),
            ("notch-system-nothing", |s| {
                nothing_scene(s, PanelTab::System);
                s.system = SystemState::default();
                s.system_next_sample = 0.0;
            }),
            ("notch-controls-nothing", |s| {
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
            ("notch-controls-nothing-accent", |s| {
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
            ("notch-calc-nothing", |s| {
                nothing_scene(s, PanelTab::Calculator);
                s.calculator = CalculatorState::default();
            }),
            ("notch-more-nothing", |s| {
                nothing_scene(s, PanelTab::More);
                s.clipboard.clear();
            }),
            ("notch-links-nothing", |s| {
                nothing_scene(s, PanelTab::Links);
            }),
            ("notch-shelf-nothing", |s| {
                nothing_scene(s, PanelTab::Shelf);
            }),
            ("notch-calls-nothing", |s| {
                nothing_scene(s, PanelTab::Calls);
                s.audio = AudioState {
                    volume_percent: 62,
                    muted: false,
                    available: true,
                    has_sample: true,
                };
                s.audio_next_refresh = 0.0;
            }),
            ("notch-notifications-nothing", |s| {
                nothing_scene(s, PanelTab::Notifications);
                s.notifications =
                    crate::panel::notifications::NotificationFeed::denied(HEADLESS_NOTIFICATIONS);
                s.notifications_clock_times = false;
                s.notifications_tx = None;
                s.notifications_next_refresh = 0.0;
            }),
            // Stage A Apps scenes: the same deterministic fixture under every
            // theme, so the four baselines differ only by the theme language.
            ("notch-apps-ios", |s| {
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
            ("notch-apps-material", |s| {
                material_scene(s, PanelTab::Apps);
                s.apps = crate::panel::apps::AppsState::fixture();
            }),
            ("notch-apps-haze", |s| {
                haze_scene(s, PanelTab::Apps);
                s.apps = crate::panel::apps::AppsState::fixture();
            }),
            ("notch-apps-nothing", |s| {
                nothing_scene(s, PanelTab::Apps);
                s.apps = crate::panel::apps::AppsState::fixture();
            }),
            // Older scene names keep working as Notch aliases.
            ("collapsed", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Collapsed;
                s.pinned = false;
                s.clock_label = "9:41".to_string();
                s.clock_ampm = "9:41 AM".to_string();
                s.clock_hhmm = u16::MAX;
                s.battery_percent = Some(100);
                s.battery_charging = Some(true);
            }),
            ("open", |s| {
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
    fn shape_uses_the_measured_rim_and_inner_band() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        for (shape, rim, inner) in [
            (Shape::Notch, tokens::NOTCH_RIM, tokens::NOTCH_INNER),
            (Shape::Island, tokens::ISLAND_RIM, tokens::ISLAND_BAND),
        ] {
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
                notch.border_color,
                Some(rim),
                "{shape:?} must use its measured outer rim"
            );

            let band = rt
                .elements()
                .into_iter()
                .find(|element| element.key.as_deref() == Some("notch-inner"))
                .expect("the inner band lays out");
            assert_eq!(
                band.border_color,
                Some(inner),
                "{shape:?} must draw its inner edge band"
            );
            assert!(
                band.rect[2] <= notch.rect[2] && band.rect[3] <= notch.rect[3],
                "{shape:?} band {:?} must stay inside the shape {:?}",
                band.rect,
                notch.rect
            );
            assert!(
                rt.find("notch-lip").is_none(),
                "{shape:?} must not draw the old top lip"
            );
        }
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
                taskbar_tray: false,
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
            rt.find("tab-clipboard").is_some(),
            "open scene must contain the Clipboard tab"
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
            (ring.rect[2] - 88.0).abs() < 0.5 && (ring.rect[3] - 88.0).abs() < 0.5,
            "the ring must be the compact 88 pt box, got {:?}",
            ring.rect
        );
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
            ("tab-clipboard", "Clipboard"),
            ("tab-calculator", "Calculator"),
            ("tab-controls", "Controls"),
            ("tab-more", "More"),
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

    #[test]
    fn more_tab_grid_fits_six_tools_and_three_planned_tiles() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                panel: PanelTab::More,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        // The seven shipped tools are pressable buttons, 148 x 40 each.
        for (key, label) in [
            ("more-timer", "Timer"),
            ("more-clipboard", "Clipboard"),
            ("more-media", "Media"),
            ("more-system", "System"),
            ("more-controls", "Controls"),
            ("more-calculator", "Calculator"),
            ("more-apps", "Apps"),
        ] {
            let tile = element(&rt, key).unwrap_or_else(|| panic!("missing {key}"));
            assert_eq!(tile.role, "button", "{key} must be a button");
            assert_eq!(tile.label.as_deref(), Some(label), "{key} accessible name");
            assert!(tile.focusable, "{key} must be keyboard focusable");
            assert!(
                (tile.rect[2] - 148.0).abs() < 0.5 && (tile.rect[3] - 40.0).abs() < 0.5,
                "{key} must be a 148 x 40 tile, got {:?}",
                tile.rect
            );
            let text = rt
                .elements()
                .into_iter()
                .find(|candidate| candidate.text.as_deref() == Some(label))
                .unwrap_or_else(|| panic!("{key} must draw its label"));
            assert!(!text.text_cut, "{key} label must not be clipped");
        }

        // The two planned tools are muted, keep their accessible name and
        // show no explanatory copy.
        for (key, label) in [("more-files", "Files"), ("more-calendar", "Calendar")] {
            let tile = element(&rt, key).unwrap_or_else(|| panic!("missing {key}"));
            assert_eq!(tile.role, "button", "{key} keeps an accessible role");
            assert_eq!(tile.label.as_deref(), Some(label));
            assert!(!tile.focusable, "{key} must take no focus");
            assert!(has_text(&rt, label), "{key} must show {label}");
            assert!(
                !rt.elements()
                    .iter()
                    .any(|candidate| candidate.text.as_deref() == Some("not built")),
                "{key} must carry no explanatory copy"
            );
        }

        // A planned tile press is inert and never pins the notch.
        press(&mut rt, "more-files");
        assert_eq!(rt.state.panel, PanelTab::More);
        assert!(!rt.state.pinned, "a planned tile press must not pin");

        // A shipped tile switches the panel to that tab.
        press(&mut rt, "more-timer");
        assert_eq!(rt.state.panel, PanelTab::Timer);
        assert!(rt.find("timer-value").is_some());

        // Apps is reachable from the More grid, not from the ten-tab rail.
        press(&mut rt, "tab-more");
        press(&mut rt, "more-apps");
        assert_eq!(rt.state.panel, PanelTab::Apps);
        assert!(rt.find("apps-empty").is_some());
    }

    #[test]
    fn more_planned_tiles_stay_40_pt_at_150_percent() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                panel: PanelTab::More,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.5),
        );
        rt.frame(0.0);

        for key in ["more-files", "more-calendar"] {
            let tile = element(&rt, key).unwrap_or_else(|| panic!("missing {key}"));
            assert!(
                (tile.rect[3] - 40.0).abs() < 0.5,
                "{key} stays 40 pt tall at 150%, got {}",
                tile.rect[3]
            );
        }
    }

    #[test]
    fn more_tab_sits_between_calculator_and_the_gear() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                panel: PanelTab::More,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        let more_tab = element(&rt, "tab-more").expect("the rail must draw the More tab");
        assert_eq!(more_tab.role, "tab");
        assert_eq!(more_tab.label.as_deref(), Some("More"));
        assert!(more_tab.focusable);

        let calculator = rt.find("tab-calculator").expect("calculator tab");
        let more = rt.find("tab-more").expect("more tab");
        let gear = rt.find("open-settings").expect("settings gear");
        assert!(
            calculator.0 < more.0 && more.0 < gear.0,
            "rail order must be Calculator < More < gear, got {calculator:?} {more:?} {gear:?}"
        );
        assert_eq!(rt.state.panel, PanelTab::More);
        assert!(
            rt.find("more-timer").is_some() && rt.find("timer-value").is_none(),
            "the More tab must be the mounted pane"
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
    fn clipboard_tab_switches_from_empty_state_to_rows_and_clears() {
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

        let (x, y) = rt.find("tab-clipboard").expect("clipboard tab");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.panel, PanelTab::Clipboard);
        assert!(!rt.state.pinned, "a tab press must not pin the shape");
        assert!(
            rt.find("timer-value").is_none(),
            "the Timer pane is unmounted"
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
            panel: PanelTab::Clipboard,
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
        assert_eq!(rt.state.panel, PanelTab::Clipboard);
    }

    #[test]
    fn clipboard_image_row_shows_a_thumbnail_and_copies_the_original_dib() {
        let (tx, rx) = std::sync::mpsc::channel();
        let cache = ArtworkCache::detached();
        let thumb = cache.upload(32, 32, Arc::from(vec![0u8; 32 * 32 * 4]));
        let dib: Arc<[u8]> = Arc::from(vec![7u8; 96]);
        let mut state = NotchState {
            visibility: Visibility::Open,
            panel: PanelTab::Clipboard,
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
            panel: PanelTab::Clipboard,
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
            panel: PanelTab::Clipboard,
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
            Some(tokens::PILL_BONE),
            "All starts selected on the neutral bone fill"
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

        // System is no longer a rail slot; it opens from the More drawer.
        let (x, y) = rt.find("tab-more").expect("more tab");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        let (x, y) = rt.find("more-system").expect("system tile");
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

        // A remembered non-default tool is never overridden.
        let mut remembered = NotchState::default();
        remembered.apply_settings(&Settings {
            last_tool: String::from("clipboard"),
            ..Settings::default()
        });
        assert_eq!(remembered.panel, PanelTab::Clipboard);
    }

    #[test]
    fn a_committed_tab_change_writes_once_and_only_when_remembered() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut state = NotchState {
            remember_last_tool: false,
            settings_tx: Some(tx),
            ..NotchState::default()
        };
        state.panel = PanelTab::Clipboard;
        state.record_last_tool();
        assert!(
            rx.try_recv().is_err(),
            "off stops the disk write and leaves the tab"
        );
        assert_eq!(state.panel, PanelTab::Clipboard);
        assert_eq!(
            state.last_tool.get(),
            PanelTab::Clipboard,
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
}
