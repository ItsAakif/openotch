//! The Quick Settings panel above the right island.
//!
//! Token capability chooses the anatomy: `quick.toggle_rows > 0` paints the
//! stacked full-panel layout from the panel's Quick, Media and shared tokens
//! (two connectivity tiles, battery, media card, two slider rows, nine toggles
//! and the status row); zero keeps the flat Material legacy body verbatim until
//! F10. No body matches on a theme or icon set: every colour, size and gap is
//! read from PanelTokens, BarTokens or the shared icon catalogue.

use openotch_ui::rune::{El, Key, KeyEvent, Tx, col};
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
/// Material's `quick.toggle_rows == 0` dispatch keeps its legacy body
/// byte-identical; every stacked theme reads its own panel tokens and fits the
/// height returned by [`panel_height`].
pub(super) fn control_centre(
    state: &BarState,
    bar: &BarTokens,
    panel_width: f32,
    room: PanelRoom,
) -> El {
    let panel = state.tokens().panel();
    if panel.quick.toggle_rows > 0.0 {
        stacked(state, bar, &panel, panel_width)
    } else {
        legacy::control_centre(state, bar, panel_width, room)
    }
}

/// The control-centre height for one panel value and runtime room.
///
/// The legacy Material formula (384 pt) is unchanged until F10. The stacked
/// formula sums the measured rows and six gaps: two paddings, header, tile,
/// battery, media, both sliders, toggles, status and six panel gaps. That gives
/// iOS 452, Nothing 404 (its gap-8 arithmetic; N3 tunes the 416 token) and
/// Haze 460. The result clamps to the room, never below the Start minimum like
/// Start's own planner.
pub(super) fn panel_height(panel: &PanelTokens, room: PanelRoom) -> f32 {
    if panel.quick.toggle_rows <= 0.0 {
        return legacy::panel_height(panel, room);
    }
    let height = panel.padding * 2.0
        + panel.quick.header
        + panel.quick.tile_h
        + panel.quick.battery_row
        + panel.media.card_h
        + panel.quick.slider_row * 2.0
        + panel.quick.toggle_rows
        + panel.quick.status_row
        + panel.gap * 6.0;
    height.min(room.height.max(panel.start_min_height))
}

/// The stacked full-panel body: tiles, battery, media, sliders, toggles,
/// status row and six token gaps.
fn stacked(state: &BarState, bar: &BarTokens, panel: &PanelTokens, panel_width: f32) -> El {
    col()
        .w_full()
        .h_full()
        .gap(panel.gap)
        .on_escape(|s: &mut BarState, _tx| s.flyout.close())
        .child(tiles::tiles(state, bar, panel))
        .child(footer::battery_row(state, bar, panel))
        .child(media::media_card(state, bar, panel))
        .child(sliders::volume_slider(state, bar, panel, panel_width))
        .child(sliders::brightness_slider(state, bar, panel, panel_width))
        .child(toggles::toggles(state, bar, panel))
        .child(footer::status_row(state, bar, panel))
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
