//! The tray-overflow flyout body: bounded grid, monogram fallback and states.
//!
//! Every theme paints the same token-driven structure: a header, a scrollable
//! grid of targets with real extracted icon pixels or a neutral monogram plate,
//! an invoke-failure notice and written loading, empty and unavailable states.
//! The view performs no OS call; pressing a target only emits the typed
//! `TrayOverflowCommand::Invoke` through the bar state.

use openotch_platform::tray_overflow::TrayIcon;
use openotch_ui::rune::{Align, El, ScrollSpec, SurfaceFit, col, el, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens, RimStyle};
use openotch_ui::tokens;

use super::super::BarState;
use super::super::tray_overflow::{TrayOverflowPhase, monogram_label};
use super::{PanelRoom, focus_ink, panel_header_styled};

/// Empty-state title copy.
const EMPTY_TITLE: &str = "No hidden tray icons";
/// Empty-state supporting copy.
const EMPTY_DETAIL: &str = "There are no hidden icons in the notification area.";
/// Loading-state title copy.
const LOADING_TITLE: &str = "Reading tray icons...";
/// Loading-state supporting copy.
const LOADING_DETAIL: &str = "Checking the Windows notification area.";
/// Unavailable-state title copy.
const UNAVAILABLE_TITLE: &str = "Tray icons are not available";
/// Fallback unavailable detail when the worker gave no reason.
const UNAVAILABLE_DETAIL: &str = "The hidden tray icons could not be read.";

/// The content-driven flyout height before clamping to the runtime room.
pub(super) fn tray_overflow_height(state: &BarState, panel: &PanelTokens, room: PanelRoom) -> f32 {
    let overflow = &panel.tray_overflow;
    let rim = if matches!(panel.rim_style, RimStyle::FilledPlate) {
        panel.rim * 2.0
    } else {
        0.0
    };
    let mut content = if state.tray_overflow.phase == TrayOverflowPhase::Ready
        && !state.tray_overflow.items.is_empty()
    {
        let count = state.tray_overflow.items.len() as f32;
        let columns = overflow.columns.max(1) as f32;
        let rows = (count / columns).ceil().max(1.0);
        rows * overflow.row + (rows - 1.0).max(0.0) * panel.gap
    } else {
        overflow.empty_height
    };
    if state.tray_overflow.notice.is_some() && state.tray_overflow.phase == TrayOverflowPhase::Ready
    {
        content += panel.device.notice_h + panel.gap;
    }
    let natural = panel.padding * 2.0 + rim + panel.header + panel.gap + content;
    natural.min(overflow.max_height).min(room.height)
}

/// The tray-overflow flyout body for one panel value.
pub(super) fn tray_overflow_panel(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let overflow = &panel.tray_overflow;
    let mut body = col().w_full().h_full().min_h(0.0).gap(panel.gap).child(
        panel_header_styled(
            bar,
            panel.header,
            panel.gap,
            overflow.title,
            overflow.header_text,
            overflow.label_text,
            None,
        )
        .key("tray-overflow-header"),
    );
    match &state.tray_overflow.phase {
        TrayOverflowPhase::Loading => {
            body = body.child(state_block(
                bar,
                panel,
                LOADING_TITLE,
                LOADING_DETAIL,
                "tray-overflow-loading",
            ))
        }
        TrayOverflowPhase::Unavailable(reason) => {
            let detail = reason.trim();
            let detail = if detail.is_empty() {
                UNAVAILABLE_DETAIL
            } else {
                detail
            };
            body = body.child(state_block(
                bar,
                panel,
                UNAVAILABLE_TITLE,
                detail,
                "tray-overflow-unavailable",
            ));
        }
        TrayOverflowPhase::Ready if state.tray_overflow.items.is_empty() => {
            body = body.child(state_block(
                bar,
                panel,
                EMPTY_TITLE,
                EMPTY_DETAIL,
                "tray-overflow-empty",
            ));
        }
        TrayOverflowPhase::Ready => {
            if state.tray_overflow.notice.is_some() {
                body = body.child(notice_row(state, bar, panel));
            }
            body = body.child(item_grid(state, bar, panel));
        }
    }
    body
}

/// A written loading, empty or unavailable block.
fn state_block(
    bar: &BarTokens,
    panel: &PanelTokens,
    title: &str,
    detail: &str,
    key: &'static str,
) -> El {
    let overflow = &panel.tray_overflow;
    col()
        .w_full()
        .h(overflow.empty_height)
        .min_h(0.0)
        .key(key)
        .justify_center()
        .items_center()
        .gap(tokens::BAR_LABEL_GAP)
        .role("status")
        .label(format!("{title}: {detail}"))
        .child(
            text(title.to_owned())
                .font(panel.label_text)
                .color(bar.text)
                .w_full()
                .align(Align::Center)
                .wrap(),
        )
        .child(
            text(detail.to_owned())
                .font(overflow.label_text)
                .color(bar.text_secondary)
                .w_full()
                .align(Align::Center)
                .wrap(),
        )
}

/// The invoke-failure notice inside the open flyout.
fn notice_row(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let overflow = &panel.tray_overflow;
    let notice = state.tray_overflow.notice.clone().unwrap_or_default();
    row()
        .w_full()
        .h(panel.device.notice_h)
        .key("tray-overflow-notice")
        .items_center()
        .role("alert")
        .label(notice.clone())
        .help(notice.clone())
        .child(
            text(notice)
                .font(overflow.label_text)
                .color(bar.text_secondary)
                .w_full()
                .truncate(),
        )
}

/// The scrollable grid of hidden icons; extra icons scroll instead of growing.
fn item_grid(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let overflow = &panel.tray_overflow;
    let inner = panel.content_width(overflow.width);
    let columns = overflow.columns.max(1);
    let gaps = panel.gap * (columns.saturating_sub(1)) as f32;
    let cell_width = ((inner - gaps) / columns as f32).max(1.0);
    let mut list = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .key("tray-overflow-list")
        .gap(panel.gap)
        .scroll(ScrollSpec::default());
    for (row_index, chunk) in state.tray_overflow.items.chunks(columns).enumerate() {
        let mut line = row().w_full().gap(panel.gap).items_start();
        for (column_index, item) in chunk.iter().enumerate() {
            let index = row_index * columns + column_index;
            line = line.child(item_cell(state, bar, panel, index, item, cell_width));
        }
        for _ in chunk.len()..columns {
            line = line.child(el().w(cell_width));
        }
        list = list.child(line);
    }
    list
}

/// One target: real icon pixels or a neutral monogram plate plus its name.
fn item_cell(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    index: usize,
    item: &TrayIcon,
    cell_width: f32,
) -> El {
    let overflow = &panel.tray_overflow;
    let focused = state.tray_overflow.focus == Some(index);
    let label = item.name.clone();
    let help = item
        .tooltip
        .clone()
        .filter(|tooltip| !tooltip.trim().is_empty())
        .unwrap_or_else(|| label.clone());
    let mut plate = el()
        .size(overflow.target, overflow.target)
        .radius(overflow.plate_radius)
        .fill(overflow.plate_fill)
        .center()
        .clip_rounded(overflow.plate_radius);
    if let Some(pixels) = state.tray_overflow.icon_pixels(index) {
        plate = plate.child(
            el().size(overflow.glyph, overflow.glyph)
                .child(el().w_full().h_full().pixels_fit(pixels, SurfaceFit::Fit)),
        );
    } else {
        plate = plate.child(
            text(monogram_label(&item.name))
                .key(format!("tray-overflow-monogram-{index}"))
                .font(overflow.monogram_text)
                .color(bar.text),
        );
    }
    if focused {
        plate = plate.border(panel.focus_ring, focus_ink(bar, panel));
    }
    col()
        .w(cell_width)
        .h(overflow.row)
        .key(format!("tray-overflow-icon-{index}"))
        .gap(tokens::BAR_LABEL_GAP)
        .items_center()
        .justify_center()
        .radius(overflow.plate_radius)
        .hit()
        .role("button")
        .label(label.clone())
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
        .child(plate)
        .child(
            text(label)
                .font(overflow.label_text)
                .color(bar.text)
                .w(cell_width)
                .align(Align::Center)
                .truncate(),
        )
}
