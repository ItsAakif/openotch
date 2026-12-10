//! Deterministic headless scenes for the four bar themes.
//!
//! Every scene paints the same fixture roster, the fixed `9:41` clock and a
//! fixed date, so a snapshot is stable across runs. The scenes place the bar
//! `BAR_BOTTOM_MARGIN` above the bottom edge inside the full-display headless
//! window; the live overlay gets that margin from `OverlayPlacement::Edge`.

use openotch_ui::rune::AppSpec;
use openotch_ui::theme::Theme;
use openotch_ui::tokens;

use super::flyout::FlyoutState;
use super::model::{BarApps, BarTray};
use super::state::State;
use super::{BarMode, BarState, TaskbarLayout, view};

/// The bar application specification, including every snapshot scene.
#[must_use]
pub fn app_spec() -> AppSpec<BarState> {
    AppSpec {
        scenes: &[
            ("taskbar-off", off_scene),
            ("taskbar-augment", augment_scene),
            ("taskbar-augment-split", augment_split_scene),
            ("taskbar-takeover-disabled", takeover_disabled_scene),
            ("taskbar-ios", |state| scene(state, Theme::Ios)),
            ("taskbar-ios-magnify", ios_magnify_scene),
            ("taskbar-material", |state| scene(state, Theme::Material)),
            ("taskbar-haze", |state| scene(state, Theme::Haze)),
            ("taskbar-nothing", |state| scene(state, Theme::Nthing)),
            ("taskbar-overflow", overflow_scene),
        ],
        ..AppSpec::new(
            "Openotch Bar",
            (
                tokens::BAR_WIDTH,
                tokens::BAR_MAX_HEIGHT + tokens::BAR_THEME_BOTTOM_MARGIN,
            ),
            BarState::default,
            view,
        )
    }
}

/// Configure one deterministic bar scene.
fn scene(state: &mut BarState, theme: Theme) {
    state.theme = theme;
    state.mode = BarMode::Augment;
    state.layout = TaskbarLayout::Centered;
    state.visibility = State::Shown;
    state.accent = match theme {
        Theme::Nthing => tokens::NOTHING_ACCENT,
        Theme::Haze => tokens::HAZE_ACCENT,
        Theme::Material => tokens::MATERIAL_SECONDARY,
        Theme::Ios => tokens::ACCENT_CYAN,
    };
    state.apps = BarApps::fixture();
    state.tray = BarTray::fixture();
    state.menu = None;
    state.flyout = FlyoutState::None;
    state.edge_inset = theme_bottom_margin(theme);
    state.clock_label = String::from("9:41");
    state.clock_ampm = String::from("9:41 AM");
    state.date_label = String::from("Sunday, December 6");
    state.clock_hhmm = u16::MAX;
    state.hovered = None;
    state.pointer_x = None;
    state.notice = None;
}

/// The bottom margin a capsule theme leaves below its body.
fn theme_bottom_margin(theme: Theme) -> f32 {
    match theme {
        Theme::Ios | Theme::Nthing => tokens::BAR_THEME_BOTTOM_MARGIN,
        Theme::Material | Theme::Haze => tokens::BAR_BOTTOM_MARGIN,
    }
}

/// The iOS dock scene with the pointer over the third tile, so the cosine
/// magnification is visible in a static snapshot.
fn ios_magnify_scene(state: &mut BarState) {
    scene(state, Theme::Ios);
    state.pointer_x =
        Some(2.0 * (tokens::BAR_IOS_TILE + tokens::BAR_IOS_GAP) + tokens::BAR_IOS_TILE / 2.0);
}

/// The off scene: no surface, no workers, zero frames.
fn off_scene(state: &mut BarState) {
    state.visibility = State::Off;
    state.mode = BarMode::Off;
}

/// The Windows-baseline augment scene: the safe default enabled mode.
fn augment_scene(state: &mut BarState) {
    scene(state, Theme::Material);
}

/// The augment split scene: controls leading, apps centred, tray right.
fn augment_split_scene(state: &mut BarState) {
    scene(state, Theme::Material);
    state.layout = TaskbarLayout::Split;
}

/// The gated takeover scene: disabled copy instead of a hidden native bar.
fn takeover_disabled_scene(state: &mut BarState) {
    scene(state, Theme::Material);
    state.mode = BarMode::Takeover;
    state.notice = Some(String::from(
        "Takeover needs the safety acknowledgement; the watchdog restores the native taskbar",
    ));
}

/// The overflow scene: more apps than the bar can draw, with the second-row
/// flyout open so a snapshot proves the `...` affordance.
fn overflow_scene(state: &mut BarState) {
    scene(state, Theme::Material);
    state.apps = BarApps::fixture_overflow();
    let bar = state.tokens().bar();
    let frame = super::view::frame(state, &bar);
    state.flyout = FlyoutState::Overflow {
        anchor: frame.overflow.unwrap_or(frame.apps),
    };
}
