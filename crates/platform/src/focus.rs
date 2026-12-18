//! On-demand overlay focus broker.
//!
//! One worker thread owns every Win32 foreground call for the live bar and
//! search overlays: an out-of-context `EVENT_SYSTEM_FOREGROUND` hook, a
//! message-only wake window and the focus lease. The worker blocks in
//! `GetMessageW` while nothing happens; a tiny relay thread blocks on the
//! command channel only to post a thread message when a command arrives, since
//! a standard channel has no Win32 wait handle. No timer or poll runs while the
//! bar is idle.
//!
//! The lease is a pure state machine tested without Win32: return targets are
//! captured only from foreground windows owned by another process, an overlay
//! handle binds only after Rune reports focus, and `Release` restores the
//! saved window only while our overlay still owns the foreground. A stale
//! target falls back to the shell or desktop window and acknowledges
//! `restored: false`; `HandOff`, `FocusLost` and `OverlayBlurred` never
//! restore. Tests use the pure helper and [`fake::FakeFocus`] only; they never
//! call `SetForegroundWindow` or start the worker.
#![allow(unsafe_code)]

use std::collections::VecDeque;
use std::fmt;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

use windows_sys::Win32::Foundation::{
    ERROR_CLASS_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Accessibility::{
    HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent, WINEVENTPROC,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EVENT_SYSTEM_FOREGROUND,
    GetCursorPos, GetDesktopWindow, GetForegroundWindow, GetMessageW, GetShellWindow,
    GetWindowRect, GetWindowThreadProcessId, HWND_MESSAGE, IsWindow, MSG, PM_NOREMOVE,
    PeekMessageW, PostQuitMessage, PostThreadMessageW, RegisterClassW, SetForegroundWindow,
    TranslateMessage, WINEVENT_OUTOFCONTEXT, WM_APP, WNDCLASSW,
};

/// Message posted by the channel relay when one or more commands are queued.
const WM_FOCUS_COMMAND: u32 = WM_APP + 0x51;
/// Message posted by the channel relay when the command channel closed.
const WM_FOCUS_STOP: u32 = WM_APP + 0x52;

/// Window class name of the worker's message-only wake window.
const CLASS_NAME: &str = "OpenotchFocusBroker";

/// An opaque, app-assigned overlay owner id, stable per overlay surface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct OverlayFocusId(pub u64);

/// One command sent from the bar state to the focus worker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusCommand {
    /// A panel or menu is opening; capture the return target and arm the lease.
    Arm {
        /// The overlay that owns the opening panel.
        owner: OverlayFocusId,
    },
    /// Rune reported that the overlay gained keyboard focus.
    OverlayFocused {
        /// The overlay that gained focus.
        owner: OverlayFocusId,
    },
    /// Rune reported that the overlay lost keyboard focus.
    OverlayBlurred {
        /// The overlay that lost focus.
        owner: OverlayFocusId,
    },
    /// Restore the saved return window if the overlay still owns foreground.
    Release {
        /// The overlay whose lease is being released.
        owner: OverlayFocusId,
    },
    /// Another window takes over; end the lease without restoring.
    HandOff {
        /// The overlay handing focus to another window.
        owner: OverlayFocusId,
    },
    /// The surface is closing or was destroyed; drop its lease silently.
    Forget {
        /// The overlay that no longer exists.
        owner: OverlayFocusId,
    },
    /// Query the foreground window's screen rectangle for display selection.
    ForegroundBounds,
}

/// One event sent from the focus worker back to the bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FocusEvent {
    /// Another window became foreground while the owner was armed.
    FocusLost {
        /// The overlay whose panel or menu must dismiss.
        owner: OverlayFocusId,
    },
    /// A release finished; `restored` is true only when the saved window came back.
    Released {
        /// The overlay that was released.
        owner: OverlayFocusId,
        /// Whether the saved previous window was restored.
        restored: bool,
    },
    /// The foreground window's physical-pixel rectangle, or `None` when unknown.
    ForegroundDisplayHint {
        /// `(left, top, right, bottom)` in physical pixels.
        rect_px: Option<(i32, i32, i32, i32)>,
    },
    /// The worker or a Win32 call failed; the text is actionable copy.
    Failed {
        /// The overlay the failure belongs to.
        owner: OverlayFocusId,
        /// Human-readable reason shown by the bar.
        reason: String,
    },
}

/// Starts the focus worker and returns its command and event channels.
#[derive(Clone, Copy, Debug, Default)]
pub struct FocusService;

impl FocusService {
    /// Start the worker thread and return its command and event channels.
    ///
    /// The worker creates its message-only window and foreground hook, then
    /// blocks in `GetMessageW`. If the thread cannot start, the returned
    /// channels are closed; a runtime Win32 failure keeps the worker alive and
    /// answers commands with [`FocusEvent::Failed`].
    pub fn start() -> (Sender<FocusCommand>, Receiver<FocusEvent>) {
        let (command_tx, command_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();
        let spawned = thread::Builder::new()
            .name(String::from("openotch-focus-broker"))
            .spawn(move || run(command_rx, event_tx));
        if spawned.is_err() {
            // Dropping the failed closure closed the receiver half, so every
            // command send fails and the event receiver ends immediately.
        }
        // The join handle is dropped on purpose: the worker lives for the
        // process and stops when the command sender is dropped.
        (command_tx, event_rx)
    }
}

/// Fake focus channels for tests: records commands and injects events.
pub mod fake {
    use super::{FocusCommand, FocusEvent};
    use std::sync::mpsc::{self, Receiver, Sender};

    /// A Win32-free focus worker double.
    ///
    /// The bar state receives [`Self::sender`]; tests drain commands with
    /// [`Self::commands`] and inject [`FocusEvent`] values with
    /// [`Self::inject`] into the receiver returned by [`Self::take_events`].
    pub struct FakeFocus {
        command_tx: Sender<FocusCommand>,
        command_rx: Receiver<FocusCommand>,
        event_tx: Sender<FocusEvent>,
        event_rx: Option<Receiver<FocusEvent>>,
        recorded: Vec<FocusCommand>,
    }

    impl Default for FakeFocus {
        fn default() -> Self {
            Self::new()
        }
    }

    impl FakeFocus {
        /// Create a fake with empty command and event channels.
        #[must_use]
        pub fn new() -> Self {
            let (command_tx, command_rx) = mpsc::channel();
            let (event_tx, event_rx) = mpsc::channel();
            Self {
                command_tx,
                command_rx,
                event_tx,
                event_rx: Some(event_rx),
                recorded: Vec::new(),
            }
        }

        /// A clone of the command sender to attach to a bar state.
        #[must_use]
        pub fn sender(&self) -> Sender<FocusCommand> {
            self.command_tx.clone()
        }

        /// Take the event receiver the bridge should consume.
        pub fn take_events(&mut self) -> Option<Receiver<FocusEvent>> {
            self.event_rx.take()
        }

        /// Inject one event as if the worker had sent it.
        ///
        /// Returns false when the event receiver was dropped.
        pub fn inject(&self, event: FocusEvent) -> bool {
            self.event_tx.send(event).is_ok()
        }

        /// Drain queued commands into the recorded list.
        pub fn pump(&mut self) {
            while let Ok(command) = self.command_rx.try_recv() {
                self.recorded.push(command);
            }
        }

        /// Every command sent so far, in order.
        pub fn commands(&mut self) -> &[FocusCommand] {
            self.pump();
            &self.recorded
        }
    }
}
mod lease;

use lease::{FocusLease, Foreground, LeaseEvent, RawWindow, ReleaseTarget};

/// State shared with the WinEvent callback on the worker thread.
struct WorkerState {
    lease: FocusLease,
    events: Sender<FocusEvent>,
}

impl WorkerState {
    /// Send one event; false when the bar dropped its receiver.
    fn send(&self, event: FocusEvent) -> bool {
        self.events.send(event).is_ok()
    }
}

thread_local! {
    /// Set on the worker thread before the hook is installed and read by the
    /// callback while `GetMessageW` waits.
    static WORKER: std::cell::RefCell<Option<WorkerState>> = const { std::cell::RefCell::new(None) };
}

/// Create the worker's message queue, window and hook, then pump messages.
fn run(commands: Receiver<FocusCommand>, events: Sender<FocusEvent>) {
    let mut message = MSG::default();
    // SAFETY: `message` is writable and `PM_NOREMOVE` only creates this
    // thread's message queue so the relay can post thread messages.
    unsafe {
        let _ = PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
    }
    // SAFETY: no arguments; returns the calling thread's id.
    let thread_id = unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() };
    let Some(window) = create_message_window() else {
        run_degraded(
            commands,
            events,
            thread_id,
            String::from("the focus broker window could not be created"),
        );
        return;
    };
    let Some(hook) = install_hook() else {
        // SAFETY: `window` was created by this thread and is not in use.
        unsafe {
            let _ = DestroyWindow(window);
        }
        run_degraded(
            commands,
            events,
            thread_id,
            String::from("the foreground focus hook could not be installed"),
        );
        return;
    };
    let queue = Arc::new(Mutex::new(VecDeque::new()));
    if !spawn_relay(commands, thread_id, Arc::clone(&queue)) {
        cleanup(window, hook);
        return;
    }
    WORKER.with(|cell| {
        *cell.borrow_mut() = Some(WorkerState {
            lease: FocusLease::default(),
            events,
        });
    });
    // Catch a foreground change between installing the hook and publishing state.
    process_foreground();
    loop {
        // SAFETY: `message` is writable and a null window handle requests this
        // thread's queue, where hook events and relay posts arrive.
        let result = unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) };
        if result <= 0 {
            break;
        }
        if message.message == WM_FOCUS_STOP {
            break;
        }
        if message.message == WM_FOCUS_COMMAND {
            let Some(commands) = drain_queue(&queue) else {
                break;
            };
            if !handle_commands(&commands) {
                break;
            }
            continue;
        }
        // SAFETY: `GetMessageW` filled `message` for this thread; translation
        // is intentionally best-effort and unused.
        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    WORKER.with(|cell| {
        *cell.borrow_mut() = None;
    });
    cleanup(window, hook);
}

/// Keep answering commands with honest failures when the hook or window failed.
fn run_degraded(
    commands: Receiver<FocusCommand>,
    events: Sender<FocusEvent>,
    thread_id: u32,
    reason: String,
) {
    let queue = Arc::new(Mutex::new(VecDeque::new()));
    if !spawn_relay(commands, thread_id, Arc::clone(&queue)) {
        return;
    }
    let mut message = MSG::default();
    loop {
        // SAFETY: `message` is writable and a null window handle requests this
        // thread's queue, where the relay posts commands.
        let result = unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) };
        if result <= 0 || message.message == WM_FOCUS_STOP {
            break;
        }
        if message.message != WM_FOCUS_COMMAND {
            continue;
        }
        let Some(commands) = drain_queue(&queue) else {
            break;
        };
        for command in commands {
            let sent = match command {
                FocusCommand::Release { owner } => {
                    events
                        .send(FocusEvent::Failed {
                            owner,
                            reason: reason.clone(),
                        })
                        .is_ok()
                        && events
                            .send(FocusEvent::Released {
                                owner,
                                restored: false,
                            })
                            .is_ok()
                }
                FocusCommand::ForegroundBounds => events
                    .send(FocusEvent::ForegroundDisplayHint { rect_px: None })
                    .is_ok(),
                FocusCommand::Arm { owner }
                | FocusCommand::OverlayFocused { owner }
                | FocusCommand::OverlayBlurred { owner }
                | FocusCommand::HandOff { owner }
                | FocusCommand::Forget { owner } => events
                    .send(FocusEvent::Failed {
                        owner,
                        reason: reason.clone(),
                    })
                    .is_ok(),
            };
            if !sent {
                return;
            }
        }
    }
}

/// Post a thread message whenever the command channel has work.
fn spawn_relay(
    commands: Receiver<FocusCommand>,
    thread_id: u32,
    queue: Arc<Mutex<VecDeque<FocusCommand>>>,
) -> bool {
    let spawned = thread::Builder::new()
        .name(String::from("openotch-focus-relay"))
        .spawn(move || {
            for command in commands {
                match queue.lock() {
                    Ok(mut queue) => queue.push_back(command),
                    Err(_) => return,
                }
                // SAFETY: `thread_id` belongs to the worker thread whose queue
                // was created before the relay started; the payload is unused.
                let posted = unsafe { PostThreadMessageW(thread_id, WM_FOCUS_COMMAND, 0, 0) };
                if posted == 0 {
                    return;
                }
            }
            // SAFETY: same worker thread queue as above; waking it ends the
            // pump once the command sender is dropped. The worker may already
            // have exited, so a failed post needs no recovery.
            let _ = unsafe { PostThreadMessageW(thread_id, WM_FOCUS_STOP, 0, 0) };
        });
    spawned.is_ok()
}

/// Drain every queued command; `None` when the shared queue was poisoned.
fn drain_queue(queue: &Arc<Mutex<VecDeque<FocusCommand>>>) -> Option<Vec<FocusCommand>> {
    let mut queue = queue.lock().ok()?;
    Some(queue.drain(..).collect())
}

/// Apply a drained batch to the worker state; false when the event receiver closed.
fn handle_commands(commands: &[FocusCommand]) -> bool {
    WORKER.with(|cell| {
        let mut slot = match cell.try_borrow_mut() {
            Ok(slot) => slot,
            Err(_) => return true,
        };
        let Some(state) = slot.as_mut() else {
            return true;
        };
        for command in commands {
            if !handle_command(state, *command) {
                return false;
            }
        }
        true
    })
}

/// Apply one focus command on the worker thread.
fn handle_command(state: &mut WorkerState, command: FocusCommand) -> bool {
    match command {
        FocusCommand::Arm { owner } => {
            let foreground = foreground_now();
            if let Foreground::Foreign(window) = foreground {
                state.lease.observe_foreign(window);
            }
            state.lease.arm(owner, foreground);
            true
        }
        FocusCommand::OverlayFocused { owner } => {
            let foreground = foreground_now();
            match state.lease.overlay_focused(owner, foreground) {
                Some(event) => apply_lease_event(state, event),
                None => true,
            }
        }
        FocusCommand::OverlayBlurred { owner } => {
            state.lease.overlay_blurred(owner);
            true
        }
        FocusCommand::Release { owner } => {
            let foreground = foreground_now();
            let saved_valid = state
                .lease
                .return_target()
                .is_some_and(window_is_restorable);
            let event = state.lease.release(owner, foreground, saved_valid);
            apply_lease_event(state, event)
        }
        FocusCommand::HandOff { owner } => {
            state.lease.handoff(owner);
            true
        }
        FocusCommand::Forget { owner } => {
            state.lease.forget(owner);
            true
        }
        FocusCommand::ForegroundBounds => state.send(FocusEvent::ForegroundDisplayHint {
            rect_px: foreground_bounds(),
        }),
    }
}

/// Execute one pure lease outcome on the worker thread.
fn apply_lease_event(state: &mut WorkerState, event: LeaseEvent) -> bool {
    match event {
        LeaseEvent::FocusLost(owner) => state.send(FocusEvent::FocusLost { owner }),
        LeaseEvent::Release {
            owner,
            target,
            restored,
        } => execute_release(state, owner, target, restored),
    }
}

/// Restore foreground for one release and send its acknowledgement.
fn execute_release(
    state: &mut WorkerState,
    owner: OverlayFocusId,
    target: ReleaseTarget,
    saved_restored: bool,
) -> bool {
    let (restored, failure) = match target {
        ReleaseTarget::Skip => (false, None),
        ReleaseTarget::Saved(window) => {
            // SAFETY: `window` came from a foreground observation and was
            // checked with `IsWindow` immediately before this call.
            let ok = unsafe { SetForegroundWindow(raw_to_hwnd(window)) } != 0;
            if ok {
                (saved_restored, None)
            } else {
                (
                    false,
                    Some(String::from("Windows did not restore the previous window")),
                )
            }
        }
        ReleaseTarget::Fallback => {
            let window = fallback_window();
            if window.is_null() {
                (
                    false,
                    Some(String::from(
                        "No shell or desktop window is available to restore focus",
                    )),
                )
            } else {
                // SAFETY: `window` is the live shell or desktop window handle
                // returned by `GetShellWindow` or `GetDesktopWindow`.
                let ok = unsafe { SetForegroundWindow(window) } != 0;
                if ok {
                    (false, None)
                } else {
                    (
                        false,
                        Some(String::from("Windows did not restore focus to the desktop")),
                    )
                }
            }
        }
    };
    if let Some(reason) = failure
        && !state.send(FocusEvent::Failed { owner, reason })
    {
        return false;
    }
    state.send(FocusEvent::Released { owner, restored })
}

/// Re-read the foreground window for the hook callback.
fn process_foreground() {
    WORKER.with(|cell| {
        let mut slot = match cell.try_borrow_mut() {
            Ok(slot) => slot,
            Err(_) => return,
        };
        let Some(state) = slot.as_mut() else {
            return;
        };
        let foreground = foreground_now();
        if let Some(LeaseEvent::FocusLost(owner)) = state.lease.foreground_changed(foreground)
            && !state.send(FocusEvent::FocusLost { owner })
        {
            // SAFETY: this runs on the worker thread; WM_QUIT wakes its loop.
            unsafe { PostQuitMessage(0) };
        }
    });
}

/// The hook callback: re-evaluate the foreground on a top-level foreground event.
unsafe extern "system" fn on_foreground(
    _hook: HWINEVENTHOOK,
    event: u32,
    _window: HWND,
    _id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    if event == EVENT_SYSTEM_FOREGROUND {
        process_foreground();
    }
}

/// Install the out-of-context foreground hook on this thread.
fn install_hook() -> Option<HWINEVENTHOOK> {
    let callback: WINEVENTPROC = Some(on_foreground);
    // SAFETY: `callback` is a valid `extern "system"` function pointer,
    // `WINEVENT_OUTOFCONTEXT` needs no module handle, and the hook filters the
    // single foreground event id.
    let hook = unsafe {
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
    (!hook.is_null()).then_some(hook)
}

/// Release the hook and destroy the message-only window.
fn cleanup(window: HWND, hook: HWINEVENTHOOK) {
    if !hook.is_null() {
        // SAFETY: `hook` came from `SetWinEventHook` on this thread and has
        // not been released yet. Cleanup is best effort as the thread exits.
        unsafe {
            let _ = UnhookWinEvent(hook);
        }
    }
    // SAFETY: `window` was created by this thread and is not in use. Cleanup
    // is best effort as the thread exits.
    unsafe {
        let _ = DestroyWindow(window);
    }
}

/// Create this thread's message-only wake window.
fn create_message_window() -> Option<HWND> {
    let class_name = wide(CLASS_NAME);
    let window_name = wide("Openotch Focus Broker");
    // SAFETY: no parameters; returns this process's module handle.
    let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
    if instance.is_null() {
        return None;
    }
    let class = WNDCLASSW {
        lpfnWndProc: Some(wndproc),
        hInstance: instance,
        lpszClassName: class_name.as_ptr(),
        ..WNDCLASSW::default()
    };
    // SAFETY: `class` is live for the call, its class name lives until the
    // function returns, and `wndproc` is a valid callback.
    let atom = unsafe { RegisterClassW(&class) };
    if atom == 0 {
        // SAFETY: `GetLastError` reads this thread's last error set by the
        // failed `RegisterClassW` call above.
        let code = unsafe { GetLastError() };
        // A previous worker in this process registered the same class with
        // this `wndproc` and left it registered when it exited; reuse it so a
        // bar disable/enable cycle does not leave the worker degraded.
        if code != ERROR_CLASS_ALREADY_EXISTS {
            return None;
        }
    }
    // SAFETY: the class is registered, both names are null-terminated and live
    // for the call, and `HWND_MESSAGE` creates a message-only window.
    let window = unsafe {
        CreateWindowExW(
            0,
            class_name.as_ptr(),
            window_name.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        )
    };
    (!window.is_null()).then_some(window)
}

/// Default window procedure: the worker only receives thread messages.
unsafe extern "system" fn wndproc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: every argument is supplied by the OS for this window; default
    // processing owns the message.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

/// Encode a string as a NUL-terminated UTF-16 buffer for Win32 calls.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Classify the current foreground window by process ownership.
fn foreground_now() -> Foreground {
    // SAFETY: `GetForegroundWindow` takes no arguments and returns an OS handle or null.
    let window = unsafe { GetForegroundWindow() };
    if window.is_null() {
        return Foreground::None;
    }
    if is_own_process(window) {
        Foreground::Own(hwnd_to_raw(window))
    } else {
        Foreground::Foreign(hwnd_to_raw(window))
    }
}

/// Whether the window belongs to this process (overlay or settings).
fn is_own_process(window: HWND) -> bool {
    let mut process_id = 0u32;
    // SAFETY: `window` is an OS handle and `process_id` is writable.
    unsafe {
        GetWindowThreadProcessId(window, &mut process_id);
    }
    process_id == std::process::id()
}

/// Whether a saved raw window handle still exists and belongs to another process.
fn window_is_restorable(raw: RawWindow) -> bool {
    if raw == 0 {
        return false;
    }
    let window = raw_to_hwnd(raw);
    // SAFETY: `window` is a raw handle value captured from a previous
    // `GetForegroundWindow` call; `IsWindow` validates it before use.
    if unsafe { IsWindow(window) } == 0 {
        return false;
    }
    !is_own_process(window)
}

/// The foreground window's physical-pixel rectangle, when one exists.
///
/// Used on the live HyperSearch host worker to choose the display containing
/// the foreground window before opening the overlay.
#[must_use]
pub fn foreground_window_bounds() -> Option<(i32, i32, i32, i32)> {
    foreground_bounds()
}

/// The pointer position in physical desktop pixels, when Windows reports it.
///
/// The live HyperSearch host falls back to the display under the pointer when
/// no foreground window bounds are available.
#[must_use]
pub fn pointer_position() -> Option<(i32, i32)> {
    let mut point = POINT::default();
    // SAFETY: `point` is a writable local and `GetCursorPos` fills it on success.
    if unsafe { GetCursorPos(&mut point) } == 0 {
        return None;
    }
    Some((point.x, point.y))
}

/// The foreground window's physical-pixel rectangle, when one exists.
fn foreground_bounds() -> Option<(i32, i32, i32, i32)> {
    // SAFETY: `GetForegroundWindow` takes no arguments.
    let window = unsafe { GetForegroundWindow() };
    if window.is_null() {
        return None;
    }
    let mut rect = RECT::default();
    // SAFETY: `window` is an OS handle and `rect` is writable.
    if unsafe { GetWindowRect(window, &mut rect) } == 0 {
        return None;
    }
    Some((rect.left, rect.top, rect.right, rect.bottom))
}

/// The shell window, or the desktop window when the shell handle is absent.
fn fallback_window() -> HWND {
    // SAFETY: no arguments; returns the shell window handle or null.
    let shell = unsafe { GetShellWindow() };
    if !shell.is_null() {
        return shell;
    }
    // SAFETY: no arguments; returns the desktop window handle.
    unsafe { GetDesktopWindow() }
}

/// Convert an OS window handle into the raw value stored in the pure lease.
fn hwnd_to_raw(window: HWND) -> RawWindow {
    window as isize
}

/// Convert a stored raw value back into an OS window handle.
fn raw_to_hwnd(raw: RawWindow) -> HWND {
    raw as HWND
}

/// Display for an owner id in diagnostics.
impl fmt::Display for OverlayFocusId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "overlay-focus:{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWNER: OverlayFocusId = OverlayFocusId(1);

    #[test]
    fn fake_focus_records_commands_and_injects_events() {
        let mut fake = fake::FakeFocus::new();
        let sender = fake.sender();
        let events = fake.take_events().expect("events receiver");
        sender
            .send(FocusCommand::Arm { owner: OWNER })
            .expect("command queued");
        sender
            .send(FocusCommand::Release { owner: OWNER })
            .expect("command queued");
        assert_eq!(
            fake.commands(),
            &[
                FocusCommand::Arm { owner: OWNER },
                FocusCommand::Release { owner: OWNER },
            ]
        );
        assert!(fake.inject(FocusEvent::FocusLost { owner: OWNER }));
        assert_eq!(
            events.try_recv(),
            Ok(FocusEvent::FocusLost { owner: OWNER })
        );
        assert!(fake.inject(FocusEvent::Released {
            owner: OWNER,
            restored: false,
        }));
        assert!(matches!(
            events.try_recv(),
            Ok(FocusEvent::Released {
                owner: OWNER,
                restored: false
            })
        ));
        assert!(fake.inject(FocusEvent::Failed {
            owner: OWNER,
            reason: String::from("denied"),
        }));
        assert!(events.try_recv().is_ok());
        assert!(fake.take_events().is_none(), "the receiver is taken once");
    }
}
