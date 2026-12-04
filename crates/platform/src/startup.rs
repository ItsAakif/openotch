//! Launch-at-login through the current user's Run registry entry.
//!
//! Enabling writes a quoted [`std::env::current_exe`] path under
//! `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, value name `Openotch`.
//! Disabling deletes that value; a value that is already missing counts as
//! success. No `reg.exe` is spawned and nothing is written outside the current
//! user's hive.
//!
//! The calls block on the registry for a few milliseconds, so the settings
//! window runs them on a short worker thread rather than on the UI thread.
#![allow(unsafe_code)]

use std::fmt;

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegDeleteValueW, RegOpenKeyExW,
    RegSetValueExW,
};
use windows::core::HSTRING;

/// Run key path under `HKEY_CURRENT_USER`.
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Value name inside the Run key.
const VALUE_NAME: &str = "Openotch";

/// Why the launch-at-login entry could not be changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartupError {
    /// The current executable path could not be resolved.
    CurrentExe,
    /// The Run key could not be opened; the payload is the Win32 error code.
    OpenKey(u32),
    /// The Run value could not be written; the payload is the Win32 error code.
    SetValue(u32),
    /// The Run value could not be deleted; the payload is the Win32 error code.
    DeleteValue(u32),
}

impl fmt::Display for StartupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CurrentExe => f.write_str("the current executable path is unavailable"),
            Self::OpenKey(code) => write!(f, "could not open the Run registry key: {code}"),
            Self::SetValue(code) => write!(f, "could not write the Run registry value: {code}"),
            Self::DeleteValue(code) => {
                write!(f, "could not delete the Run registry value: {code}")
            }
        }
    }
}

impl std::error::Error for StartupError {}

/// Write or remove the current user's launch-at-login entry.
///
/// Enabling overwrites any previous value with the quoted path of the running
/// executable. Disabling removes the value; a missing value succeeds.
///
/// # Errors
///
/// Returns [`StartupError`] with the Win32 code when the registry could not be
/// opened or changed, or [`StartupError::CurrentExe`] when the executable path
/// is unavailable.
pub fn set_enabled(enabled: bool) -> Result<(), StartupError> {
    if enabled { enable() } else { disable() }
}

/// Write the quoted current-executable path into the Run key.
fn enable() -> Result<(), StartupError> {
    let exe = std::env::current_exe().map_err(|_| StartupError::CurrentExe)?;
    let quoted = format!("\"{}\"", exe.display());
    let data = wide_bytes(&quoted);
    let name = HSTRING::from(VALUE_NAME);

    let key = open_run_key()?;
    // SAFETY: `key` is a valid open key with `KEY_SET_VALUE`, `name` is a live
    // NUL-terminated string, and `data` holds the UTF-16 value plus its NUL.
    let result = unsafe { RegSetValueExW(key, &name, None, REG_SZ, Some(data.as_slice())) };
    // SAFETY: `key` was opened above and is closed exactly once here. A close
    // failure leaves the value written; the OS reclaims the handle at exit.
    let _ = unsafe { RegCloseKey(key) };
    check(result, StartupError::SetValue)
}

/// Delete the Run value, treating an already-missing value as success.
fn disable() -> Result<(), StartupError> {
    let key = match open_run_key() {
        Ok(key) => key,
        // No Run key means no value to delete; the desired state already holds.
        Err(StartupError::OpenKey(code)) if code == ERROR_FILE_NOT_FOUND.0 => return Ok(()),
        Err(error) => return Err(error),
    };
    let name = HSTRING::from(VALUE_NAME);
    // SAFETY: `key` is a valid open key with `KEY_SET_VALUE` and `name` is a live
    // NUL-terminated string.
    let result = unsafe { RegDeleteValueW(key, &name) };
    // SAFETY: `key` was opened above and is closed exactly once here. A close
    // failure leaves the value deleted; the OS reclaims the handle at exit.
    let _ = unsafe { RegCloseKey(key) };

    if result == ERROR_SUCCESS || result == ERROR_FILE_NOT_FOUND {
        Ok(())
    } else {
        Err(StartupError::DeleteValue(result.0))
    }
}

/// Open the current user's Run key with write access.
fn open_run_key() -> Result<HKEY, StartupError> {
    let subkey = HSTRING::from(RUN_KEY);
    let mut key = HKEY(std::ptr::null_mut());
    // SAFETY: `subkey` is a live NUL-terminated string, `key` is a writable
    // out-parameter, and `HKCU` is a predefined root that this process must not
    // close. `KEY_SET_VALUE` is the only access the writes need.
    let result =
        unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &subkey, None, KEY_SET_VALUE, &mut key) };
    check(result, StartupError::OpenKey)?;
    Ok(key)
}

/// Map a non-zero `WIN32_ERROR` to the caller's typed error.
fn check(result: WIN32_ERROR, wrap: fn(u32) -> StartupError) -> Result<(), StartupError> {
    if result == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(wrap(result.0))
    }
}

/// Encode a string as little-endian UTF-16 with a trailing NUL, in bytes.
fn wide_bytes(text: &str) -> Vec<u8> {
    text.encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_le_bytes)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_bytes_appends_a_utf16_nul() {
        assert_eq!(
            wide_bytes("ab"),
            vec![b'a', 0, b'b', 0, 0, 0],
            "UTF-16 little-endian with one trailing NUL"
        );
    }

    #[test]
    fn errors_name_the_failed_step_with_the_code() {
        assert!(StartupError::CurrentExe.to_string().contains("executable"));
        assert!(StartupError::OpenKey(5).to_string().contains('5'));
        assert!(StartupError::SetValue(5).to_string().contains('5'));
        assert!(StartupError::DeleteValue(5).to_string().contains('5'));
    }
}
