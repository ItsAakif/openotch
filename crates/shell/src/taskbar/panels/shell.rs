//! The shared painted panel shell and popover surfaces.
//!
//! All matches on the panel rim style live here. A panel body never checks the
//! style; the shell reads the panel token colours, shadow, crown and grain.

use openotch_ui::rune::{Color, El, Transition, col, el};
use openotch_ui::theme::{BarTokens, PanelMotionKind, PanelTokens, RimStyle};
use openotch_ui::{grain, tokens};

use super::super::flyout::FlyoutKind;
use super::super::geometry::Rect;

/// The shared painted panel shell.
pub(super) fn panel_shell(
    panel: &PanelTokens,
    _bar: &BarTokens,
    rect: Rect,
    kind: FlyoutKind,
    body: El,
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
            RimStyle::BorderGradient => {
                // The outer element paints the rim and keeps its drop shadow
                // unclipped; clipping this element would also clip its own outer
                // shadow. The grain sits in its own rounded clip layer under the
                // body, and the padded body stays inside the corner radius.
                let mut shell = col()
                    .absolute(rect.x, rect.y)
                    .w(rect.width)
                    .h(rect.height)
                    .radius(panel.radius)
                    .fill(panel.surface)
                    .gradient(panel.body_top, panel.body_bottom)
                    .border_gradient(panel.rim, panel.rim_top, panel.rim_bottom)
                    .padding(padding)
                    .gap(panel.gap)
                    .key(key)
                    .hit()
                    .role("dialog");
                if panel.crown {
                    shell = shell.box_shadow(tokens::PANEL_CROWN_LIGHT);
                }
                if panel.shadow {
                    shell = shell.box_shadow(panel.drop_shadow);
                }
                if panel.grain {
                    shell = shell.child(
                        el().absolute(0.0, 0.0)
                            .w(rect.width)
                            .h(rect.height)
                            .clip_rounded(panel.radius)
                            .child(grain::grain_layer().pin(
                                Some(0.0),
                                Some(0.0),
                                Some(0.0),
                                Some(0.0),
                            )),
                    );
                }
                shell.child(body)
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
                if panel.grain {
                    shell = shell.child(grain::grain_layer().pin(
                        Some(0.0),
                        Some(0.0),
                        Some(0.0),
                        Some(0.0),
                    ));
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
        RimStyle::BorderGradient => {
            // Haze popovers are flat opaque page cut-outs, never the sheet
            // gradient: the page fill, the 1 pt bone hairline and the panel
            // contact shadow. A rounded card keeps its inner clip so the
            // outer contact shadow stays unclipped.
            let mut card = col().radius(radius).fill(fill).hit();
            if panel.shadow {
                card = card.box_shadow(panel.drop_shadow);
            }
            if clip == PopoverClip::Rounded {
                card.child(
                    col()
                        .w_full()
                        .h_full()
                        .radius(radius)
                        .fill(fill)
                        .border(panel.rim, tokens::HAZE_BORDER)
                        .clip_rounded(radius)
                        .child(body),
                )
            } else {
                card.border(panel.rim, tokens::HAZE_BORDER).child(body)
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
pub(super) fn popover_outline(panel: &PanelTokens, bar: &BarTokens, body: El) -> El {
    match panel.rim_style {
        RimStyle::FilledPlate => {
            let outline = body.border(panel.rim, bar.rim);
            if panel.shadow {
                outline.box_shadow(panel.drop_shadow)
            } else {
                outline
            }
        }
        RimStyle::BorderGradient => {
            let outline = body.border(panel.rim, tokens::HAZE_BORDER);
            if panel.shadow {
                outline.box_shadow(panel.drop_shadow)
            } else {
                outline
            }
        }
        RimStyle::Solid => body.border(panel.rim, panel.rim_top),
        RimStyle::None => body,
    }
}
