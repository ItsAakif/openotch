//! Search settings page tests: rows, writer persistence and applier calls.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use openotch_platform::hotkey::HotkeyRegistration;
use openotch_platform::search::{MAX_FILE_LIMIT, MIN_FILE_LIMIT, SearchSettings};
use openotch_ui::rune::{ElementInfo, Env, Runtime};
use openotch_ui::settings_tokens as st;

use super::pages::Page;
use super::state::SettingsWindowState;
use super::{SCENES, SearchIndex, SearchSettingsApplier, search, view};
use crate::config::Settings;

struct FakeApplier {
    applied: Mutex<Vec<SearchSettings>>,
    retries: AtomicUsize,
    reply: Mutex<HotkeyRegistration>,
}

impl FakeApplier {
    fn new(reply: HotkeyRegistration) -> Arc<Self> {
        Arc::new(Self {
            applied: Mutex::new(Vec::new()),
            retries: AtomicUsize::new(0),
            reply: Mutex::new(reply),
        })
    }

    fn last(&self) -> Option<SearchSettings> {
        self.applied
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .last()
            .cloned()
    }

    fn apply_count(&self) -> usize {
        self.applied
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .len()
    }

    fn set_reply(&self, reply: HotkeyRegistration) {
        *self
            .reply
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = reply;
    }

    fn retry_count(&self) -> usize {
        self.retries.load(Ordering::SeqCst)
    }
}

impl SearchSettingsApplier for FakeApplier {
    fn apply(&self, settings: &SearchSettings) -> HotkeyRegistration {
        self.applied
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(settings.clone());
        self.reply
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    fn retry_hotkey(&self, settings: &SearchSettings) -> HotkeyRegistration {
        self.retries.fetch_add(1, Ordering::SeqCst);
        self.apply(settings)
    }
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
        (st::WINDOW_WIDTH, st::WINDOW_HEIGHT),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    rt
}

fn press(rt: &mut Runtime<SettingsWindowState>, key: &str) {
    // Long pages scroll; bring the control into the viewport before pressing it.
    let target = key.to_owned();
    rt.update(move |_state, tx| {
        tx.scroll_into_view(&target);
    });
    rt.frame(0.5);
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

#[test]
fn search_page_has_every_row_and_only_real_controls() {
    let rt = render(SettingsWindowState {
        page: Page::Search,
        ..SettingsWindowState::default()
    });
    for row in [
        "settings-row-hypersearch",
        "settings-row-shortcut",
        "settings-row-file-limit",
        "settings-row-web-engine",
        "settings-row-bookmarks",
        "settings-row-recent",
        "settings-row-search-engine",
        "settings-row-uninstall-mode",
        "settings-row-search-capture",
    ] {
        assert!(rt.find(row).is_some(), "Search page has {row}");
    }
    for (key, label) in [
        ("search-hypersearch-toggle", "HyperSearch"),
        ("search-shortcut-toggle", "Global shortcut"),
        ("search-bookmarks-toggle", "Search browser bookmarks"),
        ("search-recent-toggle", "Show recent items when empty"),
    ] {
        let control = element(&rt, key);
        assert_eq!(control.role, "switch", "{key} is a switch");
        assert_eq!(control.label.as_deref(), Some(label), "{key} label");
        assert!(control.focusable, "{key} is focusable");
    }
    for (key, label) in [
        ("search-engine-windows", "Windows Search"),
        ("search-engine-hypersearch", "HyperSearch"),
        ("search-uninstall-direct", "Direct"),
        ("search-uninstall-windows-settings", "Windows Settings"),
    ] {
        let segment = element(&rt, key);
        assert_eq!(segment.role, "button", "{key} is a segment");
        assert_eq!(segment.label.as_deref(), Some(label), "{key} label");
        assert!(segment.focusable, "{key} is focusable");
    }
    assert_eq!(
        element(&rt, "search-engine-windows").fill,
        st::SEGMENTED_SELECTED_FILL,
        "Windows Search is selected by default"
    );
    assert_ne!(
        element(&rt, "search-engine-hypersearch").fill,
        st::SEGMENTED_SELECTED_FILL,
        "HyperSearch is opt-in"
    );
    assert_eq!(
        element(&rt, "search-uninstall-direct").fill,
        st::SEGMENTED_SELECTED_FILL,
        "Direct is the default uninstall mode"
    );
    assert_ne!(
        element(&rt, "search-uninstall-windows-settings").fill,
        st::SEGMENTED_SELECTED_FILL,
        "Windows Settings is the alternative"
    );
    assert!(has_text_containing(
        &rt,
        "Direct opens the app's uninstaller or MSI removal"
    ));
    assert_eq!(
        element(&rt, "settings-row-search-capture").label.as_deref(),
        Some("Capture Windows key and Win+S")
    );
    let capture = element(&rt, "search-capture-toggle");
    assert_eq!(capture.role, "switch", "capture is a real toggle");
    assert_eq!(
        capture.label.as_deref(),
        Some("Capture Windows key and Win+S")
    );
    assert!(capture.focusable);
    assert!(has_text(&rt, "Capture Windows key and Win+S"));
    assert!(has_text_containing(
        &rt,
        "Takes effect while Openotch replaces the Windows taskbar"
    ));
    for key in [
        "settings-search-file-limit-decrease",
        "settings-search-file-limit-increase",
        "settings-search-file-limit-value",
    ] {
        assert!(
            element(&rt, key).focusable || key.contains("value"),
            "{key}"
        );
    }
    assert!(has_text(&rt, "7"), "file limit defaults to 7");
    assert_eq!(
        element(&rt, "settings-value-web-engine").text.as_deref(),
        Some("Google")
    );
    assert!(
        !element(&rt, "settings-value-web-engine").focusable,
        "web engine is a fixed read-only value, not a fake selector"
    );
    assert_eq!(
        element(&rt, "search-shortcut-status").text.as_deref(),
        Some("Disabled")
    );
    assert!(
        rt.find("search-shortcut-retry").is_none(),
        "no retry button when the shortcut is merely off"
    );
    assert!(
        has_text(&rt, "Only Google is supported in this version"),
        "the fixed engine is stated honestly"
    );
}

#[test]
fn search_controls_write_through_the_writer_and_applier_once() {
    let (tx, rx) = mpsc::channel();
    let fake = FakeApplier::new(HotkeyRegistration::Registered);
    let mut rt = render(SettingsWindowState {
        page: Page::Search,
        settings_tx: Some(tx),
        search_applier: Some(fake.clone()),
        hotkey_status: HotkeyRegistration::Registered,
        ..SettingsWindowState::default()
    });

    press(&mut rt, "search-hypersearch-toggle");
    assert!(!rt.state.search_settings.hypersearch_enabled);
    let written = rx.try_recv().expect("hypersearch toggle persists");
    assert_eq!(
        written.search,
        SearchSettings {
            hypersearch_enabled: false,
            ..SearchSettings::default()
        }
    );
    assert_eq!(
        fake.last(),
        Some(SearchSettings {
            hypersearch_enabled: false,
            ..SearchSettings::default()
        })
    );
    assert_eq!(
        rt.state.effective_hotkey_status(),
        HotkeyRegistration::Disabled,
        "turning HyperSearch off disables the shortcut row"
    );
    assert!(rx.try_recv().is_err(), "one press sends one Settings");

    press(&mut rt, "search-hypersearch-toggle");
    assert!(rx.try_recv().is_ok());
    press(&mut rt, "search-shortcut-toggle");
    assert!(!rt.state.search_settings.global_shortcut_enabled);
    assert!(rx.try_recv().is_ok());
    assert_eq!(
        fake.last().map(|settings| settings.global_shortcut_enabled),
        Some(false)
    );
    assert_eq!(
        rt.state.effective_hotkey_status(),
        HotkeyRegistration::Disabled
    );

    press(&mut rt, "search-hypersearch-toggle");
    press(&mut rt, "search-shortcut-toggle");
    // Re-align on defaults before checking the remaining controls.
    rt.update(|state, _| {
        state.search_settings = SearchSettings::default();
        state.hotkey_status = HotkeyRegistration::Registered;
    });
    rt.frame(0.0);
    while rx.try_recv().is_ok() {}

    press(&mut rt, "settings-search-file-limit-increase");
    assert_eq!(rt.state.search_settings.file_limit, 8);
    assert_eq!(fake.last().map(|s| s.file_limit), Some(8));
    assert!(rx.try_recv().is_ok());
    press(&mut rt, "settings-search-file-limit-decrease");
    assert_eq!(rt.state.search_settings.file_limit, 7);
    assert!(rx.try_recv().is_ok());

    press(&mut rt, "search-bookmarks-toggle");
    assert!(!rt.state.search_settings.search_bookmarks);
    assert_eq!(fake.last().map(|s| s.search_bookmarks), Some(false));
    assert!(rx.try_recv().is_ok());

    press(&mut rt, "search-recent-toggle");
    assert!(!rt.state.search_settings.show_recent_when_empty);
    assert_eq!(fake.last().map(|s| s.show_recent_when_empty), Some(false));
    assert!(rx.try_recv().is_ok());

    press(&mut rt, "search-engine-hypersearch");
    assert_eq!(
        rt.state.search_settings.bar_search_engine,
        openotch_platform::search::SearchEngine::HyperSearch
    );
    assert_eq!(
        fake.last().map(|s| s.bar_search_engine),
        Some(openotch_platform::search::SearchEngine::HyperSearch)
    );
    assert_eq!(
        fake.last().map(|s| s.bar_search_opens_hypersearch),
        Some(true),
        "the normalized mirror follows the typed engine"
    );
    assert!(rx.try_recv().is_ok());
    press(&mut rt, "search-engine-windows");
    assert_eq!(
        rt.state.search_settings.bar_search_engine,
        openotch_platform::search::SearchEngine::Windows
    );
    assert_eq!(
        fake.last().map(|s| s.bar_search_opens_hypersearch),
        Some(false)
    );
    assert!(rx.try_recv().is_ok());
    assert!(rx.try_recv().is_err(), "each press writes one Settings");

    assert_eq!(
        rt.state.search_settings.uninstall_mode,
        openotch_platform::search::UninstallMode::Direct
    );
    press(&mut rt, "search-uninstall-windows-settings");
    assert_eq!(
        rt.state.search_settings.uninstall_mode,
        openotch_platform::search::UninstallMode::WindowsSettings
    );
    let written: Settings = rx.try_recv().expect("uninstall mode persists");
    assert_eq!(
        written.search.uninstall_mode,
        openotch_platform::search::UninstallMode::WindowsSettings
    );
    assert_eq!(
        fake.last().map(|s| s.uninstall_mode),
        Some(openotch_platform::search::UninstallMode::WindowsSettings)
    );
    rt.frame(0.6);
    assert_eq!(
        element(&rt, "search-uninstall-windows-settings").fill,
        st::SEGMENTED_SELECTED_FILL
    );
    assert_ne!(
        element(&rt, "search-uninstall-direct").fill,
        st::SEGMENTED_SELECTED_FILL
    );
    press(&mut rt, "search-uninstall-direct");
    assert_eq!(
        rt.state.search_settings.uninstall_mode,
        openotch_platform::search::UninstallMode::Direct
    );
    let written: Settings = rx.try_recv().expect("uninstall mode switches back");
    assert_eq!(
        written.search.uninstall_mode,
        openotch_platform::search::UninstallMode::Direct
    );
    assert_eq!(
        fake.last().map(|s| s.uninstall_mode),
        Some(openotch_platform::search::UninstallMode::Direct)
    );
    rt.frame(1.1);
    assert_eq!(
        element(&rt, "search-uninstall-direct").fill,
        st::SEGMENTED_SELECTED_FILL
    );
    assert!(
        rx.try_recv().is_err(),
        "each mode press writes one Settings"
    );

    // Turning HyperSearch off disables its segment with an honest reason.
    rt.update(|state, _| {
        state.search_settings.hypersearch_enabled = false;
    });
    rt.frame(0.0);
    let disabled = element(&rt, "search-engine-hypersearch");
    assert!(
        !disabled.focusable,
        "HyperSearch is disabled while it is off"
    );
    assert!(has_text_containing(
        &rt,
        "HyperSearch is off: turn on HyperSearch to use the overlay for bar search"
    ));

    let applies = fake.apply_count();
    let mut state = SettingsWindowState::default();
    assert!(state.set_search_file_limit(MIN_FILE_LIMIT));
    assert!(!state.set_search_file_limit(0), "clamped to 1 and no-op");
    assert!(state.set_search_file_limit(MAX_FILE_LIMIT));
    assert!(!state.set_search_file_limit(99), "clamped to 14 and no-op");
    assert!(!state.step_search_file_limit(1), "cannot exceed 14");
    assert!(state.step_search_file_limit(-1));
    assert_eq!(state.search_settings.file_limit, 13);
    assert_eq!(
        fake.apply_count(),
        applies,
        "direct state edits never reach the window applier"
    );
}

#[test]
fn conflict_status_is_surfaced_and_retry_reaches_the_applier() {
    let fake = FakeApplier::new(HotkeyRegistration::Conflict);
    let (tx, rx) = mpsc::channel();
    let mut rt = render(SettingsWindowState {
        page: Page::Search,
        settings_tx: Some(tx),
        search_applier: Some(fake.clone()),
        hotkey_status: HotkeyRegistration::Conflict,
        ..SettingsWindowState::default()
    });
    assert_eq!(
        element(&rt, "search-shortcut-status").text.as_deref(),
        Some("Conflict")
    );
    assert!(has_text_containing(
        &rt,
        "Alt+Space is already used by another app"
    ));
    let retry = element(&rt, "search-shortcut-retry");
    assert_eq!(retry.role, "button");
    assert_eq!(retry.label.as_deref(), Some("Retry shortcut"));
    assert!(retry.focusable);

    press(&mut rt, "search-shortcut-retry");
    assert_eq!(fake.retry_count(), 1);
    assert_eq!(rt.state.hotkey_status, HotkeyRegistration::Conflict);
    assert!(rx.try_recv().is_err(), "retry does not rewrite settings");

    fake.set_reply(HotkeyRegistration::Registered);
    press(&mut rt, "search-shortcut-retry");
    assert_eq!(fake.retry_count(), 2);
    assert_eq!(rt.state.hotkey_status, HotkeyRegistration::Registered);
    rt.frame(0.0);
    assert!(has_text(&rt, "Registered"));
    assert!(has_text_containing(&rt, "Alt+Space is registered"));
    assert!(
        rt.find("search-shortcut-retry").is_none(),
        "the retry button disappears once registered"
    );
}

#[test]
fn unavailable_status_states_the_reason_and_off_states_hide_retry() {
    let rt = render(SettingsWindowState {
        page: Page::Search,
        hotkey_status: HotkeyRegistration::Unavailable(String::from("Windows error 5")),
        ..SettingsWindowState::default()
    });
    assert!(has_text(&rt, "Unavailable"));
    assert!(has_text_containing(
        &rt,
        "Alt+Space could not be registered: Windows error 5"
    ));
    assert!(rt.find("search-shortcut-retry").is_some());

    let off = render(SettingsWindowState {
        page: Page::Search,
        hotkey_status: HotkeyRegistration::Conflict,
        search_settings: SearchSettings {
            global_shortcut_enabled: false,
            ..SearchSettings::default()
        },
        ..SettingsWindowState::default()
    });
    assert_eq!(
        element(&off, "search-shortcut-status").text.as_deref(),
        Some("Disabled")
    );
    assert!(has_text(
        &off,
        "Alt+Space is off; HyperSearch stays available from its overlay entry"
    ));
    assert!(off.find("search-shortcut-retry").is_none());
}

#[test]
fn reset_restores_search_defaults_and_applies_them() {
    let (tx, rx) = mpsc::channel();
    let fake = FakeApplier::new(HotkeyRegistration::Registered);
    let mut state = SettingsWindowState {
        page: Page::Advanced,
        settings_tx: Some(tx),
        search_applier: Some(fake.clone()),
        search_settings: SearchSettings {
            hypersearch_enabled: false,
            global_shortcut_enabled: false,
            file_limit: 3,
            search_bookmarks: false,
            show_recent_when_empty: false,
            bar_search_opens_hypersearch: false,
            ..SearchSettings::default()
        },
        ..SettingsWindowState::default()
    };
    let first = state.press_reset_at(10.0);
    assert!(first.as_millis() > 0);
    state.press_reset_at(10.1);
    assert_eq!(state.search_settings, SearchSettings::default());
    let written: Settings = rx.try_recv().expect("reset persists defaults");
    assert_eq!(written.search, SearchSettings::default());
    assert_eq!(fake.last(), Some(SearchSettings::default()));
    assert_eq!(state.hotkey_status, HotkeyRegistration::Registered);
    assert_eq!(
        state.effective_hotkey_status(),
        HotkeyRegistration::Registered
    );
}

#[test]
fn search_index_and_scenes_cover_the_new_page() {
    let index = SearchIndex::default();
    for query in [
        "hypersearch",
        "alt space",
        "file limit",
        "bookmarks",
        "recent",
        "win s",
        "google",
    ] {
        let hits = search(query, &index);
        assert!(!hits.is_empty(), "{query} has a hit");
        assert!(
            hits.iter().any(|hit| hit.page == Page::Search),
            "{query} ranked {hits:?}, expected a Search page hit"
        );
    }
    let names: Vec<&str> = SCENES.iter().map(|(name, _)| *name).collect();
    let index = SearchIndex::default();
    for (query, page, row) in [
        ("windows search", Page::Search, "search-engine"),
        ("uninstall mode", Page::Search, "uninstall-mode"),
        ("appsfeatures", Page::Search, "uninstall-mode"),
        ("windows settings", Page::Search, "uninstall-mode"),
        ("capture win", Page::Search, "search-capture"),
        ("windows key", Page::Search, "search-capture"),
        ("win q", Page::Search, "search-capture"),
        ("search control", Page::Taskbar, "taskbar-search"),
        ("hide search", Page::Taskbar, "taskbar-search"),
    ] {
        let hits = search(query, &index);
        assert!(
            hits.iter().any(|hit| hit.page == page && hit.row == row),
            "{query} ranked {hits:?}, expected {page:?}/{row}"
        );
    }
    for expected in [
        "settings-search",
        "settings-search-conflict",
        "settings-search-uninstall-settings",
        "settings-search-query",
        "settings-search-query-none",
    ] {
        assert!(names.contains(&expected), "scene {expected} exists");
    }
    assert!(
        !names.contains(&"settings-shortcuts"),
        "the removed Shortcuts scene is gone"
    );
    let mut alt = SettingsWindowState::default();
    for (name, scene) in SCENES {
        if *name == "settings-search-uninstall-settings" {
            scene(&mut alt);
        }
    }
    let alt_rt = render(alt);
    assert_eq!(
        element(&alt_rt, "search-uninstall-windows-settings").fill,
        st::SEGMENTED_SELECTED_FILL,
        "the scene shows Windows Settings selected"
    );
    assert_ne!(
        element(&alt_rt, "search-uninstall-direct").fill,
        st::SEGMENTED_SELECTED_FILL
    );
    for (name, scene) in SCENES {
        let mut state = SettingsWindowState::default();
        scene(&mut state);
        let rt = render(state);
        if name.starts_with("settings-search") && !name.starts_with("settings-search-index") {
            if *name != "settings-search-query" && *name != "settings-search-query-none" {
                assert!(
                    has_text(&rt, "HyperSearch"),
                    "{name} renders the Search page"
                );
            }
        } else if name.starts_with("settings-search-index") {
            assert!(
                has_text(&rt, "Fast file search index"),
                "{name} renders the Search index page"
            );
        }
    }
}

#[test]
fn typed_search_setters_persist_and_reach_the_applier_once() {
    use openotch_platform::search::{SearchEngine, UninstallMode};

    let (tx, rx) = mpsc::channel();
    let fake = FakeApplier::new(HotkeyRegistration::Registered);
    let mut state = SettingsWindowState {
        page: Page::Search,
        settings_tx: Some(tx),
        search_applier: Some(fake.clone()),
        hotkey_status: HotkeyRegistration::Registered,
        ..SettingsWindowState::default()
    };
    assert_eq!(
        state.search_settings.bar_search_engine,
        SearchEngine::Windows
    );
    assert_eq!(state.search_settings.uninstall_mode, UninstallMode::Direct);

    assert!(state.set_search_engine(SearchEngine::HyperSearch));
    let written: Settings = rx.try_recv().expect("engine change persists");
    assert_eq!(written.search.bar_search_engine, SearchEngine::HyperSearch);
    assert!(
        written.search.bar_search_opens_hypersearch,
        "the legacy mirror follows the typed engine on save"
    );
    assert_eq!(
        fake.last().map(|s| s.bar_search_engine),
        Some(SearchEngine::HyperSearch)
    );
    assert!(rx.try_recv().is_err(), "one write per change");
    assert!(!state.set_search_engine(SearchEngine::HyperSearch));
    assert!(rx.try_recv().is_err(), "a repeated engine is a no-op");

    assert!(state.set_search_uninstall_mode(UninstallMode::WindowsSettings));
    let written: Settings = rx.try_recv().expect("uninstall mode persists");
    assert_eq!(
        written.search.uninstall_mode,
        UninstallMode::WindowsSettings
    );
    assert_eq!(
        fake.last().map(|s| s.uninstall_mode),
        Some(UninstallMode::WindowsSettings)
    );
    assert!(
        !state.set_search_uninstall_mode(UninstallMode::WindowsSettings),
        "a repeated mode is a no-op"
    );
}

#[test]
fn preserved_start_pins_preview_and_affordance_survive_r3_saves() {
    use crate::config::SearchAffordance;

    let (tx, rx) = mpsc::channel();
    let mut state = SettingsWindowState {
        settings_tx: Some(tx.clone()),
        taskbar_search_affordance: SearchAffordance::Hide,
        start_pins: vec![String::from("calc"), String::from("notepad")],
        preview_enabled: false,
        preview_size_percent: 150,
        preview_middle_click_close: true,
        ..SettingsWindowState::default()
    };
    let settings = state.current_settings();
    assert_eq!(settings.taskbar_search_affordance, SearchAffordance::Hide);
    assert!(
        !settings.taskbar_search_bar,
        "the mirror is rewritten for the non-field affordance"
    );
    assert_eq!(
        settings.start_pins,
        vec![String::from("calc"), String::from("notepad")]
    );
    assert!(!settings.preview_enabled);
    assert_eq!(settings.preview_size_percent, 150);
    assert!(settings.preview_middle_click_close);

    // Another row's save still carries every preserved field.
    assert!(state.set_reduce_motion(true));
    let written: Settings = rx.try_recv().expect("one settings write");
    assert_eq!(written.taskbar_search_affordance, SearchAffordance::Hide);
    assert_eq!(written.start_pins, settings.start_pins);
    assert_eq!(written.preview_enabled, settings.preview_enabled);
    assert_eq!(written.preview_size_percent, settings.preview_size_percent);
    assert_eq!(
        written.preview_middle_click_close,
        settings.preview_middle_click_close
    );

    // Reset restores the fresh defaults for every one of them.
    let mut reset = SettingsWindowState {
        page: Page::Advanced,
        settings_tx: Some(tx),
        taskbar_search_affordance: SearchAffordance::Hide,
        start_pins: vec![String::from("calc")],
        preview_enabled: false,
        preview_size_percent: 150,
        preview_middle_click_close: true,
        ..SettingsWindowState::default()
    };
    let _ = reset.press_reset_at(1.0);
    reset.press_reset_at(1.1);
    assert_eq!(reset.taskbar_search_affordance, SearchAffordance::Field);
    assert!(reset.start_pins.is_empty());
    assert!(reset.preview_enabled);
    assert_eq!(reset.preview_size_percent, 100);
    assert!(!reset.preview_middle_click_close);
    assert_eq!(
        rx.try_recv()
            .map(|settings| settings.taskbar_search_affordance),
        Ok(SearchAffordance::Field)
    );
}

#[test]
fn appearance_accent_keywords_reach_the_hex_and_preset_rows() {
    let index = SearchIndex::default();
    for (query, row) in [
        ("hex", "accent-hex"),
        ("hex picker", "accent-hex"),
        ("custom accent", "accent-hex"),
        ("custom colour", "accent-hex"),
        ("custom color", "accent-hex"),
        ("#rrggbb", "accent-hex"),
        ("accent swatches", "secondary"),
        ("preset accent", "secondary"),
        ("accent colour", "secondary"),
        ("secondary colour", "secondary"),
    ] {
        let hits = search(query, &index);
        assert!(
            hits.iter()
                .any(|hit| hit.page == Page::Appearance && hit.row == row),
            "{query} ranked {hits:?}, expected Appearance/{row}"
        );
    }
    let entries = super::search_entries();
    let presets = entries
        .iter()
        .find(|entry| entry.page == "appearance" && entry.row == "secondary")
        .expect("accent preset row is indexed");
    assert_eq!(presets.title, "Accent colour");
    let hex = entries
        .iter()
        .find(|entry| entry.page == "appearance" && entry.row == "accent-hex")
        .expect("accent hex row is indexed");
    assert_eq!(hex.title, "Custom accent hex");
    for word in ["hex", "custom", "accent", "colour", "color"] {
        assert!(
            hex.keywords.iter().any(|keyword| keyword == word),
            "accent hex keywords cover {word:?}: {:?}",
            hex.keywords
        );
    }
}

#[test]
fn wallpaper_page_rows_are_searchable() {
    let index = SearchIndex::default();
    for (query, row) in [
        ("wallpaper", "pictures-folder"),
        ("desktop", "pictures-folder"),
        ("background", "fit"),
        ("picture", "pictures-folder"),
        ("folder", "pictures-folder"),
        ("fit", "fit"),
    ] {
        let hits = search(query, &index);
        assert!(
            hits.iter()
                .any(|hit| hit.page == Page::Wallpaper && hit.row == row),
            "{query} should hit Wallpaper/{row}: {hits:?}"
        );
    }
    let entries = super::pages::search_entries();
    let wallpaper: Vec<_> = entries
        .iter()
        .filter(|entry| entry.page == "wallpaper")
        .collect();
    assert_eq!(wallpaper.len(), 2, "both Wallpaper rows are indexed");
    assert!(
        wallpaper
            .iter()
            .any(|entry| entry.title == "Pictures folder")
    );
    assert!(wallpaper.iter().any(|entry| entry.title == "Fit"));
    let page = super::pages::PAGE_SPECS
        .iter()
        .find(|spec| spec.page == Page::Wallpaper)
        .expect("Wallpaper page spec");
    assert_eq!(page.title, "Wallpaper");
    assert_eq!(
        page.subtitle,
        "Choose a desktop wallpaper from your own pictures"
    );
}
