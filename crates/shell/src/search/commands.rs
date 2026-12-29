//! Pure quick-command evaluator for HyperSearch.
//!
//! Evaluates math expressions, unit conversions and site-search shortcuts
//! without I/O or dependencies. `evaluate` returns `Some` only for confident
//! matches so ordinary words stay ordinary search queries. The module also
//! synthesizes the single Quick command hit row and keeps it at the top of a
//! snapshot while the feature gate is on.

use openotch_platform::search::{
    ActionEntry, ActionTarget, HitId, HitKind, IconRef, SearchActionKind, SearchGlyph, SearchHit,
    SearchSection, SectionKind,
};

use super::state::SearchUiState;

/// Longest query accepted by the evaluator, in bytes.
const MAX_QUERY_BYTES: usize = 256;
/// Stable id prefix shared by every quick-command hit.
pub(crate) const QUICK_HIT_PREFIX: &str = "quick-command:";
/// Quick-command hit id for math results.
pub(crate) const QUICK_MATH_ID: &str = "quick-command:math";
/// Quick-command hit id for unit conversions.
pub(crate) const QUICK_UNIT_ID: &str = "quick-command:unit";
/// Quick-command hit id for site shortcuts.
pub(crate) const QUICK_SITE_ID: &str = "quick-command:site";
/// Heading shown above the quick-command row.
const QUICK_SECTION_TITLE: &str = "Quick command";

/// One confident quick-command match for the current HyperSearch query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuickCommand {
    /// A math expression evaluated to `result`.
    Math {
        /// The trimmed expression text.
        expression: String,
        /// Formatted result, up to 10 significant digits with trailing zeros
        /// trimmed.
        result: String,
    },
    /// A unit conversion from `input` to `result` (value and canonical unit).
    Unit {
        /// The trimmed input conversion text.
        input: String,
        /// Formatted `"<value> <unit>"` result with sensible precision.
        result: String,
    },
    /// A site-search shortcut with a safe, percent-encoded URL.
    Site {
        /// Human-readable shortcut label for the result row.
        label: String,
        /// Fully encoded http(s) search URL.
        url: String,
    },
}

impl QuickCommand {
    /// The text Enter copies for math and unit results, if any.
    #[must_use]
    pub fn copy_text(&self) -> Option<&str> {
        match self {
            Self::Math { result, .. } | Self::Unit { result, .. } => Some(result),
            Self::Site { .. } => None,
        }
    }

    /// The URL Enter opens for a site shortcut, if any.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        match self {
            Self::Site { url, .. } => Some(url),
            Self::Math { .. } | Self::Unit { .. } => None,
        }
    }

    /// The row title shown in the results list.
    #[must_use]
    pub fn title(&self) -> String {
        match self {
            Self::Math { expression, result } => format!("{expression} = {result}"),
            Self::Unit { input, result } => format!("{input} = {result}"),
            Self::Site { label, .. } => label.clone(),
        }
    }

    /// The secondary line shown under the title.
    #[must_use]
    pub fn subtitle(&self) -> String {
        match self {
            Self::Math { .. } | Self::Unit { .. } => String::from("Copy result"),
            Self::Site { url, .. } => url.clone(),
        }
    }
}

/// Evaluate one HyperSearch query as a quick command when confident.
#[must_use]
pub fn evaluate(query: &str) -> Option<QuickCommand> {
    let trimmed = query.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_QUERY_BYTES {
        return None;
    }
    if let Some(site) = evaluate_site(trimmed) {
        return Some(site);
    }
    if let Some(unit) = evaluate_unit(trimmed) {
        return Some(unit);
    }
    evaluate_math(trimmed)
}

/// Collapse ASCII whitespace and strip control characters for display.
fn display_text(raw: &str) -> String {
    let mut out = String::new();
    let mut pending_space = false;
    for ch in raw.chars() {
        if ch.is_whitespace() {
            if !out.is_empty() {
                pending_space = true;
            }
            continue;
        }
        if ch.is_control() {
            continue;
        }
        if pending_space {
            out.push(' ');
            pending_space = false;
        }
        out.push(ch);
    }
    out
}

fn evaluate_site(trimmed: &str) -> Option<QuickCommand> {
    let mut parts = trimmed.splitn(2, char::is_whitespace);
    let command = parts.next()?.to_ascii_lowercase();
    let rest = parts.next()?.trim();
    if rest.is_empty() {
        return None;
    }
    let query = display_text(rest);
    if query.is_empty() {
        return None;
    }
    let encoded = percent_encode(&query);
    let (name, url) = match command.as_str() {
        "yt" => (
            "YouTube",
            format!("https://www.youtube.com/results?search_query={encoded}"),
        ),
        "gh" => ("GitHub", format!("https://github.com/search?q={encoded}")),
        "w" => (
            "Wikipedia",
            format!("https://en.wikipedia.org/w/index.php?search={encoded}"),
        ),
        _ => return None,
    };
    if url.len() > 1500 {
        return None;
    }
    Some(QuickCommand::Site {
        label: format!("Search {name}: {query}"),
        url,
    })
}

/// Percent-encode query text, keeping only RFC 3986 unreserved characters.
fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.as_bytes() {
        let keep = byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~');
        if keep {
            out.push(char::from(*byte));
        } else {
            out.push('%');
            out.push(hex_digit(byte >> 4));
            out.push(hex_digit(byte & 0x0f));
        }
    }
    out
}

const fn hex_digit(value: u8) -> char {
    match value {
        0..=9 => (b'0' + value) as char,
        _ => (b'A' + (value - 10)) as char,
    }
}

// ---------------------------------------------------------------------------
// Units
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Family {
    Length,
    Mass,
    Temperature,
    Data,
    Time,
    Speed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Temperature {
    Celsius,
    Fahrenheit,
    Kelvin,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Unit {
    family: Family,
    symbol: &'static str,
    factor: f64,
    temperature: Option<Temperature>,
}

const fn ratio(family: Family, symbol: &'static str, factor: f64) -> Unit {
    Unit {
        family,
        symbol,
        factor,
        temperature: None,
    }
}

const fn temp(symbol: &'static str, kind: Temperature) -> Unit {
    Unit {
        family: Family::Temperature,
        symbol,
        factor: 1.0,
        temperature: Some(kind),
    }
}

fn parse_unit(raw: &str) -> Option<Unit> {
    let token = raw.trim().to_ascii_lowercase();
    let unit = match token.as_str() {
        "mm" | "millimeter" | "millimeters" | "millimetre" | "millimetres" => {
            ratio(Family::Length, "mm", 0.001)
        }
        "cm" | "centimeter" | "centimeters" | "centimetre" | "centimetres" => {
            ratio(Family::Length, "cm", 0.01)
        }
        "m" | "meter" | "meters" | "metre" | "metres" => ratio(Family::Length, "m", 1.0),
        "km" | "kilometer" | "kilometers" | "kilometre" | "kilometres" => {
            ratio(Family::Length, "km", 1000.0)
        }
        "in" | "inch" | "inches" => ratio(Family::Length, "in", 0.0254),
        "ft" | "foot" | "feet" => ratio(Family::Length, "ft", 0.3048),
        "yd" | "yard" | "yards" => ratio(Family::Length, "yd", 0.9144),
        "mi" | "mile" | "miles" => ratio(Family::Length, "mi", 1609.344),
        "mg" | "milligram" | "milligrams" => ratio(Family::Mass, "mg", 0.001),
        "g" | "gram" | "grams" => ratio(Family::Mass, "g", 1.0),
        "kg" | "kilogram" | "kilograms" => ratio(Family::Mass, "kg", 1000.0),
        "oz" | "ounce" | "ounces" => ratio(Family::Mass, "oz", 28.349_523_125),
        "lb" | "lbs" | "pound" | "pounds" => ratio(Family::Mass, "lb", 453.592_37),
        "st" | "stone" | "stones" => ratio(Family::Mass, "st", 6_350.293_18),
        "t" | "tonne" | "tonnes" | "metricton" | "metrictons" => {
            ratio(Family::Mass, "t", 1_000_000.0)
        }
        "c" | "\u{00b0}c" | "celsius" | "centigrade" | "degc" => {
            temp("\u{00b0}C", Temperature::Celsius)
        }
        "f" | "\u{00b0}f" | "fahrenheit" | "degf" => temp("\u{00b0}F", Temperature::Fahrenheit),
        "k" | "kelvin" => temp("K", Temperature::Kelvin),
        "b" | "byte" | "bytes" => ratio(Family::Data, "b", 1.0),
        "kb" | "kilobyte" | "kilobytes" => ratio(Family::Data, "kb", 1_000.0),
        "mb" | "megabyte" | "megabytes" => ratio(Family::Data, "mb", 1_000_000.0),
        "gb" | "gigabyte" | "gigabytes" => ratio(Family::Data, "gb", 1_000_000_000.0),
        "tb" | "terabyte" | "terabytes" => ratio(Family::Data, "tb", 1_000_000_000_000.0),
        "kib" | "kibibyte" | "kibibytes" => ratio(Family::Data, "kib", 1024.0),
        "mib" | "mebibyte" | "mebibytes" => ratio(Family::Data, "mib", 1024.0 * 1024.0),
        "gib" | "gibibyte" | "gibibytes" => ratio(Family::Data, "gib", 1024.0 * 1024.0 * 1024.0),
        "tib" | "tebibyte" | "tebibytes" => {
            ratio(Family::Data, "tib", 1024.0 * 1024.0 * 1024.0 * 1024.0)
        }
        "ms" | "millisecond" | "milliseconds" => ratio(Family::Time, "ms", 0.001),
        "s" | "sec" | "secs" | "second" | "seconds" => ratio(Family::Time, "s", 1.0),
        "min" | "mins" | "minute" | "minutes" => ratio(Family::Time, "min", 60.0),
        "h" | "hr" | "hrs" | "hour" | "hours" => ratio(Family::Time, "h", 3600.0),
        "day" | "days" => ratio(Family::Time, "day", 86_400.0),
        "week" | "weeks" => ratio(Family::Time, "week", 604_800.0),
        "km/h" | "kmh" | "kph" => ratio(Family::Speed, "km/h", 1000.0 / 3600.0),
        "mph" | "mi/h" => ratio(Family::Speed, "mph", 1609.344 / 3600.0),
        "m/s" | "mps" => ratio(Family::Speed, "m/s", 1.0),
        _ => return None,
    };
    Some(unit)
}

fn evaluate_unit(trimmed: &str) -> Option<QuickCommand> {
    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    if tokens.len() != 4 {
        return None;
    }
    let value: f64 = tokens[0].parse().ok()?;
    if !value.is_finite() {
        return None;
    }
    let lowercase_number = tokens[0].to_ascii_lowercase();
    if !lowercase_number
        .chars()
        .all(|ch| ch.is_ascii_digit() || matches!(ch, '.' | '+' | '-' | 'e'))
    {
        return None;
    }
    let separator = tokens[2].to_ascii_lowercase();
    if separator != "to" && separator != "in" {
        return None;
    }
    let source = parse_unit(tokens[1])?;
    let target = parse_unit(tokens[3])?;
    if source.family != target.family {
        return None;
    }
    let converted = convert(value, source, target)?;
    if !converted.is_finite() {
        return None;
    }
    let formatted = format_number(converted, 6)?;
    let input = display_text(trimmed);
    Some(QuickCommand::Unit {
        input,
        result: format!("{formatted} {}", target.symbol),
    })
}

fn convert(value: f64, source: Unit, target: Unit) -> Option<f64> {
    if source.family == Family::Temperature {
        let celsius = match source.temperature? {
            Temperature::Celsius => value,
            Temperature::Fahrenheit => (value - 32.0) * 5.0 / 9.0,
            Temperature::Kelvin => value - 273.15,
        };
        let out = match target.temperature? {
            Temperature::Celsius => celsius,
            Temperature::Fahrenheit => celsius * 9.0 / 5.0 + 32.0,
            Temperature::Kelvin => celsius + 273.15,
        };
        return Some(out);
    }
    if source.factor <= 0.0 || target.factor <= 0.0 {
        return None;
    }
    Some(value * source.factor / target.factor)
}

// ---------------------------------------------------------------------------
// Math
// ---------------------------------------------------------------------------

fn evaluate_math(trimmed: &str) -> Option<QuickCommand> {
    if !trimmed.is_ascii() || trimmed.len() > MAX_QUERY_BYTES {
        return None;
    }
    let mut parser = Parser {
        input: trimmed.as_bytes(),
        pos: 0,
    };
    let value = parser.expression()?;
    parser.skip_space();
    if parser.pos != parser.input.len() || !value.is_finite() {
        return None;
    }
    let result = format_number(value, 10)?;
    Some(QuickCommand::Math {
        expression: display_text(trimmed),
        result,
    })
}

struct Parser<'a> {
    input: &'a [u8],
    pos: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.input.get(self.pos).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let byte = self.peek()?;
        self.pos += 1;
        Some(byte)
    }

    fn skip_space(&mut self) {
        while self.peek().is_some_and(|byte| byte.is_ascii_whitespace()) {
            self.pos += 1;
        }
    }

    fn expression(&mut self) -> Option<f64> {
        let mut value = self.term()?;
        loop {
            self.skip_space();
            match self.peek() {
                Some(b'+') => {
                    self.pos += 1;
                    value += self.term()?;
                }
                Some(b'-') => {
                    self.pos += 1;
                    value -= self.term()?;
                }
                _ => return value.is_finite().then_some(value),
            }
            if !value.is_finite() {
                return None;
            }
        }
    }

    fn term(&mut self) -> Option<f64> {
        let mut value = self.unary()?;
        loop {
            self.skip_space();
            let op = match self.peek() {
                Some(op @ (b'*' | b'/' | b'%')) => op,
                _ => return value.is_finite().then_some(value),
            };
            self.pos += 1;
            let right = self.unary()?;
            value = match op {
                b'*' => value * right,
                b'/' => {
                    if right == 0.0 {
                        return None;
                    }
                    value / right
                }
                _ => {
                    if right == 0.0 {
                        return None;
                    }
                    value % right
                }
            };
            if !value.is_finite() {
                return None;
            }
        }
    }

    fn unary(&mut self) -> Option<f64> {
        self.skip_space();
        match self.peek() {
            Some(b'+') => {
                self.pos += 1;
                self.unary()
            }
            Some(b'-') => {
                self.pos += 1;
                let value = self.unary()?;
                Some(-value)
            }
            _ => self.power(),
        }
    }

    fn power(&mut self) -> Option<f64> {
        let base = self.primary()?;
        self.skip_space();
        if self.peek() == Some(b'^') {
            self.pos += 1;
            let exponent = self.unary()?;
            let result = base.powf(exponent);
            return result.is_finite().then_some(result);
        }
        Some(base)
    }

    fn primary(&mut self) -> Option<f64> {
        self.skip_space();
        let byte = self.peek()?;
        if byte == b'(' {
            self.pos += 1;
            let value = self.expression()?;
            self.skip_space();
            if self.bump() != Some(b')') {
                return None;
            }
            return Some(value);
        }
        if byte.is_ascii_digit() || byte == b'.' {
            return self.number();
        }
        if byte.is_ascii_alphabetic() {
            return self.name();
        }
        None
    }

    fn number(&mut self) -> Option<f64> {
        let start = self.pos;
        while self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
            self.pos += 1;
        }
        let mut has_digit = self.pos > start;
        if self.peek() == Some(b'.') {
            self.pos += 1;
            let frac_start = self.pos;
            while self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
                self.pos += 1;
            }
            has_digit |= self.pos > frac_start;
        }
        if !has_digit {
            return None;
        }
        let text = std::str::from_utf8(&self.input[start..self.pos]).ok()?;
        let normalized = if text.ends_with('.') {
            format!("{text}0")
        } else if text.starts_with('.') {
            format!("0{text}")
        } else {
            text.to_owned()
        };
        normalized
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite())
    }

    fn name(&mut self) -> Option<f64> {
        let start = self.pos;
        while self.peek().is_some_and(|byte| byte.is_ascii_alphanumeric()) {
            self.pos += 1;
        }
        let text = std::str::from_utf8(&self.input[start..self.pos])
            .ok()?
            .to_ascii_lowercase();
        self.skip_space();
        if self.peek() == Some(b'(') {
            return self.call(&text);
        }
        match text.as_str() {
            "pi" => Some(std::f64::consts::PI),
            "e" => Some(std::f64::consts::E),
            _ => None,
        }
    }

    fn call(&mut self, name: &str) -> Option<f64> {
        if self.bump() != Some(b'(') {
            return None;
        }
        let mut args: Vec<f64> = Vec::new();
        if self.peek() != Some(b')') {
            loop {
                args.push(self.expression()?);
                self.skip_space();
                match self.peek() {
                    Some(b',') => {
                        self.pos += 1;
                    }
                    Some(b')') => break,
                    _ => return None,
                }
            }
        }
        if self.bump() != Some(b')') {
            return None;
        }
        unary_function(name, &args)
    }
}

fn unary_function(name: &str, args: &[f64]) -> Option<f64> {
    if matches!(name, "min" | "max") {
        if args.len() != 2 {
            return None;
        }
        let value = if name == "min" {
            args[0].min(args[1])
        } else {
            args[0].max(args[1])
        };
        return value.is_finite().then_some(value);
    }
    if args.len() != 1 {
        return None;
    }
    let x = args[0];
    let value = match name {
        "sqrt" => x.sqrt(),
        "sin" => x.sin(),
        "cos" => x.cos(),
        "tan" => x.tan(),
        "log" => x.log10(),
        "ln" => x.ln(),
        "abs" => x.abs(),
        "round" => x.round(),
        "floor" => x.floor(),
        "ceil" => x.ceil(),
        _ => return None,
    };
    value.is_finite().then_some(value)
}

/// Format a finite number up to `significant` digits, trimming trailing zeros.
fn format_number(value: f64, significant: usize) -> Option<String> {
    if !value.is_finite() {
        return None;
    }
    if value == 0.0 {
        return Some(String::from("0"));
    }
    let significant = significant.clamp(1, 15);
    let scientific = format!("{:.*e}", significant - 1, value);
    let (mantissa, exponent) = scientific.split_once('e')?;
    let exponent: i32 = exponent.parse().ok()?;
    let negative = mantissa.starts_with('-');
    let all_digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let digits = all_digits.trim_end_matches('0');
    let digits = if digits.is_empty() { "0" } else { digits };
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    if !(-6..=14).contains(&exponent) {
        out.push_str(&digits[..1]);
        if digits.len() > 1 {
            out.push('.');
            out.push_str(&digits[1..]);
        }
        out.push('e');
        out.push_str(&exponent.to_string());
        return Some(out);
    }
    let point = exponent + 1;
    if point <= 0 {
        out.push_str("0.");
        for _ in 0..(-point) {
            out.push('0');
        }
        out.push_str(digits);
    } else {
        let point = point as usize;
        if point >= digits.len() {
            out.push_str(digits);
            for _ in digits.len()..point {
                out.push('0');
            }
        } else {
            out.push_str(&digits[..point]);
            out.push('.');
            out.push_str(&digits[point..]);
        }
    }
    Some(out)
}

// ---------------------------------------------------------------------------
// Hit synthesis and snapshot synchronization
// ---------------------------------------------------------------------------

/// Whether `id` belongs to a synthesized quick-command hit.
#[must_use]
pub(crate) fn is_quick_command_id(id: &str) -> bool {
    id.starts_with(QUICK_HIT_PREFIX)
}

/// Whether `hit` is the synthesized quick-command row.
#[must_use]
pub(crate) fn is_quick_command_hit(hit: &SearchHit) -> bool {
    is_quick_command_id(hit.id.as_str())
}

/// Whether `id` is the copy-result quick command (math or unit).
#[must_use]
pub(crate) fn is_copy_quick_command_id(id: &str) -> bool {
    id == QUICK_MATH_ID || id == QUICK_UNIT_ID
}

/// The specific kind label for a quick-command hit.
#[must_use]
pub(crate) fn quick_hit_kind_label(hit: &SearchHit) -> Option<&'static str> {
    match hit.id.as_str() {
        QUICK_MATH_ID => Some("Calculator"),
        QUICK_UNIT_ID => Some("Unit conversion"),
        QUICK_SITE_ID => Some("Web shortcut"),
        _ => None,
    }
}

/// Whether a section is the synthesized quick-command section.
#[must_use]
pub(crate) fn is_quick_section(section: &SearchSection) -> bool {
    section.hits.iter().any(is_quick_command_hit)
}

fn quick_hit(command: &QuickCommand) -> SearchHit {
    match command {
        QuickCommand::Math { result, .. } | QuickCommand::Unit { result, .. } => SearchHit {
            id: HitId::new(if matches!(command, QuickCommand::Math { .. }) {
                QUICK_MATH_ID
            } else {
                QUICK_UNIT_ID
            }),
            kind: HitKind::Web,
            title: command.title(),
            subtitle: command.subtitle(),
            icon: IconRef::Glyph(SearchGlyph::Setting),
            target: ActionTarget::File {
                path: result.clone(),
            },
            actions: vec![ActionEntry {
                action: SearchActionKind::CopyPath,
                label: "Copy result",
                hint: Some("Enter"),
                enabled: true,
                reason: None,
            }],
            primary: SearchActionKind::CopyPath,
        },
        QuickCommand::Site { label, url } => SearchHit {
            id: HitId::new(QUICK_SITE_ID),
            kind: HitKind::Web,
            title: label.clone(),
            subtitle: command.subtitle(),
            icon: IconRef::Glyph(SearchGlyph::Web),
            target: ActionTarget::Bookmark { url: url.clone() },
            actions: vec![ActionEntry {
                action: SearchActionKind::Open,
                label: "Open",
                hint: Some("Enter"),
                enabled: true,
                reason: None,
            }],
            primary: SearchActionKind::Open,
        },
    }
}

fn quick_section(command: &QuickCommand) -> SearchSection {
    SearchSection {
        kind: SectionKind::Web,
        title: String::from(QUICK_SECTION_TITLE),
        hits: vec![quick_hit(command)],
        truncated: false,
    }
}

/// Re-sync the quick-command row at the top of the current snapshot.
///
/// Returns whether visible state changed. When `select_quick` is true and a
/// quick command exists, the quick row becomes the selected hit.
pub(crate) fn sync_quick_command(
    ui: &mut SearchUiState,
    enabled: bool,
    select_quick: bool,
) -> bool {
    let command = if enabled { evaluate(&ui.query) } else { None };
    let Some(snapshot) = ui.snapshot.as_mut() else {
        return false;
    };
    let had_quick = snapshot.sections.iter().any(is_quick_section);
    snapshot
        .sections
        .retain(|section| !is_quick_section(section));
    let has_quick = if let Some(command) = command {
        snapshot.sections.insert(0, quick_section(&command));
        true
    } else {
        false
    };
    let mut changed = had_quick != has_quick;
    let selected_was_quick = ui
        .selected
        .as_ref()
        .is_some_and(|id| is_quick_command_id(id.as_str()));
    let quick_id = if has_quick {
        snapshot
            .sections
            .first()
            .and_then(|section| section.hits.first())
            .map(|hit| hit.id.clone())
    } else {
        None
    };
    if let Some(id) = quick_id {
        if (select_quick || selected_was_quick || ui.selected.is_none())
            && ui.selected.as_ref() != Some(&id)
        {
            ui.selected = Some(id);
            ui.action_focus = None;
            ui.pending_action = None;
            changed = true;
        }
    } else if !has_quick && selected_was_quick {
        let next = snapshot
            .sections
            .first()
            .and_then(|section| section.hits.first())
            .map(|hit| hit.id.clone());
        if ui.selected != next {
            ui.selected = next;
            ui.action_focus = None;
            ui.pending_action = None;
            changed = true;
        }
    }
    changed
}

#[cfg(test)]
#[path = "commands_tests.rs"]
mod tests;
