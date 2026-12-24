//! End-task target selection and guarded process termination.
//!
//! Candidate window handles arrive foreground-first from the roster. Closed
//! handles and windows whose live process no longer matches the app are
//! skipped, duplicate process ids collapse, and only then are the app's live
//! processes reopened and terminated after the conservative guards pass.
//! Target selection and image matching are pure and unit-tested without
//! Win32; every process call stays on the app-menu worker thread.

#![allow(unsafe_code)]

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, QueryFullProcessImageNameW,
    TerminateProcess,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowThreadProcessId, IsWindow};

use super::super::AppId;
use super::{guard_process, guard_shell_class, has_window, window_class};

/// One candidate window's facts for end-task target selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct WindowCandidate {
    /// Opaque window handle from the roster.
    pub(super) hwnd: i64,
    /// Owning process id, or `0` when unknown.
    pub(super) pid: u32,
    /// Whether the handle still names a live window.
    pub(super) live: bool,
    /// Whether the live process still belongs to the app being acted on.
    pub(super) owned: bool,
}

/// Pick the distinct live process ids to terminate from the app's candidates.
///
/// Candidates arrive foreground-first. Closed handles and windows whose
/// process no longer matches the app are skipped, so a stale first handle
/// falls through to the next live window; duplicate process ids collapse to
/// the first live window that names them. The own process is never a target:
/// a live own-process window is refused with the existing message.
pub(super) fn select_end_task_targets(
    candidates: &[WindowCandidate],
    own_pid: u32,
) -> Result<Vec<u32>, String> {
    let mut targets: Vec<u32> = Vec::new();
    let mut own_window = false;
    for candidate in candidates {
        if !candidate.live || !candidate.owned || candidate.hwnd == 0 || candidate.pid == 0 {
            continue;
        }
        if candidate.pid == own_pid {
            own_window = true;
            continue;
        }
        if !targets.contains(&candidate.pid) {
            targets.push(candidate.pid);
        }
    }
    if own_window {
        return Err(String::from("Openotch cannot end its own process"));
    }
    if targets.is_empty() {
        return Err(String::from("The app window has closed"));
    }
    Ok(targets)
}

/// Whether a live process image still belongs to the app the menu targets.
///
/// Desktop roster identities are the lowercase executable path, so the image
/// must match it. Packaged (`shell:AppsFolder\\...`), pid-only and synthetic
/// identities carry no executable path and keep the conservative process
/// guards alone.
pub(super) fn process_owned_by(image: &str, app_id: &AppId) -> bool {
    let id = app_id.as_str();
    let is_path = id.contains(":\\") || id.starts_with("\\\\");
    !is_path || image.to_lowercase() == id
}

/// Read one running process's image path for the same-app check.
fn process_image(pid: u32) -> Result<String, String> {
    // SAFETY: `pid` came from a live window; the query-only handle is closed
    // before returning and never leaked.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return Err(String::from("Windows refused access to end this app"));
        }
        let image = query_process_image(process);
        CloseHandle(process);
        image
    }
}

/// Terminate the app's live candidate windows' processes after the guards.
///
/// Closed handles and windows whose process no longer matches the app are
/// skipped; the remaining distinct live process ids are terminated once each.
/// Success is returned only after every targeted process accepted
/// `TerminateProcess`.
pub(super) fn end_task(app: &AppId, hwnds: &[i64]) -> Result<(), String> {
    if !has_window(hwnds) {
        return Err(String::from("This app has no running window to end"));
    }
    let own_pid = std::process::id();
    let mut candidates: Vec<WindowCandidate> = Vec::with_capacity(hwnds.len());
    for &hwnd in hwnds {
        if hwnd == 0 {
            continue;
        }
        let window = hwnd as HWND;
        // SAFETY: `window` is an opaque snapshot handle; every call below is a
        // read, and the process handle opened for the image check is closed
        // before the next candidate.
        let candidate = unsafe {
            if IsWindow(window) == 0 {
                WindowCandidate {
                    hwnd,
                    pid: 0,
                    live: false,
                    owned: false,
                }
            } else {
                guard_shell_class(&window_class(window)?)?;
                let mut pid: u32 = 0;
                GetWindowThreadProcessId(window, &mut pid);
                if pid == 0 {
                    return Err(String::from("The app process could not be identified"));
                }
                let image = process_image(pid)?;
                guard_process(pid, own_pid, &image)?;
                WindowCandidate {
                    hwnd,
                    pid,
                    live: true,
                    owned: process_owned_by(&image, app),
                }
            }
        };
        candidates.push(candidate);
    }
    for pid in select_end_task_targets(&candidates, own_pid)? {
        terminate_process(pid)?;
    }
    Ok(())
}

/// Terminate one verified live process, reopening it for termination.
fn terminate_process(pid: u32) -> Result<(), String> {
    // SAFETY: `pid` came from a live window whose process image matched the
    // target app; the handle is closed before returning and never leaked.
    unsafe {
        let process = OpenProcess(
            PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION,
            0,
            pid,
        );
        if process.is_null() {
            return Err(String::from("Windows refused access to end this app"));
        }
        let outcome = end_opened_process(process, pid);
        CloseHandle(process);
        outcome
    }
}

/// Read a process image through an already opened query handle.
fn query_process_image(process: HANDLE) -> Result<String, String> {
    let mut buffer = [0u16; 1024];
    let mut length = buffer.len() as u32;
    // SAFETY: `process` is a live handle opened with
    // PROCESS_QUERY_LIMITED_INFORMATION and `buffer` is writable for its length.
    let ok = unsafe { QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut length) };
    if ok == 0 {
        return Err(String::from(
            "The app process could not be verified, so it was not ended",
        ));
    }
    Ok(String::from_utf16_lossy(&buffer[..length as usize]))
}

/// Verify a process image and terminate it, using an already opened handle.
fn end_opened_process(process: HANDLE, pid: u32) -> Result<(), String> {
    let image = query_process_image(process)?;
    guard_process(pid, std::process::id(), &image)?;
    // SAFETY: `process` is a live handle opened with PROCESS_TERMINATE and the
    // guards above accepted the process.
    if unsafe { TerminateProcess(process, 1) } == 0 {
        return Err(String::from("Windows refused to end this app"));
    }
    Ok(())
}
