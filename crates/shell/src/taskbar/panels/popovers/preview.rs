//! The app window preview card above the islands.
//!
//! The caller computes the hovered slot's anchor in display coordinates; this
//! view reads the parity pure layout and preview tokens, draws the cards,
//! icons, truncated titles, close targets, overflow count and status copy, and
//! leaves each thumbnail hole transparent for the live DWM thumbHost behind the
//! Rune overlay. The proxy never paints thumbnail pixels.

use openotch_platform::preview::PreviewRect;
use openotch_platform::taskbar::{AppId, AppsCommand};
use openotch_ui::rune::{Anim, El, Transition, el, icon, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens};
use openotch_ui::{icons, tokens};

use super::super::super::view::{activate, entry, program_icon_by_id};
use super::super::super::{BarState, preview};
use super::popover_fill;

/// The app's labelled window preview, anchored above its hovered tile.
pub(crate) fn preview(
    state: &BarState,
    bar: &BarTokens,
    _panel: &PanelTokens,
    anchor_x: f32,
    anchor_y: f32,
) -> Option<El> {
    if state.menu.is_some() || state.flyout.is_open() {
        return None;
    }
    let index = state.hovered?;
    let app = entry(state, index)?;
    let preview_tokens = state.tokens().panel().preview;
    let scale_percent = u16::from(state.preview_settings.normalized().size_percent);
    let bounds = PreviewRect {
        left_dip: 0.0,
        top_dip: 0.0,
        right_dip: state.bar_width,
        bottom_dip: state.bar_height.max(0.0),
    };
    let status = preview_status(state, &app.id);
    let max_cards = preview_tokens
        .columns
        .saturating_mul(preview_tokens.rows)
        .min(preview::MAX_VISIBLE_CARDS);
    let card_count = if status.is_some() {
        0
    } else {
        app.windows.len().min(max_cards)
    };
    let overflow = if status.is_some() {
        0
    } else {
        app.windows.len().saturating_sub(max_cards)
    };
    let layout = preview::layout_preview(
        &preview_tokens,
        card_count,
        overflow,
        scale_percent,
        None,
        anchor_x,
        anchor_y,
        bounds,
        preview::platform_skin(preview_tokens.skin),
    );
    let scale = if preview_tokens.width > 0.0 {
        layout.card_width / preview_tokens.width
    } else {
        1.0
    };
    let fill = popover_fill(bar, preview_tokens.surface);
    let popup_width = layout.size.width_dip;
    let popup_height = layout.size.height_dip;
    let mut body = el().w_full().h_full();

    if let Some(status) = status {
        let rect = layout.status_rect();
        body = body.child(
            row()
                .absolute(rect.left_dip, rect.top_dip)
                .w((rect.right_dip - rect.left_dip).max(0.0))
                .h((rect.bottom_dip - rect.top_dip).max(0.0))
                .center()
                .child(
                    text(status.copy())
                        .font(preview_tokens.body_text)
                        .color(bar.text_secondary)
                        .truncate(),
                ),
        );
    }

    for (card_index, window) in app.windows.iter().take(layout.cards.len()).enumerate() {
        let Some(card_layout) = layout.cards.get(card_index) else {
            continue;
        };
        let card_rect = card_layout.card;
        let width = (card_rect.right_dip - card_rect.left_dip).max(0.0);
        let height = (card_rect.bottom_dip - card_rect.top_dip).max(0.0);
        let title = preview::window_title(&window.title, window.minimized);
        let slot = preview::proxy_slot_kind(window.minimized);
        let title_rect = card_layout.title;
        let title_width = (title_rect.right_dip - title_rect.left_dip).max(0.0);
        let title_height = (title_rect.bottom_dip - title_rect.top_dip).max(0.0);
        let icon_rect = card_layout.icon;
        let close_rect = card_layout.close;
        let close_size = (close_rect.right_dip - close_rect.left_dip).max(0.0);
        let hole = card_layout.hole;
        let hole_width = (hole.right_dip - hole.left_dip).max(0.0);
        let hole_height = (hole.bottom_dip - hole.top_dip).max(0.0);
        // Layout rectangles are popup-local; card children are card-local and
        // clip to the card frame, so every child subtracts the card origin.
        let icon_x = icon_rect.left_dip - card_rect.left_dip;
        let icon_y = icon_rect.top_dip - card_rect.top_dip;
        let title_x = title_rect.left_dip - card_rect.left_dip;
        let title_y = title_rect.top_dip - card_rect.top_dip;
        let close_x = close_rect.left_dip - card_rect.left_dip;
        let close_y = close_rect.top_dip - card_rect.top_dip;
        let hole_x = hole.left_dip - card_rect.left_dip;
        let hole_y = hole.top_dip - card_rect.top_dip;
        let mut card = el()
            .absolute(card_rect.left_dip, card_rect.top_dip)
            .w(width)
            .h(height)
            .radius(preview_tokens.radius)
            .fill(fill)
            .border(tokens::CARD_BORDER_WIDTH, preview_tokens.rim)
            .clip_rounded(preview_tokens.radius)
            .key(format!("preview-card-{card_index}"))
            .hit()
            .role("button")
            .label(title.clone())
            .help(title.clone())
            .on_press({
                let app_id = app.id.clone();
                let hwnd = window.hwnd;
                move |s: &mut BarState| activate_window(s, app_id.clone(), hwnd)
            })
            .child(
                row()
                    .absolute(icon_x, icon_y)
                    .w(layout.icon)
                    .h(layout.icon)
                    .center()
                    .child(program_icon_by_id(
                        state,
                        &app.id,
                        app.foreground,
                        bar,
                        layout.icon,
                    )),
            )
            .child(
                row()
                    .absolute(title_x, title_y)
                    .w(title_width)
                    .h(title_height)
                    .items_center()
                    .child(
                        text(title.clone())
                            .font(preview_tokens.title_text)
                            .color(bar.text)
                            .truncate()
                            .grow(1.0),
                    ),
            )
            .child(
                el().absolute(close_x, close_y)
                    .size(close_size, close_size)
                    .key(format!("preview-close-{}", window.hwnd))
                    .radius(preview_tokens.radius)
                    .center()
                    .hit()
                    .role("button")
                    .label_static("Close window")
                    .help("Close window")
                    .focusable(true)
                    .hover(preview_tokens.focus)
                    .press_scale(tokens::PRESS_SCALE)
                    .on_press({
                        let app_id = app.id.clone();
                        let hwnd = window.hwnd;
                        move |s: &mut BarState| close_window(s, app_id.clone(), hwnd)
                    })
                    .child(
                        icon(&icons::PLUS, preview_tokens.close_glyph * scale)
                            .color(bar.text_secondary)
                            .rotate(std::f32::consts::FRAC_PI_4),
                    ),
            )
            .child(
                el().absolute(hole_x, hole_y)
                    .w(hole_width)
                    .h(hole_height)
                    .key(format!("preview-hole-{card_index}")),
            );
        if slot == preview::PreviewSlotKind::Minimized {
            let fallback = tokens::PREVIEW_FALLBACK_ICON * scale;
            let x = hole_x + (hole_width - fallback).max(0.0) * 0.5;
            let y = hole_y + (hole_height - fallback).max(0.0) * 0.5;
            card = card.child(row().absolute(x, y).w(fallback).h(fallback).center().child(
                program_icon_by_id(state, &app.id, app.foreground, bar, fallback),
            ));
        }
        body = body.child(card);
    }

    if let Some(overflow_rect) = layout.overflow_rect {
        let width = (overflow_rect.right_dip - overflow_rect.left_dip).max(0.0);
        let height = (overflow_rect.bottom_dip - overflow_rect.top_dip).max(0.0);
        body = body.child(
            row()
                .absolute(overflow_rect.left_dip, overflow_rect.top_dip)
                .w(width)
                .h(height)
                .center()
                .child(
                    text(preview::overflow_copy(layout.overflow))
                        .key("island-preview-overflow")
                        .font(preview_tokens.body_text)
                        .color(bar.text_secondary)
                        .truncate(),
                ),
        );
    }

    let mut popup = el()
        .absolute(layout.popup.left_dip, layout.popup.top_dip)
        .w(popup_width)
        .h(popup_height)
        .key("island-preview");
    if layout.empty {
        // A status popup has no card to carry the surface, so it paints the
        // same filled, rimmed plate the live overlay's status branch draws.
        popup = popup
            .radius(preview_tokens.radius)
            .fill(fill)
            .border(tokens::CARD_BORDER_WIDTH, preview_tokens.rim)
            .clip_rounded(preview_tokens.radius);
    }
    popup = popup.child(body);
    if preview_tokens.animated {
        let exit = if preview_tokens.exit_instant {
            Anim::INSTANT
        } else {
            Anim::from(preview_tokens.exit_motion)
        };
        popup = popup
            .transition(Transition::opacity())
            .transition_motion(preview_tokens.enter_motion, exit);
    }
    if preview_tokens.caret {
        let caret_size = tokens::PREVIEW_CARET_SIZE * scale;
        popup = popup.child(
            el().absolute(
                (popup_width - caret_size).max(0.0) * 0.5,
                (popup_height - caret_size * 0.6).max(0.0),
            )
            .size(caret_size, caret_size)
            .radius(tokens::BAR_CONTROL_TRACK_HEIGHT * 0.5)
            .fill(fill)
            .rotate(std::f32::consts::FRAC_PI_4),
        );
    }
    Some(popup)
}

fn preview_status(state: &BarState, app_id: &AppId) -> Option<preview::PreviewStatus> {
    match &state.preview_state {
        preview::PreviewState::Shown { app, windows, .. } if app == app_id => windows.status(),
        preview::PreviewState::PendingClose { shown, .. } if &shown.app == app_id => {
            shown.windows.status()
        }
        _ => None,
    }
}

/// Activate one preview window and dismiss the preview.
fn activate_window(state: &mut BarState, app: AppId, hwnd: i64) {
    activate(state, app, hwnd);
    let _ = preview::clear_preview(state);
}

/// Post one close request for one preview window.
fn close_window(state: &mut BarState, app: AppId, hwnd: i64) {
    state.hovered = None;
    let _ = preview::clear_preview(state);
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
        None => state.notice = Some(String::from("Window closing is unavailable in this run")),
    }
}
