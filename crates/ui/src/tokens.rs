//! Design tokens for Openotch.
//!
//! Rune colours are linear sRGB with straight alpha, so each colour below is the
//! linear form of the documented sRGB hex value. Alpha is carried as-is.

use rune::tok::TextStyle;
use rune::{Color, Spring};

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

/// Hairline rim: `#EFEDE8` at 18% alpha.
pub const RIM: Color = Color {
    r: 0.863_157_2,
    g: 0.846_873_2,
    b: 0.806_952_3,
    a: 0.18,
};

/// Top of the shape's 1 px gradient rim: `#EFEDE8` at 22% alpha.
///
/// The rim runs from this warm edge at the top to [`RIM_BOTTOM`] at the
/// bottom, so the surface reads as a lit object instead of a flat rectangle.
pub const RIM_TOP: Color = Color {
    r: 0.863_157_2,
    g: 0.846_873_2,
    b: 0.806_952_3,
    a: 0.22,
};

/// Bottom of the shape's 1 px gradient rim: `#EFEDE8` at 4% alpha.
pub const RIM_BOTTOM: Color = Color {
    r: 0.863_157_2,
    g: 0.846_873_2,
    b: 0.806_952_3,
    a: 0.04,
};

/// The 1 px top lip drawn inside the rim: `#EFEDE8` at 28% alpha.
pub const TOP_LIP: Color = Color {
    r: 0.863_157_2,
    g: 0.846_873_2,
    b: 0.806_952_3,
    a: 0.28,
};

/// The one analytic outer shadow under the shape: black at 35% alpha.
pub const SHAPE_SHADOW: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 0.35,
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

/// The faint fill behind a dashed empty card: `#0B0B0C` at 28% alpha.
pub const DASH_FILL: Color = Color {
    r: 0.003_346_5,
    g: 0.003_346_5,
    b: 0.003_676_5,
    a: 0.28,
};

/// Progress and slider tracks: primary text `#EFEDE8` at 12% alpha.
pub const TRACK: Color = Color {
    r: 0.863_157_2,
    g: 0.846_873_2,
    b: 0.806_952_3,
    a: 0.12,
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

/// The blue semantic accent: `#5AA9FF` in sRGB / `0.1022, 0.3968, 1.0000` linear.
pub const ACCENT_BLUE: Color = Color {
    r: 0.102_241_7,
    g: 0.396_755_2,
    b: 1.0,
    a: 1.0,
};

/// The purple semantic accent: `#B57BFF` in sRGB / `0.4621, 0.1981, 1.0000` linear.
pub const ACCENT_PURPLE: Color = Color {
    r: 0.462_077,
    g: 0.198_069_3,
    b: 1.0,
    a: 1.0,
};

/// The green semantic accent: `#53D769` in sRGB / `0.0865, 0.6795, 0.1413` linear.
pub const ACCENT_GREEN: Color = Color {
    r: 0.086_500_5,
    g: 0.679_542_5,
    b: 0.141_263_3,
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

/// Width of the separate settings window in points.
pub const SETTINGS_WIDTH: f32 = 520.0;
/// Height of the separate settings window in points.
///
/// The Window section now carries launch, reserve, capture and monitor rows
/// before About; 468 stays exact by tightening the outer padding and section gap.
pub const SETTINGS_HEIGHT: f32 = 468.0;
/// Outer padding of the settings window in points.
pub const SETTINGS_PADDING: f32 = 20.0;
/// Vertical gap between settings sections in points.
pub const SETTINGS_SECTION_GAP: f32 = 16.0;
/// Gap between a settings section label and its first row, in points.
pub const SETTINGS_LABEL_GAP: f32 = 4.0;
/// Minimum height of one settings row in points.
pub const SETTINGS_ROW_HEIGHT: f32 = 40.0;
/// Gap between a settings row's title and its description, in points.
pub const SETTINGS_ROW_TEXT_GAP: f32 = 2.0;
/// Gap between a settings row's text and its right-aligned control, in points.
pub const SETTINGS_ROW_CONTROL_GAP: f32 = 12.0;
/// Size of the settings header's brand tile in points.
pub const SETTINGS_BRAND_SIZE: f32 = 36.0;
/// Corner radius of the settings header brand tile in points.
pub const SETTINGS_BRAND_RADIUS: f32 = 10.0;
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

/// Vertical offset of the shape's analytic outer shadow in points.
pub const SHAPE_SHADOW_Y: f32 = 8.0;
/// Blur radius of the shape's analytic outer shadow in points.
pub const SHAPE_SHADOW_BLUR: f32 = 24.0;

/// Delay before a hover opens the shape, in milliseconds.
pub const HOVER_OPEN_DELAY_MS: u64 = 120;
/// Delay before a hover that left collapses the shape, in milliseconds.
pub const HOVER_LEAVE_DELAY_MS: u64 = 250;
/// Width of the rim hairline in points.
pub const RIM_WIDTH: f32 = 1.0;
/// Vertical gap between the open notch's text lines in points.
pub const CONTENT_GAP: f32 = 8.0;
/// Gap between the panel's rail and content card in points.
pub const PANEL_GAP: f32 = 6.0;
/// Gap between lines inside a raised panel card in points.
pub const CARD_GAP: f32 = 8.0;

/// The large countdown value in the open panel: 30 pt Geist Mono at 600 weight.
///
/// The ring is 112 pt across with a 3 pt stroke, so the ~90 pt `25:00` line
/// keeps a clear margin inside the ring at the 500 x 250 panel size.
pub const TIMER_TEXT: TextStyle = TextStyle::new(30.0, 600.0).mono();

/// The large calculator value: 34 pt Geist Mono at 600 weight, so the keypad
/// display stays legible without inheriting the timer's ring-fitted size.
pub const CALC_VALUE_TEXT: TextStyle = TextStyle::new(34.0, 600.0).mono();

/// The type scale's display line: 22 pt at 650 weight.
pub const DISPLAY_TEXT: TextStyle = TextStyle::new(22.0, 650.0);
/// The type scale's title line: 16 pt at 600 weight.
pub const TITLE_TEXT: TextStyle = TextStyle::new(16.0, 600.0);
/// The collapsed clock: 14 pt Geist Mono at 600 weight, tabular so digits do not jitter.
pub const CLOCK_TEXT: TextStyle = TextStyle::new(14.0, 600.0).mono();
/// The now-playing track title: 20 pt at 650 weight.
pub const MEDIA_TITLE_TEXT: TextStyle = TextStyle::new(20.0, 650.0);

/// A short card title: 14 pt at 650 weight.
pub const CARD_TITLE_TEXT: TextStyle = TextStyle::new(14.0, 650.0);
/// A panel title: 16 pt at 600 weight.
pub const PANEL_TITLE_TEXT: TextStyle = TITLE_TEXT;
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

/// Padding inside the open panel in points.
pub const PANEL_PADDING: f32 = 12.0;
/// Corner radius of the raised content card in points.
///
/// The card is concentric with the 22 pt panel edge: 22 - 12 pt padding = 10.
pub const CARD_RADIUS: f32 = 10.0;
/// Inner padding of the raised content card in points.
pub const CARD_PADDING: f32 = 12.0;
/// Reduced vertical inner padding for the calculator card, which needs every
/// point of the five-key-row height inside the 250 pt panel.
pub const CARD_PADDING_TIGHT: f32 = 8.0;
/// Width of the card's outline hairline in points.
pub const CARD_BORDER_WIDTH: f32 = 1.0;

/// Width of one icon-only tab button in points.
pub const TAB_BUTTON_WIDTH: f32 = 40.0;
/// Height of one icon-only tab button in points: the 36 pt hit target.
pub const TAB_BUTTON_HEIGHT: f32 = 36.0;
/// Horizontal gap between tab buttons in points.
pub const TAB_GAP: f32 = 6.0;
/// Size of an icon inside a tab or icon-only button in points.
pub const ICON_SIZE: f32 = 18.0;
/// Diameter of the selected-tab dot in points.
pub const TAB_DOT_SIZE: f32 = 3.0;
/// Distance from the tab button's bottom edge to the selected dot in points.
pub const TAB_DOT_BOTTOM: f32 = 2.0;
/// Gap between a tab glyph and its dot in points.
pub const TAB_DOT_GAP: f32 = 2.0;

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
/// Height of a hairline separator in points.
pub const SEPARATOR_HEIGHT: f32 = 1.0;

/// Diameter of the timer ring in points. The 112 pt box leaves the 30 pt
/// countdown a clear margin inside the 3 pt cyan stroke.
pub const TIMER_RING_SIZE: f32 = 112.0;
/// Stroke width of the timer ring in points.
pub const TIMER_RING_WIDTH: f32 = 3.0;

/// Width of the media progress track in points (the card's text column).
pub const MEDIA_PROGRESS_WIDTH: f32 = 376.0;
/// Size of the media album-art placeholder in points.
pub const MEDIA_ART_SIZE: f32 = 64.0;
/// Corner radius of the media album-art placeholder in points.
pub const MEDIA_ART_RADIUS: f32 = 12.0;
/// Glyph size inside the media album-art placeholder in points.
pub const MEDIA_ART_GLYPH: f32 = 28.0;

/// Corner radius of a system or controls tile in points.
pub const TILE_RADIUS: f32 = 10.0;
/// Inner padding of a system or controls tile in points.
pub const TILE_PADDING: f32 = 12.0;
/// Gap between a tile's header and its value in points.
pub const TILE_GAP: f32 = 8.0;

/// Width of the vertical volume track in the Controls tab, in points.
pub const VOLUME_TRACK_WIDTH: f32 = 40.0;
/// Height of the vertical volume track in the Controls tab, in points.
pub const VOLUME_TRACK_HEIGHT: f32 = 74.0;
/// Corner radius of the vertical volume track in points.
pub const VOLUME_TRACK_RADIUS: f32 = 10.0;
/// The master-volume scale's maximum, so a 0-100 percent value maps to a fill.
pub const VOLUME_MAX_PERCENT: f32 = 100.0;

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
/// Corner radius of a clipboard list row in points.
pub const LIST_ROW_RADIUS: f32 = 10.0;
/// Corner radius of a clipboard list chip in points.
pub const CHIP_RADIUS: f32 = 6.0;

/// Opaque white for the notification-area tray glyph, as straight RGBA bytes.
///
/// The tray icon is a monochrome system glyph, not a surface colour, so it is
/// kept here beside the other raw design values instead of in app code.
pub const TRAY_ICON_RGBA: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];
