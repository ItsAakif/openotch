//! Unit tests for fixed-drive enumeration: sanitizing, fake source, worker.

use std::sync::Arc;
use std::sync::mpsc;

use super::{
    DriveListError, DriveSource, FakeDrives, FixedDrive, MAX_DRIVE_LABEL_CHARS, MAX_FIXED_DRIVES,
    SystemDrives, fixture_drive, sanitize_fixed_drives, spawn_drive_list,
};

#[test]
fn fake_source_returns_fixture_drives_and_unavailable_reasons() {
    let fake = FakeDrives::new(vec![
        fixture_drive('c', "Windows", true),
        fixture_drive('d', "Data", true),
    ]);
    let drives = fake.fixed_drives().expect("fixture drives list");
    assert_eq!(drives.len(), 2);
    assert_eq!(drives[0].root, "c:\\");
    assert_eq!(drives[1].label, "Data");

    let missing = FakeDrives::unavailable("access denied");
    assert_eq!(
        missing.fixed_drives(),
        Err(DriveListError::Unavailable(String::from("access denied")))
    );
    assert!(
        missing
            .fixed_drives()
            .expect_err("unavailable source fails")
            .to_string()
            .contains("access denied")
    );
}

#[test]
fn sanitize_normalizes_sort_dedupes_and_caps_drives() {
    let raw = vec![
        FixedDrive {
            letter: 'D',
            root: String::from("D:/junk"),
            label: String::from("  Data\u{0007}  "),
            available: true,
        },
        FixedDrive {
            letter: 'c',
            root: String::new(),
            label: "x".repeat(MAX_DRIVE_LABEL_CHARS + 12),
            available: false,
        },
        FixedDrive {
            letter: 'C',
            root: String::from("z:\\"),
            label: String::from("duplicate"),
            available: true,
        },
        FixedDrive {
            letter: '1',
            root: String::new(),
            label: String::new(),
            available: true,
        },
    ];
    let clean = sanitize_fixed_drives(raw);
    assert_eq!(clean.len(), 2);
    assert_eq!(clean[0].letter, 'c');
    assert_eq!(clean[0].root, "c:\\");
    assert_eq!(clean[0].label.len(), MAX_DRIVE_LABEL_CHARS);
    assert!(!clean[0].available);
    assert_eq!(clean[1].letter, 'd');
    assert_eq!(clean[1].root, "d:\\");
    assert_eq!(clean[1].label, "Data");
}

#[test]
fn sanitize_bounds_to_twenty_six_drives() {
    let raw: Vec<FixedDrive> = (b'a'..=b'z')
        .chain(b'a'..=b'z')
        .map(|letter| fixture_drive(letter as char, "", true))
        .collect();
    let clean = sanitize_fixed_drives(raw);
    assert_eq!(clean.len(), MAX_FIXED_DRIVES);
    assert_eq!(clean.first().map(|drive| drive.letter), Some('a'));
    assert_eq!(clean.last().map(|drive| drive.letter), Some('z'));
}

#[test]
fn worker_replies_with_fake_drives_or_error_without_touching_disks() {
    let (tx, rx) = mpsc::channel();
    assert!(spawn_drive_list(
        Arc::new(FakeDrives::new(vec![fixture_drive(
            'c',
            "Local Disk",
            true
        )])),
        tx
    ));
    let drives = rx
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("worker replies")
        .expect("fake drives succeed");
    assert_eq!(drives.len(), 1);
    assert_eq!(drives[0].label, "Local Disk");

    let (tx, rx) = mpsc::channel();
    assert!(spawn_drive_list(
        Arc::new(FakeDrives::unavailable("permission denied")),
        tx
    ));
    let error = rx
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("worker replies")
        .expect_err("unavailable fake fails");
    assert!(error.contains("permission denied"), "error carries reason");
}

#[test]
fn system_source_is_a_send_sync_worker_safe_port() {
    fn assert_port<T: DriveSource + 'static>() {}
    assert_port::<SystemDrives>();
    // The live call itself is never made by tests or headless runs.
}
