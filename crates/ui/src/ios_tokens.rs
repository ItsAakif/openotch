//! Neutral frosted-glass tokens for the iOS panel skin.
//!
//! The iOS shell paints on the translucent dark glass body, so a saturated
//! semantic tint on an icon chip, key fill or empty-state plate reads as an
//! opaque sticker. These values swap those washes for translucent neutral glass
//! and secondary ink while leaving the live accent for genuine state: an active
//! toggle, a selected chip and progress. Every other theme keeps its owned
//! tinted chips byte-for-byte through the helpers below.

use rune::{Color, Shadow};

use crate::theme::Theme;
use crate::tokens;

/// iOS Liquid Glass translucent tint: `#0E121C` at 36%.
pub const IOS_GLASS_TINT: Color = Color {
    r: 0.004_391_4,
    g: 0.006_048_8,
    b: 0.011_612_2,
    a: 0.36,
};

/// Top of the iOS dock glass gradient: `#1C2026` at 62%.
pub const IOS_GLASS_GRADIENT_TOP: Color = Color {
    r: 0.011_612_2,
    g: 0.014_443_8,
    b: 0.019_382_4,
    a: 0.62,
};

/// Bottom of the iOS dock glass gradient: `#0E1116` at 72%.
pub const IOS_GLASS_GRADIENT_BOTTOM: Color = Color {
    r: 0.004_391_4,
    g: 0.005_605_4,
    b: 0.008_023_2,
    a: 0.72,
};

/// Dense iOS glass fallback when the host cannot blur behind the window:
/// `#0E121C` at 60%.
pub const IOS_GLASS_FALLBACK: Color = Color {
    r: 0.004_391_4,
    g: 0.006_048_8,
    b: 0.011_612_2,
    a: 0.60,
};

/// iOS glass rim at the top edge: white at 24%.
pub const IOS_GLASS_RIM_TOP: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.24,
};

/// iOS glass rim at the bottom edge: white at 10%.
pub const IOS_GLASS_RIM_BOTTOM: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.10,
};

/// iOS glass top sheen: white at 10%, fading to clear over the top 35%.
pub const IOS_GLASS_SHEEN: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.10,
};

/// iOS glass inset top highlight: white at 28%.
pub const IOS_GLASS_HIGHLIGHT: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.28,
};

/// iOS glass drop shadow: 0 10 28 rgba(0, 0, 0, 0.34).
pub const IOS_GLASS_SHADOW: Shadow = Shadow {
    x: 0.0,
    y: 10.0,
    blur: 28.0,
    spread: 0.0,
    inset: false,
    color: Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.34,
    },
};

/// Default iOS glass surface corner radius: 22 pt.
pub const IOS_GLASS_RADIUS: f32 = 22.0;
/// iOS Glass material tint blend opacity.
pub const IOS_GLASS_TINT_OPACITY: f32 = 0.12;
/// iOS Glass material luminosity opacity.
pub const IOS_GLASS_LUMINOSITY: f32 = 0.75;
/// iOS Glass material backdrop saturation multiplier.
pub const IOS_GLASS_SATURATION: f32 = 1.7;

/// Alpha of an iOS glass card fill over the blurred sheet: white at 8%.
pub const IOS_CARD_ALPHA: f32 = 0.08;
/// Translucent white card fill on the iOS glass sheet.
pub const IOS_CARD_FILL: Color = white_at(IOS_CARD_ALPHA);
/// Alpha of a subtle raised chip on the iOS glass sheet: white at 6%.
pub const IOS_RAISED_ALPHA: f32 = 0.06;
/// Subtle white chip fill for badges, icon chips and disabled pills on iOS.
pub const IOS_RAISED_FILL: Color = white_at(IOS_RAISED_ALPHA);
/// iOS card rim: white at 8%.
pub const IOS_CARD_RIM: Color = white_at(0.08);
/// iOS segmented track fill: white at 15%.
pub const IOS_TRACK_FILL: Color = white_at(0.15);
/// iOS selected clipboard/shelf chip: #BCBAB6 in sRGB.
pub const IOS_CHIP_SELECTED: Color = Color {
    r: 0.502_886_5,
    g: 0.491_020_8,
    b: 0.467_783_8,
    a: 1.0,
};
/// iOS dashed drop/empty rim: white at 24%.
pub const IOS_DASH_RIM: Color = white_at(0.24);
/// iOS capture card fill: white at 10%.
pub const IOS_CAPTURE_FILL: Color = white_at(0.10);
/// iOS capture card rim: white at 18%.
pub const IOS_CAPTURE_RIM: Color = white_at(0.18);
/// iOS recessed panel chip fill: #1A1A1E in sRGB.
pub const IOS_PANEL_BASE: Color = Color {
    r: 0.010_329_8,
    g: 0.010_329_8,
    b: 0.012_983,
    a: 1.0,
};
/// iOS clipboard card corner radius: 13 pt.
pub const IOS_CLIPBOARD_RADIUS: f32 = 13.0;
/// iOS clipboard card horizontal padding: 16 pt.
pub const IOS_CLIPBOARD_PADDING_X: f32 = 16.0;
/// iOS clipboard card vertical padding: 4 pt.
///
/// The OpenPixel card is roomier, but this panel's 250 pt canvas keeps three
/// compact rows visible; 4 pt preserves that interaction density.
pub const IOS_CLIPBOARD_PADDING_Y: f32 = 4.0;
/// iOS dock and island glass top: white at 20%.
pub const IOS_DOCK_GLASS_TOP: Color = white_at(0.20);
/// iOS dock and island glass bottom: white at 14%.
pub const IOS_DOCK_GLASS_BOTTOM: Color = white_at(0.14);
/// Dense iOS dock/island fallback when the host cannot blur: #0E121C at 72%.
pub const IOS_DOCK_GLASS_FALLBACK: Color = Color {
    r: IOS_GLASS_TINT.r,
    g: IOS_GLASS_TINT.g,
    b: IOS_GLASS_TINT.b,
    a: 0.72,
};
/// iOS dock and island rim top: white at 55%.
pub const IOS_DOCK_RIM_TOP: Color = white_at(0.55);
/// iOS dock and island rim bottom: white at 22%.
pub const IOS_DOCK_RIM_BOTTOM: Color = white_at(0.22);
/// iOS dock and island Glass material tint opacity.
pub const IOS_DOCK_TINT_OPACITY: f32 = 0.10;
/// iOS dock and island Glass material luminosity opacity.
pub const IOS_DOCK_LUMINOSITY: f32 = 0.75;
/// iOS dock and island Glass material backdrop saturation multiplier.
pub const IOS_DOCK_SATURATION: f32 = 1.7;

/// An opaque white at `alpha`, the neutral liquid-glass wash for iOS surfaces.
const fn white_at(alpha: f32) -> Color {
    Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: alpha,
    }
}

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
    fn ios_glass_recipe_tokens_are_translucent_liquid_glass() {
        assert!((IOS_GLASS_TINT.a - 0.36).abs() < 0.001);
        assert!((IOS_GLASS_GRADIENT_TOP.a - 0.62).abs() < 0.001);
        assert!((IOS_GLASS_GRADIENT_BOTTOM.a - 0.72).abs() < 0.001);
        let (tint_a, fallback_a) = (IOS_GLASS_TINT.a, IOS_GLASS_FALLBACK.a);
        assert!(fallback_a > tint_a);
        assert!((IOS_GLASS_RIM_TOP.a - 0.24).abs() < 0.001);
        let (top_a, bottom_a) = (IOS_GLASS_RIM_TOP.a, IOS_GLASS_RIM_BOTTOM.a);
        assert!(top_a > bottom_a);
        assert!((IOS_GLASS_SHEEN.a - 0.10).abs() < 0.001);
        assert!(
            (
                IOS_GLASS_SHADOW.y,
                IOS_GLASS_SHADOW.blur,
                IOS_GLASS_SHADOW.color.a
            ) == (10.0, 28.0, 0.34)
        );
        assert!((IOS_GLASS_SATURATION - 1.7).abs() < 0.001);
        const {
            assert!(IOS_DOCK_GLASS_FALLBACK.a > IOS_GLASS_TINT.a);
            assert!(IOS_DOCK_GLASS_TOP.a > IOS_DOCK_GLASS_BOTTOM.a);
            assert!(IOS_DOCK_RIM_TOP.a > IOS_DOCK_RIM_BOTTOM.a);
        }
        assert!((IOS_DOCK_RIM_TOP.a - 0.55).abs() < 0.001);
        assert!((IOS_DOCK_RIM_BOTTOM.a - 0.22).abs() < 0.001);
        assert!((IOS_DOCK_SATURATION - 1.7).abs() < 0.001);
        assert!((IOS_CARD_FILL.a - IOS_CARD_ALPHA).abs() < 0.001);
        assert!((IOS_CHIP_SELECTED.r - 0.502_886_5).abs() < 0.001);
        assert!((IOS_PANEL_BASE.b - 0.012_983).abs() < 0.001);
        for c in [
            IOS_DOCK_GLASS_TOP,
            IOS_DOCK_GLASS_BOTTOM,
            IOS_DOCK_GLASS_FALLBACK,
            IOS_DOCK_RIM_TOP,
            IOS_DOCK_RIM_BOTTOM,
            IOS_CARD_FILL,
            IOS_RAISED_FILL,
            IOS_CARD_RIM,
            IOS_TRACK_FILL,
            IOS_CHIP_SELECTED,
            IOS_DASH_RIM,
            IOS_CAPTURE_FILL,
            IOS_CAPTURE_RIM,
            IOS_PANEL_BASE,
            IOS_GLASS_TINT,
            IOS_GLASS_GRADIENT_TOP,
            IOS_GLASS_GRADIENT_BOTTOM,
            IOS_GLASS_FALLBACK,
            IOS_GLASS_RIM_TOP,
            IOS_GLASS_RIM_BOTTOM,
            IOS_GLASS_SHEEN,
            IOS_GLASS_HIGHLIGHT,
        ] {
            assert!(
                (0.0..=1.0).contains(&c.r)
                    && (0.0..=1.0).contains(&c.g)
                    && (0.0..=1.0).contains(&c.b)
            );
            assert!((0.0..=1.0).contains(&c.a));
        }
    }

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
