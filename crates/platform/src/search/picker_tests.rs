//! Unit tests for folder-path validation, the fake picker and worker routing.

use std::sync::Arc;
use std::sync::mpsc;

use super::{
    FakeFolderPicker, FolderPick, FolderPickError, FolderPicker, NativeFolderPicker, spawn_picker,
    validate_folder_path,
};
use crate::search::settings::MAX_EXCLUSION_BYTES;

#[test]
fn validate_accepts_absolute_folders_and_normalizes_separators() {
    assert_eq!(
        validate_folder_path("  C:/Openotch/Archive/  ", false).expect("absolute path"),
        r"C:\Openotch\Archive"
    );
    assert_eq!(
        validate_folder_path("D:\\", false).expect("drive root"),
        "D:\\"
    );
    assert_eq!(
        validate_folder_path("\\\\server\\share\\docs", false).expect("unc path"),
        "\\\\server\\share\\docs"
    );
}

#[test]
fn validate_rejects_relative_dotdot_control_and_overlong_paths() {
    for raw in [
        "",
        "   ",
        "relative\\dir",
        "C:relative",
        r"C:\Openotch\..\Secret",
        r"C:\Openotch\.\Secret",
        "C:\\Openotch\u{0007}Name",
    ] {
        assert!(
            matches!(
                validate_folder_path(raw, false),
                Err(FolderPickError::InvalidPath(_))
            ),
            "{raw:?} must be rejected"
        );
    }
    let prefix = "C:\\";
    let exact = format!("{prefix}{}", "a".repeat(MAX_EXCLUSION_BYTES - prefix.len()));
    assert!(validate_folder_path(&exact, false).is_ok());
    let too_long = format!("{prefix}{}", "a".repeat(MAX_EXCLUSION_BYTES));
    assert!(matches!(
        validate_folder_path(&too_long, false),
        Err(FolderPickError::InvalidPath(_))
    ));
}

#[test]
fn existing_directory_check_is_opt_in_and_worker_side() {
    let temp = std::env::temp_dir();
    let temp_text = temp.to_string_lossy().into_owned();
    assert!(validate_folder_path(&temp_text, true).is_ok());
    let missing = temp.join("openotch-definitely-missing-folder-xyz");
    assert!(matches!(
        validate_folder_path(&missing.to_string_lossy(), true),
        Err(FolderPickError::InvalidPath(_))
    ));
    // Pure validation is used by state tests and never touches the filesystem.
    assert!(validate_folder_path(&missing.to_string_lossy(), false).is_ok());
}

#[test]
fn fake_picker_returns_picked_cancel_and_error_outcomes() {
    let picked = FakeFolderPicker::picked("C:\\Openotch\\Archive");
    assert_eq!(
        picked.pick_folder(),
        Ok(FolderPick::Picked(String::from("C:\\Openotch\\Archive")))
    );
    assert_eq!(
        FakeFolderPicker::cancelled().pick_folder(),
        Ok(FolderPick::Cancelled)
    );
    assert_eq!(
        FakeFolderPicker::unavailable("access denied").pick_folder(),
        Err(FolderPickError::Unavailable(String::from("access denied")))
    );
    let port: Arc<dyn FolderPicker> = Arc::new(NativeFolderPicker);
    // Never call the native picker in tests; it is only checked as a port.
    drop(port);
}

#[test]
fn worker_routes_fake_outcomes_and_never_opens_a_dialog() {
    let (tx, rx) = mpsc::channel();
    assert!(spawn_picker(
        Arc::new(FakeFolderPicker::picked("C:\\Openotch\\Archive")),
        tx
    ));
    let picked = rx
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("worker replies")
        .expect("fake picker succeeds");
    assert_eq!(
        picked,
        FolderPick::Picked(String::from("C:\\Openotch\\Archive"))
    );

    let (tx, rx) = mpsc::channel();
    assert!(spawn_picker(Arc::new(FakeFolderPicker::cancelled()), tx));
    let cancelled = rx
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("worker replies")
        .expect("cancel is not an error");
    assert_eq!(cancelled, FolderPick::Cancelled);

    let (tx, rx) = mpsc::channel();
    assert!(spawn_picker(
        Arc::new(FakeFolderPicker::unavailable("the dialog could not open")),
        tx
    ));
    let error = rx
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("worker replies")
        .expect_err("unavailable fake fails");
    assert!(error.contains("the dialog could not open"));
}
