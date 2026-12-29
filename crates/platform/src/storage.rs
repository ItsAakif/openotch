//! Safe allowlist cleaner for temporary files and known cache directories.
//!
//! Only the directories resolved by [`resolve_roots`] are ever scanned or
//! deleted: `%TEMP%`, Windows Temp, the delivery-optimization cache, crash
//! dumps, GPU shader caches, Explorer thumbnail databases and the media/GPU
//! caches of Edge, Chrome, Brave, Vivaldi and Opera. Documents, downloads,
//! settings, cookies, history and local storage are never targeted. Symlinks
//! and reparse points are never followed, files modified inside the grace
//! window are kept, locked files are skipped, and walks are bounded in depth
//! and entry count.

use std::env;
use std::ffi::OsStr;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Files modified less than this many minutes ago are kept by default.
const DEFAULT_GRACE_MINUTES: u64 = 10;
/// Deepest directory level a walk descends below its root.
const MAX_DEPTH: usize = 20;
/// Most directory entries one scan or clean examines in total.
const MAX_ENTRIES: usize = 200_000;

/// Label for the user's temporary directory.
const LABEL_TEMP: &str = "temp";
/// Label for the machine-wide Windows Temp directory.
const LABEL_WINDOWS_TEMP: &str = "windows temp";
/// Label for the delivery-optimization cache.
const LABEL_DELIVERY_OPTIMIZATION: &str = "delivery optimization";
/// Label for local crash dumps.
const LABEL_CRASH_DUMPS: &str = "crash dumps";
/// Label for the Direct3D shader cache.
const LABEL_D3DSCACHE: &str = "d3d shader cache";
/// Label for the NVIDIA DirectX shader cache.
const LABEL_NVIDIA_DX: &str = "nvidia dx cache";
/// Label for the NVIDIA OpenGL shader cache.
const LABEL_NVIDIA_GL: &str = "nvidia gl cache";
/// Label for the AMD DirectX shader cache.
const LABEL_AMD_DX: &str = "amd dx cache";
/// Label for Explorer thumbnail databases.
const LABEL_THUMBCACHE: &str = "thumbnail cache";
/// Label for Edge caches.
const LABEL_EDGE: &str = "edge caches";
/// Label for Chrome caches.
const LABEL_CHROME: &str = "chrome caches";
/// Label for Brave caches.
const LABEL_BRAVE: &str = "brave caches";
/// Label for Vivaldi caches.
const LABEL_VIVALDI: &str = "vivaldi caches";
/// Label for Opera caches.
const LABEL_OPERA: &str = "opera caches";

/// Per-browser cache directories that are safe to clear inside a profile.
const PROFILE_CACHES: [&str; 6] = [
    "Cache/Cache_Data",
    "Code Cache",
    "GPUCache",
    "Service Worker/CacheStorage",
    "DawnGraphiteCache",
    "DawnWebGPUCache",
];

/// Browser-wide shader caches stored next to the profile directories.
const SHARED_CACHES: [&str; 3] = ["GrShaderCache", "ShaderCache", "GraphiteDawnCache"];

/// Bytes and file count found for one target label.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StorageTarget {
    /// Human-readable allowlist label.
    pub label: &'static str,
    /// Total size of the eligible files, in bytes.
    pub bytes: u64,
    /// Number of eligible files.
    pub files: usize,
}

/// What [`scan_storage`] found across every allowlisted target.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StorageReport {
    /// Total size of files that [`clean_storage`] may remove, in bytes.
    pub reclaimable_bytes: u64,
    /// Total number of those files.
    pub files: usize,
    /// One entry per allowlisted target label that exists on disk.
    pub targets: Vec<StorageTarget>,
}

/// How many files [`clean_storage`] removed and skipped.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CleanReport {
    /// Files removed successfully.
    pub deleted_files: usize,
    /// Files left in place because the delete call failed (locked or denied).
    pub skipped_locked: usize,
    /// Files left in place because they were modified inside the grace window.
    pub skipped_recent: usize,
    /// Total size of the removed files, in bytes.
    pub freed_bytes: u64,
}

/// Why a storage operation could not run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StorageError {
    /// Neither `TEMP` nor `TMP` names a temporary directory.
    NoTempDirectory,
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoTempDirectory => f.write_str("no temporary directory is set in TEMP or TMP"),
        }
    }
}

impl std::error::Error for StorageError {}

/// Whether a cache file may be removed.
///
/// A file is removable only when it is not a symlink or reparse point and its
/// age (time since the last modification) is at least the grace window.
#[must_use]
pub fn should_delete(age: Duration, grace: Duration, is_reparse: bool) -> bool {
    !is_reparse && age >= grace
}

/// What a resolved root contains and how it is walked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RootKind {
    /// Walk the directory tree, bounded by depth and entries.
    Tree,
    /// Look only at `thumbcache_*.db` files directly in the directory.
    ThumbcacheFiles,
}

/// One allowlisted directory with the label it reports under.
struct Root {
    label: &'static str,
    path: PathBuf,
    kind: RootKind,
}

/// How a Chromium browser stores profiles under its base directory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ProfileLayout {
    /// Profiles are `Default` and `Profile N` children of a `User Data` root.
    UserData,
    /// The base directory is the only profile, as in `Opera Stable`.
    SingleProfile,
}

/// Remaining entry budget shared by every root in one scan or clean.
struct Budget {
    remaining: usize,
}

impl Budget {
    /// Start with the full [`MAX_ENTRIES`] allowance.
    const fn new() -> Self {
        Self {
            remaining: MAX_ENTRIES,
        }
    }

    /// Charge one directory entry; false once the allowance is spent.
    fn take(&mut self) -> bool {
        if self.remaining == 0 {
            return false;
        }
        self.remaining -= 1;
        true
    }
}

/// Accumulated bytes and files for one root.
#[derive(Default)]
struct ScanTotals {
    bytes: u64,
    files: usize,
}

/// Whether `meta` describes a symlink or a Windows reparse point.
fn is_reparse_point(meta: &fs::Metadata) -> bool {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::fs::MetadataExt;

        /// `FILE_ATTRIBUTE_REPARSE_POINT` from the Windows file attribute flags.
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    meta.file_type().is_symlink()
}

/// Time since `meta` was last modified; zero when unknown or in the future.
fn file_age(meta: &fs::Metadata, now: SystemTime) -> Duration {
    meta.modified()
        .ok()
        .and_then(|modified| now.duration_since(modified).ok())
        .unwrap_or(Duration::ZERO)
}

/// Build the allowlisted roots from the environment.
///
/// Missing environment variables simply omit their roots. Only a missing
/// temporary directory is an error, because it anchors the user temp target.
fn resolve_roots() -> Result<Vec<Root>, StorageError> {
    let temp = env::var_os("TEMP")
        .or_else(|| env::var_os("TMP"))
        .map(PathBuf::from)
        .ok_or(StorageError::NoTempDirectory)?;
    let mut roots = vec![Root {
        label: LABEL_TEMP,
        path: temp,
        kind: RootKind::Tree,
    }];
    if let Some(windir) = env::var_os("WINDIR").map(PathBuf::from) {
        roots.push(Root {
            label: LABEL_WINDOWS_TEMP,
            path: windir.join("Temp"),
            kind: RootKind::Tree,
        });
        let delivery = windir
            .join("ServiceProfiles")
            .join("NetworkService")
            .join("AppData")
            .join("Local")
            .join("Microsoft")
            .join("Windows")
            .join("DeliveryOptimization")
            .join("Cache");
        roots.push(Root {
            label: LABEL_DELIVERY_OPTIMIZATION,
            path: delivery,
            kind: RootKind::Tree,
        });
    }
    if let Some(local) = env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        let tree = |label: &'static str, path: PathBuf| Root {
            label,
            path,
            kind: RootKind::Tree,
        };
        roots.push(tree(LABEL_CRASH_DUMPS, local.join("CrashDumps")));
        roots.push(tree(LABEL_D3DSCACHE, local.join("D3DSCache")));
        roots.push(tree(LABEL_NVIDIA_DX, local.join("NVIDIA").join("DXCache")));
        roots.push(tree(LABEL_NVIDIA_GL, local.join("NVIDIA").join("GLCache")));
        roots.push(tree(LABEL_AMD_DX, local.join("AMD").join("DxCache")));
        roots.push(Root {
            label: LABEL_THUMBCACHE,
            path: local.join("Microsoft").join("Windows").join("Explorer"),
            kind: RootKind::ThumbcacheFiles,
        });
        roots.extend(chromium_roots(
            &local,
            &["Microsoft", "Edge", "User Data"],
            LABEL_EDGE,
            ProfileLayout::UserData,
        ));
        roots.extend(chromium_roots(
            &local,
            &["Google", "Chrome", "User Data"],
            LABEL_CHROME,
            ProfileLayout::UserData,
        ));
        roots.extend(chromium_roots(
            &local,
            &["BraveSoftware", "Brave-Browser", "User Data"],
            LABEL_BRAVE,
            ProfileLayout::UserData,
        ));
        roots.extend(chromium_roots(
            &local,
            &["Vivaldi", "User Data"],
            LABEL_VIVALDI,
            ProfileLayout::UserData,
        ));
        roots.extend(chromium_roots(
            &local,
            &["Opera Software", "Opera Stable"],
            LABEL_OPERA,
            ProfileLayout::SingleProfile,
        ));
    }
    Ok(roots)
}

/// Build the allowlisted cache roots for one Chromium-based browser.
fn chromium_roots(
    local_app_data: &Path,
    relative: &[&str],
    label: &'static str,
    layout: ProfileLayout,
) -> Vec<Root> {
    let mut base = local_app_data.to_path_buf();
    for part in relative {
        base.push(part);
    }
    let mut roots = Vec::new();
    for shared in SHARED_CACHES {
        roots.push(Root {
            label,
            path: base.join(shared),
            kind: RootKind::Tree,
        });
    }
    roots.push(Root {
        label,
        path: base.join("Crashpad").join("reports"),
        kind: RootKind::Tree,
    });
    let profiles = match layout {
        ProfileLayout::UserData => profile_dirs(&base),
        ProfileLayout::SingleProfile => vec![base],
    };
    for profile in profiles {
        for cache in PROFILE_CACHES {
            let mut path = profile.clone();
            for part in cache.split('/') {
                path.push(part);
            }
            roots.push(Root {
                label,
                path,
                kind: RootKind::Tree,
            });
        }
    }
    roots
}

/// List `Default` and `Profile N` directories under a Chromium `User Data` root.
fn profile_dirs(user_data: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(user_data) else {
        return Vec::new();
    };
    let mut profiles = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let is_profile = name == "Default" || name.starts_with("Profile ");
        if !is_profile {
            continue;
        }
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.is_dir() && !is_reparse_point(&meta) {
            profiles.push(path);
        }
    }
    profiles.sort();
    profiles
}

/// Keep only roots that exist as real, non-reparse directories.
fn existing_roots(roots: Vec<Root>) -> Vec<Root> {
    roots
        .into_iter()
        .filter(|root| {
            fs::symlink_metadata(&root.path)
                .is_ok_and(|meta| meta.is_dir() && !is_reparse_point(&meta))
        })
        .collect()
}

/// Match an Explorer thumbnail database file name.
fn is_thumbcache_name(name: &OsStr) -> bool {
    let Some(name) = name.to_str() else {
        return false;
    };
    let lower = name.to_ascii_lowercase();
    lower.starts_with("thumbcache_") && lower.ends_with(".db")
}

/// Walk a tree and total the files that [`should_delete`] would remove.
fn scan_tree(
    root: &Path,
    grace: Duration,
    now: SystemTime,
    budget: &mut Budget,
    totals: &mut ScanTotals,
) {
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries {
            if !budget.take() {
                return;
            }
            let Ok(entry) = entry else {
                continue;
            };
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if is_reparse_point(&meta) {
                continue;
            }
            if meta.is_dir() {
                if depth < MAX_DEPTH {
                    stack.push((path, depth + 1));
                }
            } else if meta.is_file()
                && should_delete(file_age(&meta, now), grace, is_reparse_point(&meta))
            {
                totals.files += 1;
                totals.bytes = totals.bytes.saturating_add(meta.len());
            }
        }
    }
}

/// Total matching thumbnail databases directly inside `dir`.
fn scan_thumbcache(
    dir: &Path,
    grace: Duration,
    now: SystemTime,
    budget: &mut Budget,
    totals: &mut ScanTotals,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries {
        if !budget.take() {
            return;
        }
        let Ok(entry) = entry else {
            continue;
        };
        if !is_thumbcache_name(&entry.file_name()) {
            continue;
        }
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.is_file() && should_delete(file_age(&meta, now), grace, is_reparse_point(&meta)) {
            totals.files += 1;
            totals.bytes = totals.bytes.saturating_add(meta.len());
        }
    }
}

/// Delete one eligible file and update `report` with the outcome.
fn clean_file(
    path: &Path,
    meta: &fs::Metadata,
    grace: Duration,
    now: SystemTime,
    report: &mut CleanReport,
) {
    if is_reparse_point(meta) {
        return;
    }
    if !should_delete(file_age(meta, now), grace, false) {
        report.skipped_recent += 1;
        return;
    }
    match fs::remove_file(path) {
        Ok(()) => {
            report.deleted_files += 1;
            report.freed_bytes = report.freed_bytes.saturating_add(meta.len());
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            // The file disappeared between listing and removal; nothing was kept.
        }
        Err(_) => report.skipped_locked += 1,
    }
}

/// Walk a tree and remove every eligible file, counting skips.
fn clean_tree(
    root: &Path,
    grace: Duration,
    now: SystemTime,
    budget: &mut Budget,
    report: &mut CleanReport,
) {
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries {
            if !budget.take() {
                return;
            }
            let Ok(entry) = entry else {
                continue;
            };
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if is_reparse_point(&meta) {
                continue;
            }
            if meta.is_dir() {
                if depth < MAX_DEPTH {
                    stack.push((path, depth + 1));
                }
                continue;
            }
            if meta.is_file() {
                clean_file(&path, &meta, grace, now, report);
            }
        }
    }
}

/// Remove matching thumbnail databases directly inside `dir`.
fn clean_thumbcache(
    dir: &Path,
    grace: Duration,
    now: SystemTime,
    budget: &mut Budget,
    report: &mut CleanReport,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries {
        if !budget.take() {
            return;
        }
        let Ok(entry) = entry else {
            continue;
        };
        if !is_thumbcache_name(&entry.file_name()) {
            continue;
        }
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.is_file() {
            clean_file(&path, &meta, grace, now, report);
        }
    }
}

/// Add one root's totals to `targets`, merging labels that appear twice.
fn add_target(targets: &mut Vec<StorageTarget>, label: &'static str, totals: &ScanTotals) {
    if let Some(existing) = targets.iter_mut().find(|target| target.label == label) {
        existing.bytes = existing.bytes.saturating_add(totals.bytes);
        existing.files = existing.files.saturating_add(totals.files);
    } else {
        targets.push(StorageTarget {
            label,
            bytes: totals.bytes,
            files: totals.files,
        });
    }
}

/// Scan every allowlisted target and report what the cleaner could reclaim.
///
/// Files modified inside the default ten-minute grace window are excluded so
/// the reported total matches what [`clean_storage`] would remove with the
/// same grace. Roots that do not exist are omitted; locked status is not
/// probed during a scan.
///
/// # Errors
///
/// Returns [`StorageError::NoTempDirectory`] when neither `TEMP` nor `TMP`
/// names a temporary directory.
pub fn scan_storage() -> Result<StorageReport, StorageError> {
    let roots = existing_roots(resolve_roots()?);
    let grace = Duration::from_secs(DEFAULT_GRACE_MINUTES * 60);
    let now = SystemTime::now();
    let mut budget = Budget::new();
    let mut targets: Vec<StorageTarget> = Vec::new();
    for root in &roots {
        let mut totals = ScanTotals::default();
        match root.kind {
            RootKind::Tree => scan_tree(&root.path, grace, now, &mut budget, &mut totals),
            RootKind::ThumbcacheFiles => {
                scan_thumbcache(&root.path, grace, now, &mut budget, &mut totals);
            }
        }
        add_target(&mut targets, root.label, &totals);
    }
    let reclaimable_bytes = targets
        .iter()
        .fold(0u64, |sum, target| sum.saturating_add(target.bytes));
    let files = targets
        .iter()
        .fold(0usize, |sum, target| sum.saturating_add(target.files));
    Ok(StorageReport {
        reclaimable_bytes,
        files,
        targets,
    })
}

/// Delete eligible files from every allowlisted target.
///
/// `grace_minutes` is the modification grace window: files modified less than
/// that many minutes ago are kept and counted in `skipped_recent`. Files that
/// cannot be deleted (locked or denied) are counted in `skipped_locked`.
/// Symlinks and reparse points are never followed or removed, and the walk
/// stops after [`MAX_ENTRIES`] entries or [`MAX_DEPTH`] directory levels.
///
/// # Errors
///
/// Returns [`StorageError::NoTempDirectory`] when neither `TEMP` nor `TMP`
/// names a temporary directory.
pub fn clean_storage(grace_minutes: u64) -> Result<CleanReport, StorageError> {
    let roots = existing_roots(resolve_roots()?);
    let grace = Duration::from_secs(grace_minutes.saturating_mul(60));
    let now = SystemTime::now();
    let mut budget = Budget::new();
    let mut report = CleanReport::default();
    for root in &roots {
        match root.kind {
            RootKind::Tree => clean_tree(&root.path, grace, now, &mut budget, &mut report),
            RootKind::ThumbcacheFiles => {
                clean_thumbcache(&root.path, grace, now, &mut budget, &mut report);
            }
        }
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    /// Scratch directory under the system temp dir, removed on drop.
    struct ScratchDir(PathBuf);

    impl ScratchDir {
        fn new(tag: &str) -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let nanos = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map(|elapsed| elapsed.as_nanos())
                .unwrap_or(0);
            let path = env::temp_dir().join(format!("{tag}-{}-{nanos}-{id}", std::process::id()));
            fs::create_dir_all(&path).expect("create scratch directory");
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for ScratchDir {
        fn drop(&mut self) {
            // Best effort: the scratch directory lives under the system temp dir.
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn write_file(path: &Path, bytes: &[u8]) {
        fs::write(path, bytes).expect("write fixture file");
    }

    fn age_file(path: &Path, age: Duration) {
        let file = fs::OpenOptions::new()
            .write(true)
            .open(path)
            .expect("open fixture file");
        let modified = SystemTime::now() - age;
        file.set_modified(modified).expect("set fixture mtime");
    }

    #[test]
    fn should_delete_respects_grace_window_and_reparse_flag() {
        let grace = Duration::from_secs(600);
        assert!(!should_delete(Duration::ZERO, grace, false));
        assert!(!should_delete(Duration::from_secs(599), grace, false));
        assert!(should_delete(Duration::from_secs(600), grace, false));
        assert!(should_delete(Duration::from_secs(601), grace, false));
        assert!(!should_delete(Duration::from_secs(3_600), grace, true));
        assert!(should_delete(Duration::ZERO, Duration::ZERO, false));
    }

    #[test]
    fn scan_and_clean_temp_tree_skips_recent_files() {
        let scratch = ScratchDir::new("openotch-storage-test");
        let root = scratch.path().to_path_buf();
        let nested = root.join("nested");
        fs::create_dir_all(&nested).expect("create nested directory");
        let old = root.join("old.tmp");
        let old_nested = nested.join("old-nested.tmp");
        let recent = root.join("recent.tmp");
        write_file(&old, &[0u8; 10]);
        write_file(&old_nested, &[0u8; 25]);
        write_file(&recent, &[0u8; 7]);
        age_file(&old, Duration::from_secs(3_600));
        age_file(&old_nested, Duration::from_secs(3_600));

        let grace = Duration::from_secs(DEFAULT_GRACE_MINUTES * 60);
        let now = SystemTime::now();
        let mut budget = Budget::new();
        let mut totals = ScanTotals::default();
        scan_tree(&root, grace, now, &mut budget, &mut totals);
        assert_eq!(totals.files, 2, "only old files count as reclaimable");
        assert_eq!(totals.bytes, 35);

        let mut report = CleanReport::default();
        let mut budget = Budget::new();
        clean_tree(&root, grace, now, &mut budget, &mut report);
        assert_eq!(report.deleted_files, 2);
        assert_eq!(report.skipped_recent, 1);
        assert_eq!(report.skipped_locked, 0);
        assert_eq!(report.freed_bytes, 35);
        assert!(!old.exists(), "old file must be deleted");
        assert!(!old_nested.exists(), "nested old file must be deleted");
        assert!(recent.exists(), "recent file must be kept");

        // With no grace window the remaining recent file goes too.
        let mut report = CleanReport::default();
        let mut budget = Budget::new();
        clean_tree(
            &root,
            Duration::ZERO,
            SystemTime::now(),
            &mut budget,
            &mut report,
        );
        assert_eq!(report.deleted_files, 1);
        assert_eq!(report.skipped_recent, 0);
        assert_eq!(report.freed_bytes, 7);
        assert!(!recent.exists(), "recent file must go with a zero grace");
    }

    #[test]
    fn clean_tree_never_follows_directory_symlinks() {
        let scratch = ScratchDir::new("openotch-link-test");
        let root = scratch.path().to_path_buf();
        // A symlinked directory target must be skipped, not descended into.
        // On Windows creating symlinks needs elevation, so this test only
        // runs where the link could be created; the reparse rule itself is
        // covered by should_delete.
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;

            let outside = scratch.path().join("outside");
            fs::create_dir_all(&outside).expect("create outside directory");
            let target = outside.join("keep.tmp");
            write_file(&target, &[0u8; 4]);
            age_file(&target, Duration::from_secs(3_600));
            symlink(&outside, root.join("link")).expect("create directory symlink");

            let mut report = CleanReport::default();
            let mut budget = Budget::new();
            clean_tree(
                &root,
                Duration::from_secs(600),
                SystemTime::now(),
                &mut budget,
                &mut report,
            );
            assert_eq!(report.deleted_files, 0);
            assert!(target.exists(), "symlink target must not be touched");
        }
        #[cfg(not(unix))]
        {
            let _ = (&root, &scratch);
        }
    }

    #[test]
    fn thumbcache_scan_and_clean_only_touch_matching_files() {
        let scratch = ScratchDir::new("openotch-thumb-test");
        let root = scratch.path().to_path_buf();
        let old_thumb = root.join("thumbcache_96.db");
        let recent_thumb = root.join("thumbcache_256.db");
        let other = root.join("iconcache_96.db");
        write_file(&old_thumb, &[1u8; 12]);
        write_file(&recent_thumb, &[1u8; 3]);
        write_file(&other, &[1u8; 5]);
        age_file(&old_thumb, Duration::from_secs(3_600));
        age_file(&other, Duration::from_secs(3_600));

        let grace = Duration::from_secs(DEFAULT_GRACE_MINUTES * 60);
        let mut budget = Budget::new();
        let mut totals = ScanTotals::default();
        scan_thumbcache(&root, grace, SystemTime::now(), &mut budget, &mut totals);
        assert_eq!(totals.files, 1);
        assert_eq!(totals.bytes, 12);

        let mut report = CleanReport::default();
        let mut budget = Budget::new();
        clean_thumbcache(&root, grace, SystemTime::now(), &mut budget, &mut report);
        assert_eq!(report.deleted_files, 1);
        assert_eq!(report.skipped_recent, 1);
        assert_eq!(report.freed_bytes, 12);
        assert!(!old_thumb.exists());
        assert!(recent_thumb.exists(), "recent thumbnail must stay");
        assert!(other.exists(), "non-thumbnail cache must stay");
    }

    #[test]
    fn thumbcache_names_match_only_db_thumbnails() {
        assert!(is_thumbcache_name(OsStr::new("thumbcache_96.db")));
        assert!(is_thumbcache_name(OsStr::new("thumbcache_idx.db")));
        assert!(is_thumbcache_name(OsStr::new("THUMBCACHE_256.DB")));
        assert!(!is_thumbcache_name(OsStr::new("thumbcache_96.db.tmp")));
        assert!(!is_thumbcache_name(OsStr::new("iconcache_96.db")));
        assert!(!is_thumbcache_name(OsStr::new("thumbcache_.dbx")));
    }

    #[test]
    fn chromium_roots_cover_only_shader_crash_and_media_caches() {
        let scratch = ScratchDir::new("openotch-browser-test");
        let user_data = scratch.path().join("User Data");
        for relative in [
            "GrShaderCache",
            "ShaderCache",
            "GraphiteDawnCache",
            "Crashpad/reports",
            "Default/Cache/Cache_Data",
            "Default/Code Cache",
            "Default/GPUCache",
            "Default/Service Worker/CacheStorage",
            "Default/DawnGraphiteCache",
            "Default/DawnWebGPUCache",
            "Default/Local Storage",
            "Default/Network",
            "Default/IndexedDB",
            "Profile 1/Cache/Cache_Data",
            "Profile 1/Local Storage",
            "System Profile/Cache/Cache_Data",
        ] {
            fs::create_dir_all(user_data.join(relative)).expect("create fake profile directory");
        }
        let roots = chromium_roots(
            scratch.path(),
            &["User Data"],
            "test",
            ProfileLayout::UserData,
        );
        let paths: Vec<PathBuf> = roots.iter().map(|root| root.path.clone()).collect();
        let has = |needle: &str| paths.iter().any(|path| path.ends_with(needle));
        assert!(has("GrShaderCache"));
        assert!(has("ShaderCache"));
        assert!(has("GraphiteDawnCache"));
        assert!(has("Crashpad/reports"));
        assert!(has("Default/Cache/Cache_Data"));
        assert!(has("Default/Code Cache"));
        assert!(has("Default/GPUCache"));
        assert!(has("Default/Service Worker/CacheStorage"));
        assert!(has("Default/DawnGraphiteCache"));
        assert!(has("Default/DawnWebGPUCache"));
        assert!(has("Profile 1/Cache/Cache_Data"));
        for path in &paths {
            let text = path.to_string_lossy().to_ascii_lowercase();
            assert!(!text.contains("local storage"), "must not target {text}");
            assert!(!text.contains("indexeddb"), "must not target {text}");
            assert!(!text.contains("network"), "must not target {text}");
            assert!(!text.contains("system profile"), "must not target {text}");
        }
    }

    #[test]
    fn single_profile_layout_uses_the_base_as_the_profile() {
        let roots = chromium_roots(
            Path::new("C:/local"),
            &["Opera Software", "Opera Stable"],
            "opera",
            ProfileLayout::SingleProfile,
        );
        let paths: Vec<PathBuf> = roots.iter().map(|root| root.path.clone()).collect();
        assert!(
            paths
                .iter()
                .any(|path| path.ends_with("Opera Stable/GPUCache"))
        );
        assert!(
            paths
                .iter()
                .any(|path| path.ends_with("Opera Stable/GrShaderCache"))
        );
        assert!(
            paths
                .iter()
                .any(|path| path.ends_with("Opera Stable/Crashpad/reports"))
        );
    }

    #[test]
    fn budget_stops_after_max_entries() {
        let mut budget = Budget::new();
        for _ in 0..MAX_ENTRIES {
            assert!(budget.take());
        }
        assert!(!budget.take());
    }

    #[test]
    fn storage_error_display_names_the_missing_variable() {
        assert_eq!(
            StorageError::NoTempDirectory.to_string(),
            "no temporary directory is set in TEMP or TMP"
        );
    }
}
