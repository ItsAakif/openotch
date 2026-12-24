use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use super::*;

struct FakeReader {
    entries: BTreeMap<String, Vec<DirEntryInfo>>,
    unreadable: BTreeSet<String>,
    calls: Mutex<Vec<String>>,
}

impl FakeReader {
    fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
            unreadable: BTreeSet::new(),
            calls: Mutex::new(Vec::new()),
        }
    }

    fn dir(&mut self, path: &str, entries: Vec<DirEntryInfo>) {
        self.entries.insert(key(path), entries);
    }

    fn unreadable(&mut self, path: &str) {
        self.unreadable.insert(key(path));
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().expect("fake calls lock").clone()
    }
}

fn key(path: &str) -> String {
    path.replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

impl DirectoryReader for FakeReader {
    fn read_dir(&self, dir: &Path) -> Result<Vec<DirEntryInfo>, ReadDirError> {
        let path = dir.to_string_lossy().to_string();
        self.calls.lock().expect("fake calls lock").push(key(&path));
        if self.unreadable.contains(&key(&path)) {
            return Err(ReadDirError::Unreadable);
        }
        self.entries
            .get(&key(&path))
            .cloned()
            .ok_or(ReadDirError::Unreadable)
    }
}

fn entry(name: &str, is_dir: bool) -> DirEntryInfo {
    DirEntryInfo {
        name: name.to_owned(),
        is_dir,
        is_reparse: false,
    }
}

fn reparse(name: &str) -> DirEntryInfo {
    DirEntryInfo {
        name: name.to_owned(),
        is_dir: true,
        is_reparse: true,
    }
}

fn root() -> PathBuf {
    PathBuf::from(r"C:\Openotch")
}

fn no_cancel() -> bool {
    false
}

#[test]
fn default_excluded_components_are_case_insensitive() {
    assert_eq!(DEFAULT_EXCLUDED_COMPONENTS.len(), 11);
    for name in [
        "appdata",
        "NODE_MODULES",
        ".Git",
        "$recycle.bin",
        "system volume information",
        "__PYCACHE__",
        ".Cargo",
        ".RUSTUP",
        ".Gradle",
        ".NuGet",
        "windows",
    ] {
        assert!(is_excluded_name(name), "{name} should be excluded");
    }
    assert!(!is_excluded_name("Documents"));
    assert!(!is_excluded_name("WindowsAppsBackup"));
}

#[test]
fn fake_tree_prunes_excluded_components_and_skips_reparse_and_unreadable() {
    let mut reader = FakeReader::new();
    let r = key(r"C:\Openotch");
    reader.dir(
        &r,
        vec![
            entry("docs", true),
            entry("AppData", true),
            entry("node_modules", true),
            entry("Windows", true),
            entry("$Recycle.Bin", true),
            entry("System Volume Information", true),
            entry("__pycache__", true),
            entry(".git", true),
            entry(".cargo", true),
            entry(".rustup", true),
            entry(".gradle", true),
            entry(".nuget", true),
            reparse("link"),
            entry("locked", true),
            entry("note.txt", false),
        ],
    );
    reader.dir(
        &format!("{r}\\docs"),
        vec![entry("plan.md", false), entry(".git", true)],
    );
    reader.unreadable(&format!("{r}\\locked"));
    reader.dir(&format!("{r}\\AppData"), vec![entry("secret.txt", false)]);
    reader.dir(&format!("{r}\\link"), vec![entry("outside.txt", false)]);
    let outcome = walk_roots(&[root()], &[], CrawlLimits::default(), &reader, &no_cancel);
    let paths: Vec<&str> = outcome
        .entries
        .iter()
        .map(|entry| entry.path.as_str())
        .collect();
    assert_eq!(
        paths,
        vec![
            r"C:\Openotch\docs",
            r"C:\Openotch\docs\plan.md",
            r"C:\Openotch\note.txt",
        ]
    );
    assert!(outcome.partial);
    assert_eq!(
        outcome.reason.as_deref(),
        Some("Some folders could not be read")
    );
    assert_eq!(outcome.skipped_reparse, 1);
    assert_eq!(outcome.skipped_unreadable, 1);
    let calls = reader.calls();
    for absent in [
        "appdata",
        "node_modules",
        "windows",
        "link",
        ".git",
        "$recycle.bin",
    ] {
        assert!(
            !calls.iter().any(|called| called.contains(absent)),
            "excluded/reparse path was descended: {absent}"
        );
    }
    assert!(
        calls.iter().all(|called| !called.contains("locked\\")),
        "unreadable folder children were not entered"
    );
}

#[test]
fn extra_exclusion_prunes_absolute_folder_and_watch_filter_checks_boundaries() {
    let mut reader = FakeReader::new();
    let r = key(r"C:\Openotch");
    reader.dir(
        &r,
        vec![
            entry("Secret", true),
            entry("Secret2", true),
            entry("Public", true),
        ],
    );
    reader.dir(&format!("{r}\\Secret"), vec![entry("hidden.txt", false)]);
    reader.dir(&format!("{r}\\Secret2"), vec![entry("kept.txt", false)]);
    reader.dir(&format!("{r}\\Public"), vec![entry("shown.txt", false)]);
    let extra = vec![String::from(r"C:\Openotch\Secret")];
    let outcome = walk_roots(
        &[root()],
        &extra,
        CrawlLimits::default(),
        &reader,
        &no_cancel,
    );
    let paths: Vec<&str> = outcome
        .entries
        .iter()
        .map(|entry| entry.path.as_str())
        .collect();
    assert!(paths.contains(&r"C:\Openotch\Secret2\kept.txt"));
    assert!(paths.contains(&r"C:\Openotch\Public\shown.txt"));
    assert!(!paths.iter().any(|path| path.contains(r"\Secret\")));
    let roots = vec![root()];
    assert!(is_excluded_path(
        Path::new(r"C:\Openotch\Secret\hidden.txt"),
        &roots,
        &extra
    ));
    assert!(!is_excluded_path(
        Path::new(r"C:\Openotch\Secret2\kept.txt"),
        &roots,
        &extra
    ));
    assert!(!is_excluded_path(
        Path::new(r"C:\Openotch\Public\shown.txt"),
        &roots,
        &extra
    ));
}

#[test]
fn excluded_components_are_relative_to_the_indexed_root() {
    let temp_root = PathBuf::from(r"C:\Users\Synthetic\AppData\Local\Temp\openotch-index");
    let child = temp_root.join("docs").join("plan.md");
    assert!(!is_excluded_path(
        &child,
        std::slice::from_ref(&temp_root),
        &[]
    ));
    let hidden = temp_root.join("node_modules").join("pkg").join("index.js");
    assert!(is_excluded_path(
        &hidden,
        std::slice::from_ref(&temp_root),
        &[]
    ));
}

#[test]
fn entry_memory_and_disk_limits_stop_and_mark_partial() {
    let mut reader = FakeReader::new();
    let r = key(r"C:\Openotch");
    reader.dir(
        &r,
        vec![
            entry("a.txt", false),
            entry("b.txt", false),
            entry("c.txt", false),
        ],
    );
    let entry_limit = walk_roots(
        &[root()],
        &[],
        CrawlLimits {
            max_entries: 2,
            ..CrawlLimits::default()
        },
        &reader,
        &no_cancel,
    );
    assert_eq!(entry_limit.entries.len(), 2);
    assert!(entry_limit.partial);
    assert!(
        entry_limit
            .reason
            .as_deref()
            .is_some_and(|reason| reason.contains("2 item limit"))
    );
    let first_memory = entry_memory_bytes("a.txt".len(), (r"C:\Openotch\a.txt").len());
    let memory_limit = walk_roots(
        &[root()],
        &[],
        CrawlLimits {
            max_memory_bytes: first_memory,
            ..CrawlLimits::default()
        },
        &reader,
        &no_cancel,
    );
    assert_eq!(memory_limit.entries.len(), 1);
    assert!(memory_limit.partial);
    assert_eq!(
        memory_limit.reason.as_deref(),
        Some("Stopped at the memory limit")
    );
    let first_disk = entry_disk_bytes("a.txt".len(), (r"C:\Openotch\a.txt").len());
    let disk_limit = walk_roots(
        &[root()],
        &[],
        CrawlLimits {
            max_disk_bytes: first_disk,
            ..CrawlLimits::default()
        },
        &reader,
        &no_cancel,
    );
    assert_eq!(disk_limit.entries.len(), 1);
    assert!(disk_limit.partial);
    assert_eq!(
        disk_limit.reason.as_deref(),
        Some("Stopped at the index size limit")
    );
}

#[test]
fn invalid_names_and_cancellation_are_bounded() {
    let mut reader = FakeReader::new();
    let r = key(r"C:\Openotch");
    let long_name = "a".repeat(MAX_INDEX_NAME_CHARS + 1);
    reader.dir(
        &r,
        vec![
            entry(&long_name, false),
            entry("ok.txt", false),
            entry("later.txt", false),
        ],
    );
    let outcome = walk_roots(&[root()], &[], CrawlLimits::default(), &reader, &no_cancel);
    assert_eq!(outcome.skipped_invalid, 1);
    assert_eq!(outcome.entries.len(), 2);
    let calls = AtomicU64::new(0);
    let cancel_calls = AtomicU64::new(0);
    let cancel = || {
        calls.fetch_add(1, Ordering::SeqCst);
        cancel_calls.fetch_add(1, Ordering::SeqCst) > 2
    };
    let cancelled = walk_roots(&[root()], &[], CrawlLimits::default(), &reader, &cancel);
    assert!(cancelled.cancelled);
    assert!(calls.load(Ordering::SeqCst) > 2);
}

#[test]
fn real_temp_tree_crawls_only_indexable_entries() {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("openotch-index-walk-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("keep").join("node_modules")).expect("create dirs");
    fs::create_dir_all(dir.join("keep").join("AppData")).expect("create dirs");
    fs::create_dir_all(dir.join("visible").join("nested")).expect("create dirs");
    fs::write(dir.join("keep").join("a.txt"), b"a").expect("write");
    fs::write(dir.join("keep").join("node_modules").join("b.txt"), b"b").expect("write");
    fs::write(dir.join("keep").join("AppData").join("c.txt"), b"c").expect("write");
    fs::write(dir.join("visible").join("nested").join("d.txt"), b"d").expect("write");
    let extras: Vec<String> = Vec::new();
    let outcome = walk_roots(
        std::slice::from_ref(&dir),
        &extras,
        CrawlLimits::default(),
        &StdDirectoryReader,
        &no_cancel,
    );
    let paths: Vec<&str> = outcome
        .entries
        .iter()
        .map(|entry| entry.path.as_str())
        .collect();
    assert!(paths.iter().any(|path| path.ends_with(r"keep\a.txt")));
    assert!(
        paths
            .iter()
            .any(|path| path.ends_with(r"visible\nested\d.txt"))
    );
    assert!(!paths.iter().any(|path| path.contains(r"keep\node_modules")));
    assert!(!paths.iter().any(|path| path.contains(r"keep\AppData")));
    assert!(!outcome.partial, "readable temp tree is complete");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn drive_root_and_user_root_normalization() {
    assert_eq!(
        normalize_drive_root(Path::new("C:\\")).and_then(|path| path.to_str().map(str::to_owned)),
        Some(String::from("c:\\"))
    );
    assert_eq!(
        normalize_drive_root(Path::new("D:/")),
        Some(PathBuf::from("d:\\"))
    );
    assert_eq!(
        normalize_drive_root(Path::new("E:")),
        Some(PathBuf::from("e:\\"))
    );
    assert_eq!(
        normalize_drive_root(Path::new(r"\\?\F:\")),
        Some(PathBuf::from("f:\\"))
    );
    for rejected in [r"C:\folder", r"relative", r"\\server\share", r"1:\"] {
        assert!(
            normalize_drive_root(Path::new(rejected)).is_none(),
            "{rejected}"
        );
    }
    let roots = normalize_drive_roots(&[
        PathBuf::from("C:\\"),
        PathBuf::from("c:/"),
        PathBuf::from("D:\\"),
        PathBuf::from("bad"),
    ]);
    assert_eq!(roots, vec![PathBuf::from("c:\\"), PathBuf::from("d:\\")]);

    assert_eq!(
        normalize_absolute_root(Path::new(r"C:\Openotch\Documents\")),
        Some(PathBuf::from(r"C:\Openotch\Documents"))
    );
    for rejected in [
        r"Documents\notes",
        r"C:\Openotch\..\secret",
        r"\\server\share\dir",
    ] {
        if rejected.starts_with("\\\\") {
            assert!(normalize_absolute_root(Path::new(rejected)).is_some());
        } else {
            assert!(
                normalize_absolute_root(Path::new(rejected)).is_none(),
                "{rejected}"
            );
        }
    }
    let user = normalize_user_roots(&[
        PathBuf::from(r"C:\Openotch\Documents\"),
        PathBuf::from(r"c:\openotch\documents"),
    ]);
    assert_eq!(user.len(), 1);
}

#[test]
fn roots_drop_contained_subfolders_and_signature_is_stable() {
    let settings = super::super::index::FileIndexSettings {
        enabled: true,
        user_folders: vec![PathBuf::from(r"C:\Openotch\Documents")],
        drive_roots: vec![PathBuf::from("C:\\")],
        extra_exclusions: Vec::new(),
    };
    assert_eq!(settings.roots(), vec![PathBuf::from("c:\\")]);
    let other = super::super::index::FileIndexSettings {
        user_folders: vec![PathBuf::from(r"D:\Openotch\Documents")],
        ..settings.clone()
    };
    assert_ne!(settings.signature(), other.signature());
    assert_eq!(settings.signature(), settings.clone().signature());
}
#[test]
fn checkpoint_requires_both_entry_count_and_elapsed_time() {
    assert!(!checkpoint_due(0, Duration::from_secs(60)));
    assert!(!checkpoint_due(
        CHECKPOINT_ENTRY_INTERVAL - 1,
        Duration::from_secs(60)
    ));
    assert!(!checkpoint_due(
        CHECKPOINT_ENTRY_INTERVAL,
        CHECKPOINT_TIME_INTERVAL - Duration::from_millis(1)
    ));
    assert!(checkpoint_due(
        CHECKPOINT_ENTRY_INTERVAL,
        CHECKPOINT_TIME_INTERVAL
    ));
    assert!(checkpoint_due(
        CHECKPOINT_ENTRY_INTERVAL * 2,
        CHECKPOINT_TIME_INTERVAL * 2
    ));
}

#[test]
fn crawl_checkpoints_are_time_gated_and_keep_all_entries() {
    let mut reader = FakeReader::new();
    let r = key(r"C:\Openotch");
    let total = CHECKPOINT_ENTRY_INTERVAL + 2;
    reader.dir(
        &r,
        (0..total)
            .map(|index| entry(&format!("f{index:05}.txt"), false))
            .collect(),
    );

    let frozen = Duration::ZERO;
    let mut frozen_now = || frozen;
    let mut none = Vec::new();
    let outcome = walk_roots_with_checkpoint_clock(
        &[root()],
        &[],
        CrawlLimits::default(),
        &reader,
        &no_cancel,
        &mut |entries: &[SearchFile]| none.push(entries.len()),
        &mut frozen_now,
    );
    assert_eq!(outcome.entries.len(), total);
    assert!(
        none.is_empty(),
        "a fast crawl below the time window takes no checkpoint"
    );

    let mut tick = Duration::ZERO;
    let mut ticking_now = || {
        tick += Duration::from_secs(10);
        tick
    };
    let mut checkpoints = Vec::new();
    let outcome = walk_roots_with_checkpoint_clock(
        &[root()],
        &[],
        CrawlLimits::default(),
        &reader,
        &no_cancel,
        &mut |entries: &[SearchFile]| checkpoints.push(entries.len()),
        &mut ticking_now,
    );
    assert_eq!(outcome.entries.len(), total);
    assert_eq!(
        checkpoints,
        vec![CHECKPOINT_ENTRY_INTERVAL],
        "one checkpoint at the entry threshold per time window"
    );
    assert_eq!(outcome.entries[0].name, "f00000.txt");
    assert_eq!(
        outcome.entries[total - 1].name,
        format!("f{:05}.txt", total - 1)
    );
}
