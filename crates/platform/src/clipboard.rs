//! Event-driven text and image clipboard watcher.
//!
//! One background thread registers a message-only window class, creates an
//! `HWND_MESSAGE` window and adds it to the clipboard format listener list. The
//! thread then blocks in `GetMessageW`; Windows posts `WM_CLIPBOARDUPDATE` to the
//! window whenever the clipboard changes. The handler opens the clipboard, reads
//! `CF_UNICODETEXT` first and falls back to `CF_DIB` (8) when the update carries
//! no text. Text is copied into a Rust `String`; an image is parsed and converted
//! to straight RGBA, one original DIB byte buffer and a bounded thumbnail. Files
//! and every other format are ignored.
//!
//! The watcher is memory-only: it never touches the disk. Text is capped at
//! [`MAX_TEXT_CHARS`], an image must be a 16/24/32 bpp `BI_RGB`,
//! `BI_BITFIELDS` or `BI_ALPHABITFIELDS` DIB no larger than [`MAX_DIB_BYTES`]
//! with both sides at most [`MAX_IMAGE_SIDE`], and a rejected update is simply
//! dropped while the watcher stays alive. There is no per-event logging; a
//! closed receiver stops the thread.
//!
//! The same module owns the copy worker behind [`ClipboardService::start_copy`].
//! Its thread replaces the clipboard's `CF_UNICODETEXT` or `CF_DIB` once per
//! message and stops when the sender is dropped; it never polls.
#![allow(unsafe_code)]

use std::fmt;
use std::mem::size_of;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use windows_sys::Win32::Foundation::{GlobalFree, HGLOBAL, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, EmptyClipboard, GetClipboardData,
    IsClipboardFormatAvailable, OpenClipboard, RemoveClipboardFormatListener, SetClipboardData,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, HWND_MESSAGE,
    MSG, RegisterClassW, TranslateMessage, WM_CLIPBOARDUPDATE, WNDCLASSW,
};

/// Win32 clipboard format id for UTF-16 text.
///
/// `CF_UNICODETEXT` is defined by the Ole module as a `u16`; checking whether a
/// format is available takes a `u32`, so the numeric id is repeated here instead
/// of enabling the larger Ole feature set for one constant.
const CF_UNICODETEXT: u32 = 13;

/// Win32 clipboard format id for a device-independent bitmap.
const CF_DIB: u32 = 8;

/// Longest text copied out of one clipboard update, in UTF-16 code units.
///
/// Bounds the allocation and the send; a larger paste is truncated rather than
/// rejected so the newest text still reaches the panel.
const MAX_TEXT_CHARS: usize = 16_384;

/// Largest accepted DIB payload, in bytes.
///
/// A hostile or accidental clipboard could otherwise hand the watcher an
/// arbitrarily large allocation. Rejecting an oversized update is silent: the
/// watcher stays alive for the next one.
const MAX_DIB_BYTES: usize = 32 * 1024 * 1024;

/// Largest accepted image side, in pixels.
const MAX_IMAGE_SIDE: u32 = 4096;

/// Longest side of a generated thumbnail, in pixels.
const THUMB_MAX_SIDE: u32 = 128;

/// `BI_RGB`: uncompressed pixel data with an implicit BGR(A) layout.
const BI_RGB: u32 = 0;

/// `BI_BITFIELDS`: uncompressed pixels with three explicit channel masks.
const BI_BITFIELDS: u32 = 3;

/// `BI_ALPHABITFIELDS`: uncompressed pixels with RGB and alpha channel masks.
const BI_ALPHABITFIELDS: u32 = 6;

/// Size of a `BITMAPINFOHEADER`, in bytes.
const BITMAPINFOHEADER_SIZE: u32 = 40;

/// Window class name for the message-only clipboard window. Registered once per
/// process.
const CLASS_NAME: &str = "OpenotchClipboardWatcher";

/// Why a clipboard worker could not start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardError {
    /// A clipboard thread could not be spawned.
    Spawn,
    /// The message-only window class or window could not be created.
    Window,
    /// `AddClipboardFormatListener` failed.
    Listener,
}

impl fmt::Display for ClipboardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn => f.write_str("clipboard watcher thread could not start"),
            Self::Window => f.write_str("clipboard message window could not be created"),
            Self::Listener => f.write_str("clipboard format listener could not be installed"),
        }
    }
}

impl std::error::Error for ClipboardError {}

/// One captured clipboard image: its source DIB and bounded thumbnail pixels.
#[derive(Clone, Debug)]
pub struct ClipboardImage {
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Straight-alpha RGBA bytes for a thumbnail no longer than 128 px per side.
    pub thumb: Arc<[u8]>,
    /// Thumbnail width in pixels.
    pub thumb_width: u32,
    /// Thumbnail height in pixels.
    pub thumb_height: u32,
    /// The original `CF_DIB` bytes, kept so a copy returns the same pixels.
    pub dib: Arc<[u8]>,
}

/// One clipboard update: non-empty text or an image.
///
/// Text wins when the same update carries both formats, because a screenshot
/// tool that also leaves a caption should keep the caption readable.
#[derive(Clone, Debug)]
pub enum ClipboardPayload {
    /// Non-empty clipboard text.
    Text(String),
    /// A parsed bitmap from `CF_DIB`.
    Image(ClipboardImage),
}

/// One request for the copy worker.
#[derive(Clone, Debug)]
pub enum ClipboardWrite {
    /// Replace the clipboard text with this string.
    Text(String),
    /// Replace the clipboard bitmap with these original `CF_DIB` bytes.
    Dib(Arc<[u8]>),
}

/// Start the clipboard watcher and return once the listener is installed.
///
/// The watcher sends one [`ClipboardPayload`] per usable clipboard update. The
/// channel buffers updates, so the receiver may be created before or after this
/// call. The thread lives for the rest of the process and stops if the receiver
/// is dropped.
///
/// # Errors
///
/// Returns [`ClipboardError::Spawn`] when the thread cannot start,
/// [`ClipboardError::Window`] when the message-only window cannot be created, or
/// [`ClipboardError::Listener`] when `AddClipboardFormatListener` fails.
pub fn watch(sender: Sender<ClipboardPayload>) -> Result<(), ClipboardError> {
    let (ready_tx, ready_rx) = mpsc::channel::<Result<(), ClipboardError>>();
    let spawned = std::thread::Builder::new()
        .name(String::from("openotch-clipboard-watch"))
        .spawn(move || run(sender, ready_tx));
    if spawned.is_err() {
        return Err(ClipboardError::Spawn);
    }
    // The join handle is dropped here: the watcher owns its window for the
    // process lifetime and has no result to collect.
    match ready_rx.recv() {
        Ok(result) => result,
        Err(_) => Err(ClipboardError::Spawn),
    }
}

/// Starts the clipboard copy worker.
#[derive(Clone, Copy, Debug, Default)]
pub struct ClipboardService;

impl ClipboardService {
    /// Start the copy worker and return its write channel.
    ///
    /// Each [`ClipboardWrite`] replaces the matching clipboard format. The
    /// worker stops when the sender is dropped, and it never polls.
    ///
    /// # Errors
    ///
    /// Returns [`ClipboardError::Spawn`] when the worker thread cannot start.
    pub fn start_copy() -> Result<Sender<ClipboardWrite>, ClipboardError> {
        let (tx, rx) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name(String::from("openotch-clipboard-copy"))
            .spawn(move || run_copy(rx));
        if spawned.is_err() {
            return Err(ClipboardError::Spawn);
        }
        // The join handle is dropped on purpose: the worker is stopped by
        // dropping the sender.
        Ok(tx)
    }
}

/// Write each received request to the clipboard until the channel closes.
fn run_copy(messages: Receiver<ClipboardWrite>) {
    while let Ok(message) = messages.recv() {
        match message {
            ClipboardWrite::Text(text) => write_clipboard_text(&text),
            ClipboardWrite::Dib(dib) => write_clipboard_dib(&dib),
        }
    }
}

/// Replace `CF_UNICODETEXT` with `text`.
///
/// A failure at any step frees the allocated `HGLOBAL` when one exists and
/// closes the clipboard when it was opened; nothing panics and nothing leaks.
fn write_clipboard_text(text: &str) {
    let utf16 = utf16_bytes(text);
    // The allocation holds the UTF-16 units plus one NUL terminator.
    let bytes = (utf16.len() + 1) * size_of::<u16>();

    // SAFETY: a null owner associates the open clipboard with this task.
    if unsafe { OpenClipboard(std::ptr::null_mut()) } == 0 {
        return;
    }

    // SAFETY: the clipboard is open on this thread; this frees the previous
    // contents and assigns ownership to this task.
    if unsafe { EmptyClipboard() } == 0 {
        // SAFETY: the clipboard is open on this thread.
        unsafe {
            let _ = CloseClipboard();
        }
        return;
    }

    // SAFETY: `GMEM_MOVEABLE` asks for movable global memory; `bytes` is at
    // least the size of the terminator, so the allocation size is non-zero.
    let handle = unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes) };
    if handle.is_null() {
        // SAFETY: the clipboard is open on this thread.
        unsafe {
            let _ = CloseClipboard();
        }
        return;
    }

    // SAFETY: `handle` is a live movable `HGLOBAL` just allocated above.
    let pointer = unsafe { GlobalLock(handle) } as *mut u16;
    if pointer.is_null() {
        // SAFETY: `handle` is owned here and is not yet on the clipboard.
        unsafe {
            let _ = GlobalFree(handle);
            let _ = CloseClipboard();
        }
        return;
    }

    // SAFETY: the lock grants access to at least `bytes` bytes; copy the units
    // and append the single NUL terminator that `CF_UNICODETEXT` requires.
    unsafe {
        std::ptr::copy_nonoverlapping(utf16.as_ptr(), pointer, utf16.len());
        *pointer.add(utf16.len()) = 0;
    }

    // SAFETY: `handle` is the live movable `HGLOBAL` locked above. `GlobalUnlock`
    // returns zero both on the successful final unlock and on failure, so its
    // result is intentionally ignored.
    unsafe {
        let _ = GlobalUnlock(handle);
    }

    // SAFETY: `CF_UNICODETEXT` with a movable `HGLOBAL` holding a null-terminated
    // UTF-16 string. On success the system owns `handle`.
    let stored = unsafe { SetClipboardData(CF_UNICODETEXT, handle) };
    if stored.is_null() {
        // SAFETY: `SetClipboardData` failed, so `handle` is still owned here.
        unsafe {
            let _ = GlobalFree(handle);
        }
    }

    // SAFETY: the clipboard is open on this thread.
    unsafe {
        let _ = CloseClipboard();
    }
}

/// Replace `CF_DIB` with the original `dib` bytes.
///
/// The allocation is exactly `dib.len()`, so the Windows clipboard receives the
/// same header and pixels that were captured. A failure frees the handle and
/// closes the clipboard; nothing panics or leaks.
fn write_clipboard_dib(dib: &[u8]) {
    if dib.is_empty() {
        return;
    }
    // SAFETY: a null owner associates the open clipboard with this task.
    if unsafe { OpenClipboard(std::ptr::null_mut()) } == 0 {
        return;
    }

    // SAFETY: the clipboard is open on this thread; this frees the previous
    // contents and assigns ownership to this task.
    if unsafe { EmptyClipboard() } == 0 {
        // SAFETY: the clipboard is open on this thread.
        unsafe {
            let _ = CloseClipboard();
        }
        return;
    }

    // SAFETY: `GMEM_MOVEABLE` asks for movable global memory; the early return
    // above guarantees a non-zero length.
    let handle = unsafe { GlobalAlloc(GMEM_MOVEABLE, dib.len()) };
    if handle.is_null() {
        // SAFETY: the clipboard is open on this thread.
        unsafe {
            let _ = CloseClipboard();
        }
        return;
    }

    // SAFETY: `handle` is a live movable `HGLOBAL` just allocated above.
    let pointer = unsafe { GlobalLock(handle) } as *mut u8;
    if pointer.is_null() {
        // SAFETY: `handle` is owned here and is not yet on the clipboard.
        unsafe {
            let _ = GlobalFree(handle);
            let _ = CloseClipboard();
        }
        return;
    }

    // SAFETY: the lock grants access to `dib.len()` bytes and the source is a
    // live slice of exactly that length.
    unsafe {
        std::ptr::copy_nonoverlapping(dib.as_ptr(), pointer, dib.len());
    }

    // SAFETY: `handle` is the live movable `HGLOBAL` locked above. `GlobalUnlock`
    // returns zero both on the successful final unlock and on failure, so its
    // result is intentionally ignored.
    unsafe {
        let _ = GlobalUnlock(handle);
    }

    // SAFETY: `CF_DIB` with a movable `HGLOBAL` holding `dib.len()` bytes. On
    // success the system owns `handle`.
    let stored = unsafe { SetClipboardData(CF_DIB, handle) };
    if stored.is_null() {
        // SAFETY: `SetClipboardData` failed, so `handle` is still owned here.
        unsafe {
            let _ = GlobalFree(handle);
        }
    }

    // SAFETY: the clipboard is open on this thread.
    unsafe {
        let _ = CloseClipboard();
    }
}

/// Encode `text` as UTF-16 code units, without a NUL terminator.
fn utf16_bytes(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// Create the message-only window, add the listener and pump messages.
fn run(sender: Sender<ClipboardPayload>, ready: Sender<Result<(), ClipboardError>>) {
    let class_name = wide(CLASS_NAME);
    let window_name = wide("Openotch Clipboard Watcher");

    // SAFETY: no parameters; returns this process's module handle.
    let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
    let class = WNDCLASSW {
        lpfnWndProc: Some(wndproc),
        hInstance: instance,
        lpszClassName: class_name.as_ptr(),
        ..WNDCLASSW::default()
    };
    // SAFETY: `class` points at a live `WNDCLASSW` whose class name lives until
    // the thread exits, and `wndproc` is a valid `extern "system"` callback.
    let atom = unsafe { RegisterClassW(&class) };
    if atom == 0 {
        let _ = ready.send(Err(ClipboardError::Window));
        return;
    }

    // SAFETY: the class is registered, the class and window names are
    // null-terminated and live for the call, and `HWND_MESSAGE` asks for a
    // message-only window with no visible surface.
    let window = unsafe {
        CreateWindowExW(
            0,
            class_name.as_ptr(),
            window_name.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        )
    };
    if window.is_null() {
        let _ = ready.send(Err(ClipboardError::Window));
        return;
    }

    // SAFETY: `window` is a live window created by this thread.
    if unsafe { AddClipboardFormatListener(window) } == 0 {
        // SAFETY: `window` was created by this thread and is not in use.
        unsafe {
            let _ = DestroyWindow(window);
        }
        let _ = ready.send(Err(ClipboardError::Listener));
        return;
    }

    if ready.send(Ok(())).is_err() {
        // SAFETY: `window` is still owned by this thread.
        unsafe {
            let _ = RemoveClipboardFormatListener(window);
            let _ = DestroyWindow(window);
        }
        return;
    }

    let mut message = MSG::default();
    loop {
        // SAFETY: `message` is writable and a null window handle requests this
        // thread's queue, where the clipboard listener posts updates.
        let result = unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) };
        // 0 is WM_QUIT and -1 is a queue error; both end the watcher.
        if result <= 0 {
            break;
        }
        if message.message == WM_CLIPBOARDUPDATE
            && let Some(payload) = read_clipboard_payload()
            && sender.send(payload).is_err()
        {
            break;
        }
        // SAFETY: `GetMessageW` filled `message` for this thread; the
        // translation result is intentionally unused.
        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }

    // SAFETY: `window` is live and owned by this thread.
    unsafe {
        let _ = RemoveClipboardFormatListener(window);
        let _ = DestroyWindow(window);
    }
}

/// Default window procedure: no custom painting or input.
unsafe extern "system" fn wndproc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: every argument is supplied by the OS for this window; default
    // processing owns the message.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

/// Read the best usable format: text wins whenever the format exists.
fn read_clipboard_payload() -> Option<ClipboardPayload> {
    // SAFETY: read-only clipboard query.
    if unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT) } != 0 {
        return read_clipboard_text().map(ClipboardPayload::Text);
    }
    read_clipboard_image().map(ClipboardPayload::Image)
}

/// Read `CF_UNICODETEXT`, or `None` when the clipboard holds no usable text.
fn read_clipboard_text() -> Option<String> {
    // SAFETY: read-only clipboard query.
    if unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT) } == 0 {
        return None;
    }
    // SAFETY: null owner associates the open clipboard with this task.
    if unsafe { OpenClipboard(std::ptr::null_mut()) } == 0 {
        return None;
    }

    // SAFETY: the clipboard is open on this thread.
    let handle = unsafe { GetClipboardData(CF_UNICODETEXT) };
    if handle.is_null() {
        // SAFETY: the clipboard is open on this thread.
        unsafe {
            let _ = CloseClipboard();
        }
        return None;
    }

    // SAFETY: `handle` is an `HGLOBAL` owned by the open clipboard.
    let pointer = unsafe { GlobalLock(handle as HGLOBAL) } as *const u16;
    if pointer.is_null() {
        // SAFETY: the clipboard is open on this thread.
        unsafe {
            let _ = CloseClipboard();
        }
        return None;
    }

    // SAFETY: `GlobalSize` reports the allocation size for a locked `HGLOBAL`.
    let capacity = unsafe { GlobalSize(handle as HGLOBAL) } / size_of::<u16>();
    let limit = capacity.min(MAX_TEXT_CHARS);
    let mut length = 0usize;
    // SAFETY: `pointer` is locked for at least `capacity` UTF-16 units and
    // `limit` never exceeds that; the loop stops at the first NUL terminator.
    while length < limit {
        let unit = unsafe { *pointer.add(length) };
        if unit == 0 {
            break;
        }
        length += 1;
    }
    // SAFETY: `pointer` is locked for `length` initialised UTF-16 units.
    let text = unsafe { std::slice::from_raw_parts(pointer, length) };
    let text = String::from_utf16_lossy(text);

    // SAFETY: unlock the allocation and close the clipboard opened above.
    unsafe {
        let _ = GlobalUnlock(handle as HGLOBAL);
        let _ = CloseClipboard();
    }

    (!text.is_empty()).then_some(text)
}

/// Read `CF_DIB`, or `None` when the clipboard holds no usable bitmap.
///
/// The bytes are copied out while the clipboard is open, then parsed after it is
/// closed, so a slow conversion never blocks another application.
fn read_clipboard_image() -> Option<ClipboardImage> {
    // SAFETY: read-only clipboard query.
    if unsafe { IsClipboardFormatAvailable(CF_DIB) } == 0 {
        return None;
    }
    // SAFETY: null owner associates the open clipboard with this task.
    if unsafe { OpenClipboard(std::ptr::null_mut()) } == 0 {
        return None;
    }

    // SAFETY: the clipboard is open on this thread.
    let handle = unsafe { GetClipboardData(CF_DIB) };
    if handle.is_null() {
        // SAFETY: the clipboard is open on this thread.
        unsafe {
            let _ = CloseClipboard();
        }
        return None;
    }

    // SAFETY: `handle` is an `HGLOBAL` owned by the open clipboard.
    let pointer = unsafe { GlobalLock(handle as HGLOBAL) } as *const u8;
    if pointer.is_null() {
        // SAFETY: the clipboard is open on this thread.
        unsafe {
            let _ = CloseClipboard();
        }
        return None;
    }

    // SAFETY: `GlobalSize` reports the allocation size for a locked `HGLOBAL`.
    let size = unsafe { GlobalSize(handle as HGLOBAL) };
    let dib: Option<Arc<[u8]>> = if dib_within_limit(size) {
        // SAFETY: `pointer` is locked for at least `size` bytes, and `size` is
        // at most the accepted 32 MiB cap checked above.
        let bytes = unsafe { std::slice::from_raw_parts(pointer, size) };
        Some(Arc::from(bytes))
    } else {
        None
    };

    // SAFETY: unlock the allocation and close the clipboard opened above.
    unsafe {
        let _ = GlobalUnlock(handle as HGLOBAL);
        let _ = CloseClipboard();
    }

    clipboard_image(dib?)
}

/// Build one [`ClipboardImage`] from the original DIB bytes.
fn clipboard_image(dib: Arc<[u8]>) -> Option<ClipboardImage> {
    let (width, height, rgba) = dib_to_rgba(&dib)?;
    let (thumb_width, thumb_height, thumb) = rgba_to_thumb(width, height, &rgba, THUMB_MAX_SIDE);
    Some(ClipboardImage {
        width,
        height,
        thumb,
        thumb_width,
        thumb_height,
        dib,
    })
}

/// Decode bounded `CF_DIB` bytes into straight-alpha RGBA pixels for drag-out.
///
/// Returns `(width, height, rgba)` or `None` when the bytes are not a supported
/// 16/24/32 bpp DIB within the clipboard size limits. The caller passes the
/// pixels to Rune's `DragItem::rgba`, which performs the PNG encoding.
#[must_use]
pub fn dib_rgba(dib: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    if !dib_within_limit(dib.len()) {
        return None;
    }
    dib_to_rgba(dib)
}

/// Parsed `BITMAPINFOHEADER` geometry for one accepted DIB.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DibBounds {
    /// Image width in pixels.
    width: u32,
    /// Image height in pixels.
    height: u32,
    /// Bits per pixel: 16, 24 or 32.
    bit_count: u16,
    /// Whether rows are stored bottom-up (`biHeight > 0`).
    bottom_up: bool,
    /// Bytes per padded source row.
    stride: usize,
    /// Offset of the first pixel byte.
    pixel_offset: usize,
    /// Explicit channel masks for `BI_BITFIELDS`/`BI_ALPHABITFIELDS`, or `None`
    /// for `BI_RGB`.
    masks: Option<ChannelMasks>,
}

/// One contiguous channel mask inside a packed pixel value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Channel {
    /// Number of low bits to discard before the channel starts.
    shift: u8,
    /// Number of significant bits in the channel, from one to eight.
    bits: u8,
}

impl Channel {
    /// Interpret one 32-bit mask, or `None` when it is zero or not contiguous.
    fn from_mask(mask: u32) -> Option<Self> {
        let bits = mask.count_ones();
        if bits == 0 || bits > 8 {
            return None;
        }
        let shift = mask.trailing_zeros();
        let expected = (1u32 << bits) - 1;
        if mask >> shift != expected {
            return None;
        }
        Some(Self {
            shift: shift as u8,
            bits: bits as u8,
        })
    }

    /// Scale one channel out of `pixel` to an eight-bit value.
    fn extract(self, pixel: u32) -> u8 {
        let max = (1u32 << self.bits) - 1;
        let value = (pixel >> self.shift) & max;
        if self.bits == 8 {
            value as u8
        } else {
            ((value * 255 + max / 2) / max) as u8
        }
    }
}

/// The channel masks of a `BI_BITFIELDS` or `BI_ALPHABITFIELDS` DIB.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ChannelMasks {
    red: Channel,
    green: Channel,
    blue: Channel,
    /// Alpha channel, or `None` when the DIB has no alpha mask.
    alpha: Option<Channel>,
}

impl ChannelMasks {
    /// Validate one set of channel masks against the DIB bit depth.
    ///
    /// Every RGB mask must be present, contiguous and non-overlapping, and all
    /// four masks must fit inside `bit_count` bits. A zero alpha mask means the
    /// image has no alpha channel.
    fn from_raw(red: u32, green: u32, blue: u32, alpha: u32, bit_count: u16) -> Option<Self> {
        if red == 0 || green == 0 || blue == 0 {
            return None;
        }
        let combined = red | green | blue | alpha;
        if red & green != 0
            || red & blue != 0
            || red & alpha != 0
            || green & blue != 0
            || green & alpha != 0
            || blue & alpha != 0
        {
            return None;
        }
        if bit_count < 32 && combined >> bit_count != 0 {
            return None;
        }
        let alpha = if alpha == 0 {
            None
        } else {
            Some(Channel::from_mask(alpha)?)
        };
        Some(Self {
            red: Channel::from_mask(red)?,
            green: Channel::from_mask(green)?,
            blue: Channel::from_mask(blue)?,
            alpha,
        })
    }

    /// Convert one packed pixel to straight RGBA.
    fn to_rgba(self, pixel: u32) -> [u8; 4] {
        [
            self.red.extract(pixel),
            self.green.extract(pixel),
            self.blue.extract(pixel),
            self.alpha.map_or(255, |alpha| alpha.extract(pixel)),
        ]
    }
}

/// Whether a clipboard allocation is small enough to copy and parse.
fn dib_within_limit(len: usize) -> bool {
    len > 0 && len <= MAX_DIB_BYTES
}

/// Read the channel masks of a bitfield DIB and the offset of its pixels.
///
/// A 40-byte `BITMAPINFOHEADER` stores the masks in the 12 or 16 bytes after the
/// header; a `BITMAPV4HEADER` or `BITMAPV5HEADER` stores them inside the header.
fn bitfield_masks(
    dib: &[u8],
    header_size: u32,
    compression: u32,
    bit_count: u16,
) -> Option<(ChannelMasks, usize)> {
    let mask_count: usize = if compression == BI_ALPHABITFIELDS {
        4
    } else {
        3
    };
    let mask_bytes = mask_count * size_of::<u32>();
    let (red, green, blue, alpha, pixel_offset) = if header_size == BITMAPINFOHEADER_SIZE {
        let start = BITMAPINFOHEADER_SIZE as usize;
        let red = read_u32(dib, start)?;
        let green = read_u32(dib, start + 4)?;
        let blue = read_u32(dib, start + 8)?;
        let alpha = if mask_count == 4 {
            read_u32(dib, start + 12)?
        } else {
            0
        };
        (red, green, blue, alpha, start + mask_bytes)
    } else {
        // The masks live inside a V4/V5 header, after the 40-byte core header.
        if header_size < 52 {
            return None;
        }
        let red = read_u32(dib, 40)?;
        let green = read_u32(dib, 44)?;
        let blue = read_u32(dib, 48)?;
        let alpha = if header_size >= 56 {
            read_u32(dib, 52)?
        } else {
            0
        };
        (red, green, blue, alpha, header_size as usize)
    };
    let masks = ChannelMasks::from_raw(red, green, blue, alpha, bit_count)?;
    Some((masks, pixel_offset))
}

/// Validate a DIB and return its geometry, or `None` when it is unsupported.
///
/// A `BITMAPINFOHEADER` (`biSize >= 40`) with one plane is accepted as `BI_RGB`
/// at 24 or 32 bits per pixel, or as `BI_BITFIELDS`/`BI_ALPHABITFIELDS` at 16
/// or 32 bits per pixel. Width and height must fit the 4096 px side budget, and
/// the complete padded pixel area must be present.
fn dib_bounds(dib: &[u8]) -> Option<DibBounds> {
    if dib.len() < BITMAPINFOHEADER_SIZE as usize {
        return None;
    }
    let header_size = read_u32(dib, 0)?;
    if header_size < BITMAPINFOHEADER_SIZE {
        return None;
    }
    let raw_width = read_i32(dib, 4)?;
    let raw_height = read_i32(dib, 8)?;
    let planes = read_u16(dib, 12)?;
    let bit_count = read_u16(dib, 14)?;
    let compression = read_u32(dib, 16)?;
    if planes != 1 {
        return None;
    }
    let (masks, pixel_offset) = match compression {
        BI_RGB => {
            if !matches!(bit_count, 24 | 32) {
                return None;
            }
            (None, header_size as usize)
        }
        BI_BITFIELDS | BI_ALPHABITFIELDS => {
            if !matches!(bit_count, 16 | 32) {
                return None;
            }
            let (masks, offset) = bitfield_masks(dib, header_size, compression, bit_count)?;
            (Some(masks), offset)
        }
        _ => return None,
    };

    let width = u32::try_from(raw_width).ok().filter(|width| *width > 0)?;
    let height = u32::try_from(raw_height.checked_abs()?).ok()?;
    if width == 0 || height == 0 || width > MAX_IMAGE_SIDE || height > MAX_IMAGE_SIDE {
        return None;
    }

    if pixel_offset > dib.len() {
        return None;
    }
    let stride = ((width as usize * usize::from(bit_count)).div_ceil(32)) * 4;
    let pixel_bytes = stride.checked_mul(height as usize)?;
    if pixel_offset.checked_add(pixel_bytes)? > dib.len() {
        return None;
    }

    Some(DibBounds {
        width,
        height,
        bit_count,
        bottom_up: raw_height > 0,
        stride,
        pixel_offset,
        masks,
    })
}

/// Convert an accepted DIB into top-down straight-alpha RGBA bytes.
///
/// `BI_RGB` rows are read as BGR(A); a 24 bpp image is opaque. Bitfield rows
/// are unpacked through their channel masks and scaled to eight bits per
/// channel. An image whose every alpha value is zero is treated as opaque, the
/// shape most screenshot tools put on the clipboard.
fn dib_to_rgba(dib: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let bounds = dib_bounds(dib)?;
    let width = bounds.width as usize;
    let height = bounds.height as usize;

    let mut rgba = vec![0u8; width.checked_mul(height)?.checked_mul(4)?];
    let bytes_per_pixel = usize::from(bounds.bit_count / 8);
    let mut any_alpha = false;
    for y in 0..height {
        let source_row = if bounds.bottom_up { height - 1 - y } else { y };
        let row_start = bounds.pixel_offset + source_row * bounds.stride;
        for x in 0..width {
            let source = row_start + x * bytes_per_pixel;
            let pixel = match bounds.masks {
                Some(masks) => {
                    let packed = match bytes_per_pixel {
                        2 => u32::from(read_u16(dib, source)?),
                        4 => read_u32(dib, source)?,
                        _ => return None,
                    };
                    masks.to_rgba(packed)
                }
                None => {
                    let bytes = dib.get(source..source + bytes_per_pixel)?;
                    let alpha = if bytes_per_pixel == 4 { bytes[3] } else { 255 };
                    [bytes[2], bytes[1], bytes[0], alpha]
                }
            };
            any_alpha |= pixel[3] != 0;
            let destination = (y * width + x) * 4;
            rgba.get_mut(destination..destination + 4)?
                .copy_from_slice(&pixel);
        }
    }

    let has_alpha_channel =
        bounds.bit_count == 32 || bounds.masks.is_some_and(|masks| masks.alpha.is_some());
    if has_alpha_channel && !any_alpha {
        for alpha in rgba.iter_mut().skip(3).step_by(4) {
            *alpha = 255;
        }
    }

    Some((bounds.width, bounds.height, rgba))
}

/// Downscale straight RGBA to a thumbnail with an integer area average.
///
/// The longest side is capped at `max_side`; an image that already fits is
/// returned unchanged. An invalid buffer yields an empty zero-sized thumbnail.
fn rgba_to_thumb(width: u32, height: u32, rgba: &[u8], max_side: u32) -> (u32, u32, Arc<[u8]>) {
    let pixels = match (width as usize)
        .checked_mul(height as usize)
        .and_then(|pixels| pixels.checked_mul(4))
    {
        Some(pixels) if pixels <= rgba.len() && width > 0 && height > 0 => pixels,
        _ => return (0, 0, Arc::from(Vec::new())),
    };
    if max_side == 0 {
        return (0, 0, Arc::from(Vec::new()));
    }
    if width.max(height) <= max_side {
        return (width, height, Arc::from(rgba[..pixels].to_vec()));
    }

    let (thumb_width, thumb_height) = if width >= height {
        let thumb_width = max_side;
        let thumb_height =
            (u64::from(height) * u64::from(thumb_width) + u64::from(width) / 2) / u64::from(width);
        (thumb_width, thumb_height.max(1) as u32)
    } else {
        let thumb_height = max_side;
        let thumb_width = (u64::from(width) * u64::from(thumb_height) + u64::from(height) / 2)
            / u64::from(height);
        (thumb_width.max(1) as u32, thumb_height)
    };

    let mut thumb = vec![0u8; thumb_width as usize * thumb_height as usize * 4];
    for y in 0..thumb_height {
        let source_y0 = (u64::from(y) * u64::from(height) / u64::from(thumb_height)) as usize;
        let source_y1 = (((u64::from(y) + 1) * u64::from(height) / u64::from(thumb_height))
            as usize)
            .max(source_y0 + 1)
            .min(height as usize);
        for x in 0..thumb_width {
            let source_x0 = (u64::from(x) * u64::from(width) / u64::from(thumb_width)) as usize;
            let source_x1 = (((u64::from(x) + 1) * u64::from(width) / u64::from(thumb_width))
                as usize)
                .max(source_x0 + 1)
                .min(width as usize);
            let mut sum = [0u64; 4];
            for source_y in source_y0..source_y1 {
                let row = source_y * width as usize;
                for source_x in source_x0..source_x1 {
                    let index = (row + source_x) * 4;
                    let Some(pixel) = rgba.get(index..index + 4) else {
                        continue;
                    };
                    for (channel, value) in sum.iter_mut().zip(pixel) {
                        *channel += u64::from(*value);
                    }
                }
            }
            let count = ((source_x1 - source_x0) * (source_y1 - source_y0)) as u64;
            let destination = (y as usize * thumb_width as usize + x as usize) * 4;
            if let Some(target) = thumb.get_mut(destination..destination + 4) {
                for (channel, value) in target.iter_mut().zip(sum) {
                    *channel = (value / count) as u8;
                }
            }
        }
    }

    (thumb_width, thumb_height, Arc::from(thumb))
}

/// Read a little-endian `u32` at `offset`.
fn read_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let raw = bytes.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_le_bytes(raw.try_into().ok()?))
}

/// Read a little-endian `i32` at `offset`.
fn read_i32(bytes: &[u8], offset: usize) -> Option<i32> {
    let raw = bytes.get(offset..offset.checked_add(4)?)?;
    Some(i32::from_le_bytes(raw.try_into().ok()?))
}

/// Read a little-endian `u16` at `offset`.
fn read_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    let raw = bytes.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_le_bytes(raw.try_into().ok()?))
}

/// Encode a static string as a null-terminated UTF-16 buffer.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a 40-byte `BITMAPINFOHEADER` followed by `pixels`.
    fn dib_with_pixels(width: i32, height: i32, bit_count: u16, pixels: &[u8]) -> Vec<u8> {
        let mut dib = vec![0u8; BITMAPINFOHEADER_SIZE as usize];
        dib[0..4].copy_from_slice(&BITMAPINFOHEADER_SIZE.to_le_bytes());
        dib[4..8].copy_from_slice(&width.to_le_bytes());
        dib[8..12].copy_from_slice(&height.to_le_bytes());
        dib[12..14].copy_from_slice(&1u16.to_le_bytes());
        dib[14..16].copy_from_slice(&bit_count.to_le_bytes());
        dib[16..20].copy_from_slice(&BI_RGB.to_le_bytes());
        dib.extend_from_slice(pixels);
        dib
    }

    /// Build a 40-byte `BITMAPINFOHEADER`, its channel masks and `pixels`.
    fn dib_with_masks(
        width: i32,
        height: i32,
        bit_count: u16,
        compression: u32,
        masks: &[u32],
        pixels: &[u8],
    ) -> Vec<u8> {
        let mut dib = vec![0u8; BITMAPINFOHEADER_SIZE as usize];
        dib[0..4].copy_from_slice(&BITMAPINFOHEADER_SIZE.to_le_bytes());
        dib[4..8].copy_from_slice(&width.to_le_bytes());
        dib[8..12].copy_from_slice(&height.to_le_bytes());
        dib[12..14].copy_from_slice(&1u16.to_le_bytes());
        dib[14..16].copy_from_slice(&bit_count.to_le_bytes());
        dib[16..20].copy_from_slice(&compression.to_le_bytes());
        for mask in masks {
            dib.extend_from_slice(&mask.to_le_bytes());
        }
        dib.extend_from_slice(pixels);
        dib
    }

    #[test]
    fn wide_appends_a_nul_terminator() {
        let encoded = wide("ab");
        assert_eq!(encoded, vec![b'a' as u16, b'b' as u16, 0]);
    }

    #[test]
    fn utf16_bytes_encodes_without_a_terminator() {
        assert_eq!(utf16_bytes("ab"), vec![b'a' as u16, b'b' as u16]);
        assert_eq!(utf16_bytes(""), Vec::<u16>::new());
        assert_eq!(
            utf16_bytes("\u{1F600}"),
            vec![0xD83D, 0xDE00],
            "a supplementary code point becomes a surrogate pair"
        );
    }

    #[test]
    fn error_display_names_the_failure() {
        assert!(ClipboardError::Spawn.to_string().contains("thread"));
        assert!(ClipboardError::Window.to_string().contains("window"));
        assert!(ClipboardError::Listener.to_string().contains("listener"));
    }

    #[test]
    fn dib_rgba_exposes_bounded_straight_alpha_pixels() {
        let dib = dib_with_pixels(2, 1, 24, &[0x00, 0x00, 0xFF, 0x00, 0x00, 0xFF, 0x00, 0x00]);
        let (width, height, rgba) = dib_rgba(&dib).expect("a valid DIB decodes");
        assert_eq!((width, height), (2, 1));
        assert_eq!(rgba, vec![255, 0, 0, 255, 255, 0, 0, 255]);
        assert!(dib_rgba(&[]).is_none(), "empty bytes are refused");
        assert!(dib_rgba(&dib[..12]).is_none(), "a truncated DIB is refused");
    }

    #[test]
    fn dib_24_bpp_bottom_up_converts_to_top_down_rgba() {
        // 3 px wide, 2 px tall: stride 12, so every row ends in one pad byte.
        let dib = dib_with_pixels(
            3,
            2,
            24,
            &[
                0, 0, 255, 0, 255, 0, 255, 0, 0, 0, 0, 0, // bottom row: red, green, blue
                255, 255, 255, 0, 0, 0, 128, 128, 128, 0, 0, 0, // top row: white, black, grey
            ],
        );
        let (width, height, rgba) = dib_to_rgba(&dib).expect("the DIB is valid");
        assert_eq!((width, height), (3, 2));
        assert_eq!(
            &rgba[..12],
            &[255, 255, 255, 255, 0, 0, 0, 255, 128, 128, 128, 255],
            "the positive height stores the top row first after conversion"
        );
        assert_eq!(
            &rgba[12..],
            &[255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255],
            "the bottom row keeps its pixel order and becomes opaque"
        );
    }

    #[test]
    fn dib_32_bpp_top_down_keeps_straight_alpha() {
        let dib = dib_with_pixels(
            2,
            -1,
            32,
            &[
                10, 20, 30, 255, // BGRA -> (30, 20, 10, 255)
                1, 2, 3, 128, // BGRA -> (3, 2, 1, 128)
            ],
        );
        let (width, height, rgba) = dib_to_rgba(&dib).expect("the DIB is valid");
        assert_eq!((width, height), (2, 1));
        assert_eq!(&rgba[..8], &[30, 20, 10, 255, 3, 2, 1, 128]);
    }

    #[test]
    fn dib_32_bpp_with_all_zero_alpha_becomes_opaque() {
        let dib = dib_with_pixels(1, 1, 32, &[5, 6, 7, 0]);
        let (_, _, rgba) = dib_to_rgba(&dib).expect("the DIB is valid");
        assert_eq!(&rgba[..], &[7, 6, 5, 255], "a screenshot DIB is opaque");
    }

    #[test]
    fn dib_32_bpp_bitfields_with_standard_masks_converts_to_rgba() {
        // The standard BI_BITFIELDS masks: red 0x00FF0000, green 0x0000FF00,
        // blue 0x000000FF, with no alpha mask.
        let dib = dib_with_masks(
            2,
            -1,
            32,
            BI_BITFIELDS,
            &[0x00FF_0000, 0x0000_FF00, 0x0000_00FF],
            &[0x33, 0x22, 0x11, 0x00, 0x66, 0x55, 0x44, 0xFF],
        );
        let (width, height, rgba) = dib_to_rgba(&dib).expect("the DIB is valid");
        assert_eq!((width, height), (2, 1));
        assert_eq!(
            &rgba[..],
            &[0x11, 0x22, 0x33, 0xFF, 0x44, 0x55, 0x66, 0xFF],
            "the masks decode RGB and leave the image opaque"
        );
    }

    #[test]
    fn dib_16_bpp_bitfields_565_expands_to_rgba() {
        // 3 px: red, green, blue. A 16 bpp row is padded to eight bytes.
        let dib = dib_with_masks(
            3,
            -1,
            16,
            BI_BITFIELDS,
            &[0xF800, 0x07E0, 0x001F],
            &[
                0x00, 0xF8, // 0xF800 -> red
                0xE0, 0x07, // 0x07E0 -> green
                0x1F, 0x00, // 0x001F -> blue
                0x00, 0x00, // stride padding
            ],
        );
        let (width, height, rgba) = dib_to_rgba(&dib).expect("the DIB is valid");
        assert_eq!((width, height), (3, 1));
        assert_eq!(
            &rgba[..],
            &[255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255],
            "5-6-5 channels expand to full-range eight-bit values"
        );
    }

    #[test]
    fn dib_bitfields_respects_mixed_channel_order_and_alpha() {
        // Red is the low byte, blue the high byte, alpha the top byte.
        let dib = dib_with_masks(
            1,
            -1,
            32,
            BI_ALPHABITFIELDS,
            &[0x0000_00FF, 0x0000_FF00, 0x00FF_0000, 0xFF00_0000],
            &[0x44, 0x33, 0x22, 0x11],
        );
        let (_, _, rgba) = dib_to_rgba(&dib).expect("the DIB is valid");
        assert_eq!(&rgba[..], &[0x44, 0x33, 0x22, 0x11]);
    }

    #[test]
    fn dib_bitfields_all_zero_alpha_becomes_opaque() {
        let dib = dib_with_masks(
            1,
            -1,
            32,
            BI_ALPHABITFIELDS,
            &[0x00FF_0000, 0x0000_FF00, 0x0000_00FF, 0xFF00_0000],
            &[0x33, 0x22, 0x11, 0x00],
        );
        let (_, _, rgba) = dib_to_rgba(&dib).expect("the DIB is valid");
        assert_eq!(&rgba[..], &[0x11, 0x22, 0x33, 0xFF]);
    }

    #[test]
    fn dib_bitfields_reads_masks_inside_a_v4_header() {
        // A 108-byte BITMAPV4HEADER keeps the masks at offsets 40..52 and the
        // pixels start at the header size.
        let mut dib = vec![0u8; 108];
        dib[0..4].copy_from_slice(&108u32.to_le_bytes());
        dib[4..8].copy_from_slice(&1i32.to_le_bytes());
        dib[8..12].copy_from_slice(&(-1i32).to_le_bytes());
        dib[12..14].copy_from_slice(&1u16.to_le_bytes());
        dib[14..16].copy_from_slice(&32u16.to_le_bytes());
        dib[16..20].copy_from_slice(&BI_BITFIELDS.to_le_bytes());
        dib[40..44].copy_from_slice(&0x00FF_0000u32.to_le_bytes());
        dib[44..48].copy_from_slice(&0x0000_FF00u32.to_le_bytes());
        dib[48..52].copy_from_slice(&0x0000_00FFu32.to_le_bytes());
        dib.extend_from_slice(&[0x33, 0x22, 0x11, 0xFF]);
        let (_, _, rgba) = dib_to_rgba(&dib).expect("the DIB is valid");
        assert_eq!(&rgba[..], &[0x11, 0x22, 0x33, 0xFF]);
    }

    #[test]
    fn dib_bitfields_rejects_unsupported_masks() {
        let pixels = [0u8; 4];
        assert!(
            dib_to_rgba(&dib_with_masks(
                1,
                -1,
                32,
                BI_BITFIELDS,
                &[0x00FF_00FF, 0x0000_FF00, 0x0000_00FF],
                &pixels,
            ))
            .is_none(),
            "overlapping masks are rejected"
        );
        assert!(
            dib_to_rgba(&dib_with_masks(
                1,
                -1,
                32,
                BI_BITFIELDS,
                &[0x00FF_0001, 0x0000_FF00, 0x0000_00FF],
                &pixels,
            ))
            .is_none(),
            "a non-contiguous mask is rejected"
        );
        assert!(
            dib_to_rgba(&dib_with_masks(
                1,
                -1,
                16,
                BI_BITFIELDS,
                &[0x00FF_0000, 0x0000_FF00, 0x0000_00FF],
                &[0; 4],
            ))
            .is_none(),
            "masks wider than a 16-bit pixel are rejected"
        );
        assert!(
            dib_to_rgba(&dib_with_masks(
                1,
                -1,
                8,
                BI_BITFIELDS,
                &[0x0000_00E0, 0x0000_001C, 0x0000_0003],
                &[0; 4],
            ))
            .is_none(),
            "an unsupported bit depth is rejected"
        );
    }

    #[test]
    fn dib_24_bpp_ignores_stride_padding() {
        // 1 px at 24 bpp has a 4-byte stride: three colour bytes and one pad.
        let dib = dib_with_pixels(1, 1, 24, &[9, 8, 7, 123]);
        let (_, _, rgba) = dib_to_rgba(&dib).expect("the DIB is valid");
        assert_eq!(&rgba[..], &[7, 8, 9, 255]);
    }

    #[test]
    fn dib_bounds_rejects_unsupported_and_truncated_data() {
        assert!(dib_bounds(&[]).is_none(), "an empty buffer is rejected");

        let mut short_header = dib_with_pixels(1, 1, 32, &[0, 0, 0, 255]);
        short_header[0..4].copy_from_slice(&39u32.to_le_bytes());
        assert!(dib_bounds(&short_header).is_none(), "biSize below 40");

        let mut no_planes = dib_with_pixels(1, 1, 32, &[0, 0, 0, 255]);
        no_planes[12..14].copy_from_slice(&0u16.to_le_bytes());
        assert!(dib_bounds(&no_planes).is_none(), "one plane is required");

        assert!(
            dib_bounds(&dib_with_pixels(1, 1, 8, &[0, 0, 0, 0])).is_none(),
            "8 bpp is rejected"
        );

        let mut rle = dib_with_pixels(1, 1, 32, &[0, 0, 0, 255]);
        rle[16..20].copy_from_slice(&1u32.to_le_bytes());
        assert!(dib_bounds(&rle).is_none(), "non-BI_RGB is rejected");

        assert!(
            dib_bounds(&dib_with_pixels(4097, 1, 32, &[])).is_none(),
            "a side over 4096 is rejected"
        );
        assert!(
            dib_bounds(&dib_with_pixels(1, 4097, 32, &[])).is_none(),
            "the height budget is symmetric"
        );
        assert!(
            dib_bounds(&dib_with_pixels(2, 2, 32, &[0, 0, 0, 255])).is_none(),
            "truncated pixel data is rejected"
        );

        let mut header_overrun = dib_with_pixels(1, 1, 32, &[0, 0, 0, 255]);
        header_overrun[0..4].copy_from_slice(&4096u32.to_le_bytes());
        assert!(
            dib_bounds(&header_overrun).is_none(),
            "a header larger than the buffer is rejected"
        );
    }

    #[test]
    fn dib_size_limit_accepts_up_to_thirty_two_mib() {
        assert!(!dib_within_limit(0), "an empty DIB has no image");
        assert!(dib_within_limit(1));
        assert!(dib_within_limit(MAX_DIB_BYTES));
        assert!(!dib_within_limit(MAX_DIB_BYTES + 1));
        assert_eq!(MAX_DIB_BYTES, 32 * 1024 * 1024);
    }

    #[test]
    fn thumb_downscales_with_an_integer_area_average() {
        // 4 x 2: the left 2 x 2 block is red, the right 2 x 2 block is blue.
        let mut rgba = Vec::new();
        for _y in 0..2 {
            for x in 0..4 {
                if x < 2 {
                    rgba.extend_from_slice(&[255, 0, 0, 255]);
                } else {
                    rgba.extend_from_slice(&[0, 0, 255, 255]);
                }
            }
        }
        let (width, height, thumb) = rgba_to_thumb(4, 2, &rgba, 2);
        assert_eq!((width, height), (2, 1), "the longest side is capped");
        assert_eq!(&thumb[..], &[255, 0, 0, 255, 0, 0, 255, 255]);
    }

    #[test]
    fn thumb_keeps_images_that_already_fit() {
        let rgba = [1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
        let (width, height, thumb) = rgba_to_thumb(2, 2, &rgba, 128);
        assert_eq!((width, height), (2, 2));
        assert_eq!(&thumb[..], &rgba[..]);

        let (width, height, thumb) = rgba_to_thumb(0, 0, &[], 128);
        assert_eq!((width, height), (0, 0));
        assert!(thumb.is_empty(), "an invalid buffer has no thumbnail");
    }
}
