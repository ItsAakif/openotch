//! Desktop wallpaper stills: folder listing, bounded RGBA thumbnails and
//! setting the desktop background with a fit mode.
//!
//! Windows calls sit behind `cfg(target_os = "windows")`; the pure helpers
//! (`fit_within`, `bgra_to_rgba`, extension and attribute filters) compile
//! everywhere and are unit-tested. Thumbnails decode with WIC on the caller's
//! thread; setting a wallpaper writes the current user's desktop registry
//! values and calls `SystemParametersInfoW`, so neither needs administrator
//! rights. The live Windows decode and set paths are not exercised by the
//! unit tests.
#![allow(unsafe_code)]

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

/// Largest number of images [`list_images`] returns, whatever limit is asked.
pub const MAX_IMAGE_LIMIT: usize = 64;

/// Smallest thumbnail edge accepted by [`thumbnail`], in pixels.
pub const MIN_THUMBNAIL_EDGE: u32 = 16;

/// Largest thumbnail edge accepted by [`thumbnail`], in pixels.
pub const MAX_THUMBNAIL_EDGE: u32 = 512;

/// Largest source-side dimension [`thumbnail`] decodes; larger images fail.
pub const MAX_SOURCE_EDGE: u32 = 16_384;

/// Image filename extensions accepted as wallpaper stills.
const WALLPAPER_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "bmp", "webp", "gif"];

/// Win32 file attributes that exclude an entry: hidden (`0x2`), system
/// (`0x4`) and reparse point (`0x400`).
const SKIPPED_ATTRIBUTES: u32 = 0x2 | 0x4 | 0x400;

/// One still image file found in a wallpaper folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WallpaperImage {
    /// Full path to the image file.
    pub path: PathBuf,
    /// File name including the extension.
    pub name: String,
}

/// A decoded, downscaled thumbnail in straight-alpha RGBA8.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thumbnail {
    /// Thumbnail width in pixels.
    pub width: u32,
    /// Thumbnail height in pixels.
    pub height: u32,
    /// Row-major RGBA8 pixels, `width * height * 4` bytes, top row first.
    pub rgba: Vec<u8>,
}

/// How the desktop scales the wallpaper image.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WallpaperFit {
    /// Crop to fill the desktop (Windows style 10).
    Fill,
    /// Show the whole image with letterbox bars (style 6).
    Fit,
    /// Stretch to the desktop aspect (style 2).
    Stretch,
    /// Centre at native size (style 0).
    Center,
    /// Span across all monitors as one image (style 22).
    Span,
}

impl WallpaperFit {
    /// The `WallpaperStyle` and `TileWallpaper` registry strings.
    fn registry_values(self) -> (&'static str, &'static str) {
        match self {
            Self::Fill => ("10", "0"),
            Self::Fit => ("6", "0"),
            Self::Stretch => ("2", "0"),
            Self::Center => ("0", "0"),
            Self::Span => ("22", "0"),
        }
    }
}

/// Why a wallpaper operation could not run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WallpaperError {
    /// The wallpaper APIs are only available on Windows.
    Unavailable,
    /// A file or folder could not be read; the payload is the OS message.
    Io {
        /// Path that could not be read.
        path: PathBuf,
        /// OS error text.
        message: String,
    },
    /// The path is not an existing regular file.
    NotFound(PathBuf),
    /// The file extension is not a supported still image format.
    UnsupportedFormat(PathBuf),
    /// The source image exceeds the per-side decode bound.
    TooLarge {
        /// Source width in pixels.
        width: u32,
        /// Source height in pixels.
        height: u32,
    },
    /// The image could not be decoded, scaled or converted.
    Decode(String),
    /// A desktop registry value could not be opened or written.
    Registry {
        /// Win32 call that failed.
        call: &'static str,
        /// Win32 error code.
        code: u32,
    },
    /// `SystemParametersInfoW` failed.
    SystemParameters {
        /// Win32 call that failed.
        call: &'static str,
        /// Win32 error code.
        code: u32,
    },
}

impl fmt::Display for WallpaperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable => f.write_str("wallpaper is only available on Windows"),
            Self::Io { path, message } => {
                write!(f, "could not read {}: {message}", path.display())
            }
            Self::NotFound(path) => write!(f, "image file not found: {}", path.display()),
            Self::UnsupportedFormat(path) => {
                write!(f, "unsupported wallpaper format: {}", path.display())
            }
            Self::TooLarge { width, height } => {
                write!(f, "image is too large to decode ({width} x {height})")
            }
            Self::Decode(reason) => write!(f, "image could not be decoded: {reason}"),
            Self::Registry { call, code } => {
                write!(
                    f,
                    "{call} failed while writing the wallpaper fit (OS error {code})"
                )
            }
            Self::SystemParameters { call, code } => write!(f, "{call} failed (OS error {code})"),
        }
    }
}

impl std::error::Error for WallpaperError {}

/// List still images in `folder`, non-recursively.
///
/// Only regular files with a supported extension are returned; hidden,
/// system and reparse-point entries are skipped. The result is sorted
/// case-insensitively by file name and capped at `limit` clamped to
/// [`MAX_IMAGE_LIMIT`].
///
/// # Errors
///
/// Returns [`WallpaperError::Io`] when the folder cannot be read.
pub fn list_images(folder: &Path, limit: usize) -> Result<Vec<WallpaperImage>, WallpaperError> {
    let cap = limit.min(MAX_IMAGE_LIMIT);
    let entries = fs::read_dir(folder).map_err(|error| WallpaperError::Io {
        path: folder.to_path_buf(),
        message: error.to_string(),
    })?;
    if cap == 0 {
        return Ok(Vec::new());
    }
    let mut images = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| WallpaperError::Io {
            path: folder.to_path_buf(),
            message: error.to_string(),
        })?;
        let path = entry.path();
        // An entry whose metadata cannot be read (for example a broken link)
        // is skipped instead of failing the whole folder.
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if !metadata.file_type().is_file()
            || is_skipped_attributes(file_attributes(&metadata))
            || !is_supported_image(&path)
        {
            continue;
        }
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        images.push(WallpaperImage { path, name });
    }
    images.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.name.cmp(&b.name))
    });
    images.truncate(cap);
    Ok(images)
}

/// Fit `src_w` by `src_h` inside a square of `max_edge`, preserving aspect.
///
/// Images already within the bound are returned unchanged (no upscaling). A
/// zero source dimension or zero bound yields `(0, 0)`; the short edge rounds
/// to the nearest pixel and never drops below one.
#[must_use]
pub fn fit_within(src_w: u32, src_h: u32, max_edge: u32) -> (u32, u32) {
    if src_w == 0 || src_h == 0 || max_edge == 0 {
        return (0, 0);
    }
    if src_w.max(src_h) <= max_edge {
        return (src_w, src_h);
    }
    if src_w >= src_h {
        (max_edge, scale_short_edge(src_h, max_edge, src_w))
    } else {
        (scale_short_edge(src_w, max_edge, src_h), max_edge)
    }
}

/// Scale the short edge so the long edge lands on `max_edge`.
fn scale_short_edge(short: u32, max_edge: u32, long: u32) -> u32 {
    let rounded = (u64::from(short) * u64::from(max_edge) + u64::from(long) / 2) / u64::from(long);
    u32::try_from(rounded).map_or(1, |value| value.clamp(1, max_edge))
}

/// Decode `path` and downscale it to fit `max_edge` on its longest side.
///
/// `max_edge` is clamped to [`MIN_THUMBNAIL_EDGE`]..=[`MAX_THUMBNAIL_EDGE`].
/// The aspect ratio is preserved, sources wider or taller than
/// [`MAX_SOURCE_EDGE`] are rejected, and the result is opaque straight-alpha
/// RGBA8. Call it from a worker thread, not the UI thread.
///
/// # Errors
///
/// Returns [`WallpaperError::NotFound`] or [`WallpaperError::UnsupportedFormat`]
/// before decoding, [`WallpaperError::TooLarge`] for oversized sources,
/// [`WallpaperError::Decode`] when WIC refuses the image, and
/// [`WallpaperError::Unavailable`] on non-Windows targets.
pub fn thumbnail(path: &Path, max_edge: u32) -> Result<Thumbnail, WallpaperError> {
    #[cfg(target_os = "windows")]
    {
        sys::thumbnail(path, max_edge)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (path, max_edge);
        Err(WallpaperError::Unavailable)
    }
}

/// Write the current user's wallpaper fit mode to the desktop registry.
///
/// Sets `HKCU\\Control Panel\\Desktop` `WallpaperStyle` and `TileWallpaper`
/// to the values Windows uses for `fit`. No administrator rights are needed.
///
/// # Errors
///
/// Returns [`WallpaperError::Registry`] with the Win32 code when the key
/// cannot be opened or a value cannot be written, and
/// [`WallpaperError::Unavailable`] on non-Windows targets.
pub fn apply_fit(fit: WallpaperFit) -> Result<(), WallpaperError> {
    #[cfg(target_os = "windows")]
    {
        sys::apply_fit(fit)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = fit;
        Err(WallpaperError::Unavailable)
    }
}

/// Set the desktop wallpaper to `path` using `fit`.
///
/// Validates that the file exists with a supported extension, writes the fit
/// registry values, then calls `SystemParametersInfoW(SPI_SETDESKWALLPAPER)`
/// with `SPIF_UPDATEINIFILE | SPIF_SENDCHANGE`. Call it from a worker thread,
/// not the UI thread.
///
/// # Errors
///
/// Returns [`WallpaperError::NotFound`] or [`WallpaperError::UnsupportedFormat`]
/// when the path is not a supported image, [`WallpaperError::Registry`] when
/// the fit cannot be written, [`WallpaperError::SystemParameters`] when
/// Windows rejects the change, and [`WallpaperError::Unavailable`] on
/// non-Windows targets.
pub fn set_wallpaper(path: &Path, fit: WallpaperFit) -> Result<(), WallpaperError> {
    #[cfg(target_os = "windows")]
    {
        sys::set_wallpaper(path, fit)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (path, fit);
        Err(WallpaperError::Unavailable)
    }
}

/// Read the current desktop wallpaper path, if Windows reports one.
#[must_use]
pub fn current() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        sys::current()
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

/// Whether `path` has one of the supported wallpaper extensions.
fn is_supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(std::ffi::OsStr::to_str)
        .is_some_and(|extension| {
            WALLPAPER_EXTENSIONS
                .iter()
                .any(|allowed| extension.eq_ignore_ascii_case(allowed))
        })
}

/// Whether the Win32 file attribute bits mark an entry as skipped.
fn is_skipped_attributes(attributes: u32) -> bool {
    attributes & SKIPPED_ATTRIBUTES != 0
}

/// Read the Win32 file attribute bits, or zero on other targets.
fn file_attributes(metadata: &fs::Metadata) -> u32 {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes()
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = metadata;
        0
    }
}

/// Reject a path that is not an existing regular file with a supported suffix.
fn validate_image_path(path: &Path) -> Result<(), WallpaperError> {
    if !path.is_file() {
        return Err(WallpaperError::NotFound(path.to_path_buf()));
    }
    if !is_supported_image(path) {
        return Err(WallpaperError::UnsupportedFormat(path.to_path_buf()));
    }
    Ok(())
}

/// Convert 32-bit BGRA pixels to opaque RGBA in place; alpha is ignored.
fn bgra_to_rgba(pixels: &mut [u8]) {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
        pixel[3] = 0xFF;
    }
}

#[cfg(target_os = "windows")]
mod sys {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Path, PathBuf};

    use windows::Win32::Foundation::{
        ERROR_SUCCESS, GENERIC_READ, GetLastError, RPC_E_CHANGED_MODE,
    };
    use windows::Win32::Graphics::Imaging::{
        CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGRA, IWICImagingFactory, IWICPalette,
        WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom,
        WICDecodeMetadataCacheOnDemand, WICRect,
    };
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
        CoUninitialize,
    };
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegOpenKeyExW, RegSetValueExW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_GETDESKWALLPAPER, SPI_SETDESKWALLPAPER, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE,
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };
    use windows::core::{HSTRING, IUnknown, PCWSTR};

    use super::{
        MAX_SOURCE_EDGE, MAX_THUMBNAIL_EDGE, MIN_THUMBNAIL_EDGE, Thumbnail, WallpaperError,
        WallpaperFit, bgra_to_rgba, fit_within, validate_image_path,
    };

    /// Desktop registry key that stores the wallpaper fit values.
    const DESKTOP_KEY: &str = r"Control Panel\Desktop";

    /// Buffer size in UTF-16 code units for [`current`].
    const CURRENT_WALLPAPER_CHARS: u32 = 32_768;

    /// Realise a thumbnail through the WIC decoder, converter and scaler.
    pub(super) fn thumbnail(path: &Path, max_edge: u32) -> Result<Thumbnail, WallpaperError> {
        validate_image_path(path)?;
        let max_edge = max_edge.clamp(MIN_THUMBNAIL_EDGE, MAX_THUMBNAIL_EDGE);
        let absolute = absolute_path(path)?;
        let wide = wide_path(&absolute);
        let _com = ComGuard::init()?;

        // SAFETY: COM is initialised on this thread by `_com`. The class id is
        // a constant, no outer object is needed, and the requested interface
        // is fixed by the local type.
        let factory: IWICImagingFactory = unsafe {
            CoCreateInstance(
                &CLSID_WICImagingFactory,
                None::<&IUnknown>,
                CLSCTX_INPROC_SERVER,
            )
        }
        .map_err(|error| {
            WallpaperError::Decode(format!("WIC factory unavailable: {}", error.message()))
        })?;

        // SAFETY: `wide` is a NUL-terminated UTF-16 path that outlives the
        // call, `None` selects no vendor filter, and `GENERIC_READ` opens the
        // file read-only. The decoder keeps its own reference to the file.
        let decoder = unsafe {
            factory.CreateDecoderFromFilename(
                PCWSTR(wide.as_ptr()),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )
        }
        .map_err(|error| {
            WallpaperError::Decode(format!("image header rejected: {}", error.message()))
        })?;

        // SAFETY: `decoder` is live; frame 0 is the primary still frame and
        // WIC returns an error when the image has no frame.
        let frame = unsafe { decoder.GetFrame(0) }.map_err(|error| {
            WallpaperError::Decode(format!("first frame unavailable: {}", error.message()))
        })?;

        let mut src_w = 0u32;
        let mut src_h = 0u32;
        // SAFETY: `frame` is live and both out-pointers reference writable
        // locals that live for the whole call.
        unsafe { frame.GetSize(&raw mut src_w, &raw mut src_h) }.map_err(|error| {
            WallpaperError::Decode(format!("image size unavailable: {}", error.message()))
        })?;

        if src_w == 0 || src_h == 0 {
            return Err(WallpaperError::Decode(String::from(
                "image has a zero dimension",
            )));
        }
        if src_w > MAX_SOURCE_EDGE || src_h > MAX_SOURCE_EDGE {
            return Err(WallpaperError::TooLarge {
                width: src_w,
                height: src_h,
            });
        }

        let (dst_w, dst_h) = fit_within(src_w, src_h, max_edge);

        // SAFETY: `factory` is a live WIC imaging factory created above.
        let converter = unsafe { factory.CreateFormatConverter() }.map_err(|error| {
            WallpaperError::Decode(format!("format converter unavailable: {}", error.message()))
        })?;
        // SAFETY: `frame` derefs to a live `IWICBitmapSource`, the target
        // pixel format is a static GUID, and BGRA needs no palette.
        unsafe {
            converter.Initialize(
                &frame,
                &GUID_WICPixelFormat32bppBGRA,
                WICBitmapDitherTypeNone,
                None::<&IWICPalette>,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
        }
        .map_err(|error| {
            WallpaperError::Decode(format!(
                "pixel format conversion failed: {}",
                error.message()
            ))
        })?;

        // SAFETY: `factory` is a live WIC imaging factory created above.
        let scaler = unsafe { factory.CreateBitmapScaler() }.map_err(|error| {
            WallpaperError::Decode(format!("bitmap scaler unavailable: {}", error.message()))
        })?;
        // SAFETY: `converter` derefs to a live 32bpp BGRA source and the
        // destination size is the aspect-preserved fit within 512 px.
        unsafe { scaler.Initialize(&converter, dst_w, dst_h, WICBitmapInterpolationModeFant) }
            .map_err(|error| {
                WallpaperError::Decode(format!("image scaling failed: {}", error.message()))
            })?;

        let stride = dst_w
            .checked_mul(4)
            .ok_or_else(|| WallpaperError::Decode(String::from("thumbnail row too wide")))?;
        let len = (stride as usize)
            .checked_mul(dst_h as usize)
            .ok_or_else(|| WallpaperError::Decode(String::from("thumbnail buffer too large")))?;
        let mut pixels = vec![0u8; len];
        let rect_w = i32::try_from(dst_w)
            .map_err(|_| WallpaperError::Decode(String::from("thumbnail width out of range")))?;
        let rect_h = i32::try_from(dst_h)
            .map_err(|_| WallpaperError::Decode(String::from("thumbnail height out of range")))?;
        let rect = WICRect {
            X: 0,
            Y: 0,
            Width: rect_w,
            Height: rect_h,
        };
        // SAFETY: `rect` covers the whole scaled bitmap, `stride` is the row
        // pitch of `pixels` (`dst_w * 4`), and `pixels` is writable for
        // `len` bytes.
        unsafe { scaler.CopyPixels(&raw const rect, stride, &mut pixels) }.map_err(|error| {
            WallpaperError::Decode(format!("pixel copy failed: {}", error.message()))
        })?;
        bgra_to_rgba(&mut pixels);
        Ok(Thumbnail {
            width: dst_w,
            height: dst_h,
            rgba: pixels,
        })
    }

    /// Write the fit registry values for `fit`.
    pub(super) fn apply_fit(fit: WallpaperFit) -> Result<(), WallpaperError> {
        let (style, tile) = fit.registry_values();
        let key = open_desktop_key()?;
        let outcome = write_string(key, "WallpaperStyle", style)
            .and_then(|()| write_string(key, "TileWallpaper", tile));
        // SAFETY: `key` was opened by `open_desktop_key` and is closed exactly
        // once here; a close failure leaves the values written and the OS
        // reclaims the handle at process exit.
        let _ = unsafe { RegCloseKey(key) };
        outcome
    }

    /// Validate the image, write the fit and ask Windows to switch the desktop.
    pub(super) fn set_wallpaper(path: &Path, fit: WallpaperFit) -> Result<(), WallpaperError> {
        validate_image_path(path)?;
        apply_fit(fit)?;
        let absolute = absolute_path(path)?;
        let wide = wide_path(&absolute);
        // SAFETY: `wide` is a NUL-terminated UTF-16 path that outlives the
        // call; the system reads it synchronously. `SPIF_UPDATEINIFILE`
        // persists the change and `SPIF_SENDCHANGE` broadcasts it.
        let result = unsafe {
            SystemParametersInfoW(
                SPI_SETDESKWALLPAPER,
                0,
                Some(wide.as_ptr().cast_mut().cast::<c_void>()),
                SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
            )
        };
        if result.is_ok() {
            Ok(())
        } else {
            // SAFETY: `GetLastError` reads the calling thread's last error,
            // which the failed `SystemParametersInfoW` call set.
            let code = unsafe { GetLastError() }.0;
            Err(WallpaperError::SystemParameters {
                call: "SystemParametersInfoW",
                code,
            })
        }
    }

    /// Read the current desktop wallpaper path into a bounded buffer.
    pub(super) fn current() -> Option<PathBuf> {
        let mut buffer = vec![0u16; CURRENT_WALLPAPER_CHARS as usize];
        // SAFETY: `buffer` is writable for `CURRENT_WALLPAPER_CHARS` UTF-16
        // code units and the call writes at most that many, NUL-terminated.
        let result = unsafe {
            SystemParametersInfoW(
                SPI_GETDESKWALLPAPER,
                CURRENT_WALLPAPER_CHARS,
                Some(buffer.as_mut_ptr().cast::<c_void>()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        };
        result.ok()?;
        let end = buffer
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(buffer.len());
        if end == 0 {
            return None;
        }
        Some(PathBuf::from(String::from_utf16_lossy(&buffer[..end])))
    }

    /// Open `HKCU\\Control Panel\\Desktop` for writing.
    fn open_desktop_key() -> Result<HKEY, WallpaperError> {
        let subkey = HSTRING::from(DESKTOP_KEY);
        let mut key = HKEY(std::ptr::null_mut());
        // SAFETY: `subkey` is a live NUL-terminated string, `key` is a
        // writable out-parameter, and `HKEY_CURRENT_USER` is a predefined
        // root that this process must not close. `KEY_SET_VALUE` is the only
        // access the writes need.
        let result =
            unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &subkey, None, KEY_SET_VALUE, &mut key) };
        if result == ERROR_SUCCESS {
            Ok(key)
        } else {
            Err(WallpaperError::Registry {
                call: "RegOpenKeyExW",
                code: result.0,
            })
        }
    }

    /// Write one `REG_SZ` value under an open desktop key.
    fn write_string(key: HKEY, name: &str, value: &str) -> Result<(), WallpaperError> {
        let name = HSTRING::from(name);
        let data = wide_bytes(value);
        // SAFETY: `key` is a live open key with `KEY_SET_VALUE`, `name` is a
        // live NUL-terminated string, and `data` holds the UTF-16 value plus
        // its NUL.
        let result = unsafe { RegSetValueExW(key, &name, None, REG_SZ, Some(data.as_slice())) };
        if result == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(WallpaperError::Registry {
                call: "RegSetValueExW",
                code: result.0,
            })
        }
    }

    /// Encode a string as little-endian UTF-16 with a trailing NUL, in bytes.
    fn wide_bytes(text: &str) -> Vec<u8> {
        text.encode_utf16()
            .chain(std::iter::once(0))
            .flat_map(u16::to_le_bytes)
            .collect()
    }

    /// Make a path absolute without adding an extended-length prefix.
    fn absolute_path(path: &Path) -> Result<PathBuf, WallpaperError> {
        std::path::absolute(path).map_err(|error| WallpaperError::Io {
            path: path.to_path_buf(),
            message: error.to_string(),
        })
    }

    /// Encode a path as NUL-terminated UTF-16 for Win32 calls.
    fn wide_path(path: &Path) -> Vec<u16> {
        path.as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    /// A COM apartment held for one WIC call.
    struct ComGuard {
        /// Whether this guard owns the matching `CoUninitialize`.
        uninit: bool,
    }

    impl ComGuard {
        /// Initialise the multithreaded apartment, or accept an existing one.
        fn init() -> Result<Self, WallpaperError> {
            // SAFETY: no reserved argument is passed and the call initialises
            // COM for the calling thread; success is balanced in `Drop`.
            let result = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            if result.is_ok() {
                Ok(Self { uninit: true })
            } else if result == RPC_E_CHANGED_MODE {
                // COM is already initialised in another mode on this thread;
                // it is usable and this guard must not uninitialise.
                Ok(Self { uninit: false })
            } else {
                Err(WallpaperError::Decode(format!(
                    "COM initialisation failed: {}",
                    result.message()
                )))
            }
        }
    }

    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.uninit {
                // SAFETY: this guard owns the successful `CoInitializeEx` on
                // this thread, so the matching call runs exactly once.
                unsafe {
                    CoUninitialize();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Temporary folder removed when the test ends.
    struct Scratch {
        path: PathBuf,
    }

    impl Scratch {
        fn new(label: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("openotch-wallpaper-{}-{label}", std::process::id()));
            // Best effort: clear a directory left behind by an aborted run.
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("create scratch directory");
            Self { path }
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            // Best effort: a failed cleanup only leaves files in the temp dir.
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    #[cfg(target_os = "windows")]
    fn mark_hidden(path: &Path) {
        use std::os::windows::ffi::OsStrExt;
        use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_HIDDEN, SetFileAttributesW};
        use windows::core::PCWSTR;

        let wide: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        // SAFETY: `wide` is a NUL-terminated UTF-16 path that outlives the call.
        let result = unsafe { SetFileAttributesW(PCWSTR(wide.as_ptr()), FILE_ATTRIBUTE_HIDDEN) };
        assert!(result.is_ok(), "mark {path:?} hidden");
    }

    #[test]
    fn fit_within_scales_landscape_to_max_edge() {
        assert_eq!(fit_within(4000, 3000, 256), (256, 192));
        assert_eq!(fit_within(1920, 1080, 512), (512, 288));
    }

    #[test]
    fn fit_within_scales_portrait_to_max_edge() {
        assert_eq!(fit_within(1200, 2400, 256), (128, 256));
        assert_eq!(fit_within(1080, 1920, 512), (288, 512));
    }

    #[test]
    fn fit_within_keeps_small_images() {
        assert_eq!(fit_within(40, 30, 256), (40, 30));
        assert_eq!(fit_within(1, 1, 16), (1, 1));
        assert_eq!(fit_within(256, 256, 256), (256, 256));
    }

    #[test]
    fn fit_within_zero_collapses_to_zero() {
        assert_eq!(fit_within(0, 100, 64), (0, 0));
        assert_eq!(fit_within(100, 0, 64), (0, 0));
        assert_eq!(fit_within(100, 100, 0), (0, 0));
        assert_eq!(fit_within(0, 0, 64), (0, 0));
    }

    #[test]
    fn fit_within_rounds_and_clamps_to_one_pixel() {
        assert_eq!(fit_within(1000, 333, 100), (100, 33));
        assert_eq!(fit_within(1000, 666, 100), (100, 67));
        assert_eq!(fit_within(10_000, 1, 256), (256, 1));
        assert_eq!(fit_within(1, 10_000, 256), (1, 256));
    }

    #[test]
    fn fit_within_never_exceeds_max_edge() {
        for (width, height, max_edge) in [
            (1000, 500, 64),
            (501, 500, 64),
            (1, 9000, 16),
            (9000, 1, 512),
            (300, 200, 300),
        ] {
            let (fitted_w, fitted_h) = fit_within(width, height, max_edge);
            assert!(
                fitted_w <= max_edge && fitted_h <= max_edge,
                "{width}x{height} in {max_edge} gave {fitted_w}x{fitted_h}"
            );
            assert!(
                fitted_w >= 1 && fitted_h >= 1,
                "{width}x{height} in {max_edge} gave {fitted_w}x{fitted_h}"
            );
        }
    }

    #[test]
    fn bgra_to_rgba_swaps_red_and_blue_and_forces_opaque() {
        let mut pixels = [10, 20, 30, 0, 1, 2, 3, 128];
        bgra_to_rgba(&mut pixels);
        assert_eq!(pixels, [30, 20, 10, 255, 3, 2, 1, 255]);
    }

    #[test]
    fn fit_modes_map_to_registry_values() {
        assert_eq!(WallpaperFit::Fill.registry_values(), ("10", "0"));
        assert_eq!(WallpaperFit::Fit.registry_values(), ("6", "0"));
        assert_eq!(WallpaperFit::Stretch.registry_values(), ("2", "0"));
        assert_eq!(WallpaperFit::Center.registry_values(), ("0", "0"));
        assert_eq!(WallpaperFit::Span.registry_values(), ("22", "0"));
    }

    #[test]
    fn supported_extensions_are_case_insensitive() {
        for name in [
            "a.jpg", "a.JPG", "a.jpeg", "a.PNG", "a.bmp", "a.webp", "a.GIF",
        ] {
            assert!(
                is_supported_image(Path::new(name)),
                "{name} should be accepted"
            );
        }
        for name in ["a.txt", "a.tif", "png", "a.png.txt", "a.", ".png"] {
            assert!(
                !is_supported_image(Path::new(name)),
                "{name} should be rejected"
            );
        }
    }

    #[test]
    fn skipped_attributes_match_hidden_system_and_reparse() {
        assert!(!is_skipped_attributes(0));
        assert!(!is_skipped_attributes(0x20));
        assert!(!is_skipped_attributes(0x80));
        assert!(is_skipped_attributes(0x2));
        assert!(is_skipped_attributes(0x4));
        assert!(is_skipped_attributes(0x400));
        assert!(is_skipped_attributes(0x2 | 0x20));
    }

    #[test]
    fn error_messages_name_the_failure() {
        assert!(WallpaperError::Unavailable.to_string().contains("Windows"));
        assert!(
            WallpaperError::TooLarge {
                width: 20_000,
                height: 100
            }
            .to_string()
            .contains("20000")
        );
        assert!(
            WallpaperError::Registry {
                call: "RegSetValueExW",
                code: 5
            }
            .to_string()
            .contains('5')
        );
    }

    #[test]
    fn error_type_is_send_sync_std_error() {
        fn assert_traits<T: std::error::Error + Send + Sync + 'static>() {}
        assert_traits::<WallpaperError>();
    }

    #[test]
    fn list_images_filters_sorts_and_skips_hidden() {
        let scratch = Scratch::new("list");
        let dir = &scratch.path;
        fs::create_dir_all(dir.join("sub")).expect("create subdirectory");
        fs::create_dir_all(dir.join("folder.png")).expect("create image-suffixed directory");
        for (name, body) in [
            ("b.png", "b"),
            ("A.jpg", "a"),
            ("C.JPEG", "c"),
            ("notes.txt", "text"),
            ("sub/inner.png", "inner"),
            ("hidden.png", "hidden"),
        ] {
            fs::write(dir.join(name), body).expect("write fixture");
        }
        #[cfg(target_os = "windows")]
        mark_hidden(&dir.join("hidden.png"));

        let images = list_images(dir, MAX_IMAGE_LIMIT).expect("list images");
        let names: Vec<&str> = images.iter().map(|image| image.name.as_str()).collect();
        #[cfg(target_os = "windows")]
        assert_eq!(
            names,
            ["A.jpg", "b.png", "C.JPEG"],
            "case-insensitive order; hidden, directory and non-image entries are skipped"
        );
        #[cfg(not(target_os = "windows"))]
        assert_eq!(
            names,
            ["A.jpg", "b.png", "C.JPEG", "hidden.png"],
            "case-insensitive order; directory and non-image entries are skipped"
        );
        assert!(images.iter().all(|image| image.path.is_file()));
    }

    #[test]
    fn list_images_caps_limit_and_reports_missing_folder() {
        let scratch = Scratch::new("cap");
        for index in 0..70 {
            fs::write(scratch.path.join(format!("img{index:03}.png")), b"x")
                .expect("write fixture");
        }

        let all = list_images(&scratch.path, 1000).expect("capped list");
        assert_eq!(all.len(), MAX_IMAGE_LIMIT, "limit clamps to the const cap");
        assert_eq!(
            all.first().map(|image| image.name.as_str()),
            Some("img000.png")
        );
        assert_eq!(
            all.last().map(|image| image.name.as_str()),
            Some("img063.png")
        );

        let five = list_images(&scratch.path, 5).expect("limited list");
        assert_eq!(five.len(), 5);
        for image in &five {
            assert_eq!(image.path.parent(), Some(scratch.path.as_path()));
        }

        let none = list_images(&scratch.path, 0).expect("zero limit");
        assert!(none.is_empty());

        let missing = scratch.path.join("missing");
        assert!(matches!(
            list_images(&missing, 10),
            Err(WallpaperError::Io { .. })
        ));
    }

    #[test]
    fn validate_image_path_checks_existence_and_extension() {
        let scratch = Scratch::new("validate");
        let png = scratch.path.join("photo.png");
        fs::write(&png, b"x").expect("write fixture");
        let text = scratch.path.join("notes.txt");
        fs::write(&text, b"x").expect("write fixture");
        let folder = scratch.path.join("fake.png");
        fs::create_dir_all(&folder).expect("create directory");

        assert!(validate_image_path(&png).is_ok());
        assert!(matches!(
            validate_image_path(&scratch.path.join("missing.png")),
            Err(WallpaperError::NotFound(_))
        ));
        assert!(matches!(
            validate_image_path(&text),
            Err(WallpaperError::UnsupportedFormat(_))
        ));
        assert!(matches!(
            validate_image_path(&folder),
            Err(WallpaperError::NotFound(_))
        ));
    }
}
