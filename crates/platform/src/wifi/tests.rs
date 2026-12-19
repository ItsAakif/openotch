//! Fake-backend Wi-Fi parity tests.
//!
//! Every test drives the worker through the unified event channel with a fake
//! WLAN backend, shared recorded calls and a virtual sleeper; no test opens a
//! WLAN handle, touches a real profile or sleeps inside the worker.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use super::model::{
    RawNetwork, build_snapshot, classify_security, radio_is_off, sanitize_text, select_interface,
    sort_networks,
};
use super::profile;
use super::worker::{
    ProfileScope, Sleeper, WIFI_POLL_INTERVAL_MS, WIFI_POLL_TIMEOUT_MS, WlanBackend, WorkerEvent,
    run_worker,
};
use super::{
    MAX_WIFI_NETWORKS, MAX_WIFI_PASSWORD_CHARS, WifiCommand, WifiConnection, WifiError, WifiIssue,
    WifiNetwork, WifiSecurity, WifiSnapshot,
};

const PASSWORD: &str = "S3cret!Pass&<word>";

fn net(
    ssid: &str,
    saved: bool,
    security: WifiSecurity,
    connected: bool,
    signal: Option<u8>,
    profile: Option<&str>,
) -> WifiNetwork {
    WifiNetwork {
        ssid: String::from(ssid),
        saved,
        security,
        connected,
        signal,
        profile: profile.map(String::from),
    }
}

fn readable() -> WifiSnapshot {
    WifiSnapshot {
        available: true,
        connected: None,
        networks: vec![
            net(
                "HomeNet",
                true,
                WifiSecurity::Wpa2Psk,
                false,
                Some(80),
                Some("HomeNet"),
            ),
            net(
                "Office 5G",
                true,
                WifiSecurity::Wpa2Psk,
                false,
                Some(60),
                Some("Office 5G"),
            ),
            net(
                "Cafe Open",
                false,
                WifiSecurity::Open,
                false,
                Some(40),
                None,
            ),
            net(
                "Cafe Secure",
                false,
                WifiSecurity::Wpa2Psk,
                false,
                Some(50),
                None,
            ),
            net(
                "Cafe Wpa3",
                false,
                WifiSecurity::Wpa3Sae,
                false,
                Some(45),
                None,
            ),
            net(
                "Corp WPA",
                false,
                WifiSecurity::Other,
                false,
                Some(30),
                None,
            ),
            net(
                "Neighbour",
                false,
                WifiSecurity::Open,
                false,
                Some(20),
                None,
            ),
        ],
        reason: None,
        issue: None,
        connecting: None,
    }
}

fn raw(
    ssid: &str,
    secured: bool,
    connected: bool,
    signal: Option<u32>,
    profile: Option<&str>,
    has_profile: bool,
) -> RawNetwork {
    RawNetwork {
        ssid: String::from(ssid),
        has_profile,
        security: if secured {
            WifiSecurity::Wpa2Psk
        } else {
            WifiSecurity::Open
        },
        connected,
        signal,
        profile: profile.map(String::from),
    }
}

#[test]
fn interface_selection_prefers_connected_then_first_non_disabled_never_index_zero() {
    use windows_sys::Win32::NetworkManagement::WiFi::{
        wlan_interface_state_ad_hoc_network_formed, wlan_interface_state_associating,
        wlan_interface_state_connected, wlan_interface_state_disconnected,
        wlan_interface_state_not_ready,
    };
    assert_eq!(select_interface(&[]), None);
    assert_eq!(
        select_interface(&[
            wlan_interface_state_not_ready,
            wlan_interface_state_disconnected,
            wlan_interface_state_connected,
        ]),
        Some(2),
        "a connected interface wins over index zero"
    );
    assert_eq!(
        select_interface(&[
            wlan_interface_state_not_ready,
            wlan_interface_state_disconnected,
            wlan_interface_state_not_ready,
        ]),
        Some(1),
        "first non-disabled interface"
    );
    assert_eq!(
        select_interface(&[
            wlan_interface_state_not_ready,
            wlan_interface_state_ad_hoc_network_formed,
        ]),
        Some(1),
        "ad-hoc associated interface wins"
    );
    assert_eq!(
        select_interface(&[
            wlan_interface_state_not_ready,
            wlan_interface_state_associating,
        ]),
        Some(1),
        "associating counts as non-disabled"
    );
    assert_eq!(
        select_interface(&[
            wlan_interface_state_not_ready,
            wlan_interface_state_not_ready
        ]),
        Some(0),
        "all not-ready still lets the radio check identify radio-off or no adapter"
    );
}

#[test]
fn radio_state_and_security_classification_match_parity_rules() {
    use windows_sys::Win32::NetworkManagement::WiFi::{
        DOT11_AUTH_ALGO_80211_OPEN, DOT11_AUTH_ALGO_RSNA, DOT11_AUTH_ALGO_RSNA_PSK,
        DOT11_AUTH_ALGO_WPA_PSK, DOT11_AUTH_ALGO_WPA3, DOT11_AUTH_ALGO_WPA3_SAE,
        dot11_radio_state_off, dot11_radio_state_on,
    };
    assert_eq!(
        classify_security(false, DOT11_AUTH_ALGO_80211_OPEN),
        WifiSecurity::Open
    );
    assert_eq!(
        classify_security(true, DOT11_AUTH_ALGO_RSNA_PSK),
        WifiSecurity::Wpa2Psk
    );
    assert_eq!(
        classify_security(true, DOT11_AUTH_ALGO_WPA3_SAE),
        WifiSecurity::Wpa3Sae
    );
    assert_eq!(
        classify_security(true, DOT11_AUTH_ALGO_WPA_PSK),
        WifiSecurity::Other
    );
    assert_eq!(
        classify_security(true, DOT11_AUTH_ALGO_RSNA),
        WifiSecurity::Other
    );
    assert_eq!(
        classify_security(true, DOT11_AUTH_ALGO_WPA3),
        WifiSecurity::Other
    );
    assert!(!WifiSecurity::Open.is_secured());
    assert!(WifiSecurity::Wpa2Psk.is_secured());
    assert!(WifiSecurity::Wpa2Psk.supports_password_join());
    assert!(WifiSecurity::Wpa3Sae.supports_password_join());
    assert!(!WifiSecurity::Other.supports_password_join());

    assert!(!radio_is_off(&[]), "unknown state is never reported off");
    assert!(radio_is_off(&[(
        dot11_radio_state_off,
        dot11_radio_state_on
    )]));
    assert!(radio_is_off(&[(
        dot11_radio_state_on,
        dot11_radio_state_off
    )]));
    assert!(!radio_is_off(&[(
        dot11_radio_state_on,
        dot11_radio_state_on
    )]));
    assert!(!radio_is_off(&[
        (dot11_radio_state_off, dot11_radio_state_on),
        (dot11_radio_state_on, dot11_radio_state_on),
    ]));
    assert!(radio_is_off(&[
        (dot11_radio_state_off, dot11_radio_state_on),
        (dot11_radio_state_off, dot11_radio_state_off),
    ]));
}

#[test]
fn sanitize_bounds_values_and_strips_controls() {
    assert_eq!(sanitize_text("  Home\u{0007}Net\n ", 32), "HomeNet");
    assert_eq!(sanitize_text("   ", 32), "");
    let long = format!("{}\u{0001}", "a".repeat(80));
    assert_eq!(sanitize_text(&long, 32).len(), 32);
}

#[test]
fn snapshot_merges_saved_connected_best_signal_and_sorts_per_parity() {
    let mut rows = vec![
        raw(
            "Home\u{0007}Net",
            true,
            false,
            Some(70),
            Some("HomeNet"),
            true,
        ),
        raw("HomeNet", true, true, Some(88), Some("HomeNet"), true),
        raw("Office 5G", true, false, Some(60), Some("Office 5G"), true),
        raw("Cafe Open", false, false, Some(40), None, false),
        raw("Office 5G", true, false, Some(95), Some("Office 5G"), true),
        raw("Neighbour Secure", true, false, Some(25), None, false),
        raw("   ", false, false, Some(10), None, false),
    ];
    for index in 0..40 {
        rows.push(raw(
            &format!("Extra Network {index:02}"),
            false,
            false,
            Some(index),
            None,
            false,
        ));
    }
    let profiles = [String::from("HomeNet"), String::from("Office 5G")];
    let snapshot = build_snapshot(
        Some(super::model::RawConnection {
            ssid: String::from("HomeNet"),
            signal: Some(180),
            profile: Some(String::from("HomeNet")),
            security: WifiSecurity::Wpa2Psk,
        }),
        &rows,
        &profiles,
        true,
        None,
    );
    assert!(snapshot.available);
    assert_eq!(
        snapshot.connected,
        Some(WifiConnection {
            ssid: String::from("HomeNet"),
            signal: Some(100),
        })
    );
    assert_eq!(snapshot.networks.len(), MAX_WIFI_NETWORKS);
    assert_eq!(snapshot.networks[0].ssid, "HomeNet");
    assert!(snapshot.networks[0].connected && snapshot.networks[0].saved);
    assert_eq!(snapshot.networks[1].ssid, "Office 5G");
    assert_eq!(
        snapshot.networks[1].signal,
        Some(95),
        "duplicate SSID keeps the best signal"
    );
    let unique: std::collections::BTreeSet<&str> = snapshot
        .networks
        .iter()
        .map(|network| network.ssid.as_str())
        .collect();
    assert_eq!(unique.len(), snapshot.networks.len());
    assert!(
        snapshot
            .networks
            .iter()
            .all(|network| network.ssid != "   ")
    );
    // Connected, then saved, then best signal, then alphabetical.
    assert_eq!(snapshot.networks[0].ssid, "HomeNet");
    assert_eq!(snapshot.networks[1].ssid, "Office 5G");
    assert_eq!(snapshot.networks[2].ssid, "Cafe Open");
    assert_eq!(snapshot.networks[3].ssid, "Extra Network 39");
    let neighbour = snapshot
        .networks
        .iter()
        .find(|network| network.ssid == "Neighbour Secure")
        .expect("unsaved row with stale has_profile and no matching profile is not saved");
    assert!(!neighbour.saved);
    let cafe = snapshot
        .networks
        .iter()
        .find(|network| network.ssid == "Cafe Open")
        .expect("open row");
    assert!(!cafe.saved && !cafe.security.is_secured());
}

#[test]
fn snapshot_synthesizes_connected_row_and_uses_profile_flag_when_profile_list_fails() {
    let rows = vec![raw(
        "Saved Only",
        true,
        false,
        Some(50),
        Some("Saved Profile"),
        true,
    )];
    let profiles = vec![String::from("Saved Profile")];
    let with_profiles = build_snapshot(None, &rows, &profiles, true, None);
    assert!(with_profiles.networks[0].saved);
    assert_eq!(
        with_profiles.networks[0].profile.as_deref(),
        Some("Saved Profile")
    );
    let best_effort = build_snapshot(None, &rows, &[], false, None);
    assert!(
        best_effort.networks[0].saved,
        "a profile-list failure does not hide saved state"
    );
    let connected = build_snapshot(
        Some(super::model::RawConnection {
            ssid: String::from("Roam"),
            signal: Some(77),
            profile: Some(String::from("Roam")),
            security: WifiSecurity::Wpa2Psk,
        }),
        &rows,
        &[String::from("Roam")],
        true,
        None,
    );
    assert_eq!(connected.networks[0].ssid, "Roam");
    assert!(connected.networks[0].connected && connected.networks[0].saved);
    let mut networks = vec![
        net("Beta", false, WifiSecurity::Open, false, Some(10), None),
        net("Alpha", false, WifiSecurity::Open, false, Some(10), None),
        net(
            "Saved",
            true,
            WifiSecurity::Wpa2Psk,
            false,
            Some(10),
            Some("Saved"),
        ),
        net(
            "Connected",
            false,
            WifiSecurity::Wpa2Psk,
            true,
            Some(10),
            None,
        ),
        net("Strong", false, WifiSecurity::Open, false, Some(90), None),
    ];
    sort_networks(&mut networks);
    let order: Vec<&str> = networks
        .iter()
        .map(|network| network.ssid.as_str())
        .collect();
    assert_eq!(order, ["Connected", "Saved", "Strong", "Alpha", "Beta"]);
}

#[test]
fn profile_xml_escapes_ssid_and_password_and_supports_wpa2_wpa3_modes() {
    assert!(!profile::valid_password("1234567"));
    assert!(profile::valid_password("12345678"));
    assert!(profile::valid_password(
        &"a".repeat(MAX_WIFI_PASSWORD_CHARS)
    ));
    assert!(!profile::valid_password(
        &"a".repeat(MAX_WIFI_PASSWORD_CHARS + 1)
    ));
    assert!(!profile::valid_password("bad\npass123"));
    let wpa2 = profile::build_profile_xml(
        "Cafe & <Guest> \"5G\"",
        WifiSecurity::Wpa2Psk,
        "pass<&>\"word",
        true,
    );
    assert!(wpa2.contains("xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\""));
    assert!(wpa2.contains("<authentication>WPA2PSK</authentication>"));
    assert!(wpa2.contains("<encryption>AES</encryption>"));
    assert!(wpa2.contains("<connectionMode>auto</connectionMode>"));
    assert!(wpa2.contains("<name>Cafe &amp; &lt;Guest&gt; &quot;5G&quot;</name>"));
    assert!(wpa2.contains("<keyMaterial>pass&lt;&amp;&gt;&quot;word</keyMaterial>"));
    assert!(wpa2.contains("<hex>436166652026203C47756573743E2022354722</hex>"));
    let wpa3 =
        profile::build_profile_xml("Office 5G", WifiSecurity::Wpa3Sae, "correct horse", false);
    assert!(wpa3.contains("xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v3\""));
    assert!(wpa3.contains("<authentication>WPA3SAE</authentication>"));
    assert!(wpa3.contains("<connectionMode>manual</connectionMode>"));
    assert_eq!(
        profile::build_profile_xml("Cafe", WifiSecurity::Open, "password123", true),
        ""
    );
    assert_eq!(
        profile::build_profile_xml("Cafe", WifiSecurity::Other, "password123", true),
        ""
    );
    assert_eq!(
        profile::build_profile_xml("Cafe", WifiSecurity::Wpa2Psk, "short", true),
        ""
    );
    let mut secret = String::from(PASSWORD);
    profile::clear_secret(&mut secret);
    assert!(secret.is_empty());
    let capacity = secret.capacity();
    assert!(capacity >= PASSWORD.len());
    // SAFETY: clear_secret zeroed every byte of the live allocation (length and
    // spare capacity) before clearing, so reading all `capacity` bytes is initialized.
    let bytes = unsafe { std::slice::from_raw_parts(secret.as_ptr(), capacity) };
    assert!(
        bytes.iter().all(|&byte| byte == 0),
        "cleared password bytes stay zeroed"
    );

    let mut utf16: Vec<u16> = PASSWORD.encode_utf16().chain([0]).collect();
    let utf16_capacity = utf16.capacity();
    super::real::wipe_wide(&mut utf16);
    assert!(utf16.is_empty());
    // SAFETY: wipe_wide volatile-zeroed every initialized unit before clearing,
    // so reading `utf16_capacity` units from the live allocation is initialized.
    let units = unsafe { std::slice::from_raw_parts(utf16.as_ptr(), utf16_capacity) };
    assert!(
        units.iter().all(|&unit| unit == 0),
        "UTF-16 profile copy is zeroed"
    );
}

#[test]
fn error_display_and_issue_copy_are_explicit() {
    assert!(WifiError::Spawn.to_string().contains("thread"));
    assert!(
        WifiError::Runtime(String::from("denied"))
            .to_string()
            .contains("denied")
    );
    let cases = [
        (WifiIssue::RadioOff, "Wi-Fi is off", false),
        (
            WifiIssue::ServiceStopped,
            "Wi-Fi service is not running",
            false,
        ),
        (
            WifiIssue::ServiceDisabled,
            "Wi-Fi service is disabled",
            false,
        ),
        (WifiIssue::AccessDenied, "Location access is needed", true),
        (WifiIssue::NoAdapter, "No Wi-Fi adapter found", false),
        (WifiIssue::ScanFailed, "Could not scan for networks", false),
        (
            WifiIssue::Other(String::from("detail")),
            "Wi-Fi unavailable",
            false,
        ),
    ];
    for (issue, title, location) in cases {
        assert_eq!(issue.title(), title);
        assert!(!issue.detail().is_empty());
        assert_eq!(issue.needs_location_settings(), location);
    }
    let issue = WifiSnapshot::unavailable("Access denied by Windows");
    assert!(!issue.available);
    assert_eq!(issue.issue, Some(WifiIssue::AccessDenied));
    assert_eq!(
        WifiSnapshot::unavailable("The Windows WLAN service is not running").issue,
        Some(WifiIssue::ServiceStopped)
    );
    assert_eq!(
        WifiSnapshot::with_issue(WifiIssue::ScanFailed).issue,
        Some(WifiIssue::ScanFailed)
    );
    assert!(WifiSnapshot::empty().issue.is_none());
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Recorded {
    Scan,
    ConnectSaved(String),
    ConnectOpen(String),
    SetProfile { scope: ProfileScope, xml: String },
    ConnectProfile(String),
    DeleteProfile(String),
    Disconnect,
    ReadConnection,
    Watching(bool),
}

#[derive(Default)]
struct FakeState {
    reads: VecDeque<Result<WifiSnapshot, WifiIssue>>,
    scans: VecDeque<Result<(), WifiIssue>>,
    connections: VecDeque<Result<Option<String>, String>>,
    set_profiles: VecDeque<Result<(), String>>,
    connect_saved_error: Option<String>,
    connect_open_error: Option<String>,
    connect_profile_error: Option<String>,
    delete_profile_error: Option<String>,
    disconnect_error: Option<String>,
    watch_error: Option<String>,
    watch_sink: Option<super::worker::NotifySink>,
    read_hook: Option<(Sender<WorkerEvent>, WorkerEvent)>,
    recorded: Vec<Recorded>,
}

type InjectQueue = Arc<Mutex<VecDeque<(Sender<WorkerEvent>, WorkerEvent)>>>;

#[derive(Clone)]
struct FakeClock {
    now_ms: Arc<AtomicU64>,
    sleeps: Arc<Mutex<Vec<u64>>>,
    inject: InjectQueue,
}

impl FakeClock {
    fn new() -> Self {
        Self {
            now_ms: Arc::new(AtomicU64::new(0)),
            sleeps: Arc::new(Mutex::new(Vec::new())),
            inject: Arc::new(Mutex::new(VecDeque::new())),
        }
    }

    fn set(&self, now_ms: u64) {
        self.now_ms.store(now_ms, Ordering::SeqCst);
    }

    fn sleep_list(&self) -> Vec<u64> {
        self.sleeps.lock().expect("sleeps lock").clone()
    }

    fn inject_during_sleep(&self, tx: Sender<WorkerEvent>, event: WorkerEvent) {
        self.inject
            .lock()
            .expect("inject lock")
            .push_back((tx, event));
    }
}

struct FakeSleeper {
    clock: FakeClock,
}

impl Sleeper for FakeSleeper {
    fn now_ms(&mut self) -> u64 {
        self.clock.now_ms.load(Ordering::SeqCst)
    }

    fn sleep_ms(&mut self, ms: u64) {
        self.clock.sleeps.lock().expect("sleeps lock").push(ms);
        let next = self.clock.now_ms.load(Ordering::SeqCst).saturating_add(ms);
        self.clock.now_ms.store(next, Ordering::SeqCst);
        let injected = self.clock.inject.lock().expect("inject lock").pop_front();
        if let Some((tx, event)) = injected {
            let _ = tx.send(event);
        }
    }
}

struct FakeBackend {
    state: Arc<Mutex<FakeState>>,
}

impl WlanBackend for FakeBackend {
    fn read(&mut self) -> Result<WifiSnapshot, WifiIssue> {
        let mut state = self.state.lock().expect("state lock");
        if let Some((tx, event)) = state.read_hook.take() {
            let _ = tx.send(event);
        }
        state
            .reads
            .pop_front()
            .unwrap_or_else(|| Err(WifiIssue::Other(String::from("no fake read queued"))))
    }

    fn scan(&mut self) -> Result<(), WifiIssue> {
        let mut state = self.state.lock().expect("state lock");
        state.recorded.push(Recorded::Scan);
        state.scans.pop_front().unwrap_or(Ok(()))
    }

    fn read_connection(&mut self) -> Result<Option<String>, String> {
        let mut state = self.state.lock().expect("state lock");
        state.recorded.push(Recorded::ReadConnection);
        state.connections.pop_front().unwrap_or(Ok(None))
    }

    fn connect_saved(&mut self, profile: &str) -> Result<(), String> {
        let mut state = self.state.lock().expect("state lock");
        state
            .recorded
            .push(Recorded::ConnectSaved(String::from(profile)));
        match &state.connect_saved_error {
            Some(reason) => Err(reason.clone()),
            None => Ok(()),
        }
    }

    fn connect_open(&mut self, ssid: &str) -> Result<(), String> {
        let mut state = self.state.lock().expect("state lock");
        state
            .recorded
            .push(Recorded::ConnectOpen(String::from(ssid)));
        match &state.connect_open_error {
            Some(reason) => Err(reason.clone()),
            None => Ok(()),
        }
    }

    fn set_profile(&mut self, xml: &str, scope: ProfileScope) -> Result<(), String> {
        let mut state = self.state.lock().expect("state lock");
        state.recorded.push(Recorded::SetProfile {
            scope,
            xml: String::from(xml),
        });
        state.set_profiles.pop_front().unwrap_or(Ok(()))
    }

    fn connect_profile(&mut self, profile: &str) -> Result<(), String> {
        let mut state = self.state.lock().expect("state lock");
        state
            .recorded
            .push(Recorded::ConnectProfile(String::from(profile)));
        match &state.connect_profile_error {
            Some(reason) => Err(reason.clone()),
            None => Ok(()),
        }
    }

    fn delete_profile(&mut self, profile: &str) -> Result<(), String> {
        let mut state = self.state.lock().expect("state lock");
        state
            .recorded
            .push(Recorded::DeleteProfile(String::from(profile)));
        match &state.delete_profile_error {
            Some(reason) => Err(reason.clone()),
            None => Ok(()),
        }
    }

    fn disconnect(&mut self) -> Result<(), String> {
        let mut state = self.state.lock().expect("state lock");
        state.recorded.push(Recorded::Disconnect);
        match &state.disconnect_error {
            Some(reason) => Err(reason.clone()),
            None => Ok(()),
        }
    }

    fn set_watching(
        &mut self,
        active: bool,
        sink: super::worker::NotifySink,
    ) -> Result<(), String> {
        let mut state = self.state.lock().expect("state lock");
        state.recorded.push(Recorded::Watching(active));
        if active && let Some(reason) = &state.watch_error {
            return Err(reason.clone());
        }
        state.watch_sink = active.then_some(sink);
        Ok(())
    }
}

struct Harness {
    state: Arc<Mutex<FakeState>>,
    clock: FakeClock,
    events: Sender<WorkerEvent>,
    snapshots: Receiver<WifiSnapshot>,
    handle: Option<JoinHandle<()>>,
}

impl Harness {
    fn start() -> Self {
        let state = Arc::new(Mutex::new(FakeState::default()));
        let clock = FakeClock::new();
        let (event_tx, event_rx) = mpsc::channel();
        let (snapshot_tx, snapshot_rx) = mpsc::channel();
        let backend = FakeBackend {
            state: Arc::clone(&state),
        };
        let sleeper = FakeSleeper {
            clock: clock.clone(),
        };
        let wake = event_tx.clone();
        let handle = std::thread::spawn(move || {
            run_worker(event_rx, wake, snapshot_tx, backend, sleeper);
        });
        Self {
            state,
            clock,
            events: event_tx,
            snapshots: snapshot_rx,
            handle: Some(handle),
        }
    }

    fn send(&self, command: WifiCommand) {
        self.events
            .send(WorkerEvent::Command(command))
            .expect("queue command");
    }

    fn next(&self) -> WifiSnapshot {
        self.snapshots
            .recv_timeout(Duration::from_secs(5))
            .expect("worker snapshot")
    }

    fn queue_reads(&self, reads: impl IntoIterator<Item = Result<WifiSnapshot, WifiIssue>>) {
        self.state.lock().expect("state lock").reads.extend(reads);
    }

    fn recorded(&self) -> Vec<Recorded> {
        self.state.lock().expect("state lock").recorded.clone()
    }

    fn notify(&self) {
        let sink = self
            .state
            .lock()
            .expect("state lock")
            .watch_sink
            .clone()
            .expect("fake backend is watching");
        sink.notify();
    }

    fn stop(mut self) {
        let _ = self.events.send(WorkerEvent::Closed);
        if let Some(handle) = self.handle.take() {
            handle.join().expect("worker stops");
        }
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        let _ = self.events.send(WorkerEvent::Closed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

#[test]
fn worker_refresh_scans_and_maps_issues() {
    let harness = Harness::start();
    harness.queue_reads([Ok(readable())]);
    harness.send(WifiCommand::Refresh);
    let snapshot = harness.next();
    assert!(snapshot.available);
    assert_eq!(snapshot.networks.len(), readable().networks.len());
    assert_eq!(harness.recorded(), vec![Recorded::Scan]);
    harness.stop();

    let harness = Harness::start();
    harness.state.lock().expect("state lock").scans.extend([
        Err(WifiIssue::ScanFailed),
        Err(WifiIssue::ScanFailed),
        Err(WifiIssue::ScanFailed),
    ]);
    harness.queue_reads([Ok(readable())]);
    harness.send(WifiCommand::Refresh);
    let snapshot = harness.next();
    assert_eq!(snapshot.issue, Some(WifiIssue::ScanFailed));
    assert!(
        snapshot.available && !snapshot.networks.is_empty(),
        "a scan failure keeps the readable last list visible"
    );
    assert_eq!(harness.clock.sleep_list(), vec![250, 250]);
    assert_eq!(
        harness
            .recorded()
            .iter()
            .filter(|record| matches!(record, Recorded::Scan))
            .count(),
        3
    );
    harness.stop();

    let harness = Harness::start();
    harness.queue_reads([Err(WifiIssue::RadioOff)]);
    harness.send(WifiCommand::Refresh);
    let snapshot = harness.next();
    assert!(!snapshot.available);
    assert_eq!(snapshot.issue, Some(WifiIssue::RadioOff));
    assert!(snapshot.networks.is_empty());
    harness.stop();

    for issue in [
        WifiIssue::ServiceStopped,
        WifiIssue::ServiceDisabled,
        WifiIssue::AccessDenied,
        WifiIssue::NoAdapter,
        WifiIssue::Other(String::from("driver failed")),
    ] {
        let harness = Harness::start();
        harness.queue_reads([Err(issue.clone())]);
        harness.send(WifiCommand::Refresh);
        let snapshot = harness.next();
        assert!(!snapshot.available);
        assert_eq!(snapshot.issue, Some(issue));
        harness.stop();
    }
}

#[test]
fn worker_scan_retry_is_bounded_and_cancelled_by_a_newer_command() {
    let harness = Harness::start();
    harness
        .state
        .lock()
        .expect("state lock")
        .scans
        .extend([Err(WifiIssue::ScanFailed), Ok(())]);
    harness.queue_reads([Ok(readable())]);
    harness.send(WifiCommand::Refresh);
    let snapshot = harness.next();
    assert!(snapshot.available);
    assert!(snapshot.issue.is_none());
    assert_eq!(harness.clock.sleep_list(), vec![250]);
    harness.stop();

    let harness = Harness::start();
    harness
        .state
        .lock()
        .expect("state lock")
        .scans
        .extend([Err(WifiIssue::ScanFailed), Ok(())]);
    harness.clock.inject_during_sleep(
        harness.events.clone(),
        WorkerEvent::Command(WifiCommand::Refresh),
    );
    harness.queue_reads([Ok(readable())]);
    harness.send(WifiCommand::Refresh);
    let snapshot = harness.next();
    assert!(
        snapshot.available && snapshot.issue.is_none(),
        "the superseded scan answer is dropped and the newer Refresh answers"
    );
    assert_eq!(
        harness.clock.sleep_list(),
        vec![250],
        "the superseded generation did not keep retrying"
    );
    harness.stop();
}

#[test]
fn worker_stale_generation_is_dropped_when_a_read_queues_another_command() {
    let harness = Harness::start();
    let stale = WifiSnapshot::with_issue(WifiIssue::ScanFailed);
    let fresh = readable();
    harness.queue_reads([Ok(stale), Ok(fresh.clone())]);
    {
        let mut state = harness.state.lock().expect("state lock");
        state.read_hook = Some((
            harness.events.clone(),
            WorkerEvent::Command(WifiCommand::Refresh),
        ));
    }
    harness.send(WifiCommand::Refresh);
    let answered = harness.next();
    assert_eq!(
        answered, fresh,
        "only the newest generation reaches the shell"
    );
    assert!(
        harness.snapshots.try_recv().is_err(),
        "the superseded answer is dropped"
    );
    harness.stop();
}

#[test]
fn worker_watching_starts_stops_with_notifications_and_channel_drop() {
    let harness = Harness::start();
    harness.queue_reads([Ok(readable()), Ok(readable())]);
    harness.send(WifiCommand::SetWatching { active: true });
    harness.send(WifiCommand::Refresh);
    let _ = harness.next();
    assert_eq!(
        harness.recorded(),
        vec![Recorded::Watching(true), Recorded::Scan]
    );

    // Two notifications in one burst coalesce into one read.
    harness.notify();
    harness.notify();
    let coalesced = harness.next();
    assert!(coalesced.available);
    assert_eq!(
        harness.recorded(),
        vec![Recorded::Watching(true), Recorded::Scan]
    );

    harness.send(WifiCommand::SetWatching { active: false });
    harness.queue_reads([Ok(readable())]);
    harness.send(WifiCommand::Refresh);
    let _ = harness.next();
    assert!(
        harness.recorded().contains(&Recorded::Watching(false)),
        "collapse unregisters the watcher"
    );
    // Notifications after watching stops are ignored and send no snapshot.
    let after_stop = harness.recorded().len();
    harness.send(WifiCommand::Refresh);
    let _ = harness.next();
    assert_eq!(harness.recorded().len(), after_stop + 1);
    harness.stop();

    // Dropping the command channel stops the worker and unregisters the watcher.
    let harness = Harness::start();
    harness.queue_reads([Ok(readable())]);
    harness.send(WifiCommand::SetWatching { active: true });
    harness.send(WifiCommand::Refresh);
    let _ = harness.next();
    let state = Arc::clone(&harness.state);
    let mut harness = harness;
    let _ = harness.events.send(WorkerEvent::Closed);
    harness
        .handle
        .take()
        .expect("worker handle")
        .join()
        .expect("worker joins");
    assert_eq!(
        state.lock().expect("state lock").recorded.last(),
        Some(&Recorded::Watching(false)),
        "channel drop stops watching"
    );
}

#[test]
fn worker_watcher_failure_reports_a_bounded_notice() {
    let harness = Harness::start();
    {
        let mut state = harness.state.lock().expect("state lock");
        state.watch_error = Some(String::from("notification registration failed"));
    }
    harness.queue_reads([Ok(readable())]);
    harness.send(WifiCommand::Refresh);
    let first = harness.next();
    assert!(first.available, "the refresh answer is readable");
    harness.send(WifiCommand::SetWatching { active: true });
    let notice = harness.next();
    assert!(notice.available, "the notice keeps the readable list");
    assert!(
        notice
            .reason
            .as_deref()
            .is_some_and(|reason| reason.contains("Live Wi-Fi updates are unavailable")),
        "watcher failure is reported honestly: {:?}",
        notice.reason
    );
    harness.stop();
}

#[test]
fn worker_connect_saved_validates_fresh_snapshot_and_sets_connecting_window() {
    let harness = Harness::start();
    let before = readable();
    let after = WifiSnapshot {
        available: true,
        connected: None,
        networks: before.networks.clone(),
        reason: None,
        issue: None,
        connecting: None,
    };
    harness.queue_reads([Ok(before.clone()), Ok(after.clone())]);
    harness.send(WifiCommand::ConnectSaved {
        profile: String::from("HomeNet"),
    });
    let snapshot = harness.next();
    assert!(snapshot.available);
    assert_eq!(snapshot.connecting.as_deref(), Some("HomeNet"));
    assert_eq!(
        harness.recorded(),
        vec![Recorded::ConnectSaved(String::from("HomeNet"))]
    );
    assert_eq!(
        harness.clock.sleep_list(),
        Vec::<u64>::new(),
        "saved connect uses no poll"
    );

    // The connecting note expires after 16 seconds on the injected clock.
    harness.clock.set(16_000);
    harness.queue_reads([Ok(after.clone())]);
    harness.send(WifiCommand::Refresh);
    let expired = harness.next();
    assert!(
        expired.connecting.is_none(),
        "16 s connecting window expires"
    );
    harness.stop();

    // Unknown or unsaved profile is refused before touching WlanConnect.
    let harness = Harness::start();
    harness.queue_reads([Ok(readable())]);
    harness.send(WifiCommand::ConnectSaved {
        profile: String::from("Neighbour"),
    });
    let refused = harness.next();
    assert!(refused.available);
    assert!(
        refused
            .reason
            .as_deref()
            .is_some_and(|reason| reason.contains("not saved")),
        "unsaved profile refusal: {:?}",
        refused.reason
    );
    assert!(harness.recorded().is_empty(), "no WlanConnect on refusal");
    harness.stop();

    // Connected snapshot confirms and clears the connecting state.
    let harness = Harness::start();
    let mut connected_after = after;
    connected_after.connected = Some(WifiConnection {
        ssid: String::from("HomeNet"),
        signal: Some(88),
    });
    harness.queue_reads([Ok(readable()), Ok(connected_after)]);
    harness.send(WifiCommand::ConnectSaved {
        profile: String::from("HomeNet"),
    });
    let confirmed = harness.next();
    assert!(
        confirmed.connecting.is_none(),
        "a confirming snapshot clears connecting"
    );
    assert_eq!(
        confirmed.connected.as_ref().map(|c| c.ssid.as_str()),
        Some("HomeNet")
    );
    harness.stop();
}

#[test]
fn worker_connect_saved_failure_reports_notice() {
    let harness = Harness::start();
    {
        let mut state = harness.state.lock().expect("state lock");
        state.connect_saved_error = Some(String::from("network is not available"));
    }
    harness.queue_reads([Ok(readable()), Ok(readable())]);
    harness.send(WifiCommand::ConnectSaved {
        profile: String::from("HomeNet"),
    });
    let snapshot = harness.next();
    assert!(snapshot.available);
    assert!(
        snapshot
            .reason
            .as_deref()
            .is_some_and(|reason| reason.contains("could not join Wi-Fi")),
        "{:?}",
        snapshot.reason
    );
    assert!(snapshot.connecting.is_none());
    harness.stop();
}

#[test]
fn worker_connect_open_validates_network_kind_and_records_ssid() {
    let harness = Harness::start();
    let before = readable();
    harness.queue_reads([Ok(before.clone()), Ok(before.clone())]);
    harness.send(WifiCommand::ConnectOpen {
        ssid: String::from("Cafe Open"),
    });
    let snapshot = harness.next();
    assert_eq!(snapshot.connecting.as_deref(), Some("Cafe Open"));
    assert_eq!(
        harness.recorded(),
        vec![Recorded::ConnectOpen(String::from("Cafe Open"))]
    );
    harness.stop();

    for (ssid, expect) in [
        ("Cafe Secure", "needs a password"),
        ("Unknown", "no longer available"),
    ] {
        let harness = Harness::start();
        harness.queue_reads([Ok(readable())]);
        harness.send(WifiCommand::ConnectOpen {
            ssid: String::from(ssid),
        });
        let snapshot = harness.next();
        assert!(
            snapshot
                .reason
                .as_deref()
                .is_some_and(|reason| reason.contains(expect)),
            "{ssid}: {:?}",
            snapshot.reason
        );
        assert!(harness.recorded().is_empty());
        harness.stop();
    }
}

#[test]
fn worker_connect_secured_provisions_profile_polls_and_keeps_profile_on_success() {
    let harness = Harness::start();
    let before = readable();
    let mut after = before.clone();
    after.connected = Some(WifiConnection {
        ssid: String::from("Cafe Secure"),
        signal: Some(70),
    });
    after.networks = before
        .networks
        .iter()
        .map(|network| {
            if network.ssid == "Cafe Secure" {
                net(
                    "Cafe Secure",
                    true,
                    WifiSecurity::Wpa2Psk,
                    true,
                    Some(70),
                    Some("Cafe Secure"),
                )
            } else {
                network.clone()
            }
        })
        .collect();
    harness.queue_reads([Ok(before), Ok(after.clone())]);
    harness
        .state
        .lock()
        .expect("state lock")
        .connections
        .extend([Ok(None), Ok(None), Ok(Some(String::from("Cafe Secure")))]);
    harness.send(WifiCommand::ConnectSecured {
        ssid: String::from("Cafe Secure"),
        password: String::from(PASSWORD),
        connect_automatically: true,
    });
    let snapshot = harness.next();
    assert_eq!(
        snapshot.connected.as_ref().map(|c| c.ssid.as_str()),
        Some("Cafe Secure")
    );
    let recorded = harness.recorded();
    assert_eq!(recorded.len(), 5, "{recorded:?}");
    match &recorded[0] {
        Recorded::SetProfile { scope, xml } => {
            assert_eq!(*scope, ProfileScope::AllUsers);
            assert!(xml.contains("<authentication>WPA2PSK</authentication>"));
            assert!(xml.contains("<connectionMode>auto</connectionMode>"));
            assert!(xml.contains("<name>Cafe Secure</name>"));
            assert!(xml.contains("S3cret!Pass&amp;&lt;word&gt;"));
        }
        other => panic!("expected SetProfile, got {other:?}"),
    }
    assert_eq!(
        recorded[1],
        Recorded::ConnectProfile(String::from("Cafe Secure"))
    );
    assert_eq!(recorded[2], Recorded::ReadConnection);
    assert_eq!(recorded[3], Recorded::ReadConnection);
    assert_eq!(recorded[4], Recorded::ReadConnection);
    assert_eq!(
        harness.clock.sleep_list(),
        vec![WIFI_POLL_INTERVAL_MS; 3],
        "poll every 700 ms until association"
    );
    let debug = format!("{snapshot:?}");
    assert!(
        !debug.contains(PASSWORD),
        "password never in snapshot: {debug}"
    );
    harness.stop();
}

#[test]
fn worker_connect_secured_falls_back_to_user_profile_and_supports_wpa3() {
    let harness = Harness::start();
    {
        let mut state = harness.state.lock().expect("state lock");
        state
            .set_profiles
            .extend([Err(String::from("all-users write denied")), Ok(())]);
        state
            .connections
            .push_back(Ok(Some(String::from("Cafe Wpa3"))));
    }
    harness.queue_reads([Ok(readable()), Ok(readable())]);
    harness.send(WifiCommand::ConnectSecured {
        ssid: String::from("Cafe Wpa3"),
        password: String::from("wpa3 passphrase"),
        connect_automatically: false,
    });
    let _ = harness.next();
    let recorded = harness.recorded();
    let scopes: Vec<ProfileScope> = recorded
        .iter()
        .filter_map(|record| match record {
            Recorded::SetProfile { scope, xml } => {
                assert!(xml.contains("<authentication>WPA3SAE</authentication>"));
                assert!(xml.contains("<connectionMode>manual</connectionMode>"));
                Some(*scope)
            }
            _ => None,
        })
        .collect();
    assert_eq!(scopes, vec![ProfileScope::AllUsers, ProfileScope::User]);
    assert!(recorded.contains(&Recorded::ConnectProfile(String::from("Cafe Wpa3"))));
    assert!(
        !recorded
            .iter()
            .any(|record| matches!(record, Recorded::DeleteProfile(_))),
        "successful join keeps the new profile"
    );
    harness.stop();
}

#[test]
fn worker_connect_secured_timeout_rolls_back_temporary_profile() {
    let harness = Harness::start();
    harness.queue_reads([Ok(readable()), Ok(readable())]);
    harness.send(WifiCommand::ConnectSecured {
        ssid: String::from("Cafe Secure"),
        password: String::from(PASSWORD),
        connect_automatically: true,
    });
    let snapshot = harness.next();
    assert!(snapshot.available);
    let reason = snapshot.reason.clone().unwrap_or_default();
    assert!(reason.contains("timed out"), "{reason}");
    assert!(!reason.contains(PASSWORD));
    let debug = format!("{snapshot:?}");
    assert!(
        !debug.contains(PASSWORD),
        "password never in errors: {debug}"
    );
    assert!(snapshot.connecting.is_none());
    let sleeps = harness.clock.sleep_list();
    assert_eq!(
        sleeps.iter().sum::<u64>(),
        WIFI_POLL_TIMEOUT_MS,
        "poll is bounded to 15 s"
    );
    assert!(sleeps.iter().all(|&ms| ms <= WIFI_POLL_INTERVAL_MS));
    assert!(
        sleeps
            .iter()
            .filter(|&&ms| ms == WIFI_POLL_INTERVAL_MS)
            .count()
            >= 21
    );
    assert!(
        harness
            .recorded()
            .contains(&Recorded::DeleteProfile(String::from("Cafe Secure"))),
        "timeout rolls back the temporary profile"
    );
    harness.stop();
}

#[test]
fn worker_connect_secured_connect_failure_rolls_back_and_reports_rollback_failure() {
    let harness = Harness::start();
    {
        let mut state = harness.state.lock().expect("state lock");
        state.connect_profile_error = Some(String::from("association failed"));
        state.delete_profile_error = Some(String::from("profile is busy"));
    }
    harness.queue_reads([Ok(readable()), Ok(readable())]);
    harness.send(WifiCommand::ConnectSecured {
        ssid: String::from("Cafe Secure"),
        password: String::from(PASSWORD),
        connect_automatically: true,
    });
    let snapshot = harness.next();
    let reason = snapshot.reason.clone().unwrap_or_default();
    assert!(reason.contains("association failed"), "{reason}");
    assert!(
        reason.contains("temporary profile could not be removed"),
        "rollback failure is honest: {reason}"
    );
    assert!(snapshot.connecting.is_none());
    assert_eq!(
        harness.clock.sleep_list(),
        Vec::<u64>::new(),
        "no poll after connect failure"
    );
    assert!(
        harness
            .recorded()
            .contains(&Recorded::DeleteProfile(String::from("Cafe Secure")))
    );
    let debug = format!("{snapshot:?}");
    assert!(!debug.contains(PASSWORD));
    harness.stop();
}

#[test]
fn worker_connect_secured_cancels_poll_rolls_back_and_answers_the_newer_command() {
    let harness = Harness::start();
    harness.clock.inject_during_sleep(
        harness.events.clone(),
        WorkerEvent::Command(WifiCommand::Refresh),
    );
    harness.queue_reads([Ok(readable()), Ok(readable()), Ok(readable())]);
    harness.send(WifiCommand::ConnectSecured {
        ssid: String::from("Cafe Secure"),
        password: String::from(PASSWORD),
        connect_automatically: true,
    });
    let snapshot = harness.next();
    assert!(
        snapshot.available && snapshot.reason.is_none() && snapshot.connecting.is_none(),
        "the newer Refresh answers, not the cancelled join: {snapshot:?}"
    );
    assert_eq!(
        harness.clock.sleep_list(),
        vec![WIFI_POLL_INTERVAL_MS],
        "cancellation stops the poll on the first step"
    );
    let recorded = harness.recorded();
    assert!(recorded.contains(&Recorded::DeleteProfile(String::from("Cafe Secure"))));
    assert_eq!(
        recorded
            .iter()
            .filter(|record| matches!(record, Recorded::Scan))
            .count(),
        1,
        "the queued Refresh rescans after the cancel"
    );
    assert!(
        !recorded.contains(&Recorded::ReadConnection),
        "the cancelled join never probes after cancellation"
    );
    harness.stop();
}

#[test]
fn worker_refuses_other_auth_and_invalid_passwords_without_os_writes() {
    for ssid in ["Cafe Secure", "Cafe Wpa3", "Corp WPA", "HomeNet", "Unknown"] {
        let harness = Harness::start();
        harness.queue_reads([Ok(readable())]);
        harness.send(WifiCommand::ConnectSecured {
            ssid: String::from(ssid),
            password: String::from("short"),
            connect_automatically: true,
        });
        let snapshot = harness.next();
        let reason = snapshot.reason.clone().unwrap_or_default();
        assert!(
            reason.contains("8 to 63"),
            "{ssid} short password refuses validation first: {reason}"
        );
        assert!(harness.recorded().is_empty());
        harness.stop();
    }

    let harness = Harness::start();
    harness.queue_reads([Ok(readable())]);
    harness.send(WifiCommand::ConnectSecured {
        ssid: String::from("Corp WPA"),
        password: String::from(PASSWORD),
        connect_automatically: true,
    });
    let snapshot = harness.next();
    assert!(
        snapshot
            .reason
            .as_deref()
            .is_some_and(|reason| reason.contains("Windows Settings")),
        "other auth redirects to Settings: {:?}",
        snapshot.reason
    );
    assert!(
        harness.recorded().is_empty(),
        "no profile write for WPA/WEP/Enterprise"
    );
    harness.stop();

    for ssid in ["HomeNet", "Cafe Open"] {
        let harness = Harness::start();
        harness.queue_reads([Ok(readable())]);
        harness.send(WifiCommand::ConnectSecured {
            ssid: String::from(ssid),
            password: String::from(PASSWORD),
            connect_automatically: true,
        });
        let snapshot = harness.next();
        assert!(snapshot.reason.is_some(), "{ssid}");
        assert!(harness.recorded().is_empty(), "{ssid}");
        harness.stop();
    }
}

#[test]
fn worker_forget_validates_saved_profile_and_deletes() {
    let harness = Harness::start();
    harness.queue_reads([Ok(readable()), Ok(readable())]);
    harness.send(WifiCommand::Forget {
        profile: String::from("HomeNet"),
    });
    let snapshot = harness.next();
    assert!(snapshot.available);
    assert_eq!(
        harness.recorded(),
        vec![Recorded::DeleteProfile(String::from("HomeNet"))]
    );
    harness.stop();

    for profile in ["Neighbour", "Cafe Secure", " "] {
        let harness = Harness::start();
        harness.queue_reads([Ok(readable())]);
        harness.send(WifiCommand::Forget {
            profile: String::from(profile),
        });
        let snapshot = harness.next();
        assert!(snapshot.reason.is_some(), "{profile}");
        assert!(harness.recorded().is_empty(), "{profile}");
        harness.stop();
    }

    let harness = Harness::start();
    {
        let mut state = harness.state.lock().expect("state lock");
        state.delete_profile_error = Some(String::from("profile is in use"));
    }
    harness.queue_reads([Ok(readable()), Ok(readable())]);
    harness.send(WifiCommand::Forget {
        profile: String::from("HomeNet"),
    });
    let snapshot = harness.next();
    assert!(
        snapshot
            .reason
            .as_deref()
            .is_some_and(|reason| reason.contains("could not forget"))
    );
    harness.stop();
}

#[test]
fn worker_disconnect_reports_success_and_failure() {
    let harness = Harness::start();
    harness.queue_reads([Ok(readable())]);
    harness.send(WifiCommand::Disconnect);
    let snapshot = harness.next();
    assert!(snapshot.available && snapshot.reason.is_none());
    assert_eq!(harness.recorded(), vec![Recorded::Disconnect]);
    harness.stop();

    let harness = Harness::start();
    {
        let mut state = harness.state.lock().expect("state lock");
        state.disconnect_error = Some(String::from("not connected"));
    }
    harness.queue_reads([Ok(readable()), Ok(readable())]);
    harness.send(WifiCommand::Disconnect);
    let snapshot = harness.next();
    assert!(
        snapshot
            .reason
            .as_deref()
            .is_some_and(|reason| reason.contains("could not disconnect"))
    );
    harness.stop();
}

#[test]
fn worker_errors_never_include_the_password_and_command_debug_redacts_it() {
    let mut command = WifiCommand::ConnectSecured {
        ssid: String::from("Cafe Secure"),
        password: String::from(PASSWORD),
        connect_automatically: true,
    };
    let debug = format!("{command:?}");
    assert!(!debug.contains(PASSWORD), "{debug}");
    assert!(debug.contains("[redacted]"));
    assert!(!format!("{command:?}").contains("S3cret"));
    command.wipe_secret();
    match &command {
        WifiCommand::ConnectSecured { password, .. } => {
            assert!(
                password.is_empty(),
                "an undeliverable secured command wipes its passphrase"
            );
        }
        _ => panic!("the secured command keeps its variant"),
    }

    let harness = Harness::start();
    {
        let mut state = harness.state.lock().expect("state lock");
        state
            .set_profiles
            .push_back(Err(String::from("profile rejected")));
        state
            .set_profiles
            .push_back(Err(String::from("profile rejected for user")));
    }
    harness.queue_reads([Ok(readable()), Ok(readable())]);
    harness.send(WifiCommand::ConnectSecured {
        ssid: String::from("Cafe Secure"),
        password: String::from(PASSWORD),
        connect_automatically: true,
    });
    let snapshot = harness.next();
    let debug = format!("{snapshot:?}");
    assert!(!debug.contains(PASSWORD));
    assert!(!debug.contains("S3cret"));
    assert!(
        snapshot
            .reason
            .as_deref()
            .is_some_and(|reason| reason.contains("could not save"))
    );
    harness.stop();
}

#[test]
fn worker_stops_when_snapshot_receiver_closes() {
    let state = Arc::new(Mutex::new(FakeState::default()));
    state
        .lock()
        .expect("state lock")
        .reads
        .push_back(Ok(readable()));
    let (event_tx, event_rx) = mpsc::channel();
    let (snapshot_tx, snapshot_rx) = mpsc::channel();
    let backend = FakeBackend {
        state: Arc::clone(&state),
    };
    let sleeper = FakeSleeper {
        clock: FakeClock::new(),
    };
    let wake = event_tx.clone();
    let handle = std::thread::spawn(move || {
        run_worker(event_rx, wake, snapshot_tx, backend, sleeper);
    });
    drop(snapshot_rx);
    let _ = event_tx.send(WorkerEvent::Command(WifiCommand::Refresh));
    handle
        .join()
        .expect("closed snapshot channel stops the worker");
    assert!(
        state
            .lock()
            .expect("state lock")
            .recorded
            .contains(&Recorded::Scan)
    );
}
