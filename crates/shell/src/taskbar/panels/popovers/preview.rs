//! The app window preview card above the islands.
//!
//! The caller computes the hovered slot's anchor point in display coordinates;
//! the card reads its own preview tokens and the shared popover surface.

use openotch_platform::taskbar::{AppId, AppsCommand};
use openotch_ui::rune::{Anim, El, Transition, col, el, icon, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens};
use openotch_ui::{icons_ios, tokens};

use super::super::super::BarState;
use super::super::super::view::entry;
use super::super::shell::{PopoverClip, popover_surface};
use super::popover_fill;

/// The app's labelled window preview, anchored above its hovered tile.
pub(crate) fn preview(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    anchor_x: f32,
    anchor_y: f32,
) -> Option<El> {
    if state.menu.is_some() || state.flyout.is_open() {
        return None;
    }
    let index = state.hovered?;
    let app = entry(state, index)?;
    let preview = panel.preview;
    let rows = app.windows.len().clamp(1, tokens::BAR_PREVIEW_ROWS);
    let body = rows as f32 * preview.row + rows.saturating_sub(1) as f32 * preview.row_gap;
    let height = preview.padding * 2.0 + preview.title + preview.title_gap + body;
    let width = preview.width;
    let x = (anchor_x - width / 2.0).clamp(0.0, (state.bar_width.max(width) - width).max(0.0));
    let y = (anchor_y - tokens::BAR_PANEL_ANCHOR_GAP - height).max(0.0);
    let mut rows_column = col().w_full().gap(preview.row_gap);
    if app.windows.is_empty() {
        rows_column = rows_column.child(
            text(String::from("No open windows"))
                .font(panel.empty_text)
                .color(bar.text_secondary),
        );
    } else {
        for window in app.windows.iter().take(tokens::BAR_PREVIEW_ROWS) {
            let title = if window.minimized {
                format!("{} (minimized)", window.title)
            } else {
                window.title.clone()
            };
            let hwnd = window.hwnd;
            let app_id = app.id.clone();
            rows_column = rows_column.child(
                row()
                    .w_full()
                    .h(preview.row)
                    .px(preview.padding)
                    .gap(preview.title_gap)
                    .items_center()
                    .radius(panel.row_radius)
                    .fill(if preview.surface.is_some() {
                        tokens::TRANSPARENT
                    } else {
                        bar.segment
                    })
                    .child(
                        text(title)
                            .font(preview.row_text)
                            .color(bar.text)
                            .truncate()
                            .grow(1.0),
                    )
                    .child({
                        // A flat Material row owns a full 32 pt close target;
                        // the iOS row keeps its measured 16 pt close mark.
                        el().size(preview.close, preview.close)
                            .key(format!("preview-close-{hwnd}"))
                            .radius(panel.row_radius)
                            .center()
                            .hit()
                            .role("button")
                            .label_static("Close window")
                            .help("Close window")
                            .focusable(true)
                            .hover(panel.state_hover)
                            .press_scale(tokens::PRESS_SCALE)
                            .on_press(move |s: &mut BarState| {
                                close_window(s, app_id.clone(), hwnd);
                            })
                            .child(
                                icon(&icons_ios::PLUS_ICON, preview.close_glyph)
                                    .color(bar.text_secondary)
                                    .rotate(std::f32::consts::FRAC_PI_4),
                            )
                    }),
            );
        }
    }
    let fill = popover_fill(bar, preview.surface);
    let radius = preview.radius;
    let content = col()
        .w_full()
        .h_full()
        .padding(preview.padding)
        .gap(preview.title_gap)
        .child(
            text(app.name.clone())
                .font(preview.title_text)
                .color(bar.text)
                .truncate(),
        )
        .child(rows_column);
    let body = popover_surface(panel, bar, fill, radius, PopoverClip::Rounded, content)
        .absolute(0.0, 0.0)
        .w(width)
        .h(height);
    let mut card = el()
        .absolute(x, y)
        .w(width)
        .h(height)
        .key("island-preview")
        .child(body);
    // The animated card fades in on its own enter curve and leaves at once
    // when the exit is instant: no travel, and no ghost card lingering after
    // the pointer moves.
    if preview.animated {
        let exit = if preview.exit_instant {
            Anim::INSTANT
        } else {
            Anim::from(preview.exit_motion)
        };
        card = card
            .transition(Transition::opacity())
            .transition_motion(preview.enter_motion, exit);
    }
    if preview.caret {
        let caret_size = tokens::BAR_PREVIEW_CARET;
        let caret = el()
            .absolute((width - caret_size) / 2.0, height - caret_size * 0.6)
            .size(caret_size, caret_size)
            .radius(tokens::BAR_CONTROL_TRACK_HEIGHT / 2.0)
            .fill(fill)
            .rotate(std::f32::consts::FRAC_PI_4);
        card = card.child(caret);
    }
    Some(card)
}

/// Post one close request for one preview window.
fn close_window(state: &mut BarState, app: AppId, hwnd: i64) {
    state.hovered = None;
    if hwnd == 0 {
        state.notice = Some(String::from("This window cannot be closed"));
        return;
    }
    match &state.apps_tx {
        Some(tx) => {
            if tx.send(AppsCommand::Close { app, hwnd }).is_err() {
                state.notice = Some(String::from("The app worker has stopped"));
            }
        }
        None => state.notice = Some(String::from("App closing is unavailable in this run")),
    }
}
