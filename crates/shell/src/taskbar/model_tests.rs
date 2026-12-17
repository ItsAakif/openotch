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
