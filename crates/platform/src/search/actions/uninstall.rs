//! Read-only uninstall registry enumeration and MSI helpers for the planner.
//!
//! The live backend reads `Uninstall` keys from the per-user and machine hives
//! in both 32-bit and 64-bit views, bounded and read-only. `REG_EXPAND_SZ`
//! values expand through one bounded OS call. Hidden system, update and parent
//! entries are skipped before the command value; the quiet uninstall value
//! is never read and no uninstaller is launched here.

#![allow(unsafe_code)]

use std::path::PathBuf;

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::ApplicationInstallationAndServicing::{
    INSTALLSTATE_DEFAULT, MsiQueryProductStateW,
};
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY,
    REG_DWORD, REG_EXPAND_SZ, REG_SAM_FLAGS, REG_SZ, REG_VALUE_TYPE, RegCloseKey, RegEnumKeyExW,
    RegOpenKeyExW, RegQueryValueExW,
};
use windows::core::{PCWSTR, PWSTR};
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;

use super::super::sanitize::{clean_path, clean_text};
use super::UninstallEntry;

/// Uninstall registry key below each hive and view.
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
/// Most uninstall subkeys visited in one view.
const MAX_SUBKEYS_PER_VIEW: u32 = 2048;
/// Most registry entries returned across all hives and views.
const MAX_UNINSTALL_ENTRIES: usize = 2048;
/// Longest registry key name read, in UTF-16 units.
const MAX_KEY_NAME_CHARS: usize = 256;
/// Longest registry key path kept, in characters.
const MAX_REGISTRY_KEY_CHARS: usize = 1024;
/// Longest display name kept, in characters.
const MAX_DISPLAY_NAME_CHARS: usize = 512;
/// Largest registry string value read, in bytes.
const MAX_VALUE_BYTES: u32 = 8192;
/// Longest registry string value kept, in UTF-16 units / characters.
const MAX_VALUE_CHARS: usize = (MAX_VALUE_BYTES as usize) / 2;
/// Longest system directory returned by Win32, in UTF-16 units.
const MAX_SYSTEM_DIR_CHARS: usize = 1024;
/// Fixed Windows Installer executable name.
const MSIEXEC_EXE: &str = "msiexec.exe";
/// Value names read from each uninstall subkey.
const VALUE_DISPLAY_NAME: &str = "DisplayName";
const VALUE_INSTALL_LOCATION: &str = "InstallLocation";
const VALUE_UNINSTALL_STRING: &str = "UninstallString";
const VALUE_DISPLAY_ICON: &str = "DisplayIcon";
const VALUE_SYSTEM_COMPONENT: &str = "SystemComponent";
const VALUE_PARENT_KEY_NAME: &str = "ParentKeyName";
const VALUE_NO_REMOVE: &str = "NoRemove";
const VALUE_RELEASE_TYPE: &str = "ReleaseType";
const VALUE_PARENT_DISPLAY_NAME: &str = "ParentDisplayName";
const VALUE_WINDOWS_INSTALLER: &str = "WindowsInstaller";
const VALUE_PRODUCT_CODE: &str = "ProductCode";

/// Read every uninstall registry entry from the current user and machine
/// hives in both 32-bit and 64-bit views.
///
/// Any view that cannot be opened is skipped; the result is bounded and
/// contains partial data when one view fails. Hidden system, update and parent
/// entries are skipped before their command values are read.
pub(super) fn read_uninstall_entries() -> Vec<UninstallEntry> {
    let mut entries = Vec::new();
    let views: [(HKEY, &str, REG_SAM_FLAGS); 4] = [
        (HKEY_CURRENT_USER, "HKCU", KEY_WOW64_64KEY),
        (HKEY_CURRENT_USER, "HKCU", KEY_WOW64_32KEY),
        (HKEY_LOCAL_MACHINE, "HKLM", KEY_WOW64_64KEY),
        (HKEY_LOCAL_MACHINE, "HKLM", KEY_WOW64_32KEY),
    ];
    for (root, label, view) in views {
        if entries.len() >= MAX_UNINSTALL_ENTRIES {
            break;
        }
        read_view(root, label, view, &mut entries);
    }
    entries
}

/// Open one hive/view uninstall key and append its subkey entries.
fn read_view(root: HKEY, label: &str, view: REG_SAM_FLAGS, out: &mut Vec<UninstallEntry>) {
    let Some(key) = open_key(root, UNINSTALL_KEY, KEY_READ | view) else {
        return;
    };
    for index in 0..MAX_SUBKEYS_PER_VIEW {
        if out.len() >= MAX_UNINSTALL_ENTRIES {
            break;
        }
        let Some(name) = enum_subkey(key.0, index) else {
            // A failed enumeration step ends this view; the next index is not
            // assumed readable and nothing is written.
            break;
        };
        let Some(child) = open_key(key.0, &name, KEY_READ) else {
            continue;
        };
        let system_component = query_flag(child.0, VALUE_SYSTEM_COMPONENT);
        let no_remove = query_flag(child.0, VALUE_NO_REMOVE);
        let windows_installer = query_flag(child.0, VALUE_WINDOWS_INSTALLER);
        let parent_key_name = query_string(child.0, VALUE_PARENT_KEY_NAME);
        let release_type = query_string(child.0, VALUE_RELEASE_TYPE);
        let parent_display_name = query_string(child.0, VALUE_PARENT_DISPLAY_NAME);
        let hidden = system_component
            || no_remove
            || parent_key_name.is_some()
            || parent_display_name.is_some()
            || release_type.as_deref().is_some_and(is_hidden_release);
        if hidden {
            continue;
        }
        let display_name = query_string(child.0, VALUE_DISPLAY_NAME);
        let install_location = query_string(child.0, VALUE_INSTALL_LOCATION);
        let uninstall_string = query_string(child.0, VALUE_UNINSTALL_STRING);
        let display_icon = query_string(child.0, VALUE_DISPLAY_ICON);
        let product_code = query_string(child.0, VALUE_PRODUCT_CODE);
        if display_name.is_none()
            && install_location.is_none()
            && uninstall_string.is_none()
            && display_icon.is_none()
            && product_code.is_none()
        {
            continue;
        }
        out.push(UninstallEntry {
            registry_key: clean_path(
                &format!("{label}\\{UNINSTALL_KEY}\\{name}"),
                MAX_REGISTRY_KEY_CHARS,
            ),
            display_name: clean_text(
                display_name.as_deref().unwrap_or(""),
                MAX_DISPLAY_NAME_CHARS,
            ),
            install_location,
            uninstall_string,
            display_icon,
            system_component,
            parent_key_name,
            no_remove,
            release_type,
            parent_display_name,
            windows_installer,
            product_code,
        });
    }
}

/// Whether a release type names a hidden update, hotfix or security update.
fn is_hidden_release(release: &str) -> bool {
    let lower = release.to_ascii_lowercase();
    lower.contains("update") || lower.contains("hotfix")
}

/// Whether an entry is a hidden system, update, parent or no-remove record.
pub(super) fn entry_is_hidden(entry: &UninstallEntry) -> bool {
    entry.system_component
        || entry.no_remove
        || entry
            .parent_key_name
            .as_deref()
            .is_some_and(|value| !value.trim().is_empty())
        || entry
            .parent_display_name
            .as_deref()
            .is_some_and(|value| !value.trim().is_empty())
        || entry.release_type.as_deref().is_some_and(is_hidden_release)
}

/// Query the MSI product state of one validated braced product code.
///
/// Only the default installed state counts as installed.
pub(super) fn msi_product_installed(product_code: &str) -> bool {
    let wide_code = wide(product_code);
    // SAFETY: `wide_code` is a NUL-terminated UTF-16 string that outlives the
    // call; MsiQueryProductStateW only reads it.
    let state = unsafe { MsiQueryProductStateW(PCWSTR(wide_code.as_ptr())) };
    state == INSTALLSTATE_DEFAULT
}

/// Resolve the fixed system `msiexec.exe` path through `GetSystemDirectoryW`.
pub(super) fn msi_installer_program() -> Result<PathBuf, String> {
    let mut buffer = [0u16; MAX_SYSTEM_DIR_CHARS];
    // SAFETY: `buffer` is writable for its full length and the API writes at
    // most that many UTF-16 units including the NUL terminator.
    let written = unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) };
    let units = usize::try_from(written).unwrap_or(0);
    if units == 0 || units >= buffer.len() {
        return Err(String::from(
            "The Windows system folder could not be located",
        ));
    }
    let mut program = PathBuf::from(String::from_utf16_lossy(&buffer[..units]));
    program.push(MSIEXEC_EXE);
    Ok(program)
}

/// Owns one open registry key and closes it on drop.
struct RegKey(HKEY);

impl Drop for RegKey {
    fn drop(&mut self) {
        // A close failure leaves the handle until process exit; this module
        // never writes registry data, so the consequence is a wasted handle.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

/// Open a subkey read-only with the requested view flags.
fn open_key(root: HKEY, subkey: &str, access: REG_SAM_FLAGS) -> Option<RegKey> {
    let wide_subkey = wide(subkey);
    let mut key = HKEY(std::ptr::null_mut());
    // SAFETY: `wide_subkey` is NUL-terminated and outlives the call; `key` is a
    // writable out-parameter and the root is a predefined hive handle.
    let result =
        unsafe { RegOpenKeyExW(root, PCWSTR(wide_subkey.as_ptr()), None, access, &mut key) };
    if result == ERROR_SUCCESS && !key.0.is_null() {
        Some(RegKey(key))
    } else {
        None
    }
}

/// Read the name of the subkey at `index`, or `None` when enumeration ends.
fn enum_subkey(key: HKEY, index: u32) -> Option<String> {
    let mut buffer = [0u16; MAX_KEY_NAME_CHARS];
    let mut length = buffer.len() as u32;
    // SAFETY: `buffer` is writable for its full length, `length` is a writable
    // in/out size, and the optional class/time outputs are deliberately absent.
    let result = unsafe {
        RegEnumKeyExW(
            key,
            index,
            Some(PWSTR(buffer.as_mut_ptr())),
            &mut length,
            None,
            None,
            None,
            None,
        )
    };
    if result != ERROR_SUCCESS {
        // `ERROR_NO_MORE_ITEMS` or a longer name ends/advances enumeration;
        // the caller stops rather than guessing past an unreadable index.
        return None;
    }
    let units = usize::try_from(length).ok()?;
    if units == 0 || units > buffer.len() {
        return None;
    }
    let name = String::from_utf16_lossy(&buffer[..units]);
    (!name.is_empty()).then_some(name)
}

/// Read one string value from an open uninstall subkey.
fn query_string(key: HKEY, value_name: &str) -> Option<String> {
    let wide_name = wide(value_name);
    let name = PCWSTR(wide_name.as_ptr());
    let mut value_type = REG_VALUE_TYPE(0);
    let mut size = 0u32;
    // SAFETY: `name` is NUL-terminated and live; the first call only asks for
    // the required byte size and writes the type.
    let result = unsafe {
        RegQueryValueExW(
            key,
            name,
            None,
            Some(&mut value_type),
            None,
            Some(&mut size),
        )
    };
    if result != ERROR_SUCCESS || size == 0 || size > MAX_VALUE_BYTES {
        return None;
    }
    if value_type != REG_SZ && value_type != REG_EXPAND_SZ {
        return None;
    }
    let mut buffer = vec![0u8; size as usize];
    let mut actual = size;
    // SAFETY: `buffer` is writable for `size` bytes and the same value name
    // is queried; `actual` receives the copied byte count.
    let result = unsafe {
        RegQueryValueExW(
            key,
            name,
            None,
            Some(&mut value_type),
            Some(buffer.as_mut_ptr()),
            Some(&mut actual),
        )
    };
    if result != ERROR_SUCCESS || (value_type != REG_SZ && value_type != REG_EXPAND_SZ) {
        return None;
    }
    let usable = (actual as usize).min(buffer.len());
    let text = decode_registry_utf16(&buffer[..usable]);
    finalize_registry_value(
        text,
        value_type == REG_EXPAND_SZ,
        expand_environment_bounded,
    )
}

/// Read one DWORD-like flag value from an open uninstall subkey.
fn query_flag(key: HKEY, value_name: &str) -> bool {
    query_dword(key, value_name).is_some_and(|value| value != 0)
}

fn query_dword(key: HKEY, value_name: &str) -> Option<u32> {
    let wide_name = wide(value_name);
    let name = PCWSTR(wide_name.as_ptr());
    let mut value_type = REG_VALUE_TYPE(0);
    let mut size = 0u32;
    // SAFETY: `name` is NUL-terminated and live; the first call only asks for
    // the required byte size and writes the type.
    let result = unsafe {
        RegQueryValueExW(
            key,
            name,
            None,
            Some(&mut value_type),
            None,
            Some(&mut size),
        )
    };
    if result != ERROR_SUCCESS || value_type != REG_DWORD || size != 4 {
        return None;
    }
    let mut buffer = [0u8; 4];
    let mut actual = 0u32;
    // SAFETY: `buffer` is four writable bytes matching `size`.
    let result = unsafe {
        RegQueryValueExW(
            key,
            name,
            None,
            Some(&mut value_type),
            Some(buffer.as_mut_ptr()),
            Some(&mut actual),
        )
    };
    if result != ERROR_SUCCESS || value_type != REG_DWORD || actual != 4 {
        return None;
    }
    Some(u32::from_le_bytes(buffer))
}

/// Finalize one registry string value, expanding `REG_EXPAND_SZ` through the
/// bounded injectable expander and then trimming to the value cap.
fn finalize_registry_value<F>(text: String, expand: bool, expander: F) -> Option<String>
where
    F: FnOnce(&str) -> Option<String>,
{
    let text = if expand { expander(&text)? } else { text };
    let cleaned = clean_path(&text, MAX_VALUE_CHARS);
    (!cleaned.is_empty()).then_some(cleaned)
}

/// Expand one `REG_EXPAND_SZ` value with `ExpandEnvironmentStringsW`, bounded
/// to the value size cap. Returns `None` when the result exceeds the cap.
fn expand_environment_bounded(raw: &str) -> Option<String> {
    if !raw.contains('%') {
        return Some(raw.to_owned());
    }
    let source = wide(raw);
    let mut buffer = vec![0u16; MAX_VALUE_CHARS];
    // SAFETY: both buffers are valid for the call: `source` is NUL-terminated
    // UTF-16 and `buffer` is writable for its full length.
    let written = unsafe { ExpandEnvironmentStringsW(PCWSTR(source.as_ptr()), Some(&mut buffer)) };
    let units = usize::try_from(written).ok()?;
    if units == 0 || units > buffer.len() {
        return None;
    }
    let text = String::from_utf16_lossy(&buffer[..units - 1]);
    (!text.is_empty()).then_some(text)
}

/// Decode a NUL-terminated little-endian UTF-16 registry string.
fn decode_registry_utf16(bytes: &[u8]) -> String {
    let units = bytes.len() / 2;
    let mut buffer = Vec::with_capacity(units);
    for index in 0..units {
        let Some(pair) = bytes.get(index * 2..index * 2 + 2) else {
            break;
        };
        let unit = u16::from_le_bytes([pair[0], pair[1]]);
        if unit == 0 {
            break;
        }
        buffer.push(unit);
    }
    String::from_utf16_lossy(&buffer)
}

/// A NUL-terminated UTF-16 copy of `text`.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    fn clean_entry() -> UninstallEntry {
        UninstallEntry {
            registry_key: String::from(
                r"HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\Probe",
            ),
            display_name: String::from("Probe"),
            install_location: None,
            uninstall_string: None,
            display_icon: None,
            system_component: false,
            parent_key_name: None,
            no_remove: false,
            release_type: None,
            parent_display_name: None,
            windows_installer: false,
            product_code: None,
        }
    }

    #[test]
    fn registry_utf16_decoding_stops_at_nul_and_handles_trailing_bytes() {
        let mut bytes = Vec::new();
        for unit in "C:\\Apps\\Probe".encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        bytes.extend_from_slice(&0u16.to_le_bytes());
        bytes.extend_from_slice(&b"x"[..]);
        assert_eq!(decode_registry_utf16(&bytes), r"C:\Apps\Probe");
        assert_eq!(decode_registry_utf16(&[0, 0, b'A']), "");
    }

    #[test]
    fn reg_expand_sz_expands_through_the_bounded_expander() {
        let called = Cell::new(false);
        let expanded =
            finalize_registry_value(String::from("%SystemRoot%\\Apps\\Probe"), true, |raw| {
                called.set(true);
                assert_eq!(raw, "%SystemRoot%\\Apps\\Probe");
                Some(String::from(r"C:\Windows\Apps\Probe"))
            });
        assert!(called.get(), "REG_EXPAND_SZ asks the expander");
        assert_eq!(expanded.as_deref(), Some(r"C:\Windows\Apps\Probe"));

        let plain_called = Cell::new(false);
        let plain = finalize_registry_value(String::from("  C:\\Apps\\Plain  "), false, |_| {
            plain_called.set(true);
            None
        });
        assert!(!plain_called.get(), "REG_SZ never expands");
        assert_eq!(plain.as_deref(), Some(r"C:\Apps\Plain"));

        assert_eq!(
            finalize_registry_value(String::from("%MISSING%"), true, |_| None),
            None,
            "a refused expansion rejects the value"
        );
        let long = "a".repeat(MAX_VALUE_CHARS + 32);
        let bounded = finalize_registry_value(long, false, |_| None)
            .expect("overlong value is truncated, not kept whole");
        assert_eq!(bounded.chars().count(), MAX_VALUE_CHARS);
        assert_eq!(
            finalize_registry_value(String::from("   "), false, |_| None),
            None
        );
    }

    #[test]
    fn hidden_guards_cover_system_parent_noremove_release_and_parent_display() {
        assert!(!entry_is_hidden(&clean_entry()));
        let mut entry = clean_entry();
        entry.system_component = true;
        assert!(entry_is_hidden(&entry));
        let mut entry = clean_entry();
        entry.parent_key_name = Some(String::from("Parent"));
        assert!(entry_is_hidden(&entry));
        let mut entry = clean_entry();
        entry.parent_key_name = Some(String::from("   "));
        assert!(
            !entry_is_hidden(&entry),
            "blank parent value is not a parent"
        );
        let mut entry = clean_entry();
        entry.no_remove = true;
        assert!(entry_is_hidden(&entry));
        let mut entry = clean_entry();
        entry.parent_display_name = Some(String::from("Parent App"));
        assert!(entry_is_hidden(&entry));
        for release in ["Security Update", "Hotfix", "Update", "update rollup"] {
            let mut entry = clean_entry();
            entry.release_type = Some(String::from(release));
            assert!(entry_is_hidden(&entry), "{release} is hidden");
        }
        let mut entry = clean_entry();
        entry.release_type = Some(String::from("Major"));
        assert!(!entry_is_hidden(&entry));
    }

    #[test]
    fn registry_reader_never_names_the_quiet_uninstall_string_value() {
        let forbidden = ["Quiet", "UninstallString"].concat();
        let source = include_str!("uninstall.rs");
        assert!(
            !source.contains(&forbidden),
            "the reader never reads the quiet uninstall value"
        );
    }
}
