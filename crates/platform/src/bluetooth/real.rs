//! Production Bluetooth backend: WinRT classic+LE enumeration and watchers,
//! SetupAPI battery reads for connected devices, and the typed-unsupported
//! audio action path.
//!
//! Every call runs on the Bluetooth worker thread. Classic and LE devices are
//! enumerated through their WinRT selectors with the additional AEP
//! properties requested, and merged later by normalized address. The battery
//! property `{104ea319-6ee2-4701-bd47-8ddbf425bbe5},2` is read through
//! SetupAPI for connected devices only with bounded node, buffer and lookup
//! counts; a missing property or SetupAPI failure leaves the battery `None`
//! instead of guessing. No GATT read is performed.
//!
//! Audio reconnect/disconnect would need `IKsControl` + `KSPROPSETID_BtAudio`
//! ioctls, but the enabled `windows` features do not bind `KsOpenFilter` or the
//! property set, and no hand-rolled `ksuser` FFI is added here. The backend
//! therefore returns [`BluetoothActionError::Unsupported`] so the shell can
//! show an honest limitation plus the Bluetooth settings link, and it never
//! flips device state. Live Bluetooth/battery/ioctl behaviour is NOT RUN here.

use std::mem::size_of;

use windows::Devices::Bluetooth::{
    BluetoothDevice as WinRtBluetoothDevice, BluetoothLEDevice as WinRtBluetoothLedevice,
};
use windows::Devices::Enumeration::{DeviceInformation, DeviceInformationUpdate, DeviceWatcher};
use windows::Foundation::{IReference, TypedEventHandler};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    DIGCF_PRESENT, GUID_DEVCLASS_BLUETOOTH, GUID_DEVCLASS_SYSTEM, HDEVINFO, SP_DEVINFO_DATA,
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW,
    SetupDiGetDeviceInstanceIdW, SetupDiGetDevicePropertyW,
};
use windows::Win32::Devices::Properties::{DEVPROP_TYPE_BYTE, DEVPROP_TYPE_UINT32, DEVPROPTYPE};
use windows::Win32::Foundation::DEVPROPKEY;
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};
use windows::core::{GUID, HSTRING, IInspectable, Interface, PCWSTR};
use windows_collections::{IIterable, IMapView};

use super::model::{
    MAX_DEVICE_READ, RawDevice, audio_role_from_class, compose_class_of_device,
    instance_id_matches_address, normalize_address,
};
use super::worker::{BluetoothBackend, NotifySink};
use super::{BluetoothActionError, BluetoothAudioRole, BluetoothTransport};

/// The AQS property that reports whether a paired device is connected.
const CONNECTED_PROPERTY: &str = "System.Devices.Aep.IsConnected";
/// The AQS property that reports whether a device is paired.
const PAIRED_PROPERTY: &str = "System.Devices.Aep.IsPaired";
/// The AQS property that carries the Bluetooth device address.
const ADDRESS_PROPERTY: &str = "System.Devices.Aep.DeviceAddress";
/// The AEP property that carries the Bluetooth class-of-device major code.
const COD_MAJOR_PROPERTY: &str = "System.Devices.Aep.Bluetooth.Cod.Major";
/// The AEP property that carries the Bluetooth class-of-device minor code.
const COD_MINOR_PROPERTY: &str = "System.Devices.Aep.Bluetooth.Cod.Minor";
/// The AEP property that carries the Bluetooth Audio service class bit.
const COD_AUDIO_SERVICE_PROPERTY: &str = "System.Devices.Aep.Bluetooth.Cod.Services.Audio";
/// The AEP property that carries the Bluetooth Rendering service class bit.
const COD_RENDERING_SERVICE_PROPERTY: &str = "System.Devices.Aep.Bluetooth.Cod.Services.Rendering";
/// The AEP property that carries the Bluetooth Telephony service class bit.
const COD_TELEPHONY_SERVICE_PROPERTY: &str = "System.Devices.Aep.Bluetooth.Cod.Services.Telephony";
/// The additional AEP properties requested for device enumeration and watchers.
const REQUESTED_PROPERTIES: [&str; 8] = [
    CONNECTED_PROPERTY,
    PAIRED_PROPERTY,
    ADDRESS_PROPERTY,
    COD_MAJOR_PROPERTY,
    COD_MINOR_PROPERTY,
    COD_AUDIO_SERVICE_PROPERTY,
    COD_RENDERING_SERVICE_PROPERTY,
    COD_TELEPHONY_SERVICE_PROPERTY,
];
/// Upper bound on SetupAPI Bluetooth and System class nodes inspected per
/// snapshot.
const MAX_SETUP_NODES: u32 = 64;
/// Longest SetupAPI device instance id buffer, in UTF-16 units.
const MAX_INSTANCE_ID_CHARS: usize = 256;
/// Longest device property buffer, in bytes.
const MAX_BATTERY_PROPERTY_BYTES: usize = 8;
/// Upper bound on connected addresses queried for battery per snapshot.
const MAX_BATTERY_LOOKUPS: usize = 32;
/// Honest limitation text returned for audio actions on this backend.
const AUDIO_UNSUPPORTED_REASON: &str =
    "Audio reconnect is not supported on this build; open Bluetooth settings";

/// Build the additional AEP property list requested in WinRT enumerations.
fn requested_properties() -> IIterable<HSTRING> {
    IIterable::from(
        REQUESTED_PROPERTIES
            .iter()
            .map(|property| HSTRING::from(*property))
            .collect::<Vec<_>>(),
    )
}

/// The WinRT apartment guard for the worker thread.
pub(super) struct RuntimeGuard;

impl RuntimeGuard {
    /// Initialise the multithreaded apartment, or report failure by `None`.
    pub(super) fn init() -> Option<Self> {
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

/// The production backend, constructed inside the worker thread.
#[derive(Default)]
pub(super) struct RealBackend {
    /// Open-only device watchers kept alive while watching is active.
    watchers: Vec<WatcherRegistration>,
}

impl RealBackend {
    /// Stop and unregister every open watcher.
    fn stop_watching(&mut self) {
        self.watchers.clear();
    }
}

impl BluetoothBackend for RealBackend {
    fn read(&mut self) -> Result<Vec<RawDevice>, String> {
        read_devices()
    }

    fn connect_audio(&mut self, _id: &str) -> Result<(), BluetoothActionError> {
        Err(BluetoothActionError::Unsupported(String::from(
            AUDIO_UNSUPPORTED_REASON,
        )))
    }

    fn disconnect_audio(&mut self, _id: &str) -> Result<(), BluetoothActionError> {
        Err(BluetoothActionError::Unsupported(String::from(
            AUDIO_UNSUPPORTED_REASON,
        )))
    }

    fn set_watching(&mut self, active: bool, sink: NotifySink) -> Result<(), String> {
        if !active {
            self.stop_watching();
            return Ok(());
        }
        if !self.watchers.is_empty() {
            return Ok(());
        }
        let classic = WinRtBluetoothDevice::GetDeviceSelectorFromPairingState(true)
            .map_err(|error| format!("Windows Bluetooth selector failed: {error}"))?;
        let low_energy = WinRtBluetoothLedevice::GetDeviceSelectorFromPairingState(true)
            .map_err(|error| format!("Windows Bluetooth LE selector failed: {error}"))?;
        let properties = requested_properties();
        let mut watchers = Vec::with_capacity(2);
        for selector in [classic, low_energy] {
            match start_watcher(&selector, &properties, sink.clone()) {
                Ok(registration) => watchers.push(registration),
                Err(error) => {
                    // Dropping already-started watchers stops and unregisters them.
                    drop(watchers);
                    return Err(error);
                }
            }
        }
        self.watchers = watchers;
        Ok(())
    }

    fn audio_control_supported(&self) -> bool {
        false
    }
}

/// One live WinRT device watcher and its registered event tokens.
struct WatcherRegistration {
    /// The started watcher; stopping and token removal run in `Drop`.
    watcher: DeviceWatcher,
    /// Token for the added handler, when registered.
    added: Option<i64>,
    /// Token for the updated handler, when registered.
    updated: Option<i64>,
    /// Token for the removed handler, when registered.
    removed: Option<i64>,
    /// Token for the enumeration-completed handler, when registered.
    completed: Option<i64>,
}

impl Drop for WatcherRegistration {
    fn drop(&mut self) {
        // Best effort: the watcher is being torn down and there is no status
        // channel left to report a teardown failure to.
        let _ = self.watcher.Stop();
        if let Some(token) = self.added.take() {
            let _ = self.watcher.RemoveAdded(token);
        }
        if let Some(token) = self.updated.take() {
            let _ = self.watcher.RemoveUpdated(token);
        }
        if let Some(token) = self.removed.take() {
            let _ = self.watcher.RemoveRemoved(token);
        }
        if let Some(token) = self.completed.take() {
            let _ = self.watcher.RemoveEnumerationCompleted(token);
        }
    }
}

/// Create, register handlers on and start one open-only device watcher.
fn start_watcher(
    selector: &HSTRING,
    properties: &IIterable<HSTRING>,
    sink: NotifySink,
) -> Result<WatcherRegistration, String> {
    let watcher =
        DeviceInformation::CreateWatcherAqsFilterAndAdditionalProperties(selector, properties)
            .map_err(|error| format!("Windows Bluetooth watcher failed: {error}"))?;
    let mut registration = WatcherRegistration {
        watcher,
        added: None,
        updated: None,
        removed: None,
        completed: None,
    };
    let device_handler = {
        let sink = sink.clone();
        TypedEventHandler::<DeviceWatcher, DeviceInformation>::new(move |_sender, _info| {
            sink.notify();
            Ok(())
        })
    };
    let update_handler = {
        let sink = sink.clone();
        TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(move |_sender, _info| {
            sink.notify();
            Ok(())
        })
    };
    let removed_handler = {
        let sink = sink.clone();
        TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(move |_sender, _info| {
            sink.notify();
            Ok(())
        })
    };
    let completed_handler = {
        let sink = sink;
        TypedEventHandler::<DeviceWatcher, IInspectable>::new(move |_sender, _info| {
            sink.notify();
            Ok(())
        })
    };
    registration.added = Some(
        registration
            .watcher
            .Added(&device_handler)
            .map_err(|error| format!("Windows Bluetooth watcher failed: {error}"))?,
    );
    registration.updated = Some(
        registration
            .watcher
            .Updated(&update_handler)
            .map_err(|error| format!("Windows Bluetooth watcher failed: {error}"))?,
    );
    registration.removed = Some(
        registration
            .watcher
            .Removed(&removed_handler)
            .map_err(|error| format!("Windows Bluetooth watcher failed: {error}"))?,
    );
    registration.completed = Some(
        registration
            .watcher
            .EnumerationCompleted(&completed_handler)
            .map_err(|error| format!("Windows Bluetooth watcher failed: {error}"))?,
    );
    registration
        .watcher
        .Start()
        .map_err(|error| format!("Windows Bluetooth watcher failed: {error}"))?;
    Ok(registration)
}

/// Decode one boolean AQS property value from its boxed inspectable form.
fn inspect_bool(value: IInspectable) -> Option<bool> {
    let reference = value.cast::<IReference<bool>>().ok()?;
    reference.Value().ok()
}

/// Decode one string AQS property value from its boxed inspectable form.
fn inspect_string(value: IInspectable) -> Option<String> {
    let reference = value.cast::<IReference<HSTRING>>().ok()?;
    reference.Value().ok().map(|text| text.to_string_lossy())
}

/// Decode one unsigned 16-bit AEP property value from its boxed form.
fn inspect_u16(value: IInspectable) -> Option<u16> {
    let reference = value.cast::<IReference<u16>>().ok()?;
    reference.Value().ok()
}

/// Read one boolean property through a device property-map lookup.
fn read_bool(lookup: impl Fn(&HSTRING) -> Option<IInspectable>, key: &str) -> Option<bool> {
    let value = lookup(&HSTRING::from(key))?;
    inspect_bool(value)
}

/// Read one string property through a device property-map lookup.
fn read_string(lookup: impl Fn(&HSTRING) -> Option<IInspectable>, key: &str) -> Option<String> {
    let value = lookup(&HSTRING::from(key))?;
    inspect_string(value)
}

/// Read one unsigned 16-bit property through a device property-map lookup.
fn read_u16(lookup: impl Fn(&HSTRING) -> Option<IInspectable>, key: &str) -> Option<u16> {
    let value = lookup(&HSTRING::from(key))?;
    inspect_u16(value)
}

/// Read the Bluetooth class of device from the Windows AEP `Cod.*` properties.
fn read_class_of_device(properties: Option<&IMapView<HSTRING, IInspectable>>) -> Option<u32> {
    let properties = properties?;
    let major = read_u16(|key| properties.Lookup(key).ok(), COD_MAJOR_PROPERTY);
    let minor = read_u16(|key| properties.Lookup(key).ok(), COD_MINOR_PROPERTY);
    let audio = read_bool(
        |key| properties.Lookup(key).ok(),
        COD_AUDIO_SERVICE_PROPERTY,
    )
    .unwrap_or(false);
    let rendering = read_bool(
        |key| properties.Lookup(key).ok(),
        COD_RENDERING_SERVICE_PROPERTY,
    )
    .unwrap_or(false);
    let telephony = read_bool(
        |key| properties.Lookup(key).ok(),
        COD_TELEPHONY_SERVICE_PROPERTY,
    )
    .unwrap_or(false);
    compose_class_of_device(major, minor, audio, rendering, telephony)
}

/// Convert one enumerated `DeviceInformation` into a raw row.
fn read_row(info: &DeviceInformation, transport: BluetoothTransport) -> RawDevice {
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
    let address = properties
        .as_ref()
        .and_then(|properties| read_string(|key| properties.Lookup(key).ok(), ADDRESS_PROPERTY))
        .unwrap_or_default();
    let class_of_device = read_class_of_device(properties.as_ref());
    let audio_role = audio_role_from_class(class_of_device);
    RawDevice {
        id,
        address,
        name,
        connected,
        paired,
        transport,
        audio_role,
        audio_connected: connected && audio_role != BluetoothAudioRole::NotAudio,
        battery_percent: None,
    }
}

/// Enumerate one selector into `rows`, bounded by the remaining read cap.
fn collect_selector(
    selector: &HSTRING,
    properties: &IIterable<HSTRING>,
    transport: BluetoothTransport,
    rows: &mut Vec<RawDevice>,
) -> Result<(), String> {
    if rows.len() >= MAX_DEVICE_READ {
        return Ok(());
    }
    let operation =
        DeviceInformation::FindAllAsyncAqsFilterAndAdditionalProperties(selector, properties)
            .map_err(|error| format!("Windows Bluetooth enumeration failed: {error}"))?;
    let found = operation
        .join()
        .map_err(|error| format!("Windows Bluetooth enumeration failed: {error}"))?;
    let total = found
        .Size()
        .map_err(|error| format!("Windows Bluetooth enumeration failed: {error}"))?;
    let count = (total as usize).min(MAX_DEVICE_READ - rows.len());
    for index in 0..count {
        let Ok(info) = found.GetAt(index as u32) else {
            continue;
        };
        rows.push(read_row(&info, transport));
    }
    Ok(())
}

/// Enumerate paired classic and LE devices, then fill battery for connected rows.
fn read_devices() -> Result<Vec<RawDevice>, String> {
    let classic_selector = WinRtBluetoothDevice::GetDeviceSelectorFromPairingState(true)
        .map_err(|error| format!("Windows Bluetooth selector failed: {error}"))?;
    let low_energy_selector = WinRtBluetoothLedevice::GetDeviceSelectorFromPairingState(true)
        .map_err(|error| format!("Windows Bluetooth LE selector failed: {error}"))?;
    let properties = requested_properties();
    let mut rows = Vec::with_capacity(MAX_DEVICE_READ);
    let mut failure: Option<String> = None;
    if let Err(error) = collect_selector(
        &classic_selector,
        &properties,
        BluetoothTransport::Classic,
        &mut rows,
    ) {
        failure = Some(error);
    }
    if let Err(error) = collect_selector(
        &low_energy_selector,
        &properties,
        BluetoothTransport::LowEnergy,
        &mut rows,
    ) && failure.is_none()
    {
        failure = Some(error);
    }
    if rows.is_empty() {
        if let Some(error) = failure {
            return Err(error);
        }
        return Ok(rows);
    }
    // One source may fail while the other returned rows; the readable rows are
    // kept and the partial answer stays honest about what was available.
    let mut connected_addresses: Vec<String> = Vec::new();
    for row in rows.iter().filter(|row| row.connected) {
        if let Some(address) = normalize_address(&row.address)
            && !connected_addresses.contains(&address)
            && connected_addresses.len() < MAX_BATTERY_LOOKUPS
        {
            connected_addresses.push(address);
        }
    }
    let batteries = read_battery_map(&connected_addresses);
    for row in &mut rows {
        if !row.connected {
            row.battery_percent = None;
            continue;
        }
        if row.battery_percent.is_none()
            && let Some(address) = normalize_address(&row.address)
            && let Some((_, percent)) = batteries
                .iter()
                .find(|(candidate, _)| *candidate == address)
        {
            row.battery_percent = Some(*percent);
        }
    }
    Ok(rows)
}

/// Owns and destroys one SetupAPI device information set.
struct SetupDeviceInfoSet(HDEVINFO);

impl Drop for SetupDeviceInfoSet {
    fn drop(&mut self) {
        // SAFETY: the handle came from a successful `SetupDiGetClassDevsW` call
        // and is destroyed exactly once here.
        let _ = unsafe { SetupDiDestroyDeviceInfoList(self.0) };
    }
}

/// DEVPKEY_Bluetooth_Battery: `{104ea319-6ee2-4701-bd47-8ddbf425bbe5}, 2`.
pub(super) const BATTERY_PROPERTY_KEY: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5),
    pid: 2,
};

/// Read battery percentages for connected addresses through SetupAPI.
///
/// Bluetooth and System class nodes are inspected together under one
/// `MAX_SETUP_NODES` bound; anything missing or failing leaves the address out.
fn read_battery_map(addresses: &[String]) -> Vec<(String, u8)> {
    let mut found: Vec<(String, u8)> = Vec::with_capacity(addresses.len());
    if addresses.is_empty() {
        return found;
    }
    let mut inspected = 0u32;
    'classes: for class_guid in [GUID_DEVCLASS_BLUETOOTH, GUID_DEVCLASS_SYSTEM] {
        // SAFETY: class_guid is a valid GUID pointer for the call duration, the
        // enumerator is null and the returned set is released by
        // SetupDeviceInfoSet.
        let set = match unsafe {
            SetupDiGetClassDevsW(Some(&class_guid), PCWSTR::null(), None, DIGCF_PRESENT)
        } {
            Ok(set) => SetupDeviceInfoSet(set),
            Err(_) => continue,
        };
        for index in 0..MAX_SETUP_NODES {
            if inspected >= MAX_SETUP_NODES || found.len() >= addresses.len() {
                break 'classes;
            }
            let mut info = SP_DEVINFO_DATA {
                cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };
            // SAFETY: the set handle is live and info is a zeroed, sized
            // SP_DEVINFO_DATA filled by the call.
            if unsafe { SetupDiEnumDeviceInfo(set.0, index, &mut info) }.is_err() {
                break;
            }
            inspected += 1;
            let mut instance_buffer = [0u16; MAX_INSTANCE_ID_CHARS];
            let mut required = 0u32;
            // SAFETY: the set handle and SP_DEVINFO_DATA are live; the buffer
            // is a valid mutable slice of MAX_INSTANCE_ID_CHARS UTF-16 units.
            if unsafe {
                SetupDiGetDeviceInstanceIdW(
                    set.0,
                    &info,
                    Some(&mut instance_buffer),
                    Some(&mut required),
                )
            }
            .is_err()
            {
                continue;
            }
            let len = instance_buffer
                .iter()
                .position(|&unit| unit == 0)
                .unwrap_or(instance_buffer.len());
            let Ok(instance_id) = String::from_utf16(&instance_buffer[..len]) else {
                continue;
            };
            for address in addresses {
                if found.iter().any(|(existing, _)| existing == address) {
                    continue;
                }
                if !instance_id_matches_address(&instance_id, address) {
                    continue;
                }
                if let Some(percent) = read_battery_percent(set.0, &info) {
                    found.push((address.clone(), percent));
                }
            }
        }
    }
    found
}

/// Query the Bluetooth battery property for one device node, bounded to one
/// small buffer; a missing or malformed property returns `None`.
fn read_battery_percent(set: HDEVINFO, info: &SP_DEVINFO_DATA) -> Option<u8> {
    let key = BATTERY_PROPERTY_KEY;
    let mut property_type = DEVPROPTYPE::default();
    let mut buffer = [0u8; MAX_BATTERY_PROPERTY_BYTES];
    let mut required = 0u32;
    // SAFETY: the set handle and SP_DEVINFO_DATA are live; the key, type,
    // buffer and required-size pointers are valid for the call duration.
    if unsafe {
        SetupDiGetDevicePropertyW(
            set,
            info,
            &key,
            &mut property_type,
            Some(&mut buffer),
            Some(&mut required),
            0,
        )
    }
    .is_err()
    {
        return None;
    }
    let len = usize::try_from(required)
        .unwrap_or(buffer.len())
        .min(buffer.len());
    if len == 0 {
        return None;
    }
    parse_battery_property(property_type.0, &buffer[..len])
}

/// Parse one SetupAPI battery property value, clamping to 0-100.
///
/// Accepts `DEVPROP_TYPE_BYTE` (3) and `DEVPROP_TYPE_UINT32` (7); any other
/// type, empty buffer or truncated value returns `None`.
#[must_use]
pub(super) fn parse_battery_property(property_type: u32, bytes: &[u8]) -> Option<u8> {
    let value = if property_type == DEVPROP_TYPE_BYTE.0 {
        u32::from(*bytes.first()?)
    } else if property_type == DEVPROP_TYPE_UINT32.0 {
        let raw: [u8; 4] = bytes.get(..4)?.try_into().ok()?;
        u32::from_le_bytes(raw)
    } else {
        return None;
    };
    if value > 100 {
        Some(100)
    } else {
        u8::try_from(value).ok()
    }
}
