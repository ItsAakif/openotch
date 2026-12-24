use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use super::*;
use crate::search::index::store::{SEARCH_INDEX_FILE_NAME, StoredIndex, load_from, save_to};
use crate::search::index::usn::{FakeJournal, JournalDelta, JournalProbe, UsnError};
use crate::search::index::walk::{CrawlLimits, DirEntryInfo, ReadDirError};
use crate::search::index::watch::FakeWatcher;

fn temp_dir(label: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "openotch-index-service-{}-{label}-{n}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn clean(dir: &Path) {
    let _ = fs::remove_dir_all(dir);
}

struct FakeClock(u64);

impl IndexClock for FakeClock {
    fn now_unix_secs(&self) -> u64 {
        self.0
    }
}

#[derive(Clone, Default)]
struct FakeReader {
    dirs: Arc<Mutex<BTreeMap<String, Vec<DirEntryInfo>>>>,
    calls: Arc<AtomicUsize>,
}

impl FakeReader {
    fn new() -> Self {
        Self::default()
    }

    fn set(&self, dir: &Path, entries: Vec<DirEntryInfo>) {
        self.dirs
            .lock()
            .expect("fake dirs lock")
            .insert(dir_key(dir), entries);
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl DirectoryReader for FakeReader {
    fn read_dir(&self, dir: &Path) -> Result<Vec<DirEntryInfo>, ReadDirError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.dirs
            .lock()
            .expect("fake dirs lock")
            .get(&dir_key(dir))
            .cloned()
            .ok_or(ReadDirError::Unreadable)
    }
}

fn dir_key(dir: &Path) -> String {
    dir.to_string_lossy().replace('/', "\\").to_lowercase()
}

fn info(name: &str, is_dir: bool) -> DirEntryInfo {
    DirEntryInfo {
        name: name.to_owned(),
        is_dir,
        is_reparse: false,
    }
}

fn runtime(
    data_dir: &Path,
    reader: Arc<FakeReader>,
    watcher: &FakeWatcher,
    journal: &FakeJournal,
) -> FileIndexRuntime {
    FileIndexRuntime {
        data_dir: data_dir.to_path_buf(),
        limits: CrawlLimits::default(),
        reader,
        watcher: Arc::new(watcher.clone()),
        journal: Arc::new(journal.clone()),
        clock: Arc::new(FakeClock(1_796_550_060)),
        include_default_user_folders: false,
    }
}

struct Running {
    tx: Sender<FileIndexCommand>,
    rx: Receiver<FileIndexEvent>,
    handle: JoinHandle<()>,
}

impl Running {
    fn start(runtime: FileIndexRuntime) -> Self {
        let (tx, rx, handle) =
            FileIndexService::start_with_handle(runtime).expect("start index service");
        Self { tx, rx, handle }
    }

    fn next_snapshot(&self) -> Arc<FileIndexSnapshot> {
        loop {
            match self
                .rx
                .recv_timeout(Duration::from_secs(5))
                .expect("index event within timeout")
            {
                FileIndexEvent::Snapshot(snapshot) => return snapshot,
                FileIndexEvent::Status(_) => {}
            }
        }
    }

    fn next_status(&self) -> IndexStatus {
        loop {
            match self
                .rx
                .recv_timeout(Duration::from_secs(5))
                .expect("index status within timeout")
            {
                FileIndexEvent::Status(status) => return status,
                FileIndexEvent::Snapshot(_) => {}
            }
        }
    }

    fn shutdown(self) {
        let _ = self.tx.send(FileIndexCommand::Shutdown);
        drop(self.tx);
        self.handle.join().expect("index service joins cleanly");
    }
}

fn enabled(roots: Vec<PathBuf>) -> FileIndexSettings {
    FileIndexSettings {
        enabled: true,
        user_folders: roots,
        drive_roots: Vec::new(),
        extra_exclusions: Vec::new(),
    }
}

#[test]
fn enabled_service_crawls_temp_tree_persists_and_stops_watcher() {
    let root = temp_dir("tree-root");
    let data = temp_dir("tree-data");
    fs::create_dir_all(root.join("sub")).expect("create tree");
    fs::write(root.join("a.txt"), b"a").expect("write");
    fs::write(root.join("sub").join("b.md"), b"b").expect("write");
    let watcher = FakeWatcher::new();
    let journal = FakeJournal::new();
    let runtime = FileIndexRuntime {
        data_dir: data.clone(),
        limits: CrawlLimits::default(),
        reader: Arc::new(super::super::walk::StdDirectoryReader),
        watcher: Arc::new(watcher.clone()),
        journal: Arc::new(journal.clone()),
        clock: Arc::new(FakeClock(1_796_550_060)),
        include_default_user_folders: false,
    };
    let running = Running::start(runtime);
    running
        .tx
        .send(FileIndexCommand::ApplySettings(enabled(vec![root.clone()])))
        .expect("apply settings");
    let snapshot = running.next_snapshot();
    assert_eq!(snapshot.entries.len(), 3);
    assert!(snapshot.entries.iter().any(|entry| entry.name == "a.txt"));
    assert!(snapshot.entries.iter().any(|entry| entry.name == "b.md"));
    assert!(
        snapshot
            .entries
            .iter()
            .any(|entry| entry.name == "sub" && entry.is_dir)
    );
    assert_eq!(snapshot.status.phase, IndexPhase::Idle);
    assert_eq!(snapshot.status.entries, 3);
    assert!(!snapshot.status.partial);
    assert_eq!(
        snapshot.status.watcher.as_deref(),
        Some(WATCHER_READ_DIRECTORY_CHANGES)
    );
    assert_eq!(snapshot.status.last_saved_unix, Some(1_796_550_060));
    assert!(watcher.is_active());
    assert_eq!(watcher.roots(), vec![root.clone()]);
    let stored = load_from(&data)
        .expect("load stored")
        .expect("stored index exists");
    assert_eq!(stored.entries.len(), 3);
    assert_eq!(
        stored.roots_signature,
        enabled(vec![root.clone()]).signature()
    );
    assert_eq!(stored.saved_unix, 1_796_550_060);
    assert!(data.join(SEARCH_INDEX_FILE_NAME).is_file());
    running.shutdown();
    assert!(!watcher.is_active());
    assert!(watcher.stops() >= 1);
    clean(&root);
    clean(&data);
}

#[test]
fn disabled_settings_clear_entries_and_publish_empty_snapshot() {
    let data = temp_dir("disabled");
    let reader = Arc::new(FakeReader::new());
    let watcher = FakeWatcher::new();
    let journal = FakeJournal::new();
    let running = Running::start(runtime(&data, reader, &watcher, &journal));
    running
        .tx
        .send(FileIndexCommand::ApplySettings(FileIndexSettings {
            enabled: false,
            user_folders: vec![PathBuf::from(r"C:\Openotch\Documents")],
            drive_roots: Vec::new(),
            extra_exclusions: Vec::new(),
        }))
        .expect("disable");
    let snapshot = running.next_snapshot();
    assert!(snapshot.entries.is_empty());
    assert_eq!(snapshot.status.phase, IndexPhase::Disabled);
    assert_eq!(snapshot.status.entries, 0);
    assert!(snapshot.status.watcher.is_none());
    assert!(!watcher.is_active());
    running.shutdown();
    clean(&data);
}

#[test]
fn watcher_events_create_rename_delete_update_entries_and_persist() {
    let data = temp_dir("watch");
    let root = PathBuf::from(r"C:\Openotch");
    let reader = Arc::new(FakeReader::new());
    reader.set(
        &root,
        vec![
            info("old.txt", false),
            info("keep.txt", false),
            info("docs", true),
        ],
    );
    reader.set(&root.join("docs"), vec![info("plan.md", false)]);
    let watcher = FakeWatcher::new();
    let journal = FakeJournal::new();
    let running = Running::start(runtime(&data, reader, &watcher, &journal));
    running
        .tx
        .send(FileIndexCommand::ApplySettings(enabled(vec![root.clone()])))
        .expect("apply");
    let first = running.next_snapshot();
    assert_eq!(first.entries.len(), 4, "old, keep, docs, docs/plan.md");

    assert!(watcher.emit(WatchEvent::Created {
        path: root.join("new.exe"),
        is_dir: false,
    }));
    let created = running.next_snapshot();
    assert_eq!(created.entries.len(), 5);
    assert!(created.entries.iter().any(|entry| entry.name == "new.exe"));

    assert!(watcher.emit(WatchEvent::Renamed {
        from: root.join("old.txt"),
        to: root.join("renamed.txt"),
        is_dir: false,
    }));
    let renamed = running.next_snapshot();
    assert!(!renamed.entries.iter().any(|entry| entry.name == "old.txt"));
    assert!(
        renamed
            .entries
            .iter()
            .any(|entry| entry.name == "renamed.txt")
    );

    assert!(watcher.emit(WatchEvent::Deleted {
        path: root.join("keep.txt"),
    }));
    let deleted = running.next_snapshot();
    assert!(!deleted.entries.iter().any(|entry| entry.name == "keep.txt"));
    assert_eq!(deleted.entries.len(), 4);

    // Excluded paths are ignored even when a fake watcher emits them.
    assert!(watcher.emit(WatchEvent::Created {
        path: root.join("AppData").join("secret.txt"),
        is_dir: false,
    }));
    assert!(watcher.emit(WatchEvent::Created {
        path: root.join("docs").join("fresh.md"),
        is_dir: false,
    }));
    let final_snapshot = running.next_snapshot();
    assert!(
        final_snapshot
            .entries
            .iter()
            .any(|entry| entry.name == "fresh.md")
    );
    assert!(
        !final_snapshot
            .entries
            .iter()
            .any(|entry| entry.path.contains("AppData"))
    );
    let stored = load_from(&data)
        .expect("load")
        .expect("persisted watcher update");
    assert!(
        stored
            .entries
            .iter()
            .any(|entry| entry.name == "renamed.txt")
    );
    assert!(stored.entries.iter().any(|entry| entry.name == "fresh.md"));
    running.shutdown();
    clean(&data);
}

#[test]
fn overflow_marks_stale_then_rescans_bounded() {
    let data = temp_dir("overflow");
    let root = PathBuf::from(r"C:\Openotch");
    let reader = Arc::new(FakeReader::new());
    reader.set(&root, vec![info("a.txt", false)]);
    let watcher = FakeWatcher::new();
    let journal = FakeJournal::new();
    let running = Running::start(runtime(&data, reader.clone(), &watcher, &journal));
    running
        .tx
        .send(FileIndexCommand::ApplySettings(enabled(vec![root.clone()])))
        .expect("apply");
    let initial = running.next_snapshot();
    assert_eq!(initial.entries.len(), 1);
    assert_eq!(watcher.starts(), 1);

    reader.set(&root, vec![info("a.txt", false), info("b.txt", false)]);
    assert!(watcher.emit(WatchEvent::Overflow));
    let stale = running.next_snapshot();
    assert!(stale.status.stale);
    assert!(matches!(stale.status.phase, IndexPhase::Degraded { .. }));
    assert_eq!(stale.entries.len(), 1, "stale snapshot keeps prior entries");
    let recovered = running.next_snapshot();
    assert_eq!(recovered.entries.len(), 2);
    assert!(!recovered.status.stale);
    assert_eq!(recovered.status.phase, IndexPhase::Idle);
    assert_eq!(watcher.starts(), 2);
    running.shutdown();
    clean(&data);
}

#[test]
fn watcher_start_failure_reports_stale_and_not_updating() {
    let data = temp_dir("watch-fail");
    let root = PathBuf::from(r"C:\Openotch");
    let reader = Arc::new(FakeReader::new());
    reader.set(&root, vec![info("a.txt", false)]);
    let watcher = FakeWatcher::new();
    watcher.set_start_error(Some(String::from("access denied")));
    let journal = FakeJournal::new();
    let running = Running::start(runtime(&data, reader, &watcher, &journal));
    running
        .tx
        .send(FileIndexCommand::ApplySettings(enabled(vec![root])))
        .expect("apply");
    let snapshot = running.next_snapshot();
    assert!(snapshot.status.stale);
    assert_eq!(snapshot.status.watcher, None);
    assert_eq!(
        snapshot.status.phase,
        IndexPhase::Degraded {
            reason: String::from("Index is not updating")
        }
    );
    running.shutdown();
    clean(&data);
}

fn persisted_with_cursor(data: &Path, settings: &FileIndexSettings) {
    let stored = StoredIndex {
        entries: vec![
            SearchFile::new("old.txt", r"C:\Openotch\old.txt", false),
            SearchFile::new("renamed-old.txt", r"C:\Openotch\renamed-old.txt", false),
        ],
        saved_unix: 400,
        cursor: Some(JournalCursor {
            journal_id: 7,
            next_usn: 100,
        }),
        roots_signature: settings.signature(),
        partial: false,
    };
    save_to(data, &stored).expect("save persisted index");
}

#[test]
fn journal_delta_updates_persisted_entries_without_crawling() {
    let data = temp_dir("journal-ok");
    let root = PathBuf::from(r"C:\Openotch");
    let settings = enabled(vec![root.clone()]);
    persisted_with_cursor(&data, &settings);
    let reader = Arc::new(FakeReader::new());
    let watcher = FakeWatcher::new();
    let probe = JournalProbe {
        journal_id: 7,
        first_usn: 50,
        next_usn: 300,
        lowest_valid_usn: 50,
    };
    let delta = JournalDelta {
        events: vec![
            WatchEvent::Created {
                path: root.join("new.txt"),
                is_dir: false,
            },
            WatchEvent::Deleted {
                path: root.join("old.txt"),
            },
            WatchEvent::Renamed {
                from: root.join("renamed-old.txt"),
                to: root.join("renamed-new.txt"),
                is_dir: false,
            },
        ],
        next_usn: 200,
    };
    let journal = FakeJournal::with_results(Ok(probe), Ok(delta));
    let running = Running::start(runtime(&data, reader.clone(), &watcher, &journal));
    running
        .tx
        .send(FileIndexCommand::ApplySettings(settings.clone()))
        .expect("apply");
    let snapshot = running.next_snapshot();
    let names: Vec<&str> = snapshot
        .entries
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(names, vec!["new.txt", "renamed-new.txt"]);
    assert_eq!(snapshot.status.phase, IndexPhase::Idle);
    assert_eq!(reader.calls(), 0, "journal delta avoids a full crawl");
    assert_eq!(journal.calls(), (1, 1));
    let stored = load_from(&data).expect("load").expect("stored");
    assert_eq!(
        stored.cursor,
        Some(JournalCursor {
            journal_id: 7,
            next_usn: 200
        })
    );
    running.shutdown();
    clean(&data);
}

#[test]
fn journal_deny_wrap_and_changed_id_fall_back_to_crawl() {
    for (label, probe_result, delta_result) in [
        (
            "denied",
            Err(UsnError::Denied(String::from("access denied"))),
            Ok(JournalDelta::default()),
        ),
        (
            "wrapped",
            Ok(JournalProbe {
                journal_id: 7,
                first_usn: 150,
                next_usn: 300,
                lowest_valid_usn: 150,
            }),
            Ok(JournalDelta::default()),
        ),
        (
            "changed",
            Ok(JournalProbe {
                journal_id: 9,
                first_usn: 50,
                next_usn: 300,
                lowest_valid_usn: 50,
            }),
            Ok(JournalDelta::default()),
        ),
    ] {
        let data = temp_dir(label);
        let root = PathBuf::from(r"C:\Openotch");
        let settings = enabled(vec![root.clone()]);
        persisted_with_cursor(&data, &settings);
        let reader = Arc::new(FakeReader::new());
        reader.set(&root, vec![info("rescanned.txt", false)]);
        let watcher = FakeWatcher::new();
        let journal = FakeJournal::with_results(probe_result, delta_result);
        let running = Running::start(runtime(&data, reader.clone(), &watcher, &journal));
        running
            .tx
            .send(FileIndexCommand::ApplySettings(settings))
            .expect("apply");
        let snapshot = running.next_snapshot();
        assert_eq!(snapshot.entries.len(), 1, "{label}");
        assert_eq!(snapshot.entries[0].name, "rescanned.txt", "{label}");
        assert!(reader.calls() >= 1, "{label} falls back to a bounded crawl");
        assert_eq!(
            snapshot.status.watcher.as_deref(),
            Some(WATCHER_READ_DIRECTORY_CHANGES),
            "{label}"
        );
        let stored = load_from(&data).expect("load").expect("stored");
        assert_eq!(stored.cursor, None, "{label} clears unusable cursor");
        running.shutdown();
        clean(&data);
    }
}

struct BlockingReader {
    root_a: PathBuf,
    root_b: PathBuf,
    entered: Mutex<bool>,
    entered_cv: Condvar,
    release: Mutex<bool>,
    release_cv: Condvar,
}

impl BlockingReader {
    fn new(root_a: &Path, root_b: &Path) -> Self {
        Self {
            root_a: root_a.to_path_buf(),
            root_b: root_b.to_path_buf(),
            entered: Mutex::new(false),
            entered_cv: Condvar::new(),
            release: Mutex::new(false),
            release_cv: Condvar::new(),
        }
    }

    fn wait_entered(&self) {
        let mut entered = self.entered.lock().expect("entered lock");
        while !*entered {
            entered = self.entered_cv.wait(entered).expect("entered wait");
        }
    }

    fn release(&self) {
        let mut release = self.release.lock().expect("release lock");
        *release = true;
        self.release_cv.notify_all();
    }
}

impl DirectoryReader for BlockingReader {
    fn read_dir(&self, dir: &Path) -> Result<Vec<DirEntryInfo>, ReadDirError> {
        if dir == self.root_a {
            {
                let mut entered = self.entered.lock().expect("entered lock");
                *entered = true;
                self.entered_cv.notify_all();
            }
            let mut release = self.release.lock().expect("release lock");
            while !*release {
                release = self.release_cv.wait(release).expect("release wait");
            }
            return Ok(vec![info("old.txt", false)]);
        }
        if dir == self.root_b {
            return Ok(vec![info("new.txt", false)]);
        }
        Err(ReadDirError::Unreadable)
    }
}

#[test]
fn generation_change_cancels_old_build_and_ignores_late_result() {
    let data = temp_dir("generation");
    let root_a = PathBuf::from(r"C:\Openotch\Old");
    let root_b = PathBuf::from(r"C:\Openotch\New");
    let reader = Arc::new(BlockingReader::new(&root_a, &root_b));
    let reader_handle = Arc::clone(&reader);
    let watcher = FakeWatcher::new();
    let journal = FakeJournal::new();
    let runtime = FileIndexRuntime {
        data_dir: data.clone(),
        limits: CrawlLimits::default(),
        reader,
        watcher: Arc::new(watcher.clone()),
        journal: Arc::new(journal),
        clock: Arc::new(FakeClock(1_796_550_060)),
        include_default_user_folders: false,
    };
    let running = Running::start(runtime);
    running
        .tx
        .send(FileIndexCommand::ApplySettings(enabled(vec![root_a])))
        .expect("first settings");
    reader_handle.wait_entered();
    running
        .tx
        .send(FileIndexCommand::ApplySettings(enabled(vec![root_b])))
        .expect("second settings");
    let fresh = running.next_snapshot();
    assert_eq!(fresh.entries.len(), 1);
    assert_eq!(fresh.entries[0].name, "new.txt");
    reader_handle.release();
    running
        .tx
        .send(FileIndexCommand::RefreshStatus)
        .expect("refresh status");
    let mut saw_snapshot_after_release = false;
    loop {
        match running
            .rx
            .recv_timeout(Duration::from_secs(5))
            .expect("status after release")
        {
            FileIndexEvent::Status(status) => {
                assert_eq!(status.phase, IndexPhase::Idle);
                break;
            }
            FileIndexEvent::Snapshot(snapshot) => {
                assert!(
                    !snapshot.entries.iter().any(|entry| entry.name == "old.txt"),
                    "cancelled generation never publishes"
                );
                saw_snapshot_after_release = true;
            }
        }
    }
    assert!(
        !saw_snapshot_after_release,
        "old generation emits no snapshot after cancellation"
    );
    let stored = load_from(&data).expect("load").expect("stored");
    assert_eq!(stored.entries.len(), 1);
    assert_eq!(stored.entries[0].name, "new.txt");
    running.shutdown();
    clean(&data);
}

#[test]
fn channel_drop_shuts_the_service_down_cleanly() {
    let data = temp_dir("drop");
    let watcher = FakeWatcher::new();
    let runtime = runtime(
        &data,
        Arc::new(FakeReader::new()),
        &watcher,
        &FakeJournal::new(),
    );
    let (tx, rx, handle) = FileIndexService::start_with_handle(runtime).expect("start");
    drop(rx);
    drop(tx);
    handle
        .join()
        .expect("worker exits when the command channel closes");
    clean(&data);
}

#[test]
fn rebuild_and_refresh_status_emit_expected_events() {
    let data = temp_dir("rebuild");
    let root = PathBuf::from(r"C:\Openotch");
    let reader = Arc::new(FakeReader::new());
    reader.set(&root, vec![info("one.txt", false)]);
    let watcher = FakeWatcher::new();
    let journal = FakeJournal::new();
    let running = Running::start(runtime(&data, reader.clone(), &watcher, &journal));
    running
        .tx
        .send(FileIndexCommand::ApplySettings(enabled(vec![root.clone()])))
        .expect("apply");
    let first = running.next_snapshot();
    assert_eq!(first.generation, 1);
    running.tx.send(FileIndexCommand::Rebuild).expect("rebuild");
    let building = running.next_status();
    assert!(matches!(building.phase, IndexPhase::Building { .. }));
    let rebuilt = running.next_snapshot();
    assert_eq!(rebuilt.generation, 2);
    assert_eq!(rebuilt.entries.len(), 1);
    running
        .tx
        .send(FileIndexCommand::RefreshStatus)
        .expect("refresh");
    let status = running.next_status();
    assert_eq!(status.phase, IndexPhase::Idle);
    assert_eq!(status.entries, 1);
    running.shutdown();
    clean(&data);
}

#[test]
fn crawl_budget_limit_surfaces_partial_status() {
    let data = temp_dir("partial");
    let root = PathBuf::from(r"C:\Openotch");
    let reader = Arc::new(FakeReader::new());
    reader.set(
        &root,
        vec![
            info("a.txt", false),
            info("b.txt", false),
            info("c.txt", false),
        ],
    );
    let watcher = FakeWatcher::new();
    let journal = FakeJournal::new();
    let runtime = FileIndexRuntime {
        data_dir: data.clone(),
        limits: CrawlLimits {
            max_entries: 1,
            ..CrawlLimits::default()
        },
        reader,
        watcher: Arc::new(watcher.clone()),
        journal: Arc::new(journal),
        clock: Arc::new(FakeClock(1_796_550_060)),
        include_default_user_folders: false,
    };
    let running = Running::start(runtime);
    running
        .tx
        .send(FileIndexCommand::ApplySettings(enabled(vec![root])))
        .expect("apply");
    let snapshot = running.next_snapshot();
    assert_eq!(snapshot.entries.len(), 1);
    assert!(snapshot.status.partial);
    assert!(matches!(
        &snapshot.status.phase,
        IndexPhase::Degraded { reason } if reason.contains("1 item limit")
    ));
    running.shutdown();
    clean(&data);
}
#[test]
fn watch_burst_coalescing_decision_is_bounded() {
    let ordinary = |path: &str| InternalMessage::Watch {
        generation: 1,
        event: WatchEvent::Created {
            path: PathBuf::from(path),
            is_dir: false,
        },
    };
    assert!(watch_burst_needs_coalescing(&[ordinary(r"C:\Openotch\a")]));
    assert!(watch_burst_needs_coalescing(&[
        ordinary(r"C:\Openotch\a"),
        ordinary(r"C:\Openotch\b")
    ]));
    assert!(!watch_burst_needs_coalescing(&[]));
    assert!(!watch_burst_needs_coalescing(&[InternalMessage::Watch {
        generation: 1,
        event: WatchEvent::Overflow,
    }]));
    assert!(!watch_burst_needs_coalescing(&[InternalMessage::Watch {
        generation: 1,
        event: WatchEvent::Failed {
            reason: String::from("lost")
        },
    }]));
    assert!(!watch_burst_needs_coalescing(&[
        ordinary(r"C:\Openotch\a"),
        InternalMessage::Command(FileIndexCommand::Shutdown),
    ]));
    assert!(should_keep_draining_watch_burst(
        Duration::ZERO,
        Duration::ZERO
    ));
    assert!(should_keep_draining_watch_burst(
        WATCH_COALESCE_MAX - Duration::from_millis(1),
        WATCH_COALESCE_QUIET - Duration::from_millis(1)
    ));
    assert!(!should_keep_draining_watch_burst(
        WATCH_COALESCE_MAX,
        Duration::ZERO
    ));
    assert!(!should_keep_draining_watch_burst(
        Duration::ZERO,
        WATCH_COALESCE_QUIET
    ));
}

#[test]
fn watch_burst_yields_one_snapshot_and_shares_unchanged_entry_handles() {
    let data = temp_dir("coalesce");
    let root = PathBuf::from(r"C:\Openotch");
    let reader = Arc::new(FakeReader::new());
    reader.set(&root, vec![info("a.txt", false), info("b.txt", false)]);
    let watcher = FakeWatcher::new();
    let journal = FakeJournal::new();
    let running = Running::start(runtime(&data, reader, &watcher, &journal));
    running
        .tx
        .send(FileIndexCommand::ApplySettings(enabled(vec![root.clone()])))
        .expect("apply");
    let first = running.next_snapshot();
    assert_eq!(first.entries.len(), 2);
    let a_before = first
        .entries
        .iter()
        .find(|entry| entry.name == "a.txt")
        .expect("a before");
    let b_before = first
        .entries
        .iter()
        .find(|entry| entry.name == "b.txt")
        .expect("b before");

    // A rapid burst inside one quiet window produces one republish.
    assert!(watcher.emit(WatchEvent::Created {
        path: root.join("c.txt"),
        is_dir: false,
    }));
    assert!(watcher.emit(WatchEvent::Modified {
        path: root.join("a.txt"),
        is_dir: false,
    }));
    assert!(watcher.emit(WatchEvent::Created {
        path: root.join("d.txt"),
        is_dir: false,
    }));
    let second = running.next_snapshot();
    assert_eq!(second.entries.len(), 4);
    assert_eq!(second.generation, first.generation);
    let a_after = second
        .entries
        .iter()
        .find(|entry| entry.name == "a.txt")
        .expect("a after");
    let b_after = second
        .entries
        .iter()
        .find(|entry| entry.name == "b.txt")
        .expect("b after");
    assert!(
        a_before.ptr_eq(a_after),
        "modified-but-identical entry keeps its shared record"
    );
    assert!(
        b_before.ptr_eq(b_after),
        "untouched entry shares its record across snapshots"
    );
    match running
        .rx
        .recv_timeout(Duration::from_millis(450))
        .expect_err("burst emits exactly one snapshot")
    {
        std::sync::mpsc::RecvTimeoutError::Timeout => {}
        other => panic!("unexpected receive result: {other:?}"),
    }
    let stored = load_from(&data)
        .expect("load")
        .expect("persisted burst update");
    assert_eq!(stored.entries.len(), 4, "one save per burst");
    running.shutdown();
    clean(&data);
}

#[test]
fn persisted_build_recovers_entries_when_roots_are_unreadable() {
    let data = temp_dir("recover");
    let root = PathBuf::from(r"C:\Openotch");
    let settings = enabled(vec![root.clone()]);
    let reader = Arc::new(FakeReader::new());
    reader.set(&root, vec![info("kept.txt", false)]);
    let watcher = FakeWatcher::new();
    let journal = FakeJournal::new();
    let first = Running::start(runtime(&data, reader, &watcher, &journal));
    first
        .tx
        .send(FileIndexCommand::ApplySettings(settings.clone()))
        .expect("apply");
    let built = first.next_snapshot();
    assert_eq!(built.entries.len(), 1);
    assert_eq!(built.entries[0].name, "kept.txt");
    assert!(!built.status.partial);
    first.shutdown();

    let unreadable = Arc::new(FakeReader::new());
    let second = Running::start(runtime(&data, unreadable, &watcher, &journal));
    second
        .tx
        .send(FileIndexCommand::ApplySettings(settings))
        .expect("apply");
    let recovered = second.next_snapshot();
    assert_eq!(recovered.entries.len(), 1);
    assert_eq!(recovered.entries[0].name, "kept.txt");
    assert!(
        recovered.status.partial,
        "recovered index is marked partial"
    );
    second.shutdown();
    clean(&data);
}
