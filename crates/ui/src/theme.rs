//! The shell theme identity and the tokens each theme renders with.
//!
//! [`Theme`] is the persisted choice. [`ThemeTokens`] is the value the view
//! reads instead of matching the theme at every call site. The iOS shell keeps
//! its measured glass/token set, Haze draws three sheet islands and panels,
//! Material keeps its tonal surfaces, and Nothing has its monochrome hairline
//! set.

use rune::tok::TextStyle;
use rune::{Color, Curve, Shadow, Spring};

use crate::ios_tokens;
use crate::tokens;

mod popover;

pub use popover::{
    AccountMenuTokens, MenuTokens, PowerMenuTokens, PreviewSkinKind, PreviewTokens,
    TrayOverflowTokens,
};

/// The shell drawn by the open panel and collapsed bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    /// The iOS shell: the ten-icon rail, glass body and clock/battery bar.
    #[default]
    Ios,
    /// The historical material shell: the seven-tab rail and the plain clock.
    Material,
    /// The Haze skin: three sheet islands over the shared panel host.
    Haze,
    /// Reserved for the Nthing skin.
    ///
    /// The layout is today's Material shell until the skin lands.
    Nthing,
}

impl Theme {
    /// The lower-case key used by the settings file.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Theme::Ios => "ios",
            Theme::Material => "material",
            Theme::Haze => "haze",
            Theme::Nthing => "nthing",
        }
    }

    /// Whether this shell can lift its body with the dynamic secondary tint.
    ///
    /// Every shell takes the live accent, but only Material and Haze own a
    /// tonal body. iOS keeps measured glass and Nothing keeps its monochrome
    /// page, so neither takes the persisted dynamic flag.
    #[must_use]
    pub const fn uses_dynamic_color(self) -> bool {
        matches!(self, Theme::Material | Theme::Haze)
    }

    /// Whether this shell draws the three floating islands.
    ///
    /// The iOS dock, the Material bar and Haze split into the same three-island
    /// anatomy; Nothing keeps the single capsule.
    #[must_use]
    pub const fn uses_islands(self) -> bool {
        matches!(self, Theme::Ios | Theme::Material | Theme::Haze)
    }
}

/// The icon alias module a theme's rail uses.
///
/// Every theme draws the same Apache-2.0 Material Symbols Rounded catalogue
/// in [`crate::icons_ms`]; the variant only selects which alias module (and
/// its legacy names) a renderer names. Skin differences live in ink and size
/// tokens, never in a second glyph family.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconSet {
    /// The iOS alias module `icons_ios`.
    Ios,
    /// The Material alias module `icons_material`.
    Material,
    /// The Haze alias module `icons_haze`.
    Haze,
    /// The Nothing alias module `icons_nothing`.
    Nothing,
}

/// The type scale a theme's surface uses.
#[derive(Clone, Copy, Debug)]
pub struct TypeScale {
    /// The collapsed clock or the clock face.
    pub clock: TextStyle,
    /// A panel title or the now-playing line.
    pub title: TextStyle,
    /// A body or status line.
    pub body: TextStyle,
    /// A caption or unit line.
    pub caption: TextStyle,
}

/// The complete token value one theme renders with.
///
/// The view reads this value instead of matching [`Theme`] per element. iOS
/// keeps its measured glass, Haze has its lit sheet value, Material keeps its
/// tonal surfaces, and Nothing has its monochrome hairline value.
#[derive(Clone, Copy, Debug)]
pub struct ThemeTokens {
    /// The body surface.
    pub surface: Color,
    /// The top of the body gradient.
    pub body_top: Color,
    /// The bottom of the body gradient.
    pub body_bottom: Color,
    /// The opaque body fill under the gradient.
    pub body_fill: Color,
    /// The raised row or card surface.
    pub raised: Color,
    /// The hovered row or card surface.
    pub hover: Color,
    /// The selected control fill (tonal inversion in Material).
    pub selected: Color,
    /// Text and glyphs drawn on [`Self::selected`].
    pub on_selected: Color,
    /// The rail's selected indicator fill.
    ///
    /// Material uses the measured inverse surface, so the active tab is a light
    /// chip with dark ink instead of the accent. The other themes keep their
    /// measured selection: transparent for iOS and Nothing, teal for Haze.
    pub rail_selected: Color,
    /// Text and glyphs drawn on [`Self::rail_selected`].
    pub on_rail_selected: Color,
    /// The state accent.
    pub accent: Color,
    /// Primary text and outline glyphs.
    pub outline: Color,
    /// Secondary text and idle glyphs.
    pub outline_secondary: Color,
    /// Faint text for disabled labels and units.
    pub outline_faint: Color,
    /// The progress and slider track.
    pub track: Color,
    /// The control corner radius.
    pub radius: f32,
    /// The rail or row gap.
    pub gap: f32,
    /// The rail target height.
    pub tile_height: f32,
    /// The rail target width.
    pub rail_width: f32,
    /// The rail target height as a named field for the rail.
    pub rail_height: f32,
    /// The rail gap.
    pub rail_gap: f32,
    /// The glyph size inside a rail target.
    pub icon_size: f32,
    /// Outer gutter of the open panel.
    pub panel_padding: f32,
    /// Top gutter of the open panel.
    pub panel_padding_top: f32,
    /// Gap between the rail, content and footer.
    pub panel_gap: f32,
    /// The tile corner radius.
    pub tile_radius: f32,
    /// The chip corner radius.
    pub chip_radius: f32,
    /// The card corner radius.
    pub card_radius: f32,
    /// The theme's type scale.
    pub type_scale: TypeScale,
    /// The icon alias module the theme's rail uses.
    pub icon_set: IconSet,
}

/// How a bar's tray clock shortens the full date label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarDateStyle {
    /// Full label, e.g. `Sunday, December 6`.
    Full,
    /// Shortened label, e.g. `Sun, Dec 6`.
    Compact,
    /// Shortened uppercase label, e.g. `SUN, DEC 6`.
    CompactUpper,
}

/// Horizontal alignment of the tray clock column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockAlign {
    /// Leading aligned: the legacy iOS, Material and Haze trays.
    Start,
    /// Centred in the clock column: the Nothing tray.
    Center,
}

/// Where a tray target anchors its unread notification dot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnreadDotAnchor {
    /// The target's top-right corner: the legacy iOS, Material and Haze trays.
    TargetCorner,
    /// The glyph's top-right corner: Nothing's full-height tray targets.
    GlyphCorner,
}

/// The measured values the floating bottom bar renders with.
///
/// One value per theme keeps the four bar anatomies on the same token path:
/// the view reads heights, radii, fills and type from here instead of matching
/// the theme at every element. Glass describes a tint-and-rim body, not a blur;
/// acrylic is an explicit opt-in on top.
#[derive(Clone, Copy, Debug)]
pub struct BarTokens {
    /// Body height in points.
    pub height: f32,
    /// Body corner radius in points.
    pub radius: f32,
    /// Program icon size in points.
    pub icon_size: f32,
    /// App target (tile or chip) width in points.
    pub tile_size: f32,
    /// App target height in points; the Windows-fidelity button is taller than
    /// it is wide (44 x 48).
    pub button_height: f32,
    /// App target radius in points.
    pub tile_radius: f32,
    /// Inner gutter of the body in points.
    pub padding: f32,
    /// Gap between pill clusters in points.
    pub gap: f32,
    /// Preferred body width in points.
    pub width: f32,
    /// Body fill.
    pub body: Color,
    /// Body rim or hairline.
    pub rim: Color,
    /// Nested segment fill.
    pub segment: Color,
    /// App chip fill (Nothing) or raised app target fill.
    pub chip: Color,
    /// Hovered app-target fill.
    pub hover: Color,
    /// Press state overlay; transparent for themes that keep hover-only layers.
    pub press: Color,
    /// Primary bar text and glyphs.
    pub text: Color,
    /// Secondary bar text (date, window counts).
    pub text_secondary: Color,
    /// Ink drawn on the live accent or the selected circle.
    pub on_accent: Color,
    /// Live accent: active underline, Start glyph and Nothing's state mark.
    pub accent: Color,
    /// Running-state dot and live indicator: the resolved state accent.
    pub live: Color,
    /// Whether the body paints as glass (tint plus rim) by default.
    pub glass: bool,
    /// Whether to paint the static Haze grain over the body.
    pub grain: bool,
    /// Floating contact shadow.
    pub shadow: Shadow,
    /// Hover and press motion curve.
    pub hover_motion: Curve,
    /// Press-release motion curve.
    pub press_motion: Curve,
    /// Selected/magnified motion curve.
    pub magnify_motion: Curve,
    /// Clock face type.
    pub clock_text: TextStyle,
    /// Date line under the clock.
    pub date_text: TextStyle,
    /// How the tray shortens the full date label.
    pub date_style: BarDateStyle,
    /// App and tray label type.
    pub label_text: TextStyle,
    /// Width of one tray hit target.
    pub tray_target: f32,
    /// Height of one tray hit target.
    pub tray_height: f32,
    /// Glyph size inside a tray target.
    pub tray_glyph: f32,
    /// Gap between the five tray indicator targets.
    pub tray_gap: f32,
    /// Gap between the tray targets, the clock and the show-desktop sliver.
    pub tray_section_gap: f32,
    /// Outer padding of the tray pill in the pure tray-width measure.
    pub tray_padding: f32,
    /// Width of the clock column.
    pub clock_width: f32,
    /// Horizontal alignment of the clock's time and date.
    pub clock_align: ClockAlign,
    /// Vertical gap between the clock time and date lines.
    pub clock_line_gap: f32,
    /// Width of the trailing show-desktop sliver.
    pub show_desktop_width: f32,
    /// Ink of a present battery glyph.
    ///
    /// Semantic, never the state accent: green on the legacy trays and bone on
    /// Nothing's monochrome capsule.
    pub battery_live: Color,
    /// Fill of the unread notification dot.
    ///
    /// Semantic alert red: `ACCENT_RED` on the legacy trays and Nothing's
    /// signature red on its capsule, kept red under a custom accent.
    pub unread_dot: Color,
    /// Diameter of the unread notification dot.
    pub unread_size: f32,
    /// Inset of the unread notification dot from its target corner.
    pub unread_inset: f32,
    /// Anchor the unread dot to the target corner or the glyph corner.
    pub unread_anchor: UnreadDotAnchor,
    /// Optional hairline ink around the unread dot.
    pub unread_ink: Option<Color>,
}

impl BarTokens {
    /// The bar value for the theme those theme tokens belong to.
    ///
    /// The live accent flows into the accent and live fields; charging green,
    /// the unread alert red and the fixed surface palettes stay semantic, so no
    /// bar element matches on the theme.
    #[must_use]
    pub fn from_theme_tokens(tokens: &ThemeTokens) -> Self {
        match tokens.icon_set {
            IconSet::Ios => Self {
                height: tokens::BAR_IOS_HEIGHT,
                radius: tokens::BAR_IOS_RADIUS,
                icon_size: tokens::BAR_IOS_ICON,
                tile_size: tokens::BAR_IOS_TILE,
                button_height: tokens::BAR_IOS_TILE,
                tile_radius: tokens::BAR_IOS_TILE_RADIUS,
                padding: tokens::BAR_IOS_GUTTER,
                gap: tokens::BAR_IOS_GAP,
                width: tokens::BAR_WIDTH,
                body: tokens::BAR_GLASS_BODY,
                rim: tokens::BAR_GLASS_RIM,
                segment: ios_tokens::IOS_CARD_FILL,
                chip: ios_tokens::IOS_CARD_FILL,
                hover: ios_tokens::IOS_TRACK_FILL,
                press: tokens::TRANSPARENT,
                text: tokens::TEXT_PRIMARY,
                text_secondary: tokens::TEXT_SECONDARY,
                on_accent: tokens::TEXT_PRIMARY,
                accent: tokens.accent,
                live: tokens.accent,
                glass: true,
                grain: false,
                shadow: tokens::BAR_DROP_SHADOW,
                hover_motion: Curve::Spring(rune::tok::motion::SNAPPY),
                press_motion: Curve::Spring(rune::tok::motion::SNAPPY),
                magnify_motion: Curve::Spring(rune::tok::motion::POP),
                clock_text: tokens::BAR_CLOCK_TEXT,
                date_text: tokens::BAR_DATE_TEXT,
                date_style: BarDateStyle::Full,
                label_text: tokens::BAR_LABEL_TEXT,
                tray_target: tokens::BAR_SYSTEM_TARGET,
                tray_height: tokens::BAR_IOS_TILE,
                tray_glyph: tokens::BAR_SYSTEM_GLYPH,
                tray_gap: tokens::BAR_TRAY_GAP,
                tray_section_gap: tokens::BAR_TRAY_GAP,
                tray_padding: tokens::BAR_TRAY_PADDING,
                clock_width: tokens::BAR_CLOCK_WIDTH,
                clock_align: ClockAlign::Start,
                clock_line_gap: tokens::BAR_CLOCK_LINE_GAP,
                show_desktop_width: tokens::BAR_SHOW_DESKTOP_WIDTH,
                battery_live: tokens::ACCENT_GREEN,
                unread_dot: tokens::ACCENT_RED,
                unread_size: tokens::BAR_UNREAD_DOT,
                unread_inset: tokens::BAR_UNREAD_DOT_INSET,
                unread_anchor: UnreadDotAnchor::TargetCorner,
                unread_ink: None,
            },
            IconSet::Material => Self {
                height: tokens::BAR_MATERIAL_HEIGHT,
                radius: tokens::BAR_MATERIAL_RADIUS,
                icon_size: tokens::BAR_MATERIAL_ICON,
                tile_size: tokens::BAR_MATERIAL_TILE,
                button_height: tokens::BAR_APP_BUTTON_HEIGHT,
                tile_radius: tokens::BAR_MATERIAL_TILE_RADIUS,
                padding: tokens::BAR_MATERIAL_GUTTER,
                gap: tokens::BAR_MATERIAL_GAP,
                width: tokens::BAR_WIDTH,
                body: tokens::BAR_MATERIAL_BODY,
                rim: tokens::PANEL_EDGE_TOP,
                segment: tokens::MATERIAL_CONTAINER,
                chip: tokens::MATERIAL_CONTAINER_LOW,
                hover: tokens::MATERIAL_CONTAINER_HOVER,
                press: tokens::TRANSPARENT,
                text: tokens::MATERIAL_TEXT,
                text_secondary: tokens::MATERIAL_TEXT_SECONDARY,
                on_accent: tokens::MATERIAL_ON_PRIMARY,
                accent: tokens.accent,
                live: tokens.accent,
                glass: false,
                grain: false,
                shadow: tokens::BAR_DROP_SHADOW,
                hover_motion: Curve::Spring(tokens::M3E_EFFECTS_FAST),
                press_motion: Curve::Spring(tokens::M3E_EFFECTS_FAST),
                magnify_motion: Curve::Spring(tokens::M3E_SPATIAL_FAST),
                // The legacy Material bar keeps the same sans clock and date
                // as the Material islands; the mono face belongs to iOS.
                clock_text: tokens::M3E_LABEL_LARGE,
                date_text: tokens::M3E_LABEL_MEDIUM,
                date_style: BarDateStyle::Compact,
                label_text: tokens::M3E_LABEL_MEDIUM,
                tray_target: tokens::BAR_SYSTEM_TARGET,
                tray_height: tokens::BAR_APP_BUTTON_HEIGHT,
                tray_glyph: tokens::BAR_SYSTEM_GLYPH,
                tray_gap: tokens::BAR_TRAY_GAP,
                tray_section_gap: tokens::BAR_TRAY_GAP,
                tray_padding: tokens::BAR_TRAY_PADDING,
                clock_width: tokens::BAR_CLOCK_WIDTH,
                clock_align: ClockAlign::Start,
                clock_line_gap: tokens::BAR_CLOCK_LINE_GAP,
                show_desktop_width: tokens::BAR_SHOW_DESKTOP_WIDTH,
                battery_live: tokens::ACCENT_GREEN,
                unread_dot: tokens::ACCENT_RED,
                unread_size: tokens::BAR_UNREAD_DOT,
                unread_inset: tokens::BAR_UNREAD_DOT_INSET,
                unread_anchor: UnreadDotAnchor::TargetCorner,
                unread_ink: None,
            },
            IconSet::Haze => Self {
                height: tokens::BAR_HAZE_HEIGHT,
                radius: tokens::BAR_HAZE_RADIUS,
                icon_size: tokens::BAR_HAZE_ICON,
                tile_size: tokens::BAR_HAZE_TILE,
                button_height: tokens::BAR_APP_BUTTON_HEIGHT,
                tile_radius: tokens::BAR_HAZE_TILE_RADIUS,
                padding: tokens::BAR_HAZE_GUTTER,
                gap: tokens::BAR_HAZE_GAP,
                width: tokens::BAR_WIDTH,
                body: tokens::BAR_HAZE_BODY,
                rim: tokens::HAZE_BORDER,
                segment: tokens::HAZE_RAISED,
                chip: tokens::HAZE_RAISED,
                hover: tokens::HAZE_HOVER,
                press: tokens::TRANSPARENT,
                text: tokens::TEXT_PRIMARY,
                text_secondary: tokens::TEXT_SECONDARY,
                on_accent: tokens::TEXT_PRIMARY,
                accent: tokens.accent,
                live: tokens.accent,
                glass: false,
                grain: true,
                shadow: tokens::BAR_DROP_SHADOW,
                hover_motion: Curve::Spring(rune::tok::motion::SNAPPY),
                press_motion: Curve::Spring(rune::tok::motion::SNAPPY),
                magnify_motion: Curve::Spring(rune::tok::motion::POP),
                clock_text: tokens::BAR_CLOCK_TEXT,
                date_text: tokens::BAR_DATE_TEXT,
                date_style: BarDateStyle::Full,
                label_text: tokens::BAR_LABEL_TEXT,
                tray_target: tokens::BAR_SYSTEM_TARGET,
                tray_height: tokens::BAR_APP_BUTTON_HEIGHT,
                tray_glyph: tokens::BAR_SYSTEM_GLYPH,
                tray_gap: tokens::BAR_TRAY_GAP,
                tray_section_gap: tokens::BAR_TRAY_GAP,
                tray_padding: tokens::BAR_TRAY_PADDING,
                clock_width: tokens::BAR_CLOCK_WIDTH,
                clock_align: ClockAlign::Start,
                clock_line_gap: tokens::BAR_CLOCK_LINE_GAP,
                show_desktop_width: tokens::BAR_SHOW_DESKTOP_WIDTH,
                battery_live: tokens::ACCENT_GREEN,
                unread_dot: tokens::ACCENT_RED,
                unread_size: tokens::BAR_UNREAD_DOT,
                unread_inset: tokens::BAR_UNREAD_DOT_INSET,
                unread_anchor: UnreadDotAnchor::TargetCorner,
                unread_ink: None,
            },
            IconSet::Nothing => Self {
                height: tokens::BAR_NOTHING_HEIGHT,
                radius: tokens::BAR_NOTHING_RADIUS,
                icon_size: tokens::BAR_NOTHING_ICON,
                tile_size: tokens::NOTHING_PLATE,
                button_height: tokens::NOTHING_PLATE,
                tile_radius: tokens::NOTHING_PLATE_RADIUS,
                padding: tokens::NOTHING_BAR_GUTTER,
                gap: tokens::NOTHING_BAR_GAP,
                width: tokens::BAR_WIDTH,
                body: tokens::NOTHING_BODY,
                rim: tokens::NOTHING_HAIRLINE,
                segment: tokens::NOTHING_RAISED,
                chip: tokens::NOTHING_GLASS,
                hover: tokens::NOTHING_HOVER,
                press: tokens::NOTHING_PRESS,
                text: tokens::NOTHING_TEXT,
                text_secondary: tokens::NOTHING_TEXT_SECONDARY,
                on_accent: tokens::NOTHING_TEXT,
                accent: tokens.accent,
                live: tokens.accent,
                glass: false,
                grain: false,
                shadow: tokens::BAR_DROP_SHADOW,
                // The dock runs the iOS motion set: a critically damped
                // snap for hover and press, and the POP spring for the
                // magnified plate, so selecting an app feels like the iOS
                // island dock instead of a springless fade.
                hover_motion: Curve::Spring(rune::tok::motion::SNAPPY),
                press_motion: Curve::Spring(rune::tok::motion::SNAPPY),
                magnify_motion: Curve::Spring(rune::tok::motion::POP),
                clock_text: tokens::NOTHING_CLOCK_TEXT,
                date_text: tokens::NOTHING_DATE_TEXT,
                date_style: BarDateStyle::CompactUpper,
                label_text: tokens::NOTHING_LABEL_TEXT,
                tray_target: tokens::NOTHING_TRAY_TARGET,
                tray_height: tokens::BAR_NOTHING_HEIGHT,
                tray_glyph: tokens::NOTHING_TRAY_GLYPH,
                tray_gap: tokens::NOTHING_TRAY_GAP,
                tray_section_gap: tokens::NOTHING_TRAY_SECTION_GAP,
                tray_padding: 0.0,
                clock_width: tokens::NOTHING_CLOCK_WIDTH,
                clock_align: ClockAlign::Center,
                clock_line_gap: tokens::BAR_CLOCK_LINE_GAP,
                show_desktop_width: tokens::BAR_SHOW_DESKTOP_WIDTH,
                battery_live: tokens::NOTHING_TEXT,
                unread_dot: tokens::NOTHING_ACCENT,
                unread_size: tokens::NOTHING_UNREAD_DOT,
                unread_inset: tokens::NOTHING_UNREAD_INSET,
                unread_anchor: UnreadDotAnchor::GlyphCorner,
                unread_ink: Some(tokens::NOTHING_TEXT),
            },
        }
    }

    /// The `(x, y)` offset of the unread dot inside one tray target.
    ///
    /// Legacy trays badge the target's top-right corner; Nothing's full-height
    /// tray targets badge the top-right corner of the centred glyph instead.
    #[must_use]
    pub fn unread_dot_offset(&self) -> (f32, f32) {
        match self.unread_anchor {
            UnreadDotAnchor::TargetCorner => (
                self.tray_target - self.unread_size - self.unread_inset,
                self.unread_inset,
            ),
            UnreadDotAnchor::GlyphCorner => (
                self.tray_target / 2.0 + self.tray_glyph / 2.0 - self.unread_size / 2.0,
                self.tray_height / 2.0 - self.tray_glyph / 2.0 - self.unread_size / 2.0,
            ),
        }
    }
}

/// The measured values the three floating islands render with.
///
/// One value per theme keeps the island anatomy on one token path: the view
/// reads plate, slot, indicator, dot, clock and type from here instead of the
/// theme's constants at every element. The iOS value is the measured glass
/// anatomy; the Material plate joins in the Material slice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IslandTokens {
    /// Plate fill.
    pub plate: Color,
    /// Plate corner radius.
    pub plate_radius: f32,
    /// Height of the left and right plates.
    pub plate_height: f32,
    /// Height of the centred app plate.
    pub middle_height: f32,
    /// Inner padding of a plate.
    pub pad: f32,
    /// Gap between the physical bottom edge and every plate.
    pub margin: f32,
    /// Gap between two plates.
    pub space: f32,
    /// Gap inside the left plate between Start and its search field.
    pub gap: f32,
    /// Width of one app slot.
    pub slot: f32,
    /// Width of the Start target on the left plate.
    pub start_width: f32,
    /// Height of one app slot.
    pub slot_height: f32,
    /// Corner radius of an app slot's hover fill and its active indicator.
    pub slot_radius: f32,
    /// Width of the active nav indicator chip.
    pub indicator_width: f32,
    /// Height of the active nav indicator.
    pub indicator_height: f32,
    /// The live state accent for accent-coloured island marks and focus states.
    pub accent: Color,
    /// Active nav indicator fill.
    pub indicator: Color,
    /// Ink drawn on the active nav indicator.
    ///
    /// It is also the neutral fallback glyph's ink when the foreground app has
    /// no extracted icon: a real app icon is never tinted, so this is the only
    /// place the on-primary-container role lands on the island.
    pub indicator_ink: Color,
    /// Hover state layer on the plate.
    pub state_hover: Color,
    /// Keyboard-focus state layer on the plate.
    pub state_focus: Color,
    /// Press state layer on the plate.
    pub state_press: Color,
    /// Dragged state layer on the plate.
    pub state_drag: Color,
    /// App and tray glyph size.
    pub icon: f32,
    /// Running-state dot diameter.
    pub dot: f32,
    /// The running dot's bottom inset inside its slot.
    pub dot_inset: f32,
    /// Clock block width.
    pub clock_width: f32,
    /// Clock time type.
    pub clock_text: TextStyle,
    /// Clock date type.
    pub date_text: TextStyle,
    /// One tray target's width.
    pub tray_target: f32,
    /// Gap between two tray targets.
    pub tray_gap: f32,
    /// Width of the left Start/search plate.
    pub left_width: f32,
    /// Width of the right plate on the primary display.
    pub right_width: f32,
    /// Width of the right plate on a secondary display.
    pub right_secondary_width: f32,
    /// Narrowest middle plate.
    pub middle_min: f32,
    /// Gap between two app slots.
    pub app_gap: f32,
}

impl IslandTokens {
    /// The measured iOS glass island anatomy at the default accent.
    ///
    /// Every value is the constant the island view painted before the token
    /// struct existed, so the move to tokens is provably free of visual change.
    #[must_use]
    pub const fn ios() -> Self {
        Self::ios_with_accent(tokens::ACCENT_CYAN)
    }

    /// The iOS glass island anatomy carrying the live state accent.
    ///
    /// The glass plates, state layers and dots are measured neutral chrome, so
    /// only the accent field moves; Nothing uses this anatomy with its own red
    /// default when no custom accent is selected.
    #[must_use]
    pub const fn ios_with_accent(accent: Color) -> Self {
        Self {
            plate: ios_tokens::IOS_GLASS_FALLBACK,
            plate_radius: tokens::BAR_ISLAND_RADIUS,
            plate_height: tokens::BAR_ISLAND_HEIGHT,
            middle_height: tokens::BAR_ISLAND_MIDDLE_HEIGHT,
            pad: tokens::BAR_ISLAND_PAD,
            margin: tokens::BAR_ISLAND_MARGIN,
            space: tokens::BAR_ISLAND_SPACE,
            gap: tokens::BAR_ISLAND_GAP,
            slot: tokens::BAR_ISLAND_TILE,
            start_width: tokens::BAR_ISLAND_TARGET,
            slot_height: tokens::BAR_ISLAND_TILE,
            slot_radius: tokens::BAR_ISLAND_TILE_RADIUS,
            accent,
            // The iOS tile carries a selection ring, never a filled indicator:
            // the indicator's box is the tile and its fill is clear.
            indicator_width: tokens::BAR_ISLAND_TILE,
            indicator_height: tokens::BAR_ISLAND_TILE,
            indicator: tokens::TRANSPARENT,
            indicator_ink: tokens::TEXT_PRIMARY,
            state_hover: ios_tokens::IOS_CARD_FILL,
            state_focus: ios_tokens::IOS_CARD_FILL,
            state_press: ios_tokens::IOS_CARD_FILL,
            state_drag: ios_tokens::IOS_CARD_FILL,
            icon: tokens::BAR_ISLAND_ICON,
            dot: tokens::BAR_ISLAND_DOT,
            dot_inset: tokens::BAR_ISLAND_DOT_INSET,
            clock_width: tokens::BAR_ISLAND_CLOCK_WIDTH,
            clock_text: tokens::BAR_ISLAND_CLOCK_TIME_TEXT,
            date_text: tokens::BAR_ISLAND_CLOCK_DATE_TEXT,
            tray_target: tokens::BAR_ISLAND_TRAY_TARGET,
            tray_gap: tokens::BAR_ISLAND_TRAY_GAP,
            left_width: tokens::BAR_ISLAND_LEFT_WIDTH,
            right_width: tokens::BAR_ISLAND_RIGHT_WIDTH,
            right_secondary_width: tokens::BAR_ISLAND_SECONDARY_RIGHT_WIDTH,
            middle_min: tokens::BAR_ISLAND_MIDDLE_MIN,
            app_gap: tokens::BAR_ISLAND_APP_GAP,
        }
    }

    /// The Material glass island anatomy at the default accent.
    ///
    /// Every value is the Material 3 Expressive island geometry on the glass
    /// dock: the near-black glass plate with its hairline rim and soft shadow,
    /// a soft tonal chip behind the foreground app, neutral state layers and a
    /// 15 pt semibold clock over an 11 pt date.
    #[must_use]
    pub fn material() -> Self {
        Self::material_with_accent(tokens::MATERIAL_SECONDARY)
    }

    /// The Material glass island anatomy carrying the live accent.
    ///
    /// The glass plate, state layers and app chip are neutral chrome; only the
    /// accent field and the foreground underline move with a custom accent, so
    /// the teal default renders the authored tokens exactly.
    #[must_use]
    pub fn material_with_accent(accent: Color) -> Self {
        Self {
            plate: tokens::M3E_DOCK_GLASS,
            plate_radius: tokens::M3E_DOCK_RADIUS,
            plate_height: tokens::M3E_ISLAND_HEIGHT,
            middle_height: tokens::M3E_ISLAND_HEIGHT,
            pad: tokens::M3E_ISLAND_PAD,
            margin: tokens::BAR_ISLAND_MARGIN,
            space: tokens::M3E_ISLAND_SPACE,
            // Start target to search field.
            gap: tokens::BAR_PANEL_GAP,
            slot: tokens::M3E_NAV_ITEM,
            start_width: tokens::M3E_ICON_BUTTON,
            slot_height: tokens::M3E_ISLAND_HEIGHT,
            slot_radius: tokens::M3E_DOCK_CHIP_RADIUS,
            accent,
            indicator_width: tokens::M3E_NAV_INDICATOR_W,
            indicator_height: tokens::M3E_NAV_INDICATOR_H,
            indicator: tokens::M3E_DOCK_CHIP,
            indicator_ink: tokens::M3E_DOCK_ON_SURFACE,
            state_hover: tokens::M3E_DOCK_STATE_HOVER,
            state_focus: tokens::M3E_DOCK_STATE_FOCUS,
            state_press: tokens::M3E_DOCK_STATE_PRESS,
            state_drag: tokens::M3E_DOCK_STATE_DRAG,
            icon: tokens::M3E_ICON,
            dot: tokens::M3E_STATE_DOT,
            dot_inset: tokens::M3E_STATE_DOT_INSET,
            clock_width: tokens::M3E_CLOCK_WIDTH,
            clock_text: tokens::M3E_DOCK_CLOCK_TEXT,
            date_text: tokens::M3E_DOCK_DATE_TEXT,
            tray_target: tokens::M3E_TRAY_TARGET,
            tray_gap: tokens::M3E_NAV_GAP,
            left_width: tokens::M3E_ISLAND_LEFT_WIDTH,
            right_width: tokens::M3E_ISLAND_RIGHT_WIDTH,
            right_secondary_width: tokens::M3E_ISLAND_RIGHT_SECONDARY,
            middle_min: tokens::M3E_MIDDLE_MIN,
            app_gap: tokens::M3E_NAV_GAP,
        }
    }

    /// The Haze sheet island anatomy: 48 pt plates with 16 pt corners, 40 pt
    /// r12 slots, a 14 x 2 accent underline and an 84 pt clock.
    ///
    /// Every value comes from the Haze island tokens; `accent` is the live
    /// accent (the bright cyan floor by default) that paints the underline and
    /// hues the selected wash.
    #[must_use]
    pub fn haze(accent: Color) -> Self {
        let teal = tokens::accent_tone(accent, tokens::HAZE_ACCENT, tokens::HAZE_TEAL);
        Self {
            plate: tokens::HAZE_PAGE,
            plate_radius: tokens::HAZE_ISLAND_RADIUS,
            plate_height: tokens::HAZE_ISLAND_HEIGHT,
            middle_height: tokens::HAZE_ISLAND_MIDDLE_HEIGHT,
            pad: tokens::HAZE_ISLAND_PAD,
            margin: tokens::HAZE_ISLAND_MARGIN,
            space: tokens::HAZE_ISLAND_SPACE,
            gap: tokens::HAZE_ISLAND_GAP,
            slot: tokens::HAZE_ISLAND_SLOT,
            start_width: tokens::HAZE_ISLAND_SLOT,
            slot_height: tokens::HAZE_ISLAND_SLOT_HEIGHT,
            slot_radius: tokens::HAZE_ISLAND_SLOT_RADIUS,
            accent,
            indicator_width: tokens::HAZE_ISLAND_INDICATOR_WIDTH,
            indicator_height: tokens::HAZE_ISLAND_INDICATOR_HEIGHT,
            indicator: accent,
            indicator_ink: tokens::TEXT_PRIMARY,
            state_hover: crate::haze_tokens::ISLAND_HOVER,
            state_focus: teal.alpha(crate::haze_tokens::ISLAND_FOCUS_ALPHA),
            state_press: crate::haze_tokens::ISLAND_PRESS,
            state_drag: crate::haze_tokens::ISLAND_DRAG,
            icon: tokens::HAZE_ISLAND_ICON,
            dot: tokens::HAZE_ISLAND_DOT,
            dot_inset: tokens::HAZE_ISLAND_DOT_INSET,
            clock_width: tokens::HAZE_ISLAND_CLOCK_WIDTH,
            clock_text: tokens::HAZE_ISLAND_CLOCK_TEXT,
            date_text: tokens::HAZE_CAPTION_TEXT,
            tray_target: tokens::HAZE_ISLAND_TRAY_TARGET,
            tray_gap: tokens::HAZE_ISLAND_TRAY_GAP,
            left_width: tokens::HAZE_ISLAND_LEFT_WIDTH,
            right_width: tokens::HAZE_ISLAND_RIGHT_WIDTH,
            right_secondary_width: tokens::HAZE_ISLAND_RIGHT_SECONDARY_WIDTH,
            middle_min: tokens::HAZE_ISLAND_MIDDLE_MIN,
            app_gap: tokens::HAZE_ISLAND_APP_GAP,
        }
    }
}

/// The month calendar geometry shared by the iOS, Material and Haze centres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CalendarTokens {
    /// Month title type in the combined centre.
    pub month_text: TextStyle,
    /// Whether the month title is uppercased for a display face.
    pub month_upper: bool,
    /// Weekday label type in the combined centre.
    pub weekday_text: TextStyle,
    /// Day numeral type in the combined centre.
    pub cell_text: TextStyle,
    /// "Today" button label type in the combined centre.
    pub today_text: TextStyle,
    /// Selected-day ring width; zero hides the ring.
    pub selected_ring: f32,
    /// Selected-day ring ink.
    pub selected_ring_ink: Color,
    /// Adjacent-month day numeral ink.
    pub adjacent_ink: Color,
    /// Today-disc fill; `None` paints the live bar accent.
    pub today_disc_fill: Option<Color>,
    /// Today-disc numeral ink.
    pub today_disc_ink: Color,
    /// Month header height.
    pub header: f32,
    /// Weekday strip height.
    pub weekday: f32,
    /// Week rows in a month grid.
    pub weeks: usize,
    /// One day cell's height.
    pub cell_h: f32,
    /// Day-cell corner radius, matching the today disc radius.
    pub cell_r: f32,
    /// Today disc diameter.
    pub today: f32,
    /// Previous/next navigation target size.
    pub nav: f32,
    /// Chevron glyph size inside the previous/next navigation targets.
    pub nav_glyph: f32,
    /// Event row height.
    pub event: f32,
    /// Gap between the calendar grid and its event line.
    pub gap: f32,
    /// Weekday strip height in the centre panel.
    pub week_row: f32,
    /// Today row height in the centre panel.
    pub today_row: f32,
    /// Gap between weekday cells.
    pub week_gap: f32,
    /// Weekday cell corner radius.
    pub week_radius: f32,
    /// Active weekday fill.
    pub active_fill: Color,
    /// Active weekday ink; `None` uses the live accent.
    pub active_ink: Option<Color>,
    /// Day numeral type.
    pub day_text: TextStyle,
    /// Today row fill.
    pub today_fill: Color,
    /// Horizontal and inner gap of the today row.
    pub today_padding: f32,
}

/// The quick-settings media card geometry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MediaTokens {
    /// Card height.
    pub card_h: f32,
    /// Artwork size.
    pub art: f32,
    /// Artwork corner radius.
    pub art_r: f32,
    /// Previous/next action target.
    pub action: f32,
    /// Play/pause target.
    pub play: f32,
    /// Progress line height.
    pub progress: f32,
    /// Horizontal padding inside the media card.
    pub padding: f32,
    /// Gap between the artwork, text column and transport controls.
    pub gap: f32,
    /// Gap between the transport controls.
    pub controls_gap: f32,
    /// Gap between the artist line and the elapsed/total time.
    pub info_gap: f32,
    /// Whether the card paints the elapsed/total time beside the artist.
    pub show_time: bool,
    /// Card surface fill.
    pub surface: Color,
    /// Glyph size inside the empty artwork tile.
    pub art_glyph: f32,
    /// Previous/next glyph size.
    pub action_glyph: f32,
    /// Play/pause glyph size.
    pub play_glyph: f32,
}

/// How a quick-settings slider row takes input.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SliderStyle {
    /// Minus and plus step targets around the draggable track.
    #[default]
    Step,
    /// Drag-only full-width track with arrow-key steps of five.
    Drag,
}

/// The compact Material control-card tokens (round 16 smooth quick settings).
///
/// The card is one floating glass surface: 2x2 connectivity pills, two slider
/// pills, a 2x4 tonal tile grid, a conditional media pill and a footer with
/// battery and ghost actions. Every value comes from the `M3E_CONTROL_*`
/// token set; the live accent fills active tiles, sliders and controls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlCardTokens {
    /// Card width in points.
    pub width: f32,
    /// Authored maximum card height in points.
    pub max_height: f32,
    /// Card corner radius in points.
    pub radius: f32,
    /// Gap between the card and the tray island it floats above.
    pub float_margin: f32,
    /// Inner content padding.
    pub padding: f32,
    /// Gap between blocks and inside each block.
    pub gap: f32,
    /// Glass card fill.
    pub surface: Color,
    /// Hairline rim ink.
    pub rim: Color,
    /// Hairline rim width.
    pub rim_width: f32,
    /// Soft card shadow.
    pub shadow: Shadow,
    /// Tonal container for rest pills and tiles.
    pub container: Color,
    /// Raised tonal container for active connectivity pills.
    pub container_high: Color,
    /// Circular icon-chip tonal fill.
    pub chip: Color,
    /// Hover layer on a card control.
    pub hover: Color,
    /// Hover fill on an accent-active control.
    pub active_hover: Color,
    /// Primary card ink.
    pub text: Color,
    /// Muted card ink for subtitles and footer text.
    pub text_muted: Color,
    /// Disabled card ink and glyphs.
    pub text_disabled: Color,
    /// Unfilled slider track.
    pub track: Color,
    /// Live Material primary accent.
    pub accent: Color,
    /// Ink drawn on the accent.
    pub on_accent: Color,
    /// Active-tile glyph-chip fill over the accent.
    pub active_chip: Color,
    /// Connectivity pill height.
    pub pill_h: f32,
    /// Connectivity pill corner radius.
    pub pill_radius: f32,
    /// Connectivity pill grid and inner gap.
    pub pill_gap: f32,
    /// Horizontal padding inside a connectivity pill.
    pub pill_pad: f32,
    /// Connectivity pill icon-chip diameter.
    pub chip_size: f32,
    /// Glyph size inside the pill icon chip.
    pub chip_glyph: f32,
    /// Trailing detail chevron size.
    pub chevron: f32,
    /// Pill title type.
    pub title_text: TextStyle,
    /// Pill subtitle type.
    pub subtitle_text: TextStyle,
    /// Slider pill height.
    pub slider_h: f32,
    /// Slider pill corner radius.
    pub slider_radius: f32,
    /// Horizontal padding inside a slider pill.
    pub slider_pad: f32,
    /// Gap between the embedded glyph and the track.
    pub slider_gap: f32,
    /// Embedded slider glyph size.
    pub slider_glyph: f32,
    /// Slider track height.
    pub slider_track_h: f32,
    /// Slider thumb diameter.
    pub slider_handle: f32,
    /// Square tile height.
    pub tile_h: f32,
    /// Square tile corner radius.
    pub tile_radius: f32,
    /// Gap between tonal tiles.
    pub tile_gap: f32,
    /// Tile grid columns.
    pub tile_columns: usize,
    /// Tile grid rows.
    pub tile_rows: usize,
    /// Centered tile glyph-chip diameter.
    pub tile_chip: f32,
    /// Glyph size inside a tile chip.
    pub tile_glyph: f32,
    /// Tile label type.
    pub tile_label_text: TextStyle,
    /// Media pill height.
    pub media_h: f32,
    /// Media cover chip size.
    pub media_art: f32,
    /// Media cover chip corner radius.
    pub media_art_radius: f32,
    /// Media transport button size.
    pub media_action: f32,
    /// Media transport glyph size.
    pub media_glyph: f32,
    /// Footer row height.
    pub footer_h: f32,
    /// Footer ghost button size.
    pub footer_target: f32,
    /// Footer ghost glyph size.
    pub footer_glyph: f32,
    /// Footer battery glyph box.
    pub battery_glyph: f32,
    /// Gap between footer ghost buttons.
    pub footer_gap: f32,
    /// Footer battery text type.
    pub footer_text: TextStyle,
}

impl ControlCardTokens {
    /// The compact Material control card at the default accent.
    #[must_use]
    pub fn material() -> Self {
        Self::material_with_accent(tokens::MATERIAL_SECONDARY)
    }

    /// The compact Material control card carrying the live accent.
    #[must_use]
    pub fn material_with_accent(accent: Color) -> Self {
        let on_accent = tokens::MATERIAL_ON_PRIMARY;
        Self {
            width: tokens::M3E_CONTROL_WIDTH,
            max_height: tokens::M3E_CONTROL_MAX_HEIGHT,
            radius: tokens::M3E_CONTROL_RADIUS,
            float_margin: tokens::M3E_CONTROL_FLOAT_MARGIN,
            padding: tokens::M3E_CONTROL_PADDING,
            gap: tokens::M3E_CONTROL_GAP,
            surface: tokens::M3E_CONTROL_GLASS,
            rim: tokens::M3E_CONTROL_RIM,
            rim_width: tokens::M3E_CONTROL_RIM_WIDTH,
            shadow: tokens::M3E_CONTROL_SHADOW,
            container: tokens::M3E_CONTROL_CONTAINER,
            container_high: tokens::M3E_CONTROL_CONTAINER_HIGH,
            chip: tokens::M3E_CONTROL_CHIP,
            hover: tokens::state_layer(
                tokens::M3E_CONTROL_CONTAINER_HIGH,
                tokens::M3E_CONTROL_ON_SURFACE,
                tokens::MATERIAL_STATE_HOVER,
            ),
            active_hover: tokens::state_layer(accent, on_accent, tokens::MATERIAL_STATE_HOVER),
            text: tokens::M3E_CONTROL_ON_SURFACE,
            text_muted: tokens::M3E_CONTROL_ON_SURFACE_MUTED,
            text_disabled: tokens::M3E_CONTROL_ON_SURFACE_DISABLED,
            track: tokens::M3E_CONTROL_TRACK,
            accent,
            on_accent,
            active_chip: tokens::state_layer(accent, tokens::M3E_CONTROL_ON_SURFACE, 0.18),
            pill_h: tokens::M3E_CONTROL_PILL_H,
            pill_radius: tokens::M3E_CONTROL_PILL_RADIUS,
            pill_gap: tokens::M3E_CONTROL_PILL_GAP,
            pill_pad: tokens::M3E_CONTROL_PILL_PAD,
            chip_size: tokens::M3E_CONTROL_ICON_CHIP,
            chip_glyph: tokens::M3E_CONTROL_CHIP_GLYPH,
            chevron: tokens::M3E_CONTROL_CHEVRON,
            title_text: tokens::M3E_CONTROL_TITLE_TEXT,
            subtitle_text: tokens::M3E_CONTROL_SUBTITLE_TEXT,
            slider_h: tokens::M3E_CONTROL_SLIDER_H,
            slider_radius: tokens::M3E_CONTROL_SLIDER_RADIUS,
            slider_pad: tokens::M3E_CONTROL_SLIDER_PAD,
            slider_gap: tokens::M3E_CONTROL_SLIDER_GAP,
            slider_glyph: tokens::M3E_CONTROL_SLIDER_GLYPH,
            slider_track_h: tokens::M3E_CONTROL_SLIDER_TRACK_H,
            slider_handle: tokens::M3E_CONTROL_SLIDER_HANDLE,
            tile_h: tokens::M3E_CONTROL_TILE_SIZE,
            tile_radius: tokens::M3E_CONTROL_TILE_RADIUS,
            tile_gap: tokens::M3E_CONTROL_TILE_GAP,
            tile_columns: tokens::M3E_CONTROL_TILE_COLUMNS,
            tile_rows: tokens::M3E_CONTROL_TILE_ROWS,
            tile_chip: tokens::M3E_CONTROL_TILE_CHIP,
            tile_glyph: tokens::M3E_CONTROL_TILE_GLYPH,
            tile_label_text: tokens::M3E_CONTROL_TILE_LABEL_TEXT,
            media_h: tokens::M3E_CONTROL_MEDIA_H,
            media_art: tokens::M3E_CONTROL_MEDIA_ART,
            media_art_radius: tokens::M3E_CONTROL_MEDIA_ART_R,
            media_action: tokens::M3E_CONTROL_MEDIA_ACTION,
            media_glyph: tokens::M3E_CONTROL_MEDIA_GLYPH,
            footer_h: tokens::M3E_CONTROL_FOOTER_H,
            footer_target: tokens::M3E_CONTROL_FOOTER_TARGET,
            footer_glyph: tokens::M3E_CONTROL_FOOTER_GLYPH,
            battery_glyph: tokens::M3E_CONTROL_BATTERY_GLYPH,
            footer_gap: tokens::M3E_CONTROL_FOOTER_GAP,
            footer_text: tokens::M3E_CONTROL_FOOTER_TEXT,
        }
    }
}

/// The quick-settings tile, detail and status geometry.
///
/// Every theme shares the parity framework: a 2x3 grid of 64 DIP feature
/// tiles, each with a 40 DIP round icon action; Wi-Fi and Bluetooth add a
/// 14 DIP chevron and expand an inline detail card whose rows are 30 DIP with
/// five visible before scrolling. Themes differ only by their surface, fill,
/// ink, type and spacing tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuickTokens {
    /// Feature grid columns: two per row.
    pub columns: usize,
    /// Feature grid rows: three rows of six tiles.
    pub grid_rows: usize,
    /// Gap between a tile's round icon action, text column and chevron.
    pub tile_inner_gap: f32,
    /// Tile title type.
    pub tile_title_text: TextStyle,
    /// Tile detail type.
    pub tile_detail_text: TextStyle,
    /// Off-tile title ink.
    pub tile_off_ink: Color,
    /// Round icon plate fill behind an on-tile glyph.
    pub tile_circle_on_fill: Color,
    /// Tile height.
    pub tile_h: f32,
    /// Glyph size inside a tile's round icon action.
    pub tile_icon: f32,
    /// Diameter of every tile's round icon action target.
    pub tile_icon_action: f32,
    /// Glyph size of the Wi-Fi/Bluetooth detail chevron.
    pub tile_chevron: f32,
    /// Gap between tiles.
    pub tile_gap: f32,
    /// Gap between stacked quick-settings sections.
    pub row_gap: f32,
    /// Whether the battery and settings gear share one row and drop status.
    pub combine_battery_gear: bool,
    /// Inline detail row height (Wi-Fi networks and Bluetooth devices).
    pub detail_row: f32,
    /// Detail rows visible in the list before it scrolls.
    pub detail_visible_rows: usize,
    /// Spring used by the inline detail card expansion.
    pub detail_spring: Spring,
    /// Status row height; zero omits the date status row.
    pub status_row: f32,
    /// Time line type in the media card.
    pub time_text: TextStyle,
    /// Whether a charging battery uses the live accent instead of charging ink.
    pub battery_charging_live_accent: bool,
    /// Glyph size in the volume and brightness slider rows.
    pub slider_glyph: f32,
    /// Glyph size in the status row gear.
    pub status_glyph: f32,
    /// Connectivity tile corner radius.
    pub tile_radius: f32,
    /// Horizontal padding inside a connectivity tile.
    pub tile_padding: f32,
    /// Glyph size inside a connectivity tile.
    pub tile_glyph: f32,
    /// Diameter of the tile's glyph circle; zero paints the bare glyph.
    pub tile_circle: f32,
    /// Wash alpha behind an on tile's glyph circle.
    pub tile_circle_wash_alpha: f32,
    /// Wash alpha of an on tile when the fill follows the live accent.
    pub tile_on_wash_alpha: f32,
    /// Explicit on-tile fill; `None` uses the live accent wash.
    pub tile_on_fill: Option<Color>,
    /// Explicit on-tile ink; `None` uses the live accent.
    pub tile_on_ink: Option<Color>,
    /// Off-tile fill.
    pub tile_off_fill: Color,
    /// Connectivity tile border width; zero paints no border.
    pub tile_border: f32,
    /// Connectivity tile border ink.
    pub tile_border_color: Color,
    /// Disabled-tile fill.
    pub tile_disabled_fill: Color,
    /// Disabled-tile ink.
    pub tile_disabled_ink: Color,
    /// Hovered on-tile fill.
    pub tile_hover_on: Color,
    /// Hovered off-tile fill.
    pub tile_hover_off: Color,
    /// Whether an unavailable radio disables its tile.
    pub tile_disable_unavailable: bool,
    /// Whether the tile detail uses the secondary ink instead of the tile ink.
    pub tile_detail_secondary: bool,
    /// Whether the Wi-Fi glyph swaps to a filled glyph while on.
    pub tile_wifi_state_glyph: bool,
    /// Height of one slider row.
    pub slider_row: f32,
    /// Height of the rounded slider pill inside the row.
    pub slider_height: f32,
    /// Corner radius of the rounded slider pill.
    pub slider_radius: f32,
    /// Horizontal padding inside the slider pill content.
    pub slider_pad: f32,
    /// How a slider row takes input.
    pub slider_style: SliderStyle,
    /// Slider accent fill ink.
    pub slider_fill: Color,
    /// Slider unfilled pill track ink.
    pub slider_track: Color,
    /// Ink on the accent fill.
    pub slider_ink_on: Color,
    /// Ink on the unfilled pill remainder.
    pub slider_ink_off: Color,
    /// One step target size; zero for drag-only sliders.
    pub slider_step_target: f32,
    /// Gap inside a slider row around its glyph, labels and pill.
    pub slider_gap: f32,
    /// Whether the volume slider shows the audio output name under its label.
    pub slider_output: bool,
    /// Height of the battery row.
    pub battery_row: f32,
    /// Height of the power footer row; zero hides it.
    pub power_row: f32,
    /// Battery row fill.
    pub battery_fill: Color,
    /// Battery row corner radius.
    pub battery_radius: f32,
    /// Battery row horizontal padding.
    pub battery_padding: f32,
    /// Gap inside the battery row.
    pub battery_gap: f32,
    /// Glyph size inside the battery row.
    pub battery_icon: f32,
    /// Charging glyph ink in the battery row.
    pub battery_charging_ink: Color,
    /// Glyph ink of a known, non-charging battery row.
    pub battery_known_ink: Color,
    /// Unavailable battery glyph ink.
    pub battery_unavailable_icon_ink: Color,
    /// Unavailable battery label/value ink.
    pub battery_unavailable_text_ink: Color,
    /// Battery row text type.
    pub battery_text: TextStyle,
    /// Whether the Ethernet/battery status strip paints.
    pub status_strip: bool,
    /// Status strip height; zero hides the strip.
    pub status_strip_h: f32,
    /// Status strip corner radius.
    pub status_strip_radius: f32,
    /// Horizontal padding inside the status strip.
    pub status_strip_padding: f32,
    /// Gap between the Ethernet and battery readouts.
    pub status_strip_gap: f32,
    /// Gap between a readout glyph and its two-line text column.
    pub status_strip_icon_gap: f32,
    /// Fill behind the status strip.
    pub status_strip_fill: Color,
    /// Caption type for the Ethernet and battery labels.
    pub status_strip_label_text: TextStyle,
    /// Value type for the Ethernet and battery readouts.
    pub status_strip_value_text: TextStyle,
    /// Glyph size in the status strip.
    pub status_strip_glyph: f32,
    /// Active (connected or plugged-in) glyph ink.
    pub status_strip_active_ink: Color,
    /// Known but inactive (not connected or on battery) glyph ink.
    pub status_strip_known_ink: Color,
    /// Unavailable value and glyph ink.
    pub status_strip_unavailable_ink: Color,
    /// Compact floating Material control card; `None` keeps the parity body.
    pub card: Option<ControlCardTokens>,
}

/// The device-page (Wi-Fi, Bluetooth) header, rows, card, toggle and button geometry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DevicePageTokens {
    /// Header row height (44 pt from the spec).
    pub header: f32,
    /// Square Back target size.
    pub back: f32,
    /// Chevron glyph size inside the Back target.
    pub back_glyph: f32,
    /// Page title type.
    pub title_text: TextStyle,
    /// One network/device row height (48 pt from the spec).
    pub row: f32,
    /// Network/device row corner radius.
    pub row_radius: f32,
    /// Horizontal padding inside a row.
    pub row_padding: f32,
    /// Gap between a row's glyphs and its text column.
    pub row_gap: f32,
    /// Leading connectivity glyph size in a row.
    pub row_glyph: f32,
    /// Lock glyph size on secured rows.
    pub lock_glyph: f32,
    /// Status glyph size (connected card, radio toggle row).
    pub status_glyph: f32,
    /// Network row title type.
    pub row_title_text: TextStyle,
    /// Network row detail type.
    pub row_detail_text: TextStyle,
    /// Dense row meta type for the second-line state and battery figure.
    pub row_meta_text: TextStyle,
    /// Gap between network rows in the scroll list.
    pub list_gap: f32,
    /// Connected card height.
    pub card: f32,
    /// Connected card corner radius.
    pub card_radius: f32,
    /// Horizontal padding inside the connected card.
    pub card_padding: f32,
    /// Gap between the connected card's glyph, text and action.
    pub card_gap: f32,
    /// Connected card fill.
    pub card_fill: Color,
    /// Connected card SSID title type.
    pub card_title_text: TextStyle,
    /// Connected card detail type.
    pub card_detail_text: TextStyle,
    /// Radio toggle track width.
    pub toggle_w: f32,
    /// Radio toggle track height.
    pub toggle_h: f32,
    /// Radio toggle knob diameter.
    pub toggle_knob: f32,
    /// Radio toggle track fill when on.
    pub toggle_on_fill: Color,
    /// Radio toggle track fill when off.
    pub toggle_off_fill: Color,
    /// Radio toggle knob fill when on.
    pub toggle_knob_on: Color,
    /// Radio toggle knob fill when off.
    pub toggle_knob_off: Color,
    /// Action button height (Connect, Disconnect, Refresh, Wi-Fi settings).
    pub button_h: f32,
    /// Action button horizontal padding.
    pub button_padding: f32,
    /// Action button corner radius.
    pub button_radius: f32,
    /// Primary action button fill.
    pub button_fill: Color,
    /// Primary action button ink.
    pub button_ink: Color,
    /// Secondary/disabled button fill.
    pub button_secondary_fill: Color,
    /// Disabled button ink.
    pub button_disabled_ink: Color,
    /// Action button text type.
    pub button_text: TextStyle,
    /// Empty/loading/unavailable block height.
    pub empty_h: f32,
    /// Notice/error line height.
    pub notice_h: f32,
    /// Empty/error note type.
    pub note_text: TextStyle,
    /// Gap between device-page sections.
    pub section_gap: f32,
    /// Live accent ink for connected state glyphs.
    pub active_ink: Color,
}

impl DevicePageTokens {
    /// The iOS device page at the default accent: glass raised card, bone pills and 10 pt rows.
    #[must_use]
    pub const fn ios() -> Self {
        Self::ios_with_accent(tokens::ACCENT_CYAN)
    }

    /// The iOS device page carrying the live accent on connected glyphs.
    #[must_use]
    pub const fn ios_with_accent(accent: Color) -> Self {
        Self {
            header: tokens::DEVICE_HEADER,
            back: tokens::DEVICE_TARGET,
            back_glyph: tokens::DEVICE_BACK_GLYPH,
            title_text: tokens::BAR_PANEL_TITLE_TEXT,
            row: tokens::DEVICE_ROW,
            row_radius: tokens::BAR_ISLAND_TILE_RADIUS,
            row_padding: tokens::BAR_PANEL_PADDING,
            row_gap: tokens::BAR_PANEL_GAP,
            row_glyph: tokens::DEVICE_GLYPH,
            lock_glyph: tokens::DEVICE_LOCK_GLYPH,
            status_glyph: tokens::DEVICE_STATUS_GLYPH,
            row_title_text: tokens::BAR_PANEL_TITLE_TEXT,
            row_detail_text: tokens::BAR_PANEL_META_TEXT,
            row_meta_text: tokens::BAR_PANEL_META_TEXT,
            list_gap: tokens::DEVICE_LIST_GAP,
            card: tokens::DEVICE_CARD_H,
            card_radius: tokens::BAR_QS_TILE_RADIUS,
            card_padding: tokens::BAR_PANEL_PADDING,
            card_gap: tokens::BAR_PANEL_GAP,
            card_fill: ios_tokens::IOS_RAISED_FILL,
            card_title_text: tokens::BAR_PANEL_TITLE_TEXT,
            card_detail_text: tokens::BAR_PANEL_META_TEXT,
            toggle_w: tokens::DEVICE_TOGGLE_W,
            toggle_h: tokens::DEVICE_TOGGLE_H,
            toggle_knob: tokens::DEVICE_TOGGLE_KNOB,
            toggle_on_fill: tokens::PILL_BONE,
            toggle_off_fill: tokens::SURFACE_HOVER,
            toggle_knob_on: tokens::PILL_INK,
            toggle_knob_off: tokens::PILL_BONE,
            button_h: tokens::DEVICE_BUTTON_H,
            button_padding: tokens::BAR_PANEL_GAP,
            button_radius: tokens::DEVICE_BUTTON_H / 2.0,
            button_fill: tokens::PILL_BONE,
            button_ink: tokens::PILL_INK,
            button_secondary_fill: ios_tokens::IOS_RAISED_FILL,
            button_disabled_ink: tokens::BAR_QS_DISABLED_INK,
            button_text: tokens::BAR_PANEL_TITLE_TEXT,
            empty_h: tokens::DEVICE_EMPTY_H,
            notice_h: tokens::DEVICE_NOTICE_H,
            note_text: tokens::BAR_PANEL_BODY_TEXT,
            section_gap: tokens::BAR_PANEL_GAP,
            active_ink: accent,
        }
    }

    /// The Material device page at the default accent: tonal raised card, 12 pt rows and primary buttons.
    #[must_use]
    pub fn material() -> Self {
        Self::material_with_accent(tokens::MATERIAL_SECONDARY)
    }

    /// The Material device page carrying the live accent on toggles, buttons and connected glyphs.
    #[must_use]
    pub fn material_with_accent(accent: Color) -> Self {
        Self {
            header: tokens::DEVICE_HEADER,
            back: tokens::M3E_BACK_TARGET,
            back_glyph: tokens::M3E_ICON,
            title_text: tokens::M3E_TITLE_MEDIUM,
            row: tokens::DEVICE_ROW,
            row_radius: tokens::M3E_QS_DETAIL_ROW_RADIUS,
            row_padding: tokens::M3E_CONTROL_TILE_PAD,
            row_gap: tokens::M3E_TITLE_GAP,
            row_glyph: tokens::M3E_QS_TILE_ICON,
            lock_glyph: tokens::DEVICE_LOCK_GLYPH,
            status_glyph: tokens::M3E_QS_TILE_ICON,
            row_title_text: tokens::M3E_LABEL_LARGE,
            row_detail_text: tokens::M3E_LABEL_MEDIUM,
            row_meta_text: tokens::M3E_LABEL_SMALL,
            list_gap: tokens::M3E_ROW_GAP,
            card: tokens::DEVICE_CARD_H,
            card_radius: tokens::M3E_QS_DETAIL_CARD_RADIUS,
            card_padding: tokens::M3E_CONTROL_TILE_PAD,
            card_gap: tokens::M3E_TITLE_GAP,
            card_fill: tokens::M3E_QS_DETAIL_SURFACE,
            card_title_text: tokens::M3E_LABEL_LARGE,
            card_detail_text: tokens::M3E_LABEL_MEDIUM,
            toggle_w: tokens::DEVICE_TOGGLE_W,
            toggle_h: tokens::DEVICE_TOGGLE_H,
            toggle_knob: tokens::DEVICE_TOGGLE_KNOB,
            toggle_on_fill: accent,
            toggle_off_fill: tokens::M3E_QS_DETAIL_SURFACE,
            toggle_knob_on: tokens::MATERIAL_ON_PRIMARY,
            toggle_knob_off: tokens::M3E_QS_DETAIL_TEXT,
            button_h: tokens::DEVICE_BUTTON_H,
            button_padding: tokens::M3E_CONTROL_TILE_PAD,
            button_radius: tokens::DEVICE_BUTTON_H / 2.0,
            button_fill: accent,
            button_ink: tokens::MATERIAL_ON_PRIMARY,
            button_secondary_fill: tokens::M3E_QS_DETAIL_SURFACE,
            button_disabled_ink: tokens::state_layer(
                tokens::M3E_QS_DETAIL_CONTAINER,
                tokens::M3E_QS_DETAIL_TEXT,
                tokens::MATERIAL_STATE_DISABLED,
            ),
            button_text: tokens::M3E_LABEL_MEDIUM,
            empty_h: tokens::DEVICE_EMPTY_H,
            notice_h: tokens::DEVICE_NOTICE_H,
            note_text: tokens::M3E_LABEL_LARGE,
            section_gap: tokens::M3E_QS_DETAIL_SECTION_GAP,
            active_ink: accent,
        }
    }

    /// The Nothing device page at the default accent: mono captions, hairline raised card and bone buttons.
    #[must_use]
    pub const fn nothing() -> Self {
        Self::nothing_with_accent(tokens::NOTHING_ACCENT)
    }

    /// The Nothing device page carrying the live accent on connected glyphs.
    #[must_use]
    pub const fn nothing_with_accent(accent: Color) -> Self {
        Self {
            header: tokens::DEVICE_HEADER,
            back: tokens::DEVICE_TARGET,
            back_glyph: tokens::DEVICE_BACK_GLYPH,
            title_text: tokens::NOTHING_MENU_TEXT,
            row: tokens::DEVICE_ROW,
            row_radius: tokens::NOTHING_ROW_RADIUS,
            row_padding: tokens::NOTHING_ROW_PADDING,
            row_gap: tokens::NOTHING_PANEL_GAP,
            row_glyph: tokens::DEVICE_GLYPH,
            lock_glyph: tokens::DEVICE_LOCK_GLYPH,
            status_glyph: tokens::DEVICE_STATUS_GLYPH,
            row_title_text: tokens::NOTHING_ROW_TITLE_TEXT,
            row_detail_text: tokens::NOTHING_LABEL_TEXT,
            row_meta_text: tokens::NOTHING_LABEL_TEXT,
            list_gap: tokens::DEVICE_LIST_GAP,
            card: tokens::DEVICE_CARD_H,
            card_radius: tokens::NOTHING_ROW_RADIUS,
            card_padding: tokens::NOTHING_PANEL_GAP,
            card_gap: tokens::NOTHING_PANEL_GAP,
            card_fill: tokens::NOTHING_RAISED,
            card_title_text: tokens::NOTHING_ROW_TITLE_TEXT,
            card_detail_text: tokens::NOTHING_LABEL_TEXT,
            toggle_w: tokens::DEVICE_TOGGLE_W,
            toggle_h: tokens::DEVICE_TOGGLE_H,
            toggle_knob: tokens::DEVICE_TOGGLE_KNOB,
            toggle_on_fill: tokens::NOTHING_TEXT,
            toggle_off_fill: tokens::NOTHING_RAISED,
            toggle_knob_on: tokens::NOTHING_BODY,
            toggle_knob_off: tokens::NOTHING_TEXT,
            button_h: tokens::DEVICE_BUTTON_H,
            button_padding: tokens::NOTHING_PANEL_GAP,
            button_radius: tokens::DEVICE_BUTTON_H / 2.0,
            button_fill: tokens::NOTHING_TEXT,
            button_ink: tokens::NOTHING_BODY,
            button_secondary_fill: tokens::NOTHING_RAISED,
            button_disabled_ink: tokens::NOTHING_TEXT_SECONDARY,
            button_text: tokens::NOTHING_LABEL_TEXT,
            empty_h: tokens::DEVICE_EMPTY_H,
            notice_h: tokens::DEVICE_NOTICE_H,
            note_text: tokens::NOTHING_BODY_TEXT,
            section_gap: tokens::NOTHING_PANEL_GAP,
            active_ink: accent,
        }
    }

    /// The Haze device page: opaque raised card, accent-toned primary button and sheet rows.
    #[must_use]
    pub fn haze(accent: Color) -> Self {
        let teal = tokens::accent_tone(accent, tokens::HAZE_ACCENT, tokens::HAZE_TEAL);
        Self {
            header: tokens::DEVICE_HEADER,
            back: tokens::DEVICE_TARGET,
            back_glyph: tokens::DEVICE_BACK_GLYPH,
            title_text: tokens::HAZE_PANEL_TITLE_TEXT,
            row: tokens::DEVICE_ROW,
            row_radius: tokens::HAZE_PANEL_ROW_RADIUS,
            row_padding: tokens::HAZE_PANEL_ROW_PADDING,
            row_gap: tokens::HAZE_PANEL_GAP,
            row_glyph: tokens::DEVICE_GLYPH,
            lock_glyph: tokens::DEVICE_LOCK_GLYPH,
            status_glyph: tokens::DEVICE_STATUS_GLYPH,
            row_title_text: tokens::HAZE_PANEL_LABEL_TEXT,
            row_detail_text: tokens::HAZE_CAPTION_TEXT,
            row_meta_text: tokens::HAZE_CAPTION_TEXT,
            list_gap: tokens::DEVICE_LIST_GAP,
            card: tokens::DEVICE_CARD_H,
            card_radius: tokens::HAZE_PANEL_QS_TILE_RADIUS,
            card_padding: tokens::HAZE_PANEL_QS_TILE_PADDING,
            card_gap: tokens::HAZE_PANEL_GAP,
            card_fill: tokens::HAZE_RAISED,
            card_title_text: tokens::HAZE_PANEL_LABEL_TEXT,
            card_detail_text: tokens::HAZE_CAPTION_TEXT,
            toggle_w: tokens::DEVICE_TOGGLE_W,
            toggle_h: tokens::DEVICE_TOGGLE_H,
            toggle_knob: tokens::DEVICE_TOGGLE_KNOB,
            toggle_on_fill: teal,
            toggle_off_fill: tokens::HAZE_HOVER,
            toggle_knob_on: tokens::TEXT_PRIMARY,
            toggle_knob_off: tokens::TEXT_PRIMARY,
            button_h: tokens::DEVICE_BUTTON_H,
            button_padding: tokens::HAZE_PANEL_ROW_PADDING,
            button_radius: tokens::DEVICE_BUTTON_H / 2.0,
            button_fill: teal,
            button_ink: tokens::TEXT_PRIMARY,
            button_secondary_fill: tokens::HAZE_RAISED,
            button_disabled_ink: tokens::TEXT_SECONDARY,
            button_text: tokens::HAZE_CAPTION_TEXT,
            empty_h: tokens::DEVICE_EMPTY_H,
            notice_h: tokens::DEVICE_NOTICE_H,
            note_text: tokens::HAZE_PANEL_BODY_TEXT,
            section_gap: tokens::HAZE_PANEL_GAP,
            active_ink: accent,
        }
    }
}

/// The measured values the unified search results and action pane render with.
///
/// Shared by Start search and the HyperSearch overlay so both surfaces stay
/// token-only and identical in geometry; per-theme constructors reuse the
/// existing palette, spacing, radius and type tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SearchTokens {
    /// Action-pane column width in points.
    pub pane_width: f32,
    /// One result hit row height in points.
    pub result_row: f32,
    /// One section header height in points.
    pub section_header: f32,
    /// One action row height in points.
    pub action_row: f32,
    /// Footer hint strip height in points.
    pub footer: f32,
    /// HyperSearch overlay panel width in points.
    pub overlay_width: f32,
    /// Tallest HyperSearch overlay panel height in points.
    pub overlay_max_height: f32,
    /// Shortest HyperSearch overlay panel height in points.
    pub overlay_min_height: f32,
    /// Distance from the top of the display to the panel, in points.
    pub overlay_top: f32,
    /// HyperSearch input field height in points.
    pub overlay_field_height: f32,
    /// HyperSearch input field corner radius in points.
    pub overlay_field_radius: f32,
    /// HyperSearch input field fill colour.
    pub overlay_field_fill: Color,
    /// Gap between the overlay input field and the results body.
    pub overlay_field_gap: f32,
    /// HyperSearch panel surface fill.
    pub overlay_fill: Color,
    /// HyperSearch panel rim ink.
    pub overlay_rim: Color,
    /// HyperSearch panel rim width; zero is a borderless panel.
    pub overlay_rim_width: f32,
    /// HyperSearch panel corner radius in points.
    pub overlay_radius: f32,
    /// Hairline divider width between results and actions.
    pub divider_width: f32,
    /// Hairline divider ink.
    pub divider_color: Color,
    /// Gap between the results column, divider and action pane.
    pub pane_gap: f32,
    /// Gap between result sections, rows and the section header.
    pub row_gap: f32,
    /// Gap between action rows.
    pub action_gap: f32,
    /// Horizontal padding inside one result or action row.
    pub row_padding: f32,
    /// Gap between a hit icon and its title column.
    pub icon_gap: f32,
    /// Gap between the kind label and metadata line.
    pub meta_gap: f32,
    /// Horizontal padding of the action pane column.
    pub pane_padding: f32,
    /// Vertical padding of the action pane column.
    pub pane_padding_y: f32,
    /// Result and action row corner radius.
    pub row_radius: f32,
    /// Leading glyph size in a result hit row.
    pub hit_icon: f32,
    /// Selected-hit artwork size in the action pane header.
    pub action_art: f32,
    /// Action-row glyph size.
    pub action_icon: f32,
    /// Action-pane header block height.
    pub header_height: f32,
    /// Notice line height inside the search surface.
    pub notice_row: f32,
    /// Gap between footer hint groups.
    pub hint_gap: f32,
    /// Gap between a footer hint key and its label.
    pub hint_pair_gap: f32,
    /// Minimum height of a loading, empty or unavailable block.
    pub empty_height: f32,
    /// Action-pane surface fill.
    pub pane_fill: Color,
    /// Selected result row fill.
    pub selected_fill: Color,
    /// Keyboard-focused result or action row fill.
    pub focus_fill: Color,
    /// Pointer-hover row fill.
    pub hover_fill: Color,
    /// Footer hint strip fill.
    pub footer_fill: Color,
    /// Section header type.
    pub section_text: TextStyle,
    /// Result hit title type.
    pub hit_title_text: TextStyle,
    /// Result hit metadata type.
    pub hit_meta_text: TextStyle,
    /// Action-pane kind label type.
    pub kind_text: TextStyle,
    /// Action row label type.
    pub action_text: TextStyle,
    /// Disabled action reason type.
    pub action_reason_text: TextStyle,
    /// Footer hint label type.
    pub footer_text: TextStyle,
    /// Footer hint key type.
    pub footer_key_text: TextStyle,
    /// Empty, loading and unavailable copy type.
    pub empty_text: TextStyle,
    /// Disabled ink opacity.
    pub disabled_alpha: f32,
    /// Keyboard focus ring width.
    pub focus_ring: f32,
    /// Theme focus ring ink; `None` keeps the live accent.
    pub focus_ring_color: Option<Color>,
}

impl SearchTokens {
    /// The iOS surface: glass states, bone type and a 10 pt row radius.
    #[must_use]
    pub const fn ios() -> Self {
        Self {
            pane_width: tokens::SEARCH_ACTIONS_WIDTH,
            result_row: tokens::SEARCH_RESULT_ROW,
            section_header: tokens::SEARCH_SECTION_HEADER,
            action_row: tokens::SEARCH_ACTION_ROW,
            footer: tokens::SEARCH_FOOTER,
            overlay_width: tokens::SEARCH_OVERLAY_WIDTH,
            overlay_max_height: tokens::SEARCH_OVERLAY_MAX_HEIGHT,
            overlay_min_height: tokens::SEARCH_OVERLAY_MIN_HEIGHT,
            overlay_top: tokens::SEARCH_OVERLAY_TOP,
            overlay_field_height: tokens::SEARCH_OVERLAY_FIELD_HEIGHT,
            overlay_field_radius: tokens::SEARCH_OVERLAY_FIELD_RADIUS,
            overlay_field_fill: ios_tokens::IOS_RAISED_FILL,
            overlay_field_gap: tokens::SEARCH_OVERLAY_FIELD_GAP,
            overlay_fill: ios_tokens::IOS_GLASS_FALLBACK,
            overlay_rim: tokens::BAR_PANEL_RIM_FILL,
            overlay_rim_width: tokens::BAR_ISLAND_RIM_WIDTH,
            overlay_radius: tokens::BAR_PANEL_RADIUS,
            divider_width: tokens::SEARCH_DIVIDER_WIDTH,
            divider_color: tokens::HAIRLINE,
            pane_gap: tokens::SEARCH_PANE_GAP,
            row_gap: tokens::SEARCH_ROW_GAP,
            action_gap: tokens::SEARCH_ACTION_GAP,
            row_padding: tokens::SEARCH_ROW_PADDING,
            icon_gap: tokens::SEARCH_ICON_GAP,
            meta_gap: tokens::SEARCH_META_GAP,
            pane_padding: tokens::BAR_PANEL_GAP,
            pane_padding_y: tokens::SEARCH_PANE_PADDING_Y,
            row_radius: tokens::BAR_ISLAND_TILE_RADIUS,
            hit_icon: tokens::SEARCH_HIT_ICON,
            action_art: tokens::SEARCH_ACTION_ART,
            action_icon: tokens::SEARCH_ACTION_ICON,
            header_height: tokens::SEARCH_ACTION_HEADER,
            notice_row: tokens::SEARCH_NOTICE_ROW,
            hint_gap: tokens::SEARCH_HINT_GAP,
            hint_pair_gap: tokens::SEARCH_HINT_PAIR_GAP,
            empty_height: tokens::SEARCH_EMPTY_HEIGHT,
            pane_fill: tokens::TRANSPARENT,
            selected_fill: ios_tokens::IOS_CARD_FILL,
            focus_fill: ios_tokens::IOS_CARD_FILL,
            hover_fill: ios_tokens::IOS_CARD_FILL,
            footer_fill: tokens::TRANSPARENT,
            section_text: tokens::BAR_PANEL_SECTION_TEXT,
            hit_title_text: tokens::BAR_PANEL_TITLE_TEXT,
            hit_meta_text: tokens::BAR_PANEL_META_TEXT,
            kind_text: tokens::BAR_PANEL_SECTION_TEXT,
            action_text: tokens::BAR_PANEL_TITLE_TEXT,
            action_reason_text: tokens::BAR_PANEL_META_TEXT,
            footer_text: tokens::BAR_PANEL_META_TEXT,
            footer_key_text: tokens::BAR_PANEL_SECTION_TEXT,
            empty_text: tokens::BAR_PANEL_BODY_TEXT,
            disabled_alpha: tokens::BAR_DISABLED_ALPHA,
            focus_ring: tokens::BAR_ISLAND_RIM_WIDTH,
            focus_ring_color: None,
        }
    }

    /// The Material surface at the default accent: tonal state layers, M3E type and 12 pt rows.
    #[must_use]
    pub fn material() -> Self {
        Self::material_with_accent(tokens::MATERIAL_SECONDARY)
    }

    /// The Material surface with the live accent focus ring.
    #[must_use]
    pub fn material_with_accent(accent: Color) -> Self {
        Self {
            pane_width: tokens::SEARCH_ACTIONS_WIDTH,
            result_row: tokens::SEARCH_RESULT_ROW,
            section_header: tokens::SEARCH_SECTION_HEADER,
            action_row: tokens::SEARCH_ACTION_ROW,
            footer: tokens::SEARCH_FOOTER,
            overlay_width: tokens::SEARCH_OVERLAY_WIDTH,
            overlay_max_height: tokens::SEARCH_OVERLAY_MAX_HEIGHT,
            overlay_min_height: tokens::SEARCH_OVERLAY_MIN_HEIGHT,
            overlay_top: tokens::SEARCH_OVERLAY_TOP,
            overlay_field_height: tokens::SEARCH_OVERLAY_FIELD_HEIGHT,
            overlay_field_radius: tokens::SEARCH_OVERLAY_FIELD_RADIUS,
            overlay_field_fill: tokens::MATERIAL_SURFACE_CONTAINER_HIGH,
            overlay_field_gap: tokens::SEARCH_OVERLAY_FIELD_GAP,
            overlay_fill: tokens::M3E_PANEL_GLASS_FALLBACK,
            overlay_rim: tokens::M3E_PANEL_GLASS_RIM_TOP,
            overlay_rim_width: tokens::M3E_PANEL_GLASS_RIM_WIDTH,
            overlay_radius: tokens::M3E_PANEL_GLASS_RADIUS,
            divider_width: tokens::SEARCH_DIVIDER_WIDTH,
            divider_color: tokens::state_layer(
                tokens::MATERIAL_SURFACE_CONTAINER,
                tokens::MATERIAL_TEXT,
                tokens::MATERIAL_STATE_HOVER,
            ),
            pane_gap: tokens::SEARCH_PANE_GAP,
            row_gap: tokens::SEARCH_ROW_GAP,
            action_gap: tokens::SEARCH_ACTION_GAP,
            row_padding: tokens::SEARCH_ROW_PADDING,
            icon_gap: tokens::SEARCH_ICON_GAP,
            meta_gap: tokens::SEARCH_META_GAP,
            pane_padding: tokens::M3E_PANEL_GAP,
            pane_padding_y: tokens::SEARCH_PANE_PADDING_Y,
            row_radius: tokens::M3E_ROW_RADIUS,
            hit_icon: tokens::SEARCH_HIT_ICON,
            action_art: tokens::SEARCH_ACTION_ART,
            action_icon: tokens::SEARCH_ACTION_ICON,
            header_height: tokens::SEARCH_ACTION_HEADER,
            notice_row: tokens::SEARCH_NOTICE_ROW,
            hint_gap: tokens::SEARCH_HINT_GAP,
            hint_pair_gap: tokens::SEARCH_HINT_PAIR_GAP,
            empty_height: tokens::SEARCH_EMPTY_HEIGHT,
            pane_fill: tokens::TRANSPARENT,
            selected_fill: tokens::state_layer(
                tokens::MATERIAL_SURFACE_CONTAINER,
                tokens::MATERIAL_TEXT,
                tokens::MATERIAL_STATE_FOCUS,
            ),
            focus_fill: tokens::state_layer(
                tokens::MATERIAL_SURFACE_CONTAINER,
                tokens::MATERIAL_TEXT,
                tokens::MATERIAL_STATE_FOCUS,
            ),
            hover_fill: tokens::state_layer(
                tokens::MATERIAL_SURFACE_CONTAINER,
                tokens::MATERIAL_TEXT,
                tokens::MATERIAL_STATE_HOVER,
            ),
            footer_fill: tokens::TRANSPARENT,
            section_text: tokens::M3E_LABEL_MEDIUM,
            hit_title_text: tokens::M3E_LABEL_LARGE,
            hit_meta_text: tokens::SEARCH_ACTION_REASON_TEXT,
            kind_text: tokens::M3E_LABEL_MEDIUM,
            action_text: tokens::M3E_LABEL_MEDIUM,
            action_reason_text: tokens::SEARCH_ACTION_REASON_TEXT,
            footer_text: tokens::M3E_LABEL_MEDIUM,
            footer_key_text: tokens::M3E_LABEL_MEDIUM,
            empty_text: tokens::M3E_LABEL_LARGE,
            disabled_alpha: tokens::BAR_DISABLED_ALPHA,
            focus_ring: tokens::M3E_FOCUS_RING,
            focus_ring_color: Some(accent),
        }
    }

    /// The Nothing surface: hairline rows, mono captions and a bone focus ring.
    ///
    /// The focus ring stays the measured monochrome ink regardless of accent.
    #[must_use]
    pub const fn nothing() -> Self {
        Self {
            pane_width: tokens::SEARCH_ACTIONS_WIDTH,
            result_row: tokens::SEARCH_RESULT_ROW,
            section_header: tokens::SEARCH_SECTION_HEADER,
            action_row: tokens::SEARCH_ACTION_ROW,
            footer: tokens::SEARCH_FOOTER,
            overlay_width: tokens::SEARCH_OVERLAY_WIDTH,
            overlay_max_height: tokens::SEARCH_OVERLAY_MAX_HEIGHT,
            overlay_min_height: tokens::SEARCH_OVERLAY_MIN_HEIGHT,
            overlay_top: tokens::SEARCH_OVERLAY_TOP,
            overlay_field_height: tokens::SEARCH_OVERLAY_FIELD_HEIGHT,
            overlay_field_radius: tokens::SEARCH_OVERLAY_FIELD_RADIUS,
            overlay_field_fill: tokens::NOTHING_RAISED,
            overlay_field_gap: tokens::SEARCH_OVERLAY_FIELD_GAP,
            overlay_fill: tokens::NOTHING_BODY,
            overlay_rim: tokens::NOTHING_HAIRLINE,
            overlay_rim_width: tokens::NOTHING_HAIRLINE_WIDTH,
            overlay_radius: tokens::NOTHING_RADIUS_PANEL,
            divider_width: tokens::SEARCH_DIVIDER_WIDTH,
            divider_color: tokens::NOTHING_HAIRLINE,
            pane_gap: tokens::SEARCH_PANE_GAP,
            row_gap: tokens::SEARCH_ROW_GAP,
            action_gap: tokens::SEARCH_ACTION_GAP,
            row_padding: tokens::SEARCH_ROW_PADDING,
            icon_gap: tokens::SEARCH_ICON_GAP,
            meta_gap: tokens::SEARCH_META_GAP,
            pane_padding: tokens::NOTHING_PANEL_GAP,
            pane_padding_y: tokens::SEARCH_PANE_PADDING_Y,
            row_radius: tokens::NOTHING_ROW_RADIUS,
            hit_icon: tokens::SEARCH_HIT_ICON,
            action_art: tokens::SEARCH_ACTION_ART,
            action_icon: tokens::SEARCH_ACTION_ICON,
            header_height: tokens::SEARCH_ACTION_HEADER,
            notice_row: tokens::SEARCH_NOTICE_ROW,
            hint_gap: tokens::SEARCH_HINT_GAP,
            hint_pair_gap: tokens::SEARCH_HINT_PAIR_GAP,
            empty_height: tokens::SEARCH_EMPTY_HEIGHT,
            pane_fill: tokens::TRANSPARENT,
            selected_fill: tokens::NOTHING_HOVER,
            focus_fill: tokens::NOTHING_HOVER,
            hover_fill: tokens::NOTHING_HOVER,
            footer_fill: tokens::TRANSPARENT,
            section_text: tokens::NOTHING_LABEL_TEXT,
            hit_title_text: tokens::NOTHING_ROW_TITLE_TEXT,
            hit_meta_text: tokens::NOTHING_LABEL_TEXT,
            kind_text: tokens::NOTHING_LABEL_TEXT,
            action_text: tokens::NOTHING_ROW_TITLE_TEXT,
            action_reason_text: tokens::NOTHING_LABEL_TEXT,
            footer_text: tokens::NOTHING_LABEL_TEXT,
            footer_key_text: tokens::NOTHING_LABEL_TEXT,
            empty_text: tokens::NOTHING_BODY_TEXT,
            disabled_alpha: tokens::BAR_DISABLED_ALPHA,
            focus_ring: tokens::NOTHING_FOCUS_RING,
            focus_ring_color: Some(tokens::NOTHING_TEXT),
        }
    }

    /// The Haze surface: raised states, sheet rows and the accent focus ring.
    #[must_use]
    pub const fn haze(accent: Color) -> Self {
        Self {
            pane_width: tokens::SEARCH_ACTIONS_WIDTH,
            result_row: tokens::SEARCH_RESULT_ROW,
            section_header: tokens::SEARCH_SECTION_HEADER,
            action_row: tokens::SEARCH_ACTION_ROW,
            footer: tokens::SEARCH_FOOTER,
            overlay_width: tokens::SEARCH_OVERLAY_WIDTH,
            overlay_max_height: tokens::SEARCH_OVERLAY_MAX_HEIGHT,
            overlay_min_height: tokens::SEARCH_OVERLAY_MIN_HEIGHT,
            overlay_top: tokens::SEARCH_OVERLAY_TOP,
            overlay_field_height: tokens::SEARCH_OVERLAY_FIELD_HEIGHT,
            overlay_field_radius: tokens::SEARCH_OVERLAY_FIELD_RADIUS,
            overlay_field_fill: tokens::HAZE_RAISED,
            overlay_field_gap: tokens::SEARCH_OVERLAY_FIELD_GAP,
            overlay_fill: tokens::HAZE_PAGE,
            overlay_rim: tokens::HAZE_BORDER,
            overlay_rim_width: tokens::PANEL_EDGE_WIDTH,
            overlay_radius: tokens::HAZE_PANEL_RADIUS,
            divider_width: tokens::SEARCH_DIVIDER_WIDTH,
            divider_color: tokens::HAZE_BORDER,
            pane_gap: tokens::SEARCH_PANE_GAP,
            row_gap: tokens::SEARCH_ROW_GAP,
            action_gap: tokens::SEARCH_ACTION_GAP,
            row_padding: tokens::SEARCH_ROW_PADDING,
            icon_gap: tokens::SEARCH_ICON_GAP,
            meta_gap: tokens::SEARCH_META_GAP,
            pane_padding: tokens::HAZE_PANEL_GAP,
            pane_padding_y: tokens::SEARCH_PANE_PADDING_Y,
            row_radius: tokens::HAZE_PANEL_ROW_RADIUS,
            hit_icon: tokens::SEARCH_HIT_ICON,
            action_art: tokens::SEARCH_ACTION_ART,
            action_icon: tokens::SEARCH_ACTION_ICON,
            header_height: tokens::SEARCH_ACTION_HEADER,
            notice_row: tokens::SEARCH_NOTICE_ROW,
            hint_gap: tokens::SEARCH_HINT_GAP,
            hint_pair_gap: tokens::SEARCH_HINT_PAIR_GAP,
            empty_height: tokens::SEARCH_EMPTY_HEIGHT,
            pane_fill: tokens::TRANSPARENT,
            selected_fill: tokens::HAZE_HOVER,
            focus_fill: tokens::HAZE_HOVER,
            hover_fill: tokens::HAZE_HOVER,
            footer_fill: tokens::TRANSPARENT,
            section_text: tokens::HAZE_CAPTION_TEXT,
            hit_title_text: tokens::HAZE_PANEL_LABEL_TEXT,
            hit_meta_text: tokens::HAZE_CAPTION_TEXT,
            kind_text: tokens::HAZE_CAPTION_TEXT,
            action_text: tokens::HAZE_PANEL_LABEL_TEXT,
            action_reason_text: tokens::HAZE_CAPTION_TEXT,
            footer_text: tokens::HAZE_CAPTION_TEXT,
            footer_key_text: tokens::HAZE_CAPTION_TEXT,
            empty_text: tokens::HAZE_PANEL_BODY_TEXT,
            disabled_alpha: tokens::HAZE_PANEL_DISABLED_ALPHA,
            focus_ring: tokens::HAZE_PANEL_FOCUS_RING,
            focus_ring_color: Some(accent),
        }
    }
}

/// The family a panel's surface belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelStyle {
    /// The measured iOS glass panel.
    Glass,
    /// The Material tonal panel.
    Tonal,
    /// The Nothing hairline panel.
    Hairline,
    /// The Haze sheet panel.
    Sheet,
}

/// How a panel paints its rim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RimStyle {
    /// An opaque filled plate behind the body, as iOS glass uses.
    FilledPlate,
    /// A vertical gradient border, as a Haze sheet uses.
    BorderGradient,
    /// A single solid hairline border.
    Solid,
    /// No rim at all, as the Material tonal panel uses.
    None,
}

/// How a panel plays its entrance and exit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelMotionKind {
    /// The measured default presence motion with no extra travel.
    Default,
    /// Rise from the travel distance while fading in.
    Rise,
    /// Fade in place with no travel.
    Fade,
}

/// Which notification/calendar centre layout the panel paints.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CentreLayout {
    /// The separate legacy notification and calendar panels.
    #[default]
    Legacy,
    /// The combined single-scroll notification and month-calendar column.
    Combined,
}

/// How the Start home planner fits apps into the room above its anchor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartPlanKind {
    /// Draw every app and clamp the scrolling body to the room.
    ShowAllThenClamp,
    /// Cap the pinned and recent blocks to the room and report the rest.
    CapToRoom,
    /// Fill the runtime room with the capped Recommended rows and as many
    /// pinned grid rows as fit, adding more lines only when slack remains.
    FillRoom,
}

/// The measured values the flyout panels render with.
///
/// The panel chrome is shared by every theme; this value is what the shared
/// shell and the panel bodies read instead of matching a theme in the view. The
/// iOS value reproduces the measured glass panel exactly, and the Material
/// value is the flat tonal panel from the M3E token set. Fields added for the
/// full-panel redesign carry their design values now; fields that existing
/// views still read keep today's measured values until their owning slice
/// opts in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelTokens {
    /// Panel surface fill.
    pub surface: Color,
    /// Width of the painted rim, or zero for a borderless surface.
    pub rim: f32,
    /// Whether the panel paints its contact shadow.
    pub shadow: bool,
    /// The panel surface family.
    pub style: PanelStyle,
    /// How the panel paints its rim.
    pub rim_style: RimStyle,
    /// Top of the panel body gradient.
    pub body_top: Color,
    /// Bottom of the panel body gradient.
    pub body_bottom: Color,
    /// Top rim or plate fill colour.
    pub rim_top: Color,
    /// Bottom rim colour.
    pub rim_bottom: Color,
    /// Floating contact shadow.
    pub drop_shadow: Shadow,
    /// Whether the shell paints the top crown light.
    pub crown: bool,
    /// Whether the shell paints the static grain layer.
    pub grain: bool,
    /// Focus ring colour; `None` keeps Rune's default ring.
    pub focus_ring_color: Option<Color>,
    /// Panel entrance and exit motion recipe.
    pub panel_motion: PanelMotionKind,
    /// Hover state layer on the panel surface.
    pub state_hover: Color,
    /// Keyboard-focus state layer on the panel surface.
    pub state_focus: Color,
    /// Press state layer on the panel surface.
    pub state_press: Color,
    /// Panel corner radius.
    pub radius: f32,
    /// Content padding.
    pub padding: f32,
    /// Gap between two panel sections.
    pub gap: f32,
    /// Header height.
    pub header: f32,
    /// Start and All apps header height.
    pub start_header: f32,
    /// Whether the Start header stacks its title above the date subtitle.
    pub start_header_stacked: bool,
    /// Gap between the title and subtitle of a stacked Start header.
    pub header_gap: f32,
    /// Width of the All apps Back target.
    pub back_width: f32,
    /// Height of the All apps Back target.
    pub back_height: f32,
    /// Start and All apps title type.
    pub start_title_text: TextStyle,
    /// Search header title type.
    pub search_title_text: TextStyle,
    /// Overflow header title type.
    pub overflow_title_text: TextStyle,
    /// Start home header copy.
    pub start_title: &'static str,
    /// All apps header and action copy.
    pub all_apps_title: &'static str,
    /// Search panel header copy.
    pub search_title: &'static str,
    /// Overflow panel header copy.
    pub more_apps_title: &'static str,
    /// Pinned section copy.
    pub pinned_title: &'static str,
    /// Recommended section copy.
    pub recommended_title: &'static str,
    /// Notification section header copy.
    pub notifications_title: &'static str,
    /// Clear-all action copy.
    pub clear_label: &'static str,
    /// Empty Search body copy when the query is empty.
    pub search_empty_note: &'static str,
    /// Notification section header height in the combined centre.
    pub notification_header: f32,
    /// Notification section header type in the combined centre.
    pub notification_header_text: TextStyle,
    /// Notification row title type in the combined centre.
    pub notification_title_text: TextStyle,
    /// Gap between the notification section header and its rows.
    pub notification_section_gap: f32,
    /// Gap between the centre scroll column and the Clear-all footer.
    pub clear_gap: f32,
    /// Section label height.
    pub section: f32,
    /// Height of a "more" line under a capped Start block.
    pub more_height: f32,
    /// List row height.
    pub row: f32,
    /// List row corner radius.
    pub row_radius: f32,
    /// List row app icon size.
    pub row_icon: f32,
    /// Horizontal padding inside a list row.
    pub row_padding: f32,
    /// List row name type.
    pub row_label_text: TextStyle,
    /// List row detail type.
    pub row_detail_text: TextStyle,
    /// Whether a list row deduplicates a window title matching its app name.
    pub row_dedup_detail: bool,
    /// Gap between rows in a list.
    pub list_gap: f32,
    /// Search result row height.
    pub search_row: f32,
    /// Field height.
    pub field: f32,
    /// Field corner radius.
    pub field_radius: f32,
    /// Field fill.
    pub field_fill: Color,
    /// Magnifier glyph size inside a field.
    pub field_icon: f32,
    /// Gap between a field's glyph and its text.
    pub field_gap: f32,
    /// Menu corner radius.
    pub menu_radius: f32,
    /// Menu width.
    pub menu_width: f32,
    /// Menu item height.
    pub menu_item: f32,
    /// Control tile height.
    pub tile: f32,
    /// Whether the theme's sliders take pointer drags instead of step targets.
    pub slider: bool,
    /// Keyboard focus ring width.
    pub focus_ring: f32,
    /// Start panel width.
    pub start_width: f32,
    /// Largest height the Start panel may grow to.
    pub start_max_height: f32,
    /// Start panel floor: equal to `start_max_height` for a fixed panel.
    pub start_min_height: f32,
    /// Search panel width.
    pub search_width: f32,
    /// Search panel design height.
    pub search_height: f32,
    /// Search panel floor: equal to `search_height` for a fixed panel.
    pub search_min_height: f32,
    /// Control-centre width.
    pub control_width: f32,
    /// Control-centre height.
    pub control_height: f32,
    /// Notification-panel width.
    pub notifications_width: f32,
    /// Calendar-panel width.
    pub calendar_width: f32,
    /// Calendar-panel height.
    pub calendar_height: f32,
    /// Overflow-panel width.
    pub overflow_width: f32,
    /// Start grid cell height.
    pub grid_cell: f32,
    /// Start grid cell width; the grid's columns and gaps fill the inner width.
    pub grid_cell_width: f32,
    /// Start grid icon size.
    pub grid_icon: f32,
    /// Gap between two Start grid cells.
    pub grid_gap: f32,
    /// Start grid label type.
    pub grid_text: TextStyle,
    /// Fixed grid label width; zero keeps the text's intrinsic width.
    pub grid_text_width: f32,
    /// Recent/recommended cell height.
    pub recent_height: f32,
    /// Recent/recommended and list-row icon size.
    pub recent_icon: f32,
    /// Horizontal gap between the two Recommended columns.
    pub recent_col_gap: f32,
    /// Vertical gap between Recommended rows.
    pub recent_row_gap: f32,
    /// Start footer height.
    pub footer: f32,
    /// Start footer row height; the shared footer stays at its legacy height.
    pub start_footer: f32,
    /// Empty-state line height.
    pub empty: f32,
    /// Panel title type.
    pub title_text: TextStyle,
    /// Row name type.
    pub label_text: TextStyle,
    /// Row detail type.
    pub detail_text: TextStyle,
    /// Subtitle, count and date type.
    pub meta_text: TextStyle,
    /// Section label type.
    pub section_text: TextStyle,
    /// Field text type.
    pub field_text: TextStyle,
    /// Empty-state line type.
    pub empty_text: TextStyle,
    /// Whether the no-match line quotes the query.
    pub quote_query: bool,
    /// Which notification/calendar centre layout paints.
    pub centre_layout: CentreLayout,
    /// Combined notification/calendar centre width.
    pub centre_width: f32,
    /// Notification row height in the combined centre.
    pub notification_row: f32,
    /// Gap between notification rows.
    pub notification_gap: f32,
    /// Extra breathing room below the notification rows.
    pub notification_slack: f32,
    /// Horizontal padding inside a notification row.
    pub notification_row_padding: f32,
    /// Smallest notification panel height.
    pub notification_min_height: f32,
    /// Largest notification panel height.
    pub notification_max_height: f32,
    /// Whether a notification draws one app and time meta line instead of a
    /// body line with a right-aligned time.
    pub notification_meta_line: bool,
    /// Whether a notification paints its icon in a rounded plate.
    pub notification_icon_plate: bool,
    /// Notification app-mark size in the combined centre.
    pub notification_icon: f32,
    /// Notification app-mark plate corner radius.
    pub notification_icon_radius: f32,
    /// Notification app-mark glyph size.
    pub notification_icon_glyph: f32,
    /// Largest overflow panel height.
    pub overflow_max_height: f32,
    /// Whether an empty list draws a stretched centred note.
    pub empty_note_stretched: bool,
    /// Clear-all footer button height.
    pub clear_height: f32,
    /// Fixed Clear-all button width; zero sizes to its content.
    pub clear_width: f32,
    /// Clear-all button border width; zero paints no border.
    pub clear_border: f32,
    /// Clear-all button border ink.
    pub clear_border_color: Color,
    /// Clear-all footer button corner radius.
    pub clear_radius: f32,
    /// Clear-all footer button fill.
    pub clear_fill: Color,
    /// Clear-all footer text type.
    pub clear_text: TextStyle,
    /// Clear-all footer ink.
    pub clear_ink: Color,
    /// Whether the clear-all button attaches hover and press motion.
    pub clear_motion: bool,
    /// Footer gear/power hit target.
    pub footer_target: f32,
    /// Whether the Start footer carries the settings gear target.
    pub footer_gear: bool,
    /// Whether the Start footer avatar shows the user's initial.
    pub avatar_initial: bool,
    /// Start footer avatar diameter.
    pub avatar: f32,
    /// Fallback person glyph size inside the footer avatar.
    pub avatar_glyph: f32,
    /// Footer avatar disc fill.
    pub avatar_fill: Color,
    /// Footer avatar rim width; zero paints no rim.
    pub avatar_rim: f32,
    /// Footer avatar rim ink.
    pub avatar_rim_ink: Color,
    /// Footer avatar initial ink.
    pub avatar_ink: Color,
    /// Footer avatar fallback glyph ink.
    pub avatar_glyph_ink: Color,
    /// "New" chip copy.
    pub chip_label: &'static str,
    /// "New" chip height.
    pub chip_h: f32,
    /// "New" chip corner radius.
    pub chip_r: f32,
    /// "New" chip horizontal padding.
    pub chip_pad: f32,
    /// "New" chip label type.
    pub chip_text: TextStyle,
    /// "New" chip fill.
    pub chip_fill: Color,
    /// "New" chip ink.
    pub chip_ink: Color,
    /// Start footer user-name type.
    pub user_name_text: TextStyle,
    /// Media card title type.
    pub media_title_text: TextStyle,
    /// Whether the overflow panel lists the bar's hidden apps instead of the
    /// island split.
    pub overflow_bar_plan: bool,
    /// Popover menu surface fill.
    pub menu_surface: Color,
    /// Disabled ink opacity.
    pub disabled_alpha: f32,
    /// Panel rise travel in points.
    pub panel_travel: f32,
    /// Panel enter motion curve.
    pub enter_motion: Curve,
    /// Panel exit motion curve.
    pub exit_motion: Curve,
    /// Maximum Start grid columns.
    pub grid_columns: usize,
    /// Inner width at which the Start grid falls to four columns.
    pub fallback_4: f32,
    /// Inner width at which the Start grid falls to three columns.
    pub fallback_3: f32,
    /// Recommended/recent app columns.
    pub recent_columns: usize,
    /// Most recommended/recent rows shown.
    pub recent_rows_max: usize,
    /// How the Start home planner fits its apps into the room.
    pub start_plan: StartPlanKind,
    /// Month calendar geometry.
    pub calendar: CalendarTokens,
    /// Quick-settings media card geometry.
    pub media: MediaTokens,
    /// Quick-settings tile, toggle and status geometry.
    pub quick: QuickTokens,
    /// The app jump menu values.
    pub jump: MenuTokens,
    /// The bar's right-click menu values.
    pub bar_menu: MenuTokens,
    /// The app window preview values.
    pub preview: PreviewTokens,
    /// The shared power-menu values.
    pub power_menu: PowerMenuTokens,
    /// The account-menu values above Start's footer avatar.
    pub account_menu: AccountMenuTokens,
    /// The shared device-page (Wi-Fi, Bluetooth) values.
    pub device: DevicePageTokens,
    /// The tray-overflow flyout values.
    pub tray_overflow: TrayOverflowTokens,
    /// The unified search results and action-pane values.
    pub search: SearchTokens,
}

impl PanelTokens {
    /// The inner content width of a panel of `panel_width`.
    ///
    /// A filled rim plate takes layout space on both sides; every other rim
    /// style paints inside the panel without shrinking its padded content box.
    #[must_use]
    pub fn content_width(&self, panel_width: f32) -> f32 {
        let rim = match self.rim_style {
            RimStyle::FilledPlate => self.rim,
            RimStyle::BorderGradient | RimStyle::Solid | RimStyle::None => 0.0,
        };
        (panel_width - rim * 2.0 - self.padding * 2.0).max(0.0)
    }

    /// The Start grid column count that fits `inner_width`.
    ///
    /// Six columns at or above 500 pt, four down to 380 pt, and three below
    /// that. The thresholds come from the theme's fallback tokens.
    #[must_use]
    pub fn grid_columns(&self, inner_width: f32) -> usize {
        if inner_width >= self.fallback_4 {
            self.grid_columns
        } else if inner_width >= self.fallback_3 {
            4
        } else {
            3
        }
    }

    /// The measured iOS panel chrome at the default accent.
    ///
    /// Every value is the constant the shared panel painted before the token
    /// struct existed, so reading it is provably free of visual change.
    #[must_use]
    pub fn ios() -> Self {
        Self::ios_with_accent(tokens::ACCENT_CYAN)
    }

    /// The measured iOS panel chrome carrying the live accent on state ink,
    /// slider fills, the on-tile wash, the chip wash and the focus ring.
    #[must_use]
    pub fn ios_with_accent(accent: Color) -> Self {
        Self {
            surface: ios_tokens::IOS_GLASS_FALLBACK,
            rim: tokens::BAR_ISLAND_RIM_WIDTH,
            shadow: true,
            style: PanelStyle::Glass,
            rim_style: RimStyle::FilledPlate,
            body_top: ios_tokens::IOS_GLASS_FALLBACK,
            body_bottom: ios_tokens::IOS_GLASS_FALLBACK,
            rim_top: tokens::BAR_PANEL_RIM_FILL,
            rim_bottom: tokens::BAR_PANEL_RIM_FILL,
            drop_shadow: tokens::BAR_DROP_SHADOW,
            crown: true,
            grain: false,
            focus_ring_color: None,
            panel_motion: PanelMotionKind::Default,
            state_hover: ios_tokens::IOS_CARD_FILL,
            state_focus: ios_tokens::IOS_CARD_FILL,
            state_press: ios_tokens::IOS_CARD_FILL,
            radius: tokens::BAR_PANEL_RADIUS,
            padding: tokens::BAR_PANEL_PADDING,
            gap: tokens::BAR_PANEL_GAP,
            header: tokens::BAR_PANEL_HEADER_HEIGHT,
            start_header: tokens::BAR_PANEL_HEADER_HEIGHT,
            start_header_stacked: false,
            header_gap: 0.0,
            back_width: tokens::BAR_PANEL_BACK_WIDTH,
            back_height: tokens::BAR_PANEL_BACK_HEIGHT,
            start_title_text: tokens::BAR_PANEL_HEADER_TEXT,
            search_title_text: tokens::BAR_PANEL_HEADER_TEXT,
            overflow_title_text: tokens::BAR_PANEL_HEADER_TEXT,
            start_title: "Start",
            all_apps_title: "All apps",
            search_title: "Search",
            more_apps_title: "More apps",
            pinned_title: "Pinned",
            recommended_title: "Recommended",
            notifications_title: "Notifications",
            clear_label: "Clear all",
            search_empty_note: "No apps are open on this display",
            notification_header: tokens::BAR_PANEL_HEADER_HEIGHT,
            notification_header_text: tokens::BAR_PANEL_HEADER_TEXT,
            notification_title_text: tokens::BAR_PANEL_TITLE_TEXT,
            notification_section_gap: tokens::BAR_CAL_GAP,
            clear_gap: tokens::BAR_CAL_GAP,
            section: tokens::BAR_PANEL_SECTION_HEIGHT,
            more_height: tokens::BAR_PANEL_MORE_HEIGHT,
            row: tokens::BAR_PANEL_ROW_HEIGHT,
            row_radius: tokens::BAR_ISLAND_TILE_RADIUS,
            row_icon: tokens::BAR_PANEL_ICON,
            row_padding: tokens::BAR_PANEL_PADDING,
            row_label_text: tokens::BAR_LABEL_TEXT,
            row_detail_text: tokens::BAR_DATE_TEXT,
            row_dedup_detail: false,
            list_gap: tokens::BAR_PANEL_GAP,
            search_row: tokens::BAR_PANEL_SEARCH_ROW,
            field: tokens::BAR_PANEL_START_FIELD_HEIGHT,
            field_radius: tokens::BAR_PANEL_START_FIELD_RADIUS,
            field_fill: ios_tokens::IOS_RAISED_FILL,
            field_icon: tokens::BAR_ISLAND_TRAY_GLYPH,
            field_gap: tokens::BAR_ISLAND_GAP,
            menu_radius: tokens::BAR_MENU_RADIUS,
            menu_width: tokens::BAR_MENU_WIDTH,
            menu_item: tokens::BAR_MENU_ITEM_HEIGHT,
            tile: tokens::BAR_CONTROL_TILE_HEIGHT,
            slider: false,
            focus_ring: tokens::BAR_ISLAND_RIM_WIDTH,
            start_width: tokens::BAR_PANEL_START_WIDTH,
            start_max_height: tokens::BAR_PANEL_START_HEIGHT,
            start_min_height: tokens::BAR_PANEL_START_MIN_HEIGHT,
            search_width: tokens::BAR_PANEL_SEARCH_WIDTH,
            search_height: tokens::BAR_PANEL_ROOM_MAX_IOS,
            search_min_height: tokens::BAR_PANEL_SEARCH_MIN_HEIGHT,
            control_width: tokens::BAR_PANEL_CONTROL_WIDTH,
            control_height: tokens::BAR_CONTROL_PANEL_HEIGHT,
            notifications_width: tokens::BAR_CENTRE_WIDTH,
            calendar_width: tokens::BAR_CENTRE_WIDTH,
            calendar_height: tokens::BAR_CAL_BLOCK_HEIGHT,
            overflow_width: tokens::BAR_PANEL_WIDTH,
            grid_cell: tokens::BAR_PANEL_TILE_HEIGHT,
            grid_cell_width: tokens::BAR_PANEL_START_CELL_WIDTH,
            grid_icon: tokens::BAR_PANEL_GRID_ICON,
            grid_gap: tokens::BAR_PANEL_GAP,
            grid_text: tokens::BAR_PANEL_GRID_TEXT,
            grid_text_width: tokens::BAR_PANEL_START_CELL_WIDTH,
            recent_height: tokens::BAR_PANEL_RECENT_ROW_HEIGHT,
            recent_icon: tokens::BAR_PANEL_RECENT_ICON,
            recent_col_gap: tokens::BAR_PANEL_RECENT_COL_GAP,
            recent_row_gap: tokens::BAR_PANEL_RECENT_ROW_GAP,
            footer: tokens::BAR_PANEL_FOOTER_HEIGHT,
            start_footer: tokens::BAR_PANEL_FOOTER_ROW_HEIGHT,
            empty: tokens::BAR_PANEL_EMPTY_HEIGHT,
            title_text: tokens::BAR_PANEL_HEADER_TEXT,
            label_text: tokens::BAR_PANEL_TITLE_TEXT,
            detail_text: tokens::BAR_PANEL_BODY_TEXT,
            meta_text: tokens::BAR_PANEL_META_TEXT,
            section_text: tokens::BAR_PANEL_SECTION_TEXT,
            field_text: tokens::BAR_PANEL_FIELD_TEXT,
            empty_text: tokens::BAR_PANEL_BODY_TEXT,
            quote_query: true,
            centre_layout: CentreLayout::Combined,
            centre_width: tokens::BAR_CENTRE_WIDTH,
            notification_row: tokens::BAR_PANEL_NOTIFICATION_ROW_HEIGHT,
            notification_gap: tokens::BAR_CAL_GAP,
            notification_slack: tokens::BAR_PANEL_GAP,
            notification_row_padding: tokens::BAR_PANEL_GAP,
            notification_min_height: tokens::BAR_PANEL_NOTIFICATIONS_MIN_HEIGHT,
            notification_max_height: tokens::BAR_PANEL_NOTIFICATIONS_MAX_HEIGHT,
            notification_meta_line: false,
            notification_icon_plate: true,
            notification_icon: tokens::BAR_PANEL_NOTIFICATION_ICON,
            notification_icon_radius: tokens::BAR_PANEL_NOTIFICATION_RADIUS,
            notification_icon_glyph: tokens::BAR_JUMP_GLYPH,
            overflow_max_height: tokens::BAR_PANEL_OVERFLOW_MAX_HEIGHT,
            empty_note_stretched: false,
            clear_height: tokens::BAR_CENTRE_FOOTER,
            clear_width: 0.0,
            clear_border: 0.0,
            clear_border_color: tokens::TRANSPARENT,
            clear_radius: tokens::BAR_CENTRE_FOOTER / 2.0,
            clear_fill: ios_tokens::IOS_RAISED_FILL,
            clear_text: tokens::BAR_PANEL_TITLE_TEXT,
            clear_ink: tokens::TEXT_PRIMARY,
            clear_motion: false,
            footer_target: tokens::BAR_PANEL_FOOTER_TARGET,
            footer_gear: true,
            avatar_initial: true,
            avatar: tokens::BAR_PANEL_AVATAR,
            avatar_glyph: tokens::BAR_PANEL_AVATAR_GLYPH,
            avatar_fill: ios_tokens::IOS_RAISED_FILL,
            avatar_rim: tokens::BAR_ISLAND_RIM_WIDTH,
            avatar_rim_ink: tokens::BAR_GLASS_RIM,
            avatar_ink: tokens::TEXT_PRIMARY,
            avatar_glyph_ink: tokens::TEXT_SECONDARY,
            chip_label: "New",
            chip_h: tokens::BAR_CHIP_HEIGHT,
            chip_r: tokens::BAR_CHIP_RADIUS,
            chip_pad: tokens::BAR_PANEL_GAP,
            chip_text: tokens::BAR_PANEL_META_TEXT,
            chip_fill: accent.alpha(tokens::BAR_CHIP_FILL.a),
            chip_ink: accent,
            user_name_text: tokens::BAR_PANEL_TITLE_TEXT,
            media_title_text: tokens::BAR_PANEL_TITLE_TEXT,
            overflow_bar_plan: false,
            menu_surface: ios_tokens::IOS_GLASS_FALLBACK,
            disabled_alpha: tokens::BAR_DISABLED_ALPHA,
            panel_travel: tokens::BAR_PANEL_TRAVEL,
            enter_motion: tokens::BAR_PANEL_ENTER,
            exit_motion: tokens::BAR_PANEL_ENTER,
            grid_columns: tokens::BAR_PANEL_START_GRID_COLUMNS,
            fallback_4: tokens::PANEL_FALLBACK_4_WIDTH,
            fallback_3: tokens::PANEL_FALLBACK_3_WIDTH,
            recent_columns: tokens::BAR_PANEL_RECENT_COLUMNS,
            recent_rows_max: tokens::BAR_PANEL_RECENT_ROWS_MAX,
            start_plan: StartPlanKind::FillRoom,
            calendar: CalendarTokens {
                month_text: tokens::BAR_CAL_MONTH_TEXT,
                month_upper: false,
                weekday_text: tokens::BAR_CAL_WEEKDAY_TEXT,
                cell_text: tokens::BAR_CAL_DAY_TEXT,
                today_text: tokens::BAR_CAL_DAY_TEXT,
                selected_ring: tokens::BAR_CAL_SELECTED_RING,
                selected_ring_ink: tokens::TRANSPARENT,
                adjacent_ink: tokens::BAR_CAL_ADJACENT_INK,
                today_disc_fill: None,
                today_disc_ink: tokens::BAR_CAL_TODAY_INK,
                header: tokens::BAR_CAL_HEADER,
                weekday: tokens::BAR_CAL_WEEKDAY,
                weeks: tokens::BAR_CAL_WEEKS,
                cell_h: tokens::BAR_CAL_CELL_H,
                cell_r: tokens::BAR_CAL_TODAY / 2.0,
                today: tokens::BAR_CAL_TODAY,
                nav: tokens::BAR_CAL_NAV,
                nav_glyph: tokens::BAR_JUMP_GLYPH,
                event: tokens::BAR_CAL_EVENT,
                gap: tokens::BAR_CAL_GAP,
                week_row: tokens::BAR_PANEL_WEEK_HEIGHT,
                today_row: tokens::BAR_PANEL_TODAY_HEIGHT,
                week_gap: tokens::BAR_LABEL_GAP,
                week_radius: tokens::BAR_ISLAND_TILE_RADIUS,
                active_fill: ios_tokens::IOS_CARD_FILL,
                active_ink: None,
                day_text: tokens::BAR_PANEL_DAY_TEXT,
                today_fill: ios_tokens::IOS_RAISED_FILL,
                today_padding: tokens::BAR_PANEL_GAP + tokens::BAR_LABEL_GAP,
            },
            media: MediaTokens {
                card_h: tokens::BAR_QS_MEDIA_CARD,
                art: tokens::BAR_QS_MEDIA_ART,
                art_r: tokens::BAR_QS_MEDIA_ART_RADIUS,
                action: tokens::BAR_QS_MEDIA_ACTION,
                play: tokens::BAR_QS_MEDIA_PLAY,
                progress: tokens::BAR_QS_MEDIA_PROGRESS,
                padding: tokens::BAR_PANEL_PADDING,
                gap: tokens::BAR_PANEL_GAP,
                controls_gap: tokens::BAR_LABEL_GAP,
                info_gap: tokens::BAR_ISLAND_GAP,
                show_time: true,
                surface: ios_tokens::IOS_RAISED_FILL,
                art_glyph: tokens::BAR_QS_MEDIA_ART_GLYPH,
                action_glyph: tokens::BAR_QS_MEDIA_ACTION_GLYPH,
                play_glyph: tokens::BAR_QS_MEDIA_PLAY_GLYPH,
            },
            quick: QuickTokens {
                columns: tokens::BAR_QS_COLUMNS,
                grid_rows: tokens::QUICK_TILE_ROWS,
                tile_inner_gap: tokens::BAR_PANEL_GAP,
                tile_title_text: tokens::BAR_PANEL_TITLE_TEXT,
                tile_detail_text: tokens::BAR_PANEL_META_TEXT,
                tile_off_ink: tokens::TEXT_PRIMARY,
                tile_circle_on_fill: accent.alpha(tokens::BAR_CONTROL_CIRCLE_WASH_ALPHA),
                tile_h: tokens::BAR_QS_TILE_HEIGHT,
                tile_icon: tokens::BAR_QS_TILE_GLYPH,
                tile_icon_action: tokens::QUICK_TILE_ICON_ACTION,
                tile_chevron: tokens::QUICK_TILE_CHEVRON,
                tile_gap: tokens::BAR_PANEL_GAP,
                row_gap: tokens::BAR_PANEL_GAP,
                combine_battery_gear: false,
                detail_row: tokens::QUICK_DETAIL_ROW,
                detail_visible_rows: tokens::QUICK_DETAIL_VISIBLE_ROWS,
                detail_spring: tokens::QUICK_DETAIL_SPRING,
                status_row: tokens::BAR_QS_STATUS_ROW,
                time_text: tokens::BAR_DATE_TEXT,
                battery_charging_live_accent: true,
                slider_glyph: tokens::BAR_ISLAND_TRAY_GLYPH,
                status_glyph: tokens::BAR_ISLAND_TRAY_GLYPH,
                tile_radius: tokens::BAR_CONTROL_TILE_RADIUS,
                tile_padding: tokens::BAR_CONTROL_CIRCLE * 0.3,
                tile_glyph: tokens::BAR_CONTROL_CIRCLE_GLYPH,
                tile_circle: tokens::BAR_CONTROL_CIRCLE,
                tile_circle_wash_alpha: tokens::BAR_CONTROL_CIRCLE_WASH_ALPHA,
                tile_on_wash_alpha: tokens::BAR_CONTROL_ON_WASH_ALPHA,
                tile_on_fill: Some(accent.alpha(tokens::BAR_CONTROL_ON_WASH_ALPHA)),
                tile_on_ink: Some(accent),
                tile_off_fill: ios_tokens::IOS_RAISED_FILL,
                tile_border: 0.0,
                tile_border_color: tokens::TRANSPARENT,
                tile_disabled_fill: tokens::BAR_QS_DISABLED_FILL,
                tile_disabled_ink: tokens::BAR_QS_DISABLED_INK,
                tile_hover_on: ios_tokens::IOS_CARD_FILL,
                tile_hover_off: ios_tokens::IOS_CARD_FILL,
                tile_disable_unavailable: true,
                tile_detail_secondary: true,
                tile_wifi_state_glyph: false,
                slider_row: tokens::BAR_CONTROL_SLIDER_HEIGHT,
                slider_height: tokens::BAR_CONTROL_PILL_HEIGHT,
                slider_radius: tokens::BAR_CONTROL_PILL_RADIUS,
                slider_pad: tokens::BAR_CONTROL_PILL_PAD,
                slider_style: SliderStyle::Step,
                slider_fill: accent,
                slider_track: tokens::BAR_GLASS_RIM,
                slider_ink_on: tokens::PILL_INK,
                slider_ink_off: tokens::TEXT_PRIMARY,
                slider_step_target: tokens::BAR_CONTROL_STEP,
                slider_gap: tokens::BAR_ISLAND_GAP,
                slider_output: true,
                battery_row: tokens::BAR_QS_BATTERY_HEIGHT,
                power_row: 0.0,
                battery_fill: ios_tokens::IOS_RAISED_FILL,
                battery_radius: tokens::BAR_QS_TILE_RADIUS,
                battery_padding: tokens::BAR_PANEL_GAP + tokens::BAR_LABEL_GAP,
                battery_gap: tokens::BAR_PANEL_GAP,
                battery_icon: tokens::BAR_ISLAND_TRAY_GLYPH,
                battery_charging_ink: tokens::ACCENT_GREEN,
                battery_known_ink: tokens::TEXT_SECONDARY,
                battery_unavailable_icon_ink: tokens::BAR_QS_DISABLED_INK,
                battery_unavailable_text_ink: tokens::BAR_QS_DISABLED_INK,
                battery_text: tokens::BAR_PANEL_TITLE_TEXT,
                status_strip: true,
                status_strip_h: tokens::BAR_QS_STATUS_STRIP_HEIGHT,
                status_strip_radius: tokens::BAR_QS_STATUS_STRIP_RADIUS,
                status_strip_padding: tokens::BAR_QS_STATUS_STRIP_PADDING,
                status_strip_gap: tokens::BAR_QS_STATUS_STRIP_GAP,
                status_strip_icon_gap: tokens::BAR_QS_STATUS_ICON_GAP,
                status_strip_fill: ios_tokens::IOS_RAISED_FILL,
                status_strip_label_text: tokens::BAR_QS_STATUS_LABEL_TEXT,
                status_strip_value_text: tokens::BAR_QS_STATUS_VALUE_TEXT,
                status_strip_glyph: tokens::BAR_ISLAND_TRAY_GLYPH,
                status_strip_active_ink: accent,
                status_strip_known_ink: tokens::TEXT_SECONDARY,
                status_strip_unavailable_ink: tokens::BAR_QS_DISABLED_INK,
                card: None,
            },
            jump: MenuTokens::jump_ios(),
            bar_menu: MenuTokens::bar_ios(),
            preview: PreviewTokens::ios_with_accent(accent),
            power_menu: PowerMenuTokens::ios(),
            account_menu: AccountMenuTokens::ios(),
            device: DevicePageTokens::ios_with_accent(accent),
            tray_overflow: TrayOverflowTokens::ios(),
            search: SearchTokens::ios(),
        }
    }

    /// The Material panel chrome at the default accent: the Smooth neutral
    /// glass sheet, radius 28, 14 pt padding and 10 pt gaps.
    ///
    /// Every number is a named M3E token. The shell paints the shared glass
    /// recipe with the Smooth rim, two shadows and sheen.
    #[must_use]
    pub fn material() -> Self {
        Self::material_with_accent(tokens::MATERIAL_SECONDARY)
    }

    /// The Material panel chrome carrying the live accent.
    ///
    /// Solid accent roles (focus ring, sliders, active ink, charging glyph, text
    /// actions) take `accent` directly. Tonal container pairs (on tiles, today
    /// disc, active weekday, chips, island indicator) keep their measured dark
    /// tone and light ink while taking a custom accent's hue, so the default teal
    /// returns the authored values byte for byte.
    #[must_use]
    pub fn material_with_accent(accent: Color) -> Self {
        let container = tokens::accent_tone(
            accent,
            tokens::MATERIAL_SECONDARY,
            tokens::MATERIAL_PRIMARY_CONTAINER,
        );
        let on_container = tokens::accent_tone(
            accent,
            tokens::MATERIAL_SECONDARY,
            tokens::MATERIAL_ON_PRIMARY_CONTAINER,
        );
        Self {
            surface: tokens::M3E_PANEL_GLASS,
            rim: tokens::M3E_PANEL_GLASS_RIM_WIDTH,
            shadow: true,
            style: PanelStyle::Glass,
            rim_style: RimStyle::BorderGradient,
            body_top: tokens::M3E_PANEL_GLASS_TOP,
            body_bottom: tokens::M3E_PANEL_GLASS_BOTTOM,
            rim_top: tokens::M3E_PANEL_GLASS_RIM_TOP,
            rim_bottom: tokens::M3E_PANEL_GLASS_RIM_BOTTOM,
            drop_shadow: tokens::M3E_PANEL_GLASS_SHADOW_SOFT,
            crown: false,
            grain: false,
            focus_ring_color: Some(accent),
            panel_motion: PanelMotionKind::Rise,
            state_hover: tokens::state_layer(
                tokens::M3E_QS_DETAIL_CONTAINER,
                tokens::M3E_QS_DETAIL_TEXT,
                tokens::MATERIAL_STATE_HOVER,
            ),
            state_focus: tokens::state_layer(
                tokens::M3E_QS_DETAIL_CONTAINER,
                tokens::M3E_QS_DETAIL_TEXT,
                tokens::MATERIAL_STATE_FOCUS,
            ),
            state_press: tokens::state_layer(
                tokens::M3E_QS_DETAIL_CONTAINER,
                tokens::M3E_QS_DETAIL_TEXT,
                tokens::MATERIAL_STATE_PRESSED,
            ),
            radius: tokens::M3E_SHAPE_XL,
            padding: tokens::M3E_PANEL_PADDING,
            gap: tokens::M3E_PANEL_GAP,
            header: tokens::M3E_HEADER_HEIGHT,
            start_header: tokens::M3E_HEADER_HEIGHT,
            start_header_stacked: true,
            header_gap: tokens::M3E_HEADER_GAP,
            back_width: tokens::M3E_BACK_TARGET,
            back_height: tokens::M3E_BACK_TARGET,
            start_title_text: tokens::M3E_TITLE_MEDIUM,
            search_title_text: tokens::M3E_TITLE_MEDIUM,
            overflow_title_text: tokens::M3E_TITLE_MEDIUM,
            start_title: "Start",
            all_apps_title: "All apps",
            search_title: "Search",
            more_apps_title: "More apps",
            pinned_title: "Pinned",
            recommended_title: "Recommended",
            notifications_title: "Notifications",
            clear_label: "Clear all",
            search_empty_note: "Every open app",
            notification_header: tokens::M3E_SECTION_HEIGHT,
            notification_header_text: tokens::M3E_LABEL_MEDIUM,
            notification_title_text: tokens::M3E_LABEL_LARGE,
            notification_section_gap: tokens::M3E_TITLE_GAP,
            clear_gap: tokens::M3E_TITLE_GAP,
            section: tokens::M3E_SECTION_HEIGHT,
            more_height: tokens::M3E_SECTION_HEIGHT,
            row: tokens::M3E_ROW_HEIGHT,
            row_radius: tokens::M3E_ROW_RADIUS,
            row_icon: tokens::M3E_ICON,
            row_padding: 0.0,
            row_label_text: tokens::M3E_LABEL_LARGE,
            row_detail_text: tokens::M3E_LABEL_MEDIUM,
            row_dedup_detail: true,
            list_gap: 0.0,
            search_row: tokens::M3E_ROW_HEIGHT,
            field: tokens::M3E_FIELD_HEIGHT,
            field_radius: tokens::M3E_SHAPE_MD,
            field_fill: tokens::MATERIAL_SURFACE_CONTAINER_HIGH,
            field_icon: tokens::M3E_ICON,
            field_gap: tokens::BAR_PANEL_GAP,
            menu_radius: tokens::M3E_MENU_RADIUS,
            menu_width: tokens::M3E_MENU_WIDTH,
            menu_item: tokens::M3E_MENU_ITEM_H,
            tile: tokens::M3E_CONTROL_TILE_H,
            slider: true,
            focus_ring: tokens::M3E_FOCUS_RING,
            start_width: tokens::M3E_START_WIDTH,
            start_max_height: tokens::M3E_START_MAX_HEIGHT,
            start_min_height: tokens::M3E_START_MIN_HEIGHT,
            search_width: tokens::M3E_PANEL_WIDTH,
            search_height: tokens::M3E_SEARCH_MAX_HEIGHT,
            search_min_height: tokens::BAR_PANEL_SEARCH_MIN_HEIGHT,
            control_width: tokens::M3E_PANEL_WIDTH,
            control_height: tokens::M3E_QS_HEIGHT,
            notifications_width: tokens::M3E_PANEL_WIDTH,
            calendar_width: tokens::M3E_PANEL_WIDTH,
            calendar_height: tokens::M3E_CALENDAR_PANEL_HEIGHT,
            overflow_width: tokens::M3E_PANEL_WIDTH,
            grid_cell: tokens::M3E_GRID_CELL,
            grid_cell_width: tokens::M3E_START_GRID_COL_WIDTH,
            grid_icon: tokens::M3E_GRID_ICON,
            grid_gap: tokens::M3E_GRID_GAP,
            grid_text: tokens::M3E_GRID_LABEL,
            grid_text_width: tokens::M3E_START_GRID_COL_WIDTH,
            recent_height: tokens::M3E_ROW_HEIGHT,
            recent_icon: tokens::M3E_ICON,
            recent_col_gap: tokens::M3E_PANEL_GAP,
            recent_row_gap: 0.0,
            footer: tokens::M3E_POWER_ROW,
            start_footer: tokens::M3E_FOOTER_HEIGHT,
            empty: tokens::M3E_ROW_HEIGHT,
            title_text: tokens::M3E_TITLE_MEDIUM,
            label_text: tokens::M3E_LABEL_LARGE,
            detail_text: tokens::M3E_LABEL_MEDIUM,
            meta_text: tokens::M3E_LABEL_MEDIUM,
            section_text: tokens::M3E_LABEL_MEDIUM,
            field_text: tokens::M3E_BODY_LARGE,
            empty_text: tokens::M3E_LABEL_LARGE,
            quote_query: true,
            centre_layout: CentreLayout::Combined,
            centre_width: tokens::M3E_PANEL_WIDTH,
            notification_row: tokens::M3E_NOTIFICATION_ROW,
            notification_gap: tokens::M3E_NOTIFICATION_GAP,
            notification_slack: 0.0,
            notification_row_padding: 0.0,
            notification_min_height: 0.0,
            notification_max_height: tokens::M3E_NOTIFICATIONS_MAX_HEIGHT,
            notification_meta_line: true,
            notification_icon_plate: false,
            notification_icon: tokens::M3E_ICON,
            notification_icon_radius: 0.0,
            notification_icon_glyph: tokens::M3E_ICON,
            overflow_max_height: tokens::M3E_OVERFLOW_MAX_HEIGHT,
            empty_note_stretched: true,
            clear_height: tokens::M3E_CLEAR_ALL_H,
            clear_width: 0.0,
            clear_border: 0.0,
            clear_border_color: tokens::TRANSPARENT,
            clear_radius: tokens::M3E_ROW_RADIUS,
            clear_fill: tokens::TRANSPARENT,
            clear_text: tokens::M3E_LABEL_LARGE,
            clear_ink: accent,
            clear_motion: true,
            footer_target: tokens::M3E_FOOTER_TARGET,
            footer_gear: true,
            avatar_initial: true,
            avatar: tokens::M3E_AVATAR,
            avatar_glyph: tokens::M3E_ICON,
            avatar_fill: tokens::MATERIAL_SURFACE_CONTAINER_HIGH,
            avatar_rim: 0.0,
            avatar_rim_ink: tokens::TRANSPARENT,
            avatar_ink: tokens::MATERIAL_TEXT,
            avatar_glyph_ink: tokens::MATERIAL_ON_SURFACE_VARIANT,
            chip_label: "New",
            chip_h: tokens::M3E_CHIP_HEIGHT,
            chip_r: tokens::M3E_CHIP_RADIUS,
            chip_pad: tokens::M3E_CHIP_PAD,
            chip_text: tokens::M3E_LABEL_MEDIUM,
            chip_fill: container,
            chip_ink: on_container,
            user_name_text: tokens::M3E_LABEL_LARGE,
            media_title_text: tokens::M3E_LABEL_LARGE,
            overflow_bar_plan: false,
            menu_surface: tokens::MATERIAL_MENU_SURFACE,
            disabled_alpha: tokens::MATERIAL_STATE_DISABLED,
            panel_travel: tokens::M3E_PANEL_TRAVEL,
            enter_motion: tokens::M3E_PANEL_ENTER,
            exit_motion: tokens::M3E_PANEL_EXIT,
            grid_columns: tokens::M3E_START_GRID_COLUMNS,
            fallback_4: tokens::PANEL_FALLBACK_4_WIDTH,
            fallback_3: tokens::PANEL_FALLBACK_3_WIDTH,
            recent_columns: tokens::M3E_RECENT_COLUMNS,
            recent_rows_max: tokens::M3E_RECENT_ROWS_MAX,
            start_plan: StartPlanKind::FillRoom,
            calendar: CalendarTokens {
                month_text: tokens::M3E_TITLE_MEDIUM,
                month_upper: false,
                weekday_text: tokens::M3E_LABEL_MEDIUM,
                cell_text: tokens::M3E_LABEL_MEDIUM,
                today_text: tokens::M3E_LABEL_MEDIUM,
                selected_ring: tokens::M3E_FOCUS_RING,
                selected_ring_ink: tokens::TRANSPARENT,
                adjacent_ink: tokens::BAR_CAL_ADJACENT_INK,
                today_disc_fill: Some(container),
                today_disc_ink: on_container,
                header: tokens::M3E_CAL_HEADER,
                weekday: tokens::M3E_CAL_WEEKDAY,
                weeks: tokens::M3E_CAL_WEEKS,
                cell_h: tokens::M3E_CAL_CELL_H,
                cell_r: tokens::M3E_CAL_TODAY / 2.0,
                today: tokens::M3E_CAL_TODAY,
                nav: tokens::M3E_CAL_NAV,
                nav_glyph: tokens::M3E_ICON,
                event: tokens::M3E_CAL_EVENT,
                gap: tokens::M3E_TITLE_GAP,
                week_row: tokens::M3E_WEEK_ROW,
                today_row: tokens::M3E_DAY_NUMBER,
                week_gap: tokens::M3E_NAV_GAP,
                week_radius: tokens::M3E_WEEK_ROW / 2.0,
                active_fill: container,
                active_ink: Some(on_container),
                day_text: tokens::M3E_HEADLINE_SMALL,
                today_fill: tokens::TRANSPARENT,
                today_padding: tokens::M3E_PANEL_GAP,
            },
            media: MediaTokens {
                card_h: tokens::M3E_QS_MEDIA_H,
                art: tokens::M3E_QS_MEDIA_ART,
                art_r: tokens::M3E_QS_MEDIA_ART_R,
                action: tokens::M3E_QS_MEDIA_TARGET,
                play: tokens::M3E_QS_MEDIA_TARGET,
                progress: tokens::M3E_QS_MEDIA_PROGRESS,
                padding: tokens::M3E_CONTROL_TILE_PAD,
                gap: tokens::M3E_TITLE_GAP,
                controls_gap: 0.0,
                info_gap: tokens::M3E_ROW_GAP,
                show_time: false,
                surface: tokens::MATERIAL_SURFACE_CONTAINER_HIGH,
                art_glyph: tokens::M3E_ICON,
                action_glyph: tokens::M3E_ICON,
                play_glyph: tokens::M3E_ICON,
            },
            quick: QuickTokens {
                columns: tokens::M3E_QS_COLUMNS,
                grid_rows: tokens::QUICK_TILE_ROWS,
                tile_inner_gap: tokens::BAR_LABEL_GAP,
                tile_title_text: tokens::M3E_LABEL_MEDIUM,
                tile_detail_text: tokens::M3E_LABEL_MEDIUM,
                tile_off_ink: tokens::MATERIAL_TEXT,
                tile_circle_on_fill: tokens::TRANSPARENT,
                tile_h: tokens::M3E_CONTROL_TILE_H,
                tile_icon: tokens::M3E_QS_TILE_ICON,
                tile_icon_action: tokens::QUICK_TILE_ICON_ACTION,
                tile_chevron: tokens::QUICK_TILE_CHEVRON,
                tile_gap: tokens::M3E_QS_TILE_GAP,
                row_gap: tokens::M3E_PANEL_GAP,
                combine_battery_gear: true,
                detail_row: tokens::QUICK_DETAIL_ROW,
                detail_visible_rows: tokens::QUICK_DETAIL_VISIBLE_ROWS,
                detail_spring: tokens::QUICK_DETAIL_SPRING,
                status_row: 0.0,
                time_text: tokens::M3E_LABEL_MEDIUM,
                battery_charging_live_accent: false,
                slider_glyph: tokens::M3E_ICON,
                status_glyph: tokens::M3E_ICON,
                tile_radius: tokens::M3E_SHAPE_MD,
                tile_padding: tokens::M3E_CONTROL_TILE_PAD,
                tile_glyph: tokens::M3E_ICON,
                tile_circle: 0.0,
                tile_circle_wash_alpha: 0.0,
                tile_on_wash_alpha: 0.0,
                tile_on_fill: Some(container),
                tile_on_ink: Some(on_container),
                tile_off_fill: tokens::MATERIAL_SURFACE_CONTAINER_HIGH,
                tile_border: 0.0,
                tile_border_color: tokens::TRANSPARENT,
                tile_disabled_fill: tokens::state_layer(
                    tokens::MATERIAL_SURFACE_CONTAINER_LOW,
                    tokens::MATERIAL_TEXT,
                    tokens::MATERIAL_STATE_DISABLED_CONTAINER,
                ),
                tile_disabled_ink: tokens::state_layer(
                    tokens::MATERIAL_SURFACE_CONTAINER,
                    tokens::MATERIAL_TEXT,
                    tokens::MATERIAL_STATE_DISABLED,
                ),
                tile_hover_on: tokens::state_layer(
                    container,
                    on_container,
                    tokens::MATERIAL_STATE_HOVER,
                ),
                tile_hover_off: tokens::state_layer(
                    tokens::MATERIAL_SURFACE_CONTAINER_HIGH,
                    tokens::MATERIAL_TEXT,
                    tokens::MATERIAL_STATE_HOVER,
                ),
                tile_disable_unavailable: true,
                tile_detail_secondary: false,
                tile_wifi_state_glyph: true,
                slider_row: tokens::M3E_SLIDER_ROW,
                slider_height: tokens::M3E_CONTROL_SLIDER_H,
                slider_radius: tokens::M3E_CONTROL_SLIDER_RADIUS,
                slider_pad: tokens::M3E_CONTROL_SLIDER_PAD,
                slider_style: SliderStyle::Drag,
                slider_fill: accent,
                slider_track: tokens::MATERIAL_TRACK,
                slider_ink_on: tokens::MATERIAL_ON_PRIMARY,
                slider_ink_off: tokens::MATERIAL_TEXT,
                slider_step_target: 0.0,
                slider_gap: tokens::M3E_QS_SLIDER_GAP,
                slider_output: false,
                battery_row: tokens::M3E_BATTERY_ROW,
                power_row: tokens::M3E_POWER_ROW,
                battery_fill: tokens::TRANSPARENT,
                battery_radius: 0.0,
                battery_padding: 0.0,
                battery_gap: tokens::M3E_PANEL_GAP,
                battery_icon: tokens::M3E_ICON,
                battery_charging_ink: accent,
                battery_known_ink: tokens::MATERIAL_TEXT_SECONDARY,
                battery_unavailable_icon_ink: tokens::state_layer(
                    tokens::MATERIAL_SURFACE_CONTAINER,
                    tokens::MATERIAL_TEXT,
                    tokens::MATERIAL_STATE_DISABLED,
                ),
                battery_unavailable_text_ink: tokens::state_layer(
                    tokens::MATERIAL_SURFACE_CONTAINER,
                    tokens::MATERIAL_TEXT,
                    tokens::MATERIAL_STATE_DISABLED,
                ),
                battery_text: tokens::M3E_LABEL_LARGE,
                status_strip: true,
                status_strip_h: tokens::M3E_QS_STATUS_STRIP_H,
                status_strip_radius: tokens::M3E_QS_STATUS_STRIP_RADIUS,
                status_strip_padding: tokens::M3E_QS_STATUS_STRIP_PADDING,
                status_strip_gap: tokens::M3E_QS_STATUS_GAP,
                status_strip_icon_gap: tokens::M3E_QS_STATUS_ICON_GAP,
                status_strip_fill: tokens::TRANSPARENT,
                status_strip_label_text: tokens::M3E_QS_STATUS_LABEL_TEXT,
                status_strip_value_text: tokens::M3E_QS_STATUS_VALUE_TEXT,
                status_strip_glyph: tokens::M3E_QS_STATUS_GLYPH,
                status_strip_active_ink: accent,
                status_strip_known_ink: tokens::MATERIAL_TEXT_SECONDARY,
                status_strip_unavailable_ink: tokens::state_layer(
                    tokens::MATERIAL_SURFACE_CONTAINER,
                    tokens::MATERIAL_TEXT,
                    tokens::MATERIAL_STATE_DISABLED,
                ),
                card: Some(ControlCardTokens::material_with_accent(accent)),
            },
            jump: MenuTokens::jump_material(),
            bar_menu: MenuTokens::bar_material(),
            preview: PreviewTokens::material_with_accent(accent),
            power_menu: PowerMenuTokens::material(),
            account_menu: AccountMenuTokens::material(),
            device: DevicePageTokens::material_with_accent(accent),
            tray_overflow: TrayOverflowTokens::material(),
            search: SearchTokens::material_with_accent(accent),
        }
    }

    /// The Nothing hairline panel at the default accent: opaque near-black,
    /// 1 pt hairline and 24 pt corners.
    ///
    /// Every value comes from the Nothing tokens: Hairline style, a solid
    /// hairline rim, zero travel fade motion, white focus ring, 6 x 76 grid
    /// and the 2 x 48 recommended list.
    #[must_use]
    pub fn nothing() -> Self {
        Self::nothing_with_accent(tokens::NOTHING_ACCENT)
    }

    /// The Nothing hairline panel carrying the live accent.
    ///
    /// The accent fills the chip, today disc, active weekday and slider; the
    /// ink on those accent fills is chosen by contrast so a pale custom accent
    /// flips to the dark body ink. Surfaces, hairlines and the focus ring stay
    /// monochrome.
    #[must_use]
    pub fn nothing_with_accent(accent: Color) -> Self {
        let on_accent = tokens::accent_ink(accent, tokens::NOTHING_BODY, tokens::NOTHING_TEXT);
        Self {
            surface: tokens::NOTHING_BODY,
            rim: tokens::NOTHING_HAIRLINE_WIDTH,
            shadow: false,
            style: PanelStyle::Hairline,
            rim_style: RimStyle::Solid,
            body_top: tokens::NOTHING_BODY_TOP,
            body_bottom: tokens::NOTHING_BODY_BOTTOM,
            rim_top: tokens::NOTHING_HAIRLINE,
            rim_bottom: tokens::NOTHING_HAIRLINE,
            drop_shadow: tokens::BAR_DROP_SHADOW,
            crown: false,
            grain: false,
            focus_ring_color: Some(tokens::NOTHING_TEXT),
            panel_motion: PanelMotionKind::Fade,
            state_hover: tokens::NOTHING_HOVER,
            state_focus: tokens::NOTHING_HOVER,
            state_press: tokens::NOTHING_PRESS,
            radius: tokens::NOTHING_RADIUS_PANEL,
            padding: tokens::NOTHING_PANEL_PADDING,
            gap: tokens::NOTHING_PANEL_GAP,
            header: tokens::NOTHING_HEADER_HEIGHT,
            start_header: tokens::NOTHING_START_HEADER_H,
            start_header_stacked: false,
            header_gap: 0.0,
            back_width: tokens::BAR_PANEL_BACK_WIDTH,
            back_height: tokens::BAR_PANEL_BACK_HEIGHT,
            start_title_text: tokens::NOTHING_SANS_TITLE,
            search_title_text: tokens::NOTHING_SANS_TITLE,
            overflow_title_text: tokens::NOTHING_SANS_TITLE,
            start_title: "START",
            all_apps_title: "ALL APPS",
            search_title: "SEARCH",
            more_apps_title: "MORE APPS",
            pinned_title: "PINNED",
            recommended_title: "RECOMMENDED",
            notifications_title: "NOTIFICATIONS",
            clear_label: "CLEAR ALL",
            search_empty_note: "Every open app",
            notification_header: tokens::NOTHING_NOTIF_SECTION,
            notification_header_text: tokens::NOTHING_LABEL_TEXT,
            notification_title_text: tokens::NOTHING_STRONG_TITLE_TEXT,
            notification_section_gap: tokens::NOTHING_PANEL_GAP,
            clear_gap: tokens::NOTHING_PANEL_GAP,
            section: tokens::NOTHING_SECTION,
            more_height: tokens::NOTHING_SECTION,
            row: tokens::NOTHING_ROW_HEIGHT,
            row_radius: tokens::NOTHING_ROW_RADIUS,
            row_icon: tokens::NOTHING_ROW_ICON,
            row_padding: tokens::NOTHING_ROW_PADDING,
            row_label_text: tokens::NOTHING_SANS_BODY,
            row_detail_text: tokens::NOTHING_LABEL_TEXT,
            row_dedup_detail: false,
            list_gap: tokens::NOTHING_PANEL_GAP,
            search_row: tokens::NOTHING_ROW_HEIGHT,
            field: tokens::NOTHING_FIELD_H,
            field_radius: tokens::NOTHING_FIELD_H / 2.0,
            field_fill: tokens::NOTHING_GLASS_RAISED,
            field_icon: tokens::NOTHING_FIELD_ICON,
            field_gap: tokens::NOTHING_PANEL_GAP,
            menu_radius: tokens::NOTHING_RADIUS_PANEL,
            menu_width: tokens::NOTHING_JUMP_WIDTH,
            menu_item: tokens::NOTHING_MENU_ITEM,
            tile: tokens::NOTHING_QS_TILE_H,
            slider: true,
            focus_ring: tokens::NOTHING_FOCUS_RING,
            start_width: tokens::NOTHING_START_WIDTH,
            start_max_height: tokens::NOTHING_START_MAX_HEIGHT,
            start_min_height: tokens::NOTHING_START_MIN_HEIGHT,
            search_width: tokens::NOTHING_SEARCH_WIDTH,
            search_height: tokens::NOTHING_PANEL_ROOM_MAX,
            search_min_height: tokens::NOTHING_SEARCH_MIN_HEIGHT,
            control_width: tokens::NOTHING_QS_WIDTH,
            control_height: tokens::NOTHING_QS_H,
            notifications_width: tokens::NOTHING_CENTRE_WIDTH,
            calendar_width: tokens::NOTHING_CENTRE_WIDTH,
            calendar_height: tokens::NOTHING_CAL_BLOCK,
            overflow_width: tokens::NOTHING_OVERFLOW_WIDTH,
            grid_cell: tokens::NOTHING_GRID_CELL_H,
            grid_cell_width: tokens::NOTHING_GRID_COL_WIDTH,
            grid_icon: tokens::NOTHING_GRID_ICON,
            grid_gap: tokens::NOTHING_GRID_GAP,
            grid_text: tokens::NOTHING_LABEL_TEXT,
            grid_text_width: tokens::NOTHING_GRID_COL_WIDTH,
            recent_height: tokens::NOTHING_RECENT_H,
            recent_icon: tokens::NOTHING_RECENT_ICON,
            recent_col_gap: tokens::NOTHING_PANEL_GAP,
            recent_row_gap: tokens::BAR_LABEL_GAP,
            footer: tokens::NOTHING_FOOTER_H,
            start_footer: tokens::NOTHING_FOOTER_H,
            empty: tokens::NOTHING_ROW_HEIGHT + tokens::NOTHING_PANEL_GAP * 0.5,
            title_text: tokens::NOTHING_SANS_TITLE,
            label_text: tokens::NOTHING_SANS_BODY,
            detail_text: tokens::NOTHING_LABEL_TEXT,
            meta_text: tokens::NOTHING_LABEL_TEXT,
            section_text: tokens::NOTHING_LABEL_TEXT,
            field_text: tokens::NOTHING_SANS_BODY,
            empty_text: tokens::NOTHING_SANS_BODY,
            quote_query: true,
            centre_layout: CentreLayout::Combined,
            centre_width: tokens::NOTHING_CENTRE_WIDTH,
            notification_row: tokens::NOTHING_NOTIF_ROW,
            notification_gap: tokens::NOTHING_NOTIF_GAP,
            notification_slack: 0.0,
            notification_row_padding: tokens::NOTHING_ROW_PADDING,
            notification_min_height: 0.0,
            notification_max_height: tokens::NOTHING_NOTIF_MAX_HEIGHT,
            notification_meta_line: false,
            notification_icon_plate: true,
            notification_icon: tokens::BAR_PANEL_NOTIFICATION_ICON,
            notification_icon_radius: tokens::BAR_PANEL_NOTIFICATION_RADIUS,
            notification_icon_glyph: tokens::BAR_JUMP_GLYPH,
            overflow_max_height: tokens::NOTHING_OVERFLOW_MAX_HEIGHT,
            empty_note_stretched: false,
            clear_height: tokens::NOTHING_CLEAR_H,
            clear_width: tokens::NOTHING_CLEAR_W,
            clear_border: tokens::NOTHING_HAIRLINE_WIDTH,
            clear_border_color: tokens::NOTHING_HAIRLINE,
            clear_radius: tokens::NOTHING_CLEAR_H / 2.0,
            clear_fill: tokens::TRANSPARENT,
            clear_text: tokens::NOTHING_LABEL_TEXT,
            clear_ink: tokens::NOTHING_TEXT,
            clear_motion: true,
            footer_target: tokens::NOTHING_FOOTER_TARGET,
            footer_gear: true,
            avatar_initial: true,
            avatar: tokens::BAR_PANEL_AVATAR,
            avatar_glyph: tokens::BAR_PANEL_AVATAR_GLYPH,
            avatar_fill: tokens::NOTHING_RAISED,
            avatar_rim: tokens::BAR_ISLAND_RIM_WIDTH,
            avatar_rim_ink: tokens::NOTHING_HAIRLINE,
            avatar_ink: tokens::NOTHING_TEXT,
            avatar_glyph_ink: tokens::NOTHING_TEXT_SECONDARY,
            chip_label: "NEW",
            chip_h: tokens::NOTHING_CHIP_H,
            chip_r: tokens::NOTHING_CHIP_R,
            chip_pad: tokens::NOTHING_PANEL_GAP,
            chip_text: tokens::NOTHING_CHIP_TEXT,
            chip_fill: accent,
            chip_ink: on_accent,
            user_name_text: tokens::NOTHING_NAME_TEXT,
            media_title_text: tokens::NOTHING_STRONG_TITLE_TEXT,
            overflow_bar_plan: true,
            menu_surface: tokens::NOTHING_BODY,
            disabled_alpha: 0.32,
            panel_travel: 0.0,
            enter_motion: tokens::NOTHING_FADE,
            exit_motion: tokens::NOTHING_FADE,
            grid_columns: tokens::NOTHING_START_GRID_COLUMNS,
            fallback_4: tokens::PANEL_FALLBACK_4_WIDTH,
            fallback_3: tokens::PANEL_FALLBACK_3_WIDTH,
            recent_columns: tokens::NOTHING_RECENT_COLUMNS,
            recent_rows_max: tokens::NOTHING_RECENT_ROWS_MAX,
            start_plan: StartPlanKind::FillRoom,
            calendar: CalendarTokens {
                month_text: tokens::NOTHING_SANS_TITLE,
                month_upper: true,
                weekday_text: tokens::NOTHING_CAPTION_TEXT,
                cell_text: tokens::NOTHING_SANS_BODY,
                today_text: tokens::NOTHING_LABEL_TEXT,
                selected_ring: tokens::BAR_CAL_SELECTED_RING,
                selected_ring_ink: tokens::NOTHING_TEXT,
                adjacent_ink: tokens::NOTHING_ADJACENT_INK,
                today_disc_fill: Some(accent),
                today_disc_ink: on_accent,
                header: tokens::NOTHING_CAL_HEADER,
                weekday: tokens::NOTHING_CAL_WEEKDAY,
                weeks: tokens::NOTHING_CAL_WEEKS,
                cell_h: tokens::NOTHING_CAL_CELL_H,
                cell_r: tokens::NOTHING_CAL_TODAY / 2.0,
                today: tokens::NOTHING_CAL_TODAY,
                nav: tokens::NOTHING_CAL_NAV,
                nav_glyph: tokens::BAR_JUMP_GLYPH,
                event: tokens::NOTHING_CAL_EVENT,
                gap: tokens::NOTHING_CAL_BLOCK_GAP,
                week_row: tokens::NOTHING_CAL_WEEKDAY,
                today_row: tokens::NOTHING_CAL_TODAY,
                week_gap: tokens::BAR_LABEL_GAP,
                week_radius: tokens::NOTHING_CAL_TODAY / 2.0,
                active_fill: accent,
                active_ink: Some(on_accent),
                day_text: tokens::NOTHING_SANS_BODY,
                today_fill: tokens::NOTHING_RAISED,
                today_padding: tokens::NOTHING_PANEL_GAP,
            },
            media: MediaTokens {
                card_h: tokens::NOTHING_QS_MEDIA_H,
                art: tokens::NOTHING_QS_MEDIA_ART,
                art_r: tokens::NOTHING_QS_MEDIA_ART_R,
                action: tokens::NOTHING_QS_MEDIA_TARGET,
                play: tokens::NOTHING_QS_MEDIA_TARGET,
                progress: tokens::NOTHING_QS_MEDIA_PROGRESS,
                padding: tokens::NOTHING_PANEL_PADDING,
                gap: tokens::NOTHING_PANEL_GAP,
                controls_gap: tokens::BAR_LABEL_GAP,
                info_gap: tokens::BAR_ISLAND_GAP,
                show_time: true,
                surface: tokens::NOTHING_RAISED,
                art_glyph: tokens::NOTHING_QS_TOGGLE_GLYPH,
                action_glyph: tokens::NOTHING_QS_TOGGLE_GLYPH,
                play_glyph: tokens::NOTHING_QS_TOGGLE_GLYPH,
            },
            quick: QuickTokens {
                columns: tokens::QUICK_TILE_COLUMNS,
                grid_rows: tokens::QUICK_TILE_ROWS,
                tile_inner_gap: tokens::NOTHING_PANEL_GAP,
                tile_title_text: tokens::NOTHING_SANS_BODY,
                tile_detail_text: tokens::NOTHING_LABEL_TEXT,
                tile_off_ink: tokens::NOTHING_TEXT_SECONDARY,
                tile_circle_on_fill: tokens::TRANSPARENT,
                tile_h: tokens::NOTHING_QS_TILE_H,
                tile_icon: tokens::NOTHING_QS_TOGGLE_GLYPH,
                tile_icon_action: tokens::QUICK_TILE_ICON_ACTION,
                tile_chevron: tokens::QUICK_TILE_CHEVRON,
                tile_gap: tokens::NOTHING_QS_GAP,
                row_gap: tokens::NOTHING_QS_GAP,
                combine_battery_gear: false,
                detail_row: tokens::QUICK_DETAIL_ROW,
                detail_visible_rows: tokens::QUICK_DETAIL_VISIBLE_ROWS,
                detail_spring: tokens::QUICK_DETAIL_SPRING,
                status_row: tokens::NOTHING_QS_STATUS_H,
                time_text: tokens::NOTHING_LABEL_TEXT,
                battery_charging_live_accent: false,
                slider_glyph: tokens::NOTHING_QS_TOGGLE_GLYPH,
                status_glyph: tokens::NOTHING_QS_TOGGLE_GLYPH,
                tile_radius: tokens::NOTHING_RADIUS_TILE,
                tile_padding: tokens::NOTHING_QS_TILE_PADDING,
                tile_glyph: tokens::NOTHING_QS_TOGGLE_GLYPH,
                tile_circle: 0.0,
                tile_circle_wash_alpha: 0.0,
                tile_on_wash_alpha: 0.0,
                tile_on_fill: Some(tokens::NOTHING_RAISED),
                tile_on_ink: Some(tokens::NOTHING_TEXT),
                tile_off_fill: tokens::NOTHING_RAISED,
                tile_border: tokens::NOTHING_HAIRLINE_WIDTH,
                tile_border_color: tokens::NOTHING_HAIRLINE,
                tile_disabled_fill: tokens::NOTHING_RAISED,
                tile_disabled_ink: tokens::NOTHING_TEXT_FAINT,
                tile_hover_on: tokens::NOTHING_HOVER,
                tile_hover_off: tokens::NOTHING_HOVER,
                tile_disable_unavailable: true,
                tile_detail_secondary: true,
                tile_wifi_state_glyph: false,
                slider_row: tokens::NOTHING_QS_SLIDER_H,
                slider_height: tokens::NOTHING_QS_SLIDER_H,
                slider_radius: tokens::NOTHING_QS_SLIDER_RADIUS,
                slider_pad: tokens::NOTHING_QS_SLIDER_PAD,
                slider_style: SliderStyle::Drag,
                slider_fill: tokens::NOTHING_TEXT,
                slider_track: tokens::NOTHING_TRACK,
                slider_ink_on: tokens::NOTHING_BODY,
                slider_ink_off: tokens::NOTHING_TEXT,
                slider_step_target: 0.0,
                slider_gap: tokens::NOTHING_QS_SLIDER_GAP,
                slider_output: true,
                battery_row: tokens::NOTHING_QS_BATTERY_H,
                power_row: 0.0,
                battery_fill: tokens::TRANSPARENT,
                battery_radius: tokens::NOTHING_RADIUS_TILE,
                battery_padding: 0.0,
                battery_gap: tokens::NOTHING_PANEL_GAP,
                battery_icon: tokens::NOTHING_TRAY_GLYPH,
                battery_charging_ink: tokens::NOTHING_TEXT,
                battery_known_ink: tokens::NOTHING_TEXT,
                battery_unavailable_icon_ink: tokens::NOTHING_TEXT_FAINT,
                battery_unavailable_text_ink: tokens::NOTHING_TEXT_FAINT,
                battery_text: tokens::NOTHING_LABEL_TEXT,
                status_strip: true,
                status_strip_h: tokens::NOTHING_QS_STATUS_STRIP_H,
                status_strip_radius: tokens::NOTHING_QS_STATUS_STRIP_RADIUS,
                status_strip_padding: tokens::NOTHING_QS_STATUS_STRIP_PADDING,
                status_strip_gap: tokens::NOTHING_QS_STATUS_GAP,
                status_strip_icon_gap: tokens::NOTHING_QS_STATUS_ICON_GAP,
                status_strip_fill: tokens::TRANSPARENT,
                status_strip_label_text: tokens::NOTHING_QS_STATUS_LABEL_TEXT,
                status_strip_value_text: tokens::NOTHING_QS_STATUS_VALUE_TEXT,
                status_strip_glyph: tokens::NOTHING_TRAY_GLYPH,
                status_strip_active_ink: tokens::NOTHING_TEXT,
                status_strip_known_ink: tokens::NOTHING_TEXT,
                status_strip_unavailable_ink: tokens::NOTHING_TEXT_FAINT,
                card: None,
            },
            jump: MenuTokens::jump_nothing(),
            bar_menu: MenuTokens::bar_nothing(),
            preview: PreviewTokens::nothing_with_accent(accent),
            power_menu: PowerMenuTokens::nothing(),
            account_menu: AccountMenuTokens::nothing(),
            device: DevicePageTokens::nothing_with_accent(accent),
            tray_overflow: TrayOverflowTokens::nothing(),
            search: SearchTokens::nothing(),
        }
    }

    /// The Haze sheet panel: opaque gradient, gradient rim, crown, grain and
    /// contact shadow, with the 560 pt Start, 380 pt control centre and the
    /// shared sheet rows.
    ///
    /// `accent` is the live Haze accent; it paints the focus ring, sliders,
    /// charging glyph, status strip, today disc and rail selection. Selected
    /// washes (chips, on tiles, focus/press layers, active weekday) keep their
    /// measured dark tone and take a custom accent's hue, so the authored teal
    /// is returned exactly for the default accent.
    #[must_use]
    pub fn haze(accent: Color) -> Self {
        let teal = tokens::accent_tone(accent, tokens::HAZE_ACCENT, tokens::HAZE_TEAL);
        let teal_hover = tokens::accent_tone(accent, tokens::HAZE_ACCENT, tokens::HAZE_TEAL_HOVER);
        Self {
            surface: tokens::HAZE_PAGE,
            rim: tokens::PANEL_EDGE_WIDTH,
            shadow: true,
            style: PanelStyle::Sheet,
            rim_style: RimStyle::BorderGradient,
            body_top: tokens::HAZE_BODY_TOP,
            body_bottom: tokens::HAZE_BODY_BOTTOM,
            rim_top: tokens::PANEL_EDGE_TOP,
            rim_bottom: tokens::PANEL_EDGE_BOTTOM,
            drop_shadow: tokens::PANEL_DROP_SHADOW,
            crown: true,
            grain: true,
            focus_ring_color: Some(accent),
            panel_motion: PanelMotionKind::Rise,
            state_hover: tokens::HAZE_HOVER,
            state_focus: teal,
            state_press: teal_hover,
            radius: tokens::HAZE_PANEL_RADIUS,
            padding: tokens::HAZE_PANEL_PADDING,
            gap: tokens::HAZE_PANEL_GAP,
            header: tokens::HAZE_PANEL_HEADER,
            start_header: tokens::HAZE_PANEL_HEADER,
            start_header_stacked: false,
            header_gap: 0.0,
            back_width: tokens::BAR_PANEL_BACK_WIDTH,
            back_height: tokens::BAR_PANEL_BACK_HEIGHT,
            start_title_text: tokens::HAZE_PANEL_TITLE_TEXT,
            search_title_text: tokens::HAZE_PANEL_TITLE_TEXT,
            overflow_title_text: tokens::HAZE_PANEL_TITLE_TEXT,
            start_title: "Start",
            all_apps_title: "All apps",
            search_title: "Search",
            more_apps_title: "More apps",
            pinned_title: "Pinned",
            recommended_title: "Recommended",
            notifications_title: "Notifications",
            clear_label: "Clear all",
            search_empty_note: "No apps are open on this display",
            notification_header: tokens::HAZE_PANEL_SECTION,
            notification_header_text: tokens::HAZE_PANEL_TITLE_TEXT,
            notification_title_text: tokens::HAZE_PANEL_LABEL_TEXT,
            notification_section_gap: tokens::HAZE_PANEL_CAL_GAP,
            clear_gap: tokens::HAZE_PANEL_CAL_GAP,
            section: tokens::HAZE_PANEL_SECTION,
            more_height: tokens::HAZE_PANEL_MORE_HEIGHT,
            row: tokens::HAZE_PANEL_ROW,
            row_radius: tokens::HAZE_PANEL_ROW_RADIUS,
            row_icon: tokens::HAZE_PANEL_ROW_ICON,
            row_padding: tokens::HAZE_PANEL_ROW_PADDING,
            row_label_text: tokens::HAZE_PANEL_LABEL_TEXT,
            row_detail_text: tokens::HAZE_PANEL_BODY_TEXT,
            row_dedup_detail: true,
            list_gap: tokens::HAZE_PANEL_LIST_GAP,
            search_row: tokens::HAZE_PANEL_SEARCH_ROW,
            field: tokens::HAZE_PANEL_FIELD,
            field_radius: tokens::HAZE_PANEL_FIELD_RADIUS,
            field_fill: tokens::HAZE_RAISED,
            field_icon: tokens::HAZE_PANEL_FIELD_ICON,
            field_gap: tokens::HAZE_PANEL_GAP,
            menu_radius: tokens::HAZE_MENU_RADIUS,
            menu_width: tokens::HAZE_JUMP_WIDTH,
            menu_item: tokens::HAZE_MENU_ITEM,
            tile: tokens::HAZE_PANEL_QS_TILE_H,
            slider: true,
            focus_ring: tokens::HAZE_PANEL_FOCUS_RING,
            start_width: tokens::HAZE_PANEL_START_WIDTH,
            start_max_height: tokens::HAZE_PANEL_ROOM_MAX,
            start_min_height: tokens::HAZE_PANEL_START_MIN_HEIGHT,
            search_width: tokens::HAZE_PANEL_SEARCH_WIDTH,
            search_height: tokens::HAZE_PANEL_SEARCH_MAX_HEIGHT,
            search_min_height: tokens::HAZE_PANEL_SEARCH_MIN_HEIGHT,
            control_width: tokens::HAZE_PANEL_QS_WIDTH,
            control_height: tokens::HAZE_PANEL_QS_HEIGHT,
            notifications_width: tokens::HAZE_PANEL_CENTRE_WIDTH,
            calendar_width: tokens::HAZE_PANEL_CENTRE_WIDTH,
            calendar_height: tokens::HAZE_PANEL_CAL_BLOCK_HEIGHT,
            overflow_width: tokens::HAZE_PANEL_OVERFLOW_WIDTH,
            grid_cell: tokens::HAZE_PANEL_START_CELL_HEIGHT,
            grid_cell_width: tokens::HAZE_PANEL_START_CELL_WIDTH,
            grid_icon: tokens::HAZE_PANEL_START_ICON,
            grid_gap: tokens::HAZE_PANEL_START_GRID_GAP,
            grid_text: tokens::HAZE_CAPTION_TEXT,
            grid_text_width: tokens::HAZE_PANEL_START_CELL_WIDTH,
            recent_height: tokens::HAZE_PANEL_RECENT_HEIGHT,
            recent_icon: tokens::HAZE_PANEL_RECENT_ICON,
            recent_col_gap: tokens::HAZE_PANEL_GAP,
            recent_row_gap: tokens::HAZE_PANEL_GAP,
            footer: tokens::HAZE_PANEL_FOOTER,
            start_footer: tokens::HAZE_PANEL_FOOTER,
            empty: tokens::HAZE_PANEL_EMPTY,
            title_text: tokens::HAZE_PANEL_TITLE_TEXT,
            label_text: tokens::HAZE_PANEL_LABEL_TEXT,
            detail_text: tokens::HAZE_PANEL_BODY_TEXT,
            meta_text: tokens::HAZE_CAPTION_TEXT,
            section_text: tokens::HAZE_CAPTION_TEXT,
            field_text: tokens::HAZE_PANEL_LABEL_TEXT,
            empty_text: tokens::HAZE_PANEL_BODY_TEXT,
            quote_query: true,
            centre_layout: CentreLayout::Combined,
            centre_width: tokens::HAZE_PANEL_CENTRE_WIDTH,
            notification_row: tokens::HAZE_PANEL_NOTIFICATION_ROW,
            notification_gap: tokens::HAZE_PANEL_NOTIFICATION_GAP,
            notification_slack: tokens::HAZE_PANEL_NOTIFICATION_SLACK,
            notification_row_padding: tokens::HAZE_PANEL_NOTIFICATION_PADDING,
            notification_min_height: tokens::HAZE_PANEL_NOTIFICATIONS_MIN_HEIGHT,
            notification_max_height: tokens::HAZE_PANEL_NOTIFICATIONS_MAX_HEIGHT,
            notification_meta_line: false,
            notification_icon_plate: true,
            notification_icon: tokens::BAR_PANEL_NOTIFICATION_ICON,
            notification_icon_radius: tokens::BAR_PANEL_NOTIFICATION_RADIUS,
            notification_icon_glyph: tokens::BAR_JUMP_GLYPH,
            overflow_max_height: tokens::HAZE_PANEL_OVERFLOW_MAX_HEIGHT,
            empty_note_stretched: false,
            clear_height: tokens::HAZE_PANEL_CLEAR_HEIGHT,
            clear_width: 0.0,
            clear_border: 0.0,
            clear_border_color: tokens::TRANSPARENT,
            clear_radius: tokens::HAZE_PANEL_CLEAR_RADIUS,
            clear_fill: tokens::HAZE_RAISED,
            clear_text: tokens::HAZE_PANEL_LABEL_TEXT,
            clear_ink: tokens::TEXT_PRIMARY,
            clear_motion: true,
            footer_target: tokens::HAZE_PANEL_FOOTER_TARGET,
            footer_gear: true,
            avatar_initial: true,
            avatar: tokens::BAR_PANEL_AVATAR,
            avatar_glyph: tokens::BAR_PANEL_AVATAR_GLYPH,
            avatar_fill: tokens::HAZE_RAISED,
            avatar_rim: tokens::BAR_ISLAND_RIM_WIDTH,
            avatar_rim_ink: tokens::HAZE_BORDER,
            avatar_ink: tokens::TEXT_PRIMARY,
            avatar_glyph_ink: tokens::TEXT_SECONDARY,
            chip_label: "New",
            chip_h: tokens::HAZE_PANEL_CHIP_HEIGHT,
            chip_r: tokens::HAZE_PANEL_CHIP_RADIUS,
            chip_pad: tokens::HAZE_PANEL_GAP,
            chip_text: tokens::HAZE_CAPTION_TEXT,
            chip_fill: teal,
            chip_ink: tokens::TEXT_PRIMARY,
            user_name_text: tokens::HAZE_PANEL_LABEL_TEXT,
            media_title_text: tokens::HAZE_PANEL_LABEL_TEXT,
            overflow_bar_plan: false,
            menu_surface: tokens::HAZE_PAGE,
            disabled_alpha: tokens::HAZE_PANEL_DISABLED_ALPHA,
            panel_travel: tokens::HAZE_PANEL_TRAVEL,
            enter_motion: tokens::HAZE_PANEL_ENTER,
            exit_motion: tokens::HAZE_PANEL_EXIT,
            grid_columns: tokens::HAZE_PANEL_START_GRID_COLUMNS,
            fallback_4: tokens::PANEL_FALLBACK_4_WIDTH,
            fallback_3: tokens::PANEL_FALLBACK_3_WIDTH,
            recent_columns: tokens::HAZE_PANEL_RECENT_COLUMNS,
            recent_rows_max: tokens::HAZE_PANEL_RECENT_ROWS_MAX,
            start_plan: StartPlanKind::FillRoom,
            calendar: CalendarTokens {
                month_text: tokens::HAZE_PANEL_CAL_MONTH_TEXT,
                month_upper: false,
                weekday_text: tokens::HAZE_PANEL_CAL_CELL_TEXT,
                cell_text: tokens::HAZE_PANEL_CAL_CELL_TEXT,
                today_text: tokens::HAZE_PANEL_CAL_CELL_TEXT,
                selected_ring: tokens::HAZE_PANEL_FOCUS_RING,
                selected_ring_ink: accent,
                adjacent_ink: tokens::BAR_CAL_ADJACENT_INK,
                today_disc_fill: Some(accent),
                today_disc_ink: tokens::HAZE_PAGE,
                header: tokens::HAZE_PANEL_CAL_HEADER,
                weekday: tokens::HAZE_PANEL_CAL_WEEKDAY,
                weeks: tokens::HAZE_PANEL_CAL_WEEKS,
                cell_h: tokens::HAZE_PANEL_CAL_CELL_H,
                cell_r: tokens::HAZE_PANEL_CAL_TODAY / 2.0,
                today: tokens::HAZE_PANEL_CAL_TODAY,
                nav: tokens::HAZE_PANEL_CAL_NAV,
                nav_glyph: tokens::BAR_JUMP_GLYPH,
                event: tokens::HAZE_PANEL_CAL_EVENT,
                gap: tokens::HAZE_PANEL_CAL_GAP,
                week_row: tokens::HAZE_PANEL_WEEK_HEIGHT,
                today_row: tokens::HAZE_PANEL_TODAY_HEIGHT,
                week_gap: tokens::BAR_LABEL_GAP,
                week_radius: tokens::HAZE_PANEL_CAL_TODAY / 2.0,
                active_fill: teal,
                active_ink: Some(tokens::TEXT_PRIMARY),
                day_text: tokens::HAZE_PANEL_CAL_CELL_TEXT,
                today_fill: tokens::HAZE_RAISED,
                today_padding: tokens::HAZE_PANEL_TODAY_PADDING,
            },
            media: MediaTokens {
                card_h: tokens::HAZE_PANEL_QS_MEDIA_H,
                art: tokens::HAZE_PANEL_QS_MEDIA_ART,
                art_r: tokens::HAZE_PANEL_QS_MEDIA_ART_RADIUS,
                action: tokens::HAZE_PANEL_QS_MEDIA_ACTION,
                play: tokens::HAZE_PANEL_QS_MEDIA_PLAY,
                progress: tokens::HAZE_PANEL_QS_MEDIA_PROGRESS,
                padding: tokens::HAZE_PANEL_PADDING,
                gap: tokens::HAZE_PANEL_GAP,
                controls_gap: tokens::BAR_LABEL_GAP,
                info_gap: tokens::BAR_ISLAND_GAP,
                show_time: true,
                surface: tokens::HAZE_RAISED,
                art_glyph: tokens::HAZE_PANEL_QS_TILE_GLYPH,
                action_glyph: tokens::HAZE_PANEL_QS_TOGGLE_GLYPH,
                play_glyph: tokens::HAZE_PANEL_QS_TILE_GLYPH,
            },
            quick: QuickTokens {
                columns: tokens::HAZE_PANEL_QS_COLUMNS,
                grid_rows: tokens::QUICK_TILE_ROWS,
                tile_inner_gap: tokens::HAZE_PANEL_GAP,
                tile_title_text: tokens::HAZE_PANEL_LABEL_TEXT,
                tile_detail_text: tokens::HAZE_CAPTION_TEXT,
                tile_off_ink: tokens::TEXT_PRIMARY,
                tile_circle_on_fill: teal,
                tile_h: tokens::HAZE_PANEL_QS_TILE_H,
                tile_icon: tokens::HAZE_PANEL_QS_TILE_GLYPH,
                tile_icon_action: tokens::QUICK_TILE_ICON_ACTION,
                tile_chevron: tokens::QUICK_TILE_CHEVRON,
                tile_gap: tokens::HAZE_PANEL_GAP,
                row_gap: tokens::HAZE_PANEL_GAP,
                combine_battery_gear: false,
                detail_row: tokens::QUICK_DETAIL_ROW,
                detail_visible_rows: tokens::QUICK_DETAIL_VISIBLE_ROWS,
                detail_spring: tokens::QUICK_DETAIL_SPRING,
                status_row: tokens::HAZE_PANEL_QS_STATUS_ROW,
                time_text: tokens::HAZE_CAPTION_TEXT,
                battery_charging_live_accent: false,
                slider_glyph: tokens::HAZE_PANEL_QS_TILE_GLYPH,
                status_glyph: tokens::HAZE_JUMP_GLYPH,
                tile_radius: tokens::HAZE_PANEL_QS_TILE_RADIUS,
                tile_padding: tokens::HAZE_PANEL_QS_TILE_PADDING,
                tile_glyph: tokens::HAZE_PANEL_QS_TILE_GLYPH,
                tile_circle: 0.0,
                tile_circle_wash_alpha: 0.0,
                tile_on_wash_alpha: 0.0,
                tile_on_fill: Some(teal),
                tile_on_ink: Some(tokens::TEXT_PRIMARY),
                tile_off_fill: tokens::HAZE_RAISED,
                tile_border: 0.0,
                tile_border_color: tokens::TRANSPARENT,
                tile_disabled_fill: tokens::HAZE_RAISED,
                tile_disabled_ink: tokens::TEXT_SECONDARY,
                tile_hover_on: teal_hover,
                tile_hover_off: tokens::HAZE_HOVER,
                tile_disable_unavailable: true,
                tile_detail_secondary: true,
                tile_wifi_state_glyph: false,
                slider_row: tokens::HAZE_PANEL_QS_SLIDER_ROW,
                slider_height: tokens::HAZE_PANEL_QS_SLIDER_PILL_H,
                slider_radius: tokens::HAZE_PANEL_QS_SLIDER_RADIUS,
                slider_pad: tokens::HAZE_PANEL_QS_SLIDER_PAD,
                slider_style: SliderStyle::Step,
                slider_fill: accent,
                slider_track: tokens::HAZE_TRACK,
                slider_ink_on: tokens::PILL_INK,
                slider_ink_off: tokens::TEXT_PRIMARY,
                slider_step_target: tokens::BAR_CONTROL_STEP,
                slider_gap: tokens::HAZE_ISLAND_GAP,
                slider_output: true,
                battery_row: tokens::HAZE_PANEL_QS_BATTERY_H,
                power_row: 0.0,
                battery_fill: tokens::HAZE_RAISED,
                battery_radius: tokens::HAZE_PANEL_QS_TILE_RADIUS,
                battery_padding: tokens::HAZE_PANEL_QS_TILE_PADDING,
                battery_gap: tokens::HAZE_PANEL_GAP,
                battery_icon: tokens::HAZE_PANEL_QS_TILE_GLYPH,
                battery_charging_ink: accent,
                battery_known_ink: tokens::TEXT_SECONDARY,
                battery_unavailable_icon_ink: tokens::TEXT_SECONDARY,
                battery_unavailable_text_ink: tokens::TEXT_SECONDARY,
                battery_text: tokens::HAZE_PANEL_BODY_TEXT,
                status_strip: true,
                status_strip_h: tokens::HAZE_PANEL_QS_STATUS_STRIP_H,
                status_strip_radius: tokens::HAZE_PANEL_QS_STATUS_STRIP_RADIUS,
                status_strip_padding: tokens::HAZE_PANEL_QS_STATUS_STRIP_PADDING,
                status_strip_gap: tokens::HAZE_PANEL_QS_STATUS_GAP,
                status_strip_icon_gap: tokens::HAZE_PANEL_QS_STATUS_ICON_GAP,
                status_strip_fill: tokens::HAZE_RAISED,
                status_strip_label_text: tokens::HAZE_PANEL_QS_STATUS_LABEL_TEXT,
                status_strip_value_text: tokens::HAZE_PANEL_QS_STATUS_VALUE_TEXT,
                status_strip_glyph: tokens::HAZE_PANEL_QS_TILE_GLYPH,
                status_strip_active_ink: accent,
                status_strip_known_ink: tokens::TEXT_SECONDARY,
                status_strip_unavailable_ink: tokens::TEXT_SECONDARY,
                card: None,
            },
            jump: MenuTokens::jump_haze(),
            bar_menu: MenuTokens::bar_haze(),
            preview: PreviewTokens::haze_with_accent(accent),
            power_menu: PowerMenuTokens::haze(),
            account_menu: AccountMenuTokens::haze(),
            device: DevicePageTokens::haze(accent),
            tray_overflow: TrayOverflowTokens::haze(),
            search: SearchTokens::haze(accent),
        }
    }
}

impl ThemeTokens {
    /// The floating bar values for this theme.
    #[must_use]
    pub fn bar(&self) -> BarTokens {
        BarTokens::from_theme_tokens(self)
    }

    /// The floating island values for this theme, carrying the live accent.
    ///
    /// Material draws its flat tonal plates with the accent-toned indicator,
    /// Haze its sheet plates with the live accent underline and washed selection,
    /// and every other theme keeps the measured iOS glass anatomy (see
    /// [`Theme::uses_islands`]) with the live accent field.
    #[must_use]
    pub fn islands(&self) -> IslandTokens {
        match self.icon_set {
            IconSet::Material => IslandTokens::material_with_accent(self.accent),
            IconSet::Haze => IslandTokens::haze(self.accent),
            IconSet::Ios | IconSet::Nothing => IslandTokens::ios_with_accent(self.accent),
        }
    }

    /// The flyout panel values for this theme, carrying the live accent.
    ///
    /// Material draws the flat tonal panel chrome, Haze the opaque sheet panel
    /// and Nothing the hairline panel; iOS keeps the measured glass panel. Every
    /// accent role reads `self.accent` while the authored default accent returns
    /// the measured values unchanged.
    #[must_use]
    pub fn panel(&self) -> PanelTokens {
        match self.icon_set {
            IconSet::Material => PanelTokens::material_with_accent(self.accent),
            IconSet::Nothing => PanelTokens::nothing_with_accent(self.accent),
            IconSet::Haze => PanelTokens::haze(self.accent),
            IconSet::Ios => PanelTokens::ios_with_accent(self.accent),
        }
    }
}

impl ThemeTokens {
    /// The token value for `theme` at the deterministic default accent.
    #[must_use]
    pub const fn for_theme(theme: Theme) -> Self {
        match theme {
            Theme::Ios => Self::ios(),
            Theme::Haze => Self::haze_default(),
            Theme::Nthing => Self::nothing_default(),
            Theme::Material => Self::material_default(),
        }
    }

    /// The token value for `theme` with the live accent and dynamic tint.
    ///
    /// iOS takes the live accent for its state ink and rings while its glass
    /// surfaces ignore the dynamic tint. Material and Haze blend the accent
    /// into their body and cards only when the dynamic tint is on. Nothing
    /// takes the live accent but always ignores the dynamic tint, keeping its
    /// body monochrome.
    #[must_use]
    pub fn for_accent(theme: Theme, accent: Color, dynamic_color: bool) -> Self {
        match theme {
            Theme::Ios => Self {
                accent,
                ..Self::ios()
            },
            Theme::Haze => Self::haze_tinted(accent, dynamic_color),
            Theme::Nthing => Self::nothing_accent(accent),
            Theme::Material => Self::material_tinted(accent, dynamic_color),
        }
    }

    /// The dark grey behind an unfilled slider or capsule track.
    ///
    /// The empty part of a slider is a mix of the page and the raised surface,
    /// never a pale tint of the accent, so the bright fill stays the only accent
    /// half. The value and glyph sit in page-coloured chips over either half.
    #[must_use]
    pub fn slider_track(&self) -> Color {
        tokens::mix(self.surface, self.raised, tokens::SLIDER_TRACK_RAISED_MIX)
    }

    /// The measured iOS glass tokens.
    const fn ios() -> Self {
        Self {
            surface: ios_tokens::IOS_GLASS_FALLBACK,
            body_top: tokens::BODY_TOP_BLACK,
            body_bottom: tokens::BODY_BOTTOM_BLACK,
            body_fill: ios_tokens::IOS_GLASS_FALLBACK,
            raised: ios_tokens::IOS_RAISED_FILL,
            hover: ios_tokens::IOS_CARD_FILL,
            selected: ios_tokens::IOS_GLASS_CHIP_FILL,
            on_selected: tokens::TEXT_PRIMARY,
            rail_selected: tokens::TRANSPARENT,
            on_rail_selected: tokens::TEXT_PRIMARY,
            accent: tokens::ACCENT_CYAN,
            outline: tokens::TEXT_PRIMARY,
            outline_secondary: tokens::TEXT_SECONDARY,
            outline_faint: tokens::TEXT_FAINT,
            track: tokens::TRACK,
            radius: tokens::CONTROL_RADIUS,
            gap: tokens::IOS_TAB_GAP,
            tile_height: tokens::IOS_TAB_BUTTON_HEIGHT,
            rail_width: tokens::IOS_TAB_BUTTON_WIDTH,
            rail_height: tokens::IOS_TAB_BUTTON_HEIGHT,
            rail_gap: tokens::IOS_TAB_GAP,
            icon_size: tokens::IOS_ICON_SIZE,
            panel_padding: tokens::PANEL_PADDING,
            panel_padding_top: tokens::PANEL_PADDING_TOP,
            panel_gap: tokens::PANEL_GAP,
            tile_radius: tokens::TILE_RADIUS,
            chip_radius: tokens::CHIP_LABEL_RADIUS,
            card_radius: tokens::CARD_RADIUS,
            type_scale: TypeScale {
                clock: tokens::IOS_CLOCK_TEXT,
                title: tokens::TITLE_TEXT,
                body: tokens::STATUS_TEXT,
                caption: tokens::CAPTION_TEXT,
            },
            icon_set: IconSet::Ios,
        }
    }

    /// The Haze bento value: a lifted page, raised tiles, a saturated teal
    /// selection and a 12 pt grid. The accent is the bright reference cyan
    /// until a live accent supplies a hue.
    const fn haze_default() -> Self {
        Self {
            surface: tokens::HAZE_PAGE,
            body_top: tokens::HAZE_BODY_TOP,
            body_bottom: tokens::HAZE_BODY_BOTTOM,
            body_fill: tokens::HAZE_PAGE,
            raised: tokens::HAZE_RAISED,
            hover: tokens::HAZE_HOVER,
            selected: tokens::HAZE_TEAL,
            on_selected: tokens::TEXT_PRIMARY,
            rail_selected: tokens::HAZE_TEAL,
            on_rail_selected: tokens::TEXT_PRIMARY,
            accent: tokens::HAZE_ACCENT,
            outline: tokens::TEXT_PRIMARY,
            outline_secondary: tokens::TEXT_SECONDARY,
            outline_faint: tokens::TEXT_FAINT,
            track: tokens::HAZE_TRACK,
            radius: tokens::HAZE_TILE_RADIUS,
            gap: tokens::HAZE_GAP,
            tile_height: tokens::HAZE_TILE_HEIGHT,
            rail_width: tokens::HAZE_NAV_WIDTH,
            rail_height: tokens::HAZE_NAV_HEIGHT,
            rail_gap: tokens::HAZE_NAV_GAP,
            icon_size: tokens::HAZE_NAV_GLYPH,
            panel_padding: tokens::HAZE_PANEL_PADDING,
            panel_padding_top: tokens::HAZE_PANEL_PADDING_TOP,
            panel_gap: tokens::HAZE_GAP,
            tile_radius: tokens::HAZE_TILE_RADIUS,
            chip_radius: tokens::CONTROL_RADIUS,
            card_radius: tokens::HAZE_TILE_RADIUS,
            type_scale: TypeScale {
                clock: tokens::HAZE_CLOCK_TEXT,
                title: tokens::HAZE_TITLE_TEXT,
                body: tokens::HAZE_CAPTION_TEXT,
                caption: tokens::HAZE_CAPTION_TEXT,
            },
            icon_set: IconSet::Haze,
        }
    }

    /// The Haze value with the live secondary and optional dynamic tint.
    ///
    /// The accent is always lifted to the bright Haze floor, so a muted Windows
    /// accent only rotates the hue of the reference cyan. The page and raised
    /// tiles take a small accent mix only when the dynamic tint is on; the
    /// selected control keeps the teal wash. The accent always drives live
    /// rings, progress, the active tab and the power selection.
    fn haze_tinted(accent: Color, dynamic_color: bool) -> Self {
        let base = Self::haze_default();
        let accent = tokens::bright_accent(accent, tokens::HAZE_ACCENT);
        if !dynamic_color {
            return Self { accent, ..base };
        }
        let surface = tokens::mix(tokens::HAZE_PAGE, accent, 0.05);
        Self {
            surface,
            body_top: tokens::mix(tokens::HAZE_BODY_TOP, accent, 0.05),
            body_bottom: surface,
            body_fill: surface,
            raised: tokens::mix(tokens::HAZE_RAISED, accent, 0.08),
            hover: tokens::mix(tokens::HAZE_HOVER, accent, 0.10),
            selected: tokens::mix(tokens::HAZE_TEAL, accent, 0.10),
            rail_selected: accent,
            on_rail_selected: tokens::PILL_INK,
            accent,
            track: tokens::mix(tokens::HAZE_TRACK, accent, 0.18),
            ..base
        }
    }

    /// The Nothing monochrome value: a deep black glass body, neutral glass
    /// tiles, 1 px hairlines, 16 pt squircles and the single red live accent.
    const fn nothing_default() -> Self {
        Self {
            surface: tokens::NOTHING_BODY,
            body_top: tokens::NOTHING_BODY_TOP,
            body_bottom: tokens::NOTHING_BODY_BOTTOM,
            body_fill: tokens::NOTHING_BODY,
            raised: tokens::NOTHING_RAISED,
            hover: tokens::NOTHING_HOVER,
            selected: tokens::TRANSPARENT,
            on_selected: tokens::NOTHING_TEXT,
            rail_selected: tokens::TRANSPARENT,
            on_rail_selected: tokens::NOTHING_TEXT,
            accent: tokens::NOTHING_ACCENT,
            outline: tokens::NOTHING_TEXT,
            outline_secondary: tokens::NOTHING_TEXT_SECONDARY,
            outline_faint: tokens::NOTHING_TEXT_FAINT,
            track: tokens::NOTHING_TRACK,
            radius: tokens::NOTHING_RADIUS_TILE,
            gap: tokens::NOTHING_GAP,
            tile_height: tokens::NOTHING_TILE_HEIGHT,
            rail_width: tokens::NOTHING_RAIL_WIDTH,
            rail_height: tokens::NOTHING_RAIL_HEIGHT,
            rail_gap: tokens::NOTHING_GAP,
            icon_size: tokens::NOTHING_RAIL_GLYPH,
            panel_padding: tokens::NOTHING_PANEL_PADDING,
            panel_padding_top: tokens::NOTHING_PANEL_PADDING_TOP,
            panel_gap: tokens::NOTHING_PANEL_GAP,
            tile_radius: tokens::NOTHING_RADIUS_TILE,
            chip_radius: tokens::NOTHING_RADIUS_CHIP,
            card_radius: tokens::NOTHING_RADIUS_TILE,
            type_scale: TypeScale {
                clock: tokens::NOTHING_CLOCK_TEXT,
                title: tokens::NOTHING_SANS_TITLE,
                body: tokens::NOTHING_SANS_BODY,
                caption: tokens::NOTHING_CAPTION_TEXT,
            },
            icon_set: IconSet::Nothing,
        }
    }

    /// The Nothing value with the live accent and no wallpaper tint.
    ///
    /// The accent drives the selected rail dots, live states and progress
    /// fills. Every surface stays on the monochrome body regardless of the
    /// persisted wallpaper-tint flag.
    fn nothing_accent(accent: Color) -> Self {
        Self {
            accent,
            ..Self::nothing_default()
        }
    }
    /// The neutral Material value used by const callers and tests.
    ///
    /// The Smooth neutral glass palette: the shared `#101010` glass tint with
    /// its vertical gradient, neutral `#171717` containers, `#EBEBEB` /
    /// `#9E9E9E` / `#616161` ink and the live teal accent for active state.
    const fn material_default() -> Self {
        Self {
            surface: tokens::M3E_PANEL_GLASS,
            body_top: tokens::M3E_PANEL_GLASS_TOP,
            body_bottom: tokens::M3E_PANEL_GLASS_BOTTOM,
            body_fill: tokens::M3E_PANEL_GLASS,
            raised: tokens::MATERIAL_CONTAINER,
            hover: tokens::MATERIAL_CONTAINER_HOVER,
            selected: tokens::MATERIAL_LIGHT_CONTAINER,
            on_selected: tokens::MATERIAL_ON_CONTAINER,
            rail_selected: tokens::MATERIAL_RAIL_SELECTED,
            on_rail_selected: tokens::MATERIAL_ON_RAIL_SELECTED,
            accent: tokens::MATERIAL_SECONDARY,
            outline: tokens::MATERIAL_TEXT,
            outline_secondary: tokens::MATERIAL_TEXT_SECONDARY,
            outline_faint: tokens::MATERIAL_TEXT_FAINT,
            track: tokens::MATERIAL_TRACK,
            radius: tokens::CONTROL_RADIUS,
            gap: tokens::MATERIAL_RAIL_GAP,
            tile_height: tokens::MATERIAL_TILE_HEIGHT,
            rail_width: tokens::MATERIAL_RAIL_WIDTH,
            rail_height: tokens::MATERIAL_RAIL_HEIGHT,
            rail_gap: tokens::MATERIAL_RAIL_GAP,
            icon_size: tokens::MATERIAL_ICON_SIZE,
            panel_padding: tokens::MATERIAL_PANEL_PADDING,
            panel_padding_top: tokens::MATERIAL_PANEL_PADDING_TOP,
            panel_gap: tokens::MATERIAL_PANEL_GAP,
            tile_radius: tokens::MATERIAL_TILE_RADIUS,
            chip_radius: tokens::MATERIAL_CHIP_RADIUS,
            card_radius: tokens::MATERIAL_CARD_RADIUS,
            type_scale: TypeScale {
                clock: tokens::CLOCK_TEXT,
                title: tokens::TITLE_TEXT,
                body: tokens::STATUS_TEXT,
                caption: tokens::CAPTION_TEXT,
            },
            icon_set: IconSet::Material,
        }
    }

    /// The Material value with the live secondary and dynamic tint applied.
    ///
    /// The accent is lifted to the bright Material floor first, so a muted
    /// Windows accent only rotates the hue of the reference teal. Dynamic
    /// colour lifts the near-black page and its containers with a blend of the
    /// secondary. With the toggle off every surface stays on the measured page,
    /// while the selected container and the quick-settings fills stay on the
    /// vivid accent with ink content.
    fn material_tinted(accent: Color, dynamic_color: bool) -> Self {
        let accent = tokens::bright_accent(accent, tokens::MATERIAL_SECONDARY);
        let base = Self::material_default();
        let surface = if dynamic_color {
            tokens::mix(
                tokens::M3E_PANEL_GLASS,
                accent,
                tokens::MATERIAL_SURFACE_TINT,
            )
        } else {
            tokens::M3E_PANEL_GLASS
        };
        let body_top = if dynamic_color {
            tokens::mix(
                tokens::M3E_PANEL_GLASS_TOP,
                accent,
                tokens::MATERIAL_SURFACE_TINT,
            )
        } else {
            tokens::M3E_PANEL_GLASS_TOP
        };
        let body_bottom = if dynamic_color {
            tokens::mix(
                tokens::M3E_PANEL_GLASS_BOTTOM,
                accent,
                tokens::MATERIAL_SURFACE_TINT,
            )
        } else {
            tokens::M3E_PANEL_GLASS_BOTTOM
        };
        Self {
            surface,
            body_top,
            body_bottom,
            body_fill: surface,
            raised: if dynamic_color {
                tokens::mix(base.raised, accent, tokens::MATERIAL_RAISED_TINT)
            } else {
                base.raised
            },
            hover: if dynamic_color {
                tokens::mix(base.hover, accent, tokens::MATERIAL_HOVER_TINT)
            } else {
                base.hover
            },
            selected: accent,
            accent,
            track: tokens::mix(tokens::MATERIAL_TRACK, accent, tokens::MATERIAL_TRACK_TINT),
            ..base
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AccountMenuTokens, BarDateStyle, CentreLayout, ClockAlign, IconSet, IslandTokens,
        MenuTokens, PanelMotionKind, PanelStyle, PanelTokens, PowerMenuTokens, PreviewTokens,
        RimStyle, SliderStyle, StartPlanKind, Theme, ThemeTokens, UnreadDotAnchor,
    };
    use rune::Curve;

    #[test]
    fn nothing_has_its_own_monochrome_hairline_tokens() {
        let nothing = ThemeTokens::for_theme(Theme::Nthing);
        let material = ThemeTokens::for_theme(Theme::Material);
        assert_eq!(nothing.icon_set, IconSet::Nothing);
        assert_eq!(nothing.surface, crate::tokens::NOTHING_BODY);
        assert_eq!(nothing.body_top, crate::tokens::NOTHING_BODY_TOP);
        assert_eq!(nothing.body_bottom, crate::tokens::NOTHING_BODY_BOTTOM);
        assert_eq!(nothing.accent, crate::tokens::NOTHING_ACCENT);
        assert_eq!(nothing.selected, crate::tokens::TRANSPARENT);
        assert_eq!(nothing.gap, crate::tokens::NOTHING_GAP);
        assert_eq!(nothing.tile_height, crate::tokens::NOTHING_TILE_HEIGHT);
        assert_eq!(nothing.tile_radius, crate::tokens::NOTHING_RADIUS_TILE);
        assert_ne!(nothing.tile_radius, material.tile_radius);
        assert_ne!(nothing.selected, material.selected);
    }

    #[test]
    fn nothing_takes_the_live_accent_and_ignores_wallpaper_tint() {
        let accent = crate::srgb8(0x5B, 0xD7, 0xE8);
        let plain = ThemeTokens::for_accent(Theme::Nthing, accent, false);
        let tinted = ThemeTokens::for_accent(Theme::Nthing, accent, true);
        assert_eq!(plain.accent, accent);
        assert_eq!(tinted.accent, accent);
        assert_eq!(plain.surface, crate::tokens::NOTHING_BODY);
        assert_eq!(
            tinted.surface, plain.surface,
            "Nothing never takes a wallpaper tint"
        );
        assert_eq!(tinted.body_top, plain.body_top);
        assert_eq!(tinted.raised, plain.raised);
    }
    #[test]
    fn haze_has_its_own_bento_tokens() {
        let haze = ThemeTokens::for_theme(Theme::Haze);
        let material = ThemeTokens::for_theme(Theme::Material);
        assert_eq!(haze.icon_set, IconSet::Haze);
        assert_eq!(haze.surface, crate::tokens::HAZE_PAGE);
        assert_eq!(haze.body_top, crate::tokens::HAZE_BODY_TOP);
        assert_eq!(haze.body_bottom, crate::tokens::HAZE_BODY_BOTTOM);
        assert_ne!(haze.body_top, haze.body_bottom);
        assert_eq!(haze.raised, crate::tokens::HAZE_RAISED);
        assert_eq!(haze.selected, crate::tokens::HAZE_TEAL);
        assert_eq!(haze.accent, crate::tokens::HAZE_ACCENT);
        assert_eq!(haze.gap, crate::tokens::HAZE_GAP);
        assert_eq!(haze.tile_height, crate::tokens::HAZE_TILE_HEIGHT);
        assert_eq!(haze.tile_radius, crate::tokens::HAZE_TILE_RADIUS);
        assert_ne!(haze.surface, material.surface);
        assert_ne!(haze.selected, material.selected);
    }

    #[test]
    fn haze_accent_keeps_the_bright_floor_and_rotates_the_hue() {
        let accent = crate::srgb8(0xF2, 0xB4, 0x4C);
        let plain = ThemeTokens::for_accent(Theme::Haze, accent, false);
        assert_eq!(plain.surface, crate::tokens::HAZE_PAGE);
        assert_eq!(plain.selected, crate::tokens::HAZE_TEAL);
        assert_ne!(
            plain.accent, accent,
            "the accent takes the bright Haze floor"
        );
        assert!(
            plain.accent.r > plain.accent.g && plain.accent.g > plain.accent.b,
            "the custom amber hue survives the floor, got {:?}",
            plain.accent
        );

        let tinted = ThemeTokens::for_accent(Theme::Haze, accent, true);
        assert_ne!(tinted.surface, plain.surface);
        assert_ne!(tinted.selected, plain.selected);
        assert_ne!(
            tinted.body_top, tinted.body_bottom,
            "the tinted Haze body keeps its gradient"
        );
        assert_eq!(tinted.accent, plain.accent);
    }

    #[test]
    fn muted_accents_fall_back_to_the_bright_theme_default() {
        let muted = crate::srgb8(0x7A, 0x7A, 0x7A);
        let material = ThemeTokens::for_accent(Theme::Material, muted, false);
        assert_eq!(material.accent, crate::tokens::MATERIAL_SECONDARY);
        assert_eq!(material.selected, crate::tokens::MATERIAL_SECONDARY);

        let haze = ThemeTokens::for_accent(Theme::Haze, muted, false);
        assert_eq!(haze.accent, crate::tokens::HAZE_ACCENT);
    }

    #[test]
    fn material_accent_blends_the_body_only_when_dynamic_is_on() {
        let accent = crate::srgb8(0x5B, 0xD7, 0xE8);
        let plain = ThemeTokens::for_accent(Theme::Material, accent, false);
        assert_eq!(plain.surface, crate::tokens::M3E_PANEL_GLASS);
        assert_eq!(plain.raised, crate::tokens::MATERIAL_CONTAINER);

        let tinted = ThemeTokens::for_accent(Theme::Material, accent, true);
        assert_ne!(tinted.surface, plain.surface);
        assert_ne!(tinted.raised, plain.raised);
        assert_ne!(
            tinted.body_top, tinted.body_bottom,
            "Material keeps its glass gradient under the dynamic tint"
        );
        assert_eq!(
            plain.selected, plain.accent,
            "the live accent drives the panel's selected container"
        );
        assert_eq!(tinted.selected, tinted.accent);
        assert_eq!(tinted.accent, plain.accent);
        assert!(
            tinted.selected.r > tinted.surface.r,
            "the selected container stays brighter than the body"
        );

        let ios = ThemeTokens::for_accent(Theme::Ios, accent, true);
        assert_eq!(ios.surface, crate::ios_tokens::IOS_GLASS_FALLBACK);
        assert_eq!(ios.selected, crate::ios_tokens::IOS_GLASS_CHIP_FILL);
        assert_eq!(
            ios.accent, accent,
            "iOS takes the live accent while its glass surfaces stay fixed"
        );
        let ios_plain = ThemeTokens::for_accent(Theme::Ios, accent, false);
        assert_eq!(ios_plain.accent, accent);
        assert_eq!(
            ios_plain.surface, ios.surface,
            "iOS ignores the dynamic tint"
        );
        assert_eq!(ios_plain.raised, ios.raised);
    }

    #[test]
    fn material_uses_the_neutral_glass_palette() {
        use crate::tokens;
        let material = ThemeTokens::for_theme(Theme::Material);
        assert_eq!(material.surface, tokens::M3E_PANEL_GLASS);
        assert_eq!(material.surface, tokens::M3E_CONTROL_GLASS);
        assert_eq!(material.body_top, tokens::M3E_PANEL_GLASS_TOP);
        assert_eq!(material.body_bottom, tokens::M3E_PANEL_GLASS_BOTTOM);
        assert_ne!(
            material.body_top, material.body_bottom,
            "Material wears the Smooth vertical glass gradient"
        );
        assert_eq!(material.body_fill, tokens::M3E_PANEL_GLASS);
        assert_eq!(material.raised, tokens::MATERIAL_CONTAINER);
        assert_eq!(material.raised, tokens::M3E_PANEL_CONTAINER);
        assert_eq!(material.hover, tokens::MATERIAL_CONTAINER_HOVER);
        assert_eq!(material.hover, tokens::M3E_PANEL_CONTAINER_HIGH);
        assert_eq!(material.selected, tokens::MATERIAL_LIGHT_CONTAINER);
        assert_eq!(
            material.selected,
            tokens::MATERIAL_PRIMARY_FIXED,
            "the selected chip is the fixed primary"
        );
        assert_ne!(material.selected, material.accent);
        assert_eq!(material.on_selected, tokens::MATERIAL_ON_CONTAINER);
        assert_eq!(material.on_selected, tokens::MATERIAL_ON_PRIMARY);
        assert_eq!(material.accent, tokens::MATERIAL_SECONDARY);
        assert_eq!(material.accent, tokens::MATERIAL_PRIMARY);
        assert_eq!(material.outline, tokens::MATERIAL_TEXT);
        assert_eq!(material.outline, tokens::M3E_CONTROL_ON_SURFACE);
        assert_eq!(
            material.outline_secondary,
            tokens::M3E_CONTROL_ON_SURFACE_MUTED
        );
        assert_eq!(
            material.outline_faint,
            tokens::M3E_CONTROL_ON_SURFACE_DISABLED
        );
        assert_eq!(material.track, tokens::MATERIAL_TRACK);
        assert_eq!(material.track, tokens::M3E_CONTROL_TRACK);
        assert_eq!(
            material.rail_selected,
            tokens::MATERIAL_INVERSE_SURFACE,
            "the rail selection is the neutral inverse surface"
        );
        assert_eq!(material.rail_selected, tokens::M3E_CONTROL_ON_SURFACE);
        assert_eq!(
            material.on_rail_selected,
            tokens::M3E_CONTROL_SURFACE,
            "the rail ink is neutral dark ink, not the accent"
        );

        let dynamic = ThemeTokens::for_accent(Theme::Material, tokens::MATERIAL_SECONDARY, true);
        assert_ne!(dynamic.surface, material.surface);
        assert_ne!(dynamic.raised, material.raised);
        assert_eq!(
            dynamic.rail_selected, material.rail_selected,
            "the rail role is fixed and never moves with the accent"
        );
    }

    #[test]
    fn material_secondary_ink_meets_the_4_5_contrast_floor() {
        let ratio = |a: crate::rune::Color, b: crate::rune::Color| {
            let (hi, lo) = if a.luminance() >= b.luminance() {
                (a.luminance(), b.luminance())
            } else {
                (b.luminance(), a.luminance())
            };
            (hi + 0.05) / (lo + 0.05)
        };
        assert!(
            ratio(
                crate::tokens::MATERIAL_ON_SURFACE_VARIANT,
                crate::tokens::MATERIAL_CONTAINER
            ) >= 4.5,
            "the off-state label must stay readable on the dark pill"
        );
        assert!(
            ratio(
                crate::tokens::MATERIAL_ON_SURFACE_VARIANT,
                crate::tokens::MATERIAL_PAGE
            ) >= 4.5,
            "the rail idle label must stay readable on the page"
        );
        assert!(
            ratio(
                crate::tokens::MATERIAL_ON_PRIMARY,
                crate::tokens::MATERIAL_PRIMARY_FIXED
            ) >= 4.5,
            "the selected footer ink must stay readable on primary fixed"
        );
        assert!(
            ratio(
                crate::tokens::MATERIAL_ON_PRIMARY,
                crate::tokens::MATERIAL_INVERSE_SURFACE
            ) >= 4.5,
            "the selected rail ink must stay readable on inverse surface"
        );
    }

    #[test]
    fn haze_gets_a_lit_body_while_material_wears_the_glass_gradient() {
        let material = ThemeTokens::for_theme(Theme::Material);
        assert_ne!(
            material.body_top, material.body_bottom,
            "Material wears the Smooth glass gradient"
        );
        assert_eq!(material.body_bottom, crate::tokens::M3E_PANEL_GLASS_BOTTOM);
        assert_eq!(material.surface, crate::tokens::M3E_PANEL_GLASS);

        let haze = ThemeTokens::for_theme(Theme::Haze);
        assert_ne!(
            haze.body_top, haze.body_bottom,
            "Haze keeps its lit bento body"
        );
        assert_eq!(haze.body_bottom, haze.surface);

        let ios = ThemeTokens::for_theme(Theme::Ios);
        assert_eq!(ios.body_top, crate::tokens::BODY_TOP_BLACK);
        assert_eq!(ios.body_bottom, crate::tokens::BODY_BOTTOM_BLACK);

        let nothing = ThemeTokens::for_theme(Theme::Nthing);
        assert_eq!(nothing.body_top, crate::tokens::NOTHING_BODY_TOP);
        assert_eq!(nothing.body_bottom, crate::tokens::NOTHING_BODY_BOTTOM);
        assert_ne!(
            nothing.body_top, nothing.body_bottom,
            "Nothing keeps its subtle glass gloss"
        );
    }

    #[test]
    fn the_empty_slider_track_is_a_dark_page_raised_mix() {
        for theme in [Theme::Material, Theme::Haze] {
            let tokens = ThemeTokens::for_theme(theme);
            let track = tokens.slider_track();
            assert_eq!(
                track,
                crate::tokens::mix(
                    tokens.surface,
                    tokens.raised,
                    crate::tokens::SLIDER_TRACK_RAISED_MIX
                ),
                "{theme:?} track is the page-and-raised grey"
            );
            assert_ne!(track, tokens.accent, "{theme:?} track is not accent");
            assert!(
                track.r < tokens.accent.r,
                "{theme:?} empty track must be darker than the bright fill"
            );
        }
    }

    #[test]
    fn ios_keeps_glass_and_the_ios_icon_set() {
        use rune::Color;
        let tokens = ThemeTokens::for_theme(Theme::Ios);
        assert_eq!(tokens.icon_set, IconSet::Ios);
        assert_eq!(tokens.surface, crate::ios_tokens::IOS_GLASS_FALLBACK);
        assert_eq!(tokens.raised, crate::ios_tokens::IOS_RAISED_FILL);
        assert_eq!(tokens.hover, crate::ios_tokens::IOS_CARD_FILL);
        assert_eq!(tokens.tile_height, crate::tokens::IOS_TAB_BUTTON_HEIGHT);
        // The iOS surface is the dense deep blue-black fallback: darker and
        // denser than Haze's neutral #1C1C1E glass, so the two shells read apart
        // even in the headless no-blur baselines.
        let haze = crate::haze_tokens::HAZE_GLASS_FALLBACK;
        let luma = |c: Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
        assert!(
            luma(tokens.surface) < luma(haze) && tokens.surface.a > haze.a,
            "the iOS theme sheet stays darker and denser than Haze"
        );
        let ios_tint = crate::ios_tokens::IOS_GLASS_TINT;
        let haze_tint = crate::haze_tokens::HAZE_GLASS_TINT;
        assert!(
            ios_tint.b > ios_tint.g
                && ios_tint.g > ios_tint.r
                && ios_tint.b / ios_tint.r > haze_tint.b / haze_tint.r,
            "iOS carries a stronger cool blue-black cast than the neutral Haze tint"
        );
    }

    #[test]
    fn theme_keys_round_trip_the_four_shells() {
        assert_eq!(Theme::default(), Theme::Ios);
        assert_eq!(Theme::Ios.key(), "ios");
        assert_eq!(Theme::Material.key(), "material");
        assert_eq!(Theme::Haze.key(), "haze");
        assert_eq!(Theme::Nthing.key(), "nthing");
        assert!(Theme::Material.uses_dynamic_color());
        assert!(Theme::Haze.uses_dynamic_color());
        assert!(!Theme::Ios.uses_dynamic_color());
        assert!(!Theme::Nthing.uses_dynamic_color());
    }

    #[test]
    fn bar_tokens_keep_the_four_measured_anatomies() {
        use crate::tokens;
        let ios = ThemeTokens::for_theme(Theme::Ios).bar();
        let material = ThemeTokens::for_theme(Theme::Material).bar();
        let haze = ThemeTokens::for_theme(Theme::Haze).bar();
        let nothing = ThemeTokens::for_theme(Theme::Nthing).bar();

        for bar in [ios, material, haze, nothing] {
            assert_eq!(bar.clock_line_gap, tokens::BAR_CLOCK_LINE_GAP);
            assert_eq!(bar.clock_line_gap, 0.0);
            assert!(
                (44.0..=61.0).contains(&bar.height),
                "the bar stays in the 44-61 pt band, got {}",
                bar.height
            );
            assert!(
                (24.0..=32.0).contains(&bar.icon_size),
                "icons stay in the 24-32 pt band, got {}",
                bar.icon_size
            );
        }

        // iOS, Material and Haze keep their legacy bar values byte for byte.
        assert_eq!(ios.height, tokens::BAR_IOS_HEIGHT);
        assert_eq!(ios.tile_size, tokens::BAR_IOS_TILE);
        assert_eq!(ios.button_height, tokens::BAR_IOS_TILE);
        assert_eq!(ios.icon_size, tokens::BAR_IOS_ICON);
        assert_eq!(ios.gap, tokens::BAR_IOS_GAP);
        assert_eq!(ios.padding, tokens::BAR_IOS_GUTTER);
        assert_eq!(ios.tray_target, tokens::BAR_SYSTEM_TARGET);
        assert_eq!(ios.tray_height, tokens::BAR_IOS_TILE);
        assert_eq!(ios.tray_glyph, tokens::BAR_SYSTEM_GLYPH);
        assert_eq!(ios.tray_gap, tokens::BAR_TRAY_GAP);
        assert_eq!(ios.tray_section_gap, tokens::BAR_TRAY_GAP);
        assert_eq!(ios.tray_padding, tokens::BAR_TRAY_PADDING);
        assert_eq!(ios.clock_width, tokens::BAR_CLOCK_WIDTH);
        assert_eq!(ios.show_desktop_width, tokens::BAR_SHOW_DESKTOP_WIDTH);
        assert_eq!(ios.battery_live, tokens::ACCENT_GREEN);
        assert_eq!(ios.unread_dot, tokens::ACCENT_RED);
        assert_eq!(ios.unread_size, tokens::BAR_UNREAD_DOT);
        assert_eq!(ios.unread_inset, tokens::BAR_UNREAD_DOT_INSET);
        assert_eq!(ios.unread_ink, None);
        assert_eq!(ios.press, tokens::TRANSPARENT);
        assert_eq!(ios.date_style, BarDateStyle::Full);
        assert_eq!(ios.clock_align, ClockAlign::Start);
        assert_eq!(ios.unread_anchor, UnreadDotAnchor::TargetCorner);

        assert_eq!(material.height, tokens::BAR_MATERIAL_HEIGHT);
        assert_eq!(material.height, 44.0, "Material legacy body height");
        assert_eq!(material.button_height, 44.0);
        assert_eq!(material.tray_target, tokens::BAR_SYSTEM_TARGET);
        assert_eq!(material.tray_height, tokens::BAR_APP_BUTTON_HEIGHT);
        assert_eq!(material.tray_glyph, tokens::BAR_SYSTEM_GLYPH);
        assert_eq!(material.tray_gap, tokens::BAR_TRAY_GAP);
        assert_eq!(material.tray_section_gap, tokens::BAR_TRAY_GAP);
        assert_eq!(material.tray_padding, tokens::BAR_TRAY_PADDING);
        assert_eq!(material.clock_width, tokens::BAR_CLOCK_WIDTH);
        assert_eq!(material.battery_live, tokens::ACCENT_GREEN);
        assert_eq!(material.unread_dot, tokens::ACCENT_RED);
        assert_eq!(material.unread_size, tokens::BAR_UNREAD_DOT);
        assert_eq!(material.date_style, BarDateStyle::Compact);
        assert_eq!(material.clock_align, ClockAlign::Start);
        assert_eq!(material.unread_anchor, UnreadDotAnchor::TargetCorner);

        assert_eq!(haze.height, tokens::BAR_HAZE_HEIGHT);
        assert_eq!(haze.height, 44.0, "Haze shared body height");
        assert_eq!(haze.button_height, 44.0);
        assert_eq!(haze.tray_target, tokens::BAR_SYSTEM_TARGET);
        assert_eq!(haze.tray_height, tokens::BAR_APP_BUTTON_HEIGHT);
        assert_eq!(haze.tray_glyph, tokens::BAR_SYSTEM_GLYPH);
        assert_eq!(haze.tray_gap, tokens::BAR_TRAY_GAP);
        assert_eq!(haze.tray_section_gap, tokens::BAR_TRAY_GAP);
        assert_eq!(haze.tray_padding, tokens::BAR_TRAY_PADDING);
        assert_eq!(haze.clock_width, tokens::BAR_CLOCK_WIDTH);
        assert_eq!(haze.battery_live, tokens::ACCENT_GREEN);
        assert_eq!(haze.unread_dot, tokens::ACCENT_RED);
        assert_eq!(haze.unread_size, tokens::BAR_UNREAD_DOT);
        assert_eq!(haze.date_style, BarDateStyle::Full);
        assert_eq!(haze.clock_align, ClockAlign::Start);
        assert_eq!(haze.unread_anchor, UnreadDotAnchor::TargetCorner);

        assert!(ios.glass, "iOS is the glass theme");
        assert!(!ios.grain);
        assert_eq!(ios.body, tokens::BAR_GLASS_BODY);
        assert_eq!(ios.on_accent, tokens::TEXT_PRIMARY);

        assert!(!material.glass && !material.grain);
        assert_eq!(material.body, tokens::BAR_MATERIAL_BODY);
        assert_eq!(material.segment, tokens::MATERIAL_CONTAINER);
        assert_eq!(material.chip, tokens::MATERIAL_CONTAINER_LOW);
        assert_eq!(material.on_accent, tokens::MATERIAL_ON_PRIMARY);
        assert_eq!(material.gap, tokens::BAR_MATERIAL_GAP);
        assert_eq!(material.padding, tokens::BAR_MATERIAL_GUTTER);
        assert_eq!(material.radius, tokens::BAR_MATERIAL_RADIUS);

        assert!(haze.grain, "Haze draws its static grain");
        assert_eq!(haze.body, tokens::BAR_HAZE_BODY);
        assert_eq!(haze.gap, tokens::BAR_HAZE_GAP);
        assert_eq!(haze.padding, tokens::BAR_HAZE_GUTTER);

        // Nothing: two opaque capsules of 36 pt plates, red state marks and the
        // quiet hairline tray geometry.
        assert_eq!(nothing.height, tokens::BAR_NOTHING_HEIGHT);
        assert_eq!(nothing.height, 46.0, "Nothing capsule height");
        assert_eq!(nothing.radius, tokens::BAR_NOTHING_RADIUS);
        assert_eq!(nothing.radius, 23.0, "Nothing capsule radius");
        assert_eq!(nothing.tile_size, tokens::NOTHING_PLATE);
        assert_eq!(nothing.tile_size, 36.0, "Nothing plate size");
        assert_eq!(nothing.button_height, tokens::NOTHING_PLATE);
        assert_eq!(nothing.tile_radius, tokens::NOTHING_PLATE_RADIUS);
        assert_eq!(nothing.tile_radius, 18.0, "Nothing plate radius");
        assert_eq!(nothing.icon_size, tokens::BAR_NOTHING_ICON);
        assert_eq!(nothing.gap, tokens::NOTHING_BAR_GAP);
        assert_eq!(nothing.padding, tokens::NOTHING_BAR_GUTTER);
        assert_eq!(nothing.body, tokens::NOTHING_BODY);
        assert_eq!(nothing.body.a, 0.96, "the capsule is deep black glass");
        assert_eq!(nothing.rim, tokens::NOTHING_HAIRLINE);
        assert_eq!(nothing.chip, tokens::NOTHING_GLASS);
        assert_eq!(
            (nothing.chip.r, nothing.chip.g, nothing.chip.b),
            (1.0, 1.0, 1.0)
        );
        assert_eq!(nothing.chip.a, 0.07);
        assert_eq!(nothing.hover, tokens::NOTHING_HOVER);
        assert_eq!(nothing.press, tokens::NOTHING_PRESS);
        assert_eq!(nothing.clock_text, tokens::NOTHING_CLOCK_TEXT);
        assert_eq!(nothing.date_text, tokens::NOTHING_DATE_TEXT);
        assert_eq!(nothing.date_style, BarDateStyle::CompactUpper);
        assert_eq!(nothing.live, tokens::NOTHING_ACCENT);
        assert_eq!(nothing.tray_target, tokens::NOTHING_TRAY_TARGET);
        assert_eq!(nothing.tray_height, tokens::BAR_NOTHING_HEIGHT);
        assert_eq!(nothing.tray_glyph, tokens::NOTHING_TRAY_GLYPH);
        assert_eq!(nothing.tray_gap, tokens::NOTHING_TRAY_GAP);
        assert_eq!(nothing.tray_section_gap, tokens::NOTHING_TRAY_SECTION_GAP);
        assert_eq!(nothing.tray_padding, 0.0);
        assert_eq!(nothing.clock_width, tokens::NOTHING_CLOCK_WIDTH);
        assert_eq!(nothing.clock_width, 84.0);
        assert_eq!(nothing.clock_align, ClockAlign::Center);
        assert_eq!(nothing.unread_anchor, UnreadDotAnchor::GlyphCorner);
        assert_eq!(nothing.show_desktop_width, tokens::BAR_SHOW_DESKTOP_WIDTH);
        assert_eq!(nothing.battery_live, tokens::NOTHING_TEXT);
        assert_ne!(nothing.battery_live, tokens::ACCENT_GREEN);
        assert_eq!(nothing.unread_dot, tokens::NOTHING_ACCENT);
        assert_eq!(nothing.unread_size, tokens::NOTHING_UNREAD_DOT);
        assert_eq!(nothing.unread_inset, tokens::NOTHING_UNREAD_INSET);
        assert_eq!(nothing.unread_ink, Some(tokens::NOTHING_TEXT));
        assert_ne!(nothing.body, material.body);
    }

    #[test]
    fn the_legacy_material_clock_is_sans_and_its_date_is_label_medium() {
        use crate::tokens;
        let material = ThemeTokens::for_theme(Theme::Material).bar();
        assert_eq!(material.clock_text, tokens::M3E_LABEL_LARGE);
        assert_eq!(material.date_text, tokens::M3E_LABEL_MEDIUM);
        assert_eq!(material.date_style, BarDateStyle::Compact);
        assert_ne!(
            material.clock_text.family,
            tokens::BAR_CLOCK_TEXT.family,
            "the Material bar clock is never the mono face"
        );
        for theme in [Theme::Ios, Theme::Haze] {
            let bar = ThemeTokens::for_theme(theme).bar();
            assert_eq!(
                bar.date_text,
                tokens::BAR_DATE_TEXT,
                "{theme:?} keeps its measured date face"
            );
            assert_eq!(bar.date_style, BarDateStyle::Full);
        }
        let nothing = ThemeTokens::for_theme(Theme::Nthing).bar();
        assert_eq!(nothing.clock_text, tokens::NOTHING_CLOCK_TEXT);
        assert_eq!(nothing.date_text, tokens::NOTHING_DATE_TEXT);
        assert_eq!(nothing.date_style, BarDateStyle::CompactUpper);
    }

    #[test]
    fn bar_accent_is_the_live_accent_and_nothing_keeps_its_red() {
        let accent = crate::srgb8(0xF2, 0xB4, 0x4C);
        let haze = ThemeTokens::for_accent(Theme::Haze, accent, false).bar();
        assert_eq!(
            haze.accent,
            ThemeTokens::for_accent(Theme::Haze, accent, false).accent
        );
        assert_ne!(haze.accent, crate::tokens::HAZE_ACCENT);

        let nothing = ThemeTokens::for_accent(Theme::Nthing, accent, false).bar();
        assert_eq!(nothing.accent, accent, "a custom accent drives Nothing");
        assert_eq!(
            nothing.live, accent,
            "the live mark follows the custom accent"
        );
        let default_nothing = ThemeTokens::for_theme(Theme::Nthing).bar();
        assert_eq!(
            default_nothing.live,
            crate::tokens::NOTHING_ACCENT,
            "the default Nothing bar keeps its signature red live mark"
        );
        for theme in [Theme::Ios, Theme::Material, Theme::Haze, Theme::Nthing] {
            let tokens = ThemeTokens::for_accent(theme, accent, false);
            let bar = tokens.bar();
            assert_eq!(bar.accent, tokens.accent, "{theme:?} bar accent");
            assert_eq!(bar.live, tokens.accent, "{theme:?} bar live mark");
        }
    }

    #[test]
    fn nothing_bar_motion_matches_the_ios_dock() {
        use crate::tokens;
        let nothing = ThemeTokens::for_theme(Theme::Nthing).bar();
        let ios = ThemeTokens::for_theme(Theme::Ios).bar();
        assert_eq!(nothing.hover_motion, ios.hover_motion);
        assert_eq!(nothing.press_motion, ios.press_motion);
        assert_eq!(nothing.magnify_motion, ios.magnify_motion);
        assert_ne!(nothing.hover_motion, tokens::NOTHING_FADE);
        assert_ne!(nothing.magnify_motion, tokens::NOTHING_FADE);
    }

    #[test]
    fn custom_accent_propagates_through_every_token_family_for_all_themes() {
        use crate::tokens;
        let rose = crate::srgb8(0xF4, 0x3F, 0x5E);
        for custom in [rose, tokens::ACCENT_BLUE] {
            // iOS takes the resolved accent unchanged on every accent role.
            let plain = ThemeTokens::for_theme(Theme::Ios);
            let ios = ThemeTokens::for_accent(Theme::Ios, custom, false);
            assert_eq!(ios.accent, custom);
            let bar = ios.bar();
            assert_eq!(bar.live, custom);
            assert_eq!(
                bar.battery_live,
                tokens::ACCENT_GREEN,
                "charging stays semantic green"
            );
            assert_eq!(bar.unread_dot, tokens::ACCENT_RED, "unread stays alert red");
            let island = ios.islands();
            assert_eq!(island.accent, custom);
            assert_eq!(
                island.indicator,
                tokens::TRANSPARENT,
                "the iOS glass tile keeps its clear indicator box"
            );
            assert_eq!(island.plate, plain.islands().plate);
            let panel = ios.panel();
            assert_eq!(panel.quick.slider_fill, custom);
            assert_eq!(panel.quick.slider_ink_on, tokens::PILL_INK);
            assert_eq!(panel.quick.tile_on_ink, Some(custom));
            assert_eq!(
                panel.quick.tile_on_fill,
                Some(custom.alpha(tokens::BAR_CONTROL_ON_WASH_ALPHA))
            );
            assert_eq!(
                panel.quick.tile_circle_on_fill,
                custom.alpha(tokens::BAR_CONTROL_CIRCLE_WASH_ALPHA)
            );
            assert_eq!(panel.quick.status_strip_active_ink, custom);
            assert_eq!(
                panel.quick.battery_charging_ink,
                tokens::ACCENT_GREEN,
                "iOS charging stays semantic green"
            );
            assert_eq!(panel.chip_fill, custom.alpha(tokens::BAR_CHIP_FILL.a));
            assert_eq!(panel.chip_ink, custom);
            assert_eq!(panel.device.active_ink, custom);
            assert_eq!(panel.preview.focus, custom);
            assert_eq!(panel.focus_ring_color, None, "iOS keeps Rune's live ring");
            assert_eq!(panel.surface, plain.panel().surface);

            // Material keeps its bright floor; solid roles read the resolved
            // accent and tonal containers rotate their measured hue.
            let plain = ThemeTokens::for_theme(Theme::Material);
            let mat = ThemeTokens::for_accent(Theme::Material, custom, false);
            let expected = mat.accent;
            assert_ne!(expected, tokens::MATERIAL_SECONDARY);
            let container = tokens::accent_tone(
                expected,
                tokens::MATERIAL_SECONDARY,
                tokens::MATERIAL_PRIMARY_CONTAINER,
            );
            let on_container = tokens::accent_tone(
                expected,
                tokens::MATERIAL_SECONDARY,
                tokens::MATERIAL_ON_PRIMARY_CONTAINER,
            );
            assert_ne!(container, tokens::MATERIAL_PRIMARY_CONTAINER);
            let bar = mat.bar();
            assert_eq!(bar.live, expected);
            assert_eq!(bar.battery_live, tokens::ACCENT_GREEN);
            assert_eq!(bar.unread_dot, tokens::ACCENT_RED);
            let island = mat.islands();
            assert_eq!(island.accent, expected);
            assert_eq!(island.indicator, tokens::M3E_DOCK_CHIP);
            assert_eq!(island.indicator_ink, tokens::M3E_DOCK_ON_SURFACE);
            assert_eq!(island.plate, tokens::M3E_DOCK_GLASS);
            let panel = mat.panel();
            assert_eq!(panel.focus_ring_color, Some(expected));
            assert_eq!(panel.clear_ink, expected);
            assert_eq!(panel.quick.slider_fill, expected);
            assert_eq!(panel.quick.slider_ink_on, tokens::MATERIAL_ON_PRIMARY);
            assert_eq!(panel.quick.status_strip_active_ink, expected);
            assert_eq!(panel.quick.battery_charging_ink, expected);
            assert_eq!(panel.quick.tile_on_fill, Some(container));
            assert_eq!(panel.quick.tile_on_ink, Some(on_container));
            assert_eq!(
                panel.quick.tile_hover_on,
                tokens::state_layer(container, on_container, tokens::MATERIAL_STATE_HOVER)
            );
            assert_eq!(panel.chip_fill, container);
            assert_eq!(panel.chip_ink, on_container);
            assert_eq!(panel.calendar.today_disc_fill, Some(container));
            assert_eq!(panel.calendar.today_disc_ink, on_container);
            assert_eq!(panel.calendar.active_fill, container);
            assert_eq!(panel.calendar.active_ink, Some(on_container));
            assert_eq!(panel.preview.focus, expected);
            assert_eq!(panel.device.toggle_on_fill, expected);
            assert_eq!(panel.device.button_fill, expected);
            assert_eq!(panel.device.active_ink, expected);
            assert_eq!(panel.search.focus_ring_color, Some(expected));
            assert_eq!(panel.surface, plain.panel().surface, "the page stays fixed");
            assert_ne!(panel.chip_fill, plain.panel().chip_fill);

            // Nothing takes the custom accent raw and flips accent ink by contrast.
            let plain = ThemeTokens::for_theme(Theme::Nthing);
            let nothing = ThemeTokens::for_accent(Theme::Nthing, custom, true);
            assert_eq!(nothing.accent, custom);
            let on_accent = tokens::accent_ink(custom, tokens::NOTHING_BODY, tokens::NOTHING_TEXT);
            let bar = nothing.bar();
            assert_eq!(bar.live, custom);
            assert_eq!(bar.battery_live, tokens::NOTHING_TEXT);
            assert_eq!(bar.unread_dot, tokens::NOTHING_ACCENT);
            let island = nothing.islands();
            assert_eq!(island.accent, custom);
            assert_eq!(island.plate, plain.islands().plate);
            let panel = nothing.panel();
            assert_eq!(panel.chip_fill, custom);
            assert_eq!(panel.chip_ink, on_accent);
            assert_eq!(panel.calendar.today_disc_fill, Some(custom));
            assert_eq!(panel.calendar.today_disc_ink, on_accent);
            assert_eq!(panel.calendar.active_fill, custom);
            assert_eq!(panel.calendar.active_ink, Some(on_accent));
            assert_eq!(panel.quick.slider_fill, tokens::NOTHING_TEXT);
            assert_eq!(panel.quick.slider_ink_on, tokens::NOTHING_BODY);
            assert_eq!(panel.quick.slider_ink_off, tokens::NOTHING_TEXT);
            assert_eq!(panel.device.active_ink, custom);
            assert_eq!(panel.preview.focus, custom);
            assert_eq!(panel.surface, plain.panel().surface);
            assert_eq!(panel.surface, tokens::NOTHING_BODY);
            assert_eq!(panel.focus_ring_color, Some(tokens::NOTHING_TEXT));
            assert_eq!(panel.state_hover, plain.panel().state_hover);

            // Haze keeps its bright floor; washes rotate hue from the teal tone.
            let plain = ThemeTokens::for_theme(Theme::Haze);
            let haze = ThemeTokens::for_accent(Theme::Haze, custom, false);
            let expected = haze.accent;
            assert_ne!(expected, tokens::HAZE_ACCENT);
            let teal = tokens::accent_tone(expected, tokens::HAZE_ACCENT, tokens::HAZE_TEAL);
            let teal_hover =
                tokens::accent_tone(expected, tokens::HAZE_ACCENT, tokens::HAZE_TEAL_HOVER);
            assert_ne!(teal, tokens::HAZE_TEAL);
            let bar = haze.bar();
            assert_eq!(bar.live, expected);
            assert_eq!(bar.battery_live, tokens::ACCENT_GREEN);
            assert_eq!(bar.unread_dot, tokens::ACCENT_RED);
            let island = haze.islands();
            assert_eq!(island.accent, expected);
            assert_eq!(island.indicator, expected);
            assert_eq!(
                island.state_focus,
                teal.alpha(crate::haze_tokens::ISLAND_FOCUS_ALPHA)
            );
            assert_eq!(island.state_press, crate::haze_tokens::ISLAND_PRESS);
            assert_eq!(island.state_hover, crate::haze_tokens::ISLAND_HOVER);
            let panel = haze.panel();
            assert_eq!(panel.focus_ring_color, Some(expected));
            assert_eq!(panel.state_focus, teal);
            assert_eq!(panel.state_press, teal_hover);
            assert_eq!(panel.quick.slider_fill, expected);
            assert_eq!(panel.quick.slider_ink_on, tokens::PILL_INK);
            assert_eq!(panel.quick.battery_charging_ink, expected);
            assert_eq!(panel.quick.status_strip_active_ink, expected);
            assert_eq!(panel.quick.tile_on_fill, Some(teal));
            assert_eq!(panel.quick.tile_circle_on_fill, teal);
            assert_eq!(panel.quick.tile_hover_on, teal_hover);
            assert_eq!(panel.chip_fill, teal);
            assert_eq!(panel.calendar.today_disc_fill, Some(expected));
            assert_eq!(panel.calendar.active_fill, teal);
            assert_eq!(panel.calendar.selected_ring_ink, expected);
            assert_eq!(panel.preview.focus, expected);
            assert_eq!(panel.search.focus_ring_color, Some(expected));
            assert_eq!(panel.device.active_ink, expected);
            assert_eq!(panel.device.button_fill, teal);
            assert_eq!(panel.device.toggle_on_fill, teal);
            assert_eq!(panel.surface, plain.panel().surface, "the page stays fixed");
            assert_ne!(panel.chip_fill, plain.panel().chip_fill);
        }
    }

    #[test]
    fn ios_island_tokens_match_todays_constants() {
        use crate::tokens;
        let island = IslandTokens::ios();
        assert_eq!(island.plate, crate::ios_tokens::IOS_GLASS_FALLBACK);
        assert_eq!(island.plate_radius, tokens::BAR_ISLAND_RADIUS);
        assert_eq!(island.plate_height, tokens::BAR_ISLAND_HEIGHT);
        assert_eq!(island.middle_height, tokens::BAR_ISLAND_MIDDLE_HEIGHT);
        assert_eq!(island.pad, tokens::BAR_ISLAND_PAD);
        assert_eq!(island.margin, tokens::BAR_ISLAND_MARGIN);
        assert_eq!(island.space, tokens::BAR_ISLAND_SPACE);
        assert_eq!(island.gap, tokens::BAR_ISLAND_GAP);
        assert_eq!(island.slot, tokens::BAR_ISLAND_TILE);
        assert_eq!(island.slot_height, tokens::BAR_ISLAND_TILE);
        assert_eq!(island.slot_radius, tokens::BAR_ISLAND_TILE_RADIUS);
        assert_eq!(island.indicator_width, tokens::BAR_ISLAND_TILE);
        assert_eq!(island.indicator_height, tokens::BAR_ISLAND_TILE);
        assert_eq!(island.indicator, tokens::TRANSPARENT);
        assert_eq!(island.indicator_ink, tokens::TEXT_PRIMARY);
        assert_eq!(island.state_hover, crate::ios_tokens::IOS_CARD_FILL);
        assert_eq!(island.state_focus, crate::ios_tokens::IOS_CARD_FILL);
        assert_eq!(island.state_press, crate::ios_tokens::IOS_CARD_FILL);
        assert_eq!(island.state_drag, crate::ios_tokens::IOS_CARD_FILL);
        assert_eq!(island.icon, tokens::BAR_ISLAND_ICON);
        assert_eq!(island.dot, tokens::BAR_ISLAND_DOT);
        assert_eq!(island.dot_inset, tokens::BAR_ISLAND_DOT_INSET);
        assert_eq!(island.clock_width, tokens::BAR_ISLAND_CLOCK_WIDTH);
        assert_eq!(island.clock_width, 96.0);
        assert_eq!(island.right_width, 288.0);
        assert_eq!(island.right_secondary_width, 164.0);
        assert_eq!(island.clock_text, tokens::BAR_ISLAND_CLOCK_TIME_TEXT);
        assert_eq!(island.date_text, tokens::BAR_ISLAND_CLOCK_DATE_TEXT);
        assert_eq!(island.tray_target, tokens::BAR_ISLAND_TRAY_TARGET);
        assert_eq!(island.tray_gap, tokens::BAR_ISLAND_TRAY_GAP);
        assert_eq!(island.left_width, tokens::BAR_ISLAND_LEFT_WIDTH);
        assert_eq!(island.right_width, tokens::BAR_ISLAND_RIGHT_WIDTH);
        assert_eq!(
            island.right_secondary_width,
            tokens::BAR_ISLAND_SECONDARY_RIGHT_WIDTH
        );
        assert_eq!(island.middle_min, tokens::BAR_ISLAND_MIDDLE_MIN);
        assert_eq!(island.app_gap, tokens::BAR_ISLAND_APP_GAP);
        assert_eq!(
            ThemeTokens::for_theme(Theme::Ios).islands(),
            island,
            "iOS keeps the measured iOS glass anatomy at its default accent"
        );
        assert_eq!(
            ThemeTokens::for_theme(Theme::Nthing).islands(),
            IslandTokens::ios_with_accent(tokens::NOTHING_ACCENT),
            "Nothing keeps the iOS glass anatomy with its signature red accent"
        );
        assert_eq!(island.accent, tokens::ACCENT_CYAN);
        assert_ne!(
            ThemeTokens::for_theme(Theme::Material).islands(),
            island,
            "Material paints its own tonal plates"
        );
        assert_ne!(
            ThemeTokens::for_theme(Theme::Haze).islands(),
            island,
            "Haze paints its own sheet plates"
        );
        assert!(Theme::Ios.uses_islands());
        assert!(Theme::Material.uses_islands());
        assert!(Theme::Haze.uses_islands());
        assert!(!Theme::Nthing.uses_islands());
    }

    #[test]
    fn haze_island_tokens_match_the_spec() {
        use crate::tokens;
        let island = IslandTokens::haze(tokens::HAZE_ACCENT);
        assert_eq!(island.plate, tokens::HAZE_PAGE);
        assert_eq!(island.plate_radius, tokens::HAZE_ISLAND_RADIUS);
        assert_eq!(island.plate_radius, 16.0);
        assert_eq!(island.plate_height, tokens::HAZE_ISLAND_HEIGHT);
        assert_eq!(island.plate_height, 48.0);
        assert_eq!(island.middle_height, tokens::HAZE_ISLAND_MIDDLE_HEIGHT);
        assert_eq!(island.middle_height, 48.0);
        assert_eq!(island.pad, tokens::HAZE_ISLAND_PAD);
        assert_eq!(island.pad, 8.0);
        assert_eq!(island.margin, tokens::HAZE_ISLAND_MARGIN);
        assert_eq!(island.margin, 8.0);
        assert_eq!(island.space, tokens::HAZE_ISLAND_SPACE);
        assert_eq!(island.space, 8.0);
        assert_eq!(island.gap, tokens::HAZE_ISLAND_GAP);
        assert_eq!(island.gap, 6.0);
        assert_eq!(island.slot, tokens::HAZE_ISLAND_SLOT);
        assert_eq!(island.slot, 40.0);
        assert_eq!(island.slot_height, tokens::HAZE_ISLAND_SLOT_HEIGHT);
        assert_eq!(island.slot_height, 40.0);
        assert_eq!(island.slot_radius, tokens::HAZE_ISLAND_SLOT_RADIUS);
        assert_eq!(island.slot_radius, 12.0);
        assert_eq!(island.indicator_width, tokens::HAZE_ISLAND_INDICATOR_WIDTH);
        assert_eq!(island.indicator_width, 14.0);
        assert_eq!(
            island.indicator_height,
            tokens::HAZE_ISLAND_INDICATOR_HEIGHT
        );
        assert_eq!(island.indicator_height, 2.0);
        assert_eq!(island.indicator, tokens::HAZE_ACCENT);
        assert_eq!(island.indicator_ink, tokens::TEXT_PRIMARY);
        assert_eq!(island.state_hover, crate::haze_tokens::ISLAND_HOVER);
        assert_eq!(
            island.state_focus,
            tokens::HAZE_TEAL.alpha(crate::haze_tokens::ISLAND_FOCUS_ALPHA)
        );
        assert_eq!(island.state_press, crate::haze_tokens::ISLAND_PRESS);
        assert_eq!(island.state_drag, crate::haze_tokens::ISLAND_DRAG);
        assert!(island.state_hover.a < 0.5);
        assert!(island.state_focus.a < 0.5);
        assert!(island.state_press.a < 0.5);
        assert_eq!(island.icon, tokens::HAZE_ISLAND_ICON);
        assert_eq!(island.icon, 26.0);
        assert_eq!(island.dot, tokens::HAZE_ISLAND_DOT);
        assert_eq!(island.dot, 3.0);
        assert_eq!(island.dot_inset, tokens::HAZE_ISLAND_DOT_INSET);
        assert_eq!(island.dot_inset, 4.0);
        assert_eq!(island.clock_width, tokens::HAZE_ISLAND_CLOCK_WIDTH);
        assert_eq!(island.clock_width, 84.0);
        assert_eq!(island.right_width, 284.0);
        assert_eq!(island.right_secondary_width, 140.0);
        assert_eq!(island.clock_text, tokens::HAZE_ISLAND_CLOCK_TEXT);
        assert_eq!(island.date_text, tokens::HAZE_CAPTION_TEXT);
        assert_eq!(island.tray_target, tokens::HAZE_ISLAND_TRAY_TARGET);
        assert_eq!(island.tray_target, 32.0);
        assert_eq!(island.tray_gap, tokens::HAZE_ISLAND_TRAY_GAP);
        assert_eq!(island.tray_gap, 4.0);
        assert_eq!(island.left_width, tokens::HAZE_ISLAND_LEFT_WIDTH);
        assert_eq!(island.left_width, 282.0);
        assert_eq!(island.right_width, tokens::HAZE_ISLAND_RIGHT_WIDTH);
        assert_eq!(island.right_width, 284.0);
        assert_eq!(
            island.right_secondary_width,
            tokens::HAZE_ISLAND_RIGHT_SECONDARY_WIDTH
        );
        assert_eq!(island.right_secondary_width, 140.0);
        assert_eq!(island.middle_min, tokens::HAZE_ISLAND_MIDDLE_MIN);
        assert_eq!(island.middle_min, 120.0);
        assert_eq!(island.app_gap, tokens::HAZE_ISLAND_APP_GAP);
        assert_eq!(island.app_gap, 4.0);
        assert_eq!(tokens::HAZE_ISLAND_FULL_DISPLAY, 760.0);
        assert_eq!(tokens::HAZE_ISLAND_NARROW_DISPLAY, 460.0);
        assert_eq!(tokens::HAZE_ISLAND_SEARCH_WIDTH, 220.0);
        assert_eq!(tokens::HAZE_ISLAND_SEARCH_HEIGHT, 40.0);
        assert_eq!(tokens::HAZE_ISLAND_SEARCH_RADIUS, 12.0);
        assert_eq!(tokens::HAZE_ISLAND_START_LOGO, 20.0);
        assert_eq!(tokens::HAZE_ISLAND_TRAY_GLYPH, 20.0);
        assert_eq!(
            tokens::HAZE_ISLAND_PAD
                + tokens::HAZE_ISLAND_SLOT
                + tokens::HAZE_ISLAND_GAP
                + tokens::HAZE_ISLAND_SEARCH_WIDTH
                + tokens::HAZE_ISLAND_PAD,
            island.left_width,
            "the left plate is pad + Start + gap + field + pad"
        );
        assert_eq!(
            tokens::HAZE_ISLAND_PAD
                + 5.0 * tokens::HAZE_ISLAND_TRAY_TARGET
                + 4.0 * tokens::HAZE_ISLAND_TRAY_GAP
                + island.space
                + island.clock_width
                + tokens::HAZE_ISLAND_PAD,
            island.right_width,
            "the right plate is pad + five targets + clock + pad"
        );
        assert_eq!(
            tokens::HAZE_ISLAND_PAD
                + tokens::HAZE_ISLAND_TRAY_TARGET
                + island.space
                + island.clock_width
                + tokens::HAZE_ISLAND_PAD,
            island.right_secondary_width,
            "the secondary plate keeps only the bell and the clock"
        );

        // Default Haze uses the bright reference cyan; a live accent rotates
        // the underline and the focus ring through the same ThemeTokens value.
        let plain = ThemeTokens::for_theme(Theme::Haze);
        assert_eq!(plain.accent, tokens::HAZE_ACCENT);
        assert_eq!(plain.accent.hex(), "#7fe2deff");
        assert_eq!(tokens::HAZE_ACCENT_RGB, [0x7F, 0xE2, 0xDE]);
        assert_eq!(plain.islands().indicator, tokens::HAZE_ACCENT);
        let live = crate::srgb8(0xF2, 0xB4, 0x4C);
        let tinted = ThemeTokens::for_accent(Theme::Haze, live, false);
        assert_eq!(tinted.islands().indicator, tinted.accent);
        assert_eq!(tinted.panel().focus_ring_color, Some(tinted.accent));
    }

    #[test]
    fn power_menu_tokens_match_the_design() {
        use crate::tokens;
        let ios = PowerMenuTokens::ios();
        assert_eq!(ios.width, tokens::BAR_POWER_MENU_WIDTH);
        assert_eq!(ios.width, 220.0);
        assert_eq!(ios.radius, tokens::BAR_MENU_RADIUS);
        assert_eq!(ios.radius, 12.0);
        assert_eq!(ios.padding, 8.0);
        assert_eq!(ios.item, tokens::BAR_POWER_MENU_ITEM);
        assert_eq!(ios.item, 40.0);
        assert_eq!(ios.item_gap, tokens::BAR_LABEL_GAP);
        assert_eq!(ios.item_gap, 2.0);
        assert_eq!(ios.item_radius, tokens::BAR_ISLAND_TILE_RADIUS);
        assert_eq!(ios.glyph, tokens::BAR_JUMP_GLYPH);
        assert_eq!(ios.glyph, 16.0);
        assert_eq!(ios.text, tokens::BAR_PANEL_TITLE_TEXT);
        assert_eq!(ios.text.size, 13.0);
        assert_eq!(ios.text.weight, 600.0);
        assert_eq!(ios.reason_h, tokens::BAR_POWER_MENU_REASON_HEIGHT);
        assert_eq!(ios.reason_h, 32.0);
        assert_eq!(ios.surface, None);
        let base = ios.padding * 2.0 + ios.item * 4.0 + ios.item_gap * 3.0;
        assert_eq!(base, 182.0, "the four-row iOS power menu is 182 pt high");
        assert_eq!(
            ios.padding * 2.0 + ios.item * 4.0 + ios.item_gap * 3.0 + ios.reason_h,
            214.0,
            "plus the 32 pt unavailable reason row"
        );

        let material = PowerMenuTokens::material();
        assert_eq!(material.width, tokens::M3E_MENU_WIDTH);
        assert_eq!(material.width, 200.0);
        assert_eq!(material.radius, tokens::M3E_MENU_RADIUS);
        assert_eq!(material.radius, 16.0);
        assert_eq!(material.padding, tokens::M3E_MENU_PADDING);
        assert_eq!(material.padding, 8.0);
        assert_eq!(material.item, tokens::M3E_MENU_ITEM_H);
        assert_eq!(material.item, 48.0);
        assert_eq!(material.item_gap, tokens::M3E_ROW_GAP);
        assert_eq!(material.item_radius, tokens::M3E_MENU_RADIUS);
        assert_eq!(material.item_radius, 16.0);
        assert_eq!(material.glyph, tokens::M3E_ICON);
        assert_eq!(material.text, tokens::M3E_LABEL_LARGE);
        assert_eq!(
            material.padding * 2.0 + material.item * 4.0 + material.item_gap * 3.0,
            220.0
        );
        assert_eq!(
            material.radius, 16.0,
            "Material menus use the 16 pt large shape"
        );
        assert_eq!(
            material.surface,
            Some(tokens::MATERIAL_SURFACE_CONTAINER_LOW)
        );
        assert!(!material.unavailable_suffix);
        assert!(ios.unavailable_suffix);

        let nothing = PowerMenuTokens::nothing();
        assert_eq!(nothing.width, tokens::NOTHING_POWER_WIDTH);
        assert_eq!(nothing.radius, tokens::NOTHING_RADIUS_PANEL);
        assert_eq!(nothing.item, tokens::NOTHING_POWER_ROW);
        assert_eq!(nothing.item_gap, 0.0);
        assert_eq!(nothing.surface, Some(tokens::NOTHING_BODY));

        let haze = PowerMenuTokens::haze();
        assert_eq!(haze.width, tokens::HAZE_PANEL_POWER_WIDTH);
        assert_eq!(haze.radius, tokens::HAZE_MENU_RADIUS);
        assert_eq!(haze.item, tokens::HAZE_PANEL_POWER_ROW);
        assert_eq!(haze.item_gap, tokens::HAZE_MENU_ITEM_GAP);
        assert_eq!(haze.surface, Some(tokens::HAZE_PAGE));
    }

    #[test]
    fn account_menu_tokens_match_the_design() {
        use crate::tokens;
        let ios = AccountMenuTokens::ios();
        assert_eq!(ios.width, tokens::BAR_ACCOUNT_MENU_WIDTH);
        assert_eq!(ios.width, 260.0);
        assert_eq!(ios.radius, tokens::BAR_MENU_RADIUS);
        assert_eq!(ios.radius, 12.0);
        assert_eq!(ios.padding, tokens::BAR_PANEL_GAP);
        assert_eq!(ios.padding, 8.0);
        assert_eq!(ios.header, tokens::BAR_ACCOUNT_MENU_HEADER);
        assert_eq!(ios.header, 24.0);
        assert_eq!(ios.header_text, tokens::BAR_PANEL_TITLE_TEXT);
        assert_eq!(ios.item, tokens::BAR_POWER_MENU_ITEM);
        assert_eq!(ios.item, 40.0);
        assert_eq!(ios.item_gap, tokens::BAR_LABEL_GAP);
        assert_eq!(ios.item_gap, 2.0);
        assert_eq!(ios.item_radius, tokens::BAR_ISLAND_TILE_RADIUS);
        assert_eq!(ios.glyph, tokens::BAR_JUMP_GLYPH);
        assert_eq!(ios.glyph, 16.0);
        assert_eq!(ios.text, tokens::BAR_PANEL_TITLE_TEXT);
        assert_eq!(ios.surface, None);
        assert_eq!(
            ios.padding * 2.0 + ios.header + ios.item * 3.0 + ios.item_gap * 3.0,
            166.0,
            "the three-row iOS account menu is 166 pt high"
        );
        assert_eq!(PanelTokens::ios().account_menu, ios);

        let material = AccountMenuTokens::material();
        assert_eq!(material.width, tokens::M3E_ACCOUNT_MENU_WIDTH);
        assert_eq!(material.width, 280.0);
        assert_eq!(material.radius, tokens::M3E_MENU_RADIUS);
        assert_eq!(material.padding, tokens::M3E_MENU_PADDING);
        assert_eq!(material.header, tokens::M3E_MENU_TITLE);
        assert_eq!(material.header_text, tokens::M3E_LABEL_LARGE);
        assert_eq!(material.item, tokens::M3E_MENU_ITEM_H);
        assert_eq!(material.item, 48.0);
        assert_eq!(material.item_gap, tokens::M3E_ROW_GAP);
        assert_eq!(material.item_radius, tokens::M3E_MENU_RADIUS);
        assert_eq!(material.glyph, tokens::M3E_ICON);
        assert_eq!(material.text, tokens::M3E_LABEL_LARGE);
        assert_eq!(
            material.surface,
            Some(tokens::MATERIAL_SURFACE_CONTAINER_LOW)
        );
        assert_eq!(
            material.padding * 2.0
                + material.header
                + material.item * 3.0
                + material.item_gap * 3.0,
            192.0,
            "the three-row Material account menu is 192 pt high"
        );
        assert_eq!(PanelTokens::material().account_menu, material);

        let nothing = AccountMenuTokens::nothing();
        assert_eq!(nothing.width, tokens::BAR_ACCOUNT_MENU_WIDTH);
        assert_eq!(nothing.radius, tokens::NOTHING_RADIUS_PANEL);
        assert_eq!(nothing.padding, tokens::NOTHING_POWER_PADDING);
        assert_eq!(nothing.header, tokens::NOTHING_HEADER_HEIGHT);
        assert_eq!(nothing.item, tokens::NOTHING_POWER_ROW);
        assert_eq!(nothing.item_gap, 0.0);
        assert_eq!(nothing.item_radius, tokens::NOTHING_ROW_RADIUS);
        assert_eq!(nothing.glyph, tokens::NOTHING_MENU_GLYPH);
        assert_eq!(nothing.surface, Some(tokens::NOTHING_BODY));
        assert_eq!(PanelTokens::nothing().account_menu, nothing);

        let haze = AccountMenuTokens::haze();
        assert_eq!(haze.width, tokens::BAR_ACCOUNT_MENU_WIDTH);
        assert_eq!(haze.radius, tokens::HAZE_MENU_RADIUS);
        assert_eq!(haze.padding, tokens::HAZE_MENU_PADDING);
        assert_eq!(haze.header, tokens::HAZE_PANEL_HEADER);
        assert_eq!(haze.item, tokens::HAZE_PANEL_POWER_ROW);
        assert_eq!(haze.item_gap, tokens::HAZE_MENU_ITEM_GAP);
        assert_eq!(haze.item_radius, tokens::HAZE_PANEL_ROW_RADIUS);
        assert_eq!(haze.glyph, tokens::HAZE_JUMP_GLYPH);
        assert_eq!(haze.surface, Some(tokens::HAZE_PAGE));
        assert_eq!(PanelTokens::haze(tokens::HAZE_ACCENT).account_menu, haze);
    }

    #[test]
    fn haze_panel_tokens_match_the_spec() {
        use crate::tokens;
        let accent = crate::srgb8(0xF2, 0xB4, 0x4C);
        let panel = PanelTokens::haze(accent);
        let teal = tokens::accent_tone(accent, tokens::HAZE_ACCENT, tokens::HAZE_TEAL);
        let teal_hover = tokens::accent_tone(accent, tokens::HAZE_ACCENT, tokens::HAZE_TEAL_HOVER);
        assert_eq!(panel.surface, tokens::HAZE_PAGE);
        assert_eq!(panel.rim, tokens::PANEL_EDGE_WIDTH);
        assert_eq!(panel.rim, 1.0);
        assert!(panel.shadow);
        assert_eq!(panel.style, PanelStyle::Sheet);
        assert_eq!(panel.rim_style, RimStyle::BorderGradient);
        assert_eq!(panel.body_top, tokens::HAZE_BODY_TOP);
        assert_eq!(panel.body_bottom, tokens::HAZE_BODY_BOTTOM);
        assert_eq!(panel.rim_top, tokens::PANEL_EDGE_TOP);
        assert_eq!(panel.rim_bottom, tokens::PANEL_EDGE_BOTTOM);
        assert_eq!(panel.drop_shadow, tokens::PANEL_DROP_SHADOW);
        assert!(panel.crown);
        assert!(panel.grain);
        assert_eq!(panel.focus_ring_color, Some(accent));
        assert_eq!(panel.panel_motion, PanelMotionKind::Rise);
        assert_eq!(panel.state_hover, tokens::HAZE_HOVER);
        assert_eq!(panel.state_focus, teal);
        assert_eq!(panel.state_press, teal_hover);
        assert_eq!(panel.radius, tokens::HAZE_PANEL_RADIUS);
        assert_eq!(panel.radius, 16.0);
        assert_eq!(panel.padding, tokens::HAZE_PANEL_PADDING);
        assert_eq!(panel.padding, 16.0);
        assert_eq!(panel.gap, tokens::HAZE_PANEL_GAP);
        assert_eq!(panel.gap, 8.0);
        assert_eq!(panel.header, tokens::HAZE_PANEL_HEADER);
        assert_eq!(panel.header, 40.0);
        assert_eq!(panel.section, tokens::HAZE_PANEL_SECTION);
        assert_eq!(panel.section, 24.0);
        assert_eq!(panel.row, tokens::HAZE_PANEL_ROW);
        assert_eq!(panel.row, 40.0);
        assert_eq!(panel.row_radius, tokens::HAZE_PANEL_ROW_RADIUS);
        assert_eq!(panel.row_radius, 12.0);
        assert_eq!(panel.row_icon, tokens::HAZE_PANEL_ROW_ICON);
        assert_eq!(panel.row_icon, 24.0);
        assert_eq!(panel.row_padding, tokens::HAZE_PANEL_ROW_PADDING);
        assert_eq!(panel.row_padding, 8.0);
        assert_eq!(panel.row_label_text, tokens::HAZE_PANEL_LABEL_TEXT);
        assert_eq!(panel.row_label_text.size, 13.0);
        assert_eq!(panel.row_label_text.weight, 650.0);
        assert_eq!(panel.row_detail_text, tokens::HAZE_PANEL_BODY_TEXT);
        assert_eq!(panel.row_detail_text.size, 12.0);
        assert_eq!(panel.row_detail_text.weight, 600.0);
        assert!(panel.row_dedup_detail);
        assert_eq!(panel.list_gap, tokens::HAZE_PANEL_LIST_GAP);
        assert_eq!(panel.list_gap, 8.0);
        assert_eq!(panel.search_row, tokens::HAZE_PANEL_SEARCH_ROW);
        assert_eq!(panel.search_row, 40.0);
        assert_eq!(panel.field, tokens::HAZE_PANEL_FIELD);
        assert_eq!(panel.field, 44.0);
        assert_eq!(panel.field_radius, tokens::HAZE_PANEL_FIELD_RADIUS);
        assert_eq!(panel.field_radius, 12.0);
        assert_eq!(panel.field_fill, tokens::HAZE_RAISED);
        assert_eq!(panel.field_icon, tokens::HAZE_PANEL_FIELD_ICON);
        assert_eq!(panel.field_icon, 18.0);
        assert_eq!(panel.field_gap, tokens::HAZE_PANEL_GAP);
        assert_eq!(panel.menu_radius, tokens::HAZE_MENU_RADIUS);
        assert_eq!(panel.menu_radius, 12.0);
        assert_eq!(panel.menu_width, tokens::HAZE_JUMP_WIDTH);
        assert_eq!(panel.menu_width, 220.0);
        assert_eq!(panel.menu_item, tokens::HAZE_MENU_ITEM);
        assert_eq!(panel.menu_item, 36.0);
        assert_eq!(panel.tile, tokens::HAZE_PANEL_QS_TILE_H);
        assert_eq!(panel.tile, 64.0);
        assert!(panel.slider, "Haze sliders follow pointer drags");
        assert_eq!(panel.focus_ring, tokens::HAZE_PANEL_FOCUS_RING);
        assert_eq!(panel.focus_ring, 2.0);
        assert_eq!(panel.start_width, tokens::HAZE_PANEL_START_WIDTH);
        assert_eq!(panel.start_width, 560.0);
        assert_eq!(panel.start_max_height, tokens::HAZE_PANEL_ROOM_MAX);
        assert_eq!(panel.start_max_height, 680.0);
        assert_eq!(panel.start_min_height, tokens::HAZE_PANEL_START_MIN_HEIGHT);
        assert_eq!(panel.start_min_height, 388.0);
        assert_eq!(panel.search_width, tokens::HAZE_PANEL_SEARCH_WIDTH);
        assert_eq!(panel.search_width, 420.0);
        assert_eq!(panel.search_height, tokens::HAZE_PANEL_SEARCH_MAX_HEIGHT);
        assert_eq!(panel.search_height, 420.0);
        assert_eq!(
            panel.search_min_height,
            tokens::HAZE_PANEL_SEARCH_MIN_HEIGHT
        );
        assert_eq!(panel.search_min_height, 160.0);
        assert_eq!(panel.control_width, tokens::HAZE_PANEL_QS_WIDTH);
        assert_eq!(panel.control_width, 380.0);
        assert_eq!(panel.control_height, tokens::HAZE_PANEL_QS_HEIGHT);
        assert_eq!(panel.control_height, 556.0);
        assert_eq!(panel.notifications_width, tokens::HAZE_PANEL_CENTRE_WIDTH);
        assert_eq!(panel.notifications_width, 380.0);
        assert_eq!(panel.calendar_width, tokens::HAZE_PANEL_CENTRE_WIDTH);
        assert_eq!(panel.calendar_width, 380.0);
        assert_eq!(panel.calendar_height, tokens::HAZE_PANEL_CAL_BLOCK_HEIGHT);
        assert_eq!(panel.calendar_height, 244.0);
        assert_eq!(panel.overflow_width, tokens::HAZE_PANEL_OVERFLOW_WIDTH);
        assert_eq!(panel.overflow_width, 360.0);
        assert_eq!(panel.grid_cell, tokens::HAZE_PANEL_START_CELL_HEIGHT);
        assert_eq!(panel.grid_cell, 80.0);
        assert_eq!(panel.grid_cell_width, tokens::HAZE_PANEL_START_CELL_WIDTH);
        assert!((panel.grid_cell_width - 81.333_33).abs() < 0.01);
        assert_eq!(panel.grid_columns, 6);
        assert_eq!(panel.grid_icon, tokens::HAZE_PANEL_START_ICON);
        assert_eq!(panel.grid_icon, 40.0);
        assert_eq!(panel.grid_gap, tokens::HAZE_PANEL_START_GRID_GAP);
        assert_eq!(panel.grid_gap, 8.0);
        assert_eq!(panel.grid_text, tokens::HAZE_CAPTION_TEXT);
        assert_eq!(panel.grid_text_width, tokens::HAZE_PANEL_START_CELL_WIDTH);
        assert_eq!(panel.recent_height, tokens::HAZE_PANEL_RECENT_HEIGHT);
        assert_eq!(panel.recent_height, 48.0);
        assert_eq!(panel.recent_icon, tokens::HAZE_PANEL_RECENT_ICON);
        assert_eq!(panel.recent_columns, 2);
        assert_eq!(panel.recent_rows_max, tokens::HAZE_PANEL_RECENT_ROWS_MAX);
        assert_eq!(panel.footer, tokens::HAZE_PANEL_FOOTER);
        assert_eq!(panel.footer, 48.0);
        assert_eq!(panel.footer_target, tokens::HAZE_PANEL_FOOTER_TARGET);
        assert_eq!(panel.footer_target, 28.0);
        assert_eq!(panel.start_footer, tokens::HAZE_PANEL_FOOTER);
        assert_eq!(panel.start_footer, panel.footer);
        assert_eq!(panel.more_height, tokens::HAZE_PANEL_MORE_HEIGHT);
        assert_eq!(panel.more_height, 20.0);
        assert_eq!(panel.recent_col_gap, tokens::HAZE_PANEL_GAP);
        assert_eq!(panel.recent_row_gap, tokens::HAZE_PANEL_GAP);
        assert!(panel.footer_gear);
        assert!(panel.avatar_initial);
        assert_eq!(panel.power_menu, PowerMenuTokens::haze());
        assert_eq!(panel.empty, tokens::HAZE_PANEL_EMPTY);
        assert_eq!(panel.title_text, tokens::HAZE_PANEL_TITLE_TEXT);
        assert_eq!(panel.title_text.size, 16.0);
        assert_eq!(panel.title_text.weight, 650.0);
        assert_eq!(panel.label_text, tokens::HAZE_PANEL_LABEL_TEXT);
        assert_eq!(panel.detail_text, tokens::HAZE_PANEL_BODY_TEXT);
        assert_eq!(panel.meta_text, tokens::HAZE_CAPTION_TEXT);
        assert_eq!(panel.section_text, tokens::HAZE_CAPTION_TEXT);
        assert_eq!(panel.field_text, tokens::HAZE_PANEL_LABEL_TEXT);
        assert_eq!(panel.empty_text, tokens::HAZE_PANEL_BODY_TEXT);
        assert!(panel.quote_query);
        assert_eq!(panel.centre_width, tokens::HAZE_PANEL_CENTRE_WIDTH);
        assert_eq!(panel.notification_header, tokens::HAZE_PANEL_SECTION);
        assert_eq!(panel.notification_header, 24.0);
        assert_eq!(
            panel.notification_header_text,
            tokens::HAZE_PANEL_TITLE_TEXT
        );
        assert_eq!(panel.notification_row, tokens::HAZE_PANEL_NOTIFICATION_ROW);
        assert_eq!(panel.notification_row, 56.0);
        assert_eq!(panel.notification_gap, tokens::HAZE_PANEL_NOTIFICATION_GAP);
        assert_eq!(panel.notification_gap, 4.0);
        assert_eq!(
            panel.notification_slack,
            tokens::HAZE_PANEL_NOTIFICATION_SLACK
        );
        assert_eq!(
            panel.notification_row_padding,
            tokens::HAZE_PANEL_NOTIFICATION_PADDING
        );
        assert_eq!(
            panel.notification_min_height,
            tokens::HAZE_PANEL_NOTIFICATIONS_MIN_HEIGHT
        );
        assert_eq!(
            panel.notification_max_height,
            tokens::HAZE_PANEL_NOTIFICATIONS_MAX_HEIGHT
        );
        assert!(!panel.notification_meta_line);
        assert!(panel.notification_icon_plate);
        assert_eq!(
            panel.overflow_max_height,
            tokens::HAZE_PANEL_OVERFLOW_MAX_HEIGHT
        );
        assert!(!panel.empty_note_stretched);
        assert_eq!(panel.clear_height, tokens::HAZE_PANEL_CLEAR_HEIGHT);
        assert_eq!(panel.clear_height, 32.0);
        assert_eq!(panel.clear_radius, tokens::HAZE_PANEL_CLEAR_RADIUS);
        assert_eq!(panel.clear_radius, 16.0);
        assert_eq!(panel.clear_fill, tokens::HAZE_RAISED);
        assert_eq!(panel.clear_text, tokens::HAZE_PANEL_LABEL_TEXT);
        assert_eq!(panel.clear_ink, tokens::TEXT_PRIMARY);
        assert!(panel.clear_motion);
        assert_eq!(panel.chip_h, tokens::HAZE_PANEL_CHIP_HEIGHT);
        assert_eq!(panel.chip_h, 20.0);
        assert_eq!(panel.chip_r, tokens::HAZE_PANEL_CHIP_RADIUS);
        assert_eq!(panel.chip_r, 10.0);
        assert_eq!(panel.chip_fill, teal);
        assert_eq!(panel.chip_ink, tokens::TEXT_PRIMARY);
        assert_eq!(panel.menu_surface, tokens::HAZE_PAGE);
        assert_eq!(panel.disabled_alpha, tokens::HAZE_PANEL_DISABLED_ALPHA);
        assert_eq!(panel.disabled_alpha, 0.38);
        assert_eq!(panel.panel_travel, tokens::HAZE_PANEL_TRAVEL);
        assert_eq!(panel.panel_travel, 8.0);
        assert_eq!(panel.enter_motion, tokens::HAZE_PANEL_ENTER);
        assert_eq!(panel.exit_motion, tokens::HAZE_PANEL_EXIT);
        assert_eq!(
            tokens::HAZE_PANEL_ENTER,
            Curve::tween(0.20, rune::Easing::cubic(0.2, 0.0, 0.0, 1.0))
        );
        assert_eq!(
            tokens::HAZE_PANEL_EXIT,
            Curve::tween(0.14, rune::Easing::cubic(0.4, 0.0, 1.0, 1.0))
        );
        assert_eq!(panel.start_plan, StartPlanKind::FillRoom);
        assert_eq!(panel.fallback_4, tokens::PANEL_FALLBACK_4_WIDTH);
        assert_eq!(panel.fallback_3, tokens::PANEL_FALLBACK_3_WIDTH);

        assert_eq!(panel.quick.columns, tokens::QUICK_TILE_COLUMNS);
        assert_eq!(panel.quick.columns, 2);
        assert_eq!(panel.quick.grid_rows, tokens::QUICK_TILE_ROWS);
        assert_eq!(panel.quick.grid_rows, 3);
        assert_eq!(panel.quick.tile_h, tokens::HAZE_PANEL_QS_TILE_H);
        assert_eq!(panel.quick.tile_h, 64.0);
        assert_eq!(panel.quick.tile_icon, 20.0);
        assert_eq!(panel.quick.tile_icon_action, tokens::QUICK_TILE_ICON_ACTION);
        assert_eq!(panel.quick.tile_icon_action, 40.0);
        assert_eq!(panel.quick.tile_chevron, tokens::QUICK_TILE_CHEVRON);
        assert_eq!(panel.quick.tile_chevron, 14.0);
        assert_eq!(panel.quick.detail_row, tokens::QUICK_DETAIL_ROW);
        assert_eq!(panel.quick.detail_row, 30.0);
        assert_eq!(
            panel.quick.detail_visible_rows,
            tokens::QUICK_DETAIL_VISIBLE_ROWS
        );
        assert_eq!(panel.quick.detail_visible_rows, 5);
        assert_eq!(panel.quick.detail_spring, tokens::QUICK_DETAIL_SPRING);
        assert_eq!(panel.quick.detail_spring.duration, 0.38);
        assert_eq!(panel.quick.status_glyph, tokens::HAZE_JUMP_GLYPH);
        assert_eq!(panel.quick.status_glyph, 16.0);
        assert_eq!(panel.quick.tile_gap, 8.0);
        assert_eq!(panel.quick.status_row, 28.0);
        assert_eq!(panel.quick.tile_radius, 16.0);
        assert_eq!(panel.quick.tile_padding, 12.0);
        assert_eq!(panel.quick.tile_glyph, 20.0);
        assert_eq!(panel.quick.tile_circle, 0.0);
        assert_eq!(panel.quick.tile_on_fill, Some(teal));
        assert_eq!(panel.quick.tile_on_ink, Some(tokens::TEXT_PRIMARY));
        assert_eq!(panel.quick.tile_off_fill, tokens::HAZE_RAISED);
        assert_eq!(panel.quick.tile_disabled_fill, tokens::HAZE_RAISED);
        assert_eq!(panel.quick.tile_disabled_ink, tokens::TEXT_SECONDARY);
        assert_eq!(panel.quick.tile_hover_on, teal_hover);
        assert_eq!(panel.quick.tile_hover_off, tokens::HAZE_HOVER);
        assert!(panel.quick.tile_disable_unavailable);
        assert!(panel.quick.tile_detail_secondary);
        assert!(!panel.quick.tile_wifi_state_glyph);
        assert_eq!(panel.quick.tile_inner_gap, tokens::HAZE_PANEL_GAP);
        assert_eq!(panel.quick.tile_title_text, tokens::HAZE_PANEL_LABEL_TEXT);
        assert_eq!(panel.quick.tile_detail_text, tokens::HAZE_CAPTION_TEXT);
        assert_eq!(panel.quick.tile_off_ink, tokens::TEXT_PRIMARY);
        assert_eq!(panel.quick.tile_circle_on_fill, teal);
        assert_eq!(panel.quick.row_gap, tokens::HAZE_PANEL_GAP);
        assert!(!panel.quick.combine_battery_gear);
        assert_eq!(panel.quick.slider_row, 68.0);
        assert_eq!(
            panel.quick.slider_height,
            tokens::HAZE_PANEL_QS_SLIDER_PILL_H
        );
        assert_eq!(
            panel.quick.slider_radius,
            tokens::HAZE_PANEL_QS_SLIDER_RADIUS
        );
        assert_eq!(panel.quick.slider_pad, tokens::HAZE_PANEL_QS_SLIDER_PAD);
        assert_eq!(panel.quick.slider_style, SliderStyle::Step);
        assert_eq!(panel.quick.slider_fill, accent);
        assert_eq!(panel.quick.slider_track, tokens::HAZE_TRACK);
        assert_eq!(panel.quick.slider_ink_on, tokens::PILL_INK);
        assert_eq!(panel.quick.slider_ink_off, tokens::TEXT_PRIMARY);
        assert_eq!(panel.quick.slider_step_target, tokens::BAR_CONTROL_STEP);
        assert_eq!(panel.quick.slider_gap, tokens::HAZE_ISLAND_GAP);
        assert!(panel.quick.slider_output);
        assert_eq!(panel.quick.battery_row, 40.0);
        assert_eq!(
            panel.quick.status_strip_h,
            tokens::HAZE_PANEL_QS_STATUS_STRIP_H
        );
        assert_eq!(panel.quick.status_strip_h, 40.0);
        assert!(panel.quick.status_strip);
        assert_eq!(
            panel.quick.status_strip_radius,
            tokens::HAZE_PANEL_QS_TILE_RADIUS
        );
        assert_eq!(
            panel.quick.status_strip_padding,
            tokens::HAZE_PANEL_QS_TILE_PADDING
        );
        assert_eq!(
            panel.quick.status_strip_gap,
            tokens::HAZE_PANEL_QS_STATUS_GAP
        );
        assert_eq!(
            panel.quick.status_strip_icon_gap,
            tokens::HAZE_PANEL_QS_STATUS_ICON_GAP
        );
        assert_eq!(panel.quick.status_strip_fill, tokens::HAZE_RAISED);
        assert_eq!(
            panel.quick.status_strip_label_text,
            tokens::HAZE_CAPTION_TEXT
        );
        assert_eq!(
            panel.quick.status_strip_value_text,
            tokens::HAZE_PANEL_LABEL_TEXT
        );
        assert_eq!(
            panel.quick.status_strip_glyph,
            tokens::HAZE_PANEL_QS_TILE_GLYPH
        );
        assert_eq!(panel.quick.status_strip_active_ink, accent);
        assert_eq!(panel.quick.status_strip_known_ink, tokens::TEXT_SECONDARY);
        assert_eq!(
            panel.quick.status_strip_unavailable_ink,
            tokens::TEXT_SECONDARY
        );
        assert_eq!(
            panel.quick.battery_radius,
            tokens::HAZE_PANEL_QS_TILE_RADIUS
        );
        assert_eq!(panel.quick.battery_radius, 16.0);
        assert_eq!(panel.quick.power_row, 0.0);
        assert_eq!(panel.quick.battery_fill, tokens::HAZE_RAISED);
        assert_eq!(panel.quick.battery_charging_ink, accent);
        assert_eq!(
            panel.quick.battery_unavailable_icon_ink,
            tokens::TEXT_SECONDARY
        );
        assert_eq!(
            panel.quick.battery_unavailable_text_ink,
            tokens::TEXT_SECONDARY
        );
        assert_eq!(panel.quick.battery_text, tokens::HAZE_PANEL_BODY_TEXT);

        assert_eq!(panel.media.card_h, tokens::HAZE_PANEL_QS_MEDIA_H);
        assert_eq!(panel.media.card_h, 72.0);
        assert_eq!(panel.media.art, tokens::HAZE_PANEL_QS_MEDIA_ART);
        assert_eq!(panel.media.art, 48.0);
        assert_eq!(panel.media.art_r, 8.0);
        assert_eq!(panel.media.action, 28.0);
        assert_eq!(panel.media.play, 36.0);
        assert_eq!(panel.media.progress, 2.0);
        assert_eq!(panel.media.surface, tokens::HAZE_RAISED);

        assert_eq!(panel.calendar.header, 24.0);
        assert_eq!(panel.calendar.weekday, 16.0);
        assert_eq!(panel.calendar.weeks, 6);
        assert_eq!(panel.calendar.cell_h, 28.0);
        assert_eq!(panel.calendar.cell_r, 12.0);
        assert_eq!(panel.calendar.today, 24.0);
        assert_eq!(panel.calendar.nav, 24.0);
        assert_eq!(panel.calendar.event, 32.0);
        assert_eq!(panel.calendar.gap, 4.0);
        assert_eq!(panel.calendar.week_row, 36.0);
        assert_eq!(panel.calendar.today_row, 72.0);
        assert_eq!(panel.calendar.month_text, tokens::HAZE_PANEL_CAL_MONTH_TEXT);
        assert_eq!(panel.calendar.month_text.size, 15.0);
        assert_eq!(panel.calendar.month_text.weight, 650.0);
        assert_eq!(
            panel.calendar.weekday_text,
            tokens::HAZE_PANEL_CAL_CELL_TEXT
        );
        assert_eq!(panel.calendar.cell_text, tokens::HAZE_PANEL_CAL_CELL_TEXT);
        assert_eq!(panel.calendar.cell_text.size, 12.0);
        assert_eq!(panel.calendar.cell_text.weight, 500.0);
        assert_eq!(panel.calendar.today_text, tokens::HAZE_PANEL_CAL_CELL_TEXT);
        assert_eq!(panel.calendar.selected_ring, 2.0);
        assert_eq!(panel.calendar.selected_ring_ink, accent);
        assert_eq!(panel.calendar.today_disc_fill, Some(accent));
        assert_eq!(panel.calendar.today_disc_ink, tokens::HAZE_PAGE);
        assert_eq!(panel.calendar.active_fill, teal);
        assert_eq!(panel.calendar.active_ink, Some(tokens::TEXT_PRIMARY));
        assert_eq!(panel.calendar.day_text, tokens::HAZE_PANEL_CAL_CELL_TEXT);
        assert_eq!(panel.calendar.today_fill, tokens::HAZE_RAISED);

        let jump = MenuTokens::jump_haze();
        assert_eq!(jump.width, tokens::HAZE_JUMP_WIDTH);
        assert_eq!(jump.width, 220.0);
        assert_eq!(jump.radius, tokens::HAZE_MENU_RADIUS);
        assert_eq!(jump.radius, 12.0);
        assert_eq!(jump.padding, tokens::HAZE_MENU_PADDING);
        assert_eq!(jump.padding, 8.0);
        assert_eq!(jump.header, tokens::HAZE_JUMP_HEADER);
        assert_eq!(jump.header, 40.0);
        assert_eq!(jump.item, tokens::HAZE_MENU_ITEM);
        assert_eq!(jump.item, 36.0);
        assert_eq!(jump.item_radius, tokens::HAZE_PANEL_ROW_RADIUS);
        assert_eq!(jump.surface, Some(tokens::HAZE_PAGE));
        assert!(!jump.separators);
        assert!(jump.animated);
        assert_eq!(jump.enter_motion, tokens::HAZE_PANEL_ENTER);
        assert_eq!(jump.exit_motion, tokens::HAZE_PANEL_EXIT);
        assert!(!jump.exit_instant);
        assert_eq!(panel.jump, jump);

        let bar_menu = MenuTokens::bar_haze();
        assert_eq!(bar_menu.width, tokens::HAZE_BAR_MENU_WIDTH);
        assert_eq!(bar_menu.width, 188.0);
        assert_eq!(bar_menu.radius, tokens::HAZE_MENU_RADIUS);
        assert_eq!(bar_menu.item, tokens::HAZE_MENU_ITEM);
        assert_eq!(bar_menu.item, 36.0);
        assert_eq!(bar_menu.surface, Some(tokens::HAZE_PAGE));
        assert!(!bar_menu.separators);
        assert_eq!(panel.bar_menu, bar_menu);

        let preview = PreviewTokens::haze();
        assert_eq!(preview.width, tokens::PREVIEW_CARD_WIDTH);
        assert_eq!(preview.width, 196.0);
        assert_eq!(preview.title_row, tokens::PREVIEW_TITLE_ROW);
        assert_eq!(preview.icon, tokens::PREVIEW_ICON);
        assert_eq!(preview.close, tokens::PREVIEW_CLOSE_TARGET);
        assert_eq!(preview.columns, tokens::PREVIEW_GRID_COLUMNS);
        assert_eq!(preview.rows, tokens::PREVIEW_GRID_ROWS);
        assert_eq!(preview.gap, tokens::PREVIEW_GRID_GAP);
        assert_eq!(preview.padding, tokens::PREVIEW_PADDING);
        assert_eq!(preview.radius, tokens::HAZE_PANEL_RADIUS);
        assert_eq!(preview.radius, 16.0);
        assert_eq!(preview.title_text, tokens::HAZE_PANEL_LABEL_TEXT);
        assert_eq!(preview.body_text, tokens::HAZE_PANEL_BODY_TEXT);
        assert_eq!(preview.surface, Some(tokens::HAZE_PAGE));
        assert_eq!(preview.rim, tokens::HAZE_BORDER);
        assert_eq!(
            preview.focus,
            tokens::HAZE_ACCENT,
            "the zero-arg default keeps the authored accent"
        );
        assert_eq!(PreviewTokens::haze_with_accent(accent).focus, accent);
        assert_eq!(preview.scale_min_percent, 60);
        assert_eq!(preview.scale_max_percent, 200);
        assert_eq!(preview.dwell_ms, 80);
        assert_eq!(preview.swap_ms, 200);
        assert_eq!(preview.close_ms, 300);
        assert!(preview.caret);
        assert!(preview.animated);
        assert_eq!(preview.enter_motion, tokens::HAZE_PANEL_ENTER);
        assert_eq!(preview.exit_motion, tokens::HAZE_PANEL_EXIT);
        assert_eq!(panel.preview, PreviewTokens::haze_with_accent(accent));
        assert_eq!(
            ThemeTokens::for_theme(Theme::Haze).panel(),
            PanelTokens::haze(tokens::HAZE_ACCENT)
        );
    }

    #[test]
    fn haze_sheet_sums_and_contrast_fit_the_rooms() {
        use crate::tokens;
        let panel = PanelTokens::haze(tokens::HAZE_ACCENT);
        let close = |got: f32, want: f32, what: &str| {
            assert!((got - want).abs() <= 0.02, "{what}: got {got}, want {want}");
        };
        assert_eq!(tokens::HAZE_PANEL_ROOM, 476.0);
        assert_eq!(tokens::HAZE_PANEL_ROOM_MAX, 680.0);
        assert_eq!(tokens::HAZE_PANEL_QS_HEIGHT, 556.0);
        assert_eq!(tokens::HAZE_PANEL_QS_ROW_STACK, 556.0);
        assert!(
            panel.control_height > tokens::HAZE_PANEL_ROOM,
            "the parity grid and root content scroll inside the room"
        );
        assert_eq!(tokens::HAZE_PANEL_CAL_BLOCK_HEIGHT, 244.0);
        close(
            tokens::HAZE_PANEL_CAL_HEADER
                + tokens::HAZE_PANEL_CAL_WEEKDAY
                + tokens::HAZE_PANEL_CAL_WEEKS as f32 * tokens::HAZE_PANEL_CAL_CELL_H
                + tokens::HAZE_PANEL_CAL_EVENT
                + tokens::HAZE_PANEL_CAL_GAP,
            tokens::HAZE_PANEL_CAL_BLOCK_HEIGHT,
            "the Haze six-week calendar block",
        );
        close(
            tokens::HAZE_PANEL_START_CELL_WIDTH * 6.0 + tokens::HAZE_PANEL_START_GRID_GAP * 5.0,
            tokens::HAZE_PANEL_START_WIDTH - tokens::HAZE_PANEL_PADDING * 2.0,
            "six Haze Start columns fill the 528 pt inner width",
        );
        const {
            assert!(tokens::HAZE_PANEL_START_MIN_HEIGHT <= tokens::HAZE_PANEL_ROOM);
        }
        assert_eq!(tokens::HAZE_PANEL_START_MIN_HEIGHT, 388.0);
        assert!(panel.start_max_height >= panel.start_min_height);
        assert!(panel.start_max_height <= tokens::HAZE_PANEL_ROOM_MAX);
        assert_eq!(
            panel.grid_columns(panel.start_width - panel.padding * 2.0),
            6
        );
        close(panel.grid_cell_width, 81.333_33, "Haze grid cell width");
        assert_eq!(tokens::HAZE_ACRYLIC_BODY.a, 0.35);
        assert_eq!(tokens::HAZE_ACRYLIC_TOP.a, 0.35);
        assert_eq!(tokens::HAZE_ACRYLIC_BODY.r, tokens::HAZE_PAGE.r);
        assert_eq!(tokens::HAZE_ACRYLIC_TOP.r, tokens::HAZE_BODY_TOP.r);
        assert_eq!(tokens::HAZE_ACRYLIC_ALPHA, 0.35);
        assert_eq!(tokens::HAZE_ISLAND_RADIUS, 16.0);
        assert_eq!(tokens::HAZE_PANEL_ROW_RADIUS, 12.0);
        assert_eq!(tokens::HAZE_PANEL_FIELD_RADIUS, 12.0);
        assert_eq!(tokens::HAZE_MENU_RADIUS, 12.0);
        assert_eq!(tokens::HAZE_PANEL_RADIUS, 16.0);

        let ratio = |a: crate::rune::Color, b: crate::rune::Color| {
            let (hi, lo) = if a.luminance() >= b.luminance() {
                (a.luminance(), b.luminance())
            } else {
                (b.luminance(), a.luminance())
            };
            (hi + 0.05) / (lo + 0.05)
        };
        for (ink, fill, name) in [
            (tokens::TEXT_PRIMARY, tokens::HAZE_PAGE, "primary on page"),
            (
                tokens::TEXT_PRIMARY,
                tokens::HAZE_RAISED,
                "primary on raised",
            ),
            (tokens::TEXT_PRIMARY, tokens::HAZE_TEAL, "primary on teal"),
            (
                tokens::TEXT_SECONDARY,
                tokens::HAZE_PAGE,
                "secondary on page",
            ),
        ] {
            let got = ratio(ink, fill);
            assert!(got >= 4.5, "Haze {name} contrast is {got:.2}:1");
        }
        let chip = ratio(panel.chip_ink, panel.chip_fill);
        assert!(chip >= 4.5, "Haze chip ink contrast is {chip:.2}:1");
    }

    #[test]
    fn material_island_tokens_match_the_spec() {
        use crate::tokens;
        let island = IslandTokens::material();
        assert_eq!(island.plate, tokens::M3E_DOCK_GLASS);
        assert_eq!(island.plate, tokens::M3E_CONTROL_GLASS);
        assert_eq!(island.plate.a, 0.88, "the dock plate is the 88% glass");
        assert_eq!(island.plate_height, 52.0);
        assert_eq!(island.middle_height, 52.0);
        assert_eq!(island.plate_radius, 28.0);
        assert_eq!(island.plate_radius, tokens::M3E_DOCK_RADIUS);
        assert_eq!(island.plate_radius, tokens::M3E_PANEL_GLASS_RADIUS);
        assert_eq!(tokens::M3E_DOCK_GLASS, tokens::M3E_PANEL_GLASS);
        assert_eq!(tokens::M3E_DOCK_RIM, tokens::M3E_PANEL_GLASS_RIM_TOP);
        assert_eq!(
            tokens::M3E_DOCK_RIM_WIDTH,
            tokens::M3E_PANEL_GLASS_RIM_WIDTH
        );
        assert_eq!(tokens::M3E_DOCK_SHADOW, tokens::M3E_PANEL_GLASS_SHADOW_SOFT);
        assert!((tokens::M3E_DOCK_CHIP.a - 0.11).abs() < 0.001);
        assert_eq!(island.pad, 4.0);
        assert_eq!(island.margin, 8.0);
        assert_eq!(island.space, 12.0);
        assert_eq!(island.gap, 8.0, "Start to search field");
        assert_eq!(island.slot, 56.0, "nav slot paint and hit");
        assert_eq!(
            island.slot_height, 52.0,
            "slot height fills the 52 pt plate"
        );
        assert_eq!(island.indicator_width, 44.0);
        assert_eq!(
            island.indicator_width,
            tokens::M3E_NAV_INDICATOR_W,
            "the Material indicator reads the compact chip token"
        );
        assert_eq!(island.indicator_height, 32.0);
        assert_eq!(
            island.slot_radius,
            tokens::M3E_DOCK_CHIP_RADIUS,
            "the soft chip uses the 14 pt dock chip radius"
        );
        assert_eq!(island.indicator, tokens::M3E_DOCK_CHIP);
        assert_eq!(island.indicator_ink, tokens::M3E_DOCK_ON_SURFACE);
        assert!(
            (island.indicator.r - 1.0).abs() < 1e-6
                && (island.indicator.g - 1.0).abs() < 1e-6
                && (island.indicator.b - 1.0).abs() < 1e-6,
            "the app chip is neutral white, never a teal container"
        );
        assert_eq!(island.state_hover, tokens::M3E_DOCK_STATE_HOVER);
        assert_eq!(island.state_focus, tokens::M3E_DOCK_STATE_FOCUS);
        assert_eq!(island.state_press, tokens::M3E_DOCK_STATE_PRESS);
        assert_eq!(island.state_drag, tokens::M3E_DOCK_STATE_DRAG);
        for (layer, alpha) in [
            (island.state_hover, 0.08),
            (island.state_focus, 0.14),
            (island.state_press, 0.18),
            (island.state_drag, 0.22),
        ] {
            assert!(
                (layer.a - alpha).abs() < 1e-6,
                "neutral layer alpha {alpha}"
            );
            assert_eq!((layer.r, layer.g, layer.b), (1.0, 1.0, 1.0));
        }
        assert_eq!(island.icon, 24.0);
        assert_eq!(island.dot, 4.0);
        assert_eq!(island.dot_inset, 6.0);
        assert_eq!(island.clock_width, 84.0);
        assert_eq!(island.clock_text, tokens::M3E_DOCK_CLOCK_TEXT);
        assert_eq!(island.date_text, tokens::M3E_DOCK_DATE_TEXT);
        assert_eq!(island.clock_text.size, 15.0);
        assert_eq!(island.date_text.size, 11.0);
        assert_eq!(island.tray_target, 40.0);
        assert_eq!(island.tray_gap, 4.0);
        assert_eq!(island.left_width, 300.0);
        assert_eq!(island.right_width, 276.0);
        assert_eq!(island.right_secondary_width, 144.0);
        assert_eq!(island.middle_min, 72.0);
        assert_eq!(island.app_gap, 4.0);
        assert_eq!(tokens::M3E_ISLAND_RESERVE, 60.0, "52 plus the 8 margin");
        assert_eq!(
            ThemeTokens::for_theme(Theme::Material).islands(),
            island,
            "Material reads the material value through the token path"
        );
        assert_ne!(
            island.clock_text.family,
            tokens::BAR_CLOCK_TEXT.family,
            "the island clock is sans, never the mono bar clock"
        );
    }

    #[test]
    fn ios_panel_tokens_match_todays_constants() {
        use crate::tokens;
        let panel = PanelTokens::ios();
        assert_eq!(panel.surface, crate::ios_tokens::IOS_GLASS_FALLBACK);
        assert_eq!(panel.radius, tokens::BAR_PANEL_RADIUS);
        assert_eq!(panel.padding, tokens::BAR_PANEL_PADDING);
        assert_eq!(panel.gap, tokens::BAR_PANEL_GAP);
        assert_eq!(panel.header, tokens::BAR_PANEL_HEADER_HEIGHT);
        assert_eq!(panel.section, tokens::BAR_PANEL_SECTION_HEIGHT);
        assert_eq!(panel.more_height, tokens::BAR_PANEL_MORE_HEIGHT);
        assert_eq!(panel.more_height, 36.0);
        assert_eq!(panel.row, tokens::BAR_PANEL_ROW_HEIGHT);
        assert_eq!(panel.row_radius, tokens::BAR_ISLAND_TILE_RADIUS);
        assert_eq!(panel.field, tokens::BAR_PANEL_START_FIELD_HEIGHT);
        assert_eq!(panel.field, 40.0);
        assert_eq!(panel.menu_radius, tokens::BAR_MENU_RADIUS);
        assert_eq!(panel.menu_width, tokens::BAR_MENU_WIDTH);
        assert_eq!(panel.menu_item, tokens::BAR_MENU_ITEM_HEIGHT);
        assert_eq!(panel.tile, tokens::BAR_CONTROL_TILE_HEIGHT);
        assert!(!panel.slider, "iOS keeps its measured step targets");
        assert_eq!(panel.focus_ring, tokens::BAR_ISLAND_RIM_WIDTH);
        assert_eq!(panel.rim, tokens::BAR_ISLAND_RIM_WIDTH);
        assert!(panel.shadow, "the iOS panel keeps its contact shadow");
        assert_eq!(panel.style, PanelStyle::Glass);
        assert_eq!(panel.rim_style, RimStyle::FilledPlate);
        assert_eq!(panel.body_top, crate::ios_tokens::IOS_GLASS_FALLBACK);
        assert_eq!(panel.body_bottom, crate::ios_tokens::IOS_GLASS_FALLBACK);
        assert_eq!(panel.rim_top, tokens::BAR_PANEL_RIM_FILL);
        assert_eq!(panel.rim_bottom, tokens::BAR_PANEL_RIM_FILL);
        assert_eq!(panel.drop_shadow, tokens::BAR_DROP_SHADOW);
        assert!(panel.crown, "iOS paints the top crown light");
        assert!(!panel.grain, "iOS paints no static grain");
        assert_eq!(panel.focus_ring_color, None);
        assert_eq!(panel.panel_motion, PanelMotionKind::Default);
        assert_eq!(panel.row_icon, tokens::BAR_PANEL_ICON);
        assert_eq!(panel.row_padding, tokens::BAR_PANEL_PADDING);
        assert_eq!(panel.row_label_text, tokens::BAR_LABEL_TEXT);
        assert_eq!(panel.row_detail_text, tokens::BAR_DATE_TEXT);
        assert!(!panel.row_dedup_detail);
        assert_eq!(panel.list_gap, tokens::BAR_PANEL_GAP);
        assert_eq!(panel.notification_gap, tokens::BAR_CAL_GAP);
        assert_eq!(panel.notification_gap, 4.0);
        assert_eq!(panel.notification_slack, tokens::BAR_PANEL_GAP);
        assert_eq!(panel.notification_row_padding, tokens::BAR_PANEL_GAP);
        assert_eq!(panel.centre_layout, CentreLayout::Combined);
        assert_eq!(
            panel.notification_min_height,
            tokens::BAR_PANEL_NOTIFICATIONS_MIN_HEIGHT
        );
        assert_eq!(
            panel.notification_max_height,
            tokens::BAR_PANEL_NOTIFICATIONS_MAX_HEIGHT
        );
        assert!(!panel.notification_meta_line);
        assert!(panel.notification_icon_plate);
        assert_eq!(
            panel.overflow_max_height,
            tokens::BAR_PANEL_OVERFLOW_MAX_HEIGHT
        );
        assert!(!panel.empty_note_stretched);
        assert_eq!(panel.clear_height, tokens::BAR_CENTRE_FOOTER);
        assert_eq!(panel.clear_height, 32.0);
        assert_eq!(panel.clear_radius, tokens::BAR_CENTRE_FOOTER / 2.0);
        assert_eq!(panel.clear_radius, 16.0);
        assert_eq!(panel.clear_fill, crate::ios_tokens::IOS_RAISED_FILL);
        assert_eq!(panel.clear_text, tokens::BAR_PANEL_TITLE_TEXT);
        assert_eq!(panel.clear_ink, tokens::TEXT_PRIMARY);
        assert!(!panel.clear_motion);
        assert_eq!(panel.start_plan, StartPlanKind::FillRoom);
        assert_eq!(panel.state_hover, crate::ios_tokens::IOS_CARD_FILL);
        assert_eq!(panel.state_focus, crate::ios_tokens::IOS_CARD_FILL);
        assert_eq!(panel.state_press, crate::ios_tokens::IOS_CARD_FILL);
        assert_eq!(panel.search_row, tokens::BAR_PANEL_SEARCH_ROW);
        assert_eq!(panel.field_radius, tokens::BAR_PANEL_START_FIELD_RADIUS);
        assert_eq!(panel.field_radius, 20.0);
        assert_eq!(panel.field_fill, crate::ios_tokens::IOS_RAISED_FILL);
        assert_eq!(panel.field_icon, tokens::BAR_ISLAND_TRAY_GLYPH);
        assert_eq!(panel.field_gap, tokens::BAR_ISLAND_GAP);
        assert_eq!(panel.start_width, tokens::BAR_PANEL_START_WIDTH);
        assert_eq!(panel.start_max_height, tokens::BAR_PANEL_START_HEIGHT);
        assert_eq!(panel.start_max_height, 600.0);
        assert_eq!(panel.start_min_height, tokens::BAR_PANEL_START_MIN_HEIGHT);
        assert_eq!(panel.search_width, tokens::BAR_PANEL_SEARCH_WIDTH);
        assert_eq!(panel.search_height, tokens::BAR_PANEL_ROOM_MAX_IOS);
        assert_eq!(panel.search_height, 680.0);
        assert_eq!(panel.search_min_height, tokens::BAR_PANEL_SEARCH_MIN_HEIGHT);
        assert_eq!(panel.control_width, tokens::BAR_PANEL_CONTROL_WIDTH);
        assert_eq!(panel.control_height, tokens::BAR_CONTROL_PANEL_HEIGHT);
        assert_eq!(panel.control_height, 550.0);
        assert_eq!(panel.notifications_width, tokens::BAR_CENTRE_WIDTH);
        assert_eq!(panel.notifications_width, 380.0);
        assert_eq!(panel.calendar_width, tokens::BAR_CENTRE_WIDTH);
        assert_eq!(panel.calendar_width, 380.0);
        assert_eq!(panel.calendar_height, tokens::BAR_CAL_BLOCK_HEIGHT);
        assert_eq!(panel.calendar_height, 244.0);
        assert_eq!(panel.overflow_width, tokens::BAR_PANEL_WIDTH);
        assert_eq!(panel.grid_cell, tokens::BAR_PANEL_TILE_HEIGHT);
        assert_eq!(panel.grid_cell, 88.0);
        assert_eq!(panel.grid_cell_width, tokens::BAR_PANEL_START_CELL_WIDTH);
        assert!((panel.grid_cell_width - 82.666_7).abs() <= 0.001);
        assert_eq!(panel.grid_icon, tokens::BAR_PANEL_GRID_ICON);
        assert_eq!(panel.grid_icon, 44.0);
        assert_eq!(panel.grid_gap, tokens::BAR_PANEL_GAP);
        assert_eq!(panel.grid_text, tokens::BAR_PANEL_GRID_TEXT);
        assert_eq!(panel.grid_text.size, 11.0);
        assert_eq!(panel.grid_text.weight, 500.0);
        assert_eq!(panel.grid_text_width, tokens::BAR_PANEL_START_CELL_WIDTH);
        assert_eq!(panel.recent_height, tokens::BAR_PANEL_RECENT_ROW_HEIGHT);
        assert_eq!(panel.recent_height, 48.0);
        assert_eq!(panel.recent_icon, tokens::BAR_PANEL_RECENT_ICON);
        assert_eq!(panel.recent_icon, 28.0);
        assert_eq!(panel.recent_col_gap, tokens::BAR_PANEL_RECENT_COL_GAP);
        assert_eq!(panel.recent_col_gap, 6.0);
        assert_eq!(panel.recent_row_gap, tokens::BAR_PANEL_RECENT_ROW_GAP);
        assert_eq!(panel.recent_row_gap, 8.0);
        assert_eq!(panel.footer, tokens::BAR_PANEL_FOOTER_HEIGHT);
        assert_eq!(panel.footer, 40.0, "the shared footer stays at 40");
        assert_eq!(panel.start_footer, tokens::BAR_PANEL_FOOTER_ROW_HEIGHT);
        assert_eq!(panel.start_footer, 48.0);
        assert_eq!(panel.empty, tokens::BAR_PANEL_EMPTY_HEIGHT);
        assert_eq!(panel.title_text, tokens::BAR_PANEL_HEADER_TEXT);
        assert_eq!(panel.label_text, tokens::BAR_PANEL_TITLE_TEXT);
        assert_eq!(panel.detail_text, tokens::BAR_PANEL_BODY_TEXT);
        assert_eq!(panel.meta_text, tokens::BAR_PANEL_META_TEXT);
        assert_eq!(panel.section_text, tokens::BAR_PANEL_SECTION_TEXT);
        assert_eq!(panel.field_text, tokens::BAR_PANEL_FIELD_TEXT);
        assert_eq!(panel.field_text.size, 13.0);
        assert_eq!(panel.field_text.weight, 500.0);
        assert_eq!(panel.empty_text, tokens::BAR_PANEL_BODY_TEXT);
        assert!(panel.quote_query, "iOS quotes the typed query on a miss");
        assert_eq!(panel.centre_width, tokens::BAR_CENTRE_WIDTH);
        assert_eq!(panel.centre_width, 380.0);
        assert_eq!(
            panel.notification_row,
            tokens::BAR_PANEL_NOTIFICATION_ROW_HEIGHT
        );
        assert_eq!(panel.notification_row, 56.0);
        assert_eq!(panel.footer_target, tokens::BAR_PANEL_FOOTER_TARGET);
        assert_eq!(panel.footer_target, 28.0);
        assert!(panel.footer_gear, "iOS Start carries the settings gear");
        assert!(panel.avatar_initial, "iOS Start avatars show the initial");
        assert_eq!(panel.chip_h, tokens::BAR_CHIP_HEIGHT);
        assert_eq!(panel.chip_h, 20.0);
        assert_eq!(panel.chip_r, tokens::BAR_CHIP_RADIUS);
        assert_eq!(panel.chip_r, 10.0);
        assert_eq!(panel.chip_fill, tokens::BAR_CHIP_FILL);
        assert_eq!(panel.chip_fill.a, 0.16);
        assert_eq!(panel.chip_ink, tokens::BAR_CHIP_INK);
        assert_eq!(panel.chip_ink, tokens::ACCENT_CYAN);
        assert_eq!(panel.menu_surface, crate::ios_tokens::IOS_GLASS_FALLBACK);
        assert_eq!(panel.disabled_alpha, tokens::BAR_DISABLED_ALPHA);
        assert_eq!(panel.disabled_alpha, 0.38);
        assert_eq!(panel.panel_travel, tokens::BAR_PANEL_TRAVEL);
        assert_eq!(panel.panel_travel, 14.0);
        assert_eq!(panel.enter_motion, tokens::BAR_PANEL_ENTER);
        assert_eq!(panel.exit_motion, tokens::BAR_PANEL_ENTER);
        assert_eq!(panel.grid_columns, tokens::BAR_PANEL_START_GRID_COLUMNS);
        assert_eq!(panel.grid_columns, 6);
        assert_eq!(panel.fallback_4, tokens::PANEL_FALLBACK_4_WIDTH);
        assert_eq!(panel.fallback_4, 500.0);
        assert_eq!(panel.fallback_3, tokens::PANEL_FALLBACK_3_WIDTH);
        assert_eq!(panel.fallback_3, 380.0);
        assert_eq!(panel.recent_columns, tokens::BAR_PANEL_RECENT_COLUMNS);
        assert_eq!(panel.recent_columns, 2);
        assert_eq!(panel.recent_rows_max, tokens::BAR_PANEL_RECENT_ROWS_MAX);
        assert_eq!(panel.recent_rows_max, 3);
        assert_eq!(panel.power_menu, crate::theme::PowerMenuTokens::ios());
        assert_eq!(panel.calendar.header, tokens::BAR_CAL_HEADER);
        assert_eq!(panel.calendar.weekday, tokens::BAR_CAL_WEEKDAY);
        assert_eq!(panel.calendar.weeks, tokens::BAR_CAL_WEEKS);
        assert_eq!(panel.calendar.weeks, 6);
        assert_eq!(panel.calendar.cell_h, tokens::BAR_CAL_CELL_H);
        assert_eq!(panel.calendar.cell_r, tokens::BAR_CAL_TODAY / 2.0);
        assert_eq!(panel.calendar.today, tokens::BAR_CAL_TODAY);
        assert_eq!(panel.calendar.nav, tokens::BAR_CAL_NAV);
        assert_eq!(panel.calendar.event, tokens::BAR_CAL_EVENT);
        assert_eq!(panel.calendar.gap, tokens::BAR_CAL_GAP);
        assert_eq!(panel.calendar.month_text, tokens::BAR_CAL_MONTH_TEXT);
        assert_eq!(panel.calendar.weekday_text, tokens::BAR_CAL_WEEKDAY_TEXT);
        assert_eq!(panel.calendar.cell_text, tokens::BAR_CAL_DAY_TEXT);
        assert_eq!(panel.calendar.selected_ring, tokens::BAR_CAL_SELECTED_RING);
        assert_eq!(panel.calendar.adjacent_ink, tokens::BAR_CAL_ADJACENT_INK);
        assert_eq!(panel.calendar.today_disc_fill, None);
        assert_eq!(panel.calendar.today_disc_ink, tokens::BAR_CAL_TODAY_INK);
        assert_eq!(panel.calendar.today_disc_ink, tokens::SURFACE_BASE);
        assert_eq!(panel.media.card_h, tokens::BAR_QS_MEDIA_CARD);
        assert_eq!(panel.media.art, tokens::BAR_QS_MEDIA_ART);
        assert_eq!(panel.media.art_r, tokens::BAR_QS_MEDIA_ART_RADIUS);
        assert_eq!(panel.media.action, tokens::BAR_QS_MEDIA_ACTION);
        assert_eq!(panel.media.play, tokens::BAR_QS_MEDIA_PLAY);
        assert_eq!(panel.media.progress, tokens::BAR_QS_MEDIA_PROGRESS);
        assert_eq!(panel.media.surface, crate::ios_tokens::IOS_RAISED_FILL);
        assert_eq!(panel.media.art_glyph, tokens::BAR_QS_MEDIA_ART_GLYPH);
        assert_eq!(panel.media.action_glyph, tokens::BAR_QS_MEDIA_ACTION_GLYPH);
        assert_eq!(panel.media.play_glyph, tokens::BAR_QS_MEDIA_PLAY_GLYPH);
        assert_eq!(panel.quick.columns, tokens::BAR_QS_COLUMNS);
        assert_eq!(panel.quick.columns, 2);
        assert_eq!(panel.quick.grid_rows, tokens::QUICK_TILE_ROWS);
        assert_eq!(panel.quick.grid_rows, 3);
        assert_eq!(panel.quick.tile_h, tokens::BAR_QS_TILE_HEIGHT);
        assert_eq!(panel.quick.tile_icon, tokens::BAR_QS_TILE_GLYPH);
        assert_eq!(panel.quick.tile_icon_action, tokens::QUICK_TILE_ICON_ACTION);
        assert_eq!(panel.quick.tile_icon_action, 40.0);
        assert_eq!(panel.quick.tile_chevron, tokens::QUICK_TILE_CHEVRON);
        assert_eq!(panel.quick.tile_chevron, 14.0);
        assert_eq!(panel.quick.detail_row, tokens::QUICK_DETAIL_ROW);
        assert_eq!(panel.quick.detail_row, 30.0);
        assert_eq!(
            panel.quick.detail_visible_rows,
            tokens::QUICK_DETAIL_VISIBLE_ROWS
        );
        assert_eq!(panel.quick.detail_visible_rows, 5);
        assert_eq!(panel.quick.detail_spring, tokens::QUICK_DETAIL_SPRING);
        assert_eq!(panel.quick.tile_gap, tokens::BAR_PANEL_GAP);
        assert_eq!(panel.quick.status_row, tokens::BAR_QS_STATUS_ROW);
        assert_eq!(panel.quick.time_text, tokens::BAR_DATE_TEXT);
        assert!(panel.quick.battery_charging_live_accent);
        assert_eq!(panel.quick.slider_glyph, tokens::BAR_ISLAND_TRAY_GLYPH);
        assert_eq!(panel.quick.status_glyph, tokens::BAR_ISLAND_TRAY_GLYPH);
        assert_eq!(panel.jump.width, tokens::BAR_JUMP_WIDTH);
        assert_eq!(panel.jump.radius, tokens::BAR_PANEL_RADIUS);
        assert_eq!(
            panel.jump.padding,
            tokens::BAR_ISLAND_GAP + tokens::BAR_LABEL_GAP
        );
        assert_eq!(panel.jump.header, tokens::BAR_JUMP_HEADER_HEIGHT);
        assert_eq!(panel.jump.header_icon, tokens::BAR_PANEL_ICON);
        assert_eq!(panel.jump.header_padding, 0.0);
        assert_eq!(panel.jump.item, tokens::BAR_JUMP_ROW_HEIGHT);
        assert_eq!(panel.jump.item_gap, 0.0);
        assert_eq!(panel.jump.item_radius, tokens::BAR_ISLAND_TILE_RADIUS);
        assert_eq!(panel.jump.glyph, tokens::BAR_JUMP_GLYPH);
        assert_eq!(panel.jump.header_text, tokens::BAR_PANEL_TITLE_TEXT);
        assert_eq!(panel.jump.text, tokens::BAR_MENU_TEXT);
        assert_eq!(panel.jump.surface, None, "iOS keeps the bar menu fill");
        assert!(panel.jump.separators, "iOS separates the jump menu rows");
        assert_eq!(panel.bar_menu.width, tokens::BAR_MENU_WIDTH);
        assert_eq!(panel.bar_menu.radius, tokens::BAR_MENU_RADIUS);
        assert_eq!(panel.bar_menu.padding, tokens::BAR_MENU_PADDING);
        assert_eq!(panel.bar_menu.item, tokens::BAR_MENU_ITEM_HEIGHT);
        assert_eq!(panel.bar_menu.item_gap, tokens::BAR_MENU_ITEM_GAP);
        assert_eq!(panel.bar_menu.item_radius, tokens::CONTROL_RADIUS);
        assert_eq!(panel.bar_menu.surface, None);
        assert!(!panel.bar_menu.separators);
        assert!(!panel.bar_menu.animated, "the iOS bar menu has no entrance");
        assert_eq!(panel.bar_menu.enter_motion, tokens::BAR_PANEL_ENTER);
        assert_eq!(panel.bar_menu.exit_motion, tokens::BAR_PANEL_ENTER);
        assert!(!panel.bar_menu.exit_instant);
        assert!(!panel.jump.animated, "the iOS jump menu has no entrance");
        assert_eq!(panel.jump.enter_motion, tokens::BAR_PANEL_ENTER);
        assert_eq!(panel.jump.exit_motion, tokens::BAR_PANEL_ENTER);
        assert!(!panel.jump.exit_instant);
        assert_eq!(panel.preview.width, tokens::PREVIEW_CARD_WIDTH);
        assert_eq!(panel.preview.title_row, tokens::PREVIEW_TITLE_ROW);
        assert_eq!(panel.preview.icon, tokens::PREVIEW_ICON);
        assert_eq!(panel.preview.columns, tokens::PREVIEW_GRID_COLUMNS);
        assert_eq!(panel.preview.rows, tokens::PREVIEW_GRID_ROWS);
        assert_eq!(panel.preview.gap, tokens::PREVIEW_GRID_GAP);
        assert_eq!(panel.preview.radius, tokens::BAR_PANEL_RADIUS);
        assert_eq!(panel.preview.padding, tokens::PREVIEW_PADDING);
        assert_eq!(panel.preview.title_text, tokens::PREVIEW_TITLE_TEXT);
        assert_eq!(panel.preview.body_text, tokens::BAR_PANEL_BODY_TEXT);
        assert_eq!(panel.preview.surface, None);
        assert_eq!(panel.preview.rim, tokens::BAR_PANEL_RIM_FILL);
        assert_eq!(panel.preview.focus, tokens::ACCENT_CYAN);
        assert!(panel.preview.caret, "the iOS preview points at its tile");
        assert_eq!(panel.preview.close, tokens::PREVIEW_CLOSE_TARGET);
        assert_eq!(panel.preview.close_glyph, tokens::PREVIEW_CLOSE_GLYPH);
        assert!(!panel.preview.animated);
        assert_eq!(panel.preview.enter_motion, tokens::BAR_PANEL_ENTER);
        assert_eq!(panel.preview.exit_motion, tokens::BAR_PANEL_ENTER);
        assert!(!panel.preview.exit_instant);
        assert_eq!(panel.calendar.week_row, tokens::BAR_PANEL_WEEK_HEIGHT);
        assert_eq!(panel.calendar.today_row, tokens::BAR_PANEL_TODAY_HEIGHT);
        assert_eq!(panel.calendar.week_gap, tokens::BAR_LABEL_GAP);
        assert_eq!(panel.calendar.week_radius, tokens::BAR_ISLAND_TILE_RADIUS);
        assert_eq!(panel.calendar.active_fill, crate::ios_tokens::IOS_CARD_FILL);
        assert_eq!(panel.calendar.active_ink, None);
        assert_eq!(panel.calendar.day_text, tokens::BAR_PANEL_DAY_TEXT);
        assert_eq!(
            panel.calendar.today_fill,
            crate::ios_tokens::IOS_RAISED_FILL
        );
        assert_eq!(
            panel.calendar.today_padding,
            tokens::BAR_PANEL_GAP + tokens::BAR_LABEL_GAP
        );
        assert_eq!(panel.quick.tile_radius, tokens::BAR_CONTROL_TILE_RADIUS);
        assert_eq!(panel.quick.tile_padding, tokens::BAR_CONTROL_CIRCLE * 0.3);
        assert_eq!(panel.quick.tile_glyph, tokens::BAR_CONTROL_CIRCLE_GLYPH);
        assert_eq!(panel.quick.tile_circle, tokens::BAR_CONTROL_CIRCLE);
        assert_eq!(
            panel.quick.tile_circle_wash_alpha,
            tokens::BAR_CONTROL_CIRCLE_WASH_ALPHA
        );
        assert_eq!(
            panel.quick.tile_on_wash_alpha,
            tokens::BAR_CONTROL_ON_WASH_ALPHA
        );
        assert_eq!(panel.quick.tile_on_fill, Some(tokens::BAR_QS_TILE_ON_FILL));
        assert_eq!(panel.quick.tile_on_ink, Some(tokens::ACCENT_CYAN));
        assert_eq!(
            panel.quick.tile_off_fill,
            crate::ios_tokens::IOS_RAISED_FILL
        );
        assert_eq!(panel.quick.tile_disabled_fill, tokens::BAR_QS_DISABLED_FILL);
        assert_eq!(panel.quick.tile_disabled_ink, tokens::BAR_QS_DISABLED_INK);
        assert_eq!(panel.quick.tile_hover_on, crate::ios_tokens::IOS_CARD_FILL);
        assert_eq!(panel.quick.tile_hover_off, crate::ios_tokens::IOS_CARD_FILL);
        assert!(panel.quick.tile_disable_unavailable);
        assert!(panel.quick.tile_detail_secondary);
        assert!(!panel.quick.tile_wifi_state_glyph);
        assert_eq!(panel.quick.slider_row, tokens::BAR_CONTROL_SLIDER_HEIGHT);
        assert_eq!(panel.quick.tile_inner_gap, tokens::BAR_PANEL_GAP);
        assert_eq!(panel.quick.tile_title_text, tokens::BAR_PANEL_TITLE_TEXT);
        assert_eq!(panel.quick.tile_detail_text, tokens::BAR_PANEL_META_TEXT);
        assert_eq!(panel.quick.tile_off_ink, tokens::TEXT_PRIMARY);
        assert_eq!(
            panel.quick.tile_circle_on_fill,
            tokens::BAR_QS_TILE_CIRCLE_ON_FILL
        );
        assert_eq!(panel.quick.row_gap, tokens::BAR_PANEL_GAP);
        assert!(!panel.quick.combine_battery_gear);
        assert_eq!(panel.quick.slider_height, tokens::BAR_CONTROL_PILL_HEIGHT);
        assert_eq!(panel.quick.slider_radius, tokens::BAR_CONTROL_PILL_RADIUS);
        assert_eq!(panel.quick.slider_pad, tokens::BAR_CONTROL_PILL_PAD);
        assert_eq!(panel.quick.slider_style, SliderStyle::Step);
        assert_eq!(panel.quick.slider_fill, tokens::ACCENT_CYAN);
        assert_eq!(panel.quick.slider_track, tokens::BAR_GLASS_RIM);
        assert_eq!(panel.quick.slider_ink_on, tokens::PILL_INK);
        assert_eq!(panel.quick.slider_ink_off, tokens::TEXT_PRIMARY);
        assert_eq!(panel.quick.slider_step_target, tokens::BAR_CONTROL_STEP);
        assert_eq!(panel.quick.slider_gap, tokens::BAR_ISLAND_GAP);
        assert!(panel.quick.slider_output);
        assert_eq!(panel.quick.battery_row, tokens::BAR_QS_BATTERY_HEIGHT);
        assert_eq!(panel.quick.battery_row, 40.0);
        assert_eq!(
            panel.quick.status_strip_h,
            tokens::BAR_QS_STATUS_STRIP_HEIGHT
        );
        assert_eq!(panel.quick.status_strip_h, 40.0);
        assert!(panel.quick.status_strip);
        assert_eq!(
            panel.quick.status_strip_radius,
            tokens::BAR_QS_STATUS_STRIP_RADIUS
        );
        assert_eq!(panel.quick.status_strip_radius, 16.0);
        assert_eq!(
            panel.quick.status_strip_padding,
            tokens::BAR_QS_STATUS_STRIP_PADDING
        );
        assert_eq!(panel.quick.status_strip_padding, 10.0);
        assert_eq!(
            panel.quick.status_strip_gap,
            tokens::BAR_QS_STATUS_STRIP_GAP
        );
        assert_eq!(panel.quick.status_strip_gap, 8.0);
        assert_eq!(
            panel.quick.status_strip_icon_gap,
            tokens::BAR_QS_STATUS_ICON_GAP
        );
        assert_eq!(
            panel.quick.status_strip_fill,
            crate::ios_tokens::IOS_RAISED_FILL
        );
        assert_eq!(
            panel.quick.status_strip_label_text,
            tokens::BAR_QS_STATUS_LABEL_TEXT
        );
        assert_eq!(
            panel.quick.status_strip_value_text,
            tokens::BAR_QS_STATUS_VALUE_TEXT
        );
        assert_eq!(
            panel.quick.status_strip_glyph,
            tokens::BAR_ISLAND_TRAY_GLYPH
        );
        assert_eq!(panel.quick.status_strip_active_ink, tokens::ACCENT_CYAN);
        assert_eq!(panel.quick.status_strip_known_ink, tokens::TEXT_SECONDARY);
        assert_eq!(
            panel.quick.status_strip_unavailable_ink,
            tokens::BAR_QS_DISABLED_INK
        );
        assert_eq!(panel.quick.power_row, 0.0);
        assert_eq!(panel.quick.battery_fill, crate::ios_tokens::IOS_RAISED_FILL);
        assert_eq!(panel.quick.battery_radius, tokens::BAR_QS_TILE_RADIUS);
        assert_eq!(panel.quick.battery_radius, 16.0);
        assert_eq!(
            panel.quick.battery_padding,
            tokens::BAR_PANEL_GAP + tokens::BAR_LABEL_GAP
        );
        assert_eq!(panel.quick.battery_gap, tokens::BAR_PANEL_GAP);
        assert_eq!(panel.quick.battery_icon, tokens::BAR_ISLAND_TRAY_GLYPH);
        assert_eq!(panel.quick.battery_charging_ink, tokens::ACCENT_GREEN);
        assert_eq!(
            panel.quick.battery_unavailable_icon_ink,
            tokens::BAR_QS_DISABLED_INK
        );
        assert_eq!(
            panel.quick.battery_unavailable_text_ink,
            tokens::BAR_QS_DISABLED_INK
        );
        assert_eq!(panel.quick.battery_text, tokens::BAR_PANEL_TITLE_TEXT);
        assert_eq!(
            ThemeTokens::for_theme(Theme::Ios).panel(),
            panel,
            "iOS keeps the measured iOS glass panel"
        );
        assert_ne!(
            ThemeTokens::for_theme(Theme::Material).panel(),
            panel,
            "Material paints its own tonal panel"
        );
        assert_ne!(
            ThemeTokens::for_theme(Theme::Haze).panel(),
            panel,
            "Haze paints its own sheet panel"
        );
        assert_ne!(
            ThemeTokens::for_theme(Theme::Nthing).panel(),
            panel,
            "Nothing paints its own hairline panel"
        );
    }

    #[test]
    fn material_panel_tokens_match_the_spec() {
        use crate::tokens;
        let panel = PanelTokens::material();
        assert_eq!(panel.surface, tokens::M3E_PANEL_GLASS);
        assert_eq!(panel.surface, tokens::M3E_CONTROL_GLASS);
        assert_eq!(panel.surface, tokens::M3E_DOCK_GLASS);
        assert_eq!(panel.rim, tokens::M3E_PANEL_GLASS_RIM_WIDTH);
        assert_eq!(panel.rim, 1.0);
        assert!(panel.shadow, "the Material panel casts the glass shadows");
        assert_eq!(panel.style, PanelStyle::Glass);
        assert_eq!(panel.rim_style, RimStyle::BorderGradient);
        assert_eq!(panel.body_top, tokens::M3E_PANEL_GLASS_TOP);
        assert_eq!(panel.body_bottom, tokens::M3E_PANEL_GLASS_BOTTOM);
        assert_eq!(panel.rim_top, tokens::M3E_PANEL_GLASS_RIM_TOP);
        assert_eq!(panel.rim_bottom, tokens::M3E_PANEL_GLASS_RIM_BOTTOM);
        assert_eq!(panel.drop_shadow, tokens::M3E_PANEL_GLASS_SHADOW_SOFT);
        assert_eq!(panel.drop_shadow, tokens::M3E_DOCK_SHADOW);
        assert!(!panel.crown);
        assert!(!panel.grain);
        assert_eq!(panel.focus_ring_color, Some(tokens::MATERIAL_PRIMARY));
        assert_eq!(panel.panel_motion, PanelMotionKind::Rise);
        assert_eq!(panel.row_icon, tokens::M3E_ICON);
        assert_eq!(panel.row_padding, 0.0);
        assert_eq!(panel.row_label_text, tokens::M3E_LABEL_LARGE);
        assert_eq!(panel.row_detail_text, tokens::M3E_LABEL_MEDIUM);
        assert!(panel.row_dedup_detail);
        assert_eq!(panel.list_gap, 0.0);
        assert_eq!(panel.notification_gap, tokens::M3E_NOTIFICATION_GAP);
        assert_eq!(panel.notification_gap, 8.0);
        assert_eq!(panel.notification_slack, 0.0);
        assert_eq!(panel.notification_row_padding, 0.0);
        assert_eq!(panel.notification_min_height, 0.0);
        assert_eq!(
            panel.notification_max_height,
            tokens::M3E_NOTIFICATIONS_MAX_HEIGHT
        );
        assert!(panel.notification_meta_line);
        assert!(!panel.notification_icon_plate);
        assert_eq!(panel.notification_icon, tokens::M3E_ICON);
        assert_eq!(panel.notification_icon, 24.0);
        assert_eq!(panel.notification_icon_radius, 0.0);
        assert_eq!(panel.notification_icon_glyph, tokens::M3E_ICON);
        assert_eq!(panel.overflow_max_height, tokens::M3E_OVERFLOW_MAX_HEIGHT);
        assert!(panel.empty_note_stretched);
        assert_eq!(panel.clear_height, tokens::M3E_CLEAR_ALL_H);
        assert_eq!(panel.clear_height, 40.0);
        assert_eq!(panel.clear_radius, tokens::M3E_ROW_RADIUS);
        assert_eq!(panel.clear_fill, tokens::TRANSPARENT);
        assert_eq!(panel.clear_text, tokens::M3E_LABEL_LARGE);
        assert_eq!(panel.clear_ink, tokens::MATERIAL_PRIMARY);
        assert!(panel.clear_motion);
        assert_eq!(panel.start_plan, StartPlanKind::FillRoom);
        assert_eq!(panel.centre_layout, CentreLayout::Combined);
        assert_eq!(panel.state_hover.hex(), "#253033ff");
        assert_eq!(panel.state_focus.hex(), "#293436ff");
        assert_eq!(panel.state_press.hex(), "#293436ff");
        assert_eq!(panel.radius, tokens::M3E_PANEL_GLASS_RADIUS);
        assert_eq!(panel.radius, tokens::M3E_CONTROL_RADIUS);
        assert_eq!(panel.radius, 28.0, "M3 large");
        assert_eq!(panel.padding, tokens::M3E_PANEL_PADDING);
        assert_eq!(panel.padding, tokens::M3E_CONTROL_PADDING);
        assert_eq!(panel.padding, 14.0);
        assert_eq!(panel.gap, tokens::M3E_PANEL_GAP);
        assert_eq!(panel.gap, tokens::M3E_CONTROL_GAP);
        assert_eq!(panel.gap, 10.0);
        assert_eq!(panel.header, tokens::M3E_HEADER_HEIGHT);
        assert_eq!(panel.header, 44.0);
        assert_eq!(panel.start_header, tokens::M3E_HEADER_HEIGHT);
        assert!(panel.start_header_stacked);
        assert_eq!(panel.header_gap, tokens::M3E_HEADER_GAP);
        assert_eq!(panel.header_gap, 4.0);
        assert_eq!(panel.back_width, tokens::M3E_BACK_TARGET);
        assert_eq!(panel.back_width, 40.0);
        assert_eq!(panel.back_height, tokens::M3E_BACK_TARGET);
        assert_eq!(panel.back_height, 40.0);
        assert_eq!(panel.search_empty_note, "Every open app");
        assert_eq!(panel.notification_header, tokens::M3E_SECTION_HEIGHT);
        assert_eq!(panel.notification_header, 20.0);
        assert_eq!(panel.notification_header_text, tokens::M3E_LABEL_MEDIUM);
        assert_eq!(panel.section, tokens::M3E_SECTION_HEIGHT);
        assert_eq!(panel.section, 20.0);
        assert_eq!(panel.row, tokens::M3E_ROW_HEIGHT);
        assert_eq!(panel.row, 48.0);
        assert_eq!(panel.row_radius, tokens::M3E_ROW_RADIUS);
        assert_eq!(panel.row_radius, 16.0);
        assert_eq!(panel.field, tokens::M3E_FIELD_HEIGHT);
        assert_eq!(panel.field, 48.0);
        assert_eq!(panel.field_radius, tokens::M3E_SHAPE_MD);
        assert_eq!(panel.field_fill, tokens::MATERIAL_SURFACE_CONTAINER_HIGH);
        assert_eq!(panel.field_icon, tokens::M3E_ICON);
        assert_eq!(panel.focus_ring, tokens::M3E_FOCUS_RING);
        assert_eq!(panel.focus_ring, 3.0);
        assert!(panel.slider, "Material sliders drag");
        assert_eq!(panel.start_width, tokens::M3E_START_WIDTH);
        assert_eq!(panel.start_width, 560.0);
        assert_eq!(panel.start_max_height, tokens::M3E_START_MAX_HEIGHT);
        assert_eq!(panel.start_max_height, 676.0);
        assert_eq!(panel.start_min_height, tokens::M3E_START_MIN_HEIGHT);
        assert_eq!(panel.start_min_height, 246.0);
        assert!(panel.start_min_height < panel.start_max_height);
        assert_eq!(panel.search_width, tokens::M3E_PANEL_WIDTH);
        assert_eq!(panel.search_width, 360.0);
        assert_eq!(panel.search_height, tokens::M3E_SEARCH_MAX_HEIGHT);
        assert_eq!(panel.search_height, 676.0);
        assert_eq!(panel.search_min_height, tokens::BAR_PANEL_SEARCH_MIN_HEIGHT);
        assert_eq!(panel.search_min_height, 160.0);
        assert_eq!(panel.control_width, tokens::M3E_PANEL_WIDTH);
        assert_eq!(panel.control_height, tokens::M3E_QS_HEIGHT);
        assert_eq!(panel.control_height, 492.0);
        assert_eq!(panel.notifications_width, tokens::M3E_PANEL_WIDTH);
        assert_eq!(panel.calendar_width, tokens::M3E_PANEL_WIDTH);
        assert_eq!(panel.calendar_height, tokens::M3E_CALENDAR_PANEL_HEIGHT);
        assert_eq!(panel.overflow_width, tokens::M3E_PANEL_WIDTH);
        assert_eq!(panel.grid_cell, 76.0);
        assert_eq!(panel.grid_cell_width, tokens::M3E_START_GRID_COL_WIDTH);
        assert!((panel.grid_cell_width - 82.0).abs() <= 0.001);
        assert_eq!(
            panel.grid_cell_width * 6.0 + panel.grid_gap * 5.0,
            panel.start_width - panel.padding * 2.0,
            "six cells and five gaps fill the inner width"
        );
        assert_eq!(panel.grid_icon, tokens::M3E_GRID_ICON);
        assert_eq!(panel.grid_icon, 32.0);
        assert_eq!(panel.grid_gap, tokens::M3E_GRID_GAP);
        assert_eq!(panel.grid_gap, 8.0);
        assert_eq!(panel.grid_text, tokens::M3E_GRID_LABEL);
        assert_eq!(panel.grid_text.tracking, 0.0);
        assert_eq!(panel.grid_text_width, tokens::M3E_START_GRID_COL_WIDTH);
        assert!((panel.grid_text_width - 82.0).abs() <= 0.001);
        assert_eq!(panel.recent_height, 48.0);
        assert_eq!(panel.recent_icon, tokens::M3E_ICON);
        assert_eq!(panel.recent_icon, 24.0);
        assert_eq!(panel.recent_row_gap, 0.0);
        assert_eq!(panel.footer, tokens::M3E_POWER_ROW);
        assert_eq!(panel.footer, 48.0);
        assert_eq!(panel.empty, tokens::M3E_ROW_HEIGHT);
        assert_eq!(panel.title_text, tokens::M3E_TITLE_MEDIUM);
        assert_eq!(panel.label_text, tokens::M3E_LABEL_LARGE);
        assert_eq!(panel.detail_text, tokens::M3E_LABEL_MEDIUM);
        assert_eq!(panel.meta_text, tokens::M3E_LABEL_MEDIUM);
        assert_eq!(panel.section_text, tokens::M3E_LABEL_MEDIUM);
        assert_eq!(panel.field_text, tokens::M3E_BODY_LARGE);
        assert_eq!(panel.empty_text, tokens::M3E_LABEL_LARGE);
        assert!(panel.quote_query, "the no-match copy quotes the query");
        assert_eq!(panel.centre_width, tokens::M3E_PANEL_WIDTH);
        assert_eq!(panel.centre_width, 360.0);
        assert_eq!(panel.notification_row, tokens::M3E_NOTIFICATION_ROW);
        assert_eq!(panel.notification_row, 64.0);
        assert_eq!(panel.footer_target, tokens::M3E_FOOTER_TARGET);
        assert_eq!(panel.footer_target, 40.0);
        assert_eq!(panel.start_footer, tokens::M3E_FOOTER_HEIGHT);
        assert_eq!(panel.start_footer, panel.footer);
        assert_eq!(panel.more_height, tokens::M3E_SECTION_HEIGHT);
        assert_eq!(panel.recent_col_gap, tokens::M3E_PANEL_GAP);
        assert!(panel.footer_gear);
        assert!(panel.avatar_initial);
        assert_eq!(panel.avatar, tokens::M3E_AVATAR);
        assert_eq!(panel.avatar, 28.0);
        assert_eq!(panel.avatar_glyph, tokens::M3E_ICON);
        assert_eq!(panel.avatar_fill, tokens::MATERIAL_SURFACE_CONTAINER_HIGH);
        assert_eq!(panel.avatar_rim, 0.0);
        assert_eq!(panel.avatar_rim_ink, tokens::TRANSPARENT);
        assert_eq!(panel.avatar_ink, tokens::MATERIAL_TEXT);
        assert_eq!(panel.avatar_glyph_ink, tokens::MATERIAL_ON_SURFACE_VARIANT);
        assert_eq!(panel.power_menu, PowerMenuTokens::material());
        assert_eq!(panel.chip_h, tokens::M3E_CHIP_HEIGHT);
        assert_eq!(panel.chip_pad, tokens::M3E_CHIP_PAD);
        assert_eq!(panel.chip_pad, 8.0);
        assert_eq!(panel.chip_h, 24.0);
        assert_eq!(panel.chip_r, tokens::M3E_CHIP_RADIUS);
        assert_eq!(panel.chip_r, 8.0);
        assert_eq!(panel.chip_fill, tokens::MATERIAL_CHIP_FILL);
        assert_eq!(panel.chip_fill, tokens::MATERIAL_PRIMARY_CONTAINER);
        assert_eq!(panel.chip_ink, tokens::MATERIAL_CHIP_INK);
        assert_eq!(panel.chip_ink, tokens::MATERIAL_ON_PRIMARY_CONTAINER);
        assert_eq!(panel.menu_surface, tokens::MATERIAL_MENU_SURFACE);
        assert_eq!(panel.menu_surface, tokens::MATERIAL_SURFACE_CONTAINER_LOW);
        assert_eq!(panel.disabled_alpha, tokens::MATERIAL_STATE_DISABLED);
        assert_eq!(panel.disabled_alpha, 0.38);
        assert_eq!(panel.panel_travel, tokens::M3E_PANEL_TRAVEL);
        assert_eq!(panel.panel_travel, 8.0);
        assert_eq!(panel.enter_motion, tokens::M3E_PANEL_ENTER);
        assert_eq!(panel.exit_motion, tokens::M3E_PANEL_EXIT);
        assert_eq!(panel.grid_columns, tokens::M3E_START_GRID_COLUMNS);
        assert_eq!(panel.grid_columns, 6);
        assert_eq!(panel.fallback_4, tokens::PANEL_FALLBACK_4_WIDTH);
        assert_eq!(panel.fallback_4, 500.0);
        assert_eq!(panel.fallback_3, tokens::PANEL_FALLBACK_3_WIDTH);
        assert_eq!(panel.fallback_3, 380.0);
        assert_eq!(panel.recent_columns, tokens::M3E_RECENT_COLUMNS);
        assert_eq!(panel.recent_columns, 2);
        assert_eq!(panel.recent_rows_max, tokens::M3E_RECENT_ROWS_MAX);
        assert_eq!(panel.recent_rows_max, 3);
        assert_eq!(panel.calendar.header, tokens::M3E_CAL_HEADER);
        assert_eq!(panel.calendar.weekday, tokens::M3E_CAL_WEEKDAY);
        assert_eq!(panel.calendar.weeks, tokens::M3E_CAL_WEEKS);
        assert_eq!(panel.calendar.weeks, 6);
        assert_eq!(panel.calendar.cell_h, tokens::M3E_CAL_CELL_H);
        assert_eq!(panel.calendar.cell_r, tokens::M3E_CAL_TODAY / 2.0);
        assert_eq!(panel.calendar.today, tokens::M3E_CAL_TODAY);
        assert_eq!(panel.calendar.nav, tokens::M3E_CAL_NAV);
        assert_eq!(panel.calendar.nav_glyph, tokens::M3E_ICON);
        assert_eq!(panel.calendar.nav_glyph, 24.0);
        assert_eq!(panel.calendar.event, tokens::M3E_CAL_EVENT);
        assert_eq!(panel.calendar.gap, tokens::M3E_TITLE_GAP);
        assert_eq!(panel.calendar.week_row, tokens::M3E_WEEK_ROW);
        assert_eq!(panel.calendar.today_row, tokens::M3E_DAY_NUMBER);
        assert_eq!(panel.calendar.week_gap, tokens::M3E_NAV_GAP);
        assert_eq!(panel.calendar.week_radius, tokens::M3E_WEEK_ROW / 2.0);
        assert_eq!(
            panel.calendar.active_fill,
            tokens::MATERIAL_PRIMARY_CONTAINER
        );
        assert_eq!(
            panel.calendar.active_ink,
            Some(tokens::MATERIAL_ON_PRIMARY_CONTAINER)
        );
        assert_eq!(panel.calendar.day_text, tokens::M3E_HEADLINE_SMALL);
        assert_eq!(panel.calendar.today_fill, tokens::TRANSPARENT);
        assert_eq!(panel.calendar.today_padding, tokens::M3E_PANEL_GAP);
        assert_eq!(panel.media.card_h, tokens::M3E_QS_MEDIA_H);
        assert_eq!(panel.media.art, tokens::M3E_QS_MEDIA_ART);
        assert_eq!(panel.media.art_r, tokens::M3E_QS_MEDIA_ART_R);
        assert_eq!(panel.media.action, tokens::M3E_QS_MEDIA_TARGET);
        assert_eq!(panel.media.play, tokens::M3E_QS_MEDIA_TARGET);
        assert_eq!(panel.media.progress, tokens::M3E_QS_MEDIA_PROGRESS);
        assert_eq!(panel.media.padding, tokens::M3E_CONTROL_TILE_PAD);
        assert_eq!(panel.media.gap, tokens::M3E_TITLE_GAP);
        assert_eq!(panel.media.controls_gap, 0.0);
        assert_eq!(panel.media.info_gap, tokens::M3E_ROW_GAP);
        assert!(!panel.media.show_time);
        assert_eq!(panel.media.surface, tokens::MATERIAL_SURFACE_CONTAINER_HIGH);
        assert_eq!(panel.quick.columns, tokens::M3E_QS_COLUMNS);
        assert_eq!(panel.quick.columns, 2);
        assert_eq!(panel.quick.grid_rows, tokens::QUICK_TILE_ROWS);
        assert_eq!(panel.quick.grid_rows, 3);
        assert_eq!(panel.quick.tile_h, tokens::M3E_CONTROL_TILE_H);
        assert_eq!(panel.quick.tile_h, 64.0);
        assert_eq!(panel.quick.tile_icon, tokens::M3E_QS_TILE_ICON);
        assert_eq!(panel.quick.tile_icon_action, tokens::QUICK_TILE_ICON_ACTION);
        assert_eq!(panel.quick.tile_icon_action, 40.0);
        assert_eq!(panel.quick.tile_chevron, tokens::QUICK_TILE_CHEVRON);
        assert_eq!(panel.quick.tile_chevron, 14.0);
        assert_eq!(panel.quick.detail_row, tokens::QUICK_DETAIL_ROW);
        assert_eq!(panel.quick.detail_row, 30.0);
        assert_eq!(
            panel.quick.detail_visible_rows,
            tokens::QUICK_DETAIL_VISIBLE_ROWS
        );
        assert_eq!(panel.quick.detail_visible_rows, 5);
        assert_eq!(panel.quick.detail_spring, tokens::QUICK_DETAIL_SPRING);
        assert_eq!(panel.quick.tile_gap, tokens::M3E_QS_TILE_GAP);
        assert_eq!(panel.quick.status_row, 0.0);
        assert_eq!(panel.quick.tile_inner_gap, tokens::BAR_LABEL_GAP);
        assert_eq!(panel.quick.tile_title_text, tokens::M3E_LABEL_MEDIUM);
        assert_eq!(panel.quick.tile_detail_text, tokens::M3E_LABEL_MEDIUM);
        assert_eq!(panel.quick.tile_off_ink, tokens::MATERIAL_TEXT);
        assert_eq!(panel.quick.tile_circle_on_fill, tokens::TRANSPARENT);
        assert_eq!(panel.quick.row_gap, tokens::M3E_PANEL_GAP);
        assert!(panel.quick.combine_battery_gear);
        assert_eq!(panel.quick.tile_radius, tokens::M3E_SHAPE_MD);
        assert_eq!(panel.quick.tile_padding, tokens::M3E_CONTROL_TILE_PAD);
        assert_eq!(panel.quick.tile_glyph, tokens::M3E_ICON);
        assert_eq!(panel.quick.tile_circle, 0.0);
        assert_eq!(panel.quick.tile_circle_wash_alpha, 0.0);
        assert_eq!(panel.quick.tile_on_wash_alpha, 0.0);
        assert_eq!(
            panel.quick.tile_on_fill,
            Some(tokens::MATERIAL_PRIMARY_CONTAINER)
        );
        assert_eq!(
            panel.quick.tile_on_ink,
            Some(tokens::MATERIAL_ON_PRIMARY_CONTAINER)
        );
        assert_eq!(
            panel.quick.tile_off_fill,
            tokens::MATERIAL_SURFACE_CONTAINER_HIGH
        );
        assert_eq!(
            panel.quick.tile_disabled_fill,
            tokens::state_layer(
                tokens::MATERIAL_SURFACE_CONTAINER_LOW,
                tokens::MATERIAL_TEXT,
                tokens::MATERIAL_STATE_DISABLED_CONTAINER
            )
        );
        assert_eq!(
            panel.quick.tile_disabled_ink,
            tokens::state_layer(
                tokens::MATERIAL_SURFACE_CONTAINER,
                tokens::MATERIAL_TEXT,
                tokens::MATERIAL_STATE_DISABLED
            )
        );
        assert_eq!(
            panel.quick.tile_hover_on,
            tokens::state_layer(
                tokens::MATERIAL_PRIMARY_CONTAINER,
                tokens::MATERIAL_ON_PRIMARY_CONTAINER,
                tokens::MATERIAL_STATE_HOVER
            )
        );
        assert_eq!(
            panel.quick.tile_hover_off,
            tokens::state_layer(
                tokens::MATERIAL_SURFACE_CONTAINER_HIGH,
                tokens::MATERIAL_TEXT,
                tokens::MATERIAL_STATE_HOVER
            )
        );
        assert!(panel.quick.tile_disable_unavailable);
        assert!(!panel.quick.tile_detail_secondary);
        assert!(panel.quick.tile_wifi_state_glyph);
        assert_eq!(panel.quick.slider_row, tokens::M3E_SLIDER_ROW);
        assert_eq!(panel.quick.slider_height, tokens::M3E_CONTROL_SLIDER_H);
        assert_eq!(panel.quick.slider_radius, tokens::M3E_CONTROL_SLIDER_RADIUS);
        assert_eq!(panel.quick.slider_pad, tokens::M3E_CONTROL_SLIDER_PAD);
        assert_eq!(panel.quick.slider_style, SliderStyle::Drag);
        assert_eq!(panel.quick.slider_fill, tokens::MATERIAL_PRIMARY);
        assert_eq!(panel.quick.slider_track, tokens::MATERIAL_TRACK);
        assert_eq!(panel.quick.slider_ink_on, tokens::MATERIAL_ON_PRIMARY);
        assert_eq!(panel.quick.slider_ink_off, tokens::MATERIAL_TEXT);
        assert_eq!(panel.quick.slider_step_target, 0.0);
        assert_eq!(panel.quick.slider_gap, tokens::M3E_QS_SLIDER_GAP);
        assert!(
            !panel.quick.slider_output,
            "Material omits the output line to keep the 48 pt slider row"
        );
        assert_eq!(panel.quick.battery_row, tokens::M3E_BATTERY_ROW);
        assert_eq!(panel.quick.status_strip_h, tokens::M3E_QS_STATUS_STRIP_H);
        assert_eq!(panel.quick.status_strip_h, 48.0);
        assert!(panel.quick.status_strip);
        assert_eq!(
            panel.quick.status_strip_radius,
            tokens::M3E_QS_STATUS_STRIP_RADIUS
        );
        assert_eq!(
            panel.quick.status_strip_padding,
            tokens::M3E_QS_STATUS_STRIP_PADDING
        );
        assert_eq!(panel.quick.status_strip_gap, tokens::M3E_QS_STATUS_GAP);
        assert_eq!(
            panel.quick.status_strip_icon_gap,
            tokens::M3E_QS_STATUS_ICON_GAP
        );
        assert_eq!(panel.quick.status_strip_fill, tokens::TRANSPARENT);
        assert_eq!(
            panel.quick.status_strip_label_text,
            tokens::M3E_QS_STATUS_LABEL_TEXT
        );
        assert_eq!(
            panel.quick.status_strip_value_text,
            tokens::M3E_QS_STATUS_VALUE_TEXT
        );
        assert_eq!(panel.quick.status_strip_glyph, tokens::M3E_QS_STATUS_GLYPH);
        assert_eq!(
            panel.quick.status_strip_active_ink,
            tokens::MATERIAL_PRIMARY
        );
        assert_eq!(
            panel.quick.status_strip_known_ink,
            tokens::MATERIAL_TEXT_SECONDARY
        );
        assert_eq!(
            panel.quick.status_strip_unavailable_ink,
            tokens::state_layer(
                tokens::MATERIAL_SURFACE_CONTAINER,
                tokens::MATERIAL_TEXT,
                tokens::MATERIAL_STATE_DISABLED,
            )
        );
        assert_eq!(panel.quick.power_row, tokens::M3E_POWER_ROW);
        assert_eq!(panel.quick.battery_fill, tokens::TRANSPARENT);
        assert_eq!(panel.quick.battery_radius, 0.0);
        assert_eq!(panel.quick.battery_padding, 0.0);
        assert_eq!(panel.quick.battery_gap, tokens::M3E_PANEL_GAP);
        assert_eq!(panel.quick.battery_icon, tokens::M3E_ICON);
        assert_eq!(panel.quick.battery_charging_ink, tokens::MATERIAL_PRIMARY);
        assert_eq!(
            panel.quick.battery_unavailable_icon_ink,
            tokens::state_layer(
                tokens::MATERIAL_SURFACE_CONTAINER,
                tokens::MATERIAL_TEXT,
                tokens::MATERIAL_STATE_DISABLED
            )
        );
        assert_eq!(
            panel.quick.battery_unavailable_text_ink,
            tokens::state_layer(
                tokens::MATERIAL_SURFACE_CONTAINER,
                tokens::MATERIAL_TEXT,
                tokens::MATERIAL_STATE_DISABLED
            )
        );
        assert_eq!(panel.quick.battery_text, tokens::M3E_LABEL_LARGE);
        assert_eq!(panel.jump.width, tokens::M3E_MENU_WIDTH);
        assert_eq!(panel.jump.width, 200.0);
        assert_eq!(panel.jump.radius, tokens::M3E_MENU_RADIUS);
        assert_eq!(panel.jump.radius, 16.0);
        assert_eq!(panel.jump.padding, tokens::M3E_MENU_PADDING);
        assert_eq!(panel.jump.padding, 8.0);
        assert_eq!(panel.jump.header, tokens::M3E_MENU_TITLE);
        assert_eq!(panel.jump.header, 20.0);
        assert_eq!(panel.jump.header_icon, 20.0);
        assert_eq!(panel.jump.header_padding, 16.0);
        assert_eq!(panel.jump.title_gap, 8.0);
        assert_eq!(panel.jump.item, tokens::M3E_MENU_ITEM_H);
        assert_eq!(panel.jump.item, 48.0);
        assert_eq!(panel.jump.item_gap, 4.0);
        assert_eq!(panel.jump.item_radius, 16.0);
        assert_eq!(panel.jump.glyph, 24.0);
        assert_eq!(panel.jump.header_text, tokens::M3E_LABEL_LARGE);
        assert_eq!(panel.jump.text, tokens::M3E_LABEL_LARGE);
        assert_eq!(
            panel.jump.surface,
            Some(tokens::MATERIAL_SURFACE_CONTAINER_LOW)
        );
        assert!(!panel.jump.separators, "Material menus have no separators");
        assert_eq!(panel.bar_menu.width, 200.0);
        assert_eq!(
            panel.bar_menu.padding * 2.0 + panel.bar_menu.item * 2.0 + panel.bar_menu.item_gap,
            tokens::M3E_BAR_MENU_HEIGHT,
            "the Material bar menu is 200 x 116"
        );
        assert_eq!(panel.bar_menu.radius, 16.0);
        assert_eq!(panel.bar_menu.item, 48.0);
        assert_eq!(panel.bar_menu.surface, Some(tokens::MATERIAL_MENU_SURFACE));
        assert_eq!(
            panel.bar_menu.surface,
            Some(tokens::MATERIAL_SURFACE_CONTAINER_LOW)
        );
        assert_eq!(panel.preview.width, tokens::PREVIEW_CARD_WIDTH);
        assert_eq!(panel.preview.title_row, tokens::PREVIEW_TITLE_ROW);
        assert_eq!(panel.preview.icon, tokens::PREVIEW_ICON);
        assert_eq!(panel.preview.columns, tokens::PREVIEW_GRID_COLUMNS);
        assert_eq!(panel.preview.rows, tokens::PREVIEW_GRID_ROWS);
        assert_eq!(panel.preview.gap, tokens::PREVIEW_GRID_GAP);
        assert_eq!(panel.preview.padding, tokens::PREVIEW_PADDING);
        assert_eq!(panel.preview.radius, tokens::M3E_SHAPE_MD);
        assert_eq!(panel.preview.radius, 12.0);
        assert_eq!(panel.preview.title_text, tokens::M3E_LABEL_LARGE);
        assert_eq!(panel.preview.body_text, tokens::M3E_LABEL_LARGE);
        assert_eq!(
            panel.preview.surface,
            Some(tokens::MATERIAL_SURFACE_CONTAINER_HIGH)
        );
        assert_eq!(panel.preview.rim, tokens::HAIRLINE);
        assert_eq!(panel.preview.focus, tokens::MATERIAL_PRIMARY);
        assert!(!panel.preview.caret, "Material draws no caret");
        assert_eq!(panel.preview.close, tokens::PREVIEW_CLOSE_TARGET);
        assert_eq!(panel.preview.close_glyph, tokens::PREVIEW_CLOSE_GLYPH);
        assert!(panel.preview.animated);
        assert_eq!(
            panel.preview.enter_motion,
            Curve::Spring(tokens::M3E_EFFECTS_FAST)
        );
        assert_eq!(panel.preview.exit_motion, Curve::Instant);
        assert!(panel.preview.exit_instant);
        assert!(panel.jump.animated);
        assert_eq!(panel.jump.enter_motion, tokens::M3E_MENU_ENTER);
        assert_eq!(panel.jump.exit_motion, tokens::M3E_MENU_EXIT);
        assert!(!panel.jump.exit_instant);
        assert!(panel.bar_menu.animated);
        assert_eq!(panel.bar_menu.enter_motion, tokens::M3E_MENU_ENTER);
        assert_eq!(panel.bar_menu.exit_motion, tokens::M3E_MENU_EXIT);
        assert!(!panel.bar_menu.exit_instant);
        assert_ne!(
            panel.field_text.family,
            tokens::BAR_CLOCK_TEXT.family,
            "the panel fields are sans, never the mono bar clock"
        );
    }

    #[test]
    fn nothing_panel_tokens_match_the_spec() {
        use crate::tokens;
        let panel = PanelTokens::nothing();
        assert_eq!(panel.surface, tokens::NOTHING_BODY);
        assert_eq!(panel.rim, tokens::NOTHING_HAIRLINE_WIDTH);
        assert_eq!(panel.rim, 1.0);
        assert!(!panel.shadow);
        assert_eq!(panel.style, PanelStyle::Hairline);
        assert_eq!(panel.rim_style, RimStyle::Solid);
        assert_eq!(panel.body_top, tokens::NOTHING_BODY_TOP);
        assert_eq!(panel.body_bottom, tokens::NOTHING_BODY_BOTTOM);
        assert_eq!(panel.rim_top, tokens::NOTHING_HAIRLINE);
        assert_eq!(panel.rim_bottom, tokens::NOTHING_HAIRLINE);
        assert_eq!(panel.drop_shadow, tokens::BAR_DROP_SHADOW);
        assert!(!panel.crown);
        assert!(!panel.grain);
        assert_eq!(panel.focus_ring_color, Some(tokens::NOTHING_TEXT));
        assert_eq!(panel.panel_motion, PanelMotionKind::Fade);
        assert_eq!(panel.state_hover, tokens::NOTHING_HOVER);
        assert_eq!(panel.state_focus, tokens::NOTHING_HOVER);
        assert_eq!(panel.state_press, tokens::NOTHING_PRESS);
        assert_eq!(panel.radius, tokens::NOTHING_RADIUS_PANEL);
        assert_eq!(panel.radius, 24.0);
        assert_eq!(panel.padding, tokens::NOTHING_PANEL_PADDING);
        assert_eq!(panel.gap, tokens::NOTHING_PANEL_GAP);
        assert_eq!(panel.header, tokens::NOTHING_HEADER_HEIGHT);
        assert_eq!(panel.header, 24.0);
        assert_eq!(panel.section, tokens::NOTHING_SECTION);
        assert_eq!(panel.section, 16.0);
        assert_eq!(panel.row, tokens::NOTHING_ROW_HEIGHT);
        assert_eq!(panel.row, 40.0);
        assert_eq!(panel.row_radius, tokens::NOTHING_ROW_RADIUS);
        assert_eq!(panel.row_radius, 16.0);
        assert_eq!(panel.row_icon, tokens::NOTHING_ROW_ICON);
        assert_eq!(panel.row_padding, tokens::NOTHING_ROW_PADDING);
        assert_eq!(panel.row_padding, 8.0);
        assert_eq!(panel.row_label_text, tokens::NOTHING_SANS_BODY);
        assert_eq!(panel.row_detail_text, tokens::NOTHING_LABEL_TEXT);
        assert!(!panel.row_dedup_detail);
        assert_eq!(panel.list_gap, tokens::NOTHING_PANEL_GAP);
        assert_eq!(panel.list_gap, 8.0);
        assert_eq!(panel.search_row, tokens::NOTHING_ROW_HEIGHT);
        assert_eq!(panel.field, tokens::NOTHING_FIELD_H);
        assert_eq!(panel.field, 40.0);
        assert_eq!(panel.field_radius, 20.0);
        assert_eq!(panel.field_fill, tokens::NOTHING_GLASS_RAISED);
        assert_eq!(panel.field_radius, panel.field / 2.0);
        assert_eq!(panel.field_icon, tokens::NOTHING_FIELD_ICON);
        assert_eq!(panel.field_gap, tokens::NOTHING_PANEL_GAP);
        assert_eq!(panel.menu_radius, tokens::NOTHING_RADIUS_PANEL);
        assert_eq!(panel.menu_radius, 24.0);
        assert_eq!(panel.menu_width, tokens::NOTHING_JUMP_WIDTH);
        assert_eq!(panel.menu_item, tokens::NOTHING_MENU_ITEM);
        assert_eq!(panel.tile, tokens::NOTHING_QS_TILE_H);
        assert!(panel.slider, "Nothing sliders drag");
        assert_eq!(panel.focus_ring, tokens::NOTHING_FOCUS_RING);
        assert_eq!(panel.focus_ring, 1.5);
        assert_eq!(panel.start_width, tokens::NOTHING_START_WIDTH);
        assert_eq!(panel.start_width, 560.0);
        assert_eq!(panel.start_max_height, tokens::NOTHING_START_MAX_HEIGHT);
        assert_eq!(panel.start_max_height, 682.0);
        assert_eq!(panel.start_min_height, tokens::NOTHING_START_MIN_HEIGHT);
        assert_eq!(panel.start_min_height, 284.0);
        assert_eq!(panel.search_width, tokens::NOTHING_SEARCH_WIDTH);
        assert_eq!(panel.search_width, 420.0);
        assert_eq!(panel.search_height, tokens::NOTHING_PANEL_ROOM_MAX);
        assert_eq!(panel.search_min_height, tokens::NOTHING_SEARCH_MIN_HEIGHT);
        assert_eq!(panel.search_min_height, 160.0);
        assert_eq!(panel.control_width, tokens::NOTHING_QS_WIDTH);
        assert_eq!(panel.control_width, 380.0);
        assert_eq!(panel.control_height, tokens::NOTHING_QS_H);
        assert_eq!(panel.control_height, 526.0);
        assert_eq!(panel.notifications_width, tokens::NOTHING_CENTRE_WIDTH);
        assert_eq!(panel.calendar_width, tokens::NOTHING_CENTRE_WIDTH);
        assert_eq!(panel.calendar_height, tokens::NOTHING_CAL_BLOCK);
        assert_eq!(panel.calendar_height, 240.0);
        assert_eq!(panel.overflow_width, tokens::NOTHING_OVERFLOW_WIDTH);
        assert_eq!(panel.overflow_width, 360.0);
        assert_eq!(panel.grid_cell, tokens::NOTHING_GRID_CELL_H);
        assert_eq!(panel.grid_cell, 76.0);
        assert_eq!(panel.grid_cell_width, tokens::NOTHING_GRID_COL_WIDTH);
        assert_eq!(panel.grid_columns, 6);
        assert_eq!(
            panel.grid_cell_width * 6.0 + panel.grid_gap * 5.0,
            panel.start_width - panel.padding * 2.0,
            "six columns and five gaps fill the 528 pt inner width"
        );
        assert_eq!(panel.grid_icon, tokens::NOTHING_GRID_ICON);
        assert_eq!(panel.grid_icon, 32.0);
        assert_eq!(panel.grid_gap, tokens::NOTHING_GRID_GAP);
        assert_eq!(panel.grid_gap, 8.0);
        assert_eq!(panel.grid_text, tokens::NOTHING_LABEL_TEXT);
        assert_eq!(panel.grid_text_width, tokens::NOTHING_GRID_COL_WIDTH);
        assert_eq!(panel.recent_height, tokens::NOTHING_RECENT_H);
        assert_eq!(panel.recent_height, 48.0);
        assert_eq!(panel.recent_icon, tokens::NOTHING_RECENT_ICON);
        assert_eq!(panel.recent_icon, 28.0);
        assert_eq!(panel.recent_columns, tokens::NOTHING_RECENT_COLUMNS);
        assert_eq!(panel.recent_columns, 2);
        assert_eq!(panel.recent_rows_max, tokens::NOTHING_RECENT_ROWS_MAX);
        assert_eq!(panel.footer, tokens::NOTHING_FOOTER_H);
        assert_eq!(panel.footer, 48.0);
        assert_eq!(panel.footer_target, tokens::NOTHING_FOOTER_TARGET);
        assert_eq!(panel.footer_target, 28.0);
        assert_eq!(panel.start_footer, tokens::NOTHING_FOOTER_H);
        assert_eq!(panel.start_footer, panel.footer);
        assert_eq!(panel.more_height, tokens::NOTHING_SECTION);
        assert_eq!(panel.recent_col_gap, tokens::NOTHING_PANEL_GAP);
        assert_eq!(panel.recent_row_gap, tokens::BAR_LABEL_GAP);
        assert_eq!(panel.start_header, tokens::NOTHING_START_HEADER_H);
        assert_eq!(panel.start_header, 40.0);
        assert_eq!(panel.start_title_text, tokens::NOTHING_SANS_TITLE);
        assert_eq!(panel.start_title_text.size, 13.0);
        assert_eq!(panel.start_title_text.weight, 600.0);
        assert_eq!(
            panel.search_title_text,
            tokens::NOTHING_SANS_TITLE,
            "search and overflow headers use the sans title face"
        );
        assert_eq!(panel.overflow_title_text, tokens::NOTHING_SANS_TITLE);
        assert_eq!(panel.start_title, "START");
        assert_eq!(panel.all_apps_title, "ALL APPS");
        assert_eq!(panel.search_title, "SEARCH");
        assert_eq!(panel.more_apps_title, "MORE APPS");
        assert_eq!(panel.pinned_title, "PINNED");
        assert_eq!(panel.recommended_title, "RECOMMENDED");
        assert_eq!(panel.notifications_title, "NOTIFICATIONS");
        assert_eq!(panel.clear_label, "CLEAR ALL");
        assert_eq!(panel.search_empty_note, "Every open app");
        assert_eq!(panel.notification_header, tokens::NOTHING_NOTIF_SECTION);
        assert_eq!(panel.notification_header, 20.0);
        assert_eq!(panel.notification_header_text, tokens::NOTHING_LABEL_TEXT);
        assert_eq!(
            panel.notification_title_text,
            tokens::NOTHING_STRONG_TITLE_TEXT
        );
        assert_eq!(panel.notification_title_text.size, 12.0);
        assert_eq!(panel.notification_title_text.weight, 600.0);
        assert_eq!(panel.notification_section_gap, tokens::NOTHING_PANEL_GAP);
        assert_eq!(panel.clear_gap, tokens::NOTHING_PANEL_GAP);
        assert_eq!(panel.media_title_text, tokens::NOTHING_STRONG_TITLE_TEXT);
        assert!(panel.overflow_bar_plan);
        assert!(panel.footer_gear, "Nothing Start carries the settings gear");
        assert!(panel.avatar_initial);
        assert_eq!(panel.centre_layout, CentreLayout::Combined);
        assert_eq!(panel.power_menu, PowerMenuTokens::nothing());
        assert_eq!(
            panel.empty,
            tokens::NOTHING_ROW_HEIGHT + tokens::NOTHING_PANEL_GAP * 0.5
        );
        assert_eq!(panel.empty, 44.0);
        assert_eq!(panel.title_text, tokens::NOTHING_SANS_TITLE);
        assert_eq!(panel.label_text, tokens::NOTHING_SANS_BODY);
        assert_eq!(panel.detail_text, tokens::NOTHING_LABEL_TEXT);
        assert_eq!(panel.meta_text, tokens::NOTHING_LABEL_TEXT);
        assert_eq!(panel.section_text, tokens::NOTHING_LABEL_TEXT);
        assert_eq!(panel.field_text, tokens::NOTHING_SANS_BODY);
        assert_eq!(panel.empty_text, tokens::NOTHING_SANS_BODY);
        assert!(panel.quote_query);
        assert_eq!(panel.centre_width, tokens::NOTHING_CENTRE_WIDTH);
        assert_eq!(panel.centre_width, 380.0);
        assert_eq!(panel.notification_row, tokens::NOTHING_NOTIF_ROW);
        assert_eq!(panel.notification_row, 56.0);
        assert_eq!(panel.notification_gap, tokens::NOTHING_NOTIF_GAP);
        assert_eq!(panel.notification_gap, 4.0);
        assert_eq!(panel.notification_slack, 0.0);
        assert_eq!(panel.notification_row_padding, tokens::NOTHING_ROW_PADDING);
        assert_eq!(panel.notification_min_height, 0.0);
        assert_eq!(
            panel.notification_max_height,
            tokens::NOTHING_NOTIF_MAX_HEIGHT
        );
        assert!(!panel.notification_meta_line);
        assert!(panel.notification_icon_plate);
        assert_eq!(
            panel.overflow_max_height,
            tokens::NOTHING_OVERFLOW_MAX_HEIGHT
        );
        assert!(!panel.empty_note_stretched);
        assert_eq!(panel.clear_height, tokens::NOTHING_CLEAR_H);
        assert_eq!(panel.clear_height, 32.0);
        assert_eq!(panel.clear_width, tokens::NOTHING_CLEAR_W);
        assert_eq!(panel.clear_width, 96.0);
        assert_eq!(panel.clear_border, tokens::NOTHING_HAIRLINE_WIDTH);
        assert_eq!(panel.clear_border_color, tokens::NOTHING_HAIRLINE);
        assert_eq!(panel.clear_radius, 16.0);
        assert_eq!(panel.clear_fill, tokens::TRANSPARENT);
        assert_eq!(panel.clear_text, tokens::NOTHING_LABEL_TEXT);
        assert_eq!(panel.clear_ink, tokens::NOTHING_TEXT);
        assert!(panel.clear_motion);
        assert_eq!(panel.chip_h, tokens::NOTHING_CHIP_H);
        assert_eq!(panel.chip_h, 20.0);
        assert_eq!(panel.chip_r, tokens::NOTHING_CHIP_R);
        assert_eq!(panel.chip_r, 10.0);
        assert_eq!(panel.chip_label, "NEW");
        assert_eq!(panel.chip_text, tokens::NOTHING_CHIP_TEXT);
        assert_eq!(panel.chip_text.size, 9.0);
        assert_eq!(panel.chip_text.weight, 600.0);
        assert_eq!(panel.user_name_text, tokens::NOTHING_NAME_TEXT);
        assert_eq!(panel.user_name_text.size, 13.0);
        assert_eq!(panel.user_name_text.weight, 600.0);
        assert_eq!(panel.chip_fill, tokens::NOTHING_ACCENT);
        assert_eq!(panel.chip_ink, tokens::NOTHING_TEXT);
        assert_eq!(panel.menu_surface, tokens::NOTHING_BODY);
        assert_eq!(panel.disabled_alpha, 0.32);
        assert_eq!(panel.panel_travel, 0.0);
        assert_eq!(panel.enter_motion, tokens::NOTHING_FADE);
        assert_eq!(panel.exit_motion, tokens::NOTHING_FADE);
        assert_eq!(panel.start_plan, StartPlanKind::FillRoom);
        assert_eq!(panel.fallback_4, tokens::PANEL_FALLBACK_4_WIDTH);
        assert_eq!(panel.fallback_3, tokens::PANEL_FALLBACK_3_WIDTH);

        assert_eq!(panel.quick.columns, tokens::QUICK_TILE_COLUMNS);
        assert_eq!(panel.quick.columns, 2);
        assert_eq!(panel.quick.grid_rows, tokens::QUICK_TILE_ROWS);
        assert_eq!(panel.quick.grid_rows, 3);
        assert_eq!(panel.quick.tile_h, tokens::NOTHING_QS_TILE_H);
        assert_eq!(panel.quick.tile_h, 64.0);
        assert_eq!(panel.quick.tile_icon_action, tokens::QUICK_TILE_ICON_ACTION);
        assert_eq!(panel.quick.tile_icon_action, 40.0);
        assert_eq!(panel.quick.tile_chevron, tokens::QUICK_TILE_CHEVRON);
        assert_eq!(panel.quick.tile_chevron, 14.0);
        assert_eq!(panel.quick.detail_row, tokens::QUICK_DETAIL_ROW);
        assert_eq!(panel.quick.detail_row, 30.0);
        assert_eq!(
            panel.quick.detail_visible_rows,
            tokens::QUICK_DETAIL_VISIBLE_ROWS
        );
        assert_eq!(panel.quick.detail_visible_rows, 5);
        assert_eq!(panel.quick.detail_spring, tokens::QUICK_DETAIL_SPRING);
        assert_eq!(panel.quick.tile_gap, tokens::NOTHING_QS_GAP);
        assert_eq!(panel.quick.status_row, tokens::NOTHING_QS_STATUS_H);
        assert_eq!(panel.quick.tile_radius, tokens::NOTHING_RADIUS_TILE);
        assert_eq!(panel.quick.tile_padding, tokens::NOTHING_QS_TILE_PADDING);
        assert_eq!(panel.quick.tile_glyph, tokens::NOTHING_QS_TOGGLE_GLYPH);
        assert_eq!(panel.quick.tile_circle, 0.0);
        assert_eq!(panel.quick.tile_on_fill, Some(tokens::NOTHING_RAISED));
        assert_eq!(panel.quick.tile_on_ink, Some(tokens::NOTHING_TEXT));
        assert_eq!(panel.quick.tile_off_fill, tokens::NOTHING_RAISED);
        assert_eq!(panel.quick.tile_border, tokens::NOTHING_HAIRLINE_WIDTH);
        assert_eq!(panel.quick.tile_border_color, tokens::NOTHING_HAIRLINE);
        assert_eq!(panel.quick.tile_disabled_fill, tokens::NOTHING_RAISED);
        assert_eq!(panel.quick.tile_disabled_ink, tokens::NOTHING_TEXT_FAINT);
        assert_eq!(panel.quick.tile_hover_on, tokens::NOTHING_HOVER);
        assert_eq!(panel.quick.tile_hover_off, tokens::NOTHING_HOVER);
        assert!(panel.quick.tile_disable_unavailable);
        assert!(panel.quick.tile_detail_secondary);
        assert!(!panel.quick.tile_wifi_state_glyph);
        assert_eq!(panel.quick.tile_inner_gap, tokens::NOTHING_PANEL_GAP);
        assert_eq!(panel.quick.tile_title_text, tokens::NOTHING_SANS_BODY);
        assert_eq!(panel.quick.tile_detail_text, tokens::NOTHING_LABEL_TEXT);
        assert_eq!(panel.quick.tile_off_ink, tokens::NOTHING_TEXT_SECONDARY);
        assert_eq!(panel.quick.tile_circle_on_fill, tokens::TRANSPARENT);
        assert_eq!(panel.quick.row_gap, tokens::NOTHING_QS_GAP);
        assert_eq!(panel.quick.row_gap, 10.0);
        assert!(!panel.quick.combine_battery_gear);
        assert_eq!(panel.quick.slider_row, tokens::NOTHING_QS_SLIDER_H);
        assert_eq!(panel.quick.slider_row, 48.0);
        assert_eq!(panel.quick.slider_height, tokens::NOTHING_QS_SLIDER_H);
        assert_eq!(panel.quick.slider_radius, tokens::NOTHING_QS_SLIDER_RADIUS);
        assert_eq!(panel.quick.slider_pad, tokens::NOTHING_QS_SLIDER_PAD);
        assert_eq!(panel.quick.slider_style, SliderStyle::Drag);
        assert_eq!(panel.quick.slider_fill, tokens::NOTHING_TEXT);
        assert_eq!(panel.quick.slider_ink_on, tokens::NOTHING_BODY);
        assert_eq!(panel.quick.slider_ink_off, tokens::NOTHING_TEXT);
        assert_eq!(panel.quick.slider_track, tokens::NOTHING_TRACK);
        assert_eq!(panel.quick.slider_step_target, 0.0);
        assert_eq!(panel.quick.slider_gap, tokens::NOTHING_QS_SLIDER_GAP);
        assert!(panel.quick.slider_output);
        assert_eq!(panel.quick.battery_row, tokens::NOTHING_QS_BATTERY_H);
        assert_eq!(panel.quick.battery_row, 40.0);
        assert_eq!(
            panel.quick.status_strip_h,
            tokens::NOTHING_QS_STATUS_STRIP_H
        );
        assert_eq!(panel.quick.status_strip_h, 40.0);
        assert!(panel.quick.status_strip);
        assert_eq!(
            panel.quick.status_strip_radius,
            tokens::NOTHING_QS_STATUS_STRIP_RADIUS
        );
        assert_eq!(
            panel.quick.status_strip_padding,
            tokens::NOTHING_QS_STATUS_STRIP_PADDING
        );
        assert_eq!(panel.quick.status_strip_gap, tokens::NOTHING_QS_STATUS_GAP);
        assert_eq!(
            panel.quick.status_strip_icon_gap,
            tokens::NOTHING_QS_STATUS_ICON_GAP
        );
        assert_eq!(panel.quick.status_strip_fill, tokens::TRANSPARENT);
        assert_eq!(
            panel.quick.status_strip_label_text,
            tokens::NOTHING_QS_STATUS_LABEL_TEXT
        );
        assert_eq!(
            panel.quick.status_strip_value_text,
            tokens::NOTHING_QS_STATUS_VALUE_TEXT
        );
        assert_eq!(panel.quick.status_strip_glyph, tokens::NOTHING_TRAY_GLYPH);
        assert_eq!(panel.quick.status_strip_active_ink, tokens::NOTHING_TEXT);
        assert_eq!(panel.quick.status_strip_known_ink, tokens::NOTHING_TEXT);
        assert_eq!(
            panel.quick.status_strip_unavailable_ink,
            tokens::NOTHING_TEXT_FAINT
        );
        assert_eq!(panel.quick.power_row, 0.0);
        assert_eq!(panel.quick.battery_fill, tokens::TRANSPARENT);
        assert_eq!(panel.quick.battery_radius, tokens::NOTHING_RADIUS_TILE);
        assert_eq!(panel.quick.battery_padding, 0.0);
        assert_eq!(panel.quick.battery_gap, tokens::NOTHING_PANEL_GAP);
        assert_eq!(panel.quick.battery_icon, tokens::NOTHING_TRAY_GLYPH);
        assert_eq!(panel.quick.battery_charging_ink, tokens::NOTHING_TEXT);
        assert_eq!(panel.quick.battery_known_ink, tokens::NOTHING_TEXT);
        assert_ne!(panel.quick.battery_charging_ink, tokens::ACCENT_GREEN);
        assert_eq!(
            panel.quick.battery_unavailable_icon_ink,
            tokens::NOTHING_TEXT_FAINT
        );
        assert_eq!(
            panel.quick.battery_unavailable_text_ink,
            tokens::NOTHING_TEXT_FAINT
        );
        assert_eq!(panel.quick.battery_text, tokens::NOTHING_LABEL_TEXT);

        assert_eq!(panel.media.card_h, tokens::NOTHING_QS_MEDIA_H);
        assert_eq!(panel.media.card_h, 64.0);
        assert_eq!(panel.media.art, tokens::NOTHING_QS_MEDIA_ART);
        assert_eq!(panel.media.art, 40.0);
        assert_eq!(panel.media.art_r, tokens::NOTHING_QS_MEDIA_ART_R);
        assert_eq!(panel.media.art_r, 8.0);
        assert_eq!(panel.media.action, tokens::NOTHING_QS_MEDIA_TARGET);
        assert_eq!(panel.media.play, tokens::NOTHING_QS_MEDIA_TARGET);
        assert_eq!(panel.media.action, 32.0);
        assert_eq!(panel.media.progress, tokens::NOTHING_QS_MEDIA_PROGRESS);
        assert_eq!(panel.media.progress, 2.0);
        assert_eq!(panel.media.surface, tokens::NOTHING_RAISED);

        assert_eq!(panel.calendar.header, tokens::NOTHING_CAL_HEADER);
        assert_eq!(panel.calendar.month_text, tokens::NOTHING_SANS_TITLE);
        assert!(panel.calendar.month_upper);
        assert_eq!(panel.calendar.weekday_text, tokens::NOTHING_CAPTION_TEXT);
        assert_eq!(panel.calendar.weekday_text.size, 9.0);
        assert_eq!(panel.calendar.cell_text, tokens::NOTHING_SANS_BODY);
        assert_eq!(panel.calendar.cell_text.size, 12.0);
        assert_eq!(panel.calendar.today_text, tokens::NOTHING_LABEL_TEXT);
        assert_eq!(panel.calendar.selected_ring, tokens::BAR_CAL_SELECTED_RING);
        assert_eq!(panel.calendar.selected_ring, 1.5);
        assert_eq!(panel.calendar.selected_ring_ink, tokens::NOTHING_TEXT);
        assert_eq!(panel.calendar.adjacent_ink, tokens::NOTHING_ADJACENT_INK);
        assert_eq!(panel.calendar.adjacent_ink.a, 0.38);
        assert_eq!(panel.calendar.today_disc_fill, Some(tokens::NOTHING_ACCENT));
        assert_eq!(panel.calendar.today_disc_ink, tokens::NOTHING_TEXT);
        assert_eq!(panel.calendar.weekday, tokens::NOTHING_CAL_WEEKDAY);
        assert_eq!(panel.calendar.weeks, tokens::NOTHING_CAL_WEEKS);
        assert_eq!(panel.calendar.cell_h, tokens::NOTHING_CAL_CELL_H);
        assert_eq!(panel.calendar.cell_h, 26.0);
        assert_eq!(panel.calendar.cell_r, tokens::NOTHING_CAL_TODAY / 2.0);
        assert_eq!(panel.calendar.today, tokens::NOTHING_CAL_TODAY);
        assert_eq!(panel.calendar.today, 22.0);
        assert_eq!(panel.calendar.nav, tokens::NOTHING_CAL_NAV);
        assert_eq!(panel.calendar.event, tokens::NOTHING_CAL_EVENT);
        assert_eq!(panel.calendar.gap, tokens::NOTHING_CAL_BLOCK_GAP);
        assert_eq!(panel.calendar.gap, 12.0);
        assert_eq!(panel.calendar.week_row, tokens::NOTHING_CAL_WEEKDAY);
        assert_eq!(panel.calendar.today_row, tokens::NOTHING_CAL_TODAY);
        assert_eq!(panel.calendar.week_gap, tokens::BAR_LABEL_GAP);
        assert_eq!(panel.calendar.week_radius, tokens::NOTHING_CAL_TODAY / 2.0);
        assert_eq!(panel.calendar.active_fill, tokens::NOTHING_ACCENT);
        assert_eq!(panel.calendar.active_ink, Some(tokens::NOTHING_TEXT));
        assert_eq!(panel.calendar.day_text, tokens::NOTHING_SANS_BODY);
        assert_eq!(panel.calendar.today_fill, tokens::NOTHING_RAISED);
        assert_eq!(panel.calendar.today_padding, tokens::NOTHING_PANEL_GAP);

        let jump = MenuTokens::jump_nothing();
        assert_eq!(jump.width, tokens::NOTHING_JUMP_WIDTH);
        assert_eq!(jump.width, 220.0);
        assert_eq!(jump.radius, tokens::NOTHING_RADIUS_PANEL);
        assert_eq!(jump.radius, 24.0);
        assert_eq!(jump.padding, tokens::NOTHING_MENU_PADDING);
        assert_eq!(jump.padding, 6.0);
        assert_eq!(jump.header, tokens::NOTHING_JUMP_HEADER);
        assert_eq!(jump.header, 44.0);
        assert_eq!(jump.header_icon, tokens::NOTHING_ROW_ICON);
        assert_eq!(jump.item, tokens::NOTHING_MENU_ITEM);
        assert_eq!(jump.item, 36.0);
        assert_eq!(jump.item_radius, tokens::NOTHING_RADIUS_TILE);
        assert_eq!(jump.item_radius, 16.0);
        assert_eq!(jump.glyph, tokens::NOTHING_MENU_GLYPH);
        assert_eq!(jump.row_padding, tokens::NOTHING_ROW_PADDING);
        assert_eq!(jump.text, tokens::NOTHING_MENU_TEXT);
        assert_eq!(jump.surface, Some(tokens::NOTHING_BODY));
        assert!(!jump.separators);
        assert!(jump.animated);
        assert_eq!(jump.enter_motion, tokens::NOTHING_FADE);
        assert_eq!(jump.exit_motion, tokens::NOTHING_FADE);
        assert!(!jump.exit_instant);

        let bar_menu = MenuTokens::bar_nothing();
        assert_eq!(bar_menu.width, tokens::NOTHING_BAR_MENU_WIDTH);
        assert_eq!(bar_menu.width, 188.0);
        assert_eq!(bar_menu.radius, tokens::NOTHING_RADIUS_PANEL);
        assert_eq!(bar_menu.padding, tokens::NOTHING_MENU_PADDING);
        assert_eq!(bar_menu.padding, 6.0);
        assert_eq!(bar_menu.header, 0.0);
        assert_eq!(bar_menu.item, tokens::NOTHING_MENU_ITEM);
        assert_eq!(bar_menu.item_radius, tokens::NOTHING_RADIUS_TILE);
        assert_eq!(bar_menu.surface, Some(tokens::NOTHING_BODY));
        assert!(!bar_menu.separators);
        assert!(bar_menu.animated);
        assert_eq!(bar_menu.enter_motion, tokens::NOTHING_FADE);
        assert_eq!(bar_menu.exit_motion, tokens::NOTHING_FADE);
        assert!(!bar_menu.exit_instant);

        let preview = PreviewTokens::nothing();
        assert_eq!(preview.width, tokens::PREVIEW_CARD_WIDTH);
        assert_eq!(preview.width, 196.0);
        assert_eq!(preview.title_row, tokens::PREVIEW_TITLE_ROW);
        assert_eq!(preview.icon, tokens::PREVIEW_ICON);
        assert_eq!(preview.columns, tokens::PREVIEW_GRID_COLUMNS);
        assert_eq!(preview.rows, tokens::PREVIEW_GRID_ROWS);
        assert_eq!(preview.gap, tokens::PREVIEW_GRID_GAP);
        assert_eq!(preview.padding, tokens::PREVIEW_PADDING);
        assert_eq!(preview.radius, tokens::NOTHING_RADIUS_PANEL);
        assert_eq!(preview.radius, 24.0);
        assert_eq!(preview.surface, Some(tokens::NOTHING_BODY));
        assert_eq!(preview.rim, tokens::NOTHING_HAIRLINE);
        assert_eq!(preview.focus, tokens::NOTHING_ACCENT);
        assert!(!preview.caret, "the Nothing preview has no caret");
        assert_eq!(preview.close, tokens::PREVIEW_CLOSE_TARGET);
        assert_eq!(preview.close_glyph, tokens::PREVIEW_CLOSE_GLYPH);
        assert!(preview.animated);
        assert_eq!(preview.enter_motion, tokens::NOTHING_FADE);
        assert_eq!(preview.exit_motion, tokens::NOTHING_FADE);
        assert!(!preview.exit_instant);

        assert_eq!(panel.jump, jump);
        assert_eq!(panel.bar_menu, bar_menu);
        assert_eq!(panel.preview, preview);
        assert_eq!(ThemeTokens::for_theme(Theme::Nthing).panel(), panel);
        assert_ne!(ThemeTokens::for_theme(Theme::Ios).panel(), panel);
        assert_ne!(ThemeTokens::for_theme(Theme::Haze).panel(), panel);
        assert_ne!(ThemeTokens::for_theme(Theme::Material).panel(), panel);
        assert_ne!(
            ThemeTokens::for_theme(Theme::Haze).panel(),
            PanelTokens::ios(),
            "Haze paints its own sheet panel"
        );
    }

    #[test]
    fn nothing_panel_heights_and_contrast_fit_the_rooms() {
        use crate::tokens;
        let panel = PanelTokens::nothing();
        assert!(
            panel.control_height > tokens::NOTHING_PANEL_ROOM,
            "the parity grid and root content scroll inside the room"
        );
        assert!(panel.start_max_height <= tokens::NOTHING_PANEL_ROOM_MAX);
        assert!(
            tokens::NOTHING_CENTRE_FIXED_HEIGHT + panel.notification_row
                <= tokens::NOTHING_PANEL_ROOM
        );
        assert!(
            panel.grid_columns(panel.start_width - panel.padding * 2.0) == 6,
            "Nothing Start keeps six columns at 528 pt inner width"
        );
        let ratio = |a: crate::rune::Color, b: crate::rune::Color| {
            let (hi, lo) = if a.luminance() >= b.luminance() {
                (a.luminance(), b.luminance())
            } else {
                (b.luminance(), a.luminance())
            };
            (hi + 0.05) / (lo + 0.05)
        };
        let chip = ratio(panel.chip_ink, panel.chip_fill);
        assert!(chip >= 4.5, "Nothing chip ink is {chip:.2}:1");
        let body = ratio(tokens::NOTHING_TEXT, panel.surface);
        assert!(body >= 4.5, "Nothing label ink is {body:.2}:1");
    }

    #[test]
    fn material_tonal_roles_are_ordered() {
        use crate::tokens;
        let lowest = tokens::MATERIAL_PAGE.luminance();
        let low = tokens::M3E_PANEL_CONTAINER_LOW.luminance();
        let container = tokens::MATERIAL_CONTAINER.luminance();
        let high = tokens::MATERIAL_CONTAINER_HOVER.luminance();
        assert!(
            lowest < low,
            "the low container sits above the page: {lowest} vs {low}"
        );
        assert!(
            low < container,
            "the container sits above the low step: {low} vs {container}"
        );
        assert!(
            container < high,
            "a field sits above the container: {container} vs {high}"
        );
        assert_eq!(
            tokens::MATERIAL_CONTAINER_LOW,
            tokens::M3E_PANEL_CONTAINER_LOW
        );
        assert_eq!(tokens::MATERIAL_CONTAINER_LOW.hex(), "#0e0e0eff");
        assert_eq!(tokens::MATERIAL_CONTAINER.hex(), "#171717ff");
        assert_eq!(
            tokens::MATERIAL_SURFACE_CONTAINER,
            tokens::MATERIAL_CONTAINER
        );
        assert_eq!(
            tokens::MATERIAL_SURFACE_CONTAINER_HIGH,
            tokens::MATERIAL_CONTAINER_HOVER,
            "the high container"
        );
        assert_eq!(
            tokens::MATERIAL_SURFACE_CONTAINER_LOW,
            tokens::M3E_PANEL_GLASS_FALLBACK,
            "menus ride the shared dense glass fallback"
        );
        assert_eq!(
            tokens::MATERIAL_PRIMARY_CONTAINER,
            tokens::MATERIAL_ON_PRIMARY,
            "the on-state fill is the measured #004850"
        );
        assert_eq!(
            tokens::MATERIAL_ON_PRIMARY_CONTAINER,
            tokens::MATERIAL_PRIMARY_FIXED,
            "the on-state ink is the measured #A9ECF0"
        );
        assert_eq!(tokens::MATERIAL_STATE_DISABLED_CONTAINER, 0.12);
        assert_eq!(tokens::MATERIAL_STATE_DISABLED, 0.38);
    }

    #[test]
    fn m3e_springs_match_the_named_stiffness() {
        use crate::tokens;
        for (spring, stiffness, zeta, name) in [
            (tokens::M3E_SPATIAL_FAST, 1400.0, 0.9, "spatial fast"),
            (tokens::M3E_SPATIAL_DEFAULT, 700.0, 0.9, "spatial default"),
            (tokens::M3E_EFFECTS_FAST, 3800.0, 1.0, "effects fast"),
        ] {
            let error = (spring.stiffness() - stiffness).abs() / stiffness;
            assert!(
                error <= 0.02,
                "{name}: stiffness {} is {:.1}% off {stiffness}",
                spring.stiffness(),
                error * 100.0
            );
            assert!(
                (spring.zeta() - zeta).abs() <= 0.01,
                "{name}: damping {} is not {zeta}",
                spring.zeta()
            );
        }
    }

    #[test]
    fn material_contrast_pairs() {
        use crate::tokens;
        let ratio = |a: crate::rune::Color, b: crate::rune::Color| {
            let (hi, lo) = if a.luminance() >= b.luminance() {
                (a.luminance(), b.luminance())
            } else {
                (b.luminance(), a.luminance())
            };
            (hi + 0.05) / (lo + 0.05)
        };
        for (ink, fill, name) in [
            (
                tokens::MATERIAL_ON_PRIMARY_CONTAINER,
                tokens::MATERIAL_PRIMARY_CONTAINER,
                "on-primary-container on the on-state fill",
            ),
            (
                tokens::MATERIAL_TEXT,
                tokens::MATERIAL_SURFACE_CONTAINER_LOW,
                "on-surface on the island plate",
            ),
            (
                tokens::MATERIAL_ON_SURFACE_VARIANT,
                tokens::MATERIAL_SURFACE_CONTAINER_LOW,
                "on-surface-variant on the island plate",
            ),
            (
                tokens::MATERIAL_TEXT,
                tokens::MATERIAL_SURFACE_CONTAINER,
                "on-surface on the panel",
            ),
            (
                tokens::MATERIAL_TEXT,
                tokens::state_layer(
                    tokens::MATERIAL_SURFACE_CONTAINER_LOW,
                    tokens::MATERIAL_TEXT,
                    tokens::MATERIAL_STATE_FOCUS,
                ),
                "on-surface on the focused open target",
            ),
        ] {
            let got = ratio(ink, fill);
            assert!(got > 4.5, "{name} is {got:.2}:1, under the 4.5 floor");
        }
    }

    #[test]
    fn panel_heights_and_start_max_fit_the_minimum_rooms() {
        use crate::tokens;
        let ios = PanelTokens::ios();
        let material = PanelTokens::material();
        assert_eq!(ios.control_height, 550.0);
        assert!(
            ios.control_height > 476.0,
            "the parity grid and root content scroll inside the 476 pt room"
        );
        assert_eq!(material.control_height, 492.0);
        assert!(
            material.control_height > tokens::M3E_PANEL_ROOM,
            "the parity grid and root content scroll inside the 472 pt room"
        );
        assert_eq!(ios.start_max_height, 600.0);
        assert!(ios.start_max_height <= tokens::BAR_PANEL_ROOM_MAX_IOS);
        assert_eq!(material.start_max_height, 676.0);
        assert!(material.start_max_height <= tokens::M3E_PANEL_ROOM_MAX);
        assert_eq!(tokens::M3E_CENTRE_FIXED_HEIGHT, 366.0);
        assert!(
            tokens::M3E_CENTRE_FIXED_HEIGHT + material.notification_row <= tokens::M3E_PANEL_ROOM,
            "the centre fixed base plus one notification row fits 472 pt"
        );
    }

    #[test]
    fn panel_grid_columns_follow_the_inner_width_thresholds() {
        let ios = PanelTokens::ios();
        assert_eq!(ios.grid_columns, 6);
        assert_eq!(ios.grid_columns(536.0), 6);
        assert_eq!(ios.grid_columns(500.0), 6);
        assert_eq!(ios.grid_columns(499.9), 4);
        assert_eq!(ios.grid_columns(380.0), 4);
        assert_eq!(ios.grid_columns(379.9), 3);
        assert_eq!(ios.grid_columns(0.0), 3);
        let material = PanelTokens::material();
        assert_eq!(material.grid_columns, 6);
        assert_eq!(material.grid_columns(536.0), 6);
        assert_eq!(material.grid_columns(500.0), 6);
        assert_eq!(material.grid_columns(499.9), 4);
        assert_eq!(material.grid_columns(380.0), 4);
        assert_eq!(material.grid_columns(379.9), 3);
    }

    #[test]
    fn panel_chip_pairs_meet_the_contrast_floor() {
        let ratio = |a: crate::rune::Color, b: crate::rune::Color| {
            let (hi, lo) = if a.luminance() >= b.luminance() {
                (a.luminance(), b.luminance())
            } else {
                (b.luminance(), a.luminance())
            };
            (hi + 0.05) / (lo + 0.05)
        };
        let material = PanelTokens::material();
        let material_ratio = ratio(material.chip_ink, material.chip_fill);
        assert!(
            material_ratio >= 4.5,
            "Material chip ink is {material_ratio:.2}:1"
        );
        let ios = PanelTokens::ios();
        let fill = crate::tokens::state_layer(ios.menu_surface, ios.chip_ink, ios.chip_fill.a);
        let ios_ratio = ratio(ios.chip_ink, fill);
        assert!(ios_ratio >= 4.5, "iOS chip ink is {ios_ratio:.2}:1");
    }

    #[test]
    fn device_page_tokens_pin_heights_and_per_theme_defaults() {
        use crate::tokens;
        let ios = PanelTokens::ios().device;
        assert_eq!(ios.header, tokens::DEVICE_HEADER);
        assert_eq!(ios.header, 44.0);
        assert_eq!(ios.row, tokens::DEVICE_ROW);
        assert_eq!(ios.row, 48.0);
        assert_eq!(ios.back, tokens::DEVICE_TARGET);
        assert!(ios.back >= 32.0, "back target is above the 32 pt floor");
        assert_eq!(ios.back_glyph, tokens::DEVICE_BACK_GLYPH);
        assert_eq!(ios.lock_glyph, tokens::DEVICE_LOCK_GLYPH);
        assert_eq!(ios.status_glyph, tokens::DEVICE_STATUS_GLYPH);
        assert_eq!(ios.list_gap, tokens::DEVICE_LIST_GAP);
        assert_eq!(ios.card, tokens::DEVICE_CARD_H);
        assert_eq!(ios.card_fill, crate::ios_tokens::IOS_RAISED_FILL);
        assert_eq!(ios.card_radius, tokens::BAR_QS_TILE_RADIUS);
        assert_eq!(ios.row_radius, tokens::BAR_ISLAND_TILE_RADIUS);
        assert_eq!(ios.row_meta_text, tokens::BAR_PANEL_META_TEXT);
        assert_eq!(ios.button_h, tokens::DEVICE_BUTTON_H);
        assert_eq!(ios.button_radius, tokens::DEVICE_BUTTON_H / 2.0);
        assert_eq!(ios.button_fill, tokens::PILL_BONE);
        assert_eq!(ios.button_ink, tokens::PILL_INK);
        assert_eq!(
            ios.toggle_w.max(ios.toggle_h),
            tokens::DEVICE_TOGGLE_W.max(tokens::DEVICE_TOGGLE_H)
        );
        assert_eq!(ios.toggle_knob, tokens::DEVICE_TOGGLE_KNOB);
        assert_eq!(ios.active_ink, tokens::ACCENT_CYAN);

        let material = PanelTokens::material().device;
        assert_eq!(material.header, 44.0);
        assert_eq!(material.row, 48.0);
        assert_eq!(material.back, tokens::M3E_BACK_TARGET);
        assert_eq!(material.card_fill, tokens::M3E_QS_DETAIL_SURFACE);
        assert_eq!(material.card_radius, tokens::M3E_QS_DETAIL_CARD_RADIUS);
        assert_eq!(material.row_radius, tokens::M3E_QS_DETAIL_ROW_RADIUS);
        assert_eq!(material.row_meta_text, tokens::M3E_LABEL_SMALL);
        assert_eq!(material.button_fill, tokens::MATERIAL_PRIMARY);
        assert_eq!(material.button_ink, tokens::MATERIAL_ON_PRIMARY);
        assert_eq!(material.toggle_on_fill, tokens::MATERIAL_PRIMARY);
        assert_eq!(material.active_ink, tokens::MATERIAL_PRIMARY);

        let nothing = PanelTokens::nothing().device;
        assert_eq!(nothing.header, 44.0);
        assert_eq!(nothing.row, 48.0);
        assert_eq!(nothing.back, tokens::DEVICE_TARGET);
        assert_eq!(nothing.card_fill, tokens::NOTHING_RAISED);
        assert_eq!(nothing.row_radius, tokens::NOTHING_ROW_RADIUS);
        assert_eq!(nothing.row_meta_text, tokens::NOTHING_LABEL_TEXT);
        assert_eq!(nothing.button_fill, tokens::NOTHING_TEXT);
        assert_eq!(nothing.button_ink, tokens::NOTHING_BODY);
        assert_eq!(nothing.active_ink, tokens::NOTHING_ACCENT);

        let haze = PanelTokens::haze(tokens::HAZE_ACCENT).device;
        assert_eq!(haze.header, 44.0);
        assert_eq!(haze.row, 48.0);
        assert_eq!(haze.card_fill, tokens::HAZE_RAISED);
        assert_eq!(haze.card_radius, tokens::HAZE_PANEL_QS_TILE_RADIUS);
        assert_eq!(haze.row_meta_text, tokens::HAZE_CAPTION_TEXT);
        assert_eq!(haze.button_fill, tokens::HAZE_TEAL);
        assert_eq!(haze.button_ink, tokens::TEXT_PRIMARY);
        assert_eq!(haze.active_ink, tokens::HAZE_ACCENT);

        let ratio = |a: crate::rune::Color, b: crate::rune::Color| {
            let (hi, lo) = if a.luminance() >= b.luminance() {
                (a.luminance(), b.luminance())
            } else {
                (b.luminance(), a.luminance())
            };
            (hi + 0.05) / (lo + 0.05)
        };
        for (name, device) in [
            ("ios", ios),
            ("material", material),
            ("nothing", nothing),
            ("haze", haze),
        ] {
            let button = ratio(device.button_ink, device.button_fill);
            assert!(
                button >= 4.5,
                "{name} device primary button contrast is {button:.2}:1"
            );
        }
    }

    #[test]
    fn tray_overflow_tokens_pin_dimensions_and_per_theme_defaults() {
        use crate::tokens;
        let ios = PanelTokens::ios().tray_overflow;
        assert_eq!(ios.width, tokens::TRAY_OVERFLOW_PANEL_WIDTH);
        assert_eq!(ios.width, 320.0);
        assert_eq!(ios.target, tokens::TRAY_OVERFLOW_TARGET);
        assert_eq!(ios.target, 36.0);
        assert!(ios.target >= 32.0, "targets clear the 32 pt hit floor");
        assert_eq!(ios.glyph, tokens::TRAY_OVERFLOW_GLYPH);
        assert_eq!(ios.glyph, 24.0);
        assert_eq!(ios.row, tokens::TRAY_OVERFLOW_ROW);
        assert_eq!(ios.row, 36.0);
        assert_eq!(ios.columns, 8);
        assert_eq!(ios.max_height, 220.0);
        assert_eq!(ios.empty_height, 20.0);
        assert_eq!(ios.plate_fill, crate::ios_tokens::IOS_RAISED_FILL);
        assert_eq!(ios.plate_radius, tokens::TRAY_OVERFLOW_PLATE_RADIUS);
        assert_eq!(ios.label_text, tokens::BAR_PANEL_META_TEXT);
        assert_eq!(ios.header_text, tokens::BAR_PANEL_HEADER_TEXT);
        assert_eq!(ios.header_text.size, 15.0);
        assert_eq!(ios.header_text.weight, 600.0);
        assert_eq!(ios.monogram_text.size, 10.0);
        assert_eq!(ios.title, "Hidden tray icons");

        let material = PanelTokens::material().tray_overflow;
        assert_eq!(material.width, 320.0);
        assert_eq!(material.target, 36.0);
        assert_eq!(material.glyph, 24.0);
        assert_eq!(material.row, 36.0);
        assert_eq!(
            material.plate_fill,
            tokens::state_layer(
                tokens::MATERIAL_SURFACE_CONTAINER,
                tokens::MATERIAL_TEXT,
                tokens::MATERIAL_STATE_HOVER,
            )
        );
        assert_eq!(material.plate_radius, tokens::TRAY_OVERFLOW_PLATE_RADIUS);
        assert_eq!(material.label_text, tokens::M3E_LABEL_MEDIUM);
        assert_eq!(material.header_text, tokens::M3E_TITLE_MEDIUM);
        assert_eq!(material.title, "Hidden tray icons");

        let nothing = PanelTokens::nothing().tray_overflow;
        assert_eq!(nothing.width, tokens::TRAY_OVERFLOW_PANEL_WIDTH);
        assert_eq!(nothing.width, 320.0);
        assert_eq!(nothing.plate_fill, tokens::NOTHING_RAISED);
        assert_eq!(nothing.plate_radius, tokens::TRAY_OVERFLOW_PLATE_RADIUS);
        assert_eq!(nothing.label_text, tokens::NOTHING_LABEL_TEXT);
        assert_eq!(nothing.header_text, tokens::NOTHING_SANS_TITLE);
        assert_eq!(nothing.title, "HIDDEN ICONS");

        let haze = PanelTokens::haze(tokens::HAZE_ACCENT).tray_overflow;
        assert_eq!(haze.width, 320.0);
        assert_eq!(haze.plate_fill, tokens::HAZE_RAISED);
        assert_eq!(haze.plate_radius, tokens::TRAY_OVERFLOW_PLATE_RADIUS);
        assert_eq!(haze.label_text, tokens::HAZE_CAPTION_TEXT);
        assert_eq!(haze.header_text, tokens::HAZE_PANEL_TITLE_TEXT);
        assert_eq!(haze.title, "Hidden tray icons");

        for (name, overflow) in [
            ("ios", ios),
            ("material", material),
            ("nothing", nothing),
            ("haze", haze),
        ] {
            assert!(
                overflow.row >= overflow.target,
                "{name} row fits its target"
            );
            assert_eq!(
                overflow.empty_height, 20.0,
                "{name} caption row stays compact"
            );
            assert_eq!(overflow.glyph, 24.0, "{name} shares the glyph token");
        }
    }

    #[test]
    fn search_tokens_pin_geometry_and_per_theme_defaults() {
        use crate::tokens;
        let ios = PanelTokens::ios().search;
        assert_eq!(ios.pane_width, tokens::SEARCH_ACTIONS_WIDTH);
        assert_eq!(ios.pane_width, 196.0);
        assert_eq!(ios.result_row, tokens::SEARCH_RESULT_ROW);
        assert_eq!(ios.result_row, 44.0);
        assert_eq!(ios.section_header, tokens::SEARCH_SECTION_HEADER);
        assert_eq!(ios.section_header, 28.0);
        assert_eq!(ios.action_row, tokens::SEARCH_ACTION_ROW);
        assert_eq!(ios.action_row, 36.0);
        assert_eq!(ios.footer, tokens::SEARCH_FOOTER);
        assert_eq!(ios.footer, 32.0);
        assert_eq!(ios.divider_width, tokens::SEARCH_DIVIDER_WIDTH);
        assert_eq!(ios.divider_color, tokens::HAIRLINE);
        assert_eq!(ios.selected_fill, crate::ios_tokens::IOS_CARD_FILL);
        assert_eq!(ios.focus_fill, crate::ios_tokens::IOS_CARD_FILL);
        assert_eq!(ios.row_radius, tokens::BAR_ISLAND_TILE_RADIUS);
        assert_eq!(ios.hit_icon, tokens::SEARCH_HIT_ICON);
        assert_eq!(ios.action_icon, tokens::SEARCH_ACTION_ICON);
        assert_eq!(ios.section_text, tokens::BAR_PANEL_SECTION_TEXT);
        assert_eq!(ios.action_text, tokens::BAR_PANEL_TITLE_TEXT);
        assert_eq!(ios.focus_ring_color, None);
        assert_eq!(ios.overlay_fill, crate::ios_tokens::IOS_GLASS_FALLBACK);
        assert_eq!(ios.overlay_rim, tokens::BAR_PANEL_RIM_FILL);
        assert_eq!(ios.overlay_rim_width, tokens::BAR_ISLAND_RIM_WIDTH);
        assert_eq!(ios.overlay_radius, tokens::BAR_PANEL_RADIUS);
        assert_eq!(ios.overlay_field_fill, crate::ios_tokens::IOS_RAISED_FILL);

        let material = PanelTokens::material().search;
        assert_eq!(material.pane_width, 196.0);
        assert_eq!(material.row_radius, tokens::M3E_ROW_RADIUS);
        assert_eq!(
            material.selected_fill,
            tokens::state_layer(
                tokens::MATERIAL_SURFACE_CONTAINER,
                tokens::MATERIAL_TEXT,
                tokens::MATERIAL_STATE_FOCUS,
            )
        );
        assert_eq!(
            material.hover_fill,
            tokens::state_layer(
                tokens::MATERIAL_SURFACE_CONTAINER,
                tokens::MATERIAL_TEXT,
                tokens::MATERIAL_STATE_HOVER,
            )
        );
        assert_eq!(material.section_text, tokens::M3E_LABEL_MEDIUM);
        assert_eq!(material.action_text, tokens::M3E_LABEL_MEDIUM);
        assert_eq!(material.focus_ring, tokens::M3E_FOCUS_RING);
        assert_eq!(material.focus_ring_color, Some(tokens::MATERIAL_PRIMARY));
        assert_eq!(material.overlay_fill, tokens::M3E_PANEL_GLASS_FALLBACK);
        assert_eq!(
            material.overlay_rim_width,
            tokens::M3E_PANEL_GLASS_RIM_WIDTH
        );
        assert_eq!(material.overlay_rim, tokens::M3E_PANEL_GLASS_RIM_TOP);
        assert_eq!(material.overlay_radius, tokens::M3E_PANEL_GLASS_RADIUS);
        assert_eq!(
            material.overlay_field_fill,
            tokens::MATERIAL_SURFACE_CONTAINER_HIGH
        );

        let nothing = PanelTokens::nothing().search;
        assert_eq!(nothing.pane_width, 196.0);
        assert_eq!(nothing.divider_color, tokens::NOTHING_HAIRLINE);
        assert_eq!(nothing.selected_fill, tokens::NOTHING_HOVER);
        assert_eq!(nothing.row_radius, tokens::NOTHING_ROW_RADIUS);
        assert_eq!(nothing.action_text, tokens::NOTHING_ROW_TITLE_TEXT);
        assert_eq!(nothing.focus_ring_color, Some(tokens::NOTHING_TEXT));
        assert_eq!(nothing.overlay_fill, tokens::NOTHING_BODY);
        assert_eq!(nothing.overlay_rim, tokens::NOTHING_HAIRLINE);
        assert_eq!(nothing.overlay_rim_width, tokens::NOTHING_HAIRLINE_WIDTH);
        assert_eq!(nothing.overlay_radius, tokens::NOTHING_RADIUS_PANEL);
        assert_eq!(nothing.overlay_field_fill, tokens::NOTHING_RAISED);

        let haze = PanelTokens::haze(tokens::HAZE_ACCENT).search;
        assert_eq!(haze.pane_width, 196.0);
        assert_eq!(haze.divider_color, tokens::HAZE_BORDER);
        assert_eq!(haze.selected_fill, tokens::HAZE_HOVER);
        assert_eq!(haze.row_radius, tokens::HAZE_PANEL_ROW_RADIUS);
        assert_eq!(haze.focus_ring, tokens::HAZE_PANEL_FOCUS_RING);
        assert_eq!(haze.focus_ring_color, Some(tokens::HAZE_ACCENT));
        assert_eq!(haze.overlay_fill, tokens::HAZE_PAGE);
        assert_eq!(haze.overlay_rim, tokens::HAZE_BORDER);
        assert_eq!(haze.overlay_rim_width, tokens::PANEL_EDGE_WIDTH);
        assert_eq!(haze.overlay_radius, tokens::HAZE_PANEL_RADIUS);
        assert_eq!(haze.overlay_field_fill, tokens::HAZE_RAISED);

        for (name, search) in [
            ("ios", ios),
            ("material", material),
            ("nothing", nothing),
            ("haze", haze),
        ] {
            assert_eq!(search.pane_width, 196.0, "{name} action pane");
            assert_eq!(search.result_row, 44.0, "{name} hit row");
            assert_eq!(search.section_header, 28.0, "{name} section header");
            assert_eq!(search.action_row, 36.0, "{name} action row");
            assert_eq!(search.footer, 32.0, "{name} footer");
            assert!(search.divider_width > 0.0, "{name} divider");
            assert!(
                search.hit_icon >= 16.0 && search.hit_icon <= 20.0,
                "{name} hit icon"
            );
            assert!(
                search.action_icon >= 16.0 && search.action_icon <= 20.0,
                "{name} action icon"
            );
            assert!(
                search.empty_height >= search.result_row,
                "{name} empty block"
            );
            assert_eq!(search.overlay_width, 720.0, "{name} overlay width");
            assert_eq!(search.overlay_max_height, 560.0, "{name} overlay max");
            assert_eq!(search.overlay_min_height, 96.0, "{name} overlay min");
            assert_eq!(search.overlay_top, 120.0, "{name} overlay top");
            assert_eq!(search.footer, 32.0, "{name} overlay footer");
            assert!(search.overlay_radius >= 16.0, "{name} radius");
            assert!(
                search.overlay_field_height >= 32.0,
                "{name} overlay field target"
            );
            assert!(
                search.overlay_min_height <= search.overlay_max_height,
                "{name} overlay height range"
            );
        }
    }
}
