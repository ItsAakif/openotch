//! Search action planning and worker: validation, capabilities and execution.
//!
//! The action worker validates every untrusted target before touching the OS,
//! plans one typed action at a time and executes it through a platform backend.
//! Open, Reveal, RunAsAdmin, Uninstall and WebSearch run here; Pin to Start is
//! honestly unavailable and CopyPath stays on the clipboard worker. One thread
//! reads a bounded command queue, rejects invalid or stale action ids and emits
//! one Finished event per Execute, then exits on Shutdown or channel drop.

mod msix;
mod plan;
mod uninstall;

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::thread;

use super::settings::UninstallMode;
use super::types::{ActionTarget, AppId, CatalogLauncher};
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
    /// Removed a resolved current-user MSIX package through Windows.
    Msix,
    /// Opened Windows Apps settings for the user to finish there.
    AppsSettings,
}

/// Progress reported while an action is still running.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionProgress {
    /// Removing a current-user MSIX package; percent is 0-100 when known.
    Uninstall {
        /// Last reported removal percentage, clamped to 0-100.
        percent: Option<u8>,
    },
}

/// One resolved current-user MSIX package ready for removal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MsixTarget {
    /// Live package full name from the package identity.
    pub full_name: String,
    /// Package family name used for current-user lookup and diagnostics.
    pub family_name: String,
    /// Package display name, when Windows reports one.
    pub display_name: String,
}

/// Result of resolving one catalog AUMID against current-user packages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackageLookup {
    /// Exactly one removable current-user package exposes the AUMID.
    Found(MsixTarget),
    /// No current-user package in the family exposes the AUMID.
    NotFound,
    /// More than one package full name matched the AUMID.
    Ambiguous,
    /// A matching package exists but Windows or Openotch must not remove it.
    NotRemovable(String),
    /// The package service could not be queried; callers fall back honestly.
    Unavailable(String),
}

/// Seam for current-user MSIX package resolution and removal.
///
/// Production uses WinRT PackageManager on the action worker; tests inject a
/// fake and never touch real packages or the package store filesystem.
pub trait PackageBackend: Send {
    /// Resolve one validated catalog AUMID for the current user only.
    fn resolve_msix(&mut self, app_id: &AppId, aumid: &str) -> PackageLookup;
    /// Remove one resolved full name with optional coalesced progress.
    ///
    /// # Errors
    ///
    /// Returns a plain detail when Windows refuses or fails the removal.
    fn remove_msix(
        &mut self,
        full_name: &str,
        progress: &mut dyn FnMut(Option<u8>),
    ) -> Result<(), String>;
}

/// One bounded package record fed into the pure MSIX resolution checks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct MsixPackage {
    /// Live full name.
    pub(super) full_name: String,
    /// Family name.
    pub(super) family_name: String,
    /// Display name.
    pub(super) display_name: String,
    /// AUMIDs exposed through the package's app list entries.
    pub(super) aumids: Vec<String>,
    /// Framework package guard.
    pub(super) framework: bool,
    /// Resource package guard.
    pub(super) resource: bool,
    /// Bundle package guard.
    pub(super) bundle: bool,
    /// Stub package guard.
    pub(super) stub: bool,
    /// Openotch's own package guard.
    pub(super) own: bool,
    /// System signature guard.
    pub(super) system: bool,
    /// Protected or unhealthy package guard.
    pub(super) protected: bool,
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
    /// Coalesced progress for a still-running request, echoing id and action.
    Progress {
        /// Request id from the Execute command.
        id: ActionId,
        /// Action from the Execute command.
        action: SearchAction,
        /// Bounded progress detail.
        progress: ActionProgress,
    },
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
    /// Remove one resolved current-user MSIX package through Windows.
    Msix {
        /// Live package full name from the package identity.
        package_full_name: String,
        /// Package family name used for resolution and diagnostics.
        package_family_name: String,
        /// Package display name reported by Windows.
        display_name: String,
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
            Self::Msix { .. } => UninstallVia::Msix,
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
    /// Resolve one catalog AUMID for the current user.
    ///
    /// Defaults to unavailable so existing fakes compile and fall back to Apps
    /// settings honestly.
    fn resolve_msix(&self, _app_id: &AppId, _aumid: &str) -> PackageLookup {
        PackageLookup::Unavailable(String::from("Store app removal is unavailable in this run"))
    }
    /// Remove one resolved current-user package full name.
    ///
    /// Defaults to a plain refusal so existing fakes never touch packages.
    fn remove_msix(
        &self,
        _full_name: &str,
        _progress: &mut dyn FnMut(Option<u8>),
    ) -> Result<(), String> {
        Err(String::from("Store app removal is unavailable in this run"))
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

    fn resolve_msix(&self, _app_id: &AppId, aumid: &str) -> PackageLookup {
        msix::resolve_msix(aumid)
    }

    fn remove_msix(
        &self,
        full_name: &str,
        progress: &mut dyn FnMut(Option<u8>),
    ) -> Result<(), String> {
        msix::remove_msix(full_name, progress)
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
                UninstallPlan::Msix { .. } => Err(String::from(
                    "Store app removal runs through the package backend",
                )),
                UninstallPlan::OpenSettings { uri } => open_path(Path::new(uri)),
            },
        }
    }
}

impl PackageBackend for SystemActionBackend {
    fn resolve_msix(&mut self, _app_id: &AppId, aumid: &str) -> PackageLookup {
        msix::resolve_msix(aumid)
    }

    fn remove_msix(
        &mut self,
        full_name: &str,
        progress: &mut dyn FnMut(Option<u8>),
    ) -> Result<(), String> {
        msix::remove_msix(full_name, progress)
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
                let event = process_request(
                    &mut last_id,
                    backend.as_mut(),
                    uninstall_mode,
                    request,
                    &mut |progress| {
                        // A dropped receiver ends the worker on the final send;
                        // losing a progress event never blocks the removal.
                        let _ = events.send(progress);
                    },
                );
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
    emit: &mut dyn FnMut(SearchActionEvent),
) -> SearchActionEvent {
    let result = if request.id.0 == 0 {
        ActionResult::Unavailable(String::from("The action request id is invalid"))
    } else if last_id.is_some_and(|last| request.id <= last) {
        ActionResult::Unavailable(String::from("The action request is stale"))
    } else {
        *last_id = Some(request.id);
        match plan_action_with_mode(&request.target, request.action, &*backend, uninstall_mode) {
            Ok(plan) => match &plan {
                PlannedAction::Uninstall(UninstallPlan::Msix {
                    package_full_name, ..
                }) => {
                    let mut coalescer = ProgressCoalescer::default();
                    let mut on_progress = |percent: Option<u8>| {
                        if let Some(bounded) = coalescer.accept(percent) {
                            emit(SearchActionEvent::Progress {
                                id: request.id,
                                action: request.action,
                                progress: ActionProgress::Uninstall { percent: bounded },
                            });
                        }
                    };
                    match backend.remove_msix(package_full_name, &mut on_progress) {
                        Ok(()) => ActionResult::DoneUninstall(UninstallVia::Msix),
                        Err(detail) => ActionResult::Failed(bound_reason(detail)),
                    }
                }
                _ => match backend.execute(&plan) {
                    Ok(()) => match &plan {
                        PlannedAction::Uninstall(uninstall) => {
                            ActionResult::DoneUninstall(uninstall.via())
                        }
                        _ => ActionResult::Done,
                    },
                    Err(detail) => ActionResult::Failed(bound_reason(detail)),
                },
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

/// Bounded, monotonic, duplicate-free uninstall progress for one request.
#[derive(Default)]
struct ProgressCoalescer {
    max_percent: Option<u8>,
    emitted_unknown: bool,
}

impl ProgressCoalescer {
    /// Return the bounded value to emit, or None when it is stale or repeated.
    fn accept(&mut self, percent: Option<u8>) -> Option<Option<u8>> {
        match percent.map(|value| value.min(100)) {
            Some(value) => {
                if self.max_percent.is_some_and(|maximum| value <= maximum) {
                    return None;
                }
                self.max_percent = Some(value);
                Some(Some(value))
            }
            None => {
                if self.max_percent.is_some() || self.emitted_unknown {
                    return None;
                }
                self.emitted_unknown = true;
                Some(None)
            }
        }
    }
}

/// Resolve one catalog AUMID against bounded current-user package records.
pub(super) fn resolve_msix_records(records: &[MsixPackage], raw_aumid: &str) -> PackageLookup {
    let Some((family, _)) = plan::split_aumid(raw_aumid) else {
        return PackageLookup::NotFound;
    };
    let wanted = raw_aumid.trim();
    let mut skipped_reason: Option<String> = None;
    let mut matches: Vec<&MsixPackage> = Vec::new();
    for record in records {
        if !record.family_name.trim().eq_ignore_ascii_case(family) {
            continue;
        }
        let has_aumid = record
            .aumids
            .iter()
            .any(|candidate| candidate.trim().eq_ignore_ascii_case(wanted));
        let skip = if record.own {
            Some("Openotch cannot remove its own package")
        } else if record.system {
            Some("Windows does not allow removing this system package")
        } else if record.protected {
            Some("Windows protects this package from removal")
        } else if record.framework {
            Some("Framework packages cannot be removed as an app")
        } else if record.resource {
            Some("Resource packages cannot be removed as an app")
        } else if record.bundle {
            Some("Bundle packages are managed by Windows")
        } else if record.stub {
            Some("Stub packages are managed by Windows")
        } else {
            None
        };
        if let Some(reason) = skip {
            if has_aumid && skipped_reason.is_none() {
                skipped_reason = Some(String::from(reason));
            }
            continue;
        }
        if has_aumid
            && !matches
                .iter()
                .any(|existing| existing.full_name.eq_ignore_ascii_case(&record.full_name))
        {
            matches.push(record);
        }
    }
    match matches.as_slice() {
        [] => match skipped_reason {
            Some(reason) => PackageLookup::NotRemovable(reason),
            None => PackageLookup::NotFound,
        },
        [record] => PackageLookup::Found(MsixTarget {
            full_name: record.full_name.clone(),
            family_name: record.family_name.clone(),
            display_name: record.display_name.clone(),
        }),
        _ => PackageLookup::Ambiguous,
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
