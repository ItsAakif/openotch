//! Shell shortcut resolution, known-folder paths and ShellExecute opening.
//!
//! The installed-app catalog and recent-files workers share these helpers.
//! Every call runs on a worker thread inside a COM apartment; failures return
//! typed reasons instead of panicking, and no function touches the UI thread.

#![allow(unsafe_code)]

use std::ffi::{OsStr, c_void};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM_READ,
};
use windows::Win32::UI::Shell::{
    IShellLinkW, KNOWN_FOLDER_FLAG, SHGetKnownFolderPath, ShellExecuteW, ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{GUID, IUnknown, Interface, PCWSTR};

use super::icons::free_shell_string;

/// Longest target path read from a `.lnk`, in UTF-16 units.
const SHORTCUT_PATH_CHARS: usize = 2048;
/// Longest argument string read from a `.lnk`, in UTF-16 units.
const SHORTCUT_ARGS_CHARS: usize = 1024;

/// The target and arguments stored in one `.lnk` shortcut.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ResolvedShortcut {
    /// The resolved target path, empty when the link has none.
    pub(crate) target: String,
    /// The command-line arguments stored in the link.
    pub(crate) arguments: String,
}

/// Resolve one `.lnk` shortcut through the Shell link object.
///
/// Returns the reason when COM, `IPersistFile::Load` or `GetPath` fails so the
/// caller can fall back to the shortcut itself or skip it.
pub(crate) fn resolve_shortcut(path: &Path) -> Result<ResolvedShortcut, String> {
    let wide_path = wide_os(path.as_os_str());
    // SAFETY: ShellLink is the in-process Shell link class and no outer object
    // is passed; the call initialises the interface on this COM thread.
    let link: IShellLinkW =
        unsafe { CoCreateInstance(&ShellLink, None::<&IUnknown>, CLSCTX_INPROC_SERVER) }
            .map_err(|error| format!("the shell link could not be created: {error}"))?;
    // The link is a live COM interface on this thread and IPersistFile is one
    // of its supported interfaces.
    let file: IPersistFile = link
        .cast()
        .map_err(|error| format!("the shell link could not be persisted: {error}"))?;
    // SAFETY: `wide_path` is NUL-terminated and outlives the call; the file
    // interface is live on this thread.
    unsafe { file.Load(PCWSTR(wide_path.as_ptr()), STGM_READ) }
        .map_err(|error| format!("the shortcut could not be read: {error}"))?;
    let mut target = [0u16; SHORTCUT_PATH_CHARS];
    // SAFETY: `target` is writable for its full length and the WIN32_FIND_DATA
    // pointer is deliberately null because only the path is needed.
    unsafe { link.GetPath(&mut target, std::ptr::null_mut(), 0) }
        .map_err(|error| format!("the shortcut target could not be resolved: {error}"))?;
    let mut arguments = [0u16; SHORTCUT_ARGS_CHARS];
    // SAFETY: `arguments` is writable for its full length.
    unsafe { link.GetArguments(&mut arguments) }
        .map_err(|error| format!("the shortcut arguments could not be read: {error}"))?;
    Ok(ResolvedShortcut {
        target: wide_slice_to_string(&target).trim().to_owned(),
        arguments: wide_slice_to_string(&arguments).trim().to_owned(),
    })
}

/// Resolve one Windows known folder to its filesystem path.
pub(crate) fn known_folder_path(folder: &GUID) -> Result<PathBuf, String> {
    // SAFETY: `folder` is a static known-folder GUID and the returned string is
    // task-allocated, then freed exactly once below.
    let pointer = unsafe { SHGetKnownFolderPath(folder, KNOWN_FOLDER_FLAG::default(), None) }
        .map_err(|error| format!("the known folder could not be resolved: {error}"))?;
    // SAFETY: the Shell returned a NUL-terminated task-allocated UTF-16 string.
    let value = unsafe { pointer.to_string() }
        .map_err(|_| String::from("the known folder path is not valid UTF-16"));
    free_shell_string(pointer);
    value.map(PathBuf::from)
}

/// Run `ShellExecuteW` on `program` with `verb` and optional parameters.
///
/// Returns a plain failure detail when Windows refuses or reports an error
/// code; the caller wraps it in a user-facing notice. This must run on a
/// worker thread, never in the frame loop.
pub(crate) fn shell_execute(
    program: &OsStr,
    verb: &str,
    parameters: Option<&str>,
) -> Result<(), String> {
    let wide_verb = wide(verb);
    let wide_program = wide_os(program);
    let wide_parameters = parameters.map(wide);
    let parameters_ptr = wide_parameters
        .as_deref()
        .map_or(PCWSTR::null(), |value| PCWSTR(value.as_ptr()));
    // SAFETY: the verb, program and optional parameter buffers are all
    // NUL-terminated and outlive the call; no window or working directory is
    // needed.
    let result = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(wide_verb.as_ptr()),
            PCWSTR(wide_program.as_ptr()),
            parameters_ptr,
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    let code = result.0 as usize;
    if code > 32 {
        Ok(())
    } else {
        Err(format!("ShellExecute returned code {code}"))
    }
}

/// Open a filesystem path or shortcut with `ShellExecuteW`.
///
/// Returns a plain failure detail when Windows refuses or reports an error
/// code; the caller wraps it in a user-facing notice.
pub(crate) fn open_path(path: &Path) -> Result<(), String> {
    shell_execute(path.as_os_str(), "open", None)
}

/// Show a file, folder or shortcut in Explorer with the item selected.
pub(crate) fn reveal_path(path: &Path) -> Result<(), String> {
    let parameters = reveal_parameters(path);
    shell_execute(OsStr::new("explorer.exe"), "open", Some(&parameters))
}

/// The Explorer arguments that select one path in its containing folder.
fn reveal_parameters(path: &Path) -> String {
    format!("/select,\"{}\"", path.to_string_lossy())
}

/// The ShellExecute verb that requests administrator elevation.
pub(crate) const RUNAS_VERB: &str = "runas";

/// Launch an executable-like path with the `runas` elevation verb.
pub(crate) fn run_as_admin(path: &Path) -> Result<(), String> {
    shell_execute(path.as_os_str(), RUNAS_VERB, None)
}

/// Run an executable with command-line arguments through `ShellExecuteW`.
pub(crate) fn open_with_arguments(program: &Path, arguments: &str) -> Result<(), String> {
    let parameters = (!arguments.is_empty()).then_some(arguments);
    shell_execute(program.as_os_str(), "open", parameters)
}

/// Whether a shortcut target is a URL rather than a filesystem path.
#[must_use]
pub(crate) fn is_url(value: &str) -> bool {
    let trimmed = value.trim().trim_matches('"').to_ascii_lowercase();
    if trimmed.is_empty() {
        return false;
    }
    if trimmed.starts_with("www.") || trimmed.starts_with("mailto:") {
        return true;
    }
    match trimmed.split_once("://") {
        Some((scheme, rest)) => {
            !scheme.is_empty()
                && !rest.is_empty()
                && scheme
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        }
        None => false,
    }
}

/// Seconds since the Unix epoch, or `0` when the time is before the epoch.
#[must_use]
pub(crate) fn unix_secs(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

/// A NUL-terminated UTF-16 copy of one path or string.
pub(crate) fn wide_os(value: &OsStr) -> Vec<u16> {
    value.encode_wide().chain(std::iter::once(0)).collect()
}

/// A NUL-terminated UTF-16 copy of one string.
pub(crate) fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Convert a NUL-terminated UTF-16 buffer into a string.
pub(crate) fn wide_slice_to_string(buffer: &[u16]) -> String {
    let length = buffer
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..length])
}

/// Free a task-allocated PIDL returned by the Shell.
pub(crate) fn free_pidl(pidl: *mut c_void) {
    if !pidl.is_null() {
        // SAFETY: the PIDL came from a Shell API that allocates with
        // CoTaskMemAlloc and ownership is transferred exactly once here.
        unsafe { windows::Win32::System::Com::CoTaskMemFree(Some(pidl as *const c_void)) };
    }
}
