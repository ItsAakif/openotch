//! The static settings search index, its ranking and the result rows.

use openotch_ui::rune::{El, col, row, text};
use openotch_ui::{settings_tokens as st, tokens};

use super::SettingsWindowState;
use super::controls::{PillTone, pill_button};
use super::pages::{self, Page};
use super::rows::card;

/// One search hit from the static page/row index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    /// The page that owns the row.
    pub page: Page,
    /// The row key, used to build `settings-row-{key}`.
    pub row: &'static str,
    /// The visible row title.
    pub title: &'static str,
    /// Ranked score; larger is a better match.
    pub score: u16,
}

/// One lowercased searchable row.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    page: Page,
    row: &'static str,
    title: &'static str,
    title_lower: String,
    page_title_lower: String,
    description_lower: String,
    synonyms_lower: Vec<String>,
    keywords_lower: Vec<String>,
}

impl Entry {
    fn best_score(&self, term: &str) -> Option<u16> {
        if self.title_lower == term {
            return Some(1000);
        }
        if self.title_lower.starts_with(term) {
            return Some(900);
        }
        if self
            .title_lower
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .any(|word| word.starts_with(term))
        {
            return Some(800);
        }
        if self.title_lower.contains(term) {
            return Some(700);
        }
        if self.synonyms_lower.iter().any(|synonym| synonym == term) {
            return Some(600);
        }
        if self
            .synonyms_lower
            .iter()
            .any(|synonym| synonym.starts_with(term))
        {
            return Some(500);
        }
        if self.keywords_lower.iter().any(|keyword| keyword == term) {
            return Some(450);
        }
        if self.description_lower.contains(term) {
            return Some(300);
        }
        if self.page_title_lower.contains(term) {
            return Some(200);
        }
        None
    }
}

/// The once-built static search index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchIndex {
    entries: Vec<Entry>,
}

impl Default for SearchIndex {
    fn default() -> Self {
        Self::build()
    }
}

impl SearchIndex {
    /// Build the index from the mounted page registry.
    #[must_use]
    pub fn build() -> Self {
        let mut entries = Vec::new();
        for spec in pages::PAGE_SPECS {
            for row in spec.rows {
                entries.push(Entry {
                    page: spec.page,
                    row: row.key,
                    title: row.title,
                    title_lower: row.title.to_ascii_lowercase(),
                    page_title_lower: spec.title.to_ascii_lowercase(),
                    description_lower: row.description.to_ascii_lowercase(),
                    synonyms_lower: row
                        .synonyms
                        .iter()
                        .map(|synonym| synonym.to_ascii_lowercase())
                        .collect(),
                    keywords_lower: row
                        .keywords
                        .iter()
                        .map(|keyword| keyword.to_ascii_lowercase())
                        .collect(),
                });
            }
        }
        Self { entries }
    }
}

/// Search the static index. Empty or whitespace queries return no hits.
///
/// Every whitespace-separated term must match at least one field (AND); each
/// term contributes its best field score. Ties keep registry order.
#[must_use]
pub fn search(query: &str, index: &SearchIndex) -> Vec<Hit> {
    let normalized = query.trim().to_ascii_lowercase();
    if normalized.is_empty() {
        return Vec::new();
    }
    let terms: Vec<&str> = normalized.split_whitespace().collect();
    let mut hits = Vec::new();
    for entry in &index.entries {
        let mut total = 0u32;
        let mut matched = true;
        for term in &terms {
            match entry.best_score(term) {
                Some(score) => total += u32::from(score),
                None => {
                    matched = false;
                    break;
                }
            }
        }
        if matched {
            hits.push(Hit {
                page: entry.page,
                row: entry.row,
                title: entry.title,
                score: total.min(u32::from(u16::MAX)) as u16,
            });
        }
    }
    // Stable: equal scores keep page order then row order from the registry.
    hits.sort_by_key(|hit| std::cmp::Reverse(hit.score));
    hits.truncate(20);
    hits
}

/// The ranked search results, the honest no-results state, or nothing.
pub(super) fn search_results(state: &SettingsWindowState) -> El {
    let hits = search(state.query(), &state.search_index);
    let count = hits.len();
    let mut list = col()
        .key("settings-results")
        .w_full()
        .gap(st::SECTION_GAP)
        .role("list")
        .label_static("Search results")
        .child(
            text(format!(
                "{count} setting{}",
                if count == 1 { "" } else { "s" }
            ))
            .font(tokens::CAPTION_TEXT)
            .color(tokens::TEXT_SECONDARY)
            .role("status"),
        );
    if hits.is_empty() {
        list = list.child(card("search-empty", vec![no_results(state)]));
    } else {
        let rows = hits.into_iter().map(|hit| result_row(state, hit)).collect();
        list = list.child(card("search-results", rows));
    }
    list
}

/// One search result: title plus page breadcrumb.
fn result_row(state: &SettingsWindowState, hit: Hit) -> El {
    let highlighted = state.highlight == Some(hit.row) && state.page == hit.page;
    let page_title = pages::title(hit.page);
    row()
        .key(format!("settings-result-{}", hit.row))
        .w_full()
        .min_h(st::RESULT_MIN_HEIGHT)
        .py(st::ROW_PADDING_Y)
        .gap(st::SWATCH_GAP)
        .items_center()
        .radius(st::NAV_ROW_RADIUS)
        .fill(if highlighted {
            tokens::SURFACE_HOVER
        } else {
            tokens::TRANSPARENT
        })
        .hover(tokens::RAIL_HOVER)
        .role("button")
        .label(format!("{}, {page_title}", hit.title))
        .focusable(true)
        .on_press_tx(move |s: &mut SettingsWindowState, tx| {
            s.open_hit(hit, tx);
        })
        .child(
            col()
                .min_w(0.0)
                .gap(st::RESULT_GAP)
                .child(
                    text(hit.title)
                        .font(st::ROW_TITLE_TEXT)
                        .color(tokens::TEXT_PRIMARY),
                )
                .child(
                    text(page_title)
                        .font(st::ROW_DESCRIPTION_TEXT)
                        .color(tokens::TEXT_SECONDARY),
                ),
        )
}

/// The no-results copy and its clear action.
fn no_results(state: &SettingsWindowState) -> El {
    let shown: String = state.query().chars().take(40).collect();
    col()
        .w_full()
        .py(st::ROW_PADDING_Y)
        .gap(st::RESULT_ACTION_GAP)
        .child(
            text(format!("No settings match \"{shown}\"."))
                .font(st::ROW_TITLE_TEXT)
                .color(tokens::TEXT_PRIMARY)
                .role("status"),
        )
        .child(
            text("Try \"startup\", \"capture\", or \"delay\".")
                .font(st::ROW_DESCRIPTION_TEXT)
                .color(tokens::TEXT_SECONDARY),
        )
        .child(
            pill_button(
                "settings-search-clear",
                "Clear search",
                "Clear search",
                true,
                PillTone::Neutral,
            )
            .on_press_tx(|s: &mut SettingsWindowState, tx| {
                s.clear_search();
                tx.focus("settings-search", true);
            }),
        )
}
