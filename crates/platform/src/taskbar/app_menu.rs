//! App right-click menu worker: jump-list data and per-app Windows actions.
//!
//! One worker thread (`openotch-app-menu`) answers bounded jump-list reads and
//! performs the menu actions that are not plain shell key chords: elevation,
//! Explorer reveal, the file properties dialog, maximize/restore, close, end
//! task and opening one jump-list target. Every action stays behind a typed
//! backend so tests record actions without launching, elevating, killing or
//! touching a window; guards reject protected processes, Windows shell windows
//! and the app's own process. Nothing here runs on the UI thread.

#![allow(unsafe_code)]

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, SyncSender};

use windows::Win32::UI::Shell::{SHOP_FILEPATH, SHObjectProperties};
use windows::core::PCWSTR;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, QueryFullProcessImageNameW,
    TerminateProcess,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetWindowThreadProcessId, IsWindow, IsZoomed, SW_MAXIMIZE, SW_RESTORE,
    ShowWindowAsync,
};

use super::catalog::launch_launcher;
use super::icons::ComGuard;
use super::shortcut::{open_path, resolve_shortcut, reveal_path, run_as_admin, wide};
use super::{AppId, CatalogLauncher, TaskbarError};

mod jump_list;

pub use jump_list::{
    MAX_JUMP_ITEMS, MAX_JUMP_SECTIONS, MAX_JUMP_TITLE_CHARS, normalize_jump_sections,
};
use jump_list::{query_document_lists, validate_jump_target};

/// Longest filesystem path accepted for a menu target, in characters.
const MAX_TARGET_PATH_CHARS: usize = 1024;
/// App-menu command queue bound.
const COMMAND_QUEUE: usize = 8;
/// App-menu event queue bound.
const EVENT_QUEUE: usize = 8;
/// Critical system images the End task guard refuses to terminate.
const PROTECTED_IMAGES: &[&str] = &[
    "csrss.exe",
    "wininit.exe",
    "winlogon.exe",
    "services.exe",
    "lsass.exe",
    "smss.exe",
    "dwm.exe",
    "fontdrvhost.exe",
    "sihost.exe",
    "explorer.exe",
    "system",
    "registry",
    "memory compression",
    "secure system",
];
/// Windows shell window classes the window guards refuse to manage.
const SHELL_CLASSES: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "Windows.UI.Core.CoreWindow",
    "ApplicationManager_DesktopShellWindow",
    "MultitaskingViewFrame",
    "ForegroundStaging",
    "XamlExplorerHostIslandWindow",
];

/// How one jump-list item or launch target opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppJumpTarget {
    /// Filesystem path opened with `ShellExecute`.
    Path(PathBuf),
    /// Validated http/https URL opened with `ShellExecute`.
    Url(String),
    /// Packaged app identity activated through the activation manager.
    Aumid(String),
}

/// One jump-list item returned by the worker or a deterministic fixture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppJumpItem {
    /// Visible row title.
    pub title: String,
    /// What activating the row opens.
    pub target: AppJumpTarget,
}

/// One titled jump-list section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppJumpSection {
    /// Section header copy.
    pub title: String,
    /// Rows in display order.
    pub items: Vec<AppJumpItem>,
}

/// Bounded per-app jump-list data; empty sections are hidden by the shell.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppJumpList {
    /// Sections in display order, already bounded and deduplicated.
    pub sections: Vec<AppJumpSection>,
    /// Why Windows could not provide a list for this app, when it could not.
    pub unavailable: Option<String>,
}

/// Which app-menu action a result names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppMenuActionKind {
    /// Run as administrator.
    RunAsAdmin,
    /// Open file location.
    OpenFileLocation,
    /// File properties dialog.
    Properties,
    /// Maximize or restore the window.
    FitToScreen,
    /// Post the close request.
    CloseWindow,
    /// End the app's process.
    EndTask,
    /// Open one jump-list target.
    Launch,
}

impl AppMenuActionKind {
    /// The user-facing action label used in failure notices.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::RunAsAdmin => "Run as administrator",
            Self::OpenFileLocation => "Open file location",
            Self::Properties => "Properties",
            Self::FitToScreen => "Fit to screen",
            Self::CloseWindow => "Close window",
            Self::EndTask => "End task",
            Self::Launch => "Open item",
        }
    }
}

/// One app-menu action executed on the worker thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppMenuAction {
    /// Elevate one desktop app with the `runas` verb.
    RunAsAdmin,
    /// Reveal the app's exe or resolved shortcut target in Explorer.
    OpenFileLocation,
    /// Show the file properties dialog for the app's exe or shortcut.
    Properties,
    /// Maximize the app's window, or restore it when already maximized.
    FitToScreen,
    /// Post `WM_CLOSE` to the app's window so the app keeps its prompts.
    CloseWindow,
    /// Terminate the app's process after the conservative guards pass.
    EndTask,
    /// Open one jump-list item target.
    Launch(AppJumpTarget),
}

impl AppMenuAction {
    /// The small result kind that names this action.
    #[must_use]
    pub const fn kind(&self) -> AppMenuActionKind {
        match self {
            Self::RunAsAdmin => AppMenuActionKind::RunAsAdmin,
            Self::OpenFileLocation => AppMenuActionKind::OpenFileLocation,
            Self::Properties => AppMenuActionKind::Properties,
            Self::FitToScreen => AppMenuActionKind::FitToScreen,
            Self::CloseWindow => AppMenuActionKind::CloseWindow,
            Self::EndTask => AppMenuActionKind::EndTask,
            Self::Launch(_) => AppMenuActionKind::Launch,
        }
    }
}

/// One command for the app-menu worker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppMenuCommand {
    /// Read the bounded Windows jump list for one app's launcher.
    QueryJumpList {
        /// The app whose list is requested.
        app: AppId,
        /// The catalog launcher, when the app is installed.
        launcher: Option<CatalogLauncher>,
    },
    /// Execute one menu action for one app target and window.
    Perform {
        /// The app the action targets.
        app: AppId,
        /// The launch target resolved from the catalog or roster.
        launcher: Option<CatalogLauncher>,
        /// The app's window handle from the roster, or `0` when none is open.
        hwnd: i64,
        /// The action to execute.
        action: AppMenuAction,
    },
    /// Stop the worker.
    Shutdown,
}

/// One message from the app-menu worker back to the shell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppMenuEvent {
    /// Bounded jump-list data for one app.
    JumpList {
        /// The app the list belongs to.
        app: AppId,
        /// Normalized, bounded list; unavailable carries the reason.
        list: AppJumpList,
    },
    /// One performed action finished; `Err` carries a user-facing reason.
    Finished {
        /// The app the action targeted.
        app: AppId,
        /// The action kind for failure copy.
        action: AppMenuActionKind,
        /// Success or a user-facing failure reason.
        result: Result<(), String>,
    },
}

/// Starts the `openotch-app-menu` worker and returns its channels.
#[derive(Clone, Copy, Debug, Default)]
pub struct AppMenuService;

impl AppMenuService {
    /// Spawn the app-menu worker thread.
    ///
    /// The worker owns COM, Shell file calls and process queries; it performs no
    /// work until a command arrives and stops when the command sender drops.
    ///
    /// # Errors
    ///
    /// Returns [`TaskbarError::Thread`] when the worker thread cannot be created.
    pub fn start() -> Result<(SyncSender<AppMenuCommand>, Receiver<AppMenuEvent>), TaskbarError> {
        let (commands_tx, commands_rx) = mpsc::sync_channel(COMMAND_QUEUE);
        let (events_tx, events_rx) = mpsc::sync_channel(EVENT_QUEUE);
        std::thread::Builder::new()
            .name(String::from("openotch-app-menu"))
            .spawn(move || run_worker(commands_rx, events_tx, RealBackend))
            .map_err(|error| {
                TaskbarError::Thread(format!(
                    "the app-menu worker thread could not start: {error}"
                ))
            })?;
        Ok((commands_tx, events_rx))
    }
}

/// The test seam: production uses Win32 and Shell calls, tests record actions.
trait AppMenuBackend: Send {
    fn jump_list(
        &mut self,
        launcher: Option<&CatalogLauncher>,
    ) -> Result<Vec<AppJumpSection>, String>;
    fn launch(&mut self, target: &AppJumpTarget) -> Result<(), String>;
    fn run_as_admin(&mut self, program: &Path) -> Result<(), String>;
    fn reveal(&mut self, path: &Path) -> Result<(), String>;
    fn resolve_shortcut_target(&mut self, shortcut: &Path) -> Option<PathBuf>;
    fn path_exists(&mut self, path: &Path) -> bool;
    fn properties(&mut self, path: &Path) -> Result<(), String>;
    fn fit_to_screen(&mut self, hwnd: i64) -> Result<(), String>;
    fn close_window(&mut self, hwnd: i64) -> Result<(), String>;
    fn end_task(&mut self, hwnd: i64) -> Result<(), String>;
}

/// The production backend: COM, ShellExecute and guarded Win32 window calls.
struct RealBackend;

impl AppMenuBackend for RealBackend {
    fn jump_list(
        &mut self,
        launcher: Option<&CatalogLauncher>,
    ) -> Result<Vec<AppJumpSection>, String> {
        let Some(CatalogLauncher::Aumid(aumid)) = launcher else {
            // Desktop apps carry no package identity we can query safely, and
            // the global recent list is not attributable to one app: return an
            // empty list rather than inventing app-specific rows.
            return Ok(Vec::new());
        };
        query_document_lists(aumid)
    }

    fn launch(&mut self, target: &AppJumpTarget) -> Result<(), String> {
        match target {
            AppJumpTarget::Path(path) => {
                let _com = ComGuard::new();
                open_path(path)
            }
            AppJumpTarget::Url(url) => {
                let _com = ComGuard::new();
                open_path(Path::new(url))
            }
            AppJumpTarget::Aumid(aumid) => launch_launcher(&CatalogLauncher::Aumid(aumid.clone())),
        }
    }

    fn run_as_admin(&mut self, program: &Path) -> Result<(), String> {
        run_as_admin(program)
    }

    fn reveal(&mut self, path: &Path) -> Result<(), String> {
        reveal_path(path)
    }

    fn resolve_shortcut_target(&mut self, shortcut: &Path) -> Option<PathBuf> {
        let _com = ComGuard::new();
        let resolved = resolve_shortcut(shortcut).ok()?;
        let target = resolved.target.trim().trim_matches('"');
        (!target.is_empty()).then(|| PathBuf::from(target))
    }

    fn path_exists(&mut self, path: &Path) -> bool {
        path.exists()
    }

    fn properties(&mut self, path: &Path) -> Result<(), String> {
        let wide_path = wide(&path.to_string_lossy());
        // SAFETY: `wide_path` is NUL-terminated and outlives the call; a null
        // owner window is allowed for shell property dialogs.
        let shown = unsafe {
            SHObjectProperties(
                None,
                SHOP_FILEPATH,
                PCWSTR(wide_path.as_ptr()),
                PCWSTR::null(),
            )
        };
        if shown.as_bool() {
            Ok(())
        } else {
            Err(String::from("Windows could not show the properties dialog"))
        }
    }

    fn fit_to_screen(&mut self, hwnd: i64) -> Result<(), String> {
        fit_to_screen(hwnd)
    }

    fn close_window(&mut self, hwnd: i64) -> Result<(), String> {
        super::activate::close_window(hwnd).map_err(|error| error.to_string())
    }

    fn end_task(&mut self, hwnd: i64) -> Result<(), String> {
        end_task(hwnd)
    }
}

/// The worker loop: jump-list reads, actions and shutdown.
fn run_worker<B: AppMenuBackend>(
    commands: Receiver<AppMenuCommand>,
    events: SyncSender<AppMenuEvent>,
    mut backend: B,
) {
    while let Ok(command) = commands.recv() {
        match command {
            AppMenuCommand::QueryJumpList { app, launcher } => {
                let list = match backend.jump_list(launcher.as_ref()) {
                    Ok(sections) => AppJumpList {
                        sections: normalize_jump_sections(sections),
                        unavailable: None,
                    },
                    Err(reason) => AppJumpList {
                        sections: Vec::new(),
                        unavailable: Some(reason),
                    },
                };
                // A full event queue means the shell already has a newer result
                // pending; dropping a stale jump list never changes OS state.
                let _ = events.try_send(AppMenuEvent::JumpList { app, list });
            }
            AppMenuCommand::Perform {
                app,
                launcher,
                hwnd,
                action,
            } => {
                let kind = action.kind();
                let result = execute_action(&mut backend, launcher.as_ref(), hwnd, &action);
                // A full event queue drops a stale completion notice; the
                // action itself already ran or failed with its own OS result.
                let _ = events.try_send(AppMenuEvent::Finished {
                    app,
                    action: kind,
                    result,
                });
            }
            AppMenuCommand::Shutdown => break,
        }
    }
}

/// Execute one planned action against the backend after the input guards.
fn execute_action<B: AppMenuBackend>(
    backend: &mut B,
    launcher: Option<&CatalogLauncher>,
    hwnd: i64,
    action: &AppMenuAction,
) -> Result<(), String> {
    match action {
        AppMenuAction::RunAsAdmin => {
            let program = desktop_path(
                launcher,
                "Run as administrator is only available for desktop apps",
                "This app's file location is unknown",
            )?;
            if !is_executable_like(&program) {
                return Err(String::from(
                    "Run as administrator is only available for executable-like targets",
                ));
            }
            require_existing(backend, &program)?;
            backend.run_as_admin(&program)
        }
        AppMenuAction::OpenFileLocation => match launcher {
            Some(CatalogLauncher::Exe(path)) => {
                let path = validate_path(path)?;
                require_existing(backend, &path)?;
                backend.reveal(&path)
            }
            Some(CatalogLauncher::Shortcut(path)) => {
                let shortcut = validate_path(path)?;
                require_existing(backend, &shortcut)?;
                let Some(resolved) = backend.resolve_shortcut_target(&shortcut) else {
                    return Err(String::from(
                        "The app's file location could not be resolved",
                    ));
                };
                let target = validate_path(&resolved)?;
                require_existing(backend, &target)?;
                backend.reveal(&target)
            }
            Some(CatalogLauncher::Aumid(_)) => {
                Err(String::from("This app has no file location available"))
            }
            None => Err(String::from("This app's file location is unknown")),
        },
        AppMenuAction::Properties => {
            let path = desktop_path(
                launcher,
                "Properties are only available for desktop apps",
                "This app's file location is unknown",
            )?;
            require_existing(backend, &path)?;
            backend.properties(&path)
        }
        AppMenuAction::FitToScreen => {
            if hwnd == 0 {
                return Err(String::from("This app has no open window"));
            }
            backend.fit_to_screen(hwnd)
        }
        AppMenuAction::CloseWindow => {
            if hwnd == 0 {
                return Err(String::from("This app has no window to close"));
            }
            backend.close_window(hwnd)
        }
        AppMenuAction::EndTask => {
            if hwnd == 0 {
                return Err(String::from("This app has no running window to end"));
            }
            backend.end_task(hwnd)
        }
        AppMenuAction::Launch(target) => {
            let target = validate_jump_target(target)?;
            backend.launch(&target)
        }
    }
}

/// Resolve the desktop file behind a launcher, naming packaged and missing apps.
fn desktop_path(
    launcher: Option<&CatalogLauncher>,
    aumid_reason: &'static str,
    missing_reason: &'static str,
) -> Result<PathBuf, String> {
    match launcher {
        Some(CatalogLauncher::Exe(path) | CatalogLauncher::Shortcut(path)) => validate_path(path),
        Some(CatalogLauncher::Aumid(_)) => Err(String::from(aumid_reason)),
        None => Err(String::from(missing_reason)),
    }
}

/// Require a validated path to exist on disk through the backend.
fn require_existing<B: AppMenuBackend>(backend: &mut B, path: &Path) -> Result<(), String> {
    if backend.path_exists(path) {
        Ok(())
    } else {
        Err(String::from("The target path does not exist"))
    }
}

/// Whether the extension is one of the executable-like elevation targets.
#[must_use]
fn is_executable_like(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .is_some_and(|ext| matches!(ext.as_str(), "exe" | "msi" | "lnk" | "bat" | "cmd" | "com"))
}

/// Validate and normalize an absolute Windows path, rejecting traversal.
pub(super) fn validate_path(raw: &Path) -> Result<PathBuf, String> {
    let raw = raw.to_string_lossy();
    if raw.chars().count() > MAX_TARGET_PATH_CHARS {
        return Err(format!(
            "The path is longer than {MAX_TARGET_PATH_CHARS} characters"
        ));
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(String::from("The path is empty"));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(String::from("The path contains control characters"));
    }
    let unified: String = trimmed
        .chars()
        .map(|ch| if ch == '/' { '\\' } else { ch })
        .collect();
    let bytes = unified.as_bytes();
    if bytes.len() >= 4
        && bytes[0] == b'\\'
        && bytes[1] == b'\\'
        && matches!(bytes[2], b'?' | b'.')
        && bytes[3] == b'\\'
    {
        return Err(String::from("The path uses a device namespace"));
    }
    if bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'\\' {
        let drive = char::from(bytes[0]).to_ascii_uppercase();
        let mut normalized = format!("{drive}:");
        append_components(&mut normalized, unified.get(3..).unwrap_or_default())?;
        if normalized.len() == 2 {
            normalized.push('\\');
        }
        return Ok(PathBuf::from(normalized));
    }
    if bytes.len() >= 2 && bytes[0] == b'\\' && bytes[1] == b'\\' {
        let mut parts = unified.get(2..).unwrap_or_default().split('\\');
        let Some(server) = parts.next().filter(|part| !part.is_empty()) else {
            return Err(String::from("The path is not an absolute path"));
        };
        let Some(share) = parts.next().filter(|part| !part.is_empty()) else {
            return Err(String::from("The path is not an absolute path"));
        };
        validate_component(server)?;
        validate_component(share)?;
        let mut normalized = format!("\\\\{server}\\{share}");
        for part in parts {
            if part.is_empty() {
                continue;
            }
            validate_component(part)?;
            normalized.push('\\');
            normalized.push_str(part);
        }
        return Ok(PathBuf::from(normalized));
    }
    Err(String::from("The path is not an absolute path"))
}

/// Append validated components to a drive-rooted path.
fn append_components(normalized: &mut String, tail: &str) -> Result<(), String> {
    for part in tail.split('\\') {
        if part.is_empty() {
            continue;
        }
        validate_component(part)?;
        normalized.push('\\');
        normalized.push_str(part);
    }
    Ok(())
}

/// Reject traversal and characters Explorer paths cannot carry.
fn validate_component(part: &str) -> Result<(), String> {
    if part == ".." {
        return Err(String::from("The path contains a parent-directory segment"));
    }
    if part == "." {
        return Err(String::from(
            "The path contains a current-directory segment",
        ));
    }
    if part
        .chars()
        .any(|ch| ch.is_control() || matches!(ch, '"' | '<' | '>' | '|' | '?' | '*'))
    {
        return Err(String::from("The path contains unsupported characters"));
    }
    Ok(())
}

/// Guard a window class against Windows shell chrome.
///
/// # Errors
///
/// Returns a user-facing reason when the class belongs to the shell.
pub fn guard_shell_class(class: &str) -> Result<(), String> {
    if SHELL_CLASSES
        .iter()
        .any(|blocked| class.eq_ignore_ascii_case(blocked))
    {
        return Err(String::from(
            "Windows shell windows cannot be managed from this menu",
        ));
    }
    Ok(())
}

/// Guard a process against the app's own pid and protected system images.
///
/// # Errors
///
/// Returns a user-facing reason when the process must not be terminated.
pub fn guard_process(pid: u32, own_pid: u32, image_path: &str) -> Result<(), String> {
    if pid == 0 {
        return Err(String::from("The app process could not be identified"));
    }
    if pid == own_pid {
        return Err(String::from("Openotch cannot end its own process"));
    }
    let name = Path::new(image_path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(image_path)
        .to_ascii_lowercase();
    if name == "applicationframehost.exe" {
        return Err(String::from(
            "Packaged app windows share a host process and cannot be ended from here",
        ));
    }
    if PROTECTED_IMAGES.contains(&name.as_str()) {
        return Err(format!(
            "{name} is a protected Windows process and cannot be ended here"
        ));
    }
    Ok(())
}

/// Read the window class name for a live snapshot handle.
fn window_class(window: HWND) -> Result<String, String> {
    let mut buffer = [0u16; 128];
    // SAFETY: `window` is checked with `IsWindow` by the caller and `buffer`
    // is writable for its full length.
    let length = unsafe { GetClassNameW(window, buffer.as_mut_ptr(), buffer.len() as i32) };
    if length <= 0 {
        return Err(String::from("The app window class could not be read"));
    }
    Ok(String::from_utf16_lossy(&buffer[..length as usize]))
}

/// Maximize an unmaximized window or restore a maximized one.
fn fit_to_screen(hwnd: i64) -> Result<(), String> {
    if hwnd == 0 {
        return Err(String::from("This app has no open window"));
    }
    let window = hwnd as HWND;
    // SAFETY: `window` is an opaque handle from our own snapshot; every call
    // below is a read or a posted window-state request.
    unsafe {
        if IsWindow(window) == 0 {
            return Err(String::from("The app window has closed"));
        }
        guard_shell_class(&window_class(window)?)?;
        let command = if IsZoomed(window) != 0 {
            SW_RESTORE
        } else {
            SW_MAXIMIZE
        };
        if ShowWindowAsync(window, command) == 0 {
            return Err(String::from("Windows did not change the app window size"));
        }
    }
    Ok(())
}

/// Terminate one app window's process after the conservative guards pass.
fn end_task(hwnd: i64) -> Result<(), String> {
    if hwnd == 0 {
        return Err(String::from("This app has no running window to end"));
    }
    let window = hwnd as HWND;
    // SAFETY: `window` is an opaque handle from our own snapshot; the pid and
    // process handle are used only after the guards and closed before return.
    unsafe {
        if IsWindow(window) == 0 {
            return Err(String::from("The app window has closed"));
        }
        guard_shell_class(&window_class(window)?)?;
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(window, &mut pid);
        if pid == 0 {
            return Err(String::from("The app process could not be identified"));
        }
        if pid == std::process::id() {
            return Err(String::from("Openotch cannot end its own process"));
        }
        let process = OpenProcess(
            PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION,
            0,
            pid,
        );
        if process.is_null() {
            return Err(String::from("Windows refused access to end this app"));
        }
        let outcome = end_opened_process(process, pid);
        CloseHandle(process);
        outcome
    }
}

/// Verify a process image and terminate it, using an already opened handle.
fn end_opened_process(process: HANDLE, pid: u32) -> Result<(), String> {
    let mut buffer = [0u16; 1024];
    let mut length = buffer.len() as u32;
    // SAFETY: `process` is a live handle opened with
    // PROCESS_QUERY_LIMITED_INFORMATION and `buffer` is writable for its length.
    let ok = unsafe { QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut length) };
    if ok == 0 {
        return Err(String::from(
            "The app process could not be verified, so it was not ended",
        ));
    }
    let image = String::from_utf16_lossy(&buffer[..length as usize]);
    guard_process(pid, std::process::id(), &image)?;
    // SAFETY: `process` is a live handle opened with PROCESS_TERMINATE and the
    // guards above accepted the process.
    if unsafe { TerminateProcess(process, 1) } == 0 {
        return Err(String::from("Windows refused to end this app"));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
