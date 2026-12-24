//! Search query worker: latest-wins coalescing, corpus updates and usage.
//!
//! One thread (`openotch-search`) blocks on the command channel, ranks queries
//! with the pure engine and owns the usage store and bookmark refresh. Queued
//! commands are drained in a bounded batch so the newest query wins; stale
//! lower request ids are ignored. Corpus/settings/usage changes re-run the last
//! query with the same request id and a higher revision. `RefreshAux` reads
//! bookmarks at most once per five seconds using the injected clock.

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use super::bookmarks::{BookmarkRoots, BookmarkSource, FileBookmarkSource, MAX_BOOKMARKS};
use super::engine::{self, SearchCorpus};
use super::index::FileIndexFeed;
use super::sanitize::{
    MAX_NOTICE_CHARS, MAX_PATH_CHARS, MAX_SUBTITLE_CHARS, MAX_TITLE_CHARS, MAX_URL_CHARS,
    clean_path, clean_text, is_clean_text, is_http_url,
};
use super::settings::SearchSettings;
use super::types::{
    ActionTarget, AppId, CatalogLauncher, IndexStatus, RecentFile, SearchApp, SearchBookmark,
    SearchFile, SearchQuery, SearchSnapshot, SettingsEntry,
};
use super::usage::UsageStore;
use crate::paths;

/// Minimum seconds between accepted `RefreshAux` bookmark reads.
pub const REFRESH_AUX_MIN_INTERVAL_SECS: u64 = 5;
/// Most apps kept in the worker corpus.
pub const MAX_CORPUS_APPS: usize = 512;
/// Most settings entries kept in the worker corpus.
pub const MAX_CORPUS_SETTINGS: usize = 512;
/// Most recent files kept in the worker corpus.
pub const MAX_CORPUS_RECENT_FILES: usize = 64;
/// Most pinned app ids kept in the worker corpus.
pub const MAX_CORPUS_PINNED: usize = 512;
/// Most indexed file/folder records kept in the worker corpus.
pub const MAX_CORPUS_FILES: usize = super::index::walk::MAX_INDEX_ENTRIES as usize;

const MAX_BATCH_COMMANDS: usize = 256;
const MAX_APP_ID_CHARS: usize = 512;
const MAX_KEY_CHARS: usize = 64;
const MAX_PAGE_TITLE_CHARS: usize = 80;
const MAX_KEYWORD_CHARS: usize = 80;
const MAX_KEYWORDS: usize = 8;
const MAX_PUBLISHER_CHARS: usize = 120;
const MAX_VERSION_CHARS: usize = 64;

/// Why the search worker could not start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SearchError {
    /// The worker thread could not be spawned.
    Spawn,
}

impl fmt::Display for SearchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn => formatter.write_str("search worker thread could not start"),
        }
    }
}

impl std::error::Error for SearchError {}

/// Injected wall clock used for recency, usage and aux rate limiting.
pub trait SearchClock: Send {
    /// Current Unix time in seconds.
    fn now_unix_secs(&self) -> u64;
}

/// Production clock backed by `SystemTime`.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl SearchClock for SystemClock {
    fn now_unix_secs(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| duration.as_secs())
    }
}

/// Injectable worker configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchServiceConfig {
    /// App data directory holding `search-usage.json`.
    pub data_dir: PathBuf,
    /// Browser profile roots used by live bookmark reads.
    pub bookmark_roots: BookmarkRoots,
}

impl SearchServiceConfig {
    /// Live configuration: real app data directory and browser profile roots.
    #[must_use]
    pub fn live() -> Self {
        Self {
            data_dir: paths::data_dir(),
            bookmark_roots: BookmarkRoots::default_roots(),
        }
    }
}

impl Default for SearchServiceConfig {
    fn default() -> Self {
        Self::live()
    }
}

/// Commands accepted by the search worker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SearchCommand {
    /// Run a query; the newest queued query wins.
    Query(SearchQuery),
    /// Replace the installed-app corpus.
    SetApps(Vec<SearchApp>),
    /// Replace the pinned app ids.
    SetPinnedApps(Vec<AppId>),
    /// Replace the recent-files corpus.
    SetRecentFiles(Vec<RecentFile>),
    /// Replace the settings entries corpus.
    SetSettings(Vec<SettingsEntry>),
    /// Replace the indexed file/folder corpus and index status.
    SetIndex(FileIndexFeed),
    /// Refresh bookmarks/recent; rate-limited to once per five seconds.
    RefreshAux,
    /// Apply normalized search settings.
    ApplySettings(SearchSettings),
    /// Record an opened target in the usage store.
    RecordOpened(ActionTarget),
    /// Clear search usage/recent apps without touching Windows Recent files.
    ClearRecent,
    /// Stop the worker cleanly.
    Shutdown,
}

/// Events emitted by the search worker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SearchEvent {
    /// A ranked snapshot for a query.
    Snapshot(SearchSnapshot),
    /// Filename index status changed.
    IndexStatus(IndexStatus),
    /// One bounded worker notice.
    Notice(String),
}

/// Starts the search worker.
#[derive(Clone, Copy, Debug, Default)]
pub struct SearchService;

impl SearchService {
    /// Start the live worker with the real data directory and clock.
    ///
    /// # Errors
    ///
    /// Returns [`SearchError::Spawn`] when the worker thread cannot be created.
    pub fn start() -> Result<(Sender<SearchCommand>, Receiver<SearchEvent>), SearchError> {
        let config = SearchServiceConfig::live();
        let bookmarks = FileBookmarkSource::new(config.bookmark_roots.clone());
        Self::start_with(config, Box::new(SystemClock), Box::new(bookmarks))
    }

    /// Start the worker with injected configuration, clock and bookmark source.
    ///
    /// Used by tests and embedding; no files are touched until the worker runs.
    ///
    /// # Errors
    ///
    /// Returns [`SearchError::Spawn`] when the worker thread cannot be created.
    pub fn start_with(
        config: SearchServiceConfig,
        clock: Box<dyn SearchClock>,
        bookmarks: Box<dyn BookmarkSource>,
    ) -> Result<(Sender<SearchCommand>, Receiver<SearchEvent>), SearchError> {
        let (command_tx, command_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();
        let spawned = thread::Builder::new()
            .name(String::from("openotch-search"))
            .spawn(move || run_worker(command_rx, event_tx, config, clock, bookmarks));
        if spawned.is_err() {
            return Err(SearchError::Spawn);
        }
        // The join handle is dropped on purpose: the worker stops when the
        // command sender closes or receives `Shutdown`.
        Ok((command_tx, event_rx))
    }
}

fn run_worker(
    commands: Receiver<SearchCommand>,
    events: Sender<SearchEvent>,
    config: SearchServiceConfig,
    clock: Box<dyn SearchClock>,
    bookmarks: Box<dyn BookmarkSource>,
) {
    let mut worker = Worker::new(config, clock, bookmarks);
    while let Ok(first) = commands.recv() {
        let mut batch = Vec::new();
        batch.push(first);
        let mut disconnected = false;
        while batch.len() < MAX_BATCH_COMMANDS {
            match commands.try_recv() {
                Ok(command) => batch.push(command),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    disconnected = true;
                    break;
                }
            }
        }
        let output = worker.process_batch(batch);
        let mut events_open = true;
        for event in output.events {
            if events.send(event).is_err() {
                events_open = false;
                break;
            }
        }
        if output.shutdown || disconnected || !events_open {
            break;
        }
    }
}

struct BatchOutput {
    events: Vec<SearchEvent>,
    shutdown: bool,
}

struct Worker {
    corpus: SearchCorpus,
    usage: UsageStore,
    last_query: Option<SearchQuery>,
    last_aux_refresh_unix: Option<u64>,
    clock: Box<dyn SearchClock>,
    bookmarks: Box<dyn BookmarkSource>,
}

impl Worker {
    fn new(
        config: SearchServiceConfig,
        clock: Box<dyn SearchClock>,
        bookmarks: Box<dyn BookmarkSource>,
    ) -> Self {
        let usage = UsageStore::load(config.data_dir);
        let corpus = SearchCorpus {
            usage: usage.entries().to_vec(),
            ..SearchCorpus::default()
        };
        Self {
            corpus,
            usage,
            last_query: None,
            last_aux_refresh_unix: None,
            clock,
            bookmarks,
        }
    }

    fn accept_query(&self, query: &SearchQuery) -> bool {
        self.last_query
            .as_ref()
            .is_none_or(|last| query.request >= last.request)
    }

    fn bump_revision(&mut self) {
        self.corpus.revision = self.corpus.revision.next();
    }

    fn refresh_aux(&mut self, notices: &mut Vec<String>) -> bool {
        let now = self.clock.now_unix_secs();
        let allowed = self
            .last_aux_refresh_unix
            .is_none_or(|last| now >= last.saturating_add(REFRESH_AUX_MIN_INTERVAL_SECS));
        if !allowed {
            return false;
        }
        self.last_aux_refresh_unix = Some(now);
        if !self.corpus.options.search_bookmarks {
            return false;
        }
        let result = self.bookmarks.read_bookmarks();
        self.corpus.bookmarks = sanitize_bookmarks(result.bookmarks);
        if let Some(notice) = result.notice {
            let bounded = bound_notice(notice);
            if !bounded.is_empty() {
                notices.push(bounded);
            }
        }
        self.bump_revision();
        true
    }

    fn process_batch(&mut self, commands: Vec<SearchCommand>) -> BatchOutput {
        let mut notices: Vec<String> = Vec::new();
        let mut dirty = false;
        let mut shutdown = false;
        for command in commands {
            match command {
                SearchCommand::Query(query) => {
                    if self.accept_query(&query) {
                        self.last_query = Some(query);
                        dirty = true;
                    }
                }
                SearchCommand::SetApps(apps) => {
                    let pinned = self.corpus.pinned_apps.clone();
                    self.corpus.apps = sanitize_apps(apps, &pinned);
                    self.bump_revision();
                    dirty = true;
                }
                SearchCommand::SetPinnedApps(ids) => {
                    self.corpus.pinned_apps = sanitize_pinned(ids);
                    let pinned: BTreeSet<&str> = self
                        .corpus
                        .pinned_apps
                        .iter()
                        .map(|id| id.as_str())
                        .collect();
                    for app in &mut self.corpus.apps {
                        app.pinned = pinned.contains(app.id.as_str());
                    }
                    self.bump_revision();
                    dirty = true;
                }
                SearchCommand::SetRecentFiles(files) => {
                    self.corpus.recent_files = sanitize_recent_files(files);
                    self.bump_revision();
                    dirty = true;
                }
                SearchCommand::SetSettings(entries) => {
                    self.corpus.settings = sanitize_settings_entries(entries);
                    self.bump_revision();
                    dirty = true;
                }
                SearchCommand::SetIndex(feed) => {
                    self.corpus.files = adopt_files(feed.entries);
                    self.corpus.index = feed.status;
                    self.bump_revision();
                    dirty = true;
                }
                SearchCommand::RefreshAux => {
                    if self.refresh_aux(&mut notices) {
                        dirty = true;
                    }
                }
                SearchCommand::ApplySettings(settings) => {
                    let normalized = settings.normalize();
                    if let Some(query) = &mut self.last_query {
                        query.file_limit = normalized.file_limit;
                    }
                    self.corpus.options = normalized;
                    self.bump_revision();
                    dirty = true;
                }
                SearchCommand::RecordOpened(target) => {
                    if let Err(error) = self.usage.record_opened(target, self.clock.now_unix_secs())
                    {
                        notices.push(bound_notice(format!(
                            "Could not save search usage: {error}"
                        )));
                    }
                    self.corpus.usage = self.usage.entries().to_vec();
                    self.bump_revision();
                    dirty = true;
                }
                SearchCommand::ClearRecent => {
                    if let Err(error) = self.usage.clear() {
                        notices.push(bound_notice(format!(
                            "Could not clear search usage: {error}"
                        )));
                    }
                    self.corpus.usage = self.usage.entries().to_vec();
                    self.bump_revision();
                    dirty = true;
                }
                SearchCommand::Shutdown => {
                    shutdown = true;
                    break;
                }
            }
        }
        let mut events = Vec::new();
        if dirty && let Some(query) = &self.last_query {
            let snapshot = engine::query(&self.corpus, query, self.clock.now_unix_secs());
            events.push(SearchEvent::Snapshot(snapshot));
        }
        for notice in notices {
            if !notice.is_empty() {
                events.push(SearchEvent::Notice(notice));
            }
        }
        BatchOutput { events, shutdown }
    }
}

fn bound_notice(raw: String) -> String {
    clean_text(&raw, MAX_NOTICE_CHARS)
}

fn sanitize_pinned(ids: Vec<AppId>) -> Vec<AppId> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for id in ids {
        if out.len() >= MAX_CORPUS_PINNED {
            break;
        }
        let cleaned = clean_path(id.as_str(), MAX_APP_ID_CHARS);
        if cleaned.is_empty() {
            continue;
        }
        if seen.insert(cleaned.clone()) {
            out.push(AppId::new(cleaned));
        }
    }
    out
}

fn sanitize_apps(apps: Vec<SearchApp>, pinned_ids: &[AppId]) -> Vec<SearchApp> {
    let pinned: BTreeSet<&str> = pinned_ids.iter().map(|id| id.as_str()).collect();
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for app in apps {
        if out.len() >= MAX_CORPUS_APPS {
            break;
        }
        let id = clean_path(app.id.as_str(), MAX_APP_ID_CHARS);
        let name = clean_text(&app.name, MAX_TITLE_CHARS);
        if id.is_empty() || name.is_empty() {
            continue;
        }
        let Some(launcher) = sanitize_launcher(&app.launcher) else {
            continue;
        };
        if !seen.insert(id.clone()) {
            continue;
        }
        out.push(SearchApp {
            pinned: app.pinned || pinned.contains(id.as_str()),
            id: AppId::new(id),
            name,
            launcher,
            installed_at_unix_secs: app.installed_at_unix_secs,
            publisher: non_empty_clean(app.publisher.as_deref(), MAX_PUBLISHER_CHARS),
            version: non_empty_clean(app.version.as_deref(), MAX_VERSION_CHARS),
        });
    }
    out
}

fn sanitize_launcher(launcher: &CatalogLauncher) -> Option<CatalogLauncher> {
    match launcher {
        CatalogLauncher::Aumid(value) => {
            let cleaned = clean_path(value, MAX_APP_ID_CHARS);
            (!cleaned.is_empty()).then_some(CatalogLauncher::Aumid(cleaned))
        }
        CatalogLauncher::Shortcut(path) => {
            let cleaned = clean_path(&path.to_string_lossy(), MAX_PATH_CHARS);
            (!cleaned.is_empty()).then_some(CatalogLauncher::Shortcut(PathBuf::from(cleaned)))
        }
        CatalogLauncher::Exe(path) => {
            let cleaned = clean_path(&path.to_string_lossy(), MAX_PATH_CHARS);
            (!cleaned.is_empty()).then_some(CatalogLauncher::Exe(PathBuf::from(cleaned)))
        }
    }
}

fn non_empty_clean(raw: Option<&str>, max_chars: usize) -> Option<String> {
    let cleaned = clean_text(raw?, max_chars);
    (!cleaned.is_empty()).then_some(cleaned)
}

fn sanitize_settings_entries(entries: Vec<SettingsEntry>) -> Vec<SettingsEntry> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for entry in entries {
        if out.len() >= MAX_CORPUS_SETTINGS {
            break;
        }
        let page = clean_text(&entry.page, MAX_KEY_CHARS);
        let page_title = clean_text(&entry.page_title, MAX_PAGE_TITLE_CHARS);
        let row = clean_text(&entry.row, MAX_KEY_CHARS);
        let title = clean_text(&entry.title, MAX_TITLE_CHARS);
        if page.is_empty() || row.is_empty() || title.is_empty() {
            continue;
        }
        if !seen.insert((page.clone(), row.clone())) {
            continue;
        }
        let keywords = entry
            .keywords
            .iter()
            .take(MAX_KEYWORDS)
            .map(|keyword| clean_text(keyword, MAX_KEYWORD_CHARS))
            .filter(|keyword| !keyword.is_empty())
            .collect();
        out.push(SettingsEntry {
            page,
            page_title,
            row,
            title,
            keywords,
        });
    }
    out
}

/// Reuse the feed's shared entries when they already satisfy the sanitizer.
///
/// Worker feeds come from a sorted map whose entries are already cleaned,
/// bounded and unique, so the hot path only validates them without allocating
/// and keeps the same `Arc` slice. Any other caller falls back to the full
/// sanitize pass, preserving the corpus guarantees.
fn adopt_files(entries: Arc<[SearchFile]>) -> Arc<[SearchFile]> {
    if valid_feed_files(&entries) {
        return entries;
    }
    Arc::from(sanitize_files(&entries))
}

fn valid_feed_files(entries: &[SearchFile]) -> bool {
    if entries.len() > MAX_CORPUS_FILES {
        return false;
    }
    let mut previous: Option<&str> = None;
    for entry in entries {
        let path: &str = &entry.path;
        let name: &str = &entry.name;
        // Non-ASCII paths fall back to the sanitizer because full Unicode
        // lowercasing (for example Greek final sigma) is contextual.
        if path.is_empty()
            || !path.is_ascii()
            || path.trim() != path
            || path.chars().any(char::is_control)
            || path.chars().count() > MAX_PATH_CHARS
            || name.is_empty()
            || !is_clean_text(name, MAX_TITLE_CHARS)
        {
            return false;
        }
        if let Some(previous) = previous
            && cmp_path_key(previous, path) != Ordering::Less
        {
            return false;
        }
        previous = Some(path);
    }
    true
}

fn fold_ascii_path(byte: u8) -> u8 {
    let normalized = if byte == b'/' { b'\\' } else { byte };
    normalized.to_ascii_lowercase()
}

/// Compare ASCII paths by the index key: separators normalized, lowercased.
fn cmp_path_key(left: &str, right: &str) -> Ordering {
    left.bytes()
        .map(fold_ascii_path)
        .cmp(right.bytes().map(fold_ascii_path))
}

fn sanitize_files(entries: &[SearchFile]) -> Vec<SearchFile> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for file in entries {
        if out.len() >= MAX_CORPUS_FILES {
            break;
        }
        let raw_path = file.path.trim();
        if raw_path.is_empty()
            || raw_path.chars().count() > MAX_PATH_CHARS
            || raw_path.chars().any(char::is_control)
        {
            continue;
        }
        let path = clean_path(raw_path, MAX_PATH_CHARS);
        let name = clean_text(&file.name, MAX_TITLE_CHARS);
        let name = if name.is_empty() {
            let trimmed = path.trim_end_matches(['\\', '/']);
            clean_text(
                trimmed.rsplit(['\\', '/']).next().unwrap_or(""),
                MAX_TITLE_CHARS,
            )
        } else {
            name
        };
        if path.is_empty() || name.is_empty() || !seen.insert(path.to_lowercase()) {
            continue;
        }
        out.push(SearchFile::new(name, path, file.is_dir));
    }
    out
}

fn sanitize_recent_files(files: Vec<RecentFile>) -> Vec<RecentFile> {
    let mut out = Vec::new();
    for file in files {
        let path = clean_path(&file.path, MAX_PATH_CHARS);
        if path.is_empty() {
            continue;
        }
        let name = clean_text(&file.name, MAX_TITLE_CHARS);
        let name = if name.is_empty() {
            let trimmed = path.trim_end_matches(['\\', '/']);
            clean_text(
                trimmed.rsplit(['\\', '/']).next().unwrap_or(""),
                MAX_TITLE_CHARS,
            )
        } else {
            name
        };
        if name.is_empty() {
            continue;
        }
        out.push(RecentFile {
            name,
            path,
            used_unix_secs: file.used_unix_secs,
        });
    }
    out.sort_by(|a, b| {
        b.used_unix_secs
            .cmp(&a.used_unix_secs)
            .then_with(|| a.path.to_lowercase().cmp(&b.path.to_lowercase()))
    });
    let mut seen = BTreeSet::new();
    out.retain(|file| seen.insert(file.path.to_lowercase()));
    out.truncate(MAX_CORPUS_RECENT_FILES);
    out
}

fn sanitize_bookmarks(bookmarks: Vec<SearchBookmark>) -> Vec<SearchBookmark> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for bookmark in bookmarks {
        if out.len() >= MAX_BOOKMARKS {
            break;
        }
        let url = clean_path(&bookmark.url, MAX_URL_CHARS);
        if !is_http_url(&url) || !seen.insert(url.clone()) {
            continue;
        }
        let title = clean_text(&bookmark.title, MAX_TITLE_CHARS);
        let title = if title.is_empty() {
            String::from("Bookmark")
        } else {
            title
        };
        let folder = clean_text(&bookmark.folder, MAX_SUBTITLE_CHARS);
        out.push(SearchBookmark { title, url, folder });
    }
    out
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod tests;
