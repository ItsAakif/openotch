//! Wi-Fi tile and inline detail-card parity tests.
//!
//! Every test drives fake Wi-Fi, radio and shell channels with the virtual
//! clock; no test opens a WLAN handle, touches a real profile or sends a real
//! password anywhere. The card lives inside the shared inline detail card below
//! the parity tile grid with 30 DIP rows and five visible rows before scrolling.

use std::sync::mpsc;

use openotch_platform::wifi::{WifiCommand, WifiConnection, WifiIssue, WifiSnapshot};
use openotch_ui::rune::Key;
use openotch_ui::theme::{PanelTokens, Theme};
use openotch_ui::tokens;

use super::control_test_support::{
    element, focus, has_text, islands, keyed, open_control, open_stacked, press, send_key,
    text_element, themed,
};
use super::{QuickPage, ShellAction, WifiFocus};

fn fixture_state() -> super::BarState {
    let mut state = islands();
    state.quick_page = QuickPage::Wifi;
    state
}

/// Advance the virtual clock so the card's layout spring settles before pointer use.
fn settle_wifi(rt: &mut openotch_ui::rune::Runtime<super::BarState>) {
    rt.frame(0.5);
    rt.frame(1.0);
}

#[test]
fn wifi_tile_shows_subtitle_or_honest_state_and_truncates() {
    let mut state = islands();
    state.tray.wifi.connected = Some(WifiConnection {
        ssid: String::from("A Very Long Network Name 5G"),
        signal: Some(70),
    });
    let rt = open_control(state);
    let tile = element(&rt, "control-wifi");
    assert_eq!(
        tile.label.as_deref(),
        Some("Wi-Fi: A Very Long N..., connected")
    );
    assert!(has_text(&rt, "Wi-Fi"));
    assert!(has_text(&rt, "A Very Long N..."), "tile subtitle truncates");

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
fn wifi_tile_expands_the_inline_card_in_every_theme_with_watch_and_rescan() {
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
        assert!(rt.state.wifi_watching, "{theme:?}");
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
        assert_eq!(
            wifi_rx.try_recv(),
            Ok(WifiCommand::SetWatching { active: true }),
            "{theme:?} watches while open"
        );
        assert_eq!(wifi_rx.try_recv(), Ok(WifiCommand::Refresh), "{theme:?}");
        assert!(wifi_rx.try_recv().is_err(), "{theme:?} sends one rescan");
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
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(WifiCommand::SetWatching { active: true })
    );
    assert_eq!(wifi_rx.try_recv(), Ok(WifiCommand::Refresh));
    assert!(radio_rx.try_recv().is_err());
    assert!(rt.find("wifi-detail").is_some());
    assert!(rt.find("wifi-header").is_none());
}

#[test]
fn wifi_inline_card_renders_rows_notes_signal_lock_actions_and_footer() {
    let rt = open_control(fixture_state());
    let ios = PanelTokens::ios();
    let quick = ios.quick;

    assert!(rt.find("wifi-list").is_some());
    assert_eq!(keyed(&rt, "wifi-network-").len(), 6);
    assert_eq!(element(&rt, "wifi-network-0").rect[3], quick.detail_row);
    assert_eq!(
        element(&rt, "wifi-network-0").label.as_deref(),
        Some("HomeNet: Connected, Secured, signal 88%")
    );
    assert_eq!(
        element(&rt, "wifi-network-1").label.as_deref(),
        Some("Office 5G: Saved, Secured, signal 64%")
    );
    assert_eq!(
        element(&rt, "wifi-network-3").label.as_deref(),
        Some("Cafe Secure: Available, Secured, signal 46%, join with password")
    );
    assert_eq!(
        element(&rt, "wifi-network-4").label.as_deref(),
        Some("Neighbour Secure: Available, Secured, signal 30%, join in Windows Settings")
    );
    assert_eq!(
        element(&rt, "wifi-network-5").label.as_deref(),
        Some("Library Wi-Fi: Available, Open, signal 22%")
    );
    assert_eq!(
        text_element(&rt, "Connected").text.as_deref(),
        Some("Connected")
    );
    assert!(has_text(&rt, "Saved"));
    assert!(!has_text(&rt, "Connecting..."));

    // Signal bars on each non-connected row with a reported signal; lock only unsaved secured.
    assert!(
        rt.find("wifi-signal-0").is_none(),
        "the connected row keeps SSID room and carries signal in its label"
    );
    for index in 1..6 {
        assert!(
            rt.find(&format!("wifi-signal-{index}")).is_some(),
            "signal {index}"
        );
    }
    assert!(rt.find("wifi-lock-3").is_some());
    assert!(rt.find("wifi-lock-4").is_some());
    assert!(rt.find("wifi-lock-0").is_none());
    assert!(rt.find("wifi-lock-1").is_none());
    assert!(rt.find("wifi-lock-2").is_none());
    assert!(rt.find("wifi-lock-5").is_none());

    // Every row and visible action is focusable and labelled, never inert.
    for index in 0..6 {
        let row = element(&rt, &format!("wifi-network-{index}"));
        assert!(row.focusable, "row {index} focusable");
        assert_eq!(row.role, "button");
        assert!(row.label.as_deref().is_some_and(|label| !label.is_empty()));
    }
    for index in 1..=5 {
        let connect = element(&rt, &format!("wifi-connect-{index}"));
        assert!(connect.focusable, "connect button {index}");
        assert_eq!(connect.role, "button");
    }
    for index in [0, 1, 2] {
        let forget = element(&rt, &format!("wifi-forget-{index}"));
        assert!(forget.focusable, "forget button {index}");
        assert_eq!(
            forget.label.as_deref(),
            Some(format!("Forget {}", ["HomeNet", "Office 5G", "Guest Open"][index]).as_str())
        );
    }
    for index in [3, 4, 5] {
        assert!(rt.find(&format!("wifi-forget-{index}")).is_none());
    }
    assert_eq!(
        element(&rt, "wifi-disconnect").label.as_deref(),
        Some("Disconnect from HomeNet")
    );
    assert!(element(&rt, "wifi-disconnect").focusable);
    assert_eq!(
        element(&rt, "wifi-connect-4").label.as_deref(),
        Some("Join Neighbour Secure in Windows Settings")
    );

    assert_eq!(
        element(&rt, "wifi-rescan").label.as_deref(),
        Some("Rescan Wi-Fi networks")
    );
    assert_eq!(
        element(&rt, "wifi-settings").label.as_deref(),
        Some("Wi-Fi settings")
    );
    assert!(element(&rt, "wifi-rescan").focusable);
    assert!(element(&rt, "wifi-settings").focusable);

    // Six rows scroll at the five-row 30 DIP viewport.
    let list = element(&rt, "wifi-list");
    let five = 5.0 * quick.detail_row + 4.0 * ios.device.list_gap;
    assert_eq!(list.rect[3], five, "five visible 30 DIP rows");
    assert!(list.scroll_axes[1]);
    let panel = element(&rt, "island-panel-control");
    assert!(
        panel.rect[3] <= 472.0,
        "panel fits its room: {:?}",
        panel.rect
    );
}

#[test]
fn wifi_row_clicks_and_actions_route_typed_commands_and_settings() {
    let mut state = fixture_state();
    let (wifi_tx, wifi_rx) = mpsc::channel();
    state.tray.wifi_tx = Some(wifi_tx);
    let mut rt = open_control(state);

    press(&mut rt, "wifi-network-0");
    assert_eq!(wifi_rx.try_recv(), Ok(WifiCommand::Disconnect));
    press(&mut rt, "wifi-disconnect");
    assert_eq!(wifi_rx.try_recv(), Ok(WifiCommand::Disconnect));

    press(&mut rt, "wifi-network-1");
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(WifiCommand::ConnectSaved {
            profile: String::from("Office 5G")
        })
    );
    assert_eq!(
        rt.state.wifi_connecting.as_ref().map(|c| c.ssid.as_str()),
        Some("Office 5G")
    );
    press(&mut rt, "wifi-connect-2");
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(WifiCommand::ConnectSaved {
            profile: String::from("Guest Open")
        }),
        "open saved profile connects"
    );
    press(&mut rt, "wifi-forget-1");
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(WifiCommand::Forget {
            profile: String::from("Office 5G")
        })
    );
    press(&mut rt, "wifi-forget-0");
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(WifiCommand::Forget {
            profile: String::from("HomeNet")
        })
    );

    rt.update(|_, tx| tx.scroll_into_view("wifi-network-5"));
    rt.frame(0.0);
    settle_wifi(&mut rt);
    press(&mut rt, "wifi-network-5");
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(WifiCommand::ConnectOpen {
            ssid: String::from("Library Wi-Fi")
        })
    );
    assert_eq!(
        rt.state.wifi_connecting.as_ref().map(|c| c.ssid.as_str()),
        Some("Library Wi-Fi")
    );
    press(&mut rt, "wifi-connect-5");
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(WifiCommand::ConnectOpen {
            ssid: String::from("Library Wi-Fi")
        })
    );

    // Other-auth row opens Windows Settings and closes the panel, never WlanConnect.
    let (shell_tx, shell_rx) = mpsc::channel();
    rt.state.shell_tx = Some(shell_tx);
    press(&mut rt, "wifi-network-4");
    assert_eq!(shell_rx.try_recv(), Ok(ShellAction::WifiSettings));
    assert!(wifi_rx.try_recv().is_err());
    assert!(!rt.state.flyout.is_open());
    assert!(rt.state.tray.wifi.issue.is_none());
}

#[test]
fn wifi_actions_without_a_worker_report_honest_notices() {
    let state = fixture_state();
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
    assert!(
        rt.state.wifi_connecting.is_none(),
        "no optimistic connecting without a worker"
    );

    let mut state = fixture_state();
    let (tx, rx) = mpsc::channel();
    drop(rx);
    state.tray.wifi_tx = Some(tx);
    let mut rt = open_control(state);
    press(&mut rt, "wifi-network-0");
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("The Wi-Fi worker has stopped")
    );
    assert_eq!(
        rt.state.tray.wifi,
        WifiSnapshot::unavailable("The Wi-Fi worker has stopped")
    );
    assert!(rt.state.wifi_connecting.is_none());
}

#[test]
fn wifi_password_editor_is_masked_validates_and_clears() {
    let mut state = fixture_state();
    let (wifi_tx, wifi_rx) = mpsc::channel();
    state.tray.wifi_tx = Some(wifi_tx);
    let mut rt = open_control(state);

    press(&mut rt, "wifi-network-3");
    settle_wifi(&mut rt);
    assert!(rt.state.wifi_password.open);
    assert_eq!(rt.state.wifi_password.ssid, "Cafe Secure");
    assert_eq!(rt.state.wifi_focus, Some(WifiFocus::Password));
    assert!(rt.find("wifi-password").is_some());
    assert!(rt.find("wifi-password-block").is_some());
    assert_eq!(element(&rt, "wifi-password-autoconnect").role, "checkbox");
    assert!(
        rt.find("wifi-password-check").is_some(),
        "connect automatically defaults on"
    );
    assert!(element(&rt, "wifi-password-submit").focusable);
    assert!(element(&rt, "wifi-password-cancel").focusable);
    assert_eq!(
        element(&rt, "wifi-password").text,
        None,
        "masked field exposes no text"
    );

    // Typing a secret never puts it into the element tree or labels.
    rt.update(|state, _| {
        state.wifi_password.edit.replace_text("hunter2secret");
    });
    rt.frame(0.0);
    assert!(
        rt.elements()
            .iter()
            .all(|info| info.text.as_deref() != Some("hunter2secret")
                && info.label.as_deref() != Some("hunter2secret")),
        "password never shown in text or labels"
    );

    // Empty/short submission fails validation without emitting a command.
    rt.update(|state, _| {
        state.wifi_password.edit.replace_text("");
    });
    rt.frame(0.0);
    send_key(&mut rt, Key::Enter);
    assert!(has_text(&rt, "Password must be 8 to 63 characters."));
    assert!(rt.state.wifi_password.open);
    assert!(rt.find("wifi-password-error").is_some());
    rt.update(|state, _| {
        state.wifi_password.edit.replace_text("1234567");
    });
    rt.frame(0.0);
    send_key(&mut rt, Key::Enter);
    assert!(has_text(&rt, "Password must be 8 to 63 characters."));
    assert!(wifi_rx.try_recv().is_err(), "short password never emits");

    rt.update(|state, _| {
        state.wifi_password.edit.replace_text("a".repeat(64));
    });
    rt.frame(0.0);
    send_key(&mut rt, Key::Enter);
    assert!(has_text(&rt, "Password must be 8 to 63 characters."));
    assert!(wifi_rx.try_recv().is_err(), "overlong password never emits");

    // Checkbox toggles the auto-connect choice and clears the validation error.
    rt.update(|state, _| {
        state.wifi_password.edit.replace_text("12345678");
    });
    rt.frame(0.0);
    press(&mut rt, "wifi-password-autoconnect");
    assert!(!rt.state.wifi_password.connect_automatically);
    assert!(rt.find("wifi-password-check").is_none());
    assert!(rt.state.wifi_password.error.is_none());

    // Cancel clears the field and returns focus to the row without a command.
    press(&mut rt, "wifi-password-cancel");
    assert!(!rt.state.wifi_password.open);
    assert!(rt.state.wifi_password.edit.text.is_empty());
    assert!(
        rt.state.wifi_password.connect_automatically,
        "cancel resets the default"
    );
    assert_eq!(rt.state.wifi_focus, Some(WifiFocus::Network(3)));
    assert!(rt.find("wifi-password-block").is_none());
    assert!(wifi_rx.try_recv().is_err());

    // Valid submission with auto-connect off emits exactly one ConnectSecured.
    let (wifi_tx, wifi_rx) = mpsc::channel();
    rt.state.tray.wifi_tx = Some(wifi_tx);
    press(&mut rt, "wifi-network-3");
    settle_wifi(&mut rt);
    press(&mut rt, "wifi-password-autoconnect");
    rt.update(|state, _| {
        state.wifi_password.edit.replace_text("eightchars");
    });
    rt.frame(0.0);
    press(&mut rt, "wifi-password-submit");
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(WifiCommand::ConnectSecured {
            ssid: String::from("Cafe Secure"),
            password: String::from("eightchars"),
            connect_automatically: false,
        })
    );
    assert!(wifi_rx.try_recv().is_err());
    assert!(!rt.state.wifi_password.open);
    assert!(
        rt.state.wifi_password.edit.text.is_empty(),
        "password cleared after submit"
    );
    assert!(
        rt.state
            .wifi_connecting
            .as_ref()
            .is_some_and(|c| c.ssid == "Cafe Secure"),
        "connecting display armed"
    );
}

#[test]
fn wifi_password_supports_63_characters_and_defaults_auto_connect_on() {
    let mut state = fixture_state();
    let (wifi_tx, wifi_rx) = mpsc::channel();
    state.tray.wifi_tx = Some(wifi_tx);
    let mut rt = open_control(state);
    press(&mut rt, "wifi-network-3");
    settle_wifi(&mut rt);
    let long_ok = "a".repeat(63);
    rt.update(|state, _| {
        state.wifi_password.edit.replace_text(long_ok.clone());
    });
    rt.frame(0.0);
    press(&mut rt, "wifi-password-submit");
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(WifiCommand::ConnectSecured {
            ssid: String::from("Cafe Secure"),
            password: long_ok,
            connect_automatically: true,
        })
    );
}

#[test]
fn wifi_password_keyboard_stepping_covers_field_checkbox_submit_cancel_rows_footer() {
    let mut state = fixture_state();
    let (wifi_tx, _wifi_rx) = mpsc::channel();
    let (shell_tx, shell_rx) = mpsc::channel();
    state.tray.wifi_tx = Some(wifi_tx);
    state.shell_tx = Some(shell_tx);
    let mut rt = open_control(state);
    press(&mut rt, "wifi-network-3");
    settle_wifi(&mut rt);
    assert_eq!(rt.state.wifi_focus, Some(WifiFocus::Password));

    // Space types into the masked field instead of activating a target.
    send_key(&mut rt, Key::Text(String::from(" ")));
    assert_eq!(rt.state.wifi_focus, Some(WifiFocus::Password));
    assert!(rt.state.wifi_password.edit.text.contains(' '));

    send_key(&mut rt, Key::Down);
    assert_eq!(rt.state.wifi_focus, Some(WifiFocus::PasswordAutoConnect));
    assert!(
        element(&rt, "wifi-password-autoconnect")
            .border_color
            .is_some()
    );
    send_key(&mut rt, Key::Text(String::from(" ")));
    assert!(!rt.state.wifi_password.connect_automatically);

    send_key(&mut rt, Key::Down);
    assert_eq!(rt.state.wifi_focus, Some(WifiFocus::PasswordSubmit));
    assert!(element(&rt, "wifi-password-submit").border_color.is_some());
    send_key(&mut rt, Key::Down);
    assert_eq!(rt.state.wifi_focus, Some(WifiFocus::PasswordCancel));
    send_key(&mut rt, Key::Down);
    assert_eq!(rt.state.wifi_focus, Some(WifiFocus::Network(4)));
    assert!(element(&rt, "wifi-network-4").border_color.is_some());
    send_key(&mut rt, Key::Down);
    assert_eq!(rt.state.wifi_focus, Some(WifiFocus::Network(5)));
    send_key(&mut rt, Key::Down);
    assert_eq!(rt.state.wifi_focus, Some(WifiFocus::Rescan));
    send_key(&mut rt, Key::Down);
    assert_eq!(rt.state.wifi_focus, Some(WifiFocus::Settings));
    send_key(&mut rt, Key::Down);
    assert_eq!(
        rt.state.wifi_focus,
        Some(WifiFocus::Network(0)),
        "wraps to first row"
    );

    // Enter on Settings emits the shell action; Up wraps to the last target.
    focus(&mut rt, "control-wifi");
    rt.update(|state, _| state.wifi_focus = None);
    rt.frame(0.0);
    send_key(&mut rt, Key::Up);
    assert_eq!(rt.state.wifi_focus, Some(WifiFocus::Settings));
    send_key(&mut rt, Key::Enter);
    assert_eq!(shell_rx.try_recv(), Ok(ShellAction::WifiSettings));

    let mut state = fixture_state();
    let (wifi_tx, wifi_rx) = mpsc::channel();
    state.tray.wifi_tx = Some(wifi_tx);
    let mut rt = open_control(state);
    press(&mut rt, "wifi-network-3");
    settle_wifi(&mut rt);
    rt.update(|state, _| {
        state.wifi_password.edit.replace_text("validpass");
    });
    rt.frame(0.0);
    send_key(&mut rt, Key::Down);
    send_key(&mut rt, Key::Down);
    assert_eq!(rt.state.wifi_focus, Some(WifiFocus::PasswordSubmit));
    send_key(&mut rt, Key::Enter);
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(WifiCommand::ConnectSecured {
            ssid: String::from("Cafe Secure"),
            password: String::from("validpass"),
            connect_automatically: true,
        })
    );
}

#[test]
fn wifi_connecting_note_and_sixteen_second_poll_are_bounded() {
    let mut state = fixture_state();
    state.tray.wifi.connecting = Some(String::from("Office 5G"));
    state.wifi_connecting = Some(super::WifiConnecting {
        ssid: String::from("Office 5G"),
        deadline: 16.0,
    });
    let mut rt = open_control(state);
    assert!(has_text(&rt, "Connecting..."));
    assert_eq!(
        element(&rt, "wifi-network-1").label.as_deref(),
        Some("Office 5G: Connecting, Secured, signal 64%")
    );
    assert!(rt.find("wifi-note-1").is_some());

    assert!(!super::control_centre::poll(&mut rt.state, 15.9));
    assert!(rt.state.wifi_connecting.is_some());
    assert!(super::control_centre::poll(&mut rt.state, 16.0));
    assert!(
        rt.state.wifi_connecting.is_none(),
        "16 s connecting deadline clears"
    );
    assert!(
        rt.state.tray.wifi.connecting.is_none(),
        "stale snapshot connecting marker clears with the bounded display"
    );
    assert!(
        !super::control_centre::poll(&mut rt.state, 16.0),
        "one-shot, no idle wake"
    );
    for at in [17.0, 60.0, 3600.0] {
        assert!(!super::control_centre::poll(&mut rt.state, at));
    }

    // A worker snapshot carrying the connecting SSID also shows the note.
    let mut state = fixture_state();
    state.tray.wifi.connecting = Some(String::from("Guest Open"));
    let rt = open_control(state);
    assert!(has_text(&rt, "Connecting..."));
    assert_eq!(
        element(&rt, "wifi-network-2").label.as_deref(),
        Some("Guest Open: Connecting, Open, signal 52%")
    );

    // A confirming snapshot clears the optimistic connecting display.
    let mut state = fixture_state();
    state.wifi_connecting = Some(super::WifiConnecting {
        ssid: String::from("Office 5G"),
        deadline: 16.0,
    });
    let mut snapshot = state.tray.wifi.clone();
    snapshot.connected = Some(WifiConnection {
        ssid: String::from("Office 5G"),
        signal: Some(70),
    });
    assert!(state.apply_wifi_snapshot(snapshot));
    assert!(state.wifi_connecting.is_none());
}

#[test]
fn wifi_issue_states_have_honest_copy_retry_and_location_link() {
    let mut state = fixture_state();
    state.tray.wifi = WifiSnapshot::with_issue(WifiIssue::RadioOff);
    let rt = open_control(state);
    assert!(has_text(&rt, "Wi-Fi is off"));
    assert!(has_text(&rt, "Turn Wi-Fi on to see networks."));
    assert!(rt.find("wifi-list").is_none());
    assert!(rt.find("wifi-state").is_some());
    assert!(element(&rt, "wifi-rescan").focusable);

    let mut state = fixture_state();
    state.tray.wifi = WifiSnapshot::with_issue(WifiIssue::ServiceDisabled);
    let rt = open_control(state);
    assert!(has_text(&rt, "Wi-Fi service is disabled"));
    assert!(has_text(
        &rt,
        "The WLAN AutoConfig service is disabled. Enable it in Windows Services."
    ));
    assert!(rt.find("wifi-location-settings").is_none());

    let mut state = fixture_state();
    state.tray.wifi = WifiSnapshot::with_issue(WifiIssue::NoAdapter);
    let rt = open_control(state);
    assert!(has_text(&rt, "No Wi-Fi adapter found"));
    assert!(has_text(&rt, "Connect a Wi-Fi adapter and Rescan."));

    let mut state = fixture_state();
    state.tray.wifi = WifiSnapshot::with_issue(WifiIssue::AccessDenied);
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

    // Keyboard stepping covers the Location settings link and the footer.
    let mut state = fixture_state();
    state.tray.wifi = WifiSnapshot::with_issue(WifiIssue::AccessDenied);
    let (shell_tx, shell_rx) = mpsc::channel();
    state.shell_tx = Some(shell_tx);
    let mut rt = open_control(state);
    focus(&mut rt, "control-wifi");
    send_key(&mut rt, Key::Down);
    assert_eq!(rt.state.wifi_focus, Some(WifiFocus::LocationSettings));
    send_key(&mut rt, Key::Down);
    assert_eq!(rt.state.wifi_focus, Some(WifiFocus::Rescan));
    send_key(&mut rt, Key::Up);
    send_key(&mut rt, Key::Enter);
    assert_eq!(
        shell_rx.try_recv(),
        Ok(ShellAction::LocationPrivacySettings)
    );

    let mut state = fixture_state();
    state.quick_page = QuickPage::Wifi;
    state.tray.wifi = WifiSnapshot::with_issue(WifiIssue::ScanFailed);
    let (wifi_tx, wifi_rx) = mpsc::channel();
    state.tray.wifi_tx = Some(wifi_tx);
    let mut rt = open_control(state);
    assert!(has_text(&rt, "Could not scan for networks"));
    assert!(has_text(
        &rt,
        "Windows could not scan for Wi-Fi networks. Rescan to try again."
    ));
    press(&mut rt, "wifi-rescan");
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(WifiCommand::Refresh),
        "Rescan retries"
    );

    let mut state = fixture_state();
    state.tray.wifi = WifiSnapshot::with_issue(WifiIssue::Other(String::from(
        "Windows returned a short record",
    )));
    let rt = open_control(state);
    assert!(has_text(&rt, "Wi-Fi unavailable"));
    assert!(has_text(&rt, "Windows returned a short record"));

    let mut state = fixture_state();
    state.tray.wifi = WifiSnapshot::empty();
    state.tray.radios.wifi = Some(true);
    let rt = open_control(state);
    assert!(has_text(&rt, "Looking for networks..."));
    assert!(has_text(&rt, "Windows is scanning for Wi-Fi networks."));

    let mut state = fixture_state();
    state.tray.wifi = super::model::BarTray::fixture_wifi_empty();
    let rt = open_control(state);
    assert!(has_text(&rt, "No networks found"));
    assert!(has_text(&rt, "Rescan to look for Wi-Fi networks."));
    assert!(element(&rt, "wifi-rescan").focusable);
}

#[test]
fn wifi_watch_stops_on_collapse_close_switch_settings_and_dismiss() {
    for (label, dismiss) in [
        ("focus lost", super::DismissReason::FocusLost),
        ("outside click", super::DismissReason::OutsideClick),
    ] {
        let mut state = islands();
        let (wifi_tx, wifi_rx) = mpsc::channel();
        state.tray.wifi_tx = Some(wifi_tx);
        let mut rt = open_control(state);
        press(&mut rt, "control-wifi");
        assert_eq!(
            wifi_rx.try_recv(),
            Ok(WifiCommand::SetWatching { active: true })
        );
        assert_eq!(wifi_rx.try_recv(), Ok(WifiCommand::Refresh));
        assert!(super::dismiss_transient(&mut rt.state, dismiss));
        assert_eq!(
            wifi_rx.try_recv(),
            Ok(WifiCommand::SetWatching { active: false }),
            "{label} stops watching"
        );
        assert!(!rt.state.wifi_watching, "{label}");
        assert_eq!(rt.state.quick_page, QuickPage::Root);
    }

    // Settings redirect from the footer stops watching, clears password and closes.
    let mut state = islands();
    let (wifi_tx, wifi_rx) = mpsc::channel();
    let (shell_tx, shell_rx) = mpsc::channel();
    state.tray.wifi_tx = Some(wifi_tx);
    state.shell_tx = Some(shell_tx);
    let mut rt = open_control(state);
    press(&mut rt, "control-wifi");
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(WifiCommand::SetWatching { active: true })
    );
    assert_eq!(wifi_rx.try_recv(), Ok(WifiCommand::Refresh));
    press(&mut rt, "wifi-network-3");
    rt.update(|state, _| state.wifi_password.edit.replace_text("hidden-pass"));
    rt.frame(0.0);
    press(&mut rt, "wifi-settings");
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(WifiCommand::SetWatching { active: false })
    );
    assert_eq!(shell_rx.try_recv(), Ok(ShellAction::WifiSettings));
    assert!(!rt.state.flyout.is_open());
    assert!(!rt.state.wifi_password.open);
    assert!(rt.state.wifi_password.edit.text.is_empty());

    // Collapse (Esc) clears the password as well as stopping the watcher.
    let mut state = islands();
    let (wifi_tx, wifi_rx) = mpsc::channel();
    state.tray.wifi_tx = Some(wifi_tx);
    let mut rt = open_control(state);
    press(&mut rt, "control-wifi");
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(WifiCommand::SetWatching { active: true })
    );
    assert_eq!(wifi_rx.try_recv(), Ok(WifiCommand::Refresh));
    press(&mut rt, "wifi-network-3");
    rt.update(|state, _| state.wifi_password.edit.replace_text("hidden-pass"));
    rt.frame(0.0);
    send_key(&mut rt, Key::Escape);
    assert_eq!(rt.state.quick_page, QuickPage::Root);
    assert_eq!(
        wifi_rx.try_recv(),
        Ok(WifiCommand::SetWatching { active: false })
    );
    assert!(!rt.state.wifi_password.open);
    assert!(rt.state.wifi_password.edit.text.is_empty());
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
            element(&rt, "wifi-rescan").rect[3],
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
        for index in 0..6 {
            let row = element(&rt, &format!("wifi-network-{index}"));
            let right = row.rect[0] + row.rect[2];
            let panel_right = panel.rect[0] + panel.rect[2];
            assert!(
                right <= panel_right + 0.5,
                "{theme:?} row {index} stays inside the panel: {:?} vs {:?}",
                row.rect,
                panel.rect
            );
            for suffix in [
                "wifi-note-",
                "wifi-signal-",
                "wifi-lock-",
                "wifi-connect-",
                "wifi-forget-",
            ] {
                for info in keyed(&rt, &format!("{suffix}{index}")) {
                    assert!(
                        info.rect[0] + info.rect[2] <= right + 0.5,
                        "{theme:?} {suffix}{index} stays inside its row: {:?} vs {:?}",
                        info.rect,
                        row.rect
                    );
                }
            }
        }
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
    state.wifi_focus = Some(WifiFocus::Rescan);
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
