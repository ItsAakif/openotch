//! The Haze bar: one floating near-black pill in three segments.
//!
//! `Centered` merges Start, Search and the apps into one segment on the centre
//! line; `Split` keeps the controls at the leading edge. The tray segment is
//! flush right. A static grain layer sits under the content and never animates.

use openotch_ui::rune::{El, el, row};
use openotch_ui::theme::BarTokens;
use openotch_ui::{grain, tokens};

use crate::config::TaskbarLayout;

use super::super::BarState;
use super::{app_strip, controls_row, tray_row, windows_row};

/// The Haze body.
pub(super) fn body(state: &BarState, bar: &BarTokens) -> El {
    let mut body = row()
        .w_full()
        .h(bar.height)
        .radius(bar.radius)
        .fill(bar.body)
        .border(tokens::BAR_GLASS_RIM_WIDTH, bar.rim)
        .box_shadow(bar.shadow)
        .items_center()
        .clip_rounded(bar.radius);
    if bar.grain {
        body = body.child(grain::grain_layer().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)));
    }
    let controls = controls_row(state, bar, bar.segment);
    let apps = app_strip(state, bar);
    let tray = if state.is_primary {
        row()
            .items_center()
            .gap(bar.gap)
            .child(divider(bar))
            .child(tray_segment(state, bar))
    } else {
        row()
    };
    let (left, center) = match state.layout {
        TaskbarLayout::Centered => (
            row(),
            segment(bar)
                .gap(tokens::BAR_APP_GAP)
                .child(controls)
                .child(apps),
        ),
        TaskbarLayout::Split => (
            row()
                .items_center()
                .gap(bar.gap)
                .child(controls_segment(state, bar))
                .child(divider(bar)),
            apps_segment(bar, apps),
        ),
    };
    body.child(windows_row(state, bar, left, center, tray))
}

/// A 1 pt segment divider.
fn divider(bar: &BarTokens) -> El {
    el().w(tokens::BAR_DIVIDER_WIDTH)
        .h(tokens::BAR_PINNED_DIVIDER_HEIGHT)
        .radius(tokens::BAR_DIVIDER_WIDTH / 2.0)
        .fill(bar.rim)
}

/// One Haze segment surface.
fn segment(bar: &BarTokens) -> El {
    row()
        .h_full()
        .radius(bar.tile_radius)
        .fill(bar.segment)
        .items_center()
        .px(tokens::BAR_NESTED_PADDING)
}

/// The app segment in `Split` mode.
fn apps_segment(bar: &BarTokens, apps: El) -> El {
    segment(bar)
        .max_w(tokens::BAR_APPS_MAX_WIDTH)
        .min_w(0.0)
        .gap(tokens::BAR_APP_GAP)
        .clip_soft(0.0)
        .child(apps)
}

/// The Start and Search segment.
fn controls_segment(state: &BarState, bar: &BarTokens) -> El {
    segment(bar).child(controls_row(state, bar, bar.segment))
}

/// The tray and clock segment.
fn tray_segment(state: &BarState, bar: &BarTokens) -> El {
    segment(bar)
        .px(tokens::BAR_TRAY_PADDING)
        .child(tray_row(state, bar, bar.segment))
}
