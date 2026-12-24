//! Filename index worker: crawls, watches, persists and publishes snapshots.
//!
//! `FileIndexService` is a separate blocking worker thread. Every settings
//! apply, rebuild or rescan advances a generation token; a build thread checks
//! the token while crawling and late results from an old generation are
//! ignored. Watcher events are filtered, coalesced per batch and checkpointed
//! atomically; idle periods do no work. Tests inject fake readers, watchers,
//! journals and a fixed clock, and never start a real watcher or crawl a user
//! folder.

#![allow(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::super::settings::normalize_exclusions;
use super::super::types::{IndexPhase, IndexStatus, SearchFile};
use super::store::{self, StoreMeta};
use super::usn::{
    JournalCursor, JournalSource, MAX_JOURNAL_DELTA_EVENTS, SystemJournal, plan_delta,
};
use super::walk::{
    CrawlLimits, DirectoryReader, MAX_INDEX_NAME_CHARS, MAX_INDEX_PATH_CHARS, StdDirectoryReader,
    normalize_drive_roots, normalize_user_roots, walk_roots_with_checkpoint,
};
use super::watch::{SystemWatcher, WatchEvent, WatchSession, WatchSink, Watcher, filter_event};

/// Honest watcher label while ReadDirectoryChangesW handles live updates.
pub const WATCHER_READ_DIRECTORY_CHANGES: &str = "ReadDirectoryChangesW";
/// Internal command/event batch bound per worker wake.
const MAX_INTERNAL_BATCH: usize = 128;
/// Quiet window that ends a watch burst once no new event arrives.
const WATCH_COALESCE_QUIET: Duration = Duration::from_millis(300);
/// Hard cap on one coalesced watch burst so shutdown and status stay timely.
const WATCH_COALESCE_MAX: Duration = Duration::from_millis(1_000);

/// Settings applied to the filename index worker.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileIndexSettings {
    /// Whether indexing is enabled.
    pub enabled: bool,
    /// User folders (empty in live settings; resolved on the worker).
    pub user_folders: Vec<PathBuf>,
    /// Fixed drive roots such as `c:\`.
    pub drive_roots: Vec<PathBuf>,
    /// Extra absolute excluded folders.
    pub extra_exclusions: Vec<String>,
}

impl FileIndexSettings {
    /// Normalize roots and exclusions into their bounded persisted shape.
    #[must_use]
    pub fn normalize(mut self) -> Self {
        self.user_folders = normalize_user_roots(&self.user_folders);
        self.drive_roots = normalize_drive_roots(&self.drive_roots);
        self.extra_exclusions = normalize_exclusions(&self.extra_exclusions);
        self
    }

    /// Effective roots with contained sub-roots removed to avoid double crawls.
    #[must_use]
    pub fn roots(&self) -> Vec<PathBuf> {
        let mut candidates: Vec<PathBuf> = Vec::new();
        for root in self.user_folders.iter().chain(self.drive_roots.iter()) {
            let key = root.to_string_lossy().to_lowercase();
            if !candidates
                .iter()
                .any(|existing| existing.to_string_lossy().to_lowercase() == key)
            {
                candidates.push(root.clone());
            }
        }
        let snapshot = candidates.clone();
        candidates.retain(|root| {
            let key = root
                .to_string_lossy()
                .replace('/', "\\")
                .trim_end_matches('\\')
                .to_lowercase();
            !snapshot.iter().any(|other| {
                let other_key = other
                    .to_string_lossy()
                    .replace('/', "\\")
                    .trim_end_matches('\\')
                    .to_lowercase();
                other_key != key
                    && key
                        .strip_prefix(&other_key)
                        .is_some_and(|rest| rest.starts_with('\\'))
            })
        });
        candidates
    }

    /// Stable signature of the normalized roots and extra exclusions.
    #[must_use]
    pub fn signature(&self) -> u64 {
        let normalized = self.clone().normalize();
        let mut roots: Vec<String> = normalized
            .user_folders
            .iter()
            .chain(normalized.drive_roots.iter())
            .map(|root| root.to_string_lossy().replace('/', "\\").to_lowercase())
            .collect();
        roots.sort();
        roots.dedup();
        let mut extras: Vec<String> = normalized
            .extra_exclusions
            .iter()
            .map(|extra| extra.replace('/', "\\").to_lowercase())
            .collect();
        extras.sort();
        extras.dedup();
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for part in roots
            .iter()
            .map(String::as_str)
            .chain(std::iter::once("|"))
            .chain(extras.iter().map(String::as_str))
            .chain(std::iter::once("|"))
        {
            for byte in part.as_bytes() {
                hash ^= u64::from(*byte);
                hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
            }
            hash ^= 0xff;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash
    }
}

/// Commands accepted by the filename index worker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileIndexCommand {
    /// Replace settings; cancels the current build and starts a fresh one.
    ApplySettings(FileIndexSettings),
    /// Force a full rebuild with the current settings.
    Rebuild,
    /// Emit the current status once.
    RefreshStatus,
    /// Stop the worker cleanly.
    Shutdown,
}

/// Immutable index entries and status for one generation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileIndexSnapshot {
    /// Indexed files and folders in stable path order; each entry is a shared
    /// handle, so cloning a snapshot never copies names or paths.
    pub entries: Arc<[SearchFile]>,
    /// Status captured with this snapshot.
    pub status: IndexStatus,
    /// Generation that produced the snapshot.
    pub generation: u64,
}

impl FileIndexSnapshot {
    /// Empty snapshot for a status and generation.
    #[must_use]
    pub fn empty(status: IndexStatus, generation: u64) -> Self {
        Self {
            entries: Arc::from(Vec::<SearchFile>::new()),
            status,
            generation,
        }
    }
}

/// Bounded feed of file records handed to `SearchService`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileIndexFeed {
    /// Indexed files and folders; the shared slice from the snapshot.
    pub entries: Arc<[SearchFile]>,
    /// Index status copied into the search corpus/snapshot.
    pub status: IndexStatus,
}

impl FileIndexFeed {
    /// Build a feed from a published snapshot without cloning entries.
    #[must_use]
    pub fn from_snapshot(snapshot: &FileIndexSnapshot) -> Self {
        Self {
            entries: Arc::clone(&snapshot.entries),
            status: snapshot.status.clone(),
        }
    }
}

/// Events emitted by the filename index worker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileIndexEvent {
    /// Immutable snapshot for a finished build, update or empty state.
    Snapshot(Arc<FileIndexSnapshot>),
    /// Current status; also included in every snapshot.
    Status(IndexStatus),
}

/// Why the filename index worker could not start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileIndexError {
    /// The worker thread could not be spawned.
    Spawn,
}

impl fmt::Display for FileIndexError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn => formatter.write_str("file index worker thread could not start"),
        }
    }
}

impl std::error::Error for FileIndexError {}

/// Injected wall clock for saved timestamps and deterministic tests.
pub trait IndexClock: Send + Sync {
    /// Current Unix time in seconds.
    fn now_unix_secs(&self) -> u64;
}

/// Production clock backed by `SystemTime`.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemIndexClock;

impl IndexClock for SystemIndexClock {
    fn now_unix_secs(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| duration.as_secs())
    }
}

/// Injected collaborators for the index worker.
#[derive(Clone)]
pub struct FileIndexRuntime {
    /// Directory holding `search-index.bin`.
    pub data_dir: PathBuf,
    /// Crawl budgets.
    pub limits: CrawlLimits,
    /// Directory listing backend.
    pub reader: Arc<dyn DirectoryReader>,
    /// Watcher backend.
    pub watcher: Arc<dyn Watcher>,
    /// USN journal provider.
    pub journal: Arc<dyn JournalSource>,
    /// Clock for persisted timestamps.
    pub clock: Arc<dyn IndexClock>,
    /// Resolve known user folders on the worker when `user_folders` is empty.
    pub include_default_user_folders: bool,
}

impl FileIndexRuntime {
    /// Live runtime using real paths, watcher, journal probe and clock.
    #[must_use]
    pub fn live() -> Self {
        Self {
            data_dir: crate::paths::data_dir(),
            limits: CrawlLimits::default(),
            reader: Arc::new(StdDirectoryReader),
            watcher: Arc::new(SystemWatcher),
            journal: Arc::new(SystemJournal),
            clock: Arc::new(SystemIndexClock),
            include_default_user_folders: true,
        }
    }
}

/// Channels and join handle returned by the test-friendly worker start.
type FileIndexThreads = (
    Sender<FileIndexCommand>,
    Receiver<FileIndexEvent>,
    JoinHandle<()>,
);

/// Starts the filename index worker.
#[derive(Clone, Copy, Debug, Default)]
pub struct FileIndexService;

impl FileIndexService {
    /// Start the live worker with real collaborators.
    ///
    /// # Errors
    ///
    /// Returns [`FileIndexError::Spawn`] when a worker thread cannot be created.
    pub fn start() -> Result<(Sender<FileIndexCommand>, Receiver<FileIndexEvent>), FileIndexError> {
        Self::start_with(FileIndexRuntime::live())
    }

    /// Start the worker with injected collaborators; no live worker is started
    /// by tests or headless scenes.
    ///
    /// # Errors
    ///
    /// Returns [`FileIndexError::Spawn`] when a worker thread cannot be created.
    pub fn start_with(
        runtime: FileIndexRuntime,
    ) -> Result<(Sender<FileIndexCommand>, Receiver<FileIndexEvent>), FileIndexError> {
        let (tx, rx, handle) = Self::start_with_handle(runtime)?;
        drop(handle);
        Ok((tx, rx))
    }

    /// Test-friendly start returning the service thread handle for clean joins.
    ///
    /// # Errors
    ///
    /// Returns [`FileIndexError::Spawn`] when a thread cannot be created.
    pub(crate) fn start_with_handle(
        runtime: FileIndexRuntime,
    ) -> Result<FileIndexThreads, FileIndexError> {
        let (command_tx, command_rx) = mpsc::channel::<FileIndexCommand>();
        let (event_tx, event_rx) = mpsc::channel::<FileIndexEvent>();
        let (internal_tx, internal_rx) = mpsc::channel::<InternalMessage>();
        let relay_tx = internal_tx.clone();
        let relay = thread::Builder::new()
            .name(String::from("openotch-file-index-commands"))
            .spawn(move || relay_commands(command_rx, relay_tx));
        if relay.is_err() {
            return Err(FileIndexError::Spawn);
        }
        let worker_internal = internal_tx.clone();
        let worker = thread::Builder::new()
            .name(String::from("openotch-file-index"))
            .spawn(move || run_service(runtime, internal_rx, event_tx, worker_internal));
        match worker {
            Ok(handle) => Ok((command_tx, event_rx, handle)),
            Err(_) => Err(FileIndexError::Spawn),
        }
    }
}

fn relay_commands(commands: Receiver<FileIndexCommand>, internal: Sender<InternalMessage>) {
    while let Ok(command) = commands.recv() {
        if internal.send(InternalMessage::Command(command)).is_err() {
            break;
        }
    }
    // Channel dropped: ask the worker to stop; ignore a worker already gone.
    // The worker may already be gone; the relay thread is done either way.
    let _ = internal.send(InternalMessage::PublicClosed);
}

enum InternalMessage {
    Command(FileIndexCommand),
    PublicClosed,
    BuildProgress {
        generation: u64,
        entries: u32,
        truncated: bool,
    },
    BuildFinished {
        generation: u64,
        outcome: BuildOutcome,
    },
    Watch {
        generation: u64,
        event: WatchEvent,
    },
}

struct BuildOutcome {
    entries: Vec<SearchFile>,
    partial: bool,
    reason: Option<String>,
    roots_read: u32,
    saved_unix: Option<u64>,
    save_error: Option<String>,
    used_journal: bool,
    cursor: Option<JournalCursor>,
}

struct BuildRequest {
    generation: u64,
    settings: FileIndexSettings,
    runtime: FileIndexRuntime,
    internal_tx: Sender<InternalMessage>,
    active_generation: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
}

struct Service {
    runtime: FileIndexRuntime,
    events: Sender<FileIndexEvent>,
    internal_tx: Sender<InternalMessage>,
    generation: u64,
    active_generation: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
    settings: Option<FileIndexSettings>,
    entries: BTreeMap<String, SearchFile>,
    status: IndexStatus,
    partial: bool,
    partial_reason: Option<String>,
    cursor: Option<JournalCursor>,
    watcher: Option<Box<dyn WatchSession>>,
    builds: Vec<JoinHandle<()>>,
    events_closed: bool,
}

fn run_service(
    runtime: FileIndexRuntime,
    internal_rx: Receiver<InternalMessage>,
    events: Sender<FileIndexEvent>,
    internal_tx: Sender<InternalMessage>,
) {
    let mut service = Service {
        runtime,
        events,
        internal_tx,
        generation: 0,
        active_generation: Arc::new(AtomicU64::new(0)),
        stop: Arc::new(AtomicBool::new(false)),
        settings: None,
        entries: BTreeMap::new(),
        status: IndexStatus::default(),
        partial: false,
        partial_reason: None,
        cursor: None,
        watcher: None,
        builds: Vec::new(),
        events_closed: false,
    };
    let mut disconnected = false;
    while let Ok(first) = internal_rx.recv() {
        let mut batch = Vec::with_capacity(16);
        batch.push(first);
        drain_internal(&internal_rx, &mut batch, &mut disconnected);
        if !disconnected && watch_burst_needs_coalescing(&batch) {
            coalesce_watch_burst(&internal_rx, &mut batch, &mut disconnected);
        }
        if service.process_batch(batch) || disconnected {
            break;
        }
    }
    service.shutdown();
}

fn drain_internal(
    internal_rx: &Receiver<InternalMessage>,
    batch: &mut Vec<InternalMessage>,
    disconnected: &mut bool,
) {
    while batch.len() < MAX_INTERNAL_BATCH {
        match internal_rx.try_recv() {
            Ok(message) => batch.push(message),
            Err(TryRecvError::Empty) => break,
            Err(TryRecvError::Disconnected) => {
                *disconnected = true;
                break;
            }
        }
    }
}

fn is_ordinary_watch(message: &InternalMessage) -> bool {
    matches!(
        message,
        InternalMessage::Watch { event, .. }
            if !matches!(event, WatchEvent::Overflow | WatchEvent::Failed { .. })
    )
}

/// Whether a batch should wait for the rest of a watch burst before acting.
///
/// Only batches made purely of ordinary watch events wait. Commands, build
/// results, overflow and failure events are processed immediately.
fn watch_burst_needs_coalescing(batch: &[InternalMessage]) -> bool {
    !batch.is_empty() && batch.iter().all(is_ordinary_watch)
}

/// Whether the coalescing window should keep waiting for another event.
fn should_keep_draining_watch_burst(elapsed_total: Duration, quiet_elapsed: Duration) -> bool {
    elapsed_total < WATCH_COALESCE_MAX && quiet_elapsed < WATCH_COALESCE_QUIET
}

/// Pull follow-up events into `batch` until the burst goes quiet or hits its cap.
fn coalesce_watch_burst(
    internal_rx: &Receiver<InternalMessage>,
    batch: &mut Vec<InternalMessage>,
    disconnected: &mut bool,
) {
    let started = Instant::now();
    let mut last_event = started;
    while batch.len() < MAX_INTERNAL_BATCH {
        let now = Instant::now();
        let elapsed_total = now.saturating_duration_since(started);
        let quiet_elapsed = now.saturating_duration_since(last_event);
        if !should_keep_draining_watch_burst(elapsed_total, quiet_elapsed) {
            break;
        }
        let remaining_quiet = WATCH_COALESCE_QUIET.saturating_sub(quiet_elapsed);
        let remaining_total = WATCH_COALESCE_MAX.saturating_sub(elapsed_total);
        let wait = remaining_quiet.min(remaining_total);
        match internal_rx.recv_timeout(wait) {
            Ok(message) => {
                let ordinary_watch = is_ordinary_watch(&message);
                batch.push(message);
                if !ordinary_watch {
                    break;
                }
                last_event = Instant::now();
            }
            Err(RecvTimeoutError::Timeout) => break,
            Err(RecvTimeoutError::Disconnected) => {
                *disconnected = true;
                break;
            }
        }
    }
}

impl Service {
    fn next_generation(&mut self) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        if self.generation == 0 {
            self.generation = 1;
        }
        self.active_generation
            .store(self.generation, Ordering::Release);
        self.generation
    }

    fn emit(&mut self, event: FileIndexEvent) -> bool {
        if self.events.send(event).is_err() {
            self.events_closed = true;
            return false;
        }
        true
    }

    fn emit_status(&mut self) -> bool {
        let status = self.status.clone();
        self.emit(FileIndexEvent::Status(status))
    }

    fn publish(&mut self, entries: Arc<[SearchFile]>, generation: u64) {
        let status = self.status.clone();
        let snapshot = Arc::new(FileIndexSnapshot {
            entries,
            status: status.clone(),
            generation,
        });
        if self.emit(FileIndexEvent::Status(status)) {
            self.emit(FileIndexEvent::Snapshot(snapshot));
        }
    }

    fn entries_snapshot(&self) -> Arc<[SearchFile]> {
        // Cloning a SearchFile only bumps its reference count; the snapshot
        // slice shares the map's records instead of copying their strings.
        Arc::from(self.entries.values().cloned().collect::<Vec<_>>())
    }

    fn stop_watcher(&mut self) {
        if let Some(mut watcher) = self.watcher.take() {
            watcher.stop();
        }
    }

    fn prune_builds(&mut self) {
        self.builds.retain(|handle| !handle.is_finished());
    }

    fn apply_settings(&mut self, settings: FileIndexSettings) {
        let mut settings = settings.normalize();
        if self.runtime.include_default_user_folders
            && settings.enabled
            && settings.user_folders.is_empty()
        {
            settings.user_folders = default_user_folders();
            settings = settings.normalize();
        }
        self.stop_watcher();
        self.next_generation();
        self.settings = Some(settings.clone());
        self.partial = false;
        self.partial_reason = None;
        self.cursor = None;
        if !settings.enabled {
            self.entries.clear();
            self.status = IndexStatus {
                phase: IndexPhase::Disabled,
                entries: 0,
                partial: false,
                stale: false,
                last_saved_unix: self.status.last_saved_unix,
                watcher: None,
            };
            let empty = Arc::from(Vec::<SearchFile>::new());
            self.publish(empty, self.generation);
            return;
        }
        self.status = IndexStatus {
            phase: IndexPhase::Building {
                entries: 0,
                truncated: false,
            },
            entries: 0,
            partial: false,
            stale: false,
            last_saved_unix: self.status.last_saved_unix,
            watcher: None,
        };
        if self.emit_status() {
            self.spawn_build(settings, self.generation);
        }
    }

    fn rebuild(&mut self) {
        let enabled = self
            .settings
            .as_ref()
            .is_some_and(|settings| settings.enabled);
        if !enabled {
            // Best effort status reply; a closed event channel stops the worker.
            let _ = self.emit_status();
            return;
        }
        self.stop_watcher();
        self.next_generation();
        self.partial = false;
        self.partial_reason = None;
        self.cursor = None;
        self.status.phase = IndexPhase::Building {
            entries: 0,
            truncated: false,
        };
        self.status.entries = 0;
        self.status.partial = false;
        self.status.stale = false;
        self.status.watcher = None;
        if self.emit_status()
            && let Some(settings) = self.settings.clone()
        {
            self.spawn_build(settings, self.generation);
        }
    }

    fn spawn_build(&mut self, settings: FileIndexSettings, generation: u64) {
        self.prune_builds();
        let request = BuildRequest {
            generation,
            settings,
            runtime: self.runtime.clone(),
            internal_tx: self.internal_tx.clone(),
            active_generation: Arc::clone(&self.active_generation),
            stop: Arc::clone(&self.stop),
        };
        let spawned = thread::Builder::new()
            .name(String::from("openotch-file-index-build"))
            .spawn(move || run_build(request));
        match spawned {
            Ok(handle) => self.builds.push(handle),
            Err(_) => {
                self.status.phase = IndexPhase::Error {
                    reason: String::from("The file index build could not start"),
                };
                self.status.stale = true;
                // Best effort error status; a closed event channel is shutdown.
                let _ = self.emit_status();
            }
        }
    }

    fn begin_rescan(&mut self) {
        let enabled = self
            .settings
            .as_ref()
            .is_some_and(|settings| settings.enabled);
        if !enabled {
            return;
        }
        self.stop_watcher();
        self.next_generation();
        self.cursor = None;
        if let Some(settings) = self.settings.clone() {
            self.spawn_build(settings, self.generation);
        }
    }

    fn handle_watch_loss(&mut self, overflow: bool) {
        if self.watcher.is_none() {
            return;
        }
        self.stop_watcher();
        self.status.stale = true;
        self.status.watcher = None;
        self.status.phase = IndexPhase::Degraded {
            reason: if overflow {
                String::from("File changes were missed; refreshing index")
            } else {
                String::from("Index is not updating")
            },
        };
        let snapshot = self.entries_snapshot();
        self.publish(snapshot, self.generation);
        self.begin_rescan();
    }

    fn finalize_build(&mut self, outcome: BuildOutcome) {
        let Some(settings) = self.settings.clone() else {
            return;
        };
        if !settings.enabled {
            return;
        }
        self.entries = map_from_entries(&outcome.entries);
        self.partial = outcome.partial;
        self.partial_reason = outcome.reason;
        self.cursor = outcome.cursor;
        let roots = settings.roots();
        let mut status = IndexStatus {
            phase: IndexPhase::Idle,
            entries: self.entries.len() as u32,
            partial: self.partial,
            stale: false,
            last_saved_unix: outcome.saved_unix.or(self.status.last_saved_unix),
            watcher: None,
        };
        let mut stale = false;
        if roots.is_empty() {
            self.watcher = None;
        } else {
            let internal = self.internal_tx.clone();
            let generation = self.generation;
            let sink: WatchSink = Arc::new(move |event| {
                // A stopped service ignores watcher events; a closed channel is
                // harmless backpressure during shutdown.
                let _ = internal.send(InternalMessage::Watch { generation, event });
            });
            match self
                .runtime
                .watcher
                .start(&roots, &settings.extra_exclusions, sink)
            {
                Ok(session) => {
                    self.watcher = Some(session);
                    status.watcher = Some(String::from(WATCHER_READ_DIRECTORY_CHANGES));
                }
                Err(_) => {
                    self.watcher = None;
                    stale = true;
                }
            }
        }
        status.stale = stale;
        status.phase = if outcome.save_error.is_some() {
            IndexPhase::Error {
                reason: String::from("Could not save the search index"),
            }
        } else if roots.is_empty() {
            IndexPhase::Degraded {
                reason: String::from("No folders are indexed"),
            }
        } else if outcome.roots_read == 0 && !outcome.used_journal && self.entries.is_empty() {
            IndexPhase::Error {
                reason: String::from("No indexed folders could be read"),
            }
        } else if stale {
            IndexPhase::Degraded {
                reason: String::from("Index is not updating"),
            }
        } else if self.partial {
            IndexPhase::Degraded {
                reason: self
                    .partial_reason
                    .clone()
                    .unwrap_or_else(|| String::from("The index is partial")),
            }
        } else {
            IndexPhase::Idle
        };
        self.status = status;
        let snapshot = self.entries_snapshot();
        self.publish(snapshot, self.generation);
    }

    fn save_current(&mut self) -> bool {
        let Some(settings) = self.settings.clone() else {
            return false;
        };
        let now = self.runtime.clock.now_unix_secs();
        // Live watcher updates make an older journal cursor unusable; the next
        // startup reconciles with a bounded crawl instead of replaying deltas.
        let meta = StoreMeta {
            saved_unix: now,
            cursor: None,
            roots_signature: settings.signature(),
            partial: self.partial,
        };
        let refs: Vec<&SearchFile> = self.entries.values().collect();
        match store::save_refs_to(&self.runtime.data_dir, refs.iter().copied(), &meta) {
            Ok(()) => {
                self.cursor = None;
                self.status.last_saved_unix = Some(now);
                true
            }
            Err(_) => false,
        }
    }

    fn process_batch(&mut self, messages: Vec<InternalMessage>) -> bool {
        let mut dirty_watch = false;
        let mut shutdown = false;
        for message in messages {
            match message {
                InternalMessage::Command(command) => match command {
                    FileIndexCommand::ApplySettings(settings) => self.apply_settings(settings),
                    FileIndexCommand::Rebuild => self.rebuild(),
                    FileIndexCommand::RefreshStatus => {
                        // Best effort reply; a closed event channel is shutdown.
                        let _ = self.emit_status();
                    }
                    FileIndexCommand::Shutdown => {
                        shutdown = true;
                        break;
                    }
                },
                InternalMessage::PublicClosed => {
                    shutdown = true;
                    break;
                }
                InternalMessage::BuildProgress {
                    generation,
                    entries,
                    truncated,
                } => {
                    if generation == self.generation
                        && self
                            .settings
                            .as_ref()
                            .is_some_and(|settings| settings.enabled)
                    {
                        self.status.phase = IndexPhase::Building { entries, truncated };
                        self.status.entries = entries;
                        if !self.emit_status() {
                            shutdown = true;
                            break;
                        }
                    }
                }
                InternalMessage::BuildFinished {
                    generation,
                    outcome,
                } => {
                    if generation == self.generation {
                        self.finalize_build(outcome);
                    }
                }
                InternalMessage::Watch { generation, event } => {
                    if generation != self.generation || self.watcher.is_none() {
                        continue;
                    }
                    match event {
                        WatchEvent::Overflow => self.handle_watch_loss(true),
                        WatchEvent::Failed { .. } => self.handle_watch_loss(false),
                        other => {
                            let Some(settings) = self.settings.clone() else {
                                continue;
                            };
                            let roots = settings.roots();
                            if let Some(filtered) =
                                filter_event(&other, &roots, &settings.extra_exclusions)
                                && apply_watch_event(&mut self.entries, &filtered)
                            {
                                dirty_watch = true;
                            }
                        }
                    }
                }
            }
            if self.events_closed {
                shutdown = true;
                break;
            }
        }
        if dirty_watch && !shutdown {
            self.status.entries = self.entries.len() as u32;
            self.status.watcher = self
                .watcher
                .as_ref()
                .map(|_| String::from(WATCHER_READ_DIRECTORY_CHANGES));
            if !self.save_current() {
                self.status.phase = IndexPhase::Error {
                    reason: String::from("Could not save the search index"),
                };
            }
            let snapshot = self.entries_snapshot();
            self.publish(snapshot, self.generation);
        }
        shutdown || self.events_closed
    }

    fn shutdown(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.next_generation();
        self.stop_watcher();
        for handle in self.builds.drain(..) {
            // Build threads observe the stop token and exit without publishing.
            let _ = handle.join();
        }
    }
}

fn run_build(request: BuildRequest) {
    let BuildRequest {
        generation,
        settings,
        runtime,
        internal_tx,
        active_generation,
        stop,
    } = request;
    let cancelled =
        || stop.load(Ordering::Acquire) || active_generation.load(Ordering::Acquire) != generation;
    let roots = settings.roots();
    let signature = settings.signature();
    let stored = match store::load_from(&runtime.data_dir) {
        Ok(Some(stored)) if stored.roots_signature == signature => Some(stored),
        Ok(Some(_)) => None,
        Ok(None) => None,
        Err(_) => None,
    };
    if let Some(stored) = &stored
        && let Some(cursor) = stored.cursor
        && let Some(root) = roots.first()
    {
        let planned = runtime.journal.probe(root).and_then(|probe| {
            let delta =
                runtime
                    .journal
                    .read_delta(root, cursor, &probe, MAX_JOURNAL_DELTA_EVENTS)?;
            plan_delta(cursor, &probe, delta)
        });
        if let Ok((next_cursor, events)) = planned {
            if cancelled() {
                return;
            }
            let mut map = map_from_entries(&stored.entries);
            for event in events {
                if let Some(filtered) = filter_event(&event, &roots, &settings.extra_exclusions) {
                    apply_watch_event(&mut map, &filtered);
                }
            }
            let entries: Vec<SearchFile> = map.into_values().collect();
            let now = runtime.clock.now_unix_secs();
            let meta = StoreMeta {
                saved_unix: now,
                cursor: Some(next_cursor),
                roots_signature: signature,
                partial: stored.partial,
            };
            let save_error = store::save_entries_to(&runtime.data_dir, &entries, &meta)
                .err()
                .map(|error| error.to_string());
            if cancelled() {
                return;
            }
            let saved_unix = save_error.is_none().then_some(now);
            // A closed event channel is shutdown; the worker drops the result.
            let _ = internal_tx.send(InternalMessage::BuildFinished {
                generation,
                outcome: BuildOutcome {
                    entries,
                    partial: stored.partial,
                    reason: None,
                    roots_read: u32::try_from(roots.len()).unwrap_or(u32::MAX),
                    saved_unix,
                    save_error,
                    used_journal: true,
                    cursor: Some(next_cursor),
                },
            });
            return;
        }
    }
    let checkpoint_dir = runtime.data_dir.clone();
    let checkpoint_tx = internal_tx.clone();
    let checkpoint_stop = Arc::clone(&stop);
    let checkpoint_active = Arc::clone(&active_generation);
    let mut on_checkpoint = |partial_entries: &[SearchFile]| {
        if checkpoint_stop.load(Ordering::Acquire)
            || checkpoint_active.load(Ordering::Acquire) != generation
        {
            return;
        }
        let meta = StoreMeta {
            saved_unix: runtime.clock.now_unix_secs(),
            cursor: None,
            roots_signature: signature,
            partial: true,
        };
        // Best-effort checkpoint; the final save reports any error.
        if store::save_entries_to(&checkpoint_dir, partial_entries, &meta).is_err() {
            return;
        }
        let count = u32::try_from(partial_entries.len()).unwrap_or(u32::MAX);
        // A closed channel is shutdown; the worker drops the result.
        let _ = checkpoint_tx.send(InternalMessage::BuildProgress {
            generation,
            entries: count,
            truncated: false,
        });
    };
    let walk = walk_roots_with_checkpoint(
        &roots,
        &settings.extra_exclusions,
        runtime.limits,
        runtime.reader.as_ref(),
        &cancelled,
        &mut on_checkpoint,
    );
    if walk.cancelled || cancelled() {
        return;
    }
    let mut entries = walk.entries;
    let mut partial = walk.partial;
    let mut reason = walk.reason;
    let roots_read = walk.roots_read;
    if roots_read == 0
        && entries.is_empty()
        && let Some(stored) = stored
    {
        entries = stored.entries;
        partial = true;
        reason = Some(String::from("Some folders could not be read"));
    }
    let now = runtime.clock.now_unix_secs();
    let meta = StoreMeta {
        saved_unix: now,
        cursor: None,
        roots_signature: signature,
        partial,
    };
    let save_error = store::save_entries_to(&runtime.data_dir, &entries, &meta)
        .err()
        .map(|error| error.to_string());
    if cancelled() {
        return;
    }
    let saved_unix = save_error.is_none().then_some(now);
    // A closed event channel is shutdown; the worker drops the result.
    let _ = internal_tx.send(InternalMessage::BuildFinished {
        generation,
        outcome: BuildOutcome {
            entries,
            partial,
            reason,
            roots_read,
            saved_unix,
            save_error,
            used_journal: false,
            cursor: None,
        },
    });
}

fn path_key(path: &str) -> String {
    path.replace('/', "\\").to_lowercase()
}

fn map_from_entries(entries: &[SearchFile]) -> BTreeMap<String, SearchFile> {
    let mut map = BTreeMap::new();
    for entry in entries {
        map.insert(path_key(&entry.path), entry.clone());
    }
    map
}

fn valid_index_path(text: &str) -> bool {
    !text.is_empty()
        && !text.chars().any(char::is_control)
        && text.chars().count() <= MAX_INDEX_PATH_CHARS
}

fn leaf_name(text: &str, fallback: &str) -> String {
    let trimmed = text.trim_end_matches(['\\', '/']);
    let leaf = trimmed.rsplit(['\\', '/']).next().unwrap_or("");
    if leaf.is_empty()
        || leaf.chars().any(char::is_control)
        || leaf.chars().count() > MAX_INDEX_NAME_CHARS
    {
        fallback.to_owned()
    } else {
        leaf.to_owned()
    }
}

fn entry_from_path(path: &Path, is_dir: bool) -> Option<SearchFile> {
    let text = path.to_str()?;
    if !valid_index_path(text) {
        return None;
    }
    let raw_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    let name = leaf_name(raw_name, "");
    if name.is_empty() {
        return None;
    }
    Some(SearchFile::new(name, text.to_owned(), is_dir))
}

fn upsert_entry(map: &mut BTreeMap<String, SearchFile>, path: &Path, is_dir: bool) -> bool {
    let Some(entry) = entry_from_path(path, is_dir) else {
        return false;
    };
    let key = path_key(&entry.path);
    if map.get(&key) == Some(&entry) {
        return false;
    }
    map.insert(key, entry);
    true
}

fn apply_watch_event(map: &mut BTreeMap<String, SearchFile>, event: &WatchEvent) -> bool {
    match event {
        WatchEvent::Created { path, is_dir } | WatchEvent::Modified { path, is_dir } => {
            upsert_entry(map, path, *is_dir)
        }
        WatchEvent::Deleted { path } => {
            let Some(text) = path.to_str() else {
                return false;
            };
            let key = path_key(text);
            let mut changed = map.remove(&key).is_some();
            let prefix = format!("{}\\", key.trim_end_matches('\\'));
            let descendants: Vec<String> = map
                .keys()
                .filter(|candidate| candidate.starts_with(&prefix))
                .cloned()
                .collect();
            for descendant in descendants {
                map.remove(&descendant);
                changed = true;
            }
            changed
        }
        WatchEvent::Renamed { from, to, is_dir } => {
            let Some(from_text) = from.to_str() else {
                return false;
            };
            let Some(to_text) = to.to_str() else {
                return false;
            };
            if !valid_index_path(to_text) {
                return false;
            }
            let from_key = path_key(from_text);
            let to_key = path_key(to_text);
            let existing = map.remove(&from_key);
            let mut changed = existing.is_some();
            let was_dir = existing.as_ref().is_some_and(|entry| entry.is_dir) || *is_dir;
            if let Some(existing_entry) = &existing
                && was_dir
            {
                let old_dir_path = existing_entry.path.clone();
                let lower_old_dir = old_dir_path.to_lowercase();
                let old_prefix = format!("{}\\", lower_old_dir.trim_end_matches('\\'));
                let moved: Vec<(String, SearchFile)> = map
                    .iter()
                    .filter(|(key, _)| key.starts_with(&old_prefix))
                    .map(|(key, entry)| (key.clone(), entry.clone()))
                    .collect();
                for (old_key, entry) in moved {
                    map.remove(&old_key);
                    let rest = entry
                        .path
                        .strip_prefix(&old_dir_path)
                        .map_or_else(String::new, |suffix| suffix.to_owned());
                    let new_path = format!("{}{}", to_text.trim_end_matches('\\'), rest);
                    let new_entry = SearchFile::new(entry.name.clone(), new_path, entry.is_dir);
                    let new_key = path_key(&new_entry.path);
                    map.insert(new_key, new_entry);
                    changed = true;
                }
            }
            if let Some(entry) = existing {
                let name = leaf_name(to_text, &entry.name);
                map.insert(to_key, SearchFile::new(name, to_text.to_owned(), was_dir));
                changed = true;
            } else if upsert_entry(map, to, was_dir) {
                changed = true;
            }
            changed
        }
        WatchEvent::Overflow | WatchEvent::Failed { .. } => false,
    }
}

fn default_user_folders() -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        windows_known_folders()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

#[cfg(windows)]
fn windows_known_folders() -> Vec<PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{
        FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music,
        FOLDERID_Pictures, FOLDERID_Videos, KF_FLAG_DEFAULT, SHGetKnownFolderPath,
    };

    let ids = [
        &FOLDERID_Desktop,
        &FOLDERID_Documents,
        &FOLDERID_Downloads,
        &FOLDERID_Pictures,
        &FOLDERID_Music,
        &FOLDERID_Videos,
    ];
    let mut folders = Vec::new();
    for id in ids {
        // SAFETY: id is a valid known-folder GUID; a returned buffer is freed
        // with CoTaskMemFree exactly once after copying its string.
        let raw = unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) };
        let Ok(raw) = raw else {
            continue;
        };
        // SAFETY: SHGetKnownFolderPath succeeded, so `raw` is a valid
        // NUL-terminated UTF-16 string allocated by the shell.
        let text = unsafe { raw.to_string() }.ok();
        // SAFETY: `raw` came from SHGetKnownFolderPath and is freed exactly
        // once here, after the copied string no longer needs it.
        unsafe {
            CoTaskMemFree(Some(raw.0 as *const std::ffi::c_void));
        }
        if let Some(text) = text
            && let Some(root) = super::walk::normalize_absolute_root(Path::new(&text))
        {
            folders.push(root);
        }
    }
    folders
}

#[cfg(test)]
#[path = "index_tests.rs"]
mod tests;
