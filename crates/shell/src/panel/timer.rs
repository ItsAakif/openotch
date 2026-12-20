//! The Timer tab and the iOS Clock tab.
//!
//! Every theme shares the same hierarchy on this small page: a moderate clock
//! header, a centred 72 pt ring carrying the countdown, a tidy duration stepper
//! row and the primary Start/Pause plus secondary Reset actions. Material keeps
//! its tonal card and puts the actions in the footer tray; iOS stacks the
//! clock/date header, ring, stepper and actions in one centred column.

use std::time::Duration;

use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{Color, El, TextStyle, col, el, row, text};
use openotch_ui::{components, tokens};

use crate::notch::NotchState;

use super::footer_tray;

/// The Material Timer tab: the compact 72 pt accent ring and the duration
/// stepper inside a tonal card, with Start/Pause and Reset in the footer tray.
pub(super) fn panel(state: &NotchState) -> El {
    let palette = state.palette();
    let card = el()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .radius(palette.card_radius)
        .fill(palette.raised)
        .center()
        .child(
            col()
                .items_center()
                .justify_center()
                .gap(tokens::TIMER_STACK_GAP)
                .child(timer_ring(state))
                .child(duration_stepper(
                    state,
                    tokens::CAPTION_TEXT,
                    palette.outline_secondary,
                )),
        );
    if palette.no_border {
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .items_center()
            .justify_center()
            .child(card)
    } else {
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .items_center()
            .justify_center()
            .child(timer_ring(state))
    }
}

/// The iOS Clock tab: a moderate clock/date header, then the centred ring, the
/// duration stepper and the grouped Start/Pause and Reset actions beneath it.
pub(super) fn ios_clock_panel(state: &NotchState) -> El {
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .items_center()
        .justify_center()
        .gap(tokens::TIMER_STACK_GAP)
        .child(
            row()
                .gap(tokens::CARD_GAP)
                .items_center()
                .child(
                    text(state.clock_label.clone())
                        .key("clock-face")
                        .font(tokens::TIMER_CLOCK_TEXT)
                        .color(tokens::TEXT_PRIMARY),
                )
                .child(
                    text(state.date_label.clone())
                        .key("clock-date")
                        .font(tokens::CLOCK_DATE_TEXT)
                        .color(tokens::TEXT_SECONDARY),
                ),
        )
        .child(timer_ring(state))
        .child(duration_stepper(
            state,
            tokens::CAPTION_TEXT,
            tokens::TEXT_SECONDARY,
        ))
        .child(timer_actions(state))
}

/// The 72 pt accent ring around the countdown.
///
/// When the last run reached zero the ring also carries the visible
/// `Time's up` completion notice under the countdown.
fn timer_ring(state: &NotchState) -> El {
    let palette = state.palette();
    let mut face = col()
        .items_center()
        .justify_center()
        .gap(tokens::TAB_DOT_GAP)
        .child(
            text(state.timer.label())
                .key("timer-value")
                .font(tokens::TIMER_DIAL_TEXT)
                .color(palette.outline),
        );
    if state.timer.is_finished() {
        face = face.child(
            text("Time's up")
                .key("timer-notice")
                .font(tokens::CAPTION_TEXT)
                .color(palette.accent),
        );
    }
    el().key("timer-ring")
        .size(tokens::TIMER_DIAL_SIZE, tokens::TIMER_DIAL_SIZE)
        .radius(tokens::TIMER_DIAL_SIZE / 2.0)
        .border(tokens::TIMER_RING_WIDTH, palette.accent)
        .center()
        .child(face)
}

/// The Start/Pause label shared by every Timer surface.
fn toggle_label(state: &NotchState) -> &'static str {
    if state.timer.is_running() {
        "Pause"
    } else {
        "Start"
    }
}

/// The grouped primary Start/Pause and secondary Reset actions.
fn timer_actions(state: &NotchState) -> El {
    row()
        .key("timer-actions")
        .gap(tokens::CONTENT_GAP)
        .items_center()
        .justify_center()
        .child(timer_toggle_button(toggle_label(state)))
        .child(timer_reset_button())
}

/// The duration label shown between the minus and plus buttons.
#[must_use]
pub(super) fn duration_label(state: &NotchState) -> String {
    format!(
        "Duration {} min",
        state.timer.duration_secs() / crate::timer::TIMER_DURATION_STEP_SECS
    )
}

/// The shared duration stepper: minus, the visible `Duration N min` label and
/// plus. Both buttons are keyboard-focusable and clamp to 1..=180 minutes; the
/// label keeps a fixed width so the buttons never shift as the number changes.
pub(super) fn duration_stepper(state: &NotchState, font: TextStyle, ink: Color) -> El {
    row()
        .key("timer-duration-row")
        .gap(tokens::CHIP_LABEL_GAP)
        .items_center()
        .justify_center()
        .child(stepper_button(
            state,
            "timer-duration-minus",
            "-",
            "Decrease duration",
            -1,
        ))
        .child(
            el().w(tokens::TIMER_DURATION_WIDTH).center().child(
                text(duration_label(state))
                    .key("timer-duration")
                    .font(font)
                    .color(ink),
            ),
        )
        .child(stepper_button(
            state,
            "timer-duration-plus",
            "+",
            "Increase duration",
            1,
        ))
}

/// One 32 pt stepper button that adjusts the configured duration by a minute.
fn stepper_button(
    state: &NotchState,
    key: &'static str,
    glyph: &'static str,
    label: &'static str,
    delta: i32,
) -> El {
    let palette = state.palette();
    el().key(key)
        .size(tokens::CONTROL_HEIGHT, tokens::CONTROL_HEIGHT)
        .radius(if palette.no_border {
            tokens::MATERIAL_CHIP_RADIUS
        } else {
            palette.chip_radius
        })
        .fill(palette.hover)
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
        .role("button")
        .label_static(label)
        .focusable(true)
        .on_press(move |state: &mut NotchState| {
            // The clamped result is reflected by the duration label; a bound press is inert.
            let _ = state.add_timer_minutes(delta);
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(text(glyph).font(tokens::PILL_TEXT).color(palette.outline))
}

/// The Material Timer footer tray: compact Start/Pause and Reset pills.
pub(super) fn footer(state: &NotchState) -> El {
    footer_tray(state.palette().raised)
        .justify_center()
        .gap(tokens::CONTENT_GAP)
        .child(timer_toggle_button(toggle_label(state)))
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
