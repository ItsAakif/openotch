//! Haze sheet panel scenes: the Haze-only full panel set on the island canvas.
//!
//! Every builder arms the shared island scene for the Haze theme, so the
//! Haze-gated fixtures (catalog, recent, notifications command) live in one
//! place and the existing H1 rest, peek and secondary scenes stay untouched.

use openotch_platform::taskbar::CatalogSnapshot;
use openotch_ui::theme::Theme;

use super::super::BarState;
use super::super::model::{BarApps, BarCatalog, BarRecent, BarTray};
use super::{IslandsScene, islands_scene, seed_search, seed_search_fixture_icons};

/// The ten curated catalog pins, leaving Photos (the New entry) for Recently added.
const RICH_PIN_NAMES: [&str; 10] = [
    "File Explorer",
    "Calculator",
    "Calendar",
    "Camera",
    "Clock",
    "Media Player",
    "Notepad",
    "Paint",
    "Settings",
    "Terminal",
];

/// The PixelPerch reference frame: evening greeting, 9:27 PM, Dec 28, "Ada".
fn rich_clock(state: &mut BarState) {
    state.user_name = String::from("Ada");
    state.clock_label = String::from("9:27");
    state.clock_ampm = String::from("9:27 PM");
    state.date_label = String::from("Monday, December 28, 2026");
    state.today_ymd = (2026, 12, 28);
    state.clock_hhmm = (21 << 8) | 27;
}

/// The deterministic playing-media fixture with album art for the now card.
fn rich_playing(state: &mut BarState) {
    state.tray.apply_media(BarTray::fixture_media_with_art());
}

/// Rich Haze Home fixture: ten catalog pins, recent files, playing music.
fn rich_home(state: &mut BarState) {
    rich_clock(state);
    rich_playing(state);
    state.recent = BarRecent::fixture();
    state.catalog = BarCatalog::fixture();
    let ids: Vec<String> = state
        .catalog
        .snapshot
        .entries
        .iter()
        .filter(|entry| RICH_PIN_NAMES.contains(&entry.name.as_str()))
        .map(|entry| entry.id.as_str().to_owned())
        .collect();
    state.sync_start_pins(&ids);
    state.sync_app_icons();
}

/// Rich Haze search fixture shared by the Haze search-start scenes.
fn rich_search(state: &mut BarState) {
    rich_clock(state);
    rich_playing(state);
    state.recent = BarRecent::fixture();
}

/// Start Home with rich PixelPerch content: ten pins, Photos recently added,
/// recent files, playing music and the "Ada" greeting.
pub(super) fn start(state: &mut BarState) {
    islands_scene(state, IslandsScene::Start, Theme::Haze);
    rich_home(state);
}

/// Start Home with twenty pinned apps and six recent files.
pub(super) fn start_pinned_many(state: &mut BarState) {
    islands_scene(state, IslandsScene::StartPinnedMany, Theme::Haze);
    rich_clock(state);
    rich_playing(state);
}

/// All apps: the merged roster and catalog with letter sections.
///
/// The four-entry catalog keeps every 40 pt row inside the 472 pt room while
/// still proving the running row, two catalog sections and the New chip; the
/// live page scrolls when the installed catalog is longer.
pub(super) fn start_all(state: &mut BarState) {
    islands_scene(state, IslandsScene::StartAll, Theme::Haze);
    let names = ["Calculator", "Photos", "Settings", "Snipping Tool"];
    let entries = BarApps::fixture_catalog()
        .entries
        .into_iter()
        .filter(|entry| names.contains(&entry.name.as_str()))
        .collect();
    state.catalog = BarCatalog::default();
    state.catalog.apply(CatalogSnapshot {
        entries,
        unavailable: None,
    });
    rich_clock(state);
    rich_playing(state);
    state.sync_app_icons();
}

/// Start Home with the recommended-files grid: the two base pins and six recent files.
pub(super) fn start_recommended_many(state: &mut BarState) {
    islands_scene(state, IslandsScene::StartRecommendedMany, Theme::Haze);
    rich_clock(state);
    rich_playing(state);
}

/// Start Home with the second pinned cell focused.
pub(super) fn start_focus(state: &mut BarState) {
    islands_scene(state, IslandsScene::StartFocus, Theme::Haze);
    rich_home(state);
    state.start_focus = Some(super::super::StartFocus::Pinned(1));
}

/// Start Home with the account menu open above the footer avatar.
pub(super) fn start_account(state: &mut BarState) {
    islands_scene(state, IslandsScene::StartAccount, Theme::Haze);
    rich_home(state);
    // The account scene keeps the shared fixture user for its menu header.
    state.user_name = String::from(super::super::DEFAULT_USER_NAME);
}

/// Search with a matching query across the roster and catalog.
pub(super) fn search(state: &mut BarState) {
    islands_scene(state, IslandsScene::Search, Theme::Haze);
    rich_search(state);
}

/// Search with a query that matches nothing.
pub(super) fn search_empty(state: &mut BarState) {
    islands_scene(state, IslandsScene::SearchEmpty, Theme::Haze);
    rich_search(state);
}

/// Start search with apps and settings results plus the action pane.
pub(super) fn search_actions(state: &mut BarState) {
    islands_scene(state, IslandsScene::SearchActions, Theme::Haze);
    rich_search(state);
}

/// Start search with the uninstall confirmation dialog open.
pub(super) fn search_confirm(state: &mut BarState) {
    islands_scene(state, IslandsScene::SearchConfirm, Theme::Haze);
    rich_search(state);
}

/// Start search with the worker unavailable and no fallback hits.
pub(super) fn search_unavailable(state: &mut BarState) {
    islands_scene(state, IslandsScene::SearchUnavailable, Theme::Haze);
    rich_search(state);
}

/// Start search for "ca": the PixelPerch dock-search app rows with the first
/// hit chosen.
pub(super) fn search_apps(state: &mut BarState) {
    islands_scene(state, IslandsScene::Search, Theme::Haze);
    rich_search(state);
    state.catalog = BarCatalog::fixture();
    seed_search(state, "ca");
    let first = state.search.hits().next().map(|hit| hit.id.clone());
    if let Some(id) = first {
        state.search.selected = Some(id);
    }
    state.sync_app_icons();
    seed_search_fixture_icons(state);
}

/// Start with the shared power menu open above the footer.
pub(super) fn power_menu(state: &mut BarState) {
    islands_scene(state, IslandsScene::PowerMenu, Theme::Haze);
    rich_home(state);
}

/// The app menu anchored over the first app slot.
pub(super) fn menu(state: &mut BarState) {
    islands_scene(state, IslandsScene::Menu, Theme::Haze);
}

/// The window preview above the hovered app slot.
pub(super) fn preview(state: &mut BarState) {
    islands_scene(state, IslandsScene::Preview, Theme::Haze);
}

/// The overflow app roster on a long bar.
pub(super) fn overflow(state: &mut BarState) {
    islands_scene(state, IslandsScene::Overflow, Theme::Haze);
}

/// Quick Settings with the resting tray fixture.
pub(super) fn control(state: &mut BarState) {
    islands_scene(state, IslandsScene::Control, Theme::Haze);
}

/// Quick Settings with deterministic playing media and artwork.
pub(super) fn control_media(state: &mut BarState) {
    islands_scene(state, IslandsScene::ControlMedia, Theme::Haze);
}

/// Quick Settings with mixed real states and the settings gear enabled.
pub(super) fn control_mixed(state: &mut BarState) {
    islands_scene(state, IslandsScene::ControlMixed, Theme::Haze);
}

/// Quick Settings with every radio, audio, brightness and battery unavailable.
pub(super) fn control_unavailable(state: &mut BarState) {
    islands_scene(state, IslandsScene::ControlUnavailable, Theme::Haze);
}

/// Quick Settings with Ethernet not connected and no battery reported.
pub(super) fn control_status(state: &mut BarState) {
    islands_scene(state, IslandsScene::ControlStatus, Theme::Haze);
}

/// The Wi-Fi page with the connected SSID and mixed network fixture.
pub(super) fn control_wifi(state: &mut BarState) {
    islands_scene(state, IslandsScene::ControlWifi, Theme::Haze);
}

/// The Bluetooth page with a connected device at 20% and a paired device.
pub(super) fn control_bluetooth(state: &mut BarState) {
    islands_scene(state, IslandsScene::ControlBluetooth, Theme::Haze);
}

/// The combined centre opened from the bell with two notifications and Clear all.
pub(super) fn notifications(state: &mut BarState) {
    islands_scene(state, IslandsScene::Notifications, Theme::Haze);
}

/// The combined centre opened from the clock.
pub(super) fn calendar(state: &mut BarState) {
    islands_scene(state, IslandsScene::Calendar, Theme::Haze);
}

/// The combined centre scrolled to its six-notification list.
pub(super) fn notifications_many(state: &mut BarState) {
    islands_scene(state, IslandsScene::NotificationsMany, Theme::Haze);
}

/// The combined centre with an allowed listener and no notifications.
pub(super) fn notifications_empty(state: &mut BarState) {
    islands_scene(state, IslandsScene::NotificationsEmpty, Theme::Haze);
}

/// The combined centre with notification access denied and its reason.
pub(super) fn notifications_denied(state: &mut BarState) {
    islands_scene(state, IslandsScene::NotificationsDenied, Theme::Haze);
}
