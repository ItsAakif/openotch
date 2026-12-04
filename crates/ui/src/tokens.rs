//! Design tokens for Openotch.
//!
//! Rune colours are linear sRGB with straight alpha, so each colour below is the
//! linear form of the documented sRGB hex value. Alpha is carried as-is.

use rune::Color;
use rune::tok::TextStyle;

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
/// Four rows in the Window section (launch, reserve, capture, then About) need
/// 468: the older 420 clipped the About row once capture exclusion was added.
pub const SETTINGS_HEIGHT: f32 = 468.0;
/// Outer padding of the settings window in points.
pub const SETTINGS_PADDING: f32 = 24.0;
/// Vertical gap between settings sections in points.
pub const SETTINGS_SECTION_GAP: f32 = 24.0;

/// Top gap for the Notch, which sits flush with the display edge, in points.
pub const NOTCH_TOP_GAP: f32 = 0.0;
/// Top gap for the floating Island in points.
pub const ISLAND_TOP_GAP: f32 = 6.0;

/// Delay before a hover opens the shape, in milliseconds.
pub const HOVER_OPEN_DELAY_MS: u64 = 120;
/// Delay before a hover that left collapses the shape, in milliseconds.
pub const HOVER_LEAVE_DELAY_MS: u64 = 250;
/// Width of the rim hairline in points.
pub const RIM_WIDTH: f32 = 1.0;
/// Vertical gap between the open notch's text lines in points.
pub const CONTENT_GAP: f32 = 8.0;

/// The large countdown value in the open panel: 34 pt at 600 weight.
pub const TIMER_TEXT: TextStyle = TextStyle::new(34.0, 600.0);

/// The large calculator value: the same hero scale as the timer, so the digits
/// stay legible without inventing a new type size.
pub const CALC_VALUE_TEXT: TextStyle = TIMER_TEXT;

/// Width of the calculator keypad column in points. The rest of the pane is the
/// display; the four columns then divide this width evenly.
pub const CALC_KEYPAD_WIDTH: f32 = 220.0;
/// Gap between calculator keys in points. A 4 pt gap keeps all five 32 pt rows
/// inside the 178 pt pane below the tab rail.
pub const CALC_KEY_GAP: f32 = 4.0;

/// The media position/duration line: 13 pt at 600 weight, tabular-feeling.
pub const MEDIA_TIME_TEXT: TextStyle = TextStyle::new(13.0, 600.0);

/// Corner radius of inline controls (buttons) in points.
pub const CONTROL_RADIUS: f32 = 8.0;
/// Padding inside inline controls in points.
pub const CONTROL_PADDING: f32 = 8.0;
/// Minimum height of an inline control in points: the design floor for a hit target.
pub const CONTROL_HEIGHT: f32 = 32.0;

/// Padding inside the open panel in points.
pub const PANEL_PADDING: f32 = 16.0;
/// Width of one icon-only tab button in points.
pub const TAB_BUTTON_WIDTH: f32 = 40.0;
/// Height of one icon-only tab button in points.
pub const TAB_BUTTON_HEIGHT: f32 = 32.0;
/// Horizontal gap between tab buttons in points.
pub const TAB_GAP: f32 = 8.0;
/// Size of an icon inside a tab or icon-only button in points.
pub const ICON_SIZE: f32 = 18.0;
/// Height of one label/value row in the panel in points.
pub const ROW_HEIGHT: f32 = 36.0;
/// Height of one clipboard list row in points.
pub const LIST_ROW_HEIGHT: f32 = 28.0;
/// Vertical gap between clipboard list rows in points.
pub const LIST_ROW_GAP: f32 = 4.0;
/// Corner radius of a clipboard list chip in points.
pub const CHIP_RADIUS: f32 = 6.0;

/// Opaque white for the notification-area tray glyph, as straight RGBA bytes.
///
/// The tray icon is a monochrome system glyph, not a surface colour, so it is
/// kept here beside the other raw design values instead of in app code.
pub const TRAY_ICON_RGBA: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];
