//! The production UI Automation and guarded toolbar probe.
//!
//! Constructed inside the tray-overflow worker thread so COM and UIA
//! interfaces stay on that thread. Every read is bounded: explorer ownership
//! is checked first, the stock overflow flyout wait has a short deadline,
//! UIA timeouts are lowered, item/descendant counts are capped and icon
//! bitmaps are clamped to 64 px RGBA.

#![allow(unsafe_code)]

use std::collections::HashMap;
use std::ffi::c_void;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{DeleteObject, HGDIOBJ};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows::Win32::System::Memory::{
    MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAllocEx, VirtualFreeEx,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_OPERATION,
    PROCESS_VM_READ, PROCESS_VM_WRITE, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomation2, IUIAutomationElement, IUIAutomationInvokePattern,
    TreeScope_Descendants, UIA_ButtonControlTypeId, UIA_InvokePatternId, UIA_ListItemControlTypeId,
};
use windows::Win32::UI::Controls::{
    TB_BUTTONCOUNT, TB_GETBUTTON, TB_GETBUTTONTEXTW, TB_GETITEMRECT, TBBUTTON,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, GCLP_HICONSM, GetClassLongPtrW, GetIconInfo,
    GetWindowThreadProcessId, HICON, ICON_SMALL, ICON_SMALL2, ICONINFO, PostMessageW, SendMessageW,
    WM_GETICON, WM_LBUTTONDOWN, WM_LBUTTONUP,
};
use windows::core::{IUnknown, Interface, PCWSTR, PWSTR, w};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{KEYEVENTF_KEYUP, VK_ESCAPE, keybd_event};

use super::overflow_button::{OverflowCandidate, is_overflow_chrome, pick_overflow};
use super::tray_host;
use super::{
    FOREIGN_SHELL_REASON, MAX_TOOLTIP_CHARS, MAX_TRAY_ICON_SIDE, MAX_TRAY_OVERFLOW_ITEMS,
    RemovableDrive, RemovableError, TrayIcon, TrayIconImage, TrayManageAction, TrayProbe,
    is_explorer_image,
};
use crate::taskbar::shell;

/// Longest descendants scanned inside one UIA element tree.
pub(super) const MAX_UIA_ELEMENTS: usize = 128;
/// Bound on waiting for the stock overflow flyout to appear, in milliseconds.
pub(super) const PROBE_TIMEOUT_MS: u64 = 750;
/// Poll interval while waiting for the stock overflow flyout, in milliseconds.
const PROBE_POLL_MS: u64 = 20;
/// Bound on UI Automation cross-process connection and transaction calls.
pub(super) const UIA_TIMEOUT_MS: u32 = 500;
/// Remote buffer size for the guarded toolbar fallback.
const REMOTE_BUFFER_BYTES: usize = 1024;
/// Stride between minted snapshot id generations so old ids become stale.
const TARGET_ID_STRIDE: u64 = 1 << 20;
/// `MK_LBUTTON`: the virtual-key state posted with a synthetic left click.
const MK_LBUTTON_STATE: usize = 1;

/// A COM apartment held for the real probe worker thread.
struct ComApartment;

impl ComApartment {
    /// Enter a multithreaded apartment; `None` when COM is unavailable.
    fn init() -> Option<Self> {
        // SAFETY: called once at the start of the worker thread; there is no
        // competing initialisation on this thread.
        let result = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        result.is_ok().then_some(Self)
    }
}

impl Drop for ComApartment {
    fn drop(&mut self) {
        // SAFETY: this guard exists only after a successful CoInitializeEx on
        // this thread, so the apartment is still owned here.
        unsafe {
            CoUninitialize();
        }
    }
}

/// One target the real probe can invoke later on the same worker thread.
enum TrayTarget {
    /// A UI Automation element invoked through its Invoke pattern.
    Uia(IUIAutomationElement),
    /// A classic notification toolbar button invoked with a posted click.
    Toolbar { toolbar: HWND, index: i32 },
}

/// One raw item returned by the UIA or guarded toolbar read.
struct FoundItem {
    target: TrayTarget,
    name: String,
    tooltip: Option<String>,
    icon: Option<TrayIconImage>,
}

/// The production probe. Constructed inside the worker thread so COM is owned
/// by that thread; it is never constructed by tests or the UI.
pub(super) struct RealTrayProbe {
    _apartment: Option<ComApartment>,
    uia: Option<IUIAutomation>,
    targets: HashMap<u64, TrayTarget>,
    next_base: u64,
}

impl RealTrayProbe {
    /// Initialize COM and the bounded UI Automation client on the worker.
    pub(super) fn new() -> Self {
        let apartment = ComApartment::init();
        let uia = apartment.as_ref().and_then(|_| {
            // SAFETY: COM is initialised on this worker thread; the class id is
            // the documented UI Automation client.
            let created: windows::core::Result<IUIAutomation> = unsafe {
                CoCreateInstance(&CUIAutomation, None::<&IUnknown>, CLSCTX_INPROC_SERVER)
            };
            let uia = created.ok()?;
            if let Ok(limited) = uia.cast::<IUIAutomation2>() {
                // SAFETY: the interface is live on this thread; timeouts bound
                // cross-process UIA calls to a short worker-side budget.
                let _ = unsafe { limited.SetConnectionTimeout(UIA_TIMEOUT_MS) };
                let _ = unsafe { limited.SetTransactionTimeout(UIA_TIMEOUT_MS) };
            }
            Some(uia)
        });
        Self {
            _apartment: apartment,
            uia,
            targets: HashMap::new(),
            next_base: 0,
        }
    }

    /// Probe the hidden tray icons and mint fresh opaque ids for every item.
    ///
    /// The minimal `Shell_TrayWnd` host captures every `Shell_NotifyIcon`
    /// registration directly, so it works when the stock taskbar is hidden and
    /// returns real icon pixels. Only when the host cannot start does the
    /// probe fall back to the stock UIA/toolbar read.
    fn probe_real(&mut self) -> Result<Vec<TrayIcon>, String> {
        self.targets.clear();
        if tray_host::ensure_started()
            && let Some(items) = tray_host::snapshot()
        {
            return Ok(items);
        }
        let tray = stock_tray_window()?;
        let found = match self.uia.as_ref() {
            Some(uia) => match probe_uia(uia, tray) {
                Ok(found) => found,
                Err(uia_reason) => probe_toolbar().map_err(|_| uia_reason)?,
            },
            None => probe_toolbar()?,
        };
        let base = self.next_base;
        self.next_base = self.next_base.wrapping_add(TARGET_ID_STRIDE);
        let mut items = Vec::with_capacity(found.len().min(MAX_TRAY_OVERFLOW_ITEMS));
        for (index, found_item) in found.into_iter().enumerate() {
            if items.len() >= MAX_TRAY_OVERFLOW_ITEMS {
                break;
            }
            let id = base.wrapping_add(index as u64 + 1);
            self.targets.insert(id, found_item.target);
            items.push(TrayIcon {
                id,
                name: found_item.name,
                tooltip: found_item.tooltip,
                icon: found_item.icon,
            });
        }
        Ok(items)
    }

    /// Invoke one previously probed target.
    fn invoke_real(&self, id: u64) -> Result<(), String> {
        if tray_host::is_host_id(id) {
            return tray_host::invoke(id);
        }
        let target = self
            .targets
            .get(&id)
            .ok_or_else(|| String::from("That tray icon is no longer available"))?;
        match target {
            TrayTarget::Uia(element) => {
                // SAFETY: the element is live on this worker thread and the
                // pattern id is the documented Invoke pattern.
                let pattern: IUIAutomationInvokePattern =
                    unsafe { element.GetCurrentPatternAs(UIA_InvokePatternId) }
                        .map_err(|_| String::from("That tray icon cannot be invoked"))?;
                // SAFETY: the pattern belongs to the live element.
                unsafe { pattern.Invoke() }
                    .map_err(|_| String::from("Windows could not invoke the tray icon"))
            }
            TrayTarget::Toolbar { toolbar, index } => invoke_toolbar(*toolbar, *index),
        }
    }
}

impl TrayProbe for RealTrayProbe {
    fn probe(&mut self) -> Result<Vec<TrayIcon>, String> {
        self.probe_real()
    }

    fn invoke(&mut self, id: u64) -> Result<(), String> {
        self.invoke_real(id)
    }

    fn removable(&mut self) -> Result<Vec<RemovableDrive>, RemovableError> {
        super::removable::enumerate_removable()
    }

    fn eject(&mut self, mount: &str) -> Result<(), RemovableError> {
        super::removable::eject_removable(mount)
    }

    fn manage(&mut self, action: TrayManageAction) -> Result<(), String> {
        let result = match action {
            TrayManageAction::TaskManager => shell::open_task_manager(),
            TrayManageAction::DiskManagement => shell::open_disk_management(),
            TrayManageAction::SafelyRemoveHardware => shell::open_safely_remove_hardware(),
        };
        result.map_err(|error| error.to_string())
    }
}

/// Find the stock primary taskbar and verify it belongs to `explorer.exe`.
fn stock_tray_window() -> Result<HWND, String> {
    // SAFETY: the class name is a static NUL-terminated wide string and the
    // window name is deliberately null.
    let window = unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) }
        .map_err(|_| String::from("The Windows notification area is not available"))?;
    if window.0.is_null() {
        return Err(String::from(
            "The Windows notification area is not available",
        ));
    }
    if !window_owned_by_explorer(window) {
        return Err(String::from(FOREIGN_SHELL_REASON));
    }
    Ok(window)
}

/// Whether a window's owning process image is `explorer.exe`.
fn window_owned_by_explorer(window: HWND) -> bool {
    let Some(process_id) = window_process_id(window) else {
        return false;
    };
    process_image_path(process_id)
        .as_deref()
        .is_some_and(is_explorer_image)
}

/// The process id owning one window.
fn window_process_id(window: HWND) -> Option<u32> {
    if window.0.is_null() {
        return None;
    }
    let mut process_id: u32 = 0;
    // SAFETY: the window handle is checked non-null and the output pointer is
    // a valid writable local.
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut process_id));
    }
    (process_id != 0).then_some(process_id)
}

/// Read a process's full image path with limited query rights.
fn process_image_path(process_id: u32) -> Option<String> {
    let handle = OwnedHandle::open(process_id, PROCESS_QUERY_LIMITED_INFORMATION)?;
    let mut buffer = [0u16; 1024];
    let mut length = buffer.len() as u32;
    // SAFETY: the handle is live, the buffer is writable and length carries
    // its capacity.
    unsafe {
        QueryFullProcessImageNameW(
            handle.0,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut length,
        )
    }
    .ok()?;
    let length = (length as usize).min(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..length]))
}

/// An owned Win32 handle closed exactly once on drop.
struct OwnedHandle(HANDLE);

impl OwnedHandle {
    /// Open one process with the requested access mask.
    fn open(
        process_id: u32,
        access: windows::Win32::System::Threading::PROCESS_ACCESS_RIGHTS,
    ) -> Option<Self> {
        // SAFETY: no handle inheritance is requested; the returned handle is
        // wrapped and closed by this guard.
        let handle = unsafe { OpenProcess(access, false, process_id) }.ok()?;
        (!handle.0.is_null()).then_some(Self(handle))
    }
}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        // SAFETY: the handle came from a successful OpenProcess and is closed
        // exactly once here.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// A remote process allocation freed on drop.
struct RemoteBuffer {
    process: OwnedHandle,
    pointer: *mut c_void,
}

impl RemoteBuffer {
    /// Allocate one bounded buffer in the target process.
    fn new(process_id: u32) -> Option<Self> {
        let process = OwnedHandle::open(
            process_id,
            PROCESS_VM_OPERATION | PROCESS_VM_READ | PROCESS_VM_WRITE,
        )?;
        // SAFETY: the process handle is live and the requested allocation is
        // one fixed bounded 1 KiB page range.
        let pointer = unsafe {
            VirtualAllocEx(
                process.0,
                None,
                REMOTE_BUFFER_BYTES,
                MEM_COMMIT | MEM_RESERVE,
                PAGE_READWRITE,
            )
        };
        if pointer.is_null() {
            return None;
        }
        Some(Self { process, pointer })
    }

    /// Read one plain value out of the remote buffer.
    fn read<T>(&self, value: &mut T) -> bool {
        let size = std::mem::size_of::<T>();
        let mut read = 0usize;
        // SAFETY: the remote pointer is a live allocation of at least
        // REMOTE_BUFFER_BYTES and the destination is a valid local of size T.
        unsafe {
            ReadProcessMemory(
                self.process.0,
                self.pointer.cast_const(),
                (value as *mut T).cast(),
                size,
                Some(&mut read),
            )
        }
        .is_ok()
            && read == size
    }

    /// Read a bounded UTF-16 buffer out of the remote allocation.
    fn read_wide(&self, max_units: usize) -> String {
        let units = max_units.min(MAX_TOOLTIP_CHARS);
        let bytes = units * std::mem::size_of::<u16>();
        let mut buffer = vec![0u16; units];
        if bytes > REMOTE_BUFFER_BYTES {
            return String::new();
        }
        let mut read = 0usize;
        // SAFETY: the destination buffer has room for `bytes` and the remote
        // allocation is at least that large.
        let ok = unsafe {
            ReadProcessMemory(
                self.process.0,
                self.pointer.cast_const(),
                buffer.as_mut_ptr().cast(),
                bytes,
                Some(&mut read),
            )
        }
        .is_ok();
        if !ok {
            return String::new();
        }
        let length = (read / std::mem::size_of::<u16>()).min(buffer.len());
        String::from_utf16_lossy(&buffer[..length])
    }
}

impl Drop for RemoteBuffer {
    fn drop(&mut self) {
        // SAFETY: the pointer came from VirtualAllocEx on this handle and is
        // released exactly once with MEM_RELEASE.
        let _ = unsafe { VirtualFreeEx(self.process.0, self.pointer, 0, MEM_RELEASE) };
    }
}

/// Find one explorer-owned top-level window of a stock overflow class.
fn find_stock_window(class: PCWSTR) -> Option<HWND> {
    // SAFETY: the class name is a static NUL-terminated wide string and the
    // window name is deliberately null.
    let window = unsafe { FindWindowW(class, PCWSTR::null()) }.ok()?;
    if window.0.is_null() || !window_owned_by_explorer(window) {
        return None;
    }
    Some(window)
}

/// The stock overflow flyout window, when it already exists.
fn find_overflow_window() -> Option<HWND> {
    find_stock_window(w!("TopLevelWindowForOverflowXamlIsland"))
        .or_else(|| find_stock_window(w!("NotifyIconOverflowWindow")))
}

/// Wait the bounded worker budget for the overflow window to appear.
fn wait_for_overflow_window() -> Option<HWND> {
    let deadline = Instant::now() + Duration::from_millis(PROBE_TIMEOUT_MS);
    loop {
        if let Some(window) = find_overflow_window() {
            return Some(window);
        }
        if Instant::now() >= deadline {
            return None;
        }
        // Bounded worker-side wait; this never runs on the UI thread and
        // exits as soon as the stock overflow appears or the budget elapses.
        std::thread::sleep(Duration::from_millis(PROBE_POLL_MS));
    }
}

/// Probe the stock notification overflow through UI Automation first.
fn probe_uia(uia: &IUIAutomation, tray: HWND) -> Result<Vec<FoundItem>, String> {
    let existing = find_overflow_window();
    let mut opened = false;
    let overflow = match existing {
        Some(window) => window,
        None => {
            let button = find_overflow_button(uia, tray).ok_or_else(|| {
                String::from("The Windows hidden-icon overflow button was not found")
            })?;
            // SAFETY: the button element is live and the pattern id is the
            // documented Invoke pattern.
            let pattern: IUIAutomationInvokePattern =
                unsafe { button.GetCurrentPatternAs(UIA_InvokePatternId) }
                    .map_err(|_| String::from("The hidden-icon overflow cannot be opened"))?;
            // SAFETY: the pattern belongs to the live stock overflow button.
            unsafe { pattern.Invoke() }
                .map_err(|_| String::from("The hidden-icon overflow could not be opened"))?;
            opened = true;
            match wait_for_overflow_window() {
                Some(window) => window,
                None => {
                    close_overflow_flyout();
                    return Err(String::from(
                        "The Windows hidden-icon overflow did not open in time",
                    ));
                }
            }
        }
    };
    let result = read_overflow_uia(uia, overflow);
    if opened {
        close_overflow_flyout();
    }
    result
}

/// Find the stock hidden-icons chevron button in the taskbar UIA tree.
fn find_overflow_button(uia: &IUIAutomation, tray: HWND) -> Option<IUIAutomationElement> {
    // SAFETY: the handle is the explorer-owned taskbar window and the UIA
    // client is live on this worker thread.
    let root = unsafe { uia.ElementFromHandle(tray) }.ok()?;
    // SAFETY: creates a fresh true condition owned by the caller.
    let condition = unsafe { uia.CreateTrueCondition() }.ok()?;
    // SAFETY: the condition is live for the call.
    let all = unsafe { root.FindAll(TreeScope_Descendants, &condition) }.ok()?;
    // SAFETY: the array is live on this thread.
    let count = unsafe { all.Length() }
        .unwrap_or(0)
        .clamp(0, MAX_UIA_ELEMENTS as i32);
    let mut elements = Vec::new();
    let mut candidates = Vec::new();
    for index in 0..count {
        // SAFETY: index is within the bounded reported length.
        let Ok(element) = (unsafe { all.GetElement(index) }) else {
            continue;
        };
        // SAFETY: the element is live on this thread.
        let Ok(control) = (unsafe { element.CurrentControlType() }) else {
            continue;
        };
        if control != UIA_ButtonControlTypeId {
            continue;
        }
        // SAFETY: only the documented Invoke pattern is queried.
        if unsafe { element.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) }
            .is_err()
        {
            continue;
        }
        // SAFETY: each getter reads one live property on this thread; a
        // missing property degrades to an empty string or the taskbar origin.
        let candidate = OverflowCandidate {
            name: unsafe { element.CurrentName() }
                .map(|value| value.to_string())
                .unwrap_or_default(),
            automation_id: unsafe { element.CurrentAutomationId() }
                .map(|value| value.to_string())
                .unwrap_or_default(),
            class_name: unsafe { element.CurrentClassName() }
                .map(|value| value.to_string())
                .unwrap_or_default(),
            help: unsafe { element.CurrentHelpText() }
                .map(|value| value.to_string())
                .unwrap_or_default(),
            left: unsafe { element.CurrentBoundingRectangle() }
                .map(|rect| rect.left)
                .unwrap_or(i32::MAX),
        };
        elements.push(element);
        candidates.push(candidate);
    }
    pick_overflow(&candidates).and_then(|index| elements.get(index).cloned())
}

/// Read the hidden-icon controls inside one explorer-owned overflow window.
fn read_overflow_uia(uia: &IUIAutomation, overflow: HWND) -> Result<Vec<FoundItem>, String> {
    // SAFETY: the handle is the verified stock overflow window and the UIA
    // client is live on this worker thread.
    let root = unsafe { uia.ElementFromHandle(overflow) }
        .map_err(|_| String::from("The Windows hidden-icon overflow is unreadable"))?;
    // SAFETY: creates a fresh true condition owned by the caller.
    let condition = unsafe { uia.CreateTrueCondition() }
        .map_err(|_| String::from("The Windows hidden-icon overflow is unreadable"))?;
    // SAFETY: the condition is live for the call.
    let all = unsafe { root.FindAll(TreeScope_Descendants, &condition) }
        .map_err(|_| String::from("The Windows hidden-icon overflow is unreadable"))?;
    // SAFETY: the array is live on this thread.
    let count = unsafe { all.Length() }
        .unwrap_or(0)
        .clamp(0, MAX_UIA_ELEMENTS as i32);
    let mut items = Vec::new();
    for index in 0..count {
        if items.len() >= MAX_TRAY_OVERFLOW_ITEMS {
            break;
        }
        // SAFETY: index is within the bounded reported length.
        let Ok(element) = (unsafe { all.GetElement(index) }) else {
            continue;
        };
        // SAFETY: the element is live on this thread.
        let Ok(control) = (unsafe { element.CurrentControlType() }) else {
            continue;
        };
        if control != UIA_ButtonControlTypeId && control != UIA_ListItemControlTypeId {
            continue;
        }
        // SAFETY: only the documented Invoke pattern is queried.
        if unsafe { element.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) }
            .is_err()
        {
            continue;
        }
        // SAFETY: the element is live on this thread.
        let name = unsafe { element.CurrentName() }
            .map(|value| value.to_string())
            .unwrap_or_default();
        // SAFETY: the element is live on this thread.
        let automation_id = unsafe { element.CurrentAutomationId() }
            .map(|value| value.to_string())
            .unwrap_or_default();
        let name = name.trim();
        if name.is_empty() || is_overflow_chrome(name, &automation_id) {
            continue;
        }
        // SAFETY: the element is live on this thread.
        let tooltip = unsafe { element.CurrentHelpText() }
            .map(|value| value.to_string())
            .ok()
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());
        // SAFETY: the element is live on this thread; a zero handle is
        // handled by `icon_from_hwnd`.
        let icon = unsafe { element.CurrentNativeWindowHandle() }
            .ok()
            .and_then(icon_from_hwnd);
        items.push(FoundItem {
            target: TrayTarget::Uia(element.clone()),
            name: name.to_owned(),
            tooltip,
            icon,
        });
    }
    Ok(items)
}

/// Close the stock overflow flyout this probe opened with one Escape tap.
fn close_overflow_flyout() {
    // SAFETY: keybd_event takes plain integer arguments and injects one
    // Escape press and release; the probe only calls this after it opened the
    // stock overflow flyout itself on the worker thread.
    unsafe {
        keybd_event(VK_ESCAPE as u8, 0, 0, 0);
        keybd_event(VK_ESCAPE as u8, 0, KEYEVENTF_KEYUP, 0);
    }
}

/// Guarded toolbar fallback for the classic Windows notification overflow.
fn probe_toolbar() -> Result<Vec<FoundItem>, String> {
    let overflow = find_stock_window(w!("NotifyIconOverflowWindow"))
        .ok_or_else(|| String::from("The Windows hidden-icon overflow is not available"))?;
    // SAFETY: the parent is the verified stock overflow window; the class name
    // is a static NUL-terminated wide string and the title is null.
    let toolbar =
        unsafe { FindWindowExW(Some(overflow), None, w!("ToolbarWindow32"), PCWSTR::null()) }
            .map_err(|_| String::from("The Windows notification toolbar is not available"))?;
    if toolbar.0.is_null() || !window_owned_by_explorer(toolbar) {
        return Err(String::from(
            "The Windows notification toolbar is not available",
        ));
    }
    let process_id = window_process_id(toolbar)
        .ok_or_else(|| String::from("The Windows notification toolbar is not available"))?;
    let remote = RemoteBuffer::new(process_id)
        .ok_or_else(|| String::from("The Windows notification toolbar is unreadable"))?;
    // SAFETY: the toolbar is a verified stock window; TB_BUTTONCOUNT takes no
    // pointers and returns the bounded button count.
    let count =
        unsafe { SendMessageW(toolbar, TB_BUTTONCOUNT, Some(WPARAM(0)), Some(LPARAM(0))) }.0;
    if count <= 0 {
        return Ok(Vec::new());
    }
    let limit = (count as usize).min(MAX_TRAY_OVERFLOW_ITEMS);
    let mut items = Vec::with_capacity(limit);
    for index in 0..limit {
        let mut button = TBBUTTON::default();
        // SAFETY: the remote buffer is a live allocation of at least
        // `size_of::<TBBUTTON>()`; TB_GETBUTTON writes one button there.
        let ok = unsafe {
            SendMessageW(
                toolbar,
                TB_GETBUTTON,
                Some(WPARAM(index)),
                Some(LPARAM(remote.pointer as isize)),
            )
        }
        .0;
        if ok == 0 || !remote.read(&mut button) {
            continue;
        }
        // SAFETY: the toolbar is live and TB_GETBUTTONTEXTW copies the button
        // text into the bounded remote buffer.
        let text_length = unsafe {
            SendMessageW(
                toolbar,
                TB_GETBUTTONTEXTW,
                Some(WPARAM(button.idCommand as usize)),
                Some(LPARAM(remote.pointer as isize)),
            )
        }
        .0;
        let name = if text_length > 0 {
            remote.read_wide((text_length as usize).min(MAX_TOOLTIP_CHARS))
        } else {
            String::new()
        };
        items.push(FoundItem {
            target: TrayTarget::Toolbar {
                toolbar,
                index: index as i32,
            },
            name,
            tooltip: None,
            icon: None,
        });
    }
    Ok(items)
}

/// Invoke one classic toolbar button with a bounded posted left click.
fn invoke_toolbar(toolbar: HWND, index: i32) -> Result<(), String> {
    if toolbar.0.is_null() || !window_owned_by_explorer(toolbar) {
        return Err(String::from("That tray icon is no longer available"));
    }
    let process_id = window_process_id(toolbar)
        .ok_or_else(|| String::from("That tray icon is no longer available"))?;
    let remote = RemoteBuffer::new(process_id)
        .ok_or_else(|| String::from("The tray icon could not be invoked"))?;
    // SAFETY: the toolbar is a verified stock window and TB_GETITEMRECT writes
    // one RECT into the bounded remote buffer.
    let ok = unsafe {
        SendMessageW(
            toolbar,
            TB_GETITEMRECT,
            Some(WPARAM(index as usize)),
            Some(LPARAM(remote.pointer as isize)),
        )
    }
    .0;
    if ok == 0 {
        return Err(String::from("The tray icon could not be located"));
    }
    let mut rect = RECT::default();
    if !remote.read(&mut rect) {
        return Err(String::from("The tray icon could not be located"));
    }
    let x = (rect.left + rect.right) / 2;
    let y = (rect.top + rect.bottom) / 2;
    let lparam = ((isize::from(y as i16) & 0xFFFF) << 16) | (isize::from(x as i16) & 0xFFFF);
    // SAFETY: the toolbar is a verified stock window and the coordinates are
    // the centre of the button's own reported rectangle.
    unsafe {
        PostMessageW(
            Some(toolbar),
            WM_LBUTTONDOWN,
            WPARAM(MK_LBUTTON_STATE),
            LPARAM(lparam),
        )
    }
    .map_err(|_| String::from("The tray icon could not be invoked"))?;
    // SAFETY: as above; releasing the same point completes the click.
    unsafe { PostMessageW(Some(toolbar), WM_LBUTTONUP, WPARAM(0), LPARAM(lparam)) }
        .map_err(|_| String::from("The tray icon could not be invoked"))?;
    Ok(())
}

/// Extract a bounded RGBA icon from a control's native window handle.
fn icon_from_hwnd(hwnd: HWND) -> Option<TrayIconImage> {
    if hwnd.0.is_null() {
        return None;
    }
    let mut icon = HICON::default();
    for which in [ICON_SMALL2, ICON_SMALL] {
        // SAFETY: the window handle is live and WM_GETICON takes plain
        // integer arguments.
        let value = unsafe {
            SendMessageW(
                hwnd,
                WM_GETICON,
                Some(WPARAM(which as usize)),
                Some(LPARAM(0)),
            )
        };
        if value.0 != 0 {
            icon = HICON(value.0 as *mut c_void);
            break;
        }
    }
    if icon.0.is_null() {
        // SAFETY: the window handle is live; the query reads the class icon.
        let value = unsafe { GetClassLongPtrW(hwnd, GCLP_HICONSM) };
        if value != 0 {
            icon = HICON(value as *mut c_void);
        }
    }
    if icon.0.is_null() {
        return None;
    }
    icon_to_image(icon)
}

/// Copy one HICON's colour bitmap into bounded straight-alpha RGBA.
fn icon_to_image(icon: HICON) -> Option<TrayIconImage> {
    let mut info = ICONINFO::default();
    // SAFETY: the icon handle is live, from WM_GETICON or the class, and is
    // not destroyed here because it belongs to the source window.
    if unsafe { GetIconInfo(icon, &mut info) }.is_err() {
        return None;
    }
    let color = info.hbmColor;
    let mask = info.hbmMask;
    let image = if color.0.is_null() {
        None
    } else {
        crate::taskbar::icons::bitmap_to_rgba_sized(color, MAX_TRAY_ICON_SIDE as i32)
    };
    if !color.0.is_null() {
        // SAFETY: GetIconInfo created this colour bitmap and it is deleted once.
        let _ = unsafe { DeleteObject(HGDIOBJ(color.0)) };
    }
    if !mask.0.is_null() {
        // SAFETY: GetIconInfo created this mask bitmap and it is deleted once.
        let _ = unsafe { DeleteObject(HGDIOBJ(mask.0)) };
    }
    image.map(|image| TrayIconImage {
        width: image.width,
        height: image.height,
        rgba: image.as_bytes().to_vec(),
    })
}
