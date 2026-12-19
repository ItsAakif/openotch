//! Inline masked password editor view and actions for the Wi-Fi detail card.
//!
//! The editor is a secure single-line field with a submit arrow, a default-on
//! "Connect automatically" checkbox and a Cancel button. The password is
//! cleared on cancel, submit, collapse and close; it is never shown in text,
//! labels or notices, and only the worker command carries it.

use openotch_platform::wifi::{MAX_WIFI_PASSWORD_CHARS, MIN_WIFI_PASSWORD_CHARS, WifiCommand};
use openotch_ui::icons;
use openotch_ui::rune::{El, Key, Tx, col, el, row, text, text_input};
use openotch_ui::theme::{BarTokens, PanelTokens};
use openotch_ui::tokens;

use crate::taskbar::BarState;
use crate::taskbar::islands::request_wifi;
use crate::taskbar::panels::focus_ink;

use super::buttons::{ActionStyle, ButtonCopy, IconCopy, action_button, icon_action_button};
use super::{WifiFocus, begin_connecting};

/// The password editor block height: field row, checkbox row and optional error line.
pub(super) fn password_block_height(state: &BarState, panel: &PanelTokens) -> f32 {
    let quick = &panel.quick;
    let device = &panel.device;
    let mut height = quick.detail_row * 2.0 + device.list_gap;
    if state.wifi_password.error.is_some() {
        height += device.list_gap + device.notice_h;
    }
    height
}

/// Whether the open password editor belongs to a row currently in the list.
pub(super) fn password_target_present(state: &BarState) -> bool {
    state.wifi_password.open
        && !state.wifi_password.ssid.is_empty()
        && state
            .tray
            .wifi
            .networks
            .iter()
            .any(|network| network.ssid == state.wifi_password.ssid)
}

/// The inline masked password editor shown under its network row.
pub(super) fn password_block(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let device = &panel.device;
    let quick = &panel.quick;
    let password = &state.wifi_password;
    let field_focused = state.wifi_focus == Some(WifiFocus::Password);
    let mut field = row()
        .w_full()
        .h(quick.detail_row)
        .key("wifi-password-row")
        .radius(device.row_radius)
        .px(device.row_padding)
        .gap(device.row_gap)
        .items_center()
        .fill(device.button_secondary_fill);
    if field_focused {
        field = field.border(panel.focus_ring, focus_ink(bar, panel));
    }
    let input = text_input(&password.edit, device.row_title_text)
        .key("wifi-password")
        .grow(1.0)
        .min_w(0.0)
        .single_line()
        .secure()
        .max_len(MAX_WIFI_PASSWORD_CHARS)
        .placeholder("Password", bar.text_secondary)
        .label_static("Wi-Fi password")
        .on_edit(|s: &mut BarState| &mut s.wifi_password.edit)
        .on_input_change(|s: &mut BarState, _tx| {
            s.wifi_password.error = None;
        })
        .on_input_key(|s: &mut BarState, event, tx| {
            if event.key == Key::Enter {
                submit_password(s, tx);
                true
            } else {
                false
            }
        });
    let ssid = password.ssid.clone();
    let submit = icon_action_button(
        bar,
        panel,
        IconCopy {
            key: String::from("wifi-password-submit"),
            glyph: &icons::CHEVRON_RIGHT,
            accessible: format!("Connect to {ssid}"),
            help: format!("Join {ssid} with this password"),
            size: quick.detail_row,
        },
        ActionStyle {
            primary: true,
            focused: state.wifi_focus == Some(WifiFocus::PasswordSubmit),
            compact: true,
        },
    )
    .on_press_tx(|s: &mut BarState, tx: &mut Tx| submit_password(s, tx));
    let cancel = action_button(
        bar,
        panel,
        ButtonCopy {
            key: String::from("wifi-password-cancel"),
            caption: "Cancel",
            accessible: String::from("Cancel password entry"),
            help: String::from("Clear the password and close the editor"),
        },
        quick.detail_row,
        ActionStyle {
            primary: false,
            focused: state.wifi_focus == Some(WifiFocus::PasswordCancel),
            compact: true,
        },
    )
    .on_press_tx(|s: &mut BarState, tx: &mut Tx| cancel_password(s, tx));
    field = field.child(input).child(submit).child(cancel);
    let auto_focused = state.wifi_focus == Some(WifiFocus::PasswordAutoConnect);
    let mut auto_row = row()
        .w_full()
        .h(quick.detail_row)
        .key("wifi-password-autoconnect")
        .radius(device.row_radius)
        .px(device.row_padding)
        .gap(device.row_gap)
        .items_center()
        .role("checkbox")
        .label(String::from("Connect automatically"))
        .checked(password.connect_automatically)
        .focusable(true)
        .hit()
        .hover(panel.state_hover)
        .on_press_tx(|s: &mut BarState, _tx| {
            s.wifi_password.connect_automatically = !s.wifi_password.connect_automatically;
            s.wifi_password.error = None;
        })
        .child(checkbox_box(password.connect_automatically, bar, panel))
        .child(
            text(String::from("Connect automatically"))
                .font(device.row_title_text)
                .color(bar.text)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        );
    if auto_focused {
        auto_row = auto_row.border(panel.focus_ring, focus_ink(bar, panel));
    }
    let mut block = col()
        .w_full()
        .h(password_block_height(state, panel))
        .key("wifi-password-block")
        .gap(device.list_gap)
        .child(field)
        .child(auto_row);
    if let Some(error) = &password.error {
        let error = error.clone();
        block = block.child(
            row()
                .w_full()
                .h(device.notice_h)
                .key("wifi-password-error")
                .items_center()
                .role("status")
                .label(error.clone())
                .child(
                    text(error)
                        .font(device.row_detail_text)
                        .color(bar.text_secondary)
                        .w_full()
                        .truncate(),
                ),
        );
    }
    block
}

/// The 16 pt checkbox glyph with its check mark when selected.
fn checkbox_box(selected: bool, bar: &BarTokens, panel: &PanelTokens) -> El {
    let device = &panel.device;
    let mut checkbox = el()
        .size(tokens::DEVICE_CHECKBOX_SIZE, tokens::DEVICE_CHECKBOX_SIZE)
        .radius(tokens::DEVICE_CHECKBOX_RADIUS)
        .fill(if selected {
            device.button_fill
        } else {
            tokens::TRANSPARENT
        })
        .border(
            tokens::CARD_BORDER_WIDTH,
            if selected {
                device.button_fill
            } else {
                bar.text_secondary
            },
        )
        .center();
    if selected {
        checkbox = checkbox.child(
            el().key("wifi-password-check")
                .size(tokens::DEVICE_CHECKBOX_MARK, tokens::DEVICE_CHECKBOX_MARK)
                .radius(tokens::DEVICE_CHECKBOX_MARK_RADIUS)
                .fill(device.button_ink),
        );
    }
    checkbox
}

/// Open the masked password editor under one SSID and focus its field.
pub(super) fn open_password(state: &mut BarState, ssid: &str, tx: &mut Tx) {
    state.wifi_password.open_for(ssid);
    state.wifi_focus = Some(WifiFocus::Password);
    tx.focus_when_shown("wifi-password", false);
    tx.scroll_into_view("wifi-password-block");
}

/// Cancel password entry, wipe the editor and return focus to its row.
pub(super) fn cancel_password(state: &mut BarState, tx: &mut Tx) {
    let ssid = state.wifi_password.ssid.clone();
    state.wifi_password.close();
    if let Some(index) = state
        .tray
        .wifi
        .networks
        .iter()
        .position(|network| network.ssid == ssid)
    {
        state.wifi_focus = Some(WifiFocus::Network(index));
        tx.focus_when_shown(format!("wifi-network-{index}"), false);
    } else {
        state.wifi_focus = None;
        tx.blur();
    }
}

/// Validate the passphrase length (8-63 characters, no control characters).
fn password_valid(password: &str) -> bool {
    let count = password.chars().count();
    (MIN_WIFI_PASSWORD_CHARS..=MAX_WIFI_PASSWORD_CHARS).contains(&count)
        && !password.chars().any(char::is_control)
}

/// Submit the masked password editor: validate, clear, send ConnectSecured.
pub(super) fn submit_password(state: &mut BarState, tx: &mut Tx) {
    if !state.wifi_password.open {
        return;
    }
    if !password_valid(&state.wifi_password.edit.text) {
        state.wifi_password.error = Some(String::from("Password must be 8 to 63 characters."));
        tx.focus_when_shown("wifi-password", false);
        tx.scroll_into_view("wifi-password-block");
        return;
    }
    let ssid = state.wifi_password.ssid.clone();
    let password = state.wifi_password.edit.text.clone();
    let connect_automatically = state.wifi_password.connect_automatically;
    // Wipe the editor and close the block before the command leaves; only the
    // worker command carries the secret, and it is redacted from Debug.
    state.wifi_password.close();
    if let Some(index) = state
        .tray
        .wifi
        .networks
        .iter()
        .position(|network| network.ssid == ssid)
    {
        state.wifi_focus = Some(WifiFocus::Network(index));
    } else {
        state.wifi_focus = None;
    }
    let sent = request_wifi(
        state,
        WifiCommand::ConnectSecured {
            ssid: ssid.clone(),
            password,
            connect_automatically,
        },
    );
    if sent {
        begin_connecting(state, &ssid, tx);
    }
}
