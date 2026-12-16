//! Shared helpers for the stacked quick-settings tests.

use openotch_ui::rune::{ElementInfo, Env, Key, KeyEvent, Mods, Runtime};
use openotch_ui::theme::Theme;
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
        ..BarState::default()
    }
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
