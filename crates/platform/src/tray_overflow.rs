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

mod real;

use real::RealTrayProbe;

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

/// A request handled by the tray-overflow worker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrayOverflowCommand {
    /// Probe the stock notification overflow once.
    Refresh,
    /// Invoke the tray icon minted with `id` by the latest snapshot.
    Invoke {
        /// The opaque id from the latest snapshot.
        id: u64,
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
}

/// A deterministic fake probe for worker and shell tests.
#[derive(Debug, Default)]
pub struct FakeTrayProbe {
    probes: VecDeque<Result<Vec<TrayIcon>, String>>,
    invokes: VecDeque<Result<(), String>>,
    probe_calls: usize,
    invoke_calls: Vec<u64>,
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
    let mut pending: Option<TrayOverflowCommand> = None;
    let mut latest_generation: u64 = 0;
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
                let stale = match commands.try_recv() {
                    Ok(next) => {
                        latest_generation = latest_generation.wrapping_add(1);
                        pending = Some(next);
                        !is_current(generation, latest_generation)
                    }
                    Err(TryRecvError::Empty) => !is_current(generation, latest_generation),
                    Err(TryRecvError::Disconnected) => {
                        let _ = events.send(TrayOverflowEvent::Snapshot(snapshot));
                        break;
                    }
                };
                if stale {
                    continue;
                }
                last_ids = snapshot_ids(&snapshot);
                if events.send(TrayOverflowEvent::Snapshot(snapshot)).is_err() {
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
        }
    }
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
mod tests {
    use super::*;
    use std::sync::mpsc::Sender;
    use std::thread::JoinHandle;
    use std::time::Duration;

    fn item(id: u64, name: &str) -> TrayIcon {
        TrayIcon {
            id,
            name: String::from(name),
            tooltip: None,
            icon: None,
        }
    }

    fn icon(width: u32, height: u32, bytes: usize) -> TrayIconImage {
        TrayIconImage {
            width,
            height,
            rgba: vec![0; bytes],
        }
    }

    fn spawn_worker<P: TrayProbe + Send + 'static>(
        probe: P,
    ) -> (
        Sender<TrayOverflowCommand>,
        Receiver<TrayOverflowEvent>,
        JoinHandle<()>,
    ) {
        let (command_tx, command_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();
        let handle = std::thread::spawn(move || {
            run_worker(command_rx, event_tx, probe);
        });
        (command_tx, event_rx, handle)
    }

    fn next_event(rx: &Receiver<TrayOverflowEvent>) -> TrayOverflowEvent {
        rx.recv_timeout(Duration::from_secs(2))
            .expect("worker event")
    }

    #[test]
    fn sanitize_text_strips_controls_trims_and_bounds() {
        assert_eq!(
            sanitize_text("  Docker\u{0007} Desktop  ", 64),
            "Docker Desktop"
        );
        assert_eq!(sanitize_text("\n\t ", 64), "");
        let long = format!("{}x", "a".repeat(80));
        assert_eq!(sanitize_text(&long, 10), "aaaaaaaaaa");
    }

    #[test]
    fn sanitized_snapshot_caps_items_and_bounds_icons_and_names() {
        let mut rows = vec![
            TrayIcon {
                id: 0,
                name: String::from("zero id"),
                tooltip: None,
                icon: None,
            },
            TrayIcon {
                id: 7,
                name: String::from("  USB\u{0007} eject  "),
                tooltip: Some(String::from("  Safely remove\u{0001} hardware  ")),
                icon: Some(icon(4, 4, 64)),
            },
            TrayIcon {
                id: 7,
                name: String::from("duplicate id"),
                tooltip: None,
                icon: None,
            },
            TrayIcon {
                id: 8,
                name: String::from("  \u{0002}  "),
                tooltip: Some(String::from("   ")),
                icon: Some(icon(65, 8, 65 * 8 * 4)),
            },
            TrayIcon {
                id: 9,
                name: String::from("Bad bytes"),
                tooltip: None,
                icon: Some(icon(4, 4, 10)),
            },
        ];
        for index in 0..40u64 {
            rows.push(item(100 + index, &format!("Tray {index}")));
        }
        let snapshot = sanitize_ready(rows);
        assert!(snapshot.is_ready());
        assert_eq!(snapshot.items.len(), MAX_TRAY_OVERFLOW_ITEMS);
        assert_eq!(snapshot.items[0].id, 7);
        assert_eq!(snapshot.items[0].name, "USB eject");
        assert_eq!(
            snapshot.items[0].tooltip.as_deref(),
            Some("Safely remove hardware")
        );
        assert_eq!(
            snapshot.items[0].icon.as_ref().map(|icon| icon.width),
            Some(4)
        );
        assert_eq!(snapshot.items[1].id, 8);
        assert_eq!(snapshot.items[1].name, UNNAMED_ICON);
        assert_eq!(snapshot.items[1].tooltip, None);
        assert_eq!(snapshot.items[1].icon, None);
        assert_eq!(snapshot.items[2].id, 9);
        assert_eq!(snapshot.items[2].icon, None);
        assert!(snapshot.items.iter().all(|item| item.id != 0));
        let unique: std::collections::BTreeSet<u64> =
            snapshot.items.iter().map(|item| item.id).collect();
        assert_eq!(
            unique.len(),
            snapshot.items.len(),
            "duplicate ids are dropped"
        );
    }

    #[test]
    fn probe_ready_empty_and_unavailable_flow_through_the_fake_probe() {
        let mut fake = FakeTrayProbe::new();
        fake.push_probe(Ok(vec![item(7, "Docker")]));
        fake.push_probe(Ok(Vec::new()));
        fake.push_probe(Err(String::from("\n")));
        let (tx, rx) = TrayOverflowService::start_with_probe(fake).expect("worker starts");
        tx.send(TrayOverflowCommand::Refresh)
            .expect("queue refresh");
        let ready = next_event(&rx);
        assert_eq!(
            ready,
            TrayOverflowEvent::Snapshot(TrayOverflowSnapshot::ready(vec![item(7, "Docker")]))
        );
        tx.send(TrayOverflowCommand::Refresh)
            .expect("queue refresh");
        assert_eq!(
            next_event(&rx),
            TrayOverflowEvent::Snapshot(TrayOverflowSnapshot::ready(Vec::new()))
        );
        tx.send(TrayOverflowCommand::Refresh)
            .expect("queue refresh");
        assert_eq!(
            next_event(&rx),
            TrayOverflowEvent::Snapshot(TrayOverflowSnapshot::unavailable(GENERIC_UNAVAILABLE)),
            "an empty failure reason falls back to the honest sentence"
        );
        drop(tx);
    }

    #[test]
    fn foreign_shell_reason_is_an_honest_unavailable_snapshot() {
        let fake = {
            let mut fake = FakeTrayProbe::new();
            fake.push_probe(Err(String::from(FOREIGN_SHELL_REASON)));
            fake
        };
        let (tx, rx, handle) = spawn_worker(fake);
        tx.send(TrayOverflowCommand::Refresh)
            .expect("queue refresh");
        assert_eq!(
            next_event(&rx),
            TrayOverflowEvent::Snapshot(TrayOverflowSnapshot::unavailable(FOREIGN_SHELL_REASON))
        );
        drop(tx);
        handle.join().expect("worker stops on channel close");
        assert_eq!(
            FOREIGN_SHELL_REASON,
            "The notification area is managed by another shell"
        );
        assert!(is_explorer_image(r"C:\Windows\explorer.exe"));
        assert!(is_explorer_image(r"c:\windows\EXPLORER.EXE"));
        assert!(!is_explorer_image(
            r"C:\Program Files\rustyfiles\rustyfiles.exe"
        ));
        assert!(!is_explorer_image(""));
    }

    #[test]
    fn invoke_validates_ids_minted_by_the_last_snapshot_and_reports_failures() {
        let mut fake = FakeTrayProbe::new();
        fake.push_probe(Ok(vec![item(41, "USB eject"), item(42, "Docker")]));
        fake.push_invoke(Ok(()));
        fake.push_invoke(Err(String::from("Access denied")));
        fake.push_probe(Err(String::from(FOREIGN_SHELL_REASON)));
        let (tx, rx, handle) = spawn_worker(fake);
        tx.send(TrayOverflowCommand::Refresh)
            .expect("queue refresh");
        assert!(
            matches!(next_event(&rx), TrayOverflowEvent::Snapshot(snapshot) if snapshot.items.len() == 2)
        );

        tx.send(TrayOverflowCommand::Invoke { id: 999 })
            .expect("queue invalid invoke");
        assert_eq!(
            next_event(&rx),
            TrayOverflowEvent::InvokeResult {
                id: 999,
                result: Err(String::from("That tray icon is no longer available")),
            },
            "an unknown id is rejected before touching the probe"
        );

        tx.send(TrayOverflowCommand::Invoke { id: 41 })
            .expect("queue invoke");
        assert_eq!(
            next_event(&rx),
            TrayOverflowEvent::InvokeResult {
                id: 41,
                result: Ok(()),
            }
        );

        tx.send(TrayOverflowCommand::Invoke { id: 42 })
            .expect("queue invoke");
        assert_eq!(
            next_event(&rx),
            TrayOverflowEvent::InvokeResult {
                id: 42,
                result: Err(String::from("Access denied")),
            }
        );

        tx.send(TrayOverflowCommand::Refresh)
            .expect("queue refresh");
        assert_eq!(
            next_event(&rx),
            TrayOverflowEvent::Snapshot(TrayOverflowSnapshot::unavailable(FOREIGN_SHELL_REASON))
        );
        tx.send(TrayOverflowCommand::Invoke { id: 41 })
            .expect("queue stale invoke");
        assert_eq!(
            next_event(&rx),
            TrayOverflowEvent::InvokeResult {
                id: 41,
                result: Err(String::from("That tray icon is no longer available")),
            },
            "ids from an older snapshot are stale after an unavailable snapshot"
        );
        tx.send(TrayOverflowCommand::Shutdown).expect("shutdown");
        handle.join().expect("worker exits on shutdown");
        assert!(tx.send(TrayOverflowCommand::Refresh).is_err());
    }

    #[test]
    fn fake_probe_records_calls_and_missing_answers_fail_honestly() {
        let fake = {
            let mut fake = FakeTrayProbe::new();
            fake.push_probe(Ok(vec![item(5, "Background sync")]));
            fake.push_invoke(Ok(()));
            fake
        };
        let (tx, rx, handle) = spawn_worker(fake);
        tx.send(TrayOverflowCommand::Refresh)
            .expect("queue refresh");
        assert!(matches!(next_event(&rx), TrayOverflowEvent::Snapshot(_)));
        tx.send(TrayOverflowCommand::Invoke { id: 5 })
            .expect("invoke");
        assert_eq!(
            next_event(&rx),
            TrayOverflowEvent::InvokeResult {
                id: 5,
                result: Ok(()),
            }
        );
        tx.send(TrayOverflowCommand::Invoke { id: 5 })
            .expect("invoke");
        assert_eq!(
            next_event(&rx),
            TrayOverflowEvent::InvokeResult {
                id: 5,
                result: Err(String::from("no fake tray invoke queued")),
            },
            "an invoke without a queued fake answer fails honestly"
        );
        tx.send(TrayOverflowCommand::Refresh)
            .expect("queue refresh");
        assert_eq!(
            next_event(&rx),
            TrayOverflowEvent::Snapshot(TrayOverflowSnapshot::unavailable(
                "no fake tray probe queued"
            )),
            "a fake with no queued reply fails honestly"
        );
        drop(tx);
        handle.join().expect("worker stops on channel close");
    }

    struct QueueingProbe {
        commands: Option<Sender<TrayOverflowCommand>>,
        calls: usize,
    }

    impl TrayProbe for QueueingProbe {
        fn probe(&mut self) -> Result<Vec<TrayIcon>, String> {
            self.calls += 1;
            if self.calls == 1 {
                // Simulate a newer refresh arriving while this probe runs.
                if let Some(commands) = self.commands.take() {
                    let _ = commands.send(TrayOverflowCommand::Refresh);
                }
                Ok(vec![item(1, "Stale")])
            } else {
                Ok(vec![item(2, "Fresh")])
            }
        }

        fn invoke(&mut self, _id: u64) -> Result<(), String> {
            Ok(())
        }
    }

    #[test]
    fn stale_refresh_generations_are_dropped() {
        let (commands, command_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();
        let probe = QueueingProbe {
            commands: Some(commands.clone()),
            calls: 0,
        };
        let handle = std::thread::spawn(move || {
            run_worker(command_rx, event_tx, probe);
        });
        commands
            .send(TrayOverflowCommand::Refresh)
            .expect("queue refresh");
        let event = next_event(&event_rx);
        let TrayOverflowEvent::Snapshot(snapshot) = event else {
            panic!("expected snapshot");
        };
        assert_eq!(snapshot.items.len(), 1);
        assert_eq!(
            snapshot.items[0].name, "Fresh",
            "the superseded snapshot is dropped"
        );
        assert!(
            event_rx.try_recv().is_err(),
            "only the newest generation reaches the shell"
        );
        assert!(!is_current(1, 2));
        assert!(is_current(2, 2));
        drop(commands);
        handle.join().expect("worker stops on channel close");
    }

    #[test]
    fn worker_shutdown_and_error_display_are_typed() {
        let (tx, rx, handle) = spawn_worker(FakeTrayProbe::new());
        tx.send(TrayOverflowCommand::Shutdown).expect("shutdown");
        handle.join().expect("worker exits on shutdown");
        assert!(rx.recv_timeout(Duration::from_millis(50)).is_err());
        assert_eq!(
            TrayOverflowError::Spawn.to_string(),
            "tray overflow worker thread could not start"
        );
    }

    #[test]
    fn probe_bounds_stay_within_the_contract() {
        use super::real::{PROBE_TIMEOUT_MS, UIA_TIMEOUT_MS};
        assert_eq!(MAX_TRAY_OVERFLOW_ITEMS, 32);
        assert_eq!(MAX_TRAY_ICON_SIDE, 64);
        const { assert!(PROBE_TIMEOUT_MS <= 2_000) };
        const { assert!(UIA_TIMEOUT_MS <= 2_000) };
        let valid = icon(64, 64, 64 * 64 * 4);
        assert!(valid.is_valid());
        assert!(!icon(64, 64, 1).is_valid());
        assert!(!icon(0, 1, 4).is_valid());
        assert!(!icon(65, 1, 65 * 4).is_valid());
    }
}
