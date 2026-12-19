//! WinRT PackageManager port for current-user Store/MSIX resolution and removal.
//!
//! The action worker thread enters a multithreaded WinRT apartment for each
//! call. Resolution enumerates the current user's packages in the catalog
//! family, skips framework/resource/bundle/own/system/protected records,
//! verifies the app-list AUMID and takes the live package full name. Removal
//! uses RemovePackageWithOptionsAsync with RemovalOptions::None only: the
//! current user, Medium IL, no all-users flag, no admin and no direct package
//! store filesystem access. Progress travels from WinRT through a bounded
//! channel into a coalesced callback while the worker joins the operation;
//! removal cannot be cancelled.
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::fmt::Write as _;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, SyncSender};

use windows::ApplicationModel::{Package, PackageSignatureKind};
use windows::Management::Deployment::{
    DeploymentProgress, DeploymentResult, PackageManager, RemovalOptions,
};
use windows::Win32::Foundation::{CloseHandle, E_NOINTERFACE, E_POINTER, HANDLE, S_OK};
use windows::Win32::Security::{
    GetLengthSid, GetTokenInformation, IsValidSid, SID, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};
use windows::core::{GUID, HRESULT, HSTRING, IUnknown, IUnknown_Vtbl, Interface, RuntimeType};

use super::plan::split_aumid;
use super::{MsixPackage, PackageLookup, resolve_msix_records};

/// Most current-user packages inspected for one family.
const MAX_PACKAGES_PER_FAMILY: usize = 32;
/// Most app-list entries inspected per package.
const MAX_APP_LIST_ENTRIES: usize = 32;
/// Longest package full name accepted, in characters.
const MAX_PACKAGE_FULL_NAME_CHARS: usize = 512;
/// Largest token user information buffer accepted, in bytes.
const MAX_TOKEN_USER_BYTES: u32 = 256;
/// Largest SID sub-authority count in the Windows SID format.
const MAX_SID_SUBAUTHORITIES: usize = 15;
/// Capacity of the bounded progress channel between WinRT and the worker.
const PROGRESS_CHANNEL_CAPACITY: usize = 8;

/// The WinRT multithreaded apartment guard for one worker call.
struct RuntimeGuard;

impl RuntimeGuard {
    /// Initialise the multithreaded apartment, or report failure by None.
    fn init() -> Option<Self> {
        // SAFETY: called on the action worker thread; no competing apartment
        // initialisation runs on that thread during this call.
        let initialised = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
        initialised.is_ok().then_some(Self)
    }
}

impl Drop for RuntimeGuard {
    fn drop(&mut self) {
        // SAFETY: this guard exists only after a successful RoInitialize on
        // this thread, so the apartment is still owned here.
        unsafe {
            RoUninitialize();
        }
    }
}

/// Close one process token handle on drop.
struct TokenHandle(HANDLE);

impl Drop for TokenHandle {
    fn drop(&mut self) {
        // A close failure leaves the handle until process exit; this port
        // never writes token data, so the consequence is one wasted handle.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Resolve one validated catalog AUMID for the current user only.
pub(super) fn resolve_msix(aumid: &str) -> PackageLookup {
    let Some((family, _)) = split_aumid(aumid) else {
        return PackageLookup::NotFound;
    };
    let Some(_runtime) = RuntimeGuard::init() else {
        return PackageLookup::Unavailable(String::from(
            "The Windows package runtime could not start",
        ));
    };
    let manager = match PackageManager::new() {
        Ok(manager) => manager,
        Err(error) => {
            return PackageLookup::Unavailable(format!(
                "The Windows package manager is unavailable: {error}"
            ));
        }
    };
    let security_id = match current_user_security_id() {
        Ok(security_id) => security_id,
        Err(reason) => return PackageLookup::Unavailable(reason),
    };
    let packages = match manager
        .FindPackagesByUserSecurityIdPackageFamilyName(&security_id, &HSTRING::from(family))
    {
        Ok(packages) => packages,
        Err(error) => {
            return PackageLookup::Unavailable(format!(
                "The current user's packages could not be read: {error}"
            ));
        }
    };
    let (own_family, own_full) = own_package_identity();
    let mut records = Vec::new();
    for package in packages.into_iter() {
        if records.len() >= MAX_PACKAGES_PER_FAMILY {
            return PackageLookup::Ambiguous;
        }
        match package_record(&package, own_family.as_deref(), own_full.as_deref()) {
            Ok(record) => records.push(record),
            Err(reason) => return PackageLookup::Unavailable(reason),
        }
    }
    resolve_msix_records(&records, aumid)
}

/// Identify Openotch's own package when running packaged.
fn own_package_identity() -> (Option<String>, Option<String>) {
    let Ok(package) = Package::Current() else {
        return (None, None);
    };
    let Ok(id) = package.Id() else {
        return (None, None);
    };
    (
        id.FamilyName().ok().map(|value| value.to_string_lossy()),
        id.FullName().ok().map(|value| value.to_string_lossy()),
    )
}

/// Read one package's bounded identity, app-list AUMIDs and removal guards.
fn package_record(
    package: &Package,
    own_family: Option<&str>,
    own_full: Option<&str>,
) -> Result<MsixPackage, String> {
    let id = package
        .Id()
        .map_err(|error| format!("A package identity could not be read: {error}"))?;
    let full_name = id
        .FullName()
        .map_err(|error| format!("A package full name could not be read: {error}"))?
        .to_string_lossy();
    let family_name = id
        .FamilyName()
        .map_err(|error| format!("A package family name could not be read: {error}"))?
        .to_string_lossy();
    let display_name = package
        .DisplayName()
        .map(|value| value.to_string_lossy())
        .unwrap_or_default();
    let aumids = package
        .GetAppListEntries()
        .map(|entries| {
            entries
                .into_iter()
                .take(MAX_APP_LIST_ENTRIES)
                .filter_map(|entry| {
                    entry
                        .AppUserModelId()
                        .ok()
                        .map(|value| value.to_string_lossy())
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let system = package
        .SignatureKind()
        .map(|kind| kind == PackageSignatureKind::System)
        .unwrap_or(true);
    let protected = package
        .Status()
        .map_or(true, |status| !status.VerifyIsOK().unwrap_or(false));
    let own = own_full.is_some_and(|own| own.eq_ignore_ascii_case(&full_name))
        || own_family.is_some_and(|own| own.eq_ignore_ascii_case(&family_name));
    Ok(MsixPackage {
        full_name,
        family_name,
        display_name,
        aumids,
        framework: package.IsFramework().unwrap_or(true),
        resource: package.IsResourcePackage().unwrap_or(true),
        bundle: package.IsBundle().unwrap_or(true),
        stub: package.IsStub().unwrap_or(true),
        own,
        system,
        protected,
    })
}

/// Read the current user's security identifier as a bounded SID string.
fn current_user_security_id() -> Result<HSTRING, String> {
    let mut token = HANDLE::default();
    // SAFETY: GetCurrentProcess returns a pseudo handle and token is a
    // writable out-parameter for OpenProcessToken.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }
        .map_err(|error| format!("The current user's token could not be read: {error}"))?;
    let _token = TokenHandle(token);
    let mut needed = 0u32;
    // SAFETY: the first call asks for the required buffer size and passes no
    // buffer; the returned size is bounded before allocation.
    let _ = unsafe { GetTokenInformation(token, TokenUser, None, 0, &mut needed) };
    if needed == 0 || needed > MAX_TOKEN_USER_BYTES {
        return Err(String::from(
            "The current user's security identifier is not available",
        ));
    }
    let words = (needed as usize).div_ceil(std::mem::size_of::<usize>());
    let mut buffer = vec![0usize; words];
    let mut returned = 0u32;
    // SAFETY: buffer is aligned and sized for needed bytes; the API writes
    // at most needed bytes and reports the count in returned.
    unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            needed,
            &mut returned,
        )
    }
    .map_err(|error| format!("The current user's identity could not be read: {error}"))?;
    if returned == 0 || returned > needed {
        return Err(String::from(
            "The current user's identity could not be read",
        ));
    }
    // SAFETY: the API wrote a TOKEN_USER whose SID lies inside returned
    // bytes of the aligned buffer.
    let user = unsafe { &*(buffer.as_ptr().cast::<TOKEN_USER>()) };
    let sid = user.User.Sid;
    if sid.is_invalid() {
        return Err(String::from(
            "The current user's security identifier is not available",
        ));
    }
    // SAFETY: the SID pointer came from a valid TOKEN_USER produced by the
    // token query above.
    if !unsafe { IsValidSid(sid) }.as_bool() {
        return Err(String::from(
            "The current user's security identifier is not valid",
        ));
    }
    // SAFETY: validated SID pointer inside the token buffer.
    let sid_length = unsafe { GetLengthSid(sid) } as usize;
    if sid_length < std::mem::size_of::<SID>() || sid_length > returned as usize {
        return Err(String::from(
            "The current user's security identifier is not valid",
        ));
    }
    // SAFETY: the SID header and first sub-authority slot are inside the
    // validated SID bytes.
    let sid_ref = unsafe { &*sid.0.cast::<SID>() };
    let count = usize::from(sid_ref.SubAuthorityCount);
    let header = std::mem::offset_of!(SID, SubAuthority);
    if count == 0
        || count > MAX_SID_SUBAUTHORITIES
        || header.saturating_add(count.saturating_mul(4)) > sid_length
    {
        return Err(String::from(
            "The current user's security identifier is not valid",
        ));
    }
    // SAFETY: the SID buffer contains count little-endian sub-authorities
    // after the header, checked against sid_length.
    let sub_ptr = std::ptr::addr_of!(sid_ref.SubAuthority).cast::<u32>();
    let subauthorities = unsafe { std::slice::from_raw_parts(sub_ptr, count) };
    let authority_bytes = sid_ref.IdentifierAuthority.Value;
    let authority = u64::from_be_bytes([
        0,
        0,
        authority_bytes[0],
        authority_bytes[1],
        authority_bytes[2],
        authority_bytes[3],
        authority_bytes[4],
        authority_bytes[5],
    ]);
    let text = format_sid_string(sid_ref.Revision, authority, subauthorities)
        .ok_or_else(|| String::from("The current user's security identifier is not valid"))?;
    Ok(HSTRING::from(text))
}

/// Format one SID in the standard S-1-... form, bounded to 15 parts.
fn format_sid_string(revision: u8, authority: u64, subauthorities: &[u32]) -> Option<String> {
    if subauthorities.is_empty()
        || subauthorities.len() > MAX_SID_SUBAUTHORITIES
        || authority > 0x0000_FFFF_FFFF_FFFF
    {
        return None;
    }
    let mut text = format!("S-{revision}-{authority}");
    for value in subauthorities {
        write!(&mut text, "-{value}").ok()?;
    }
    Some(text)
}

/// Bounded progress message from WinRT or the join helper to the worker.
enum ProgressMessage {
    /// Clamped integer percentage 0-100.
    Percent(u8),
    /// The operation completed with its final result.
    Complete(Result<(), String>),
}

/// Remove one resolved current-user package with coalesced progress.
pub(super) fn remove_msix(
    full_name: &str,
    progress: &mut dyn FnMut(Option<u8>),
) -> Result<(), String> {
    let trimmed = full_name.trim();
    if trimmed.is_empty()
        || trimmed.chars().count() > MAX_PACKAGE_FULL_NAME_CHARS
        || trimmed
            .chars()
            .any(|ch| ch.is_control() || ch.is_whitespace())
    {
        return Err(String::from("The package identity is invalid"));
    }
    let Some(_runtime) = RuntimeGuard::init() else {
        return Err(String::from("The Windows package runtime could not start"));
    };
    let manager = PackageManager::new()
        .map_err(|error| format!("The Windows package manager is unavailable: {error}"))?;
    let operation = manager
        .RemovePackageWithOptionsAsync(&HSTRING::from(trimmed), RemovalOptions::None)
        .map_err(|error| format!("Windows could not start removing the app: {error}"))?;
    let (progress_tx, progress_rx) =
        mpsc::sync_channel::<ProgressMessage>(PROGRESS_CHANNEL_CAPACITY);
    let raw = create_progress_handler(progress_tx.clone());
    // SAFETY: raw is a fresh owned COM pointer whose vtable matches the
    // AsyncOperationProgressHandler interface for DeploymentResult and
    // DeploymentProgress; from_abi takes that reference.
    let handler = match unsafe { handler_from_raw(raw) } {
        Ok(handler) => handler,
        Err(error) => {
            return Err(format!(
                "The removal progress handler could not be created: {error}"
            ));
        }
    };
    // The operation is already running; a progress subscription refusal must
    // not hide its real outcome, so keep waiting and report what Windows says.
    match operation.SetProgress(Some(&handler)) {
        Ok(()) => {}
        Err(_) => {
            // Progress stays unknown; the result below is still authoritative.
        }
    }
    let waiter_operation = operation.clone();
    let waiter_tx = progress_tx.clone();
    let waiter = std::thread::Builder::new()
        .name(String::from("openotch-msix-wait"))
        .spawn(move || {
            // The helper owns its own WinRT apartment while it joins the
            // agile operation; the action worker keeps pumping progress.
            let Some(_runtime) = RuntimeGuard::init() else {
                // The action worker waits for one completion message; report
                // the startup refusal instead of leaving it waiting forever.
                let _ = waiter_tx.send(ProgressMessage::Complete(Err(String::from(
                    "The Windows package runtime could not start",
                ))));
                return;
            };
            let outcome = match waiter_operation.join() {
                Ok(deployment) => check_deployment_result(&deployment),
                Err(error) => Err(format!(
                    "Windows could not finish removing the app: {error}"
                )),
            };
            // The action worker is the only receiver and keeps draining until
            // this message arrives; a dropped receiver means it already ended.
            let _ = waiter_tx.send(ProgressMessage::Complete(outcome));
        });
    let mut relay = ProgressRelay::default();
    let mut result = Err(String::from("The package removal did not complete"));
    if let Ok(waiter) = waiter {
        while let Ok(message) = progress_rx.recv() {
            match message {
                ProgressMessage::Percent(percent) => {
                    if let Some(value) = relay.accept(percent) {
                        progress(Some(value));
                    }
                }
                ProgressMessage::Complete(outcome) => {
                    result = outcome;
                    break;
                }
            }
        }
        // The join helper sends its outcome before exiting; a failed join
        // leaves the honest incomplete result above.
        let _ = waiter.join();
    } else {
        // No helper thread was available: join directly on the action worker.
        result = match operation.join() {
            Ok(deployment) => check_deployment_result(&deployment),
            Err(error) => Err(format!(
                "Windows could not finish removing the app: {error}"
            )),
        };
    }
    drop(handler);
    result
}

/// Map a completed deployment result to success or an honest failure reason.
fn check_deployment_result(result: &DeploymentResult) -> Result<(), String> {
    let detail = result
        .ErrorText()
        .map(|text| text.to_string_lossy())
        .unwrap_or_default();
    if !detail.trim().is_empty() {
        return Err(detail);
    }
    if result.ExtendedErrorCode().is_ok_and(|code| code.is_err()) {
        return Err(String::from("Windows reported a package deployment error"));
    }
    Ok(())
}

/// Monotonic duplicate-free progress relay for one removal.
#[derive(Default)]
struct ProgressRelay {
    max_percent: Option<u8>,
}

impl ProgressRelay {
    /// Return the next strictly increasing clamped percentage.
    fn accept(&mut self, percent: u8) -> Option<u8> {
        let value = percent.min(100);
        if self.max_percent.is_some_and(|maximum| value <= maximum) {
            return None;
        }
        self.max_percent = Some(value);
        Some(value)
    }
}

/// Convert one owned raw COM pointer into an inferred handler interface.
///
/// The caller passes a pointer whose vtable and IID match the inferred
/// AsyncOperationProgressHandler parameter type and transfers one reference.
unsafe fn handler_from_raw<T: Interface>(raw: *mut c_void) -> windows::core::Result<T> {
    // SAFETY: the caller guarantees raw is a valid owned COM interface
    // pointer matching T; Type::from_abi takes ownership of that reference.
    unsafe { <T as windows::core::Type<T>>::from_abi(raw) }
}

/// Opaque COM object backing the WinRT removal progress handler.
#[repr(C)]
struct ProgressObject {
    vtable: *const ProgressVtable,
    refs: AtomicU32,
    sender: Mutex<SyncSender<ProgressMessage>>,
}

/// Vtable layout of one AsyncOperationProgressHandler delegate instance.
#[repr(C)]
struct ProgressVtable {
    base: IUnknown_Vtbl,
    invoke: unsafe extern "system" fn(*mut c_void, *mut c_void, DeploymentProgress) -> HRESULT,
}

static PROGRESS_VTABLE: ProgressVtable = ProgressVtable {
    base: IUnknown_Vtbl {
        QueryInterface: progress_query_interface,
        AddRef: progress_add_ref,
        Release: progress_release,
    },
    invoke: progress_invoke,
};

/// Allocate one progress handler with an initial reference count of one.
fn create_progress_handler(sender: SyncSender<ProgressMessage>) -> *mut c_void {
    let object = Box::new(ProgressObject {
        vtable: &PROGRESS_VTABLE,
        refs: AtomicU32::new(1),
        sender: Mutex::new(sender),
    });
    Box::into_raw(object).cast::<c_void>()
}

/// The IAgileObject IID this thread-safe progress callback supports.
fn agile_object_iid() -> GUID {
    GUID::from_u128(0x94ea2b94_e9cc_49e0_c0ff_ee64ca8f5b90)
}

/// Compute the parameterized delegate IID for DeploymentResult/DeploymentProgress.
fn progress_handler_iid() -> GUID {
    let signature = windows::core::imp::ConstBuffer::new()
        .push_slice(b"pinterface({55690902-0aab-421a-8778-f8ce5026d758}")
        .push_slice(b";")
        .push_other(<DeploymentResult as RuntimeType>::SIGNATURE)
        .push_slice(b";")
        .push_other(<DeploymentProgress as RuntimeType>::SIGNATURE)
        .push_slice(b")");
    GUID::from_signature(signature)
}

unsafe extern "system" fn progress_query_interface(
    this: *mut c_void,
    iid: *const GUID,
    interface: *mut *mut c_void,
) -> HRESULT {
    if this.is_null() || iid.is_null() || interface.is_null() {
        return E_POINTER;
    }
    // SAFETY: iid is a readable in-parameter from COM.
    let requested = unsafe { *iid };
    if requested != IUnknown::IID
        && requested != progress_handler_iid()
        && requested != agile_object_iid()
    {
        // SAFETY: interface is a writable out-parameter from COM.
        unsafe { *interface = std::ptr::null_mut() };
        return E_NOINTERFACE;
    }
    // SAFETY: interface is writable and this is a live object pointer.
    unsafe { *interface = this };
    // SAFETY: this is the live ProgressObject passed by COM.
    let _ = unsafe { progress_add_ref(this) };
    S_OK
}

unsafe extern "system" fn progress_add_ref(this: *mut c_void) -> u32 {
    if this.is_null() {
        return 0;
    }
    // SAFETY: this is a live ProgressObject while refs are nonzero.
    let object = unsafe { &*(this.cast::<ProgressObject>()) };
    object
        .refs
        .fetch_add(1, Ordering::Relaxed)
        .saturating_add(1)
}

unsafe extern "system" fn progress_release(this: *mut c_void) -> u32 {
    if this.is_null() {
        return 0;
    }
    // SAFETY: this is a live ProgressObject while refs are nonzero.
    let object = unsafe { &*(this.cast::<ProgressObject>()) };
    let previous = object.refs.fetch_sub(1, Ordering::Release);
    if previous == 1 {
        std::sync::atomic::fence(Ordering::Acquire);
        // SAFETY: the reference count reached zero and no other owner
        // remains, so the allocation is reclaimed exactly once.
        drop(unsafe { Box::from_raw(this.cast::<ProgressObject>()) });
        0
    } else {
        previous.saturating_sub(1)
    }
}

unsafe extern "system" fn progress_invoke(
    this: *mut c_void,
    _async_info: *mut c_void,
    progress: DeploymentProgress,
) -> HRESULT {
    if this.is_null() {
        return E_POINTER;
    }
    // SAFETY: this is a live ProgressObject passed by COM.
    let object = unsafe { &*(this.cast::<ProgressObject>()) };
    let sender = object
        .sender
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let percent = u8::try_from(progress.percentage.min(100)).unwrap_or(100);
    // Bounded and non-blocking: a full channel drops this update instead of
    // stalling the WinRT progress thread.
    let _ = sender.try_send(ProgressMessage::Percent(percent));
    S_OK
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sid_formatting_covers_standard_and_high_authority_values() {
        assert_eq!(
            format_sid_string(1, 5, &[21, 3624140793, 2892863679, 1927222560, 1001]).as_deref(),
            Some("S-1-5-21-3624140793-2892863679-1927222560-1001")
        );
        assert_eq!(
            format_sid_string(1, 0x0000_0100_0000_0000, &[1]).as_deref(),
            Some("S-1-1099511627776-1")
        );
        assert_eq!(format_sid_string(1, 5, &[]), None);
        assert_eq!(
            format_sid_string(1, 5, &[0u32; MAX_SID_SUBAUTHORITIES + 1]),
            None
        );
        assert_eq!(format_sid_string(1, u64::MAX, &[1]), None);
    }

    #[test]
    fn progress_relay_clamps_and_keeps_only_strictly_increasing_values() {
        let mut relay = ProgressRelay::default();
        assert_eq!(relay.accept(0), Some(0));
        assert_eq!(relay.accept(0), None);
        assert_eq!(relay.accept(12), Some(12));
        assert_eq!(relay.accept(7), None);
        assert_eq!(relay.accept(250), Some(100));
        assert_eq!(relay.accept(100), None);
    }

    #[test]
    fn msix_port_source_keeps_current_user_only_removal_contract() {
        let source = include_str!("msix.rs");
        let marker: String = ["mod ", "tests"].concat();
        let production = source.split(&marker).next().unwrap_or(source);
        let all_users: String = ["RemovePackageFor", "AllUsers"].concat();
        let remove_all: String = ["RemovalOptions::", "RemoveForAllUsers"].concat();
        assert!(!production.contains(&all_users), "no all-users removal API");
        assert!(
            !production.contains(&remove_all),
            "no all-users removal flag"
        );
        assert!(
            !production.to_ascii_lowercase().contains("deprovision"),
            "no package cleanup path"
        );
        assert!(
            !production.to_ascii_lowercase().contains("windowsapps"),
            "no direct package store access"
        );
        assert!(
            !production.to_ascii_lowercase().contains("runas"),
            "no admin elevation retry"
        );
        assert!(production.contains("RemovalOptions::None"));
        assert!(production.contains("RemovePackageWithOptionsAsync"));
        assert!(production.contains("FindPackagesByUserSecurityIdPackageFamilyName"));
        assert!(production.contains("GetAppListEntries"));
        assert!(production.contains("SetProgress"));
    }
}
