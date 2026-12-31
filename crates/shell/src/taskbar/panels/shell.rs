//! The shared painted panel shell and popover surfaces.
//!
//! All matches on the panel rim style live here. A panel body never checks the
//! style; the shell reads the panel token colours, shadow and crown.

use openotch_ui::glass::{glass_surface, haze, ios, material, sheen};
use openotch_ui::rune::{Color, El, SystemMaterial, Transition, col, el};
use openotch_ui::theme::{BarTokens, PanelMotionKind, PanelStyle, PanelTokens, RimStyle};
use openotch_ui::tokens;

use super::super::flyout::FlyoutKind;
use super::super::geometry::Rect;

/// The shared painted panel shell.
pub(super) fn panel_shell(
    panel: &PanelTokens,
    _bar: &BarTokens,
    rect: Rect,
    kind: FlyoutKind,
    body: El,
    native_glass: bool,
    fixture_blur: f32,
) -> El {
    let key = match kind {
        FlyoutKind::Start => "island-panel-start",
        FlyoutKind::Spotlight => "island-panel-search",
        FlyoutKind::QuickSettings => "island-panel-control",
        FlyoutKind::Notifications => "island-panel-notifications",
        FlyoutKind::Calendar => "island-panel-calendar",
        FlyoutKind::Overflow => "island-panel-overflow",
        FlyoutKind::TrayOverflow => "island-panel-tray-overflow",
        FlyoutKind::Clipboard => "island-panel-clipboard",
    };
    // The tray-overflow strip uses tight shared padding instead of each
    // theme's panel chrome padding so the icon strip stays a small flyout.
    let padding = match kind {
        FlyoutKind::TrayOverflow => tokens::TRAY_OVERFLOW_PADDING,
        _ => panel.padding,
    };
    let compact_card = if kind == FlyoutKind::QuickSettings {
        panel.quick.card
    } else {
        None
    };
    let shell = if let Some(card) = compact_card {
        col()
            .absolute(rect.x, rect.y)
            .w(rect.width)
            .h(rect.height)
            .radius(card.radius)
            .fill(card.surface)
            .border(card.rim_width, card.rim)
            .clip_rounded(card.radius)
            .padding(card.padding)
            .gap(0.0)
            .key(key)
            .hit()
            .role("dialog")
            .box_shadow(card.shadow)
            .child(body)
    } else {
        match panel.rim_style {
            RimStyle::None => col()
                .absolute(rect.x, rect.y)
                .w(rect.width)
                .h(rect.height)
                .radius(panel.radius)
                .fill(panel.surface)
                .clip_rounded(panel.radius)
                .padding(padding)
                .gap(panel.gap)
                .key(key)
                .hit()
                .role("dialog")
                .child(body),
            RimStyle::FilledPlate => {
                if panel.style == PanelStyle::Glass {
                    // iOS Liquid Glass panels: the shared iOS glass recipe with
                    // the translucent dock gradient over native host Glass or
                    // the dense fallback, white 24/10% gradient rim, sheen and
                    // the 0 10 28 34% shadow.
                    let recipe = ios::glass();
                    let base = col()
                        .absolute(rect.x, rect.y)
                        .w(rect.width)
                        .h(rect.height)
                        .key(key)
                        .hit()
                        .role("dialog");
                    let mut shell = glass_surface(base, &recipe, native_glass, fixture_blur)
                        .radius(panel.radius)
                        .padding(padding + panel.rim)
                        .gap(panel.gap)
                        .child(sheen(panel.radius, recipe.sheen));
                    if panel.crown {
                        shell = shell.box_shadow(tokens::PANEL_CROWN_LIGHT);
                    }
                    shell.child(body)
                } else {
                    // The rim is a filled plate one point larger than the panel: a
                    // stroked ring thickens where a continuous corner turns and a wide
                    // border is split into bands, so both leave a bright 1 px crescent
                    // at one corner. A filled outer plate has a single anti-aliased
                    // silhouette and stays uniform.
                    let inner = (panel.radius - panel.rim).max(0.0);
                    let mut shell = col()
                        .absolute(rect.x, rect.y)
                        .w(rect.width)
                        .h(rect.height)
                        .radius(panel.radius)
                        .fill(panel.rim_top)
                        .padding(panel.rim)
                        .key(key)
                        .hit()
                        .role("dialog")
                        .child(
                            col()
                                .w_full()
                                .h_full()
                                .radius(inner)
                                .fill(panel.surface)
                                .clip_rounded(inner)
                                .padding(padding)
                                .gap(panel.gap)
                                .child(body),
                        );
                    if panel.crown {
                        // The same 1 px crown light the islands wear, so the top edge
                        // is the brightest part of the rim and every corner stays
                        // below it. It spans only the straight top run, so it never
                        // draws outside the corner arc.
                        shell = shell.child(
                            el().absolute(inner, 0.0)
                                .w((rect.width - panel.rim * 2.0 - inner * 2.0).max(0.0))
                                .h(tokens::BAR_ISLAND_HIGHLIGHT_HEIGHT)
                                .gradient(
                                    tokens::BAR_ISLAND_HIGHLIGHT_TOP,
                                    tokens::BAR_ISLAND_HIGHLIGHT_BOTTOM,
                                ),
                        );
                    }
                    if panel.shadow {
                        shell = shell.box_shadow(panel.drop_shadow);
                    }
                    shell
                }
            }
            RimStyle::BorderGradient => {
                if panel.style == PanelStyle::Glass {
                    // Material Smooth glass: the shared pane glass recipe with
                    // the translucent host tint over native Glass or the dense
                    // fallback, the 16/4.8% rim, the two-part shadow and sheen.
                    let recipe = material::glass();
                    let base = col()
                        .absolute(rect.x, rect.y)
                        .w(rect.width)
                        .h(rect.height)
                        .key(key)
                        .hit()
                        .role("dialog");
                    let mut shell = glass_surface(base, &recipe, native_glass, fixture_blur)
                        .radius(panel.radius)
                        .padding(padding)
                        .gap(panel.gap)
                        .child(sheen(panel.radius, recipe.sheen));
                    if panel.crown {
                        shell = shell.box_shadow(tokens::PANEL_CROWN_LIGHT);
                    }
                    shell.child(body)
                } else if matches!(kind, FlyoutKind::Start | FlyoutKind::QuickSettings) {
                    // Haze Start and Quick Settings paint their own single
                    // flush glass sheet at the panel silhouette, so the shared
                    // shell contributes only placement, hit, role and motion -
                    // never padding or a second rim around the body's sheet.
                    col()
                        .absolute(rect.x, rect.y)
                        .w(rect.width)
                        .h(rect.height)
                        .radius(panel.radius)
                        .key(key)
                        .hit()
                        .role("dialog")
                        .gap(0.0)
                        .child(body)
                } else {
                    // Haze frosted glass: translucent host glass or the dense
                    // fallback, rim and sheen. The outer element paints the rim and
                    // keeps its drop shadow unclipped; the padded body stays inside
                    // the corner radius.
                    let recipe = haze::glass();
                    let base = col()
                        .absolute(rect.x, rect.y)
                        .w(rect.width)
                        .h(rect.height)
                        .key(key)
                        .hit()
                        .role("dialog");
                    let mut shell = glass_surface(base, &recipe, native_glass, fixture_blur)
                        .radius(panel.radius)
                        .padding(padding)
                        .gap(panel.gap)
                        .child(sheen(panel.radius, recipe.sheen));
                    if panel.crown {
                        shell = shell.box_shadow(tokens::PANEL_CROWN_LIGHT);
                    }
                    shell.child(body)
                }
            }
            RimStyle::Solid => {
                let mut shell = col()
                    .absolute(rect.x, rect.y)
                    .w(rect.width)
                    .h(rect.height)
                    .radius(panel.radius)
                    .fill(panel.surface)
                    .border(panel.rim, panel.rim_top)
                    .clip_rounded(panel.radius)
                    .padding(padding)
                    .gap(panel.gap)
                    .key(key)
                    .hit()
                    .role("dialog");
                if panel.shadow {
                    shell = shell.box_shadow(panel.drop_shadow);
                }
                shell.child(body)
            }
        }
    };
    match panel.panel_motion {
        PanelMotionKind::Default => shell,
        PanelMotionKind::Rise => shell
            .transition(Transition::offset(0.0, panel.panel_travel).combined(Transition::opacity()))
            .transition_motion(panel.enter_motion, panel.exit_motion),
        PanelMotionKind::Fade => shell
            .transition(Transition::opacity())
            .transition_motion(panel.enter_motion, panel.exit_motion),
    }
}

/// Whether a popover surface clips its outer paint to the card radius.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PopoverClip {
    /// Clip the outer surface to its rounded corners.
    Rounded,
    /// Leave the outer surface unclipped.
    Unclipped,
}

/// The shared painted surface behind a popover card.
pub(crate) fn popover_surface(
    panel: &PanelTokens,
    _bar: &BarTokens,
    fill: Color,
    radius: f32,
    clip: PopoverClip,
    body: El,
) -> El {
    match panel.rim_style {
        RimStyle::FilledPlate => {
            if panel.style == PanelStyle::Glass {
                // iOS Liquid Glass popovers use the shared iOS glass recipe,
                // the dense fallback in headless scenes and the fixture blur
                // on the in-window wallpaper.
                let recipe = ios::glass();
                let native = crate::glass::current_native_glass();
                let fixture_blur = if !native && openotch_ui::rune::is_headless() {
                    crate::glass::FIXTURE_GLASS_BLUR
                } else {
                    0.0
                };
                let card = glass_surface(col().radius(radius).hit(), &recipe, native, fixture_blur)
                    .radius(radius)
                    .padding(panel.rim)
                    .child(sheen(radius, recipe.sheen));
                if clip == PopoverClip::Rounded {
                    card.child(
                        col()
                            .w_full()
                            .h_full()
                            .radius(radius)
                            .clip_rounded(radius)
                            .child(body),
                    )
                } else {
                    card.child(body)
                }
            } else {
                let inner = (radius - panel.rim).max(0.0);
                col()
                    .radius(radius)
                    .fill(panel.rim_top)
                    .box_shadow(panel.drop_shadow)
                    .padding(panel.rim)
                    .hit()
                    .child(
                        col()
                            .w_full()
                            .h_full()
                            .radius(inner)
                            .fill(fill)
                            .clip_rounded(inner)
                            .child(body),
                    )
            }
        }
        RimStyle::BorderGradient => {
            if panel.style == PanelStyle::Glass {
                // Material popovers use the same Smooth pane glass as the
                // panels: host Glass or dense fallback, gradient rim, sheen and
                // the Soft + Tight shadows.
                let recipe = material::glass();
                let native = crate::glass::current_native_glass();
                let fixture_blur = if !native && openotch_ui::rune::is_headless() {
                    crate::glass::FIXTURE_GLASS_BLUR
                } else {
                    0.0
                };
                let card = glass_surface(col().radius(radius).hit(), &recipe, native, fixture_blur)
                    .radius(radius)
                    .child(sheen(radius, recipe.sheen));
                if clip == PopoverClip::Rounded {
                    card.child(
                        col()
                            .w_full()
                            .h_full()
                            .radius(radius)
                            .clip_rounded(radius)
                            .child(body),
                    )
                } else {
                    card.child(body)
                }
            } else {
                // Haze popovers are the same frosted glass as the panels: the
                // translucent host tint or dense fallback, rim, sheen and contact
                // shadow. A rounded card keeps its inner clip so the outer contact
                // shadow stays unclipped.
                let recipe = haze::glass();
                let native = crate::glass::current_native_glass();
                let fixture_blur = if !native && openotch_ui::rune::is_headless() {
                    crate::glass::FIXTURE_GLASS_BLUR
                } else {
                    0.0
                };
                let card = glass_surface(col().radius(radius).hit(), &recipe, native, fixture_blur)
                    .radius(radius)
                    .child(sheen(radius, recipe.sheen));
                if clip == PopoverClip::Rounded {
                    card.child(
                        col()
                            .w_full()
                            .h_full()
                            .radius(radius)
                            .clip_rounded(radius)
                            .child(body),
                    )
                } else {
                    card.child(body)
                }
            }
        }
        RimStyle::Solid => {
            let surface = col()
                .radius(radius)
                .fill(fill)
                .border(panel.rim, panel.rim_top)
                .hit();
            let surface = if clip == PopoverClip::Rounded {
                surface.clip_rounded(radius)
            } else {
                surface
            };
            surface.child(body)
        }
        RimStyle::None => {
            let surface = col().radius(radius).fill(fill).hit();
            let surface = if clip == PopoverClip::Rounded {
                surface.clip_rounded(radius)
            } else {
                surface
            };
            surface.child(body)
        }
    }
}

/// The border or shadow around a single-surface popover like the bar menu.
pub(super) fn popover_outline(panel: &PanelTokens, bar: &BarTokens, radius: f32, body: El) -> El {
    match panel.rim_style {
        RimStyle::FilledPlate => {
            if panel.style == PanelStyle::Glass {
                // iOS bar menus carry the Liquid Glass tint, gradient rim,
                // sheen and 0 10 28 34% shadow over host Glass or the dense
                // fallback.
                let recipe = ios::glass();
                let native = crate::glass::current_native_glass();
                let fixture_blur = if !native && openotch_ui::rune::is_headless() {
                    crate::glass::FIXTURE_GLASS_BLUR
                } else {
                    0.0
                };
                glass_surface(body, &recipe, native, fixture_blur)
                    .radius(radius)
                    .child(sheen(radius, recipe.sheen))
            } else {
                let outline = body.border(panel.rim, bar.rim);
                if panel.shadow {
                    outline.box_shadow(panel.drop_shadow)
                } else {
                    outline
                }
            }
        }
        RimStyle::BorderGradient => {
            if panel.style == PanelStyle::Glass {
                // Material bar menus carry the glass rim and Soft + Tight
                // shadows; the fill already reads the glass fallback token.
                let recipe = material::glass();
                let native = crate::glass::current_native_glass();
                let mut outline = body;
                if native {
                    outline = outline.fill(recipe.tint);
                    if let Some((top, bottom)) = recipe.gradient {
                        outline = outline.gradient(top, bottom);
                    }
                    if let Some(params) = recipe.material {
                        outline = outline.system_material_with(SystemMaterial::Glass, params);
                    }
                }
                if recipe.rim_width > 0.0 {
                    outline = outline.border_gradient(
                        recipe.rim_width,
                        recipe.rim_top,
                        recipe.rim_bottom,
                    );
                }
                for shadow in recipe.shadows {
                    outline = outline.box_shadow(*shadow);
                }
                if !native && openotch_ui::rune::is_headless() {
                    outline = outline.backdrop_blur(crate::glass::FIXTURE_GLASS_BLUR);
                }
                outline
            } else {
                let outline = body.border(panel.rim, tokens::HAZE_BORDER);
                if panel.shadow {
                    outline.box_shadow(panel.drop_shadow)
                } else {
                    outline
                }
            }
        }
        RimStyle::Solid => body.border(panel.rim, panel.rim_top),
        RimStyle::None => body,
    }
}
