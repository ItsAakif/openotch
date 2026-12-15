//! Power actions for the Start and quick-settings menus.
//!
//! One worker thread blocks on the action channel and performs one requested
//! system action per command. It never performs an action on start and keeps
//! every Win32 call off the UI thread. Each action answers with one
//! [`PowerResult`] carrying the action and an honest failure reason when
//! Windows refuses, so the shell can show a notice instead of claiming success.
//! Sleep, restart and shut down enable `SeShutdownPrivilege` before calling
//! `SetSuspendState` or `ExitWindowsEx`. The worker never polls on its own and
//! exits when the action channel closes.
#![allow(unsafe_code)]

use std::fmt;
use std::sync::mpsc::{self, Receiver, Sender};

use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, GetLastError, HANDLE, LUID};
use windows::Win32::Security::{
    AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED,
    SE_SHUTDOWN_NAME, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows::Win32::System::Power::SetSuspendState;
use windows::Win32::System::Shutdown::{
    EWX_FORCEIFHUNG, EWX_REBOOT, EWX_SHUTDOWN, EXIT_WINDOWS_FLAGS, ExitWindowsEx, LockWorkStation,
    SHTDN_REASON_FLAG_PLANNED, SHTDN_REASON_MAJOR_APPLICATION,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::PCWSTR;

/// A system power action the bar can request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerAction {
    /// Lock the current session.
    Lock,
    /// Put the machine to sleep without forcing applications closed.
    Sleep,
    /// Restart Windows.
    Restart,
    /// Shut Windows down.
    Shutdown,
}

impl PowerAction {
    /// The short user-facing label for this action.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Lock => "Lock",
            Self::Sleep => "Sleep",
            Self::Restart => "Restart",
            Self::Shutdown => "Shut down",
        }
    }

    /// The one-line description used by the power menu and notices.
    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            Self::Lock => "Lock this PC",
            Self::Sleep => "Put this PC to sleep",
            Self::Restart => "Restart this PC",
            Self::Shutdown => "Shut down this PC",
        }
    }

    /// The honest notice shown when Windows refuses this action.
    #[must_use]
    pub fn failure_notice(self, reason: &str) -> String {
        let verb = match self {
            Self::Lock => "lock this PC",
            Self::Sleep => "put this PC to sleep",
            Self::Restart => "restart this PC",
            Self::Shutdown => "shut down this PC",
        };
        format!("Could not {verb}: {reason}")
    }
}

/// What the worker learned from one requested action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PowerResult {
    /// The action the worker attempted.
    pub action: PowerAction,
    /// `Ok(())` when Windows accepted the action, otherwise the honest reason.
    pub result: Result<(), String>,
}

impl PowerResult {
    /// The failure notice for the shell, or `None` when the action was accepted.
    #[must_use]
    pub fn failure_notice(&self) -> Option<String> {
        self.result
            .as_ref()
            .err()
            .map(|reason| self.action.failure_notice(reason))
    }
}

/// Why the power worker could not start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PowerError {
    /// The worker thread could not be spawned.
    Spawn,
}

impl fmt::Display for PowerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn => f.write_str("power worker thread could not start"),
        }
    }
}

impl std::error::Error for PowerError {}

/// Starts the power-action worker.
#[derive(Clone, Copy, Debug, Default)]
pub struct PowerService;

impl PowerService {
    /// Start the worker thread and return its action and result channels.
    ///
    /// The worker performs no action until the first command arrives and never
    /// runs an action on start. Each queued action receives exactly one
    /// [`PowerResult`]. The worker stops when the action sender is dropped.
    ///
    /// # Errors
    ///
    /// Returns [`PowerError::Spawn`] when the worker thread cannot be created.
    pub fn start() -> Result<(Sender<PowerAction>, Receiver<PowerResult>), PowerError> {
        let (action_tx, action_rx) = mpsc::channel();
        let (result_tx, result_rx) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name(String::from("openotch-power"))
            .spawn(move || run(action_rx, result_tx));
        if spawned.is_err() {
            return Err(PowerError::Spawn);
        }
        // The join handle is dropped on purpose: the worker blocks on the
        // action channel for the process lifetime and is stopped by dropping
        // the sender.
        Ok((action_tx, result_rx))
    }
}

/// Read actions until the channel closes, answering each with one result.
fn run(actions: Receiver<PowerAction>, results: Sender<PowerResult>) {
    while let Ok(action) = actions.recv() {
        let result = execute(action);
        if results.send(PowerResult { action, result }).is_err() {
            break;
        }
    }
}

/// Perform one requested action on the worker thread.
fn execute(action: PowerAction) -> Result<(), String> {
    match action {
        PowerAction::Lock => lock_workstation(),
        PowerAction::Sleep => suspend(),
        PowerAction::Restart | PowerAction::Shutdown => exit_windows(action),
    }
}

/// The `ExitWindowsEx` flags for a restart or shut down action.
///
/// Lock and sleep have no exit flag and return `None`. Keeping this mapping
/// separate lets tests check the flags without invoking a real action.
fn exit_windows_flags(action: PowerAction) -> Option<EXIT_WINDOWS_FLAGS> {
    match action {
        PowerAction::Restart => Some(EWX_REBOOT | EWX_FORCEIFHUNG),
        PowerAction::Shutdown => Some(EWX_SHUTDOWN | EWX_FORCEIFHUNG),
        PowerAction::Lock | PowerAction::Sleep => None,
    }
}

/// Lock the current interactive session.
fn lock_workstation() -> Result<(), String> {
    // SAFETY: `LockWorkStation` takes no pointers and locks only the caller's
    // interactive session.
    unsafe { LockWorkStation() }
        .map_err(|error| format!("Windows could not lock the session: {error}"))
}

/// Suspend the machine with `SetSuspendState(false, false, false)`.
fn suspend() -> Result<(), String> {
    // `SetSuspendState` requires `SeShutdownPrivilege` to be enabled on the
    // calling process token, like `ExitWindowsEx`.
    enable_shutdown_privilege()?;
    // SAFETY: `SetSuspendState` takes three booleans and no pointers or
    // handles.
    if unsafe { SetSuspendState(false, false, false) } {
        return Ok(());
    }
    // SAFETY: `GetLastError` reads this thread's last-error value set by the
    // failing call above.
    let code = unsafe { GetLastError() };
    Err(format!(
        "Windows could not suspend this PC: {}",
        windows::core::HRESULT::from_win32(code.0).message()
    ))
}

/// Enable `SeShutdownPrivilege` and ask Windows to restart or shut down.
fn exit_windows(action: PowerAction) -> Result<(), String> {
    let Some(flags) = exit_windows_flags(action) else {
        return Err(String::from("this action has no shutdown flag"));
    };
    enable_shutdown_privilege()?;
    let reason = SHTDN_REASON_MAJOR_APPLICATION | SHTDN_REASON_FLAG_PLANNED;
    // SAFETY: `ExitWindowsEx` takes only flags and a reason; the process token
    // already holds the enabled shutdown privilege for this call.
    unsafe { ExitWindowsEx(flags, reason) }.map_err(|error| {
        format!(
            "Windows refused the {} request: {error}",
            action.label().to_ascii_lowercase()
        )
    })
}

/// Enable `SeShutdownPrivilege` on the current process token.
fn enable_shutdown_privilege() -> Result<(), String> {
    let mut raw = HANDLE::default();
    // SAFETY: `raw` is a valid out-parameter for the token handle, and the
    // current process pseudo-handle needs no cleanup. The function writes the
    // opened token only on success.
    unsafe {
        OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut raw,
        )
        .map_err(|error| format!("could not open the process token: {error}"))?;
    }
    let token = TokenHandle(raw);
    let mut luid = LUID::default();
    // SAFETY: `SE_SHUTDOWN_NAME` is a static NUL-terminated wide string and
    // `luid` is a valid out pointer.
    unsafe {
        LookupPrivilegeValueW(PCWSTR::null(), SE_SHUTDOWN_NAME, &mut luid)
            .map_err(|error| format!("could not look up the shutdown privilege: {error}"))?;
    }
    let privileges = TOKEN_PRIVILEGES {
        PrivilegeCount: 1,
        Privileges: [LUID_AND_ATTRIBUTES {
            Luid: luid,
            Attributes: SE_PRIVILEGE_ENABLED,
        }],
    };
    let buffer_length = u32::try_from(std::mem::size_of::<TOKEN_PRIVILEGES>())
        .map_err(|_| String::from("the privilege buffer is too large"))?;
    // SAFETY: `token` is a live token handle with `TOKEN_ADJUST_PRIVILEGES`,
    // and `privileges` stays alive for the call while describing one enabled
    // LUID.
    unsafe {
        AdjustTokenPrivileges(
            token.0,
            false,
            Some(std::ptr::from_ref(&privileges)),
            buffer_length,
            None,
            None,
        )
        .map_err(|error| format!("could not enable the shutdown privilege: {error}"))?;
    }
    // AdjustTokenPrivileges returns success even when the privilege was not
    // assigned, so the documented sample checks GetLastError as well.
    // SAFETY: `GetLastError` reads this thread's last-error value set by the
    // call above.
    let last = unsafe { GetLastError() };
    if last != ERROR_SUCCESS {
        return Err(format!(
            "Windows did not assign the shutdown privilege (error {})",
            last.0
        ));
    }
    Ok(())
}

/// Owns an opened process token handle and closes it on drop.
struct TokenHandle(HANDLE);

impl Drop for TokenHandle {
    fn drop(&mut self) {
        // SAFETY: `self.0` came from a successful `OpenProcessToken` and is
        // closed exactly once here. A failed close has no recovery.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_action_has_a_distinct_label_and_description() {
        let actions = [
            PowerAction::Lock,
            PowerAction::Sleep,
            PowerAction::Restart,
            PowerAction::Shutdown,
        ];
        let mut labels = Vec::new();
        let mut descriptions = Vec::new();
        for action in actions {
            assert!(!action.label().is_empty());
            assert!(!action.description().is_empty());
            assert!(!labels.contains(&action.label()), "duplicate label");
            assert!(
                !descriptions.contains(&action.description()),
                "duplicate description"
            );
            labels.push(action.label());
            descriptions.push(action.description());
        }
        assert_eq!(PowerAction::Shutdown.label(), "Shut down");
        assert_eq!(PowerAction::Shutdown.description(), "Shut down this PC");
    }

    #[test]
    fn exit_flags_map_only_restart_and_shutdown() {
        assert_eq!(exit_windows_flags(PowerAction::Lock), None);
        assert_eq!(exit_windows_flags(PowerAction::Sleep), None);
        let restart = exit_windows_flags(PowerAction::Restart).expect("restart has flags");
        let shutdown = exit_windows_flags(PowerAction::Shutdown).expect("shutdown has flags");
        assert_eq!(restart, EWX_REBOOT | EWX_FORCEIFHUNG);
        assert_eq!(shutdown, EWX_SHUTDOWN | EWX_FORCEIFHUNG);
        assert_ne!(restart, shutdown);
    }

    #[test]
    fn failure_notices_name_the_action_and_reason() {
        assert_eq!(
            PowerAction::Lock.failure_notice("access denied"),
            "Could not lock this PC: access denied"
        );
        assert_eq!(
            PowerAction::Sleep.failure_notice("busy"),
            "Could not put this PC to sleep: busy"
        );
        assert_eq!(
            PowerAction::Restart.failure_notice("denied"),
            "Could not restart this PC: denied"
        );
        assert_eq!(
            PowerAction::Shutdown.failure_notice("denied"),
            "Could not shut down this PC: denied"
        );
        let failed = PowerResult {
            action: PowerAction::Restart,
            result: Err(String::from("denied")),
        };
        assert_eq!(
            failed.failure_notice().as_deref(),
            Some("Could not restart this PC: denied")
        );
        let accepted = PowerResult {
            action: PowerAction::Restart,
            result: Ok(()),
        };
        assert_eq!(accepted.failure_notice(), None);
    }

    #[test]
    fn spawn_error_names_the_thread() {
        assert!(PowerError::Spawn.to_string().contains("thread"));
    }
}
