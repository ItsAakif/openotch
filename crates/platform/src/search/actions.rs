//! Search action planning and worker: validation, capabilities and execution.
//!
//! The action worker validates every untrusted target before touching the OS,
//! plans one typed action at a time and executes it through a platform backend.
//! Open, Reveal, RunAsAdmin, Uninstall and WebSearch run here; Pin to Start is
//! honestly unavailable and CopyPath stays on the clipboard worker. One thread
//! reads a bounded command queue, rejects invalid or stale action ids and emits
//! one Finished event per Execute, then exits on Shutdown or channel drop.

mod plan;
mod uninstall;

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::thread;

use super::settings::UninstallMode;
use super::types::{ActionTarget, CatalogLauncher};
use crate::taskbar::catalog::launch_launcher;
use crate::taskbar::icons::ComGuard;
use crate::taskbar::shortcut::{
    is_url, open_path, open_with_arguments, resolve_shortcut, reveal_path, run_as_admin,
};
use plan::bound_reason;

pub use plan::{GOOGLE_SEARCH_TEMPLATE, action_capability, plan_action, plan_action_with_mode};

/// Most Execute commands queued behind the one being processed.
pub const MAX_PENDING_ACTION_COMMANDS: usize = 16;

/// Monotonic id assigned by a surface to one action request.
///
/// Zero is invalid and ids must increase strictly per worker; a lower or
/// repeated id is stale and rejected without touching the backend.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ActionId(pub u64);

impl fmt::Display for ActionId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

/// A typed action the search action worker can plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SearchAction {
    /// Open the target.
    Open,
    /// Launch an executable-like target with the `runas` verb.
    RunAsAdmin,
    /// Show a path selected in Explorer.
    Reveal,
    /// Run the conservatively matched registered uninstaller.
    Uninstall,
    /// Clipboard path handled by the shell clipboard worker, not this service.
    CopyPath,
    /// Pin to Windows Start; always unavailable in this round.
    PinToStart,
    /// Build and open the fixed web search URL.
    WebSearch,
}

/// One validated-at-the-worker action request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchActionRequest {
    /// Request id echoed in the result event.
    pub id: ActionId,
    /// Untrusted target captured from a search hit.
    pub target: ActionTarget,
    /// Action to plan and run.
    pub action: SearchAction,
}

/// Outcome of one action request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionResult {
    /// The action ran through the backend.
    Done,
    /// A confirmed uninstall was handed to the uninstaller or Apps settings.
    DoneUninstall(UninstallVia),
    /// The action cannot run; the string is the human-readable reason.
    Unavailable(String),
    /// The backend refused or failed the execution; the string is the detail.
    Failed(String),
}

/// Which route a confirmed uninstall took.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UninstallVia {
    /// Opened the app's registered classic Win32 uninstaller.
    Direct,
    /// Started Windows Installer removal for an installed product.
    Msi,
    /// Opened Windows Apps settings for the user to finish there.
    AppsSettings,
}

/// Commands accepted by the action worker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SearchActionCommand {
    /// Plan and execute one request.
    Execute(SearchActionRequest),
    /// Apply the persisted uninstall mode to later requests.
    SetUninstallMode(UninstallMode),
    /// Stop the worker cleanly.
    Shutdown,
}

/// Events emitted by the action worker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SearchActionEvent {
    /// One request completed with its echoed id and action.
    Finished {
        /// Request id from the Execute command.
        id: ActionId,
        /// Action from the Execute command.
        action: SearchAction,
        /// Done, unavailable or failed result.
        result: ActionResult,
    },
}

/// A validated, executable plan produced by the untrusted-input boundary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlannedAction {
    /// Launch a catalog app through AUMID activation or ShellExecute open.
    LaunchApp {
        /// Validated launcher.
        launcher: CatalogLauncher,
    },
    /// Open one existing filesystem path with ShellExecute `open`.
    OpenPath {
        /// Validated absolute path.
        path: PathBuf,
    },
    /// Open one validated http/https URL with ShellExecute `open`.
    OpenUrl {
        /// Validated URL.
        url: String,
    },
    /// Show one existing path selected in Explorer.
    Reveal {
        /// Validated absolute path.
        path: PathBuf,
    },
    /// Launch one executable-like path with the ShellExecute `runas` verb.
    RunAsAdmin {
        /// Validated executable-like target.
        program: PathBuf,
    },
    /// Run one confirmed uninstall plan.
    Uninstall(UninstallPlan),
}

/// A validated uninstall plan for one confirmed app action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UninstallPlan {
    /// Run a registered classic Win32 uninstaller with verbatim arguments.
    Direct {
        /// Validated absolute uninstaller executable.
        program: PathBuf,
        /// Verbatim bounded arguments from `UninstallString`.
        arguments: String,
        /// Registry key the match came from, for diagnostics.
        registry_key: String,
    },
    /// Run Windows Installer removal for one installed product code.
    Msi {
        /// Validated braced product GUID.
        product_code: String,
        /// Registry key the match came from, for diagnostics.
        registry_key: String,
    },
    /// Open Windows Apps settings so the user can finish there.
    OpenSettings {
        /// Fixed Settings URI.
        uri: String,
    },
}

impl UninstallPlan {
    /// The user-visible route this plan takes.
    #[must_use]
    pub const fn via(&self) -> UninstallVia {
        match self {
            Self::Direct { .. } => UninstallVia::Direct,
            Self::Msi { .. } => UninstallVia::Msi,
            Self::OpenSettings { .. } => UninstallVia::AppsSettings,
        }
    }
}

/// Whether an action is currently possible and its reason when it is not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionCapability {
    /// Whether the action can run now.
    pub enabled: bool,
    /// Honest reason when disabled.
    pub reason: Option<String>,
}

/// One read-only uninstall registry entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UninstallEntry {
    /// Registry key path with hive label, for diagnostics.
    pub registry_key: String,
    /// `DisplayName` value, empty when absent.
    pub display_name: String,
    /// `InstallLocation` value, when present.
    pub install_location: Option<String>,
    /// `UninstallString` value, when present; never the quiet variant.
    pub uninstall_string: Option<String>,
    /// `DisplayIcon` value, when present.
    pub display_icon: Option<String>,
    /// `SystemComponent` value is non-zero.
    pub system_component: bool,
    /// `ParentKeyName` value, when present and non-empty.
    pub parent_key_name: Option<String>,
    /// `NoRemove` value is non-zero.
    pub no_remove: bool,
    /// `ReleaseType` value, when present.
    pub release_type: Option<String>,
    /// `ParentDisplayName` value, when present and non-empty.
    pub parent_display_name: Option<String>,
    /// `WindowsInstaller` value is non-zero.
    pub windows_installer: bool,
    /// `ProductCode` value, when present.
    pub product_code: Option<String>,
}

/// Seam for filesystem checks, shortcut resolution, registry reads and launch.
///
/// Production uses OS helpers; tests use a fake and never launch a process,
/// open a browser or Explorer, or read the real uninstall registry.
pub trait ActionBackend: Send {
    /// Whether a validated path currently exists.
    fn path_exists(&self, path: &Path) -> bool;
    /// Resolve one `.lnk` shortcut to its target path, when possible.
    fn resolve_shortcut_target(&self, path: &Path) -> Option<PathBuf>;
    /// Read uninstall registry entries; tests supply fixtures instead.
    fn uninstall_entries(&self) -> Vec<UninstallEntry>;
    /// Whether a braced MSI product code is installed at the default state.
    ///
    /// Defaults to `false` so a backend without MSI support falls back to
    /// Apps settings honestly.
    fn msi_product_installed(&self, _product_code: &str) -> bool {
        false
    }
    /// Execute one already validated plan.
    ///
    /// # Errors
    ///
    /// Returns a plain failure detail when Windows refuses the operation.
    fn execute(&mut self, plan: &PlannedAction) -> Result<(), String>;
}

/// Production backend using COM, ShellExecute and read-only registry reads.
///
/// Every method runs on the action worker thread; none may be called from the
/// UI thread.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemActionBackend;

impl ActionBackend for SystemActionBackend {
    fn path_exists(&self, path: &Path) -> bool {
        std::fs::metadata(path).is_ok()
    }

    fn resolve_shortcut_target(&self, path: &Path) -> Option<PathBuf> {
        let _com = ComGuard::new();
        let resolved = resolve_shortcut(path).ok()?;
        let target = resolved.target.trim().trim_matches('"');
        if target.is_empty() || is_url(target) {
            return None;
        }
        Some(PathBuf::from(target))
    }

    fn uninstall_entries(&self) -> Vec<UninstallEntry> {
        uninstall::read_uninstall_entries()
    }

    fn msi_product_installed(&self, product_code: &str) -> bool {
        uninstall::msi_product_installed(product_code)
    }

    fn execute(&mut self, plan: &PlannedAction) -> Result<(), String> {
        let _com = ComGuard::new();
        match plan {
            PlannedAction::LaunchApp { launcher } => launch_launcher(launcher),
            PlannedAction::OpenPath { path } => open_path(path),
            PlannedAction::OpenUrl { url } => open_path(Path::new(url)),
            PlannedAction::Reveal { path } => reveal_path(path),
            PlannedAction::RunAsAdmin { program } => run_as_admin(program),
            PlannedAction::Uninstall(plan) => match plan {
                UninstallPlan::Direct {
                    program, arguments, ..
                } => open_with_arguments(program, arguments),
                UninstallPlan::Msi { product_code, .. } => {
                    let program = uninstall::msi_installer_program()?;
                    open_with_arguments(&program, &plan::msi_uninstall_arguments(product_code))
                }
                UninstallPlan::OpenSettings { uri } => open_path(Path::new(uri)),
            },
        }
    }
}

/// Why the action worker could not start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchActionError {
    /// The worker thread could not be spawned.
    Spawn,
}

impl fmt::Display for SearchActionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn => formatter.write_str("search action worker thread could not start"),
        }
    }
}

impl std::error::Error for SearchActionError {}

/// Starts the search action worker.
#[derive(Clone, Copy, Debug, Default)]
pub struct SearchActionService;

impl SearchActionService {
    /// Start the live action worker with the system backend.
    ///
    /// The worker does nothing until an Execute arrives; dropping the command
    /// sender or sending Shutdown stops it.
    ///
    /// # Errors
    ///
    /// Returns [`SearchActionError::Spawn`] when the thread cannot be created.
    pub fn start()
    -> Result<(SyncSender<SearchActionCommand>, Receiver<SearchActionEvent>), SearchActionError>
    {
        Self::start_with(Box::new(SystemActionBackend))
    }

    /// Start the worker with an injected backend, used by tests and embedding.
    ///
    /// # Errors
    ///
    /// Returns [`SearchActionError::Spawn`] when the thread cannot be created.
    pub fn start_with(
        backend: Box<dyn ActionBackend>,
    ) -> Result<(SyncSender<SearchActionCommand>, Receiver<SearchActionEvent>), SearchActionError>
    {
        let (command_tx, command_rx) = mpsc::sync_channel(MAX_PENDING_ACTION_COMMANDS);
        let (event_tx, event_rx) = mpsc::channel();
        let spawned = thread::Builder::new()
            .name(String::from("openotch-search-action"))
            .spawn(move || run_worker(command_rx, event_tx, backend));
        if spawned.is_err() {
            return Err(SearchActionError::Spawn);
        }
        // The join handle is dropped on purpose: Shutdown or dropping the
        // command sender stops the worker and drops its event sender.
        Ok((command_tx, event_rx))
    }
}

/// Worker loop: execute requests until Shutdown, channel drop or event drop.
fn run_worker(
    commands: Receiver<SearchActionCommand>,
    events: Sender<SearchActionEvent>,
    mut backend: Box<dyn ActionBackend>,
) {
    let mut last_id: Option<ActionId> = None;
    let mut uninstall_mode = UninstallMode::Direct;
    while let Ok(command) = commands.recv() {
        match command {
            SearchActionCommand::Execute(request) => {
                let event =
                    process_request(&mut last_id, backend.as_mut(), uninstall_mode, request);
                if events.send(event).is_err() {
                    break;
                }
            }
            SearchActionCommand::SetUninstallMode(mode) => uninstall_mode = mode,
            SearchActionCommand::Shutdown => break,
        }
    }
}

/// Validate one request id, plan it and run it through the backend.
fn process_request(
    last_id: &mut Option<ActionId>,
    backend: &mut dyn ActionBackend,
    uninstall_mode: UninstallMode,
    request: SearchActionRequest,
) -> SearchActionEvent {
    let result = if request.id.0 == 0 {
        ActionResult::Unavailable(String::from("The action request id is invalid"))
    } else if last_id.is_some_and(|last| request.id <= last) {
        ActionResult::Unavailable(String::from("The action request is stale"))
    } else {
        *last_id = Some(request.id);
        match plan_action_with_mode(&request.target, request.action, &*backend, uninstall_mode) {
            Ok(plan) => match backend.execute(&plan) {
                Ok(()) => match &plan {
                    PlannedAction::Uninstall(uninstall) => {
                        ActionResult::DoneUninstall(uninstall.via())
                    }
                    _ => ActionResult::Done,
                },
                Err(detail) => ActionResult::Failed(bound_reason(detail)),
            },
            Err(result) => result,
        }
    };
    SearchActionEvent::Finished {
        id: request.id,
        action: request.action,
        result,
    }
}

#[cfg(test)]
#[path = "actions/test_support.rs"]
mod test_support;

#[cfg(test)]
#[path = "actions_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "actions_worker_tests.rs"]
mod worker_tests;
