//! One process-wide stack of shared live services and their combined fan-outs.
//!
//! The notch and the optional bottom bar read the same taskbar, media, audio,
//! brightness, radio, notification, catalog and recent workers. Each worker
//! runs once per process; one fan-out thread per stream applies every event to
//! the notch overlay and to any live bar surfaces. Tray streams reach only the
//! primary bar surface, app snapshots are filtered per display, and catalog
//! and recent snapshots also feed the single search corpus so HyperSearch gets
//! installed apps and recent files even while the bar is off.

use std::sync::mpsc::{Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex};

#[cfg(not(test))]
use openotch_platform::audio::AudioService;
use openotch_platform::audio::{AudioCommand, AudioSnapshot};
#[cfg(not(test))]
use openotch_platform::brightness::BrightnessService;
use openotch_platform::brightness::{BrightnessCommand, BrightnessSnapshot};
#[cfg(not(test))]
use openotch_platform::media::MediaService;
use openotch_platform::media::{MediaCommand, MediaSnapshot};
#[cfg(not(test))]
use openotch_platform::notifications::NotificationService;
use openotch_platform::notifications::{NotificationCommand, NotificationSnapshot};
#[cfg(not(test))]
use openotch_platform::radios::RadioService;
use openotch_platform::radios::{RadioCommand, RadioSnapshot};
#[cfg(not(test))]
use openotch_platform::recent::RecentService;
use openotch_platform::recent::{RecentCommand, RecentEvent};
#[cfg(not(test))]
use openotch_platform::taskbar::CatalogService;
use openotch_platform::taskbar::{
    AppsCommand, AppsEvent, AppsSnapshot, CatalogCommand, CatalogEvent,
};
use openotch_shell::NotchState;
use openotch_shell::taskbar as bar;
use openotch_shell::taskbar::SharedAppIconBook;
use openotch_ui::rune::OverlayHandle;

use crate::bar_set::{SurfaceEntry, lock};
use crate::search_host::{SearchFeed, SearchHost, feed_catalog, feed_recent};

/// Command senders and shared handles for the one process-wide service stack.
///
/// The notch state and the bar workers both clone their senders from here, so
/// closing and reopening the bar never starts or stops a shared worker.
#[derive(Clone, Default)]
pub(crate) struct LiveServiceChannels {
    pub(crate) apps_tx: Option<SyncSender<AppsCommand>>,
    pub(crate) catalog_tx: Option<SyncSender<CatalogCommand>>,
    pub(crate) recent_tx: Option<SyncSender<RecentCommand>>,
    pub(crate) audio_tx: Option<Sender<AudioCommand>>,
    pub(crate) radios_tx: Option<Sender<RadioCommand>>,
    pub(crate) notifications_tx: Option<Sender<NotificationCommand>>,
    pub(crate) brightness_tx: Option<Sender<BrightnessCommand>>,
    pub(crate) media_tx: Option<Sender<MediaCommand>>,
    /// The one app roster the fan-out replaces and the bar surfaces read.
    pub(crate) roster: Arc<Mutex<AppsSnapshot>>,
    /// The one bar surface registry the fan-out updates and the set reconciles.
    pub(crate) surfaces: Arc<Mutex<Vec<SurfaceEntry>>>,
}

/// Event receivers held until the notch overlay exists.
#[derive(Default)]
struct LiveReceivers {
    apps: Option<Receiver<AppsEvent>>,
    media: Option<Receiver<MediaSnapshot>>,
    audio: Option<Receiver<AudioSnapshot>>,
    brightness: Option<Receiver<BrightnessSnapshot>>,
    radios: Option<Receiver<RadioSnapshot>>,
    notifications: Option<Receiver<NotificationSnapshot>>,
    catalog: Option<Receiver<CatalogEvent>>,
    recent: Option<Receiver<RecentEvent>>,
}

/// The single shared service stack owned by the live composition root.
pub(crate) struct LiveServices {
    channels: Arc<LiveServiceChannels>,
    icon_book: SharedAppIconBook,
    feed: Arc<Mutex<SearchFeed>>,
    receivers: LiveReceivers,
}

impl LiveServices {
    /// Start the shared workers, or adopt inert test defaults in the test binary.
    pub(crate) fn start() -> Self {
        let icon_book = SharedAppIconBook::default();
        #[cfg(not(test))]
        let (channels, receivers) = start_live_workers();
        #[cfg(test)]
        let (channels, receivers) = (LiveServiceChannels::default(), LiveReceivers::default());
        Self {
            channels: Arc::new(channels),
            feed: Arc::new(Mutex::new(SearchFeed::without_commands(Arc::clone(
                &icon_book,
            )))),
            icon_book,
            receivers,
        }
    }

    /// Test-only stack around fake channels; starts no worker or fan-out.
    #[cfg(test)]
    pub(crate) fn with_channels(channels: LiveServiceChannels) -> Self {
        let icon_book = SharedAppIconBook::default();
        Self {
            channels: Arc::new(channels),
            feed: Arc::new(Mutex::new(SearchFeed::without_commands(Arc::clone(
                &icon_book,
            )))),
            icon_book,
            receivers: LiveReceivers::default(),
        }
    }

    /// The sender clones and shared handles for notch state and bar workers.
    pub(crate) fn channels(&self) -> LiveServiceChannels {
        (*self.channels).clone()
    }

    /// The shared raw app icon book used by the bar, search and preview hosts.
    pub(crate) fn icon_book(&self) -> SharedAppIconBook {
        Arc::clone(&self.icon_book)
    }

    /// Point the catalog and recent fan-outs at the search corpus and seed it.
    ///
    /// The catalog sender is installed into the host's refresh slot once here;
    /// no bar worker or search stub ever replaces it afterwards.
    pub(crate) fn install_search_host(&self, host: &SearchHost) {
        *lock(&self.feed) = host.feed();
        host.catalog_refresh
            .install(self.channels.catalog_tx.clone());
        // One scan each seeds the search corpus at launch. A full or closed
        // queue drops this best-effort kick; the next bar or search request
        // asks again.
        let _ = host.catalog_refresh.refresh();
        if let Some(tx) = &self.channels.recent_tx {
            let _ = tx.try_send(RecentCommand::Refresh);
        }
    }

    /// Start one combined fan-out per stream once the notch overlay exists.
    pub(crate) fn attach_overlay(&mut self, overlay: OverlayHandle<NotchState>) {
        // Every fan-out keeps a channel clone so the shared workers live for
        // the whole process, even after this struct drops at the end of setup.
        let keepalive = Arc::clone(&self.channels);
        let surfaces = Arc::clone(&self.channels.surfaces);
        let roster = Arc::clone(&self.channels.roster);
        let feed = Arc::clone(&self.feed);
        if let Some(events) = self.receivers.apps.take() {
            let overlay = overlay.clone();
            let notch = move |event: AppsEvent| {
                overlay.update(move |state, _| state.apps.apply_event(event));
            };
            spawn_apps_fanout(
                notch,
                events,
                Arc::clone(&surfaces),
                Arc::clone(&roster),
                Arc::clone(&self.icon_book),
                Arc::clone(&keepalive),
            );
        }
        if let Some(snapshots) = self.receivers.media.take() {
            let overlay = overlay.clone();
            let notch = move |snapshot: MediaSnapshot| {
                overlay.update(move |state, _| {
                    state.apply_media(snapshot);
                });
            };
            spawn_shared_tray_fanout(
                "openotch-media-fanout",
                notch,
                snapshots,
                Arc::clone(&surfaces),
                |state: &mut bar::BarState, snapshot: MediaSnapshot| {
                    state.tray.apply_media(snapshot);
                },
                Arc::clone(&keepalive),
            );
        }
        if let Some(snapshots) = self.receivers.audio.take() {
            let overlay = overlay.clone();
            let notch = move |snapshot: AudioSnapshot| {
                overlay.update(move |state, _| {
                    state.audio.apply(snapshot);
                });
            };
            spawn_shared_tray_fanout(
                "openotch-audio-fanout",
                notch,
                snapshots,
                Arc::clone(&surfaces),
                |state: &mut bar::BarState, snapshot: AudioSnapshot| {
                    state.tray.audio = snapshot;
                },
                Arc::clone(&keepalive),
            );
        }
        if let Some(snapshots) = self.receivers.brightness.take() {
            let overlay = overlay.clone();
            let notch = move |snapshot: BrightnessSnapshot| {
                overlay.update(move |state, _| {
                    state.brightness = snapshot;
                });
            };
            spawn_shared_tray_fanout(
                "openotch-brightness-fanout",
                notch,
                snapshots,
                Arc::clone(&surfaces),
                |state: &mut bar::BarState, snapshot: BrightnessSnapshot| {
                    state.tray.brightness = snapshot;
                },
                Arc::clone(&keepalive),
            );
        }
        if let Some(snapshots) = self.receivers.radios.take() {
            let overlay = overlay.clone();
            let notch = move |snapshot: RadioSnapshot| {
                overlay.update(move |state, _| {
                    state.radios = snapshot;
                });
            };
            spawn_shared_tray_fanout(
                "openotch-radios-fanout",
                notch,
                snapshots,
                Arc::clone(&surfaces),
                |state: &mut bar::BarState, snapshot: RadioSnapshot| {
                    state.apply_radio_snapshot(snapshot);
                },
                Arc::clone(&keepalive),
            );
        }
        if let Some(snapshots) = self.receivers.notifications.take() {
            let overlay = overlay.clone();
            let notch = move |snapshot: NotificationSnapshot| {
                overlay.update(move |state, _| {
                    state.apply_notifications(snapshot);
                });
            };
            spawn_shared_tray_fanout(
                "openotch-notifications-fanout",
                notch,
                snapshots,
                Arc::clone(&surfaces),
                |state: &mut bar::BarState, snapshot: NotificationSnapshot| {
                    state.tray.notifications = snapshot;
                },
                Arc::clone(&keepalive),
            );
        }
        if let Some(events) = self.receivers.catalog.take() {
            spawn_catalog_fanout(
                events,
                Arc::clone(&feed),
                Arc::clone(&surfaces),
                Arc::clone(&keepalive),
            );
        }
        if let Some(events) = self.receivers.recent.take() {
            spawn_recent_fanout(
                events,
                Arc::clone(&feed),
                Arc::clone(&surfaces),
                Arc::clone(&keepalive),
            );
        }
    }
}

/// Start every shared worker once and collect its event receiver.
#[cfg(not(test))]
fn start_live_workers() -> (LiveServiceChannels, LiveReceivers) {
    let mut channels = LiveServiceChannels::default();
    let mut receivers = LiveReceivers::default();
    match openotch_platform::taskbar::spawn() {
        Ok((tx, rx)) => {
            channels.apps_tx = Some(tx);
            receivers.apps = Some(rx);
        }
        Err(error) => eprintln!("openotch: app worker unavailable: {error}"),
    }
    match CatalogService::start() {
        Ok((tx, rx)) => {
            channels.catalog_tx = Some(tx);
            receivers.catalog = Some(rx);
        }
        Err(error) => eprintln!("openotch: catalog worker unavailable: {error}"),
    }
    match RecentService::start() {
        Ok((tx, rx)) => {
            channels.recent_tx = Some(tx);
            receivers.recent = Some(rx);
        }
        Err(error) => eprintln!("openotch: recent-files worker unavailable: {error}"),
    }
    match AudioService::start() {
        Ok((tx, rx)) => {
            channels.audio_tx = Some(tx);
            receivers.audio = Some(rx);
        }
        Err(error) => eprintln!("openotch: audio service unavailable: {error}"),
    }
    match RadioService::start() {
        Ok((tx, rx)) => {
            channels.radios_tx = Some(tx);
            receivers.radios = Some(rx);
        }
        Err(error) => eprintln!("openotch: radio service unavailable: {error}"),
    }
    match NotificationService::start() {
        Ok((tx, rx)) => {
            channels.notifications_tx = Some(tx);
            receivers.notifications = Some(rx);
        }
        Err(error) => eprintln!("openotch: notification service unavailable: {error}"),
    }
    match BrightnessService::start() {
        Ok((tx, rx)) => {
            channels.brightness_tx = Some(tx);
            receivers.brightness = Some(rx);
        }
        Err(error) => eprintln!("openotch: brightness service unavailable: {error}"),
    }
    match MediaService::start() {
        Ok((tx, rx)) => {
            channels.media_tx = Some(tx);
            receivers.media = Some(rx);
        }
        Err(error) => eprintln!("openotch: media service unavailable: {error}"),
    }
    (channels, receivers)
}

/// One app event to the notch and every bar surface, filtered per display.
///
/// A snapshot replaces the shared roster and icon book once, then each surface
/// receives its own monitor-filtered copy; other events reach every surface.
fn spawn_apps_fanout<N, K>(
    notch: N,
    events: Receiver<AppsEvent>,
    surfaces: Arc<Mutex<Vec<SurfaceEntry>>>,
    roster: Arc<Mutex<AppsSnapshot>>,
    icon_book: SharedAppIconBook,
    keepalive: K,
) where
    N: Fn(AppsEvent) + Send + 'static,
    K: Send + 'static,
{
    let spawned = std::thread::Builder::new()
        .name(String::from("openotch-apps-fanout"))
        .spawn(move || {
            let _keepalive = keepalive;
            for event in events {
                notch(event.clone());
                match event {
                    AppsEvent::Snapshot(snapshot) => {
                        *lock(&roster) = snapshot.clone();
                        {
                            let mut book = lock(&icon_book);
                            let _ = book.apply_roster(&snapshot);
                        }
                        for entry in lock(&surfaces).iter() {
                            let filtered = bar::filter_snapshot(&snapshot, &entry.name);
                            entry.surface.update_state(Box::new(move |state| {
                                state.apply_apps_snapshot(filtered);
                            }));
                        }
                    }
                    other => {
                        for entry in lock(&surfaces).iter() {
                            let event = other.clone();
                            entry.surface.update_state(Box::new(move |state| {
                                state.apps.apply_event(event);
                            }));
                        }
                    }
                }
            }
        });
    if let Err(error) = spawned {
        eprintln!("openotch: app fan-out unavailable: {error}");
    }
}

/// One read-only tray snapshot to the notch and every primary bar surface.
fn spawn_shared_tray_fanout<T, N, F, K>(
    name: &'static str,
    notch: N,
    snapshots: Receiver<T>,
    surfaces: Arc<Mutex<Vec<SurfaceEntry>>>,
    apply: F,
    keepalive: K,
) where
    T: Clone + Send + 'static,
    N: Fn(T) + Send + 'static,
    F: Fn(&mut bar::BarState, T) + Send + Sync + 'static,
    K: Send + 'static,
{
    let apply = Arc::new(apply);
    let spawned = std::thread::Builder::new()
        .name(String::from(name))
        .spawn(move || {
            let _keepalive = keepalive;
            for snapshot in snapshots {
                notch(snapshot.clone());
                for entry in lock(&surfaces).iter().filter(|entry| entry.primary) {
                    let apply = Arc::clone(&apply);
                    let snapshot = snapshot.clone();
                    entry
                        .surface
                        .update_state(Box::new(move |state| apply(state, snapshot)));
                }
            }
        });
    if let Err(error) = spawned {
        eprintln!("openotch: {name} unavailable: {error}");
    }
}

/// One catalog event to the search corpus and every primary bar surface.
fn spawn_catalog_fanout<K>(
    events: Receiver<CatalogEvent>,
    feed: Arc<Mutex<SearchFeed>>,
    surfaces: Arc<Mutex<Vec<SurfaceEntry>>>,
    keepalive: K,
) where
    K: Send + 'static,
{
    let spawned = std::thread::Builder::new()
        .name(String::from("openotch-catalog-fanout"))
        .spawn(move || {
            let _keepalive = keepalive;
            for event in events {
                if let CatalogEvent::Snapshot(snapshot) = &event {
                    let feed = lock(&feed).clone();
                    feed_catalog(&feed, &snapshot.entries);
                }
                for entry in lock(&surfaces).iter().filter(|entry| entry.primary) {
                    let event = event.clone();
                    entry.surface.update_state(Box::new(move |state| {
                        state.apply_catalog_event(event);
                    }));
                }
            }
        });
    if let Err(error) = spawned {
        eprintln!("openotch: catalog fan-out unavailable: {error}");
    }
}

/// One recent-files event to the search corpus and every primary bar surface.
fn spawn_recent_fanout<K>(
    events: Receiver<RecentEvent>,
    feed: Arc<Mutex<SearchFeed>>,
    surfaces: Arc<Mutex<Vec<SurfaceEntry>>>,
    keepalive: K,
) where
    K: Send + 'static,
{
    let spawned = std::thread::Builder::new()
        .name(String::from("openotch-recent-fanout"))
        .spawn(move || {
            let _keepalive = keepalive;
            for event in events {
                if let RecentEvent::Snapshot(snapshot) = &event {
                    let feed = lock(&feed).clone();
                    feed_recent(&feed, &snapshot.entries);
                }
                for entry in lock(&surfaces).iter().filter(|entry| entry.primary) {
                    let event = event.clone();
                    entry.surface.update_state(Box::new(move |state| {
                        state.apply_recent_event(event);
                    }));
                }
            }
        });
    if let Err(error) = spawned {
        eprintln!("openotch: recent fan-out unavailable: {error}");
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use openotch_platform::recent::{RecentEntry, RecentSnapshot};
    use openotch_platform::search::SearchCommand;
    use openotch_platform::taskbar::{
        AppEntry, AppId, AppWindow, CatalogEntry, CatalogLauncher, CatalogSnapshot, IconImage,
    };
    use openotch_shell::taskbar::AppIconOrigin;

    use super::*;
    use crate::bar_workers::BarWorkers;

    fn surface(name: &str, primary: bool, state: Arc<Mutex<bar::BarState>>) -> SurfaceEntry {
        SurfaceEntry::test_entry_on(name, primary, state)
    }

    fn wait_until(mut ready: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(2);
        while !ready() {
            assert!(
                Instant::now() < deadline,
                "the fan-out did not reach its sink in time"
            );
            std::thread::yield_now();
        }
    }

    #[test]
    fn apps_snapshot_reaches_notch_roster_icon_book_and_filtered_surfaces() {
        let notch = Arc::new(Mutex::new(NotchState::default()));
        let notch_sink = Arc::clone(&notch);
        let notch_apply = move |event: AppsEvent| {
            lock(&notch_sink).apps.apply_event(event);
        };
        let primary = Arc::new(Mutex::new(bar::BarState::default()));
        let secondary = Arc::new(Mutex::new(bar::BarState::default()));
        let surfaces = Arc::new(Mutex::new(vec![
            surface("\\\\.\\display1", true, Arc::clone(&primary)),
            surface("\\\\.\\display2", false, Arc::clone(&secondary)),
        ]));
        let roster = Arc::new(Mutex::new(AppsSnapshot::default()));
        let icon_book = SharedAppIconBook::default();
        let (tx, rx) = mpsc::sync_channel(4);
        spawn_apps_fanout(
            notch_apply,
            rx,
            Arc::clone(&surfaces),
            Arc::clone(&roster),
            Arc::clone(&icon_book),
            (),
        );
        let notes = AppId::new("notes");
        let snapshot = AppsSnapshot {
            apps: vec![
                AppEntry {
                    id: notes.clone(),
                    name: String::from("Notes"),
                    pinned: false,
                    running: true,
                    foreground: true,
                    windows: vec![AppWindow {
                        hwnd: 1,
                        title: String::from("Notes"),
                        monitor: String::from("\\\\.\\display1"),
                        minimized: false,
                    }],
                    icon: IconImage::new(1, 1, vec![9u8, 8, 7, 255]),
                },
                AppEntry {
                    id: AppId::new("calc"),
                    name: String::from("Calculator"),
                    pinned: false,
                    running: true,
                    foreground: false,
                    windows: vec![AppWindow {
                        hwnd: 2,
                        title: String::from("Calculator"),
                        monitor: String::from("\\\\.\\display2"),
                        minimized: false,
                    }],
                    icon: None,
                },
            ],
            generated_at: 7,
            unavailable: None,
        };
        tx.send(AppsEvent::Snapshot(snapshot))
            .expect("send apps snapshot");
        wait_until(|| {
            lock(&notch).apps.snapshot.generated_at == 7
                && lock(&primary).apps.snapshot.generated_at == 7
                && lock(&secondary).apps.snapshot.generated_at == 7
        });
        let notch_ids: Vec<AppId> = lock(&notch)
            .apps
            .snapshot
            .apps
            .iter()
            .map(|app| app.id.clone())
            .collect();
        assert_eq!(notch_ids.len(), 2, "the notch receives the whole roster");
        let primary_ids: Vec<AppId> = lock(&primary)
            .apps
            .snapshot
            .apps
            .iter()
            .map(|app| app.id.clone())
            .collect();
        assert_eq!(
            primary_ids,
            vec![notes.clone()],
            "display1 keeps only its own app"
        );
        let secondary_ids: Vec<AppId> = lock(&secondary)
            .apps
            .snapshot
            .apps
            .iter()
            .map(|app| app.id.clone())
            .collect();
        assert_eq!(
            secondary_ids,
            vec![AppId::new("calc")],
            "display2 keeps only its own app"
        );
        assert_eq!(
            lock(&roster).generated_at,
            7,
            "the shared roster is replaced once"
        );
        assert_eq!(
            lock(&icon_book).origin(&notes),
            Some(AppIconOrigin::Roster),
            "the shared icon book receives the roster icons"
        );
    }

    #[test]
    fn audio_snapshot_reaches_notch_and_only_primary_bar_surfaces() {
        let notch = Arc::new(Mutex::new(NotchState::default()));
        let notch_sink = Arc::clone(&notch);
        let notch_apply = move |snapshot: AudioSnapshot| {
            lock(&notch_sink).audio.apply(snapshot);
        };
        let primary = Arc::new(Mutex::new(bar::BarState::default()));
        let secondary = Arc::new(Mutex::new(bar::BarState::default()));
        let surfaces = Arc::new(Mutex::new(vec![
            surface("primary", true, Arc::clone(&primary)),
            surface("secondary", false, Arc::clone(&secondary)),
        ]));
        let (tx, rx) = mpsc::channel();
        spawn_shared_tray_fanout(
            "openotch-test-audio",
            notch_apply,
            rx,
            surfaces,
            |state: &mut bar::BarState, snapshot: AudioSnapshot| state.tray.audio = snapshot,
            (),
        );
        let snapshot = AudioSnapshot {
            volume_percent: 37,
            muted: true,
            available: true,
            output_name: Some(String::from("Speakers")),
        };
        tx.send(snapshot.clone()).expect("send audio snapshot");
        wait_until(|| {
            lock(&notch).audio.volume_percent == 37 && lock(&primary).tray.audio == snapshot
        });
        assert!(lock(&notch).audio.muted, "the notch applies the snapshot");
        assert_eq!(lock(&primary).tray.audio, snapshot);
        assert_eq!(
            lock(&secondary).tray.audio,
            AudioSnapshot::default(),
            "a secondary surface never receives tray snapshots"
        );
    }

    #[test]
    fn catalog_snapshot_feeds_search_once_and_updates_primary_surface() {
        let (search_tx, search_rx) = mpsc::channel();
        let icon_book = SharedAppIconBook::default();
        let feed = Arc::new(Mutex::new(SearchFeed::new(search_tx, icon_book)));
        let primary = Arc::new(Mutex::new(bar::BarState::default()));
        let secondary = Arc::new(Mutex::new(bar::BarState::default()));
        let surfaces = Arc::new(Mutex::new(vec![
            surface("primary", true, Arc::clone(&primary)),
            surface("secondary", false, Arc::clone(&secondary)),
        ]));
        let (tx, rx) = mpsc::sync_channel(4);
        spawn_catalog_fanout(rx, feed, surfaces, ());
        let snapshot = CatalogSnapshot {
            entries: vec![CatalogEntry {
                id: AppId::new("notes"),
                name: String::from("Notes"),
                installed_at: 0,
                launcher: CatalogLauncher::Aumid(String::from("Notes")),
                icon: None,
            }],
            unavailable: None,
        };
        tx.send(CatalogEvent::Snapshot(snapshot.clone()))
            .expect("send catalog snapshot");
        let command = search_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("catalog snapshot feeds the search corpus");
        match command {
            SearchCommand::SetApps(apps) => {
                assert_eq!(apps.len(), 1, "one catalog entry reaches the corpus");
                assert_eq!(apps[0].id, AppId::new("notes"));
            }
            other => panic!("unexpected search command: {other:?}"),
        }
        assert!(
            search_rx.try_recv().is_err(),
            "the snapshot feeds the corpus once"
        );
        wait_until(|| lock(&primary).catalog.snapshot == snapshot);
        assert!(
            lock(&secondary).catalog.snapshot.entries.is_empty(),
            "a secondary surface never receives catalog snapshots"
        );
    }

    #[test]
    fn recent_snapshot_feeds_search_once_and_updates_primary_surface() {
        let (search_tx, search_rx) = mpsc::channel();
        let icon_book = SharedAppIconBook::default();
        let feed = Arc::new(Mutex::new(SearchFeed::new(search_tx, icon_book)));
        let primary = Arc::new(Mutex::new(bar::BarState::default()));
        let secondary = Arc::new(Mutex::new(bar::BarState::default()));
        let surfaces = Arc::new(Mutex::new(vec![
            surface("primary", true, Arc::clone(&primary)),
            surface("secondary", false, Arc::clone(&secondary)),
        ]));
        let (tx, rx) = mpsc::sync_channel(4);
        spawn_recent_fanout(rx, feed, surfaces, ());
        let snapshot = RecentSnapshot {
            entries: vec![RecentEntry {
                name: String::from("notes.txt"),
                path: PathBuf::from("C:/notes.txt"),
                used_unix_secs: 12,
                icon: None,
            }],
            unavailable: None,
        };
        tx.send(RecentEvent::Snapshot(snapshot.clone()))
            .expect("send recent snapshot");
        let command = search_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("recent snapshot feeds the search corpus");
        match command {
            SearchCommand::SetRecentFiles(files) => {
                assert_eq!(files.len(), 1, "one recent file reaches the corpus");
            }
            other => panic!("unexpected search command: {other:?}"),
        }
        assert!(
            search_rx.try_recv().is_err(),
            "the snapshot feeds the corpus once"
        );
        wait_until(|| lock(&primary).recent.snapshot == snapshot);
        assert!(
            lock(&secondary).recent.snapshot.entries.is_empty(),
            "a secondary surface never receives recent snapshots"
        );
    }

    #[test]
    fn bar_workers_start_uses_shared_channels_instead_of_spawning() {
        let surfaces = Arc::new(Mutex::new(Vec::new()));
        let roster = Arc::new(Mutex::new(AppsSnapshot::default()));
        let (apps_tx, apps_rx) = mpsc::sync_channel(4);
        let (catalog_tx, catalog_rx) = mpsc::sync_channel(4);
        let (recent_tx, recent_rx) = mpsc::sync_channel(4);
        let (audio_tx, audio_rx) = mpsc::channel();
        let (radios_tx, radios_rx) = mpsc::channel();
        let (notifications_tx, notifications_rx) = mpsc::channel();
        let (brightness_tx, brightness_rx) = mpsc::channel();
        let (media_tx, media_rx) = mpsc::channel();
        let channels = LiveServiceChannels {
            apps_tx: Some(apps_tx),
            catalog_tx: Some(catalog_tx),
            recent_tx: Some(recent_tx),
            audio_tx: Some(audio_tx),
            radios_tx: Some(radios_tx),
            notifications_tx: Some(notifications_tx),
            brightness_tx: Some(brightness_tx),
            media_tx: Some(media_tx),
            roster: Arc::clone(&roster),
            surfaces: Arc::clone(&surfaces),
        };
        let (pin_tx, _pin_rx) = mpsc::channel();
        let (start_pin_tx, _start_pin_rx) = mpsc::channel();
        let workers = BarWorkers::start(
            surfaces,
            Arc::new(Mutex::new(Vec::new())),
            pin_tx,
            Arc::new(Mutex::new(Vec::new())),
            start_pin_tx,
            None,
            SearchHost::default(),
            Some(channels),
        );
        workers
            .apps_tx
            .as_ref()
            .expect("shared apps sender")
            .try_send(AppsCommand::Refresh)
            .expect("apps command queued");
        assert_eq!(apps_rx.try_recv(), Ok(AppsCommand::Refresh));
        workers
            .catalog_tx
            .as_ref()
            .expect("shared catalog sender")
            .try_send(CatalogCommand::Refresh)
            .expect("catalog command queued");
        assert_eq!(catalog_rx.try_recv(), Ok(CatalogCommand::Refresh));
        workers
            .recent_tx
            .as_ref()
            .expect("shared recent sender")
            .try_send(RecentCommand::Refresh)
            .expect("recent command queued");
        assert_eq!(recent_rx.try_recv(), Ok(RecentCommand::Refresh));
        workers
            .audio_tx
            .as_ref()
            .expect("shared audio sender")
            .send(AudioCommand::Refresh)
            .expect("audio command queued");
        assert_eq!(audio_rx.try_recv(), Ok(AudioCommand::Refresh));
        workers
            .radios_tx
            .as_ref()
            .expect("shared radios sender")
            .send(RadioCommand::Refresh)
            .expect("radios command queued");
        assert_eq!(radios_rx.try_recv(), Ok(RadioCommand::Refresh));
        workers
            .notifications_tx
            .as_ref()
            .expect("shared notifications sender")
            .send(NotificationCommand::Refresh)
            .expect("notifications command queued");
        assert_eq!(
            notifications_rx.try_recv(),
            Ok(NotificationCommand::Refresh)
        );
        workers
            .brightness_tx
            .as_ref()
            .expect("shared brightness sender")
            .send(BrightnessCommand::Refresh)
            .expect("brightness command queued");
        assert_eq!(brightness_rx.try_recv(), Ok(BrightnessCommand::Refresh));
        workers
            .media_tx
            .as_ref()
            .expect("shared media sender")
            .send(MediaCommand::Refresh)
            .expect("media command queued");
        assert_eq!(media_rx.try_recv(), Ok(MediaCommand::Refresh));
    }

    #[test]
    fn bar_workers_without_shared_services_start_no_os_worker_channels() {
        let (pin_tx, _pin_rx) = mpsc::channel();
        let (start_pin_tx, _start_pin_rx) = mpsc::channel();
        let workers = BarWorkers::start(
            Arc::new(Mutex::new(Vec::new())),
            Arc::new(Mutex::new(Vec::new())),
            pin_tx,
            Arc::new(Mutex::new(Vec::new())),
            start_pin_tx,
            None,
            SearchHost::default(),
            None,
        );
        assert!(workers.apps_tx.is_none());
        assert!(workers.catalog_tx.is_none());
        assert!(workers.recent_tx.is_none());
        assert!(workers.audio_tx.is_none());
        assert!(workers.radios_tx.is_none());
        assert!(workers.notifications_tx.is_none());
        assert!(workers.brightness_tx.is_none());
        assert!(workers.media_tx.is_none());
        assert!(workers.power_tx.is_none());
        assert!(workers.network_tx.is_none());
        assert!(workers.wifi_tx.is_none());
        assert!(workers.bluetooth_tx.is_none());
        assert!(workers.tray_overflow_tx.is_none());
        assert!(workers.app_menu_tx.is_none());
    }
}
