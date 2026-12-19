//! Production WLAN backend: multi-interface probe, radio check, scan, profile
//! XML writes, forget/disconnect and the open-only notification watcher.
//!
//! Every call runs on the Wi-Fi worker thread. A fresh WLAN client handle is
//! opened per operation, except the open-only notification watcher which keeps
//! its handle and callback context alive until unregistered or dropped. All
//! allocations are freed through `WlanFreeMemory` by the RAII guard, list reads
//! are bounded before copying and no error string ever contains profile XML or a
//! password.

use std::mem::size_of;
use std::ptr;

use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_INVALID_STATE, ERROR_NOT_FOUND, ERROR_SERVICE_DISABLED,
    ERROR_SERVICE_NOT_ACTIVE, ERROR_SUCCESS, HANDLE,
};
use windows_sys::Win32::NetworkManagement::WiFi::{
    DOT11_SSID, L2_NOTIFICATION_DATA, WLAN_AVAILABLE_NETWORK, WLAN_AVAILABLE_NETWORK_CONNECTED,
    WLAN_AVAILABLE_NETWORK_HAS_PROFILE, WLAN_AVAILABLE_NETWORK_LIST, WLAN_CONNECTION_ATTRIBUTES,
    WLAN_CONNECTION_PARAMETERS, WLAN_INTERFACE_INFO, WLAN_INTERFACE_INFO_LIST,
    WLAN_NOTIFICATION_SOURCE_ACM, WLAN_NOTIFICATION_SOURCE_MSM, WLAN_NOTIFICATION_SOURCE_NONE,
    WLAN_PROFILE_INFO, WLAN_PROFILE_INFO_LIST, WLAN_PROFILE_USER, WLAN_RADIO_STATE,
    WlanCloseHandle, WlanConnect, WlanDeleteProfile, WlanDisconnect, WlanEnumInterfaces,
    WlanFreeMemory, WlanGetAvailableNetworkList, WlanGetProfileList, WlanOpenHandle,
    WlanQueryInterface, WlanRegisterNotification, WlanScan, WlanSetProfile, dot11_BSS_type_any,
    wlan_connection_mode_discovery_unsecure, wlan_connection_mode_profile,
    wlan_interface_state_connected, wlan_intf_opcode_current_connection,
    wlan_intf_opcode_radio_state,
};

use super::model::{
    MAX_AVAILABLE_READ, MAX_INTERFACES, MAX_PROFILE_CHARS, MAX_PROFILE_ENTRIES, MAX_SSID_CHARS,
    RawConnection, RawNetwork, build_snapshot, classify_security, radio_is_off, sanitize_reason,
    sanitize_text, select_interface,
};
use super::worker::{NotifySink, ProfileScope, WlanBackend};
use super::{WifiIssue, WifiSnapshot};

/// WLAN client API version passed to `WlanOpenHandle` (Windows Vista or later).
const WLAN_CLIENT_VERSION: u32 = 2;
/// `WlanRegisterNotification` ignore-duplicate flag (TRUE).
const IGNORE_DUPLICATE_NOTIFICATIONS: i32 = 1;

/// The production backend, constructed inside the worker thread.
#[derive(Default)]
pub(super) struct RealBackend {
    /// Open-only watcher registration and its callback context.
    watch: Option<WatchRegistration>,
}

/// One live `WlanRegisterNotification` registration.
struct WatchRegistration {
    /// WLAN client handle kept open for the registration lifetime.
    handle: WlanHandle,
    /// Heap-allocated `NotifySink` passed as the callback context.
    context: *mut NotifySink,
}

impl Drop for RealBackend {
    fn drop(&mut self) {
        self.stop_watching();
    }
}

impl RealBackend {
    /// Unregister the watcher and free its callback context.
    fn stop_watching(&mut self) {
        let Some(registration) = self.watch.take() else {
            return;
        };
        let mut previous: u32 = 0;
        // SAFETY: the handle is open; SOURCE_NONE with a null callback
        // unregisters every notification callback for this handle.
        let unregistered = unsafe {
            WlanRegisterNotification(
                registration.handle.handle,
                WLAN_NOTIFICATION_SOURCE_NONE,
                IGNORE_DUPLICATE_NOTIFICATIONS,
                None,
                ptr::null(),
                ptr::null(),
                &mut previous,
            )
        } == ERROR_SUCCESS;
        // Close the client handle before releasing the callback context so a
        // failed unregister still quiesces callbacks through handle teardown.
        drop(registration.handle);
        if unregistered {
            // SAFETY: the context came from `Box::into_raw` in `set_watching`,
            // the registration succeeded, and the callback is unregistered
            // (and the handle closed) before this single free. A failed
            // unregister deliberately leaks the context instead of risking a
            // callback use-after-free.
            drop(unsafe { Box::from_raw(registration.context) });
        }
    }
}

/// The notification callback: wake the worker once per OS event.
unsafe extern "system" fn wlan_notify_callback(
    _data: *mut L2_NOTIFICATION_DATA,
    context: *mut core::ffi::c_void,
) {
    if context.is_null() {
        return;
    }
    // SAFETY: the context pointer is the live `Box<NotifySink>` registered
    // with `WlanRegisterNotification` for as long as callbacks can fire.
    let sink = unsafe { &*context.cast::<NotifySink>() };
    sink.notify();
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

/// Map a WLAN error code to one explicit issue.
fn issue_from_code(code: u32) -> WifiIssue {
    match code {
        ERROR_ACCESS_DENIED => WifiIssue::AccessDenied,
        ERROR_SERVICE_NOT_ACTIVE => WifiIssue::ServiceStopped,
        ERROR_SERVICE_DISABLED => WifiIssue::ServiceDisabled,
        _ => WifiIssue::Other(sanitize_reason(&wlan_error(code))),
    }
}

/// Map a scan error to the scan-specific issue (permission and service errors keep their copy).
fn scan_issue(code: u32) -> WifiIssue {
    match code {
        ERROR_ACCESS_DENIED | ERROR_SERVICE_NOT_ACTIVE | ERROR_SERVICE_DISABLED => {
            issue_from_code(code)
        }
        _ => WifiIssue::ScanFailed,
    }
}

/// Format one typed issue as a backend error string without secret material.
fn issue_message(issue: WifiIssue) -> String {
    format!("{} {}", issue.title(), issue.detail())
}

/// An open WLAN client handle, closed through `WlanCloseHandle` on drop.
struct WlanHandle {
    /// The non-null handle returned by `WlanOpenHandle`.
    handle: HANDLE,
}

impl WlanHandle {
    /// Open one WLAN client handle for the current worker thread.
    fn open() -> Result<Self, WifiIssue> {
        let mut negotiated: u32 = 0;
        let mut handle: HANDLE = ptr::null_mut();
        // SAFETY: the output pointers are valid writable locals and no
        // preserved pointer is passed; a successful call returns an owned
        // handle that the guard closes on drop.
        let code = unsafe {
            WlanOpenHandle(
                WLAN_CLIENT_VERSION,
                ptr::null(),
                &mut negotiated,
                &mut handle,
            )
        };
        if code != ERROR_SUCCESS {
            return Err(issue_from_code(code));
        }
        if handle.is_null() {
            return Err(WifiIssue::Other(String::from(
                "Windows returned no WLAN client handle",
            )));
        }
        Ok(Self { handle })
    }
}

impl Drop for WlanHandle {
    fn drop(&mut self) {
        // SAFETY: the handle came from a successful WlanOpenHandle and is
        // closed exactly once here.
        unsafe {
            WlanCloseHandle(self.handle, ptr::null());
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

/// Encode one string as a NUL-terminated UTF-16 buffer.
fn wide(text: &str) -> Vec<u16> {
    let mut units: Vec<u16> = text.encode_utf16().collect();
    units.push(0);
    units
}

/// Overwrite and clear a UTF-16 buffer that held a profile with a passphrase.
///
/// Volatile writes and a fence keep the zeroing from being optimized away
/// before the buffer capacity is reused or freed.
pub(super) fn wipe_wide(units: &mut Vec<u16>) {
    let capacity = units.capacity();
    let pointer = units.as_mut_ptr();
    for index in 0..capacity {
        // SAFETY: `index` is inside the allocation's capacity, the pointer is
        // aligned for u16, and a volatile zero write does not read the old
        // value (initialized or spare capacity) before clearing the length.
        unsafe {
            ptr::write_volatile(pointer.add(index), 0);
        }
    }
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
    units.clear();
}

/// Pick the best WLAN interface, preferring connected/associated then non-disabled.
fn select_interface_guid(handle: HANDLE) -> Result<windows_sys::core::GUID, WifiIssue> {
    let mut list_pointer: *mut WLAN_INTERFACE_INFO_LIST = ptr::null_mut();
    // SAFETY: `list_pointer` is a valid output pointer; on success the API
    // allocates a list the guard frees through WlanFreeMemory.
    let code = unsafe { WlanEnumInterfaces(handle, ptr::null(), &mut list_pointer) };
    if code != ERROR_SUCCESS {
        return Err(issue_from_code(code));
    }
    let Some(list) = WlanMemory::from_raw(list_pointer) else {
        return Err(WifiIssue::NoAdapter);
    };
    let list = list.as_ref();
    let count = (list.dwNumberOfItems as usize).min(MAX_INTERFACES);
    if count == 0 {
        return Err(WifiIssue::NoAdapter);
    }
    let base = ptr::addr_of!(list.InterfaceInfo).cast::<WLAN_INTERFACE_INFO>();
    let mut states = Vec::with_capacity(count);
    let mut guids = Vec::with_capacity(count);
    for index in 0..count {
        // SAFETY: `index` is below the bounded item count and the list
        // allocation stays alive behind `list` for this loop.
        let info = unsafe { &*base.add(index) };
        states.push(info.isState);
        guids.push(info.InterfaceGuid);
    }
    let index = select_interface(&states).ok_or(WifiIssue::NoAdapter)?;
    Ok(guids[index])
}

/// Open a client handle and pick the interface for one operation.
fn open_interface() -> Result<(WlanHandle, windows_sys::core::GUID), WifiIssue> {
    let client = WlanHandle::open()?;
    let interface = select_interface_guid(client.handle)?;
    Ok((client, interface))
}

/// Whether the selected interface's radio state reports every PHY off.
///
/// Best effort: a radio-state query failure does not fabricate "off"; the
/// available list read reports the real failure.
fn radio_off(handle: HANDLE, interface: &windows_sys::core::GUID) -> bool {
    let mut data: *mut core::ffi::c_void = ptr::null_mut();
    let mut data_size: u32 = 0;
    let mut value_type: i32 = 0;
    // SAFETY: all output pointers are valid locals; on success the API
    // allocates a buffer guarded and freed through WlanFreeMemory.
    let code = unsafe {
        WlanQueryInterface(
            handle,
            interface,
            wlan_intf_opcode_radio_state,
            ptr::null(),
            &mut data_size,
            &mut data,
            &mut value_type,
        )
    };
    if code != ERROR_SUCCESS {
        return false;
    }
    let Some(buffer) = WlanMemory::from_raw(data.cast::<WLAN_RADIO_STATE>()) else {
        return false;
    };
    if (data_size as usize) < size_of::<WLAN_RADIO_STATE>() {
        return false;
    }
    let radio = buffer.as_ref();
    let count = (radio.dwNumberOfPhys as usize).min(radio.PhyRadioState.len());
    let phys: Vec<(i32, i32)> = radio.PhyRadioState[..count]
        .iter()
        .map(|phy| (phy.dot11SoftwareRadioState, phy.dot11HardwareRadioState))
        .collect();
    radio_is_off(&phys)
}

/// Read the bounded list of saved profile names for one interface.
fn read_profiles(
    handle: HANDLE,
    interface: &windows_sys::core::GUID,
) -> Result<Vec<String>, WifiIssue> {
    let mut list_pointer: *mut WLAN_PROFILE_INFO_LIST = ptr::null_mut();
    // SAFETY: `interface` is a valid GUID and `list_pointer` a valid output
    // pointer; the returned allocation is owned by the guard.
    let code = unsafe { WlanGetProfileList(handle, interface, ptr::null(), &mut list_pointer) };
    if code != ERROR_SUCCESS {
        return Err(issue_from_code(code));
    }
    let Some(list) = WlanMemory::from_raw(list_pointer) else {
        return Ok(Vec::new());
    };
    let list = list.as_ref();
    let count = (list.dwNumberOfItems as usize).min(MAX_PROFILE_ENTRIES);
    let base = ptr::addr_of!(list.ProfileInfo).cast::<WLAN_PROFILE_INFO>();
    let mut profiles = Vec::with_capacity(count.min(super::MAX_WIFI_NETWORKS));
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
) -> Result<Option<RawConnection>, WifiIssue> {
    let mut data: *mut core::ffi::c_void = ptr::null_mut();
    let mut data_size: u32 = 0;
    let mut value_type: i32 = 0;
    // SAFETY: all output pointers are valid locals; on success the API
    // allocates a buffer guarded and freed through WlanFreeMemory.
    let code = unsafe {
        WlanQueryInterface(
            handle,
            interface,
            wlan_intf_opcode_current_connection,
            ptr::null(),
            &mut data_size,
            &mut data,
            &mut value_type,
        )
    };
    if code == ERROR_INVALID_STATE || code == ERROR_NOT_FOUND {
        return Ok(None);
    }
    if code != ERROR_SUCCESS {
        return Err(issue_from_code(code));
    }
    let buffer = WlanMemory::from_raw(data.cast::<WLAN_CONNECTION_ATTRIBUTES>());
    if (data_size as usize) < size_of::<WLAN_CONNECTION_ATTRIBUTES>() {
        // The guard above frees a successful allocation before this error
        // returns, so the short-record path never leaks WLAN memory.
        return Err(WifiIssue::Other(String::from(
            "Windows returned a short WLAN connection record",
        )));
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
    let profile_name = sanitize_text(
        &fixed_wide_to_string(&attributes.strProfileName),
        MAX_PROFILE_CHARS,
    );
    let profile = (!profile_name.is_empty()).then_some(profile_name);
    let security = attributes.wlanSecurityAttributes;
    Ok(Some(RawConnection {
        ssid,
        signal,
        profile,
        security: classify_security(security.bSecurityEnabled != 0, security.dot11AuthAlgorithm),
    }))
}

/// Read available network rows for one interface, bounded before the merge.
fn read_available_networks(
    handle: HANDLE,
    interface: &windows_sys::core::GUID,
) -> Result<Vec<RawNetwork>, WifiIssue> {
    let mut list_pointer: *mut WLAN_AVAILABLE_NETWORK_LIST = ptr::null_mut();
    // SAFETY: `interface` is a valid GUID and `list_pointer` a valid output
    // pointer; flags 0 requests the visible network list.
    let code = unsafe {
        WlanGetAvailableNetworkList(handle, interface, 0, ptr::null(), &mut list_pointer)
    };
    if code != ERROR_SUCCESS {
        return Err(issue_from_code(code));
    }
    let Some(list) = WlanMemory::from_raw(list_pointer) else {
        return Ok(Vec::new());
    };
    let list = list.as_ref();
    let count = (list.dwNumberOfItems as usize).min(MAX_AVAILABLE_READ);
    let base = ptr::addr_of!(list.Network).cast::<WLAN_AVAILABLE_NETWORK>();
    let mut rows = Vec::with_capacity(count.min(super::MAX_WIFI_NETWORKS * 2));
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
            security: classify_security(
                network.bSecurityEnabled != 0,
                network.dot11DefaultAuthAlgorithm,
            ),
            connected: (network.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED) != 0,
            signal: Some(network.wlanSignalQuality),
            profile: (!profile.is_empty()).then_some(profile),
        });
    }
    Ok(rows)
}

/// Read the active connection and merged available list through the WLAN API.
fn read_wifi() -> Result<WifiSnapshot, WifiIssue> {
    let (client, interface) = open_interface()?;
    if radio_off(client.handle, &interface) {
        return Err(WifiIssue::RadioOff);
    }
    // The saved profile list is best effort: a failure never hides the
    // available list, and the row's own profile flag is used as the fallback.
    let (profiles, profiles_loaded) = match read_profiles(client.handle, &interface) {
        Ok(profiles) => (profiles, true),
        Err(_) => (Vec::new(), false),
    };
    let connection = query_connection(client.handle, &interface)?;
    let rows = read_available_networks(client.handle, &interface)?;
    Ok(build_snapshot(
        connection,
        &rows,
        &profiles,
        profiles_loaded,
        None,
    ))
}

/// Connect one profile in profile mode.
fn connect_by_profile(profile: &str) -> Result<(), String> {
    let (client, interface) = open_interface().map_err(issue_message)?;
    let profile = wide(profile);
    let parameters = WLAN_CONNECTION_PARAMETERS {
        wlanConnectionMode: wlan_connection_mode_profile,
        strProfile: profile.as_ptr(),
        pDot11Ssid: ptr::null_mut(),
        pDesiredBssidList: ptr::null_mut(),
        dot11BssType: dot11_BSS_type_any,
        dwFlags: 0,
    };
    // SAFETY: the client handle is open, the interface GUID came from the
    // interface list, and `profile` outlives the call while the other optional
    // pointers are null.
    let code = unsafe { WlanConnect(client.handle, &interface, &parameters, ptr::null()) };
    if code == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(wlan_error(code))
    }
}

/// Connect one open network in discovery-unsecure mode.
fn connect_open_ssid(ssid: &str) -> Result<(), String> {
    let (client, interface) = open_interface().map_err(issue_message)?;
    let mut target = DOT11_SSID::default();
    let bytes = ssid.as_bytes();
    let length = bytes.len().min(target.ucSSID.len());
    target.uSSIDLength = length as u32;
    target.ucSSID[..length].copy_from_slice(&bytes[..length]);
    let parameters = WLAN_CONNECTION_PARAMETERS {
        wlanConnectionMode: wlan_connection_mode_discovery_unsecure,
        strProfile: ptr::null(),
        pDot11Ssid: ptr::addr_of_mut!(target),
        pDesiredBssidList: ptr::null_mut(),
        dot11BssType: dot11_BSS_type_any,
        dwFlags: 0,
    };
    // SAFETY: the handle is open, the interface GUID came from the list, the
    // SSID buffer lives in `target` for the duration of the call and the
    // remaining optional pointers are null.
    let code = unsafe { WlanConnect(client.handle, &interface, &parameters, ptr::null()) };
    if code == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(wlan_error(code))
    }
}

/// Delete one profile by name.
fn delete_profile_impl(profile: &str) -> Result<(), String> {
    let (client, interface) = open_interface().map_err(issue_message)?;
    let profile = wide(profile);
    // SAFETY: the handle is open, the interface GUID came from the list and
    // the NUL-terminated profile buffer outlives the call.
    let code =
        unsafe { WlanDeleteProfile(client.handle, &interface, profile.as_ptr(), ptr::null()) };
    if code == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(wlan_error(code))
    }
}

/// Disconnect the active connection.
fn disconnect_impl() -> Result<(), String> {
    let (client, interface) = open_interface().map_err(issue_message)?;
    // SAFETY: the handle is open and the interface GUID came from the WLAN
    // interface list; no reserved pointer is passed.
    let code = unsafe { WlanDisconnect(client.handle, &interface, ptr::null()) };
    if code == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(wlan_error(code))
    }
}

impl WlanBackend for RealBackend {
    fn read(&mut self) -> Result<WifiSnapshot, WifiIssue> {
        read_wifi()
    }

    fn scan(&mut self) -> Result<(), WifiIssue> {
        let (client, interface) = open_interface()?;
        // SAFETY: the handle is open and the interface GUID came from the
        // list; null SSID/IE pointers request a wildcard scan.
        let code = unsafe {
            WlanScan(
                client.handle,
                &interface,
                ptr::null(),
                ptr::null(),
                ptr::null(),
            )
        };
        if code == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(scan_issue(code))
        }
    }

    fn read_connection(&mut self) -> Result<Option<String>, String> {
        let (client, interface) = open_interface().map_err(issue_message)?;
        let connection = query_connection(client.handle, &interface).map_err(issue_message)?;
        Ok(connection.map(|connection| connection.ssid))
    }

    fn connect_saved(&mut self, profile: &str) -> Result<(), String> {
        connect_by_profile(profile)
    }

    fn connect_open(&mut self, ssid: &str) -> Result<(), String> {
        connect_open_ssid(ssid)
    }

    fn set_profile(&mut self, xml: &str, scope: ProfileScope) -> Result<(), String> {
        let (client, interface) = open_interface().map_err(issue_message)?;
        let mut xml = wide(xml);
        let flags = match scope {
            ProfileScope::AllUsers => 0,
            ProfileScope::User => WLAN_PROFILE_USER,
        };
        let mut reason_code: u32 = 0;
        // SAFETY: the handle is open, the interface GUID came from the list,
        // `xml` is NUL-terminated and outlives the call, the optional security
        // descriptor is null and `reason_code` is a valid output pointer.
        let code = unsafe {
            WlanSetProfile(
                client.handle,
                &interface,
                flags,
                xml.as_ptr(),
                ptr::null(),
                0,
                ptr::null(),
                &mut reason_code,
            )
        };
        // The UTF-16 copy contains the passphrase for secured profiles; wipe it
        // before the call's result is handled.
        wipe_wide(&mut xml);
        if code == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(format!(
                "{} (profile reason {reason_code})",
                wlan_error(code)
            ))
        }
    }

    fn connect_profile(&mut self, profile: &str) -> Result<(), String> {
        connect_by_profile(profile)
    }

    fn delete_profile(&mut self, profile: &str) -> Result<(), String> {
        delete_profile_impl(profile)
    }

    fn disconnect(&mut self) -> Result<(), String> {
        disconnect_impl()
    }

    fn set_watching(&mut self, active: bool, sink: NotifySink) -> Result<(), String> {
        if !active {
            self.stop_watching();
            return Ok(());
        }
        if self.watch.is_some() {
            return Ok(());
        }
        let client = WlanHandle::open().map_err(issue_message)?;
        let context = Box::into_raw(Box::new(sink));
        let mut previous: u32 = 0;
        // WLAN ACM and MSM sources carry network, connection and radio-state
        // change notifications (wlan_notification_msm_radio_state_change).
        let sources = WLAN_NOTIFICATION_SOURCE_ACM | WLAN_NOTIFICATION_SOURCE_MSM;
        // SAFETY: the handle is open, the callback is a valid extern fn, the
        // context is a live heap allocation held in `self.watch` until it is
        // unregistered, and `previous` is a valid output pointer.
        let code = unsafe {
            WlanRegisterNotification(
                client.handle,
                sources,
                IGNORE_DUPLICATE_NOTIFICATIONS,
                Some(wlan_notify_callback),
                context.cast(),
                ptr::null(),
                &mut previous,
            )
        };
        if code != ERROR_SUCCESS {
            // SAFETY: the context allocation never became visible to the OS
            // callback because registration failed, so it is freed here once.
            drop(unsafe { Box::from_raw(context) });
            return Err(wlan_error(code));
        }
        self.watch = Some(WatchRegistration {
            handle: client,
            context,
        });
        Ok(())
    }
}
