//! The persisted shell settings contract.
//!
//! `Settings` is the only JSON shape the app writes. The view types it names
//! (`Shape`, `Surface`, `DisplayChoice`) stay beside the notch state; this
//! module owns the stable field names, defaults and the schema 2 migration.

use std::path::PathBuf;

use openotch_platform::search::{SearchEngine, SearchSettings, UninstallMode};
use openotch_ui::tokens;
use serde::{Deserialize, Deserializer, Serialize};

use crate::notch::{CollapsedStyle, DisplayChoice, PanelTab, Shape, Surface};
use crate::panel::links::{MAX_LINKS, QuickLink, SavedLink};
use crate::panel::shelf::MAX_SHELF_FILES;

pub use openotch_ui::theme::Theme;

/// The settings schema this build writes.
pub const CURRENT_SCHEMA: u32 = 16;

/// The smallest persisted hover-preview scale percent.
pub const MIN_PREVIEW_SIZE_PERCENT: u8 = 60;
/// The largest persisted hover-preview scale percent.
pub const MAX_PREVIEW_SIZE_PERCENT: u8 = 200;
/// The default hover-preview scale percent.
pub const DEFAULT_PREVIEW_SIZE_PERCENT: u8 = 100;
/// Step one preview-size stepper press applies, in percent.
pub const PREVIEW_SIZE_STEP_PERCENT: u8 = 10;

/// The largest persisted hover-open delay, in milliseconds.
pub const MAX_HOVER_OPEN_DELAY_MS: u32 = 1_000;
/// The largest persisted hover-leave delay, in milliseconds.
pub const MAX_HOVER_LEAVE_DELAY_MS: u32 = 2_000;

/// The smallest clipboard history the settings window offers.
pub const MIN_CLIPBOARD_LIMIT: u16 = 10;
/// The largest clipboard history the settings window offers.
pub const MAX_CLIPBOARD_LIMIT: u16 = 200;
/// The default number of text entries kept in memory.
pub const DEFAULT_CLIPBOARD_LIMIT: u16 = 50;
/// Most pinned bar app ids kept in the settings file.
pub const MAX_TASKBAR_PINS: usize = 64;
/// Longest pinned bar app id kept in the settings file, in bytes.
pub const MAX_TASKBAR_PIN_LEN: usize = 512;
/// The smallest persisted memory auto-clean threshold percent.
pub const MIN_MEMORY_AUTO_THRESHOLD: u8 = 50;
/// The largest persisted memory auto-clean threshold percent.
pub const MAX_MEMORY_AUTO_THRESHOLD: u8 = 95;
/// The default memory auto-clean threshold percent.
pub const DEFAULT_MEMORY_AUTO_THRESHOLD: u8 = 82;
/// Longest persisted Extras text value, in characters.
pub const MAX_EXTRAS_TEXT_CHARS: usize = 64;

/// What opens the notch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OpenTrigger {
    /// The pointer resting over the notch opens it after the hover delay.
    #[default]
    Hover,
    /// Only a press opens it; hovering previews nothing.
    Click,
}

/// How the Media tab draws its progress bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProgressStyle {
    /// The 4 pt track with a moving knob.
    #[default]
    Line,
    /// Six equal blocks with 2 pt gaps.
    Segments,
    /// A 2 pt track with an 8 pt knob.
    Slim,
}

/// Where the shell takes its accent from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AccentSource {
    /// Follow the current Windows accent.
    #[default]
    Windows,
    /// Use the stored custom colour.
    Custom,
}

/// Which theme the bottom bar draws.
///
/// `FollowNotch` is the default: the bar takes the notch's current shell, so a
/// user who never opens the bar settings gets the same identity in both
/// surfaces. The four explicit choices survive a notch theme change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BarTheme {
    /// The bar follows the notch's shell.
    #[default]
    FollowNotch,
    /// The full-width tonal Material bar.
    Material,
    /// The three-island Haze sheet.
    Haze,
    /// The iOS Dock: one painted-glass floor with warped magnification.
    Ios,
    /// The monochrome Nthing chips.
    Nthing,
}

impl serde::Serialize for BarTheme {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(self.key())
    }
}

impl BarTheme {
    /// The stable lower-case key written to the settings file.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::FollowNotch => "follow",
            Self::Material => "material",
            Self::Haze => "haze",
            Self::Ios => "ios",
            Self::Nthing => "nthing",
        }
    }

    /// The shell the bar draws when the notch uses `notch`.
    #[must_use]
    pub const fn resolve(self, notch: Theme) -> Theme {
        match self {
            Self::FollowNotch => notch,
            Self::Material => Theme::Material,
            Self::Haze => Theme::Haze,
            Self::Ios => Theme::Ios,
            Self::Nthing => Theme::Nthing,
        }
    }
}

/// How the floating bar arranges Start, Search, the apps and the tray.
///
/// Windows 11 exposes the same two choices. `Centered` merges Start and Search
/// into the app cluster and centres it beside the tray; `Split` pins Start and
/// Search to the leading edge and keeps the tray at the trailing edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TaskbarLayout {
    /// Start, Search and the apps form one centred cluster beside the tray.
    #[default]
    Centered,
    /// Start and Search sit at the leading edge, apps centre, tray trailing.
    Split,
}

impl serde::Serialize for TaskbarLayout {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(self.key())
    }
}

impl TaskbarLayout {
    /// The stable lower-case key written to the settings file.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Centered => "centered",
            Self::Split => "split",
        }
    }
}

/// The resting tile size of the iOS dock.
///
/// The default Medium is 44 pt, so a magnified icon peaks at 1.6x (70.4 pt)
/// instead of the old 128 pt artwork. Small and Large stay inside the same
/// peak ratio and the 96 pt hard ceiling.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DockSize {
    /// 40 pt resting tile.
    Small,
    /// 44 pt resting tile.
    #[default]
    Medium,
    /// 50 pt resting tile.
    Large,
}

impl serde::Serialize for DockSize {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(self.key())
    }
}

impl DockSize {
    /// The stable lower-case key written to the settings file.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Medium => "medium",
            Self::Large => "large",
        }
    }

    /// The resting tile edge in points.
    #[must_use]
    pub const fn tile(self) -> f32 {
        match self {
            Self::Small => tokens::BAR_DOCK_SMALL_TILE,
            Self::Medium => tokens::BAR_DOCK_MEDIUM_TILE,
            Self::Large => tokens::BAR_DOCK_LARGE_TILE,
        }
    }
}

/// The floating bar's explicit modes.
///
/// `Off` leaves the Windows taskbar alone. `Takeover` replaces it: Openotch
/// reserves the bottom strip, hides the native taskbar behind the watchdog and
/// draws its own bar. `Augment` is kept only as a hidden development path; the
/// normal UI and persisted migration never select it, because two visible bars
/// are not a supported product state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BarMode {
    /// No surface, no workers and no work-area reservation.
    Off,
    /// Dev-only floating bar that leaves the native taskbar visible.
    Augment,
    /// The gated native-taskbar replacement, and the default enabled mode.
    #[default]
    Takeover,
}

impl BarMode {
    /// The stable lower-case key written to the settings file.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Augment => "augment",
            Self::Takeover => "takeover",
        }
    }
}

/// How the bar draws its search entry.
///
/// Field is the fresh default. Icon keeps a compact tile; Hide removes the
/// entry and its layout space entirely.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SearchAffordance {
    /// The inline editable search field.
    #[default]
    Field,
    /// One compact search target.
    Icon,
    /// No search target on the bar.
    Hide,
}

impl SearchAffordance {
    /// The stable lower-case key written to the settings file.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Field => "field",
            Self::Icon => "icon",
            Self::Hide => "hide",
        }
    }

    /// The user-facing affordance name.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Field => "Search field",
            Self::Icon => "Search icon",
            Self::Hide => "Hide search",
        }
    }

    fn parse_wire(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        if trimmed.eq_ignore_ascii_case("field") {
            Some(Self::Field)
        } else if trimmed.eq_ignore_ascii_case("icon") {
            Some(Self::Icon)
        } else if trimmed.eq_ignore_ascii_case("hide") {
            Some(Self::Hide)
        } else {
            None
        }
    }
}

impl serde::Serialize for SearchAffordance {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(self.key())
    }
}

impl<'de> Deserialize<'de> for SearchAffordance {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        // Wrong JSON types fall back to the default instead of failing the file.
        let raw = Option::<String>::deserialize(deserializer)
            .ok()
            .flatten()
            .unwrap_or_default();
        Ok(Self::parse_wire(&raw).unwrap_or_default())
    }
}

/// Opt-in feature gates for round-16 extras (schema 16).
///
/// Every flag ships off so upgrading changes nothing until the user turns an
/// extra on. The block persists through the settings writer unchanged.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Extras {
    /// Whether the memory panel is enabled.
    pub memory_panel: bool,
    /// Whether memory auto-clean runs when usage crosses the threshold.
    pub memory_auto_clean: bool,
    /// Memory percentage that triggers auto-clean, clamped to 50..=95.
    pub memory_auto_threshold: u8,
    /// Whether the storage cleaner is enabled.
    pub storage_cleaner: bool,
    /// Whether the Shelf uses the square tile layout.
    pub shelf_tiles: bool,
    /// Whether clipboard entries are grouped into filter categories.
    pub clipboard_categories: bool,
    /// Whether the wallpaper picker is enabled.
    pub wallpaper_picker: bool,
    /// Whether the live wallpaper surface is enabled.
    pub live_wallpaper: bool,
    /// Whether quick commands are enabled.
    pub quick_commands: bool,
    /// Whether system widgets are enabled.
    pub system_widgets: bool,
    /// Whether the weather widget is enabled.
    pub weather: bool,
    /// The weather city, trimmed, sanitized and capped at 64 characters.
    pub weather_city: String,
    /// Whether the GitHub widget is enabled.
    pub github: bool,
    /// The GitHub user, trimmed, sanitized and capped at 64 characters.
    pub github_user: String,
    /// Whether the AI usage widget is enabled.
    pub ai_usage: bool,
    /// Whether media lyrics are enabled.
    pub media_lyrics: bool,
    /// Whether the todo list is enabled.
    pub todo: bool,
    /// Whether screenshot capture tools are enabled.
    pub capture_tools: bool,
    /// Whether the clipboard manager is enabled.
    pub clipboard_manager: bool,
    /// Whether Quick Look is enabled.
    pub quick_look: bool,
    /// Whether extra dock items are enabled.
    pub dock_extras: bool,
}

impl Default for Extras {
    fn default() -> Self {
        Self {
            memory_panel: false,
            memory_auto_clean: false,
            memory_auto_threshold: DEFAULT_MEMORY_AUTO_THRESHOLD,
            storage_cleaner: false,
            shelf_tiles: false,
            clipboard_categories: false,
            wallpaper_picker: false,
            live_wallpaper: false,
            quick_commands: false,
            system_widgets: false,
            weather: false,
            weather_city: String::new(),
            github: false,
            github_user: String::new(),
            ai_usage: false,
            media_lyrics: false,
            todo: false,
            capture_tools: false,
            clipboard_manager: false,
            quick_look: false,
            dock_extras: false,
        }
    }
}

/// The persisted shell settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// Schema version for migrations.
    pub schema: u32,
    /// Which silhouette the surface uses.
    #[serde(default)]
    pub shape: Shape,
    /// Which material preset the notch body uses.
    ///
    /// Kept for the Material shell and for loading old files. iOS always
    /// renders glass (see [`Settings::normalize`]).
    #[serde(default, deserialize_with = "deserialize_surface")]
    pub surface: Surface,
    /// Which shell the open panel and collapsed bar draw.
    #[serde(default, with = "theme_serde")]
    pub theme: Theme,
    /// How the collapsed silhouette is drawn (schema 15).
    #[serde(default, deserialize_with = "deserialize_collapsed_style")]
    pub collapsed_style: CollapsedStyle,
    /// Where the shell takes its accent from.
    #[serde(default, deserialize_with = "deserialize_accent_source")]
    pub accent_source: AccentSource,
    /// The user-picked Material secondary as straight sRGB bytes.
    ///
    /// This is the colour the picker and the accent swatch read. Older files
    /// that stored `custom_accent` still load through the alias.
    #[serde(
        default = "default_material_secondary",
        rename = "material_secondary",
        alias = "custom_accent"
    )]
    pub material_secondary: [u8; 3],
    /// Whether Material and Haze lift their surfaces with a dynamic tint.
    ///
    /// When on, the resolved accent (the Windows accent or the picker colour)
    /// is blended into the near-black page on the shells that honour it. Older
    /// files that stored `wallpaper_tint` still load through the alias.
    #[serde(default, rename = "material_dynamic", alias = "wallpaper_tint")]
    pub material_dynamic: bool,
    /// Which monitor the notch overlay is placed on.
    #[serde(default)]
    pub display: DisplayChoice,
    /// Whether Openotch writes the current user's launch-at-login entry.
    #[serde(default)]
    pub launch_at_startup: bool,
    /// Whether Openotch reserves a top strip of the primary work area.
    #[serde(default)]
    pub reserve_space: bool,
    /// Whether screen captures and recordings leave the notch out.
    #[serde(default)]
    pub exclude_from_capture: bool,
    /// Legacy read-only alias for one schema. New code writes
    /// [`Settings::taskbar_mode`]. A schema-9 file with `true` loads as a
    /// replacement preference; it never selects the dev-only second bar.
    #[serde(default)]
    pub taskbar_enabled: bool,
    /// Which bar mode is selected. The default is `Takeover`: enabling the
    /// taskbar replaces the Windows taskbar rather than adding a second bar.
    #[serde(default, deserialize_with = "deserialize_bar_mode")]
    pub taskbar_mode: BarMode,
    /// Whether the bar appears on every display. Deferred per-display bars keep
    /// this preference without a per-frame display query.
    #[serde(default = "default_true")]
    pub taskbar_all_displays: bool,
    /// Whether the user acknowledged the takeover safety gate.
    #[serde(default)]
    pub takeover_ack: bool,
    /// Which of the five bar themes draws, or the notch's shell.
    #[serde(default, deserialize_with = "deserialize_bar_theme")]
    pub taskbar_theme: BarTheme,
    /// How Start, Search, the apps and the tray are arranged.
    #[serde(default, deserialize_with = "deserialize_taskbar_layout")]
    pub taskbar_layout: TaskbarLayout,
    /// The iOS dock's resting tile size.
    #[serde(default, deserialize_with = "deserialize_dock_size")]
    pub taskbar_dock_size: DockSize,
    /// Whether the dock keeps the Windows tray cluster beside it.
    #[serde(default = "default_true")]
    pub taskbar_tray: bool,
    /// Whether the dock splits into three floating islands (Start/search, apps,
    /// tray/clock) instead of one unified pill. On by default; the legacy pill
    /// remains available for deterministic scenes and downgraded reads.
    #[serde(default = "default_true")]
    pub taskbar_islands: bool,
    /// Whether the bar reserves its strip from the selected monitor's work area.
    ///
    /// This is a derived mirror of [`Settings::taskbar_auto_hide`]: a dock that
    /// auto-hides never reserves, and a static bar always does. It stays in the
    /// file so downgraded builds still read the same intent.
    #[serde(default)]
    pub taskbar_reserve_space: bool,
    /// Whether the dock slides away after a short idle and reserves nothing.
    ///
    /// On by default: the dock peeks below the edge, so it never covers a
    /// maximized window. Turning it off keeps the dock visible and reserves its
    /// visible height as a bottom AppBar, exactly like the Windows taskbar.
    #[serde(default = "default_true")]
    pub taskbar_auto_hide: bool,
    /// How the bar draws its search entry (schema 14 source of truth).
    #[serde(default, deserialize_with = "deserialize_search_affordance")]
    pub taskbar_search_affordance: SearchAffordance,
    /// Legacy downgrade mirror: true only while the affordance is Field.
    #[serde(default)]
    pub taskbar_search_bar: bool,
    /// Beta: ask DWM for acrylic behind the glass bar. Falls back to the tint.
    #[serde(default)]
    pub taskbar_acrylic: bool,
    /// App identities the user pinned to the bar, in pin order.
    ///
    /// Unknown well-formed ids stay in the file so a later build can resolve
    /// them; views ignore ids that are not in the installed catalog or roster.
    #[serde(default)]
    pub taskbar_pins: Vec<String>,
    /// App identities the user pinned to Openotch's Start panel, in pin order.
    ///
    /// Seeded from the sanitized dock pins when a schema 13 or older file
    /// loads; preserved across saves until the Start-pin UI lands in R5.
    #[serde(default)]
    pub start_pins: Vec<String>,
    /// Whether hovering or a press opens the notch.
    #[serde(default, deserialize_with = "deserialize_open_on")]
    pub open_on: OpenTrigger,
    /// Delay before a hover opens the notch, in milliseconds.
    #[serde(default = "default_hover_open_delay_ms")]
    pub hover_open_delay_ms: u32,
    /// Delay before a hover that left collapses the notch, in milliseconds.
    #[serde(default = "default_hover_leave_delay_ms")]
    pub hover_leave_delay_ms: u32,
    /// Whether shape motion is instant.
    #[serde(default)]
    pub reduce_motion: bool,
    /// Whether the open panel restores the last used tool on boot.
    #[serde(default = "default_true")]
    pub remember_last_tool: bool,
    /// The lower-case tool name the panel last showed.
    #[serde(
        default = "default_last_tool",
        deserialize_with = "deserialize_last_tool"
    )]
    pub last_tool: String,
    /// Whether the collapsed clock shows seconds.
    #[serde(default)]
    pub clock_seconds: bool,
    /// The configured focus timer duration in whole seconds (schema 15).
    #[serde(default = "default_timer_duration_secs")]
    pub timer_duration_secs: u32,
    /// The persisted Shelf file paths (schema 15).
    #[serde(default)]
    pub shelf_files: Vec<PathBuf>,
    /// The persisted Quick links (schema 15).
    #[serde(default)]
    pub links: Vec<SavedLink>,
    /// How the Media tab draws its progress bar.
    #[serde(default, deserialize_with = "deserialize_media_progress")]
    pub media_progress: ProgressStyle,
    /// How many text clipboard entries stay in memory.
    #[serde(
        default = "default_clipboard_limit",
        deserialize_with = "deserialize_clipboard_limit"
    )]
    pub clipboard_limit: u16,
    /// The short custom label on the Nothing footer plate. Empty keeps the
    /// wordmark "NOTHING".
    #[serde(default)]
    pub nothing_name: String,
    /// Whether hovering a bar app opens real window previews (schema 14).
    #[serde(default = "default_true")]
    pub preview_enabled: bool,
    /// Hover-preview scale percent, clamped to 60..=200 (schema 14).
    #[serde(
        default = "default_preview_size_percent",
        deserialize_with = "deserialize_preview_size_percent"
    )]
    pub preview_size_percent: u8,
    /// Whether middle-clicking a preview card closes its window (schema 14).
    #[serde(default)]
    pub preview_middle_click_close: bool,
    /// Whether the Win-key hook captures Win, Win+S and Win+Q during
    /// Openotch taskbar takeover (schema 15).
    #[serde(default = "default_true")]
    pub capture_windows_key: bool,
    /// Search and HyperSearch preferences (D8 defaults; schema 14).
    #[serde(default)]
    pub search: SearchSettings,
    /// Opt-in feature gates for round-16 extras (schema 16).
    #[serde(default)]
    pub extras: Extras,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema: CURRENT_SCHEMA,
            shape: Shape::Notch,
            surface: Surface::Black,
            theme: Theme::Ios,
            collapsed_style: default_collapsed_style(),
            accent_source: AccentSource::Windows,
            material_secondary: default_material_secondary(),
            material_dynamic: false,
            display: DisplayChoice::Primary,
            launch_at_startup: false,
            reserve_space: false,
            exclude_from_capture: false,
            taskbar_enabled: true,
            taskbar_mode: BarMode::Takeover,
            taskbar_all_displays: true,
            takeover_ack: false,
            taskbar_theme: BarTheme::FollowNotch,
            taskbar_layout: TaskbarLayout::Centered,
            taskbar_dock_size: DockSize::Medium,
            taskbar_tray: true,
            taskbar_islands: true,
            taskbar_reserve_space: false,
            taskbar_auto_hide: true,
            taskbar_search_affordance: SearchAffordance::Field,
            taskbar_search_bar: true,
            taskbar_acrylic: false,
            taskbar_pins: Vec::new(),
            start_pins: Vec::new(),
            open_on: OpenTrigger::Hover,
            hover_open_delay_ms: default_hover_open_delay_ms(),
            hover_leave_delay_ms: default_hover_leave_delay_ms(),
            reduce_motion: false,
            remember_last_tool: true,
            last_tool: default_last_tool(),
            clock_seconds: false,
            timer_duration_secs: default_timer_duration_secs(),
            shelf_files: Vec::new(),
            links: Vec::new(),
            media_progress: ProgressStyle::Line,
            clipboard_limit: default_clipboard_limit(),
            nothing_name: String::new(),
            preview_enabled: true,
            preview_size_percent: DEFAULT_PREVIEW_SIZE_PERCENT,
            preview_middle_click_close: false,
            capture_windows_key: true,
            search: SearchSettings::default(),
            extras: Extras::default(),
        }
    }
}

impl Settings {
    /// The surface the theme actually renders.
    ///
    /// The iOS shell is always glass. The Material shell keeps the saved preset,
    /// so an old `surface` value still loads without changing the file shape.
    #[must_use]
    pub fn effective_surface(&self) -> Surface {
        if matches!(self.theme, Theme::Ios) {
            Surface::Glass
        } else {
            self.surface
        }
    }

    /// The opt-in feature gates for round-16 extras.
    #[must_use]
    pub const fn extras(&self) -> &Extras {
        &self.extras
    }

    /// Whether the Material skin should blend the accent into its surfaces.
    ///
    /// The preference is only meaningful on the accent-aware shells; iOS and
    /// Nothing keep a fixed identity even if an old file set the flag.
    #[must_use]
    pub const fn material_dynamic_enabled(&self) -> bool {
        self.material_dynamic && self.theme.uses_dynamic_color()
    }

    /// The shell the bottom bar draws.
    #[must_use]
    pub const fn resolved_bar_theme(&self) -> Theme {
        self.taskbar_theme.resolve(self.theme)
    }

    /// The accent bytes the Material skin should use.
    ///
    /// A custom selection wins; otherwise the caller passes the Windows accent
    /// it already read through the existing platform port.
    #[must_use]
    pub fn resolved_accent_rgb(&self, windows: [u8; 3]) -> [u8; 3] {
        match self.accent_source {
            AccentSource::Custom => self.material_secondary,
            AccentSource::Windows => windows,
        }
    }

    /// Clamp the motion and clipboard values and stamp an older file with the
    /// current schema.
    ///
    /// Loading never writes. This only changes the in-memory snapshot; the
    /// first real settings change persists the normalized file. An unknown
    /// `last_tool` falls back to Timer so a hand-edited file still boots.
    #[must_use]
    pub fn normalize(mut self) -> Self {
        let previous_schema = self.schema;
        self.hover_open_delay_ms = self.hover_open_delay_ms.min(MAX_HOVER_OPEN_DELAY_MS);
        self.hover_leave_delay_ms = self.hover_leave_delay_ms.min(MAX_HOVER_LEAVE_DELAY_MS);
        self.clipboard_limit = clamp_clipboard_limit(self.clipboard_limit);
        self.nothing_name = clamp_nothing_name(&self.nothing_name);
        self.taskbar_pins = sanitize_taskbar_pins(&self.taskbar_pins);
        self.timer_duration_secs =
            crate::timer::clamp_timer_duration_secs(self.timer_duration_secs);
        self.shelf_files = sanitize_shelf_files(&self.shelf_files);
        self.links = sanitize_saved_links(&self.links);
        // Schema 13 and older files predate the typed search engine, the
        // three-way affordance and the preserved preview/Start-pin fields.
        // The old `bar_search_opens_hypersearch` default was the defect:
        // HyperSearch is opt-in, so old files migrate to Windows Search.
        if previous_schema < 14 {
            self.search.bar_search_engine = SearchEngine::Windows;
            self.search.uninstall_mode = UninstallMode::Direct;
            self.taskbar_search_affordance = if self.taskbar_search_bar {
                SearchAffordance::Field
            } else {
                SearchAffordance::Icon
            };
            self.start_pins = self.taskbar_pins.clone();
            self.preview_enabled = true;
            self.preview_size_percent = DEFAULT_PREVIEW_SIZE_PERCENT;
            self.preview_middle_click_close = false;
        }
        // Schema 14 and older files had a tray switch that did nothing, so
        // the tray/clock/battery capsule becomes the default once. The Win-key
        // capture preference is new and starts enabled.
        if previous_schema < 15 {
            self.taskbar_tray = true;
            self.capture_windows_key = true;
        }
        // Schema 15 and older files predate the opt-in extras block; every
        // extra starts off so an upgrade changes no behaviour.
        if previous_schema < 16 {
            self.extras = Extras::default();
        }
        self.start_pins = sanitize_taskbar_pins(&self.start_pins);
        self.preview_size_percent = clamp_preview_size_percent(self.preview_size_percent);
        self.extras.memory_auto_threshold =
            clamp_memory_auto_threshold(self.extras.memory_auto_threshold);
        self.extras.weather_city = sanitize_extra_text(&self.extras.weather_city);
        self.extras.github_user = sanitize_extra_text(&self.extras.github_user);
        self.taskbar_search_bar = self.taskbar_search_affordance == SearchAffordance::Field;
        // The iOS shell is always glass. A file that saved Black or Graphite
        // still loads, but its surface maps to glass in memory; the Material
        // shell keeps the saved preset.
        self.surface = self.effective_surface();
        // Clipboard merged into the Shelf tab; a persisted clipboard choice
        // rewrites to its new name, while any unknown tool falls back to Timer.
        if self.last_tool == "clipboard" {
            self.last_tool = String::from("shelf");
        } else if PanelTab::from_key(&self.last_tool).is_none() {
            self.last_tool = default_last_tool();
        }
        // Older files predate the replacement decision. A schema before the
        // bar existed stays off unless it carried the legacy opt-in; a legacy
        // opt-in becomes a replacement preference, never a second bar.
        if self.schema < 10 {
            self.taskbar_mode = if self.taskbar_enabled {
                BarMode::Takeover
            } else {
                BarMode::Off
            };
        } else if self.taskbar_mode == BarMode::Augment {
            // The second-bar mode is no longer selectable. A hand-edited or
            // downgraded file that still says `augment` migrates in memory; the
            // next write stores `takeover`.
            self.taskbar_mode = BarMode::Takeover;
        }
        self.taskbar_enabled = !matches!(self.taskbar_mode, BarMode::Off);
        // The reservation is a consequence of the auto-hide choice, never a
        // second independent switch: auto-hiding reserves nothing, a static bar
        // always reserves its visible height. Old files that carried the old
        // explicit flag load with the derived value.
        self.taskbar_reserve_space = !self.taskbar_auto_hide;
        // `SearchSettings::normalize` rewrites the legacy engine mirror from
        // the typed engine, so schema 14 and newer keep their canonical choice.
        self.search = self.search.normalize();
        if self.schema < CURRENT_SCHEMA {
            self.schema = CURRENT_SCHEMA;
        }
        self
    }
}

/// The compiled hover-open delay as the persisted default.
#[must_use]
pub const fn default_hover_open_delay_ms() -> u32 {
    tokens::HOVER_OPEN_DELAY_MS as u32
}

/// The default dock auto-hide choice: on, so the dock never covers a window.
#[must_use]
pub const fn default_taskbar_auto_hide() -> bool {
    true
}

/// The compiled hover-leave delay as the persisted default.
#[must_use]
pub const fn default_hover_leave_delay_ms() -> u32 {
    tokens::HOVER_LEAVE_DELAY_MS as u32
}

/// The default last-tool name: the Timer tab.
#[must_use]
pub fn default_last_tool() -> String {
    String::from("timer")
}

/// The default number of clipboard entries kept in memory.
#[must_use]
pub const fn default_clipboard_limit() -> u16 {
    DEFAULT_CLIPBOARD_LIMIT
}

/// The default custom accent as straight sRGB bytes.
#[must_use]
pub const fn default_material_secondary() -> [u8; 3] {
    tokens::MATERIAL_SECONDARY_RGB
}

/// The default focus timer duration in seconds (25 minutes).
#[must_use]
pub const fn default_timer_duration_secs() -> u32 {
    crate::timer::DEFAULT_TIMER_DURATION_SECS
}

/// The default collapsed silhouette: the full bar.
#[must_use]
pub const fn default_collapsed_style() -> CollapsedStyle {
    CollapsedStyle::Bar
}

/// The default tray choice: the tray/clock/battery capsule is kept.
#[must_use]
pub const fn default_taskbar_tray() -> bool {
    true
}

/// The default Win-key capture choice: enabled.
#[must_use]
pub const fn default_capture_windows_key() -> bool {
    true
}

/// Clamp a clipboard history limit into the supported 10..=200 range.
#[must_use]
pub fn clamp_clipboard_limit(value: u16) -> u16 {
    value.clamp(MIN_CLIPBOARD_LIMIT, MAX_CLIPBOARD_LIMIT)
}

/// The default hover-preview scale percent.
#[must_use]
pub const fn default_preview_size_percent() -> u8 {
    DEFAULT_PREVIEW_SIZE_PERCENT
}

/// Clamp a hover-preview scale percent into the supported 60..=200 range.
#[must_use]
pub fn clamp_preview_size_percent(value: u8) -> u8 {
    value.clamp(MIN_PREVIEW_SIZE_PERCENT, MAX_PREVIEW_SIZE_PERCENT)
}

/// Clamp a memory auto-clean threshold percent into the supported 50..=95 range.
#[must_use]
pub fn clamp_memory_auto_threshold(value: u8) -> u8 {
    value.clamp(MIN_MEMORY_AUTO_THRESHOLD, MAX_MEMORY_AUTO_THRESHOLD)
}

/// Trim, strip control characters and cap an Extras text field at 64 characters.
#[must_use]
pub fn sanitize_extra_text(value: &str) -> String {
    value
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_EXTRAS_TEXT_CHARS)
        .collect()
}

/// Clean a persisted pin list: trim, drop empty or malformed ids, dedupe first-wins and cap.
///
/// An id is rejected when it is blank, carries a control character or is
/// longer than [`MAX_TASKBAR_PIN_LEN`] bytes. At most [`MAX_TASKBAR_PINS`]
/// ids survive. The helper is pure so loading and live toggles share one rule.
#[must_use]
pub fn sanitize_taskbar_pins(pins: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(pins.len().min(MAX_TASKBAR_PINS));
    for raw in pins {
        if out.len() >= MAX_TASKBAR_PINS {
            break;
        }
        let trimmed = raw.trim();
        if trimmed.is_empty()
            || trimmed.len() > MAX_TASKBAR_PIN_LEN
            || trimmed.chars().any(char::is_control)
        {
            continue;
        }
        if out.iter().any(|existing| existing == trimmed) {
            continue;
        }
        out.push(trimmed.to_owned());
    }
    out
}

/// Clean a persisted Shelf file list: dedupe first-wins and cap at 64 paths.
///
/// Filesystem checks belong to `NotchState::set_shelf_files`; this only keeps
/// the persisted shape bounded before the live restore validates each file.
#[must_use]
pub fn sanitize_shelf_files(files: &[PathBuf]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::with_capacity(files.len().min(MAX_SHELF_FILES));
    for path in files {
        if out.len() >= MAX_SHELF_FILES {
            break;
        }
        if out.iter().any(|existing| existing == path) {
            continue;
        }
        out.push(path.clone());
    }
    out
}

/// Clean persisted Quick links: validate http/https, sanitise titles, dedupe
/// first-wins and cap at 32 entries.
#[must_use]
pub fn sanitize_saved_links(links: &[SavedLink]) -> Vec<SavedLink> {
    let mut out: Vec<SavedLink> = Vec::with_capacity(links.len().min(MAX_LINKS));
    for entry in links {
        if out.len() >= MAX_LINKS {
            break;
        }
        let Some(link) = QuickLink::from_parts(&entry.url, Some(&entry.title)) else {
            continue;
        };
        let saved = link.to_saved();
        if out.iter().any(|existing| existing.url == saved.url) {
            continue;
        }
        out.push(saved);
    }
    out
}

/// Read a collapsed style, falling back to the full bar for an unknown value.
fn deserialize_collapsed_style<'de, D>(deserializer: D) -> Result<CollapsedStyle, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = Option::<String>::deserialize(deserializer)?;
    Ok(match raw.as_deref() {
        Some("minimalline" | "minimal-line" | "minimal_line") => CollapsedStyle::MinimalLine,
        _ => CollapsedStyle::Bar,
    })
}

/// Trim control characters and cap a Nothing name plate at its visible limit.
#[must_use]
pub fn clamp_nothing_name(value: &str) -> String {
    value
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(tokens::NOTHING_NAME_MAX_CHARS)
        .collect()
}

/// Read a last-tool name, falling back to Timer for an unknown string.
fn deserialize_last_tool<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = Option::<String>::deserialize(deserializer)?;
    Ok(match raw.as_deref() {
        Some("clipboard") => String::from("shelf"),
        Some(name) if PanelTab::from_key(name).is_some() => String::from(name),
        _ => default_last_tool(),
    })
}

/// Read a clipboard limit and clamp it, so a hand-edited large value stays
/// loadable instead of resetting the whole file.
fn deserialize_clipboard_limit<'de, D>(deserializer: D) -> Result<u16, D::Error>
where
    D: Deserializer<'de>,
{
    let raw =
        Option::<u64>::deserialize(deserializer)?.unwrap_or(u64::from(DEFAULT_CLIPBOARD_LIMIT));
    Ok(clamp_clipboard_limit(raw.min(u64::from(u16::MAX)) as u16))
}

/// The serde default for a field that ships on.
const fn default_true() -> bool {
    true
}

/// Read an open trigger, falling back to [`OpenTrigger::Hover`] for an unknown
/// string. This keeps a hand-edited or downgraded file loadable.
fn deserialize_open_on<'de, D>(deserializer: D) -> Result<OpenTrigger, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = Option::<String>::deserialize(deserializer)?;
    Ok(match raw.as_deref() {
        Some("click") => OpenTrigger::Click,
        Some("hover") | None => OpenTrigger::Hover,
        Some(_) => OpenTrigger::Hover,
    })
}

/// Read a bar mode. Missing values use the replacement default; the legacy
/// `augment` value migrates to `Takeover`. An unknown string falls back to
/// `Off`, so a typo never hides the native taskbar.
fn deserialize_bar_mode<'de, D>(deserializer: D) -> Result<BarMode, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = Option::<String>::deserialize(deserializer)?;
    Ok(match raw.as_deref() {
        Some("augment") => BarMode::Takeover,
        Some("takeover") => BarMode::Takeover,
        Some("off") => BarMode::Off,
        None => BarMode::Takeover,
        Some(_) => BarMode::Off,
    })
}

/// Read a media progress style, falling back to [`ProgressStyle::Line`] for an
/// unknown string. This keeps a hand-edited or downgraded file loadable.
fn deserialize_media_progress<'de, D>(deserializer: D) -> Result<ProgressStyle, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = Option::<String>::deserialize(deserializer)?;
    Ok(match raw.as_deref() {
        Some("segments") => ProgressStyle::Segments,
        Some("slim") => ProgressStyle::Slim,
        Some("line") | None => ProgressStyle::Line,
        Some(_) => ProgressStyle::Line,
    })
}

/// Read a body surface, falling back to glass for an unknown value.
///
/// Old files that saved `black` or `graphite` still parse; iOS maps them to
/// glass in [`Settings::normalize`]. An unknown value never fails the file.
fn deserialize_surface<'de, D>(deserializer: D) -> Result<Surface, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = Option::<String>::deserialize(deserializer)?;
    Ok(match raw.as_deref() {
        Some("black") => Surface::Black,
        Some("graphite") => Surface::Graphite,
        Some("glass") | None => Surface::Glass,
        Some(_) => Surface::Glass,
    })
}

/// Read a shell theme, falling back to [`Theme::Ios`] for an unknown string.
///
/// `nothing` is kept as a load alias for files written before the theme was
/// renamed to `nthing`. The settings field uses this module through
/// `#[serde(with = ...)]` so the persisted enum can live in `openotch-ui`
/// without adding serde to that crate.
mod theme_serde {
    use serde::{Deserialize, Deserializer, Serializer};

    use super::Theme;

    /// Write the lower-case theme key.
    pub fn serialize<S>(theme: &Theme, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(theme.key())
    }

    /// Read a lower-case theme key, falling back to iOS for an unknown value.
    pub fn deserialize<'de, D>(deserializer: D) -> Result<Theme, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = Option::<String>::deserialize(deserializer)?;
        Ok(match raw.as_deref() {
            Some("material") => Theme::Material,
            Some("haze") => Theme::Haze,
            Some("nthing") | Some("nothing") => Theme::Nthing,
            Some("macos") => Theme::Ios,
            Some("ios") | None => Theme::Ios,
            Some(_) => Theme::Ios,
        })
    }
}

/// Read a bar theme, falling back to `FollowNotch` for an unknown string.
///
/// `nothing` remains a load alias for the renamed `nthing` bar theme.
fn deserialize_bar_theme<'de, D>(deserializer: D) -> Result<BarTheme, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = Option::<String>::deserialize(deserializer)?;
    Ok(match raw.as_deref() {
        Some("material") => BarTheme::Material,
        Some("haze") => BarTheme::Haze,
        Some("ios") => BarTheme::Ios,
        Some("nthing") | Some("nothing") => BarTheme::Nthing,
        Some("macos") => BarTheme::Ios,
        Some("follow") | None => BarTheme::FollowNotch,
        Some(_) => BarTheme::FollowNotch,
    })
}

/// Read a taskbar layout, falling back to the Windows default Centered for an
/// unknown or missing string so a hand-edited file still boots.
fn deserialize_taskbar_layout<'de, D>(deserializer: D) -> Result<TaskbarLayout, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = Option::<String>::deserialize(deserializer)?;
    Ok(match raw.as_deref() {
        Some("split") => TaskbarLayout::Split,
        Some("centered") | None => TaskbarLayout::Centered,
        Some(_) => TaskbarLayout::Centered,
    })
}

/// Read a dock size, falling back to Medium for an unknown or missing string.
fn deserialize_dock_size<'de, D>(deserializer: D) -> Result<DockSize, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = Option::<String>::deserialize(deserializer)?;
    Ok(match raw.as_deref() {
        Some("small") => DockSize::Small,
        Some("large") => DockSize::Large,
        Some("medium") | None => DockSize::Medium,
        Some(_) => DockSize::Medium,
    })
}

/// Read a search affordance, falling back to Field for an unknown value.
fn deserialize_search_affordance<'de, D>(deserializer: D) -> Result<SearchAffordance, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = Option::<String>::deserialize(deserializer)
        .ok()
        .flatten()
        .unwrap_or_default();
    Ok(SearchAffordance::parse_wire(&raw).unwrap_or_default())
}

/// Read a preview scale percent, clamping any numeric value into 60..=200.
///
/// Out-of-range integers and wrong JSON types fall back or clamp instead of
/// failing the whole settings file.
fn deserialize_preview_size_percent<'de, D>(deserializer: D) -> Result<u8, D::Error>
where
    D: Deserializer<'de>,
{
    struct PreviewSizeVisitor;

    impl<'de> serde::de::Visitor<'de> for PreviewSizeVisitor {
        type Value = u8;

        fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str("a preview size percent")
        }

        fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E> {
            let clamped = value.min(u64::from(MAX_PREVIEW_SIZE_PERCENT)) as u8;
            Ok(clamp_preview_size_percent(clamped))
        }

        fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E> {
            let clamped = value.clamp(
                i64::from(MIN_PREVIEW_SIZE_PERCENT),
                i64::from(MAX_PREVIEW_SIZE_PERCENT),
            ) as u8;
            Ok(clamped)
        }

        fn visit_f64<E>(self, value: f64) -> Result<Self::Value, E> {
            if !value.is_finite() {
                return Ok(DEFAULT_PREVIEW_SIZE_PERCENT);
            }
            let rounded = value.round().clamp(
                f64::from(MIN_PREVIEW_SIZE_PERCENT),
                f64::from(MAX_PREVIEW_SIZE_PERCENT),
            ) as u8;
            Ok(rounded)
        }

        fn visit_unit<E>(self) -> Result<Self::Value, E> {
            Ok(DEFAULT_PREVIEW_SIZE_PERCENT)
        }
    }

    Ok(deserializer
        .deserialize_any(PreviewSizeVisitor)
        .unwrap_or(DEFAULT_PREVIEW_SIZE_PERCENT))
}

/// Read an accent source, falling back to Windows for an unknown string.
fn deserialize_accent_source<'de, D>(deserializer: D) -> Result<AccentSource, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = Option::<String>::deserialize(deserializer)?;
    Ok(match raw.as_deref() {
        Some("custom") => AccentSource::Custom,
        Some("windows") | None => AccentSource::Windows,
        Some(_) => AccentSource::Windows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v1_file_loads_and_normalizes_to_the_current_schema() {
        let v1: Settings = serde_json::from_str(
            r#"{"schema":1,"shape":"island","surface":"glass","display":"followcursor","launch_at_startup":true,"reserve_space":true,"exclude_from_capture":true}"#,
        )
        .expect("a v1 file must still load");
        assert_eq!(v1.schema, 1);
        assert_eq!(v1.shape, Shape::Island);
        assert_eq!(v1.surface, Surface::Glass);
        assert_eq!(v1.display, DisplayChoice::FollowCursor);
        assert!(v1.launch_at_startup);
        assert!(v1.reserve_space);
        assert!(v1.exclude_from_capture);
        assert_eq!(v1.open_on, OpenTrigger::Hover);
        assert_eq!(v1.hover_open_delay_ms, tokens::HOVER_OPEN_DELAY_MS as u32);
        assert_eq!(v1.hover_leave_delay_ms, tokens::HOVER_LEAVE_DELAY_MS as u32);
        assert!(!v1.reduce_motion);
        assert!(v1.remember_last_tool, "remember last tool defaults on");
        assert_eq!(v1.last_tool, "timer");
        assert!(!v1.clock_seconds);
        assert_eq!(v1.media_progress, ProgressStyle::Line);
        assert_eq!(v1.clipboard_limit, DEFAULT_CLIPBOARD_LIMIT);

        let normalized = v1.normalize();
        assert_eq!(normalized.schema, CURRENT_SCHEMA);
        assert_eq!(normalized.shape, Shape::Island);
        assert_eq!(normalized.surface, Surface::Glass);
        assert_eq!(normalized.display, DisplayChoice::FollowCursor);
        assert!(normalized.launch_at_startup);
        assert!(normalized.reserve_space);
        assert!(normalized.exclude_from_capture);
    }

    #[test]
    fn v2_file_loads_with_schema_three_defaults() {
        let v2: Settings = serde_json::from_str(
            r#"{"schema":2,"shape":"notch","surface":"graphite","open_on":"click","hover_open_delay_ms":400,"hover_leave_delay_ms":600,"reduce_motion":true}"#,
        )
        .expect("a v2 file must still load");
        assert_eq!(v2.open_on, OpenTrigger::Click);
        assert_eq!(v2.hover_open_delay_ms, 400);
        assert_eq!(v2.hover_leave_delay_ms, 600);
        assert!(v2.reduce_motion);
        assert!(v2.remember_last_tool);
        assert_eq!(v2.last_tool, "timer");
        assert!(!v2.clock_seconds);
        assert_eq!(v2.media_progress, ProgressStyle::Line);
        assert_eq!(v2.clipboard_limit, DEFAULT_CLIPBOARD_LIMIT);
        assert_eq!(v2.normalize().schema, CURRENT_SCHEMA);
    }

    #[test]
    fn v3_file_loads_with_schema_four_media_defaults() {
        let v3: Settings = serde_json::from_str(
            r#"{"schema":3,"shape":"notch","surface":"black","remember_last_tool":false,"last_tool":"media","clock_seconds":true,"clipboard_limit":120}"#,
        )
        .expect("a v3 file must still load");
        assert_eq!(v3.schema, 3);
        assert!(!v3.remember_last_tool);
        assert_eq!(v3.last_tool, "media");
        assert!(v3.clock_seconds);
        assert_eq!(v3.clipboard_limit, 120);
        assert_eq!(v3.media_progress, ProgressStyle::Line);
        assert_eq!(v3.normalize().schema, CURRENT_SCHEMA);
    }

    #[test]
    fn media_progress_serialises_lowercase_and_unknown_falls_back_to_line() {
        for (style, json) in [
            (ProgressStyle::Line, r#""media_progress":"line""#),
            (ProgressStyle::Segments, r#""media_progress":"segments""#),
            (ProgressStyle::Slim, r#""media_progress":"slim""#),
        ] {
            let settings = Settings {
                media_progress: style,
                ..Settings::default()
            };
            let encoded = serde_json::to_string(&settings).expect("settings serialise");
            assert!(encoded.contains(json), "{encoded} must contain {json}");
            let back: Settings = serde_json::from_str(&encoded).expect("settings round-trip");
            assert_eq!(back.media_progress, style);
        }

        let unknown: Settings = serde_json::from_str(r#"{"schema":4,"media_progress":"sideways"}"#)
            .expect("an unknown style must not fail the file");
        assert_eq!(unknown.media_progress, ProgressStyle::Line);

        let missing: Settings =
            serde_json::from_str(r#"{"schema":4}"#).expect("a missing style defaults");
        assert_eq!(missing.media_progress, ProgressStyle::Line);
    }

    #[test]
    fn last_tool_accepts_the_shipped_tools_and_falls_back_to_timer() {
        for tool in [
            "timer",
            "media",
            "system",
            "controls",
            "calculator",
            "links",
            "notifications",
            "shelf",
            "calls",
            "apps",
        ] {
            let json = format!(r#"{{"schema":3,"last_tool":"{tool}"}}"#);
            let settings: Settings = serde_json::from_str(&json).expect("a known tool loads");
            assert_eq!(settings.last_tool, tool);
        }

        let clipboard: Settings = serde_json::from_str(r#"{"schema":3,"last_tool":"clipboard"}"#)
            .expect("the merged clipboard tool must load");
        assert_eq!(
            clipboard.last_tool, "shelf",
            "a persisted clipboard tool rewrites to Shelf on load"
        );
        let hand_clipboard = Settings {
            last_tool: String::from("clipboard"),
            ..Settings::default()
        };
        assert_eq!(
            hand_clipboard.normalize().last_tool,
            "shelf",
            "normalize rewrites a persisted clipboard tool to Shelf"
        );
        assert_eq!(PanelTab::from_key("clipboard"), Some(PanelTab::Shelf));

        assert!(
            PanelTab::from_key("more").is_none(),
            "the removed More drawer has no tab"
        );
        let more: Settings = serde_json::from_str(r#"{"schema":3,"last_tool":"more"}"#)
            .expect("the stale More name must load");
        assert_eq!(more.last_tool, "timer", "More falls back to Timer on load");

        let unknown: Settings = serde_json::from_str(r#"{"schema":3,"last_tool":"files"}"#)
            .expect("an unknown tool must not fail the file");
        assert_eq!(unknown.last_tool, "timer");

        let hand_edited = Settings {
            last_tool: String::from("sideways"),
            ..Settings::default()
        };
        assert_eq!(hand_edited.normalize().last_tool, "timer");

        let hand_more = Settings {
            last_tool: String::from("more"),
            ..Settings::default()
        };
        assert_eq!(
            hand_more.normalize().last_tool,
            "timer",
            "normalize rewrites a persisted More to Timer"
        );
    }

    #[test]
    fn clipboard_limit_clamps_to_ten_through_two_hundred() {
        for (raw, expected) in [
            (0u64, MIN_CLIPBOARD_LIMIT),
            (9, 10),
            (201, 200),
            (999, 200),
            (100_000, 200),
        ] {
            let json = format!(r#"{{"schema":3,"clipboard_limit":{raw}}}"#);
            let settings: Settings = serde_json::from_str(&json).expect("a limit loads");
            assert_eq!(settings.clipboard_limit, expected, "raw {raw}");
        }
        assert_eq!(
            Settings {
                clipboard_limit: 5,
                ..Settings::default()
            }
            .normalize()
            .clipboard_limit,
            MIN_CLIPBOARD_LIMIT
        );
        assert_eq!(clamp_clipboard_limit(50), 50);
    }

    #[test]
    fn schema_three_fields_round_trip() {
        let settings = Settings {
            remember_last_tool: false,
            last_tool: String::from("media"),
            clock_seconds: true,
            clipboard_limit: 120,
            ..Settings::default()
        };
        let json = serde_json::to_string(&settings).expect("settings serialise");
        assert!(json.contains(r#""last_tool":"media""#), "{json}");
        assert!(json.contains(r#""clock_seconds":true"#), "{json}");
        let back: Settings = serde_json::from_str(&json).expect("settings round-trip");
        assert_eq!(back, settings);
    }

    #[test]
    fn missing_motion_fields_default() {
        let settings: Settings =
            serde_json::from_str(r#"{"schema":1,"shape":"notch"}"#).expect("a minimal file loads");
        assert_eq!(settings.open_on, OpenTrigger::Hover);
        assert_eq!(
            settings.hover_open_delay_ms,
            tokens::HOVER_OPEN_DELAY_MS as u32
        );
        assert_eq!(
            settings.hover_leave_delay_ms,
            tokens::HOVER_LEAVE_DELAY_MS as u32
        );
        assert!(!settings.reduce_motion);
    }

    #[test]
    fn unknown_trigger_falls_back_to_hover() {
        let unknown: Settings = serde_json::from_str(
            r#"{"schema":2,"shape":"notch","open_on":"sideways","hover_open_delay_ms":200}"#,
        )
        .expect("an unknown trigger must not fail the file");
        assert_eq!(unknown.open_on, OpenTrigger::Hover);
        assert_eq!(unknown.hover_open_delay_ms, 200);
    }

    #[test]
    fn delays_clamp_on_normalize_without_losing_other_fields() {
        let settings: Settings = serde_json::from_str(
            r#"{"schema":1,"shape":"island","surface":"graphite","display":"secondary","launch_at_startup":true,"reserve_space":true,"exclude_from_capture":true,"hover_open_delay_ms":9000,"hover_leave_delay_ms":9000,"reduce_motion":true}"#,
        )
        .expect("out-of-range delays still parse");
        let normalized = settings.normalize();
        assert_eq!(normalized.hover_open_delay_ms, MAX_HOVER_OPEN_DELAY_MS);
        assert_eq!(normalized.hover_leave_delay_ms, MAX_HOVER_LEAVE_DELAY_MS);
        assert_eq!(normalized.schema, CURRENT_SCHEMA);
        assert_eq!(normalized.shape, Shape::Island);
        assert_eq!(
            normalized.surface,
            Surface::Glass,
            "the iOS shell maps an old graphite file to glass"
        );
        assert_eq!(normalized.display, DisplayChoice::Secondary);
        assert!(normalized.launch_at_startup);
        assert!(normalized.reserve_space);
        assert!(normalized.exclude_from_capture);
        assert!(normalized.reduce_motion);
    }

    #[test]
    fn new_fields_round_trip_and_serialise_lowercase() {
        let settings = Settings {
            open_on: OpenTrigger::Click,
            hover_open_delay_ms: 400,
            hover_leave_delay_ms: 600,
            reduce_motion: true,
            ..Settings::default()
        };
        let json = serde_json::to_string(&settings).expect("settings serialise");
        assert!(json.contains(r#""open_on":"click""#), "{json}");
        let back: Settings = serde_json::from_str(&json).expect("settings round-trip");
        assert_eq!(back, settings);
    }

    #[test]
    fn a_higher_schema_is_left_alone() {
        let settings = Settings {
            schema: 17,
            ..Settings::default()
        };
        assert_eq!(settings.normalize().schema, 17);
    }

    #[test]
    fn theme_serialises_lowercase_and_defaults_to_ios() {
        assert_eq!(Theme::default(), Theme::Ios);
        for (theme, key) in [
            (Theme::Ios, "ios"),
            (Theme::Material, "material"),
            (Theme::Haze, "haze"),
            (Theme::Nthing, "nthing"),
        ] {
            let settings = Settings {
                theme,
                ..Settings::default()
            };
            let encoded = serde_json::to_string(&settings).expect("settings serialise");
            let field = format!(r#""theme":"{key}""#);
            assert!(encoded.contains(&field), "{encoded} must contain {field}");
            let back: Settings = serde_json::from_str(&encoded).expect("settings round-trip");
            assert_eq!(back.theme, theme);
        }

        let old: Settings = serde_json::from_str(r#"{"schema":4,"shape":"notch"}"#)
            .expect("a schema-4 file must still load");
        assert_eq!(
            old.theme,
            Theme::Ios,
            "a file without theme defaults to iOS"
        );

        for key in ["ios", "material", "haze", "nthing"] {
            let json = format!(r#"{{"schema":5,"theme":"{key}"}}"#);
            let settings: Settings = serde_json::from_str(&json).expect("a saved theme must load");
            assert_eq!(settings.theme.key(), key);
        }

        let alias: Settings = serde_json::from_str(r#"{"schema":5,"theme":"nothing"}"#)
            .expect("the old nothing key must still load");
        assert_eq!(alias.theme, Theme::Nthing, "nothing is a load alias");
        assert_eq!(
            alias.theme.key(),
            "nthing",
            "the alias serialises as nthing"
        );

        let macos: Settings = serde_json::from_str(r#"{"schema":12,"theme":"macos"}"#)
            .expect("the retired macOS theme must still load");
        assert_eq!(macos.theme, Theme::Ios, "the macOS dock is the iOS bar now");

        let unknown: Settings = serde_json::from_str(r#"{"schema":5,"theme":"sideways"}"#)
            .expect("an unknown theme must not fail the file");
        assert_eq!(unknown.theme, Theme::Ios);
    }

    #[test]
    fn nothing_name_round_trips_and_clamps() {
        let settings = Settings {
            nothing_name: String::from("  STUDIO\n  "),
            ..Settings::default()
        };
        let normalized = settings.normalize();
        assert_eq!(normalized.nothing_name, "STUDIO");
        let encoded = serde_json::to_string(&normalized).expect("settings serialise");
        assert!(encoded.contains(r#""nothing_name":"STUDIO""#), "{encoded}");
        let back: Settings = serde_json::from_str(&encoded).expect("settings round-trip");
        assert_eq!(back.nothing_name, "STUDIO");

        let long = Settings {
            nothing_name: "N".repeat(64),
            ..Settings::default()
        }
        .normalize();
        assert_eq!(
            long.nothing_name.chars().count(),
            tokens::NOTHING_NAME_MAX_CHARS
        );

        let missing: Settings =
            serde_json::from_str(r#"{"schema":6}"#).expect("a missing name defaults");
        assert!(
            missing.nothing_name.is_empty(),
            "empty keeps the NOTHING wordmark"
        );
    }

    #[test]
    fn schema_seven_round_trips_the_secondary_and_dynamic_colour() {
        assert_eq!(CURRENT_SCHEMA, 16);

        let old: Settings = serde_json::from_str(
            r#"{"schema":6,"custom_accent":[17,34,51],"wallpaper_tint":true}"#,
        )
        .expect("a schema-6 file must still load");
        assert_eq!(old.material_secondary, [0x11, 0x22, 0x33]);
        assert!(
            old.material_dynamic,
            "the old tint flag is the dynamic flag"
        );
        assert_eq!(old.normalize().schema, CURRENT_SCHEMA);

        let settings = Settings {
            theme: Theme::Haze,
            accent_source: AccentSource::Custom,
            material_secondary: [0x11, 0x22, 0x33],
            material_dynamic: true,
            ..Settings::default()
        };
        let encoded = serde_json::to_string(&settings).expect("settings serialise");
        assert!(encoded.contains(r#""accent_source":"custom""#), "{encoded}");
        assert!(
            encoded.contains(r#""material_secondary":[17,34,51]"#),
            "{encoded}"
        );
        assert!(encoded.contains(r#""material_dynamic":true"#), "{encoded}");
        let back: Settings = serde_json::from_str(&encoded).expect("settings round-trip");
        assert_eq!(back, settings);

        let missing: Settings =
            serde_json::from_str(r#"{"schema":7}"#).expect("a missing colour defaults");
        assert_eq!(missing.material_secondary, tokens::MATERIAL_SECONDARY_RGB);
        assert!(!missing.material_dynamic);
    }

    #[test]
    fn dynamic_colour_is_gated_to_accent_aware_shells_and_the_picker_wins() {
        let windows = [0x11, 0x22, 0x33];
        let mut settings = Settings {
            theme: Theme::Material,
            material_dynamic: true,
            accent_source: AccentSource::Windows,
            ..Settings::default()
        };
        assert!(settings.material_dynamic_enabled());
        assert_eq!(settings.resolved_accent_rgb(windows), windows);

        settings.accent_source = AccentSource::Custom;
        settings.material_secondary = [0xAA, 0xBB, 0xCC];
        assert_eq!(settings.resolved_accent_rgb(windows), [0xAA, 0xBB, 0xCC]);

        settings.theme = Theme::Ios;
        assert!(
            !settings.material_dynamic_enabled(),
            "iOS keeps a fixed identity even with a stale tint flag"
        );
    }

    #[test]
    fn old_surface_values_load_and_ios_maps_them_to_glass() {
        for old in ["black", "graphite", "glass"] {
            let json = format!(r#"{{"schema":5,"surface":"{old}"}}"#);
            let settings: Settings = serde_json::from_str(&json).expect("an old surface loads");
            assert_eq!(settings.theme, Theme::Ios);
            assert_eq!(
                settings.normalize().surface,
                Surface::Glass,
                "iOS maps {old} to glass"
            );
        }

        let material: Settings =
            serde_json::from_str(r#"{"schema":5,"theme":"material","surface":"graphite"}"#)
                .expect("a Material file keeps its surface");
        assert_eq!(material.normalize().surface, Surface::Graphite);

        let unknown: Settings = serde_json::from_str(r#"{"schema":5,"surface":"haze"}"#)
            .expect("an unknown surface must not fail the file");
        assert_eq!(unknown.surface, Surface::Glass);
    }
    #[test]
    fn the_three_island_dock_is_on_by_default_and_stays_readable() {
        assert!(Settings::default().taskbar_islands);
        let missing: Settings = serde_json::from_str(r#"{"schema":9,"shape":"notch"}"#)
            .unwrap_or_else(|error| panic!("missing islands must load: {error}"));
        assert!(
            missing.taskbar_islands,
            "an old file gets the island default"
        );
        let explicit: Settings =
            serde_json::from_str(r#"{"schema":12,"shape":"notch","taskbar_islands":false}"#)
                .unwrap_or_else(|error| panic!("explicit islands must load: {error}"));
        assert!(!explicit.taskbar_islands);
    }

    #[test]
    fn default_taskbar_mode_is_the_replacement() {
        assert_eq!(BarMode::default(), BarMode::Takeover);
        assert_eq!(Settings::default().taskbar_mode, BarMode::Takeover);
        assert!(Settings::default().taskbar_enabled);
        let missing: Settings =
            serde_json::from_str(r#"{"schema":11}"#).expect("a missing mode defaults");
        assert_eq!(missing.taskbar_mode, BarMode::Takeover);
    }

    #[test]
    fn schema_nine_legacy_enabled_migrates_to_a_replacement() {
        let old: Settings =
            serde_json::from_str(r#"{"schema":9,"shape":"notch","taskbar_enabled":true}"#)
                .expect("a schema-9 file must still load");
        let normalized = old.normalize();
        assert_eq!(normalized.taskbar_mode, BarMode::Takeover);
        assert!(normalized.taskbar_enabled);
        assert!(!normalized.takeover_ack);
        assert!(normalized.taskbar_all_displays, "all displays defaults on");
        assert_eq!(normalized.schema, CURRENT_SCHEMA);

        let off: Settings =
            serde_json::from_str(r#"{"schema":9,"shape":"notch","taskbar_enabled":false}"#)
                .expect("a disabled schema-9 file loads");
        assert_eq!(off.normalize().taskbar_mode, BarMode::Off);
    }

    #[test]
    fn schema_eleven_round_trips_off_and_replacement_and_rejects_two_bars() {
        assert_eq!(CURRENT_SCHEMA, 16);
        for (mode, key) in [(BarMode::Off, "off"), (BarMode::Takeover, "takeover")] {
            let settings = Settings {
                taskbar_mode: mode,
                taskbar_enabled: !matches!(mode, BarMode::Off),
                takeover_ack: mode == BarMode::Takeover,
                ..Settings::default()
            };
            let encoded = serde_json::to_string(&settings).expect("settings serialise");
            let field = format!(r#""taskbar_mode":"{key}""#);
            assert!(encoded.contains(&field), "{encoded} must contain {field}");
            let back: Settings = serde_json::from_str(&encoded).expect("settings round-trip");
            assert_eq!(back.taskbar_mode, mode);
            assert_eq!(back.takeover_ack, settings.takeover_ack);
        }

        let legacy: Settings = serde_json::from_str(r#"{"schema":10,"taskbar_mode":"augment"}"#)
            .expect("a legacy augment file must still load");
        assert_eq!(
            legacy.taskbar_mode,
            BarMode::Takeover,
            "augment migrates to replacement, never a second bar"
        );

        let unknown: Settings = serde_json::from_str(r#"{"schema":11,"taskbar_mode":"sideways"}"#)
            .expect("an unknown mode must not fail the file");
        assert_eq!(
            unknown.taskbar_mode,
            BarMode::Off,
            "unknown never means takeover"
        );

        let missing: Settings =
            serde_json::from_str(r#"{"schema":11}"#).expect("a missing mode defaults");
        assert_eq!(missing.taskbar_mode, BarMode::Takeover);
        assert!(missing.taskbar_all_displays);
        assert!(!missing.takeover_ack);
    }

    #[test]
    fn schema_eight_defaults_the_bar_off_and_round_trips_the_theme() {
        let old: Settings = serde_json::from_str(r#"{"schema":7,"shape":"island"}"#)
            .expect("a schema-7 file must still load");
        assert!(!old.taskbar_enabled, "the bar is off by default");
        assert_eq!(old.clone().normalize().taskbar_mode, BarMode::Off);
        assert_eq!(old.taskbar_theme, BarTheme::FollowNotch);
        assert!(!old.taskbar_reserve_space);
        assert!(old.taskbar_auto_hide, "the dock auto-hides by default");
        assert!(!old.taskbar_search_bar);
        assert!(!old.taskbar_acrylic);
        assert_eq!(old.taskbar_layout, TaskbarLayout::Centered);
        assert_eq!(old.taskbar_dock_size, DockSize::Medium);
        assert!(
            old.taskbar_tray,
            "a missing tray value defaults on for the capsule"
        );
        assert_eq!(old.normalize().schema, CURRENT_SCHEMA);

        for (theme, key, resolved) in [
            (BarTheme::FollowNotch, "follow", Theme::Haze),
            (BarTheme::Material, "material", Theme::Material),
            (BarTheme::Haze, "haze", Theme::Haze),
            (BarTheme::Ios, "ios", Theme::Ios),
            (BarTheme::Nthing, "nthing", Theme::Nthing),
        ] {
            let settings = Settings {
                taskbar_mode: BarMode::Takeover,
                taskbar_enabled: true,
                taskbar_theme: theme,
                taskbar_reserve_space: false,
                taskbar_auto_hide: true,
                taskbar_acrylic: true,
                theme: Theme::Haze,
                ..Settings::default()
            };
            assert_eq!(theme.resolve(Theme::Haze), resolved);
            let encoded = serde_json::to_string(&settings).expect("settings serialise");
            let field = format!(r#""taskbar_theme":"{key}""#);
            assert!(encoded.contains(&field), "{encoded} must contain {field}");
            assert!(
                encoded.contains(r#""taskbar_mode":"takeover""#),
                "{encoded}"
            );
            let back: Settings = serde_json::from_str(&encoded).expect("settings round-trip");
            assert_eq!(back, settings);
        }

        let alias: Settings = serde_json::from_str(r#"{"schema":8,"taskbar_theme":"nothing"}"#)
            .expect("the old nothing bar key must still load");
        assert_eq!(
            alias.taskbar_theme,
            BarTheme::Nthing,
            "nothing is a bar-theme load alias"
        );

        let unknown: Settings = serde_json::from_str(r#"{"schema":8,"taskbar_theme":"sideways"}"#)
            .expect("an unknown bar theme must not fail the file");
        assert_eq!(unknown.taskbar_theme, BarTheme::FollowNotch);

        let macos: Settings = serde_json::from_str(r#"{"schema":12,"taskbar_theme":"macos"}"#)
            .expect("the retired macOS bar theme must still load");
        assert_eq!(
            macos.taskbar_theme,
            BarTheme::Ios,
            "the macOS bar choice is the iOS dock now"
        );

        let follows = Settings {
            taskbar_theme: BarTheme::FollowNotch,
            theme: Theme::Material,
            ..Settings::default()
        };
        assert_eq!(follows.resolved_bar_theme(), Theme::Material);
    }

    #[test]
    fn taskbar_layout_defaults_to_centered_and_round_trips_split() {
        let old: Settings = serde_json::from_str(r#"{"schema":8,"taskbar_enabled":true}"#)
            .expect("a schema-8 file must still load");
        assert_eq!(old.taskbar_layout, TaskbarLayout::Centered);

        for (layout, key) in [
            (TaskbarLayout::Centered, "centered"),
            (TaskbarLayout::Split, "split"),
        ] {
            let settings = Settings {
                taskbar_layout: layout,
                ..Settings::default()
            };
            let encoded = serde_json::to_string(&settings).expect("settings serialise");
            let field = format!(r#""taskbar_layout":"{key}""#);
            assert!(encoded.contains(&field), "{encoded} must contain {field}");
            let back: Settings = serde_json::from_str(&encoded).expect("settings round-trip");
            assert_eq!(back.taskbar_layout, layout);
        }

        let unknown: Settings = serde_json::from_str(r#"{"schema":9,"taskbar_layout":"sideways"}"#)
            .expect("an unknown layout must not fail the file");
        assert_eq!(unknown.taskbar_layout, TaskbarLayout::Centered);
    }

    #[test]
    fn dock_size_and_tray_round_trip_and_clamp_unknown_values() {
        assert_eq!(DockSize::default(), DockSize::Medium);
        assert_eq!(DockSize::Medium.tile(), tokens::BAR_DOCK_MEDIUM_TILE);
        assert_eq!(DockSize::Small.tile(), tokens::BAR_DOCK_SMALL_TILE);
        assert_eq!(DockSize::Large.tile(), tokens::BAR_DOCK_LARGE_TILE);

        for (size, key) in [
            (DockSize::Small, "small"),
            (DockSize::Medium, "medium"),
            (DockSize::Large, "large"),
        ] {
            let settings = Settings {
                taskbar_dock_size: size,
                taskbar_tray: true,
                ..Settings::default()
            };
            let encoded = serde_json::to_string(&settings).expect("settings serialise");
            let field = format!(r#""taskbar_dock_size":"{key}""#);
            assert!(encoded.contains(&field), "{encoded} must contain {field}");
            assert!(encoded.contains(r#""taskbar_tray":true"#), "{encoded}");
            let back: Settings = serde_json::from_str(&encoded).expect("settings round-trip");
            assert_eq!(back.taskbar_dock_size, size);
            assert!(back.taskbar_tray);
        }

        let unknown: Settings =
            serde_json::from_str(r#"{"schema":12,"taskbar_dock_size":"giant"}"#)
                .expect("an unknown dock size must not fail the file");
        assert_eq!(unknown.taskbar_dock_size, DockSize::Medium);

        let missing: Settings =
            serde_json::from_str(r#"{"schema":12}"#).expect("missing dock settings default");
        assert_eq!(missing.taskbar_dock_size, DockSize::Medium);
        assert!(missing.taskbar_tray, "missing tray defaults on");
        assert!(
            missing.normalize().taskbar_tray,
            "old files migrate the tray on"
        );
    }

    #[test]
    fn auto_hide_defaults_on_and_derives_the_reservation() {
        assert!(Settings::default().taskbar_auto_hide, "auto-hide ships on");
        assert!(
            !Settings::default().taskbar_reserve_space,
            "the default dock reserves nothing because it peeks"
        );

        let missing: Settings =
            serde_json::from_str(r#"{"schema":12}"#).expect("missing auto-hide defaults on");
        assert!(missing.taskbar_auto_hide);

        let old: Settings = serde_json::from_str(
            r#"{"schema":12,"taskbar_auto_hide":false,"taskbar_reserve_space":false}"#,
        )
        .expect("an old static file loads");
        let normalized = old.normalize();
        assert!(!normalized.taskbar_auto_hide);
        assert!(
            normalized.taskbar_reserve_space,
            "a static bar always reserves, even if the old file said otherwise"
        );

        let peeking = Settings {
            taskbar_auto_hide: true,
            taskbar_reserve_space: true,
            ..Settings::default()
        }
        .normalize();
        assert!(
            !peeking.taskbar_reserve_space,
            "auto-hide never reserves, even if a stale file asked for it"
        );
    }

    #[test]
    fn taskbar_pins_default_empty_and_round_trip_unknown_ids() {
        assert!(Settings::default().taskbar_pins.is_empty());
        let missing: Settings =
            serde_json::from_str(r#"{"schema":12}"#).expect("a missing pin list defaults");
        assert!(missing.taskbar_pins.is_empty());

        let settings = Settings {
            taskbar_pins: vec![
                String::from("notepad"),
                String::from("shell:AppsFolder\\Pkg!App"),
                String::from("unknown-future-id"),
            ],
            ..Settings::default()
        };
        let encoded = serde_json::to_string(&settings).expect("settings serialise");
        let back: Settings = serde_json::from_str(&encoded).expect("settings round-trip");
        assert_eq!(back.taskbar_pins, settings.taskbar_pins);
        assert_eq!(back.normalize().schema, CURRENT_SCHEMA);
    }

    #[test]
    fn sanitize_taskbar_pins_trims_drops_malformed_dedupes_and_caps() {
        let mut pins = vec![
            String::from("  notepad  "),
            String::new(),
            String::from("   "),
            String::from("bad\nid"),
            String::from("long-"),
            String::from("notepad"),
            "x".repeat(MAX_TASKBAR_PIN_LEN + 1),
        ];
        pins.push("b".repeat(MAX_TASKBAR_PIN_LEN));
        let clean = sanitize_taskbar_pins(&pins);
        assert_eq!(clean[0], "notepad");
        assert_eq!(clean[1], "long-");
        assert_eq!(clean[2], "b".repeat(MAX_TASKBAR_PIN_LEN));
        assert_eq!(clean.len(), 3);

        let mut many: Vec<String> = (0..100).map(|index| format!("app-{index}")).collect();
        many.insert(1, String::from("app-0"));
        let capped = sanitize_taskbar_pins(&many);
        assert_eq!(capped.len(), MAX_TASKBAR_PINS);
        assert_eq!(capped[0], "app-0");
        assert_eq!(capped[1], "app-1");

        let loaded: Settings =
            serde_json::from_str(r#"{"schema":12,"taskbar_pins":["  a  ","","a","bad\u0007id"]}"#)
                .expect("a hand-edited pin list loads");
        assert_eq!(loaded.normalize().taskbar_pins, vec![String::from("a")]);
    }

    #[test]
    fn schema_twelve_loads_search_defaults_and_normalizes_to_sixteen() {
        use openotch_platform::search::{SearchSettings, SearchShortcut, WebEngine};

        let old: Settings = serde_json::from_str(r#"{"schema":12,"shape":"island"}"#)
            .expect("a schema-12 file must still load");
        assert_eq!(old.search, SearchSettings::default());
        let normalized = old.normalize();
        assert_eq!(normalized.schema, 16);
        assert_eq!(normalized.schema, CURRENT_SCHEMA);
        assert_eq!(normalized.search, SearchSettings::default());
        assert!(normalized.search.hypersearch_enabled);
        assert!(normalized.search.global_shortcut_enabled);
        assert_eq!(normalized.search.shortcut, SearchShortcut::AltSpace);
        assert_eq!(normalized.search.web_engine, WebEngine::Google);
        assert_eq!(normalized.search.file_limit, 7);
        assert_eq!(normalized.search.bar_search_engine, SearchEngine::Windows);
        assert_eq!(normalized.search.uninstall_mode, UninstallMode::Direct);
        assert!(
            !normalized.search.bar_search_opens_hypersearch,
            "schema 12 migrates HyperSearch off: Windows Search is the default"
        );

        let edited: Settings = serde_json::from_str(
            r#"{"schema":12,"search":{"file_limit":99,"hypersearch_enabled":false,"windows_search_content":true,"bar_search_opens_hypersearch":true,"bar_search_engine":"hypersearch"}}"#,
        )
        .expect("a hand-edited search block loads and normalizes");
        let normalized = edited.normalize();
        assert_eq!(normalized.schema, 16);
        assert_eq!(normalized.search.file_limit, 14);
        assert!(!normalized.search.hypersearch_enabled);
        assert!(!normalized.search.windows_search_content);
        assert_eq!(
            normalized.search.bar_search_engine,
            SearchEngine::Windows,
            "schema 13 and older always migrate the old engine to Windows Search"
        );
        assert!(!normalized.search.bar_search_opens_hypersearch);
        let json = serde_json::to_string(&normalized).expect("schema 16 serialises");
        assert!(json.contains(r#""schema":16"#), "{json}");
        assert!(json.contains(r#""search":{"#), "{json}");
        let back: Settings = serde_json::from_str(&json).expect("schema 16 round-trips");
        assert_eq!(back, normalized);
    }

    #[test]
    fn schema_thirteen_migrates_affordance_pins_and_preview_defaults() {
        let old: Settings = serde_json::from_str(
            r#"{"schema":13,"shape":"notch","taskbar_search_bar":true,"taskbar_pins":["  notepad  ","","notepad","bad\u0007id"],"search":{"bar_search_opens_hypersearch":true}}"#,
        )
        .expect("a schema-13 file must still load");
        assert_eq!(old.taskbar_search_affordance, SearchAffordance::Field);
        let normalized = old.normalize();
        assert_eq!(normalized.schema, CURRENT_SCHEMA);
        assert_eq!(
            normalized.taskbar_search_affordance,
            SearchAffordance::Field,
            "old true keeps the field choice"
        );
        assert!(normalized.taskbar_search_bar, "the mirror follows Field");
        assert_eq!(normalized.search.bar_search_engine, SearchEngine::Windows);
        assert_eq!(normalized.search.uninstall_mode, UninstallMode::Direct);
        assert!(!normalized.search.bar_search_opens_hypersearch);
        assert_eq!(
            normalized.start_pins,
            vec![String::from("notepad")],
            "start pins seed from the sanitized legacy dock pins"
        );
        assert!(normalized.preview_enabled);
        assert_eq!(normalized.preview_size_percent, 100);
        assert!(!normalized.preview_middle_click_close);

        let icon: Settings = serde_json::from_str(r#"{"schema":13,"taskbar_search_bar":false}"#)
            .expect("an old icon file loads");
        let icon = icon.normalize();
        assert_eq!(
            icon.taskbar_search_affordance,
            SearchAffordance::Icon,
            "old false keeps the icon choice"
        );
        assert!(!icon.taskbar_search_bar);

        let missing: Settings =
            serde_json::from_str(r#"{"schema":13}"#).expect("a file without the old bool loads");
        assert_eq!(
            missing.normalize().taskbar_search_affordance,
            SearchAffordance::Icon,
            "missing old bool means the old icon default"
        );

        let edited: Settings = serde_json::from_str(
            r#"{"schema":13,"taskbar_search_bar":true,"taskbar_search_affordance":"hide","start_pins":["ignored"],"preview_enabled":false,"preview_size_percent":20,"preview_middle_click_close":true}"#,
        )
        .expect("hand-edited schema-13 fields load");
        let normalized = edited.normalize();
        assert_eq!(
            normalized.taskbar_search_affordance,
            SearchAffordance::Field,
            "schema 13 ignores a hand-edited new affordance and migrates the bool"
        );
        assert_eq!(
            normalized.start_pins,
            Vec::<String>::new(),
            "schema 13 seeds start pins from the dock pins, not a new field"
        );
        assert!(normalized.preview_enabled);
        assert_eq!(normalized.preview_size_percent, 100);
        assert!(!normalized.preview_middle_click_close);
    }

    #[test]
    fn schema_fourteen_keeps_canonical_values_and_clamps_preview_size() {
        assert_eq!(
            Settings::default().taskbar_search_affordance,
            SearchAffordance::Field
        );
        assert!(
            Settings::default().taskbar_search_bar,
            "the default mirror matches Field"
        );
        assert_eq!(
            Settings::default().search.bar_search_engine,
            SearchEngine::Windows
        );
        assert!(!Settings::default().search.bar_search_opens_hypersearch);
        assert!(Settings::default().preview_enabled);
        assert_eq!(Settings::default().preview_size_percent, 100);
        assert!(!Settings::default().preview_middle_click_close);

        let canonical: Settings = serde_json::from_str(
            r#"{"schema":14,"taskbar_search_affordance":"hide","taskbar_search_bar":true,"taskbar_pins":["notepad"],"start_pins":["  calc  ","calc",""],"preview_enabled":false,"preview_size_percent":150,"preview_middle_click_close":true,"search":{"bar_search_engine":"hypersearch","uninstall_mode":"windows-settings","bar_search_opens_hypersearch":false}}"#,
        )
        .expect("a schema-14 file loads");
        let normalized = canonical.normalize();
        assert_eq!(normalized.schema, CURRENT_SCHEMA);
        assert_eq!(normalized.taskbar_search_affordance, SearchAffordance::Hide);
        assert!(!normalized.taskbar_search_bar, "mirror rewrites from Hide");
        assert_eq!(normalized.taskbar_pins, vec![String::from("notepad")]);
        assert_eq!(normalized.start_pins, vec![String::from("calc")]);
        assert!(!normalized.preview_enabled);
        assert_eq!(normalized.preview_size_percent, 150);
        assert!(normalized.preview_middle_click_close);
        assert_eq!(
            normalized.search.bar_search_engine,
            SearchEngine::HyperSearch
        );
        assert_eq!(
            normalized.search.uninstall_mode,
            UninstallMode::WindowsSettings
        );
        assert!(
            normalized.search.bar_search_opens_hypersearch,
            "the HyperSearch engine rewrites the legacy search mirror on"
        );

        let windows: Settings = serde_json::from_str(
            r#"{"schema":14,"taskbar_search_affordance":"icon","taskbar_search_bar":true,"search":{"bar_search_engine":"windows","bar_search_opens_hypersearch":true}}"#,
        )
        .expect("a hand-edited schema-14 file loads");
        let windows = windows.normalize();
        assert_eq!(windows.taskbar_search_affordance, SearchAffordance::Icon);
        assert!(!windows.taskbar_search_bar);
        assert_eq!(windows.search.bar_search_engine, SearchEngine::Windows);
        assert!(!windows.search.bar_search_opens_hypersearch);

        for (raw, expected) in [
            (0u32, 60u8),
            (59, 60),
            (60, 60),
            (200, 200),
            (201, 200),
            (9999, 200),
        ] {
            let json = format!(r#"{{"schema":14,"preview_size_percent":{raw}}}"#);
            let settings: Settings = serde_json::from_str(&json).expect("preview size loads");
            assert_eq!(
                settings.normalize().preview_size_percent,
                expected,
                "raw {raw}"
            );
        }
        let low = Settings {
            preview_size_percent: 1,
            ..Settings::default()
        };
        assert_eq!(low.normalize().preview_size_percent, 60);

        let unknown: Settings = serde_json::from_str(
            r#"{"schema":14,"taskbar_search_affordance":"sideways","preview_size_percent":"large"}"#,
        )
        .expect("unknown affordance and wrong preview type still load");
        let unknown = unknown.normalize();
        assert_eq!(unknown.taskbar_search_affordance, SearchAffordance::Field);
        assert_eq!(unknown.preview_size_percent, 100);

        let wrong_types: Settings = serde_json::from_str(
            r#"{"schema":14,"taskbar_search_affordance":7,"preview_size_percent":-40}"#,
        )
        .expect("wrong affordance and preview types still load");
        assert_eq!(
            wrong_types.taskbar_search_affordance,
            SearchAffordance::Field
        );
        assert_eq!(wrong_types.normalize().preview_size_percent, 60);
        let negative_size: Settings =
            serde_json::from_str(r#"{"schema":14,"preview_size_percent":-40}"#)
                .expect("a negative preview size clamps instead of failing");
        assert_eq!(negative_size.normalize().preview_size_percent, 60);
        let float_size: Settings =
            serde_json::from_str(r#"{"schema":14,"preview_size_percent":150.6}"#)
                .expect("a float preview size clamps instead of failing");
        assert_eq!(float_size.normalize().preview_size_percent, 151);
    }

    #[test]
    fn schema_fifteen_round_trips_new_fields_and_sanitizes_lists() {
        use crate::notch::CollapsedStyle;

        let defaults = Settings::default();
        assert_eq!(defaults.schema, CURRENT_SCHEMA);
        assert_eq!(defaults.timer_duration_secs, 25 * 60);
        assert_eq!(defaults.collapsed_style, CollapsedStyle::Bar);
        assert!(defaults.shelf_files.is_empty());
        assert!(defaults.links.is_empty());
        assert!(defaults.capture_windows_key);
        assert!(defaults.taskbar_tray);
        assert_eq!(
            default_collapsed_style(),
            CollapsedStyle::Bar,
            "the default style is the full bar"
        );

        let settings = Settings {
            schema: CURRENT_SCHEMA,
            timer_duration_secs: 30 * 60,
            collapsed_style: CollapsedStyle::MinimalLine,
            shelf_files: vec![
                PathBuf::from(r"C:\Openotch\brief.pdf"),
                PathBuf::from(r"C:\Openotch\brief.pdf"),
                PathBuf::from(r"C:\Openotch\notes.md"),
            ],
            links: vec![
                SavedLink {
                    title: String::from("Docs"),
                    url: String::from("https://example.com/docs"),
                },
                SavedLink {
                    title: String::from("Duplicate"),
                    url: String::from("https://example.com/docs"),
                },
                SavedLink {
                    title: String::from("Bad"),
                    url: String::from("file:///C:/secret"),
                },
            ],
            capture_windows_key: false,
            taskbar_tray: false,
            ..Settings::default()
        };
        let encoded = serde_json::to_string(&settings).expect("schema 16 serialises");
        assert!(encoded.contains(r#""schema":16"#), "{encoded}");
        assert!(
            encoded.contains(r#""collapsed_style":"minimalline""#),
            "{encoded}"
        );
        assert!(
            encoded.contains(r#""capture_windows_key":false"#),
            "{encoded}"
        );
        let back: Settings = serde_json::from_str(&encoded).expect("schema 16 round-trips");
        assert_eq!(back.timer_duration_secs, 30 * 60);
        assert_eq!(back.collapsed_style, CollapsedStyle::MinimalLine);
        assert!(!back.capture_windows_key);
        assert!(!back.taskbar_tray);

        let normalized = back.normalize();
        assert_eq!(normalized.schema, CURRENT_SCHEMA);
        assert_eq!(
            normalized.shelf_files.len(),
            2,
            "the duplicate path is dropped on normalize"
        );
        assert_eq!(
            normalized.links.len(),
            1,
            "invalid and duplicate links drop on normalize"
        );
        assert_eq!(normalized.links[0].url, "https://example.com/docs");
        assert!(
            !normalized.taskbar_tray,
            "schema 15 keeps an explicit tray off"
        );
        assert!(
            !normalized.capture_windows_key,
            "schema 15 keeps an explicit capture choice"
        );
        assert_eq!(normalized.collapsed_style, CollapsedStyle::MinimalLine);
    }

    #[test]
    fn schema_fourteen_migrates_tray_and_capture_and_clamps_timer_and_lists() {
        use crate::notch::CollapsedStyle;

        let old: Settings = serde_json::from_str(
            r#"{"schema":14,"taskbar_tray":false,"capture_windows_key":false,"timer_duration_secs":99999,"collapsed_style":"minimal-line"}"#,
        )
        .expect("a schema-14 file loads");
        assert_eq!(old.collapsed_style, CollapsedStyle::MinimalLine);
        let normalized = old.normalize();
        assert_eq!(normalized.schema, CURRENT_SCHEMA);
        assert!(
            normalized.taskbar_tray,
            "schema 14 migrates the tray capsule on"
        );
        assert!(
            normalized.capture_windows_key,
            "schema 14 migrates Win-key capture on"
        );
        assert_eq!(
            normalized.timer_duration_secs,
            crate::timer::MAX_TIMER_DURATION_SECS
        );
        assert_eq!(normalized.collapsed_style, CollapsedStyle::MinimalLine);

        let unknown: Settings =
            serde_json::from_str(r#"{"schema":14,"collapsed_style":"sideways"}"#)
                .expect("an unknown collapsed style falls back");
        assert_eq!(unknown.collapsed_style, CollapsedStyle::Bar);

        let missing: Settings =
            serde_json::from_str(r#"{"schema":14}"#).expect("missing schema 15 fields default");
        assert_eq!(missing.timer_duration_secs, 25 * 60);
        assert_eq!(missing.collapsed_style, CollapsedStyle::Bar);
        assert!(missing.capture_windows_key);
        assert!(missing.taskbar_tray);
        assert!(missing.shelf_files.is_empty());
        assert!(missing.links.is_empty());

        let low = Settings {
            timer_duration_secs: 1,
            ..Settings::default()
        };
        assert_eq!(
            low.normalize().timer_duration_secs,
            crate::timer::MIN_TIMER_DURATION_SECS
        );

        let many_paths: Vec<PathBuf> = (0..80)
            .map(|index| PathBuf::from(format!(r"C:\Openotch\file-{index}.txt")))
            .collect();
        let many_links: Vec<SavedLink> = (0..40)
            .map(|index| SavedLink {
                title: format!("Site {index}"),
                url: format!("https://example.com/{index}"),
            })
            .collect();
        let bounded = Settings {
            shelf_files: many_paths,
            links: many_links,
            ..Settings::default()
        }
        .normalize();
        assert_eq!(bounded.shelf_files.len(), MAX_SHELF_FILES);
        assert_eq!(bounded.links.len(), MAX_LINKS);
    }

    #[test]
    fn schema_seventeen_is_left_untouched_with_canonical_fields() {
        let higher: Settings = serde_json::from_str(
            r#"{"schema":17,"taskbar_tray":false,"capture_windows_key":false,"taskbar_search_affordance":"icon","taskbar_search_bar":true,"start_pins":["calc"],"preview_enabled":false,"preview_size_percent":250,"search":{"bar_search_engine":"hypersearch","uninstall_mode":"direct"}}"#,
        )
        .expect("a future schema loads");
        let normalized = higher.normalize();
        assert_eq!(normalized.schema, 17, "a higher schema stays untouched");
        assert!(!normalized.taskbar_tray, "a future schema keeps its tray");
        assert!(!normalized.capture_windows_key);
        assert_eq!(normalized.taskbar_search_affordance, SearchAffordance::Icon);
        assert!(
            !normalized.taskbar_search_bar,
            "mirror still follows the affordance"
        );
        assert_eq!(normalized.start_pins, vec![String::from("calc")]);
        assert!(!normalized.preview_enabled);
        assert_eq!(
            normalized.preview_size_percent, 200,
            "the scale stays clamped"
        );
        assert_eq!(
            normalized.search.bar_search_engine,
            SearchEngine::HyperSearch
        );
        assert!(normalized.search.bar_search_opens_hypersearch);
    }

    #[test]
    fn search_affordance_wire_keys_round_trip_and_unknown_falls_back() {
        for (affordance, key) in [
            (SearchAffordance::Field, "field"),
            (SearchAffordance::Icon, "icon"),
            (SearchAffordance::Hide, "hide"),
        ] {
            let settings = Settings {
                taskbar_search_affordance: affordance,
                taskbar_search_bar: affordance == SearchAffordance::Field,
                ..Settings::default()
            };
            let encoded = serde_json::to_string(&settings).expect("settings serialise");
            let field = format!(r#""taskbar_search_affordance":"{key}""#);
            assert!(encoded.contains(&field), "{encoded} must contain {field}");
            let back: Settings = serde_json::from_str(&encoded).expect("round-trip");
            assert_eq!(back.taskbar_search_affordance, affordance);
        }
        let missing: Settings =
            serde_json::from_str(r#"{"schema":14}"#).expect("missing affordance defaults");
        assert_eq!(missing.taskbar_search_affordance, SearchAffordance::Field);
        for (key, expected) in [
            ("field", SearchAffordance::Field),
            ("icon", SearchAffordance::Icon),
            ("hide", SearchAffordance::Hide),
        ] {
            let json = format!(r#"{{"schema":14,"taskbar_search_affordance":"{key}"}}"#);
            let parsed: Settings = serde_json::from_str(&json).expect("known key loads");
            assert_eq!(parsed.taskbar_search_affordance, expected);
        }
    }

    #[test]
    fn extras_default_every_flag_off_with_threshold_82() {
        let defaults = Extras::default();
        assert!(!defaults.memory_panel);
        assert!(!defaults.memory_auto_clean);
        assert_eq!(defaults.memory_auto_threshold, 82);
        assert!(!defaults.storage_cleaner);
        assert!(!defaults.shelf_tiles);
        assert!(!defaults.clipboard_categories);
        assert!(!defaults.wallpaper_picker);
        assert!(!defaults.live_wallpaper);
        assert!(!defaults.quick_commands);
        assert!(!defaults.system_widgets);
        assert!(!defaults.weather);
        assert!(defaults.weather_city.is_empty());
        assert!(!defaults.github);
        assert!(defaults.github_user.is_empty());
        assert!(!defaults.ai_usage);
        assert!(!defaults.media_lyrics);
        assert!(!defaults.todo);
        assert!(!defaults.capture_tools);
        assert!(!defaults.clipboard_manager);
        assert!(!defaults.quick_look);
        assert!(!defaults.dock_extras);

        let settings = Settings::default();
        assert_eq!(settings.extras, Extras::default());
        assert_eq!(settings.extras(), &Extras::default());
        assert_eq!(settings.schema, 16);
    }

    #[test]
    fn extras_round_trip_with_enabled_flags() {
        let extras = Extras {
            memory_panel: true,
            memory_auto_clean: true,
            memory_auto_threshold: 70,
            storage_cleaner: true,
            shelf_tiles: true,
            clipboard_categories: true,
            wallpaper_picker: true,
            live_wallpaper: true,
            quick_commands: true,
            system_widgets: true,
            weather: true,
            weather_city: String::from("Berlin"),
            github: true,
            github_user: String::from("octocat"),
            ai_usage: true,
            media_lyrics: true,
            todo: true,
            capture_tools: true,
            clipboard_manager: true,
            quick_look: true,
            dock_extras: true,
        };
        let settings = Settings {
            extras: extras.clone(),
            ..Settings::default()
        };
        let encoded = serde_json::to_string(&settings).expect("settings serialise");
        assert!(encoded.contains(r#""extras":{"#), "{encoded}");
        assert!(encoded.contains(r#""weather_city":"Berlin""#), "{encoded}");
        assert!(encoded.contains(r#""github_user":"octocat""#), "{encoded}");
        let back: Settings = serde_json::from_str(&encoded).expect("settings round-trip");
        assert_eq!(back.extras, extras);
        assert_eq!(back.extras().memory_auto_threshold, 70);
    }

    #[test]
    fn schema_fifteen_json_without_extras_defaults_and_upgrades_to_sixteen() {
        let old: Settings = serde_json::from_str(
            r#"{"schema":15,"shape":"island","clock_seconds":true,"timer_duration_secs":1800,"collapsed_style":"minimalline"}"#,
        )
        .expect("a schema-15 file must still load");
        assert_eq!(old.extras, Extras::default());
        let normalized = old.normalize();
        assert_eq!(normalized.schema, 16);
        assert_eq!(normalized.schema, CURRENT_SCHEMA);
        assert_eq!(normalized.shape, Shape::Island);
        assert!(normalized.clock_seconds);
        assert_eq!(normalized.timer_duration_secs, 1800);
        assert_eq!(normalized.collapsed_style, CollapsedStyle::MinimalLine);
        assert_eq!(
            normalized.extras,
            Extras::default(),
            "schema 15 upgrades with every extra off"
        );

        let stray: Settings = serde_json::from_str(
            r#"{"schema":15,"extras":{"weather":true,"memory_auto_threshold":10}}"#,
        )
        .expect("a stray extras block still loads");
        let migrated = stray.normalize();
        assert_eq!(migrated.schema, 16);
        assert_eq!(
            migrated.extras,
            Extras::default(),
            "schema 15 ignores a stray extras block and migrates to defaults"
        );
    }

    #[test]
    fn extras_threshold_clamps_and_text_sanitizes() {
        for (raw, expected) in [
            (10u8, 50u8),
            (49, 50),
            (50, 50),
            (82, 82),
            (95, 95),
            (96, 95),
            (200, 95),
        ] {
            let settings = Settings {
                extras: Extras {
                    memory_auto_threshold: raw,
                    ..Extras::default()
                },
                ..Settings::default()
            };
            assert_eq!(
                settings.normalize().extras.memory_auto_threshold,
                expected,
                "raw {raw}"
            );
        }

        let loaded: Settings = serde_json::from_str(
            r#"{"schema":16,"extras":{"weather_city":"  New\nYork\u0007  ","github_user":"  octo\u0000cat  "}}"#,
        )
        .expect("hand-edited extras load");
        let normalized = loaded.normalize();
        assert_eq!(normalized.extras.weather_city, "NewYork");
        assert_eq!(normalized.extras.github_user, "octocat");

        let bounded = Settings {
            extras: Extras {
                weather_city: "c".repeat(80),
                github_user: "u".repeat(80),
                ..Extras::default()
            },
            ..Settings::default()
        }
        .normalize();
        assert_eq!(
            bounded.extras.weather_city.chars().count(),
            MAX_EXTRAS_TEXT_CHARS
        );
        assert_eq!(
            bounded.extras.github_user.chars().count(),
            MAX_EXTRAS_TEXT_CHARS
        );

        let missing: Settings =
            serde_json::from_str(r#"{"schema":15}"#).expect("missing extras defaults");
        assert_eq!(missing.extras, Extras::default());
        assert_eq!(missing.normalize().schema, 16);
    }
}
