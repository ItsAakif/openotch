//! Account menu state machine, keyboard, pointer and action tests.

use std::sync::mpsc;

use openotch_platform::power::PowerAction;
use openotch_ui::rune::{ElementInfo, Env, Key, KeyEvent, Mods, Runtime};
use openotch_ui::theme::Theme;
use openotch_ui::tokens;

use super::account_menu::{
    ACCOUNT_ACTIONS, AccountAction, AccountMenuEvent, AccountMenuState, step,
};
use super::flyout::{FlyoutKind, FlyoutState};
use super::model::{BarApps, BarCatalog, BarRecent, BarTray};
use super::power_menu::PowerMenuState;
use super::{BarState, DismissReason, ShellAction, StartFocus, StartFooter, State};

const TEST_WIDTH: f32 = tokens::BAR_WIDTH * 2.0;

fn ios_state() -> BarState {
    BarState {
        theme: Theme::Ios,
        accent: tokens::ACCENT_CYAN,
        visibility: State::Shown,
        islands: true,
        apps: BarApps::fixture(),
        tray: BarTray::fixture(),
        edge_inset: tokens::BAR_ISLAND_MARGIN,
        bar_width: TEST_WIDTH,
        taskbar_tray: true,
        ..BarState::default()
    }
}

fn open_start(mut state: BarState) -> BarState {
    let frame = super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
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

fn key(rt: &mut Runtime<BarState>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    rt.frame(0.0);
}

fn focus_field(rt: &mut Runtime<BarState>) {
    rt.update(|_, tx| tx.focus_when_shown("start-search-field", false));
    rt.frame(0.0);
}

fn has_text(rt: &Runtime<BarState>, label: &str) -> bool {
    rt.elements()
        .iter()
        .any(|element| element.text.as_deref() == Some(label))
}

fn reopen_start(rt: &mut Runtime<BarState>) {
    rt.update(|s, _| {
        let frame = super::islands::frame(s);
        s.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
    });
    rt.frame(0.0);
}

#[test]
fn account_actions_are_the_three_owner_rows_without_sign_out() {
    assert_eq!(
        ACCOUNT_ACTIONS,
        [
            AccountAction::ChangeAccountSettings,
            AccountAction::PersonalFolder,
            AccountAction::Lock,
        ]
    );
    assert_eq!(
        AccountAction::ChangeAccountSettings.label(),
        "Change account settings"
    );
    assert_eq!(AccountAction::PersonalFolder.label(), "Personal folder");
    assert_eq!(AccountAction::Lock.label(), "Lock");
    for action in ACCOUNT_ACTIONS {
        assert_ne!(action.label().to_ascii_lowercase(), "sign out");
    }
}

#[test]
fn step_opens_moves_presses_and_closes_purely() {
    let open = AccountMenuState::Open { focus: None };
    let (next, effects) = step(AccountMenuState::Closed, AccountMenuEvent::Open);
    assert_eq!(next, open);
    assert!(effects.changed && effects.consumed && effects.action.is_none());

    let (focused, effects) = step(open, AccountMenuEvent::MoveFocus(1));
    assert_eq!(
        focused,
        AccountMenuState::Open {
            focus: Some(AccountAction::ChangeAccountSettings),
        }
    );
    assert!(effects.changed && effects.consumed);
    let (down, _) = step(focused, AccountMenuEvent::MoveFocus(1));
    assert_eq!(
        down,
        AccountMenuState::Open {
            focus: Some(AccountAction::PersonalFolder),
        }
    );
    let (wrapped, _) = step(down, AccountMenuEvent::MoveFocus(-3));
    assert_eq!(
        wrapped,
        AccountMenuState::Open {
            focus: Some(AccountAction::PersonalFolder),
        }
    );

    for action in ACCOUNT_ACTIONS {
        let (closed, effects) = step(
            AccountMenuState::Open {
                focus: Some(action),
            },
            AccountMenuEvent::Press(action),
        );
        assert_eq!(closed, AccountMenuState::Closed);
        assert_eq!(effects.action, Some(action));
        assert!(effects.changed && effects.consumed);
    }
    for event in [
        AccountMenuEvent::Close,
        AccountMenuEvent::Escape,
        AccountMenuEvent::Toggle,
    ] {
        let (closed, effects) = step(
            AccountMenuState::Open {
                focus: Some(AccountAction::Lock),
            },
            event,
        );
        assert_eq!(closed, AccountMenuState::Closed, "{event:?}");
        assert!(effects.changed && effects.consumed && effects.action.is_none());
    }
    let (still_closed, effects) = step(AccountMenuState::Closed, AccountMenuEvent::Escape);
    assert_eq!(still_closed, AccountMenuState::Closed);
    assert!(!effects.changed && !effects.consumed);
    let (ignored, effects) = step(
        AccountMenuState::Closed,
        AccountMenuEvent::Press(AccountAction::Lock),
    );
    assert_eq!(ignored, AccountMenuState::Closed);
    assert_eq!(effects.action, None);
    assert!(!effects.changed);
}

#[test]
fn avatar_is_a_real_target_and_opens_the_account_menu_above_start() {
    let state = open_start(ios_state());
    let mut rt = runtime(state);
    let avatar = element(&rt, "start-avatar");
    assert_eq!(avatar.label.as_deref(), Some("Account: Openotch"));
    assert_eq!(avatar.help.as_deref(), Some("Account menu"));
    assert_eq!(avatar.role, "button");
    assert!(avatar.focusable);
    assert_eq!((avatar.rect[2], avatar.rect[3]), (28.0, 28.0));
    assert!(
        !rt.state.settings_available,
        "the scene starts without an opener"
    );
    let gear = element(&rt, "start-gear");
    assert_eq!(gear.label.as_deref(), Some("Settings"));
    assert_eq!(gear.help.as_deref(), Some("Open Windows Settings"));
    assert!(gear.focusable, "the Windows Settings gear is always active");

    press(&mut rt, "start-avatar");
    assert!(matches!(
        rt.state.account_menu,
        AccountMenuState::Open { .. }
    ));
    assert!(
        rt.state.flyout.is_open(),
        "the account menu leaves Start open"
    );
    assert_eq!(rt.state.power_menu, PowerMenuState::Closed);
    let menu = element(&rt, "island-account-menu");
    assert_eq!(menu.role, "menu");
    assert_eq!(menu.label.as_deref(), Some("Account menu"));
    assert_eq!((menu.rect[2], menu.rect[3]), (260.0, 166.0));
    assert!(has_text(&rt, "Account: Openotch"));
    for (key, label) in [
        ("account-settings", "Change account settings"),
        ("account-folder", "Personal folder"),
        ("account-lock", "Lock"),
    ] {
        let row = element(&rt, key);
        assert_eq!(row.role, "button");
        assert_eq!(row.label.as_deref(), Some(label));
        assert_eq!(row.help.as_deref(), Some(label));
        assert!(row.focusable, "{label} is focusable");
        assert_eq!(row.rect[3], 40.0);
    }
    let start = element(&rt, "island-panel-start").rect;
    let avatar_rect = element(&rt, "start-avatar").rect;
    assert!(menu.rect[1] + menu.rect[3] <= avatar_rect[1] + 0.5);
    assert!(menu.rect[0] >= start[0] - tokens::BAR_ISLAND_MARGIN);
    assert!(!has_text(&rt, "Sign out"));
}

#[test]
fn keyboard_reaches_avatar_and_navigates_runs_and_dismisses_the_menu() {
    let mut state = open_start(ios_state());
    let (shell_tx, shell_rx) = mpsc::channel();
    let (power_tx, power_rx) = mpsc::channel();
    state.shell_tx = Some(shell_tx);
    state.tray.power_tx = Some(power_tx);
    state.catalog = BarCatalog::fixture();
    state.recent = BarRecent::fixture();
    state.settings_available = true;
    state.start_focus = None;
    let mut rt = runtime(state);
    focus_field(&mut rt);
    key(&mut rt, Key::Up);
    assert_eq!(
        rt.state.start_focus,
        Some(StartFocus::Footer(StartFooter::Power)),
        "Up from the field reaches the last footer target"
    );
    key(&mut rt, Key::Left);
    assert_eq!(
        rt.state.start_focus,
        Some(StartFocus::Footer(StartFooter::Gear))
    );
    key(&mut rt, Key::Left);
    assert_eq!(
        rt.state.start_focus,
        Some(StartFocus::Footer(StartFooter::User)),
        "Left reaches the footer avatar"
    );
    key(&mut rt, Key::Right);
    assert_eq!(
        rt.state.start_focus,
        Some(StartFocus::Footer(StartFooter::Gear))
    );
    key(&mut rt, Key::Right);
    assert_eq!(
        rt.state.start_focus,
        Some(StartFocus::Footer(StartFooter::Power))
    );
    key(&mut rt, Key::Left);
    key(&mut rt, Key::Left);
    assert_eq!(
        rt.state.start_focus,
        Some(StartFocus::Footer(StartFooter::User))
    );
    key(&mut rt, Key::Enter);
    assert!(matches!(
        rt.state.account_menu,
        AccountMenuState::Open { .. }
    ));
    assert!(rt.state.flyout.is_open());

    key(&mut rt, Key::Down);
    assert_eq!(
        rt.state.account_menu,
        AccountMenuState::Open {
            focus: Some(AccountAction::ChangeAccountSettings),
        }
    );
    key(&mut rt, Key::Enter);
    assert_eq!(shell_rx.try_recv(), Ok(ShellAction::AccountSettings));
    assert!(shell_rx.try_recv().is_err());
    assert!(rt.state.account_menu == AccountMenuState::Closed);
    assert!(
        !rt.state.flyout.is_open(),
        "the settings handoff closes Start"
    );

    reopen_start(&mut rt);
    press(&mut rt, "start-avatar");
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Down);
    key(&mut rt, Key::Text(String::from(" ")));
    assert_eq!(shell_rx.try_recv(), Ok(ShellAction::PersonalFolder));
    assert!(shell_rx.try_recv().is_err());
    assert!(rt.state.account_menu == AccountMenuState::Closed);

    reopen_start(&mut rt);
    press(&mut rt, "start-avatar");
    key(&mut rt, Key::Up);
    assert_eq!(
        rt.state.account_menu,
        AccountMenuState::Open {
            focus: Some(AccountAction::Lock),
        }
    );
    key(&mut rt, Key::Enter);
    assert_eq!(power_rx.try_recv(), Ok(PowerAction::Lock));
    assert!(power_rx.try_recv().is_err(), "Lock sends exactly once");
    assert!(rt.state.account_menu == AccountMenuState::Closed);

    press(&mut rt, "start-avatar");
    key(&mut rt, Key::Escape);
    assert_eq!(rt.state.account_menu, AccountMenuState::Closed);
    assert!(
        rt.state.flyout.is_open(),
        "first Escape closes only the menu"
    );
    key(&mut rt, Key::Escape);
    assert!(!rt.state.flyout.is_open(), "second Escape closes Start");
}

#[test]
fn pointer_rows_dispatch_fake_shell_and_power_channels_only() {
    let mut state = open_start(ios_state());
    let (shell_tx, shell_rx) = mpsc::channel();
    let (power_tx, power_rx) = mpsc::channel();
    state.shell_tx = Some(shell_tx);
    state.tray.power_tx = Some(power_tx);
    let mut rt = runtime(state);
    press(&mut rt, "start-avatar");
    press(&mut rt, "account-settings");
    assert_eq!(shell_rx.try_recv(), Ok(ShellAction::AccountSettings));
    assert!(rt.state.account_menu == AccountMenuState::Closed);
    assert!(!rt.state.flyout.is_open());

    reopen_start(&mut rt);
    press(&mut rt, "start-avatar");
    press(&mut rt, "account-folder");
    assert_eq!(shell_rx.try_recv(), Ok(ShellAction::PersonalFolder));
    assert!(shell_rx.try_recv().is_err());
    assert!(!rt.state.flyout.is_open());

    reopen_start(&mut rt);
    press(&mut rt, "start-avatar");
    press(&mut rt, "account-lock");
    assert_eq!(power_rx.try_recv(), Ok(PowerAction::Lock));
    assert!(
        power_rx.try_recv().is_err(),
        "no other power action is sent"
    );
    assert!(rt.state.account_menu == AccountMenuState::Closed);
    assert!(
        rt.state.flyout.is_open(),
        "Lock mirrors the power menu and leaves Start open"
    );
}

#[test]
fn account_menu_opens_without_a_settings_opener_and_rows_report_unavailable() {
    let state = open_start(ios_state());
    assert!(!state.settings_available);
    assert!(state.shell_tx.is_none());
    assert!(!state.tray.power_available());
    let mut rt = runtime(state);
    press(&mut rt, "start-avatar");
    assert!(matches!(
        rt.state.account_menu,
        AccountMenuState::Open { .. }
    ));
    press(&mut rt, "account-settings");
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("The native shell action is unavailable in this run")
    );
    reopen_start(&mut rt);
    press(&mut rt, "start-avatar");
    press(&mut rt, "account-lock");
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("Power actions are unavailable in this run")
    );
}

#[test]
fn account_and_power_menus_are_mutually_exclusive_and_power_arming_stays() {
    let mut state = open_start(ios_state());
    let (power_tx, power_rx) = mpsc::channel();
    state.tray.power_tx = Some(power_tx);
    let mut rt = runtime(state);
    press(&mut rt, "start-avatar");
    assert!(matches!(
        rt.state.account_menu,
        AccountMenuState::Open { .. }
    ));
    press(&mut rt, "start-power");
    assert!(rt.state.account_menu == AccountMenuState::Closed);
    assert!(matches!(rt.state.power_menu, PowerMenuState::Open { .. }));
    press(&mut rt, "power-restart");
    assert!(power_rx.try_recv().is_err(), "the first press only arms");
    assert!(matches!(rt.state.power_menu, PowerMenuState::Open { .. }));
    press(&mut rt, "power-restart");
    assert_eq!(power_rx.try_recv(), Ok(PowerAction::Restart));
    assert!(rt.state.power_menu == PowerMenuState::Closed);

    press(&mut rt, "start-power");
    press(&mut rt, "start-avatar");
    assert!(matches!(
        rt.state.account_menu,
        AccountMenuState::Open { .. }
    ));
    assert!(rt.state.power_menu == PowerMenuState::Closed);
    assert!(rt.state.flyout.is_open());
}

#[test]
fn dismissal_closes_the_account_menu_and_never_releases_focus_for_focus_loss() {
    for reason in [DismissReason::FocusLost, DismissReason::OutsideClick] {
        let mut state = open_start(ios_state());
        state.account_menu = AccountMenuState::Open {
            focus: Some(AccountAction::PersonalFolder),
        };
        state.start_focus = Some(StartFocus::Footer(StartFooter::User));
        assert!(super::dismiss_transient(&mut state, reason));
        assert_eq!(state.account_menu, AccountMenuState::Closed);
        assert!(!state.flyout.is_open());
        assert!(!super::dismiss_transient(&mut state, reason), "idempotent");
    }
}

#[test]
fn all_four_theme_account_scenes_render_the_menu_with_an_active_settings_gear() {
    for (name, spec, theme) in [
        (
            "taskbar-islands-start-account",
            super::island_app_spec(),
            Theme::Ios,
        ),
        (
            "taskbar-material-islands-start-account",
            super::island_app_spec(),
            Theme::Material,
        ),
        (
            "taskbar-haze-islands-start-account",
            super::island_app_spec(),
            Theme::Haze,
        ),
        (
            "taskbar-nothing-start-account",
            super::nthing_app_spec(),
            Theme::Nthing,
        ),
    ] {
        let (_, build) = spec
            .scenes
            .iter()
            .find(|(candidate, _)| *candidate == name)
            .unwrap_or_else(|| panic!("missing scene {name}"));
        let mut state = BarState::default();
        build(&mut state);
        assert_eq!(state.theme, theme, "{name}");
        assert!(matches!(state.account_menu, AccountMenuState::Open { .. }));
        assert!(!state.settings_available, "{name}");
        assert!(state.shell_tx.is_none(), "{name}");
        assert!(state.tray.power_tx.is_none(), "{name}");
        let width = state.bar_width;
        let height = state.bar_height;
        let mut rt = Runtime::new(
            state,
            super::view::view,
            (width, height),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        let menu = element(&rt, "island-account-menu");
        assert_eq!(menu.role, "menu", "{name}");
        assert_eq!(menu.label.as_deref(), Some("Account menu"), "{name}");
        assert!(has_text(&rt, "Account: Openotch"), "{name}");
        let gear = element(&rt, "start-gear");
        assert_eq!(gear.label.as_deref(), Some("Settings"), "{name}");
        assert!(gear.focusable, "{name}");
        for key in ["account-settings", "account-folder", "account-lock"] {
            assert!(element(&rt, key).focusable, "{name}: {key}");
        }
    }
}

#[test]
fn material_and_nothing_account_menu_geometry_uses_their_tokens() {
    let mut material = BarState {
        theme: Theme::Material,
        accent: tokens::MATERIAL_SECONDARY,
        visibility: State::Shown,
        islands: true,
        apps: BarApps::fixture(),
        tray: BarTray::fixture(),
        edge_inset: tokens::BAR_ISLAND_MARGIN,
        bar_width: TEST_WIDTH,
        bar_height: tokens::BAR_ISLAND_WINDOW_HEIGHT,
        taskbar_tray: true,
        ..BarState::default()
    };
    material = open_start(material);
    material.account_menu = AccountMenuState::Open {
        focus: Some(AccountAction::ChangeAccountSettings),
    };
    let rt = runtime(material);
    let menu = element(&rt, "island-account-menu");
    assert_eq!((menu.rect[2], menu.rect[3]), (280.0, 192.0));
    assert_eq!(menu.fill, tokens::MATERIAL_MENU_SURFACE);
    assert_eq!(menu.radius, tokens::M3E_MENU_RADIUS);
    assert_eq!(element(&rt, "account-settings").rect[3], 48.0);
    assert_eq!(
        element(&rt, "account-settings").border_color,
        Some(tokens::MATERIAL_PRIMARY)
    );

    let mut nothing = BarState {
        theme: Theme::Nthing,
        accent: tokens::NOTHING_ACCENT,
        visibility: State::Shown,
        islands: false,
        apps: BarApps::fixture(),
        tray: BarTray::fixture(),
        edge_inset: tokens::BAR_THEME_BOTTOM_MARGIN,
        bar_width: 720.0,
        bar_height: tokens::BAR_ISLAND_WINDOW_HEIGHT,
        taskbar_tray: true,
        ..BarState::default()
    };
    let bar = nothing.tokens().bar();
    let layout = super::view::nothing::anchors(&nothing, &bar);
    nothing.flyout = FlyoutState::open(
        FlyoutKind::Start,
        super::geometry::Rect::new(
            layout.start.x,
            layout.capsule.y,
            layout.start.width,
            layout.start.height,
        ),
    );
    nothing.account_menu = AccountMenuState::Open {
        focus: Some(AccountAction::ChangeAccountSettings),
    };
    let rt = runtime(nothing);
    let menu = element(&rt, "island-account-menu");
    assert_eq!((menu.rect[2], menu.rect[3]), (260.0, 160.0));
    assert_eq!(menu.fill, tokens::NOTHING_BODY);
    assert_eq!(menu.radius, tokens::NOTHING_PANEL_RADIUS);
    assert_eq!(element(&rt, "account-settings").rect[3], 40.0);
}
