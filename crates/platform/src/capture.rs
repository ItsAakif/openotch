//! Screen capture: a GDI virtual-screen grab, a tiny PNG writer and the worker.
//!
//! [`capture_screenshot`] reads the whole virtual screen through GDI
//! `BitBlt`, encodes the frame as an opaque RGBA PNG with a dependency-free
//! stored-block zlib writer and saves it atomically under
//! `%LOCALAPPDATA%\\Openotch\\captures\\shot-YYYYMMDD-HHMMSS.png`. The
//! [`CaptureService`] worker runs every capture, directory scan and WIC
//! thumbnail off the UI thread and reports on a bounded event channel. Unit
//! tests drive the worker through a fake backend; the real screen grab is never
//! exercised by tests.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::thread::{self, JoinHandle};

/// Most recent capture files the worker lists, newest first.
pub const MAX_RECENT_CAPTURES: usize = 6;
/// Largest edge in pixels of a recent capture thumbnail.
pub const CAPTURE_THUMB_EDGE: u32 = 128;
/// Capacity of the bounded worker command channel.
const COMMAND_QUEUE_CAPACITY: usize = 8;
/// Capacity of the bounded worker event channel.
const EVENT_QUEUE_CAPACITY: usize = 8;
/// Largest raw RGBA frame the PNG writer accepts, in bytes (256 MiB).
const MAX_FRAME_BYTES: u64 = 256 * 1024 * 1024;
/// Largest stored deflate block: the format's 16-bit length limit.
const STORED_BLOCK_MAX: usize = 65_535;
/// File name prefix of every capture this module writes.
const CAPTURE_PREFIX: &str = "shot-";
/// File name extension of every capture this module writes.
const CAPTURE_EXTENSION: &str = ".png";
/// Attempts before giving up on a free capture file name in one second.
const MAX_NAME_ATTEMPTS: u32 = 100;

/// Why a capture, encode or save could not complete.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CaptureError {
    /// The screen could not be read through GDI.
    Screen(String),
    /// The frame could not be encoded as PNG.
    Encode(String),
    /// The captures folder or file could not be written.
    Save(String),
    /// Screen capture is not available on this platform.
    Unsupported,
}

impl fmt::Display for CaptureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Screen(reason) => write!(f, "the screen could not be captured: {reason}"),
            Self::Encode(reason) => write!(f, "the screenshot could not be encoded: {reason}"),
            Self::Save(reason) => write!(f, "the screenshot could not be saved: {reason}"),
            Self::Unsupported => f.write_str("screen capture is unavailable on this platform"),
        }
    }
}

impl std::error::Error for CaptureError {}

/// One capture file found in the captures folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureFile {
    /// File name including the extension.
    pub name: String,
    /// Full path to the capture file.
    pub path: PathBuf,
}

/// A decoded recent-capture thumbnail in straight-alpha RGBA8.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureThumb {
    /// Thumbnail width in pixels.
    pub width: u32,
    /// Thumbnail height in pixels.
    pub height: u32,
    /// Row-major RGBA8 pixels, `width * height * 4` bytes, top row first.
    pub rgba: Arc<[u8]>,
}

/// One recent capture with its optional thumbnail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureItem {
    /// File name including the extension.
    pub name: String,
    /// Full path to the capture file.
    pub path: PathBuf,
    /// Decoded thumbnail, or `None` when WIC could not decode the file.
    pub thumb: Option<CaptureThumb>,
}

/// The request an error event answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureOperation {
    /// A screen capture.
    Screenshot,
    /// A recent-captures scan.
    Refresh,
}

impl CaptureOperation {
    /// Lower-case action name used in an honest error sentence.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Screenshot => "take a screenshot",
            Self::Refresh => "refresh captures",
        }
    }
}

/// A request handled by the capture worker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureCommand {
    /// Capture the virtual screen and save one PNG.
    Screenshot,
    /// List the latest captures with thumbnails.
    Refresh,
}

/// One message from the capture worker to the panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CaptureEvent {
    /// A screenshot was saved; carries the file name and the fresh recent list.
    Saved {
        /// File name of the saved capture.
        name: String,
        /// Latest captures, newest first.
        recent: Vec<CaptureItem>,
    },
    /// The latest captures, newest first.
    Recent(Vec<CaptureItem>),
    /// A command failed with a user-facing reason.
    Failed {
        /// The command that failed.
        operation: CaptureOperation,
        /// Plain-language reason.
        message: String,
    },
}

/// Why the capture worker could not start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CaptureServiceError {
    /// The worker thread could not be created.
    Spawn,
}

impl fmt::Display for CaptureServiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn => f.write_str("capture worker thread could not start"),
        }
    }
}

impl std::error::Error for CaptureServiceError {}

/// The folder every capture is saved into and listed from.
#[must_use]
pub fn captures_dir() -> PathBuf {
    crate::paths::data_dir().join("captures")
}

/// The capture file name for a timestamp and attempt number.
///
/// The first attempt is `shot-<stamp>.png`; later attempts add `-2`, `-3`
/// so two captures in the same second never overwrite each other.
#[must_use]
fn capture_file_name(stamp: &str, attempt: u32) -> String {
    if attempt <= 1 {
        format!("{CAPTURE_PREFIX}{stamp}{CAPTURE_EXTENSION}")
    } else {
        format!("{CAPTURE_PREFIX}{stamp}-{attempt}{CAPTURE_EXTENSION}")
    }
}

/// The local wall-clock stamp embedded in a capture file name.
fn capture_stamp_now() -> String {
    chrono::Local::now().format("%Y%m%d-%H%M%S").to_string()
}

/// CRC-32 (IEEE 802.3) over `bytes`, as used by every PNG chunk.
#[must_use]
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// Adler-32 checksum over `bytes`, as used by the zlib stream trailer.
#[must_use]
pub fn adler32(bytes: &[u8]) -> u32 {
    const MODULUS: u32 = 65_521;
    // 5552 is the largest block that cannot overflow a u32 sum of bytes.
    const BLOCK: usize = 5552;
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for chunk in bytes.chunks(BLOCK) {
        for &byte in chunk {
            a += u32::from(byte);
            b += a;
        }
        a %= MODULUS;
        b %= MODULUS;
    }
    (b << 16) | a
}

/// Append one PNG chunk: length, type, data and CRC.
fn push_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    // Every caller's payload is far below 4 GiB; the length is still clamped
    // instead of truncated so a bad length can never produce a corrupt chunk.
    let length = u32::try_from(data.len()).unwrap_or(u32::MAX);
    out.extend_from_slice(&length.to_be_bytes());
    let crc_start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[crc_start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// Encode an opaque RGBA8 frame as a PNG using stored deflate blocks.
///
/// No compression is attempted: a stored zlib stream keeps the writer free of
/// dependencies and the screenshot size is dominated by the pixels either way.
///
/// # Errors
///
/// Returns [`CaptureError::Encode`] for a zero dimension, a pixel buffer that
/// does not match `width * height * 4` or a frame larger than 256 MiB.
pub fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, CaptureError> {
    if width == 0 || height == 0 {
        return Err(CaptureError::Encode(String::from(
            "the frame has no pixels",
        )));
    }
    let expected = u64::from(width)
        .checked_mul(u64::from(height))
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| CaptureError::Encode(String::from("the frame dimensions overflow")))?;
    if expected > MAX_FRAME_BYTES {
        return Err(CaptureError::Encode(String::from(
            "the frame is larger than 256 MiB",
        )));
    }
    if u64::try_from(rgba.len()).unwrap_or(u64::MAX) != expected {
        return Err(CaptureError::Encode(format!(
            "expected {expected} bytes of RGBA pixels, got {}",
            rgba.len()
        )));
    }
    let row_bytes = usize::try_from(u64::from(width) * 4)
        .map_err(|_| CaptureError::Encode(String::from("the row width overflows")))?;
    let mut raw = Vec::with_capacity(rgba.len() + height as usize);
    for row in rgba.chunks_exact(row_bytes) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut zlib = Vec::with_capacity(raw.len() + raw.len() / STORED_BLOCK_MAX * 5 + 16);
    // CMF/FLG: deflate, 32 KiB window, fastest level, valid header check bits.
    zlib.push(0x78);
    zlib.push(0x01);
    let mut offset = 0;
    loop {
        let remaining = raw.len() - offset;
        let take = remaining.min(STORED_BLOCK_MAX);
        let last = offset + take == raw.len();
        zlib.push(u8::from(last));
        let length = u16::try_from(take).unwrap_or(u16::MAX);
        zlib.extend_from_slice(&length.to_le_bytes());
        zlib.extend_from_slice(&(!length).to_le_bytes());
        zlib.extend_from_slice(&raw[offset..offset + take]);
        offset += take;
        if last {
            break;
        }
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut png = Vec::with_capacity(zlib.len() + 128);
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8;
    ihdr[9] = 6;
    push_chunk(&mut png, b"IHDR", &ihdr);
    push_chunk(&mut png, b"IDAT", &zlib);
    push_chunk(&mut png, b"IEND", &[]);
    Ok(png)
}

/// List capture files in `dir`, newest file name first, capped at `limit`.
///
/// A missing or unreadable folder lists nothing; nothing here panics or logs.
#[must_use]
pub fn list_captures(dir: &Path, limit: usize) -> Vec<CaptureFile> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<CaptureFile> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.starts_with(CAPTURE_PREFIX) || !name.ends_with(CAPTURE_EXTENSION) {
                return None;
            }
            let path = entry.path();
            if !path.is_file() {
                return None;
            }
            Some(CaptureFile { name, path })
        })
        .collect();
    files.sort_by(|left, right| right.name.cmp(&left.name));
    files.truncate(limit);
    files
}

/// List the latest captures with their WIC thumbnails, newest first.
#[must_use]
pub fn list_capture_items(dir: &Path, limit: usize) -> Vec<CaptureItem> {
    list_captures(dir, limit)
        .into_iter()
        .map(|file| {
            let thumb = crate::wallpaper::thumbnail(&file.path, CAPTURE_THUMB_EDGE)
                .ok()
                .map(|thumb| CaptureThumb {
                    width: thumb.width,
                    height: thumb.height,
                    rgba: Arc::from(thumb.rgba),
                });
            CaptureItem {
                name: file.name,
                path: file.path,
                thumb,
            }
        })
        .collect()
}

/// Write `png` as the next free `shot-<stamp>` name in `dir`, atomically.
///
/// The bytes go to a temporary sibling first and are renamed into place, so an
/// interrupted write never leaves a half capture under a final name.
fn save_png(dir: &Path, stamp: &str, png: &[u8]) -> Result<PathBuf, CaptureError> {
    std::fs::create_dir_all(dir).map_err(|error| {
        CaptureError::Save(format!("could not create the captures folder: {error}"))
    })?;
    for attempt in 1..=MAX_NAME_ATTEMPTS {
        let name = capture_file_name(stamp, attempt);
        let path = dir.join(&name);
        if path.exists() {
            continue;
        }
        let temp = dir.join(format!("{name}.tmp"));
        std::fs::write(&temp, png)
            .map_err(|error| CaptureError::Save(format!("could not write {name}: {error}")))?;
        if let Err(error) = std::fs::rename(&temp, &path) {
            // Best effort: remove the temporary sibling after a failed rename.
            let _ = std::fs::remove_file(&temp);
            return Err(CaptureError::Save(format!(
                "could not finish saving {name}: {error}"
            )));
        }
        return Ok(path);
    }
    Err(CaptureError::Save(String::from(
        "no free capture file name is left in this second",
    )))
}

/// Capture the virtual screen, encode it as PNG and save it in the captures folder.
///
/// Runs the blocking GDI grab, PNG encode and disk write; call it on the capture
/// worker thread, never on the UI thread.
///
/// # Errors
///
/// Returns [`CaptureError::Unsupported`] off Windows and a typed
/// [`CaptureError`] when the GDI grab, the encode or the save fails.
pub fn capture_screenshot() -> Result<PathBuf, CaptureError> {
    capture_screenshot_in(&captures_dir())
}

/// Capture the virtual screen and save it into `dir`.
fn capture_screenshot_in(dir: &Path) -> Result<PathBuf, CaptureError> {
    let (width, height, rgba) = capture_screen_rgba()?;
    let png = encode_png(width, height, &rgba)?;
    save_png(dir, &capture_stamp_now(), &png)
}

/// Read the virtual screen as opaque straight-alpha RGBA8.
#[cfg(target_os = "windows")]
fn capture_screen_rgba() -> Result<(u32, u32, Vec<u8>), CaptureError> {
    sys::capture_screen_rgba()
}

/// Read the virtual screen as opaque straight-alpha RGBA8.
#[cfg(not(target_os = "windows"))]
fn capture_screen_rgba() -> Result<(u32, u32, Vec<u8>), CaptureError> {
    Err(CaptureError::Unsupported)
}

/// The Windows GDI virtual-screen grab.
#[cfg(target_os = "windows")]
mod sys {
    #![allow(unsafe_code)]

    use std::mem::size_of;
    use std::ptr;

    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleBitmap,
        CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, HDC, HGDIOBJ,
        ReleaseDC, SRCCOPY, SelectObject,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN,
    };

    use super::CaptureError;

    /// A screen device context released on drop.
    struct ScreenDc(HDC);

    impl Drop for ScreenDc {
        fn drop(&mut self) {
            // SAFETY: the handle came from GetDC(NULL) and is released once.
            unsafe {
                ReleaseDC(ptr::null_mut(), self.0);
            }
        }
    }

    /// A memory device context deleted on drop.
    struct MemDc(HDC);

    impl Drop for MemDc {
        fn drop(&mut self) {
            // SAFETY: the handle came from CreateCompatibleDC and is deleted once.
            unsafe {
                DeleteDC(self.0);
            }
        }
    }

    /// A GDI bitmap deleted on drop.
    struct Bitmap(windows_sys::Win32::Graphics::Gdi::HBITMAP);

    impl Drop for Bitmap {
        fn drop(&mut self) {
            // SAFETY: the handle came from CreateCompatibleBitmap and is deleted once.
            unsafe {
                DeleteObject(self.0);
            }
        }
    }

    /// Grab the whole virtual screen as RGBA8 with an opaque alpha byte.
    pub(super) fn capture_screen_rgba() -> Result<(u32, u32, Vec<u8>), CaptureError> {
        // SAFETY: GetSystemMetrics reads integer metrics and touches no memory.
        let (origin_x, origin_y, width, height) = unsafe {
            (
                GetSystemMetrics(SM_XVIRTUALSCREEN),
                GetSystemMetrics(SM_YVIRTUALSCREEN),
                GetSystemMetrics(SM_CXVIRTUALSCREEN),
                GetSystemMetrics(SM_CYVIRTUALSCREEN),
            )
        };
        if width <= 0 || height <= 0 {
            return Err(CaptureError::Screen(String::from(
                "the virtual screen has no area",
            )));
        }
        // SAFETY: GetDC(NULL) returns the screen DC or null; checked below.
        let screen = unsafe { GetDC(ptr::null_mut()) };
        if screen.is_null() {
            return Err(CaptureError::Screen(String::from(
                "the screen device context is unavailable",
            )));
        }
        let _screen = ScreenDc(screen);
        // SAFETY: screen is a live DC; the call returns a new DC or null.
        let memory = unsafe { CreateCompatibleDC(screen) };
        if memory.is_null() {
            return Err(CaptureError::Screen(String::from(
                "a memory device context could not be created",
            )));
        }
        let _memory = MemDc(memory);
        // SAFETY: screen is a live DC and the dimensions are positive.
        let bitmap = unsafe { CreateCompatibleBitmap(screen, width, height) };
        if bitmap.is_null() {
            return Err(CaptureError::Screen(String::from(
                "a screen-sized bitmap could not be created",
            )));
        }
        let _bitmap = Bitmap(bitmap);
        // SAFETY: both handles are live; the previous object is restored below.
        let previous: HGDIOBJ = unsafe { SelectObject(memory, bitmap) };
        if previous.is_null() {
            return Err(CaptureError::Screen(String::from(
                "the screen bitmap could not be selected",
            )));
        }
        // SAFETY: memory holds the selected bitmap and screen is the live screen
        // DC; the copy stays inside the virtual screen rectangle.
        let copied = unsafe {
            BitBlt(
                memory,
                0,
                0,
                width,
                height,
                screen,
                origin_x,
                origin_y,
                SRCCOPY | CAPTUREBLT,
            )
        };
        // Restore the previous object before GetDIBits, which requires the
        // bitmap not to be selected into a device context.
        // SAFETY: memory is live and previous came from SelectObject on it.
        unsafe {
            SelectObject(memory, previous);
        }
        if copied == 0 {
            return Err(CaptureError::Screen(String::from(
                "BitBlt could not copy the screen",
            )));
        }
        let pixel_bytes =
            usize::try_from(u64::from(width as u32) * u64::from(height as u32) * 4)
                .map_err(|_| CaptureError::Screen(String::from("the screen size overflows")))?;
        let mut bgra = vec![0u8; pixel_bytes];
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                // A negative height asks for a top-down bitmap.
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            ..BITMAPINFO::default()
        };
        // SAFETY: the bitmap is deselected, bgra is writable for height rows of
        // 32-bit pixels and info describes that layout.
        let lines = unsafe {
            GetDIBits(
                memory,
                bitmap,
                0,
                height as u32,
                bgra.as_mut_ptr().cast(),
                &mut info,
                DIB_RGB_COLORS,
            )
        };
        if lines != height {
            return Err(CaptureError::Screen(format!(
                "GetDIBits returned {lines} of {height} scan lines"
            )));
        }
        let (pixels, rest) = bgra.as_chunks_mut::<4>();
        if !rest.is_empty() {
            return Err(CaptureError::Screen(String::from(
                "the captured frame is not pixel aligned",
            )));
        }
        for pixel in pixels {
            pixel.swap(0, 2);
            pixel[3] = 255;
        }
        Ok((width as u32, height as u32, bgra))
    }
}

/// Starts the capture worker.
#[derive(Clone, Copy, Debug, Default)]
pub struct CaptureService;

impl CaptureService {
    /// Start the worker thread on the real screen backend.
    ///
    /// `on_event` runs after each event is queued on the bounded event channel
    /// so a caller with a waker can schedule the next poll. The worker blocks on
    /// its command channel until the sender is dropped.
    ///
    /// # Errors
    ///
    /// Returns [`CaptureServiceError::Spawn`] when the worker thread cannot be
    /// created.
    pub fn start(
        on_event: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<(SyncSender<CaptureCommand>, Receiver<CaptureEvent>), CaptureServiceError> {
        // Detach the join handle: dropping the command sender or the bounded
        // event receiver stops the worker.
        let Worker {
            command_tx,
            event_rx,
            thread: _thread,
        } = spawn_worker(ScreenBackend, on_event)?;
        Ok((command_tx, event_rx))
    }
}

/// The platform calls the worker runs; tests substitute a fake backend.
trait Backend: Send + 'static {
    fn screenshot(&mut self) -> Result<String, CaptureError>;
    fn recent(&mut self) -> Vec<CaptureItem>;
}

/// The real backend: every call runs on the worker thread only.
struct ScreenBackend;

impl Backend for ScreenBackend {
    fn screenshot(&mut self) -> Result<String, CaptureError> {
        let path = capture_screenshot()?;
        Ok(path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| String::from(CAPTURE_PREFIX)))
    }

    fn recent(&mut self) -> Vec<CaptureItem> {
        list_capture_items(&captures_dir(), MAX_RECENT_CAPTURES)
    }
}

/// A started worker's channels and join handle.
struct Worker {
    command_tx: SyncSender<CaptureCommand>,
    event_rx: Receiver<CaptureEvent>,
    thread: JoinHandle<()>,
}

/// Spawn the worker thread with a backend, returning its handles.
fn spawn_worker<B: Backend>(
    backend: B,
    on_event: Arc<dyn Fn() + Send + Sync>,
) -> Result<Worker, CaptureServiceError> {
    let (command_tx, command_rx) = mpsc::sync_channel::<CaptureCommand>(COMMAND_QUEUE_CAPACITY);
    let (event_tx, event_rx) = mpsc::sync_channel::<CaptureEvent>(EVENT_QUEUE_CAPACITY);
    let thread = thread::Builder::new()
        .name(String::from("openotch-capture"))
        .spawn(move || run(&command_rx, &event_tx, &on_event, backend))
        .map_err(|_| CaptureServiceError::Spawn)?;
    Ok(Worker {
        command_tx,
        event_rx,
        thread,
    })
}

/// Block on the command channel until it closes, handling one command at a time.
fn run<B: Backend>(
    commands: &Receiver<CaptureCommand>,
    events: &SyncSender<CaptureEvent>,
    on_event: &Arc<dyn Fn() + Send + Sync>,
    mut backend: B,
) {
    while let Ok(command) = commands.recv() {
        if !handle(command, &mut backend, events, on_event) {
            break;
        }
    }
}

/// Handle one command, returning `false` once the event channel is closed.
fn handle<B: Backend>(
    command: CaptureCommand,
    backend: &mut B,
    events: &SyncSender<CaptureEvent>,
    on_event: &Arc<dyn Fn() + Send + Sync>,
) -> bool {
    match command {
        CaptureCommand::Screenshot => match backend.screenshot() {
            Ok(name) => {
                let recent = backend.recent();
                emit(events, on_event, CaptureEvent::Saved { name, recent })
            }
            Err(error) => emit(
                events,
                on_event,
                CaptureEvent::Failed {
                    operation: CaptureOperation::Screenshot,
                    message: error.to_string(),
                },
            ),
        },
        CaptureCommand::Refresh => {
            let recent = backend.recent();
            emit(events, on_event, CaptureEvent::Recent(recent))
        }
    }
}

/// Queue one event and wake the caller; `false` means the UI channel closed.
fn emit(
    events: &SyncSender<CaptureEvent>,
    on_event: &Arc<dyn Fn() + Send + Sync>,
    event: CaptureEvent,
) -> bool {
    if events.send(event).is_err() {
        return false;
    }
    on_event();
    true
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use super::*;

    /// Read one big-endian u32 from `bytes` at `offset`.
    fn read_u32(bytes: &[u8], offset: usize) -> u32 {
        u32::from_be_bytes([
            bytes[offset],
            bytes[offset + 1],
            bytes[offset + 2],
            bytes[offset + 3],
        ])
    }

    /// Split a PNG into (type, data) chunks and check every chunk CRC.
    fn png_chunks(png: &[u8]) -> Vec<(String, Vec<u8>)> {
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n", "PNG signature");
        let mut chunks = Vec::new();
        let mut offset = 8;
        while offset < png.len() {
            let length = read_u32(png, offset) as usize;
            let kind = &png[offset + 4..offset + 8];
            let data = &png[offset + 8..offset + 8 + length];
            let stored_crc = read_u32(png, offset + 8 + length);
            assert_eq!(
                stored_crc,
                crc32(&png[offset + 4..offset + 8 + length]),
                "chunk CRC for {:?}",
                String::from_utf8_lossy(kind)
            );
            chunks.push((String::from_utf8_lossy(kind).into_owned(), data.to_vec()));
            offset += 12 + length;
        }
        chunks
    }

    /// Inflate a zlib stream that contains only stored deflate blocks.
    fn inflate_stored(zlib: &[u8]) -> Vec<u8> {
        assert_eq!(zlib[0], 0x78);
        assert_eq!(zlib[1], 0x01);
        let mut out = Vec::new();
        let mut offset = 2;
        loop {
            let header = zlib[offset];
            assert_eq!(header & 0b110, 0, "stored block only");
            let length = u16::from_le_bytes([zlib[offset + 1], zlib[offset + 2]]) as usize;
            let complement = u16::from_le_bytes([zlib[offset + 3], zlib[offset + 4]]);
            assert_eq!(!length as u16, complement, "NLEN is the one's complement");
            let start = offset + 5;
            out.extend_from_slice(&zlib[start..start + length]);
            offset = start + length;
            if header & 1 == 1 {
                break;
            }
        }
        assert_eq!(
            read_u32(zlib, offset),
            adler32(&out),
            "zlib adler32 trailer"
        );
        assert_eq!(offset + 4, zlib.len(), "no trailing zlib bytes");
        out
    }

    #[test]
    fn checksums_match_the_standard_check_values() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
        assert_eq!(adler32(b""), 1);
    }

    #[test]
    fn png_encodes_a_two_pixel_frame_and_round_trips_the_pixels() {
        let rgba = [255u8, 0, 0, 255, 0, 255, 0, 255];
        let png = encode_png(2, 1, &rgba).expect("encode");
        let chunks = png_chunks(&png);
        let names: Vec<&str> = chunks.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["IHDR", "IDAT", "IEND"]);
        let ihdr = &chunks[0].1;
        assert_eq!(read_u32(ihdr, 0), 2);
        assert_eq!(read_u32(ihdr, 4), 1);
        assert_eq!(
            (ihdr[8], ihdr[9], ihdr[10], ihdr[11], ihdr[12]),
            (8, 6, 0, 0, 0)
        );
        let raw = inflate_stored(&chunks[1].1);
        assert_eq!(raw, [0, 255, 0, 0, 255, 0, 255, 0, 255]);
    }

    #[test]
    fn png_handles_frames_larger_than_one_stored_block() {
        // 200 x 100 RGBA: 80 000 raw bytes, so the writer emits two blocks.
        let width = 200u32;
        let height = 100u32;
        let rgba = vec![0x5Au8; (width * height * 4) as usize];
        let png = encode_png(width, height, &rgba).expect("encode");
        let chunks = png_chunks(&png);
        let idat = &chunks[1].1;
        let raw = inflate_stored(idat);
        assert_eq!(raw.len(), (width as usize * 4 + 1) * height as usize);
        for row in raw.chunks(width as usize * 4 + 1) {
            assert_eq!(row[0], 0, "filter byte");
            assert!(row[1..].iter().all(|&byte| byte == 0x5A));
        }
    }

    #[test]
    fn png_rejects_empty_or_mismatched_frames() {
        assert!(matches!(
            encode_png(0, 1, &[]),
            Err(CaptureError::Encode(_))
        ));
        assert!(matches!(
            encode_png(1, 0, &[]),
            Err(CaptureError::Encode(_))
        ));
        assert!(matches!(
            encode_png(2, 2, &[0u8; 8]),
            Err(CaptureError::Encode(_))
        ));
        assert!(matches!(
            encode_png(2, 2, &[0u8; 17]),
            Err(CaptureError::Encode(_))
        ));
    }

    #[test]
    fn capture_file_names_add_a_suffix_after_the_first_attempt() {
        assert_eq!(
            capture_file_name("20261230-094108", 1),
            "shot-20261230-094108.png"
        );
        assert_eq!(
            capture_file_name("20261230-094108", 2),
            "shot-20261230-094108-2.png"
        );
    }

    #[test]
    fn save_png_is_atomic_and_never_overwrites_a_capture() {
        let dir =
            std::env::temp_dir().join(format!("openotch-capture-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let first = save_png(&dir, "20261230-094108", b"one").expect("first save");
        let second = save_png(&dir, "20261230-094108", b"two").expect("second save");
        assert_eq!(
            first.file_name().and_then(|n| n.to_str()),
            Some("shot-20261230-094108.png")
        );
        assert_eq!(
            second.file_name().and_then(|n| n.to_str()),
            Some("shot-20261230-094108-2.png")
        );
        assert_eq!(std::fs::read(&first).expect("read first"), b"one");
        assert_eq!(std::fs::read(&second).expect("read second"), b"two");
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .expect("read dir")
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "no temporary file stays behind");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn list_captures_filters_sorts_and_caps_by_name() {
        let dir =
            std::env::temp_dir().join(format!("openotch-capture-list-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create dir");
        for name in [
            "shot-20261230-090000.png",
            "shot-20261230-100000.png",
            "shot-20261229-235959.png",
            "notes.png",
            "shot-20261230-100000.txt",
        ] {
            std::fs::write(dir.join(name), b"x").expect("write fixture");
        }
        std::fs::create_dir_all(dir.join("shot-20261231-000000.png")).expect("dir fixture");
        let all = list_captures(&dir, 10);
        let names: Vec<&str> = all.iter().map(|file| file.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "shot-20261230-100000.png",
                "shot-20261230-090000.png",
                "shot-20261229-235959.png"
            ]
        );
        let capped = list_captures(&dir, 2);
        assert_eq!(capped.len(), 2);
        assert_eq!(capped[0].name, "shot-20261230-100000.png");
        assert!(list_captures(&dir.join("missing"), 5).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    struct FakeBackend {
        fail: bool,
        screenshots: Arc<AtomicUsize>,
        refreshes: Arc<AtomicUsize>,
    }

    impl Backend for FakeBackend {
        fn screenshot(&mut self) -> Result<String, CaptureError> {
            self.screenshots.fetch_add(1, Ordering::SeqCst);
            if self.fail {
                return Err(CaptureError::Screen(String::from("no desktop")));
            }
            Ok(String::from("shot-20261230-094108.png"))
        }

        fn recent(&mut self) -> Vec<CaptureItem> {
            self.refreshes.fetch_add(1, Ordering::SeqCst);
            vec![CaptureItem {
                name: String::from("shot-20261230-094108.png"),
                path: PathBuf::from("C:/captures/shot-20261230-094108.png"),
                thumb: None,
            }]
        }
    }

    struct Fake {
        worker: Worker,
        screenshots: Arc<AtomicUsize>,
        refreshes: Arc<AtomicUsize>,
        wakes: Arc<AtomicUsize>,
    }

    fn start_fake(fail: bool) -> Fake {
        let screenshots = Arc::new(AtomicUsize::new(0));
        let refreshes = Arc::new(AtomicUsize::new(0));
        let wakes = Arc::new(AtomicUsize::new(0));
        let wake_counter = Arc::clone(&wakes);
        let on_event: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            wake_counter.fetch_add(1, Ordering::SeqCst);
        });
        let backend = FakeBackend {
            fail,
            screenshots: Arc::clone(&screenshots),
            refreshes: Arc::clone(&refreshes),
        };
        Fake {
            worker: spawn_worker(backend, on_event).expect("fake worker spawns"),
            screenshots,
            refreshes,
            wakes,
        }
    }

    fn next(events: &Receiver<CaptureEvent>) -> CaptureEvent {
        events
            .recv_timeout(Duration::from_secs(2))
            .expect("worker event")
    }

    /// Wait until the worker's waker has run `expected` times.
    ///
    /// The event is queued just before the waker runs, so the receiver can see
    /// the event a moment before the wake counter is incremented.
    fn wait_wakes(wakes: &AtomicUsize, expected: usize) {
        for _ in 0..200 {
            if wakes.load(Ordering::SeqCst) == expected {
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!(
            "worker woke {} times, expected {expected}",
            wakes.load(Ordering::SeqCst)
        );
    }

    #[test]
    fn worker_refresh_lists_recent_captures_and_wakes() {
        let fake = start_fake(false);
        fake.worker
            .command_tx
            .send(CaptureCommand::Refresh)
            .expect("send refresh");
        match next(&fake.worker.event_rx) {
            CaptureEvent::Recent(items) => {
                assert_eq!(items.len(), 1);
                assert_eq!(items[0].name, "shot-20261230-094108.png");
                assert!(items[0].thumb.is_none());
            }
            other => panic!("expected Recent, got {other:?}"),
        }
        wait_wakes(&fake.wakes, 1);
        assert_eq!(fake.refreshes.load(Ordering::SeqCst), 1);
        assert_eq!(fake.screenshots.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn worker_screenshot_saves_then_lists_the_fresh_recent_set() {
        let fake = start_fake(false);
        fake.worker
            .command_tx
            .send(CaptureCommand::Screenshot)
            .expect("send screenshot");
        match next(&fake.worker.event_rx) {
            CaptureEvent::Saved { name, recent } => {
                assert_eq!(name, "shot-20261230-094108.png");
                assert_eq!(recent.len(), 1);
            }
            other => panic!("expected Saved, got {other:?}"),
        }
        wait_wakes(&fake.wakes, 1);
        assert_eq!(fake.screenshots.load(Ordering::SeqCst), 1);
        assert_eq!(
            fake.refreshes.load(Ordering::SeqCst),
            1,
            "recent list refreshed"
        );
    }

    #[test]
    fn worker_reports_a_failed_screenshot_honestly() {
        let fake = start_fake(true);
        fake.worker
            .command_tx
            .send(CaptureCommand::Screenshot)
            .expect("send screenshot");
        match next(&fake.worker.event_rx) {
            CaptureEvent::Failed { operation, message } => {
                assert_eq!(operation, CaptureOperation::Screenshot);
                assert!(message.contains("no desktop"), "message {message}");
                assert_eq!(operation.label(), "take a screenshot");
            }
            other => panic!("expected Failed, got {other:?}"),
        }
        wait_wakes(&fake.wakes, 1);
        assert_eq!(
            fake.refreshes.load(Ordering::SeqCst),
            0,
            "no refresh on failure"
        );
    }
}
