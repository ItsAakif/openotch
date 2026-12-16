//! The Quick Settings panel above the right island.
//!
//! Token capability chooses the anatomy: `quick.stacked` paints the token-driven
//! stacked body from the panel's Quick, Media and shared tokens; false keeps the
//! flat Material legacy body verbatim until F10. The stacked body supports
//! connectivity rows or a filled grid, step or drag sliders, optional toggles,
//! an optional status row and a combined battery/gear row. No body matches on a
//! theme or icon set: every colour, size and gap is read from PanelTokens,
//! BarTokens or the shared icon catalogue.

use openotch_ui::rune::{El, Key, KeyEvent, Tx, col, el};
use openotch_ui::theme::{BarTokens, PanelTokens};

use super::BarState;
use super::panels::PanelRoom;

mod footer;
mod legacy;
mod media;
mod sliders;
mod tiles;
mod toggles;

#[cfg(test)]
pub(super) use legacy::slider_percent;

/// The control-centre body for the current token capability.
///
/// Material's `quick.stacked == false` dispatch keeps its legacy body
/// byte-identical; every stacked theme reads its own panel tokens and fits the
/// height returned by [`panel_height`].
pub(super) fn control_centre(
    state: &BarState,
    bar: &BarTokens,
    panel_width: f32,
    room: PanelRoom,
) -> El {
    let panel = state.tokens().panel();
    if panel.quick.stacked {
        stacked(state, bar, &panel, panel_width)
    } else {
        legacy::control_centre(state, bar, panel_width, room)
    }
}

/// The control-centre height for one panel value and runtime room.
///
/// The legacy Material formula (384 pt) is unchanged until F10. The stacked
/// formula sums only the visible token sections and their row gaps: padding,
/// optional header, tile rows, media, two sliders, optional toggles, battery
/// and status rows. `combine_battery_gear` folds battery and gear into one
/// row and drops the date status row. That gives iOS 452, Material 412,
/// Nothing 416 and Haze 460 before the room clamp. The result clamps to the
/// room, never below the Start minimum.
pub(super) fn panel_height(panel: &PanelTokens, room: PanelRoom) -> f32 {
    if !panel.quick.stacked {
        return legacy::panel_height(panel, room);
    }
    stacked_height(panel).min(room.height.max(panel.start_min_height))
}

/// The unclamped stacked body height from the visible token sections.
fn stacked_height(panel: &PanelTokens) -> f32 {
    let quick = &panel.quick;
    let mut height = 0.0;
    let mut sections = 0usize;
    let mut add = |value: f32| {
        if value > 0.0 {
            height += value;
            sections += 1;
        }
    };
    add(quick.header);
    if quick.tile_rows > 0 && quick.tile_h > 0.0 {
        let rows = quick.tile_rows as f32;
        add(rows * quick.tile_h + (quick.tile_rows - 1) as f32 * quick.tile_gap);
    }
    if quick.combine_battery_gear {
        add(panel.media.card_h);
        add(quick.slider_row);
        add(quick.slider_row);
        if toggles_shown(panel) {
            add(quick.toggle_rows);
        }
        add(quick.battery_row);
    } else {
        add(quick.battery_row);
        add(panel.media.card_h);
        add(quick.slider_row);
        add(quick.slider_row);
        if toggles_shown(panel) {
            add(quick.toggle_rows);
        }
        add(quick.status_row);
    }
    let gaps = sections.saturating_sub(1) as f32 * quick.row_gap;
    panel.padding * 2.0 + height + gaps
}

/// Whether the stacked body paints a toggle row.
fn toggles_shown(panel: &PanelTokens) -> bool {
    panel.quick.toggle_rows > 0.0 && panel.quick.toggle_count > 0
}

/// The stacked full-panel body in token section order.
pub(super) fn stacked(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    panel_width: f32,
) -> El {
    let quick = &panel.quick;
    let mut body = col()
        .w_full()
        .h_full()
        .gap(quick.row_gap)
        .on_escape(|s: &mut BarState, _tx| s.flyout.close());
    if quick.header > 0.0 {
        body = body.child(el().w_full().h(quick.header));
    }
    if quick.tile_rows > 0 && quick.tile_h > 0.0 {
        body = body.child(tiles::tiles(state, bar, panel));
    }
    if quick.combine_battery_gear {
        if panel.media.card_h > 0.0 {
            body = body.child(media::media_card(state, bar, panel));
        }
        if quick.slider_row > 0.0 {
            body = body
                .child(sliders::volume_slider(state, bar, panel, panel_width))
                .child(sliders::brightness_slider(state, bar, panel, panel_width));
        }
        if toggles_shown(panel) {
            body = body.child(toggles::toggles(state, bar, panel));
        }
        if quick.battery_row > 0.0 {
            body = body.child(footer::battery_gear_row(state, bar, panel));
        }
    } else {
        if quick.battery_row > 0.0 {
            body = body.child(footer::battery_row(state, bar, panel));
        }
        if panel.media.card_h > 0.0 {
            body = body.child(media::media_card(state, bar, panel));
        }
        if quick.slider_row > 0.0 {
            body = body
                .child(sliders::volume_slider(state, bar, panel, panel_width))
                .child(sliders::brightness_slider(state, bar, panel, panel_width));
        }
        if toggles_shown(panel) {
            body = body.child(toggles::toggles(state, bar, panel));
        }
        if quick.status_row > 0.0 {
            body = body.child(footer::status_row(state, bar, panel));
        }
    }
    body
}

/// Close the Quick Settings flyout when Escape reaches a focused target.
///
/// Every enabled hit target attaches this handler; disabled targets never take
/// focus, so Escape cannot reach them. No new state is added.
pub(super) fn close_on_escape(state: &mut BarState, event: &KeyEvent, _tx: &mut Tx) -> bool {
    if event.key == Key::Escape {
        state.flyout.close();
        true
    } else {
        false
    }
}
