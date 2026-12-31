//! Neutral frosted-glass tokens for the Haze skin.
//!
//! Haze is a neutral charcoal glass theme: near-black neutral surfaces, white
//! alpha cards, hairlines and text. The accent is never hardcoded here; every
//! active state, slider and selection reads the live theme accent from the
//! state palette, so a Windows or custom accent flows through unchanged.

use rune::Color;
use rune::tok::TextStyle;

/// Top rim light over the Haze glass: white at 20%.
pub const RIM_TOP: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.20,
};

/// Bottom rim light over the Haze glass: white at 6%.
pub const RIM_BOTTOM: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.06,
};

/// Translucent glass card fill over the Haze surface: white at 6.5%.
pub const GLASS_CARD: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.065,
};

/// Stronger glass fill for a selected or raised card: white at 12%.
pub const GLASS_CARD_STRONG: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.12,
};

/// Translucent glass tile fill: white at 7.5%.
pub const GLASS_TILE: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.075,
};

/// Hovered glass tile fill: white at 13%.
pub const GLASS_TILE_HOVER: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.13,
};

/// Translucent glass row fill: white at 6%.
pub const GLASS_ROW: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.06,
};

/// Hovered glass row fill: white at 11%.
pub const GLASS_ROW_HOVER: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.11,
};

/// Hairline over the Haze glass: white at 11%.
pub const HAIRLINE: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.11,
};

/// Authored Haze glass fill: `#1C1C1E` at 60%.
///
/// Haze never requests Rune's host Acrylic: the same translucent neutral tint
/// paints in native and headless runs with the rim, sheen and shadows.
pub const HAZE_GLASS_TINT: Color = Color {
    r: 0.011_612_2,
    g: 0.011_612_2,
    b: 0.012_983_0,
    a: 0.60,
};

/// Haze glass fallback fill: the same `#1C1C1E` at 60%.
///
/// Kept as the surface fill for `glass_surface` when a recipe has no host
/// material, so native and headless Haze surfaces are identical.
pub const HAZE_GLASS_FALLBACK: Color = Color {
    r: 0.011_612_2,
    g: 0.011_612_2,
    b: 0.012_983_0,
    a: 0.60,
};

/// Top rim light over the Haze glass: white at 20%.
pub const HAZE_GLASS_RIM_TOP: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.20,
};

/// Bottom rim light over the Haze glass: white at 6%.
pub const HAZE_GLASS_RIM_BOTTOM: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.06,
};

/// Top-lit Haze glass sheen: white at 10%, fading to clear.
pub const HAZE_GLASS_SHEEN: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.10,
};

/// Haze island hover wash: white at 8%.
pub const ISLAND_HOVER: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.08,
};

/// Haze island press wash: white at 12%.
pub const ISLAND_PRESS: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.12,
};

/// Haze island drag wash: white at 10%.
pub const ISLAND_DRAG: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.10,
};

/// Haze island search field and icon fill: white at 7%.
pub const ISLAND_FIELD: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.07,
};

/// Alpha of the accent wash on an open or foreground Haze island target.
pub const ISLAND_FOCUS_ALPHA: f32 = 0.22;

/// Empty slider track over the Haze glass: white at 16%.
pub const TRACK: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.16,
};

/// Ink on the live accent: the shared dark pill ink token.
pub const ON_ACCENT: Color = crate::tokens::PILL_INK;

/// Primary text and glyphs on the Haze glass: white at 94%.
pub const TEXT_PRIMARY: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.94,
};

/// Secondary text and muted labels: white at 63%.
pub const TEXT_SECONDARY: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.63,
};

/// Muted captions and inactive glyphs: white at 50%.
pub const TEXT_MUTED: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.50,
};

/// Disabled captions and faint units: white at 35%.
pub const TEXT_FAINT: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.35,
};

/// The hover step for the live accent: a lightened copy of `accent`.
#[must_use]
pub fn accent_hover(accent: Color) -> Color {
    crate::tokens::lighten(accent, 0.12)
}

/// The translucent accent wash used behind selected rows and drag tints.
#[must_use]
pub fn accent_wash(accent: Color) -> Color {
    accent.alpha(0.18)
}

/// Glass card corner radius in points.
pub const CARD_RADIUS: f32 = 16.0;
/// Quick tile corner radius in points.
pub const TILE_RADIUS: f32 = 14.0;
/// List row and chip corner radius in points.
pub const ROW_RADIUS: f32 = 12.0;
/// Fully rounded pill radius in points.
pub const PILL_RADIUS: f32 = 20.0;

/// Haze Controls-card pill slider height in points.
pub const SLIDER_PILL_HEIGHT: f32 = 24.0;
/// Haze Controls-card pill slider corner radius in points.
pub const SLIDER_PILL_RADIUS: f32 = SLIDER_PILL_HEIGHT / 2.0;
/// Round card header chip diameter in points.
pub const CHIP_DIAMETER: f32 = 26.0;
/// Glyph size inside a round header chip in points.
pub const CHIP_GLYPH: f32 = 14.0;
/// Glyph size inside a quick tile in points.
pub const TILE_GLYPH: f32 = 18.0;
/// Gap between a tile button and its label in points.
pub const TILE_LABEL_GAP: f32 = 3.0;
/// Height of a quick tile's label line in points.
pub const TILE_LABEL_HEIGHT: f32 = 14.0;
/// Gap between the two tile rows in points.
pub const TILE_ROW_GAP: f32 = 8.0;
/// Gap between the two left-column cards and the footer in points.
pub const CARD_STACK_GAP: f32 = 6.0;
/// Horizontal gap between the left column and the tile grid in points.
pub const COLUMN_GAP: f32 = 12.0;
/// Horizontal gap between tiles in points.
pub const TILE_GAP: f32 = 8.0;
/// Width of the left slider column in the Controls tab in points.
pub const LEFT_COLUMN_WIDTH: f32 = 200.0;
/// Height of a Controls quick tile button in points.
pub const TILE_HEIGHT: f32 = 54.0;
/// Height of the Volume card in the Controls tab in points.
pub const VOLUME_CARD_HEIGHT: f32 = 80.0;
/// Height of the Brightness card in the Controls tab in points.
pub const BRIGHTNESS_CARD_HEIGHT: f32 = 60.0;
/// Height of the footer battery and gear row in points.
pub const FOOTER_HEIGHT: f32 = 20.0;
/// Inner padding of a glass card in points.
pub const CARD_PADDING: f32 = 6.0;
/// Height of a card's header row in points.
pub const CARD_HEADER_HEIGHT: f32 = 20.0;
/// Gap between rows inside a glass card in points.
pub const CARD_ROW_GAP: f32 = 3.0;
/// Height of the output-device row inside the Volume card in points.
pub const OUTPUT_ROW_HEIGHT: f32 = 18.0;

/// Card and control title type.
pub const TITLE_TEXT: TextStyle = TextStyle::new(12.5, 700.0);
/// Tabular value type for sliders and battery percentage.
pub const VALUE_TEXT: TextStyle = TextStyle::new(11.5, 600.0).mono();
/// Tile label and caption type.
pub const LABEL_TEXT: TextStyle = TextStyle::new(11.5, 500.0);
/// Small meta and caption type.
pub const CAPTION_TEXT: TextStyle = TextStyle::new(10.5, 500.0);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_glass_palette_is_neutral_and_translucent() {
        const {
            assert!((GLASS_CARD.a - 0.065).abs() < 0.001);
            assert!(GLASS_CARD.a < GLASS_CARD_STRONG.a);
            assert!((GLASS_CARD_STRONG.a - 0.12).abs() < 0.01);
            assert!(GLASS_TILE.a < GLASS_TILE_HOVER.a);
            assert!(HAIRLINE.a > 0.0 && HAIRLINE.a < 0.2);
            assert!(TEXT_PRIMARY.a > TEXT_SECONDARY.a);
            assert!(TEXT_SECONDARY.a > TEXT_MUTED.a);
            assert!(TEXT_MUTED.a > TEXT_FAINT.a);
            assert!((HAZE_GLASS_TINT.a - 0.60).abs() < 0.001);
            assert!((HAZE_GLASS_FALLBACK.a - 0.60).abs() < 0.001);
            assert!(HAZE_GLASS_FALLBACK.a < 1.0);
            assert!(HAZE_GLASS_TINT.r == HAZE_GLASS_TINT.g);
            assert!(ISLAND_HOVER.a < 0.5 && ISLAND_PRESS.a < 0.5);
            assert!(ISLAND_FIELD.a < 0.5 && ISLAND_DRAG.a < 0.5);
            assert!(ISLAND_FOCUS_ALPHA < 0.5);
            assert!(HAZE_GLASS_RIM_TOP.a > HAZE_GLASS_RIM_BOTTOM.a);
            assert!(HAZE_GLASS_SHEEN.a > 0.0 && HAZE_GLASS_SHEEN.a < 1.0);
        }
    }

    #[test]
    fn the_accent_helpers_follow_the_given_accent() {
        let accent = crate::srgb8(0xC8, 0x5A, 0x3C);
        assert_eq!(ON_ACCENT, crate::tokens::PILL_INK);
        let hover = accent_hover(accent);
        assert!(hover.r >= accent.r && hover.g >= accent.g && hover.b >= accent.b);
        let wash = accent_wash(accent);
        assert_eq!(wash.a, 0.18);
        assert_eq!(wash.r, accent.r);
    }
}
