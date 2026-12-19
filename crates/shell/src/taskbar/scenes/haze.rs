//! Haze sheet panel scenes: the Haze-only full panel set on the island canvas.
//!
//! Every builder arms the shared island scene for the Haze theme, so the
//! Haze-gated fixtures (catalog, recent, notifications command) live in one
//! place and the existing H1 rest, peek and secondary scenes stay untouched.

use openotch_platform::taskbar::CatalogSnapshot;
use openotch_ui::theme::Theme;

use super::super::BarState;
use super::super::model::{BarApps, BarCatalog};
use super::{IslandsScene, islands_scene};

/// Start Home with the catalog fixture.
pub(super) fn start(state: &mut BarState) {
    islands_scene(state, IslandsScene::Start, Theme::Haze);
}

/// Start Home with twenty pinned apps and six recent files.
pub(super) fn start_pinned_many(state: &mut BarState) {
    islands_scene(state, IslandsScene::StartPinnedMany, Theme::Haze);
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
    state.sync_app_icons();
}

/// Start Home with the recommended-files grid.
pub(super) fn start_recommended_many(state: &mut BarState) {
    islands_scene(state, IslandsScene::StartRecommendedMany, Theme::Haze);
}

/// Start Home with the second pinned cell focused.
pub(super) fn start_focus(state: &mut BarState) {
    islands_scene(state, IslandsScene::StartFocus, Theme::Haze);
}

/// Start Home with the account menu open above the footer avatar.
pub(super) fn start_account(state: &mut BarState) {
    islands_scene(state, IslandsScene::StartAccount, Theme::Haze);
}

/// Search with a matching query across the roster and catalog.
pub(super) fn search(state: &mut BarState) {
    islands_scene(state, IslandsScene::Search, Theme::Haze);
}

/// Search with a query that matches nothing.
pub(super) fn search_empty(state: &mut BarState) {
    islands_scene(state, IslandsScene::SearchEmpty, Theme::Haze);
}

/// Start search with apps and settings results plus the action pane.
pub(super) fn search_actions(state: &mut BarState) {
    islands_scene(state, IslandsScene::SearchActions, Theme::Haze);
}

/// Start search with the uninstall confirmation dialog open.
pub(super) fn search_confirm(state: &mut BarState) {
    islands_scene(state, IslandsScene::SearchConfirm, Theme::Haze);
}

/// Start search with the worker unavailable and no fallback hits.
pub(super) fn search_unavailable(state: &mut BarState) {
    islands_scene(state, IslandsScene::SearchUnavailable, Theme::Haze);
}

/// Start with the shared power menu open above the footer.
pub(super) fn power_menu(state: &mut BarState) {
    islands_scene(state, IslandsScene::PowerMenu, Theme::Haze);
}

/// The app jump menu anchored over the first app slot.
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
