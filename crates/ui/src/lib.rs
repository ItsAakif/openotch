//! Openotch's UI facade.
//!
//! This is the only crate that names `rune`; every crate above it depends on the
//! re-export here. Tokens, bundled fonts and the icon catalog live beside the
//! facade so no slice or app carries raw colours, radii, spacing or SVG bodies.

pub use rune;
pub mod art;
pub mod components;
pub mod fonts;
pub mod glass;
pub mod haze_tokens;
pub mod icons;
pub mod icons_haze;
pub mod icons_ios;
pub mod icons_material;
pub mod icons_ms;
pub mod icons_nothing;
pub mod ios_tokens;
pub mod settings_tokens;
pub mod slider;
pub mod theme;
pub mod tokens;

use rune::Color;
use rune::color::srgb_decode;

/// Convert an 8-bit sRGB colour to Rune's linear-sRGB [`Color`].
///
/// Platform code reports raw accent bytes; app and shell code pass them through
/// this helper so no caller hand-converts the gamma curve.
#[must_use]
pub fn srgb8(r: u8, g: u8, b: u8) -> Color {
    Color {
        r: srgb_decode(f32::from(r) / 255.0),
        g: srgb_decode(f32::from(g) / 255.0),
        b: srgb_decode(f32::from(b) / 255.0),
        a: 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::srgb8;
    use crate::tokens;

    #[test]
    fn srgb8_decodes_bytes_into_linear_channels() {
        let black = srgb8(0, 0, 0);
        assert!(black.r.abs() < 1e-6 && black.g.abs() < 1e-6 && black.b.abs() < 1e-6);
        assert_eq!(black.a, 1.0);

        let white = srgb8(255, 255, 255);
        assert!((white.r - 1.0).abs() < 1e-6);
        assert!((white.g - 1.0).abs() < 1e-6);
        assert!((white.b - 1.0).abs() < 1e-6);

        let cyan = srgb8(0x5B, 0xD7, 0xE8);
        for (got, want) in [
            (cyan.r, tokens::ACCENT_CYAN.r),
            (cyan.g, tokens::ACCENT_CYAN.g),
            (cyan.b, tokens::ACCENT_CYAN.b),
        ] {
            assert!((got - want).abs() < 1e-4, "channel {got} != token {want}");
        }
    }
}
