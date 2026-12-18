//! Live-only unified search host for the bar surfaces.
//!
//! Starts `SearchService` and `SearchActionService` only in live builds, feeds
//! the corpus from the catalog/recent/pins fan-outs and settings registry,
//! forwards snapshots and action results into bar states, and routes copies to
//! the existing clipboard worker. Tests and headless scenes never start these
//! workers; they install fake channels on `BarState` instead.

use std::sync::mpsc::{Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex};

use openotch_platform::recent::RecentEntry;
use openotch_platform::search::{
    AppId, RecentFile, SearchActionCommand, SearchActionEvent, SearchApp, SearchCommand,
    SearchEvent,
};
use openotch_platform::taskbar::CatalogEntry;
use openotch_shell::taskbar::BarState;

#[cfg(not(test))]
use openotch_platform::search::{SearchActionService, SearchService};
#[cfg(not(test))]
use openotch_shell::search::search_entries;

use crate::bar_set::SurfaceEntry;
#[cfg(not(test))]
use crate::bar_set::lock;

/// A cloneable, testable feed into the search command channel.
#[derive(Clone, Default)]
pub(crate) struct SearchFeed(Option<Arc<Mutex<Sender<SearchCommand>>>>);

impl SearchFeed {
    /// Build a feed around a live search command sender.
    pub(crate) fn new(tx: Sender<SearchCommand>) -> Self {
        Self(Some(Arc::new(Mutex::new(tx))))
    }

    /// Best-effort send of one corpus command; a stopped worker is ignored.
    pub(crate) fn send(&self, command: SearchCommand) {
        let Some(tx) = &self.0 else {
            return;
        };
        let guard = tx.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let _ = guard.send(command);
    }
}

/// The channels one live bar set shares with the search host.
#[derive(Clone, Default)]
pub(crate) struct SearchHost {
    /// Query/corpus channel to `SearchService`.
    pub(crate) search_tx: Option<Sender<SearchCommand>>,
    /// Action channel to `SearchActionService`.
    pub(crate) action_tx: Option<SyncSender<SearchActionCommand>>,
}

impl SearchHost {
    /// A feed clone for corpus fan-outs.
    pub(crate) fn feed(&self) -> SearchFeed {
        self.search_tx
            .clone()
            .map_or_else(SearchFeed::default, SearchFeed::new)
    }
}

/// Map catalog entries to search corpus apps without cloning icon buffers.
#[must_use]
pub(crate) fn search_apps(entries: &[CatalogEntry]) -> Vec<SearchApp> {
    entries
        .iter()
        .map(|entry| {
            let mut app =
                SearchApp::new(entry.id.clone(), entry.name.clone(), entry.launcher.clone());
            app.installed_at_unix_secs = entry.installed_at;
            app
        })
        .collect()
}

/// Map recent-file entries to the search corpus shape.
#[must_use]
pub(crate) fn search_recent_files(entries: &[RecentEntry]) -> Vec<RecentFile> {
    entries
        .iter()
        .map(|entry| RecentFile {
            name: entry.name.clone(),
            path: entry.path.to_string_lossy().into_owned(),
            used_unix_secs: entry.used_unix_secs,
        })
        .collect()
}

/// Map persisted pin strings to search corpus app ids.
#[must_use]
pub(crate) fn search_pinned(ids: &[String]) -> Vec<AppId> {
    ids.iter().cloned().map(AppId::new).collect()
}

/// Apply one search worker event to one bar state.
pub(crate) fn apply_search_event(state: &mut BarState, event: SearchEvent) -> bool {
    match event {
        SearchEvent::Snapshot(snapshot) => state.apply_search_snapshot(snapshot),
        SearchEvent::Notice(notice) => {
            if state.search.notice.as_deref() == Some(notice.as_str()) {
                return false;
            }
            state.search.notice = Some(notice);
            true
        }
        SearchEvent::IndexStatus(_) => false,
    }
}

/// Apply one action worker event to one bar state.
pub(crate) fn apply_action_event(state: &mut BarState, event: SearchActionEvent) -> bool {
    state.apply_search_action_event(event)
}

/// Spawn an event pump thread from a worker channel onto `on_event`.
///
/// Returns false when the thread cannot start. Fake-channel tests exercise the
/// pure apply functions and channel routing without starting production
/// services.
pub(crate) fn spawn_event_pump<E: Send + 'static>(
    name: &'static str,
    events: Receiver<E>,
    on_event: impl Fn(E) + Send + 'static,
) -> bool {
    let spawned = std::thread::Builder::new()
        .name(String::from(name))
        .spawn(move || {
            for event in events {
                on_event(event);
            }
        });
    if let Err(error) = spawned {
        eprintln!("openotch: {name} unavailable: {error}");
        return false;
    }
    true
}

/// Start the live search and action workers and their event pumps.
///
/// Called only by the live bar worker start. Tests compile this out so they
/// can never launch a real action, registry read or worker thread.
#[cfg(not(test))]
pub(crate) fn start_live(
    surfaces: Arc<Mutex<Vec<SurfaceEntry>>>,
    pins: Arc<Mutex<Vec<String>>>,
) -> SearchHost {
    let (search_tx, search_events) = match SearchService::start() {
        Ok(worker) => worker,
        Err(error) => {
            eprintln!("openotch: bar search worker unavailable: {error}");
            return SearchHost::default();
        }
    };
    let feed = SearchFeed::new(search_tx.clone());
    feed.send(SearchCommand::SetSettings(search_entries()));
    feed.send(SearchCommand::ApplySettings(
        openotch_platform::search::SearchSettings::default(),
    ));
    let pinned = lock(&pins).clone();
    feed_pins(&feed, &pinned);
    feed.send(SearchCommand::RefreshAux);

    let search_sink = Arc::clone(&surfaces);
    spawn_event_pump("openotch-bar-search-events", search_events, move |event| {
        for entry in lock(&search_sink).iter() {
            let event = event.clone();
            entry.update_state(Box::new(move |state| {
                apply_search_event(state, event);
            }));
        }
    });
    let (action_tx, action_events) = match SearchActionService::start() {
        Ok(worker) => worker,
        Err(error) => {
            eprintln!("openotch: bar search action worker unavailable: {error}");
            // Keep the query worker usable; actions report their own missing channel.
            return SearchHost {
                search_tx: Some(search_tx),
                action_tx: None,
            };
        }
    };
    let action_sink = Arc::clone(&surfaces);
    spawn_event_pump("openotch-bar-search-actions", action_events, move |event| {
        for entry in lock(&action_sink).iter() {
            let event = event.clone();
            entry.update_state(Box::new(move |state| {
                apply_action_event(state, event);
            }));
        }
    });
    SearchHost {
        search_tx: Some(search_tx),
        action_tx: Some(action_tx),
    }
}

/// Test-only stub: live workers never start in the test binary.
#[cfg(test)]
pub(crate) fn start_live(
    _surfaces: Arc<Mutex<Vec<SurfaceEntry>>>,
    _pins: Arc<Mutex<Vec<String>>>,
) -> SearchHost {
    SearchHost::default()
}

/// Feed one catalog snapshot into the shared search corpus.
pub(crate) fn feed_catalog(feed: &SearchFeed, entries: &[CatalogEntry]) {
    feed.send(SearchCommand::SetApps(search_apps(entries)));
}

/// Feed one recent-files snapshot into the shared search corpus.
pub(crate) fn feed_recent(feed: &SearchFeed, entries: &[RecentEntry]) {
    feed.send(SearchCommand::SetRecentFiles(search_recent_files(entries)));
}

/// Feed pinned app ids into the shared search corpus.
pub(crate) fn feed_pins(feed: &SearchFeed, ids: &[String]) {
    feed.send(SearchCommand::SetPinnedApps(search_pinned(ids)));
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use openotch_platform::clipboard::ClipboardWrite;
    use openotch_platform::recent::RecentEntry;
    use openotch_platform::search::{
        ActionId, ActionResult, FIXTURE_NOW_UNIX_SECS, QueryId, Revision, SearchAction,
        SearchActionCommand, SearchActionEvent, SearchActionKind, SearchCommand, SearchEvent,
        SearchScope, SearchSnapshot, fixture_snapshot,
    };
    use openotch_platform::taskbar::{AppId, CatalogEntry, CatalogLauncher, CatalogSnapshot};
    use openotch_shell::search::{SearchUiEvent, SearchUiState};
    use openotch_shell::taskbar::ShellAction;

    use super::*;

    fn ready_state(query: &str) -> BarState {
        let snapshot = fixture_snapshot(SearchScope::Start, query, FIXTURE_NOW_UNIX_SECS);
        BarState {
            search: SearchUiState::fixture(query, snapshot),
            ..BarState::default()
        }
    }

    fn fixture_snapshot_for(request: QueryId) -> SearchSnapshot {
        let mut snapshot = fixture_snapshot(SearchScope::Start, "a", FIXTURE_NOW_UNIX_SECS);
        snapshot.request = request;
        snapshot.revision = Revision(1);
        snapshot
    }

    #[test]
    fn live_workers_are_disabled_in_the_test_binary() {
        let surfaces = Arc::new(Mutex::new(Vec::new()));
        let pins = Arc::new(Mutex::new(Vec::new()));
        let host = start_live(surfaces, pins);
        assert!(host.search_tx.is_none(), "no SearchService in tests");
        assert!(host.action_tx.is_none(), "no SearchActionService in tests");
    }

    #[test]
    fn catalog_recent_and_pin_mappings_feed_the_search_corpus() {
        let entry = CatalogEntry {
            id: AppId::new(r"c:\openotch\apps\auroranotes.exe"),
            name: String::from("Aurora Notes"),
            installed_at: 123,
            launcher: CatalogLauncher::Exe(std::path::PathBuf::from(
                r"C:\Openotch\Apps\AuroraNotes.exe",
            )),
            icon: None,
        };
        let apps = search_apps(&[entry]);
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].name, "Aurora Notes");
        assert_eq!(apps[0].installed_at_unix_secs, 123);
        assert!(apps[0].publisher.is_none());
        let recent = search_recent_files(&[RecentEntry {
            name: String::from("Project plan.docx"),
            path: std::path::PathBuf::from(r"C:\Openotch\Documents\Project plan.docx"),
            used_unix_secs: 99,
            icon: None,
        }]);
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].path, r"C:\Openotch\Documents\Project plan.docx");
        assert_eq!(
            search_pinned(&[String::from("a"), String::from("a"), String::from("b")]).len(),
            3
        );
    }

    #[test]
    fn feed_commands_go_only_to_the_injected_fake_channel() {
        let (tx, rx) = mpsc::channel();
        let feed = SearchFeed::new(tx);
        let entry = openotch_platform::taskbar::CatalogEntry {
            id: AppId::new(r"c:\openotch\apps\auroranotes.exe"),
            name: String::from("Aurora Notes"),
            installed_at: 7,
            launcher: CatalogLauncher::Exe(std::path::PathBuf::from(
                r"C:\Openotch\Apps\AuroraNotes.exe",
            )),
            icon: None,
        };
        feed_catalog(&feed, std::slice::from_ref(&entry));
        feed_recent(
            &feed,
            &[RecentEntry {
                name: String::from("Design notes.md"),
                path: std::path::PathBuf::from(r"C:\Openotch\Documents\Design notes.md"),
                used_unix_secs: 8,
                icon: None,
            }],
        );
        feed_pins(&feed, &[String::from("pinned-a")]);
        assert!(matches!(rx.try_recv(), Ok(SearchCommand::SetApps(apps)) if apps.len() == 1));
        assert!(matches!(
            rx.try_recv(),
            Ok(SearchCommand::SetRecentFiles(files)) if files.len() == 1
        ));
        assert!(matches!(
            rx.try_recv(),
            Ok(SearchCommand::SetPinnedApps(ids)) if ids.len() == 1
        ));
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn fake_snapshot_channel_applies_the_late_snapshot_guard() {
        let (search_tx, search_rx) = mpsc::channel();
        let mut state = BarState {
            search_tx: Some(search_tx),
            ..BarState::default()
        };
        assert!(state.apply_search_event(SearchUiEvent::EditQuery(String::from("a"))));
        let query = match search_rx.try_recv() {
            Ok(SearchCommand::Query(query)) => query,
            other => panic!("expected query, got {other:?}"),
        };
        assert_eq!(query.scope, SearchScope::Start);
        let snapshot = fixture_snapshot_for(query.request);
        assert!(apply_search_event(
            &mut state,
            SearchEvent::Snapshot(snapshot.clone())
        ));
        assert_eq!(state.search.selected_index(), Some(0));

        let stale = SearchSnapshot {
            request: QueryId(0),
            revision: Revision(9),
            ..snapshot.clone()
        };
        assert!(!apply_search_event(
            &mut state,
            SearchEvent::Snapshot(stale)
        ));

        let same_revision = snapshot.clone();
        assert!(!apply_search_event(
            &mut state,
            SearchEvent::Snapshot(same_revision)
        ));

        let newer = SearchSnapshot {
            revision: Revision(2),
            ..snapshot
        };
        assert!(apply_search_event(&mut state, SearchEvent::Snapshot(newer)));
        assert_eq!(state.search.last_revision, Revision(2));
    }

    #[test]
    fn fake_action_channel_receives_execute_and_never_launches() {
        let mut state = ready_state("aurora");
        let (action_tx, action_rx) = mpsc::sync_channel(2);
        state.search_action_tx = Some(action_tx);
        assert!(state.apply_search_event(SearchUiEvent::Activate));
        let request = match action_rx.try_recv() {
            Ok(SearchActionCommand::Execute(request)) => request,
            other => panic!("expected Execute, got {other:?}"),
        };
        assert_eq!(request.action, SearchAction::Open);
        assert_eq!(request.id, ActionId(1));
        assert!(!state.flyout.is_open());
        let event = SearchActionEvent::Finished {
            id: request.id,
            action: SearchAction::Open,
            result: ActionResult::Done,
        };
        assert!(apply_action_event(&mut state, event));
        assert!(state.search.pending_action.is_none());
        assert!(action_rx.try_recv().is_err());
    }

    #[test]
    fn fake_clipboard_pins_and_settings_channels_route_without_workers() {
        let mut state = ready_state("plan");
        let (clip_tx, clip_rx) = mpsc::channel();
        state.clipboard_tx = Some(clip_tx);
        assert!(state.apply_search_event(SearchUiEvent::SelectAction(SearchActionKind::CopyPath)));
        match clip_rx.try_recv() {
            Ok(ClipboardWrite::Text(path)) => {
                assert!(path.ends_with("Project plan.docx"), "{path}");
            }
            other => panic!("expected clipboard text, got {other:?}"),
        }
        assert_eq!(state.search.notice.as_deref(), Some("Path copied"));

        let mut pinned = ready_state("aurora");
        let (pins_tx, pins_rx) = mpsc::channel();
        let (search_tx, search_rx) = mpsc::channel();
        pinned.pins_tx = Some(pins_tx);
        pinned.search_tx = Some(search_tx);
        assert!(
            pinned.apply_search_event(SearchUiEvent::SelectAction(SearchActionKind::PinToDock))
        );
        assert!(
            pins_rx.try_recv().is_ok(),
            "pin list reaches the existing relay"
        );
        assert!(
            matches!(search_rx.try_recv(), Ok(SearchCommand::SetPinnedApps(_))),
            "pins update the search corpus"
        );
        assert!(
            pinned
                .search
                .pinned
                .iter()
                .any(|id| id.as_str().ends_with("auroranotes.exe"))
        );

        let mut settings = ready_state("hyper");
        let (shell_tx, shell_rx) = mpsc::channel();
        settings.shell_tx = Some(shell_tx);
        assert!(settings.apply_search_event(SearchUiEvent::Activate));
        assert_eq!(shell_rx.try_recv(), Ok(ShellAction::OpenSettings));
    }

    #[test]
    fn fake_event_pump_delivers_events_without_spawning_search_workers() {
        let (events_tx, events_rx) = mpsc::channel::<SearchEvent>();
        let (done_tx, done_rx) = mpsc::channel();
        assert!(spawn_event_pump(
            "openotch-test-search-pump",
            events_rx,
            move |event| {
                let _ = done_tx.send(event);
            }
        ));
        let snapshot = fixture_snapshot_for(QueryId(1));
        events_tx
            .send(SearchEvent::Snapshot(snapshot.clone()))
            .expect("event queued");
        let delivered = done_rx
            .recv_timeout(std::time::Duration::from_secs(2))
            .expect("pump delivered the fake snapshot");
        assert_eq!(delivered, SearchEvent::Snapshot(snapshot));
        drop(events_tx);
        assert!(
            done_rx
                .recv_timeout(std::time::Duration::from_secs(2))
                .is_err(),
            "pump ends when the fake channel closes"
        );
    }

    #[test]
    fn catalog_snapshot_icon_buffers_are_not_cloned_into_search_apps() {
        let snapshot = CatalogSnapshot::default();
        let apps = search_apps(&snapshot.entries);
        assert!(apps.is_empty());
    }
}
