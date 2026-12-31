//! Shared frosted-glass recipes and surface helpers.
//!
//! Each theme owns one [`GlassRecipe`] describing its tint, optional gradient,
//! dense fallback when the host cannot blur, rim, sheen, shadow, radius and
//! Rune `Glass` material parameters. [`glass_surface`] turns a sized element
//! into that surface: native host blur when the platform reports it, or the
//! dense fallback otherwise. [`authored_surface`] paints the same recipe
//! without any host material for square-top shells, because Rune's native
//! blur rounds its own rect and would expose a rounded cutout at the square
//! top. Headless scenes with an in-window fixture wallpaper pass a nonzero
//! `fixture_blur` so `backdrop_blur` frosts it.

use rune::{Color, El, MaterialParams, Shadow, SystemMaterial, el};

use crate::haze_tokens;
use crate::ios_tokens;
use crate::tokens;

/// Description of one theme's glass surface.
///
/// Recipes come from the theme token modules, never from raw literals in a
/// slice. The fields are public for theme slices to inspect; the struct is
/// non-exhaustive so new platform parameters can be added without a break.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct GlassRecipe {
    /// Translucent tint fill over a live host blur.
    pub tint: Color,
    /// Optional translucent top-to-bottom gradient over the tint.
    pub gradient: Option<(Color, Color)>,
    /// Denser neutral fill when the host cannot blur behind the window.
    pub fallback: Color,
    /// Rim ink at the top edge.
    pub rim_top: Color,
    /// Rim ink at the bottom edge.
    pub rim_bottom: Color,
    /// Rim stroke width in points; zero paints no rim.
    pub rim_width: f32,
    /// Top-lit sheen colour that fades to clear; paint it with [`sheen`].
    pub sheen: Color,
    /// Outer shadows painted in order.
    pub shadows: &'static [Shadow],
    /// Default corner radius in points.
    pub radius: f32,
    /// Rune `MaterialParams` for `SystemMaterial::Glass`; `None` disables host blur.
    pub material: Option<MaterialParams>,
    /// Authored fill for square-top shells (the flush Notch) where host Glass
    /// would round the top corners.
    pub authored_tint: Color,
    /// Optional vertical gradient for square-top shells.
    pub authored_gradient: Option<(Color, Color)>,
}

/// Alias for [`GlassRecipe`] naming just the tinted surface.
pub type GlassTone = GlassRecipe;

/// Turn a sized element into a glass surface for `recipe`.
///
/// When `native` is true and the recipe allows host blur, the surface keeps a
/// translucent fill (`alpha < 1.0`), asks for Rune's per-element
/// `SystemMaterial::Glass` with the recipe parameters, and adds the rim and
/// shadows. Otherwise it paints the dense fallback fill and rim. A positive
/// `fixture_blur` adds `El::backdrop_blur` for in-window fixture wallpapers;
/// live windows pass `0.0`. The caller keeps ownership of clipping (a
/// `clip_rounded` on this element would clip its own outer shadow) and adds
/// children such as [`sheen`] and content afterwards.
#[must_use]
pub fn glass_surface(base: El, recipe: &GlassRecipe, native: bool, fixture_blur: f32) -> El {
    let host_blur = native && recipe.material.is_some();
    let mut surface = base.radius(recipe.radius);
    if host_blur {
        surface = surface.fill(recipe.tint);
        if let Some((top, bottom)) = recipe.gradient {
            surface = surface.gradient(top, bottom);
        }
        if let Some(params) = recipe.material {
            surface = surface.system_material_with(SystemMaterial::Glass, params);
        }
    } else {
        surface = surface.fill(recipe.fallback);
        if let Some((top, bottom)) = recipe.gradient {
            surface = surface.gradient(top, bottom);
        }
    }
    if recipe.rim_width > 0.0 {
        surface = surface.border_gradient(recipe.rim_width, recipe.rim_top, recipe.rim_bottom);
    }
    for shadow in recipe.shadows {
        surface = surface.box_shadow(*shadow);
    }
    if fixture_blur > 0.0 {
        surface = surface.backdrop_blur(fixture_blur);
    }
    surface
}

/// Turn a sized element into an authored glass surface for a square-top shell.
///
/// Rune's per-element `SystemMaterial::Glass` draws its native visual under its
/// own rounded rect and ignores ancestor clips, so a material on the flush
/// Notch exposes a rounded cutout at the window's square top in live runs.
/// This paints the recipe's authored tint, optional gradient, rim and shadows
/// directly with the silhouette's own corners and never requests a material.
/// A positive `fixture_blur` adds `El::backdrop_blur` for headless fixture
/// wallpapers; live runs pass `0.0`.
#[must_use]
pub fn authored_surface(
    base: El,
    recipe: &GlassRecipe,
    corners: [f32; 4],
    fixture_blur: f32,
) -> El {
    let mut surface = base.fill(recipe.authored_tint).corners(corners);
    if let Some((top, bottom)) = recipe.authored_gradient {
        surface = surface.gradient(top, bottom);
    }
    if recipe.rim_width > 0.0 {
        surface = surface.border_gradient(recipe.rim_width, recipe.rim_top, recipe.rim_bottom);
    }
    for shadow in recipe.shadows {
        surface = surface.box_shadow(*shadow);
    }
    if fixture_blur > 0.0 {
        surface = surface.backdrop_blur(fixture_blur);
    }
    surface
}

/// A top-lit sheen layer that fades from `color` at the top edge to clear at
/// 35% of the surface height, pinned to every edge of its parent.
///
/// Add it as the first child of a glass surface before the content. The
/// parent's `clip_rounded` (or this layer's own `radius`) keeps the sheen
/// inside the shape.
#[must_use]
pub fn sheen(radius: f32, color: Color) -> El {
    let clear = color.alpha(0.0);
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .radius(radius)
        .clip_rounded(radius)
        .linear_gradient(
            std::f32::consts::PI,
            [(0.0, color), (0.35, clear), (1.0, clear)],
        )
}

/// Theme glass recipes.
pub mod haze {
    use super::*;

    /// The Haze authored frosted-glass recipe: `#1C1C1E` at 60%, white
    /// 20/6% rim and a 10% top sheen. No host Acrylic is requested, so native
    /// and headless runs paint the same rounded translucent shape.
    #[must_use]
    pub fn glass() -> GlassRecipe {
        GlassRecipe {
            tint: haze_tokens::HAZE_GLASS_TINT,
            gradient: None,
            fallback: haze_tokens::HAZE_GLASS_FALLBACK,
            rim_top: haze_tokens::HAZE_GLASS_RIM_TOP,
            rim_bottom: haze_tokens::HAZE_GLASS_RIM_BOTTOM,
            rim_width: tokens::PANEL_EDGE_WIDTH,
            sheen: haze_tokens::HAZE_GLASS_SHEEN,
            shadows: &[tokens::PANEL_DROP_SHADOW],
            radius: haze_tokens::CARD_RADIUS,
            material: None,
            authored_tint: haze_tokens::HAZE_GLASS_TINT,
            authored_gradient: None,
        }
    }
}

/// Theme glass recipes.
pub mod ios {
    use super::*;

    /// The iOS clean dark glass recipe: deep blue-black `#0A0C11` at 48% with
    /// the dark 55/66% glass gradient (`#0C0F14` to `#05070A`), dense `#07090D`
    /// 75% no-blur fallback, crisp white 28/10% rim, 8% sheen, the unchanged
    /// 0 10 28 34% shadow, low 0.28 Acrylic luminosity (so Acrylic never greys
    /// the backdrop), 0.08 tint opacity and saturation 1.6.
    #[must_use]
    pub fn glass() -> GlassRecipe {
        GlassRecipe {
            tint: ios_tokens::IOS_GLASS_TINT,
            gradient: Some((
                ios_tokens::IOS_GLASS_GRADIENT_TOP,
                ios_tokens::IOS_GLASS_GRADIENT_BOTTOM,
            )),
            fallback: ios_tokens::IOS_GLASS_FALLBACK,
            rim_top: ios_tokens::IOS_GLASS_RIM_TOP,
            rim_bottom: ios_tokens::IOS_GLASS_RIM_BOTTOM,
            rim_width: tokens::BAR_GLASS_RIM_WIDTH,
            sheen: ios_tokens::IOS_GLASS_SHEEN,
            shadows: &[ios_tokens::IOS_GLASS_SHADOW],
            radius: ios_tokens::IOS_GLASS_RADIUS,
            material: Some(
                MaterialParams::new()
                    .tint(ios_tokens::IOS_GLASS_TINT)
                    .tint_opacity(ios_tokens::IOS_GLASS_TINT_OPACITY)
                    .luminosity_opacity(ios_tokens::IOS_GLASS_LUMINOSITY)
                    .saturation(ios_tokens::IOS_GLASS_SATURATION),
            ),
            authored_tint: ios_tokens::IOS_NOTCH_GLASS_TINT,
            authored_gradient: Some((
                ios_tokens::IOS_NOTCH_GLASS_TOP,
                ios_tokens::IOS_NOTCH_GLASS_BOTTOM,
            )),
        }
    }
}

/// Theme glass recipes.
pub mod material {
    use super::*;

    /// The Material Smooth glass recipe: `#101010` at 88% with the vertical
    /// tint gradient, white 16/4.8% rim, saturation 1.55 and the two-part shadow.
    #[must_use]
    pub fn glass() -> GlassRecipe {
        GlassRecipe {
            tint: tokens::M3E_PANEL_GLASS,
            gradient: Some((tokens::M3E_PANEL_GLASS_TOP, tokens::M3E_PANEL_GLASS_BOTTOM)),
            fallback: tokens::M3E_PANEL_GLASS_FALLBACK,
            rim_top: tokens::M3E_PANEL_GLASS_RIM_TOP,
            rim_bottom: tokens::M3E_PANEL_GLASS_RIM_BOTTOM,
            rim_width: tokens::M3E_PANEL_GLASS_RIM_WIDTH,
            sheen: tokens::M3E_PANEL_GLASS_SHEEN,
            shadows: &[
                tokens::M3E_PANEL_GLASS_SHADOW_SOFT,
                tokens::M3E_PANEL_GLASS_SHADOW_TIGHT,
            ],
            radius: tokens::M3E_PANEL_GLASS_RADIUS,
            material: Some(
                MaterialParams::new()
                    .tint(tokens::M3E_PANEL_GLASS)
                    .tint_opacity(tokens::M3E_PANEL_GLASS_TINT_OPACITY)
                    .luminosity_opacity(tokens::M3E_PANEL_GLASS_LUMINOSITY)
                    .saturation(tokens::M3E_PANEL_GLASS_SATURATION),
            ),
            authored_tint: tokens::M3E_NOTCH_GLASS,
            authored_gradient: Some((tokens::M3E_NOTCH_GLASS_TOP, tokens::M3E_NOTCH_GLASS_BOTTOM)),
        }
    }
}

/// Theme glass recipes.
pub mod nothing {
    use super::*;

    /// The Nothing plain monochrome recipe: `#0A0A0B` at 96% with the 14%
    /// hairline rim and no host blur.
    #[must_use]
    pub fn glass() -> GlassRecipe {
        GlassRecipe {
            tint: tokens::NOTHING_BODY,
            gradient: None,
            fallback: tokens::NOTHING_BODY,
            rim_top: tokens::NOTHING_HAIRLINE,
            rim_bottom: tokens::NOTHING_HAIRLINE,
            rim_width: tokens::NOTHING_HAIRLINE_WIDTH,
            sheen: tokens::NOTHING_HOVER,
            shadows: &[tokens::NOTHING_PANEL_SHADOW],
            radius: tokens::NOTHING_RADIUS_PANEL,
            material: None,
            authored_tint: tokens::NOTHING_BODY,
            authored_gradient: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channels_valid(color: Color) -> bool {
        [color.r, color.g, color.b, color.a]
            .iter()
            .all(|value| value.is_finite() && (0.0..=1.0).contains(value))
    }

    #[test]
    fn every_recipe_uses_valid_srgb_channels_and_translucent_native_fills() {
        for recipe in [
            haze::glass(),
            ios::glass(),
            material::glass(),
            nothing::glass(),
        ] {
            assert!(channels_valid(recipe.tint), "tint channels");
            assert!(channels_valid(recipe.fallback), "fallback channels");
            assert!(channels_valid(recipe.rim_top), "rim top channels");
            assert!(channels_valid(recipe.rim_bottom), "rim bottom channels");
            assert!(channels_valid(recipe.sheen), "sheen channels");
            assert!(channels_valid(recipe.authored_tint), "authored tint");
            assert!(recipe.authored_tint.a < 1.0, "authored tint is translucent");
            if let Some((top, bottom)) = recipe.authored_gradient {
                assert!(channels_valid(top) && channels_valid(bottom));
                assert!(
                    top.a < 1.0 && bottom.a < 1.0,
                    "authored gradient stays translucent"
                );
            }
            if let Some((top, bottom)) = recipe.gradient {
                assert!(channels_valid(top) && channels_valid(bottom));
                assert!(top.a < 1.0 && bottom.a < 1.0, "gradient stays translucent");
            }
            if recipe.material.is_some() {
                assert!(recipe.fallback.a > recipe.tint.a, "fallback is denser");
            }
        }
    }

    #[test]
    fn the_blur_themes_request_glass_and_nothing_stays_plain() {
        let haze = haze::glass();
        assert_eq!(haze.tint, haze_tokens::HAZE_GLASS_TINT);
        assert!((haze.tint.a - 0.60).abs() < 0.001);
        assert!((haze.fallback.a - 0.60).abs() < 0.001);
        assert!(haze.gradient.is_none());
        assert_eq!(haze.material, None, "Haze never requests host Acrylic");
        assert_eq!(haze.authored_tint, haze_tokens::HAZE_GLASS_TINT);
        assert!(haze.authored_gradient.is_none());

        let ios = ios::glass();
        assert_eq!(ios.tint, ios_tokens::IOS_GLASS_TINT);
        assert!((ios.tint.a - 0.48).abs() < 0.001);
        assert!((ios.fallback.a - 0.75).abs() < 0.001);
        let (top, bottom) = ios.gradient.expect("iOS has the dark glass gradient");
        assert!((top.a - 0.55).abs() < 0.001 && (bottom.a - 0.66).abs() < 0.001);
        assert!(
            top.r < 0.05 && top.g < 0.05 && top.b < 0.05,
            "the iOS glass gradient is dark, never a white tint"
        );
        assert!(
            bottom.r < top.r && bottom.g < top.g && bottom.b < top.b,
            "the iOS gradient darkens from top to bottom"
        );
        assert_eq!(ios.rim_top, ios_tokens::IOS_GLASS_RIM_TOP);
        assert!((ios.rim_top.a - 0.28).abs() < 0.001);
        assert!((ios.rim_bottom.a - 0.10).abs() < 0.001);
        assert_eq!(ios.sheen, ios_tokens::IOS_GLASS_SHEEN);
        assert!((ios.sheen.a - 0.08).abs() < 0.001);
        assert_eq!(ios.shadows.len(), 1);
        let params = ios.material.expect("iOS requests host blur");
        assert_eq!(params.get_tint_opacity(), Some(0.08));
        assert_eq!(params.get_luminosity_opacity(), Some(0.28));
        assert_eq!(params.get_saturation(), Some(1.6));
        assert!(
            params
                .get_luminosity_opacity()
                .is_some_and(|opacity| opacity <= 0.35),
            "iOS keeps Acrylic luminosity low so Glass never whitens the backdrop"
        );
        assert!(
            params
                .get_tint_opacity()
                .is_some_and(|opacity| opacity <= 0.10),
            "iOS keeps the Acrylic tint pass subtle"
        );
        let luma = |c: Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
        assert!(
            luma(ios.tint) < luma(haze.tint),
            "iOS tint is darker than the Haze neutral tint"
        );
        assert!(
            ios.fallback.a > haze.fallback.a && luma(ios.fallback) < luma(haze.fallback),
            "the iOS no-blur fallback is darker and denser than Haze"
        );
        assert!(
            luma(top) < luma(haze.tint) && luma(bottom) < luma(haze.tint),
            "both iOS gradient stops are darker than the Haze body"
        );
        assert_eq!(
            ios.authored_tint,
            ios_tokens::IOS_NOTCH_GLASS_TINT,
            "the square-top Notch paints the authored deep dark fill"
        );
        assert!((ios.authored_tint.a - 0.66).abs() < 0.001);
        let (notch_top, notch_bottom) = ios
            .authored_gradient
            .expect("the authored Notch keeps the dark glass gradient");
        assert!((notch_top.a - 0.62).abs() < 0.001);
        assert!((notch_bottom.a - 0.70).abs() < 0.001);

        let material = material::glass();
        assert_eq!(material.tint, tokens::M3E_CONTROL_GLASS);
        assert!(material.gradient.is_some());
        assert_eq!(material.rim_top, tokens::M3E_PANEL_GLASS_RIM_TOP);
        assert_eq!(material.rim_bottom, tokens::M3E_PANEL_GLASS_RIM_BOTTOM);
        assert_eq!(material.shadows.len(), 2);
        let params = material.material.expect("Material requests host blur");
        assert_eq!(params.get_saturation(), Some(1.55));
        assert_eq!(material.authored_tint, tokens::M3E_NOTCH_GLASS);
        assert!((material.authored_tint.a - 0.84).abs() < 0.001);
        let (notch_top, notch_bottom) = material
            .authored_gradient
            .expect("the authored Material Notch keeps its gradient");
        assert!((notch_top.a - 0.80).abs() < 0.001);
        assert!((notch_bottom.a - 0.86).abs() < 0.001);

        let nothing = nothing::glass();
        assert_eq!(nothing.tint, tokens::NOTHING_BODY);
        assert_eq!(nothing.fallback, tokens::NOTHING_BODY);
        assert_eq!(nothing.material, None, "Nothing never requests host blur");
        assert_eq!(nothing.authored_tint, tokens::NOTHING_BODY);
        assert_eq!(nothing.rim_top, tokens::NOTHING_HAIRLINE);
        assert_eq!(nothing.radius, tokens::NOTHING_RADIUS_PANEL);
    }
}
