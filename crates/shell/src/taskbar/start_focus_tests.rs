//! iOS Start keyboard focus, footer and scroll-into-view tests.

use std::sync::mpsc;

use openotch_platform::focus::{FocusCommand, OverlayFocusId};
use openotch_platform::search::{
    FIXTURE_NOW_UNIX_SECS as SEARCH_NOW, SearchActionCommand, SearchCommand, SearchScope,
    fixture_snapshot,
};
use openotch_platform::taskbar::AppsCommand;
use openotch_ui::rune::{ElementInfo, Env, Key, KeyEvent, Mods, Runtime};
use openotch_ui::theme::Theme;
use openotch_ui::tokens;

use super::flyout::{FlyoutKind, FlyoutState};
use super::model::{BarApps, BarCatalog, BarRecent, BarTray};
use super::power_menu::PowerMenuState;
use super::{BarState, ShellAction, StartFocus, StartFooter, StartPage, State};

const TEST_WIDTH: f32 = tokens::BAR_WIDTH * 2.0;

fn seed_search(state: &mut BarState, query: &str) {
    let snapshot = fixture_snapshot(SearchScope::Start, query, SEARCH_NOW);
    state.set_search_text(query);
    state.search = crate::search::SearchUiState::fixture(query, snapshot);
}

fn ios_state() -> BarState {
    let mut state = BarState {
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
    };
    state.sync_start_pins(&BarApps::fixture_base_start_pins());
    state
}

fn runtime_sized(state: BarState, width: f32, height: f32) -> Runtime<BarState> {
    let mut rt = Runtime::new(
        state,
        super::view::view,
        (width, height),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    rt
}

fn open_start(mut state: BarState, bar_height: f32) -> BarState {
    state.bar_height = bar_height;
    let frame = super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
    state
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

fn text_style(rt: &Runtime<BarState>, label: &str) -> (f32, f32) {
    let element = rt
        .elements()
        .into_iter()
        .find(|element| element.text.as_deref() == Some(label))
        .unwrap_or_else(|| panic!("missing text {label:?}"));
    let style = element
        .text_style
        .unwrap_or_else(|| panic!("{label:?} has no style"));
    (style.size, style.weight)
}

fn has_text(rt: &Runtime<BarState>, label: &str) -> bool {
    rt.elements()
        .iter()
        .any(|element| element.text.as_deref() == Some(label))
}

#[test]
fn keyboard_focus_steps_the_grid_and_lists_and_activates() {
    let mut state = ios_state();
    state.apps = BarApps::fixture_pinned_many();
    state.catalog = BarCatalog::fixture();
    state.recent = BarRecent::fixture();
    state.sync_start_pins(&BarApps::fixture_start_pins());
    state.start_focus = Some(StartFocus::Pinned(0));
    let state = open_start(state, 720.0);
    let mut rt = runtime_sized(state, TEST_WIDTH, 720.0);
    focus_field(&mut rt);
    key(&mut rt, Key::Down);
    assert_eq!(rt.state.start_focus, Some(StartFocus::Pinned(6)));
    key(&mut rt, Key::Down);
    assert_eq!(rt.state.start_focus, Some(StartFocus::Pinned(12)));
    key(&mut rt, Key::Up);
    assert_eq!(rt.state.start_focus, Some(StartFocus::Pinned(6)));
    key(&mut rt, Key::Left);
    assert_eq!(rt.state.start_focus, Some(StartFocus::Pinned(5)));
    key(&mut rt, Key::Right);
    assert_eq!(rt.state.start_focus, Some(StartFocus::Pinned(6)));

    let mut state = ios_state();
    let (tx, rx) = mpsc::sync_channel(4);
    state.apps_tx = Some(tx);
    state.start_focus = Some(StartFocus::Pinned(1));
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let mut rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    focus_field(&mut rt);
    key(&mut rt, Key::Enter);
    match rx.try_recv() {
        Ok(AppsCommand::Activate { hwnd, .. }) => assert_eq!(
            hwnd, 105,
            "Pinned(1) activates the second resolved pin (Media Player)"
        ),
        other => panic!("expected the pinned app to launch, got {other:?}"),
    }
    assert!(rx.try_recv().is_err());

    let mut state = ios_state();
    state.catalog = BarCatalog::fixture();
    let (tx, rx) = mpsc::sync_channel(2);
    state.search_action_tx = Some(tx);
    seed_search(&mut state, "note");
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let mut rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    focus_field(&mut rt);
    assert!(rt.state.search.selected.is_some());
    key(&mut rt, Key::Enter);
    match rx.try_recv() {
        Ok(SearchActionCommand::Execute(request)) => {
            assert_eq!(
                request.action,
                openotch_platform::search::SearchAction::Open
            );
        }
        other => panic!("expected one Open action, got {other:?}"),
    }
    assert!(rx.try_recv().is_err());
    assert!(!rt.state.flyout.is_open());
}

#[test]
fn keyboard_focus_footer_gear_and_power_and_escape_priority() {
    let mut state = ios_state();
    let (tx, rx) = mpsc::channel();
    state.shell_tx = Some(tx);
    assert!(
        !state.settings_available,
        "the gear opens Windows Settings without the host opener"
    );
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let mut rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let gear = element(&rt, "start-gear");
    assert_eq!(gear.label.as_deref(), Some("Settings"));
    assert_eq!(gear.help.as_deref(), Some("Open Windows Settings"));
    assert!(gear.focusable);
    focus_field(&mut rt);
    rt.update(|s, _| s.start_focus = Some(StartFocus::Footer(StartFooter::Gear)));
    rt.frame(0.0);
    key(&mut rt, Key::Enter);
    assert_eq!(rx.try_recv(), Ok(ShellAction::WindowsSettings));

    let state = open_start(ios_state(), tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let gear = element(&rt, "start-gear");
    assert_eq!(gear.label.as_deref(), Some("Settings"));
    assert!(
        gear.focusable,
        "the Windows Settings gear is always focusable"
    );

    let mut state = open_start(ios_state(), tokens::BAR_ISLAND_WINDOW_HEIGHT);
    state.power_menu = PowerMenuState::Open {
        armed: None,
        focus: None,
    };
    state.set_search_text("note");
    let mut rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    focus_field(&mut rt);
    key(&mut rt, Key::Escape);
    assert_eq!(rt.state.power_menu, PowerMenuState::Closed);
    assert!(
        rt.state.flyout.is_open(),
        "Escape closed only the power menu"
    );
    assert_eq!(rt.state.search_text, "note");
    key(&mut rt, Key::Escape);
    assert!(!rt.state.flyout.is_open(), "the second Escape closes Start");
    assert_eq!(rt.state.search_text, "");
    key(&mut rt, Key::Escape);
    assert!(!rt.state.flyout.is_open());

    let mut state = open_start(ios_state(), tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let mut rt = runtime_sized(state.clone(), TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    press(&mut rt, "start-power");
    assert!(matches!(rt.state.power_menu, PowerMenuState::Open { .. }));
    press(&mut rt, "start-power");
    assert_eq!(rt.state.power_menu, PowerMenuState::Closed);
    state.start_focus = Some(StartFocus::Footer(StartFooter::Power));
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let mut rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    focus_field(&mut rt);
    key(&mut rt, Key::Enter);
    assert!(matches!(rt.state.power_menu, PowerMenuState::Open { .. }));
}

#[test]
fn footer_initial_and_user_name_render() {
    assert_eq!(super::start::user_initial("Openotch"), Some('O'));
    assert_eq!(super::start::user_initial("  ada"), Some('A'));
    assert_eq!(super::start::user_initial("123"), None);
    let mut state = ios_state();
    state.user_name = String::from("ada");
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    assert!(has_text(&rt, "A"));
    assert!(has_text(&rt, "ada"));
    assert_eq!(text_style(&rt, "ada"), (13.0, 600.0));
    let mut state = ios_state();
    state.user_name = String::from("123");
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    assert!(has_text(&rt, "123"));
    assert!(
        rt.elements()
            .iter()
            .all(|el| el.text.as_deref() != Some("1"))
    );
}

#[test]
fn all_apps_scroll_keeps_the_cursor_visible() {
    let mut state = ios_state();
    state.catalog = BarCatalog::fixture();
    state.start_page = StartPage::All;
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let mut rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    focus_field(&mut rt);
    for _ in 0..19 {
        key(&mut rt, Key::Down);
    }
    let focus = rt.state.start_focus.expect("a row is focused");
    let StartFocus::Hit(hit) = focus else {
        panic!("expected a hit, got {focus:?}");
    };
    let key = super::start::hit_key("start-app-row", hit);
    for _ in 0..30 {
        rt.frame(0.05);
    }
    let target = element(&rt, &key).rect;
    let panel = element(&rt, "island-panel-start").rect;
    assert!(
        target[1] >= panel[1] && target[1] + target[3] <= panel[1] + panel[3],
        "the focused row {:?} stays inside the panel {:?}",
        target,
        panel
    );
}

#[test]
fn typing_edits_the_panel_field_and_escape_closes_in_one_press() {
    let mut state = ios_state();
    let (tx, rx) = mpsc::channel();
    state.search_tx = Some(tx);
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let mut rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    focus_field(&mut rt);
    for ch in ["n", "o", "t", "e"] {
        key(&mut rt, Key::Text(String::from(ch)));
    }
    assert_eq!(rt.state.search_text, "note");
    assert_eq!(rt.state.panel_search_edit.text, "note");
    assert_eq!(rt.state.search_edit.text, "note");
    let mut request = None;
    while let Ok(command) = rx.try_recv() {
        if let SearchCommand::Query(query) = command {
            request = Some(query);
        }
    }
    let request = request.expect("typing sends a search query");
    assert_eq!(request.text, "note");
    assert_eq!(request.scope, SearchScope::Start);
    assert_eq!(request.request.0, 4, "one request id per edited text");
    assert!(has_text(&rt, "Searching..."));
    let mut snapshot = fixture_snapshot(SearchScope::Start, "note", SEARCH_NOW);
    snapshot.request = request.request;
    snapshot.revision = openotch_platform::search::Revision(1);
    rt.update(move |state, _| {
        state.apply_search_snapshot(snapshot);
    });
    rt.frame(0.0);
    assert!(rt.state.search.selected.is_some());
    assert!(element(&rt, "search-result-0").label.is_some());
    key(&mut rt, Key::Escape);
    assert_eq!(rt.state.search_text, "");
    assert_eq!(rt.state.panel_search_edit.text, "");
    assert!(
        !rt.state.flyout.is_open(),
        "Escape closes Start and resets the query in one press"
    );
}

#[test]
fn gear_press_opens_windows_settings_and_closes_start() {
    let mut state = ios_state();
    let (tx, rx) = mpsc::channel();
    state.shell_tx = Some(tx);
    assert!(!state.settings_available);
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let mut rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    assert_eq!(
        element(&rt, "start-gear").label.as_deref(),
        Some("Settings")
    );
    press(&mut rt, "start-gear");
    assert_eq!(rx.try_recv(), Ok(ShellAction::WindowsSettings));
    assert!(!rt.state.flyout.is_open());
}

#[test]
fn start_button_from_a_peek_bar_raises_it_and_focuses_the_field() {
    let mut state = ios_state();
    state.visibility = State::Peek;
    state.auto_hide = false;
    state.bar_height = tokens::BAR_ISLAND_WINDOW_HEIGHT;
    let mut rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    press(&mut rt, "island-start");
    assert_eq!(rt.state.visibility, State::Shown);
    assert_eq!(rt.state.flyout.kind(), Some(FlyoutKind::Start));
    assert!(
        rt.elements().iter().any(|element| {
            element.key.as_deref() == Some("start-search-field") && element.focused
        }),
        "the Start button focuses the search field"
    );
}

#[test]
fn win_key_start_arms_focus_and_overlay_focus_focuses_the_search_field() {
    let owner = OverlayFocusId(0x51);
    let (focus_tx, focus_rx) = mpsc::channel();
    let mut state = ios_state();
    state.overlay_id = owner;
    state.focus_tx = Some(focus_tx);
    state.auto_hide = true;
    state.visibility = State::Peek;
    state.bar_height = tokens::BAR_ISLAND_WINDOW_HEIGHT;
    assert!(state.open_windows_key_entry());
    assert_eq!(focus_rx.try_recv(), Ok(FocusCommand::Arm { owner }));
    assert_eq!(state.visibility, State::Shown);
    assert_eq!(state.open_panel_focus_key(), Some("start-search-field"));
    let mut rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    rt.update(|_, tx| tx.focus_when_shown("start-power", false));
    rt.frame(0.0);
    rt.update(|state, tx| super::overlay_focus(state, true, tx));
    rt.frame(0.0);
    assert_eq!(
        focus_rx.try_recv(),
        Ok(FocusCommand::OverlayFocused { owner })
    );
    assert!(
        rt.elements().iter().any(|element| {
            element.key.as_deref() == Some("start-search-field") && element.focused
        }),
        "Win-key Start focuses the search field once the overlay reports focus"
    );
}

#[test]
fn start_search_stays_inline_when_bar_hyper_search_is_enabled() {
    let mut state = ios_state();
    let (tx, rx) = mpsc::channel();
    let (overlay_tx, overlay_rx) = mpsc::channel();
    state.search_tx = Some(tx);
    state.search_overlay_tx = Some(overlay_tx);
    state.search_engine = openotch_platform::search::SearchEngine::HyperSearch;
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let mut rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    focus_field(&mut rt);
    for ch in ["n", "o", "t", "e"] {
        key(&mut rt, Key::Text(String::from(ch)));
    }
    let mut scope = None;
    while let Ok(SearchCommand::Query(query)) = rx.try_recv() {
        scope = Some(query.scope);
    }
    assert_eq!(scope, Some(SearchScope::Start), "Start stays inline");
    assert!(
        overlay_rx.try_recv().is_err(),
        "typing in Start never opens the HyperSearch overlay"
    );
    assert!(rt.state.flyout.is_open(), "Start keeps its own panel");
}
