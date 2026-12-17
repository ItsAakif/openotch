use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::*;
use crate::search::types::CatalogLauncher;

struct FakeBackend {
    raw: Option<RawVersionInfo>,
    calls: Mutex<Vec<PathBuf>>,
}

impl FakeBackend {
    fn new(raw: Option<RawVersionInfo>) -> Self {
        Self {
            raw,
            calls: Mutex::new(Vec::new()),
        }
    }

    fn calls(&self) -> Vec<PathBuf> {
        self.calls.lock().expect("calls lock").clone()
    }
}

impl VersionInfoBackend for FakeBackend {
    fn read_version_info(&self, path: &Path) -> Option<RawVersionInfo> {
        self.calls
            .lock()
            .expect("calls lock")
            .push(path.to_path_buf());
        self.raw.clone()
    }
}

#[test]
fn metadata_from_raw_prefers_product_version_and_sanitizes() {
    let raw = RawVersionInfo {
        company_name: Some(String::from("  Openotch\nLabs\u{0007} ")),
        product_version: Some(String::from(" 2.4.0 ")),
        file_version: Some(String::from("2.3.9")),
    };
    let metadata = metadata_from_raw(&raw);
    assert_eq!(metadata.publisher.as_deref(), Some("Openotch Labs"));
    assert_eq!(metadata.version.as_deref(), Some("2.4.0"));

    let file_fallback = metadata_from_raw(&RawVersionInfo {
        company_name: None,
        product_version: Some(String::from("   ")),
        file_version: Some(String::from("\t1.0.0.0\n")),
    });
    assert_eq!(file_fallback.publisher, None);
    assert_eq!(file_fallback.version.as_deref(), Some("1.0.0.0"));

    let empty = metadata_from_raw(&RawVersionInfo::default());
    assert_eq!(empty, AppMetadata::default());

    let long = metadata_from_raw(&RawVersionInfo {
        company_name: Some("P".repeat(500)),
        product_version: Some("V".repeat(500)),
        file_version: None,
    });
    assert_eq!(
        long.publisher.as_deref().map(|value| value.chars().count()),
        Some(MAX_PUBLISHER_CHARS)
    );
    assert_eq!(
        long.version.as_deref().map(|value| value.chars().count()),
        Some(MAX_VERSION_CHARS)
    );
}

#[test]
fn resolve_app_metadata_reads_only_path_launchers() {
    let raw = RawVersionInfo {
        company_name: Some(String::from("Openotch Labs")),
        product_version: Some(String::from("2.4.0")),
        file_version: None,
    };
    let backend = FakeBackend::new(Some(raw));
    let exe = PathBuf::from(r"C:\Openotch\Apps\AuroraNotes.exe");
    let metadata = resolve_app_metadata(&CatalogLauncher::Exe(exe.clone()), &backend);
    assert_eq!(metadata.publisher.as_deref(), Some("Openotch Labs"));
    assert_eq!(metadata.version.as_deref(), Some("2.4.0"));
    assert_eq!(backend.calls(), vec![exe.clone()]);

    let shortcut = PathBuf::from(r"C:\Openotch\Shortcuts\Aurora Notes.lnk");
    let _ = resolve_app_metadata(&CatalogLauncher::Shortcut(shortcut.clone()), &backend);
    assert_eq!(backend.calls(), vec![exe.clone(), shortcut.clone()]);

    let calls_before = backend.calls().len();
    let aumid = resolve_app_metadata(
        &CatalogLauncher::Aumid(String::from("Openotch.Synthetic.Aurora!App")),
        &backend,
    );
    assert_eq!(aumid, AppMetadata::default());
    assert_eq!(backend.calls().len(), calls_before);
    assert!(metadata_path(&CatalogLauncher::Aumid(String::from("x"))).is_none());
}

#[test]
fn backend_failures_map_to_none_fields() {
    let none = FakeBackend::new(None);
    let metadata = resolve_app_metadata(
        &CatalogLauncher::Exe(PathBuf::from(r"C:\Openotch\Apps\Missing.exe")),
        &none,
    );
    assert_eq!(metadata, AppMetadata::default());

    let whitespace = FakeBackend::new(Some(RawVersionInfo {
        company_name: Some(String::from(" \t\n ")),
        product_version: Some(String::from("   ")),
        file_version: Some(String::from(" ")),
    }));
    let metadata = resolve_app_metadata(
        &CatalogLauncher::Exe(PathBuf::from(r"C:\Openotch\Apps\Blank.exe")),
        &whitespace,
    );
    assert_eq!(metadata, AppMetadata::default());

    let file_only = FakeBackend::new(Some(RawVersionInfo {
        company_name: None,
        product_version: None,
        file_version: Some(String::from("\u{0002}3.1.4")),
    }));
    let metadata = resolve_app_metadata(
        &CatalogLauncher::Exe(PathBuf::from(r"C:\Openotch\Apps\FileOnly.exe")),
        &file_only,
    );
    assert_eq!(metadata.publisher, None);
    assert_eq!(metadata.version.as_deref(), Some("3.1.4"));
}
