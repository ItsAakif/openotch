//! Read-only uninstall registry enumeration for the action planner.
//!
//! The live backend reads `Uninstall` keys from the per-user and machine hives
//! in both 32-bit and 64-bit views. Nothing is written, no environment strings
//! are expanded and no uninstaller is launched here; values are returned as
//! bounded plain data for conservative matching in the planner.

#![allow(unsafe_code)]

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY,
    REG_EXPAND_SZ, REG_SAM_FLAGS, REG_SZ, REG_VALUE_TYPE, RegCloseKey, RegEnumKeyExW,
    RegOpenKeyExW, RegQueryValueExW,
};
use windows::core::{PCWSTR, PWSTR};

use super::UninstallEntry;

/// Uninstall registry key below each hive and view.
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
/// Most uninstall subkeys visited in one view.
const MAX_SUBKEYS_PER_VIEW: u32 = 2048;
/// Most registry entries returned across all hives and views.
const MAX_UNINSTALL_ENTRIES: usize = 2048;
/// Longest registry key name read, in UTF-16 units.
const MAX_KEY_NAME_CHARS: usize = 256;
/// Largest registry string value read, in bytes.
const MAX_VALUE_BYTES: u32 = 8192;
/// Value names read from each uninstall subkey.
const VALUE_DISPLAY_NAME: &str = "DisplayName";
const VALUE_INSTALL_LOCATION: &str = "InstallLocation";
const VALUE_UNINSTALL_STRING: &str = "UninstallString";
const VALUE_DISPLAY_ICON: &str = "DisplayIcon";

/// Read every uninstall registry entry from the current user and machine
/// hives in both 32-bit and 64-bit views.
///
/// Any view that cannot be opened is skipped; the result is bounded and
/// contains partial data when one view fails. The caller matches entries
/// conservatively and never executes an unmatched string.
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
        let display_name = query_string(child.0, VALUE_DISPLAY_NAME);
        let install_location = query_string(child.0, VALUE_INSTALL_LOCATION);
        let uninstall_string = query_string(child.0, VALUE_UNINSTALL_STRING);
        let display_icon = query_string(child.0, VALUE_DISPLAY_ICON);
        if display_name.is_none()
            && install_location.is_none()
            && uninstall_string.is_none()
            && display_icon.is_none()
        {
            continue;
        }
        out.push(UninstallEntry {
            registry_key: format!("{label}\\{UNINSTALL_KEY}\\{name}"),
            display_name: display_name.unwrap_or_default(),
            install_location,
            uninstall_string,
            display_icon,
        });
    }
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
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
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
    use super::*;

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
}
