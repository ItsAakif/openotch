//! The combined iOS notification centre and month calendar panel.
//!
//! The panel paints one vertical scroll column above an optional Clear-all
//! footer. Both the bell and the clock route here while the panel token's
//! centre layout is combined. Every geometry value, colour and text style is
//! read from the panel or bar tokens; no body matches on a theme or icon set.
//! The calendar grid is pure platform calendar data for the stored
//! `today_ymd` and `centre_month`, so headless scenes never read a clock.

use openotch_ui::rune::{El, Key, KeyEvent, ScrollSpec, Tx, col};
use openotch_ui::theme::{BarTokens, PanelTokens};
use openotch_ui::tokens;

use super::BarState;
use super::panels::PanelRoom;

pub(super) mod calendar;
mod notifications;

pub(super) use calendar::today_month;

/// The combined panel's desired height before the runtime room clamp.
fn desired_height(state: &BarState, panel: &PanelTokens) -> f32 {
    let calendar = calendar::calendar_block_height(&panel.calendar);
    let footer = if notifications::clear_visible(state) {
        panel.clear_gap + panel.clear_height
    } else {
        0.0
    };
    panel.padding * 2.0
        + calendar
        + panel.gap
        + panel.notification_header
        + panel.notification_section_gap
        + notifications::notifications_height(state, panel)
        + footer
}

/// The measured combined centre height clamped to the runtime room.
pub(super) fn centre_height(state: &BarState, panel: &PanelTokens, room: PanelRoom) -> f32 {
    desired_height(state, panel).min(room.height)
}

/// The combined notification centre and calendar body.
pub(super) fn centre_panel(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    room: PanelRoom,
) -> El {
    let height = centre_height(state, panel, room);
    let body_height = (height - panel.padding * 2.0).max(0.0);
    let mut body = col()
        .w_full()
        .h(body_height)
        .key("centre-body")
        .on_key(close_on_escape);
    let scroll = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .key("centre-scroll")
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(tokens::PANEL_SCROLL_FADE)
        .gap(panel.gap)
        .child(calendar::calendar_block(state, bar, panel))
        .child(notifications::notifications_section(state, bar, panel));
    if notifications::clear_visible(state) {
        body = body
            .gap(panel.clear_gap)
            .child(scroll)
            .child(notifications::clear_all_footer(bar, panel));
    } else {
        body = body.child(scroll);
    }
    body
}

/// Esc closes the open flyout when focus is inside the combined body.
pub(super) fn close_on_escape(state: &mut BarState, event: &KeyEvent, _tx: &mut Tx) -> bool {
    if event.key == Key::Escape {
        state.flyout.close();
        true
    } else {
        false
    }
}
