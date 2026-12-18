//! App-side bridge from the filename index worker into SearchService.
//!
//! Live builds lazily start `FileIndexService` when fast file indexing is
//! enabled, forward settings/rebuild/refresh commands, feed immutable snapshots
//! into `SearchService` and forward status to an app-level handler for the
//! settings page. Tests compile out the live worker; the mapping and event
//! forwarding helpers run against fake channels without any filesystem I/O.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use openotch_platform::search::index::{
    FileIndexEvent, FileIndexFeed, FileIndexSettings, IndexStatus,
};
use openotch_platform::search::{SearchCommand, SearchSettings};

use crate::search_host::SearchFeed;

/// App-level status listener used by the settings page in F11.
pub(crate) type IndexStatusSink = Arc<dyn Fn(IndexStatus) + Send + Sync>;

/// Map normalized persisted Search settings to the index worker settings.
///
/// User folders stay empty in the request so the live worker resolves the
/// default known folders itself; selected drives only apply when the hard
/// drive toggle is on.
#[must_use]
pub(crate) fn file_index_settings(settings: &SearchSettings) -> FileIndexSettings {
    let normalized = settings.clone().normalize();
    let drive_roots = if normalized.index_hard_drives {
        normalized
            .indexed_drives
            .iter()
            .map(PathBuf::from)
            .collect()
    } else {
        Vec::new()
    };
    FileIndexSettings {
        enabled: normalized.fast_file_index,
        user_folders: Vec::new(),
        drive_roots,
        extra_exclusions: normalized.extra_exclusions,
    }
    .normalize()
}

fn publish_status(
    latest: &Mutex<IndexStatus>,
    sink: Option<&IndexStatusSink>,
    status: IndexStatus,
) {
    let mut guard = latest
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if *guard == status {
        return;
    }
    *guard = status.clone();
    drop(guard);
    if let Some(sink) = sink {
        sink(status);
    }
}

/// Forward one index worker event into the search feed and status listener.
pub(crate) fn forward_index_event(
    feed: &SearchFeed,
    latest: &Mutex<IndexStatus>,
    sink: Option<&IndexStatusSink>,
    event: FileIndexEvent,
) {
    match event {
        FileIndexEvent::Snapshot(snapshot) => {
            feed.send(SearchCommand::SetIndex(FileIndexFeed::from_snapshot(
                &snapshot,
            )));
            publish_status(latest, sink, snapshot.status.clone());
        }
        FileIndexEvent::Status(status) => publish_status(latest, sink, status),
    }
}

#[cfg(not(test))]
mod live {
    use std::sync::mpsc::Sender;
    use std::sync::{Arc, Mutex, Weak};
    use std::thread;

    use openotch_platform::search::SearchSettings;
    use openotch_platform::search::index::{FileIndexCommand, FileIndexService};

    use super::{
        IndexStatus, IndexStatusSink, SearchFeed, file_index_settings, forward_index_event,
    };

    struct BridgeState {
        tx: Option<Sender<FileIndexCommand>>,
    }

    /// Live bridge that lazily starts the index worker when enabled.
    pub(crate) struct IndexBridge {
        inner: Mutex<BridgeState>,
        feed: SearchFeed,
        status_sink: Option<IndexStatusSink>,
        latest_status: Arc<Mutex<IndexStatus>>,
    }

    impl IndexBridge {
        /// Build an idle bridge; no worker starts until enabled settings apply.
        #[must_use]
        pub(crate) fn new(feed: SearchFeed, status_sink: Option<IndexStatusSink>) -> Arc<Self> {
            Arc::new(Self {
                inner: Mutex::new(BridgeState { tx: None }),
                feed,
                status_sink,
                latest_status: Arc::new(Mutex::new(IndexStatus::default())),
            })
        }

        /// Apply settings, lazily starting the worker the first time it is enabled.
        pub(crate) fn apply(self: &Arc<Self>, settings: &SearchSettings) {
            let file_settings = file_index_settings(settings);
            let mut guard = self
                .inner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if file_settings.enabled && guard.tx.is_none() {
                match FileIndexService::start() {
                    Ok((tx, rx)) => {
                        let weak: Weak<Self> = Arc::downgrade(self);
                        let spawned = thread::Builder::new()
                            .name(String::from("openotch-file-index-events"))
                            .spawn(move || {
                                for event in rx {
                                    let Some(bridge) = weak.upgrade() else {
                                        break;
                                    };
                                    forward_index_event(
                                        &bridge.feed,
                                        &bridge.latest_status,
                                        bridge.status_sink.as_ref(),
                                        event,
                                    );
                                }
                            });
                        if spawned.is_ok() {
                            guard.tx = Some(tx);
                        } else {
                            eprintln!("openotch: file index event pump unavailable");
                        }
                    }
                    Err(error) => {
                        eprintln!("openotch: file index worker unavailable: {error}");
                    }
                }
            }
            if let Some(tx) = guard.tx.clone() {
                // A stopped worker is a no-op; there is no retry channel here.
                let _ = tx.send(FileIndexCommand::ApplySettings(file_settings));
            }
        }
    }

    impl Drop for IndexBridge {
        fn drop(&mut self) {
            let tx = self
                .inner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .tx
                .take();
            if let Some(tx) = tx {
                // Best effort: dropping the sender also stops a blocked worker.
                let _ = tx.send(FileIndexCommand::Shutdown);
            }
        }
    }
}

#[cfg(not(test))]
pub(crate) use live::IndexBridge;

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::mpsc;
    use std::sync::{Arc, Mutex};

    use openotch_platform::search::index::{
        FileIndexEvent, FileIndexFeed, FileIndexSnapshot, IndexStatus,
    };
    use openotch_platform::search::{IndexPhase, SearchCommand, SearchFile, SearchSettings};

    use super::{file_index_settings, forward_index_event};
    use crate::search_host::SearchFeed;

    #[test]
    fn search_settings_map_to_index_settings_and_drives_follow_the_toggle() {
        let mut settings = SearchSettings {
            fast_file_index: true,
            index_hard_drives: false,
            indexed_drives: vec![String::from("C:\\"), String::from("d:\\")],
            extra_exclusions: vec![String::from("C:\\Openotch\\Secret")],
            ..SearchSettings::default()
        };
        let off = file_index_settings(&settings);
        assert!(off.enabled);
        assert!(off.user_folders.is_empty());
        assert!(off.drive_roots.is_empty());
        assert_eq!(
            off.extra_exclusions,
            vec![String::from("C:\\Openotch\\Secret")]
        );
        settings.index_hard_drives = true;
        let on = file_index_settings(&settings);
        assert_eq!(
            on.drive_roots,
            vec![PathBuf::from("c:\\"), PathBuf::from("d:\\")]
        );
        settings.fast_file_index = false;
        let disabled = file_index_settings(&settings);
        assert!(!disabled.enabled);
        assert_eq!(disabled.extra_exclusions, off.extra_exclusions);
    }

    #[test]
    fn snapshot_events_feed_search_and_forward_status_once() {
        let (search_tx, search_rx) = mpsc::channel();
        let feed = SearchFeed::new(search_tx);
        let latest = Mutex::new(IndexStatus::default());
        let seen: Arc<Mutex<Vec<IndexPhase>>> = Arc::new(Mutex::new(Vec::new()));
        let seen_sink = Arc::clone(&seen);
        let sink: super::IndexStatusSink = Arc::new(move |status: IndexStatus| {
            seen_sink
                .lock()
                .expect("status sink lock")
                .push(status.phase);
        });
        let status = IndexStatus {
            phase: IndexPhase::Idle,
            entries: 1,
            partial: false,
            stale: false,
            last_saved_unix: Some(42),
            watcher: Some(String::from("ReadDirectoryChangesW")),
        };
        let snapshot = Arc::new(FileIndexSnapshot {
            entries: Arc::from(vec![SearchFile::new(
                "Report.txt",
                r"C:\Openotch\Report.txt",
                false,
            )]),
            status: status.clone(),
            generation: 3,
        });
        forward_index_event(
            &feed,
            &latest,
            Some(&sink),
            FileIndexEvent::Status(status.clone()),
        );
        forward_index_event(
            &feed,
            &latest,
            Some(&sink),
            FileIndexEvent::Snapshot(snapshot),
        );
        match search_rx.try_recv() {
            Ok(SearchCommand::SetIndex(FileIndexFeed {
                entries,
                status: fed,
            })) => {
                assert_eq!(entries.len(), 1);
                assert_eq!(fed, status);
            }
            other => panic!("expected SetIndex feed, got {other:?}"),
        }
        assert!(
            search_rx.try_recv().is_err(),
            "one snapshot produces one feed update"
        );
        assert_eq!(
            *seen.lock().expect("seen lock"),
            vec![IndexPhase::Idle],
            "duplicate status from the snapshot is coalesced"
        );
        assert_eq!(latest.lock().expect("latest lock").entries, 1);
    }

    #[test]
    fn disabled_or_empty_snapshot_forwards_without_fake_files() {
        let (search_tx, search_rx) = mpsc::channel();
        let feed = SearchFeed::new(search_tx);
        let latest = Mutex::new(IndexStatus {
            phase: IndexPhase::Idle,
            entries: 4,
            ..IndexStatus::default()
        });
        let snapshot = Arc::new(FileIndexSnapshot::empty(IndexStatus::default(), 1));
        forward_index_event(&feed, &latest, None, FileIndexEvent::Snapshot(snapshot));
        match search_rx.try_recv() {
            Ok(SearchCommand::SetIndex(FileIndexFeed { entries, status })) => {
                assert!(entries.is_empty());
                assert_eq!(status.phase, IndexPhase::Disabled);
            }
            other => panic!("expected empty SetIndex, got {other:?}"),
        }
        assert_eq!(
            latest.lock().expect("latest lock").phase,
            IndexPhase::Disabled
        );
    }
}
