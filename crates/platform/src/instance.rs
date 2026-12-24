//! Single-instance guard backed by a named Win32 mutex.
//!
//! [`acquire`] creates or opens a named mutex in the per-session `Local\`
//! namespace. The first caller gets an [`InstanceGuard`] that owns the handle;
//! a second caller sees `ERROR_ALREADY_EXISTS` and gets
//! [`InstanceError::AlreadyRunning`] instead. Closing the guard's handle drops
//! the last reference to the mutex, so the name is free again for the next run.
//!
//! The guard is live-only. Headless snapshot and scripted runs must not call
//! [`acquire`], because a second headless render would otherwise report
//! `AlreadyRunning`.
#![allow(unsafe_code)]

use std::fmt;

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, GetLastError, HANDLE,
};
use windows_sys::Win32::System::Threading::CreateMutexW;

/// Why the process could not become the single instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstanceError {
    /// Another process in this session already owns the named mutex.
    AlreadyRunning,
    /// The mutex could not be created; the payload is the Win32 error code.
    Failed(u32),
}

impl fmt::Display for InstanceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyRunning => f.write_str("another Openotch instance is already running"),
            Self::Failed(code) => write!(f, "could not create the single-instance mutex: {code}"),
        }
    }
}

impl std::error::Error for InstanceError {}

/// What a live launch does with the single-instance mutex result.
#[derive(Debug)]
pub enum AcquireDecision {
    /// This process owns the mutex; run with the guard held.
    Run(InstanceGuard),
    /// Another instance owns the app, or another integrity level denies this
    /// launch access to its mutex; exit before creating any UI or worker.
    Exit,
    /// The mutex failed for an unexpected reason; log and run degraded.
    ContinueDegraded(InstanceError),
}

/// Decide the live launch policy for one [`acquire`] result.
///
/// [`InstanceError::AlreadyRunning`] and [`InstanceError::Failed`] with
/// [`ERROR_ACCESS_DENIED`] both mean a live instance likely owns the app: a
/// second launch from another integrity level cannot open an elevated
/// instance's mutex. Both exit before windows or workers are created. Any
/// other failure returns the error for logging and a degraded run without a
/// guard.
#[must_use]
pub fn acquire_decision(result: Result<InstanceGuard, InstanceError>) -> AcquireDecision {
    match result {
        Ok(guard) => AcquireDecision::Run(guard),
        Err(InstanceError::AlreadyRunning) => AcquireDecision::Exit,
        Err(InstanceError::Failed(ERROR_ACCESS_DENIED)) => AcquireDecision::Exit,
        Err(error) => AcquireDecision::ContinueDegraded(error),
    }
}

/// Owns the named mutex handle for as long as it is alive.
///
/// Dropping the guard closes the handle. When it was the last handle to the
/// mutex, Windows destroys the object and releases the name.
#[must_use = "the mutex is released as soon as the guard is dropped"]
#[derive(Debug)]
pub struct InstanceGuard {
    handle: HANDLE,
}

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        // SAFETY: `handle` came from `CreateMutexW` and has not been closed; this
        // is the only owner, so it is closed exactly once here.
        let _ = unsafe { CloseHandle(self.handle) };
    }
}

/// Acquire the named single-instance mutex.
///
/// `name` is a full mutex name such as `Local\Openotch.SingleInstance`; it is
/// encoded as NUL-terminated UTF-16 for the call.
///
/// # Errors
///
/// Returns [`InstanceError::AlreadyRunning`] when the mutex already exists in
/// this session, or [`InstanceError::Failed`] when Windows refuses to create it.
pub fn acquire(name: &str) -> Result<InstanceGuard, InstanceError> {
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();

    // SAFETY: null attributes request default security, a zero initial-owner
    // flag leaves the mutex unowned, and `wide` is a live NUL-terminated string.
    let handle: HANDLE = unsafe { CreateMutexW(std::ptr::null(), 0, wide.as_ptr()) };
    if handle.is_null() {
        // SAFETY: no arguments; reads the thread's last-error value, set by the
        // `CreateMutexW` call immediately above.
        let code = unsafe { GetLastError() };
        return Err(InstanceError::Failed(code));
    }

    // SAFETY: no arguments; this reads the error set by `CreateMutexW` before
    // any other Windows call, which is what distinguishes a new mutex from an
    // existing one.
    let last = unsafe { GetLastError() };
    if last == ERROR_ALREADY_EXISTS {
        // SAFETY: `handle` is a valid kernel handle; this process did not create
        // the underlying mutex, so it closes only its own reference.
        let _ = unsafe { CloseHandle(handle) };
        return Err(InstanceError::AlreadyRunning);
    }

    Ok(InstanceGuard { handle })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    /// A fresh per-process, per-test mutex name so parallel tests never collide
    /// with each other or with a running Openotch.
    fn unique_name(label: &str) -> String {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        format!(
            "Local\\Openotch.InstanceTest.{}.{label}.{n}",
            std::process::id()
        )
    }

    #[test]
    fn second_acquire_reports_already_running_and_drop_releases() {
        let name = unique_name("guard");
        let first = acquire(&name).expect("the first acquire must win");
        assert_eq!(
            acquire(&name).expect_err("the second acquire must lose"),
            InstanceError::AlreadyRunning
        );

        drop(first);
        assert!(
            acquire(&name).is_ok(),
            "the name is free once the guard drops"
        );
    }

    #[test]
    fn already_running_display_names_the_conflict() {
        assert!(
            InstanceError::AlreadyRunning
                .to_string()
                .contains("already running")
        );
        assert!(InstanceError::Failed(5).to_string().contains('5'));
    }

    #[test]
    fn access_denied_and_already_running_exit_while_other_failures_degrade() {
        assert_eq!(ERROR_ACCESS_DENIED, 5);
        assert!(matches!(
            acquire_decision(Err(InstanceError::AlreadyRunning)),
            AcquireDecision::Exit
        ));
        assert!(matches!(
            acquire_decision(Err(InstanceError::Failed(ERROR_ACCESS_DENIED))),
            AcquireDecision::Exit
        ));
        let other = ERROR_ACCESS_DENIED + 1;
        assert!(matches!(
            acquire_decision(Err(InstanceError::Failed(other))),
            AcquireDecision::ContinueDegraded(InstanceError::Failed(code)) if code == other
        ));

        let name = unique_name("decision");
        match acquire_decision(acquire(&name)) {
            AcquireDecision::Run(guard) => drop(guard),
            other => panic!("expected Run, got {other:?}"),
        }
    }
}
