//! Wi-Fi connection summary, network scan and parity command worker.
//!
//! One worker thread (`openotch-wifi`) owns every WLAN call. Production reads
//! and writes WLAN through the Windows API on that thread only; tests use the
//! fake backend and sleeper seams and never open a WLAN handle, profile or
//! adapter. Every WLAN allocation is released through `WlanFreeMemory` by an
//! RAII guard and every list is bounded before it becomes a snapshot.
//!
//! The worker command set mirrors the parity flow: `Refresh` rescans with a
//! bounded retry, `SetWatching` registers WLAN ACM/MSM notifications (which
//! include radio state changes) only while the detail card is open, row
//! commands re-read and validate against a fresh snapshot before touching the
//! OS, and `ConnectSecured` builds a WPA2-PSK/WPA3-SAE profile XML with
//! all-users then per-user fallback, a bounded 700 ms up-to-15 s join poll and
//! temporary-profile rollback. Passwords are never logged, stored in a
//! snapshot, placed in an error or kept after the join attempt. The worker
//! never polls on its own and exits, unregistering watchers, when its command
//! channel closes.
#![allow(unsafe_code)]

use std::fmt;
use std::sync::mpsc::{self, Receiver, Sender};

mod model;
mod profile;
mod real;
#[cfg(test)]
mod tests;
mod worker;

/// Longest list of Wi-Fi networks kept in one snapshot.
pub const MAX_WIFI_NETWORKS: usize = 32;
/// Shortest WPA/WPA3 passphrase accepted for an inline secured join.
pub const MIN_WIFI_PASSWORD_CHARS: usize = 8;
/// Longest WPA/WPA3 passphrase accepted for an inline secured join.
pub const MAX_WIFI_PASSWORD_CHARS: usize = 63;
/// Seconds a joining row keeps its `Connecting...` note.
pub const WIFI_CONNECTING_SECS: u32 = 16;

/// The authentication capability of one Wi-Fi network.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WifiSecurity {
    /// Open network without authentication.
    Open,
    /// WPA2-Personal (PSK), eligible for the inline password join.
    Wpa2Psk,
    /// WPA3-Personal (SAE), eligible for the inline password join.
    Wpa3Sae,
    /// WPA, WEP, Enterprise or any other auth; join through Windows Settings.
    Other,
}

impl WifiSecurity {
    /// Whether the network requires any security (paints the lock glyph).
    #[must_use]
    pub const fn is_secured(self) -> bool {
        !matches!(self, Self::Open)
    }

    /// Whether the inline masked password join supports this security.
    #[must_use]
    pub const fn supports_password_join(self) -> bool {
        matches!(self, Self::Wpa2Psk | Self::Wpa3Sae)
    }
}

/// The active Wi-Fi connection summary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WifiConnection {
    /// The connected network's sanitized SSID.
    pub ssid: String,
    /// Signal quality in percent (0-100), when Windows reported one.
    pub signal: Option<u8>,
}

/// One network in the bounded, merged available list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WifiNetwork {
    /// The network's sanitized SSID.
    pub ssid: String,
    /// Whether Windows holds a saved profile for this network.
    pub saved: bool,
    /// Authentication capability used for lock, password join and Settings routing.
    pub security: WifiSecurity,
    /// Whether this network is the active connection.
    pub connected: bool,
    /// Best signal quality in percent (0-100), when Windows reported one.
    pub signal: Option<u8>,
    /// The saved profile name, when Windows reports one for this network.
    pub profile: Option<String>,
}

/// Why the Wi-Fi worker could not read or show usable networks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WifiIssue {
    /// The Wi-Fi radio is switched off.
    RadioOff,
    /// The WLAN AutoConfig service is not running.
    ServiceStopped,
    /// The WLAN AutoConfig service is disabled.
    ServiceDisabled,
    /// Windows denied access, usually the Location permission for desktop apps.
    AccessDenied,
    /// No wireless adapter was enumerated.
    NoAdapter,
    /// The network scan failed or could not complete.
    ScanFailed,
    /// Any other failure with a bounded sanitized detail sentence.
    Other(String),
}

impl WifiIssue {
    /// The short heading shown in the detail card state block.
    #[must_use]
    pub const fn title(&self) -> &'static str {
        match self {
            Self::RadioOff => "Wi-Fi is off",
            Self::ServiceStopped => "Wi-Fi service is not running",
            Self::ServiceDisabled => "Wi-Fi service is disabled",
            Self::AccessDenied => "Location access is needed",
            Self::NoAdapter => "No Wi-Fi adapter found",
            Self::ScanFailed => "Could not scan for networks",
            Self::Other(_) => "Wi-Fi unavailable",
        }
    }

    /// The actionable sentence beside the title.
    #[must_use]
    pub fn detail(&self) -> String {
        match self {
            Self::RadioOff => String::from("Turn Wi-Fi on to see networks."),
            Self::ServiceStopped => String::from(
                "The WLAN AutoConfig service is not running. Start it in Windows Services.",
            ),
            Self::ServiceDisabled => String::from(
                "The WLAN AutoConfig service is disabled. Enable it in Windows Services.",
            ),
            Self::AccessDenied => String::from(
                "Allow Location access for desktop apps in Privacy & security > Location, then Rescan.",
            ),
            Self::NoAdapter => String::from("Connect a Wi-Fi adapter and Rescan."),
            Self::ScanFailed => {
                String::from("Windows could not scan for Wi-Fi networks. Rescan to try again.")
            }
            Self::Other(detail) => model::sanitize_reason(detail),
        }
    }

    /// Whether the state block offers the Location privacy settings link.
    #[must_use]
    pub const fn needs_location_settings(&self) -> bool {
        matches!(self, Self::AccessDenied)
    }

    /// Whether a failed scan is worth retrying within the bounded scan attempt.
    const fn is_retryable_scan(&self) -> bool {
        matches!(self, Self::ScanFailed | Self::Other(_))
    }
}

/// Map a legacy failure sentence onto an explicit typed issue.
fn issue_from_reason(reason: &str) -> WifiIssue {
    let lower = reason.to_ascii_lowercase();
    if lower.contains("access denied") || lower.contains("permission") || lower.contains("location")
    {
        WifiIssue::AccessDenied
    } else if lower.contains("service is not running") || lower.contains("service not active") {
        WifiIssue::ServiceStopped
    } else if lower.contains("service is disabled") || lower.contains("disabled") {
        WifiIssue::ServiceDisabled
    } else if lower.contains("no wi-fi adapter") || lower.contains("no wlan") {
        WifiIssue::NoAdapter
    } else if lower.contains("scan") {
        WifiIssue::ScanFailed
    } else {
        WifiIssue::Other(model::sanitize_reason(reason))
    }
}

/// An immutable snapshot of the Wi-Fi connection and available networks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WifiSnapshot {
    /// Whether the WLAN scan succeeded. `false` with no issue is the silent
    /// "nothing read yet" scanning state; with an issue it is unavailable.
    pub available: bool,
    /// The active connection, when the adapter is associated.
    pub connected: Option<WifiConnection>,
    /// Available networks, connected first, saved second, best signal third,
    /// alphabetical last, deduplicated by SSID, at most 32.
    pub networks: Vec<WifiNetwork>,
    /// Why the last command failed, when it did (bounded, never a password).
    pub reason: Option<String>,
    /// The typed reason Wi-Fi is unavailable or the last scan failed.
    pub issue: Option<WifiIssue>,
    /// The SSID whose join is still inside its 16 second connecting window.
    pub connecting: Option<String>,
}

impl WifiSnapshot {
    /// The honest, silent "nothing read yet" snapshot.
    #[must_use]
    pub fn empty() -> Self {
        Self::default()
    }

    /// A snapshot reporting one typed issue with no readable network list.
    #[must_use]
    pub fn with_issue(issue: WifiIssue) -> Self {
        Self {
            available: false,
            connected: None,
            networks: Vec::new(),
            reason: None,
            issue: Some(issue),
            connecting: None,
        }
    }

    /// A snapshot reporting that Windows could not read Wi-Fi, with the reason.
    ///
    /// The reason maps onto the explicit issue copy; the original sentence is
    /// kept as the bounded command notice.
    #[must_use]
    pub fn unavailable(reason: impl Into<String>) -> Self {
        let reason = reason.into();
        let issue = issue_from_reason(&reason);
        Self {
            available: false,
            connected: None,
            networks: Vec::new(),
            reason: Some(model::sanitize_reason(&reason)),
            issue: Some(issue),
            connecting: None,
        }
    }
}

/// A request handled by the Wi-Fi worker.
#[derive(Clone, PartialEq, Eq)]
pub enum WifiCommand {
    /// Rescan (`WlanScan`, bounded retry) and re-read the snapshot.
    Refresh,
    /// Register or unregister WLAN notifications while the detail card is open.
    SetWatching {
        /// Whether the detail card is open and wants live updates.
        active: bool,
    },
    /// Connect one saved profile by name.
    ConnectSaved {
        /// The saved profile name; only profiles in a fresh snapshot connect.
        profile: String,
    },
    /// Connect an open network by SSID.
    ConnectOpen {
        /// The open network's sanitized SSID.
        ssid: String,
    },
    /// Join an unsaved WPA2-PSK/WPA3-SAE network with a profile built in the worker.
    ConnectSecured {
        /// The target network's sanitized SSID.
        ssid: String,
        /// The WPA passphrase (8-63 characters); redacted from `Debug` and cleared after use.
        password: String,
        /// Whether the created profile connects automatically.
        connect_automatically: bool,
    },
    /// Disconnect the active Wi-Fi connection.
    Disconnect,
    /// Delete one saved profile that a fresh snapshot still lists as saved.
    Forget {
        /// The saved profile name.
        profile: String,
    },
}

impl fmt::Debug for WifiCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refresh => f.write_str("Refresh"),
            Self::SetWatching { active } => f
                .debug_struct("SetWatching")
                .field("active", active)
                .finish(),
            Self::ConnectSaved { profile } => f
                .debug_struct("ConnectSaved")
                .field("profile", profile)
                .finish(),
            Self::ConnectOpen { ssid } => {
                f.debug_struct("ConnectOpen").field("ssid", ssid).finish()
            }
            Self::ConnectSecured {
                ssid,
                connect_automatically,
                ..
            } => f
                .debug_struct("ConnectSecured")
                .field("ssid", ssid)
                .field("password", &"[redacted]")
                .field("connect_automatically", connect_automatically)
                .finish(),
            Self::Disconnect => f.write_str("Disconnect"),
            Self::Forget { profile } => f.debug_struct("Forget").field("profile", profile).finish(),
        }
    }
}

impl WifiCommand {
    /// Overwrite and clear any passphrase carried by this command.
    ///
    /// Senders call this when a command cannot be delivered, so a failed or
    /// absent worker never leaves the secret in a dropped buffer.
    pub fn wipe_secret(&mut self) {
        if let Self::ConnectSecured { password, .. } = self {
            profile::clear_secret(password);
        }
    }
}

/// Why the Wi-Fi worker could not start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WifiError {
    /// The worker or its command bridge thread could not be spawned.
    Spawn,
    /// A WLAN call failed.
    Runtime(String),
}

impl fmt::Display for WifiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn => f.write_str("wifi worker thread could not start"),
            Self::Runtime(reason) => write!(f, "wifi adapter unavailable: {reason}"),
        }
    }
}

impl std::error::Error for WifiError {}

/// Starts the Wi-Fi worker.
#[derive(Clone, Copy, Debug, Default)]
pub struct WifiService;

impl WifiService {
    /// Start the worker thread and return its command and snapshot channels.
    ///
    /// The snapshot channel receives answers for commands and coalesced
    /// notification refreshes while watching is on. The worker stops and
    /// unregisters its watcher when the command sender is dropped.
    ///
    /// # Errors
    ///
    /// Returns [`WifiError::Spawn`] when a thread cannot be created.
    pub fn start() -> Result<(Sender<WifiCommand>, Receiver<WifiSnapshot>), WifiError> {
        let (command_tx, command_rx) = mpsc::channel::<WifiCommand>();
        let (event_tx, event_rx) = mpsc::channel::<worker::WorkerEvent>();
        let (snapshot_tx, snapshot_rx) = mpsc::channel::<WifiSnapshot>();
        let worker_wake = event_tx.clone();
        let spawned = std::thread::Builder::new()
            .name(String::from("openotch-wifi"))
            .spawn(move || {
                worker::run_worker(
                    event_rx,
                    worker_wake,
                    snapshot_tx,
                    real::RealBackend::default(),
                    worker::SystemSleeper::new(),
                );
            });
        if spawned.is_err() {
            return Err(WifiError::Spawn);
        }
        // Bridge the public std command channel into the unified event channel
        // so commands and WLAN notifications share one blocking wait without
        // polling. The bridge thread blocks on recv and exits with the sender.
        let bridge_wake = event_tx;
        let bridged = std::thread::Builder::new()
            .name(String::from("openotch-wifi-cmd"))
            .spawn(move || {
                while let Ok(command) = command_rx.recv() {
                    if let Err(error) = bridge_wake.send(worker::WorkerEvent::Command(command)) {
                        // The worker stopped before this command arrived; wipe
                        // a carried passphrase before dropping the undelivered event.
                        if let worker::WorkerEvent::Command(mut command) = error.0 {
                            command.wipe_secret();
                        }
                        break;
                    }
                }
                // Best effort: the worker may already have stopped.
                let _ = bridge_wake.send(worker::WorkerEvent::Closed);
            });
        if bridged.is_err() {
            return Err(WifiError::Spawn);
        }
        Ok((command_tx, snapshot_rx))
    }
}
