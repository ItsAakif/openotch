//! Bluetooth tile label and device-page tests.
//!
//! Every test drives fake Bluetooth, radio and shell channels; no test touches
//! a real Bluetooth radio, device or WinRT API. The tests cover the tile's
//! connected-device/honest states and truncation, page open refresh, the radio
//! toggle through the radio worker, Refresh, the Bluetooth settings link,
//! battery text only when a value was reported, Back/Esc layering and the
//! loading/empty/radio-off/denied/unavailable copy across all four themes.

use std::sync::mpsc;

use openotch_platform::bluetooth::{BluetoothCommand, BluetoothDevice, BluetoothSnapshot};
use openotch_platform::radios::RadioCommand;
use openotch_ui::rune::{Key, Runtime};
use openotch_ui::theme::{PanelTokens, RimStyle, Theme};
use openotch_ui::tokens;

use super::control_test_support::{
    element, has_text, islands, keyed, open_control, open_stacked, press, send_key, text_element,
    themed,
};
use super::panels::PanelRoom;
use super::{BarState, BluetoothFocus, QuickPage, ShellAction};

fn open_bluetooth(mut state: BarState) -> Runtime<BarState> {
    state.quick_page = QuickPage::Bluetooth;
    state.bluetooth_focus = None;
    let mut rt = open_control(state);
    rt.update(|_, tx| tx.focus_when_shown("bluetooth-back", false));
    rt.frame(0.0);
    rt
}

/// The natural Bluetooth page height for a state, derived from its tokens.
fn expected_page_height(state: &BarState, panel: &PanelTokens) -> f32 {
    let device = &panel.device;
    let count = state.tray.bluetooth.devices.len().min(32) as f32;
    let list = if state.tray.radios.bluetooth == Some(false)
        || !state.tray.bluetooth.available
        || count == 0.0
    {
        device.empty_h
    } else {
        count * device.row + (count - 1.0).max(0.0) * device.list_gap
    };
    let rim = if matches!(panel.rim_style, RimStyle::FilledPlate) {
        panel.rim * 2.0
    } else {
        0.0
    };
    panel.padding * 2.0
        + rim
        + device.header
        + device.section_gap
        + device.row
        + device.section_gap
        + list
        + device.section_gap
        + device.button_h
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
    assert_eq!(tile.fill, tokens::BAR_QS_DISABLED_FILL);
}

#[test]
fn bluetooth_tile_press_opens_page_in_every_theme_and_requests_one_refresh() {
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
        assert!(rt.find("bluetooth-header").is_some(), "{theme:?}");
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
            "{theme:?} never toggles the radio from the tile"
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
    assert!(rt.find("bluetooth-header").is_some());
}

#[test]
fn bluetooth_page_renders_header_toggle_rows_battery_only_when_reported_and_actions() {
    let rt = open_bluetooth(islands());
    let device = PanelTokens::ios().device;

    let back = element(&rt, "bluetooth-back");
    assert_eq!(back.role, "button");
    assert_eq!(back.label.as_deref(), Some("Back"));
    assert!(back.focusable);
    assert_eq!((back.rect[2], back.rect[3]), (device.back, device.back));
    assert!(back.rect[2] >= 32.0, "Back meets the 32 pt hit floor");
    let header = element(&rt, "bluetooth-header");
    assert_eq!((header.rect[3], device.header), (44.0, 44.0));

    let radio = element(&rt, "bluetooth-radio");
    assert_eq!(radio.role, "switch");
    assert_eq!(radio.label.as_deref(), Some("Bluetooth: on"));
    assert!(radio.focusable);
    assert_eq!((radio.rect[3], device.row), (48.0, 48.0));

    assert!(rt.find("bluetooth-list").is_some());
    assert_eq!(keyed(&rt, "bluetooth-device-").len(), 2);
    let connected = element(&rt, "bluetooth-device-0");
    assert_eq!(connected.role, "status");
    assert_eq!(connected.rect[3], device.row);
    assert_eq!(
        connected.label.as_deref(),
        Some("Rockerz 650 Pro: Connected, battery 20%")
    );
    assert!(connected.focusable);
    let battery = element(&rt, "bluetooth-battery-0");
    assert_eq!(battery.text.as_deref(), Some("20%"));
    assert!(has_text(&rt, "20%"));
    assert!(has_text(&rt, "Connected"));

    let paired = element(&rt, "bluetooth-device-1");
    assert_eq!(paired.role, "status");
    assert_eq!(paired.rect[3], device.row);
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
    let ios = PanelTokens::ios();
    assert_eq!(
        element(&rt, "island-panel-control").rect[3],
        expected_page_height(&rt.state, &ios),
        "the page follows its two-row content height"
    );
    assert_eq!(element(&rt, "island-panel-control").rect[3], 274.0);

    let mut short = islands();
    short.tray.bluetooth = super::model::BarTray::fixture_bluetooth_empty();
    short.quick_page = QuickPage::Bluetooth;
    let room = PanelRoom {
        width: tokens::BAR_PANEL_CONTROL_WIDTH,
        height: 472.0,
    };
    let natural = super::control_centre::panel_height(&short, &ios, room);
    assert_eq!(natural, 238.0, "empty page follows its content height");
    assert!(
        natural < 472.0 && natural > 150.0,
        "empty page fits the room: {natural}"
    );
}

#[test]
fn radio_toggle_refresh_settings_and_battery_absent_devices_emit_typed_commands() {
    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    let (radio_tx, radio_rx) = mpsc::channel();
    let (bluetooth_tx, bluetooth_rx) = mpsc::channel();
    let (shell_tx, shell_rx) = mpsc::channel();
    state.tray.radios_tx = Some(radio_tx);
    state.tray.bluetooth_tx = Some(bluetooth_tx);
    state.shell_tx = Some(shell_tx);
    let mut rt = open_control(state);

    press(&mut rt, "bluetooth-radio");
    assert_eq!(
        radio_rx.try_recv(),
        Ok(RadioCommand::Set {
            wifi: false,
            on: false
        })
    );
    assert!(radio_rx.try_recv().is_err());

    press(&mut rt, "bluetooth-refresh");
    assert_eq!(bluetooth_rx.try_recv(), Ok(BluetoothCommand::Refresh));
    assert!(bluetooth_rx.try_recv().is_err());

    press(&mut rt, "bluetooth-settings");
    assert_eq!(shell_rx.try_recv(), Ok(ShellAction::BluetoothSettings));
    assert!(!rt.state.flyout.is_open(), "settings link closes the panel");

    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    let before = state.tray.bluetooth.clone();
    let mut rt = open_control(state);
    press(&mut rt, "bluetooth-radio");
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("Radio control is unavailable in this run")
    );
    press(&mut rt, "bluetooth-refresh");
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
fn keyboard_moves_focus_activates_and_back_returns_to_root() {
    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    let (radio_tx, radio_rx) = mpsc::channel();
    let (bluetooth_tx, bluetooth_rx) = mpsc::channel();
    let (shell_tx, shell_rx) = mpsc::channel();
    state.tray.radios_tx = Some(radio_tx);
    state.tray.bluetooth_tx = Some(bluetooth_tx);
    state.shell_tx = Some(shell_tx);
    let mut rt = open_control(state);
    rt.update(|_, tx| tx.focus_when_shown("bluetooth-back", false));
    rt.frame(0.0);

    send_key(&mut rt, Key::Down);
    assert_eq!(rt.state.bluetooth_focus, Some(BluetoothFocus::Back));
    assert!(
        element(&rt, "bluetooth-back").border_color.is_some(),
        "focused Back paints the focus ring"
    );
    send_key(&mut rt, Key::Down);
    assert_eq!(rt.state.bluetooth_focus, Some(BluetoothFocus::Radio));
    send_key(&mut rt, Key::Enter);
    assert_eq!(
        radio_rx.try_recv(),
        Ok(RadioCommand::Set {
            wifi: false,
            on: false
        })
    );
    send_key(&mut rt, Key::Down);
    assert_eq!(rt.state.bluetooth_focus, Some(BluetoothFocus::Device(0)));
    send_key(&mut rt, Key::Down);
    assert_eq!(rt.state.bluetooth_focus, Some(BluetoothFocus::Device(1)));
    assert!(
        element(&rt, "bluetooth-device-1").border_color.is_some(),
        "focused device row paints the focus ring"
    );
    send_key(&mut rt, Key::Enter);
    send_key(&mut rt, Key::Text(String::from(" ")));
    assert!(
        radio_rx.try_recv().is_err() && bluetooth_rx.try_recv().is_err(),
        "inert device rows send no command"
    );
    send_key(&mut rt, Key::Down);
    assert_eq!(rt.state.bluetooth_focus, Some(BluetoothFocus::Refresh));
    send_key(&mut rt, Key::Text(String::from(" ")));
    assert_eq!(bluetooth_rx.try_recv(), Ok(BluetoothCommand::Refresh));
    send_key(&mut rt, Key::Down);
    assert_eq!(rt.state.bluetooth_focus, Some(BluetoothFocus::Settings));
    send_key(&mut rt, Key::Enter);
    assert_eq!(shell_rx.try_recv(), Ok(ShellAction::BluetoothSettings));
    assert!(!rt.state.flyout.is_open(), "settings link closes the panel");

    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    let mut rt = open_control(state);
    rt.update(|_, tx| tx.focus_when_shown("bluetooth-back", false));
    rt.frame(0.0);
    send_key(&mut rt, Key::Up);
    assert_eq!(
        rt.state.bluetooth_focus,
        Some(BluetoothFocus::Settings),
        "Up from no focus wraps to the last target"
    );
    rt.update(|state, _| state.bluetooth_focus = Some(BluetoothFocus::Back));
    rt.frame(0.0);
    send_key(&mut rt, Key::Enter);
    assert_eq!(rt.state.quick_page, QuickPage::Root);
    assert_eq!(rt.state.bluetooth_focus, None);
    assert!(rt.state.flyout.is_open(), "Back keeps Quick Settings open");

    let mut rt = open_bluetooth(islands());
    press(&mut rt, "bluetooth-back");
    assert_eq!(rt.state.quick_page, QuickPage::Root);
    assert!(rt.state.flyout.is_open());
    assert_eq!(rt.state.bluetooth_focus, None);
}

#[test]
fn escape_back_and_focus_loss_return_to_root_then_close() {
    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    state.bluetooth_focus = Some(BluetoothFocus::Refresh);
    let mut rt = open_control(state);
    rt.update(|_, tx| tx.focus_when_shown("bluetooth-back", false));
    rt.frame(0.0);
    send_key(&mut rt, Key::Escape);
    assert_eq!(rt.state.quick_page, QuickPage::Root);
    assert_eq!(rt.state.bluetooth_focus, None);
    assert!(rt.state.flyout.is_open());
    rt.update(|_, tx| tx.focus_when_shown("control-bluetooth", false));
    rt.frame(0.0);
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
        state.wifi_focus = Some(super::WifiFocus::Back);
        assert!(super::dismiss_transient(&mut state, reason));
        assert!(!state.flyout.is_open(), "{reason:?} closes Quick Settings");
        assert_eq!(state.quick_page, QuickPage::Root, "{reason:?}");
        assert_eq!(state.bluetooth_focus, None, "{reason:?}");
        assert_eq!(state.wifi_focus, None, "{reason:?}");
    }
}

#[test]
fn opening_quick_settings_resets_a_stale_bluetooth_page_and_cursor() {
    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    state.bluetooth_focus = Some(BluetoothFocus::Refresh);
    state.wifi_focus = Some(super::WifiFocus::Back);
    let frame = super::islands::frame(&state);
    super::panels::open_panel(&mut state, super::FlyoutKind::QuickSettings, frame.right);
    assert_eq!(state.quick_page, QuickPage::Root);
    assert_eq!(state.bluetooth_focus, None);
    assert_eq!(state.wifi_focus, None);
}

#[test]
fn bluetooth_page_states_have_honest_copy() {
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
    assert!(rt.find("bluetooth-list").is_none());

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
    let radio = element(&rt, "bluetooth-radio");
    assert_eq!(radio.label.as_deref(), Some("Bluetooth: off"));
    assert!(has_text(&rt, "Bluetooth is off"));
    assert!(has_text(&rt, "Turn Bluetooth on to see devices."));
    assert!(rt.find("bluetooth-list").is_none());
    assert!(rt.find("bluetooth-device-0").is_none());

    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    state.tray.radios.bluetooth = Some(true);
    state.tray.bluetooth = BluetoothSnapshot::unavailable("Access denied by Windows");
    let (shell_tx, shell_rx) = mpsc::channel();
    state.shell_tx = Some(shell_tx);
    let mut rt = open_control(state);
    assert!(has_text(&rt, "Access denied by Windows"));
    assert!(has_text(&rt, "Allow Bluetooth access in Windows Settings."));
    assert_eq!(
        element(&rt, "bluetooth-state").label.as_deref(),
        Some("Access denied by Windows: Allow Bluetooth access in Windows Settings.")
    );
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
    assert!(
        rt.find("bluetooth-list").is_some(),
        "list stays visible with notice"
    );
}

#[test]
fn long_device_list_scrolls_inside_the_panel_room_and_keeps_rows_reachable() {
    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    let mut snapshot = super::model::BarTray::fixture_bluetooth();
    for index in 0..12 {
        snapshot.devices.push(BluetoothDevice {
            id: format!("bt-extra-{index:02}"),
            name: format!("Device {index:02}"),
            connected: false,
            paired: true,
            battery_percent: None,
        });
    }
    state.tray.bluetooth = snapshot;
    let (bluetooth_tx, _bluetooth_rx) = mpsc::channel();
    state.tray.bluetooth_tx = Some(bluetooth_tx);
    let mut rt = open_bluetooth(state);
    let panel = element(&rt, "island-panel-control");
    assert_eq!(panel.rect[3], 472.0, "long list clamps to the room");
    let list = element(&rt, "bluetooth-list");
    let device = PanelTokens::ios().device;
    assert!(
        list.rect[3] < 14.0 * device.row,
        "the viewport is shorter than 14 rows: {}",
        list.rect[3]
    );
    assert!(list.scroll_axes[1], "the device list scrolls vertically");
    let actions = element(&rt, "bluetooth-actions");
    assert!(
        actions.rect[1] + actions.rect[3] <= panel.rect[1] + panel.rect[3] + 0.5,
        "footer actions stay inside the clamped panel"
    );

    rt.update(|state, _| state.bluetooth_focus = Some(BluetoothFocus::Refresh));
    rt.frame(0.0);
    send_key(&mut rt, Key::Up);
    assert_eq!(rt.state.bluetooth_focus, Some(BluetoothFocus::Device(13)));
    let list = element(&rt, "bluetooth-list");
    let last = element(&rt, "bluetooth-device-13");
    assert!(
        last.rect[1] >= list.rect[1] - 1.0
            && last.rect[1] + last.rect[3] <= list.rect[1] + list.rect[3] + 1.0,
        "scroll_into_view keeps the focused row inside the viewport: row {:?} list {:?}",
        last.rect,
        list.rect
    );
}

#[test]
fn bluetooth_page_fits_all_four_themes_with_token_geometry() {
    for (theme, accent) in [
        (Theme::Ios, tokens::ACCENT_CYAN),
        (Theme::Material, tokens::ACCENT_CYAN),
        (Theme::Haze, tokens::HAZE_ACCENT),
    ] {
        let mut state = themed(theme, accent);
        state.quick_page = QuickPage::Bluetooth;
        let rt = open_control(state);
        let panel_tokens = rt.state.tokens().panel();
        let device = panel_tokens.device;
        assert_eq!(
            element(&rt, "bluetooth-back").rect[2],
            device.back,
            "{theme:?}"
        );
        assert_eq!(
            element(&rt, "bluetooth-radio").rect[3],
            device.row,
            "{theme:?}"
        );
        assert_eq!(
            element(&rt, "bluetooth-device-0").rect[3],
            device.row,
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
            panel.rect[3],
            expected_page_height(&rt.state, &panel_tokens),
            "{theme:?}"
        );
        assert_eq!(
            element(&rt, "bluetooth-battery-0").text.as_deref(),
            Some("20%")
        );
        assert!(rt.find("bluetooth-battery-1").is_none(), "{theme:?}");
        assert!(
            !text_element(&rt, "Rockerz 650 Pro").text_cut,
            "{theme:?} shows the full connected device name"
        );
        assert!(
            !text_element(&rt, "Travel Mouse").text_cut,
            "{theme:?} shows the full paired device name"
        );
    }

    let mut state = themed(Theme::Nthing, tokens::NOTHING_ACCENT);
    state.quick_page = QuickPage::Bluetooth;
    let device = PanelTokens::nothing().device;
    let rt = open_stacked(state, PanelTokens::nothing());
    assert_eq!(element(&rt, "bluetooth-back").rect[2], device.back);
    assert_eq!(element(&rt, "bluetooth-radio").rect[3], device.row);
    assert_eq!(element(&rt, "bluetooth-device-0").rect[3], device.row);
    assert!(rt.find("bluetooth-list").is_some());
    assert!(rt.find("bluetooth-settings").is_some());
    assert_eq!(
        element(&rt, "bluetooth-battery-0").text.as_deref(),
        Some("20%")
    );
    assert!(rt.find("bluetooth-battery-1").is_none());
    assert!(
        !text_element(&rt, "Rockerz 650 Pro").text_cut,
        "Nothing shows the full connected device name"
    );
}
