//! Worker thread for the memory and storage panel.
//!
//! [`MemoryService::start`] spawns one named thread that blocks on its command
//! channel and never polls. Each command runs the blocking platform call off
//! the UI thread and sends typed events on a bounded channel, calling the
//! caller's waker after every event so the overlay can poll and drain. `Trim`
//! trims user processes and this process, `DeepClean` runs the privileged deep
//! clean, and `ScanStorage`/`CleanStorage` use the allowlisted cache cleaner.
//! The worker exits when the command sender is dropped or an event cannot be
//! delivered. Unit tests drive the command loop through a fake backend; the
//! real OS actions are never exercised by tests.

use std::fmt;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::thread::{self, JoinHandle};

use crate::memory::{self, DeepCleanReport, MemoryError, MemoryStatus, ProcessMemory, TrimReport};
use crate::storage::{self, CleanReport, StorageError, StorageReport};

/// Number of top processes a `Refresh` reports.
pub const TOP_PROCESS_LIMIT: usize = 5;
/// Grace window, in minutes, passed to [`storage::clean_storage`].
pub const CLEAN_GRACE_MINUTES: u64 = 10;
/// Capacity of the bounded worker-to-UI event channel.
pub const EVENT_QUEUE_CAPACITY: usize = 8;

/// A request handled by the memory worker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryCommand {
    /// Read memory status and the top processes.
    Refresh,
    /// Trim user processes, then this process.
    Trim,
    /// Run the privileged deep clean.
    DeepClean,
    /// Scan the allowlisted storage caches.
    ScanStorage,
    /// Clean the allowlisted storage caches with the ten-minute grace window.
    CleanStorage,
}

/// Which command an error event answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryOperation {
    /// A status and process refresh.
    Refresh,
    /// A user-process trim.
    Trim,
    /// A privileged deep clean.
    DeepClean,
    /// A storage scan.
    ScanStorage,
    /// A storage clean.
    CleanStorage,
}

impl MemoryOperation {
    /// Lower-case action name used in an honest error sentence.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Refresh => "refresh memory",
            Self::Trim => "clean RAM",
            Self::DeepClean => "deep clean",
            Self::ScanStorage => "scan storage",
            Self::CleanStorage => "clean storage",
        }
    }

    /// The operation one command performs.
    const fn from_command(command: MemoryCommand) -> Self {
        match command {
            MemoryCommand::Refresh => Self::Refresh,
            MemoryCommand::Trim => Self::Trim,
            MemoryCommand::DeepClean => Self::DeepClean,
            MemoryCommand::ScanStorage => Self::ScanStorage,
            MemoryCommand::CleanStorage => Self::CleanStorage,
        }
    }
}

/// One message from the memory worker to the panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MemoryEvent {
    /// Physical memory status.
    Status(MemoryStatus),
    /// Top user processes by working set, largest first.
    Processes(Vec<ProcessMemory>),
    /// A user trim finished.
    Trimmed(TrimReport),
    /// A deep clean finished.
    DeepCleaned(DeepCleanReport),
    /// A storage scan finished.
    Storage(StorageReport),
    /// A storage clean finished.
    StorageCleaned(CleanReport),
    /// A command failed with a user-facing reason.
    Failed {
        /// The command that failed.
        operation: MemoryOperation,
        /// Plain-language reason from the platform call.
        message: String,
    },
}

/// Why the memory worker could not start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MemoryServiceError {
    /// The worker thread could not be created.
    Spawn,
}

impl fmt::Display for MemoryServiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn => f.write_str("memory worker thread could not start"),
        }
    }
}

impl std::error::Error for MemoryServiceError {}

/// Starts the memory and storage worker.
#[derive(Clone, Copy, Debug, Default)]
pub struct MemoryService;

impl MemoryService {
    /// Start the worker thread on the real platform backend.
    ///
    /// `on_event` runs after each event is queued on the bounded event
    /// channel; it should wake the overlay so its next poll drains the event.
    /// The worker blocks on its command channel until the sender is dropped.
    ///
    /// # Errors
    ///
    /// Returns [`MemoryServiceError::Spawn`] when the worker thread cannot be
    /// created.
    pub fn start(
        on_event: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<(Sender<MemoryCommand>, Receiver<MemoryEvent>), MemoryServiceError> {
        // Detach the join handle: dropping the command sender or the bounded
        // event receiver stops the worker.
        let Worker {
            command_tx,
            event_rx,
            thread: _thread,
        } = spawn_worker(SystemBackend, on_event)?;
        Ok((command_tx, event_rx))
    }
}

/// The platform calls the worker runs; tests substitute a fake backend.
trait Backend: Send + 'static {
    fn status(&mut self) -> Result<MemoryStatus, MemoryError>;
    fn top_processes(&mut self, limit: usize) -> Result<Vec<ProcessMemory>, MemoryError>;
    fn trim_processes(&mut self, include_deep: bool) -> Result<TrimReport, MemoryError>;
    fn trim_self(&mut self);
    fn deep_clean(&mut self) -> DeepCleanReport;
    fn scan_storage(&mut self) -> Result<StorageReport, StorageError>;
    fn clean_storage(&mut self, grace_minutes: u64) -> Result<CleanReport, StorageError>;
}

/// The real Windows backend: every call runs on the worker thread only.
struct SystemBackend;

impl Backend for SystemBackend {
    fn status(&mut self) -> Result<MemoryStatus, MemoryError> {
        memory::status()
    }

    fn top_processes(&mut self, limit: usize) -> Result<Vec<ProcessMemory>, MemoryError> {
        memory::top_processes(limit)
    }

    fn trim_processes(&mut self, include_deep: bool) -> Result<TrimReport, MemoryError> {
        memory::trim_processes(include_deep)
    }

    fn trim_self(&mut self) {
        memory::trim_self();
    }

    fn deep_clean(&mut self) -> DeepCleanReport {
        memory::deep_clean()
    }

    fn scan_storage(&mut self) -> Result<StorageReport, StorageError> {
        storage::scan_storage()
    }

    fn clean_storage(&mut self, grace_minutes: u64) -> Result<CleanReport, StorageError> {
        storage::clean_storage(grace_minutes)
    }
}

/// A started worker's channels and join handle.
struct Worker {
    command_tx: Sender<MemoryCommand>,
    event_rx: Receiver<MemoryEvent>,
    thread: JoinHandle<()>,
}

/// Spawn the worker thread with a backend, returning its handles.
fn spawn_worker<B: Backend>(
    backend: B,
    on_event: Arc<dyn Fn() + Send + Sync>,
) -> Result<Worker, MemoryServiceError> {
    let (command_tx, command_rx) = mpsc::channel::<MemoryCommand>();
    let (event_tx, event_rx) = mpsc::sync_channel::<MemoryEvent>(EVENT_QUEUE_CAPACITY);
    let thread = thread::Builder::new()
        .name(String::from("openotch-memory"))
        .spawn(move || run(&command_rx, &event_tx, &on_event, backend))
        .map_err(|_| MemoryServiceError::Spawn)?;
    Ok(Worker {
        command_tx,
        event_rx,
        thread,
    })
}

/// Block on the command channel until it closes, handling one command at a time.
fn run<B: Backend>(
    commands: &Receiver<MemoryCommand>,
    events: &SyncSender<MemoryEvent>,
    on_event: &Arc<dyn Fn() + Send + Sync>,
    mut backend: B,
) {
    while let Ok(command) = commands.recv() {
        if !handle(command, &mut backend, events, on_event) {
            break;
        }
    }
}

/// Handle one command, returning `false` once the event channel is closed.
fn handle<B: Backend>(
    command: MemoryCommand,
    backend: &mut B,
    events: &SyncSender<MemoryEvent>,
    on_event: &Arc<dyn Fn() + Send + Sync>,
) -> bool {
    let operation = MemoryOperation::from_command(command);
    match command {
        MemoryCommand::Refresh => refresh(backend, events, on_event),
        MemoryCommand::Trim => {
            let report = match backend.trim_processes(false) {
                Ok(report) => report,
                Err(error) => {
                    return emit_failed(events, on_event, operation, &error.to_string());
                }
            };
            backend.trim_self();
            if !emit(events, on_event, MemoryEvent::Trimmed(report)) {
                return false;
            }
            refresh(backend, events, on_event)
        }
        MemoryCommand::DeepClean => {
            let report = backend.deep_clean();
            if !emit(events, on_event, MemoryEvent::DeepCleaned(report)) {
                return false;
            }
            refresh(backend, events, on_event)
        }
        MemoryCommand::ScanStorage => match backend.scan_storage() {
            Ok(report) => emit(events, on_event, MemoryEvent::Storage(report)),
            Err(error) => emit_failed(events, on_event, operation, &error.to_string()),
        },
        MemoryCommand::CleanStorage => {
            let report = match backend.clean_storage(CLEAN_GRACE_MINUTES) {
                Ok(report) => report,
                Err(error) => {
                    return emit_failed(events, on_event, operation, &error.to_string());
                }
            };
            if !emit(events, on_event, MemoryEvent::StorageCleaned(report)) {
                return false;
            }
            match backend.scan_storage() {
                Ok(report) => emit(events, on_event, MemoryEvent::Storage(report)),
                // Best effort: the clean report already reached the UI, so a
                // failed follow-up scan leaves the card to the user's next Scan.
                Err(_) => true,
            }
        }
    }
}

/// Read memory status and the top processes, sending both events.
fn refresh<B: Backend>(
    backend: &mut B,
    events: &SyncSender<MemoryEvent>,
    on_event: &Arc<dyn Fn() + Send + Sync>,
) -> bool {
    match backend.status() {
        Ok(status) => {
            if !emit(events, on_event, MemoryEvent::Status(status)) {
                return false;
            }
        }
        Err(error) => {
            return emit_failed(
                events,
                on_event,
                MemoryOperation::Refresh,
                &error.to_string(),
            );
        }
    }
    match backend.top_processes(TOP_PROCESS_LIMIT) {
        Ok(processes) => emit(events, on_event, MemoryEvent::Processes(processes)),
        Err(error) => emit_failed(
            events,
            on_event,
            MemoryOperation::Refresh,
            &error.to_string(),
        ),
    }
}

/// Queue one event and wake the UI; `false` means the UI channel closed.
fn emit(
    events: &SyncSender<MemoryEvent>,
    on_event: &Arc<dyn Fn() + Send + Sync>,
    event: MemoryEvent,
) -> bool {
    if events.send(event).is_err() {
        return false;
    }
    on_event();
    true
}

/// Queue one failed-command event and wake the UI.
fn emit_failed(
    events: &SyncSender<MemoryEvent>,
    on_event: &Arc<dyn Fn() + Send + Sync>,
    operation: MemoryOperation,
    message: &str,
) -> bool {
    emit(
        events,
        on_event,
        MemoryEvent::Failed {
            operation,
            message: String::from(message),
        },
    )
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use super::*;

    /// What the fake backend did, shared with the test after the thread runs.
    #[derive(Default)]
    struct Calls {
        trim_include_deep: Vec<bool>,
        self_trims: usize,
        deep_cleans: usize,
        clean_grace: Vec<u64>,
    }

    struct FakeBackend {
        calls: Arc<Mutex<Calls>>,
        fail_status: bool,
    }

    impl FakeBackend {
        fn new() -> (Self, Arc<Mutex<Calls>>) {
            let calls = Arc::new(Mutex::new(Calls::default()));
            (
                Self {
                    calls: Arc::clone(&calls),
                    fail_status: false,
                },
                calls,
            )
        }
    }

    impl Backend for FakeBackend {
        fn status(&mut self) -> Result<MemoryStatus, MemoryError> {
            if self.fail_status {
                return Err(MemoryError::Unsupported);
            }
            Ok(MemoryStatus {
                total_bytes: 16 * 1024 * 1024 * 1024,
                available_bytes: 6 * 1024 * 1024 * 1024,
                used_bytes: 10 * 1024 * 1024 * 1024,
                load_percent: 63,
            })
        }

        fn top_processes(&mut self, _limit: usize) -> Result<Vec<ProcessMemory>, MemoryError> {
            Ok(vec![ProcessMemory {
                pid: 42,
                name: String::from("app.exe"),
                working_set_bytes: 512 * 1024 * 1024,
            }])
        }

        fn trim_processes(&mut self, include_deep: bool) -> Result<TrimReport, MemoryError> {
            self.calls
                .lock()
                .expect("fake calls lock")
                .trim_include_deep
                .push(include_deep);
            Ok(TrimReport {
                processes: 3,
                processes_failed: 1,
                deep: DeepCleanReport::default(),
                freed_estimate_bytes: 128 * 1024 * 1024,
            })
        }

        fn trim_self(&mut self) {
            self.calls.lock().expect("fake calls lock").self_trims += 1;
        }

        fn deep_clean(&mut self) -> DeepCleanReport {
            self.calls.lock().expect("fake calls lock").deep_cleans += 1;
            DeepCleanReport {
                elevated: false,
                steps: Vec::new(),
            }
        }

        fn scan_storage(&mut self) -> Result<StorageReport, StorageError> {
            Ok(StorageReport {
                reclaimable_bytes: 1024 * 1024,
                files: 2,
                targets: Vec::new(),
            })
        }

        fn clean_storage(&mut self, grace_minutes: u64) -> Result<CleanReport, StorageError> {
            self.calls
                .lock()
                .expect("fake calls lock")
                .clean_grace
                .push(grace_minutes);
            Ok(CleanReport {
                deleted_files: 2,
                skipped_locked: 0,
                skipped_recent: 1,
                freed_bytes: 1024 * 1024,
            })
        }
    }

    struct Fake {
        worker: Worker,
        calls: Arc<Mutex<Calls>>,
        wakes: Arc<AtomicUsize>,
    }

    fn start_fake() -> Fake {
        let (backend, calls) = FakeBackend::new();
        let wakes = Arc::new(AtomicUsize::new(0));
        let wake_counter = Arc::clone(&wakes);
        let on_event: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            wake_counter.fetch_add(1, Ordering::SeqCst);
        });
        Fake {
            worker: spawn_worker(backend, on_event).expect("fake worker spawns"),
            calls,
            wakes,
        }
    }

    fn next(events: &Receiver<MemoryEvent>) -> MemoryEvent {
        events
            .recv_timeout(Duration::from_secs(2))
            .expect("worker event arrives")
    }

    #[test]
    fn refresh_sends_status_and_processes_and_wakes() {
        let Fake { worker, wakes, .. } = start_fake();
        let Worker {
            command_tx: commands,
            event_rx: events,
            thread,
        } = worker;
        commands.send(MemoryCommand::Refresh).expect("send refresh");
        assert!(matches!(next(&events), MemoryEvent::Status(status) if status.load_percent == 63));
        match next(&events) {
            MemoryEvent::Processes(rows) => {
                assert_eq!(rows.len(), 1);
                assert_eq!(rows[0].name, "app.exe");
            }
            other => panic!("expected processes, got {other:?}"),
        }
        assert_eq!(wakes.load(Ordering::SeqCst), 2, "one wake per event");
        drop(commands);
        thread.join().expect("worker exits when commands drop");
    }

    #[test]
    fn trim_uses_user_trim_then_self_trim_and_refreshes() {
        let Fake { worker, calls, .. } = start_fake();
        let Worker {
            command_tx: commands,
            event_rx: events,
            thread,
        } = worker;
        commands.send(MemoryCommand::Trim).expect("send trim");
        assert!(matches!(next(&events), MemoryEvent::Trimmed(_)));
        assert!(matches!(next(&events), MemoryEvent::Status(_)));
        assert!(matches!(next(&events), MemoryEvent::Processes(_)));
        let calls = calls.lock().expect("fake calls lock");
        assert_eq!(calls.trim_include_deep, vec![false]);
        assert_eq!(calls.self_trims, 1);
        drop(calls);
        drop(commands);
        thread.join().expect("worker exits when commands drop");
    }

    #[test]
    fn deep_clean_runs_once_and_refreshes_without_trimming_processes() {
        let Fake { worker, calls, .. } = start_fake();
        let Worker {
            command_tx: commands,
            event_rx: events,
            thread,
        } = worker;
        commands
            .send(MemoryCommand::DeepClean)
            .expect("send deep clean");
        match next(&events) {
            MemoryEvent::DeepCleaned(report) => assert!(!report.elevated),
            other => panic!("expected deep clean report, got {other:?}"),
        }
        assert!(matches!(next(&events), MemoryEvent::Status(_)));
        assert!(matches!(next(&events), MemoryEvent::Processes(_)));
        let calls = calls.lock().expect("fake calls lock");
        assert_eq!(calls.deep_cleans, 1);
        assert!(
            calls.trim_include_deep.is_empty(),
            "deep clean never trims processes"
        );
        assert_eq!(calls.self_trims, 0);
        drop(calls);
        drop(commands);
        thread.join().expect("worker exits when commands drop");
    }

    #[test]
    fn storage_commands_scan_clean_with_grace_and_rescan() {
        let Fake { worker, calls, .. } = start_fake();
        let Worker {
            command_tx: commands,
            event_rx: events,
            thread,
        } = worker;
        commands
            .send(MemoryCommand::ScanStorage)
            .expect("send scan");
        match next(&events) {
            MemoryEvent::Storage(report) => assert_eq!(report.files, 2),
            other => panic!("expected storage report, got {other:?}"),
        }
        commands
            .send(MemoryCommand::CleanStorage)
            .expect("send clean");
        match next(&events) {
            MemoryEvent::StorageCleaned(report) => assert_eq!(report.deleted_files, 2),
            other => panic!("expected clean report, got {other:?}"),
        }
        assert!(matches!(next(&events), MemoryEvent::Storage(_)));
        assert_eq!(
            calls.lock().expect("fake calls lock").clean_grace,
            vec![CLEAN_GRACE_MINUTES]
        );
        drop(commands);
        thread.join().expect("worker exits when commands drop");
    }

    #[test]
    fn failures_send_the_operation_and_reason() {
        let (backend, _calls) = FakeBackend::new();
        let backend = FakeBackend {
            fail_status: true,
            ..backend
        };
        let Worker {
            command_tx: commands,
            event_rx: events,
            thread,
        } = spawn_worker(backend, Arc::new(|| {}) as Arc<dyn Fn() + Send + Sync>)
            .expect("fake worker spawns");
        commands.send(MemoryCommand::Refresh).expect("send refresh");
        match next(&events) {
            MemoryEvent::Failed { operation, message } => {
                assert_eq!(operation, MemoryOperation::Refresh);
                assert!(message.contains("Windows"), "reason: {message}");
            }
            other => panic!("expected failure, got {other:?}"),
        }
        drop(commands);
        thread.join().expect("worker exits when commands drop");
    }

    #[test]
    fn worker_exits_when_the_event_receiver_is_dropped() {
        let Fake { worker, .. } = start_fake();
        let Worker {
            command_tx: commands,
            event_rx: events,
            thread,
        } = worker;
        drop(events);
        commands.send(MemoryCommand::Refresh).expect("send refresh");
        // The first send fails because the bounded event receiver is gone.
        thread
            .join()
            .expect("worker stops on a closed event channel");
        assert!(commands.send(MemoryCommand::Refresh).is_err());
    }
}
