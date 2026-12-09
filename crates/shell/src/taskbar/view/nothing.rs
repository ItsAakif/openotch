//! The Nothing bar: individual black chips with white monochrome glyphs.
//!
//! No shared body: every chip is its own near-black target. App chips carry a
//! white monogram (the reference is monochrome, so program icons are not
//! painted) and the live app carries the single red dot. Red never appears as
//! decoration.

use openotch_ui::rune::{El, ScrollSpec, el, row, text};
use openotch_ui::theme::BarTokens;
use openotch_ui::tokens;

use super::super::BarState;
use super::{
    active, app_button, controls_row, entry, live_dot, ordered, program_icon, roster_empty,
    roster_note, tray_row, windows_row,
};

/// The Nothing body: controls, the app dock, then one tray chip.
pub(super) fn body(state: &BarState, bar: &BarTokens) -> El {
    row()
        .w_full()
        .h(bar.height)
        .items_center()
        .child(windows_row(
            controls_row(state, bar, bar.chip),
            apps_strip(state, bar),
            el().h(bar.tile_size)
                .radius(bar.tile_radius)
                .fill(bar.chip)
                .px(tokens::BAR_TRAY_PADDING)
                .center()
                .child(tray_row(state, bar, bar.chip)),
            tokens::BAR_ITEM_GAP,
        ))
}

/// The app chips, pinned-first and horizontally scrollable.
fn apps_strip(state: &BarState, bar: &BarTokens) -> El {
    let mut strip = row().gap(tokens::BAR_ITEM_GAP).items_center();
    if roster_empty(state) {
        strip = strip.child(
            text(roster_note(state))
                .font(bar.label_text)
                .color(bar.text_secondary)
                .truncate(),
        );
    } else {
        let active = active(state);
        for index in ordered(state) {
            let Some(entry) = entry(state, index) else {
                continue;
            };
            let mut chip = row()
                .h(bar.tile_size)
                .radius(bar.tile_radius)
                .fill(bar.chip)
                .px(tokens::BAR_TRAY_PADDING)
                .gap(tokens::BAR_LABEL_GAP)
                .items_center()
                .child(program_icon(state, index, entry, bar));
            if active == Some(index) {
                chip = chip.child(live_dot(bar));
            }
            strip = strip.child(app_button(state, index, entry, bar, chip));
        }
    }
    row()
        .max_w(tokens::BAR_APPS_MAX_WIDTH)
        .min_w(0.0)
        .clip_soft(0.0)
        .child(strip)
        .scroll(ScrollSpec::default())
        .scroll_x()
}
