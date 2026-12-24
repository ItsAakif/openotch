//! Fast filename index worker, bounded crawl, watcher, USN probe and store.
//!
//! The index is a separate heavy worker: it crawls roots with hard entry,
//! memory and disk caps, updates from watcher/journal events, persists
//! `search-index.bin` atomically and publishes immutable snapshots. No real
//! filesystem, watcher, journal or IOCTL runs in tests or headless scenes.

// The slice contract names the worker module index.rs inside search/index/.
#[allow(clippy::module_inception)]
pub mod index;
pub mod store;
pub mod usn;
pub mod walk;
pub mod watch;

pub use super::types::{IndexPhase, IndexStatus};
pub use index::{
    FileIndexCommand, FileIndexError, FileIndexEvent, FileIndexFeed, FileIndexRuntime,
    FileIndexService, FileIndexSettings, FileIndexSnapshot, IndexClock, SystemIndexClock,
    WATCHER_READ_DIRECTORY_CHANGES,
};
pub use store::{
    INDEX_FORMAT_MAGIC, INDEX_FORMAT_VERSION, IndexStoreError, SEARCH_INDEX_FILE_NAME,
    SEARCH_INDEX_TEMP_NAME, StoreMeta, StoredIndex, decode, encode, load_from, save_entries_to,
    save_to,
};
pub use usn::{
    FakeJournal, JournalCursor, JournalDelta, JournalProbe, JournalSource,
    MAX_JOURNAL_DELTA_EVENTS, SystemJournal, UsnError, plan_delta, validate_cursor,
};
pub use walk::{
    CHECKPOINT_ENTRY_INTERVAL, CHECKPOINT_TIME_INTERVAL, CrawlLimits, CrawlOutcome,
    DEFAULT_EXCLUDED_COMPONENTS, DirEntryInfo, DirectoryReader, MAX_INDEX_DISK_BYTES,
    MAX_INDEX_ENTRIES, MAX_INDEX_MEMORY_BYTES, MAX_INDEX_NAME_CHARS, MAX_INDEX_PATH_CHARS,
    ReadDirError, StdDirectoryReader, is_excluded_name, is_excluded_path, normalize_absolute_root,
    normalize_drive_root, normalize_drive_roots, normalize_user_roots, walk_roots,
};
pub use watch::{
    FakeWatcher, NotifyAction, NotifyEntry, SystemWatcher, WATCH_BUFFER_BYTES, WatchEvent,
    WatchParseError, WatchSession, WatchSink, Watcher, filter_event, parse_notify_buffer,
};
