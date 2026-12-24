//! Program icon extraction at 128 px and 64 px and the per-thread COM guard.
//!
//! Enumeration resolves an [`IconSource`] from the app identity. The Shell
//! image factory renders that source at 128 spatial pixels for the running
//! roster, 64 spatial pixels for recent files and 64 spatial pixels for
//! installed catalog entries; the result is copied out of a 32-bit top-down
//! DIB into straight-alpha RGBA. Every call stays on the worker thread, and the
//! in-memory/disk caches live beside this module.

#![allow(unsafe_code)]

use std::ffi::c_void;
use std::mem::size_of;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits,
    GetObjectW, HBITMAP, HGDIOBJ, ReleaseDC,
};
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_ICONONLY,
};
use windows::core::HSTRING;

use super::IconImage;

/// The requested roster icon edge, in spatial pixels. 128 covers the 36 DIP
/// dock artwork up to ~355% scale (72 px at 200%, 108 px at 300%).
pub const ROSTER_ICON_PX: u32 = 128;
/// The requested catalog icon edge, in spatial pixels. Catalog entries are
/// drawn in 24-44 pt slots, so 64 px covers 150% and keeps 160 icons bounded.
pub const CATALOG_ICON_PX: u32 = 64;
/// The requested recent-file icon edge, in spatial pixels. Recommended rows
/// draw file icons at 24-28 DIP, so 64 px covers 200% with headroom.
pub const RECENT_ICON_PX: u32 = 64;
/// Guard against a malformed bitmap from a shell extension.
const MAX_ICON_EDGE: i32 = ROSTER_ICON_PX as i32;

/// Bound a requested icon edge to the supported `1..=128` spatial pixels.
fn bounded_icon_side(side: u32) -> Option<i32> {
    if side == 0 || side > MAX_ICON_EDGE as u32 {
        return None;
    }
    Some(side as i32)
}

/// A COINIT apartment held for the worker thread's lifetime.
///
/// A failed or already-initialised call still returns a guard: the reason is
/// ignored on purpose because a missing Shell property store degrades to a
/// process-path identity and a neutral glyph, never a panic.
pub(crate) struct ComGuard {
    /// Whether this guard owns the uninitialise call.
    uninit: bool,
}

impl ComGuard {
    /// Enter a single-threaded apartment for this thread.
    pub(crate) fn new() -> Self {
        // SAFETY: no reserved argument is passed; the call initialises COM for
        // the calling thread. S_FALSE and RPC_E_CHANGED_MODE both mean COM is
        // already available, so only S_OK owns the matching CoUninitialize.
        let result = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        Self {
            uninit: result.is_ok(),
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.uninit {
            // SAFETY: this guard owns the successful CoInitializeEx on this
            // thread and no other guard is alive for the same thread.
            unsafe { CoUninitialize() };
        }
    }
}

/// Where an app's icon comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum IconSource {
    /// A normal executable or file path.
    Path(PathBuf),
    /// A Shell parsing name, such as `shell:AppsFolder\\<AUMID>`.
    ParsingName(String),
    /// No source was resolvable; the view shows a neutral glyph.
    None,
}

impl IconSource {
    /// The cache key, stable per app identity.
    pub(crate) fn key(&self) -> String {
        match self {
            Self::Path(path) => path.to_string_lossy().to_lowercase(),
            Self::ParsingName(name) => name.to_lowercase(),
            Self::None => String::from("<none>"),
        }
    }

    /// A cheap stamp that changes when the source changes.
    ///
    /// Normal apps use the file's modification time; packaged apps use the
    /// current day, because their Shell item has no single file to stat.
    pub(crate) fn stamp(&self) -> u64 {
        match self {
            Self::Path(path) => std::fs::metadata(path)
                .and_then(|metadata| metadata.modified())
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |duration| duration.as_secs()),
            Self::ParsingName(_) => SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |duration| duration.as_secs() / 86_400),
            Self::None => 0,
        }
    }
}

/// Render an icon source as straight-alpha RGBA at `side` spatial pixels.
///
/// Returns `None` for a missing source, an out-of-range edge (zero or above
/// [`ROSTER_ICON_PX`]) or a Shell refusal; the view then draws its neutral glyph.
pub(crate) fn extract_sized(source: &IconSource, side: u32) -> Option<IconImage> {
    let side = bounded_icon_side(side)?;
    let parsing_name = match source {
        IconSource::Path(path) => path.to_string_lossy().to_string(),
        IconSource::ParsingName(name) => name.clone(),
        IconSource::None => return None,
    };
    let hstring = HSTRING::from(parsing_name);
    // SAFETY: `hstring` outlives the call, no bind context is needed, and the
    // requested interface is inferred from the local type.
    let factory: IShellItemImageFactory =
        unsafe { SHCreateItemFromParsingName(&hstring, None) }.ok()?;
    // SAFETY: the factory is live on this COM-initialised thread.
    let bitmap = unsafe { factory.GetImage(SIZE { cx: side, cy: side }, SIIGBF_ICONONLY) }.ok()?;
    let image = bitmap_to_rgba_sized(bitmap, side);
    // SAFETY: the bitmap came from the factory and is not used afterwards.
    let _ = unsafe { DeleteObject(HGDIOBJ(bitmap.0)) };
    image
}

/// Copy an HBITMAP into straight-alpha RGBA, clamped to `max_side` pixels.
///
/// The tray-overflow probe reuses this with its smaller 64 px icon bound.
pub(crate) fn bitmap_to_rgba_sized(bitmap: HBITMAP, max_side: i32) -> Option<IconImage> {
    let max_side = max_side.clamp(1, MAX_ICON_EDGE);
    let mut info = BITMAP::default();
    // SAFETY: `info` is writable and the handle is a live bitmap.
    if unsafe {
        GetObjectW(
            HGDIOBJ(bitmap.0),
            size_of::<BITMAP>() as i32,
            Some(&mut info as *mut BITMAP as *mut c_void),
        )
    } == 0
    {
        return None;
    }
    let width = info.bmWidth.clamp(1, max_side);
    let height = info.bmHeight.clamp(1, max_side);
    let pixels = (width as usize).checked_mul(height as usize)?;
    let mut buffer = vec![0u8; pixels.checked_mul(4)?];
    let mut bitmap_info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            // Negative height requests a top-down DIB.
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..BITMAPINFOHEADER::default()
        },
        ..BITMAPINFO::default()
    };
    // SAFETY: a desktop DC is only needed as a GDI reference; `GetDIBits` reads
    // the bitmap into the buffer sized above.
    let dc = unsafe { GetDC(None) };
    if dc.0.is_null() {
        return None;
    }
    // SAFETY: `dc`, `bitmap`, `buffer` and `bitmap_info` are valid for the call.
    let lines = unsafe {
        GetDIBits(
            dc,
            bitmap,
            0,
            height as u32,
            Some(buffer.as_mut_ptr() as *mut c_void),
            &mut bitmap_info,
            DIB_RGB_COLORS,
        )
    };
    // SAFETY: the DC came from GetDC and is released once.
    unsafe {
        ReleaseDC(None, dc);
    }
    if lines == 0 {
        return None;
    }
    let mut has_alpha = false;
    for pixel in buffer.as_chunks::<4>().0 {
        if pixel[3] != 0 {
            has_alpha = true;
            break;
        }
    }
    // BGRA -> RGBA. Some legacy icon bitmaps carry no alpha at all; in that
    // case black is treated as the transparent mask and everything else is
    // opaque. A Shell factory bitmap normally keeps real alpha.
    for pixel in buffer.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
        if !has_alpha {
            pixel[3] = if pixel[0] | pixel[1] | pixel[2] == 0 {
                0
            } else {
                255
            };
        }
    }
    IconImage::new(width as u32, height as u32, buffer)
}

/// Release a task-allocated string returned by the Shell property store.
pub(crate) fn free_shell_string(pointer: windows::core::PWSTR) {
    if !pointer.0.is_null() {
        // SAFETY: `pointer` came from a Windows API that allocates with
        // CoTaskMemAlloc, and ownership is transferred exactly once here.
        unsafe { CoTaskMemFree(Some(pointer.0 as *const c_void)) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requested_icon_sides_are_bounded_to_the_extraction_edge() {
        assert_eq!(ROSTER_ICON_PX, 128);
        assert_eq!(CATALOG_ICON_PX, 64);
        assert_eq!(RECENT_ICON_PX, 64);
        assert_eq!(bounded_icon_side(CATALOG_ICON_PX), Some(64));
        assert_eq!(bounded_icon_side(RECENT_ICON_PX), Some(64));
        assert_eq!(bounded_icon_side(ROSTER_ICON_PX), Some(128));
        assert_eq!(bounded_icon_side(1), Some(1));
        assert_eq!(bounded_icon_side(0), None);
        assert_eq!(bounded_icon_side(ROSTER_ICON_PX + 1), None);
        assert_eq!(bounded_icon_side(u32::MAX), None);
    }

    #[test]
    fn missing_sources_and_invalid_sides_skip_the_shell() {
        assert!(extract_sized(&IconSource::None, CATALOG_ICON_PX).is_none());
        assert!(extract_sized(&IconSource::None, RECENT_ICON_PX).is_none());
        assert!(extract_sized(&IconSource::None, ROSTER_ICON_PX).is_none());
        assert!(
            extract_sized(&IconSource::Path(PathBuf::from(r"C:\missing\none.exe")), 0).is_none(),
            "an invalid side never reaches the Shell image factory"
        );
        assert!(extract_sized(&IconSource::None, ROSTER_ICON_PX + 1).is_none());
    }
}
