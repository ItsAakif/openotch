//! The iOS bar: two separate floating glass pills.
//!
//! The apps pill holds pinned-then-running targets; the tray pill holds the
//! Start affordance, the AM/PM clock with its date and the Search affordance.
//! The glass is a solid tint plus a 1 pt bone rim, never a fake blur.

use openotch_ui::rune::{Color, El, ScrollSpec, el, row, text};
use openotch_ui::theme::BarTokens;
use openotch_ui::tokens;

use super::super::BarState;
use super::{
    app_button, controls_row, entry, glass_body, ordered, program_icon, roster_empty, roster_note,
    tray_row,
};

/// The three-pill iOS body: controls, app dock, tray.
pub(super) fn body(state: &BarState, bar: &BarTokens, acrylic: bool) -> El {
    let fill = glass_body(bar, acrylic);
    row()
        .gap(bar.gap)
        .items_center()
        .child(pill(fill, bar.height).child(controls_row(state, bar, bar.segment)))
        .child(apps_pill(state, bar, fill))
        .child(pill(fill, bar.height).child(tray_row(state, bar, bar.segment)))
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
