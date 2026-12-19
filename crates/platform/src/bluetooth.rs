//! Paired and connected Bluetooth device summary and audio action worker.
//!
//! One worker thread (`openotch-bluetooth`) initialises WinRT in the
//! multithreaded apartment and answers commands with snapshots. Production
//! enumerates paired classic and Bluetooth LE devices through WinRT
//! `DeviceInformation` selectors on that worker only, merges both sources by
//! normalized device address into one row, reads the SetupAPI battery property
//! `{104ea319-...},2` for connected devices only, and registers open-only
//! device watchers while `SetWatching` is active. Tests use the fake backend
//! seam and never touch a real Bluetooth radio, WinRT, SetupAPI or ioctl.
//!
//! Rows are bounded (at most 32), sanitized (control characters stripped, names
//! and addresses bounded), merged by address, and sorted connected first then
//! alphabetically by name. Audio status comes from the music/voice link state:
//! battery percentage is carried only when the platform reported one for a
//! connected device. `ConnectAudio` and `DisconnectAudio` run on the worker
//! only; the production backend has no safe binding for the
//! `KSPROPSETID_BtAudio` ioctl path, so it returns a typed
//! [`BluetoothActionError::Unsupported`] and never flips device state. Radio
//! on/off belongs to the radio worker, not this module. A command queued while
//! a read runs supersedes the in-flight answer: the stale generation is dropped
//! so only the newest result reaches the shell. The worker never polls on its
//! own and exits, unregistering its watcher, when the command channel closes.
#![allow(unsafe_code)]

use std::fmt;
use std::sync::mpsc::{self, Receiver, Sender};

mod model;
mod real;
#[cfg(test)]
mod tests;
mod worker;

/// Longest list of Bluetooth devices kept in one snapshot.
pub const MAX_BLUETOOTH_DEVICES: usize = 32;
/// Seconds an audio reconnect/disconnect second-line state stays pending.
pub const BLUETOOTH_AUDIO_PENDING_SECS: u32 = 8;

/// Which Bluetooth transports reported one merged device row.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum BluetoothTransport {
    /// Reported only by the classic Bluetooth selector.
    Classic,
    /// Reported only by the Bluetooth LE selector.
    LowEnergy,
    /// Reported by both classic and LE selectors and merged by address.
    Dual,
}

impl BluetoothTransport {
    /// Merge two transport sources for the same device address.
    #[must_use]
    pub(crate) const fn merge(self, other: Self) -> Self {
        match (self, other) {
            (Self::Dual, _) | (_, Self::Dual) => Self::Dual,
            (Self::Classic, Self::LowEnergy) | (Self::LowEnergy, Self::Classic) => Self::Dual,
            (Self::Classic, Self::Classic) => Self::Classic,
            (Self::LowEnergy, Self::LowEnergy) => Self::LowEnergy,
        }
    }
}

/// The audio role a Bluetooth device advertises.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum BluetoothAudioRole {
    /// Not an audio device, or the class of device was not reported.
    NotAudio,
    /// Music/playback (A2DP-style) audio device.
    Music,
    /// Voice/telephony (HFP/HSP-style) audio device.
    Voice,
}

/// The current audio link status of one Bluetooth device.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum BluetoothAudioStatus {
    /// The device is not an audio device.
    NotAudio,
    /// An audio device whose music/voice link is not connected.
    Disconnected,
    /// The music/voice audio link is connected.
    Connected,
    /// A reconnect was accepted and the link is still coming up.
    Connecting,
    /// A disconnect was accepted and the link is still going down.
    Disconnecting,
}

/// The second line shown for one Bluetooth device row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BluetoothSecondLine {
    /// Connected without an active audio link detail.
    Connected,
    /// Connected with an active audio link; the detail is bounded and
    /// sanitized, for example `audio/music` or `audio/voice`.
    ConnectedAudio(String),
    /// An audio reconnect is in its pending window.
    Connecting,
    /// An audio disconnect is in its pending window.
    Disconnecting,
    /// Paired but not currently connected.
    Paired,
    /// Neither paired nor connected.
    NotPaired,
}

/// One merged paired or connected Bluetooth device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BluetoothDevice {
    /// Stable id used by audio commands; the normalized address when known.
    pub id: String,
    /// Normalized address identity shared by classic and LE reports.
    pub address: String,
    /// The sanitized, bounded friendly device name.
    pub name: String,
    /// Whether Windows reports the device as currently connected.
    pub connected: bool,
    /// Whether Windows reports the device as paired.
    pub paired: bool,
    /// Which transport sources reported this device.
    pub transport: BluetoothTransport,
    /// The advertised audio role, or [`BluetoothAudioRole::NotAudio`].
    pub audio_role: BluetoothAudioRole,
    /// The current audio link status.
    pub audio_status: BluetoothAudioStatus,
    /// The derived second-line state for the row.
    pub second_line: BluetoothSecondLine,
    /// Battery percentage (0-100) only for a connected device that reported
    /// one, else `None`; never guessed from GATT reads.
    pub battery_percent: Option<u8>,
}

/// An immutable snapshot of the paired and connected Bluetooth devices.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BluetoothSnapshot {
    /// Whether the enumeration succeeded. `false` with no `reason` is the
    /// silent "nothing read yet" state; with a `reason` it is unavailable.
    pub available: bool,
    /// Devices merged by address, connected first then alphabetical, at most 32.
    pub devices: Vec<BluetoothDevice>,
    /// Why the scan or the last command failed, when it did.
    pub reason: Option<String>,
    /// Whether this backend can reconnect/disconnect Bluetooth audio links.
    /// `false` routes audio actions to honest limitation copy plus Settings.
    pub audio_control_supported: bool,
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
            reason: Some(model::sanitize_reason(&reason.into())),
            audio_control_supported: false,
        }
    }
}

/// A request handled by the Bluetooth worker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BluetoothCommand {
    /// Re-read the merged paired and connected Bluetooth devices.
    Refresh,
    /// Register or unregister open-only device watchers while the detail card
    /// is open; there is no polling when inactive.
    SetWatching {
        /// Whether the detail card is open and wants live updates.
        active: bool,
    },
    /// Reconnect the audio link of one audio device by stable id.
    ConnectAudio {
        /// The device id from the current snapshot.
        id: String,
    },
    /// Disconnect the audio link of one audio device by stable id.
    DisconnectAudio {
        /// The device id from the current snapshot.
        id: String,
    },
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

/// Why an audio connect/disconnect action did not run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BluetoothActionError {
    /// The reconnect/disconnect path is unavailable on this build; the shell
    /// shows an honest limitation and the Bluetooth settings link.
    Unsupported(String),
    /// The OS refused the audio action with a bounded reason.
    Failed(String),
}

impl fmt::Display for BluetoothActionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(reason) => write!(f, "bluetooth audio control unsupported: {reason}"),
            Self::Failed(reason) => write!(f, "bluetooth audio action failed: {reason}"),
        }
    }
}

impl std::error::Error for BluetoothActionError {}

/// Starts the Bluetooth device worker.
#[derive(Clone, Copy, Debug, Default)]
pub struct BluetoothService;

impl BluetoothService {
    /// Start the worker thread and return its command and snapshot channels.
    ///
    /// The snapshot channel receives answers for commands and coalesced
    /// watcher notifications while watching is on. The worker stops and
    /// unregisters its watcher when the command sender is dropped.
    ///
    /// # Errors
    ///
    /// Returns [`BluetoothError::Spawn`] when a worker thread cannot be created.
    pub fn start() -> Result<(Sender<BluetoothCommand>, Receiver<BluetoothSnapshot>), BluetoothError>
    {
        let (command_tx, command_rx) = mpsc::channel::<BluetoothCommand>();
        let (event_tx, event_rx) = mpsc::channel::<worker::WorkerEvent>();
        let (snapshot_tx, snapshot_rx) = mpsc::channel::<BluetoothSnapshot>();
        let worker_wake = event_tx.clone();
        let spawned = std::thread::Builder::new()
            .name(String::from("openotch-bluetooth"))
            .spawn(move || {
                let _runtime = real::RuntimeGuard::init();
                worker::run_worker(
                    event_rx,
                    worker_wake,
                    snapshot_tx,
                    real::RealBackend::default(),
                    worker::SystemClock::new(),
                );
            });
        if spawned.is_err() {
            return Err(BluetoothError::Spawn);
        }
        // Bridge the public std command channel into the unified event channel
        // so commands and watcher notifications share one blocking wait without
        // polling. The bridge thread blocks on recv and exits with the sender.
        let bridge_wake = event_tx;
        let bridged = std::thread::Builder::new()
            .name(String::from("openotch-bluetooth-cmd"))
            .spawn(move || {
                while let Ok(command) = command_rx.recv() {
                    if bridge_wake
                        .send(worker::WorkerEvent::Command(command))
                        .is_err()
                    {
                        break;
                    }
                }
                // Best effort: the worker may already have stopped.
                let _ = bridge_wake.send(worker::WorkerEvent::Closed);
            });
        if bridged.is_err() {
            return Err(BluetoothError::Spawn);
        }
        Ok((command_tx, snapshot_rx))
    }
}
