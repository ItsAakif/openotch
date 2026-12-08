//! The Nothing bar: individual black chips with white monochrome glyphs.
//!
//! No shared body: every chip is its own near-black target. App chips carry a
//! white monogram (the reference is monochrome, so program icons are not
//! painted) and the live app carries the single red dot. Red never appears as
//! decoration.

use openotch_ui::rune::{El, Icon, ScrollSpec, el, icon, row, text};
use openotch_ui::theme::BarTokens;
use openotch_ui::tokens;

use super::super::{BarState, ShellAction};
use super::{
    active, app_button, clock_column, entry, live_dot, ordered, program_icon, roster_empty,
    roster_note, system_glyphs,
};

/// The Nothing body: a row of independent chips.
pub(super) fn body(state: &BarState, bar: &BarTokens) -> El {
    let (start, search) = system_glyphs(state.theme);
    let mut row = row()
        .h(bar.height)
        .gap(tokens::BAR_ITEM_GAP)
        .items_center()
        .child(system_chip(bar, start, "Start apps", ShellAction::Start));
    row = row.child(apps_strip(state, bar));
    row.child(clock_chip(state, bar)).child(system_chip(
        bar,
        search,
        "Search files",
        ShellAction::Search,
    ))
}

/// One 36 x 32 black system chip.
fn system_chip(
    bar: &BarTokens,
    glyph: &'static Icon,
    label: &'static str,
    action: ShellAction,
) -> El {
    el().w(tokens::BAR_SYSTEM_TARGET)
        .h(bar.tile_size)
        .key(if action == ShellAction::Start {
            "bar-start"
        } else {
            "bar-search"
        })
        .radius(bar.tile_radius)
        .fill(bar.chip)
        .hit()
        .center()
        .role("button")
        .label_static(label)
        .focusable(true)
        .hover(bar.hover)
        .press_scale(tokens::PRESS_SCALE)
        .on_press(move |s: &mut BarState| request(s, action))
        .child(icon(glyph, tokens::BAR_SYSTEM_GLYPH).color(bar.text))
}

/// Ask the native shell worker for one action, or name why it is unavailable.
fn request(state: &mut BarState, action: ShellAction) {
    match &state.shell_tx {
        Some(shell_tx) => {
            if shell_tx.send(action).is_err() {
                state.notice = Some(String::from("The shell action worker has stopped"));
            }
        }
        None => {
            state.notice = Some(String::from(
                "The native shell action is unavailable in this run",
            ));
        }
    }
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

/// The clock and date chip.
fn clock_chip(state: &BarState, bar: &BarTokens) -> El {
    el().h(bar.tile_size)
        .radius(bar.tile_radius)
        .fill(bar.chip)
        .px(tokens::BAR_TRAY_PADDING)
        .center()
        .child(clock_column(state, bar, false))
}
