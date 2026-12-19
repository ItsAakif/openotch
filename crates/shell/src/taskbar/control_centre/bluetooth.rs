//! The inline Bluetooth detail card inside Quick Settings.
//!
//! The parity tile grid stays visible above the card. The card holds the
//! command notice, the scrollable paired/connected device list with one-line
//! 30 DIP rows and five visible rows before scrolling, the loading/empty/
//! radio-off/denied/unavailable state block, and the Refresh plus Windows
//! Bluetooth settings footer. Battery percentage appears only when the
//! snapshot actually carries a value. All actions emit typed worker commands
//! or shell actions; the view performs no OS call. Keyboard Up/Left and
//! Down/Right move the focus cursor, Enter/Space activate it, and Esc layering
//! collapses the card then closes Quick Settings.

use openotch_platform::bluetooth::{BluetoothCommand, BluetoothDevice, MAX_BLUETOOTH_DEVICES};
use openotch_ui::icons;
use openotch_ui::rune::{El, Key, ScrollSpec, Tx, col, icon, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens};
use openotch_ui::tokens;

use super::super::islands::request_bluetooth;
use super::super::model::{
    bluetooth_device_accessible_label, bluetooth_device_battery_label, bluetooth_device_label,
    bluetooth_device_state_label,
};
use super::super::panels::focus_ink;
use super::super::view::request_shell;
use super::super::{BarState, ShellAction};

/// A keyboard-focusable target inside the Bluetooth detail card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BluetoothFocus {
    /// Device row at the snapshot index.
    Device(usize),
    /// Refresh action.
    Refresh,
    /// Windows Bluetooth settings link.
    Settings,
}

/// The Bluetooth inline detail card content for one panel value.
pub(super) fn card(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let device = &panel.device;
    let mut body = col().w_full().min_h(0.0).gap(device.section_gap);
    if notice_shown(state) {
        body = body.child(notice_row(state, bar, panel));
    }
    if list_shown(state) {
        body = body.child(device_list(state, bar, panel));
    } else {
        body = body.child(state_block(state, bar, panel));
    }
    body.child(footer(state, bar, panel))
}

/// The natural height of the inline card content before the room clamp.
pub(super) fn card_height(state: &BarState, panel: &PanelTokens) -> f32 {
    let device = &panel.device;
    let block = if list_shown(state) {
        list_height(state, panel)
    } else {
        device.empty_h
    };
    let mut content = block;
    if notice_shown(state) {
        content += device.notice_h + device.section_gap;
    }
    content + device.section_gap + device.button_h
}

/// The list viewport height: up to five 30 DIP rows plus their list gaps.
fn list_height(state: &BarState, panel: &PanelTokens) -> f32 {
    let quick = &panel.quick;
    let device = &panel.device;
    let count = state
        .tray
        .bluetooth
        .devices
        .len()
        .min(MAX_BLUETOOTH_DEVICES)
        .min(quick.detail_visible_rows);
    if count == 0 {
        return 0.0;
    }
    let rows = count as f32;
    rows * quick.detail_row + (rows - 1.0) * device.list_gap
}

/// Whether the radio snapshot reports Bluetooth off.
fn radio_off(state: &BarState) -> bool {
    state.tray.radios.bluetooth == Some(false)
}

/// Whether a readable snapshot carries a command notice.
fn notice_shown(state: &BarState) -> bool {
    state.tray.bluetooth.available
        && state
            .tray
            .bluetooth
            .reason
            .as_deref()
            .is_some_and(|reason| !reason.trim().is_empty())
}

/// Whether the device list is visible.
fn list_shown(state: &BarState) -> bool {
    !radio_off(state) && state.tray.bluetooth.available && !state.tray.bluetooth.devices.is_empty()
}

/// A readable command notice line (for example a scan failure with stale rows).
fn notice_row(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let device = &panel.device;
    let reason = state
        .tray
        .bluetooth
        .reason
        .as_deref()
        .map(str::trim)
        .unwrap_or_default()
        .to_owned();
    row()
        .w_full()
        .h(device.notice_h)
        .key("bluetooth-notice")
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
            String::from("Bluetooth is off"),
            String::from("Turn Bluetooth on to see devices."),
        );
    }
    if !tray.bluetooth.available {
        if let Some(reason) = tray
            .bluetooth
            .reason
            .as_deref()
            .map(str::trim)
            .filter(|reason| !reason.is_empty())
        {
            if looks_denied(reason) {
                let detail = if reason.eq_ignore_ascii_case("Access denied by Windows") {
                    String::from("Allow Bluetooth access in Windows Settings.")
                } else {
                    reason.to_owned()
                };
                return (String::from("Access denied by Windows"), detail);
            }
            return (String::from("Bluetooth unavailable"), reason.to_owned());
        }
        return (
            String::from("Reading Bluetooth devices..."),
            String::from("Windows is listing paired Bluetooth devices."),
        );
    }
    (
        String::from("No paired devices"),
        String::from("Pair a device in Windows Settings."),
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
        .key("bluetooth-state")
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

/// The scrollable paired and connected device list capped to five visible rows.
fn device_list(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let device = &panel.device;
    let height = list_height(state, panel);
    let mut list = col()
        .w_full()
        .h(height)
        .min_h(0.0)
        .key("bluetooth-list")
        .gap(device.list_gap)
        .scroll(ScrollSpec::default());
    for (index, entry) in state
        .tray
        .bluetooth
        .devices
        .iter()
        .take(MAX_BLUETOOTH_DEVICES)
        .enumerate()
    {
        list = list.child(device_row(state, bar, panel, index, entry));
    }
    list
}

/// One single-line 30 DIP device row: glyph, name, connection state and
/// battery only when reported. Rows stay non-activating status targets until
/// the audio reconnect/disconnect port lands.
fn device_row(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    index: usize,
    device_entry: &BluetoothDevice,
) -> El {
    let device = &panel.device;
    let quick = &panel.quick;
    let selected = state.bluetooth_focus == Some(BluetoothFocus::Device(index));
    let title = bluetooth_device_label(device_entry);
    let detail = bluetooth_device_state_label(device_entry);
    let accessible = bluetooth_device_accessible_label(device_entry);
    let glyph = if device_entry.connected {
        &icons::BLUETOOTH_FILLED
    } else {
        &icons::BLUETOOTH
    };
    let glyph_ink = if device_entry.connected {
        device.active_ink
    } else {
        bar.text_secondary
    };
    let mut row_el = row()
        .w_full()
        .h(quick.detail_row)
        .key(format!("bluetooth-device-{index}"))
        .radius(device.row_radius)
        .px(device.row_padding)
        .gap(device.row_gap)
        .items_center()
        .fill(if selected {
            panel.state_hover
        } else {
            tokens::TRANSPARENT
        })
        .role("status")
        .label(accessible.clone())
        .help(accessible)
        .focusable(true)
        .hover(panel.state_hover)
        .child(icon(glyph, device.row_glyph).color(glyph_ink))
        .child(
            text(title)
                .font(device.row_title_text)
                .color(bar.text)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(
            text(detail)
                .font(device.row_detail_text)
                .color(bar.text_secondary)
                .truncate(),
        );
    if let Some(battery) = bluetooth_device_battery_label(device_entry) {
        row_el = row_el.child(
            text(battery)
                .key(format!("bluetooth-battery-{index}"))
                .font(device.row_detail_text)
                .color(bar.text_secondary),
        );
    }
    if selected {
        row_el = row_el.border(panel.focus_ring, focus_ink(bar, panel));
    }
    row_el
}

/// Refresh and the Windows Bluetooth settings link.
fn footer(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let device = &panel.device;
    let refresh_focused = state.bluetooth_focus == Some(BluetoothFocus::Refresh);
    let settings_focused = state.bluetooth_focus == Some(BluetoothFocus::Settings);
    let refresh = button_base(
        bar,
        panel,
        String::from("bluetooth-refresh"),
        "Refresh",
        String::from("Refresh Bluetooth devices"),
        String::from("Refresh Bluetooth devices"),
        false,
        true,
        refresh_focused,
    )
    .on_press(|s: &mut BarState| {
        s.bluetooth_focus = Some(BluetoothFocus::Refresh);
        request_bluetooth(s, BluetoothCommand::Refresh);
    });
    let settings = button_base(
        bar,
        panel,
        String::from("bluetooth-settings"),
        "Bluetooth settings",
        String::from("Bluetooth settings"),
        String::from("Open Windows Bluetooth settings"),
        false,
        true,
        settings_focused,
    )
    .on_press(|s: &mut BarState| {
        s.bluetooth_focus = Some(BluetoothFocus::Settings);
        request_shell(s, ShellAction::BluetoothSettings);
    });
    row()
        .w_full()
        .h(device.button_h)
        .key("bluetooth-actions")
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

/// The keyboard-focusable targets visible in the current card state.
fn focus_targets(state: &BarState) -> Vec<BluetoothFocus> {
    let mut targets = Vec::with_capacity(8);
    if list_shown(state) {
        for index in 0..state
            .tray
            .bluetooth
            .devices
            .len()
            .min(MAX_BLUETOOTH_DEVICES)
        {
            targets.push(BluetoothFocus::Device(index));
        }
    }
    targets.push(BluetoothFocus::Refresh);
    targets.push(BluetoothFocus::Settings);
    targets
}

/// Move the visible cursor by one target, wrapping at both ends.
fn move_focus(state: &mut BarState, delta: isize, tx: &mut Tx) {
    let targets = focus_targets(state);
    if targets.is_empty() {
        return;
    }
    let position = state
        .bluetooth_focus
        .and_then(|focus| targets.iter().position(|candidate| *candidate == focus));
    let next = match position {
        Some(index) => (index as isize + delta).rem_euclid(targets.len() as isize) as usize,
        None if delta >= 0 => 0,
        None => targets.len() - 1,
    };
    let focus = targets[next];
    state.bluetooth_focus = Some(focus);
    if let BluetoothFocus::Device(index) = focus {
        tx.scroll_into_view(format!("bluetooth-device-{index}"));
    }
}

/// Activate the focused target, emitting only typed commands or shell actions.
fn activate_focused(state: &mut BarState) {
    let Some(focus) = state.bluetooth_focus else {
        return;
    };
    match focus {
        BluetoothFocus::Device(_) => {}
        BluetoothFocus::Refresh => request_bluetooth(state, BluetoothCommand::Refresh),
        BluetoothFocus::Settings => request_shell(state, ShellAction::BluetoothSettings),
    }
}

/// Handle one root-preview key while the Bluetooth detail card is expanded.
///
/// Up/Left and Down/Right move through the visible targets and keep a device
/// row in view; Enter or Space activate the focused target. Esc is handled by
/// the root preview so the first press collapses the card.
pub(super) fn key(state: &mut BarState, key: &Key, tx: &mut Tx) -> bool {
    match key {
        Key::Up | Key::Left => {
            move_focus(state, -1, tx);
            true
        }
        Key::Down | Key::Right => {
            move_focus(state, 1, tx);
            true
        }
        Key::Enter if state.bluetooth_focus.is_some() => {
            activate_focused(state);
            true
        }
        Key::Text(text) if text == " " && state.bluetooth_focus.is_some() => {
            activate_focused(state);
            true
        }
        _ => false,
    }
}
