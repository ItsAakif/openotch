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
use super::{BarState, view};

/// The bar application specification, including every snapshot scene.
#[must_use]
pub fn app_spec() -> AppSpec<BarState> {
    AppSpec {
        scenes: &[
            ("taskbar-ios", |state| scene(state, Theme::Ios)),
            ("taskbar-material", |state| scene(state, Theme::Material)),
            ("taskbar-haze", |state| scene(state, Theme::Haze)),
            ("taskbar-nothing", |state| scene(state, Theme::Nothing)),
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
    state.visibility = State::Shown;
    state.accent = if theme == Theme::Nothing {
        tokens::NOTHING_ACCENT
    } else {
        tokens::ACCENT_CYAN
    };
    state.apps = BarApps::fixture();
    state.tray = BarTray::fixture();
    state.menu = None;
    state.edge_inset = tokens::BAR_BOTTOM_MARGIN;
    state.clock_label = String::from("9:41");
    state.clock_ampm = String::from("9:41 AM");
    state.date_label = String::from("Sunday, December 6");
    state.clock_hhmm = u16::MAX;
    state.hovered = None;
    state.notice = None;
}
