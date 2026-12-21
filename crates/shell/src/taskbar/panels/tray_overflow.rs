//! The compact icon-only tray-overflow strip: hidden icons in a tight row.
//!
//! Mirrors the native hidden-icons flyout: a small dark panel holding one
//! horizontal strip of small square icon cells with tight gaps and padding.
//! There is no header, no per-icon text label, no Manage row and no
//! removable-drive list; accessible names and tooltips carry the text. The
//! strip stays a single row up to eight icons, shrinks eight cells to fit the
//! compact width cap, wraps only past eight icons and scrolls when the height
//! cap or runtime room clamps it. Loading, empty and unavailable states are a
//! single small written caption. The view performs no OS call; pressing a
//! target only emits an invoke command through the bar state.

use openotch_platform::tray_overflow::TrayIcon;
use openotch_ui::rune::{El, ScrollSpec, SurfaceFit, col, el, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens, RimStyle};
use openotch_ui::tokens;

use super::super::BarState;
use super::super::tray_overflow::{TrayOverflowPhase, monogram_label};
use super::{PanelRoom, focus_ink};

/// Tiny loading caption.
const LOADING_COPY: &str = "Reading tray icons...";
/// Tiny empty caption.
const EMPTY_COPY: &str = "No hidden tray icons";
/// Tiny unavailable caption.
const UNAVAILABLE_COPY: &str = "Tray icons unavailable";
/// Fallback unavailable detail when the worker gave no reason.
const UNAVAILABLE_DETAIL: &str = "The hidden tray icons could not be read";

/// The outer rim thickness the `FilledPlate` shell adds around the body.
fn rim_extra(panel: &PanelTokens) -> f32 {
    if matches!(panel.rim_style, RimStyle::FilledPlate) {
        panel.rim * 2.0
    } else {
        0.0
    }
}

/// Resolved geometry of the icon-only strip for the current items.
#[derive(Clone, Copy)]
struct StripGrid {
    /// Icons per row (up to the column cap).
    columns: usize,
    /// Square cell edge in points; shrinks only when eight cells exceed the cap.
    cell: f32,
    /// Number of rows.
    rows: usize,
}

/// Resolve the strip grid, or `None` when the flyout shows a caption.
fn strip_grid(state: &BarState, panel: &PanelTokens) -> Option<StripGrid> {
    if state.tray_overflow.phase != TrayOverflowPhase::Ready {
        return None;
    }
    let count = state.tray_overflow.items.len();
    if count == 0 {
        return None;
    }
    let overflow = &panel.tray_overflow;
    let gap = tokens::TRAY_OVERFLOW_GRID_GAP;
    let padding = tokens::TRAY_OVERFLOW_PADDING;
    let columns = count.min(overflow.columns.max(1));
    let gaps = (columns.saturating_sub(1)) as f32 * gap;
    let inner_max = (overflow.width - 2.0 * padding - rim_extra(panel)).max(1.0);
    let natural_inner = columns as f32 * overflow.row + gaps;
    let cell = if natural_inner > inner_max {
        ((inner_max - gaps) / columns as f32).max(1.0)
    } else {
        overflow.row
    };
    Some(StripGrid {
        columns,
        cell,
        rows: count.div_ceil(columns),
    })
}

/// The content-driven strip or caption size, clamped to the cap and room.
pub(super) fn tray_overflow_size(
    state: &BarState,
    panel: &PanelTokens,
    room: PanelRoom,
) -> (f32, f32) {
    let overflow = &panel.tray_overflow;
    let gap = tokens::TRAY_OVERFLOW_GRID_GAP;
    let padding = tokens::TRAY_OVERFLOW_PADDING;
    let rim = rim_extra(panel);
    let notice = if state.tray_overflow.notice.is_some() {
        overflow.empty_height + gap
    } else {
        0.0
    };
    let (width, height) = match strip_grid(state, panel) {
        Some(grid) => {
            let inner_w =
                grid.columns as f32 * grid.cell + (grid.columns.saturating_sub(1)) as f32 * gap;
            let inner_h = grid.rows as f32 * grid.cell + (grid.rows.saturating_sub(1)) as f32 * gap;
            (
                inner_w + padding * 2.0 + rim,
                inner_h + notice + padding * 2.0 + rim,
            )
        }
        None => (
            tokens::TRAY_OVERFLOW_CAPTION_WIDTH + rim,
            overflow.empty_height + notice + padding * 2.0 + rim,
        ),
    };
    (
        width.min(overflow.width).min(room.width),
        height.min(overflow.max_height).min(room.height),
    )
}

/// The tray-overflow flyout body for one panel value.
pub(super) fn tray_overflow_panel(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let gap = tokens::TRAY_OVERFLOW_GRID_GAP;
    let mut body = col().w_full().h_full().min_h(0.0).gap(gap);
    if state.tray_overflow.notice.is_some() {
        body = body.child(notice_row(state, bar, panel));
    }
    let content = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .key("tray-overflow-content")
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(tokens::TRAY_OVERFLOW_SCROLL_FADE)
        .child(probe_section(state, bar, panel));
    body.child(content)
}

/// The hidden-icon strip or one small written caption.
fn probe_section(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let overflow = &panel.tray_overflow;
    match &state.tray_overflow.phase {
        TrayOverflowPhase::Loading => caption_row(
            bar,
            overflow.empty_height,
            "tray-overflow-loading",
            LOADING_COPY,
            String::from(LOADING_COPY),
            String::from(LOADING_COPY),
        ),
        TrayOverflowPhase::Unavailable(reason) => {
            let detail = reason.trim();
            let detail = if detail.is_empty() {
                UNAVAILABLE_DETAIL
            } else {
                detail
            };
            let accessible = format!("{UNAVAILABLE_COPY}: {detail}");
            caption_row(
                bar,
                overflow.empty_height,
                "tray-overflow-unavailable",
                UNAVAILABLE_COPY,
                accessible.clone(),
                accessible,
            )
        }
        TrayOverflowPhase::Ready if state.tray_overflow.items.is_empty() => caption_row(
            bar,
            overflow.empty_height,
            "tray-overflow-empty",
            EMPTY_COPY,
            String::from(EMPTY_COPY),
            String::from(EMPTY_COPY),
        ),
        TrayOverflowPhase::Ready => item_grid(state, bar, panel),
    }
}

/// One tiny status caption with the full reason kept accessible.
fn caption_row(
    bar: &BarTokens,
    height: f32,
    key: &'static str,
    visible: &str,
    accessible: String,
    help: String,
) -> El {
    row()
        .w_full()
        .h(height)
        .key(key)
        .items_center()
        .role("status")
        .label(accessible)
        .help(help)
        .child(
            text(visible.to_owned())
                .font(tokens::TRAY_OVERFLOW_BODY_TEXT)
                .color(bar.text_secondary)
                .w_full()
                .truncate(),
        )
}

/// One compact alert line for a failed invoke with a full accessible reason.
fn notice_row(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let notice = state.tray_overflow.notice.clone().unwrap_or_default();
    row()
        .w_full()
        .h(panel.tray_overflow.empty_height)
        .key("tray-overflow-notice")
        .items_center()
        .role("alert")
        .label(notice.clone())
        .help(notice.clone())
        .child(
            text(notice)
                .font(tokens::TRAY_OVERFLOW_BODY_TEXT)
                .color(bar.text_secondary)
                .w_full()
                .truncate(),
        )
}

/// The icon strip: one row when the icons fit, wrapping past the column cap.
fn item_grid(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let gap = tokens::TRAY_OVERFLOW_GRID_GAP;
    let Some(grid) = strip_grid(state, panel) else {
        return col();
    };
    let mut list = col().key("tray-overflow-list").gap(gap);
    for (row_index, chunk) in state.tray_overflow.items.chunks(grid.columns).enumerate() {
        let mut line = row().gap(gap).items_center();
        for (column_index, item) in chunk.iter().enumerate() {
            let index = row_index * grid.columns + column_index;
            line = line.child(item_cell(state, bar, panel, index, item, grid.cell));
        }
        list = list.child(line);
    }
    list
}

/// One icon-only cell: real extracted pixels or a small monogram plate.
///
/// The accessible label and tooltip carry the name; no text is painted under
/// or beside the icon.
fn item_cell(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    index: usize,
    item: &TrayIcon,
    cell: f32,
) -> El {
    let overflow = &panel.tray_overflow;
    let focused = state.tray_overflow.focus == Some(index);
    let label = item.name.clone();
    let help = item
        .tooltip
        .clone()
        .filter(|tooltip| !tooltip.trim().is_empty())
        .unwrap_or_else(|| label.clone());
    let visual = if let Some(pixels) = state.tray_overflow.icon_pixels(index) {
        el().size(overflow.glyph, overflow.glyph)
            .key(format!("tray-overflow-glyph-{index}"))
            .child(el().w_full().h_full().pixels_fit(pixels, SurfaceFit::Fit))
    } else {
        el().size(tokens::TRAY_OVERFLOW_PLATE, tokens::TRAY_OVERFLOW_PLATE)
            .radius(overflow.plate_radius)
            .fill(overflow.plate_fill)
            .center()
            .clip_rounded(overflow.plate_radius)
            .child(
                text(monogram_label(&item.name))
                    .key(format!("tray-overflow-monogram-{index}"))
                    .font(overflow.monogram_text)
                    .color(bar.text),
            )
    };
    let mut cell = el()
        .size(cell, cell)
        .key(format!("tray-overflow-icon-{index}"))
        .radius(overflow.plate_radius)
        .center()
        .hit()
        .role("button")
        .label(label)
        .help(help)
        .focusable(true)
        .hover(panel.state_hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut BarState| {
            s.tray_overflow.focus = Some(index);
            s.tray_overflow.invoke(index);
        })
        .child(visual);
    if focused {
        cell = cell.border(panel.focus_ring, focus_ink(bar, panel));
    }
    cell
}
