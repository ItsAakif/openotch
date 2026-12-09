//! The Nothing calculator: a large dot-matrix value beside five rows of hairline
//! squircle keys. Operators are red text and `=` is the one red hairline; no
//! key takes a fill.

use openotch_ui::rune::{Color, El, col, el, row, text};
use openotch_ui::tokens;

use crate::calculator::Operator;
use crate::notch::NotchState;

/// The Calculator tab: the value on the left and the 220 pt keypad on the right.
pub(super) fn calculator(state: &NotchState) -> El {
    let palette = state.palette();
    row()
        .w_full()
        .h_full()
        .gap(tokens::NOTHING_GAP)
        .items_center()
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .justify_center()
                .items_end()
                .gap(2.0)
                .child(
                    text(state.calculator.display())
                        .key("calc-value")
                        .font(tokens::NOTHING_CALC_TEXT)
                        .color(if state.calculator.error {
                            palette.accent
                        } else {
                            palette.outline
                        })
                        .truncate(),
                )
                .child(
                    text("IMMEDIATE")
                        .font(tokens::NOTHING_CAPTION_TEXT)
                        .color(palette.outline_faint),
                ),
        )
        .child(
            col()
                .gap(tokens::NOTHING_CALC_KEY_GAP)
                .w(tokens::NOTHING_CALC_KEYPAD_WIDTH)
                .child(
                    row()
                        .gap(tokens::NOTHING_CALC_KEY_GAP)
                        .w_full()
                        .child(key(state, "calc-clear", "C", false, |s| {
                            s.calculator.clear();
                        }))
                        .child(key(state, "calc-sign", "±", false, |s| {
                            s.calculator.toggle_sign();
                        }))
                        .child(key(state, "calc-percent", "%", false, |s| {
                            s.calculator.percent();
                        }))
                        .child(key(state, "calc-div", "÷", true, |s| {
                            s.calculator.operator(Operator::Divide);
                        })),
                )
                .child(digit_row(
                    state,
                    [("calc-7", "7", 7), ("calc-8", "8", 8), ("calc-9", "9", 9)],
                    Operator::Multiply,
                ))
                .child(digit_row(
                    state,
                    [("calc-4", "4", 4), ("calc-5", "5", 5), ("calc-6", "6", 6)],
                    Operator::Subtract,
                ))
                .child(digit_row(
                    state,
                    [("calc-1", "1", 1), ("calc-2", "2", 2), ("calc-3", "3", 3)],
                    Operator::Add,
                ))
                .child(
                    row()
                        .gap(tokens::NOTHING_CALC_KEY_GAP)
                        .w_full()
                        .child(key_grow(state, "calc-0", "0", false, 2.0, |s| {
                            s.calculator.digit(0);
                        }))
                        .child(key(state, "calc-dot", ".", false, |s| {
                            s.calculator.decimal();
                        }))
                        .child(key(state, "calc-eq", "=", true, |s| {
                            s.calculator.equals();
                        })),
                ),
        )
}

/// One digit row with its operator key.
fn digit_row(
    state: &NotchState,
    digits: [(&'static str, &'static str, u8); 3],
    operator: Operator,
) -> El {
    let mut row = row().gap(tokens::NOTHING_CALC_KEY_GAP).w_full();
    for (key_name, label, digit) in digits {
        row = row.child(key(state, key_name, label, false, move |s| {
            s.calculator.digit(digit);
        }));
    }
    let (key_name, label) = match operator {
        Operator::Multiply => ("calc-mul", "×"),
        Operator::Subtract => ("calc-sub", "−"),
        Operator::Add => ("calc-add", "+"),
        Operator::Divide => ("calc-div", "÷"),
    };
    row.child(key(state, key_name, label, true, move |s| {
        s.calculator.operator(operator);
    }))
}

/// One key that applies `action`.
fn key(
    state: &NotchState,
    key: &'static str,
    label: &'static str,
    accent: bool,
    action: impl Fn(&mut NotchState) + 'static,
) -> El {
    key_grow(state, key, label, accent, 1.0, action)
}

/// One key with a grow weight.
fn key_grow(
    state: &NotchState,
    key: &'static str,
    label: &'static str,
    accent: bool,
    grow: f32,
    action: impl Fn(&mut NotchState) + 'static,
) -> El {
    let palette = state.palette();
    let color: Color = if accent {
        palette.accent
    } else {
        palette.outline
    };
    el().key(key)
        .grow(grow)
        .min_w(0.0)
        .h(tokens::NOTHING_CALC_KEY_HEIGHT)
        .radius(tokens::NOTHING_RADIUS)
        .fill(tokens::TRANSPARENT)
        .border(
            tokens::NOTHING_HAIRLINE_WIDTH,
            if accent {
                palette.accent
            } else {
                tokens::NOTHING_HAIRLINE
            },
        )
        .hover(tokens::NOTHING_HOVER)
        .hover_motion(tokens::NOTHING_FADE, tokens::NOTHING_FADE)
        .press_motion(tokens::NOTHING_FADE, tokens::NOTHING_FADE)
        .center()
        .role("button")
        .label_static(label)
        .focusable(true)
        .on_press(action)
        .child(
            text(label)
                .font(tokens::NOTHING_SMALL_VALUE_TEXT)
                .color(color),
        )
}
