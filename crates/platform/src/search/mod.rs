//! Unified search: pure ranking engine, query worker, usage and aux readers.
//!
//! The engine has no I/O, clock read, randomness or floats. The worker owns the
//! corpus, usage store and bookmark reads; no live worker is started by tests
//! or headless scenes. Nothing here imports shell or UI types.

mod sanitize;

pub mod actions;
pub mod bookmarks;
pub mod drives;
pub mod engine;
pub mod fixtures;
pub mod index;
pub mod meta;
pub mod picker;
pub mod service;
pub mod settings;
pub mod types;
pub mod usage;

pub use actions::{
    ActionBackend, ActionCapability, ActionId, ActionProgress, ActionResult,
    GOOGLE_SEARCH_TEMPLATE, MAX_PENDING_ACTION_COMMANDS, MsixTarget, PackageBackend, PackageLookup,
    PlannedAction, SearchAction, SearchActionCommand, SearchActionError, SearchActionEvent,
    SearchActionRequest, SearchActionService, SystemActionBackend, UninstallEntry,
    UninstallModeCell, UninstallPlan, UninstallVia, action_capability, plan_action,
    plan_action_with_mode,
};
pub use bookmarks::{
    BookmarkReadResult, BookmarkRoots, BookmarkSource, FileBookmarkSource, MAX_BOOKMARK_FILE_BYTES,
    MAX_BOOKMARK_FOLDER_DEPTH, MAX_BOOKMARK_NOTICE_CHARS, MAX_BOOKMARKS, MAX_PROFILES_PER_BROWSER,
    read_bookmarks,
};
pub use drives::{
    DriveListError, DriveSource, FakeDrives, FixedDrive, MAX_DRIVE_LABEL_CHARS, MAX_FIXED_DRIVES,
    SystemDrives, fixture_drive, list_fixed_drives, sanitize_fixed_drives, spawn_drive_list,
};
pub use engine::{
    APPS_CAP, BOOKMARKS_CAP, MAX_QUERY_CHARS, MAX_QUERY_TOKENS, MAX_SNAPSHOT_ROWS, RECENT_CAP,
    SETTINGS_CAP, SearchCorpus, WEB_CAP, normalize_query, query,
};
pub use fixtures::{
    FIXTURE_NOW_UNIX_SECS, fixture_corpus, fixture_query, fixture_snapshot, snapshot_has_section,
};
pub use index::{
    CrawlLimits, FileIndexCommand, FileIndexError, FileIndexEvent, FileIndexFeed, FileIndexRuntime,
    FileIndexService, FileIndexSettings, FileIndexSnapshot, IndexClock, StoreMeta, StoredIndex,
};
pub use meta::{
    AppMetadata, MAX_PUBLISHER_CHARS, MAX_VERSION_CHARS, RawVersionInfo, VersionInfoBackend,
    WindowsVersionInfo, metadata_from_raw, metadata_path, resolve_app_metadata,
};
pub use picker::{
    FakeFolderPicker, FolderPick, FolderPickError, FolderPicker, NativeFolderPicker, spawn_picker,
    validate_folder_path,
};
pub use service::{
    MAX_CORPUS_APPS, MAX_CORPUS_FILES, MAX_CORPUS_PINNED, MAX_CORPUS_RECENT_FILES,
    MAX_CORPUS_SETTINGS, REFRESH_AUX_MIN_INTERVAL_SECS, SearchClock, SearchCommand, SearchError,
    SearchEvent, SearchService, SearchServiceConfig, SystemClock,
};
pub use settings::{
    DEFAULT_FILE_LIMIT, MAX_EXCLUSION_BYTES, MAX_EXTRA_EXCLUSIONS, MAX_FILE_LIMIT,
    MAX_INDEXED_DRIVES, MIN_FILE_LIMIT, SearchEngine, SearchSettings, SearchShortcut,
    UninstallMode, WebEngine, normalize_drives, normalize_exclusions,
};
pub use types::{
    ActionEntry, ActionTarget, AppId, CatalogLauncher, HitId, HitKind, IconRef, IndexPhase,
    IndexStatus, MAX_TARGET_PATH_CHARS, MAX_TARGET_URL_CHARS, QueryId, RecentFile, Revision,
    SearchActionKind, SearchApp, SearchBookmark, SearchFile, SearchFileData, SearchGlyph,
    SearchHit, SearchQuery, SearchScope, SearchSection, SearchSnapshot, SectionKind, SettingsEntry,
};
pub use usage::{
    MAX_USAGE_BYTES, MAX_USAGE_COUNT, MAX_USAGE_ENTRIES, USAGE_FILE_NAME, UsageEntry, UsageStore,
};
