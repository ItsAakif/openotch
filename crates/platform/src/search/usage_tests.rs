use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::*;
use crate::search::types::{ActionTarget, AppId, CatalogLauncher};

fn temp_dir(label: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "openotch-search-usage-{}-{label}-{n}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn clean(dir: &Path) {
    let _ = fs::remove_dir_all(dir);
}

fn app_target(id: &str, name: &str) -> ActionTarget {
    ActionTarget::App {
        id: AppId::new(id),
        name: name.to_owned(),
        launcher: CatalogLauncher::Exe(PathBuf::from(format!(r"C:\Openotch\Apps\{id}.exe"))),
    }
}

fn file_target(index: usize) -> ActionTarget {
    ActionTarget::File {
        path: format!(r"C:\Openotch\Files\item{index}.txt"),
    }
}

#[test]
fn record_opened_persists_atomically_and_increments_count() {
    let dir = temp_dir("record");
    let mut store = UsageStore::load(&dir);
    assert!(store.is_empty());
    let target = app_target("aurora", "Aurora Notes");
    store
        .record_opened(target.clone(), 1_000)
        .expect("record first open");
    store
        .record_opened(target.clone(), 2_000)
        .expect("record second open");
    assert_eq!(store.len(), 1);
    assert_eq!(store.entries()[0].count, 2);
    assert_eq!(store.entries()[0].last_used_unix_secs, 2_000);

    let file = dir.join(USAGE_FILE_NAME);
    assert!(file.exists());
    assert!(!dir.join(format!("{USAGE_FILE_NAME}.tmp")).exists());
    let raw = fs::read_to_string(&file).expect("read usage file");
    let parsed: serde_json::Value = serde_json::from_str(&raw).expect("valid json");
    assert_eq!(parsed["version"], 1);
    assert_eq!(parsed["entries"].as_array().map(Vec::len), Some(1));

    store
        .record_opened(file_target(1), 1_500)
        .expect("record file open");
    assert_eq!(store.len(), 2);
    assert_eq!(store.entries()[0].last_used_unix_secs, 2_000);
    assert_eq!(store.entries()[1].last_used_unix_secs, 1_500);

    let reloaded = UsageStore::load(&dir);
    assert_eq!(reloaded.entries(), store.entries());
    assert_eq!(reloaded.entries()[0].target, target);
    clean(&dir);
}

#[test]
fn all_target_kinds_round_trip_and_invalid_targets_are_ignored() {
    let dir = temp_dir("kinds");
    let mut store = UsageStore::load(&dir);
    let targets = vec![
        ActionTarget::App {
            id: AppId::new("packaged"),
            name: String::from("Packaged App"),
            launcher: CatalogLauncher::Aumid(String::from("Openotch.Synthetic.Packaged!App")),
        },
        ActionTarget::App {
            id: AppId::new("shortcut"),
            name: String::from("Shortcut App"),
            launcher: CatalogLauncher::Shortcut(PathBuf::from(r"C:\Openotch\Shortcuts\App.lnk")),
        },
        ActionTarget::File {
            path: String::from(r"C:\Openotch\Files\Plan.txt"),
        },
        ActionTarget::Folder {
            path: String::from(r"C:\Openotch\Docs"),
        },
        ActionTarget::Setting {
            page: String::from("search"),
            row: String::from("hypersearch"),
        },
        ActionTarget::Bookmark {
            url: String::from("https://example.test/docs"),
        },
        ActionTarget::Web {
            query: String::from("openotch search"),
        },
    ];
    for (index, target) in targets.iter().enumerate() {
        store
            .record_opened(target.clone(), 1_000 + index as u64)
            .expect("record target");
    }
    let before = store.len();
    store
        .record_opened(
            ActionTarget::Bookmark {
                url: String::from("javascript:alert(1)"),
            },
            9_999,
        )
        .expect("invalid target is a quiet no-op");
    store
        .record_opened(
            ActionTarget::File {
                path: String::new(),
            },
            9_999,
        )
        .expect("empty path is a quiet no-op");
    assert_eq!(store.len(), before);
    let reloaded = UsageStore::load(&dir);
    assert_eq!(reloaded.len(), targets.len());
    for target in targets {
        assert!(
            reloaded
                .entries()
                .iter()
                .any(|entry| entry.target == target),
            "missing {target:?}"
        );
    }
    clean(&dir);
}

#[test]
fn clear_empties_memory_and_file_without_touching_other_data() {
    let dir = temp_dir("clear");
    let mut store = UsageStore::load(&dir);
    store.record_opened(file_target(0), 100).expect("record");
    store.clear().expect("clear");
    assert!(store.is_empty());
    let reloaded = UsageStore::load(&dir);
    assert!(reloaded.is_empty());
    let raw = fs::read_to_string(dir.join(USAGE_FILE_NAME)).expect("file remains valid");
    let parsed: serde_json::Value = serde_json::from_str(&raw).expect("valid json");
    assert_eq!(parsed["entries"].as_array().map(Vec::len), Some(0));
    clean(&dir);
}

#[test]
fn corrupt_and_oversized_files_reset_to_empty_and_can_be_rewritten() {
    let dir = temp_dir("corrupt");
    fs::create_dir_all(&dir).expect("create dir");
    fs::write(dir.join(USAGE_FILE_NAME), b"{not json").expect("write corrupt");
    let mut store = UsageStore::load(&dir);
    assert!(store.is_empty());
    store
        .record_opened(file_target(0), 50)
        .expect("rewrite after corruption");
    assert_eq!(UsageStore::load(&dir).len(), 1);

    let oversized = temp_dir("oversized");
    fs::create_dir_all(&oversized).expect("create dir");
    let bytes = vec![b' '; MAX_USAGE_BYTES + 1];
    fs::write(oversized.join(USAGE_FILE_NAME), bytes).expect("write oversized");
    assert!(UsageStore::load(&oversized).is_empty());

    let partial = temp_dir("partial");
    fs::create_dir_all(&partial).expect("create dir");
    let json = r#"{
        "version": 1,
        "entries": [
            {"target":{"kind":"file","path":"C:\\Openotch\\ok.txt"},"count":3,"last_used_unix_secs":9},
            {"target":{"kind":"file","path":""},"count":1,"last_used_unix_secs":8},
            {"target":{"kind":"bookmark","url":"javascript:alert(1)"},"count":1,"last_used_unix_secs":7},
            {"target":{"kind":"setting","page":"search","row":"x"},"count":900000,"last_used_unix_secs":6}
        ]
    }"#;
    fs::write(partial.join(USAGE_FILE_NAME), json).expect("write partial");
    let loaded = UsageStore::load(&partial);
    assert_eq!(loaded.len(), 2);
    assert_eq!(loaded.entries()[0].last_used_unix_secs, 9);
    assert_eq!(loaded.entries()[1].count, MAX_USAGE_COUNT);
    clean(&dir);
    clean(&oversized);
    clean(&partial);
}

#[test]
fn caps_entries_at_256_and_evicts_the_oldest() {
    let dir = temp_dir("cap-entries");
    let mut store = UsageStore::load(&dir);
    for index in 0..262 {
        store
            .record_opened(file_target(index), 1_000 + index as u64)
            .expect("record");
    }
    assert_eq!(store.len(), MAX_USAGE_ENTRIES);
    assert!(
        store
            .entries()
            .iter()
            .all(|entry| entry.target != file_target(0))
    );
    assert!(
        store
            .entries()
            .iter()
            .any(|entry| entry.target == file_target(261))
    );
    let reloaded = UsageStore::load(&dir);
    assert_eq!(reloaded.len(), MAX_USAGE_ENTRIES);
    let metadata = fs::metadata(dir.join(USAGE_FILE_NAME)).expect("metadata");
    assert!(metadata.len() <= MAX_USAGE_BYTES as u64);
    clean(&dir);
}

#[test]
fn byte_cap_trims_oldest_entries_and_hand_written_files_are_truncated() {
    let dir = temp_dir("cap-bytes");
    let mut store = UsageStore::load(&dir);
    for index in 0..40 {
        let path = format!(r"C:\Openotch\{}\item{index}.txt", "a".repeat(3_900));
        store
            .record_opened(ActionTarget::File { path }, 2_000 + index as u64)
            .expect("record long path");
    }
    assert!(store.len() < 40);
    assert!(!store.is_empty());
    let metadata = fs::metadata(dir.join(USAGE_FILE_NAME)).expect("metadata");
    assert!(
        metadata.len() <= MAX_USAGE_BYTES as u64,
        "{}",
        metadata.len()
    );
    let newest = store
        .entries()
        .iter()
        .max_by_key(|entry| entry.last_used_unix_secs);
    assert_eq!(newest.map(|entry| entry.last_used_unix_secs), Some(2_039));
    assert_eq!(UsageStore::load(&dir).len(), store.len());

    let many = temp_dir("cap-load");
    fs::create_dir_all(&many).expect("create dir");
    let mut entries = Vec::new();
    for index in 0..300 {
        entries.push(format!(
            r#"{{"target":{{"kind":"file","path":"C:\\Openotch\\f{index:03}.txt"}},"count":1,"last_used_unix_secs":{index}}}"#
        ));
    }
    let json = format!(r#"{{"version":1,"entries":[{}]}}"#, entries.join(","));
    fs::write(many.join(USAGE_FILE_NAME), json).expect("write many");
    let loaded = UsageStore::load(&many);
    assert_eq!(loaded.len(), MAX_USAGE_ENTRIES);
    assert_eq!(loaded.entries()[0].last_used_unix_secs, 299);
    clean(&dir);
    clean(&many);
}
