//! The immediate-execution calculator shown in the open panel.
//!
//! There is no expression parser and no keyboard requirement: every keypad press
//! is one state transition on [`CalculatorState`]. An operator evaluates the
//! pending operation immediately, so `1 + 2 × 3 =` is `9`, not `7`. The state is
//! plain data with no clock, I/O or allocation on the frame path. This module
//! also owns its Rune pane: the keypad mutates the calculator through
//! [`CalculatorHost`], so the shell only wires the tab and the state.

use openotch_ui::ios_tokens::{self, CalcKeyRole};
use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{Color, El, col, el, row, text};
use openotch_ui::theme::Theme;
use openotch_ui::tokens;

/// The four arithmetic operations on the keypad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operator {
    /// `+`
    Add,
    /// `−`
    Subtract,
    /// `×`
    Multiply,
    /// `÷`
    Divide,
}

impl Operator {
    /// Apply this operation, returning `None` when the result is undefined.
    ///
    /// Division by zero and any non-finite result are undefined; the caller turns
    /// that into the calculator's `Error` state.
    fn apply(self, left: f64, right: f64) -> Option<f64> {
        let value = match self {
            Operator::Add => left + right,
            Operator::Subtract => left - right,
            Operator::Multiply => left * right,
            Operator::Divide => {
                if right == 0.0 {
                    return None;
                }
                left / right
            }
        };
        value.is_finite().then_some(value)
    }
}

/// Maximum number of digits typed into one entry.
const MAX_ENTRY_DIGITS: usize = 12;
/// Maximum number of characters the display shows. Ten 34 pt digits fit the
/// display column beside the 220 pt keypad without an ellipsis.
const MAX_DISPLAY_CHARS: usize = 10;
/// Fraction digits kept when a computed value is formatted for display.
const MAX_FRACTION_DIGITS: usize = 6;

/// The calculator's whole state: the number being typed, the running result and
/// the wait for the next operand.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CalculatorState {
    /// The digits typed since the last operator or result; empty while the
    /// accumulator is shown.
    pub entry: String,
    /// The running result of the last completed operation.
    pub accumulator: Option<f64>,
    /// The operator waiting for a right operand.
    pub operator: Option<Operator>,
    /// Whether the last operation failed; the display stays on `Error` until clear.
    pub error: bool,
    /// Whether `equals` produced the value now shown, so the next digit starts a
    /// fresh calculation.
    pub just_evaluated: bool,
}

impl CalculatorState {
    /// Append one decimal digit, replacing a leading zero and starting fresh
    /// after `equals`.
    ///
    /// Values above `9` are ignored. Once the entry reaches its digit cap, extra
    /// digits are ignored rather than overflowing the display.
    pub fn digit(&mut self, digit: u8) {
        if self.error || digit > 9 {
            return;
        }
        if self.just_evaluated {
            self.reset_calculation();
        }
        if self.entry == "0" {
            if digit == 0 {
                return;
            }
            self.entry.clear();
        } else if self.entry == "-0" {
            if digit == 0 {
                return;
            }
            self.entry.clear();
            self.entry.push('-');
        }
        if self.digit_count() >= MAX_ENTRY_DIGITS {
            return;
        }
        self.entry.push(char::from(b'0' + digit));
    }

    /// Append a decimal point once, starting `0.` when the entry is empty.
    pub fn decimal(&mut self) {
        if self.error {
            return;
        }
        if self.just_evaluated {
            self.reset_calculation();
        }
        if self.entry.is_empty() {
            self.entry.push_str("0.");
            return;
        }
        if !self.entry.contains('.') && self.digit_count() < MAX_ENTRY_DIGITS {
            self.entry.push('.');
        }
    }

    /// Evaluate the pending operation and store `operator` as the next one.
    ///
    /// Pressing an operator twice in a row replaces the pending operator without
    /// touching the accumulator, so `1 + × 2 =` is still `2`.
    pub fn operator(&mut self, operator: Operator) {
        if self.error {
            return;
        }
        if let (Some(accumulator), Some(pending)) = (self.accumulator, self.operator) {
            if self.entry.is_empty() {
                // No new operand: the pending operator is simply replaced.
            } else {
                let Some(result) = pending.apply(accumulator, self.entry_value()) else {
                    self.fail();
                    return;
                };
                self.accumulator = Some(result);
            }
        } else {
            self.accumulator = Some(self.current_value());
        }
        self.operator = Some(operator);
        self.entry.clear();
        self.just_evaluated = false;
    }

    /// Evaluate the pending operation, or settle the typed entry as the result.
    ///
    /// After a successful evaluation the pending operator is cleared, so pressing
    /// `equals` again leaves the same value on screen.
    pub fn equals(&mut self) {
        if self.error || self.just_evaluated {
            return;
        }
        let Some(operator) = self.operator else {
            if !self.entry.is_empty() {
                self.accumulator = Some(self.entry_value());
                self.entry.clear();
                self.just_evaluated = true;
            }
            return;
        };
        let accumulator = self.accumulator.unwrap_or_else(|| self.current_value());
        let value = if self.entry.is_empty() {
            accumulator
        } else {
            self.entry_value()
        };
        let Some(result) = operator.apply(accumulator, value) else {
            self.fail();
            return;
        };
        self.accumulator = Some(result);
        self.entry.clear();
        self.operator = None;
        self.just_evaluated = true;
    }

    /// Return to the initial `0` state, clearing any error.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Flip the sign of the typed entry or, when none is typed, the shown result.
    pub fn toggle_sign(&mut self) {
        if self.error {
            return;
        }
        if self.entry.is_empty() {
            if let Some(accumulator) = self.accumulator {
                self.accumulator = Some(-accumulator);
            } else {
                self.entry.push_str("-0");
            }
            return;
        }
        if let Some(rest) = self.entry.strip_prefix('-') {
            self.entry = rest.to_string();
        } else {
            self.entry.insert(0, '-');
        }
    }

    /// Turn the current value into a percentage by dividing it by 100.
    pub fn percent(&mut self) {
        if self.error {
            return;
        }
        if self.entry.is_empty() {
            if let Some(accumulator) = self.accumulator {
                self.accumulator = Some(accumulator / 100.0);
            }
            return;
        }
        self.entry = format_number(self.entry_value() / 100.0);
        self.just_evaluated = false;
    }

    /// The text shown in the display.
    ///
    /// Numbers trim trailing zeros after the decimal point, and every result is
    /// clamped to [`MAX_DISPLAY_CHARS`]. A failed operation shows `Error` until
    /// [`CalculatorState::clear`] is pressed.
    #[must_use]
    pub fn display(&self) -> String {
        if self.error {
            return String::from("Error");
        }
        if !self.entry.is_empty() {
            return clamp_display(trim_entry(&self.entry));
        }
        if let Some(accumulator) = self.accumulator {
            return clamp_display(format_number(accumulator));
        }
        String::from("0")
    }

    /// Enter the error state; every key except Clear is ignored afterwards.
    fn fail(&mut self) {
        self.entry.clear();
        self.accumulator = None;
        self.operator = None;
        self.error = true;
        self.just_evaluated = false;
    }

    /// Start a new calculation from the next digit, discarding the last result.
    fn reset_calculation(&mut self) {
        self.entry.clear();
        self.accumulator = None;
        self.operator = None;
        self.just_evaluated = false;
    }

    /// The value of the typed entry, or zero when it is not a number yet.
    fn entry_value(&self) -> f64 {
        self.entry.parse::<f64>().unwrap_or(0.0)
    }

    /// The value the next operator or equals would start from.
    fn current_value(&self) -> f64 {
        if self.entry.is_empty() {
            self.accumulator.unwrap_or(0.0)
        } else {
            self.entry_value()
        }
    }

    /// Number of ASCII digits in the current entry.
    fn digit_count(&self) -> usize {
        self.entry.bytes().filter(u8::is_ascii_digit).count()
    }
}

/// A shell state that owns a calculator, so keypad presses can mutate it.
pub(crate) trait CalculatorHost: 'static {
    /// The calculator this host owns.
    fn calculator_mut(&mut self) -> &mut CalculatorState;
}

/// One keypad action, applied to the calculator state on press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CalcKey {
    /// Append a decimal digit.
    Digit(u8),
    /// Append a decimal point.
    Decimal,
    /// Evaluate and queue an arithmetic operator.
    Operator(Operator),
    /// Evaluate the pending operation.
    Equals,
    /// Reset to zero.
    Clear,
    /// Flip the current sign.
    Sign,
    /// Divide the current value by 100.
    Percent,
}

impl CalcKey {
    /// Apply this key to `calculator`.
    fn apply(self, calculator: &mut CalculatorState) {
        match self {
            CalcKey::Digit(digit) => calculator.digit(digit),
            CalcKey::Decimal => calculator.decimal(),
            CalcKey::Operator(operator) => calculator.operator(operator),
            CalcKey::Equals => calculator.equals(),
            CalcKey::Clear => calculator.clear(),
            CalcKey::Sign => calculator.toggle_sign(),
            CalcKey::Percent => calculator.percent(),
        }
    }
}

/// The `(fill, ink)` of one calculator key for `theme`.
///
/// iOS swaps the accent-tinted operator and equals keys for neutral frosted
/// glass through [`ios_tokens::calc_key_colors`]; every other theme keeps its
/// accent keypad byte-for-byte.
fn key_colors(theme: Theme, action: CalcKey, accent: Color) -> (Color, Color) {
    let (role, ink) = match action {
        CalcKey::Equals => (CalcKeyRole::Primary, tokens::PILL_INK),
        CalcKey::Operator(_) => (CalcKeyRole::Action, accent),
        _ => (CalcKeyRole::Digit, tokens::TEXT_PRIMARY),
    };
    ios_tokens::calc_key_colors(theme, role, accent, ink)
}

/// One calculator key: a token-only control with an accessible name.
///
/// Every key is at least [`tokens::CONTROL_HEIGHT`] tall. Off iOS, operator
/// keys carry a soft accent tint and `=` is the one solid accent key, so the
/// primary action reads without inventing a second accent hue; iOS swaps both
/// for neutral frosted glass so no teal sticker sits on its translucent body.
fn calc_key<S: CalculatorHost>(
    key: &'static str,
    label: &'static str,
    action: CalcKey,
    accent: Color,
    theme: Theme,
) -> El {
    let (fill, color) = key_colors(theme, action, accent);
    el().key(key)
        .grow(1.0)
        .min_h(tokens::CONTROL_HEIGHT)
        .radius(tokens::CALC_KEY_RADIUS)
        .fill(fill)
        .center()
        .hover(tokens::KEY_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .role("button")
        .label_static(label)
        .focusable(true)
        .on_press(move |s: &mut S| action.apply(s.calculator_mut()))
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(0.98)
        .child(text(label).font(tokens::PILL_TEXT).color(color))
}

/// One four-column keypad row.
fn calc_row<S: CalculatorHost>(
    keys: [(&'static str, &'static str, CalcKey); 4],
    accent: Color,
    theme: Theme,
) -> El {
    let mut row = row().gap(tokens::CALC_KEY_GAP).w_full();
    for (key, label, action) in keys {
        row = row.child(calc_key::<S>(key, label, action, accent, theme));
    }
    row
}

/// The calculator keypad: five 32 pt rows, four columns, all token-sized.
fn keypad<S: CalculatorHost>(accent: Color, theme: Theme) -> El {
    col()
        .gap(tokens::CALC_KEY_GAP)
        .w(tokens::CALC_KEYPAD_WIDTH)
        .child(calc_row::<S>(
            [
                ("calc-clear", "C", CalcKey::Clear),
                ("calc-sign", "±", CalcKey::Sign),
                ("calc-percent", "%", CalcKey::Percent),
                ("calc-div", "÷", CalcKey::Operator(Operator::Divide)),
            ],
            accent,
            theme,
        ))
        .child(calc_row::<S>(
            [
                ("calc-7", "7", CalcKey::Digit(7)),
                ("calc-8", "8", CalcKey::Digit(8)),
                ("calc-9", "9", CalcKey::Digit(9)),
                ("calc-mul", "×", CalcKey::Operator(Operator::Multiply)),
            ],
            accent,
            theme,
        ))
        .child(calc_row::<S>(
            [
                ("calc-4", "4", CalcKey::Digit(4)),
                ("calc-5", "5", CalcKey::Digit(5)),
                ("calc-6", "6", CalcKey::Digit(6)),
                ("calc-sub", "−", CalcKey::Operator(Operator::Subtract)),
            ],
            accent,
            theme,
        ))
        .child(calc_row::<S>(
            [
                ("calc-1", "1", CalcKey::Digit(1)),
                ("calc-2", "2", CalcKey::Digit(2)),
                ("calc-3", "3", CalcKey::Digit(3)),
                ("calc-add", "+", CalcKey::Operator(Operator::Add)),
            ],
            accent,
            theme,
        ))
        .child(
            row()
                .gap(tokens::CALC_KEY_GAP)
                .w_full()
                // A double-width zero closes the four-column row, so `=` lines
                // up with the other operators and no dead key sits on the grid.
                .child(calc_key::<S>("calc-0", "0", CalcKey::Digit(0), accent, theme).grow(2.0))
                .child(calc_key::<S>("calc-dot", ".", CalcKey::Decimal, accent, theme))
                .child(calc_key::<S>("calc-eq", "=", CalcKey::Equals, accent, theme)),
        )
}

/// The Calculator tab with the accent keypad.
///
/// Haze and the legacy accent-tinted callers keep this entry point; every other
/// theme keeps its keypad byte-for-byte because the key colors only change on
/// iOS. Use [`view_with_theme`] when the theme is known.
pub(crate) fn view<S: CalculatorHost>(calculator: &CalculatorState, accent: Color) -> El {
    view_with_theme::<S>(calculator, accent, Theme::Material)
}

/// The Calculator tab with theme-aware key colors.
///
/// The large value sits beside the four-by-five keypad; iOS paints neutral
/// frosted-glass keys through [`ios_tokens::calc_key_colors`], while every
/// other theme keeps its accent keypad.
pub(crate) fn view_with_theme<S: CalculatorHost>(
    calculator: &CalculatorState,
    accent: Color,
    theme: Theme,
) -> El {
    row()
        .w_full()
        .grow(1.0)
        .gap(tokens::CONTENT_GAP)
        .items_center()
        .child(
            col().grow(1.0).h_full().justify_center().items_end().child(
                text(calculator.display())
                    .key("calc-value")
                    .font(tokens::CALC_VALUE_TEXT)
                    .color(tokens::TEXT_PRIMARY)
                    .truncate(),
            ),
        )
        .child(keypad::<S>(accent, theme))
}

/// Trim trailing zeros after a decimal point, keeping a bare trailing dot while
/// the user is still typing.
fn trim_entry(entry: &str) -> String {
    let Some((whole, fraction)) = entry.split_once('.') else {
        return entry.to_string();
    };
    if fraction.is_empty() {
        return entry.to_string();
    }
    let trimmed = fraction.trim_end_matches('0');
    if trimmed.is_empty() {
        whole.to_string()
    } else {
        format!("{whole}.{trimmed}")
    }
}

/// Format a computed value with at most [`MAX_FRACTION_DIGITS`] decimals and no
/// trailing zeros. Negative zero is shown as `0`.
fn format_number(value: f64) -> String {
    let mut text = format!("{value:.MAX_FRACTION_DIGITS$}");
    if text.contains('.') {
        text = text.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    if text == "-0" {
        String::from("0")
    } else {
        text
    }
}

/// Clamp the display to [`MAX_DISPLAY_CHARS`] characters.
fn clamp_display(mut text: String) -> String {
    if text.chars().count() > MAX_DISPLAY_CHARS {
        text = text.chars().take(MAX_DISPLAY_CHARS).collect();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Type `digits` as consecutive digit keys.
    fn type_digits(calc: &mut CalculatorState, digits: &str) {
        for digit in digits.bytes() {
            calc.digit(digit - b'0');
        }
    }

    #[test]
    fn addition_subtraction_and_multiplication_evaluate_immediately() {
        let mut calc = CalculatorState::default();
        type_digits(&mut calc, "1");
        calc.operator(Operator::Add);
        type_digits(&mut calc, "2");
        calc.equals();
        assert_eq!(calc.display(), "3");

        calc.clear();
        type_digits(&mut calc, "2");
        calc.operator(Operator::Multiply);
        type_digits(&mut calc, "3");
        calc.equals();
        assert_eq!(calc.display(), "6");

        calc.clear();
        type_digits(&mut calc, "9");
        calc.operator(Operator::Subtract);
        type_digits(&mut calc, "4");
        calc.equals();
        assert_eq!(calc.display(), "5");
    }

    #[test]
    fn division_keeps_fractional_results() {
        let mut calc = CalculatorState::default();
        type_digits(&mut calc, "7");
        calc.operator(Operator::Divide);
        type_digits(&mut calc, "2");
        calc.equals();
        assert_eq!(calc.display(), "3.5");
    }

    #[test]
    fn chained_operators_evaluate_each_step() {
        let mut calc = CalculatorState::default();
        type_digits(&mut calc, "1");
        calc.operator(Operator::Add);
        type_digits(&mut calc, "2");
        calc.operator(Operator::Add);
        type_digits(&mut calc, "3");
        calc.equals();
        assert_eq!(calc.display(), "6");

        calc.clear();
        type_digits(&mut calc, "10");
        calc.operator(Operator::Subtract);
        type_digits(&mut calc, "4");
        calc.operator(Operator::Multiply);
        type_digits(&mut calc, "2");
        calc.equals();
        assert_eq!(calc.display(), "12", "10 - 4 = 6, then 6 x 2 = 12");
    }

    #[test]
    fn division_by_zero_is_an_error_until_clear() {
        let mut calc = CalculatorState::default();
        type_digits(&mut calc, "8");
        calc.operator(Operator::Divide);
        type_digits(&mut calc, "0");
        calc.equals();
        assert_eq!(calc.display(), "Error");
        assert!(calc.error);

        // Every key except Clear is inert while the error stands.
        type_digits(&mut calc, "5");
        calc.operator(Operator::Add);
        calc.decimal();
        calc.equals();
        assert_eq!(calc.display(), "Error");

        calc.clear();
        assert!(!calc.error);
        assert_eq!(calc.display(), "0");
    }

    #[test]
    fn clear_returns_the_initial_state() {
        let mut calc = CalculatorState::default();
        type_digits(&mut calc, "42");
        calc.operator(Operator::Multiply);
        assert_ne!(calc.display(), "0");

        calc = CalculatorState {
            error: true,
            just_evaluated: true,
            accumulator: Some(7.0),
            operator: Some(Operator::Add),
            ..CalculatorState::default()
        };
        calc.clear();
        assert_eq!(calc, CalculatorState::default());
        assert_eq!(calc.display(), "0");
    }

    #[test]
    fn decimal_cannot_repeat_and_a_leading_zero_is_replaced() {
        let mut calc = CalculatorState::default();
        type_digits(&mut calc, "0");
        assert_eq!(calc.display(), "0");
        type_digits(&mut calc, "5");
        assert_eq!(calc.display(), "5");

        calc.decimal();
        type_digits(&mut calc, "15");
        assert_eq!(calc.display(), "5.15");
        calc.decimal();
        assert_eq!(calc.display(), "5.15", "a second point is ignored");

        calc.clear();
        calc.decimal();
        type_digits(&mut calc, "5");
        assert_eq!(calc.display(), "0.5");

        // After an operator, a decimal starts a fresh `0.` entry.
        calc.operator(Operator::Add);
        calc.decimal();
        type_digits(&mut calc, "25");
        assert_eq!(calc.display(), "0.25");
    }

    #[test]
    fn sign_and_percent_transform_the_current_value() {
        let mut calc = CalculatorState::default();
        type_digits(&mut calc, "42");
        calc.toggle_sign();
        assert_eq!(calc.display(), "-42");
        calc.toggle_sign();
        assert_eq!(calc.display(), "42");

        calc.clear();
        type_digits(&mut calc, "50");
        calc.percent();
        assert_eq!(calc.display(), "0.5");

        calc.clear();
        type_digits(&mut calc, "200");
        calc.percent();
        assert_eq!(calc.display(), "2");
    }

    #[test]
    fn repeated_equals_keeps_the_result() {
        let mut calc = CalculatorState::default();
        type_digits(&mut calc, "1");
        calc.operator(Operator::Add);
        type_digits(&mut calc, "2");
        calc.equals();
        assert_eq!(calc.display(), "3");

        calc.equals();
        calc.equals();
        assert_eq!(calc.display(), "3", "equals never reapplies the operator");
    }

    #[test]
    fn display_trims_trailing_zeros_and_clamps_its_length() {
        let mut calc = CalculatorState::default();
        type_digits(&mut calc, "1");
        calc.decimal();
        type_digits(&mut calc, "50");
        assert_eq!(calc.display(), "1.5");

        calc.clear();
        type_digits(&mut calc, "1234567890123");
        assert_eq!(calc.display().chars().count(), MAX_DISPLAY_CHARS);
    }

    #[test]
    fn ios_keys_are_neutral_glass_and_other_themes_keep_the_accent_keypad() {
        let accent = tokens::ACCENT_CYAN;
        let (fill, ink) = key_colors(Theme::Ios, CalcKey::Equals, accent);
        assert_eq!(fill, ios_tokens::IOS_KEY_PRIMARY_FILL);
        assert_eq!(ink, tokens::TEXT_PRIMARY);
        let (fill, ink) = key_colors(Theme::Ios, CalcKey::Operator(Operator::Add), accent);
        assert_eq!(fill, ios_tokens::IOS_KEY_ACTION_FILL);
        assert_eq!(ink, tokens::TEXT_PRIMARY);
        assert_eq!(
            (fill.r, fill.g, fill.b),
            (
                tokens::TEXT_PRIMARY.r,
                tokens::TEXT_PRIMARY.g,
                tokens::TEXT_PRIMARY.b
            ),
            "the iOS operator key is neutral bone glass, never teal"
        );
        let (fill, ink) = key_colors(Theme::Ios, CalcKey::Digit(7), accent);
        assert_eq!((fill, ink), (tokens::GLASS_HOVER, tokens::TEXT_PRIMARY));

        for theme in [Theme::Material, Theme::Haze, Theme::Nthing] {
            let (fill, ink) = key_colors(theme, CalcKey::Equals, accent);
            assert_eq!((fill, ink), (accent, tokens::PILL_INK));
            let (fill, ink) = key_colors(theme, CalcKey::Operator(Operator::Add), accent);
            assert_eq!(ink, accent);
            assert_eq!((fill.r, fill.g, fill.b), (accent.r, accent.g, accent.b));
            assert!((fill.a - tokens::CHIP_TINT_ALPHA).abs() < 1e-6);
            let (fill, ink) = key_colors(theme, CalcKey::Digit(7), accent);
            assert_eq!((fill, ink), (tokens::SURFACE_HOVER, tokens::TEXT_PRIMARY));
        }
    }

    #[test]
    fn a_digit_after_equals_starts_a_new_calculation() {
        let mut calc = CalculatorState::default();
        type_digits(&mut calc, "8");
        calc.operator(Operator::Divide);
        type_digits(&mut calc, "2");
        calc.equals();
        assert_eq!(calc.display(), "4");

        type_digits(&mut calc, "6");
        assert_eq!(calc.display(), "6");
        assert_eq!(calc.accumulator, None);
    }
}
