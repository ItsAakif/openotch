//! Event-driven text clipboard watcher.
//!
//! One background thread registers a message-only window class, creates an
//! `HWND_MESSAGE` window and adds it to the clipboard format listener list. The
//! thread then blocks in `GetMessageW`; Windows posts `WM_CLIPBOARDUPDATE` to the
//! window whenever the clipboard changes. The handler opens the clipboard, reads
//! `CF_UNICODETEXT`, copies the UTF-16 string into a Rust `String` and sends it
//! on the caller's channel. Images, files and every other format are ignored.
//!
//! The watcher is text-only and memory-only: it never writes the clipboard and
//! never touches the disk. Text is capped at [`MAX_TEXT_CHARS`] and empty text is
//! skipped. There is no per-event logging; a closed receiver stops the thread.
//!
//! The same module owns the copy worker behind [`ClipboardService::start_copy`].
//! Its thread replaces the clipboard's `CF_UNICODETEXT` once per message and
//! stops when the sender is dropped; it never polls.
#![allow(unsafe_code)]

use std::fmt;
use std::mem::size_of;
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

/// Longest text copied out of one clipboard update, in UTF-16 code units.
///
/// Bounds the allocation and the send; a larger paste is truncated rather than
/// rejected so the newest text still reaches the panel.
const MAX_TEXT_CHARS: usize = 16_384;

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

/// Start the text clipboard watcher and return once the listener is installed.
///
/// The watcher sends one `String` per non-empty clipboard update. The channel
/// buffers updates, so the receiver may be created before or after this call.
/// The thread lives for the rest of the process and stops if the receiver is
/// dropped.
///
/// # Errors
///
/// Returns [`ClipboardError::Spawn`] when the thread cannot start,
/// [`ClipboardError::Window`] when the message-only window cannot be created, or
/// [`ClipboardError::Listener`] when `AddClipboardFormatListener` fails.
pub fn watch(sender: Sender<String>) -> Result<(), ClipboardError> {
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
    /// Start the copy worker and return its text channel.
    ///
    /// Each `String` sent on the channel replaces the clipboard's
    /// `CF_UNICODETEXT`. The worker stops when the sender is dropped, and it
    /// never polls.
    ///
    /// # Errors
    ///
    /// Returns [`ClipboardError::Spawn`] when the worker thread cannot start.
    pub fn start_copy() -> Result<Sender<String>, ClipboardError> {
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

/// Write each received string to the clipboard until the channel closes.
fn run_copy(messages: Receiver<String>) {
    while let Ok(text) = messages.recv() {
        write_clipboard_text(&text);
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

/// Encode `text` as UTF-16 code units, without a NUL terminator.
fn utf16_bytes(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// Create the message-only window, add the listener and pump messages.
fn run(sender: Sender<String>, ready: Sender<Result<(), ClipboardError>>) {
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
            && let Some(text) = read_clipboard_text()
            && sender.send(text).is_err()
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

/// Encode a static string as a null-terminated UTF-16 buffer.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
