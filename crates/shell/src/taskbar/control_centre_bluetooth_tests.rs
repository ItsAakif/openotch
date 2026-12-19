//! Bluetooth tile and inline detail-card tests.
//!
//! Every test drives fake Bluetooth, radio and shell channels; no test touches
//! a real Bluetooth radio, device or WinRT API. The Bluetooth page content now
//! lives inside the shared inline detail card below the parity tile grid, with
//! 30 DIP rows and five visible rows before scrolling.

use std::sync::mpsc;

use openotch_platform::bluetooth::{BluetoothCommand, BluetoothSnapshot};
use openotch_platform::radios::RadioCommand;
use openotch_ui::rune::Key;
use openotch_ui::theme::{PanelTokens, Theme};
use openotch_ui::tokens;

use super::control_test_support::{
    element, has_text, islands, keyed, open_control, open_stacked, press, send_key, themed,
};
use super::{BluetoothFocus, QuickPage, ShellAction};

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
    assert!(has_text(&rt, "Rockerz 650 Pro"));
    assert!(has_text(&rt, "Connected"));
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
fn bluetooth_tile_expands_the_inline_card_in_every_theme_with_one_refresh() {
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
    assert_eq!(bluetooth_rx.try_recv(), Ok(BluetoothCommand::Refresh));
    assert!(radio_rx.try_recv().is_err());
    assert!(rt.find("bluetooth-detail").is_some());
}

#[test]
fn bluetooth_inline_card_renders_rows_battery_only_when_reported_and_actions() {
    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    let rt = open_control(state);
    let ios = PanelTokens::ios();
    let quick = ios.quick;

    assert!(rt.find("bluetooth-list").is_some());
    assert_eq!(keyed(&rt, "bluetooth-device-").len(), 2);
    let connected = element(&rt, "bluetooth-device-0");
    assert_eq!(connected.role, "status");
    assert_eq!(connected.rect[3], quick.detail_row);
    assert_eq!(
        connected.label.as_deref(),
        Some("Rockerz 650 Pro: Connected, battery 20%")
    );
    assert!(connected.focusable);
    let battery = element(&rt, "bluetooth-battery-0");
    assert_eq!(battery.text.as_deref(), Some("20%"));
    assert!(has_text(&rt, "Connected"));

    let paired = element(&rt, "bluetooth-device-1");
    assert_eq!(paired.role, "status");
    assert_eq!(paired.rect[3], quick.detail_row);
    assert_eq!(paired.label.as_deref(), Some("Travel Mouse: Paired"));
    assert!(paired.focusable);
    assert!(
        rt.find("bluetooth-battery-1").is_none(),
        "a device without a reported battery paints no percentage"
    );
    assert_eq!(
        keyed(&rt, "bluetooth-battery-").len(),
        1,
        "only the device with Some(20) paints a battery figure"
    );
    assert!(has_text(&rt, "Travel Mouse"));
    assert!(has_text(&rt, "Paired"));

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
        346.0,
        "two 30 DIP rows, footer and the 2x3 grid"
    );
    assert!(rt.find("control-bluetooth").is_some());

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
    assert_eq!(bluetooth_rx.try_recv(), Ok(BluetoothCommand::Refresh));
    press(&mut rt, "bluetooth-refresh");
    assert_eq!(bluetooth_rx.try_recv(), Ok(BluetoothCommand::Refresh));
    assert!(bluetooth_rx.try_recv().is_err());

    press(&mut rt, "bluetooth-settings");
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
        let panel = element(&rt, "island-panel-control");
        assert!(panel.rect[3] <= 480.0, "{theme:?} fits its room");
        assert_eq!(
            element(&rt, "bluetooth-battery-0").text.as_deref(),
            Some("20%")
        );
        assert!(rt.find("bluetooth-battery-1").is_none(), "{theme:?}");
        let list = element(&rt, "bluetooth-list").rect;
        for name in ["Rockerz 650 Pro", "Travel Mouse"] {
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
    assert!(rt.find("bluetooth-settings").is_some());
    assert_eq!(
        element(&rt, "bluetooth-battery-0").text.as_deref(),
        Some("20%")
    );
    assert!(rt.find("bluetooth-battery-1").is_none());
    let list = element(&rt, "bluetooth-list").rect;
    assert!(
        rt.elements()
            .iter()
            .filter(|element| {
                element.text.as_deref() == Some("Rockerz 650 Pro")
                    && element.rect[1] >= list[1] - 0.5
                    && element.rect[1] + element.rect[3] <= list[1] + list[3] + 0.5
            })
            .all(|element| !element.text_cut),
        "Nothing shows the full connected device name"
    );
}
