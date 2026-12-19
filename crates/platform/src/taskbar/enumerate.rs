//! `EnumWindows` filtering, identity resolution and grouping.
//!
//! The filter follows the Muelle evidence: a real app window is visible, has a
//! title, is not a tool window, is not cloaked by DWM, is not owned by another
//! window, is not one of the shell's desktop/taskbar windows and does not
//! belong to Openotch itself. Apps are grouped by normalized identity: the
//! packaged-app AUMID when present, otherwise the lowercase executable path.
//!
//! Grouping and identity helpers are pure and unit-tested with fixtures; only
//! [`enumerate`] calls Win32, and it is only called on the taskbar worker.

#![allow(unsafe_code)]

use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::size_of;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::{HWND as WinHwnd, PROPERTYKEY};
use windows::Win32::System::Com::StructuredStorage::PropVariantClear;
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::core::{GUID, PWSTR};
use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MONITORINFOEXW, MonitorFromWindow,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GWL_EXSTYLE, GetClassNameW, GetForegroundWindow, GetWindow,
    GetWindowLongW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
    IsIconic, IsWindowVisible, WS_EX_TOOLWINDOW,
};
use windows_sys::core::BOOL;

use super::icon_cache::IconCache;
use super::icons::{self, IconSource};
use super::{
    AppEntry, AppId, AppWindow, AppsSnapshot, IconImage, MAX_APPS, MAX_WINDOWS_PER_APP,
    TaskbarError,
};

/// `PKEY_AppUserModel_ID`: the packaged/web app identity on a window.
const PKEY_APPUSERMODEL_ID: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3),
    pid: 5,
};

/// Window classes owned by the desktop, wallpaper or taskbar.
pub(crate) const SHELL_CLASSES: [&str; 4] = [
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
];

/// Longest window title read, in UTF-16 units.
const TITLE_CHARS: usize = 512;
/// Longest class name read, in UTF-16 units.
const CLASS_CHARS: usize = 256;
/// Longest process image path read, in UTF-16 units.
const PATH_CHARS: usize = 1024;

/// Facts that decide whether a top-level window belongs in the app roster.
#[derive(Clone, Copy, Debug)]
struct WindowFacts {
    visible: bool,
    has_title: bool,
    tool_window: bool,
    cloaked: bool,
    owned: bool,
    own_process: bool,
    shell_class: bool,
    empty_rect: bool,
}

impl WindowFacts {
    /// Whether every rule admits this window.
    fn keep(self) -> bool {
        self.visible
            && self.has_title
            && !self.tool_window
            && !self.cloaked
            && !self.owned
            && !self.own_process
            && !self.shell_class
            && !self.empty_rect
    }
}

/// One admitted window before grouping.
#[derive(Clone, Debug)]
struct RawWindow {
    hwnd: i64,
    app_id: AppId,
    name: String,
    icon_source: IconSource,
    title: String,
    monitor: String,
    minimized: bool,
    foreground: bool,
}

/// Enumerate the desktop and return the grouped app roster.
pub(crate) fn enumerate(cache: &mut IconCache) -> Result<AppsSnapshot, TaskbarError> {
    let mut windows: Vec<RawWindow> = Vec::new();
    let pointer = &mut windows as *mut Vec<RawWindow> as LPARAM;
    // SAFETY: the callback only runs during this call and receives `pointer`,
    // which points at a live local vector; every Win32 query in the callback
    // uses an OS handle and initialized local buffers.
    let enumerated = unsafe { EnumWindows(Some(collect_window), pointer) };
    if enumerated == 0 {
        return Err(TaskbarError::unavailable(
            "Windows could not enumerate open windows",
        ));
    }
    Ok(AppsSnapshot {
        apps: group(windows, cache),
        generated_at: now_millis(),
        unavailable: None,
    })
}

/// `EnumWindows` callback: admit one window and continue.
unsafe extern "system" fn collect_window(window: HWND, pointer: LPARAM) -> BOOL {
    // SAFETY: `pointer` is the live vector address supplied by `enumerate`,
    // and the callback runs synchronously inside that call.
    let windows = unsafe { &mut *(pointer as *mut Vec<RawWindow>) };
    if let Some(raw) = unsafe { inspect_window(window) } {
        windows.push(raw);
    }
    1
}

/// Apply the filter and resolve identity for one window.
unsafe fn inspect_window(window: HWND) -> Option<RawWindow> {
    let length = unsafe { GetWindowTextLengthW(window) };
    if length <= 0 {
        return None;
    }
    let mut title_buffer = [0u16; TITLE_CHARS];
    let capacity = title_buffer.len().min(length as usize + 1);
    let copied = unsafe { GetWindowTextW(window, title_buffer.as_mut_ptr(), capacity as i32) };
    let title = String::from_utf16_lossy(&title_buffer[..copied.max(0) as usize]);
    if title.trim().is_empty() {
        return None;
    }

    let mut process_id = 0u32;
    unsafe {
        GetWindowThreadProcessId(window, &mut process_id);
    }
    let own_process = process_id == std::process::id();
    let style = unsafe { GetWindowLongW(window, GWL_EXSTYLE) } as u32;
    let owner = unsafe { GetWindow(window, GW_OWNER) };
    let mut cloaked = 0u32;
    // SAFETY: `cloaked` is writable and the attribute is a DWORD.
    let cloaked = unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED as u32,
            &mut cloaked as *mut u32 as *mut c_void,
            size_of::<u32>() as u32,
        ) == 0
            && cloaked != 0
    };
    let mut rect = windows_sys::Win32::Foundation::RECT::default();
    let have_rect = unsafe { GetWindowRect(window, &mut rect) } != 0;
    let empty_rect = !have_rect || rect.right <= rect.left || rect.bottom <= rect.top;
    let class = class_name(window);
    let facts = WindowFacts {
        visible: unsafe { IsWindowVisible(window) } != 0,
        has_title: true,
        tool_window: style & WS_EX_TOOLWINDOW != 0,
        cloaked,
        owned: !owner.is_null(),
        own_process,
        shell_class: SHELL_CLASSES
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(&class)),
        empty_rect,
    };
    if !facts.keep() {
        return None;
    }

    let aumid = unsafe { window_aumid(window) };
    let process_path = process_image_path(process_id);
    let (app_id, name, icon_source) =
        resolve_identity(aumid.as_deref(), process_path.as_deref(), process_id);
    Some(RawWindow {
        hwnd: window as i64,
        app_id,
        name,
        icon_source,
        title,
        monitor: monitor_name(window),
        minimized: unsafe { IsIconic(window) } != 0,
        foreground: unsafe { GetForegroundWindow() } == window,
    })
}

/// Resolve the normalized identity, display name and icon source.
pub(crate) fn resolve_identity(
    aumid: Option<&str>,
    process_path: Option<&Path>,
    process_id: u32,
) -> (AppId, String, IconSource) {
    if let Some(aumid) = aumid.map(str::trim).filter(|value| !value.is_empty()) {
        let id = AppId::new(format!("shell:AppsFolder\\{aumid}"));
        return (
            id,
            display_name_from_aumid(aumid),
            IconSource::ParsingName(format!("shell:AppsFolder\\{aumid}")),
        );
    }
    if let Some(path) = process_path {
        return (
            AppId::new(path.to_string_lossy().to_lowercase()),
            display_name_from_path(path),
            IconSource::Path(path.to_path_buf()),
        );
    }
    (
        AppId::new(format!("process:{process_id}")),
        String::from("App"),
        IconSource::None,
    )
}

/// Group raw windows into one entry per normalized identity, preserving the
/// foreground/z-order enumeration order. The foreground window becomes the
/// first window of its app.
fn group(windows: Vec<RawWindow>, cache: &mut IconCache) -> Vec<AppEntry> {
    let mut apps: Vec<AppEntry> = Vec::new();
    let mut index: HashMap<AppId, usize> = HashMap::new();
    for window in windows {
        if let Some(&position) = index.get(&window.app_id) {
            let app = &mut apps[position];
            app.foreground |= window.foreground;
            let entry = AppWindow {
                hwnd: window.hwnd,
                title: window.title,
                monitor: window.monitor,
                minimized: window.minimized,
            };
            if window.foreground {
                app.windows.insert(0, entry);
            } else {
                app.windows.push(entry);
            }
            app.windows.truncate(MAX_WINDOWS_PER_APP);
            continue;
        }
        if apps.len() >= MAX_APPS {
            continue;
        }
        let icon: Option<IconImage> = cache.icon(&window.icon_source);
        index.insert(window.app_id.clone(), apps.len());
        apps.push(AppEntry {
            id: window.app_id,
            name: window.name,
            pinned: false,
            running: true,
            foreground: window.foreground,
            windows: vec![AppWindow {
                hwnd: window.hwnd,
                title: window.title,
                monitor: window.monitor,
                minimized: window.minimized,
            }],
            icon,
        });
    }
    apps
}

/// A display name for an executable path: its stem, split and title-cased.
fn display_name_from_path(path: &Path) -> String {
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("App");
    prettify(stem)
}

/// A display name for an AUMID: the package segment after the publisher suffix.
fn display_name_from_aumid(aumid: &str) -> String {
    let package = aumid.split('!').next().unwrap_or(aumid);
    let package = package
        .rsplit_once('_')
        .map_or(package, |(name, _publisher)| name);
    let tail = package.rsplit('.').next().unwrap_or(package);
    prettify(tail)
}

/// Split a machine name on separators and capitalise each word.
fn prettify(value: &str) -> String {
    let mut words = Vec::new();
    for word in value.split(['_', '-', '.']).filter(|word| !word.is_empty()) {
        let mut chars = word.chars();
        let Some(first) = chars.next() else {
            continue;
        };
        let mut capitalized = String::new();
        capitalized.extend(first.to_uppercase());
        capitalized.extend(chars);
        words.push(capitalized);
    }
    if words.is_empty() {
        String::from("App")
    } else {
        words.join(" ")
    }
}

/// Read the window class name without allocating a `String` until the copy.
pub(crate) fn class_name(window: HWND) -> String {
    let mut buffer = [0u16; CLASS_CHARS];
    // SAFETY: the buffer has room for `CLASS_CHARS` UTF-16 units.
    let length = unsafe { GetClassNameW(window, buffer.as_mut_ptr(), buffer.len() as i32) };
    if length <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buffer[..length as usize])
}

/// Read `PKEY_AppUserModel_ID` from a window's Shell property store.
///
/// # Safety
///
/// `window` must be a live top-level window handle valid for this call.
pub(crate) unsafe fn window_aumid(window: HWND) -> Option<String> {
    let handle = WinHwnd(window);
    // SAFETY: the window handle is live for the current enumeration pass.
    let store: IPropertyStore = unsafe { SHGetPropertyStoreForWindow(handle) }.ok()?;
    // SAFETY: the key is the documented static PKEY and the store is live.
    let mut variant = unsafe { store.GetValue(&PKEY_APPUSERMODEL_ID) }.ok()?;
    // SAFETY: `variant` is a live PROPVARIANT from the store.
    let text = unsafe {
        windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc(&variant)
    }
    .ok()
    .and_then(|pointer: PWSTR| {
        // SAFETY: the pointer is a null-terminated task-allocated string.
        let value = unsafe { pointer.to_string() }.ok();
        icons::free_shell_string(pointer);
        value
    });
    // SAFETY: the variant is not used after this clear.
    let _ = unsafe { PropVariantClear(&mut variant) };
    text.filter(|value| !value.trim().is_empty())
}

/// Read a process's full image path with limited query rights.
pub(crate) fn process_image_path(process_id: u32) -> Option<PathBuf> {
    // SAFETY: no inherited handles; a zero access mask is not added.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process_id) };
    if handle.is_null() {
        return None;
    }
    let mut buffer = [0u16; PATH_CHARS];
    let mut length = buffer.len() as u32;
    // SAFETY: `buffer` is writable and `length` carries its capacity.
    let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buffer.as_mut_ptr(), &mut length) };
    // SAFETY: the handle came from OpenProcess and is closed once.
    unsafe {
        let _ = CloseHandle(handle);
    }
    if ok == 0 {
        return None;
    }
    Some(PathBuf::from(String::from_utf16_lossy(
        &buffer[..length as usize],
    )))
}

/// The monitor device name for a window, lowercased.
fn monitor_name(window: HWND) -> String {
    // SAFETY: the window handle is live for the enumeration pass.
    let monitor = unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) };
    if monitor.is_null() {
        return String::from("display:unknown");
    }
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: `info` is writable and its size field is set as required.
    let have = unsafe { GetMonitorInfoW(monitor, &mut info.monitorInfo as *mut MONITORINFO) } != 0;
    if !have {
        return String::from("display:unknown");
    }
    let length = info
        .szDevice
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(info.szDevice.len());
    let name = String::from_utf16_lossy(&info.szDevice[..length]);
    if name.is_empty() {
        String::from("display:unknown")
    } else {
        name.to_lowercase()
    }
}

/// Milliseconds since the Unix epoch.
fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> WindowFacts {
        WindowFacts {
            visible: true,
            has_title: true,
            tool_window: false,
            cloaked: false,
            owned: false,
            own_process: false,
            shell_class: false,
            empty_rect: false,
        }
    }

    #[test]
    fn a_normal_titled_window_is_kept() {
        assert!(facts().keep());
    }

    #[test]
    fn every_filter_rejects_its_window() {
        for change in [
            |facts: &mut WindowFacts| facts.visible = false,
            |facts: &mut WindowFacts| facts.has_title = false,
            |facts: &mut WindowFacts| facts.tool_window = true,
            |facts: &mut WindowFacts| facts.cloaked = true,
            |facts: &mut WindowFacts| facts.owned = true,
            |facts: &mut WindowFacts| facts.own_process = true,
            |facts: &mut WindowFacts| facts.shell_class = true,
            |facts: &mut WindowFacts| facts.empty_rect = true,
        ] {
            let mut value = facts();
            change(&mut value);
            assert!(!value.keep(), "{value:?} must be filtered out");
        }
    }

    #[test]
    fn aumid_wins_over_the_executable_path() {
        let (id, name, source) = resolve_identity(
            Some("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"),
            Some(Path::new(r"C:\Windows\System32\ApplicationFrameHost.exe")),
            10,
        );
        assert_eq!(
            id.as_str(),
            "shell:AppsFolder\\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"
        );
        assert_eq!(name, "WindowsCalculator");
        assert!(matches!(source, IconSource::ParsingName(_)));
    }

    #[test]
    fn a_normal_app_uses_the_lowercase_executable_path() {
        let (id, name, source) = resolve_identity(
            None,
            Some(Path::new(r"C:\Windows\System32\notepad.exe")),
            20,
        );
        assert_eq!(
            id.as_str(),
            r"c:\windows\system32\notepad.exe".to_lowercase()
        );
        assert_eq!(name, "Notepad");
        assert!(matches!(source, IconSource::Path(_)));
    }

    #[test]
    fn a_missing_source_falls_back_to_the_process_id() {
        let (id, name, source) = resolve_identity(None, None, 42);
        assert_eq!(id.as_str(), "process:42");
        assert_eq!(name, "App");
        assert_eq!(source, IconSource::None);
    }

    #[test]
    fn display_names_split_machine_spelling() {
        assert_eq!(
            display_name_from_path(Path::new("WindowsTerminal.exe")),
            "WindowsTerminal"
        );
        assert_eq!(
            display_name_from_path(Path::new("code_insiders.exe")),
            "Code Insiders"
        );
        assert_eq!(
            display_name_from_aumid("Microsoft.Windows.Photos_8wekyb3d8bbwe!App"),
            "Photos"
        );
    }

    #[test]
    fn shell_classes_are_compared_without_case() {
        assert!("Progman".eq_ignore_ascii_case("progman"));
        assert!(
            SHELL_CLASSES
                .iter()
                .any(|class| class.eq_ignore_ascii_case("shell_traywnd"))
        );
    }
}
