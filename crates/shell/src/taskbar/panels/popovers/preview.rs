//! The app window preview card above the islands.
//!
//! The caller computes the hovered slot's anchor in display coordinates; this
//! view reads the parity pure layout and preview tokens, draws the cards,
//! icons, truncated titles, close targets, overflow count and status copy, and
//! leaves each thumbnail hole transparent for the live DWM thumbHost behind the
//! Rune overlay. The proxy never paints thumbnail pixels.

use openotch_platform::preview::{PreviewRect, PreviewWindow};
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
        let slot = match shown_preview_window(state, &app.id, card_index) {
            Some(preview_window) => preview::slot_kind(preview_window),
            None if window.minimized => preview::PreviewSlotKind::Minimized,
            None => preview::PreviewSlotKind::Live,
        };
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
        if matches!(
            slot,
            preview::PreviewSlotKind::Minimized | preview::PreviewSlotKind::IconFallback
        ) {
            let fallback = tokens::PREVIEW_FALLBACK_ICON * scale;
            let x = hole_x + (hole_width - fallback).max(0.0) * 0.5;
            let y = hole_y + (hole_height - fallback).max(0.0) * 0.5;
            card = card.child(
                row()
                    .absolute(x, y)
                    .w(fallback)
                    .h(fallback)
                    .center()
                    .key(format!("preview-fallback-{card_index}"))
                    .child(program_icon_by_id(
                        state,
                        &app.id,
                        app.foreground,
                        bar,
                        fallback,
                    )),
            );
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

/// The shown preview window aligned with one proxy card, when the app matches.
fn shown_preview_window<'a>(
    state: &'a BarState,
    app_id: &AppId,
    index: usize,
) -> Option<&'a PreviewWindow> {
    if state.preview_state.displayed_app() != Some(app_id) {
        return None;
    }
    let preview::PreviewWindows::Ready { windows, .. } = state.preview_state.displayed_windows()?
    else {
        return None;
    };
    windows.get(index)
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

#[cfg(test)]
mod tests {
    use openotch_platform::preview::{PreviewFallback, PreviewWindow};
    use openotch_platform::taskbar::AppWindow;
    use openotch_ui::rune::{Env, Runtime};

    use super::*;
    use crate::taskbar::preview::{
        PreviewPointer, PreviewState, PreviewWindows, SCALE_DEFAULT_PERCENT,
    };
    use crate::taskbar::{BarApps, BarState, State};

    fn proxy_state(window: PreviewWindow, minimized: bool) -> BarState {
        let app_id = window.app.clone();
        let mut state = BarState {
            visibility: State::Shown,
            bar_width: 960.0,
            bar_height: 540.0,
            hovered: Some(0),
            apps: BarApps::fixture(),
            ..BarState::default()
        };
        state.apps.snapshot.apps[0].id = app_id.clone();
        state.apps.snapshot.apps[0].running = true;
        state.apps.snapshot.apps[0].windows = vec![AppWindow {
            hwnd: 900,
            title: String::from("MausBot"),
            monitor: String::from(r"\\.\display1"),
            minimized,
        }];
        state.preview_state = PreviewState::Shown {
            app: app_id.clone(),
            windows: PreviewWindows::Ready {
                windows: vec![window],
                overflow: 0,
            },
            pointer: PreviewPointer::Icon,
            hover_target: Some(app_id),
            scale_percent: SCALE_DEFAULT_PERCENT,
        };
        state
    }

    fn proxy_view(state: &BarState, _cx: &mut openotch_ui::rune::Cx<BarState>) -> El {
        let theme_tokens = state.tokens();
        let bar = theme_tokens.bar();
        let panel = theme_tokens.panel();
        let popup = preview(state, &bar, &panel, 480.0, 300.0).expect("the proxy preview lays out");
        el().w(960.0).h(540.0).child(popup)
    }

    fn render_proxy(state: BarState) -> Vec<openotch_ui::rune::ElementInfo> {
        let mut rt = Runtime::new(state, proxy_view, (960.0, 540.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt.elements()
    }

    #[test]
    fn proxy_paints_the_icon_fallback_for_an_icon_fallback_window() {
        let app = AppId::new("fixture-app");
        let mut window = PreviewWindow::fixture(app, 900, "MausBot");
        window.fallback = PreviewFallback::Icon;
        let elements = render_proxy(proxy_state(window, false));
        let hole = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("preview-hole-0"))
            .expect("the proxy lays out the thumbnail hole");
        let fallback = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("preview-fallback-0"))
            .expect("an IconFallback window paints the app icon");
        let hole_center_x = hole.rect[0] + hole.rect[2] * 0.5;
        let hole_center_y = hole.rect[1] + hole.rect[3] * 0.5;
        let icon_center_x = fallback.rect[0] + fallback.rect[2] * 0.5;
        let icon_center_y = fallback.rect[1] + fallback.rect[3] * 0.5;
        assert!(
            (hole_center_x - icon_center_x).abs() < 0.5
                && (hole_center_y - icon_center_y).abs() < 0.5,
            "the proxy fallback icon is centered in the hole: {:?} vs {:?}",
            fallback.rect,
            hole.rect
        );
    }

    #[test]
    fn proxy_leaves_live_thumbnail_holes_transparent() {
        let app = AppId::new("fixture-app");
        let window = PreviewWindow::fixture(app, 901, "Live");
        let elements = render_proxy(proxy_state(window, false));
        assert!(
            elements
                .iter()
                .any(|element| { element.key.as_deref() == Some("preview-hole-0") })
        );
        assert!(
            !elements
                .iter()
                .any(|element| { element.key.as_deref() == Some("preview-fallback-0") })
        );
    }
}
