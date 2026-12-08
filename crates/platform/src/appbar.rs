//! Keyed work-area reservation through the Windows AppBar API.
//!
//! Two reservations may exist at once: the notch's top strip and the floating
//! bar's bottom strip. Each key owns one dedicated thread with its own hidden
//! window, registers with `SHAppBarMessage(ABM_NEW)`, asks the shell for an
//! edge rectangle and reserves the requested thickness on the given monitor.
//! The caller supplies the monitor rectangle and its per-monitor DPI, so a
//! multi-monitor setup never falls back to `GetDpiForSystem` for the bar.
//!
//! The native taskbar is never moved. If it sits on the same edge, the shell
//! proposes a smaller rectangle and the reservation keeps its own thickness
//! inside the remaining work area (a pushed strip above the taskbar).
//!
//! Headless snapshot runs must never call [`set_enabled`] or [`set_reserved`],
//! because they must not touch the desktop work area.
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::fmt;
use std::mem::size_of;
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, MutexGuard};
use std::thread::JoinHandle;

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
use windows_sys::Win32::UI::Shell::{
    ABE_BOTTOM, ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, APPBARDATA, SHAppBarMessage,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    GetSystemMetrics, MSG, PostMessageW, PostThreadMessageW, RegisterClassW, SM_CXSCREEN,
    SM_CYSCREEN, SPI_GETWORKAREA, SystemParametersInfoW, TranslateMessage, UnregisterClassW,
    WM_APP, WNDCLASSW, WS_POPUP,
};

/// Message the shell may send to an appbar window; the app ignores its payload.
const CALLBACK_MESSAGE: u32 = WM_APP + 1;
/// Thread message that tells an appbar loop to remove the reservation and exit.
const STOP_MESSAGE: u32 = WM_APP + 2;

/// The two reservations this process may own.
static CONTROLLERS: Mutex<[Option<AppBarThread>; 2]> = Mutex::new([None, None]);

/// Which reservation a call addresses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppBarKey {
    /// The notch's top strip.
    TopNotch,
    /// The floating bottom bar's strip.
    BottomBar,
}

impl AppBarKey {
    /// The controller slot for this key.
    const fn index(self) -> usize {
        match self {
            Self::TopNotch => 0,
            Self::BottomBar => 1,
        }
    }

    /// The hidden window class for this key.
    const fn class_name(self) -> &'static str {
        match self {
            Self::TopNotch => "OpenotchAppBarTop",
            Self::BottomBar => "OpenotchAppBarBottom",
        }
    }

    /// The hidden window title for this key.
    const fn window_name(self) -> &'static str {
        match self {
            Self::TopNotch => "Openotch Top AppBar",
            Self::BottomBar => "Openotch Bottom AppBar",
        }
    }
}

/// The monitor edge a strip is attached to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    /// The monitor's top edge.
    Top,
    /// The monitor's bottom edge.
    Bottom,
}

impl Edge {
    /// The shell's edge constant.
    const fn abe(self) -> u32 {
        match self {
            Self::Top => ABE_TOP,
            Self::Bottom => ABE_BOTTOM,
        }
    }
}

/// A monitor rectangle in physical desktop pixels and its DPI.
///
/// `right` and `bottom` are exclusive edges. The caller resolves the selected
/// display, so the bar can reserve space on a secondary monitor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Monitor {
    /// Left edge in pixels.
    pub left: i32,
    /// Top edge in pixels.
    pub top: i32,
    /// Right edge in pixels.
    pub right: i32,
    /// Bottom edge in pixels.
    pub bottom: i32,
    /// Per-monitor DPI; zero falls back to 96.
    pub dpi: u32,
}

impl Monitor {
    /// Whether the rectangle has a drawable area.
    #[must_use]
    pub const fn is_valid(self) -> bool {
        self.right > self.left && self.bottom > self.top
    }
}

/// Why a reservation could not be changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppBarError {
    /// The controller lock was poisoned by an earlier panic.
    Lock,
    /// The appbar thread could not be spawned.
    Spawn,
    /// The hidden appbar window could not be created.
    Window,
    /// `SHAppBarMessage(ABM_NEW)` was refused.
    Register,
    /// `SHAppBarMessage(ABM_QUERYPOS)` was refused.
    QueryPos,
    /// `SHAppBarMessage(ABM_SETPOS)` was refused.
    SetPos,
    /// The selected monitor rectangle is empty.
    InvalidMonitor,
    /// The running appbar thread could not be asked to stop.
    Stop,
    /// The appbar thread panicked while stopping.
    Join,
    /// The worker stopped without reporting a result.
    Worker,
}

impl fmt::Display for AppBarError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lock => f.write_str("the appbar controller lock is poisoned"),
            Self::Spawn => f.write_str("the appbar worker thread could not start"),
            Self::Window => f.write_str("the hidden appbar window could not be created"),
            Self::Register => f.write_str("the shell refused the appbar registration"),
            Self::QueryPos => f.write_str("the shell refused the appbar position query"),
            Self::SetPos => f.write_str("the shell refused the appbar position change"),
            Self::InvalidMonitor => f.write_str("the selected monitor rectangle is empty"),
            Self::Stop => f.write_str("the appbar worker could not be stopped"),
            Self::Join => f.write_str("the appbar worker panicked while stopping"),
            Self::Worker => f.write_str("the appbar worker stopped without a result"),
        }
    }
}

impl std::error::Error for AppBarError {}

/// A running appbar thread and the handles needed to stop it.
#[derive(Debug)]
struct AppBarThread {
    /// The appbar thread's id; its message queue exists before this is stored.
    thread_id: u32,
    /// The hidden window, kept as `usize` so the controller stays `Send`.
    window: usize,
    /// The thread, joined after the stop message is delivered.
    join: JoinHandle<()>,
}

/// Reserve or release the notch's top-edge strip on the primary monitor.
///
/// This is the historical entry point: `logical_height` is scaled by
/// `GetDpiForSystem` and the strip goes on the primary monitor's top edge.
///
/// # Errors
///
/// Returns [`AppBarError`] when the worker cannot start, the hidden window or
/// appbar registration cannot be created, the position query or change is
/// refused, or the running worker cannot be stopped.
pub fn set_enabled(enabled: bool, logical_height: f32) -> Result<(), AppBarError> {
    set_reserved(
        AppBarKey::TopNotch,
        Edge::Top,
        primary_monitor(),
        logical_height,
        enabled,
    )
}

/// Reserve or release one keyed strip on `edge` of `monitor`.
///
/// `logical_thickness` is in device-independent pixels and is scaled by the
/// monitor's DPI. Enabling returns after the shell accepts `ABM_SETPOS`, so a
/// refused registration never shifts the work area. Disabling removes the
/// appbar and joins the worker, which lets the shell restore the previous work
/// area. Keys are independent: the notch and the bar may reserve at once.
///
/// # Errors
///
/// Returns [`AppBarError::InvalidMonitor`] for an empty rectangle, and the
/// other variants as [`set_enabled`].
pub fn set_reserved(
    key: AppBarKey,
    edge: Edge,
    monitor: Monitor,
    logical_thickness: f32,
    enabled: bool,
) -> Result<(), AppBarError> {
    let mut controllers = lock_controller()?;
    let slot = &mut controllers[key.index()];
    if enabled {
        if !monitor.is_valid() {
            return Err(AppBarError::InvalidMonitor);
        }
        if slot.is_none() {
            *slot = Some(start(key, edge, monitor, logical_thickness)?);
        }
        Ok(())
    } else if let Some(thread) = slot.take() {
        stop(thread)
    } else {
        // Not reserved by this process; nothing to release.
        Ok(())
    }
}

/// Lock the controllers, mapping poisoning to a typed error instead of panicking.
fn lock_controller() -> Result<MutexGuard<'static, [Option<AppBarThread>; 2]>, AppBarError> {
    CONTROLLERS.lock().map_err(|_| AppBarError::Lock)
}

/// Resolve the primary monitor's rectangle and system DPI.
fn primary_monitor() -> Monitor {
    let mut work = RECT::default();
    // SAFETY: `work` is writable and `SPI_GETWORKAREA` writes one `RECT` to it.
    let have_work = unsafe {
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut RECT as *mut c_void, 0)
    } != 0;
    let (left, right) = if have_work && work.right > work.left {
        (work.left, work.right)
    } else {
        // SAFETY: read-only metric query.
        (0, unsafe { GetSystemMetrics(SM_CXSCREEN) })
    };
    // SAFETY: read-only metric query.
    let bottom = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    // SAFETY: no preconditions; returns the system DPI, with 0 meaning unknown.
    let dpi = unsafe { GetDpiForSystem() };
    Monitor {
        left,
        top: 0,
        right,
        bottom,
        dpi,
    }
}

/// Spawn the appbar thread and wait until it reports success.
fn start(
    key: AppBarKey,
    edge: Edge,
    monitor: Monitor,
    logical_thickness: f32,
) -> Result<AppBarThread, AppBarError> {
    let (ready_tx, ready_rx) = mpsc::channel::<Result<(usize, u32), AppBarError>>();
    let spawned = std::thread::Builder::new()
        .name(format!("openotch-appbar-{}", key.index()))
        .spawn(move || run(key, edge, monitor, logical_thickness, ready_tx));
    let join = spawned.map_err(|_| AppBarError::Spawn)?;

    match ready_rx.recv() {
        Ok(Ok((window, thread_id))) => Ok(AppBarThread {
            thread_id,
            window,
            join,
        }),
        Ok(Err(error)) => {
            // The failed thread cleans up its own window and returns.
            let _ = join.join();
            Err(error)
        }
        Err(_) => {
            // The thread panicked before reporting; join to collect it.
            let _ = join.join();
            Err(AppBarError::Spawn)
        }
    }
}

/// Ask the appbar thread to stop and wait for its cleanup.
fn stop(thread: AppBarThread) -> Result<(), AppBarError> {
    // SAFETY: `thread_id` belongs to the appbar thread, whose message queue was
    // created before it reported readiness; zero is a valid null window handle.
    let mut posted = unsafe { PostThreadMessageW(thread.thread_id, STOP_MESSAGE, 0, 0) };
    if posted == 0 {
        // Fall back to the window queue if the thread message was refused.
        // SAFETY: the window lives until the appbar thread cleans it up, and
        // both message payloads are unused.
        posted = unsafe { PostMessageW(thread.window as HWND, STOP_MESSAGE, 0, 0) };
    }
    if posted == 0 {
        // The worker cannot be woken. Dropping the join handle detaches it rather
        // than blocking the caller forever; the reservation stays until exit.
        return Err(AppBarError::Stop);
    }
    thread.join.join().map_err(|_| AppBarError::Join)
}

/// Create the hidden window, register the appbar and pump until stopped.
fn run(
    key: AppBarKey,
    edge: Edge,
    monitor: Monitor,
    logical_thickness: f32,
    ready: Sender<Result<(usize, u32), AppBarError>>,
) {
    let (window, thread_id) = match register(key, edge, monitor, logical_thickness) {
        Ok(pair) => pair,
        Err(error) => {
            let _ = ready.send(Err(error));
            return;
        }
    };
    if ready.send(Ok((window as usize, thread_id))).is_err() {
        // The caller gave up before readiness; release everything immediately.
        cleanup(window, key);
        return;
    }
    pump();
    cleanup(window, key);
}

/// Create the window and reserve the strip.
fn register(
    key: AppBarKey,
    edge: Edge,
    monitor: Monitor,
    logical_thickness: f32,
) -> Result<(HWND, u32), AppBarError> {
    // SAFETY: no parameters; returns this module's handle for the current process.
    let instance: HINSTANCE = unsafe { GetModuleHandleW(std::ptr::null()) };
    if instance.is_null() {
        return Err(AppBarError::Window);
    }

    let class_name = wide(key.class_name());
    let window_name = wide(key.window_name());
    let class = WNDCLASSW {
        lpfnWndProc: Some(wndproc),
        hInstance: instance,
        lpszClassName: class_name.as_ptr(),
        ..WNDCLASSW::default()
    };
    // SAFETY: `class` is a live `WNDCLASSW` whose class name lives for the call
    // and whose procedure is a valid `extern "system"` callback. A failure can
    // mean the class already exists, which `CreateWindowExW` handles below.
    unsafe {
        let _ = RegisterClassW(&class);
    }

    // SAFETY: the class is registered, both names are null-terminated and live
    // for the call, and a popup window with no parent is a top-level window.
    let window = unsafe {
        CreateWindowExW(
            0,
            class_name.as_ptr(),
            window_name.as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        )
    };
    if window.is_null() {
        unregister_class(instance, key);
        return Err(AppBarError::Window);
    }

    // SAFETY: no arguments; returns the calling thread's id.
    let thread_id = unsafe { GetCurrentThreadId() };

    let mut data = base_data(window);
    // SAFETY: `data` is initialized with its size and this live window handle.
    if unsafe { SHAppBarMessage(ABM_NEW, &mut data) } == 0 {
        destroy_window(window);
        unregister_class(instance, key);
        return Err(AppBarError::Register);
    }

    if let Err(error) = set_position(&mut data, edge, monitor, logical_thickness) {
        // ABM_NEW succeeded but the reservation failed; remove it before exit.
        remove_appbar(window);
        destroy_window(window);
        unregister_class(instance, key);
        return Err(error);
    }

    Ok((window, thread_id))
}

/// Fill the fields every appbar message needs.
fn base_data(window: HWND) -> APPBARDATA {
    APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: window,
        uCallbackMessage: CALLBACK_MESSAGE,
        ..APPBARDATA::default()
    }
}

/// Ask for the edge rectangle and commit it.
fn set_position(
    data: &mut APPBARDATA,
    edge: Edge,
    monitor: Monitor,
    logical_thickness: f32,
) -> Result<(), AppBarError> {
    let height = physical_height(logical_thickness, monitor.dpi);
    data.uEdge = edge.abe();
    data.rc = RECT {
        left: monitor.left,
        top: monitor.top,
        right: monitor.right,
        bottom: monitor.bottom,
    };

    // SAFETY: `data` is initialized and its rectangle is the monitor's edge rect.
    if unsafe { SHAppBarMessage(ABM_QUERYPOS, data) } == 0 {
        return Err(AppBarError::QueryPos);
    }
    // Keep the shell's proposed edges and claim this reservation's thickness.
    data.rc = edge_thickness(data.rc, edge, height);

    // SAFETY: `data` is initialized; committing the rectangle reserves the strip.
    if unsafe { SHAppBarMessage(ABM_SETPOS, data) } == 0 {
        return Err(AppBarError::SetPos);
    }
    Ok(())
}

/// Keep the shell's proposed rectangle and claim `height` from `edge`.
///
/// A native taskbar on the same edge makes `QUERYPOS` return a smaller
/// rectangle; this keeps the strip inside it rather than moving the taskbar.
#[must_use]
fn edge_thickness(mut rect: RECT, edge: Edge, height: i32) -> RECT {
    match edge {
        Edge::Top => rect.bottom = (rect.top.saturating_add(height)).min(rect.bottom),
        Edge::Bottom => rect.top = (rect.bottom.saturating_sub(height)).max(rect.top),
    }
    rect
}

/// Pump the appbar thread's messages until the stop message arrives.
fn pump() {
    let mut message = MSG::default();
    loop {
        // SAFETY: `message` is writable and a null handle requests this thread's
        // queue, which receives both window and thread messages.
        let result = unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) };
        // 0 is WM_QUIT and -1 is a queue error; both end the loop.
        if result <= 0 {
            break;
        }
        if message.message == STOP_MESSAGE {
            break;
        }
        // SAFETY: `GetMessageW` filled `message` for this thread; the translation
        // result is intentionally unused.
        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

/// Remove the appbar registration, destroy the window and unregister the class.
fn cleanup(window: HWND, key: AppBarKey) {
    remove_appbar(window);
    destroy_window(window);
    // SAFETY: no parameters; returns this module's handle for the current process.
    let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
    if !instance.is_null() {
        unregister_class(instance, key);
    }
}

/// Remove the appbar reservation; the shell restores the previous work area.
fn remove_appbar(window: HWND) {
    let mut data = base_data(window);
    // SAFETY: `data` names the live window registered above.
    let _ = unsafe { SHAppBarMessage(ABM_REMOVE, &mut data) };
}

/// Destroy a window created by this thread.
fn destroy_window(window: HWND) {
    // SAFETY: `window` was created by this thread and is not used afterwards.
    let _ = unsafe { DestroyWindow(window) };
}

/// Release the window class registration for `key`.
fn unregister_class(instance: HINSTANCE, key: AppBarKey) {
    let class_name = wide(key.class_name());
    // SAFETY: the class name is null-terminated and the instance is the one used
    // at registration. A failure is harmless when no windows remain.
    let _ = unsafe { UnregisterClassW(class_name.as_ptr(), instance) };
}

/// Scale a logical strip thickness to physical pixels and keep it at least 1.
#[must_use]
fn physical_height(logical_height: f32, dpi: u32) -> i32 {
    let dpi = if dpi == 0 { 96 } else { dpi };
    let scaled = logical_height * dpi as f32 / 96.0;
    if !scaled.is_finite() || scaled < 1.0 {
        1
    } else if scaled >= i32::MAX as f32 {
        i32::MAX
    } else {
        scaled.round() as i32
    }
}

/// Default window procedure: acknowledge the appbar callback and default the rest.
unsafe extern "system" fn wndproc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == CALLBACK_MESSAGE {
        // ABN_FULLSCREENAPP and the other notifications arrive here. The bar's
        // hide/show policy lives in the shell's fullscreen watcher, so the
        // reservation itself acknowledges the message and changes nothing.
        let _ = (wparam, lparam);
        return 0;
    }
    // SAFETY: every argument is supplied by the OS for this window; default
    // processing owns the message.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

/// Encode a static string as a null-terminated UTF-16 buffer.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn physical_height_scales_by_dpi_and_stays_positive() {
        assert_eq!(physical_height(28.0, 96), 28);
        assert_eq!(physical_height(28.0, 120), 35);
        assert_eq!(physical_height(28.0, 144), 42);
        assert_eq!(physical_height(28.0, 192), 56);
        assert_eq!(physical_height(28.0, 0), 28, "zero DPI falls back to 96");
        assert_eq!(physical_height(0.0, 96), 1, "a strip keeps one pixel");
        assert_eq!(physical_height(f32::NAN, 96), 1);
    }

    fn rect(rect: RECT) -> (i32, i32, i32, i32) {
        (rect.left, rect.top, rect.right, rect.bottom)
    }

    #[test]
    fn edge_thickness_claims_the_outer_strip_inside_the_proposed_rect() {
        let monitor = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        assert_eq!(
            rect(edge_thickness(monitor, Edge::Top, 40)),
            (0, 0, 1920, 40)
        );
        assert_eq!(
            rect(edge_thickness(monitor, Edge::Bottom, 60)),
            (0, 1020, 1920, 1080)
        );

        // A native taskbar on the bottom edge shrinks the proposed rect; the
        // strip stays inside it and never claims the taskbar.
        let pushed = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1032,
        };
        assert_eq!(
            rect(edge_thickness(pushed, Edge::Bottom, 60)),
            (0, 972, 1920, 1032)
        );

        // A strip taller than the remaining work area clamps to its top.
        assert_eq!(
            rect(edge_thickness(pushed, Edge::Bottom, 5000)),
            (0, 0, 1920, 1032)
        );
    }

    #[test]
    fn monitor_validity_and_key_slots_are_distinct() {
        assert!(
            Monitor {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
                dpi: 96
            }
            .is_valid()
        );
        assert!(
            !Monitor {
                left: 10,
                top: 10,
                right: 10,
                bottom: 1080,
                dpi: 96
            }
            .is_valid()
        );
        assert_ne!(AppBarKey::TopNotch.index(), AppBarKey::BottomBar.index());
        assert_ne!(
            AppBarKey::TopNotch.class_name(),
            AppBarKey::BottomBar.class_name()
        );
    }

    #[test]
    fn errors_name_the_failed_step() {
        assert!(AppBarError::Lock.to_string().contains("lock"));
        assert!(AppBarError::Spawn.to_string().contains("thread"));
        assert!(AppBarError::Window.to_string().contains("window"));
        assert!(AppBarError::Register.to_string().contains("registration"));
        assert!(AppBarError::QueryPos.to_string().contains("position query"));
        assert!(AppBarError::SetPos.to_string().contains("position change"));
        assert!(AppBarError::InvalidMonitor.to_string().contains("monitor"));
        assert!(AppBarError::Stop.to_string().contains("stopped"));
        assert!(AppBarError::Join.to_string().contains("panicked"));
        assert!(AppBarError::Worker.to_string().contains("worker"));
    }

    #[test]
    fn wide_appends_a_nul_terminator() {
        assert_eq!(wide("ab"), vec![b'a' as u16, b'b' as u16, 0]);
    }
}
