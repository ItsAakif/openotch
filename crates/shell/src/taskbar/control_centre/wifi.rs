//! The inline Wi-Fi detail card inside Quick Settings.
//!
//! The parity tile grid stays visible above the card. The card holds the
//! command notice, the scrollable merged network list with 30 DIP rows and
//! five visible rows before scrolling, the inline masked password editor, the
//! radio-off/scanning/empty/issue state block and the Rescan plus Windows Wi-Fi
//! settings footer. Connected rows disconnect, saved rows connect, unsaved
//! open rows connect without a profile, unsaved WPA2-PSK/WPA3-SAE rows open
//! the masked password editor, other-auth rows open Windows Wi-Fi settings and
//! every saved row offers Forget. Actions emit typed worker commands or shell
//! actions; the view performs no OS call and never logs or displays a password.

use openotch_platform::wifi::{MAX_WIFI_NETWORKS, WifiCommand, WifiIssue, WifiSnapshot};
use openotch_ui::rune::{El, Key, TextEdit, Tx, col, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens};
use openotch_ui::tokens;

use super::super::islands::request_wifi;
use super::super::model::{WifiRowAction, wifi_network_action};
use super::super::view::request_shell;
use super::super::{BarState, ShellAction};

mod buttons;
mod password;
mod rows;

use buttons::{ActionStyle, ButtonCopy, action_button};
use password::{
    cancel_password, open_password, password_block_height, password_target_present, submit_password,
};
use rows::network_list;

/// Seconds the `Connecting...` row note stays after a join command.
pub const WIFI_CONNECTING_SECS: f64 = openotch_platform::wifi::WIFI_CONNECTING_SECS as f64;

/// A keyboard-focusable target inside the Wi-Fi detail card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WifiFocus {
    /// Network row at the snapshot index.
    Network(usize),
    /// Masked password text field.
    Password,
    /// The "Connect automatically" checkbox.
    PasswordAutoConnect,
    /// The submit arrow inside the password editor.
    PasswordSubmit,
    /// The Cancel button inside the password editor.
    PasswordCancel,
    /// Rescan action in the footer.
    Rescan,
    /// Windows Wi-Fi settings link in the footer.
    Settings,
    /// Windows Location privacy settings link in the denied state.
    LocationSettings,
}

/// The optimistic connecting display deadline for one SSID.
#[derive(Clone, Debug, PartialEq)]
pub struct WifiConnecting {
    /// SSID whose row shows `Connecting...`.
    pub ssid: String,
    /// Logical clock deadline in seconds.
    pub deadline: f64,
}

/// The inline masked password editor state for one unsaved network.
#[derive(Clone)]
pub struct WifiPasswordUi {
    /// Whether the editor is shown under its row.
    pub open: bool,
    /// SSID the editor joins; never a password.
    pub ssid: String,
    /// Masked single-line password model (secure, redacted Debug, wiped on clear/drop).
    pub edit: TextEdit,
    /// Whether the created profile connects automatically; defaults on.
    pub connect_automatically: bool,
    /// Inline validation message; never contains the password.
    pub error: Option<String>,
}

impl Default for WifiPasswordUi {
    fn default() -> Self {
        Self {
            open: false,
            ssid: String::new(),
            edit: TextEdit::default().secure(),
            connect_automatically: true,
            error: None,
        }
    }
}

impl WifiPasswordUi {
    /// Open the editor for one SSID with a cleared secret and default-on checkbox.
    fn open_for(&mut self, ssid: &str) {
        self.open = true;
        self.ssid = String::from(ssid);
        self.edit.replace_text("");
        self.connect_automatically = true;
        self.error = None;
    }

    /// Close and wipe the editor state.
    fn close(&mut self) {
        self.open = false;
        self.ssid.clear();
        self.edit.clear();
        self.connect_automatically = true;
        self.error = None;
    }
}

/// Begin watching WLAN notifications and scan once when the detail card opens.
pub(super) fn start_watching(state: &mut BarState) {
    state.wifi_watching = true;
    request_wifi(state, WifiCommand::SetWatching { active: true });
    request_wifi(state, WifiCommand::Refresh);
}

/// Stop watching and clear the password editor on collapse or close.
pub(super) fn stop_watching(state: &mut BarState) {
    state.wifi_password.close();
    if !state.wifi_watching {
        return;
    }
    state.wifi_watching = false;
    if let Some(tx) = &state.tray.wifi_tx {
        // Best effort: a stopped worker already dropped its notification registration.
        let _ = tx.send(WifiCommand::SetWatching { active: false });
    }
}

/// Apply one Wi-Fi snapshot, resolving connecting and password state.
pub(super) fn apply_snapshot(state: &mut BarState, snapshot: WifiSnapshot) -> bool {
    let mut changed = state.tray.wifi != snapshot;
    let connected = snapshot
        .connected
        .as_ref()
        .map(|connection| connection.ssid.as_str());
    if state
        .wifi_connecting
        .as_ref()
        .is_some_and(|connecting| connected == Some(connecting.ssid.as_str()))
    {
        state.wifi_connecting = None;
        changed = true;
    }
    if state.wifi_password.open {
        let ssid = state.wifi_password.ssid.clone();
        let still_joinable = snapshot.networks.iter().any(|network| {
            network.ssid == ssid
                && !network.saved
                && !network.connected
                && network.security.supports_password_join()
        });
        if connected == Some(ssid.as_str()) || !still_joinable {
            state.wifi_password.close();
            changed = true;
        }
    }
    state.tray.wifi = snapshot;
    changed
}

/// The Wi-Fi inline detail card content for one panel value.
pub(super) fn card(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let device = &panel.device;
    let mut body = col().w_full().min_h(0.0).gap(device.section_gap);
    if let Some(notice) = notice_text(state) {
        body = body.child(notice_row(notice, bar, panel));
    }
    if list_shown(state) {
        body = body.child(network_list(state, bar, panel));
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
        state_height(state, panel)
    };
    let mut content = block;
    if notice_text(state).is_some() {
        content += device.notice_h + device.section_gap;
    }
    content + device.section_gap + device.button_h
}

/// The list content height: rows plus optional password block, capped to five visible rows.
fn list_height(state: &BarState, panel: &PanelTokens) -> f32 {
    let quick = &panel.quick;
    let device = &panel.device;
    let count = state.tray.wifi.networks.len().min(MAX_WIFI_NETWORKS);
    if count == 0 {
        return 0.0;
    }
    let rows = count as f32;
    let gap = device.list_gap;
    let mut content = rows * quick.detail_row + (rows - 1.0) * gap;
    if password_target_present(state) {
        content += gap + password_block_height(state, panel);
    }
    let visible = quick.detail_visible_rows.max(1) as f32;
    let cap = visible * quick.detail_row + (visible - 1.0) * gap;
    content.min(cap)
}

/// Whether the radio snapshot or issue reports Wi-Fi off.
fn radio_off(state: &BarState) -> bool {
    state.tray.radios.wifi == Some(false)
        || matches!(state.tray.wifi.issue, Some(WifiIssue::RadioOff))
}

/// Whether the available-network list is visible.
fn list_shown(state: &BarState) -> bool {
    !radio_off(state) && state.tray.wifi.available && !state.tray.wifi.networks.is_empty()
}

/// One readable command notice or scan-failure notice when the list is visible.
fn notice_text(state: &BarState) -> Option<String> {
    if !state.tray.wifi.available {
        return None;
    }
    if let Some(reason) = state
        .tray
        .wifi
        .reason
        .as_deref()
        .map(str::trim)
        .filter(|reason| !reason.is_empty())
    {
        return Some(reason.to_owned());
    }
    state.tray.wifi.issue.as_ref().map(WifiIssue::detail)
}

/// A readable command notice line.
fn notice_row(reason: String, bar: &BarTokens, panel: &PanelTokens) -> El {
    let device = &panel.device;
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

/// The honest title, detail and location-link visibility for a non-list state.
fn state_copy(state: &BarState) -> (String, String, bool) {
    if radio_off(state) {
        return (
            String::from("Wi-Fi is off"),
            String::from("Turn Wi-Fi on to see networks."),
            false,
        );
    }
    if let Some(issue) = &state.tray.wifi.issue {
        return (
            issue.title().to_owned(),
            issue.detail(),
            issue.needs_location_settings(),
        );
    }
    if !state.tray.wifi.available {
        if let Some(reason) = state
            .tray
            .wifi
            .reason
            .as_deref()
            .map(str::trim)
            .filter(|reason| !reason.is_empty())
        {
            return (String::from("Wi-Fi unavailable"), reason.to_owned(), false);
        }
        return (
            String::from("Looking for networks..."),
            String::from("Windows is scanning for Wi-Fi networks."),
            false,
        );
    }
    (
        String::from("No networks found"),
        String::from("Rescan to look for Wi-Fi networks."),
        false,
    )
}

/// The state block height, including the Location settings link when shown.
fn state_height(state: &BarState, panel: &PanelTokens) -> f32 {
    let device = &panel.device;
    let base = device.empty_h;
    if state_copy(state).2 {
        base + device.section_gap + device.button_h
    } else {
        base
    }
}

/// The loading, empty, radio-off or issue block, with a Location settings link when denied.
fn state_block(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let device = &panel.device;
    let (title, detail, location) = state_copy(state);
    let mut block = col()
        .w_full()
        .h(state_height(state, panel))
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
                .w_full()
                .truncate(),
        )
        .child(
            text(detail.clone())
                .font(device.note_text)
                .color(bar.text_secondary)
                .w_full()
                .wrap()
                .max_lines(2),
        );
    if location {
        block = block.child(location_button(state, bar, panel));
    }
    block
}

/// The Location privacy settings link shown for the denied state.
fn location_button(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    action_button(
        bar,
        panel,
        ButtonCopy {
            key: String::from("wifi-location-settings"),
            caption: "Location settings",
            accessible: String::from("Open Location privacy settings"),
            help: String::from("Open Windows Location privacy settings"),
        },
        panel.device.button_h,
        ActionStyle {
            primary: false,
            focused: state.wifi_focus == Some(WifiFocus::LocationSettings),
            compact: false,
        },
    )
    .on_press(|s: &mut BarState| {
        s.wifi_focus = Some(WifiFocus::LocationSettings);
        request_shell(s, ShellAction::LocationPrivacySettings);
    })
}

/// Rescan and the Windows Wi-Fi settings link.
fn footer(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let device = &panel.device;
    let rescan = action_button(
        bar,
        panel,
        ButtonCopy {
            key: String::from("wifi-rescan"),
            caption: "Rescan",
            accessible: String::from("Rescan Wi-Fi networks"),
            help: String::from("Scan for Wi-Fi networks"),
        },
        device.button_h,
        ActionStyle {
            primary: false,
            focused: state.wifi_focus == Some(WifiFocus::Rescan),
            compact: false,
        },
    )
    .on_press(|s: &mut BarState| {
        s.wifi_focus = Some(WifiFocus::Rescan);
        request_wifi(s, WifiCommand::Refresh);
    });
    let settings = action_button(
        bar,
        panel,
        ButtonCopy {
            key: String::from("wifi-settings"),
            caption: "Wi-Fi settings",
            accessible: String::from("Wi-Fi settings"),
            help: String::from("Open Windows Wi-Fi settings"),
        },
        device.button_h,
        ActionStyle {
            primary: false,
            focused: state.wifi_focus == Some(WifiFocus::Settings),
            compact: false,
        },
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
        .child(rescan)
        .child(settings)
}

/// The keyboard-focusable targets visible in the current card state.
fn focus_targets(state: &BarState) -> Vec<WifiFocus> {
    let mut targets = Vec::with_capacity(12);
    if list_shown(state) {
        let count = state.tray.wifi.networks.len().min(MAX_WIFI_NETWORKS);
        for index in 0..count {
            targets.push(WifiFocus::Network(index));
            let password_row = state.wifi_password.open
                && !state.wifi_password.ssid.is_empty()
                && state
                    .tray
                    .wifi
                    .networks
                    .get(index)
                    .is_some_and(|network| network.ssid == state.wifi_password.ssid);
            if password_row {
                targets.push(WifiFocus::Password);
                targets.push(WifiFocus::PasswordAutoConnect);
                targets.push(WifiFocus::PasswordSubmit);
                targets.push(WifiFocus::PasswordCancel);
            }
        }
    } else if state_copy(state).2 {
        targets.push(WifiFocus::LocationSettings);
    }
    targets.push(WifiFocus::Rescan);
    targets.push(WifiFocus::Settings);
    targets
}

/// The stable Rune key for one focus target.
fn target_key(focus: WifiFocus) -> String {
    match focus {
        WifiFocus::Network(index) => format!("wifi-network-{index}"),
        WifiFocus::Password => String::from("wifi-password"),
        WifiFocus::PasswordAutoConnect => String::from("wifi-password-autoconnect"),
        WifiFocus::PasswordSubmit => String::from("wifi-password-submit"),
        WifiFocus::PasswordCancel => String::from("wifi-password-cancel"),
        WifiFocus::Rescan => String::from("wifi-rescan"),
        WifiFocus::Settings => String::from("wifi-settings"),
        WifiFocus::LocationSettings => String::from("wifi-location-settings"),
    }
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
    let key = target_key(focus);
    tx.focus_when_shown(key.clone(), false);
    if matches!(
        focus,
        WifiFocus::Network(_)
            | WifiFocus::Password
            | WifiFocus::PasswordAutoConnect
            | WifiFocus::PasswordSubmit
            | WifiFocus::PasswordCancel
    ) {
        tx.scroll_into_view(key);
    }
}

/// Activate the focused target, emitting only typed commands or shell actions.
fn activate_focused(state: &mut BarState, tx: &mut Tx) {
    let Some(focus) = state.wifi_focus else {
        return;
    };
    match focus {
        WifiFocus::Network(index) => activate_row(state, index, tx),
        WifiFocus::Password => tx.focus_when_shown("wifi-password", false),
        WifiFocus::PasswordAutoConnect => {
            state.wifi_password.connect_automatically = !state.wifi_password.connect_automatically;
            state.wifi_password.error = None;
        }
        WifiFocus::PasswordSubmit => submit_password(state, tx),
        WifiFocus::PasswordCancel => cancel_password(state, tx),
        WifiFocus::Rescan => {
            request_wifi(state, WifiCommand::Refresh);
        }
        WifiFocus::Settings => request_shell(state, ShellAction::WifiSettings),
        WifiFocus::LocationSettings => request_shell(state, ShellAction::LocationPrivacySettings),
    }
}

/// Select one network row and run its mapped action.
fn activate_row(state: &mut BarState, index: usize, tx: &mut Tx) {
    state.wifi_focus = Some(WifiFocus::Network(index));
    let Some(network) = state.tray.wifi.networks.get(index).cloned() else {
        return;
    };
    let ssid = network.ssid.trim().to_owned();
    match wifi_network_action(&network) {
        WifiRowAction::Disconnect => {
            state.wifi_password.close();
            request_wifi(state, WifiCommand::Disconnect);
        }
        WifiRowAction::ConnectSaved { profile } => {
            if state.wifi_password.open && state.wifi_password.ssid != ssid {
                state.wifi_password.close();
            }
            let sent = request_wifi(state, WifiCommand::ConnectSaved { profile });
            if sent {
                begin_connecting(state, &ssid, tx);
            }
        }
        WifiRowAction::ConnectOpen { ssid: target } => {
            if state.wifi_password.open && state.wifi_password.ssid != target {
                state.wifi_password.close();
            }
            let sent = request_wifi(
                state,
                WifiCommand::ConnectOpen {
                    ssid: target.clone(),
                },
            );
            if sent {
                begin_connecting(state, &target, tx);
            }
        }
        WifiRowAction::JoinPassword { ssid: target } => open_password(state, &target, tx),
        WifiRowAction::OpenSettings => {
            state.wifi_password.close();
            request_shell(state, ShellAction::WifiSettings);
        }
    }
}

/// Arm the bounded sixteen second connecting display with one wake_at.
fn begin_connecting(state: &mut BarState, ssid: &str, tx: &mut Tx) {
    let now = tx.clock();
    let deadline = if now.is_finite() {
        now + WIFI_CONNECTING_SECS
    } else {
        WIFI_CONNECTING_SECS
    };
    state.wifi_connecting = Some(WifiConnecting {
        ssid: String::from(ssid),
        deadline,
    });
    tx.wake_at(deadline);
}

/// Handle one root-preview key while the Wi-Fi detail card is expanded.
///
/// While the masked password field owns the focus cursor, Up/Down step out of
/// the field and Enter submits; every other key (typing, spaces, caret moves)
/// passes through to the field. Otherwise Up/Left and Down/Right step through
/// every visible target and Enter or Space activates it.
pub(super) fn key(state: &mut BarState, key: &Key, tx: &mut Tx) -> bool {
    if state.wifi_password.open && state.wifi_focus == Some(WifiFocus::Password) {
        return match key {
            Key::Up => {
                move_focus(state, -1, tx);
                true
            }
            Key::Down => {
                move_focus(state, 1, tx);
                true
            }
            Key::Enter => {
                submit_password(state, tx);
                true
            }
            _ => false,
        };
    }
    match key {
        Key::Up | Key::Left => {
            move_focus(state, -1, tx);
            true
        }
        Key::Down | Key::Right => {
            move_focus(state, 1, tx);
            true
        }
        Key::Enter if state.wifi_focus.is_some() => {
            activate_focused(state, tx);
            true
        }
        Key::Text(text) if text == " " && state.wifi_focus.is_some() => {
            activate_focused(state, tx);
            true
        }
        _ => false,
    }
}
