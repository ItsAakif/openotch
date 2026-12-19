//! Bluetooth device and tile label helpers for the bar tray model.
//!
//! Pure helpers only: no OS call, no clock and no view. They are re-exported
//! from `model` so the tile, the Bluetooth page and the tests share one honest
//! device/battery label source.

use openotch_platform::bluetooth::{
    BluetoothCommand, BluetoothDevice, BluetoothSecondLine, BluetoothSnapshot,
};

use super::{BarTray, truncate_wifi_label};

/// Longest device name the Bluetooth tile shows before truncation.
pub const BLUETOOTH_TILE_MAX_CHARS: usize = 16;
/// Longest device name a Bluetooth device row shows before truncation.
pub const BLUETOOTH_DEVICE_MAX_CHARS: usize = 28;

/// The visible battery label for a reported percentage, or no label at all.
///
/// Only a value the OS actually reported produces a label: `None` stays
/// `None` so the page never paints a guessed or zeroed percentage.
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
                format!("Connected - {detail}")
            }
        }
        BluetoothSecondLine::Connecting => String::from("Connecting..."),
        BluetoothSecondLine::Disconnecting => String::from("Disconnecting..."),
        BluetoothSecondLine::Paired => String::from("Paired"),
        BluetoothSecondLine::NotPaired => String::from("Not paired"),
    }
}

/// The battery line of one Bluetooth device row, only when one was reported.
#[must_use]
pub fn bluetooth_device_battery_label(device: &BluetoothDevice) -> Option<String> {
    bluetooth_battery_label(device.battery_percent)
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

    /// The Bluetooth tile heading: the connected device name (bounded) or "Bluetooth".
    #[must_use]
    pub fn bluetooth_tile_label(&self) -> String {
        match self.bluetooth_connected_device() {
            Some(device) => {
                let name = device.name.trim();
                if name.is_empty() {
                    String::from("Bluetooth")
                } else {
                    truncate_wifi_label(name, BLUETOOTH_TILE_MAX_CHARS)
                }
            }
            None => String::from("Bluetooth"),
        }
    }

    /// The Bluetooth tile secondary state: Connected, On, Off or Unavailable.
    #[must_use]
    pub fn bluetooth_tile_detail(&self) -> String {
        if self.bluetooth_connected_device().is_some() {
            return String::from("Connected");
        }
        if self.radios.bluetooth == Some(false) {
            return String::from("Off");
        }
        if !self.bluetooth.available {
            return String::from("Unavailable");
        }
        match self.radios.bluetooth {
            Some(true) => String::from("On"),
            Some(false) => String::from("Off"),
            None => String::from("Unavailable"),
        }
    }

    /// The accessible Bluetooth tile label joining the heading and state.
    #[must_use]
    pub fn bluetooth_tile_accessible_label(&self) -> String {
        let detail = self.bluetooth_tile_detail().to_ascii_lowercase();
        match self.bluetooth_connected_device() {
            Some(_) => format!("Bluetooth: {}, {detail}", self.bluetooth_tile_label()),
            None => format!("Bluetooth: {detail}"),
        }
    }
}
