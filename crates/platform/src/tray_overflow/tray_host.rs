//! Minimal `Shell_TrayWnd` tray host for hidden-icon capture.
//!
//! Adapted concept and wire protocol from RustyFiles (MIT License, Copyright
//! (c) 2026 Özer Güzel): Openotch owns a hidden, topmost `Shell_TrayWnd`
//! window that intercepts `Shell_NotifyIcon` `WM_COPYDATA` messages, forwards
//! every message untouched to the next `Shell_TrayWnd` (another host or
//! Explorer) and keeps its own bounded model of the icons so the tray-overflow
//! flyout can show real icon pixels and click them even when the stock taskbar
//! is hidden. All Win32 work runs on the dedicated `openotch-tray-host`
//! message-loop thread; the wire parser, model transitions, handle widening
//! and pixel conversion are pure and unit tested without creating a window.

#![allow(unsafe_code)]

use std::ffi::c_void;
use std::mem::size_of;
use std::ptr;
use std::sync::{Mutex, OnceLock, mpsc};
use std::time::Duration;

use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, GetDIBits, GetObjectW, HBITMAP, HDC,
};
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, EnumWindows, FindWindowExW, GetClassNameW,
    GetIconInfo, GetMessageW, GetWindowThreadProcessId, HICON, HWND_BROADCAST, HWND_MESSAGE,
    HWND_TOPMOST, ICONINFO, IsWindow, MSG, PostMessageW, PostQuitMessage, RegisterClassExW,
    RegisterWindowMessageW, SMTO_ABORTIFHUNG, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SendMessageTimeoutW, SendNotifyMessageW, SetWindowPos, TranslateMessage, UnregisterClassW,
    WM_COPYDATA, WM_DESTROY, WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP,
};
use windows_sys::core::BOOL;

use super::tray_wire::{
    DEFAULT_ICON_NAME, HostModel, MAX_PAYLOAD_BYTES, ParsedNotification, SHELL_NOTIFY_ICON_DATA,
    apply_mask_alpha, apply_parsed, bgra_to_rgba, click_message, fit_tray_icon, icon_count,
    is_shell_indicator_key, parse_notification, resolve_copy_data_result, sanitize_text,
    snapshot_live_icons, widen_handle,
};
use super::{TrayIcon, TrayIconImage};

/// Hidden window class the taskbar and `Shell_NotifyIcon` look for.
const TRAY_WINDOW_CLASS: &str = "Shell_TrayWnd";
/// Hidden window title; never shown, only aids diagnostics.
const TRAY_WINDOW_TITLE: &str = "Openotch Tray Host";
/// Largest source bitmap read before downscaling, in pixels per side.
const MAX_ICON_SOURCE_SIDE: i32 = 256;
/// Bound on waiting for the host window to be created.
const HOST_START_TIMEOUT: Duration = Duration::from_secs(2);
/// Settle window after the `TaskbarCreated` broadcast before the first snapshot.
const HOST_SETTLE: Duration = Duration::from_millis(300);
/// Bound on forwarding one `WM_COPYDATA` to the next `Shell_TrayWnd`.
const FORWARD_TIMEOUT_MS: u32 = 4000;
/// Bound on message-only windows notified of `TaskbarCreated`.
const MAX_MESSAGE_ONLY_WINDOWS: usize = 512;

// ---------------------------------------------------------------------------
// Win32 icon extraction
// ---------------------------------------------------------------------------

/// Extract straight-alpha RGBA pixels from one wire `HICON` while the sender waits.
fn extract_icon(handle_bits: u32) -> Option<TrayIconImage> {
    if handle_bits == 0 {
        return None;
    }
    let hicon = handle_bits as i32 as isize as HICON;
    let mut info = ICONINFO::default();
    // SAFETY: the HICON belongs to the blocked sender and is live for the call.
    let ok = unsafe { GetIconInfo(hicon, &mut info) };
    if ok == 0 {
        return None;
    }
    let result = extract_bitmap(info.hbmColor, info.hbmMask);
    // SAFETY: GetIconInfo created these bitmaps for us and they are deleted once.
    unsafe {
        if !info.hbmColor.is_null() {
            DeleteObject(info.hbmColor);
        }
        if !info.hbmMask.is_null() {
            DeleteObject(info.hbmMask);
        }
    }
    result
}

/// Read the colour bitmap plus optional AND mask into a bounded RGBA image.
fn extract_bitmap(color: HBITMAP, mask: HBITMAP) -> Option<TrayIconImage> {
    if color.is_null() {
        return None;
    }
    let mut bitmap = BITMAP::default();
    // SAFETY: the colour bitmap is live and `bitmap` is a writable local.
    let got = unsafe {
        GetObjectW(
            color,
            size_of::<BITMAP>() as i32,
            &mut bitmap as *mut BITMAP as *mut c_void,
        )
    };
    if got == 0 {
        return None;
    }
    let width = bitmap.bmWidth;
    let height = bitmap.bmHeight;
    if width <= 0 || height <= 0 || width > MAX_ICON_SOURCE_SIDE || height > MAX_ICON_SOURCE_SIDE {
        return None;
    }
    let (width, height) = (width as u32, height as u32);
    let byte_len = (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(4)?;
    let mut buffer = vec![0u8; byte_len];
    let mut header = BITMAPINFO::default();
    header.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    header.bmiHeader.biWidth = width as i32;
    header.bmiHeader.biHeight = -(height as i32);
    header.bmiHeader.biPlanes = 1;
    header.bmiHeader.biBitCount = 32;
    header.bmiHeader.biCompression = BI_RGB;
    // SAFETY: a null DC asks for a generic compatible device context.
    let dc = unsafe { CreateCompatibleDC(ptr::null_mut()) };
    if dc.is_null() {
        return None;
    }
    // SAFETY: the DC and colour bitmap are live; the buffer holds width*height
    // pixels of 32-bit BGRA and the header describes it.
    let lines = unsafe {
        GetDIBits(
            dc,
            color,
            0,
            height,
            buffer.as_mut_ptr() as *mut c_void,
            &mut header,
            DIB_RGB_COLORS,
        )
    };
    let result = if lines == 0 {
        None
    } else {
        let mut rgba = bgra_to_rgba(&buffer);
        if rgba.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 0) {
            match read_mask_bits(dc, mask, width, height) {
                Some((bits, stride)) => apply_mask_alpha(&mut rgba, &bits, stride, width, height),
                None => {
                    for pixel in rgba.as_chunks_mut::<4>().0 {
                        pixel[3] = 255;
                    }
                }
            }
        }
        fit_tray_icon(rgba, width, height)
    };
    // SAFETY: the DC was created above and is deleted once.
    unsafe {
        DeleteDC(dc);
    }
    result
}

/// Read a 1-bpp AND mask into a top-down bit buffer and its row stride.
fn read_mask_bits(dc: HDC, mask: HBITMAP, width: u32, height: u32) -> Option<(Vec<u8>, usize)> {
    if mask.is_null() || width == 0 || height == 0 {
        return None;
    }
    let mut bitmap = BITMAP::default();
    // SAFETY: the mask bitmap is live and `bitmap` is a writable local.
    let got = unsafe {
        GetObjectW(
            mask,
            size_of::<BITMAP>() as i32,
            &mut bitmap as *mut BITMAP as *mut c_void,
        )
    };
    if got == 0 || bitmap.bmWidth <= 0 || bitmap.bmHeight <= 0 {
        return None;
    }
    if bitmap.bmWidth as u32 != width || bitmap.bmHeight as u32 != height {
        return None;
    }
    let stride = (width.div_ceil(32) * 4) as usize;
    let length = stride.checked_mul(height as usize)?;
    let mut bits = vec![0u8; length];
    let mut header = BITMAPINFO::default();
    header.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    header.bmiHeader.biWidth = width as i32;
    header.bmiHeader.biHeight = -(height as i32);
    header.bmiHeader.biPlanes = 1;
    header.bmiHeader.biBitCount = 1;
    header.bmiHeader.biCompression = BI_RGB;
    // SAFETY: the DC and mask bitmap are live; the buffer holds stride*height
    // bytes for a top-down 1-bpp DIB.
    let lines = unsafe {
        GetDIBits(
            dc,
            mask,
            0,
            height,
            bits.as_mut_ptr() as *mut c_void,
            &mut header,
            DIB_RGB_COLORS,
        )
    };
    if lines == 0 {
        return None;
    }
    Some((bits, stride))
}

// ---------------------------------------------------------------------------
// Process names
// ---------------------------------------------------------------------------

/// The process id owning one window handle.
fn window_process_id(hwnd: HWND) -> Option<u32> {
    if hwnd.is_null() {
        return None;
    }
    let mut process_id: u32 = 0;
    // SAFETY: the handle may be stale; the call writes the pid or leaves it zero.
    let thread = unsafe { GetWindowThreadProcessId(hwnd, &mut process_id) };
    if thread == 0 && process_id == 0 {
        return None;
    }
    (process_id != 0).then_some(process_id)
}

/// Full executable path for one process id, bounded to 512 UTF-16 units.
fn process_image_path(process_id: u32) -> Option<String> {
    // SAFETY: opens a query-limited handle for the pid; it is closed below.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process_id) };
    if process.is_null() {
        return None;
    }
    let mut buffer = [0u16; 512];
    let mut length = buffer.len() as u32;
    // SAFETY: the buffer is writable for `length` units and the process handle
    // is live until CloseHandle.
    let ok = unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            buffer.as_mut_ptr(),
            &mut length,
        )
    };
    // SAFETY: the handle came from OpenProcess and is closed once.
    unsafe {
        CloseHandle(process);
    }
    if ok == 0 || length == 0 {
        return None;
    }
    let units = buffer.get(..length as usize)?;
    Some(String::from_utf16_lossy(units))
}

/// A readable fallback name from the owner process executable, e.g. `OneDrive`.
fn process_display_name(owner_hwnd_bits: u32) -> String {
    let hwnd = widen_handle(owner_hwnd_bits);
    let Some(process_id) = window_process_id(hwnd) else {
        return String::from(DEFAULT_ICON_NAME);
    };
    let Some(path) = process_image_path(process_id) else {
        return String::from(DEFAULT_ICON_NAME);
    };
    let file = path.rsplit(['\\', '/']).next().unwrap_or(&path);
    let stem = file
        .strip_suffix(".exe")
        .or_else(|| file.strip_suffix(".EXE"))
        .unwrap_or(file);
    let name = sanitize_text(stem);
    if name.is_empty() {
        String::from(DEFAULT_ICON_NAME)
    } else {
        name
    }
}

/// Whether one owner window belongs to `explorer.exe`.
fn window_owned_by_explorer(owner_hwnd_bits: u32) -> bool {
    let hwnd = widen_handle(owner_hwnd_bits);
    let Some(process_id) = window_process_id(hwnd) else {
        return false;
    };
    process_image_path(process_id).is_some_and(|path| {
        path.rsplit(['\\', '/'])
            .next()
            .is_some_and(|file| file.eq_ignore_ascii_case("explorer.exe"))
    })
}

// ---------------------------------------------------------------------------
// Host window thread
// ---------------------------------------------------------------------------

/// Process-wide icon model.
struct Shared {
    /// Bounded icon model behind one short-lived lock.
    model: Mutex<HostModel>,
}

/// The process-wide shared model.
fn shared() -> &'static Shared {
    static SHARED: OnceLock<Shared> = OnceLock::new();
    SHARED.get_or_init(|| Shared {
        model: Mutex::new(HostModel::default()),
    })
}

/// Whether the host window started (`Some(true)`), failed (`Some(false)`) or
/// has not been attempted yet.
static STARTED: OnceLock<bool> = OnceLock::new();

/// Encode one string as a NUL-terminated UTF-16 buffer.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Start the hidden `Shell_TrayWnd` host once and ask running apps to register
/// their tray icons again through a `TaskbarCreated` broadcast.
///
/// Returns `true` once the host window exists; unit tests always get `false`
/// and never create a window, register a class or broadcast.
pub fn ensure_started() -> bool {
    if cfg!(test) {
        return false;
    }
    let shared = shared();
    *STARTED.get_or_init(|| start_host(shared))
}

/// Spawn the host thread, wait bounded for its window, broadcast and settle.
fn start_host(shared: &'static Shared) -> bool {
    let (ready_tx, ready_rx) = mpsc::sync_channel::<isize>(1);
    let spawned = std::thread::Builder::new()
        .name(String::from("openotch-tray-host"))
        .spawn(move || run_host(ready_tx));
    if spawned.is_err() {
        eprintln!("openotch: tray host thread unavailable");
        return false;
    }
    // The join handle is dropped on purpose: the host owns the process-lifetime
    // message loop and exits with the process.
    match ready_rx.recv_timeout(HOST_START_TIMEOUT) {
        Ok(hwnd) if hwnd != 0 => {}
        _ => {
            eprintln!("openotch: tray host window unavailable");
            return false;
        }
    }
    broadcast_taskbar_created();
    std::thread::sleep(HOST_SETTLE);
    let count = shared
        .model
        .lock()
        .map(|model| icon_count(&model))
        .unwrap_or(0);
    eprintln!("openotch: tray host started with {count} icon(s)");
    true
}

/// Broadcast `TaskbarCreated` to top-level and message-only windows.
///
/// `SendNotifyMessageW` never blocks on another thread's window procedure, so
/// apps calling `Shell_NotifyIcon` in response reach our host window while the
/// settle sleep keeps this thread free to answer.
fn broadcast_taskbar_created() {
    let message = wide("TaskbarCreated");
    // SAFETY: the wide string is NUL-terminated and lives for the call.
    let registered = unsafe { RegisterWindowMessageW(message.as_ptr()) };
    if registered == 0 {
        return;
    }
    // SAFETY: HWND_BROADCAST with a registered message and null parameters is
    // the documented taskbar-restart notification.
    unsafe {
        SendNotifyMessageW(HWND_BROADCAST, registered, 0, 0);
    }
    // Message-only windows do not receive broadcasts; notify them directly,
    // bounded so a pathological enumeration cannot loop forever.
    let mut after: HWND = ptr::null_mut();
    for _ in 0..MAX_MESSAGE_ONLY_WINDOWS {
        // SAFETY: HWND_MESSAGE enumerates message-only windows after `after`.
        let window = unsafe { FindWindowExW(HWND_MESSAGE, after, ptr::null(), ptr::null()) };
        if window.is_null() {
            break;
        }
        // SAFETY: the window is live and SendNotifyMessage does not block.
        unsafe {
            SendNotifyMessageW(window, registered, 0, 0);
        }
        after = window;
    }
}

/// Create the hidden host window and pump its messages for the process lifetime.
fn run_host(ready: mpsc::SyncSender<isize>) {
    let class_name = wide(TRAY_WINDOW_CLASS);
    let title = wide(TRAY_WINDOW_TITLE);
    // SAFETY: a null module name asks for this process's module handle.
    let module = unsafe { GetModuleHandleW(ptr::null()) };
    let window_class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: Some(wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: module,
        hIcon: ptr::null_mut(),
        hCursor: ptr::null_mut(),
        hbrBackground: ptr::null_mut(),
        lpszMenuName: ptr::null(),
        lpszClassName: class_name.as_ptr(),
        hIconSm: ptr::null_mut(),
    };
    // SAFETY: the class name buffer outlives the registration on this frame and
    // the window procedure is a valid static callback.
    let atom = unsafe { RegisterClassExW(&window_class) };
    if atom == 0 {
        let _ = ready.send(0);
        return;
    }
    // SAFETY: the registered class and module are live; WS_POPUP without
    // WS_VISIBLE creates a hidden 1x1 window that never activates.
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            ptr::null_mut(),
            ptr::null_mut(),
            module,
            ptr::null(),
        )
    };
    if hwnd.is_null() {
        // SAFETY: the class was registered above in this process.
        unsafe {
            UnregisterClassW(class_name.as_ptr(), module);
        }
        let _ = ready.send(0);
        return;
    }
    // SAFETY: place the hidden host at the top of the topmost z-order so
    // FindWindowW(L"Shell_TrayWnd") from other processes finds it first.
    unsafe {
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
    let _ = ready.send(hwnd as isize);
    let mut message = MSG::default();
    loop {
        // SAFETY: the message struct is live and a zero filter receives every
        // message for this thread; 0 means WM_QUIT and -1 an error.
        let result = unsafe { GetMessageW(&mut message, ptr::null_mut(), 0, 0) };
        if result <= 0 {
            break;
        }
        // SAFETY: the message came from GetMessageW on this thread.
        unsafe {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    // SAFETY: the class was registered by this thread and the window is gone.
    unsafe {
        UnregisterClassW(class_name.as_ptr(), module);
    }
}

/// Return the hidden host's class name check for one top-level window.
fn window_has_tray_class(window: HWND) -> bool {
    let mut buffer = [0u16; 64];
    // SAFETY: the window handle is live during enumeration and the buffer is
    // writable for its full length.
    let length = unsafe { GetClassNameW(window, buffer.as_mut_ptr(), buffer.len() as i32) };
    if length <= 0 {
        return false;
    }
    let Some(units) = buffer.get(..length as usize) else {
        return false;
    };
    String::from_utf16_lossy(units).eq_ignore_ascii_case(TRAY_WINDOW_CLASS)
}

/// State carried through one `EnumWindows` pass.
struct ForwardSearch {
    /// Our own host window, skipped in z-order.
    own: HWND,
    /// First other `Shell_TrayWnd` found.
    target: HWND,
}

/// Enumeration callback: pick the first `Shell_TrayWnd` that is not ours.
unsafe extern "system" fn find_next_host(window: HWND, lparam: LPARAM) -> BOOL {
    if lparam == 0 || window.is_null() {
        return 0;
    }
    // SAFETY: lparam points to the live ForwardSearch on this stack frame.
    let search = unsafe { &mut *(lparam as *mut ForwardSearch) };
    if window == search.own {
        return 1;
    }
    if window_has_tray_class(window) {
        search.target = window;
        return 0;
    }
    1
}

/// Forward one `WM_COPYDATA` untouched to the next `Shell_TrayWnd` in z-order.
///
/// Returns the next host's result, or `None` when no other host exists or the
/// forward timed out (the caller then answers locally).
fn forward_to_next_host(hwnd: HWND, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
    let mut search = ForwardSearch {
        own: hwnd,
        target: ptr::null_mut(),
    };
    // SAFETY: the callback runs synchronously with the live search pointer.
    unsafe {
        EnumWindows(
            Some(find_next_host),
            &mut search as *mut ForwardSearch as LPARAM,
        );
    }
    if search.target.is_null() {
        return None;
    }
    let mut result: usize = 0;
    // SAFETY: the target is a live top-level window and the timeout bounds the
    // blocked forward; the original sender stays blocked until we return.
    let ok = unsafe {
        SendMessageTimeoutW(
            search.target,
            WM_COPYDATA,
            wparam,
            lparam,
            SMTO_ABORTIFHUNG,
            FORWARD_TIMEOUT_MS,
            &mut result,
        )
    };
    if ok == 0 {
        None
    } else {
        Some(result as LRESULT)
    }
}

/// Forward one `WM_COPYDATA`, then update the local model while the sender waits.
fn handle_copy_data(hwnd: HWND, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if lparam == 0 {
        return 0;
    }
    // SAFETY: WM_COPYDATA carries a valid COPYDATASTRUCT for the call duration.
    let (dw_data, cb_data, lp_data) = unsafe {
        let cds = &*(lparam as *const COPYDATASTRUCT);
        (cds.dwData, cds.cbData as usize, cds.lpData as *const u8)
    };
    let forwarded = forward_to_next_host(hwnd, wparam, lparam);
    if dw_data == SHELL_NOTIFY_ICON_DATA && !lp_data.is_null() && cb_data > 0 {
        let bounded = cb_data.min(MAX_PAYLOAD_BYTES);
        // SAFETY: the sender's buffer is valid for cbData bytes while the
        // sender is blocked in SendMessage; we read at most the bound.
        let payload = unsafe { std::slice::from_raw_parts(lp_data, bounded) };
        if let Some(parsed) = parse_notification(payload) {
            apply_wire_notification(&parsed);
        }
    }
    resolve_copy_data_result(forwarded, dw_data)
}

/// Extract the icon and update the shared model for one parsed notification.
fn apply_wire_notification(parsed: &ParsedNotification) {
    let extracted_icon = match parsed.icon_handle {
        Some(handle) if handle != 0 => extract_icon(handle),
        _ => None,
    };
    let owner_is_explorer =
        is_shell_indicator_key(&parsed.key) && window_owned_by_explorer(parsed.owner_hwnd);
    let fallback_name = if parsed.tip.as_deref().is_none_or(str::is_empty) {
        process_display_name(parsed.owner_hwnd)
    } else {
        String::new()
    };
    let shared = shared();
    if let Ok(mut model) = shared.model.lock() {
        let _ = apply_parsed(
            &mut model,
            parsed,
            extracted_icon,
            &fallback_name,
            owner_is_explorer,
        );
    }
}

/// Window procedure of the hidden host: forward `WM_COPYDATA` and never unwind.
unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_COPYDATA {
        // Forward and parse while the sender is blocked; a malformed block or
        // model bug must never unwind through the window procedure.
        return std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            handle_copy_data(hwnd, wparam, lparam)
        }))
        .unwrap_or(0);
    }
    if message == WM_DESTROY {
        // SAFETY: posting the quit message from the window's own thread ends
        // the message loop after the window is destroyed.
        unsafe {
            PostQuitMessage(0);
        }
        return 0;
    }
    // SAFETY: default processing for every other message.
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

// ---------------------------------------------------------------------------
// Public shell API
// ---------------------------------------------------------------------------

/// Whether `id` was minted by the tray host rather than a UIA/toolbar probe.
#[must_use]
pub fn is_host_id(id: u64) -> bool {
    super::tray_wire::is_host_id(id)
}

/// Snapshot the captured tray icons, or `None` when the host did not start.
///
/// An empty `Some` list is the honest "no icons registered" state.
#[must_use]
pub fn snapshot() -> Option<Vec<TrayIcon>> {
    if !STARTED.get().copied().unwrap_or(false) {
        return None;
    }
    let model = shared().model.lock().ok()?;
    Some(snapshot_live_icons(&model, owner_window_alive))
}

/// Click one host-minted tray icon through its owner window callback.
///
/// # Errors
///
/// Returns a written reason when the id is unknown or stale, the owner window
/// is gone, the icon registered no callback, or Windows refused the post.
pub fn invoke(id: u64) -> Result<(), String> {
    if !is_host_id(id) {
        return Err(String::from("That tray icon is no longer available"));
    }
    let (owner_hwnd, uid, callback, version) = {
        let model = shared()
            .model
            .lock()
            .map_err(|_| String::from("The tray icon is no longer available"))?;
        let icon = model
            .icons
            .iter()
            .find(|icon| icon.id == id)
            .ok_or_else(|| String::from("That tray icon is no longer available"))?;
        (icon.owner_hwnd, icon.uid, icon.callback, icon.version)
    };
    let hwnd = widen_handle(owner_hwnd);
    // SAFETY: IsWindow accepts any handle value and reports whether it is live.
    if hwnd.is_null() || unsafe { IsWindow(hwnd) } == 0 {
        return Err(String::from("That tray icon is no longer available"));
    }
    if callback == 0 {
        return Err(String::from("This tray icon has no click handler"));
    }
    let (wparam, lparam) = click_message(uid, version);
    // SAFETY: the owner window is live and the callback message came from its
    // own registration; PostMessage never blocks on the owner's thread.
    let posted = unsafe { PostMessageW(hwnd, callback, wparam, lparam) };
    if posted == 0 {
        Err(String::from("Windows could not deliver the tray click"))
    } else {
        Ok(())
    }
}

/// Whether one wire owner handle still names a live window.
fn owner_window_alive(owner_hwnd: u32) -> bool {
    let hwnd = widen_handle(owner_hwnd);
    // SAFETY: IsWindow accepts any handle value and only reports liveness.
    !hwnd.is_null() && unsafe { IsWindow(hwnd) } != 0
}
