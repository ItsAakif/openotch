//! Unprivileged USN journal probe, delta planning and cursor state.
//!
//! The service can reconcile a persisted index from a journal cursor when a
//! provider supplies path-resolved events. The Windows provider probes
//! `FSCTL_QUERY_USN_JOURNAL` through a read-attribute volume handle and
//! honestly reports that unprivileged USN records are not path-resolved by
//! this build, so the service falls back to the directory watcher and a bounded
//! crawl. Cursor/journal-id changes, wrap and access denial all fall back
//! without claiming support. No elevated helper exists.

#![allow(unsafe_code)]

use std::fmt;
use std::path::Path;
use std::sync::{Arc, Mutex};

use super::watch::WatchEvent;

/// Most events accepted from one journal delta batch.
pub const MAX_JOURNAL_DELTA_EVENTS: usize = 4096;

/// Persisted USN journal position.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct JournalCursor {
    /// Journal identifier the cursor belongs to.
    pub journal_id: u64,
    /// Next USN to read.
    pub next_usn: i64,
}

/// Current change-journal bounds reported by a probe.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JournalProbe {
    /// Current journal identifier.
    pub journal_id: u64,
    /// Oldest USN still present.
    pub first_usn: i64,
    /// USN of the next record to be written.
    pub next_usn: i64,
    /// Lowest valid USN retained by the volume.
    pub lowest_valid_usn: i64,
}

/// Path-resolved changes read after a cursor.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JournalDelta {
    /// Changes in USN order.
    pub events: Vec<WatchEvent>,
    /// Next cursor position after these events.
    pub next_usn: i64,
}

/// Why a journal probe, read or plan could not be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UsnError {
    /// The platform or filesystem does not support this journal path.
    Unsupported(String),
    /// Access to the volume or journal was denied.
    Denied(String),
    /// The reader is not available; the caller must fall back.
    Unavailable(String),
    /// The journal id changed; a rescan is required.
    ChangedJournal,
    /// The saved cursor was overwritten and wrapped; a rescan is required.
    Wrapped,
    /// Journal data was inconsistent; a rescan is required.
    Corrupt(String),
}

impl fmt::Display for UsnError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(reason) => write!(formatter, "USN journal unsupported: {reason}"),
            Self::Denied(reason) => write!(formatter, "USN journal access denied: {reason}"),
            Self::Unavailable(reason) => write!(formatter, "USN journal unavailable: {reason}"),
            Self::ChangedJournal => formatter.write_str("USN journal identifier changed"),
            Self::Wrapped => formatter.write_str("USN journal cursor wrapped"),
            Self::Corrupt(reason) => write!(formatter, "USN journal data is invalid: {reason}"),
        }
    }
}

impl std::error::Error for UsnError {}

/// Journal source seam used by live probing and fake tests.
pub trait JournalSource: Send + Sync {
    /// Query the journal bounds for the volume containing `root`.
    fn probe(&self, root: &Path) -> Result<JournalProbe, UsnError>;

    /// Read resolved changes after `cursor`, bounded by `max_events`.
    fn read_delta(
        &self,
        root: &Path,
        cursor: JournalCursor,
        probe: &JournalProbe,
        max_events: usize,
    ) -> Result<JournalDelta, UsnError>;
}

/// Validate a saved cursor against a fresh probe before reading.
///
/// # Errors
///
/// Returns [`UsnError::ChangedJournal`] when the journal id differs,
/// [`UsnError::Wrapped`] when the cursor predates the retained journal and
/// [`UsnError::Corrupt`] when the cursor is ahead of the journal.
pub fn validate_cursor(cursor: JournalCursor, probe: &JournalProbe) -> Result<(), UsnError> {
    if cursor.journal_id != probe.journal_id {
        return Err(UsnError::ChangedJournal);
    }
    if cursor.next_usn < probe.first_usn || cursor.next_usn < probe.lowest_valid_usn {
        return Err(UsnError::Wrapped);
    }
    if cursor.next_usn > probe.next_usn {
        return Err(UsnError::Corrupt(String::from(
            "cursor is ahead of the journal",
        )));
    }
    Ok(())
}

/// Plan the next cursor and bounded events for one delta read.
///
/// # Errors
///
/// Returns the same cursor-planning errors as [`validate_cursor`] plus
/// [`UsnError::Corrupt`] when the delta cursor moves backwards.
pub fn plan_delta(
    cursor: JournalCursor,
    probe: &JournalProbe,
    mut delta: JournalDelta,
) -> Result<(JournalCursor, Vec<WatchEvent>), UsnError> {
    validate_cursor(cursor, probe)?;
    if delta.next_usn < cursor.next_usn {
        return Err(UsnError::Corrupt(String::from(
            "journal cursor moved backwards",
        )));
    }
    delta.events.truncate(MAX_JOURNAL_DELTA_EVENTS);
    Ok((
        JournalCursor {
            journal_id: probe.journal_id,
            next_usn: delta.next_usn,
        },
        delta.events,
    ))
}

/// Fake journal seam for tests and headless verification.
#[derive(Clone, Debug, Default)]
pub struct FakeJournal {
    inner: Arc<Mutex<FakeJournalState>>,
}

#[derive(Debug, Default)]
struct FakeJournalState {
    probe: Option<Result<JournalProbe, UsnError>>,
    delta: Option<Result<JournalDelta, UsnError>>,
    probe_calls: usize,
    delta_calls: usize,
}

impl FakeJournal {
    /// Build a fake with no configured responses (probe unsupported).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Build a fake whose probe and delta results are fixed.
    #[must_use]
    pub fn with_results(
        probe: Result<JournalProbe, UsnError>,
        delta: Result<JournalDelta, UsnError>,
    ) -> Self {
        let fake = Self::default();
        fake.set_results(probe, delta);
        fake
    }

    /// Replace both configured results.
    pub fn set_results(
        &self,
        probe: Result<JournalProbe, UsnError>,
        delta: Result<JournalDelta, UsnError>,
    ) {
        let mut state = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.probe = Some(probe);
        state.delta = Some(delta);
    }

    /// Replace the configured probe result.
    pub fn set_probe(&self, probe: Result<JournalProbe, UsnError>) {
        let mut state = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.probe = Some(probe);
    }

    /// Replace the configured delta result.
    pub fn set_delta(&self, delta: Result<JournalDelta, UsnError>) {
        let mut state = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.delta = Some(delta);
    }

    /// Number of probe and delta calls recorded so far.
    #[must_use]
    pub fn calls(&self) -> (usize, usize) {
        let state = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        (state.probe_calls, state.delta_calls)
    }
}

impl JournalSource for FakeJournal {
    fn probe(&self, _root: &Path) -> Result<JournalProbe, UsnError> {
        let mut state = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.probe_calls = state.probe_calls.saturating_add(1);
        state.probe.clone().unwrap_or_else(|| {
            Err(UsnError::Unsupported(String::from(
                "fake journal has no probe result",
            )))
        })
    }

    fn read_delta(
        &self,
        _root: &Path,
        cursor: JournalCursor,
        probe: &JournalProbe,
        max_events: usize,
    ) -> Result<JournalDelta, UsnError> {
        let mut state = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.delta_calls = state.delta_calls.saturating_add(1);
        let result = state.delta.clone().unwrap_or_else(|| {
            Err(UsnError::Unavailable(String::from(
                "fake journal has no delta result",
            )))
        })?;
        validate_cursor(cursor, probe)?;
        let mut delta = result;
        delta
            .events
            .truncate(max_events.min(MAX_JOURNAL_DELTA_EVENTS));
        Ok(delta)
    }
}

/// Live journal source: probes the volume and falls back to the watcher.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemJournal;

impl JournalSource for SystemJournal {
    fn probe(&self, root: &Path) -> Result<JournalProbe, UsnError> {
        probe_system(root)
    }

    fn read_delta(
        &self,
        _root: &Path,
        _cursor: JournalCursor,
        _probe: &JournalProbe,
        _max_events: usize,
    ) -> Result<JournalDelta, UsnError> {
        // Unprivileged journal records carry file reference numbers, not full
        // paths, and MFT enumeration needs administrator rights. Resolving
        // them safely would require a separate FRN map; until that exists the
        // watcher and bounded crawl are the active update path.
        Err(UsnError::Unavailable(String::from(
            "unprivileged USN records are not mapped to paths in this build",
        )))
    }
}

#[cfg(windows)]
fn probe_system(root: &Path) -> Result<JournalProbe, UsnError> {
    use std::ffi::c_void;
    use std::mem::size_of;

    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_BACKUP_SEMANTICS, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE,
        FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows::Win32::System::IO::DeviceIoControl;
    use windows::Win32::System::Ioctl::{
        FSCTL_QUERY_USN_JOURNAL, USN_JOURNAL_DATA_V0, USN_JOURNAL_DATA_V2,
    };
    use windows::core::PCWSTR;

    struct VolumeHandle(windows::Win32::Foundation::HANDLE);

    impl Drop for VolumeHandle {
        fn drop(&mut self) {
            // SAFETY: the handle came from CreateFileW and is closed once.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    let volume = volume_device_path(root)?;
    let wide: Vec<u16> = volume.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: wide is NUL-terminated and lives for the call; the returned
    // handle is owned by VolumeHandle until drop.
    let handle = unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            FILE_READ_ATTRIBUTES.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            None,
        )
    }
    .map_err(map_windows_error)?;
    let handle = VolumeHandle(handle);
    let mut data = USN_JOURNAL_DATA_V2::default();
    let mut returned = 0u32;
    // SAFETY: handle is a valid volume handle; the output buffer points to a
    // live USN_JOURNAL_DATA_V2 and the byte count is its exact size.
    let result = unsafe {
        DeviceIoControl(
            handle.0,
            FSCTL_QUERY_USN_JOURNAL,
            None,
            0,
            Some(&mut data as *mut USN_JOURNAL_DATA_V2 as *mut c_void),
            size_of::<USN_JOURNAL_DATA_V2>() as u32,
            Some(&mut returned),
            None,
        )
    };
    if let Err(error) = result {
        return Err(map_windows_error(error));
    }
    if (returned as usize) < size_of::<USN_JOURNAL_DATA_V0>() {
        return Err(UsnError::Unavailable(String::from(
            "journal probe returned a short response",
        )));
    }
    Ok(JournalProbe {
        journal_id: data.UsnJournalID,
        first_usn: data.FirstUsn,
        next_usn: data.NextUsn,
        lowest_valid_usn: data.LowestValidUsn,
    })
}

#[cfg(windows)]
fn map_windows_error(error: windows::core::Error) -> UsnError {
    let low = error.code().0 as u32 & 0xFFFF;
    let message = error.message();
    if low == 5 {
        UsnError::Denied(message)
    } else {
        UsnError::Unavailable(message)
    }
}

#[cfg(windows)]
fn volume_device_path(root: &Path) -> Result<String, UsnError> {
    let text = root
        .to_str()
        .ok_or_else(|| UsnError::Unsupported(String::from("root path is not UTF-8")))?;
    let bytes = text.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let letter = (bytes[0] as char).to_ascii_uppercase();
        return Ok(format!("\\\\.\\{letter}:"));
    }
    Err(UsnError::Unsupported(String::from(
        "journal probe only supports drive-letter roots",
    )))
}

#[cfg(not(windows))]
fn probe_system(_root: &Path) -> Result<JournalProbe, UsnError> {
    Err(UsnError::Unsupported(String::from(
        "USN journals are only available on Windows",
    )))
}

#[cfg(test)]
#[path = "usn_tests.rs"]
mod tests;
