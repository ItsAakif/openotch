//! Tests for the tray-overflow worker, removable drives and Manage actions.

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

/// Read the two events one `Refresh` emits: the tray snapshot and then the
/// removable-drive snapshot.
fn next_refresh_pair(
    rx: &Receiver<TrayOverflowEvent>,
) -> (TrayOverflowSnapshot, RemovableSnapshot) {
    let snapshot = match next_event(rx) {
        TrayOverflowEvent::Snapshot(snapshot) => snapshot,
        other => panic!("expected tray snapshot, got {other:?}"),
    };
    let drives = match next_event(rx) {
        TrayOverflowEvent::RemovableSnapshot(drives) => drives,
        other => panic!("Refresh also refreshes the removable drives, got {other:?}"),
    };
    (snapshot, drives)
}

/// The tray snapshot half of one `Refresh`.
fn next_refresh(rx: &Receiver<TrayOverflowEvent>) -> TrayOverflowSnapshot {
    next_refresh_pair(rx).0
}

fn drive(mount: &str, label: &str) -> RemovableDrive {
    RemovableDrive {
        id: 0,
        mount: String::from(mount),
        label: String::from(label),
    }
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
    let ready = next_refresh(&rx);
    assert_eq!(ready, TrayOverflowSnapshot::ready(vec![item(7, "Docker")]));
    tx.send(TrayOverflowCommand::Refresh)
        .expect("queue refresh");
    assert_eq!(next_refresh(&rx), TrayOverflowSnapshot::ready(Vec::new()));
    tx.send(TrayOverflowCommand::Refresh)
        .expect("queue refresh");
    assert_eq!(
        next_refresh(&rx),
        TrayOverflowSnapshot::unavailable(GENERIC_UNAVAILABLE),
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
        next_refresh(&rx),
        TrayOverflowSnapshot::unavailable(FOREIGN_SHELL_REASON)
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
    assert_eq!(next_refresh(&rx).items.len(), 2);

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
        next_refresh(&rx),
        TrayOverflowSnapshot::unavailable(FOREIGN_SHELL_REASON)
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
    assert_eq!(next_refresh(&rx).items.len(), 1);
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
        next_refresh(&rx),
        TrayOverflowSnapshot::unavailable("no fake tray probe queued"),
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
        matches!(
            next_event(&event_rx),
            TrayOverflowEvent::RemovableSnapshot(_)
        ),
        "the newest generation also refreshes the removable drives"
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
fn removable_refresh_mints_generation_ids_and_eject_validates_the_latest_snapshot() {
    let mut fake = FakeTrayProbe::new();
    fake.push_probe(Ok(Vec::new()));
    fake.push_removable(Ok(vec![
        drive(" E:\\ ", "  USB\u{0007} Disk "),
        drive("", "ignored"),
        drive("F:", "   "),
        drive("e:", "duplicate"),
    ]));
    fake.push_eject(Ok(()));
    fake.push_removable(Ok(vec![drive("F:", "Backup")]));
    fake.push_eject(Err(RemovableError::Eject(String::from("busy"))));
    let (tx, rx, handle) = spawn_worker(fake);
    tx.send(TrayOverflowCommand::Refresh).expect("refresh");
    let (tray, removable) = next_refresh_pair(&rx);
    assert!(tray.is_ready());
    assert!(removable.is_ready());
    assert_eq!(removable.drives.len(), 2, "empty and duplicate mounts drop");
    assert_eq!(removable.drives[0].mount, "E:");
    assert_eq!(removable.drives[0].label, "USB Disk");
    assert_eq!(removable.drives[1].mount, "F:");
    assert_eq!(removable.drives[1].label, UNNAMED_DRIVE);
    let first_id = removable.drives[0].id;
    assert_ne!(first_id, 0);
    assert_ne!(first_id, removable.drives[1].id);

    tx.send(TrayOverflowCommand::Eject { id: 999 })
        .expect("eject");
    assert_eq!(
        next_event(&rx),
        TrayOverflowEvent::EjectResult {
            id: 999,
            result: Err(String::from("That drive is no longer available")),
        },
        "an unknown drive id never reaches the backend"
    );
    tx.send(TrayOverflowCommand::Eject { id: first_id })
        .expect("eject");
    assert_eq!(
        next_event(&rx),
        TrayOverflowEvent::EjectResult {
            id: first_id,
            result: Ok(()),
        }
    );
    tx.send(TrayOverflowCommand::Eject { id: first_id })
        .expect("eject");
    assert_eq!(
        next_event(&rx),
        TrayOverflowEvent::EjectResult {
            id: first_id,
            result: Err(String::from("That drive is no longer available")),
        },
        "an ejected id is stale immediately"
    );

    tx.send(TrayOverflowCommand::RefreshRemovable)
        .expect("refresh removable");
    let next = match next_event(&rx) {
        TrayOverflowEvent::RemovableSnapshot(snapshot) => snapshot,
        other => panic!("expected removable snapshot, got {other:?}"),
    };
    assert_eq!(next.drives.len(), 1);
    assert_eq!(next.drives[0].mount, "F:");
    assert_ne!(
        next.drives[0].id, first_id,
        "a new generation mints new ids"
    );
    let second_id = next.drives[0].id;
    tx.send(TrayOverflowCommand::Eject { id: second_id })
        .expect("eject");
    assert_eq!(
        next_event(&rx),
        TrayOverflowEvent::EjectResult {
            id: second_id,
            result: Err(String::from("the drive could not be ejected: busy")),
        }
    );
    tx.send(TrayOverflowCommand::Shutdown).expect("shutdown");
    handle.join().expect("worker exits on shutdown");
}

struct MountCheckingProbe {
    ejected: Option<Sender<String>>,
}

impl TrayProbe for MountCheckingProbe {
    fn probe(&mut self) -> Result<Vec<TrayIcon>, String> {
        Ok(Vec::new())
    }

    fn invoke(&mut self, _id: u64) -> Result<(), String> {
        Ok(())
    }

    fn removable(&mut self) -> Result<Vec<RemovableDrive>, RemovableError> {
        Ok(vec![drive("E:", "USB")])
    }

    fn eject(&mut self, mount: &str) -> Result<(), RemovableError> {
        if let Some(tx) = &self.ejected {
            let _ = tx.send(mount.to_owned());
        }
        Ok(())
    }
}

#[test]
fn worker_eject_passes_the_mount_minted_by_the_latest_snapshot() {
    let (mount_tx, mount_rx) = mpsc::channel();
    let probe = MountCheckingProbe {
        ejected: Some(mount_tx),
    };
    let (tx, rx, handle) = spawn_worker(probe);
    tx.send(TrayOverflowCommand::Refresh).expect("refresh");
    let (_, removable) = next_refresh_pair(&rx);
    let id = removable.drives[0].id;
    tx.send(TrayOverflowCommand::Eject { id }).expect("eject");
    assert_eq!(
        next_event(&rx),
        TrayOverflowEvent::EjectResult { id, result: Ok(()) }
    );
    assert_eq!(mount_rx.try_recv(), Ok(String::from("E:")));
    tx.send(TrayOverflowCommand::Shutdown).expect("shutdown");
    handle.join().expect("worker exits on shutdown");
}

#[test]
fn manage_actions_run_on_the_worker_and_report_honest_failures() {
    let mut fake = FakeTrayProbe::new();
    fake.push_manage(Ok(()));
    fake.push_manage(Err(String::from(" \n")));
    fake.push_manage(Err(String::from("Disk Management could not open")));
    let (tx, rx, handle) = spawn_worker(fake);
    for (action, expected) in [
        (TrayManageAction::TaskManager, Ok(())),
        (
            TrayManageAction::DiskManagement,
            Err(String::from(GENERIC_MANAGE)),
        ),
        (
            TrayManageAction::SafelyRemoveHardware,
            Err(String::from("Disk Management could not open")),
        ),
    ] {
        tx.send(TrayOverflowCommand::Manage { action })
            .expect("manage");
        assert_eq!(
            next_event(&rx),
            TrayOverflowEvent::ManageResult {
                action,
                result: expected,
            }
        );
    }
    tx.send(TrayOverflowCommand::Shutdown).expect("shutdown");
    handle.join().expect("worker exits on shutdown");
}

#[test]
fn mint_removable_drives_bounds_sanitizes_and_dedupes() {
    let mut input = vec![
        drive(" E:\\ ", "  USB\u{0007} Disk "),
        drive("E:", "duplicate"),
        drive("", "ignored"),
        drive("F:", "   "),
    ];
    for index in 0..12u8 {
        input.push(drive(
            &format!("{}:", char::from(b'G' + index)),
            &format!("Drive {index}"),
        ));
    }
    let minted = mint_removable_drives(input, 3);
    assert_eq!(minted.len(), MAX_REMOVABLE_DRIVES);
    assert_eq!(minted[0].mount, "E:");
    assert_eq!(minted[0].label, "USB Disk");
    assert_eq!(minted[1].mount, "F:");
    assert_eq!(minted[1].label, UNNAMED_DRIVE);
    let unique: std::collections::BTreeSet<u64> = minted.iter().map(|d| d.id).collect();
    assert_eq!(unique.len(), minted.len());
    assert!(minted.iter().all(|d| d.id != 0));
    let other = mint_removable_drives(vec![drive("E:", "USB")], 4);
    assert_ne!(
        other[0].id, minted[0].id,
        "a later generation mints new ids"
    );
}

#[test]
fn fake_probe_records_removable_eject_and_manage_calls() {
    let mut fake = FakeTrayProbe::new();
    fake.push_removable(Ok(vec![drive("E:", "USB")]));
    fake.push_eject(Ok(()));
    fake.push_manage(Ok(()));
    assert_eq!(fake.removable().map(|drives| drives.len()), Ok(1));
    assert_eq!(fake.eject("E:"), Ok(()));
    assert_eq!(fake.manage(TrayManageAction::DiskManagement), Ok(()));
    assert_eq!(fake.removable_calls(), 1);
    assert_eq!(fake.eject_calls(), &[String::from("E:")]);
    assert_eq!(fake.manage_calls(), &[TrayManageAction::DiskManagement]);
    assert!(fake.removable().is_err(), "no queued answer fails honestly");
    assert!(fake.eject("F:").is_err());
    assert!(fake.manage(TrayManageAction::TaskManager).is_err());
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
    assert_eq!(MAX_REMOVABLE_DRIVES, 8);
    const { assert!(PROBE_TIMEOUT_MS <= 2_000) };
    const { assert!(UIA_TIMEOUT_MS <= 2_000) };
    let valid = icon(64, 64, 64 * 64 * 4);
    assert!(valid.is_valid());
    assert!(!icon(64, 64, 1).is_valid());
    assert!(!icon(0, 1, 4).is_valid());
    assert!(!icon(65, 1, 65 * 4).is_valid());
}
