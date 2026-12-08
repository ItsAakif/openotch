//! The iOS bar: two separate floating glass pills.
//!
//! The apps pill holds pinned-then-running targets; the tray pill holds the
//! Start affordance, the AM/PM clock with its date and the Search affordance.
//! The glass is a solid tint plus a 1 pt bone rim, never a fake blur.

use openotch_ui::rune::{Color, El, ScrollSpec, el, row, text};
use openotch_ui::theme::BarTokens;
use openotch_ui::tokens;

use super::super::{BarState, ShellAction};
use super::{
    app_button, clock_column, entry, glass_body, ordered, program_icon, roster_empty, roster_note,
    system_glyphs, system_target,
};

/// The two-pill iOS body.
pub(super) fn body(state: &BarState, bar: &BarTokens, acrylic: bool) -> El {
    let fill = glass_body(bar, acrylic);
    row()
        .gap(bar.gap)
        .items_center()
        .child(apps_pill(state, bar, fill))
        .child(tray_pill(state, bar, fill))
}

/// The apps capsule.
fn apps_pill(state: &BarState, bar: &BarTokens, fill: Color) -> El {
    let mut strip = row().gap(tokens::BAR_ITEM_GAP).items_center();
    if roster_empty(state) {
        strip = strip.child(
            text(roster_note(state))
                .font(bar.label_text)
                .color(bar.text_secondary)
                .truncate(),
        );
    } else {
        let mut previous_pinned = None;
        for index in ordered(state) {
            let Some(entry) = entry(state, index) else {
                continue;
            };
            if previous_pinned.is_some_and(|pinned| pinned != entry.pinned) {
                strip = strip.child(
                    el().w(tokens::BAR_GLASS_RIM_WIDTH)
                        .h(tokens::BAR_PINNED_DIVIDER_HEIGHT)
                        .radius(tokens::BAR_GLASS_RIM_WIDTH / 2.0)
                        .fill(bar.rim),
                );
            }
            previous_pinned = Some(entry.pinned);
            let tile = el()
                .size(bar.tile_size, bar.tile_size)
                .radius(bar.tile_radius)
                .fill(bar.segment)
                .center()
                .child(program_icon(state, index, entry, bar));
            strip = strip.child(app_button(state, index, entry, bar, tile));
        }
    }
    row()
        .h(bar.height)
        .max_w(tokens::BAR_APPS_MAX_WIDTH)
        .min_w(0.0)
        .radius(bar.radius)
        .fill(fill)
        .border(tokens::BAR_GLASS_RIM_WIDTH, tokens::BAR_GLASS_RIM)
        .box_shadow(bar.shadow)
        .px(tokens::BAR_PADDING)
        .gap(tokens::BAR_ITEM_GAP)
        .items_center()
        .clip_soft(0.0)
        .child(strip)
        .scroll(ScrollSpec::default())
        .scroll_x()
}

/// The tray capsule: Start, clock and date, Search.
fn tray_pill(state: &BarState, bar: &BarTokens, fill: Color) -> El {
    let (start, search) = system_glyphs(state.theme);
    row()
        .h(bar.height)
        .radius(bar.radius)
        .fill(fill)
        .border(tokens::BAR_GLASS_RIM_WIDTH, tokens::BAR_GLASS_RIM)
        .box_shadow(bar.shadow)
        .px(tokens::BAR_TRAY_PADDING)
        .gap(tokens::BAR_TRAY_GAP)
        .items_center()
        .child(system_target(
            bar,
            bar.segment,
            start,
            "Start apps",
            ShellAction::Start,
        ))
        .child(clock_column(state, bar, true))
        .child(system_target(
            bar,
            bar.segment,
            search,
            "Search files",
            ShellAction::Search,
        ))
}
