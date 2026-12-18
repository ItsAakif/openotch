//! Fixed local drive enumeration for the Search index page.
//!
//! Lists fixed local drives (letter, label, availability) through Win32 on a
//! worker thread, bounded to the 26 drive letters. Tests inject a fake source
//! and never enumerate real drives; headless runs never call this module.

#![allow(unsafe_code)]

use std::fmt;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::thread;

/// Most fixed drives that can exist (A through Z).
pub const MAX_FIXED_DRIVES: usize = 26;
/// Longest volume label kept, in characters.
pub const MAX_DRIVE_LABEL_CHARS: usize = 32;
/// `GetDriveTypeW` value for a fixed local disk (`DRIVE_FIXED` in winbase.h).
#[cfg(windows)]
const DRIVE_FIXED: u32 = 3;

/// One detected fixed local drive.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FixedDrive {
    /// Lower-case drive letter, such as `c`.
    pub letter: char,
    /// Normalized root path, such as `c:\`.
    pub root: String,
    /// Volume label, empty when Windows reports none or the query failed.
    pub label: String,
    /// Whether the volume answered; an unavailable drive is shown disabled.
    pub available: bool,
}

/// Why fixed local drives could not be listed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DriveListError {
    /// The worker thread could not be started.
    Spawn,
    /// Windows refused or failed the enumeration.
    Unavailable(String),
}

impl fmt::Display for DriveListError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn => formatter.write_str("the drive list worker could not start"),
            Self::Unavailable(reason) => formatter.write_str(reason),
        }
    }
}

impl std::error::Error for DriveListError {}

/// Source of fixed local drives: Win32 in live runs, fixtures in tests.
pub trait DriveSource: Send + Sync {
    /// List fixed local drives sorted by letter, bounded to 26 entries.
    ///
    /// # Errors
    ///
    /// Returns [`DriveListError::Unavailable`] when Windows cannot answer.
    fn fixed_drives(&self) -> Result<Vec<FixedDrive>, DriveListError>;
}

/// Live source backed by `GetLogicalDrives`, `GetDriveTypeW` and volume labels.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemDrives;

impl DriveSource for SystemDrives {
    fn fixed_drives(&self) -> Result<Vec<FixedDrive>, DriveListError> {
        list_fixed_drives()
    }
}

/// Deterministic fake source for tests and headless scenes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FakeDrives {
    result: Result<Vec<FixedDrive>, String>,
}

impl Default for FakeDrives {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl FakeDrives {
    /// Build a fake that returns these drives.
    #[must_use]
    pub fn new(drives: Vec<FixedDrive>) -> Self {
        Self { result: Ok(drives) }
    }

    /// Build a fake that reports the drive list as unavailable.
    #[must_use]
    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self {
            result: Err(reason.into()),
        }
    }
}

impl DriveSource for FakeDrives {
    fn fixed_drives(&self) -> Result<Vec<FixedDrive>, DriveListError> {
        match &self.result {
            Ok(drives) => Ok(drives.clone()),
            Err(reason) => Err(DriveListError::Unavailable(reason.clone())),
        }
    }
}

/// Build a fixture drive for tests and headless scenes.
#[must_use]
pub fn fixture_drive(letter: char, label: &str, available: bool) -> FixedDrive {
    let lower = letter.to_ascii_lowercase();
    FixedDrive {
        letter: lower,
        root: format!("{lower}:\\"),
        label: label.to_owned(),
        available,
    }
}

/// Clean, dedupe, sort and bound raw drive records to `x:\` roots.
///
/// Invalid letters are dropped, the first record per letter wins, labels are
/// trimmed of control characters and capped at [`MAX_DRIVE_LABEL_CHARS`], and
/// at most [`MAX_FIXED_DRIVES`] entries are kept in letter order.
#[must_use]
pub fn sanitize_fixed_drives(raw: Vec<FixedDrive>) -> Vec<FixedDrive> {
    let mut drives: Vec<FixedDrive> = Vec::new();
    for drive in raw {
        if drives.len() >= MAX_FIXED_DRIVES {
            break;
        }
        if !drive.letter.is_ascii_alphabetic() {
            continue;
        }
        let letter = drive.letter.to_ascii_lowercase();
        if drives.iter().any(|existing| existing.letter == letter) {
            continue;
        }
        let label: String = drive
            .label
            .chars()
            .filter(|ch| !ch.is_control())
            .take(MAX_DRIVE_LABEL_CHARS)
            .collect::<String>()
            .trim()
            .to_owned();
        drives.push(FixedDrive {
            letter,
            root: format!("{letter}:\\"),
            label,
            available: drive.available,
        });
    }
    drives.sort_by_key(|drive| drive.letter);
    drives
}

/// List fixed local drives on Windows; bounded to 26 letters.
///
/// # Errors
///
/// Returns [`DriveListError::Unavailable`] when Windows reports no drive mask.
#[cfg(windows)]
pub fn list_fixed_drives() -> Result<Vec<FixedDrive>, DriveListError> {
    use windows::Win32::Storage::FileSystem::{
        GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
    };
    use windows::core::PCWSTR;

    // SAFETY: GetLogicalDrives takes no pointers and returns the present-drive
    // bitmask, or zero when Windows could not answer.
    let mask = unsafe { GetLogicalDrives() };
    if mask == 0 {
        return Err(DriveListError::Unavailable(String::from(
            "Windows did not report any drives",
        )));
    }
    let mut found = Vec::new();
    for index in 0..MAX_FIXED_DRIVES as u32 {
        if found.len() >= MAX_FIXED_DRIVES {
            break;
        }
        if mask & (1 << index) == 0 {
            continue;
        }
        let letter = (b'a' + index as u8) as char;
        let root = format!("{letter}:\\");
        let wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: wide is a NUL-terminated UTF-16 root path alive across the
        // call; GetDriveTypeW only reads the string.
        let kind = unsafe { GetDriveTypeW(PCWSTR(wide.as_ptr())) };
        if kind != DRIVE_FIXED {
            continue;
        }
        let mut label_buf = [0u16; MAX_DRIVE_LABEL_CHARS + 1];
        // SAFETY: wide is a valid NUL-terminated root path and label_buf is a
        // writable buffer of MAX_DRIVE_LABEL_CHARS + 1 UTF-16 units; the other
        // optional output pointers are null.
        let label_result = unsafe {
            GetVolumeInformationW(
                PCWSTR(wide.as_ptr()),
                Some(label_buf.as_mut_slice()),
                None,
                None,
                None,
                None,
            )
        };
        let (label, available) = match label_result {
            Ok(()) => {
                let end = label_buf
                    .iter()
                    .position(|unit| *unit == 0)
                    .unwrap_or(label_buf.len());
                (String::from_utf16_lossy(&label_buf[..end]), true)
            }
            Err(_) => (String::new(), false),
        };
        found.push(FixedDrive {
            letter,
            root,
            label,
            available,
        });
    }
    Ok(sanitize_fixed_drives(found))
}

/// List fixed local drives; unavailable off Windows.
///
/// # Errors
///
/// Returns [`DriveListError::Unavailable`] on non-Windows targets.
#[cfg(not(windows))]
pub fn list_fixed_drives() -> Result<Vec<FixedDrive>, DriveListError> {
    Err(DriveListError::Unavailable(String::from(
        "fixed drives are only available on Windows",
    )))
}

/// Spawn a one-shot worker that lists drives from `source` and replies once.
///
/// Returns false when the worker thread cannot start. The reply carries the
/// typed error text on failure so the settings page can show it honestly.
pub fn spawn_drive_list(
    source: Arc<dyn DriveSource>,
    reply: Sender<Result<Vec<FixedDrive>, String>>,
) -> bool {
    let worker_reply = reply.clone();
    let spawned = thread::Builder::new()
        .name(String::from("openotch-search-drives"))
        .spawn(move || {
            let result = source.fixed_drives().map_err(|error| error.to_string());
            // The requester may have left the page; the result is dropped.
            let _ = worker_reply.send(result);
        });
    match spawned {
        Ok(_) => true,
        Err(_) => {
            let _ = reply.send(Err(String::from("the drive list worker could not start")));
            false
        }
    }
}

#[cfg(test)]
#[path = "drives_tests.rs"]
mod tests;
