//! OLE file-drop bridge for Rune overlay windows.
//!
//! Rune installs its OLE drop target only on standard window hosts, so a live
//! Openotch overlay never receives Explorer file drops through the runtime.
//! This module registers a minimal COM IDropTarget on the own-process overlay
//! while Shelf Files is accepting, reads bounded CF_HDROP paths on its worker
//! thread, and forwards hover and drop events to the UI thread over a bounded
//! channel. Undecorated Rune/winit overlays keep WS_CAPTION, so the overlay is
//! matched by exact title plus tool-window, topmost and layered-or-no-redirection
//! markers; the worker blocks on its message queue and never polls. Tests use
//! pure filters and a fake channel, never OLE or real windows.
//!
//! Round-12 target conflict: Rune's overlay leaves winit drag-and-drop enabled,
//! so winit registers its own (unused) OLE drop target on every overlay HWND at
//! creation. Our `RegisterDragDrop` would fail with
//! `DRAGDROP_E_ALREADYREGISTERED`, so the worker must revoke any pre-existing
//! target before registering ours; `RevokeDragDrop` from the worker removes the
//! winit handler even though it may report `RPC_E_WRONG_THREAD` because the UI
//! thread registered it. A best-effort diagnostic trace is written by the
//! worker thread only to `%LOCALAPPDATA%\Openotch\drop.log`.

#![allow(unsafe_code)]

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, SyncSender};

/// Most files one drop accepts; matches the Shelf's own file cap.
pub const MAX_DROP_FILES: usize = 64;
/// Bound on raw CF_HDROP entries read before filtering, so a huge selection
/// cannot make the OLE thread read unbounded path strings.
#[cfg(target_os = "windows")]
const MAX_RAW_DROP_ENTRIES: usize = MAX_DROP_FILES * 4;
/// Longest single dropped path accepted, in UTF-16 code units.
#[cfg(target_os = "windows")]
const MAX_DROP_PATH_CHARS: usize = 32_768;
/// Capacity of the bounded worker-to-UI event queue.
const EVENT_QUEUE_CAPACITY: usize = 16;

/// One event the drop worker sends to the UI thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShelfDropEvent {
    /// A file drag entered, stayed over, or left the overlay.
    Hover(bool),
    /// Regular files were dropped; the UI thread validates and adds them.
    Files(Vec<PathBuf>),
}

/// Why the shelf drop bridge could not start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DropBridgeError {
    /// The OLE apartment or worker thread is unavailable, with the reason.
    Unavailable(String),
}

impl fmt::Display for DropBridgeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable(reason) => write!(formatter, "{reason}"),
        }
    }
}

impl std::error::Error for DropBridgeError {}

/// State shared between the UI handle, the worker and the COM callbacks.
struct DropShared {
    accepting: AtomicBool,
    registered: AtomicBool,
    shutting_down: AtomicBool,
    hovering: AtomicBool,
    thread_id: AtomicU32,
    events: SyncSender<ShelfDropEvent>,
    waker: Arc<dyn Fn() + Send + Sync>,
}

impl DropShared {
    /// Replace the accepting flag, returning whether it changed.
    fn set_accepting(&self, accepting: bool) -> bool {
        let previous = self.accepting.swap(accepting, Ordering::AcqRel);
        if !accepting {
            self.set_hover(false);
        }
        previous != accepting
    }

    /// Emit one event without blocking; wake the UI thread only on success.
    fn emit(&self, event: ShelfDropEvent) -> bool {
        if self.events.try_send(event).is_ok() {
            (self.waker)();
            true
        } else {
            false
        }
    }

    /// Report hover transitions once, only while accepting.
    fn set_hover(&self, over: bool) {
        let next = over && self.accepting.load(Ordering::Acquire);
        if self.hovering.swap(next, Ordering::AcqRel) != next {
            let _ = self.emit(ShelfDropEvent::Hover(next));
        }
    }

    /// Deliver dropped paths when accepting; false when rejected or full.
    fn deliver_files(&self, paths: Vec<PathBuf>) -> bool {
        if paths.is_empty() || !self.accepting.load(Ordering::Acquire) {
            return false;
        }
        self.emit(ShelfDropEvent::Files(paths))
    }
}

/// Handle to the live shelf drop worker; dropping or shutting it down revokes.
pub struct ShelfDropBridge {
    shared: Arc<DropShared>,
}

impl ShelfDropBridge {
    /// Whether an OLE drag target is currently registered on the overlay.
    #[must_use]
    pub fn is_registered(&self) -> bool {
        self.shared.registered.load(Ordering::Acquire)
    }

    /// Accept or stop accepting file drops; idempotent and non-blocking.
    pub fn set_accepting(&self, accepting: bool) {
        if self.shared.set_accepting(accepting) {
            self.post_wake();
        }
    }

    /// Ask the worker to re-check its window registration, for example after
    /// a display change or when the overlay window appears.
    pub fn refresh(&self) {
        self.post_wake();
    }

    /// Stop the worker and revoke the OLE registration; idempotent.
    pub fn shutdown(&self) {
        self.shared.shutting_down.store(true, Ordering::Release);
        self.shared.set_accepting(false);
        self.post_wake();
    }

    fn post_wake(&self) {
        let thread_id = self.shared.thread_id.load(Ordering::Acquire);
        if thread_id == 0 {
            return;
        }
        #[cfg(target_os = "windows")]
        imp::post_wake(thread_id);
    }
}

impl Drop for ShelfDropBridge {
    fn drop(&mut self) {
        self.shutdown();
    }
}

// Win32 extended window styles used by the pure overlay matcher.
const EX_STYLE_TOOLWINDOW: u32 = 0x0000_0080;
const EX_STYLE_TOPMOST: u32 = 0x0000_0008;
const EX_STYLE_LAYERED: u32 = 0x0008_0000;
const EX_STYLE_NOREDIRECTIONBITMAP: u32 = 0x0020_0000;

/// One candidate top-level window reduced to what the overlay lookup needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct WindowCandidate<'a> {
    pid: u32,
    visible: bool,
    title: &'a str,
    ex_style: u32,
}

/// Whether this window is the own-process, visible overlay; undecorated
/// overlays keep `WS_CAPTION`, so matching requires the extended-style markers.
fn window_matches(candidate: &WindowCandidate<'_>, own_pid: u32, wanted_title: &str) -> bool {
    candidate.pid == own_pid
        && candidate.visible
        && candidate.title == wanted_title
        && (candidate.ex_style & EX_STYLE_TOOLWINDOW) != 0
        && (candidate.ex_style & EX_STYLE_TOPMOST) != 0
        && (candidate.ex_style & (EX_STYLE_LAYERED | EX_STYLE_NOREDIRECTIONBITMAP)) != 0
}

/// Keep bounded existing regular files from dropped paths, preserving order.
fn filter_drop_paths<I, F>(paths: I, is_regular_file: F, cap: usize) -> Vec<PathBuf>
where
    I: IntoIterator<Item = PathBuf>,
    F: Fn(&std::path::Path) -> bool,
{
    let mut kept = Vec::new();
    for path in paths {
        if kept.len() >= cap {
            break;
        }
        if path.as_os_str().is_empty() {
            continue;
        }
        if is_regular_file(&path) {
            kept.push(path);
        }
    }
    kept
}

/// Whether an OLE drag carrying files may target the overlay right now.
fn drop_allowed(accepting: bool, has_files: bool) -> bool {
    accepting && has_files
}

/// Start the shelf drop bridge for the overlay with `window_title`.
///
/// `on_event` is called from the worker thread after an event is queued; it
/// must only wake the UI, never block. Returns the bridge handle and the
/// bounded event receiver drained by the UI poll.
///
/// # Errors
///
/// Returns [`DropBridgeError::Unavailable`] when the OLE worker thread or
/// apartment cannot start.
pub fn start_shelf_drop_bridge(
    window_title: &'static str,
    on_event: Arc<dyn Fn() + Send + Sync>,
) -> Result<(ShelfDropBridge, Receiver<ShelfDropEvent>), DropBridgeError> {
    #[cfg(target_os = "windows")]
    {
        imp::start(window_title, on_event)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (window_title, on_event);
        Err(DropBridgeError::Unavailable(String::from(
            "the shelf drop bridge is only available on Windows",
        )))
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use std::ffi::c_void;
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use std::sync::mpsc::{self, SyncSender};
    use std::time::Duration;

    use windows::Win32::Foundation::{
        E_NOINTERFACE, E_POINTER, HWND, LPARAM, POINTL, S_OK, WPARAM,
    };
    use windows::Win32::System::Com::{
        DVASPECT_CONTENT, FORMATETC, IDataObject, STGMEDIUM, TYMED_HGLOBAL,
    };
    use windows::Win32::System::Ole::{
        CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE, IDropTarget, OleInitialize,
        OleUninitialize, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop,
    };
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, EnumWindows, GWL_EXSTYLE, GetMessageW, GetWindowLongPtrW, GetWindowTextW,
        GetWindowThreadProcessId, IsWindow, IsWindowVisible, MSG, PM_NOREMOVE, PeekMessageW,
        PostThreadMessageW, TranslateMessage, WM_APP, WS_EX_LAYERED, WS_EX_NOREDIRECTIONBITMAP,
        WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    };
    use windows::core::{BOOL, GUID, HRESULT, Interface};

    use super::{
        DropBridgeError, DropShared, EVENT_QUEUE_CAPACITY, MAX_DROP_FILES, MAX_DROP_PATH_CHARS,
        MAX_RAW_DROP_ENTRIES, ShelfDropBridge, ShelfDropEvent, WindowCandidate, drop_allowed,
        filter_drop_paths, window_matches,
    };

    const _: () = {
        assert!(super::EX_STYLE_TOOLWINDOW == WS_EX_TOOLWINDOW.0);
        assert!(super::EX_STYLE_TOPMOST == WS_EX_TOPMOST.0);
        assert!(super::EX_STYLE_LAYERED == WS_EX_LAYERED.0);
        assert!(super::EX_STYLE_NOREDIRECTIONBITMAP == WS_EX_NOREDIRECTIONBITMAP.0);
    };

    const IID_IUNKNOWN: GUID = GUID::from_u128(0x0000_0000_0000_0000_c000_0000_0000_0046);
    const IID_IDROPTARGET: GUID = GUID::from_u128(0x0000_0122_0000_0000_c000_0000_0000_0046);

    /// Worker wake-up message; posted only when acceptance or registration
    /// changes and drained from the worker's message queue.
    const WAKE_MESSAGE: u32 = WM_APP + 0x51;

    /// Resolved once per process: `%LOCALAPPDATA%\Openotch\drop.log`.
    static TRACE_PATH: OnceLock<Option<PathBuf>> = OnceLock::new();

    /// Path of the drop diagnostic log, if the user profile is known.
    fn trace_path() -> Option<&'static Path> {
        TRACE_PATH
            .get_or_init(|| {
                std::env::var_os("LOCALAPPDATA")
                    .map(|base| PathBuf::from(base).join("Openotch").join("drop.log"))
            })
            .as_deref()
    }

    /// Truncate the drop log at bridge start and write its header line.
    ///
    /// Runs on the worker thread so the UI thread never touches files; every
    /// error is ignored so diagnostics can never affect dropping.
    fn reset_trace() {
        let Some(path) = trace_path() else {
            return;
        };
        let Some(parent) = path.parent() else {
            return;
        };
        if std::fs::create_dir_all(parent).is_err() {
            return;
        }
        // Best effort: an unwritable diagnostic log only loses the log.
        let _ = std::fs::write(path, "drop bridge start\n");
    }

    /// Append one short, content-free trace line; worker thread only, best effort.
    fn trace(line: &str) {
        let Some(path) = trace_path() else {
            return;
        };
        let Some(parent) = path.parent() else {
            return;
        };
        if std::fs::create_dir_all(parent).is_err() {
            return;
        }
        let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        else {
            return;
        };
        use std::io::Write;
        let mut entry = String::with_capacity(line.len() + 1);
        entry.push_str(line);
        entry.push('\n');
        // Best effort: a failed append only loses this diagnostic line.
        let _ = file.write_all(entry.as_bytes());
    }

    /// Post one wake to the bridge worker thread; best effort.
    pub(super) fn post_wake(thread_id: u32) {
        // SAFETY: the thread id belongs to our live worker with a message queue.
        let posted = unsafe { PostThreadMessageW(thread_id, WAKE_MESSAGE, WPARAM(0), LPARAM(0)) };
        let _ = posted;
    }

    /// One minimal COM IDropTarget object on the OLE worker stack.
    #[repr(C)]
    struct DropTargetObject {
        vtbl: *const DropTargetVtbl,
        refs: AtomicU32,
        drag_has_files: AtomicBool,
        shared: Arc<DropShared>,
    }

    /// Vtable layout for IUnknown followed by IDropTarget. The two state
    /// arguments are MODIFIERKEYS_FLAGS values, which are transparent u32s,
    /// so the ABI matches without importing the feature-gated alias.
    #[repr(C)]
    struct DropTargetVtbl {
        query_interface:
            unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        drag_enter: unsafe extern "system" fn(
            *mut c_void,
            *mut c_void,
            u32,
            POINTL,
            *mut DROPEFFECT,
        ) -> HRESULT,
        drag_over: unsafe extern "system" fn(*mut c_void, u32, POINTL, *mut DROPEFFECT) -> HRESULT,
        drag_leave: unsafe extern "system" fn(*mut c_void) -> HRESULT,
        drop: unsafe extern "system" fn(
            *mut c_void,
            *mut c_void,
            u32,
            POINTL,
            *mut DROPEFFECT,
        ) -> HRESULT,
    }

    static DROP_TARGET_VTBL: DropTargetVtbl = DropTargetVtbl {
        query_interface,
        add_ref,
        release,
        drag_enter,
        drag_over,
        drag_leave,
        drop: com_drop,
    };

    unsafe extern "system" fn query_interface(
        this: *mut c_void,
        iid: *const GUID,
        out: *mut *mut c_void,
    ) -> HRESULT {
        if iid.is_null() || out.is_null() {
            return E_POINTER;
        }
        // SAFETY: the caller provides a readable IID pointer and a writable out pointer.
        let requested = unsafe { *iid };
        if requested == IID_IUNKNOWN || requested == IID_IDROPTARGET {
            // SAFETY: out is non-null and this is our live object pointer.
            unsafe {
                *out = this;
                add_ref(this);
            }
            S_OK
        } else {
            // SAFETY: out is non-null.
            unsafe { *out = std::ptr::null_mut() };
            E_NOINTERFACE
        }
    }

    unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
        // SAFETY: this is a live DropTargetObject while COM holds a reference.
        let Some(object) = (unsafe { (this as *const DropTargetObject).as_ref() }) else {
            return 0;
        };
        object.refs.fetch_add(1, Ordering::AcqRel) + 1
    }

    unsafe extern "system" fn release(this: *mut c_void) -> u32 {
        // SAFETY: this is a live DropTargetObject while COM holds a reference.
        let Some(object) = (unsafe { (this as *const DropTargetObject).as_ref() }) else {
            return 0;
        };
        let previous = object.refs.fetch_sub(1, Ordering::AcqRel);
        if previous == 1 {
            // SAFETY: the last reference was released, so reclaim the box once.
            drop(unsafe { Box::from_raw(this as *mut DropTargetObject) });
            0
        } else {
            previous.saturating_sub(1)
        }
    }

    fn write_effect(out: *mut DROPEFFECT, effect: DROPEFFECT) {
        if !out.is_null() {
            // SAFETY: OLE passes a writable DROPEFFECT out pointer for the call.
            unsafe { *out = effect };
        }
    }

    fn effect_for(allowed: bool) -> DROPEFFECT {
        if allowed {
            DROPEFFECT_COPY
        } else {
            DROPEFFECT_NONE
        }
    }

    fn hdrop_format() -> FORMATETC {
        FORMATETC {
            cfFormat: CF_HDROP.0,
            ptd: std::ptr::null_mut(),
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
        }
    }

    /// Borrow the COM data object for one callback without taking ownership.
    fn with_data<R>(data: *mut c_void, use_data: impl FnOnce(&IDataObject) -> R, fallback: R) -> R {
        if data.is_null() {
            return fallback;
        }
        let raw = data;
        // SAFETY: COM passes a borrowed IDataObject pointer valid for this call;
        // from_raw_borrowed does not take ownership or call Release, and the
        // borrow ends before this function returns.
        match unsafe { IDataObject::from_raw_borrowed(&raw) } {
            Some(object) => use_data(object),
            None => fallback,
        }
    }

    fn has_hdrop(data: *mut c_void) -> bool {
        let format = hdrop_format();
        with_data(
            data,
            |object| {
                // SAFETY: object is valid for this call and format is a valid FORMATETC.
                unsafe { object.QueryGetData(&format) }.is_ok()
            },
            false,
        )
    }

    fn is_regular_file(path: &Path) -> bool {
        std::fs::metadata(path).is_ok_and(|metadata| metadata.is_file())
    }

    /// Read the HDROP entries inside a held CF_HDROP medium, bounded.
    unsafe fn read_medium_paths(medium: &STGMEDIUM) -> Vec<PathBuf> {
        // SAFETY: the caller verified the medium is a CF_HDROP HGLOBAL.
        let hdrop = HDROP(unsafe { medium.u.hGlobal.0 });
        // SAFETY: hdrop is a valid HDROP while the medium is held.
        let count = unsafe { DragQueryFileW(hdrop, u32::MAX, None) };
        let limit = count.min(MAX_RAW_DROP_ENTRIES as u32);
        let mut paths = Vec::new();
        for index in 0..limit {
            // SAFETY: index is below the HDROP file count.
            let length = unsafe { DragQueryFileW(hdrop, index, None) } as usize;
            if length == 0 || length > MAX_DROP_PATH_CHARS {
                continue;
            }
            let mut buffer = vec![0u16; length + 1];
            // SAFETY: buffer has length + 1 writable UTF-16 units for this path.
            let written = unsafe { DragQueryFileW(hdrop, index, Some(&mut buffer)) } as usize;
            if written != length {
                continue;
            }
            let path = PathBuf::from(String::from_utf16_lossy(&buffer[..length]));
            if !path.as_os_str().is_empty() {
                paths.push(path);
            }
        }
        paths
    }

    /// Read and bound the regular files carried by one dropped data object.
    fn read_hdrop_paths(data: *mut c_void) -> Vec<PathBuf> {
        if data.is_null() {
            return Vec::new();
        }
        let format = hdrop_format();
        // SAFETY: GetData returns a STGMEDIUM that is released below.
        let medium = with_data(data, |object| unsafe { object.GetData(&format) }.ok(), None);
        let Some(mut medium) = medium else {
            return Vec::new();
        };
        let raw_paths = if medium.tymed == TYMED_HGLOBAL.0 as u32 {
            // SAFETY: the medium's type was verified before reading the union.
            unsafe { read_medium_paths(&medium) }
        } else {
            Vec::new()
        };
        // SAFETY: medium came from GetData and is released exactly once.
        unsafe { ReleaseStgMedium(&mut medium) };
        filter_drop_paths(raw_paths, is_regular_file, MAX_DROP_FILES)
    }

    unsafe extern "system" fn drag_enter(
        this: *mut c_void,
        data: *mut c_void,
        _keys: u32,
        _pt: POINTL,
        out: *mut DROPEFFECT,
    ) -> HRESULT {
        let effect = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: COM calls methods on a live object it holds a reference to.
            let Some(object) = (unsafe { (this as *const DropTargetObject).as_ref() }) else {
                return DROPEFFECT_NONE;
            };
            let has_files = has_hdrop(data);
            object.drag_has_files.store(has_files, Ordering::Release);
            let accepting = object.shared.accepting.load(Ordering::Acquire);
            let allowed = drop_allowed(accepting, has_files);
            trace(&format!(
                "drag_enter has_files={has_files} accepting={accepting} allowed={allowed}"
            ));
            object.shared.set_hover(allowed);
            effect_for(allowed)
        }))
        .unwrap_or(DROPEFFECT_NONE);
        write_effect(out, effect);
        S_OK
    }

    unsafe extern "system" fn drag_over(
        this: *mut c_void,
        _keys: u32,
        _pt: POINTL,
        out: *mut DROPEFFECT,
    ) -> HRESULT {
        let effect = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: COM calls methods on a live object it holds a reference to.
            let Some(object) = (unsafe { (this as *const DropTargetObject).as_ref() }) else {
                return DROPEFFECT_NONE;
            };
            let allowed = object.shared.accepting.load(Ordering::Acquire)
                && object.drag_has_files.load(Ordering::Acquire);
            let was_allowed = object.shared.hovering.load(Ordering::Acquire);
            object.shared.set_hover(allowed);
            // DragOver fires continuously; trace only allowed-state transitions.
            if was_allowed != allowed {
                trace(&format!("drag_over allowed={allowed}"));
            }
            effect_for(allowed)
        }))
        .unwrap_or(DROPEFFECT_NONE);
        write_effect(out, effect);
        S_OK
    }

    unsafe extern "system" fn drag_leave(this: *mut c_void) -> HRESULT {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: COM calls methods on a live object it holds a reference to.
            if let Some(object) = unsafe { (this as *const DropTargetObject).as_ref() } {
                object.drag_has_files.store(false, Ordering::Release);
                object.shared.set_hover(false);
                trace("drag_leave");
            }
        }));
        S_OK
    }

    unsafe extern "system" fn com_drop(
        this: *mut c_void,
        data: *mut c_void,
        _keys: u32,
        _pt: POINTL,
        out: *mut DROPEFFECT,
    ) -> HRESULT {
        let effect = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: COM calls methods on a live object it holds a reference to.
            let Some(object) = (unsafe { (this as *const DropTargetObject).as_ref() }) else {
                return DROPEFFECT_NONE;
            };
            object.drag_has_files.store(false, Ordering::Release);
            let has_files = has_hdrop(data);
            let accepting = object.shared.accepting.load(Ordering::Acquire);
            let allowed = drop_allowed(accepting, has_files);
            if !allowed {
                object.shared.set_hover(false);
                trace(&format!(
                    "drop paths=0 delivered=false has_files={has_files} accepting={accepting}"
                ));
                return DROPEFFECT_NONE;
            }
            let paths = read_hdrop_paths(data);
            let path_count = paths.len();
            object.shared.set_hover(false);
            let delivered = !paths.is_empty() && object.shared.deliver_files(paths);
            trace(&format!("drop paths={path_count} delivered={delivered}"));
            if delivered {
                DROPEFFECT_COPY
            } else {
                DROPEFFECT_NONE
            }
        }))
        .unwrap_or(DROPEFFECT_NONE);
        write_effect(out, effect);
        S_OK
    }

    /// Boxed target pointer passed to RegisterDragDrop; owns one initial ref.
    fn register_drop_target(hwnd: HWND, shared: Arc<DropShared>) -> Result<(), String> {
        let object = Box::new(DropTargetObject {
            vtbl: &DROP_TARGET_VTBL,
            refs: AtomicU32::new(1),
            drag_has_files: AtomicBool::new(false),
            shared,
        });
        // SAFETY: Box::into_raw transfers ownership of the initial reference.
        let raw = Box::into_raw(object) as *mut c_void;
        // SAFETY: raw points to a COM object whose vtable is IUnknown followed
        // by IDropTarget; from_raw takes ownership of the initial reference.
        let target: IDropTarget = unsafe { <IDropTarget as Interface>::from_raw(raw) };
        // SAFETY: OLE is initialized as an STA on this thread and hwnd is a
        // valid own-process window; OLE adds its own reference on success.
        let result = unsafe { RegisterDragDrop(hwnd, &target) };
        // Release our initial reference; OLE keeps the registration reference.
        drop(target);
        match result {
            Ok(()) => {
                trace("register ok");
                Ok(())
            }
            Err(error) => {
                let hresult = error.code().0 as u32;
                trace(&format!("register fail hr={hresult:#010X}"));
                Err(format!(
                    "RegisterDragDrop failed: {error} (HRESULT {hresult:#010X})"
                ))
            }
        }
    }

    /// Make our IDropTarget the overlay's OLE drop target.
    ///
    /// Rune's overlay leaves winit drag-and-drop enabled, so winit registers its
    /// own unused OLE handler on every overlay HWND at creation, and a recreated
    /// HWND can carry a stale registration. Our `RegisterDragDrop` would fail
    /// with `DRAGDROP_E_ALREADYREGISTERED`, so revoke first: `RevokeDragDrop`
    /// from this worker removes the existing target even when the UI thread
    /// registered it, and may report `RPC_E_WRONG_THREAD` in that case, which is
    /// expected and ignored.
    fn register_overlay_target(hwnd: HWND, shared: Arc<DropShared>) -> Result<(), String> {
        // SAFETY: hwnd is a valid own-process overlay window; revoking any
        // pre-existing target is best effort and a failure surfaces from
        // RegisterDragDrop below with its own HRESULT.
        let revoked = unsafe { RevokeDragDrop(hwnd) };
        match revoked {
            Ok(()) => trace("revoke ok"),
            Err(error) => trace(&format!("revoke hr={:#010X}", error.code().0 as u32)),
        }
        register_drop_target(hwnd, shared)
    }

    struct WindowSearch<'a> {
        pid: u32,
        title: &'a str,
        found: Option<HWND>,
    }

    unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if lparam.0 == 0 {
            return BOOL(0);
        }
        // SAFETY: lparam is the WindowSearch pointer passed for this EnumWindows call.
        let search = unsafe { &mut *(lparam.0 as *mut WindowSearch<'_>) };
        if search.found.is_some() {
            return BOOL(0);
        }
        let mut pid = 0u32;
        // SAFETY: hwnd is a valid top-level window from EnumWindows.
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        if pid != search.pid {
            return BOOL(1);
        }
        // SAFETY: hwnd is valid.
        if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
            return BOOL(1);
        }
        let mut buffer = [0u16; 64];
        // SAFETY: buffer is writable and owns 64 UTF-16 units.
        let length = unsafe { GetWindowTextW(hwnd, &mut buffer) }.max(0) as usize;
        let title = String::from_utf16_lossy(&buffer[..length.min(buffer.len())]);
        // SAFETY: hwnd is valid.
        let ex_style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
        let candidate = WindowCandidate {
            pid,
            visible: true,
            title: &title,
            ex_style,
        };
        if window_matches(&candidate, search.pid, search.title) {
            search.found = Some(hwnd);
            return BOOL(0);
        }
        BOOL(1)
    }

    fn find_overlay_window(pid: u32, title: &str) -> Option<HWND> {
        let mut search = WindowSearch {
            pid,
            title,
            found: None,
        };
        let pointer = (&raw mut search) as isize;
        // SAFETY: pointer stays live for the synchronous EnumWindows call; the
        // callback runs only during it and never retains the pointer.
        let _ = unsafe { EnumWindows(Some(enum_windows_proc), LPARAM(pointer)) };
        search.found
    }

    struct WorkerState {
        title: &'static str,
        shared: Arc<DropShared>,
        registered: Option<HWND>,
        missing_overlay_logged: bool,
    }

    impl WorkerState {
        fn reconcile(&mut self) {
            let shutting_down = self.shared.shutting_down.load(Ordering::Acquire);
            let accepting = self.shared.accepting.load(Ordering::Acquire);
            if shutting_down || !accepting {
                self.revoke();
                return;
            }
            if let Some(hwnd) = self.registered {
                // SAFETY: hwnd was returned by EnumWindows and registered here.
                if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
                    // SAFETY: best effort revoke of a window that may be gone.
                    let _ = unsafe { RevokeDragDrop(hwnd) };
                    trace("revoke stale window");
                    self.registered = None;
                    self.shared.registered.store(false, Ordering::Release);
                    self.shared.set_hover(false);
                }
            }
            if self.registered.is_none() {
                let Some(hwnd) = find_overlay_window(std::process::id(), self.title) else {
                    if !self.missing_overlay_logged {
                        self.missing_overlay_logged = true;
                        trace("find_overlay_window miss");
                        eprintln!("openotch: shelf drop bridge could not find the overlay window");
                    }
                    return;
                };
                self.missing_overlay_logged = false;
                match register_overlay_target(hwnd, Arc::clone(&self.shared)) {
                    Ok(()) => {
                        self.registered = Some(hwnd);
                        self.shared.registered.store(true, Ordering::Release);
                    }
                    Err(error) => {
                        self.shared.registered.store(false, Ordering::Release);
                        eprintln!("openotch: shelf drop bridge unavailable: {error}");
                    }
                }
            }
        }

        fn revoke(&mut self) {
            if let Some(hwnd) = self.registered.take() {
                // SAFETY: hwnd was registered by this worker thread.
                let revoked = unsafe { RevokeDragDrop(hwnd) };
                match revoked {
                    Ok(()) => trace("revoke registered ok"),
                    Err(error) => trace(&format!(
                        "revoke registered hr={:#010X}",
                        error.code().0 as u32
                    )),
                }
            }
            self.missing_overlay_logged = false;
            self.shared.registered.store(false, Ordering::Release);
            self.shared.set_hover(false);
        }
    }

    fn worker_main(
        title: &'static str,
        shared: Arc<DropShared>,
        ready: SyncSender<Result<(), String>>,
    ) {
        // Truncate the diagnostic log per bridge launch on the worker thread,
        // so the UI thread calling `start` never touches files.
        reset_trace();
        trace("worker started");
        // SAFETY: OLE needs STA initialization on the thread calling
        // RegisterDragDrop; OleUninitialize below balances this success.
        if let Err(error) = unsafe { OleInitialize(None) } {
            let _ = ready.send(Err(format!("OLE unavailable: {error}")));
            return;
        }
        let mut message = MSG::default();
        // SAFETY: creates this thread's message queue so PostThreadMessageW works.
        unsafe {
            let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
        }
        // SAFETY: no preconditions beyond a live thread.
        let thread_id = unsafe { GetCurrentThreadId() };
        shared.thread_id.store(thread_id, Ordering::Release);
        let _ = ready.send(Ok(()));
        let mut state = WorkerState {
            title,
            shared: Arc::clone(&shared),
            registered: None,
            missing_overlay_logged: false,
        };
        state.reconcile();
        if !shared.shutting_down.load(Ordering::Acquire) {
            loop {
                // SAFETY: message is a writable MSG; GetMessageW blocks without polling.
                let result = unsafe { GetMessageW(&mut message, None, 0, 0) }.0;
                if result <= 0 {
                    break;
                }
                // SAFETY: message was filled by GetMessageW.
                unsafe {
                    let _ = TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
                if message.message == WAKE_MESSAGE {
                    state.reconcile();
                    if shared.shutting_down.load(Ordering::Acquire) {
                        break;
                    }
                }
            }
        }
        state.revoke();
        // SAFETY: balances the successful OleInitialize on this thread after
        // all COM references have been revoked and released.
        unsafe { OleUninitialize() };
    }

    pub(super) fn start(
        window_title: &'static str,
        on_event: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<(ShelfDropBridge, std::sync::mpsc::Receiver<ShelfDropEvent>), DropBridgeError> {
        let (events_tx, events_rx) = mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
        let shared = Arc::new(DropShared {
            accepting: AtomicBool::new(false),
            registered: AtomicBool::new(false),
            shutting_down: AtomicBool::new(false),
            hovering: AtomicBool::new(false),
            thread_id: AtomicU32::new(0),
            events: events_tx,
            waker: on_event,
        });
        let (ready_tx, ready_rx) = mpsc::sync_channel(1);
        let worker_shared = Arc::clone(&shared);
        let spawned = std::thread::Builder::new()
            .name(String::from("openotch-shelf-drop"))
            .spawn(move || worker_main(window_title, worker_shared, ready_tx));
        if let Err(error) = spawned {
            return Err(DropBridgeError::Unavailable(format!(
                "the shelf drop worker could not start: {error}"
            )));
        }
        match ready_rx.recv_timeout(Duration::from_secs(2)) {
            Ok(Ok(())) => Ok((ShelfDropBridge { shared }, events_rx)),
            Ok(Err(reason)) => Err(DropBridgeError::Unavailable(reason)),
            Err(_) => Err(DropBridgeError::Unavailable(String::from(
                "the shelf drop worker did not start",
            ))),
        }
    }
}

#[cfg(test)]
#[path = "drop_bridge/tests.rs"]
mod tests;
