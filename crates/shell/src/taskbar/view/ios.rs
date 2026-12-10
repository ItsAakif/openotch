//! The iOS bar: two separate floating glass capsules.
//!
//! `Centered` puts Start, Search and the apps in one glass capsule on the
//! centre line; `Split` keeps Start and Search in their own leading capsule.
//! The tray capsule is always flush right. When the window reports blur
//! support the capsule asks for a per-element `system_material`; otherwise it
//! draws the authored tint + 1 pt bone rim + shadow + static grain. No
//! whole-window acrylic is presented as glass.

use openotch_ui::rune::{El, SystemMaterial, row};
use openotch_ui::theme::BarTokens;
use openotch_ui::{grain, tokens};

use crate::config::TaskbarLayout;

use super::super::BarState;
use super::{app_strip, controls_row, tray_row, windows_row};

/// The three-capsule iOS body: controls, app dock, tray.
pub(super) fn body(state: &BarState, bar: &BarTokens, native_material: bool) -> El {
    let controls = controls_row(state, bar, bar.segment);
    let apps = app_strip(state, bar);
    let tray = if state.is_primary {
        capsule(bar, native_material).child(tray_row(state, bar, bar.segment))
    } else {
        row()
    };
    let (left, center) = match state.layout {
        TaskbarLayout::Centered => (
            row(),
            capsule(bar, native_material)
                .gap(bar.gap)
                .child(controls)
                .child(apps),
        ),
        TaskbarLayout::Split => (
            capsule(bar, native_material).child(controls),
            apps_pill(bar, native_material, apps),
        ),
    };
    row()
        .w_full()
        .items_center()
        .child(windows_row(state, bar, left, center, tray))
}

/// One floating glass capsule.
///
/// The native path attaches the material to this element only. The fallback
/// keeps the same tint, rim and contact shadow and adds the static grain layer
/// under the content.
fn capsule(bar: &BarTokens, native_material: bool) -> El {
    let mut capsule = row()
        .h(bar.height)
        .radius(tokens::BAR_IOS_RADIUS)
        .fill(bar.body)
        .border(tokens::BAR_GLASS_RIM_WIDTH, tokens::BAR_GLASS_RIM)
        .box_shadow(tokens::BAR_DROP_SHADOW)
        .px(bar.padding)
        .items_center()
        .clip_rounded(tokens::BAR_IOS_RADIUS)
        // The static grain is part of every fallback capsule. A native material
        // still draws above it when the platform supplies one.
        .child(grain::grain_layer().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)));
    if native_material {
        capsule = capsule.system_material(SystemMaterial::Glass);
    }
    capsule
}

/// The apps capsule in `Split` mode; it shrinks to the visible app count.
fn apps_pill(bar: &BarTokens, native_material: bool, apps: El) -> El {
    capsule(bar, native_material)
        .max_w(tokens::BAR_APPS_MAX_WIDTH)
        .min_w(0.0)
        .gap(bar.gap)
        .clip_soft(0.0)
        .child(apps)
}
