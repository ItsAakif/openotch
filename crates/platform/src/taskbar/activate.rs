//! Restore, focus and minimize one top-level window.
//!
//! Activation is a short Win32 sequence on the caller's worker thread: it never
//! attaches input queues, elevates, launches a process or performs file I/O.
//! Pressing an app whose window is already foreground minimizes it; any other
//! press restores a minimized window and asks Windows for the foreground. A
//! refusal is a typed reason, never a silent no-op.

#![allow(unsafe_code)]

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, IsIconic, IsWindow, PostMessageW, SMTO_ABORTIFHUNG, SMTO_BLOCK,
    SW_MINIMIZE, SW_RESTORE, SendMessageTimeoutW, SetForegroundWindow, ShowWindowAsync,
    SwitchToThisWindow, WM_CLOSE, WM_NULL,
};

use super::TaskbarError;

/// Longest wait for the target to answer a `WM_NULL`, in milliseconds.
const READY_TIMEOUT_MS: u32 = 250;

/// Focus the window, or minimize it when it is already foreground.
///
/// Returns `true` when the press minimized an already-foreground window and
/// `false` when it restored or focused the window.
///
/// # Errors
///
/// Returns [`TaskbarError::Unavailable`] when the handle is gone, the window
/// does not answer within the timeout, or Windows refuses the foreground.
pub fn activate_window(hwnd: i64) -> Result<bool, TaskbarError> {
    let window = hwnd as HWND;
    if window.is_null() {
        return Err(TaskbarError::unavailable(
            "the app window handle is invalid",
        ));
    }
    // SAFETY: `window` is an opaque handle from our own snapshot; every call
    // below is a read or a non-blocking window-state request.
    unsafe {
        if IsWindow(window) == 0 {
            return Err(TaskbarError::unavailable("the app window has closed"));
        }
        if GetForegroundWindow() == window {
            let _ = ShowWindowAsync(window, SW_MINIMIZE);
            return Ok(true);
        }
        if IsIconic(window) != 0 {
            let _ = ShowWindowAsync(window, SW_RESTORE);
            // `ShowWindowAsync` posts the restore to the owning thread. Wait a
            // bounded moment so the following foreground request targets a
            // restored window; this is the worker thread, never a frame.
            let deadline = std::time::Instant::now() + std::time::Duration::from_millis(250);
            while IsIconic(window) != 0 && std::time::Instant::now() < deadline {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
        let mut answer = 0usize;
        let ready = SendMessageTimeoutW(
            window,
            WM_NULL,
            0,
            0,
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            READY_TIMEOUT_MS,
            &mut answer,
        );
        if ready == 0 {
            return Err(TaskbarError::unavailable(
                "the app is not responding, so it could not be brought forward",
            ));
        }
        if SetForegroundWindow(window) == 0 && GetForegroundWindow() != window {
            // Windows may refuse the foreground request for a background
            // process even when the user just clicked one of its overlays.
            // The shell's own Alt+Tab switch is the documented-safe final
            // attempt; it never attaches input or elevates. Verification below
            // still turns a real refusal into a typed reason.
            SwitchToThisWindow(window, 1);
        }
        if GetForegroundWindow() != window {
            return Err(TaskbarError::unavailable(
                "Windows did not allow foreground for this app",
            ));
        }
    }
    Ok(false)
}

/// Ask one window to close, exactly like the taskbar's Close command.
///
/// The request is posted, never forced: the app keeps its save prompt and may
/// refuse to close. A closed handle is a typed reason instead of a silent no-op.
///
/// # Errors
///
/// Returns [`TaskbarError::Unavailable`] when the handle is gone or Windows
/// refuses the posted request.
pub fn close_window(hwnd: i64) -> Result<(), TaskbarError> {
    let window = hwnd as HWND;
    if window.is_null() {
        return Err(TaskbarError::unavailable(
            "the app window handle is invalid",
        ));
    }
    // SAFETY: `window` is an opaque handle from our own snapshot; `WM_CLOSE`
    // asks the owning thread to close it and never touches the frame loop.
    unsafe {
        if IsWindow(window) == 0 {
            return Err(TaskbarError::unavailable("the app window has closed"));
        }
        if PostMessageW(window, WM_CLOSE, 0, 0) == 0 {
            return Err(TaskbarError::unavailable(
                "the app window refused the close request",
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_errors_name_the_refusal() {
        assert!(
            TaskbarError::unavailable("Windows did not allow foreground for this app")
                .to_string()
                .contains("foreground")
        );
        assert!(
            activate_window(0).is_err(),
            "a null handle is a typed error, not a no-op"
        );
    }

    /// Live evidence: enumerate the desktop, focus Notepad, minimize it with a
    /// second press, then restore it. Run with Notepad open:
    /// `cargo test -p openotch-platform live_notepad -- --ignored`.
    #[test]
    #[ignore = "requires a live Notepad window on the desktop"]
    fn live_notepad_restores_focuses_and_minimizes() {
        let snapshot = crate::taskbar::enumerate_snapshot().expect("enumeration must succeed");
        let app = snapshot
            .apps
            .iter()
            .find(|app| {
                app.name.to_lowercase().contains("notepad")
                    || app.id.as_str().to_lowercase().contains("notepad")
            })
            .expect("open Notepad before running this live test");
        let hwnd = app
            .windows
            .first()
            .expect("Notepad must have a window")
            .hwnd;
        // Normalize a previous live run that left Notepad foreground.
        warm_foreground_input();
        // SAFETY: a read-only foreground query on an opaque snapshot handle.
        if unsafe { GetForegroundWindow() } == hwnd as HWND {
            let _ = activate_window(hwnd);
        }
        warm_foreground_input();
        assert!(
            !activate_window(hwnd).expect("focusing Notepad must succeed"),
            "the first press focuses instead of minimizing"
        );
        assert!(
            activate_window(hwnd).expect("minimizing Notepad must succeed"),
            "a second press minimizes the foreground window"
        );
        // `ShowWindowAsync` posts the minimize; wait for it before pressing
        // again, just as a human would.
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(500);
        while unsafe { GetForegroundWindow() } == hwnd as HWND
            && std::time::Instant::now() < deadline
        {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        warm_foreground_input();
        assert!(
            !activate_window(hwnd).expect("restoring Notepad must succeed"),
            "a third press restores and focuses it again"
        );
    }

    /// Simulate the user input a real overlay click provides, so the test
    /// process is allowed to change the foreground window. Test-only.
    fn warm_foreground_input() {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            KEYEVENTF_KEYUP, VK_MENU, keybd_event,
        };
        // SAFETY: a test-only Alt press/release; no window or state is held.
        unsafe {
            keybd_event(VK_MENU as u8, 0, 0, 0);
            keybd_event(VK_MENU as u8, 0, KEYEVENTF_KEYUP, 0);
        }
    }
}
