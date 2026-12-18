//! Search index page tests: rows, checklists, exclusions, rebuild and status.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};

use openotch_platform::clock::format_unix_minute;
use openotch_platform::hotkey::HotkeyRegistration;
use openotch_platform::search::index::DEFAULT_EXCLUDED_COMPONENTS;
use openotch_platform::search::{
    FixedDrive, FolderPick, IndexPhase, IndexStatus, MAX_EXTRA_EXCLUSIONS, SearchSettings,
    fixture_drive,
};
use openotch_ui::rune::{ElementInfo, Env, Runtime};
use openotch_ui::tokens;

use super::pages::{self, Page};
use super::state::SettingsWindowState;
use super::{
    DriveListReply, PickFolderReply, SCENES, SearchIndex, SearchSettingsApplier, app_spec, search,
    view,
};
use crate::config::Settings;

/// Recording applier with configurable drive and folder-picker replies.
struct FakeIndexApplier {
    applied: Mutex<Vec<SearchSettings>>,
    rebuilds: Mutex<Vec<SearchSettings>>,
    watch_calls: Mutex<Vec<bool>>,
    refreshes: AtomicUsize,
    drive_calls: AtomicUsize,
    pick_calls: AtomicUsize,
    drives_reply: Mutex<Result<Vec<FixedDrive>, String>>,
    hold_drives: Mutex<Option<Sender<DriveListReply>>>,
    defer_drives: AtomicUsize,
    defer_pick: AtomicUsize,
    hold_pick: Mutex<Option<Sender<PickFolderReply>>>,
    pick_replies: Mutex<VecDeque<Result<FolderPick, String>>>,
    status: Mutex<Option<IndexStatus>>,
}

impl FakeIndexApplier {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            applied: Mutex::new(Vec::new()),
            rebuilds: Mutex::new(Vec::new()),
            watch_calls: Mutex::new(Vec::new()),
            refreshes: AtomicUsize::new(0),
            drive_calls: AtomicUsize::new(0),
            pick_calls: AtomicUsize::new(0),
            drives_reply: Mutex::new(Ok(Vec::new())),
            hold_drives: Mutex::new(None),
            defer_drives: AtomicUsize::new(0),
            defer_pick: AtomicUsize::new(0),
            hold_pick: Mutex::new(None),
            pick_replies: Mutex::new(VecDeque::new()),
            status: Mutex::new(None),
        })
    }

    fn with_drives(self: Arc<Self>, drives: Vec<FixedDrive>) -> Arc<Self> {
        *self.drives_reply.lock().expect("drives reply") = Ok(drives);
        self
    }

    fn with_drive_error(self: Arc<Self>, reason: &str) -> Arc<Self> {
        *self.drives_reply.lock().expect("drives reply") = Err(reason.to_owned());
        self
    }

    fn with_status(self: Arc<Self>, status: IndexStatus) -> Arc<Self> {
        *self.status.lock().expect("status") = Some(status);
        self
    }

    fn defer_drives(self: &Arc<Self>) {
        self.defer_drives.store(1, Ordering::SeqCst);
    }

    fn release_drives(&self, drives: Vec<FixedDrive>) {
        *self.drives_reply.lock().expect("drives reply") = Ok(drives);
        if let Some(tx) = self.hold_drives.lock().expect("hold drives").take() {
            let reply = self.drives_reply.lock().expect("drives reply").clone();
            let _ = tx.send(reply);
        }
    }

    fn defer_pick(&self) {
        self.defer_pick.store(1, Ordering::SeqCst);
    }

    fn release_pick(&self, reply: Result<FolderPick, String>) {
        if let Some(tx) = self.hold_pick.lock().expect("hold pick").take() {
            let _ = tx.send(reply);
        }
    }

    fn push_pick(&self, reply: Result<FolderPick, String>) {
        self.pick_replies
            .lock()
            .expect("pick replies")
            .push_back(reply);
    }

    fn last_applied(&self) -> Option<SearchSettings> {
        self.applied.lock().expect("applied").last().cloned()
    }

    fn applied_count(&self) -> usize {
        self.applied.lock().expect("applied").len()
    }

    fn rebuild_count(&self) -> usize {
        self.rebuilds.lock().expect("rebuilds").len()
    }

    fn watch_calls(&self) -> Vec<bool> {
        self.watch_calls.lock().expect("watch").clone()
    }

    fn refreshes(&self) -> usize {
        self.refreshes.load(Ordering::SeqCst)
    }

    fn drive_calls(&self) -> usize {
        self.drive_calls.load(Ordering::SeqCst)
    }

    fn pick_calls(&self) -> usize {
        self.pick_calls.load(Ordering::SeqCst)
    }
}

impl SearchSettingsApplier for FakeIndexApplier {
    fn apply(&self, settings: &SearchSettings) -> HotkeyRegistration {
        self.applied.lock().expect("applied").push(settings.clone());
        HotkeyRegistration::Disabled
    }

    fn list_drives(&self, reply: Sender<DriveListReply>) {
        self.drive_calls.fetch_add(1, Ordering::SeqCst);
        let reply_value = self.drives_reply.lock().expect("drives reply").clone();
        if self.defer_drives.swap(0, Ordering::SeqCst) == 1 {
            *self.hold_drives.lock().expect("hold drives") = Some(reply);
            let _ = reply_value;
            return;
        }
        let _ = reply.send(reply_value);
    }

    fn pick_folder(&self, reply: Sender<PickFolderReply>) {
        self.pick_calls.fetch_add(1, Ordering::SeqCst);
        let outcome = self
            .pick_replies
            .lock()
            .expect("pick replies")
            .pop_front()
            .unwrap_or(Ok(FolderPick::Cancelled));
        if self.defer_pick.swap(0, Ordering::SeqCst) == 1 {
            *self.hold_pick.lock().expect("hold pick") = Some(reply);
            return;
        }
        let _ = reply.send(outcome);
    }

    fn rebuild_index(&self, settings: &SearchSettings) {
        self.rebuilds
            .lock()
            .expect("rebuilds")
            .push(settings.clone());
    }

    fn index_status(&self) -> Option<IndexStatus> {
        self.status.lock().expect("status").clone()
    }

    fn watch_index_status(&self, watching: bool) {
        self.watch_calls.lock().expect("watch").push(watching);
    }

    fn refresh_index_status(&self) {
        self.refreshes.fetch_add(1, Ordering::SeqCst);
    }
}

fn fixture_drives() -> Vec<FixedDrive> {
    vec![
        fixture_drive('c', "Windows", true),
        fixture_drive('d', "Projects", true),
        fixture_drive('e', "Archive", false),
    ]
}

fn element(rt: &Runtime<SettingsWindowState>, key: &str) -> ElementInfo {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("{key} lays out"))
}

fn has_text(rt: &Runtime<SettingsWindowState>, wanted: &str) -> bool {
    rt.elements()
        .iter()
        .any(|element| element.text.as_deref() == Some(wanted))
}

fn has_text_containing(rt: &Runtime<SettingsWindowState>, needle: &str) -> bool {
    rt.elements().iter().any(|element| {
        element
            .text
            .as_deref()
            .is_some_and(|text| text.contains(needle))
    })
}

fn render(state: SettingsWindowState) -> Runtime<SettingsWindowState> {
    let mut rt = Runtime::new(
        state,
        view,
        (tokens::SETTINGS_WIDTH, tokens::SETTINGS_HEIGHT),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    rt
}

fn app_render(state: SettingsWindowState) -> Runtime<SettingsWindowState> {
    let mut rt = openotch_ui::rune::App::new(app_spec())
        .init(move || state)
        .headless_runtime(
            (tokens::SETTINGS_WIDTH, tokens::SETTINGS_HEIGHT),
            Env::new(true, 1.0),
        );
    rt.frame(0.0);
    rt
}

fn press(rt: &mut Runtime<SettingsWindowState>, key: &str) {
    let target = key.to_owned();
    rt.update(move |_state, tx| {
        tx.scroll_into_view(&target);
    });
    rt.frame(0.5);
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.5);
}

fn index_state(fake: &Arc<FakeIndexApplier>) -> SettingsWindowState {
    SettingsWindowState {
        page: Page::SearchIndex,
        search_applier: Some(fake.clone()),
        detected_drives: fixture_drives(),
        drives_loaded: true,
        ..SettingsWindowState::default()
    }
}

#[test]
fn search_index_page_has_every_row_and_control() {
    let fake = FakeIndexApplier::new();
    let rt = render(SettingsWindowState {
        page: Page::SearchIndex,
        search_applier: Some(fake),
        detected_drives: fixture_drives(),
        drives_loaded: true,
        search_settings: SearchSettings {
            fast_file_index: true,
            index_hard_drives: true,
            indexed_drives: vec![String::from("c:\\")],
            extra_exclusions: vec![String::from(r"C:\Openotch\Cache")],
            ..SearchSettings::default()
        },
        index_status: IndexStatus {
            phase: IndexPhase::Idle,
            entries: 42,
            ..IndexStatus::default()
        },
        ..SettingsWindowState::default()
    });
    for row in [
        "settings-row-fast-index",
        "settings-row-hard-drives",
        "settings-row-drives",
        "settings-row-drive-c",
        "settings-row-drive-d",
        "settings-row-drive-e",
        "settings-row-windows-content",
        "settings-row-network-cloud",
        "settings-row-excluded-names",
        "settings-row-excluded-folders",
        "settings-row-exclusion-0",
        "settings-row-index-status",
        "settings-row-rebuild",
    ] {
        assert!(rt.find(row).is_some(), "Search index page has {row}");
    }
    let fast = element(&rt, "search-fast-index-toggle");
    assert_eq!(fast.role, "switch");
    assert_eq!(fast.label.as_deref(), Some("Fast file search index"));
    assert!(fast.focusable);
    let hard = element(&rt, "search-hard-drives-toggle");
    assert_eq!(hard.label.as_deref(), Some("Index local hard drives"));
    assert!(hard.focusable);

    let drive_c = element(&rt, "settings-row-drive-c");
    assert_eq!(drive_c.role, "checkbox");
    assert_eq!(drive_c.label.as_deref(), Some("Index drive C: Windows"));
    assert!(drive_c.focusable);
    assert!(
        rt.find("search-drive-check-c").is_some(),
        "the c: checkbox mark shows selected"
    );
    let drive_d = element(&rt, "settings-row-drive-d");
    assert_eq!(drive_d.role, "checkbox");
    assert_eq!(drive_d.label.as_deref(), Some("Index drive D: Projects"));
    assert!(drive_d.focusable);
    assert!(
        rt.find("search-drive-check-d").is_none(),
        "the d: checkbox is unchecked"
    );
    let drive_e = element(&rt, "settings-row-drive-e");
    assert!(!drive_e.focusable, "an unavailable drive cannot be chosen");
    assert!(rt.find("search-drive-check-e").is_none());

    let add = element(&rt, "settings-add-folder");
    assert_eq!(add.role, "button");
    assert_eq!(add.label.as_deref(), Some("Add folder"));
    assert!(add.focusable);
    let remove = element(&rt, "search-exclusion-remove-0");
    assert_eq!(remove.role, "button");
    assert_eq!(remove.label.as_deref(), Some(r"Remove C:\Openotch\Cache"));
    assert!(remove.focusable);
    let rebuild = element(&rt, "search-rebuild-index");
    assert_eq!(rebuild.role, "button");
    assert_eq!(rebuild.label.as_deref(), Some("Rebuild index"));
    assert!(rebuild.focusable);

    let content = element(&rt, "search-windows-content-toggle");
    assert_eq!(content.role, "switch");
    assert!(content.label.as_deref() == Some("Use Windows Search index for content and filters"));
    assert!(!content.focusable, "Windows Search content is disabled");
    assert!(has_text_containing(&rt, "Not built in this round"));
    let cloud = element(&rt, "search-network-cloud-toggle");
    assert_eq!(cloud.label.as_deref(), Some("Network and cloud folders"));
    assert!(
        !cloud.focusable,
        "network and cloud is deferred and disabled"
    );
    assert!(has_text_containing(&rt, "Deferred:"));

    let status = element(&rt, "settings-value-index-status");
    assert_eq!(status.text.as_deref(), Some("Up to date"));
    assert!(!has_text_containing(&rt, "Limited"), "not partial");
    let summary = element(&rt, "settings-value-excluded-names");
    let summary = summary.text.as_deref().expect("summary text");
    for name in DEFAULT_EXCLUDED_COMPONENTS {
        assert!(summary.contains(name), "summary lists {name}");
    }
}

#[test]
fn fast_index_and_hard_drives_toggles_write_through_writer_and_applier() {
    let (tx, rx) = mpsc::channel();
    let fake = FakeIndexApplier::new();
    let mut state = index_state(&fake);
    state.settings_tx = Some(tx);
    let mut rt = app_render(state);

    press(&mut rt, "search-fast-index-toggle");
    assert!(!rt.state.search_settings.fast_file_index);
    let written: Settings = rx.try_recv().expect("fast index toggle persists");
    assert!(!written.search.fast_file_index);
    assert_eq!(
        fake.last_applied().map(|settings| settings.fast_file_index),
        Some(false)
    );
    assert!(rx.try_recv().is_err(), "one press writes one Settings");

    // With the fast index off the hard-drive gate is disabled and inert.
    press(&mut rt, "search-hard-drives-toggle");
    assert!(!rt.state.search_settings.index_hard_drives);
    assert!(
        rx.try_recv().is_err(),
        "a disabled hard-drive gate writes nothing"
    );
    let applies = fake.applied_count();

    press(&mut rt, "search-fast-index-toggle");
    assert!(rt.state.search_settings.fast_file_index);
    assert!(rx.try_recv().is_ok());
    assert_eq!(fake.applied_count(), applies + 1);

    press(&mut rt, "search-hard-drives-toggle");
    assert!(rt.state.search_settings.index_hard_drives);
    assert_eq!(
        rt.state.search_settings.indexed_drives,
        vec!["c:\\", "d:\\"],
        "first enable selects every detected available drive"
    );
    let written: Settings = rx.try_recv().expect("hard-drive toggle persists");
    assert!(written.search.index_hard_drives);
    assert_eq!(written.search.indexed_drives, vec!["c:\\", "d:\\"]);
    assert_eq!(
        fake.last_applied().map(|settings| settings.indexed_drives),
        Some(vec![String::from("c:\\"), String::from("d:\\")])
    );
    assert!(rx.try_recv().is_err());

    press(&mut rt, "search-hard-drives-toggle");
    assert!(!rt.state.search_settings.index_hard_drives);
    assert_eq!(
        rt.state.search_settings.indexed_drives,
        vec!["c:\\", "d:\\"],
        "turning the gate off keeps the saved selection"
    );
    assert!(rx.try_recv().is_ok());
}

#[test]
fn first_enable_with_pending_drives_defaults_when_the_list_arrives() {
    let (tx, rx) = mpsc::channel();
    let fake = FakeIndexApplier::new();
    fake.defer_drives();
    let mut state = index_state(&fake);
    state.detected_drives = Vec::new();
    state.drives_loaded = false;
    state.settings_tx = Some(tx);
    let mut rt = app_render(state);
    assert_eq!(fake.drive_calls(), 1, "mounting the page requests drives");
    assert!(has_text_containing(&rt, "Reading fixed drives"));

    press(&mut rt, "search-hard-drives-toggle");
    assert!(rt.state.search_settings.index_hard_drives);
    assert!(
        rt.state.search_settings.indexed_drives.is_empty(),
        "drives have not settled yet"
    );
    let first: Settings = rx.try_recv().expect("toggle persists right away");
    assert!(first.search.index_hard_drives);

    fake.release_drives(fixture_drives());
    rt.frame(1.0);
    assert_eq!(rt.state.detected_drives.len(), 3);
    assert_eq!(
        rt.state.search_settings.indexed_drives,
        vec!["c:\\", "d:\\"],
        "the pending first-enable default selects available drives"
    );
    let second: Settings = rx.try_recv().expect("default selection persists once");
    assert_eq!(second.search.indexed_drives, vec!["c:\\", "d:\\"]);
    assert!(rx.try_recv().is_err(), "no duplicate writes");
}

#[test]
fn drive_list_requests_retry_after_leave_and_after_error() {
    let fake = FakeIndexApplier::new().with_drives(fixture_drives());
    fake.defer_drives();
    let mut state = SettingsWindowState {
        search_applier: Some(fake.clone()),
        ..SettingsWindowState::default()
    };
    state.select_page(Page::SearchIndex);
    assert_eq!(fake.drive_calls(), 1, "mounting requests drives once");
    assert!(state.drives_pending.is_some());
    state.select_page(Page::General);
    assert!(
        state.drives_pending.is_none(),
        "leaving drops the pending reply"
    );
    state.select_page(Page::SearchIndex);
    assert_eq!(
        fake.drive_calls(),
        2,
        "returning retries a drive list abandoned while loading"
    );
    assert!(state.settle_drives(), "the retried request settles");
    assert_eq!(state.detected_drives.len(), 3);
    assert!(state.drives_error.is_none());

    let failing = FakeIndexApplier::new().with_drive_error("access denied");
    let mut failed = SettingsWindowState {
        page: Page::General,
        search_applier: Some(failing.clone()),
        ..SettingsWindowState::default()
    };
    failed.select_page(Page::SearchIndex);
    assert!(failed.settle_drives(), "the failure settles");
    assert_eq!(failed.drives_error.as_deref(), Some("access denied"));
    assert!(!failed.drives_loaded, "a failed list is not marked loaded");
    failed.select_page(Page::General);
    failed.select_page(Page::SearchIndex);
    assert_eq!(
        failing.drive_calls(),
        2,
        "remounting retries after a failure"
    );
    assert!(
        failed.drives_error.is_none(),
        "retry clears the stale error"
    );
    assert!(failed.drives_pending.is_some());
}

#[test]
fn unchecking_and_rechecking_drive_updates_indexed_drives() {
    let (tx, rx) = mpsc::channel();
    let fake = FakeIndexApplier::new();
    let mut state = index_state(&fake);
    state.settings_tx = Some(tx);
    state.search_settings = SearchSettings {
        index_hard_drives: true,
        indexed_drives: vec![String::from("c:\\"), String::from("d:\\")],
        ..SearchSettings::default()
    };
    let mut rt = app_render(state);

    press(&mut rt, "settings-row-drive-d");
    assert_eq!(rt.state.search_settings.indexed_drives, vec!["c:\\"]);
    let written: Settings = rx.try_recv().expect("unchecking persists");
    assert_eq!(written.search.indexed_drives, vec!["c:\\"]);
    assert_eq!(
        fake.last_applied().map(|settings| settings.indexed_drives),
        Some(vec![String::from("c:\\")])
    );
    assert!(rx.try_recv().is_err());

    press(&mut rt, "settings-row-drive-c");
    assert!(rt.state.search_settings.indexed_drives.is_empty());
    assert!(rx.try_recv().is_ok());

    press(&mut rt, "settings-row-drive-d");
    assert_eq!(rt.state.search_settings.indexed_drives, vec!["d:\\"]);
    assert!(rx.try_recv().is_ok());

    // The unavailable drive row takes no press.
    let writes = fake.applied_count();
    press(&mut rt, "settings-row-drive-e");
    assert_eq!(
        rt.state.search_settings.indexed_drives,
        vec!["d:\\"],
        "unavailable drives cannot be selected"
    );
    assert!(rx.try_recv().is_err());
    assert_eq!(fake.applied_count(), writes);
}

#[test]
fn add_folder_appends_sanitized_path_and_cancel_or_error_leaves_list() {
    let (tx, rx) = mpsc::channel();
    let fake = FakeIndexApplier::new();
    let mut state = index_state(&fake);
    state.settings_tx = Some(tx);
    let mut rt = app_render(state);

    fake.push_pick(Ok(FolderPick::Picked(String::from("C:/Openotch/Archive/"))));
    press(&mut rt, "settings-add-folder");
    assert_eq!(
        rt.state.search_settings.extra_exclusions,
        vec![r"C:\Openotch\Archive"]
    );
    let written: Settings = rx.try_recv().expect("picked folder persists");
    assert_eq!(
        written.search.extra_exclusions,
        vec![r"C:\Openotch\Archive"]
    );
    assert_eq!(
        fake.last_applied()
            .map(|settings| settings.extra_exclusions),
        Some(vec![String::from(r"C:\Openotch\Archive")])
    );
    assert_eq!(fake.pick_calls(), 1);
    assert!(rx.try_recv().is_err());

    fake.push_pick(Ok(FolderPick::Cancelled));
    press(&mut rt, "settings-add-folder");
    assert_eq!(
        rt.state.search_settings.extra_exclusions,
        vec![r"C:\Openotch\Archive"],
        "cancel leaves the exclusion list unchanged"
    );
    assert!(rx.try_recv().is_err(), "cancel writes nothing");
    assert_eq!(fake.pick_calls(), 2);
    assert!(rt.state.pick_error.is_none());

    fake.push_pick(Err(String::from(
        "The chosen folder does not exist or cannot be read",
    )));
    press(&mut rt, "settings-add-folder");
    assert_eq!(
        rt.state.search_settings.extra_exclusions,
        vec![r"C:\Openotch\Archive"]
    );
    assert!(rx.try_recv().is_err(), "a picker error writes nothing");
    rt.frame(0.0);
    assert!(has_text_containing(
        &rt,
        "Could not add folder: The chosen folder does not exist"
    ));
}

#[test]
fn cancelling_the_folder_picker_requests_a_repaint() {
    let fake = FakeIndexApplier::new();
    fake.defer_pick();
    let mut state = index_state(&fake);
    assert!(state.begin_pick_folder());
    assert!(state.pick_pending.is_some());
    fake.release_pick(Ok(FolderPick::Cancelled));
    assert!(
        state.settle_pick(),
        "clearing the pending picker re-enables Add folder, so the view must repaint"
    );
    assert!(state.pick_pending.is_none());
    assert!(state.pick_error.is_none());
}

#[test]
fn add_folder_rejects_invalid_duplicate_and_over_cap_paths() {
    let (tx, rx) = mpsc::channel();
    let fake = FakeIndexApplier::new();
    let mut state = index_state(&fake);
    state.settings_tx = Some(tx);
    let mut rt = app_render(state);

    for invalid in [
        "relative\\folder",
        "C:\\Openotch\\..\\Secret",
        "C:\\Bad\u{0007}Name",
    ] {
        fake.push_pick(Ok(FolderPick::Picked(String::from(invalid))));
        press(&mut rt, "settings-add-folder");
        assert!(
            rt.state.search_settings.extra_exclusions.is_empty(),
            "{invalid:?} is rejected"
        );
        assert!(rt.state.pick_error.is_some(), "{invalid:?} explains why");
        assert!(rx.try_recv().is_err(), "a rejected path writes nothing");
    }

    fake.push_pick(Ok(FolderPick::Picked(String::from(r"C:\Openotch\Archive"))));
    press(&mut rt, "settings-add-folder");
    assert_eq!(rt.state.search_settings.extra_exclusions.len(), 1);
    let _ = rx.try_recv();

    fake.push_pick(Ok(FolderPick::Picked(String::from(
        r"c:\openotch\archive\\",
    ))));
    press(&mut rt, "settings-add-folder");
    assert_eq!(
        rt.state.search_settings.extra_exclusions,
        vec![r"C:\Openotch\Archive"],
        "a duplicate folder is rejected case-insensitively"
    );
    assert!(has_text_containing(&rt, "already excluded"));
    assert!(rx.try_recv().is_err());

    // A full list rejects the next pick without growing past the cap.
    let full: Vec<String> = (0..MAX_EXTRA_EXCLUSIONS)
        .map(|index| format!(r"C:\Openotch\Ex{index}"))
        .collect();
    rt.update(|state, _tx| {
        state.search_settings.extra_exclusions = full.clone();
        state.pick_error = None;
    });
    rt.frame(0.0);
    fake.push_pick(Ok(FolderPick::Picked(String::from(
        r"C:\Openotch\Overflow",
    ))));
    press(&mut rt, "settings-add-folder");
    assert_eq!(
        rt.state.search_settings.extra_exclusions.len(),
        MAX_EXTRA_EXCLUSIONS
    );
    assert!(has_text_containing(&rt, "at most 128 folders"));
    assert!(rx.try_recv().is_err());
}

#[test]
fn remove_exclusion_removes_the_item_and_persists() {
    let (tx, rx) = mpsc::channel();
    let fake = FakeIndexApplier::new();
    let mut state = index_state(&fake);
    state.settings_tx = Some(tx);
    state.search_settings.extra_exclusions = vec![String::from(r"C:\One"), String::from(r"C:\Two")];
    let mut rt = app_render(state);

    press(&mut rt, "search-exclusion-remove-0");
    assert_eq!(rt.state.search_settings.extra_exclusions, vec![r"C:\Two"]);
    let written: Settings = rx.try_recv().expect("remove persists");
    assert_eq!(written.search.extra_exclusions, vec![r"C:\Two"]);
    assert_eq!(
        fake.last_applied()
            .map(|settings| settings.extra_exclusions),
        Some(vec![String::from(r"C:\Two")])
    );

    press(&mut rt, "search-exclusion-remove-0");
    assert!(rt.state.search_settings.extra_exclusions.is_empty());
    assert!(rx.try_recv().is_ok());
    assert!(
        !rt.state.remove_exclusion(0),
        "an empty list ignores removal"
    );
    assert!(rx.try_recv().is_err());
}

#[test]
fn rebuild_action_reaches_the_applier_without_persisting_settings() {
    let (tx, rx) = mpsc::channel();
    let fake = FakeIndexApplier::new();
    let mut state = index_state(&fake);
    state.settings_tx = Some(tx);
    let mut rt = app_render(state);
    let applies = fake.applied_count();

    press(&mut rt, "search-rebuild-index");
    assert_eq!(fake.rebuild_count(), 1);
    assert_eq!(
        fake.rebuilds.lock().expect("rebuilds").first(),
        Some(&SearchSettings::default())
    );
    assert!(rx.try_recv().is_err(), "rebuild does not persist settings");
    assert_eq!(fake.applied_count(), applies, "rebuild does not re-apply");

    let disabled = render(SettingsWindowState {
        page: Page::SearchIndex,
        search_settings: SearchSettings {
            fast_file_index: false,
            ..SearchSettings::default()
        },
        ..SettingsWindowState::default()
    });
    let button = element(&disabled, "search-rebuild-index");
    assert!(!button.focusable, "rebuild is disabled with the index off");
    assert!(has_text(
        &disabled,
        "Turn on the fast file search index to rebuild"
    ));

    let headless = render(SettingsWindowState {
        page: Page::SearchIndex,
        ..SettingsWindowState::default()
    });
    assert!(
        !element(&headless, "search-rebuild-index").focusable,
        "no applier means no dead rebuild button"
    );
    assert!(has_text(&headless, "Not available in this build"));
    assert!(!element(&headless, "settings-add-folder").focusable);
}

#[test]
fn disabled_content_and_network_rows_cannot_toggle_or_persist_true() {
    let (tx, rx) = mpsc::channel();
    let fake = FakeIndexApplier::new();
    let mut state = index_state(&fake);
    state.settings_tx = Some(tx);
    let mut rt = app_render(state);
    let before = rt.state.current_settings();

    press(&mut rt, "search-windows-content-toggle");
    press(&mut rt, "search-network-cloud-toggle");
    assert_eq!(rt.state.current_settings(), before);
    assert!(!rt.state.search_settings.windows_search_content);
    assert!(rx.try_recv().is_err(), "disabled rows persist nothing");
    assert_eq!(fake.applied_count(), 0, "disabled rows apply nothing");

    let forced = SearchSettings {
        windows_search_content: true,
        ..SearchSettings::default()
    };
    assert!(
        !forced.normalize().windows_search_content,
        "normalize forces the reserved content flag off"
    );
    let state_forced = SettingsWindowState {
        search_settings: SearchSettings {
            windows_search_content: true,
            ..SearchSettings::default()
        },
        ..SettingsWindowState::default()
    };
    assert!(
        !state_forced
            .current_settings()
            .search
            .windows_search_content
    );
}

#[test]
fn poll_watches_status_and_requests_drives_only_while_mounted_and_visible() {
    let fake = FakeIndexApplier::new()
        .with_drives(fixture_drives())
        .with_status(IndexStatus {
            phase: IndexPhase::Idle,
            entries: 5,
            ..IndexStatus::default()
        });
    let mut state = SettingsWindowState {
        search_applier: Some(fake.clone()),
        ..SettingsWindowState::default()
    };
    state.detected_drives = Vec::new();
    state.drives_loaded = false;
    let mut rt = app_render(state);
    assert!(fake.watch_calls().is_empty(), "other pages watch nothing");
    assert_eq!(fake.drive_calls(), 0, "other pages request no drives");
    assert_eq!(fake.refreshes(), 0, "other pages refresh no status");

    press(&mut rt, "settings-nav-search-index");
    assert_eq!(rt.state.page, Page::SearchIndex);
    assert_eq!(fake.watch_calls(), vec![true]);
    assert_eq!(fake.refreshes(), 1);
    assert_eq!(fake.drive_calls(), 1);
    assert_eq!(rt.state.detected_drives.len(), 3);
    assert_eq!(rt.state.index_status.entries, 5);
    rt.frame(0.0);
    assert_eq!(
        element(&rt, "settings-value-index-status").text.as_deref(),
        Some("Up to date")
    );

    let building = IndexStatus {
        phase: IndexPhase::Building {
            entries: 17,
            truncated: false,
        },
        entries: 17,
        ..IndexStatus::default()
    };
    let pushed = building.clone();
    rt.update(move |state, _tx| {
        assert!(
            state.receive_index_status(pushed),
            "mounted page accepts pushed status"
        );
    });
    rt.frame(0.0);
    assert_eq!(
        element(&rt, "settings-value-index-status").text.as_deref(),
        Some("Indexing\u{2026} 17 items")
    );

    press(&mut rt, "settings-nav-general");
    assert_eq!(fake.watch_calls(), vec![true, false]);
    assert!(
        !rt.state.receive_index_status(IndexStatus::default()),
        "an unmounted page ignores status"
    );
    assert_eq!(rt.state.index_status, building, "status stays as last seen");

    // Closing the window stops watching too.
    press(&mut rt, "settings-nav-search-index");
    assert_eq!(fake.watch_calls(), vec![true, false, true]);
    let refreshes = fake.refreshes();
    rt.state.set_window_visible(false);
    assert_eq!(fake.watch_calls(), vec![true, false, true, false]);
    assert!(!rt.state.receive_index_status(IndexStatus::default()));
    rt.state.set_window_visible(true);
    assert_eq!(fake.watch_calls(), vec![true, false, true, false, true]);
    assert_eq!(fake.refreshes(), refreshes + 1);
}

#[test]
fn leaving_the_page_drops_pending_drive_replies() {
    let fake = FakeIndexApplier::new();
    fake.defer_drives();
    let mut state = SettingsWindowState {
        page: Page::SearchIndex,
        search_applier: Some(fake.clone()),
        ..SettingsWindowState::default()
    };
    state.detected_drives = Vec::new();
    state.drives_loaded = false;
    let mut rt = app_render(state);
    assert_eq!(fake.drive_calls(), 1);
    press(&mut rt, "settings-nav-general");
    fake.release_drives(fixture_drives());
    rt.frame(0.1);
    assert!(
        rt.state.detected_drives.is_empty(),
        "a reply landing after leaving the page is ignored"
    );
    assert_eq!(fake.watch_calls(), vec![true, false]);
}

#[test]
fn index_status_copy_covers_every_phase() {
    let off = super::search_index::index_status_copy(&IndexStatus::default(), false);
    assert_eq!(off.headline, "No folders indexed");
    assert!(off.detail.contains("Turn on the fast file search index"));

    let disabled = super::search_index::index_status_copy(&IndexStatus::default(), true);
    assert_eq!(disabled.headline, "No folders indexed");
    assert!(disabled.detail.contains("has not built yet"));

    let idle = super::search_index::index_status_copy(
        &IndexStatus {
            phase: IndexPhase::Idle,
            entries: 1200,
            partial: false,
            stale: false,
            last_saved_unix: Some(0),
            watcher: Some(String::from("ReadDirectoryChangesW")),
        },
        true,
    );
    assert_eq!(idle.headline, "Up to date");
    assert!(
        idle.detail.contains("1200 items indexed"),
        "{}",
        idle.detail
    );
    let stamp = format_unix_minute(0).expect("epoch formats");
    assert!(
        idle.detail.contains(&format!("Last saved {stamp}.")),
        "{}",
        idle.detail
    );

    let single = super::search_index::index_status_copy(
        &IndexStatus {
            phase: IndexPhase::Idle,
            entries: 1,
            ..IndexStatus::default()
        },
        true,
    );
    assert!(
        single.detail.contains("1 item indexed"),
        "{}",
        single.detail
    );

    let building = super::search_index::index_status_copy(
        &IndexStatus {
            phase: IndexPhase::Building {
                entries: 42,
                truncated: false,
            },
            entries: 42,
            ..IndexStatus::default()
        },
        true,
    );
    assert_eq!(building.headline, "Indexing\u{2026} 42 items");
    assert!(building.detail.contains("while the index builds"));

    let partial = super::search_index::index_status_copy(
        &IndexStatus {
            phase: IndexPhase::Building {
                entries: 250_000,
                truncated: true,
            },
            entries: 250_000,
            partial: true,
            ..IndexStatus::default()
        },
        true,
    );
    assert_eq!(partial.headline, "Indexing\u{2026} 250000 items");
    assert!(partial.detail.contains("Limited:"), "{}", partial.detail);
    assert!(partial.detail.contains("budget"));

    let partial_idle = super::search_index::index_status_copy(
        &IndexStatus {
            phase: IndexPhase::Idle,
            entries: 10,
            partial: true,
            ..IndexStatus::default()
        },
        true,
    );
    assert_eq!(partial_idle.headline, "Up to date");
    assert!(
        partial_idle.detail.contains("Limited:"),
        "{}",
        partial_idle.detail
    );

    let updating = super::search_index::index_status_copy(
        &IndexStatus {
            phase: IndexPhase::Updating,
            entries: 9,
            ..IndexStatus::default()
        },
        true,
    );
    assert_eq!(updating.headline, "Updating");
    assert!(updating.detail.contains("9 items indexed"));

    let stale = super::search_index::index_status_copy(
        &IndexStatus {
            phase: IndexPhase::Degraded {
                reason: String::from("The drive was disconnected"),
            },
            entries: 9,
            stale: true,
            ..IndexStatus::default()
        },
        true,
    );
    assert_eq!(stale.headline, "Stale");
    assert_eq!(
        stale.detail,
        "Index is not updating: The drive was disconnected. Rebuild the index to try again."
    );

    let stale_flag = super::search_index::index_status_copy(
        &IndexStatus {
            phase: IndexPhase::Idle,
            entries: 3,
            stale: true,
            ..IndexStatus::default()
        },
        true,
    );
    assert_eq!(stale_flag.headline, "Up to date");
    assert!(
        stale_flag
            .detail
            .contains("Index is not updating: changes are not being watched"),
        "{}",
        stale_flag.detail
    );

    let error = super::search_index::index_status_copy(
        &IndexStatus {
            phase: IndexPhase::Error {
                reason: String::from("The index file could not be read"),
            },
            entries: 0,
            stale: true,
            last_saved_unix: Some(0),
            ..IndexStatus::default()
        },
        true,
    );
    assert_eq!(error.headline, "Index unavailable");
    assert!(
        error
            .detail
            .starts_with("The index file could not be read. Rebuild the index to try again."),
        "{}",
        error.detail
    );
    assert!(error.detail.contains("Last saved"));
}

#[test]
fn search_index_nav_entries_and_scenes_are_registered() {
    assert_eq!(pages::PAGE_SPECS.len(), 13, "thirteen mounted pages");
    let entries = pages::search_entries();
    let index_entries: Vec<_> = entries
        .iter()
        .filter(|entry| entry.page == "search-index")
        .collect();
    assert_eq!(index_entries.len(), super::search_index::ROWS.len());
    assert!(
        index_entries
            .iter()
            .any(|entry| entry.row == "excluded-folders"),
        "excluded folders is searchable"
    );
    let index = SearchIndex::default();
    for query in [
        "index",
        "hard drives",
        "exclusions",
        "rebuild",
        "windows search",
        "network",
        "add folder",
    ] {
        let hits = search(query, &index);
        assert!(
            hits.iter().any(|hit| hit.page == Page::SearchIndex),
            "{query} ranks Search index: {hits:?}"
        );
    }

    let rt = render(SettingsWindowState::default());
    let nav = element(&rt, "settings-nav-search-index");
    assert_eq!(nav.role, "tab");
    assert_eq!(nav.label.as_deref(), Some("Search index"));

    let names: Vec<&str> = SCENES.iter().map(|(name, _)| *name).collect();
    assert!(
        !names.iter().any(|name| name.ends_with("-150")),
        "150% baselines use the base scene with --scale 1.5, not a -150 scene"
    );
    for expected in [
        "settings-search-index",
        "settings-search-index-drives",
        "settings-search-index-unavailable",
    ] {
        assert!(names.contains(&expected), "scene {expected} exists");
    }

    let mut base = SettingsWindowState::default();
    for (name, scene) in SCENES {
        if *name == "settings-search-index" {
            scene(&mut base);
        }
    }
    let base_rt = render(base);
    assert!(has_text(&base_rt, "No folders indexed"));
    assert!(has_text_containing(
        &base_rt,
        "Turn on Index local hard drives to choose drives"
    ));
    assert!(has_text(&base_rt, "Fast file search index"));

    let mut drives = SettingsWindowState::default();
    for (name, scene) in SCENES {
        if *name == "settings-search-index-drives" {
            scene(&mut drives);
        }
    }
    let drives_rt = render(drives);
    assert!(has_text_containing(
        &drives_rt,
        "Indexing\u{2026} 12480 items"
    ));
    assert!(has_text_containing(&drives_rt, "Limited:"));
    assert!(has_text(&drives_rt, "C: Windows"));
    assert!(has_text_containing(&drives_rt, r"C:\Openotch\Secrets"));

    let mut unavailable = SettingsWindowState::default();
    for (name, scene) in SCENES {
        if *name == "settings-search-index-unavailable" {
            scene(&mut unavailable);
        }
    }
    let unavailable_rt = render(unavailable);
    assert!(has_text(&unavailable_rt, "Index unavailable"));
    assert!(has_text_containing(
        &unavailable_rt,
        "Could not list fixed drives: access denied"
    ));
    assert!(has_text_containing(
        &unavailable_rt,
        "The index file could not be read. Rebuild the index to try again."
    ));
}

#[test]
fn reset_restores_index_defaults_and_applies_them() {
    let (tx, rx) = mpsc::channel();
    let fake = FakeIndexApplier::new();
    let mut state = SettingsWindowState {
        page: Page::Advanced,
        settings_tx: Some(tx),
        search_applier: Some(fake.clone()),
        search_settings: SearchSettings {
            fast_file_index: false,
            index_hard_drives: true,
            indexed_drives: vec![String::from("c:\\")],
            extra_exclusions: vec![String::from(r"C:\Openotch\Cache")],
            ..SearchSettings::default()
        },
        pick_error: Some(String::from("stale error")),
        ..SettingsWindowState::default()
    };
    state.press_reset_at(10.0);
    state.press_reset_at(10.1);
    assert_eq!(state.search_settings, SearchSettings::default());
    assert!(state.pick_error.is_none());
    let written: Settings = rx.try_recv().expect("reset persists defaults");
    assert_eq!(written.search, SearchSettings::default());
    assert_eq!(fake.last_applied(), Some(SearchSettings::default()));
    assert!(fake.watch_calls().is_empty(), "reset never watches status");
}
