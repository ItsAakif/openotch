//! Deterministic headless scenes for the four bar themes.
//!
//! Every scene paints the same fixture roster, the fixed `9:41` clock and a
//! fixed date, so a snapshot is stable across runs. The scenes place the bar
//! `BAR_BOTTOM_MARGIN` above the bottom edge inside the full-display headless
//! window; the live overlay gets that margin from `OverlayPlacement::Edge`.

use openotch_ui::rune::AppSpec;
use openotch_ui::theme::Theme;
use openotch_ui::tokens;

use super::model::{BarApps, BarTray};
use super::state::State;
use super::{BarState, TaskbarLayout, view};

/// The bar application specification, including every snapshot scene.
#[must_use]
pub fn app_spec() -> AppSpec<BarState> {
    AppSpec {
        scenes: &[
            ("taskbar-ios", |state| scene(state, Theme::Ios)),
            ("taskbar-material", |state| scene(state, Theme::Material)),
            ("taskbar-haze", |state| scene(state, Theme::Haze)),
            ("taskbar-nothing", |state| scene(state, Theme::Nthing)),
            ("taskbar-overflow", overflow_scene),
        ],
        ..AppSpec::new(
            "Openotch Bar",
            (tokens::BAR_WIDTH, tokens::BAR_MAX_HEIGHT),
            BarState::default,
            view,
        )
    }
}

/// Configure one deterministic bar scene.
fn scene(state: &mut BarState, theme: Theme) {
    state.theme = theme;
    state.layout = TaskbarLayout::Centered;
    state.visibility = State::Shown;
    state.accent = if theme == Theme::Nthing {
        tokens::NOTHING_ACCENT
    } else {
        tokens::ACCENT_CYAN
    };
    state.apps = BarApps::fixture();
    state.tray = BarTray::fixture();
    state.menu = None;
    state.overflow_open = false;
    state.edge_inset = tokens::BAR_BOTTOM_MARGIN;
    state.clock_label = String::from("9:41");
    state.clock_ampm = String::from("9:41 AM");
    state.date_label = String::from("Sunday, December 6");
    state.clock_hhmm = u16::MAX;
    state.hovered = None;
    state.notice = None;
}

/// The overflow scene: more apps than the bar can draw, with the second-row
/// flyout open so a snapshot proves the `...` affordance.
fn overflow_scene(state: &mut BarState) {
    scene(state, Theme::Material);
    state.apps = BarApps::fixture_overflow();
    state.overflow_open = true;
}
