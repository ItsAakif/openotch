//! The Haze bar: one floating near-black pill in three segments.
//!
//! The left segment holds coloured app tiles with a short accent underline and
//! a running-state dot; the middle is the date and clock; the right is the
//! system affordances. A static grain layer sits under the content and never
//! animates.

use openotch_ui::rune::{El, ScrollSpec, col, el, row, text};
use openotch_ui::theme::BarTokens;
use openotch_ui::{grain, tokens};

use super::super::{BarState, ShellAction};
use super::{
    active, app_button, clock_column, entry, live_dot, ordered, program_icon, roster_empty,
    roster_note, system_glyphs, system_target, underline,
};

/// The Haze body.
pub(super) fn body(state: &BarState, bar: &BarTokens) -> El {
    let mut body = row()
        .h(bar.height)
        .radius(bar.radius)
        .fill(bar.body)
        .border(tokens::BAR_GLASS_RIM_WIDTH, bar.rim)
        .box_shadow(bar.shadow)
        .px(bar.padding)
        .gap(bar.gap)
        .items_center()
        .clip_rounded(bar.radius);
    if bar.grain {
        body = body.child(grain::grain_layer().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)));
    }
    body.child(apps_segment(state, bar))
        .child(divider(bar))
        .child(clock_segment(state, bar))
        .child(divider(bar))
        .child(system_segment(state, bar))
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

/// The coloured app tiles.
fn apps_segment(state: &BarState, bar: &BarTokens) -> El {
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
            let tint = bar.tile_tints[index % bar.tile_tints.len()];
            let mut tile = el()
                .size(bar.tile_size, bar.tile_size)
                .radius(bar.tile_radius)
                .fill(tint.alpha(tokens::BAR_HAZE_TILE_TINT))
                .center()
                .child(program_icon(state, index, entry, bar));
            if active == Some(index) {
                tile = tile.child(underline(bar.accent).absolute(
                    (bar.tile_size - tokens::BAR_UNDERLINE_WIDTH) / 2.0,
                    bar.tile_size - tokens::BAR_UNDERLINE_HEIGHT - tokens::BAR_UNDERLINE_INSET,
                ));
            }
            let mut cell = col()
                .gap(tokens::BAR_LABEL_GAP)
                .items_center()
                .child(app_button(state, index, entry, bar, tile));
            if entry.running {
                cell = cell.child(live_dot(bar));
            }
            strip = strip.child(cell);
        }
    }
    segment(bar)
        .max_w(tokens::BAR_APPS_MAX_WIDTH)
        .min_w(0.0)
        .clip_soft(0.0)
        .child(strip)
        .scroll(ScrollSpec::default())
        .scroll_x()
}

/// The date and clock segment.
fn clock_segment(state: &BarState, bar: &BarTokens) -> El {
    segment(bar)
        .px(tokens::BAR_TRAY_PADDING)
        .gap(tokens::BAR_TRAY_GAP)
        .child(clock_column(state, bar, false))
}

/// The Start and Search segment.
fn system_segment(state: &BarState, bar: &BarTokens) -> El {
    let (start, search) = system_glyphs(state.theme);
    segment(bar)
        .gap(tokens::BAR_ITEM_GAP)
        .child(system_target(
            bar,
            bar.segment,
            start,
            "Start apps",
            ShellAction::Start,
        ))
        .child(system_target(
            bar,
            bar.segment,
            search,
            "Search files",
            ShellAction::Search,
        ))
}
