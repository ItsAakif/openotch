//! The Material bar: one full-width tonal bar with three nested pills.
//!
//! `Centered` merges Start, Search and the apps into one tonal pill on the
//! centre line; `Split` keeps the system pill at the leading edge. The tray is
//! always flush right. Every app target is the shared 44 x 48 Windows button.

use openotch_ui::rune::{El, row};
use openotch_ui::theme::BarTokens;
use openotch_ui::tokens;

use crate::config::TaskbarLayout;

use super::super::BarState;
use super::{app_strip, controls_row, tray_row, windows_row};

/// The Material body: tonal pills on the desktop, never one black plate.
pub(super) fn body(state: &BarState, bar: &BarTokens) -> El {
    let controls = controls_row(state, bar, bar.hover);
    let apps = app_strip(state, bar);
    let tray = tray_pill(state, bar);
    let (left, center) = match state.layout {
        TaskbarLayout::Centered => (
            row(),
            pill(bar)
                .px(tokens::BAR_NESTED_PADDING)
                .gap(tokens::BAR_APP_GAP)
                .child(controls)
                .child(apps),
        ),
        TaskbarLayout::Split => (
            pill(bar).px(tokens::BAR_NESTED_PADDING).child(controls),
            apps_pill(bar, apps),
        ),
    };
    row()
        .w_full()
        .h(bar.height)
        .px(bar.padding)
        .items_center()
        .child(windows_row(left, center, tray, bar.padding))
}

/// A nested pill surface.
fn pill(bar: &BarTokens) -> El {
    row()
        .h_full()
        .radius(tokens::BAR_MATERIAL_SEGMENT_RADIUS)
        .fill(bar.segment)
        .items_center()
}

/// The centre app pill, pinned-first and sized to the visible app count.
fn apps_pill(bar: &BarTokens, apps: El) -> El {
    pill(bar)
        .max_w(tokens::BAR_APPS_MAX_WIDTH)
        .min_w(0.0)
        .px(tokens::BAR_NESTED_PADDING)
        .gap(tokens::BAR_APP_GAP)
        .clip_soft(0.0)
        .child(apps)
}

/// The right tray pill: Wi-Fi, volume, battery, notifications, clock and date.
fn tray_pill(state: &BarState, bar: &BarTokens) -> El {
    pill(bar)
        .px(tokens::BAR_TRAY_PADDING)
        .child(tray_row(state, bar, bar.segment))
}
