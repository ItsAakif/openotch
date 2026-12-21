//! Bluetooth device and tile label helpers for the bar tray model.
//!
//! Pure helpers only: no OS call, no clock and no view. They are re-exported
//! from `model` so the tile, the inline Bluetooth detail card and the tests
//! share one honest source for device, transport, battery, audio action and
//! tile subtitle labels.

use openotch_platform::bluetooth::{
    BluetoothAudioRole, BluetoothAudioStatus, BluetoothCommand, BluetoothDevice,
    BluetoothSecondLine, BluetoothSnapshot, BluetoothTransport,
};

use super::{BarTray, truncate_wifi_label};

/// Longest device name the Bluetooth tile shows before truncation.
pub const BLUETOOTH_TILE_MAX_CHARS: usize = 16;
/// Longest device name a Bluetooth device row shows before truncation.
pub const BLUETOOTH_DEVICE_MAX_CHARS: usize = 28;
/// Honest battery note shown when no connected device reports a percentage.
pub const BLUETOOTH_NO_BATTERY_NOTE: &str = "No battery reported";
/// Honest limitation shown when the backend cannot control Bluetooth audio.
pub const BLUETOOTH_AUDIO_LIMITATION: &str = "Audio control unavailable. Open Bluetooth settings.";

/// What activating one Bluetooth device row does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BluetoothRowAction {
    /// Reconnect the audio link of this paired audio device.
    ConnectAudio {
        /// Stable device id from the snapshot.
        id: String,
    },
    /// Disconnect the active audio link of this connected audio device.
    DisconnectAudio {
        /// Stable device id from the snapshot.
        id: String,
    },
    /// This backend cannot control audio; route to Bluetooth settings instead.
    AudioUnsupported,
    /// An honest info row: non-audio device or pending audio action.
    Info,
}

impl BluetoothRowAction {
    /// Whether activating the row changes state or navigates; never a dead control.
    #[must_use]
    pub const fn is_actionable(&self) -> bool {
        !matches!(self, Self::Info)
    }

    /// The worker command for a supported audio action, if any.
    #[must_use]
    pub fn command(&self) -> Option<BluetoothCommand> {
        match self {
            Self::ConnectAudio { id } => Some(BluetoothCommand::ConnectAudio { id: id.clone() }),
            Self::DisconnectAudio { id } => {
                Some(BluetoothCommand::DisconnectAudio { id: id.clone() })
            }
            Self::AudioUnsupported | Self::Info => None,
        }
    }
}

/// The visible battery label for a reported percentage, or no label at all.
///
/// Only a value the OS actually reported produces a label: `None` stays
/// `None` so the card never paints a guessed or zeroed percentage.
#[must_use]
pub fn bluetooth_battery_label(percent: Option<u8>) -> Option<String> {
    percent.map(|percent| format!("{}%", percent.min(100)))
}

/// The visible title of one Bluetooth device row (bounded device name).
#[must_use]
pub fn bluetooth_device_label(device: &BluetoothDevice) -> String {
    let name = device.name.trim();
    if name.is_empty() {
        return String::from("Unknown device");
    }
    truncate_wifi_label(name, BLUETOOTH_DEVICE_MAX_CHARS)
}

/// The visible transport label for one merged device row.
#[must_use]
pub fn bluetooth_transport_label(transport: BluetoothTransport) -> &'static str {
    match transport {
        BluetoothTransport::Classic => "Classic",
        BluetoothTransport::LowEnergy => "Bluetooth LE",
        BluetoothTransport::Dual => "Classic + LE",
    }
}

/// The second-line state of one Bluetooth device row.
///
/// Uses the platform-provided merged state so connected audio links, pending
/// reconnect/disconnect windows and plain paired rows stay one honest source.
#[must_use]
pub fn bluetooth_device_state_label(device: &BluetoothDevice) -> String {
    match &device.second_line {
        BluetoothSecondLine::Connected => String::from("Connected"),
        BluetoothSecondLine::ConnectedAudio(detail) => {
            let detail = detail.trim();
            if detail.is_empty() {
                String::from("Connected")
            } else {
                detail.to_owned()
            }
        }
        BluetoothSecondLine::Connecting => String::from("Connecting..."),
        BluetoothSecondLine::Disconnecting => String::from("Disconnecting..."),
        BluetoothSecondLine::Paired => String::from("Paired"),
        BluetoothSecondLine::NotPaired => String::from("Not paired"),
    }
}

/// The battery line of one Bluetooth device row: only when connected and reported.
#[must_use]
pub fn bluetooth_device_battery_label(device: &BluetoothDevice) -> Option<String> {
    if !device.connected {
        return None;
    }
    bluetooth_battery_label(device.battery_percent)
}

/// Whether any connected device in the snapshot reported a battery percentage.
#[must_use]
pub fn bluetooth_reports_battery(snapshot: &BluetoothSnapshot) -> bool {
    snapshot
        .devices
        .iter()
        .any(|device| device.connected && device.battery_percent.is_some())
}

/// The honest no-battery note: shown when no connected device reports a percentage.
#[must_use]
pub fn bluetooth_battery_note(snapshot: &BluetoothSnapshot) -> Option<&'static str> {
    if snapshot.available && !bluetooth_reports_battery(snapshot) {
        Some(BLUETOOTH_NO_BATTERY_NOTE)
    } else {
        None
    }
}

/// Whether the snapshot carries any audio-role device.
#[must_use]
pub fn bluetooth_has_audio_device(snapshot: &BluetoothSnapshot) -> bool {
    snapshot
        .devices
        .iter()
        .any(|device| device.audio_role != BluetoothAudioRole::NotAudio)
}

/// The honest limitation copy shown when audio control is unavailable.
#[must_use]
pub fn bluetooth_audio_limitation_reason() -> &'static str {
    BLUETOOTH_AUDIO_LIMITATION
}

/// The action label for one row action: Connect/Disconnect audio or Settings.
#[must_use]
pub fn bluetooth_audio_action_label(action: &BluetoothRowAction) -> &'static str {
    match action {
        BluetoothRowAction::ConnectAudio { .. } => "Connect audio",
        BluetoothRowAction::DisconnectAudio { .. } => "Disconnect audio",
        BluetoothRowAction::AudioUnsupported => "Bluetooth settings",
        BluetoothRowAction::Info => "",
    }
}

/// The action pressing one Bluetooth device row runs; never a dead control.
///
/// Audio-role rows reconnect or disconnect through the worker when the
/// backend supports it, or route to Bluetooth settings with an honest
/// limitation when it does not. Non-audio rows and pending audio windows
/// (Connecting.../Disconnecting...) stay honest info rows.
#[must_use]
pub fn bluetooth_row_action(
    device: &BluetoothDevice,
    audio_control_supported: bool,
) -> BluetoothRowAction {
    if device.audio_role == BluetoothAudioRole::NotAudio {
        return BluetoothRowAction::Info;
    }
    if matches!(
        device.second_line,
        BluetoothSecondLine::Connecting | BluetoothSecondLine::Disconnecting
    ) {
        return BluetoothRowAction::Info;
    }
    if !audio_control_supported {
        return BluetoothRowAction::AudioUnsupported;
    }
    match device.audio_status {
        BluetoothAudioStatus::Connected => BluetoothRowAction::DisconnectAudio {
            id: device.id.clone(),
        },
        BluetoothAudioStatus::Disconnected => BluetoothRowAction::ConnectAudio {
            id: device.id.clone(),
        },
        BluetoothAudioStatus::NotAudio
        | BluetoothAudioStatus::Connecting
        | BluetoothAudioStatus::Disconnecting => BluetoothRowAction::Info,
    }
}

/// The accessible label for one Bluetooth device row.
#[must_use]
pub fn bluetooth_device_accessible_label(device: &BluetoothDevice) -> String {
    let name = bluetooth_device_label(device);
    let state = bluetooth_device_state_label(device);
    match bluetooth_device_battery_label(device) {
        Some(battery) => format!("{name}: {state}, battery {battery}"),
        None => format!("{name}: {state}"),
    }
}

/// The accessible label for one row including its audio action or limitation.
#[must_use]
pub fn bluetooth_row_accessible_label(
    device: &BluetoothDevice,
    audio_control_supported: bool,
) -> String {
    let base = bluetooth_device_accessible_label(device);
    match bluetooth_row_action(device, audio_control_supported) {
        BluetoothRowAction::ConnectAudio { .. } => format!("{base}, connect audio"),
        BluetoothRowAction::DisconnectAudio { .. } => format!("{base}, disconnect audio"),
        BluetoothRowAction::AudioUnsupported => {
            format!("{base}, audio control unavailable, open Bluetooth settings")
        }
        BluetoothRowAction::Info => base,
    }
}

/// Sort devices connected first then alphabetically, matching the backend order.
pub fn sort_bluetooth_devices(devices: &mut [BluetoothDevice]) {
    devices.sort_by(|left, right| {
        (!left.connected)
            .cmp(&(!right.connected))
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
            .then_with(|| left.name.cmp(&right.name))
            .then_with(|| left.id.cmp(&right.id))
    });
}

impl BarTray {
    /// Ask the Bluetooth worker for one fresh snapshot.
    ///
    /// Sends [`BluetoothCommand::Refresh`] only when a worker channel exists.
    /// With no worker attached it changes nothing so headless fixtures stay
    /// put; a stopped worker resets the snapshot to the honest unavailable
    /// reason and reports whether that changed a visible value.
    pub fn request_bluetooth(&mut self) -> bool {
        let Some(tx) = &self.bluetooth_tx else {
            return false;
        };
        if tx.send(BluetoothCommand::Refresh).is_err() {
            let next = BluetoothSnapshot::unavailable("The Bluetooth worker has stopped");
            let changed = self.bluetooth != next;
            self.bluetooth = next;
            return changed;
        }
        false
    }

    /// Whether the Bluetooth device page can be opened from its tile.
    ///
    /// True when either the radio snapshot or the Bluetooth worker snapshot
    /// reports a state; a headless default with neither stays disabled.
    #[must_use]
    pub fn bluetooth_available(&self) -> bool {
        self.radios.bluetooth.is_some()
            || self.bluetooth.available
            || !self.bluetooth.devices.is_empty()
    }

    /// The connected Bluetooth device when the radio is not off.
    #[must_use]
    pub fn bluetooth_connected_device(&self) -> Option<&BluetoothDevice> {
        if self.radios.bluetooth == Some(false) {
            return None;
        }
        self.bluetooth
            .devices
            .iter()
            .find(|device| device.connected)
    }

    /// The tile subtitle for connected devices: first name, plus `+N` when
    /// more than one device is connected.
    #[must_use]
    pub fn bluetooth_connected_subtitle(&self) -> Option<String> {
        let mut connected = self
            .bluetooth
            .devices
            .iter()
            .filter(|device| device.connected);
        let first = connected.next()?;
        let name = first.name.trim();
        let base = if name.is_empty() {
            String::from("Unknown device")
        } else {
            truncate_wifi_label(name, BLUETOOTH_TILE_MAX_CHARS)
        };
        let extra = connected.count();
        if extra > 0 {
            Some(format!("{base} +{extra}"))
        } else {
            Some(base)
        }
    }

    /// The Bluetooth tile heading; the parity tile keeps `Bluetooth` as its title.
    #[must_use]
    pub fn bluetooth_tile_label(&self) -> String {
        String::from("Bluetooth")
    }

    /// The Bluetooth tile subtitle: connected device (first +N), On, Off or Unavailable.
    #[must_use]
    pub fn bluetooth_tile_detail(&self) -> String {
        if self.radios.bluetooth == Some(false) {
            return String::from("Off");
        }
        if let Some(subtitle) = self.bluetooth_connected_subtitle() {
            return subtitle;
        }
        if !self.bluetooth.available {
            return String::from("Unavailable");
        }
        match self.radios.bluetooth {
            Some(true) => String::from("On"),
            Some(false) => String::from("Off"),
            // A successful device enumeration proves the adapter is on even
            // when the radio enumeration reported no state for it.
            None => String::from("On"),
        }
    }

    /// The accessible Bluetooth tile label joining the heading and subtitle.
    #[must_use]
    pub fn bluetooth_tile_accessible_label(&self) -> String {
        let detail = self.bluetooth_tile_detail();
        if self.bluetooth_connected_subtitle().is_some() && self.radios.bluetooth != Some(false) {
            format!("Bluetooth: {detail}, connected")
        } else {
            format!("Bluetooth: {}", detail.to_ascii_lowercase())
        }
    }
}
