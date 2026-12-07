//! The Timer tab and the iOS Clock tab.
//!
//! The Material Timer tab is the compact 25:00 ring plus its footer. The iOS
//! Clock tab keeps the real timer keys but adds the large local time and date
//! above the same ring, with Start/Pause and Reset beside it.

use std::time::Duration;

use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{El, col, el, row, text};
use openotch_ui::{components, tokens};

use crate::notch::NotchState;

use super::footer_tray;

/// The Material Timer tab: a compact 88 pt accent ring around 25:00 inside a
/// tonal card, so the clock reads as one Material surface rather than a floating
/// ring. iOS keeps the bare ring.
pub(super) fn panel(state: &NotchState) -> El {
    let palette = state.palette();
    let card = el()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .radius(palette.card_radius)
        .fill(palette.raised)
        .center()
        .child(timer_ring(state));
    let mut column = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .items_center()
        .justify_center();
    column = if palette.no_border {
        column.child(card)
    } else {
        column.child(timer_ring(state))
    };
    column
}

/// The iOS Clock tab: local time, date, then the timer ring and its controls.
pub(super) fn ios_clock_panel(state: &NotchState) -> El {
    let toggle_label = if state.timer.is_running() {
        "Pause"
    } else {
        "Start"
    };
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .items_center()
        .justify_center()
        .gap(tokens::CARD_GAP)
        .child(
            text(state.clock_label.clone())
                .key("clock-face")
                .font(tokens::CLOCK_FACE_TEXT)
                .color(tokens::TEXT_PRIMARY),
        )
        .child(
            text(state.date_label.clone())
                .key("clock-date")
                .font(tokens::CLOCK_DATE_TEXT)
                .color(tokens::TEXT_SECONDARY),
        )
        .child(
            row()
                .gap(tokens::PANEL_GAP)
                .items_center()
                .child(timer_ring(state))
                .child(
                    col()
                        .gap(tokens::CONTENT_GAP)
                        .items_start()
                        .child(timer_toggle_button(toggle_label))
                        .child(timer_reset_button()),
                ),
        )
}

/// The 88 pt accent ring around the countdown.
fn timer_ring(state: &NotchState) -> El {
    let palette = state.palette();
    el().key("timer-ring")
        .size(tokens::TIMER_RING_SIZE, tokens::TIMER_RING_SIZE)
        .radius(tokens::TIMER_RING_SIZE / 2.0)
        .border(tokens::TIMER_RING_WIDTH, palette.accent)
        .center()
        .child(
            text(state.timer.label())
                .key("timer-value")
                .font(tokens::TIMER_TEXT)
                .color(palette.outline),
        )
}

/// The Material Timer footer tray: compact Start/Pause and Reset pills.
pub(super) fn footer(state: &NotchState) -> El {
    let toggle_label = if state.timer.is_running() {
        "Pause"
    } else {
        "Start"
    };
    footer_tray(state.palette().raised)
        .justify_center()
        .gap(tokens::CONTENT_GAP)
        .child(timer_toggle_button(toggle_label))
        .child(timer_reset_button())
}

/// The Start/Pause pill.
fn timer_toggle_button(label: &'static str) -> El {
    components::pill_button(label, true)
        .key("timer-toggle")
        .role("button")
        .label_static(label)
        .focusable(true)
        .on_press_tx(|s: &mut NotchState, tx| {
            s.timer.toggle(tx.clock());
            tx.wake_after(Duration::ZERO);
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
}

/// The Reset pill.
fn timer_reset_button() -> El {
    components::pill_button("Reset", false)
        .key("timer-reset")
        .role("button")
        .label_static("Reset")
        .focusable(true)
        .on_press_tx(|s: &mut NotchState, tx| {
            s.timer.reset();
            tx.wake_after(Duration::ZERO);
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
}
