//! Paired and connected Bluetooth device summary worker.
//!
//! One worker thread (`openotch-bluetooth`) initialises WinRT in the
//! multithreaded apartment, blocks on the command channel and answers each
//! command with one snapshot. Production enumerates paired Bluetooth devices
//! through `BluetoothDevice.GetDeviceSelectorFromPairingState` and
//! `DeviceInformation.FindAllAsyncAqsFilter` on that worker only; tests use
//! the fake backend seam and never touch a real Bluetooth radio or device.
//!
//! Lists are bounded (at most 32 rows), deduplicated by device id, sanitized
//! (control characters stripped, names and ids bounded) and sorted connected
//! first and paired next with a stable sort. Battery percentage is carried only
//! when the platform actually reported one. The live WinRT path does not read
//! battery: the Bluetooth battery service lives behind GATT, whose async reads
//! have no worker-side timeout and can block on a flaky stack, so a live device
//! reports `None` instead of a guessed value and the page paints no percentage.
//! Radio on/off is owned by the radio worker, not this module. A command queued
//! while a read runs supersedes the in-flight answer: the stale generation is
//! dropped so only the newest result reaches the shell. The worker never polls
//! on its own and exits when the command channel closes.
#![allow(unsafe_code)]

use std::fmt;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

use windows::Devices::Bluetooth::BluetoothDevice as WinRtBluetoothDevice;
use windows::Devices::Enumeration::DeviceInformation;
use windows::Foundation::IReference;
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};
use windows::core::{HSTRING, IInspectable, Interface};

/// Longest list of Bluetooth devices kept in one snapshot.
pub const MAX_BLUETOOTH_DEVICES: usize = 32;
/// Longest device name kept after sanitizing, in characters.
const MAX_DEVICE_NAME_CHARS: usize = 64;
/// Longest device id kept after sanitizing, in characters.
const MAX_DEVICE_ID_CHARS: usize = 256;
/// Upper bound on paired records read from Windows before dedupe.
const MAX_DEVICE_READ: usize = 64;
/// The AQS property that reports whether a paired device is connected.
const CONNECTED_PROPERTY: &str = "System.Devices.Aep.IsConnected";
/// The AQS property that reports whether a device is paired.
const PAIRED_PROPERTY: &str = "System.Devices.Aep.IsPaired";
/// Display name used when Windows reports a paired device without a name.
const UNKNOWN_DEVICE_NAME: &str = "Unknown device";

/// One paired or connected Bluetooth device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BluetoothDevice {
    /// The opaque Windows device id used for deduplication.
    pub id: String,
    /// The sanitized, bounded friendly device name.
    pub name: String,
    /// Whether Windows reports the device as currently connected.
    pub connected: bool,
    /// Whether Windows reports the device as paired.
    pub paired: bool,
    /// Battery percentage (0-100) only when actually reported, else `None`.
    pub battery_percent: Option<u8>,
}

/// An immutable snapshot of the paired and connected Bluetooth devices.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BluetoothSnapshot {
    /// Whether the enumeration succeeded. `false` with no `reason` is the
    /// silent "nothing read yet" state; with a `reason` it is unavailable.
    pub available: bool,
    /// Devices connected first, paired next, deduplicated by id, at most 32.
    pub devices: Vec<BluetoothDevice>,
    /// Why the scan or the last command failed, when it did.
    pub reason: Option<String>,
}

impl BluetoothSnapshot {
    /// The honest, silent "nothing read yet" snapshot.
    #[must_use]
    pub fn empty() -> Self {
        Self::default()
    }

    /// A snapshot reporting that Windows could not read Bluetooth, with reason.
    #[must_use]
    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self {
            available: false,
            devices: Vec::new(),
            reason: Some(reason.into()),
        }
    }
}

/// A request handled by the Bluetooth worker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BluetoothCommand {
    /// Re-read the paired and connected Bluetooth devices.
    Refresh,
}

/// Why the Bluetooth worker could not start or read devices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BluetoothError {
    /// The worker thread could not be spawned.
    Spawn,
    /// A WinRT Bluetooth call failed.
    Runtime(String),
}

impl fmt::Display for BluetoothError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn => f.write_str("bluetooth worker thread could not start"),
            Self::Runtime(reason) => write!(f, "bluetooth devices unavailable: {reason}"),
        }
    }
}

impl std::error::Error for BluetoothError {}

/// Starts the Bluetooth device worker.
#[derive(Clone, Copy, Debug, Default)]
pub struct BluetoothService;

impl BluetoothService {
    /// Start the worker thread and return its command and snapshot channels.
    ///
    /// The snapshot channel receives one message per command, including an
    /// unavailable snapshot with its reason when Windows refuses. The worker
    /// stops when the command sender is dropped.
    ///
    /// # Errors
    ///
    /// Returns [`BluetoothError::Spawn`] when the worker thread cannot be created.
    pub fn start() -> Result<(Sender<BluetoothCommand>, Receiver<BluetoothSnapshot>), BluetoothError>
    {
        let (command_tx, command_rx) = mpsc::channel();
        let (snapshot_tx, snapshot_rx) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name(String::from("openotch-bluetooth"))
            .spawn(move || {
                let _runtime = RuntimeGuard::init();
                run_worker(command_rx, snapshot_tx, RealBackend);
            });
        if spawned.is_err() {
            return Err(BluetoothError::Spawn);
        }
        // The join handle is dropped on purpose: the worker owns its WinRT
        // apartment for the process lifetime and is stopped by dropping the
        // command sender.
        Ok((command_tx, snapshot_rx))
    }
}

/// The WinRT apartment guard for the worker thread.
struct RuntimeGuard;

impl RuntimeGuard {
    /// Initialise the multithreaded apartment, or report failure by `None`.
    fn init() -> Option<Self> {
        // SAFETY: called once at the start of the worker thread; there is no
        // competing initialisation on this thread.
        let initialised = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
        initialised.is_ok().then_some(Self)
    }
}

impl Drop for RuntimeGuard {
    fn drop(&mut self) {
        // SAFETY: this guard exists only after a successful `RoInitialize` on
        // this thread, so the apartment is still owned here.
        unsafe {
            RoUninitialize();
        }
    }
}

/// One raw paired-device row read from Windows, before sanitize, dedupe and sort.
#[derive(Clone, Debug, PartialEq, Eq)]
struct RawDevice {
    /// Raw Windows device id.
    id: String,
    /// Raw friendly name, possibly with control characters or whitespace.
    name: String,
    /// Whether Windows flagged the device as connected.
    connected: bool,
    /// Whether Windows flagged the device as paired.
    paired: bool,
    /// Battery percentage only when the platform reported one.
    battery_percent: Option<u8>,
}

/// The test seam: production enumerates WinRT devices, tests use a fake.
trait BluetoothBackend: Send {
    /// Read the paired/connected devices, or a failure reason.
    fn read(&mut self) -> Result<Vec<RawDevice>, String>;
}

/// The production backend calling WinRT on the worker thread.
struct RealBackend;

impl BluetoothBackend for RealBackend {
    fn read(&mut self) -> Result<Vec<RawDevice>, String> {
        read_devices()
    }
}

/// Whether an answer from `answered` generation is still the newest request.
#[must_use]
fn is_current(answered: u64, latest: u64) -> bool {
    answered == latest
}

/// The worker loop: one snapshot per command, dropping superseded generations.
fn run_worker<B: BluetoothBackend>(
    commands: Receiver<BluetoothCommand>,
    snapshots: Sender<BluetoothSnapshot>,
    mut backend: B,
) {
    let mut pending: Option<(u64, BluetoothCommand)> = None;
    let mut latest_generation: u64 = 0;
    loop {
        let (generation, command) = match pending.take() {
            Some(queued) => queued,
            None => match commands.recv() {
                Ok(command) => {
                    latest_generation = latest_generation.wrapping_add(1);
                    (latest_generation, command)
                }
                Err(_) => break,
            },
        };
        let snapshot = answer(&mut backend, command);
        let stale = match commands.try_recv() {
            Ok(next) => {
                latest_generation = latest_generation.wrapping_add(1);
                pending = Some((latest_generation, next));
                !is_current(generation, latest_generation)
            }
            Err(TryRecvError::Empty) => !is_current(generation, latest_generation),
            Err(TryRecvError::Disconnected) => {
                // The command sender is gone; deliver this last answer and exit.
                let _ = snapshots.send(snapshot);
                break;
            }
        };
        if stale {
            continue;
        }
        if snapshots.send(snapshot).is_err() {
            break;
        }
    }
}

/// Answer one command with one snapshot, never panicking.
fn answer<B: BluetoothBackend>(backend: &mut B, command: BluetoothCommand) -> BluetoothSnapshot {
    match command {
        BluetoothCommand::Refresh => match backend.read() {
            Ok(rows) => build_snapshot(&rows, None),
            Err(reason) => BluetoothSnapshot::unavailable(reason),
        },
    }
}

/// Keep a bounded, trimmed, control-free display string.
fn sanitize_text(raw: &str, max_chars: usize) -> String {
    raw.chars()
        .filter(|character| !character.is_control())
        .take(max_chars)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// Build the bounded, deduplicated, connected-first snapshot from raw rows.
#[must_use]
fn build_snapshot(rows: &[RawDevice], reason: Option<String>) -> BluetoothSnapshot {
    let mut devices: Vec<BluetoothDevice> =
        Vec::with_capacity(rows.len().min(MAX_BLUETOOTH_DEVICES));
    for row in rows.iter().take(MAX_DEVICE_READ) {
        let id = sanitize_text(&row.id, MAX_DEVICE_ID_CHARS);
        if id.is_empty() {
            continue;
        }
        let next = BluetoothDevice {
            id,
            name: sanitize_text(&row.name, MAX_DEVICE_NAME_CHARS),
            connected: row.connected,
            paired: row.paired,
            battery_percent: row.battery_percent.map(|percent| percent.min(100)),
        };
        if let Some(existing) = devices.iter_mut().find(|device| device.id == next.id) {
            if existing.name.is_empty() {
                existing.name = next.name;
            }
            existing.connected |= next.connected;
            existing.paired |= next.paired;
            if existing.battery_percent.is_none() {
                existing.battery_percent = next.battery_percent;
            }
        } else {
            devices.push(next);
        }
    }
    for device in &mut devices {
        if device.name.is_empty() {
            device.name = String::from(UNKNOWN_DEVICE_NAME);
        }
    }
    // Stable ordering: connected devices first, then paired devices, keeping
    // the Windows enumeration order inside each group.
    devices.sort_by(|left, right| {
        (!left.connected, !left.paired).cmp(&(!right.connected, !right.paired))
    });
    devices.truncate(MAX_BLUETOOTH_DEVICES);
    BluetoothSnapshot {
        available: true,
        devices,
        reason,
    }
}

/// Decode one boolean AQS property value from its boxed inspectable form.
fn inspect_bool(value: IInspectable) -> Option<bool> {
    let reference = value.cast::<IReference<bool>>().ok()?;
    reference.Value().ok()
}

/// Read one boolean property through a device property-map lookup, when present.
fn read_bool(lookup: impl Fn(&HSTRING) -> Option<IInspectable>, key: &str) -> Option<bool> {
    let value = lookup(&HSTRING::from(key))?;
    inspect_bool(value)
}

/// Enumerate the paired Bluetooth devices through WinRT.
fn read_devices() -> Result<Vec<RawDevice>, String> {
    let selector = WinRtBluetoothDevice::GetDeviceSelectorFromPairingState(true)
        .map_err(|error| format!("Windows Bluetooth selector failed: {error}"))?;
    let operation = DeviceInformation::FindAllAsyncAqsFilter(&selector)
        .map_err(|error| format!("Windows Bluetooth enumeration failed: {error}"))?;
    let found = operation
        .join()
        .map_err(|error| format!("Windows Bluetooth enumeration failed: {error}"))?;
    let total = found
        .Size()
        .map_err(|error| format!("Windows Bluetooth enumeration failed: {error}"))?;
    let count = (total as usize).min(MAX_DEVICE_READ);
    let mut rows = Vec::with_capacity(count.min(MAX_BLUETOOTH_DEVICES));
    for index in 0..count {
        let Ok(info) = found.GetAt(index as u32) else {
            continue;
        };
        let id = info
            .Id()
            .map(|value| value.to_string_lossy())
            .unwrap_or_default();
        let name = info
            .Name()
            .map(|value| value.to_string_lossy())
            .unwrap_or_default();
        let properties = info.Properties().ok();
        let connected = properties
            .as_ref()
            .and_then(|properties| read_bool(|key| properties.Lookup(key).ok(), CONNECTED_PROPERTY))
            .unwrap_or(false);
        let paired = properties
            .as_ref()
            .and_then(|properties| read_bool(|key| properties.Lookup(key).ok(), PAIRED_PROPERTY))
            .unwrap_or(true);
        rows.push(RawDevice {
            id,
            name,
            connected,
            paired,
            // Live GATT battery reads have no bound in WinRT and can hang on a
            // flaky stack; the page ships the honest no-battery UI instead.
            battery_percent: None,
        });
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::time::Duration;

    fn raw(id: &str, name: &str, connected: bool, paired: bool, battery: Option<u8>) -> RawDevice {
        RawDevice {
            id: String::from(id),
            name: String::from(name),
            connected,
            paired,
            battery_percent: battery,
        }
    }

    #[test]
    fn sanitize_strips_controls_trims_and_bounds_values() {
        assert_eq!(sanitize_text("  Rockerz\u{0007} 650\n ", 64), "Rockerz 650");
        assert_eq!(sanitize_text("   ", 64), "");
        let long = format!("{}\u{0001}", "a".repeat(80));
        assert_eq!(
            sanitize_text(&long, MAX_DEVICE_NAME_CHARS).chars().count(),
            MAX_DEVICE_NAME_CHARS
        );
        assert_eq!(sanitize_text("Travel Mouse", 6), "Travel");
    }

    #[test]
    fn snapshot_sorts_connected_first_dedupes_caps_and_keeps_honest_battery() {
        let mut rows = vec![
            raw("bt-mouse", "Travel\u{0007} Mouse", false, true, None),
            raw("bt-dup", "  ", false, true, None),
            raw("bt-rockerz", "Rockerz 650 Pro", true, true, Some(20)),
            raw("bt-dup", "  Office Headset  ", true, true, Some(150)),
            raw("   ", "Blank Id", false, true, Some(50)),
            raw("bt-unnamed", " \u{0002} ", false, true, None),
        ];
        for index in 0..40 {
            rows.push(raw(
                &format!("bt-extra-{index:02}"),
                &format!("Device {index:02}"),
                false,
                true,
                None,
            ));
        }
        let snapshot = build_snapshot(&rows, None);
        assert!(snapshot.available);
        assert_eq!(snapshot.devices.len(), MAX_BLUETOOTH_DEVICES);
        assert_eq!(
            snapshot.devices[0].id, "bt-dup",
            "the merged duplicate keeps its earlier position among connected rows"
        );
        assert_eq!(
            snapshot.devices[0].name, "Office Headset",
            "a later non-empty name fills the empty duplicate"
        );
        assert!(snapshot.devices[0].connected);
        assert_eq!(
            snapshot.devices[0].battery_percent,
            Some(100),
            "out-of-range battery clamps and fills the missing value"
        );
        assert_eq!(snapshot.devices[1].id, "bt-rockerz");
        assert_eq!(snapshot.devices[1].name, "Rockerz 650 Pro");
        assert_eq!(snapshot.devices[1].battery_percent, Some(20));
        assert_eq!(snapshot.devices[2].id, "bt-mouse");
        assert_eq!(snapshot.devices[2].name, "Travel Mouse");
        assert_eq!(snapshot.devices[2].battery_percent, None);
        let unnamed = snapshot
            .devices
            .iter()
            .find(|device| device.id == "bt-unnamed")
            .expect("unnamed device kept");
        assert_eq!(unnamed.name, "Unknown device");
        let unique: std::collections::BTreeSet<&str> = snapshot
            .devices
            .iter()
            .map(|device| device.id.as_str())
            .collect();
        assert_eq!(unique.len(), snapshot.devices.len(), "deduped by id");
        assert!(
            snapshot
                .devices
                .iter()
                .all(|device| device.id != "   " && !device.id.is_empty()),
            "blank ids are dropped"
        );
    }

    #[test]
    fn connected_first_then_paired_is_a_stable_sort() {
        let rows = [
            raw("paired-a", "Paired A", false, true, None),
            raw("paired-b", "Paired B", false, true, None),
            raw("connected-a", "Connected A", true, true, Some(20)),
            raw("unpaired", "Unpaired", false, false, None),
            raw("connected-b", "Connected B", true, true, None),
        ];
        let snapshot = build_snapshot(&rows, None);
        let ids: Vec<&str> = snapshot
            .devices
            .iter()
            .map(|device| device.id.as_str())
            .collect();
        assert_eq!(
            ids,
            vec![
                "connected-a",
                "connected-b",
                "paired-a",
                "paired-b",
                "unpaired"
            ],
            "connected first, paired next, original order kept inside each group"
        );
        assert_eq!(snapshot.devices[0].battery_percent, Some(20));
        assert_eq!(
            snapshot.devices[1].battery_percent, None,
            "missing battery stays None, never zero"
        );
    }

    #[test]
    fn snapshot_constructors_are_honest() {
        let empty = BluetoothSnapshot::empty();
        assert!(!empty.available);
        assert!(empty.devices.is_empty());
        assert!(empty.reason.is_none());
        let off = BluetoothSnapshot::unavailable("Access denied by Windows");
        assert!(!off.available);
        assert!(off.devices.is_empty());
        assert_eq!(off.reason.as_deref(), Some("Access denied by Windows"));
    }

    #[derive(Debug)]
    struct FakeBackend {
        reads: VecDeque<Result<Vec<RawDevice>, String>>,
        queued_commands: Option<Sender<BluetoothCommand>>,
    }

    impl FakeBackend {
        fn new(reads: Vec<Result<Vec<RawDevice>, String>>) -> Self {
            Self {
                reads: reads.into(),
                queued_commands: None,
            }
        }
    }

    impl BluetoothBackend for FakeBackend {
        fn read(&mut self) -> Result<Vec<RawDevice>, String> {
            if let Some(sender) = self.queued_commands.take() {
                // Simulate a user refresh arriving while this read is in flight.
                let _ = sender.send(BluetoothCommand::Refresh);
            }
            self.reads
                .pop_front()
                .unwrap_or_else(|| Err(String::from("no fake read queued")))
        }
    }

    type Worker = (
        Sender<BluetoothCommand>,
        Receiver<BluetoothSnapshot>,
        std::thread::JoinHandle<()>,
    );

    fn spawn_fake_worker(backend: FakeBackend) -> Worker {
        let (command_tx, command_rx) = mpsc::channel();
        let (snapshot_tx, snapshot_rx) = mpsc::channel();
        let handle = std::thread::spawn(move || {
            run_worker(command_rx, snapshot_tx, backend);
        });
        (command_tx, snapshot_rx, handle)
    }

    #[test]
    fn worker_refresh_reports_available_unavailable_and_drops_stale_answer() {
        let rows = vec![
            raw("bt-rockerz", "Rockerz 650 Pro", true, true, Some(20)),
            raw("bt-mouse", "Travel Mouse", false, true, None),
        ];
        let expected = build_snapshot(&rows, None);
        let (tx, rx, handle) = spawn_fake_worker(FakeBackend::new(vec![
            Ok(rows.clone()),
            Err(String::from("Access denied by Windows")),
        ]));
        tx.send(BluetoothCommand::Refresh).expect("queue refresh");
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).expect("snapshot"),
            expected
        );
        tx.send(BluetoothCommand::Refresh).expect("queue refresh");
        let unavailable = rx.recv_timeout(Duration::from_secs(2)).expect("snapshot");
        assert!(!unavailable.available);
        assert!(unavailable.devices.is_empty());
        assert_eq!(
            unavailable.reason.as_deref(),
            Some("Access denied by Windows")
        );
        drop(tx);
        handle.join().expect("worker stops on channel close");

        let (command_tx, command_rx) = mpsc::channel();
        let (snapshot_tx, snapshot_rx) = mpsc::channel();
        let mut backend = FakeBackend::new(vec![Ok(rows.clone()), Ok(rows)]);
        backend.queued_commands = Some(command_tx.clone());
        let handle = std::thread::spawn(move || run_worker(command_rx, snapshot_tx, backend));
        command_tx
            .send(BluetoothCommand::Refresh)
            .expect("queue refresh");
        let answered = snapshot_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("fresh snapshot");
        assert_eq!(answered, expected);
        assert!(
            snapshot_rx.try_recv().is_err(),
            "the superseded generation never reaches the shell"
        );
        assert!(!is_current(1, 2));
        assert!(is_current(2, 2));
        drop(command_tx);
        handle.join().expect("worker stops on channel close");
    }

    #[test]
    fn worker_maps_backend_failure_to_an_honest_unavailable_snapshot() {
        let (tx, rx, handle) = spawn_fake_worker(FakeBackend::new(vec![Err(String::from(
            "The Windows Bluetooth service is not running",
        ))]));
        tx.send(BluetoothCommand::Refresh).expect("queue refresh");
        let unavailable = rx.recv_timeout(Duration::from_secs(2)).expect("snapshot");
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
    fn error_display_names_the_failure() {
        assert!(BluetoothError::Spawn.to_string().contains("thread"));
        assert!(
            BluetoothError::Runtime(String::from("access denied"))
                .to_string()
                .contains("access denied")
        );
    }
}
