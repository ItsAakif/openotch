//! Hidden tray-icon overflow probe and invocation worker.
//!
//! One worker thread (`openotch-tray-overflow`) owns the Windows UI Automation
//! probe for the stock notification overflow. Production work is bounded:
//! the stock `Shell_TrayWnd` must be owned by `explorer.exe`, so a third-party
//! shell that draws its own taskbar receives an honest `Unavailable` reason
//! instead of unrelated windows being enumerated or invoked. The probe reads
//! at most 32 icons, validates icon dimensions and RGBA lengths, sanitizes
//! display text and drops stale refresh generations.
//!
//! Tests use the `TrayProbe` seam and never start UI Automation, inspect a
//! taskbar window or invoke a real tray icon. The worker never polls on its own
//! and exits when its command channel closes or receives `Shutdown`.

use std::collections::VecDeque;
use std::fmt;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

mod overflow_button;
mod real;
mod removable;
mod tray_host;
mod tray_wire;

use real::RealTrayProbe;

pub use removable::{
    MAX_REMOVABLE_DRIVES, RemovableAvailability, RemovableDrive, RemovableError, RemovableSnapshot,
};
use removable::{MAX_REMOVABLE_LABEL_CHARS, MAX_REMOVABLE_MOUNT_CHARS, UNNAMED_DRIVE};

/// Longest list of hidden tray icons kept in one snapshot.
pub const MAX_TRAY_OVERFLOW_ITEMS: usize = 32;
/// Largest icon edge accepted from the probe, in pixels.
pub const MAX_TRAY_ICON_SIDE: u32 = 64;
/// Longest icon name kept after sanitizing, in characters.
const MAX_NAME_CHARS: usize = 64;
/// Longest tooltip kept after sanitizing, in characters.
pub(super) const MAX_TOOLTIP_CHARS: usize = 256;
/// Longest failure reason kept in a snapshot or invoke result, in characters.
const MAX_REASON_CHARS: usize = 256;
/// Display name used when a hidden icon has no accessible name.
const UNNAMED_ICON: &str = "Hidden tray icon";
/// Reason returned for a foreign or third-party shell.
pub(super) const FOREIGN_SHELL_REASON: &str = "The notification area is managed by another shell";
/// Fallback reason when Windows returns an empty failure message.
const GENERIC_UNAVAILABLE: &str = "The hidden tray icons could not be read";
/// Fallback reason when an invoke result has no message.
const GENERIC_INVOKE_FAILURE: &str = "The tray icon could not be invoked";
/// Fallback reason when removable-drive enumeration carries no message.
const GENERIC_REMOVABLE: &str = "Removable drives could not be read";
/// Fallback reason when an eject result carries no message.
const GENERIC_EJECT: &str = "The drive could not be ejected";
/// Fallback reason when a Manage action carries no message.
const GENERIC_MANAGE: &str = "The action could not be started";
/// Stride between minted removable-drive id generations so old ids go stale.
const REMOVABLE_ID_STRIDE: u64 = 1 << 20;

/// One straight-alpha sRGB tray icon image, top row first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayIconImage {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Row-major RGBA bytes.
    pub rgba: Vec<u8>,
}

impl TrayIconImage {
    /// Whether the image is inside the size and byte bounds.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        if self.width == 0 || self.height == 0 {
            return false;
        }
        if self.width > MAX_TRAY_ICON_SIDE || self.height > MAX_TRAY_ICON_SIDE {
            return false;
        }
        self.width
            .checked_mul(self.height)
            .and_then(|pixels| pixels.checked_mul(4))
            .is_some_and(|expected| expected as usize == self.rgba.len())
    }
}

/// One hidden notification-area icon in the overflow snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayIcon {
    /// Opaque id minted by the latest snapshot and valid only with it.
    pub id: u64,
    /// Sanitized accessible name.
    pub name: String,
    /// Sanitized tooltip, when Windows reported one.
    pub tooltip: Option<String>,
    /// Extracted icon pixels, when extraction succeeded within bounds.
    pub icon: Option<TrayIconImage>,
}

/// Whether the hidden-icon probe succeeded or why it is unavailable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrayAvailability {
    /// The probe ran; zero items means there are no hidden tray icons.
    Ready,
    /// The probe could not read the notification area, with a reason.
    Unavailable(String),
}

impl TrayAvailability {
    /// Whether the probe succeeded.
    #[must_use]
    pub const fn is_ready(&self) -> bool {
        matches!(self, Self::Ready)
    }
}

/// One bounded snapshot of the hidden tray icons.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayOverflowSnapshot {
    /// Hidden tray icons in stable left-to-right/top-to-bottom order.
    pub items: Vec<TrayIcon>,
    /// Probe availability.
    pub availability: TrayAvailability,
}

impl TrayOverflowSnapshot {
    /// A ready snapshot, including an empty list.
    #[must_use]
    pub fn ready(items: Vec<TrayIcon>) -> Self {
        Self {
            items,
            availability: TrayAvailability::Ready,
        }
    }

    /// An honest unavailable snapshot with a reason.
    #[must_use]
    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self {
            items: Vec::new(),
            availability: TrayAvailability::Unavailable(reason.into()),
        }
    }

    /// Whether the probe succeeded.
    #[must_use]
    pub const fn is_ready(&self) -> bool {
        self.availability.is_ready()
    }
}

/// A Manage action the overflow flyout runs on the worker thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayManageAction {
    /// Open Windows Task Manager.
    TaskManager,
    /// Open Windows Disk Management (`diskmgmt.msc`).
    DiskManagement,
    /// Open the Windows Safely Remove Hardware dialog.
    SafelyRemoveHardware,
}

impl TrayManageAction {
    /// Human-readable action name used in failure notices.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::TaskManager => "Task Manager",
            Self::DiskManagement => "Disk Management",
            Self::SafelyRemoveHardware => "Safely Remove Hardware",
        }
    }
}

/// A request handled by the tray-overflow worker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrayOverflowCommand {
    /// Probe the stock notification overflow once and refresh the removable drives.
    Refresh,
    /// Invoke the tray icon minted with `id` by the latest snapshot.
    Invoke {
        /// The opaque id from the latest snapshot.
        id: u64,
    },
    /// Enumerate the removable drives once.
    RefreshRemovable,
    /// Eject the removable drive minted with `id` by the latest removable snapshot.
    Eject {
        /// The opaque id from the latest removable snapshot.
        id: u64,
    },
    /// Run one Manage action on the worker thread.
    Manage {
        /// The action to run.
        action: TrayManageAction,
    },
    /// Stop the worker thread.
    Shutdown,
}

/// One event emitted by the tray-overflow worker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrayOverflowEvent {
    /// The answer to one `Refresh`.
    Snapshot(TrayOverflowSnapshot),
    /// The typed result of one `Invoke`.
    InvokeResult {
        /// The opaque id that was invoked.
        id: u64,
        /// Success or a human-readable failure reason.
        result: Result<(), String>,
    },
    /// The answer to one `RefreshRemovable`, or the drives half of `Refresh`.
    RemovableSnapshot(RemovableSnapshot),
    /// The typed result of one `Eject`.
    EjectResult {
        /// The opaque drive id that was ejected.
        id: u64,
        /// Success or a human-readable failure reason.
        result: Result<(), String>,
    },
    /// The typed result of one `Manage`.
    ManageResult {
        /// The action that ran.
        action: TrayManageAction,
        /// Success or a human-readable failure reason.
        result: Result<(), String>,
    },
}

/// Why the tray-overflow worker could not start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayOverflowError {
    /// The worker thread could not be created.
    Spawn,
}

impl fmt::Display for TrayOverflowError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn => formatter.write_str("tray overflow worker thread could not start"),
        }
    }
}

impl std::error::Error for TrayOverflowError {}

/// The test seam: production probes UI Automation and the stock toolbar,
/// tests supply queued fake answers.
pub trait TrayProbe {
    /// Probe once. `Ok` may be empty; `Err` becomes an honest unavailable snapshot.
    fn probe(&mut self) -> Result<Vec<TrayIcon>, String>;
    /// Invoke one id that the worker validated against the latest snapshot.
    fn invoke(&mut self, id: u64) -> Result<(), String>;
    /// Enumerate removable drives; the default backend is honestly unavailable.
    fn removable(&mut self) -> Result<Vec<RemovableDrive>, RemovableError> {
        Err(RemovableError::Unsupported)
    }
    /// Eject one removable drive by its display mount, for example `E:`.
    fn eject(&mut self, _mount: &str) -> Result<(), RemovableError> {
        Err(RemovableError::Unsupported)
    }
    /// Run one Manage action; the default backend is honestly unavailable.
    fn manage(&mut self, _action: TrayManageAction) -> Result<(), String> {
        Err(String::from("Manage actions are unavailable"))
    }
}

/// A deterministic fake probe for worker and shell tests.
#[derive(Debug, Default)]
pub struct FakeTrayProbe {
    probes: VecDeque<Result<Vec<TrayIcon>, String>>,
    invokes: VecDeque<Result<(), String>>,
    removable_answers: VecDeque<Result<Vec<RemovableDrive>, RemovableError>>,
    eject_answers: VecDeque<Result<(), RemovableError>>,
    manage_answers: VecDeque<Result<(), String>>,
    probe_calls: usize,
    invoke_calls: Vec<u64>,
    removable_calls: usize,
    eject_calls: Vec<String>,
    manage_calls: Vec<TrayManageAction>,
}

impl FakeTrayProbe {
    /// An empty fake probe; every call without a queued answer fails honestly.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Queue one probe answer.
    pub fn push_probe(&mut self, answer: Result<Vec<TrayIcon>, String>) {
        self.probes.push_back(answer);
    }

    /// Queue one invoke result.
    pub fn push_invoke(&mut self, result: Result<(), String>) {
        self.invokes.push_back(result);
    }

    /// Queue one removable-drive enumeration answer.
    pub fn push_removable(&mut self, answer: Result<Vec<RemovableDrive>, RemovableError>) {
        self.removable_answers.push_back(answer);
    }

    /// Queue one eject result.
    pub fn push_eject(&mut self, result: Result<(), RemovableError>) {
        self.eject_answers.push_back(result);
    }

    /// Queue one Manage result.
    pub fn push_manage(&mut self, result: Result<(), String>) {
        self.manage_answers.push_back(result);
    }

    /// How many times `probe` was called.
    #[must_use]
    pub fn probe_calls(&self) -> usize {
        self.probe_calls
    }

    /// The ids passed to `invoke`, in call order.
    #[must_use]
    pub fn invoke_calls(&self) -> &[u64] {
        &self.invoke_calls
    }

    /// How many times `removable` was called.
    #[must_use]
    pub fn removable_calls(&self) -> usize {
        self.removable_calls
    }

    /// The mounts passed to `eject`, in call order.
    #[must_use]
    pub fn eject_calls(&self) -> &[String] {
        &self.eject_calls
    }

    /// The actions passed to `manage`, in call order.
    #[must_use]
    pub fn manage_calls(&self) -> &[TrayManageAction] {
        &self.manage_calls
    }
}

impl TrayProbe for FakeTrayProbe {
    fn probe(&mut self) -> Result<Vec<TrayIcon>, String> {
        self.probe_calls += 1;
        self.probes
            .pop_front()
            .unwrap_or_else(|| Err(String::from("no fake tray probe queued")))
    }

    fn invoke(&mut self, id: u64) -> Result<(), String> {
        self.invoke_calls.push(id);
        self.invokes
            .pop_front()
            .unwrap_or_else(|| Err(String::from("no fake tray invoke queued")))
    }

    fn removable(&mut self) -> Result<Vec<RemovableDrive>, RemovableError> {
        self.removable_calls += 1;
        self.removable_answers
            .pop_front()
            .unwrap_or(Err(RemovableError::Enumerate(String::from(
                "no fake removable answer queued",
            ))))
    }

    fn eject(&mut self, mount: &str) -> Result<(), RemovableError> {
        self.eject_calls.push(mount.to_owned());
        self.eject_answers
            .pop_front()
            .unwrap_or(Err(RemovableError::Eject(String::from(
                "no fake eject answer queued",
            ))))
    }

    fn manage(&mut self, action: TrayManageAction) -> Result<(), String> {
        self.manage_calls.push(action);
        self.manage_answers
            .pop_front()
            .unwrap_or_else(|| Err(String::from("no fake manage answer queued")))
    }
}

/// Starts the live tray-overflow worker.
#[derive(Clone, Copy, Debug, Default)]
pub struct TrayOverflowService;

impl TrayOverflowService {
    /// Start the worker thread with the real Windows probe.
    ///
    /// The returned command channel stops the worker when dropped or when it
    /// receives `Shutdown`. No probe runs until the first `Refresh`.
    ///
    /// # Errors
    ///
    /// Returns [`TrayOverflowError::Spawn`] when the worker thread cannot be created.
    pub fn start()
    -> Result<(Sender<TrayOverflowCommand>, Receiver<TrayOverflowEvent>), TrayOverflowError> {
        Self::spawn(RealTrayProbe::new)
    }

    /// Start the worker thread with an injected probe, for tests.
    ///
    /// # Errors
    ///
    /// Returns [`TrayOverflowError::Spawn`] when the worker thread cannot be created.
    pub fn start_with_probe<P>(
        probe: P,
    ) -> Result<(Sender<TrayOverflowCommand>, Receiver<TrayOverflowEvent>), TrayOverflowError>
    where
        P: TrayProbe + Send + 'static,
    {
        Self::spawn(move || probe)
    }

    /// Spawn the named worker with a probe built on the worker thread.
    fn spawn<P, F>(
        make_probe: F,
    ) -> Result<(Sender<TrayOverflowCommand>, Receiver<TrayOverflowEvent>), TrayOverflowError>
    where
        P: TrayProbe,
        F: FnOnce() -> P + Send + 'static,
    {
        let (command_tx, command_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name(String::from("openotch-tray-overflow"))
            .spawn(move || {
                let probe = make_probe();
                run_worker(command_rx, event_tx, probe);
            });
        if spawned.is_err() {
            return Err(TrayOverflowError::Spawn);
        }
        // The join handle is dropped on purpose: the worker is stopped by
        // dropping the command sender or sending Shutdown.
        Ok((command_tx, event_rx))
    }
}

/// Whether an answer from `answered` generation is still the newest request.
#[must_use]
fn is_current(answered: u64, latest: u64) -> bool {
    answered == latest
}

/// The worker loop: one probe at a time, dropping stale refresh snapshots.
fn run_worker<P: TrayProbe>(
    commands: Receiver<TrayOverflowCommand>,
    events: Sender<TrayOverflowEvent>,
    mut probe: P,
) {
    let mut last_ids: Vec<u64> = Vec::new();
    let mut last_removable: Vec<(u64, String)> = Vec::new();
    let mut pending: Option<TrayOverflowCommand> = None;
    let mut latest_generation: u64 = 0;
    let mut removable_generation: u64 = 0;
    loop {
        let command = match pending.take() {
            Some(queued) => queued,
            None => match commands.recv() {
                Ok(command) => command,
                Err(_) => break,
            },
        };
        match command {
            TrayOverflowCommand::Shutdown => break,
            TrayOverflowCommand::Refresh => {
                latest_generation = latest_generation.wrapping_add(1);
                let generation = latest_generation;
                let snapshot = match probe.probe() {
                    Ok(items) => sanitize_ready(items),
                    Err(reason) => TrayOverflowSnapshot::unavailable(sanitize_reason(&reason)),
                };
                let (drives, drive_ids) = refresh_removable(&mut probe, &mut removable_generation);
                let stale = match commands.try_recv() {
                    Ok(next) => {
                        latest_generation = latest_generation.wrapping_add(1);
                        pending = Some(next);
                        !is_current(generation, latest_generation)
                    }
                    Err(TryRecvError::Empty) => !is_current(generation, latest_generation),
                    Err(TryRecvError::Disconnected) => {
                        let _ = events.send(TrayOverflowEvent::Snapshot(snapshot));
                        let _ = events.send(TrayOverflowEvent::RemovableSnapshot(drives));
                        break;
                    }
                };
                if stale {
                    continue;
                }
                last_ids = snapshot_ids(&snapshot);
                last_removable = drive_ids;
                if events.send(TrayOverflowEvent::Snapshot(snapshot)).is_err() {
                    break;
                }
                if events
                    .send(TrayOverflowEvent::RemovableSnapshot(drives))
                    .is_err()
                {
                    break;
                }
            }
            TrayOverflowCommand::Invoke { id } => {
                let result = if last_ids.contains(&id) {
                    match probe.invoke(id) {
                        Ok(()) => Ok(()),
                        Err(reason) => Err(sanitize_reason_or(&reason, GENERIC_INVOKE_FAILURE)),
                    }
                } else {
                    Err(String::from("That tray icon is no longer available"))
                };
                if events
                    .send(TrayOverflowEvent::InvokeResult { id, result })
                    .is_err()
                {
                    break;
                }
            }
            TrayOverflowCommand::RefreshRemovable => {
                let (drives, drive_ids) = refresh_removable(&mut probe, &mut removable_generation);
                last_removable = drive_ids;
                if events
                    .send(TrayOverflowEvent::RemovableSnapshot(drives))
                    .is_err()
                {
                    break;
                }
            }
            TrayOverflowCommand::Eject { id } => {
                let result = if let Some((_, mount)) = last_removable
                    .iter()
                    .find(|(candidate, _)| *candidate == id)
                {
                    match probe.eject(mount) {
                        Ok(()) => {
                            last_removable.retain(|(candidate, _)| *candidate != id);
                            Ok(())
                        }
                        Err(error) => Err(sanitize_reason_or(&error.to_string(), GENERIC_EJECT)),
                    }
                } else {
                    Err(String::from("That drive is no longer available"))
                };
                if events
                    .send(TrayOverflowEvent::EjectResult { id, result })
                    .is_err()
                {
                    break;
                }
            }
            TrayOverflowCommand::Manage { action } => {
                let result = probe
                    .manage(action)
                    .map_err(|reason| sanitize_reason_or(&reason, GENERIC_MANAGE));
                if events
                    .send(TrayOverflowEvent::ManageResult { action, result })
                    .is_err()
                {
                    break;
                }
            }
        }
    }
}

/// Enumerate removable drives once, minting ids for a fresh generation.
///
/// Returns the bounded snapshot and the `(id, mount)` pairs that a later
/// `Eject` may target.
fn refresh_removable<P: TrayProbe>(
    probe: &mut P,
    generation: &mut u64,
) -> (RemovableSnapshot, Vec<(u64, String)>) {
    match probe.removable() {
        Ok(drives) => {
            *generation = generation.wrapping_add(1).max(1);
            let drives = mint_removable_drives(drives, *generation);
            let ids = drives
                .iter()
                .map(|drive| (drive.id, drive.mount.clone()))
                .collect();
            (RemovableSnapshot::ready(drives), ids)
        }
        Err(error) => {
            let reason = sanitize_reason_or(&error.to_string(), GENERIC_REMOVABLE);
            (RemovableSnapshot::unavailable(reason), Vec::new())
        }
    }
}

/// Sanitize, bound and deduplicate drives, minting snapshot ids for one generation.
fn mint_removable_drives(drives: Vec<RemovableDrive>, generation: u64) -> Vec<RemovableDrive> {
    let mut minted = Vec::with_capacity(drives.len().min(MAX_REMOVABLE_DRIVES));
    let mut seen: Vec<String> = Vec::new();
    for drive in drives {
        if minted.len() >= MAX_REMOVABLE_DRIVES {
            break;
        }
        let mount = sanitize_text(&drive.mount, MAX_REMOVABLE_MOUNT_CHARS)
            .trim_end_matches(['\\', '/'])
            .to_owned();
        if mount.is_empty()
            || seen
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(&mount))
        {
            continue;
        }
        seen.push(mount.clone());
        let mut label = sanitize_text(&drive.label, MAX_REMOVABLE_LABEL_CHARS);
        if label.is_empty() {
            label = String::from(UNNAMED_DRIVE);
        }
        let id = generation
            .wrapping_mul(REMOVABLE_ID_STRIDE)
            .wrapping_add(minted.len() as u64 + 1);
        minted.push(RemovableDrive { id, mount, label });
    }
    minted
}

/// The ids minted by one snapshot, used to validate later invoke requests.
fn snapshot_ids(snapshot: &TrayOverflowSnapshot) -> Vec<u64> {
    if !snapshot.is_ready() {
        return Vec::new();
    }
    snapshot.items.iter().map(|item| item.id).collect()
}

/// Keep a bounded, trimmed, control-free display string.
fn sanitize_text(raw: &str, max_chars: usize) -> String {
    raw.chars()
        .filter(|character| !character.is_control())
        .take(max_chars)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// Keep a bounded failure reason with a fallback sentence.
fn sanitize_reason_or(raw: &str, fallback: &str) -> String {
    let reason = sanitize_text(raw, MAX_REASON_CHARS);
    if reason.is_empty() {
        String::from(fallback)
    } else {
        reason
    }
}

/// Sanitize a failure reason; empty reasons use the generic probe sentence.
fn sanitize_reason(raw: &str) -> String {
    sanitize_reason_or(raw, GENERIC_UNAVAILABLE)
}

/// Sanitize one icon, rejecting malformed dimensions or byte lengths.
fn sanitize_icon(icon: TrayIconImage) -> Option<TrayIconImage> {
    icon.is_valid().then_some(icon)
}

/// Build the bounded, sanitized ready snapshot.
#[must_use]
fn sanitize_ready(items: Vec<TrayIcon>) -> TrayOverflowSnapshot {
    let mut sanitized = Vec::with_capacity(items.len().min(MAX_TRAY_OVERFLOW_ITEMS));
    let mut seen: Vec<u64> = Vec::with_capacity(items.len().min(MAX_TRAY_OVERFLOW_ITEMS));
    for item in items {
        if sanitized.len() >= MAX_TRAY_OVERFLOW_ITEMS {
            break;
        }
        if item.id == 0 || seen.contains(&item.id) {
            continue;
        }
        seen.push(item.id);
        let mut name = sanitize_text(&item.name, MAX_NAME_CHARS);
        if name.is_empty() {
            name = String::from(UNNAMED_ICON);
        }
        let tooltip = item
            .tooltip
            .as_deref()
            .map(|text| sanitize_text(text, MAX_TOOLTIP_CHARS))
            .filter(|text| !text.is_empty());
        sanitized.push(TrayIcon {
            id: item.id,
            name,
            tooltip,
            icon: item.icon.and_then(sanitize_icon),
        });
    }
    TrayOverflowSnapshot::ready(sanitized)
}

/// Whether a full executable path names the stock Windows shell.
fn is_explorer_image(path: &str) -> bool {
    std::path::Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.eq_ignore_ascii_case("explorer.exe"))
}

#[cfg(test)]
mod tests;
