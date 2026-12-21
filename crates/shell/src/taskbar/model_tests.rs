//! Bar tray media artwork upload and fixture tests.

use std::sync::Arc;
use std::sync::mpsc;

use openotch_platform::media::{Artwork, MediaCommand, MediaSnapshot};
use openotch_platform::network::{EthernetState, NetworkCommand, NetworkSnapshot};

use super::model::{BarTray, MAX_MEDIA_ART_SIDE};

#[test]
fn apply_media_uploads_once_bounds_and_clears_artwork() {
    let mut tray = BarTray::default();
    let snapshot = BarTray::fixture_media_with_art();
    assert_eq!(snapshot, BarTray::fixture_media_with_art());
    let art = snapshot.artwork.clone().expect("fixture artwork");
    assert_eq!((art.width, art.height), (32, 32));
    assert_eq!(art.rgba.len(), 32 * 32 * 4);
    assert!(BarTray::fixture_media().artwork.is_none());

    tray.apply_media(snapshot.clone());
    let pixels = tray.media_art.as_ref().expect("art uploads");
    assert_eq!(pixels.size(), (32, 32));
    let signature = pixels.signature();
    tray.apply_media(snapshot.clone());
    assert_eq!(
        tray.media_art.as_ref().expect("art kept").signature(),
        signature,
        "a repeated snapshot reuses the pixel handle"
    );
    assert_eq!(tray.media, snapshot);

    let mut changed = snapshot.clone();
    let rgba: Arc<[u8]> = Arc::from(vec![128u8; 32 * 32 * 4]);
    changed.artwork = Some(Artwork {
        width: 32,
        height: 32,
        rgba,
        accent: [0x80, 0x80, 0x80],
    });
    tray.apply_media(changed);
    assert_eq!(
        tray.media_art.as_ref().expect("new art uploads").size(),
        (32, 32)
    );

    let mut oversize = snapshot.clone();
    oversize.artwork = Some(Artwork {
        width: MAX_MEDIA_ART_SIDE + 1,
        height: 1,
        rgba: Arc::from(vec![0u8; (MAX_MEDIA_ART_SIDE as usize + 1) * 4]),
        accent: [0; 3],
    });
    tray.apply_media(oversize);
    assert!(tray.media_art.is_none(), "oversize artwork is rejected");

    tray.apply_media(snapshot);
    assert!(tray.media_art.is_some());
    let (tx, rx) = mpsc::channel();
    tray.media_tx = Some(tx);
    drop(rx);
    assert!(!tray.send_media(MediaCommand::Next));
    assert!(tray.media_art.is_none(), "a stopped worker clears art");
    assert_eq!(tray.media, MediaSnapshot::empty());
    tray.apply_media(BarTray::fixture_media_with_art());
    assert!(tray.media_art.is_some());
    tray.apply_media(MediaSnapshot::empty());
    assert!(tray.media_art.is_none());
    assert_eq!(tray.media, MediaSnapshot::empty());
}

#[test]
fn request_media_reports_art_cleared_by_a_stopped_worker() {
    let mut tray = BarTray::default();
    tray.apply_media(BarTray::fixture_media_with_art());
    let (tx, rx) = mpsc::channel();
    tray.media_tx = Some(tx);
    drop(rx);
    assert!(tray.request_media(), "stopped worker with art is visible");
    assert!(tray.media_art.is_none());
}

#[test]
fn ethernet_and_battery_status_labels_are_honest() {
    let mut tray = BarTray::default();
    assert_eq!(tray.ethernet_label(), "Unavailable");
    assert_eq!(tray.ethernet_adapter(), None);
    assert_eq!(tray.battery_status_label(), "Battery unavailable");

    tray.network = NetworkSnapshot::connected("  Ethernet 2  ");
    assert_eq!(tray.ethernet_label(), "Connected");
    assert_eq!(tray.ethernet_adapter(), Some("Ethernet 2"));

    tray.network = NetworkSnapshot::not_connected();
    assert_eq!(tray.ethernet_label(), "Not connected");
    assert_eq!(tray.ethernet_adapter(), None);

    tray.network = NetworkSnapshot::unavailable_reason("Access denied by Windows");
    assert_eq!(tray.ethernet_label(), "Access denied by Windows");
    assert_eq!(tray.ethernet_adapter(), None);
    tray.network = NetworkSnapshot {
        ethernet: EthernetState::Unavailable,
        reason: Some(String::from("   ")),
    };
    assert_eq!(tray.ethernet_label(), "Unavailable");

    for (percent, charging, want) in [
        (Some(100), Some(true), "100% - Plugged in"),
        (Some(31), Some(false), "31%"),
        (Some(31), None, "31%"),
        (None, Some(true), "Plugged in"),
        (None, Some(false), "No battery"),
        (None, None, "Battery unavailable"),
    ] {
        tray.system.snapshot.battery_percent = percent;
        tray.system.snapshot.charging = charging;
        assert_eq!(
            tray.battery_status_label(),
            want,
            "{percent:?}/{charging:?}"
        );
    }

    let fixture = BarTray::fixture();
    assert_eq!(fixture.network, NetworkSnapshot::connected("Ethernet"));
    assert_eq!(fixture.ethernet_label(), "Connected");
    assert_eq!(fixture.battery_status_label(), "87% - Plugged in");
    assert_eq!(fixture.battery_label(), "Battery 87 percent, charging");
}

#[test]
fn request_network_sends_refresh_and_reports_a_stopped_worker() {
    let mut tray = BarTray::default();
    assert!(
        !tray.request_network(),
        "no worker attached changes nothing"
    );
    assert_eq!(tray.network, NetworkSnapshot::empty());

    let (tx, rx) = mpsc::channel();
    tray.network_tx = Some(tx);
    assert!(!tray.request_network());
    assert_eq!(rx.try_recv(), Ok(NetworkCommand::Refresh));
    assert!(rx.try_recv().is_err());

    let (tx, rx) = mpsc::channel();
    tray.network_tx = Some(tx);
    drop(rx);
    tray.network = NetworkSnapshot::connected("Ethernet");
    assert!(tray.request_network());
    assert_eq!(
        tray.network,
        NetworkSnapshot::unavailable_reason("The network worker has stopped")
    );
    assert!(
        !tray.request_network(),
        "the same stopped state does not change again"
    );
}

#[test]
fn wifi_labels_cover_connected_on_off_unavailable_and_truncation() {
    use openotch_platform::wifi::{WifiConnection, WifiNetwork, WifiSecurity, WifiSnapshot};

    use super::model::{
        BarTray, WIFI_TILE_MAX_CHARS, WifiRowAction, sort_wifi_networks, truncate_wifi_label,
        wifi_network_accessible_label, wifi_network_action, wifi_network_connectable,
        wifi_network_detail, wifi_network_forgettable, wifi_network_label, wifi_network_note,
        wifi_network_open_join, wifi_network_other_auth, wifi_network_password_join,
        wifi_network_show_lock, wifi_signal_bars,
    };

    let mut tray = BarTray::fixture();
    assert_eq!(tray.wifi, BarTray::fixture_wifi());
    assert_eq!(tray.wifi_tile_label(), "Wi-Fi");
    assert_eq!(tray.wifi_tile_detail(), "HomeNet");
    assert_eq!(tray.wifi_tile_subtitle(), "HomeNet");
    assert_eq!(
        tray.wifi_tile_accessible_label(),
        "Wi-Fi: HomeNet, connected"
    );
    assert_eq!(tray.wifi_connection_label(), "HomeNet");
    assert_eq!(tray.wifi_connection_detail(), "Connected - Signal 88%");
    assert!(tray.wifi_available());

    tray.wifi.connected = Some(WifiConnection {
        ssid: String::from("A Very Long Network Name 5G"),
        signal: Some(40),
    });
    let label = tray.wifi_tile_detail();
    assert_eq!(label.chars().count(), WIFI_TILE_MAX_CHARS);
    assert!(
        label.ends_with("..."),
        "overlong SSID subtitle truncates: {label}"
    );
    assert_eq!(tray.wifi_tile_subtitle(), label);
    assert_eq!(truncate_wifi_label("Short", 16), "Short");
    assert_eq!(
        truncate_wifi_label("1234567890123456", 16),
        "1234567890123456"
    );
    assert_eq!(
        truncate_wifi_label("12345678901234567", 16),
        "1234567890123..."
    );
    assert_eq!(
        tray.wifi_connection_detail(),
        "Connected - Signal 40%",
        "unknown security omits the security word"
    );

    tray.radios.wifi = Some(false);
    assert_eq!(tray.wifi_tile_label(), "Wi-Fi");
    assert_eq!(tray.wifi_tile_detail(), "Off");
    assert_eq!(tray.wifi_tile_accessible_label(), "Wi-Fi: off");
    assert_eq!(tray.wifi_connection_label(), "Wi-Fi is off");
    assert_eq!(
        tray.wifi_connection_detail(),
        "Turn Wi-Fi on to see networks"
    );

    tray.radios.wifi = Some(true);
    tray.wifi.connected = None;
    assert_eq!(tray.wifi_tile_label(), "Wi-Fi");
    assert_eq!(tray.wifi_tile_detail(), "On");
    assert_eq!(tray.wifi_tile_accessible_label(), "Wi-Fi: on");
    assert_eq!(tray.wifi_connection_label(), "Not connected");

    tray.wifi = WifiSnapshot::empty();
    assert_eq!(tray.wifi_tile_label(), "Wi-Fi");
    assert_eq!(tray.wifi_tile_detail(), "Unavailable");
    assert_eq!(tray.wifi_tile_accessible_label(), "Wi-Fi: unavailable");
    assert_eq!(tray.wifi_connection_label(), "Wi-Fi unavailable");
    assert_eq!(
        tray.wifi_connection_detail(),
        "Windows could not read Wi-Fi networks"
    );
    assert!(
        tray.wifi_available(),
        "radio state keeps the page reachable"
    );
    tray.radios.wifi = None;
    assert!(!tray.wifi_available());
    assert_eq!(tray.wifi_connection_label(), "Wi-Fi unavailable");

    let networks = BarTray::fixture_wifi().networks;
    assert_eq!(networks.len(), 6);
    assert_eq!(wifi_network_label(&networks[0]), "HomeNet");
    assert_eq!(wifi_network_detail(&networks[0]), "Connected - Secured");
    assert_eq!(wifi_network_detail(&networks[1]), "Saved - Secured");
    assert_eq!(wifi_network_detail(&networks[2]), "Saved - Open");
    assert_eq!(wifi_network_detail(&networks[3]), "Password join");
    assert_eq!(
        wifi_network_detail(&networks[4]),
        "Join in Windows Settings"
    );
    assert_eq!(wifi_network_note(&networks[0], false), "Connected");
    assert_eq!(wifi_network_note(&networks[1], false), "Saved");
    assert_eq!(wifi_network_note(&networks[3], false), "");
    assert_eq!(wifi_network_note(&networks[3], true), "Connecting...");
    assert_eq!(
        wifi_network_note(&networks[0], true),
        "Connected",
        "a connected row never downgrades to Connecting"
    );
    assert!(!wifi_network_connectable(&networks[0]), "connected row");
    assert!(wifi_network_connectable(&networks[1]), "saved secured row");
    assert!(wifi_network_connectable(&networks[2]), "open saved row");
    assert!(
        !wifi_network_connectable(&networks[3]),
        "unsaved secured row never offers ConnectSaved"
    );
    assert!(wifi_network_password_join(&networks[3]));
    assert!(wifi_network_other_auth(&networks[4]));
    assert!(wifi_network_open_join(&networks[5]));
    assert!(!wifi_network_password_join(&networks[4]));
    assert_eq!(wifi_network_action(&networks[0]), WifiRowAction::Disconnect);
    assert_eq!(
        wifi_network_action(&networks[1]),
        WifiRowAction::ConnectSaved {
            profile: String::from("Office 5G")
        }
    );
    assert_eq!(
        wifi_network_action(&networks[3]),
        WifiRowAction::JoinPassword {
            ssid: String::from("Cafe Secure")
        }
    );
    assert_eq!(
        wifi_network_action(&networks[4]),
        WifiRowAction::OpenSettings
    );
    assert_eq!(
        wifi_network_action(&networks[5]),
        WifiRowAction::ConnectOpen {
            ssid: String::from("Library Wi-Fi")
        }
    );
    assert_eq!(
        wifi_network_forgettable(&networks[0]),
        Some("HomeNet"),
        "a connected saved row can still be forgotten"
    );
    assert_eq!(wifi_network_forgettable(&networks[3]), None);
    assert!(wifi_network_show_lock(&networks[3]));
    assert!(wifi_network_show_lock(&networks[4]));
    assert!(
        !wifi_network_show_lock(&networks[1]),
        "saved rows show no lock"
    );
    assert!(!wifi_network_show_lock(&networks[5]));
    assert_eq!(wifi_signal_bars(Some(88)), 4);
    assert_eq!(wifi_signal_bars(Some(64)), 3);
    assert_eq!(wifi_signal_bars(Some(46)), 2);
    assert_eq!(wifi_signal_bars(Some(22)), 1);
    assert_eq!(wifi_signal_bars(Some(0)), 0);
    assert_eq!(wifi_signal_bars(None), 0);
    assert_eq!(
        wifi_network_accessible_label(&networks[4], false),
        "Neighbour Secure: Available, Secured, signal 30%, join in Windows Settings"
    );
    assert_eq!(
        wifi_network_accessible_label(&networks[3], true),
        "Cafe Secure: Connecting, Secured, signal 46%, join with password"
    );
    let open_unsaved = WifiNetwork {
        ssid: String::from("Cafe Guest"),
        saved: false,
        security: WifiSecurity::Open,
        connected: false,
        signal: Some(38),
        profile: None,
    };
    assert_eq!(wifi_network_detail(&open_unsaved), "Open - not saved");
    assert_eq!(
        wifi_network_action(&open_unsaved),
        WifiRowAction::ConnectOpen {
            ssid: String::from("Cafe Guest")
        }
    );
    let mut sorted = networks.clone();
    sorted.reverse();
    sort_wifi_networks(&mut sorted);
    assert_eq!(
        sorted.iter().map(|n| n.ssid.as_str()).collect::<Vec<_>>(),
        networks.iter().map(|n| n.ssid.as_str()).collect::<Vec<_>>()
    );
    let long = WifiNetwork {
        ssid: String::from("A Very Long Network Name That Is Truncated 5G"),
        ..networks[1].clone()
    };
    assert!(wifi_network_label(&long).ends_with("..."));
    assert!(wifi_network_label(&long).chars().count() <= 28);
    assert_eq!(
        wifi_network_action(&networks[1]),
        WifiRowAction::ConnectSaved {
            profile: String::from("Office 5G")
        }
    );
}

#[test]
fn request_wifi_sends_refresh_and_reports_a_stopped_worker() {
    use openotch_platform::wifi::{WifiCommand, WifiSnapshot};

    let mut tray = BarTray::default();
    assert!(!tray.request_wifi(), "no worker attached changes nothing");
    assert_eq!(tray.wifi, WifiSnapshot::empty());

    let (tx, rx) = mpsc::channel();
    tray.wifi_tx = Some(tx);
    assert!(!tray.request_wifi());
    assert_eq!(rx.try_recv(), Ok(WifiCommand::Refresh));
    assert!(rx.try_recv().is_err());

    let (tx, rx) = mpsc::channel();
    tray.wifi_tx = Some(tx);
    drop(rx);
    tray.wifi = BarTray::fixture_wifi();
    assert!(tray.request_wifi());
    assert_eq!(
        tray.wifi,
        WifiSnapshot::unavailable("The Wi-Fi worker has stopped")
    );
    assert!(!tray.request_wifi(), "the same stopped state changes once");
}

#[test]
fn bluetooth_labels_cover_connected_on_off_unavailable_battery_and_truncation() {
    use openotch_platform::bluetooth::{
        BluetoothAudioRole, BluetoothAudioStatus, BluetoothDevice, BluetoothSecondLine,
        BluetoothSnapshot, BluetoothTransport,
    };

    use super::model::{
        BLUETOOTH_DEVICE_MAX_CHARS, BLUETOOTH_TILE_MAX_CHARS, BarTray, bluetooth_battery_label,
        bluetooth_device_accessible_label, bluetooth_device_battery_label, bluetooth_device_label,
        bluetooth_device_state_label, truncate_wifi_label,
    };

    let mut tray = BarTray::fixture();
    assert_eq!(tray.bluetooth, BarTray::fixture_bluetooth());
    assert_eq!(tray.bluetooth_tile_label(), "Bluetooth");
    assert_eq!(tray.bluetooth_tile_detail(), "Rockerz 650 Pro");
    assert_eq!(
        tray.bluetooth_tile_accessible_label(),
        "Bluetooth: Rockerz 650 Pro, connected"
    );
    assert!(tray.bluetooth_available());
    let connected = tray.bluetooth_connected_device().expect("connected device");
    assert_eq!(connected.name, "Rockerz 650 Pro");
    assert_eq!(connected.battery_percent, Some(20));

    assert_eq!(bluetooth_battery_label(Some(20)), Some(String::from("20%")));
    assert_eq!(bluetooth_battery_label(None), None);
    assert_eq!(
        bluetooth_battery_label(Some(140)),
        Some(String::from("100%"))
    );

    let devices = BarTray::fixture_bluetooth().devices;
    assert_eq!(bluetooth_device_label(&devices[0]), "Rockerz 650 Pro");
    assert_eq!(bluetooth_device_state_label(&devices[0]), "audio/music");
    assert_eq!(
        bluetooth_device_battery_label(&devices[0]),
        Some(String::from("20%"))
    );
    assert_eq!(
        bluetooth_device_accessible_label(&devices[0]),
        "Rockerz 650 Pro: audio/music, battery 20%"
    );
    assert_eq!(bluetooth_device_label(&devices[1]), "Travel Mouse");
    assert_eq!(bluetooth_device_state_label(&devices[1]), "Paired");
    assert_eq!(
        bluetooth_device_battery_label(&devices[1]),
        None,
        "a missing battery shows no percentage"
    );
    let stale_battery = BluetoothDevice {
        battery_percent: Some(55),
        ..devices[1].clone()
    };
    assert_eq!(
        bluetooth_device_battery_label(&stale_battery),
        None,
        "a disconnected device never paints a stale battery percentage"
    );
    assert_eq!(
        bluetooth_device_accessible_label(&devices[1]),
        "Travel Mouse: Paired",
        "no battery word when Windows reports none"
    );
    let unnamed = BluetoothDevice {
        id: String::from("bt-unknown"),
        address: String::from("AA:BB:CC:DD:EE:03"),
        name: String::from("  "),
        connected: false,
        paired: true,
        transport: BluetoothTransport::LowEnergy,
        audio_role: BluetoothAudioRole::NotAudio,
        audio_status: BluetoothAudioStatus::NotAudio,
        second_line: BluetoothSecondLine::Paired,
        battery_percent: None,
    };
    assert_eq!(bluetooth_device_label(&unnamed), "Unknown device");
    let unpaired = BluetoothDevice {
        paired: false,
        second_line: BluetoothSecondLine::NotPaired,
        ..unnamed.clone()
    };
    assert_eq!(bluetooth_device_state_label(&unpaired), "Not paired");

    tray.bluetooth.devices[0].name = String::from("A Very Long Bluetooth Headset Name Pro");
    assert_eq!(tray.bluetooth_tile_label(), "Bluetooth");
    let label = tray.bluetooth_tile_detail();
    assert_eq!(label.chars().count(), BLUETOOTH_TILE_MAX_CHARS);
    assert!(label.ends_with("..."), "overlong name truncates: {label}");
    assert_eq!(
        tray.bluetooth_tile_accessible_label(),
        format!("Bluetooth: {label}, connected")
    );
    assert_eq!(
        bluetooth_device_label(&tray.bluetooth.devices[0])
            .chars()
            .count(),
        BLUETOOTH_DEVICE_MAX_CHARS
    );
    assert_eq!(
        truncate_wifi_label("12345678901234567", 16),
        "1234567890123..."
    );

    tray.radios.bluetooth = Some(false);
    assert_eq!(tray.bluetooth_tile_label(), "Bluetooth");
    assert_eq!(tray.bluetooth_tile_detail(), "Off");
    assert_eq!(tray.bluetooth_tile_accessible_label(), "Bluetooth: off");
    assert!(
        tray.bluetooth_connected_device().is_none(),
        "radio off hides the stale connected device"
    );

    tray.radios.bluetooth = Some(true);
    tray.bluetooth = BarTray::fixture_bluetooth_empty();
    assert_eq!(tray.bluetooth_tile_label(), "Bluetooth");
    assert_eq!(tray.bluetooth_tile_detail(), "On");
    assert_eq!(tray.bluetooth_tile_accessible_label(), "Bluetooth: on");
    assert_eq!(tray.bluetooth.devices.len(), 0);

    tray.bluetooth = BluetoothSnapshot::empty();
    assert_eq!(tray.bluetooth_tile_label(), "Bluetooth");
    assert_eq!(tray.bluetooth_tile_detail(), "Unavailable");
    assert_eq!(
        tray.bluetooth_tile_accessible_label(),
        "Bluetooth: unavailable"
    );
    assert!(
        tray.bluetooth_available(),
        "radio state keeps the page reachable"
    );

    tray.radios.bluetooth = None;
    tray.bluetooth = BluetoothSnapshot::unavailable("Access denied by Windows");
    assert!(!tray.bluetooth_available());
    assert_eq!(tray.bluetooth_tile_detail(), "Unavailable");
    assert_eq!(
        tray.bluetooth_tile_accessible_label(),
        "Bluetooth: unavailable"
    );
}

#[test]
fn bluetooth_helpers_cover_sort_transport_actions_limitation_and_no_battery_note() {
    use openotch_platform::bluetooth::{
        BluetoothAudioStatus, BluetoothCommand, BluetoothDevice, BluetoothSecondLine,
        BluetoothSnapshot, BluetoothTransport,
    };

    use super::model::{
        BLUETOOTH_NO_BATTERY_NOTE, BarTray, BluetoothRowAction, bluetooth_audio_action_label,
        bluetooth_audio_limitation_reason, bluetooth_battery_note, bluetooth_has_audio_device,
        bluetooth_reports_battery, bluetooth_row_accessible_label, bluetooth_row_action,
        bluetooth_transport_label, sort_bluetooth_devices,
    };

    let snapshot = BarTray::fixture_bluetooth();
    let audio = snapshot.devices[0].clone();
    let mouse = snapshot.devices[1].clone();
    assert_eq!(
        bluetooth_transport_label(BluetoothTransport::Classic),
        "Classic"
    );
    assert_eq!(
        bluetooth_transport_label(BluetoothTransport::LowEnergy),
        "Bluetooth LE"
    );
    assert_eq!(
        bluetooth_transport_label(BluetoothTransport::Dual),
        "Classic + LE"
    );
    assert!(bluetooth_has_audio_device(&snapshot));
    assert!(!bluetooth_has_audio_device(
        &BarTray::fixture_bluetooth_empty()
    ));
    assert!(bluetooth_reports_battery(&snapshot));
    assert_eq!(bluetooth_battery_note(&snapshot), None);
    assert!(!bluetooth_audio_limitation_reason().is_empty());

    // Supported backend: connected audio disconnects, paired audio connects.
    let disconnect = bluetooth_row_action(&audio, true);
    assert_eq!(
        disconnect,
        BluetoothRowAction::DisconnectAudio {
            id: String::from("bt-rockerz-650-pro")
        }
    );
    assert!(disconnect.is_actionable());
    assert_eq!(
        bluetooth_audio_action_label(&disconnect),
        "Disconnect audio"
    );
    assert_eq!(
        disconnect.command(),
        Some(BluetoothCommand::DisconnectAudio {
            id: String::from("bt-rockerz-650-pro")
        })
    );
    assert_eq!(
        bluetooth_row_accessible_label(&audio, true),
        "Rockerz 650 Pro: audio/music, battery 20%, disconnect audio"
    );

    let mut paired_audio = BluetoothDevice {
        connected: false,
        audio_status: BluetoothAudioStatus::Disconnected,
        second_line: BluetoothSecondLine::Paired,
        battery_percent: None,
        ..audio.clone()
    };
    let connect = bluetooth_row_action(&paired_audio, true);
    assert_eq!(
        connect,
        BluetoothRowAction::ConnectAudio {
            id: String::from("bt-rockerz-650-pro")
        }
    );
    assert_eq!(bluetooth_audio_action_label(&connect), "Connect audio");
    assert_eq!(
        connect.command(),
        Some(BluetoothCommand::ConnectAudio {
            id: String::from("bt-rockerz-650-pro")
        })
    );

    // Unsupported backend: audio rows never emit a device command and route to Settings.
    let unsupported = bluetooth_row_action(&audio, false);
    assert_eq!(unsupported, BluetoothRowAction::AudioUnsupported);
    assert!(unsupported.is_actionable());
    assert_eq!(unsupported.command(), None);
    assert_eq!(
        bluetooth_audio_action_label(&unsupported),
        "Bluetooth settings"
    );
    assert_eq!(
        bluetooth_row_accessible_label(&audio, false),
        "Rockerz 650 Pro: audio/music, battery 20%, audio control unavailable, open Bluetooth settings"
    );

    // Pending audio windows show the second-line state and are honest info rows.
    for (line, status) in [
        (
            BluetoothSecondLine::Connecting,
            BluetoothAudioStatus::Connecting,
        ),
        (
            BluetoothSecondLine::Disconnecting,
            BluetoothAudioStatus::Disconnecting,
        ),
    ] {
        paired_audio.second_line = line;
        paired_audio.audio_status = status;
        let pending = bluetooth_row_action(&paired_audio, true);
        assert_eq!(pending, BluetoothRowAction::Info);
        assert!(!pending.is_actionable());
        assert_eq!(pending.command(), None);
        assert_eq!(bluetooth_audio_action_label(&pending), "");
    }

    // Non-audio devices are never actionable, supported or not.
    for supported in [true, false] {
        let info = bluetooth_row_action(&mouse, supported);
        assert_eq!(info, BluetoothRowAction::Info);
        assert!(!info.is_actionable());
        assert_eq!(
            bluetooth_row_accessible_label(&mouse, supported),
            "Travel Mouse: Paired"
        );
    }

    // No connected device reported a percentage: honest battery note.
    let paired_only = BluetoothSnapshot {
        devices: vec![mouse.clone()],
        ..snapshot.clone()
    };
    assert!(!bluetooth_reports_battery(&paired_only));
    assert_eq!(
        bluetooth_battery_note(&paired_only),
        Some(BLUETOOTH_NO_BATTERY_NOTE)
    );
    assert_eq!(BLUETOOTH_NO_BATTERY_NOTE, "No battery reported");
    let silent_connected = BluetoothSnapshot {
        devices: vec![BluetoothDevice {
            battery_percent: None,
            ..audio.clone()
        }],
        ..snapshot.clone()
    };
    assert_eq!(
        bluetooth_battery_note(&silent_connected),
        Some("No battery reported")
    );
    assert_eq!(
        bluetooth_battery_note(&BluetoothSnapshot::unavailable("Access denied")),
        None
    );

    // Connected-first alphabetical sort matches the backend order.
    let mut devices = vec![
        BluetoothDevice {
            id: String::from("bt-zeta"),
            name: String::from("Zeta"),
            connected: false,
            ..mouse.clone()
        },
        BluetoothDevice {
            id: String::from("bt-beta"),
            name: String::from("beta"),
            connected: true,
            second_line: BluetoothSecondLine::Connected,
            ..mouse.clone()
        },
        BluetoothDevice {
            id: String::from("bt-alpha-le"),
            name: String::from("Alpha"),
            connected: false,
            ..mouse.clone()
        },
        BluetoothDevice {
            id: String::from("bt-alpha"),
            name: String::from("Alpha"),
            connected: true,
            second_line: BluetoothSecondLine::Connected,
            ..mouse.clone()
        },
    ];
    sort_bluetooth_devices(&mut devices);
    let order: Vec<_> = devices.iter().map(|device| device.id.as_str()).collect();
    assert_eq!(order, vec!["bt-alpha", "bt-beta", "bt-alpha-le", "bt-zeta"]);

    // First connected device plus "+N" when more than one is connected.
    let mut tray = BarTray::fixture();
    tray.bluetooth.devices.push(BluetoothDevice {
        id: String::from("bt-work-buds"),
        name: String::from("Work Buds"),
        connected: true,
        second_line: BluetoothSecondLine::Connected,
        battery_percent: None,
        ..mouse.clone()
    });
    assert_eq!(tray.bluetooth_tile_label(), "Bluetooth");
    assert_eq!(tray.bluetooth_tile_detail(), "Rockerz 650 Pro +1");
    assert_eq!(
        tray.bluetooth_tile_accessible_label(),
        "Bluetooth: Rockerz 650 Pro +1, connected"
    );
}

#[test]
fn request_bluetooth_sends_refresh_and_reports_a_stopped_worker() {
    use openotch_platform::bluetooth::{BluetoothCommand, BluetoothSnapshot};

    let mut tray = BarTray::default();
    assert!(
        !tray.request_bluetooth(),
        "no worker attached changes nothing"
    );
    assert_eq!(tray.bluetooth, BluetoothSnapshot::empty());

    let (tx, rx) = mpsc::channel();
    tray.bluetooth_tx = Some(tx);
    assert!(!tray.request_bluetooth());
    assert_eq!(rx.try_recv(), Ok(BluetoothCommand::Refresh));
    assert!(rx.try_recv().is_err());

    let (tx, rx) = mpsc::channel();
    tray.bluetooth_tx = Some(tx);
    drop(rx);
    tray.bluetooth = BarTray::fixture_bluetooth();
    assert!(tray.request_bluetooth());
    assert_eq!(
        tray.bluetooth,
        BluetoothSnapshot::unavailable("The Bluetooth worker has stopped")
    );
    assert!(
        !tray.request_bluetooth(),
        "the same stopped state changes once"
    );
}

#[test]
fn first_show_refresh_requests_network_wifi_and_bluetooth_workers() {
    use openotch_platform::bluetooth::BluetoothCommand;
    use openotch_platform::wifi::WifiCommand;

    let mut tray = BarTray::default();
    let (network_tx, network_rx) = mpsc::channel();
    let (wifi_tx, wifi_rx) = mpsc::channel();
    let (bluetooth_tx, bluetooth_rx) = mpsc::channel();
    tray.network_tx = Some(network_tx);
    tray.wifi_tx = Some(wifi_tx);
    tray.bluetooth_tx = Some(bluetooth_tx);
    tray.request_refresh();
    assert_eq!(network_rx.try_recv(), Ok(NetworkCommand::Refresh));
    assert_eq!(wifi_rx.try_recv(), Ok(WifiCommand::Refresh));
    assert_eq!(bluetooth_rx.try_recv(), Ok(BluetoothCommand::Refresh));
    assert!(network_rx.try_recv().is_err());
    assert!(wifi_rx.try_recv().is_err());
    assert!(bluetooth_rx.try_recv().is_err());

    let (tx, rx) = mpsc::channel();
    tray.network_tx = Some(tx);
    let (tx, rx2) = mpsc::channel();
    tray.wifi_tx = Some(tx);
    let (tx, rx3) = mpsc::channel();
    tray.bluetooth_tx = Some(tx);
    drop(rx);
    drop(rx2);
    drop(rx3);
    assert!(tray.request_refresh(), "stopped workers surface honestly");
    assert_eq!(tray.network.ethernet, EthernetState::Unavailable);
    assert_eq!(
        tray.wifi,
        openotch_platform::wifi::WifiSnapshot::unavailable("The Wi-Fi worker has stopped")
    );
    assert_eq!(
        tray.bluetooth,
        openotch_platform::bluetooth::BluetoothSnapshot::unavailable(
            "The Bluetooth worker has stopped"
        )
    );
}

#[test]
fn radio_none_falls_back_to_connected_wifi_and_bluetooth_snapshots() {
    use openotch_platform::bluetooth::BluetoothSnapshot;
    use openotch_platform::radios::RadioSnapshot;
    use openotch_platform::wifi::WifiSnapshot;

    let mut tray = BarTray::fixture();
    tray.radios = RadioSnapshot::empty();
    assert!(tray.wifi_is_on());
    assert!(tray.bluetooth_is_on());
    assert_eq!(tray.wifi_label(), "Wi-Fi on");
    assert_eq!(tray.bluetooth_label(), "Bluetooth on");
    assert_eq!(tray.wifi_tile_detail(), "HomeNet");
    assert_eq!(tray.bluetooth_tile_detail(), "Rockerz 650 Pro");
    assert_eq!(tray.wifi_radio_state(), Some(true));
    assert_eq!(tray.bluetooth_radio_state(), Some(true));
    assert!(tray.wifi_available());
    assert!(tray.bluetooth_available());

    tray.radios.wifi = Some(false);
    tray.radios.bluetooth = Some(false);
    assert!(!tray.wifi_is_on());
    assert!(!tray.bluetooth_is_on());
    assert_eq!(tray.wifi_label(), "Wi-Fi off");
    assert_eq!(tray.bluetooth_label(), "Bluetooth off");
    assert_eq!(tray.wifi_radio_state(), Some(false));
    assert_eq!(tray.bluetooth_radio_state(), Some(false));

    tray.radios = RadioSnapshot::empty();
    tray.wifi = WifiSnapshot::unavailable("Access denied by Windows");
    tray.bluetooth = BluetoothSnapshot::unavailable("Access denied by Windows");
    assert!(!tray.wifi_is_on());
    assert!(!tray.bluetooth_is_on());
    assert_eq!(tray.wifi_label(), "Wi-Fi unavailable");
    assert_eq!(tray.bluetooth_label(), "Bluetooth unavailable");
    assert_eq!(tray.wifi_tile_detail(), "Unavailable");
    assert_eq!(tray.bluetooth_tile_detail(), "Unavailable");
    assert_eq!(tray.wifi_radio_state(), None);
    assert_eq!(tray.bluetooth_radio_state(), None);
    assert!(!tray.wifi_available());
    assert!(!tray.bluetooth_available());

    let mut available_only = BarTray {
        wifi: BarTray::fixture_wifi(),
        bluetooth: BarTray::fixture_bluetooth_empty(),
        ..BarTray::default()
    };
    available_only.wifi.connected = None;
    assert_eq!(available_only.wifi_tile_detail(), "On");
    assert_eq!(available_only.wifi_label(), "Wi-Fi on");
    assert_eq!(available_only.bluetooth_tile_detail(), "On");
    assert_eq!(available_only.bluetooth_label(), "Bluetooth on");
}
