//! Design tokens for Openotch.
//!
//! Rune colours are linear sRGB with straight alpha, so each colour below is the
//! linear form of the documented sRGB hex value. Alpha is carried as-is.

use rune::color::{srgb_decode, srgb_encode};
use rune::tok::TextStyle;
use rune::{Color, Curve, Easing, Family, Shadow, Spring};

/// Base surface behind the notch content: `#0B0B0C` in sRGB.
pub const SURFACE_BASE: Color = Color {
    r: 0.003_346_5,
    g: 0.003_346_5,
    b: 0.003_676_5,
    a: 1.0,
};

/// Raised surface (rows, drawers, unselected controls): `#1C1C1D` in sRGB.
pub const SURFACE_RAISED: Color = Color {
    r: 0.011_612_2,
    g: 0.011_612_2,
    b: 0.012_286_5,
    a: 1.0,
};

/// Hover and selected control fill: `#222223` in sRGB.
pub const SURFACE_HOVER: Color = Color {
    r: 0.015_996_3,
    g: 0.015_996_3,
    b: 0.016_807_4,
    a: 1.0,
};

/// The default raised card fill: an alias of [`SURFACE_RAISED`].
pub const CARD_FILL: Color = SURFACE_RAISED;
/// The default hover, row and tile fill: an alias of [`SURFACE_HOVER`].
pub const CARD_FILL_HOVER: Color = SURFACE_HOVER;

/// Top of the Black body's vertical gradient: `#101012` in sRGB.
pub const BODY_TOP_BLACK: Color = Color {
    r: 0.005_181_5,
    g: 0.005_181_5,
    b: 0.006_048_8,
    a: 1.0,
};

/// Bottom of the Black body's vertical gradient: `#0B0B0C` in sRGB.
pub const BODY_BOTTOM_BLACK: Color = SURFACE_BASE;

/// Top of the Graphite body's vertical gradient: `#1C1C20` in sRGB.
pub const BODY_TOP_GRAPHITE: Color = Color {
    r: 0.011_612_2,
    g: 0.011_612_2,
    b: 0.014_443_8,
    a: 1.0,
};

/// Bottom of the Graphite body's vertical gradient: `#0F0F10` in sRGB.
pub const BODY_BOTTOM_GRAPHITE: Color = Color {
    r: 0.004_777_0,
    g: 0.004_777_0,
    b: 0.005_181_5,
    a: 1.0,
};

/// Opaque Graphite body: `#1C1C1D` in sRGB (`0.011_612_2` linear).
pub const GRAPHITE_BASE: Color = Color {
    r: 0.011_612_2,
    g: 0.011_612_2,
    b: 0.012_286_5,
    a: 1.0,
};

/// Opaque Graphite raised fill: `#26262C` in sRGB (`0.019_382_4` / `0.025_186_9` linear).
pub const GRAPHITE_RAISED: Color = Color {
    r: 0.019_382_4,
    g: 0.019_382_4,
    b: 0.025_186_9,
    a: 1.0,
};

/// Opaque Graphite hover fill: `#2E2E34` in sRGB (`0.027_320_9` / `0.034_339_8` linear).
pub const GRAPHITE_HOVER: Color = Color {
    r: 0.027_320_9,
    g: 0.027_320_9,
    b: 0.034_339_8,
    a: 1.0,
};

/// Translucent Glass body: the Black body `#0B0B0C` at 86% alpha, no blur.
pub const GLASS_BASE: Color = Color {
    r: 0.003_346_5,
    g: 0.003_346_5,
    b: 0.003_676_5,
    a: 0.86,
};

/// Translucent Glass raised fill: the Black raised `#1C1C1D` at 90% alpha, no blur.
pub const GLASS_RAISED: Color = Color {
    r: 0.011_612_2,
    g: 0.011_612_2,
    b: 0.012_286_5,
    a: 0.90,
};

/// Translucent Glass hover fill: the Black hover `#222223` at 92% alpha, no blur.
pub const GLASS_HOVER: Color = Color {
    r: 0.015_996_3,
    g: 0.015_996_3,
    b: 0.016_807_4,
    a: 0.92,
};

/// Primary text: `#EFEDE8` in sRGB.
pub const TEXT_PRIMARY: Color = Color {
    r: 0.863_157_2,
    g: 0.846_873_2,
    b: 0.806_952_3,
    a: 1.0,
};

/// Secondary text: `#B9B6AE` in sRGB.
pub const TEXT_SECONDARY: Color = Color {
    r: 0.485_149_9,
    g: 0.467_783_8,
    b: 0.423_267_7,
    a: 1.0,
};

/// Faint text for disabled labels and units: `#7A7874` in sRGB.
pub const TEXT_FAINT: Color = Color {
    r: 0.194_617_8,
    g: 0.187_820_8,
    b: 0.174_647_4,
    a: 1.0,
};

/// The Island's 1.5 pt outer rim: warm bone `#EFEDE8` at 55% alpha.
///
/// The floating island reads as glass: one thin bone highlight over a subtle
/// desaturated band, not a bright white ring. The 3 pt band at 16% sits inside
/// this 1.5 pt rim so the 30 pt pill shows a single edge, not two outlines.
pub const ISLAND_RIM: Color = Color {
    r: 0.863_157_2,
    g: 0.846_873_2,
    b: 0.806_952_3,
    a: 0.55,
};

/// The Island's 3 pt inner band: desaturated blue-grey `#525A68` at 16% alpha.
pub const ISLAND_BAND: Color = Color {
    r: 0.084_376_2,
    g: 0.102_241_7,
    b: 0.138_431_6,
    a: 0.16,
};

/// The Notch's 1 px outer rim: near-black `#19191A`, so the flush bar sits on
/// the display edge without a bright outline.
pub const NOTCH_RIM: Color = Color {
    r: 0.009_721_2,
    g: 0.009_721_2,
    b: 0.010_329_8,
    a: 1.0,
};

/// The Notch's 1 px inner bone highlight: `#EFEDE8` at 8% alpha.
pub const NOTCH_INNER: Color = Color {
    r: 0.863_157_2,
    g: 0.846_873_2,
    b: 0.806_952_3,
    a: 0.08,
};

/// The Island's outer rim width in points.
pub const ISLAND_RIM_WIDTH: f32 = 1.5;
/// The Island's inner band width in points.
pub const ISLAND_BAND_WIDTH: f32 = 3.0;
/// The Notch's outer rim width in points.
pub const NOTCH_RIM_WIDTH: f32 = 1.0;
/// The Notch's inner bone highlight width in points.
pub const NOTCH_INNER_WIDTH: f32 = 1.0;

/// Hairlines and separators that sit lighter than the surface: `#2A2A2E`.
pub const HAIRLINE: Color = Color {
    r: 0.023_153_4,
    g: 0.023_153_4,
    b: 0.027_320_9,
    a: 1.0,
};

/// The 1 px card outline: primary text `#EFEDE8` at 8% alpha.
pub const CARD_BORDER: Color = Color {
    r: 0.863_157_2,
    g: 0.846_873_2,
    b: 0.806_952_3,
    a: 0.08,
};

/// The dashed "empty" card outline: primary text `#EFEDE8` at 28% alpha.
pub const DASH_BORDER: Color = Color {
    r: 0.863_157_2,
    g: 0.846_873_2,
    b: 0.806_952_3,
    a: 0.28,
};

/// Progress and slider tracks: primary text `#EFEDE8` at 12% alpha.
pub const TRACK: Color = Color {
    r: 0.863_157_2,
    g: 0.846_873_2,
    b: 0.806_952_3,
    a: 0.12,
};

/// How much of the raised surface is mixed into the page for an unfilled
/// slider track.
///
/// The empty half of a slider reads as a dark grey component, not a pale tint
/// of the accent: the bright fill stays the only accent-coloured half. The value
/// and glyph are drawn directly with per-position ink, dark on the bright fill
/// and light on the dark track.
pub const SLIDER_TRACK_RAISED_MIX: f32 = 0.55;

/// Corner radius of the small page-coloured chip carrying a slider value or glyph.
pub const SLIDER_CHIP_RADIUS: f32 = 6.0;
/// Fixed height of the slider value/glyph chip in points.
pub const SLIDER_CHIP_HEIGHT: f32 = 22.0;
/// Horizontal padding inside the slider value/glyph chip in points.
pub const SLIDER_CHIP_PADDING: f32 = 6.0;

/// The Material/Haze sheet's 1 pt top rim: white at 10% alpha.
pub const PANEL_EDGE_TOP: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.10,
};

/// The Material/Haze sheet's 1 pt bottom rim: white at 2% alpha.
pub const PANEL_EDGE_BOTTOM: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.02,
};

/// The width of the Material/Haze sheet rim in points.
pub const PANEL_EDGE_WIDTH: f32 = 1.0;

/// The Material/Haze sheet's outer contact shadow: black at 45% alpha, offset
/// 14 pt down and inset 10 pt by its negative spread so only a soft contact
/// strip shows under the body.
pub const PANEL_DROP_SHADOW: Shadow = Shadow {
    x: 0.0,
    y: 14.0,
    blur: 0.0,
    spread: -10.0,
    color: Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.45,
    },
    inset: false,
};

/// The sheet's inset crown light: a 1 pt white line at 10% alpha along the top
/// inner edge, so the panel reads as lit from above.
pub const PANEL_CROWN_LIGHT: Shadow = Shadow {
    x: 0.0,
    y: 1.0,
    blur: 0.0,
    spread: 0.0,
    color: Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 0.10,
    },
    inset: true,
};

/// How far a raised tile's fill is lifted toward white at its top edge.
pub const TILE_TOP_LIGHTEN: f32 = 0.05;

/// A raised tile's inset crown light: a 1 pt white line at 10% alpha.
pub const TILE_CROWN_LIGHT: Shadow = Shadow {
    x: 0.0,
    y: 1.0,
    blur: 0.0,
    spread: 0.0,
    color: Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 0.10,
    },
    inset: true,
};

/// A raised tile's soft inner bottom shadow: black at 22% alpha.
pub const TILE_INNER_SHADOW: Shadow = Shadow {
    x: 0.0,
    y: -2.0,
    blur: 6.0,
    spread: 0.0,
    color: Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.22,
    },
    inset: true,
};

/// Subtle hover wash for icon buttons and rail targets: `#EFEDE8` at 6% alpha.
pub const RAIL_HOVER: Color = Color {
    r: 0.863_157_2,
    g: 0.846_873_2,
    b: 0.806_952_3,
    a: 0.06,
};

/// Unselected rail glyphs: primary text `#EFEDE8` at 55% alpha.
pub const RAIL_IDLE: Color = Color {
    r: 0.863_157_2,
    g: 0.846_873_2,
    b: 0.806_952_3,
    a: 0.55,
};

/// Hover wash for raised tiles: primary text `#EFEDE8` at 4% alpha.
pub const TILE_HOVER: Color = Color {
    r: 0.863_157_2,
    g: 0.846_873_2,
    b: 0.806_952_3,
    a: 0.04,
};

/// Hover wash for calculator keys: primary text `#EFEDE8` at 6% alpha.
pub const KEY_HOVER: Color = Color {
    r: 0.863_157_2,
    g: 0.846_873_2,
    b: 0.806_952_3,
    a: 0.06,
};

/// The cyan state accent: `#5BD7E8` in sRGB / `0.1046, 0.6795, 0.8070` linear.
pub const ACCENT_CYAN: Color = Color {
    r: 0.104_616_5,
    g: 0.679_542_5,
    b: 0.806_952_3,
    a: 1.0,
};

/// The cyan state accent as straight sRGB bytes, for the persisted default.
pub const ACCENT_CYAN_RGB: [u8; 3] = [0x5B, 0xD7, 0xE8];

/// Diameter of the accent colour swatch in points.
pub const ACCENT_SWATCH_SIZE: f32 = 16.0;
/// Corner radius of the accent colour swatch in points.
pub const ACCENT_SWATCH_RADIUS: f32 = 8.0;

/// The blue semantic accent: `#0A84FF` in sRGB / `0.0030, 0.2307, 1.0000` linear.
pub const ACCENT_BLUE: Color = Color {
    r: 0.003_035_3,
    g: 0.230_74,
    b: 1.0,
    a: 1.0,
};

/// The purple semantic accent: `#D085F5` in sRGB / `0.6308, 0.2346, 0.9131` linear.
pub const ACCENT_PURPLE: Color = Color {
    r: 0.630_757_1,
    g: 0.234_550_6,
    b: 0.913_098_7,
    a: 1.0,
};

/// The green semantic accent: `#30D158` in sRGB / `0.0296, 0.6376, 0.0976` linear.
pub const ACCENT_GREEN: Color = Color {
    r: 0.029_556_8,
    g: 0.637_596_9,
    b: 0.097_587_3,
    a: 1.0,
};

/// The amber semantic accent: `#FFB454` in sRGB / `1.0000, 0.4564, 0.0887` linear.
pub const ACCENT_AMBER: Color = Color {
    r: 1.0,
    g: 0.456_411,
    b: 0.088_655_6,
    a: 1.0,
};

/// The danger accent: `#FF6B6B` in sRGB / `1.0000, 0.1470, 0.1470` linear.
pub const ACCENT_RED: Color = Color {
    r: 1.0,
    g: 0.147_027_3,
    b: 0.147_027_3,
    a: 1.0,
};

/// Ink text on a bone pill or cyan key: `#141416` in sRGB / `0.0070, 0.0070, 0.0080` linear.
pub const PILL_INK: Color = Color {
    r: 0.006_995_4,
    g: 0.006_995_4,
    b: 0.008_023_2,
    a: 1.0,
};

/// Bone fill for primary pills and the large media action: `#EFEDE8`.
pub const PILL_BONE: Color = TEXT_PRIMARY;

/// A fully transparent fill for ghost controls.
pub const TRANSPARENT: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 0.0,
};
/// Near-invisible fill for hit surfaces over transparent window areas: alpha 1/255.
///
/// Under the CPU layered overlay (`UpdateLayeredWindowIndirect` / `ULW_ALPHA`)
/// Windows treats pixels with alpha 0 as click-through before `WM_NCHITTEST`,
/// so a hit target over the transparent window background needs at least the
/// smallest non-zero alpha step. One step of black is visually indistinguishable
/// from transparent while staying hit-testable.
pub const HIT_TARGET_FILL: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 1.0 / 255.0,
};

/// Width of the collapsed Island in points.
pub const PILL_WIDTH: f32 = 132.0;
/// Height of the collapsed Island in points.
pub const PILL_HEIGHT: f32 = 30.0;
/// Corner radius of the collapsed Island in points.
pub const PILL_RADIUS: f32 = 15.0;

/// Width of the collapsed Notch bar in points.
pub const NOTCH_COLLAPSED_WIDTH: f32 = 220.0;
/// Height of the collapsed Notch bar in points.
pub const NOTCH_COLLAPSED_HEIGHT: f32 = 28.0;
/// Bottom corner radius of the collapsed Notch bar in points.
pub const NOTCH_COLLAPSED_RADIUS: f32 = 14.0;

/// Width of the open panel in points.
pub const PANEL_WIDTH: f32 = 500.0;
/// Height of the open panel in points.
pub const PANEL_HEIGHT: f32 = 250.0;
/// Corner radius of the open panel in points.
pub const PANEL_RADIUS: f32 = 22.0;

/// Width of the live notch overlay window in points.
///
/// Bounds the widest notch content: the 500 pt open panel plus the opening
/// spring's roughly 1.11% overshoot (about 505.6 pt) with margin, so the live
/// overlay is a bounded top-center rect instead of a full-display surface.
pub const NOTCH_OVERLAY_WIDTH: f32 = 528.0;
/// Height of the live notch overlay window in points.
///
/// Bounds the tallest notch content: the 250 pt open panel plus the opening
/// spring's roughly 1.11% overshoot (about 252.8 pt), the 6 pt Island top gap
/// and the 14 pt contact shadow with margin, so every silhouette and spring
/// phase stays inside the bounded surface.
pub const NOTCH_OVERLAY_HEIGHT: f32 = 272.0;

/// Width of the separate settings window in points.
pub const SETTINGS_WIDTH: f32 = 720.0;
/// Height of the separate settings window in points.
pub const SETTINGS_HEIGHT: f32 = 560.0;
/// Smallest settings window width when the work area is narrow, in points.
pub const SETTINGS_MIN_WIDTH: f32 = 640.0;
/// Smallest settings window height when the work area is short, in points.
pub const SETTINGS_MIN_HEIGHT: f32 = 480.0;
/// Work-area inset kept around a clamped settings window, in points.
pub const SETTINGS_WINDOW_MARGIN: f32 = 32.0;
/// Outer padding of the settings window in points.
///
/// Kept for the pre-v2 single-column view; the v2 frame uses the header and
/// content tokens below.
pub const SETTINGS_PADDING: f32 = 20.0;
/// Width of the settings navigation column in points.
pub const SETTINGS_NAV_WIDTH: f32 = 188.0;
/// Height of one settings navigation row in points.
pub const SETTINGS_NAV_ROW_HEIGHT: f32 = 44.0;
/// Horizontal inset inside the settings navigation column in points.
pub const SETTINGS_NAV_PADDING_X: f32 = 12.0;
/// Vertical inset inside the settings navigation column in points.
pub const SETTINGS_NAV_PADDING_Y: f32 = 8.0;
/// Gap between settings navigation rows in points.
pub const SETTINGS_NAV_ITEM_GAP: f32 = 2.0;
/// Corner radius of a settings navigation row in points.
pub const SETTINGS_NAV_ITEM_RADIUS: f32 = 8.0;
/// Width of the selected settings navigation marker in points.
pub const SETTINGS_NAV_MARKER_WIDTH: f32 = 3.0;
/// Height of the selected settings navigation marker in points.
pub const SETTINGS_NAV_MARKER_HEIGHT: f32 = 16.0;
/// Gap between the navigation marker and its label in points.
pub const SETTINGS_NAV_MARKER_GAP: f32 = 8.0;
/// Settings navigation label: 13 pt at 500 weight.
pub const SETTINGS_NAV_TEXT: TextStyle = TextStyle::new(13.0, 500.0);
/// Selected settings navigation label: 13 pt at 600 weight.
pub const SETTINGS_NAV_TEXT_SELECTED: TextStyle = TextStyle::new(13.0, 600.0);
/// Height of the settings header in points.
pub const SETTINGS_HEADER_HEIGHT: f32 = 56.0;
/// Horizontal padding inside the settings header in points.
pub const SETTINGS_HEADER_PADDING_X: f32 = 20.0;
/// Gap between the header's brand tile and its title in points.
pub const SETTINGS_HEADER_GAP: f32 = 12.0;
/// Width of the settings search field in points.
pub const SETTINGS_SEARCH_WIDTH: f32 = 240.0;
/// Height of the settings search field in points.
pub const SETTINGS_SEARCH_HEIGHT: f32 = 32.0;
/// Corner radius of the settings search field in points; a pill at 32 pt tall.
pub const SETTINGS_SEARCH_RADIUS: f32 = 16.0;
/// Horizontal text inset inside the settings search field in points.
pub const SETTINGS_SEARCH_PADDING: f32 = 10.0;
/// Settings search field text: 13 pt at 450 weight.
pub const SETTINGS_SEARCH_TEXT: TextStyle = TextStyle::new(13.0, 450.0);
/// Width of the custom accent hex input in points.
pub const SETTINGS_ACCENT_INPUT_WIDTH: f32 = 96.0;
/// Padding inside the settings content column in points.
pub const SETTINGS_CONTENT_PADDING: f32 = 24.0;
/// Maximum width of the settings content body in points.
pub const SETTINGS_CONTENT_MAX_WIDTH: f32 = 560.0;
/// Bottom breathing room under the last section of a scrollable page, in points.
pub const SETTINGS_CONTENT_BOTTOM_PADDING: f32 = 32.0;
/// Gap between a page's title block and its first section in points.
pub const SETTINGS_CONTENT_TOP_GAP: f32 = 20.0;
/// Gap between a page title and its subtitle in points.
pub const SETTINGS_PAGE_HEAD_GAP: f32 = 6.0;
/// Gap between the small page eyebrow and the page title in points.
pub const SETTINGS_PAGE_EYEBROW_GAP: f32 = 4.0;
/// The small uppercase eyebrow above a settings page title.
pub const SETTINGS_PAGE_EYEBROW_TEXT: TextStyle = TextStyle::new(11.0, 600.0).tracking(1.2);
/// Settings page title: 28 pt at 700 weight, the iOS large-title scale.
pub const SETTINGS_PAGE_TITLE_TEXT: TextStyle = TextStyle::new(28.0, 700.0);
/// Settings page subtitle: 12 pt at 450 weight.
pub const SETTINGS_PAGE_SUBTITLE_TEXT: TextStyle = TextStyle::new(12.0, 450.0);
/// Read-only settings value: 12 pt at 500 weight.
pub const SETTINGS_STATUS_TEXT: TextStyle = TextStyle::new(12.0, 500.0);
/// Read-only settings value on the mono face, for versions, paths and ms values.
pub const SETTINGS_MONO_VALUE_TEXT: TextStyle = TextStyle::new(12.0, 500.0).mono();
/// Width of a delay stepper's value cell in points.
pub const SETTINGS_STEPPER_VALUE_WIDTH: f32 = 64.0;
/// Gap between a delay stepper's buttons and its value in points.
pub const SETTINGS_STEPPER_GAP: f32 = 4.0;
/// Delay stepper increment in milliseconds.
pub const SETTINGS_STEPPER_STEP_MS: u32 = 20;
/// Clipboard history stepper increment in entries.
pub const SETTINGS_STEPPER_CLIPBOARD_STEP: u16 = 10;
/// Largest open delay the Motion stepper offers, in milliseconds.
pub const SETTINGS_STEPPER_OPEN_MAX_MS: u32 = 500;
/// Largest close delay the Motion stepper offers, in milliseconds.
pub const SETTINGS_STEPPER_CLOSE_MAX_MS: u32 = 800;
/// Gap between a search result's title and breadcrumb in points.
pub const SETTINGS_RESULT_GAP: f32 = 2.0;
/// Gap between the no-results copy and its clear action in points.
pub const SETTINGS_RESULT_ACTION_GAP: f32 = 8.0;
/// How long a search result's target row stays highlighted, in milliseconds.
pub const SETTINGS_HIGHLIGHT_MS: u64 = 1200;
/// Vertical gap between settings sections in points.
pub const SETTINGS_SECTION_GAP: f32 = 24.0;
/// Gap between a settings section label and its first row, in points.
pub const SETTINGS_LABEL_GAP: f32 = 8.0;
/// Minimum height of one settings row in points.
pub const SETTINGS_ROW_HEIGHT: f32 = 44.0;
/// Gap between a settings row's title and its description, in points.
pub const SETTINGS_ROW_TEXT_GAP: f32 = 2.0;
/// Gap between a settings row's text and its right-aligned control, in points.
pub const SETTINGS_ROW_CONTROL_GAP: f32 = 12.0;
/// Size of the settings header's brand tile in points.
pub const SETTINGS_BRAND_SIZE: f32 = 36.0;
/// Corner radius of the settings header brand tile in points.
pub const SETTINGS_BRAND_RADIUS: f32 = 10.0;
/// Corner radius of a grouped settings section card in points.
pub const SETTINGS_CARD_RADIUS: f32 = 12.0;
/// Horizontal inset inside a grouped settings card in points.
pub const SETTINGS_CARD_PADDING_X: f32 = 14.0;
/// Vertical inset inside a grouped settings card in points.
pub const SETTINGS_CARD_PADDING_Y: f32 = 2.0;
/// Size of the bone square that marks the selected navigation row, in points.
pub const SETTINGS_NAV_SELECTION_SIZE: f32 = 4.0;
/// Corner radius of the selected navigation square, in points.
pub const SETTINGS_NAV_SELECTION_RADIUS: f32 = 1.0;
/// Vertical inset around the live-preview screen, in points.
pub const SETTINGS_PREVIEW_PADDING_Y: f32 = 24.0;
/// Height of the soft edge fade that signals a scrollable settings column.
pub const SETTINGS_SCROLL_FADE: f32 = 16.0;
/// Width of the live-preview screen as a fraction of its stage.
pub const SETTINGS_PREVIEW_SCREEN_WIDTH_FRAC: f32 = 0.68;
/// Height of the live-preview screen in points.
pub const SETTINGS_PREVIEW_SCREEN_HEIGHT: f32 = 64.0;
/// Corner radius of the live-preview screen in points.
pub const SETTINGS_PREVIEW_SCREEN_RADIUS: f32 = 10.0;
/// Glyph size inside the settings header brand tile in points.
pub const SETTINGS_BRAND_GLYPH: f32 = 22.0;
/// Uppercase settings section label: 11 pt at 600 weight with 0.5 pt tracking.
pub const SETTINGS_SECTION_TEXT: TextStyle = TextStyle::new(11.0, 600.0).tracking(0.5);
/// Settings header title: 18 pt at 650 weight.
pub const SETTINGS_HEADER_TEXT: TextStyle = TextStyle::new(18.0, 650.0);
/// Settings row title: 13 pt at 600 weight.
pub const SETTINGS_ROW_TITLE_TEXT: TextStyle = TextStyle::new(13.0, 600.0);
/// Settings row description: 12 pt at 450 weight.
pub const SETTINGS_ROW_DESCRIPTION_TEXT: TextStyle = TextStyle::new(12.0, 450.0);
/// Opacity applied to a disabled settings control, matching the row switch.
pub const SETTINGS_DISABLED_OPACITY: f32 = 0.5;
/// Edge length of a settings checklist checkbox in points.
pub const SETTINGS_CHECKBOX_SIZE: f32 = 18.0;
/// Corner radius of a settings checklist checkbox in points.
pub const SETTINGS_CHECKBOX_RADIUS: f32 = 5.0;
/// Edge length of the inner checkbox mark in points.
pub const SETTINGS_CHECKBOX_MARK: f32 = 8.0;
/// Corner radius of the inner checkbox mark in points.
pub const SETTINGS_CHECKBOX_MARK_RADIUS: f32 = 2.0;
/// Minimum height of one checklist row in points.
pub const SETTINGS_CHECK_ROW_HEIGHT: f32 = 44.0;

/// Recessed track behind a settings segmented control: the window base.
pub const SEGMENTED_TRACK_FILL: Color = SURFACE_BASE;
/// Outer radius of a settings segmented control in points.
pub const SEGMENTED_RADIUS: f32 = 10.0;
/// Inner padding of a settings segmented control in points.
pub const SEGMENTED_PADDING: f32 = 3.0;
/// Gap between settings segments in points.
pub const SEGMENTED_GAP: f32 = 2.0;
/// Height of one settings segment in points.
pub const SEGMENTED_ITEM_HEIGHT: f32 = 26.0;
/// Corner radius of one settings segment in points.
pub const SEGMENTED_ITEM_RADIUS: f32 = 8.0;
/// Horizontal padding inside one settings segment in points.
pub const SEGMENTED_ITEM_PADDING: f32 = 10.0;

/// Width of an iOS-style settings switch in points.
pub const SWITCH_WIDTH: f32 = 44.0;
/// Height of an iOS-style settings switch in points.
pub const SWITCH_HEIGHT: f32 = 26.0;
/// Corner radius of the settings switch track in points.
pub const SWITCH_RADIUS: f32 = 13.0;
/// Diameter of the settings switch knob in points.
pub const SWITCH_KNOB_SIZE: f32 = 22.0;
/// Corner radius of the settings switch knob in points.
pub const SWITCH_KNOB_RADIUS: f32 = 11.0;
/// Inset of the settings switch knob from the track edge in points.
pub const SWITCH_INSET: f32 = 2.0;
/// Travel of the settings switch knob when on, in points.
pub const SWITCH_TRAVEL: f32 = SWITCH_WIDTH - 2.0 * SWITCH_INSET - SWITCH_KNOB_SIZE;

/// Press scale for settings switches and segments, matching the design motion token.
pub const PRESS_SCALE: f32 = 0.98;

/// Top gap for the Notch, which sits flush with the display edge, in points.
pub const NOTCH_TOP_GAP: f32 = 0.0;
/// Top gap for the floating Island in points.
pub const ISLAND_TOP_GAP: f32 = 6.0;

/// The shape's opening spring: response 0.42 s, damping 0.82.
///
/// `Spring::new` takes a duration and a bounce, and `bounce = 1 - damping`, so
/// the design's response/damping pair is the const form `0.42 / 0.18`.
pub const SHAPE_OPEN_SPRING: Spring = Spring::new(0.42, 0.18);

/// Delay before a hover opens the shape, in milliseconds.
pub const HOVER_OPEN_DELAY_MS: u64 = 120;
/// Delay before a hover that left collapses the shape, in milliseconds.
pub const HOVER_LEAVE_DELAY_MS: u64 = 250;
/// Seconds automatic opening stays suppressed after the shortcut closes an open notch.
///
/// The global `ctrl+alt+n` shortcut closes an open notch and snoozes hover and
/// press opening for this long so the top edge stays usable; pressing the
/// shortcut again cancels the snooze and opens the notch.
pub const NOTCH_SNOOZE_SECS: f64 = 35.0;
/// Width of the rim hairline in points.
pub const RIM_WIDTH: f32 = 1.0;
/// Vertical gap between the open notch's text lines in points.
pub const CONTENT_GAP: f32 = 8.0;
/// Gap between the panel's rail, content and footer in points.
pub const PANEL_GAP: f32 = 10.0;
/// Gap between a rail glyph and the label under it in points.
pub const RAIL_LABEL_GAP: f32 = 2.0;
/// Gap between lines inside a raised panel card in points.
pub const CARD_GAP: f32 = 8.0;

/// The large countdown value in the open panel: 24 pt Geist Mono at 600 weight.
///
/// The legacy ring is 88 pt across with a 3 pt stroke; the redesigned dial uses
/// the smaller ::TIMER_DIAL_TEXT so the `25:00` line keeps a clear margin inside
/// ::TIMER_DIAL_SIZE at the 500 x 250 panel size.
pub const TIMER_TEXT: TextStyle = TextStyle::new(24.0, 600.0).mono();

/// The large calculator value: 34 pt Geist Mono at 600 weight, so the keypad
/// display stays legible without inheriting the timer's ring-fitted size.
pub const CALC_VALUE_TEXT: TextStyle = TextStyle::new(34.0, 600.0).mono();

/// The type scale's display line: 22 pt at 650 weight.
pub const DISPLAY_TEXT: TextStyle = TextStyle::new(22.0, 650.0);
/// A row title: 16 pt at 600 weight.
pub const TITLE_TEXT: TextStyle = TextStyle::new(16.0, 600.0);
/// The collapsed clock: 14 pt Geist Mono at 600 weight, tabular so digits do not jitter.
pub const CLOCK_TEXT: TextStyle = TextStyle::new(14.0, 600.0).mono();
/// The now-playing track title: 18 pt at 650 weight.
pub const MEDIA_TITLE_TEXT: TextStyle = TextStyle::new(18.0, 650.0);
/// A muted status line: 14 pt at 450 weight.
pub const STATUS_TEXT: TextStyle = TextStyle::new(14.0, 450.0);

/// A short card title: 14 pt at 650 weight.
pub const CARD_TITLE_TEXT: TextStyle = TextStyle::new(14.0, 650.0);
/// A panel title: 18 pt at 600 weight, for an empty state or section header.
pub const PANEL_TITLE_TEXT: TextStyle = TextStyle::new(18.0, 600.0);
/// A compact system value: 16 pt proportional at 600 weight. Words and units
/// read as text; the clock, timer and calculator stay on the mono face.
pub const TILE_VALUE_TEXT: TextStyle = TextStyle::new(16.0, 600.0);
/// A small caption: 11 pt at 500 weight.
pub const CAPTION_TEXT: TextStyle = TextStyle::new(11.0, 500.0);
/// Pill button text: 12 pt at 600 weight.
pub const PILL_TEXT: TextStyle = TextStyle::new(12.0, 600.0);

/// Width of the calculator keypad column in points. The rest of the card is the
/// display; the four columns then divide this width evenly.
pub const CALC_KEYPAD_WIDTH: f32 = 220.0;
/// Gap between calculator keys in points. Two points keep five 32 pt rows inside
/// the 168 pt card content height without losing the key separation.
pub const CALC_KEY_GAP: f32 = 2.0;
/// Corner radius of one calculator key in points.
pub const CALC_KEY_RADIUS: f32 = 10.0;

/// The media position/duration line: 12 pt Geist Mono at 500 weight, tabular.
pub const MEDIA_TIME_TEXT: TextStyle = TextStyle::new(12.0, 500.0).mono();

/// Corner radius of inline controls (buttons) in points.
pub const CONTROL_RADIUS: f32 = 8.0;
/// Padding inside inline controls in points.
pub const CONTROL_PADDING: f32 = 8.0;
/// Minimum height of an inline control in points: the design floor for a hit target.
pub const CONTROL_HEIGHT: f32 = 32.0;

/// Outer gutter inside the open panel in points.
pub const PANEL_PADDING: f32 = 18.0;
/// Top gutter inside the open panel in points.
///
/// The rail row sits centred in the top band: the view adds the difference to
/// [`PANEL_GAP`] below the rail, so it has the same 11.5 pt above and below and
/// the body keeps its measured height.
pub const PANEL_PADDING_TOP: f32 = 11.5;
/// Corner radius of the raised content card in points.
///
/// The card is concentric with the 22 pt panel edge: 22 - 12 pt padding = 10.
pub const CARD_RADIUS: f32 = 10.0;
/// Inner padding of the raised content card in points.
pub const CARD_PADDING: f32 = 12.0;
/// Width of the card's outline hairline in points.
pub const CARD_BORDER_WIDTH: f32 = 1.0;

/// Width of one icon-only tab button in points: the 34 pt rail target.
pub const TAB_BUTTON_WIDTH: f32 = 34.0;
/// Height of one icon-only tab button in points: the 34 pt rail target.
pub const TAB_BUTTON_HEIGHT: f32 = 34.0;
/// Gap between tab buttons in points.
pub const TAB_GAP: f32 = 8.0;
/// Size of an icon inside a tab or icon-only button in points.
pub const ICON_SIZE: f32 = 19.0;
/// Diameter of the selected-tab dot in points.
pub const TAB_DOT_SIZE: f32 = 3.0;
/// Distance from the tab button's bottom edge to the selected dot in points.
pub const TAB_DOT_BOTTOM: f32 = 2.0;
/// Gap between a tab glyph and its dot in points.
pub const TAB_DOT_GAP: f32 = 2.0;
/// Height of the unread-count badge on the notification rail target.
pub const NOTIFICATION_BADGE_HEIGHT: f32 = 14.0;
/// Minimum width of the unread-count badge, keeping one digit circular.
pub const NOTIFICATION_BADGE_MIN_WIDTH: f32 = 14.0;
/// Horizontal padding inside a two-digit unread badge.
pub const NOTIFICATION_BADGE_PADDING: f32 = 4.0;
/// Inset of the unread badge from the rail target's top-right corner.
pub const NOTIFICATION_BADGE_INSET: f32 = 1.0;
/// Corner radius of the unread badge; fully round at the 14 pt height.
pub const NOTIFICATION_BADGE_RADIUS: f32 = 7.0;
/// The unread-count label: 9 pt Geist Mono at 600 weight for tabular digits.
pub const NOTIFICATION_BADGE_TEXT: TextStyle = TextStyle::new(9.0, 600.0).mono();

/// Width of one iOS rail target in points.
///
/// The 464 pt content width cannot hold twelve 34 pt targets with 8 pt gaps
/// (496 pt), so the iOS rail uses the measured 30 pt fallback.
pub const IOS_TAB_BUTTON_WIDTH: f32 = 30.0;
/// Height of one iOS rail target in points.
pub const IOS_TAB_BUTTON_HEIGHT: f32 = 30.0;
/// Gap between iOS rail targets in points.
pub const IOS_TAB_GAP: f32 = 6.0;
/// Size of an icon inside an iOS rail target in points.
pub const IOS_ICON_SIZE: f32 = 18.0;
/// Width of the vertical hairline after the rail's settings gear, in points.
pub const RAIL_DIVIDER_WIDTH: f32 = 1.0;
/// Height of the vertical hairline after the rail's settings gear, in points.
pub const RAIL_DIVIDER_HEIGHT: f32 = 16.0;

/// The large clock face on the iOS Clock tab: 34 pt Geist Mono at 700 weight.
pub const CLOCK_FACE_TEXT: TextStyle = TextStyle::new(34.0, 700.0).mono();
/// The date line under the iOS clock face: 12 pt at 500 weight.
pub const CLOCK_DATE_TEXT: TextStyle = TextStyle::new(12.0, 500.0);

/// The collapsed iOS bar's clock: 13 pt Geist Mono at 600 weight.
///
/// It is one point smaller than the material clock so the `h:mm AM/PM` label
/// and the battery pill both fit the 132 pt Island bar.
pub const IOS_CLOCK_TEXT: TextStyle = TextStyle::new(13.0, 600.0).mono();
/// Horizontal padding inside the collapsed iOS bar in points.
pub const IOS_BAR_PADDING: f32 = 10.0;
/// Gap between the collapsed iOS clock and the battery group in points.
pub const IOS_BAR_GAP: f32 = 4.0;
/// Battery glyph size in the collapsed iOS bar in points.
pub const IOS_BATTERY_GLYPH: f32 = 18.0;
/// Battery percentage text in the collapsed iOS bar: 11 pt Geist Mono at 600.
pub const IOS_BATTERY_TEXT: TextStyle = TextStyle::new(11.0, 600.0).mono();

/// Height of one tile in the More grid in points.
///
/// Three rows plus two [`PANEL_GAP`] gaps fill the 140 pt of the 142 pt content
/// band left above the 18 pt footer hint.
pub const MORE_TILE_HEIGHT: f32 = 40.0;
/// Size of a glyph inside a More grid tile in points.
pub const MORE_TILE_GLYPH: f32 = 18.0;
/// Inner padding of a planned More tile in points.
///
/// A 4 pt inset leaves 32 pt of height for an 18 pt icon+label row, a 2 pt gap
/// and a 12 pt reason line, so the two-line planned tile stays inside 40 pt.
pub const MORE_TILE_PADDING: f32 = 4.0;
/// A More grid tile label: 13 pt at 600 weight with a tight 15 pt line.
///
/// The tight line keeps a two-line unavailable tile inside the 40 pt tile.
pub const MORE_TILE_LABEL_TEXT: TextStyle = TextStyle::new(13.0, 600.0).lh(15.0);
/// An unavailable tile's reason: 11 pt at 500 weight with a tight 12 pt line.
pub const MORE_TILE_REASON_TEXT: TextStyle = TextStyle::new(11.0, 500.0).lh(12.0);

/// Height of one app row in the Apps grid in points.
///
/// Three rows plus two [`APP_TILE_GAP`] gaps fit the 142 pt content band on the
/// iOS and Material rails; the Haze band scrolls the same rows.
pub const APP_TILE_HEIGHT: f32 = 40.0;
/// Gap between app rows and between the two app columns in points.
pub const APP_TILE_GAP: f32 = 8.0;
/// Edge of a program icon inside an app row in points.
pub const APP_ICON_SIZE: f32 = 28.0;
/// Corner radius of the monogram fallback tile in points.
pub const APP_MONOGRAM_RADIUS: f32 = 8.0;
/// Columns in the Apps grid.
pub const APP_GRID_COLUMNS: usize = 2;

/// Size of a coloured icon chip in points.
pub const ICON_CHIP_SIZE: f32 = 28.0;
/// Corner radius of a coloured icon chip in points.
pub const ICON_CHIP_RADIUS: f32 = 8.0;
/// Size of the glyph inside a coloured icon chip in points.
pub const ICON_CHIP_GLYPH: f32 = 16.0;
/// Size of a small icon chip used inside clipboard rows in points.
pub const SMALL_CHIP_SIZE: f32 = 24.0;
/// Corner radius of a small icon chip in points.
pub const SMALL_CHIP_RADIUS: f32 = 7.0;
/// Size of the glyph inside a small icon chip in points.
pub const SMALL_CHIP_GLYPH: f32 = 14.0;
/// Alpha applied to a semantic accent for an icon chip's fill.
pub const CHIP_TINT_ALPHA: f32 = 0.18;
/// Alpha applied to a semantic accent for a whole-tile wash.
pub const TILE_TINT_ALPHA: f32 = 0.12;

/// Size of the illustration plate above an empty state's title in points.
pub const EMPTY_PLATE_SIZE: f32 = 40.0;
/// Corner radius of the empty-state illustration plate in points.
pub const EMPTY_PLATE_RADIUS: f32 = 12.0;
/// Glyph size inside the empty-state illustration plate in points.
pub const EMPTY_PLATE_GLYPH: f32 = 20.0;

/// Height of a fully rounded pill button in points.
pub const BUTTON_PILL_HEIGHT: f32 = 32.0;
/// Corner radius of a fully rounded pill button in points.
pub const BUTTON_PILL_RADIUS: f32 = 16.0;
/// Horizontal padding inside a pill button in points.
pub const BUTTON_PILL_PADDING: f32 = 12.0;

/// Height of a small chip label in points.
pub const CHIP_LABEL_HEIGHT: f32 = 24.0;
/// Corner radius of a small chip label in points.
pub const CHIP_LABEL_RADIUS: f32 = 12.0;
/// Gap between a chip glyph and its label in points.
pub const CHIP_LABEL_GAP: f32 = 6.0;
/// Size of a chip label glyph in points.
pub const CHIP_LABEL_GLYPH: f32 = 14.0;

/// Height of a progress bar in points.
pub const PROGRESS_HEIGHT: f32 = 4.0;
/// Corner radius of a progress bar in points.
pub const PROGRESS_RADIUS: f32 = 2.0;
/// Diameter of the media progress knob in points.
pub const PROGRESS_KNOB_SIZE: f32 = 10.0;
/// Diameter of the media progress knob while its track is being scrubbed.
///
/// The larger knob is centred on the same 4 pt track, so it grows without
/// moving the bar or shifting the surrounding layout.
pub const PROGRESS_KNOB_SCRUB: f32 = 14.0;
/// Hit height of the media progress bar in points.
///
/// The bar is drawn 10 pt tall between an 8 pt gap above and below; this 26 pt
/// target fills those gaps exactly and never overlaps the track's neighbours.
pub const PROGRESS_HIT_HEIGHT: f32 = 26.0;
/// Width of the gap between segmented progress blocks in points.
pub const PROGRESS_SEGMENT_GAP: f32 = 2.0;
/// Number of equal blocks in the segmented media progress bar.
pub const PROGRESS_SEGMENTS: usize = 6;
/// Height of the slim media progress track in points.
pub const PROGRESS_SLIM_HEIGHT: f32 = 2.0;
/// Diameter of the slim media progress knob in points.
pub const PROGRESS_KNOB_SLIM: f32 = 8.0;
/// Height of a hairline separator in points.
pub const SEPARATOR_HEIGHT: f32 = 1.0;

/// Diameter of the timer ring in points. The compact 88 pt box leaves the
/// 24 pt countdown a clear margin inside the 3 pt stroke.
pub const TIMER_RING_SIZE: f32 = 88.0;
/// Stroke width of the timer ring in points.
pub const TIMER_RING_WIDTH: f32 = 3.0;

/// Diameter of the redesigned timer dial in points.
///
/// The 72 pt dial keeps the ring compact under the moderate clock header so the
/// stepper and the action row both fit the 500 x 250 panel on every theme.
pub const TIMER_DIAL_SIZE: f32 = 72.0;
/// Countdown type inside the 72 pt timer dial: 18 pt Geist Mono at 600 weight.
pub const TIMER_DIAL_TEXT: TextStyle = TextStyle::new(18.0, 600.0).mono();
/// Moderate iOS clock header on the Clock tab: 18 pt Geist Mono at 600 weight.
pub const TIMER_CLOCK_TEXT: TextStyle = TextStyle::new(18.0, 600.0).mono();
/// Vertical rhythm between the timer header, dial, stepper and actions, in points.
pub const TIMER_STACK_GAP: f32 = 6.0;
/// Fixed width of the duration label between the stepper buttons, in points.
///
/// The label keeps the 32 pt minus and plus targets aligned while the minute
/// count changes, so the stepper never shifts under the pointer.
pub const TIMER_DURATION_WIDTH: f32 = 112.0;

/// Height of the compact Shelf drop target above the clipboard section, in points.
pub const SHELF_DROP_HEIGHT: f32 = 64.0;

/// Height of the Shelf tile card in points.
pub const SHELF_TILE_CARD_HEIGHT: f32 = 156.0;
/// Edge length of one square Shelf file tile in points.
pub const SHELF_TILE_SIZE: f32 = 76.0;
/// Corner radius of a Shelf file tile in points.
pub const SHELF_TILE_RADIUS: f32 = 14.0;
/// Gap between Shelf file tiles in points.
pub const SHELF_TILE_GAP: f32 = 8.0;
/// Number of file tiles shown on one Shelf pager page.
pub const SHELF_TILES_PER_PAGE: usize = 5;
/// Gap between a Shelf file tile and its name in points.
pub const SHELF_TILE_NAME_GAP: f32 = 4.0;
/// Glyph size inside a Shelf file tile in points.
pub const SHELF_TILE_GLYPH: f32 = 28.0;
/// Height of the extension badge on a Shelf file tile in points.
pub const SHELF_TILE_BADGE_HEIGHT: f32 = 16.0;
/// Horizontal padding inside a Shelf tile badge in points.
pub const SHELF_TILE_BADGE_PADDING: f32 = 4.0;
/// Inset of the extension badge from the tile edge in points.
pub const SHELF_TILE_BADGE_INSET: f32 = 6.0;
/// Size of an overlaid Shelf tile action button in points.
pub const SHELF_TILE_ACTION_SIZE: f32 = 20.0;
/// Glyph size inside a Shelf tile action button in points.
pub const SHELF_TILE_ACTION_GLYPH: f32 = 12.0;
/// Gap between overlaid Shelf tile action buttons in points.
pub const SHELF_TILE_ACTION_GAP: f32 = 2.0;
/// Inset of the overlaid action row from the tile edge in points.
pub const SHELF_TILE_ACTION_INSET: f32 = 4.0;
/// Shelf tile filename text: 11.5 pt at 500 weight.
pub const SHELF_TILE_NAME_TEXT: TextStyle = TextStyle::new(11.5, 500.0);
/// Shelf tile extension badge text: 9 pt mono at 650 weight.
pub const SHELF_TILE_BADGE_TEXT: TextStyle = TextStyle::new(9.0, 650.0).mono();
/// Size of a Shelf pager chevron button in points.
pub const SHELF_PAGER_BUTTON_SIZE: f32 = 28.0;
/// Diameter of a Shelf pager page dot in points.
pub const SHELF_PAGER_DOT_SIZE: f32 = 6.0;
/// Gap between Shelf pager dots in points.
pub const SHELF_PAGER_DOT_GAP: f32 = 4.0;
/// Height of a categorized clipboard row in points.
pub const CLIPBOARD_CATEGORY_ROW_HEIGHT: f32 = 52.0;
/// Size of the leading tile on a categorized clipboard row in points.
pub const CLIPBOARD_CATEGORY_TILE_SIZE: f32 = 32.0;
/// Corner radius of the leading tile on a categorized clipboard row in points.
pub const CLIPBOARD_CATEGORY_TILE_RADIUS: f32 = 10.0;
/// Categorized clipboard meta line: 12 pt at 450 weight.
pub const CLIPBOARD_CATEGORY_META_TEXT: TextStyle = TextStyle::new(12.0, 450.0);
/// Horizontal padding inside a categorized clipboard filter chip in points.
pub const CLIPBOARD_CATEGORY_CHIP_PADDING: f32 = 10.0;
/// Gap between a categorized clipboard preview and its meta line in points.
pub const CLIPBOARD_CATEGORY_TEXT_GAP: f32 = 2.0;

/// Width of the media progress track in points (the card's text column).
pub const MEDIA_PROGRESS_WIDTH: f32 = 360.0;
/// Size of the media album-art placeholder in points.
pub const MEDIA_ART_SIZE: f32 = 88.0;
/// Corner radius of the media album-art placeholder in points.
pub const MEDIA_ART_RADIUS: f32 = 16.0;
/// Glyph size inside the media album-art placeholder in points.
pub const MEDIA_ART_GLYPH: f32 = 34.0;

/// Top of the collapsed bar's black cover scrim: black at 34% alpha.
pub const MEDIA_COVER_SCRIM_TOP: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 0.34,
};
/// Bottom of the collapsed bar's black cover scrim: black at 68% alpha.
pub const MEDIA_COVER_SCRIM_BOTTOM: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 0.68,
};
/// Top of the open Media tab's black bleed scrim: black at 66% alpha.
///
/// Stronger than the 50% first cut so the unselected rail glyphs and the
/// settings gear clear 3:1 over a bright thumbnail; the wash and the 88 pt tile
/// still show the artwork. The bottom stays at 80% for the footer.
pub const MEDIA_BLEED_SCRIM_TOP: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 0.66,
};
/// Bottom of the open Media tab's black bleed scrim: black at 80% alpha, so the
/// footer and transport stay legible.
pub const MEDIA_BLEED_SCRIM_BOTTOM: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 0.80,
};
/// Alpha of the dominant-colour wash over the open Media bleed.
pub const MEDIA_WASH_ALPHA: f32 = 0.20;
/// The black scrim over the bottom of a full-bleed Haze art tile.
pub const MEDIA_TILE_SCRIM_ALPHA: f32 = 0.82;
/// Height of the collapsed bar's progress line in points.
pub const COLLAPSED_PROGRESS_HEIGHT: f32 = 2.0;

/// Corner radius of a system or controls tile in points.
pub const TILE_RADIUS: f32 = 10.0;
/// Inner padding of a system or controls tile in points.
pub const TILE_PADDING: f32 = 12.0;
/// Inner padding of a compact Control-grid tile in points.
pub const CONTROL_TILE_PADDING: f32 = 6.0;
/// Gap between a tile's header and its value in points.
pub const TILE_GAP: f32 = 8.0;

/// Width of one tall Controls slab in points.
pub const CONTROL_SLAB_WIDTH: f32 = 58.0;
/// Corner radius of a tall Controls slab in points.
///
/// A near half-width radius gives the 58 pt slab a soft tube silhouette; the
/// view clamps it to `CONTROL_SLAB_WIDTH / 2.0` so the corners never overlap.
pub const CONTROL_SLAB_RADIUS: f32 = 30.0;
/// Inner padding of a tall Controls slab in points.
pub const CONTROL_SLAB_PADDING: f32 = 6.0;
/// Glyph size inside a tall Controls slab in points.
pub const CONTROL_SLAB_GLYPH: f32 = 20.0;
/// Fill fraction at which a slab's top value flips from bone to ink.
pub const CONTROL_SLAB_INK_FRACTION: f32 = 0.96;
/// Fill fraction at which the volume speaker centre sits on the bone fill.
pub const CONTROL_SLAB_GLYPH_INK_FRACTION: f32 = 0.37;
/// Fill fraction at which a bottom step or the brightness sun sits on the fill.
pub const CONTROL_SLAB_STEP_INK_FRACTION: f32 = 0.16;
/// The master-volume scale's maximum, so a 0-100 percent value maps to a fill.
pub const VOLUME_MAX_PERCENT: f32 = 100.0;

/// Title of one quick-settings tile: 13 pt at 600 weight on a 14 pt line.
pub const CONTROL_TILE_TITLE_TEXT: TextStyle = TextStyle::new(13.0, 600.0).lh(14.0);
/// State line of one quick-settings tile: 11 pt at 500 weight on a 13 pt line.
pub const CONTROL_TILE_STATE_TEXT: TextStyle = TextStyle::new(11.0, 500.0).lh(13.0);
/// Inner padding of a quick-settings tile in points.
pub const CONTROL_TILE_INSET: f32 = 3.0;
/// Gap between a quick-settings tile's icon circle and its text in points.
pub const CONTROL_TILE_ICON_GAP: f32 = 1.0;
/// Diameter of a quick-settings icon circle in points.
pub const CONTROL_TILE_ICON_SIZE: f32 = 28.0;
/// Corner radius of a quick-settings icon circle in points.
pub const CONTROL_TILE_ICON_RADIUS: f32 = 14.0;
/// Glyph size inside a quick-settings icon circle in points.
pub const CONTROL_TILE_GLYPH: f32 = 16.0;
/// Corner radius of one quick-settings tile in points.
pub const CONTROL_TILE_RADIUS: f32 = 16.0;

/// Height of one power segment in points; meets the 32 pt hit floor.
pub const POWER_SEGMENT_HEIGHT: f32 = 32.0;
/// Corner radius of one power segment in points.
pub const POWER_SEGMENT_RADIUS: f32 = 16.0;
/// Horizontal padding inside one power segment in points.
pub const POWER_SEGMENT_PADDING: f32 = 8.0;
/// Gap between power segments in points.
pub const POWER_SEGMENT_GAP: f32 = 2.0;
/// Inner padding of the power tray in points.
pub const POWER_TRAY_PADDING: f32 = 3.0;
/// Horizontal inset of the power tray from the panel's content width in points.
pub const POWER_TRAY_INSET: f32 = 8.0;
/// Corner radius of the power tray in points.
pub const POWER_TRAY_RADIUS: f32 = 16.0;
/// Power segment label: 13 pt at 600 weight.
pub const POWER_SEGMENT_TEXT: TextStyle = TextStyle::new(13.0, 600.0);

/// Height of the panel's footer tray in points.
pub const FOOTER_TRAY_HEIGHT: f32 = 39.0;
/// Height of the panel's footer hint line in points.
pub const FOOTER_HINT_HEIGHT: f32 = 18.0;

/// Dash length of a dashed empty card in points.
pub const DASH_ON: f32 = 5.0;
/// Gap length between dashes of an empty card in points.
pub const DASH_OFF: f32 = 4.0;

/// Height of one label/value row in the panel in points.
pub const ROW_HEIGHT: f32 = 36.0;
/// Height of one clipboard list row in points.
pub const LIST_ROW_HEIGHT: f32 = 32.0;
/// Vertical gap between clipboard list rows in points.
pub const LIST_ROW_GAP: f32 = 4.0;
/// Horizontal inset of a clipboard row's hit and hover fill from the content
/// edges, so the rounded row never touches the panel silhouette.
pub const LIST_ROW_INSET: f32 = 2.0;
/// Vertical padding of a clipboard row that carries a 28 pt thumbnail. Two
/// points keeps the row at 32 pt so three image rows still fit above the footer.
pub const LIST_ROW_IMAGE_PADDING: f32 = 2.0;
/// Corner radius of a clipboard list row in points.
pub const LIST_ROW_RADIUS: f32 = 10.0;
/// Height of one notification row in points: enough for two body lines.
pub const NOTIFICATION_ROW_HEIGHT: f32 = 44.0;
/// Size of an app icon or initial badge in a notification row.
pub const NOTIFICATION_ICON_SIZE: f32 = 28.0;
/// Corner radius of a notification app icon or initial badge.
pub const NOTIFICATION_ICON_RADIUS: f32 = 8.0;
/// Corner radius of a clipboard list chip in points.
pub const CHIP_RADIUS: f32 = 6.0;

/// Opaque white for the notification-area tray glyph, as straight RGBA bytes.
///
/// The tray icon is a monochrome system glyph, not a surface colour, so it is
/// kept here beside the other raw design values instead of in app code.
pub const TRAY_ICON_RGBA: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];

// ---------------------------------------------------------------------------
// Material 3 Expressive skin
// ---------------------------------------------------------------------------

/// The measured Material page / rail: `#060606` in sRGB.
///
/// This is the flat, gloss-free Material page measured from the expressive
/// reference. The dynamic tint blends a lighter secondary shade into it rather
/// than replacing it, so the shell always reads as a dark surface.
pub const MATERIAL_PAGE: Color = Color {
    r: 0.001_821_2,
    g: 0.001_821_2,
    b: 0.001_821_2,
    a: 1.0,
};

/// Top of the Material body: the measured page, because Material is flat.
///
/// Material surfaces are flat tonal fills, never a gloss or a vertical lift.
pub const MATERIAL_BODY_TOP: Color = MATERIAL_PAGE;

/// Bottom of the flat Material body: the measured page.
pub const MATERIAL_BODY_BOTTOM: Color = MATERIAL_PAGE;

/// The near-black Material body. The dynamic tint blends the secondary into this
/// value rather than replacing it, so the shell stays a dark surface.
pub const MATERIAL_SURFACE: Color = MATERIAL_PAGE;

/// The Material raised container for pills, tiles and cards: `#152124`.
///
/// The raised surface is deliberately darker than the bright primary fills: a
/// Wi-Fi or Bluetooth pill and the segmented footer tray read as dark raised
/// material, while the capsules and squricle tiles carry the vivid accent.
pub const MATERIAL_CONTAINER: Color = Color {
    r: 0.007_499_0,
    g: 0.015_208_5,
    b: 0.017_642_0,
    a: 1.0,
};

/// The measured low Material container used by footers and tray pills:
/// `#0F2123` in sRGB. Tiles use [`MATERIAL_CONTAINER`], the rail uses
/// [`MATERIAL_PAGE`], so the three clusters never collapse into one role.
pub const MATERIAL_CONTAINER_LOW: Color = Color {
    r: 0.004_777_0,
    g: 0.015_208_5,
    b: 0.016_807_4,
    a: 1.0,
};

/// The hovered Material container: `#182224`.
pub const MATERIAL_CONTAINER_HOVER: Color = Color {
    r: 0.009_134_1,
    g: 0.015_996_3,
    b: 0.017_642_0,
    a: 1.0,
};

/// The fixed Material primary: measured `#7BBDC5` in sRGB.
///
/// This is the selected circle and the active fill. It is a measured role, not
/// the old `#8FE3DC` accent, and it carries [`MATERIAL_ON_PRIMARY`] ink.
pub const MATERIAL_PRIMARY: Color = Color {
    r: 0.198_069_3,
    g: 0.508_881_3,
    b: 0.558_340_4,
    a: 1.0,
};

/// The on-primary ink for a selected circle: measured `#004850`.
pub const MATERIAL_ON_PRIMARY: Color = Color {
    r: 0.0,
    g: 0.064_803_3,
    b: 0.080_219_8,
    a: 1.0,
};

/// The fixed Material primary chip: measured `#A9ECF0`.
///
/// Used by chips that must not move with the live accent.
pub const MATERIAL_PRIMARY_FIXED: Color = Color {
    r: 0.396_755_2,
    g: 0.838_799,
    b: 0.871_367_1,
    a: 1.0,
};

/// The selected Material surface: the fixed primary chip `#A9ECF0`.
///
/// Panel selections stay on the measured fixed role; the bar's selected state
/// is the dark tile plus a [`MATERIAL_PRIMARY`] circle, never a filled pill.
pub const MATERIAL_LIGHT_CONTAINER: Color = MATERIAL_PRIMARY_FIXED;

/// The ink drawn on the light Material container: measured `#004850`.
pub const MATERIAL_ON_CONTAINER: Color = MATERIAL_ON_PRIMARY;

/// The default Material secondary, an alias of the measured primary.
///
/// Live runs replace it with the persisted or Windows accent; this value keeps
/// the headless baselines deterministic.
pub const MATERIAL_SECONDARY: Color = MATERIAL_PRIMARY;

/// The default Material secondary as straight sRGB bytes.
pub const MATERIAL_SECONDARY_RGB: [u8; 3] = [0x7B, 0xBD, 0xC5];

/// The measured Material inverse surface / high-emphasis inverse text:
/// `#DBDEDB` in sRGB. This is also [`MATERIAL_TEXT`].
pub const MATERIAL_INVERSE_SURFACE: Color = Color {
    r: 0.708_375_8,
    g: 0.730_460_7,
    b: 0.708_375_8,
    a: 1.0,
};

/// Material state-layer alphas: hover, focus, pressed, dragged.
pub const MATERIAL_STATE_HOVER: f32 = 0.08;
/// Material focus state layer.
pub const MATERIAL_STATE_FOCUS: f32 = 0.10;
/// Material pressed state layer.
pub const MATERIAL_STATE_PRESSED: f32 = 0.10;
/// Material dragged state layer.
pub const MATERIAL_STATE_DRAGGED: f32 = 0.16;

/// The Material island plate: the measured low container `#0F2123`.
///
/// A plate is the lowest tonal step, so a floating island never out-shines the
/// panel that opens from it.
pub const MATERIAL_SURFACE_CONTAINER_LOW: Color = MATERIAL_CONTAINER_LOW;

/// The Material panel surface: the measured container `#152124`.
pub const MATERIAL_SURFACE_CONTAINER: Color = MATERIAL_CONTAINER;

/// A field, an off control tile, a menu or the preview card: `#182224`.
pub const MATERIAL_SURFACE_CONTAINER_HIGH: Color = MATERIAL_CONTAINER_HOVER;

/// The filled on-state and the active nav indicator: the measured on-primary
/// role `#004850`.
///
/// The pair carries [`MATERIAL_ON_PRIMARY_CONTAINER`] ink so a selected control
/// reads as a tonal fill, never as a border.
pub const MATERIAL_PRIMARY_CONTAINER: Color = MATERIAL_ON_PRIMARY;

/// The glyph and label ink on [`MATERIAL_PRIMARY_CONTAINER`]: the measured
/// fixed primary `#A9ECF0`.
pub const MATERIAL_ON_PRIMARY_CONTAINER: Color = MATERIAL_PRIMARY_FIXED;

/// The disabled ink alpha: the on-surface role at 38%.
pub const MATERIAL_STATE_DISABLED: f32 = 0.38;

/// The disabled container alpha: the on-surface role at 12%.
pub const MATERIAL_STATE_DISABLED_CONTAINER: f32 = 0.12;

/// The Material primary text and outline: the measured inverse surface
/// `#DBDEDB`.
pub const MATERIAL_TEXT: Color = MATERIAL_INVERSE_SURFACE;

/// The Material on-surface-variant ink used for secondary and off-state copy.
///
/// This is the measured `#9FB6B8` secondary: 7.7:1 on [`MATERIAL_CONTAINER`]
/// and 9.5:1 on [`MATERIAL_PAGE`], so off-state labels stay readable.
pub const MATERIAL_ON_SURFACE_VARIANT: Color = MATERIAL_TEXT_SECONDARY;

/// The Material rail's selected indicator: the measured inverse surface
/// `#DBDEDB`. The selection is a light chip with dark ink, never the accent.
pub const MATERIAL_RAIL_SELECTED: Color = MATERIAL_INVERSE_SURFACE;

/// The ink drawn on [`MATERIAL_RAIL_SELECTED`]: on-primary `#004850`.
pub const MATERIAL_ON_RAIL_SELECTED: Color = MATERIAL_ON_PRIMARY;

/// The Material secondary text: `#9FB6B8`.
pub const MATERIAL_TEXT_SECONDARY: Color = Color {
    r: 0.346_704_1,
    g: 0.467_783_8,
    b: 0.479_320_2,
    a: 1.0,
};

/// The Material faint text and disabled glyphs: `#6C868A`.
pub const MATERIAL_TEXT_FAINT: Color = Color {
    r: 0.149_959_8,
    g: 0.238_397_6,
    b: 0.254_152_1,
    a: 1.0,
};

/// The Material unfilled progress track: `#122A2D`.
pub const MATERIAL_TRACK: Color = Color {
    r: 0.006_048_8,
    g: 0.023_153_4,
    b: 0.026_241_2,
    a: 1.0,
};

/// Material menu surface: the low tonal container.
pub const MATERIAL_MENU_SURFACE: Color = MATERIAL_SURFACE_CONTAINER_LOW;
/// Material "New" chip fill: the primary tonal container.
pub const MATERIAL_CHIP_FILL: Color = MATERIAL_PRIMARY_CONTAINER;
/// Material "New" chip ink: the content colour on primary-container.
pub const MATERIAL_CHIP_INK: Color = MATERIAL_ON_PRIMARY_CONTAINER;

/// The six secondary colours the Appearance picker offers, as sRGB bytes.
///
/// Teal is first because it is the measured Material default. The list is the
/// only palette the picker exposes, so the shell never accepts an arbitrary
/// colour the tokens cannot describe.
pub const SECONDARY_PRESETS: [[u8; 3]; 6] = [
    MATERIAL_SECONDARY_RGB,
    [0x5B, 0xD7, 0xE8],
    [0x8F, 0xD6, 0xB4],
    [0x8A, 0xB4, 0xF8],
    [0xC6, 0xA7, 0xF0],
    [0xF2, 0xA7, 0xB8],
];
/// How far the live secondary is lightened for the Material selected pill.
///
/// Kept at zero: the selected control is the vivid primary itself with ink
/// content, not a near-white lift. The token stays so a future skin can reintroduce
/// a tonal step without changing the selection contract.
pub const MATERIAL_SELECTED_TINT: f32 = 0.0;
/// The accent fraction blended into the body when wallpaper tint is on.
pub const MATERIAL_SURFACE_TINT: f32 = 0.04;
/// The accent fraction blended into a raised Material card when tint is on.
pub const MATERIAL_RAISED_TINT: f32 = 0.10;
/// The accent fraction blended into a hovered Material card when tint is on.
pub const MATERIAL_HOVER_TINT: f32 = 0.16;
/// The accent fraction blended into the Material progress track.
pub const MATERIAL_TRACK_TINT: f32 = 0.22;

/// Height of one Material quick-settings slab in points.
pub const MATERIAL_SLAB_HEIGHT: f32 = 30.0;
/// Corner radius of one Material quick-settings slab in points.
pub const MATERIAL_SLAB_RADIUS: f32 = 15.0;
/// Height of one Material quick-settings tile in points.
pub const MATERIAL_TILE_HEIGHT: f32 = 40.0;
/// Corner radius of one Material quick-settings tile in points.
pub const MATERIAL_TILE_RADIUS: f32 = 20.0;
/// Corner radius of a Material card or row in points.
pub const MATERIAL_CARD_RADIUS: f32 = 20.0;
/// Height of a Material chip or footer pill in points.
pub const MATERIAL_CHIP_HEIGHT: f32 = 30.0;
/// Corner radius of a Material chip or footer pill in points.
pub const MATERIAL_CHIP_RADIUS: f32 = 15.0;
/// The Material rail target width in points: the iOS 30 pt slot.
pub const MATERIAL_RAIL_WIDTH: f32 = 30.0;
/// The Material rail target height in points: the glyph plus its label.
pub const MATERIAL_RAIL_HEIGHT: f32 = 40.0;
/// The Material rail gap in points: the iOS 6 pt gap.
pub const MATERIAL_RAIL_GAP: f32 = 6.0;
/// Size of a Material outline glyph in points.
pub const MATERIAL_ICON_SIZE: f32 = 18.0;
/// Material rail label under the glyph: 8 pt / 600.
pub const MATERIAL_NAV_LABEL_TEXT: TextStyle = TextStyle::new(8.0, 600.0);
/// Inner padding of the Material panel in points.
pub const MATERIAL_PANEL_PADDING: f32 = 12.0;
/// Top gutter of the Material panel in points.
pub const MATERIAL_PANEL_PADDING_TOP: f32 = 8.0;
/// Gap between the Material rail, content and footer in points.
pub const MATERIAL_PANEL_GAP: f32 = 8.0;
/// Size of a Material quick-settings tile glyph in points.
pub const MATERIAL_TILE_GLYPH: f32 = 18.0;
/// Height of a Material icon chip in points.
pub const MATERIAL_ICON_CHIP_SIZE: f32 = 32.0;
/// Corner radius of a Material icon chip in points.
pub const MATERIAL_ICON_CHIP_RADIUS: f32 = 16.0;
/// Size of a small Material icon chip in points.
pub const MATERIAL_SMALL_CHIP_SIZE: f32 = 28.0;
/// Corner radius of a small Material icon chip in points.
pub const MATERIAL_SMALL_CHIP_RADIUS: f32 = 14.0;

/// Width of one tall Material Controls slab in points.
pub const MATERIAL_SLAB_WIDTH: f32 = 73.0;
/// Gap between the two tall Material slabs and before the right column.
pub const MATERIAL_SLAB_GAP: f32 = 18.0;
/// Corner radius of a tall Material slab: a full capsule at 73 pt wide.
pub const MATERIAL_TALL_SLAB_RADIUS: f32 = MATERIAL_SLAB_WIDTH / 2.0;
/// Fill fraction at which the top Material slab value flips to dark ink.
pub const MATERIAL_SLAB_VALUE_INK_FRACTION: f32 = 0.85;
/// Fill fraction at which the bottom Material slab glyph flips to dark ink.
pub const MATERIAL_SLAB_GLYPH_INK_FRACTION: f32 = 0.15;
/// Height of one wide Material Wi-Fi/Bluetooth pill in points.
pub const MATERIAL_PILL_HEIGHT: f32 = 60.0;
/// Horizontal inset inside a wide Material pill: 8 pt above and below a 44 pt
/// circle.
pub const MATERIAL_PILL_PADDING: f32 = 8.0;
/// Gap between the two wide Material pills in points.
pub const MATERIAL_PILL_GAP: f32 = 10.0;
/// Gap between a pill's icon circle and its label column in points.
pub const MATERIAL_PILL_CONTENT_GAP: f32 = 12.0;
/// The 44 pt primary icon circle inside a Material quick-settings pill.
pub const MATERIAL_ICON_CIRCLE: f32 = 44.0;
/// Corner radius of the 44 pt Material icon circle.
pub const MATERIAL_ICON_CIRCLE_RADIUS: f32 = MATERIAL_ICON_CIRCLE / 2.0;
/// Gap between the pill row and the four-tile row in points.
pub const MATERIAL_QS_ROW_GAP: f32 = 10.0;
/// Size of a Material quick-settings glyph: 24 pt on the 24 pt grid.
pub const MATERIAL_QS_GLYPH: f32 = 24.0;
/// Material quick-settings labels: 14 pt on a 20 pt line.
pub const MATERIAL_QS_LABEL_TEXT: TextStyle = TextStyle::new(14.0, 500.0).lh(20.0);
/// Material quick-settings values and segment labels: 14 pt / 600 on a 20 pt
/// line.
pub const MATERIAL_QS_VALUE_TEXT: TextStyle = TextStyle::new(14.0, 600.0).lh(20.0);
/// Material quick-settings state line: 11 pt on a 14 pt line.
pub const MATERIAL_QS_STATE_TEXT: TextStyle = TextStyle::new(11.0, 500.0).lh(14.0);
/// Height of the Material power-mode tray in points.
pub const MATERIAL_POWER_TRAY_HEIGHT: f32 = 44.0;
/// Height of one Material power segment in points.
pub const MATERIAL_POWER_SEGMENT_HEIGHT: f32 = 36.0;
/// Inner padding of the Material power tray in points.
pub const MATERIAL_POWER_TRAY_PADDING: f32 = 4.0;
/// Horizontal inset of the Material power tray from the content edges.
pub const MATERIAL_POWER_TRAY_INSET: f32 = 54.0;
/// Corner radius of the Material power tray and its selected pill.
pub const MATERIAL_POWER_TRAY_RADIUS: f32 = MATERIAL_POWER_TRAY_HEIGHT / 2.0;
/// Fill of the selected Material power segment: the fixed primary chip
/// `#A9ECF0`, which never moves with the live accent.
pub const MATERIAL_QS_FOOTER_SELECTED: Color = MATERIAL_PRIMARY_FIXED;
/// The stroke scale that lifts the 1.8-unit Material outline set to the 2.0
/// selected weight without duplicating every path.
pub const MATERIAL_ICON_STROKE_SCALE: f32 = 2.0 / 1.8;

/// Height of the soft edge fade that signals a scrollable panel tab.
pub const PANEL_SCROLL_FADE: f32 = 16.0;
/// Size of one panel scroll chevron button in points.
pub const PANEL_SCROLL_BUTTON_SIZE: f32 = 18.0;
/// Inset of a panel scroll button from its viewport edge in points.
pub const PANEL_SCROLL_BUTTON_INSET: f32 = 2.0;
/// Top inset of the upper panel scroll button, clear of a tab header line.
pub const PANEL_SCROLL_BUTTON_TOP_INSET: f32 = 28.0;
/// Glyph size inside a panel scroll button in points.
pub const PANEL_SCROLL_GLYPH: f32 = 10.0;

// Haze: the Fenn-inspired bento skin. Page, raised surface, muted teal selection,
// 12 pt gaps, 12 pt radius and a flat static grain. Values are the documented
// sRGB hex forms converted to linear sRGB.

/// Haze page surface: `#101014` in sRGB.
pub const HAZE_PAGE: Color = Color {
    r: 0.005_181_5,
    g: 0.005_181_5,
    b: 0.006_995_4,
    a: 1.0,
};

/// Top of the Haze body's vertical gradient: `#17171C` in sRGB.
pub const HAZE_BODY_TOP: Color = Color {
    r: 0.008_568_1,
    g: 0.008_568_1,
    b: 0.011_612_2,
    a: 1.0,
};

/// Bottom of the Haze body's vertical gradient: the measured page.
pub const HAZE_BODY_BOTTOM: Color = HAZE_PAGE;

/// Haze raised bento tile: `#202025` in sRGB.
pub const HAZE_RAISED: Color = Color {
    r: 0.014_443_8,
    g: 0.014_443_8,
    b: 0.018_500_2,
    a: 1.0,
};

/// Haze hovered bento tile: `#2A2A2F` in sRGB.
pub const HAZE_HOVER: Color = Color {
    r: 0.023_153_4,
    g: 0.023_153_4,
    b: 0.028_426_0,
    a: 1.0,
};

/// The definitive Haze controls accent: bright cyan `#7FE2DE` in sRGB.
///
/// The bento grid fills every quick-settings tile with this value and draws
/// its glyphs in ink. A live accent only rotates the hue; the skin keeps this
/// saturation and lightness so a muted Windows accent can never flatten the
/// grid into dark cards.
pub const HAZE_ACCENT: Color = Color {
    r: 0.212_230_8,
    g: 0.760_524_5,
    b: 0.730_460_7,
    a: 1.0,
};

/// The bright Haze controls accent as straight sRGB bytes.
pub const HAZE_ACCENT_RGB: [u8; 3] = [0x7F, 0xE2, 0xDE];

/// Haze selected control wash: saturated teal `#2F555C` in sRGB.
pub const HAZE_TEAL: Color = Color {
    r: 0.028_426_0,
    g: 0.090_841_7,
    b: 0.107_023_1,
    a: 1.0,
};

/// Haze selected control hover: brighter teal `#35636B` in sRGB.
pub const HAZE_TEAL_HOVER: Color = Color {
    r: 0.035_601_3,
    g: 0.124_771_8,
    b: 0.147_027_3,
    a: 1.0,
};

/// Haze tile outline: warm bone at 6% alpha.
pub const HAZE_BORDER: Color = Color {
    r: 0.863_157_2,
    g: 0.846_873_2,
    b: 0.806_952_3,
    a: 0.06,
};

/// Haze progress track: warm bone at 14% alpha.
pub const HAZE_TRACK: Color = Color {
    r: 0.863_157_2,
    g: 0.846_873_2,
    b: 0.806_952_3,
    a: 0.14,
};

/// Outer gutter of the Haze panel: 16 pt on every edge.
pub const HAZE_PANEL_PADDING: f32 = 16.0;
/// Top gutter of the Haze panel, tight enough for the power row and the grid.
pub const HAZE_PANEL_PADDING_TOP: f32 = 14.0;
/// Gap between the content and the tab footer, and between bento rows.
pub const HAZE_GAP: f32 = 12.0;
/// Gap between the power row, the content band and the tab footer.
pub const HAZE_SECTION_GAP: f32 = 8.0;
/// The dense panel title height: a title line over a caption line.
pub const HAZE_HEADER_HEIGHT: f32 = 34.0;
/// The segmented power row height in points.
pub const HAZE_POWER_HEIGHT: f32 = 34.0;
/// Gap between the three power segments in points.
pub const HAZE_POWER_GAP: f32 = 6.0;
/// Corner radius of a power segment in points.
pub const HAZE_POWER_RADIUS: f32 = 10.0;
/// Horizontal padding inside a power segment in points.
pub const HAZE_POWER_PADDING: f32 = 8.0;
/// One bento column tile width in points.
pub const HAZE_TILE_WIDTH: f32 = 107.0;
/// One bento row tile height in points.
pub const HAZE_TILE_HEIGHT: f32 = 57.0;
/// Bento tile corner radius in points.
pub const HAZE_TILE_RADIUS: f32 = 16.0;
/// Inner padding of a bento tile in points.
pub const HAZE_TILE_PADDING: f32 = 10.0;
/// Width of one square icon tile in the Haze Controls row, in points.
///
/// The Controls row is a five-cell grid: one two-cell slider plus three one-cell
/// icon tiles across the 468 pt content band with four 12 pt gaps, so one cell
/// measures `(468 - 4 * 12) / 5 = 84` and the slider measures 180.
pub const HAZE_CONTROL_TILE_WIDTH: f32 = 84.0;
/// Width of the wide Haze slider tile: two cells and the gap between them.
pub const HAZE_SLIDER_WIDTH: f32 = 2.0 * HAZE_CONTROL_TILE_WIDTH + HAZE_GAP;
/// Corner radius of a Haze Controls tile in points: tighter than a bento cell.
pub const HAZE_CONTROL_RADIUS: f32 = 8.0;
/// Glyph size inside a Haze Controls icon tile in points.
pub const HAZE_CONTROL_GLYPH: f32 = 20.0;
/// Horizontal inset inside a Haze Controls icon tile in points.
pub const HAZE_CONTROL_TILE_PADDING: f32 = 6.0;
/// The Haze tab-rail height in points: one 18 pt glyph over an 8 pt label.
pub const HAZE_NAV_HEIGHT: f32 = 40.0;
/// One Haze rail tab width in points, matching the iOS slot.
pub const HAZE_NAV_WIDTH: f32 = 30.0;
/// The gap between Haze rail tabs in points.
pub const HAZE_NAV_GAP: f32 = 6.0;
/// The trailing gear width in points.
pub const HAZE_GEAR_WIDTH: f32 = 30.0;
/// Glyph size inside a Haze tile.
pub const HAZE_TILE_GLYPH: f32 = 16.0;
/// Glyph size inside a Haze rail tab.
pub const HAZE_NAV_GLYPH: f32 = 18.0;
/// Glyph size inside the Haze rail gear.
pub const HAZE_GEAR_GLYPH: f32 = 17.0;
/// Small chip height used by Haze headers.
pub const HAZE_CHIP_HEIGHT: f32 = 22.0;
/// Album art size inside the compact Haze media row.
pub const HAZE_MEDIA_ART_SIZE: f32 = 88.0;
/// Music glyph inside the empty Haze artwork tile in points.
pub const HAZE_ART_GLYPH: f32 = 34.0;
/// Number of blocks in the boxy Haze media progress bar.
pub const HAZE_PROGRESS_SEGMENTS: usize = 16;
/// Height of one Haze media progress block in points.
pub const HAZE_PROGRESS_HEIGHT: f32 = 6.0;
/// Gap between Haze media progress blocks in points.
pub const HAZE_PROGRESS_GAP: f32 = 3.0;
/// Corner radius of one Haze media progress block in points.
pub const HAZE_PROGRESS_RADIUS: f32 = 1.0;
/// Key height in the compact Haze calculator.
pub const HAZE_CALC_KEY_HEIGHT: f32 = 32.0;
/// Key gap in the compact Haze calculator.
pub const HAZE_CALC_KEY_GAP: f32 = 3.0;

/// Haze dense panel title: 13 pt / 650.
pub const HAZE_TITLE_TEXT: TextStyle = TextStyle::new(13.0, 650.0);
/// Haze rail label under the glyph: 8 pt / 600, tight enough for a 30 pt slot.
pub const HAZE_NAV_LABEL_TEXT: TextStyle = TextStyle::new(8.0, 600.0);
/// Haze caption and status line: 11 pt / 500.
pub const HAZE_CAPTION_TEXT: TextStyle = TextStyle::new(11.0, 500.0);
/// Haze tile title: 12 pt / 600.
pub const HAZE_TILE_TITLE_TEXT: TextStyle = TextStyle::new(12.0, 600.0);
/// Haze tile value: 16 pt / 650.
pub const HAZE_TILE_VALUE_TEXT: TextStyle = TextStyle::new(16.0, 650.0);
/// Haze collapsed notch clock: 14 pt / 650 mono.
pub const HAZE_CLOCK_TEXT: TextStyle = TextStyle::new(14.0, 650.0).mono();
/// Haze taskbar island clock: 12 pt / 650 mono, one step down from the notch.
pub const HAZE_ISLAND_CLOCK_TEXT: TextStyle = TextStyle::new(12.0, 650.0).mono();
/// Haze large numeric value: 22 pt / 650 mono.
pub const HAZE_VALUE_TEXT: TextStyle = TextStyle::new(22.0, 650.0).mono();
/// Haze compact numeric value: 13 pt / 650 mono.
pub const HAZE_SMALL_VALUE_TEXT: TextStyle = TextStyle::new(13.0, 650.0).mono();
/// Fill fraction at which the leading Haze slider glyph flips to dark ink.
pub const HAZE_SLIDER_ICON_INK_FRACTION: f32 = 0.10;
/// Fill fraction at which the trailing Haze slider value flips to dark ink.
pub const HAZE_SLIDER_VALUE_INK_FRACTION: f32 = 0.90;
/// Haze icon-tile state caption: 9 pt / 650 mono, so On/Off and readouts align.
pub const HAZE_TILE_CAPTION_TEXT: TextStyle = TextStyle::new(9.0, 650.0).mono();

// Haze three-island taskbar and sheet panel. The legacy notch bento tokens
// above stay untouched; these values are the H1 taskbar geometry from the Haze
// section of the theme-redesign spec.

/// Haze island plate corner radius: 16 pt.
pub const HAZE_ISLAND_RADIUS: f32 = 16.0;
/// Haze side plate height: 48 pt (the same as the middle plate).
pub const HAZE_ISLAND_HEIGHT: f32 = 48.0;
/// Haze middle app plate height: 48 pt.
pub const HAZE_ISLAND_MIDDLE_HEIGHT: f32 = 48.0;
/// Inner padding of a Haze island plate: 8 pt.
pub const HAZE_ISLAND_PAD: f32 = 8.0;
/// Gap between the physical bottom edge and every Haze plate: 8 pt.
pub const HAZE_ISLAND_MARGIN: f32 = 8.0;
/// Gap between two Haze plates: 8 pt.
pub const HAZE_ISLAND_SPACE: f32 = 8.0;
/// Gap inside the left plate between Start and its search field: 6 pt.
pub const HAZE_ISLAND_GAP: f32 = 6.0;
/// Width of one Haze app slot: 40 pt.
pub const HAZE_ISLAND_SLOT: f32 = 40.0;
/// Height of one Haze app slot: 40 pt.
pub const HAZE_ISLAND_SLOT_HEIGHT: f32 = 40.0;
/// Corner radius of one Haze app slot: 12 pt.
pub const HAZE_ISLAND_SLOT_RADIUS: f32 = 12.0;
/// Width of the Haze foreground underline indicator: 14 pt.
pub const HAZE_ISLAND_INDICATOR_WIDTH: f32 = 14.0;
/// Height of the Haze foreground underline indicator: 2 pt.
pub const HAZE_ISLAND_INDICATOR_HEIGHT: f32 = 2.0;
/// Bottom inset of the Haze foreground underline inside its slot: 3 pt.
pub const HAZE_ISLAND_INDICATOR_INSET: f32 = 3.0;
/// Size of the Haze app slot glyph: 26 pt.
pub const HAZE_ISLAND_ICON: f32 = 26.0;
/// Diameter of the Haze running-state dot: 3 pt.
pub const HAZE_ISLAND_DOT: f32 = 3.0;
/// Bottom inset of the Haze running-state dot inside its slot: 4 pt.
pub const HAZE_ISLAND_DOT_INSET: f32 = 4.0;
/// Width of the Haze tray clock block: 84 pt.
pub const HAZE_ISLAND_CLOCK_WIDTH: f32 = 84.0;
/// Width of one Haze tray target: 32 pt.
pub const HAZE_ISLAND_TRAY_TARGET: f32 = 32.0;
/// Height of one Haze tray target and its clock block: 40 pt.
pub const HAZE_ISLAND_TRAY_HEIGHT: f32 = 40.0;
/// Gap between two Haze tray targets: 4 pt.
pub const HAZE_ISLAND_TRAY_GAP: f32 = 4.0;
/// Glyph size inside a Haze tray target: 20 pt.
pub const HAZE_ISLAND_TRAY_GLYPH: f32 = 20.0;
/// Width of the Haze left Start/search plate: 282 pt.
pub const HAZE_ISLAND_LEFT_WIDTH: f32 = 282.0;
/// Width of the Haze left plate once the search field is dropped: 56 pt.
pub const HAZE_ISLAND_LEFT_NARROW: f32 = 56.0;
/// Width of the Haze right tray/clock plate on the primary display: 284 pt.
///
/// Pad, five 32 pt tray targets on 4 pt gaps, the 8 pt plate gap and the
/// 84 pt content-fit clock column.
pub const HAZE_ISLAND_RIGHT_WIDTH: f32 = 284.0;
/// Width of the Haze right plate on a secondary display: 140 pt.
///
/// Pad, the bell, the 8 pt plate gap and the 84 pt content-fit clock column.
pub const HAZE_ISLAND_RIGHT_SECONDARY_WIDTH: f32 = 140.0;
/// Width of the Haze right plate with the hidden-icons overflow target: 320 pt.
///
/// Pad, six 32 pt tray targets on 4 pt gaps, the 8 pt plate gap and the
/// 84 pt content-fit clock column.
pub const HAZE_ISLAND_RIGHT_WIDTH_OVERFLOW: f32 = 320.0;
/// Display width at which the full Haze layout with the overflow target fits: 796 pt.
pub const HAZE_ISLAND_FULL_DISPLAY_OVERFLOW: f32 =
    HAZE_ISLAND_FULL_DISPLAY + (HAZE_ISLAND_RIGHT_WIDTH_OVERFLOW - HAZE_ISLAND_RIGHT_WIDTH);
/// Narrowest Haze middle app plate: 120 pt.
pub const HAZE_ISLAND_MIDDLE_MIN: f32 = 120.0;
/// Gap between two Haze app slots: 4 pt.
pub const HAZE_ISLAND_APP_GAP: f32 = 4.0;
/// Display width below which the Haze search field and status symbols drop: 760 pt.
pub const HAZE_ISLAND_FULL_DISPLAY: f32 = 760.0;
/// Display width below which the Haze middle plate drops: 460 pt.
pub const HAZE_ISLAND_NARROW_DISPLAY: f32 = 460.0;
/// Width of the Haze left-island search field: 220 pt.
pub const HAZE_ISLAND_SEARCH_WIDTH: f32 = 220.0;
/// Height of the Haze left-island search field: 40 pt.
pub const HAZE_ISLAND_SEARCH_HEIGHT: f32 = 40.0;
/// Corner radius of the Haze left-island search field: 12 pt.
pub const HAZE_ISLAND_SEARCH_RADIUS: f32 = 12.0;
/// Magnifier glyph size inside the Haze search field: 16 pt.
pub const HAZE_ISLAND_SEARCH_ICON: f32 = 16.0;
/// Size of the Haze Start logo: 20 pt.
pub const HAZE_ISLAND_START_LOGO: f32 = 20.0;
/// Width of one Haze outline border: 1 pt.
pub const HAZE_BORDER_WIDTH: f32 = 1.0;

/// Haze acrylic body alpha: 0.35 over the live backdrop material.
pub const HAZE_ACRYLIC_ALPHA: f32 = 0.35;
/// Haze acrylic sheet body: the page colour at 35% alpha.
pub const HAZE_ACRYLIC_BODY: Color = Color {
    r: HAZE_PAGE.r,
    g: HAZE_PAGE.g,
    b: HAZE_PAGE.b,
    a: HAZE_ACRYLIC_ALPHA,
};
/// Top of the Haze acrylic gradient: the lit body top at 35% alpha.
pub const HAZE_ACRYLIC_TOP: Color = Color {
    r: HAZE_BODY_TOP.r,
    g: HAZE_BODY_TOP.g,
    b: HAZE_BODY_TOP.b,
    a: HAZE_ACRYLIC_ALPHA,
};

/// Haze sheet panel corner radius: 16 pt.
pub const HAZE_PANEL_RADIUS: f32 = 16.0;
/// Gap between Haze sheet sections and rows: 8 pt.
pub const HAZE_PANEL_GAP: f32 = 8.0;
/// Height of a Haze sheet header line: 40 pt.
pub const HAZE_PANEL_HEADER: f32 = 40.0;
/// Height of a Haze sheet section label: 24 pt.
pub const HAZE_PANEL_SECTION: f32 = 24.0;
/// Height of one Haze sheet list row: 40 pt.
pub const HAZE_PANEL_ROW: f32 = 40.0;
/// Corner radius of a Haze sheet list row: 12 pt.
pub const HAZE_PANEL_ROW_RADIUS: f32 = 12.0;
/// Icon size inside a Haze sheet list row: 24 pt.
pub const HAZE_PANEL_ROW_ICON: f32 = 24.0;
/// Horizontal padding inside a Haze sheet list row: 8 pt.
pub const HAZE_PANEL_ROW_PADDING: f32 = 8.0;
/// Gap between Haze sheet list rows: 8 pt.
pub const HAZE_PANEL_LIST_GAP: f32 = 8.0;
/// Height of one Haze sheet search result row: 40 pt.
pub const HAZE_PANEL_SEARCH_ROW: f32 = 40.0;
/// Height of the Haze sheet form field: 44 pt.
pub const HAZE_PANEL_FIELD: f32 = 44.0;
/// Corner radius of the Haze sheet form field: 12 pt.
pub const HAZE_PANEL_FIELD_RADIUS: f32 = 12.0;
/// Magnifier glyph size inside a Haze sheet field: 18 pt.
pub const HAZE_PANEL_FIELD_ICON: f32 = 18.0;
/// Width of the Haze sheet keyboard focus ring: 2 pt.
pub const HAZE_PANEL_FOCUS_RING: f32 = 2.0;
/// Haze sheet rise travel: 8 pt.
pub const HAZE_PANEL_TRAVEL: f32 = 8.0;
/// Disabled ink opacity on a Haze sheet: 0.38.
pub const HAZE_PANEL_DISABLED_ALPHA: f32 = 0.38;
/// Haze sheet enter curve: 200 ms cubic(0.2, 0, 0, 1).
pub const HAZE_PANEL_ENTER: Curve = Curve::tween(0.20, Easing::cubic(0.2, 0.0, 0.0, 1.0));
/// Haze sheet exit curve: 140 ms cubic(0.4, 0, 1, 1).
pub const HAZE_PANEL_EXIT: Curve = Curve::tween(0.14, Easing::cubic(0.4, 0.0, 1.0, 1.0));
/// Width of the Haze Start panel: 560 pt.
pub const HAZE_PANEL_START_WIDTH: f32 = 560.0;
/// Width of the Haze Search panel: 420 pt.
pub const HAZE_PANEL_SEARCH_WIDTH: f32 = 420.0;
/// Width of the Haze quick-settings panel: 380 pt.
pub const HAZE_PANEL_QS_WIDTH: f32 = 380.0;
/// Width of the Haze notification centre and calendar: 380 pt.
pub const HAZE_PANEL_CENTRE_WIDTH: f32 = 380.0;
/// Width of the Haze overflow apps panel: 360 pt.
pub const HAZE_PANEL_OVERFLOW_WIDTH: f32 = 360.0;
/// Width of the Haze power menu: 220 pt.
pub const HAZE_PANEL_POWER_WIDTH: f32 = 220.0;
/// Height of one Haze power-menu row: 40 pt.
pub const HAZE_PANEL_POWER_ROW: f32 = 40.0;
/// Columns in the Haze Start pinned grid: 6.
pub const HAZE_PANEL_START_GRID_COLUMNS: usize = 6;
/// Gap between Haze Start grid cells: 8 pt.
pub const HAZE_PANEL_START_GRID_GAP: f32 = 8.0;
/// Width of one Haze Start grid cell: (560 - 32 - 5 * 8) / 6 = 81.33 pt.
pub const HAZE_PANEL_START_CELL_WIDTH: f32 =
    (HAZE_PANEL_START_WIDTH - HAZE_PANEL_PADDING * 2.0 - HAZE_PANEL_START_GRID_GAP * 5.0)
        / HAZE_PANEL_START_GRID_COLUMNS as f32;
/// Height of one Haze Start grid cell: 80 pt.
pub const HAZE_PANEL_START_CELL_HEIGHT: f32 = 80.0;
/// Icon size inside one Haze Start grid cell: 40 pt.
pub const HAZE_PANEL_START_ICON: f32 = 40.0;
/// Recommended app columns in Haze Start: 2.
pub const HAZE_PANEL_RECENT_COLUMNS: usize = 2;
/// Height of one Haze recommended row: 48 pt.
pub const HAZE_PANEL_RECENT_HEIGHT: f32 = 48.0;
/// Icon size inside one Haze recommended row: 28 pt.
pub const HAZE_PANEL_RECENT_ICON: f32 = 28.0;
/// Most recommended rows Haze Start plans to keep: 3.
pub const HAZE_PANEL_RECENT_ROWS_MAX: usize = 3;
/// Height of a Haze "N more" line: 20 pt, so the pinned and recent
/// caps can report hidden apps inside the 476 pt Start room.
pub const HAZE_PANEL_MORE_HEIGHT: f32 = 20.0;
/// Height of the Haze Start footer: 48 pt.
pub const HAZE_PANEL_FOOTER: f32 = 48.0;
/// Hit target of the Haze Start footer gear and power controls: 28 pt.
pub const HAZE_PANEL_FOOTER_TARGET: f32 = 28.0;
/// Height of a Haze sheet centred empty state: 64 pt.
pub const HAZE_PANEL_EMPTY: f32 = 64.0;
/// Largest height of the Haze Search panel: 420 pt.
pub const HAZE_PANEL_SEARCH_MAX_HEIGHT: f32 = 420.0;
/// Smallest height of the Haze Search panel: 160 pt.
pub const HAZE_PANEL_SEARCH_MIN_HEIGHT: f32 = 160.0;
/// Height of the Haze quick-settings panel: the 460 pt row stack.
pub const HAZE_PANEL_QS_HEIGHT: f32 = HAZE_PANEL_QS_ROW_STACK;
/// Haze connectivity tile columns: 2.
pub const HAZE_PANEL_QS_COLUMNS: usize = 2;
/// Width of one Haze connectivity tile: 170 pt.
pub const HAZE_PANEL_QS_TILE_W: f32 = 170.0;
/// Height of one Haze connectivity tile: 64 pt.
pub const HAZE_PANEL_QS_TILE_H: f32 = 64.0;
/// Corner radius of one Haze connectivity tile: 16 pt.
pub const HAZE_PANEL_QS_TILE_RADIUS: f32 = 16.0;
/// Glyph size inside a Haze connectivity tile: 20 pt.
pub const HAZE_PANEL_QS_TILE_GLYPH: f32 = 20.0;
/// Horizontal padding inside a Haze connectivity tile: 12 pt.
pub const HAZE_PANEL_QS_TILE_PADDING: f32 = 12.0;
/// Height of the Haze quick-settings battery row: 40 pt.
pub const HAZE_PANEL_QS_BATTERY_H: f32 = 40.0;
/// Height of the Haze media card: 72 pt.
pub const HAZE_PANEL_QS_MEDIA_H: f32 = 72.0;
/// Artwork edge inside the Haze media card: 48 pt.
pub const HAZE_PANEL_QS_MEDIA_ART: f32 = 48.0;
/// Artwork corner radius inside the Haze media card: 8 pt.
pub const HAZE_PANEL_QS_MEDIA_ART_RADIUS: f32 = 8.0;
/// Previous, play and next target size in the Haze media card: 28 pt.
pub const HAZE_PANEL_QS_MEDIA_ACTION: f32 = 28.0;
/// Play target size in the Haze media card: 36 pt.
pub const HAZE_PANEL_QS_MEDIA_PLAY: f32 = 36.0;
/// Progress line height in the Haze media card: 2 pt.
pub const HAZE_PANEL_QS_MEDIA_PROGRESS: f32 = 2.0;
/// Height of one Haze slider row: 68 pt.
pub const HAZE_PANEL_QS_SLIDER_ROW: f32 = 68.0;
/// Height of the Haze slider pill: 54 pt.
pub const HAZE_PANEL_QS_SLIDER_PILL_H: f32 = 54.0;
/// Corner radius of the Haze slider pill: 14 pt.
pub const HAZE_PANEL_QS_SLIDER_RADIUS: f32 = 14.0;
/// Horizontal padding inside the Haze slider pill: 12 pt.
pub const HAZE_PANEL_QS_SLIDER_PAD: f32 = 12.0;
/// Haze quick-settings glyph size: 18 pt.
pub const HAZE_PANEL_QS_TOGGLE_GLYPH: f32 = 18.0;
/// Height of the Haze quick-settings status row: 28 pt.
pub const HAZE_PANEL_QS_STATUS_ROW: f32 = 28.0;
/// The Haze quick-settings status strip height: the 40 pt battery row.
pub const HAZE_PANEL_QS_STATUS_STRIP_H: f32 = HAZE_PANEL_QS_BATTERY_H;
/// The Haze status strip corner radius.
pub const HAZE_PANEL_QS_STATUS_STRIP_RADIUS: f32 = HAZE_PANEL_QS_TILE_RADIUS;
/// Horizontal padding inside the Haze status strip.
pub const HAZE_PANEL_QS_STATUS_STRIP_PADDING: f32 = HAZE_PANEL_QS_TILE_PADDING;
/// Gap between the Haze Ethernet and battery readouts.
pub const HAZE_PANEL_QS_STATUS_GAP: f32 = HAZE_PANEL_GAP;
/// Gap between a Haze status readout glyph and its text column.
pub const HAZE_PANEL_QS_STATUS_ICON_GAP: f32 = HAZE_PANEL_GAP;
/// Haze status strip caption type.
pub const HAZE_PANEL_QS_STATUS_LABEL_TEXT: TextStyle = HAZE_CAPTION_TEXT;
/// Haze status strip value type.
pub const HAZE_PANEL_QS_STATUS_VALUE_TEXT: TextStyle = HAZE_PANEL_LABEL_TEXT;
/// Haze quick-settings natural height: padding, the 2x3 parity grid, root
/// content and five gaps. It clamps to the runtime room and scrolls.
pub const HAZE_PANEL_QS_ROW_STACK: f32 = HAZE_PANEL_PADDING * 2.0
    + QUICK_TILE_ROWS as f32 * HAZE_PANEL_QS_TILE_H
    + (QUICK_TILE_ROWS as f32 - 1.0) * HAZE_PANEL_GAP
    + HAZE_PANEL_QS_BATTERY_H
    + HAZE_PANEL_QS_MEDIA_H
    + HAZE_PANEL_QS_SLIDER_ROW * 2.0
    + HAZE_PANEL_QS_STATUS_ROW
    + HAZE_PANEL_GAP * 5.0;
/// Largest height the Haze overflow apps panel may paint: 460 pt.
pub const HAZE_PANEL_OVERFLOW_MAX_HEIGHT: f32 = 460.0;
/// Smallest height of the Haze notification panel: 168 pt.
pub const HAZE_PANEL_NOTIFICATIONS_MIN_HEIGHT: f32 = 168.0;
/// Largest height of the Haze notification panel: 420 pt.
pub const HAZE_PANEL_NOTIFICATIONS_MAX_HEIGHT: f32 = 420.0;
/// Height of one Haze notification row: 56 pt.
pub const HAZE_PANEL_NOTIFICATION_ROW: f32 = 56.0;
/// Gap between two Haze notification rows: 4 pt.
pub const HAZE_PANEL_NOTIFICATION_GAP: f32 = 4.0;
/// Extra breathing room below the Haze notification rows: 8 pt.
pub const HAZE_PANEL_NOTIFICATION_SLACK: f32 = 8.0;
/// Horizontal padding inside a Haze notification row: 8 pt.
pub const HAZE_PANEL_NOTIFICATION_PADDING: f32 = 8.0;
/// Height of the Haze Clear-all footer button: 32 pt.
pub const HAZE_PANEL_CLEAR_HEIGHT: f32 = 32.0;
/// Corner radius of the Haze Clear-all footer button: 16 pt.
pub const HAZE_PANEL_CLEAR_RADIUS: f32 = 16.0;
/// Height of a Haze "New" chip: 20 pt.
pub const HAZE_PANEL_CHIP_HEIGHT: f32 = 20.0;
/// Corner radius of a Haze "New" chip: 10 pt.
pub const HAZE_PANEL_CHIP_RADIUS: f32 = 10.0;
/// Height of the Haze calendar month header: 24 pt.
pub const HAZE_PANEL_CAL_HEADER: f32 = 24.0;
/// Height of the Haze calendar weekday strip: 16 pt.
pub const HAZE_PANEL_CAL_WEEKDAY: f32 = 16.0;
/// Week rows in the Haze month calendar: 6.
pub const HAZE_PANEL_CAL_WEEKS: usize = 6;
/// Height of one Haze calendar day cell: 28 pt.
pub const HAZE_PANEL_CAL_CELL_H: f32 = 28.0;
/// Diameter of the Haze calendar today disc: 24 pt.
pub const HAZE_PANEL_CAL_TODAY: f32 = 24.0;
/// Navigation target in the Haze calendar header: 24 pt.
pub const HAZE_PANEL_CAL_NAV: f32 = 24.0;
/// Event row height in the Haze calendar block: 32 pt.
pub const HAZE_PANEL_CAL_EVENT: f32 = 32.0;
/// Gap below the Haze calendar grid before its event line: 4 pt.
pub const HAZE_PANEL_CAL_GAP: f32 = 4.0;
/// Weekday strip height in the Haze centre panel: 36 pt.
pub const HAZE_PANEL_WEEK_HEIGHT: f32 = 36.0;
/// Today row height in the Haze centre panel: 72 pt.
pub const HAZE_PANEL_TODAY_HEIGHT: f32 = 72.0;
/// Horizontal and inner gap of the Haze today row: 12 pt.
pub const HAZE_PANEL_TODAY_PADDING: f32 = 12.0;
/// Height of the Haze calendar block: 24 + 16 + 6 * 28 + 32 + 4 = 244 pt.
pub const HAZE_PANEL_CAL_BLOCK_HEIGHT: f32 = HAZE_PANEL_CAL_HEADER
    + HAZE_PANEL_CAL_WEEKDAY
    + HAZE_PANEL_CAL_WEEKS as f32 * HAZE_PANEL_CAL_CELL_H
    + HAZE_PANEL_CAL_EVENT
    + HAZE_PANEL_CAL_GAP;

/// Width of the Haze app jump menu: 220 pt.
pub const HAZE_JUMP_WIDTH: f32 = 220.0;
/// Height of the Haze jump-menu app header: 40 pt.
pub const HAZE_JUMP_HEADER: f32 = 40.0;
/// Action glyph size inside a Haze jump-menu row: 16 pt.
pub const HAZE_JUMP_GLYPH: f32 = 16.0;
/// Width of the Haze bar context menu: 188 pt.
pub const HAZE_BAR_MENU_WIDTH: f32 = 188.0;
/// Corner radius of every Haze menu and preview card: 12 pt for menus.
pub const HAZE_MENU_RADIUS: f32 = 12.0;
/// Padding inside a Haze menu card: 8 pt.
pub const HAZE_MENU_PADDING: f32 = 8.0;
/// Height of one Haze menu row: 36 pt.
pub const HAZE_MENU_ITEM: f32 = 36.0;
/// Gap between two Haze menu rows: 2 pt.
pub const HAZE_MENU_ITEM_GAP: f32 = 2.0;
/// Haze sheet title: 16 pt / 650.
pub const HAZE_PANEL_TITLE_TEXT: TextStyle = TextStyle::new(16.0, 650.0);
/// Haze sheet row label: 13 pt / 650.
pub const HAZE_PANEL_LABEL_TEXT: TextStyle = TextStyle::new(13.0, 650.0);
/// Haze sheet body and detail line: 12 pt / 600.
pub const HAZE_PANEL_BODY_TEXT: TextStyle = TextStyle::new(12.0, 600.0);
/// Haze calendar month title: 15 pt / 650.
pub const HAZE_PANEL_CAL_MONTH_TEXT: TextStyle = TextStyle::new(15.0, 650.0);
/// Haze calendar weekday and day numeral: 12 pt / 500.
pub const HAZE_PANEL_CAL_CELL_TEXT: TextStyle = TextStyle::new(12.0, 500.0);

/// Clear height of the Haze island overlay at the 540 pt floor: 476 pt.
pub const HAZE_PANEL_ROOM: f32 =
    BAR_ISLAND_WINDOW_HEIGHT - HAZE_ISLAND_MARGIN * 2.0 - HAZE_ISLAND_HEIGHT;
/// Clear height of the Haze island overlay at the 744 pt maximum: 680 pt.
pub const HAZE_PANEL_ROOM_MAX: f32 =
    BAR_ISLAND_WINDOW_HEIGHT_MAX - HAZE_ISLAND_MARGIN * 2.0 - HAZE_ISLAND_HEIGHT;
/// Height of the Haze Start panel at its floor: chrome plus one pinned and one recent row.
pub const HAZE_PANEL_START_MIN_HEIGHT: f32 = HAZE_PANEL_PADDING * 2.0
    + HAZE_PANEL_HEADER
    + HAZE_PANEL_GAP * 3.0
    + HAZE_PANEL_FIELD
    + HAZE_PANEL_FOOTER
    + HAZE_PANEL_SECTION * 2.0
    + HAZE_PANEL_GAP * 3.0
    + HAZE_PANEL_START_CELL_HEIGHT
    + HAZE_PANEL_RECENT_HEIGHT;

// ---------------------------------------------------------------------------
// Nothing skin
// ---------------------------------------------------------------------------

/// The Nothing body: deep monochrome black glass, `#0A0A0B` at 96% alpha.
pub const NOTHING_BODY: Color = Color {
    r: 0.003_035_3,
    g: 0.003_035_3,
    b: 0.003_346_5,
    a: 0.96,
};

/// The top of the Nothing body gloss: `#101012` in sRGB.
pub const NOTHING_BODY_TOP: Color = Color {
    r: 0.005_181_5,
    g: 0.005_181_5,
    b: 0.006_055_4,
    a: 0.96,
};

/// The bottom of the Nothing body gloss: `#08080A` in sRGB.
pub const NOTHING_BODY_BOTTOM: Color = Color {
    r: 0.002_428_0,
    g: 0.002_428_0,
    b: 0.003_035_0,
    a: 0.96,
};

/// The Nothing glass tile fill: white at 7% alpha over the deep black body.
pub const NOTHING_GLASS: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.07,
};

/// The raised Nothing glass fill for selected, active or empty-state plates:
/// white at 12% alpha.
pub const NOTHING_GLASS_RAISED: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.12,
};

/// A slightly lifted Nothing surface for the few placeholders that need one:
/// `#101011` in sRGB.
pub const NOTHING_RAISED: Color = Color {
    r: 0.005_181_5,
    g: 0.005_181_5,
    b: 0.005_605_4,
    a: 1.0,
};

/// Nothing primary text: white at 92%.
pub const NOTHING_TEXT: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.92,
};

/// Nothing secondary text: white at 64%.
pub const NOTHING_TEXT_SECONDARY: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.64,
};

/// Nothing faint text and disabled labels: white at 48%.
pub const NOTHING_TEXT_FAINT: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.48,
};

/// The 1 px hairline every Nothing tile and row draws: white at 14%.
pub const NOTHING_HAIRLINE: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.14,
};

/// The brighter 1 px lip along the top edge of the Nothing body: white at 18%.
pub const NOTHING_LIP: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.18,
};

/// A quieter 1 px separator between hairline rows: white at 6%.
pub const NOTHING_HAIRLINE_FAINT: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.06,
};

/// The hover wash Nothing allows on a control: white at 7%.
pub const NOTHING_HOVER: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.07,
};

/// Nothing progress and slider track: white at 18%.
pub const NOTHING_TRACK: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.18,
};

/// The single Nothing state accent, an estimated Nothing red: `#D7191F` in sRGB.
pub const NOTHING_ACCENT: Color = Color {
    r: 0.679_542_5,
    g: 0.009_721_2,
    b: 0.013_702_1,
    a: 1.0,
};

/// The Nothing red as straight sRGB bytes.
pub const NOTHING_ACCENT_RGB: [u8; 3] = [0xD7, 0x19, 0x1F];

/// A live dot: the accent at 100% with a soft 28% halo.
pub const NOTHING_LIVE_HALO: Color = Color {
    r: 0.679_542_5,
    g: 0.009_721_2,
    b: 0.013_702_1,
    a: 0.28,
};

/// One Nothing content row or tile height in points.
pub const NOTHING_TILE_HEIGHT: f32 = 40.0;
/// The Nothing squircle corner radius in points.
pub const NOTHING_RADIUS: f32 = 16.0;
/// The Nothing grid gap in points.
pub const NOTHING_GAP: f32 = 8.0;
/// The Nothing rail target height in points: one 20 pt glyph over an 8 pt label.
pub const NOTHING_RAIL_HEIGHT: f32 = 40.0;
/// The Nothing rail target width in points, matching the iOS slot.
pub const NOTHING_RAIL_WIDTH: f32 = 30.0;
/// The Nothing rail glyph size in points; larger than the previous hairline pass.
pub const NOTHING_RAIL_GLYPH: f32 = 20.0;
/// Nothing rail label under the glyph: 8 pt mono.
pub const NOTHING_NAV_LABEL_TEXT: TextStyle = TextStyle::new(8.0, 500.0).mono();
/// Longest accepted Nothing name plate string, in characters.
pub const NOTHING_NAME_MAX_CHARS: usize = 24;
/// Height of the Nothing name plate in points.
pub const NOTHING_NAME_PLATE_HEIGHT: f32 = 18.0;
/// Outer gutter of the Nothing panel in points.
pub const NOTHING_PANEL_PADDING: f32 = 16.0;
/// Top gutter of the Nothing panel in points.
pub const NOTHING_PANEL_PADDING_TOP: f32 = 12.0;
/// Gap between the rail, content and footer in points.
pub const NOTHING_PANEL_GAP: f32 = 8.0;
/// Height of the Nothing header line in points.
pub const NOTHING_HEADER_HEIGHT: f32 = 24.0;
/// Height of the Nothing footer line in points.
pub const NOTHING_FOOTER_HEIGHT: f32 = 18.0;
/// Width of a Nothing hairline in points.
pub const NOTHING_HAIRLINE_WIDTH: f32 = 1.0;
/// Diameter of a Nothing dot in points.
pub const NOTHING_DOT: f32 = 4.0;
/// Gap between Nothing dots in points.
pub const NOTHING_DOT_GAP: f32 = 3.0;
/// Diameter of the selected rail's underline dot in points.
pub const NOTHING_UNDERLINE_DOT: f32 = 2.0;
/// Gap between selected rail underline dots in points.
pub const NOTHING_UNDERLINE_GAP: f32 = 2.0;
/// Dots in the selected rail underline.
pub const NOTHING_UNDERLINE_DOTS: usize = 3;
/// Dots across one Nothing system meter row.
pub const NOTHING_METER_COLUMNS: usize = 8;
/// Dot rows in one Nothing system meter.
pub const NOTHING_METER_ROWS: usize = 2;
/// Size of the album thumbnail in the Nothing media row in points.
pub const NOTHING_MEDIA_ART: f32 = 64.0;
/// Number of blocks in the boxy Nothing media progress bar.
pub const NOTHING_MEDIA_SEGMENTS: usize = 24;
/// Height of one Nothing media progress block in points.
pub const NOTHING_MEDIA_BLOCK_HEIGHT: f32 = 4.0;
/// Gap between Nothing media progress blocks in points.
pub const NOTHING_MEDIA_BLOCK_GAP: f32 = 3.0;
/// Corner radius of one Nothing media progress block in points.
pub const NOTHING_MEDIA_BLOCK_RADIUS: f32 = 1.0;
/// Height of a Nothing calculator key in points.
pub const NOTHING_CALC_KEY_HEIGHT: f32 = 30.0;
/// Height of the retuned Nothing calculator key: 40 DIP.
pub const NOTHING_CALC_KEY_H: f32 = 40.0;
/// Corner radius of the retuned Nothing calculator key: 12 DIP.
pub const NOTHING_CALC_KEY_RADIUS: f32 = 12.0;
/// Gap between Nothing calculator keys in points.
pub const NOTHING_CALC_KEY_GAP: f32 = 2.0;
/// Width of the Nothing calculator keypad in points.
pub const NOTHING_CALC_KEYPAD_WIDTH: f32 = 220.0;

/// The Nothing 120 ms eased fade, used instead of a spring.
pub const NOTHING_FADE: Curve = Curve::tween(0.12, Easing::EASE_OUT);

/// Nothing collapsed clock: 16 pt dot-matrix at 500 weight.
pub const NOTHING_CLOCK_TEXT: TextStyle = TextStyle::new(16.0, 500.0)
    .family(Family::Named(crate::fonts::DISPLAY_FAMILY))
    .lh(18.0);
/// Nothing large clock face: 54 pt dot-matrix at 500 weight.
pub const NOTHING_CLOCK_FACE_TEXT: TextStyle = TextStyle::new(54.0, 500.0)
    .family(Family::Named(crate::fonts::DISPLAY_FAMILY))
    .lh(58.0);
/// Nothing timer value: 34 pt dot-matrix at 500 weight.
pub const NOTHING_TIMER_TEXT: TextStyle = TextStyle::new(34.0, 500.0)
    .family(Family::Named(crate::fonts::DISPLAY_FAMILY))
    .lh(38.0);
/// Nothing calculator value: 34 pt dot-matrix at 500 weight.
pub const NOTHING_CALC_TEXT: TextStyle = TextStyle::new(34.0, 500.0)
    .family(Family::Named(crate::fonts::DISPLAY_FAMILY))
    .lh(38.0);
/// Nothing panel title and tab labels: 13 pt dot-matrix at 500 weight.
pub const NOTHING_TITLE_TEXT: TextStyle = TextStyle::new(13.0, 500.0)
    .family(Family::Named(crate::fonts::DISPLAY_FAMILY))
    .lh(16.0);
/// Nothing readout value: 20 pt dot-matrix at 500 weight.
pub const NOTHING_VALUE_TEXT: TextStyle = TextStyle::new(20.0, 500.0)
    .family(Family::Named(crate::fonts::DISPLAY_FAMILY))
    .lh(22.0);
/// Nothing compact value: 15 pt dot-matrix at 500 weight.
pub const NOTHING_SMALL_VALUE_TEXT: TextStyle = TextStyle::new(15.0, 500.0)
    .family(Family::Named(crate::fonts::DISPLAY_FAMILY))
    .lh(18.0);
/// Nothing sans title: 13 pt / 600 Geist, for panel titles and card headings.
pub const NOTHING_SANS_TITLE: TextStyle = TextStyle::new(13.0, 600.0)
    .family(Family::Named(crate::fonts::SANS_FAMILY))
    .lh(16.0);
/// Nothing sans body: 12 pt / 500 Geist.
pub const NOTHING_SANS_BODY: TextStyle = TextStyle::new(12.0, 500.0)
    .family(Family::Named(crate::fonts::SANS_FAMILY))
    .lh(16.0);
/// Nothing sans label: 10 pt / 500 Geist uppercase caps label.
pub const NOTHING_SANS_LABEL: TextStyle = TextStyle::new(10.0, 500.0)
    .family(Family::Named(crate::fonts::SANS_FAMILY))
    .tracking(0.6)
    .lh(12.0);
/// Nothing body and row text: 11 pt Geist Mono at 500 weight.
pub const NOTHING_BODY_TEXT: TextStyle = TextStyle::new(11.0, 500.0).mono();
/// Nothing label: 10 pt Geist Mono at 500 weight.
pub const NOTHING_LABEL_TEXT: TextStyle = TextStyle::new(10.0, 500.0).mono();
/// Nothing caption and status: 9 pt Geist Mono at 500 weight.
pub const NOTHING_CAPTION_TEXT: TextStyle = TextStyle::new(9.0, 500.0).mono();

/// The 36 DIP Nothing plate shared by Start, Search, apps and the overflow slot.
pub const NOTHING_PLATE: f32 = 36.0;
/// Corner radius of one 36 DIP Nothing plate: fully round at 18 DIP.
pub const NOTHING_PLATE_RADIUS: f32 = 18.0;
/// Corner radius of every Nothing panel, menu and preview card: 20 DIP.
pub const NOTHING_PANEL_RADIUS: f32 = 20.0;
/// Concentric Nothing radii: panel 24, tile 16, chip 10, mini 10 DIP.
pub const NOTHING_RADIUS_PANEL: f32 = 24.0;
/// Tile corner radius of the concentric Nothing radii set: 16 DIP.
pub const NOTHING_RADIUS_TILE: f32 = 16.0;
/// Chip and button corner radius of the concentric Nothing radii set: 10 DIP.
pub const NOTHING_RADIUS_CHIP: f32 = 10.0;
/// Small action target corner radius of the concentric Nothing radii set: 10 DIP.
pub const NOTHING_RADIUS_MINI: f32 = 10.0;
/// Corner radius of a Nothing list row and calculator key: 16 DIP.
pub const NOTHING_ROW_RADIUS: f32 = 16.0;

/// A round Nothing action target inside a tile: 20 DIP.
pub const NOTHING_MINI_TARGET: f32 = 20.0;
/// Corner radius of a round Nothing action target: 10 DIP.
pub const NOTHING_MINI_RADIUS: f32 = 10.0;
/// Glyph inside a round Nothing action target: 12 DIP.
pub const NOTHING_MINI_GLYPH: f32 = 12.0;
/// A small tile glyph beside a label: 13 DIP.
pub const NOTHING_TILE_GLYPH: f32 = 13.0;
/// Horizontal padding inside a Nothing glass tile: 10 DIP.
pub const NOTHING_TILE_PAD: f32 = 10.0;
/// Inner gap inside a Nothing glass tile row: 6 DIP.
pub const NOTHING_TILE_GAP: f32 = 6.0;
/// Vertical gap between the label row and rail inside a Nothing glass tile: 4 DIP.
pub const NOTHING_TILE_STACK_GAP: f32 = 4.0;
/// Tight two-line gap inside Nothing text stacks: 2 DIP.
pub const NOTHING_TIGHT_GAP: f32 = 2.0;
/// Height of a Nothing progress rail: 2 DIP.
pub const NOTHING_PROGRESS_H: f32 = 2.0;
/// Corner radius of a Nothing progress rail: 1 DIP.
pub const NOTHING_PROGRESS_RADIUS: f32 = 1.0;
/// The round empty-state badge diameter on a Nothing card: 40 DIP.
pub const NOTHING_EMPTY_BADGE: f32 = 40.0;
/// Corner radius of the empty-state badge: 20 DIP.
pub const NOTHING_EMPTY_RADIUS: f32 = 20.0;
/// Glyph inside the empty-state badge: 18 DIP.
pub const NOTHING_EMPTY_GLYPH: f32 = 18.0;
/// Live playing dot on a Nothing media card: 6 DIP.
pub const NOTHING_MEDIA_DOT: f32 = 6.0;
/// Live playing dot in the collapsed Nothing bar: 5 DIP.
pub const NOTHING_COLLAPSED_DOT: f32 = 5.0;
/// Soft contact shadow under the open Nothing glass notch: black 40%, 8 pt
/// down, 24 pt blur, matching the material panel elevation.
pub const NOTHING_PANEL_SHADOW: Shadow = Shadow {
    x: 0.0,
    y: 8.0,
    blur: 24.0,
    spread: 0.0,
    inset: false,
    color: Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.40,
    },
};
/// Height of a Nothing list row: 40 DIP.
pub const NOTHING_ROW_HEIGHT: f32 = 40.0;
/// Icon size inside a Nothing list row: 24 DIP.
pub const NOTHING_ROW_ICON: f32 = 24.0;
/// Horizontal padding inside a Nothing row: 8 DIP.
pub const NOTHING_ROW_PADDING: f32 = 8.0;
/// Height of a Nothing section label line: 16 DIP.
pub const NOTHING_SECTION: f32 = 16.0;
/// Hit target of the Nothing Start footer gear and power controls: 28 DIP.
pub const NOTHING_FOOTER_TARGET: f32 = 28.0;
/// Diameter of the Nothing running-state dot: 4 DIP.
pub const NOTHING_STATE_DOT: f32 = 4.0;
/// Width of the Nothing foreground-state capsule: 12 DIP.
pub const NOTHING_STATE_CAPSULE_W: f32 = 12.0;
/// Height of the Nothing foreground-state capsule: 4 DIP.
pub const NOTHING_STATE_CAPSULE_H: f32 = 4.0;
/// Bottom inset of the Nothing running and foreground state mark: 3 DIP.
pub const NOTHING_STATE_INSET: f32 = 3.0;
/// Nothing press state wash: white at 9%.
pub const NOTHING_PRESS: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.09,
};
/// Width of the Nothing keyboard focus ring: 1.5 DIP.
pub const NOTHING_FOCUS_RING: f32 = 1.5;
/// Nothing bar date and secondary mono caption: 9 pt / 500 Geist Mono.
pub const NOTHING_DATE_TEXT: TextStyle = TextStyle::new(9.0, 500.0).mono();
/// Nothing bar clock face: 20 pt dot-matrix at 500 weight.
///
/// Distinct from the 16 pt notch clock NOTHING_CLOCK_TEXT, so the bar restyle
/// never moves the notch output.
pub const NOTHING_BAR_CLOCK_TEXT: TextStyle = TextStyle::new(20.0, 500.0)
    .family(Family::Named(crate::fonts::DISPLAY_FAMILY))
    .lh(22.0);
/// Nothing list row title: 12 pt / 500 Geist.
pub const NOTHING_ROW_TITLE_TEXT: TextStyle = TextStyle::new(12.0, 500.0);
/// Nothing menu and dialog item label: 13 pt / 500 Geist.
pub const NOTHING_MENU_TEXT: TextStyle = TextStyle::new(13.0, 500.0);
/// Nothing user name in the Start footer: 13 pt / 600 Geist.
pub const NOTHING_NAME_TEXT: TextStyle = TextStyle::new(13.0, 600.0);
/// Nothing Start and All apps title: 16 pt dot-matrix at 500 weight.
pub const NOTHING_START_TITLE_TEXT: TextStyle = TextStyle::new(16.0, 500.0)
    .family(Family::Named(crate::fonts::DISPLAY_FAMILY))
    .lh(18.0);
/// Nothing calendar day numeral: 13 pt dot-matrix at 500 weight.
pub const NOTHING_DAY_TEXT: TextStyle = TextStyle::new(13.0, 500.0)
    .family(Family::Named(crate::fonts::DISPLAY_FAMILY))
    .lh(15.0);
/// Nothing New chip label: 9 pt / 600 Geist Mono.
pub const NOTHING_CHIP_TEXT: TextStyle = TextStyle::new(9.0, 600.0).mono();
/// Nothing media card and notification row title: 12 pt / 600 Geist.
pub const NOTHING_STRONG_TITLE_TEXT: TextStyle = TextStyle::new(12.0, 600.0);
/// Nothing adjacent-month day ink: white at 38%.
pub const NOTHING_ADJACENT_INK: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.38,
};

/// Gap between Nothing plate targets: 6 DIP pitch step.
pub const NOTHING_BAR_GAP: f32 = 6.0;
/// Inner gutter of the Nothing capsules: 6 DIP.
pub const NOTHING_BAR_GUTTER: f32 = 6.0;
/// Distance from the display trailing edge to the Nothing tray capsule: 8 DIP.
pub const NOTHING_BAR_EDGE_MARGIN: f32 = 8.0;
/// Gap between the Nothing app capsule and the tray capsule: 8 DIP.
pub const NOTHING_BAR_CLUSTER_GAP: f32 = 8.0;
/// Fallback folder glyph inside a Nothing app plate: 20 DIP.
pub const NOTHING_APP_FALLBACK: f32 = 20.0;
/// Width of one Nothing tray hit target: 36 DIP.
pub const NOTHING_TRAY_TARGET: f32 = 36.0;
/// Glyph size inside a Nothing tray target: 20 DIP.
pub const NOTHING_TRAY_GLYPH: f32 = 20.0;
/// Gap between the five Nothing tray targets: 2 DIP.
pub const NOTHING_TRAY_GAP: f32 = 2.0;
/// Gap between the tray targets, the clock and the show-desktop sliver: 8 DIP.
pub const NOTHING_TRAY_SECTION_GAP: f32 = 8.0;
/// Width of the Nothing tray clock column: 84 DIP.
pub const NOTHING_CLOCK_WIDTH: f32 = 84.0;
/// Diameter of the Nothing unread notification dot: 4 DIP.
pub const NOTHING_UNREAD_DOT: f32 = 4.0;
/// Inset of the Nothing unread dot from the bell target corner: 3 DIP.
pub const NOTHING_UNREAD_INSET: f32 = 3.0;
/// Fixed width of the honest empty-roster note inside the Nothing capsule.
pub const NOTHING_NOTE_WIDTH: f32 = 132.0;

/// Diameter of one dot in the 3 x 3 Nothing Start mark: 3 DIP.
pub const NOTHING_START_MARK_DOT: f32 = 3.0;
/// Centre-to-centre pitch of the Nothing Start mark: 7 DIP.
pub const NOTHING_START_MARK_PITCH: f32 = 7.0;
/// Edge of the Nothing Start mark box: 17 DIP (3 * 3 + 2 * 4 gap).
pub const NOTHING_START_MARK_BOX: f32 = 17.0;
/// Columns and rows in the Nothing Start mark.
pub const NOTHING_START_MARK_GRID: usize = 3;
/// Dots in the Nothing Start mark.
pub const NOTHING_START_MARK_COUNT: usize = NOTHING_START_MARK_GRID * NOTHING_START_MARK_GRID;

/// Width of the Nothing Start panel: 560 DIP.
pub const NOTHING_START_WIDTH: f32 = 560.0;
/// Columns in the Nothing Start pinned grid.
pub const NOTHING_START_GRID_COLUMNS: usize = 6;
/// Gap between Nothing Start grid cells: 8 DIP.
pub const NOTHING_GRID_GAP: f32 = 8.0;
/// Height of one Nothing Start grid cell: 76 DIP.
pub const NOTHING_GRID_CELL_H: f32 = 76.0;
/// Icon size inside one Nothing Start grid cell: 32 DIP.
pub const NOTHING_GRID_ICON: f32 = 32.0;
/// Width of one Nothing Start grid cell: (528 - 40) / 6 = 81.33 DIP.
pub const NOTHING_GRID_COL_WIDTH: f32 =
    (NOTHING_START_WIDTH - NOTHING_PANEL_PADDING * 2.0 - NOTHING_GRID_GAP * 5.0)
        / NOTHING_START_GRID_COLUMNS as f32;
/// Recommended app columns in Nothing Start.
pub const NOTHING_RECENT_COLUMNS: usize = 2;
/// Most recommended rows Nothing Start plans to keep.
pub const NOTHING_RECENT_ROWS_MAX: usize = 3;
/// Height of one Nothing recommended row: 48 DIP.
pub const NOTHING_RECENT_H: f32 = 48.0;
/// Icon size inside a Nothing recommended row: 28 DIP.
pub const NOTHING_RECENT_ICON: f32 = 28.0;
/// Height of the Nothing Start footer: 48 DIP.
pub const NOTHING_FOOTER_H: f32 = 48.0;
/// Height of the Nothing Start header line: 40 DIP.
pub const NOTHING_START_HEADER_H: f32 = 40.0;
/// Height of the Nothing Start panel at its floor.
pub const NOTHING_START_MIN_HEIGHT: f32 = NOTHING_PANEL_PADDING * 2.0
    + NOTHING_START_HEADER_H
    + NOTHING_PANEL_GAP
    + NOTHING_FIELD_H
    + NOTHING_PANEL_GAP
    + NOTHING_SECTION
    + NOTHING_PANEL_GAP
    + NOTHING_GRID_CELL_H
    + NOTHING_PANEL_GAP
    + NOTHING_FOOTER_H;
/// Height of a Nothing form field: 40 DIP.
pub const NOTHING_FIELD_H: f32 = 40.0;
/// Magnifier glyph size inside a Nothing field: 18 DIP.
pub const NOTHING_FIELD_ICON: f32 = 18.0;
/// Height of a Nothing NEW chip: 20 DIP.
pub const NOTHING_CHIP_H: f32 = 20.0;
/// Corner radius of a Nothing chip: 10 DIP.
pub const NOTHING_CHIP_R: f32 = 10.0;
/// Width of the Nothing Search panel: 420 DIP.
pub const NOTHING_SEARCH_WIDTH: f32 = 420.0;
/// Minimum height of the Nothing Search panel: 160 DIP.
pub const NOTHING_SEARCH_MIN_HEIGHT: f32 = 160.0;
/// Width of the Nothing overflow apps panel: 360 DIP.
pub const NOTHING_OVERFLOW_WIDTH: f32 = 360.0;
/// Width of the deferred Nothing tray overflow panel: 280 DIP.
pub const NOTHING_TRAY_OVERFLOW_WIDTH: f32 = 280.0;
/// Width of the Nothing quick settings panel: 380 DIP.
pub const NOTHING_QS_WIDTH: f32 = 380.0;
/// Height of the Nothing quick settings panel: 416 DIP.
pub const NOTHING_QS_H: f32 = NOTHING_PANEL_PADDING * 2.0
    + QUICK_TILE_ROWS as f32 * NOTHING_QS_TILE_H
    + (QUICK_TILE_ROWS as f32 - 1.0) * NOTHING_QS_GAP
    + NOTHING_QS_BATTERY_H
    + NOTHING_QS_MEDIA_H
    + NOTHING_QS_SLIDER_H * 2.0
    + NOTHING_QS_STATUS_H
    + NOTHING_QS_GAP * 5.0;
/// Width of one Nothing connectivity tile: 170 DIP.
pub const NOTHING_QS_TILE_W: f32 = 170.0;
/// Height of one Nothing connectivity tile: 64 DIP.
pub const NOTHING_QS_TILE_H: f32 = 64.0;
/// Gap between Nothing quick settings rows: 10 DIP.
pub const NOTHING_QS_GAP: f32 = 10.0;
/// Height of the Nothing battery row: 40 DIP.
pub const NOTHING_QS_BATTERY_H: f32 = 40.0;
/// Height of the Nothing media card: 64 DIP.
pub const NOTHING_QS_MEDIA_H: f32 = 64.0;
/// Artwork edge in the Nothing media card: 40 DIP.
pub const NOTHING_QS_MEDIA_ART: f32 = 40.0;
/// Artwork corner radius in the Nothing media card: 8 DIP.
pub const NOTHING_QS_MEDIA_ART_R: f32 = 8.0;
/// Previous, play and next target size in the Nothing media card: 32 DIP.
pub const NOTHING_QS_MEDIA_TARGET: f32 = 32.0;
/// Progress line height in the Nothing media card: 2 DIP.
pub const NOTHING_QS_MEDIA_PROGRESS: f32 = 2.0;
/// Height of one Nothing slider row: 48 DIP.
pub const NOTHING_QS_SLIDER_H: f32 = 48.0;
/// Corner radius of the Nothing slider pill: 16 DIP.
pub const NOTHING_QS_SLIDER_RADIUS: f32 = NOTHING_RADIUS_TILE;
/// Horizontal padding inside the Nothing slider pill: 10 DIP.
pub const NOTHING_QS_SLIDER_PAD: f32 = 10.0;
/// Height of the Nothing mini pill slider inside a Controls tile: 12 DIP.
pub const NOTHING_SLIDER_PILL_H: f32 = 12.0;
/// Corner radius of the Nothing mini pill slider: fully round at 6 DIP.
pub const NOTHING_SLIDER_PILL_RADIUS: f32 = NOTHING_SLIDER_PILL_H / 2.0;
/// Track height inside a Nothing drag slider: 4 DIP.
pub const NOTHING_QS_SLIDER_TRACK_H: f32 = 4.0;
/// Thumb diameter of a Nothing drag slider: 12 DIP.
pub const NOTHING_QS_SLIDER_THUMB: f32 = 12.0;
/// Gap between the label line and drag track in a Nothing slider: 8 DIP.
pub const NOTHING_QS_SLIDER_GAP: f32 = 8.0;
/// Nothing quick-settings glyph size: 18 DIP.
pub const NOTHING_QS_TOGGLE_GLYPH: f32 = 18.0;
/// The Nothing quick-settings status strip height: the 40 pt battery row.
pub const NOTHING_QS_STATUS_STRIP_H: f32 = NOTHING_QS_BATTERY_H;
/// The Nothing status strip corner radius.
pub const NOTHING_QS_STATUS_STRIP_RADIUS: f32 = NOTHING_RADIUS;
/// The Nothing status strip horizontal padding; zero stays flush.
pub const NOTHING_QS_STATUS_STRIP_PADDING: f32 = 0.0;
/// Gap between the Nothing Ethernet and battery readouts.
pub const NOTHING_QS_STATUS_GAP: f32 = NOTHING_QS_GAP;
/// Gap between a Nothing status readout glyph and its text column.
pub const NOTHING_QS_STATUS_ICON_GAP: f32 = NOTHING_PANEL_GAP;
/// Nothing status strip caption type.
pub const NOTHING_QS_STATUS_LABEL_TEXT: TextStyle = TextStyle::new(9.0, 500.0).mono().lh(12.0);
/// Nothing status strip value type.
pub const NOTHING_QS_STATUS_VALUE_TEXT: TextStyle = NOTHING_LABEL_TEXT;
/// Height of the Nothing quick-settings status row: 32 DIP.
pub const NOTHING_QS_STATUS_H: f32 = 32.0;
/// Inner padding of a Nothing connectivity tile: 12 DIP.
pub const NOTHING_QS_TILE_PADDING: f32 = 12.0;
/// Width of the Nothing notification centre: 380 DIP.
pub const NOTHING_CENTRE_WIDTH: f32 = 380.0;
/// Header height of the Nothing calendar block: 24 DIP.
pub const NOTHING_CAL_HEADER: f32 = 24.0;
/// Weekday strip height of the Nothing calendar: 16 DIP.
pub const NOTHING_CAL_WEEKDAY: f32 = 16.0;
/// Week rows in the Nothing month calendar.
pub const NOTHING_CAL_WEEKS: usize = 6;
/// Height of one Nothing calendar day cell: 26 DIP.
pub const NOTHING_CAL_CELL_H: f32 = 26.0;
/// Diameter of the Nothing calendar today disc: 22 DIP.
pub const NOTHING_CAL_TODAY: f32 = 22.0;
/// Navigation target in the Nothing calendar header: 24 DIP.
pub const NOTHING_CAL_NAV: f32 = 24.0;
/// Event row height in the Nothing calendar block: 32 DIP.
pub const NOTHING_CAL_EVENT: f32 = 32.0;
/// Gap below the Nothing calendar grid before its event line: 12 DIP.
pub const NOTHING_CAL_BLOCK_GAP: f32 = 12.0;
/// Height of the Nothing calendar block: 240 DIP.
pub const NOTHING_CAL_BLOCK: f32 = NOTHING_CAL_HEADER
    + NOTHING_CAL_WEEKDAY
    + NOTHING_CAL_WEEKS as f32 * NOTHING_CAL_CELL_H
    + NOTHING_CAL_EVENT
    + NOTHING_CAL_BLOCK_GAP;
/// Height of one Nothing notification row: 56 DIP.
pub const NOTHING_NOTIF_ROW: f32 = 56.0;
/// Gap between Nothing notification rows: 4 DIP.
pub const NOTHING_NOTIF_GAP: f32 = 4.0;
/// Height of the Nothing notification section heading: 20 DIP.
pub const NOTHING_NOTIF_SECTION: f32 = 20.0;
/// Width of the Nothing Clear-all button: 96 DIP.
pub const NOTHING_CLEAR_W: f32 = 96.0;
/// Height of the Nothing Clear-all button: 32 DIP.
pub const NOTHING_CLEAR_H: f32 = 32.0;
/// Fixed chrome of the Nothing combined centre: padding, calendar, section and clear.
pub const NOTHING_CENTRE_FIXED_HEIGHT: f32 = NOTHING_PANEL_PADDING * 2.0
    + NOTHING_CAL_BLOCK
    + NOTHING_PANEL_GAP
    + NOTHING_SECTION
    + NOTHING_PANEL_GAP
    + NOTHING_CLEAR_H;
/// Width of the Nothing power menu: 220 DIP.
pub const NOTHING_POWER_WIDTH: f32 = 220.0;
/// Height of one Nothing power menu row: 40 DIP.
pub const NOTHING_POWER_ROW: f32 = 40.0;
/// Padding inside the Nothing power menu: 8 DIP.
pub const NOTHING_POWER_PADDING: f32 = 8.0;
/// Width of the Nothing app jump menu: 220 DIP.
pub const NOTHING_JUMP_WIDTH: f32 = 220.0;
/// Height of the Nothing app jump menu header: 44 DIP.
pub const NOTHING_JUMP_HEADER: f32 = 44.0;
/// Width of the Nothing bar context menu: 188 DIP.
pub const NOTHING_BAR_MENU_WIDTH: f32 = 188.0;
/// Padding inside a Nothing menu card: 6 DIP.
pub const NOTHING_MENU_PADDING: f32 = 6.0;
/// Height of one Nothing menu item: 36 DIP.
pub const NOTHING_MENU_ITEM: f32 = 36.0;
/// Glyph size inside a Nothing menu item: 16 DIP.
pub const NOTHING_MENU_GLYPH: f32 = 16.0;
// Panel rooms. The Nothing capsule is 46 high with an 8 pt bottom margin, so
// the 540 pt minimum overlay leaves 478 pt above it and the 744 pt adaptive
// maximum leaves 682 pt.

/// Clear panel room above the Nothing capsule at the 540 pt overlay floor.
pub const NOTHING_PANEL_ROOM: f32 =
    BAR_ISLAND_WINDOW_HEIGHT - BAR_THEME_BOTTOM_MARGIN * 2.0 - BAR_NOTHING_HEIGHT;
/// Clear panel room above the Nothing capsule at the 744 pt overlay maximum.
pub const NOTHING_PANEL_ROOM_MAX: f32 =
    BAR_ISLAND_WINDOW_HEIGHT_MAX - BAR_THEME_BOTTOM_MARGIN * 2.0 - BAR_NOTHING_HEIGHT;
/// Largest height the Nothing overflow apps panel may paint.
pub const NOTHING_OVERFLOW_MAX_HEIGHT: f32 = NOTHING_PANEL_ROOM_MAX;
/// Largest height the Nothing notification centre may paint.
pub const NOTHING_NOTIF_MAX_HEIGHT: f32 = NOTHING_PANEL_ROOM_MAX;
/// Tallest height the Nothing Start panel may grow to: the 682 pt maximum room.
pub const NOTHING_START_MAX_HEIGHT: f32 = NOTHING_PANEL_ROOM_MAX;

// ---------------------------------------------------------------------------
// Bottom bar (ADR-0002 Stage B)
// ---------------------------------------------------------------------------
//
// The replacing bar hides the Windows taskbar behind the watchdog and draws
// Openotch's visible bar. Every value below is measured from the four reference
// languages (Material, Haze, iOS, Nothing): a 44-52 pt body, 24-26 pt icons,
// 10-23 pt radii and a glass rim. The dev-only augment mode leaves the native
// taskbar untouched.

/// Widest floating body; Material fills it, the other themes centre inside it.
pub const BAR_WIDTH: f32 = 720.0;
/// The Windows-fidelity body height shared by Material and Haze: 44 DIP.
pub const BAR_HEIGHT: f32 = 44.0;
/// The dock body height: the measured floor plus the 1.6x peak artwork and the
/// hover label above it. The largest tile needs 104.4 pt; 110 leaves a small
/// top margin. This is the whole live overlay height for the dock, so the
/// window carries no empty context-menu band above the visible glass.
pub const BAR_MAX_HEIGHT: f32 = 110.0;
/// Distance from the work-area bottom edge to the floating body. Takeover puts
/// the bar on the native taskbar's edge, so its live margin is flush.
pub const BAR_BOTTOM_MARGIN: f32 = 0.0;
/// The bottom margin the capsule themes (iOS, Nthing) leave below the body.
pub const BAR_THEME_BOTTOM_MARGIN: f32 = 8.0;
/// Inner gutter of a bar body or a nested segment.
pub const BAR_PADDING: f32 = 6.0;
/// Gap between the bar's pill clusters.
pub const BAR_GAP: f32 = 8.0;
/// Gap between app targets inside one cluster.
pub const BAR_ITEM_GAP: f32 = 4.0;
/// Vertical gap between an app tile and its name or underline.
pub const BAR_LABEL_GAP: f32 = 2.0;
/// Vertical gap between the clock time and date lines: 0 pt.
pub const BAR_CLOCK_LINE_GAP: f32 = 0.0;
/// Hairline divider width between Haze segments.
pub const BAR_DIVIDER_WIDTH: f32 = 1.0;
/// Running-state dot diameter.
pub const BAR_DOT: f32 = 4.0;
/// Active-app underline width.
pub const BAR_UNDERLINE_WIDTH: f32 = 14.0;
/// Active-app underline height.
pub const BAR_UNDERLINE_HEIGHT: f32 = 2.0;
/// Distance from the app target's bottom edge to its underline.
pub const BAR_UNDERLINE_INSET: f32 = 3.0;
/// Hover magnify factor for one app target.
pub const BAR_MAGNIFY: f32 = 1.12;
/// Opacity of a peeked (auto-hidden) bar.
pub const BAR_PEEK_OPACITY: f32 = 0.62;
/// Logical thickness reserved from the work area when the bar reserves space.
pub const BAR_APPBAR_THICKNESS: f32 = 60.0;

/// iOS body height: 40 pt tile plus 21 pt headroom for magnification.
pub const BAR_IOS_HEIGHT: f32 = 61.0;
/// iOS body radius: a 23 pt capsule.
pub const BAR_IOS_RADIUS: f32 = 23.0;
/// iOS app target: the 40 pt dock tile.
pub const BAR_IOS_TILE: f32 = 40.0;
/// iOS app-target radius.
pub const BAR_IOS_TILE_RADIUS: f32 = 20.0;
/// iOS program artwork size: 80% of the 40 pt tile.
pub const BAR_IOS_ICON: f32 = 32.0;
/// iOS gap between dock tiles.
pub const BAR_IOS_GAP: f32 = 8.0;
/// iOS leading/trailing gutter.
pub const BAR_IOS_GUTTER: f32 = 10.0;
/// iOS Dock auto-hide delay in milliseconds.
pub const BAR_IOS_AUTO_HIDE_MS: u64 = 500;
/// The shorter auto-hide leave delay used by the non-dock themes.
pub const BAR_AUTO_HIDE_MS: u64 = 250;

// Dock (the iOS bar): the measured macOS ruler with smaller tiles. The floor is
// a rounded rect; the artwork is 80.5% of the tile and its radius is 22.5% of
// the artwork with continuous corners. The floor bottom-to-artwork pad is a
// fixed 16 pt so the icons sit on the bottom edge instead of floating.

/// Small dock tile: 40 pt.
pub const BAR_DOCK_SMALL_TILE: f32 = 40.0;
/// Medium (default) dock tile: 44 pt.
pub const BAR_DOCK_MEDIUM_TILE: f32 = 44.0;
/// Large dock tile: 50 pt.
pub const BAR_DOCK_LARGE_TILE: f32 = 50.0;
/// Artwork edge as a fraction of the resting tile.
pub const BAR_DOCK_ARTWORK_FACTOR: f32 = 0.805;
/// Artwork corner radius as a fraction of the artwork.
pub const BAR_DOCK_ARTWORK_RADIUS_FACTOR: f32 = 0.225;
/// Gap between tiles as a fraction of the resting tile.
pub const BAR_DOCK_GAP_FACTOR: f32 = 0.096;
/// Floor bottom to artwork bottom: a fixed 16 pt.
pub const BAR_DOCK_ARTWORK_PAD: f32 = 16.0;
/// Leading/trailing floor pad.
pub const BAR_DOCK_SIDE_PAD: f32 = 10.0;
/// Floor corner radius.
pub const BAR_DOCK_FLOOR_RADIUS: f32 = 18.0;
/// Separator line thickness.
pub const BAR_DOCK_SEPARATOR_WIDTH: f32 = 1.0;
/// Separator line height.
pub const BAR_DOCK_SEPARATOR_HEIGHT: f32 = 36.0;
/// Extra horizontal room the separator owns, beyond its 1 pt line.
pub const BAR_DOCK_SEPARATOR_EXTRA: f32 = 22.0;
/// Running-dot width.
pub const BAR_DOCK_DOT_WIDTH: f32 = 3.0;
/// Running-dot height.
pub const BAR_DOCK_DOT_HEIGHT: f32 = 4.0;
/// Distance from the artwork bottom to the dot centre.
pub const BAR_DOCK_DOT_OFFSET: f32 = 5.0;
/// Magnification peak as a fraction of the resting tile.
pub const BAR_DOCK_PEAK_FACTOR: f32 = 1.6;
/// Hard ceiling on the magnified tile edge, so no dock never presents a 128 pt
/// icon on a 1080p display.
pub const BAR_DOCK_PEAK_MAX: f32 = 96.0;
/// Warped-ruler half width as a multiple of the resting tile.
pub const BAR_DOCK_INFLUENCE_FACTOR: f32 = 4.0;
/// Hover label gap above the peak artwork.
pub const BAR_DOCK_LABEL_GAP: f32 = 6.0;
/// Hover label corner radius.
pub const BAR_DOCK_LABEL_RADIUS: f32 = 6.0;
/// Hover label horizontal padding.
pub const BAR_DOCK_LABEL_PADDING_X: f32 = 7.0;
/// Hover label vertical padding.
pub const BAR_DOCK_LABEL_PADDING_Y: f32 = 3.0;
/// Hover label plate width.
pub const BAR_DOCK_LABEL_WIDTH: f32 = 160.0;
/// Hover label plate height.
pub const BAR_DOCK_LABEL_HEIGHT: f32 = 18.0;
/// Hover label type.
pub const BAR_DOCK_LABEL_TEXT: TextStyle = TextStyle::new(12.0, 500.0);
/// Launch bounce height.
pub const BAR_DOCK_BOUNCE_HEIGHT: f32 = 14.0;
/// Launch bounce duration.
pub const BAR_DOCK_BOUNCE_MS: u64 = 520;
/// Gap between the dock floor and the optional Windows tray cluster.
pub const BAR_DOCK_TRAY_GAP: f32 = 10.0;
/// Width of the honest note floor when the roster has no apps.
pub const BAR_DOCK_EMPTY_WIDTH: f32 = 200.0;

/// Floor top: a lit neutral glass tint over the wallpaper, not an opaque body.
pub const BAR_DOCK_GLASS_TOP: Color = Color {
    r: 0.025_2,
    g: 0.025_2,
    b: 0.029_6,
    a: 0.40,
};
/// Floor bottom: the darker glass tint; still translucent so the wallpaper reads.
pub const BAR_DOCK_GLASS_BOTTOM: Color = Color {
    r: 0.003_67,
    g: 0.003_67,
    b: 0.004_77,
    a: 0.28,
};
/// Floor rim top: the bright specular edge, white at 62%.
pub const BAR_DOCK_RIM_TOP: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.62,
};
/// Floor rim bottom: the reflected bottom edge, white at 26%.
pub const BAR_DOCK_RIM_BOTTOM: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.26,
};
/// Floor rim width.
pub const BAR_DOCK_RIM_WIDTH: f32 = 1.0;
/// Inner top highlight: the specular wash under the rim, white at 18%.
pub const BAR_DOCK_INNER_TOP: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.18,
};
/// Inner bottom highlight: a faint reflected floor, white at 4%.
pub const BAR_DOCK_INNER_BOTTOM: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.04,
};
/// Mono running dot.
pub const BAR_DOCK_DOT: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.55,
};
/// Hover-label plate.
pub const BAR_DOCK_LABEL_FILL: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 0.78,
};
/// Floor contact shadow: black at 50%, 6 pt down, 18 pt blur.
pub const BAR_DOCK_SHADOW: Shadow = Shadow {
    x: 0.0,
    y: 6.0,
    blur: 18.0,
    spread: 0.0,
    inset: false,
    color: Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.50,
    },
};

/// Material body height: the shared 44 pt Windows body.
pub const BAR_MATERIAL_HEIGHT: f32 = BAR_HEIGHT;
/// Material cluster radius: a 24 pt expressive pill.
pub const BAR_MATERIAL_RADIUS: f32 = 24.0;
/// Material nested footer/tray-pill radius.
pub const BAR_MATERIAL_SEGMENT_RADIUS: f32 = 16.0;
/// Material app target width: the measured 44 pt tile.
pub const BAR_MATERIAL_TILE: f32 = BAR_APP_BUTTON_WIDTH;
/// Material app-target pill radius.
pub const BAR_MATERIAL_TILE_RADIUS: f32 = 16.0;
/// Material program icon size: 24 pt, filled when selected.
pub const BAR_MATERIAL_ICON: f32 = BAR_APP_ICON;
/// Material gap between app tiles.
pub const BAR_MATERIAL_GAP: f32 = 4.0;
/// Material leading/trailing gutter.
pub const BAR_MATERIAL_GUTTER: f32 = 6.0;
/// Material selected circle diameter: 44 pt primary.
pub const BAR_MATERIAL_SELECTED_CIRCLE: f32 = 44.0;
/// Material state-layer wash alpha used by hover/press.
pub const BAR_MATERIAL_STATE_WASH: f32 = 0.10;

/// Haze body height: the shared 44 pt Windows body.
pub const BAR_HAZE_HEIGHT: f32 = BAR_HEIGHT;
/// Haze body radius: a 10 pt boxy pill.
pub const BAR_HAZE_RADIUS: f32 = 10.0;
/// Haze coloured app tile width: the shared 44 pt Windows button.
pub const BAR_HAZE_TILE: f32 = BAR_APP_BUTTON_WIDTH;
/// Haze app-tile radius.
pub const BAR_HAZE_TILE_RADIUS: f32 = 8.0;
/// Haze program icon size.
pub const BAR_HAZE_ICON: f32 = BAR_APP_ICON;
/// Haze gap between app tiles.
pub const BAR_HAZE_GAP: f32 = 4.0;
/// Haze leading/trailing gutter.
pub const BAR_HAZE_GUTTER: f32 = 6.0;

/// Nthing body height: the 46 pt chip band.
pub const BAR_NOTHING_HEIGHT: f32 = 46.0;
/// Nthing continuous capsule radius.
pub const BAR_NOTHING_RADIUS: f32 = 23.0;
/// Nthing plate edge: the 36 pt square shared by every bar target.
pub const BAR_NOTHING_CHIP: f32 = NOTHING_PLATE;
/// Nthing plate radius: fully round at 18 pt.
pub const BAR_NOTHING_CHIP_RADIUS: f32 = NOTHING_PLATE_RADIUS;
/// Nthing program artwork size: 26 pt.
pub const BAR_NOTHING_ICON: f32 = 26.0;
/// Nthing gap between plates: 6 pt pitch.
pub const BAR_NOTHING_GAP: f32 = NOTHING_BAR_GAP;
/// Nthing capsule leading/trailing gutter: 6 pt.
pub const BAR_NOTHING_GUTTER: f32 = NOTHING_BAR_GUTTER;
/// Nthing running-state dot: 4 pt red.
pub const BAR_NOTHING_DOT: f32 = NOTHING_STATE_DOT;
/// Nthing bar clock face: 20 pt dot-matrix, distinct from the 22 pt notch clock.
pub const BAR_NOTHING_CLOCK_TEXT: TextStyle = NOTHING_BAR_CLOCK_TEXT;

/// Monogram fallback radius as a fraction of the icon slot.
pub const BAR_MONOGRAM_RADIUS_FACTOR: f32 = 0.3;

/// One Windows app or Start/Search button: 44 DIP wide.
pub const BAR_APP_BUTTON_WIDTH: f32 = 44.0;
/// One Windows app or Start/Search button: 44 DIP tall (the body height).
pub const BAR_APP_BUTTON_HEIGHT: f32 = BAR_HEIGHT;
/// Program icon inside one app button: 24 DIP.
pub const BAR_APP_ICON: f32 = 24.0;
/// App buttons sit flush with one another, exactly like the Windows taskbar.
pub const BAR_APP_GAP: f32 = 0.0;
/// The width the tray, its gaps and the body padding reserve on the trailing
/// side. The app fit is measured against the space this leaves.
pub const BAR_TRAY_RESERVED: f32 = 320.0;

/// Running app state pill: 6 x 3.
pub const BAR_STATE_RUNNING_WIDTH: f32 = 6.0;
/// Running app state pill height.
pub const BAR_STATE_RUNNING_HEIGHT: f32 = 3.0;
/// Foreground app state pill: 16 x 3.
pub const BAR_STATE_FOREGROUND_WIDTH: f32 = 16.0;
/// Foreground app state pill height.
pub const BAR_STATE_FOREGROUND_HEIGHT: f32 = 3.0;
/// Distance from the app button's bottom edge to its state pill.
pub const BAR_STATE_PILL_BOTTOM: f32 = 3.0;
/// The rounded square behind a foreground app's icon: 40 x 40.
pub const BAR_FOREGROUND_HIGHLIGHT: f32 = 40.0;
/// Foreground highlight corner radius.
pub const BAR_FOREGROUND_HIGHLIGHT_RADIUS: f32 = 8.0;
/// Wash alpha of the foreground highlight over the bar body.
pub const BAR_FOREGROUND_WASH_ALPHA: f32 = 0.10;

/// The `...` overflow button width.
pub const BAR_OVERFLOW_WIDTH: f32 = BAR_APP_BUTTON_WIDTH;
/// Gap between the overflow flyout and the bar body.
pub const BAR_OVERFLOW_GAP: f32 = 8.0;
/// Overflow flyout outer padding.
pub const BAR_OVERFLOW_PADDING: f32 = 6.0;
/// Overflow flyout corner radius.
pub const BAR_OVERFLOW_RADIUS: f32 = 12.0;
/// Gap between overflow flyout rows.
pub const BAR_OVERFLOW_ROW_GAP: f32 = 4.0;

/// The Start/Search button width: the same 44 pt Windows target.
pub const BAR_CONTROL_WIDTH: f32 = BAR_APP_BUTTON_WIDTH;
/// The glyph inside one Start or Search button: 24 DIP.
pub const BAR_CONTROL_GLYPH: f32 = BAR_APP_ICON;

/// The glyph size in a tray target.
pub const BAR_SYSTEM_GLYPH: f32 = 18.0;
/// Width of one tray target.
pub const BAR_SYSTEM_TARGET: f32 = 32.0;
/// Width of the show-desktop sliver at the bar's trailing edge.
pub const BAR_SHOW_DESKTOP_WIDTH: f32 = 6.0;
/// Diameter of the notifications unread dot.
pub const BAR_UNREAD_DOT: f32 = 6.0;
/// Diameter of the bell's unread count badge.
pub const BAR_UNREAD_BADGE: f32 = 16.0;
/// Type size inside the unread count badge.
pub const BAR_UNREAD_BADGE_TEXT: f32 = 10.0;
/// Type style inside the unread count badge.
pub const BAR_UNREAD_BADGE_FONT: TextStyle = TextStyle::new(BAR_UNREAD_BADGE_TEXT, 600.0);
/// How far the unread badge overhangs the bell target.
pub const BAR_UNREAD_BADGE_OVERHANG: f32 = 2.0;
/// Inset of the unread dot from the tray target's top-right corner.
pub const BAR_UNREAD_DOT_INSET: f32 = 3.0;
/// Live overlay height for the non-dock themes: the body, its bottom margin and
/// room for the context menu and overflow flyout above it.
pub const BAR_WINDOW_HEIGHT: f32 = BAR_MAX_HEIGHT + BAR_THEME_BOTTOM_MARGIN + 96.0;
/// Live overlay height for the iOS dock: exactly the glass floor and its peak
/// label headroom, with no invisible band above the dock.
pub const BAR_DOCK_WINDOW_HEIGHT: f32 = BAR_MAX_HEIGHT;

// The three-island dock. The dock is split into a Start/search island, an app
// island and a tray/clock island. The overlay is taller than the islands so
// the Start, search, control-centre, calendar, notification, preview and jump
// surfaces can open above them without resizing the window.

/// The legacy and minimum live overlay height for the three-island dock, including panel room.
///
/// 540 pt is the 2x baseline and the floor of the adaptive range; the live
/// overlay grows with the display's logical height up to
/// [`BAR_ISLAND_WINDOW_HEIGHT_MAX`].
pub const BAR_ISLAND_WINDOW_HEIGHT: f32 = 540.0;
/// Largest adaptive live overlay height for the three-island dock: 744 pt.
///
/// At 100% and 125% scaling a 1080p display asks for 744 pt; 150% gives 720 pt
/// and 200% keeps the 540 pt floor. The clamp lives in
/// `taskbar::geometry::island_window_height`.
pub const BAR_ISLAND_WINDOW_HEIGHT_MAX: f32 = 744.0;
/// Largest iOS panel room at the adaptive overlay maximum: 680 pt.
///
/// Computed from [`BAR_ISLAND_WINDOW_HEIGHT_MAX`] by removing both
/// [`BAR_ISLAND_MARGIN`] gaps and the [`BAR_ISLAND_HEIGHT`] plate:
/// 744 - 8 - 48 - 8 = 680.
pub const BAR_PANEL_ROOM_MAX_IOS: f32 =
    BAR_ISLAND_WINDOW_HEIGHT_MAX - BAR_ISLAND_MARGIN - BAR_ISLAND_HEIGHT - BAR_ISLAND_MARGIN;
/// The gap between the islands and the physical bottom edge.
pub const BAR_ISLAND_MARGIN: f32 = 8.0;
/// Height of the left and right islands.
pub const BAR_ISLAND_HEIGHT: f32 = 48.0;
/// Height of the middle app island.
pub const BAR_ISLAND_MIDDLE_HEIGHT: f32 = 48.0;
/// Corner radius of every island plate.
pub const BAR_ISLAND_RADIUS: f32 = 18.0;
/// Inner padding of an island plate.
pub const BAR_ISLAND_PAD: f32 = 8.0;
/// Gap between an island's targets.
pub const BAR_ISLAND_GAP: f32 = 6.0;
/// Gap between the three islands' plates.
pub const BAR_ISLAND_SPACE: f32 = 8.0;
/// One middle app tile.
pub const BAR_ISLAND_TILE: f32 = 40.0;
/// Program artwork inside one middle tile.
pub const BAR_ISLAND_ICON: f32 = 28.0;
/// App tile corner radius.
pub const BAR_ISLAND_TILE_RADIUS: f32 = 10.0;
/// Resting width of the left island: pad, Start and the search field.
pub const BAR_ISLAND_LEFT_WIDTH: f32 = 292.0;
/// Search field width inside the left island.
pub const BAR_ISLAND_SEARCH_WIDTH: f32 = 230.0;
/// Resting width of the right island on the primary display.
///
/// Pad, five 20 pt tray targets on 12 pt gaps, the separator and the 96 pt
/// content-fit clock column, keeping the measured 3 pt slack on the 4 pt grid.
pub const BAR_ISLAND_RIGHT_WIDTH: f32 = 288.0;
/// Resting width of the right island on a secondary display, where the status
/// symbols are absent and only the bell, separator and clock remain.
pub const BAR_ISLAND_SECONDARY_RIGHT_WIDTH: f32 = 164.0;
/// Width of the iOS right island with the hidden-icons overflow target: 320 pt.
///
/// Pad, six 20 pt tray targets on 12 pt gaps, the separator and the 96 pt
/// content-fit clock column, keeping the 2 pt slack on the 4 pt grid.
pub const BAR_ISLAND_RIGHT_WIDTH_OVERFLOW: f32 = 320.0;
/// Display width at which the full iOS layout with the overflow target fits: 764 pt.
///
/// Both margins, the full left plate, the narrowest middle plate, the overflow
/// right plate and both plate gaps.
pub const BAR_ISLAND_FULL_DISPLAY_OVERFLOW: f32 = BAR_ISLAND_MARGIN * 2.0
    + BAR_ISLAND_LEFT_WIDTH
    + BAR_ISLAND_MIDDLE_MIN
    + BAR_ISLAND_RIGHT_WIDTH_OVERFLOW
    + BAR_ISLAND_SPACE * 2.0;
/// Smallest middle island, used by the empty roster.
pub const BAR_ISLAND_MIDDLE_MIN: f32 = 120.0;
/// Gap between middle app tiles.
pub const BAR_ISLAND_APP_GAP: f32 = 4.0;
/// Peak magnification of a middle app tile: 1.2x fits the 48 pt plate.
pub const BAR_ISLAND_PEAK_FACTOR: f32 = 1.2;
/// Warped-ruler half width as a multiple of the resting middle tile.
pub const BAR_ISLAND_INFLUENCE_FACTOR: f32 = 2.0;
/// Height of the middle island's single magnifying strip: the 48 pt plate.
pub const BAR_ISLAND_STRIP_HEIGHT: f32 = 48.0;
/// Hairline width between the status run and the clock.
pub const BAR_ISLAND_SEPARATOR_WIDTH: f32 = 1.0;
/// Hairline height between the status run and the clock.
pub const BAR_ISLAND_SEPARATOR_HEIGHT: f32 = 24.0;
/// Size of one live tray glyph in the right island.
pub const BAR_ISLAND_TRAY_GLYPH: f32 = 16.0;
/// Width of one tray glyph's hit target; the island height supplies the rest.
pub const BAR_ISLAND_TRAY_TARGET: f32 = 20.0;
/// Even gap between the right island's tray targets.
pub const BAR_ISLAND_TRAY_GAP: f32 = 12.0;
/// Size of the Windows logo inside the Start target.
pub const BAR_ISLAND_LOGO: f32 = 20.0;
/// The Start target's square hit area.
pub const BAR_ISLAND_TARGET: f32 = 40.0;
/// The clock's time line: 20 pt at 600 weight, tabular.
pub const BAR_ISLAND_CLOCK_TIME_TEXT: TextStyle = TextStyle::new(20.0, 600.0).mono();
/// The clock's date line: 11 pt at 500 weight.
pub const BAR_ISLAND_CLOCK_DATE_TEXT: TextStyle = TextStyle::new(11.0, 500.0);
/// Width of the foreground app's selection ring.
pub const BAR_ISLAND_SELECTION_RING: f32 = 1.5;
/// Alpha of the foreground app's selection ring over the accent.
pub const BAR_ISLAND_SELECTION_ALPHA: f32 = 0.55;
/// The battery shell's width.
pub const BAR_ISLAND_BATTERY_WIDTH: f32 = 20.0;
/// The battery shell's height.
pub const BAR_ISLAND_BATTERY_HEIGHT: f32 = 12.0;
/// The battery shell's corner radius.
pub const BAR_ISLAND_BATTERY_RADIUS: f32 = 3.0;
/// The battery fill's inset inside the shell.
pub const BAR_ISLAND_BATTERY_INSET: f32 = 2.0;
/// The battery nub's width.
pub const BAR_ISLAND_BATTERY_NUB_WIDTH: f32 = 2.0;
/// The battery nub's height.
pub const BAR_ISLAND_BATTERY_NUB_HEIGHT: f32 = 4.0;
/// Stroke width of the battery outline.
pub const BAR_ISLAND_BATTERY_STROKE: f32 = 1.5;
/// Width of the drawn battery glyph box: shell, gap and terminal nub (23 pt).
pub const BAR_ISLAND_BATTERY_GLYPH_WIDTH: f32 =
    BAR_ISLAND_BATTERY_WIDTH + BAR_ISLAND_RIM_WIDTH + BAR_ISLAND_BATTERY_NUB_WIDTH;
/// Optical size of the Bluetooth rune; its glyph is visually wider than Wi-Fi.
pub const BAR_ISLAND_BLUETOOTH_GLYPH: f32 = 15.0;
/// Largest height of the overflow roster panel.
pub const BAR_PANEL_OVERFLOW_MAX_HEIGHT: f32 = 460.0;
/// Extra breathing room under the overflow roster's last whole row.
pub const BAR_PANEL_OVERFLOW_BOTTOM: f32 = 8.0;
/// One overflow dot's diameter.
pub const BAR_ISLAND_OVERFLOW_DOT: f32 = 3.0;
/// Gap between the three overflow dots.
pub const BAR_ISLAND_OVERFLOW_GAP: f32 = 3.0;
/// The island's 1 px outer rim: white at 8%.
pub const BAR_ISLAND_RIM: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.08,
};
/// The island's outer rim width.
pub const BAR_ISLAND_RIM_WIDTH: f32 = 1.0;
/// The opaque form of the rim for panels: 8% white pre-composited over the page.
///
/// A panel's rim is a filled plate behind its body, so its 1 px band is the only
/// pixel of that plate that shows. A translucent fill would export as a bright
/// straight-alpha band; this value is the composited result, #232325 in sRGB.
pub const BAR_PANEL_RIM_FILL: Color = Color {
    r: 0.016_4,
    g: 0.016_4,
    b: 0.016_8,
    a: 1.0,
};
/// Top of the island's 1 px inner highlight: white at 14%.
pub const BAR_ISLAND_HIGHLIGHT_TOP: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.14,
};
/// Bottom of the island's 1 px inner highlight: transparent.
pub const BAR_ISLAND_HIGHLIGHT_BOTTOM: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.0,
};
/// Height of the island's inner top highlight.
pub const BAR_ISLAND_HIGHLIGHT_HEIGHT: f32 = 1.0;
/// The island's outer shadow: black at 35%, 8 pt down, 24 pt blur.
pub const BAR_ISLAND_SHADOW: Shadow = Shadow {
    x: 0.0,
    y: 8.0,
    blur: 24.0,
    spread: 0.0,
    inset: false,
    color: Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.35,
    },
};
/// Diameter of an app's running dot on the middle island.
pub const BAR_ISLAND_DOT: f32 = 4.0;
/// Distance from a middle tile's bottom edge to its running dot.
pub const BAR_ISLAND_DOT_INSET: f32 = 4.0;
/// Clear gap between the iOS running dot and the artwork above it.
pub const BAR_ISLAND_DOT_GAP: f32 = 2.0;
/// Width of the remaining list panels (the overflow roster and clipboard).
pub const BAR_PANEL_WIDTH: f32 = 360.0;
/// Height of the remaining list panels (the overflow roster and clipboard).
pub const BAR_PANEL_HEIGHT: f32 = 368.0;
/// Width of the Start panel.
pub const BAR_PANEL_START_WIDTH: f32 = 560.0;
/// Design height of the Start panel, before the display clamp.
pub const BAR_PANEL_START_HEIGHT: f32 = 600.0;
/// Smallest Start panel height, so a short roster still reads as a panel.
pub const BAR_PANEL_START_MIN_HEIGHT: f32 = 420.0;
/// Width of the search panel.
pub const BAR_PANEL_SEARCH_WIDTH: f32 = 420.0;
/// Smallest search panel height.
pub const BAR_PANEL_SEARCH_MIN_HEIGHT: f32 = 160.0;
/// Largest search panel height.
pub const BAR_PANEL_SEARCH_MAX_HEIGHT: f32 = 420.0;
/// Width of the control-centre panel.
pub const BAR_PANEL_CONTROL_WIDTH: f32 = 380.0;
/// Width of the notification panel.
pub const BAR_PANEL_NOTIFICATIONS_WIDTH: f32 = 380.0;
/// Smallest notification panel height.
pub const BAR_PANEL_NOTIFICATIONS_MIN_HEIGHT: f32 = 168.0;
/// Largest notification panel height.
pub const BAR_PANEL_NOTIFICATIONS_MAX_HEIGHT: f32 = 420.0;
/// Width of the calendar panel.
pub const BAR_PANEL_CALENDAR_WIDTH: f32 = 320.0;
/// Height of the calendar panel.
pub const BAR_PANEL_CALENDAR_HEIGHT: f32 = 240.0;
/// Height of the compact Start panel for one or two rows of apps.
pub const BAR_PANEL_COMPACT_HEIGHT: f32 = 368.0;
/// Corner radius of every panel.
pub const BAR_PANEL_RADIUS: f32 = 18.0;
/// Inner padding of a panel.
pub const BAR_PANEL_PADDING: f32 = 12.0;
/// Gap between rows inside a panel.
pub const BAR_PANEL_GAP: f32 = 8.0;
/// Height of one list row or settings row.
pub const BAR_PANEL_ROW_HEIGHT: f32 = 40.0;
/// Height of one action row in a popover.
pub const BAR_PANEL_ACTION_HEIGHT: f32 = 34.0;
/// Gap between the panel and the island it is anchored to.
pub const BAR_PANEL_ANCHOR_GAP: f32 = 8.0;
/// App grid columns in the Start panel.
pub const BAR_PANEL_GRID_COLUMNS: usize = 4;
/// One Start-panel app cell.
pub const BAR_PANEL_TILE: f32 = 96.0;
/// Largest one Start-panel pinned cell; the four columns share the panel width.
pub const BAR_PANEL_CELL_MAX: f32 = 128.0;
/// One pinned app icon in the Start grid.
pub const BAR_PANEL_PINNED_ICON: f32 = 56.0;
/// One panel-row app icon: the 24 pt render of the 192 px artwork.
pub const BAR_PANEL_ICON: f32 = 24.0;
/// One recent-app icon in Start.
pub const BAR_PANEL_RECENT_ICON: f32 = 28.0;
/// Height of one recent-app row in Start.
pub const BAR_PANEL_RECENT_HEIGHT: f32 = 52.0;
/// Height of one search result row.
pub const BAR_PANEL_SEARCH_ROW: f32 = 48.0;
/// Height of one notification row.
pub const BAR_PANEL_NOTIFICATION_ROW: f32 = 64.0;
/// One notification app icon.
pub const BAR_PANEL_NOTIFICATION_ICON: f32 = 30.0;
/// Corner radius of the notification app mark's plate, 30% of its edge.
pub const BAR_PANEL_NOTIFICATION_RADIUS: f32 = BAR_PANEL_NOTIFICATION_ICON * 0.3;
/// Height of a panel footer row.
pub const BAR_PANEL_FOOTER_HEIGHT: f32 = 40.0;
/// Diameter of the Start footer's neutral avatar disc.
pub const BAR_PANEL_AVATAR: f32 = 28.0;
/// The Start footer's power target.
pub const BAR_PANEL_POWER: f32 = 28.0;
/// Diameter of the power glyph's ring.
pub const BAR_PANEL_POWER_GLYPH: f32 = 16.0;
/// Size of the Start footer's person glyph inside the avatar disc.
pub const BAR_PANEL_AVATAR_GLYPH: f32 = 16.0;
/// Stroke width of the power ring and stem.
pub const BAR_PANEL_POWER_STROKE: f32 = 1.5;
/// One control-centre tile height.
pub const BAR_CONTROL_TILE_HEIGHT: f32 = 84.0;
/// The narrowest a control-centre tile may be.
pub const BAR_CONTROL_TILE_MIN_WIDTH: f32 = 112.0;
/// Corner radius of one control-centre tile.
pub const BAR_CONTROL_TILE_RADIUS: f32 = 16.0;
/// Wash alpha inside the tonal circle of an on control-centre tile.
pub const BAR_CONTROL_CIRCLE_WASH_ALPHA: f32 = 0.24;
/// The tonal circle behind a control-centre glyph.
pub const BAR_CONTROL_CIRCLE: f32 = 36.0;
/// The glyph inside a control-centre tonal circle.
pub const BAR_CONTROL_CIRCLE_GLYPH: f32 = 32.0;
/// The glyph inside a slider or footer row.
pub const BAR_CONTROL_ICON: f32 = 24.0;
/// The glyph inside a control-centre plate, kept for the step targets.
pub const BAR_CONTROL_TILE_GLYPH: f32 = 20.0;
/// A control-centre progress track's height.
pub const BAR_CONTROL_TRACK_HEIGHT: f32 = 4.0;
/// A control-centre progress knob's diameter.
pub const BAR_CONTROL_KNOB: f32 = 10.0;
/// Wash alpha behind an on control-centre tile.
pub const BAR_CONTROL_ON_WASH_ALPHA: f32 = 0.16;
/// One volume or brightness step target.
pub const BAR_CONTROL_STEP: f32 = 28.0;
/// The slider handle's diameter.
pub const BAR_CONTROL_HANDLE: f32 = 20.0;
/// Stroke of the page-coloured ring inside the slider handle.
pub const BAR_CONTROL_HANDLE_RING: f32 = 2.0;
/// Height of one slider block: label line plus track line.
pub const BAR_CONTROL_SLIDER_HEIGHT: f32 = 68.0;
/// Height of the iOS slider pill: 54 pt.
pub const BAR_CONTROL_PILL_HEIGHT: f32 = 54.0;
/// Corner radius of the iOS slider pill: fully round at 27 pt.
pub const BAR_CONTROL_PILL_RADIUS: f32 = BAR_CONTROL_PILL_HEIGHT / 2.0;
/// Horizontal padding inside the iOS slider pill: 12 pt.
pub const BAR_CONTROL_PILL_PAD: f32 = 12.0;
/// Fraction at which pill content on the left cluster flips to fill ink.
pub const SLIDER_INK_ON_FILL_AT: f32 = 0.25;
/// Fraction at which the trailing pill value flips to fill ink.
pub const SLIDER_INK_ON_VALUE_AT: f32 = 0.90;
/// The full-panel iOS quick-settings height: two connectivity tiles, battery,
/// media card, two sliders, toggles, status row and the six gaps between them:
/// 24 + 64 + 40 + 72 + 136 + 40 + 28 + 48 = 452 pt.
pub const BAR_CONTROL_PANEL_HEIGHT: f32 = BAR_ISLAND_RIM_WIDTH * 2.0
    + BAR_PANEL_PADDING * 2.0
    + QUICK_TILE_ROWS as f32 * BAR_QS_TILE_HEIGHT
    + (QUICK_TILE_ROWS as f32 - 1.0) * BAR_PANEL_GAP
    + BAR_QS_BATTERY_HEIGHT
    + BAR_QS_MEDIA_CARD
    + BAR_CONTROL_SLIDER_HEIGHT * 2.0
    + BAR_QS_STATUS_ROW
    + BAR_PANEL_GAP * 5.0;
/// Start grid columns for the full-panel iOS Start layout.
///
/// Kept beside the legacy [`BAR_PANEL_GRID_COLUMNS`] so the Start slice can
/// flip the view and the token together without moving other panels.
pub const BAR_PANEL_START_GRID_COLUMNS: usize = 6;
/// One full-panel iOS Start grid cell height: 88 pt.
pub const BAR_PANEL_TILE_HEIGHT: f32 = 88.0;
/// One pinned app icon in the full-panel iOS Start grid: 44 pt.
pub const BAR_PANEL_GRID_ICON: f32 = 44.0;
/// One recommended/recent row in the full-panel iOS Start panel: 48 pt.
pub const BAR_PANEL_RECENT_ROW_HEIGHT: f32 = 48.0;
/// Recommended app columns in the full-panel iOS Start panel.
pub const BAR_PANEL_RECENT_COLUMNS: usize = 2;
/// Most recent-app rows the iOS Start panel shows.
pub const BAR_PANEL_RECENT_ROWS_MAX: usize = 3;
/// Full-panel iOS Start footer row height: 48 pt.
pub const BAR_PANEL_FOOTER_ROW_HEIGHT: f32 = 48.0;
/// The Start footer's gear/power hit target: 28 pt.
pub const BAR_PANEL_FOOTER_TARGET: f32 = 28.0;
/// Full-panel iOS Start field height: 40 pt.
pub const BAR_PANEL_START_FIELD_HEIGHT: f32 = 40.0;
/// Full-panel iOS Start field corner radius: 20 pt.
pub const BAR_PANEL_START_FIELD_RADIUS: f32 = BAR_PANEL_START_FIELD_HEIGHT / 2.0;
/// Start and Search field text: 13 pt at 500 weight.
pub const BAR_PANEL_FIELD_TEXT: TextStyle = TextStyle::new(13.0, 500.0);
/// Width of one full-panel iOS Start grid cell: (560 - 24 - 5 * 8) / 6.
pub const BAR_PANEL_START_CELL_WIDTH: f32 =
    (BAR_PANEL_START_WIDTH - BAR_PANEL_PADDING * 2.0 - BAR_PANEL_GAP * 5.0)
        / BAR_PANEL_START_GRID_COLUMNS as f32;
/// Full-panel iOS Start grid label: 11 pt at 500 weight.
pub const BAR_PANEL_GRID_TEXT: TextStyle = TextStyle::new(11.0, 500.0);
/// Height of one full-panel Start "N more" line: 36 pt.
pub const BAR_PANEL_MORE_HEIGHT: f32 = 36.0;
/// Horizontal gap between the two Recommended columns on iOS: 6 pt.
pub const BAR_PANEL_RECENT_COL_GAP: f32 = 6.0;
/// Vertical gap between Recommended rows on iOS: 8 pt.
pub const BAR_PANEL_RECENT_ROW_GAP: f32 = 8.0;
/// One notification row in the combined iOS centre: 56 pt.
pub const BAR_PANEL_NOTIFICATION_ROW_HEIGHT: f32 = 56.0;
/// Combined iOS notification/calendar centre width: 380 pt.
pub const BAR_CENTRE_WIDTH: f32 = 380.0;
/// Combined iOS centre Clear-all footer height: 32 pt.
pub const BAR_CENTRE_FOOTER: f32 = 32.0;
/// Quick-settings connectivity tile columns on iOS.
pub const BAR_QS_COLUMNS: usize = 2;
/// One iOS quick-settings tile height: 64 pt.
pub const BAR_QS_TILE_HEIGHT: f32 = 64.0;
/// One iOS quick-settings tile corner radius: 16 pt.
pub const BAR_QS_TILE_RADIUS: f32 = 16.0;
/// One iOS quick-settings tile glyph: 20 pt.
pub const BAR_QS_TILE_GLYPH: f32 = 20.0;
/// Quick Settings parity tile columns: two per row.
pub const QUICK_TILE_COLUMNS: usize = 2;
/// Quick Settings parity feature grid rows: three rows of six tiles.
pub const QUICK_TILE_ROWS: usize = 3;
/// Quick Settings parity feature tile height: 64 DIP.
pub const QUICK_TILE_HEIGHT: f32 = 64.0;
/// Quick Settings parity round icon action target: 40 DIP.
pub const QUICK_TILE_ICON_ACTION: f32 = 40.0;
/// Quick Settings parity detail-tile chevron: 14 DIP.
pub const QUICK_TILE_CHEVRON: f32 = 14.0;
/// Quick Settings parity inline detail row height: 30 DIP.
pub const QUICK_DETAIL_ROW: f32 = 30.0;
/// Quick Settings parity visible detail rows before the list scrolls: five.
pub const QUICK_DETAIL_VISIBLE_ROWS: usize = 5;
/// Quick Settings parity inline detail spring: 380 ms, critically damped.
pub const QUICK_DETAIL_SPRING: Spring = Spring::new(0.38, 0.0);
/// The iOS quick-settings battery strip height: 40 pt.
pub const BAR_QS_BATTERY_HEIGHT: f32 = 40.0;
/// The iOS quick-settings media card height: 72 pt.
pub const BAR_QS_MEDIA_CARD: f32 = 72.0;
/// The iOS media card artwork size: 48 pt.
pub const BAR_QS_MEDIA_ART: f32 = 48.0;
/// The iOS media card artwork corner radius: 8 pt.
pub const BAR_QS_MEDIA_ART_RADIUS: f32 = 8.0;
/// The iOS media card previous/next target: 28 pt.
pub const BAR_QS_MEDIA_ACTION: f32 = 28.0;
/// The iOS media card play/pause target: 36 pt.
pub const BAR_QS_MEDIA_PLAY: f32 = 36.0;
/// The iOS media card progress line height: 2 pt.
pub const BAR_QS_MEDIA_PROGRESS: f32 = 2.0;
/// The music glyph inside the empty iOS media artwork tile: 20 pt.
pub const BAR_QS_MEDIA_ART_GLYPH: f32 = 20.0;
/// The previous/next glyph inside the iOS media card: 18 pt.
pub const BAR_QS_MEDIA_ACTION_GLYPH: f32 = 18.0;
/// The play/pause glyph inside the iOS media card: 22 pt.
pub const BAR_QS_MEDIA_PLAY_GLYPH: f32 = 22.0;
/// The iOS quick-settings status row height: 28 pt.
pub const BAR_QS_STATUS_ROW: f32 = 28.0;
/// The iOS quick-settings Ethernet/battery status strip height: 40 pt.
pub const BAR_QS_STATUS_STRIP_HEIGHT: f32 = BAR_QS_BATTERY_HEIGHT;
/// The iOS status strip corner radius: the 16 pt quick-tile radius.
pub const BAR_QS_STATUS_STRIP_RADIUS: f32 = BAR_QS_TILE_RADIUS;
/// Horizontal padding inside the iOS status strip.
pub const BAR_QS_STATUS_STRIP_PADDING: f32 = BAR_PANEL_GAP + BAR_LABEL_GAP;
/// Gap between the Ethernet and battery status readouts.
pub const BAR_QS_STATUS_STRIP_GAP: f32 = BAR_PANEL_GAP;
/// Gap between a status readout's glyph and its two-line text column.
pub const BAR_QS_STATUS_ICON_GAP: f32 = BAR_PANEL_GAP;
/// Caption type in the iOS status strip: `Ethernet` and `Battery`.
pub const BAR_QS_STATUS_LABEL_TEXT: TextStyle = TextStyle::new(10.0, 500.0).lh(14.0);
/// Value type in the iOS status strip.
pub const BAR_QS_STATUS_VALUE_TEXT: TextStyle = TextStyle::new(12.0, 600.0).lh(16.0);
/// Volume below this percent shows the VOLUME_DOWN slider glyph.
pub const BAR_QS_VOLUME_LOW_BELOW: u8 = 50;
/// Calendar month-header height: 24 pt.
pub const BAR_CAL_HEADER: f32 = 24.0;
/// Calendar weekday strip height: 16 pt.
pub const BAR_CAL_WEEKDAY: f32 = 16.0;
/// Week rows in a month calendar grid.
pub const BAR_CAL_WEEKS: usize = 6;
/// One calendar day cell height: 28 pt.
pub const BAR_CAL_CELL_H: f32 = 28.0;
/// The calendar's today disc diameter: 24 pt.
pub const BAR_CAL_TODAY: f32 = 24.0;
/// Calendar previous/next navigation target: 24 pt.
pub const BAR_CAL_NAV: f32 = 24.0;
/// Calendar event line height: 32 pt.
pub const BAR_CAL_EVENT: f32 = 32.0;
/// Gap inside the calendar block: 4 pt.
pub const BAR_CAL_GAP: f32 = 4.0;
/// The six-week iOS calendar block: header, weekday, weeks, events and gap.
///
/// 24 + 16 + 6 * 28 + 32 + 4 = 244 pt.
pub const BAR_CAL_BLOCK_HEIGHT: f32 = BAR_CAL_HEADER
    + BAR_CAL_WEEKDAY
    + BAR_CAL_WEEKS as f32 * BAR_CAL_CELL_H
    + BAR_CAL_EVENT
    + BAR_CAL_GAP;
/// Calendar month title in the combined centre: 15 pt at 600 weight.
pub const BAR_CAL_MONTH_TEXT: TextStyle = TextStyle::new(15.0, 600.0);
/// Calendar weekday labels in the combined centre: 12 pt at 500 weight.
pub const BAR_CAL_WEEKDAY_TEXT: TextStyle = TextStyle::new(12.0, 500.0);
/// Calendar day numerals in the combined centre: 12 pt at 500 weight.
pub const BAR_CAL_DAY_TEXT: TextStyle = TextStyle::new(12.0, 500.0);
/// Selected-day ring width in a calendar cell: 1.5 pt.
pub const BAR_CAL_SELECTED_RING: f32 = 1.5;
/// Adjacent-month day ink in the calendar grid: primary ink at 38% alpha.
pub const BAR_CAL_ADJACENT_INK: Color = Color {
    r: TEXT_PRIMARY.r,
    g: TEXT_PRIMARY.g,
    b: TEXT_PRIMARY.b,
    a: BAR_DISABLED_ALPHA,
};
/// Today-disc ink in the calendar grid: the page base colour.
pub const BAR_CAL_TODAY_INK: Color = SURFACE_BASE;
/// Power-menu popover width: 220 pt.
pub const BAR_POWER_MENU_WIDTH: f32 = 220.0;
/// One power-menu row height: 40 pt.
pub const BAR_POWER_MENU_ITEM: f32 = 40.0;
/// Height of the power menu's unavailable reason row: 32 pt.
pub const BAR_POWER_MENU_REASON_HEIGHT: f32 = 32.0;
/// Height of the account menu's header line: 24 pt.
pub const BAR_ACCOUNT_MENU_HEADER: f32 = 24.0;
/// Width of the iOS, Haze and Nothing account menu: 260 pt.
pub const BAR_ACCOUNT_MENU_WIDTH: f32 = 260.0;
/// Width of the Material account menu: 280 pt.
pub const M3E_ACCOUNT_MENU_WIDTH: f32 = 280.0;
/// Disabled ink opacity on iOS: 38%.
pub const BAR_DISABLED_ALPHA: f32 = 0.38;
/// Disabled control container on iOS: primary ink at 12% alpha.
pub const BAR_QS_DISABLED_FILL: Color = Color {
    r: TEXT_PRIMARY.r,
    g: TEXT_PRIMARY.g,
    b: TEXT_PRIMARY.b,
    a: 0.12,
};
/// Disabled control ink on iOS: primary ink at 38% alpha.
pub const BAR_QS_DISABLED_INK: Color = Color {
    r: TEXT_PRIMARY.r,
    g: TEXT_PRIMARY.g,
    b: TEXT_PRIMARY.b,
    a: 0.38,
};
/// iOS on-tile fill: the cyan accent at 16% alpha.
pub const BAR_QS_TILE_ON_FILL: Color = Color {
    r: ACCENT_CYAN.r,
    g: ACCENT_CYAN.g,
    b: ACCENT_CYAN.b,
    a: BAR_CONTROL_ON_WASH_ALPHA,
};
/// iOS on-tile circle fill: the cyan accent at 24% alpha.
pub const BAR_QS_TILE_CIRCLE_ON_FILL: Color = Color {
    r: ACCENT_CYAN.r,
    g: ACCENT_CYAN.g,
    b: ACCENT_CYAN.b,
    a: BAR_CONTROL_CIRCLE_WASH_ALPHA,
};
/// "New" chip height in All apps: 20 pt.
pub const BAR_CHIP_HEIGHT: f32 = 20.0;
/// "New" chip corner radius: 10 pt.
pub const BAR_CHIP_RADIUS: f32 = 10.0;
/// iOS "New" chip fill: the cyan accent at 16% wash.
pub const BAR_CHIP_FILL: Color = Color {
    r: ACCENT_CYAN.r,
    g: ACCENT_CYAN.g,
    b: ACCENT_CYAN.b,
    a: 0.16,
};
/// iOS "New" chip ink: the cyan accent.
pub const BAR_CHIP_INK: Color = ACCENT_CYAN;
/// iOS panel enter curve: 220 ms emphasized decelerate.
pub const BAR_PANEL_ENTER: Curve = Curve::tween(0.22, Easing::cubic(0.2, 0.0, 0.0, 1.0));
/// iOS panel rise in points: 14 pt.
pub const BAR_PANEL_TRAVEL: f32 = 14.0;
/// Grid fallback threshold: six columns at 500 pt inner width and wider.
pub const PANEL_FALLBACK_4_WIDTH: f32 = 500.0;
/// Grid fallback threshold: four columns at 380 pt inner width and wider.
pub const PANEL_FALLBACK_3_WIDTH: f32 = 380.0;
/// Start's section label type.
pub const BAR_PANEL_SECTION_TEXT: TextStyle = TextStyle::new(10.0, 600.0);
/// Start's section label height.
pub const BAR_PANEL_SECTION_HEIGHT: f32 = 16.0;
/// A panel header: 15 pt at 600 weight.
pub const BAR_PANEL_HEADER_TEXT: TextStyle = TextStyle::new(15.0, 600.0);
/// Height of one panel header line.
pub const BAR_PANEL_HEADER_HEIGHT: f32 = 20.0;
/// Height of a panel's centred empty state.
pub const BAR_PANEL_EMPTY_HEIGHT: f32 = 64.0;
/// Height of one calendar week-strip cell.
pub const BAR_PANEL_WEEK_HEIGHT: f32 = 36.0;
/// Height of the calendar's today card.
pub const BAR_PANEL_TODAY_HEIGHT: f32 = 72.0;
/// The calendar's day numeral: 28 pt at 700 weight.
pub const BAR_PANEL_DAY_TEXT: TextStyle = TextStyle::new(28.0, 700.0);
/// A panel row title: 13 pt at 600 weight.
pub const BAR_PANEL_TITLE_TEXT: TextStyle = TextStyle::new(13.0, 600.0);
/// A panel body line: 12 pt at 450 weight.
pub const BAR_PANEL_BODY_TEXT: TextStyle = TextStyle::new(12.0, 450.0);
/// A control tile label: 13 pt at 600 weight.
pub const BAR_CONTROL_LABEL_TEXT: TextStyle = TextStyle::new(13.0, 600.0);
/// A control tile state line: 11 pt at 500 weight.
pub const BAR_CONTROL_STATE_TEXT: TextStyle = TextStyle::new(11.0, 500.0);
/// A panel meta line, count or timestamp: 11 pt at 500 weight.
pub const BAR_PANEL_META_TEXT: TextStyle = TextStyle::new(11.0, 500.0);
/// Height of a panel search field.
pub const BAR_PANEL_FIELD_HEIGHT: f32 = 36.0;
/// Width of Start's small Back target.
pub const BAR_PANEL_BACK_WIDTH: f32 = 56.0;
/// Height of Start's small Back target.
pub const BAR_PANEL_BACK_HEIGHT: f32 = 28.0;
/// Base width of one hover-preview window card: 196 DIP at 100% scale.
pub const PREVIEW_CARD_WIDTH: f32 = 196.0;
/// Height of a card's title row: 28 DIP at 100% scale.
pub const PREVIEW_TITLE_ROW: f32 = 28.0;
/// App icon edge in a card's title row: 16 DIP.
pub const PREVIEW_ICON: f32 = 16.0;
/// Close hit target in a card's title row: 22 DIP.
pub const PREVIEW_CLOSE_TARGET: f32 = 22.0;
/// Close glyph inside the 22 DIP target: 16 DIP.
pub const PREVIEW_CLOSE_GLYPH: f32 = 16.0;
/// Most window cards one preview grid shows per row: 6 columns.
pub const PREVIEW_GRID_COLUMNS: usize = 6;
/// Most window cards one preview grid shows per column: 3 rows.
pub const PREVIEW_GRID_ROWS: usize = 3;
/// Gap between two preview cards in the grid: 8 DIP.
pub const PREVIEW_GRID_GAP: f32 = 8.0;
/// Inner padding of a preview card and its popup: 8 DIP.
pub const PREVIEW_PADDING: f32 = 8.0;
/// Lowest hover-preview card scale, in percent.
pub const PREVIEW_SCALE_MIN_PERCENT: u16 = 60;
/// Highest hover-preview card scale, in percent.
pub const PREVIEW_SCALE_MAX_PERCENT: u16 = 200;
/// Default hover-preview card scale, in percent.
pub const PREVIEW_SCALE_DEFAULT_PERCENT: u16 = 100;
/// Pointer dwell before the preview opens, in milliseconds.
pub const PREVIEW_DWELL_MS: u64 = 80;
/// Delay before swapping to another hovered app, in milliseconds.
pub const PREVIEW_SWAP_MS: u64 = 200;
/// Grace after leaving both icon and popup before closing, in milliseconds.
pub const PREVIEW_CLOSE_MS: u64 = 300;
/// Picture aspect used when a window reports no usable source aspect: 16:9.
pub const PREVIEW_SOURCE_ASPECT: f32 = 16.0 / 9.0;
/// Fallback app icon inside a minimized/unavailable picture slot: 32 DIP.
pub const PREVIEW_FALLBACK_ICON: f32 = 32.0;
/// Width of the preview's caret notch.
pub const PREVIEW_CARET_SIZE: f32 = 10.0;
/// The iOS preview title's app name: 12 pt at 600 weight.
pub const PREVIEW_TITLE_TEXT: TextStyle = TextStyle::new(12.0, 600.0);
/// Clock column width inside the right island: 96 pt.
///
/// Fits the widest 20 pt mono time line, "10:38 PM", at 96 pt measured width.
pub const BAR_ISLAND_CLOCK_WIDTH: f32 = 96.0;
/// Width of the app jump menu.
pub const BAR_JUMP_WIDTH: f32 = 220.0;
/// Height of the jump menu's app header row.
pub const BAR_JUMP_HEADER_HEIGHT: f32 = 44.0;
/// Height of one jump-menu action row.
pub const BAR_JUMP_ROW_HEIGHT: f32 = 32.0;
/// One jump-menu action glyph.
pub const BAR_JUMP_GLYPH: f32 = 16.0;
/// Horizontal travel, in points, before a press on an app becomes a reorder.
pub const BAR_DRAG_THRESHOLD: f32 = 4.0;
/// Context-menu width.
pub const BAR_MENU_WIDTH: f32 = 188.0;
/// Context-menu item height.
pub const BAR_MENU_ITEM_HEIGHT: f32 = 34.0;
/// Gap between two context-menu items.
pub const BAR_MENU_ITEM_GAP: f32 = 2.0;
/// Context-menu outer padding.
pub const BAR_MENU_PADDING: f32 = 4.0;
/// Context-menu gap above the bar body.
pub const BAR_MENU_GAP: f32 = 8.0;
/// Context-menu corner radius.
pub const BAR_MENU_RADIUS: f32 = 12.0;
/// Context-menu item text.
pub const BAR_MENU_TEXT: TextStyle = TextStyle::new(13.0, 500.0);

/// iOS glass body: `#0B0B0C` at 74% over the desktop, no blur.
pub const BAR_GLASS_BODY: Color = Color {
    r: 0.003_346_5,
    g: 0.003_346_5,
    b: 0.003_676_5,
    a: 0.74,
};
/// The same body at 35% for the opt-in acrylic path, where DWM blurs behind it.
pub const BAR_ACRYLIC_BODY: Color = Color {
    r: 0.003_346_5,
    g: 0.003_346_5,
    b: 0.003_676_5,
    a: 0.35,
};
/// iOS glass rim: primary text at 22% alpha, a 1 pt bone edge.
pub const BAR_GLASS_RIM: Color = Color {
    r: 0.863_157_2,
    g: 0.846_873_2,
    b: 0.806_952_3,
    a: 0.22,
};
/// Width of the glass rim in points.
pub const BAR_GLASS_RIM_WIDTH: f32 = 1.0;

/// Inner padding of a tray or clock cluster.
pub const BAR_TRAY_PADDING: f32 = 12.0;
/// Gap inside a tray cluster.
pub const BAR_TRAY_GAP: f32 = 10.0;
/// Inner padding of a nested Material pill.
pub const BAR_NESTED_PADDING: f32 = 4.0;
/// Smallest gap between a pinned group and the running group.
pub const BAR_PINNED_DIVIDER_HEIGHT: f32 = 20.0;
/// iOS glass raised fill (app target): the Black raised at 80%.
pub const BAR_GLASS_RAISED: Color = Color {
    r: 0.011_612_2,
    g: 0.011_612_2,
    b: 0.012_286_5,
    a: 0.80,
};

/// Material flat tonal body: the measured page `#060606`, opaque.
pub const BAR_MATERIAL_BODY: Color = Color {
    r: 0.001_821_2,
    g: 0.001_821_2,
    b: 0.001_821_2,
    a: 1.0,
};

/// Haze flat body: `#0E0E10` at 95%.
pub const BAR_HAZE_BODY: Color = Color {
    r: 0.004_777_0,
    g: 0.004_777_0,
    b: 0.006_048_8,
    a: 0.95,
};

/// Nothing plate fill: the #101011 raised surface, opaque so plates never read as glass.
pub const BAR_NOTHING_CHIP_FILL: Color = NOTHING_RAISED;

/// The floating body's contact shadow: black at 35%, 10 pt down, 8 pt inset.
pub const BAR_DROP_SHADOW: Shadow = Shadow {
    x: 0.0,
    y: 10.0,
    blur: 0.0,
    spread: -8.0,
    inset: false,
    color: Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.35,
    },
};

/// Bar clock: 14 pt mono at 600 weight.
pub const BAR_CLOCK_TEXT: TextStyle = TextStyle::new(14.0, 600.0).mono();

/// The clock-and-date column width used by the pure tray measure.
pub const BAR_CLOCK_WIDTH: f32 = 92.0;
/// Bar date and secondary tray line: 10 pt at 500 weight.
pub const BAR_DATE_TEXT: TextStyle = TextStyle::new(10.0, 500.0);
/// Bar app label: 10 pt at 500 weight.
pub const BAR_LABEL_TEXT: TextStyle = TextStyle::new(10.0, 500.0);
/// Nothing bar label: 9 pt mono at 500 weight.
pub const BAR_NOTHING_LABEL_TEXT: TextStyle = TextStyle::new(9.0, 500.0).mono();

// ---------------------------------------------------------------------------
// Material 3 Expressive: shapes, islands, panels, type and motion
// ---------------------------------------------------------------------------

/// M3 medium shape, 12 pt: list rows, fields and control tiles.
pub const M3E_SHAPE_MD: f32 = 12.0;
/// M3 large shape, 16 pt: the 52 pt island plates.
pub const M3E_SHAPE_LG: f32 = 16.0;
/// M3 extra-large shape, 28 pt: every floating panel.
pub const M3E_SHAPE_XL: f32 = 28.0;

// Island geometry. All three plates share one baseline: display bottom minus
// the margin minus the plate height.

/// Height of all three island plates.
pub const M3E_ISLAND_HEIGHT: f32 = 52.0;
/// Inner padding of every island plate.
pub const M3E_ISLAND_PAD: f32 = 4.0;
/// Gap between two plates, and between the status row and the clock.
pub const M3E_ISLAND_SPACE: f32 = 12.0;
/// Width of the left Start/search plate.
pub const M3E_ISLAND_LEFT_WIDTH: f32 = 300.0;
/// Width of the left plate when the display drops its search field: Start only.
pub const M3E_ISLAND_LEFT_NARROW: f32 = 112.0;
/// Width of the right tray/clock plate on the primary display.
///
/// Pad, four 40 pt tray targets on 4 pt gaps, the 12 pt plate gap and the
/// 84 pt content-fit clock column.
pub const M3E_ISLAND_RIGHT_WIDTH: f32 = 276.0;
/// Width of the right plate on a secondary display: bell plus clock only.
///
/// Pad, the 40 pt bell, the 12 pt plate gap and the 84 pt clock column.
pub const M3E_ISLAND_RIGHT_SECONDARY: f32 = 144.0;
/// Width of the Material right plate with the hidden-icons overflow target: 320 pt.
///
/// Pad, five 40 pt tray targets on 4 pt gaps, the 12 pt plate gap and the
/// 84 pt content-fit clock column.
pub const M3E_ISLAND_RIGHT_WIDTH_OVERFLOW: f32 = 320.0;
/// Display width at which the full three-plate layout fits.
///
/// The full left plate, the full right plate, both 12 pt gaps and the narrowest
/// middle plate. A display at least this wide draws the full-width plates; a
/// narrower one uses the narrow plates so the three never overlap.
pub const M3E_ISLAND_FULL_DISPLAY: f32 =
    M3E_ISLAND_LEFT_WIDTH + M3E_ISLAND_RIGHT_WIDTH + M3E_ISLAND_SPACE * 2.0 + M3E_MIDDLE_MIN;
/// Display width below which the narrow layout drops its search field and app
/// plate.
///
/// The narrow left plate, the secondary right plate, both 12 pt gaps and the
/// narrowest middle plate. Between this and [`M3E_ISLAND_FULL_DISPLAY`] the
/// narrow plates keep the middle; below it the middle is dropped and the two
/// side plates fit with one gap (352 pt exactly).
pub const M3E_ISLAND_NARROW_DISPLAY: f32 =
    M3E_ISLAND_LEFT_NARROW + M3E_ISLAND_RIGHT_SECONDARY + M3E_ISLAND_SPACE * 2.0 + M3E_MIDDLE_MIN;
/// Display width at which the full Material layout with the overflow target fits: 732 pt.
///
/// The full left plate, the overflow right plate, both 12 pt gaps, the
/// narrowest middle plate and both margins.
pub const M3E_ISLAND_FULL_DISPLAY_OVERFLOW: f32 = M3E_ISLAND_FULL_DISPLAY
    + (M3E_ISLAND_RIGHT_WIDTH_OVERFLOW - M3E_ISLAND_RIGHT_WIDTH)
    + BAR_ISLAND_MARGIN * 2.0;
/// A square icon target: the Start button.
pub const M3E_ICON_BUTTON: f32 = 48.0;
/// The glyph inside every island target.
pub const M3E_ICON: f32 = 24.0;
/// The island and panel field height.
pub const M3E_FIELD_HEIGHT: f32 = 48.0;
/// The island search field width.
pub const M3E_SEARCH_WIDTH: f32 = 236.0;
/// Horizontal padding of the app plate around the nav slots.
pub const M3E_NAV_PAD: f32 = 8.0;
/// One nav slot width: the paint and hit box of an app.
pub const M3E_NAV_ITEM: f32 = 56.0;
/// Width of the active nav indicator: a compact chip hugging the 24 pt icon.
///
/// 44 pt leaves 6 pt side margins inside the 56 pt nav slot, with the
/// indicator's corner radius the shared M3E medium shape (12 pt), never a
/// full-width capsule.
pub const M3E_NAV_INDICATOR_W: f32 = 44.0;
/// Height of the active nav indicator: 32 inside the 52 pt plate.
pub const M3E_NAV_INDICATOR_H: f32 = 32.0;
/// Gap between nav slots.
pub const M3E_NAV_GAP: f32 = 4.0;
/// Diameter of the running-state dot.
pub const M3E_STATE_DOT: f32 = 4.0;
/// The running dot's bottom inset inside its slot.
pub const M3E_STATE_DOT_INSET: f32 = 6.0;
/// Narrowest middle plate: one slot plus both pads.
pub const M3E_MIDDLE_MIN: f32 = 72.0;
/// The tray target: a 40 pt square hit box around a 24 pt glyph.
pub const M3E_TRAY_TARGET: f32 = 40.0;
/// The clock block width.
pub const M3E_CLOCK_WIDTH: f32 = 84.0;
/// The strip reserved under the primary display for the islands: 52 + 8.
pub const M3E_ISLAND_RESERVE: f32 = M3E_ISLAND_HEIGHT + BAR_ISLAND_MARGIN;

// Material 3 Expressive glass dock. The Material islands adopt the same
// near-black glass, hairline rim and soft shadow as the floating control card
// so the dock and the quick-settings card read as one material.

/// Material dock plate fill: the control card's near-black glass, `#101010`
/// at 88% alpha.
pub const M3E_DOCK_GLASS: Color = M3E_CONTROL_GLASS;
/// Hairline rim around every Material dock plate: white at 10% alpha.
pub const M3E_DOCK_RIM: Color = M3E_CONTROL_RIM;
/// Width of the Material dock rim in points: 1 pt.
pub const M3E_DOCK_RIM_WIDTH: f32 = M3E_CONTROL_RIM_WIDTH;
/// Soft contact shadow under every Material dock plate.
pub const M3E_DOCK_SHADOW: Shadow = M3E_CONTROL_SHADOW;
/// Corner radius of the three Material dock plates: 20 pt.
pub const M3E_DOCK_RADIUS: f32 = 20.0;
/// Tonal rest pill for Start, the search icon target and the search field:
/// the control container tone.
pub const M3E_DOCK_CONTAINER: Color = M3E_CONTROL_CONTAINER;
/// Raised tonal pill for an open or selected Material dock target.
pub const M3E_DOCK_CONTAINER_HIGH: Color = M3E_CONTROL_CONTAINER_HIGH;
/// Glass fill for the Material search field: white at 7% alpha over the plate.
pub const M3E_DOCK_FIELD: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.07,
};
/// Soft tonal chip behind the foreground app and under a hovered app: white
/// at 11% alpha.
pub const M3E_DOCK_CHIP: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.11,
};
/// The dragged app chip: white at 17% alpha.
pub const M3E_DOCK_CHIP_DRAG: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.17,
};
/// Corner radius of an app chip, tray target and clock target: 14 pt.
pub const M3E_DOCK_CHIP_RADIUS: f32 = 14.0;
/// Corner radius of the search pill and the Start circle: fully round.
pub const M3E_DOCK_PILL_RADIUS: f32 = 24.0;
/// Height of the Material search pill inside the 52 pt plate: 40 pt.
pub const M3E_DOCK_SEARCH_H: f32 = 40.0;
/// Corner radius of the 40 pt search pill: 20 pt.
pub const M3E_DOCK_SEARCH_RADIUS: f32 = M3E_DOCK_SEARCH_H / 2.0;
/// Horizontal padding inside the search pill: 14 pt.
pub const M3E_DOCK_SEARCH_PAD: f32 = 14.0;
/// Gap between the search magnifier and its placeholder text: 10 pt.
pub const M3E_DOCK_SEARCH_GAP: f32 = 10.0;
/// Glyph size inside the Material search pill: 20 pt.
pub const M3E_DOCK_SEARCH_GLYPH: f32 = 20.0;
/// Dock hover state layer: white at 8% alpha.
pub const M3E_DOCK_STATE_HOVER: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.08,
};
/// Dock focus state layer: white at 14% alpha.
pub const M3E_DOCK_STATE_FOCUS: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.14,
};
/// Dock press state layer: white at 18% alpha.
pub const M3E_DOCK_STATE_PRESS: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.18,
};
/// Dock dragged state layer: white at 22% alpha.
pub const M3E_DOCK_STATE_DRAG: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.22,
};
/// Primary dock ink: the control card's 92% on-surface `#EBEBEB`.
pub const M3E_DOCK_ON_SURFACE: Color = M3E_CONTROL_ON_SURFACE;
/// Muted dock ink and search placeholder: the control card's 62% `#9E9E9E`.
pub const M3E_DOCK_MUTED: Color = M3E_CONTROL_ON_SURFACE_MUTED;
/// Disabled dock ink: the control card's 38% `#616161`.
pub const M3E_DOCK_DISABLED: Color = M3E_CONTROL_ON_SURFACE_DISABLED;
/// Width of the accent underline under the foreground app: 16 pt.
pub const M3E_DOCK_UNDERLINE_W: f32 = 16.0;
/// Height of the accent underline under the foreground app: 3 pt.
pub const M3E_DOCK_UNDERLINE_H: f32 = 3.0;
/// Bottom inset of the accent underline inside the 52 pt slot: 7 pt.
pub const M3E_DOCK_UNDERLINE_INSET: f32 = 7.0;
/// Corner radius of the accent underline: fully round.
pub const M3E_DOCK_UNDERLINE_RADIUS: f32 = M3E_DOCK_UNDERLINE_H / 2.0;
/// Red notification dot on the Material bell: the semantic alert red.
pub const M3E_DOCK_BADGE: Color = ACCENT_RED;
/// Diameter of the red notification dot: 8 pt.
pub const M3E_DOCK_BADGE_SIZE: f32 = 8.0;
/// Inset of the red notification dot from the bell target's top-right: 6 pt.
pub const M3E_DOCK_BADGE_INSET: f32 = 6.0;
/// Material dock clock ink: 15 pt semibold sans over the 11 pt date.
pub const M3E_DOCK_CLOCK_TEXT: TextStyle = TextStyle::new(15.0, 600.0).lh(18.0);
/// Material dock date ink: 11 pt medium sans with a letter-spaced caps line.
pub const M3E_DOCK_DATE_TEXT: TextStyle = TextStyle::new(11.0, 500.0).lh(14.0).tracking(0.4);
/// Material dock search placeholder: label-large 14 / 20 medium.
pub const M3E_DOCK_SEARCH_TEXT: TextStyle = M3E_LABEL_LARGE;

// Panel and component geometry. Panels are 360 wide, padded 16 and separated
// by 12; rows are 48, fields 48 and control tiles 160 x 56.

/// The width shared by every Material panel.
pub const M3E_PANEL_WIDTH: f32 = 360.0;
/// Panel content padding.
pub const M3E_PANEL_PADDING: f32 = 16.0;
/// Gap between two panel sections.
pub const M3E_PANEL_GAP: f32 = 12.0;
/// The panel title line.
pub const M3E_TITLE_LINE: f32 = 24.0;
/// The gap between a panel title and its subtitle.
pub const M3E_HEADER_GAP: f32 = 4.0;
/// The panel subtitle line.
pub const M3E_SUBTITLE_LINE: f32 = 16.0;
/// The panel header: title line, gap and subtitle line.
pub const M3E_HEADER_HEIGHT: f32 = M3E_TITLE_LINE + M3E_HEADER_GAP + M3E_SUBTITLE_LINE;
/// A section label's height.
pub const M3E_SECTION_HEIGHT: f32 = 20.0;
/// Space between a section (or card) title and its content.
pub const M3E_TITLE_GAP: f32 = 8.0;
/// A list row's height.
pub const M3E_ROW_HEIGHT: f32 = 48.0;
/// A list row's corner radius.
pub const M3E_ROW_RADIUS: f32 = M3E_SHAPE_MD;
/// Space between two 48 pt rows in a dense list or menu.
pub const M3E_ROW_GAP: f32 = 4.0;
/// The notification row height.
pub const M3E_NOTIFICATION_ROW: f32 = 64.0;
/// Space between two 64 pt notification rows.
pub const M3E_NOTIFICATION_GAP: f32 = 8.0;
/// A Start grid cell.
pub const M3E_GRID_CELL: f32 = 76.0;
/// The Start grid cell art.
pub const M3E_GRID_ICON: f32 = 32.0;
/// The gap between grid columns.
pub const M3E_GRID_GAP: f32 = 8.0;
/// A control tile's height: the parity 64 DIP feature tile.
pub const M3E_CONTROL_TILE_H: f32 = 64.0;
/// A control tile's inner padding.
pub const M3E_CONTROL_TILE_PAD: f32 = 12.0;
/// A slider row's height.
pub const M3E_SLIDER_ROW: f32 = 48.0;
/// The slider track height.
pub const M3E_SLIDER_TRACK: f32 = 4.0;
/// The slider handle diameter.
pub const M3E_SLIDER_HANDLE: f32 = 20.0;
/// The gap between the slider track and its value label.
pub const M3E_SLIDER_GAP: f32 = 8.0;
/// The Material quick-settings status strip height: the 48 pt battery row.
pub const M3E_QS_STATUS_STRIP_H: f32 = M3E_BATTERY_ROW;
/// The Material status strip corner radius; zero keeps the flat flush row.
pub const M3E_QS_STATUS_STRIP_RADIUS: f32 = 0.0;
/// The Material status strip horizontal padding; zero stays flush.
pub const M3E_QS_STATUS_STRIP_PADDING: f32 = 0.0;
/// Gap between the Material Ethernet and battery readouts.
pub const M3E_QS_STATUS_GAP: f32 = M3E_TITLE_GAP;
/// Gap between a Material status readout glyph and its text column.
pub const M3E_QS_STATUS_ICON_GAP: f32 = M3E_TITLE_GAP;
/// Glyph size in the Material status strip; 20 pt leaves both readouts room.
pub const M3E_QS_STATUS_GLYPH: f32 = 20.0;
/// Material status strip caption type.
pub const M3E_QS_STATUS_LABEL_TEXT: TextStyle = TextStyle::new(11.0, 500.0).lh(14.0).tracking(0.5);
/// Material status strip value type; 12 pt fits the two-cell row beside the gear.
pub const M3E_QS_STATUS_VALUE_TEXT: TextStyle = TextStyle::new(12.0, 500.0).lh(16.0);
/// The battery row's height.
pub const M3E_BATTERY_ROW: f32 = 48.0;
/// The control centre's power footer row.
pub const M3E_POWER_ROW: f32 = 48.0;
/// The calendar's week strip height.
pub const M3E_WEEK_ROW: f32 = 48.0;
/// The calendar's day-number block.
pub const M3E_DAY_NUMBER: f32 = 40.0;
/// The calendar's event row height.
pub const M3E_EVENT_ROW: f32 = 48.0;
/// A menu's width.
pub const M3E_MENU_WIDTH: f32 = 200.0;
/// A menu's inner padding.
pub const M3E_MENU_PADDING: f32 = 8.0;
/// A menu item's height.
pub const M3E_MENU_ITEM_H: f32 = 48.0;
/// A menu's title line.
pub const M3E_MENU_TITLE: f32 = 20.0;
/// The gap between a menu title and its items.
pub const M3E_MENU_TITLE_GAP: f32 = 8.0;
/// A menu item's corner radius: M3 extra-small.
pub const M3E_MENU_RADIUS: f32 = 4.0;
/// The keyboard focus ring width.
pub const M3E_FOCUS_RING: f32 = 3.0;
/// The tallest panel a Material island can open above its plate at the 540 pt
/// minimum overlay: the overlay window minus the reserved island strip and the
/// anchor margin (472).
pub const M3E_PANEL_ROOM: f32 = BAR_ISLAND_WINDOW_HEIGHT - M3E_ISLAND_RESERVE - BAR_ISLAND_MARGIN;
/// The tallest Material panel room at the adaptive overlay maximum: 676 pt.
///
/// Computed as [`BAR_ISLAND_WINDOW_HEIGHT_MAX`] minus
/// [`M3E_ISLAND_RESERVE`] and [`BAR_ISLAND_MARGIN`]:
/// 744 - 60 - 8 = 676.
pub const M3E_PANEL_ROOM_MAX: f32 =
    BAR_ISLAND_WINDOW_HEIGHT_MAX - M3E_ISLAND_RESERVE - BAR_ISLAND_MARGIN;

/// The full-panel Material Start width: 560 pt.
pub const M3E_START_WIDTH: f32 = 560.0;
/// Start grid columns for the full-panel Material layout.
pub const M3E_START_GRID_COLUMNS: usize = 6;
/// Width of one Material Start grid cell: (528 - 40) / 6 = 81.33 pt.
pub const M3E_START_GRID_COL_WIDTH: f32 = (M3E_START_WIDTH
    - M3E_PANEL_PADDING * 2.0
    - M3E_GRID_GAP * (M3E_START_GRID_COLUMNS as f32 - 1.0))
    / M3E_START_GRID_COLUMNS as f32;
/// Recommended app columns in the Material Start panel.
pub const M3E_RECENT_COLUMNS: usize = 2;
/// Most recent-app rows the Material Start panel shows.
pub const M3E_RECENT_ROWS_MAX: usize = 3;
/// Material Start footer row height: 48 pt.
pub const M3E_FOOTER_HEIGHT: f32 = 48.0;
/// The Start footer's gear/power hit target: 40 pt.
pub const M3E_FOOTER_TARGET: f32 = 40.0;
/// The All apps Back target: 40 pt square.
pub const M3E_BACK_TARGET: f32 = 40.0;
/// Start footer avatar diameter: 28 pt.
pub const M3E_AVATAR: f32 = 28.0;
/// "New" chip height: 24 pt.
pub const M3E_CHIP_HEIGHT: f32 = 24.0;
/// "New" chip corner radius: 8 pt.
pub const M3E_CHIP_RADIUS: f32 = 8.0;
/// "New" chip horizontal padding: 8 pt.
pub const M3E_CHIP_PAD: f32 = 8.0;
/// Material Start's maximum height at the adaptive overlay maximum: 672 pt.
pub const M3E_START_MAX_HEIGHT: f32 = M3E_PANEL_ROOM_MAX;
/// Largest height of the Material Search panel: the 672 pt room maximum.
pub const M3E_SEARCH_MAX_HEIGHT: f32 = M3E_PANEL_ROOM_MAX;
/// Height of the Material Start panel at its floor: chrome plus one row.
pub const M3E_START_MIN_HEIGHT: f32 = M3E_PANEL_PADDING * 2.0
    + M3E_HEADER_HEIGHT
    + M3E_PANEL_GAP * 3.0
    + M3E_FIELD_HEIGHT
    + M3E_FOOTER_HEIGHT
    + M3E_ROW_HEIGHT;
/// Quick-settings tile columns in Material: the parity two-column grid.
pub const M3E_QS_COLUMNS: usize = QUICK_TILE_COLUMNS;
/// Gap between Material quick-settings tiles: 12 pt.
pub const M3E_QS_TILE_GAP: f32 = 12.0;
/// Material quick-settings tile glyph size: 20 pt.
pub const M3E_QS_TILE_ICON: f32 = 20.0;
/// Material quick-settings media card height: 64 pt.
pub const M3E_QS_MEDIA_H: f32 = 64.0;
/// Material media card artwork size: 40 pt.
pub const M3E_QS_MEDIA_ART: f32 = 40.0;
/// Material media card artwork corner radius: 8 pt.
pub const M3E_QS_MEDIA_ART_R: f32 = 8.0;
/// Material media card control target: 40 pt.
pub const M3E_QS_MEDIA_TARGET: f32 = 40.0;
/// Material media card progress line height: 4 pt.
pub const M3E_QS_MEDIA_PROGRESS: f32 = 4.0;
/// Material quick-settings battery/gear row height: 48 pt.
pub const M3E_QS_BATTERY_H: f32 = 48.0;
/// Gap between the Material quick-settings slider label line and drag track: 4 pt.
pub const M3E_QS_SLIDER_GAP: f32 = 4.0;
/// Material calendar month-header height: 24 pt.
pub const M3E_CAL_HEADER: f32 = 24.0;
/// Material calendar weekday strip height: 16 pt.
pub const M3E_CAL_WEEKDAY: f32 = 16.0;
/// Week rows in a Material month calendar grid.
pub const M3E_CAL_WEEKS: usize = 6;
/// One Material calendar day cell height: 28 pt.
pub const M3E_CAL_CELL_H: f32 = 28.0;
/// The Material calendar's today disc diameter: 24 pt.
pub const M3E_CAL_TODAY: f32 = 24.0;
/// Material calendar previous/next navigation target: 28 pt.
pub const M3E_CAL_NAV: f32 = 28.0;
/// Material calendar event line height: 36 pt.
pub const M3E_CAL_EVENT: f32 = 36.0;
/// The Material centre Clear-all button height: 40 pt.
pub const M3E_CLEAR_ALL_H: f32 = 40.0;
/// Material panel vertical travel: 8 pt.
pub const M3E_PANEL_TRAVEL: f32 = 8.0;

// Panel heights. Every height is a const sum of the parts above, so a row or
// padding change moves the panel instead of silently overflowing the overlay.

/// The Start panel: header, field, two labelled grids and the All-apps row.
pub const M3E_START_PANEL_HEIGHT: f32 = M3E_PANEL_PADDING * 2.0
    + M3E_HEADER_HEIGHT
    + M3E_PANEL_GAP
    + M3E_FIELD_HEIGHT
    + M3E_PANEL_GAP
    + M3E_SECTION_HEIGHT
    + M3E_TITLE_GAP
    + M3E_GRID_CELL
    + M3E_PANEL_GAP
    + M3E_SECTION_HEIGHT
    + M3E_TITLE_GAP
    + M3E_GRID_CELL
    + M3E_PANEL_GAP
    + M3E_ROW_HEIGHT;

/// The Search panel: header, field and three result rows.
pub const M3E_SEARCH_PANEL_HEIGHT: f32 = M3E_PANEL_PADDING * 2.0
    + M3E_HEADER_HEIGHT
    + M3E_PANEL_GAP
    + M3E_FIELD_HEIGHT
    + M3E_PANEL_GAP
    + M3E_ROW_HEIGHT * 3.0
    + M3E_ROW_GAP * 2.0;

/// The notification panel: header and four 64 pt rows.
pub const M3E_NOTIFICATIONS_PANEL_HEIGHT: f32 = M3E_PANEL_PADDING * 2.0
    + M3E_HEADER_HEIGHT
    + M3E_PANEL_GAP
    + M3E_NOTIFICATION_ROW * 4.0
    + M3E_NOTIFICATION_GAP * 3.0;

/// The tallest a content-driven notification panel may paint.
pub const M3E_NOTIFICATIONS_MAX_HEIGHT: f32 = 420.0;

/// The calendar panel: header, week strip, day number and one event row.
pub const M3E_CALENDAR_PANEL_HEIGHT: f32 = M3E_PANEL_PADDING * 2.0
    + M3E_HEADER_HEIGHT
    + M3E_PANEL_GAP
    + M3E_WEEK_ROW
    + M3E_PANEL_GAP
    + M3E_DAY_NUMBER
    + M3E_PANEL_GAP
    + M3E_EVENT_ROW;

/// The overflow panel: header and four visible rows.
pub const M3E_OVERFLOW_PANEL_HEIGHT: f32 = M3E_PANEL_PADDING * 2.0
    + M3E_HEADER_HEIGHT
    + M3E_PANEL_GAP
    + M3E_ROW_HEIGHT * 4.0
    + M3E_ROW_GAP * 3.0;

/// The tallest an overflow panel paints: four 48 pt rows plus the footer room.
pub const M3E_OVERFLOW_MAX_HEIGHT: f32 = 292.0;

/// The jump menu: title and three items.
pub const M3E_JUMP_MENU_HEIGHT: f32 = M3E_MENU_PADDING * 2.0
    + M3E_MENU_TITLE
    + M3E_MENU_TITLE_GAP
    + M3E_MENU_ITEM_H * 3.0
    + M3E_ROW_GAP * 2.0;

/// The bar context menu: two items.
pub const M3E_BAR_MENU_HEIGHT: f32 = M3E_MENU_PADDING * 2.0 + M3E_MENU_ITEM_H * 2.0 + M3E_ROW_GAP;

/// The Material quick settings natural height: padding, the 2x3 parity grid,
/// media card, two sliders, battery/gear row and four gaps:
/// 32 + 216 + 64 + 96 + 48 + 48 = 504 pt. It clamps to the runtime room.
pub const M3E_QS_HEIGHT: f32 = M3E_PANEL_PADDING * 2.0
    + QUICK_TILE_ROWS as f32 * M3E_CONTROL_TILE_H
    + (QUICK_TILE_ROWS as f32 - 1.0) * M3E_QS_TILE_GAP
    + M3E_QS_MEDIA_H
    + M3E_SLIDER_ROW * 2.0
    + M3E_QS_BATTERY_H
    + M3E_PANEL_GAP * 4.0;

// ---------------------------------------------------------------------------
// Material control card (round 16 smooth quick settings)
// ---------------------------------------------------------------------------

/// Floating Material control card width: 360 pt.
pub const M3E_CONTROL_WIDTH: f32 = 360.0;
/// Authored maximum height of the floating Material control card: 420 pt.
pub const M3E_CONTROL_MAX_HEIGHT: f32 = 420.0;
/// Floating Material control card corner radius: 28 pt.
pub const M3E_CONTROL_RADIUS: f32 = 28.0;
/// Gap between the card and the tray island it floats above: 12 pt.
pub const M3E_CONTROL_FLOAT_MARGIN: f32 = 12.0;
/// Inner content padding of the Material control card: 14 pt.
pub const M3E_CONTROL_PADDING: f32 = 14.0;
/// Gap between control-card blocks and inside each block: 10 pt.
pub const M3E_CONTROL_GAP: f32 = 10.0;
/// Hairline rim width around the Material control card: 1 pt.
pub const M3E_CONTROL_RIM_WIDTH: f32 = 1.0;
/// Material surface base under the control ladder: measured page `#060606`.
pub const M3E_CONTROL_SURFACE: Color = Color {
    r: 0.001_821_2,
    g: 0.001_821_2,
    b: 0.001_821_2,
    a: 1.0,
};
/// Glass card fill: surface-low lifted 4% toward white at 88% alpha.
pub const M3E_CONTROL_GLASS: Color = Color {
    r: 0.005_181_5,
    g: 0.005_181_5,
    b: 0.005_181_5,
    a: 0.88,
};
/// Tonal container for pills and rest tiles: surface lifted 7% toward white.
pub const M3E_CONTROL_CONTAINER: Color = Color {
    r: 0.008_568_1,
    g: 0.008_568_1,
    b: 0.008_568_1,
    a: 1.0,
};
/// Active connectivity pill and raised tone: surface lifted 11% toward white.
pub const M3E_CONTROL_CONTAINER_HIGH: Color = Color {
    r: 0.015_208_5,
    g: 0.015_208_5,
    b: 0.015_208_5,
    a: 1.0,
};
/// Circular icon-chip tonal fill: surface lifted 15% toward white.
pub const M3E_CONTROL_CHIP: Color = Color {
    r: 0.024_157_6,
    g: 0.024_157_6,
    b: 0.024_157_6,
    a: 1.0,
};
/// Hairline rim around the glass card: white at 10% alpha.
pub const M3E_CONTROL_RIM: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.10,
};
/// Secondary hairline inside the card: white at 8% alpha.
pub const M3E_CONTROL_HAIRLINE: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.08,
};
/// Primary card text: 92% on-surface `#EBEBEB`.
pub const M3E_CONTROL_ON_SURFACE: Color = Color {
    r: 0.830_769_9,
    g: 0.830_769_9,
    b: 0.830_769_9,
    a: 1.0,
};
/// Muted card text and subtitles: 62% on-surface `#9E9E9E`.
pub const M3E_CONTROL_ON_SURFACE_MUTED: Color = Color {
    r: 0.341_914_4,
    g: 0.341_914_4,
    b: 0.341_914_4,
    a: 1.0,
};
/// Disabled card ink and glyphs: 38% on-surface `#616161`.
pub const M3E_CONTROL_ON_SURFACE_DISABLED: Color = Color {
    r: 0.119_538_4,
    g: 0.119_538_4,
    b: 0.119_538_4,
    a: 1.0,
};
/// Unfilled slider track: on-surface at 12% alpha.
pub const M3E_CONTROL_TRACK: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.12,
};
/// Soft shadow under the floating control card: black 35%, 8 pt down, 24 pt blur.
pub const M3E_CONTROL_SHADOW: Shadow = Shadow {
    x: 0.0,
    y: 8.0,
    blur: 24.0,
    spread: 0.0,
    inset: false,
    color: Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.35,
    },
};
/// Connectivity pill height: 56 pt.
pub const M3E_CONTROL_PILL_H: f32 = 56.0;
/// Connectivity pill corner radius: 18 pt.
pub const M3E_CONTROL_PILL_RADIUS: f32 = 18.0;
/// Connectivity pill grid and inner gap: 10 pt.
pub const M3E_CONTROL_PILL_GAP: f32 = 10.0;
/// Horizontal padding inside a connectivity pill: 10 pt.
pub const M3E_CONTROL_PILL_PAD: f32 = 10.0;
/// Connectivity pill circular icon chip diameter: 34 pt.
pub const M3E_CONTROL_ICON_CHIP: f32 = 34.0;
/// Glyph size inside the pill icon chip: 20 pt.
pub const M3E_CONTROL_CHIP_GLYPH: f32 = 20.0;
/// Trailing detail chevron inside a pill: 14 pt.
pub const M3E_CONTROL_CHEVRON: f32 = 14.0;
/// Pill title: 14 / 18 semibold.
pub const M3E_CONTROL_TITLE_TEXT: TextStyle = TextStyle::new(14.0, 600.0).lh(18.0);
/// Pill subtitle: 12 / 16 muted.
pub const M3E_CONTROL_SUBTITLE_TEXT: TextStyle = TextStyle::new(12.0, 500.0).lh(16.0);
/// Slider pill height: 44 pt.
pub const M3E_CONTROL_SLIDER_H: f32 = 44.0;
/// Slider pill corner radius: 22 pt.
pub const M3E_CONTROL_SLIDER_RADIUS: f32 = 22.0;
/// Horizontal padding inside a slider pill: 12 pt.
pub const M3E_CONTROL_SLIDER_PAD: f32 = 12.0;
/// Gap between the embedded slider glyph and the track: 12 pt.
pub const M3E_CONTROL_SLIDER_GAP: f32 = 12.0;
/// Embedded slider glyph size: 20 pt.
pub const M3E_CONTROL_SLIDER_GLYPH: f32 = 20.0;
/// Slider pill track height: 4 pt.
pub const M3E_CONTROL_SLIDER_TRACK_H: f32 = 4.0;
/// Slider pill thumb diameter: 20 pt.
pub const M3E_CONTROL_SLIDER_HANDLE: f32 = 20.0;

// Material Smooth panel glass (round 18 fast-follow). Additive aliases of the
// control card glass values plus the Smooth rim, shadow and saturation picks.
/// Smooth panel glass: the control card's `#101010` at 88%.
pub const M3E_PANEL_GLASS: Color = M3E_CONTROL_GLASS;
/// Dense Smooth panel glass fallback when host blur is unavailable:
/// `#101010` at 94%.
pub const M3E_PANEL_GLASS_FALLBACK: Color = Color {
    r: 0.005_181_5,
    g: 0.005_181_5,
    b: 0.005_181_5,
    a: 0.94,
};
/// Top of the Smooth vertical glass tint gradient: `#202020` at 86%.
pub const M3E_PANEL_GLASS_TOP: Color = Color {
    r: 0.014_443_8,
    g: 0.014_443_8,
    b: 0.014_443_8,
    a: 0.86,
};
/// Bottom of the Smooth vertical glass tint gradient: `#101010` at 88%.
pub const M3E_PANEL_GLASS_BOTTOM: Color = Color {
    r: 0.005_181_5,
    g: 0.005_181_5,
    b: 0.005_181_5,
    a: 0.88,
};
/// Smooth glass rim at the top edge: white at 16%.
pub const M3E_PANEL_GLASS_RIM_TOP: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.16,
};
/// Smooth glass rim at the bottom edge: white at 4.8%.
pub const M3E_PANEL_GLASS_RIM_BOTTOM: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.048,
};
/// Smooth glass rim width: 1 pt.
pub const M3E_PANEL_GLASS_RIM_WIDTH: f32 = 1.0;
/// Smooth glass top sheen: white at 8%, fading to clear.
pub const M3E_PANEL_GLASS_SHEEN: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.08,
};
/// Smooth glass backdrop saturation multiplier: 1.55.
pub const M3E_PANEL_GLASS_SATURATION: f32 = 1.55;
/// Smooth glass material tint blend opacity.
pub const M3E_PANEL_GLASS_TINT_OPACITY: f32 = 0.10;
/// Smooth glass material luminosity opacity.
pub const M3E_PANEL_GLASS_LUMINOSITY: f32 = 0.80;
/// Smooth glass soft shadow: black at 62% with a 34 pt blur.
pub const M3E_PANEL_GLASS_SHADOW_SOFT: Shadow = Shadow {
    x: 0.0,
    y: 12.0,
    blur: 34.0,
    spread: 0.0,
    inset: false,
    color: Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.62,
    },
};
/// Smooth glass tight shadow: black at 30% with an 8 pt blur.
pub const M3E_PANEL_GLASS_SHADOW_TIGHT: Shadow = Shadow {
    x: 0.0,
    y: 2.0,
    blur: 8.0,
    spread: 0.0,
    inset: false,
    color: Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.30,
    },
};
/// Smooth panel corner radius: 28 pt.
pub const M3E_PANEL_GLASS_RADIUS: f32 = M3E_SHAPE_XL;
/// Square tile height: 72 pt.
pub const M3E_CONTROL_TILE_SIZE: f32 = 72.0;
/// Square tile corner radius: 18 pt.
pub const M3E_CONTROL_TILE_RADIUS: f32 = 18.0;
/// Gap between tonal tiles: 10 pt.
pub const M3E_CONTROL_TILE_GAP: f32 = 10.0;
/// Centered tile glyph chip diameter: 34 pt.
pub const M3E_CONTROL_TILE_CHIP: f32 = 34.0;
/// Glyph size inside a tile chip: 20 pt.
pub const M3E_CONTROL_TILE_GLYPH: f32 = 20.0;
/// Tonal tile label under its chip: 11.5 / 14 medium.
pub const M3E_CONTROL_TILE_LABEL_TEXT: TextStyle = TextStyle::new(11.5, 500.0).lh(14.0);
/// Tonal tile grid columns: four.
pub const M3E_CONTROL_TILE_COLUMNS: usize = 4;
/// Tonal tile grid rows: two.
pub const M3E_CONTROL_TILE_ROWS: usize = 2;
/// Media pill height when something is playing: 56 pt.
pub const M3E_CONTROL_MEDIA_H: f32 = 56.0;
/// Media cover chip size: 34 pt.
pub const M3E_CONTROL_MEDIA_ART: f32 = 34.0;
/// Media cover chip corner radius: 10 pt.
pub const M3E_CONTROL_MEDIA_ART_R: f32 = 10.0;
/// Media transport button size: 32 pt.
pub const M3E_CONTROL_MEDIA_ACTION: f32 = 32.0;
/// Media transport glyph size: 18 pt.
pub const M3E_CONTROL_MEDIA_GLYPH: f32 = 18.0;
/// Footer row height: 28 pt.
pub const M3E_CONTROL_FOOTER_H: f32 = 28.0;
/// Footer ghost icon button size: 28 pt.
pub const M3E_CONTROL_FOOTER_TARGET: f32 = 28.0;
/// Footer ghost glyph size: 16 pt.
pub const M3E_CONTROL_FOOTER_GLYPH: f32 = 16.0;
/// Footer battery glyph box: 18 pt.
pub const M3E_CONTROL_BATTERY_GLYPH: f32 = 18.0;
/// Gap between the footer ghost buttons: 4 pt.
pub const M3E_CONTROL_FOOTER_GAP: f32 = 4.0;
/// Footer battery text: 11.5 / 16 medium.
pub const M3E_CONTROL_FOOTER_TEXT: TextStyle = TextStyle::new(11.5, 500.0).lh(16.0);

/// The six-week Material calendar block: header, weekday, weeks, events and
/// the 8 pt title gap: 24 + 16 + 6 * 28 + 36 + 8 = 252 pt.
pub const M3E_CAL_BLOCK_HEIGHT: f32 = M3E_CAL_HEADER
    + M3E_CAL_WEEKDAY
    + M3E_CAL_WEEKS as f32 * M3E_CAL_CELL_H
    + M3E_CAL_EVENT
    + M3E_TITLE_GAP;

/// The Material notification centre's fixed base: padding, calendar block,
/// section, two 8 pt gaps and the Clear-all button:
/// 32 + 252 + 12 + 20 + 8 + 8 + 40 = 372 pt.
pub const M3E_CENTRE_FIXED_HEIGHT: f32 = M3E_PANEL_PADDING * 2.0
    + M3E_CAL_BLOCK_HEIGHT
    + M3E_PANEL_GAP
    + M3E_SECTION_HEIGHT
    + M3E_TITLE_GAP * 2.0
    + M3E_CLEAR_ALL_H;

/// M3E label-large: 14 / 20, 0.1 tracking, medium.
pub const M3E_LABEL_LARGE: TextStyle = TextStyle::new(14.0, 500.0).lh(20.0).tracking(0.1);
/// M3E label-medium: 12 / 16, 0.5 tracking, medium.
pub const M3E_LABEL_MEDIUM: TextStyle = TextStyle::new(12.0, 500.0).lh(16.0).tracking(0.5);
/// Material 3 label-small type for dense row meta lines (11 sp, 500, 0.5 tracking).
pub const M3E_LABEL_SMALL: TextStyle = TextStyle::new(11.0, 500.0).lh(16.0).tracking(0.5);
/// M3E label-medium with zero tracking for a 76 pt Start grid label.
pub const M3E_GRID_LABEL: TextStyle = TextStyle::new(12.0, 500.0).lh(16.0);
/// M3E title-medium: 16 / 24, 0.15 tracking, medium.
pub const M3E_TITLE_MEDIUM: TextStyle = TextStyle::new(16.0, 500.0).lh(24.0).tracking(0.15);
/// M3E body-large: 16 / 24, 0.5 tracking, regular.
pub const M3E_BODY_LARGE: TextStyle = TextStyle::new(16.0, 400.0).lh(24.0).tracking(0.5);
/// M3E headline-small: 24 / 32, regular.
pub const M3E_HEADLINE_SMALL: TextStyle = TextStyle::new(24.0, 400.0).lh(32.0);

/// Material 3 Expressive spatial spring, fast: 1400 stiffness at 0.9 damping
/// (response 0.168 s, bounce 0.10). Indicator appear and move.
pub const M3E_SPATIAL_FAST: Spring = Spring::new(0.168, 0.10);
/// Material 3 Expressive spatial spring, default: 700 stiffness at 0.9 damping
/// (response 0.238 s, bounce 0.10). Panel offset and the auto-hide slide.
pub const M3E_SPATIAL_DEFAULT: Spring = Spring::new(0.238, 0.10);
/// Material 3 Expressive effects spring: 3800 stiffness, critically damped
/// (response 0.102 s, bounce 0). Hover, focus, dot and press.
pub const M3E_EFFECTS_FAST: Spring = Spring::new(0.102, 0.0);

/// Material app-slot hover layer fade: 130 ms standard ease-out tween.
///
/// The hover layer is a persistent element whose opacity tweens on this curve,
/// so entering, moving and leaving a slot never pop in, overshoot or jump.
pub const M3E_HOVER_LAYER_FADE: Curve = Curve::tween(0.13, Easing::cubic(0.2, 0.0, 0.0, 1.0));

/// M3E emphasised decelerate for a panel: 250 ms.
pub const M3E_PANEL_ENTER: Curve = Curve::tween(0.25, Easing::cubic(0.05, 0.7, 0.1, 1.0));
/// M3E emphasised accelerate for a panel: 180 ms.
pub const M3E_PANEL_EXIT: Curve = Curve::tween(0.18, Easing::cubic(0.3, 0.0, 0.8, 0.15));
/// M3E emphasised decelerate for a menu: 150 ms.
pub const M3E_MENU_ENTER: Curve = Curve::tween(0.15, Easing::cubic(0.05, 0.7, 0.1, 1.0));
/// M3E emphasised accelerate for a menu: 100 ms.
pub const M3E_MENU_EXIT: Curve = Curve::tween(0.10, Easing::cubic(0.3, 0.0, 0.8, 0.15));

// ---------------------------------------------------------------------------
// Device pages (Wi-Fi / Bluetooth)
// ---------------------------------------------------------------------------

/// Device page header height from the functional-round spec: 44 pt.
pub const DEVICE_HEADER: f32 = 44.0;
/// Device page network/device row height from the spec: 48 pt.
pub const DEVICE_ROW: f32 = 48.0;
/// Device page back/action hit target: 36 pt, above the 32 pt floor.
pub const DEVICE_TARGET: f32 = 36.0;
/// Device page back chevron glyph: 18 pt.
pub const DEVICE_BACK_GLYPH: f32 = 18.0;
/// Device page leading network glyph: 18 pt.
pub const DEVICE_GLYPH: f32 = 18.0;
/// Device page lock glyph: 14 pt.
pub const DEVICE_LOCK_GLYPH: f32 = 14.0;
/// Device page connected/status glyph: 20 pt.
pub const DEVICE_STATUS_GLYPH: f32 = 20.0;
/// Gap between Wi-Fi network rows: 4 pt.
pub const DEVICE_LIST_GAP: f32 = 4.0;
/// Device page connected card height: 56 pt.
pub const DEVICE_CARD_H: f32 = 56.0;
/// Device page action button height: 32 pt.
pub const DEVICE_BUTTON_H: f32 = 32.0;
/// Device page radio toggle track width: 44 pt.
pub const DEVICE_TOGGLE_W: f32 = 44.0;
/// Device page radio toggle track height: 26 pt.
pub const DEVICE_TOGGLE_H: f32 = 26.0;
/// Device page radio toggle knob diameter: 22 pt.
pub const DEVICE_TOGGLE_KNOB: f32 = 22.0;
/// Device page empty/loading/unavailable block height: 64 pt.
pub const DEVICE_EMPTY_H: f32 = 64.0;
/// Device page notice/error line height: 28 pt.
pub const DEVICE_NOTICE_H: f32 = 28.0;
/// Compact horizontal padding inside detail-row action buttons: 8 pt.
pub const DEVICE_ROW_BUTTON_PADDING: f32 = 8.0;
/// Inner gap between detail-row glyph, title, note, bars and actions: 4 pt.
pub const DEVICE_ROW_INNER_GAP: f32 = 4.0;
/// Wi-Fi signal bar width: 3 pt.
pub const DEVICE_SIGNAL_BAR_WIDTH: f32 = 3.0;
/// Gap between Wi-Fi signal bars: 2 pt.
pub const DEVICE_SIGNAL_BAR_GAP: f32 = 2.0;
/// Tallest Wi-Fi signal bar: 12 pt; shorter bars step down on the 4 pt grid.
pub const DEVICE_SIGNAL_BAR_HEIGHT: f32 = 12.0;
/// Wi-Fi signal bar corner radius: 1 pt.
pub const DEVICE_SIGNAL_BAR_RADIUS: f32 = 1.0;
/// Wi-Fi inline password checkbox size: 16 pt.
pub const DEVICE_CHECKBOX_SIZE: f32 = 16.0;
/// Wi-Fi inline password checkbox corner radius: 4 pt.
pub const DEVICE_CHECKBOX_RADIUS: f32 = 4.0;
/// Wi-Fi inline password checkbox check mark: 8 pt.
pub const DEVICE_CHECKBOX_MARK: f32 = 8.0;
/// Wi-Fi inline password checkbox check mark radius: 2 pt.
pub const DEVICE_CHECKBOX_MARK_RADIUS: f32 = 2.0;

// ---------------------------------------------------------------------------
// Tray overflow flyout (F5)
// ---------------------------------------------------------------------------

/// Tray-overflow icon strip: largest panel width, fitting eight 36 pt cells.
pub const TRAY_OVERFLOW_PANEL_WIDTH: f32 = 320.0;
/// One square tray-overflow icon cell: 36 pt (clears the 32 pt hit floor).
pub const TRAY_OVERFLOW_TARGET: f32 = 36.0;
/// Tray-overflow real icon glyph size: 24 pt.
pub const TRAY_OVERFLOW_GLYPH: f32 = 24.0;
/// One tray-overflow strip row height: 36 pt, square with the cell.
pub const TRAY_OVERFLOW_ROW: f32 = 36.0;
/// Most tray-overflow icons in one row before wrapping: eight.
pub const TRAY_OVERFLOW_COLUMNS: usize = 8;
/// Gap between tray-overflow icon cells: 4 pt.
pub const TRAY_OVERFLOW_GRID_GAP: f32 = 4.0;
/// Tray-overflow panel content padding on every side: 8 pt.
pub const TRAY_OVERFLOW_PADDING: f32 = 8.0;
/// Tray-overflow caption panel content width (empty/loading/unavailable): 132 pt.
pub const TRAY_OVERFLOW_CAPTION_WIDTH: f32 = 132.0;
/// Largest tray-overflow panel height before the strip scrolls: 220 pt.
pub const TRAY_OVERFLOW_MAX_HEIGHT: f32 = 220.0;
/// Fade height at the scroll edges of a clamped tray-overflow strip: 12 pt.
pub const TRAY_OVERFLOW_SCROLL_FADE: f32 = 12.0;
/// One tray-overflow caption or notice row height: 20 pt.
pub const TRAY_OVERFLOW_EMPTY_HEIGHT: f32 = 20.0;
/// Monogram plate edge inside a tray-overflow cell: 24 pt.
pub const TRAY_OVERFLOW_PLATE: f32 = 24.0;
/// Monogram plate corner radius: 6 pt.
pub const TRAY_OVERFLOW_PLATE_RADIUS: f32 = 6.0;
/// Tray-overflow monogram type: 10 / 600.
pub const TRAY_OVERFLOW_MONOGRAM_TEXT: TextStyle = TextStyle::new(10.0, 600.0);
/// Tray-overflow caption/notice type: 11 / 500.
pub const TRAY_OVERFLOW_BODY_TEXT: TextStyle = TextStyle::new(11.0, 500.0);

// ---------------------------------------------------------------------------
// Unified search results and action pane (F8)
// ---------------------------------------------------------------------------

/// Action-pane column width from the functional-round spec: 196 pt.
pub const SEARCH_ACTIONS_WIDTH: f32 = 196.0;
/// One result hit row height from the spec: 44 pt.
pub const SEARCH_RESULT_ROW: f32 = 44.0;
/// One section header height from the spec: 28 pt.
pub const SEARCH_SECTION_HEADER: f32 = 28.0;
/// One action row height from the spec: 36 pt.
pub const SEARCH_ACTION_ROW: f32 = 36.0;
/// Footer hint strip height from the spec: 32 pt.
pub const SEARCH_FOOTER: f32 = 32.0;
/// Panels narrower than this switch the action pane to a toggled pane.
pub const SEARCH_TOGGLE_WIDTH: f32 = 480.0;
/// Hairline divider width between results and the action pane.
pub const SEARCH_DIVIDER_WIDTH: f32 = 1.0;
/// Gap between the results column, divider and action pane.
pub const SEARCH_PANE_GAP: f32 = 12.0;
/// Gap between rows and section headers in the result list.
pub const SEARCH_ROW_GAP: f32 = 4.0;
/// Horizontal padding inside one result row and action row.
pub const SEARCH_ROW_PADDING: f32 = 8.0;
/// Gap between a search hit's icon and its title column.
pub const SEARCH_ICON_GAP: f32 = 8.0;
/// Gap between the kind label and the metadata line in the action pane.
pub const SEARCH_META_GAP: f32 = 2.0;
/// Disabled action-reason type: 11 / 14 at medium weight.
pub const SEARCH_ACTION_REASON_TEXT: TextStyle = TextStyle::new(11.0, 500.0).lh(14.0);
/// Gap between action rows.
pub const SEARCH_ACTION_GAP: f32 = 0.0;
/// Vertical padding of the action pane; the header and list fill the room.
pub const SEARCH_PANE_PADDING_Y: f32 = 0.0;
/// Leading glyph in a result hit row: 18 pt.
pub const SEARCH_HIT_ICON: f32 = 18.0;
/// Selected-hit artwork in the action pane: 28 pt.
pub const SEARCH_ACTION_ART: f32 = 28.0;
/// Action-row glyph size: 16 pt.
pub const SEARCH_ACTION_ICON: f32 = 16.0;
/// Gap between footer hint groups.
pub const SEARCH_HINT_GAP: f32 = 12.0;
/// Gap inside one footer hint key/label pair.
pub const SEARCH_HINT_PAIR_GAP: f32 = 4.0;
/// Loading/empty/unavailable block minimum height: 96 pt.
pub const SEARCH_EMPTY_HEIGHT: f32 = 96.0;
/// Action-pane header block height (artwork plus title, kind and meta): 52 pt.
pub const SEARCH_ACTION_HEADER: f32 = 52.0;
/// Notice line height inside the search surface: 28 pt.
pub const SEARCH_NOTICE_ROW: f32 = 28.0;
/// Width of the shared uninstall confirmation dialog in points.
pub const SEARCH_CONFIRM_WIDTH: f32 = 320.0;
/// Inner padding of the uninstall confirmation dialog in points.
pub const SEARCH_CONFIRM_PADDING: f32 = 16.0;
/// Gap between the confirmation dialog title, body copy and button row.
pub const SEARCH_CONFIRM_GAP: f32 = 12.0;
/// Black scrim wash behind the uninstall confirmation dialog, 45% alpha.
pub const SEARCH_CONFIRM_SCRIM: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 0.45,
};
/// Width of the dedicated HyperSearch overlay panel from D6: 720 pt.
pub const SEARCH_OVERLAY_WIDTH: f32 = 720.0;
/// Tallest HyperSearch overlay panel height from D6: 560 pt.
pub const SEARCH_OVERLAY_MAX_HEIGHT: f32 = 560.0;
/// Shortest HyperSearch overlay panel height from D6: 96 pt.
pub const SEARCH_OVERLAY_MIN_HEIGHT: f32 = 96.0;
/// Distance from the top of the display to the HyperSearch panel: 120 pt.
pub const SEARCH_OVERLAY_TOP: f32 = 120.0;
/// Gap between the HyperSearch input field and the results body: 8 pt.
pub const SEARCH_OVERLAY_FIELD_GAP: f32 = 8.0;
/// Height of the HyperSearch input field: 40 pt.
pub const SEARCH_OVERLAY_FIELD_HEIGHT: f32 = 40.0;
/// Corner radius of the HyperSearch input field: 10 pt.
pub const SEARCH_OVERLAY_FIELD_RADIUS: f32 = 10.0;
/// Horizontal inset inside the HyperSearch input field: 12 pt.
pub const SEARCH_OVERLAY_FIELD_PADDING: f32 = 12.0;
/// Magnifier glyph size inside the HyperSearch input field: 18 pt.
pub const SEARCH_OVERLAY_FIELD_ICON: f32 = 18.0;

/// Nthing state spring: 120 ms, no bounce.
pub const NOTHING_MOTION: Spring = Spring::new(0.12, 0.0);

/// Mix a fractional accent into a Nothing surface without ever tinting the body.
///
/// Nothing ignores the wallpaper tint; this helper exists only for the few
/// interactive washes that need a trace of the live accent.
#[must_use]
pub fn nothing_accent_wash(accent: Color) -> Color {
    mix(NOTHING_RAISED, accent, 0.10)
}

/// The lowest HSL saturation that still carries a usable hue.
///
/// Below this, a Windows or custom accent reads as grey; the skin falls back to
/// its bright default rather than letting the grey dull the fills.
pub const ACCENT_MIN_SATURATION: f32 = 0.15;

/// The bright accent a Material or Haze skin renders with.
///
/// A saturated `accent` only shifts the hue of `base`: the default's HSL
/// saturation and lightness are always kept, so a muted Windows accent or a
/// desaturated custom pick cannot flatten the skin into dark teal. A grey
/// accent has no usable hue and falls back to `base` itself. The deterministic
/// cyan default maps to `base` so the headless Haze scene renders the exact
/// reference teal.
#[must_use]
pub fn bright_accent(accent: Color, base: Color) -> Color {
    if accent == base || accent == ACCENT_CYAN {
        return base;
    }
    let (hue, saturation, _) = rgb_to_hsl(
        linear_to_srgb(accent.r),
        linear_to_srgb(accent.g),
        linear_to_srgb(accent.b),
    );
    if !saturation.is_finite() || saturation < ACCENT_MIN_SATURATION {
        return base;
    }
    let (_, base_saturation, base_lightness) = rgb_to_hsl(
        linear_to_srgb(base.r),
        linear_to_srgb(base.g),
        linear_to_srgb(base.b),
    );
    let (r, g, b) = hsl_to_rgb(hue, base_saturation, base_lightness);
    Color {
        r: srgb_to_linear(r),
        g: srgb_to_linear(g),
        b: srgb_to_linear(b),
        a: base.a,
    }
}

/// The WCAG relative luminance of a colour from its linear channels.
#[must_use]
pub const fn relative_luminance(color: Color) -> f32 {
    0.2126 * color.r + 0.7152 * color.g + 0.0722 * color.b
}

/// The WCAG contrast ratio between two colours.
#[must_use]
pub const fn contrast_ratio(a: Color, b: Color) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (high, low) = if la >= lb { (la, lb) } else { (lb, la) };
    (high + 0.05) / (low + 0.05)
}

/// The ink among `dark` and `light` that has the stronger contrast on `fill`.
///
/// Accent-filled controls use this so a custom accent that is lighter or darker
/// than the theme default keeps readable ink instead of a fixed on-accent role.
#[must_use]
pub const fn accent_ink(fill: Color, dark: Color, light: Color) -> Color {
    if contrast_ratio(fill, dark) >= contrast_ratio(fill, light) {
        dark
    } else {
        light
    }
}

/// Swap `template`'s hue for `accent`'s hue, keeping its saturation and lightness.
///
/// Material and Haze selected/on containers are measured tones of their default
/// accent. A custom accent keeps the tone's lightness and saturation so the
/// paired on-ink stays legible, while `default_accent` returns `template`
/// unchanged so default scenes stay byte-identical.
#[must_use]
pub fn accent_tone(accent: Color, default_accent: Color, template: Color) -> Color {
    if accent == default_accent {
        return template;
    }
    let (hue, saturation, _) = rgb_to_hsl(
        linear_to_srgb(accent.r),
        linear_to_srgb(accent.g),
        linear_to_srgb(accent.b),
    );
    if !saturation.is_finite() || saturation <= 0.0 {
        return template;
    }
    let (_, template_saturation, template_lightness) = rgb_to_hsl(
        linear_to_srgb(template.r),
        linear_to_srgb(template.g),
        linear_to_srgb(template.b),
    );
    let (r, g, b) = hsl_to_rgb(hue, template_saturation, template_lightness);
    Color {
        r: srgb_to_linear(r),
        g: srgb_to_linear(g),
        b: srgb_to_linear(b),
        a: template.a,
    }
}

/// Convert one linear sRGB channel to its gamma-encoded sRGB value.
fn linear_to_srgb(channel: f32) -> f32 {
    if channel <= 0.003_130_8 {
        12.92 * channel
    } else {
        1.055 * channel.powf(1.0 / 2.4) - 0.055
    }
}

/// Convert one gamma-encoded sRGB channel back to linear sRGB.
fn srgb_to_linear(channel: f32) -> f32 {
    if channel <= 0.040_45 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

/// Split gamma-encoded RGB into hue (0..1), saturation and lightness.
fn rgb_to_hsl(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let lightness = (max + min) / 2.0;
    let delta = max - min;
    if delta <= f32::EPSILON {
        return (0.0, 0.0, lightness);
    }
    let saturation = if lightness > 0.5 {
        delta / (2.0 - max - min)
    } else {
        delta / (max + min)
    };
    let hue = if (max - r).abs() <= f32::EPSILON {
        (g - b) / delta + if g < b { 6.0 } else { 0.0 }
    } else if (max - g).abs() <= f32::EPSILON {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    };
    (hue / 6.0, saturation, lightness)
}

/// Join hue (0..1), saturation and lightness into gamma-encoded RGB.
fn hsl_to_rgb(hue: f32, saturation: f32, lightness: f32) -> (f32, f32, f32) {
    if saturation <= 0.0 {
        return (lightness, lightness, lightness);
    }
    let q = if lightness < 0.5 {
        lightness * (1.0 + saturation)
    } else {
        lightness + saturation - lightness * saturation
    };
    let p = 2.0 * lightness - q;
    (
        hue_channel(p, q, hue + 1.0 / 3.0),
        hue_channel(p, q, hue),
        hue_channel(p, q, hue - 1.0 / 3.0),
    )
}

/// Convert one hue offset to an RGB channel.
fn hue_channel(p: f32, q: f32, mut t: f32) -> f32 {
    if t < 0.0 {
        t += 1.0;
    }
    if t > 1.0 {
        t -= 1.0;
    }
    if t < 1.0 / 6.0 {
        p + (q - p) * 6.0 * t
    } else if t < 0.5 {
        q
    } else if t < 2.0 / 3.0 {
        p + (q - p) * (2.0 / 3.0 - t) * 6.0
    } else {
        p
    }
}

/// Lighten `base` toward white by `amount` in linear sRGB, keeping its alpha.
///
/// This derives a pastel container from the live secondary without changing its
/// hue, so a teal scheme gets a light teal pill and an amber one a light amber.
#[must_use]
pub fn lighten(base: Color, amount: f32) -> Color {
    let amount = if amount.is_finite() {
        amount.clamp(0.0, 1.0)
    } else {
        0.0
    };
    Color {
        r: base.r + (1.0 - base.r) * amount,
        g: base.g + (1.0 - base.g) * amount,
        b: base.b + (1.0 - base.b) * amount,
        a: base.a,
    }
}

/// Blend `tint` into `base` by `fraction` in linear sRGB, keeping the base alpha.
///
/// The fraction is clamped to the unit interval; a non-finite value leaves the
/// base unchanged. This is the one tonal-surface operation the Material skin
/// uses, so every card is derived from the same accent path.
#[must_use]
pub fn mix(base: Color, tint: Color, fraction: f32) -> Color {
    let t = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    Color {
        r: base.r + (tint.r - base.r) * t,
        g: base.g + (tint.g - base.g) * t,
        b: base.b + (tint.b - base.b) * t,
        a: base.a + (tint.a - base.a) * t,
    }
}

/// One Material state layer, composited in sRGB as Windows shows it.
///
/// tokens::mix interpolates the linear-light channels, which paints an 8-10%
/// layer far brighter than the authored sRGB role: a 10% text layer on the
/// island plate reads #4D5353 instead of #233435. Material 3 state layers are
/// authored and measured in sRGB, so this function encodes, mixes and decodes;
/// the result is an opaque token value with no alpha-on-fill painting.
#[must_use]
pub fn state_layer(base: Color, tint: Color, fraction: f32) -> Color {
    let t = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let layer = |a: f32, b: f32| {
        let from = srgb_encode(a);
        srgb_decode(from + (srgb_encode(b) - from) * t)
    };
    Color {
        r: layer(base.r, tint.r),
        g: layer(base.g, tint.g),
        b: layer(base.b, tint.b),
        a: base.a + (tint.a - base.a) * t,
    }
}

/// Height of one Memory & storage action pill in points.
pub const MEMORY_ACTION_HEIGHT: f32 = 28.0;
/// Corner radius of a Memory & storage action pill in points.
pub const MEMORY_ACTION_RADIUS: f32 = 14.0;
/// Horizontal padding inside a Memory & storage action pill in points.
pub const MEMORY_ACTION_PADDING: f32 = 10.0;
/// Gap between Memory & storage action pills in points.
pub const MEMORY_ACTION_GAP: f32 = 6.0;
/// Inner padding of a Memory & storage card in points.
pub const MEMORY_CARD_PADDING: f32 = 6.0;
/// Gap between Memory & storage cards and columns in points.
pub const MEMORY_CARD_GAP: f32 = 8.0;
/// Height of one memory app row in points.
pub const MEMORY_ROW_HEIGHT: f32 = 16.0;
/// Gap between memory app rows in points.
pub const MEMORY_ROW_GAP: f32 = 2.0;
/// Height of the RAM usage bar in points.
pub const MEMORY_BAR_HEIGHT: f32 = 4.0;
/// Corner radius of the RAM usage bar in points.
pub const MEMORY_BAR_RADIUS: f32 = 2.0;
/// Width of the Memory & storage storage column in points.
pub const MEMORY_STORAGE_WIDTH: f32 = 236.0;
/// Gap between the RAM usage row and its bar in points.
pub const MEMORY_BAR_GAP: f32 = 4.0;
/// Opacity of a Memory & storage action while its request is pending.
pub const MEMORY_DISABLED_OPACITY: f32 = 0.5;
/// Memory usage headline: 15 pt at 650 weight on a 17 pt line.
pub const MEMORY_USAGE_TEXT: TextStyle = TextStyle::new(15.0, 650.0).lh(17.0);
/// Card section caption: 10 pt at 600 weight with wide tracking.
pub const MEMORY_SECTION_TEXT: TextStyle = TextStyle::new(10.0, 600.0).tracking(0.5);
/// Compact monospace app row name: 11 pt at 500 weight, tabular.
pub const MEMORY_ROW_TEXT: TextStyle = TextStyle::new(11.0, 500.0).mono();
/// Monospace working-set value: 11 pt at 600 weight, tabular.
pub const MEMORY_ROW_VALUE_TEXT: TextStyle = TextStyle::new(11.0, 600.0).mono();
/// Memory panel action pill label: 11 pt at 600 weight.
pub const MEMORY_ACTION_TEXT: TextStyle = TextStyle::new(11.0, 600.0);
/// Memory panel notice and hint line: 11 pt at 500 weight.
pub const MEMORY_NOTICE_TEXT: TextStyle = TextStyle::new(11.0, 500.0);

#[cfg(test)]
mod tests {
    use super::*;

    /// The clear height a 540 pt material island overlay leaves above its plates.
    const ISLAND_ROOM: f32 =
        BAR_ISLAND_WINDOW_HEIGHT - BAR_ISLAND_MARGIN - M3E_ISLAND_HEIGHT - BAR_ISLAND_MARGIN;

    /// The clear height a 540 pt iOS island overlay leaves above its plates.
    const IOS_ISLAND_ROOM: f32 =
        BAR_ISLAND_WINDOW_HEIGHT - BAR_ISLAND_MARGIN * 2.0 - BAR_ISLAND_HEIGHT;

    fn close(got: f32, want: f32, what: &str) {
        assert!(
            (got - want).abs() <= 0.001,
            "{what}: the const sum is {got}, the design size is {want}"
        );
    }

    #[test]
    fn state_layers_composite_in_srgb() {
        let hover = state_layer(
            MATERIAL_SURFACE_CONTAINER_LOW,
            MATERIAL_TEXT,
            MATERIAL_STATE_HOVER,
        );
        let focus = state_layer(
            MATERIAL_SURFACE_CONTAINER_LOW,
            MATERIAL_TEXT,
            MATERIAL_STATE_FOCUS,
        );
        let drag = state_layer(
            MATERIAL_SURFACE_CONTAINER_LOW,
            MATERIAL_TEXT,
            MATERIAL_STATE_DRAGGED,
        );
        assert_eq!(hover.hex(), "#1f3032ff");
        assert_eq!(focus.hex(), "#233435ff");
        assert_eq!(drag.hex(), "#303f40ff");
        let linear = mix(
            MATERIAL_SURFACE_CONTAINER_LOW,
            MATERIAL_TEXT,
            MATERIAL_STATE_FOCUS,
        );
        assert_ne!(
            focus.hex(),
            linear.hex(),
            "the linear mix is the old opaque #4D5353 state layer"
        );
    }

    #[test]
    fn panel_heights_fit_the_overlay() {
        assert_eq!(
            M3E_HEADER_HEIGHT,
            M3E_TITLE_LINE + M3E_HEADER_GAP + M3E_SUBTITLE_LINE,
            "the header is the title line, its gap and the subtitle line"
        );

        let panels = [
            (
                "Start",
                M3E_START_PANEL_HEIGHT,
                M3E_PANEL_PADDING * 2.0
                    + M3E_HEADER_HEIGHT
                    + M3E_PANEL_GAP
                    + M3E_FIELD_HEIGHT
                    + M3E_PANEL_GAP
                    + M3E_SECTION_HEIGHT
                    + M3E_TITLE_GAP
                    + M3E_GRID_CELL
                    + M3E_PANEL_GAP
                    + M3E_SECTION_HEIGHT
                    + M3E_TITLE_GAP
                    + M3E_GRID_CELL
                    + M3E_PANEL_GAP
                    + M3E_ROW_HEIGHT,
            ),
            (
                "Search",
                M3E_SEARCH_PANEL_HEIGHT,
                M3E_PANEL_PADDING * 2.0
                    + M3E_HEADER_HEIGHT
                    + M3E_PANEL_GAP
                    + M3E_FIELD_HEIGHT
                    + M3E_PANEL_GAP
                    + M3E_ROW_HEIGHT * 3.0
                    + M3E_ROW_GAP * 2.0,
            ),
            (
                "Notifications",
                M3E_NOTIFICATIONS_PANEL_HEIGHT,
                M3E_PANEL_PADDING * 2.0
                    + M3E_HEADER_HEIGHT
                    + M3E_PANEL_GAP
                    + M3E_NOTIFICATION_ROW * 4.0
                    + M3E_NOTIFICATION_GAP * 3.0,
            ),
            (
                "Calendar",
                M3E_CALENDAR_PANEL_HEIGHT,
                M3E_PANEL_PADDING * 2.0
                    + M3E_HEADER_HEIGHT
                    + M3E_PANEL_GAP
                    + M3E_WEEK_ROW
                    + M3E_PANEL_GAP
                    + M3E_DAY_NUMBER
                    + M3E_PANEL_GAP
                    + M3E_EVENT_ROW,
            ),
            (
                "Overflow",
                M3E_OVERFLOW_PANEL_HEIGHT,
                M3E_PANEL_PADDING * 2.0
                    + M3E_HEADER_HEIGHT
                    + M3E_PANEL_GAP
                    + M3E_ROW_HEIGHT * 4.0
                    + M3E_ROW_GAP * 3.0,
            ),
            (
                "Jump menu",
                M3E_JUMP_MENU_HEIGHT,
                M3E_MENU_PADDING * 2.0
                    + M3E_MENU_TITLE
                    + M3E_MENU_TITLE_GAP
                    + M3E_MENU_ITEM_H * 3.0
                    + M3E_ROW_GAP * 2.0,
            ),
            (
                "Bar menu",
                M3E_BAR_MENU_HEIGHT,
                M3E_MENU_PADDING * 2.0 + M3E_MENU_ITEM_H * 2.0 + M3E_ROW_GAP,
            ),
        ];
        let designs = [428.0, 300.0, 368.0, 248.0, 292.0, 196.0, 116.0];
        for ((name, height, parts), design) in panels.iter().zip(designs) {
            assert!(
                (height - parts).abs() <= 0.001,
                "{name}: the height const is {height}, its parts sum to {parts}"
            );
            close(*height, design, name);
            assert!(
                *height <= ISLAND_ROOM,
                "{name} is {height} high, more than the {ISLAND_ROOM} pt above the islands"
            );
        }
    }

    #[test]
    fn full_panel_tokens_match_the_design_values() {
        close(BAR_PANEL_TILE_HEIGHT, 88.0, "iOS tile height");
        assert_eq!(BAR_PANEL_START_GRID_COLUMNS, 6);
        assert_eq!(BAR_PANEL_RECENT_COLUMNS, 2);
        assert_eq!(BAR_PANEL_RECENT_ROWS_MAX, 3);
        close(BAR_PANEL_GRID_ICON, 44.0, "iOS grid icon");
        close(BAR_PANEL_RECENT_ROW_HEIGHT, 48.0, "iOS recent row");
        close(BAR_PANEL_FOOTER_ROW_HEIGHT, 48.0, "iOS footer row");
        close(BAR_PANEL_FOOTER_TARGET, 28.0, "iOS footer target");
        close(BAR_PANEL_START_FIELD_HEIGHT, 40.0, "iOS Start field height");
        close(BAR_PANEL_START_FIELD_RADIUS, 20.0, "iOS Start field radius");
        assert_eq!(BAR_PANEL_FIELD_TEXT.size, 13.0);
        assert_eq!(BAR_PANEL_FIELD_TEXT.weight, 500.0);
        close(BAR_PANEL_START_CELL_WIDTH, 82.666_7, "iOS Start cell width");
        assert_eq!(
            BAR_PANEL_START_GRID_COLUMNS as f32 * BAR_PANEL_START_CELL_WIDTH
                + BAR_PANEL_GAP * (BAR_PANEL_START_GRID_COLUMNS as f32 - 1.0),
            BAR_PANEL_START_WIDTH - BAR_PANEL_PADDING * 2.0,
            "six cells and five gaps fill the inner Start width"
        );
        assert_eq!(BAR_PANEL_GRID_TEXT.size, 11.0);
        assert_eq!(BAR_PANEL_GRID_TEXT.weight, 500.0);
        close(BAR_PANEL_MORE_HEIGHT, 36.0, "iOS more line");
        close(BAR_PANEL_RECENT_COL_GAP, 6.0, "iOS recent column gap");
        close(BAR_PANEL_RECENT_ROW_GAP, 8.0, "iOS recent row gap");
        close(
            BAR_PANEL_NOTIFICATION_ROW_HEIGHT,
            56.0,
            "iOS notification row",
        );
        close(BAR_QS_TILE_HEIGHT, 64.0, "iOS quick tile");
        close(BAR_QS_TILE_RADIUS, 16.0, "iOS quick tile radius");
        close(BAR_QS_TILE_GLYPH, 20.0, "iOS quick tile glyph");
        assert_eq!(QUICK_TILE_COLUMNS, 2);
        assert_eq!(QUICK_TILE_ROWS, 3);
        assert_eq!(QUICK_TILE_COLUMNS * QUICK_TILE_ROWS, 6);
        close(QUICK_TILE_HEIGHT, 64.0, "parity quick tile height");
        close(QUICK_TILE_ICON_ACTION, 40.0, "parity round icon action");
        close(QUICK_TILE_CHEVRON, 14.0, "parity detail chevron");
        close(QUICK_DETAIL_ROW, 30.0, "parity detail row");
        assert_eq!(QUICK_DETAIL_VISIBLE_ROWS, 5);
        close(QUICK_DETAIL_SPRING.duration, 0.38, "parity detail spring");
        assert_eq!(QUICK_DETAIL_SPRING.bounce, 0.0);
        close(BAR_QS_BATTERY_HEIGHT, 40.0, "iOS battery strip");
        close(BAR_QS_MEDIA_CARD, 72.0, "iOS media card");
        close(BAR_QS_MEDIA_ART, 48.0, "iOS media art");
        close(BAR_QS_MEDIA_ART_RADIUS, 8.0, "iOS media art radius");
        close(BAR_QS_MEDIA_ACTION, 28.0, "iOS media action");
        close(BAR_QS_MEDIA_PLAY, 36.0, "iOS media play");
        close(BAR_QS_MEDIA_PROGRESS, 2.0, "iOS media progress");
        close(BAR_QS_MEDIA_ART_GLYPH, 20.0, "iOS media art glyph");
        close(BAR_QS_MEDIA_ACTION_GLYPH, 18.0, "iOS media action glyph");
        close(BAR_QS_MEDIA_PLAY_GLYPH, 22.0, "iOS media play glyph");
        close(BAR_QS_STATUS_ROW, 28.0, "iOS status row");
        close(BAR_QS_STATUS_STRIP_HEIGHT, 40.0, "iOS status strip");
        close(BAR_QS_STATUS_STRIP_RADIUS, 16.0, "iOS status strip radius");
        close(
            BAR_QS_STATUS_STRIP_PADDING,
            10.0,
            "iOS status strip padding",
        );
        close(BAR_QS_STATUS_STRIP_GAP, 8.0, "iOS status strip gap");
        close(BAR_QS_STATUS_ICON_GAP, 8.0, "iOS status icon gap");
        close(BAR_QS_STATUS_LABEL_TEXT.size, 10.0, "iOS status caption");
        close(BAR_QS_STATUS_VALUE_TEXT.size, 12.0, "iOS status value");
        close(
            BAR_QS_STATUS_VALUE_TEXT.weight,
            600.0,
            "iOS status value weight",
        );
        assert_eq!(BAR_QS_VOLUME_LOW_BELOW, 50);
        close(BAR_CENTRE_WIDTH, 380.0, "iOS centre width");
        close(BAR_CENTRE_FOOTER, 32.0, "iOS centre footer");
        assert_eq!(BAR_QS_COLUMNS, 2);
        close(BAR_CAL_HEADER, 24.0, "iOS calendar header");
        close(BAR_CAL_WEEKDAY, 16.0, "iOS calendar weekday");
        assert_eq!(BAR_CAL_WEEKS, 6);
        close(BAR_CAL_CELL_H, 28.0, "iOS calendar cell");
        close(BAR_CAL_TODAY, 24.0, "iOS calendar today");
        close(BAR_CAL_NAV, 24.0, "iOS calendar nav");
        close(BAR_CAL_EVENT, 32.0, "iOS calendar event");
        close(BAR_CAL_GAP, 4.0, "iOS calendar gap");
        close(BAR_CAL_MONTH_TEXT.size, 15.0, "calendar month title");
        close(
            BAR_CAL_MONTH_TEXT.weight,
            600.0,
            "calendar month title weight",
        );
        close(BAR_CAL_WEEKDAY_TEXT.size, 12.0, "calendar weekday");
        close(
            BAR_CAL_WEEKDAY_TEXT.weight,
            500.0,
            "calendar weekday weight",
        );
        close(BAR_CAL_DAY_TEXT.size, 12.0, "calendar day numeral");
        close(BAR_CAL_DAY_TEXT.weight, 500.0, "calendar day weight");
        close(BAR_CAL_SELECTED_RING, 1.5, "calendar selected ring");
        close(BAR_CAL_ADJACENT_INK.a, 0.38, "adjacent month ink alpha");
        assert_eq!(BAR_CAL_ADJACENT_INK.r, TEXT_PRIMARY.r);
        assert_eq!(BAR_CAL_ADJACENT_INK.g, TEXT_PRIMARY.g);
        assert_eq!(BAR_CAL_ADJACENT_INK.b, TEXT_PRIMARY.b);
        assert_eq!(BAR_CAL_TODAY_INK, SURFACE_BASE);
        close(BAR_POWER_MENU_WIDTH, 220.0, "iOS power menu width");
        close(BAR_POWER_MENU_ITEM, 40.0, "iOS power menu item");
        close(
            BAR_POWER_MENU_REASON_HEIGHT,
            32.0,
            "iOS power menu reason row",
        );
        close(BAR_ACCOUNT_MENU_HEADER, 24.0, "iOS account menu header");
        close(BAR_ACCOUNT_MENU_WIDTH, 260.0, "iOS account menu width");
        close(M3E_ACCOUNT_MENU_WIDTH, 280.0, "Material account menu width");
        close(BAR_DISABLED_ALPHA, 0.38, "iOS disabled alpha");
        close(BAR_QS_DISABLED_FILL.a, 0.12, "iOS disabled container");
        close(BAR_QS_DISABLED_INK.a, 0.38, "iOS disabled ink");
        close(BAR_QS_TILE_ON_FILL.a, 0.16, "iOS on-tile wash");
        close(
            BAR_QS_TILE_CIRCLE_ON_FILL.a,
            0.24,
            "iOS on-tile circle wash",
        );
        assert_eq!(BAR_QS_DISABLED_FILL.r, TEXT_PRIMARY.r);
        assert_eq!(BAR_QS_DISABLED_INK.r, TEXT_PRIMARY.r);
        close(BAR_CHIP_HEIGHT, 20.0, "iOS chip height");
        close(BAR_CHIP_RADIUS, 10.0, "iOS chip radius");
        close(BAR_CHIP_FILL.a, 0.16, "iOS chip wash alpha");
        assert_eq!(BAR_CHIP_INK, ACCENT_CYAN);
        close(BAR_PANEL_TRAVEL, 14.0, "iOS panel travel");
        assert_eq!(
            BAR_PANEL_ENTER,
            Curve::tween(0.22, Easing::cubic(0.2, 0.0, 0.0, 1.0))
        );
        close(PANEL_FALLBACK_4_WIDTH, 500.0, "four-column fallback");
        close(PANEL_FALLBACK_3_WIDTH, 380.0, "three-column fallback");

        close(M3E_START_WIDTH, 560.0, "Material Start width");
        assert_eq!(M3E_START_GRID_COLUMNS, 6);
        close(
            M3E_START_GRID_COL_WIDTH,
            81.333_3,
            "Material Start cell width",
        );
        assert_eq!(M3E_RECENT_COLUMNS, 2);
        assert_eq!(M3E_RECENT_ROWS_MAX, 3);
        close(M3E_FOOTER_HEIGHT, 48.0, "Material footer height");
        close(M3E_FOOTER_TARGET, 40.0, "Material footer target");
        close(M3E_BACK_TARGET, 40.0, "Material Back target");
        close(M3E_AVATAR, 28.0, "Material avatar");
        close(M3E_SEARCH_MAX_HEIGHT, 676.0, "Material search maximum");
        close(M3E_START_MIN_HEIGHT, 256.0, "Material Start floor");
        close(M3E_CHIP_HEIGHT, 24.0, "Material chip height");
        close(M3E_CHIP_RADIUS, 8.0, "Material chip radius");
        close(M3E_CHIP_PAD, 8.0, "Material chip pad");
        assert_eq!(M3E_START_MAX_HEIGHT, M3E_PANEL_ROOM_MAX);
        assert_eq!(M3E_START_MAX_HEIGHT, 676.0);
        assert_eq!(M3E_QS_COLUMNS, QUICK_TILE_COLUMNS);
        assert_eq!(M3E_QS_COLUMNS, 2);
        close(M3E_CONTROL_TILE_H, 64.0, "Material quick tile height");
        close(M3E_QS_TILE_GAP, 12.0, "Material quick tile gap");
        close(M3E_QS_TILE_ICON, 20.0, "Material quick tile icon");
        close(M3E_QS_MEDIA_H, 64.0, "Material media card");
        close(M3E_QS_MEDIA_ART, 40.0, "Material media art");
        close(M3E_QS_MEDIA_ART_R, 8.0, "Material media art radius");
        close(M3E_QS_MEDIA_TARGET, 40.0, "Material media target");
        close(M3E_QS_MEDIA_PROGRESS, 4.0, "Material media progress");
        close(M3E_QS_BATTERY_H, 48.0, "Material battery row");
        close(M3E_QS_SLIDER_GAP, 4.0, "Material drag slider gap");
        close(M3E_CAL_HEADER, 24.0, "Material calendar header");
        close(M3E_CAL_WEEKDAY, 16.0, "Material calendar weekday");
        assert_eq!(M3E_CAL_WEEKS, 6);
        close(M3E_CAL_CELL_H, 28.0, "Material calendar cell");
        close(M3E_CAL_TODAY, 24.0, "Material calendar today");
        close(M3E_CAL_NAV, 28.0, "Material calendar nav");
        close(M3E_CAL_EVENT, 36.0, "Material calendar event");
        close(M3E_CLEAR_ALL_H, 40.0, "Material clear all");
        close(M3E_PANEL_TRAVEL, 8.0, "Material panel travel");
        assert_eq!(MATERIAL_MENU_SURFACE, MATERIAL_SURFACE_CONTAINER_LOW);
        assert_eq!(MATERIAL_CHIP_FILL, MATERIAL_PRIMARY_CONTAINER);
        assert_eq!(MATERIAL_CHIP_INK, MATERIAL_ON_PRIMARY_CONTAINER);
    }

    #[test]
    fn full_panel_heights_fit_the_minimum_rooms() {
        assert_eq!(BAR_PANEL_ROOM_MAX_IOS, 680.0);
        assert_eq!(M3E_PANEL_ROOM_MAX, 676.0);
        close(M3E_PANEL_ROOM, 472.0, "Material minimum room");
        close(IOS_ISLAND_ROOM, 476.0, "iOS minimum room");

        close(BAR_CONTROL_PANEL_HEIGHT, 550.0, "iOS quick settings");
        const {
            assert!(
                BAR_CONTROL_PANEL_HEIGHT > IOS_ISLAND_ROOM,
                "the 3-row parity grid and root content scroll inside the 472 pt room"
            )
        };
        close(M3E_QS_HEIGHT, 504.0, "Material quick settings");
        close(M3E_QS_STATUS_STRIP_H, 48.0, "Material status strip");
        close(
            M3E_QS_STATUS_STRIP_RADIUS,
            0.0,
            "Material status strip radius",
        );
        close(M3E_QS_STATUS_STRIP_PADDING, 0.0, "Material status padding");
        close(M3E_QS_STATUS_GAP, 8.0, "Material status gap");
        close(M3E_QS_STATUS_ICON_GAP, 8.0, "Material status icon gap");
        close(M3E_QS_STATUS_GLYPH, 20.0, "Material status glyph");
        close(
            M3E_QS_STATUS_LABEL_TEXT.size,
            11.0,
            "Material status caption",
        );
        close(M3E_QS_STATUS_VALUE_TEXT.size, 12.0, "Material status value");
        const {
            assert!(
                M3E_QS_HEIGHT > M3E_PANEL_ROOM,
                "the 3-row parity grid and root content scroll inside the 468 pt room"
            )
        };

        close(BAR_CAL_BLOCK_HEIGHT, 244.0, "iOS calendar block");
        close(M3E_CAL_BLOCK_HEIGHT, 252.0, "Material calendar block");
        const {
            assert!(BAR_CAL_BLOCK_HEIGHT <= IOS_ISLAND_ROOM);
            assert!(M3E_CAL_BLOCK_HEIGHT <= M3E_PANEL_ROOM);
        }
        assert_eq!(
            M3E_CAL_WEEKS as f32 * M3E_CAL_CELL_H,
            168.0,
            "the month grid is six 28 pt rows"
        );

        close(M3E_CENTRE_FIXED_HEIGHT, 372.0, "Material centre fixed base");
        const {
            assert!(M3E_CENTRE_FIXED_HEIGHT <= M3E_PANEL_ROOM);
            assert!(
                M3E_CENTRE_FIXED_HEIGHT + M3E_NOTIFICATION_ROW <= M3E_PANEL_ROOM,
                "the fixed centre base plus one 64 pt row fits the 468 pt room"
            );
        }
    }

    #[test]
    fn full_panel_chip_pairs_meet_the_contrast_floor() {
        let ratio = |a: Color, b: Color| {
            let (hi, lo) = if a.luminance() >= b.luminance() {
                (a.luminance(), b.luminance())
            } else {
                (b.luminance(), a.luminance())
            };
            (hi + 0.05) / (lo + 0.05)
        };
        let material = ratio(MATERIAL_CHIP_INK, MATERIAL_CHIP_FILL);
        assert!(
            material >= 4.5,
            "Material New chip ink is {material:.2}:1, under the 4.5 floor"
        );
        let ios_fill = state_layer(BAR_GLASS_BODY, BAR_CHIP_INK, BAR_CHIP_FILL.a);
        let ios = ratio(BAR_CHIP_INK, ios_fill);
        assert!(
            ios >= 4.5,
            "iOS New chip ink is {ios:.2}:1 on its accent wash, under the 4.5 floor"
        );
        let today = ratio(BAR_CAL_TODAY_INK, ACCENT_CYAN);
        assert!(
            today >= 4.5,
            "the calendar today ink is {today:.2}:1 on the cyan accent disc"
        );
    }

    #[test]
    fn the_island_reserve_is_the_plate_plus_its_margin() {
        assert_eq!(M3E_ISLAND_RESERVE, M3E_ISLAND_HEIGHT + BAR_ISLAND_MARGIN);
        assert_eq!(M3E_ISLAND_RESERVE, 60.0);
        assert_eq!(M3E_ISLAND_HEIGHT, 52.0);
        assert_eq!(BAR_ISLAND_HEIGHT, 48.0);
        assert_eq!(BAR_ISLAND_MIDDLE_HEIGHT, 48.0);
        assert_eq!(BAR_ISLAND_STRIP_HEIGHT, 48.0);
        assert_eq!(BAR_ISLAND_PEAK_FACTOR, 1.2);
        assert_eq!(BAR_HEIGHT, 44.0);
        assert_eq!(
            M3E_NAV_INDICATOR_W, 44.0,
            "the indicator hugs the 24 pt icon with 10 pt of padding each side"
        );
        assert_eq!(
            M3E_NAV_ITEM - M3E_NAV_INDICATOR_W,
            12.0,
            "the chip keeps 6 pt side margins inside the 56 pt slot"
        );
        assert_eq!(
            M3E_NAV_INDICATOR_W,
            M3E_ICON + 20.0,
            "the indicator is icon plus 20 pt, clamped inside a slot minus 8"
        );
        assert_eq!(M3E_SHAPE_MD, 12.0, "the shared medium shape radius");
        assert_eq!(M3E_NAV_INDICATOR_H / 2.0, 16.0, "half the indicator height");
        assert_ne!(
            M3E_SHAPE_MD,
            M3E_NAV_INDICATOR_H / 2.0,
            "the indicator is a rounded chip (M3E_SHAPE_MD), never a full capsule"
        );
        assert_eq!(
            M3E_NAV_INDICATOR_H, 32.0,
            "the indicator is 32 high in a 52 pt plate"
        );
    }

    #[test]
    fn clock_tokens_are_content_fit_across_themes() {
        assert_eq!(BAR_CLOCK_LINE_GAP, 0.0);
        assert_eq!(BAR_CLOCK_WIDTH, 92.0, "the legacy bar keeps its width");
        assert_eq!(BAR_ISLAND_CLOCK_WIDTH, 96.0);
        assert_eq!(M3E_CLOCK_WIDTH, 84.0);
        assert_eq!(HAZE_ISLAND_CLOCK_WIDTH, 84.0);
        assert_eq!(NOTHING_CLOCK_WIDTH, 84.0);
        assert_eq!(BAR_ISLAND_RIGHT_WIDTH, 288.0);
        assert_eq!(BAR_ISLAND_SECONDARY_RIGHT_WIDTH, 164.0);
        assert_eq!(M3E_ISLAND_RIGHT_WIDTH, 276.0);
        assert_eq!(M3E_ISLAND_RIGHT_SECONDARY, 144.0);
        assert_eq!(HAZE_ISLAND_RIGHT_WIDTH, 284.0);
        assert_eq!(HAZE_ISLAND_RIGHT_SECONDARY_WIDTH, 140.0);
    }

    #[test]
    fn nothing_tokens_match_the_design() {
        assert_eq!(NOTHING_PLATE, 36.0);
        assert_eq!(NOTHING_PLATE_RADIUS, 18.0);
        assert_eq!(NOTHING_PANEL_RADIUS, 20.0);
        assert_eq!(NOTHING_ROW_RADIUS, 16.0);
        assert_eq!(NOTHING_HAIRLINE.a, 0.14);
        assert_eq!(NOTHING_LIP.a, 0.18);
        assert_eq!(NOTHING_GLASS.a, 0.07);
        assert_eq!(NOTHING_GLASS_RAISED.a, 0.12);
        assert_eq!(NOTHING_HOVER.a, 0.07);
        assert_eq!(NOTHING_TRACK.a, 0.18);
        assert_eq!(NOTHING_TEXT.a, 0.92);
        assert_eq!(NOTHING_TEXT_SECONDARY.a, 0.64);
        assert_eq!(NOTHING_TEXT_FAINT.a, 0.48);
        assert_eq!(NOTHING_RADIUS_PANEL, 24.0);
        assert_eq!(NOTHING_RADIUS_TILE, 16.0);
        assert_eq!(NOTHING_RADIUS_CHIP, 10.0);
        assert_eq!(NOTHING_RADIUS_MINI, 10.0);
        assert_eq!(NOTHING_CALC_KEY_H, 40.0);
        assert_eq!(NOTHING_CALC_KEY_RADIUS, 12.0);
        assert_eq!(NOTHING_SANS_TITLE.size, 13.0);
        assert_eq!(NOTHING_SANS_TITLE.weight, 600.0);
        assert_ne!(NOTHING_SANS_TITLE.family, NOTHING_CAPTION_TEXT.family);
        assert_eq!(NOTHING_BODY.a, 0.96, "the body is deep black glass");
        assert_ne!(NOTHING_BODY_TOP, NOTHING_BODY_BOTTOM);
        assert_eq!(NOTHING_PANEL_PADDING, 16.0);
        assert_eq!(NOTHING_PANEL_GAP, 8.0);
        assert_eq!(NOTHING_SECTION, 16.0);
        assert_eq!(NOTHING_FOOTER_TARGET, 28.0);
        assert_eq!(NOTHING_STATE_DOT, 4.0);
        assert_eq!(NOTHING_STATE_CAPSULE_W, 12.0);
        assert_eq!(NOTHING_STATE_CAPSULE_H, 4.0);
        assert_eq!(NOTHING_STATE_INSET, 3.0);
        assert_eq!(NOTHING_FOCUS_RING, 1.5);
        assert_eq!(NOTHING_PRESS.a, 0.09);
        assert_eq!(BAR_NOTHING_HEIGHT, 46.0);
        assert_eq!(BAR_NOTHING_RADIUS, 23.0);
        assert_eq!(BAR_NOTHING_CHIP, NOTHING_PLATE);
        assert_eq!(BAR_NOTHING_CHIP_RADIUS, NOTHING_PLATE_RADIUS);
        assert_eq!(NOTHING_TRAY_TARGET, 36.0);
        assert_eq!(NOTHING_BAR_EDGE_MARGIN, 8.0);
        assert_eq!(NOTHING_BAR_CLUSTER_GAP, 8.0);
        assert_eq!(NOTHING_TRAY_GLYPH, 20.0);
        assert_eq!(NOTHING_TRAY_GAP, 2.0);
        assert_eq!(NOTHING_TRAY_SECTION_GAP, 8.0);
        assert_eq!(NOTHING_CLOCK_WIDTH, 84.0);
        assert_eq!(NOTHING_BAR_CLOCK_TEXT.size, 20.0);
        assert_eq!(
            NOTHING_BAR_CLOCK_TEXT.family,
            Family::Named(crate::fonts::DISPLAY_FAMILY)
        );
        assert_eq!(
            NOTHING_CLOCK_TEXT.size, 16.0,
            "the notch clock uses the moderate 16 pt face"
        );
        assert_eq!(NOTHING_CLOCK_TEXT.line_height, 18.0);
        assert_eq!(NOTHING_CLOCK_TEXT.weight, 500.0);
        assert_eq!(NOTHING_DATE_TEXT.size, 9.0);
        assert_eq!(NOTHING_DATE_TEXT.weight, 500.0);
        assert_eq!(NOTHING_DATE_TEXT.family, NOTHING_CAPTION_TEXT.family);

        assert_eq!(NOTHING_START_MARK_DOT, 3.0);
        assert_eq!(NOTHING_START_MARK_PITCH, 7.0);
        assert_eq!(NOTHING_START_MARK_BOX, 17.0);
        assert_eq!(NOTHING_START_MARK_COUNT, 9);
        close(
            NOTHING_START_MARK_GRID as f32 * NOTHING_START_MARK_DOT
                + (NOTHING_START_MARK_GRID - 1) as f32
                    * (NOTHING_START_MARK_PITCH - NOTHING_START_MARK_DOT),
            NOTHING_START_MARK_BOX,
            "the 3 x 3 Start mark box",
        );

        assert_eq!(NOTHING_START_WIDTH, 560.0);
        assert_eq!(NOTHING_START_GRID_COLUMNS, 6);
        close(
            NOTHING_GRID_COL_WIDTH,
            (528.0 - 40.0) / 6.0,
            "grid column width",
        );
        close(
            NOTHING_GRID_COL_WIDTH * 6.0 + NOTHING_GRID_GAP * 5.0,
            NOTHING_START_WIDTH - NOTHING_PANEL_PADDING * 2.0,
            "six columns and five gaps fill the 528 pt inner width",
        );
        assert_eq!(NOTHING_GRID_CELL_H, 76.0);
        assert_eq!(NOTHING_GRID_ICON, 32.0);
        assert_eq!(NOTHING_RECENT_COLUMNS, 2);
        assert_eq!(NOTHING_RECENT_H, 48.0);
        assert_eq!(NOTHING_RECENT_ICON, 28.0);
        assert_eq!(NOTHING_FOOTER_H, 48.0);
        assert_eq!(NOTHING_FIELD_H, 40.0);
        assert_eq!(NOTHING_CHIP_H, 20.0);
        assert_eq!(NOTHING_CHIP_R, 10.0);

        let grid = QUICK_TILE_ROWS as f32 * NOTHING_QS_TILE_H
            + (QUICK_TILE_ROWS as f32 - 1.0) * NOTHING_QS_GAP;
        let rows = grid
            + NOTHING_QS_BATTERY_H
            + NOTHING_QS_MEDIA_H
            + NOTHING_QS_SLIDER_H * 2.0
            + NOTHING_QS_STATUS_H;
        close(rows, 444.0, "the quick settings section stack");
        close(
            NOTHING_PANEL_PADDING * 2.0 + NOTHING_QS_GAP * 5.0 + rows,
            NOTHING_QS_H,
            "quick settings height",
        );
        assert_eq!(NOTHING_QS_H, 526.0);
        assert_eq!(NOTHING_QS_TILE_H, 64.0);
        assert_eq!(NOTHING_QS_STATUS_STRIP_H, 40.0);
        assert_eq!(NOTHING_QS_STATUS_STRIP_RADIUS, 16.0);
        assert_eq!(NOTHING_QS_STATUS_STRIP_PADDING, 0.0);
        assert_eq!(NOTHING_QS_STATUS_GAP, 10.0);
        assert_eq!(NOTHING_QS_STATUS_ICON_GAP, 8.0);
        assert_eq!(NOTHING_QS_STATUS_LABEL_TEXT.size, 9.0);
        assert_eq!(NOTHING_QS_STATUS_VALUE_TEXT.size, 10.0);
        assert_eq!(NOTHING_QS_TILE_W, 170.0);
        assert_eq!(NOTHING_QS_GAP, 10.0);
        const {
            assert!(
                NOTHING_QS_TILE_W * 2.0 <= NOTHING_QS_WIDTH - NOTHING_PANEL_PADDING * 2.0,
                "the two 170 pt tiles fit the 348 pt inner width"
            );
        }
        close(NOTHING_QS_MEDIA_ART, 40.0, "media artwork");
        close(NOTHING_QS_MEDIA_TARGET, 32.0, "media action target");
        close(NOTHING_QS_SLIDER_TRACK_H, 4.0, "Nothing slider track");
        close(NOTHING_QS_SLIDER_THUMB, 12.0, "Nothing slider thumb");
        close(NOTHING_QS_SLIDER_GAP, 8.0, "Nothing slider gap");

        assert_eq!(NOTHING_CAL_BLOCK, 240.0);
        close(
            NOTHING_CAL_HEADER
                + NOTHING_CAL_WEEKDAY
                + NOTHING_CAL_WEEKS as f32 * NOTHING_CAL_CELL_H
                + NOTHING_CAL_EVENT
                + NOTHING_CAL_BLOCK_GAP,
            NOTHING_CAL_BLOCK,
            "the six-week calendar block",
        );
        assert_eq!(NOTHING_CAL_TODAY, 22.0);
        assert_eq!(NOTHING_NOTIF_ROW, 56.0);
        assert_eq!(NOTHING_CLEAR_W, 96.0);
        assert_eq!(NOTHING_CLEAR_H, 32.0);
        close(NOTHING_CENTRE_FIXED_HEIGHT, 336.0, "centre fixed chrome");
        const {
            assert!(NOTHING_CENTRE_FIXED_HEIGHT + NOTHING_NOTIF_ROW <= NOTHING_PANEL_ROOM);
        }
        assert_eq!(NOTHING_PANEL_ROOM, 478.0);
        assert_eq!(NOTHING_PANEL_ROOM_MAX, 682.0);
        const {
            assert!(
                NOTHING_QS_H > NOTHING_PANEL_ROOM,
                "the parity grid and root content scroll inside the 478 DIP room"
            );
        }
        assert_eq!(NOTHING_START_MAX_HEIGHT, 682.0);
        assert_eq!(NOTHING_START_MIN_HEIGHT, 284.0);
        const {
            assert!(NOTHING_START_MIN_HEIGHT <= NOTHING_PANEL_ROOM);
        }
        assert_eq!(NOTHING_POWER_WIDTH, 220.0);
        assert_eq!(NOTHING_POWER_ROW, 40.0);
        assert_eq!(NOTHING_JUMP_WIDTH, 220.0);
        assert_eq!(NOTHING_JUMP_HEADER, 44.0);
        assert_eq!(NOTHING_BAR_MENU_WIDTH, 188.0);
        assert_eq!(NOTHING_MENU_ITEM, 36.0);
    }

    #[test]
    fn nothing_text_on_the_accent_meets_the_contrast_floor() {
        let ratio = |a: Color, b: Color| {
            let (hi, lo) = if a.luminance() >= b.luminance() {
                (a.luminance(), b.luminance())
            } else {
                (b.luminance(), a.luminance())
            };
            (hi + 0.05) / (lo + 0.05)
        };
        let got = ratio(NOTHING_TEXT, NOTHING_ACCENT);
        assert!(got >= 4.5, "Nothing chip ink is {got:.2}:1 on the accent");
    }

    #[test]
    fn haze_tokens_match_the_three_island_and_sheet_design() {
        assert_eq!(HAZE_ISLAND_RADIUS, 16.0);
        assert_eq!(HAZE_ISLAND_HEIGHT, 48.0);
        assert_eq!(HAZE_ISLAND_MIDDLE_HEIGHT, 48.0);
        assert_eq!(HAZE_ISLAND_PAD, 8.0);
        assert_eq!(HAZE_ISLAND_MARGIN, 8.0);
        assert_eq!(HAZE_ISLAND_SPACE, 8.0);
        assert_eq!(HAZE_ISLAND_GAP, 6.0);
        assert_eq!(HAZE_ISLAND_SLOT, 40.0);
        assert_eq!(HAZE_ISLAND_SLOT_HEIGHT, 40.0);
        assert_eq!(HAZE_ISLAND_SLOT_RADIUS, 12.0);
        assert_eq!(HAZE_ISLAND_INDICATOR_WIDTH, 14.0);
        assert_eq!(HAZE_ISLAND_INDICATOR_HEIGHT, 2.0);
        assert_eq!(HAZE_ISLAND_ICON, 26.0);
        assert_eq!(HAZE_ISLAND_DOT, 3.0);
        assert_eq!(HAZE_ISLAND_DOT_INSET, 4.0);
        assert_eq!(HAZE_ISLAND_CLOCK_WIDTH, 84.0);
        assert_eq!(HAZE_ISLAND_TRAY_TARGET, 32.0);
        assert_eq!(HAZE_ISLAND_TRAY_HEIGHT, 40.0);
        assert_eq!(HAZE_ISLAND_TRAY_GAP, 4.0);
        assert_eq!(HAZE_ISLAND_TRAY_GLYPH, 20.0);
        assert_eq!(HAZE_ISLAND_LEFT_WIDTH, 282.0);
        assert_eq!(HAZE_ISLAND_LEFT_NARROW, 56.0);
        assert_eq!(HAZE_ISLAND_RIGHT_WIDTH, 284.0);
        assert_eq!(HAZE_ISLAND_RIGHT_SECONDARY_WIDTH, 140.0);
        assert_eq!(HAZE_ISLAND_MIDDLE_MIN, 120.0);
        assert_eq!(HAZE_ISLAND_APP_GAP, 4.0);
        assert_eq!(HAZE_ISLAND_FULL_DISPLAY, 760.0);
        assert_eq!(HAZE_ISLAND_NARROW_DISPLAY, 460.0);
        assert_eq!(HAZE_ISLAND_SEARCH_WIDTH, 220.0);
        assert_eq!(HAZE_ISLAND_SEARCH_HEIGHT, 40.0);
        assert_eq!(HAZE_ISLAND_SEARCH_RADIUS, 12.0);
        assert_eq!(HAZE_ISLAND_START_LOGO, 20.0);
        assert_eq!(HAZE_ISLAND_SEARCH_ICON, 16.0);
        assert_eq!(HAZE_BORDER_WIDTH, 1.0);
        assert_eq!(HAZE_CLOCK_TEXT.size, 14.0);
        assert_eq!(HAZE_CLOCK_TEXT.weight, 650.0);
        assert_eq!(
            HAZE_ISLAND_CLOCK_TEXT.size, 12.0,
            "the taskbar island clock steps down to 12 pt"
        );
        assert_eq!(HAZE_ISLAND_CLOCK_TEXT.weight, 650.0);
        assert_eq!(HAZE_ISLAND_CLOCK_TEXT.family, HAZE_CLOCK_TEXT.family);
        assert_eq!(HAZE_CAPTION_TEXT.size, 11.0);
        assert_eq!(HAZE_CAPTION_TEXT.weight, 500.0);

        assert_eq!(HAZE_ACRYLIC_ALPHA, 0.35);
        assert_eq!(HAZE_ACRYLIC_BODY.a, 0.35);
        assert_eq!(HAZE_ACRYLIC_TOP.a, 0.35);
        assert_eq!(HAZE_ACRYLIC_BODY.r, HAZE_PAGE.r);
        assert_eq!(HAZE_ACRYLIC_TOP.r, HAZE_BODY_TOP.r);

        assert_eq!(HAZE_PANEL_RADIUS, 16.0);
        assert_eq!(HAZE_PANEL_PADDING, 16.0);
        assert_eq!(HAZE_PANEL_GAP, 8.0);
        assert_eq!(HAZE_PANEL_HEADER, 40.0);
        assert_eq!(HAZE_PANEL_SECTION, 24.0);
        assert_eq!(HAZE_PANEL_ROW, 40.0);
        assert_eq!(HAZE_PANEL_ROW_RADIUS, 12.0);
        assert_eq!(HAZE_PANEL_LIST_GAP, 8.0);
        assert_eq!(HAZE_PANEL_FIELD, 44.0);
        assert_eq!(HAZE_PANEL_FIELD_RADIUS, 12.0);
        assert_eq!(HAZE_PANEL_FOCUS_RING, 2.0);
        assert_eq!(HAZE_PANEL_TRAVEL, 8.0);
        assert_eq!(HAZE_PANEL_DISABLED_ALPHA, 0.38);
        assert_eq!(
            HAZE_PANEL_ENTER,
            Curve::tween(0.20, Easing::cubic(0.2, 0.0, 0.0, 1.0))
        );
        assert_eq!(
            HAZE_PANEL_EXIT,
            Curve::tween(0.14, Easing::cubic(0.4, 0.0, 1.0, 1.0))
        );
        assert_eq!(HAZE_PANEL_START_WIDTH, 560.0);
        assert_eq!(HAZE_PANEL_SEARCH_WIDTH, 420.0);
        assert_eq!(HAZE_PANEL_QS_WIDTH, 380.0);
        assert_eq!(HAZE_PANEL_CENTRE_WIDTH, 380.0);
        assert_eq!(HAZE_PANEL_OVERFLOW_WIDTH, 360.0);
        assert_eq!(HAZE_PANEL_POWER_WIDTH, 220.0);
        assert_eq!(HAZE_PANEL_POWER_ROW, 40.0);
        assert_eq!(HAZE_PANEL_TITLE_TEXT.size, 16.0);
        assert_eq!(HAZE_PANEL_TITLE_TEXT.weight, 650.0);
        assert_eq!(HAZE_PANEL_LABEL_TEXT.size, 13.0);
        assert_eq!(HAZE_PANEL_LABEL_TEXT.weight, 650.0);
        assert_eq!(HAZE_PANEL_BODY_TEXT.size, 12.0);
        assert_eq!(HAZE_PANEL_BODY_TEXT.weight, 600.0);
        assert_eq!(HAZE_VALUE_TEXT.size, 22.0);
        assert_eq!(HAZE_VALUE_TEXT.weight, 650.0);

        // Aliases point at existing Haze/panel colours instead of a second palette.
        assert_eq!(HAZE_PAGE.hex(), "#101014ff");
        assert_eq!(HAZE_BODY_TOP.hex(), "#17171cff");
        assert_eq!(HAZE_BODY_BOTTOM, HAZE_PAGE);
        assert_eq!(HAZE_RAISED.hex(), "#202025ff");
        assert_eq!(HAZE_TEAL.hex(), "#2f555cff");

        assert_eq!(HAZE_PANEL_START_GRID_COLUMNS, 6);
        close(
            HAZE_PANEL_START_CELL_WIDTH,
            (560.0 - 32.0 - 40.0) / 6.0,
            "Haze Start grid column",
        );
        close(
            HAZE_PANEL_START_CELL_WIDTH * 6.0 + HAZE_PANEL_START_GRID_GAP * 5.0,
            HAZE_PANEL_START_WIDTH - HAZE_PANEL_PADDING * 2.0,
            "Haze Start six-column fill",
        );
        assert_eq!(HAZE_PANEL_START_CELL_HEIGHT, 80.0);
        assert_eq!(HAZE_PANEL_START_ICON, 40.0);
        assert_eq!(HAZE_PANEL_RECENT_COLUMNS, 2);
        assert_eq!(HAZE_PANEL_RECENT_HEIGHT, 48.0);
        assert_eq!(HAZE_PANEL_FOOTER, 48.0);

        // Quick settings natural height: padding + 2x3 grid + root content + 5 gaps.
        close(HAZE_PANEL_QS_ROW_STACK, 556.0, "Haze quick-settings stack");
        assert_eq!(HAZE_PANEL_QS_STATUS_STRIP_H, 40.0);
        assert_eq!(HAZE_PANEL_QS_STATUS_STRIP_RADIUS, 16.0);
        assert_eq!(HAZE_PANEL_QS_STATUS_STRIP_PADDING, 12.0);
        assert_eq!(HAZE_PANEL_QS_STATUS_GAP, 8.0);
        assert_eq!(HAZE_PANEL_QS_STATUS_ICON_GAP, 8.0);
        assert_eq!(HAZE_PANEL_QS_STATUS_LABEL_TEXT.size, 11.0);
        assert_eq!(HAZE_PANEL_QS_STATUS_VALUE_TEXT.size, 13.0);
        assert_eq!(HAZE_PANEL_QS_HEIGHT, 556.0);
        assert_eq!(HAZE_PANEL_QS_ROW_STACK, HAZE_PANEL_QS_HEIGHT);
        assert_eq!(HAZE_PANEL_ROOM, 476.0);
        assert_eq!(HAZE_PANEL_ROOM_MAX, 680.0);
        const {
            assert!(
                HAZE_PANEL_QS_HEIGHT > HAZE_PANEL_ROOM,
                "the parity grid and root content scroll inside the 472 pt room"
            );
            assert!(HAZE_PANEL_QS_TILE_W * 2.0 + HAZE_PANEL_GAP <= HAZE_PANEL_QS_WIDTH - 32.0);
            assert!(HAZE_PANEL_START_MIN_HEIGHT <= HAZE_PANEL_ROOM);
            assert!(HAZE_PANEL_CAL_BLOCK_HEIGHT <= HAZE_PANEL_ROOM);
            assert!(HAZE_PANEL_ROOM <= HAZE_PANEL_ROOM_MAX);
        }

        assert_eq!(HAZE_PANEL_CAL_BLOCK_HEIGHT, 244.0);
        close(
            HAZE_PANEL_CAL_HEADER
                + HAZE_PANEL_CAL_WEEKDAY
                + HAZE_PANEL_CAL_WEEKS as f32 * HAZE_PANEL_CAL_CELL_H
                + HAZE_PANEL_CAL_EVENT
                + HAZE_PANEL_CAL_GAP,
            HAZE_PANEL_CAL_BLOCK_HEIGHT,
            "Haze six-week calendar block",
        );
        assert_eq!(HAZE_PANEL_NOTIFICATION_ROW, 56.0);
        assert_eq!(HAZE_PANEL_CLEAR_HEIGHT, 32.0);
        assert_eq!(HAZE_JUMP_WIDTH, 220.0);
        assert_eq!(HAZE_MENU_RADIUS, 12.0);
        assert_eq!(HAZE_MENU_ITEM, 36.0);
        assert_eq!(HAZE_BAR_MENU_WIDTH, 188.0);
        assert_eq!(HAZE_PANEL_ROW_RADIUS, 12.0);
        assert_eq!(HAZE_PANEL_FIELD_RADIUS, 12.0);
        assert_eq!(HAZE_ISLAND_RADIUS, 16.0);

        let ratio = |a: Color, b: Color| {
            let (hi, lo) = if a.luminance() >= b.luminance() {
                (a.luminance(), b.luminance())
            } else {
                (b.luminance(), a.luminance())
            };
            (hi + 0.05) / (lo + 0.05)
        };
        for (ink, fill, name) in [
            (TEXT_PRIMARY, HAZE_PAGE, "primary on page"),
            (TEXT_PRIMARY, HAZE_TEAL, "primary on teal"),
            (TEXT_PRIMARY, HAZE_RAISED, "primary on raised"),
            (TEXT_SECONDARY, HAZE_PAGE, "secondary on page"),
        ] {
            let got = ratio(ink, fill);
            assert!(got >= 4.5, "Haze {name} contrast is {got:.2}:1");
        }
        let chip = ratio(TEXT_PRIMARY, HAZE_TEAL);
        assert!(chip >= 4.5, "Haze chip ink contrast is {chip:.2}:1");
    }

    #[test]
    fn preview_parity_tokens_are_pinned() {
        assert_eq!(PREVIEW_CARD_WIDTH, 196.0);
        assert_eq!(PREVIEW_TITLE_ROW, 28.0);
        assert_eq!(PREVIEW_ICON, 16.0);
        assert_eq!(PREVIEW_CLOSE_TARGET, 22.0);
        assert_eq!(PREVIEW_CLOSE_GLYPH, 16.0);
        assert_eq!(PREVIEW_GRID_COLUMNS, 6);
        assert_eq!(PREVIEW_GRID_ROWS, 3);
        assert_eq!(PREVIEW_GRID_COLUMNS * PREVIEW_GRID_ROWS, 18);
        assert_eq!(PREVIEW_GRID_GAP, 8.0);
        assert_eq!(PREVIEW_PADDING, 8.0);
        assert_eq!(PREVIEW_SCALE_MIN_PERCENT, 60);
        assert_eq!(PREVIEW_SCALE_MAX_PERCENT, 200);
        assert_eq!(PREVIEW_SCALE_DEFAULT_PERCENT, 100);
        assert_eq!(PREVIEW_DWELL_MS, 80);
        assert_eq!(PREVIEW_SWAP_MS, 200);
        assert_eq!(PREVIEW_CLOSE_MS, 300);
        assert!((PREVIEW_SOURCE_ASPECT - 16.0 / 9.0).abs() < 1e-6);
        assert_eq!(PREVIEW_FALLBACK_ICON, 32.0);
        assert_eq!(PREVIEW_CARET_SIZE, 10.0);
        assert_eq!(PREVIEW_TITLE_TEXT.size, 12.0);
        assert_eq!(PREVIEW_TITLE_TEXT.weight, 600.0);
        assert_eq!(PREVIEW_CARD_WIDTH % 4.0, 0.0);
        assert_eq!(PREVIEW_TITLE_ROW % 4.0, 0.0);
        assert_eq!(PREVIEW_ICON % 4.0, 0.0);
        assert_eq!(PREVIEW_GRID_GAP % 4.0, 0.0);
        assert_eq!(PREVIEW_PADDING % 4.0, 0.0);
    }

    #[test]
    fn hypersearch_overlay_geometry_matches_the_spec() {
        assert_eq!(SEARCH_OVERLAY_WIDTH, 720.0);
        assert_eq!(SEARCH_OVERLAY_MAX_HEIGHT, 560.0);
        assert_eq!(SEARCH_OVERLAY_MIN_HEIGHT, 96.0);
        assert_eq!(SEARCH_OVERLAY_TOP, 120.0);
        assert_eq!(SEARCH_FOOTER, 32.0);
        assert_eq!(SEARCH_OVERLAY_FIELD_GAP % 4.0, 0.0);
        assert_eq!(SEARCH_OVERLAY_FIELD_HEIGHT % 4.0, 0.0);
        assert_eq!(SEARCH_OVERLAY_FIELD_PADDING % 4.0, 0.0);
    }

    #[test]
    fn timer_redesign_tokens_pin_the_compact_dial_and_stack() {
        assert_eq!(TIMER_DIAL_SIZE, 72.0);
        assert_eq!(TIMER_DIAL_TEXT.size, 18.0);
        assert_eq!(TIMER_DIAL_TEXT.weight, 600.0);
        assert_eq!(TIMER_DIAL_TEXT.family, TIMER_TEXT.family);
        assert_eq!(TIMER_CLOCK_TEXT.size, 18.0);
        assert_eq!(TIMER_CLOCK_TEXT.family, TIMER_TEXT.family);
        assert_eq!(TIMER_STACK_GAP, 6.0);
        assert_eq!(TIMER_DURATION_WIDTH, 112.0);
        assert_eq!(SHELF_DROP_HEIGHT, 64.0);
    }

    /// A pale custom accent (warm yellow) for ink-selection checks.
    const PALE_CUSTOM_ACCENT: Color = Color {
        r: 0.95,
        g: 0.86,
        b: 0.35,
        a: 1.0,
    };

    #[test]
    fn accent_ink_picks_the_more_legible_ink_for_light_and_dark_fills() {
        let dark = NOTHING_BODY;
        let light = NOTHING_TEXT;
        assert_eq!(
            accent_ink(NOTHING_ACCENT, dark, light),
            light,
            "the authored red keeps its light ink"
        );
        assert_eq!(
            accent_ink(PALE_CUSTOM_ACCENT, dark, light),
            dark,
            "a pale custom accent flips to dark ink"
        );
        assert!(contrast_ratio(light, dark) > 15.0);
        assert!((contrast_ratio(NOTHING_ACCENT, NOTHING_ACCENT) - 1.0).abs() < 1e-6);
        assert!(contrast_ratio(light, dark) >= contrast_ratio(dark, light));
    }

    #[test]
    fn accent_tone_keeps_the_default_exact_and_rotates_a_custom_hue() {
        let custom = crate::srgb8(0xF4, 0x3F, 0x5E);
        for (template, default) in [
            (HAZE_TEAL, HAZE_ACCENT),
            (HAZE_TEAL_HOVER, HAZE_ACCENT),
            (MATERIAL_PRIMARY_CONTAINER, MATERIAL_SECONDARY),
            (MATERIAL_ON_PRIMARY_CONTAINER, MATERIAL_SECONDARY),
        ] {
            assert_eq!(
                accent_tone(default, default, template),
                template,
                "the authored default accent returns the measured tone unchanged"
            );
            let rotated = accent_tone(custom, default, template);
            assert_ne!(rotated, template, "a custom hue moves the tone");
            assert_eq!(rotated.a, template.a, "alpha is preserved");
            let (_, _, template_l) = rgb_to_hsl(
                linear_to_srgb(template.r),
                linear_to_srgb(template.g),
                linear_to_srgb(template.b),
            );
            let (_, _, rotated_l) = rgb_to_hsl(
                linear_to_srgb(rotated.r),
                linear_to_srgb(rotated.g),
                linear_to_srgb(rotated.b),
            );
            assert!(
                (rotated_l - template_l).abs() < 0.02,
                "the tone keeps its lightness: {rotated_l} vs {template_l}"
            );
        }
    }

    #[test]
    fn round5_additive_island_and_overflow_tokens_pin_their_values() {
        assert_eq!(BAR_ISLAND_BATTERY_GLYPH_WIDTH, 23.0);
        assert_eq!(BAR_ISLAND_RIGHT_WIDTH_OVERFLOW, 320.0);
        assert_eq!(BAR_ISLAND_FULL_DISPLAY_OVERFLOW, 764.0);
        assert_eq!(M3E_ISLAND_RIGHT_WIDTH_OVERFLOW, 320.0);
        assert_eq!(M3E_ISLAND_FULL_DISPLAY_OVERFLOW, 732.0);
        assert_eq!(HAZE_ISLAND_RIGHT_WIDTH_OVERFLOW, 320.0);
        assert_eq!(HAZE_ISLAND_FULL_DISPLAY_OVERFLOW, 796.0);
        assert_eq!(TRAY_OVERFLOW_PANEL_WIDTH, 320.0);
        assert_eq!(TRAY_OVERFLOW_TARGET, 36.0);
        assert_eq!(TRAY_OVERFLOW_GLYPH, 24.0);
        assert_eq!(TRAY_OVERFLOW_ROW, 36.0);
        assert_eq!(TRAY_OVERFLOW_COLUMNS, 8);
        assert_eq!(TRAY_OVERFLOW_GRID_GAP, 4.0);
        assert_eq!(TRAY_OVERFLOW_PADDING, 8.0);
        assert_eq!(TRAY_OVERFLOW_CAPTION_WIDTH, 132.0);
        assert_eq!(TRAY_OVERFLOW_MAX_HEIGHT, 220.0);
        assert_eq!(TRAY_OVERFLOW_EMPTY_HEIGHT, 20.0);
        assert_eq!(TRAY_OVERFLOW_PLATE, 24.0);
        assert_eq!(TRAY_OVERFLOW_PLATE_RADIUS, 6.0);
        assert_eq!(TRAY_OVERFLOW_MONOGRAM_TEXT.size, 10.0);
        assert_eq!(TRAY_OVERFLOW_BODY_TEXT.size, 11.0);
        assert_eq!(TRAY_OVERFLOW_SCROLL_FADE, 12.0);
    }

    #[test]
    fn notch_overlay_bounds_cover_panel_overshoot_island_gap_and_shadow() {
        assert_eq!(NOTCH_OVERLAY_WIDTH, 528.0);
        assert_eq!(NOTCH_OVERLAY_HEIGHT, 272.0);
        // Damping 0.82 peaks at about 1.11% overshoot:
        // exp(-PI * 0.82 / sqrt(1 - 0.82^2)).
        let overshoot = 1.011_1_f32;
        let overshot_width = PANEL_WIDTH * overshoot;
        assert!(
            NOTCH_OVERLAY_WIDTH > overshot_width,
            "overlay width {NOTCH_OVERLAY_WIDTH} must clear the overshot panel {overshot_width}"
        );
        let overshot_bottom = PANEL_HEIGHT * overshoot + ISLAND_TOP_GAP;
        assert!(
            NOTCH_OVERLAY_HEIGHT > overshot_bottom,
            "overlay height {NOTCH_OVERLAY_HEIGHT} must clear the overshot island panel {overshot_bottom}"
        );
        let shadow_bottom =
            PANEL_HEIGHT + ISLAND_TOP_GAP + PANEL_DROP_SHADOW.y + PANEL_DROP_SHADOW.spread;
        assert!(
            NOTCH_OVERLAY_HEIGHT > shadow_bottom,
            "overlay height {NOTCH_OVERLAY_HEIGHT} must clear the contact shadow {shadow_bottom}"
        );
        for (label, actual, overlay) in [
            (
                "collapsed notch width",
                NOTCH_COLLAPSED_WIDTH,
                NOTCH_OVERLAY_WIDTH,
            ),
            (
                "collapsed notch height",
                NOTCH_COLLAPSED_HEIGHT,
                NOTCH_OVERLAY_HEIGHT,
            ),
            ("collapsed pill width", PILL_WIDTH, NOTCH_OVERLAY_WIDTH),
            (
                "collapsed pill height with island gap",
                PILL_HEIGHT + ISLAND_TOP_GAP,
                NOTCH_OVERLAY_HEIGHT,
            ),
        ] {
            assert!(
                actual < overlay,
                "{label} {actual} must stay inside the overlay bound {overlay}"
            );
        }
    }
}
