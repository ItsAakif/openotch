//! Event-driven foreground fullscreen detection.
//!
//! One background thread installs Win32 accessibility event hooks for
//! `EVENT_SYSTEM_FOREGROUND` and `EVENT_OBJECT_LOCATIONCHANGE`, then pumps a
//! message loop. The system calls the hook callback on that thread while it
//! waits, so the callback re-evaluates the foreground window and sends a
//! boolean on the caller's channel only when the answer flips. There is no
//! polling timer: the thread blocks in `GetMessageW` while nothing happens.
//!
//! A foreground window counts as fullscreen when its window rect covers the
//! monitor it sits on within a few physical pixels. The notch's own process,
//! shell/desktop windows and invisible windows are ignored. Maximized windows
//! are also ignored: on a monitor with an auto-hidden taskbar a maximized
//! window can fill the monitor rect, and a maximized window is a normal desktop
//! window rather than an exclusive fullscreen surface. The trade-off is that a
//! rare game that marks its exclusive fullscreen window `WS_MAXIMIZE` will not
//! hide the notch.
#![allow(unsafe_code)]

use std::cell::RefCell;
use std::fmt;
use std::mem::size_of;
use std::sync::mpsc::{self, Sender};

use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows_sys::Win32::UI::Accessibility::{
    HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent, WINEVENTPROC,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EVENT_OBJECT_LOCATIONCHANGE, EVENT_SYSTEM_FOREGROUND, GWL_STYLE,
    GetClassNameW, GetForegroundWindow, GetMessageW, GetShellWindow, GetWindowLongW, GetWindowRect,
    GetWindowThreadProcessId, IsWindowVisible, IsZoomed, MSG, PM_NOREMOVE, PeekMessageW,
    PostQuitMessage, TranslateMessage, WINEVENT_OUTOFCONTEXT, WS_MAXIMIZE,
};

/// Slack, in physical pixels, allowed between a window rect and its monitor.
///
/// Borderless fullscreen windows can be offset by a pixel after DPI changes;
/// anything larger starts accepting deliberately smaller windows.
const FULLSCREEN_TOLERANCE_PX: i32 = 2;

/// Longest class name compared. Shell class names are far shorter.
const CLASS_NAME_CHARS: usize = 256;

/// Desktop, wallpaper and taskbar window classes; never fullscreen apps.
const SHELL_CLASSES: [&str; 3] = ["Progman", "WorkerW", "Shell_TrayWnd"];

/// `OBJID_WINDOW`: the event target is a top-level window itself.
const OBJID_WINDOW: i32 = 0;

/// `CHILDID_SELF`: the event target is not a child element.
const CHILDID_SELF: i32 = 0;

/// The watcher thread's channel and last answer, used by the hook callback.
struct WatcherState {
    sender: Sender<bool>,
    last: bool,
}

thread_local! {
    /// Set on the watcher thread before the hooks are installed, then read by
    /// the callback when the system delivers a foreground or rect event.
    static STATE: RefCell<Option<WatcherState>> = const { RefCell::new(None) };
}

/// Why the fullscreen watcher could not start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchError {
    /// The watcher thread could not be spawned.
    Spawn,
    /// A Win32 event hook could not be installed.
    Hook,
}

impl fmt::Display for WatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn => f.write_str("fullscreen watcher thread could not start"),
            Self::Hook => f.write_str("Win32 event hook could not be installed"),
        }
    }
}

impl std::error::Error for WatchError {}

/// A physical-pixel rectangle with the Win32 edge convention.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    /// Left edge.
    pub left: i32,
    /// Top edge.
    pub top: i32,
    /// Right edge, exclusive in Win32 convention.
    pub right: i32,
    /// Bottom edge, exclusive in Win32 convention.
    pub bottom: i32,
}

impl Rect {
    /// Build a rectangle from its four edges.
    #[must_use]
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }
}

/// Whether `window` covers all of `monitor` within `tolerance` physical pixels.
///
/// Overshoot passes; an inset larger than the tolerance on any edge fails.
/// Negative monitor origins are handled the same way as positive ones.
#[must_use]
pub fn covers_monitor(window: Rect, monitor: Rect, tolerance: i32) -> bool {
    let tolerance = tolerance.max(0);
    window.left <= monitor.left.saturating_add(tolerance)
        && window.top <= monitor.top.saturating_add(tolerance)
        && window.right >= monitor.right.saturating_sub(tolerance)
        && window.bottom >= monitor.bottom.saturating_sub(tolerance)
}

/// Start the fullscreen watcher and return once the event hooks are installed.
///
/// The watcher sends the initial fullscreen state immediately and then one
/// value per real change. The channel buffers the initial value, so the
/// receiver may be created before or after this call. The thread lives for the
/// rest of the process and stops if the receiver is dropped.
///
/// # Errors
///
/// Returns [`WatchError::Spawn`] when the thread cannot start, or
/// [`WatchError::Hook`] when a Win32 event hook cannot be installed.
pub fn watch(sender: Sender<bool>) -> Result<(), WatchError> {
    let (ready_tx, ready_rx) = mpsc::channel::<Result<(), WatchError>>();
    let spawned = std::thread::Builder::new()
        .name(String::from("openotch-fullscreen-watch"))
        .spawn(move || run(sender, ready_tx));
    if spawned.is_err() {
        return Err(WatchError::Spawn);
    }
    // The join handle is dropped here: the watcher owns its hooks for the
    // process lifetime and has no result to collect.
    match ready_rx.recv() {
        Ok(result) => result,
        Err(_) => Err(WatchError::Spawn),
    }
}

/// Install both hooks, send the initial state, and pump messages until stopped.
fn run(sender: Sender<bool>, ready: Sender<Result<(), WatchError>>) {
    // Force creation of this thread's message queue before installing the
    // out-of-context hooks; the events are queued there.
    let mut message = MSG::default();
    // SAFETY: `message` is writable and `PM_NOREMOVE` only creates the queue.
    unsafe {
        let _ = PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
    }

    let callback: WINEVENTPROC = Some(on_event);
    // SAFETY: `callback` is a valid `extern "system"` function pointer.
    // `WINEVENT_OUTOFCONTEXT` requires no DLL module, so a null module handle
    // is correct, and each hook filters a single event id.
    let foreground_hook = unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            std::ptr::null_mut(),
            callback,
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        )
    };
    // SAFETY: same contract as the foreground hook above.
    let location_hook = unsafe {
        SetWinEventHook(
            EVENT_OBJECT_LOCATIONCHANGE,
            EVENT_OBJECT_LOCATIONCHANGE,
            std::ptr::null_mut(),
            callback,
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        )
    };
    if foreground_hook.is_null() || location_hook.is_null() {
        unhook(foreground_hook);
        unhook(location_hook);
        // Ignored on purpose: `watch` waits on this channel and reports the
        // failure; a closed channel means the caller already gave up.
        let _ = ready.send(Err(WatchError::Hook));
        return;
    }

    let last = detect_fullscreen();
    let initial_delivered = sender.send(last).is_ok();
    // Publish the channel and last answer before the loop; the callback runs on
    // this thread while `GetMessageW` waits.
    STATE.with(|cell| {
        *cell.borrow_mut() = Some(WatcherState { sender, last });
    });
    let _ = ready.send(Ok(()));
    if !initial_delivered {
        STATE.with(|cell| *cell.borrow_mut() = None);
        unhook(foreground_hook);
        unhook(location_hook);
        return;
    }
    // Catch an event that arrived between installing the hooks and publishing
    // the state. After this, every real change goes through the callback.
    evaluate_foreground();

    loop {
        // SAFETY: `message` is writable, and a null window handle requests the
        // calling thread's queue, where the out-of-context hooks deliver.
        let result = unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) };
        // 0 is WM_QUIT and -1 is a queue error; both end the watcher.
        if result <= 0 {
            break;
        }
        // SAFETY: `GetMessageW` filled `message` for this thread. The callback
        // runs while the thread waits, so dispatching is only for other queued
        // messages; the translation result is intentionally unused.
        unsafe {
            let _translated = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    STATE.with(|cell| *cell.borrow_mut() = None);
    unhook(foreground_hook);
    unhook(location_hook);
}

/// Release an event hook when it was installed.
fn unhook(hook: HWINEVENTHOOK) {
    if !hook.is_null() {
        // SAFETY: `hook` came from a successful `SetWinEventHook` call on this
        // thread and has not been released yet.
        unsafe {
            let _unhooked = UnhookWinEvent(hook);
        }
    }
}

/// Re-read the foreground window and send only a real change.
fn evaluate_foreground() {
    STATE.with(|cell| {
        let mut slot = match cell.try_borrow_mut() {
            Ok(slot) => slot,
            Err(_) => return,
        };
        let Some(state) = slot.as_mut() else {
            return;
        };
        let now = detect_fullscreen();
        if now == state.last {
            return;
        }
        state.last = now;
        if state.sender.send(now).is_err() {
            // SAFETY: this runs on the watcher thread; WM_QUIT wakes its loop.
            unsafe { PostQuitMessage(0) };
        }
    });
}

/// The hook callback: re-evaluate on a top-level foreground or rect change.
unsafe extern "system" fn on_event(
    _hook: HWINEVENTHOOK,
    _event: u32,
    window: HWND,
    id_object: i32,
    id_child: i32,
    _thread: u32,
    _time: u32,
) {
    // Child elements and null targets cannot change the fullscreen answer.
    if window.is_null() || id_object != OBJID_WINDOW || id_child != CHILDID_SELF {
        return;
    }
    evaluate_foreground();
}

/// Evaluate whether the current foreground window is a fullscreen surface.
fn detect_fullscreen() -> bool {
    // SAFETY: every call below is a read-only query on an OS handle with
    // pointer arguments that point to initialized local buffers.
    let foreground = unsafe { GetForegroundWindow() };
    if foreground.is_null() {
        return false;
    }
    if is_our_process(foreground) || is_shell_window(foreground) {
        return false;
    }
    // SAFETY: `foreground` is a window handle returned by the OS.
    if unsafe { IsWindowVisible(foreground) } == 0 {
        return false;
    }
    if is_maximized(foreground) {
        return false;
    }
    let Some(window) = window_rect(foreground) else {
        return false;
    };
    // SAFETY: `foreground` is a window handle returned by the OS.
    let monitor = unsafe { MonitorFromWindow(foreground, MONITOR_DEFAULTTONEAREST) };
    if monitor.is_null() {
        return false;
    }
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..MONITORINFO::default()
    };
    // SAFETY: `info` is writable and its size field is set as the API requires.
    if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
        return false;
    }
    covers_monitor(
        window,
        rect_from_win32(info.rcMonitor),
        FULLSCREEN_TOLERANCE_PX,
    )
}

/// Whether the window belongs to this process, including the notch and settings.
fn is_our_process(window: HWND) -> bool {
    let mut process_id = 0u32;
    // SAFETY: `window` is an OS handle and `process_id` is writable.
    unsafe {
        GetWindowThreadProcessId(window, &mut process_id);
    }
    process_id == std::process::id()
}

/// Whether the window is the desktop, wallpaper or taskbar.
fn is_shell_window(window: HWND) -> bool {
    // SAFETY: `window` is an OS handle.
    let shell = unsafe { GetShellWindow() };
    if !shell.is_null() && window == shell {
        return true;
    }
    SHELL_CLASSES
        .iter()
        .any(|class| class_name_equals(window, class))
}

/// Compare a window's class name without allocating a string.
fn class_name_equals(window: HWND, wanted: &str) -> bool {
    let mut buffer = [0u16; CLASS_NAME_CHARS];
    // SAFETY: `buffer` has room for `CLASS_NAME_CHARS` UTF-16 units and
    // `window` is an OS handle.
    let length = unsafe { GetClassNameW(window, buffer.as_mut_ptr(), buffer.len() as i32) };
    if length <= 0 {
        return false;
    }
    let length = length as usize;
    let wanted = wanted.as_bytes();
    length == wanted.len()
        && buffer[..length]
            .iter()
            .zip(wanted)
            .all(|(&actual, &expected)| actual == u16::from(expected))
}

/// Whether the window is maximized, by window state or style bit.
fn is_maximized(window: HWND) -> bool {
    // SAFETY: `window` is an OS handle.
    if unsafe { IsZoomed(window) } != 0 {
        return true;
    }
    // SAFETY: `window` is an OS handle and `GWL_STYLE` returns a bitmask.
    let style = unsafe { GetWindowLongW(window, GWL_STYLE) } as u32;
    style & WS_MAXIMIZE != 0
}

/// Read a window's screen rectangle.
fn window_rect(window: HWND) -> Option<Rect> {
    let mut rect = RECT::default();
    // SAFETY: `window` is an OS handle and `rect` is writable.
    if unsafe { GetWindowRect(window, &mut rect) } == 0 {
        return None;
    }
    Some(rect_from_win32(rect))
}

/// Convert a Win32 `RECT` into the module's rectangle type.
const fn rect_from_win32(rect: RECT) -> Rect {
    Rect::new(rect.left, rect.top, rect.right, rect.bottom)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_match_covers_the_monitor() {
        let monitor = Rect::new(0, 0, 1920, 1080);
        assert!(covers_monitor(monitor, monitor, 2));
        assert!(covers_monitor(monitor, monitor, 0));
    }

    #[test]
    fn inset_within_tolerance_still_counts() {
        let monitor = Rect::new(0, 0, 1920, 1080);
        let inset = Rect::new(1, 1, 1919, 1079);
        assert!(covers_monitor(inset, monitor, 2));
        assert!(!covers_monitor(inset, monitor, 0));
    }

    #[test]
    fn inset_beyond_tolerance_does_not_count() {
        let monitor = Rect::new(0, 0, 1920, 1080);
        let inset = Rect::new(3, 3, 1917, 1077);
        assert!(!covers_monitor(inset, monitor, 2));
    }

    #[test]
    fn maximized_like_overshoot_counts() {
        let monitor = Rect::new(0, 0, 1920, 1080);
        let overshoot = Rect::new(-8, -8, 1928, 1088);
        assert!(covers_monitor(overshoot, monitor, 2));
    }

    #[test]
    fn tiny_window_does_not_count() {
        let monitor = Rect::new(0, 0, 1920, 1080);
        let tiny = Rect::new(100, 100, 200, 200);
        assert!(!covers_monitor(tiny, monitor, 2));
    }

    #[test]
    fn negative_monitor_origin_counts() {
        let monitor = Rect::new(-1920, 0, 0, 1080);
        let exact = Rect::new(-1920, 0, 0, 1080);
        let one_pixel_in = Rect::new(-1920, 0, -1, 1080);
        let too_small = Rect::new(-1920, 0, -3, 1080);
        assert!(covers_monitor(exact, monitor, 2));
        assert!(covers_monitor(one_pixel_in, monitor, 2));
        assert!(!covers_monitor(too_small, monitor, 2));
    }
}
