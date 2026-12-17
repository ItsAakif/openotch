//! Ethernet summary for the Quick Settings status strip.
//!
//! One worker thread (`openotch-network`) blocks on the command channel and
//! answers each `Refresh` with one snapshot. Production enumerates Ethernet
//! adapters through `GetAdaptersAddresses` on that worker only; tests use the
//! fake backend seam and never query a real adapter. A refresh queued while a
//! read is in flight makes the running answer stale: the worker drops it and
//! reads again so only the latest request is reported. The worker never polls
//! on its own and exits when the command channel closes.
#![allow(unsafe_code)]

use std::fmt;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

use windows_sys::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, ERROR_SUCCESS};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST, GetAdaptersAddresses,
    IF_TYPE_ETHERNET_CSMACD, IP_ADAPTER_ADDRESSES_LH,
};
use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;

/// Longest adapter display name kept from the OS, in characters.
const MAX_ADAPTER_NAME_CHARS: usize = 64;
/// Address-family value meaning "every family" (`AF_UNSPEC`).
const AF_UNSPEC_FAMILY: u32 = 0;
/// The sizing call and up to this many retries cover a growing adapter list.
const MAX_ADAPTER_READ_ATTEMPTS: usize = 4;
/// Fallback name when Windows returns a connected adapter without a name.
const FALLBACK_ADAPTER_NAME: &str = "Ethernet";

/// One observable Ethernet state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum EthernetState {
    /// An Ethernet adapter is connected and reports its friendly name.
    Connected {
        /// The adapter's sanitized display name.
        name: String,
    },
    /// No Ethernet adapter is connected.
    NotConnected,
    /// Windows could not report the adapter list; `reason` names the failure.
    #[default]
    Unavailable,
}

/// An immutable summary of the machine's Ethernet connection.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NetworkSnapshot {
    /// The current Ethernet state.
    pub ethernet: EthernetState,
    /// Why the adapter list could not be read, when it could not.
    pub reason: Option<String>,
}

impl NetworkSnapshot {
    /// The honest silent "nothing read yet" snapshot.
    #[must_use]
    pub fn empty() -> Self {
        Self::default()
    }

    /// A connected snapshot with the adapter's display name.
    #[must_use]
    pub fn connected(name: impl Into<String>) -> Self {
        Self {
            ethernet: EthernetState::Connected { name: name.into() },
            reason: None,
        }
    }

    /// A snapshot for a machine with no connected Ethernet adapter.
    #[must_use]
    pub fn not_connected() -> Self {
        Self {
            ethernet: EthernetState::NotConnected,
            reason: None,
        }
    }

    /// An unavailable snapshot carrying the human-readable failure reason.
    #[must_use]
    pub fn unavailable_reason(reason: impl Into<String>) -> Self {
        Self {
            ethernet: EthernetState::Unavailable,
            reason: Some(reason.into()),
        }
    }
}

/// A request handled by the network worker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkCommand {
    /// Re-read the Ethernet adapter summary and send a snapshot.
    Refresh,
}

/// Why the network worker could not start or read the adapter list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NetworkError {
    /// The worker thread could not be spawned.
    Spawn,
    /// An adapter read failed.
    Runtime(String),
}

impl fmt::Display for NetworkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn => f.write_str("network worker thread could not start"),
            Self::Runtime(reason) => write!(f, "network adapter unavailable: {reason}"),
        }
    }
}

impl std::error::Error for NetworkError {}

/// Starts the Ethernet summary worker.
#[derive(Clone, Copy, Debug, Default)]
pub struct NetworkService;

impl NetworkService {
    /// Start the worker thread and return its command and snapshot channels.
    ///
    /// The snapshot channel receives one message per accepted `Refresh`,
    /// including an unavailable snapshot with its reason when Windows refuses.
    /// The worker stops when the command sender is dropped.
    ///
    /// # Errors
    ///
    /// Returns [`NetworkError::Spawn`] when the worker thread cannot be created.
    pub fn start() -> Result<(Sender<NetworkCommand>, Receiver<NetworkSnapshot>), NetworkError> {
        let (command_tx, command_rx) = mpsc::channel();
        let (snapshot_tx, snapshot_rx) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name(String::from("openotch-network"))
            .spawn(move || run_worker(command_rx, snapshot_tx, RealBackend));
        if spawned.is_err() {
            return Err(NetworkError::Spawn);
        }
        // The join handle is dropped on purpose: the worker owns its adapter
        // reads for the process lifetime and is stopped by dropping the
        // command sender.
        Ok((command_tx, snapshot_rx))
    }
}

/// The test seam: production reads Win32 adapters, tests use a fake.
trait NetworkBackend: Send {
    /// Read one Ethernet summary or return a human-readable failure reason.
    fn read(&mut self) -> Result<NetworkSnapshot, String>;
}

/// The production backend reading `GetAdaptersAddresses` on the worker thread.
struct RealBackend;

impl NetworkBackend for RealBackend {
    fn read(&mut self) -> Result<NetworkSnapshot, String> {
        read_ethernet()
    }
}

/// The worker loop: one read per request, dropping stale in-flight answers.
fn run_worker<B: NetworkBackend>(
    commands: Receiver<NetworkCommand>,
    snapshots: Sender<NetworkSnapshot>,
    mut backend: B,
) {
    let mut pending = false;
    loop {
        if !pending {
            match commands.recv() {
                Ok(NetworkCommand::Refresh) => {}
                Err(_) => break,
            }
        }
        pending = false;
        let result = backend.read();
        // A refresh queued while the read ran supersedes this answer. Drop the
        // stale result and read again for the request already taken off the queue.
        match commands.try_recv() {
            Ok(NetworkCommand::Refresh) => {
                pending = true;
                continue;
            }
            Err(TryRecvError::Disconnected) => {
                let snapshot = match result {
                    Ok(snapshot) => snapshot,
                    Err(reason) => NetworkSnapshot::unavailable_reason(reason),
                };
                let _ = snapshots.send(snapshot);
                break;
            }
            Err(TryRecvError::Empty) => {}
        }
        let snapshot = match result {
            Ok(snapshot) => snapshot,
            Err(reason) => NetworkSnapshot::unavailable_reason(reason),
        };
        if snapshots.send(snapshot).is_err() {
            break;
        }
    }
}

/// One adapter summary decoupled from the OS structure for pure tests.
#[derive(Clone, Debug, PartialEq, Eq)]
struct AdapterInfo {
    /// Windows `IfType` value.
    kind: u32,
    /// Whether the adapter's operational status is up.
    up: bool,
    /// The raw friendly name reported by Windows.
    name: String,
}

/// Choose the Ethernet state from the reported adapter summaries.
fn summarize_adapters(adapters: &[AdapterInfo]) -> NetworkSnapshot {
    for adapter in adapters {
        if adapter.kind != IF_TYPE_ETHERNET_CSMACD || !adapter.up {
            continue;
        }
        let name = sanitize_name(&adapter.name);
        let name = if name.is_empty() {
            String::from(FALLBACK_ADAPTER_NAME)
        } else {
            name
        };
        return NetworkSnapshot::connected(name);
    }
    NetworkSnapshot::not_connected()
}

/// Keep a bounded, control-free adapter name for display.
fn sanitize_name(raw: &str) -> String {
    raw.chars()
        .filter(|ch| !ch.is_control())
        .take(MAX_ADAPTER_NAME_CHARS)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// Read the machine's Ethernet adapters through `GetAdaptersAddresses`.
fn read_ethernet() -> Result<NetworkSnapshot, String> {
    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size: u32 = 0;
    // SAFETY: the sizing call passes a null buffer with a valid size pointer;
    // `GetAdaptersAddresses` writes only the required byte count.
    let mut result = unsafe {
        GetAdaptersAddresses(
            AF_UNSPEC_FAMILY,
            flags,
            std::ptr::null(),
            std::ptr::null_mut(),
            &mut size,
        )
    };
    if result != ERROR_BUFFER_OVERFLOW && result != ERROR_SUCCESS {
        return Err(adapter_error(result));
    }
    for _ in 0..MAX_ADAPTER_READ_ATTEMPTS {
        if size == 0 {
            return Ok(NetworkSnapshot::not_connected());
        }
        // `u64` storage keeps the buffer 8-byte aligned for the adapter linked
        // list, whose first field is a 64-bit union.
        let words = (size as usize).div_ceil(8);
        let mut buffer = vec![0u64; words];
        let list = buffer.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        // SAFETY: `list` points to a writable buffer of `size` bytes and `size`
        // carries that length; the API writes at most `size` bytes.
        result = unsafe {
            GetAdaptersAddresses(AF_UNSPEC_FAMILY, flags, std::ptr::null(), list, &mut size)
        };
        if result == ERROR_SUCCESS {
            let mut adapters = Vec::new();
            let mut current: *const IP_ADAPTER_ADDRESSES_LH = list;
            while !current.is_null() {
                // SAFETY: on success `GetAdaptersAddresses` wrote a linked list
                // of nodes inside `buffer`; each node stays alive because
                // `buffer` is not mutated until the list is consumed.
                let node = unsafe { &*current };
                let name = friendly_name(node.FriendlyName);
                adapters.push(AdapterInfo {
                    kind: node.IfType,
                    up: node.OperStatus == IfOperStatusUp,
                    name,
                });
                current = node.Next;
            }
            return Ok(summarize_adapters(&adapters));
        }
        if result != ERROR_BUFFER_OVERFLOW {
            return Err(adapter_error(result));
        }
    }
    Err(String::from(
        "Windows kept growing the Ethernet adapter list",
    ))
}

/// Decode one null-terminated `FriendlyName` pointer, or return an empty name.
fn friendly_name(pointer: *const u16) -> String {
    if pointer.is_null() {
        return String::new();
    }
    // SAFETY: `FriendlyName` is a null-terminated UTF-16 string owned by the
    // adapter node and valid until the adapter buffer is dropped.
    let name = unsafe { windows::core::PWSTR(pointer.cast_mut()).to_string() };
    name.unwrap_or_default()
}

/// Map a Win32 adapter error code to a user-facing reason sentence.
fn adapter_error(code: u32) -> String {
    let error = std::io::Error::from_raw_os_error(code as i32);
    format!("Windows could not read Ethernet adapters: {error}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    struct FakeBackend {
        reads: std::collections::VecDeque<Result<NetworkSnapshot, String>>,
        queued_commands: Option<Sender<NetworkCommand>>,
    }

    impl NetworkBackend for FakeBackend {
        fn read(&mut self) -> Result<NetworkSnapshot, String> {
            if let Some(sender) = self.queued_commands.take() {
                // Simulate a user refresh arriving while this read is in flight.
                let _ = sender.send(NetworkCommand::Refresh);
            }
            self.reads
                .pop_front()
                .unwrap_or_else(|| Err(String::from("no fake read queued")))
        }
    }

    fn spawn_fake_worker(
        reads: Vec<Result<NetworkSnapshot, String>>,
        queued_commands: Option<Sender<NetworkCommand>>,
    ) -> (
        Sender<NetworkCommand>,
        Receiver<NetworkSnapshot>,
        std::thread::JoinHandle<()>,
    ) {
        let (command_tx, command_rx) = mpsc::channel();
        let (snapshot_tx, snapshot_rx) = mpsc::channel();
        let backend = FakeBackend {
            reads: reads.into(),
            queued_commands,
        };
        let handle = std::thread::spawn(move || {
            run_worker(command_rx, snapshot_tx, backend);
        });
        (command_tx, snapshot_rx, handle)
    }

    #[test]
    fn fake_backend_reports_connected_not_connected_and_unavailable() {
        assert_eq!(
            summarize_adapters(&[AdapterInfo {
                kind: IF_TYPE_ETHERNET_CSMACD,
                up: true,
                name: String::from("  Ethernet 2 \u{0007}"),
            }]),
            NetworkSnapshot::connected("Ethernet 2")
        );
        assert_eq!(
            summarize_adapters(&[AdapterInfo {
                kind: IF_TYPE_ETHERNET_CSMACD,
                up: false,
                name: String::from("Ethernet"),
            }]),
            NetworkSnapshot::not_connected()
        );
        assert_eq!(
            summarize_adapters(&[]),
            NetworkSnapshot::not_connected(),
            "a machine with no Ethernet adapter is not connected, not unavailable"
        );
        assert_eq!(
            summarize_adapters(&[AdapterInfo {
                kind: IF_TYPE_ETHERNET_CSMACD,
                up: true,
                name: String::from("   "),
            }]),
            NetworkSnapshot::connected(FALLBACK_ADAPTER_NAME)
        );
        assert_eq!(
            sanitize_name(&format!("{}\u{0001}", "a".repeat(80))).len(),
            MAX_ADAPTER_NAME_CHARS
        );
    }

    #[test]
    fn worker_answers_one_snapshot_per_refresh_including_unavailable() {
        let snapshots = [
            Ok(NetworkSnapshot::connected("Ethernet")),
            Ok(NetworkSnapshot::not_connected()),
            Err(String::from("access denied")),
        ];
        for expected in snapshots {
            let (tx, rx, handle) = spawn_fake_worker(vec![expected.clone()], None);
            tx.send(NetworkCommand::Refresh).expect("queue refresh");
            let want = expected.unwrap_or_else(NetworkSnapshot::unavailable_reason);
            assert_eq!(
                rx.recv_timeout(Duration::from_secs(2)).expect("snapshot"),
                want
            );
            drop(tx);
            handle.join().expect("worker stops on channel close");
        }
    }

    #[test]
    fn worker_drops_a_stale_response_superseded_by_a_queued_refresh() {
        let stale = NetworkSnapshot::connected("Stale Adapter");
        let fresh = NetworkSnapshot::not_connected();
        let (command_tx, command_rx) = mpsc::channel();
        let (snapshot_tx, snapshot_rx) = mpsc::channel();
        let backend = FakeBackend {
            reads: [Ok(stale), Ok(fresh.clone())].into(),
            queued_commands: Some(command_tx.clone()),
        };
        let handle = std::thread::spawn(move || run_worker(command_rx, snapshot_tx, backend));
        command_tx
            .send(NetworkCommand::Refresh)
            .expect("queue refresh");
        assert_eq!(
            snapshot_rx
                .recv_timeout(Duration::from_secs(2))
                .expect("fresh snapshot"),
            fresh,
            "the stale in-flight answer is dropped and only the queued read answers"
        );
        assert!(
            snapshot_rx.try_recv().is_err(),
            "the stale answer never reaches the shell"
        );
        drop(command_tx);
        handle.join().expect("worker stops on channel close");
    }

    #[test]
    fn error_display_and_worker_stop_cleanly_when_answers_are_closed() {
        assert!(NetworkError::Spawn.to_string().contains("network"));
        assert!(
            NetworkError::Runtime(String::from("denied"))
                .to_string()
                .contains("denied")
        );
        let (tx, rx, handle) =
            spawn_fake_worker(vec![Ok(NetworkSnapshot::connected("Ethernet"))], None);
        drop(rx);
        tx.send(NetworkCommand::Refresh)
            .expect("worker still running");
        drop(tx);
        handle
            .join()
            .expect("closed snapshot channel stops the worker");
    }
}
