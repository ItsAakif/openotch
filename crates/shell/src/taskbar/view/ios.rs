//! The iOS bar: two separate floating glass pills.
//!
//! `Centered` puts Start, Search and the apps in one glass pill on the centre
//! line; `Split` keeps Start and Search in their own leading pill. The tray
//! pill is always flush right. The glass is a solid tint plus a 1 pt bone rim,
//! never a fake blur.

use openotch_ui::rune::{Color, El, row};
use openotch_ui::theme::BarTokens;
use openotch_ui::tokens;

use crate::config::TaskbarLayout;

use super::super::BarState;
use super::{app_strip, controls_row, glass_body, tray_row, windows_row};

/// The three-pill iOS body: controls, app dock, tray.
pub(super) fn body(state: &BarState, bar: &BarTokens, acrylic: bool) -> El {
    let fill = glass_body(bar, acrylic);
    let controls = controls_row(state, bar, bar.segment);
    let apps = app_strip(state, bar);
    let tray = pill(fill, bar.height).child(tray_row(state, bar, bar.segment));
    let (left, center) = match state.layout {
        TaskbarLayout::Centered => (
            row(),
            pill(fill, bar.height).child(row().items_center().child(controls).child(apps)),
        ),
        TaskbarLayout::Split => (
            pill(fill, bar.height).child(controls),
            apps_pill(bar, fill, apps),
        ),
    };
    row()
        .w_full()
        .items_center()
        .child(windows_row(state, bar, left, center, tray))
}

/// One floating glass pill.
fn pill(fill: Color, height: f32) -> El {
    row()
        .h(height)
        .radius(tokens::BAR_IOS_RADIUS)
        .fill(fill)
        .border(tokens::BAR_GLASS_RIM_WIDTH, tokens::BAR_GLASS_RIM)
        .box_shadow(tokens::BAR_DROP_SHADOW)
        .px(tokens::BAR_TRAY_PADDING)
        .items_center()
}

/// The apps capsule in `Split` mode; it shrinks to the visible app count.
fn apps_pill(bar: &BarTokens, fill: Color, apps: El) -> El {
    row()
        .h(bar.height)
        .max_w(tokens::BAR_APPS_MAX_WIDTH)
        .min_w(0.0)
        .radius(bar.radius)
        .fill(fill)
        .border(tokens::BAR_GLASS_RIM_WIDTH, tokens::BAR_GLASS_RIM)
        .box_shadow(bar.shadow)
        .px(tokens::BAR_PADDING)
        .gap(tokens::BAR_APP_GAP)
        .items_center()
        .clip_soft(0.0)
        .child(apps)
}
