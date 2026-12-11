//! The macOS Dock: one painted-glass floor, a shared-edge warped ruler and
//! bottom-anchored artwork that grows upward.
//!
//! The view is pure. Pointer movement is the only driver of magnification; when
//! the pointer is absent every tile sits at its measured rest pitch. The floor
//! is drawn as a sibling behind the tiles so the magnified artwork and the
//! hover label may paint above it without being clipped. When the window
//! reports blur support the floor also asks for Rune's per-element system
//! material; the authored gradient, rim and shadow remain the fallback.

use openotch_platform::taskbar::AppEntry;
use openotch_ui::rune::{El, SurfaceFit, SystemMaterial, el, row, text};
use openotch_ui::theme::BarTokens;
use openotch_ui::tokens;

use super::super::BarState;
use super::super::geometry::{DockMetrics, dock_bounce_offset, dock_span};
use super::{activate, app_label, entry, initial, ordered};

/// The measured Tahoe dock metrics.
fn metrics() -> DockMetrics {
    DockMetrics {
        tile: tokens::BAR_MACOS_TILE,
        artwork: tokens::BAR_MACOS_ARTWORK,
        artwork_radius: tokens::BAR_MACOS_ARTWORK_RADIUS,
        gap: tokens::BAR_MACOS_GAP,
        pad: tokens::BAR_MACOS_PAD,
        side_pad: tokens::BAR_MACOS_SIDE_PAD,
        floor_height: tokens::BAR_MACOS_HEIGHT,
        floor_radius: tokens::BAR_MACOS_FLOOR_RADIUS,
        separator_width: tokens::BAR_MACOS_SEPARATOR_WIDTH,
        separator_height: tokens::BAR_MACOS_SEPARATOR_HEIGHT,
        separator_extra: tokens::BAR_MACOS_SEPARATOR_EXTRA,
        dot_width: tokens::BAR_MACOS_DOT_WIDTH,
        dot_height: tokens::BAR_MACOS_DOT_HEIGHT,
        dot_offset: tokens::BAR_MACOS_DOT_OFFSET,
        peak: tokens::BAR_MACOS_PEAK,
        influence: tokens::BAR_MACOS_INFLUENCE,
    }
}

/// One rest-space span a press can target.
#[derive(Clone, Copy)]
struct Span {
    index: usize,
    left: f32,
    right: f32,
}

/// The macOS Dock body.
pub(super) fn body(state: &BarState, bar: &BarTokens, native_material: bool) -> El {
    let metrics = metrics();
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
        .h(metrics.tile)
        .items_end()
        .key("bar-macos-apps")
        .hit()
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
                dock_bounce_offset(phase, tokens::BAR_MACOS_BOUNCE_HEIGHT)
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

    let floor_width = total + metrics.side_pad * 2.0;
    let strip_bottom = (metrics.floor_height + metrics.tile) / 2.0;
    let body_height = tokens::BAR_MAX_HEIGHT;
    let floor_top = body_height - metrics.floor_height;
    let hovered = pointer.and_then(|pointer| {
        spans
            .iter()
            .find(|span| pointer >= span.left && pointer < span.right)
            .map(|span| (pointer, *span))
    });
    let press_spans = spans;
    strip = strip.on_press(move |s: &mut BarState| {
        let Some(x) = s.pointer_x else {
            return;
        };
        let Some(span) = press_spans
            .iter()
            .find(|span| x >= span.left && x < span.right)
        else {
            return;
        };
        let Some(app) = s.apps.snapshot.apps.get(span.index) else {
            return;
        };
        let hwnd = app.windows.first().map_or(0, |window| window.hwnd);
        activate(s, app.id.clone(), hwnd);
    });
    let mut container = el()
        .w(floor_width)
        .h(body_height)
        .key("bar-macos")
        .child(floor(&metrics, floor_width, native_material).absolute(0.0, floor_top))
        .child(
            strip
                .w(total)
                .absolute(metrics.side_pad, body_height - strip_bottom),
        );

    if let Some((pointer, span)) = hovered
        && let Some(app) = entry(state, span.index)
    {
        let x = (metrics.side_pad + pointer - tokens::BAR_MACOS_LABEL_WIDTH / 2.0)
            .clamp(0.0, (floor_width - tokens::BAR_MACOS_LABEL_WIDTH).max(0.0));
        container = container.child(hover_label(bar, &metrics, app, x, body_height));
    }

    container
}

/// The painted-glass floor: gradient, white top/bottom rim, contact shadow and
/// an optional per-element system material.
fn floor(metrics: &DockMetrics, width: f32, native_material: bool) -> El {
    let mut floor = el()
        .w(width)
        .h(metrics.floor_height)
        .radius(metrics.floor_radius)
        .continuous_corners()
        .fill(tokens::BAR_MACOS_FLOOR_BOTTOM)
        .gradient(tokens::BAR_MACOS_FLOOR_TOP, tokens::BAR_MACOS_FLOOR_BOTTOM)
        .border_gradient(
            tokens::BAR_MACOS_RIM_WIDTH,
            tokens::BAR_MACOS_RIM_TOP,
            tokens::BAR_MACOS_RIM_BOTTOM,
        )
        .box_shadow(tokens::BAR_MACOS_SHADOW);
    if native_material {
        floor = floor.system_material(SystemMaterial::Glass);
    }
    floor
}

/// One separator slot: a 1 x 50 bone hairline centred in its extra width.
fn separator(bar: &BarTokens, metrics: &DockMetrics, width: f32) -> El {
    el().w(width)
        .h(metrics.tile)
        .key("bar-macos-separator")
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
        .focusable(true)
        .child(artwork);
    if app.running || app.foreground {
        tile = tile.child(
            el().w(metrics.dot_width)
                .h(metrics.dot_height)
                .radius(metrics.dot_width / 2.0)
                .fill(bar.live)
                .absolute((width - metrics.dot_width) / 2.0, dot_top),
        );
    }
    if lift > 0.0 {
        tile = tile.offset(0.0, -lift);
    }
    tile
}

/// The app name plate above the peak artwork.
fn hover_label(
    bar: &BarTokens,
    metrics: &DockMetrics,
    app: &AppEntry,
    x: f32,
    body_height: f32,
) -> El {
    let peak_artwork = metrics.artwork * metrics.peak / metrics.tile;
    let y = body_height
        - metrics.pad
        - peak_artwork
        - tokens::BAR_MACOS_LABEL_GAP
        - tokens::BAR_MACOS_LABEL_HEIGHT;
    row()
        .absolute(x, y)
        .w(tokens::BAR_MACOS_LABEL_WIDTH)
        .h(tokens::BAR_MACOS_LABEL_HEIGHT)
        .radius(tokens::BAR_MACOS_LABEL_RADIUS)
        .continuous_corners()
        .fill(tokens::BAR_MACOS_LABEL_FILL)
        .px(tokens::BAR_MACOS_LABEL_PADDING_X)
        .py(tokens::BAR_MACOS_LABEL_PADDING_Y)
        .center()
        .child(
            text(app.name.clone())
                .font(tokens::BAR_MACOS_LABEL_TEXT)
                .color(bar.text)
                .truncate(),
        )
}
