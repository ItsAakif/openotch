//! Nthing full-panel integration tests: host anchors, shared layering,
//! footer actions, quick settings, the combined centre, menus and the power
//! menu. Every command goes to a fake channel; no real worker is started.

use std::sync::mpsc;

use openotch_platform::audio::AudioCommand;
use openotch_platform::notifications::{NotificationAccess, NotificationCommand};
use openotch_platform::power::PowerAction;
use openotch_platform::radios::RadioCommand;
use openotch_platform::search::{
    FIXTURE_NOW_UNIX_SECS as SEARCH_NOW, SearchScope, fixture_snapshot,
};
use openotch_platform::taskbar::AppsCommand;
use openotch_ui::rune::{App, ElementInfo, Env, Key, KeyEvent, Mods, Runtime};
use openotch_ui::theme::{PanelTokens, StartPlanKind, Theme};
use openotch_ui::tokens;

use crate::config::TaskbarLayout;

use super::flyout::{FlyoutKind, FlyoutState};
use super::geometry::Rect;
use super::model::{BarApps, BarTray, MenuState};
use super::panels::PanelRoom;
use super::power_menu::PowerMenuState;
use super::start::start_plan;
use super::view::nothing::{anchors, app_plate_centre};
use super::{BarMode, BarState, State, view};

fn nothing_state(width: f32, height: f32) -> BarState {
    let mut state = BarState {
        theme: Theme::Nthing,
        mode: BarMode::Takeover,
        accent: tokens::NOTHING_ACCENT,
        visibility: State::Shown,
        layout: TaskbarLayout::Centered,
        apps: BarApps::fixture(),
        tray: BarTray::fixture(),
        edge_inset: tokens::BAR_THEME_BOTTOM_MARGIN,
        bar_width: width,
        bar_height: height,
        // Existing capsule tests pin the compact icon; Field/Hide have cases below.
        search_affordance: crate::config::SearchAffordance::Icon,
        clock_label: String::from("9:41"),
        date_label: String::from("Sunday, December 6"),
        clock_hhmm: u16::MAX,
        taskbar_tray: true,
        ..BarState::default()
    };
    state.sync_start_pins(&BarApps::fixture_base_start_pins());
    state
}

fn runtime(state: BarState) -> Runtime<BarState> {
    let width = state.bar_width;
    let height = state.bar_height;
    Runtime::new(state, view, (width, height), Env::new(true, 1.0))
}

fn element(rt: &Runtime<BarState>, key: &str) -> ElementInfo {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing {key}"))
}

fn keyed(rt: &Runtime<BarState>, prefix: &str) -> Vec<ElementInfo> {
    rt.elements()
        .into_iter()
        .filter(|element| {
            element
                .key
                .as_deref()
                .is_some_and(|key| key.starts_with(prefix))
        })
        .collect()
}

fn press(rt: &mut Runtime<BarState>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

fn send_key(rt: &mut Runtime<BarState>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    rt.frame(0.0);
}

fn focus_key(rt: &mut Runtime<BarState>, key: &str) {
    let key = key.to_owned();
    rt.update(move |_, tx| tx.focus_when_shown(&key, false));
    rt.frame(0.0);
}

fn text_element(rt: &Runtime<BarState>, label: &str) -> ElementInfo {
    rt.elements()
        .into_iter()
        .find(|element| element.text.as_deref() == Some(label))
        .unwrap_or_else(|| panic!("missing text {label:?}"))
}

fn has_text(rt: &Runtime<BarState>, label: &str) -> bool {
    rt.elements()
        .iter()
        .any(|element| element.text.as_deref() == Some(label))
}

fn panel_bottom(rect: [f32; 4]) -> f32 {
    rect[1] + rect[3]
}

#[test]
fn nothing_panel_host_anchors_at_the_capsule_top_for_every_room() {
    let mut rt = runtime(nothing_state(720.0, 540.0));
    rt.frame(0.0);
    let layout = anchors(&rt.state, &rt.state.tokens().bar());
    assert_eq!(layout.capsule.y, 486.0);
    press(&mut rt, "bar-start");
    assert_eq!(rt.state.flyout.kind(), Some(FlyoutKind::Start));
    assert_eq!(rt.state.flyout.anchor().map(|rect| rect.y), Some(486.0));
    let start = element(&rt, "island-panel-start");
    assert_eq!(start.rect[2], 560.0);
    assert!((panel_bottom(start.rect) - 478.0).abs() <= 0.6);
    assert!(
        (start.rect[0] - (720.0 - 560.0) / 2.0).abs() <= 0.6,
        "Start centres on the display: {:?}",
        start.rect
    );

    // 150%: the adaptive overlay is 720 tall, the capsule sits at 666 and the
    // room above it is 658.
    let mut tall = runtime(nothing_state(1280.0, 720.0));
    tall.frame(0.0);
    press(&mut tall, "bar-start");
    let panel = element(&tall, "island-panel-start");
    assert_eq!(panel.rect[2], 560.0);
    assert!((panel_bottom(panel.rect) - 658.0).abs() <= 0.6);
    assert!(panel.rect[1] >= 0.0);

    // The 744 pt adaptive ceiling leaves a 682 pt room.
    let mut max = runtime(nothing_state(1280.0, 744.0));
    max.frame(0.0);
    press(&mut max, "bar-start");
    let panel = element(&max, "island-panel-start");
    assert!((panel_bottom(panel.rect) - 682.0).abs() <= 0.6);
    assert!(panel.rect[1] >= 0.0);

    // The fixture Spotlight panel anchors at the Search plate's x and the
    // capsule top; the live bar search entry no longer opens it.
    let mut search_state = nothing_state(720.0, 540.0);
    let layout = anchors(&search_state, &search_state.tokens().bar());
    search_state.flyout = FlyoutState::open(
        FlyoutKind::Spotlight,
        Rect::new(
            layout.search.x,
            layout.capsule.y,
            layout.search.width,
            layout.search.height,
        ),
    );
    let mut search = runtime(search_state);
    search.frame(0.0);
    assert_eq!(search.state.flyout.kind(), Some(FlyoutKind::Spotlight));
    assert_eq!(search.state.flyout.anchor().map(|rect| rect.y), Some(486.0));
    let panel = element(&search, "island-panel-search");
    assert_eq!(panel.rect[2], 420.0);
    assert!((panel_bottom(panel.rect) - 478.0).abs() <= 0.6);
    assert!((panel.rect[0] - layout.search.x).abs() <= 0.6);
}

#[test]
fn nothing_trailing_popups_right_anchor_while_start_and_overflow_stay_put() {
    let display = 720.0_f32;
    let safe_right = display - tokens::BAR_ISLAND_MARGIN;
    for (key, kind, panel_key) in [
        (
            "bar-wifi",
            FlyoutKind::QuickSettings,
            "island-panel-control",
        ),
        (
            "bar-volume",
            FlyoutKind::QuickSettings,
            "island-panel-control",
        ),
        (
            "bar-battery",
            FlyoutKind::QuickSettings,
            "island-panel-control",
        ),
        (
            "bar-notifications",
            FlyoutKind::Notifications,
            "island-panel-notifications",
        ),
        (
            "bar-clock-target",
            FlyoutKind::Calendar,
            "island-panel-calendar",
        ),
        (
            "bar-hidden-icons",
            FlyoutKind::TrayOverflow,
            "island-panel-tray-overflow",
        ),
    ] {
        let mut rt = runtime(nothing_state(display, 540.0));
        rt.frame(0.0);
        press(&mut rt, key);
        assert_eq!(rt.state.flyout.kind(), Some(kind), "{key}");
        let panel = element(&rt, panel_key).rect;
        assert!(
            (panel[0] + panel[2] - safe_right).abs() <= 0.6,
            "{key}: panel right edge {} must land on safe right edge {safe_right}",
            panel[0] + panel[2]
        );
        assert!(
            panel[0] >= tokens::BAR_ISLAND_MARGIN - 0.6,
            "{key}: left clamp"
        );
        assert!(
            panel[1] >= 0.0 && panel[1] + panel[3] <= 478.0 + 0.6,
            "{key}: panel stays above the capsule top inside the display: {panel:?}"
        );
        let anchor = rt.state.flyout.anchor().expect("anchor");
        let centred_x = anchor.center_x() - panel[2] / 2.0;
        assert!(
            (panel[0] - centred_x).abs() > 1.0,
            "{key}: a trailing panel must never centre on its target x"
        );
    }

    // Start centres on the display, not on its left-hand plate.
    let mut start_rt = runtime(nothing_state(display, 540.0));
    start_rt.frame(0.0);
    let layout = anchors(&start_rt.state, &start_rt.state.tokens().bar());
    press(&mut start_rt, "bar-start");
    let start = element(&start_rt, "island-panel-start").rect;
    assert!(
        (start[0] + start[2] / 2.0 - display / 2.0).abs() <= 0.6,
        "Start centres on the display: {start:?} with plate {:?}",
        layout.start
    );
    assert!(
        (start[0] - layout.start.x).abs() > 1.0,
        "Start does not left-anchor on its plate"
    );

    // Overflow still centres on its overflow plate, not the right edge.
    let mut overflow_state = nothing_state(display, 540.0);
    overflow_state.apps = BarApps::fixture_overflow();
    let overflow_layout = anchors(&overflow_state, &overflow_state.tokens().bar());
    let overflow_anchor = overflow_layout.overflow.expect("overflow plate");
    let mut overflow_rt = runtime(overflow_state);
    overflow_rt.frame(0.0);
    press(&mut overflow_rt, "bar-overflow");
    let overflow_panel = element(&overflow_rt, "island-panel-overflow").rect;
    let centre = overflow_panel[0] + overflow_panel[2] / 2.0;
    assert!(
        (centre - (overflow_anchor.x + overflow_anchor.width / 2.0)).abs() <= 0.6,
        "Overflow stays centred on its anchor: {overflow_panel:?} vs {overflow_anchor:?}"
    );
    assert!(
        (overflow_panel[0] + overflow_panel[2] - safe_right).abs() > 1.0,
        "Overflow never right-aligns"
    );
}

#[test]
fn nothing_targets_open_shared_flyouts_and_keep_native_chords() {
    let (tx, rx) = mpsc::channel();
    for (key, kind) in [
        ("bar-wifi", FlyoutKind::QuickSettings),
        ("bar-volume", FlyoutKind::QuickSettings),
        ("bar-battery", FlyoutKind::QuickSettings),
        ("bar-notifications", FlyoutKind::Notifications),
        ("bar-clock-target", FlyoutKind::Calendar),
        ("bar-hidden-icons", FlyoutKind::TrayOverflow),
    ] {
        let mut state = nothing_state(720.0, 540.0);
        state.shell_tx = Some(tx.clone());
        let mut rt = runtime(state);
        rt.frame(0.0);
        press(&mut rt, key);
        assert_eq!(rt.state.flyout.kind(), Some(kind), "{key}");
        assert_eq!(
            rt.state.flyout.anchor().map(|rect| rect.y),
            Some(486.0),
            "{key} anchors at the capsule top"
        );
        assert!(rx.try_recv().is_err(), "{key} sends no Win chord");
    }
    let mut state = nothing_state(720.0, 540.0);
    state.shell_tx = Some(tx.clone());
    let mut rt = runtime(state);
    rt.frame(0.0);
    press(&mut rt, "bar-show-desktop");
    assert_eq!(rx.try_recv(), Ok(super::ShellAction::ShowDesktop));
    assert!(rx.try_recv().is_err(), "show desktop sends one action");
    assert_eq!(rt.state.flyout.kind(), None);
    let mut state = nothing_state(720.0, 540.0);
    state.shell_tx = Some(tx.clone());
    let mut rt = runtime(state);
    rt.frame(0.0);
    press(&mut rt, "bar-start");
    assert!(rx.try_recv().is_err(), "Start opens the shared panel");
    assert_eq!(rt.state.flyout.kind(), Some(FlyoutKind::Start));
    assert!(rt.find("island-panel-start").is_some());
    press(&mut rt, "bar-search");
    assert_eq!(
        rx.try_recv(),
        Ok(super::ShellAction::Search),
        "an empty Search press opens Windows Search on the default engine"
    );
    assert_eq!(
        rt.state.flyout.kind(),
        None,
        "Search never opens internal Spotlight"
    );
    assert!(rt.find("island-panel-search").is_none());
}

#[test]
fn nothing_start_planner_uses_fill_room_and_renders_six_columns() {
    let panel = PanelTokens::nothing();
    assert_eq!(panel.start_plan, StartPlanKind::FillRoom);
    let plan = |room_height: f32| {
        start_plan(
            20,
            6,
            &panel,
            PanelRoom {
                width: 720.0,
                height: room_height,
            },
        )
    };
    let at_472 = plan(472.0);
    assert_eq!(at_472.pinned_shown, 6);
    assert_eq!(at_472.pinned_more, 14);
    assert_eq!(at_472.recent_shown, 6);
    assert_eq!(at_472.recent_more, 0);
    assert_eq!(at_472.height, 464.0);
    assert!(!at_472.pinned_more_line);
    let at_652 = plan(652.0);
    assert_eq!(at_652.pinned_shown, 18);
    assert_eq!(at_652.pinned_more, 2);
    assert_eq!(at_652.height, 632.0);
    assert!(!at_652.pinned_more_line);
    let at_676 = plan(676.0);
    assert_eq!(at_676.pinned_shown, 18);
    assert_eq!(at_676.pinned_more, 2);
    assert_eq!(at_676.height, 656.0);
    assert!(at_676.pinned_more_line);

    let mut state = nothing_state(720.0, 540.0);
    state.catalog = super::model::BarCatalog::fixture();
    let mut rt = runtime(state);
    rt.frame(0.0);
    press(&mut rt, "bar-start");
    let title = text_element(&rt, "START");
    let style = title.text_style.expect("Start title style");
    assert_eq!((style.size, style.weight), (13.0, 600.0));
    assert!(has_text(&rt, "PINNED"));
    assert!(has_text(&rt, "RECOMMENDED"));
    let section = text_element(&rt, "PINNED")
        .text_style
        .expect("section style");
    assert_eq!((section.size, section.weight), (10.0, 500.0));
    assert_eq!(element(&rt, "start-search-row").rect[3], 40.0);
    assert!(
        element(&rt, "start-search-field").focused,
        "opening Start focuses the search field"
    );
    assert_eq!(element(&rt, "start-footer").rect[3], 48.0);
    let cell = element(&rt, "start-app-1");
    assert!((cell.rect[2] - tokens::NOTHING_GRID_COL_WIDTH).abs() <= 0.6);
    assert_eq!(cell.rect[3], 76.0);
    assert!(keyed(&rt, "start-app-").len() <= 6);
    let gear = element(&rt, "start-gear");
    assert_eq!((gear.rect[2], gear.rect[3]), (28.0, 28.0));
    assert!(gear.focusable, "the Windows Settings gear is always active");
    assert_eq!(gear.label.as_deref(), Some("Settings"));
    assert_eq!(gear.help.as_deref(), Some("Open Windows Settings"));
    let power = element(&rt, "start-power");
    assert_eq!((power.rect[2], power.rect[3]), (28.0, 28.0));
    let user = text_element(&rt, "Openotch");
    let user_style = user.text_style.expect("user style");
    assert_eq!((user_style.size, user_style.weight), (13.0, 600.0));
    assert!(has_text(&rt, "O"), "the avatar shows the initial");
}

#[test]
fn nothing_search_empty_copy_and_all_apps_header_use_nothing_tokens() {
    let mut state = nothing_state(720.0, 540.0);
    state.apps = BarApps::default();
    state.catalog = super::model::BarCatalog::default();
    let bar = state.tokens().bar();
    let layout = anchors(&state, &bar);
    state.flyout = FlyoutState::open(
        FlyoutKind::Spotlight,
        Rect::new(
            layout.search.x,
            layout.capsule.y,
            layout.search.width,
            layout.search.height,
        ),
    );
    let mut rt = runtime(state);
    rt.frame(0.0);
    assert!(has_text(&rt, "SEARCH"));
    assert!(has_text(&rt, "Type to search apps, settings and files"));

    let mut state = nothing_state(720.0, 540.0);
    state.catalog = super::model::BarCatalog::fixture();
    state.set_search_text("zzz");
    state.search = crate::search::SearchUiState::fixture(
        "zzz",
        fixture_snapshot(SearchScope::Start, "zzz", SEARCH_NOW),
    );
    let bar = state.tokens().bar();
    let layout = anchors(&state, &bar);
    state.flyout = FlyoutState::open(
        FlyoutKind::Spotlight,
        Rect::new(
            layout.search.x,
            layout.capsule.y,
            layout.search.width,
            layout.search.height,
        ),
    );
    let mut rt = runtime(state);
    rt.frame(0.0);
    assert_eq!(rt.state.flyout.kind(), Some(FlyoutKind::Spotlight));
    assert!(has_text(&rt, "SEARCH"));
    assert!(has_text(&rt, "No results for \"zzz\""));
    assert!(rt.find("search-empty").is_some());

    let mut state = nothing_state(720.0, 540.0);
    state.catalog = super::model::BarCatalog::fixture();
    state.start_page = super::StartPage::All;
    let bar = state.tokens().bar();
    let layout = anchors(&state, &bar);
    state.flyout = FlyoutState::open(
        FlyoutKind::Start,
        Rect::new(
            layout.start.x,
            layout.capsule.y,
            layout.start.width,
            layout.start.height,
        ),
    );
    let mut rt = runtime(state);
    rt.frame(0.0);
    assert!(has_text(&rt, "ALL APPS"));
    let title = text_element(&rt, "ALL APPS");
    let style = title.text_style.expect("All apps title");
    assert_eq!((style.size, style.weight), (13.0, 600.0));
    assert_eq!(element(&rt, "start-back").rect[2], 56.0);
    assert_eq!(element(&rt, "start-back").rect[3], 28.0);
}

#[test]
fn nothing_start_footer_gear_opens_windows_settings() {
    let (tx, rx) = mpsc::channel();
    let mut state = nothing_state(720.0, 540.0);
    assert!(
        !state.settings_available,
        "the gear opens Windows Settings without the host opener"
    );
    state.shell_tx = Some(tx);
    let mut rt = runtime(state);
    rt.frame(0.0);
    press(&mut rt, "bar-start");
    let gear = element(&rt, "start-gear");
    assert!(gear.focusable, "the Windows Settings gear is always active");
    assert_eq!(gear.label.as_deref(), Some("Settings"));
    assert_eq!(gear.help.as_deref(), Some("Open Windows Settings"));
    press(&mut rt, "start-gear");
    assert_eq!(rx.try_recv(), Ok(super::ShellAction::WindowsSettings));
    assert_eq!(
        rt.state.flyout.kind(),
        None,
        "opening settings closes Start"
    );
}

#[test]
fn nothing_power_menu_layer_arms_confirms_and_escape_closes_only_the_menu() {
    let mut state = nothing_state(720.0, 540.0);
    let mut rt = runtime(state.clone());
    rt.frame(0.0);
    press(&mut rt, "bar-start");
    press(&mut rt, "start-power");
    assert!(matches!(rt.state.power_menu, PowerMenuState::Open { .. }));
    let menu = element(&rt, "island-power-menu");
    assert_eq!(menu.rect[2], 220.0);
    assert_eq!(menu.rect[3], 216.0, "4 rows + 8 pad + 40 reason row");
    assert!(has_text(&rt, "Power actions are unavailable in this run"));
    for key in [
        "power-lock",
        "power-sleep",
        "power-restart",
        "power-shutdown",
    ] {
        let row = element(&rt, key);
        assert_eq!(row.rect[3], 40.0);
        assert!(!row.focusable);
    }
    press(&mut rt, "start-power");
    assert!(matches!(rt.state.power_menu, PowerMenuState::Closed));

    let (tx, rx) = mpsc::channel();
    state.tray.power_tx = Some(tx);
    let mut rt = runtime(state);
    rt.frame(0.0);
    press(&mut rt, "bar-start");
    focus_key(&mut rt, "start-search-field");
    press(&mut rt, "start-power");
    let menu = element(&rt, "island-power-menu").rect;
    let start = element(&rt, "island-panel-start").rect;
    assert!(menu[0] >= tokens::BAR_ISLAND_MARGIN);
    assert!(panel_bottom(start) <= 478.0 + 0.6);
    assert!((panel_bottom(menu) - (panel_bottom(start) - 40.0)).abs() > 0.0);
    press(&mut rt, "power-restart");
    assert!(rx.try_recv().is_err(), "first press only arms");
    assert!(has_text(&rt, "Press again to restart"));
    press(&mut rt, "power-restart");
    assert_eq!(rx.try_recv(), Ok(PowerAction::Restart));
    assert!(rx.try_recv().is_err(), "confirm sends once");
    assert!(matches!(rt.state.power_menu, PowerMenuState::Closed));

    press(&mut rt, "start-power");
    send_key(&mut rt, Key::Down);
    assert!(matches!(
        rt.state.power_menu,
        PowerMenuState::Open {
            focus: Some(PowerAction::Lock),
            ..
        }
    ));
    send_key(&mut rt, Key::Down);
    send_key(&mut rt, Key::Enter);
    assert!(matches!(rt.state.power_menu, PowerMenuState::Closed));
    assert_eq!(rx.try_recv(), Ok(PowerAction::Sleep));
    assert_eq!(rt.state.flyout.kind(), Some(FlyoutKind::Start));

    press(&mut rt, "start-power");
    send_key(&mut rt, Key::Escape);
    assert!(matches!(rt.state.power_menu, PowerMenuState::Closed));
    assert_eq!(
        rt.state.flyout.kind(),
        Some(FlyoutKind::Start),
        "Escape closes only the power menu first"
    );
    press(&mut rt, "start-power");
    press(&mut rt, "power-lock");
    assert_eq!(rx.try_recv(), Ok(PowerAction::Lock));
}

#[test]
fn nothing_control_opens_380_by_478_parity_grid_with_media_sliders_and_status() {
    let (radio_tx, radio_rx) = mpsc::channel();
    let (audio_tx, audio_rx) = mpsc::channel();
    let (bright_tx, _bright_rx) = mpsc::channel();
    let mut state = nothing_state(720.0, 540.0);
    state.tray.radios_tx = Some(radio_tx);
    state.tray.audio_tx = Some(audio_tx);
    state.tray.brightness_tx = Some(bright_tx);
    state.tray.system.snapshot.charging = Some(false);
    state.tray.apply_media(BarTray::fixture_media_with_art());
    let mut rt = runtime(state);
    rt.frame(0.0);
    press(&mut rt, "bar-wifi");
    assert_eq!(rt.state.flyout.kind(), Some(FlyoutKind::QuickSettings));
    let panel = element(&rt, "island-panel-control");
    assert_eq!((panel.rect[2], panel.rect[3]), (380.0, 478.0));
    assert!((panel_bottom(panel.rect) - 478.0).abs() <= 0.6);
    assert!(element(&rt, "control-body").scroll_axes[1]);
    let wifi = element(&rt, "control-wifi");
    let bluetooth = element(&rt, "control-bluetooth");
    assert_eq!((wifi.rect[3], wifi.radius), (64.0, 16.0));
    assert_eq!(bluetooth.rect[3], 64.0);
    assert!((wifi.rect[2] - 169.0).abs() <= 0.6);
    assert!((bluetooth.rect[2] - 169.0).abs() <= 0.6);
    assert_eq!(element(&rt, "control-wifi-icon").rect[2], 40.0);
    assert_eq!(element(&rt, "control-wifi-chevron").rect[2], 14.0);
    let media = element(&rt, "control-media");
    assert_eq!((media.rect[3], media.radius), (64.0, 16.0));
    assert_eq!(element(&rt, "control-media-art").rect[2], 40.0);
    let strip = element(&rt, "control-status-strip");
    assert_eq!((strip.rect[3], strip.radius), (40.0, 16.0));
    let battery_cell = element(&rt, "control-status-battery");
    let inside_cell = |rect: [f32; 4]| {
        rect[0] >= battery_cell.rect[0] - 0.5
            && rect[0] + rect[2] <= battery_cell.rect[0] + battery_cell.rect[2] + 0.5
            && rect[1] >= battery_cell.rect[1] - 0.5
            && rect[1] + rect[3] <= battery_cell.rect[1] + battery_cell.rect[3] + 0.5
    };
    let battery_fill = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("battery-fill") && inside_cell(element.rect))
        .expect("battery readout fill");
    assert!(
        inside_cell(battery_fill.rect),
        "the drawn battery fill stays inside the readout cell: {:?} vs {:?}",
        battery_fill.rect,
        battery_cell.rect
    );
    assert_eq!(
        battery_fill.fill,
        tokens::NOTHING_TEXT,
        "the drawn battery fills white, never green"
    );
    assert_eq!(element(&rt, "control-volume-slider").rect[3], 48.0);
    assert_eq!(element(&rt, "control-brightness-slider").rect[3], 48.0);
    assert_eq!(element(&rt, "control-status").rect[3], 32.0);
    assert!(
        keyed(&rt, "control-toggle-").is_empty(),
        "no dead toggle row"
    );
    let gear = element(&rt, "control-gear");
    assert_eq!((gear.rect[2], gear.rect[3]), (28.0, 28.0));
    assert!(!gear.focusable);
    press(&mut rt, "control-wifi-icon");
    assert_eq!(
        radio_rx.try_recv(),
        Ok(RadioCommand::Set {
            wifi: true,
            on: false
        })
    );
    focus_key(&mut rt, "control-volume-track");
    send_key(&mut rt, Key::Right);
    assert_eq!(audio_rx.try_recv(), Ok(AudioCommand::SetPercent(67)));
    send_key(&mut rt, Key::Escape);
    assert_eq!(rt.state.flyout.kind(), None, "Escape closes Quick Settings");
}

#[test]
fn nothing_centre_combines_calendar_and_notifications_and_forwards_clear_all() {
    let mut state = nothing_state(720.0, 540.0);
    let (tx, rx) = mpsc::channel();
    state.tray.notifications_tx = Some(tx);
    state.centre_month = (2025, 1);
    let mut rt = runtime(state);
    rt.frame(0.0);
    press(&mut rt, "bar-notifications");
    assert_eq!(rt.state.flyout.kind(), Some(FlyoutKind::Notifications));
    assert_eq!(
        rt.state.centre_month,
        (2026, 12),
        "opening resets the month cursor"
    );
    let panel = element(&rt, "island-panel-notifications");
    assert_eq!(panel.rect[2], 380.0);
    assert!((panel_bottom(panel.rect) - 478.0).abs() <= 0.6);
    assert_eq!(panel.rect[3], 464.0, "2 rows + clear footer fit 478");
    let calendar = element(&rt, "centre-calendar");
    assert_eq!(calendar.rect[3], 240.0);
    assert_eq!(element(&rt, "centre-calendar-header").rect[3], 24.0);
    assert_eq!(element(&rt, "centre-calendar-weekdays").rect[3], 16.0);
    let title = text_element(&rt, "DECEMBER 2026");
    let style = title.text_style.expect("month style");
    assert_eq!((style.size, style.weight), (13.0, 600.0));
    let weekday = text_element(&rt, "Mo");
    assert_eq!(weekday.text_style.expect("weekday style").size, 9.0);
    let day = text_element(&rt, "6");
    let day_style = day.text_style.expect("day numeral style");
    assert_eq!((day_style.size, day_style.weight), (12.0, 500.0));
    let today = element(&rt, "centre-today");
    assert_eq!((today.rect[2], today.rect[3]), (22.0, 22.0));
    assert_eq!(today.fill, tokens::NOTHING_ACCENT);
    assert!(
        element(&rt, "centre-notification-list").focused,
        "the bell focuses the notification list"
    );
    let notif = element(&rt, "notification-2");
    assert_eq!(notif.rect[3], 56.0);
    let next = element(&rt, "notification-1");
    assert!((next.rect[1] - (notif.rect[1] + notif.rect[3]) - 4.0).abs() <= 0.6);
    let notif_title = text_element(&rt, "Weekly review starts in 10 minutes");
    let title_style = notif_title.text_style.expect("notification title style");
    assert_eq!((title_style.size, title_style.weight), (12.0, 600.0));
    let body = text_element(&rt, "Design review");
    assert_eq!(body.text_style.expect("body style").size, 10.0);
    assert!(has_text(&rt, "NOTIFICATIONS"));
    let clear = element(&rt, "notifications-clear");
    assert_eq!((clear.rect[2], clear.rect[3]), (96.0, 32.0));
    assert_eq!(clear.radius, 16.0);
    assert_eq!(clear.border_color, Some(tokens::NOTHING_HAIRLINE));
    assert!(has_text(&rt, "CLEAR ALL"));
    press(&mut rt, "notifications-clear");
    assert_eq!(rx.try_recv(), Ok(NotificationCommand::ClearAll));
    assert!(rx.try_recv().is_err());
    send_key(&mut rt, Key::Escape);
    assert_eq!(rt.state.flyout.kind(), None);

    // The clock opens the same combined panel (kind picks anchor/focus).
    let mut state = nothing_state(720.0, 540.0);
    state.centre_month = (2024, 6);
    let mut rt = runtime(state);
    rt.frame(0.0);
    press(&mut rt, "bar-clock-target");
    assert_eq!(rt.state.flyout.kind(), Some(FlyoutKind::Calendar));
    assert_eq!(rt.state.centre_month, (2026, 12));
    assert!(rt.find("centre-calendar").is_some());
    assert!(rt.find("centre-notifications").is_some());
    assert!(
        element(&rt, "centre-calendar-grid").focused,
        "the clock focuses the calendar grid"
    );
    assert_eq!(element(&rt, "island-panel-calendar").rect[2], 380.0);
}

#[test]
fn nothing_centre_many_empty_and_denied_states_are_honest_and_clear_is_gated() {
    // Tip: the many fixture clamps to the 478 room and scrolls.
    let mut state = nothing_state(720.0, 540.0);
    state.tray.notifications = BarTray::fixture_notifications_many();
    state.tray.notifications_tx = Some(mpsc::channel().0);
    let mut rt = runtime(state);
    rt.frame(0.0);
    press(&mut rt, "bar-notifications");
    let panel = element(&rt, "island-panel-notifications");
    assert_eq!(panel.rect[3], 478.0);
    assert!((panel_bottom(panel.rect) - 478.0).abs() <= 0.6);
    assert_eq!(element(&rt, "centre-body").rect[3], 478.0 - 32.0);
    assert!(rt.find("centre-scroll").is_some());

    // Empty: no Clear all footer, honest empty line.
    let mut state = nothing_state(720.0, 540.0);
    state.tray.notifications = BarTray::fixture_notifications_empty();
    state.tray.notifications_tx = Some(mpsc::channel().0);
    let mut rt = runtime(state);
    rt.frame(0.0);
    press(&mut rt, "bar-notifications");
    assert!(has_text(&rt, "No notifications"));
    assert!(rt.find("notifications-clear").is_none());
    assert_eq!(element(&rt, "island-panel-notifications").rect[3], 352.0);

    // Denied: reason row only; the sender cannot show Clear all.
    let mut state = nothing_state(720.0, 540.0);
    state.tray.notifications = BarTray::fixture_notifications_denied();
    state.tray.notifications_tx = Some(mpsc::channel().0);
    let mut rt = runtime(state);
    rt.frame(0.0);
    press(&mut rt, "bar-notifications");
    assert_eq!(
        rt.state.tray.notifications.access,
        NotificationAccess::Denied
    );
    assert!(rt.find("notifications-clear").is_none());
    assert!(
        has_text(
            &rt,
            "Windows denied notification access. Allow Openotch in Settings > Privacy & security > Notifications."
        ) || rt.elements().iter().any(|element| element
            .text
            .as_deref()
            .is_some_and(|text| text.contains("Windows denied notification access")))
    );

    // Allowed with items but no command: no Clear all.
    let mut state = nothing_state(720.0, 540.0);
    state.tray.notifications_tx = None;
    let mut rt = runtime(state);
    rt.frame(0.0);
    press(&mut rt, "bar-notifications");
    assert!(rt.find("notifications-clear").is_none());
    assert_eq!(element(&rt, "island-panel-notifications").rect[3], 424.0);
}

#[test]
fn nothing_overflow_uses_the_shared_panel_and_lists_the_hidden_apps() {
    let mut state = nothing_state(720.0, 540.0);
    state.apps = BarApps::fixture_overflow();
    let (_, hidden) = view::app_plan(&state);
    assert!(!hidden.is_empty());
    let mut rt = runtime(state);
    rt.frame(0.0);
    press(&mut rt, "bar-overflow");
    assert_eq!(rt.state.flyout.kind(), Some(FlyoutKind::Overflow));
    let panel = element(&rt, "island-panel-overflow");
    assert_eq!(panel.rect[2], 360.0);
    assert!((panel_bottom(panel.rect) - 478.0).abs() <= 0.6);
    assert!(
        rt.find("bar-overflow-panel").is_none(),
        "legacy flyout gone"
    );
    let more = text_element(&rt, "MORE APPS");
    let style = more.text_style.expect("overflow title style");
    assert_eq!((style.size, style.weight), (13.0, 600.0));
    for index in hidden {
        assert!(rt.find(&format!("overflow-app-{index}")).is_some());
    }
    press(&mut rt, "bar-overflow");
    assert_eq!(rt.state.flyout.kind(), None, "second press closes it");
}

#[test]
fn nothing_jump_menu_preview_and_context_menu_layers_anchor_to_the_capsule() {
    let mut state = nothing_state(720.0, 540.0);
    let bar = state.tokens().bar();
    let id = state.apps.snapshot.apps[0].id.clone();
    let x = app_plate_centre(&state, &bar, 0).expect("first app is visible");
    state.menu = Some(MenuState {
        x,
        y: 486.0,
        app: Some(id.clone()),
    });
    let (app_tx, app_rx) = mpsc::sync_channel(4);
    let mut rt = runtime(state);
    rt.frame(0.0);
    let menu = element(&rt, "app-menu");
    assert_eq!(menu.rect[2], 220.0);
    assert_eq!(menu.radius, 24.0);
    assert!((panel_bottom(menu.rect) - 478.0).abs() <= 0.6);
    assert!((menu.rect[0] + menu.rect[2] / 2.0 - x).abs() <= 0.6);
    for key in [
        "app-menu-header",
        "app-menu-jump-0",
        "app-menu-runas",
        "app-menu-location",
        "app-menu-pin-dock",
        "app-menu-pin-start",
        "app-menu-properties",
        "app-menu-fit",
        "app-menu-close",
        "app-menu-endtask",
    ] {
        assert!(rt.find(key).is_some(), "{key}");
    }
    press(&mut rt, "app-menu-pin-dock");
    assert!(rt.state.apps.is_pinned(&id));
    assert!(rt.state.menu.is_none());
    rt.frame(0.0);
    assert!(rt.find("app-menu").is_none());
    // A fresh open menu activates the exact window handle from its Windows row.
    let mut state = nothing_state(720.0, 540.0);
    let bar = state.tokens().bar();
    let id = state.apps.snapshot.apps[0].id.clone();
    state.menu = Some(MenuState {
        x: app_plate_centre(&state, &bar, 0).expect("first app is visible"),
        y: 486.0,
        app: Some(id),
    });
    state.apps_tx = Some(app_tx);
    let mut open_rt = runtime(state);
    open_rt.frame(0.0);
    press(&mut open_rt, "app-menu-jump-0");
    match app_rx.try_recv() {
        Ok(AppsCommand::Activate { hwnd, .. }) => assert_eq!(hwnd, 102),
        other => panic!("expected one activate, got {other:?}"),
    }

    // Right-clicking an app plate opens the jump menu, not the bar menu.
    let mut rt = runtime(nothing_state(720.0, 540.0));
    rt.frame(0.0);
    let notepad_key = format!("bar-app-{}", rt.state.apps.snapshot.apps[1].id);
    let (ax, ay) = rt.find(&notepad_key).expect("foreground app plate");
    rt.secondary_down(ax, ay);
    rt.secondary_up(ax, ay);
    rt.frame(0.0);
    assert!(rt.state.menu.as_ref().is_some_and(|menu| {
        menu.app
            .as_ref()
            .is_some_and(|app| app.as_str() == r"c:\windows\system32\notepad.exe")
    }));
    assert!(rt.find("app-menu").is_some());
    assert!(rt.find("bar-context-menu").is_none());

    // Right-clicking the capsule background still opens the bar context menu.
    let mut rt = runtime(nothing_state(720.0, 540.0));
    rt.frame(0.0);
    let capsule = element(&rt, "bar-body").rect;
    rt.secondary_down(capsule[0] + 20.0, capsule[1] + 2.0);
    rt.secondary_up(capsule[0] + 20.0, capsule[1] + 2.0);
    rt.frame(0.0);
    assert!(rt.find("bar-context-menu").is_some());
    assert!(rt.find("app-menu").is_none());

    // Preview: hovered app shows the shared card above its plate.
    let mut state = nothing_state(720.0, 540.0);
    state.hovered = Some(0);
    let mut rt = runtime(state);
    rt.frame(0.0);
    let preview = element(&rt, "island-preview");
    assert_eq!(preview.rect[2], 416.0);
    assert!((panel_bottom(preview.rect) - 478.0).abs() <= 0.6);
    assert!(
        rt.elements().iter().any(|element| {
            element.radius == tokens::NOTHING_RADIUS_PANEL
                && element.fill == tokens::NOTHING_BODY
                && element.border_color == Some(tokens::NOTHING_HAIRLINE)
                && element.rect[0] >= preview.rect[0] - 0.5
                && element.rect[1] >= preview.rect[1] - 0.5
        }),
        "the preview card paints the hairline Nothing surface"
    );
    let centre = preview.rect[0] + preview.rect[2] / 2.0;
    assert!((0.0..=720.0).contains(&centre));
}

#[test]
fn nothing_dotmatrix_fonts_only_render_short_uppercase_or_numerals() {
    let display = openotch_ui::fonts::DISPLAY_FAMILY;
    let mono = openotch_ui::fonts::MONO_FAMILY;
    let mut seen_display_text = false;
    let mut seen_month = false;
    let mut seen_mono_date = false;
    for (name, build) in super::nthing_app_spec().scenes {
        let mut state = BarState {
            bar_width: 720.0,
            bar_height: 540.0,
            ..BarState::default()
        };
        build(&mut state);
        let mut rt = App::new(super::nthing_app_spec())
            .init(move || state.clone())
            .headless_runtime((720.0, 540.0), Env::new(true, 1.0));
        rt.frame(0.0);
        for element in rt.elements() {
            let Some(text) = element.text.as_deref() else {
                continue;
            };
            let Some(style) = element.text_style.as_ref() else {
                continue;
            };
            if style.family.as_deref() == Some(mono) && text == "SUN, DEC 6" {
                seen_mono_date = true;
            }
            if text == "DECEMBER 2026" {
                assert_eq!(
                    style.family.as_deref(),
                    Some(openotch_ui::fonts::SANS_FAMILY),
                    "{name}: the calendar month uses the sans title face"
                );
                assert_eq!(
                    (style.size, style.weight),
                    (
                        tokens::NOTHING_SANS_TITLE.size,
                        tokens::NOTHING_SANS_TITLE.weight
                    ),
                    "{name}: the calendar month uses the 13/600 sans title role"
                );
                seen_month = true;
            }
            if style.family.as_deref() != Some(display) {
                continue;
            }
            seen_display_text = true;
            assert!(
                style.size >= 13.0,
                "{name}: display text {text:?} is {} pt",
                style.size
            );
            assert!(
                text.chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || " .,:-".contains(c)),
                "{name}: display text {text:?} breaks the uppercase/numerals rule"
            );
        }
    }
    assert!(seen_display_text, "the Nthing scenes paint dot-matrix text");
    assert!(
        seen_month,
        "the calendar month renders in the sans title face"
    );
    assert!(seen_mono_date, "the bar date renders in Geist Mono");
    assert_eq!(
        tokens::NOTHING_DATE_TEXT.family,
        tokens::NOTHING_LABEL_TEXT.family,
        "body dates stay on the same Geist Mono face as the labels"
    );
    assert_ne!(
        tokens::NOTHING_LABEL_TEXT.family,
        tokens::NOTHING_SANS_TITLE.family
    );
}

#[test]
fn shared_panel_bodies_have_no_theme_matches() {
    for (name, source) in [
        ("start/mod.rs", include_str!("start/mod.rs")),
        ("start/home.rs", include_str!("start/home.rs")),
        ("start/all.rs", include_str!("start/all.rs")),
        ("start/results.rs", include_str!("start/results.rs")),
        ("start/footer.rs", include_str!("start/footer.rs")),
        ("start/plan.rs", include_str!("start/plan.rs")),
        ("search.rs", include_str!("search.rs")),
        (
            "control_centre/mod.rs",
            include_str!("control_centre/mod.rs"),
        ),
        (
            "control_centre/tiles.rs",
            include_str!("control_centre/tiles.rs"),
        ),
        (
            "control_centre/media.rs",
            include_str!("control_centre/media.rs"),
        ),
        (
            "control_centre/sliders.rs",
            include_str!("control_centre/sliders.rs"),
        ),
        (
            "control_centre/features.rs",
            include_str!("control_centre/features.rs"),
        ),
        (
            "control_centre/footer.rs",
            include_str!("control_centre/footer.rs"),
        ),
        (
            "notification_centre/mod.rs",
            include_str!("notification_centre/mod.rs"),
        ),
        (
            "notification_centre/calendar.rs",
            include_str!("notification_centre/calendar.rs"),
        ),
        (
            "notification_centre/notifications.rs",
            include_str!("notification_centre/notifications.rs"),
        ),
        ("panels/mod.rs", include_str!("panels/mod.rs")),
        ("panels/host.rs", include_str!("panels/host.rs")),
        ("panels/shell.rs", include_str!("panels/shell.rs")),
        ("panels/overflow.rs", include_str!("panels/overflow.rs")),
        (
            "panels/popovers/menu.rs",
            include_str!("panels/popovers/menu.rs"),
        ),
        (
            "panels/popovers/preview.rs",
            include_str!("panels/popovers/preview.rs"),
        ),
        ("account_menu.rs", include_str!("account_menu.rs")),
        (
            "panels/popovers/account.rs",
            include_str!("panels/popovers/account.rs"),
        ),
        ("power_menu.rs", include_str!("power_menu.rs")),
        ("view/nothing/mod.rs", include_str!("view/nothing/mod.rs")),
        ("view/nothing/tray.rs", include_str!("view/nothing/tray.rs")),
        (
            "view/nothing/layers.rs",
            include_str!("view/nothing/layers.rs"),
        ),
    ] {
        assert!(
            !source.contains("Theme::"),
            "{name} must stay token-driven without Theme matches"
        );
    }
}

#[test]
fn nothing_rest_layer_has_no_unopened_panels() {
    let mut rt = runtime(nothing_state(720.0, 540.0));
    rt.frame(0.0);
    for key in [
        "island-panel-start",
        "island-panel-search",
        "island-panel-control",
        "island-panel-notifications",
        "island-panel-calendar",
        "island-panel-overflow",
        "island-power-menu",
        "app-menu",
        "island-preview",
    ] {
        assert!(rt.find(key).is_none(), "{key} stays closed at rest");
    }
    assert!(rt.state.flyout.anchor().is_none());
    let mut state = nothing_state(720.0, 540.0);
    state.settings_available = true;
    let (tx, _rx) = mpsc::channel();
    state.tray.power_tx = Some(tx);
    let mut rt = runtime(state);
    rt.frame(0.0);
    press(&mut rt, "bar-start");
    press(&mut rt, "start-power");
    assert!(matches!(rt.state.power_menu, PowerMenuState::Open { .. }));
    let capsule = element(&rt, "bar-body").rect;
    rt.pointer_down(capsule[0] + 20.0, capsule[1] + 2.0);
    rt.pointer_up(capsule[0] + 20.0, capsule[1] + 2.0);
    rt.frame(0.0);
    assert!(matches!(rt.state.power_menu, PowerMenuState::Closed));
    assert_eq!(
        rt.state.flyout.kind(),
        None,
        "a bar press closes the flyout"
    );

    let mut split = nothing_state(720.0, 540.0);
    split.layout = TaskbarLayout::Split;
    let mut rt = runtime(split);
    rt.frame(0.0);
    press(&mut rt, "bar-start");
    let panel = element(&rt, "island-panel-start");
    assert!(
        (panel.rect[0] + panel.rect[2] / 2.0 - 360.0).abs() <= 0.6,
        "the split Start panel still centres on the display: {:?}",
        panel.rect
    );
}

#[test]
fn nothing_search_entry_opens_hypersearch_instead_of_spotlight_when_selected() {
    use openotch_platform::search::SearchEngine;

    use crate::config::SearchAffordance;
    use crate::taskbar::ShellAction;

    let mut state = nothing_state(720.0, 540.0);
    let (overlay_tx, overlay_rx) = mpsc::channel();
    state.search_overlay_tx = Some(overlay_tx);
    state.search_engine = SearchEngine::HyperSearch;
    state.display = String::from(r"\\.\DISPLAY1");
    let mut rt = runtime(state);
    rt.frame(0.0);
    press(&mut rt, "bar-search");
    assert_eq!(
        overlay_rx.try_recv(),
        Ok(crate::search::SearchOverlayCommand::Open {
            display: String::from(r"\\.\DISPLAY1"),
            seed: String::new(),
        })
    );
    assert_eq!(rt.state.flyout.kind(), None, "no Spotlight panel opens");

    let mut field = nothing_state(720.0, 540.0);
    let (overlay_tx, overlay_rx) = mpsc::channel();
    field.search_overlay_tx = Some(overlay_tx);
    field.search_engine = SearchEngine::HyperSearch;
    field.search_affordance = SearchAffordance::Field;
    field.search_text = String::from("notepad");
    field.display = String::from(r"\\.\DISPLAY1");
    let mut rt = runtime(field);
    rt.frame(0.0);
    let label = element(&rt, "bar-search-field").label.unwrap_or_default();
    assert!(
        label.starts_with("Search HyperSearch:"),
        "the accessible label names the real target: {label}"
    );
    press(&mut rt, "bar-search-field");
    assert_eq!(
        overlay_rx.try_recv(),
        Ok(crate::search::SearchOverlayCommand::Open {
            display: String::from(r"\\.\DISPLAY1"),
            seed: String::from("notepad"),
        })
    );

    // Windows Search engine on either affordance emits ShellAction, never overlay.
    for affordance in [SearchAffordance::Icon, SearchAffordance::Field] {
        let mut win = nothing_state(720.0, 540.0);
        let (shell_tx, shell_rx) = mpsc::channel();
        let (overlay_tx, overlay_rx) = mpsc::channel();
        win.shell_tx = Some(shell_tx);
        win.search_overlay_tx = Some(overlay_tx);
        win.search_engine = SearchEngine::Windows;
        win.search_affordance = affordance;
        win.search_text = String::from("notepad");
        let mut rt = runtime(win);
        rt.frame(0.0);
        let key = if affordance == SearchAffordance::Field {
            "bar-search-field"
        } else {
            "bar-search"
        };
        press(&mut rt, key);
        let expected = if affordance == SearchAffordance::Field {
            ShellAction::SearchText(String::from("notepad"))
        } else {
            ShellAction::Search
        };
        assert_eq!(shell_rx.try_recv(), Ok(expected));
        assert!(overlay_rx.try_recv().is_err(), "never opens HyperSearch");
        assert_eq!(rt.state.flyout.kind(), None, "never opens Spotlight");
    }
}
