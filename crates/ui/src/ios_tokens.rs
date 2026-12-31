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

/// iOS dark glass translucent tint: deep blue-black `#0A0C11` at 48%.
///
/// The tint stays below 50% so native Glass keeps the wallpaper visible while
/// the near-black hue reads clearly darker than the Haze neutral `#1C1C1E`.
pub const IOS_GLASS_TINT: Color = Color {
    r: 0.003_035_3,
    g: 0.003_676_5,
    b: 0.005_605_4,
    a: 0.48,
};

/// Top of the iOS dark glass gradient: deep blue-black `#0C0F14` at 55%.
pub const IOS_GLASS_GRADIENT_TOP: Color = Color {
    r: 0.003_676_5,
    g: 0.004_777_0,
    b: 0.006_995_4,
    a: 0.55,
};

/// Bottom of the iOS dark glass gradient: near-black `#05070A` at 66%.
pub const IOS_GLASS_GRADIENT_BOTTOM: Color = Color {
    r: 0.001_517_6,
    g: 0.002_124_7,
    b: 0.003_035_3,
    a: 0.66,
};

/// Dense iOS glass fallback when the host cannot blur behind the window:
/// deep blue-black `#07090D` at 75%.
///
/// Denser and darker than the Haze fallback (`#1C1C1E` at 67%) so headless
/// and no-blur hosts keep the clean black glass read instead of pale grey.
pub const IOS_GLASS_FALLBACK: Color = Color {
    r: 0.002_124_7,
    g: 0.002_731_7,
    b: 0.004_024_7,
    a: 0.75,
};

/// Authored square-top Notch glass fill: deep blue-black `#0A0C11` at 66%.
///
/// The flush Notch paints this authored tint instead of host Glass, so its
/// square top corners stay square in live runs.
pub const IOS_NOTCH_GLASS_TINT: Color = Color {
    r: 0.003_035_3,
    g: 0.003_676_5,
    b: 0.005_605_4,
    a: 0.66,
};

/// Top of the authored Notch glass gradient: `#0C0F14` at 62%.
pub const IOS_NOTCH_GLASS_TOP: Color = Color {
    r: 0.003_676_5,
    g: 0.004_777_0,
    b: 0.006_995_4,
    a: 0.62,
};

/// Bottom of the authored Notch glass gradient: `#05070A` at 70%.
pub const IOS_NOTCH_GLASS_BOTTOM: Color = Color {
    r: 0.001_517_6,
    g: 0.002_124_7,
    b: 0.003_035_3,
    a: 0.70,
};

/// iOS glass rim at the top edge: crisp white at 28%.
pub const IOS_GLASS_RIM_TOP: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.28,
};

/// iOS glass rim at the bottom edge: white at 10%.
pub const IOS_GLASS_RIM_BOTTOM: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.10,
};

/// iOS glass top sheen: white at 8%, fading to clear over the top 35%.
///
/// A lighter sheen than before keeps the top from washing the black glass grey.
pub const IOS_GLASS_SHEEN: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.08,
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
///
/// Rune's Windows Acrylic `Glass` baseline is tint opacity 0.00; a low 0.08
/// adds only a slight deep blue-black hue so the wallpaper's own colour survives.
pub const IOS_GLASS_TINT_OPACITY: f32 = 0.08;
/// iOS Glass material luminosity opacity.
///
/// The Acrylic luminosity pass (D2D1_BLEND_MODE_COLOR) replaces the backdrop's
/// luminance with the dark tint's luminance at this opacity. Lowering it from
/// 0.40 to 0.28 keeps Acrylic from greying the backdrop: the blue-black tint
/// reads deeper over the live wallpaper while its hue still refracts through.
pub const IOS_GLASS_LUMINOSITY: f32 = 0.28;
/// iOS Glass material backdrop saturation multiplier.
pub const IOS_GLASS_SATURATION: f32 = 1.6;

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
/// Alpha of the iOS vertical control slab's translucent track: white at 10%.
pub const IOS_SLAB_TRACK_ALPHA: f32 = 0.10;
/// iOS vertical control slab track: translucent white at 10%.
pub const IOS_SLAB_TRACK: Color = white_at(IOS_SLAB_TRACK_ALPHA);
/// Alpha of the iOS vertical control slab's filled portion: white at 62%.
pub const IOS_SLAB_FILL_ALPHA: f32 = 0.62;
/// iOS vertical control slab fill: translucent white at 62%.
pub const IOS_SLAB_FILL: Color = white_at(IOS_SLAB_FILL_ALPHA);
/// iOS vertical control slab rim top: white at 28%.
pub const IOS_SLAB_RIM_TOP: Color = white_at(0.28);
/// iOS vertical control slab rim bottom: white at 12%.
pub const IOS_SLAB_RIM_BOTTOM: Color = white_at(0.12);
/// iOS selected clipboard/shelf chip: translucent white at 78%.
pub const IOS_CHIP_SELECTED: Color = white_at(0.78);
/// iOS dashed drop/empty rim: white at 24%.
pub const IOS_DASH_RIM: Color = white_at(0.24);
/// iOS capture card fill: white at 10%.
pub const IOS_CAPTURE_FILL: Color = white_at(0.10);
/// iOS capture card rim: white at 18%.
pub const IOS_CAPTURE_RIM: Color = white_at(0.18);
/// iOS recessed panel base: deep blue-black #0A0C11 in sRGB.
pub const IOS_PANEL_BASE: Color = Color {
    r: 0.003_035_3,
    g: 0.003_676_5,
    b: 0.005_605_4,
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
/// iOS dock and island glass top: the tuned dark glass gradient top.
pub const IOS_DOCK_GLASS_TOP: Color = IOS_GLASS_GRADIENT_TOP;
/// iOS dock and island glass bottom: the tuned dark glass gradient bottom.
pub const IOS_DOCK_GLASS_BOTTOM: Color = IOS_GLASS_GRADIENT_BOTTOM;
/// Dense iOS dock/island fallback when the host cannot blur: the dark fallback.
pub const IOS_DOCK_GLASS_FALLBACK: Color = IOS_GLASS_FALLBACK;
/// iOS dock and island rim top: white at 55%.
pub const IOS_DOCK_RIM_TOP: Color = white_at(0.55);
/// iOS dock and island rim bottom: white at 22%.
pub const IOS_DOCK_RIM_BOTTOM: Color = white_at(0.22);
/// iOS dock and island Glass material tint opacity: the tuned glass value.
pub const IOS_DOCK_TINT_OPACITY: f32 = IOS_GLASS_TINT_OPACITY;
/// iOS dock and island Glass material luminosity opacity: the tuned glass value.
pub const IOS_DOCK_LUMINOSITY: f32 = IOS_GLASS_LUMINOSITY;
/// iOS dock and island Glass material saturation: the tuned glass value.
pub const IOS_DOCK_SATURATION: f32 = IOS_GLASS_SATURATION;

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
    fn ios_glass_recipe_tokens_are_clean_dark_tinted_glass() {
        assert!((IOS_GLASS_TINT.a - 0.48).abs() < 0.001);
        assert!((IOS_GLASS_GRADIENT_TOP.a - 0.55).abs() < 0.001);
        assert!((IOS_GLASS_GRADIENT_BOTTOM.a - 0.66).abs() < 0.001);
        let (tint_a, fallback_a) = (IOS_GLASS_TINT.a, IOS_GLASS_FALLBACK.a);
        assert!(fallback_a > tint_a);
        assert!((IOS_GLASS_FALLBACK.a - 0.75).abs() < 0.001);
        assert!((IOS_GLASS_RIM_TOP.a - 0.28).abs() < 0.001);
        let (top_a, bottom_a) = (IOS_GLASS_RIM_TOP.a, IOS_GLASS_RIM_BOTTOM.a);
        assert!(top_a > bottom_a);
        assert!((IOS_GLASS_SHEEN.a - 0.08).abs() < 0.001);
        assert!(
            (
                IOS_GLASS_SHADOW.y,
                IOS_GLASS_SHADOW.blur,
                IOS_GLASS_SHADOW.color.a
            ) == (10.0, 28.0, 0.34)
        );
        assert!((IOS_GLASS_TINT_OPACITY - 0.08).abs() < 0.001);
        assert!((IOS_GLASS_LUMINOSITY - 0.28).abs() < 0.001);
        const {
            assert!(IOS_GLASS_LUMINOSITY < 0.35);
            assert!(IOS_GLASS_TINT_OPACITY <= 0.10);
        }
        assert!((IOS_GLASS_SATURATION - 1.6).abs() < 0.001);
        const {
            assert!(IOS_DOCK_GLASS_FALLBACK.a > IOS_GLASS_TINT.a);
            assert!(IOS_DOCK_GLASS_BOTTOM.a > IOS_DOCK_GLASS_TOP.a);
            assert!(IOS_DOCK_RIM_TOP.a > IOS_DOCK_RIM_BOTTOM.a);
        }
        assert!((IOS_DOCK_RIM_TOP.a - 0.55).abs() < 0.001);
        assert!((IOS_DOCK_RIM_BOTTOM.a - 0.22).abs() < 0.001);
        assert!((IOS_DOCK_SATURATION - IOS_GLASS_SATURATION).abs() < 0.001);
        assert!((IOS_DOCK_SATURATION - 1.6).abs() < 0.001);
        assert!((IOS_CARD_FILL.a - IOS_CARD_ALPHA).abs() < 0.001);
        assert_eq!(IOS_CHIP_SELECTED.r, 1.0);
        assert_eq!(IOS_CHIP_SELECTED.g, 1.0);
        assert_eq!(IOS_CHIP_SELECTED.b, 1.0);
        assert!((IOS_CHIP_SELECTED.a - 0.78).abs() < 0.001);
        const {
            assert!(IOS_CHIP_SELECTED.a < 1.0);
        }
        assert!((IOS_PANEL_BASE.r - 0.003_035_3).abs() < 0.000_5);
        assert!((IOS_PANEL_BASE.g - 0.003_676_5).abs() < 0.000_5);
        assert!((IOS_PANEL_BASE.b - 0.005_605_4).abs() < 0.000_5);
        assert_eq!(IOS_PANEL_BASE.a, 1.0);
        assert!((IOS_SLAB_TRACK_ALPHA - 0.10).abs() < 0.001);
        assert!((IOS_SLAB_TRACK.a - IOS_SLAB_TRACK_ALPHA).abs() < 0.001);
        assert!((IOS_SLAB_FILL_ALPHA - 0.62).abs() < 0.001);
        assert!((IOS_SLAB_FILL.a - IOS_SLAB_FILL_ALPHA).abs() < 0.001);
        const {
            assert!(IOS_SLAB_FILL.a < 1.0);
            assert!(IOS_SLAB_RIM_TOP.a > IOS_SLAB_RIM_BOTTOM.a);
        }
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
            IOS_SLAB_TRACK,
            IOS_SLAB_FILL,
            IOS_SLAB_RIM_TOP,
            IOS_SLAB_RIM_BOTTOM,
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
    fn ios_glass_tokens_are_darker_and_denser_than_haze() {
        use crate::haze_tokens;
        let luma = |c: Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
        for (ios, haze) in [
            (IOS_GLASS_TINT, haze_tokens::HAZE_GLASS_TINT),
            (IOS_GLASS_FALLBACK, haze_tokens::HAZE_GLASS_FALLBACK),
            (IOS_GLASS_GRADIENT_TOP, haze_tokens::HAZE_GLASS_TINT),
            (IOS_GLASS_GRADIENT_BOTTOM, haze_tokens::HAZE_GLASS_TINT),
        ] {
            assert!(
                luma(ios) < luma(haze),
                "iOS glass ink {} must stay darker than Haze {}",
                luma(ios),
                luma(haze)
            );
        }
        const {
            assert!(
                IOS_GLASS_FALLBACK.a > haze_tokens::HAZE_GLASS_FALLBACK.a,
                "the iOS no-blur fallback is denser than Haze so panels read black, not grey"
            );
        }
        const {
            assert!(
                IOS_GLASS_TINT.b > IOS_GLASS_TINT.r,
                "the iOS tint is a cool blue-black, never neutral Haze grey"
            );
        }
    }

    #[test]
    fn ios_dock_gradient_is_dark_glass_never_a_white_tint() {
        const {
            assert!(IOS_DOCK_GLASS_TOP.r < 0.05);
            assert!(IOS_DOCK_GLASS_TOP.g < 0.05);
            assert!(IOS_DOCK_GLASS_TOP.b < 0.05);
            assert!(IOS_DOCK_GLASS_BOTTOM.r < 0.05);
            assert!(IOS_DOCK_GLASS_BOTTOM.g < 0.05);
            assert!(IOS_DOCK_GLASS_BOTTOM.b < 0.05);
        }
        assert_eq!(IOS_DOCK_GLASS_TOP, IOS_GLASS_GRADIENT_TOP);
        assert_eq!(IOS_DOCK_GLASS_BOTTOM, IOS_GLASS_GRADIENT_BOTTOM);
        assert_eq!(IOS_DOCK_GLASS_FALLBACK, IOS_GLASS_FALLBACK);
        assert_eq!(IOS_DOCK_TINT_OPACITY, IOS_GLASS_TINT_OPACITY);
        assert_eq!(IOS_DOCK_LUMINOSITY, IOS_GLASS_LUMINOSITY);
        assert_eq!(IOS_DOCK_SATURATION, IOS_GLASS_SATURATION);
        assert!(
            (IOS_DOCK_GLASS_TOP.r - 1.0).abs() > 0.5,
            "the dock plate gradient is dark glass, not a white wash"
        );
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
