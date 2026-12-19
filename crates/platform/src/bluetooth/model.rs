//! Pure Bluetooth row sanitizing, address merging, sorting and battery gating.
//!
//! No OS call lives here: the real backend and the fake backend both feed
//! [`RawDevice`] rows into [`build_snapshot`], which is unit tested directly.

use super::{
    BluetoothAudioRole, BluetoothAudioStatus, BluetoothDevice, BluetoothSecondLine,
    BluetoothSnapshot, BluetoothTransport, MAX_BLUETOOTH_DEVICES,
};

/// Longest device name kept after sanitizing, in characters.
pub(super) const MAX_DEVICE_NAME_CHARS: usize = 64;
/// Longest fallback device id kept after sanitizing, in characters.
pub(super) const MAX_DEVICE_ID_CHARS: usize = 256;
/// Longest raw address text kept before normalization, in characters.
const MAX_RAW_ADDRESS_CHARS: usize = 128;
/// Longest fallback address identity kept after sanitizing, in characters.
const MAX_ADDRESS_CHARS: usize = 32;
/// Longest reason sentence kept in a snapshot, in characters.
const MAX_REASON_CHARS: usize = 160;
/// Upper bound on records read from Windows before merge, dedupe and sort.
pub(super) const MAX_DEVICE_READ: usize = 64;
/// Display name used when Windows reports a device without a name.
const UNKNOWN_DEVICE_NAME: &str = "Unknown device";
/// Bluetooth class-of-device major device class mask.
const CLASS_MAJOR_MASK: u32 = 0x1f00;
/// Bluetooth class-of-device major class: Audio/Video.
const CLASS_MAJOR_AUDIO_VIDEO: u32 = 0x0400;
/// Bluetooth class-of-device major service bit: Audio (bit 21).
const SERVICE_AUDIO: u32 = 0x0020_0000;
/// Bluetooth class-of-device major service bit: Rendering (bit 18).
const SERVICE_RENDERING: u32 = 0x0004_0000;
/// Bluetooth class-of-device major service bit: Telephony (bit 22).
const SERVICE_TELEPHONY: u32 = 0x0040_0000;

/// One raw device row read from Windows, before merge, sanitize and sort.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RawDevice {
    /// Raw Windows device id, used only when no address is available.
    pub(super) id: String,
    /// Raw Bluetooth address text, possibly differently formatted per source.
    pub(super) address: String,
    /// Raw friendly name, possibly with control characters or whitespace.
    pub(super) name: String,
    /// Whether Windows flagged the device as connected.
    pub(super) connected: bool,
    /// Whether Windows flagged the device as paired.
    pub(super) paired: bool,
    /// Which transport source reported this row.
    pub(super) transport: BluetoothTransport,
    /// The advertised audio role, or `NotAudio` when not an audio device.
    pub(super) audio_role: BluetoothAudioRole,
    /// Whether the music/voice audio link is connected.
    pub(super) audio_connected: bool,
    /// Battery percentage only when the platform reported one.
    pub(super) battery_percent: Option<u8>,
}

/// Keep a bounded, trimmed, control-free display string.
pub(super) fn sanitize_text(raw: &str, max_chars: usize) -> String {
    raw.chars()
        .filter(|character| !character.is_control())
        .take(max_chars)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// Keep a bounded, trimmed, control-free reason sentence.
pub(super) fn sanitize_reason(raw: &str) -> String {
    sanitize_text(raw, MAX_REASON_CHARS)
}

/// Normalize a 12-hex-digit Bluetooth address to `AA:BB:CC:DD:EE:FF`.
///
/// Accepts colons, hyphens, whitespace and mixed case; returns `None` when the
/// text does not carry exactly twelve hexadecimal digits.
#[must_use]
pub(super) fn normalize_address(raw: &str) -> Option<String> {
    let digits: String = raw
        .chars()
        .filter(|character| character.is_ascii_hexdigit())
        .map(|character| character.to_ascii_uppercase())
        .collect();
    if digits.len() != 12 {
        return None;
    }
    let mut normalized = String::with_capacity(17);
    for (index, pair) in digits.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        if index > 0 {
            normalized.push(':');
        }
        normalized.push(char::from(pair[0]));
        normalized.push(char::from(pair[1]));
    }
    Some(normalized)
}

/// Whether a SetupAPI instance id contains the 12-hex-digit device address.
#[must_use]
pub(super) fn instance_id_matches_address(instance_id: &str, address: &str) -> bool {
    let digits: String = address
        .chars()
        .filter(|character| character.is_ascii_hexdigit())
        .collect::<String>()
        .to_ascii_uppercase();
    if digits.len() != 12 {
        return false;
    }
    instance_id.to_ascii_uppercase().contains(digits.as_str())
}

/// Derive the audio role from a Bluetooth class-of-device value.
#[must_use]
pub(super) fn audio_role_from_class(class_of_device: Option<u32>) -> BluetoothAudioRole {
    let Some(class_of_device) = class_of_device else {
        return BluetoothAudioRole::NotAudio;
    };
    let major_audio = class_of_device & CLASS_MAJOR_MASK == CLASS_MAJOR_AUDIO_VIDEO;
    let telephony = class_of_device & SERVICE_TELEPHONY != 0;
    let renders = class_of_device & (SERVICE_AUDIO | SERVICE_RENDERING) != 0;
    if !(major_audio || telephony || renders) {
        return BluetoothAudioRole::NotAudio;
    }
    if telephony && !renders {
        BluetoothAudioRole::Voice
    } else {
        BluetoothAudioRole::Music
    }
}

/// Compose a 24-bit class of device from the Windows AEP `Cod.*` properties.
///
/// Major and minor codes occupy their Bluetooth class-of-device bit positions
/// (major bits 8-12, minor bits 2-7) and the service booleans set the Audio,
/// Rendering and Telephony service bits. Returns `None` when Windows reported
/// none of the class properties.
#[must_use]
pub(super) fn compose_class_of_device(
    major: Option<u16>,
    minor: Option<u16>,
    audio_service: bool,
    rendering_service: bool,
    telephony_service: bool,
) -> Option<u32> {
    if major.is_none()
        && minor.is_none()
        && !audio_service
        && !rendering_service
        && !telephony_service
    {
        return None;
    }
    let mut class =
        (u32::from(major.unwrap_or(0)) & 0x1f) << 8 | (u32::from(minor.unwrap_or(0)) & 0x3f) << 2;
    if audio_service {
        class |= SERVICE_AUDIO;
    }
    if rendering_service {
        class |= SERVICE_RENDERING;
    }
    if telephony_service {
        class |= SERVICE_TELEPHONY;
    }
    Some(class)
}

/// Derive the audio link status from the role, device and link state.
#[must_use]
fn audio_status_for(
    role: BluetoothAudioRole,
    connected: bool,
    audio_connected: bool,
) -> BluetoothAudioStatus {
    if role == BluetoothAudioRole::NotAudio {
        return BluetoothAudioStatus::NotAudio;
    }
    if connected && audio_connected {
        BluetoothAudioStatus::Connected
    } else {
        BluetoothAudioStatus::Disconnected
    }
}

/// Build the bounded second-line state for a device row.
#[must_use]
fn second_line_for(
    connected: bool,
    paired: bool,
    role: BluetoothAudioRole,
    audio_status: BluetoothAudioStatus,
) -> BluetoothSecondLine {
    if connected {
        if audio_status == BluetoothAudioStatus::Connected {
            let detail = match role {
                BluetoothAudioRole::Music => Some("audio/music"),
                BluetoothAudioRole::Voice => Some("audio/voice"),
                BluetoothAudioRole::NotAudio => None,
            };
            if let Some(detail) = detail {
                return BluetoothSecondLine::ConnectedAudio(String::from(detail));
            }
        }
        return BluetoothSecondLine::Connected;
    }
    if paired {
        BluetoothSecondLine::Paired
    } else {
        BluetoothSecondLine::NotPaired
    }
}

/// Resolve the stable id and address identity for one raw row.
#[must_use]
fn row_identity(row: &RawDevice) -> (String, String) {
    let raw_address = sanitize_text(&row.address, MAX_RAW_ADDRESS_CHARS);
    if let Some(normalized) = normalize_address(&raw_address) {
        return (normalized.clone(), normalized);
    }
    let fallback = if raw_address.is_empty() {
        sanitize_text(&row.id, MAX_DEVICE_ID_CHARS)
    } else {
        sanitize_text(&raw_address, MAX_ADDRESS_CHARS)
    };
    (fallback.clone(), fallback)
}

/// Build the bounded, merged, connected-first alphabetical snapshot.
#[must_use]
pub(super) fn build_snapshot(
    rows: &[RawDevice],
    reason: Option<String>,
    audio_control_supported: bool,
) -> BluetoothSnapshot {
    let mut devices: Vec<BluetoothDevice> =
        Vec::with_capacity(rows.len().min(MAX_BLUETOOTH_DEVICES));
    for row in rows.iter().take(MAX_DEVICE_READ) {
        let (id, address) = row_identity(row);
        if id.is_empty() {
            continue;
        }
        let battery_percent = if row.connected {
            row.battery_percent.map(|percent| percent.min(100))
        } else {
            None
        };
        let audio_status = audio_status_for(row.audio_role, row.connected, row.audio_connected);
        let next = BluetoothDevice {
            id,
            address,
            name: sanitize_text(&row.name, MAX_DEVICE_NAME_CHARS),
            connected: row.connected,
            paired: row.paired,
            transport: row.transport,
            audio_role: row.audio_role,
            audio_status,
            second_line: second_line_for(row.connected, row.paired, row.audio_role, audio_status),
            battery_percent,
        };
        if let Some(existing) = devices.iter_mut().find(|device| device.id == next.id) {
            if next.name.chars().count() > existing.name.chars().count() {
                existing.name = next.name;
            }
            existing.connected |= next.connected;
            existing.paired |= next.paired;
            existing.transport = existing.transport.merge(next.transport);
            if existing.audio_role == BluetoothAudioRole::NotAudio
                && next.audio_role != BluetoothAudioRole::NotAudio
            {
                existing.audio_role = next.audio_role;
            }
            let audio_connected = existing.audio_status == BluetoothAudioStatus::Connected
                || next.audio_status == BluetoothAudioStatus::Connected;
            existing.audio_status =
                audio_status_for(existing.audio_role, existing.connected, audio_connected);
            existing.second_line = second_line_for(
                existing.connected,
                existing.paired,
                existing.audio_role,
                existing.audio_status,
            );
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
        // Battery is honest only for connected devices that reported a value.
        if !device.connected {
            device.battery_percent = None;
        }
    }
    // Connected first, then alphabetical by sanitized name with deterministic
    // name and id tie-breaks.
    devices.sort_by(|left, right| {
        (!left.connected)
            .cmp(&(!right.connected))
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
            .then_with(|| left.name.cmp(&right.name))
            .then_with(|| left.id.cmp(&right.id))
    });
    devices.truncate(MAX_BLUETOOTH_DEVICES);
    BluetoothSnapshot {
        available: true,
        devices,
        reason: reason
            .map(|reason| sanitize_reason(&reason))
            .filter(|reason| !reason.is_empty()),
        audio_control_supported,
    }
}
