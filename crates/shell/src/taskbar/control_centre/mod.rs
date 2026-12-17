//! The Quick Settings panel above the right island.
//!
//! Every theme paints the token-driven stacked body from the panel's Quick,
//! Media and shared tokens. It supports connectivity rows or a filled grid,
//! step or drag sliders, optional toggles, an optional status row and a
//! combined battery/gear row. No body matches on a theme or icon set: every
//! colour, size and gap is read from PanelTokens, BarTokens or the shared icon
//! catalogue.

use openotch_ui::rune::{El, Key, ScrollSpec, Tx, col, el};
use openotch_ui::theme::{BarTokens, PanelTokens};

use super::BarState;
use super::panels::PanelRoom;

mod bluetooth;
mod footer;
mod media;
mod sliders;
mod status;
mod tiles;
mod toggles;
mod wifi;

pub use bluetooth::BluetoothFocus;
#[cfg(test)]
pub(super) use sliders::drag_percent;
pub use wifi::WifiFocus;

/// Which page the Quick Settings panel shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum QuickPage {
    /// The root quick-settings layout: tiles, media, sliders, toggles and status.
    #[default]
    Root,
    /// The Wi-Fi device page.
    Wifi,
    /// The Bluetooth device page.
    Bluetooth,
}

/// The control-centre body for one panel value and panel width.
///
/// Every theme reads its own panel tokens and fits the height returned by
/// [`panel_height`]. The root page paints the stacked quick-settings layout;
/// the Wi-Fi and Bluetooth pages paint their header, radio toggle, device list
/// and footer actions.
pub(super) fn control_centre(state: &BarState, bar: &BarTokens, panel_width: f32) -> El {
    let panel = state.tokens().panel();
    body(state, bar, &panel, panel_width)
}

/// The control-centre page body for an explicit token set.
///
/// The production path passes the state's panel tokens; tests override the
/// token set for one theme without changing the dispatch.
pub(super) fn body(state: &BarState, bar: &BarTokens, panel: &PanelTokens, panel_width: f32) -> El {
    match state.quick_page {
        QuickPage::Wifi => wifi::page(state, bar, panel),
        QuickPage::Bluetooth => bluetooth::page(state, bar, panel),
        QuickPage::Root => stacked(state, bar, panel, panel_width),
    }
}

/// The control-centre height for one panel value and runtime room.
///
/// The root formula sums only the visible token sections and their row gaps:
/// padding, optional header, tile rows, media, two sliders, optional toggles,
/// battery and status rows. `combine_battery_gear` folds battery and gear
/// into one row and drops the date status row. That gives iOS 452, Material
/// 412, Nothing 416 and Haze 460 before the room clamp. The Wi-Fi and Bluetooth
/// pages follow their own content height (header, toggle, list and actions) and
/// scroll their list when clamped. The result clamps to the room, never below
/// the Start minimum.
pub(super) fn panel_height(state: &BarState, panel: &PanelTokens, room: PanelRoom) -> f32 {
    let natural = match state.quick_page {
        QuickPage::Wifi => wifi::page_height(state, panel),
        QuickPage::Bluetooth => bluetooth::page_height(state, panel),
        QuickPage::Root => stacked_height(panel),
    };
    natural.min(room.height.max(panel.start_min_height))
}

/// Root-preview key handling for the active Quick Settings page.
///
/// Returns `true` when the page consumed the key. Esc is handled by the root
/// preview itself so the page -> root -> close sequence stays one module deep.
pub(super) fn page_key(state: &mut BarState, key: &Key, tx: &mut Tx) -> bool {
    match state.quick_page {
        QuickPage::Wifi => wifi::key(state, key, tx),
        QuickPage::Bluetooth => bluetooth::key(state, key, tx),
        QuickPage::Root => false,
    }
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
        if status::shown(panel) {
            add(quick.status_strip_h);
        }
    } else {
        if status::shown(panel) {
            add(quick.status_strip_h);
        }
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
        .min_h(0.0)
        .gap(quick.row_gap)
        .scroll(ScrollSpec::default());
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
        if status::shown(panel) {
            body = body.child(status::status_strip(state, bar, panel));
        }
    } else {
        if status::shown(panel) {
            body = body.child(status::status_strip(state, bar, panel));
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
