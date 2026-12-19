//! Fake-backend tests for the Bluetooth worker, merge/sort/battery model.
//!
//! No test initialises WinRT, queries a Bluetooth radio or device, opens a
//! SetupAPI device information set or issues a Bluetooth audio ioctl.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use windows::core::GUID;

use super::model::{
    MAX_DEVICE_READ, RawDevice, audio_role_from_class, build_snapshot, compose_class_of_device,
    instance_id_matches_address, normalize_address, sanitize_reason, sanitize_text,
};
use super::real::{BATTERY_PROPERTY_KEY, parse_battery_property};
use super::worker::{BluetoothBackend, Clock, NotifySink, WorkerEvent, run_worker};
use super::{
    BluetoothActionError, BluetoothAudioRole, BluetoothAudioStatus, BluetoothCommand,
    BluetoothDevice, BluetoothError, BluetoothSecondLine, BluetoothSnapshot, BluetoothTransport,
    MAX_BLUETOOTH_DEVICES,
};

fn raw(id: &str, address: &str, name: &str) -> RawDevice {
    RawDevice {
        id: String::from(id),
        address: String::from(address),
        name: String::from(name),
        connected: false,
        paired: true,
        transport: BluetoothTransport::Classic,
        audio_role: BluetoothAudioRole::NotAudio,
        audio_connected: false,
        battery_percent: None,
    }
}

fn device<'a>(snapshot: &'a BluetoothSnapshot, id: &str) -> &'a BluetoothDevice {
    snapshot
        .devices
        .iter()
        .find(|device| device.id == id)
        .expect("device present")
}

#[test]
fn sanitize_strips_controls_trims_and_bounds_values() {
    assert_eq!(sanitize_text("  Rockerz\u{0007} 650\n ", 64), "Rockerz 650");
    assert_eq!(sanitize_text("   ", 64), "");
    let long = format!("{}\u{0001}", "a".repeat(80));
    assert_eq!(sanitize_text(&long, 64).chars().count(), 64);
    assert_eq!(sanitize_text("Travel Mouse", 6), "Travel");
    assert_eq!(
        sanitize_reason("  Access\tdenied\u{0002}  "),
        "Accessdenied"
    );
    let long_reason = "x".repeat(400);
    assert_eq!(sanitize_reason(&long_reason).chars().count(), 160);
}

#[test]
fn classic_and_le_merge_by_normalized_address_into_one_dual_row() {
    let rows = vec![
        RawDevice {
            connected: true,
            battery_percent: Some(20),
            ..raw(
                "Bluetooth#classic",
                "aa:bb:cc:dd:ee:ff",
                "Rockerz\u{0007} 650",
            )
        },
        RawDevice {
            transport: BluetoothTransport::LowEnergy,
            audio_role: BluetoothAudioRole::Music,
            ..raw("BluetoothLE#device", "AA-BB-CC-DD-EE-FF", "Rockerz 650 Pro")
        },
    ];
    let snapshot = build_snapshot(&rows, None, true);
    assert!(snapshot.available);
    assert_eq!(snapshot.devices.len(), 1, "classic and LE merge by address");
    let merged = &snapshot.devices[0];
    assert_eq!(merged.id, "AA:BB:CC:DD:EE:FF");
    assert_eq!(merged.address, "AA:BB:CC:DD:EE:FF");
    assert_eq!(
        merged.name, "Rockerz 650 Pro",
        "the longer sanitized name wins"
    );
    assert!(merged.connected);
    assert!(merged.paired);
    assert_eq!(merged.transport, BluetoothTransport::Dual);
    assert_eq!(merged.audio_role, BluetoothAudioRole::Music);
    assert_eq!(
        merged.audio_status,
        BluetoothAudioStatus::Disconnected,
        "the LE row was not connected, so no audio link is claimed"
    );
}

#[test]
fn connected_first_then_alpha_sort_caps_dedupes_and_sanitizes() {
    let mut rows = vec![
        raw("addr-z", "11:11:11:11:11:01", "Zeta Mouse"),
        raw("addr-b", "11:11:11:11:11:02", "beta Speaker"),
        RawDevice {
            connected: true,
            battery_percent: Some(150),
            ..raw("addr-c", "11:11:11:11:11:03", "Charlie Headset")
        },
        RawDevice {
            connected: true,
            battery_percent: Some(40),
            ..raw("addr-a", "11:11:11:11:11:04", "alpha Audio")
        },
        RawDevice {
            connected: true,
            ..raw("addr-a", "11:11:11:11:11:04", "  ")
        },
        raw("   ", "   ", "Blank Identity"),
        RawDevice {
            connected: false,
            battery_percent: Some(80),
            ..raw("addr-d", "11:11:11:11:11:05", "A Delta Paired")
        },
    ];
    for index in 0..70 {
        rows.push(raw(
            &format!("extra-{index:02}"),
            &format!("22:22:22:22:22:{index:02X}"),
            &format!("Device {index:02}"),
        ));
    }
    assert!(rows.len() > MAX_DEVICE_READ);
    let snapshot = build_snapshot(&rows, None, false);
    assert_eq!(snapshot.devices.len(), MAX_BLUETOOTH_DEVICES);
    assert!(!snapshot.audio_control_supported);
    let names: Vec<&str> = snapshot.devices.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(
        &names[..4],
        &[
            "alpha Audio",
            "Charlie Headset",
            "A Delta Paired",
            "beta Speaker"
        ],
        "connected first then alpha, lowercased name ordering"
    );
    let alpha = device(&snapshot, "11:11:11:11:11:04");
    assert_eq!(alpha.name, "alpha Audio", "non-empty name survives merge");
    assert_eq!(
        alpha.battery_percent,
        Some(40),
        "first reported connected battery is kept across duplicates"
    );
    let charlie = device(&snapshot, "11:11:11:11:11:03");
    assert_eq!(charlie.battery_percent, Some(100), "out-of-range clamps");
    let delta = device(&snapshot, "11:11:11:11:11:05");
    assert_eq!(
        delta.battery_percent, None,
        "battery is never kept for a disconnected device"
    );
    let unnamed_snapshot = build_snapshot(&[raw("addr-u", "", " \u{0002} ")], None, false);
    let unnamed = device(&unnamed_snapshot, "addr-u");
    assert_eq!(unnamed.name, "Unknown device");
    assert_eq!(
        unnamed.id, "addr-u",
        "id is the fallback when address is blank"
    );
    assert!(
        snapshot
            .devices
            .iter()
            .all(|device| !device.id.trim().is_empty()),
        "blank identities are dropped"
    );
    let unique: std::collections::BTreeSet<&str> = snapshot
        .devices
        .iter()
        .map(|device| device.id.as_str())
        .collect();
    assert_eq!(unique.len(), snapshot.devices.len(), "merged by stable id");
}

#[test]
fn audio_status_second_line_and_battery_are_honest() {
    let rows = vec![
        RawDevice {
            connected: true,
            audio_role: BluetoothAudioRole::Music,
            audio_connected: true,
            battery_percent: Some(85),
            ..raw("music", "33:33:33:33:33:01", "Music Headphones")
        },
        RawDevice {
            connected: true,
            audio_role: BluetoothAudioRole::Voice,
            audio_connected: true,
            ..raw("voice", "33:33:33:33:33:02", "Voice Headset")
        },
        RawDevice {
            connected: true,
            audio_role: BluetoothAudioRole::Music,
            audio_connected: false,
            ..raw("music-off", "33:33:33:33:33:03", "Music Not Linked")
        },
        RawDevice {
            connected: false,
            audio_role: BluetoothAudioRole::Music,
            audio_connected: true,
            battery_percent: Some(70),
            ..raw("paired-audio", "33:33:33:33:33:04", "Paired Speaker")
        },
        RawDevice {
            connected: true,
            battery_percent: None,
            ..raw("mouse", "33:33:33:33:33:05", "Travel Mouse")
        },
        RawDevice {
            connected: false,
            paired: false,
            ..raw("unpaired", "33:33:33:33:33:06", "Unpaired Thing")
        },
    ];
    let snapshot = build_snapshot(&rows, None, true);
    let music = device(&snapshot, "33:33:33:33:33:01");
    assert_eq!(music.audio_role, BluetoothAudioRole::Music);
    assert_eq!(music.audio_status, BluetoothAudioStatus::Connected);
    assert_eq!(
        music.second_line,
        BluetoothSecondLine::ConnectedAudio(String::from("audio/music"))
    );
    assert_eq!(music.battery_percent, Some(85));

    let voice = device(&snapshot, "33:33:33:33:33:02");
    assert_eq!(voice.audio_status, BluetoothAudioStatus::Connected);
    assert_eq!(
        voice.second_line,
        BluetoothSecondLine::ConnectedAudio(String::from("audio/voice"))
    );

    let music_off = device(&snapshot, "33:33:33:33:33:03");
    assert_eq!(music_off.audio_status, BluetoothAudioStatus::Disconnected);
    assert_eq!(music_off.second_line, BluetoothSecondLine::Connected);
    assert_eq!(music_off.battery_percent, None);

    let paired_audio = device(&snapshot, "33:33:33:33:33:04");
    assert_eq!(
        paired_audio.audio_status,
        BluetoothAudioStatus::Disconnected
    );
    assert_eq!(paired_audio.second_line, BluetoothSecondLine::Paired);
    assert_eq!(paired_audio.battery_percent, None);

    let mouse = device(&snapshot, "33:33:33:33:33:05");
    assert_eq!(mouse.audio_role, BluetoothAudioRole::NotAudio);
    assert_eq!(mouse.audio_status, BluetoothAudioStatus::NotAudio);
    assert_eq!(mouse.second_line, BluetoothSecondLine::Connected);
    assert_eq!(mouse.battery_percent, None);

    let unpaired = device(&snapshot, "33:33:33:33:33:06");
    assert_eq!(unpaired.second_line, BluetoothSecondLine::NotPaired);
}

#[test]
fn address_class_and_battery_parsers_are_bounded() {
    assert_eq!(
        normalize_address("aa:bb:cc:dd:ee:ff"),
        Some(String::from("AA:BB:CC:DD:EE:FF"))
    );
    assert_eq!(
        normalize_address(" AA-BB-CC-DD-EE-FF "),
        Some(String::from("AA:BB:CC:DD:EE:FF"))
    );
    assert_eq!(
        normalize_address("AABBCCDDEEFF"),
        Some(String::from("AA:BB:CC:DD:EE:FF"))
    );
    assert_eq!(normalize_address("not-an-address"), None);
    assert_eq!(normalize_address("AA:BB:CC:DD:EE"), None);

    let instance = r"BTHENUM\{0000110b-0000-1000-8000-00805f9b34fb}_LOCALMFG&000a\7&2f3c&0&001A7DDA7113_C00000000";
    assert!(instance_id_matches_address(instance, "00:1A:7D:DA:71:13"));
    assert!(!instance_id_matches_address(instance, "AA:BB:CC:DD:EE:FF"));
    assert!(!instance_id_matches_address(instance, "bogus"));

    assert_eq!(parse_battery_property(3, &[85]), Some(85));
    assert_eq!(parse_battery_property(3, &[150]), Some(100));
    assert_eq!(parse_battery_property(7, &55u32.to_le_bytes()), Some(55));
    assert_eq!(parse_battery_property(7, &150u32.to_le_bytes()), Some(100));
    assert_eq!(parse_battery_property(18, b"85"), None);
    assert_eq!(parse_battery_property(3, &[]), None);
    assert_eq!(parse_battery_property(7, &[1, 2]), None);
}

#[test]
fn class_of_device_service_bits_and_aep_composition_match_bluetooth_assigned_numbers() {
    assert_eq!(audio_role_from_class(None), BluetoothAudioRole::NotAudio);
    assert_eq!(
        audio_role_from_class(Some(0x0010_0000)),
        BluetoothAudioRole::NotAudio,
        "object transfer service bit 20 is not telephony"
    );
    assert_eq!(
        audio_role_from_class(Some(0x0000_0400)),
        BluetoothAudioRole::Music,
        "major Audio/Video device class is audio"
    );
    assert_eq!(
        audio_role_from_class(Some(0x0004_0000)),
        BluetoothAudioRole::Music,
        "rendering service bit 18 is audio"
    );
    assert_eq!(
        audio_role_from_class(Some(0x0020_0000)),
        BluetoothAudioRole::Music,
        "audio service bit 21 is audio"
    );
    assert_eq!(
        audio_role_from_class(Some(0x0040_0000)),
        BluetoothAudioRole::Voice,
        "telephony service bit 22 is voice"
    );
    assert_eq!(
        compose_class_of_device(None, None, false, false, false),
        None
    );
    assert_eq!(
        compose_class_of_device(Some(4), Some(1), false, false, false),
        Some(0x0000_0404)
    );
    assert_eq!(
        compose_class_of_device(Some(0), Some(0), true, false, false),
        Some(0x0020_0000)
    );
    assert_eq!(
        compose_class_of_device(Some(0), Some(0), false, true, false),
        Some(0x0004_0000)
    );
    assert_eq!(
        compose_class_of_device(Some(0), Some(0), false, false, true),
        Some(0x0040_0000)
    );
    assert_eq!(
        audio_role_from_class(compose_class_of_device(
            Some(2),
            Some(0),
            false,
            false,
            true
        )),
        BluetoothAudioRole::Voice
    );
}

#[test]
fn battery_property_key_is_the_windows_bluetooth_battery_key() {
    assert_eq!(BATTERY_PROPERTY_KEY.pid, 2);
    assert_eq!(
        BATTERY_PROPERTY_KEY.fmtid,
        GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5)
    );
}

#[test]
fn snapshot_constructors_are_honest() {
    let empty = BluetoothSnapshot::empty();
    assert!(!empty.available);
    assert!(empty.devices.is_empty());
    assert!(empty.reason.is_none());
    assert!(!empty.audio_control_supported);
    let off = BluetoothSnapshot::unavailable("Access denied by Windows");
    assert!(!off.available);
    assert!(off.devices.is_empty());
    assert_eq!(off.reason.as_deref(), Some("Access denied by Windows"));
    assert!(!off.audio_control_supported);
    let long = BluetoothSnapshot::unavailable(format!("bad\u{0007}{}", "x".repeat(300)));
    assert!(long.reason.expect("reason kept").chars().count() <= 160);
}

fn reads(rows: &[RawDevice], count: usize) -> VecDeque<Result<Vec<RawDevice>, String>> {
    (0..count).map(|_| Ok(rows.to_vec())).collect()
}

type Log = Arc<Mutex<Vec<String>>>;

struct FakeBackend {
    reads: VecDeque<Result<Vec<RawDevice>, String>>,
    connect_results: VecDeque<Result<(), BluetoothActionError>>,
    disconnect_results: VecDeque<Result<(), BluetoothActionError>>,
    watch_failure: Option<String>,
    audio_supported: bool,
    log: Log,
    queued_on_read: Option<Sender<WorkerEvent>>,
}

impl FakeBackend {
    fn new(reads: VecDeque<Result<Vec<RawDevice>, String>>) -> (Self, Log) {
        let log: Log = Arc::new(Mutex::new(Vec::new()));
        (
            Self {
                reads,
                connect_results: VecDeque::new(),
                disconnect_results: VecDeque::new(),
                watch_failure: None,
                audio_supported: true,
                log: Arc::clone(&log),
                queued_on_read: None,
            },
            log,
        )
    }

    fn record(&self, entry: String) {
        if let Ok(mut entries) = self.log.lock() {
            entries.push(entry);
        }
    }

    fn log_entries(log: &Log) -> Vec<String> {
        log.lock()
            .map(|entries| entries.clone())
            .unwrap_or_default()
    }
}

impl BluetoothBackend for FakeBackend {
    fn read(&mut self) -> Result<Vec<RawDevice>, String> {
        self.record(String::from("read"));
        if let Some(sender) = self.queued_on_read.take() {
            // Simulate a newer command arriving while this read is in flight.
            let _ = sender.send(WorkerEvent::Command(BluetoothCommand::Refresh));
        }
        self.reads
            .pop_front()
            .unwrap_or_else(|| Err(String::from("no fake read queued")))
    }

    fn connect_audio(&mut self, id: &str) -> Result<(), BluetoothActionError> {
        self.record(format!("connect:{id}"));
        self.connect_results.pop_front().unwrap_or_else(|| {
            Err(BluetoothActionError::Failed(String::from(
                "no fake connect",
            )))
        })
    }

    fn disconnect_audio(&mut self, id: &str) -> Result<(), BluetoothActionError> {
        self.record(format!("disconnect:{id}"));
        self.disconnect_results.pop_front().unwrap_or_else(|| {
            Err(BluetoothActionError::Failed(String::from(
                "no fake disconnect",
            )))
        })
    }

    fn set_watching(&mut self, active: bool, _sink: NotifySink) -> Result<(), String> {
        self.record(format!("watch:{active}"));
        if active && let Some(reason) = &self.watch_failure {
            return Err(reason.clone());
        }
        Ok(())
    }

    fn audio_control_supported(&self) -> bool {
        self.audio_supported
    }
}

struct FakeClock(Arc<AtomicU64>);

impl Clock for FakeClock {
    fn now_ms(&mut self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

type Worker = (
    Sender<BluetoothCommand>,
    Receiver<BluetoothSnapshot>,
    JoinHandle<()>,
);

fn spawn_fake_worker(backend: FakeBackend, clock_ms: u64) -> (Worker, Arc<AtomicU64>, Log) {
    let log = Arc::clone(&backend.log);
    let clock = Arc::new(AtomicU64::new(clock_ms));
    let worker_clock = FakeClock(Arc::clone(&clock));
    let (command_tx, command_rx) = mpsc::channel();
    let (event_tx, event_rx) = mpsc::channel();
    let (snapshot_tx, snapshot_rx) = mpsc::channel();
    let worker_wake = event_tx.clone();
    let handle = std::thread::spawn(move || {
        run_worker(event_rx, worker_wake, snapshot_tx, backend, worker_clock);
    });
    let bridge_wake = event_tx;
    let _bridge = std::thread::Builder::new()
        .name(String::from("openotch-test-bluetooth-cmd"))
        .spawn(move || {
            while let Ok(command) = command_rx.recv() {
                if bridge_wake.send(WorkerEvent::Command(command)).is_err() {
                    break;
                }
            }
            let _ = bridge_wake.send(WorkerEvent::Closed);
        })
        .expect("spawn bridge");
    ((command_tx, snapshot_rx, handle), clock, log)
}

fn recv(rx: &Receiver<BluetoothSnapshot>) -> BluetoothSnapshot {
    rx.recv_timeout(Duration::from_secs(2)).expect("snapshot")
}

#[test]
fn worker_refresh_reports_available_unavailable_and_drops_stale_answer() {
    let rows = vec![
        RawDevice {
            connected: true,
            battery_percent: Some(20),
            ..raw("addr-1", "44:44:44:44:44:01", "Rockerz 650 Pro")
        },
        raw("addr-2", "44:44:44:44:44:02", "Travel Mouse"),
    ];
    let expected = build_snapshot(&rows, None, true);
    let mut reads_queue: VecDeque<Result<Vec<RawDevice>, String>> = VecDeque::new();
    reads_queue.push_back(Ok(rows.clone()));
    reads_queue.push_back(Err(String::from("Access denied by Windows")));
    let (mut backend, _log) = FakeBackend::new(reads_queue);
    backend.audio_supported = true;
    let (tx, rx, handle) = {
        let (worker, _clock, _log) = spawn_fake_worker(backend, 0);
        worker
    };
    tx.send(BluetoothCommand::Refresh).expect("queue refresh");
    assert_eq!(recv(&rx), expected);
    tx.send(BluetoothCommand::Refresh).expect("queue refresh");
    let unavailable = recv(&rx);
    assert!(!unavailable.available);
    assert!(unavailable.devices.is_empty());
    assert_eq!(
        unavailable.reason.as_deref(),
        Some("Access denied by Windows")
    );
    drop(tx);
    handle.join().expect("worker stops on channel close");

    // Stale generation: the first read queues a newer Refresh directly on the
    // event channel, so its superseded answer never reaches the shell.
    let (event_tx, event_rx) = mpsc::channel();
    let (snapshot_tx, snapshot_rx) = mpsc::channel();
    let (mut backend, _log) = FakeBackend::new(reads(rows.as_slice(), 2));
    backend.queued_on_read = Some(event_tx.clone());
    let clock = FakeClock(Arc::new(AtomicU64::new(0)));
    let worker_wake = event_tx.clone();
    let handle = std::thread::spawn(move || {
        run_worker(event_rx, worker_wake, snapshot_tx, backend, clock);
    });
    event_tx
        .send(WorkerEvent::Command(BluetoothCommand::Refresh))
        .expect("queue refresh");
    let answered = recv(&snapshot_rx);
    assert_eq!(answered, expected);
    assert!(
        snapshot_rx.try_recv().is_err(),
        "the superseded generation never reaches the shell"
    );
    event_tx.send(WorkerEvent::Closed).expect("close worker");
    handle.join().expect("worker stops on channel close");
}

#[test]
fn worker_maps_backend_failure_to_an_honest_unavailable_snapshot() {
    let (backend, _log) = FakeBackend::new(VecDeque::from([Err(String::from(
        "The Windows Bluetooth service is not running",
    ))]));
    let ((tx, rx, handle), _clock, _log) = spawn_fake_worker(backend, 0);
    tx.send(BluetoothCommand::Refresh).expect("queue refresh");
    let unavailable = recv(&rx);
    assert!(!unavailable.available);
    assert!(unavailable.devices.is_empty());
    assert_eq!(
        unavailable.reason.as_deref(),
        Some("The Windows Bluetooth service is not running")
    );
    drop(tx);
    handle.join().expect("worker stops on channel close");
}

#[test]
fn worker_audio_connect_success_shows_connecting_then_expires_after_eight_seconds() {
    let id = "55:55:55:55:55:01";
    let rows = vec![RawDevice {
        connected: true,
        audio_role: BluetoothAudioRole::Music,
        audio_connected: false,
        ..raw("classic-id", id, "Music Headphones")
    }];
    let (mut backend, log_handle) = FakeBackend::new(reads(&rows, 6));
    backend.connect_results.push_back(Ok(()));
    backend.audio_supported = true;
    let ((tx, rx, handle), clock, _log) = spawn_fake_worker(backend, 1_000);
    tx.send(BluetoothCommand::Refresh).expect("refresh");
    let initial = recv(&rx);
    assert_eq!(initial.devices.len(), 1);
    assert_eq!(
        initial.devices[0].second_line,
        BluetoothSecondLine::Connected
    );
    assert!(initial.audio_control_supported);

    tx.send(BluetoothCommand::ConnectAudio {
        id: String::from(id),
    })
    .expect("connect audio");
    let pending = recv(&rx);
    let entry = &pending.devices[0];
    assert_eq!(entry.id, id);
    assert_eq!(entry.audio_status, BluetoothAudioStatus::Connecting);
    assert_eq!(entry.second_line, BluetoothSecondLine::Connecting);
    assert!(pending.reason.is_none());
    assert!(
        FakeBackend::log_entries(&log_handle).contains(&format!("connect:{id}")),
        "audio action ran on the worker backend"
    );

    // Still unconfirmed inside the window: remains Connecting...
    clock.store(8_999, Ordering::SeqCst);
    tx.send(BluetoothCommand::Refresh).expect("refresh");
    let still_pending = recv(&rx);
    assert_eq!(
        still_pending.devices[0].second_line,
        BluetoothSecondLine::Connecting
    );

    // At the eight-second deadline the optimistic line expires honestly.
    clock.store(9_000, Ordering::SeqCst);
    tx.send(BluetoothCommand::Refresh).expect("refresh");
    let expired = recv(&rx);
    assert_eq!(
        expired.devices[0].second_line,
        BluetoothSecondLine::Connected
    );
    assert_eq!(
        expired.devices[0].audio_status,
        BluetoothAudioStatus::Disconnected
    );
    assert!(expired.reason.is_none());

    drop(tx);
    handle.join().expect("worker stops on channel close");
}

#[test]
fn worker_audio_disconnect_success_confirms_and_clears_pending_line() {
    let id = "55:55:55:55:55:02";
    let connected_rows = vec![RawDevice {
        connected: true,
        audio_role: BluetoothAudioRole::Voice,
        audio_connected: true,
        ..raw("classic-id", id, "Voice Headset")
    }];
    let disconnected_rows = vec![RawDevice {
        connected: true,
        audio_role: BluetoothAudioRole::Voice,
        audio_connected: false,
        ..raw("classic-id", id, "Voice Headset")
    }];
    let mut queue: VecDeque<Result<Vec<RawDevice>, String>> = VecDeque::new();
    queue.push_back(Ok(connected_rows.clone()));
    queue.push_back(Ok(connected_rows));
    queue.push_back(Ok(disconnected_rows));
    let (mut backend, log_handle) = FakeBackend::new(queue);
    backend.disconnect_results.push_back(Ok(()));
    let ((tx, rx, handle), _clock, _log) = spawn_fake_worker(backend, 0);
    tx.send(BluetoothCommand::Refresh).expect("refresh");
    let initial = recv(&rx);
    assert_eq!(
        initial.devices[0].second_line,
        BluetoothSecondLine::ConnectedAudio(String::from("audio/voice"))
    );
    tx.send(BluetoothCommand::DisconnectAudio {
        id: String::from(id),
    })
    .expect("disconnect audio");
    let confirmed = recv(&rx);
    assert_eq!(
        confirmed.devices[0].audio_status,
        BluetoothAudioStatus::Disconnected
    );
    assert_eq!(
        confirmed.devices[0].second_line,
        BluetoothSecondLine::Connected,
        "a confirmed disconnect clears the pending line"
    );
    assert!(
        FakeBackend::log_entries(&log_handle).contains(&format!("disconnect:{id}")),
        "disconnect ran on the worker backend"
    );
    drop(tx);
    handle.join().expect("worker stops on channel close");
}

#[test]
fn worker_audio_failures_and_unsupported_keep_the_list_and_never_flip_state() {
    let id = "55:55:55:55:55:03";
    let rows = vec![RawDevice {
        connected: true,
        audio_role: BluetoothAudioRole::Music,
        audio_connected: true,
        ..raw("classic-id", id, "Music Headphones")
    }];
    // Refresh + validation and post-action reads for four audio commands.
    let (mut backend, _log_handle) = FakeBackend::new(reads(&rows, 12));
    backend
        .connect_results
        .push_back(Err(BluetoothActionError::Failed(String::from(
            "Access denied by Windows",
        ))));
    backend
        .connect_results
        .push_back(Err(BluetoothActionError::Unsupported(String::from(
            "Audio reconnect is not supported on this build; open Bluetooth settings",
        ))));
    backend
        .disconnect_results
        .push_back(Err(BluetoothActionError::Failed(String::from(
            "The device is in use",
        ))));
    backend
        .disconnect_results
        .push_back(Err(BluetoothActionError::Unsupported(String::from(
            "Audio disconnect is not supported on this build; open Bluetooth settings",
        ))));
    backend.audio_supported = true;
    let ((tx, rx, handle), _clock, _log) = spawn_fake_worker(backend, 0);
    tx.send(BluetoothCommand::Refresh).expect("refresh");
    let initial = recv(&rx);
    assert_eq!(
        initial.devices[0].audio_status,
        BluetoothAudioStatus::Connected
    );
    assert!(initial.audio_control_supported);

    // Connect failure: keep the list and row state, set the reason.
    tx.send(BluetoothCommand::ConnectAudio {
        id: String::from(id),
    })
    .expect("connect audio");
    let failed = recv(&rx);
    assert_eq!(failed.devices.len(), 1);
    assert_eq!(
        failed.devices[0].audio_status,
        BluetoothAudioStatus::Connected,
        "a failed action never flips audio state"
    );
    assert_eq!(failed.reason.as_deref(), Some("Access denied by Windows"));
    assert!(failed.audio_control_supported);

    // Connect unsupported: typed Unsupported clears the capability claim.
    tx.send(BluetoothCommand::ConnectAudio {
        id: String::from(id),
    })
    .expect("connect audio");
    let unsupported = recv(&rx);
    assert_eq!(unsupported.devices.len(), 1);
    assert_eq!(
        unsupported.devices[0].audio_status,
        BluetoothAudioStatus::Connected
    );
    assert!(!unsupported.audio_control_supported);
    assert!(
        unsupported
            .reason
            .as_deref()
            .is_some_and(|reason| reason.contains("not supported")),
        "unsupported reason drives honest limitation copy"
    );

    // Disconnect failure: keep the list and row state, set the reason.
    tx.send(BluetoothCommand::DisconnectAudio {
        id: String::from(id),
    })
    .expect("disconnect audio");
    let disconnect_failed = recv(&rx);
    assert_eq!(disconnect_failed.devices.len(), 1);
    assert_eq!(
        disconnect_failed.devices[0].audio_status,
        BluetoothAudioStatus::Connected
    );
    assert_eq!(
        disconnect_failed.reason.as_deref(),
        Some("The device is in use")
    );

    // Disconnect unsupported: typed Unsupported, capability false, no flip.
    tx.send(BluetoothCommand::DisconnectAudio {
        id: String::from(id),
    })
    .expect("disconnect audio");
    let disconnect_unsupported = recv(&rx);
    assert_eq!(disconnect_unsupported.devices.len(), 1);
    assert_eq!(
        disconnect_unsupported.devices[0].audio_status,
        BluetoothAudioStatus::Connected
    );
    assert!(!disconnect_unsupported.audio_control_supported);
    assert!(
        disconnect_unsupported
            .reason
            .as_deref()
            .is_some_and(|reason| reason.contains("not supported"))
    );

    drop(tx);
    handle.join().expect("worker stops on channel close");
}

#[test]
fn worker_audio_action_refuses_unknown_or_non_audio_devices_without_calling_backend() {
    let mouse_id = "66:66:66:66:66:01";
    let rows = vec![raw("addr-1", mouse_id, "Travel Mouse")];
    let (backend, log_handle) = FakeBackend::new(reads(&rows, 8));
    let ((tx, rx, handle), _clock, _log) = spawn_fake_worker(backend, 0);
    tx.send(BluetoothCommand::ConnectAudio {
        id: String::from("   "),
    })
    .expect("connect audio");
    let blank = recv(&rx);
    assert_eq!(
        blank.reason.as_deref(),
        Some("Unknown Bluetooth device"),
        "blank id is refused"
    );
    tx.send(BluetoothCommand::ConnectAudio {
        id: String::from("missing"),
    })
    .expect("connect audio");
    let missing = recv(&rx);
    assert_eq!(
        missing.reason.as_deref(),
        Some("That Bluetooth device is no longer available")
    );
    tx.send(BluetoothCommand::ConnectAudio {
        id: String::from(mouse_id),
    })
    .expect("connect audio");
    let non_audio = recv(&rx);
    assert_eq!(
        non_audio.reason.as_deref(),
        Some("That Bluetooth device has no audio link")
    );
    assert!(
        FakeBackend::log_entries(&log_handle)
            .iter()
            .all(|entry| !entry.starts_with("connect:") && !entry.starts_with("disconnect:")),
        "refused actions never call the OS backend"
    );
    drop(tx);
    handle.join().expect("worker stops on channel close");
}

#[test]
fn worker_watcher_starts_once_while_open_and_stops_on_close() {
    let rows = vec![raw("addr-1", "77:77:77:77:77:01", "Travel Mouse")];
    let (backend, log_handle) = FakeBackend::new(reads(&rows, 2));
    let ((tx, rx, handle), _clock, _log) = spawn_fake_worker(backend, 0);
    tx.send(BluetoothCommand::SetWatching { active: true })
        .expect("watch on");
    tx.send(BluetoothCommand::SetWatching { active: true })
        .expect("duplicate watch on");
    tx.send(BluetoothCommand::Refresh).expect("refresh");
    let snapshot = recv(&rx);
    assert!(snapshot.available);
    {
        let log = log_handle.lock().expect("log");
        assert_eq!(
            log.iter()
                .filter(|entry| entry.as_str() == "watch:true")
                .count(),
            1,
            "duplicate SetWatching(true) registers one watcher: {log:?}"
        );
        let watch_index = log
            .iter()
            .position(|entry| entry == "watch:true")
            .expect("watch");
        let read_index = log.iter().position(|entry| entry == "read").expect("read");
        assert!(
            watch_index < read_index,
            "watcher registered before refresh"
        );
    }
    tx.send(BluetoothCommand::SetWatching { active: false })
        .expect("watch off");
    drop(tx);
    handle.join().expect("worker stops on channel close");
    let log = log_handle.lock().expect("log");
    assert_eq!(
        log.iter()
            .filter(|entry| entry.as_str() == "watch:false")
            .count(),
        1,
        "watcher unregisters once: {log:?}"
    );

    // Watcher start failure reports an honest notice instead of claiming live.
    let (mut backend, _log) = FakeBackend::new(reads(&rows, 1));
    backend.audio_supported = false;
    backend.watch_failure = Some(String::from("Access denied by Windows"));
    let ((tx, rx, handle), _clock, _log) = spawn_fake_worker(backend, 0);
    tx.send(BluetoothCommand::SetWatching { active: true })
        .expect("watch on");
    let notice = recv(&rx);
    assert!(
        notice
            .reason
            .as_deref()
            .is_some_and(|reason| reason.contains("Live Bluetooth updates are unavailable")),
        "watcher failure is reported honestly"
    );
    drop(tx);
    handle.join().expect("worker stops on channel close");
}

#[test]
fn error_display_names_the_failure() {
    assert!(BluetoothError::Spawn.to_string().contains("thread"));
    assert!(
        BluetoothError::Runtime(String::from("access denied"))
            .to_string()
            .contains("access denied")
    );
    assert!(
        BluetoothActionError::Unsupported(String::from("no ioctl"))
            .to_string()
            .contains("unsupported")
    );
    assert!(
        BluetoothActionError::Failed(String::from("access denied"))
            .to_string()
            .contains("access denied")
    );
}
