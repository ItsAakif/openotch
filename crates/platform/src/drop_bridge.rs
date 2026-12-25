//! OLE file-drop bridge for Rune overlay windows.
//!
//! Rune installs its OLE drop target only on standard window hosts, so a live
//! Openotch overlay never receives Explorer file drops through the runtime.
//! This module registers a minimal COM IDropTarget on the own-process overlay
//! for the overlay's lifetime and forwards hover and drop events to the UI
//! poll over a bounded channel. Undecorated Rune/winit overlays keep
//! WS_CAPTION, so the overlay is matched by exact title plus tool-window,
//! topmost and layered-or-no-redirection markers.
//!
//! OLE delivers IDropTarget callbacks on the thread that owns the window and
//! registered the target: RegisterDragDrop must be called on that UI thread,
//! which also pumps messages. A cross-thread registration can return S_OK yet
//! never receive DragEnter. The bridge is therefore driven synchronously from
//! sync_shelf_drop in the overlay's Rune poll: set_accepting registers or
//! revokes on the overlay UI thread, and the OLE callbacks run there too. They
//! read only bounded CF_HDROP strings and never touch the filesystem; the
//! Shelf validates regular files when it adds them.
//!
//! Round-12 target conflict: Rune's overlay leaves winit drag-and-drop enabled,
//! so winit registers its own (unused) OLE drop target on every overlay HWND at
//! creation. Our RegisterDragDrop would fail with DRAGDROP_E_ALREADYREGISTERED,
//! so the bridge revokes any pre-existing target on the owning UI thread before
//! registering ours. A best-effort diagnostic trace is appended to
//! %LOCALAPPDATA%\Openotch\drop.log on state transitions and applied drops
//! only, never per frame.

#![allow(unsafe_code)]

use std::fmt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard};

/// Most files one drop accepts; matches the Shelf's own file cap.
pub const MAX_DROP_FILES: usize = 64;
/// Bound on raw CF_HDROP entries read before truncating to the Shelf cap, so a
/// huge selection cannot make the UI-thread OLE callback read unbounded paths.
#[cfg(target_os = "windows")]
const MAX_RAW_DROP_ENTRIES: usize = MAX_DROP_FILES * 4;
/// Longest single dropped path accepted, in UTF-16 code units.
#[cfg(target_os = "windows")]
const MAX_DROP_PATH_CHARS: usize = 32_768;
/// Capacity of the bounded OLE-to-UI event queue.
const EVENT_QUEUE_CAPACITY: usize = 16;

/// One event the drop bridge sends to the UI poll.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShelfDropEvent {
    /// A file drag entered, stayed over, or left the overlay.
    Hover(bool),
    /// Dropped paths were read; the UI poll bounds, validates and adds them.
    Files(Vec<PathBuf>),
}

/// Why the shelf drop bridge could not be created.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DropBridgeError {
    /// The OLE bridge is unavailable on this platform, with the reason.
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

/// State shared between the bridge handle and the COM callbacks.
struct DropShared {
    accepting: AtomicBool,
    registered: AtomicBool,
    shutting_down: AtomicBool,
    hovering: AtomicBool,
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

    /// Emit one event without blocking; wake the UI only on success.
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

/// What one registration sync must do for the current accepting/registration state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RegistrationPlan {
    /// The current registration state is already correct.
    Hold,
    /// Find the overlay window and register the OLE drop target.
    Register,
    /// Revoke the current OLE drop target and stay unregistered.
    Revoke,
    /// Revoke a stale target whose window is gone, then register again.
    Reregister,
}

/// Decide what one registration sync must do.
///
/// valid_hwnd is true when a registered window handle still names a live
/// window; it is ignored when no window is registered. A shut-down bridge is
/// treated as not accepting before this is called.
fn registration_plan(accepting: bool, registered: bool, valid_hwnd: bool) -> RegistrationPlan {
    if !accepting {
        if registered {
            RegistrationPlan::Revoke
        } else {
            RegistrationPlan::Hold
        }
    } else if !registered {
        RegistrationPlan::Register
    } else if valid_hwnd {
        RegistrationPlan::Hold
    } else {
        RegistrationPlan::Reregister
    }
}

/// OLE apartment readiness of the overlay UI thread for this bridge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OleState {
    /// OleInitialize has not been called by this bridge yet.
    Pending,
    /// OleInitialize succeeded, or winit already initialized this thread.
    Ready,
    /// OleInitialize failed; no registration is attempted on this thread.
    Failed,
}

/// Registration state owned by the bridge and touched on the UI thread only.
struct BridgeState {
    /// Window handle carrying our OLE target, stored as a raw isize.
    registered: Option<isize>,
    /// One-shot trace/log guard for a missing overlay per accepting period.
    missing_overlay_logged: bool,
    /// One-shot trace/log guard for a failed registration per accepting period.
    register_failure_logged: bool,
    ole: OleState,
}

impl BridgeState {
    fn new() -> Self {
        Self {
            registered: None,
            missing_overlay_logged: false,
            register_failure_logged: false,
            ole: OleState::Pending,
        }
    }
}

/// Lock the bridge state without panicking on poisoning.
fn lock_state(mutex: &Mutex<BridgeState>) -> MutexGuard<'_, BridgeState> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Handle to the shelf OLE drop target; every method runs on the overlay UI thread.
///
/// OLE delivers IDropTarget callbacks on the thread that owns the overlay
/// window and registered the target, so registration and revocation happen
/// synchronously here rather than on a worker thread. Dropping the handle
/// revokes the target.
pub struct ShelfDropBridge {
    shared: Arc<DropShared>,
    title: &'static str,
    state: Mutex<BridgeState>,
}

impl ShelfDropBridge {
    /// Build the bridge around fresh shared state; makes no OLE call.
    fn new(shared: Arc<DropShared>, title: &'static str) -> Self {
        Self {
            shared,
            title,
            state: Mutex::new(BridgeState::new()),
        }
    }

    /// Whether an OLE drag target is currently registered on the overlay.
    #[must_use]
    pub fn is_registered(&self) -> bool {
        self.shared.registered.load(Ordering::Acquire)
    }

    /// Accept or stop accepting file drops on the overlay UI thread.
    ///
    /// Must be called on the thread that owns the overlay window. When
    /// acceptance changes, the OLE target is registered or revoked
    /// synchronously before this returns, so the whole-notch drop field is
    /// registered in the same poll that first enables it.
    pub fn set_accepting(&self, accepting: bool) {
        let accepting = accepting && !self.shared.shutting_down.load(Ordering::Acquire);
        if self.shared.set_accepting(accepting) {
            self.sync_registration();
        }
    }

    /// Reconcile the OLE registration with the overlay window.
    ///
    /// Must be called on the overlay UI thread, for example after a display
    /// change or when the overlay window was recreated.
    pub fn refresh(&self) {
        self.sync_registration();
    }

    /// Stop accepting drops and revoke the OLE registration; idempotent.
    ///
    /// Must be called on the overlay UI thread.
    pub fn shutdown(&self) {
        self.shared.shutting_down.store(true, Ordering::Release);
        self.shared.set_accepting(false);
        self.sync_registration();
    }

    /// Reconcile registration with acceptance and the live overlay window.
    fn sync_registration(&self) {
        let accepting = self.shared.accepting.load(Ordering::Acquire)
            && !self.shared.shutting_down.load(Ordering::Acquire);
        let mut state = lock_state(&self.state);
        if !accepting {
            state.missing_overlay_logged = false;
            state.register_failure_logged = false;
        }
        #[cfg(target_os = "windows")]
        {
            let valid = state.registered.is_some_and(imp::is_window);
            match registration_plan(accepting, state.registered.is_some(), valid) {
                RegistrationPlan::Hold => {}
                RegistrationPlan::Revoke => self.revoke_registered(&mut state),
                RegistrationPlan::Register => self.register_overlay(&mut state),
                RegistrationPlan::Reregister => {
                    self.revoke_stale(&mut state);
                    self.register_overlay(&mut state);
                }
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = &mut state;
        }
    }

    /// Revoke our own target, if any, on the owning UI thread.
    #[cfg(target_os = "windows")]
    fn revoke_registered(&self, state: &mut BridgeState) {
        let Some(hwnd) = state.registered.take() else {
            self.shared.registered.store(false, Ordering::Release);
            self.shared.set_hover(false);
            return;
        };
        // SAFETY: hwnd was registered by this bridge on this UI thread.
        match imp::revoke_drag_drop(hwnd) {
            Ok(()) => trace("revoke registered ok"),
            // Best effort: the window may already be gone; the flag is cleared below.
            Err(hresult) => trace(&format!("revoke registered hr={hresult:#010X}")),
        }
        self.shared.registered.store(false, Ordering::Release);
        self.shared.set_hover(false);
    }

    /// Revoke a registration whose window is gone, best effort.
    #[cfg(target_os = "windows")]
    fn revoke_stale(&self, state: &mut BridgeState) {
        let Some(hwnd) = state.registered.take() else {
            self.shared.registered.store(false, Ordering::Release);
            self.shared.set_hover(false);
            return;
        };
        trace("revoke stale window");
        // SAFETY: hwnd was registered by this bridge on this UI thread.
        // Best effort: the window is gone, so a failure is traced and ignored.
        if let Err(hresult) = imp::revoke_drag_drop(hwnd) {
            trace(&format!("revoke stale hr={hresult:#010X}"));
        }
        self.shared.registered.store(false, Ordering::Release);
        self.shared.set_hover(false);
    }

    /// Find the overlay window and register our drop target on the UI thread.
    #[cfg(target_os = "windows")]
    fn register_overlay(&self, state: &mut BridgeState) {
        match state.ole {
            OleState::Failed => return,
            OleState::Pending => match imp::ole_initialize() {
                Ok(()) => {
                    state.ole = OleState::Ready;
                    trace("ole init ok");
                }
                Err(hresult) => {
                    state.ole = OleState::Failed;
                    trace(&format!("ole init fail hr={hresult:#010X}"));
                    eprintln!(
                        "openotch: shelf drop bridge unavailable: OLE initialization failed on the overlay thread (HRESULT {hresult:#010X})"
                    );
                    return;
                }
            },
            OleState::Ready => {}
        }
        let Some(hwnd) = imp::find_overlay_window(std::process::id(), self.title) else {
            if !state.missing_overlay_logged {
                state.missing_overlay_logged = true;
                trace("find_overlay_window miss");
                eprintln!("openotch: shelf drop bridge could not find the overlay window");
            }
            return;
        };
        state.missing_overlay_logged = false;
        // Rune's overlay leaves winit drag-and-drop enabled, so winit
        // registered its own unused OLE target on this HWND at creation.
        // Revoke it first; on the owning UI thread this normally returns S_OK.
        match imp::revoke_drag_drop(hwnd) {
            Ok(()) => trace("revoke ok"),
            // Best effort: a stale or absent target is tolerated.
            Err(hresult) => trace(&format!("revoke hr={hresult:#010X}")),
        }
        match imp::register_drag_drop(hwnd, Arc::clone(&self.shared)) {
            Ok(()) => {
                state.registered = Some(hwnd);
                state.register_failure_logged = false;
                self.shared.registered.store(true, Ordering::Release);
                trace(&format!("register ok hwnd={hwnd:#X}"));
            }
            Err(hresult) => {
                self.shared.registered.store(false, Ordering::Release);
                if !state.register_failure_logged {
                    state.register_failure_logged = true;
                    trace(&format!("register fail hr={hresult:#010X}"));
                    eprintln!(
                        "openotch: shelf drop bridge unavailable: RegisterDragDrop failed (HRESULT {hresult:#010X})"
                    );
                }
            }
        }
    }
}

impl Drop for ShelfDropBridge {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Append one short, content-free trace line from the UI thread; best effort.
#[cfg(target_os = "windows")]
fn trace(line: &str) {
    imp::trace(line);
}

/// Append one short, content-free diagnostic note to the drop log; best effort.
///
/// The note must be a single line without file paths or names. It goes to
/// `%LOCALAPPDATA%\Openotch\drop.log` on Windows; I/O errors and non-Windows
/// targets are ignored so diagnostics can never affect dropping.
pub fn trace_note(note: &str) {
    #[cfg(target_os = "windows")]
    imp::trace(note);
    #[cfg(not(target_os = "windows"))]
    let _ = note;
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
/// overlays keep WS_CAPTION, so matching requires the extended-style markers.
fn window_matches(candidate: &WindowCandidate<'_>, own_pid: u32, wanted_title: &str) -> bool {
    candidate.pid == own_pid
        && candidate.visible
        && candidate.title == wanted_title
        && (candidate.ex_style & EX_STYLE_TOOLWINDOW) != 0
        && (candidate.ex_style & EX_STYLE_TOPMOST) != 0
        && (candidate.ex_style & (EX_STYLE_LAYERED | EX_STYLE_NOREDIRECTIONBITMAP)) != 0
}

/// Keep bounded non-empty dropped paths, preserving order; pure, so the OLE
/// drop callback never touches the filesystem on the UI thread.
fn bound_drop_paths<I>(paths: I, cap: usize) -> Vec<PathBuf>
where
    I: IntoIterator<Item = PathBuf>,
{
    paths
        .into_iter()
        .filter(|path| !path.as_os_str().is_empty())
        .take(cap)
        .collect()
}

/// Whether an OLE drag carrying files may target the overlay right now.
fn drop_allowed(accepting: bool, has_files: bool) -> bool {
    accepting && has_files
}

/// Create the shelf drop bridge for the overlay titled window_title.
///
/// Must be called on the overlay UI thread. Construction allocates the bounded
/// event channel and truncates the diagnostic trace; no thread or OLE call
/// happens until the first poll marks the bridge accepting. on_event is called
/// after an event is queued; it only wakes the UI. Returns the bridge handle
/// and the bounded event receiver drained by the UI poll.
///
/// # Errors
///
/// Returns [DropBridgeError::Unavailable] on non-Windows platforms.
pub fn start_shelf_drop_bridge(
    window_title: &'static str,
    on_event: Arc<dyn Fn() + Send + Sync>,
) -> Result<(ShelfDropBridge, Receiver<ShelfDropEvent>), DropBridgeError> {
    #[cfg(target_os = "windows")]
    {
        Ok(imp::create_bridge(window_title, on_event))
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
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use std::sync::mpsc::{self, Receiver};
    use std::sync::{Arc, OnceLock};

    use windows::Win32::Foundation::{E_NOINTERFACE, E_POINTER, HWND, LPARAM, POINTL, S_OK};
    use windows::Win32::System::Com::{
        DVASPECT_CONTENT, FORMATETC, IDataObject, STGMEDIUM, TYMED_HGLOBAL,
    };
    use windows::Win32::System::Ole::{
        CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE, IDropTarget, OleInitialize,
        RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop,
    };
    use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GWL_EXSTYLE, GetWindowLongPtrW, GetWindowTextW, GetWindowThreadProcessId,
        IsWindow, IsWindowVisible, WS_EX_LAYERED, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW,
        WS_EX_TOPMOST,
    };
    use windows::core::{BOOL, GUID, HRESULT, Interface};

    use super::{
        DropShared, EVENT_QUEUE_CAPACITY, MAX_DROP_FILES, MAX_DROP_PATH_CHARS,
        MAX_RAW_DROP_ENTRIES, ShelfDropBridge, ShelfDropEvent, WindowCandidate, bound_drop_paths,
        drop_allowed, window_matches,
    };

    const _: () = {
        assert!(super::EX_STYLE_TOOLWINDOW == WS_EX_TOOLWINDOW.0);
        assert!(super::EX_STYLE_TOPMOST == WS_EX_TOPMOST.0);
        assert!(super::EX_STYLE_LAYERED == WS_EX_LAYERED.0);
        assert!(super::EX_STYLE_NOREDIRECTIONBITMAP == WS_EX_NOREDIRECTIONBITMAP.0);
    };

    const IID_IUNKNOWN: GUID = GUID::from_u128(0x0000_0000_0000_0000_c000_0000_0000_0046);
    const IID_IDROPTARGET: GUID = GUID::from_u128(0x0000_0122_0000_0000_c000_0000_0000_0046);

    /// Resolved once per process: %LOCALAPPDATA%\Openotch\drop.log.
    static TRACE_PATH: OnceLock<Option<PathBuf>> = OnceLock::new();

    /// Path of the drop diagnostic log, if the user profile is known.
    fn trace_path() -> Option<&'static std::path::Path> {
        TRACE_PATH
            .get_or_init(|| {
                std::env::var_os("LOCALAPPDATA")
                    .map(|base| PathBuf::from(base).join("Openotch").join("drop.log"))
            })
            .as_deref()
    }

    /// Truncate the drop log at bridge creation and write its header line.
    ///
    /// Runs once on the overlay UI thread at live launch; every error is
    /// ignored so diagnostics can never affect dropping.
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

    /// Append one short, content-free trace line; UI-thread state transitions
    /// only, best effort.
    pub(super) fn trace(line: &str) {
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

    /// One minimal COM IDropTarget object; callbacks run on the overlay UI thread.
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

    /// Read the bounded raw paths carried by one dropped data object.
    ///
    /// Reads only the in-memory CF_HDROP strings and never touches the
    /// filesystem; the Shelf validates regular files when it adds them.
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
        bound_drop_paths(raw_paths, MAX_DROP_FILES)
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

    fn hwnd_from_raw(raw: isize) -> HWND {
        HWND(raw as *mut c_void)
    }

    fn hwnd_to_raw(hwnd: HWND) -> isize {
        hwnd.0 as isize
    }

    /// Whether a previously registered handle still names a window.
    pub(super) fn is_window(raw: isize) -> bool {
        // SAFETY: IsWindow accepts any handle value and validates it without dereferencing.
        unsafe { IsWindow(Some(hwnd_from_raw(raw))) }.as_bool()
    }

    /// Initialize OLE on the overlay UI thread; S_FALSE (already initialized by
    /// winit) is success. Deliberately no matching OleUninitialize: winit owns
    /// the overlay thread's OLE lifetime.
    pub(super) fn ole_initialize() -> Result<(), u32> {
        // SAFETY: initializes the single-threaded OLE apartment on this UI thread.
        unsafe { OleInitialize(None) }.map_err(|error| error.code().0 as u32)
    }

    /// Revoke whichever drop target is registered on raw, best effort.
    pub(super) fn revoke_drag_drop(raw: isize) -> Result<(), u32> {
        // SAFETY: raw is an own-process overlay window handle on this UI thread;
        // RevokeDragDrop only removes a registration and reports failure by HRESULT.
        unsafe { RevokeDragDrop(hwnd_from_raw(raw)) }.map_err(|error| error.code().0 as u32)
    }

    /// Create our drop target object and register it on raw.
    ///
    /// The initial COM reference is released before returning; OLE keeps its
    /// own reference only on success.
    pub(super) fn register_drag_drop(raw: isize, shared: Arc<DropShared>) -> Result<(), u32> {
        let object = Box::new(DropTargetObject {
            vtbl: &DROP_TARGET_VTBL,
            refs: AtomicU32::new(1),
            drag_has_files: AtomicBool::new(false),
            shared,
        });
        // SAFETY: Box::into_raw transfers ownership of the initial reference.
        let raw_object = Box::into_raw(object) as *mut c_void;
        // SAFETY: raw_object points to a COM object whose vtable is IUnknown
        // followed by IDropTarget; from_raw takes ownership of the initial reference.
        let target: IDropTarget = unsafe { <IDropTarget as Interface>::from_raw(raw_object) };
        // SAFETY: OLE is initialized on this UI thread and raw is an own-process
        // overlay HWND owned by this thread; OLE adds its own reference on success.
        let result = unsafe { RegisterDragDrop(hwnd_from_raw(raw), &target) };
        // Release our initial reference; OLE keeps the registration reference.
        drop(target);
        result.map_err(|error| error.code().0 as u32)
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

    pub(super) fn find_overlay_window(pid: u32, title: &str) -> Option<isize> {
        let mut search = WindowSearch {
            pid,
            title,
            found: None,
        };
        let pointer = (&raw mut search) as isize;
        // SAFETY: pointer stays live for the synchronous EnumWindows call; the
        // callback runs only during it and never retains the pointer.
        // Best effort: the callback captures findings, so a failure leaves found as None.
        let _ = unsafe { EnumWindows(Some(enum_windows_proc), LPARAM(pointer)) };
        search.found.map(hwnd_to_raw)
    }

    /// Build the bridge and its bounded event channel; no thread, no OLE.
    pub(super) fn create_bridge(
        window_title: &'static str,
        on_event: Arc<dyn Fn() + Send + Sync>,
    ) -> (ShelfDropBridge, Receiver<ShelfDropEvent>) {
        reset_trace();
        trace("bridge created");
        let (events, receiver) = mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
        let shared = Arc::new(DropShared {
            accepting: AtomicBool::new(false),
            registered: AtomicBool::new(false),
            shutting_down: AtomicBool::new(false),
            hovering: AtomicBool::new(false),
            events,
            waker: on_event,
        });
        (ShelfDropBridge::new(shared, window_title), receiver)
    }
}

#[cfg(test)]
#[path = "drop_bridge/tests.rs"]
mod tests;
