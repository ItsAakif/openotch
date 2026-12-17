//! Bounded Chrome and Edge bookmark JSON reader.
//!
//! Reads at most eight profiles per browser and files up to 8 MiB each from
//! injected roots; production roots are derived from `LOCALAPPDATA` and never
//! touched by tests. Only http/https URLs are kept; malformed files and entries
//! are skipped with one bounded notice. No network access.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::sanitize::{
    MAX_NOTICE_CHARS, MAX_SUBTITLE_CHARS, MAX_TITLE_CHARS, MAX_URL_CHARS, clean_path, clean_text,
    is_http_url,
};
use super::types::SearchBookmark;

/// Most profile folders read per browser (`Default` plus `Profile *`).
pub const MAX_PROFILES_PER_BROWSER: usize = 8;
/// Largest `Bookmarks` file read, in bytes.
pub const MAX_BOOKMARK_FILE_BYTES: u64 = 8 * 1024 * 1024;
/// Most bookmarks kept across both browsers.
pub const MAX_BOOKMARKS: usize = 2048;
/// Deepest bookmark folder nesting walked.
pub const MAX_BOOKMARK_FOLDER_DEPTH: usize = 16;
/// Longest bookmark notice kept, in characters.
pub const MAX_BOOKMARK_NOTICE_CHARS: usize = MAX_NOTICE_CHARS;

/// Injectable browser profile roots.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BookmarkRoots {
    /// Chrome `User Data` directory, when present.
    pub chrome: Option<PathBuf>,
    /// Edge `User Data` directory, when present.
    pub edge: Option<PathBuf>,
}

impl BookmarkRoots {
    /// Resolve the default Chrome and Edge profile roots from `LOCALAPPDATA`.
    ///
    /// Performs no file I/O; missing environment gives empty roots.
    #[must_use]
    pub fn default_roots() -> Self {
        let Some(local) = std::env::var_os("LOCALAPPDATA") else {
            return Self::default();
        };
        let base = PathBuf::from(local);
        Self {
            chrome: Some(base.join("Google").join("Chrome").join("User Data")),
            edge: Some(base.join("Microsoft").join("Edge").join("User Data")),
        }
    }
}

/// Result of one bookmark read pass.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BookmarkReadResult {
    /// Sanitized http/https bookmarks in deterministic browser/profile order.
    pub bookmarks: Vec<SearchBookmark>,
    /// One bounded notice when files or entries were skipped or capped.
    pub notice: Option<String>,
}

/// The worker-side seam used by the search service.
pub trait BookmarkSource: Send {
    /// Read the current bookmarks.
    fn read_bookmarks(&mut self) -> BookmarkReadResult;
}

/// Production reader over injected filesystem roots.
#[derive(Clone, Debug)]
pub struct FileBookmarkSource {
    roots: BookmarkRoots,
}

impl FileBookmarkSource {
    /// Build a reader for `roots`.
    #[must_use]
    pub fn new(roots: BookmarkRoots) -> Self {
        Self { roots }
    }
}

impl BookmarkSource for FileBookmarkSource {
    fn read_bookmarks(&mut self) -> BookmarkReadResult {
        read_bookmarks(&self.roots)
    }
}

/// Read bookmarks from the injected Chrome and Edge profile roots.
#[must_use]
pub fn read_bookmarks(roots: &BookmarkRoots) -> BookmarkReadResult {
    let mut state = ReadState::default();
    for root in [roots.chrome.as_deref(), roots.edge.as_deref()]
        .into_iter()
        .flatten()
    {
        if state.bookmarks.len() >= MAX_BOOKMARKS {
            state.capped = true;
            break;
        }
        read_browser_root(root, &mut state);
    }
    BookmarkReadResult {
        notice: state.notice(),
        bookmarks: state.bookmarks,
    }
}

#[derive(Default)]
struct ReadState {
    bookmarks: Vec<SearchBookmark>,
    seen_urls: BTreeSet<String>,
    skipped_files: usize,
    skipped_entries: usize,
    capped: bool,
}

impl ReadState {
    fn notice(&self) -> Option<String> {
        let mut parts = Vec::new();
        if self.skipped_files > 0 {
            parts.push(format!(
                "skipped {} unreadable bookmark file(s)",
                self.skipped_files
            ));
        }
        if self.skipped_entries > 0 {
            parts.push(format!(
                "skipped {} invalid bookmark(s)",
                self.skipped_entries
            ));
        }
        if self.capped {
            parts.push(format!("bookmark list capped at {MAX_BOOKMARKS} entries"));
        }
        if parts.is_empty() {
            return None;
        }
        let raw = format!("Bookmarks: {}", parts.join("; "));
        Some(clean_text(&raw, MAX_BOOKMARK_NOTICE_CHARS))
    }
}

fn read_browser_root(root: &Path, state: &mut ReadState) {
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) => {
            if error.kind() != io::ErrorKind::NotFound {
                state.skipped_files += 1;
            }
            return;
        }
    };
    let mut profiles: Vec<((u8, u64), String, PathBuf)> = Vec::new();
    for entry in entries {
        let Ok(entry) = entry else {
            state.skipped_files += 1;
            continue;
        };
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(sort_key) = profile_sort_key(&name) else {
            continue;
        };
        profiles.push((sort_key, name, entry.path()));
    }
    profiles.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    profiles.truncate(MAX_PROFILES_PER_BROWSER);
    for (_, _, dir) in profiles {
        if state.bookmarks.len() >= MAX_BOOKMARKS {
            state.capped = true;
            break;
        }
        read_profile_bookmarks(&dir, state);
    }
}

fn profile_sort_key(name: &str) -> Option<(u8, u64)> {
    if name == "Default" {
        return Some((0, 0));
    }
    if let Some(rest) = name.strip_prefix("Profile ") {
        let number = rest.trim().parse::<u64>().unwrap_or(0);
        return Some((1, number));
    }
    None
}

fn read_profile_bookmarks(profile_dir: &Path, state: &mut ReadState) {
    let file = profile_dir.join("Bookmarks");
    let metadata = match fs::metadata(&file) {
        Ok(metadata) => metadata,
        Err(error) => {
            if error.kind() != io::ErrorKind::NotFound {
                state.skipped_files += 1;
            }
            return;
        }
    };
    if !metadata.is_file() {
        return;
    }
    if metadata.len() > MAX_BOOKMARK_FILE_BYTES {
        state.skipped_files += 1;
        return;
    }
    let bytes = match fs::read(&file) {
        Ok(bytes) => bytes,
        Err(_) => {
            state.skipped_files += 1;
            return;
        }
    };
    if bytes.len() as u64 > MAX_BOOKMARK_FILE_BYTES {
        state.skipped_files += 1;
        return;
    }
    let parsed: BookmarksFile = match serde_json::from_slice(&bytes) {
        Ok(parsed) => parsed,
        Err(_) => {
            state.skipped_files += 1;
            return;
        }
    };
    collect_bookmarks(parsed, state);
}

fn collect_bookmarks(file: BookmarksFile, state: &mut ReadState) {
    for (key, root) in file.roots {
        if state.bookmarks.len() >= MAX_BOOKMARKS {
            state.capped = true;
            break;
        }
        let root_folder = root_label(&key, &root.name);
        if root.kind == "url" {
            add_url_bookmark(&root.name, &root.url, &root_folder, state);
            continue;
        }
        let mut stack: Vec<(&BookmarkNode, String, usize)> = Vec::new();
        for child in root.children.iter().rev() {
            stack.push((child, root_folder.clone(), 1));
        }
        while let Some((node, folder, depth)) = stack.pop() {
            if state.bookmarks.len() >= MAX_BOOKMARKS {
                state.capped = true;
                break;
            }
            match node.kind.as_str() {
                "folder" => {
                    if depth > MAX_BOOKMARK_FOLDER_DEPTH {
                        state.skipped_entries += 1;
                        continue;
                    }
                    let child_folder = join_folder(&folder, &node.name);
                    for child in node.children.iter().rev() {
                        stack.push((child, child_folder.clone(), depth + 1));
                    }
                }
                "url" => add_url_bookmark(&node.name, &node.url, &folder, state),
                // Chrome may add non-url node kinds; ignore them silently.
                _ => {}
            }
        }
    }
}

fn add_url_bookmark(name: &str, raw_url: &str, folder: &str, state: &mut ReadState) {
    let trimmed = raw_url.trim();
    if trimmed
        .chars()
        .any(|ch| ch.is_control() || ch.is_whitespace())
    {
        state.skipped_entries += 1;
        return;
    }
    let url = clean_path(trimmed, MAX_URL_CHARS);
    if !is_http_url(&url) {
        state.skipped_entries += 1;
        return;
    }
    if state.seen_urls.contains(&url) {
        return;
    }
    let title = clean_text(name, MAX_TITLE_CHARS);
    let title = if title.is_empty() {
        url_host(&url)
    } else {
        title
    };
    let title = if title.is_empty() {
        String::from("Bookmark")
    } else {
        title
    };
    let folder = clean_text(folder, MAX_SUBTITLE_CHARS);
    state.seen_urls.insert(url.clone());
    state.bookmarks.push(SearchBookmark { title, url, folder });
}

fn root_label(key: &str, node_name: &str) -> String {
    let label = match key {
        "bookmark_bar" => "Bookmarks bar",
        "other" => "Other bookmarks",
        "synced" => "Mobile bookmarks",
        _ if !node_name.trim().is_empty() => node_name,
        _ => key,
    };
    clean_text(label, MAX_SUBTITLE_CHARS)
}

fn join_folder(parent: &str, child: &str) -> String {
    let child = clean_text(child, MAX_SUBTITLE_CHARS);
    if child.is_empty() {
        return parent.to_owned();
    }
    if parent.is_empty() {
        return child;
    }
    clean_text(&format!("{parent} / {child}"), MAX_SUBTITLE_CHARS)
}

fn url_host(url: &str) -> String {
    let rest = url
        .split_once("://")
        .map_or(url, |(_, rest)| rest)
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("");
    clean_text(rest, MAX_TITLE_CHARS)
}

#[derive(Deserialize, Default)]
struct BookmarksFile {
    #[serde(default)]
    roots: BTreeMap<String, BookmarkNode>,
}

#[derive(Deserialize, Default)]
struct BookmarkNode {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    children: Vec<BookmarkNode>,
}

#[cfg(test)]
#[path = "bookmarks_tests.rs"]
mod tests;
