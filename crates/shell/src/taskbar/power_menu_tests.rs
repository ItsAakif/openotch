//! Shared power-menu state machine and view tests.

use std::sync::mpsc;

use openotch_platform::power::PowerAction;
use openotch_ui::rune::{ElementInfo, Env, Key, KeyEvent, Mods, Runtime};
use openotch_ui::theme::{PanelTokens, Theme};
use openotch_ui::tokens;

use super::flyout::{FlyoutKind, FlyoutState};
use super::model::{BarApps, BarTray};
use super::power_menu::{PowerMenuEvent, PowerMenuState, step};
use super::{BarState, State};

fn ios_state() -> BarState {
    BarState {
        theme: Theme::Ios,
        accent: tokens::ACCENT_CYAN,
        visibility: State::Shown,
        islands: true,
        apps: BarApps::fixture(),
        tray: BarTray::fixture(),
        edge_inset: tokens::BAR_ISLAND_MARGIN,
        bar_width: tokens::BAR_WIDTH * 2.0,
        taskbar_tray: true,
        ..BarState::default()
    }
}

fn open_power_menu(mut state: BarState) -> BarState {
    let frame = super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
    state.power_menu = PowerMenuState::Open {
        armed: None,
        focus: None,
    };
    state
}

fn runtime(state: BarState) -> Runtime<BarState> {
    let width = state.bar_width;
    let height = state.bar_height;
    let mut rt = Runtime::new(
        state,
        super::view::view,
        (width, height),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    rt
}

fn element(rt: &Runtime<BarState>, key: &str) -> ElementInfo {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing {key}"))
}

fn press(rt: &mut Runtime<BarState>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

fn has_text(rt: &Runtime<BarState>, label: &str) -> bool {
    rt.elements()
        .iter()
        .any(|element| element.text.as_deref() == Some(label))
}

fn focus_field(rt: &mut Runtime<BarState>) {
    rt.update(|_, tx| tx.focus_when_shown("start-search-field", false));
    rt.frame(0.0);
}

fn key(rt: &mut Runtime<BarState>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    rt.frame(0.0);
}

#[test]
fn step_arms_confirms_replaces_and_sends_immediately() {
    let open = PowerMenuState::Open {
        armed: None,
        focus: None,
    };
    let (armed, effects) = step(open, PowerMenuEvent::Press(PowerAction::Restart), true);
    assert_eq!(effects.send, None, "arming never sends");
    assert_eq!(
        armed,
        PowerMenuState::Open {
            armed: Some(PowerAction::Restart),
            focus: Some(PowerAction::Restart),
        }
    );
    let (closed, effects) = step(armed, PowerMenuEvent::Press(PowerAction::Restart), true);
    assert_eq!(effects.send, Some(PowerAction::Restart));
    assert_eq!(closed, PowerMenuState::Closed);

    let (armed, _) = step(open, PowerMenuEvent::Press(PowerAction::Restart), true);
    let (replaced, effects) = step(armed, PowerMenuEvent::Press(PowerAction::Shutdown), true);
    assert_eq!(effects.send, None, "another confirm row replaces the arm");
    assert_eq!(
        replaced,
        PowerMenuState::Open {
            armed: Some(PowerAction::Shutdown),
            focus: Some(PowerAction::Shutdown),
        }
    );
    let (closed, effects) = step(replaced, PowerMenuEvent::Press(PowerAction::Shutdown), true);
    assert_eq!(effects.send, Some(PowerAction::Shutdown));
    assert_eq!(closed, PowerMenuState::Closed);

    for action in [PowerAction::Lock, PowerAction::Sleep] {
        let (next, effects) = step(open, PowerMenuEvent::Press(action), true);
        assert_eq!(effects.send, Some(action), "{action:?} is immediate");
        assert_eq!(next, PowerMenuState::Closed);
    }
    for action in [
        PowerAction::Lock,
        PowerAction::Sleep,
        PowerAction::Restart,
        PowerAction::Shutdown,
    ] {
        let (next, effects) = step(open, PowerMenuEvent::Press(action), false);
        assert_eq!(effects.send, None, "a disabled menu never sends");
        assert_eq!(next, open);
    }
    for event in [
        PowerMenuEvent::Close,
        PowerMenuEvent::Escape,
        PowerMenuEvent::Toggle,
    ] {
        let armed = PowerMenuState::Open {
            armed: Some(PowerAction::Restart),
            focus: Some(PowerAction::Restart),
        };
        let (next, effects) = step(armed, event, true);
        assert_eq!(next, PowerMenuState::Closed, "{event:?} clears the arm");
        assert_eq!(effects.send, None);
    }
    let (focused, _) = step(open, PowerMenuEvent::MoveFocus(1), true);
    assert_eq!(
        focused,
        PowerMenuState::Open {
            armed: None,
            focus: Some(PowerAction::Lock),
        }
    );
    let (wrapped, _) = step(focused, PowerMenuEvent::MoveFocus(-1), true);
    assert_eq!(
        wrapped,
        PowerMenuState::Open {
            armed: None,
            focus: Some(PowerAction::Shutdown),
        }
    );
}

#[test]
fn power_menu_geometry_rows_and_two_click_confirm_use_one_send() {
    let mut state = ios_state();
    let (tx, rx) = mpsc::channel();
    state.tray.power_tx = Some(tx);
    let state = open_power_menu(state);
    let mut rt = runtime(state);
    let menu = element(&rt, "island-power-menu").rect;
    assert_eq!((menu[2], menu[3]), (220.0, 182.0));
    let lock = element(&rt, "power-lock").rect;
    let sleep = element(&rt, "power-sleep").rect;
    let restart = element(&rt, "power-restart").rect;
    let shutdown = element(&rt, "power-shutdown").rect;
    for row in [lock, sleep, restart, shutdown] {
        assert_eq!(row[3], 40.0);
    }
    assert!((sleep[1] - (lock[1] + 42.0)).abs() <= 0.5, "40 + 2 gap");
    assert!((restart[1] - (sleep[1] + 42.0)).abs() <= 0.5);
    assert!((shutdown[1] - (restart[1] + 42.0)).abs() <= 0.5);
    assert!(
        rt.elements()
            .iter()
            .all(|el| el.key.as_deref() != Some("power-reason"))
    );

    press(&mut rt, "power-restart");
    assert!(rx.try_recv().is_err(), "the first press only arms");
    assert_eq!(
        rt.state.power_menu,
        PowerMenuState::Open {
            armed: Some(PowerAction::Restart),
            focus: Some(PowerAction::Restart),
        }
    );
    assert!(has_text(&rt, "Press again to restart"));
    let underline = element(&rt, "power-armed-underline");
    assert_eq!(underline.fill, tokens::ACCENT_CYAN);
    press(&mut rt, "power-restart");
    assert_eq!(rx.try_recv(), Ok(PowerAction::Restart));
    assert!(rx.try_recv().is_err(), "confirming sends exactly once");
    assert_eq!(rt.state.power_menu, PowerMenuState::Closed);
    assert!(
        rt.elements()
            .iter()
            .all(|el| el.key.as_deref() != Some("island-power-menu") || el.exiting)
    );

    press(&mut rt, "start-power");
    assert!(matches!(rt.state.power_menu, PowerMenuState::Open { .. }));
    press(&mut rt, "power-restart");
    press(&mut rt, "power-shutdown");
    assert!(
        rx.try_recv().is_err(),
        "another confirm row only replaces the arm"
    );
    assert!(has_text(&rt, "Press again to shut down"));
    press(&mut rt, "power-shutdown");
    assert_eq!(rx.try_recv(), Ok(PowerAction::Shutdown));

    press(&mut rt, "start-power");
    press(&mut rt, "power-lock");
    assert_eq!(rx.try_recv(), Ok(PowerAction::Lock));
    assert_eq!(rt.state.power_menu, PowerMenuState::Closed);
}

#[test]
fn disabled_power_menu_is_honest_and_never_sends() {
    let mut state = ios_state();
    state.tray.power_error = Some(String::from("Could not restart this PC: denied"));
    let state = open_power_menu(state);
    let mut rt = runtime(state);
    let menu = element(&rt, "island-power-menu").rect;
    assert_eq!((menu[2], menu[3]), (220.0, 214.0), "182 + 32 reason row");
    let reason = element(&rt, "power-reason").rect;
    assert_eq!(reason[3], 32.0);
    for (key, label) in [
        ("power-lock", "Lock: unavailable"),
        ("power-sleep", "Sleep: unavailable"),
        ("power-restart", "Restart: unavailable"),
        ("power-shutdown", "Shut down: unavailable"),
    ] {
        let row = element(&rt, key);
        assert_eq!(row.label.as_deref(), Some(label));
        assert!(!row.focusable, "{label} never takes focus");
    }
    assert!(has_text(
        &rt,
        "Power actions are unavailable in this run: Could not restart this PC: denied"
    ));
    let restart = element(&rt, "power-restart").rect;
    let (x, y) = (restart[0] + restart[2] / 2.0, restart[1] + restart[3] / 2.0);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(matches!(rt.state.power_menu, PowerMenuState::Open { .. }));
    assert!(
        rt.state.notice.is_none(),
        "a disabled row raises no command"
    );
}

#[test]
fn keyboard_escape_and_closing_start_clear_the_power_menu() {
    let mut state = ios_state();
    let (tx, rx) = mpsc::channel();
    state.tray.power_tx = Some(tx);
    let state = open_power_menu(state);
    let mut rt = runtime(state);
    focus_field(&mut rt);
    key(&mut rt, Key::Down);
    assert_eq!(
        rt.state.power_menu,
        PowerMenuState::Open {
            armed: None,
            focus: Some(PowerAction::Lock),
        }
    );
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Enter);
    assert_eq!(rx.try_recv(), Ok(PowerAction::Sleep));
    assert_eq!(rt.state.power_menu, PowerMenuState::Closed);
    assert!(rt.state.flyout.is_open(), "Start stays open under the menu");

    press(&mut rt, "start-power");
    assert!(matches!(rt.state.power_menu, PowerMenuState::Open { .. }));
    key(&mut rt, Key::Escape);
    assert_eq!(rt.state.power_menu, PowerMenuState::Closed);
    assert!(rt.state.flyout.is_open());

    press(&mut rt, "start-power");
    let left = element(&rt, "island-left").rect;
    rt.pointer_down(left[0] + 4.0, left[1] + 4.0);
    rt.pointer_up(left[0] + 4.0, left[1] + 4.0);
    rt.frame(0.0);
    assert_eq!(rt.state.power_menu, PowerMenuState::Closed);
    assert!(!rt.state.flyout.is_open(), "a bar press closes Start too");

    let mut state = open_power_menu(ios_state());
    state.tray.power_error = None;
    let rt = runtime(state);
    let menu = element(&rt, "island-power-menu").rect;
    let start = rt
        .elements()
        .into_iter()
        .find(|el| el.key.as_deref() == Some("island-panel-start"))
        .expect("Start panel");
    let target_x = start.rect[0] + start.rect[2] - 12.0 - 14.0;
    let target_y = start.rect[1] + start.rect[3] - 12.0 - 48.0 + 24.0;
    assert!((menu[0] + menu[2] / 2.0 - target_x).abs() <= 1.0);
    assert!(menu[1] + menu[3] <= target_y + 0.5);
    assert!(menu[1] >= 0.0);
    assert!(menu[0] >= tokens::BAR_ISLAND_MARGIN);
}

#[test]
fn shared_power_menu_surface_follows_the_panel_rim_style() {
    let (tx, _rx) = mpsc::channel();
    let mut state = BarState {
        theme: Theme::Material,
        accent: tokens::MATERIAL_SECONDARY,
        visibility: State::Shown,
        islands: true,
        apps: BarApps::fixture(),
        tray: BarTray::fixture(),
        edge_inset: tokens::BAR_ISLAND_MARGIN,
        bar_width: tokens::BAR_WIDTH * 2.0,
        taskbar_tray: true,
        ..BarState::default()
    };
    state.tray.power_tx = Some(tx);
    let frame = super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
    state.power_menu = PowerMenuState::Open {
        armed: None,
        focus: None,
    };
    let rt = runtime(state);
    let menu = element(&rt, "island-power-menu");
    assert_eq!(menu.rect[2], 200.0);
    assert_eq!(menu.rect[3], 220.0);
    assert_eq!(menu.fill, tokens::MATERIAL_SURFACE_CONTAINER_LOW);
    assert_eq!(menu.radius, tokens::M3E_MENU_RADIUS);
    assert_eq!(menu.border_color, Some(tokens::M3E_PANEL_GLASS_RIM_TOP));
    let panel = PanelTokens::material();
    assert_eq!(panel.power_menu.width, 200.0);
}
