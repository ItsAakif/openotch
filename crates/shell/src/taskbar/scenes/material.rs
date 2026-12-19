//! Material tonal panel scenes: the Material-only full panel set on the island canvas.
//!
//! Every builder arms the shared island scene for the Material theme, so the
//! Material-gated fixtures (catalog, recent, notifications command) stay in
//! one place and the existing Material rest, peek, secondary and overflow
//! scenes stay untouched.

use openotch_platform::taskbar::CatalogSnapshot;
use openotch_ui::theme::Theme;

use super::super::BarState;
use super::super::model::{BarApps, BarCatalog};
use super::{IslandsScene, islands_scene};

/// Start Home with twenty pinned apps and six recent files.
pub(super) fn start_pinned_many(state: &mut BarState) {
    islands_scene(state, IslandsScene::StartPinnedMany, Theme::Material);
}

/// All apps: the merged roster and catalog with letter sections.
///
/// Four installed entries across two letter sections keep every 48 pt row
/// inside the 468 pt room while still proving the running row, catalog-only
/// rows and the New chip; the live page scrolls when the catalog is longer.
pub(super) fn start_all(state: &mut BarState) {
    islands_scene(state, IslandsScene::StartAll, Theme::Material);
    let names = ["Calculator", "Calendar", "Camera", "Photos"];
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
    islands_scene(state, IslandsScene::StartRecommendedMany, Theme::Material);
}

/// Start Home with the second pinned cell focused.
pub(super) fn start_focus(state: &mut BarState) {
    islands_scene(state, IslandsScene::StartFocus, Theme::Material);
}

/// Start Home with the account menu open above the footer avatar.
pub(super) fn start_account(state: &mut BarState) {
    islands_scene(state, IslandsScene::StartAccount, Theme::Material);
}

/// Search with a query that matches nothing.
pub(super) fn search_empty(state: &mut BarState) {
    islands_scene(state, IslandsScene::SearchEmpty, Theme::Material);
}

/// Start search with apps and settings results plus the action pane.
pub(super) fn search_actions(state: &mut BarState) {
    islands_scene(state, IslandsScene::SearchActions, Theme::Material);
}

/// Start search with the uninstall confirmation dialog open.
pub(super) fn search_confirm(state: &mut BarState) {
    islands_scene(state, IslandsScene::SearchConfirm, Theme::Material);
}

/// Start search with the worker unavailable and no fallback hits.
pub(super) fn search_unavailable(state: &mut BarState) {
    islands_scene(state, IslandsScene::SearchUnavailable, Theme::Material);
}

/// Start with the shared power menu open above the footer.
pub(super) fn power_menu(state: &mut BarState) {
    islands_scene(state, IslandsScene::PowerMenu, Theme::Material);
}

/// Quick Settings with deterministic playing media and artwork.
pub(super) fn control_media(state: &mut BarState) {
    islands_scene(state, IslandsScene::ControlMedia, Theme::Material);
}

/// Quick Settings with mixed real states and the settings gear enabled.
pub(super) fn control_mixed(state: &mut BarState) {
    islands_scene(state, IslandsScene::ControlMixed, Theme::Material);
}

/// Quick Settings with every radio, audio, brightness and battery unavailable.
pub(super) fn control_unavailable(state: &mut BarState) {
    islands_scene(state, IslandsScene::ControlUnavailable, Theme::Material);
}

/// Quick Settings with Ethernet not connected and no battery reported.
pub(super) fn control_status(state: &mut BarState) {
    islands_scene(state, IslandsScene::ControlStatus, Theme::Material);
}

/// The Wi-Fi page with the connected SSID and mixed network fixture.
pub(super) fn control_wifi(state: &mut BarState) {
    islands_scene(state, IslandsScene::ControlWifi, Theme::Material);
}

/// The Wi-Fi inline detail card with the masked password editor open.
pub(super) fn control_wifi_password(state: &mut BarState) {
    islands_scene(state, IslandsScene::ControlWifiPassword, Theme::Material);
}

/// The Bluetooth page with a connected device at 20% and a paired device.
pub(super) fn control_bluetooth(state: &mut BarState) {
    islands_scene(state, IslandsScene::ControlBluetooth, Theme::Material);
}

/// The combined centre scrolled to its six-notification list.
pub(super) fn notifications_many(state: &mut BarState) {
    islands_scene(state, IslandsScene::NotificationsMany, Theme::Material);
}

/// The combined centre with an allowed listener and no notifications.
pub(super) fn notifications_empty(state: &mut BarState) {
    islands_scene(state, IslandsScene::NotificationsEmpty, Theme::Material);
}

/// The combined centre with notification access denied and its reason.
pub(super) fn notifications_denied(state: &mut BarState) {
    islands_scene(state, IslandsScene::NotificationsDenied, Theme::Material);
}
