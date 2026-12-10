//! The Material bar: one flat tonal sheet in three clusters.
//!
//! `Centered` merges Start, Search and the apps into one 24 pt cluster pill on
//! the centre line; `Split` keeps the system cluster at the leading edge. The
//! tray is always flush right. The rail (page), the tiles (container A) and the
//! footer/tray (container B) each use their own measured role, never one black
//! plate and never a gloss.

use openotch_ui::rune::{El, row};
use openotch_ui::theme::BarTokens;
use openotch_ui::tokens;

use crate::config::TaskbarLayout;

use super::super::BarState;
use super::{app_strip, controls_row, tray_row, windows_row};

/// The Material body: flat tonal pills on the desktop.
pub(super) fn body(state: &BarState, bar: &BarTokens) -> El {
    let controls = controls_row(state, bar, bar.chip);
    let apps = app_strip(state, bar);
    let tray = if state.is_primary {
        tray_pill(state, bar)
    } else {
        row()
    };
    let (left, center) = match state.layout {
        TaskbarLayout::Centered => (
            row(),
            pill(bar.segment, tokens::BAR_MATERIAL_RADIUS)
                .px(tokens::BAR_NESTED_PADDING)
                .gap(bar.gap)
                .child(controls)
                .child(apps),
        ),
        TaskbarLayout::Split => (
            pill(bar.chip, tokens::BAR_MATERIAL_SEGMENT_RADIUS)
                .px(tokens::BAR_NESTED_PADDING)
                .child(controls),
            apps_pill(bar, apps),
        ),
    };
    row()
        .w_full()
        .h(bar.height)
        .items_center()
        .child(windows_row(state, bar, left, center, tray))
}

/// A flat nested pill surface with an explicit measured role.
fn pill(fill: openotch_ui::rune::Color, radius: f32) -> El {
    row()
        .h_full()
        .radius(radius)
        .fill(fill)
        .items_center()
        .clip_rounded(radius)
}

/// The centre app tile cluster, sized to the visible app count.
fn apps_pill(bar: &BarTokens, apps: El) -> El {
    pill(bar.segment, tokens::BAR_MATERIAL_RADIUS)
        .max_w(tokens::BAR_APPS_MAX_WIDTH)
        .min_w(0.0)
        .px(tokens::BAR_NESTED_PADDING)
        .gap(bar.gap)
        .clip_soft(0.0)
        .child(apps)
}

/// The right tray pill: Wi-Fi, volume, battery, notifications, clock and date.
fn tray_pill(state: &BarState, bar: &BarTokens) -> El {
    pill(bar.chip, tokens::BAR_MATERIAL_SEGMENT_RADIUS)
        .px(tokens::BAR_TRAY_PADDING)
        .child(tray_row(state, bar, bar.chip))
}
