//! Pure deterministic ranking engine for unified search.
//!
//! `query` performs no I/O, reads no clock (the caller injects `now_unix_secs`),
//! uses no randomness and compares only integer scores. Ties break by kind
//! order, case-insensitive title and hit id so equal corpora always produce
//! byte-identical snapshots.

mod hits;
mod matching;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::settings::{MAX_FILE_LIMIT, MIN_FILE_LIMIT, SearchSettings};
use super::types::{
    ActionTarget, HitKind, IndexStatus, RecentFile, Revision, SearchApp, SearchBookmark,
    SearchFile, SearchHit, SearchQuery, SearchScope, SearchSection, SearchSnapshot, SectionKind,
    SettingsEntry,
};
use super::usage::UsageEntry;
use hits::{
    launcher_path_string, make_app_hit, make_bookmark_hit, make_file_hit, make_recent_file_hit,
    make_setting_hit, web_hit,
};
use matching::{
    DEPTH_PENALTY_STEP, MAX_FIELD_MATCH_CHARS, MAX_PATH_MATCH_CHARS, MatchInput, normalize_bounded,
    normalized_contains_subsequence, path_depth, push_normalized, query_tokens, recency_boost,
    score_candidate, usage_boost,
};

/// Longest normalized query kept, in characters.
pub const MAX_QUERY_CHARS: usize = 160;
/// Most query tokens used for ranking.
pub const MAX_QUERY_TOKENS: usize = 8;
/// Most Apps rows in a snapshot.
pub const APPS_CAP: usize = 5;
/// Most Settings rows in a snapshot.
pub const SETTINGS_CAP: usize = 3;
/// Most Bookmarks rows in a snapshot.
pub const BOOKMARKS_CAP: usize = 3;
/// Most Web rows in a snapshot (one, always last in Global scope).
pub const WEB_CAP: usize = 1;
/// Most Recent rows for an empty query.
pub const RECENT_CAP: usize = 8;
/// Hard cap on all rows across a snapshot.
pub const MAX_SNAPSHOT_ROWS: usize = 24;
const KIND_WEIGHT_APP: i64 = 300;
const KIND_WEIGHT_SETTING: i64 = 240;
const KIND_WEIGHT_FILE: i64 = 180;
const KIND_WEIGHT_BOOKMARK: i64 = 120;
const PINNED_BOOST: i64 = 400;
const EMPTY_QUERY_REASON: &str = "Start typing to search apps, files and the web";
const NO_RESULTS_PREFIX: &str = "No results for \"";

/// The merged in-memory search corpus owned by the worker or fixtures.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchCorpus {
    /// Installed apps.
    pub apps: Vec<SearchApp>,
    /// Pinned app identities.
    pub pinned_apps: Vec<crate::taskbar::AppId>,
    /// Settings page/row entries.
    pub settings: Vec<SettingsEntry>,
    /// Indexed files and folders, shared with the index snapshot.
    pub files: Arc<[SearchFile]>,
    /// Recent files from the Recent worker snapshot.
    pub recent_files: Vec<RecentFile>,
    /// Browser bookmarks.
    pub bookmarks: Vec<SearchBookmark>,
    /// Opened-target usage records.
    pub usage: Vec<UsageEntry>,
    /// Effective search options.
    pub options: SearchSettings,
    /// Revision copied into emitted snapshots.
    pub revision: Revision,
    /// Filename index status copied into emitted snapshots.
    pub index: IndexStatus,
}

/// Normalize, lowercase, collapse whitespace and bound raw query text.
#[must_use]
pub fn normalize_query(raw: &str) -> String {
    normalize_bounded(raw, MAX_QUERY_CHARS)
}

/// Run a pure deterministic query against `corpus`.
#[must_use]
pub fn query(corpus: &SearchCorpus, request: &SearchQuery, now_unix_secs: u64) -> SearchSnapshot {
    let normalized = normalize_query(&request.text);
    let mut snapshot = SearchSnapshot {
        request: request.request,
        revision: corpus.revision,
        query: normalized.clone(),
        sections: Vec::new(),
        empty_reason: None,
        index: corpus.index.clone(),
    };
    if normalized.is_empty() {
        return recent_snapshot(corpus, snapshot);
    }
    let tokens = query_tokens(&normalized);
    if tokens.is_empty() {
        return recent_snapshot(corpus, snapshot);
    }
    let usage = usage_index(corpus);
    let recent = recent_file_index(corpus);
    let pinned: BTreeSet<&str> = corpus.pinned_apps.iter().map(|id| id.as_str()).collect();
    let mut sections = Vec::new();
    if let Some(section) = build_scored_section(
        SectionKind::Apps,
        APPS_CAP,
        score_apps(corpus, &tokens, &normalized, &pinned, &usage, now_unix_secs),
    ) {
        sections.push(section);
    }
    if let Some(section) = build_scored_section(
        SectionKind::Settings,
        SETTINGS_CAP,
        score_settings(corpus, &tokens, &normalized, &usage, now_unix_secs),
    ) {
        sections.push(section);
    }
    let file_limit = usize::from(request.file_limit.clamp(MIN_FILE_LIMIT, MAX_FILE_LIMIT));
    if let Some(section) = build_scored_section(
        SectionKind::Files,
        file_limit,
        score_files(corpus, &tokens, &normalized, &usage, &recent, now_unix_secs),
    ) {
        sections.push(section);
    }
    if request.scope == SearchScope::Global
        && corpus.options.search_bookmarks
        && let Some(section) = build_scored_section(
            SectionKind::Bookmarks,
            BOOKMARKS_CAP,
            score_bookmarks(corpus, &tokens, &normalized, &usage, now_unix_secs),
        )
    {
        sections.push(section);
    }
    if request.scope == SearchScope::Global {
        sections.push(SearchSection {
            kind: SectionKind::Web,
            title: SectionKind::Web.title().to_owned(),
            hits: vec![web_hit(&normalized)],
            truncated: false,
        });
    }
    let sections = enforce_total_cap(sections);
    let local_hits: usize = sections
        .iter()
        .filter(|section| section.kind != SectionKind::Web)
        .map(|section| section.hits.len())
        .sum();
    snapshot.sections = sections;
    if local_hits == 0 {
        snapshot.empty_reason = Some(format!("{NO_RESULTS_PREFIX}{normalized}\""));
    }
    snapshot
}
fn recent_snapshot(corpus: &SearchCorpus, mut snapshot: SearchSnapshot) -> SearchSnapshot {
    if !corpus.options.show_recent_when_empty {
        snapshot.empty_reason = Some(EMPTY_QUERY_REASON.to_owned());
        return snapshot;
    }
    let (hits, truncated) = build_recent(corpus);
    if hits.is_empty() {
        snapshot.empty_reason = Some(EMPTY_QUERY_REASON.to_owned());
        return snapshot;
    }
    snapshot.sections.push(SearchSection {
        kind: SectionKind::Recent,
        title: SectionKind::Recent.title().to_owned(),
        hits,
        truncated,
    });
    snapshot
}
fn enforce_total_cap(mut sections: Vec<SearchSection>) -> Vec<SearchSection> {
    let trim_order = [
        SectionKind::Files,
        SectionKind::Bookmarks,
        SectionKind::Settings,
        SectionKind::Apps,
    ];
    let mut total: usize = sections.iter().map(|section| section.hits.len()).sum();
    for kind in trim_order {
        if total <= MAX_SNAPSHOT_ROWS {
            break;
        }
        if let Some(section) = sections.iter_mut().find(|section| section.kind == kind) {
            let excess = total - MAX_SNAPSHOT_ROWS;
            let remove = excess.min(section.hits.len());
            if remove > 0 {
                section.hits.truncate(section.hits.len() - remove);
                section.truncated = true;
                total -= remove;
            }
        }
    }
    sections.retain(|section| !section.hits.is_empty());
    sections
}
fn recent_file_index(corpus: &SearchCorpus) -> BTreeMap<String, u64> {
    let mut map: BTreeMap<String, u64> = BTreeMap::new();
    for file in &corpus.recent_files {
        let key = file.path.to_lowercase();
        let used = file.used_unix_secs;
        map.entry(key)
            .and_modify(|existing| *existing = (*existing).max(used))
            .or_insert(used);
    }
    map
}

fn usage_index(corpus: &SearchCorpus) -> BTreeMap<String, &UsageEntry> {
    let mut map: BTreeMap<String, &UsageEntry> = BTreeMap::new();
    for entry in &corpus.usage {
        let key = entry.target.target_key();
        let replace = match map.get(&key) {
            Some(existing) => {
                (entry.count, entry.last_used_unix_secs)
                    > (existing.count, existing.last_used_unix_secs)
            }
            None => true,
        };
        if replace {
            map.insert(key, entry);
        }
    }
    map
}
struct ScoredHit {
    score: i64,
    title_key: String,
    id_key: String,
    hit: SearchHit,
}

fn kind_rank(kind: HitKind) -> u8 {
    match kind {
        HitKind::App => 0,
        HitKind::Setting => 1,
        HitKind::File => 2,
        HitKind::Folder => 3,
        HitKind::Bookmark => 4,
        HitKind::Web => 5,
        HitKind::RecentApp => 6,
        HitKind::RecentFile => 7,
    }
}

fn sort_scored(hits: &mut [ScoredHit]) {
    hits.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| kind_rank(a.hit.kind).cmp(&kind_rank(b.hit.kind)))
            .then_with(|| a.title_key.cmp(&b.title_key))
            .then_with(|| a.id_key.cmp(&b.id_key))
    });
}

fn build_scored_section(
    kind: SectionKind,
    cap: usize,
    mut scored: Vec<ScoredHit>,
) -> Option<SearchSection> {
    if scored.is_empty() {
        return None;
    }
    sort_scored(&mut scored);
    let truncated = scored.len() > cap;
    let hits = scored
        .into_iter()
        .take(cap)
        .map(|entry| entry.hit)
        .collect();
    Some(SearchSection {
        kind,
        title: kind.title().to_owned(),
        hits,
        truncated,
    })
}

fn scored(hit: SearchHit, score: i64) -> ScoredHit {
    ScoredHit {
        score,
        title_key: hit.title.to_lowercase(),
        id_key: hit.id.as_str().to_owned(),
        hit,
    }
}
fn score_apps(
    corpus: &SearchCorpus,
    tokens: &[&str],
    whole: &str,
    pinned: &BTreeSet<&str>,
    usage: &BTreeMap<String, &UsageEntry>,
    now_unix_secs: u64,
) -> Vec<ScoredHit> {
    let mut hits = Vec::new();
    for app in &corpus.apps {
        let Some(hit) = make_app_hit(
            HitKind::App,
            &app.id,
            &app.name,
            &app.launcher,
            app.publisher.as_deref(),
            app.version.as_deref(),
        ) else {
            continue;
        };
        let title = normalize_bounded(&hit.title, MAX_FIELD_MATCH_CHARS);
        let mut secondary = Vec::new();
        for raw in [app.publisher.as_deref(), app.version.as_deref()]
            .into_iter()
            .flatten()
        {
            push_normalized(&mut secondary, raw, MAX_FIELD_MATCH_CHARS);
        }
        let path = launcher_path_string(&app.launcher)
            .map(|raw| normalize_bounded(&raw, MAX_PATH_MATCH_CHARS));
        let input = MatchInput {
            title: &title,
            secondary: &secondary,
            path: path.as_deref(),
        };
        let Some(base) = score_candidate(tokens, whole, &input) else {
            continue;
        };
        let mut score = base + KIND_WEIGHT_APP;
        if app.pinned || pinned.contains(app.id.as_str()) {
            score += PINNED_BOOST;
        }
        if let Some(entry) = usage.get(&hit.target.target_key()) {
            score += usage_boost(entry, now_unix_secs);
        }
        hits.push(scored(hit, score));
    }
    hits
}
fn score_settings(
    corpus: &SearchCorpus,
    tokens: &[&str],
    whole: &str,
    usage: &BTreeMap<String, &UsageEntry>,
    now_unix_secs: u64,
) -> Vec<ScoredHit> {
    let mut hits = Vec::new();
    for entry in &corpus.settings {
        let Some(hit) = make_setting_hit(entry) else {
            continue;
        };
        let title = normalize_bounded(&hit.title, MAX_FIELD_MATCH_CHARS);
        let mut secondary = Vec::new();
        for keyword in entry.keywords.iter().take(8) {
            push_normalized(&mut secondary, keyword, MAX_FIELD_MATCH_CHARS);
        }
        push_normalized(&mut secondary, &entry.page_title, MAX_FIELD_MATCH_CHARS);
        push_normalized(&mut secondary, &entry.page, MAX_FIELD_MATCH_CHARS);
        push_normalized(&mut secondary, &entry.row, MAX_FIELD_MATCH_CHARS);
        let input = MatchInput {
            title: &title,
            secondary: &secondary,
            path: None,
        };
        let Some(base) = score_candidate(tokens, whole, &input) else {
            continue;
        };
        let mut score = base + KIND_WEIGHT_SETTING;
        if let Some(used) = usage.get(&hit.target.target_key()) {
            score += usage_boost(used, now_unix_secs);
        }
        hits.push(scored(hit, score));
    }
    hits
}
fn score_files(
    corpus: &SearchCorpus,
    tokens: &[&str],
    whole: &str,
    usage: &BTreeMap<String, &UsageEntry>,
    recent: &BTreeMap<String, u64>,
    now_unix_secs: u64,
) -> Vec<ScoredHit> {
    let mut hits = Vec::new();
    for file in corpus.files.iter() {
        if !file_may_match(file, tokens) {
            continue;
        }
        let Some(hit) = make_file_hit(file) else {
            continue;
        };
        let title = normalize_bounded(&hit.title, MAX_FIELD_MATCH_CHARS);
        let path = normalize_bounded(&file.path, MAX_PATH_MATCH_CHARS);
        let input = MatchInput {
            title: &title,
            secondary: &[],
            path: Some(&path),
        };
        let Some(base) = score_candidate(tokens, whole, &input) else {
            continue;
        };
        let mut score = base + KIND_WEIGHT_FILE;
        score -= path_depth(&file.path) * DEPTH_PENALTY_STEP;
        if let Some(used) = usage.get(&hit.target.target_key()) {
            score += usage_boost(used, now_unix_secs);
        }
        if !recent.is_empty()
            && let Some(&used) = recent.get(&file.path.to_lowercase())
        {
            score += recency_boost(now_unix_secs, used);
        }
        hits.push(scored(hit, score));
    }
    hits
}

/// Allocation-free necessary check before a file hit is built.
///
/// Every match tier the scorer awards implies each token appears in order in
/// the normalized title or path, so this never drops a hit the scorer keeps.
fn file_may_match(file: &SearchFile, tokens: &[&str]) -> bool {
    tokens.iter().all(|token| {
        normalized_contains_subsequence(&file.name, token)
            || normalized_contains_subsequence(&file.path, token)
    })
}
fn score_bookmarks(
    corpus: &SearchCorpus,
    tokens: &[&str],
    whole: &str,
    usage: &BTreeMap<String, &UsageEntry>,
    now_unix_secs: u64,
) -> Vec<ScoredHit> {
    let mut hits = Vec::new();
    for bookmark in &corpus.bookmarks {
        let Some(hit) = make_bookmark_hit(bookmark) else {
            continue;
        };
        let title = normalize_bounded(&hit.title, MAX_FIELD_MATCH_CHARS);
        let mut secondary = Vec::new();
        push_normalized(&mut secondary, &bookmark.folder, MAX_FIELD_MATCH_CHARS);
        push_normalized(&mut secondary, &bookmark.url, MAX_PATH_MATCH_CHARS);
        let input = MatchInput {
            title: &title,
            secondary: &secondary,
            path: None,
        };
        let Some(base) = score_candidate(tokens, whole, &input) else {
            continue;
        };
        let mut score = base + KIND_WEIGHT_BOOKMARK;
        if let Some(used) = usage.get(&hit.target.target_key()) {
            score += usage_boost(used, now_unix_secs);
        }
        hits.push(scored(hit, score));
    }
    hits
}
struct RecentCandidate {
    used_unix_secs: u64,
    dedupe_key: String,
    title_key: String,
    id_key: String,
    hit: SearchHit,
}

fn build_recent(corpus: &SearchCorpus) -> (Vec<SearchHit>, bool) {
    let mut candidates: Vec<RecentCandidate> = Vec::new();
    for entry in &corpus.usage {
        let ActionTarget::App { id, name, launcher } = &entry.target else {
            continue;
        };
        let Some(hit) = make_app_hit(HitKind::RecentApp, id, name, launcher, None, None) else {
            continue;
        };
        candidates.push(RecentCandidate {
            used_unix_secs: entry.last_used_unix_secs,
            dedupe_key: format!("app:{}", id.as_str()),
            title_key: hit.title.to_lowercase(),
            id_key: hit.id.as_str().to_owned(),
            hit,
        });
    }
    for file in &corpus.recent_files {
        let Some(hit) = make_recent_file_hit(file) else {
            continue;
        };
        candidates.push(RecentCandidate {
            used_unix_secs: file.used_unix_secs,
            dedupe_key: hit.target.target_key(),
            title_key: hit.title.to_lowercase(),
            id_key: hit.id.as_str().to_owned(),
            hit,
        });
    }
    candidates.sort_by(|a, b| {
        b.used_unix_secs
            .cmp(&a.used_unix_secs)
            .then_with(|| kind_rank(a.hit.kind).cmp(&kind_rank(b.hit.kind)))
            .then_with(|| a.title_key.cmp(&b.title_key))
            .then_with(|| a.id_key.cmp(&b.id_key))
    });
    let mut seen = BTreeSet::new();
    let mut hits = Vec::new();
    let mut unique = 0usize;
    for candidate in candidates {
        if !seen.insert(candidate.dedupe_key) {
            continue;
        }
        unique += 1;
        if hits.len() < RECENT_CAP {
            hits.push(candidate.hit);
        }
    }
    (hits, unique > RECENT_CAP)
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
