//! Headless snapshot scenes for the mounted settings pages and search states.

use std::sync::Arc;
use std::sync::mpsc::Sender;

use openotch_platform::hotkey::HotkeyRegistration;
use openotch_platform::search::{
    FixedDrive, FolderPick, IndexPhase, IndexStatus, SearchSettings, UninstallMode, fixture_drive,
};
use openotch_ui::rune::TextEdit;

use super::SettingsWindowState;
use super::pages::Page;
use super::state::{DriveListReply, PickFolderReply, SearchSettingsApplier};
use crate::notch::CollapsedStyle;

/// One named headless scene.
pub type Scene = (&'static str, fn(&mut SettingsWindowState));

/// Fixture fixed drives for the Search index scenes; never enumerated live.
fn fixture_drives() -> Vec<FixedDrive> {
    vec![
        fixture_drive('c', "Windows", true),
        fixture_drive('d', "Projects", true),
        fixture_drive('e', "Archive", false),
    ]
}

/// Inert scene applier: fixtures only, no worker, dialog or index command.
struct SceneApplier;

impl SearchSettingsApplier for SceneApplier {
    fn apply(&self, _settings: &SearchSettings) -> HotkeyRegistration {
        HotkeyRegistration::Disabled
    }

    fn list_drives(&self, reply: Sender<DriveListReply>) {
        let _ = reply.send(Ok(fixture_drives()));
    }

    fn pick_folder(&self, reply: Sender<PickFolderReply>) {
        let _ = reply.send(Ok(FolderPick::Picked(String::from(r"C:\Openotch\Archive"))));
    }

    fn rebuild_index(&self, _settings: &SearchSettings) {}
}

fn search_index_base(state: &mut SettingsWindowState) {
    state.page = Page::SearchIndex;
    state.search_applier = Some(Arc::new(SceneApplier));
    state.detected_drives = fixture_drives();
    state.drives_loaded = true;
}

fn search_index_drives_on(state: &mut SettingsWindowState) {
    search_index_base(state);
    state.search_settings = SearchSettings {
        fast_file_index: true,
        index_hard_drives: true,
        indexed_drives: vec![String::from("c:\\"), String::from("d:\\")],
        extra_exclusions: vec![String::from(r"C:\Openotch\Secrets")],
        ..SearchSettings::default()
    };
    state.index_status = IndexStatus {
        phase: IndexPhase::Building {
            entries: 12_480,
            truncated: true,
        },
        entries: 12_480,
        partial: true,
        stale: false,
        last_saved_unix: Some(1_796_550_060),
        watcher: Some(String::from("ReadDirectoryChangesW")),
    };
}

fn search_index_unavailable(state: &mut SettingsWindowState) {
    search_index_base(state);
    state.detected_drives = Vec::new();
    state.drives_error = Some(String::from("access denied"));
    state.search_settings = SearchSettings {
        fast_file_index: true,
        index_hard_drives: true,
        ..SearchSettings::default()
    };
    state.index_status = IndexStatus {
        phase: IndexPhase::Error {
            reason: String::from("The index file could not be read"),
        },
        entries: 0,
        partial: false,
        stale: true,
        last_saved_unix: Some(1_796_550_060),
        watcher: None,
    };
}

/// Headless snapshot scenes for the mounted pages and search states.
pub const SCENES: &[Scene] = &[
    ("settings-general", |state| {
        state.page = Page::General;
    }),
    ("settings-appearance", |state| {
        state.page = Page::Appearance;
    }),
    ("settings-appearance-minimal", |state| {
        state.page = Page::Appearance;
        state.collapsed_style = CollapsedStyle::MinimalLine;
    }),
    ("settings-motion", |state| {
        state.page = Page::Motion;
    }),
    ("settings-media", |state| {
        state.page = Page::Media;
    }),
    ("settings-panels", |state| {
        state.page = Page::Panels;
    }),
    ("settings-taskbar", |state| {
        state.page = Page::Taskbar;
    }),
    ("settings-search", |state| {
        state.page = Page::Search;
        state.hotkey_status = HotkeyRegistration::Registered;
    }),
    ("settings-search-conflict", |state| {
        state.page = Page::Search;
        state.hotkey_status = HotkeyRegistration::Conflict;
    }),
    ("settings-search-uninstall-settings", |state| {
        state.page = Page::Search;
        state.search_settings.uninstall_mode = UninstallMode::WindowsSettings;
    }),
    ("settings-search-index", search_index_base),
    ("settings-search-index-drives", search_index_drives_on),
    (
        "settings-search-index-unavailable",
        search_index_unavailable,
    ),
    ("settings-clipboard", |state| {
        state.page = Page::Clipboard;
    }),
    ("settings-extras", |state| {
        state.page = Page::Extras;
    }),
    ("settings-accessibility", |state| {
        state.page = Page::Accessibility;
    }),
    ("settings-advanced", |state| {
        state.page = Page::Advanced;
    }),
    ("settings-about", |state| {
        state.page = Page::About;
    }),
    ("settings-search-query", |state| {
        state.search = TextEdit::new("delay");
    }),
    ("settings-search-query-none", |state| {
        state.search = TextEdit::new("zzzz");
    }),
];
