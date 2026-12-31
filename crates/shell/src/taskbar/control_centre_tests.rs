//! Shared parity Quick Settings framework tests: tile grid, inline detail
//! cards, feature tiles, optimistic radio and Esc layering.

use std::sync::mpsc;

use openotch_platform::bluetooth::{
    BluetoothAudioRole, BluetoothAudioStatus, BluetoothCommand, BluetoothDevice,
    BluetoothSecondLine, BluetoothSnapshot, BluetoothTransport,
};
use openotch_platform::radios::{RadioCommand, RadioSnapshot};
use openotch_platform::wifi::{WifiCommand, WifiSnapshot};
use openotch_ui::rune::{Key, Runtime};
use openotch_ui::theme::{PanelTokens, Theme};
use openotch_ui::tokens;

use super::control_test_support::{
    element, has_text, islands, keyed, open_control, open_stacked, press, send_key, text_element,
    themed,
};
use super::panels::PanelRoom;
use super::{BarState, QuickFeature, QuickPage, RadioKind, ShellAction};

fn ios_room() -> PanelRoom {
    PanelRoom {
        width: tokens::BAR_PANEL_CONTROL_WIDTH,
        height: 476.0,
    }
}

fn press_rect(rt: &mut Runtime<BarState>, rect: [f32; 4]) {
    let x = rect[0] + rect[2] / 2.0;
    let y = rect[1] + rect[3] / 2.0;
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

fn settle(rt: &mut Runtime<BarState>) {
    rt.frame(1.0);
    rt.frame(0.0);
}

fn focus(rt: &mut Runtime<BarState>, key: &'static str) {
    rt.update(|_, tx| tx.focus_when_shown(key, false));
    rt.frame(0.0);
}

fn activate(rt: &mut Runtime<BarState>, key: &'static str) {
    focus(rt, key);
    send_key(rt, Key::Text(String::from(" ")));
}

fn open_for(theme: Theme) -> Runtime<BarState> {
    match theme {
        Theme::Nthing => open_stacked(
            themed(Theme::Nthing, tokens::NOTHING_ACCENT),
            PanelTokens::nothing(),
        ),
        Theme::Material => open_control(themed(Theme::Material, tokens::ACCENT_CYAN)),
        Theme::Haze => open_control(themed(Theme::Haze, tokens::HAZE_ACCENT)),
        Theme::Ios => open_control(themed(Theme::Ios, tokens::ACCENT_CYAN)),
    }
}

#[test]
fn parity_grid_is_two_by_three_64_dip_tiles_with_round_icons_and_chevrons() {
    for theme in [Theme::Ios, Theme::Haze, Theme::Nthing] {
        let rt = open_for(theme);
        let panel = rt.state.tokens().panel();
        let quick = panel.quick;
        assert_eq!(quick.columns, tokens::QUICK_TILE_COLUMNS, "{theme:?}");
        assert_eq!(quick.columns, 2, "{theme:?}");
        assert_eq!(quick.grid_rows, tokens::QUICK_TILE_ROWS, "{theme:?}");
        assert_eq!(quick.grid_rows, 3, "{theme:?}");
        assert_eq!(quick.tile_h, 64.0, "{theme:?}");
        assert_eq!(quick.tile_icon_action, 40.0, "{theme:?}");
        assert_eq!(quick.tile_chevron, 14.0, "{theme:?}");
        assert_eq!(quick.detail_row, 30.0, "{theme:?}");
        assert_eq!(quick.detail_visible_rows, 5, "{theme:?}");
        assert_eq!(quick.detail_spring.duration, 0.38, "{theme:?}");
        assert_eq!(
            quick.columns * quick.grid_rows,
            QuickFeature::ALL.len(),
            "{theme:?} fills all six cells"
        );

        let wifi = element(&rt, "control-wifi");
        let bluetooth = element(&rt, "control-bluetooth");
        let tile_width = wifi.rect[2];
        assert_eq!(wifi.rect[3], 64.0, "{theme:?}");
        assert_eq!(bluetooth.rect[3], 64.0, "{theme:?}");
        let expected_radius = if theme == Theme::Haze {
            openotch_ui::haze_tokens::TILE_RADIUS
        } else {
            quick.tile_radius
        };
        assert_eq!(wifi.radius, expected_radius, "{theme:?}");
        assert!(
            (bluetooth.rect[0] - (wifi.rect[0] + wifi.rect[2]) - quick.tile_gap).abs() <= 0.6,
            "{theme:?} two tiles per row"
        );
        for (index, feature) in QuickFeature::ALL.iter().enumerate() {
            let key = feature.key();
            let tile = element(&rt, key);
            let row = (index / 2) as f32;
            let col = (index % 2) as f32;
            assert_eq!(tile.rect[3], 64.0, "{theme:?} {key} height");
            assert!(
                (tile.rect[2] - tile_width).abs() <= 0.6,
                "{theme:?} {key} shares the column width"
            );
            assert!(
                (tile.rect[0] - (wifi.rect[0] + col * (tile_width + quick.tile_gap))).abs() <= 0.6,
                "{theme:?} {key} column x {:?}",
                tile.rect
            );
            assert!(
                (tile.rect[1] - (wifi.rect[1] + row * (64.0 + quick.tile_gap))).abs() <= 0.6,
                "{theme:?} {key} row y {:?}",
                tile.rect
            );
            assert!(tile.focusable, "{theme:?} {key} focusable");

            let icon = element(&rt, feature.icon_key());
            assert_eq!(
                (icon.rect[2], icon.rect[3]),
                (40.0, 40.0),
                "{theme:?} {key} icon"
            );
            assert_eq!(icon.radius, 20.0, "{theme:?} {key} round icon");
            assert!(icon.focusable, "{theme:?} {key} icon focusable");

            if let Some(chevron_key) = feature.chevron_key() {
                let chevron = element(&rt, chevron_key);
                assert_eq!(
                    (chevron.rect[2], chevron.rect[3]),
                    (14.0, 14.0),
                    "{theme:?}"
                );
            } else {
                assert!(
                    rt.find(&format!("{}-chevron", feature.key())).is_none(),
                    "{theme:?} {key} paints no fake chevron"
                );
            }
        }
        for key in [
            "control-toggle-wifi",
            "control-toggle-bluetooth",
            "control-toggle-mute",
            "control-toggle-airplane-mode",
            "control-toggle-night-light",
            "control-toggle-cast",
            "control-toggle-accessibility",
            "control-toggle-hotspot",
            "control-toggle-focus",
        ] {
            assert!(rt.find(key).is_none(), "{theme:?} dead slot {key} is gone");
        }
        assert!(keyed(&rt, "control-toggle-").is_empty(), "{theme:?}");
        assert!(
            rt.elements().iter().all(|element| {
                element
                    .key
                    .as_deref()
                    .is_none_or(|key| !key.contains("hotspot") && !key.contains("focus"))
            }),
            "{theme:?} has no Hotspot/Focus keys"
        );
        assert!(has_text(&rt, "Airplane"), "{theme:?}");
        assert!(has_text(&rt, "Night light"), "{theme:?}");
        assert!(has_text(&rt, "Cast"), "{theme:?}");
        assert!(has_text(&rt, "Accessibility"), "{theme:?}");
        for (key, label) in [
            ("control-wifi", "Wi-Fi: HomeNet, connected"),
            ("control-bluetooth", "Bluetooth: Rockerz 650 Pro, connected"),
            ("control-airplane", "Airplane: turns Wi-Fi and Bluetooth on"),
            ("control-night-light", "Night light: open Settings"),
            ("control-cast", "Cast: open Windows Cast (Win+K)"),
            ("control-accessibility", "Accessibility: open Settings"),
        ] {
            assert_eq!(
                element(&rt, key).label.as_deref(),
                Some(label),
                "{theme:?} {key}"
            );
        }
    }
}

#[test]
fn feature_tiles_carry_parity_labels_and_states() {
    let rt = open_control(islands());
    for (key, label) in [
        ("control-wifi", "Wi-Fi: HomeNet, connected"),
        ("control-bluetooth", "Bluetooth: Rockerz 650 Pro, connected"),
        ("control-airplane", "Airplane: turns Wi-Fi and Bluetooth on"),
        ("control-night-light", "Night light: open Settings"),
        ("control-cast", "Cast: open Windows Cast (Win+K)"),
        ("control-accessibility", "Accessibility: open Settings"),
    ] {
        assert_eq!(element(&rt, key).label.as_deref(), Some(label), "{key}");
    }
    for (key, label) in [
        ("control-wifi-icon", "Wi-Fi radio: turn off"),
        ("control-bluetooth-icon", "Bluetooth radio: turn off"),
        (
            "control-airplane-icon",
            "Airplane: turn Wi-Fi and Bluetooth off",
        ),
        ("control-night-light-icon", "Night light: open Settings"),
        ("control-cast-icon", "Cast: open Windows Cast (Win+K)"),
        ("control-accessibility-icon", "Accessibility: open Settings"),
    ] {
        assert_eq!(element(&rt, key).label.as_deref(), Some(label), "{key}");
    }
    assert_eq!(
        element(&rt, "control-wifi").role,
        "button",
        "detail tile body is an action"
    );
    assert_eq!(element(&rt, "control-wifi-icon").role, "button");
    assert!(has_text(&rt, "HomeNet"));
    assert!(has_text(&rt, "Connected"));
    assert!(has_text(&rt, "Settings"));
    assert!(has_text(&rt, "Win+K"));
}

#[test]
fn panel_heights_follow_grid_plus_root_or_detail_content_and_clamp_to_room() {
    let state = BarState::default();
    let large = PanelRoom {
        width: 380.0,
        height: 1000.0,
    };
    let ios = PanelTokens::ios();
    assert_eq!(
        super::control_centre::panel_height(&state, &ios, large),
        550.0
    );
    assert_eq!(ios.control_height, 550.0);
    assert_eq!(
        super::control_centre::panel_height(&state, &ios, ios_room()),
        476.0,
        "the root clamps to the iOS room"
    );
    let material = PanelTokens::material();
    assert_eq!(
        super::control_centre::panel_height(&state, &material, large),
        460.0,
        "the compact idle card is 460 pt tall"
    );
    assert_eq!(
        super::control_centre::panel_height(
            &state,
            &material,
            PanelRoom {
                width: 360.0,
                height: 472.0
            }
        ),
        460.0,
        "the idle compact card fits the 472 pt room"
    );
    let nothing = PanelTokens::nothing();
    assert_eq!(
        super::control_centre::panel_height(&state, &nothing, large),
        526.0
    );
    let haze = PanelTokens::haze(tokens::HAZE_ACCENT);
    assert_eq!(
        super::control_centre::panel_height(&state, &haze, large),
        556.0
    );

    let mut short = islands();
    short.quick_page = QuickPage::Wifi;
    short.tray.wifi = super::model::BarTray::fixture_wifi_empty();
    let wifi_empty = super::control_centre::panel_height(&short, &ios, ios_room());
    assert!(wifi_empty < 476.0 && wifi_empty > 300.0, "{wifi_empty}");
    short.tray.wifi = super::model::BarTray::fixture_wifi();
    let wifi_six = super::control_centre::panel_height(&short, &ios, ios_room());
    assert_eq!(
        wifi_six, 448.0,
        "six rows cap at five visible 30 DIP rows, footer and the 2x3 grid"
    );
    assert!(wifi_six > wifi_empty);
    short.quick_page = QuickPage::Bluetooth;
    short.tray.bluetooth = super::model::BarTray::fixture_bluetooth();
    let bluetooth_two = super::control_centre::panel_height(&short, &ios, ios_room());
    assert_eq!(
        bluetooth_two, 382.0,
        "two 30 DIP rows, limitation notice, footer and the 2x3 grid"
    );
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
fn root_control_is_380_wide_clamped_with_scrollable_content_below_tiles() {
    let rt = open_control(islands());
    let panel = element(&rt, "island-panel-control").rect;
    assert_eq!((panel[2], panel[3]), (380.0, 476.0));
    let body = element(&rt, "control-body");
    assert!(body.scroll_axes[1], "the root scrolls inside the room");
    assert!(rt.find("control-root-content").is_some());
    assert!(rt.find("wifi-detail").is_none());
    assert!(rt.find("bluetooth-detail").is_none());

    let ios = PanelTokens::ios();
    let inset = ios.rim + ios.padding;
    let wifi = element(&rt, "control-wifi").rect;
    let content_width = panel[2] - inset * 2.0;
    assert!(
        (wifi[2] - (content_width - ios.quick.tile_gap) / 2.0).abs() <= 0.5,
        "two tiles fill the content width: {wifi:?}"
    );
    assert!((wifi[0] - (panel[0] + inset)).abs() <= 0.5);
    assert!((wifi[1] - (panel[1] + inset)).abs() <= 0.5);

    let last_row = element(&rt, "control-accessibility").rect;
    let strip = element(&rt, "control-status-strip");
    assert_eq!((strip.rect[3], strip.radius), (40.0, 16.0));
    assert_eq!(strip.fill, openotch_ui::ios_tokens::IOS_RAISED_FILL);
    assert!(
        (strip.rect[1] - (last_row[1] + last_row[3]) - ios.quick.row_gap).abs() <= 0.5,
        "root content starts below the 2x3 grid: strip {:?} row {:?}",
        strip.rect,
        last_row
    );
    let media = element(&rt, "control-media");
    assert_eq!((media.rect[3], media.radius), (72.0, 16.0));
    assert!((media.rect[1] - (strip.rect[1] + strip.rect[3]) - ios.quick.row_gap).abs() <= 0.5);
    let volume = element(&rt, "control-volume-slider");
    let brightness = element(&rt, "control-brightness-slider");
    assert_eq!((volume.rect[3], brightness.rect[3]), (68.0, 68.0));
    assert!((volume.rect[1] - (media.rect[1] + media.rect[3]) - 8.0).abs() <= 0.5);
    assert!((brightness.rect[1] - (volume.rect[1] + volume.rect[3]) - 8.0).abs() <= 0.5);
    let status = element(&rt, "control-status");
    assert_eq!(status.rect[3], 28.0);
    assert!((status.rect[1] - (brightness.rect[1] + brightness.rect[3]) - 8.0).abs() <= 0.5);
    let gear = element(&rt, "control-gear");
    assert_eq!((gear.rect[2], gear.rect[3]), (28.0, 28.0));

    let title_style = text_element(&rt, "Wi-Fi")
        .text_style
        .expect("tile title style");
    assert_eq!((title_style.size, title_style.weight), (13.0, 600.0));
    let subtitle_style = text_element(&rt, "HomeNet")
        .text_style
        .expect("tile subtitle style");
    assert_eq!((subtitle_style.size, subtitle_style.weight), (11.0, 500.0));
}

#[test]
fn wifi_and_bluetooth_tiles_expand_switch_collapse_and_esc_layers() {
    let mut state = islands();
    state.tray.radios.wifi = Some(true);
    state.tray.radios.bluetooth = Some(true);
    let (wifi_tx, wifi_rx) = mpsc::channel();
    let (bluetooth_tx, bluetooth_rx) = mpsc::channel();
    state.tray.wifi_tx = Some(wifi_tx);
    state.tray.bluetooth_tx = Some(bluetooth_tx);
    let mut rt = open_control(state);

    press(&mut rt, "control-wifi");
    assert_eq!(rt.state.quick_page, QuickPage::Wifi);
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(WifiCommand::SetWatching { active: true })
    );
    assert_eq!(wifi_rx.try_recv(), Ok(WifiCommand::Refresh));
    assert!(wifi_rx.try_recv().is_err(), "watch + one rescan on expand");
    assert!(rt.state.flyout.is_open());
    assert!(rt.find("wifi-detail").is_some());
    assert!(rt.find("wifi-list").is_some());
    assert!(rt.find("wifi-header").is_none(), "no back-page header");
    assert!(rt.find("wifi-back").is_none(), "no back target");
    assert!(rt.find("control-root-content").is_none());
    assert!(rt.find("control-wifi").is_some(), "tiles stay visible");
    assert!(rt.find("control-bluetooth").is_some());
    assert!(rt.find("control-wifi-chevron").is_some());
    settle(&mut rt);
    assert_eq!(
        element(&rt, "island-panel-control").rect[3],
        448.0,
        "inline card adds grid + five visible 30 DIP rows + footer"
    );
    assert!(
        element(&rt, "wifi-actions").rect[1] + element(&rt, "wifi-actions").rect[3]
            <= element(&rt, "island-panel-control").rect[1]
                + element(&rt, "island-panel-control").rect[3]
                + 0.5,
        "the inline card footer stays inside the panel"
    );

    // Another detail tile switches the inline card, stops the Wi-Fi watch and
    // starts the Bluetooth open-only watcher with one refresh.
    press(&mut rt, "control-bluetooth");
    settle(&mut rt);
    assert_eq!(rt.state.quick_page, QuickPage::Bluetooth);
    assert!(rt.state.bluetooth_watching);
    assert!(!rt.state.wifi_watching);
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(WifiCommand::SetWatching { active: false })
    );
    assert_eq!(
        bluetooth_rx.try_recv(),
        Ok(BluetoothCommand::SetWatching { active: true })
    );
    assert_eq!(bluetooth_rx.try_recv(), Ok(BluetoothCommand::Refresh));
    assert!(bluetooth_rx.try_recv().is_err());
    assert!(rt.find("bluetooth-detail").is_some());
    assert!(rt.find("wifi-detail").is_none());
    assert!(rt.find("control-wifi").is_some(), "tiles stay visible");

    // Pressing the active tile body (or its chevron area) collapses it and
    // stops the Bluetooth watcher.
    press(&mut rt, "control-bluetooth");
    settle(&mut rt);
    assert_eq!(rt.state.quick_page, QuickPage::Root);
    assert!(!rt.state.bluetooth_watching);
    assert_eq!(
        bluetooth_rx.try_recv(),
        Ok(BluetoothCommand::SetWatching { active: false })
    );
    assert!(rt.find("bluetooth-detail").is_none());
    assert!(rt.find("control-root-content").is_some());
    assert!(
        rt.state.flyout.is_open(),
        "collapse keeps Quick Settings open"
    );

    // The chevron area is part of the tile body and toggles the card too.
    let chevron = element(&rt, "control-wifi-chevron").rect;
    press_rect(&mut rt, chevron);
    settle(&mut rt);
    assert_eq!(rt.state.quick_page, QuickPage::Wifi);
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(WifiCommand::SetWatching { active: true })
    );
    assert_eq!(wifi_rx.try_recv(), Ok(WifiCommand::Refresh));

    // First Esc collapses the card, stops watching and returns focus to its tile; second closes.
    rt.update(|_, tx| tx.focus_when_shown("wifi-rescan", false));
    rt.frame(0.0);
    send_key(&mut rt, Key::Escape);
    assert_eq!(rt.state.quick_page, QuickPage::Root);
    assert_eq!(rt.state.wifi_focus, None);
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(WifiCommand::SetWatching { active: false })
    );
    assert!(rt.state.flyout.is_open(), "first Esc collapses detail only");
    rt.frame(0.0);
    assert!(
        element(&rt, "control-wifi").focused,
        "collapse returns focus to the Wi-Fi tile"
    );
    send_key(&mut rt, Key::Escape);
    assert!(
        !rt.state.flyout.is_open(),
        "second Esc closes Quick Settings"
    );

    // Reopening Quick Settings resets the detail card to collapsed.
    let mut state = islands();
    state.tray.wifi = super::model::BarTray::fixture_wifi();
    state.quick_page = QuickPage::Wifi;
    state.wifi_focus = Some(super::WifiFocus::Rescan);
    let frame = super::islands::frame(&state);
    super::panels::open_panel(&mut state, super::FlyoutKind::QuickSettings, frame.right);
    assert_eq!(state.quick_page, QuickPage::Root);
    assert_eq!(state.wifi_focus, None);
    assert_eq!(state.bluetooth_focus, None);
    for reason in [
        super::DismissReason::FocusLost,
        super::DismissReason::OutsideClick,
    ] {
        let mut state = islands();
        let frame = super::islands::frame(&state);
        state.flyout = super::FlyoutState::open(super::FlyoutKind::QuickSettings, frame.right);
        state.quick_page = QuickPage::Wifi;
        state.wifi_focus = Some(super::WifiFocus::Network(1));
        assert!(super::dismiss_transient(&mut state, reason));
        assert!(!state.flyout.is_open());
        assert_eq!(state.quick_page, QuickPage::Root);
        assert_eq!(state.wifi_focus, None);
    }
}

#[test]
fn keyboard_tile_activation_expands_and_toggles_icons() {
    let mut state = islands();
    state.tray.radios.wifi = Some(true);
    let (radio_tx, radio_rx) = mpsc::channel();
    let (wifi_tx, wifi_rx) = mpsc::channel();
    state.tray.radios_tx = Some(radio_tx);
    state.tray.wifi_tx = Some(wifi_tx);
    let mut rt = open_control(state);
    rt.update(|_, tx| tx.focus_when_shown("control-wifi", false));
    rt.frame(0.0);
    send_key(&mut rt, Key::Text(String::from(" ")));
    assert_eq!(rt.state.quick_page, QuickPage::Wifi);
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(WifiCommand::SetWatching { active: true })
    );
    assert_eq!(wifi_rx.try_recv(), Ok(WifiCommand::Refresh));
    assert!(
        radio_rx.try_recv().is_err(),
        "tile body expands, never toggles"
    );

    rt.update(|state, _| state.quick_page = QuickPage::Root);
    rt.frame(0.0);
    rt.update(|_, tx| tx.focus_when_shown("control-wifi-icon", false));
    rt.frame(0.0);
    send_key(&mut rt, Key::Text(String::from(" ")));
    assert_eq!(
        radio_rx.try_recv(),
        Ok(RadioCommand::Set {
            wifi: true,
            on: false
        })
    );
    assert_eq!(
        rt.state.radio_pending.map(|pending| pending.target.kind),
        Some(RadioKind::Wifi)
    );

    for (key, expected) in [
        ("control-wifi", "Wi-Fi"),
        ("control-bluetooth", "Rockerz 650 Pro"),
        ("control-airplane", "Airplane"),
        ("control-night-light", "Night light"),
        ("control-cast", "Cast"),
        ("control-accessibility", "Accessibility"),
    ] {
        assert!(has_text(&rt, expected), "{key} title {expected}");
        assert!(element(&rt, key).focusable, "{key}");
    }
}

#[test]
fn detail_rows_are_30_dip_five_visible_and_scroll_to_focus() {
    let mut state = islands();
    state.quick_page = QuickPage::Wifi;
    let mut snapshot = super::model::BarTray::fixture_wifi();
    let template = snapshot.networks[1].clone();
    for index in 0..12 {
        let mut network = template.clone();
        network.ssid = format!("Network {index:02}");
        network.profile = Some(format!("Network {index:02}"));
        network.saved = true;
        network.connected = false;
        network.signal = Some(50);
        snapshot.networks.push(network);
    }
    state.tray.wifi = snapshot;
    let (wifi_tx, _wifi_rx) = mpsc::channel();
    state.tray.wifi_tx = Some(wifi_tx);
    let mut rt = open_control(state);
    let panel = element(&rt, "island-panel-control").rect;
    assert!(panel[3] <= 476.0, "long list clamps to the room: {panel:?}");
    let list = element(&rt, "wifi-list");
    let quick = PanelTokens::ios().quick;
    let list_gap = PanelTokens::ios().device.list_gap;
    let expected = 5.0 * quick.detail_row + 4.0 * list_gap;
    assert_eq!(list.rect[3], expected, "five 30 DIP rows visible");
    assert!(list.scroll_axes[1], "the network list scrolls");
    assert!(rt.find("control-wifi").is_some());
    assert_eq!(element(&rt, "wifi-network-0").rect[3], 30.0);
    assert_eq!(element(&rt, "wifi-network-1").rect[3], 30.0);
    let actions = element(&rt, "wifi-actions");
    assert!(
        actions.rect[1] + actions.rect[3] <= panel[1] + panel[3] + 0.5,
        "footer actions stay inside the clamped panel: {:?} vs {panel:?}",
        actions.rect
    );

    rt.update(|state, tx| {
        state.wifi_focus = Some(super::WifiFocus::Rescan);
        tx.focus_when_shown("wifi-rescan", false);
    });
    rt.frame(0.0);
    send_key(&mut rt, Key::Up);
    assert_eq!(rt.state.wifi_focus, Some(super::WifiFocus::Network(17)));
    let list = element(&rt, "wifi-list");
    let last = element(&rt, "wifi-network-17");
    assert!(
        last.rect[1] >= list.rect[1] - 1.0
            && last.rect[1] + last.rect[3] <= list.rect[1] + list.rect[3] + 1.0,
        "scroll_into_view keeps the focused row visible: row {:?} list {:?}",
        last.rect,
        list.rect
    );
}

#[test]
fn detail_rows_short_lists_fit_without_scrolling() {
    let mut state = islands();
    state.quick_page = QuickPage::Wifi;
    let mut short = super::model::BarTray::fixture_wifi();
    short.networks.truncate(4);
    state.tray.wifi = short;
    let rt = open_control(state);
    let ios = PanelTokens::ios();
    let list = element(&rt, "wifi-list");
    let four = 4.0 * ios.quick.detail_row + 3.0 * ios.device.list_gap;
    assert_eq!(list.rect[3], four);
    assert_eq!(element(&rt, "wifi-network-0").rect[3], 30.0);
    assert!(rt.find("wifi-header").is_none());
    assert!(rt.find("wifi-back").is_none());

    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    let rt = open_control(state);
    let list = element(&rt, "bluetooth-list");
    let two = 2.0 * ios.quick.detail_row + ios.device.list_gap;
    assert_eq!(list.rect[3], two);
    assert_eq!(element(&rt, "bluetooth-device-0").rect[3], 30.0);
    assert!(rt.find("bluetooth-header").is_none());
}

#[test]
fn wifi_detail_focus_keys_activate_rows_and_actions() {
    let mut state = islands();
    state.quick_page = QuickPage::Wifi;
    let (wifi_tx, wifi_rx) = mpsc::channel();
    let (shell_tx, shell_rx) = mpsc::channel();
    state.tray.wifi_tx = Some(wifi_tx);
    state.shell_tx = Some(shell_tx);
    let mut rt = open_control(state);
    focus(&mut rt, "control-wifi");

    send_key(&mut rt, Key::Down);
    assert_eq!(rt.state.wifi_focus, Some(super::WifiFocus::Network(0)));
    assert!(
        element(&rt, "wifi-network-0").border_color.is_some(),
        "focused row paints the focus ring"
    );
    send_key(&mut rt, Key::Enter);
    assert_eq!(wifi_rx.try_recv(), Ok(WifiCommand::Disconnect));
    press(&mut rt, "wifi-disconnect");
    assert_eq!(wifi_rx.try_recv(), Ok(WifiCommand::Disconnect));

    send_key(&mut rt, Key::Right);
    assert_eq!(rt.state.wifi_focus, Some(super::WifiFocus::Network(1)));
    send_key(&mut rt, Key::Text(String::from(" ")));
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(WifiCommand::ConnectSaved {
            profile: String::from("Office 5G")
        })
    );
    assert_eq!(
        rt.state.wifi_connecting.as_ref().map(|c| c.ssid.as_str()),
        Some("Office 5G"),
        "a row connect arms the bounded connecting display"
    );
    send_key(&mut rt, Key::Down);
    assert_eq!(rt.state.wifi_focus, Some(super::WifiFocus::Network(2)));
    send_key(&mut rt, Key::Enter);
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(WifiCommand::ConnectSaved {
            profile: String::from("Guest Open")
        })
    );

    // An unsaved WPA2-PSK row opens the inline masked password editor.
    send_key(&mut rt, Key::Down);
    assert_eq!(rt.state.wifi_focus, Some(super::WifiFocus::Network(3)));
    send_key(&mut rt, Key::Enter);
    assert_eq!(rt.state.wifi_focus, Some(super::WifiFocus::Password));
    assert!(rt.state.wifi_password.open);
    assert_eq!(rt.state.wifi_password.ssid, "Cafe Secure");
    let auto = element(&rt, "wifi-password-autoconnect");
    assert_eq!(auto.role, "checkbox");
    assert!(
        rt.find("wifi-password-check").is_some(),
        "connect automatically defaults on"
    );
    assert!(element(&rt, "wifi-password-submit").focusable);
    assert!(element(&rt, "wifi-password-cancel").focusable);
    assert!(
        !rt.elements().iter().any(|info| info
            .text
            .as_deref()
            .is_some_and(|text| text.contains("passphrase"))),
        "the password never appears in the element tree"
    );

    // Empty and short passwords fail validation without emitting a command.
    send_key(&mut rt, Key::Enter);
    assert!(has_text(&rt, "Password must be 8 to 63 characters."));
    rt.update(|state, _| {
        state.wifi_password.edit.replace_text("short");
    });
    send_key(&mut rt, Key::Enter);
    assert!(has_text(&rt, "Password must be 8 to 63 characters."));
    assert!(wifi_rx.try_recv().is_err(), "invalid passwords never leave");

    rt.update(|state, _| {
        state.wifi_password.edit.replace_text("good-passphrase");
    });
    send_key(&mut rt, Key::Enter);
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(WifiCommand::ConnectSecured {
            ssid: String::from("Cafe Secure"),
            password: String::from("good-passphrase"),
            connect_automatically: true,
        })
    );
    assert!(!rt.state.wifi_password.open, "submit clears the editor");
    assert!(rt.state.wifi_password.edit.text.is_empty());
    assert_eq!(rt.state.wifi_focus, Some(super::WifiFocus::Network(3)));

    // An unsaved other-auth row is actionable: it opens Windows Wi-Fi settings.
    send_key(&mut rt, Key::Down);
    assert_eq!(rt.state.wifi_focus, Some(super::WifiFocus::Network(4)));
    let connect = element(&rt, "wifi-connect-4");
    assert!(
        connect.focusable,
        "other-auth action is focusable, never inert"
    );
    assert_eq!(
        connect.label.as_deref(),
        Some("Join Neighbour Secure in Windows Settings")
    );
    send_key(&mut rt, Key::Enter);
    assert_eq!(shell_rx.try_recv(), Ok(ShellAction::WifiSettings));
    assert!(
        !rt.state.flyout.is_open(),
        "settings redirect closes the panel"
    );

    let mut state = islands();
    state.quick_page = QuickPage::Wifi;
    let (wifi_tx, wifi_rx) = mpsc::channel();
    state.tray.wifi_tx = Some(wifi_tx);
    let mut rt = open_control(state);
    focus(&mut rt, "control-wifi");
    send_key(&mut rt, Key::Up);
    assert_eq!(
        rt.state.wifi_focus,
        Some(super::WifiFocus::Settings),
        "Up from no focus wraps to the last target"
    );
    send_key(&mut rt, Key::Left);
    assert_eq!(rt.state.wifi_focus, Some(super::WifiFocus::Rescan));
    send_key(&mut rt, Key::Text(String::from(" ")));
    assert_eq!(wifi_rx.try_recv(), Ok(WifiCommand::Refresh));
    send_key(&mut rt, Key::Right);
    assert_eq!(rt.state.wifi_focus, Some(super::WifiFocus::Settings));
}

#[test]
fn bluetooth_detail_focus_keys_activate_footer_and_wrap() {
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
        Some(super::BluetoothFocus::Device(0))
    );
    assert!(element(&rt, "bluetooth-device-0").border_color.is_some());
    // Travel Mouse is a non-audio info row; the cursor skips it.
    assert!(!element(&rt, "bluetooth-device-1").focusable);
    send_key(&mut rt, Key::Down);
    assert_eq!(
        rt.state.bluetooth_focus,
        Some(super::BluetoothFocus::Refresh)
    );
    send_key(&mut rt, Key::Text(String::from(" ")));
    assert_eq!(bluetooth_rx.try_recv(), Ok(BluetoothCommand::Refresh));
    send_key(&mut rt, Key::Down);
    assert_eq!(
        rt.state.bluetooth_focus,
        Some(super::BluetoothFocus::Settings)
    );
    send_key(&mut rt, Key::Enter);
    assert_eq!(shell_rx.try_recv(), Ok(ShellAction::BluetoothSettings));
    assert!(!rt.state.flyout.is_open());

    let mut state = islands();
    state.quick_page = QuickPage::Bluetooth;
    let mut rt = open_control(state);
    focus(&mut rt, "control-bluetooth");
    send_key(&mut rt, Key::Up);
    assert_eq!(
        rt.state.bluetooth_focus,
        Some(super::BluetoothFocus::Settings)
    );
    send_key(&mut rt, Key::Escape);
    assert_eq!(rt.state.quick_page, QuickPage::Root);
    rt.frame(0.0);
    assert!(element(&rt, "control-bluetooth").focused);
}

#[test]
fn feature_tiles_execute_airplane_radios_and_shell_redirects() {
    // Airplane: both radios on -> two off commands through the tile body.
    let mut state = islands();
    state.tray.radios.wifi = Some(true);
    state.tray.radios.bluetooth = Some(true);
    let (radio_tx, radio_rx) = mpsc::channel();
    state.tray.radios_tx = Some(radio_tx);
    let mut rt = open_control(state);
    press(&mut rt, "control-airplane");
    assert_eq!(
        radio_rx.try_recv(),
        Ok(RadioCommand::Set {
            wifi: true,
            on: false
        })
    );
    assert_eq!(
        radio_rx.try_recv(),
        Ok(RadioCommand::Set {
            wifi: false,
            on: false
        })
    );
    assert!(radio_rx.try_recv().is_err());
    assert!(
        rt.state.flyout.is_open(),
        "airplane keeps Quick Settings open"
    );

    // Both off -> two on commands through the icon action.
    let mut state = islands();
    state.tray.radios.wifi = Some(false);
    state.tray.radios.bluetooth = Some(false);
    let (radio_tx, radio_rx) = mpsc::channel();
    state.tray.radios_tx = Some(radio_tx);
    let mut rt = open_control(state);
    assert_eq!(
        element(&rt, "control-airplane").label.as_deref(),
        Some("Airplane: turns Wi-Fi and Bluetooth off")
    );
    press(&mut rt, "control-airplane-icon");
    assert_eq!(
        radio_rx.try_recv(),
        Ok(RadioCommand::Set {
            wifi: true,
            on: true
        })
    );
    assert_eq!(
        radio_rx.try_recv(),
        Ok(RadioCommand::Set {
            wifi: false,
            on: true
        })
    );
    assert!(radio_rx.try_recv().is_err());

    // One known radio -> one command only. Neither worker snapshot can prove
    // Bluetooth on, so the radio snapshot stays the only source.
    let mut state = islands();
    state.tray.radios.wifi = Some(true);
    state.tray.radios.bluetooth = None;
    state.tray.wifi = openotch_platform::wifi::WifiSnapshot::empty();
    state.tray.bluetooth = openotch_platform::bluetooth::BluetoothSnapshot::empty();
    let (radio_tx, radio_rx) = mpsc::channel();
    state.tray.radios_tx = Some(radio_tx);
    let mut rt = open_control(state);
    press(&mut rt, "control-airplane");
    assert_eq!(
        radio_rx.try_recv(),
        Ok(RadioCommand::Set {
            wifi: true,
            on: false
        })
    );
    assert!(radio_rx.try_recv().is_err());

    // No known radio and no snapshot evidence -> honest disabled tile and no command.
    let mut state = islands();
    state.tray.radios.wifi = None;
    state.tray.radios.bluetooth = None;
    state.tray.wifi = openotch_platform::wifi::WifiSnapshot::empty();
    state.tray.bluetooth = openotch_platform::bluetooth::BluetoothSnapshot::empty();
    let (radio_tx, radio_rx) = mpsc::channel();
    state.tray.radios_tx = Some(radio_tx);
    let mut rt = open_control(state);
    let airplane = element(&rt, "control-airplane");
    assert!(!airplane.focusable);
    assert_eq!(airplane.label.as_deref(), Some("Airplane: unavailable"));
    assert_eq!(airplane.fill, PanelTokens::ios().quick.tile_disabled_fill);
    assert!(!element(&rt, "control-airplane-icon").focusable);
    press(&mut rt, "control-airplane");
    assert!(radio_rx.try_recv().is_err());

    // Redirect tiles: body and icon both emit one typed shell action.
    for (key, icon_key, action) in [
        (
            "control-night-light",
            "control-night-light-icon",
            ShellAction::NightLightSettings,
        ),
        ("control-cast", "control-cast-icon", ShellAction::Cast),
        (
            "control-accessibility",
            "control-accessibility-icon",
            ShellAction::AccessibilitySettings,
        ),
    ] {
        for pressed in [key, icon_key] {
            let mut state = islands();
            let (shell_tx, shell_rx) = mpsc::channel();
            state.shell_tx = Some(shell_tx);
            let mut rt = open_control(state);
            press(&mut rt, pressed);
            assert_eq!(shell_rx.try_recv(), Ok(action.clone()), "{pressed}");
            assert!(shell_rx.try_recv().is_err());
            assert!(!rt.state.flyout.is_open(), "{pressed} closes the panel");
        }
    }

    // Missing shell channel reports an honest notice instead of faking action.
    let mut rt = open_control(islands());
    press(&mut rt, "control-cast");
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("The native shell action is unavailable in this run")
    );
}

#[test]
fn radio_icon_toggle_is_optimistic_confirms_and_rolls_back_after_deadline() {
    let mut state = islands();
    state.tray.radios.wifi = Some(true);
    state.tray.radios.bluetooth = Some(false);
    let (radio_tx, radio_rx) = mpsc::channel();
    state.tray.radios_tx = Some(radio_tx);
    let mut rt = open_control(state);
    let ios = PanelTokens::ios();

    press(&mut rt, "control-wifi-icon");
    assert_eq!(
        radio_rx.try_recv(),
        Ok(RadioCommand::Set {
            wifi: true,
            on: false
        })
    );
    let pending = rt.state.radio_pending.expect("optimistic target held");
    assert_eq!(pending.target.kind, RadioKind::Wifi);
    assert!(!pending.target.on);
    assert_eq!(pending.deadline, 4.0);
    assert_eq!(
        element(&rt, "control-wifi").label.as_deref(),
        Some("Wi-Fi: off"),
        "tile optimistically paints Off"
    );
    settle(&mut rt);
    assert_eq!(
        element(&rt, "control-wifi").fill,
        ios.quick.tile_off_fill,
        "optimistic off uses the off fill"
    );
    assert_eq!(
        rt.state.radio_pending.map(|pending| pending.deadline),
        Some(4.0),
        "settling frames never drops the one-shot pending target"
    );
    assert_eq!(
        element(&rt, "control-wifi-icon").label.as_deref(),
        Some("Wi-Fi radio: turn on")
    );
    assert!(has_text(&rt, "Off"));
    assert_eq!(rt.state.quick_page, QuickPage::Root, "icon never expands");

    // A matching snapshot confirms the optimistic target.
    rt.update(|state, _| {
        assert!(state.apply_radio_snapshot(RadioSnapshot {
            wifi: Some(false),
            bluetooth: Some(false),
            reason: None,
        }));
    });
    rt.frame(0.0);
    assert_eq!(rt.state.radio_pending, None);
    assert_eq!(
        element(&rt, "control-wifi").label.as_deref(),
        Some("Wi-Fi: off")
    );

    // Bluetooth off -> optimistic on; timeout rolls back with an honest notice.
    press(&mut rt, "control-bluetooth-icon");
    assert_eq!(
        radio_rx.try_recv(),
        Ok(RadioCommand::Set {
            wifi: false,
            on: true
        })
    );
    assert_eq!(
        element(&rt, "control-bluetooth").label.as_deref(),
        Some("Bluetooth: Rockerz 650 Pro, connected"),
        "optimistic on keeps the connected subtitle"
    );
    let deadline = rt
        .state
        .radio_pending
        .expect("bluetooth target held")
        .deadline;
    assert_eq!(
        deadline, 5.0,
        "pressed at clock 1.0 after settling one second"
    );
    rt.update(|state, _| {
        assert!(!super::control_centre::poll(state, deadline - 0.1));
        assert!(
            super::control_centre::poll(state, deadline),
            "the one-shot deadline rolls the target back"
        );
        assert!(!super::control_centre::poll(state, deadline), "one-shot");
    });
    rt.frame(0.0);
    assert_eq!(rt.state.radio_pending, None);
    assert_eq!(
        element(&rt, "control-bluetooth").label.as_deref(),
        Some("Bluetooth: off"),
        "timeout restores the snapshot state"
    );
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("Bluetooth did not respond. Check Windows radio access.")
    );

    // A disagreeing snapshot rolls back immediately with the worker reason.
    press(&mut rt, "control-wifi-icon");
    assert!(rt.state.radio_pending.is_some());
    rt.update(|state, _| {
        assert!(state.apply_radio_snapshot(RadioSnapshot {
            wifi: Some(false),
            bluetooth: Some(false),
            reason: Some(String::from("Access denied by Windows")),
        }));
    });
    rt.frame(0.0);
    assert_eq!(rt.state.radio_pending, None);
    assert_eq!(rt.state.notice.as_deref(), Some("Access denied by Windows"));
    assert_eq!(
        element(&rt, "control-wifi").label.as_deref(),
        Some("Wi-Fi: off")
    );
}

#[test]
fn unavailable_radio_tiles_are_disabled_and_never_send() {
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
    for (key, icon_key, label) in [
        ("control-wifi", "control-wifi-icon", "Wi-Fi: unavailable"),
        (
            "control-bluetooth",
            "control-bluetooth-icon",
            "Bluetooth: unavailable",
        ),
    ] {
        let tile = element(&rt, key);
        assert_eq!(tile.fill, ios.quick.tile_disabled_fill, "{key}");
        assert_eq!(tile.label.as_deref(), Some(label), "{key}");
        assert!(!tile.focusable, "{key}");
        assert!(!element(&rt, icon_key).focusable, "{icon_key}");
        press(&mut rt, key);
        press(&mut rt, icon_key);
    }
    assert!(
        radio_rx.try_recv().is_err()
            && wifi_rx.try_recv().is_err()
            && bluetooth_rx.try_recv().is_err(),
        "unavailable tiles and icons never send commands"
    );
    assert_eq!(rt.state.quick_page, QuickPage::Root);
    assert!(rt.state.notice.is_none());
}

#[test]
fn radio_icon_without_worker_reports_notice_and_no_pending_state() {
    let mut state = islands();
    state.tray.radios.wifi = Some(true);
    let mut rt = open_control(state);
    press(&mut rt, "control-wifi-icon");
    assert_eq!(rt.state.radio_pending, None);
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("Radio control is unavailable in this run")
    );

    let mut state = islands();
    state.tray.radios.wifi = Some(true);
    let (tx, rx) = mpsc::channel();
    drop(rx);
    state.tray.radios_tx = Some(tx);
    let mut rt = open_control(state);
    press(&mut rt, "control-wifi-icon");
    assert_eq!(rt.state.radio_pending, None);
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("The radio worker has stopped")
    );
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
    activate(&mut rt, "control-gear");
    assert_eq!(rx.try_recv(), Ok(ShellAction::OpenSettings));
    assert!(rx.try_recv().is_err());

    let mut rt = open_control(islands());
    focus(&mut rt, "control-wifi");
    send_key(&mut rt, Key::Escape);
    assert!(!rt.state.flyout.is_open());
}

#[test]
fn keyboard_activation_emits_media_and_slider_commands() {
    let mut state = islands();
    state
        .tray
        .apply_media(super::model::BarTray::fixture_media_with_art());
    let (audio_tx, audio_rx) = mpsc::channel();
    let (media_tx, media_rx) = mpsc::channel();
    state.tray.audio_tx = Some(audio_tx);
    state.tray.media_tx = Some(media_tx);
    let mut rt = open_control(state);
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
    rt.update(|_, tx| tx.focus_when_shown("control-volume-up", false));
    rt.frame(0.0);
    send_key(&mut rt, Key::Text(String::from(" ")));
    assert_eq!(
        audio_rx.try_recv(),
        Ok(openotch_platform::audio::AudioCommand::VolumeUp)
    );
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
        "control-wifi-icon",
        "control-bluetooth-icon",
        "control-volume-up",
        "control-brightness-down",
        "control-media-next",
    ] {
        activate(&mut rt, key);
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
    activate(&mut rt, "control-wifi-icon");
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("The radio worker has stopped")
    );
    activate(&mut rt, "control-volume-up");
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("The audio worker has stopped")
    );
    activate(&mut rt, "control-brightness-up");
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("The brightness worker has stopped")
    );
    activate(&mut rt, "control-media-play");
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

#[test]
fn detail_states_have_honest_copy_inside_the_inline_card() {
    let mut state = islands();
    state.quick_page = QuickPage::Wifi;
    state.tray.radios.wifi = Some(true);
    state.tray.wifi = WifiSnapshot::empty();
    let rt = open_control(state);
    assert!(has_text(&rt, "Looking for networks..."));
    assert!(has_text(&rt, "Windows is scanning for Wi-Fi networks."));
    assert!(rt.find("wifi-state").is_some());
    assert!(rt.find("wifi-detail").is_some());

    let mut state = islands();
    state.quick_page = QuickPage::Wifi;
    state.tray.radios.wifi = Some(false);
    let rt = open_control(state);
    assert!(has_text(&rt, "Wi-Fi is off"));
    assert!(has_text(&rt, "Turn Wi-Fi on to see networks."));
    assert!(rt.find("wifi-list").is_none());
    assert!(rt.find("control-wifi").is_some());

    let mut state = islands();
    state.quick_page = QuickPage::Wifi;
    state.tray.radios.wifi = Some(true);
    state.tray.wifi = WifiSnapshot::unavailable("Access denied by Windows");
    let (shell_tx, shell_rx) = mpsc::channel();
    state.shell_tx = Some(shell_tx);
    let mut rt = open_control(state);
    assert!(has_text(&rt, "Location access is needed"));
    assert!(has_text(
        &rt,
        "Allow Location access for desktop apps in Privacy & security > Location, then Rescan."
    ));
    let location = element(&rt, "wifi-location-settings");
    assert!(location.focusable);
    assert_eq!(
        location.label.as_deref(),
        Some("Open Location privacy settings")
    );
    press(&mut rt, "wifi-location-settings");
    assert_eq!(
        shell_rx.try_recv(),
        Ok(ShellAction::LocationPrivacySettings)
    );

    let mut state = islands();
    state.quick_page = QuickPage::Wifi;
    state.tray.radios.wifi = Some(true);
    state.tray.wifi = WifiSnapshot::unavailable("Access denied by Windows");
    let (shell_tx, shell_rx) = mpsc::channel();
    state.shell_tx = Some(shell_tx);
    let mut rt = open_control(state);
    press(&mut rt, "wifi-settings");
    assert_eq!(shell_rx.try_recv(), Ok(ShellAction::WifiSettings));

    let mut state = islands();
    state.quick_page = QuickPage::Wifi;
    state.tray.radios.wifi = Some(true);
    state.tray.wifi = WifiSnapshot::unavailable("The Windows WLAN service is not running");
    let rt = open_control(state);
    assert!(has_text(&rt, "Wi-Fi service is not running"));
    assert!(has_text(
        &rt,
        "The WLAN AutoConfig service is not running. Start it in Windows Services."
    ));

    let mut state = islands();
    state.quick_page = QuickPage::Wifi;
    state.tray.radios.wifi = Some(true);
    state.tray.wifi.reason = Some(String::from(
        "Neighbour Secure is not a saved network; join it in Windows Settings",
    ));
    let rt = open_control(state);
    assert!(rt.find("wifi-notice").is_some());
    assert!(
        rt.find("wifi-list").is_some(),
        "list stays visible with notice"
    );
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
