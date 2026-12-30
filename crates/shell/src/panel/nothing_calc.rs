//! The Nothing calculator: a large dot-matrix value beside five rows of
//! glass keys capped at the 40 pt key token so they fill the 250 pt panel
//! band. Only the `=` key carries the Nothing red; digits, actions and
//! operators stay monochrome on the glass tile with a soft hairline.

use openotch_ui::rune::{El, col, el, row, text};
use openotch_ui::tokens;

use crate::calculator::Operator;
use crate::notch::NotchState;

/// Gap between Nothing calculator keys: the 6 DIP tile gap token.
const KEY_GAP: f32 = tokens::NOTHING_TILE_GAP;

/// The visual role of one Nothing calculator key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KeyRole {
    /// A digit, decimal point or edit key: neutral glass.
    Digit,
    /// An arithmetic operator: raised neutral glass.
    Operator,
    /// The single red `=` key.
    Primary,
}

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
                .gap(tokens::NOTHING_TIGHT_GAP)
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
                .h_full()
                .min_h(0.0)
                .gap(KEY_GAP)
                .w(tokens::NOTHING_CALC_KEYPAD_WIDTH)
                .child(
                    row()
                        .grow(1.0)
                        .min_h(0.0)
                        .max_h(tokens::NOTHING_CALC_KEY_H)
                        .gap(KEY_GAP)
                        .w_full()
                        .child(key(state, "calc-clear", "C", KeyRole::Digit, |s| {
                            s.calculator.clear();
                        }))
                        .child(key(state, "calc-sign", "±", KeyRole::Digit, |s| {
                            s.calculator.toggle_sign();
                        }))
                        .child(key(state, "calc-percent", "%", KeyRole::Digit, |s| {
                            s.calculator.percent();
                        }))
                        .child(key(state, "calc-div", "÷", KeyRole::Operator, |s| {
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
                        .grow(1.0)
                        .min_h(0.0)
                        .max_h(tokens::NOTHING_CALC_KEY_H)
                        .gap(KEY_GAP)
                        .w_full()
                        .child(key_grow(state, "calc-0", "0", KeyRole::Digit, 2.0, |s| {
                            s.calculator.digit(0);
                        }))
                        .child(key(state, "calc-dot", ".", KeyRole::Digit, |s| {
                            s.calculator.decimal();
                        }))
                        .child(key(state, "calc-eq", "=", KeyRole::Primary, |s| {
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
    let mut row = row()
        .grow(1.0)
        .min_h(0.0)
        .max_h(tokens::NOTHING_CALC_KEY_H)
        .gap(KEY_GAP)
        .w_full();
    for (key_name, label, digit) in digits {
        row = row.child(key(state, key_name, label, KeyRole::Digit, move |s| {
            s.calculator.digit(digit);
        }));
    }
    let (key_name, label) = match operator {
        Operator::Multiply => ("calc-mul", "×"),
        Operator::Subtract => ("calc-sub", "−"),
        Operator::Add => ("calc-add", "+"),
        Operator::Divide => ("calc-div", "÷"),
    };
    row.child(key(state, key_name, label, KeyRole::Operator, move |s| {
        s.calculator.operator(operator);
    }))
}

/// One key that applies `action`.
fn key(
    state: &NotchState,
    key: &'static str,
    label: &'static str,
    role: KeyRole,
    action: impl Fn(&mut NotchState) + 'static,
) -> El {
    key_grow(state, key, label, role, 1.0, action)
}

/// One key with a grow weight.
fn key_grow(
    state: &NotchState,
    key: &'static str,
    label: &'static str,
    role: KeyRole,
    grow: f32,
    action: impl Fn(&mut NotchState) + 'static,
) -> El {
    let palette = state.palette();
    let fill = match role {
        KeyRole::Digit => tokens::NOTHING_GLASS,
        KeyRole::Operator => tokens::NOTHING_GLASS_RAISED,
        KeyRole::Primary => palette.accent,
    };
    let border = match role {
        KeyRole::Primary => palette.accent,
        KeyRole::Digit | KeyRole::Operator => tokens::NOTHING_HAIRLINE,
    };
    let color = match role {
        KeyRole::Primary => {
            tokens::accent_ink(palette.accent, tokens::NOTHING_BODY, tokens::NOTHING_TEXT)
        }
        KeyRole::Digit | KeyRole::Operator => palette.outline,
    };
    el().key(key)
        .grow(grow)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .radius(tokens::NOTHING_CALC_KEY_RADIUS)
        .fill(fill)
        .border(tokens::NOTHING_HAIRLINE_WIDTH, border)
        .hover(tokens::NOTHING_HOVER)
        .hover_motion(tokens::NOTHING_FADE, tokens::NOTHING_FADE)
        .press_motion(tokens::NOTHING_FADE, tokens::NOTHING_FADE)
        .center()
        .role("button")
        .label_static(label)
        .focusable(true)
        .on_press(action)
        .child(text(label).font(tokens::NOTHING_SANS_BODY).color(color))
}
