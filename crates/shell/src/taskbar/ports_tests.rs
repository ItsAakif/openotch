//! F5 port tests: catalog, recent files, pins and their poll wiring.

use std::collections::HashSet;
use std::sync::mpsc;

use openotch_platform::clock;
use openotch_platform::recent::{
    FIXTURE_NOW_UNIX_SECS, RecentCommand, RecentEntry, RecentEvent, RecentSnapshot,
};
use openotch_platform::search::{IconRef, SearchScope, fixture_snapshot};
use openotch_platform::taskbar::{
    AppId, CatalogCommand, CatalogEntry, CatalogEvent, CatalogLauncher, CatalogSnapshot, IconImage,
};
use openotch_ui::rune::Tx;

use super::flyout::{FlyoutKind, FlyoutState};
use super::geometry::Rect;
use super::model::{BarApps, BarCatalog, BarRecent, NEW_APP_WINDOW_SECS, is_new_app};
use super::{AppIconOrigin, BarState, State, lock_icon_book, poll};

fn base_state() -> BarState {
    BarState {
        visibility: State::Shown,
        apps: BarApps::fixture(),
        ..BarState::default()
    }
}

fn warm_clock(state: &mut BarState) {
    let (hour, minute, _) = clock::now_hms();
    state.set_clock(hour, minute);
    state.tray.requested = true;
}

fn tiny_image(fill: u8) -> IconImage {
    IconImage::new(2, 2, vec![fill; 16]).expect("2 x 2 RGBA")
}

#[test]
fn set_pins_sanitizes_reflags_snapshot_and_survives_apply() {
    let mut apps = BarApps::fixture();
    let id = apps.snapshot.apps[2].id.clone();
    let pins = vec![
        String::from("  "),
        format!(" {} ", id.as_str()),
        id.as_str().to_owned(),
        String::from("unknown-app"),
        String::from("bad\nid"),
    ];
    apps.set_pins(&pins);
    assert_eq!(
        apps.pin_ids(),
        vec![id.as_str().to_owned(), String::from("unknown-app")]
    );
    assert!(apps.is_pinned(&id));
    assert!(apps.snapshot.apps[2].pinned);
    assert!(
        !apps.snapshot.apps[1].pinned,
        "set_pins reflags entries to the persisted membership"
    );

    let snapshot = apps.snapshot.clone();
    apps.apply(snapshot);
    assert!(apps.is_pinned(&id));
    assert!(apps.snapshot.apps[2].pinned);
    assert_eq!(apps.pin_ids().len(), 2);
}

#[test]
fn bar_state_toggle_pin_persists_and_reports_stopped_channels() {
    let mut state = base_state();
    let id = state.apps.snapshot.apps[2].id.clone();
    assert!(state.toggle_pin(&id));
    assert!(state.apps.is_pinned(&id));
    assert!(
        state.notice.is_none(),
        "a headless run without pins_tx stays silent"
    );

    let (tx, rx) = mpsc::channel();
    state.pins_tx = Some(tx);
    state.notice = None;
    assert!(!state.toggle_pin(&id));
    assert_eq!(rx.try_recv(), Ok(Vec::<String>::new()));
    assert!(state.notice.is_none());

    assert!(state.toggle_pin(&id));
    assert_eq!(rx.try_recv(), Ok(vec![id.as_str().to_owned()]));
    drop(rx);
    assert!(!state.toggle_pin(&id));
    assert_eq!(
        state.notice.as_deref(),
        Some("Pinned apps could not be saved")
    );
}

#[test]
fn pinned_many_fixture_is_twenty_a_to_z_pinned_apps_aligned_with_the_catalog() {
    let apps = BarApps::fixture_pinned_many();
    let pinned = apps.pinned_indices();
    assert_eq!(pinned.len(), 20);
    let names: Vec<String> = pinned
        .iter()
        .filter_map(|&index| apps.snapshot.apps.get(index).map(|app| app.name.clone()))
        .collect();
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted, "A-Z pinned order");
    assert_eq!(names.first().map(String::as_str), Some("Alarms"));
    assert_eq!(names.last().map(String::as_str), Some("WordPad"));
    assert!(pinned.iter().all(|&index| apps.snapshot.apps[index].pinned));
    let catalog = BarApps::fixture_catalog();
    let photos = catalog
        .entries
        .iter()
        .find(|entry| entry.name == "Photos")
        .expect("Photos in catalog");
    assert!(
        apps.snapshot.apps.iter().any(|app| app.id == photos.id),
        "the pinned helper shares ids with the catalog for dedupe"
    );
    assert!(is_new_app(photos.installed_at, FIXTURE_NOW_UNIX_SECS));
}

#[test]
fn fixture_start_pin_lists_are_catalog_ids_and_sanitize_deterministically() {
    let catalog = BarApps::fixture_catalog();
    let pins = BarApps::fixture_start_pins();
    let expected: Vec<String> = catalog
        .entries
        .iter()
        .map(|entry| entry.id.as_str().to_owned())
        .collect();
    assert_eq!(pins, expected);
    let mut state = base_state();
    state.sync_start_pins(&pins);
    assert_eq!(state.start_pins.len(), 20);
    assert_eq!(state.search.start_pinned.len(), 20);
    assert_eq!(state.start_pin_ids(), pins);

    let base = BarApps::fixture_base_start_pins();
    assert_eq!(base.len(), 2);
    let apps = BarApps::fixture();
    assert!(
        base.iter()
            .all(|id| apps.snapshot.apps.iter().any(|app| app.id.as_str() == id))
    );
    assert!(
        base.iter()
            .all(|id| catalog.entries.iter().any(|entry| entry.id.as_str() == id))
    );
}

#[test]
fn is_new_app_uses_a_strict_seven_day_window_and_ignores_zero() {
    assert!(!is_new_app(0, FIXTURE_NOW_UNIX_SECS));
    assert!(!is_new_app(0, 0));
    let now = 1_800_000_000u64;
    assert!(is_new_app(now, now));
    assert!(is_new_app(now + 500, now), "a future install is new");
    assert!(is_new_app(now - (NEW_APP_WINDOW_SECS - 1), now));
    assert!(!is_new_app(now - NEW_APP_WINDOW_SECS, now));
    assert!(!is_new_app(now - NEW_APP_WINDOW_SECS - 1, now));
}

#[test]
fn catalog_fixture_is_twenty_sorted_apps_with_one_new() {
    let first = BarApps::fixture_catalog();
    let second = BarApps::fixture_catalog();
    assert_eq!(first, second);
    assert_eq!(first.entries.len(), 20);
    assert!(first.unavailable.is_none());

    let names: Vec<String> = first
        .entries
        .iter()
        .map(|entry| entry.name.to_lowercase())
        .collect();
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted, "fixture entries are A-Z");

    let ids: HashSet<&str> = first
        .entries
        .iter()
        .map(|entry| entry.id.as_str())
        .collect();
    assert_eq!(ids.len(), first.entries.len(), "fixture ids are unique");

    let new_entries: Vec<_> = first
        .entries
        .iter()
        .filter(|entry| is_new_app(entry.installed_at, FIXTURE_NOW_UNIX_SECS))
        .collect();
    assert_eq!(new_entries.len(), 1);
    assert_eq!(new_entries[0].name, "Photos");
    assert_eq!(
        new_entries[0].installed_at,
        FIXTURE_NOW_UNIX_SECS - 2 * 86_400
    );
    assert!(
        first
            .entries
            .iter()
            .all(|entry| entry.icon.is_some() && !entry.name.is_empty())
    );
    assert!(
        first
            .entries
            .iter()
            .any(|entry| matches!(entry.launcher, CatalogLauncher::Aumid(_)))
    );
    assert!(
        first
            .entries
            .iter()
            .any(|entry| matches!(entry.launcher, CatalogLauncher::Exe(_)))
    );
    assert!(
        first
            .entries
            .iter()
            .any(|entry| matches!(entry.launcher, CatalogLauncher::Shortcut(_)))
    );

    let catalog = BarCatalog::fixture();
    assert_eq!(catalog.snapshot, first);
    assert!(
        catalog
            .snapshot
            .entries
            .iter()
            .all(|entry| entry.icon.is_some()),
        "every catalog fixture entry keeps its artwork"
    );
    assert!(catalog.entry(0).is_some());
    assert!(catalog.entry(20).is_none());
    assert_eq!(catalog.search(""), (0..20).collect::<Vec<_>>());
    assert_eq!(
        catalog.search("note"),
        vec![10, 15],
        "Notepad and Sticky Notes keep A-Z order"
    );
    let first_id = first.entries[0].id.clone();
    assert_eq!(
        catalog
            .entry_by_id(&first_id)
            .map(|entry| entry.name.as_str()),
        Some(first.entries[0].name.as_str())
    );
    assert!(catalog.entry_by_id(&AppId::new("missing")).is_none());
}

#[test]
fn catalog_apply_keeps_every_entry_and_icons_beyond_the_old_prefix() {
    let mut state = base_state();
    let entries: Vec<_> = (0..70)
        .map(|index| CatalogEntry {
            id: AppId::new(format!("app-{index:02}")),
            name: format!("App {index:02}"),
            installed_at: 0,
            launcher: CatalogLauncher::Exe(std::path::PathBuf::from(r"C:\app.exe")),
            icon: Some(tiny_image(index as u8)),
        })
        .collect();
    let ids: Vec<AppId> = entries.iter().map(|entry| entry.id.clone()).collect();
    assert!(
        state.apply_catalog_event(CatalogEvent::Snapshot(CatalogSnapshot {
            entries,
            unavailable: None,
        }))
    );
    assert_eq!(state.catalog.snapshot.entries.len(), 70);
    assert_eq!(state.ensure_app_icons(&ids), 70, "every entry uploads once");
    assert_eq!(state.ensure_app_icons(&ids), 0, "no duplicate uploads");
    assert!(state.app_icon(&ids[0]).is_some());
    assert!(state.app_icon(&ids[63]).is_some());
    assert!(
        state.app_icon(&ids[69]).is_some(),
        "an entry past the retired 64-entry prefix still resolves its icon"
    );
    assert!(state.catalog.set_unavailable("catalog stopped"));
    assert!(!state.catalog.set_unavailable("catalog stopped"));
    assert_eq!(
        state.catalog.snapshot.unavailable.as_deref(),
        Some("catalog stopped")
    );
}

#[test]
fn recent_fixture_applies_and_uploads_only_eight_icons() {
    let fixture = BarRecent::fixture();
    assert_eq!(fixture.snapshot, RecentSnapshot::fixture());
    assert_eq!(fixture.snapshot.entries.len(), 6);
    assert!(!fixture.is_empty());

    let entries: Vec<_> = (0..10)
        .map(|index| RecentEntry {
            name: format!("File {index}"),
            path: std::path::PathBuf::from(format!(r"C:\Openotch\File {index}.txt")),
            used_unix_secs: 100 - index,
            icon: Some(tiny_image(index as u8)),
        })
        .collect();
    let mut recent = BarRecent::default();
    recent.apply(RecentSnapshot {
        entries,
        unavailable: None,
    });
    assert_eq!(
        recent.entry(0).map(|entry| entry.name.as_str()),
        Some("File 0")
    );
    assert!(recent.icon(0).is_some());
    assert!(recent.icon(7).is_some());
    assert!(recent.icon(8).is_none());
    assert!(recent.set_unavailable("recent failed"));
    assert_eq!(
        recent.snapshot.unavailable.as_deref(),
        Some("recent failed")
    );
}

#[test]
fn search_queries_use_start_scope_and_increasing_request_ids() {
    let mut state = base_state();
    let (tx, rx) = mpsc::channel();
    state.search_tx = Some(tx);
    assert!(
        state.apply_search_event(crate::search::SearchUiEvent::EditQuery(String::from(
            "note"
        )))
    );
    let first = match rx.try_recv() {
        Ok(openotch_platform::search::SearchCommand::Query(query)) => query,
        other => panic!("expected a query, got {other:?}"),
    };
    assert_eq!(first.scope, openotch_platform::search::SearchScope::Start);
    assert_eq!(first.text, "note");
    assert_eq!(first.request.0, 1);
    assert!(
        state.apply_search_event(crate::search::SearchUiEvent::EditQuery(String::from(
            "notes"
        )))
    );
    let second = match rx.try_recv() {
        Ok(openotch_platform::search::SearchCommand::Query(query)) => query,
        other => panic!("expected a second query, got {other:?}"),
    };
    assert_eq!(second.request.0, 2);
    assert_eq!(second.scope, openotch_platform::search::SearchScope::Start);
    assert!(rx.try_recv().is_err());
}

#[test]
fn launch_catalog_handles_missing_worker_busy_stopped_and_unknown() {
    let mut state = base_state();
    state.catalog = BarCatalog::fixture();
    let entry = state.catalog.snapshot.entries[0].clone();
    assert!(!state.launch_catalog(&entry.id));
    assert_eq!(
        state.notice.as_deref(),
        Some("Installed apps are unavailable in this run")
    );

    state.notice = None;
    assert!(!state.launch_catalog(&AppId::new("missing")));
    assert_eq!(
        state.notice.as_deref(),
        Some("This app is not in the installed catalog")
    );

    let (tx, rx) = mpsc::sync_channel(1);
    state.catalog_tx = Some(tx);
    state.notice = None;
    assert!(state.launch_catalog(&entry.id));
    assert!(state.notice.is_none());
    assert_eq!(
        rx.try_recv(),
        Ok(CatalogCommand::Launch {
            name: entry.name.clone(),
            launcher: entry.launcher.clone(),
        })
    );

    let (tx, rx) = mpsc::sync_channel(1);
    tx.send(CatalogCommand::Shutdown).expect("fill the queue");
    state.catalog_tx = Some(tx);
    assert!(!state.launch_catalog(&entry.id));
    assert_eq!(
        state.notice.as_deref(),
        Some("The installed app catalog is busy")
    );
    drop(rx);
    assert!(!state.launch_catalog(&entry.id));
    assert_eq!(
        state.notice.as_deref(),
        Some("The installed app catalog has stopped")
    );
}

#[test]
fn activate_recent_handles_missing_worker_busy_stopped_and_bad_index() {
    let mut state = base_state();
    state.recent = BarRecent::fixture();
    let path = state.recent.snapshot.entries[0].path.clone();
    assert!(!state.activate_recent(0));
    assert_eq!(
        state.notice.as_deref(),
        Some("Recent files are unavailable in this run")
    );
    assert!(!state.activate_recent(99));
    assert_eq!(
        state.notice.as_deref(),
        Some("That recent file is no longer available")
    );

    let (tx, rx) = mpsc::sync_channel(1);
    state.recent_tx = Some(tx);
    state.notice = None;
    assert!(state.activate_recent(0));
    assert_eq!(rx.try_recv(), Ok(RecentCommand::Open { path }));
    assert!(state.notice.is_none());

    let (tx, rx) = mpsc::sync_channel(1);
    tx.send(RecentCommand::Shutdown).expect("fill the queue");
    state.recent_tx = Some(tx);
    assert!(!state.activate_recent(0));
    assert_eq!(
        state.notice.as_deref(),
        Some("The recent-files worker is busy")
    );
    drop(rx);
    assert!(!state.activate_recent(0));
    assert_eq!(
        state.notice.as_deref(),
        Some("The recent-files worker has stopped")
    );
}

#[test]
fn catalog_and_recent_events_apply_snapshots_and_set_notices() {
    let mut state = base_state();
    let catalog = BarApps::fixture_catalog();
    assert!(state.apply_catalog_event(CatalogEvent::Snapshot(catalog.clone())));
    assert_eq!(state.catalog.snapshot, catalog);
    let first_id = state.catalog.snapshot.entries[0].id.clone();
    assert_eq!(state.ensure_app_icons(std::slice::from_ref(&first_id)), 1);
    assert!(state.app_icon(&first_id).is_some());
    assert!(state.apply_catalog_event(CatalogEvent::Failed(String::from(
        "Windows could not open Alarm"
    ))));
    assert_eq!(
        state.notice.as_deref(),
        Some("Windows could not open Alarm")
    );
    assert!(
        !state.apply_catalog_event(CatalogEvent::Failed(String::from(
            "Windows could not open Alarm"
        )))
    );

    let recent = RecentSnapshot::fixture();
    assert!(state.apply_recent_event(RecentEvent::Snapshot(recent.clone())));
    assert_eq!(state.recent.snapshot, recent);
    assert!(state.apply_recent_event(RecentEvent::Failed(String::from(
        "Windows could not open Plan.pdf"
    ))));
    assert_eq!(
        state.notice.as_deref(),
        Some("Windows could not open Plan.pdf")
    );
}

#[test]
fn visible_poll_updates_the_stored_clock_on_the_first_reading() {
    let mut state = base_state();
    state.tray.requested = true;
    assert_eq!(state.now_unix_secs, FIXTURE_NOW_UNIX_SECS);
    let mut tx = Tx::default();
    let before = clock::now_unix_secs();
    let _ = poll(&mut state, 0.0, &mut tx);
    let after = clock::now_unix_secs();
    assert!(
        state.now_unix_secs >= before && state.now_unix_secs <= after,
        "poll stored the live clock: {} not in {before}..={after}",
        state.now_unix_secs
    );
    let stored = state.now_unix_secs;
    let minute = state.clock_hhmm;
    let _ = poll(&mut state, 0.0, &mut tx);
    if state.clock_hhmm == minute {
        assert_eq!(state.now_unix_secs, stored, "same minute keeps the value");
    } else {
        assert!(
            state.now_unix_secs >= stored && state.now_unix_secs <= clock::now_unix_secs(),
            "a minute rollover may advance the stored clock: {} from {stored}",
            state.now_unix_secs
        );
    }
    let current = state.now_unix_secs;
    assert!(!state.set_now_unix_secs(current));
    assert!(state.set_now_unix_secs(stored + 60));
}

#[test]
fn hidden_poll_clears_catalog_and_recent_requested_flags() {
    let mut state = base_state();
    state.visibility = State::Off;
    state.catalog.requested = true;
    state.recent.requested = true;
    let mut tx = Tx::default();
    assert!(!poll(&mut state, 0.0, &mut tx));
    assert!(!state.catalog.requested);
    assert!(!state.recent.requested);
}

#[test]
fn visible_poll_requests_catalog_and_recent_once_per_showing() {
    let (catalog_tx, catalog_rx) = mpsc::sync_channel(2);
    let (recent_tx, recent_rx) = mpsc::sync_channel(2);
    let mut state = base_state();
    warm_clock(&mut state);
    state.catalog_tx = Some(catalog_tx);
    state.recent_tx = Some(recent_tx);
    let mut tx = Tx::default();
    let _ = poll(&mut state, 0.0, &mut tx);
    assert_eq!(catalog_rx.try_recv(), Ok(CatalogCommand::Refresh));
    assert_eq!(recent_rx.try_recv(), Ok(RecentCommand::Refresh));
    assert!(state.catalog.requested);
    assert!(state.recent.requested);

    let _ = poll(&mut state, 0.0, &mut tx);
    assert!(catalog_rx.try_recv().is_err(), "one refresh per showing");
    assert!(recent_rx.try_recv().is_err(), "one refresh per showing");
}

#[test]
fn a_full_catalog_queue_leaves_the_flag_false_for_the_next_wake() {
    let (catalog_tx, catalog_rx) = mpsc::sync_channel(1);
    catalog_tx
        .send(CatalogCommand::Shutdown)
        .expect("fill the bounded queue");
    let (recent_tx, _recent_rx) = mpsc::sync_channel(2);
    let mut state = base_state();
    warm_clock(&mut state);
    state.catalog_tx = Some(catalog_tx);
    state.recent_tx = Some(recent_tx);
    let mut tx = Tx::default();
    let _ = poll(&mut state, 0.0, &mut tx);
    assert!(!state.catalog.requested, "a full queue retries next wake");
    assert!(state.recent.requested);
    assert_eq!(catalog_rx.try_recv(), Ok(CatalogCommand::Shutdown));

    let _ = poll(&mut state, 0.0, &mut tx);
    assert!(state.catalog.requested);
    assert_eq!(catalog_rx.try_recv(), Ok(CatalogCommand::Refresh));
}

#[test]
fn visible_poll_without_workers_sets_honest_unavailable_states_on_primary() {
    let mut state = base_state();
    warm_clock(&mut state);
    let mut tx = Tx::default();
    assert!(poll(&mut state, 0.0, &mut tx));
    assert_eq!(
        state.catalog.snapshot.unavailable.as_deref(),
        Some("Installed apps are unavailable in this run")
    );
    assert_eq!(
        state.recent.snapshot.unavailable.as_deref(),
        Some("Recent files are unavailable in this run")
    );
    assert!(state.catalog.requested);
    assert!(state.recent.requested);
    assert!(!poll(&mut state, 0.0, &mut tx), "steady state is not dirty");

    let mut other = base_state();
    other.is_primary = false;
    other.catalog = BarCatalog::default();
    other.recent = BarRecent::default();
    warm_clock(&mut other);
    assert!(!poll(&mut other, 0.0, &mut tx));
    assert!(other.catalog.error.is_none());
    assert!(other.recent.error.is_none());
}

#[test]
fn unified_icon_cache_prefers_roster_art_and_ensures_start_catalog_by_id() {
    let mut state = base_state();
    state.catalog = BarCatalog::fixture();
    state.sync_app_icons();
    let shared = state
        .apps
        .snapshot
        .apps
        .iter()
        .find(|app| app.icon.is_some())
        .map(|app| app.id.clone())
        .expect("fixture app with an icon");
    assert!(state.has_app_icon(&shared));
    {
        let book = lock_icon_book(&state.icon_book);
        assert_eq!(book.origin(&shared), Some(AppIconOrigin::Roster));
        assert_eq!(book.roster_len(), 5, "five fixture roster apps carry icons");
        assert!(book.catalog_len() >= 20);
    }
    state.flyout = FlyoutState::open(FlyoutKind::Start, Rect::new(0.0, 0.0, 10.0, 10.0));
    let uploads = state.ensure_surface_icons();
    assert!(uploads > 0, "opening Start uploads catalog icons");
    for entry in &state.catalog.snapshot.entries {
        assert!(
            state.app_icon(&entry.id).is_some(),
            "catalog row {} resolves an icon by id",
            entry.name
        );
    }
    assert_eq!(
        state.ensure_surface_icons(),
        0,
        "one upload per AppId per surface"
    );
}

#[test]
fn start_search_app_hit_icons_ensure_by_app_id() {
    let snapshot = fixture_snapshot(SearchScope::Start, "notes", FIXTURE_NOW_UNIX_SECS);
    let hit_id = snapshot
        .sections
        .iter()
        .flat_map(|section| &section.hits)
        .find_map(|hit| match &hit.icon {
            IconRef::App(id) => Some(id.clone()),
            _ => None,
        })
        .expect("fixture app hit");
    let mut state = BarState::default();
    let entries = vec![CatalogEntry {
        id: hit_id.clone(),
        name: String::from("Aurora Notes"),
        installed_at: 0,
        launcher: CatalogLauncher::Exe(std::path::PathBuf::from(
            r"C:\Openotch\Apps\AuroraNotes.exe",
        )),
        icon: Some(tiny_image(9)),
    }];
    assert!(
        state.apply_catalog_event(CatalogEvent::Snapshot(CatalogSnapshot {
            entries,
            unavailable: None,
        }))
    );
    assert!(
        !state.has_app_icon(&hit_id),
        "catalog icons stay lazy until a surface needs them"
    );
    state.flyout = FlyoutState::open(FlyoutKind::Start, Rect::new(0.0, 0.0, 10.0, 10.0));
    state.set_search_text("notes");
    assert!(state.apply_search_snapshot(snapshot));
    assert!(
        state.has_app_icon(&hit_id),
        "Start search app hit resolves the shared icon"
    );
    assert_eq!(state.ensure_surface_icons(), 0);
}
