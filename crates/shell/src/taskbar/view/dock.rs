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

use openotch_platform::taskbar::AppEntry;
use openotch_ui::rune::{El, SurfaceFit, SystemMaterial, el, row, text};
use openotch_ui::theme::BarTokens;
use openotch_ui::tokens;

use super::super::BarState;
use super::super::geometry::{DockMetrics, dock_bounce_offset, dock_edge, dock_span};
use super::{activate, app_label, entry, initial, ordered, roster_note, tray_row};

/// The measured dock metrics for the selected size.
fn metrics(state: &BarState) -> DockMetrics {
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

/// One rest-space span a press can target.
#[derive(Clone, Copy)]
struct Span {
    index: usize,
    left: f32,
    right: f32,
}

/// The app index under `pointer`, mapped through the painted warp.
///
/// `pointer` is the local strip x. A tile's displayed edges come from the same
/// `dock_edge` map the view paints with, so the hit index always matches the
/// icon the user sees, including during magnification.
fn span_at(pointer: f32, spans: &[Span], metrics: &DockMetrics) -> Option<usize> {
    spans
        .iter()
        .find(|span| {
            let left = dock_edge(metrics, span.left, pointer);
            let right = dock_edge(metrics, span.right, pointer);
            pointer >= left && pointer < right
        })
        .map(|span| span.index)
}

/// The iOS dock body, plus the optional Windows tray cluster.
pub(super) fn body(state: &BarState, bar: &BarTokens, native_material: bool) -> El {
    let metrics = metrics(state);
    let pointer = state.pointer_x;
    let width_of = |left: f32, width: f32| match pointer {
        Some(pointer) => dock_span(left - pointer, left + width - pointer, &metrics),
        None => width,
    };

    let order = ordered(state);
    let separator_at = order
        .iter()
        .position(|&index| entry(state, index).is_some_and(|entry| !entry.pinned))
        .filter(|&position| position > 0);
    let mut spans = Vec::with_capacity(order.len());
    let mut strip = row()
        .h(metrics.peak)
        .items_end()
        .key("bar-ios-apps")
        .hit()
        .role("toolbar")
        .label_static("Dock")
        .focusable(true)
        .on_pointer_move_local(|s: &mut BarState, pointer, tx| {
            s.pointer_x = Some(pointer.x);
            tx.animated();
        })
        .on_hover_change(|s: &mut BarState, inside, tx| {
            if !inside {
                s.pointer_x = None;
                tx.animated();
            }
        });
    let mut rest = 0.0;
    let mut total = 0.0;
    if order.is_empty() {
        total = tokens::BAR_DOCK_EMPTY_WIDTH;
        strip = strip.child(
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
    for (position, &index) in order.iter().enumerate() {
        if separator_at == Some(position) {
            let slot = width_of(rest, metrics.separator_slot());
            strip = strip.child(separator(bar, &metrics, slot));
            total += slot;
            rest += metrics.separator_slot();
        }
        if entry(state, index).is_none() {
            continue;
        }
        let width = width_of(rest, metrics.tile);
        let lifted = match state.dock_bounce {
            Some((bounce_index, phase)) if bounce_index == index => {
                dock_bounce_offset(phase, tokens::BAR_DOCK_BOUNCE_HEIGHT)
            }
            _ => 0.0,
        };
        strip = strip.child(app_tile(state, bar, &metrics, index, width, lifted));
        spans.push(Span {
            index,
            left: rest,
            right: rest + metrics.tile,
        });
        total += width;
        rest += metrics.tile;
        if position + 1 < order.len() {
            let gap = width_of(rest, metrics.gap);
            strip = strip.child(el().w(gap).h(0.0));
            total += gap;
            rest += metrics.gap;
        }
    }

    let hovered = pointer.and_then(|pointer| span_at(pointer, &spans, &metrics));
    let press_spans = spans;
    let press_metrics = metrics;
    strip = strip.on_press_tx(move |s: &mut BarState, tx| {
        let x = tx.press_point().map(|press| press.x).or(s.pointer_x);
        let Some(x) = x else {
            return;
        };
        let Some(index) = span_at(x, &press_spans, &press_metrics) else {
            return;
        };
        let Some(app) = s.apps.snapshot.apps.get(index) else {
            return;
        };
        let hwnd = app.windows.first().map_or(0, |window| window.hwnd);
        activate(s, app.id.clone(), hwnd);
    });

    let floor_width = total + metrics.side_pad * 2.0;
    let strip_bottom = (metrics.floor_height + metrics.tile) / 2.0;
    let floor_top = tokens::BAR_MAX_HEIGHT - metrics.floor_height;
    let strip_y = tokens::BAR_MAX_HEIGHT - strip_bottom + metrics.tile - metrics.peak;
    let mut dock = el()
        .w(floor_width)
        .h(tokens::BAR_MAX_HEIGHT)
        .key("bar-ios")
        .child(
            glass_plate(floor_width, metrics.floor_height, native_material)
                .absolute(0.0, floor_top),
        )
        .child(strip.w(total).absolute(metrics.side_pad, strip_y));

    if let Some(index) = hovered
        && let Some(app) = entry(state, index)
    {
        let x = (metrics.side_pad + pointer.unwrap_or(0.0) - tokens::BAR_DOCK_LABEL_WIDTH / 2.0)
            .clamp(0.0, (floor_width - tokens::BAR_DOCK_LABEL_WIDTH).max(0.0));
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

/// The painted-glass floor: tint, inner gradient, white top/bottom rim,
/// contact shadow and an optional per-element system material.
fn glass_plate(width: f32, height: f32, native_material: bool) -> El {
    let radius = tokens::BAR_DOCK_FLOOR_RADIUS.min(height / 2.0);
    let mut plate = el()
        .w(width)
        .h(height)
        .radius(radius)
        .continuous_corners()
        .fill(tokens::BAR_DOCK_GLASS_BOTTOM)
        .gradient(tokens::BAR_DOCK_GLASS_TOP, tokens::BAR_DOCK_GLASS_BOTTOM)
        .border_gradient(
            tokens::BAR_DOCK_RIM_WIDTH,
            tokens::BAR_DOCK_RIM_TOP,
            tokens::BAR_DOCK_RIM_BOTTOM,
        )
        .box_shadow(tokens::BAR_DOCK_SHADOW)
        .clip_rounded(radius)
        .child(
            el().pin(
                Some(tokens::BAR_DOCK_RIM_WIDTH),
                Some(tokens::BAR_DOCK_RIM_WIDTH),
                Some(tokens::BAR_DOCK_RIM_WIDTH),
                Some(tokens::BAR_DOCK_RIM_WIDTH),
            )
            .radius((radius - tokens::BAR_DOCK_RIM_WIDTH).max(0.0))
            .continuous_corners()
            .gradient(tokens::BAR_DOCK_INNER_TOP, tokens::BAR_DOCK_INNER_BOTTOM),
        );
    if native_material {
        plate = plate.system_material(SystemMaterial::Glass);
    }
    plate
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
    if let Some(pixels) = state.apps.icon(index) {
        artwork = artwork.child(el().w_full().h_full().pixels_fit(pixels, SurfaceFit::Fit));
    } else {
        artwork = artwork
            .fill(bar.text_secondary.alpha(tokens::CHIP_TINT_ALPHA))
            .child(text(initial(app)).font(bar.label_text).color(bar.text));
    }

    let mut tile = el()
        .w(width)
        .h(width)
        .key(format!("bar-app-{index}"))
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

/// The app name plate above the peak artwork.
fn hover_label(bar: &BarTokens, metrics: &DockMetrics, app: &AppEntry, x: f32) -> El {
    let peak_artwork = metrics.artwork * metrics.peak / metrics.tile.max(1.0);
    let y = tokens::BAR_MAX_HEIGHT
        - metrics.pad
        - peak_artwork
        - tokens::BAR_DOCK_LABEL_GAP
        - tokens::BAR_DOCK_LABEL_HEIGHT;
    row()
        .absolute(x, y)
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
    let width = super::tray_width();
    let height = metrics.floor_height;
    glass_plate(width, height, native_material)
        .key("bar-ios-tray")
        .justify_center()
        .child(tray_row(state, bar, bar.segment))
}
