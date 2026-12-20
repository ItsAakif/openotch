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

use std::collections::VecDeque;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::sync::{Arc, Condvar, Mutex};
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
/// Shell-to-dispatcher channel capacity: a full burst of the documented bound.
const COMMAND_CHANNEL_CAPACITY: usize = MAX_PENDING_ACTION_COMMANDS;
/// Slow actions waiting while one executes; together with the command channel
/// the total pending actions stay bounded at 28 behind the one in flight.
const SLOW_QUEUE_CAPACITY: usize = 12;
/// Fast app-open commands queued for the dedicated open worker.
const FAST_QUEUE_CAPACITY: usize = 8;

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

/// Shared lock-free uninstall mode read by the action worker per request.
///
/// The search host stores the current setting here instead of relying on a
/// one-shot command that a full bounded queue could drop, so a settings change
/// always reaches the next Execute.
#[derive(Clone, Debug)]
pub struct UninstallModeCell(Arc<AtomicU8>);

impl UninstallModeCell {
    /// Create a cell holding `mode`.
    #[must_use]
    pub fn new(mode: UninstallMode) -> Self {
        Self(Arc::new(AtomicU8::new(Self::encode(mode))))
    }

    /// Load the current uninstall mode with acquire ordering.
    #[must_use]
    pub fn load(&self) -> UninstallMode {
        if self.0.load(Ordering::Acquire) == 1 {
            UninstallMode::WindowsSettings
        } else {
            UninstallMode::Direct
        }
    }

    /// Store the current uninstall mode with release ordering.
    pub fn store(&self, mode: UninstallMode) {
        self.0.store(Self::encode(mode), Ordering::Release);
    }

    const fn encode(mode: UninstallMode) -> u8 {
        match mode {
            UninstallMode::Direct => 0,
            UninstallMode::WindowsSettings => 1,
        }
    }
}

impl Default for UninstallModeCell {
    fn default() -> Self {
        Self::new(UninstallMode::Direct)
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
/// open a browser or Explorer, or read the real uninstall registry. The backend
/// is shared by the slow action worker and the dedicated fast app-open worker,
/// so every method takes `&self` and implementations are `Send + Sync`.
pub trait ActionBackend: Send + Sync {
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
    fn execute(&self, plan: &PlannedAction) -> Result<(), String>;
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

    fn execute(&self, plan: &PlannedAction) -> Result<(), String> {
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
        let (command_tx, event_rx, _mode) =
            Self::start_with_mode(Box::new(SystemActionBackend), UninstallMode::Direct)?;
        Ok((command_tx, event_rx))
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
        let (command_tx, event_rx, _mode) = Self::start_with_mode(backend, UninstallMode::Direct)?;
        Ok((command_tx, event_rx))
    }

    /// Start the worker with an injected backend and shared uninstall mode.
    ///
    /// The returned [`UninstallModeCell`] is read by the worker on every
    /// Execute, so the host can update the mode atomically even while the
    /// bounded command channel is full. App-open actions run on a dedicated
    /// fast worker; every other action keeps the bounded serialized queue.
    ///
    /// # Errors
    ///
    /// Returns [`SearchActionError::Spawn`] when a worker thread cannot start.
    pub fn start_with_mode(
        backend: Box<dyn ActionBackend>,
        mode: UninstallMode,
    ) -> Result<
        (
            SyncSender<SearchActionCommand>,
            Receiver<SearchActionEvent>,
            UninstallModeCell,
        ),
        SearchActionError,
    > {
        let (command_tx, command_rx) = mpsc::sync_channel(COMMAND_CHANNEL_CAPACITY);
        let (event_tx, event_rx) = mpsc::channel();
        let backend: Arc<dyn ActionBackend> = Arc::from(backend);
        let mode = UninstallModeCell::new(mode);
        let (fast_tx, fast_rx) = mpsc::sync_channel::<SearchActionRequest>(FAST_QUEUE_CAPACITY);
        let fast_backend = Arc::clone(&backend);
        let fast_events = event_tx.clone();
        let fast_spawned = thread::Builder::new()
            .name(String::from("openotch-search-open"))
            .spawn(move || run_fast_worker(fast_rx, fast_events, fast_backend));
        if fast_spawned.is_err() {
            return Err(SearchActionError::Spawn);
        }
        let slow = Arc::new(SlowQueue::new());
        let slow_queue = Arc::clone(&slow);
        let slow_backend = Arc::clone(&backend);
        let slow_mode = mode.clone();
        let slow_events = event_tx.clone();
        let slow_spawned = thread::Builder::new()
            .name(String::from("openotch-search-action"))
            .spawn(move || run_slow_worker(slow_queue, slow_events, slow_backend, slow_mode));
        if slow_spawned.is_err() {
            drop(fast_tx);
            return Err(SearchActionError::Spawn);
        }
        let dispatcher_gate = Arc::clone(&slow);
        let host_mode = mode.clone();
        let dispatcher_spawned = thread::Builder::new()
            .name(String::from("openotch-search-dispatch"))
            .spawn(move || {
                run_dispatcher(command_rx, event_tx, &mode, &dispatcher_gate, &fast_tx);
            });
        if dispatcher_spawned.is_err() {
            slow.close();
            return Err(SearchActionError::Spawn);
        }
        // The join handles are dropped on purpose: Shutdown or dropping the
        // command sender stops every worker and drops its event sender.
        Ok((command_tx, event_rx, host_mode))
    }
}

/// Bounded slow-action queue shared by the dispatcher and the slow worker.
struct SlowQueue {
    state: Mutex<SlowQueueState>,
    ready: Condvar,
    space: Condvar,
}

struct SlowQueueState {
    pending: VecDeque<SearchActionRequest>,
    closed: bool,
}

impl SlowQueue {
    fn new() -> Self {
        Self {
            state: Mutex::new(SlowQueueState {
                pending: VecDeque::new(),
                closed: false,
            }),
            ready: Condvar::new(),
            space: Condvar::new(),
        }
    }

    /// Wait until the slow queue has room; false once the queue is closed.
    fn wait_for_space(&self) -> bool {
        let Ok(mut state) = self.state.lock() else {
            return false;
        };
        while state.pending.len() >= SLOW_QUEUE_CAPACITY && !state.closed {
            let Ok(next) = self.space.wait(state) else {
                return false;
            };
            state = next;
        }
        !state.closed
    }

    fn push(&self, request: SearchActionRequest) {
        if let Ok(mut state) = self.state.lock() {
            state.pending.push_back(request);
            self.ready.notify_one();
        }
    }

    /// Pop the next slow request, waiting until one arrives or the queue closes.
    fn pop(&self) -> Option<SearchActionRequest> {
        let mut state = self.state.lock().ok()?;
        loop {
            if let Some(request) = state.pending.pop_front() {
                self.space.notify_all();
                return Some(request);
            }
            if state.closed {
                return None;
            }
            state = self.ready.wait(state).ok()?;
        }
    }

    fn close(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.closed = true;
            self.ready.notify_all();
            self.space.notify_all();
        }
    }
}

/// Whether one action runs on the dedicated fast app-open worker.
fn is_fast_app_open(request: &SearchActionRequest) -> bool {
    request.action == SearchAction::Open && matches!(request.target, ActionTarget::App { .. })
}

/// Validate ids at ingress, then route fast app opens ahead of slow actions.
fn run_dispatcher(
    commands: Receiver<SearchActionCommand>,
    events: Sender<SearchActionEvent>,
    mode: &UninstallModeCell,
    slow: &Arc<SlowQueue>,
    fast_tx: &SyncSender<SearchActionRequest>,
) {
    let mut last_id: Option<ActionId> = None;
    loop {
        if !slow.wait_for_space() {
            break;
        }
        let Ok(command) = commands.recv() else {
            break;
        };
        match command {
            SearchActionCommand::Execute(request) => {
                let rejected = if request.id.0 == 0 {
                    Some("The action request id is invalid")
                } else if last_id.is_some_and(|last| request.id <= last) {
                    Some("The action request is stale")
                } else {
                    last_id = Some(request.id);
                    None
                };
                if let Some(reason) = rejected {
                    let event = SearchActionEvent::Finished {
                        id: request.id,
                        action: request.action,
                        result: ActionResult::Unavailable(String::from(reason)),
                    };
                    if events.send(event).is_err() {
                        break;
                    }
                    continue;
                }
                if is_fast_app_open(&request) {
                    if fast_tx.send(request).is_err() {
                        break;
                    }
                } else {
                    slow.push(request);
                }
            }
            SearchActionCommand::SetUninstallMode(next) => mode.store(next),
            SearchActionCommand::Shutdown => break,
        }
    }
    slow.close();
}

/// Execute one validated request; echo its id and action with the outcome.
fn execute_request(
    backend: &dyn ActionBackend,
    uninstall_mode: UninstallMode,
    request: SearchActionRequest,
    emit: &mut dyn FnMut(SearchActionEvent),
) -> SearchActionEvent {
    let result =
        match plan_action_with_mode(&request.target, request.action, backend, uninstall_mode) {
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
        };
    SearchActionEvent::Finished {
        id: request.id,
        action: request.action,
        result,
    }
}

/// Slow worker: serialized non-open actions, reading the shared mode per request.
fn run_slow_worker(
    queue: Arc<SlowQueue>,
    events: Sender<SearchActionEvent>,
    backend: Arc<dyn ActionBackend>,
    mode: UninstallModeCell,
) {
    while let Some(request) = queue.pop() {
        let uninstall_mode = mode.load();
        let event = execute_request(backend.as_ref(), uninstall_mode, request, &mut |progress| {
            // A dropped receiver ends the worker on the final send; losing a
            // progress event never blocks the removal.
            let _ = events.send(progress);
        });
        if events.send(event).is_err() {
            break;
        }
    }
}

/// Fast worker: app-open actions never wait behind slow uninstall/MSIX work.
fn run_fast_worker(
    requests: Receiver<SearchActionRequest>,
    events: Sender<SearchActionEvent>,
    backend: Arc<dyn ActionBackend>,
) {
    while let Ok(request) = requests.recv() {
        let event = execute_request(
            backend.as_ref(),
            UninstallMode::Direct,
            request,
            &mut |_progress| {},
        );
        if events.send(event).is_err() {
            break;
        }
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
