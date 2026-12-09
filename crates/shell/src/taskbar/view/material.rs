//! The Material bar: one full-width tonal bar with three nested pills.
//!
//! Left is the system pill (Start and Search), centre is the app pill and right
//! is the tray. The active app carries a short accent underline; every target
//! is a 40 pt square inside the 52 pt body.

use openotch_ui::rune::{El, ScrollSpec, el, row, text};
use openotch_ui::theme::BarTokens;
use openotch_ui::tokens;

use super::super::BarState;
use super::{
    app_button, controls_row, entry, ordered, program_icon, roster_empty, roster_note, tray_row,
    underline, windows_row,
};

/// The Material body: three tonal pills on the desktop, never one black plate.
pub(super) fn body(state: &BarState, bar: &BarTokens) -> El {
    row()
        .w_full()
        .h(bar.height)
        .px(bar.padding)
        .items_center()
        .child(windows_row(
            system_pill(state, bar),
            apps_pill(state, bar),
            tray_pill(state, bar),
            bar.padding,
        ))
}

/// A nested pill surface.
fn pill(bar: &BarTokens) -> El {
    row()
        .h_full()
        .radius(tokens::BAR_MATERIAL_SEGMENT_RADIUS)
        .fill(bar.segment)
        .items_center()
}

/// The left system pill: Start, Search and Task View.
fn system_pill(state: &BarState, bar: &BarTokens) -> El {
    pill(bar)
        .px(tokens::BAR_NESTED_PADDING)
        .child(controls_row(state, bar, bar.hover))
}

/// The centre app pill, pinned-first and horizontally scrollable.
fn apps_pill(state: &BarState, bar: &BarTokens) -> El {
    let mut strip = row().gap(tokens::BAR_ITEM_GAP).items_center();
    if roster_empty(state) {
        strip = strip.child(
            text(roster_note(state))
                .font(bar.label_text)
                .color(bar.text_secondary)
                .truncate(),
        );
    } else {
        let active = super::active(state);
        let mut previous_pinned = None;
        for index in ordered(state) {
            let Some(entry) = entry(state, index) else {
                continue;
            };
            if previous_pinned.is_some_and(|pinned| pinned != entry.pinned) {
                strip = strip.child(
                    el().w(tokens::BAR_DIVIDER_WIDTH)
                        .h(tokens::BAR_PINNED_DIVIDER_HEIGHT)
                        .radius(tokens::BAR_DIVIDER_WIDTH / 2.0)
                        .fill(bar.rim),
                );
            }
            previous_pinned = Some(entry.pinned);
            // Material keeps the colour icon on a tonal squircle tile; the
            // accent-derived wash is what separates it from iOS's bare icon.
            let mut tile = el()
                .size(bar.tile_size, bar.tile_size)
                .radius(bar.tile_radius)
                .fill(bar.accent.alpha(tokens::CHIP_TINT_ALPHA))
                .center()
                .child(program_icon(state, index, entry, bar));
            if active == Some(index) {
                tile = tile.child(underline(bar.accent).absolute(
                    (bar.tile_size - tokens::BAR_UNDERLINE_WIDTH) / 2.0,
                    bar.tile_size - tokens::BAR_UNDERLINE_HEIGHT - tokens::BAR_UNDERLINE_INSET,
                ));
            }
            strip = strip.child(app_button(state, index, entry, bar, tile));
        }
    }
    pill(bar)
        .max_w(tokens::BAR_APPS_MAX_WIDTH)
        .min_w(0.0)
        .px(tokens::BAR_NESTED_PADDING)
        .gap(tokens::BAR_ITEM_GAP)
        .clip_soft(0.0)
        .child(strip)
        .scroll(ScrollSpec::default())
        .scroll_x()
}

/// The right tray pill: Wi-Fi, volume, battery, notifications, clock and date.
fn tray_pill(state: &BarState, bar: &BarTokens) -> El {
    pill(bar)
        .px(tokens::BAR_TRAY_PADDING)
        .child(tray_row(state, bar, bar.segment))
}
