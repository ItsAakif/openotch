//! Wi-Fi tile label and device-page tests.
//!
//! Every test drives fake WiFi, radio and shell channels; no test opens a WLAN
//! handle or performs an OS call. The tests cover the tile's SSID/honest states,
//! page open refresh, saved-profile Connect only, unsaved secured refusal,
//! radio toggle, Refresh, Wi-Fi settings link, Back/Esc layering and the
//! loading/empty/radio-off/denied/unavailable copy across all four themes.

use std::sync::mpsc;

use openotch_platform::radios::RadioCommand;
use openotch_platform::wifi::{WifiCommand, WifiSnapshot};
use openotch_ui::rune::{Key, Runtime};
use openotch_ui::theme::{PanelTokens, Theme};
use openotch_ui::tokens;

use super::control_test_support::{
    element, has_text, islands, keyed, open_control, open_stacked, press, send_key, text_element,
    themed,
};
use super::panels::PanelRoom;
use super::{BarState, QuickPage, ShellAction, WifiFocus};

fn open_wifi(mut state: BarState) -> Runtime<BarState> {
    state.quick_page = QuickPage::Wifi;
    state.wifi_focus = None;
    let mut rt = open_control(state);
    rt.update(|_, tx| tx.focus_when_shown("wifi-back", false));
    rt.frame(0.0);
    rt
}

#[test]
fn wifi_tile_shows_ssid_or_honest_state_and_truncates() {
    let mut state = islands();
    state.tray.wifi.connected = Some(openotch_platform::wifi::WifiConnection {
        ssid: String::from("A Very Long Network Name 5G"),
        signal: Some(70),
    });
    let rt = open_control(state);
    let tile = element(&rt, "control-wifi");
    assert_eq!(
        tile.label.as_deref(),
        Some("Wi-Fi: A Very Long N..., connected")
    );
    assert!(has_text(&rt, "A Very Long N..."), "tile title truncates");
    assert!(has_text(&rt, "Connected"));

    let mut state = islands();
    state.tray.radios.wifi = Some(false);
    let rt = open_control(state);
    assert_eq!(
        element(&rt, "control-wifi").label.as_deref(),
        Some("Wi-Fi: off")
    );
    assert_eq!(
        element(&rt, "control-wifi").fill,
        rt.state.tokens().panel().quick.tile_off_fill,
        "a stale connected snapshot never paints the radio-off tile as on"
    );
    assert!(has_text(&rt, "Wi-Fi"));
    assert!(has_text(&rt, "Off"));

    let mut state = islands();
    state.tray.radios.wifi = Some(true);
    state.tray.wifi.connected = None;
    let rt = open_control(state);
    assert_eq!(
        element(&rt, "control-wifi").label.as_deref(),
        Some("Wi-Fi: on")
    );
    assert!(has_text(&rt, "On"));

    let mut state = islands();
    state.tray.radios.wifi = None;
    state.tray.wifi = WifiSnapshot::unavailable("Access denied by Windows");
    let rt = open_control(state);
    assert_eq!(
        element(&rt, "control-wifi").label.as_deref(),
        Some("Wi-Fi: unavailable")
    );
    assert!(!element(&rt, "control-wifi").focusable);
}

#[test]
fn wifi_tile_press_opens_page_in_every_theme_and_requests_one_refresh() {
    for (theme, accent) in [
        (Theme::Ios, tokens::ACCENT_CYAN),
        (Theme::Material, tokens::ACCENT_CYAN),
        (Theme::Haze, tokens::HAZE_ACCENT),
    ] {
        let mut state = themed(theme, accent);
        let (wifi_tx, wifi_rx) = mpsc::channel();
        let (radio_tx, radio_rx) = mpsc::channel();
        state.tray.wifi_tx = Some(wifi_tx);
        state.tray.radios_tx = Some(radio_tx);
        let mut rt = open_control(state);
        press(&mut rt, "control-wifi");
        assert_eq!(rt.state.quick_page, QuickPage::Wifi, "{theme:?}");
        assert!(rt.state.flyout.is_open(), "{theme:?} stays open");
        assert!(rt.find("wifi-header").is_some(), "{theme:?}");
        assert_eq!(wifi_rx.try_recv(), Ok(WifiCommand::Refresh), "{theme:?}");
        assert!(wifi_rx.try_recv().is_err(), "{theme:?} sends one refresh");
        assert!(
            radio_rx.try_recv().is_err(),
            "{theme:?} never toggles radio"
        );
    }

    let mut state = themed(Theme::Nthing, tokens::NOTHING_ACCENT);
    let (wifi_tx, wifi_rx) = mpsc::channel();
    let (radio_tx, radio_rx) = mpsc::channel();
    state.tray.wifi_tx = Some(wifi_tx);
    state.tray.radios_tx = Some(radio_tx);
    let mut rt = open_stacked(state, PanelTokens::nothing());
    press(&mut rt, "control-wifi");
    assert_eq!(rt.state.quick_page, QuickPage::Wifi);
    assert_eq!(wifi_rx.try_recv(), Ok(WifiCommand::Refresh));
    assert!(radio_rx.try_recv().is_err());
    assert!(rt.find("wifi-header").is_some());
}

#[test]
fn wifi_page_renders_header_toggle_card_mixed_networks_and_actions() {
    let rt = open_wifi(islands());
    let device = PanelTokens::ios().device;

    let back = element(&rt, "wifi-back");
    assert_eq!(back.role, "button");
    assert_eq!(back.label.as_deref(), Some("Back"));
    assert!(back.focusable);
    assert_eq!((back.rect[2], back.rect[3]), (device.back, device.back));
    assert!(back.rect[2] >= 32.0, "Back meets the 32 pt hit floor");
    let header = element(&rt, "wifi-header");
    assert_eq!((header.rect[3], device.header), (44.0, 44.0));

    let radio = element(&rt, "wifi-radio");
    assert_eq!(radio.role, "switch");
    assert_eq!(radio.label.as_deref(), Some("Wi-Fi: on"));
    assert!(radio.focusable);
    assert_eq!((radio.rect[3], device.row), (48.0, 48.0));

    let card = element(&rt, "wifi-connected");
    assert_eq!(card.role, "status");
    assert_eq!(card.label.as_deref(), Some("HomeNet"));
    assert_eq!(card.rect[3], device.card);
    assert!(has_text(&rt, "Connected - Signal 88%"));
    assert_eq!(
        element(&rt, "wifi-disconnect").label.as_deref(),
        Some("Disconnect from HomeNet")
    );

    assert!(rt.find("wifi-list").is_some());
    assert_eq!(keyed(&rt, "wifi-network-").len(), 4);
    let first = element(&rt, "wifi-network-0");
    assert_eq!(first.rect[3], device.row);
    assert_eq!(
        first.label.as_deref(),
        Some("HomeNet: Connected, Secured, signal 88%")
    );
    assert!(rt.find("wifi-lock-0").is_some(), "secured row shows lock");
    assert!(
        rt.find("wifi-connect-0").is_none(),
        "connected network offers no Connect"
    );
    let signal = rt
        .elements()
        .into_iter()
        .find(|info| info.key.as_deref() == Some("wifi-signal-0"))
        .expect("signal element");
    assert_eq!(signal.text.as_deref(), Some("88%"));

    let saved = element(&rt, "wifi-connect-1");
    assert!(saved.focusable);
    assert_eq!(saved.label.as_deref(), Some("Connect to Office 5G"));
    let open_saved = element(&rt, "wifi-connect-2");
    assert!(open_saved.focusable, "open saved profile is connectable");
    assert!(rt.find("wifi-lock-2").is_none(), "open row has no lock");
    let secured_unsaved = element(&rt, "wifi-connect-3");
    assert!(!secured_unsaved.focusable);
    assert_eq!(
        secured_unsaved.label.as_deref(),
        Some("Connect to Neighbour Secure: join in Windows Settings")
    );
    assert!(rt.find("wifi-lock-3").is_some());
    assert!(has_text(&rt, "Join in Windows Settings"));

    assert_eq!(
        element(&rt, "wifi-refresh").label.as_deref(),
        Some("Refresh Wi-Fi networks")
    );
    assert_eq!(
        element(&rt, "wifi-settings").label.as_deref(),
        Some("Wi-Fi settings")
    );
    assert_eq!(
        element(&rt, "island-panel-control").rect[3],
        442.0,
        "four rows follow their content height (416 + 24 padding + 2 rim)"
    );

    let mut short = islands();
    short.tray.wifi = super::model::BarTray::fixture_wifi_empty();
    short.quick_page = QuickPage::Wifi;
    let ios = PanelTokens::ios();
    let room = PanelRoom {
        width: tokens::BAR_PANEL_CONTROL_WIDTH,
        height: 472.0,
    };
    let natural = super::control_centre::panel_height(&short, &ios, room);
    assert!(
        natural < 472.0 && natural > 150.0,
        "empty page follows its content height: {natural}"
    );
}

#[test]
fn connect_sends_exactly_the_saved_profile_and_unsaved_never_connects() {
    let mut state = islands();
    state.quick_page = QuickPage::Wifi;
    let (wifi_tx, wifi_rx) = mpsc::channel();
    state.tray.wifi_tx = Some(wifi_tx);
    let mut rt = open_control(state);

    press(&mut rt, "wifi-connect-1");
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(WifiCommand::ConnectSaved {
            profile: String::from("Office 5G")
        })
    );
    assert!(wifi_rx.try_recv().is_err());
    press(&mut rt, "wifi-connect-2");
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(WifiCommand::ConnectSaved {
            profile: String::from("Guest Open")
        }),
        "open saved profile connects"
    );
    press(&mut rt, "wifi-connect-3");
    press(&mut rt, "wifi-network-3");
    assert!(
        wifi_rx.try_recv().is_err(),
        "unsaved secured never sends ConnectSaved"
    );
    press(&mut rt, "wifi-network-1");
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(WifiCommand::ConnectSaved {
            profile: String::from("Office 5G")
        }),
        "saved row press connects like its Connect button"
    );

    let mut state = islands();
    state.quick_page = QuickPage::Wifi;
    let before = state.tray.wifi.clone();
    let mut rt = open_control(state);
    press(&mut rt, "wifi-connect-1");
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("Wi-Fi control is unavailable in this run")
    );
    assert_eq!(
        rt.state.tray.wifi, before,
        "missing worker never invents state"
    );

    let mut state = islands();
    state.quick_page = QuickPage::Wifi;
    let (tx, rx) = mpsc::channel();
    drop(rx);
    state.tray.wifi_tx = Some(tx);
    let mut rt = open_control(state);
    press(&mut rt, "wifi-connect-1");
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("The Wi-Fi worker has stopped")
    );
    assert_eq!(
        rt.state.tray.wifi,
        WifiSnapshot::unavailable("The Wi-Fi worker has stopped")
    );
}

#[test]
fn keyboard_moves_focus_activates_and_back_returns_to_root() {
    let mut state = islands();
    state.quick_page = QuickPage::Wifi;
    let (radio_tx, radio_rx) = mpsc::channel();
    let (wifi_tx, wifi_rx) = mpsc::channel();
    let (shell_tx, shell_rx) = mpsc::channel();
    state.tray.radios_tx = Some(radio_tx);
    state.tray.wifi_tx = Some(wifi_tx);
    state.shell_tx = Some(shell_tx);
    let mut rt = open_control(state);
    rt.update(|_, tx| tx.focus_when_shown("wifi-back", false));
    rt.frame(0.0);

    send_key(&mut rt, Key::Down);
    assert_eq!(rt.state.wifi_focus, Some(WifiFocus::Back));
    assert!(
        element(&rt, "wifi-back").border_color.is_some(),
        "focused Back paints the focus ring"
    );
    send_key(&mut rt, Key::Down);
    assert_eq!(rt.state.wifi_focus, Some(WifiFocus::Radio));
    send_key(&mut rt, Key::Enter);
    assert_eq!(
        radio_rx.try_recv(),
        Ok(RadioCommand::Set {
            wifi: true,
            on: false
        })
    );
    send_key(&mut rt, Key::Down);
    assert_eq!(rt.state.wifi_focus, Some(WifiFocus::Disconnect));
    send_key(&mut rt, Key::Text(String::from(" ")));
    assert_eq!(wifi_rx.try_recv(), Ok(WifiCommand::Disconnect));
    send_key(&mut rt, Key::Down);
    assert_eq!(rt.state.wifi_focus, Some(WifiFocus::Network(0)));
    send_key(&mut rt, Key::Enter);
    assert!(
        wifi_rx.try_recv().is_err(),
        "connected row never reconnects"
    );
    send_key(&mut rt, Key::Down);
    assert_eq!(rt.state.wifi_focus, Some(WifiFocus::Network(1)));
    send_key(&mut rt, Key::Enter);
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(WifiCommand::ConnectSaved {
            profile: String::from("Office 5G")
        })
    );
    for _ in 0..3 {
        send_key(&mut rt, Key::Down);
    }
    assert_eq!(rt.state.wifi_focus, Some(WifiFocus::Refresh));
    send_key(&mut rt, Key::Text(String::from(" ")));
    assert_eq!(wifi_rx.try_recv(), Ok(WifiCommand::Refresh));
    send_key(&mut rt, Key::Down);
    assert_eq!(rt.state.wifi_focus, Some(WifiFocus::Settings));
    send_key(&mut rt, Key::Enter);
    assert_eq!(shell_rx.try_recv(), Ok(ShellAction::WifiSettings));
    assert!(!rt.state.flyout.is_open(), "settings link closes the panel");

    let mut state = islands();
    state.quick_page = QuickPage::Wifi;
    let mut rt = open_control(state);
    rt.update(|_, tx| tx.focus_when_shown("wifi-back", false));
    rt.frame(0.0);
    send_key(&mut rt, Key::Up);
    assert_eq!(
        rt.state.wifi_focus,
        Some(WifiFocus::Settings),
        "Up from no focus wraps to the last target"
    );
    rt.update(|state, _| state.wifi_focus = Some(WifiFocus::Back));
    rt.frame(0.0);
    send_key(&mut rt, Key::Enter);
    assert_eq!(rt.state.quick_page, QuickPage::Root);
    assert_eq!(rt.state.wifi_focus, None);
    assert!(rt.state.flyout.is_open(), "Back keeps Quick Settings open");

    let mut rt = open_wifi(islands());
    press(&mut rt, "wifi-back");
    assert_eq!(rt.state.quick_page, QuickPage::Root);
    assert!(rt.state.flyout.is_open());
    assert_eq!(rt.state.wifi_focus, None);
}

#[test]
fn escape_back_and_focus_loss_return_to_root_then_close() {
    let mut state = islands();
    state.quick_page = QuickPage::Wifi;
    state.wifi_focus = Some(WifiFocus::Refresh);
    let mut rt = open_control(state);
    rt.update(|_, tx| tx.focus_when_shown("wifi-back", false));
    rt.frame(0.0);
    send_key(&mut rt, Key::Escape);
    assert_eq!(rt.state.quick_page, QuickPage::Root);
    assert_eq!(rt.state.wifi_focus, None);
    assert!(rt.state.flyout.is_open());
    rt.update(|_, tx| tx.focus_when_shown("control-wifi", false));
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
        state.quick_page = QuickPage::Wifi;
        state.wifi_focus = Some(WifiFocus::Network(1));
        assert!(super::dismiss_transient(&mut state, reason));
        assert!(!state.flyout.is_open(), "{reason:?} closes Quick Settings");
        assert_eq!(state.quick_page, QuickPage::Root, "{reason:?}");
        assert_eq!(state.wifi_focus, None, "{reason:?}");
    }
}

#[test]
fn wifi_page_states_have_honest_copy() {
    let mut state = islands();
    state.quick_page = QuickPage::Wifi;
    state.tray.radios.wifi = Some(true);
    state.tray.wifi = WifiSnapshot::empty();
    let rt = open_control(state);
    assert!(has_text(&rt, "Looking for networks..."));
    assert!(has_text(&rt, "Windows is scanning for Wi-Fi networks."));
    assert!(rt.find("wifi-state").is_some());
    assert!(rt.find("wifi-list").is_none());

    let mut state = islands();
    state.quick_page = QuickPage::Wifi;
    state.tray.wifi = super::model::BarTray::fixture_wifi_empty();
    let rt = open_control(state);
    assert!(has_text(&rt, "No networks found"));
    assert!(has_text(&rt, "Refresh to scan again."));

    let mut state = islands();
    state.quick_page = QuickPage::Wifi;
    state.tray.radios.wifi = Some(false);
    let rt = open_control(state);
    let radio = element(&rt, "wifi-radio");
    assert_eq!(radio.label.as_deref(), Some("Wi-Fi: off"));
    assert!(has_text(&rt, "Wi-Fi is off"));
    assert!(has_text(&rt, "Turn Wi-Fi on to see networks."));
    assert!(rt.find("wifi-connected").is_none());
    assert!(rt.find("wifi-list").is_none());

    let mut state = islands();
    state.quick_page = QuickPage::Wifi;
    state.tray.radios.wifi = Some(true);
    state.tray.wifi = WifiSnapshot::unavailable("Access denied by Windows");
    let (shell_tx, shell_rx) = mpsc::channel();
    state.shell_tx = Some(shell_tx);
    let mut rt = open_control(state);
    assert!(has_text(&rt, "Access denied by Windows"));
    assert!(has_text(&rt, "Allow Wi-Fi access in Windows Settings."));
    assert_eq!(
        element(&rt, "wifi-state").label.as_deref(),
        Some("Access denied by Windows: Allow Wi-Fi access in Windows Settings.")
    );
    press(&mut rt, "wifi-settings");
    assert_eq!(shell_rx.try_recv(), Ok(ShellAction::WifiSettings));

    let mut state = islands();
    state.quick_page = QuickPage::Wifi;
    state.tray.radios.wifi = Some(true);
    state.tray.wifi = WifiSnapshot::unavailable("The Windows WLAN service is not running");
    let rt = open_control(state);
    assert!(has_text(&rt, "Wi-Fi adapter unavailable"));
    assert!(has_text(&rt, "The Windows WLAN service is not running"));

    let mut state = islands();
    state.quick_page = QuickPage::Wifi;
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
fn long_network_list_scrolls_inside_the_panel_room() {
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
    let rt = open_wifi(state);
    let panel = element(&rt, "island-panel-control");
    assert_eq!(panel.rect[3], 472.0, "long list clamps to the room");
    let list = element(&rt, "wifi-list");
    let device = PanelTokens::ios().device;
    assert!(
        list.rect[3] < 16.0 * device.row,
        "the viewport is shorter than 16 rows: {}",
        list.rect[3]
    );
    assert!(list.scroll_axes[1], "the network list scrolls vertically");
    let actions = element(&rt, "wifi-actions");
    assert!(
        actions.rect[1] + actions.rect[3] <= panel.rect[1] + panel.rect[3] + 0.5,
        "footer actions stay inside the clamped panel"
    );
}

#[test]
fn wifi_page_fits_all_four_themes_with_token_geometry() {
    for (theme, accent) in [
        (Theme::Ios, tokens::ACCENT_CYAN),
        (Theme::Material, tokens::ACCENT_CYAN),
        (Theme::Haze, tokens::HAZE_ACCENT),
    ] {
        let mut state = themed(theme, accent);
        state.quick_page = QuickPage::Wifi;
        let rt = open_control(state);
        let device = rt.state.tokens().panel().device;
        assert_eq!(element(&rt, "wifi-back").rect[2], device.back, "{theme:?}");
        assert_eq!(element(&rt, "wifi-radio").rect[3], device.row, "{theme:?}");
        assert_eq!(
            element(&rt, "wifi-connected").rect[3],
            device.card,
            "{theme:?}"
        );
        assert_eq!(
            element(&rt, "wifi-network-0").rect[3],
            device.row,
            "{theme:?}"
        );
        assert_eq!(
            element(&rt, "wifi-refresh").rect[3],
            device.button_h,
            "{theme:?}"
        );
        assert_eq!(
            element(&rt, "wifi-settings").rect[3],
            device.button_h,
            "{theme:?}"
        );
        assert!(rt.find("wifi-list").is_some(), "{theme:?}");
        let panel = element(&rt, "island-panel-control");
        assert!(panel.rect[3] <= 480.0, "{theme:?} fits its room");
        let text = text_element(&rt, "Office 5G");
        assert!(!text.text_cut, "{theme:?} shows the full Office 5G title");
    }

    let mut state = themed(Theme::Nthing, tokens::NOTHING_ACCENT);
    state.quick_page = QuickPage::Wifi;
    let device = PanelTokens::nothing().device;
    let rt = open_stacked(state, PanelTokens::nothing());
    assert_eq!(element(&rt, "wifi-back").rect[2], device.back);
    assert_eq!(element(&rt, "wifi-radio").rect[3], device.row);
    assert_eq!(element(&rt, "wifi-connected").rect[3], device.card);
    assert_eq!(element(&rt, "wifi-network-0").rect[3], device.row);
    assert!(rt.find("wifi-list").is_some());
    assert!(rt.find("wifi-settings").is_some());
    assert!(
        !text_element(&rt, "Office 5G").text_cut,
        "Nothing shows the full Office 5G title"
    );
}
