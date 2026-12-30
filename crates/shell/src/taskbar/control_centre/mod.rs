//! The Quick Settings panel above the right island.
//!
//! Every theme paints one shared parity framework from the panel's tokens: a
//! two-column by three-row grid of six 64 DIP feature tiles, each with a 40 DIP
//! round icon action and, on Wi-Fi and Bluetooth, a 14 DIP chevron. Expanding
//! a detail tile shows an inline detail card inside the same panel, replacing
//! the content below the tiles; the card's rows are 30 DIP with five visible
//! before scrolling and expand on the detail spring token. The collapsed root
//! keeps the media card, sliders, status strip and footer below the tiles. No
//! body matches on a theme or icon set: every colour, size and gap comes from
//! PanelTokens, BarTokens or the shared token set.

use openotch_platform::radios::RadioSnapshot;
use openotch_ui::rune::{El, Key, ScrollSpec, Transition, Tx, col};
use openotch_ui::theme::{BarTokens, PanelTokens, QuickTokens};

use super::BarState;
use super::panels::PanelRoom;

mod bluetooth;
mod compact;
mod features;
#[cfg(test)]
mod features_tests;
mod footer;
mod haze;
mod media;
mod sliders;
mod status;
mod tiles;
mod wifi;

pub use bluetooth::BluetoothFocus;
pub use features::{
    QuickFeature, RadioEffects, RadioKind, RadioPending, RadioPendingEvent, RadioTarget,
};
#[cfg(test)]
pub(super) use sliders::drag_percent;
pub use wifi::{WifiConnecting, WifiFocus, WifiPasswordUi};

/// Which Quick Settings detail card is expanded, if any.
///
/// `Root` is the collapsed state: the six-tile grid plus the root content
/// (status strip, media, sliders and footer). `Wifi` and `Bluetooth` keep the
/// tiles visible and replace the content below them with the matching inline
/// detail card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum QuickPage {
    /// The collapsed root: tile grid and the root content below it.
    #[default]
    Root,
    /// The inline Wi-Fi detail card expanded below the tile grid.
    Wifi,
    /// The inline Bluetooth detail card expanded below the tile grid.
    Bluetooth,
}

/// The control-centre body for one panel value and panel width.
pub(super) fn control_centre(state: &BarState, bar: &BarTokens, panel_width: f32) -> El {
    let panel = state.tokens().panel();
    body(state, bar, &panel, panel_width)
}

/// The shared parity Quick Settings body: tile grid plus either the root
/// content or the expanded inline detail card. A theme with a compact control
/// card token set paints the floating Material card instead.
pub(super) fn body(state: &BarState, bar: &BarTokens, panel: &PanelTokens, panel_width: f32) -> El {
    if let Some(card) = panel.quick.card.as_ref() {
        return compact::body(state, bar, panel, card);
    }
    let body = body_core(state, bar, panel, panel_width);
    if haze::is_haze(panel) {
        return haze::frame(
            panel,
            body,
            state.native_glass_available(),
            state.fixture_glass(),
        );
    }
    body
}

/// The shared quick-settings body without the Haze glass frame.
fn body_core(state: &BarState, bar: &BarTokens, panel: &PanelTokens, panel_width: f32) -> El {
    let quick = &panel.quick;
    let mut body = col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .key("control-body")
        .gap(quick.row_gap)
        .scroll(ScrollSpec::default());
    if quick.tile_h > 0.0 && quick.grid_rows > 0 && quick.columns > 0 {
        body = body.child(tiles::tiles(state, bar, panel));
    }
    match state.quick_page {
        QuickPage::Root => body = body.child(root_content(state, bar, panel, panel_width)),
        QuickPage::Wifi => {
            body = body.child(inline_card(
                panel,
                "wifi-detail",
                wifi::card(state, bar, panel),
            ));
        }
        QuickPage::Bluetooth => {
            body = body.child(inline_card(
                panel,
                "bluetooth-detail",
                bluetooth::card(state, bar, panel),
            ));
        }
    }
    body
}

/// The control-centre height for one panel value and runtime room.
///
/// The natural height is the panel padding (plus the filled rim where the
/// shell paints one), the 2x3 tile grid and either the root content or the
/// expanded inline card height. It clamps to the runtime room; the body
/// scrolls when the root or card is taller than the room, never below the
/// Start minimum.
pub(super) fn panel_height(state: &BarState, panel: &PanelTokens, room: PanelRoom) -> f32 {
    if let Some(card) = panel.quick.card.as_ref() {
        return compact::panel_height(state, panel, card, room);
    }
    let natural = match state.quick_page {
        QuickPage::Root => root_height(panel),
        QuickPage::Wifi => detail_height(panel, wifi::card_height(state, panel)),
        QuickPage::Bluetooth => detail_height(panel, bluetooth::card_height(state, panel)),
    };
    natural.min(room.height.max(panel.start_min_height))
}

/// Handle one root-preview key while an inline detail card is expanded.
///
/// Up/Left and Down/Right move the visible focus cursor through the card's
/// targets, Enter and Space activate it. Esc layering lives in `input.rs` so
/// the first Esc collapses the detail card and the second closes Quick
/// Settings.
pub(super) fn page_key(state: &mut BarState, key: &Key, tx: &mut Tx) -> bool {
    match state.quick_page {
        QuickPage::Wifi => wifi::key(state, key, tx),
        QuickPage::Bluetooth => bluetooth::key(state, key, tx),
        QuickPage::Root => false,
    }
}

/// Collapse the expanded detail card and return focus to its tile.
pub(super) fn collapse_detail(state: &mut BarState, tx: &mut Tx) {
    let tile_key = match state.quick_page {
        QuickPage::Wifi => Some(QuickFeature::Wifi.key()),
        QuickPage::Bluetooth => Some(QuickFeature::Bluetooth.key()),
        QuickPage::Root => None,
    };
    if state.quick_page == QuickPage::Wifi {
        wifi::stop_watching(state);
    }
    if state.quick_page == QuickPage::Bluetooth {
        bluetooth::stop_watching(state);
    }
    state.quick_page = QuickPage::Root;
    state.wifi_focus = None;
    state.bluetooth_focus = None;
    if let Some(key) = tile_key {
        tx.focus_when_shown(key, false);
    }
}

/// Stop the Wi-Fi watcher and clear the password editor when a panel closes.
pub(super) fn stop_wifi_watch(state: &mut BarState) {
    wifi::stop_watching(state);
}

/// Stop the Bluetooth watcher when the panel closes, hides or switches away.
pub(super) fn stop_bluetooth_watch(state: &mut BarState) {
    bluetooth::stop_watching(state);
}

/// Apply one Bluetooth snapshot through the card's stale-focus guard.
pub(super) fn bluetooth_snapshot(
    state: &mut BarState,
    snapshot: openotch_platform::bluetooth::BluetoothSnapshot,
) -> bool {
    bluetooth::apply_snapshot(state, snapshot)
}

/// Apply one Wi-Fi snapshot through the card's password/connecting guards.
pub(super) fn wifi_snapshot(
    state: &mut BarState,
    snapshot: openotch_platform::wifi::WifiSnapshot,
) -> bool {
    wifi::apply_snapshot(state, snapshot)
}

/// Apply one radio snapshot through the optimistic radio state machine.
pub(super) fn radio_snapshot(state: &mut BarState, snapshot: RadioSnapshot) -> bool {
    features::apply_radio_snapshot(state, snapshot)
}

/// Roll back a pending optimistic radio or connecting note once its deadline passes.
pub(super) fn poll(state: &mut BarState, now: f64) -> bool {
    let mut changed = features::poll_radio_pending(state, now);
    if state
        .wifi_connecting
        .as_ref()
        .is_some_and(|connecting| !now.is_finite() || now >= connecting.deadline)
    {
        state.wifi_connecting = None;
        // The bounded display also drops a stale connecting SSID stamped by the
        // last worker snapshot; the next refresh carries the honest state.
        let _ = state.tray.wifi.connecting.take();
        changed = true;
    }
    changed
}

/// The panel chrome height: padding plus the filled outer rim when painted.
fn frame_height(panel: &PanelTokens) -> f32 {
    let rim = if matches!(panel.rim_style, openotch_ui::theme::RimStyle::FilledPlate) {
        panel.rim * 2.0
    } else {
        0.0
    };
    panel.padding * 2.0 + rim
}

/// The 2x3 tile grid height in points.
pub(super) fn grid_height(quick: &QuickTokens) -> f32 {
    if quick.grid_rows == 0 || quick.tile_h <= 0.0 {
        return 0.0;
    }
    let rows = quick.grid_rows as f32;
    rows * quick.tile_h + (rows - 1.0) * quick.tile_gap
}

/// The natural height of the expanded detail state: frame, grid, one gap and
/// the inline card content.
fn detail_height(panel: &PanelTokens, card: f32) -> f32 {
    let quick = &panel.quick;
    let grid = grid_height(quick);
    let gap = if grid > 0.0 { quick.row_gap } else { 0.0 };
    frame_height(panel) + grid + gap + card
}

/// The natural height of the collapsed root: frame, tile grid and root sections.
fn root_height(panel: &PanelTokens) -> f32 {
    let quick = &panel.quick;
    let mut height = 0.0;
    let mut sections = 0usize;
    let mut add = |value: f32| {
        if value > 0.0 {
            height += value;
            sections += 1;
        }
    };
    add(grid_height(quick));
    if quick.combine_battery_gear {
        add(panel.media.card_h);
        add(quick.slider_row);
        add(quick.slider_row);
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
        add(quick.status_row);
    }
    let gaps = sections.saturating_sub(1) as f32 * quick.row_gap;
    frame_height(panel) + height + gaps
}

/// The root content below the tiles in token section order.
fn root_content(state: &BarState, bar: &BarTokens, panel: &PanelTokens, panel_width: f32) -> El {
    let quick = &panel.quick;
    let mut content = col()
        .w_full()
        .min_h(0.0)
        .key("control-root-content")
        .gap(quick.row_gap);
    if quick.combine_battery_gear {
        if panel.media.card_h > 0.0 {
            content = content.child(media::media_card(state, bar, panel));
        }
        if quick.slider_row > 0.0 {
            content = content
                .child(sliders::volume_slider(state, bar, panel, panel_width))
                .child(sliders::brightness_slider(state, bar, panel, panel_width));
        }
        if status::shown(panel) {
            content = content.child(status::status_strip(state, bar, panel));
        }
    } else {
        if status::shown(panel) {
            content = content.child(status::status_strip(state, bar, panel));
        }
        if panel.media.card_h > 0.0 {
            content = content.child(media::media_card(state, bar, panel));
        }
        if quick.slider_row > 0.0 {
            content = content
                .child(sliders::volume_slider(state, bar, panel, panel_width))
                .child(sliders::brightness_slider(state, bar, panel, panel_width));
        }
        if quick.status_row > 0.0 {
            content = content.child(footer::status_row(state, bar, panel));
        }
    }
    content
}

/// The shared inline detail-card container inside the same panel.
///
/// The card replaces the content below the tiles, mounts with the detail
/// spring token and keeps its own scrolling list at five visible rows.
fn inline_card(panel: &PanelTokens, key: &'static str, content: El) -> El {
    let quick = &panel.quick;
    col()
        .w_full()
        .min_h(0.0)
        .key(key)
        .motion(quick.detail_spring)
        .transition(Transition::opacity())
        .transition_motion(quick.detail_spring, quick.detail_spring)
        .child(content)
}
