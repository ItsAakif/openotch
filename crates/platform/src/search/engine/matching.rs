//! Query normalization, match tiers, integer scores and bounded boosts.
//!
//! Pure helpers used by the engine: no I/O, clock read, floats or randomness.

use super::super::usage::UsageEntry;
use super::MAX_QUERY_TOKENS;

pub(super) const MAX_FIELD_MATCH_CHARS: usize = 512;
pub(super) const MAX_PATH_MATCH_CHARS: usize = 1024;
const ALL_TOKENS_IN_TITLE_BONUS: i64 = 2_000;
const USAGE_COUNT_LIMIT: u32 = 32;
const USAGE_COUNT_STEP: i64 = 10;
pub(super) const DEPTH_PENALTY_STEP: i64 = 20;
const DEPTH_PENALTY_MAX_DEPTH: i64 = 32;
const HOUR_SECS: u64 = 3_600;
const DAY_SECS: u64 = 86_400;
const WEEK_SECS: u64 = 604_800;
const MONTH_SECS: u64 = 2_592_000;

/// Allocation-free iterator over the characters [`normalize_bounded`] emits.
pub(super) struct NormalizedChars<'a> {
    raw: std::str::Chars<'a>,
    max_chars: usize,
    count: usize,
    pending_space: bool,
    lowered: Option<std::char::ToLowercase>,
    done: bool,
}

impl<'a> NormalizedChars<'a> {
    /// Normalize `raw` lazily with the same bounds as [`normalize_bounded`].
    pub(super) fn new(raw: &'a str, max_chars: usize) -> Self {
        Self {
            raw: raw.chars(),
            max_chars,
            count: 0,
            pending_space: false,
            lowered: None,
            done: false,
        }
    }
}

impl Iterator for NormalizedChars<'_> {
    type Item = char;

    fn next(&mut self) -> Option<char> {
        loop {
            if self.done {
                return None;
            }
            if let Some(lowered) = self.lowered.as_mut() {
                if let Some(ch) = lowered.next() {
                    if self.count >= self.max_chars {
                        self.done = true;
                        return None;
                    }
                    self.count += 1;
                    return Some(ch);
                }
                self.lowered = None;
                continue;
            }
            let Some(ch) = self.raw.next() else {
                self.done = true;
                return None;
            };
            if ch.is_whitespace() {
                if self.count > 0 {
                    self.pending_space = true;
                }
                continue;
            }
            if ch.is_control() {
                continue;
            }
            if self.pending_space {
                if self.count >= self.max_chars {
                    self.done = true;
                    return None;
                }
                self.pending_space = false;
                self.count += 1;
                self.lowered = Some(ch.to_lowercase());
                return Some(' ');
            }
            self.lowered = Some(ch.to_lowercase());
        }
    }
}

/// Whether the lowercased characters of `token` appear in order in `raw`.
///
/// This is a necessary condition for every match tier in [`tier_of`] and
/// [`path_match_score`], checked without allocating so non-matching files can
/// be skipped before their hit and match strings are built.
pub(super) fn normalized_contains_subsequence(raw: &str, token: &str) -> bool {
    let mut needle = token.chars();
    let Some(mut wanted) = needle.next() else {
        return true;
    };
    for ch in NormalizedChars::new(raw, usize::MAX) {
        if ch == wanted {
            match needle.next() {
                Some(next) => wanted = next,
                None => return true,
            }
        }
    }
    false
}

pub(super) fn normalize_bounded(raw: &str, max_chars: usize) -> String {
    let mut out = String::new();
    let mut count = 0usize;
    let mut pending_space = false;
    'outer: for ch in raw.chars() {
        if ch.is_whitespace() {
            if count > 0 {
                pending_space = true;
            }
            continue;
        }
        if ch.is_control() {
            continue;
        }
        for lower in ch.to_lowercase() {
            if pending_space {
                if count >= max_chars {
                    break 'outer;
                }
                out.push(' ');
                count += 1;
                pending_space = false;
            }
            if count >= max_chars {
                break 'outer;
            }
            out.push(lower);
            count += 1;
        }
    }
    out
}

pub(super) fn query_tokens(normalized: &str) -> Vec<&str> {
    normalized
        .split(' ')
        .filter(|token| !token.is_empty())
        .take(MAX_QUERY_TOKENS)
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Tier {
    None,
    Initials,
    Substring,
    WordStart,
    Prefix,
    Exact,
}

fn tier_of(field: &str, needle: &str) -> Tier {
    if field.is_empty() || needle.is_empty() {
        return Tier::None;
    }
    if field == needle {
        return Tier::Exact;
    }
    if field.starts_with(needle) {
        return Tier::Prefix;
    }
    if matches_word_start(field, needle) {
        return Tier::WordStart;
    }
    if field.contains(needle) {
        return Tier::Substring;
    }
    if acronym_matches(field, needle) {
        return Tier::Initials;
    }
    Tier::None
}

fn matches_word_start(haystack: &str, needle: &str) -> bool {
    let mut previous_alphanumeric = false;
    for (index, ch) in haystack.char_indices() {
        let alphanumeric = ch.is_alphanumeric();
        if alphanumeric && !previous_alphanumeric && haystack[index..].starts_with(needle) {
            return true;
        }
        previous_alphanumeric = alphanumeric;
    }
    false
}

fn acronym_matches(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let mut acronym = String::new();
    let mut in_word = false;
    for ch in haystack.chars() {
        if ch.is_alphanumeric() {
            if !in_word {
                acronym.push(ch);
                in_word = true;
            }
        } else {
            in_word = false;
        }
    }
    !acronym.is_empty() && acronym.starts_with(needle)
}

fn title_score(tier: Tier) -> i64 {
    match tier {
        Tier::Exact => 10_000,
        Tier::Prefix => 7_000,
        Tier::WordStart => 5_000,
        Tier::Substring => 3_500,
        Tier::Initials => 2_000,
        Tier::None => 0,
    }
}

fn secondary_score(tier: Tier) -> i64 {
    match tier {
        Tier::Exact => 5_000,
        Tier::Prefix => 3_500,
        Tier::WordStart => 2_500,
        Tier::Substring => 1_750,
        Tier::Initials => 1_000,
        Tier::None => 0,
    }
}

fn whole_query_bonus(tier: Tier) -> i64 {
    match tier {
        Tier::Exact => 40_000,
        Tier::Prefix => 25_000,
        Tier::WordStart => 15_000,
        Tier::Substring => 8_000,
        Tier::Initials => 4_000,
        Tier::None => 0,
    }
}

fn path_match_score(path: &str, token: &str) -> i64 {
    if path.is_empty() || token.is_empty() {
        return 0;
    }
    let mut best = 0i64;
    for segment in path.split(['\\', '/']) {
        if segment.is_empty() {
            continue;
        }
        if segment == token || segment.starts_with(token) || matches_word_start(segment, token) {
            best = best.max(900);
        }
    }
    if best == 0 && path.contains(token) {
        best = 700;
    }
    best
}

pub(super) struct MatchInput<'a> {
    pub(super) title: &'a str,
    pub(super) secondary: &'a [String],
    pub(super) path: Option<&'a str>,
}

pub(super) fn score_candidate(tokens: &[&str], whole: &str, input: &MatchInput<'_>) -> Option<i64> {
    if tokens.is_empty() {
        return None;
    }
    let mut total = 0i64;
    let mut all_in_title = true;
    for token in tokens {
        let title_tier = tier_of(input.title, token);
        if title_tier == Tier::None {
            all_in_title = false;
        }
        let mut best = title_score(title_tier);
        for field in input.secondary {
            best = best.max(secondary_score(tier_of(field, token)));
        }
        if let Some(path) = input.path {
            best = best.max(path_match_score(path, token));
        }
        if best <= 0 {
            return None;
        }
        total += best;
    }
    if all_in_title {
        total += ALL_TOKENS_IN_TITLE_BONUS;
    }
    total += whole_query_bonus(tier_of(input.title, whole));
    Some(total)
}

pub(super) fn push_normalized(target: &mut Vec<String>, raw: &str, max_chars: usize) {
    let normalized = normalize_bounded(raw, max_chars);
    if !normalized.is_empty() {
        target.push(normalized);
    }
}

pub(super) fn recency_boost(now_unix_secs: u64, used_unix_secs: u64) -> i64 {
    let elapsed = now_unix_secs.saturating_sub(used_unix_secs);
    if elapsed <= HOUR_SECS {
        300
    } else if elapsed <= DAY_SECS {
        200
    } else if elapsed <= WEEK_SECS {
        100
    } else if elapsed <= MONTH_SECS {
        50
    } else {
        0
    }
}

pub(super) fn usage_boost(entry: &UsageEntry, now_unix_secs: u64) -> i64 {
    let count = i64::from(entry.count.min(USAGE_COUNT_LIMIT)) * USAGE_COUNT_STEP;
    count + recency_boost(now_unix_secs, entry.last_used_unix_secs)
}

pub(super) fn path_depth(path: &str) -> i64 {
    let mut depth = 0i64;
    for part in path.split(['\\', '/']) {
        if part.is_empty() || part.ends_with(':') {
            continue;
        }
        depth += 1;
    }
    depth.min(DEPTH_PENALTY_MAX_DEPTH)
}
