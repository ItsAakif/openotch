//! Search DTOs shared by the engine, workers and later shell views.

use std::fmt;
use std::sync::Arc;

use super::sanitize::{MAX_PATH_CHARS, MAX_URL_CHARS};
pub use crate::taskbar::{AppId, CatalogLauncher};

/// Monotonic id assigned by a surface to one search request.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct QueryId(pub u64);

impl fmt::Display for QueryId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

/// Corpus/snapshot revision; higher revisions replace equal request ids.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Revision(pub u64);

impl Revision {
    /// The next revision, saturating at the maximum value.
    #[must_use]
    pub const fn next(self) -> Self {
        Self(self.0.saturating_add(1))
    }
}

/// Which surface asked for the query.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SearchScope {
    /// Start panel search: Apps, Settings and Files only.
    Start,
    /// HyperSearch: every section, including Bookmarks and Web.
    Global,
}

/// One query request sent to the search worker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchQuery {
    /// Request id the snapshot must echo back.
    pub request: QueryId,
    /// Raw user text; the engine sanitizes and bounds it.
    pub text: String,
    /// Which surface asked.
    pub scope: SearchScope,
    /// Maximum Files rows requested; clamped by the engine.
    pub file_limit: u8,
}

/// Section order and identity inside a snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SectionKind {
    /// Installed apps.
    Apps,
    /// Settings rows.
    Settings,
    /// Indexed files and folders.
    Files,
    /// Browser bookmarks.
    Bookmarks,
    /// The single web search fallback row.
    Web,
    /// Recently used apps and files shown for an empty query.
    Recent,
}

impl SectionKind {
    /// The user-facing section heading.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Apps => "Apps",
            Self::Settings => "Settings",
            Self::Files => "Files",
            Self::Bookmarks => "Bookmarks",
            Self::Web => "Web",
            Self::Recent => "Recent",
        }
    }
}

/// What kind of result a hit represents.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HitKind {
    /// Installed app.
    App,
    /// Settings row.
    Setting,
    /// Indexed file.
    File,
    /// Indexed folder.
    Folder,
    /// Browser bookmark.
    Bookmark,
    /// Web search fallback.
    Web,
    /// Recently opened app from usage.
    RecentApp,
    /// Recent file from the Recent snapshot.
    RecentFile,
}

/// How a hit's icon should be drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IconRef {
    /// Use the app icon for this identity.
    App(AppId),
    /// Draw the named neutral glyph.
    Glyph(SearchGlyph),
    /// No icon.
    None,
}

/// Neutral glyphs available to search rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SearchGlyph {
    /// File glyph.
    File,
    /// Folder glyph.
    Folder,
    /// Settings glyph.
    Setting,
    /// Bookmark glyph.
    Bookmark,
    /// Web glyph.
    Web,
    /// Recent glyph.
    Recent,
}

/// Opaque, stable-within-a-revision hit identity for UI selection/routing.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HitId(String);

impl HitId {
    /// Wrap an engine-generated identity string.
    #[must_use]
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// The identity as a string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for HitId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// A typed action capability computed with a hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SearchActionKind {
    /// Open the target.
    Open,
    /// Launch with administrator rights.
    RunAsAdmin,
    /// Reveal the target's file location in Explorer.
    Reveal,
    /// Pin an app to the Openotch dock.
    PinToDock,
    /// Pin an app to Openotch's Start pinned list.
    PinToStart,
    /// Uninstall an app.
    Uninstall,
    /// Copy the target path.
    CopyPath,
}

/// One action row shown for a hit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionEntry {
    /// Action identity.
    pub action: SearchActionKind,
    /// Short display label.
    pub label: &'static str,
    /// Optional keyboard hint.
    pub hint: Option<&'static str>,
    /// Whether the action can currently run.
    pub enabled: bool,
    /// Honest explanation when the action is disabled.
    pub reason: Option<String>,
}

/// What a hit opens or acts on; validated at the action-worker boundary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionTarget {
    /// An installed app launcher.
    App {
        /// Stable app identity.
        id: AppId,
        /// Display name.
        name: String,
        /// How the app launches.
        launcher: CatalogLauncher,
    },
    /// A file path.
    File {
        /// Absolute path.
        path: String,
    },
    /// A folder path.
    Folder {
        /// Absolute path.
        path: String,
    },
    /// A settings page row.
    Setting {
        /// Page key.
        page: String,
        /// Row key within the page.
        row: String,
    },
    /// A browser bookmark URL.
    Bookmark {
        /// Validated http/https URL.
        url: String,
    },
    /// A web search query.
    Web {
        /// Sanitized query text.
        query: String,
    },
}

impl ActionTarget {
    /// Deterministic identity key used for usage lookups and deduplication.
    #[must_use]
    pub fn target_key(&self) -> String {
        match self {
            Self::App { id, .. } => format!("app:{}", id.as_str()),
            Self::File { path } => format!("file:{}", path.to_lowercase()),
            Self::Folder { path } => format!("folder:{}", path.to_lowercase()),
            Self::Setting { page, row } => format!("setting:{page}:{row}"),
            Self::Bookmark { url } => format!("bookmark:{url}"),
            Self::Web { query } => format!("web:{}", query.to_lowercase()),
        }
    }
}

/// One ranked result row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchHit {
    /// Stable-within-a-revision identity.
    pub id: HitId,
    /// Result kind.
    pub kind: HitKind,
    /// Sanitized display title.
    pub title: String,
    /// Sanitized context line.
    pub subtitle: String,
    /// Icon reference.
    pub icon: IconRef,
    /// Typed target for action planning.
    pub target: ActionTarget,
    /// Action capabilities computed for this hit.
    pub actions: Vec<ActionEntry>,
    /// The action Enter runs.
    pub primary: SearchActionKind,
}

/// One titled group of hits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchSection {
    /// Section identity.
    pub kind: SectionKind,
    /// Display heading.
    pub title: String,
    /// Ranked hits up to the section cap.
    pub hits: Vec<SearchHit>,
    /// Whether matches beyond the cap were omitted.
    pub truncated: bool,
}

/// One complete immutable answer to a query.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchSnapshot {
    /// Echoed request id.
    pub request: QueryId,
    /// Corpus revision this snapshot was computed from.
    pub revision: Revision,
    /// Sanitized normalized query text.
    pub query: String,
    /// Sections in display order.
    pub sections: Vec<SearchSection>,
    /// Honest empty-state copy, when the snapshot has no matching rows.
    pub empty_reason: Option<String>,
    /// Current filename index state.
    pub index: IndexStatus,
}

/// One app in the search corpus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchApp {
    /// Stable app identity.
    pub id: AppId,
    /// Display name.
    pub name: String,
    /// How the app launches.
    pub launcher: CatalogLauncher,
    /// Whether the app is pinned to the dock.
    pub pinned: bool,
    /// Unix seconds when the catalog recorded the app; `0` when unknown.
    pub installed_at_unix_secs: u64,
    /// Resolved publisher, when available.
    pub publisher: Option<String>,
    /// Resolved file/product version, when available.
    pub version: Option<String>,
}

impl SearchApp {
    /// Build an app record with no metadata and no pinned state.
    #[must_use]
    pub fn new(id: AppId, name: impl Into<String>, launcher: CatalogLauncher) -> Self {
        Self {
            id,
            name: name.into(),
            launcher,
            pinned: false,
            installed_at_unix_secs: 0,
            publisher: None,
            version: None,
        }
    }
}

/// One recent file from the existing Recent worker snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecentFile {
    /// Display name.
    pub name: String,
    /// Absolute path.
    pub path: String,
    /// Unix seconds when the shortcut last changed.
    pub used_unix_secs: u64,
}

/// One settings page/row entry in the search corpus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsEntry {
    /// Stable page key.
    pub page: String,
    /// Display page title.
    pub page_title: String,
    /// Stable row key.
    pub row: String,
    /// Row display label.
    pub title: String,
    /// Extra search keywords.
    pub keywords: Vec<String>,
}

impl SettingsEntry {
    /// Build a settings entry with no extra keywords.
    #[must_use]
    pub fn new(
        page: impl Into<String>,
        page_title: impl Into<String>,
        row: impl Into<String>,
        title: impl Into<String>,
    ) -> Self {
        Self {
            page: page.into(),
            page_title: page_title.into(),
            row: row.into(),
            title: title.into(),
            keywords: Vec::new(),
        }
    }
}

/// One indexed file or folder record in the search corpus.
///
/// Cheap to clone: the record lives behind one reference count, so index
/// snapshots and the search corpus hand out shared handles instead of
/// deep-copying every name and path.
#[derive(Clone, PartialEq, Eq)]
pub struct SearchFile(Arc<SearchFileData>);

/// Immutable fields shared by every handle to one indexed file or folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchFileData {
    /// Leaf display name.
    pub name: String,
    /// Absolute path.
    pub path: String,
    /// Whether this record is a folder.
    pub is_dir: bool,
}

impl fmt::Debug for SearchFile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SearchFile")
            .field("name", &self.0.name)
            .field("path", &self.0.path)
            .field("is_dir", &self.0.is_dir)
            .finish()
    }
}

impl std::ops::Deref for SearchFile {
    type Target = SearchFileData;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl SearchFile {
    /// Build a file record for `path` and `name`.
    #[must_use]
    pub fn new(name: impl Into<String>, path: impl Into<String>, is_dir: bool) -> Self {
        Self(Arc::new(SearchFileData {
            name: name.into(),
            path: path.into(),
            is_dir,
        }))
    }

    /// Whether two handles point at the same shared record.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn ptr_eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// One sanitized browser bookmark in the search corpus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchBookmark {
    /// Sanitized bookmark label.
    pub title: String,
    /// Validated http/https URL.
    pub url: String,
    /// Sanitized folder path label.
    pub folder: String,
}

/// Current phase of the filename index worker.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum IndexPhase {
    /// Indexing is disabled.
    #[default]
    Disabled,
    /// Enabled and up to date.
    Idle,
    /// A bounded build is running.
    Building {
        /// Entries gathered so far.
        entries: u32,
        /// Whether the build already hit a budget.
        truncated: bool,
    },
    /// A watcher/live update is running.
    Updating,
    /// Serving a stale partial index.
    Degraded {
        /// Human-readable reason.
        reason: String,
    },
    /// Indexing failed.
    Error {
        /// Human-readable reason.
        reason: String,
    },
}

/// Status of the filename index included in every snapshot.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IndexStatus {
    /// Current phase.
    pub phase: IndexPhase,
    /// Number of indexed entries.
    pub entries: u32,
    /// Whether the index hit a budget cap.
    pub partial: bool,
    /// Whether the index is stale.
    pub stale: bool,
    /// Unix seconds of the last saved index, when known.
    pub last_saved_unix: Option<u64>,
    /// Watcher kind/state when active.
    pub watcher: Option<String>,
}

/// Longest path accepted in an action target, in characters.
pub const MAX_TARGET_PATH_CHARS: usize = MAX_PATH_CHARS;
/// Longest URL accepted in an action target, in characters.
pub const MAX_TARGET_URL_CHARS: usize = MAX_URL_CHARS;
