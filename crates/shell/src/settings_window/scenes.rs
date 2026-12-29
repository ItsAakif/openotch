//! Headless snapshot scenes for the mounted settings pages and search states.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Sender;

use openotch_platform::hotkey::HotkeyRegistration;
use openotch_platform::search::{
    FixedDrive, FolderPick, IndexPhase, IndexStatus, SearchSettings, UninstallMode, fixture_drive,
};
use openotch_platform::wallpaper::WallpaperFit;
use openotch_ui::rune::{Pixels, TextEdit};

use super::SettingsWindowState;
use super::pages::Page;
use super::state::{DriveListReply, PickFolderReply, SearchSettingsApplier};
use super::wallpaper::{WallpaperCard, WallpaperLoad, WallpaperNotice};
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

/// Generated gradient fixture thumbnail for the wallpaper scene.
///
/// The bytes are fixture picture data only, not UI colours; they never leave
/// the headless scene.
fn wallpaper_fixture_thumbnail(top: [u8; 3], bottom: [u8; 3]) -> Pixels {
    const WIDTH: u32 = 48;
    const HEIGHT: u32 = 26;
    let mut rgba = Vec::with_capacity((WIDTH * HEIGHT * 4) as usize);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let vertical = (y * 255 / (HEIGHT - 1)) as u16;
            let horizontal = (x * 255 / (WIDTH - 1)) as u16;
            let blend = (vertical * 3 + horizontal) / 4;
            for channel in 0..3 {
                let start = u16::from(top[channel]);
                let end = u16::from(bottom[channel]);
                let value = (start * (255 - blend) + end * blend) / 255;
                rgba.push(value as u8);
            }
            rgba.push(255);
        }
    }
    let pixels = Pixels::new();
    pixels.set(WIDTH, HEIGHT, rgba);
    pixels
}

/// Fixture wallpaper cards with neutral generic paths and generated gradients.
fn wallpaper_fixture_cards(folder: &Path) -> Vec<WallpaperCard> {
    let specs: [(&str, [u8; 3], [u8; 3]); 6] = [
        ("Aurora.png", [0x1F, 0x6F, 0x8B], [0x8E, 0xD3, 0xB5]),
        ("Harbor.jpg", [0x2B, 0x3A, 0x67], [0xD9, 0x86, 0x6A]),
        ("Orchid.png", [0x4A, 0x2C, 0x6B], [0xC9, 0x8A, 0xC2]),
        ("Meadow.jpg", [0x3B, 0x6B, 0x3A], [0xCF, 0xD8, 0x8A]),
        ("Nightfall.png", [0x10, 0x14, 0x24], [0x4B, 0x5A, 0x8C]),
        ("Valley.jpg", [0x5A, 0x4A, 0x3A], [0xE0, 0xC9, 0x9E]),
    ];
    specs
        .into_iter()
        .map(|(name, top, bottom)| WallpaperCard {
            path: folder.join(name),
            name: String::from(name),
            thumbnail: Some(wallpaper_fixture_thumbnail(top, bottom)),
        })
        .collect()
}

/// Wallpaper page scene: six generated thumbnails, Fill fit and a set notice.
fn wallpaper_scene(state: &mut SettingsWindowState) {
    const FOLDER: &str = r"C:\Pictures\Wallpapers";
    let folder = PathBuf::from(FOLDER);
    state.page = Page::Wallpaper;
    state.extras.wallpaper_picker = true;
    state.wallpaper_folder_input = TextEdit::new(FOLDER);
    state.wallpaper_current = Some(folder.join("Aurora.png"));
    state.wallpaper_cards = wallpaper_fixture_cards(&folder);
    state.wallpaper_load = WallpaperLoad::Loaded { folder };
    state.wallpaper_fit = WallpaperFit::Fill;
    state.wallpaper_notice = Some(WallpaperNotice::Set);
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
    ("settings-wallpaper", wallpaper_scene),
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
