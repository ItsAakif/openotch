//! Native folder picker on a dedicated COM single-threaded apartment worker.
//!
//! Live builds create `IFileOpenDialog` with `FOS_PICKFOLDERS |
//! FOS_FORCEFILESYSTEM` on the worker thread that owns the COM apartment, then
//! return a validated absolute directory path, a typed cancel or a typed
//! error. Tests inject a fake picker and never show a dialog or initialise COM;
//! headless runs never call the picker.

#![allow(unsafe_code)]

use std::fmt;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::thread;

use super::settings::MAX_EXCLUSION_BYTES;

/// Result of one folder-picker request.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum FolderPick {
    /// The user picked this validated absolute directory path.
    Picked(String),
    /// The user cancelled the dialog.
    #[default]
    Cancelled,
}

/// Why the folder picker failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FolderPickError {
    /// The worker thread could not be started.
    Spawn,
    /// COM or the dialog could not open.
    Unavailable(String),
    /// The chosen path was not a usable absolute existing folder.
    InvalidPath(String),
}

impl fmt::Display for FolderPickError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn => formatter.write_str("the folder picker worker could not start"),
            Self::Unavailable(reason) => {
                write!(formatter, "the folder picker is unavailable: {reason}")
            }
            Self::InvalidPath(reason) => formatter.write_str(reason),
        }
    }
}

impl std::error::Error for FolderPickError {}

/// Folder picker port: the native COM dialog live, fixtures in tests.
pub trait FolderPicker: Send + Sync {
    /// Open the picker once and return the typed outcome.
    ///
    /// # Errors
    ///
    /// Returns [`FolderPickError`] when the dialog cannot open or the chosen
    /// path is not a usable absolute folder.
    fn pick_folder(&self) -> Result<FolderPick, FolderPickError>;
}

/// Live picker backed by the Windows common item dialog on the calling worker.
#[derive(Clone, Copy, Debug, Default)]
pub struct NativeFolderPicker;

impl FolderPicker for NativeFolderPicker {
    fn pick_folder(&self) -> Result<FolderPick, FolderPickError> {
        pick_native_folder()
    }
}

/// Deterministic fake picker for tests.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FakeFolderPicker {
    result: Result<FolderPick, String>,
}

impl FakeFolderPicker {
    /// Build a fake that returns a picked path.
    #[must_use]
    pub fn picked(path: impl Into<String>) -> Self {
        Self {
            result: Ok(FolderPick::Picked(path.into())),
        }
    }

    /// Build a fake that reports the dialog as cancelled.
    #[must_use]
    pub fn cancelled() -> Self {
        Self {
            result: Ok(FolderPick::Cancelled),
        }
    }

    /// Build a fake that reports a picker failure.
    #[must_use]
    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self {
            result: Err(reason.into()),
        }
    }
}

impl Default for FakeFolderPicker {
    fn default() -> Self {
        Self::cancelled()
    }
}

impl FolderPicker for FakeFolderPicker {
    fn pick_folder(&self) -> Result<FolderPick, FolderPickError> {
        self.result.clone().map_err(FolderPickError::Unavailable)
    }
}

/// Validate and normalize a picked folder path.
///
/// The path must be absolute, free of control characters and `.`/`..`
/// segments, at most [`MAX_EXCLUSION_BYTES`] bytes, and slash-normalized to
/// backslashes with trailing separators removed (a drive root keeps its
/// backslash). When `check_exists` is true the path must also be an existing
/// directory; that check runs on the picker worker, never on the UI thread.
///
/// # Errors
///
/// Returns [`FolderPickError::InvalidPath`] with a human-readable reason.
pub fn validate_folder_path(raw: &str, check_exists: bool) -> Result<String, FolderPickError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(FolderPickError::InvalidPath(String::from(
            "No folder was chosen",
        )));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(FolderPickError::InvalidPath(String::from(
            "The folder path contains control characters",
        )));
    }
    if trimmed.len() > MAX_EXCLUSION_BYTES {
        return Err(FolderPickError::InvalidPath(String::from(
            "The folder path is too long",
        )));
    }
    let normalized = normalize_absolute(trimmed)?;
    if normalized.len() > MAX_EXCLUSION_BYTES {
        return Err(FolderPickError::InvalidPath(String::from(
            "The folder path is too long",
        )));
    }
    if check_exists && !is_existing_directory(&normalized) {
        return Err(FolderPickError::InvalidPath(String::from(
            "The chosen folder does not exist or cannot be read",
        )));
    }
    Ok(normalized)
}

fn normalize_absolute(trimmed: &str) -> Result<String, FolderPickError> {
    let bytes = trimmed.as_bytes();
    let drive_absolute = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/');
    let unc = trimmed.starts_with("\\\\") || trimmed.starts_with("//");
    if !drive_absolute && !(unc && trimmed.len() > 2) {
        return Err(FolderPickError::InvalidPath(String::from(
            "The folder path must be absolute",
        )));
    }
    if trimmed
        .split(['\\', '/'])
        .any(|part| part == ".." || part == ".")
    {
        return Err(FolderPickError::InvalidPath(String::from(
            "The folder path cannot contain relative segments",
        )));
    }
    let mut normalized = trimmed.replace('/', "\\");
    while normalized.len() > 3 && normalized.ends_with('\\') {
        normalized.pop();
    }
    Ok(normalized)
}

fn is_existing_directory(path: &str) -> bool {
    std::fs::metadata(Path::new(path)).is_ok_and(|metadata| metadata.is_dir())
}

/// Live Win32 picker: COM STA initialised and uninitialised on this worker.
#[cfg(windows)]
fn pick_native_folder() -> Result<FolderPick, FolderPickError> {
    use windows::Win32::Foundation::ERROR_CANCELLED;
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoTaskMemFree,
    };
    use windows::Win32::UI::Shell::{
        FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH,
    };
    use windows::core::{HRESULT, PCWSTR};

    // SAFETY: initialises COM for the calling worker thread with a single
    // threaded apartment; S_OK and S_FALSE are balanced by the guard's
    // CoUninitialize, and a failure leaves nothing to uninitialise.
    let init = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let _guard = ComGuard {
        owned: init.is_ok(),
    };
    if init.is_err() {
        return Err(FolderPickError::Unavailable(format!(
            "COM could not start on the picker worker ({:#x})",
            init.0
        )));
    }
    // SAFETY: FileOpenDialog is a registered in-process COM class and this
    // thread holds an STA, so CoCreateInstance returns a fresh dialog.
    let dialog: IFileOpenDialog = unsafe {
        CoCreateInstance(
            &FileOpenDialog,
            None::<&windows::core::IUnknown>,
            CLSCTX_INPROC_SERVER,
        )
    }
    .map_err(|error| {
        FolderPickError::Unavailable(format!("the dialog could not be created: {error}"))
    })?;
    // SAFETY: dialog is a live interface on this thread.
    let options = unsafe { dialog.GetOptions() }.map_err(|error| {
        FolderPickError::Unavailable(format!("the dialog options could not be read: {error}"))
    })?;
    let options = options | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM;
    // SAFETY: dialog is a live interface on this thread.
    unsafe { dialog.SetOptions(options) }.map_err(|error| {
        FolderPickError::Unavailable(format!("the dialog options could not be set: {error}"))
    })?;
    let title: Vec<u16> = "Choose a folder to exclude"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: title is a NUL-terminated UTF-16 string alive across the call.
    unsafe { dialog.SetTitle(PCWSTR(title.as_ptr())) }.map_err(|error| {
        FolderPickError::Unavailable(format!("the dialog title could not be set: {error}"))
    })?;
    // SAFETY: Show runs the modal dialog on this STA thread; None gives the
    // dialog no owner window and the call returns on close.
    match unsafe { dialog.Show(None) } {
        Ok(()) => {}
        Err(error) if error.code() == HRESULT::from_win32(ERROR_CANCELLED.0) => {
            return Ok(FolderPick::Cancelled);
        }
        Err(error) => {
            return Err(FolderPickError::Unavailable(format!(
                "the folder dialog could not open: {error}"
            )));
        }
    }
    // SAFETY: dialog is a live interface and the user accepted the dialog.
    let item = unsafe { dialog.GetResult() }.map_err(|error| {
        FolderPickError::Unavailable(format!("the chosen folder could not be read: {error}"))
    })?;
    // SAFETY: item is a live shell item; SIGDN_FILESYSPATH returns a
    // CoTaskMem-allocated NUL-terminated UTF-16 path owned by the caller.
    let raw = unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) }.map_err(|error| {
        FolderPickError::Unavailable(format!("the chosen folder path is unavailable: {error}"))
    })?;
    let text = unsafe { raw.to_string() };
    // SAFETY: raw came from GetDisplayName and is freed exactly once here.
    unsafe { CoTaskMemFree(Some(raw.0 as *const std::ffi::c_void)) };
    let text = text.map_err(|_| {
        FolderPickError::InvalidPath(String::from("The chosen folder path is not valid text"))
    })?;
    validate_folder_path(&text, true).map(FolderPick::Picked)
}

/// Owns the matching `CoUninitialize` for a successful `CoInitializeEx`.
#[cfg(windows)]
struct ComGuard {
    owned: bool,
}

#[cfg(windows)]
impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.owned {
            use windows::Win32::System::Com::CoUninitialize;
            // SAFETY: this worker owns the successful CoInitializeEx on this
            // thread and no other COM guard is alive on the same thread.
            unsafe { CoUninitialize() };
        }
    }
}

/// Live picker; unavailable off Windows.
#[cfg(not(windows))]
fn pick_native_folder() -> Result<FolderPick, FolderPickError> {
    Err(FolderPickError::Unavailable(String::from(
        "the native folder picker is only available on Windows",
    )))
}

/// Spawn a one-shot worker that runs `picker` and replies once.
///
/// The worker owns its thread and COM apartment; the requester never blocks.
/// Returns false when the thread cannot start.
pub fn spawn_picker(
    picker: Arc<dyn FolderPicker>,
    reply: Sender<Result<FolderPick, String>>,
) -> bool {
    let worker_reply = reply.clone();
    let spawned = thread::Builder::new()
        .name(String::from("openotch-search-folder-picker"))
        .spawn(move || {
            let result = picker.pick_folder().map_err(|error| error.to_string());
            // The settings window may have left the page; the result is dropped.
            let _ = worker_reply.send(result);
        });
    match spawned {
        Ok(_) => true,
        Err(_) => {
            let _ = reply.send(Err(String::from(
                "the folder picker worker could not start",
            )));
            false
        }
    }
}

#[cfg(test)]
#[path = "picker_tests.rs"]
mod tests;
