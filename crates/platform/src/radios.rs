//! Wi-Fi and Bluetooth radio state for the Controls tab.
//!
//! One worker thread initialises WinRT in the multithreaded apartment and then
//! blocks on the command channel. Each command enumerates the radios once,
//! reads the Wi-Fi and Bluetooth states, and sends one snapshot. A `Set`
//! additionally asks the matching radio to change, then reports the state the
//! OS holds afterwards. A denied request keeps the real state and carries the
//! access status text in `reason` instead of pretending the toggle happened.
//! The worker never polls on its own and exits when the command channel closes.
#![allow(unsafe_code)]

use std::fmt;
use std::sync::mpsc::{self, Receiver, Sender};

use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};

/// A request handled by the radio worker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RadioCommand {
    /// Re-read the radios and send a snapshot.
    Refresh,
    /// Set the Wi-Fi (`true`) or Bluetooth (`false`) radio to `on`.
    Set {
        /// Which radio kind the command targets.
        wifi: bool,
        /// Whether the radio should be on afterwards.
        on: bool,
    },
}

/// One observable state of the Wi-Fi and Bluetooth radios.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RadioSnapshot {
    /// Whether the Wi-Fi radio is on; `None` when no Wi-Fi radio was found or
    /// its state is neither on nor off.
    pub wifi: Option<bool>,
    /// Whether the Bluetooth radio is on; `None` when no Bluetooth radio was
    /// found or its state is neither on nor off.
    pub bluetooth: Option<bool>,
    /// Why a requested change was refused, when the OS denied access.
    pub reason: Option<String>,
}

impl RadioSnapshot {
    /// The honest, silent "nothing read yet" snapshot.
    ///
    /// Headless scenes start here: it claims no radio and carries no reason, so
    /// the existing dashed placeholder renders unchanged.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            wifi: None,
            bluetooth: None,
            reason: None,
        }
    }
}

/// Why the radio worker could not start or read a radio.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RadioError {
    /// The worker thread could not be spawned.
    Spawn,
    /// A WinRT radio call failed.
    Runtime(String),
}

impl fmt::Display for RadioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn => f.write_str("radio worker thread could not start"),
            Self::Runtime(reason) => write!(f, "radio device unavailable: {reason}"),
        }
    }
}

impl std::error::Error for RadioError {}

/// Starts the radio worker.
#[derive(Clone, Copy, Debug, Default)]
pub struct RadioService;

impl RadioService {
    /// Start the worker thread and return its command and snapshot channels.
    ///
    /// The snapshot channel receives one message per command, including a
    /// snapshot with `None` radios when the machine exposes none. The worker
    /// stops when the command sender is dropped.
    ///
    /// # Errors
    ///
    /// Returns [`RadioError::Spawn`] when the worker thread cannot be created.
    pub fn start() -> Result<(Sender<RadioCommand>, Receiver<RadioSnapshot>), RadioError> {
        let (command_tx, command_rx) = mpsc::channel();
        let (snapshot_tx, snapshot_rx) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name(String::from("openotch-radios"))
            .spawn(move || run(command_rx, snapshot_tx));
        if spawned.is_err() {
            return Err(RadioError::Spawn);
        }
        // The join handle is dropped on purpose: the worker owns its WinRT
        // apartment for the process lifetime and is stopped by dropping the
        // command sender.
        Ok((command_tx, snapshot_rx))
    }
}

/// The WinRT apartment guard for the worker thread.
struct RuntimeGuard;

impl RuntimeGuard {
    /// Initialise the multithreaded apartment, or report failure by `None`.
    fn init() -> Option<Self> {
        // SAFETY: called once at the start of the worker thread; there is no
        // competing initialisation on this thread.
        let initialised = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
        initialised.is_ok().then_some(Self)
    }
}

impl Drop for RuntimeGuard {
    fn drop(&mut self) {
        // SAFETY: this guard exists only after a successful `RoInitialize` on
        // this thread, so the apartment is still owned here.
        unsafe {
            RoUninitialize();
        }
    }
}

/// Read commands until the channel closes, sending one snapshot per command.
fn run(commands: Receiver<RadioCommand>, snapshots: Sender<RadioSnapshot>) {
    let _runtime = RuntimeGuard::init();
    while let Ok(command) = commands.recv() {
        if snapshots.send(read(command)).is_err() {
            break;
        }
    }
}

/// Enumerate the radios once, optionally set one, then report the real states.
fn read(command: RadioCommand) -> RadioSnapshot {
    let operation = match Radio::GetRadiosAsync() {
        Ok(operation) => operation,
        Err(error) => return failed(error.to_string()),
    };
    let radios = match operation.join() {
        Ok(radios) => radios,
        Err(error) => return failed(error.to_string()),
    };
    let size = match radios.Size() {
        Ok(size) => size,
        Err(error) => return failed(error.to_string()),
    };

    let mut wifi = None;
    let mut bluetooth = None;
    let mut reason = None;
    for index in 0..size {
        let Ok(radio) = radios.GetAt(index) else {
            continue;
        };
        let Ok(kind) = radio.Kind() else {
            continue;
        };
        if let RadioCommand::Set { wifi: target, on } = command
            && targets(kind, target)
            && let Some(denial) = set_radio(&radio, on)
        {
            reason = Some(denial);
        }
        // The state read after the request is the source of truth; a denied
        // write leaves the real value here rather than the requested one.
        let state = radio.State().ok().and_then(state_to_on);
        if kind == RadioKind::WiFi {
            wifi = merge_radio(wifi, state);
        } else if kind == RadioKind::Bluetooth {
            bluetooth = merge_radio(bluetooth, state);
        }
    }
    RadioSnapshot {
        wifi,
        bluetooth,
        reason,
    }
}

/// Combine two radios of one kind, preferring any on state.
///
/// A machine can expose several radios of one kind (for example two Bluetooth
/// adapters). The aggregate reads on when any radio is on, off only when every
/// radio that reported a state is off, and `None` when no radio answered.
#[must_use]
fn merge_radio(current: Option<bool>, next: Option<bool>) -> Option<bool> {
    match (current, next) {
        (Some(true), _) | (_, Some(true)) => Some(true),
        (Some(false), _) | (_, Some(false)) => Some(false),
        (None, None) => None,
    }
}

/// A snapshot for a worker that could not enumerate, with the reason attached.
fn failed(reason: String) -> RadioSnapshot {
    RadioSnapshot {
        wifi: None,
        bluetooth: None,
        reason: Some(reason),
    }
}

/// Whether `kind` is the radio the command targets.
#[must_use]
fn targets(kind: RadioKind, wifi: bool) -> bool {
    if wifi {
        kind == RadioKind::WiFi
    } else {
        kind == RadioKind::Bluetooth
    }
}

/// Ask one radio to change, returning the access text when it was refused.
///
/// A denied request is not fatal: the caller reads `State` afterwards, so the
/// snapshot always reports what the OS actually holds.
fn set_radio(radio: &Radio, on: bool) -> Option<String> {
    let target = if on { RadioState::On } else { RadioState::Off };
    let operation = match radio.SetStateAsync(target) {
        Ok(operation) => operation,
        Err(error) => return Some(error.to_string()),
    };
    match operation.join() {
        Ok(status) => access_denial(status).map(String::from),
        Err(error) => Some(error.to_string()),
    }
}

/// Map an access status to the honest refusal text, or `None` when allowed.
#[must_use]
fn access_denial(status: RadioAccessStatus) -> Option<&'static str> {
    if status == RadioAccessStatus::Allowed {
        return None;
    }
    Some(if status == RadioAccessStatus::DeniedByUser {
        "Access denied by the user"
    } else if status == RadioAccessStatus::DeniedBySystem {
        "Access denied by the system"
    } else {
        "Radio access was not granted"
    })
}

/// Map a radio state to an on/off value; unknown or disabled is no answer.
#[must_use]
fn state_to_on(state: RadioState) -> Option<bool> {
    if state == RadioState::On {
        Some(true)
    } else if state == RadioState::Off {
        Some(false)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_on_and_off_map_to_a_boolean() {
        assert_eq!(state_to_on(RadioState::On), Some(true));
        assert_eq!(state_to_on(RadioState::Off), Some(false));
        assert_eq!(state_to_on(RadioState::Unknown), None);
        assert_eq!(state_to_on(RadioState::Disabled), None);
    }

    #[test]
    fn empty_snapshot_claims_nothing_and_says_nothing() {
        let snapshot = RadioSnapshot::empty();
        assert_eq!(snapshot.wifi, None);
        assert_eq!(snapshot.bluetooth, None);
        assert_eq!(snapshot.reason, None);
    }

    #[test]
    fn access_status_texts_name_the_refusal() {
        assert_eq!(access_denial(RadioAccessStatus::Allowed), None);
        assert_eq!(
            access_denial(RadioAccessStatus::DeniedByUser),
            Some("Access denied by the user")
        );
        assert_eq!(
            access_denial(RadioAccessStatus::DeniedBySystem),
            Some("Access denied by the system")
        );
        assert_eq!(
            access_denial(RadioAccessStatus::Unspecified),
            Some("Radio access was not granted")
        );
    }

    #[test]
    fn multiple_radios_of_one_kind_aggregate_preferring_on() {
        assert_eq!(merge_radio(None, Some(true)), Some(true));
        assert_eq!(merge_radio(Some(true), Some(false)), Some(true));
        assert_eq!(merge_radio(Some(false), Some(true)), Some(true));
        assert_eq!(merge_radio(Some(false), Some(false)), Some(false));
        assert_eq!(merge_radio(Some(false), None), Some(false));
        assert_eq!(merge_radio(None, Some(false)), Some(false));
        assert_eq!(merge_radio(None, None), None);
        let mut aggregate = None;
        for radio in [Some(false), None, Some(true), Some(false)] {
            aggregate = merge_radio(aggregate, radio);
        }
        assert_eq!(
            aggregate,
            Some(true),
            "one on radio keeps the aggregate on even when another is off"
        );
    }

    #[test]
    fn only_the_targeted_kind_matches() {
        assert!(targets(RadioKind::WiFi, true));
        assert!(!targets(RadioKind::Bluetooth, true));
        assert!(targets(RadioKind::Bluetooth, false));
        assert!(!targets(RadioKind::WiFi, false));
        assert!(!targets(RadioKind::FM, false));
    }

    #[test]
    fn error_display_names_the_failure() {
        assert!(RadioError::Spawn.to_string().contains("thread"));
        assert!(
            RadioError::Runtime(String::from("no radios"))
                .to_string()
                .contains("no radios")
        );
    }
}
