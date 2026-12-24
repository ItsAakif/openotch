//! Bounded iterative directory crawl for the filename index.
//!
//! The walker never recurses, never follows reparse points or junctions and
//! prunes excluded directory components before descent. All limits are checked
//! per entry; reaching one stops the crawl and returns the partial entries with
//! an honest reason. Unit tests use a fake reader or tiny directories under the
//! test temp directory only.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

use super::super::settings::normalize_exclusions;
use super::super::types::{SearchFile, SearchFileData};

/// Hard cap on indexed entries (OQ9 default).
pub const MAX_INDEX_ENTRIES: u32 = 250_000;
/// In-memory index cap in bytes (64 MiB).
pub const MAX_INDEX_MEMORY_BYTES: usize = 64 * 1024 * 1024;
/// On-disk binary index cap in bytes (128 MiB).
pub const MAX_INDEX_DISK_BYTES: usize = 128 * 1024 * 1024;
/// Longest accepted indexed path, in characters.
pub const MAX_INDEX_PATH_CHARS: usize = 4096;
/// Longest accepted indexed file name, in characters.
pub const MAX_INDEX_NAME_CHARS: usize = 260;
/// Entry record overhead in the binary store, in bytes.
pub const ENTRY_DISK_OVERHEAD: usize = 7;
/// Estimated per-entry allocator/map overhead for the memory budget.
pub const ENTRY_MEMORY_OVERHEAD: usize = 64;
/// Minimum new entries between background checkpoint callbacks during a crawl.
pub const CHECKPOINT_ENTRY_INTERVAL: usize = 32_768;
/// Minimum time between background checkpoint callbacks during a crawl.
pub const CHECKPOINT_TIME_INTERVAL: Duration = Duration::from_secs(5);
/// Default excluded directory components, matched case-insensitively.
pub const DEFAULT_EXCLUDED_COMPONENTS: [&str; 11] = [
    "AppData",
    "node_modules",
    ".git",
    "$Recycle.Bin",
    "System Volume Information",
    "__pycache__",
    ".cargo",
    ".rustup",
    ".gradle",
    ".nuget",
    "Windows",
];

/// Windows reparse point attribute value from `FILE_ATTRIBUTE_REPARSE_POINT`.
#[cfg(windows)]
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;

/// Caps applied to one crawl.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrawlLimits {
    /// Most entries collected.
    pub max_entries: u32,
    /// In-memory entry budget in bytes.
    pub max_memory_bytes: usize,
    /// On-disk encoded entry budget in bytes.
    pub max_disk_bytes: usize,
}

impl Default for CrawlLimits {
    fn default() -> Self {
        Self {
            max_entries: MAX_INDEX_ENTRIES,
            max_memory_bytes: MAX_INDEX_MEMORY_BYTES,
            max_disk_bytes: MAX_INDEX_DISK_BYTES,
        }
    }
}

/// One child returned by a directory reader.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirEntryInfo {
    /// Leaf name as UTF-8.
    pub name: String,
    /// Whether the child is a directory (not following reparse points).
    pub is_dir: bool,
    /// Whether the child is a reparse point (symlink, junction, cloud tag).
    pub is_reparse: bool,
}

/// Why reading one directory failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadDirError {
    /// Access was denied or the directory could not be opened.
    Unreadable,
    /// Any other I/O failure.
    Other(String),
}

impl fmt::Display for ReadDirError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable => formatter.write_str("folder is not readable"),
            Self::Other(reason) => write!(formatter, "folder read failed: {reason}"),
        }
    }
}

impl std::error::Error for ReadDirError {}

/// Directory listing seam used by the crawler and fake tests.
pub trait DirectoryReader: Send + Sync {
    /// List direct children of `dir`. Errors skip the directory.
    fn read_dir(&self, dir: &Path) -> Result<Vec<DirEntryInfo>, ReadDirError>;
}

/// Real filesystem reader; callers use it only on the index worker.
#[derive(Clone, Copy, Debug, Default)]
pub struct StdDirectoryReader;

impl DirectoryReader for StdDirectoryReader {
    fn read_dir(&self, dir: &Path) -> Result<Vec<DirEntryInfo>, ReadDirError> {
        let entries = fs::read_dir(dir).map_err(map_read_error)?;
        let mut out = Vec::new();
        for entry in entries {
            let entry = entry.map_err(map_read_error)?;
            let name = match entry.file_name().into_string() {
                Ok(name) => name,
                Err(_) => continue,
            };
            let path = entry.path();
            let Ok(metadata) = fs::symlink_metadata(&path) else {
                continue;
            };
            out.push(DirEntryInfo {
                name,
                is_dir: metadata.is_dir(),
                is_reparse: metadata_is_reparse(&metadata),
            });
        }
        Ok(out)
    }
}

fn map_read_error(error: io::Error) -> ReadDirError {
    if error.kind() == io::ErrorKind::PermissionDenied {
        ReadDirError::Unreadable
    } else {
        ReadDirError::Other(error.to_string())
    }
}

#[cfg(windows)]
fn metadata_is_reparse(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn metadata_is_reparse(metadata: &fs::Metadata) -> bool {
    metadata.file_type().is_symlink()
}

/// Data collected by one bounded crawl.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CrawlOutcome {
    /// Entries in stable path order.
    pub entries: Vec<SearchFile>,
    /// Whether a cap or unreadable folder left the index incomplete.
    pub partial: bool,
    /// First partial/unreadable reason, bounded to one short sentence.
    pub reason: Option<String>,
    /// Estimated in-memory bytes for the entries.
    pub memory_bytes: usize,
    /// Estimated on-disk bytes for the entries.
    pub disk_bytes: usize,
    /// Directories skipped because reading failed.
    pub skipped_unreadable: u32,
    /// Reparse points skipped without following or descending.
    pub skipped_reparse: u32,
    /// Paths skipped for invalid Unicode, control characters or length.
    pub skipped_invalid: u32,
    /// Roots whose listing succeeded at least once.
    pub roots_read: u32,
    /// Whether cancellation stopped the crawl.
    pub cancelled: bool,
}

/// Estimated in-memory bytes for one entry with `name_len` and `path_len` bytes.
#[must_use]
pub const fn entry_memory_bytes(name_len: usize, path_len: usize) -> usize {
    std::mem::size_of::<SearchFile>()
        + std::mem::size_of::<SearchFileData>()
        + name_len
        + path_len
        + ENTRY_MEMORY_OVERHEAD
}

/// Encoded on-disk bytes for one entry, matching the binary store layout.
#[must_use]
pub const fn entry_disk_bytes(name_len: usize, path_len: usize) -> usize {
    ENTRY_DISK_OVERHEAD + name_len + path_len
}

/// Case-insensitive check against the default excluded directory names.
#[must_use]
pub fn is_excluded_name(name: &str) -> bool {
    DEFAULT_EXCLUDED_COMPONENTS
        .iter()
        .any(|excluded| name.eq_ignore_ascii_case(excluded))
}

/// Normalize a fixed-drive root to lower-case `x:\`.
///
/// Accepts `C:\`, `C:/`, `C:` and the `\\?\` verbatim prefix. Subfolders,
/// UNC shares, relative paths and other volumes are rejected.
#[must_use]
pub fn normalize_drive_root(raw: &Path) -> Option<PathBuf> {
    let text = raw.to_str()?.trim();
    let text = text.strip_prefix("\\\\?\\").unwrap_or(text);
    let bytes = text.as_bytes();
    let [letter, b':', rest @ ..] = bytes else {
        return None;
    };
    if !letter.is_ascii_alphabetic() {
        return None;
    }
    if !(rest.is_empty() || rest == b"\\" || rest == b"/") {
        return None;
    }
    let letter = (*letter as char).to_ascii_lowercase();
    Some(PathBuf::from(format!("{letter}:\\")))
}

/// Normalize, dedupe and cap fixed-drive roots.
#[must_use]
pub fn normalize_drive_roots(raw: &[PathBuf]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for value in raw {
        let Some(root) = normalize_drive_root(value) else {
            continue;
        };
        if out.len() >= 26 {
            break;
        }
        if !out.iter().any(|existing| existing == &root) {
            out.push(root);
        }
    }
    out
}

/// Normalize one absolute folder root, keeping its casing and separators.
///
/// Rejects relative paths, `..` components, control characters, non-UTF-8
/// paths and paths over the index path bound. Overlong paths are skipped, not
/// truncated.
#[must_use]
pub fn normalize_absolute_root(raw: &Path) -> Option<PathBuf> {
    let text = raw.to_str()?.trim();
    if text.is_empty()
        || text.chars().any(char::is_control)
        || text.chars().count() > MAX_INDEX_PATH_CHARS
    {
        return None;
    }
    let bytes = text.as_bytes();
    let drive_absolute = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/');
    let unc = text.starts_with("\\\\") || text.starts_with("//");
    if !(drive_absolute || (unc && text.len() > 2)) {
        return None;
    }
    if text
        .split(['\\', '/'])
        .any(|part| part == ".." || part == ".")
    {
        return None;
    }
    let mut normalized = text.replace('/', "\\");
    while normalized.len() > 3 && normalized.ends_with('\\') {
        normalized.pop();
    }
    if normalized.chars().count() > MAX_INDEX_PATH_CHARS {
        return None;
    }
    Some(PathBuf::from(normalized))
}

/// Normalize and dedupe absolute root folders (case-insensitive for Windows).
#[must_use]
pub fn normalize_user_roots(raw: &[PathBuf]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for value in raw {
        let Some(root) = normalize_absolute_root(value) else {
            continue;
        };
        let key = root.to_string_lossy().to_lowercase();
        if !out
            .iter()
            .any(|existing| existing.to_string_lossy().to_lowercase() == key)
        {
            out.push(root);
        }
    }
    out
}

/// Case-insensitive normalized text used for extra-exclusion prefix comparison.
fn normalized_compare_text(raw: &str) -> String {
    raw.replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

fn path_within(text: &str, folder: &str) -> bool {
    let path = normalized_compare_text(text);
    let prefix = normalized_compare_text(folder);
    if path == prefix {
        return true;
    }
    path.strip_prefix(&prefix)
        .is_some_and(|rest| rest.starts_with('\\'))
}

fn is_extra_excluded(path: &Path, extras: &[String]) -> bool {
    let Some(text) = path.to_str() else {
        return true;
    };
    extras.iter().any(|folder| path_within(text, folder))
}

/// Whether a path is excluded relative to `roots` and extra exclusions.
///
/// Default component names are checked only below the matching indexed root so
/// an ancestor such as `AppData` in a temp root never excludes its contents.
#[must_use]
pub fn is_excluded_path(path: &Path, roots: &[PathBuf], extra_exclusions: &[String]) -> bool {
    let Some(text) = path.to_str() else {
        return true;
    };
    if text.chars().any(char::is_control) {
        return true;
    }
    let extras = normalize_exclusions(extra_exclusions);
    if extra_exclusions
        .iter()
        .any(|folder| path_within(text, folder))
        || extras.iter().any(|folder| path_within(text, folder))
    {
        return true;
    }
    let lower = text.replace('/', "\\").to_lowercase();
    for root in roots {
        let Some(root_text) = root.to_str() else {
            continue;
        };
        let root_norm = root_text
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_lowercase();
        if lower == root_norm {
            return false;
        }
        if let Some(rest) = lower.strip_prefix(&root_norm)
            && rest.starts_with('\\')
        {
            return rest
                .trim_start_matches('\\')
                .split('\\')
                .any(is_excluded_name);
        }
    }
    lower
        .split('\\')
        .skip(1)
        .any(|part| !part.is_empty() && is_excluded_name(part))
}

fn is_excluded_relative(relative: &Path) -> bool {
    relative.components().any(|component| match component {
        Component::Normal(name) => name.to_str().is_some_and(is_excluded_name),
        _ => false,
    })
}

fn set_partial_reason(outcome: &mut CrawlOutcome, reason: String) {
    outcome.partial = true;
    if outcome.reason.is_none() {
        outcome.reason = Some(reason);
    }
}

/// Run one bounded iterative crawl over `roots`.
#[must_use]
pub fn walk_roots(
    roots: &[PathBuf],
    extra_exclusions: &[String],
    limits: CrawlLimits,
    reader: &dyn DirectoryReader,
    should_cancel: &dyn Fn() -> bool,
) -> CrawlOutcome {
    walk_roots_with_checkpoint(
        roots,
        extra_exclusions,
        limits,
        reader,
        should_cancel,
        &mut |_| {},
    )
}

/// Run one bounded crawl and call `on_checkpoint` at most every 32,768 new
/// entries and five seconds, so a large crawl does not re-encode its whole
/// prefix after every batch.
pub fn walk_roots_with_checkpoint(
    roots: &[PathBuf],
    extra_exclusions: &[String],
    limits: CrawlLimits,
    reader: &dyn DirectoryReader,
    should_cancel: &dyn Fn() -> bool,
    on_checkpoint: &mut dyn FnMut(&[SearchFile]),
) -> CrawlOutcome {
    let started = Instant::now();
    let mut now = || started.elapsed();
    walk_roots_with_checkpoint_clock(
        roots,
        extra_exclusions,
        limits,
        reader,
        should_cancel,
        on_checkpoint,
        &mut now,
    )
}

/// Whether a crawl checkpoint is due for the entries and time since the last.
fn checkpoint_due(entries_since_checkpoint: usize, elapsed_since_checkpoint: Duration) -> bool {
    entries_since_checkpoint >= CHECKPOINT_ENTRY_INTERVAL
        && elapsed_since_checkpoint >= CHECKPOINT_TIME_INTERVAL
}

fn walk_roots_with_checkpoint_clock(
    roots: &[PathBuf],
    extra_exclusions: &[String],
    limits: CrawlLimits,
    reader: &dyn DirectoryReader,
    should_cancel: &dyn Fn() -> bool,
    on_checkpoint: &mut dyn FnMut(&[SearchFile]),
    now: &mut dyn FnMut() -> Duration,
) -> CrawlOutcome {
    let extras = normalize_exclusions(extra_exclusions);
    let mut outcome = CrawlOutcome::default();
    let mut stack: Vec<(PathBuf, usize)> = Vec::new();
    for (index, root) in roots.iter().enumerate().rev() {
        if !is_extra_excluded(root, &extras) {
            stack.push((root.clone(), index));
        }
    }
    let mut limit_reason: Option<String> = None;
    let mut last_checkpoint_entries = 0usize;
    let mut last_checkpoint_at = now();
    'walk: while let Some((dir, root_index)) = stack.pop() {
        if should_cancel() {
            outcome.cancelled = true;
            break;
        }
        let root = &roots[root_index];
        let listing = match reader.read_dir(&dir) {
            Ok(children) => {
                if dir == *root {
                    outcome.roots_read = outcome.roots_read.saturating_add(1);
                }
                children
            }
            Err(_) => {
                outcome.skipped_unreadable = outcome.skipped_unreadable.saturating_add(1);
                if let Some(dir_text) = dir.to_str()
                    && let Some(index) = outcome
                        .entries
                        .iter()
                        .position(|entry| entry.path == dir_text)
                {
                    let removed = outcome.entries.remove(index);
                    outcome.memory_bytes = outcome
                        .memory_bytes
                        .saturating_sub(entry_memory_bytes(removed.name.len(), removed.path.len()));
                    outcome.disk_bytes = outcome
                        .disk_bytes
                        .saturating_sub(entry_disk_bytes(removed.name.len(), removed.path.len()));
                }
                set_partial_reason(&mut outcome, String::from("Some folders could not be read"));
                continue;
            }
        };
        let mut subdirs: Vec<PathBuf> = Vec::new();
        for child in listing {
            if should_cancel() {
                outcome.cancelled = true;
                break 'walk;
            }
            if child.is_reparse {
                outcome.skipped_reparse = outcome.skipped_reparse.saturating_add(1);
                continue;
            }
            if !valid_component_name(&child.name) {
                outcome.skipped_invalid = outcome.skipped_invalid.saturating_add(1);
                continue;
            }
            let child_path = dir.join(&child.name);
            let Ok(relative) = child_path.strip_prefix(root) else {
                outcome.skipped_invalid = outcome.skipped_invalid.saturating_add(1);
                continue;
            };
            if child.is_dir
                && (is_excluded_relative(relative) || is_extra_excluded(&child_path, &extras))
            {
                continue;
            }
            if !child.is_dir && is_extra_excluded(&child_path, &extras) {
                continue;
            }
            let Some(path_text) = child_path.to_str() else {
                outcome.skipped_invalid = outcome.skipped_invalid.saturating_add(1);
                continue;
            };
            if !valid_path_text(path_text) {
                outcome.skipped_invalid = outcome.skipped_invalid.saturating_add(1);
                continue;
            }
            let memory_add = entry_memory_bytes(child.name.len(), path_text.len());
            let disk_add = entry_disk_bytes(child.name.len(), path_text.len());
            if outcome.entries.len() >= limits.max_entries as usize {
                limit_reason = Some(format!("Stopped at the {} item limit", limits.max_entries));
                break 'walk;
            }
            if outcome.memory_bytes.saturating_add(memory_add) > limits.max_memory_bytes {
                limit_reason = Some(String::from("Stopped at the memory limit"));
                break 'walk;
            }
            if outcome.disk_bytes.saturating_add(disk_add) > limits.max_disk_bytes {
                limit_reason = Some(String::from("Stopped at the index size limit"));
                break 'walk;
            }
            outcome.memory_bytes += memory_add;
            outcome.disk_bytes += disk_add;
            outcome.entries.push(SearchFile::new(
                child.name,
                path_text.to_owned(),
                child.is_dir,
            ));
            if child.is_dir {
                subdirs.push(child_path);
            }
            let entries_since = outcome
                .entries
                .len()
                .saturating_sub(last_checkpoint_entries);
            if entries_since >= CHECKPOINT_ENTRY_INTERVAL {
                let at = now();
                if checkpoint_due(entries_since, at.saturating_sub(last_checkpoint_at)) {
                    on_checkpoint(&outcome.entries);
                    last_checkpoint_entries = outcome.entries.len();
                    last_checkpoint_at = at;
                }
            }
        }
        subdirs.sort();
        while let Some(subdir) = subdirs.pop() {
            stack.push((subdir, root_index));
        }
    }
    if let Some(reason) = limit_reason {
        set_partial_reason(&mut outcome, reason);
    }
    outcome
        .entries
        .sort_by(|left, right| left.path.cmp(&right.path));
    outcome
}

fn valid_component_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains(['\\', '/'])
        && !name.chars().any(char::is_control)
        && name.chars().count() <= MAX_INDEX_NAME_CHARS
}

fn valid_path_text(path: &str) -> bool {
    !path.is_empty()
        && !path.chars().any(char::is_control)
        && path.chars().count() <= MAX_INDEX_PATH_CHARS
}

#[cfg(test)]
#[path = "walk_tests.rs"]
mod tests;
