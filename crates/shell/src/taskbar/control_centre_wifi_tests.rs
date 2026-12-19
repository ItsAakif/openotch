//! Wi-Fi tile and inline detail-card tests.
//!
//! Every test drives fake Wi-Fi, radio and shell channels; no test opens a
//! WLAN handle or performs an OS call. The Wi-Fi page content now lives inside
//! the shared inline detail card below the parity tile grid, with 30 DIP rows
//! and five visible rows before scrolling.

use std::sync::mpsc;

use openotch_platform::wifi::{WifiCommand, WifiSnapshot};
use openotch_ui::rune::Key;
use openotch_ui::theme::{PanelTokens, Theme};
use openotch_ui::tokens;

use super::control_test_support::{
    element, has_text, islands, keyed, open_control, open_stacked, press, send_key, text_element,
    themed,
};
use super::{QuickPage, ShellAction, WifiFocus};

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
    assert!(!element(&rt, "control-wifi-icon").focusable);
}

#[test]
fn wifi_tile_expands_the_inline_card_in_every_theme_with_one_refresh() {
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
        assert!(rt.find("wifi-detail").is_some(), "{theme:?}");
        assert!(rt.find("wifi-header").is_none(), "{theme:?} has no header");
        assert!(
            rt.find("wifi-back").is_none(),
            "{theme:?} has no back target"
        );
        assert!(
            rt.find("control-wifi").is_some(),
            "{theme:?} keeps tiles visible"
        );
        assert_eq!(wifi_rx.try_recv(), Ok(WifiCommand::Refresh), "{theme:?}");
        assert!(wifi_rx.try_recv().is_err(), "{theme:?} sends one refresh");
        assert!(
            radio_rx.try_recv().is_err(),
            "{theme:?} body never toggles radio"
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
    assert!(rt.find("wifi-detail").is_some());
    assert!(rt.find("wifi-header").is_none());
}

#[test]
fn wifi_inline_card_renders_rows_actions_and_states() {
    let mut state = islands();
    state.quick_page = QuickPage::Wifi;
    let rt = open_control(state);
    let ios = PanelTokens::ios();
    let quick = ios.quick;

    assert_eq!(
        element(&rt, "wifi-detail").rect[3],
        element(&rt, "wifi-list").rect[3]
            + ios.device.section_gap
            + element(&rt, "wifi-actions").rect[3],
        "the inline card holds the list and footer"
    );
    assert!(rt.find("wifi-list").is_some());
    assert_eq!(keyed(&rt, "wifi-network-").len(), 4);
    let first = element(&rt, "wifi-network-0");
    assert_eq!(first.rect[3], quick.detail_row);
    assert_eq!(
        first.label.as_deref(),
        Some("HomeNet: Connected, Secured, signal 88%")
    );
    assert!(rt.find("wifi-lock-0").is_some(), "secured row shows lock");
    assert!(
        rt.find("wifi-signal-0").is_none(),
        "the connected row keeps its SSID room and carries the signal in its label"
    );
    let signal = rt
        .elements()
        .into_iter()
        .find(|info| info.key.as_deref() == Some("wifi-signal-1"))
        .expect("signal element");
    assert_eq!(signal.text.as_deref(), Some("64%"));
    assert_eq!(
        element(&rt, "wifi-disconnect").label.as_deref(),
        Some("Disconnect from HomeNet")
    );
    assert!(element(&rt, "wifi-disconnect").focusable);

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
    assert!(has_text(&rt, "Connected"));
    assert!(has_text(&rt, "Saved"));
    assert!(has_text(&rt, "Settings"));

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
        414.0,
        "four 30 DIP rows plus footer and the 2x3 grid fit the room"
    );
    assert!(rt.find("control-wifi").is_some());
    assert!(rt.find("control-accessibility").is_some());

    let mut short = islands();
    short.tray.wifi = super::model::BarTray::fixture_wifi_empty();
    short.quick_page = QuickPage::Wifi;
    let rt = open_control(short);
    let natural = element(&rt, "island-panel-control").rect[3];
    assert!(natural < 472.0 && natural > 200.0, "{natural}");
    assert!(rt.find("wifi-state").is_some());
}

#[test]
fn connect_and_unsaved_rows_route_typed_commands() {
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
    press(&mut rt, "wifi-network-1");
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(WifiCommand::ConnectSaved {
            profile: String::from("Office 5G")
        }),
        "saved row press connects like its Connect button"
    );
    press(&mut rt, "wifi-network-0");
    assert_eq!(wifi_rx.try_recv(), Ok(WifiCommand::Disconnect));
    press(&mut rt, "wifi-disconnect");
    assert_eq!(wifi_rx.try_recv(), Ok(WifiCommand::Disconnect));

    // Unsaved secured row is honest: redirect to Settings, never ConnectSaved.
    let mut state = islands();
    state.quick_page = QuickPage::Wifi;
    let (wifi_tx, wifi_rx) = mpsc::channel();
    let (shell_tx, shell_rx) = mpsc::channel();
    state.tray.wifi_tx = Some(wifi_tx);
    state.shell_tx = Some(shell_tx);
    let mut rt = open_control(state);
    press(&mut rt, "wifi-network-3");
    assert_eq!(shell_rx.try_recv(), Ok(ShellAction::WifiSettings));
    assert!(wifi_rx.try_recv().is_err());
    assert!(!rt.state.flyout.is_open());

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
fn wifi_detail_fits_all_four_themes_with_token_geometry() {
    for (theme, accent) in [
        (Theme::Ios, tokens::ACCENT_CYAN),
        (Theme::Material, tokens::ACCENT_CYAN),
        (Theme::Haze, tokens::HAZE_ACCENT),
    ] {
        let mut state = themed(theme, accent);
        state.quick_page = QuickPage::Wifi;
        let rt = open_control(state);
        let panel_tokens = rt.state.tokens().panel();
        let quick = panel_tokens.quick;
        let device = panel_tokens.device;
        assert_eq!(
            element(&rt, "wifi-network-0").rect[3],
            quick.detail_row,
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
        assert!(
            !text_element(&rt, "Office 5G").text_cut,
            "{theme:?} shows the full Office 5G title"
        );
    }

    let mut state = themed(Theme::Nthing, tokens::NOTHING_ACCENT);
    state.quick_page = QuickPage::Wifi;
    let quick = PanelTokens::nothing().quick;
    let rt = open_stacked(state, PanelTokens::nothing());
    assert_eq!(element(&rt, "wifi-network-0").rect[3], quick.detail_row);
    assert!(rt.find("wifi-list").is_some());
    assert!(rt.find("wifi-settings").is_some());
    assert!(
        !text_element(&rt, "Office 5G").text_cut,
        "Nothing shows the full Office 5G title"
    );
}

#[test]
fn escape_and_focus_loss_collapse_the_wifi_detail_then_close() {
    let mut state = islands();
    state.quick_page = QuickPage::Wifi;
    state.wifi_focus = Some(WifiFocus::Refresh);
    let mut rt = open_control(state);
    rt.update(|_, tx| tx.focus_when_shown("control-wifi", false));
    rt.frame(0.0);
    send_key(&mut rt, Key::Escape);
    assert_eq!(rt.state.quick_page, QuickPage::Root);
    assert_eq!(rt.state.wifi_focus, None);
    assert!(rt.state.flyout.is_open());
    send_key(&mut rt, Key::Escape);
    assert!(
        !rt.state.flyout.is_open(),
        "second Esc closes Quick Settings"
    );
}
