//! Design tokens for the Stage 0 overlay.
//!
//! Rune colours are linear sRGB with straight alpha, so each colour below is the
//! linear form of the documented sRGB hex value. Alpha is carried as-is.

use rune::Color;

/// Base surface behind the notch content: `#0B0B0C` in sRGB.
pub const SURFACE_BASE: Color = Color {
    r: 0.003_346_5,
    g: 0.003_346_5,
    b: 0.003_676_5,
    a: 1.0,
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

/// Hairline rim: `#EFEDE8` at 18% alpha.
pub const RIM: Color = Color {
    r: 0.863_157_2,
    g: 0.846_873_2,
    b: 0.806_952_3,
    a: 0.18,
};

/// Width of the closed pill in points.
pub const PILL_WIDTH: f32 = 168.0;
/// Height of the closed pill in points.
pub const PILL_HEIGHT: f32 = 40.0;
/// Corner radius of the closed pill in points.
pub const PILL_RADIUS: f32 = 20.0;

/// Width of the open panel in points.
pub const PANEL_WIDTH: f32 = 680.0;
/// Height of the open panel in points.
pub const PANEL_HEIGHT: f32 = 360.0;
/// Corner radius of the open panel in points.
pub const PANEL_RADIUS: f32 = 26.0;

/// Gap kept between the notch and the display edge in points.
pub const EDGE_GAP: f32 = 6.0;
/// Width of the rim hairline in points.
pub const RIM_WIDTH: f32 = 1.0;
/// Vertical gap between the open notch's text lines in points.
pub const CONTENT_GAP: f32 = 8.0;
