//! Directory watching for the filename index.
//!
//! Live builds use `ReadDirectoryChangesW` on bounded 64 KiB overlapped
//! buffers. Overflow, parse failure or a watch error becomes an event the
//! service turns into a stale state and bounded rescan. Tests use
//! [`FakeWatcher`] and the pure buffer parser; no real watcher runs in tests or
//! headless scenes.

#![allow(unsafe_code)]

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use super::super::sanitize::MAX_NOTICE_CHARS;
use super::walk::is_excluded_path;

/// Bounded notification buffer per watched root (64 KiB).
pub const WATCH_BUFFER_BYTES: usize = 64 * 1024;

/// One normalized change from a watcher or journal delta.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WatchEvent {
    /// A file or folder appeared.
    Created {
        /// Absolute path under a watched root.
        path: PathBuf,
        /// Whether the new entry is a folder.
        is_dir: bool,
    },
    /// An entry's metadata changed; treated as an upsert.
    Modified {
        /// Absolute path under a watched root.
        path: PathBuf,
        /// Whether the entry is a folder.
        is_dir: bool,
    },
    /// An entry was removed.
    Deleted {
        /// Absolute path under a watched root.
        path: PathBuf,
    },
    /// An entry was renamed inside the watched roots.
    Renamed {
        /// Previous absolute path.
        from: PathBuf,
        /// New absolute path.
        to: PathBuf,
        /// Whether the entry is a folder.
        is_dir: bool,
    },
    /// Changes were lost because the watcher buffer overflowed.
    Overflow,
    /// The watcher stopped with an error.
    Failed {
        /// Bounded human-readable reason.
        reason: String,
    },
}

/// Callback the watcher invokes for each event.
pub type WatchSink = Arc<dyn Fn(WatchEvent) + Send + Sync>;

/// One running watcher session; dropping it stops the underlying watches.
pub trait WatchSession: Send {
    /// Stop watching and wait for watcher threads to finish.
    fn stop(&mut self);
}

/// Watcher factory seam used by the index service and fake tests.
pub trait Watcher: Send + Sync {
    /// Start watching every root, delivering filtered events to `sink`.
    ///
    /// # Errors
    ///
    /// Returns a human-readable reason when no root could be watched.
    fn start(
        &self,
        roots: &[PathBuf],
        extra_exclusions: &[String],
        sink: WatchSink,
    ) -> Result<Box<dyn WatchSession>, String>;
}

/// Filter one event against roots and exclusions, converting boundary renames.
///
/// A rename from an excluded path becomes a create at the destination; a
/// rename into an excluded path becomes a delete at the source.
#[must_use]
pub fn filter_event(
    event: &WatchEvent,
    roots: &[PathBuf],
    extra_exclusions: &[String],
) -> Option<WatchEvent> {
    match event {
        WatchEvent::Created { path, is_dir } => {
            if is_excluded_path(path, roots, extra_exclusions) {
                None
            } else {
                Some(WatchEvent::Created {
                    path: path.clone(),
                    is_dir: *is_dir,
                })
            }
        }
        WatchEvent::Modified { path, is_dir } => {
            if is_excluded_path(path, roots, extra_exclusions) {
                None
            } else {
                Some(WatchEvent::Modified {
                    path: path.clone(),
                    is_dir: *is_dir,
                })
            }
        }
        WatchEvent::Deleted { path } => {
            if is_excluded_path(path, roots, extra_exclusions) {
                None
            } else {
                Some(WatchEvent::Deleted { path: path.clone() })
            }
        }
        WatchEvent::Renamed { from, to, is_dir } => {
            let from_excluded = is_excluded_path(from, roots, extra_exclusions);
            let to_excluded = is_excluded_path(to, roots, extra_exclusions);
            match (from_excluded, to_excluded) {
                (true, true) => None,
                (true, false) => Some(WatchEvent::Created {
                    path: to.clone(),
                    is_dir: *is_dir,
                }),
                (false, true) => Some(WatchEvent::Deleted { path: from.clone() }),
                (false, false) => Some(WatchEvent::Renamed {
                    from: from.clone(),
                    to: to.clone(),
                    is_dir: *is_dir,
                }),
            }
        }
        WatchEvent::Overflow => Some(WatchEvent::Overflow),
        WatchEvent::Failed { reason } => {
            let bounded: String = reason.chars().take(MAX_NOTICE_CHARS).collect();
            Some(WatchEvent::Failed { reason: bounded })
        }
    }
}

/// File action encoded in a `FILE_NOTIFY_INFORMATION` record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotifyAction {
    /// File or directory added.
    Added,
    /// File or directory removed.
    Removed,
    /// File or directory modified.
    Modified,
    /// Rename source name.
    RenamedOld,
    /// Rename destination name.
    RenamedNew,
}

/// One parsed `FILE_NOTIFY_INFORMATION` record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotifyEntry {
    /// Parsed action.
    pub action: NotifyAction,
    /// Leaf name relative to the watched root.
    pub name: String,
}

/// Why a notification buffer could not be parsed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WatchParseError {
    /// The record header was truncated.
    Truncated,
    /// A next-entry offset was invalid or did not advance.
    BadOffset,
    /// A file name length was zero, odd or past the buffer end.
    BadLength,
}

impl fmt::Display for WatchParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => formatter.write_str("notification record header is truncated"),
            Self::BadOffset => formatter.write_str("notification offset is invalid"),
            Self::BadLength => formatter.write_str("notification file name length is invalid"),
        }
    }
}

impl std::error::Error for WatchParseError {}

const NOTIFY_HEADER_LEN: usize = 12;

/// Parse a bounded `ReadDirectoryChangesW` buffer into raw records.
///
/// # Errors
///
/// Returns [`WatchParseError`] for a truncated header, an invalid next-entry
/// offset or a malformed UTF-16 name length.
pub fn parse_notify_buffer(buffer: &[u8]) -> Result<Vec<NotifyEntry>, WatchParseError> {
    let mut entries = Vec::new();
    let mut offset = 0usize;
    loop {
        let header = buffer
            .get(offset..offset.saturating_add(NOTIFY_HEADER_LEN))
            .ok_or(WatchParseError::Truncated)?;
        let next = u32::from_le_bytes([header[0], header[1], header[2], header[3]]) as usize;
        let action = u32::from_le_bytes([header[4], header[5], header[6], header[7]]);
        let name_len = u32::from_le_bytes([header[8], header[9], header[10], header[11]]) as usize;
        if name_len == 0 || !name_len.is_multiple_of(2) {
            return Err(WatchParseError::BadLength);
        }
        let name_start = offset + NOTIFY_HEADER_LEN;
        let name_end = name_start
            .checked_add(name_len)
            .ok_or(WatchParseError::BadLength)?;
        let raw_name = buffer
            .get(name_start..name_end)
            .ok_or(WatchParseError::BadLength)?;
        let mut units = Vec::with_capacity(name_len / 2);
        let (chunks, _) = raw_name.as_chunks::<2>();
        for chunk in chunks {
            units.push(u16::from_le_bytes(*chunk));
        }
        let name = String::from_utf16_lossy(&units);
        let name = name.trim_end_matches('\0').to_owned();
        if name.is_empty() {
            return Err(WatchParseError::BadLength);
        }
        let parsed = match action {
            1 => Some(NotifyAction::Added),
            2 => Some(NotifyAction::Removed),
            3 => Some(NotifyAction::Modified),
            4 => Some(NotifyAction::RenamedOld),
            5 => Some(NotifyAction::RenamedNew),
            _ => None,
        };
        if let Some(action) = parsed {
            entries.push(NotifyEntry { action, name });
        }
        if next == 0 {
            break;
        }
        if next < NOTIFY_HEADER_LEN {
            return Err(WatchParseError::BadOffset);
        }
        offset = offset.checked_add(next).ok_or(WatchParseError::BadOffset)?;
        if offset >= buffer.len() {
            return Err(WatchParseError::BadOffset);
        }
    }
    Ok(entries)
}

/// Fake watcher seam: tests push events into the active sink with `emit`.
#[derive(Clone, Default)]
pub struct FakeWatcher {
    inner: Arc<Mutex<FakeWatcherState>>,
}

#[derive(Default)]
struct FakeWatcherState {
    sink: Option<WatchSink>,
    start_error: Option<String>,
    starts: usize,
    stops: usize,
    roots: Vec<PathBuf>,
}

impl FakeWatcher {
    /// Build an idle fake watcher.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Make the next `start` fail with `reason`, or clear the failure.
    pub fn set_start_error(&self, reason: Option<String>) {
        let mut state = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.start_error = reason;
    }

    /// Deliver one event to the current active sink, if any.
    pub fn emit(&self, event: WatchEvent) -> bool {
        let sink = {
            let state = self
                .inner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            state.sink.clone()
        };
        if let Some(sink) = sink {
            sink(event);
            true
        } else {
            false
        }
    }

    /// Number of times `start` succeeded.
    #[must_use]
    pub fn starts(&self) -> usize {
        let state = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.starts
    }

    /// Number of active sessions stopped.
    #[must_use]
    pub fn stops(&self) -> usize {
        let state = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.stops
    }

    /// Whether a session is currently active.
    #[must_use]
    pub fn is_active(&self) -> bool {
        let state = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.sink.is_some()
    }

    /// Roots passed to the last successful `start`.
    #[must_use]
    pub fn roots(&self) -> Vec<PathBuf> {
        let state = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.roots.clone()
    }
}

struct FakeSession {
    inner: Arc<Mutex<FakeWatcherState>>,
}

impl WatchSession for FakeSession {
    fn stop(&mut self) {
        let mut state = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if state.sink.take().is_some() {
            state.stops = state.stops.saturating_add(1);
        }
    }
}

impl Drop for FakeSession {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Watcher for FakeWatcher {
    fn start(
        &self,
        roots: &[PathBuf],
        _extra_exclusions: &[String],
        sink: WatchSink,
    ) -> Result<Box<dyn WatchSession>, String> {
        let mut state = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(reason) = &state.start_error {
            return Err(reason.clone());
        }
        state.sink = Some(sink);
        state.starts = state.starts.saturating_add(1);
        state.roots = roots.to_vec();
        Ok(Box::new(FakeSession {
            inner: Arc::clone(&self.inner),
        }))
    }
}

/// Real directory watcher; live builds only.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemWatcher;

impl Watcher for SystemWatcher {
    fn start(
        &self,
        roots: &[PathBuf],
        extra_exclusions: &[String],
        sink: WatchSink,
    ) -> Result<Box<dyn WatchSession>, String> {
        system_start(roots, extra_exclusions, sink)
    }
}

#[cfg(not(windows))]
fn system_start(
    _roots: &[PathBuf],
    _extra_exclusions: &[String],
    _sink: WatchSink,
) -> Result<Box<dyn WatchSession>, String> {
    Err(String::from(
        "directory watching is only available on Windows",
    ))
}

#[cfg(windows)]
fn system_start(
    roots: &[PathBuf],
    extra_exclusions: &[String],
    sink: WatchSink,
) -> Result<Box<dyn WatchSession>, String> {
    if roots.is_empty() {
        return Err(String::from("no folders to watch"));
    }
    let stop = Arc::new(AtomicBool::new(false));
    // SAFETY: creates an unnamed manual-reset event with no pointer arguments;
    // the returned handle is owned here and closed on every exit path.
    let stop_event = unsafe { CreateEventW(None, true, false, PCWSTR::null()) }
        .map_err(|error| format!("stop event failed: {error}"))?;
    let stop_event_raw = stop_event.0 as usize;
    let mut opened: Vec<(usize, usize, PathBuf)> = Vec::new();
    for root in roots {
        let wide: Vec<u16> = root
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        // SAFETY: `wide` is a NUL-terminated UTF-16 buffer that outlives the
        // call; the returned handle is owned and closed on every exit path.
        let dir_handle = match unsafe {
            CreateFileW(
                PCWSTR(wide.as_ptr()),
                FILE_LIST_DIRECTORY.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED,
                None,
            )
        } {
            Ok(handle) => handle,
            Err(error) => {
                close_opened(&mut opened);
                // SAFETY: closes the stop event opened above exactly once.
                unsafe {
                    let _ = CloseHandle(stop_event);
                }
                return Err(format!("could not watch {}: {error}", root.display()));
            }
        };
        // SAFETY: creates an unnamed auto-reset event with no pointer
        // arguments; the handle is owned here and closed on every exit path.
        let io_event = match unsafe { CreateEventW(None, false, false, PCWSTR::null()) } {
            Ok(event) => event,
            Err(error) => {
                // SAFETY: closes the directory handle just opened, before it is
                // stored in `opened`.
                unsafe {
                    let _ = CloseHandle(dir_handle);
                }
                close_opened(&mut opened);
                // SAFETY: closes the stop event opened above exactly once.
                unsafe {
                    let _ = CloseHandle(stop_event);
                }
                return Err(format!("watch event failed: {error}"));
            }
        };
        opened.push((dir_handle.0 as usize, io_event.0 as usize, root.clone()));
    }
    let mut watches: Vec<RawWatch> = Vec::new();
    for (dir_raw, io_raw, root) in opened {
        let thread_root = root.clone();
        let thread_extra = extra_exclusions.to_vec();
        let thread_sink = Arc::clone(&sink);
        let thread_stop = Arc::clone(&stop);
        let spawned = thread::Builder::new()
            .name(String::from("openotch-file-watch"))
            .spawn(move || {
                watch_thread(WatchThread {
                    dir_handle: dir_raw,
                    io_event: io_raw,
                    stop_event: stop_event_raw,
                    root: thread_root,
                    extra_exclusions: thread_extra,
                    sink: thread_sink,
                    stop: thread_stop,
                });
            });
        let thread = match spawned {
            Ok(thread) => thread,
            Err(error) => {
                shutdown_raw_watches(&stop, stop_event_raw, &mut watches);
                // SAFETY: these handles were opened above and are not stored in
                // `watches`; each is closed exactly once here, and the stop
                // event is not used after this return.
                unsafe {
                    let _ = CloseHandle(raw_handle(io_raw));
                    let _ = CloseHandle(raw_handle(dir_raw));
                    let _ = CloseHandle(stop_event);
                }
                return Err(format!("watch thread failed: {error}"));
            }
        };
        watches.push(RawWatch {
            dir_handle: dir_raw,
            io_event: io_raw,
            thread: Some(thread),
        });
    }
    Ok(Box::new(SystemSession {
        stop,
        stop_event: stop_event_raw,
        watches,
        stopped: false,
    }))
}

#[cfg(windows)]
fn close_opened(opened: &mut Vec<(usize, usize, PathBuf)>) {
    for (dir, event, _) in opened.drain(..) {
        // SAFETY: `event` and `dir` are distinct handles opened by
        // `system_start` for roots whose threads were never spawned; each is
        // closed once as it is drained from the list.
        unsafe {
            let _ = CloseHandle(raw_handle(event));
            let _ = CloseHandle(raw_handle(dir));
        }
    }
}

#[cfg(windows)]
fn shutdown_raw_watches(stop: &Arc<AtomicBool>, stop_event: usize, watches: &mut Vec<RawWatch>) {
    stop.store(true, Ordering::Release);
    // SAFETY: `stop_event` is the live event handle owned by the caller until
    // `shutdown_raw_watches` returns.
    unsafe {
        let _ = SetEvent(raw_handle(stop_event));
    }
    for watch in watches.iter() {
        // SAFETY: each directory handle stays open until after its thread
        // joins below; cancels any pending overlapped read.
        unsafe {
            let _ = CancelIoEx(raw_handle(watch.dir_handle), None);
        }
    }
    for mut watch in watches.drain(..) {
        if let Some(thread) = watch.thread.take() {
            let _ = thread.join();
        }
        // SAFETY: the watch thread has been joined, so no other thread uses
        // these handles; each is closed exactly once.
        unsafe {
            let _ = CloseHandle(raw_handle(watch.io_event));
            let _ = CloseHandle(raw_handle(watch.dir_handle));
        }
    }
}

#[cfg(windows)]
struct RawWatch {
    dir_handle: usize,
    io_event: usize,
    thread: Option<JoinHandle<()>>,
}

#[cfg(windows)]
struct SystemSession {
    stop: Arc<AtomicBool>,
    stop_event: usize,
    watches: Vec<RawWatch>,
    stopped: bool,
}

#[cfg(windows)]
impl WatchSession for SystemSession {
    fn stop(&mut self) {
        if self.stopped {
            return;
        }
        self.stopped = true;
        self.stop.store(true, Ordering::Release);
        // SAFETY: `stop_event` is the live event created by `system_start`
        // and closed only after every thread join below.
        unsafe {
            let _ = SetEvent(raw_handle(self.stop_event));
        }
        for mut watch in self.watches.drain(..) {
            // SAFETY: the directory handle stays open until after the join
            // below; cancels any pending overlapped read.
            unsafe {
                let _ = CancelIoEx(raw_handle(watch.dir_handle), None);
            }
            if let Some(thread) = watch.thread.take() {
                let _ = thread.join();
            }
            // SAFETY: the watch thread has been joined; the handles are no
            // longer used and are closed exactly once.
            unsafe {
                let _ = CloseHandle(raw_handle(watch.io_event));
                let _ = CloseHandle(raw_handle(watch.dir_handle));
            }
        }
        // SAFETY: all watch threads are joined; the stop event is closed once
        // and not used again because `stopped` guards repeated stop calls.
        unsafe {
            let _ = CloseHandle(raw_handle(self.stop_event));
        }
    }
}

#[cfg(windows)]
impl Drop for SystemSession {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(windows)]
struct WatchThread {
    dir_handle: usize,
    io_event: usize,
    stop_event: usize,
    root: PathBuf,
    extra_exclusions: Vec<String>,
    sink: WatchSink,
    stop: Arc<AtomicBool>,
}

#[cfg(windows)]
fn watch_thread(args: WatchThread) {
    use std::sync::atomic::Ordering as AtomicOrdering;

    let filter = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME;
    let mut buffer = vec![0u8; WATCH_BUFFER_BYTES];
    let root_slice = std::slice::from_ref(&args.root);
    loop {
        if args.stop.load(AtomicOrdering::Acquire) {
            break;
        }
        let mut overlapped = OVERLAPPED {
            hEvent: raw_handle(args.io_event),
            ..OVERLAPPED::default()
        };
        // SAFETY: `dir_handle` is a live overlapped directory handle;
        // `buffer` and `overlapped` live for the whole iteration and are not
        // reused until the request completes or is drained below.
        let started = unsafe {
            ReadDirectoryChangesW(
                raw_handle(args.dir_handle),
                buffer.as_mut_ptr().cast(),
                buffer.len() as u32,
                true,
                filter,
                None,
                Some(&mut overlapped),
                None,
            )
        };
        if let Err(error) = started {
            let low = error.code().0 as u32 & 0xFFFF;
            if low != 997 {
                if !args.stop.load(AtomicOrdering::Acquire) {
                    (args.sink)(WatchEvent::Failed {
                        reason: bound_reason(&format!("directory watch failed: {error}")),
                    });
                }
                break;
            }
            // ERROR_IO_PENDING (997) is the normal overlapped result; the
            // completion event is waited on below.
        }
        let handles = [raw_handle(args.stop_event), raw_handle(args.io_event)];
        // SAFETY: both event handles are live for this thread's lifetime.
        let waited = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
        if waited == WAIT_OBJECT_0 {
            // SAFETY: this thread issued the pending read on `dir_handle`
            // with `&overlapped`; both are still live in this frame.
            unsafe {
                drain_cancelled_overlapped(args.dir_handle, &overlapped);
            }
            break;
        }
        if waited == WAIT_FAILED {
            // SAFETY: the read is still pending on this live handle; draining
            // it keeps the kernel from touching the stack `overlapped` after
            // this frame is gone.
            unsafe {
                drain_cancelled_overlapped(args.dir_handle, &overlapped);
            }
            if !args.stop.load(AtomicOrdering::Acquire) {
                (args.sink)(WatchEvent::Failed {
                    reason: String::from("directory watch wait failed"),
                });
            }
            break;
        }
        let mut transferred = 0u32;
        // SAFETY: the wait above observed the completion event for this
        // overlapped request on `dir_handle`, so the result refers to it.
        match unsafe {
            GetOverlappedResult(
                raw_handle(args.dir_handle),
                &overlapped,
                &mut transferred,
                false,
            )
        } {
            Ok(()) => {}
            Err(error) => {
                if args.stop.load(AtomicOrdering::Acquire) {
                    break;
                }
                let low = error.code().0 as u32 & 0xFFFF;
                if low == 1022 {
                    (args.sink)(WatchEvent::Overflow);
                    continue;
                }
                (args.sink)(WatchEvent::Failed {
                    reason: bound_reason(&format!("directory watch read failed: {error}")),
                });
                break;
            }
        }
        if transferred == 0 {
            (args.sink)(WatchEvent::Overflow);
            continue;
        }
        let length = (transferred as usize).min(buffer.len());
        match parse_notify_buffer(&buffer[..length]) {
            Ok(entries) => {
                for event in raw_events(&args.root, entries) {
                    if let Some(filtered) = filter_event(&event, root_slice, &args.extra_exclusions)
                    {
                        (args.sink)(filtered);
                    }
                }
            }
            Err(_) => {
                (args.sink)(WatchEvent::Overflow);
            }
        }
    }
}

#[cfg(windows)]
fn raw_events(root: &Path, entries: Vec<NotifyEntry>) -> Vec<WatchEvent> {
    let mut events = Vec::new();
    let mut iter = entries.into_iter().peekable();
    while let Some(entry) = iter.next() {
        match entry.action {
            NotifyAction::Added => {
                let path = root.join(entry.name);
                let is_dir = live_is_dir(&path);
                events.push(WatchEvent::Created { path, is_dir });
            }
            NotifyAction::Removed => {
                events.push(WatchEvent::Deleted {
                    path: root.join(entry.name),
                });
            }
            NotifyAction::Modified => {
                let path = root.join(entry.name);
                let is_dir = live_is_dir(&path);
                events.push(WatchEvent::Modified { path, is_dir });
            }
            NotifyAction::RenamedOld => {
                if matches!(iter.peek(), Some(next) if next.action == NotifyAction::RenamedNew) {
                    if let Some(next) = iter.next() {
                        let to = root.join(next.name);
                        let is_dir = live_is_dir(&to);
                        events.push(WatchEvent::Renamed {
                            from: root.join(entry.name),
                            to,
                            is_dir,
                        });
                    }
                } else {
                    events.push(WatchEvent::Deleted {
                        path: root.join(entry.name),
                    });
                }
            }
            NotifyAction::RenamedNew => {
                let path = root.join(entry.name);
                let is_dir = live_is_dir(&path);
                events.push(WatchEvent::Created { path, is_dir });
            }
        }
    }
    events
}

#[cfg(windows)]
fn live_is_dir(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|metadata| metadata.is_dir())
}

#[cfg(windows)]
fn bound_reason(reason: &str) -> String {
    reason.chars().take(MAX_NOTICE_CHARS).collect()
}

#[cfg(windows)]
fn raw_handle(value: usize) -> windows::Win32::Foundation::HANDLE {
    windows::Win32::Foundation::HANDLE(value as *mut std::ffi::c_void)
}

/// Cancel an in-flight overlapped watch read and wait for its completion.
///
/// # Safety
///
/// `dir_handle` must be a live directory handle for the pending
/// `ReadDirectoryChangesW` operation that referenced `overlapped`, and
/// `overlapped` must remain valid until this function returns.
#[cfg(windows)]
unsafe fn drain_cancelled_overlapped(dir_handle: usize, overlapped: &OVERLAPPED) {
    // SAFETY: the caller guarantees the handle is live and owns the pending
    // overlapped read; cancelling an already completed request is a no-op.
    let _ = unsafe { CancelIoEx(raw_handle(dir_handle), Some(overlapped)) };
    let mut ignored = 0u32;
    // SAFETY: the request was issued on this live handle with this overlapped
    // structure; waiting for completion guarantees the kernel has finished
    // writing the overlapped status before the caller's stack frame goes away.
    let _ = unsafe { GetOverlappedResult(raw_handle(dir_handle), overlapped, &mut ignored, true) };
}

#[cfg(windows)]
use std::os::windows::ffi::OsStrExt;
#[cfg(windows)]
use windows::Win32::Foundation::{CloseHandle, WAIT_FAILED, WAIT_OBJECT_0};
#[cfg(windows)]
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OVERLAPPED, FILE_LIST_DIRECTORY,
    FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME, FILE_SHARE_DELETE, FILE_SHARE_READ,
    FILE_SHARE_WRITE, OPEN_EXISTING, ReadDirectoryChangesW,
};
#[cfg(windows)]
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
#[cfg(windows)]
use windows::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects};
#[cfg(windows)]
use windows::core::PCWSTR;

#[cfg(test)]
#[path = "watch_tests.rs"]
mod tests;
