//! Stage C native-taskbar takeover: a durable backup, a verified ghost, and a
//! verified restore.
//!
//! Enabling reads the primary taskbar's auto-hide state first, writes `0` or
//! `1` to `%LOCALAPPDATA%\Openotch\taskbar-original` atomically, then enables
//! auto-hide and makes `Shell_TrayWnd` plus every `Shell_SecondaryTrayWnd`
//! layered and transparent with alpha 0. It verifies both facts before
//! reporting success; any failure rolls the visible changes back.
//!
//! Restoring reveals the tray windows first, clears the ghost styles, restores
//! the saved auto-hide value, verifies both, and only then deletes the backup.
//! A failed restore keeps the backup and can be retried; a normal process exit
//! runs the same path through [`ExitGuard`], and `openotch --restore-taskbar`
//! is the kill switch that does not need the GPU, settings or the single
//! instance lock.
//!
//! The takeover starts the detached [`super::guard`] watchdog before it hides
//! anything. The guard restores the native taskbar after three missed health
//! pulses and terminates only the process handle it opened after five, so a
//! crash, End Task or a hard abort cannot leave the taskbar hidden. A normal
//! exit, disable and unwinding panic still run the in-process verified restore;
//! `openotch --restore-taskbar` remains the manual path when the guard itself
//! cannot start.

#![allow(unsafe_code)]

use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::mem::size_of;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, Once};

use super::guard::{self, GuardHandle};
use std::time::Duration;

use windows_sys::Win32::Foundation::{COLORREF, HWND};
use windows_sys::Win32::UI::Shell::{
    ABM_GETSTATE, ABM_SETSTATE, ABS_ALWAYSONTOP, ABS_AUTOHIDE, APPBARDATA, SHAppBarMessage,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetLayeredWindowAttributes, GetWindowLongW, IsWindow, IsWindowVisible, LWA_ALPHA,
    SW_SHOWNOACTIVATE, SetLayeredWindowAttributes, SetWindowLongW, ShowWindow, WS_EX_LAYERED,
    WS_EX_TRANSPARENT,
};

use super::native;
use crate::paths;

/// The backup file name inside the app data directory.
pub const BACKUP_NAME: &str = "taskbar-original";
/// How many restore attempts one command makes before reporting failure.
const RESTORE_ATTEMPTS: u8 = 3;
/// Delay between restore attempts.
const RETRY_DELAY: Duration = Duration::from_millis(150);

/// Process-wide fact: this run hid the tray and a restore is still owed.
static ACTIVE: AtomicBool = AtomicBool::new(false);
/// The detached guard that owns the crash and hang path for this run.
static GUARD: Mutex<Option<GuardHandle>> = Mutex::new(None);

/// Why takeover could not complete.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TakeoverError {
    /// Explorer's primary or secondary tray window is missing.
    NoShell,
    /// The backup could not be read or written.
    Backup(String),
    /// The backup exists but does not contain `0` or `1`.
    CorruptBackup,
    /// The auto-hide state could not be written.
    AutoHideSet,
    /// A tray window refused the ghost style or alpha.
    Ghost(String),
    /// The requested change could not be verified.
    Verify(String),
    /// The restore did not verify after every attempt.
    Restore(String),
    /// The detached watchdog could not start, so hiding is refused.
    Watchdog(String),
    /// The bounded worker did not answer in time.
    Timeout,
}

impl fmt::Display for TakeoverError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoShell => formatter.write_str("the Windows shell taskbar is not running"),
            Self::Backup(reason) => write!(formatter, "taskbar backup failed: {reason}"),
            Self::CorruptBackup => {
                formatter.write_str("the taskbar backup is corrupt; refusing to guess")
            }
            Self::AutoHideSet => {
                formatter.write_str("the taskbar auto-hide state could not be set")
            }
            Self::Ghost(reason) => write!(formatter, "the taskbar could not be hidden: {reason}"),
            Self::Verify(reason) => {
                write!(formatter, "the taskbar change did not verify: {reason}")
            }
            Self::Restore(reason) => {
                write!(formatter, "the taskbar could not be restored: {reason}")
            }
            Self::Watchdog(reason) => write!(formatter, "the takeover watchdog failed: {reason}"),
            Self::Timeout => formatter.write_str("the taskbar worker did not answer in time"),
        }
    }
}

impl std::error::Error for TakeoverError {}

impl From<io::Error> for TakeoverError {
    fn from(error: io::Error) -> Self {
        Self::Backup(error.to_string())
    }
}

/// Hide the native taskbar, or report why the attempt was rolled back.
///
/// # Errors
///
/// Returns a typed error when the shell is absent, the backup cannot be
/// written, auto-hide cannot be set, a tray window refuses the ghost style, or
/// the post-change verification fails. A partial change is rolled back first.
pub fn enable() -> Result<(), TakeoverError> {
    let windows = native::tray_windows();
    if windows.is_empty() {
        return Err(TakeoverError::NoShell);
    }
    let existing = read_backup()?;
    let created_backup = existing.is_none();
    let saved = match existing {
        Some(value) => value,
        None => {
            let state = appbar_state();
            let saved = state & ABS_AUTOHIDE != 0;
            write_backup(saved)?;
            saved
        }
    };

    // The guard must exist before the native taskbar can disappear. If it
    // cannot start, nothing is hidden and a newly created backup is removed.
    if let Err(error) = start_guard() {
        if created_backup {
            let _ = remove_backup();
        }
        return Err(error);
    }

    ACTIVE.store(true, Ordering::SeqCst);
    if let Err(error) = apply_hidden(&windows) {
        // Never leave the taskbar hidden after a failed enable. If the rollback
        // itself fails, keep the backup and the active flag so exit retries.
        if rollback(&windows, saved) {
            if created_backup {
                let _ = remove_backup();
            }
            ACTIVE.store(false, Ordering::SeqCst);
            stop_guard();
        }
        return Err(error);
    }
    if let Err(error) = verify_hidden(&windows) {
        if rollback(&windows, saved) {
            if created_backup {
                let _ = remove_backup();
            }
            ACTIVE.store(false, Ordering::SeqCst);
            stop_guard();
        }
        return Err(error);
    }
    Ok(())
}

/// Restore the native taskbar, retrying the whole sequence a few times.
///
/// Safe to call when takeover was never enabled: it still reveals the tray
/// windows and clears ghost styles, but leaves a missing backup's auto-hide
/// value alone.
///
/// # Errors
///
/// Returns a typed error when the shell is absent, the backup is corrupt, or
/// the visibility and auto-hide verification never succeeds.
pub fn restore() -> Result<(), TakeoverError> {
    let windows = native::tray_windows();
    if windows.is_empty() {
        return Err(TakeoverError::NoShell);
    }
    // A corrupt or unreadable backup must not stop the reveal: the visible
    // style is restored first, the backup is kept for a later manual repair,
    // and the error is reported.
    let saved = match read_backup() {
        Ok(saved) => saved,
        Err(error) => {
            for &window in &windows {
                let _ = restore_window(window);
            }
            return Err(error);
        }
    };
    let mut last = TakeoverError::Verify(String::from("no restorable tray window"));
    for attempt in 0..RESTORE_ATTEMPTS {
        match restore_inner(saved, &windows) {
            Ok(()) => {
                if saved.is_some() {
                    remove_backup()?;
                }
                ACTIVE.store(false, Ordering::SeqCst);
                // The verified restore is the parent's normal hand-off; the
                // guard must not run a second restore after this process exits.
                stop_guard();
                return Ok(());
            }
            Err(error) => {
                eprintln!(
                    "openotch: taskbar restore attempt {}/{} failed: {error}",
                    attempt + 1,
                    RESTORE_ATTEMPTS
                );
                last = error;
            }
        }
        if attempt + 1 < RESTORE_ATTEMPTS {
            std::thread::sleep(RETRY_DELAY);
        }
    }
    Err(TakeoverError::Restore(last.to_string()))
}

/// Restore only when this process currently owes one.
///
/// # Errors
///
/// Returns the same errors as [`restore`] when a restore is owed.
pub fn restore_if_active() -> Result<(), TakeoverError> {
    if ACTIVE.load(Ordering::SeqCst) {
        restore()
    } else {
        Ok(())
    }
}

/// Whether this process currently holds the native taskbar hidden.
#[must_use]
pub fn active() -> bool {
    ACTIVE.load(Ordering::SeqCst)
}

/// Re-apply the transparent ghost to the shell's current tray windows.
///
/// The takeover sets its ghost once at [`enable`]. Work-area and app-bar
/// changes (a live theme or dock-size switch releases and re-adds the bottom
/// reservation) let the shell re-apply its own window styles, which brings the
/// native taskbar back under the Openotch bar. Calling this from the
/// reservation worker after the work area settles restores the verified ghost
/// without touching the backup, the guard or the user's auto-hide choice.
///
/// # Errors
///
/// Returns [`TakeoverError::NoShell`] when no tray window exists, or the ghost
/// or verification error from the failed window. Nothing is hidden when
/// takeover is not active.
pub fn reassert() -> Result<(), TakeoverError> {
    if !ACTIVE.load(Ordering::SeqCst) {
        return Ok(());
    }
    let windows = native::tray_windows();
    if windows.is_empty() {
        return Err(TakeoverError::NoShell);
    }
    for &window in &windows {
        ghost(window)?;
    }
    verify_hidden(&windows)
}

/// Whether a durable restore backup exists.
#[must_use]
pub fn has_backup() -> bool {
    backup_path().is_file()
}

/// What a launch does with the native taskbar before the event loop starts.
///
/// A persisted, acknowledged replacement is permission to replace on later
/// launches; the user already confirmed it. `deliberate` is the development
/// override that forces the same path without a saved choice. A backup from an
/// earlier run is always revealed first, so a crash cannot leave the native bar
/// hidden across launches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LaunchPlan {
    /// Reveal a stale backup before deciding anything else.
    pub restore_stale: bool,
    /// Hide the native taskbar on this launch.
    pub take_over: bool,
}

/// Plan a launch without touching Win32.
///
/// `takeover_selected` already includes the user's acknowledgement, so a saved
/// replacement takes effect on the next launch instead of needing a flag every
/// time. `deliberate` keeps `--takeover` as a development override.
#[must_use]
pub const fn plan_launch(
    takeover_selected: bool,
    deliberate: bool,
    has_backup: bool,
) -> LaunchPlan {
    LaunchPlan {
        restore_stale: has_backup,
        take_over: takeover_selected || deliberate,
    }
}

/// Session permission to hide the native taskbar.
///
/// The gate starts closed on a normal launch. Only an explicit in-session
/// enable (or the deliberate flag) opens it, and a disable closes it again
/// immediately so a failed restore cannot be followed by another hide.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TakeoverGate {
    granted: bool,
}

impl TakeoverGate {
    /// Whether a takeover may run now.
    #[must_use]
    pub const fn granted(self) -> bool {
        self.granted
    }

    /// The user enabled the bar in this run.
    pub fn enable(&mut self) {
        self.granted = true;
    }

    /// The user disabled the bar; no later hide may run in this run.
    pub fn disable(&mut self) {
        self.granted = false;
    }
}

/// Restores an owed taskbar when the value is dropped.
///
/// `main` installs one before the event loop, so a normal return or an
/// unwinding panic always attempts the verified restore. A hard abort bypasses
/// destructors; that case is documented on this module.
pub struct ExitGuard;

impl ExitGuard {
    /// Create the guard.
    #[must_use]
    pub const fn install() -> Self {
        Self
    }
}

impl Drop for ExitGuard {
    fn drop(&mut self) {
        if active()
            && let Err(error) = restore()
        {
            eprintln!(
                "openotch: could not restore the native taskbar on exit: {error}. Run `openotch --restore-taskbar`."
            );
        }
    }
}

/// Attempt a verified restore before an unwinding panic continues.
///
/// Installed once by `main`. The previous hook still runs.
pub fn install_panic_restore() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if active()
                && let Err(error) = restore()
            {
                eprintln!(
                    "openotch: could not restore the native taskbar after a panic: {error}. Run `openotch --restore-taskbar`."
                );
            }
            previous(info);
        }));
    });
}

/// Start the detached guard once for this process, before anything is hidden.
fn start_guard() -> Result<(), TakeoverError> {
    let mut slot = GUARD
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if slot.is_some() {
        return Ok(());
    }
    let handle = guard::spawn(std::process::id())
        .map_err(|error| TakeoverError::Watchdog(error.to_string()))?;
    *slot = Some(handle);
    Ok(())
}

/// Ask the guard to exit without restoring, after a verified restore.
fn stop_guard() {
    let mut slot = GUARD
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let _ = slot.take();
}

/// Apply auto-hide and the ghost styles, without verification.
fn apply_hidden(windows: &[HWND]) -> Result<(), TakeoverError> {
    set_auto_hide(true)?;
    for &window in windows {
        ghost(window)?;
    }
    Ok(())
}

/// Verify every tray window is layered, transparent and fully alpha 0.
fn verify_hidden(windows: &[HWND]) -> Result<(), TakeoverError> {
    if windows.iter().all(|&window| ghosted(window)) {
        Ok(())
    } else {
        Err(TakeoverError::Verify(String::from(
            "a tray window is not a transparent ghost",
        )))
    }
}

/// Roll back visibility and auto-hide, reporting whether it verified.
fn rollback(windows: &[HWND], saved_auto_hide: bool) -> bool {
    restore_inner(Some(saved_auto_hide), windows).is_ok()
}

/// Reveal, clear the ghost style and restore the saved auto-hide value.
fn restore_inner(saved_auto_hide: Option<bool>, windows: &[HWND]) -> Result<(), TakeoverError> {
    for &window in windows {
        restore_window(window)?;
    }
    if let Some(saved) = saved_auto_hide {
        set_auto_hide(saved)?;
        let state = appbar_state();
        if (state & ABS_AUTOHIDE != 0) != saved {
            return Err(TakeoverError::Verify(String::from(
                "the saved auto-hide value did not return",
            )));
        }
    }
    Ok(())
}

/// Make one tray window a fully transparent, click-through ghost.
fn ghost(window: HWND) -> Result<(), TakeoverError> {
    // SAFETY: `window` is a live handle from the tray enumeration.
    let current = unsafe { GetWindowLongW(window, GWL_EXSTYLE) } as u32;
    let next = ghost_style(current);
    // SAFETY: `window` is live; `GWL_EXSTYLE` reads and writes the same value.
    unsafe {
        SetWindowLongW(window, GWL_EXSTYLE, next as i32);
    }
    // SAFETY: the window is now layered, and alpha 0 hides it while preserving
    // its hit-testing off because `WS_EX_TRANSPARENT` is also set.
    let applied = unsafe { SetLayeredWindowAttributes(window, 0, 0, LWA_ALPHA) } != 0;
    if applied {
        Ok(())
    } else {
        Err(TakeoverError::Ghost(format!(
            "SetLayeredWindowAttributes failed for {window:?}"
        )))
    }
}

/// Whether one tray window still has the exact ghost style and alpha 0.
fn ghosted(window: HWND) -> bool {
    // SAFETY: `window` is a handle from the enumeration; both reads are safe.
    if unsafe { IsWindow(window) } == 0 {
        return false;
    }
    // SAFETY: a live window's extended style is a plain read.
    let style = unsafe { GetWindowLongW(window, GWL_EXSTYLE) } as u32;
    if style & (WS_EX_LAYERED | WS_EX_TRANSPARENT) != WS_EX_LAYERED | WS_EX_TRANSPARENT {
        return false;
    }
    let mut key: COLORREF = 0;
    let mut alpha = 0u8;
    let mut flags = 0u32;
    // SAFETY: all three pointers reference initialized writable values.
    let read = unsafe { GetLayeredWindowAttributes(window, &mut key, &mut alpha, &mut flags) } != 0;
    read && flags & LWA_ALPHA != 0 && alpha == 0
}

/// Reveal one tray window and remove only the takeover's two style bits.
fn restore_window(window: HWND) -> Result<(), TakeoverError> {
    // SAFETY: `window` is a handle from the enumeration.
    unsafe {
        ShowWindow(window, SW_SHOWNOACTIVATE);
    }
    // Restore the alpha before dropping LAYERED so the reveal has no black
    // frame while the style change settles.
    // SAFETY: `window` is live; the attributes call is a no-op when it is not
    // layered and is immediately followed by clearing the bit.
    unsafe {
        SetLayeredWindowAttributes(window, 0, 255, LWA_ALPHA);
    }
    // SAFETY: `window` is live; clearing the two bits is the inverse of ghost.
    let current = unsafe { GetWindowLongW(window, GWL_EXSTYLE) } as u32;
    // SAFETY: same window and style index as the read above.
    unsafe {
        SetWindowLongW(window, GWL_EXSTYLE, clear_ghost_style(current) as i32);
    }
    // SAFETY: `window` is a live handle and the two reads are plain queries.
    let visible = unsafe { IsWindow(window) } != 0 && unsafe { IsWindowVisible(window) } != 0;
    // SAFETY: a live window's extended style is a plain read.
    let style = unsafe { GetWindowLongW(window, GWL_EXSTYLE) } as u32;
    let cleared = style & (WS_EX_LAYERED | WS_EX_TRANSPARENT) == 0;
    if visible && cleared {
        Ok(())
    } else {
        Err(TakeoverError::Restore(format!(
            "tray window {window:?} did not become visible and un-layered"
        )))
    }
}

/// Add the two takeover style bits.
#[must_use]
const fn ghost_style(style: u32) -> u32 {
    style | WS_EX_LAYERED | WS_EX_TRANSPARENT
}

/// Remove only the two takeover style bits, keeping every other bit.
#[must_use]
const fn clear_ghost_style(style: u32) -> u32 {
    style & !(WS_EX_LAYERED | WS_EX_TRANSPARENT)
}

/// Read the shell's auto-hide/always-on-top flags.
///
/// `ABM_GETSTATE` returns the flags as its value, and `0` is a real state
/// (neither auto-hide nor always-on-top) on current Windows builds, not a
/// failure. The tray enumeration is the shell-presence check instead.
fn appbar_state() -> u32 {
    let mut data = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        ..APPBARDATA::default()
    };
    // SAFETY: `data` is initialized with its own size; `ABM_GETSTATE` only fills
    // the returned flags.
    (unsafe { SHAppBarMessage(ABM_GETSTATE, &mut data) }) as u32
}

/// Set auto-hide on, or restore it to always-on-top when it was off.
fn set_auto_hide(enabled: bool) -> Result<(), TakeoverError> {
    let mut data = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        lParam: if enabled {
            ABS_AUTOHIDE as isize
        } else {
            ABS_ALWAYSONTOP as isize
        },
        ..APPBARDATA::default()
    };
    // SAFETY: `data` carries its size and the requested state flag.
    let changed = unsafe { SHAppBarMessage(ABM_SETSTATE, &mut data) } != 0;
    if changed {
        Ok(())
    } else {
        Err(TakeoverError::AutoHideSet)
    }
}

/// The taskbar-original path.
fn backup_path() -> PathBuf {
    paths::data_dir().join(BACKUP_NAME)
}

/// Read the saved auto-hide value, or `None` when no takeover backup exists.
fn read_backup() -> Result<Option<bool>, TakeoverError> {
    match fs::read_to_string(backup_path()) {
        Ok(text) => parse_backup(&text).map(Some),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(TakeoverError::Backup(error.to_string())),
    }
}

/// Parse `0`/`1`, ignoring trailing whitespace.
fn parse_backup(text: &str) -> Result<bool, TakeoverError> {
    match text.trim() {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err(TakeoverError::CorruptBackup),
    }
}

/// Write the original auto-hide value atomically, never replacing an earlier
/// backup.
fn write_backup(auto_hide: bool) -> Result<(), TakeoverError> {
    let target = backup_path();
    if target.is_file() {
        // An earlier takeover owns the real original; never overwrite it with
        // our own auto-hide value.
        return Ok(());
    }
    let dir = paths::data_dir();
    fs::create_dir_all(&dir)?;
    let temp = dir.join(format!("{BACKUP_NAME}.tmp"));
    let mut file = fs::File::create(&temp)?;
    file.write_all(if auto_hide { b"1" } else { b"0" })?;
    file.sync_all()?;
    drop(file);
    fs::rename(&temp, &target)?;
    Ok(())
}

/// Delete the backup after a verified restore.
fn remove_backup() -> Result<(), TakeoverError> {
    match fs::remove_file(backup_path()) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(TakeoverError::Backup(error.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_text_round_trips_and_rejects_guesses() {
        assert_eq!(parse_backup("0"), Ok(false));
        assert_eq!(parse_backup("1\n"), Ok(true));
        assert_eq!(parse_backup(" 0 "), Ok(false));
        assert_eq!(parse_backup("true"), Err(TakeoverError::CorruptBackup));
        assert_eq!(parse_backup(""), Err(TakeoverError::CorruptBackup));
    }

    #[test]
    fn ghost_style_adds_and_clears_only_the_two_takeover_bits() {
        let original = 0x0004_0000u32;
        let ghost = ghost_style(original);
        assert_eq!(ghost & WS_EX_LAYERED, WS_EX_LAYERED);
        assert_eq!(ghost & WS_EX_TRANSPARENT, WS_EX_TRANSPARENT);
        assert_eq!(clear_ghost_style(ghost), original);
        assert_eq!(clear_ghost_style(original), original);
    }

    #[test]
    fn fresh_launch_with_the_bar_off_takes_no_action() {
        let plan = plan_launch(false, false, false);
        assert!(!plan.restore_stale, "nothing stale to restore");
        assert!(!plan.take_over, "a normal launch must never hide the bar");
    }

    #[test]
    fn stale_backup_with_the_bar_off_restores_without_taking_over() {
        let plan = plan_launch(false, false, true);
        assert!(plan.restore_stale, "the stale backup is revealed");
        assert!(!plan.take_over, "restoring is not a takeover");
    }

    #[test]
    fn persisted_replacement_with_acknowledgement_takes_over_without_a_flag() {
        let plan = plan_launch(true, false, false);
        assert!(
            plan.take_over,
            "a saved, acknowledged replacement applies on the next launch"
        );
    }

    #[test]
    fn deliberate_flag_with_the_takeover_mode_takes_over() {
        let plan = plan_launch(true, true, false);
        assert!(plan.take_over, "the explicit flag may take over");
    }

    #[test]
    fn an_off_choice_stays_off_without_the_deliberate_override() {
        let plan = plan_launch(false, false, false);
        assert!(!plan.take_over, "off leaves the native taskbar visible");
    }

    #[test]
    fn enable_opens_the_gate_and_disable_closes_it() {
        let mut gate = TakeoverGate::default();
        assert!(!gate.granted(), "a normal launch starts closed");
        gate.enable();
        assert!(gate.granted(), "an explicit enable may take over");
        gate.disable();
        assert!(
            !gate.granted(),
            "a disable revokes permission, so a later show cannot hide"
        );
    }
}
