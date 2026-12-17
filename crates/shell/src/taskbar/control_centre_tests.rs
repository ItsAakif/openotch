//! Stacked iOS quick-settings geometry, tiles, toggles and status tests.

use std::sync::mpsc;

use openotch_platform::audio::AudioCommand;
use openotch_platform::bluetooth::{BluetoothCommand, BluetoothSnapshot};
use openotch_platform::radios::RadioCommand;
use openotch_platform::wifi::{WifiCommand, WifiSnapshot};
use openotch_ui::rune::Key;
use openotch_ui::theme::PanelTokens;
use openotch_ui::tokens;

use super::ShellAction;
use super::control_test_support::{
    element, has_text, islands, keyed, open_control, press, send_key, text_element,
};
use super::panels::PanelRoom;
#[test]
fn stacked_height_is_452_and_all_themes_fit_their_rooms() {
    let state = super::BarState::default();
    let ios_room = PanelRoom {
        width: tokens::BAR_PANEL_CONTROL_WIDTH,
        height: 472.0,
    };
    let ios = PanelTokens::ios();
    assert_eq!(
        super::control_centre::panel_height(&state, &ios, ios_room),
        452.0
    );
    assert_eq!(ios.control_height, 452.0);
    assert_eq!(ios.quick.header, 0.0);

    let material = PanelTokens::material();
    let material_room = PanelRoom {
        width: 360.0,
        height: 468.0,
    };
    assert!(material.quick.stacked);
    assert_eq!(
        super::control_centre::panel_height(&state, &material, material_room),
        412.0,
        "the Material stacked token body sums to 412"
    );
    assert_eq!(material.quick.toggle_rows, 0.0);

    let nothing = PanelTokens::nothing();
    assert!(nothing.quick.stacked);
    assert_eq!(
        super::control_centre::panel_height(&state, &nothing, ios_room),
        416.0,
        "Nothing sums its 10 pt row gaps to 416"
    );
    let haze_room = PanelRoom {
        width: tokens::HAZE_PANEL_QS_WIDTH,
        height: 472.0,
    };
    let haze = PanelTokens::haze(tokens::HAZE_ACCENT);
    assert_eq!(
        super::control_centre::panel_height(&state, &haze, haze_room),
        460.0
    );
    for panel in [&ios, &material, &nothing, &haze] {
        let height = super::control_centre::panel_height(&state, panel, ios_room);
        assert!(height <= ios_room.height, "{height} fits the 472 room");
    }
    let tiny = PanelRoom {
        width: 380.0,
        height: 100.0,
    };
    assert_eq!(
        super::control_centre::panel_height(&state, &ios, tiny),
        ios.start_min_height
    );
}

#[test]
fn ios_control_is_380_by_452_with_measured_sections() {
    let rt = open_control(islands());
    let panel = element(&rt, "island-panel-control").rect;
    assert_eq!((panel[2], panel[3]), (380.0, 452.0));
    let ios = PanelTokens::ios();
    let inset = ios.rim + ios.padding;
    let content_width = panel[2] - inset * 2.0;
    let left = panel[0] + inset;
    let right = panel[0] + panel[2] - inset;

    let wifi = element(&rt, "control-wifi");
    let bluetooth = element(&rt, "control-bluetooth");
    assert_eq!((wifi.rect[3], wifi.radius), (64.0, 16.0));
    assert_eq!((bluetooth.rect[3], bluetooth.radius), (64.0, 16.0));
    assert!(
        (wifi.rect[2] - (content_width - ios.quick.tile_gap) / 2.0).abs() <= 0.5,
        "wifi tile fills half the rim-inset content width: {:?}",
        wifi.rect
    );
    assert!(
        (bluetooth.rect[2] - wifi.rect[2]).abs() <= 0.5,
        "both connectivity tiles are equal"
    );
    assert!((bluetooth.rect[0] - (wifi.rect[0] + wifi.rect[2]) - ios.quick.tile_gap).abs() <= 0.5);
    assert!((wifi.rect[0] - left).abs() <= 0.5);
    assert!((bluetooth.rect[0] + bluetooth.rect[2] - right).abs() <= 0.5);
    assert!((wifi.rect[1] - (panel[1] + inset)).abs() <= 0.5);

    let strip = element(&rt, "control-status-strip");
    assert_eq!((strip.rect[3], strip.radius), (40.0, 16.0));
    assert_eq!(strip.fill, tokens::BAR_GLASS_RAISED);
    assert!((strip.rect[1] - (wifi.rect[1] + wifi.rect[3]) - 8.0).abs() <= 0.5);
    assert!((strip.rect[0] - left).abs() <= 0.5);
    assert!((strip.rect[2] - content_width).abs() <= 0.5);
    assert_eq!(
        strip.label.as_deref(),
        Some("Ethernet: Connected; Battery: 87% - Plugged in")
    );
    let ethernet = element(&rt, "control-status-ethernet");
    let battery = element(&rt, "control-status-battery");
    assert_eq!(ethernet.role, "group");
    assert_eq!(battery.role, "group");
    assert_eq!(ethernet.label.as_deref(), Some("Ethernet: Connected"));
    assert_eq!(battery.label.as_deref(), Some("Battery: 87% - Plugged in"));
    let pad = ios.quick.status_strip_padding;
    assert!((ethernet.rect[0] - (left + pad)).abs() <= 0.5);
    assert!(ethernet.rect[0] + ethernet.rect[2] <= battery.rect[0]);
    assert!((battery.rect[0] + battery.rect[2] - (right - pad)).abs() <= 0.5);

    let media = element(&rt, "control-media");
    assert_eq!((media.rect[3], media.radius), (72.0, 16.0));
    assert!((media.rect[1] - (strip.rect[1] + strip.rect[3]) - 8.0).abs() <= 0.5);
    let art = element(&rt, "control-media-art");
    assert_eq!((art.rect[2], art.rect[3]), (48.0, 48.0));
    assert_eq!(art.radius, 8.0);

    let volume = element(&rt, "control-volume-slider");
    let brightness = element(&rt, "control-brightness-slider");
    assert_eq!(volume.rect[3], 68.0);
    assert_eq!(brightness.rect[3], 68.0);
    assert!((volume.rect[1] - (media.rect[1] + media.rect[3]) - 8.0).abs() <= 0.5);
    assert!((brightness.rect[1] - (volume.rect[1] + volume.rect[3]) - 8.0).abs() <= 0.5);

    let toggles = element(&rt, "control-toggles");
    assert_eq!(toggles.rect[3], 40.0);
    assert!((toggles.rect[1] - (brightness.rect[1] + brightness.rect[3]) - 8.0).abs() <= 0.5);
    let slots = keyed(&rt, "control-toggle-");
    assert_eq!(slots.len(), 9);
    for slot in &slots {
        assert_eq!((slot.rect[2], slot.rect[3]), (36.0, 36.0));
        assert!(slot.rect[0] >= left - 0.5 && slot.rect[0] + slot.rect[2] <= right + 0.5);
    }

    let status = element(&rt, "control-status");
    assert_eq!(status.rect[3], 28.0);
    assert!((status.rect[1] - (toggles.rect[1] + toggles.rect[3]) - 8.0).abs() <= 0.5);
    assert!(
        status.rect[1] + status.rect[3] <= panel[1] + panel[3] - ios.rim,
        "the status row stays inside the clipped panel body even with the 2 pt rim"
    );
    let gear = element(&rt, "control-gear");
    assert_eq!((gear.rect[2], gear.rect[3]), (28.0, 28.0));
    assert!((gear.rect[0] + gear.rect[2] - right).abs() <= 0.5);

    let title_style = text_element(&rt, "HomeNet")
        .text_style
        .expect("tile title style");
    assert_eq!((title_style.size, title_style.weight), (13.0, 600.0));
    let detail_style = text_element(&rt, "Connected")
        .text_style
        .expect("tile detail style");
    assert_eq!((detail_style.size, detail_style.weight), (11.0, 500.0));
}

#[test]
fn wifi_and_bluetooth_tiles_open_their_pages_with_one_refresh() {
    let mut state = islands();
    state.tray.radios.wifi = Some(true);
    state.tray.radios.bluetooth = Some(false);
    let (radio_tx, radio_rx) = mpsc::channel();
    let (wifi_tx, wifi_rx) = mpsc::channel();
    state.tray.radios_tx = Some(radio_tx);
    state.tray.wifi_tx = Some(wifi_tx);
    let mut rt = open_control(state);
    assert_eq!(
        element(&rt, "control-wifi").label.as_deref(),
        Some("Wi-Fi: HomeNet, connected")
    );
    assert!(has_text(&rt, "HomeNet"));
    assert!(has_text(&rt, "Connected"));
    assert_eq!(
        element(&rt, "control-bluetooth").label.as_deref(),
        Some("Bluetooth: off")
    );
    assert!(has_text(&rt, "Bluetooth"));
    assert!(has_text(&rt, "Off"));
    press(&mut rt, "control-wifi");
    assert_eq!(rt.state.quick_page, super::QuickPage::Wifi);
    assert_eq!(wifi_rx.try_recv(), Ok(WifiCommand::Refresh));
    assert!(wifi_rx.try_recv().is_err(), "one refresh on page open");
    assert!(
        radio_rx.try_recv().is_err(),
        "the Wi-Fi tile no longer toggles the radio"
    );

    let mut state = islands();
    state.tray.radios.bluetooth = Some(true);
    let (radio_tx, radio_rx) = mpsc::channel();
    let (bluetooth_tx, bluetooth_rx) = mpsc::channel();
    state.tray.radios_tx = Some(radio_tx);
    state.tray.bluetooth_tx = Some(bluetooth_tx);
    let mut rt = open_control(state);
    assert_eq!(
        element(&rt, "control-bluetooth").label.as_deref(),
        Some("Bluetooth: Rockerz 650 Pro, connected")
    );
    assert!(has_text(&rt, "Rockerz 650 Pro"));
    press(&mut rt, "control-bluetooth");
    assert_eq!(rt.state.quick_page, super::QuickPage::Bluetooth);
    assert!(rt.state.flyout.is_open());
    assert_eq!(bluetooth_rx.try_recv(), Ok(BluetoothCommand::Refresh));
    assert!(
        bluetooth_rx.try_recv().is_err(),
        "one refresh on Bluetooth page open"
    );
    assert!(
        radio_rx.try_recv().is_err(),
        "the Bluetooth tile no longer toggles the radio"
    );

    let mut state = islands();
    state.tray.radios.wifi = None;
    state.tray.radios.bluetooth = None;
    state.tray.wifi = WifiSnapshot::unavailable("Access denied by Windows");
    state.tray.bluetooth = BluetoothSnapshot::unavailable("Access denied by Windows");
    let (radio_tx, radio_rx) = mpsc::channel();
    let (wifi_tx, wifi_rx) = mpsc::channel();
    let (bluetooth_tx, bluetooth_rx) = mpsc::channel();
    state.tray.radios_tx = Some(radio_tx);
    state.tray.wifi_tx = Some(wifi_tx);
    state.tray.bluetooth_tx = Some(bluetooth_tx);
    let mut rt = open_control(state);
    let ios = PanelTokens::ios();
    let wifi = element(&rt, "control-wifi");
    assert_eq!(wifi.fill, ios.quick.tile_disabled_fill);
    assert_eq!(wifi.fill, tokens::BAR_QS_DISABLED_FILL);
    assert_eq!(wifi.label.as_deref(), Some("Wi-Fi: unavailable"));
    assert!(!wifi.focusable);
    assert_eq!(
        text_element(&rt, "Unavailable").text_color,
        Some(tokens::BAR_QS_DISABLED_INK)
    );
    assert_eq!(
        text_element(&rt, "Wi-Fi").text_color,
        Some(tokens::BAR_QS_DISABLED_INK)
    );
    let bluetooth = element(&rt, "control-bluetooth");
    assert_eq!(bluetooth.fill, tokens::BAR_QS_DISABLED_FILL);
    assert_eq!(bluetooth.label.as_deref(), Some("Bluetooth: unavailable"));
    assert!(!bluetooth.focusable);
    press(&mut rt, "control-wifi");
    press(&mut rt, "control-bluetooth");
    assert!(
        radio_rx.try_recv().is_err()
            && wifi_rx.try_recv().is_err()
            && bluetooth_rx.try_recv().is_err(),
        "unavailable tiles never send commands"
    );
    assert_eq!(rt.state.quick_page, super::QuickPage::Root);
    assert!(rt.state.notice.is_none());
}

#[test]
fn toggles_have_three_real_and_six_disabled_slots() {
    let mut state = islands();
    let (radio_tx, radio_rx) = mpsc::channel();
    let (audio_tx, audio_rx) = mpsc::channel();
    state.tray.radios_tx = Some(radio_tx);
    state.tray.audio_tx = Some(audio_tx);
    let mut rt = open_control(state);
    let slots = keyed(&rt, "control-toggle-");
    assert_eq!(slots.len(), 9);
    assert_eq!(
        element(&rt, "control-toggle-wifi").label.as_deref(),
        Some("Wi-Fi: turn off")
    );
    assert_eq!(
        element(&rt, "control-toggle-bluetooth").label.as_deref(),
        Some("Bluetooth: turn off")
    );
    assert_eq!(
        element(&rt, "control-toggle-mute").label.as_deref(),
        Some("Mute: turn on")
    );
    assert!(element(&rt, "control-toggle-wifi").focusable);
    assert!(element(&rt, "control-toggle-bluetooth").focusable);
    assert!(element(&rt, "control-toggle-mute").focusable);
    for (key, label) in [
        ("control-toggle-airplane-mode", "Airplane mode: unavailable"),
        ("control-toggle-night-light", "Night light: unavailable"),
        ("control-toggle-cast", "Cast: unavailable"),
        ("control-toggle-accessibility", "Accessibility: unavailable"),
        ("control-toggle-hotspot", "Hotspot: unavailable"),
        ("control-toggle-focus", "Focus: unavailable"),
    ] {
        let slot = element(&rt, key);
        assert_eq!(slot.label.as_deref(), Some(label));
        assert!(!slot.focusable);
        assert_eq!(slot.rect[2], 36.0);
    }
    press(&mut rt, "control-toggle-wifi");
    assert_eq!(
        radio_rx.try_recv(),
        Ok(RadioCommand::Set {
            wifi: true,
            on: false
        })
    );
    press(&mut rt, "control-toggle-bluetooth");
    assert_eq!(
        radio_rx.try_recv(),
        Ok(RadioCommand::Set {
            wifi: false,
            on: false
        })
    );
    press(&mut rt, "control-toggle-mute");
    assert_eq!(audio_rx.try_recv(), Ok(AudioCommand::ToggleMute));
    press(&mut rt, "control-toggle-airplane-mode");
    press(&mut rt, "control-toggle-focus");
    assert!(radio_rx.try_recv().is_err());
    assert!(audio_rx.try_recv().is_err());

    let mut state = islands();
    state.tray.audio = openotch_platform::audio::AudioSnapshot::unavailable();
    let rt = open_control(state);
    let mute = element(&rt, "control-toggle-mute");
    assert_eq!(mute.label.as_deref(), Some("Mute: unavailable"));
    assert!(!mute.focusable);
}

#[test]
fn status_gear_is_enabled_only_with_a_settings_opener_and_escape_closes() {
    let rt = open_control(islands());
    assert!(!rt.state.settings_available);
    let status = element(&rt, "control-status");
    assert_eq!(status.rect[3], 28.0);
    assert!(has_text(&rt, "Sunday, December 6"));
    let date = text_element(&rt, "Sunday, December 6");
    assert_eq!(date.text_color, Some(tokens::TEXT_SECONDARY));
    let gear = element(&rt, "control-gear");
    assert_eq!(gear.label.as_deref(), Some("Settings: unavailable"));
    assert!(!gear.focusable);
    assert_eq!((gear.rect[2], gear.rect[3]), (28.0, 28.0));

    let mut state = islands();
    state.settings_available = true;
    let (tx, rx) = mpsc::channel();
    state.shell_tx = Some(tx);
    let mut rt = open_control(state);
    let gear = element(&rt, "control-gear");
    assert_eq!(gear.label.as_deref(), Some("Settings"));
    assert!(gear.focusable);
    press(&mut rt, "control-gear");
    assert_eq!(rx.try_recv(), Ok(ShellAction::OpenSettings));
    assert!(rx.try_recv().is_err());

    let state = islands();
    let mut rt = open_control(state);
    rt.update(|_, tx| tx.focus_when_shown("control-wifi", false));
    rt.frame(0.0);
    send_key(&mut rt, Key::Escape);
    assert!(!rt.state.flyout.is_open());
}

#[test]
fn keyboard_activation_emits_tile_toggle_and_transport_commands() {
    let mut state = islands();
    state.tray.radios.wifi = Some(true);
    state.tray.radios.bluetooth = Some(true);
    state
        .tray
        .apply_media(super::model::BarTray::fixture_media_with_art());
    let (radio_tx, radio_rx) = mpsc::channel();
    let (wifi_tx, wifi_rx) = mpsc::channel();
    let (bluetooth_tx, bluetooth_rx) = mpsc::channel();
    let (audio_tx, audio_rx) = mpsc::channel();
    let (media_tx, media_rx) = mpsc::channel();
    state.tray.radios_tx = Some(radio_tx);
    state.tray.wifi_tx = Some(wifi_tx);
    state.tray.bluetooth_tx = Some(bluetooth_tx);
    state.tray.audio_tx = Some(audio_tx);
    state.tray.media_tx = Some(media_tx);
    let mut rt = open_control(state);

    rt.update(|_, tx| tx.focus_when_shown("control-wifi", false));
    rt.frame(0.0);
    send_key(&mut rt, Key::Text(String::from(" ")));
    assert_eq!(wifi_rx.try_recv(), Ok(WifiCommand::Refresh));
    assert!(
        radio_rx.try_recv().is_err(),
        "keyboard Wi-Fi tile opens the page instead of toggling"
    );
    assert_eq!(rt.state.quick_page, super::QuickPage::Wifi);
    rt.update(|state, _| {
        state.quick_page = super::QuickPage::Root;
        state.wifi_focus = None;
    });
    rt.frame(0.0);

    rt.update(|_, tx| tx.focus_when_shown("control-bluetooth", false));
    rt.frame(0.0);
    send_key(&mut rt, Key::Text(String::from(" ")));
    assert_eq!(bluetooth_rx.try_recv(), Ok(BluetoothCommand::Refresh));
    assert!(
        radio_rx.try_recv().is_err(),
        "keyboard Bluetooth tile opens the page instead of toggling"
    );
    assert_eq!(rt.state.quick_page, super::QuickPage::Bluetooth);
    rt.update(|state, _| {
        state.quick_page = super::QuickPage::Root;
        state.bluetooth_focus = None;
    });
    rt.frame(0.0);

    for (key, expected) in [
        (
            "control-toggle-wifi",
            openotch_platform::radios::RadioCommand::Set {
                wifi: true,
                on: false,
            },
        ),
        (
            "control-toggle-bluetooth",
            openotch_platform::radios::RadioCommand::Set {
                wifi: false,
                on: false,
            },
        ),
    ] {
        rt.update(|_, tx| tx.focus_when_shown(key, false));
        rt.frame(0.0);
        send_key(&mut rt, Key::Text(String::from(" ")));
        assert_eq!(
            radio_rx.try_recv(),
            Ok(expected),
            "keyboard activates {key}"
        );
    }
    rt.update(|_, tx| tx.focus_when_shown("control-toggle-mute", false));
    rt.frame(0.0);
    send_key(&mut rt, Key::Text(String::from(" ")));
    assert_eq!(audio_rx.try_recv(), Ok(AudioCommand::ToggleMute));

    for (key, expected) in [
        (
            "control-media-prev",
            openotch_platform::media::MediaCommand::Previous,
        ),
        (
            "control-media-play",
            openotch_platform::media::MediaCommand::TogglePlayPause,
        ),
        (
            "control-media-next",
            openotch_platform::media::MediaCommand::Next,
        ),
    ] {
        rt.update(|_, tx| tx.focus_when_shown(key, false));
        rt.frame(0.0);
        send_key(&mut rt, Key::Text(String::from(" ")));
        assert_eq!(
            media_rx.try_recv(),
            Ok(expected),
            "keyboard activates {key}"
        );
    }
    assert!(radio_rx.try_recv().is_err());
    assert!(audio_rx.try_recv().is_err());
}

#[test]
fn unavailable_or_stopped_channels_never_fake_success() {
    let mut state = islands();
    state.tray.radios.wifi = Some(true);
    state.tray.radios.bluetooth = Some(true);
    state
        .tray
        .apply_media(super::model::BarTray::fixture_media_with_art());
    let before_audio = state.tray.audio.clone();
    let mut rt = open_control(state);
    for key in [
        "control-toggle-wifi",
        "control-toggle-bluetooth",
        "control-toggle-mute",
        "control-volume-up",
        "control-brightness-down",
        "control-media-next",
    ] {
        press(&mut rt, key);
        assert!(
            rt.state.notice.is_some(),
            "{key} reports the missing channel"
        );
    }
    assert_eq!(rt.state.tray.radios.wifi, Some(true));
    assert_eq!(rt.state.tray.radios.bluetooth, Some(true));
    assert_eq!(rt.state.tray.audio, before_audio);
    assert_eq!(
        rt.state.tray.media.title, "Headless Fixture",
        "no worker never invents transport success"
    );
    let mut rt = open_control(islands());
    press(&mut rt, "control-wifi");
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("Wi-Fi control is unavailable in this run")
    );
    assert_eq!(rt.state.quick_page, super::QuickPage::Wifi);

    let mut rt = open_control(islands());
    press(&mut rt, "control-bluetooth");
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("Bluetooth control is unavailable in this run")
    );
    assert_eq!(rt.state.quick_page, super::QuickPage::Bluetooth);

    let mut state = islands();
    state.tray.radios.wifi = Some(true);
    state.tray.radios.bluetooth = Some(true);
    state
        .tray
        .apply_media(super::model::BarTray::fixture_media_with_art());
    let (radio_tx, radio_rx) = mpsc::channel();
    let (audio_tx, audio_rx) = mpsc::channel();
    let (media_tx, media_rx) = mpsc::channel();
    let (bright_tx, bright_rx) = mpsc::channel();
    drop(radio_rx);
    drop(audio_rx);
    drop(media_rx);
    drop(bright_rx);
    state.tray.radios_tx = Some(radio_tx);
    state.tray.audio_tx = Some(audio_tx);
    state.tray.media_tx = Some(media_tx);
    state.tray.brightness_tx = Some(bright_tx);
    let mut rt = open_control(state);
    press(&mut rt, "control-toggle-wifi");
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("The radio worker has stopped")
    );
    press(&mut rt, "control-toggle-mute");
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("The audio worker has stopped")
    );
    press(&mut rt, "control-brightness-up");
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("The brightness worker has stopped")
    );
    press(&mut rt, "control-media-play");
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("The media worker has stopped")
    );
    assert_eq!(
        rt.state.tray.media,
        openotch_platform::media::MediaSnapshot::empty()
    );
    assert!(rt.state.tray.media_art.is_none());
}
