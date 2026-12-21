//! Removable-drive enumeration and eject for the tray-overflow flyout.
//!
//! Every Win32 call runs on the tray-overflow worker thread, never in the frame
//! loop. Enumeration reads at most [`MAX_REMOVABLE_DRIVES`] drive roots with
//! `GetLogicalDriveStringsW` and keeps `GetDriveTypeW == DRIVE_REMOVABLE`;
//! eject opens the volume, flushes pending writes and asks the device to eject
//! itself with `IOCTL_STORAGE_EJECT_MEDIA`. Failures are typed and carry a
//! written reason. The pure helpers are unit tested without touching a drive.

#![allow(unsafe_code)]

use std::fmt;

/// Most removable drives kept in one snapshot.
pub const MAX_REMOVABLE_DRIVES: usize = 8;
/// Longest drive mount kept after sanitizing, in characters.
pub(super) const MAX_REMOVABLE_MOUNT_CHARS: usize = 16;
/// Longest drive label kept after sanitizing, in characters.
pub(super) const MAX_REMOVABLE_LABEL_CHARS: usize = 48;
/// Longest UTF-16 drive-list buffer accepted from Windows, in units.
const MAX_DRIVE_LIST_UNITS: usize = 1024;
/// Longest volume label read from Windows, in UTF-16 units.
const MAX_VOLUME_LABEL_UNITS: usize = 64;
/// Fallback drive label when Windows reports an empty volume name.
pub(super) const UNNAMED_DRIVE: &str = "Removable disk";
/// Windows `DRIVE_REMOVABLE` (winbase.h): the drive type of a removable disk.
const DRIVE_TYPE_REMOVABLE: u32 = 2;

/// One removable drive in the tray-overflow snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemovableDrive {
    /// Opaque id minted by the latest snapshot; required by `Eject`.
    pub id: u64,
    /// Drive root without the trailing backslash, for example `E:`.
    pub mount: String,
    /// Sanitized volume label, or `Removable disk` when Windows reported none.
    pub label: String,
}

/// Whether removable-drive enumeration succeeded or why it is unavailable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RemovableAvailability {
    /// Enumeration ran; zero drives is the honest "none inserted" state.
    Ready,
    /// Enumeration failed, with a written reason.
    Unavailable(String),
}

impl RemovableAvailability {
    /// Whether enumeration succeeded.
    #[must_use]
    pub const fn is_ready(&self) -> bool {
        matches!(self, Self::Ready)
    }
}

/// One bounded snapshot of the removable drives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemovableSnapshot {
    /// Removable drives in drive-letter order.
    pub drives: Vec<RemovableDrive>,
    /// Enumeration availability.
    pub availability: RemovableAvailability,
}

impl RemovableSnapshot {
    /// A ready snapshot, including an empty list.
    #[must_use]
    pub fn ready(drives: Vec<RemovableDrive>) -> Self {
        Self {
            drives,
            availability: RemovableAvailability::Ready,
        }
    }

    /// An honest unavailable snapshot with a reason.
    #[must_use]
    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self {
            drives: Vec::new(),
            availability: RemovableAvailability::Unavailable(reason.into()),
        }
    }

    /// Whether enumeration succeeded.
    #[must_use]
    pub const fn is_ready(&self) -> bool {
        self.availability.is_ready()
    }
}

/// Why removable-drive enumeration or eject failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RemovableError {
    /// Windows could not enumerate the drives.
    Enumerate(String),
    /// The volume is not removable or has no drive letter.
    NotRemovable(String),
    /// Windows refused the eject request.
    Eject(String),
    /// This platform has no removable-drive backend.
    Unsupported,
}

impl fmt::Display for RemovableError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Enumerate(reason) => {
                write!(formatter, "removable drives are unavailable: {reason}")
            }
            Self::NotRemovable(reason) => {
                write!(formatter, "the drive cannot be ejected: {reason}")
            }
            Self::Eject(reason) => write!(formatter, "the drive could not be ejected: {reason}"),
            Self::Unsupported => {
                formatter.write_str("removable drives are unavailable on this system")
            }
        }
    }
}

impl std::error::Error for RemovableError {}

/// The drive roots in a `GetLogicalDriveStringsW` UTF-16 buffer.
///
/// The buffer is a run of NUL-terminated roots ending with an empty string;
/// empty runs are ignored so a trailing terminator never becomes a drive.
#[must_use]
fn drive_roots(buffer: &[u16]) -> Vec<String> {
    let mut roots = Vec::new();
    let mut start = 0;
    for (index, unit) in buffer.iter().enumerate() {
        if *unit != 0 {
            continue;
        }
        if index > start {
            roots.push(String::from_utf16_lossy(&buffer[start..index]));
        }
        start = index + 1;
    }
    roots
}

/// Whether a `GetDriveTypeW` answer names a removable drive.
#[must_use]
const fn drive_type_is_removable(drive_type: u32) -> bool {
    drive_type == DRIVE_TYPE_REMOVABLE
}

/// The display mount for a drive root: `E:\\` becomes `E:`.
#[must_use]
fn mount_display(root: &str) -> String {
    root.trim().trim_end_matches(['\\', '/']).to_owned()
}

/// The volume device path an eject ioctl opens: `E:` becomes `\\\\.\\E:`.
#[must_use]
fn eject_device_path(mount: &str) -> String {
    format!(r"\\.\{}", mount.trim().trim_end_matches(['\\', '/']))
}

/// Keep a bounded, trimmed, control-free display string.
fn sanitize_text(raw: &str, max_chars: usize) -> String {
    raw.chars()
        .filter(|character| !character.is_control())
        .take(max_chars)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// Sanitize a volume label, falling back to the written unnamed-drive copy.
#[must_use]
fn sanitize_label(raw: &str) -> String {
    let label = sanitize_text(raw, MAX_REMOVABLE_LABEL_CHARS);
    if label.is_empty() {
        String::from(UNNAMED_DRIVE)
    } else {
        label
    }
}

/// The decoded UTF-16 string up to the first NUL.
#[cfg(windows)]
fn wide_string(units: &[u16]) -> String {
    let end = units
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

/// The RAII guard for one volume handle opened for eject.
#[cfg(windows)]
struct DriveHandle(windows::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl Drop for DriveHandle {
    fn drop(&mut self) {
        // SAFETY: the handle came from `CreateFileW` and is closed once.
        let _ = unsafe { windows::Win32::Foundation::CloseHandle(self.0) };
    }
}

/// Enumerate the removable drives currently mounted.
///
/// Returned drives carry `id: 0`; the worker mints snapshot ids so stale ids
/// from an older snapshot are rejected.
///
/// # Errors
///
/// Returns [`RemovableError::Enumerate`] when Windows returns no drive list or
/// a list longer than the bounded buffer.
pub fn enumerate_removable() -> Result<Vec<RemovableDrive>, RemovableError> {
    #[cfg(windows)]
    {
        enumerate_windows()
    }
    #[cfg(not(windows))]
    {
        Err(RemovableError::Unsupported)
    }
}

/// Ask one removable drive to eject itself.
///
/// `mount` is the drive root without the trailing backslash, for example `E:`.
///
/// # Errors
///
/// Returns [`RemovableError::NotRemovable`] for an empty mount and
/// [`RemovableError::Eject`] when the volume is busy, has unsaved writes or
/// refuses the eject ioctl.
pub fn eject_removable(mount: &str) -> Result<(), RemovableError> {
    #[cfg(windows)]
    {
        eject_windows(mount)
    }
    #[cfg(not(windows))]
    {
        let _ = mount;
        Err(RemovableError::Unsupported)
    }
}

/// Windows enumeration through `GetLogicalDriveStringsW` and `GetDriveTypeW`.
#[cfg(windows)]
fn enumerate_windows() -> Result<Vec<RemovableDrive>, RemovableError> {
    use windows::Win32::Storage::FileSystem::{
        GetDriveTypeW, GetLogicalDriveStringsW, GetVolumeInformationW,
    };
    use windows::core::PCWSTR;

    // SAFETY: a null buffer asks only for the required length.
    let needed = unsafe { GetLogicalDriveStringsW(None) } as usize;
    if needed == 0 || needed > MAX_DRIVE_LIST_UNITS {
        return Err(RemovableError::Enumerate(String::from(
            "Windows returned no readable drive list",
        )));
    }
    let mut buffer = vec![0u16; needed];
    // SAFETY: the buffer is live for the call and sized to the reported length.
    let written = unsafe { GetLogicalDriveStringsW(Some(&mut buffer)) } as usize;
    if written == 0 || written > buffer.len() {
        return Err(RemovableError::Enumerate(String::from(
            "Windows returned no readable drive list",
        )));
    }
    let mut drives = Vec::new();
    for root in drive_roots(&buffer[..written]) {
        if drives.len() >= MAX_REMOVABLE_DRIVES {
            break;
        }
        let wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: `wide` is a live NUL-terminated string.
        let drive_type = unsafe { GetDriveTypeW(PCWSTR(wide.as_ptr())) };
        if !drive_type_is_removable(drive_type) {
            continue;
        }
        let mount = mount_display(&root);
        if mount.is_empty() {
            continue;
        }
        let mut label_buffer = [0u16; MAX_VOLUME_LABEL_UNITS];
        // SAFETY: the root is live and NUL-terminated; the label buffer is
        // writable for the call and optional outputs are omitted.
        let label = unsafe {
            GetVolumeInformationW(
                PCWSTR(wide.as_ptr()),
                Some(&mut label_buffer),
                None,
                None,
                None,
                None,
            )
        }
        .ok()
        .map(|_| wide_string(&label_buffer))
        .unwrap_or_default();
        drives.push(RemovableDrive {
            id: 0,
            mount: sanitize_text(&mount, MAX_REMOVABLE_MOUNT_CHARS),
            label: sanitize_label(&label),
        });
    }
    Ok(drives)
}

/// Windows eject through `FlushFileBuffers` and `IOCTL_STORAGE_EJECT_MEDIA`.
#[cfg(windows)]
fn eject_windows(mount: &str) -> Result<(), RemovableError> {
    use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, FlushFileBuffers,
        OPEN_EXISTING,
    };
    use windows::Win32::System::IO::DeviceIoControl;
    use windows::Win32::System::Ioctl::IOCTL_STORAGE_EJECT_MEDIA;
    use windows::core::PCWSTR;

    if mount.trim().is_empty() {
        return Err(RemovableError::NotRemovable(String::from(
            "the drive letter is missing",
        )));
    }
    let path = eject_device_path(mount);
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: `wide` is a live NUL-terminated device path; the returned handle
    // is owned by `DriveHandle` and closed once on drop.
    let handle = unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            (GENERIC_READ | GENERIC_WRITE).0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
    }
    .map_err(|error| RemovableError::Eject(format!("the drive is busy or protected ({error})")))?;
    let handle = DriveHandle(handle);
    // SAFETY: the handle is a live volume handle opened for read and write.
    if let Err(error) = unsafe { FlushFileBuffers(handle.0) } {
        return Err(RemovableError::Eject(format!(
            "the drive has unsaved writes ({error})"
        )));
    }
    let mut returned = 0u32;
    // SAFETY: the handle is live and the eject ioctl takes no buffers; the
    // byte count pointer is valid for the call.
    if let Err(error) = unsafe {
        DeviceIoControl(
            handle.0,
            IOCTL_STORAGE_EJECT_MEDIA,
            None,
            0,
            None,
            0,
            Some(&mut returned),
            None,
        )
    } {
        return Err(RemovableError::Eject(format!(
            "Windows refused the eject request ({error})"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn drive_roots_split_nul_terminated_roots_and_skip_empty_runs() {
        let mut buffer = Vec::new();
        buffer.extend(utf16("C:\\"));
        buffer.push(0);
        buffer.extend(utf16("D:\\"));
        buffer.push(0);
        buffer.extend(utf16("E:\\"));
        buffer.push(0);
        buffer.push(0);
        assert_eq!(drive_roots(&buffer), vec!["C:\\", "D:\\", "E:\\"]);
        assert!(drive_roots(&[0, 0, 0]).is_empty());
        assert!(drive_roots(&[]).is_empty());
        assert_eq!(
            drive_roots(&utf16("F:\\")),
            Vec::<String>::new(),
            "unterminated roots are ignored"
        );
    }

    #[test]
    fn only_the_windows_removable_drive_type_matches() {
        assert!(drive_type_is_removable(2));
        assert!(!drive_type_is_removable(3), "fixed drives are never listed");
        assert!(
            !drive_type_is_removable(4),
            "remote drives are never listed"
        );
        assert!(!drive_type_is_removable(0));
    }

    #[test]
    fn mount_and_eject_paths_are_pure_and_trimmed() {
        assert_eq!(mount_display("E:\\"), "E:");
        assert_eq!(mount_display(" F:\\ "), "F:");
        assert_eq!(mount_display("G:"), "G:");
        assert_eq!(eject_device_path("E:"), r"\\.\E:");
        assert_eq!(eject_device_path("E:\\"), r"\\.\E:");
    }

    #[test]
    fn labels_are_sanitized_bounded_and_unavailable_copy_is_honest() {
        assert_eq!(sanitize_label("  USB Disk\u{0007}  "), "USB Disk");
        assert_eq!(sanitize_label("   "), UNNAMED_DRIVE);
        assert_eq!(
            sanitize_label(&"a".repeat(80)).chars().count(),
            MAX_REMOVABLE_LABEL_CHARS
        );
        let ready = RemovableSnapshot::ready(vec![RemovableDrive {
            id: 1,
            mount: String::from("E:"),
            label: String::from("USB Disk"),
        }]);
        assert!(ready.is_ready());
        let unavailable = RemovableSnapshot::unavailable("Access denied");
        assert!(!unavailable.is_ready());
        assert!(unavailable.drives.is_empty());
    }

    #[test]
    fn removable_error_display_names_the_failure() {
        assert!(
            RemovableError::Enumerate(String::from("no drive list"))
                .to_string()
                .contains("no drive list")
        );
        assert!(
            RemovableError::NotRemovable(String::from("no letter"))
                .to_string()
                .contains("no letter")
        );
        assert!(
            RemovableError::Eject(String::from("busy"))
                .to_string()
                .contains("busy")
        );
        assert!(
            RemovableError::Unsupported
                .to_string()
                .contains("unavailable")
        );
    }
}
