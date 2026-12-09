//! Headless snapshot scenes for the mounted settings pages and search states.

use openotch_ui::rune::TextEdit;

use super::SettingsWindowState;
use super::pages::Page;

/// One named headless scene.
pub type Scene = (&'static str, fn(&mut SettingsWindowState));

/// Headless snapshot scenes for the mounted pages and search states.
pub const SCENES: &[Scene] = &[
    ("settings-general", |state| {
        state.page = Page::General;
    }),
    ("settings-appearance", |state| {
        state.page = Page::Appearance;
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
    ("settings-clipboard", |state| {
        state.page = Page::Clipboard;
    }),
    ("settings-accessibility", |state| {
        state.page = Page::Accessibility;
    }),
    ("settings-shortcuts", |state| {
        state.page = Page::Shortcuts;
    }),
    ("settings-advanced", |state| {
        state.page = Page::Advanced;
    }),
    ("settings-about", |state| {
        state.page = Page::About;
    }),
    ("settings-search", |state| {
        state.search = TextEdit::new("delay");
    }),
    ("settings-search-none", |state| {
        state.search = TextEdit::new("zzzz");
    }),
];
