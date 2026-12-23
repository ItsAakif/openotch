//! Low-level Win32 helpers for the production preview host.
//!
//! LIVE ONLY. Every function here runs on the `openotch-preview` worker thread
//! and is compiled but never constructed in tests or headless scenes: window
//! filtering, DWM thumbnail registration and cleanup, token elevation checks,
//! verified activation and DIP-to-pixel geometry. Every unsafe call carries a
//! `SAFETY` comment naming the invariant that makes it sound.

#![allow(unsafe_code)]

use std::ffi::c_void;
use std::mem::size_of;
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT, SIZE};
use windows_sys::Win32::Graphics::Dwm::{
    DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION, DWM_TNP_VISIBLE,
    DWMWA_CLOAKED, DwmGetWindowAttribute, DwmQueryThumbnailSourceSize, DwmRegisterThumbnail,
    DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
};
use windows_sys::Win32::System::Threading::{
    AttachThreadInput, GetCurrentThreadId, OpenProcess, OpenProcessToken,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FLASHW_ALL, FLASHW_TIMERNOFG, FLASHWINFO, FlashWindowEx, GW_OWNER, GWL_EXSTYLE,
    GetForegroundWindow, GetWindow, GetWindowDisplayAffinity, GetWindowLongW, GetWindowRect,
    GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow,
    IsWindowVisible, SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindowAsync, SwitchToThisWindow,
    WDA_NONE, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};

use super::model::{RawPreviewWindow, SourceKind, classify_source};
use super::{MIN_THUMBNAIL_SIDE_PX, PreviewCardSpec, PreviewRect, PreviewWindowId};
use crate::taskbar::enumerate::{
    SHELL_CLASSES, class_name, process_image_path, resolve_identity, window_aumid,
};

/// Longest window title read from Windows, in UTF-16 units.
const TITLE_CHARS: usize = 512;
/// Most top-level windows inspected in one enumeration pass; bounds memory.
const MAX_ENUMERATED_WINDOWS: usize = 512;
/// Longest wait for the foreground change to take effect, in milliseconds.
const FOREGROUND_WAIT_MS: u64 = 250;
/// Poll step while waiting for the foreground change, in milliseconds.
const FOREGROUND_STEP_MS: u64 = 5;
/// Flash count when Windows refuses the foreground request.
const FLASH_COUNT: u32 = 3;

/// One enumerated top-level window with its owning process.
pub(super) struct Candidate {
    /// Raw source handle as an opaque integer.
    pub(super) raw: i64,
    /// Owning process id captured for later close verification.
    pub(super) pid: u32,
    /// Pure model row used for grouping and card selection.
    pub(super) preview: RawPreviewWindow,
}

/// `EnumWindows` callback: inspect and keep one bounded candidate.
pub(super) unsafe extern "system" fn collect_candidate(window: HWND, lparam: LPARAM) -> i32 {
    // SAFETY: `lparam` is the live vector pointer supplied by
    // `query_windows`; the callback runs synchronously during that call.
    let candidates = unsafe { &mut *(lparam as *mut Vec<Candidate>) };
    if candidates.len() < MAX_ENUMERATED_WINDOWS
        && let Some(candidate) = inspect_candidate(window)
    {
        candidates.push(candidate);
    }
    1
}

/// Apply the taskbar-eligible filter and resolve one window's identity.
///
/// Every window with a positive rectangle stays a DWM thumbnail candidate,
/// including minimized windows with off-screen rects, composition-only
/// no-redirection surfaces and small sources; registration decides any icon
/// fallback. A minimized window with an invalid rect keeps its card as an
/// icon-only last resort, while other invalid rects are skipped as before.
fn inspect_candidate(window: HWND) -> Option<Candidate> {
    let mut pid = 0u32;
    // SAFETY: `window` is a handle supplied by `EnumWindows` and `pid` is writable.
    unsafe {
        GetWindowThreadProcessId(window, &mut pid);
    }
    if pid == 0 || pid == std::process::id() {
        return None;
    }
    // SAFETY: read-only style/visibility/owner queries on a live enumerated window.
    let (visible, style, owner) = unsafe {
        (
            IsWindowVisible(window) != 0,
            GetWindowLongW(window, GWL_EXSTYLE) as u32,
            GetWindow(window, GW_OWNER),
        )
    };
    if !visible {
        return None;
    }
    let unowned_non_tool = owner.is_null() && style & WS_EX_TOOLWINDOW == 0;
    let app_window = style & WS_EX_APPWINDOW != 0;
    if !(unowned_non_tool || app_window) {
        return None;
    }
    if is_cloaked(window) {
        return None;
    }
    let mut affinity = 0u32;
    // SAFETY: `affinity` is writable; capture-excluded or monitor-only windows
    // are skipped so a thumbnail never leaks protected pixels.
    let affinity_ok = unsafe { GetWindowDisplayAffinity(window, &mut affinity) } != 0;
    if affinity_ok && affinity != WDA_NONE {
        return None;
    }
    let class = class_name(window);
    if SHELL_CLASSES
        .iter()
        .any(|shell| shell.eq_ignore_ascii_case(&class))
    {
        return None;
    }
    // SAFETY: read-only minimized query on a live enumerated window.
    let minimized = unsafe { IsIconic(window) } != 0;
    let mut rect = RECT::default();
    // SAFETY: `rect` is writable on a live enumerated window.
    let have_rect = unsafe { GetWindowRect(window, &mut rect) } != 0;
    let source_width = i64::from(rect.right) - i64::from(rect.left);
    let source_height = i64::from(rect.bottom) - i64::from(rect.top);
    let source = classify_source(have_rect, minimized, source_width, source_height);
    if source == SourceKind::Skip {
        return None;
    }
    let icon_only = source == SourceKind::IconOnly;
    // SAFETY: read-only title length query on a live enumerated window.
    let length = unsafe { GetWindowTextLengthW(window) };
    if length <= 0 {
        return None;
    }
    let mut buffer = [0u16; TITLE_CHARS];
    let capacity = buffer.len().min(length as usize + 1);
    // SAFETY: `buffer` has room for `capacity` UTF-16 units and the window
    // handle stays live for this synchronous call.
    let copied = unsafe { GetWindowTextW(window, buffer.as_mut_ptr(), capacity as i32) };
    if copied <= 0 {
        return None;
    }
    let title = String::from_utf16_lossy(&buffer[..copied as usize]);
    if title.trim().is_empty() {
        return None;
    }
    // SAFETY: the window stays live for this enumeration pass and the property
    // store call only reads the window's Shell properties.
    let aumid = unsafe { window_aumid(window) };
    let path = process_image_path(pid);
    let (group, _name, _icon) = resolve_identity(aumid.as_deref(), path.as_deref(), pid);
    let elevated_or_protected = is_elevated_or_protected(pid);
    let raw = window as isize as i64;
    Some(Candidate {
        raw,
        pid,
        preview: RawPreviewWindow {
            hwnd: raw,
            group,
            title,
            minimized,
            elevated_or_protected,
            icon_only,
        },
    })
}

/// Whether DWM reports the window cloaked (other virtual desktop, suspended).
fn is_cloaked(window: HWND) -> bool {
    let mut cloaked = 0u32;
    // SAFETY: `cloaked` is a writable DWORD and the attribute expects a DWORD.
    let queried = unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED as u32,
            &mut cloaked as *mut u32 as *mut c_void,
            size_of::<u32>() as u32,
        )
    };
    queried >= 0 && cloaked != 0
}

/// Whether the process is elevated, protected or unreachable for thumbnails.
fn is_elevated_or_protected(pid: u32) -> bool {
    // SAFETY: read-only token/elevation queries on a live pid from our own
    // enumeration; every opened handle is closed before returning.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return true;
        }
        let mut token = std::ptr::null_mut();
        let opened = OpenProcessToken(process, TOKEN_QUERY, &mut token) != 0;
        let _ = CloseHandle(process);
        if !opened || token.is_null() {
            return true;
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut returned = 0u32;
        let queried = GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut TOKEN_ELEVATION as *mut c_void,
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned,
        ) != 0;
        let _ = CloseHandle(token);
        !queried || elevation.TokenIsElevated != 0
    }
}

/// Register one DWM thumbnail from `source` into `host` and size it to `hole`.
pub(super) fn register_thumbnail(host: HWND, source: HWND, hole: RECT) -> Result<isize, String> {
    if source.is_null() {
        return Err(String::from("the preview window has closed"));
    }
    // SAFETY: `host` and `source` are live handles; `visible` is checked before
    // registering and a thumbnail is never registered for a hidden window.
    let visible = unsafe { IsWindow(source) != 0 && IsWindowVisible(source) != 0 };
    if !visible {
        return Err(String::from("the preview window is not visible"));
    }
    let mut thumb: isize = 0;
    // SAFETY: `thumb` is writable; on success DWM owns the thumbnail until
    // `DwmUnregisterThumbnail` is called with this handle.
    let registered = unsafe { DwmRegisterThumbnail(host, source, &mut thumb) };
    if registered < 0 || thumb == 0 {
        return Err(String::from("DWM refused the preview thumbnail"));
    }
    let mut size = SIZE { cx: 0, cy: 0 };
    // SAFETY: `size` is writable and `thumb` is a live thumbnail handle.
    let queried = unsafe { DwmQueryThumbnailSourceSize(thumb, &mut size) };
    let min_side = i32::try_from(MIN_THUMBNAIL_SIDE_PX).unwrap_or(64);
    if queried < 0 || size.cx < min_side || size.cy < min_side {
        unregister_thumbnail(thumb);
        return Err(String::from("the preview thumbnail source is too small"));
    }
    if update_thumbnail(thumb, hole).is_err() {
        unregister_thumbnail(thumb);
        return Err(String::from("DWM refused the preview thumbnail layout"));
    }
    Ok(thumb)
}

/// Point one registered thumbnail at its destination rectangle.
pub(super) fn update_thumbnail(thumb: isize, hole: RECT) -> Result<(), String> {
    let properties = DWM_THUMBNAIL_PROPERTIES {
        dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY,
        rcDestination: hole,
        rcSource: RECT::default(),
        opacity: 255,
        fVisible: 1,
        fSourceClientAreaOnly: 0,
    };
    // SAFETY: `thumb` is a live thumbnail handle owned by this thread and
    // `properties` is a live value for the call.
    let updated = unsafe { DwmUpdateThumbnailProperties(thumb, &properties) };
    if updated < 0 {
        Err(String::from("DWM refused the preview thumbnail layout"))
    } else {
        Ok(())
    }
}

/// Unregister one DWM thumbnail handle, ignoring failures during cleanup.
pub(super) fn unregister_thumbnail(thumb: isize) {
    if thumb != 0 {
        // SAFETY: `thumb` came from `DwmRegisterThumbnail` on this thread and
        // is unregistered at most once; a refusal during cleanup changes nothing.
        unsafe {
            let _ = DwmUnregisterThumbnail(thumb);
        }
    }
}

/// Show the window and bring it to the foreground through the verified pipeline.
///
/// Restores a minimized window asynchronously, then tries
/// `SetForegroundWindow`, `SwitchToThisWindow` and an `AttachThreadInput`
/// fallback, waiting a bounded moment after each for the background change and
/// checking the window is not cloaked. If Windows still refuses, the taskbar
/// button flashes as a visible cue and the refusal becomes a typed error.
pub(super) fn activate_pipeline(window: HWND) -> Result<(), String> {
    if window.is_null() {
        return Err(String::from("the preview window is no longer available"));
    }
    // SAFETY: `window` is a raw handle from our own enumeration; every call is
    // a bounded read or a documented activation request on the worker thread.
    unsafe {
        if IsWindow(window) == 0 {
            return Err(String::from("the app window has closed"));
        }
        if IsIconic(window) != 0 {
            let _ = ShowWindowAsync(window, SW_RESTORE);
        } else {
            let _ = ShowWindowAsync(window, SW_SHOW);
        }
        if GetForegroundWindow() == window {
            return Ok(());
        }
        let _ = SetForegroundWindow(window);
        if wait_for_foreground(window) {
            return Ok(());
        }
        SwitchToThisWindow(window, 1);
        if wait_for_foreground(window) {
            return Ok(());
        }
        let current_thread = GetCurrentThreadId();
        let foreground = GetForegroundWindow();
        let foreground_thread = if foreground.is_null() {
            0
        } else {
            GetWindowThreadProcessId(foreground, std::ptr::null_mut())
        };
        let attached = foreground_thread != 0
            && foreground_thread != current_thread
            && AttachThreadInput(current_thread, foreground_thread, 1) != 0;
        let _ = SetForegroundWindow(window);
        if attached {
            let _ = AttachThreadInput(current_thread, foreground_thread, 0);
        }
        if wait_for_foreground(window) {
            return Ok(());
        }
        let flash = FLASHWINFO {
            cbSize: size_of::<FLASHWINFO>() as u32,
            hwnd: window,
            dwFlags: FLASHW_ALL | FLASHW_TIMERNOFG,
            uCount: FLASH_COUNT,
            dwTimeout: 0,
        };
        let _ = FlashWindowEx(&flash);
        Err(String::from(
            "Windows did not allow foreground for this app",
        ))
    }
}

/// Wait a bounded moment for `window` to become the foreground window.
fn wait_for_foreground(window: HWND) -> bool {
    let deadline = Instant::now() + Duration::from_millis(FOREGROUND_WAIT_MS);
    loop {
        // SAFETY: read-only foreground query.
        if unsafe { GetForegroundWindow() } == window {
            return true;
        }
        if is_cloaked(window) || Instant::now() >= deadline {
            return false;
        }
        thread::sleep(Duration::from_millis(FOREGROUND_STEP_MS));
    }
}

/// Convert a raw window id back to its handle inside the platform crate.
pub(super) fn raw_hwnd(window: PreviewWindowId) -> HWND {
    window.raw() as usize as HWND
}

/// Logical DPI of the popup, falling back to 96 before the first placement.
pub(super) fn host_dpi(host: HWND) -> u32 {
    // SAFETY: `host` is the live popup owned by this worker thread.
    let dpi = unsafe { GetDpiForWindow(host) };
    if dpi >= 48 { dpi } else { 96 }
}

/// Convert logical points to physical pixels at `dpi`.
fn dip_to_px(value: f32, dpi: u32) -> i32 {
    (value * dpi as f32 / 96.0).round() as i32
}

/// The popup rectangle on the desktop in physical pixels.
///
/// `spec.origin` is display-local DIPs from the host monitor's top-left, the
/// same coordinate space as the Rune preview overlay's `OverlayPlacement::Rect`
/// on the primary display. The host popup lives on that monitor, so scaling by
/// its DPI yields desktop pixels without adding a monitor offset; bars on a
/// secondary display remain the documented single-popup limitation.
pub(super) fn popup_pixels(spec: &PreviewCardSpec, dpi: u32) -> (i32, i32, i32, i32) {
    let x = dip_to_px(spec.origin.x_dip, dpi);
    let y = dip_to_px(spec.origin.y_dip, dpi);
    let width = dip_to_px(spec.size.width_dip, dpi);
    let height = dip_to_px(spec.size.height_dip, dpi);
    (x, y, width, height)
}

/// One thumbnail hole rectangle in popup-local physical pixels.
pub(super) fn hole_rect_pixels(hole: PreviewRect, dpi: u32) -> RECT {
    RECT {
        left: dip_to_px(hole.left_dip, dpi),
        top: dip_to_px(hole.top_dip, dpi),
        right: dip_to_px(hole.right_dip, dpi),
        bottom: dip_to_px(hole.bottom_dip, dpi),
    }
}

/// Whether `point` is inside the half-open rectangle `rect`.
pub(super) fn rect_contains(rect: RECT, point: POINT) -> bool {
    point.x >= rect.left && point.x < rect.right && point.y >= rect.top && point.y < rect.bottom
}
