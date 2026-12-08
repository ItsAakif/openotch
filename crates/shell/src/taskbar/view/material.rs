//! The Material bar: one full-width tonal bar with three nested pills.
//!
//! Left is the system pill (Start and Search), centre is the app pill and right
//! is the tray. The active app carries a short accent underline; every target
//! is a 40 pt square inside the 52 pt body.

use openotch_ui::rune::{El, ScrollSpec, el, row, text};
use openotch_ui::theme::BarTokens;
use openotch_ui::tokens;

use super::super::{BarState, ShellAction};
use super::{
    app_button, clock_column, entry, ordered, program_icon, roster_empty, roster_note,
    system_glyphs, system_target, underline,
};

/// The Material body.
pub(super) fn body(state: &BarState, bar: &BarTokens) -> El {
    row()
        .w(bar.width)
        .h(bar.height)
        .radius(bar.radius)
        .fill(bar.body)
        .border_gradient(
            tokens::PANEL_EDGE_WIDTH,
            tokens::PANEL_EDGE_TOP,
            tokens::PANEL_EDGE_BOTTOM,
        )
        .box_shadow(bar.shadow)
        .px(bar.padding)
        .gap(bar.padding)
        .items_center()
        .child(system_pill(state, bar))
        .child(apps_pill(state, bar))
        .child(tray_pill(state, bar))
}

/// A nested pill surface.
fn pill(bar: &BarTokens) -> El {
    row()
        .h_full()
        .radius(tokens::BAR_MATERIAL_SEGMENT_RADIUS)
        .fill(bar.segment)
        .items_center()
}

/// The left system pill.
fn system_pill(state: &BarState, bar: &BarTokens) -> El {
    let (start, search) = system_glyphs(state.theme);
    pill(bar)
        .px(tokens::BAR_NESTED_PADDING)
        .gap(tokens::BAR_ITEM_GAP)
        .child(system_target(
            bar,
            bar.hover,
            start,
            "Start apps",
            ShellAction::Start,
        ))
        .child(system_target(
            bar,
            bar.hover,
            search,
            "Search files",
            ShellAction::Search,
        ))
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
            let mut tile = el()
                .size(bar.tile_size, bar.tile_size)
                .radius(bar.tile_radius)
                .fill(bar.chip)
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
        .grow(1.0)
        .min_w(0.0)
        .px(tokens::BAR_NESTED_PADDING)
        .gap(tokens::BAR_ITEM_GAP)
        .clip_soft(0.0)
        .child(strip)
        .scroll(ScrollSpec::default())
        .scroll_x()
}

/// The right tray pill: clock and date on the tonal surface.
fn tray_pill(state: &BarState, bar: &BarTokens) -> El {
    pill(bar)
        .px(tokens::BAR_TRAY_PADDING)
        .gap(tokens::BAR_TRAY_GAP)
        .child(clock_column(state, bar, false))
}
