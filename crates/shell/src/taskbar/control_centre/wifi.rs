//! The Wi-Fi device page inside Quick Settings.
//!
//! Every theme paints the same token-driven structure: a header with a Back
//! target, the Wi-Fi radio toggle row (commands still go through the radio
//! worker), a connected card, a scrollable network list with lock glyphs and
//! saved-profile Connect buttons, a state block for loading/empty/radio-off/
//! denied/unavailable, and Refresh plus the Windows Wi-Fi settings link. All
//! actions emit typed worker commands or shell actions; the view performs no OS
//! call. Keyboard Up/Down moves the visible cursor, Enter/Space activates the
//! focused target and Back/Esc returns to the Quick Settings root page.

use openotch_platform::radios::RadioCommand;
use openotch_platform::wifi::{MAX_WIFI_NETWORKS, WifiCommand, WifiNetwork};
use openotch_ui::icons;
use openotch_ui::rune::{El, Key, ScrollSpec, Tx, col, el, icon, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens, RimStyle};
use openotch_ui::tokens;

use super::super::islands::{request_radio, request_wifi};
use super::super::model::{
    wifi_network_accessible_label, wifi_network_connectable, wifi_network_detail,
    wifi_network_label,
};
use super::super::panels::focus_ink;
use super::super::view::request_shell;
use super::super::{BarState, QuickPage, ShellAction};

/// A keyboard-focusable target on the Wi-Fi device page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WifiFocus {
    /// Header Back target.
    Back,
    /// Wi-Fi radio toggle row.
    Radio,
    /// Connected card Disconnect action.
    Disconnect,
    /// Network row at the snapshot index.
    Network(usize),
    /// Refresh action.
    Refresh,
    /// Windows Wi-Fi settings link.
    Settings,
}
/// The Wi-Fi device page body for one panel value.
pub(super) fn page(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let device = &panel.device;
    let mut body = col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(device.section_gap)
        .child(header(state, bar, panel))
        .child(radio_row(state, bar, panel));
    if connected_shown(state) {
        body = body.child(connected_card(state, bar, panel));
    }
    if notice_shown(state) {
        body = body.child(notice_row(state, bar, panel));
    }
    if list_shown(state) {
        body = body.child(network_list(state, bar, panel));
    } else {
        body = body.child(state_block(state, bar, panel));
    }
    body.child(footer(state, bar, panel))
}
/// The natural page height in panel points before the room clamp.
///
/// The sum mirrors the visible sections and the exact gaps between them. A
/// filled-rim theme adds its rim on both sides so the footer is never clipped;
/// when the result exceeds the room the network list shrinks and scrolls.
pub(super) fn page_height(state: &BarState, panel: &PanelTokens) -> f32 {
    let device = &panel.device;
    let mut content = device.header + device.section_gap + device.row + device.section_gap;
    if connected_shown(state) {
        content += device.card + device.section_gap;
    }
    if notice_shown(state) {
        content += device.notice_h + device.section_gap;
    }
    if list_shown(state) {
        let count = state.tray.wifi.networks.len().min(MAX_WIFI_NETWORKS) as f32;
        content += count * device.row + (count - 1.0).max(0.0) * device.list_gap;
    } else {
        content += device.empty_h;
    }
    content += device.section_gap + device.button_h;
    let rim = if matches!(panel.rim_style, RimStyle::FilledPlate) {
        panel.rim * 2.0
    } else {
        0.0
    };
    panel.padding * 2.0 + rim + content
}
/// Whether the radio snapshot reports Wi-Fi off.
fn radio_off(state: &BarState) -> bool {
    state.tray.radios.wifi == Some(false)
}
/// Whether a connected card is visible for the current state.
fn connected_shown(state: &BarState) -> bool {
    !radio_off(state)
        && state
            .tray
            .wifi
            .connected
            .as_ref()
            .is_some_and(|connection| !connection.ssid.trim().is_empty())
}
/// Whether a readable snapshot carries a command notice.
fn notice_shown(state: &BarState) -> bool {
    state.tray.wifi.available
        && state
            .tray
            .wifi
            .reason
            .as_deref()
            .is_some_and(|reason| !reason.trim().is_empty())
}
/// Whether the available-network list is visible.
fn list_shown(state: &BarState) -> bool {
    !radio_off(state) && state.tray.wifi.available && !state.tray.wifi.networks.is_empty()
}
/// Return the page to the Quick Settings root and clear its cursor.
fn back_to_root(state: &mut BarState) {
    state.quick_page = QuickPage::Root;
    state.wifi_focus = None;
}
/// The header with its Back target and Wi-Fi title.
fn header(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let device = &panel.device;
    let focused = state.wifi_focus == Some(WifiFocus::Back);
    let mut back = el()
        .size(device.back, device.back)
        .key("wifi-back")
        .radius(device.back / 2.0)
        .center()
        .hit()
        .role("button")
        .label_static("Back")
        .help("Back to Quick Settings")
        .focusable(true)
        .fill(if focused {
            panel.state_hover
        } else {
            tokens::TRANSPARENT
        })
        .hover(panel.state_hover)
        .press_scale(tokens::PRESS_SCALE)
        .on_press(|s: &mut BarState| back_to_root(s))
        .child(icon(&icons::CHEVRON_LEFT, device.back_glyph).color(bar.text));
    if focused {
        back = back.border(panel.focus_ring, focus_ink(bar, panel));
    }
    row()
        .w_full()
        .h(device.header)
        .key("wifi-header")
        .gap(device.section_gap)
        .items_center()
        .child(back)
        .child(
            text(String::from("Wi-Fi"))
                .font(device.title_text)
                .color(bar.text)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
}
/// The Wi-Fi radio toggle row; commands go through the radio worker only.
fn radio_row(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let device = &panel.device;
    let radio = state.tray.radios.wifi;
    let on = radio == Some(true);
    let available = radio.is_some();
    let focused = available && state.wifi_focus == Some(WifiFocus::Radio);
    let detail = match radio {
        Some(true) => "On",
        Some(false) => "Off",
        None => "Unavailable",
    };
    let label = match radio {
        Some(true) => "Wi-Fi: on",
        Some(false) => "Wi-Fi: off",
        None => "Wi-Fi: unavailable",
    };
    let title_ink = if available {
        bar.text
    } else {
        bar.text_secondary
    };
    let detail_ink = if available {
        bar.text_secondary
    } else {
        device.button_disabled_ink
    };
    let glyph = if on {
        &icons::WIFI_FILLED
    } else {
        &icons::WIFI
    };
    let glyph_ink = if on && available {
        device.active_ink
    } else {
        detail_ink
    };
    let track_fill = if !available {
        device.card_fill
    } else if on {
        device.toggle_on_fill
    } else {
        device.toggle_off_fill
    };
    let knob_fill = if on && available {
        device.toggle_knob_on
    } else {
        device.toggle_knob_off
    };
    let inset = (device.toggle_h - device.toggle_knob) / 2.0;
    let travel = (device.toggle_w - device.toggle_h).max(0.0);
    let knob_x = if on && available {
        inset + travel
    } else {
        inset
    };
    let track = el()
        .size(device.toggle_w, device.toggle_h)
        .radius(device.toggle_h / 2.0)
        .fill(track_fill)
        .child(
            el().size(device.toggle_knob, device.toggle_knob)
                .radius(device.toggle_knob / 2.0)
                .fill(knob_fill)
                .absolute(knob_x, inset),
        );
    let mut row_el = row()
        .w_full()
        .h(device.row)
        .key("wifi-radio")
        .radius(device.row_radius)
        .px(device.row_padding)
        .gap(device.row_gap)
        .items_center()
        .fill(if focused {
            panel.state_hover
        } else {
            tokens::TRANSPARENT
        })
        .role("switch")
        .label_static(label)
        .help(label)
        .checked(on)
        .focusable(available)
        .child(icon(glyph, device.status_glyph).color(glyph_ink))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(tokens::BAR_LABEL_GAP)
                .child(
                    text(String::from("Wi-Fi"))
                        .font(device.row_title_text)
                        .color(title_ink)
                        .truncate(),
                )
                .child(
                    text(String::from(detail))
                        .font(device.row_detail_text)
                        .color(detail_ink)
                        .truncate(),
                ),
        )
        .child(track);
    if available {
        row_el = row_el
            .hit()
            .hover(panel.state_hover)
            .press_scale(tokens::PRESS_SCALE)
            .on_press(|s: &mut BarState| {
                s.wifi_focus = Some(WifiFocus::Radio);
                if let Some(on) = s.tray.radios.wifi {
                    request_radio(
                        s,
                        RadioCommand::Set {
                            wifi: true,
                            on: !on,
                        },
                    );
                }
            });
    }
    if focused {
        row_el = row_el.border(panel.focus_ring, focus_ink(bar, panel));
    }
    row_el
}
/// The connected network card with the Disconnect action.
fn connected_card(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let device = &panel.device;
    let label = state.tray.wifi_connection_label();
    let detail = state.tray.wifi_connection_detail();
    let ssid = state
        .tray
        .wifi
        .connected
        .as_ref()
        .map(|connection| connection.ssid.trim().to_owned())
        .unwrap_or_default();
    let focused = state.wifi_focus == Some(WifiFocus::Disconnect);
    let disconnect = button_base(
        bar,
        panel,
        String::from("wifi-disconnect"),
        "Disconnect",
        format!("Disconnect from {ssid}"),
        format!("Disconnect from {ssid}"),
        false,
        true,
        focused,
    )
    .on_press(|s: &mut BarState| {
        s.wifi_focus = Some(WifiFocus::Disconnect);
        request_wifi(s, WifiCommand::Disconnect);
    });
    row()
        .w_full()
        .h(device.card)
        .key("wifi-connected")
        .radius(device.card_radius)
        .fill(device.card_fill)
        .px(device.card_padding)
        .gap(device.card_gap)
        .items_center()
        .role("status")
        .label(label.clone())
        .child(icon(&icons::WIFI_FILLED, device.status_glyph).color(device.active_ink))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(tokens::BAR_LABEL_GAP)
                .child(
                    text(label)
                        .font(device.card_title_text)
                        .color(bar.text)
                        .truncate(),
                )
                .child(
                    text(detail)
                        .font(device.card_detail_text)
                        .color(bar.text_secondary)
                        .truncate(),
                ),
        )
        .child(disconnect)
}
/// A readable command notice line (for example an unsaved Connect refusal).
fn notice_row(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let device = &panel.device;
    let reason = state
        .tray
        .wifi
        .reason
        .as_deref()
        .map(str::trim)
        .unwrap_or_default()
        .to_owned();
    row()
        .w_full()
        .h(device.notice_h)
        .key("wifi-notice")
        .items_center()
        .role("status")
        .label(reason.clone())
        .child(
            text(reason.clone())
                .font(device.row_detail_text)
                .color(bar.text_secondary)
                .w_full()
                .truncate(),
        )
        .help(reason)
}
/// Whether a failure reason names an access denial rather than an adapter error.
fn looks_denied(reason: &str) -> bool {
    let lower = reason.to_ascii_lowercase();
    lower.contains("denied") || lower.contains("permission")
}
/// The honest title/detail copy for a non-list page state.
fn state_copy(state: &BarState) -> (String, String) {
    let tray = &state.tray;
    if radio_off(state) {
        return (
            String::from("Wi-Fi is off"),
            String::from("Turn Wi-Fi on to see networks."),
        );
    }
    if !tray.wifi.available {
        if let Some(reason) = tray
            .wifi
            .reason
            .as_deref()
            .map(str::trim)
            .filter(|reason| !reason.is_empty())
        {
            if looks_denied(reason) {
                let detail = if reason.eq_ignore_ascii_case("Access denied by Windows") {
                    String::from("Allow Wi-Fi access in Windows Settings.")
                } else {
                    reason.to_owned()
                };
                return (String::from("Access denied by Windows"), detail);
            }
            return (String::from("Wi-Fi adapter unavailable"), reason.to_owned());
        }
        return (
            String::from("Looking for networks..."),
            String::from("Windows is scanning for Wi-Fi networks."),
        );
    }
    (
        String::from("No networks found"),
        String::from("Refresh to scan again."),
    )
}
/// The loading, empty, radio-off, denied or unavailable block.
fn state_block(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let device = &panel.device;
    let (title, detail) = state_copy(state);
    col()
        .w_full()
        .h(device.empty_h)
        .min_h(0.0)
        .key("wifi-state")
        .justify_center()
        .items_center()
        .gap(tokens::BAR_LABEL_GAP)
        .role("status")
        .label(format!("{title}: {detail}"))
        .child(
            text(title)
                .font(device.row_title_text)
                .color(bar.text)
                .truncate(),
        )
        .child(
            text(detail)
                .font(device.note_text)
                .color(bar.text_secondary)
                .truncate(),
        )
}
/// The scrollable network list.
fn network_list(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let device = &panel.device;
    let mut list = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .key("wifi-list")
        .gap(device.list_gap)
        .scroll(ScrollSpec::default());
    for (index, network) in state
        .tray
        .wifi
        .networks
        .iter()
        .take(MAX_WIFI_NETWORKS)
        .enumerate()
    {
        list = list.child(network_row(state, bar, panel, index, network));
    }
    list
}
/// One network row: glyph, SSID, detail, signal, lock and Connect action.
fn network_row(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    index: usize,
    network: &WifiNetwork,
) -> El {
    let device = &panel.device;
    let selected = state.wifi_focus == Some(WifiFocus::Network(index));
    let connectable = wifi_network_connectable(network);
    let title = wifi_network_label(network);
    let detail = wifi_network_detail(network);
    let accessible = wifi_network_accessible_label(network);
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
        .h(device.row)
        .key(format!("wifi-network-{index}"))
        .radius(device.row_radius)
        .px(device.row_padding)
        .gap(device.row_gap)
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
        .on_press(move |s: &mut BarState| connect_network(s, index))
        .child(icon(glyph, device.row_glyph).color(glyph_ink))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(tokens::BAR_LABEL_GAP)
                .child(
                    text(title)
                        .font(device.row_title_text)
                        .color(bar.text)
                        .truncate(),
                )
                .child(
                    text(detail)
                        .font(device.row_detail_text)
                        .color(bar.text_secondary)
                        .truncate(),
                ),
        );
    // An unsaved secured row gives its width to the full "join in Windows
    // Settings" reason beside the disabled Connect button.
    let show_signal = !(network.secured && !network.saved);
    if let Some(signal) = network.signal.filter(|_| show_signal) {
        row_el = row_el.child(
            text(format!("{signal}%"))
                .key(format!("wifi-signal-{index}"))
                .font(device.row_detail_text)
                .color(bar.text_secondary),
        );
    }
    if network.secured {
        row_el = row_el.child(
            icon(&icons::LOCK, device.lock_glyph)
                .key(format!("wifi-lock-{index}"))
                .color(bar.text_secondary),
        );
    }
    if connectable {
        let ssid = network.ssid.trim().to_owned();
        let button = button_base(
            bar,
            panel,
            format!("wifi-connect-{index}"),
            "Connect",
            format!("Connect to {ssid}"),
            format!("Connect to {ssid} using its saved profile"),
            true,
            true,
            false,
        )
        .on_press(move |s: &mut BarState| connect_network(s, index));
        row_el = row_el.child(button);
    } else if network.secured && !network.saved {
        let ssid = network.ssid.trim().to_owned();
        let button = button_base(
            bar,
            panel,
            format!("wifi-connect-{index}"),
            "Connect",
            format!("Connect to {ssid}: join in Windows Settings"),
            String::from("Join this secured network in Windows Settings"),
            false,
            false,
            false,
        );
        row_el = row_el.child(button);
    }
    if selected {
        row_el = row_el.border(panel.focus_ring, focus_ink(bar, panel));
    }
    row_el
}
/// Refresh and the Windows Wi-Fi settings link.
fn footer(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let device = &panel.device;
    let refresh_focused = state.wifi_focus == Some(WifiFocus::Refresh);
    let settings_focused = state.wifi_focus == Some(WifiFocus::Settings);
    let refresh = button_base(
        bar,
        panel,
        String::from("wifi-refresh"),
        "Refresh",
        String::from("Refresh Wi-Fi networks"),
        String::from("Refresh Wi-Fi networks"),
        false,
        true,
        refresh_focused,
    )
    .on_press(|s: &mut BarState| {
        s.wifi_focus = Some(WifiFocus::Refresh);
        request_wifi(s, WifiCommand::Refresh);
    });
    let settings = button_base(
        bar,
        panel,
        String::from("wifi-settings"),
        "Wi-Fi settings",
        String::from("Wi-Fi settings"),
        String::from("Open Windows Wi-Fi settings"),
        false,
        true,
        settings_focused,
    )
    .on_press(|s: &mut BarState| {
        s.wifi_focus = Some(WifiFocus::Settings);
        request_shell(s, ShellAction::WifiSettings);
    });
    row()
        .w_full()
        .h(device.button_h)
        .key("wifi-actions")
        .gap(device.section_gap)
        .items_center()
        .justify_between()
        .child(refresh)
        .child(settings)
}
/// One token-styled action button; callers attach the press handler.
// Each button supplies its key, caption, accessible copy, style and focus.
#[allow(clippy::too_many_arguments)]
fn button_base(
    bar: &BarTokens,
    panel: &PanelTokens,
    key: String,
    caption: &'static str,
    accessible: String,
    help: String,
    primary: bool,
    enabled: bool,
    focused: bool,
) -> El {
    let device = &panel.device;
    let fill = if primary && enabled {
        device.button_fill
    } else {
        device.button_secondary_fill
    };
    let ink = if !enabled {
        device.button_disabled_ink
    } else if primary {
        device.button_ink
    } else {
        bar.text
    };
    let mut button = row()
        .h(device.button_h)
        .key(key)
        .radius(device.button_radius)
        .px(device.button_padding)
        .items_center()
        .justify_center()
        .role("button")
        .label(accessible)
        .help(help)
        .fill(fill)
        .focusable(enabled)
        .child(
            text(String::from(caption))
                .font(device.button_text)
                .color(ink)
                .truncate(),
        );
    if enabled {
        button = button
            .hit()
            .hover(panel.state_hover)
            .press_scale(tokens::PRESS_SCALE);
    }
    if focused {
        button = button.border(panel.focus_ring, focus_ink(bar, panel));
    }
    button
}
/// The keyboard-focusable targets visible on the current page state.
fn focus_targets(state: &BarState) -> Vec<WifiFocus> {
    let mut targets = Vec::with_capacity(8);
    targets.push(WifiFocus::Back);
    if state.tray.radios.wifi.is_some() {
        targets.push(WifiFocus::Radio);
    }
    if connected_shown(state) {
        targets.push(WifiFocus::Disconnect);
    }
    if list_shown(state) {
        for index in 0..state.tray.wifi.networks.len().min(MAX_WIFI_NETWORKS) {
            targets.push(WifiFocus::Network(index));
        }
    }
    targets.push(WifiFocus::Refresh);
    targets.push(WifiFocus::Settings);
    targets
}
/// Move the visible cursor by one target, wrapping at both ends.
fn move_focus(state: &mut BarState, delta: isize, tx: &mut Tx) {
    let targets = focus_targets(state);
    if targets.is_empty() {
        return;
    }
    let position = state
        .wifi_focus
        .and_then(|focus| targets.iter().position(|candidate| *candidate == focus));
    let next = match position {
        Some(index) => (index as isize + delta).rem_euclid(targets.len() as isize) as usize,
        None if delta >= 0 => 0,
        None => targets.len() - 1,
    };
    let focus = targets[next];
    state.wifi_focus = Some(focus);
    if let WifiFocus::Network(index) = focus {
        tx.scroll_into_view(format!("wifi-network-{index}"));
    }
}
/// Activate the focused target, emitting only typed commands or shell actions.
fn activate_focused(state: &mut BarState) {
    let Some(focus) = state.wifi_focus else {
        return;
    };
    match focus {
        WifiFocus::Back => back_to_root(state),
        WifiFocus::Radio => {
            if let Some(on) = state.tray.radios.wifi {
                request_radio(
                    state,
                    RadioCommand::Set {
                        wifi: true,
                        on: !on,
                    },
                );
            }
        }
        WifiFocus::Disconnect => request_wifi(state, WifiCommand::Disconnect),
        WifiFocus::Network(index) => connect_network(state, index),
        WifiFocus::Refresh => request_wifi(state, WifiCommand::Refresh),
        WifiFocus::Settings => request_shell(state, ShellAction::WifiSettings),
    }
}
/// Select one network row and connect it only when its profile is saved.
fn connect_network(state: &mut BarState, index: usize) {
    state.wifi_focus = Some(WifiFocus::Network(index));
    let profile = state.tray.wifi.networks.get(index).and_then(|network| {
        wifi_network_connectable(network)
            .then(|| network.profile.clone())
            .flatten()
    });
    if let Some(profile) = profile {
        request_wifi(state, WifiCommand::ConnectSaved { profile });
    }
}
/// Handle one root-preview key while the Wi-Fi page is showing.
///
/// Up/Down move through the visible targets and keep a network row in view;
/// Enter or Space activate the focused target. Esc is handled by the root
/// preview so it returns to the Quick Settings root in one press.
pub(super) fn key(state: &mut BarState, key: &Key, tx: &mut Tx) -> bool {
    match key {
        Key::Up => {
            move_focus(state, -1, tx);
            true
        }
        Key::Down => {
            move_focus(state, 1, tx);
            true
        }
        Key::Enter if state.wifi_focus.is_some() => {
            activate_focused(state);
            true
        }
        Key::Text(text) if text == " " && state.wifi_focus.is_some() => {
            activate_focused(state);
            true
        }
        _ => false,
    }
}
