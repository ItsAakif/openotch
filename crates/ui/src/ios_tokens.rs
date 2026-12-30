//! Neutral frosted-glass tokens for the iOS panel skin.
//!
//! The iOS shell paints on the translucent dark glass body, so a saturated
//! semantic tint on an icon chip, key fill or empty-state plate reads as an
//! opaque sticker. These values swap those washes for translucent neutral glass
//! and secondary ink while leaving the live accent for genuine state: an active
//! toggle, a selected chip and progress. Every other theme keeps its owned
//! tinted chips byte-for-byte through the helpers below.

use rune::Color;

use crate::theme::Theme;
use crate::tokens;

/// Alpha of a neutral frosted-glass icon-chip fill on the iOS panel: bone at 12%.
pub const IOS_GLASS_CHIP_ALPHA: f32 = 0.12;

/// Neutral frosted-glass icon-chip fill: primary text at [`IOS_GLASS_CHIP_ALPHA`].
pub const IOS_GLASS_CHIP_FILL: Color = Color {
    r: tokens::TEXT_PRIMARY.r,
    g: tokens::TEXT_PRIMARY.g,
    b: tokens::TEXT_PRIMARY.b,
    a: IOS_GLASS_CHIP_ALPHA,
};

/// Alpha of an iOS operator-key fill: bone at 12%.
pub const IOS_KEY_ACTION_ALPHA: f32 = 0.12;

/// Alpha of the iOS primary (`=`) key fill: bone at 22%.
pub const IOS_KEY_PRIMARY_ALPHA: f32 = 0.22;

/// Neutral action-key fill on the iOS calculator keypad.
pub const IOS_KEY_ACTION_FILL: Color = Color {
    r: tokens::TEXT_PRIMARY.r,
    g: tokens::TEXT_PRIMARY.g,
    b: tokens::TEXT_PRIMARY.b,
    a: IOS_KEY_ACTION_ALPHA,
};

/// Soft neutral highlight for the iOS primary (`=`) key.
pub const IOS_KEY_PRIMARY_FILL: Color = Color {
    r: tokens::TEXT_PRIMARY.r,
    g: tokens::TEXT_PRIMARY.g,
    b: tokens::TEXT_PRIMARY.b,
    a: IOS_KEY_PRIMARY_ALPHA,
};

/// The icon-chip fill for `tint`: neutral glass on iOS, the accent wash elsewhere.
#[must_use]
pub fn chip_fill(theme: Theme, tint: Color) -> Color {
    if theme == Theme::Ios {
        IOS_GLASS_CHIP_FILL
    } else {
        tint.alpha(tokens::CHIP_TINT_ALPHA)
    }
}

/// The tint or its iOS neutral replacement: `tint` off iOS, `neutral` on iOS.
#[must_use]
pub fn neutral_tint(theme: Theme, tint: Color, neutral: Color) -> Color {
    if theme == Theme::Ios { neutral } else { tint }
}

/// The glyph ink inside an icon chip: the tint off iOS, `neutral` on iOS.
#[must_use]
pub fn chip_glyph(theme: Theme, tint: Color, neutral: Color) -> Color {
    neutral_tint(theme, tint, neutral)
}

/// The visual role of one calculator key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalcKeyRole {
    /// A digit, decimal point or edit key.
    Digit,
    /// An operator or clear/sign/percent action key.
    Action,
    /// The primary `=` key.
    Primary,
}

/// The `(fill, ink)` of a calculator key: neutral glass on iOS, the
/// accent-tinted keypad on every other theme.
#[must_use]
pub fn calc_key_colors(
    theme: Theme,
    role: CalcKeyRole,
    accent: Color,
    ink: Color,
) -> (Color, Color) {
    if theme != Theme::Ios {
        return match role {
            CalcKeyRole::Primary => (accent, ink),
            CalcKeyRole::Action => (accent.alpha(tokens::CHIP_TINT_ALPHA), accent),
            CalcKeyRole::Digit => (tokens::SURFACE_HOVER, tokens::TEXT_PRIMARY),
        };
    }
    match role {
        CalcKeyRole::Primary => (IOS_KEY_PRIMARY_FILL, tokens::TEXT_PRIMARY),
        CalcKeyRole::Action => (IOS_KEY_ACTION_FILL, tokens::TEXT_PRIMARY),
        CalcKeyRole::Digit => (tokens::GLASS_HOVER, tokens::TEXT_PRIMARY),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ios_chip_fill_is_neutral_glass_and_other_themes_keep_their_tint() {
        let accent = tokens::ACCENT_BLUE;
        let ios = chip_fill(Theme::Ios, accent);
        assert_eq!(ios, IOS_GLASS_CHIP_FILL);
        assert!((ios.a - IOS_GLASS_CHIP_ALPHA).abs() < 1e-6);
        assert!((ios.r - tokens::TEXT_PRIMARY.r).abs() < 1e-6);
        assert!((ios.g - tokens::TEXT_PRIMARY.g).abs() < 1e-6);
        assert!((ios.b - tokens::TEXT_PRIMARY.b).abs() < 1e-6);
        for theme in [Theme::Material, Theme::Haze, Theme::Nthing] {
            let other = chip_fill(theme, accent);
            assert_eq!((other.r, other.g, other.b), (accent.r, accent.g, accent.b));
            assert!((other.a - tokens::CHIP_TINT_ALPHA).abs() < 1e-6);
        }
    }

    #[test]
    fn chip_glyph_only_neutralizes_on_ios() {
        let tint = tokens::ACCENT_AMBER;
        let neutral = tokens::TEXT_SECONDARY;
        assert_eq!(chip_glyph(Theme::Ios, tint, neutral), neutral);
        assert_eq!(neutral_tint(Theme::Ios, tint, neutral), neutral);
        for theme in [Theme::Material, Theme::Haze, Theme::Nthing] {
            assert_eq!(chip_glyph(theme, tint, neutral), tint);
            assert_eq!(neutral_tint(theme, tint, neutral), tint);
        }
    }

    #[test]
    fn calc_key_colors_neutralize_ios_and_keep_the_other_keypads() {
        let accent = tokens::ACCENT_CYAN;
        let ink = tokens::PILL_INK;
        let (digit_fill, digit_ink) = calc_key_colors(Theme::Ios, CalcKeyRole::Digit, accent, ink);
        assert_eq!(digit_fill, tokens::GLASS_HOVER);
        assert_eq!(digit_ink, tokens::TEXT_PRIMARY);
        for (role, want_fill) in [
            (CalcKeyRole::Action, IOS_KEY_ACTION_FILL),
            (CalcKeyRole::Primary, IOS_KEY_PRIMARY_FILL),
        ] {
            let (fill, color) = calc_key_colors(Theme::Ios, role, accent, ink);
            assert_eq!(fill, want_fill, "{role:?} iOS fill");
            assert_eq!(color, tokens::TEXT_PRIMARY, "{role:?} iOS ink");
            assert_eq!(fill.r, tokens::TEXT_PRIMARY.r, "{role:?} stays neutral");
            assert_eq!(fill.g, tokens::TEXT_PRIMARY.g, "{role:?} stays neutral");
            assert_eq!(fill.b, tokens::TEXT_PRIMARY.b, "{role:?} stays neutral");
        }
        assert!((IOS_KEY_PRIMARY_FILL.a - IOS_KEY_PRIMARY_ALPHA).abs() < 1e-6);
        assert!((IOS_KEY_ACTION_FILL.a - IOS_KEY_ACTION_ALPHA).abs() < 1e-6);

        for theme in [Theme::Material, Theme::Haze, Theme::Nthing] {
            let (fill, color) = calc_key_colors(theme, CalcKeyRole::Primary, accent, ink);
            assert_eq!((fill, color), (accent, ink));
            let (fill, color) = calc_key_colors(theme, CalcKeyRole::Action, accent, ink);
            assert_eq!((fill.r, fill.g, fill.b), (accent.r, accent.g, accent.b));
            assert!((fill.a - tokens::CHIP_TINT_ALPHA).abs() < 1e-6);
            assert_eq!(color, accent);
            let (fill, color) = calc_key_colors(theme, CalcKeyRole::Digit, accent, ink);
            assert_eq!((fill, color), (tokens::SURFACE_HOVER, tokens::TEXT_PRIMARY));
        }
    }
}
