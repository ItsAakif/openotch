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
    GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER,
    GAA_FLAG_SKIP_MULTICAST, GetAdaptersAddresses, GetIfEntry2, IF_TYPE_ETHERNET_CSMACD,
    IP_ADAPTER_ADDRESSES_LH, MIB_IF_ROW2,
};
use windows_sys::Win32::NetworkManagement::Ndis::{IfOperStatusUp, NET_LUID_LH};

/// Longest adapter display name kept from the OS, in characters.
const MAX_ADAPTER_NAME_CHARS: usize = 64;
/// Longest adapter description kept from the OS, in characters.
const MAX_ADAPTER_DESCRIPTION_CHARS: usize = 128;
/// Case-insensitive markers that identify a virtual adapter description.
const VIRTUAL_ADAPTER_MARKERS: &[&str] = &[
    "hyper-v",
    "vethernet",
    "virtual",
    "vmware",
    "virtualbox",
    "vbox",
    "tap-windows",
    "tap-win32",
    "openvpn",
    "wintun",
    "wireguard",
    "npcap",
    "loopback",
    "pseudo",
    "docker",
    "hamachi",
    "zerotier",
    "tailscale",
    "vpn",
    "bluetooth",
    "wi-fi direct",
];
/// `MIB_IF_ROW2.InterfaceAndOperStatusFlags` bit 0 is `HardwareInterface`.
///
/// The Windows SDK (`netioapi.h`) declares `BOOLEAN HardwareInterface : 1`
/// as the first bit of the flag byte; `windows-sys` exposes that byte as
/// `_bitfield`.
const MIB_IF_ROW2_HARDWARE_INTERFACE: u8 = 1 << 0;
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
    /// The raw driver description reported by Windows.
    description: String,
    /// Whether Windows marks the adapter as a hardware interface.
    hardware_interface: bool,
    /// Whether Windows reports at least one gateway address for the adapter.
    has_gateway: bool,
}

/// Choose the Ethernet state from the reported adapter summaries.
fn summarize_adapters(adapters: &[AdapterInfo]) -> NetworkSnapshot {
    for adapter in adapters {
        if adapter.kind != IF_TYPE_ETHERNET_CSMACD
            || !adapter.up
            || !adapter.hardware_interface
            || !adapter.has_gateway
        {
            continue;
        }
        let description = sanitize_description(&adapter.description);
        if is_virtual_description(&description) {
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
    sanitize_text(raw, MAX_ADAPTER_NAME_CHARS)
}

/// Keep a bounded, control-free adapter description for matching.
fn sanitize_description(raw: &str) -> String {
    sanitize_text(raw, MAX_ADAPTER_DESCRIPTION_CHARS)
}

/// Keep the control-free prefix of an OS adapter string up to `max_chars`.
fn sanitize_text(raw: &str, max_chars: usize) -> String {
    raw.chars()
        .filter(|ch| !ch.is_control())
        .take(max_chars)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// Whether an adapter description names a virtual, tunnel or loopback device.
fn is_virtual_description(description: &str) -> bool {
    let lower = description.to_ascii_lowercase();
    VIRTUAL_ADAPTER_MARKERS
        .iter()
        .any(|marker| lower.contains(marker))
}

/// Read the machine's Ethernet adapters through `GetAdaptersAddresses`.
fn read_ethernet() -> Result<NetworkSnapshot, String> {
    let flags = GAA_FLAG_SKIP_ANYCAST
        | GAA_FLAG_SKIP_MULTICAST
        | GAA_FLAG_SKIP_DNS_SERVER
        | GAA_FLAG_INCLUDE_GATEWAYS;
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
                adapters.push(AdapterInfo {
                    kind: node.IfType,
                    up: node.OperStatus == IfOperStatusUp,
                    name: wide_string(node.FriendlyName),
                    description: wide_string(node.Description),
                    hardware_interface: is_hardware_interface(node.Luid),
                    has_gateway: !node.FirstGatewayAddress.is_null(),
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

/// Decode one null-terminated UTF-16 OS string, or return an empty string.
fn wide_string(pointer: *const u16) -> String {
    if pointer.is_null() {
        return String::new();
    }
    // SAFETY: the pointer is a null-terminated UTF-16 string owned by the
    // adapter node and valid until the adapter buffer is dropped.
    let text = unsafe { windows::core::PWSTR(pointer.cast_mut()).to_string() };
    text.unwrap_or_default()
}

/// Whether `GetIfEntry2` reports the adapter behind `luid` as hardware.
///
/// `GetAdaptersAddresses` does not expose `HardwareInterface` on the adapter
/// node in this binding, so the flag is read from `MIB_IF_ROW2` for the same
/// interface. A failed lookup reports `false` so the adapter stays honestly
/// not connected.
fn is_hardware_interface(luid: NET_LUID_LH) -> bool {
    let mut row = MIB_IF_ROW2 {
        InterfaceLuid: luid,
        ..MIB_IF_ROW2::default()
    };
    // SAFETY: `row` is a valid, writable `MIB_IF_ROW2` initialized with the
    // adapter LUID; `GetIfEntry2` writes only into it and returns a Win32 code.
    let result = unsafe { GetIfEntry2(&mut row) };
    result == ERROR_SUCCESS
        && (row.InterfaceAndOperStatusFlags._bitfield & MIB_IF_ROW2_HARDWARE_INTERFACE) != 0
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

    fn physical(name: &str, description: &str) -> AdapterInfo {
        AdapterInfo {
            kind: IF_TYPE_ETHERNET_CSMACD,
            up: true,
            name: String::from(name),
            description: String::from(description),
            hardware_interface: true,
            has_gateway: true,
        }
    }

    #[test]
    fn fake_backend_reports_connected_not_connected_and_unavailable() {
        assert_eq!(
            summarize_adapters(&[physical(
                "  Ethernet 2 \u{0007}",
                "Intel(R) Ethernet Connection"
            )]),
            NetworkSnapshot::connected("Ethernet 2")
        );
        assert_eq!(
            summarize_adapters(&[AdapterInfo {
                up: false,
                ..physical("Ethernet", "Intel(R) Ethernet Connection")
            }]),
            NetworkSnapshot::not_connected()
        );
        assert_eq!(
            summarize_adapters(&[]),
            NetworkSnapshot::not_connected(),
            "a machine with no Ethernet adapter is not connected, not unavailable"
        );
        assert_eq!(
            summarize_adapters(&[physical("   ", "Realtek PCIe GbE Family Controller")]),
            NetworkSnapshot::connected(FALLBACK_ADAPTER_NAME)
        );
        assert_eq!(
            sanitize_name(&format!("{}\u{0001}", "a".repeat(80))).len(),
            MAX_ADAPTER_NAME_CHARS
        );
        assert_eq!(
            sanitize_description(&format!("{}\u{0001}", "d".repeat(200))).len(),
            MAX_ADAPTER_DESCRIPTION_CHARS
        );
    }

    #[test]
    fn physical_ethernet_requires_up_hardware_and_gateway() {
        let pcie = "Intel(R) I219-V Ethernet";
        assert_eq!(
            summarize_adapters(&[physical("Ethernet", pcie)]),
            NetworkSnapshot::connected("Ethernet")
        );
        assert_eq!(
            summarize_adapters(&[AdapterInfo {
                has_gateway: false,
                ..physical("Ethernet", pcie)
            }]),
            NetworkSnapshot::not_connected(),
            "a physical adapter without a gateway is not connected"
        );
        assert_eq!(
            summarize_adapters(&[AdapterInfo {
                up: false,
                ..physical("Ethernet", pcie)
            }]),
            NetworkSnapshot::not_connected(),
            "a down physical adapter is not connected"
        );
        assert_eq!(
            summarize_adapters(&[AdapterInfo {
                hardware_interface: false,
                ..physical("Ethernet", pcie)
            }]),
            NetworkSnapshot::not_connected(),
            "a non-hardware adapter is not connected"
        );
    }

    #[test]
    fn virtual_adapters_never_report_connected() {
        for description in [
            "Hyper-V Virtual Ethernet Adapter",
            "vEthernet (Default Switch)",
            "TAP-Windows Adapter V9",
            "TAP-Win32 Adapter V9",
            "OpenVPN Wintun",
            "WireGuard Tunnel",
            "WAN Miniport (VPN)",
            "VirtualBox Host-Only Ethernet Adapter",
            "VBoxNetAdp Ethernet Adapter",
            "VMware Virtual Ethernet Adapter for VMnet8",
            "Npcap Loopback Adapter",
            "Microsoft Loopback Adapter",
            "Docker Desktop Virtual Switch",
            "Bluetooth Device (Personal Area Network)",
            "Microsoft Wi-Fi Direct Virtual Adapter",
            "Tailscale Tunnel",
        ] {
            assert_eq!(
                summarize_adapters(&[physical("Ethernet", description)]),
                NetworkSnapshot::not_connected(),
                "{description} is virtual and must not report Connected"
            );
        }
    }

    #[test]
    fn virtual_adapters_are_skipped_for_the_first_physical_adapter() {
        let adapters = [
            physical(
                "vEthernet (Default Switch)",
                "Hyper-V Virtual Ethernet Adapter",
            ),
            physical("Ethernet 2", "Intel(R) I219-V Ethernet"),
            physical("Ethernet 3", "Realtek PCIe GbE Family Controller"),
        ];
        assert_eq!(
            summarize_adapters(&adapters),
            NetworkSnapshot::connected("Ethernet 2"),
            "the first accepted physical adapter reports Connected"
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
