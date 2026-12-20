//! Event-driven foreground fullscreen detection with a fullscreen-only watchdog.
//!
//! One background thread installs Win32 accessibility event hooks for
//! `EVENT_SYSTEM_FOREGROUND`, `EVENT_OBJECT_LOCATIONCHANGE` and
//! `EVENT_SYSTEM_DESKTOPSWITCH`, then pumps a message loop. The system calls
//! the hook callback on that thread while it waits, so the callback
//! re-evaluates the foreground window and sends a boolean on the caller's
//! channel only when the answer flips.
//!
//! Events alone can miss an exit: a null foreground target (desktop, lock
//! screen, secure desktop, UAC), a window that disappears without a usable
//! location event, or a display change. While the last reported answer is
//! `true` (the overlay is hidden), a thread timer wakes the same worker every
//! 1.5 s and re-probes the foreground; when the fullscreen window is gone it
//! sends the `false` correction and kills the timer. While the last answer is
//! `false` no timer is armed and the thread blocks in `GetMessageW`, so the
//! idle path stays quiet.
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
use std::time::Instant;

use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows_sys::Win32::UI::Accessibility::{
    HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent, WINEVENTPROC,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EVENT_OBJECT_LOCATIONCHANGE, EVENT_SYSTEM_DESKTOPSWITCH,
    EVENT_SYSTEM_FOREGROUND, GWL_STYLE, GetClassNameW, GetForegroundWindow, GetMessageW,
    GetShellWindow, GetWindowLongW, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible,
    IsZoomed, KillTimer, MSG, PM_NOREMOVE, PeekMessageW, PostQuitMessage, SetTimer,
    TranslateMessage, WINEVENT_OUTOFCONTEXT, WM_TIMER, WS_MAXIMIZE,
};

/// Slack, in physical pixels, allowed between a window rect and its monitor.
///
/// Borderless fullscreen windows can be offset by a pixel after DPI changes;
/// anything larger starts accepting deliberately smaller windows.
const FULLSCREEN_TOLERANCE_PX: i32 = 2;

/// Longest class name compared. Shell class names are far shorter.
const CLASS_NAME_CHARS: usize = 256;

/// Desktop, wallpaper and taskbar window classes; never fullscreen apps.
const SHELL_CLASSES: [&str; 4] = [
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
];

/// `OBJID_WINDOW`: the event target is a top-level window itself.
const OBJID_WINDOW: i32 = 0;

/// `CHILDID_SELF`: the event target is not a child element.
const CHILDID_SELF: i32 = 0;

/// Watchdog period while the overlay is hidden for fullscreen, in milliseconds.
///
/// Long enough to stay quiet, short enough that a missed fullscreen exit heals
/// in about a second and a half instead of waiting for an unrelated event.
const WATCHDOG_INTERVAL_MS: u32 = 1_500;

/// The watchdog period on the pure state machine's millisecond clock.
const WATCHDOG_INTERVAL: u64 = WATCHDOG_INTERVAL_MS as u64;

/// What one foreground probe found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Foreground {
    /// The foreground window covers its monitor: hide the notch.
    Fullscreen,
    /// The foreground is a normal, hidden, maximized, shell or own window.
    NotFullscreen,
    /// No foreground window (desktop switch, lock screen, secure desktop) or a
    /// failed query; treated as not fullscreen so a stale hide heals.
    Unavailable,
}

impl Foreground {
    /// Whether this observation should hide the notch.
    const fn fullscreen(self) -> bool {
        matches!(self, Self::Fullscreen)
    }
}

/// What the pure watcher decided after a probe or a watchdog tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WatchOutcome {
    /// The reported state is unchanged; send nothing.
    Unchanged,
    /// The reported state changed to this value; send it once.
    Changed(bool),
}

/// Pure fullscreen watcher state with the watchdog deadline on a fake clock.
///
/// Invariant: `due_ms` is `Some` exactly when `last` is `true`. The watchdog
/// exists only while the overlay is hidden, so a non-fullscreen state has no
/// deadline and the worker arms no timer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct WatchState {
    last: bool,
    due_ms: Option<u64>,
}

impl WatchState {
    /// Start from an initial probe taken at `now_ms`.
    const fn new(initial: Foreground, now_ms: u64) -> Self {
        let last = initial.fullscreen();
        Self {
            last,
            due_ms: if last {
                Some(now_ms.saturating_add(WATCHDOG_INTERVAL))
            } else {
                None
            },
        }
    }

    /// The fullscreen state last reported to the apply thread.
    const fn last(&self) -> bool {
        self.last
    }

    /// Whether the watchdog timer must be armed. Only fullscreen hides need it.
    const fn watchdog_armed(&self) -> bool {
        self.due_ms.is_some()
    }

    /// Apply an event-driven probe: emit only on a real state change.
    fn on_probe(&mut self, probe: Foreground, now_ms: u64) -> WatchOutcome {
        let fullscreen = probe.fullscreen();
        // Every fresh observation anchors or clears the watchdog deadline.
        self.due_ms = fullscreen.then(|| now_ms.saturating_add(WATCHDOG_INTERVAL));
        if fullscreen == self.last {
            return WatchOutcome::Unchanged;
        }
        self.last = fullscreen;
        WatchOutcome::Changed(fullscreen)
    }

    /// Apply one watchdog tick at `now_ms` with a fresh probe.
    ///
    /// A tick while disarmed is stale and changes nothing: without a reported
    /// fullscreen state there is no watchdog. While armed, a still-fullscreen
    /// probe emits nothing and pushes the next due time out; any other probe
    /// emits the correction to `false` and disarms the watchdog.
    fn on_tick(&mut self, probe: Foreground, now_ms: u64) -> WatchOutcome {
        if !self.watchdog_armed() {
            return WatchOutcome::Unchanged;
        }
        if probe.fullscreen() {
            self.due_ms = Some(now_ms.saturating_add(WATCHDOG_INTERVAL));
            return WatchOutcome::Unchanged;
        }
        // Armed implies the last report was fullscreen, so this is the heal.
        self.last = false;
        self.due_ms = None;
        WatchOutcome::Changed(false)
    }
}

/// The watcher thread's channel, watchdog state, clock and timer, used by the
/// hook callback and timer ticks on that thread.
struct WatcherState {
    sender: Sender<bool>,
    watch: WatchState,
    started: Instant,
    timer_id: usize,
}

thread_local! {
    /// Set on the watcher thread before the message loop runs, then read by the
    /// hook callback and watchdog timer on the thread that owns it.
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
/// value per real change, including the watchdog's `false` correction when a
/// reported fullscreen foreground disappears without a usable event. The
/// channel buffers the initial value, so the receiver may be created before or
/// after this call. The thread lives for the rest of the process and stops if
/// the receiver is dropped.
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

/// Install the hooks, send the initial state, and pump messages until stopped.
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
    // SAFETY: same contract as the foreground hook above.
    let desktop_hook = unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_DESKTOPSWITCH,
            EVENT_SYSTEM_DESKTOPSWITCH,
            std::ptr::null_mut(),
            callback,
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        )
    };
    if foreground_hook.is_null() || location_hook.is_null() || desktop_hook.is_null() {
        unhook(foreground_hook);
        unhook(location_hook);
        unhook(desktop_hook);
        // Ignored on purpose: `watch` waits on this channel and reports the
        // failure; a closed channel means the caller already gave up.
        let _ = ready.send(Err(WatchError::Hook));
        return;
    }

    let started = Instant::now();
    let watch = WatchState::new(detect_fullscreen(), 0);
    let initial_delivered = sender.send(watch.last()).is_ok();
    // Publish the channel, watchdog state and clock before the loop; the
    // callback runs on this thread while `GetMessageW` waits.
    STATE.with(|cell| {
        *cell.borrow_mut() = Some(WatcherState {
            sender,
            watch,
            started,
            timer_id: 0,
        });
    });
    let _ = ready.send(Ok(()));
    if !initial_delivered {
        STATE.with(|cell| *cell.borrow_mut() = None);
        unhook(foreground_hook);
        unhook(location_hook);
        unhook(desktop_hook);
        return;
    }
    // Catch an event that arrived between installing the hooks and publishing
    // the state, and arm the watchdog when the initial answer is fullscreen.
    // After this, every change goes through the callback or the timer tick.
    evaluate_foreground();

    loop {
        // SAFETY: `message` is writable, and a null window handle requests the
        // calling thread's queue, where the out-of-context hooks and the
        // windowless thread timer deliver.
        let result = unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) };
        // 0 is WM_QUIT and -1 is a queue error; both end the watcher.
        if result <= 0 {
            break;
        }
        // The watchdog uses a windowless thread timer, so its `WM_TIMER` has a
        // null window handle. It only exists while fullscreen was last reported.
        if message.hwnd.is_null() && message.message == WM_TIMER {
            watchdog_tick();
            continue;
        }
        // SAFETY: `GetMessageW` filled `message` for this thread. The callback
        // runs while the thread waits, so dispatching is only for other queued
        // messages; the translation result is intentionally unused.
        unsafe {
            let _translated = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    STATE.with(|cell| {
        let Ok(mut slot) = cell.try_borrow_mut() else {
            return;
        };
        if let Some(state) = slot.as_mut()
            && state.timer_id != 0
        {
            // SAFETY: `timer_id` was returned by `SetTimer` on this thread.
            unsafe {
                let _ = KillTimer(std::ptr::null_mut(), state.timer_id);
            }
        }
        *slot = None;
    });
    unhook(foreground_hook);
    unhook(location_hook);
    unhook(desktop_hook);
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
        let Ok(mut slot) = cell.try_borrow_mut() else {
            return;
        };
        let Some(state) = slot.as_mut() else {
            return;
        };
        let now = elapsed_ms(state.started);
        let outcome = state.watch.on_probe(detect_fullscreen(), now);
        commit(state, outcome);
    });
}

/// The watchdog wake: while fullscreen was last reported, re-probe and send the
/// `false` correction as soon as the foreground no longer covers its monitor.
fn watchdog_tick() {
    STATE.with(|cell| {
        let Ok(mut slot) = cell.try_borrow_mut() else {
            return;
        };
        let Some(state) = slot.as_mut() else {
            return;
        };
        if !state.watch.watchdog_armed() {
            // A queued tick can race with a disarm caused by an event; make
            // sure the OS timer is off and do not probe while not fullscreen.
            sync_watchdog(state);
            return;
        }
        let now = elapsed_ms(state.started);
        let outcome = state.watch.on_tick(detect_fullscreen(), now);
        commit(state, outcome);
    });
}

/// Send a changed answer, then arm or kill the watchdog to match the state.
fn commit(state: &mut WatcherState, outcome: WatchOutcome) {
    if let WatchOutcome::Changed(fullscreen) = outcome
        && state.sender.send(fullscreen).is_err()
    {
        // The apply thread is gone; wake the loop so it exits and unhooks.
        // SAFETY: this runs on the watcher thread; WM_QUIT wakes its loop.
        unsafe { PostQuitMessage(0) };
    }
    sync_watchdog(state);
}

/// Match the windowless thread timer to the pure state: armed only while fullscreen.
fn sync_watchdog(state: &mut WatcherState) {
    match (state.watch.watchdog_armed(), state.timer_id) {
        (true, 0) => {
            // SAFETY: a null window creates a thread timer that posts `WM_TIMER`
            // to this thread's queue, and a null callback is never invoked.
            state.timer_id =
                unsafe { SetTimer(std::ptr::null_mut(), 0, WATCHDOG_INTERVAL_MS, None) };
        }
        (false, timer_id) if timer_id != 0 => {
            // SAFETY: `timer_id` was returned by `SetTimer` on this thread and
            // has not been killed yet.
            unsafe {
                let _ = KillTimer(std::ptr::null_mut(), timer_id);
            }
            state.timer_id = 0;
        }
        _ => {}
    }
}

/// Milliseconds elapsed on the watcher clock, saturating instead of wrapping.
fn elapsed_ms(started: Instant) -> u64 {
    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// Whether a WinEvent can change the fullscreen answer.
///
/// A desktop switch names no window and always re-evaluates. Window events
/// matter only for top-level window targets; a null target on a foreground
/// event still evaluates so a move to the desktop, lock screen or secure
/// desktop clears a stale fullscreen state instead of waiting for the watchdog.
const fn event_needs_evaluation(event: u32, id_object: i32, id_child: i32) -> bool {
    if event == EVENT_SYSTEM_DESKTOPSWITCH {
        return true;
    }
    id_object == OBJID_WINDOW && id_child == CHILDID_SELF
}

/// The hook callback: re-evaluate on top-level foreground, rect or desktop changes.
unsafe extern "system" fn on_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    _window: HWND,
    id_object: i32,
    id_child: i32,
    _thread: u32,
    _time: u32,
) {
    if event_needs_evaluation(event, id_object, id_child) {
        evaluate_foreground();
    }
}

/// Evaluate whether the current foreground window is a fullscreen surface.
///
/// A null foreground target (desktop switch, lock screen, secure desktop, UAC)
/// and a failed query return [`Foreground::Unavailable`], which never hides the
/// notch. The watchdog re-probes while hidden, so the state heals after the
/// secure desktop or UAC is dismissed instead of sticking on a stale handle.
fn detect_fullscreen() -> Foreground {
    // SAFETY: `GetForegroundWindow` takes no arguments and returns an OS handle
    // or null.
    let foreground = unsafe { GetForegroundWindow() };
    if foreground.is_null() {
        return Foreground::Unavailable;
    }
    if is_our_process(foreground) || is_shell_window(foreground) {
        return Foreground::NotFullscreen;
    }
    // SAFETY: `foreground` is a window handle returned by the OS; a stale or
    // destroyed handle makes this return 0.
    if unsafe { IsWindowVisible(foreground) } == 0 {
        return Foreground::NotFullscreen;
    }
    if is_maximized(foreground) {
        return Foreground::NotFullscreen;
    }
    let Some(window) = window_rect(foreground) else {
        return Foreground::Unavailable;
    };
    // SAFETY: `foreground` is a window handle returned by the OS.
    let monitor = unsafe { MonitorFromWindow(foreground, MONITOR_DEFAULTTONEAREST) };
    if monitor.is_null() {
        return Foreground::Unavailable;
    }
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..MONITORINFO::default()
    };
    // SAFETY: `info` is writable and its size field is set as the API requires.
    if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
        return Foreground::Unavailable;
    }
    if covers_monitor(
        window,
        rect_from_win32(info.rcMonitor),
        FULLSCREEN_TOLERANCE_PX,
    ) {
        Foreground::Fullscreen
    } else {
        Foreground::NotFullscreen
    }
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

    #[test]
    fn only_the_fullscreen_observation_hides_the_notch() {
        assert!(Foreground::Fullscreen.fullscreen());
        assert!(!Foreground::NotFullscreen.fullscreen());
        assert!(!Foreground::Unavailable.fullscreen());
    }

    #[test]
    fn event_filter_accepts_top_level_and_desktop_switches() {
        assert!(
            event_needs_evaluation(EVENT_SYSTEM_FOREGROUND, OBJID_WINDOW, CHILDID_SELF),
            "top-level foreground events evaluate, including null targets"
        );
        assert!(event_needs_evaluation(
            EVENT_OBJECT_LOCATIONCHANGE,
            OBJID_WINDOW,
            CHILDID_SELF
        ));
        assert!(
            event_needs_evaluation(EVENT_SYSTEM_DESKTOPSWITCH, -1, -1),
            "desktop switches name no window and always evaluate"
        );
        assert!(
            !event_needs_evaluation(EVENT_OBJECT_LOCATIONCHANGE, OBJID_WINDOW, 1),
            "child elements cannot change the fullscreen answer"
        );
        assert!(
            !event_needs_evaluation(EVENT_SYSTEM_FOREGROUND, 3, CHILDID_SELF),
            "non-window objects are ignored"
        );
    }

    #[test]
    fn fullscreen_watchdog_ticks_keep_true_without_emitting_duplicates() {
        let mut watch = WatchState::new(Foreground::Fullscreen, 0);
        assert!(watch.last(), "the initial fullscreen answer stays reported");
        assert!(watch.watchdog_armed(), "fullscreen arms the watchdog");
        assert_eq!(watch.due_ms, Some(WATCHDOG_INTERVAL));

        assert_eq!(
            watch.on_tick(Foreground::Fullscreen, WATCHDOG_INTERVAL),
            WatchOutcome::Unchanged,
            "a still-fullscreen tick sends nothing"
        );
        assert!(watch.last());
        assert_eq!(watch.due_ms, Some(WATCHDOG_INTERVAL * 2));

        assert_eq!(
            watch.on_tick(Foreground::Fullscreen, WATCHDOG_INTERVAL * 2),
            WatchOutcome::Unchanged
        );
        assert!(watch.last());
        assert_eq!(watch.due_ms, Some(WATCHDOG_INTERVAL * 3));
    }

    #[test]
    fn watchdog_heals_on_the_first_tick_after_the_app_exits() {
        let mut watch = WatchState::new(Foreground::Fullscreen, 0);
        let outcome = watch.on_tick(Foreground::NotFullscreen, WATCHDOG_INTERVAL);
        assert_eq!(
            outcome,
            WatchOutcome::Changed(false),
            "an app that exited between events emits a false correction"
        );
        assert!(!watch.last());
        assert!(!watch.watchdog_armed(), "a healed watch disarms the timer");
        assert_eq!(watch.due_ms, None);
    }

    #[test]
    fn unavailable_foreground_heals_a_stale_fullscreen_hide() {
        let mut watch = WatchState::new(Foreground::Fullscreen, 0);
        assert_eq!(
            watch.on_tick(Foreground::Unavailable, WATCHDOG_INTERVAL),
            WatchOutcome::Changed(false),
            "null or failed foreground probes never keep the notch hidden"
        );
        assert!(!watch.watchdog_armed());

        let mut watch = WatchState::new(Foreground::Fullscreen, 0);
        assert_eq!(
            watch.on_probe(Foreground::Unavailable, 10),
            WatchOutcome::Changed(false),
            "a desktop or secure-desktop event clears a stale hide at once"
        );
        assert!(!watch.last());
        assert!(!watch.watchdog_armed());
    }

    #[test]
    fn no_watchdog_runs_or_polls_while_not_fullscreen() {
        let mut watch = WatchState::new(Foreground::NotFullscreen, 0);
        assert!(!watch.last());
        assert!(!watch.watchdog_armed());
        assert_eq!(watch.due_ms, None);

        assert_eq!(
            watch.on_probe(Foreground::NotFullscreen, 500),
            WatchOutcome::Unchanged
        );
        assert_eq!(
            watch.on_probe(Foreground::Unavailable, 900),
            WatchOutcome::Unchanged
        );
        assert!(!watch.watchdog_armed());

        assert_eq!(
            watch.on_tick(Foreground::Fullscreen, WATCHDOG_INTERVAL * 10),
            WatchOutcome::Unchanged,
            "a stale timer tick while disarmed must not emit or re-arm"
        );
        assert!(!watch.last());
        assert!(!watch.watchdog_armed());

        let unavailable = WatchState::new(Foreground::Unavailable, 0);
        assert!(!unavailable.last());
        assert!(!unavailable.watchdog_armed());
        assert_eq!(unavailable.due_ms, None);
    }

    #[test]
    fn probes_emit_only_on_real_changes_and_rearm_the_watchdog() {
        let mut watch = WatchState::new(Foreground::NotFullscreen, 0);
        assert_eq!(
            watch.on_probe(Foreground::Fullscreen, 100),
            WatchOutcome::Changed(true)
        );
        assert!(watch.last());
        assert!(watch.watchdog_armed());
        assert_eq!(watch.due_ms, Some(100 + WATCHDOG_INTERVAL));

        assert_eq!(
            watch.on_probe(Foreground::Fullscreen, 200),
            WatchOutcome::Unchanged,
            "repeated fullscreen probes do not emit duplicates"
        );
        assert_eq!(watch.due_ms, Some(200 + WATCHDOG_INTERVAL));

        assert_eq!(
            watch.on_probe(Foreground::NotFullscreen, 300),
            WatchOutcome::Changed(false)
        );
        assert!(!watch.last());
        assert!(!watch.watchdog_armed());

        assert_eq!(
            watch.on_probe(Foreground::NotFullscreen, 400),
            WatchOutcome::Unchanged
        );
    }

    #[test]
    fn event_driven_exit_disarms_the_watchdog_immediately() {
        let mut watch = WatchState::new(Foreground::Fullscreen, 0);
        assert_eq!(
            watch.on_probe(Foreground::NotFullscreen, 50),
            WatchOutcome::Changed(false)
        );
        assert!(!watch.watchdog_armed());
        assert_eq!(
            watch.on_tick(Foreground::Fullscreen, WATCHDOG_INTERVAL),
            WatchOutcome::Unchanged,
            "no watchdog remains after an event-driven exit"
        );
        assert!(!watch.last());
    }
}
