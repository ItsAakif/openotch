//! Deterministic headless scenes for the bar themes.
//!
//! Every scene paints the same fixture roster, the fixed `9:41` clock and a
//! fixed date, so a snapshot is stable across runs. The scenes place the bar
//! `BAR_BOTTOM_MARGIN` above the bottom edge inside the full-display headless
//! window; the live overlay gets that margin from `OverlayPlacement::Edge`.

use openotch_platform::audio::AudioSnapshot;
use openotch_platform::brightness::BrightnessSnapshot;
use openotch_platform::media::MediaSnapshot;
use openotch_platform::network::NetworkSnapshot;
use openotch_platform::notifications::NotificationCommand;
use openotch_platform::taskbar::AppJumpList;
use openotch_platform::wifi::WifiIssue;
use openotch_ui::fonts;
use openotch_ui::rune::AppSpec;
use openotch_ui::theme::Theme;
use openotch_ui::tokens;

use super::account_menu::{AccountAction, AccountMenuState};
use super::flyout::{FlyoutKind, FlyoutState};
use super::model::{BarApps, BarCatalog, BarRecent, BarTray, MenuState};
use super::state::State;
use super::{
    BarMode, BarState, DockSize, FIXTURE_NOW_UNIX_SECS, PowerMenuState, QuickPage, RadioKind,
    RadioPending, RadioTarget, SearchAffordance, StartFocus, StartPage, TaskbarLayout,
    TrayOverflowUi, WifiConnecting, WifiFocus, WifiPasswordUi, view,
};

pub mod backdrop;
mod haze;
mod material;
mod nthing;
mod tray_overflow;
mod window_preview;

use nthing::{NthingScene, nthing_scene};

/// The bar application specification, including every snapshot scene.
#[must_use]
pub fn app_spec() -> AppSpec<BarState> {
    AppSpec {
        scenes: &[
            ("taskbar-off", off_scene),
            ("taskbar-replace", replace_scene),
            ("taskbar-replace-split", replace_split_scene),
            ("taskbar-replace-unconfirmed", replace_unconfirmed_scene),
            ("taskbar-ios", |state| dock_scene(state, DockScene::Rest)),
            ("taskbar-ios-magnify", |state| {
                dock_scene(state, DockScene::HoverPeak)
            }),
            ("taskbar-ios-hover-edge", |state| {
                dock_scene(state, DockScene::HoverEdge)
            }),
            ("taskbar-ios-peek", |state| {
                dock_scene(state, DockScene::Peek)
            }),
            ("taskbar-ios-revealed", |state| {
                dock_scene(state, DockScene::Revealed)
            }),
            ("taskbar-ios-running", |state| {
                dock_scene(state, DockScene::Running)
            }),
            ("taskbar-ios-multi-window", |state| {
                dock_scene(state, DockScene::MultiWindow)
            }),
            ("taskbar-ios-minimized", |state| {
                dock_scene(state, DockScene::Minimized)
            }),
            ("taskbar-ios-launch", |state| {
                dock_scene(state, DockScene::Launch)
            }),
            ("taskbar-ios-small", |state| {
                dock_scene(state, DockScene::Small)
            }),
            ("taskbar-ios-large", |state| {
                dock_scene(state, DockScene::Large)
            }),
            ("taskbar-ios-apps-dynamic", ios_apps_dynamic_scene),
            ("taskbar-ios-tray", |state| {
                dock_scene(state, DockScene::Tray)
            }),
            ("taskbar-ios-tray-overflow", |state| {
                dock_scene(state, DockScene::TrayOverflow)
            }),
            ("taskbar-ios-preview", ios_preview_scene),
            ("taskbar-material", |state| scene(state, Theme::Material)),
            ("taskbar-material-search-hidden", |state| {
                scene(state, Theme::Material);
                state.search_affordance = SearchAffordance::Hide;
            }),
            ("taskbar-material-preview", material_preview_scene),
            ("taskbar-material-menu", legacy_menu_scene),
            (
                "taskbar-material-tray-overflow",
                tray_overflow::material_tray_overflow,
            ),
            (
                "taskbar-material-tray-overflow-unavailable",
                tray_overflow::material_tray_overflow_unavailable,
            ),
            ("taskbar-material-apps-dynamic", material_apps_dynamic_scene),
            ("taskbar-overflow", overflow_scene),
        ],
        fonts: fonts::FONTS,
        families: (fonts::SANS_FAMILY, fonts::MONO_FAMILY),
        ..AppSpec::new(
            "Openotch Bar",
            (
                tokens::BAR_WIDTH,
                tokens::BAR_MAX_HEIGHT + tokens::BAR_THEME_BOTTOM_MARGIN,
            ),
            BarState::default,
            view,
        )
    }
}

/// Whether a scene name renders the three-island canvas.
///
/// Both island themes share one scene set and one overlay height, so the
/// headless path selects the island spec from the name prefix instead of
/// matching a theme.
#[must_use]
pub fn is_island_scene(name: &str) -> bool {
    name.starts_with("taskbar-islands")
        || name.starts_with("taskbar-material-islands")
        || name.starts_with("taskbar-haze-islands")
}

/// Whether a scene name renders the Nothing capsule canvas.
#[must_use]
pub fn is_nthing_scene(name: &str) -> bool {
    name.starts_with("taskbar-nothing")
}

/// Which app specification renders one `taskbar-*` scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarSceneClass {
    /// The legacy single-body bar canvas.
    Legacy,
    /// The three-island canvas.
    Islands,
    /// The adaptive 720 x 540 Nothing capsule canvas.
    Nothing,
}

/// Classify one scene name into the canvas spec that renders it.
#[must_use]
pub fn scene_class(name: &str) -> BarSceneClass {
    if is_island_scene(name) {
        BarSceneClass::Islands
    } else if is_nthing_scene(name) {
        BarSceneClass::Nothing
    } else {
        BarSceneClass::Legacy
    }
}

/// The three-island application specification, with its own taller canvas so
/// the panels above the islands are inside the snapshot.
#[must_use]
pub fn island_app_spec() -> AppSpec<BarState> {
    AppSpec {
        scenes: &[
            ("taskbar-islands", |state| {
                islands_scene(state, IslandsScene::Rest, Theme::Ios)
            }),
            ("taskbar-islands-start", |state| {
                islands_scene(state, IslandsScene::Start, Theme::Ios)
            }),
            ("taskbar-islands-search", |state| {
                islands_scene(state, IslandsScene::Search, Theme::Ios)
            }),
            ("taskbar-islands-start-pinned-many", |state| {
                islands_scene(state, IslandsScene::StartPinnedMany, Theme::Ios)
            }),
            ("taskbar-islands-start-all", |state| {
                islands_scene(state, IslandsScene::StartAll, Theme::Ios)
            }),
            ("taskbar-islands-start-recommended-many", |state| {
                islands_scene(state, IslandsScene::StartRecommendedMany, Theme::Ios)
            }),
            ("taskbar-islands-start-focus", |state| {
                islands_scene(state, IslandsScene::StartFocus, Theme::Ios)
            }),
            ("taskbar-islands-start-account", |state| {
                islands_scene(state, IslandsScene::StartAccount, Theme::Ios)
            }),
            ("taskbar-islands-search-empty", |state| {
                islands_scene(state, IslandsScene::SearchEmpty, Theme::Ios)
            }),
            ("taskbar-islands-search-actions", |state| {
                islands_scene(state, IslandsScene::SearchActions, Theme::Ios)
            }),
            ("taskbar-islands-search-confirm", |state| {
                islands_scene(state, IslandsScene::SearchConfirm, Theme::Ios)
            }),
            ("taskbar-islands-search-msix-confirm", |state| {
                islands_scene(state, IslandsScene::SearchMsixConfirm, Theme::Ios)
            }),
            ("taskbar-islands-search-unavailable", |state| {
                islands_scene(state, IslandsScene::SearchUnavailable, Theme::Ios)
            }),
            ("taskbar-islands-search-icon", |state| {
                islands_scene(state, IslandsScene::SearchIcon, Theme::Ios)
            }),
            ("taskbar-islands-search-hidden", |state| {
                islands_scene(state, IslandsScene::SearchHidden, Theme::Ios)
            }),
            ("taskbar-islands-power-menu", |state| {
                islands_scene(state, IslandsScene::PowerMenu, Theme::Ios)
            }),
            ("taskbar-islands-control", |state| {
                islands_scene(state, IslandsScene::Control, Theme::Ios)
            }),
            ("taskbar-islands-control-media", |state| {
                islands_scene(state, IslandsScene::ControlMedia, Theme::Ios)
            }),
            ("taskbar-islands-control-mixed", |state| {
                islands_scene(state, IslandsScene::ControlMixed, Theme::Ios)
            }),
            ("taskbar-islands-control-unavailable", |state| {
                islands_scene(state, IslandsScene::ControlUnavailable, Theme::Ios)
            }),
            ("taskbar-islands-control-status", |state| {
                islands_scene(state, IslandsScene::ControlStatus, Theme::Ios)
            }),
            ("taskbar-islands-control-optimistic", |state| {
                islands_scene(state, IslandsScene::ControlOptimistic, Theme::Ios)
            }),
            ("taskbar-islands-control-wifi", |state| {
                islands_scene(state, IslandsScene::ControlWifi, Theme::Ios)
            }),
            ("taskbar-islands-control-wifi-unavailable", |state| {
                islands_scene(state, IslandsScene::ControlWifiUnavailable, Theme::Ios)
            }),
            ("taskbar-islands-control-wifi-password", |state| {
                islands_scene(state, IslandsScene::ControlWifiPassword, Theme::Ios)
            }),
            ("taskbar-islands-control-wifi-connecting", |state| {
                islands_scene(state, IslandsScene::ControlWifiConnecting, Theme::Ios)
            }),
            ("taskbar-islands-control-wifi-radio-off", |state| {
                islands_scene(state, IslandsScene::ControlWifiRadioOff, Theme::Ios)
            }),
            ("taskbar-islands-control-wifi-empty", |state| {
                islands_scene(state, IslandsScene::ControlWifiEmpty, Theme::Ios)
            }),
            ("taskbar-islands-control-bluetooth", |state| {
                islands_scene(state, IslandsScene::ControlBluetooth, Theme::Ios)
            }),
            ("taskbar-islands-control-bluetooth-unavailable", |state| {
                islands_scene(state, IslandsScene::ControlBluetoothUnavailable, Theme::Ios)
            }),
            ("taskbar-islands-control-bluetooth-radio-off", |state| {
                islands_scene(state, IslandsScene::ControlBluetoothRadioOff, Theme::Ios)
            }),
            ("taskbar-islands-control-bluetooth-empty", |state| {
                islands_scene(state, IslandsScene::ControlBluetoothEmpty, Theme::Ios)
            }),
            ("taskbar-islands-notifications", |state| {
                islands_scene(state, IslandsScene::Notifications, Theme::Ios)
            }),
            ("taskbar-islands-notifications-many", |state| {
                islands_scene(state, IslandsScene::NotificationsMany, Theme::Ios)
            }),
            ("taskbar-islands-notifications-empty", |state| {
                islands_scene(state, IslandsScene::NotificationsEmpty, Theme::Ios)
            }),
            ("taskbar-islands-notifications-denied", |state| {
                islands_scene(state, IslandsScene::NotificationsDenied, Theme::Ios)
            }),
            (
                "taskbar-islands-tray-overflow",
                tray_overflow::islands_tray_overflow,
            ),
            (
                "taskbar-islands-tray-overflow-unavailable",
                tray_overflow::islands_tray_overflow_unavailable,
            ),
            ("taskbar-islands-calendar", |state| {
                islands_scene(state, IslandsScene::Calendar, Theme::Ios)
            }),
            ("taskbar-islands-preview", |state| {
                islands_scene(state, IslandsScene::Preview, Theme::Ios)
            }),
            ("taskbar-islands-preview-many", islands_preview_many_scene),
            (
                "taskbar-islands-preview-unavailable",
                islands_preview_unavailable_scene,
            ),
            ("taskbar-islands-menu", |state| {
                islands_scene(state, IslandsScene::Menu, Theme::Ios)
            }),
            ("taskbar-islands-app-menu-disabled", |state| {
                islands_scene(state, IslandsScene::MenuDisabled, Theme::Ios)
            }),
            ("taskbar-islands-secondary", |state| {
                islands_scene(state, IslandsScene::Secondary, Theme::Ios)
            }),
            ("taskbar-islands-peek", |state| {
                islands_scene(state, IslandsScene::Peek, Theme::Ios)
            }),
            ("taskbar-islands-overflow", |state| {
                islands_scene(state, IslandsScene::Overflow, Theme::Ios)
            }),
            ("taskbar-islands-apps-dynamic", |state| {
                islands_apps_dynamic_scene(state, Theme::Ios, 12)
            }),
            ("taskbar-material-islands", |state| {
                islands_scene(state, IslandsScene::Rest, Theme::Material)
            }),
            ("taskbar-material-islands-start", |state| {
                islands_scene(state, IslandsScene::Start, Theme::Material)
            }),
            ("taskbar-material-islands-search", |state| {
                islands_scene(state, IslandsScene::Search, Theme::Material)
            }),
            ("taskbar-material-islands-control", |state| {
                islands_scene(state, IslandsScene::Control, Theme::Material)
            }),
            ("taskbar-material-islands-notifications", |state| {
                islands_scene(state, IslandsScene::Notifications, Theme::Material)
            }),
            ("taskbar-material-islands-calendar", |state| {
                islands_scene(state, IslandsScene::Calendar, Theme::Material)
            }),
            ("taskbar-material-islands-preview", |state| {
                islands_scene(state, IslandsScene::Preview, Theme::Material)
            }),
            ("taskbar-material-islands-menu", |state| {
                islands_scene(state, IslandsScene::Menu, Theme::Material)
            }),
            ("taskbar-material-islands-menu-long", |state| {
                islands_scene(state, IslandsScene::MenuLong, Theme::Material)
            }),
            ("taskbar-material-islands-secondary", |state| {
                islands_scene(state, IslandsScene::Secondary, Theme::Material)
            }),
            ("taskbar-material-islands-peek", |state| {
                islands_scene(state, IslandsScene::Peek, Theme::Material)
            }),
            ("taskbar-material-islands-overflow", |state| {
                islands_scene(state, IslandsScene::Overflow, Theme::Material)
            }),
            ("taskbar-material-islands-apps-dynamic", |state| {
                islands_apps_dynamic_scene(state, Theme::Material, 10)
            }),
            (
                "taskbar-material-islands-start-pinned-many",
                material::start_pinned_many,
            ),
            ("taskbar-material-islands-start-all", material::start_all),
            (
                "taskbar-material-islands-start-recommended-many",
                material::start_recommended_many,
            ),
            (
                "taskbar-material-islands-start-focus",
                material::start_focus,
            ),
            (
                "taskbar-material-islands-start-account",
                material::start_account,
            ),
            (
                "taskbar-material-islands-search-empty",
                material::search_empty,
            ),
            (
                "taskbar-material-islands-search-actions",
                material::search_actions,
            ),
            (
                "taskbar-material-islands-search-confirm",
                material::search_confirm,
            ),
            (
                "taskbar-material-islands-search-unavailable",
                material::search_unavailable,
            ),
            ("taskbar-material-islands-power-menu", material::power_menu),
            (
                "taskbar-material-islands-control-media",
                material::control_media,
            ),
            (
                "taskbar-material-islands-control-mixed",
                material::control_mixed,
            ),
            (
                "taskbar-material-islands-control-unavailable",
                material::control_unavailable,
            ),
            (
                "taskbar-material-islands-control-status",
                material::control_status,
            ),
            (
                "taskbar-material-islands-control-wifi",
                material::control_wifi,
            ),
            (
                "taskbar-material-islands-control-wifi-password",
                material::control_wifi_password,
            ),
            (
                "taskbar-material-islands-control-bluetooth",
                material::control_bluetooth,
            ),
            (
                "taskbar-material-islands-notifications-many",
                material::notifications_many,
            ),
            (
                "taskbar-material-islands-notifications-empty",
                material::notifications_empty,
            ),
            (
                "taskbar-material-islands-notifications-denied",
                material::notifications_denied,
            ),
            (
                "taskbar-material-islands-tray-overflow",
                tray_overflow::material_islands_tray_overflow,
            ),
            (
                "taskbar-material-islands-tray-overflow-empty",
                tray_overflow::material_islands_tray_overflow_empty,
            ),
            (
                "taskbar-material-islands-tray-overflow-many",
                tray_overflow::material_islands_tray_overflow_many,
            ),
            ("taskbar-haze-islands", |state| {
                islands_scene(state, IslandsScene::Rest, Theme::Haze)
            }),
            (
                "taskbar-haze-islands-tray-overflow",
                tray_overflow::haze_islands_tray_overflow,
            ),
            ("taskbar-haze-islands-peek", |state| {
                islands_scene(state, IslandsScene::Peek, Theme::Haze)
            }),
            ("taskbar-haze-islands-secondary", |state| {
                islands_scene(state, IslandsScene::Secondary, Theme::Haze)
            }),
            ("taskbar-haze-islands-start", haze::start),
            (
                "taskbar-haze-islands-start-pinned-many",
                haze::start_pinned_many,
            ),
            ("taskbar-haze-islands-start-all", haze::start_all),
            (
                "taskbar-haze-islands-start-recommended-many",
                haze::start_recommended_many,
            ),
            ("taskbar-haze-islands-start-focus", haze::start_focus),
            ("taskbar-haze-islands-start-account", haze::start_account),
            ("taskbar-haze-islands-search", haze::search),
            ("taskbar-haze-islands-search-empty", haze::search_empty),
            ("taskbar-haze-islands-search-actions", haze::search_actions),
            ("taskbar-haze-islands-search-confirm", haze::search_confirm),
            (
                "taskbar-haze-islands-search-unavailable",
                haze::search_unavailable,
            ),
            ("taskbar-haze-islands-search-apps", haze::search_apps),
            ("taskbar-haze-islands-search-hidden", |state| {
                islands_scene(state, IslandsScene::SearchHidden, Theme::Haze)
            }),
            ("taskbar-haze-islands-power-menu", haze::power_menu),
            ("taskbar-haze-islands-menu", haze::menu),
            ("taskbar-haze-islands-preview", haze::preview),
            ("taskbar-haze-islands-overflow", haze::overflow),
            ("taskbar-haze-islands-apps-dynamic", |state| {
                islands_apps_dynamic_scene(state, Theme::Haze, 12)
            }),
            ("taskbar-haze-islands-control", haze::control),
            ("taskbar-haze-islands-control-media", haze::control_media),
            ("taskbar-haze-islands-control-mixed", haze::control_mixed),
            (
                "taskbar-haze-islands-control-unavailable",
                haze::control_unavailable,
            ),
            ("taskbar-haze-islands-control-status", haze::control_status),
            ("taskbar-haze-islands-control-wifi", haze::control_wifi),
            (
                "taskbar-haze-islands-control-bluetooth",
                haze::control_bluetooth,
            ),
            ("taskbar-haze-islands-notifications", haze::notifications),
            ("taskbar-haze-islands-calendar", haze::calendar),
            (
                "taskbar-haze-islands-notifications-many",
                haze::notifications_many,
            ),
            (
                "taskbar-haze-islands-notifications-empty",
                haze::notifications_empty,
            ),
            (
                "taskbar-haze-islands-notifications-denied",
                haze::notifications_denied,
            ),
        ],
        fonts: fonts::FONTS,
        families: (fonts::SANS_FAMILY, fonts::MONO_FAMILY),
        ..AppSpec::new(
            "Openotch Islands",
            (tokens::BAR_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT),
            BarState::default,
            view,
        )
    }
}

/// The Nothing application specification, with its own adaptive 720 x 540 canvas.
///
/// It carries the resting capsule plus every panel family at 100%: Start, All
/// apps, Search, Quick Settings, the combined notification centre/calendar,
/// overflow, jump menu, preview and the power menu. The 150% baselines render
/// the same named scenes with `--scale 1.5`.
#[must_use]
pub fn nthing_app_spec() -> AppSpec<BarState> {
    AppSpec {
        scenes: &[
            ("taskbar-nothing", |state| {
                nthing_scene(state, NthingScene::Rest)
            }),
            ("taskbar-nothing-start", |state| {
                nthing_scene(state, NthingScene::Start)
            }),
            ("taskbar-nothing-start-pinned-many", |state| {
                nthing_scene(state, NthingScene::StartPinnedMany)
            }),
            ("taskbar-nothing-start-all", |state| {
                nthing_scene(state, NthingScene::StartAll)
            }),
            ("taskbar-nothing-start-recommended-many", |state| {
                nthing_scene(state, NthingScene::StartRecommendedMany)
            }),
            ("taskbar-nothing-start-focus", |state| {
                nthing_scene(state, NthingScene::StartFocus)
            }),
            ("taskbar-nothing-start-account", |state| {
                nthing_scene(state, NthingScene::StartAccount)
            }),
            ("taskbar-nothing-search", |state| {
                nthing_scene(state, NthingScene::Search)
            }),
            ("taskbar-nothing-search-empty", |state| {
                nthing_scene(state, NthingScene::SearchEmpty)
            }),
            ("taskbar-nothing-search-actions", |state| {
                nthing_scene(state, NthingScene::SearchActions)
            }),
            ("taskbar-nothing-search-confirm", |state| {
                nthing_scene(state, NthingScene::SearchConfirm)
            }),
            ("taskbar-nothing-search-unavailable", |state| {
                nthing_scene(state, NthingScene::SearchUnavailable)
            }),
            ("taskbar-nothing-search-icon", |state| {
                nthing_scene(state, NthingScene::SearchIcon)
            }),
            ("taskbar-nothing-search-hidden", |state| {
                nthing_scene(state, NthingScene::SearchHidden)
            }),
            ("taskbar-nothing-control", |state| {
                nthing_scene(state, NthingScene::Control)
            }),
            ("taskbar-nothing-control-media", |state| {
                nthing_scene(state, NthingScene::ControlMedia)
            }),
            ("taskbar-nothing-control-mixed", |state| {
                nthing_scene(state, NthingScene::ControlMixed)
            }),
            ("taskbar-nothing-control-unavailable", |state| {
                nthing_scene(state, NthingScene::ControlUnavailable)
            }),
            ("taskbar-nothing-control-status", |state| {
                nthing_scene(state, NthingScene::ControlStatus)
            }),
            ("taskbar-nothing-control-wifi", |state| {
                nthing_scene(state, NthingScene::ControlWifi)
            }),
            ("taskbar-nothing-control-bluetooth", |state| {
                nthing_scene(state, NthingScene::ControlBluetooth)
            }),
            ("taskbar-nothing-notifications", |state| {
                nthing_scene(state, NthingScene::Notifications)
            }),
            ("taskbar-nothing-calendar", |state| {
                nthing_scene(state, NthingScene::Calendar)
            }),
            ("taskbar-nothing-notifications-many", |state| {
                nthing_scene(state, NthingScene::NotificationsMany)
            }),
            ("taskbar-nothing-notifications-empty", |state| {
                nthing_scene(state, NthingScene::NotificationsEmpty)
            }),
            ("taskbar-nothing-notifications-denied", |state| {
                nthing_scene(state, NthingScene::NotificationsDenied)
            }),
            ("taskbar-nothing-overflow", |state| {
                nthing_scene(state, NthingScene::Overflow)
            }),
            ("taskbar-nothing-apps-dynamic", nthing_apps_dynamic_scene),
            ("taskbar-nothing-tray-overflow", |state| {
                nthing_scene(state, NthingScene::TrayOverflow)
            }),
            ("taskbar-nothing-menu", |state| {
                nthing_scene(state, NthingScene::Menu)
            }),
            ("taskbar-nothing-preview", |state| {
                nthing_scene(state, NthingScene::Preview)
            }),
            ("taskbar-nothing-power-menu", |state| {
                nthing_scene(state, NthingScene::PowerMenu)
            }),
        ],
        fonts: fonts::FONTS,
        families: (fonts::SANS_FAMILY, fonts::MONO_FAMILY),
        ..AppSpec::new(
            "Openotch Nothing",
            (tokens::BAR_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT),
            BarState::default,
            view,
        )
    }
}

/// The island states that change the fixture, panel or pointer.
#[derive(Clone, Copy)]
enum IslandsScene {
    Rest,
    Start,
    StartPinnedMany,
    StartAll,
    StartRecommendedMany,
    StartFocus,
    StartAccount,
    Search,
    SearchEmpty,
    SearchActions,
    SearchConfirm,
    SearchMsixConfirm,
    SearchUnavailable,
    SearchIcon,
    SearchHidden,
    PowerMenu,
    Control,
    ControlMedia,
    ControlMixed,
    ControlUnavailable,
    ControlStatus,
    ControlOptimistic,
    ControlWifi,
    ControlWifiUnavailable,
    ControlWifiPassword,
    ControlWifiConnecting,
    ControlWifiRadioOff,
    ControlWifiEmpty,
    ControlBluetooth,
    ControlBluetoothUnavailable,
    ControlBluetoothRadioOff,
    ControlBluetoothEmpty,
    Notifications,
    NotificationsMany,
    NotificationsEmpty,
    NotificationsDenied,
    Calendar,
    Preview,
    Menu,
    MenuDisabled,
    MenuLong,
    Secondary,
    Peek,
    Overflow,
}

/// One deterministic three-island scene for one island theme.
fn islands_scene(state: &mut BarState, kind: IslandsScene, theme: Theme) {
    scene(state, theme);
    // The island left plate has always painted its editable field; pin the
    // fixture affordance explicitly so the existing island hashes stay stable.
    state.search_affordance = SearchAffordance::Field;
    state.islands = true;
    state.edge_inset = tokens::BAR_ISLAND_MARGIN;
    // Island scenes keep the measured tray fixture visible; the hidden-tray
    // layout is covered by geometry/unit tests.
    state.taskbar_tray = true;
    let frame = super::islands::frame(state);
    match kind {
        IslandsScene::Rest => {}
        IslandsScene::SearchIcon => {
            state.search_affordance = SearchAffordance::Icon;
            state.islands = true;
            state.edge_inset = tokens::BAR_ISLAND_MARGIN;
        }
        IslandsScene::SearchHidden => {
            state.search_affordance = SearchAffordance::Hide;
            state.islands = true;
            state.edge_inset = tokens::BAR_ISLAND_MARGIN;
        }
        IslandsScene::Start => {
            if matches!(theme, Theme::Ios | Theme::Haze | Theme::Material) {
                state.catalog = BarCatalog::fixture();
            }
            seed_fixture_start_pins(state);
            state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
        }
        IslandsScene::StartPinnedMany => {
            state.apps = BarApps::fixture_pinned_many();
            state.catalog = BarCatalog::fixture();
            state.recent = BarRecent::fixture();
            state.sync_start_pins(&BarApps::fixture_start_pins());
            state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
        }
        IslandsScene::StartAll => {
            // A short catalog keeps the sections, running row and New chip
            // inside the snapshot while the live page still scrolls.
            let mut snapshot = state.apps.snapshot.clone();
            snapshot.apps.retain(|app| app.name == "Calculator");
            state.apps.apply(snapshot);
            let names = [
                "Calculator",
                "Photos",
                "Settings",
                "Snipping Tool",
                "Sticky Notes",
            ];
            let entries = BarApps::fixture_catalog()
                .entries
                .into_iter()
                .filter(|entry| names.contains(&entry.name.as_str()))
                .collect();
            state.catalog = BarCatalog::default();
            state
                .catalog
                .apply(openotch_platform::taskbar::CatalogSnapshot {
                    entries,
                    unavailable: None,
                });
            state.start_page = StartPage::All;
            state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
        }
        IslandsScene::StartRecommendedMany => {
            state.catalog = BarCatalog::fixture();
            state.recent = BarRecent::fixture();
            seed_fixture_start_pins(state);
            state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
        }
        IslandsScene::StartFocus => {
            state.catalog = BarCatalog::fixture();
            seed_fixture_start_pins(state);
            state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
            state.start_focus = Some(StartFocus::Pinned(1));
        }
        IslandsScene::StartAccount => {
            state.catalog = BarCatalog::fixture();
            state.recent = BarRecent::fixture();
            seed_fixture_start_pins(state);
            state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
            state.account_menu = AccountMenuState::Open {
                focus: Some(AccountAction::ChangeAccountSettings),
            };
        }
        IslandsScene::Search => {
            state.catalog = BarCatalog::fixture();
            seed_search(state, "notes");
            select_file_hit(state);
            state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
        }
        IslandsScene::SearchEmpty => {
            state.catalog = BarCatalog::fixture();
            seed_search(state, "zzz");
            state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
        }
        IslandsScene::SearchActions => {
            state.catalog = BarCatalog::fixture();
            seed_search(state, "co");
            state.search.pane = crate::search::SearchPane::Actions;
            state.search.action_focus = Some(openotch_platform::search::SearchActionKind::Open);
            state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
        }
        IslandsScene::SearchConfirm => {
            state.catalog = BarCatalog::fixture();
            seed_search(state, "aurora");
            state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
            state.apply_search_event(crate::search::SearchUiEvent::SelectAction(
                openotch_platform::search::SearchActionKind::Uninstall,
            ));
        }
        IslandsScene::SearchMsixConfirm => {
            state.catalog = BarCatalog::fixture();
            seed_search(state, "cobalt");
            select_packaged_app_hit(state);
            state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
            state.apply_search_event(crate::search::SearchUiEvent::SelectAction(
                openotch_platform::search::SearchActionKind::Uninstall,
            ));
        }
        IslandsScene::SearchUnavailable => {
            seed_search_unavailable(state, "note", "The search worker could not start");
            state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
        }
        IslandsScene::PowerMenu => {
            state.catalog = BarCatalog::fixture();
            state.recent = BarRecent::fixture();
            seed_fixture_start_pins(state);
            state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
            state.power_menu = PowerMenuState::Open {
                armed: None,
                focus: None,
            };
        }
        IslandsScene::Control => {
            state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, frame.right);
        }
        IslandsScene::ControlMedia => {
            state.tray.apply_media(BarTray::fixture_media_with_art());
            state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, frame.right);
        }
        IslandsScene::ControlMixed => {
            state.tray.network = NetworkSnapshot::connected("Ethernet 2");
            state.tray.radios.wifi = Some(true);
            state.tray.radios.bluetooth = Some(false);
            state.tray.audio.available = true;
            state.tray.audio.muted = true;
            state.tray.audio.volume_percent = 45;
            state.tray.audio.output_name = Some(String::from("Speakers"));
            state.tray.brightness.supported = true;
            state.tray.brightness.percent = Some(64);
            state.tray.system.snapshot.battery_percent = Some(31);
            state.tray.system.snapshot.charging = Some(false);
            state.settings_available = true;
            state.tray.apply_media(BarTray::fixture_media_with_art());
            state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, frame.right);
        }
        IslandsScene::ControlUnavailable => {
            state.tray.network =
                NetworkSnapshot::unavailable_reason("Windows could not read Ethernet adapters");
            state.tray.radios.wifi = None;
            state.tray.radios.bluetooth = None;
            state.tray.wifi = BarTray::fixture_wifi_unavailable("Access denied by Windows");
            state.tray.bluetooth =
                BarTray::fixture_bluetooth_unavailable("Access denied by Windows");
            state.tray.audio = AudioSnapshot::unavailable();
            state.tray.brightness = BrightnessSnapshot::unsupported();
            state.tray.system.snapshot.battery_percent = None;
            state.tray.system.snapshot.charging = None;
            state.tray.apply_media(MediaSnapshot::empty());
            state.settings_available = false;
            state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, frame.right);
        }
        IslandsScene::ControlStatus => {
            state.tray.network = NetworkSnapshot::not_connected();
            state.tray.system.snapshot.battery_percent = None;
            state.tray.system.snapshot.charging = Some(false);
            state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, frame.right);
        }
        IslandsScene::ControlOptimistic => {
            state.tray.radios.wifi = Some(true);
            state.tray.radios.bluetooth = Some(false);
            state.radio_pending = Some(RadioPending {
                target: RadioTarget {
                    kind: RadioKind::Wifi,
                    on: false,
                },
                deadline: 4.0,
            });
            state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, frame.right);
        }
        IslandsScene::ControlWifi => {
            state.tray.wifi = BarTray::fixture_wifi();
            state.quick_page = QuickPage::Wifi;
            state.wifi_focus = None;
            state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, frame.right);
        }
        IslandsScene::ControlWifiUnavailable => {
            state.tray.radios.wifi = Some(true);
            state.tray.wifi = BarTray::fixture_wifi_issue(WifiIssue::AccessDenied);
            state.quick_page = QuickPage::Wifi;
            state.wifi_focus = None;
            state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, frame.right);
        }
        IslandsScene::ControlWifiPassword => {
            let mut snapshot = BarTray::fixture_wifi();
            snapshot
                .networks
                .retain(|network| network.ssid == "HomeNet" || network.ssid == "Cafe Secure");
            state.tray.wifi = snapshot;
            state.quick_page = QuickPage::Wifi;
            state.wifi_focus = Some(WifiFocus::Password);
            state.wifi_password.open = true;
            state.wifi_password.ssid = String::from("Cafe Secure");
            state.wifi_password.edit.replace_text("lantern-secret");
            state.wifi_password.connect_automatically = true;
            state.wifi_password.error = None;
            state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, frame.right);
        }
        IslandsScene::ControlWifiConnecting => {
            state.tray.wifi = BarTray::fixture_wifi();
            state.quick_page = QuickPage::Wifi;
            state.wifi_connecting = Some(WifiConnecting {
                ssid: String::from("Office 5G"),
                deadline: 16.0,
            });
            state.wifi_focus = None;
            state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, frame.right);
        }
        IslandsScene::ControlWifiRadioOff => {
            state.tray.radios.wifi = Some(false);
            state.tray.wifi = BarTray::fixture_wifi_issue(WifiIssue::RadioOff);
            state.quick_page = QuickPage::Wifi;
            state.wifi_focus = None;
            state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, frame.right);
        }
        IslandsScene::ControlWifiEmpty => {
            state.tray.wifi = BarTray::fixture_wifi_empty();
            state.quick_page = QuickPage::Wifi;
            state.wifi_focus = None;
            state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, frame.right);
        }
        IslandsScene::ControlBluetooth => {
            state.tray.bluetooth = BarTray::fixture_bluetooth();
            state.quick_page = QuickPage::Bluetooth;
            state.bluetooth_focus = None;
            state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, frame.right);
        }
        IslandsScene::ControlBluetoothUnavailable => {
            state.tray.radios.bluetooth = Some(true);
            state.tray.bluetooth =
                BarTray::fixture_bluetooth_unavailable("Access denied by Windows");
            state.quick_page = QuickPage::Bluetooth;
            state.bluetooth_focus = None;
            state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, frame.right);
        }
        IslandsScene::ControlBluetoothRadioOff => {
            state.tray.radios.bluetooth = Some(false);
            state.tray.bluetooth = BarTray::fixture_bluetooth();
            state.quick_page = QuickPage::Bluetooth;
            state.bluetooth_focus = None;
            state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, frame.right);
        }
        IslandsScene::ControlBluetoothEmpty => {
            state.tray.radios.bluetooth = Some(true);
            state.tray.bluetooth = BarTray::fixture_bluetooth_empty();
            state.quick_page = QuickPage::Bluetooth;
            state.bluetooth_focus = None;
            state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, frame.right);
        }
        IslandsScene::Notifications => {
            if matches!(theme, Theme::Ios | Theme::Haze | Theme::Material) {
                state.tray.notifications_tx = Some(notifications_sender());
            }
            state.flyout = FlyoutState::open(FlyoutKind::Notifications, frame.right);
        }
        IslandsScene::NotificationsMany => {
            state.tray.notifications = BarTray::fixture_notifications_many();
            state.tray.notifications_tx = Some(notifications_sender());
            state.flyout = FlyoutState::open(FlyoutKind::Notifications, frame.right);
        }
        IslandsScene::NotificationsEmpty => {
            state.tray.notifications = BarTray::fixture_notifications_empty();
            state.flyout = FlyoutState::open(FlyoutKind::Notifications, frame.right);
        }
        IslandsScene::NotificationsDenied => {
            state.tray.notifications = BarTray::fixture_notifications_denied();
            state.flyout = FlyoutState::open(FlyoutKind::Notifications, frame.right);
        }
        IslandsScene::Calendar => {
            if matches!(theme, Theme::Ios | Theme::Haze | Theme::Material) {
                state.tray.notifications_tx = Some(notifications_sender());
            }
            state.flyout = FlyoutState::open(FlyoutKind::Calendar, frame.right);
        }
        IslandsScene::Preview => {
            // Hover and point at the same slot with deterministic parity cards:
            // the peak, magnify label and preview anchor all name one app.
            window_preview::islands_preview(state, theme);
        }
        IslandsScene::Menu => {
            // Anchor the menu on the slot of the app it belongs to, not on the
            // island's centre: the fixture's first app is File Explorer, which
            // sits two slots into the visible order. The iOS menu shows the
            // full fixture jump list; the taller-row themes show the compact
            // fixture so every standard row fits the 744 pt overlay.
            let (index, jump) = match theme {
                Theme::Ios => (0, super::app_menu::fixture_jump_list()),
                // Material's 48 pt rows fit one window plus one section; the
                // scene anchors on Notepad, whose single window is that row.
                Theme::Material => (1, super::app_menu::fixture_single_jump_list()),
                _ => (0, super::app_menu::fixture_compact_jump_list()),
            };
            seed_fixture_app_menu(state, theme, index, jump);
        }
        IslandsScene::MenuDisabled => {
            // Calculator is packaged and has no window: every file-backed and
            // window-backed row is honestly disabled, pins stay enabled.
            state.catalog = BarCatalog::fixture();
            let index = 2;
            if let Some(app) = state.apps.snapshot.apps.get_mut(index) {
                app.windows.clear();
                app.running = false;
                app.foreground = false;
            }
            seed_fixture_app_menu(state, theme, index, AppJumpList::default());
        }
        IslandsScene::MenuLong => {
            // The long fixture list overflows the bounded menu on tall-row
            // themes and proves scroll capping stays inside the overlay.
            state.catalog = BarCatalog::fixture();
            seed_fixture_app_menu(state, theme, 0, super::app_menu::fixture_long_jump_list());
        }
        IslandsScene::Secondary => {
            state.is_primary = false;
        }
        IslandsScene::Peek => {
            state.auto_hide = true;
            state.visibility = State::Peek;
        }
        IslandsScene::Overflow => {
            state.apps = BarApps::fixture_overflow();
            let frame = super::islands::frame(state);
            state.flyout = FlyoutState::open(FlyoutKind::Overflow, frame.middle);
        }
    }
    state.sync_app_icons();
    seed_search_fixture_icons(state);
}

/// Configure one deterministic bar scene.
fn scene(state: &mut BarState, theme: Theme) {
    state.theme = theme;
    state.set_fixture_wallpaper(crate::glass::FIXTURE_GLASS_BLUR);
    state.mode = BarMode::Takeover;
    // Legacy single-body scenes keep the compact search icon they always drew.
    state.search_affordance = SearchAffordance::Icon;
    state.search_engine = openotch_platform::search::SearchEngine::Windows;
    state.layout = TaskbarLayout::Centered;
    state.dock_size = DockSize::Medium;
    state.taskbar_tray = false;
    state.visibility = State::Shown;
    state.auto_hide = false;
    state.accent = match theme {
        Theme::Nthing => tokens::NOTHING_ACCENT,
        Theme::Haze => tokens::HAZE_ACCENT,
        Theme::Material => tokens::MATERIAL_SECONDARY,
        Theme::Ios => tokens::ACCENT_CYAN,
    };
    state.apps = BarApps::fixture();
    state.catalog = BarCatalog::default();
    state.recent = BarRecent::default();
    state.tray = BarTray::fixture();
    state.menu = None;
    state.flyout = FlyoutState::None;
    state.power_menu = PowerMenuState::Closed;
    state.account_menu = AccountMenuState::Closed;
    state.now_unix_secs = FIXTURE_NOW_UNIX_SECS;
    state.settings_available = false;
    state.user_name = String::from(super::DEFAULT_USER_NAME);
    state.edge_inset = theme_bottom_margin(theme);
    state.clock_label = String::from("9:41");
    state.clock_ampm = String::from("9:41 AM");
    state.date_label = String::from("Sunday, December 6");
    state.today_ymd = (2026, 12, 6);
    state.centre_month = (2026, 12);
    state.clock_hhmm = u16::MAX;
    state.hovered = None;
    state.pointer_x = None;
    state.dock_bounce = None;
    state.notice = None;
    state.start_page = StartPage::Home;
    state.start_focus = None;
    state.quick_page = QuickPage::Root;
    state.radio_pending = None;
    state.wifi_focus = None;
    state.wifi_password = WifiPasswordUi::default();
    state.wifi_connecting = None;
    state.wifi_watching = false;
    state.bluetooth_focus = None;
    state.bluetooth_watching = false;
    state.tray_overflow = TrayOverflowUi::default();
    state.search = crate::search::SearchUiState::default();
    state.start_pins.clear();
    state.start_pins_tx = None;
    state.search_tx = None;
    state.search_action_tx = None;
    state.clipboard_tx = None;
    state.set_search_text("");
    state.sync_app_icons();
}

/// Seed the deterministic app menu for one fixture app and jump list.
fn seed_fixture_app_menu(state: &mut BarState, _theme: Theme, index: usize, jump: AppJumpList) {
    let visible = state.apps.ordered();
    let frame = super::islands::frame(state);
    let Some(app) = state.apps.snapshot.apps.get(index) else {
        return;
    };
    let id = app.id.clone();
    let slot = visible
        .iter()
        .position(|&candidate| candidate == index)
        .unwrap_or(0);
    state.catalog = BarCatalog::fixture();
    state.app_menu = super::app_menu::AppMenuUi {
        jump_app: Some(id.clone()),
        jump,
        requested: true,
    };
    state.menu = Some(MenuState {
        x: super::islands::middle_slot_center(state, frame.middle, slot, visible.len()),
        y: frame.middle.y,
        app: Some(id),
    });
}

/// Legacy Material app menu above the app strip on the full-display canvas.
fn legacy_menu_scene(state: &mut BarState) {
    scene(state, Theme::Material);
    state.catalog = BarCatalog::fixture();
    let bar = state.tokens().bar();
    let index = 1usize;
    let Some(app) = state.apps.snapshot.apps.get(index) else {
        return;
    };
    let id = app.id.clone();
    let x = super::view::app_slot_rect(state, &bar, index)
        .map_or(state.bar_width * 0.5, |rect| rect.x + rect.width * 0.5);
    let body_top = (state.bar_height - state.edge_inset - bar.height).max(0.0);
    state.app_menu = super::app_menu::AppMenuUi {
        jump_app: Some(id.clone()),
        jump: super::app_menu::fixture_single_jump_list(),
        requested: true,
    };
    state.menu = Some(MenuState {
        x,
        y: body_top,
        app: Some(id),
    });
}

/// Pin the base fixture's two apps explicitly through the persisted list.
fn seed_fixture_start_pins(state: &mut BarState) {
    state.sync_start_pins(&BarApps::fixture_base_start_pins());
}

/// Seed the shared search surface from the deterministic engine fixture.
fn seed_search(state: &mut BarState, query: &str) {
    let snapshot = openotch_platform::search::fixture_snapshot(
        openotch_platform::search::SearchScope::Start,
        query,
        openotch_platform::search::FIXTURE_NOW_UNIX_SECS,
    );
    state.set_search_text(query);
    state.search = crate::search::SearchUiState::fixture(query, snapshot);
}

/// Prefill deterministic fixture art for search-fixture app hits the roster
/// and catalog fixtures do not back.
///
/// Live surfaces get these icons from catalog snapshots in the shared book.
/// Headless Start search fixtures use synthetic app ids, so the scene mirrors
/// the HyperSearch scene prefill with the same painted marks; an app hit that
/// already resolves keeps its roster or catalog artwork.
fn seed_search_fixture_icons(state: &mut BarState) {
    let Some(snapshot) = state.search.snapshot.as_ref() else {
        return;
    };
    let mut missing: Vec<(
        openotch_platform::taskbar::AppId,
        openotch_platform::taskbar::IconImage,
    )> = Vec::new();
    {
        let book = super::lock_icon_book(&state.icon_book);
        for hit in snapshot.sections.iter().flat_map(|section| &section.hits) {
            if let openotch_platform::search::IconRef::App(id) = &hit.icon
                && book.get(id).is_none()
                && !missing.iter().any(|(existing, _)| existing == id)
            {
                missing.push((id.clone(), super::fixture_app_art(id.as_str())));
            }
        }
    }
    if missing.is_empty() {
        return;
    }
    {
        let mut book = super::lock_icon_book(&state.icon_book);
        let mut icons: Vec<_> = state
            .catalog
            .snapshot
            .entries
            .iter()
            .filter_map(|entry| {
                entry
                    .icon
                    .as_ref()
                    .map(|icon| (entry.id.clone(), icon.clone()))
            })
            .collect();
        icons.extend(missing);
        let _ = book.set_catalog(icons);
    }
    let _ = state.ensure_surface_icons();
}

/// Prefer a file hit for the existing search scene's action pane.
fn select_file_hit(state: &mut BarState) {
    let selected = state
        .search
        .hits()
        .find(|hit| {
            hit.kind == openotch_platform::search::HitKind::File
                && hit.title.to_ascii_lowercase().ends_with(".exe")
        })
        .or_else(|| {
            state
                .search
                .hits()
                .find(|hit| hit.kind == openotch_platform::search::HitKind::File)
        })
        .or_else(|| {
            state
                .search
                .hits()
                .find(|hit| hit.kind == openotch_platform::search::HitKind::Folder)
        })
        .map(|hit| hit.id.clone());
    if let Some(id) = selected {
        state.search.selected = Some(id);
    }
}

/// Prefer the packaged catalog app hit for the MSIX confirmation scene.
fn select_packaged_app_hit(state: &mut BarState) {
    let selected = state
        .search
        .hits()
        .find(|hit| {
            matches!(
                &hit.target,
                openotch_platform::search::ActionTarget::App {
                    launcher: openotch_platform::search::CatalogLauncher::Aumid(_),
                    ..
                }
            )
        })
        .map(|hit| hit.id.clone());
    if let Some(id) = selected {
        state.search.selected = Some(id);
    }
}

/// Seed an honest unavailable search state with no fallback hits.
fn seed_search_unavailable(state: &mut BarState, query: &str, reason: &str) {
    state.set_search_text(query);
    state.search = crate::search::SearchUiState::unavailable(reason);
    state.search.query = query.to_owned();
}

/// A detached notification command sender for static centre scenes.
///
/// The scene only checks that a command channel exists, so the receiver is
/// dropped immediately; no scene press or worker runs.
fn notifications_sender() -> std::sync::mpsc::Sender<NotificationCommand> {
    let (tx, _rx) = std::sync::mpsc::channel();
    tx
}

/// The dock states that need a different fixture, size or pointer.
#[derive(Clone, Copy)]
enum DockScene {
    Rest,
    HoverPeak,
    HoverEdge,
    Peek,
    Revealed,
    Running,
    MultiWindow,
    Minimized,
    Launch,
    Small,
    Large,
    Tray,
    TrayOverflow,
}

/// One deterministic iOS dock scene.
fn dock_scene(state: &mut BarState, kind: DockScene) {
    scene(state, Theme::Ios);
    let tile = state.dock_size.tile();
    let pitch = tile + tile * tokens::BAR_DOCK_GAP_FACTOR;
    match kind {
        DockScene::Rest => {}
        DockScene::HoverPeak => {
            // Point at the painted centre of the second tile so the hover label
            // is deterministic under the same warped layout the view paints.
            let metrics = super::view::dock_metrics(state);
            state.pointer_x = Some(
                super::geometry::dock_overflow_margin(&metrics)
                    + metrics.side_pad
                    + super::geometry::dock_painted_center(
                        &metrics,
                        pitch,
                        tile,
                        pitch + tile / 2.0,
                    ),
            );
        }
        DockScene::HoverEdge => {
            // The content's left edge, not the widened dock's outer margin.
            let metrics = super::view::dock_metrics(state);
            state.pointer_x =
                Some(super::geometry::dock_overflow_margin(&metrics) + metrics.side_pad);
        }
        DockScene::Peek => {
            // The auto-hidden resting state: the dock has slid below the edge
            // and only the bottom trigger is left.
            state.auto_hide = true;
            state.visibility = State::Peek;
        }
        DockScene::Revealed => {
            // The same auto-hide setting after the bottom-edge trigger brings
            // the dock back.
            state.auto_hide = true;
            state.visibility = State::Shown;
        }
        DockScene::Running => {
            for app in &mut state.apps.snapshot.apps {
                app.running = true;
                app.foreground = false;
            }
        }
        DockScene::MultiWindow => {
            if let Some(app) = state.apps.snapshot.apps.get_mut(1) {
                app.windows.push(openotch_platform::taskbar::AppWindow {
                    hwnd: 108,
                    title: String::from("Second Notepad"),
                    monitor: String::from("\\\\.\\display1"),
                    minimized: false,
                });
            }
        }
        DockScene::Minimized => {
            for app in &mut state.apps.snapshot.apps {
                for window in &mut app.windows {
                    window.minimized = true;
                }
            }
        }
        DockScene::Launch => {
            state.dock_bounce = Some((1, 0.5));
        }
        DockScene::Small => {
            state.dock_size = DockSize::Small;
        }
        DockScene::Large => {
            state.dock_size = DockSize::Large;
        }
        DockScene::Tray => {
            state.taskbar_tray = true;
        }
        DockScene::TrayOverflow => {
            state.taskbar_tray = true;
            tray_overflow::arm_tray_overflow(state);
        }
    }
}

/// Islands dock with many apps: the strip shows and overflows by width alone.
fn islands_apps_dynamic_scene(state: &mut BarState, theme: Theme, count: usize) {
    islands_scene(state, IslandsScene::Rest, theme);
    state.apps = BarApps::fixture_many(count);
    state.sync_app_icons();
}

/// Legacy iOS dock with eighteen apps: every fitting app tiles in one row.
fn ios_apps_dynamic_scene(state: &mut BarState) {
    scene(state, Theme::Ios);
    state.apps = BarApps::fixture_many(18);
    state.sync_app_icons();
}

/// Legacy Material bar with seventeen apps: the width fits all directly.
fn material_apps_dynamic_scene(state: &mut BarState) {
    scene(state, Theme::Material);
    state.apps = BarApps::fixture_many(17);
    state.sync_app_icons();
}

/// Nothing capsule with eighteen apps: every fitting plate shows directly.
fn nthing_apps_dynamic_scene(state: &mut BarState) {
    nthing_scene(state, NthingScene::Rest);
    state.apps = BarApps::fixture_many(18);
    state.sync_app_icons();
}

/// Legacy Material bar with three parity preview cards and a minimized slot.
fn material_preview_scene(state: &mut BarState) {
    scene(state, Theme::Material);
    window_preview::material_legacy(state);
}

/// Legacy iOS dock with the parity preview above the hovered Media Player tile.
fn ios_preview_scene(state: &mut BarState) {
    dock_scene(state, DockScene::Rest);
    window_preview::ios_legacy(state);
}

/// The 6x3 island preview grid with an eighteen-card cap and overflow copy.
fn islands_preview_many_scene(state: &mut BarState) {
    islands_scene(state, IslandsScene::Rest, Theme::Ios);
    window_preview::islands_many(state);
}

/// The unavailable error copy inside the island preview popup.
fn islands_preview_unavailable_scene(state: &mut BarState) {
    islands_scene(state, IslandsScene::Rest, Theme::Ios);
    window_preview::islands_unavailable(state);
}

/// The bottom margin a theme leaves below its body.
fn theme_bottom_margin(theme: Theme) -> f32 {
    match theme {
        // The dock is flush to the physical bottom edge.
        Theme::Ios => 0.0,
        Theme::Nthing => tokens::BAR_THEME_BOTTOM_MARGIN,
        Theme::Haze => tokens::BAR_ISLAND_MARGIN,
        Theme::Material => tokens::BAR_BOTTOM_MARGIN,
    }
}

/// The off scene: no surface, no workers, zero frames.
fn off_scene(state: &mut BarState) {
    state.visibility = State::Off;
    state.mode = BarMode::Off;
}

/// The Windows-baseline replacement scene: the default enabled mode.
fn replace_scene(state: &mut BarState) {
    scene(state, Theme::Material);
}

/// The replacement split scene: controls leading, apps centred, tray right.
fn replace_split_scene(state: &mut BarState) {
    scene(state, Theme::Material);
    state.layout = TaskbarLayout::Split;
}

/// The unconfirmed replacement scene: no hidden native bar without the gate.
fn replace_unconfirmed_scene(state: &mut BarState) {
    scene(state, Theme::Material);
    state.notice = Some(String::from(
        "Confirm replacing the Windows taskbar; the watchdog restores it if Openotch stops",
    ));
}

/// The overflow scene: more apps than the bar can draw, with the second-row
/// flyout open so a snapshot proves the `...` affordance.
fn overflow_scene(state: &mut BarState) {
    scene(state, Theme::Material);
    state.apps = BarApps::fixture_overflow();
    let bar = state.tokens().bar();
    let frame = super::view::frame(state, &bar);
    state.flyout = FlyoutState::Overflow {
        anchor: frame.overflow.unwrap_or(frame.apps),
    };
    state.sync_app_icons();
}

#[cfg(test)]
mod tests {
    use super::*;
    use openotch_ui::rune::{Env, Runtime};

    #[test]
    fn taskbar_app_specs_register_the_bundled_fonts() {
        for (name, spec) in [
            ("legacy", app_spec()),
            ("islands", island_app_spec()),
            ("nothing", nthing_app_spec()),
        ] {
            assert_eq!(spec.fonts.len(), 3, "{name} registers all bundled fonts");
            assert_eq!(
                spec.families,
                ("Geist", "Geist Mono"),
                "{name} uses the Geist families"
            );
        }
    }

    #[test]
    fn is_island_scene_routes_both_prefixes() {
        assert_eq!(scene_class("taskbar-nothing"), BarSceneClass::Nothing);
        assert_eq!(scene_class("taskbar-nothing-start"), BarSceneClass::Nothing);
        assert_eq!(scene_class("taskbar-islands"), BarSceneClass::Islands);
        assert_eq!(
            scene_class("taskbar-material-islands"),
            BarSceneClass::Islands
        );
        assert_eq!(scene_class("taskbar-haze-islands"), BarSceneClass::Islands);
        assert_eq!(
            scene_class("taskbar-haze-islands-peek"),
            BarSceneClass::Islands
        );
        assert_eq!(
            scene_class("taskbar-haze-islands-secondary"),
            BarSceneClass::Islands
        );
        assert!(is_nthing_scene("taskbar-nothing"));
        assert!(is_nthing_scene("taskbar-nothing-start"));
        assert!(!is_nthing_scene("taskbar-islands"));
        assert!(!is_nthing_scene("taskbar-haze-islands"));
        for name in [
            "taskbar-islands",
            "taskbar-islands-preview",
            "taskbar-material-islands",
            "taskbar-material-islands-overflow",
            "taskbar-haze-islands",
            "taskbar-haze-islands-peek",
            "taskbar-haze-islands-secondary",
        ] {
            assert!(is_island_scene(name), "{name} renders the island canvas");
        }
        for name in [
            "taskbar-off",
            "taskbar-replace",
            "taskbar-replace-split",
            "taskbar-ios",
            "taskbar-material",
            "taskbar-nothing",
            "taskbar-overflow",
        ] {
            assert!(
                !is_island_scene(name),
                "{name} keeps the single-body canvas"
            );
        }
    }

    #[test]
    fn material_island_scene_names_route_to_the_island_spec() {
        let spec = island_app_spec();
        let names: Vec<_> = spec.scenes.iter().map(|(name, _)| *name).collect();
        for name in [
            "taskbar-material-islands",
            "taskbar-material-islands-start",
            "taskbar-material-islands-search",
            "taskbar-material-islands-control",
            "taskbar-material-islands-notifications",
            "taskbar-material-islands-calendar",
            "taskbar-material-islands-preview",
            "taskbar-material-islands-menu",
            "taskbar-material-islands-secondary",
            "taskbar-material-islands-peek",
            "taskbar-material-islands-overflow",
            "taskbar-material-islands-start-pinned-many",
            "taskbar-material-islands-start-all",
            "taskbar-material-islands-start-recommended-many",
            "taskbar-material-islands-start-focus",
            "taskbar-material-islands-start-account",
            "taskbar-material-islands-search-empty",
            "taskbar-material-islands-search-actions",
            "taskbar-material-islands-search-confirm",
            "taskbar-material-islands-search-unavailable",
            "taskbar-material-islands-power-menu",
            "taskbar-material-islands-control-media",
            "taskbar-material-islands-control-mixed",
            "taskbar-material-islands-control-unavailable",
            "taskbar-material-islands-control-status",
            "taskbar-material-islands-control-wifi",
            "taskbar-material-islands-control-wifi-password",
            "taskbar-material-islands-control-bluetooth",
            "taskbar-material-islands-notifications-many",
            "taskbar-material-islands-notifications-empty",
            "taskbar-material-islands-notifications-denied",
        ] {
            assert!(names.contains(&name), "missing scene {name}");
            assert!(is_island_scene(name), "{name} routes to the island spec");
        }
        assert_eq!(
            names.len(),
            118,
            "the island spec adds search/uninstall states, optimistic radio, Wi-Fi/Bluetooth parity, preview fixtures, round-4 app-menu scenes, round-5 icon-only tray-overflow scenes, dynamic apps scenes and the Haze app-search scene"
        );
    }

    #[test]
    fn haze_island_scenes_carry_the_haze_sheet_fixture() {
        let spec = island_app_spec();
        let scenes = spec.scenes;
        let names: Vec<&str> = scenes.iter().map(|(name, _)| *name).collect();
        for name in [
            "taskbar-haze-islands",
            "taskbar-haze-islands-peek",
            "taskbar-haze-islands-secondary",
        ] {
            assert!(names.contains(&name), "missing scene {name}");
            let (_, build) = scenes
                .iter()
                .find(|(candidate, _)| *candidate == name)
                .expect("the name was found above");
            let mut state = BarState::default();
            build(&mut state);
            assert_eq!(state.theme, Theme::Haze);
            assert!(state.islands, "Haze island scenes force the islands on");
            assert_eq!(state.edge_inset, tokens::BAR_ISLAND_MARGIN);
            assert_eq!(state.accent, tokens::HAZE_ACCENT);
            assert!(
                state.taskbar_tray,
                "island scenes keep the tray fixture visible"
            );
            let frame = super::super::islands::frame(&state);
            assert_eq!(frame.left.height, 48.0);
            assert_eq!(frame.middle.height, 48.0);
            assert_eq!(frame.right.height, 48.0);
            assert!((frame.left.bottom() - (tokens::BAR_ISLAND_WINDOW_HEIGHT - 8.0)).abs() <= 0.5);
        }
        let secondary = scenes
            .iter()
            .find(|(candidate, _)| *candidate == "taskbar-haze-islands-secondary")
            .map(|(_, build)| {
                let mut state = BarState::default();
                build(&mut state);
                state
            })
            .expect("the secondary scene exists");
        assert!(!secondary.is_primary);
        let frame = super::super::islands::frame(&secondary);
        assert_eq!(frame.right.width, tokens::HAZE_ISLAND_RIGHT_SECONDARY_WIDTH);
        let peek = scenes
            .iter()
            .find(|(candidate, _)| *candidate == "taskbar-haze-islands-peek")
            .map(|(_, build)| {
                let mut state = BarState::default();
                build(&mut state);
                state
            })
            .expect("the peek scene exists");
        assert!(peek.auto_hide);
        assert_eq!(peek.visibility, State::Peek);
    }

    #[test]
    fn ios_start_scene_arms_set_their_fixtures() {
        let spec = island_app_spec();
        let build = |name: &str| {
            let (_, builder) = spec
                .scenes
                .iter()
                .find(|(candidate, _)| *candidate == name)
                .unwrap_or_else(|| panic!("missing scene {name}"));
            let mut state = BarState::default();
            builder(&mut state);
            state
        };
        let pinned = build("taskbar-islands-start-pinned-many");
        assert_eq!(pinned.apps.pinned_indices().len(), 20);
        assert_eq!(pinned.start_pins.len(), 20);
        assert_eq!(pinned.search.start_pinned.len(), 20);
        let resolved = super::super::start::resolve_start_pins(&pinned);
        assert_eq!(
            resolved.len(),
            20,
            "all Start pins resolve from the catalog"
        );
        assert!(
            resolved
                .iter()
                .all(|pin| pin.source == super::super::start::StartPinSource::Catalog),
            "the pinned-many scene is catalog-backed"
        );
        assert_eq!(pinned.catalog.snapshot.entries.len(), 20);
        assert_eq!(pinned.recent.snapshot.entries.len(), 6);
        assert!(matches!(pinned.flyout, FlyoutState::Start { .. }));
        let start = build("taskbar-islands-start");
        assert_eq!(start.start_pins.len(), 2);
        let resolved = super::super::start::resolve_start_pins(&start);
        let names: Vec<&str> = resolved.iter().map(|pin| pin.name.as_str()).collect();
        assert_eq!(names, vec!["Notepad", "Media Player"]);
        let all = build("taskbar-islands-start-all");
        assert_eq!(all.start_page, StartPage::All);
        assert!(
            all.catalog
                .snapshot
                .entries
                .iter()
                .any(|entry| entry.name == "Photos")
        );
        let recommended = build("taskbar-islands-start-recommended-many");
        assert_eq!(recommended.recent.snapshot.entries.len(), 6);
        let focus = build("taskbar-islands-start-focus");
        assert_eq!(focus.start_focus, Some(StartFocus::Pinned(1)));
        assert_eq!(
            super::super::start::resolve_start_pins(&focus).len(),
            2,
            "the focused pin index resolves inside the pinned grid"
        );
        let account = build("taskbar-islands-start-account");
        assert!(matches!(account.flyout, FlyoutState::Start { .. }));
        assert!(matches!(
            account.account_menu,
            AccountMenuState::Open { .. }
        ));
        assert_eq!(
            account.account_menu,
            AccountMenuState::Open {
                focus: Some(AccountAction::ChangeAccountSettings),
            }
        );
        assert!(
            !account.settings_available,
            "the scene keeps the gear disabled"
        );
        assert!(account.shell_tx.is_none(), "no shell worker is started");
        assert!(
            account.tray.power_tx.is_none(),
            "no power worker is started"
        );
        let search = build("taskbar-islands-search");
        assert_eq!(search.search_text, "notes");
        assert_eq!(search.catalog.snapshot.entries.len(), 20);
        assert!(matches!(search.flyout, FlyoutState::Start { .. }));
        assert_eq!(search.search.hit_count(), 3);
        assert!(search.search.selected.is_some());
        assert!(
            search
                .search
                .hits()
                .any(|hit| hit.kind == openotch_platform::search::HitKind::File)
        );
        assert!(
            search
                .search
                .hits()
                .any(|hit| hit.kind == openotch_platform::search::HitKind::Folder)
        );
        assert_eq!(
            search.search.selected_hit().map(|hit| hit.title.as_str()),
            Some("Design notes.md")
        );
        let empty = build("taskbar-islands-search-empty");
        assert_eq!(empty.search_text, "zzz");
        assert_eq!(empty.search.hit_count(), 0);
        let actions = build("taskbar-islands-search-actions");
        assert!(actions.catalog.snapshot.entries.len() == 20);
        assert_eq!(actions.search.pane, crate::search::SearchPane::Actions);
        assert!(actions.search.hit_count() > 0);
        assert!(actions.search.selected_hit().is_some());
        let confirm = build("taskbar-islands-search-confirm");
        assert_eq!(confirm.search.pane, crate::search::SearchPane::Results);
        assert!(confirm.search.snapshot.is_some());
        assert_eq!(
            confirm.search.confirm_uninstall.as_ref().map(|c| c.focus),
            Some(crate::search::ConfirmButton::No),
            "the confirm scene opens the dialog with No focused"
        );
        assert!(confirm.search.selected_hit().is_some());
        let msix = build("taskbar-islands-search-msix-confirm");
        assert_eq!(
            msix.search.confirm_uninstall.as_ref().map(|c| c.focus),
            Some(crate::search::ConfirmButton::No),
            "the MSIX confirm scene opens the dialog with No focused"
        );
        assert_eq!(
            msix.search
                .confirm_uninstall
                .as_ref()
                .map(|c| c.name.as_str()),
            Some("Cobalt Mail")
        );
        assert!(msix.search.pending_action.is_none());
        let unavailable = build("taskbar-islands-search-unavailable");
        assert!(unavailable.search.phase.is_unavailable());
        assert!(unavailable.search.snapshot.is_none());
        let power = build("taskbar-islands-power-menu");
        assert!(matches!(power.flyout, FlyoutState::Start { .. }));
        assert!(matches!(power.power_menu, PowerMenuState::Open { .. }));
        assert!(!power.tray.power_available());
        for name in [
            "taskbar-islands-start-pinned-many",
            "taskbar-islands-start-all",
            "taskbar-islands-start-recommended-many",
            "taskbar-islands-start-focus",
            "taskbar-islands-start-account",
            "taskbar-islands-search-empty",
            "taskbar-islands-power-menu",
        ] {
            assert!(is_island_scene(name), "{name} routes to the island spec");
        }
    }

    #[test]
    fn ios_control_scene_arms_set_their_fixtures() {
        let spec = island_app_spec();
        let build = |name: &str| {
            let (_, builder) = spec
                .scenes
                .iter()
                .find(|(candidate, _)| *candidate == name)
                .unwrap_or_else(|| panic!("missing scene {name}"));
            let mut state = BarState::default();
            builder(&mut state);
            state
        };
        let default = build("taskbar-islands-control");
        assert!(matches!(default.flyout, FlyoutState::QuickSettings { .. }));
        assert_eq!(default.tray.media, MediaSnapshot::empty());
        assert!(default.tray.media_art.is_none());
        assert!(!default.settings_available);
        assert_eq!(default.tray.radios.wifi, Some(true));
        assert_eq!(default.tray.system.snapshot.battery_percent, Some(87));

        let media = build("taskbar-islands-control-media");
        assert!(media.tray.media.available);
        assert!(media.tray.media.playing);
        assert!(!media.tray.media.title.is_empty());
        assert!(!media.tray.media.artist.is_empty());
        assert_eq!(
            (
                media.tray.media.position_secs,
                media.tray.media.duration_secs
            ),
            (46, 180)
        );
        assert!(media.tray.media.artwork.is_some());
        assert!(media.tray.media_art.is_some());
        assert_eq!(media.tray.radios.wifi, Some(true));
        assert_eq!(media.tray.radios.bluetooth, Some(true));

        let mixed = build("taskbar-islands-control-mixed");
        assert_eq!(mixed.tray.radios.wifi, Some(true));
        assert_eq!(mixed.tray.radios.bluetooth, Some(false));
        assert!(mixed.tray.audio.available);
        assert!(mixed.tray.audio.muted);
        assert_eq!(mixed.tray.audio.output_name.as_deref(), Some("Speakers"));
        assert!(mixed.tray.brightness.supported);
        assert_eq!(mixed.tray.system.snapshot.battery_percent, Some(31));
        assert_eq!(mixed.tray.system.snapshot.charging, Some(false));
        assert!(mixed.settings_available);
        assert!(mixed.tray.media.artwork.is_some());
        assert!(mixed.tray.media_art.is_some());

        let status = build("taskbar-islands-control-status");
        assert_eq!(status.tray.network, NetworkSnapshot::not_connected());
        assert_eq!(status.tray.system.snapshot.battery_percent, None);
        assert_eq!(status.tray.system.snapshot.charging, Some(false));
        assert!(matches!(status.flyout, FlyoutState::QuickSettings { .. }));

        let optimistic = build("taskbar-islands-control-optimistic");
        assert!(matches!(
            optimistic.flyout,
            FlyoutState::QuickSettings { .. }
        ));
        assert_eq!(
            optimistic
                .radio_pending
                .map(|pending| (pending.target.kind, pending.target.on)),
            Some((RadioKind::Wifi, false)),
            "the optimistic scene holds a pending Wi-Fi off target"
        );
        assert_eq!(optimistic.quick_page, QuickPage::Root);

        let unavailable = build("taskbar-islands-control-unavailable");
        assert_eq!(unavailable.tray.radios.wifi, None);
        assert!(!unavailable.tray.wifi.available);
        assert!(unavailable.tray.wifi.reason.is_some());
        assert_eq!(unavailable.tray.radios.bluetooth, None);
        assert!(!unavailable.tray.audio.available);
        assert!(!unavailable.tray.brightness.supported);
        assert_eq!(unavailable.tray.system.snapshot.battery_percent, None);
        assert_eq!(unavailable.tray.system.snapshot.charging, None);
        assert_eq!(unavailable.tray.media, MediaSnapshot::empty());
        assert!(unavailable.tray.media_art.is_none());
        assert!(!unavailable.settings_available);
        assert!(matches!(
            unavailable.tray.network.ethernet,
            openotch_platform::network::EthernetState::Unavailable
        ));
        assert!(unavailable.tray.network.reason.is_some());
        assert!(matches!(
            unavailable.flyout,
            FlyoutState::QuickSettings { .. }
        ));

        let mixed = build("taskbar-islands-control-mixed");
        assert_eq!(mixed.tray.network, NetworkSnapshot::connected("Ethernet 2"));

        let wifi = build("taskbar-islands-control-wifi");
        assert_eq!(wifi.quick_page, QuickPage::Wifi);
        assert_eq!(wifi.tray.wifi, BarTray::fixture_wifi());
        assert_eq!(
            wifi.tray.wifi.connected.as_ref().map(|c| c.ssid.as_str()),
            Some("HomeNet")
        );
        assert_eq!(wifi.tray.wifi.networks.len(), 6);
        assert!(matches!(wifi.flyout, FlyoutState::QuickSettings { .. }));
        let denied = build("taskbar-islands-control-wifi-unavailable");
        assert_eq!(denied.quick_page, QuickPage::Wifi);
        assert!(!denied.tray.wifi.available);
        assert_eq!(denied.tray.wifi.issue, Some(WifiIssue::AccessDenied));
        assert!(matches!(denied.flyout, FlyoutState::QuickSettings { .. }));
        let password = build("taskbar-islands-control-wifi-password");
        assert_eq!(password.quick_page, QuickPage::Wifi);
        assert!(password.wifi_password.open);
        assert_eq!(password.wifi_password.ssid, "Cafe Secure");
        assert_eq!(password.wifi_focus, Some(WifiFocus::Password));
        assert_eq!(password.tray.wifi.networks.len(), 2);
        let connecting = build("taskbar-islands-control-wifi-connecting");
        assert_eq!(connecting.quick_page, QuickPage::Wifi);
        assert_eq!(
            connecting
                .wifi_connecting
                .as_ref()
                .map(|state| state.ssid.as_str()),
            Some("Office 5G")
        );
        let radio_off = build("taskbar-islands-control-wifi-radio-off");
        assert_eq!(radio_off.tray.radios.wifi, Some(false));
        assert_eq!(radio_off.tray.wifi.issue, Some(WifiIssue::RadioOff));
        let empty = build("taskbar-islands-control-wifi-empty");
        assert_eq!(empty.tray.wifi, BarTray::fixture_wifi_empty());

        let bluetooth = build("taskbar-islands-control-bluetooth");
        assert_eq!(bluetooth.quick_page, QuickPage::Bluetooth);
        assert_eq!(bluetooth.tray.bluetooth, BarTray::fixture_bluetooth());
        assert_eq!(bluetooth.tray.bluetooth.devices.len(), 2);
        assert!(bluetooth.tray.bluetooth.devices[0].connected);
        assert_eq!(bluetooth.tray.bluetooth.devices[0].name, "Rockerz 650 Pro");
        assert_eq!(
            bluetooth.tray.bluetooth.devices[0].battery_percent,
            Some(20)
        );
        assert!(!bluetooth.tray.bluetooth.devices[1].connected);
        assert_eq!(bluetooth.tray.bluetooth.devices[1].battery_percent, None);
        assert!(matches!(
            bluetooth.flyout,
            FlyoutState::QuickSettings { .. }
        ));
        let bluetooth_denied = build("taskbar-islands-control-bluetooth-unavailable");
        assert_eq!(bluetooth_denied.quick_page, QuickPage::Bluetooth);
        assert!(!bluetooth_denied.tray.bluetooth.available);
        assert!(
            bluetooth_denied
                .tray
                .bluetooth
                .reason
                .as_deref()
                .is_some_and(|reason| reason.contains("Access denied"))
        );
        assert!(matches!(
            bluetooth_denied.flyout,
            FlyoutState::QuickSettings { .. }
        ));
        let bluetooth_off = build("taskbar-islands-control-bluetooth-radio-off");
        assert_eq!(bluetooth_off.quick_page, QuickPage::Bluetooth);
        assert_eq!(bluetooth_off.tray.radios.bluetooth, Some(false));
        assert_eq!(bluetooth_off.tray.bluetooth, BarTray::fixture_bluetooth());
        let bluetooth_empty = build("taskbar-islands-control-bluetooth-empty");
        assert_eq!(bluetooth_empty.quick_page, QuickPage::Bluetooth);
        assert_eq!(bluetooth_empty.tray.radios.bluetooth, Some(true));
        assert_eq!(
            bluetooth_empty.tray.bluetooth,
            BarTray::fixture_bluetooth_empty()
        );
        assert!(bluetooth_empty.tray.bluetooth.devices.is_empty());
        for name in [
            "taskbar-islands-control",
            "taskbar-islands-control-media",
            "taskbar-islands-control-mixed",
            "taskbar-islands-control-unavailable",
            "taskbar-islands-control-status",
            "taskbar-islands-control-optimistic",
            "taskbar-islands-control-wifi",
            "taskbar-islands-control-wifi-unavailable",
            "taskbar-islands-control-wifi-password",
            "taskbar-islands-control-wifi-connecting",
            "taskbar-islands-control-wifi-radio-off",
            "taskbar-islands-control-wifi-empty",
            "taskbar-islands-control-bluetooth",
            "taskbar-islands-control-bluetooth-unavailable",
            "taskbar-islands-control-bluetooth-radio-off",
            "taskbar-islands-control-bluetooth-empty",
        ] {
            assert!(is_island_scene(name), "{name} routes to the island spec");
        }
    }

    #[test]
    fn ios_notification_centre_scenes_arm_their_fixtures() {
        let spec = island_app_spec();
        let build = |name: &str| {
            let (_, builder) = spec
                .scenes
                .iter()
                .find(|(candidate, _)| *candidate == name)
                .unwrap_or_else(|| panic!("missing scene {name}"));
            let mut state = BarState::default();
            builder(&mut state);
            state
        };
        for name in ["taskbar-islands-notifications", "taskbar-islands-calendar"] {
            let state = build(name);
            assert_eq!(state.tray.notifications.items.len(), 2);
            assert!(state.tray.notifications_tx.is_some());
            assert_eq!(state.today_ymd, (2026, 12, 6));
            assert_eq!(state.centre_month, (2026, 12));
        }
        let many = build("taskbar-islands-notifications-many");
        assert!(matches!(many.flyout, FlyoutState::Notifications { .. }));
        assert_eq!(
            many.tray.notifications.access,
            openotch_platform::notifications::NotificationAccess::Allowed
        );
        assert_eq!(many.tray.notifications.items.len(), 6);
        assert!(many.tray.notifications_tx.is_some());
        assert!(
            many.tray
                .notifications
                .items
                .iter()
                .all(|item| item.created_unix_secs <= FIXTURE_NOW_UNIX_SECS)
        );
        assert!(
            many.tray
                .notifications
                .items
                .windows(2)
                .all(|pair| pair[0].created_unix_secs >= pair[1].created_unix_secs),
            "newest first"
        );
        let empty = build("taskbar-islands-notifications-empty");
        assert_eq!(
            empty.tray.notifications.access,
            openotch_platform::notifications::NotificationAccess::Allowed
        );
        assert!(empty.tray.notifications.items.is_empty());
        assert!(empty.tray.notifications_tx.is_none());
        let denied = build("taskbar-islands-notifications-denied");
        assert_eq!(
            denied.tray.notifications.access,
            openotch_platform::notifications::NotificationAccess::Denied
        );
        assert!(denied.tray.notifications.items.is_empty());
        assert!(denied.tray.notifications.reason.is_some());
        for name in [
            "taskbar-islands-notifications-many",
            "taskbar-islands-notifications-empty",
            "taskbar-islands-notifications-denied",
        ] {
            assert!(is_island_scene(name), "{name} routes to the island spec");
        }
    }

    #[test]
    fn the_150_percent_material_scene_uses_the_island_spec() {
        // A 150% headless render is the 1280 x 720 logical display; the island
        // geometry is in points, so the plates stay 52 high with an 8 pt margin.
        let mut state = BarState {
            bar_width: 1280.0,
            bar_height: 720.0,
            ..BarState::default()
        };
        islands_scene(&mut state, IslandsScene::Rest, Theme::Material);
        assert_eq!(state.theme, Theme::Material);
        assert!(state.islands);
        let frame = super::super::islands::frame(&state);
        assert_eq!(frame.left.height, 52.0);
        assert!((frame.left.bottom() - 712.0).abs() <= 0.5);
        let mut rt = Runtime::new(state, view, (1280.0, 720.0), Env::new(true, 1.5));
        rt.frame(0.0);
        let left = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("island-left"))
            .expect("the Material scene draws the left plate");
        assert_eq!(left.rect[3], 52.0, "the 150% render keeps 52 point plates");
    }

    #[test]
    fn nothing_scene_spec_keeps_the_rest_scene_and_canvas() {
        let spec = nthing_app_spec();
        let names: Vec<_> = spec.scenes.iter().map(|(name, _)| *name).collect();
        assert_eq!(
            names,
            vec![
                "taskbar-nothing",
                "taskbar-nothing-start",
                "taskbar-nothing-start-pinned-many",
                "taskbar-nothing-start-all",
                "taskbar-nothing-start-recommended-many",
                "taskbar-nothing-start-focus",
                "taskbar-nothing-start-account",
                "taskbar-nothing-search",
                "taskbar-nothing-search-empty",
                "taskbar-nothing-search-actions",
                "taskbar-nothing-search-confirm",
                "taskbar-nothing-search-unavailable",
                "taskbar-nothing-search-icon",
                "taskbar-nothing-search-hidden",
                "taskbar-nothing-control",
                "taskbar-nothing-control-media",
                "taskbar-nothing-control-mixed",
                "taskbar-nothing-control-unavailable",
                "taskbar-nothing-control-status",
                "taskbar-nothing-control-wifi",
                "taskbar-nothing-control-bluetooth",
                "taskbar-nothing-notifications",
                "taskbar-nothing-calendar",
                "taskbar-nothing-notifications-many",
                "taskbar-nothing-notifications-empty",
                "taskbar-nothing-notifications-denied",
                "taskbar-nothing-overflow",
                "taskbar-nothing-apps-dynamic",
                "taskbar-nothing-tray-overflow",
                "taskbar-nothing-menu",
                "taskbar-nothing-preview",
                "taskbar-nothing-power-menu",
            ]
        );
        assert_eq!(
            spec.size,
            (tokens::BAR_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT)
        );
        assert_eq!(spec.size, (720.0, 540.0));
        let mut state = BarState::default();
        (spec.scenes[0].1)(&mut state);
        assert_eq!(state.theme, Theme::Nthing);
        assert_eq!(state.visibility, State::Shown);
        assert_eq!(state.edge_inset, tokens::BAR_THEME_BOTTOM_MARGIN);
        assert_eq!(state.edge_inset, 8.0);
        assert!(!is_island_scene("taskbar-nothing"));
        // The legacy spec no longer carries the Nothing scene.
        let legacy = app_spec();
        assert!(
            legacy
                .scenes
                .iter()
                .all(|(name, _)| *name != "taskbar-nothing"),
            "taskbar-nothing lives in nthing_app_spec now"
        );
    }

    #[test]
    fn nothing_panel_scenes_arm_their_fixtures_only_for_nothing() {
        let spec = nthing_app_spec();
        let build = |name: &str| {
            let (_, builder) = spec
                .scenes
                .iter()
                .find(|(candidate, _)| *candidate == name)
                .unwrap_or_else(|| panic!("missing scene {name}"));
            let mut state = BarState {
                bar_width: 720.0,
                bar_height: 540.0,
                ..BarState::default()
            };
            builder(&mut state);
            assert_eq!(state.theme, Theme::Nthing, "{name}");
            assert!(!state.islands, "{name} stays a single capsule");
            state
        };
        let rest = build("taskbar-nothing");
        assert!(matches!(rest.flyout, FlyoutState::None));
        assert_eq!(rest.edge_inset, tokens::BAR_THEME_BOTTOM_MARGIN);

        let start = build("taskbar-nothing-start");
        assert_eq!(start.catalog.snapshot.entries.len(), 20);
        assert!(matches!(start.flyout, FlyoutState::Start { .. }));
        let pinned = build("taskbar-nothing-start-pinned-many");
        assert_eq!(pinned.apps.pinned_indices().len(), 20);
        assert_eq!(pinned.start_pins.len(), 20);
        assert_eq!(pinned.search.start_pinned.len(), 20);
        assert_eq!(super::super::start::resolve_start_pins(&pinned).len(), 20);
        assert_eq!(pinned.catalog.snapshot.entries.len(), 20);
        assert_eq!(pinned.recent.snapshot.entries.len(), 6);
        assert!(matches!(pinned.flyout, FlyoutState::Start { .. }));
        let all = build("taskbar-nothing-start-all");
        assert_eq!(all.start_page, StartPage::All);
        assert!(
            all.catalog
                .snapshot
                .entries
                .iter()
                .any(|entry| entry.name == "Photos")
        );
        let recommended = build("taskbar-nothing-start-recommended-many");
        assert_eq!(recommended.recent.snapshot.entries.len(), 6);
        let focus = build("taskbar-nothing-start-focus");
        assert_eq!(focus.start_focus, Some(StartFocus::Pinned(1)));
        let account = build("taskbar-nothing-start-account");
        assert!(matches!(account.flyout, FlyoutState::Start { .. }));
        assert_eq!(
            account.account_menu,
            AccountMenuState::Open {
                focus: Some(AccountAction::ChangeAccountSettings),
            }
        );
        assert!(!account.settings_available);
        assert!(account.shell_tx.is_none());
        assert!(account.tray.power_tx.is_none());
        let search = build("taskbar-nothing-search");
        assert_eq!(search.search_text, "notes");
        assert_eq!(search.catalog.snapshot.entries.len(), 20);
        assert!(matches!(search.flyout, FlyoutState::Start { .. }));
        assert!(search.search.hit_count() > 0);
        let empty = build("taskbar-nothing-search-empty");
        assert_eq!(empty.search_text, "zzz");
        assert_eq!(empty.search.hit_count(), 0);
        let actions = build("taskbar-nothing-search-actions");
        assert_eq!(actions.search.pane, crate::search::SearchPane::Actions);
        assert!(actions.search.hit_count() > 0);
        let confirm = build("taskbar-nothing-search-confirm");
        assert!(
            confirm.search.confirm_uninstall.is_some(),
            "the Nothing confirm scene opens the dialog"
        );
        let unavailable = build("taskbar-nothing-search-unavailable");
        assert!(unavailable.search.phase.is_unavailable());
        let power = build("taskbar-nothing-power-menu");
        assert!(matches!(power.flyout, FlyoutState::Start { .. }));
        assert!(matches!(power.power_menu, PowerMenuState::Open { .. }));
        assert!(!power.tray.power_available());
        assert_eq!(power.recent.snapshot.entries.len(), 6);

        for name in [
            "taskbar-nothing-control",
            "taskbar-nothing-control-media",
            "taskbar-nothing-control-mixed",
            "taskbar-nothing-control-unavailable",
            "taskbar-nothing-control-status",
            "taskbar-nothing-control-wifi",
            "taskbar-nothing-control-bluetooth",
        ] {
            assert!(matches!(
                build(name).flyout,
                FlyoutState::QuickSettings { .. }
            ));
        }
        let wifi = build("taskbar-nothing-control-wifi");
        assert_eq!(wifi.quick_page, QuickPage::Wifi);
        assert_eq!(wifi.tray.wifi, BarTray::fixture_wifi());
        assert_eq!(wifi.tray.wifi.networks.len(), 6);
        let bluetooth = build("taskbar-nothing-control-bluetooth");
        assert_eq!(bluetooth.quick_page, QuickPage::Bluetooth);
        assert_eq!(bluetooth.tray.bluetooth, BarTray::fixture_bluetooth());
        assert_eq!(bluetooth.tray.bluetooth.devices.len(), 2);
        assert_eq!(
            bluetooth.tray.bluetooth.devices[0].battery_percent,
            Some(20)
        );
        assert_eq!(bluetooth.tray.bluetooth.devices[1].battery_percent, None);
        let media = build("taskbar-nothing-control-media");
        assert!(media.tray.media.available);
        assert!(media.tray.media_art.is_some());
        let mixed = build("taskbar-nothing-control-mixed");
        assert_eq!(mixed.tray.radios.wifi, Some(true));
        assert_eq!(mixed.tray.radios.bluetooth, Some(false));
        assert!(mixed.settings_available);
        let unavailable = build("taskbar-nothing-control-unavailable");
        assert_eq!(unavailable.tray.radios.wifi, None);
        assert!(!unavailable.tray.wifi.available);
        assert!(unavailable.tray.wifi.reason.is_some());
        assert_eq!(unavailable.tray.media, MediaSnapshot::empty());
        assert!(unavailable.tray.network.reason.is_some());
        let status = build("taskbar-nothing-control-status");
        assert_eq!(status.tray.network, NetworkSnapshot::not_connected());
        assert_eq!(status.tray.system.snapshot.battery_percent, None);
        assert_eq!(status.tray.system.snapshot.charging, Some(false));

        for name in [
            "taskbar-nothing-notifications",
            "taskbar-nothing-calendar",
            "taskbar-nothing-notifications-many",
        ] {
            let scene = build(name);
            assert_eq!(
                scene.tray.notifications.items.len(),
                if name.ends_with("many") { 6 } else { 2 }
            );
            assert!(scene.tray.notifications_tx.is_some());
            assert_eq!(scene.today_ymd, (2026, 12, 6));
            assert_eq!(scene.centre_month, (2026, 12));
        }
        assert!(matches!(
            build("taskbar-nothing-notifications").flyout,
            FlyoutState::Notifications { .. }
        ));
        assert!(matches!(
            build("taskbar-nothing-calendar").flyout,
            FlyoutState::Calendar { .. }
        ));
        let many = build("taskbar-nothing-notifications-many");
        assert_eq!(many.tray.notifications.items.len(), 6);
        let empty_notifications = build("taskbar-nothing-notifications-empty");
        assert!(empty_notifications.tray.notifications.items.is_empty());
        assert!(empty_notifications.tray.notifications_tx.is_none());
        let denied = build("taskbar-nothing-notifications-denied");
        assert_eq!(
            denied.tray.notifications.access,
            openotch_platform::notifications::NotificationAccess::Denied
        );
        assert!(denied.tray.notifications.reason.is_some());

        let overflow = build("taskbar-nothing-overflow");
        assert_eq!(overflow.apps.snapshot.apps.len(), 13);
        assert!(matches!(overflow.flyout, FlyoutState::Overflow { .. }));
        assert!(matches!(
            overflow.flyout.anchor(),
            Some(rect) if (rect.y - 486.0).abs() < 0.5
        ));
        let menu = build("taskbar-nothing-menu");
        assert!(
            menu.menu
                .as_ref()
                .is_some_and(|menu| menu.app.is_some() && menu.y == 486.0)
        );
        let preview = build("taskbar-nothing-preview");
        assert!(preview.hovered.is_some());
        assert!(preview.pointer_x.is_none(), "preview needs no warp pointer");
    }

    #[test]
    fn tray_overflow_scenes_arm_the_monogram_fixture_and_unavailable_copy() {
        use super::super::TrayOverflowPhase;
        let legacy = app_spec();
        let build_legacy = |name: &str| {
            let (_, builder) = legacy
                .scenes
                .iter()
                .find(|(candidate, _)| *candidate == name)
                .unwrap_or_else(|| panic!("missing scene {name}"));
            let mut state = BarState {
                bar_width: 960.0,
                bar_height: 540.0,
                ..BarState::default()
            };
            builder(&mut state);
            state
        };
        for name in [
            "taskbar-ios-tray-overflow",
            "taskbar-material-tray-overflow",
        ] {
            let state = build_legacy(name);
            assert_eq!(
                state.flyout.kind(),
                Some(FlyoutKind::TrayOverflow),
                "{name}"
            );
            assert_eq!(
                state.tray_overflow.phase,
                TrayOverflowPhase::Ready,
                "{name}"
            );
            assert_eq!(state.tray_overflow.items.len(), 3, "{name}");
            assert_eq!(
                state
                    .tray_overflow
                    .items
                    .iter()
                    .map(|item| item.name.as_str())
                    .collect::<Vec<_>>(),
                vec!["USB eject", "Docker", "Background sync"],
                "{name}"
            );
            assert!(
                state
                    .tray_overflow
                    .items
                    .iter()
                    .all(|item| item.icon.is_none()),
                "{name} uses only the monogram fallback"
            );
            assert!(
                state.tray_overflow.drives.is_empty(),
                "{name} arms no removable-drive list"
            );
            assert!(state.tray_overflow.tx.is_none(), "{name} starts no worker");
            assert!(state.is_primary, "{name}");
        }
        let unavailable = build_legacy("taskbar-material-tray-overflow-unavailable");
        assert_eq!(
            unavailable.tray_overflow.phase,
            TrayOverflowPhase::Unavailable(String::from(
                "The notification area is managed by another shell"
            ))
        );
        assert!(unavailable.tray_overflow.items.is_empty());
        assert!(unavailable.tray_overflow.drives.is_empty());
        assert_eq!(unavailable.flyout.kind(), Some(FlyoutKind::TrayOverflow));

        let island = island_app_spec();
        let build_island = |name: &str| {
            let (_, builder) = island
                .scenes
                .iter()
                .find(|(candidate, _)| *candidate == name)
                .unwrap_or_else(|| panic!("missing scene {name}"));
            let mut state = BarState {
                bar_width: 1280.0,
                bar_height: 540.0,
                ..BarState::default()
            };
            builder(&mut state);
            state
        };
        for (name, theme) in [
            ("taskbar-islands-tray-overflow", Theme::Ios),
            ("taskbar-material-islands-tray-overflow", Theme::Material),
            ("taskbar-haze-islands-tray-overflow", Theme::Haze),
        ] {
            let state = build_island(name);
            assert_eq!(state.theme, theme, "{name}");
            assert_eq!(
                state.flyout.kind(),
                Some(FlyoutKind::TrayOverflow),
                "{name}"
            );
            assert_eq!(
                state.tray_overflow.phase,
                TrayOverflowPhase::Ready,
                "{name}"
            );
            assert_eq!(state.tray_overflow.items.len(), 3, "{name}");
            assert!(
                state.tray_overflow.drives.is_empty(),
                "{name} arms no removable-drive list"
            );
            assert!(state.tray_overflow.tx.is_none(), "{name} starts no worker");
            let frame = super::super::islands::frame(&state);
            assert!(
                matches!(
                    state.flyout.anchor(),
                    Some(rect) if (rect.x - frame.right.x).abs() < 0.01
                        && (rect.y - frame.right.y).abs() < 0.01
                        && (rect.width - frame.right.width).abs() < 0.01
                ),
                "{name}: the island flyout anchors to the right plate"
            );
        }
        let empty = build_island("taskbar-material-islands-tray-overflow-empty");
        assert_eq!(empty.theme, Theme::Material);
        assert_eq!(empty.tray_overflow.phase, TrayOverflowPhase::Ready);
        assert!(empty.tray_overflow.items.is_empty());
        assert!(empty.tray_overflow.drives.is_empty());
        assert_eq!(empty.flyout.kind(), Some(FlyoutKind::TrayOverflow));

        let many = build_island("taskbar-material-islands-tray-overflow-many");
        assert_eq!(many.theme, Theme::Material);
        assert_eq!(many.flyout.kind(), Some(FlyoutKind::TrayOverflow));
        assert_eq!(many.tray_overflow.phase, TrayOverflowPhase::Ready);
        assert_eq!(many.tray_overflow.items.len(), 8);
        assert!(
            many.tray_overflow
                .items
                .iter()
                .all(|item| item.icon.is_none()),
            "the eight-icon strip uses only the monogram fallback"
        );
        assert!(many.tray_overflow.drives.is_empty());
        assert!(many.tray_overflow.tx.is_none());
        let frame = super::super::islands::frame(&many);
        assert!(
            matches!(
                many.flyout.anchor(),
                Some(rect) if (rect.x - frame.right.x).abs() < 0.01
                    && (rect.y - frame.right.y).abs() < 0.01
            ),
            "the eight-icon flyout anchors to the right plate"
        );

        let island_unavailable = build_island("taskbar-islands-tray-overflow-unavailable");
        assert!(matches!(
            island_unavailable.tray_overflow.phase,
            TrayOverflowPhase::Unavailable(_)
        ));
        assert!(island_unavailable.tray_overflow.items.is_empty());
        assert!(island_unavailable.tray_overflow.drives.is_empty());

        let nothing = nthing_app_spec();
        let (_, builder) = nothing
            .scenes
            .iter()
            .find(|(candidate, _)| *candidate == "taskbar-nothing-tray-overflow")
            .expect("nothing tray overflow scene");
        let mut state = BarState {
            bar_width: 720.0,
            bar_height: 540.0,
            ..BarState::default()
        };
        builder(&mut state);
        assert_eq!(state.theme, Theme::Nthing);
        assert_eq!(state.tray_overflow.phase, TrayOverflowPhase::Ready);
        assert_eq!(state.tray_overflow.items.len(), 3);
        assert!(state.tray_overflow.drives.is_empty());
        assert_eq!(state.flyout.kind(), Some(FlyoutKind::TrayOverflow));
        assert!(matches!(
            state.flyout.anchor(),
            Some(rect) if (rect.y - 486.0).abs() < 0.5
        ));
    }

    #[test]
    fn apps_dynamic_scenes_arm_width_driven_rosters_and_fit_on_wide_canvases() {
        use super::super::view;
        let legacy = app_spec();
        let island = island_app_spec();
        let nothing = nthing_app_spec();
        let build = |spec: &AppSpec<BarState>, name: &str, width: f32| {
            let (_, builder) = spec
                .scenes
                .iter()
                .find(|(candidate, _)| *candidate == name)
                .unwrap_or_else(|| panic!("missing scene {name}"));
            let mut state = BarState {
                bar_width: width,
                bar_height: 540.0,
                ..BarState::default()
            };
            builder(&mut state);
            state
        };
        for (name, theme, count) in [
            ("taskbar-islands-apps-dynamic", Theme::Ios, 12usize),
            ("taskbar-material-islands-apps-dynamic", Theme::Material, 10),
            ("taskbar-haze-islands-apps-dynamic", Theme::Haze, 12),
        ] {
            let narrow = build(&island, name, 960.0);
            assert_eq!(narrow.theme, theme, "{name}");
            assert_eq!(narrow.apps.snapshot.apps.len(), count, "{name}");
            assert!(matches!(narrow.flyout, FlyoutState::None), "{name}");
            let narrow_frame = super::super::islands::frame(&narrow);
            let (_, hidden) =
                super::super::islands::island_split(&narrow, narrow_frame.middle.width);
            assert!(
                !hidden.is_empty(),
                "{name}: narrow canvas overflows honestly"
            );

            let wide = build(&island, name, 1920.0);
            let frame = super::super::islands::frame(&wide);
            let (visible, hidden) = super::super::islands::island_split(&wide, frame.middle.width);
            assert!(
                hidden.is_empty(),
                "{name}: wide canvas hides no fitting app"
            );
            assert_eq!(visible.len(), count, "{name}");
            assert!(
                frame.middle.width > narrow_frame.middle.width,
                "{name}: the middle plate grows with the display"
            );
        }
        for (spec, name, theme, count) in [
            (&legacy, "taskbar-ios-apps-dynamic", Theme::Ios, 18usize),
            (
                &legacy,
                "taskbar-material-apps-dynamic",
                Theme::Material,
                17,
            ),
            (&nothing, "taskbar-nothing-apps-dynamic", Theme::Nthing, 18),
        ] {
            let narrow = build(spec, name, 960.0);
            assert_eq!(narrow.theme, theme, "{name}");
            assert_eq!(narrow.apps.snapshot.apps.len(), count, "{name}");
            let (visible, hidden) = view::app_plan(&narrow);
            assert!(!visible.is_empty(), "{name}");
            assert!(
                !hidden.is_empty(),
                "{name}: narrow canvas overflows honestly"
            );
            let wide = build(spec, name, 1920.0);
            let (visible, hidden) = view::app_plan(&wide);
            assert!(hidden.is_empty(), "{name}: wide canvas fits every app");
            assert_eq!(visible.len(), count, "{name}");
        }
    }

    #[test]
    fn search_affordance_scenes_pin_their_fixtures_and_engine() {
        use crate::config::SearchAffordance;
        let island = island_app_spec();
        let legacy = app_spec();
        let nothing = nthing_app_spec();
        let build = |spec: &AppSpec<BarState>, name: &str| {
            let (_, builder) = spec
                .scenes
                .iter()
                .find(|(candidate, _)| *candidate == name)
                .unwrap_or_else(|| panic!("missing scene {name}"));
            let mut state = BarState {
                bar_width: 1920.0,
                bar_height: 540.0,
                ..BarState::default()
            };
            builder(&mut state);
            state
        };
        for name in [
            "taskbar-islands",
            "taskbar-material-islands",
            "taskbar-haze-islands",
            "taskbar-material-islands-search",
            "taskbar-haze-islands-search",
        ] {
            let state = build(&island, name);
            assert_eq!(
                state.search_affordance,
                SearchAffordance::Field,
                "{name} keeps the explicit field fixture"
            );
            assert_eq!(
                state.search_engine,
                openotch_platform::search::SearchEngine::Windows,
                "{name} defaults to Windows Search"
            );
        }
        let icon = build(&island, "taskbar-islands-search-icon");
        assert_eq!(icon.search_affordance, SearchAffordance::Icon);
        let hidden = build(&island, "taskbar-islands-search-hidden");
        assert_eq!(hidden.search_affordance, SearchAffordance::Hide);
        let haze_hidden = build(&island, "taskbar-haze-islands-search-hidden");
        assert_eq!(haze_hidden.theme, Theme::Haze);
        assert_eq!(haze_hidden.search_affordance, SearchAffordance::Hide);
        let material_hidden = build(&legacy, "taskbar-material-search-hidden");
        assert_eq!(material_hidden.theme, Theme::Material);
        assert_eq!(material_hidden.search_affordance, SearchAffordance::Hide);
        for (name, state) in [
            ("taskbar-material", build(&legacy, "taskbar-material")),
            ("taskbar-nothing", build(&nothing, "taskbar-nothing")),
            (
                "taskbar-nothing-search-icon",
                build(&nothing, "taskbar-nothing-search-icon"),
            ),
        ] {
            assert_eq!(
                state.search_affordance,
                SearchAffordance::Icon,
                "{name} keeps the compact icon fixture"
            );
        }
        let nothing_hidden = build(&nothing, "taskbar-nothing-search-hidden");
        assert_eq!(nothing_hidden.search_affordance, SearchAffordance::Hide);
    }

    #[test]
    fn bar_search_scenes_resolve_fixture_app_icons_for_every_hit() {
        let island = island_app_spec();
        let nothing = nthing_app_spec();
        let mut app_hits = 0usize;
        let mut selected_app_icon = false;
        for (name, build) in island.scenes.iter().chain(nothing.scenes.iter()) {
            if !name.contains("search") {
                continue;
            }
            let mut state = BarState::default();
            build(&mut state);
            let Some(snapshot) = state.search.snapshot.as_ref() else {
                continue;
            };
            for hit in snapshot.sections.iter().flat_map(|section| &section.hits) {
                if let openotch_platform::search::IconRef::App(id) = &hit.icon {
                    assert!(
                        state.app_icon(id).is_some(),
                        "{name} app hit {} has no prefilled fixture icon",
                        id.as_str()
                    );
                    app_hits += 1;
                }
            }
            if name.ends_with("-search-actions")
                && let Some(hit) = state.search.selected_hit()
                && let openotch_platform::search::IconRef::App(id) = &hit.icon
            {
                assert!(
                    state.app_icon(id).is_some(),
                    "{name} action header app icon resolves"
                );
                selected_app_icon = true;
            }
        }
        assert!(
            app_hits >= 4,
            "bar search scenes cover app hits ({app_hits})"
        );
        assert!(
            selected_app_icon,
            "an actions scene header proves a resolved app icon"
        );
    }
}
