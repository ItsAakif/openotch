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
    ActionTarget, AppId, CatalogLauncher, QueryId, RecentFile, Revision, SearchBookmark,
    SearchQuery, SearchScope, SectionKind, SettingsEntry,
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
