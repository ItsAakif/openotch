//! Deterministic tray-overflow open and unavailable scenes.
//!
//! The fixture uses synthetic hidden-icon names and monogram fallback plates
//! only, anchored to the same chevron rectangle the live view computes.

use openotch_platform::tray_overflow::RemovableSnapshot;
use openotch_ui::theme::Theme;

use super::super::BarState;
use super::super::flyout::{FlyoutKind, FlyoutState};
use super::super::model::BarTray;
use super::{IslandsScene, islands_scene, scene};

/// Arm an open tray-overflow scene with the synthetic monogram and drive fixtures.
pub(super) fn arm_tray_overflow(state: &mut BarState) {
    state
        .tray_overflow
        .apply_snapshot(BarTray::fixture_tray_overflow());
    state
        .tray_overflow
        .apply_removable_snapshot(BarTray::fixture_removable());
    let bar = state.tokens().bar();
    let anchor = super::super::view::tray_chevron_anchor(state, &bar);
    state.flyout = FlyoutState::open(FlyoutKind::TrayOverflow, anchor);
}

/// The legacy Material tray-overflow open scene.
pub(super) fn material_tray_overflow(state: &mut BarState) {
    scene(state, Theme::Material);
    arm_tray_overflow(state);
}

/// Arm the island tray-overflow scene: hidden icons, removable drives and the
/// right plate as the flyout anchor.
pub(super) fn arm_island_tray_overflow(state: &mut BarState) {
    state
        .tray_overflow
        .apply_snapshot(BarTray::fixture_tray_overflow());
    state
        .tray_overflow
        .apply_removable_snapshot(BarTray::fixture_removable());
    let frame = super::super::islands::frame(state);
    state.flyout = FlyoutState::open(FlyoutKind::TrayOverflow, frame.right);
}

/// The iOS island tray-overflow scene: monogram icons, drives and Manage rows.
pub(super) fn islands_tray_overflow(state: &mut BarState) {
    islands_scene(state, IslandsScene::Rest, Theme::Ios);
    arm_island_tray_overflow(state);
}

/// The iOS island tray-overflow scene with the stock probe and drives unavailable.
pub(super) fn islands_tray_overflow_unavailable(state: &mut BarState) {
    islands_scene(state, IslandsScene::Rest, Theme::Ios);
    state
        .tray_overflow
        .apply_snapshot(BarTray::fixture_tray_overflow_unavailable(
            "The notification area is managed by another shell",
        ));
    state
        .tray_overflow
        .apply_removable_snapshot(BarTray::fixture_removable_unavailable(
            "Removable drives are unavailable in this run",
        ));
    let frame = super::super::islands::frame(state);
    state.flyout = FlyoutState::open(FlyoutKind::TrayOverflow, frame.right);
}

/// The Material island tray-overflow scene.
pub(super) fn material_islands_tray_overflow(state: &mut BarState) {
    islands_scene(state, IslandsScene::Rest, Theme::Material);
    arm_island_tray_overflow(state);
}

/// The Material island tray-overflow scene with a ready icon grid and no drives.
pub(super) fn material_islands_tray_overflow_empty(state: &mut BarState) {
    islands_scene(state, IslandsScene::Rest, Theme::Material);
    state
        .tray_overflow
        .apply_snapshot(BarTray::fixture_tray_overflow());
    state
        .tray_overflow
        .apply_removable_snapshot(RemovableSnapshot::ready(Vec::new()));
    let frame = super::super::islands::frame(state);
    state.flyout = FlyoutState::open(FlyoutKind::TrayOverflow, frame.right);
}

/// The Haze island tray-overflow scene.
pub(super) fn haze_islands_tray_overflow(state: &mut BarState) {
    islands_scene(state, IslandsScene::Rest, Theme::Haze);
    arm_island_tray_overflow(state);
}

/// The honest foreign-shell unavailable tray-overflow scene.
pub(super) fn material_tray_overflow_unavailable(state: &mut BarState) {
    scene(state, Theme::Material);
    state
        .tray_overflow
        .apply_snapshot(BarTray::fixture_tray_overflow_unavailable(
            "The notification area is managed by another shell",
        ));
    state
        .tray_overflow
        .apply_removable_snapshot(BarTray::fixture_removable_unavailable(
            "Removable drives are unavailable in this run",
        ));
    let bar = state.tokens().bar();
    let anchor = super::super::view::tray_chevron_anchor(state, &bar);
    state.flyout = FlyoutState::open(FlyoutKind::TrayOverflow, anchor);
}
