use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use super::*;
use crate::search::bookmarks::{BookmarkReadResult, MAX_BOOKMARKS};
use crate::search::settings::{MIN_FILE_LIMIT, SearchSettings};
use crate::search::types::{
    ActionTarget, AppId, CatalogLauncher, IndexPhase, IndexStatus, QueryId, RecentFile, Revision,
    SearchBookmark, SearchFile, SearchQuery, SearchScope, SectionKind, SettingsEntry,
};
use crate::search::usage::USAGE_FILE_NAME;

fn temp_dir(label: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "openotch-search-service-{}-{label}-{n}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn clean(dir: &Path) {
    let _ = fs::remove_dir_all(dir);
}

struct FakeClock {
    now: Arc<AtomicU64>,
}

impl SearchClock for FakeClock {
    fn now_unix_secs(&self) -> u64 {
        self.now.load(Ordering::SeqCst)
    }
}

struct FakeBookmarks {
    reads: Arc<AtomicUsize>,
    results: Mutex<VecDeque<BookmarkReadResult>>,
}

impl FakeBookmarks {
    fn new(results: Vec<BookmarkReadResult>) -> Self {
        Self {
            reads: Arc::new(AtomicUsize::new(0)),
            results: Mutex::new(results.into()),
        }
    }

    fn reads(&self) -> Arc<AtomicUsize> {
        Arc::clone(&self.reads)
    }
}

impl BookmarkSource for FakeBookmarks {
    fn read_bookmarks(&mut self) -> BookmarkReadResult {
        self.reads.fetch_add(1, Ordering::SeqCst);
        self.results
            .lock()
            .expect("fake bookmark results lock")
            .pop_front()
            .unwrap_or_default()
    }
}

fn config(dir: &Path) -> SearchServiceConfig {
    SearchServiceConfig {
        data_dir: dir.to_path_buf(),
        bookmark_roots: BookmarkRoots::default(),
    }
}

fn spawn_worker(
    dir: &Path,
    now: Arc<AtomicU64>,
    bookmarks: FakeBookmarks,
) -> (Sender<SearchCommand>, Receiver<SearchEvent>, JoinHandle<()>) {
    let (command_tx, command_rx) = mpsc::channel();
    let (event_tx, event_rx) = mpsc::channel();
    let config = config(dir);
    let handle = thread::spawn(move || {
        run_worker(
            command_rx,
            event_tx,
            config,
            Box::new(FakeClock { now }),
            Box::new(bookmarks),
        );
    });
    (command_tx, event_rx, handle)
}

fn recv_event(rx: &Receiver<SearchEvent>) -> SearchEvent {
    rx.recv_timeout(Duration::from_secs(5))
        .expect("worker event within timeout")
}

fn recv_snapshot(rx: &Receiver<SearchEvent>) -> crate::search::types::SearchSnapshot {
    loop {
        if let SearchEvent::Snapshot(snapshot) = recv_event(rx) {
            return snapshot;
        }
    }
}

fn shutdown(tx: Sender<SearchCommand>, handle: JoinHandle<()>) {
    let _ = tx.send(SearchCommand::Shutdown);
    drop(tx);
    handle.join().expect("worker exits on shutdown");
}

fn app(id: &str, name: &str) -> SearchApp {
    SearchApp::new(
        AppId::new(id),
        name,
        CatalogLauncher::Exe(PathBuf::from(format!(r"C:\Openotch\Apps\{id}.exe"))),
    )
}

fn query_command(id: u64, text: &str, scope: SearchScope) -> SearchCommand {
    SearchCommand::Query(SearchQuery {
        request: QueryId(id),
        text: text.to_owned(),
        scope,
        file_limit: 7,
    })
}

fn app_target(app: &SearchApp) -> ActionTarget {
    ActionTarget::App {
        id: app.id.clone(),
        name: app.name.clone(),
        launcher: app.launcher.clone(),
    }
}

#[test]
fn query_and_corpus_update_rerun_last_query_with_higher_revision() {
    let dir = temp_dir("rerun");
    let now = Arc::new(AtomicU64::new(1_796_550_060));
    let (tx, rx, handle) = spawn_worker(&dir, now, FakeBookmarks::new(vec![]));
    tx.send(SearchCommand::SetApps(vec![app("a", "Aurora Notes")]))
        .expect("send apps");
    tx.send(query_command(1, "aurora", SearchScope::Start))
        .expect("send query");
    let first = recv_snapshot(&rx);
    assert_eq!(first.request, QueryId(1));
    assert_eq!(first.query, "aurora");
    assert_eq!(first.sections[0].kind, SectionKind::Apps);
    assert_eq!(first.sections[0].hits[0].title, "Aurora Notes");
    let first_revision = first.revision;

    tx.send(SearchCommand::SetApps(vec![
        app("a", "Aurora Notes"),
        app("b", "Aurora Studio"),
    ]))
    .expect("send updated apps");
    let second = recv_snapshot(&rx);
    assert_eq!(second.request, QueryId(1), "same request id on rerun");
    assert_eq!(second.query, "aurora");
    assert!(
        second.revision > first_revision,
        "revision {} must exceed {}",
        second.revision.0,
        first_revision.0
    );
    assert_eq!(second.sections[0].hits.len(), 2);

    tx.send(query_command(2, "studio", SearchScope::Global))
        .expect("send second query");
    let third = recv_snapshot(&rx);
    assert_eq!(third.request, QueryId(2));
    assert_eq!(third.query, "studio");
    assert_eq!(
        third.sections.last().map(|section| section.kind),
        Some(SectionKind::Web)
    );
    shutdown(tx, handle);
    clean(&dir);
}

#[test]
fn latest_query_wins_and_stale_request_ids_are_ignored() {
    let dir = temp_dir("latest");
    let now = Arc::new(AtomicU64::new(1_796_550_060));
    let mut worker = Worker::new(
        config(&dir),
        Box::new(FakeClock {
            now: Arc::clone(&now),
        }),
        Box::new(FakeBookmarks::new(vec![])),
    );
    let output = worker.process_batch(vec![
        SearchCommand::SetApps(vec![
            app("a", "First"),
            app("b", "Second"),
            app("c", "Third"),
        ]),
        query_command(1, "first", SearchScope::Start),
        query_command(2, "second", SearchScope::Start),
        query_command(3, "third", SearchScope::Start),
    ]);
    assert!(!output.shutdown);
    assert_eq!(
        output.events.len(),
        1,
        "queued queries coalesce to the newest"
    );
    match &output.events[0] {
        SearchEvent::Snapshot(snapshot) => {
            assert_eq!(snapshot.request, QueryId(3));
            assert_eq!(snapshot.query, "third");
            assert_eq!(snapshot.sections[0].hits[0].title, "Third");
        }
        other => panic!("expected snapshot, got {other:?}"),
    }

    let stale = worker.process_batch(vec![query_command(1, "first", SearchScope::Start)]);
    assert!(
        stale.events.is_empty(),
        "a lower request id than the last query is ignored"
    );
    let newer = worker.process_batch(vec![query_command(5, "second", SearchScope::Start)]);
    match newer.events.as_slice() {
        [SearchEvent::Snapshot(snapshot)] => {
            assert_eq!(snapshot.request, QueryId(5));
            assert_eq!(snapshot.query, "second");
        }
        other => panic!("expected one snapshot, got {other:?}"),
    }
    let stale_after = worker.process_batch(vec![query_command(2, "third", SearchScope::Start)]);
    assert!(stale_after.events.is_empty());

    let thread_dir = temp_dir("latest-thread");
    let (tx, rx, handle) = spawn_worker(&thread_dir, now, FakeBookmarks::new(vec![]));
    tx.send(query_command(10, "alpha", SearchScope::Start))
        .expect("send first");
    let stale_snapshot = recv_snapshot(&rx);
    assert_eq!(stale_snapshot.request, QueryId(10));
    tx.send(query_command(11, "beta", SearchScope::Start))
        .expect("send second");
    tx.send(query_command(12, "gamma", SearchScope::Start))
        .expect("send third");
    let mut latest = recv_snapshot(&rx);
    while latest.request < QueryId(12) {
        latest = recv_snapshot(&rx);
    }
    assert_eq!(latest.request, QueryId(12));
    assert_eq!(latest.query, "gamma");
    shutdown(tx, handle);
    clean(&dir);
    clean(&thread_dir);
}

#[test]
fn refresh_aux_respects_five_second_rate_limit_with_injected_clock() {
    let dir = temp_dir("aux");
    let now = Arc::new(AtomicU64::new(1_000));
    let bookmarks = FakeBookmarks::new(vec![
        BookmarkReadResult {
            bookmarks: vec![SearchBookmark {
                title: String::from("Docs"),
                url: String::from("https://docs.example.test/"),
                folder: String::from("Bookmarks bar"),
            }],
            notice: None,
        },
        BookmarkReadResult {
            bookmarks: vec![SearchBookmark {
                title: String::from("Later"),
                url: String::from("https://later.example.test/"),
                folder: String::from("Bookmarks bar"),
            }],
            notice: None,
        },
    ]);
    let reads = bookmarks.reads();
    let (tx, rx, handle) = spawn_worker(&dir, Arc::clone(&now), bookmarks);
    tx.send(query_command(1, "docs", SearchScope::Global))
        .expect("send query");
    let initial = recv_snapshot(&rx);
    assert!(
        initial
            .sections
            .iter()
            .all(|section| section.kind != SectionKind::Bookmarks)
    );
    assert_eq!(reads.load(Ordering::SeqCst), 0);

    tx.send(SearchCommand::RefreshAux).expect("refresh");
    let refreshed = recv_snapshot(&rx);
    assert_eq!(refreshed.request, QueryId(1));
    assert!(refreshed.revision > initial.revision);
    let section = refreshed
        .sections
        .iter()
        .find(|section| section.kind == SectionKind::Bookmarks)
        .expect("bookmarks section");
    assert_eq!(section.hits[0].title, "Docs");
    assert_eq!(reads.load(Ordering::SeqCst), 1);

    now.store(1_002, Ordering::SeqCst);
    tx.send(SearchCommand::RefreshAux).expect("early refresh");
    tx.send(query_command(2, "later", SearchScope::Global))
        .expect("barrier query");
    let barrier = recv_snapshot(&rx);
    assert_eq!(barrier.request, QueryId(2));
    assert_eq!(
        reads.load(Ordering::SeqCst),
        1,
        "refresh inside five seconds is rate-limited"
    );
    assert!(barrier.sections.iter().all(|section| {
        section.kind != SectionKind::Bookmarks
            || section.hits.iter().all(|hit| hit.title != "Later")
    }));

    now.store(1_005, Ordering::SeqCst);
    tx.send(SearchCommand::RefreshAux).expect("allowed refresh");
    let second = recv_snapshot(&rx);
    assert_eq!(second.request, QueryId(2));
    assert_eq!(second.query, "later");
    assert!(second.revision > barrier.revision);
    let section = second
        .sections
        .iter()
        .find(|section| section.kind == SectionKind::Bookmarks)
        .expect("bookmarks section after refresh");
    assert_eq!(section.hits[0].title, "Later");
    assert_eq!(reads.load(Ordering::SeqCst), 2);
    shutdown(tx, handle);
    clean(&dir);
}

#[test]
fn refresh_aux_notice_is_bounded_and_disabled_bookmarks_skip_reads() {
    let dir = temp_dir("aux-notice");
    let now = Arc::new(AtomicU64::new(200));
    let bookmarks = FakeBookmarks::new(vec![BookmarkReadResult {
        bookmarks: vec![],
        notice: Some(String::from("  skipped 2 unreadable bookmark file(s)  ")),
    }]);
    let reads = bookmarks.reads();
    let (tx, rx, handle) = spawn_worker(&dir, Arc::clone(&now), bookmarks);
    tx.send(query_command(1, "x", SearchScope::Global))
        .expect("send query");
    let _ = recv_snapshot(&rx);
    tx.send(SearchCommand::RefreshAux).expect("refresh");
    let first = recv_event(&rx);
    let second = recv_event(&rx);
    match (&first, &second) {
        (SearchEvent::Snapshot(_), SearchEvent::Notice(notice)) => {
            assert!(notice.contains("skipped 2 unreadable"), "{notice}");
            assert!(notice.chars().count() <= MAX_NOTICE_CHARS);
        }
        other => panic!("expected snapshot then notice, got {other:?}"),
    }
    assert_eq!(reads.load(Ordering::SeqCst), 1);

    tx.send(SearchCommand::ApplySettings(SearchSettings {
        search_bookmarks: false,
        ..SearchSettings::default()
    }))
    .expect("disable bookmarks");
    let _ = recv_snapshot(&rx);
    now.store(205, Ordering::SeqCst);
    tx.send(SearchCommand::RefreshAux)
        .expect("refresh disabled");
    tx.send(query_command(2, "x", SearchScope::Global))
        .expect("barrier query");
    let snapshot = recv_snapshot(&rx);
    assert_eq!(snapshot.request, QueryId(2));
    assert_eq!(reads.load(Ordering::SeqCst), 1);
    assert!(
        snapshot
            .sections
            .iter()
            .all(|section| section.kind != SectionKind::Bookmarks)
    );
    shutdown(tx, handle);
    clean(&dir);
}

#[test]
fn record_opened_persists_recent_and_clear_recent_updates_usage() {
    let dir = temp_dir("usage");
    let now = Arc::new(AtomicU64::new(5_000));
    let (tx, rx, handle) = spawn_worker(&dir, Arc::clone(&now), FakeBookmarks::new(vec![]));
    let aurora = app("aurora", "Aurora Notes");
    tx.send(SearchCommand::SetApps(vec![aurora.clone()]))
        .expect("send apps");
    tx.send(query_command(1, "", SearchScope::Start))
        .expect("send empty query");
    let initial = recv_snapshot(&rx);
    assert!(initial.sections.is_empty());
    assert!(initial.empty_reason.is_some());

    tx.send(SearchCommand::RecordOpened(app_target(&aurora)))
        .expect("record opened");
    let opened = recv_snapshot(&rx);
    assert_eq!(opened.request, QueryId(1));
    assert!(opened.revision > initial.revision);
    assert_eq!(opened.sections[0].kind, SectionKind::Recent);
    assert_eq!(opened.sections[0].hits[0].title, "Aurora Notes");
    assert!(dir.join(USAGE_FILE_NAME).exists());
    assert_eq!(UsageStore::load(&dir).len(), 1);
    shutdown(tx, handle);

    let (tx, rx, handle) = spawn_worker(&dir, Arc::clone(&now), FakeBookmarks::new(vec![]));
    tx.send(query_command(1, "", SearchScope::Start))
        .expect("send empty query after reload");
    let reloaded = recv_snapshot(&rx);
    assert_eq!(reloaded.sections[0].kind, SectionKind::Recent);
    assert_eq!(reloaded.sections[0].hits[0].title, "Aurora Notes");

    now.store(5_100, Ordering::SeqCst);
    tx.send(SearchCommand::ClearRecent).expect("clear recent");
    let cleared = recv_snapshot(&rx);
    assert_eq!(cleared.request, QueryId(1));
    assert!(cleared.revision > reloaded.revision);
    assert!(cleared.sections.is_empty());
    assert!(UsageStore::load(&dir).is_empty());
    shutdown(tx, handle);
    clean(&dir);
}

#[test]
fn corrupt_usage_file_starts_empty_and_recovers_on_record() {
    let dir = temp_dir("usage-corrupt");
    fs::create_dir_all(&dir).expect("create dir");
    fs::write(dir.join(USAGE_FILE_NAME), b"{not json").expect("write corrupt usage");
    let now = Arc::new(AtomicU64::new(7_000));
    let (tx, rx, handle) = spawn_worker(&dir, now, FakeBookmarks::new(vec![]));
    tx.send(query_command(1, "", SearchScope::Start))
        .expect("query");
    let first = recv_snapshot(&rx);
    assert!(first.sections.is_empty());
    let aurora = app("aurora", "Aurora Notes");
    tx.send(SearchCommand::SetApps(vec![aurora.clone()]))
        .expect("apps");
    let apps_snapshot = recv_snapshot(&rx);
    assert_eq!(apps_snapshot.request, QueryId(1));
    tx.send(SearchCommand::RecordOpened(app_target(&aurora)))
        .expect("record");
    let second = recv_snapshot(&rx);
    assert_eq!(second.request, QueryId(1));
    assert_eq!(second.sections[0].hits[0].title, "Aurora Notes");
    assert_eq!(UsageStore::load(&dir).len(), 1);
    shutdown(tx, handle);
    clean(&dir);
}

#[test]
fn apply_settings_normalizes_options_and_reruns_last_query() {
    let dir = temp_dir("settings");
    let now = Arc::new(AtomicU64::new(9_000));
    let (tx, rx, handle) = spawn_worker(&dir, Arc::clone(&now), FakeBookmarks::new(vec![]));
    tx.send(SearchCommand::SetRecentFiles(vec![RecentFile {
        name: String::from("Recent.txt"),
        path: String::from(r"C:\Openotch\Recent.txt"),
        used_unix_secs: 8_000,
    }]))
    .expect("recent files");
    tx.send(query_command(1, "", SearchScope::Start))
        .expect("query");
    let before = recv_snapshot(&rx);
    assert!(
        before
            .sections
            .iter()
            .any(|section| section.kind == SectionKind::Recent)
    );
    tx.send(SearchCommand::ApplySettings(SearchSettings {
        show_recent_when_empty: false,
        search_bookmarks: false,
        file_limit: 0,
        windows_search_content: true,
        indexed_drives: vec![String::from(" C: "), String::from("bad")],
        ..SearchSettings::default()
    }))
    .expect("apply settings");
    let after = recv_snapshot(&rx);
    assert_eq!(after.request, QueryId(1));
    assert!(after.revision > before.revision);
    assert!(after.sections.is_empty());
    assert!(
        after
            .empty_reason
            .as_deref()
            .is_some_and(|reason| reason.contains("Start typing"))
    );
    shutdown(tx, handle);

    let pure_dir = temp_dir("settings-pure");
    let mut worker = Worker::new(
        config(&pure_dir),
        Box::new(FakeClock {
            now: Arc::clone(&now),
        }),
        Box::new(FakeBookmarks::new(vec![])),
    );
    let output = worker.process_batch(vec![SearchCommand::ApplySettings(SearchSettings {
        file_limit: 0,
        windows_search_content: true,
        indexed_drives: vec![String::from(" C: "), String::from("bad")],
        ..SearchSettings::default()
    })]);
    assert!(output.events.is_empty(), "no last query yet");
    assert_eq!(worker.corpus.options.file_limit, MIN_FILE_LIMIT);
    assert!(!worker.corpus.options.windows_search_content);
    assert_eq!(worker.corpus.options.indexed_drives, vec!["c:\\"]);
    assert_eq!(worker.corpus.revision, Revision(1));
    clean(&dir);
    clean(&pure_dir);
}

#[test]
fn corpus_inputs_are_bounded_and_sanitized() {
    let dir = temp_dir("bounds");
    let now = Arc::new(AtomicU64::new(1_796_550_060));
    let bookmarks = FakeBookmarks::new(vec![BookmarkReadResult {
        bookmarks: vec![
            SearchBookmark {
                title: format!("Docs\u{0007}\n{}", "d".repeat(400)),
                url: String::from("https://docs.example.test/"),
                folder: format!("Bar\u{0001}{}", "f".repeat(400)),
            },
            SearchBookmark {
                title: String::from("Script"),
                url: String::from("javascript:alert(1)"),
                folder: String::new(),
            },
        ],
        notice: None,
    }]);
    let mut worker = Worker::new(
        config(&dir),
        Box::new(FakeClock {
            now: Arc::clone(&now),
        }),
        Box::new(bookmarks),
    );
    let mut apps: Vec<SearchApp> = (0..600)
        .map(|index| {
            SearchApp::new(
                AppId::new(format!("id{index}")),
                format!("Match {index}"),
                CatalogLauncher::Exe(PathBuf::from(format!(r"C:\Openotch\Apps\id{index}.exe"))),
            )
        })
        .collect();
    apps[0].name = format!("Match\u{0007}\n{}", "A".repeat(400));
    let settings: Vec<SettingsEntry> = (0..600)
        .map(|index| {
            SettingsEntry::new(
                "page",
                "Page",
                format!("row{index}"),
                format!("Title {index}"),
            )
        })
        .collect();
    let pinned: Vec<AppId> = (0..600)
        .map(|index| AppId::new(format!("id{index}")))
        .collect();
    let recent: Vec<RecentFile> = (0..100)
        .map(|index| RecentFile {
            name: format!("File {index}"),
            path: format!(r"C:\Openotch\Files\file{index}.txt"),
            used_unix_secs: index as u64,
        })
        .collect();
    let output = worker.process_batch(vec![
        SearchCommand::SetApps(apps),
        SearchCommand::SetSettings(settings),
        SearchCommand::SetPinnedApps(pinned),
        SearchCommand::SetRecentFiles(recent),
        SearchCommand::RefreshAux,
        query_command(1, "match", SearchScope::Global),
    ]);
    assert_eq!(worker.corpus.apps.len(), MAX_CORPUS_APPS);
    assert_eq!(worker.corpus.settings.len(), MAX_CORPUS_SETTINGS);
    assert_eq!(worker.corpus.pinned_apps.len(), MAX_CORPUS_PINNED);
    assert_eq!(worker.corpus.recent_files.len(), MAX_CORPUS_RECENT_FILES);
    assert_eq!(worker.corpus.bookmarks.len(), 1);
    assert!(worker.corpus.bookmarks.len() <= MAX_BOOKMARKS);
    let snapshot = output
        .events
        .iter()
        .find_map(|event| match event {
            SearchEvent::Snapshot(snapshot) => Some(snapshot),
            _ => None,
        })
        .expect("snapshot");
    let total: usize = snapshot
        .sections
        .iter()
        .map(|section| section.hits.len())
        .sum();
    assert!(total <= crate::search::engine::MAX_SNAPSHOT_ROWS);
    for section in &snapshot.sections {
        for hit in &section.hits {
            assert!(!hit.title.chars().any(char::is_control));
            assert!(!hit.subtitle.chars().any(char::is_control));
            assert!(hit.title.chars().count() <= crate::search::sanitize::MAX_TITLE_CHARS);
        }
    }
    clean(&dir);
}

#[test]
fn set_pinned_apps_updates_boost_and_snapshot_revision() {
    let dir = temp_dir("pins");
    let now = Arc::new(AtomicU64::new(1_796_550_060));
    let (tx, rx, handle) = spawn_worker(&dir, now, FakeBookmarks::new(vec![]));
    tx.send(SearchCommand::SetApps(vec![
        app("a", "Aurora"),
        app("b", "Aurora"),
    ]))
    .expect("apps");
    tx.send(query_command(1, "aurora", SearchScope::Start))
        .expect("query");
    let before = recv_snapshot(&rx);
    let ids: Vec<&str> = before.sections[0]
        .hits
        .iter()
        .map(|hit| hit.id.as_str())
        .collect();
    assert_eq!(ids, vec!["app:a", "app:b"]);

    tx.send(SearchCommand::SetPinnedApps(vec![AppId::new("b")]))
        .expect("pins");
    let after = recv_snapshot(&rx);
    assert_eq!(after.request, QueryId(1));
    assert!(after.revision > before.revision);
    let ids: Vec<&str> = after.sections[0]
        .hits
        .iter()
        .map(|hit| hit.id.as_str())
        .collect();
    assert_eq!(ids, vec!["app:b", "app:a"]);
    shutdown(tx, handle);
    clean(&dir);
}

#[test]
fn shutdown_channel_drop_and_closed_events_exit_cleanly() {
    let now = Arc::new(AtomicU64::new(1_000));
    let dir = temp_dir("shutdown");
    let (tx, rx, handle) = spawn_worker(&dir, Arc::clone(&now), FakeBookmarks::new(vec![]));
    tx.send(query_command(1, "x", SearchScope::Start))
        .expect("query");
    let _ = recv_snapshot(&rx);
    shutdown(tx, handle);

    let (tx, _rx, handle) = spawn_worker(&dir, Arc::clone(&now), FakeBookmarks::new(vec![]));
    drop(tx);
    handle
        .join()
        .expect("worker exits when the command channel closes");

    let (tx, rx, handle) = spawn_worker(&dir, Arc::clone(&now), FakeBookmarks::new(vec![]));
    drop(rx);
    let _ = tx.send(query_command(1, "x", SearchScope::Start));
    drop(tx);
    handle
        .join()
        .expect("worker exits when events cannot be sent");

    let (tx, rx) = SearchService::start_with(
        config(&dir),
        Box::new(FakeClock {
            now: Arc::clone(&now),
        }),
        Box::new(FakeBookmarks::new(vec![])),
    )
    .expect("start with injected seams");
    tx.send(query_command(7, "x", SearchScope::Start))
        .expect("query");
    let snapshot = recv_snapshot(&rx);
    assert_eq!(snapshot.request, QueryId(7));
    tx.send(SearchCommand::Shutdown).expect("shutdown");
    drop(tx);
    loop {
        match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(_) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(error) => panic!("worker did not exit: {error}"),
        }
    }
    clean(&dir);
}

fn file_entry(name: &str, path: &str, is_dir: bool) -> SearchFile {
    SearchFile::new(name, path, is_dir)
}

fn index_feed(entries: Vec<SearchFile>, phase: IndexPhase) -> FileIndexFeed {
    FileIndexFeed {
        entries: Arc::from(entries),
        status: IndexStatus {
            phase,
            entries: 0,
            partial: false,
            stale: false,
            last_saved_unix: Some(1_796_550_060),
            watcher: Some(String::from("ReadDirectoryChangesW")),
        },
    }
}

fn wait_for_snapshot(
    rx: &Receiver<SearchEvent>,
    mut predicate: impl FnMut(&crate::search::types::SearchSnapshot) -> bool,
) -> crate::search::types::SearchSnapshot {
    loop {
        let snapshot = recv_snapshot(rx);
        if predicate(&snapshot) {
            return snapshot;
        }
    }
}

#[test]
fn files_section_appears_only_when_feed_non_empty_and_limit_is_clamped() {
    let dir = temp_dir("files-limit");
    let now = Arc::new(AtomicU64::new(1_796_550_060));
    let (tx, rx, handle) = spawn_worker(&dir, now, FakeBookmarks::new(vec![]));
    tx.send(query_command(1, "report", SearchScope::Start))
        .expect("empty query");
    let empty = recv_snapshot(&rx);
    assert!(
        !empty
            .sections
            .iter()
            .any(|section| section.kind == SectionKind::Files)
    );
    assert!(empty.empty_reason.is_some());

    let files: Vec<SearchFile> = (0..10)
        .map(|index| {
            file_entry(
                &format!("Report {index:02}.txt"),
                &format!(r"C:\Openotch\Reports\Report {index:02}.txt"),
                false,
            )
        })
        .collect();
    tx.send(SearchCommand::SetIndex(index_feed(
        files.clone(),
        IndexPhase::Idle,
    )))
    .expect("set index");
    let snapshot = wait_for_snapshot(&rx, |snapshot| {
        snapshot
            .sections
            .iter()
            .any(|section| section.kind == SectionKind::Files)
    });
    let section = snapshot
        .sections
        .iter()
        .find(|section| section.kind == SectionKind::Files)
        .expect("Files section");
    assert_eq!(section.hits.len(), 7, "default file limit is 7");
    assert!(section.truncated);

    tx.send(SearchCommand::Query(SearchQuery {
        request: QueryId(2),
        text: String::from("report"),
        scope: SearchScope::Start,
        file_limit: 255,
    }))
    .expect("max query");
    let maximum = wait_for_snapshot(&rx, |snapshot| snapshot.request == QueryId(2));
    let section = maximum
        .sections
        .iter()
        .find(|section| section.kind == SectionKind::Files)
        .expect("Files section");
    assert_eq!(
        section.hits.len(),
        10,
        "limit clamps to 14, ten matches kept"
    );

    tx.send(SearchCommand::Query(SearchQuery {
        request: QueryId(3),
        text: String::from("report"),
        scope: SearchScope::Start,
        file_limit: 0,
    }))
    .expect("min query");
    let minimum = wait_for_snapshot(&rx, |snapshot| snapshot.request == QueryId(3));
    let section = minimum
        .sections
        .iter()
        .find(|section| section.kind == SectionKind::Files)
        .expect("Files section");
    assert_eq!(section.hits.len(), 1, "limit clamps to 1");

    tx.send(SearchCommand::ApplySettings(SearchSettings {
        file_limit: 3,
        ..SearchSettings::default()
    }))
    .expect("apply limit");
    let limited = wait_for_snapshot(&rx, |snapshot| snapshot.request == QueryId(3));
    let section = limited
        .sections
        .iter()
        .find(|section| section.kind == SectionKind::Files)
        .expect("Files section");
    assert_eq!(
        section.hits.len(),
        3,
        "settings limit updates the rerun query"
    );
    shutdown(tx, handle);
    clean(&dir);
}

#[test]
fn files_section_order_icons_and_actions_match_the_contract() {
    let dir = temp_dir("files-actions");
    let now = Arc::new(AtomicU64::new(1_796_550_060));
    let bookmarks = FakeBookmarks::new(vec![BookmarkReadResult {
        bookmarks: vec![SearchBookmark {
            title: String::from("Report Bookmark"),
            url: String::from("https://docs.example.test/report"),
            folder: String::from("Docs"),
        }],
        notice: None,
    }]);
    let (tx, rx, handle) = spawn_worker(&dir, now, bookmarks);
    tx.send(SearchCommand::SetApps(vec![app(
        "report-app",
        "Report App",
    )]))
    .expect("apps");
    tx.send(SearchCommand::SetSettings(vec![SettingsEntry::new(
        "search",
        "Search",
        "report",
        "Report Settings",
    )]))
    .expect("settings");
    tx.send(SearchCommand::SetIndex(index_feed(
        vec![
            file_entry(
                "Report Setup.exe",
                r"C:\Openotch\Apps\Report Setup.exe",
                false,
            ),
            file_entry(
                "Report Notes.txt",
                r"C:\Openotch\Documents\Report Notes.txt",
                false,
            ),
            file_entry("Report Docs", r"C:\Openotch\Report Docs", true),
        ],
        IndexPhase::Idle,
    )))
    .expect("files");
    tx.send(SearchCommand::RefreshAux).expect("aux");
    tx.send(query_command(1, "report", SearchScope::Global))
        .expect("query");
    let global = wait_for_snapshot(&rx, |snapshot| {
        snapshot
            .sections
            .iter()
            .any(|section| section.kind == SectionKind::Files)
            && snapshot
                .sections
                .iter()
                .any(|section| section.kind == SectionKind::Bookmarks)
    });
    let order: Vec<SectionKind> = global.sections.iter().map(|section| section.kind).collect();
    assert_eq!(
        order,
        vec![
            SectionKind::Apps,
            SectionKind::Settings,
            SectionKind::Files,
            SectionKind::Bookmarks,
            SectionKind::Web,
        ]
    );
    let files = &global
        .sections
        .iter()
        .find(|section| section.kind == SectionKind::Files)
        .expect("Files")
        .hits;
    let exe = files
        .iter()
        .find(|hit| hit.title == "Report Setup.exe")
        .expect("exe hit");
    assert_eq!(
        exe.icon,
        crate::search::IconRef::Glyph(crate::search::SearchGlyph::File)
    );
    let exe_actions: Vec<crate::search::SearchActionKind> =
        exe.actions.iter().map(|entry| entry.action).collect();
    for required in [
        crate::search::SearchActionKind::Open,
        crate::search::SearchActionKind::RunAsAdmin,
        crate::search::SearchActionKind::Reveal,
        crate::search::SearchActionKind::CopyPath,
    ] {
        let entry = exe
            .actions
            .iter()
            .find(|entry| entry.action == required)
            .expect("file action");
        assert!(entry.enabled, "{required:?} enabled for exe-like file");
    }
    for forbidden in [
        crate::search::SearchActionKind::Uninstall,
        crate::search::SearchActionKind::PinToStart,
    ] {
        assert!(!exe_actions.contains(&forbidden));
    }
    let notes = files
        .iter()
        .find(|hit| hit.title == "Report Notes.txt")
        .expect("notes hit");
    let notes_admin = notes
        .actions
        .iter()
        .find(|entry| entry.action == crate::search::SearchActionKind::RunAsAdmin)
        .expect("Run as administrator row");
    assert!(!notes_admin.enabled);
    assert!(notes_admin.reason.is_some());
    let folder = files
        .iter()
        .find(|hit| hit.title == "Report Docs")
        .expect("folder hit");
    assert_eq!(
        folder.icon,
        crate::search::IconRef::Glyph(crate::search::SearchGlyph::Folder)
    );
    assert!(
        folder
            .actions
            .iter()
            .all(|entry| entry.action != crate::search::SearchActionKind::RunAsAdmin)
    );
    assert!(
        folder
            .actions
            .iter()
            .all(|entry| entry.action != crate::search::SearchActionKind::Uninstall)
    );

    tx.send(query_command(2, "report", SearchScope::Start))
        .expect("start query");
    let start = wait_for_snapshot(&rx, |snapshot| snapshot.request == QueryId(2));
    let order: Vec<SectionKind> = start.sections.iter().map(|section| section.kind).collect();
    assert_eq!(
        order,
        vec![SectionKind::Apps, SectionKind::Settings, SectionKind::Files]
    );
    shutdown(tx, handle);
    clean(&dir);
}

#[test]
fn empty_or_disabled_index_feed_produces_no_files_section() {
    let dir = temp_dir("files-disabled");
    let now = Arc::new(AtomicU64::new(1_796_550_060));
    let (tx, rx, handle) = spawn_worker(&dir, now, FakeBookmarks::new(vec![]));
    tx.send(query_command(1, "report", SearchScope::Start))
        .expect("query");
    let _ = recv_snapshot(&rx);
    tx.send(SearchCommand::SetIndex(index_feed(
        vec![file_entry(
            "Report.txt",
            r"C:\Openotch\Documents\Report.txt",
            false,
        )],
        IndexPhase::Idle,
    )))
    .expect("files");
    let with_files = wait_for_snapshot(&rx, |snapshot| {
        snapshot
            .sections
            .iter()
            .any(|section| section.kind == SectionKind::Files)
    });
    assert_eq!(with_files.sections[0].kind, SectionKind::Files);
    tx.send(SearchCommand::SetIndex(index_feed(
        Vec::new(),
        IndexPhase::Disabled,
    )))
    .expect("disable index");
    let disabled = wait_for_snapshot(&rx, |snapshot| snapshot.index.phase == IndexPhase::Disabled);
    assert!(
        !disabled
            .sections
            .iter()
            .any(|section| section.kind == SectionKind::Files)
    );
    assert!(disabled.empty_reason.is_some());
    shutdown(tx, handle);
    clean(&dir);
}

#[test]
fn adopt_files_reuses_valid_feed_arc_and_sanitizes_invalid_input() {
    let entries: Arc<[SearchFile]> = Arc::from(vec![
        file_entry("a.txt", r"C:\Openotch\a.txt", false),
        file_entry("b.txt", r"C:\Openotch\b.txt", true),
    ]);
    let adopted = adopt_files(Arc::clone(&entries));
    assert!(Arc::ptr_eq(&adopted, &entries), "valid feed keeps its Arc");
    assert!(adopted[0].ptr_eq(&entries[0]));

    // Case-insensitive duplicates are rejected by the sanitizer instead.
    let duplicate: Arc<[SearchFile]> = Arc::from(vec![
        file_entry("a.txt", r"C:\Openotch\a.txt", false),
        file_entry("A.txt", r"C:\Openotch\A.txt", false),
    ]);
    let cleaned = adopt_files(Arc::clone(&duplicate));
    assert!(!Arc::ptr_eq(&cleaned, &duplicate), "invalid feed is copied");
    assert_eq!(cleaned.len(), 1);
    assert_eq!(cleaned[0].path, r"C:\Openotch\a.txt");

    // Control characters, untrimmed paths and unclean names fall back.
    let dirty: Arc<[SearchFile]> = Arc::from(vec![
        file_entry("  spaced  name.txt ", r" C:\Openotch\bad.txt ", false),
        file_entry("bad.txt", "C:\\Openotch\\bad\u{0001}.txt", false),
    ]);
    let cleaned = adopt_files(dirty);
    assert_eq!(cleaned.len(), 1);
    assert_eq!(cleaned[0].name, "spaced name.txt");
    assert_eq!(cleaned[0].path, r"C:\Openotch\bad.txt");

    // Unsorted feeds are copied in their original order.
    let unsorted: Arc<[SearchFile]> = Arc::from(vec![
        file_entry("b.txt", r"C:\Openotch\b.txt", false),
        file_entry("a.txt", r"C:\Openotch\a.txt", false),
    ]);
    let cleaned = adopt_files(Arc::clone(&unsorted));
    assert!(!Arc::ptr_eq(&cleaned, &unsorted));
    assert_eq!(&*cleaned, &*unsorted);

    // Non-ASCII paths use the full sanitizer (Unicode case folding).
    let unicode: Arc<[SearchFile]> = Arc::from(vec![
        file_entry("\u{00fc}.txt", "C:\\Openotch\\\u{00dc}.txt", false),
        file_entry("u.txt", "C:\\Openotch\\\u{00fc}.txt", false),
    ]);
    let cleaned = adopt_files(Arc::clone(&unicode));
    assert!(!Arc::ptr_eq(&cleaned, &unicode));
    assert_eq!(cleaned.len(), 1);

    // Overlong paths are dropped exactly like the sanitizer does.
    let overlong_path = format!("C:\\{}", "a".repeat(super::MAX_PATH_CHARS));
    let overlong: Arc<[SearchFile]> =
        Arc::from(vec![file_entry("long.txt", &overlong_path, false)]);
    assert!(adopt_files(overlong).is_empty());
}

#[test]
fn is_clean_text_agrees_with_clean_text() {
    use crate::search::sanitize::{clean_text, is_clean_text};

    for raw in [
        "",
        " ",
        "a",
        " a",
        "a ",
        "a b",
        "a  b",
        "a\tb",
        "a\nb",
        "a\u{0001}b",
        "\u{00dc}ber",
        "a\u{00a0}b",
    ] {
        for max in [0usize, 1, 2, 3, 5, 10] {
            assert_eq!(
                is_clean_text(raw, max),
                clean_text(raw, max) == raw,
                "{raw:?} max={max}"
            );
        }
    }
}
