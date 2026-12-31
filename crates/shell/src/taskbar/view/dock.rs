//! The iOS dock: one painted-glass floor, a shared-edge warped ruler and
//! bottom-anchored artwork that grows upward.
//!
//! The view is pure. Pointer movement is the only driver of magnification; when
//! the pointer is absent every tile sits at its measured rest pitch. One strip
//! hit region owns the apps: it maps the pointer x through the same warp as the
//! painted tiles, so a paint-only icon can never steal a press. The floor is
//! drawn as a sibling behind the tiles so the magnified artwork and the hover
//! label may paint above it without being clipped. When the window reports blur
//! support the floor also asks for Rune's per-element system material; the
//! authored tint, inner gradient, rims and shadow remain the fallback.

use openotch_platform::taskbar::{AppEntry, AppId};
use openotch_ui::rune::{El, MaterialParams, SurfaceFit, el, icon, row, text};
use openotch_ui::theme::BarTokens;
use openotch_ui::{glass, icons_ios, ios_tokens, tokens};

use super::super::BarState;
use super::super::flyout::{FlyoutEvent, FlyoutKind, FlyoutState, step as flyout_step};
use super::super::geometry::{
    DockMetrics, DockSlot, Rect, dock_bounce_offset, dock_edge, dock_hit_test,
    dock_overflow_margin, dock_span,
};
use super::super::preview;
use super::{activate, app_label, entry, ordered, roster_note, tray_row};

/// The measured dock metrics for the selected size.
pub(super) fn metrics(state: &BarState) -> DockMetrics {
    let tile = state.dock_size.tile();
    let artwork = tile * tokens::BAR_DOCK_ARTWORK_FACTOR;
    let pad = tokens::BAR_DOCK_ARTWORK_PAD;
    DockMetrics {
        tile,
        artwork,
        artwork_radius: artwork * tokens::BAR_DOCK_ARTWORK_RADIUS_FACTOR,
        gap: tile * tokens::BAR_DOCK_GAP_FACTOR,
        pad,
        side_pad: tokens::BAR_DOCK_SIDE_PAD,
        floor_height: artwork + pad * 2.0,
        floor_radius: tokens::BAR_DOCK_FLOOR_RADIUS,
        separator_width: tokens::BAR_DOCK_SEPARATOR_WIDTH,
        separator_height: tokens::BAR_DOCK_SEPARATOR_HEIGHT,
        separator_extra: tokens::BAR_DOCK_SEPARATOR_EXTRA,
        dot_width: tokens::BAR_DOCK_DOT_WIDTH,
        dot_height: tokens::BAR_DOCK_DOT_HEIGHT,
        dot_offset: tokens::BAR_DOCK_DOT_OFFSET,
        peak: (tile * tokens::BAR_DOCK_PEAK_FACTOR).min(tokens::BAR_DOCK_PEAK_MAX),
        influence: tile * tokens::BAR_DOCK_INFLUENCE_FACTOR,
    }
}

/// Float slack so an exact-fit dock keeps every resting tile instead of
/// spilling one into the overflow tile on rounding error.
const FIT_EPSILON: f32 = 0.01;

/// The resting app plan for the dock at the current display width.
///
/// Every app whose resting tile, gaps, separator, side padding and magnify
/// margin fit beside the tray shows directly; only when the roster no longer
/// fits does one overflow tile take the last slot and send the rest to the
/// shared overflow flyout. Capacity follows the physical width alone.
pub(super) fn app_plan(state: &BarState) -> (Vec<usize>, Vec<usize>) {
    let bar = state.tokens().bar();
    app_plan_for(state, &bar)
}

/// The width-driven visible and hidden app indices for one dock bar value.
fn app_plan_for(state: &BarState, bar: &BarTokens) -> (Vec<usize>, Vec<usize>) {
    let mut order = ordered(state);
    if order.is_empty() {
        return (order, Vec::new());
    }
    let metrics = metrics(state);
    let budget = content_budget(state, bar, &metrics);
    let separator_at = separator_position(state, &order);
    let fits = |visible: usize, overflow: bool| -> bool {
        let painted = visible + usize::from(overflow);
        if painted == 0 {
            return false;
        }
        let mut width = painted as f32 * metrics.tile + (painted - 1) as f32 * metrics.gap;
        if separator_at.is_some_and(|position| position < visible) {
            width += metrics.separator_slot();
        }
        width <= budget + FIT_EPSILON
    };
    if fits(order.len(), false) {
        return (order, Vec::new());
    }
    let mut visible = order.len() - 1;
    while visible > 0 && !fits(visible, true) {
        visible -= 1;
    }
    let hidden = order.split_off(visible);
    (order, hidden)
}

/// The horizontal budget left for resting dock content beside the tray.
fn content_budget(state: &BarState, bar: &BarTokens, metrics: &DockMetrics) -> f32 {
    let bar_width = if state.bar_width.is_finite() && state.bar_width > 0.0 {
        state.bar_width
    } else {
        tokens::BAR_WIDTH
    };
    let tray_extra = if state.taskbar_tray && state.is_primary {
        tokens::BAR_DOCK_TRAY_GAP + super::tray_width(bar)
    } else {
        0.0
    };
    let margin = dock_overflow_margin(metrics);
    (bar_width - tray_extra - margin * 2.0 - metrics.side_pad * 2.0).max(0.0)
}

/// The separator sits before the first unpinned app after at least one pinned.
fn separator_position(state: &BarState, order: &[usize]) -> Option<usize> {
    order
        .iter()
        .position(|&index| entry(state, index).is_some_and(|entry| !entry.pinned))
        .filter(|&position| position > 0)
}

/// The resting display-local rectangle of the dock overflow tile.
///
/// Mirrors the painted resting layout without the hover warp so the overflow
/// flyout anchor follows the tile's real position at any display width.
fn overflow_anchor(state: &BarState, bar: &BarTokens) -> Rect {
    let metrics = metrics(state);
    let (visible, hidden) = app_plan_for(state, bar);
    let separator_at = separator_position(state, &visible);
    let mut rest = 0.0;
    for (position, _) in visible.iter().enumerate() {
        if separator_at == Some(position) {
            rest += metrics.separator_slot();
        }
        rest += metrics.tile;
        if position + 1 < visible.len() || !hidden.is_empty() {
            rest += metrics.gap;
        }
    }
    let overflow_x = rest;
    let rest_total = rest + if hidden.is_empty() { 0.0 } else { metrics.tile };
    let rest_floor = if visible.is_empty() && hidden.is_empty() {
        tokens::BAR_DOCK_EMPTY_WIDTH
    } else {
        rest_total
    } + metrics.side_pad * 2.0;
    let dock_width = rest_floor + dock_overflow_margin(&metrics) * 2.0;
    let tray_extra = if state.taskbar_tray && state.is_primary {
        tokens::BAR_DOCK_TRAY_GAP + super::tray_width(bar)
    } else {
        0.0
    };
    let bar_width = if state.bar_width.is_finite() && state.bar_width > 0.0 {
        state.bar_width
    } else {
        tokens::BAR_WIDTH
    };
    let dock_x = ((bar_width - (dock_width + tray_extra)) * 0.5).max(0.0);
    let body_top = (state.bar_height - state.edge_inset - tokens::BAR_MAX_HEIGHT).max(0.0);
    let strip_bottom = (metrics.floor_height + metrics.tile) / 2.0;
    let strip_y = tokens::BAR_MAX_HEIGHT - strip_bottom + metrics.tile - metrics.peak;
    Rect::new(
        dock_x + dock_overflow_margin(&metrics) + metrics.side_pad + overflow_x,
        body_top + strip_y,
        metrics.tile,
        metrics.peak,
    )
}

/// The paint-only overflow tile: three neutral dots that turn accent when open.
fn overflow_tile(state: &BarState, bar: &BarTokens, metrics: &DockMetrics, width: f32) -> El {
    let scale = if metrics.tile > 0.0 {
        width / metrics.tile
    } else {
        1.0
    };
    let dot = tokens::BAR_ISLAND_OVERFLOW_DOT * scale;
    let gap = tokens::BAR_ISLAND_OVERFLOW_GAP * scale;
    let open = matches!(state.flyout, FlyoutState::Overflow { .. });
    let ink = if open { bar.accent } else { bar.text_secondary };
    let mut dots = row().gap(gap).items_center();
    for _ in 0..3 {
        dots = dots.child(el().size(dot, dot).radius(dot / 2.0).fill(ink));
    }
    el().w(width)
        .h(width)
        .key("bar-overflow")
        .radius(tokens::BAR_ISLAND_TILE_RADIUS * scale)
        .center()
        .role("button")
        .label_static("More apps")
        .help("More apps")
        .child(dots)
}

/// The iOS dock body, plus the optional Windows tray cluster.
///
/// The dock element is always the resting floor width, so the root centres it
/// on a fixed point: the pointer's dock-local x never drifts when the tiles
/// magnify. The glass floor and the painted tile row grow around that stable
/// origin, and one transparent strip over the resting content is the only hit
/// region.
pub(super) fn body(state: &BarState, bar: &BarTokens, native_material: bool) -> El {
    let metrics = metrics(state);
    let (visible, hidden) = app_plan_for(state, bar);
    let empty_roster = visible.is_empty() && hidden.is_empty();
    // The dock element is widened by the maximum outward magnification on each
    // side, so the stable hit strip can cover every painted tile while its
    // resting floor stays centred on the same point.
    let margin = dock_overflow_margin(&metrics);
    let base = margin;
    // `pointer_x` is dock-local. The rest content starts at `base + side_pad`,
    // so the warp centre is the pointer's content-space x. Reduced motion
    // paints the resting ruler even while the pointer is over the dock.
    let pointer = if state.reduce_motion {
        None
    } else {
        state.pointer_x
    };
    let warp = pointer
        .map(|x| x - base - metrics.side_pad)
        .filter(|_| !empty_roster);
    let width_of = |left: f32, width: f32| match warp {
        Some(center) => dock_span(left - center, left + width - center, &metrics),
        None => width,
    };
    let edge = |rest: f32| match warp {
        Some(center) => dock_edge(&metrics, rest, center),
        None => rest,
    };
    let strip_bottom = (metrics.floor_height + metrics.tile) / 2.0;
    let strip_y = tokens::BAR_MAX_HEIGHT - strip_bottom + metrics.tile - metrics.peak;

    let separator_at = separator_position(state, &visible);
    let mut slots: Vec<DockSlot<AppId>> = Vec::with_capacity(visible.len());
    // The row is paint-only; the transparent hit strip below owns input.
    let mut tiles = row().h(metrics.peak).items_end();
    let mut rest = 0.0;
    let mut total = 0.0;
    let mut overflow_span: Option<(f32, f32)> = None;
    if empty_roster {
        total = tokens::BAR_DOCK_EMPTY_WIDTH;
        tiles = tiles.child(
            row()
                .w(total)
                .h(metrics.tile)
                .items_center()
                .justify_center()
                .child(
                    text(roster_note(state))
                        .font(bar.label_text)
                        .color(bar.text_secondary)
                        .truncate(),
                ),
        );
    }
    for (position, &index) in visible.iter().enumerate() {
        if separator_at == Some(position) {
            let slot = width_of(rest, metrics.separator_slot());
            tiles = tiles.child(separator(bar, &metrics, slot));
            let left = edge(rest);
            slots.push(DockSlot {
                app: None,
                left,
                right: left + slot,
            });
            total += slot;
            rest += metrics.separator_slot();
        }
        let Some(app_id) = entry(state, index).map(|app| app.id.clone()) else {
            continue;
        };
        let width = width_of(rest, metrics.tile);
        let lifted = match state.dock_bounce {
            Some((bounce_index, phase)) if bounce_index == index => {
                dock_bounce_offset(phase, tokens::BAR_DOCK_BOUNCE_HEIGHT)
            }
            _ => 0.0,
        };
        tiles = tiles.child(app_tile(state, bar, &metrics, index, width, lifted));
        let left = edge(rest);
        slots.push(DockSlot {
            app: Some(app_id),
            left,
            right: left + width,
        });
        total += width;
        rest += metrics.tile;
        if position + 1 < visible.len() || !hidden.is_empty() {
            let gap = width_of(rest, metrics.gap);
            tiles = tiles.child(el().w(gap).h(0.0));
            total += gap;
            rest += metrics.gap;
        }
    }
    if !hidden.is_empty() {
        let width = width_of(rest, metrics.tile);
        let left = edge(rest);
        let right = left + width;
        tiles = tiles.child(overflow_tile(state, bar, &metrics, width));
        total += width;
        rest += metrics.tile;
        overflow_span = Some((left, right));
    }

    let hovered = warp.and_then(|center| dock_hit_test(center, &metrics, &slots));
    let hover_slots = slots.clone();
    let hover_metrics = metrics;
    let secondary_slots = slots.clone();
    let press_slots = slots;
    let press_metrics = metrics;
    let side_pad = metrics.side_pad;
    let rest_floor = if empty_roster { total } else { rest } + side_pad * 2.0;
    let dock_width = rest_floor + margin * 2.0;
    let bar_width = if state.bar_width.is_finite() && state.bar_width > 0.0 {
        state.bar_width
    } else {
        tokens::BAR_WIDTH
    };
    let body_top = (state.bar_height - state.edge_inset - tokens::BAR_MAX_HEIGHT).max(0.0);
    let tray_extra = if state.taskbar_tray && state.is_primary {
        tokens::BAR_DOCK_TRAY_GAP + super::tray_width(bar)
    } else {
        0.0
    };
    let dock_x = ((bar_width - (dock_width + tray_extra)) * 0.5).max(0.0);
    let preview_anchor_y = hover_label_top(&metrics);
    let preview_peak = metrics.peak;
    let press_bar = *bar;
    let hit_strip = el()
        .absolute(0.0, strip_y)
        .w(dock_width)
        .h(metrics.peak)
        .key("bar-ios-apps")
        .fill(tokens::HIT_TARGET_FILL)
        .hit()
        .role("toolbar")
        .label_static("Dock")
        .focusable(true)
        .on_pointer_move_local(move |s: &mut BarState, pointer, tx| {
            s.pointer_x = Some(pointer.x);
            let center = pointer.x - base - side_pad;
            let now = preview::now_ms(tx.clock());
            let hit = dock_hit_test(center, &hover_metrics, &hover_slots);
            let target = hit.and_then(|app_id| {
                let app = s.apps.snapshot.apps.iter().find(|app| app.id == app_id)?;
                let slot = hover_slots
                    .iter()
                    .find(|slot| slot.app.as_ref() == Some(&app_id))?;
                let rect = dock_target_rect(
                    dock_x,
                    body_top,
                    preview_anchor_y,
                    base + side_pad,
                    slot,
                    preview_peak,
                );
                Some((app.id.clone(), app.running, rect))
            });
            if let Some((app, running, rect)) = target {
                let _ = preview::hover_app(s, &app, rect, running, now);
            } else {
                let _ = preview::leave_all(s, now);
            }
            tx.animated();
        })
        .on_hover_change(move |s: &mut BarState, inside, tx| {
            if !inside {
                s.pointer_x = None;
                let _ = preview::leave_all(s, preview::now_ms(tx.clock()));
                tx.animated();
            }
        })
        .on_press_tx(move |s: &mut BarState, tx| {
            let x = tx.press_point().map(|press| press.x).or(s.pointer_x);
            let Some(x) = x else {
                return;
            };
            let content = x - base - side_pad;
            if let Some((left, right)) = overflow_span
                && content >= left
                && content < right
            {
                s.menu = None;
                let open = matches!(s.flyout, FlyoutState::Overflow { .. });
                let next = if open {
                    flyout_step(&s.flyout, FlyoutEvent::Close).0
                } else {
                    let anchor = overflow_anchor(s, &press_bar);
                    flyout_step(&s.flyout, FlyoutEvent::Open(FlyoutKind::Overflow, anchor)).0
                };
                s.flyout = next;
                return;
            }
            let Some(app_id) = dock_hit_test(content, &press_metrics, &press_slots) else {
                return;
            };
            let Some(app) = s.apps.snapshot.apps.iter().find(|app| app.id == app_id) else {
                return;
            };
            let app_id = app.id.clone();
            let hwnd = app.windows.first().map_or(0, |window| window.hwnd);
            let _ = preview::click_app(s);
            activate(s, app_id, hwnd);
        })
        .on_secondary_press_local(move |s: &mut BarState, press, _tx| {
            let content = press.x - base - side_pad;
            let Some(app_id) = dock_hit_test(content, &metrics, &secondary_slots) else {
                return;
            };
            if !s.apps.snapshot.apps.iter().any(|app| app.id == app_id) {
                return;
            }
            let anchor = press.window();
            let _ = s.open_app_menu(app_id, anchor.x, anchor.y);
        });

    let floor_width = total + side_pad * 2.0;
    let floor_top = tokens::BAR_MAX_HEIGHT - metrics.floor_height;
    let floor_x = base + edge(0.0);
    let native = native_material || state.native_glass_available();
    let blur = state.fixture_glass();
    let mut dock = el()
        .w(dock_width)
        .h(tokens::BAR_MAX_HEIGHT)
        .key("bar-ios")
        .child(
            glass_plate(floor_width, metrics.floor_height, native, blur)
                .key("bar-ios-floor")
                .absolute(floor_x, floor_top),
        )
        .child(tiles.w(total).absolute(floor_x + side_pad, strip_y))
        .child(hit_strip);

    if let Some(app_id) = hovered
        && let Some(app) = state.apps.snapshot.apps.iter().find(|app| app.id == app_id)
    {
        let x = (pointer.unwrap_or(0.0) - tokens::BAR_DOCK_LABEL_WIDTH / 2.0)
            .clamp(0.0, (dock_width - tokens::BAR_DOCK_LABEL_WIDTH).max(0.0));
        dock = dock.child(hover_label(bar, &metrics, app, x));
    }

    let mut group = row()
        .h(tokens::BAR_MAX_HEIGHT)
        .items_end()
        .gap(tokens::BAR_DOCK_TRAY_GAP)
        .child(dock);
    if state.taskbar_tray && state.is_primary {
        group = group.child(tray_plate(state, bar, &metrics, native_material));
    }
    group
}

/// The hovered dock tile rect that anchors the legacy preview above it.
///
/// Uses the hovered tile's painted pointer centre, the resting dock width
/// and the hover-label top so the preview stacks above the hovered app label
/// in both the proxy and the live overlay presentation.
pub(super) fn preview_target_rect(state: &BarState, bar: &BarTokens) -> Option<Rect> {
    let index = super::hovered_app_index(state)?;
    let pointer = state.pointer_x?;
    let (visible, hidden) = app_plan_for(state, bar);
    if !visible.contains(&index) {
        return None;
    }
    let metrics = metrics(state);
    let separator_at = separator_position(state, &visible);
    let mut rest = 0.0;
    for (position, _) in visible.iter().enumerate() {
        if separator_at == Some(position) {
            rest += metrics.separator_slot();
        }
        rest += metrics.tile;
        if position + 1 < visible.len() || !hidden.is_empty() {
            rest += metrics.gap;
        }
    }
    if !hidden.is_empty() {
        rest += metrics.tile;
    }
    let rest_floor = if visible.is_empty() && hidden.is_empty() {
        tokens::BAR_DOCK_EMPTY_WIDTH
    } else {
        rest
    } + metrics.side_pad * 2.0;
    let dock_width = rest_floor + dock_overflow_margin(&metrics) * 2.0;
    let tray_extra = if state.taskbar_tray && state.is_primary {
        tokens::BAR_DOCK_TRAY_GAP + super::tray_width(bar)
    } else {
        0.0
    };
    let bar_width = if state.bar_width.is_finite() && state.bar_width > 0.0 {
        state.bar_width
    } else {
        bar.width
    };
    let dock_x = ((bar_width - (dock_width + tray_extra)) * 0.5).max(0.0);
    let body_top = (state.bar_height - state.edge_inset - tokens::BAR_MAX_HEIGHT).max(0.0);
    Some(Rect::new(
        dock_x + pointer - metrics.tile * 0.5,
        body_top + hover_label_top(&metrics),
        metrics.tile,
        metrics.peak,
    ))
}

/// Resolve one dock hit slot into its display-local app target rectangle.
///
/// `slot.left` and `slot.right` are content-space strip coordinates including
/// the magnification warp; `content_offset` adds the magnified margin and side
/// padding. The target's top is the dock hover-label anchor, so the preview
/// stacks above the hovered app label.
#[must_use]
pub(crate) fn dock_target_rect(
    dock_x: f32,
    body_top: f32,
    anchor_y: f32,
    content_offset: f32,
    slot: &DockSlot<AppId>,
    peak: f32,
) -> Rect {
    Rect::new(
        dock_x + content_offset + slot.left,
        body_top + anchor_y,
        (slot.right - slot.left).max(0.0),
        peak,
    )
}

/// The resting tray-chevron rectangle beside the dock, in display points.
///
/// Mirrors the resting floor width without the hover warp; pressing the
/// chevron happens with the pointer away from the dock, so the anchor matches
/// the painted target and only feeds the flyout placement.
pub(super) fn tray_chevron_anchor(
    state: &BarState,
    bar: &BarTokens,
) -> super::super::geometry::Rect {
    let metrics = metrics(state);
    let (visible, hidden) = app_plan_for(state, bar);
    let separator_at = separator_position(state, &visible);
    let mut total = 0.0;
    let mut rest = 0.0;
    if visible.is_empty() && hidden.is_empty() {
        total = tokens::BAR_DOCK_EMPTY_WIDTH;
    } else {
        for (position, &index) in visible.iter().enumerate() {
            if separator_at == Some(position) {
                let slot = metrics.separator_slot();
                total += slot;
                rest += slot;
            }
            if entry(state, index).is_none() {
                continue;
            }
            total += metrics.tile;
            rest += metrics.tile;
            if position + 1 < visible.len() || !hidden.is_empty() {
                total += metrics.gap;
                rest += metrics.gap;
            }
        }
        if !hidden.is_empty() {
            total += metrics.tile;
            rest += metrics.tile;
        }
    }
    let rest_floor = if visible.is_empty() && hidden.is_empty() {
        total
    } else {
        rest
    } + metrics.side_pad * 2.0;
    let dock_width = rest_floor + dock_overflow_margin(&metrics) * 2.0;
    let tray_width = super::tray_width(bar);
    let group_width = dock_width + tokens::BAR_DOCK_TRAY_GAP + tray_width;
    let start_x = ((state.bar_width - group_width) / 2.0).max(0.0);
    let tray_x = start_x + dock_width + tokens::BAR_DOCK_TRAY_GAP + bar.tray_padding;
    let body_top = (state.bar_height - state.edge_inset - tokens::BAR_MAX_HEIGHT).max(0.0);
    let tray_y = body_top + tokens::BAR_MAX_HEIGHT - (metrics.floor_height + bar.tray_height) / 2.0;
    super::super::geometry::Rect::new(tray_x, tray_y, bar.tray_target, bar.tray_height)
}

/// The iOS dark glass dock recipe: the deep blue-black translucent glass
/// gradient (#0C0F14 55% to #05070A 66%), 55/22% crisp white rim, 8% top sheen
/// and the 0 10 28 34% shadow, with the tuned Rune Glass parameters (0.28
/// luminosity, 0.08 tint opacity, saturation 1.6) when the host can blur.
fn dock_glass_recipe() -> glass::GlassRecipe {
    let mut recipe = glass::ios::glass();
    recipe.gradient = Some((
        ios_tokens::IOS_DOCK_GLASS_TOP,
        ios_tokens::IOS_DOCK_GLASS_BOTTOM,
    ));
    recipe.fallback = ios_tokens::IOS_DOCK_GLASS_FALLBACK;
    recipe.rim_top = ios_tokens::IOS_DOCK_RIM_TOP;
    recipe.rim_bottom = ios_tokens::IOS_DOCK_RIM_BOTTOM;
    recipe.rim_width = tokens::BAR_DOCK_RIM_WIDTH;
    recipe.sheen = ios_tokens::IOS_GLASS_SHEEN;
    recipe.shadows = &[ios_tokens::IOS_GLASS_SHADOW];
    recipe.radius = tokens::BAR_DOCK_FLOOR_RADIUS;
    recipe.material = Some(
        MaterialParams::new()
            .tint(ios_tokens::IOS_GLASS_TINT)
            .tint_opacity(ios_tokens::IOS_DOCK_TINT_OPACITY)
            .luminosity_opacity(ios_tokens::IOS_DOCK_LUMINOSITY)
            .saturation(ios_tokens::IOS_DOCK_SATURATION),
    );
    recipe
}

/// The painted-glass floor: the shared dark Liquid Glass surface with the
/// dock recipe, a top sheen child and the dense fallback when the host cannot
/// blur.
fn glass_plate(width: f32, height: f32, native_material: bool, fixture_blur: f32) -> El {
    let radius = tokens::BAR_DOCK_FLOOR_RADIUS.min(height / 2.0);
    let recipe = dock_glass_recipe();
    glass::glass_surface(
        el().w(width).h(height),
        &recipe,
        native_material,
        fixture_blur,
    )
    .radius(radius)
    .continuous_corners()
    .clip_rounded(radius)
    .child(glass::sheen(radius, recipe.sheen))
}

/// One separator slot: a 1 pt bone hairline centred in its extra width.
fn separator(bar: &BarTokens, metrics: &DockMetrics, width: f32) -> El {
    el().w(width)
        .h(metrics.tile)
        .key("bar-ios-separator")
        .items_end()
        .justify_center()
        .child(
            el().w(metrics.separator_width)
                .h(metrics.separator_height)
                .radius(metrics.separator_width / 2.0)
                .fill(bar.rim),
        )
}

/// One app tile: artwork bottom-anchored, a mono running dot and an optional
/// launch lift. The tile's bottom is the strip's bottom; only its top moves.
/// The tile is paint-only: it owns no `.hit()` and no focus, so the strip is the
/// single app target.
fn app_tile(
    state: &BarState,
    bar: &BarTokens,
    metrics: &DockMetrics,
    index: usize,
    width: f32,
    lift: f32,
) -> El {
    let Some(app) = entry(state, index) else {
        return el().w(width);
    };
    let scale = if metrics.tile > 0.0 {
        width / metrics.tile
    } else {
        1.0
    };
    let artwork_size = metrics.artwork * scale;
    let radius = metrics.artwork_radius * scale;
    let bottom_inset = (metrics.tile - metrics.artwork) / 2.0;
    let artwork_top = (width - bottom_inset - artwork_size).max(0.0);
    let dot_center = width - bottom_inset + metrics.dot_offset;
    let dot_top = dot_center - metrics.dot_height / 2.0;

    let mut artwork = el()
        .size(artwork_size, artwork_size)
        .radius(radius)
        .continuous_corners()
        .absolute((width - artwork_size) / 2.0, artwork_top)
        .center();
    if let Some(pixels) = state.app_icon(&app.id) {
        artwork = artwork.child(el().w_full().h_full().pixels_fit(pixels, SurfaceFit::Fit));
    } else {
        artwork =
            artwork.child(icon(&icons_ios::GRID_ICON, artwork_size).color(bar.text_secondary));
    }

    let mut tile = el()
        .w(width)
        .h(width)
        // Stable app identity, never the snapshot index: a foreground
        // refresh permutes the snapshot while the dock order stays fixed.
        .key(format!("bar-app-{}", app.id))
        .role("button")
        .label(app_label(app))
        .help(app_label(app))
        .child(artwork);
    if app.running || app.foreground {
        tile = tile.child(
            el().w(metrics.dot_width)
                .h(metrics.dot_height)
                .radius(metrics.dot_width / 2.0)
                .fill(tokens::BAR_DOCK_DOT)
                .absolute((width - metrics.dot_width) / 2.0, dot_top),
        );
    }
    if lift > 0.0 {
        tile = tile.offset(0.0, -lift);
    }
    tile
}

/// The hover label's top inside the dock, in dock-local points.
///
/// Shared by the painted label and the preview anchor so the popup stacks
/// above the label instead of drawing its caret over the text.
fn hover_label_top(metrics: &DockMetrics) -> f32 {
    let peak_artwork = metrics.artwork * metrics.peak / metrics.tile.max(1.0);
    tokens::BAR_MAX_HEIGHT
        - metrics.pad
        - peak_artwork
        - tokens::BAR_DOCK_LABEL_GAP
        - tokens::BAR_DOCK_LABEL_HEIGHT
}

/// The app name plate above the peak artwork.
fn hover_label(bar: &BarTokens, metrics: &DockMetrics, app: &AppEntry, x: f32) -> El {
    row()
        .absolute(x, hover_label_top(metrics))
        .w(tokens::BAR_DOCK_LABEL_WIDTH)
        .h(tokens::BAR_DOCK_LABEL_HEIGHT)
        .radius(tokens::BAR_DOCK_LABEL_RADIUS)
        .continuous_corners()
        .fill(tokens::BAR_DOCK_LABEL_FILL)
        .px(tokens::BAR_DOCK_LABEL_PADDING_X)
        .py(tokens::BAR_DOCK_LABEL_PADDING_Y)
        .center()
        .child(
            text(app.name.clone())
                .font(tokens::BAR_DOCK_LABEL_TEXT)
                .color(bar.text)
                .truncate(),
        )
}

/// The optional Windows tray cluster beside the dock: Wi-Fi, volume, battery,
/// clock and notifications. It keeps the same painted glass as the floor.
fn tray_plate(
    state: &BarState,
    bar: &BarTokens,
    metrics: &DockMetrics,
    native_material: bool,
) -> El {
    let width = super::tray_width(bar);
    let height = metrics.floor_height;
    let native = native_material || state.native_glass_available();
    glass_plate(width, height, native, state.fixture_glass())
        .key("bar-ios-tray")
        .justify_center()
        .child(tray_row(state, bar, bar.segment))
}
