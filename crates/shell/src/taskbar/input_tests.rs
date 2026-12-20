//! Root key preview, focus callbacks and transient dismissal tests.

use std::sync::mpsc;

use openotch_platform::focus::{FocusCommand, OverlayFocusId};
use openotch_platform::power::PowerAction;
use openotch_ui::rune::{Env, Key, KeyEvent, Mods, Runtime, Tx};
use openotch_ui::theme::Theme;
use openotch_ui::tokens;

use super::flyout::{FlyoutKind, FlyoutState};
use super::geometry::Rect;
use super::model::{BarApps, BarTray, MenuState};
use super::power_menu::PowerMenuState;
use super::{BarState, DismissReason, StartFocus, StartPage, State};

const WIDTH: f32 = tokens::BAR_WIDTH * 2.0;
const HEIGHT: f32 = tokens::BAR_ISLAND_WINDOW_HEIGHT;

fn ios_state() -> BarState {
    let mut state = BarState {
        theme: Theme::Ios,
        accent: tokens::ACCENT_CYAN,
        visibility: State::Shown,
        islands: true,
        apps: BarApps::fixture(),
        tray: BarTray::fixture(),
        edge_inset: tokens::BAR_ISLAND_MARGIN,
        bar_width: WIDTH,
        bar_height: HEIGHT,
        taskbar_tray: true,
        ..BarState::default()
    };
    state.sync_start_pins(&BarApps::fixture_base_start_pins());
    state
}

fn key_event(key: Key) -> KeyEvent {
    KeyEvent {
        key,
        mods: Mods::default(),
    }
}

fn runtime_sized(state: BarState) -> Runtime<BarState> {
    let mut rt = Runtime::new(
        state,
        super::view::view,
        (WIDTH, HEIGHT),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    rt
}

fn open_start(mut state: BarState) -> BarState {
    let frame = super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
    state
}

fn focus_field(rt: &mut Runtime<BarState>) {
    rt.update(|_, tx| tx.focus_when_shown("start-search-field", false));
    rt.frame(0.0);
}

fn send_key(rt: &mut Runtime<BarState>, key: Key) {
    rt.key(key_event(key));
    rt.frame(0.0);
}

fn open_power() -> PowerMenuState {
    PowerMenuState::Open {
        armed: None,
        focus: None,
    }
}

#[test]
fn escape_layers_context_menu_then_power_menu_then_start_in_one_press() {
    let (focus_tx, focus_rx) = mpsc::channel::<FocusCommand>();
    let owner = OverlayFocusId(11);
    let mut state = open_start(ios_state());
    state.overlay_id = owner;
    state.focus_tx = Some(focus_tx);
    state.set_search_text("note");
    state.start_focus = Some(StartFocus::Hit(super::AppHit::Running(0)));
    state.power_menu = open_power();
    let mut tx = Tx::default();
    assert!(super::key_preview(
        &mut state,
        &key_event(Key::Escape),
        &mut tx
    ));
    assert_eq!(state.power_menu, PowerMenuState::Closed);
    assert!(state.flyout.is_open(), "the power menu closes first");
    assert_eq!(
        state.search_text, "note",
        "the query survives the inner layer"
    );
    assert!(
        focus_rx.try_recv().is_err(),
        "closing an inner layer never releases focus"
    );

    assert!(super::key_preview(
        &mut state,
        &key_event(Key::Escape),
        &mut tx
    ));
    assert!(!state.flyout.is_open(), "Start closes in one press");
    assert_eq!(state.search_text, "");
    assert_eq!(state.panel_search_edit.text, "");
    assert_eq!(state.start_focus, None);
    assert_eq!(
        focus_rx.try_recv(),
        Ok(FocusCommand::Release { owner }),
        "explicit Escape releases the lease once"
    );
    assert!(!super::key_preview(
        &mut state,
        &key_event(Key::Escape),
        &mut tx
    ));
    assert!(
        focus_rx.try_recv().is_err(),
        "a repeated Escape sends no second release"
    );

    let (focus_tx, focus_rx) = mpsc::channel::<FocusCommand>();
    let mut state = ios_state();
    state.overlay_id = owner;
    state.focus_tx = Some(focus_tx);
    state.menu = Some(MenuState {
        x: 10.0,
        y: 10.0,
        app: None,
    });
    state.flyout = FlyoutState::open(FlyoutKind::Start, Rect::new(0.0, 0.0, 10.0, 10.0));
    assert!(super::key_preview(
        &mut state,
        &key_event(Key::Escape),
        &mut tx
    ));
    assert!(state.menu.is_none(), "the context menu closes before Start");
    assert!(state.flyout.is_open());
    assert!(focus_rx.try_recv().is_err());
    assert!(super::key_preview(
        &mut state,
        &key_event(Key::Escape),
        &mut tx
    ));
    assert!(!state.flyout.is_open());
    assert_eq!(focus_rx.try_recv(), Ok(FocusCommand::Release { owner }));
}

#[test]
fn escape_closes_a_standalone_menu_and_releases_once() {
    let (focus_tx, focus_rx) = mpsc::channel::<FocusCommand>();
    let owner = OverlayFocusId(12);
    let mut state = ios_state();
    state.overlay_id = owner;
    state.focus_tx = Some(focus_tx);
    state.menu = Some(MenuState {
        x: 10.0,
        y: 10.0,
        app: Some(openotch_platform::taskbar::AppId::new("notepad")),
    });
    let mut tx = Tx::default();
    assert!(super::key_preview(
        &mut state,
        &key_event(Key::Escape),
        &mut tx
    ));
    assert!(state.menu.is_none());
    assert_eq!(focus_rx.try_recv(), Ok(FocusCommand::Release { owner }));
    assert!(!super::key_preview(
        &mut state,
        &key_event(Key::Escape),
        &mut tx
    ));
    assert!(focus_rx.try_recv().is_err());
}

fn state_with_confirm() -> BarState {
    use openotch_platform::search::{
        FIXTURE_NOW_UNIX_SECS as SEARCH_NOW, SearchActionKind, SearchScope, fixture_snapshot,
    };

    let mut state = open_start(ios_state());
    state.set_search_text("aurora");
    let snapshot = fixture_snapshot(SearchScope::Start, "aurora", SEARCH_NOW);
    state.search = crate::search::SearchUiState::fixture("aurora", snapshot);
    state.apply_search_event(crate::search::SearchUiEvent::SelectAction(
        SearchActionKind::Uninstall,
    ));
    assert!(state.search.confirm_uninstall.is_some());
    state
}

#[test]
fn confirm_dialog_consumes_every_root_preview_key() {
    let mut state = state_with_confirm();
    let mut tx = Tx::default();
    let query_before = state.search.query.clone();
    assert!(super::key_preview(
        &mut state,
        &key_event(Key::Text(String::from("x"))),
        &mut tx
    ));
    assert_eq!(state.search.query, query_before);
    assert!(state.search.confirm_uninstall.is_some());
    assert!(super::key_preview(
        &mut state,
        &key_event(Key::Left),
        &mut tx
    ));
    assert_eq!(
        state.search.confirm_uninstall.as_ref().map(|c| c.focus),
        Some(crate::search::ConfirmButton::No)
    );
    assert!(super::key_preview(
        &mut state,
        &key_event(Key::Right),
        &mut tx
    ));
    assert_eq!(
        state.search.confirm_uninstall.as_ref().map(|c| c.focus),
        Some(crate::search::ConfirmButton::Yes)
    );
    let shift_tab = KeyEvent {
        key: Key::Tab,
        mods: Mods {
            shift: true,
            ..Mods::default()
        },
    };
    assert!(super::key_preview(&mut state, &shift_tab, &mut tx));
    assert_eq!(
        state.search.confirm_uninstall.as_ref().map(|c| c.focus),
        Some(crate::search::ConfirmButton::No)
    );
    assert!(super::key_preview(
        &mut state,
        &key_event(Key::Down),
        &mut tx
    ));
    assert_eq!(
        state.search.confirm_uninstall.as_ref().map(|c| c.focus),
        Some(crate::search::ConfirmButton::No)
    );
    assert!(super::key_preview(
        &mut state,
        &key_event(Key::Enter),
        &mut tx
    ));
    assert!(
        state.search.confirm_uninstall.is_none(),
        "Enter on the default No cancels"
    );
    assert!(state.flyout.is_open(), "cancel keeps the surface open");
    assert!(state.search.snapshot.is_some());

    let mut state = state_with_confirm();
    let (action_tx, action_rx) = mpsc::sync_channel(2);
    state.search_action_tx = Some(action_tx);
    assert!(super::key_preview(
        &mut state,
        &key_event(Key::Tab),
        &mut tx
    ));
    assert_eq!(
        state.search.confirm_uninstall.as_ref().map(|c| c.focus),
        Some(crate::search::ConfirmButton::Yes)
    );
    assert!(super::key_preview(
        &mut state,
        &key_event(Key::Enter),
        &mut tx
    ));
    assert!(state.search.confirm_uninstall.is_none());
    assert!(
        state.search.pending_action.is_some(),
        "Enter on Yes sends the action"
    );
    match action_rx.try_recv() {
        Ok(openotch_platform::search::SearchActionCommand::Execute(request)) => {
            assert_eq!(
                request.action,
                openotch_platform::search::SearchAction::Uninstall
            );
        }
        other => panic!("expected one uninstall request, got {other:?}"),
    }

    let mut state = state_with_confirm();
    assert!(super::key_preview(
        &mut state,
        &key_event(Key::Escape),
        &mut tx
    ));
    assert!(state.search.confirm_uninstall.is_none());
    assert!(
        state.flyout.is_open(),
        "Escape cancels the popup only, leaving the surface open"
    );
}

#[test]
fn confirm_dialog_blocks_typing_and_cancels_on_escape_and_outside_click_in_runtime() {
    let mut rt = runtime_sized(state_with_confirm());
    let no = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("uninstall-confirm-no"))
        .expect("confirm No button");
    assert!(no.focused, "the default No owns Rune focus");
    let query_before = rt.state.search.query.clone();
    let text_before = rt.state.search_text.clone();
    send_key(&mut rt, Key::Text(String::from("z")));
    assert_eq!(rt.state.search.query, query_before);
    assert_eq!(rt.state.search_text, text_before);
    assert!(rt.state.search.confirm_uninstall.is_some());
    send_key(&mut rt, Key::Right);
    assert_eq!(
        rt.state.search.confirm_uninstall.as_ref().map(|c| c.focus),
        Some(crate::search::ConfirmButton::Yes)
    );
    send_key(&mut rt, Key::Escape);
    assert!(rt.state.search.confirm_uninstall.is_none());
    assert!(rt.state.flyout.is_open());

    let mut rt = runtime_sized(state_with_confirm());
    let (x, y) = rt.find("uninstall-confirm-no").expect("confirm No");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(rt.state.search.confirm_uninstall.is_none());
    assert!(rt.state.flyout.is_open());

    let mut rt = runtime_sized(state_with_confirm());
    let panel = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("island-panel-start"))
        .expect("Start panel shell");
    rt.pointer_down(panel.rect[0] + 6.0, panel.rect[1] + 6.0);
    rt.pointer_up(panel.rect[0] + 6.0, panel.rect[1] + 6.0);
    rt.frame(0.0);
    assert!(
        rt.state.search.confirm_uninstall.is_none(),
        "clicking outside the dialog inside the panel cancels it"
    );
    assert!(rt.state.flyout.is_open());
    assert_eq!(
        rt.state.search_text, rt.state.search.query,
        "the cancelling click never activates behind the dialog"
    );
}

#[test]
fn non_escape_keys_are_left_for_focused_fields_and_controls() {
    let mut state = open_start(ios_state());
    let mut tx = Tx::default();
    for key in [
        Key::Tab,
        Key::Enter,
        Key::Up,
        Key::Down,
        Key::Left,
        Key::Right,
        Key::Text(String::from("n")),
    ] {
        assert!(
            !super::key_preview(&mut state, &key_event(key.clone()), &mut tx),
            "{key:?} must not be intercepted by the root preview"
        );
    }
    assert!(state.flyout.is_open());
    assert_eq!(state.search_text, "");
}

#[test]
fn power_menu_navigation_lives_in_the_root_preview() {
    let (power_tx, power_rx) = mpsc::channel();
    let mut state = open_start(ios_state());
    state.tray.power_tx = Some(power_tx);
    state.power_menu = open_power();
    let mut tx = Tx::default();
    assert!(super::key_preview(
        &mut state,
        &key_event(Key::Down),
        &mut tx
    ));
    assert_eq!(
        state.power_menu,
        PowerMenuState::Open {
            armed: None,
            focus: Some(PowerAction::Lock),
        }
    );
    assert!(super::key_preview(
        &mut state,
        &key_event(Key::Down),
        &mut tx
    ));
    assert!(super::key_preview(
        &mut state,
        &key_event(Key::Enter),
        &mut tx
    ));
    assert_eq!(power_rx.try_recv(), Ok(PowerAction::Sleep));
    assert_eq!(state.power_menu, PowerMenuState::Closed);
    assert!(
        state.flyout.is_open(),
        "Start stays open under the closed menu"
    );
}

#[test]
fn escape_closes_start_and_quick_settings_in_runtime() {
    let mut state = open_start(ios_state());
    state.set_search_text("note");
    let mut rt = runtime_sized(state);
    focus_field(&mut rt);
    send_key(&mut rt, Key::Escape);
    assert!(
        !rt.state.flyout.is_open(),
        "Escape closes Start in one press"
    );
    assert_eq!(rt.state.search_text, "");
    assert_eq!(rt.state.panel_search_edit.text, "");

    let mut state = ios_state();
    let frame = super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, frame.right);
    let mut rt = runtime_sized(state);
    rt.update(|_, tx| tx.focus_when_shown("control-wifi", false));
    rt.frame(0.0);
    send_key(&mut rt, Key::Escape);
    assert!(!rt.state.flyout.is_open(), "Escape closes Quick Settings");
}

#[test]
fn escape_returns_from_the_wifi_page_to_root_then_closes_quick_settings() {
    let mut state = ios_state();
    let frame = super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, frame.right);
    state.quick_page = super::QuickPage::Wifi;
    state.wifi_focus = Some(super::WifiFocus::Rescan);
    let mut rt = runtime_sized(state);
    rt.update(|_, tx| tx.focus_when_shown("wifi-rescan", false));
    rt.frame(0.0);
    send_key(&mut rt, Key::Escape);
    assert_eq!(rt.state.quick_page, super::QuickPage::Root);
    assert_eq!(rt.state.wifi_focus, None);
    assert!(
        rt.state.flyout.is_open(),
        "the first Escape returns to the Quick Settings root"
    );
    rt.update(|_, tx| tx.focus_when_shown("control-wifi", false));
    rt.frame(0.0);
    send_key(&mut rt, Key::Escape);
    assert!(
        !rt.state.flyout.is_open(),
        "the second Escape closes Quick Settings"
    );
}

#[test]
fn escape_returns_from_the_bluetooth_page_to_root_then_closes_quick_settings() {
    let mut state = ios_state();
    let frame = super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, frame.right);
    state.quick_page = super::QuickPage::Bluetooth;
    state.bluetooth_focus = Some(super::BluetoothFocus::Refresh);
    let mut rt = runtime_sized(state);
    rt.update(|_, tx| tx.focus_when_shown("bluetooth-refresh", false));
    rt.frame(0.0);
    send_key(&mut rt, Key::Escape);
    assert_eq!(rt.state.quick_page, super::QuickPage::Root);
    assert_eq!(rt.state.bluetooth_focus, None);
    assert!(
        rt.state.flyout.is_open(),
        "the first Escape returns to the Quick Settings root"
    );
    rt.update(|_, tx| tx.focus_when_shown("control-bluetooth", false));
    rt.frame(0.0);
    send_key(&mut rt, Key::Escape);
    assert!(
        !rt.state.flyout.is_open(),
        "the second Escape closes Quick Settings"
    );
}

#[test]
fn every_root_theme_has_one_escape_preview_path() {
    for (theme, islands) in [
        (Theme::Ios, true),
        (Theme::Material, true),
        (Theme::Haze, true),
        (Theme::Nthing, false),
    ] {
        let mut state = ios_state();
        state.theme = theme;
        state.islands = islands;
        if theme == Theme::Haze {
            state.accent = tokens::HAZE_ACCENT;
        }
        if theme == Theme::Nthing {
            state.accent = tokens::NOTHING_ACCENT;
            state.edge_inset = tokens::BAR_THEME_BOTTOM_MARGIN;
            state.apps = BarApps::fixture();
            state.tray = BarTray::fixture();
        }
        state.flyout = FlyoutState::open(FlyoutKind::Start, Rect::new(0.0, 0.0, 10.0, 10.0));
        state.power_menu = open_power();
        let mut rt = runtime_sized(state);
        focus_field(&mut rt);
        send_key(&mut rt, Key::Escape);
        assert_eq!(rt.state.power_menu, PowerMenuState::Closed, "{theme:?}");
        assert!(
            rt.state.flyout.is_open(),
            "{theme:?}: a second root preview would also close Start"
        );
    }
}

#[test]
fn focus_loss_and_outside_click_dismiss_all_transients_without_release() {
    for reason in [DismissReason::FocusLost, DismissReason::OutsideClick] {
        let (focus_tx, focus_rx) = mpsc::channel::<FocusCommand>();
        let mut state = open_start(ios_state());
        state.overlay_id = OverlayFocusId(21);
        state.focus_tx = Some(focus_tx);
        state.menu = Some(MenuState {
            x: 4.0,
            y: 4.0,
            app: None,
        });
        state.power_menu = open_power();
        state.start_focus = Some(StartFocus::Footer(super::StartFooter::Power));
        state.start_page = StartPage::All;
        state.quick_page = super::QuickPage::Wifi;
        state.wifi_focus = Some(super::WifiFocus::Rescan);
        state.bluetooth_focus = Some(super::BluetoothFocus::Device(0));
        state.set_search_text("note");
        assert!(super::dismiss_transient(&mut state, reason));
        assert!(!state.flyout.is_open());
        assert!(state.menu.is_none());
        assert_eq!(state.power_menu, PowerMenuState::Closed);
        assert_eq!(state.start_focus, None);
        assert_eq!(state.start_page, StartPage::Home);
        assert_eq!(state.quick_page, super::QuickPage::Root);
        assert_eq!(state.wifi_focus, None);
        assert_eq!(state.bluetooth_focus, None);
        assert_eq!(state.search_text, "");
        assert_eq!(state.search_edit.text, "");
        assert_eq!(state.panel_search_edit.text, "");
        assert!(
            focus_rx.try_recv().is_err(),
            "{reason:?} never releases focus"
        );
        assert!(!super::dismiss_transient(&mut state, reason), "idempotent");
    }
}

#[test]
fn dismiss_action_releases_once_and_duplicate_calls_are_quiet() {
    let (focus_tx, focus_rx) = mpsc::channel::<FocusCommand>();
    let owner = OverlayFocusId(22);
    let mut state = open_start(ios_state());
    state.overlay_id = owner;
    state.focus_tx = Some(focus_tx);
    assert!(super::dismiss_transient(&mut state, DismissReason::Action));
    assert!(!state.flyout.is_open());
    assert_eq!(focus_rx.try_recv(), Ok(FocusCommand::Release { owner }));
    assert!(!super::dismiss_transient(&mut state, DismissReason::Action));
    assert!(focus_rx.try_recv().is_err());
}

#[test]
fn open_panel_arms_focus_and_escape_releases_it() {
    let (focus_tx, focus_rx) = mpsc::channel::<FocusCommand>();
    let owner = OverlayFocusId(23);
    let mut state = ios_state();
    state.overlay_id = owner;
    state.focus_tx = Some(focus_tx);
    super::panels::open_panel(
        &mut state,
        FlyoutKind::Start,
        Rect::new(0.0, 0.0, 10.0, 10.0),
    );
    assert_eq!(focus_rx.try_recv(), Ok(FocusCommand::Arm { owner }));
    assert_eq!(state.open_panel_focus_key(), Some("start-search-field"));
    let mut tx = Tx::default();
    assert!(super::key_preview(
        &mut state,
        &key_event(Key::Escape),
        &mut tx
    ));
    assert_eq!(focus_rx.try_recv(), Ok(FocusCommand::Release { owner }));
    assert_eq!(state.open_panel_focus_key(), None);
}

#[test]
fn overlay_focus_reports_focus_and_explicitly_focuses_the_open_field() {
    let (focus_tx, focus_rx) = mpsc::channel::<FocusCommand>();
    let owner = OverlayFocusId(24);
    let mut state = open_start(ios_state());
    state.overlay_id = owner;
    state.focus_tx = Some(focus_tx);
    assert_eq!(state.open_panel_focus_key(), Some("start-search-field"));
    let mut rt = runtime_sized(state);
    rt.update(|_, tx| tx.focus_when_shown("start-power", false));
    rt.frame(0.0);
    assert!(
        rt.elements()
            .iter()
            .any(|element| element.key.as_deref() == Some("start-power") && element.focused),
        "the test starts with focus outside the field"
    );
    rt.update(|state, tx| super::overlay_focus(state, true, tx));
    rt.frame(0.0);
    assert_eq!(
        focus_rx.try_recv(),
        Ok(FocusCommand::OverlayFocused { owner })
    );
    assert!(
        rt.elements()
            .iter()
            .any(|element| element.key.as_deref() == Some("start-search-field") && element.focused),
        "focus gain explicitly focuses the open panel's text field"
    );

    rt.update(|state, tx| super::overlay_focus(state, false, tx));
    rt.frame(0.0);
    assert_eq!(
        focus_rx.try_recv(),
        Ok(FocusCommand::OverlayBlurred { owner })
    );
    assert!(!rt.state.flyout.is_open(), "focus loss dismisses Start");
    assert!(
        focus_rx.try_recv().is_err(),
        "focus loss never sends Release"
    );
}

#[test]
fn overlay_focus_without_a_panel_only_reports_focus_state() {
    let (focus_tx, focus_rx) = mpsc::channel::<FocusCommand>();
    let owner = OverlayFocusId(25);
    let mut state = ios_state();
    state.overlay_id = owner;
    state.focus_tx = Some(focus_tx);
    assert_eq!(state.open_panel_focus_key(), None);
    let mut tx = Tx::default();
    super::overlay_focus(&mut state, true, &mut tx);
    assert_eq!(
        focus_rx.try_recv(),
        Ok(FocusCommand::OverlayFocused { owner })
    );
    super::overlay_focus(&mut state, false, &mut tx);
    assert_eq!(
        focus_rx.try_recv(),
        Ok(FocusCommand::OverlayBlurred { owner })
    );
    assert!(focus_rx.try_recv().is_err());
}

#[test]
fn spotlight_panel_requests_its_own_field_key() {
    let mut state = ios_state();
    state.flyout = FlyoutState::open(FlyoutKind::Spotlight, Rect::new(0.0, 0.0, 10.0, 10.0));
    assert_eq!(state.open_panel_focus_key(), Some("search-field"));
    let mut state = ios_state();
    state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, Rect::new(0.0, 0.0, 10.0, 10.0));
    assert_eq!(state.open_panel_focus_key(), None);
}
