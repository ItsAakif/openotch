//! Display brightness for the Controls tab.
//!
//! One worker thread blocks on the command channel and answers each command in
//! two steps. First it enumerates the primary monitor's physical outputs and
//! asks DDC/CI for brightness; when the display refuses, the same worker falls
//! back to the internal panel's `WmiMonitorBrightness` / `WmiSetBrightness`
//! through COM. The first path that answers supplies the percentage. All COM
//! work stays on this worker, never on the UI thread. A display that neither
//! path can drive returns `supported: false` with both exact reasons instead of
//! pretending to be at 100%. The worker never polls on its own and exits when
//! the command channel closes.
#![allow(unsafe_code)]

use std::fmt;
use std::mem::ManuallyDrop;
use std::sync::mpsc::{self, Receiver, Sender};

use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
    CoSetProxyBlanket, CoUninitialize, EOAC_NONE, RPC_C_AUTHN_LEVEL_DEFAULT,
    RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE};
use windows::Win32::System::Variant::{
    VARIANT, VARIANT_0, VARIANT_0_0, VARIANT_0_0_0, VT_BSTR, VT_I2, VT_I4, VT_UI1, VT_UI2, VT_UI4,
    VariantClear,
};
use windows::Win32::System::Wmi::{
    CIM_UINT8, CIM_UINT32, IWbemClassObject, IWbemContext, IWbemLocator, IWbemServices,
    WBEM_FLAG_BIDIRECTIONAL, WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_INFINITE,
    WbemLocator,
};
use windows::core::{BSTR, PCWSTR};
use windows_sys::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
    GetPhysicalMonitorsFromHMONITOR, PHYSICAL_MONITOR, SetMonitorBrightness,
};
use windows_sys::Win32::Foundation::{GetLastError, POINT};
use windows_sys::Win32::Graphics::Gdi::{MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint};

/// Highest representable brightness percentage.
const MAX_PERCENT: u8 = 100;
/// The one honest reason shown when no physical monitor exposes brightness and
/// the WMI fallback has not run (the headless placeholder carries no reason).
const UNSUPPORTED_REASON: &str = "This display does not expose brightness";
/// The WMI namespace that exposes the internal panel's brightness interface.
const WMI_NAMESPACE: &str = "ROOT\\WMI";
/// The query language accepted by `IWbemServices::ExecQuery`.
const WMI_QUERY_LANGUAGE: &str = "WQL";
/// The instance class that reports the internal panel's current brightness.
const WMI_BRIGHTNESS_QUERY: &str =
    "SELECT InstanceName, CurrentBrightness FROM WmiMonitorBrightness";
/// The instance class that owns the brightness method.
const WMI_METHODS_CLASS: &str = "WmiMonitorBrightnessMethods";
/// The method that writes the internal panel's brightness.
const WMI_SET_METHOD: &str = "WmiSetBrightness";
/// Timeout passed to `WmiSetBrightness`; the provider only uses it for its own
/// asynchronous wait and does not delay a local panel write.
const WMI_TIMEOUT_SECONDS: u32 = 1;

/// A request handled by the brightness worker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrightnessCommand {
    /// Re-read the display brightness and send a snapshot.
    Refresh,
    /// Set the display brightness to a whole percentage, clamped to the device range.
    SetPercent(u8),
}

/// One observable state of the display brightness.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrightnessSnapshot {
    /// The current brightness in whole percent, when a display answered.
    pub percent: Option<u8>,
    /// Whether a physical monitor or the internal panel exposed brightness.
    pub supported: bool,
    /// Why brightness is unavailable, when [`Self::supported`] is false.
    pub reason: Option<String>,
}

impl BrightnessSnapshot {
    /// The honest, silent "nothing read yet" snapshot.
    ///
    /// Headless scenes start here: it claims no support and carries no reason,
    /// so the existing dashed placeholder renders unchanged.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            percent: None,
            supported: false,
            reason: None,
        }
    }

    /// The honest "no display answers" snapshot with the user-facing reason.
    #[must_use]
    pub fn unsupported() -> Self {
        Self {
            percent: None,
            supported: false,
            reason: Some(String::from(UNSUPPORTED_REASON)),
        }
    }
}

/// Why the brightness worker could not start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrightnessError {
    /// The worker thread could not be spawned.
    Spawn,
    /// A monitor enumeration or brightness call failed.
    Runtime(String),
}

impl fmt::Display for BrightnessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn => f.write_str("brightness worker thread could not start"),
            Self::Runtime(reason) => write!(f, "brightness display unavailable: {reason}"),
        }
    }
}

impl std::error::Error for BrightnessError {}

/// Starts the display brightness worker.
#[derive(Clone, Copy, Debug, Default)]
pub struct BrightnessService;

impl BrightnessService {
    /// Start the worker thread and return its command and snapshot channels.
    ///
    /// The snapshot channel receives one message per command, including an
    /// unsupported snapshot when neither DDC/CI nor WMI exposes brightness. The
    /// worker stops when the command sender is dropped.
    ///
    /// # Errors
    ///
    /// Returns [`BrightnessError::Spawn`] when the worker thread cannot be created.
    pub fn start()
    -> Result<(Sender<BrightnessCommand>, Receiver<BrightnessSnapshot>), BrightnessError> {
        let (command_tx, command_rx) = mpsc::channel();
        let (snapshot_tx, snapshot_rx) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name(String::from("openotch-brightness"))
            .spawn(move || run(command_rx, snapshot_tx));
        if spawned.is_err() {
            return Err(BrightnessError::Spawn);
        }
        // The join handle is dropped on purpose: the worker owns the monitor
        // handles and its COM apartment for the process lifetime and is stopped
        // by dropping the command sender.
        Ok((command_tx, snapshot_rx))
    }
}

/// Read commands until the channel closes, sending one snapshot per command.
fn run(commands: Receiver<BrightnessCommand>, snapshots: Sender<BrightnessSnapshot>) {
    // COM lives on this worker only. A failed apartment leaves DDC/CI working
    // and turns the WMI fallback into an honest failure reason.
    let apartment = ApartmentGuard::init();
    let mut wmi: Option<WmiConnection> = None;
    while let Ok(command) = commands.recv() {
        let snapshot = match command {
            BrightnessCommand::Refresh => read_snapshot(apartment.as_ref(), &mut wmi),
            BrightnessCommand::SetPercent(percent) => {
                set_snapshot(apartment.as_ref(), &mut wmi, percent)
            }
        };
        if snapshots.send(snapshot).is_err() {
            break;
        }
    }
}

/// The COM apartment guard for the worker thread.
struct ApartmentGuard;

impl ApartmentGuard {
    /// Initialise the multithreaded apartment, or report failure by `None`.
    fn init() -> Option<Self> {
        // SAFETY: called once at the start of the worker thread; there is no
        // competing initialisation on this thread.
        let initialised = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        initialised.is_ok().then_some(Self)
    }
}

impl Drop for ApartmentGuard {
    fn drop(&mut self) {
        // SAFETY: this guard exists only after a successful `CoInitializeEx` on
        // this thread, so the apartment is still owned here.
        unsafe {
            CoUninitialize();
        }
    }
}

/// Why DDC/CI could not supply a brightness range.
#[derive(Clone, Debug, PartialEq, Eq)]
enum DdcFailure {
    /// There is no primary monitor.
    NoPrimaryMonitor,
    /// The primary monitor exposes no physical output.
    NoPhysicalMonitors,
    /// `GetMonitorBrightness` refused, with the Win32 code it left behind.
    NoBrightness { code: u32 },
    /// The monitor answered with a range that contains no value.
    EmptyRange,
}

impl fmt::Display for DdcFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoPrimaryMonitor => f.write_str("no primary monitor"),
            Self::NoPhysicalMonitors => {
                f.write_str("the primary monitor exposes no physical monitor")
            }
            Self::NoBrightness { code } => write!(
                f,
                "GetMonitorBrightness failed (Win32 error {code}: {})",
                win32_message(*code)
            ),
            Self::EmptyRange => f.write_str("the monitor reports an empty brightness range"),
        }
    }
}

/// Why the WMI fallback could not supply brightness.
#[derive(Clone, Debug, PartialEq, Eq)]
enum WmiFailure {
    /// The worker thread has no COM apartment.
    Apartment,
    /// The WMI namespace could not be opened.
    Connect(String),
    /// The brightness instance query failed.
    Query(String),
    /// `WmiMonitorBrightness` returned no instance.
    NoInstance,
    /// A queried property was missing or had the wrong type.
    Property(String),
    /// The `WmiSetBrightness` class or method definition could not be read.
    Method(String),
    /// `WmiSetBrightness` rejected the write.
    Write(String),
}

impl fmt::Display for WmiFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Apartment => f.write_str("the worker has no COM apartment"),
            Self::Connect(reason) => write!(f, "WMI connect failed: {reason}"),
            Self::Query(reason) => write!(f, "WMI query failed: {reason}"),
            Self::NoInstance => f.write_str("WmiMonitorBrightness returned no instance"),
            Self::Property(reason) => write!(f, "WMI property read failed: {reason}"),
            Self::Method(reason) => write!(f, "WmiSetBrightness is not available: {reason}"),
            Self::Write(reason) => write!(f, "WmiSetBrightness failed: {reason}"),
        }
    }
}

/// The system text for a Win32 error code, for the honest failure reason.
fn win32_message(code: u32) -> String {
    windows::core::HRESULT::from_win32(code).message()
}

/// The physical outputs of the primary monitor, released on drop.
struct PhysicalMonitors {
    monitors: Vec<PHYSICAL_MONITOR>,
}

impl PhysicalMonitors {
    /// Enumerate the primary monitor's physical outputs.
    fn open() -> Result<Self, DdcFailure> {
        // SAFETY: `MonitorFromPoint` only reads the passed point value; it
        // retains no pointer and returns a monitor handle or null.
        let monitor = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
        if monitor.is_null() {
            return Err(DdcFailure::NoPrimaryMonitor);
        }
        let mut count = 0u32;
        // SAFETY: `monitor` is a live handle and `count` points at a local.
        let counted = unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(monitor, &mut count) };
        if counted == 0 || count == 0 {
            return Err(DdcFailure::NoPhysicalMonitors);
        }
        let capacity = usize::try_from(count).map_err(|_| DdcFailure::NoPhysicalMonitors)?;
        let mut monitors = vec![PHYSICAL_MONITOR::default(); capacity];
        // SAFETY: `monitors` has room for exactly `count` entries, which the
        // preceding call reported for this monitor.
        let filled =
            unsafe { GetPhysicalMonitorsFromHMONITOR(monitor, count, monitors.as_mut_ptr()) };
        if filled == 0 {
            return Err(DdcFailure::NoPhysicalMonitors);
        }
        Ok(Self { monitors })
    }
}

impl Drop for PhysicalMonitors {
    fn drop(&mut self) {
        if self.monitors.is_empty() {
            return;
        }
        // SAFETY: `monitors` was filled by `GetPhysicalMonitorsFromHMONITOR`
        // exactly once, so every entry is a live handle that this call frees.
        unsafe {
            DestroyPhysicalMonitors(self.monitors.len() as u32, self.monitors.as_ptr());
        }
    }
}

/// Read `(min, current, max)` for one physical monitor.
fn read_brightness(monitor: &PHYSICAL_MONITOR) -> Result<(u32, u32, u32), DdcFailure> {
    let mut min = 0u32;
    let mut current = 0u32;
    let mut max = 0u32;
    // SAFETY: the handle came from a successful physical-monitor enumeration
    // and the three output pointers are valid locals.
    let ok =
        unsafe { GetMonitorBrightness(monitor.hPhysicalMonitor, &mut min, &mut current, &mut max) };
    if ok == 0 {
        // SAFETY: `GetLastError` reads this thread's last error and has no
        // preconditions. It is called immediately after the failing call.
        let code = unsafe { GetLastError() };
        return Err(DdcFailure::NoBrightness { code });
    }
    if max <= min {
        return Err(DdcFailure::EmptyRange);
    }
    Ok((min, current, max))
}

/// The first physical monitor that exposes a readable brightness range.
fn first_brightness_monitor(monitors: &PhysicalMonitors) -> Result<&PHYSICAL_MONITOR, DdcFailure> {
    let mut failure = DdcFailure::NoPhysicalMonitors;
    for monitor in &monitors.monitors {
        match read_brightness(monitor) {
            Ok(_) => return Ok(monitor),
            Err(reason) => failure = reason,
        }
    }
    Err(failure)
}

/// A supported snapshot for `percent`.
fn supported(percent: u8) -> BrightnessSnapshot {
    BrightnessSnapshot {
        percent: Some(percent.min(MAX_PERCENT)),
        supported: true,
        reason: None,
    }
}

/// The honest snapshot for a display that DDC/CI and WMI both refused.
fn unavailable(ddc: &DdcFailure, wmi: &WmiFailure) -> BrightnessSnapshot {
    BrightnessSnapshot {
        percent: None,
        supported: false,
        reason: Some(format!("DDC/CI: {ddc}; WMI: {wmi}")),
    }
}

/// Ask DDC/CI first, then WMI, and keep both failures when neither answers.
///
/// The WMI closure is not called at all when the physical monitor answers, so a
/// working DDC/CI display never pays for COM.
fn resolve<D, W>(ddc: D, wmi: W) -> BrightnessSnapshot
where
    D: FnOnce() -> Result<u8, DdcFailure>,
    W: FnOnce() -> Result<u8, WmiFailure>,
{
    match ddc() {
        Ok(percent) => supported(percent),
        Err(ddc_failure) => match wmi() {
            Ok(percent) => supported(percent),
            Err(wmi_failure) => unavailable(&ddc_failure, &wmi_failure),
        },
    }
}

/// Read the current brightness from DDC/CI, then from the WMI fallback.
fn read_snapshot(
    apartment: Option<&ApartmentGuard>,
    wmi: &mut Option<WmiConnection>,
) -> BrightnessSnapshot {
    resolve(read_ddc_percent, || read_wmi_percent(apartment, wmi))
}

/// Write `percent` through DDC/CI, then through the WMI fallback, and report the
/// value the display holds afterwards.
fn set_snapshot(
    apartment: Option<&ApartmentGuard>,
    wmi: &mut Option<WmiConnection>,
    percent: u8,
) -> BrightnessSnapshot {
    resolve(
        || set_ddc_percent(percent),
        || set_wmi_percent(apartment, wmi, percent),
    )
}

/// Read the current brightness from the first DDC/CI monitor that answers.
fn read_ddc_percent() -> Result<u8, DdcFailure> {
    let monitors = PhysicalMonitors::open()?;
    let monitor = first_brightness_monitor(&monitors)?;
    let (min, current, max) = read_brightness(monitor)?;
    Ok(percent_from_brightness(current, min, max))
}

/// Write `percent` through DDC/CI, then report the value the device holds.
fn set_ddc_percent(percent: u8) -> Result<u8, DdcFailure> {
    let monitors = PhysicalMonitors::open()?;
    let monitor = first_brightness_monitor(&monitors)?;
    let (min, _, max) = read_brightness(monitor)?;
    let written = brightness_from_percent(percent, min, max);
    // SAFETY: the handle came from a successful physical-monitor enumeration
    // and the value is clamped into the range that call just reported.
    // A rejected write is not fatal; the read below is the source of truth.
    let _accepted = unsafe { SetMonitorBrightness(monitor.hPhysicalMonitor, written) };
    match read_brightness(monitor) {
        Ok((min, current, max)) => Ok(percent_from_brightness(current, min, max)),
        Err(_) => Ok(percent_from_brightness(written, min, max)),
    }
}

/// Read the internal panel's brightness through WMI, connecting on first use.
fn read_wmi_percent(
    apartment: Option<&ApartmentGuard>,
    wmi: &mut Option<WmiConnection>,
) -> Result<u8, WmiFailure> {
    let connection = wmi_connection(apartment, wmi)?;
    connection.read()
}

/// Write the internal panel's brightness through WMI, connecting on first use.
fn set_wmi_percent(
    apartment: Option<&ApartmentGuard>,
    wmi: &mut Option<WmiConnection>,
    percent: u8,
) -> Result<u8, WmiFailure> {
    let connection = wmi_connection(apartment, wmi)?;
    connection.set(percent)
}

/// The cached WMI connection, created lazily on the worker thread.
fn wmi_connection<'a>(
    apartment: Option<&ApartmentGuard>,
    wmi: &'a mut Option<WmiConnection>,
) -> Result<&'a WmiConnection, WmiFailure> {
    if apartment.is_none() {
        return Err(WmiFailure::Apartment);
    }
    if wmi.is_none() {
        *wmi = Some(WmiConnection::connect()?);
    }
    wmi.as_ref().ok_or(WmiFailure::Apartment)
}

/// A live `ROOT\WMI` service on the worker thread.
struct WmiConnection {
    services: IWbemServices,
}

impl WmiConnection {
    /// Open the local WMI namespace with the worker's COM apartment.
    fn connect() -> Result<Self, WmiFailure> {
        let namespace = BSTR::from(WMI_NAMESPACE);
        let empty = BSTR::new();
        // SAFETY: the worker initialised COM on this thread; `WbemLocator` is a
        // constant class id and no outer object is required.
        let locator: IWbemLocator = unsafe {
            CoCreateInstance(
                &WbemLocator,
                None::<&windows::core::IUnknown>,
                CLSCTX_INPROC_SERVER,
            )
        }
        .map_err(|error| WmiFailure::Connect(error.message()))?;
        // SAFETY: `locator` is a live COM interface and every BSTR outlives the
        // call. Empty strings select the local machine and the current user.
        let services = unsafe {
            locator.ConnectServer(
                &namespace,
                &empty,
                &empty,
                &empty,
                0,
                &empty,
                None::<&IWbemContext>,
            )
        }
        .map_err(|error| WmiFailure::Connect(error.message()))?;
        // SAFETY: `services` is a live proxy on the worker thread. The blanket
        // grants the same local user impersonation that WMI expects.
        unsafe {
            CoSetProxyBlanket(
                &services,
                RPC_C_AUTHN_WINNT,
                RPC_C_AUTHZ_NONE,
                PCWSTR::null(),
                RPC_C_AUTHN_LEVEL_DEFAULT,
                RPC_C_IMP_LEVEL_IMPERSONATE,
                None,
                EOAC_NONE,
            )
        }
        .map_err(|error| WmiFailure::Connect(error.message()))?;
        Ok(Self { services })
    }

    /// Read the first brightness instance's current whole percent.
    fn read(&self) -> Result<u8, WmiFailure> {
        self.first_instance().map(|(_, current)| current)
    }

    /// Write `percent` through `WmiSetBrightness` and report the brightness held
    /// afterwards.
    fn set(&self, percent: u8) -> Result<u8, WmiFailure> {
        let (instance, _) = self.first_instance()?;
        let class_name = BSTR::from(WMI_METHODS_CLASS);
        let mut class: Option<IWbemClassObject> = None;
        // SAFETY: `self.services` is live; the class name outlives the call and
        // `class` points at a local out-parameter.
        unsafe {
            self.services.GetObject(
                &class_name,
                WBEM_FLAG_BIDIRECTIONAL,
                None::<&IWbemContext>,
                Some(&mut class),
                None,
            )
        }
        .map_err(|error| WmiFailure::Method(error.message()))?;
        let class = class.ok_or_else(|| {
            WmiFailure::Method(String::from("the class definition was not returned"))
        })?;
        let method = wide(WMI_SET_METHOD);
        let mut in_signature: Option<IWbemClassObject> = None;
        let mut out_signature: Option<IWbemClassObject> = None;
        // SAFETY: `class` is a live COM object, `method` is a valid wide string,
        // and both signature pointers point at locals.
        unsafe {
            class.GetMethod(
                PCWSTR(method.as_ptr()),
                0,
                &mut in_signature,
                &mut out_signature,
            )
        }
        .map_err(|error| WmiFailure::Method(error.message()))?;
        let in_signature = in_signature.ok_or_else(|| {
            WmiFailure::Method(String::from("the in-parameters signature was not returned"))
        })?;
        // SAFETY: `in_signature` is a live class signature on this thread.
        let parameters = unsafe { in_signature.SpawnInstance(0) }
            .map_err(|error| WmiFailure::Method(error.message()))?;
        put_u32(&parameters, "Timeout", WMI_TIMEOUT_SECONDS)?;
        put_u8(&parameters, "Brightness", wmi_brightness(percent))?;
        let path = BSTR::from(wmi_object_path(&instance));
        let method_name = BSTR::from(WMI_SET_METHOD);
        // SAFETY: `services` and `parameters` are live, the object path names
        // the instance just queried, and the method name outlives the call.
        unsafe {
            self.services.ExecMethod(
                &path,
                &method_name,
                WBEM_FLAG_BIDIRECTIONAL,
                None::<&IWbemContext>,
                &parameters,
                None,
                None,
            )
        }
        .map_err(|error| WmiFailure::Write(error.message()))?;
        // The read-back is the source of truth; a refused read still reports the
        // value this write asked for rather than pretending nothing happened.
        match self.read() {
            Ok(current) => Ok(current),
            Err(_) => Ok(wmi_brightness(percent)),
        }
    }

    /// Query the first `WmiMonitorBrightness` instance.
    fn first_instance(&self) -> Result<(String, u8), WmiFailure> {
        let language = BSTR::from(WMI_QUERY_LANGUAGE);
        let query = BSTR::from(WMI_BRIGHTNESS_QUERY);
        // SAFETY: `services` is live, both BSTRs outlive the call and the
        // context is optional.
        let enumerator = unsafe {
            self.services.ExecQuery(
                &language,
                &query,
                WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
                None::<&IWbemContext>,
            )
        }
        .map_err(|error| WmiFailure::Query(error.message()))?;
        let mut objects = [None::<IWbemClassObject>];
        let mut returned = 0u32;
        // SAFETY: the enumerator is live and `objects` has room for the one
        // entry requested; `returned` points at a local.
        let status = unsafe { enumerator.Next(WBEM_INFINITE, &mut objects, &mut returned) };
        if status.is_err() || returned == 0 {
            return Err(WmiFailure::NoInstance);
        }
        let object = objects[0].as_ref().ok_or(WmiFailure::NoInstance)?;
        let instance = WmiVariant::get(object, "InstanceName")?
            .string()
            .ok_or_else(|| WmiFailure::Property(String::from("InstanceName is not a string")))?;
        let current = WmiVariant::get(object, "CurrentBrightness")?
            .u32()
            .ok_or_else(|| {
                WmiFailure::Property(String::from("CurrentBrightness is not an integer"))
            })?;
        Ok((instance, wmi_percent(current)))
    }
}

/// One property value read from WMI, cleared on drop so its BSTR is released.
struct WmiVariant(VARIANT);

impl WmiVariant {
    /// Read one named property from a live WMI instance.
    fn get(object: &IWbemClassObject, property: &str) -> Result<Self, WmiFailure> {
        let name = wide(property);
        let mut value = VARIANT::default();
        // SAFETY: `object` is live, `name` is a valid wide string and `value`
        // points at a local that `VariantClear` owns after this call.
        unsafe { object.Get(PCWSTR(name.as_ptr()), 0, &mut value, None, None) }
            .map_err(|error| WmiFailure::Property(format!("{property}: {}", error.message())))?;
        Ok(Self(value))
    }

    /// The value as an unsigned integer, accepting the CIM integer variants.
    fn u32(&self) -> Option<u32> {
        // SAFETY: `VARIANT` is a union; both reads below only touch the integer
        // member after matching its `vt` tag.
        let value = unsafe { &self.0.Anonymous.Anonymous };
        if value.vt == VT_UI1 {
            // SAFETY: `vt` says the union holds `bVal`.
            Some(u32::from(unsafe { value.Anonymous.bVal }))
        } else if value.vt == VT_UI2 {
            // SAFETY: `vt` says the union holds `uiVal`.
            Some(u32::from(unsafe { value.Anonymous.uiVal }))
        } else if value.vt == VT_UI4 {
            // SAFETY: `vt` says the union holds `ulVal`.
            Some(unsafe { value.Anonymous.ulVal })
        } else if value.vt == VT_I2 {
            // SAFETY: `vt` says the union holds `iVal`.
            u32::try_from(i32::from(unsafe { value.Anonymous.iVal })).ok()
        } else if value.vt == VT_I4 {
            // SAFETY: `vt` says the union holds `lVal`.
            u32::try_from(unsafe { value.Anonymous.lVal }).ok()
        } else {
            None
        }
    }

    /// The value as text, when WMI tagged it as a BSTR.
    fn string(&self) -> Option<String> {
        // SAFETY: the union read below only touches `bstrVal` after matching
        // its `vt` tag.
        let value = unsafe { &self.0.Anonymous.Anonymous };
        if value.vt != VT_BSTR {
            return None;
        }
        // SAFETY: `vt` says the union holds a live `BSTR`.
        let text = unsafe { &value.Anonymous.bstrVal };
        Some(text.to_string())
    }
}

impl Drop for WmiVariant {
    fn drop(&mut self) {
        // SAFETY: this value came from `IWbemClassObject::Get`, which transfers
        // its contents here. A failed clear has nothing left to release.
        unsafe {
            let _ = VariantClear(&mut self.0);
        }
    }
}

/// Write a named `uint32` input parameter on a spawned method instance.
fn put_u32(parameters: &IWbemClassObject, property: &str, value: u32) -> Result<(), WmiFailure> {
    let name = wide(property);
    let variant = variant_u32(value);
    // SAFETY: `parameters` is a live method instance, `name` is a valid wide
    // string and `variant` stays alive for the call.
    unsafe { parameters.Put(PCWSTR(name.as_ptr()), 0, &variant, CIM_UINT32.0) }.map_err(|error| {
        WmiFailure::Method(format!(
            "{property}: {} (0x{:08X})",
            error.message(),
            error.code().0
        ))
    })
}

/// Write a named `uint8` input parameter on a spawned method instance.
fn put_u8(parameters: &IWbemClassObject, property: &str, value: u8) -> Result<(), WmiFailure> {
    let name = wide(property);
    let variant = variant_u8(value);
    // SAFETY: `parameters` is a live method instance, `name` is a valid wide
    // string and `variant` stays alive for the call.
    unsafe { parameters.Put(PCWSTR(name.as_ptr()), 0, &variant, CIM_UINT8.0) }.map_err(|error| {
        WmiFailure::Method(format!(
            "{property}: {} (0x{:08X})",
            error.message(),
            error.code().0
        ))
    })
}

/// One primitive `VARIANT` with its tag and integer member set.
fn primitive_variant(
    tag: windows::Win32::System::Variant::VARENUM,
    value: VARIANT_0_0_0,
) -> VARIANT {
    VARIANT {
        Anonymous: VARIANT_0 {
            Anonymous: ManuallyDrop::new(VARIANT_0_0 {
                vt: tag,
                wReserved1: 0,
                wReserved2: 0,
                wReserved3: 0,
                Anonymous: value,
            }),
        },
    }
}

/// A `VT_I4` variant holding `value`, the integer form WMI methods expect.
///
/// `WmiSetBrightness` rejects `VT_UI4` for its `uint32` `Timeout` with
/// `WBEM_E_TYPE_MISMATCH`; its binder accepts the signed 32-bit variant.
fn variant_u32(value: u32) -> VARIANT {
    primitive_variant(
        VT_I4,
        VARIANT_0_0_0 {
            lVal: i32::try_from(value).unwrap_or(i32::MAX),
        },
    )
}

/// A `VT_UI1` variant holding `value`.
fn variant_u8(value: u8) -> VARIANT {
    primitive_variant(VT_UI1, VARIANT_0_0_0 { bVal: value })
}

/// A null-terminated UTF-16 copy of `text` for the WMI `PCWSTR` arguments.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// The WMI object path for one brightness-methods instance.
///
/// WMI string literals escape backslash and double quote with a backslash; the
/// device instance name contains backslashes on every machine.
#[must_use]
fn wmi_object_path(instance: &str) -> String {
    let mut path = String::with_capacity(WMI_METHODS_CLASS.len() + instance.len() + 32);
    path.push_str(WMI_METHODS_CLASS);
    path.push_str(".InstanceName=\"");
    for character in instance.chars() {
        if matches!(character, '\\' | '"') {
            path.push('\\');
        }
        path.push(character);
    }
    path.push('"');
    path
}

/// Map a WMI `uint8` brightness into a whole percentage, clamped to 0..=100.
#[must_use]
fn wmi_percent(value: u32) -> u8 {
    value.min(u32::from(MAX_PERCENT)) as u8
}

/// Map a whole percentage into the WMI brightness range, clamped to 0..=100.
#[must_use]
fn wmi_brightness(percent: u8) -> u8 {
    percent.min(MAX_PERCENT)
}

/// Map a device brightness value into a rounded whole percentage.
#[must_use]
fn percent_from_brightness(current: u32, min: u32, max: u32) -> u8 {
    if max <= min {
        return 0;
    }
    let span = u64::from(max - min);
    let relative = u64::from(current.clamp(min, max) - min);
    // Round half up, then clamp: `(cur - min) * 100 / (max - min)`.
    let percent = (relative * 100 + span / 2) / span;
    percent.min(u64::from(MAX_PERCENT)) as u8
}

/// Map a whole percentage into the device range, clamped at both ends.
#[must_use]
fn brightness_from_percent(percent: u8, min: u32, max: u32) -> u32 {
    if max <= min {
        return min;
    }
    let percent = u64::from(percent.min(MAX_PERCENT));
    let offset = percent * u64::from(max - min) / 100;
    u32::try_from(u64::from(min) + offset)
        .unwrap_or(max)
        .min(max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_maps_the_device_range_and_rounds() {
        assert_eq!(percent_from_brightness(0, 0, 100), 0);
        assert_eq!(percent_from_brightness(100, 0, 100), 100);
        assert_eq!(percent_from_brightness(50, 0, 100), 50);
        assert_eq!(percent_from_brightness(1, 0, 3), 33);
        assert_eq!(percent_from_brightness(2, 0, 3), 67);
        assert_eq!(percent_from_brightness(15, 10, 20), 50);
        assert_eq!(
            percent_from_brightness(5, 10, 20),
            0,
            "a value below the device minimum clamps to 0%"
        );
        assert_eq!(
            percent_from_brightness(25, 10, 20),
            100,
            "a value above the device maximum clamps to 100%"
        );
        assert_eq!(
            percent_from_brightness(10, 10, 10),
            0,
            "a degenerate range cannot divide by zero"
        );
    }

    #[test]
    fn set_maps_percent_into_the_device_range_and_clamps() {
        assert_eq!(brightness_from_percent(0, 0, 100), 0);
        assert_eq!(brightness_from_percent(100, 0, 100), 100);
        assert_eq!(brightness_from_percent(50, 0, 100), 50);
        assert_eq!(brightness_from_percent(50, 10, 20), 15);
        assert_eq!(brightness_from_percent(0, 10, 20), 10);
        assert_eq!(brightness_from_percent(100, 10, 20), 20);
        assert_eq!(
            brightness_from_percent(200, 10, 20),
            20,
            "an over-range percentage clamps to the device maximum"
        );
        assert_eq!(
            brightness_from_percent(50, 10, 10),
            10,
            "a degenerate range stays at the device minimum"
        );
    }

    #[test]
    fn round_trip_keeps_the_endpoints_and_stays_in_range() {
        for percent in [0u8, 1, 50, 99, 100] {
            let raw = brightness_from_percent(percent, 10, 250);
            assert!((10..=250).contains(&raw), "{percent}% maps to {raw}");
            let back = percent_from_brightness(raw, 10, 250);
            assert!(back <= MAX_PERCENT);
            if percent == 0 {
                assert_eq!(back, 0);
            }
            if percent == 100 {
                assert_eq!(back, 100);
            }
        }
    }

    #[test]
    fn wmi_percent_maps_and_clamps_the_property() {
        assert_eq!(wmi_percent(0), 0);
        assert_eq!(wmi_percent(37), 37);
        assert_eq!(wmi_percent(100), 100);
        assert_eq!(wmi_percent(150), 100, "an over-range property clamps");
        assert_eq!(wmi_brightness(0), 0);
        assert_eq!(wmi_brightness(64), 64);
        assert_eq!(wmi_brightness(100), 100);
        assert_eq!(wmi_brightness(180), 100, "an over-range write clamps");
    }

    #[test]
    fn ddc_answer_skips_the_wmi_fallback() {
        let mut wmi_called = false;
        let snapshot = resolve(
            || Ok(42),
            || {
                wmi_called = true;
                Err(WmiFailure::Apartment)
            },
        );
        assert!(snapshot.supported);
        assert_eq!(snapshot.percent, Some(42));
        assert!(snapshot.reason.is_none());
        assert!(!wmi_called, "a DDC/CI answer must not pay for COM");
    }

    #[test]
    fn ddc_refusal_falls_back_to_wmi() {
        let snapshot = resolve(|| Err(DdcFailure::NoPhysicalMonitors), || Ok(73));
        assert!(snapshot.supported);
        assert_eq!(snapshot.percent, Some(73));
        assert!(snapshot.reason.is_none());
    }

    #[test]
    fn both_refusals_keep_both_exact_reasons() {
        let snapshot = resolve(
            || Err(DdcFailure::NoBrightness { code: 31 }),
            || Err(WmiFailure::NoInstance),
        );
        assert!(!snapshot.supported);
        assert_eq!(snapshot.percent, None);
        let reason = snapshot.reason.as_deref().unwrap_or_default();
        assert!(reason.contains("DDC/CI"), "{reason}");
        assert!(reason.contains("Win32 error 31"), "{reason}");
        assert!(reason.contains("WmiMonitorBrightness"), "{reason}");
    }

    #[test]
    fn wmi_write_failure_is_reported_when_ddc_also_refuses() {
        let snapshot = resolve(
            || Err(DdcFailure::NoPhysicalMonitors),
            || Err(WmiFailure::Write(String::from("access denied"))),
        );
        assert!(!snapshot.supported);
        assert_eq!(snapshot.percent, None);
        let reason = snapshot.reason.as_deref().unwrap_or_default();
        assert!(reason.contains("WmiSetBrightness failed"), "{reason}");
        assert!(reason.contains("access denied"), "{reason}");
    }

    #[test]
    fn primitive_variants_carry_the_tag_and_value() {
        let timeout = variant_u32(1);
        // SAFETY: the test reads the tag it just set and its matching member.
        unsafe {
            assert_eq!(timeout.Anonymous.Anonymous.vt, VT_I4);
            assert_eq!(timeout.Anonymous.Anonymous.Anonymous.lVal, 1);
        }
        let brightness = variant_u8(72);
        // SAFETY: the test reads the tag it just set and its matching member.
        unsafe {
            assert_eq!(brightness.Anonymous.Anonymous.vt, VT_UI1);
            assert_eq!(brightness.Anonymous.Anonymous.Anonymous.bVal, 72);
        }
    }

    #[test]
    fn wmi_object_path_escapes_the_device_name() {
        assert_eq!(
            wmi_object_path("DISPLAY\\BOE0B70\\4&1&0_0"),
            "WmiMonitorBrightnessMethods.InstanceName=\"DISPLAY\\\\BOE0B70\\\\4&1&0_0\""
        );
        assert_eq!(
            wmi_object_path("A\"B"),
            "WmiMonitorBrightnessMethods.InstanceName=\"A\\\"B\""
        );
    }

    #[test]
    fn wmi_failure_display_names_the_stage() {
        assert!(WmiFailure::Apartment.to_string().contains("COM"));
        assert!(
            WmiFailure::NoInstance
                .to_string()
                .contains("WmiMonitorBrightness")
        );
        assert!(
            WmiFailure::Write(String::from("denied"))
                .to_string()
                .contains("WmiSetBrightness failed")
        );
    }

    #[test]
    fn unsupported_snapshot_names_the_reason() {
        let snapshot = BrightnessSnapshot::unsupported();
        assert!(!snapshot.supported);
        assert_eq!(snapshot.percent, None);
        assert_eq!(
            snapshot.reason.as_deref(),
            Some("This display does not expose brightness")
        );
    }

    #[test]
    fn empty_snapshot_claims_nothing_and_says_nothing() {
        let snapshot = BrightnessSnapshot::empty();
        assert!(!snapshot.supported);
        assert_eq!(snapshot.percent, None);
        assert!(snapshot.reason.is_none());
    }

    #[test]
    fn error_display_names_the_failure() {
        assert!(BrightnessError::Spawn.to_string().contains("thread"));
        assert!(
            BrightnessError::Runtime(String::from("dxva2.dll"))
                .to_string()
                .contains("dxva2.dll")
        );
    }
}
