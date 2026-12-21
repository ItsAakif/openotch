//! Deterministic Nothing panel scenes and fixtures.
//!
//! Every scene starts from the resting Nthing capsule and arms exactly one
//! fixture or open panel. Only the Nthing canvas calls these builders.

use openotch_platform::audio::AudioSnapshot;
use openotch_platform::brightness::BrightnessSnapshot;
use openotch_platform::media::MediaSnapshot;
use openotch_platform::network::NetworkSnapshot;
use openotch_ui::theme::Theme;

use super::super::account_menu::{AccountAction, AccountMenuState};
use super::super::flyout::{FlyoutKind, FlyoutState};
use super::super::geometry::Rect;
use super::super::model::{BarApps, BarCatalog, BarRecent, BarTray, MenuState};
use super::super::{BarState, PowerMenuState, QuickPage, StartFocus, StartPage};
use super::{notifications_sender, scene};

/// The Nothing panel states that change the fixture, flyout or pointer.
#[derive(Clone, Copy)]
pub(super) enum NthingScene {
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
    SearchUnavailable,
    SearchIcon,
    SearchHidden,
    Control,
    ControlMedia,
    ControlMixed,
    ControlUnavailable,
    ControlStatus,
    ControlWifi,
    ControlBluetooth,
    Notifications,
    Calendar,
    NotificationsMany,
    NotificationsEmpty,
    NotificationsDenied,
    Overflow,
    TrayOverflow,
    Menu,
    Preview,
    PowerMenu,
}

/// The overflow fixture with one extra app so the 960 pt scene still shows the
/// overflow plate after the content-fit clock raised the capsule capacity to 12.
fn overflow_fixture() -> BarApps {
    let mut apps = BarApps::fixture_overflow();
    let mut snapshot = apps.snapshot.clone();
    if let Some(template) = snapshot.apps.last().cloned() {
        let number = snapshot.apps.len() + 1;
        let mut extra = template;
        extra.id = openotch_platform::taskbar::AppId::new(format!("extra-app-{number}"));
        extra.name = format!("Extra App {number}");
        extra.pinned = false;
        extra.foreground = false;
        extra.windows = Vec::new();
        snapshot.apps.push(extra);
        apps.apply(snapshot);
    }
    apps
}

/// One deterministic Nothing scene: the capsule plus one shared panel state.
pub(super) fn nthing_scene(state: &mut BarState, kind: NthingScene) {
    scene(state, Theme::Nthing);
    // Existing Nothing scenes keep the tray cluster visible; the hidden-tray
    // layout is covered by geometry/unit tests.
    state.taskbar_tray = true;
    let bar = state.tokens().bar();
    let layout = super::super::view::nothing::anchors(state, &bar);
    let anchor = |rect: Rect| Rect::new(rect.x, layout.capsule.y, rect.width, rect.height);
    match kind {
        NthingScene::Rest => {}
        NthingScene::Start => {
            state.catalog = BarCatalog::fixture();
            super::seed_fixture_start_pins(state);
            state.flyout = FlyoutState::open(FlyoutKind::Start, anchor(layout.start));
        }
        NthingScene::StartPinnedMany => {
            state.apps = BarApps::fixture_pinned_many();
            state.catalog = BarCatalog::fixture();
            state.recent = BarRecent::fixture();
            state.sync_start_pins(&BarApps::fixture_start_pins());
            let layout = super::super::view::nothing::anchors(state, &bar);
            state.flyout = FlyoutState::open(
                FlyoutKind::Start,
                Rect::new(
                    layout.start.x,
                    layout.capsule.y,
                    layout.start.width,
                    layout.start.height,
                ),
            );
        }
        NthingScene::StartAll => {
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
            state.flyout = FlyoutState::open(FlyoutKind::Start, anchor(layout.start));
        }
        NthingScene::StartRecommendedMany => {
            state.catalog = BarCatalog::fixture();
            state.recent = BarRecent::fixture();
            super::seed_fixture_start_pins(state);
            state.flyout = FlyoutState::open(FlyoutKind::Start, anchor(layout.start));
        }
        NthingScene::StartFocus => {
            state.catalog = BarCatalog::fixture();
            super::seed_fixture_start_pins(state);
            state.flyout = FlyoutState::open(FlyoutKind::Start, anchor(layout.start));
            state.start_focus = Some(StartFocus::Pinned(1));
        }
        NthingScene::StartAccount => {
            state.catalog = BarCatalog::fixture();
            state.recent = BarRecent::fixture();
            super::seed_fixture_start_pins(state);
            state.flyout = FlyoutState::open(FlyoutKind::Start, anchor(layout.start));
            state.account_menu = AccountMenuState::Open {
                focus: Some(AccountAction::ChangeAccountSettings),
            };
        }
        NthingScene::Search => {
            state.catalog = BarCatalog::fixture();
            super::seed_search(state, "notes");
            super::select_file_hit(state);
            state.flyout = FlyoutState::open(FlyoutKind::Start, anchor(layout.start));
        }
        NthingScene::SearchEmpty => {
            state.catalog = BarCatalog::fixture();
            super::seed_search(state, "zzz");
            state.flyout = FlyoutState::open(FlyoutKind::Start, anchor(layout.start));
        }
        NthingScene::SearchActions => {
            state.catalog = BarCatalog::fixture();
            super::seed_search(state, "co");
            state.search.pane = crate::search::SearchPane::Actions;
            state.search.action_focus = Some(openotch_platform::search::SearchActionKind::Open);
            state.flyout = FlyoutState::open(FlyoutKind::Start, anchor(layout.start));
        }
        NthingScene::SearchConfirm => {
            state.catalog = BarCatalog::fixture();
            super::seed_search(state, "aurora");
            state.flyout = FlyoutState::open(FlyoutKind::Start, anchor(layout.start));
            state.apply_search_event(crate::search::SearchUiEvent::SelectAction(
                openotch_platform::search::SearchActionKind::Uninstall,
            ));
        }
        NthingScene::SearchUnavailable => {
            super::seed_search_unavailable(state, "note", "The search worker could not start");
            state.flyout = FlyoutState::open(FlyoutKind::Start, anchor(layout.start));
        }
        NthingScene::SearchIcon => {
            state.search_affordance = crate::config::SearchAffordance::Icon;
        }
        NthingScene::SearchHidden => {
            state.search_affordance = crate::config::SearchAffordance::Hide;
        }
        NthingScene::Control => {
            state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, anchor(layout.wifi));
        }
        NthingScene::ControlMedia => {
            state.tray.apply_media(BarTray::fixture_media_with_art());
            state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, anchor(layout.wifi));
        }
        NthingScene::ControlMixed => {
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
            state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, anchor(layout.wifi));
        }
        NthingScene::ControlUnavailable => {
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
            state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, anchor(layout.wifi));
        }
        NthingScene::ControlStatus => {
            state.tray.network = NetworkSnapshot::not_connected();
            state.tray.system.snapshot.battery_percent = None;
            state.tray.system.snapshot.charging = Some(false);
            state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, anchor(layout.wifi));
        }
        NthingScene::ControlWifi => {
            state.tray.wifi = BarTray::fixture_wifi();
            state.quick_page = QuickPage::Wifi;
            state.wifi_focus = None;
            state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, anchor(layout.wifi));
        }
        NthingScene::ControlBluetooth => {
            state.tray.bluetooth = BarTray::fixture_bluetooth();
            state.quick_page = QuickPage::Bluetooth;
            state.bluetooth_focus = None;
            state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, anchor(layout.wifi));
        }
        NthingScene::Notifications => {
            state.tray.notifications_tx = Some(notifications_sender());
            state.flyout = FlyoutState::open(FlyoutKind::Notifications, anchor(layout.bell));
        }
        NthingScene::Calendar => {
            state.tray.notifications_tx = Some(notifications_sender());
            state.flyout = FlyoutState::open(FlyoutKind::Calendar, anchor(layout.clock));
        }
        NthingScene::NotificationsMany => {
            state.tray.notifications = BarTray::fixture_notifications_many();
            state.tray.notifications_tx = Some(notifications_sender());
            state.flyout = FlyoutState::open(FlyoutKind::Notifications, anchor(layout.bell));
        }
        NthingScene::NotificationsEmpty => {
            state.tray.notifications = BarTray::fixture_notifications_empty();
            state.flyout = FlyoutState::open(FlyoutKind::Notifications, anchor(layout.bell));
        }
        NthingScene::NotificationsDenied => {
            state.tray.notifications = BarTray::fixture_notifications_denied();
            state.flyout = FlyoutState::open(FlyoutKind::Notifications, anchor(layout.bell));
        }
        NthingScene::Overflow => {
            state.apps = overflow_fixture();
            let layout = super::super::view::nothing::anchors(state, &bar);
            let rect = layout.overflow.unwrap_or(layout.capsule);
            state.flyout = FlyoutState::open(
                FlyoutKind::Overflow,
                Rect::new(rect.x, layout.capsule.y, rect.width, rect.height),
            );
        }
        NthingScene::TrayOverflow => {
            state
                .tray_overflow
                .apply_snapshot(BarTray::fixture_tray_overflow());
            state
                .tray_overflow
                .apply_removable_snapshot(BarTray::fixture_removable());
            state.flyout = FlyoutState::open(FlyoutKind::TrayOverflow, anchor(layout.chevron));
        }
        NthingScene::Menu => {
            state.catalog = BarCatalog::fixture();
            if let Some(id) = state.apps.snapshot.apps.first().map(|app| app.id.clone())
                && let Some(x) = super::super::view::nothing::app_plate_centre(state, &bar, 0)
            {
                state.app_menu = super::super::app_menu::AppMenuUi {
                    jump_app: Some(id.clone()),
                    jump: super::super::app_menu::fixture_compact_jump_list(),
                    requested: true,
                };
                state.menu = Some(MenuState {
                    x,
                    y: layout.capsule.y,
                    app: Some(id),
                });
            }
        }
        NthingScene::Preview => {
            super::window_preview::nothing_preview(state);
        }
        NthingScene::PowerMenu => {
            state.catalog = BarCatalog::fixture();
            state.recent = BarRecent::fixture();
            super::seed_fixture_start_pins(state);
            state.flyout = FlyoutState::open(FlyoutKind::Start, anchor(layout.start));
            state.power_menu = PowerMenuState::Open {
                armed: None,
                focus: None,
            };
        }
    }
    state.sync_app_icons();
    super::seed_search_fixture_icons(state);
}
