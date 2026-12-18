use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

fn record(action: u32, name: &str, next: u32) -> Vec<u8> {
    let units: Vec<u16> = name.encode_utf16().collect();
    let mut out = Vec::new();
    out.extend_from_slice(&next.to_le_bytes());
    out.extend_from_slice(&action.to_le_bytes());
    out.extend_from_slice(&((units.len() * 2) as u32).to_le_bytes());
    for unit in units {
        out.extend_from_slice(&unit.to_le_bytes());
    }
    out
}

fn records(parts: &[(u32, &str)]) -> Vec<u8> {
    let mut out = Vec::new();
    for (index, (action, name)) in parts.iter().enumerate() {
        let next = if index + 1 == parts.len() {
            0
        } else {
            (12 + name.encode_utf16().count() * 2) as u32
        };
        out.extend_from_slice(&record(*action, name, next));
    }
    out
}

#[test]
fn notify_buffer_parses_create_modify_delete_and_rename() {
    let bytes = records(&[
        (1, "created.txt"),
        (3, "modified.txt"),
        (2, "deleted.txt"),
        (4, "old.txt"),
        (5, "new.txt"),
    ]);
    let parsed = parse_notify_buffer(&bytes).expect("parse buffer");
    let actions: Vec<(NotifyAction, &str)> = parsed
        .iter()
        .map(|entry| (entry.action, entry.name.as_str()))
        .collect();
    assert_eq!(
        actions,
        vec![
            (NotifyAction::Added, "created.txt"),
            (NotifyAction::Modified, "modified.txt"),
            (NotifyAction::Removed, "deleted.txt"),
            (NotifyAction::RenamedOld, "old.txt"),
            (NotifyAction::RenamedNew, "new.txt"),
        ]
    );
}

#[test]
fn notify_buffer_rejects_truncated_bad_offsets_and_empty_names() {
    assert_eq!(
        parse_notify_buffer(&[0u8; 4]),
        Err(WatchParseError::Truncated)
    );
    let mut bad_offset = record(1, "a.txt", 4);
    assert_eq!(
        parse_notify_buffer(&bad_offset),
        Err(WatchParseError::BadOffset)
    );
    bad_offset = record(1, "", 0);
    assert_eq!(
        parse_notify_buffer(&bad_offset),
        Err(WatchParseError::BadLength)
    );
    let mut beyond = record(1, "a.txt", 0);
    beyond[8..12].copy_from_slice(&200u32.to_le_bytes());
    assert_eq!(
        parse_notify_buffer(&beyond),
        Err(WatchParseError::BadLength)
    );
}

fn root() -> PathBuf {
    PathBuf::from(r"C:\Openotch")
}

#[test]
fn filter_event_hides_excluded_paths_and_converts_boundary_renames() {
    let roots = vec![root()];
    let extra = vec![String::from(r"C:\Openotch\Secret")];
    assert_eq!(
        filter_event(
            &WatchEvent::Created {
                path: root().join("docs").join("node_modules").join("x.js"),
                is_dir: false,
            },
            &roots,
            &extra,
        ),
        None
    );
    assert!(
        filter_event(
            &WatchEvent::Created {
                path: root().join("docs").join("plan.md"),
                is_dir: false,
            },
            &roots,
            &extra,
        )
        .is_some()
    );
    assert_eq!(
        filter_event(
            &WatchEvent::Renamed {
                from: root().join("docs").join("plan.md"),
                to: root().join("AppData").join("plan.md"),
                is_dir: false,
            },
            &roots,
            &extra,
        ),
        Some(WatchEvent::Deleted {
            path: root().join("docs").join("plan.md")
        })
    );
    assert_eq!(
        filter_event(
            &WatchEvent::Renamed {
                from: root().join("Secret").join("a.txt"),
                to: root().join("docs").join("a.txt"),
                is_dir: false,
            },
            &roots,
            &extra,
        ),
        Some(WatchEvent::Created {
            path: root().join("docs").join("a.txt"),
            is_dir: false,
        })
    );
    assert_eq!(
        filter_event(
            &WatchEvent::Renamed {
                from: root().join("AppData").join("a.txt"),
                to: root().join("Windows").join("a.txt"),
                is_dir: false,
            },
            &roots,
            &extra,
        ),
        None
    );
    assert_eq!(
        filter_event(&WatchEvent::Overflow, &roots, &extra),
        Some(WatchEvent::Overflow)
    );
}

#[test]
fn fake_watcher_emits_to_active_sink_and_stops_cleanly() {
    let fake = FakeWatcher::new();
    let seen = Arc::new(AtomicUsize::new(0));
    let seen_clone = Arc::clone(&seen);
    let sink: WatchSink = Arc::new(move |_event| {
        seen_clone.fetch_add(1, Ordering::SeqCst);
    });
    let roots = vec![root()];
    let mut session = fake.start(&roots, &[], sink).expect("fake watcher starts");
    assert!(fake.is_active());
    assert_eq!(fake.starts(), 1);
    assert_eq!(fake.roots(), roots);
    assert!(fake.emit(WatchEvent::Overflow));
    assert_eq!(seen.load(Ordering::SeqCst), 1);
    session.stop();
    assert!(!fake.is_active());
    assert_eq!(fake.stops(), 1);
    assert!(!fake.emit(WatchEvent::Overflow));
    fake.set_start_error(Some(String::from("denied")));
    let sink: WatchSink = Arc::new(|_| {});
    assert_eq!(
        fake.start(&roots, &[], sink).err().as_deref(),
        Some("denied")
    );
}

#[test]
fn empty_roots_do_not_start_a_real_watcher() {
    let sink: WatchSink = Arc::new(|_| {});
    let result = SystemWatcher.start(&[], &[], sink);
    assert!(
        result.is_err(),
        "empty roots are rejected before any OS call"
    );
}
