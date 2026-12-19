//! The Bluetooth worker event loop and its pending audio action window.
//!
//! The worker waits on one unified event channel: public [`BluetoothCommand`]s
//! are bridged into it and open-only watcher notifications arrive through a
//! [`NotifySink`]. Notifications are coalesced into one read while watching;
//! no timer polls on its own. Audio connect/disconnect commands validate the
//! device against a fresh read, run on the worker backend only, and keep a
//! bounded Connecting.../Disconnecting... second-line state until the next read
//! confirms the target state or its eight-second window expires on a later
//! command. Stale generations are dropped and the worker never panics.

use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::time::Instant;

use super::model::{RawDevice, build_snapshot, sanitize_reason, sanitize_text};
use super::{
    BLUETOOTH_AUDIO_PENDING_SECS, BluetoothActionError, BluetoothAudioRole, BluetoothAudioStatus,
    BluetoothCommand, BluetoothSecondLine, BluetoothSnapshot,
};

/// Longest device id accepted from a command, in characters.
const MAX_COMMAND_ID_CHARS: usize = 256;
/// The pending Connecting.../Disconnecting... window, in milliseconds.
const PENDING_WINDOW_MS: u64 = BLUETOOTH_AUDIO_PENDING_SECS as u64 * 1000;

/// A unified worker event: a public command, a watcher notification or close.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum WorkerEvent {
    /// One command from the shell.
    Command(BluetoothCommand),
    /// One or more device watcher notifications fired while watching.
    Notify,
    /// The public command channel closed.
    Closed,
}

/// The wake handle handed to the backend's open-only watcher.
#[derive(Clone)]
pub(super) struct NotifySink {
    /// Unified worker event sender.
    wake: Sender<WorkerEvent>,
}

impl NotifySink {
    /// Wrap a unified worker event sender.
    pub(super) fn new(wake: Sender<WorkerEvent>) -> Self {
        Self { wake }
    }

    /// Wake the worker once; a closed channel means the worker already exited.
    pub(super) fn notify(&self) {
        // Best effort: the worker may have exited between the OS event and this call.
        let _ = self.wake.send(WorkerEvent::Notify);
    }
}

/// Injected monotonic clock for the bounded pending audio window.
pub(super) trait Clock: Send {
    /// Milliseconds elapsed on the worker's monotonic clock.
    fn now_ms(&mut self) -> u64;
}

/// Production clock backed by the standard monotonic clock.
pub(super) struct SystemClock {
    /// Start instant of the worker clock.
    started: Instant,
}

impl SystemClock {
    /// Create a clock whose zero starts now.
    pub(super) fn new() -> Self {
        Self {
            started: Instant::now(),
        }
    }
}

impl Clock for SystemClock {
    fn now_ms(&mut self) -> u64 {
        u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX)
    }
}

/// The backend seam: production calls WinRT/SetupAPI, tests use a fake.
///
/// Every method runs on the worker thread only; the backend is not shared
/// across threads.
pub(super) trait BluetoothBackend: Send {
    /// Read the raw classic and LE device rows, or a failure reason.
    fn read(&mut self) -> Result<Vec<RawDevice>, String>;
    /// Reconnect one device's Bluetooth audio link on this worker thread.
    fn connect_audio(&mut self, id: &str) -> Result<(), BluetoothActionError>;
    /// Disconnect one device's Bluetooth audio link on this worker thread.
    fn disconnect_audio(&mut self, id: &str) -> Result<(), BluetoothActionError>;
    /// Register or unregister the open-only device watcher.
    fn set_watching(&mut self, active: bool, sink: NotifySink) -> Result<(), String>;
    /// Whether this backend can perform audio reconnect/disconnect actions.
    fn audio_control_supported(&self) -> bool;
}

/// Whether an answered request generation is still the newest one.
#[must_use]
fn is_current(answered: u64, latest: u64) -> bool {
    answered == latest
}

/// Which audio action is pending on the worker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AudioKind {
    /// Reconnect the audio link.
    Connect,
    /// Disconnect the audio link.
    Disconnect,
}

impl AudioKind {
    /// The second-line state shown while the action is unconfirmed.
    fn second_line(self) -> BluetoothSecondLine {
        match self {
            Self::Connect => BluetoothSecondLine::Connecting,
            Self::Disconnect => BluetoothSecondLine::Disconnecting,
        }
    }

    /// The audio status shown while the action is unconfirmed.
    fn status(self) -> BluetoothAudioStatus {
        match self {
            Self::Connect => BluetoothAudioStatus::Connecting,
            Self::Disconnect => BluetoothAudioStatus::Disconnecting,
        }
    }
}

/// One optimistic audio action window owned by the worker.
struct PendingAudio {
    /// Stable device id the action targeted.
    id: String,
    /// Which action was accepted by the backend.
    kind: AudioKind,
    /// Monotonic deadline in milliseconds.
    expires_ms: u64,
}

impl PendingAudio {
    /// Whether the latest snapshot already shows the target audio state.
    fn confirmed(&self, snapshot: &BluetoothSnapshot) -> bool {
        let Some(device) = snapshot.devices.iter().find(|device| device.id == self.id) else {
            return true;
        };
        match self.kind {
            AudioKind::Connect => device.audio_status == BluetoothAudioStatus::Connected,
            AudioKind::Disconnect => {
                device.audio_role == BluetoothAudioRole::NotAudio
                    || device.audio_status == BluetoothAudioStatus::Disconnected
            }
        }
    }

    /// Stamp the pending second-line state onto the targeted device row.
    fn apply(&self, snapshot: &mut BluetoothSnapshot) {
        if let Some(device) = snapshot
            .devices
            .iter_mut()
            .find(|device| device.id == self.id)
        {
            device.audio_status = self.kind.status();
            device.second_line = self.kind.second_line();
        }
    }
}

/// The worker loop state.
struct Worker<B: BluetoothBackend, C: Clock> {
    /// Unified event receiver.
    events: Receiver<WorkerEvent>,
    /// Unified event sender used to build watcher sinks.
    wake: Sender<WorkerEvent>,
    /// Snapshot sender to the shell.
    snapshots: Sender<BluetoothSnapshot>,
    /// Backend running on this worker thread only.
    backend: B,
    /// Monotonic clock for the pending audio window.
    clock: C,
    /// First queued non-notification event discovered while collecting.
    pending_event: Option<WorkerEvent>,
    /// Whether the open-only watcher is registered.
    watching: bool,
    /// The bounded audio action window, when one is in flight.
    audio_pending: Option<PendingAudio>,
    /// Last snapshot sent, used for watcher-failure notices.
    last_snapshot: Option<BluetoothSnapshot>,
    /// Newest command generation seen.
    latest_generation: u64,
}

/// Run the worker until the command channel closes or snapshots are dropped.
pub(super) fn run_worker<B: BluetoothBackend, C: Clock>(
    events: Receiver<WorkerEvent>,
    wake: Sender<WorkerEvent>,
    snapshots: Sender<BluetoothSnapshot>,
    backend: B,
    clock: C,
) {
    let mut worker = Worker {
        events,
        wake,
        snapshots,
        backend,
        clock,
        pending_event: None,
        watching: false,
        audio_pending: None,
        last_snapshot: None,
        latest_generation: 0,
    };
    worker.run();
}

impl<B: BluetoothBackend, C: Clock> Worker<B, C> {
    /// Consume events until closed, then unregister the watcher.
    fn run(&mut self) {
        loop {
            let event = match self.pending_event.take() {
                Some(event) => event,
                None => match self.events.recv() {
                    Ok(event) => event,
                    Err(_) => break,
                },
            };
            match event {
                WorkerEvent::Closed => break,
                WorkerEvent::Notify => self.handle_notify(),
                WorkerEvent::Command(command) => {
                    self.latest_generation = self.latest_generation.wrapping_add(1);
                    let generation = self.latest_generation;
                    if !self.handle_command(generation, command) {
                        break;
                    }
                }
            }
        }
        self.stop_watching();
    }

    /// Stash the first queued non-notification event and report whether one
    /// arrived, coalescing any notifications seen alongside it.
    fn collect_after(&mut self) -> (bool, bool) {
        let mut notify = false;
        loop {
            match self.events.try_recv() {
                Ok(WorkerEvent::Notify) => notify = true,
                Ok(event) => {
                    if self.pending_event.is_none() {
                        self.pending_event = Some(event);
                    }
                    self.latest_generation = self.latest_generation.wrapping_add(1);
                    return (true, notify);
                }
                Err(TryRecvError::Empty) => return (false, notify),
                Err(TryRecvError::Disconnected) => {
                    if self.pending_event.is_none() {
                        self.pending_event = Some(WorkerEvent::Closed);
                    }
                    self.latest_generation = self.latest_generation.wrapping_add(1);
                    return (true, notify);
                }
            }
        }
    }

    /// Read one snapshot from the backend and settle any pending audio state.
    fn read_snapshot(&mut self) -> BluetoothSnapshot {
        let mut snapshot = match self.backend.read() {
            Ok(rows) => build_snapshot(&rows, None, self.backend.audio_control_supported()),
            Err(reason) => BluetoothSnapshot::unavailable(reason),
        };
        self.settle_audio_pending(&mut snapshot);
        snapshot
    }

    /// Clear an expired/confirmed audio window or stamp its pending second line.
    fn settle_audio_pending(&mut self, snapshot: &mut BluetoothSnapshot) {
        if !snapshot.available {
            return;
        }
        let now = self.clock.now_ms();
        let expired = self
            .audio_pending
            .as_ref()
            .is_some_and(|pending| now >= pending.expires_ms || pending.confirmed(snapshot));
        if expired {
            self.audio_pending = None;
        } else if let Some(pending) = &self.audio_pending {
            pending.apply(snapshot);
        }
    }

    /// Send one snapshot and remember it for watcher-failure notices.
    fn send_snapshot(&mut self, snapshot: BluetoothSnapshot) -> bool {
        self.last_snapshot = Some(snapshot.clone());
        self.snapshots.send(snapshot).is_ok()
    }

    /// Answer one coalesced watcher notification with one read; never polls.
    fn handle_notify(&mut self) {
        if !self.watching {
            return;
        }
        let (newer, _) = self.collect_after();
        if newer {
            return;
        }
        let generation = self.latest_generation;
        let snapshot = self.read_snapshot();
        let (newer_after, notify_after) = self.collect_after();
        if newer_after || !is_current(generation, self.latest_generation) {
            return;
        }
        if !self.send_snapshot(snapshot) {
            self.pending_event = Some(WorkerEvent::Closed);
            return;
        }
        if notify_after && self.watching {
            self.pending_event = Some(WorkerEvent::Notify);
        }
    }

    /// Execute one command, dropping its answer when a newer command is queued.
    fn handle_command(&mut self, generation: u64, command: BluetoothCommand) -> bool {
        let outcome = match command {
            BluetoothCommand::SetWatching { active } => return self.set_watching(active),
            BluetoothCommand::Refresh => Some(self.read_snapshot()),
            BluetoothCommand::ConnectAudio { id } => {
                self.audio_action(generation, &id, AudioKind::Connect)
            }
            BluetoothCommand::DisconnectAudio { id } => {
                self.audio_action(generation, &id, AudioKind::Disconnect)
            }
        };
        let Some(snapshot) = outcome else {
            return true;
        };
        if !is_current(generation, self.latest_generation) {
            return true;
        }
        let (newer, notify_after) = self.collect_after();
        if newer {
            return true;
        }
        if !self.send_snapshot(snapshot) {
            return false;
        }
        if notify_after && self.watching {
            self.pending_event = Some(WorkerEvent::Notify);
        }
        true
    }

    /// Validate one audio action against a fresh read, run it on the worker
    /// backend only, and keep failures/unsupported honest without flipping state.
    fn audio_action(
        &mut self,
        generation: u64,
        raw_id: &str,
        kind: AudioKind,
    ) -> Option<BluetoothSnapshot> {
        let id = sanitize_text(raw_id, MAX_COMMAND_ID_CHARS);
        let mut snapshot = self.read_snapshot();
        let (newer, _) = self.collect_after();
        if newer || !is_current(generation, self.latest_generation) {
            return None;
        }
        if id.is_empty() {
            snapshot.reason = Some(String::from("Unknown Bluetooth device"));
            return Some(snapshot);
        }
        if !snapshot.available {
            return Some(snapshot);
        }
        let Some(device) = snapshot.devices.iter().find(|device| device.id == id) else {
            snapshot.reason = Some(String::from("That Bluetooth device is no longer available"));
            return Some(snapshot);
        };
        if device.audio_role == BluetoothAudioRole::NotAudio {
            snapshot.reason = Some(String::from("That Bluetooth device has no audio link"));
            return Some(snapshot);
        }
        let result = match kind {
            AudioKind::Connect => self.backend.connect_audio(&id),
            AudioKind::Disconnect => self.backend.disconnect_audio(&id),
        };
        match result {
            Ok(()) => {
                let expires_ms = self.clock.now_ms().saturating_add(PENDING_WINDOW_MS);
                self.audio_pending = Some(PendingAudio {
                    id,
                    kind,
                    expires_ms,
                });
                Some(self.read_snapshot())
            }
            Err(BluetoothActionError::Unsupported(reason)) => {
                self.audio_pending = None;
                let mut next = self.read_snapshot();
                next.audio_control_supported = false;
                next.reason = Some(action_reason(
                    &reason,
                    "Bluetooth audio control is unavailable; open Bluetooth settings",
                ));
                Some(next)
            }
            Err(BluetoothActionError::Failed(reason)) => {
                self.audio_pending = None;
                let mut next = self.read_snapshot();
                next.reason = Some(action_reason(&reason, "The Bluetooth audio action failed"));
                Some(next)
            }
        }
    }

    /// Register or unregister the watcher; a failed start reports a notice.
    fn set_watching(&mut self, active: bool) -> bool {
        if active == self.watching {
            return true;
        }
        let sink = NotifySink::new(self.wake.clone());
        match self.backend.set_watching(active, sink) {
            Ok(()) => {
                self.watching = active;
                true
            }
            Err(reason) => {
                if !active {
                    self.watching = false;
                    return true;
                }
                let mut snapshot = self.last_snapshot.clone().unwrap_or_default();
                snapshot.reason = Some(format!(
                    "Live Bluetooth updates are unavailable: {}",
                    sanitize_reason(&reason)
                ));
                self.snapshots.send(snapshot).is_ok()
            }
        }
    }

    /// Unregister the watcher when the worker stops; no snapshot is sent.
    fn stop_watching(&mut self) {
        if !self.watching {
            return;
        }
        let sink = NotifySink::new(self.wake.clone());
        // Best effort: the worker is stopping, so there is no status channel left.
        let _ = self.backend.set_watching(false, sink);
        self.watching = false;
    }
}

/// Sanitize an action reason, falling back when the backend sent nothing useful.
fn action_reason(reason: &str, fallback: &str) -> String {
    let sanitized = sanitize_reason(reason);
    if sanitized.is_empty() {
        String::from(fallback)
    } else {
        sanitized
    }
}
