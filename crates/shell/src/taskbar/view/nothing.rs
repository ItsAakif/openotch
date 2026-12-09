//! The Nothing bar: individual black chips with white monochrome glyphs.
//!
//! `Centered` keeps Start, Search and the app chips in one centred run;
//! `Split` puts the controls at the leading edge. The tray chip is flush right.
//! App chips use the shared 44 x 48 Windows button and a monochrome monogram.

use openotch_ui::rune::{El, el, row};
use openotch_ui::theme::BarTokens;
use openotch_ui::tokens;

use crate::config::TaskbarLayout;

use super::super::BarState;
use super::{app_strip, controls_row, tray_row, windows_row};

/// The Nothing body: controls, the app dock, then one tray chip.
pub(super) fn body(state: &BarState, bar: &BarTokens) -> El {
    let controls = controls_row(state, bar, bar.chip);
    let apps = app_strip(state, bar);
    let tray = el()
        .h(bar.height)
        .radius(bar.tile_radius)
        .fill(bar.chip)
        .px(tokens::BAR_TRAY_PADDING)
        .center()
        .child(tray_row(state, bar, bar.chip));
    let (left, center) = match state.layout {
        TaskbarLayout::Centered => (
            row(),
            row()
                .items_center()
                .gap(tokens::BAR_APP_GAP)
                .child(controls)
                .child(apps),
        ),
        TaskbarLayout::Split => (controls, apps),
    };
    row()
        .w_full()
        .h(bar.height)
        .items_center()
        .child(windows_row(left, center, tray, tokens::BAR_ITEM_GAP))
}
