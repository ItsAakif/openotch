//! Memory status, bounded process trimming and the deep RAM clean.
//!
//! Windows calls sit behind `cfg(target_os = "windows")`; the pure helpers
//! (`is_protected_process`, `select_top`, `percent_used`) compile everywhere
//! and are unit-tested. Trimming and deep cleaning change global system
//! state: call them from a worker thread, never from the UI thread, and only
//! after the user asks for them. The live Windows paths are not exercised by
//! the unit tests.
#![allow(unsafe_code)]

use std::collections::HashSet;
use std::fmt;

/// Largest process list [`top_processes`] returns, whatever limit is asked.
pub const MAX_TOP_PROCESSES: usize = 8;

/// Process image names, without the `.exe` suffix, that are never trimmed.
const PROTECTED_NAMES: &[&str] = &[
    "Idle",
    "System",
    "Registry",
    "smss",
    "csrss",
    "wininit",
    "services",
    "lsass",
    "dwm",
    "audiodg",
    "Memory Compression",
    "fontdrvhost",
    "sihost",
];

/// Physical memory as reported by `GlobalMemoryStatusEx`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryStatus {
    /// Installed physical memory, in bytes.
    pub total_bytes: u64,
    /// Physical memory Windows reports as available, in bytes.
    pub available_bytes: u64,
    /// `total_bytes - available_bytes`, in bytes.
    pub used_bytes: u64,
    /// Physical memory in use, in percent (`0..=100`).
    pub load_percent: u8,
}

/// One process row for the memory panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcessMemory {
    /// Process identifier from the Toolhelp snapshot.
    pub pid: u32,
    /// Executable image name, for example `explorer.exe`.
    pub name: String,
    /// Current working set, in bytes.
    pub working_set_bytes: u64,
}

/// One step of [`deep_clean`] with its honest outcome.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeepStep {
    /// Human-readable step name.
    pub name: &'static str,
    /// Whether the step completed without an error status.
    pub ok: bool,
    /// NTSTATUS or OS error text for the step.
    pub detail: String,
}

/// Result of the deep clean, step by step.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeepCleanReport {
    /// Every step that was attempted, in order.
    pub steps: Vec<DeepStep>,
    /// Whether the current process token is elevated.
    pub elevated: bool,
}

/// Result of trimming user processes, optionally including the deep clean.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrimReport {
    /// Processes whose working set was trimmed successfully.
    pub processes: usize,
    /// Processes that could not be opened or trimmed.
    pub processes_failed: usize,
    /// Deep-clean outcome; `steps` is empty unless a deep clean was requested.
    pub deep: DeepCleanReport,
    /// Available memory gained across the trim, in bytes.
    pub freed_estimate_bytes: u64,
}

/// Why a memory operation could not run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MemoryError {
    /// A Windows API call failed with the given OS error code.
    Os {
        /// Name of the Windows call that failed.
        call: &'static str,
        /// Win32 error code returned by `GetLastError`.
        code: u32,
    },
    /// The memory APIs are only available on Windows.
    Unsupported,
}

impl MemoryError {
    /// Build an OS error for a failed Win32 call.
    fn os(call: &'static str, code: u32) -> Self {
        Self::Os { call, code }
    }
}

impl fmt::Display for MemoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Os { call, code } => write!(f, "{call} failed (OS error {code})"),
            Self::Unsupported => f.write_str("memory trimming is only available on Windows"),
        }
    }
}

impl std::error::Error for MemoryError {}

/// Whether a process is system-owned, this process, or on the protected list.
///
/// A trailing `.exe` on `name` is ignored and the comparison is ASCII
/// case-insensitive, matching the image names Toolhelp returns.
#[must_use]
pub fn is_protected_process(name: &str, pid: u32, own_pid: u32) -> bool {
    if pid == 0 || pid == 4 || pid == own_pid {
        return true;
    }
    let stem = strip_exe_suffix(name);
    PROTECTED_NAMES
        .iter()
        .any(|protected| stem.eq_ignore_ascii_case(protected))
}

/// Remove one trailing `.exe` suffix, compared ASCII case-insensitively.
fn strip_exe_suffix(name: &str) -> &str {
    let Some((stem, extension)) = name.rsplit_once('.') else {
        return name;
    };
    if extension.eq_ignore_ascii_case("exe") {
        stem
    } else {
        name
    }
}

/// Sort processes by working set, keep one row per pid and cap the list.
///
/// The cap is `limit` clamped to [`MAX_TOP_PROCESSES`]. Duplicate pids keep
/// the row with the largest working set; ties break on pid, then name.
#[must_use]
pub fn select_top(entries: Vec<ProcessMemory>, limit: usize) -> Vec<ProcessMemory> {
    let cap = limit.min(MAX_TOP_PROCESSES);
    if cap == 0 {
        return Vec::new();
    }
    let mut rows = entries;
    rows.sort_by(|left, right| {
        right
            .working_set_bytes
            .cmp(&left.working_set_bytes)
            .then(left.pid.cmp(&right.pid))
            .then_with(|| left.name.cmp(&right.name))
    });
    let mut seen = HashSet::with_capacity(rows.len());
    rows.retain(|row| seen.insert(row.pid));
    rows.truncate(cap);
    rows
}

/// Physical memory in use, in percent rounded to the nearest whole number.
///
/// Zero total memory and an available amount above the total both return `0`;
/// the result never exceeds `100`.
#[must_use]
pub fn percent_used(total_bytes: u64, available_bytes: u64) -> u8 {
    if total_bytes == 0 {
        return 0;
    }
    let used = total_bytes.saturating_sub(available_bytes);
    let total = u128::from(total_bytes);
    let percent = (u128::from(used) * 100 + total / 2) / total;
    u8::try_from(percent.min(100)).unwrap_or(100)
}

/// Convert text to NUL-terminated UTF-16 units.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Decode a NUL-terminated UTF-16 buffer, replacing invalid code units.
fn wide_to_string(units: &[u16]) -> String {
    let len = units
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(units.len());
    String::from_utf16_lossy(&units[..len])
}

/// Format an NTSTATUS with its symbolic name when it is a known one.
fn ntstatus_text(status: i32) -> String {
    let unsigned = status as u32;
    let name = match unsigned {
        0x0000_0000 => Some("STATUS_SUCCESS"),
        0xC000_0002 => Some("STATUS_NOT_IMPLEMENTED"),
        0xC000_0003 => Some("STATUS_INVALID_INFO_CLASS"),
        0xC000_0004 => Some("STATUS_INFO_LENGTH_MISMATCH"),
        0xC000_0022 => Some("STATUS_ACCESS_DENIED"),
        0xC000_0061 => Some("STATUS_PRIVILEGE_NOT_HELD"),
        0xC000_00BB => Some("STATUS_NOT_SUPPORTED"),
        _ => None,
    };
    match name {
        Some(name) => format!("NTSTATUS 0x{unsigned:08X} ({name})"),
        None => format!("NTSTATUS 0x{unsigned:08X}"),
    }
}

/// Read physical memory status once.
///
/// # Errors
///
/// Returns [`MemoryError::Os`] when `GlobalMemoryStatusEx` fails and
/// [`MemoryError::Unsupported`] on non-Windows targets.
pub fn status() -> Result<MemoryStatus, MemoryError> {
    #[cfg(target_os = "windows")]
    {
        sys::status()
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err(MemoryError::Unsupported)
    }
}

/// List the top user processes by working set, largest first.
///
/// `limit` is clamped to [`MAX_TOP_PROCESSES`]. Protected, system and this
/// process are skipped; a process that cannot be opened is left out rather
/// than failing the list.
///
/// # Errors
///
/// Returns [`MemoryError::Os`] when the process snapshot fails and
/// [`MemoryError::Unsupported`] on non-Windows targets.
pub fn top_processes(limit: usize) -> Result<Vec<ProcessMemory>, MemoryError> {
    #[cfg(target_os = "windows")]
    {
        sys::top_processes(limit)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = limit;
        Err(MemoryError::Unsupported)
    }
}

/// Trim the working set of every eligible user process.
///
/// Each process is trimmed with `EmptyWorkingSet`, falling back to
/// `SetProcessWorkingSetSize(-1, -1)`; processes that cannot be opened or
/// trimmed are counted in `processes_failed`. Protected, system and this
/// process are never touched. When `include_deep` is true the deep clean runs
/// afterwards on the same call. Run this off the UI thread.
///
/// # Errors
///
/// Returns [`MemoryError::Os`] when the process snapshot fails and
/// [`MemoryError::Unsupported`] on non-Windows targets.
pub fn trim_processes(include_deep: bool) -> Result<TrimReport, MemoryError> {
    #[cfg(target_os = "windows")]
    {
        sys::trim_processes(include_deep)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = include_deep;
        Err(MemoryError::Unsupported)
    }
}

/// Trim this process's own working set; best effort.
///
/// Calls `SetProcessWorkingSetSize(GetCurrentProcess(), -1, -1)` and ignores
/// the result. Call it on a worker thread, not from the UI thread, because
/// trimming the caller's own working set faults pages back in on next use.
pub fn trim_self() {
    #[cfg(target_os = "windows")]
    {
        sys::trim_self();
    }
}

/// Run the privileged deep clean with the current process token.
///
/// Enables `SeProfileSingleProcessPrivilege` and `SeIncreaseQuotaPrivilege`,
/// then asks the kernel to empty working sets, flush the modified list, purge
/// standby lists, minimize the file cache and reconcile the registry cache.
/// Steps run even when the token is not elevated; each step reports its own
/// NTSTATUS, and nothing is marked successful unless the call succeeded.
#[must_use]
pub fn deep_clean() -> DeepCleanReport {
    #[cfg(target_os = "windows")]
    {
        sys::deep_clean()
    }
    #[cfg(not(target_os = "windows"))]
    {
        DeepCleanReport {
            steps: vec![DeepStep {
                name: "windows memory lists",
                ok: false,
                detail: String::from("unsupported on this platform"),
            }],
            elevated: false,
        }
    }
}

/// Trim user processes, run the deep clean and trim this process; the
/// one-call clean for the memory panel.
///
/// # Errors
///
/// Returns [`MemoryError`] when the process snapshot fails; see
/// [`trim_processes`].
pub fn clean_ram() -> Result<TrimReport, MemoryError> {
    let report = trim_processes(true)?;
    trim_self();
    Ok(report)
}

/// Entry point for the elevated `--clean-ram` helper process.
///
/// Prints one summary line to stdout and returns exit code `0` when the clean
/// completed, or `1` when it failed to start.
pub fn run_clean_ram_helper() -> i32 {
    match clean_ram() {
        Ok(report) => {
            let failed_steps = report.deep.steps.iter().filter(|step| !step.ok).count();
            let freed_mib = report.freed_estimate_bytes as f64 / (1024.0 * 1024.0);
            println!(
                "openotch clean-ram: trimmed {} processes ({} failed), deep steps {} ({} failed), freed about {freed_mib:.1} MiB, elevated={}",
                report.processes,
                report.processes_failed,
                report.deep.steps.len(),
                failed_steps,
                report.deep.elevated,
            );
            0
        }
        Err(error) => {
            println!("openotch clean-ram: failed: {error}");
            1
        }
    }
}

#[cfg(target_os = "windows")]
mod sys {
    use std::collections::HashSet;
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::ptr::{from_mut, null, null_mut};

    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_NOT_ALL_ASSIGNED, ERROR_SUCCESS, GetLastError, HANDLE,
        INVALID_HANDLE_VALUE, LUID, SetLastError,
    };
    use windows_sys::Win32::Security::{
        AdjustTokenPrivileges, GetTokenInformation, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW,
        SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES, TOKEN_ELEVATION, TOKEN_PRIVILEGES,
        TOKEN_QUERY, TokenElevation,
    };
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows_sys::Win32::System::ProcessStatus::{
        EmptyWorkingSet, GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_SET_QUOTA, SetProcessWorkingSetSize,
    };

    use super::{
        DeepCleanReport, DeepStep, MemoryError, MemoryStatus, ProcessMemory, TrimReport,
        is_protected_process, ntstatus_text, percent_used, select_top, wide, wide_to_string,
    };

    /// `SystemMemoryListInformation` class and its list commands.
    const MEMORY_LIST_CLASS: u32 = 80;
    const EMPTY_WORKING_SETS: u32 = 2;
    const FLUSH_MODIFIED_LIST: u32 = 3;
    const PURGE_STANDBY_LIST: u32 = 4;
    const PURGE_LOW_PRIORITY_STANDBY: u32 = 5;
    /// `SystemFileCacheInformation` class.
    const FILE_CACHE_CLASS: u32 = 21;
    /// `SystemCombinePhysicalMemoryInformation` class.
    const COMBINE_PHYSICAL_MEMORY_CLASS: u32 = 130;
    /// `SystemRegistryReconciliationInformation` class.
    const REGISTRY_RECONCILIATION_CLASS: u32 = 155;

    /// Privileges the deep clean tries to enable on the current token.
    const CLEAN_PRIVILEGES: [&str; 2] = [
        "SeProfileSingleProcessPrivilege",
        "SeIncreaseQuotaPrivilege",
    ];

    /// `NtSetSystemInformation` resolved from `ntdll.dll`.
    type NtSetSystemInformation = unsafe extern "system" fn(u32, *mut c_void, u32) -> i32;
    /// `NtQuerySystemInformation` resolved from `ntdll.dll`.
    type NtQuerySystemInformation =
        unsafe extern "system" fn(u32, *mut c_void, u32, *mut u32) -> i32;

    /// Kernel helpers resolved from the loaded `ntdll.dll`.
    struct Nt {
        set: Option<NtSetSystemInformation>,
        query: Option<NtQuerySystemInformation>,
    }

    /// Layout of the class-21 `SYSTEM_FILECACHE_INFORMATION` buffer.
    ///
    /// The kernel fills every field during the query; only the two
    /// working-set limits are replaced before the buffer is passed back.
    #[repr(C)]
    #[derive(Default)]
    #[allow(dead_code)]
    struct SystemFileCacheInformation {
        current_size: usize,
        peak_size: usize,
        page_fault_count: u32,
        minimum_working_set: usize,
        maximum_working_set: usize,
        current_in_use: usize,
        peak_in_use: usize,
    }

    /// Owns a closeable Win32 handle and closes it exactly once on drop.
    struct OwnedHandle(HANDLE);

    impl OwnedHandle {
        /// Wrap a handle returned by `OpenProcess` or `OpenProcessToken`.
        fn new(raw: HANDLE) -> Option<Self> {
            if raw.is_null() { None } else { Some(Self(raw)) }
        }

        /// Wrap a snapshot handle, rejecting both null and `INVALID_HANDLE_VALUE`.
        fn snapshot(raw: HANDLE) -> Option<Self> {
            if raw.is_null() || raw == INVALID_HANDLE_VALUE {
                None
            } else {
                Some(Self(raw))
            }
        }

        /// Return the raw handle for the duration of one call.
        const fn raw(&self) -> HANDLE {
            self.0
        }
    }

    impl Drop for OwnedHandle {
        fn drop(&mut self) {
            // SAFETY: the handle came from a successful open or snapshot call
            // and is closed once here. A failed close has no recovery path.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }

    /// One row of the Toolhelp process snapshot.
    struct ProcessEntry {
        pid: u32,
        name: String,
    }

    /// Read this thread's last-error code directly after a failing call.
    fn last_error() -> u32 {
        // SAFETY: GetLastError reads this thread's last-error value set by the
        // Win32 call immediately before it.
        unsafe { GetLastError() }
    }

    /// Read `GlobalMemoryStatusEx` and derive used bytes and load percent.
    pub(super) fn status() -> Result<MemoryStatus, MemoryError> {
        let mut raw = MEMORYSTATUSEX {
            dwLength: size_of::<MEMORYSTATUSEX>() as u32,
            ..MEMORYSTATUSEX::default()
        };
        // SAFETY: `raw` is initialised, writable, and its `dwLength` names its
        // own size as `GlobalMemoryStatusEx` requires.
        let succeeded = unsafe { GlobalMemoryStatusEx(&mut raw) };
        if succeeded == 0 {
            return Err(MemoryError::os("GlobalMemoryStatusEx", last_error()));
        }
        let total_bytes = raw.ullTotalPhys;
        let available_bytes = raw.ullAvailPhys.min(total_bytes);
        let used_bytes = total_bytes.saturating_sub(available_bytes);
        Ok(MemoryStatus {
            total_bytes,
            available_bytes,
            used_bytes,
            load_percent: percent_used(total_bytes, available_bytes),
        })
    }

    /// Open a process with the given access rights, or `None` on failure.
    fn open_process(pid: u32, access: u32) -> Option<OwnedHandle> {
        // SAFETY: OpenProcess takes plain values and returns a null handle on
        // failure; no inherit handle is requested.
        let raw = unsafe { OpenProcess(access, 0, pid) };
        OwnedHandle::new(raw)
    }

    /// Snapshot every process, returning its pid and image name.
    fn enumerate_processes() -> Result<Vec<ProcessEntry>, MemoryError> {
        // SAFETY: the snapshot call takes flags and an ignored pid; the
        // returned handle is validated before use.
        let snapshot =
            OwnedHandle::snapshot(unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) })
                .ok_or_else(|| MemoryError::os("CreateToolhelp32Snapshot", last_error()))?;
        let mut raw = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..PROCESSENTRY32W::default()
        };
        // SAFETY: `raw` is writable with `dwSize` set to its own size.
        let first = unsafe { Process32FirstW(snapshot.raw(), &mut raw) };
        if first == 0 {
            return Err(MemoryError::os("Process32FirstW", last_error()));
        }
        let mut entries = Vec::new();
        loop {
            entries.push(ProcessEntry {
                pid: raw.th32ProcessID,
                name: wide_to_string(&raw.szExeFile),
            });
            // SAFETY: same writable `PROCESSENTRY32W`; a zero return ends the
            // enumeration.
            let next = unsafe { Process32NextW(snapshot.raw(), &mut raw) };
            if next == 0 {
                break;
            }
        }
        Ok(entries)
    }

    /// Read one process's working set, or `None` when it cannot be queried.
    fn process_working_set(pid: u32) -> Option<u64> {
        let handle = open_process(pid, PROCESS_QUERY_LIMITED_INFORMATION)?;
        let mut counters = PROCESS_MEMORY_COUNTERS {
            cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            ..PROCESS_MEMORY_COUNTERS::default()
        };
        // SAFETY: `handle` is a live process handle and `counters` is a sized,
        // writable buffer with `cb` set to its own size.
        let succeeded = unsafe { GetProcessMemoryInfo(handle.raw(), &mut counters, counters.cb) };
        if succeeded == 0 {
            return None;
        }
        u64::try_from(counters.WorkingSetSize).ok()
    }

    /// Build the bounded top-process list from a fresh snapshot.
    pub(super) fn top_processes(limit: usize) -> Result<Vec<ProcessMemory>, MemoryError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let entries = enumerate_processes()?;
        let own_pid = std::process::id();
        let mut rows = Vec::new();
        let mut seen = HashSet::new();
        for entry in entries {
            if !seen.insert(entry.pid) || is_protected_process(&entry.name, entry.pid, own_pid) {
                continue;
            }
            let Some(working_set_bytes) = process_working_set(entry.pid) else {
                continue;
            };
            rows.push(ProcessMemory {
                pid: entry.pid,
                name: entry.name,
                working_set_bytes,
            });
        }
        Ok(select_top(rows, limit))
    }

    /// Trim one process handle with `EmptyWorkingSet`, then the size call.
    fn trim_handle(handle: HANDLE) -> bool {
        // SAFETY: `handle` is a live process handle opened with
        // `PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA`.
        let emptied = unsafe { EmptyWorkingSet(handle) };
        if emptied != 0 {
            return true;
        }
        // SAFETY: same handle; `usize::MAX` is `(SIZE_T)-1` for both limits,
        // which asks Windows to trim the working set.
        let sized = unsafe { SetProcessWorkingSetSize(handle, usize::MAX, usize::MAX) };
        sized != 0
    }

    /// Open and trim one user process.
    fn trim_one(pid: u32) -> bool {
        let access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA;
        let Some(handle) = open_process(pid, access) else {
            return false;
        };
        trim_handle(handle.raw())
    }

    /// Trim every eligible user process, then optionally run the deep clean.
    pub(super) fn trim_processes(include_deep: bool) -> Result<TrimReport, MemoryError> {
        let before = status().ok().map(|reading| reading.available_bytes);
        let entries = enumerate_processes()?;
        let own_pid = std::process::id();
        let mut seen = HashSet::new();
        let mut processes = 0usize;
        let mut processes_failed = 0usize;
        for entry in entries {
            if !seen.insert(entry.pid) || is_protected_process(&entry.name, entry.pid, own_pid) {
                continue;
            }
            if trim_one(entry.pid) {
                processes += 1;
            } else {
                processes_failed += 1;
            }
        }
        let deep = if include_deep {
            deep_clean()
        } else {
            DeepCleanReport {
                steps: Vec::new(),
                elevated: is_elevated(),
            }
        };
        let after = status().ok().map(|reading| reading.available_bytes);
        let freed_estimate_bytes = match (before, after) {
            (Some(before), Some(after)) => after.saturating_sub(before),
            _ => 0,
        };
        Ok(TrimReport {
            processes,
            processes_failed,
            deep,
            freed_estimate_bytes,
        })
    }

    /// Trim this process's own working set; best effort.
    pub(super) fn trim_self() {
        // SAFETY: GetCurrentProcess returns a pseudo-handle that needs no
        // close, and `usize::MAX` is `(SIZE_T)-1` for both limits.
        let _ = unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
    }

    /// Resolve `NtSetSystemInformation` and `NtQuerySystemInformation`.
    fn resolve_nt() -> Nt {
        let missing = Nt {
            set: None,
            query: None,
        };
        let module_name = wide("ntdll.dll");
        // SAFETY: `module_name` is a NUL-terminated wide string; the call does
        // not load a missing module and returns null on failure.
        let module = unsafe { GetModuleHandleW(module_name.as_ptr()) };
        if module.is_null() {
            return missing;
        }
        // SAFETY: `module` is a loaded module handle and both export names are
        // static NUL-terminated byte strings.
        let set_raw = unsafe { GetProcAddress(module, c"NtSetSystemInformation".as_ptr().cast()) };
        // SAFETY: same loaded module handle and static export name.
        let query_raw =
            unsafe { GetProcAddress(module, c"NtQuerySystemInformation".as_ptr().cast()) };
        Nt {
            set: set_raw.map(nt_set_from),
            query: query_raw.map(nt_query_from),
        }
    }

    /// Reinterpret the resolved `NtSetSystemInformation` export pointer.
    fn nt_set_from(function: unsafe extern "system" fn() -> isize) -> NtSetSystemInformation {
        // SAFETY: ntdll exports NtSetSystemInformation with this exact
        // system-call signature and the pointer was resolved by name.
        unsafe {
            std::mem::transmute::<unsafe extern "system" fn() -> isize, NtSetSystemInformation>(
                function,
            )
        }
    }

    /// Reinterpret the resolved `NtQuerySystemInformation` export pointer.
    fn nt_query_from(function: unsafe extern "system" fn() -> isize) -> NtQuerySystemInformation {
        // SAFETY: ntdll exports NtQuerySystemInformation with this exact
        // system-call signature and the pointer was resolved by name.
        unsafe {
            std::mem::transmute::<unsafe extern "system" fn() -> isize, NtQuerySystemInformation>(
                function,
            )
        }
    }

    /// Whether the current process token is elevated.
    fn is_elevated() -> bool {
        let mut raw_token = null_mut();
        // SAFETY: `raw_token` is a writable out pointer and GetCurrentProcess
        // is a pseudo-handle.
        let opened = unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut raw_token) };
        if opened == 0 {
            return false;
        }
        let Some(token) = OwnedHandle::new(raw_token) else {
            return false;
        };
        let mut elevation = TOKEN_ELEVATION::default();
        let mut returned = 0u32;
        // SAFETY: `elevation` is a writable `TOKEN_ELEVATION` with its size
        // passed, and `returned` is a valid out pointer.
        let succeeded = unsafe {
            GetTokenInformation(
                token.raw(),
                TokenElevation,
                from_mut(&mut elevation).cast(),
                size_of::<TOKEN_ELEVATION>() as u32,
                &mut returned,
            )
        };
        succeeded != 0 && elevation.TokenIsElevated != 0
    }

    /// Enable one named privilege on the process token.
    fn enable_privilege(token: HANDLE, privilege: &str) -> Result<(), String> {
        let name = wide(privilege);
        let mut luid = LUID::default();
        // SAFETY: `name` is NUL-terminated UTF-16 and `luid` is writable.
        let looked_up = unsafe { LookupPrivilegeValueW(null(), name.as_ptr(), &mut luid) };
        if looked_up == 0 {
            return Err(format!(
                "{privilege}: LookupPrivilegeValueW failed (OS error {})",
                last_error()
            ));
        }
        let state = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES {
                Luid: luid,
                Attributes: SE_PRIVILEGE_ENABLED,
            }],
        };
        let length = size_of::<TOKEN_PRIVILEGES>() as u32;
        // SAFETY: SetLastError resets this thread's last-error value so the
        // post-call check cannot read a stale code.
        unsafe { SetLastError(ERROR_SUCCESS) };
        // SAFETY: `token` is a live token handle with adjust access and
        // `state` describes one enabled privilege for the call.
        let adjusted =
            unsafe { AdjustTokenPrivileges(token, 0, &state, length, null_mut(), null_mut()) };
        if adjusted == 0 {
            return Err(format!(
                "{privilege}: AdjustTokenPrivileges failed (OS error {})",
                last_error()
            ));
        }
        // AdjustTokenPrivileges succeeds even when the privilege is not held,
        // so the documented check reads GetLastError as well.
        let code = last_error();
        if code == ERROR_NOT_ALL_ASSIGNED {
            return Err(format!(
                "{privilege}: not held by this token (OS error {code})"
            ));
        }
        if code != ERROR_SUCCESS {
            return Err(format!("{privilege}: OS error {code}"));
        }
        Ok(())
    }

    /// Enable both clean privileges and describe what happened.
    fn privileges_step() -> DeepStep {
        const NAME: &str = "enable privileges";
        let mut raw_token = null_mut();
        // SAFETY: `raw_token` is a writable out pointer and GetCurrentProcess
        // is a pseudo-handle.
        let opened = unsafe {
            OpenProcessToken(
                GetCurrentProcess(),
                TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
                &mut raw_token,
            )
        };
        if opened == 0 {
            return DeepStep {
                name: NAME,
                ok: false,
                detail: format!("OpenProcessToken failed (OS error {})", last_error()),
            };
        }
        let Some(token) = OwnedHandle::new(raw_token) else {
            return DeepStep {
                name: NAME,
                ok: false,
                detail: String::from("OpenProcessToken returned a null token"),
            };
        };
        let mut enabled = Vec::new();
        let mut failures = Vec::new();
        for privilege in CLEAN_PRIVILEGES {
            match enable_privilege(token.raw(), privilege) {
                Ok(()) => enabled.push(privilege),
                Err(reason) => failures.push(reason),
            }
        }
        if failures.is_empty() {
            DeepStep {
                name: NAME,
                ok: true,
                detail: format!("enabled {}", enabled.join(", ")),
            }
        } else {
            DeepStep {
                name: NAME,
                ok: false,
                detail: failures.join("; "),
            }
        }
    }

    /// Build a step from an NTSTATUS, never claiming success for a failure.
    fn nt_step(name: &'static str, status: i32) -> DeepStep {
        DeepStep {
            name,
            ok: status >= 0,
            detail: ntstatus_text(status),
        }
    }

    /// Step used when ntdll did not expose `NtSetSystemInformation`.
    fn missing_set_step(name: &'static str) -> DeepStep {
        DeepStep {
            name,
            ok: false,
            detail: String::from("NtSetSystemInformation was not found in ntdll.dll"),
        }
    }

    /// Issue one class-80 memory-list command.
    fn memory_list_step(nt: &Nt, name: &'static str, command: u32) -> DeepStep {
        let Some(set) = nt.set else {
            return missing_set_step(name);
        };
        let mut command = command;
        // SAFETY: class 80 reads one ULONG command from the valid stack
        // buffer whose size is passed.
        let status = unsafe {
            set(
                MEMORY_LIST_CLASS,
                from_mut(&mut command).cast(),
                size_of::<u32>() as u32,
            )
        };
        nt_step(name, status)
    }

    /// Query, then minimize, the system file cache working set (class 21).
    fn file_cache_step(nt: &Nt) -> DeepStep {
        const NAME: &str = "minimize file cache";
        let Some(set) = nt.set else {
            return missing_set_step(NAME);
        };
        let Some(query) = nt.query else {
            return DeepStep {
                name: NAME,
                ok: false,
                detail: String::from("NtQuerySystemInformation was not found in ntdll.dll"),
            };
        };
        let mut info = SystemFileCacheInformation::default();
        let mut returned = 0u32;
        let length = size_of::<SystemFileCacheInformation>() as u32;
        // SAFETY: class 21 writes into the sized, writable `info` buffer and
        // `returned` is a valid out pointer.
        let status = unsafe {
            query(
                FILE_CACHE_CLASS,
                from_mut(&mut info).cast(),
                length,
                &mut returned,
            )
        };
        if status < 0 {
            return nt_step(NAME, status);
        }
        // `(SIZE_T)-1` for both limits tells the cache manager to minimize the
        // file cache working set; every other field stays as queried.
        info.minimum_working_set = usize::MAX;
        info.maximum_working_set = usize::MAX;
        // SAFETY: same valid buffer and length, now with minimized limits.
        let status = unsafe { set(FILE_CACHE_CLASS, from_mut(&mut info).cast(), length) };
        nt_step(NAME, status)
    }

    /// Ask the kernel to combine the physical memory lists (class 130).
    fn combine_memory_step(nt: &Nt) -> DeepStep {
        const NAME: &str = "combine physical memory";
        let Some(set) = nt.set else {
            return missing_set_step(NAME);
        };
        let mut flags = 0u32;
        // SAFETY: class 130 takes one ULONG flags word from a valid buffer.
        let status = unsafe {
            set(
                COMBINE_PHYSICAL_MEMORY_CLASS,
                from_mut(&mut flags).cast(),
                size_of::<u32>() as u32,
            )
        };
        nt_step(NAME, status)
    }

    /// Best-effort registry cache reconciliation (class 155).
    fn registry_reconciliation_step(nt: &Nt) -> DeepStep {
        const NAME: &str = "registry reconciliation";
        let Some(set) = nt.set else {
            return missing_set_step(NAME);
        };
        // SAFETY: class 155 takes no input buffer; a null pointer with zero
        // length asks Windows to reconcile the registry cache.
        let status = unsafe { set(REGISTRY_RECONCILIATION_CLASS, null_mut(), 0) };
        nt_step(NAME, status)
    }

    /// Run every deep-clean step and report each outcome honestly.
    pub(super) fn deep_clean() -> DeepCleanReport {
        let elevated = is_elevated();
        let nt = resolve_nt();
        let steps = vec![
            privileges_step(),
            memory_list_step(&nt, "empty working sets", EMPTY_WORKING_SETS),
            memory_list_step(&nt, "flush modified list", FLUSH_MODIFIED_LIST),
            memory_list_step(&nt, "purge standby list", PURGE_STANDBY_LIST),
            memory_list_step(
                &nt,
                "purge low-priority standby",
                PURGE_LOW_PRIORITY_STANDBY,
            ),
            file_cache_step(&nt),
            combine_memory_step(&nt),
            registry_reconciliation_step(&nt),
        ];
        DeepCleanReport { steps, elevated }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn process(pid: u32, name: &str, working_set_bytes: u64) -> ProcessMemory {
        ProcessMemory {
            pid,
            name: String::from(name),
            working_set_bytes,
        }
    }

    #[test]
    fn zero_total_memory_is_zero_percent() {
        assert_eq!(percent_used(0, 0), 0);
        assert_eq!(percent_used(0, 1024), 0);
    }

    #[test]
    fn available_above_total_is_zero_percent() {
        assert_eq!(percent_used(100, 200), 0);
        assert_eq!(percent_used(100, 100), 0);
    }

    #[test]
    fn percent_used_rounds_to_nearest() {
        assert_eq!(percent_used(1_000, 500), 50);
        assert_eq!(percent_used(1_000, 0), 100);
        assert_eq!(percent_used(1_000, 1), 100);
        // 2/3 of memory in use rounds to 67, not 66.
        assert_eq!(percent_used(300, 100), 67);
        // One third in use rounds to 33.
        assert_eq!(percent_used(300, 200), 33);
    }

    #[test]
    fn percent_used_handles_large_memory_without_overflow() {
        let total = 128 * 1024 * 1024 * 1024u64;
        assert_eq!(percent_used(total, total / 4), 75);
        assert_eq!(percent_used(total, total / 2), 50);
        assert_eq!(percent_used(u64::MAX, 0), 100);
    }

    #[test]
    fn system_and_own_pids_are_protected() {
        assert!(is_protected_process("anything.exe", 0, 1234));
        assert!(is_protected_process("anything.exe", 4, 1234));
        assert!(is_protected_process("openotch.exe", 1234, 1234));
        assert!(!is_protected_process("openotch.exe", 4321, 1234));
    }

    #[test]
    fn protected_names_match_with_or_without_exe_and_any_case() {
        for name in [
            "smss.exe",
            "SMSS.EXE",
            "csrss.exe",
            "wininit.exe",
            "services.exe",
            "lsass.exe",
            "dwm.exe",
            "audiodg.exe",
            "fontdrvhost.exe",
            "sihost.exe",
            "Memory Compression",
            "memory compression",
            "Registry",
            "System",
            "Idle",
        ] {
            assert!(
                is_protected_process(name, 1000, 1234),
                "{name} must be protected"
            );
        }
    }

    #[test]
    fn user_processes_are_not_protected() {
        for name in ["explorer.exe", "openotch.exe", "notepad.exe", "chrome.exe"] {
            assert!(
                !is_protected_process(name, 1000, 1234),
                "{name} must stay eligible"
            );
        }
        // Only an exact protected stem counts, not a prefix or other extension.
        assert!(!is_protected_process("my-smss.exe", 1000, 1234));
        assert!(!is_protected_process("smss.dll", 1000, 1234));
    }

    #[test]
    fn select_top_sorts_descending_and_caps_at_eight() {
        let entries = vec![
            process(1, "a.exe", 10),
            process(2, "b.exe", 50),
            process(3, "c.exe", 30),
            process(4, "d.exe", 90),
            process(5, "e.exe", 20),
            process(6, "f.exe", 80),
            process(7, "g.exe", 70),
            process(8, "h.exe", 60),
            process(9, "i.exe", 40),
            process(10, "j.exe", 5),
        ];
        let top = select_top(entries, 50);
        assert_eq!(top.len(), MAX_TOP_PROCESSES);
        let sizes: Vec<u64> = top.iter().map(|row| row.working_set_bytes).collect();
        assert_eq!(sizes, vec![90, 80, 70, 60, 50, 40, 30, 20]);
        assert_eq!(top[0].pid, 4);
    }

    #[test]
    fn select_top_respects_smaller_limit_and_zero() {
        let entries = vec![process(1, "a.exe", 10), process(2, "b.exe", 20)];
        let top = select_top(entries.clone(), 1);
        assert_eq!(top.len(), 1);
        assert_eq!(top[0].pid, 2);
        assert!(select_top(entries, 0).is_empty());
    }

    #[test]
    fn select_top_dedupes_pid_keeping_largest_working_set() {
        let entries = vec![
            process(7, "first.exe", 10),
            process(7, "second.exe", 40),
            process(8, "other.exe", 20),
        ];
        let top = select_top(entries, 8);
        assert_eq!(top.len(), 2);
        assert_eq!(top[0].pid, 7);
        assert_eq!(top[0].working_set_bytes, 40);
        assert_eq!(top[1].pid, 8);
    }

    #[test]
    fn select_top_breaks_ties_on_pid_then_name() {
        let entries = vec![
            process(9, "z.exe", 100),
            process(3, "b.exe", 100),
            process(3, "a.exe", 100),
        ];
        let top = select_top(entries, 8);
        assert_eq!(top.len(), 2);
        assert_eq!(top[0].pid, 3);
        assert_eq!(top[0].name, "a.exe");
        assert_eq!(top[1].pid, 9);
    }

    #[test]
    fn wide_adds_nul_and_round_trips() {
        let units = wide("ntdll.dll");
        assert_eq!(units.last(), Some(&0));
        assert_eq!(wide_to_string(&units), "ntdll.dll");
    }

    #[test]
    fn wide_to_string_stops_at_first_nul() {
        let units = [b'A' as u16, b'B' as u16, 0, b'C' as u16];
        assert_eq!(wide_to_string(&units), "AB");
        assert_eq!(wide_to_string(&[]), "");
        let full = [b'x' as u16, b'y' as u16];
        assert_eq!(wide_to_string(&full), "xy");
    }

    #[test]
    fn ntstatus_text_names_known_codes_and_keeps_unknown_hex() {
        assert_eq!(ntstatus_text(0), "NTSTATUS 0x00000000 (STATUS_SUCCESS)");
        assert_eq!(
            ntstatus_text(0xC000_0022u32 as i32),
            "NTSTATUS 0xC0000022 (STATUS_ACCESS_DENIED)"
        );
        assert_eq!(
            ntstatus_text(0xC000_0061u32 as i32),
            "NTSTATUS 0xC0000061 (STATUS_PRIVILEGE_NOT_HELD)"
        );
        assert_eq!(ntstatus_text(0x4000_0001), "NTSTATUS 0x40000001");
    }

    #[test]
    fn memory_error_display_is_actionable() {
        let error = MemoryError::os("GlobalMemoryStatusEx", 5);
        assert_eq!(
            error.to_string(),
            "GlobalMemoryStatusEx failed (OS error 5)"
        );
        assert_eq!(
            MemoryError::Unsupported.to_string(),
            "memory trimming is only available on Windows"
        );
    }
}
