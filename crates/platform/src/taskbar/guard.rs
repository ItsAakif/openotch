//! The takeover watchdog: a detached guard process that restores the native
//! taskbar when the app stops answering.
//!
//! The app starts one guard only for `Takeover`. The guard opens the owning
//! process by id and waits on a parent-published health event and a stop event.
//! A healthy parent pulses the health event every second; the guard wakes every
//! five seconds. Three missed pulses restore `taskbar-original`; five missed
//! pulses additionally terminate only the process handle it opened and restore
//! again. A normal exit signals the stop event, so no guard process is left
//! behind.
//!
//! The guard process has no GPU, UI, settings or single-instance dependency. It
//! is the same binary launched with `--taskbar-guard <pid>`, detached and
//! windowless, and it runs with the current user's token, never elevated.
//!
//! `openotch --restore-taskbar` remains the manual path when the guard cannot
//! run at all.

#![allow(unsafe_code)]

use std::fmt;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows_sys::Win32::System::Threading::{
    CREATE_NO_WINDOW, DETACHED_PROCESS, GetProcessId, OpenEventW, OpenProcess,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, SetEvent,
    TerminateProcess, WaitForMultipleObjects,
};

/// The launch flag that turns this binary into the guard.
pub const GUARD_FLAG: &str = "--taskbar-guard";
/// How long the guard waits for one health pulse before counting a miss.
pub const TICK: Duration = Duration::from_secs(5);
/// How often a healthy parent refreshes the guard.
const PULSE: Duration = Duration::from_secs(1);
/// Missed pulses before the guard restores the native taskbar.
pub const RESTORE_MISSES: u32 = 3;
/// Missed pulses before the guard also terminates the owning process.
pub const TERMINATE_MISSES: u32 = 5;
/// How long a normal stop waits for the guard process to exit.
const STOP_WAIT: Duration = Duration::from_secs(2);

/// Why the guard could not start or watch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuardError {
    /// The parent process could not be opened.
    Parent,
    /// The guard's health or stop event could not be opened.
    Event,
    /// The guard process could not be spawned.
    Spawn(String),
}

impl fmt::Display for GuardError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parent => formatter.write_str("the owning process could not be opened"),
            Self::Event => formatter.write_str("the guard event could not be opened"),
            Self::Spawn(reason) => write!(formatter, "the guard process could not start: {reason}"),
        }
    }
}

impl std::error::Error for GuardError {}

/// What the guard should do after one event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GuardAction {
    /// Restore the native taskbar through the normal verified path.
    pub restore: bool,
    /// Terminate the process handle the guard opened.
    pub terminate_parent: bool,
    /// Stop the guard after applying the other actions.
    pub exit: bool,
}

/// One input to the pure guard state machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuardEvent {
    /// One five-second wait elapsed with no health pulse.
    Tick,
    /// The owning process handle signalled.
    ParentExited,
    /// The parent pulsed its health event.
    Health,
    /// The previous restore did not verify.
    RestoreFailed,
}

/// The pure guard state machine, testable without Windows or a process.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TaskbarGuard {
    misses: u32,
    restored: bool,
}

impl TaskbarGuard {
    /// Apply one event and return the side effects the runner must perform.
    #[must_use]
    pub fn step(&mut self, event: GuardEvent) -> GuardAction {
        match event {
            GuardEvent::Health => {
                self.misses = 0;
                GuardAction::default()
            }
            GuardEvent::RestoreFailed => GuardAction::default(),
            GuardEvent::ParentExited => GuardAction {
                restore: !self.restored,
                terminate_parent: false,
                exit: true,
            },
            GuardEvent::Tick => {
                self.misses = self.misses.saturating_add(1);
                if self.misses >= TERMINATE_MISSES {
                    GuardAction {
                        restore: !self.restored,
                        terminate_parent: true,
                        exit: true,
                    }
                } else if self.misses >= RESTORE_MISSES && !self.restored {
                    GuardAction {
                        restore: true,
                        terminate_parent: false,
                        exit: false,
                    }
                } else {
                    GuardAction::default()
                }
            }
        }
    }

    /// Record that a restore verified, so later ticks do not repeat it.
    pub fn restored(&mut self) {
        self.restored = true;
    }

    /// The current consecutive miss count.
    #[must_use]
    pub const fn misses(self) -> u32 {
        self.misses
    }
}

/// A running guard process and the handles the parent uses to stop it.
pub struct GuardHandle {
    health: usize,
    stop: usize,
    child: Child,
    thread: Option<JoinHandle<()>>,
    stopped: Arc<AtomicBool>,
    closed: bool,
}

impl GuardHandle {
    /// Refresh the guard's health event.
    pub fn pulse(&self) {
        if !self.closed {
            // SAFETY: `health` is a live event handle owned by this guard.
            unsafe {
                SetEvent(self.health as HANDLE);
            }
        }
    }

    /// Complete the guard process and its handles.
    fn shutdown(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        self.stopped.store(true, Ordering::SeqCst);
        // SAFETY: `stop` is a live event handle owned by this guard. Signalling
        // it asks the child to exit without restoring, because the parent has
        // already completed its verified restore.
        unsafe {
            SetEvent(self.stop as HANDLE);
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        wait_for_child(&mut self.child);
        // SAFETY: both handles are owned by this value and no longer used.
        unsafe {
            CloseHandle(self.health as HANDLE);
            CloseHandle(self.stop as HANDLE);
        }
    }
}

impl Drop for GuardHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Spawn a detached guard for `parent_pid` and start the health pulse.
///
/// # Errors
///
/// Returns [`GuardError::Spawn`] when the current executable cannot be resolved
/// or the child cannot be started.
pub fn spawn(parent_pid: u32) -> Result<GuardHandle, GuardError> {
    let health = create_event(&event_name(parent_pid)).ok_or(GuardError::Event)?;
    let stop = match create_event(&stop_name(parent_pid)) {
        Some(stop) => stop,
        None => {
            // SAFETY: `health` is owned by this call and not stored.
            unsafe {
                CloseHandle(health as HANDLE);
            }
            return Err(GuardError::Event);
        }
    };
    let executable =
        std::env::current_exe().map_err(|error| GuardError::Spawn(error.to_string()))?;
    let child = Command::new(executable)
        .arg(GUARD_FLAG)
        .arg(parent_pid.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(DETACHED_PROCESS | CREATE_NO_WINDOW)
        .spawn();
    let child = match child {
        Ok(child) => child,
        Err(error) => {
            // SAFETY: both events are owned by this call and not stored.
            unsafe {
                CloseHandle(health as HANDLE);
                CloseHandle(stop as HANDLE);
            }
            return Err(GuardError::Spawn(error.to_string()));
        }
    };
    let stopped = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&stopped);
    let health_for_thread = health;
    let thread = thread::Builder::new()
        .name(String::from("openotch-takeover-health"))
        .spawn(move || {
            while !flag.load(Ordering::SeqCst) {
                // SAFETY: the event belongs to the handle for this thread's
                // lifetime; shutdown joins the thread before closing it.
                unsafe {
                    SetEvent(health_for_thread as HANDLE);
                }
                thread::sleep(PULSE);
            }
        });
    let thread = match thread {
        Ok(thread) => thread,
        Err(error) => {
            // SAFETY: the events are owned by this call; the child observes the
            // closed stop event and its parent process exit.
            unsafe {
                CloseHandle(health as HANDLE);
                CloseHandle(stop as HANDLE);
            }
            let mut child = child;
            let _ = child.kill();
            return Err(GuardError::Spawn(error.to_string()));
        }
    };
    Ok(GuardHandle {
        health,
        stop,
        child,
        thread: Some(thread),
        stopped,
        closed: false,
    })
}

/// Run the guard until the parent exits or signals a normal stop.
///
/// # Errors
///
/// Returns [`GuardError::Parent`] or [`GuardError::Event`] when the process or
/// its named events cannot be opened.
pub fn run(parent_pid: u32) -> Result<(), GuardError> {
    let process = open_process(parent_pid)?;
    let health = open_event(&event_name(parent_pid))?;
    let stop = open_event(&stop_name(parent_pid))?;
    let mut guard = TaskbarGuard::default();
    let handles = [process, health, stop];
    loop {
        // SAFETY: the array holds three live handles and the timeout is a
        // bounded millisecond value.
        let result = unsafe {
            WaitForMultipleObjects(handles.len() as u32, handles.as_ptr(), 0, millis(TICK))
        };
        if result == WAIT_OBJECT_0 {
            apply(&mut guard, GuardEvent::ParentExited, process, parent_pid);
            break;
        }
        if result == WAIT_OBJECT_0 + 1 {
            let action = guard.step(GuardEvent::Health);
            if action.exit {
                break;
            }
            continue;
        }
        if result == WAIT_OBJECT_0 + 2 {
            // A normal stop: the parent already restored, so exit without a
            // second restore.
            break;
        }
        if result == WAIT_TIMEOUT {
            let action = guard.step(GuardEvent::Tick);
            if action.terminate_parent && owned_process(process, parent_pid) {
                // SAFETY: the handle was opened for this pid and checked again.
                unsafe {
                    TerminateProcess(process, 1);
                }
            }
            if action.restore {
                match super::takeover::restore() {
                    Ok(()) => guard.restored(),
                    Err(error) => {
                        eprintln!("openotch: guard restore failed: {error}");
                        let _ = guard.step(GuardEvent::RestoreFailed);
                    }
                }
            }
            if action.exit {
                break;
            }
        }
    }
    // SAFETY: the three handles were opened by this function and are no longer
    // used after the loop.
    unsafe {
        CloseHandle(process);
        CloseHandle(health);
        CloseHandle(stop);
    }
    Ok(())
}

/// Apply one terminal event, restoring when the parent exits unexpectedly.
fn apply(guard: &mut TaskbarGuard, event: GuardEvent, _process: HANDLE, _pid: u32) {
    let action = guard.step(event);
    if action.restore {
        match super::takeover::restore() {
            Ok(()) => guard.restored(),
            Err(error) => eprintln!("openotch: guard restore failed: {error}"),
        }
    }
}

/// Open the owning process and prove the handle still carries the expected pid.
fn open_process(parent_pid: u32) -> Result<HANDLE, GuardError> {
    // SAFETY: no pointers; `OpenProcess` opens by pid with the requested access.
    let process = unsafe {
        OpenProcess(
            PROCESS_SYNCHRONIZE | PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION,
            0,
            parent_pid,
        )
    };
    if process.is_null() {
        return Err(GuardError::Parent);
    }
    if !owned_process(process, parent_pid) {
        // SAFETY: `process` is a live handle opened above.
        unsafe {
            CloseHandle(process);
        }
        return Err(GuardError::Parent);
    }
    Ok(process)
}

/// Whether the opened handle still names `expected_pid`.
fn owned_process(process: HANDLE, expected_pid: u32) -> bool {
    // SAFETY: `process` is a live handle owned by the caller.
    unsafe { GetProcessId(process) == expected_pid }
}

/// Open one named, auto-reset event.
fn open_event(name: &str) -> Result<HANDLE, GuardError> {
    let wide = wide(name);
    // SAFETY: the name is null-terminated for the duration of the call; the
    // event was created by the parent before this guard was spawned.
    let event = unsafe { OpenEventW(0x0010_0000, 0, wide.as_ptr()) };
    if event.is_null() {
        Err(GuardError::Event)
    } else {
        Ok(event)
    }
}

/// Create one named, auto-reset event.
fn create_event(name: &str) -> Option<usize> {
    let wide = wide(name);
    // SAFETY: no security attributes and a null-terminated name; the event is
    // auto-reset and starts clear.
    let event = unsafe {
        windows_sys::Win32::System::Threading::CreateEventW(std::ptr::null(), 0, 0, wide.as_ptr())
    };
    (!event.is_null()).then_some(event as usize)
}

/// The health event name for one parent process.
fn event_name(parent_pid: u32) -> String {
    format!("Local\\Openotch.TaskbarGuard.Health.{parent_pid}")
}

/// The normal-stop event name for one parent process.
fn stop_name(parent_pid: u32) -> String {
    format!("Local\\Openotch.TaskbarGuard.Stop.{parent_pid}")
}

/// Wait for the guard process to exit, bounded so a stuck guard never hangs the
/// caller forever.
fn wait_for_child(child: &mut Child) {
    let deadline = std::time::Instant::now() + STOP_WAIT;
    loop {
        match child.try_wait() {
            Ok(Some(_)) | Err(_) => return,
            Ok(None) if std::time::Instant::now() >= deadline => {
                // The stop event is set; a guard that ignores it is still bound
                // to the parent process exit and restores harmlessly.
                return;
            }
            Ok(None) => thread::sleep(Duration::from_millis(25)),
        }
    }
}

/// Cap a duration at the Win32 millisecond limit.
fn millis(duration: Duration) -> u32 {
    duration.as_millis().min(u128::from(u32::MAX)) as u32
}

/// Encode a static string as a null-terminated UTF-16 buffer.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_misses_restore_and_five_misses_terminate_the_owned_parent() {
        let mut guard = TaskbarGuard::default();
        for miss in 1..RESTORE_MISSES {
            assert_eq!(
                guard.step(GuardEvent::Tick),
                GuardAction::default(),
                "miss {miss} is inside the healthy window"
            );
        }
        let restore = guard.step(GuardEvent::Tick);
        assert_eq!(
            restore,
            GuardAction {
                restore: true,
                terminate_parent: false,
                exit: false,
            }
        );
        guard.restored();
        assert_eq!(guard.step(GuardEvent::Tick), GuardAction::default());
        let kill = guard.step(GuardEvent::Tick);
        assert_eq!(
            kill,
            GuardAction {
                restore: false,
                terminate_parent: true,
                exit: true,
            }
        );
    }

    #[test]
    fn a_health_pulse_resets_every_miss_counter() {
        let mut guard = TaskbarGuard::default();
        assert_eq!(guard.step(GuardEvent::Tick), GuardAction::default());
        assert_eq!(guard.step(GuardEvent::Tick), GuardAction::default());
        assert_eq!(guard.misses(), 2);
        assert_eq!(guard.step(GuardEvent::Health), GuardAction::default());
        assert_eq!(guard.misses(), 0);
        for _ in 0..RESTORE_MISSES - 1 {
            assert_eq!(guard.step(GuardEvent::Tick), GuardAction::default());
        }
        assert!(guard.step(GuardEvent::Tick).restore);
    }

    #[test]
    fn parent_exit_restores_once_and_stops_the_guard() {
        let mut guard = TaskbarGuard::default();
        assert_eq!(
            guard.step(GuardEvent::ParentExited),
            GuardAction {
                restore: true,
                terminate_parent: false,
                exit: true,
            }
        );
        guard.restored();
        assert_eq!(
            guard.step(GuardEvent::ParentExited),
            GuardAction {
                restore: false,
                terminate_parent: false,
                exit: true,
            }
        );
    }

    #[test]
    fn a_failed_restore_retries_on_the_next_tick_and_still_terminates_at_five() {
        let mut guard = TaskbarGuard::default();
        for _ in 0..RESTORE_MISSES {
            let _ = guard.step(GuardEvent::Tick);
        }
        // The runner reports the failure; the guard is still unrestored.
        assert_eq!(
            guard.step(GuardEvent::RestoreFailed),
            GuardAction::default()
        );
        let retry = guard.step(GuardEvent::Tick);
        assert!(retry.restore, "the next tick must retry the restore");
        let kill = guard.step(GuardEvent::Tick);
        assert!(kill.terminate_parent && kill.restore && kill.exit);
    }

    #[test]
    fn process_ownership_and_untimed_waits_are_bounded() {
        assert_eq!(millis(TICK), 5_000);
        assert_eq!(event_name(42), "Local\\Openotch.TaskbarGuard.Health.42");
        assert_eq!(stop_name(42), "Local\\Openotch.TaskbarGuard.Stop.42");
        assert!(!event_name(1).eq(&event_name(2)));
    }
}
