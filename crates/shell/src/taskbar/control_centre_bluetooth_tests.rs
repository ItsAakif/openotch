//! Bluetooth tile and inline detail-card tests.
//!
//! Every test drives fake Bluetooth, radio and shell channels; no test touches
//! a real Bluetooth radio, device, WinRT, SetupAPI or ioctl API. The Bluetooth
//! detail card lives inside the shared inline card below the parity tile grid,
//! with 30 DIP rows, five visible rows before scrolling, connected-first/alpha
//! rows, second-line states, battery only when reported, audio connect or
//! disconnect via the fake channel, or an honest limitation plus Settings link.

use std::sync::mpsc;

use openotch_platform::bluetooth::{
    BluetoothAudioRole, BluetoothAudioStatus, BluetoothCommand, BluetoothDevice,
    BluetoothSecondLine, BluetoothSnapshot, BluetoothTransport,
};
use openotch_platform::radios::RadioCommand;
use openotch_ui::rune::Key;
use openotch_ui::theme::{PanelTokens, Theme};
use openotch_ui::tokens;

use super::control_test_support::{
    element, focus, has_text, islands, keyed, open_control, open_stacked, press, send_key, themed,
};
use super::{BluetoothFocus, QuickPage, ShellAction};

/// One paired audio device for the supported-audio action tests.
fn paired_audio_device() -> BluetoothDevice {
    BluetoothDevice {
        id: String::from("bt-studio-buds"),
        address: String::from("AA:BB:CC:DD:EE:03"),
        name: String::from("Studio Buds"),
        connected: false,
        paired: true,
        transport: BluetoothTransport::Dual,
        audio_role: BluetoothAudioRole::Voice,
        audio_status: BluetoothAudioStatus::Disconnected,
        second_line: BluetoothSecondLine::Paired,
        battery_percent: None,
    }
}

#[test]
fn bluetooth_tile_shows_device_or_honest_state_and_truncates() {
    let mut state = islands();
    state.tray.radios.bluetooth = Some(true);
    let rt = open_control(state);
    let tile = element(&rt, "control-bluetooth");
    assert_eq!(
        tile.label.as_deref(),
        Some("Bluetooth: Rockerz 650 Pro, connected")
    );
    assert!(has_text(&rt, "Bluetooth"));
    assert!(has_text(&rt, "Rockerz 650 Pro"));
    assert_eq!(
        tile.fill,
        rt.state
            .tokens()
            .panel()
            .quick
            .tile_on_fill
            .unwrap_or(rt.state.tokens().panel().quick.tile_off_fill)
    );

    let mut state = islands();
    state.tray.radios.bluetooth = Some(true);
    state.tray.bluetooth.devices[0].name = String::from("A Very Long Bluetooth Headset Name Pro");
    let rt = open_control(state);
    assert_eq!(
        element(&rt, "control-bluetooth").label.as_deref(),
        Some("Bluetooth: A Very Long B..., connected")
    );
    assert!(has_text(&rt, "A Very Long B..."));

    let mut state = islands();
    state.tray.radios.bluetooth = Some(false);
    let rt = open_control(state);
    assert_eq!(
        element(&rt, "control-bluetooth").label.as_deref(),
        Some("Bluetooth: off")
    );
    assert!(has_text(&rt, "Bluetooth"));
    assert!(has_text(&rt, "Off"));
    assert_eq!(
        element(&rt, "control-bluetooth").fill,
        rt.state.tokens().panel().quick.tile_off_fill,
        "a stale connected snapshot never paints the radio-off tile as on"
    );

    let mut state = islands();
    state.tray.radios.bluetooth = Some(true);
    state.tray.bluetooth = super::model::BarTray::fixture_bluetooth_empty();
    let rt = open_control(state);
    assert_eq!(
        element(&rt, "control-bluetooth").label.as_deref(),
        Some("Bluetooth: on")
    );
    assert!(has_text(&rt, "On"));

    let mut state = islands();
    state.tray.radios.bluetooth = None;
    state.tray.bluetooth = BluetoothSnapshot::unavailable("Access denied by Windows");
    let rt = open_control(state);
    let tile = element(&rt, "control-bluetooth");
    assert_eq!(tile.label.as_deref(), Some("Bluetooth: unavailable"));
    assert!(!tile.focusable);
    assert!(!element(&rt, "control-bluetooth-icon").focusable);
    assert_eq!(tile.fill, tokens::BAR_QS_DISABLED_FILL);
}

#[test]
fn bluetooth_tile_expands_the_inline_card_in_every_theme_with_watch_and_refresh() {
    for (theme, accent) in [
        (Theme::Ios, tokens::ACCENT_CYAN),
        (Theme::Material, tokens::ACCENT_CYAN),
        (Theme::Haze, tokens::HAZE_ACCENT),
    ] {
        let mut state = themed(theme, accent);
        let (bluetooth_tx, bluetooth_rx) = mpsc::channel();
        let (radio_tx, radio_rx) = mpsc::channel();
        state.tray.bluetooth_tx = Some(bluetooth_tx);
        state.tray.radios_tx = Some(radio_tx);
        let mut rt = open_control(state);
        press(&mut rt, "control-bluetooth");
        assert_eq!(rt.state.quick_page, QuickPage::Bluetooth, "{theme:?}");
        assert!(rt.state.bluetooth_watching, "{theme:?} watches while open");
        assert!(rt.state.flyout.is_open(), "{theme:?} stays open");
        assert!(rt.find("bluetooth-detail").is_some(), "{theme:?}");
        assert!(
            rt.find("bluetooth-header").is_none(),
            "{theme:?} has no header"
        );
        assert!(rt.find("bluetooth-back").is_none(), "{theme:?}");
        assert!(
            rt.find("control-bluetooth").is_some(),
            "{theme:?} keeps tiles visible"
        );
        assert_eq!(
            bluetooth_rx.try_recv(),
            Ok(BluetoothCommand::SetWatching { active: true }),
            "{theme:?} watches while open"
        );
        assert_eq!(
            bluetooth_rx.try_recv(),
            Ok(BluetoothCommand::Refresh),
            "{theme:?}"
        );
        assert!(
            bluetooth_rx.try_recv().is_err(),
            "{theme:?} sends one refresh"
        );
        assert!(
            radio_rx.try_recv().is_err(),
            "{theme:?} body never toggles the radio"
        );
    }

    let mut state = themed(Theme::Nthing, tokens::NOTHING_ACCENT);
    let (bluetooth_tx, bluetooth_rx) = mpsc::channel();
    let (radio_tx, radio_rx) = mpsc::channel();
    state.tray.bluetooth_tx = Some(bluetooth_tx);
    state.tray.radios_tx = Some(radio_tx);
    let mut rt = open_stacked(state, PanelTokens::nothing());
    press(&mut rt, "control-bluetooth");
    assert_eq!(rt.state.quick_page, QuickPage::Bluetooth);
    assert!(rt.state.bluetooth_watching);
    assert_eq!(
        bluetooth_rx.try_recv(),
        Ok(BluetoothCommand::SetWatching { active: true })
    );
    assert_eq!(bluetooth_rx.try_recv(), Ok(BluetoothCommand::Refresh));
    assert!(radio_rx.try_recv().is_err());
    assert!(rt.find("bluetooth-detail").is_some());
}

#[test]
fn bluetooth_inline_card_renders_rows_battery_limitation_and_footer() {
    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    let rt = open_control(state);
    let ios = PanelTokens::ios();
    let quick = ios.quick;

    assert!(rt.find("bluetooth-list").is_some());
    assert_eq!(keyed(&rt, "bluetooth-device-").len(), 2);
    let connected = element(&rt, "bluetooth-device-0");
    assert_eq!(connected.role, "button");
    assert_eq!(connected.rect[3], quick.detail_row);
    assert_eq!(
        connected.label.as_deref(),
        Some(
            "Rockerz 650 Pro: audio/music, battery 20%, audio control unavailable, open Bluetooth settings"
        )
    );
    assert!(connected.focusable);
    let battery = element(&rt, "bluetooth-battery-0");
    assert_eq!(battery.text.as_deref(), Some("20%"));
    assert!(has_text(&rt, "audio/music"));

    let paired = element(&rt, "bluetooth-device-1");
    assert_eq!(paired.role, "status");
    assert_eq!(paired.rect[3], quick.detail_row);
    assert_eq!(paired.label.as_deref(), Some("Travel Mouse: Paired"));
    assert!(
        !paired.focusable,
        "non-audio paired rows are honest info rows, never inert focusable rows"
    );
    assert!(
        rt.find("bluetooth-battery-1").is_none(),
        "a device without a reported battery paints no percentage"
    );
    assert_eq!(keyed(&rt, "bluetooth-battery-").len(), 1);
    assert!(has_text(&rt, "Travel Mouse"));
    assert!(has_text(&rt, "Paired"));

    // Audio control is unsupported by the production backend, so the card
    // shows the honest limitation copy and the Settings footer link.
    let limitation = element(&rt, "bluetooth-limitation");
    assert_eq!(
        limitation.label.as_deref(),
        Some("Audio control unavailable. Open Bluetooth settings.")
    );
    assert!(has_text(
        &rt,
        "Audio control unavailable. Open Bluetooth settings."
    ));

    assert_eq!(
        element(&rt, "bluetooth-refresh").label.as_deref(),
        Some("Refresh Bluetooth devices")
    );
    assert_eq!(
        element(&rt, "bluetooth-settings").label.as_deref(),
        Some("Bluetooth settings")
    );
    assert_eq!(
        element(&rt, "island-panel-control").rect[3],
        382.0,
        "two 30 DIP rows, limitation notice, footer and the 2x3 grid"
    );
    assert!(rt.find("control-bluetooth").is_some());
    assert!(rt.find("bluetooth-battery-note").is_none());

    let mut short = islands();
    short.tray.bluetooth = super::model::BarTray::fixture_bluetooth_empty();
    short.quick_page = QuickPage::Bluetooth;
    let rt = open_control(short);
    assert_eq!(
        element(&rt, "island-panel-control").rect[3],
        346.0,
        "empty state block matches the two-row content height"
    );
    assert!(rt.find("bluetooth-state").is_some());
}

#[test]
fn bluetooth_audio_rows_emit_connect_and_disconnect_when_supported() {
    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    let mut snapshot = super::model::BarTray::fixture_bluetooth();
    snapshot.audio_control_supported = true;
    snapshot.devices.insert(1, paired_audio_device());
    state.tray.bluetooth = snapshot.clone();
    let (bluetooth_tx, bluetooth_rx) = mpsc::channel();
    state.tray.bluetooth_tx = Some(bluetooth_tx);
    let mut rt = open_control(state);
    assert!(rt.find("bluetooth-limitation").is_none());
    assert_eq!(
        element(&rt, "bluetooth-device-0").label.as_deref(),
        Some("Rockerz 650 Pro: audio/music, battery 20%, disconnect audio")
    );
    assert_eq!(element(&rt, "bluetooth-device-0").role, "button");
    assert_eq!(
        element(&rt, "bluetooth-device-1").label.as_deref(),
        Some("Studio Buds: Paired, connect audio")
    );
    assert_eq!(element(&rt, "bluetooth-device-1").role, "button");
    assert!(element(&rt, "bluetooth-device-1").focusable);
    assert_eq!(element(&rt, "bluetooth-device-2").role, "status");
    assert!(!element(&rt, "bluetooth-device-2").focusable);

    // Connected audio row disconnects; paired audio row connects; no optimistic flip.
    press(&mut rt, "bluetooth-device-0");
    assert_eq!(
        bluetooth_rx.try_recv(),
        Ok(BluetoothCommand::DisconnectAudio {
            id: String::from("bt-rockerz-650-pro")
        })
    );
    assert_eq!(rt.state.tray.bluetooth, snapshot, "click never flips state");
    rt.frame(0.0);
    press(&mut rt, "bluetooth-device-1");
    assert_eq!(
        bluetooth_rx.try_recv(),
        Ok(BluetoothCommand::ConnectAudio {
            id: String::from("bt-studio-buds")
        })
    );
    assert_eq!(rt.state.tray.bluetooth, snapshot, "click never flips state");
    assert!(bluetooth_rx.try_recv().is_err());

    // Worker snapshots carry the pending second-line state; pending rows are
    // shown as Connecting.../Disconnecting... and are never focusable actions.
    let mut pending = snapshot.clone();
    pending.devices[0].audio_status = BluetoothAudioStatus::Disconnecting;
    pending.devices[0].second_line = BluetoothSecondLine::Disconnecting;
    pending.devices[1].audio_status = BluetoothAudioStatus::Connecting;
    pending.devices[1].second_line = BluetoothSecondLine::Connecting;
    rt.update(|state, _| {
        assert!(state.apply_bluetooth_snapshot(pending.clone()));
    });
    rt.frame(0.0);
    assert!(has_text(&rt, "Disconnecting..."));
    assert!(has_text(&rt, "Connecting..."));
    for index in [0, 1] {
        let row = element(&rt, &format!("bluetooth-device-{index}"));
        assert_eq!(row.role, "status", "pending row {index} is an info row");
        assert!(!row.focusable, "pending row {index} never accepts focus");
    }
    // Focus stepping skips the pending info rows and lands on the footer.
    focus(&mut rt, "control-bluetooth");
    send_key(&mut rt, Key::Down);
    assert_eq!(rt.state.bluetooth_focus, Some(BluetoothFocus::Refresh));
    assert!(bluetooth_rx.try_recv().is_err());
}

#[test]
fn bluetooth_audio_row_unsupported_shows_limitation_and_routes_to_settings() {
    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    let (bluetooth_tx, bluetooth_rx) = mpsc::channel();
    let (shell_tx, shell_rx) = mpsc::channel();
    state.tray.bluetooth_tx = Some(bluetooth_tx);
    state.shell_tx = Some(shell_tx);
    let before = state.tray.bluetooth.clone();
    assert!(!before.audio_control_supported);
    let mut rt = open_control(state);
    assert!(rt.find("bluetooth-limitation").is_some());
    assert_eq!(
        element(&rt, "bluetooth-device-0").label.as_deref(),
        Some(
            "Rockerz 650 Pro: audio/music, battery 20%, audio control unavailable, open Bluetooth settings"
        )
    );

    press(&mut rt, "bluetooth-device-0");
    assert_eq!(
        shell_rx.try_recv(),
        Ok(ShellAction::BluetoothSettings),
        "unsupported audio row routes to Bluetooth settings"
    );
    assert!(
        bluetooth_rx.try_recv().is_err(),
        "unsupported backend never receives a fake audio command"
    );
    assert_eq!(
        rt.state.tray.bluetooth, before,
        "the unsupported audio click never flips device state"
    );
    assert!(!rt.state.flyout.is_open());
}

#[test]
fn bluetooth_card_has_no_pair_unpair_or_add_device_controls_or_keys() {
    for supported in [false, true] {
        let mut state = islands();
        state.quick_page = QuickPage::Bluetooth;
        let mut snapshot = super::model::BarTray::fixture_bluetooth();
        snapshot.audio_control_supported = supported;
        state.tray.bluetooth = snapshot;
        let rt = open_control(state);
        for element in rt.elements() {
            let Some(key) = element.key.as_deref() else {
                continue;
            };
            let lower = key.to_ascii_lowercase();
            for forbidden in ["pair", "unpair", "add-device", "add_device"] {
                assert!(
                    !lower.contains(forbidden),
                    "no pair/unpair/add key: {key} (supported={supported})"
                );
            }
            if element.focusable && lower.starts_with("bluetooth-") {
                assert!(
                    lower.starts_with("bluetooth-device-")
                        || matches!(lower.as_str(), "bluetooth-refresh" | "bluetooth-settings"),
                    "only actionable controls are focusable: {key}"
                );
            }
        }
        for forbidden_copy in [
            "Add device",
            "Pair",
            "Pair device",
            "Unpair",
            "Unpair device",
            "Forget",
        ] {
            assert!(
                !has_text(&rt, forbidden_copy),
                "no {forbidden_copy} control copy in the Bluetooth card"
            );
        }
        assert!(has_text(&rt, "Bluetooth settings"));
    }
}

#[test]
fn bluetooth_battery_note_shows_when_no_connected_device_reports_percent() {
    // Connected device without a reported percentage: honest note, no percent.
    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    let mut snapshot = super::model::BarTray::fixture_bluetooth();
    snapshot.devices[0].battery_percent = None;
    state.tray.bluetooth = snapshot;
    let rt = open_control(state);
    assert!(rt.find("bluetooth-battery-0").is_none());
    let note = element(&rt, "bluetooth-battery-note");
    assert_eq!(note.label.as_deref(), Some("No battery reported"));
    assert!(has_text(&rt, "No battery reported"));

    // Paired-only devices: still an honest no-battery note.
    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    let mut snapshot = super::model::BarTray::fixture_bluetooth();
    snapshot.devices.truncate(1);
    snapshot.devices[0].connected = false;
    snapshot.devices[0].second_line = BluetoothSecondLine::Paired;
    snapshot.devices[0].audio_status = BluetoothAudioStatus::Disconnected;
    snapshot.devices[0].battery_percent = None;
    state.tray.bluetooth = snapshot;
    let rt = open_control(state);
    assert!(rt.find("bluetooth-battery-note").is_some());
    assert!(has_text(&rt, "No battery reported"));

    // Radio off hides the list and its battery note.
    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    state.tray.radios.bluetooth = Some(false);
    let rt = open_control(state);
    assert!(rt.find("bluetooth-battery-note").is_none());
    assert!(rt.find("bluetooth-list").is_none());
    assert!(rt.find("bluetooth-limitation").is_none());
    assert!(has_text(&rt, "Bluetooth is off"));
}

#[test]
fn radio_icon_refresh_settings_emit_typed_commands() {
    let mut state = islands();
    let (radio_tx, radio_rx) = mpsc::channel();
    let (bluetooth_tx, bluetooth_rx) = mpsc::channel();
    let (shell_tx, shell_rx) = mpsc::channel();
    state.tray.radios_tx = Some(radio_tx);
    state.tray.bluetooth_tx = Some(bluetooth_tx);
    state.shell_tx = Some(shell_tx);
    let mut rt = open_control(state);

    press(&mut rt, "control-bluetooth-icon");
    assert_eq!(
        radio_rx.try_recv(),
        Ok(RadioCommand::Set {
            wifi: false,
            on: false
        })
    );
    assert!(radio_rx.try_recv().is_err());
    assert_eq!(
        rt.state.radio_pending.map(|pending| pending.target.on),
        Some(false)
    );

    press(&mut rt, "control-bluetooth");
    assert_eq!(
        bluetooth_rx.try_recv(),
        Ok(BluetoothCommand::SetWatching { active: true })
    );
    assert_eq!(bluetooth_rx.try_recv(), Ok(BluetoothCommand::Refresh));
    press(&mut rt, "bluetooth-refresh");
    assert_eq!(bluetooth_rx.try_recv(), Ok(BluetoothCommand::Refresh));
    assert!(bluetooth_rx.try_recv().is_err());

    press(&mut rt, "bluetooth-settings");
    assert_eq!(
        bluetooth_rx.try_recv(),
        Ok(BluetoothCommand::SetWatching { active: false }),
        "settings redirect stops watching"
    );
    assert_eq!(shell_rx.try_recv(), Ok(ShellAction::BluetoothSettings));
    assert!(!rt.state.flyout.is_open(), "settings link closes the panel");

    let state = islands();
    let before = state.tray.bluetooth.clone();
    let mut rt = open_control(state);
    press(&mut rt, "control-bluetooth-icon");
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("Radio control is unavailable in this run")
    );
    press(&mut rt, "control-bluetooth");
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("Bluetooth control is unavailable in this run")
    );
    assert_eq!(
        rt.state.tray.bluetooth, before,
        "missing worker never invents device state"
    );

    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    let (tx, rx) = mpsc::channel();
    drop(rx);
    state.tray.bluetooth_tx = Some(tx);
    let mut rt = open_control(state);
    press(&mut rt, "bluetooth-refresh");
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("The Bluetooth worker has stopped")
    );
    assert_eq!(
        rt.state.tray.bluetooth,
        BluetoothSnapshot::unavailable("The Bluetooth worker has stopped")
    );
}

#[test]
fn bluetooth_watch_stops_on_collapse_close_switch_settings_and_dismiss() {
    for (label, dismiss) in [
        ("focus lost", super::DismissReason::FocusLost),
        ("outside click", super::DismissReason::OutsideClick),
    ] {
        let mut state = islands();
        let (bluetooth_tx, bluetooth_rx) = mpsc::channel();
        state.tray.bluetooth_tx = Some(bluetooth_tx);
        let mut rt = open_control(state);
        press(&mut rt, "control-bluetooth");
        assert_eq!(
            bluetooth_rx.try_recv(),
            Ok(BluetoothCommand::SetWatching { active: true })
        );
        assert_eq!(bluetooth_rx.try_recv(), Ok(BluetoothCommand::Refresh));
        assert!(super::dismiss_transient(&mut rt.state, dismiss));
        assert_eq!(
            bluetooth_rx.try_recv(),
            Ok(BluetoothCommand::SetWatching { active: false }),
            "{label} stops watching"
        );
        assert!(!rt.state.bluetooth_watching, "{label}");
        assert_eq!(rt.state.quick_page, QuickPage::Root);
        assert_eq!(rt.state.bluetooth_focus, None);
    }

    // Switching from Bluetooth to the Wi-Fi tile stops the Bluetooth watch.
    let mut state = islands();
    let (bluetooth_tx, bluetooth_rx) = mpsc::channel();
    let (wifi_tx, wifi_rx) = mpsc::channel();
    state.tray.bluetooth_tx = Some(bluetooth_tx);
    state.tray.wifi_tx = Some(wifi_tx);
    let mut rt = open_control(state);
    press(&mut rt, "control-bluetooth");
    assert_eq!(
        bluetooth_rx.try_recv(),
        Ok(BluetoothCommand::SetWatching { active: true })
    );
    assert_eq!(bluetooth_rx.try_recv(), Ok(BluetoothCommand::Refresh));
    press(&mut rt, "control-wifi");
    assert_eq!(rt.state.quick_page, QuickPage::Wifi);
    assert_eq!(
        bluetooth_rx.try_recv(),
        Ok(BluetoothCommand::SetWatching { active: false })
    );
    assert!(!rt.state.bluetooth_watching);
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(openotch_platform::wifi::WifiCommand::SetWatching { active: true })
    );
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(openotch_platform::wifi::WifiCommand::Refresh)
    );

    // Esc collapse stops watching and returns focus to the tile.
    let mut state = islands();
    let (bluetooth_tx, bluetooth_rx) = mpsc::channel();
    state.tray.bluetooth_tx = Some(bluetooth_tx);
    let mut rt = open_control(state);
    press(&mut rt, "control-bluetooth");
    assert_eq!(
        bluetooth_rx.try_recv(),
        Ok(BluetoothCommand::SetWatching { active: true })
    );
    assert_eq!(bluetooth_rx.try_recv(), Ok(BluetoothCommand::Refresh));
    focus(&mut rt, "control-bluetooth");
    send_key(&mut rt, Key::Escape);
    assert_eq!(rt.state.quick_page, QuickPage::Root);
    assert!(!rt.state.bluetooth_watching);
    assert_eq!(
        bluetooth_rx.try_recv(),
        Ok(BluetoothCommand::SetWatching { active: false })
    );
    rt.frame(0.0);
    assert!(element(&rt, "control-bluetooth").focused);

    // Collapsing by pressing the active tile also stops watching.
    let mut state = islands();
    let (bluetooth_tx, bluetooth_rx) = mpsc::channel();
    state.tray.bluetooth_tx = Some(bluetooth_tx);
    let mut rt = open_control(state);
    press(&mut rt, "control-bluetooth");
    assert_eq!(
        bluetooth_rx.try_recv(),
        Ok(BluetoothCommand::SetWatching { active: true })
    );
    assert_eq!(bluetooth_rx.try_recv(), Ok(BluetoothCommand::Refresh));
    press(&mut rt, "control-bluetooth");
    assert_eq!(rt.state.quick_page, QuickPage::Root);
    assert_eq!(
        bluetooth_rx.try_recv(),
        Ok(BluetoothCommand::SetWatching { active: false })
    );
}

#[test]
fn escape_and_focus_loss_collapse_the_bluetooth_detail_then_close() {
    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    state.bluetooth_focus = Some(BluetoothFocus::Refresh);
    let mut rt = open_control(state);
    rt.update(|_, tx| tx.focus_when_shown("control-bluetooth", false));
    rt.frame(0.0);
    send_key(&mut rt, Key::Escape);
    assert_eq!(rt.state.quick_page, QuickPage::Root);
    assert_eq!(rt.state.bluetooth_focus, None);
    assert!(rt.state.flyout.is_open());
    send_key(&mut rt, Key::Escape);
    assert!(
        !rt.state.flyout.is_open(),
        "second Esc closes Quick Settings"
    );

    for reason in [
        super::DismissReason::FocusLost,
        super::DismissReason::OutsideClick,
    ] {
        let mut state = islands();
        let frame = super::islands::frame(&state);
        state.flyout = super::FlyoutState::open(super::FlyoutKind::QuickSettings, frame.right);
        state.quick_page = QuickPage::Bluetooth;
        state.bluetooth_focus = Some(BluetoothFocus::Device(1));
        state.wifi_focus = Some(super::WifiFocus::Network(0));
        assert!(super::dismiss_transient(&mut state, reason));
        assert!(!state.flyout.is_open(), "{reason:?} closes Quick Settings");
        assert_eq!(state.quick_page, QuickPage::Root, "{reason:?}");
        assert_eq!(state.bluetooth_focus, None, "{reason:?}");
        assert_eq!(state.wifi_focus, None, "{reason:?}");
    }
}

#[test]
fn bluetooth_detail_focus_keys_activate_rows_footer_and_skip_info_rows() {
    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    let (bluetooth_tx, bluetooth_rx) = mpsc::channel();
    let (shell_tx, shell_rx) = mpsc::channel();
    state.tray.bluetooth_tx = Some(bluetooth_tx);
    state.shell_tx = Some(shell_tx);
    let mut rt = open_control(state);
    focus(&mut rt, "control-bluetooth");
    send_key(&mut rt, Key::Down);
    assert_eq!(
        rt.state.bluetooth_focus,
        Some(BluetoothFocus::Device(0)),
        "the audio row is the first actionable row"
    );
    assert!(element(&rt, "bluetooth-device-0").border_color.is_some());
    // Travel Mouse (index 1) is a non-audio info row: the cursor skips it.
    send_key(&mut rt, Key::Down);
    assert_eq!(rt.state.bluetooth_focus, Some(BluetoothFocus::Refresh));
    assert!(!element(&rt, "bluetooth-device-1").focusable);
    send_key(&mut rt, Key::Text(String::from(" ")));
    assert_eq!(bluetooth_rx.try_recv(), Ok(BluetoothCommand::Refresh));
    send_key(&mut rt, Key::Down);
    assert_eq!(rt.state.bluetooth_focus, Some(BluetoothFocus::Settings));
    send_key(&mut rt, Key::Enter);
    assert_eq!(shell_rx.try_recv(), Ok(ShellAction::BluetoothSettings));
    assert!(!rt.state.flyout.is_open());

    // Up from the tile wraps to the last footer target instead of a dead row.
    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    let mut rt = open_control(state);
    focus(&mut rt, "control-bluetooth");
    send_key(&mut rt, Key::Up);
    assert_eq!(rt.state.bluetooth_focus, Some(BluetoothFocus::Settings));
    send_key(&mut rt, Key::Escape);
    assert_eq!(rt.state.quick_page, QuickPage::Root);
    rt.frame(0.0);
    assert!(element(&rt, "control-bluetooth").focused);
}

#[test]
fn bluetooth_stale_snapshot_clears_focus_and_identical_snapshot_is_inert() {
    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    state.bluetooth_watching = true;
    state.bluetooth_focus = Some(BluetoothFocus::Device(0));
    let fixture = state.tray.bluetooth.clone();
    assert!(!state.apply_bluetooth_snapshot(fixture.clone()));
    assert_eq!(
        state.bluetooth_focus,
        Some(BluetoothFocus::Device(0)),
        "an unchanged snapshot keeps the focus"
    );
    let mut reduced = fixture.clone();
    reduced.devices.remove(0);
    assert!(state.apply_bluetooth_snapshot(reduced.clone()));
    assert_eq!(
        state.bluetooth_focus, None,
        "a snapshot dropping the focused row clears stale focus"
    );
    assert_eq!(state.tray.bluetooth, reduced);

    // Radio off makes the list hidden: a snapshot clears device focus too.
    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    state.tray.radios.bluetooth = Some(false);
    state.bluetooth_focus = Some(BluetoothFocus::Device(0));
    assert!(state.apply_bluetooth_snapshot(fixture.clone()));
    assert_eq!(state.bluetooth_focus, None);
}

#[test]
fn bluetooth_detail_states_have_honest_copy_inside_the_inline_card() {
    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    state.tray.radios.bluetooth = Some(true);
    state.tray.bluetooth = BluetoothSnapshot::empty();
    let rt = open_control(state);
    assert!(has_text(&rt, "Reading Bluetooth devices..."));
    assert!(has_text(
        &rt,
        "Windows is listing paired Bluetooth devices."
    ));
    assert!(rt.find("bluetooth-state").is_some());
    assert!(rt.find("bluetooth-detail").is_some());

    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    state.tray.bluetooth = super::model::BarTray::fixture_bluetooth_empty();
    let rt = open_control(state);
    assert!(has_text(&rt, "No paired devices"));
    assert!(has_text(&rt, "Pair a device in Windows Settings."));

    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    state.tray.radios.bluetooth = Some(false);
    let rt = open_control(state);
    assert!(has_text(&rt, "Bluetooth is off"));
    assert!(has_text(&rt, "Turn Bluetooth on to see devices."));
    assert!(rt.find("bluetooth-list").is_none());

    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    state.tray.radios.bluetooth = Some(true);
    state.tray.bluetooth = BluetoothSnapshot::unavailable("Access denied by Windows");
    let (shell_tx, shell_rx) = mpsc::channel();
    state.shell_tx = Some(shell_tx);
    let mut rt = open_control(state);
    assert!(has_text(&rt, "Access denied by Windows"));
    assert!(has_text(&rt, "Allow Bluetooth access in Windows Settings."));
    press(&mut rt, "bluetooth-settings");
    assert_eq!(shell_rx.try_recv(), Ok(ShellAction::BluetoothSettings));

    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    state.tray.radios.bluetooth = Some(true);
    state.tray.bluetooth =
        BluetoothSnapshot::unavailable("The Windows Bluetooth service is not running");
    let rt = open_control(state);
    assert!(has_text(&rt, "Bluetooth unavailable"));
    assert!(has_text(
        &rt,
        "The Windows Bluetooth service is not running"
    ));

    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    state.tray.bluetooth.reason = Some(String::from(
        "Access denied by Windows: allow Bluetooth access in Settings",
    ));
    let rt = open_control(state);
    assert!(rt.find("bluetooth-notice").is_some());
    assert!(rt.find("bluetooth-list").is_some());
}

#[test]
fn bluetooth_rows_report_battery_only_when_present_and_long_lists_scroll() {
    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    let mut snapshot = super::model::BarTray::fixture_bluetooth();
    for index in 0..12 {
        snapshot.devices.push(BluetoothDevice {
            id: format!("bt-extra-{index:02}"),
            address: format!("AA:BB:CC:DD:EE:{index:02X}"),
            name: format!("Device {index:02}"),
            connected: false,
            paired: true,
            transport: BluetoothTransport::LowEnergy,
            audio_role: BluetoothAudioRole::NotAudio,
            audio_status: BluetoothAudioStatus::NotAudio,
            second_line: BluetoothSecondLine::Paired,
            battery_percent: None,
        });
    }
    state.tray.bluetooth = snapshot;
    let (bluetooth_tx, _bluetooth_rx) = mpsc::channel();
    state.tray.bluetooth_tx = Some(bluetooth_tx);
    let rt = open_control(state);
    let panel = element(&rt, "island-panel-control").rect;
    assert!(panel[3] <= 476.0);
    let list = element(&rt, "bluetooth-list");
    let ios = PanelTokens::ios();
    let expected = 5.0 * ios.quick.detail_row + 4.0 * ios.device.list_gap;
    assert_eq!(
        list.rect[3], expected,
        "five visible 30 DIP rows before scroll"
    );
    assert!(list.scroll_axes[1]);
    assert!(rt.find("bluetooth-battery-1").is_none());

    // Without a long list the two fixture rows fit and show battery only once.
    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    let rt = open_control(state);
    assert_eq!(
        element(&rt, "bluetooth-device-0").label.as_deref(),
        Some(
            "Rockerz 650 Pro: audio/music, battery 20%, audio control unavailable, open Bluetooth settings"
        )
    );
    assert_eq!(
        element(&rt, "bluetooth-device-1").label.as_deref(),
        Some("Travel Mouse: Paired")
    );
    assert_eq!(
        element(&rt, "bluetooth-battery-0").text.as_deref(),
        Some("20%")
    );
    assert!(rt.find("bluetooth-battery-1").is_none());
}

#[test]
fn bluetooth_detail_fits_all_four_themes_with_token_geometry() {
    for (theme, accent) in [
        (Theme::Ios, tokens::ACCENT_CYAN),
        (Theme::Material, tokens::ACCENT_CYAN),
        (Theme::Haze, tokens::HAZE_ACCENT),
    ] {
        let mut state = themed(theme, accent);
        state.quick_page = QuickPage::Bluetooth;
        let rt = open_control(state);
        let panel_tokens = rt.state.tokens().panel();
        let quick = panel_tokens.quick;
        let device = panel_tokens.device;
        assert_eq!(
            element(&rt, "bluetooth-device-0").rect[3],
            quick.detail_row,
            "{theme:?}"
        );
        assert_eq!(
            element(&rt, "bluetooth-refresh").rect[3],
            device.button_h,
            "{theme:?}"
        );
        assert_eq!(
            element(&rt, "bluetooth-settings").rect[3],
            device.button_h,
            "{theme:?}"
        );
        assert!(rt.find("bluetooth-list").is_some(), "{theme:?}");
        assert!(rt.find("bluetooth-limitation").is_some(), "{theme:?}");
        let panel = element(&rt, "island-panel-control");
        assert!(panel.rect[3] <= 480.0, "{theme:?} fits its room");
        assert_eq!(
            element(&rt, "bluetooth-battery-0").text.as_deref(),
            Some("20%")
        );
        assert!(rt.find("bluetooth-battery-1").is_none(), "{theme:?}");
        let list = element(&rt, "bluetooth-list").rect;
        for name in ["Rockerz 650 Pro", "audio/music", "Travel Mouse"] {
            assert!(
                rt.elements()
                    .iter()
                    .filter(|element| {
                        element.text.as_deref() == Some(name)
                            && element.rect[1] >= list[1] - 0.5
                            && element.rect[1] + element.rect[3] <= list[1] + list[3] + 0.5
                    })
                    .all(|element| !element.text_cut),
                "{theme:?} shows the full {name} in its row"
            );
        }
    }

    let mut state = themed(Theme::Nthing, tokens::NOTHING_ACCENT);
    state.quick_page = QuickPage::Bluetooth;
    let quick = PanelTokens::nothing().quick;
    let rt = open_stacked(state, PanelTokens::nothing());
    assert_eq!(element(&rt, "bluetooth-device-0").rect[3], quick.detail_row);
    assert!(rt.find("bluetooth-list").is_some());
    assert!(rt.find("bluetooth-limitation").is_some());
    assert!(rt.find("bluetooth-settings").is_some());
    assert_eq!(
        element(&rt, "bluetooth-battery-0").text.as_deref(),
        Some("20%")
    );
    assert!(rt.find("bluetooth-battery-1").is_none());
    let list = element(&rt, "bluetooth-list").rect;
    for name in ["Rockerz 650 Pro", "audio/music"] {
        assert!(
            rt.elements()
                .iter()
                .filter(|element| {
                    element.text.as_deref() == Some(name)
                        && element.rect[1] >= list[1] - 0.5
                        && element.rect[1] + element.rect[3] <= list[1] + list[3] + 0.5
                })
                .all(|element| !element.text_cut),
            "Nothing shows the full {name} in its row"
        );
    }
}
