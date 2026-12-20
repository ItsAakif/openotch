//! Production preview host: native `thumbHost`, DWM thumbnails and worker loop.
//!
//! LIVE ONLY. This module is compiled for every platform build but its
//! backend is constructed only on the `openotch-preview` worker thread started
//! by [`super::spawn`]; tests and headless scenes never call that path.
//!
//! The native popup is a non-layered top-level window with `WS_POPUP` and the
//! `WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE` extended styles plus
//! the `WS_DISABLED` style (Win32 has no `WS_EX_DISABLED` extended style; the
//! disabled bit lives on the window style). It never takes focus. DWM
//! thumbnails are registered only while the popup is shown, updated into the
//! card hole rectangles, and unregistered on hide, close, focus loss, display
//! change, DPI failure and shutdown. A bounded pointer/focus timer runs only
//! while the popup is shown; nothing polls while hidden.

#![allow(unsafe_code)]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::mem::size_of;
use std::sync::mpsc::{Receiver, SyncSender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

use windows_sys::Win32::Foundation::{
    ERROR_CLASS_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EnumWindows, GetCursorPos,
    GetForegroundWindow, GetMessageW, GetWindowRect, GetWindowThreadProcessId, HWND_TOPMOST,
    IsWindow, IsWindowVisible, KillTimer, MSG, PM_NOREMOVE, PeekMessageW, PostMessageW,
    PostQuitMessage, PostThreadMessageW, RegisterClassExW, SC_CLOSE, SWP_HIDEWINDOW,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SetTimer, SetWindowPos,
    TranslateMessage, WM_APP, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_ERASEBKGND,
    WM_SYSCOMMAND, WM_TIMER, WNDCLASSEXW, WS_DISABLED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};

use super::controller::{HostController, HostSignal, PreviewBackend};
use super::model::{RawPreviewWindow, select_windows};
use super::win::{
    Candidate, activate_pipeline, collect_candidate, hole_rect_pixels, host_dpi, popup_pixels,
    raw_hwnd, rect_contains, register_thumbnail, unregister_thumbnail, update_thumbnail,
};
use super::{
    PreviewCardSpec, PreviewCommand, PreviewEvent, PreviewFallback, PreviewWindow, PreviewWindowId,
    WindowQuery,
};
use crate::taskbar::AppId;

/// Windows class name of the thumbnail host popup.
const CLASS_NAME: &str = "OpenotchPreviewThumbHost";
/// Window title of the thumbnail host popup.
const WINDOW_TITLE: &str = "Openotch Preview Host";
/// Posted when the relay queued one or more shell commands.
const WM_PREVIEW_COMMAND: u32 = WM_APP + 1;
/// Posted when the shell dropped its command sender.
const WM_PREVIEW_STOP: u32 = WM_APP + 2;
/// Timer identifier for the shown-only pointer/focus recheck.
const POINTER_TIMER_ID: usize = 1;
/// Pointer/focus recheck interval while the popup is shown, in milliseconds.
const POINTER_CHECK_MS: u32 = 100;
/// Most commands the relay queues before waiting for the worker; bounds memory.
const COMMAND_BACKLOG: usize = 64;

/// Bounded relay queue with backpressure: the relay waits for room instead of
/// dropping commands, so a Hide can never be lost behind a burst of moves.
struct CommandQueue {
    state: Mutex<CommandQueueState>,
    space: Condvar,
}

/// Shared queue fields guarded by the relay mutex.
struct CommandQueueState {
    /// Commands accepted from the shell channel but not yet run.
    items: VecDeque<PreviewCommand>,
    /// Set when the worker stops; waiting relay pushes return immediately.
    closed: bool,
}

impl CommandQueue {
    /// Create an empty open queue.
    fn new() -> Self {
        Self {
            state: Mutex::new(CommandQueueState {
                items: VecDeque::new(),
                closed: false,
            }),
            space: Condvar::new(),
        }
    }

    /// Push one command, waiting for room while the backlog is full.
    fn push(&self, command: PreviewCommand) -> bool {
        let Ok(mut state) = self.state.lock() else {
            return false;
        };
        while state.items.len() >= COMMAND_BACKLOG && !state.closed {
            let Ok(next) = self.space.wait(state) else {
                return false;
            };
            state = next;
        }
        if state.closed {
            return false;
        }
        state.items.push_back(command);
        true
    }

    /// Drain every queued command for the worker and wake waiting pushes.
    fn drain(&self) -> Option<Vec<PreviewCommand>> {
        let mut state = self.state.lock().ok()?;
        let drained: Vec<PreviewCommand> = state.items.drain(..).collect();
        self.space.notify_all();
        Some(drained)
    }

    /// Stop accepting commands and wake any relay thread waiting for room.
    fn close(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.closed = true;
            self.space.notify_all();
        }
    }
}

/// Metadata remembered for one window of the last queried app.
struct KnownWindow {
    /// The public window row, including updated fallback state.
    window: PreviewWindow,
    /// Owning process id verified before any close request.
    pid: u32,
}

/// One live DWM thumbnail registration.
struct RegisteredThumbnail {
    /// The card window the thumbnail belongs to.
    window: PreviewWindowId,
    /// DWM thumbnail handle returned by `DwmRegisterThumbnail`.
    thumb: isize,
}

/// Live backend owning the native thumbnail host window on the worker thread.
struct RealBackend {
    /// The top-level `thumbHost` popup window.
    host: HWND,
    /// Whether the popup is currently shown.
    shown: bool,
    /// Whether the shown-only pointer/focus timer is armed.
    timer_running: bool,
    /// Foreground window observed when the popup was shown, to detect focus loss.
    foreground_at_open: HWND,
    /// The last normalized card specification while shown, for DPI recompute.
    spec: Option<PreviewCardSpec>,
    /// Windows of the last queried app in display order (at most 18).
    known: Vec<KnownWindow>,
    /// Additional matching windows beyond the card cap.
    overflow: usize,
    /// Active DWM thumbnail registrations (at most 18, shown only).
    registered: Vec<RegisteredThumbnail>,
}

/// The worker-thread runtime stored in a thread local for the window procedure.
struct HostRuntime {
    /// Command/signal controller with the live backend.
    controller: HostController<RealBackend>,
    /// Bounded event sender to the shell.
    events: SyncSender<PreviewEvent>,
}

thread_local! {
    /// Worker-thread state readable from `thumb_host_proc` on the same thread.
    static RUNTIME: RefCell<Option<HostRuntime>> = const { RefCell::new(None) };
}

impl RealBackend {
    /// Create the native popup window hidden on the calling worker thread.
    fn create() -> Result<Self, String> {
        let class_wide = wide(CLASS_NAME);
        // SAFETY: null requests this process's module handle.
        let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
        if instance.is_null() {
            return Err(String::from(
                "the preview host module handle is unavailable",
            ));
        }
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(thumb_host_proc),
            hInstance: instance,
            lpszClassName: class_wide.as_ptr(),
            ..WNDCLASSEXW::default()
        };
        // SAFETY: `class` is live for the call, its class name buffer outlives
        // the call, and `thumb_host_proc` is a valid `extern "system"` callback.
        let atom = unsafe { RegisterClassExW(&class) };
        if atom == 0 {
            // SAFETY: reads this thread's last error from the failed call above.
            let code = unsafe { GetLastError() };
            if code != ERROR_CLASS_ALREADY_EXISTS {
                return Err(String::from(
                    "the preview host window class could not be registered",
                ));
            }
        }
        let title_wide = wide(WINDOW_TITLE);
        // SAFETY: the class is registered; both strings are NUL-terminated and
        // live for the call. The popup is topmost, tool, no-activate and
        // disabled (`WS_DISABLED`; Win32 has no `WS_EX_DISABLED`), non-layered
        // (no `WS_EX_LAYERED`) and created hidden (no `WS_VISIBLE`).
        let host = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class_wide.as_ptr(),
                title_wide.as_ptr(),
                WS_POPUP | WS_DISABLED,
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
        if host.is_null() {
            return Err(String::from(
                "the preview thumbnail host window could not be created",
            ));
        }
        Ok(Self {
            host,
            shown: false,
            timer_running: false,
            foreground_at_open: std::ptr::null_mut(),
            spec: None,
            known: Vec::new(),
            overflow: 0,
            registered: Vec::new(),
        })
    }

    /// The current window rows with their latest fallback state.
    fn resolved_query(&self) -> WindowQuery {
        WindowQuery {
            windows: self
                .known
                .iter()
                .map(|known| known.window.clone())
                .collect(),
            overflow: self.overflow,
        }
    }

    /// Index of the remembered window with this id.
    fn known_index(&self, window: PreviewWindowId) -> Option<usize> {
        self.known
            .iter()
            .position(|known| known.window.id == window)
    }

    /// Mark one remembered window as needing the icon fallback.
    fn mark_icon_fallback(&mut self, window: PreviewWindowId) {
        if let Some(index) = self.known_index(window) {
            self.known[index].window.fallback = PreviewFallback::Icon;
        }
    }

    /// Show or move the popup and synchronize DWM registrations with the cards.
    fn present(&mut self, spec: &PreviewCardSpec) -> Result<WindowQuery, String> {
        let dpi = host_dpi(self.host);
        let (x, y, width, height) = popup_pixels(spec, dpi);
        // SAFETY: `self.host` is the live popup owned by this worker thread;
        // SWP_NOACTIVATE and the disabled/no-activate styles keep focus away.
        let placed = unsafe {
            SetWindowPos(
                self.host,
                HWND_TOPMOST,
                x,
                y,
                width.max(1),
                height.max(1),
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            )
        };
        if placed == 0 {
            return Err(String::from("the preview popup could not be positioned"));
        }
        if !self.shown {
            // SAFETY: read-only foreground query recorded so the shown-only
            // pointer timer can detect when another window takes the foreground.
            self.foreground_at_open = unsafe { GetForegroundWindow() };
        }
        self.shown = true;
        if !self.timer_running {
            // SAFETY: `self.host` is live and `POINTER_TIMER_ID` is our id;
            // `WM_TIMER` is delivered to `thumb_host_proc` on this thread.
            let timer = unsafe { SetTimer(self.host, POINTER_TIMER_ID, POINTER_CHECK_MS, None) };
            if timer != 0 {
                self.timer_running = true;
            }
        }
        self.apply_cards(spec, dpi);
        self.spec = Some(spec.clone());
        Ok(self.resolved_query())
    }

    /// Register or update thumbnails for the visible cards; drop stale ones.
    fn apply_cards(&mut self, spec: &PreviewCardSpec, dpi: u32) {
        let mut update_failed: Vec<PreviewWindowId> = Vec::new();
        for card in &spec.cards {
            let Some(index) = self.known_index(card.window) else {
                continue;
            };
            if self.known[index].window.fallback != PreviewFallback::Thumbnail {
                continue;
            }
            let hole = hole_rect_pixels(card.hole, dpi);
            if hole.right <= hole.left || hole.bottom <= hole.top {
                continue;
            }
            if let Some(registered) = self
                .registered
                .iter()
                .find(|registered| registered.window == card.window)
            {
                if update_thumbnail(registered.thumb, hole).is_err() {
                    update_failed.push(card.window);
                }
                continue;
            }
            let raw = raw_hwnd(card.window);
            match register_thumbnail(self.host, raw, hole) {
                Ok(thumb) => self.registered.push(RegisteredThumbnail {
                    window: card.window,
                    thumb,
                }),
                Err(_reason) => update_failed.push(card.window),
            }
        }
        for window in &update_failed {
            self.mark_icon_fallback(*window);
        }
        let keep: Vec<PreviewWindowId> = spec
            .cards
            .iter()
            .map(|card| card.window)
            .filter(|window| !update_failed.contains(window))
            .collect();
        let mut kept = Vec::with_capacity(self.registered.len());
        let existing = std::mem::take(&mut self.registered);
        for registration in existing {
            let allowed = keep.contains(&registration.window)
                && self.known_index(registration.window).is_some_and(|index| {
                    self.known[index].window.fallback == PreviewFallback::Thumbnail
                });
            if allowed {
                kept.push(registration);
            } else {
                unregister_thumbnail(registration.thumb);
            }
        }
        self.registered = kept;
    }

    /// Remove one window's registration if present.
    fn unregister_window(&mut self, window: PreviewWindowId) {
        let mut kept = Vec::with_capacity(self.registered.len());
        for registration in self.registered.drain(..) {
            if registration.window == window {
                unregister_thumbnail(registration.thumb);
            } else {
                kept.push(registration);
            }
        }
        self.registered = kept;
    }

    /// Stop the shown-only timer and hide the popup.
    fn hide_popup(&mut self) {
        if self.timer_running {
            // SAFETY: `self.host` is live on this worker thread and the timer id
            // was armed by `SetTimer` above.
            unsafe {
                let _ = KillTimer(self.host, POINTER_TIMER_ID);
            }
            self.timer_running = false;
        }
        self.unregister_all();
        if self.shown {
            // SAFETY: `self.host` is the live popup owned by this thread; the
            // flags hide it without moving, resizing, reordering or activating.
            unsafe {
                let _ = SetWindowPos(
                    self.host,
                    std::ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_HIDEWINDOW | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
                );
            }
        }
        self.shown = false;
        self.spec = None;
        self.foreground_at_open = std::ptr::null_mut();
    }

    /// Unregister every live thumbnail registration.
    fn unregister_all(&mut self) {
        for registration in self.registered.drain(..) {
            unregister_thumbnail(registration.thumb);
        }
    }
}

impl PreviewBackend for RealBackend {
    fn query_windows(&mut self, app: &AppId) -> Result<WindowQuery, String> {
        let mut candidates: Vec<Candidate> = Vec::new();
        let pointer = &mut candidates as *mut Vec<Candidate> as LPARAM;
        // SAFETY: the callback runs synchronously inside this call and only
        // pushes into the live local vector behind `pointer`.
        let enumerated = unsafe { EnumWindows(Some(collect_candidate), pointer) };
        if enumerated == 0 {
            return Err(String::from("Windows could not enumerate open windows"));
        }
        let raw: Vec<RawPreviewWindow> = candidates
            .iter()
            .map(|candidate| candidate.preview.clone())
            .collect();
        let query = select_windows(&raw, app);
        self.known = query
            .windows
            .iter()
            .map(|window| {
                let pid = candidates
                    .iter()
                    .find(|candidate| candidate.raw == window.id.raw())
                    .map_or(0, |candidate| candidate.pid);
                KnownWindow {
                    window: window.clone(),
                    pid,
                }
            })
            .collect();
        self.overflow = query.overflow;
        Ok(query)
    }

    fn show(&mut self, spec: &PreviewCardSpec) -> Result<WindowQuery, String> {
        self.present(spec)
    }

    fn move_spec(&mut self, spec: &PreviewCardSpec) -> Result<WindowQuery, String> {
        self.present(spec)
    }

    fn hide(&mut self) -> Result<(), String> {
        self.hide_popup();
        Ok(())
    }

    fn close_window(&mut self, window: PreviewWindowId) -> Result<(), String> {
        let Some(index) = self.known_index(window) else {
            return Err(String::from("the preview window is no longer available"));
        };
        let pid = self.known[index].pid;
        let raw = raw_hwnd(window);
        // SAFETY: `raw` is a raw handle captured from our own enumeration;
        // every call below is a read-only validation or a posted close request.
        let posted = unsafe {
            if raw.is_null() || IsWindow(raw) == 0 || IsWindowVisible(raw) == 0 {
                return Err(String::from("the preview window is no longer available"));
            }
            let mut current_pid = 0u32;
            GetWindowThreadProcessId(raw, &mut current_pid);
            if current_pid == 0 || current_pid != pid {
                return Err(String::from("the preview window is no longer available"));
            }
            PostMessageW(raw, WM_SYSCOMMAND, SC_CLOSE as usize, 0) != 0
        };
        if !posted {
            return Err(String::from("the app window refused the close request"));
        }
        self.unregister_window(window);
        Ok(())
    }

    fn activate_window(&mut self, window: PreviewWindowId) -> Result<(), String> {
        if self.known_index(window).is_none() {
            return Err(String::from("the preview window is no longer available"));
        }
        activate_pipeline(raw_hwnd(window))
    }

    fn recompute_dpi(&mut self) -> Result<(), String> {
        if !self.shown {
            return Ok(());
        }
        let Some(spec) = self.spec.clone() else {
            return Ok(());
        };
        let dpi = host_dpi(self.host);
        let (x, y, width, height) = popup_pixels(&spec, dpi);
        // SAFETY: `self.host` is the live popup owned by this worker thread;
        // SWP_NOACTIVATE keeps focus out of the disabled popup.
        let placed = unsafe {
            SetWindowPos(
                self.host,
                HWND_TOPMOST,
                x,
                y,
                width.max(1),
                height.max(1),
                SWP_NOACTIVATE,
            )
        };
        if placed == 0 {
            return Err(String::from("the preview popup could not be resized"));
        }
        self.apply_cards(&spec, dpi);
        self.spec = Some(spec);
        Ok(())
    }

    fn poll_signals(&mut self) -> Option<HostSignal> {
        if !self.shown {
            return None;
        }
        // SAFETY: read-only foreground query on the worker thread.
        let foreground = unsafe { GetForegroundWindow() };
        if !foreground.is_null() && foreground != self.host && foreground != self.foreground_at_open
        {
            return Some(HostSignal::FocusLost);
        }
        let mut point = POINT { x: 0, y: 0 };
        // SAFETY: `point` is writable and the cursor query takes no handle.
        if unsafe { GetCursorPos(&mut point) } == 0 {
            return Some(HostSignal::PointerCheck {
                over_app: false,
                over_popup: false,
            });
        }
        let mut host_rect = RECT::default();
        // SAFETY: `self.host` is live and `host_rect` is writable.
        let over_popup = unsafe { GetWindowRect(self.host, &mut host_rect) } != 0
            && rect_contains(host_rect, point);
        let mut over_app = false;
        if !over_popup {
            for known in &self.known {
                let raw = raw_hwnd(known.window.id);
                let mut rect = RECT::default();
                // SAFETY: `raw` came from our own enumeration; a failed or
                // closed handle simply does not contain the pointer.
                if unsafe { GetWindowRect(raw, &mut rect) } != 0 && rect_contains(rect, point) {
                    over_app = true;
                    break;
                }
            }
        }
        Some(HostSignal::PointerCheck {
            over_app,
            over_popup,
        })
    }

    fn shutdown(&mut self) {
        self.hide_popup();
        if !self.host.is_null() {
            // SAFETY: `self.host` was created by this worker thread and is
            // destroyed exactly once; the handle is cleared immediately after.
            unsafe {
                if IsWindow(self.host) != 0 {
                    let _ = DestroyWindow(self.host);
                }
            }
            self.host = std::ptr::null_mut();
        }
    }
}

/// Encode a string as NUL-terminated UTF-16 for Win32 calls.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Deliver one event to the shell; pointer signals are transient and dropped
/// when the bounded queue is full, other events apply backpressure.
fn deliver(events: &SyncSender<PreviewEvent>, event: PreviewEvent) {
    match event {
        // Transient pointer signals coalesce; dropping one when the shell lags
        // is safe because the next shown-only tick recomputes the state.
        PreviewEvent::PointerRecheck { .. }
        | PreviewEvent::PointerEnteredPopup
        | PreviewEvent::PointerLeftPopup => {
            let _ = events.try_send(event);
        }
        other => {
            // Bounded backpressure: the worker waits for the shell to drain its
            // queue or drop the receiver (which ends the wait immediately).
            let _ = events.send(other);
        }
    }
}

/// Worker loop: pump window messages and execute shell commands on this thread.
pub(crate) fn run(commands: Receiver<PreviewCommand>, events: SyncSender<PreviewEvent>) {
    let mut message = MSG::default();
    // SAFETY: `PM_NOREMOVE` creates this thread's message queue so the relay
    // can post command messages to it.
    unsafe {
        let _ = PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
    }
    // SAFETY: returns the calling thread's id.
    let thread_id = unsafe { GetCurrentThreadId() };
    let backend = match RealBackend::create() {
        Ok(backend) => backend,
        Err(_reason) => {
            // Dropping the command receiver makes the live handle report
            // HostUnavailable on send and poll; no partial host is left behind.
            return;
        }
    };
    let queue = Arc::new(CommandQueue::new());
    if !spawn_relay(commands, thread_id, Arc::clone(&queue)) {
        let mut backend = backend;
        backend.shutdown();
        return;
    }
    RUNTIME.with(|cell| {
        *cell.borrow_mut() = Some(HostRuntime {
            controller: HostController::new(backend),
            events,
        });
    });
    loop {
        // SAFETY: `message` is writable and a null window handle retrieves this
        // thread's queued posted messages, timer messages and sent messages.
        let result = unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) };
        if result <= 0 {
            break;
        }
        if message.message == WM_PREVIEW_COMMAND {
            let Some(drained) = queue.drain() else {
                break;
            };
            let mut stop = false;
            RUNTIME.with(|cell| {
                let Ok(mut slot) = cell.try_borrow_mut() else {
                    stop = true;
                    return;
                };
                let Some(runtime) = slot.as_mut() else {
                    stop = true;
                    return;
                };
                let events = runtime.events.clone();
                let mut emit = |event: PreviewEvent| deliver(&events, event);
                for command in drained {
                    if !runtime.controller.command(command, &mut emit) {
                        stop = true;
                        break;
                    }
                }
            });
            if stop {
                break;
            }
            continue;
        }
        if message.message == WM_PREVIEW_STOP {
            break;
        }
        // SAFETY: `GetMessageW` filled `message` for this thread; translated
        // and dispatched so `thumb_host_proc` receives timers and display/DPI
        // change notifications for the popup window.
        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    queue.close();
    let runtime = RUNTIME.with(|cell| cell.borrow_mut().take());
    if let Some(mut runtime) = runtime {
        runtime.controller.shutdown();
    }
}

/// Post a thread message whenever the command channel has work.
fn spawn_relay(
    commands: Receiver<PreviewCommand>,
    thread_id: u32,
    queue: Arc<CommandQueue>,
) -> bool {
    let spawned = thread::Builder::new()
        .name(String::from("openotch-preview-cmd"))
        .spawn(move || {
            for command in commands {
                if !queue.push(command) {
                    return;
                }
                // SAFETY: `thread_id` belongs to the worker thread whose queue
                // exists; a failed post means the worker already exited.
                let posted = unsafe { PostThreadMessageW(thread_id, WM_PREVIEW_COMMAND, 0, 0) };
                if posted == 0 {
                    return;
                }
            }
            // SAFETY: same worker queue; waking it on channel close ends the
            // pump after cleanup. A failed post means the worker already ended.
            let _ = unsafe { PostThreadMessageW(thread_id, WM_PREVIEW_STOP, 0, 0) };
        });
    spawned.is_ok()
}

/// Run one controller tick from the shown-only timer on the worker thread.
fn tick_runtime() {
    RUNTIME.with(|cell| {
        let Ok(mut slot) = cell.try_borrow_mut() else {
            return;
        };
        let Some(runtime) = slot.as_mut() else {
            return;
        };
        let events = runtime.events.clone();
        let mut emit = |event: PreviewEvent| deliver(&events, event);
        runtime.controller.tick(&mut emit);
    });
}

/// Apply one host signal from the window procedure on the worker thread.
fn signal_runtime(signal: HostSignal) {
    RUNTIME.with(|cell| {
        let Ok(mut slot) = cell.try_borrow_mut() else {
            return;
        };
        let Some(runtime) = slot.as_mut() else {
            return;
        };
        let events = runtime.events.clone();
        let mut emit = |event: PreviewEvent| deliver(&events, event);
        runtime.controller.signal(signal, &mut emit);
    });
}

/// Window procedure for the disabled preview thumbnail host popup.
unsafe extern "system" fn thumb_host_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_ERASEBKGND => 1,
        WM_TIMER => {
            if wparam == POINTER_TIMER_ID {
                tick_runtime();
            }
            0
        }
        WM_DPICHANGED => {
            signal_runtime(HostSignal::DpiChanged);
            0
        }
        WM_DISPLAYCHANGE => {
            signal_runtime(HostSignal::DisplayChanged);
            0
        }
        WM_DESTROY => {
            // SAFETY: ends this thread's message loop; the loop also exits when
            // the worker drops its runtime during shutdown.
            unsafe {
                PostQuitMessage(0);
            }
            0
        }
        _ => {
            // SAFETY: every argument is supplied by the OS for this window;
            // default processing owns the message.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
    }
}
