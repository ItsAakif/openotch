//! The Wi-Fi worker event loop and its bounded join flow.
//!
//! The worker waits on one unified event channel: public [`WifiCommand`]s are
//! bridged into it and WLAN notifications arrive through a [`NotifySink`].
//! Notifications are coalesced into one read while watching; no timer polls on
//! its own. Row commands validate against a fresh snapshot, and the secured
//! join polls every 700 ms up to 15 s through the injected [`Sleeper`] seam so
//! tests never sleep.

use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

use super::model::{MAX_PROFILE_CHARS, MAX_SSID_CHARS, sanitize_reason, sanitize_text};
use super::profile;
use super::{WIFI_CONNECTING_SECS, WifiCommand, WifiIssue, WifiSecurity, WifiSnapshot};

/// Bounded scan attempts for one `Refresh`.
const SCAN_MAX_ATTEMPTS: u32 = 3;
/// Delay between retryable scan attempts, in milliseconds.
const SCAN_RETRY_MS: u64 = 250;
/// Interval between join polls, in milliseconds.
pub(super) const WIFI_POLL_INTERVAL_MS: u64 = 700;
/// Upper bound for one secured join poll, in milliseconds.
pub(super) const WIFI_POLL_TIMEOUT_MS: u64 = 15_000;
/// The connecting state window, in milliseconds.
const WIFI_CONNECTING_MS: u64 = WIFI_CONNECTING_SECS as u64 * 1000;

/// Which profile scope `WlanSetProfile` writes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ProfileScope {
    /// All-users profile (flags 0); tried first.
    AllUsers,
    /// Current-user profile (`WLAN_PROFILE_USER`); fallback when all-users fails.
    User,
}

/// A unified worker event: a public command, a WLAN notification or channel close.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum WorkerEvent {
    /// One command from the shell.
    Command(WifiCommand),
    /// One or more WLAN notifications fired while watching.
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

/// Injected monotonic clock and sleeper for the worker's bounded waits.
pub(super) trait Sleeper: Send {
    /// Milliseconds elapsed on the worker's monotonic clock.
    fn now_ms(&mut self) -> u64;
    /// Block the worker thread for `ms` milliseconds.
    fn sleep_ms(&mut self, ms: u64);
}

/// Production sleeper backed by the standard monotonic clock and thread sleep.
pub(super) struct SystemSleeper {
    /// Start instant of the worker clock.
    started: Instant,
}

impl SystemSleeper {
    /// Create a sleeper whose clock starts now.
    pub(super) fn new() -> Self {
        Self {
            started: Instant::now(),
        }
    }
}

impl Sleeper for SystemSleeper {
    fn now_ms(&mut self) -> u64 {
        u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    fn sleep_ms(&mut self, ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }
}

/// The backend seam: production calls the WLAN API, tests use a fake.
///
/// Every method runs on the worker thread only. The backend is not shared
/// across threads; the real implementation keeps its WLAN handle on this thread.
pub(super) trait WlanBackend {
    /// Read the selected interface's connection and merged available list.
    fn read(&mut self) -> Result<WifiSnapshot, WifiIssue>;
    /// Start one wildcard WLAN scan on the selected interface.
    fn scan(&mut self) -> Result<(), WifiIssue>;
    /// Read the current connected SSID, when associated.
    fn read_connection(&mut self) -> Result<Option<String>, String>;
    /// Connect one saved profile by name.
    fn connect_saved(&mut self, profile: &str) -> Result<(), String>;
    /// Connect one open network by SSID.
    fn connect_open(&mut self, ssid: &str) -> Result<(), String>;
    /// Write one profile XML in the given scope.
    fn set_profile(&mut self, xml: &str, scope: ProfileScope) -> Result<(), String>;
    /// Connect the profile that was just written.
    fn connect_profile(&mut self, profile: &str) -> Result<(), String>;
    /// Delete one saved or temporary profile by name.
    fn delete_profile(&mut self, profile: &str) -> Result<(), String>;
    /// Disconnect the active connection.
    fn disconnect(&mut self) -> Result<(), String>;
    /// Register or unregister the open-only WLAN watcher.
    fn set_watching(&mut self, active: bool, sink: NotifySink) -> Result<(), String>;
}

/// Whether an answered request generation is still the newest one.
#[must_use]
fn is_current(answered: u64, latest: u64) -> bool {
    answered == latest
}

/// One join inside its sixteen second connecting display window.
struct ConnectingState {
    /// SSID shown as `Connecting...`.
    ssid: String,
    /// Monotonic deadline in milliseconds.
    expires_ms: u64,
}

/// Result of the bounded join poll.
enum JoinOutcome {
    /// The adapter associated to the requested SSID.
    Connected,
    /// Fifteen seconds elapsed without association.
    Timeout,
    /// A newer command or channel close superseded the attempt.
    Cancelled,
}

/// The worker loop state.
struct Worker<B: WlanBackend, S: Sleeper> {
    events: Receiver<WorkerEvent>,
    wake: Sender<WorkerEvent>,
    snapshots: Sender<WifiSnapshot>,
    backend: B,
    sleeper: S,
    pending: Option<WorkerEvent>,
    watching: bool,
    connecting: Option<ConnectingState>,
    last_snapshot: Option<WifiSnapshot>,
    latest_generation: u64,
}

/// Run the worker until the command channel closes or snapshots are dropped.
pub(super) fn run_worker<B: WlanBackend, S: Sleeper>(
    events: Receiver<WorkerEvent>,
    wake: Sender<WorkerEvent>,
    snapshots: Sender<WifiSnapshot>,
    backend: B,
    sleeper: S,
) {
    let mut worker = Worker {
        events,
        wake,
        snapshots,
        backend,
        sleeper,
        pending: None,
        watching: false,
        connecting: None,
        last_snapshot: None,
        latest_generation: 0,
    };
    worker.run();
}

impl<B: WlanBackend, S: Sleeper> Worker<B, S> {
    /// Consume events until closed, then unregister the watcher.
    fn run(&mut self) {
        loop {
            let event = match self.pending.take() {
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

    /// Stash the first queued non-notification event and report whether one arrived.
    ///
    /// Notifications are drained too and reported separately so a caller can
    /// coalesce them into one refresh. Queued commands bump the generation so
    /// the in-flight answer is treated as stale.
    fn collect_after(&mut self) -> (bool, bool) {
        let mut notify = false;
        loop {
            match self.events.try_recv() {
                Ok(WorkerEvent::Notify) => notify = true,
                Ok(event) => {
                    if self.pending.is_none() {
                        self.pending = Some(event);
                    }
                    self.latest_generation = self.latest_generation.wrapping_add(1);
                    return (true, notify);
                }
                Err(TryRecvError::Empty) => return (false, notify),
                Err(TryRecvError::Disconnected) => {
                    if self.pending.is_none() {
                        self.pending = Some(WorkerEvent::Closed);
                    }
                    self.latest_generation = self.latest_generation.wrapping_add(1);
                    return (true, notify);
                }
            }
        }
    }

    /// Read one snapshot from the backend and attach the connecting state.
    fn read_backend(&mut self) -> WifiSnapshot {
        let mut snapshot = match self.backend.read() {
            Ok(snapshot) => snapshot,
            Err(issue) => WifiSnapshot::with_issue(issue),
        };
        self.apply_connecting(&mut snapshot);
        snapshot
    }

    /// Clear expired or confirmed connecting state and stamp it on the snapshot.
    fn apply_connecting(&mut self, snapshot: &mut WifiSnapshot) {
        let now = self.sleeper.now_ms();
        let expired = self
            .connecting
            .as_ref()
            .is_some_and(|state| now >= state.expires_ms);
        if expired {
            self.connecting = None;
        }
        let confirmed = self.connecting.as_ref().is_some_and(|state| {
            snapshot
                .connected
                .as_ref()
                .is_some_and(|connection| connection.ssid == state.ssid)
        });
        if confirmed {
            self.connecting = None;
        }
        snapshot.connecting = self.connecting.as_ref().map(|state| state.ssid.clone());
    }

    /// Record the optimistic connecting window after a join was accepted.
    fn mark_connecting(&mut self, ssid: String) {
        let expires_ms = self.sleeper.now_ms().saturating_add(WIFI_CONNECTING_MS);
        self.connecting = Some(ConnectingState { ssid, expires_ms });
    }

    /// Send one snapshot and remember it for watcher-failure notices.
    fn send_snapshot(&mut self, snapshot: WifiSnapshot) -> bool {
        self.last_snapshot = Some(snapshot.clone());
        self.snapshots.send(snapshot).is_ok()
    }

    /// Answer one coalesced notification with one read; never scans.
    fn handle_notify(&mut self) {
        if !self.watching {
            return;
        }
        let (newer, _) = self.collect_after();
        if newer {
            return;
        }
        let generation = self.latest_generation;
        let snapshot = self.read_backend();
        let (newer_after, notify_after) = self.collect_after();
        if newer_after || !is_current(generation, self.latest_generation) {
            return;
        }
        if !self.send_snapshot(snapshot) {
            self.pending = Some(WorkerEvent::Closed);
            return;
        }
        if notify_after && self.watching {
            self.pending = Some(WorkerEvent::Notify);
        }
    }

    /// Execute one command, dropping its answer when a newer command is queued.
    fn handle_command(&mut self, generation: u64, command: WifiCommand) -> bool {
        let outcome = match command {
            WifiCommand::SetWatching { active } => return self.set_watching(active),
            WifiCommand::Refresh => self.refresh(generation),
            WifiCommand::ConnectSaved { profile } => self.connect_saved(&profile),
            WifiCommand::ConnectOpen { ssid } => self.connect_open(&ssid),
            WifiCommand::ConnectSecured {
                ssid,
                mut password,
                connect_automatically,
            } => {
                let outcome =
                    self.connect_secured(generation, &ssid, &mut password, connect_automatically);
                // Every validation, planning and backend early return leaves the
                // passphrase buffer owned here; wipe it on the way out.
                profile::clear_secret(&mut password);
                outcome
            }
            WifiCommand::Disconnect => self.disconnect(),
            WifiCommand::Forget { profile } => self.forget(&profile),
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
            self.pending = Some(WorkerEvent::Notify);
        }
        true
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
                    "Live Wi-Fi updates are unavailable: {}",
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
        // Best effort: the worker is stopping, so there is no status channel left to report to.
        let _ = self.backend.set_watching(false, sink);
        self.watching = false;
    }

    /// Rescan with a bounded retry, then read the snapshot.
    fn refresh(&mut self, generation: u64) -> Option<WifiSnapshot> {
        let scan_issue = self.scan_with_retry(generation);
        if self.pending.is_some() || !is_current(generation, self.latest_generation) {
            return None;
        }
        let mut snapshot = self.read_backend();
        if let Some(issue) = scan_issue
            && snapshot.issue.is_none()
        {
            snapshot.issue = Some(issue);
        }
        Some(snapshot)
    }

    /// Try one scan up to `SCAN_MAX_ATTEMPTS`, sleeping only through the seam.
    fn scan_with_retry(&mut self, generation: u64) -> Option<WifiIssue> {
        let mut last_issue = None;
        for attempt in 0..SCAN_MAX_ATTEMPTS {
            match self.backend.scan() {
                Ok(()) => return None,
                Err(issue) => {
                    let retryable = issue.is_retryable_scan();
                    last_issue = Some(issue);
                    if !retryable || attempt + 1 >= SCAN_MAX_ATTEMPTS {
                        break;
                    }
                    let (newer, _) = self.collect_after();
                    if newer || !is_current(generation, self.latest_generation) {
                        break;
                    }
                    self.sleeper.sleep_ms(SCAN_RETRY_MS);
                    let (newer, _) = self.collect_after();
                    if newer || !is_current(generation, self.latest_generation) {
                        break;
                    }
                }
            }
        }
        last_issue
    }

    /// Validate and connect one saved profile.
    fn connect_saved(&mut self, profile: &str) -> Option<WifiSnapshot> {
        let fresh = self.read_backend();
        let (profile, ssid) = match plan_saved(&fresh, profile) {
            Ok(target) => target,
            Err(reason) => return Some(with_reason(fresh, reason)),
        };
        match self.backend.connect_saved(&profile) {
            Ok(()) => {
                self.mark_connecting(ssid);
                Some(self.read_backend())
            }
            Err(reason) => {
                self.connecting = None;
                Some(self.failure_snapshot("Windows could not join Wi-Fi", &reason))
            }
        }
    }

    /// Validate and connect one open network.
    fn connect_open(&mut self, ssid: &str) -> Option<WifiSnapshot> {
        let fresh = self.read_backend();
        let ssid = match plan_open(&fresh, ssid) {
            Ok(ssid) => ssid,
            Err(reason) => return Some(with_reason(fresh, reason)),
        };
        match self.backend.connect_open(&ssid) {
            Ok(()) => {
                self.mark_connecting(ssid);
                Some(self.read_backend())
            }
            Err(reason) => {
                self.connecting = None;
                Some(self.failure_snapshot("Windows could not join Wi-Fi", &reason))
            }
        }
    }

    /// Validate, provision a temporary profile, connect, poll, and roll back on failure.
    fn connect_secured(
        &mut self,
        generation: u64,
        ssid: &str,
        password: &mut String,
        connect_automatically: bool,
    ) -> Option<WifiSnapshot> {
        let clean_ssid = sanitize_text(ssid, MAX_SSID_CHARS);
        if !profile::valid_password(password) {
            let fresh = self.read_backend();
            return Some(with_reason(
                fresh,
                String::from("Password must be 8 to 63 characters."),
            ));
        }
        let fresh = self.read_backend();
        let security = match plan_secured(&fresh, &clean_ssid) {
            Ok(security) => security,
            Err(reason) => return Some(with_reason(fresh, reason)),
        };
        let mut xml =
            profile::build_profile_xml(&clean_ssid, security, password, connect_automatically);
        // The passphrase is either in the profile XML now or the join is refused.
        profile::clear_secret(password);
        if xml.is_empty() {
            profile::clear_secret(&mut xml);
            return Some(with_reason(
                fresh,
                String::from("Join this network in Windows Settings"),
            ));
        }
        let profile_name = clean_ssid;
        let set_result = match self.backend.set_profile(&xml, ProfileScope::AllUsers) {
            Ok(()) => Ok(()),
            Err(_) => self.backend.set_profile(&xml, ProfileScope::User),
        };
        profile::clear_secret(&mut xml);
        if let Err(reason) = set_result {
            return Some(
                self.failure_snapshot("Windows could not save the Wi-Fi profile", &reason),
            );
        }
        if let Err(reason) = self.backend.connect_profile(&profile_name) {
            let rollback_failed = self.backend.delete_profile(&profile_name).is_err();
            return Some(self.failed_join(reason, rollback_failed));
        }
        self.mark_connecting(profile_name.clone());
        match self.wait_for_join(generation, &profile_name) {
            JoinOutcome::Connected => {
                self.connecting = None;
                Some(self.read_backend())
            }
            JoinOutcome::Cancelled => {
                self.connecting = None;
                // Best effort: the temporary profile never completed, so remove it before
                // the superseding command runs.
                let _ = self.backend.delete_profile(&profile_name);
                None
            }
            JoinOutcome::Timeout => {
                self.connecting = None;
                let rollback_failed = self.backend.delete_profile(&profile_name).is_err();
                Some(self.failed_join(String::from("the join timed out"), rollback_failed))
            }
        }
    }

    /// Poll the connection every 700 ms up to 15 s, checking cancellation each step.
    fn wait_for_join(&mut self, generation: u64, ssid: &str) -> JoinOutcome {
        let mut waited: u64 = 0;
        while waited < WIFI_POLL_TIMEOUT_MS {
            let (newer, _) = self.collect_after();
            if newer || !is_current(generation, self.latest_generation) {
                return JoinOutcome::Cancelled;
            }
            let step = WIFI_POLL_INTERVAL_MS.min(WIFI_POLL_TIMEOUT_MS - waited);
            self.sleeper.sleep_ms(step);
            waited += step;
            let (newer, _) = self.collect_after();
            if newer || !is_current(generation, self.latest_generation) {
                return JoinOutcome::Cancelled;
            }
            match self.backend.read_connection() {
                Ok(Some(current)) if current == ssid => return JoinOutcome::Connected,
                Ok(_) | Err(_) => {}
            }
        }
        JoinOutcome::Timeout
    }

    /// Disconnect the active connection and report the resulting snapshot.
    fn disconnect(&mut self) -> Option<WifiSnapshot> {
        match self.backend.disconnect() {
            Ok(()) => {
                self.connecting = None;
                Some(self.read_backend())
            }
            Err(reason) => {
                Some(self.failure_snapshot("Windows could not disconnect Wi-Fi", &reason))
            }
        }
    }

    /// Delete one saved profile after validating it against a fresh snapshot.
    fn forget(&mut self, profile: &str) -> Option<WifiSnapshot> {
        let fresh = self.read_backend();
        let profile = match plan_forget(&fresh, profile) {
            Ok(profile) => profile,
            Err(reason) => return Some(with_reason(fresh, reason)),
        };
        match self.backend.delete_profile(&profile) {
            Ok(()) => {
                if self
                    .connecting
                    .as_ref()
                    .is_some_and(|state| state.ssid == profile)
                {
                    self.connecting = None;
                }
                Some(self.read_backend())
            }
            Err(reason) => Some(self.failure_snapshot("Windows could not forget Wi-Fi", &reason)),
        }
    }

    /// Read the resulting snapshot and attach one failure notice when readable.
    fn failure_snapshot(&mut self, prefix: &str, reason: &str) -> WifiSnapshot {
        let mut next = self.read_backend();
        if next.available {
            next.reason = Some(format!("{prefix}: {}", sanitize_reason(reason)));
        }
        next
    }

    /// Attach the join-failure notice, mentioning a failed rollback honestly.
    fn failed_join(&mut self, reason: String, rollback_failed: bool) -> WifiSnapshot {
        let mut next = self.read_backend();
        if next.available {
            let mut message = format!("Windows could not join Wi-Fi: {}", sanitize_reason(&reason));
            if rollback_failed {
                message.push_str(" The temporary profile could not be removed.");
            }
            next.reason = Some(message);
        }
        next
    }
}

/// Attach one bounded command notice to a readable snapshot.
fn with_reason(mut snapshot: WifiSnapshot, reason: String) -> WifiSnapshot {
    snapshot.reason = Some(sanitize_reason(&reason));
    snapshot
}

/// Validate one saved-profile connect against a fresh snapshot.
fn plan_saved(snapshot: &WifiSnapshot, profile: &str) -> Result<(String, String), String> {
    let profile = sanitize_text(profile, MAX_PROFILE_CHARS);
    if profile.is_empty() {
        return Err(String::from("A Wi-Fi profile name is required"));
    }
    if !snapshot.available {
        return Err(String::from("Wi-Fi is unavailable"));
    }
    let Some(network) = snapshot
        .networks
        .iter()
        .find(|network| network.saved && network.profile.as_deref() == Some(profile.as_str()))
    else {
        return Err(String::from(
            "The Wi-Fi profile is not saved on this device",
        ));
    };
    Ok((profile, network.ssid.clone()))
}

/// Validate one open-network connect against a fresh snapshot.
fn plan_open(snapshot: &WifiSnapshot, ssid: &str) -> Result<String, String> {
    let ssid = sanitize_text(ssid, MAX_SSID_CHARS);
    if ssid.is_empty() {
        return Err(String::from("A network name is required"));
    }
    if !snapshot.available {
        return Err(String::from("Wi-Fi is unavailable"));
    }
    let Some(network) = snapshot
        .networks
        .iter()
        .find(|network| network.ssid == ssid)
    else {
        return Err(String::from("The Wi-Fi network is no longer available"));
    };
    if network.connected {
        return Err(format!("Already connected to {ssid}"));
    }
    if network.security != WifiSecurity::Open {
        return Err(format!("{ssid} needs a password or Windows Settings"));
    }
    Ok(ssid)
}

/// Validate one secured password join against a fresh snapshot.
fn plan_secured(snapshot: &WifiSnapshot, ssid: &str) -> Result<WifiSecurity, String> {
    if ssid.is_empty() {
        return Err(String::from("A network name is required"));
    }
    if !snapshot.available {
        return Err(String::from("Wi-Fi is unavailable"));
    }
    let Some(network) = snapshot
        .networks
        .iter()
        .find(|network| network.ssid == ssid)
    else {
        return Err(String::from("The Wi-Fi network is no longer available"));
    };
    if network.connected {
        return Err(format!("Already connected to {ssid}"));
    }
    if network.saved {
        return Err(format!(
            "{ssid} is a saved network; connect it from the list"
        ));
    }
    if !network.security.supports_password_join() {
        return Err(format!("Join {ssid} in Windows Settings"));
    }
    Ok(network.security)
}

/// Validate one forget request against a fresh snapshot.
fn plan_forget(snapshot: &WifiSnapshot, profile: &str) -> Result<String, String> {
    let profile = sanitize_text(profile, MAX_PROFILE_CHARS);
    if profile.is_empty() {
        return Err(String::from("A Wi-Fi profile name is required"));
    }
    if !snapshot.available {
        return Err(String::from("Wi-Fi is unavailable"));
    }
    let saved = snapshot
        .networks
        .iter()
        .any(|network| network.saved && network.profile.as_deref() == Some(profile.as_str()));
    if !saved {
        return Err(String::from(
            "The Wi-Fi profile is not saved on this device",
        ));
    }
    Ok(profile)
}
