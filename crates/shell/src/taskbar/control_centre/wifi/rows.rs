//! Network row and signal-bar rendering for the inline Wi-Fi detail card.

use openotch_platform::wifi::{MAX_WIFI_NETWORKS, WifiNetwork};
use openotch_ui::icons;
use openotch_ui::rune::{El, Tx, col, el, icon, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens};
use openotch_ui::tokens;

use crate::taskbar::BarState;
use crate::taskbar::islands::request_wifi;
use crate::taskbar::model::{
    WifiRowAction, wifi_network_accessible_label, wifi_network_action, wifi_network_forgettable,
    wifi_network_label, wifi_network_note, wifi_network_show_lock, wifi_signal_bars,
};

use super::buttons::{ActionStyle, ButtonCopy, action_button};
use super::password::{password_block, password_block_height};
use super::{WifiFocus, activate_row};

/// Four normalized signal bar heights, shortest to tallest.
const SIGNAL_BAR_STEPS: [f32; 4] = [0.25, 0.5, 0.75, 1.0];

/// Whether one network row is currently connecting (optimistically or per snapshot).
pub(super) fn connecting_for(state: &BarState, ssid: &str) -> bool {
    state
        .wifi_connecting
        .as_ref()
        .is_some_and(|connecting| connecting.ssid == ssid)
        || state.tray.wifi.connecting.as_deref() == Some(ssid)
}

/// The scrollable network list capped to the visible row count.
pub(super) fn network_list(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let device = &panel.device;
    let quick = &panel.quick;
    let height = super::list_height(state, panel);
    let mut list = col()
        .w_full()
        .h(height)
        .min_h(0.0)
        .key("wifi-list")
        .gap(device.list_gap)
        .scroll(openotch_ui::rune::ScrollSpec::default());
    for (index, network) in state
        .tray
        .wifi
        .networks
        .iter()
        .take(MAX_WIFI_NETWORKS)
        .enumerate()
    {
        let password_here = state.wifi_password.open
            && !state.wifi_password.ssid.is_empty()
            && state.wifi_password.ssid == network.ssid;
        let item_height = if password_here {
            quick.detail_row + device.list_gap + password_block_height(state, panel)
        } else {
            quick.detail_row
        };
        let item_key = if password_here {
            format!("wifi-row-{index}-editing")
        } else {
            format!("wifi-row-{index}")
        };
        let mut item = col()
            .w_full()
            .h(item_height)
            .key(item_key)
            .gap(device.list_gap)
            .child(network_row(state, bar, panel, index, network));
        if password_here {
            item = item.child(password_block(state, bar, panel));
        }
        list = list.child(item);
    }
    list
}

/// One single-line 30 DIP network row: glyph, SSID, note, signal bars, lock and actions.
pub(super) fn network_row(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    index: usize,
    network: &WifiNetwork,
) -> El {
    let device = &panel.device;
    let quick = &panel.quick;
    let selected = state.wifi_focus == Some(WifiFocus::Network(index));
    let connecting = connecting_for(state, &network.ssid);
    let title = wifi_network_label(network);
    let note = wifi_network_note(network, connecting);
    let accessible = wifi_network_accessible_label(network, connecting);
    let action = wifi_network_action(network);
    let glyph = if network.connected {
        &icons::WIFI_FILLED
    } else {
        &icons::WIFI
    };
    let glyph_ink = if network.connected {
        device.active_ink
    } else {
        bar.text_secondary
    };
    let mut row_el = row()
        .w_full()
        .h(quick.detail_row)
        .key(format!("wifi-network-{index}"))
        .radius(device.row_radius)
        .px(device.row_padding)
        .gap(tokens::DEVICE_ROW_INNER_GAP)
        .items_center()
        .fill(if selected {
            panel.state_hover
        } else {
            tokens::TRANSPARENT
        })
        .hit()
        .role("button")
        .label(accessible.clone())
        .help(accessible)
        .focusable(true)
        .hover(panel.state_hover)
        .press_scale(tokens::PRESS_SCALE)
        .on_press_tx(move |s: &mut BarState, tx: &mut Tx| activate_row(s, index, tx))
        .child(icon(glyph, device.row_glyph).color(glyph_ink))
        .child(
            text(title)
                .font(device.row_title_text)
                .color(bar.text)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        );
    if !note.is_empty() {
        row_el = row_el.child(
            text(String::from(note))
                .key(format!("wifi-note-{index}"))
                .font(device.row_detail_text)
                .color(bar.text_secondary)
                .truncate(),
        );
    }
    if let Some(signal) = network.signal.filter(|_| !network.connected) {
        row_el = row_el.child(signal_bars(index, signal, bar, panel, false));
    }
    if wifi_network_show_lock(network) {
        row_el = row_el.child(
            icon(&icons::LOCK, device.lock_glyph)
                .key(format!("wifi-lock-{index}"))
                .color(bar.text_secondary),
        );
    }
    let ssid = network.ssid.trim().to_owned();
    let (caption, button_key, button_label, primary) = match &action {
        WifiRowAction::Disconnect => (
            "Disconnect",
            String::from("wifi-disconnect"),
            format!("Disconnect from {ssid}"),
            false,
        ),
        WifiRowAction::ConnectSaved { .. } => (
            "Connect",
            format!("wifi-connect-{index}"),
            format!("Connect to {ssid} using its saved profile"),
            true,
        ),
        WifiRowAction::ConnectOpen { .. } => (
            "Connect",
            format!("wifi-connect-{index}"),
            format!("Connect to {ssid}"),
            true,
        ),
        WifiRowAction::JoinPassword { .. } => (
            "Connect",
            format!("wifi-connect-{index}"),
            format!("Connect to {ssid} with a password"),
            true,
        ),
        WifiRowAction::OpenSettings => (
            "Settings",
            format!("wifi-connect-{index}"),
            format!("Join {ssid} in Windows Settings"),
            false,
        ),
    };
    let mut primary_button = action_button(
        bar,
        panel,
        ButtonCopy {
            key: button_key,
            caption,
            accessible: button_label,
            help: match &action {
                WifiRowAction::OpenSettings => {
                    String::from("Join this network in Windows Settings")
                }
                _ => format!("Act on {ssid}"),
            },
        },
        quick.detail_row,
        ActionStyle {
            primary,
            focused: false,
            compact: true,
        },
    );
    primary_button = primary_button.on_press_tx(move |s: &mut BarState, tx: &mut Tx| {
        activate_row(s, index, tx);
    });
    row_el = row_el.child(primary_button);
    if let Some(profile) = wifi_network_forgettable(network) {
        let profile = profile.to_owned();
        let forget = action_button(
            bar,
            panel,
            ButtonCopy {
                key: format!("wifi-forget-{index}"),
                caption: "Forget",
                accessible: format!("Forget {ssid}"),
                help: format!("Forget the saved profile for {ssid}"),
            },
            quick.detail_row,
            ActionStyle {
                primary: false,
                focused: false,
                compact: true,
            },
        )
        .on_press_tx(move |s: &mut BarState, tx: &mut Tx| {
            s.wifi_focus = Some(WifiFocus::Network(index));
            s.wifi_password.close();
            request_wifi(
                s,
                openotch_platform::wifi::WifiCommand::Forget {
                    profile: profile.clone(),
                },
            );
            let _ = tx;
        });
        row_el = row_el.child(forget);
    }
    if selected {
        row_el = row_el.border(
            panel.focus_ring,
            super::super::super::panels::focus_ink(bar, panel),
        );
    }
    row_el
}

/// Four token-drawn signal bars for one network row.
pub(super) fn signal_bars(
    index: usize,
    signal: u8,
    bar: &BarTokens,
    panel: &PanelTokens,
    connected: bool,
) -> El {
    let device = &panel.device;
    let level = wifi_signal_bars(Some(signal));
    let active = if connected {
        device.active_ink
    } else {
        bar.text_secondary
    };
    let mut bars = row()
        .key(format!("wifi-signal-{index}"))
        .h(tokens::DEVICE_SIGNAL_BAR_HEIGHT)
        .gap(tokens::DEVICE_SIGNAL_BAR_GAP)
        .items_end()
        .label(format!("Signal {signal}%"));
    for (step, height) in SIGNAL_BAR_STEPS.iter().enumerate() {
        let fill = if (step as u8) < level {
            active
        } else {
            device.button_disabled_ink
        };
        bars = bars.child(
            el().w(tokens::DEVICE_SIGNAL_BAR_WIDTH)
                .h(tokens::DEVICE_SIGNAL_BAR_HEIGHT * height)
                .radius(tokens::DEVICE_SIGNAL_BAR_RADIUS)
                .fill(fill),
        );
    }
    bars
}
