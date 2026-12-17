//! Bounded publisher/version metadata for app launcher paths.
//!
//! Production reads the Windows version resource through the `windows` crate;
//! tests use the injected [`VersionInfoBackend`] seam and never touch real
//! files. Every failure maps to `None` fields.

#![allow(unsafe_code)]

use std::ffi::c_void;
use std::path::Path;

use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::core::PCWSTR;

use super::sanitize::clean_text;
use super::types::CatalogLauncher;

/// Longest publisher string kept, in characters.
pub const MAX_PUBLISHER_CHARS: usize = 120;
/// Longest version string kept, in characters.
pub const MAX_VERSION_CHARS: usize = 64;
/// Largest version resource block read, in bytes.
const MAX_VERSION_INFO_BYTES: u32 = 64 * 1024;
/// Longest launcher path passed to the version API, in characters.
const MAX_VERSION_PATH_CHARS: usize = 4096;
/// Longest single version string read, in UTF-16 code units.
const MAX_VERSION_STRING_CHARS: usize = 512;
/// Default US English Unicode translation pair.
const DEFAULT_TRANSLATION: (u16, u16) = (0x0409, 0x04b0);

/// Raw version strings extracted from one file's version resource.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RawVersionInfo {
    /// `CompanyName`, when present.
    pub company_name: Option<String>,
    /// `ProductVersion`, when present.
    pub product_version: Option<String>,
    /// `FileVersion`, when present.
    pub file_version: Option<String>,
}

/// Sanitized metadata attached to an app record.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppMetadata {
    /// Sanitized publisher, when present.
    pub publisher: Option<String>,
    /// Sanitized version (`ProductVersion` preferred over `FileVersion`).
    pub version: Option<String>,
}

/// Injectable version-info reader used by the resolver.
pub trait VersionInfoBackend: Send + Sync {
    /// Read the raw version strings for `path`, or `None` on any failure.
    fn read_version_info(&self, path: &Path) -> Option<RawVersionInfo>;
}

/// Production backend using the Windows version API.
#[derive(Clone, Copy, Debug, Default)]
pub struct WindowsVersionInfo;

impl VersionInfoBackend for WindowsVersionInfo {
    fn read_version_info(&self, path: &Path) -> Option<RawVersionInfo> {
        read_windows_version_info(path)
    }
}

/// The path whose version resource describes `launcher`, when it has one.
#[must_use]
pub fn metadata_path(launcher: &CatalogLauncher) -> Option<&Path> {
    match launcher {
        CatalogLauncher::Exe(path) | CatalogLauncher::Shortcut(path) => Some(path.as_path()),
        CatalogLauncher::Aumid(_) => None,
    }
}

/// Resolve publisher/version for `launcher` through `backend`.
#[must_use]
pub fn resolve_app_metadata(
    launcher: &CatalogLauncher,
    backend: &dyn VersionInfoBackend,
) -> AppMetadata {
    let Some(path) = metadata_path(launcher) else {
        return AppMetadata::default();
    };
    backend
        .read_version_info(path)
        .map(|raw| metadata_from_raw(&raw))
        .unwrap_or_default()
}

/// Convert raw version strings into bounded, control-free metadata.
#[must_use]
pub fn metadata_from_raw(raw: &RawVersionInfo) -> AppMetadata {
    let publisher = raw
        .company_name
        .as_deref()
        .and_then(|value| non_empty_clean(value, MAX_PUBLISHER_CHARS));
    let product = raw
        .product_version
        .as_deref()
        .and_then(|value| non_empty_clean(value, MAX_VERSION_CHARS));
    let file = raw
        .file_version
        .as_deref()
        .and_then(|value| non_empty_clean(value, MAX_VERSION_CHARS));
    AppMetadata {
        publisher,
        version: product.or(file),
    }
}

fn non_empty_clean(raw: &str, max_chars: usize) -> Option<String> {
    let cleaned = clean_text(raw, max_chars);
    (!cleaned.is_empty()).then_some(cleaned)
}

fn read_windows_version_info(path: &Path) -> Option<RawVersionInfo> {
    let path_text = path.to_string_lossy();
    if path_text.trim().is_empty() || path_text.chars().count() > MAX_VERSION_PATH_CHARS {
        return None;
    }
    let wide: Vec<u16> = path_text.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: `wide` is a null-terminated UTF-16 buffer; the sizing call only
    // reads it and writes no buffer.
    let size = unsafe { GetFileVersionInfoSizeW(PCWSTR(wide.as_ptr()), None) };
    if size == 0 || size > MAX_VERSION_INFO_BYTES {
        return None;
    }
    let mut buffer = vec![0u8; size as usize];
    // SAFETY: `buffer` has `size` writable bytes and the API writes at most
    // that many bytes for the same path.
    let loaded = unsafe {
        GetFileVersionInfoW(
            PCWSTR(wide.as_ptr()),
            Some(0),
            size,
            buffer.as_mut_ptr().cast::<c_void>(),
        )
    };
    loaded.ok()?;
    let (language, code_page) = query_translation(&buffer).unwrap_or(DEFAULT_TRANSLATION);
    let company_name = query_version_string(&buffer, language, code_page, "CompanyName");
    let product_version = query_version_string(&buffer, language, code_page, "ProductVersion");
    let file_version = query_version_string(&buffer, language, code_page, "FileVersion");
    if company_name.is_none() && product_version.is_none() && file_version.is_none() {
        return None;
    }
    Some(RawVersionInfo {
        company_name,
        product_version,
        file_version,
    })
}

fn query_translation(buffer: &[u8]) -> Option<(u16, u16)> {
    let sub_block: Vec<u16> = "\\VarFileInfo\\Translation\0".encode_utf16().collect();
    let mut pointer: *mut c_void = std::ptr::null_mut();
    let mut length: u32 = 0;
    // SAFETY: `buffer` is a valid version block for its lifetime; `sub_block`
    // is null-terminated; the API writes a pointer/length into the block.
    let ok = unsafe {
        VerQueryValueW(
            buffer.as_ptr().cast::<c_void>(),
            PCWSTR(sub_block.as_ptr()),
            &mut pointer,
            &mut length,
        )
    };
    if !ok.as_bool() || pointer.is_null() || length < 4 {
        return None;
    }
    let mut bytes = [0u8; 4];
    // SAFETY: the API reported at least four readable bytes at `pointer`.
    unsafe { std::ptr::copy_nonoverlapping(pointer.cast::<u8>(), bytes.as_mut_ptr(), 4) };
    Some((
        u16::from_le_bytes([bytes[0], bytes[1]]),
        u16::from_le_bytes([bytes[2], bytes[3]]),
    ))
}

fn query_version_string(buffer: &[u8], language: u16, code_page: u16, key: &str) -> Option<String> {
    let sub_block: Vec<u16> = format!("\\StringFileInfo\\{language:04x}{code_page:04x}\\{key}\0")
        .encode_utf16()
        .collect();
    let mut pointer: *mut c_void = std::ptr::null_mut();
    let mut length: u32 = 0;
    // SAFETY: `buffer` is a valid version block; `sub_block` is null-terminated.
    let ok = unsafe {
        VerQueryValueW(
            buffer.as_ptr().cast::<c_void>(),
            PCWSTR(sub_block.as_ptr()),
            &mut pointer,
            &mut length,
        )
    };
    if !ok.as_bool() || pointer.is_null() || length == 0 {
        return None;
    }
    let chars = (length as usize).min(MAX_VERSION_STRING_CHARS);
    let mut units = Vec::with_capacity(chars);
    for index in 0..chars {
        // SAFETY: the API reported `length` UTF-16 characters at `pointer`
        // inside the version block; we read at most `chars` of them.
        let unit = unsafe { std::ptr::read_unaligned(pointer.cast::<u16>().add(index)) };
        if unit == 0 {
            break;
        }
        units.push(unit);
    }
    let text = String::from_utf16_lossy(&units);
    (!text.trim().is_empty()).then_some(text)
}

#[cfg(test)]
#[path = "meta_tests.rs"]
mod tests;
