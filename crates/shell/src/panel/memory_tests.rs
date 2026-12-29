//! Unit tests for the gated Memory & storage System panel.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};

use openotch_platform::memory::{
    DeepCleanReport, DeepStep, MemoryStatus, ProcessMemory, TrimReport,
};
use openotch_platform::memory_service::{MemoryCommand, MemoryEvent, MemoryOperation};
use openotch_platform::storage::{CleanReport, StorageReport};
use openotch_ui::rune::{Env, Runtime, Tx};
use openotch_ui::tokens;

use super::memory::{
    MemoryBusy, MemoryPanelState, clean_storage_notice, deep_clean_notice, error_notice,
    format_app_mb, format_freed, format_mb, format_ram_detail, format_ram_percent, trim_notice,
    usage_fraction,
};
use crate::config::{Extras, Theme};
use crate::notch::{NotchState, PanelTab, Visibility, poll, view};

fn viewport() -> (f32, f32) {
    (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0)
}

fn element(rt: &Runtime<NotchState>, key: &str) -> Option<openotch_ui::rune::ElementInfo> {
    rt.elements()
        .into_iter()
        .find(|candidate| candidate.key.as_deref() == Some(key))
}

fn key_text(rt: &Runtime<NotchState>, key: &str) -> Option<String> {
    element(rt, key).and_then(|entry| entry.text)
}

fn has_text(rt: &Runtime<NotchState>, wanted: &str) -> bool {
    rt.elements()
        .iter()
        .any(|entry| entry.text.as_deref() == Some(wanted))
}

fn press(rt: &mut Runtime<NotchState>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

fn runtime(state: NotchState) -> Runtime<NotchState> {
    let mut rt = Runtime::new(state, view, viewport(), Env::new(true, 1.0));
    rt.frame(0.0);
    rt
}

fn fake_channels() -> (
    Sender<MemoryCommand>,
    Receiver<MemoryCommand>,
    Sender<MemoryEvent>,
    Receiver<MemoryEvent>,
) {
    let (command_tx, command_rx) = mpsc::channel();
    let (event_tx, event_rx) = mpsc::channel();
    (command_tx, command_rx, event_tx, event_rx)
}

fn gated_state(extras: Extras) -> (NotchState, Receiver<MemoryCommand>, Sender<MemoryEvent>) {
    let (command_tx, command_rx, event_tx, event_rx) = fake_channels();
    let mut memory = MemoryPanelState::scene_fixture();
    memory.attach(command_tx, event_rx);
    let state = NotchState {
        visibility: Visibility::Open,
        panel: PanelTab::System,
        extras,
        memory_panel: memory,
        ..Default::default()
    };
    (state, command_rx, event_tx)
}

fn both_gates() -> Extras {
    Extras {
        memory_panel: true,
        storage_cleaner: true,
        ..Extras::default()
    }
}

fn fixture_status() -> MemoryStatus {
    MemoryStatus {
        total_bytes: 16 * 1024 * 1024 * 1024,
        available_bytes: 6 * 1024 * 1024 * 1024,
        used_bytes: 10 * 1024 * 1024 * 1024,
        load_percent: 63,
    }
}

#[test]
fn ram_format_helpers_render_percent_gb_and_fraction() {
    assert_eq!(format_ram_percent(63), "63% RAM");
    assert_eq!(format_ram_percent(0), "0% RAM");
    assert_eq!(format_ram_percent(120), "100% RAM");
    assert_eq!(
        format_ram_detail(&fixture_status()),
        "10.0 of 16.0 GB used - 6.0 GB free"
    );
    assert!((usage_fraction(&fixture_status()) - 0.625).abs() < 0.0001);
    assert_eq!(
        usage_fraction(&MemoryStatus {
            total_bytes: 0,
            available_bytes: 0,
            used_bytes: 0,
            load_percent: 0,
        }),
        0.0
    );
}

#[test]
fn storage_and_app_size_helpers_render_mb_and_gb() {
    let mib = 1024 * 1024;
    let gib = 1024 * mib;
    assert_eq!(format_mb(312 * mib + 409_600), "312.4 MB");
    assert_eq!(format_mb(0), "0.0 MB");
    assert_eq!(format_app_mb(742 * mib + 200 * 1024), "742 MB");
    assert_eq!(format_app_mb(0), "0 MB");
    assert_eq!(format_freed(512 * mib), "512.0 MB");
    assert_eq!(format_freed(2 * gib), "2.0 GB");
}

#[test]
fn notice_helpers_are_honest_about_skips_elevation_and_errors() {
    assert_eq!(
        trim_notice(&TrimReport {
            processes: 32,
            processes_failed: 0,
            deep: DeepCleanReport::default(),
            freed_estimate_bytes: 1_300_000_000,
        }),
        "Trimmed 32 apps - freed about 1.2 GB"
    );
    assert_eq!(
        trim_notice(&TrimReport {
            processes: 10,
            processes_failed: 3,
            deep: DeepCleanReport::default(),
            freed_estimate_bytes: 128 * 1024 * 1024,
        }),
        "Trimmed 10 apps (3 skipped) - freed about 128.0 MB"
    );
    let steps = vec![
        DeepStep {
            name: "standby list",
            ok: true,
            detail: String::new(),
        },
        DeepStep {
            name: "file cache",
            ok: false,
            detail: String::from("denied"),
        },
    ];
    assert_eq!(
        deep_clean_notice(&DeepCleanReport {
            steps: steps.clone(),
            elevated: false,
        }),
        "Deep clean needs administrator (1 of 2 steps ok)"
    );
    assert_eq!(
        deep_clean_notice(&DeepCleanReport {
            steps,
            elevated: true,
        }),
        "Deep clean: 1 of 2 steps ok"
    );
    assert_eq!(
        deep_clean_notice(&DeepCleanReport::default()),
        "Deep clean ran no steps"
    );
    assert_eq!(
        clean_storage_notice(&CleanReport {
            deleted_files: 13,
            skipped_locked: 2,
            skipped_recent: 1,
            freed_bytes: 48 * 1024 * 1024 + 209_715,
        }),
        "Deleted 13 files - freed 48.2 MB (2 locked) (1 recent kept)"
    );
    assert_eq!(
        clean_storage_notice(&CleanReport {
            deleted_files: 1,
            skipped_locked: 0,
            skipped_recent: 0,
            freed_bytes: 1024 * 1024,
        }),
        "Deleted 1 file - freed 1.0 MB"
    );
    assert_eq!(
        error_notice(MemoryOperation::Trim, "access denied"),
        "Could not clean RAM: access denied"
    );
    assert_eq!(
        error_notice(MemoryOperation::ScanStorage, "no temp directory"),
        "Could not scan storage: no temp directory"
    );
}

#[test]
fn gate_off_keeps_the_old_system_view_and_spawns_no_service() {
    let state = NotchState {
        visibility: Visibility::Open,
        panel: PanelTab::System,
        ..Default::default()
    };
    let rt = runtime(state);
    assert!(element(&rt, "system-cpu").is_some(), "old CPU tile stays");
    assert!(
        element(&rt, "system-memory").is_some(),
        "old Memory tile stays"
    );
    assert!(element(&rt, "system-battery").is_some());
    assert!(
        rt.find("memory-panel").is_none(),
        "gate off has no memory panel"
    );
    assert!(rt.find("memory-panel-scroll-area").is_none());
    assert!(
        rt.find("memory-clean").is_none(),
        "gate off has no Clean RAM"
    );
    assert!(
        rt.find("storage-scan").is_none(),
        "gate off has no storage card"
    );

    let mut panel = MemoryPanelState::default();
    let spawned = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&spawned);
    let changed = panel.ensure_service(false, move || {
        flag.store(true, Ordering::SeqCst);
        let (command_tx, _command_rx) = mpsc::channel();
        let (_event_tx, event_rx) = mpsc::channel();
        Ok((command_tx, event_rx))
    });
    assert!(!changed, "gate off attaches nothing");
    assert!(
        !spawned.load(Ordering::SeqCst),
        "gate off must never call the service starter"
    );
    assert!(panel.command_tx.is_none());
    assert!(
        panel
            .event_rx
            .lock()
            .expect("event receiver slot")
            .is_none()
    );
}

#[test]
fn ensure_service_starts_once_while_enabled_and_detaches_when_disabled() {
    let mut panel = MemoryPanelState::default();
    let started = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&started);
    assert!(
        panel.ensure_service(true, move || {
            flag.store(true, Ordering::SeqCst);
            let (command_tx, _command_rx) = mpsc::channel();
            let (_event_tx, event_rx) = mpsc::channel();
            Ok((command_tx, event_rx))
        }),
        "first enable attaches"
    );
    assert!(started.load(Ordering::SeqCst));
    assert!(
        !panel.ensure_service(true, || panic!("an attached worker is not started twice")),
        "second enable leaves the worker attached"
    );
    assert!(panel.command_tx.is_some());
    assert!(
        panel.ensure_service(false, || panic!("a disabled gate never spawns")),
        "gate off detaches the attached worker"
    );
    assert!(panel.command_tx.is_none());
    assert!(
        panel
            .event_rx
            .lock()
            .expect("event receiver slot")
            .is_none()
    );
    // A failed start is reported once, not retried every frame.
    let mut failing = MemoryPanelState::default();
    assert!(failing.ensure_service(true, || Err(String::from("spawn failed"))));
    assert_eq!(
        failing.notice.as_deref(),
        Some("Memory service unavailable: spawn failed")
    );
    assert!(failing.notice_error);
    assert!(!failing.ensure_service(true, || panic!("a recorded failure is not retried")));
}

#[test]
fn gate_off_poll_sends_no_command_and_drains_nothing() {
    let (command_tx, command_rx, event_tx, event_rx) = fake_channels();
    let mut state = NotchState {
        visibility: Visibility::Open,
        panel: PanelTab::System,
        ..Default::default()
    };
    state.memory_panel.attach(command_tx, event_rx);
    let mut tx = Tx::default();
    let _ = poll(&mut state, 0.0, &mut tx);
    let _ = poll(&mut state, 1.0, &mut tx);
    assert!(
        command_rx.try_recv().is_err(),
        "gate off must not request a refresh"
    );
    event_tx
        .send(MemoryEvent::Status(fixture_status()))
        .expect("queue a stray event");
    let _ = poll(&mut state, 2.0, &mut tx);
    assert!(
        state.memory_panel.status.is_none(),
        "gate off never drains the memory queue"
    );
    assert!(!state.memory_panel.refresh_requested);
    assert_eq!(state.memory_panel.busy, MemoryBusy::Idle);
}

#[test]
fn gate_on_renders_usage_apps_storage_and_buttons() {
    let extras = Extras {
        memory_auto_clean: true,
        memory_auto_threshold: 82,
        ..both_gates()
    };
    let (state, _command_rx, _event_tx) = gated_state(extras);
    let rt = runtime(state);
    assert!(element(&rt, "memory-panel-scroll-area").is_some());
    assert!(element(&rt, "memory-panel").is_some());
    assert_eq!(key_text(&rt, "memory-usage").as_deref(), Some("63% RAM"));
    assert_eq!(
        key_text(&rt, "memory-usage-detail").as_deref(),
        Some("10.0 of 16.0 GB used - 6.0 GB free")
    );
    for key in [
        "memory-clean",
        "memory-deep-clean",
        "storage-scan",
        "storage-clean",
    ] {
        let button = element(&rt, key).unwrap_or_else(|| panic!("missing {key}"));
        assert_eq!(button.role, "button", "{key} is a button");
        assert!(button.focusable, "{key} is enabled while idle");
        assert!(
            (button.rect[3] - tokens::MEMORY_ACTION_HEIGHT).abs() < 0.6,
            "{key} is a 28 pt pill: {:?}",
            button.rect
        );
    }
    assert!(element(&rt, "memory-apps").is_some());
    for index in 0..5 {
        assert!(
            element(&rt, &format!("memory-app-{index}")).is_some(),
            "app row {index} renders"
        );
    }
    assert!(
        element(&rt, "memory-app-5").is_none(),
        "at most five app rows"
    );
    assert!(has_text(&rt, "chrome.exe"));
    assert!(has_text(&rt, "742 MB"));
    assert!(has_text(&rt, "312.4 MB reclaimable (48 files)"));
    assert!(element(&rt, "memory-storage").is_some());
    assert_eq!(
        key_text(&rt, "memory-notice").as_deref(),
        Some("Trimmed 32 apps - freed about 1.2 GB")
    );
    assert_eq!(
        key_text(&rt, "memory-auto-clean").as_deref(),
        Some("Auto-clean: On above 82%")
    );
}

#[test]
fn gate_on_memory_panel_renders_in_every_theme() {
    for theme in [Theme::Ios, Theme::Material, Theme::Haze, Theme::Nthing] {
        let (mut state, _command_rx, _event_tx) = gated_state(both_gates());
        state.theme = theme;
        let rt = runtime(state);
        for key in [
            "memory-panel-scroll-area",
            "memory-panel",
            "memory-usage",
            "memory-clean",
            "memory-deep-clean",
            "memory-apps",
            "memory-app-0",
            "memory-storage",
            "storage-scan",
            "storage-clean",
            "memory-notice",
        ] {
            assert!(element(&rt, key).is_some(), "{theme:?} missing {key}");
        }
    }
}

#[test]
fn storage_section_hides_with_an_honest_hint_when_storage_cleaner_is_off() {
    let extras = Extras {
        memory_panel: true,
        memory_auto_clean: false,
        storage_cleaner: false,
        ..Extras::default()
    };
    let (state, _command_rx, _event_tx) = gated_state(extras);
    let rt = runtime(state);
    assert!(element(&rt, "memory-panel").is_some());
    assert!(element(&rt, "storage-scan").is_none());
    assert!(element(&rt, "storage-clean").is_none());
    assert_eq!(
        key_text(&rt, "memory-storage").as_deref(),
        Some("Enable Storage cleaner in Settings > Extras")
    );
    assert_eq!(
        key_text(&rt, "memory-auto-clean").as_deref(),
        Some("Auto-clean: Off")
    );
}

#[test]
fn pre_scan_storage_and_empty_apps_have_honest_placeholders() {
    let (command_tx, _command_rx, _event_tx, event_rx) = fake_channels();
    let mut memory = MemoryPanelState::default();
    memory.attach(command_tx, event_rx);
    let state = NotchState {
        visibility: Visibility::Open,
        panel: PanelTab::System,
        extras: both_gates(),
        memory_panel: memory,
        ..Default::default()
    };
    let rt = runtime(state);
    assert_eq!(key_text(&rt, "memory-usage").as_deref(), Some("--% RAM"));
    assert_eq!(
        key_text(&rt, "memory-usage-detail").as_deref(),
        Some("Waiting for a memory reading")
    );
    assert_eq!(
        key_text(&rt, "memory-storage-summary").as_deref(),
        Some("Scan to see reclaimable space")
    );
    assert!(has_text(&rt, "No app readings yet"));
}

#[test]
fn buttons_send_their_commands_and_disable_while_pending() {
    let cases = [
        (
            "memory-clean",
            MemoryCommand::Trim,
            MemoryBusy::Trimming,
            "Cleaning...",
        ),
        (
            "memory-deep-clean",
            MemoryCommand::DeepClean,
            MemoryBusy::DeepCleaning,
            "Deep cleaning...",
        ),
        (
            "storage-scan",
            MemoryCommand::ScanStorage,
            MemoryBusy::ScanningStorage,
            "Scanning...",
        ),
        (
            "storage-clean",
            MemoryCommand::CleanStorage,
            MemoryBusy::CleaningStorage,
            "Cleaning...",
        ),
    ];
    for (key, command, busy, busy_label) in cases {
        let (state, command_rx, _event_tx) = gated_state(both_gates());
        let mut rt = runtime(state);
        press(&mut rt, key);
        assert_eq!(
            command_rx.try_recv(),
            Ok(command),
            "{key} sends {command:?}"
        );
        assert!(command_rx.try_recv().is_err(), "{key} sends one command");
        assert_eq!(rt.state.memory_panel.busy, busy);
        assert!(
            !element(&rt, key).expect("pressed button").focusable,
            "{key} is disabled while pending"
        );
        assert!(
            !element(&rt, "memory-clean")
                .expect("clean button")
                .focusable
                && !element(&rt, "memory-deep-clean")
                    .expect("deep button")
                    .focusable,
            "pending request disables the RAM actions"
        );
        assert!(
            has_text(&rt, busy_label),
            "{key} shows the busy label {busy_label}"
        );
    }
}

#[test]
fn poll_requests_one_refresh_on_open_and_drains_fake_events() {
    let (command_tx, command_rx, event_tx, event_rx) = fake_channels();
    let mut state = NotchState {
        visibility: Visibility::Open,
        panel: PanelTab::System,
        extras: both_gates(),
        ..Default::default()
    };
    state.memory_panel.attach(command_tx, event_rx);
    let mut tx = Tx::default();
    let changed = poll(&mut state, 10.0, &mut tx);
    assert!(changed);
    assert_eq!(command_rx.try_recv(), Ok(MemoryCommand::Refresh));
    assert_eq!(state.memory_panel.busy, MemoryBusy::Refreshing);
    let _ = poll(&mut state, 10.2, &mut tx);
    assert!(
        command_rx.try_recv().is_err(),
        "one refresh per System open, no timer"
    );

    let status = fixture_status();
    event_tx
        .send(MemoryEvent::Status(status))
        .expect("queue status");
    event_tx
        .send(MemoryEvent::Processes(vec![ProcessMemory {
            pid: 7,
            name: String::from("demo.exe"),
            working_set_bytes: 64 * 1024 * 1024,
        }]))
        .expect("queue processes");
    let report = StorageReport {
        reclaimable_bytes: 5 * 1024 * 1024,
        files: 3,
        targets: Vec::new(),
    };
    event_tx
        .send(MemoryEvent::Storage(report.clone()))
        .expect("queue storage");
    let changed = poll(&mut state, 10.4, &mut tx);
    assert!(changed, "drained events change the state");
    assert_eq!(state.memory_panel.status, Some(status));
    assert_eq!(state.memory_panel.apps.len(), 1);
    assert_eq!(state.memory_panel.apps[0].name, "demo.exe");
    assert_eq!(state.memory_panel.storage, Some(report));
    assert_eq!(
        state.memory_panel.busy,
        MemoryBusy::Idle,
        "process and storage answers settle the pending label"
    );
    let _ = poll(&mut state, 10.6, &mut tx);
    assert!(
        command_rx.try_recv().is_err(),
        "a settled panel sends nothing"
    );

    assert!(state.memory_panel.send(MemoryCommand::Trim));
    assert_eq!(command_rx.try_recv(), Ok(MemoryCommand::Trim));
    event_tx
        .send(MemoryEvent::Trimmed(TrimReport {
            processes: 4,
            processes_failed: 0,
            deep: DeepCleanReport::default(),
            freed_estimate_bytes: 64 * 1024 * 1024,
        }))
        .expect("queue trim report");
    event_tx
        .send(MemoryEvent::Failed {
            operation: MemoryOperation::ScanStorage,
            message: String::from("no temp directory"),
        })
        .expect("queue error");
    let changed = poll(&mut state, 10.8, &mut tx);
    assert!(changed);
    assert_eq!(state.memory_panel.busy, MemoryBusy::Idle);
    assert_eq!(
        state.memory_panel.notice.as_deref(),
        Some("Could not scan storage: no temp directory"),
        "the last event is the honest error notice"
    );
    assert!(state.memory_panel.notice_error);

    // Leaving the System tab clears the once-per-open marker so returning refreshes.
    state.panel = PanelTab::Timer;
    let _ = poll(&mut state, 11.0, &mut tx);
    assert!(!state.memory_panel.refresh_requested);
    state.panel = PanelTab::System;
    let _ = poll(&mut state, 11.2, &mut tx);
    assert_eq!(command_rx.try_recv(), Ok(MemoryCommand::Refresh));
}

#[test]
fn poll_renders_drained_status_in_the_panel() {
    let (command_tx, _command_rx, event_tx, event_rx) = fake_channels();
    let mut state = NotchState {
        visibility: Visibility::Open,
        panel: PanelTab::System,
        extras: both_gates(),
        ..Default::default()
    };
    state.memory_panel.attach(command_tx, event_rx);
    let mut rt = runtime(state);
    assert_eq!(key_text(&rt, "memory-usage").as_deref(), Some("--% RAM"));
    event_tx
        .send(MemoryEvent::Status(fixture_status()))
        .expect("queue status");
    let mut tx = Tx::default();
    let changed = poll(&mut rt.state, 5.0, &mut tx);
    assert!(changed);
    rt.invalidate();
    rt.frame(0.0);
    assert_eq!(key_text(&rt, "memory-usage").as_deref(), Some("63% RAM"));
}
