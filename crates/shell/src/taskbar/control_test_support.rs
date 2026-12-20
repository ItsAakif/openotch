//! Shared helpers for the stacked quick-settings tests.

use std::cell::Cell;

use openotch_ui::rune::{Color, Cx, El, ElementInfo, Env, Key, KeyEvent, Mods, Runtime, el};
use openotch_ui::theme::{PanelTokens, Theme};
use openotch_ui::tokens;

use super::BarState;
use super::flyout::{FlyoutKind, FlyoutState};
use super::model::{BarApps, BarTray};
use super::state::State;

const TEST_WIDTH: f32 = tokens::BAR_WIDTH * 2.0;

pub(super) fn islands() -> BarState {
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

/// A bar state on one theme with the fixture roster, tray and clock.
pub(super) fn themed(theme: Theme, accent: Color) -> BarState {
    BarState {
        theme,
        accent,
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

thread_local! {
    static STACKED_PANEL: Cell<Option<PanelTokens>> = const { Cell::new(None) };
}

/// Render the stacked Quick Settings body with an explicit panel token set.
///
/// Used for tests that exercise a token set outside the production bar host.
fn stacked_override_view(state: &BarState, _cx: &mut Cx<BarState>) -> El {
    let bar = state.tokens().bar();
    let panel = STACKED_PANEL
        .with(|cell| cell.get())
        .unwrap_or_else(|| state.tokens().panel());
    let width = panel.control_width;
    let inner_w = panel.content_width(width);
    let inner_h = (panel.control_height - panel.padding * 2.0).max(0.0);
    el().w_full().h_full().padding(panel.padding).child(
        el().w(inner_w)
            .h(inner_h)
            .child(super::control_centre::body(state, &bar, &panel, width)),
    )
}

pub(super) fn open_stacked(state: BarState, panel: PanelTokens) -> Runtime<BarState> {
    STACKED_PANEL.with(|cell| cell.set(Some(panel)));
    let mut rt = Runtime::new(
        state,
        stacked_override_view,
        (TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    rt
}

pub(super) fn runtime(state: BarState) -> Runtime<BarState> {
    let mut rt = Runtime::new(
        state,
        super::view::view,
        (TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    rt
}

pub(super) fn open_control(mut state: BarState) -> Runtime<BarState> {
    let frame = super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, frame.right);
    runtime(state)
}

pub(super) fn element(rt: &Runtime<BarState>, key: &str) -> ElementInfo {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing {key}"))
}

pub(super) fn keyed(rt: &Runtime<BarState>, prefix: &str) -> Vec<ElementInfo> {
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

pub(super) fn press(rt: &mut Runtime<BarState>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

/// Focus one keyed element through the runtime's focus request.
pub(super) fn focus(rt: &mut Runtime<BarState>, key: &str) {
    let key = key.to_owned();
    rt.update(move |_, tx| tx.focus_when_shown(key, false));
    rt.frame(0.0);
}

/// Focus one keyed element and activate it with Space.
pub(super) fn activate(rt: &mut Runtime<BarState>, key: &str) {
    focus(rt, key);
    send_key(rt, Key::Text(String::from(" ")));
}

pub(super) fn send_key(rt: &mut Runtime<BarState>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    rt.frame(0.0);
}

pub(super) fn text_element(rt: &Runtime<BarState>, label: &str) -> ElementInfo {
    rt.elements()
        .into_iter()
        .find(|element| element.text.as_deref() == Some(label))
        .unwrap_or_else(|| panic!("missing text {label:?}"))
}

pub(super) fn has_text(rt: &Runtime<BarState>, label: &str) -> bool {
    rt.elements()
        .iter()
        .any(|element| element.text.as_deref() == Some(label))
}
