//! Deterministic tray-overflow open and unavailable scenes.
//!
//! The fixture uses synthetic hidden-icon names and monogram fallback plates
//! only, anchored to the same chevron rectangle the live view computes.

use openotch_ui::theme::Theme;

use super::super::BarState;
use super::super::flyout::{FlyoutKind, FlyoutState};
use super::super::model::BarTray;
use super::scene;

/// Arm an open tray-overflow scene with the synthetic monogram fixture.
pub(super) fn arm_tray_overflow(state: &mut BarState) {
    state
        .tray_overflow
        .apply_snapshot(BarTray::fixture_tray_overflow());
    let bar = state.tokens().bar();
    let anchor = super::super::view::tray_chevron_anchor(state, &bar);
    state.flyout = FlyoutState::open(FlyoutKind::TrayOverflow, anchor);
}

/// The legacy Material tray-overflow open scene.
pub(super) fn material_tray_overflow(state: &mut BarState) {
    scene(state, Theme::Material);
    arm_tray_overflow(state);
}

/// The honest foreign-shell unavailable tray-overflow scene.
pub(super) fn material_tray_overflow_unavailable(state: &mut BarState) {
    scene(state, Theme::Material);
    state
        .tray_overflow
        .apply_snapshot(BarTray::fixture_tray_overflow_unavailable(
            "The notification area is managed by another shell",
        ));
    let bar = state.tokens().bar();
    let anchor = super::super::view::tray_chevron_anchor(state, &bar);
    state.flyout = FlyoutState::open(FlyoutKind::TrayOverflow, anchor);
}
