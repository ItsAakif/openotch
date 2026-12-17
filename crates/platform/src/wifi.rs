//! Wi-Fi connection summary, network scan and saved-profile connect worker.
//!
//! One worker thread (`openotch-wifi`) blocks on the command channel and
//! answers each command with one snapshot. Production reads WLAN through the
//! Windows WLAN API on that worker only; tests use the fake backend seam and
//! never open a WLAN handle or touch a real adapter. Every WLAN allocation is
//! released through `WlanFreeMemory` by an RAII guard, lists are bounded and
//! deduplicated by SSID (at most 32 rows), and SSIDs/profile names are
//! sanitized (control characters stripped, bounded).
//!
//! `ConnectSaved` connects only a profile Windows already lists under the
//! adapter's saved profiles (open or secured); an unsaved secured network is
//! refused with a reason and `WlanConnect` is never called. Radio on/off is
//! owned by the radio worker, not this module. A command queued while a read
//! runs supersedes the in-flight answer: the stale generation is dropped so
//! only the newest result reaches the shell. The worker never polls on its own
//! and exits when the command channel closes.
#![allow(unsafe_code)]

use std::fmt;
use std::mem::size_of;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_INVALID_STATE, ERROR_NOT_FOUND, ERROR_SERVICE_DISABLED,
    ERROR_SERVICE_NOT_ACTIVE, ERROR_SUCCESS, HANDLE,
};
use windows_sys::Win32::NetworkManagement::WiFi::{
    DOT11_SSID, WLAN_AVAILABLE_NETWORK, WLAN_AVAILABLE_NETWORK_CONNECTED,
    WLAN_AVAILABLE_NETWORK_HAS_PROFILE, WLAN_AVAILABLE_NETWORK_LIST, WLAN_CONNECTION_ATTRIBUTES,
    WLAN_CONNECTION_PARAMETERS, WLAN_INTERFACE_INFO, WLAN_INTERFACE_INFO_LIST, WLAN_PROFILE_INFO,
    WLAN_PROFILE_INFO_LIST, WlanCloseHandle, WlanConnect, WlanDisconnect, WlanEnumInterfaces,
    WlanFreeMemory, WlanGetAvailableNetworkList, WlanGetProfileList, WlanOpenHandle,
    WlanQueryInterface, dot11_BSS_type_any, wlan_connection_mode_profile,
    wlan_interface_state_connected, wlan_intf_opcode_current_connection,
};

/// Longest list of Wi-Fi networks kept in one snapshot.
pub const MAX_WIFI_NETWORKS: usize = 32;
/// Longest SSID kept after sanitizing, in characters (a WLAN SSID is 32 bytes).
const MAX_SSID_CHARS: usize = 32;
/// Longest saved-profile name kept after sanitizing, in characters.
const MAX_PROFILE_CHARS: usize = 64;
/// Upper bound on available rows read from Windows before dedupe.
const MAX_AVAILABLE_READ: usize = 256;
/// Upper bound on saved profiles read from Windows.
const MAX_PROFILE_ENTRIES: usize = 128;
/// WLAN client API version passed to `WlanOpenHandle` (Windows Vista or later).
const WLAN_CLIENT_VERSION: u32 = 2;

/// The active Wi-Fi connection summary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WifiConnection {
    /// The connected network's sanitized SSID.
    pub ssid: String,
    /// Signal quality in percent (0-100), when Windows reported one.
    pub signal: Option<u8>,
}

/// One network in the bounded, deduplicated available list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WifiNetwork {
    /// The network's sanitized SSID.
    pub ssid: String,
    /// Whether Windows holds a saved profile for this network.
    pub saved: bool,
    /// Whether the network requires security (the row paints a lock glyph).
    pub secured: bool,
    /// Whether this network is the active connection.
    pub connected: bool,
    /// Signal quality in percent (0-100), when Windows reported one.
    pub signal: Option<u8>,
    /// The saved profile name, when Windows reports one for this network.
    pub profile: Option<String>,
}

/// An immutable snapshot of the Wi-Fi connection and available networks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WifiSnapshot {
    /// Whether the WLAN scan succeeded. `false` with no `reason` is the
    /// silent "nothing read yet" state; with a `reason` it is unavailable.
    pub available: bool,
    /// The active connection, when the adapter is associated.
    pub connected: Option<WifiConnection>,
    /// Available networks, connected first, deduplicated by SSID, at most 32.
    pub networks: Vec<WifiNetwork>,
    /// Why the scan or the last command failed, when it did.
    pub reason: Option<String>,
}

impl WifiSnapshot {
    /// The honest, silent "nothing read yet" snapshot.
    #[must_use]
    pub fn empty() -> Self {
        Self::default()
    }

    /// A snapshot reporting that Windows could not read Wi-Fi, with the reason.
    #[must_use]
    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self {
            available: false,
            connected: None,
            networks: Vec::new(),
            reason: Some(reason.into()),
        }
    }
}

/// A request handled by the Wi-Fi worker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WifiCommand {
    /// Re-read the WLAN connection and available networks.
    Refresh,
    /// Connect one saved profile by name.
    ConnectSaved {
        /// The saved profile name; only profiles in the snapshot are connected.
        profile: String,
    },
    /// Disconnect the active Wi-Fi connection.
    Disconnect,
}

/// Why the Wi-Fi worker could not start or read WLAN.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WifiError {
    /// The worker thread could not be spawned.
    Spawn,
    /// A WLAN call failed.
    Runtime(String),
}

impl fmt::Display for WifiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn => f.write_str("wifi worker thread could not start"),
            Self::Runtime(reason) => write!(f, "wifi adapter unavailable: {reason}"),
        }
    }
}

impl std::error::Error for WifiError {}

/// Starts the Wi-Fi worker.
#[derive(Clone, Copy, Debug, Default)]
pub struct WifiService;

impl WifiService {
    /// Start the worker thread and return its command and snapshot channels.
    ///
    /// The snapshot channel receives one message per command, including an
    /// unavailable snapshot with its reason when Windows refuses. The worker
    /// stops when the command sender is dropped.
    ///
    /// # Errors
    ///
    /// Returns [`WifiError::Spawn`] when the worker thread cannot be created.
    pub fn start() -> Result<(Sender<WifiCommand>, Receiver<WifiSnapshot>), WifiError> {
        let (command_tx, command_rx) = mpsc::channel();
        let (snapshot_tx, snapshot_rx) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name(String::from("openotch-wifi"))
            .spawn(move || run_worker(command_rx, snapshot_tx, RealBackend));
        if spawned.is_err() {
            return Err(WifiError::Spawn);
        }
        // The join handle is dropped on purpose: the worker owns its WLAN
        // calls for the process lifetime and is stopped by dropping the
        // command sender.
        Ok((command_tx, snapshot_rx))
    }
}

/// The test seam: production drives the WLAN API, tests use a fake.
trait WlanBackend: Send {
    /// Read the current connection and available networks, or a failure reason.
    fn read(&mut self) -> Result<WifiSnapshot, String>;
    /// Connect one saved profile, or return a failure reason.
    fn connect_saved(&mut self, profile: &str) -> Result<(), String>;
    /// Disconnect the active connection, or return a failure reason.
    fn disconnect(&mut self) -> Result<(), String>;
}

/// The production backend calling the Windows WLAN API on the worker thread.
struct RealBackend;

impl WlanBackend for RealBackend {
    fn read(&mut self) -> Result<WifiSnapshot, String> {
        read_wifi()
    }

    fn connect_saved(&mut self, profile: &str) -> Result<(), String> {
        connect_profile(profile)
    }

    fn disconnect(&mut self) -> Result<(), String> {
        disconnect_wifi()
    }
}

/// Whether an answer from `answered` generation is still the newest request.
#[must_use]
fn is_current(answered: u64, latest: u64) -> bool {
    answered == latest
}

/// The worker loop: one snapshot per command, dropping superseded generations.
fn run_worker<B: WlanBackend>(
    commands: Receiver<WifiCommand>,
    snapshots: Sender<WifiSnapshot>,
    mut backend: B,
) {
    let mut pending: Option<(u64, WifiCommand)> = None;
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
fn answer<B: WlanBackend>(backend: &mut B, command: WifiCommand) -> WifiSnapshot {
    match command {
        WifiCommand::Refresh => read_snapshot(backend),
        WifiCommand::ConnectSaved { profile } => connect_saved(backend, &profile),
        WifiCommand::Disconnect => disconnect(backend),
    }
}

/// Read one snapshot, mapping a backend failure to an unavailable snapshot.
fn read_snapshot<B: WlanBackend>(backend: &mut B) -> WifiSnapshot {
    match backend.read() {
        Ok(snapshot) => snapshot,
        Err(reason) => WifiSnapshot::unavailable(reason),
    }
}

/// Connect one saved profile only after planning against a fresh snapshot.
fn connect_saved<B: WlanBackend>(backend: &mut B, profile: &str) -> WifiSnapshot {
    let snapshot = match backend.read() {
        Ok(snapshot) => snapshot,
        Err(reason) => return WifiSnapshot::unavailable(reason),
    };
    let profile = match plan_connect(&snapshot, profile) {
        Ok(profile) => profile,
        Err(reason) => return with_reason(snapshot, reason),
    };
    match backend.connect_saved(&profile) {
        Ok(()) => read_snapshot(backend),
        Err(reason) => {
            let mut next = read_snapshot(backend);
            if next.available {
                next.reason = Some(format!("Windows could not join Wi-Fi: {reason}"));
            }
            next
        }
    }
}

/// Disconnect the active profile and report the resulting state.
fn disconnect<B: WlanBackend>(backend: &mut B) -> WifiSnapshot {
    match backend.disconnect() {
        Ok(()) => read_snapshot(backend),
        Err(reason) => {
            let mut next = read_snapshot(backend);
            if next.available {
                next.reason = Some(format!("Windows could not disconnect Wi-Fi: {reason}"));
            }
            next
        }
    }
}

/// Attach a command notice to a readable snapshot.
fn with_reason(mut snapshot: WifiSnapshot, reason: String) -> WifiSnapshot {
    snapshot.reason = Some(reason);
    snapshot
}

/// One raw available-network row read from Windows, before dedupe and bounds.
#[derive(Clone, Debug, PartialEq, Eq)]
struct RawNetwork {
    /// Raw SSID text, possibly with control characters or extra whitespace.
    ssid: String,
    /// Whether Windows flagged a profile for this network.
    has_profile: bool,
    /// Whether the network has security enabled.
    secured: bool,
    /// Whether Windows flagged this network as the active connection.
    connected: bool,
    /// Raw signal quality in percent.
    signal: Option<u32>,
    /// Raw saved profile name, when one is reported.
    profile: Option<String>,
}

/// Decide which saved profile, if any, one `ConnectSaved` may connect.
///
/// Only a profile that appears on a saved network in the snapshot is allowed;
/// an unsaved secured (or open) network is refused without touching the OS.
///
/// # Errors
///
/// Returns a human-readable reason when the profile is empty, Wi-Fi is
/// unavailable, or the profile is not a saved network.
fn plan_connect(snapshot: &WifiSnapshot, profile: &str) -> Result<String, String> {
    let profile = sanitize_text(profile, MAX_PROFILE_CHARS);
    if profile.is_empty() {
        return Err(String::from("A Wi-Fi profile name is required"));
    }
    if !snapshot.available {
        return Err(String::from("Wi-Fi is unavailable"));
    }
    let Some(network) = snapshot
        .networks
        .iter()
        .find(|network| network.profile.as_deref() == Some(profile.as_str()))
    else {
        return Err(String::from(
            "The Wi-Fi profile is not saved on this device",
        ));
    };
    if !network.saved {
        return Err(format!(
            "{} is not a saved network; join it in Windows Settings",
            network.ssid
        ));
    }
    Ok(profile)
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

/// Build the bounded, deduplicated snapshot from raw rows and saved profiles.
#[must_use]
fn build_snapshot(
    connected: Option<WifiConnection>,
    rows: &[RawNetwork],
    saved_profiles: &[String],
    reason: Option<String>,
) -> WifiSnapshot {
    let connected = connected.and_then(|connection| {
        let ssid = sanitize_text(&connection.ssid, MAX_SSID_CHARS);
        if ssid.is_empty() {
            None
        } else {
            Some(WifiConnection {
                ssid,
                signal: connection.signal.map(|signal| signal.min(100)),
            })
        }
    });
    let mut networks: Vec<WifiNetwork> = Vec::new();
    for raw in rows {
        let ssid = sanitize_text(&raw.ssid, MAX_SSID_CHARS);
        if ssid.is_empty() {
            continue;
        }
        let profile = raw
            .profile
            .as_deref()
            .map(|name| sanitize_text(name, MAX_PROFILE_CHARS))
            .filter(|name| !name.is_empty());
        let saved = raw.has_profile
            && profile
                .as_deref()
                .is_some_and(|name| saved_profiles.iter().any(|saved| saved == name));
        let next = WifiNetwork {
            connected: raw.connected
                || connected.as_ref().is_some_and(|active| active.ssid == ssid),
            ssid,
            saved,
            secured: raw.secured,
            signal: raw.signal.map(|signal| signal.min(100) as u8),
            profile,
        };
        if let Some(existing) = networks
            .iter_mut()
            .find(|network| network.ssid == next.ssid)
        {
            existing.connected |= next.connected;
            existing.saved |= next.saved;
            existing.secured |= next.secured;
            existing.signal = match (existing.signal, next.signal) {
                (Some(left), Some(right)) => Some(left.max(right)),
                (left, right) => left.or(right),
            };
            if existing.profile.is_none() {
                existing.profile = next.profile;
            }
        } else {
            networks.push(next);
        }
    }
    networks.sort_by(|left, right| {
        (
            !left.connected,
            !left.saved,
            std::cmp::Reverse(left.signal.unwrap_or(0)),
            &left.ssid,
        )
            .cmp(&(
                !right.connected,
                !right.saved,
                std::cmp::Reverse(right.signal.unwrap_or(0)),
                &right.ssid,
            ))
    });
    networks.truncate(MAX_WIFI_NETWORKS);
    WifiSnapshot {
        available: true,
        connected,
        networks,
        reason,
    }
}

/// Map a Win32 WLAN error code to a human-readable reason.
#[must_use]
fn wlan_error(code: u32) -> String {
    match code {
        ERROR_ACCESS_DENIED => String::from("Access denied by Windows"),
        ERROR_SERVICE_NOT_ACTIVE => String::from("The Windows WLAN service is not running"),
        ERROR_SERVICE_DISABLED => String::from("The Windows WLAN service is disabled"),
        _ => {
            let error = std::io::Error::from_raw_os_error(code as i32);
            format!("Windows Wi-Fi error: {error}")
        }
    }
}

/// An open WLAN client handle, closed through `WlanCloseHandle` on drop.
struct WlanHandle {
    /// The non-null handle returned by `WlanOpenHandle`.
    handle: HANDLE,
}

impl WlanHandle {
    /// Open one WLAN client handle for the current worker thread.
    fn open() -> Result<Self, String> {
        let mut negotiated: u32 = 0;
        let mut handle: HANDLE = std::ptr::null_mut();
        // SAFETY: the output pointers are valid writable locals and no
        // preserved pointer is passed; a successful call returns an owned
        // handle that the guard closes on drop.
        let code = unsafe {
            WlanOpenHandle(
                WLAN_CLIENT_VERSION,
                std::ptr::null(),
                &mut negotiated,
                &mut handle,
            )
        };
        if code != ERROR_SUCCESS {
            return Err(wlan_error(code));
        }
        if handle.is_null() {
            return Err(String::from("Windows returned no WLAN client handle"));
        }
        Ok(Self { handle })
    }
}

impl Drop for WlanHandle {
    fn drop(&mut self) {
        // SAFETY: the handle came from a successful WlanOpenHandle and is
        // closed exactly once here.
        unsafe {
            WlanCloseHandle(self.handle, std::ptr::null());
        }
    }
}

/// A WLAN API allocation freed through `WlanFreeMemory` on drop.
struct WlanMemory<T> {
    /// Non-null pointer returned by a WLAN enumeration or query call.
    pointer: *mut T,
}

impl<T> WlanMemory<T> {
    /// Wrap a raw WLAN allocation, returning `None` for a null pointer.
    fn from_raw(pointer: *mut T) -> Option<Self> {
        (!pointer.is_null()).then_some(Self { pointer })
    }

    /// Borrow the allocated value for as long as this guard lives.
    fn as_ref(&self) -> &T {
        // SAFETY: the pointer came from a non-null WLAN API allocation of `T`
        // and is freed only when this guard drops.
        unsafe { &*self.pointer }
    }
}

impl<T> Drop for WlanMemory<T> {
    fn drop(&mut self) {
        // SAFETY: WlanFreeMemory releases buffers returned by the WLAN API;
        // this pointer was returned by one such call and is freed once.
        unsafe {
            WlanFreeMemory(self.pointer.cast());
        }
    }
}

/// Decode one fixed `[u16; N]` wide buffer up to its first NUL.
fn fixed_wide_to_string(buffer: &[u16]) -> String {
    let length = buffer
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..length])
}

/// Decode one raw `DOT11_SSID` as lossy UTF-8.
fn ssid_from_dot11(ssid: &DOT11_SSID) -> String {
    let length = (ssid.uSSIDLength as usize).min(ssid.ucSSID.len());
    String::from_utf8_lossy(&ssid.ucSSID[..length]).into_owned()
}

/// Read the first interface GUID, or report that no adapter was found.
fn first_interface(handle: HANDLE) -> Result<windows_sys::core::GUID, String> {
    let mut list_pointer: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
    // SAFETY: `list_pointer` is a valid output pointer; on success the API
    // allocates a list the guard frees through WlanFreeMemory.
    let code = unsafe { WlanEnumInterfaces(handle, std::ptr::null(), &mut list_pointer) };
    if code != ERROR_SUCCESS {
        return Err(wlan_error(code));
    }
    let Some(list) = WlanMemory::from_raw(list_pointer) else {
        return Err(String::from("Windows returned no WLAN interface list"));
    };
    let list = list.as_ref();
    if list.dwNumberOfItems == 0 {
        return Err(String::from("No Wi-Fi adapter was found"));
    }
    let entry = std::ptr::addr_of!(list.InterfaceInfo).cast::<WLAN_INTERFACE_INFO>();
    // SAFETY: `dwNumberOfItems` is non-zero, so element zero of the list's
    // trailing flexible array is inside the allocation.
    let interface = unsafe { &*entry };
    Ok(interface.InterfaceGuid)
}

/// Read the bounded list of saved profile names for one interface.
fn read_profiles(
    handle: HANDLE,
    interface: &windows_sys::core::GUID,
) -> Result<Vec<String>, String> {
    let mut list_pointer: *mut WLAN_PROFILE_INFO_LIST = std::ptr::null_mut();
    // SAFETY: `interface` is a valid GUID and `list_pointer` a valid output
    // pointer; the returned allocation is owned by the guard.
    let code =
        unsafe { WlanGetProfileList(handle, interface, std::ptr::null(), &mut list_pointer) };
    if code != ERROR_SUCCESS {
        return Err(wlan_error(code));
    }
    let Some(list) = WlanMemory::from_raw(list_pointer) else {
        return Ok(Vec::new());
    };
    let list = list.as_ref();
    let count = (list.dwNumberOfItems as usize).min(MAX_PROFILE_ENTRIES);
    let base = std::ptr::addr_of!(list.ProfileInfo).cast::<WLAN_PROFILE_INFO>();
    let mut profiles = Vec::with_capacity(count.min(MAX_WIFI_NETWORKS));
    for index in 0..count {
        // SAFETY: `index` is less than the bounded item count and the list
        // allocation stays alive behind `list` for this loop.
        let info = unsafe { &*base.add(index) };
        let name = fixed_wide_to_string(&info.strProfileName);
        let name = sanitize_text(&name, MAX_PROFILE_CHARS);
        if !name.is_empty() {
            profiles.push(name);
        }
    }
    Ok(profiles)
}

/// Read the active connection, or `None` when the interface is disconnected.
fn query_connection(
    handle: HANDLE,
    interface: &windows_sys::core::GUID,
) -> Result<Option<WifiConnection>, String> {
    let mut data: *mut core::ffi::c_void = std::ptr::null_mut();
    let mut data_size: u32 = 0;
    let mut value_type: i32 = 0;
    // SAFETY: all output pointers are valid locals; on success the API
    // allocates a buffer guarded and freed through WlanFreeMemory.
    let code = unsafe {
        WlanQueryInterface(
            handle,
            interface,
            wlan_intf_opcode_current_connection,
            std::ptr::null(),
            &mut data_size,
            &mut data,
            &mut value_type,
        )
    };
    if code == ERROR_INVALID_STATE || code == ERROR_NOT_FOUND {
        return Ok(None);
    }
    if code != ERROR_SUCCESS {
        return Err(wlan_error(code));
    }
    let buffer = WlanMemory::from_raw(data.cast::<WLAN_CONNECTION_ATTRIBUTES>());
    if (data_size as usize) < size_of::<WLAN_CONNECTION_ATTRIBUTES>() {
        // The guard above frees a successful allocation before this error
        // returns, so the short-record path never leaks WLAN memory.
        return Err(String::from(
            "Windows returned a short WLAN connection record",
        ));
    }
    let Some(buffer) = buffer else {
        return Ok(None);
    };
    let attributes = buffer.as_ref();
    if attributes.isState != wlan_interface_state_connected {
        return Ok(None);
    }
    let raw_ssid = ssid_from_dot11(&attributes.wlanAssociationAttributes.dot11Ssid);
    let ssid = sanitize_text(&raw_ssid, MAX_SSID_CHARS);
    if ssid.is_empty() {
        return Ok(None);
    }
    let signal = Some(
        attributes
            .wlanAssociationAttributes
            .wlanSignalQuality
            .min(100) as u8,
    );
    Ok(Some(WifiConnection { ssid, signal }))
}

/// Read available network rows for one interface, bounded before dedupe.
fn read_available_networks(
    handle: HANDLE,
    interface: &windows_sys::core::GUID,
) -> Result<Vec<RawNetwork>, String> {
    let mut list_pointer: *mut WLAN_AVAILABLE_NETWORK_LIST = std::ptr::null_mut();
    // SAFETY: `interface` is a valid GUID and `list_pointer` a valid output
    // pointer; flags 0 requests the visible network list.
    let code = unsafe {
        WlanGetAvailableNetworkList(handle, interface, 0, std::ptr::null(), &mut list_pointer)
    };
    if code != ERROR_SUCCESS {
        return Err(wlan_error(code));
    }
    let Some(list) = WlanMemory::from_raw(list_pointer) else {
        return Ok(Vec::new());
    };
    let list = list.as_ref();
    let count = (list.dwNumberOfItems as usize).min(MAX_AVAILABLE_READ);
    let base = std::ptr::addr_of!(list.Network).cast::<WLAN_AVAILABLE_NETWORK>();
    let mut rows = Vec::with_capacity(count.min(MAX_WIFI_NETWORKS));
    for index in 0..count {
        // SAFETY: `index` is below the bounded item count and the list
        // allocation stays alive behind `list` for this loop.
        let network = unsafe { &*base.add(index) };
        let profile = sanitize_text(
            &fixed_wide_to_string(&network.strProfileName),
            MAX_PROFILE_CHARS,
        );
        rows.push(RawNetwork {
            ssid: ssid_from_dot11(&network.dot11Ssid),
            has_profile: (network.dwFlags & WLAN_AVAILABLE_NETWORK_HAS_PROFILE) != 0,
            secured: network.bSecurityEnabled != 0,
            connected: (network.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED) != 0,
            signal: Some(network.wlanSignalQuality),
            profile: (!profile.is_empty()).then_some(profile),
        });
    }
    Ok(rows)
}

/// Read the active connection and available networks through the WLAN API.
fn read_wifi() -> Result<WifiSnapshot, String> {
    let client = WlanHandle::open()?;
    let interface = first_interface(client.handle)?;
    let profiles = read_profiles(client.handle, &interface)?;
    let connected = query_connection(client.handle, &interface)?;
    let rows = read_available_networks(client.handle, &interface)?;
    Ok(build_snapshot(connected, &rows, &profiles, None))
}

/// Connect one saved profile on the first WLAN interface.
fn connect_profile(profile: &str) -> Result<(), String> {
    let client = WlanHandle::open()?;
    let interface = first_interface(client.handle)?;
    let mut wide: Vec<u16> = profile.encode_utf16().collect();
    wide.push(0);
    let parameters = WLAN_CONNECTION_PARAMETERS {
        wlanConnectionMode: wlan_connection_mode_profile,
        strProfile: wide.as_ptr(),
        pDot11Ssid: std::ptr::null_mut(),
        pDesiredBssidList: std::ptr::null_mut(),
        dot11BssType: dot11_BSS_type_any,
        dwFlags: 0,
    };
    // SAFETY: the client handle is open, the interface GUID came from the
    // interface list, and `wide` outlives the call while the other optional
    // pointers are null.
    let code = unsafe { WlanConnect(client.handle, &interface, &parameters, std::ptr::null()) };
    if code == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(wlan_error(code))
    }
}

/// Disconnect the active connection on the first WLAN interface.
fn disconnect_wifi() -> Result<(), String> {
    let client = WlanHandle::open()?;
    let interface = first_interface(client.handle)?;
    // SAFETY: the handle is open and the interface GUID came from the WLAN
    // interface list; no reserved pointer is passed.
    let code = unsafe { WlanDisconnect(client.handle, &interface, std::ptr::null()) };
    if code == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(wlan_error(code))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::time::Duration;

    fn saved(name: &str) -> String {
        String::from(name)
    }

    fn raw(
        ssid: &str,
        secured: bool,
        connected: bool,
        signal: Option<u32>,
        profile: Option<&str>,
        saved_profile: bool,
    ) -> RawNetwork {
        RawNetwork {
            ssid: String::from(ssid),
            has_profile: saved_profile,
            secured,
            connected,
            signal,
            profile: profile.map(String::from),
        }
    }

    fn network(
        ssid: &str,
        saved_flag: bool,
        secured: bool,
        connected: bool,
        signal: Option<u8>,
        profile: Option<&str>,
    ) -> WifiNetwork {
        WifiNetwork {
            ssid: String::from(ssid),
            saved: saved_flag,
            secured,
            connected,
            signal,
            profile: profile.map(String::from),
        }
    }

    #[test]
    fn sanitize_strips_controls_trims_and_bounds_values() {
        assert_eq!(sanitize_text("  Home\u{0007}Net\n ", 32), "HomeNet");
        assert_eq!(sanitize_text("   ", 32), "");
        let long = format!("{}\u{0001}", "a".repeat(80));
        assert_eq!(sanitize_text(&long, MAX_SSID_CHARS).len(), MAX_SSID_CHARS);
        assert_eq!(sanitize_text("Cafe Guest", 4), "Cafe");
    }

    #[test]
    fn snapshot_dedupes_caps_at_32_sorts_connected_first_and_sanitizes() {
        let mut rows = vec![
            raw(
                "Home\u{0007}Net",
                true,
                false,
                Some(70),
                Some("HomeNet"),
                true,
            ),
            raw("HomeNet", true, true, Some(88), Some("HomeNet"), true),
            raw("Office 5G", true, false, Some(60), Some("Office 5G"), true),
            raw(
                "Guest Open",
                false,
                false,
                Some(40),
                Some("Guest Open"),
                true,
            ),
            raw("Cafe Guest", false, false, Some(50), None, false),
            raw("Neighbour Secure", true, false, Some(25), None, false),
            raw("   ", false, false, Some(10), None, false),
        ];
        for index in 0..40 {
            rows.push(raw(
                &format!("Extra Network {index:02}"),
                true,
                false,
                Some(index),
                None,
                false,
            ));
        }
        let profiles = [saved("HomeNet"), saved("Office 5G"), saved("Guest Open")];
        let snapshot = build_snapshot(
            Some(WifiConnection {
                ssid: String::from("Home\u{0007}Net"),
                signal: Some(180),
            }),
            &rows,
            &profiles,
            None,
        );
        assert!(snapshot.available);
        assert_eq!(
            snapshot.connected,
            Some(WifiConnection {
                ssid: String::from("HomeNet"),
                signal: Some(100),
            })
        );
        assert_eq!(snapshot.networks.len(), MAX_WIFI_NETWORKS);
        assert_eq!(snapshot.networks[0].ssid, "HomeNet");
        assert!(snapshot.networks[0].connected);
        assert!(snapshot.networks[0].saved);
        assert!(snapshot.networks[0].secured);
        assert_eq!(snapshot.networks[0].signal, Some(88));
        assert_eq!(snapshot.networks[0].profile.as_deref(), Some("HomeNet"));
        let unique: std::collections::BTreeSet<&str> = snapshot
            .networks
            .iter()
            .map(|network| network.ssid.as_str())
            .collect();
        assert_eq!(unique.len(), snapshot.networks.len(), "deduped by SSID");
        assert!(
            snapshot
                .networks
                .iter()
                .all(|network| network.ssid != "   "),
            "blank SSIDs are dropped"
        );
        let guest = snapshot
            .networks
            .iter()
            .find(|network| network.ssid == "Guest Open")
            .expect("open saved network");
        assert!(guest.saved && !guest.secured, "open saved profile is saved");
        let cafe = snapshot
            .networks
            .iter()
            .find(|network| network.ssid == "Cafe Guest")
            .expect("open unsaved network");
        assert!(!cafe.saved && !cafe.secured && cafe.profile.is_none());
        let neighbour = snapshot
            .networks
            .iter()
            .find(|network| network.ssid == "Neighbour Secure")
            .expect("unsaved secured network");
        assert!(!neighbour.saved && neighbour.secured && neighbour.profile.is_none());
    }

    #[test]
    fn connect_plan_allows_saved_open_and_secured_but_never_unsaved() {
        let snapshot = WifiSnapshot {
            available: true,
            connected: None,
            networks: vec![
                network("HomeNet", true, true, false, Some(80), Some("HomeNet")),
                network(
                    "Guest Open",
                    true,
                    false,
                    false,
                    Some(50),
                    Some("Guest Open"),
                ),
                network("Office 5G", true, true, false, Some(60), Some("Office 5G")),
                network("Neighbour Secure", false, true, false, Some(20), None),
                network("Cafe Guest", false, false, false, Some(40), None),
            ],
            reason: None,
        };
        assert_eq!(
            plan_connect(&snapshot, "HomeNet"),
            Ok(String::from("HomeNet"))
        );
        assert_eq!(
            plan_connect(&snapshot, "Guest Open"),
            Ok(String::from("Guest Open")),
            "open-saved profile is allowed"
        );
        assert_eq!(
            plan_connect(&snapshot, "Office 5G"),
            Ok(String::from("Office 5G"))
        );
        assert!(
            plan_connect(&snapshot, "Neighbour Secure").is_err(),
            "unsaved secured never connects"
        );
        assert!(plan_connect(&snapshot, "Cafe Guest").is_err());
        assert!(plan_connect(&snapshot, "  ").is_err());
        assert!(plan_connect(&snapshot, "Unknown").is_err());
        let unavailable = WifiSnapshot::unavailable("Access denied by Windows");
        assert!(plan_connect(&unavailable, "HomeNet").is_err());
    }

    #[test]
    fn snapshot_constructors_are_honest() {
        let empty = WifiSnapshot::empty();
        assert!(!empty.available);
        assert!(empty.connected.is_none());
        assert!(empty.networks.is_empty());
        assert!(empty.reason.is_none());
        let off = WifiSnapshot::unavailable("Access denied by Windows");
        assert!(!off.available);
        assert_eq!(off.reason.as_deref(), Some("Access denied by Windows"));
    }

    #[derive(Debug)]
    struct FakeBackend {
        reads: VecDeque<Result<WifiSnapshot, String>>,
        connects: Vec<String>,
        disconnects: usize,
        connect_error: Option<String>,
        disconnect_error: Option<String>,
        queued_commands: Option<Sender<WifiCommand>>,
    }

    impl FakeBackend {
        fn new(reads: Vec<Result<WifiSnapshot, String>>) -> Self {
            Self {
                reads: reads.into(),
                connects: Vec::new(),
                disconnects: 0,
                connect_error: None,
                disconnect_error: None,
                queued_commands: None,
            }
        }
    }

    impl WlanBackend for FakeBackend {
        fn read(&mut self) -> Result<WifiSnapshot, String> {
            if let Some(sender) = self.queued_commands.take() {
                // Simulate a user refresh arriving while this read is in flight.
                let _ = sender.send(WifiCommand::Refresh);
            }
            self.reads
                .pop_front()
                .unwrap_or_else(|| Err(String::from("no fake read queued")))
        }

        fn connect_saved(&mut self, profile: &str) -> Result<(), String> {
            self.connects.push(String::from(profile));
            match &self.connect_error {
                Some(reason) => Err(reason.clone()),
                None => Ok(()),
            }
        }

        fn disconnect(&mut self) -> Result<(), String> {
            self.disconnects += 1;
            match &self.disconnect_error {
                Some(reason) => Err(reason.clone()),
                None => Ok(()),
            }
        }
    }

    type Worker = (
        Sender<WifiCommand>,
        Receiver<WifiSnapshot>,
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

    /// A readable snapshot with the standard mixed network fixture.
    fn readable() -> WifiSnapshot {
        build_snapshot(
            None,
            &[
                raw("HomeNet", true, false, Some(80), Some("HomeNet"), true),
                raw(
                    "Guest Open",
                    false,
                    false,
                    Some(50),
                    Some("Guest Open"),
                    true,
                ),
                raw("Neighbour Secure", true, false, Some(20), None, false),
            ],
            &[saved("HomeNet"), saved("Guest Open")],
            None,
        )
    }

    #[test]
    fn worker_refresh_reports_available_unavailable_and_ignores_late_response() {
        let expected = readable();
        let (tx, rx, handle) = spawn_fake_worker(FakeBackend::new(vec![
            Ok(expected.clone()),
            Err(String::from("Access denied by Windows")),
        ]));
        tx.send(WifiCommand::Refresh).expect("queue refresh");
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).expect("snapshot"),
            expected
        );
        tx.send(WifiCommand::Refresh).expect("queue refresh");
        let unavailable = rx.recv_timeout(Duration::from_secs(2)).expect("snapshot");
        assert!(!unavailable.available);
        assert_eq!(
            unavailable.reason.as_deref(),
            Some("Access denied by Windows")
        );
        drop(tx);
        handle.join().expect("worker stops on channel close");

        let stale = readable();
        let fresh = WifiSnapshot::unavailable("fresh");
        let (command_tx, command_rx) = mpsc::channel();
        let (snapshot_tx, snapshot_rx) = mpsc::channel();
        let mut backend = FakeBackend::new(vec![Ok(stale), Ok(readable())]);
        backend.queued_commands = Some(command_tx.clone());
        let handle = std::thread::spawn(move || run_worker(command_rx, snapshot_tx, backend));
        command_tx
            .send(WifiCommand::Refresh)
            .expect("queue refresh");
        let answered = snapshot_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("fresh snapshot");
        assert_eq!(answered, readable());
        assert!(
            snapshot_rx.try_recv().is_err(),
            "the superseded generation never reaches the shell"
        );
        assert!(!is_current(1, 2));
        assert!(is_current(2, 2));
        assert_ne!(fresh, answered);
        drop(command_tx);
        handle.join().expect("worker stops on channel close");
    }

    #[test]
    fn worker_connects_only_saved_profiles_and_never_unsaved_secured() {
        let before = readable();
        let after = build_snapshot(
            Some(WifiConnection {
                ssid: String::from("Guest Open"),
                signal: Some(66),
            }),
            &[
                raw("HomeNet", true, false, Some(80), Some("HomeNet"), true),
                raw(
                    "Guest Open",
                    false,
                    false,
                    Some(50),
                    Some("Guest Open"),
                    true,
                ),
                raw("Neighbour Secure", true, false, Some(20), None, false),
            ],
            &[saved("HomeNet"), saved("Guest Open")],
            None,
        );
        let (command_tx, command_rx) = mpsc::channel();
        let (snapshot_tx, snapshot_rx) = mpsc::channel();
        let (recorded_tx, recorded_rx) = mpsc::channel();
        let backend = RecordingBackend {
            reads: [Ok(before.clone()), Ok(after.clone()), Ok(before)].into(),
            recorded: recorded_tx,
            connect_error: None,
            disconnect_error: None,
        };
        let handle = std::thread::spawn(move || run_worker(command_rx, snapshot_tx, backend));
        command_tx
            .send(WifiCommand::ConnectSaved {
                profile: String::from("Guest Open"),
            })
            .expect("queue connect");
        assert_eq!(
            snapshot_rx
                .recv_timeout(Duration::from_secs(2))
                .expect("snapshot"),
            after,
            "open-saved profile connects and reports the new connection"
        );
        assert_eq!(
            recorded_rx.recv_timeout(Duration::from_secs(2)),
            Ok(Recorded::Connect(String::from("Guest Open")))
        );
        command_tx
            .send(WifiCommand::ConnectSaved {
                profile: String::from("Neighbour Secure"),
            })
            .expect("queue unsaved connect");
        let refused = snapshot_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("snapshot");
        assert!(refused.available, "the readable list stays visible");
        assert!(
            refused
                .reason
                .as_deref()
                .is_some_and(|reason| reason.contains("not saved")),
            "unsaved secured carries a reason: {:?}",
            refused.reason
        );
        assert!(
            recorded_rx.try_recv().is_err(),
            "unsaved secured never reaches WlanConnect"
        );
        drop(command_tx);
        handle.join().expect("worker stops on channel close");
    }

    #[test]
    fn worker_records_exact_profile_for_saved_connect_and_disconnect() {
        let (tx, rx, handle) = spawn_fake_worker(FakeBackend::new(vec![
            Ok(readable()),
            Ok(readable()),
            Ok(readable()),
        ]));
        tx.send(WifiCommand::ConnectSaved {
            profile: String::from("HomeNet"),
        })
        .expect("queue connect");
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).expect("snapshot"),
            readable()
        );
        tx.send(WifiCommand::Disconnect).expect("queue disconnect");
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).expect("snapshot"),
            readable()
        );
        drop(tx);
        handle.join().expect("worker stops on channel close");
    }

    #[derive(Debug, PartialEq, Eq)]
    enum Recorded {
        Connect(String),
        Disconnect,
    }

    struct RecordingBackend {
        reads: VecDeque<Result<WifiSnapshot, String>>,
        recorded: Sender<Recorded>,
        connect_error: Option<String>,
        disconnect_error: Option<String>,
    }

    impl WlanBackend for RecordingBackend {
        fn read(&mut self) -> Result<WifiSnapshot, String> {
            self.reads
                .pop_front()
                .unwrap_or_else(|| Err(String::from("no fake read queued")))
        }

        fn connect_saved(&mut self, profile: &str) -> Result<(), String> {
            let _ = self.recorded.send(Recorded::Connect(String::from(profile)));
            match &self.connect_error {
                Some(reason) => Err(reason.clone()),
                None => Ok(()),
            }
        }

        fn disconnect(&mut self) -> Result<(), String> {
            let _ = self.recorded.send(Recorded::Disconnect);
            match &self.disconnect_error {
                Some(reason) => Err(reason.clone()),
                None => Ok(()),
            }
        }
    }

    #[test]
    fn fake_backend_path_records_connect_failure_and_disconnect_through_worker() {
        let (command_tx, command_rx) = mpsc::channel();
        let (snapshot_tx, snapshot_rx) = mpsc::channel();
        let (recorded_tx, recorded_rx) = mpsc::channel();
        let backend = RecordingBackend {
            reads: [Ok(readable()), Ok(readable()), Ok(readable())].into(),
            recorded: recorded_tx,
            connect_error: Some(String::from("profile is invalid")),
            disconnect_error: Some(String::from("not connected")),
        };
        let handle = std::thread::spawn(move || run_worker(command_rx, snapshot_tx, backend));
        command_tx
            .send(WifiCommand::ConnectSaved {
                profile: String::from("HomeNet"),
            })
            .expect("queue connect");
        let failed = snapshot_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("snapshot");
        assert!(failed.available);
        assert!(
            failed
                .reason
                .as_deref()
                .is_some_and(|reason| reason.contains("profile is invalid")),
            "connect failure becomes a reason: {:?}",
            failed.reason
        );
        assert_eq!(
            recorded_rx.recv_timeout(Duration::from_secs(2)),
            Ok(Recorded::Connect(String::from("HomeNet")))
        );
        command_tx
            .send(WifiCommand::Disconnect)
            .expect("queue disconnect");
        let disconnected = snapshot_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("snapshot");
        assert!(disconnected.available);
        assert!(
            disconnected
                .reason
                .as_deref()
                .is_some_and(|reason| reason.contains("not connected"))
        );
        assert_eq!(
            recorded_rx.recv_timeout(Duration::from_secs(2)),
            Ok(Recorded::Disconnect)
        );
        drop(command_tx);
        handle.join().expect("worker stops on channel close");
    }

    #[test]
    fn worker_rejects_unsaved_connect_without_reading_or_calling_connect() {
        // Only one read is queued: an allowed connect would need a second read
        // for the resulting state, so a completed answer proves the refusal
        // returned the plan error before calling `connect_saved`.
        let (tx, rx, handle) = spawn_fake_worker(FakeBackend::new(vec![Ok(readable())]));
        tx.send(WifiCommand::ConnectSaved {
            profile: String::from("Neighbour Secure"),
        })
        .expect("queue connect");
        let answer = rx.recv_timeout(Duration::from_secs(2)).expect("snapshot");
        assert!(answer.available);
        assert!(
            answer
                .reason
                .as_deref()
                .is_some_and(|reason| reason.contains("not saved"))
        );
        drop(tx);
        handle.join().expect("worker stops on channel close");
    }

    #[test]
    fn error_display_and_worker_stop_when_snapshot_channel_closes() {
        assert!(WifiError::Spawn.to_string().contains("thread"));
        assert!(
            WifiError::Runtime(String::from("denied"))
                .to_string()
                .contains("denied")
        );
        assert!(wlan_error(ERROR_ACCESS_DENIED).contains("Access denied"));
        assert!(wlan_error(ERROR_INVALID_STATE).contains("Windows Wi-Fi error"));
        let (tx, rx, handle) = spawn_fake_worker(FakeBackend::new(vec![Ok(readable())]));
        drop(rx);
        tx.send(WifiCommand::Refresh).expect("worker still running");
        drop(tx);
        handle
            .join()
            .expect("closed snapshot channel stops the worker");
    }
}
