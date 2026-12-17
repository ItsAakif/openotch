//! Bounded, atomic usage store for opened search targets.
//!
//! `search-usage.json` lives in the app data directory, is written through the
//! existing atomic store helper and is capped at 256 entries and 64 KiB.
//! Corrupt, oversized or unreadable files start empty; they never fail a
//! worker or touch Windows Recent files.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::sanitize::{MAX_PATH_CHARS, MAX_URL_CHARS, clean_path, clean_text, is_http_url};
use super::types::{ActionTarget, AppId, CatalogLauncher};
use crate::store::{self, StoreError};

/// File name of the usage store inside the app data directory.
pub const USAGE_FILE_NAME: &str = "search-usage.json";
/// Most usage entries kept.
pub const MAX_USAGE_ENTRIES: usize = 256;
/// Byte cap for the on-disk usage file.
pub const MAX_USAGE_BYTES: usize = 64 * 1024;
/// Largest per-target open count kept.
pub const MAX_USAGE_COUNT: u32 = 100_000;
/// Version written to the usage file.
const USAGE_VERSION: u32 = 1;
/// Longest app/setting id or row key kept, in characters.
const MAX_ID_CHARS: usize = 512;
/// Longest settings page/row key kept, in characters.
const MAX_KEY_CHARS: usize = 64;
/// Longest stored web query kept, in characters.
const MAX_WEB_QUERY_CHARS: usize = 160;

/// One opened target with its bounded count and last-used timestamp.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageEntry {
    /// Opened target.
    pub target: ActionTarget,
    /// How many times it was opened.
    pub count: u32,
    /// Unix seconds of the most recent open.
    pub last_used_unix_secs: u64,
}

/// In-memory view of `search-usage.json`.
#[derive(Clone, Debug)]
pub struct UsageStore {
    dir: PathBuf,
    entries: Vec<UsageEntry>,
}

impl UsageStore {
    /// Load the store from `dir`, resetting to empty on any read/corrupt error.
    ///
    /// Reads the file and never creates the directory or writes back.
    #[must_use]
    pub fn load(dir: impl Into<PathBuf>) -> Self {
        let dir = dir.into();
        let mut store = Self {
            dir,
            entries: Vec::new(),
        };
        let path = store.dir.join(USAGE_FILE_NAME);
        match fs::metadata(&path) {
            Ok(metadata) => {
                if metadata.len() > MAX_USAGE_BYTES as u64 {
                    return store;
                }
            }
            Err(_) => return store,
        }
        let Ok(Some(persisted)) = store::load_from::<PersistedUsage>(&store.dir, USAGE_FILE_NAME)
        else {
            return store;
        };
        let mut entries = Vec::new();
        for raw in persisted.entries {
            let Some(target) = from_persisted_target(raw.target) else {
                continue;
            };
            entries.push(UsageEntry {
                target,
                count: raw.count.min(MAX_USAGE_COUNT),
                last_used_unix_secs: raw.last_used_unix_secs,
            });
        }
        sort_entries(&mut entries);
        let mut seen = BTreeSet::new();
        entries.retain(|entry| seen.insert(entry.target.target_key()));
        trim_to_bounds(&mut entries);
        store.entries = entries;
        store
    }

    /// The bounded entries, newest first.
    #[must_use]
    pub fn entries(&self) -> &[UsageEntry] {
        &self.entries
    }

    /// Number of entries kept.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether no usage entry is kept.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Record one open, update the in-memory entry and save atomically.
    ///
    /// Invalid targets are ignored without error.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] when the atomic save fails.
    pub fn record_opened(
        &mut self,
        target: ActionTarget,
        now_unix_secs: u64,
    ) -> Result<(), StoreError> {
        let Some(target) = sanitize_target(target) else {
            return Ok(());
        };
        let key = target.target_key();
        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|entry| entry.target.target_key() == key)
        {
            entry.count = entry.count.saturating_add(1).min(MAX_USAGE_COUNT);
            entry.last_used_unix_secs = now_unix_secs;
            entry.target = target;
        } else {
            self.entries.push(UsageEntry {
                target,
                count: 1,
                last_used_unix_secs: now_unix_secs,
            });
        }
        trim_to_bounds(&mut self.entries);
        self.save()
    }

    /// Clear every usage entry and save the empty store atomically.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] when the atomic save fails.
    pub fn clear(&mut self) -> Result<(), StoreError> {
        self.entries.clear();
        self.save()
    }

    /// Save the bounded entries to `search-usage.json`.
    ///
    /// # Errors
    ///
    /// Returns a [`StoreError`] when the atomic save fails.
    pub fn save(&self) -> Result<(), StoreError> {
        let persisted = to_persisted_usage(&self.entries);
        store::save_to(&self.dir, USAGE_FILE_NAME, &persisted)
    }
}

fn sanitize_target(target: ActionTarget) -> Option<ActionTarget> {
    from_persisted_target(to_persisted_target(&target))
}

fn sort_entries(entries: &mut [UsageEntry]) {
    entries.sort_by(|a, b| {
        b.last_used_unix_secs
            .cmp(&a.last_used_unix_secs)
            .then_with(|| a.target.target_key().cmp(&b.target.target_key()))
    });
}

fn trim_to_bounds(entries: &mut Vec<UsageEntry>) {
    sort_entries(entries);
    entries.truncate(MAX_USAGE_ENTRIES);
    while !entries.is_empty() && payload_len(entries) > MAX_USAGE_BYTES {
        entries.pop();
    }
}

fn payload_len(entries: &[UsageEntry]) -> usize {
    serde_json::to_vec_pretty(&to_persisted_usage(entries)).map_or(usize::MAX, |bytes| bytes.len())
}

fn to_persisted_usage(entries: &[UsageEntry]) -> PersistedUsage {
    PersistedUsage {
        version: USAGE_VERSION,
        entries: entries
            .iter()
            .map(|entry| PersistedEntry {
                target: to_persisted_target(&entry.target),
                count: entry.count,
                last_used_unix_secs: entry.last_used_unix_secs,
            })
            .collect(),
    }
}

fn to_persisted_target(target: &ActionTarget) -> PersistedTarget {
    match target {
        ActionTarget::App { id, name, launcher } => PersistedTarget::App {
            id: id.as_str().to_owned(),
            name: name.clone(),
            launcher: match launcher {
                CatalogLauncher::Aumid(value) => PersistedLauncher::Aumid {
                    value: value.clone(),
                },
                CatalogLauncher::Shortcut(path) => PersistedLauncher::Shortcut {
                    value: path.to_string_lossy().into_owned(),
                },
                CatalogLauncher::Exe(path) => PersistedLauncher::Exe {
                    value: path.to_string_lossy().into_owned(),
                },
            },
        },
        ActionTarget::File { path } => PersistedTarget::File { path: path.clone() },
        ActionTarget::Folder { path } => PersistedTarget::Folder { path: path.clone() },
        ActionTarget::Setting { page, row } => PersistedTarget::Setting {
            page: page.clone(),
            row: row.clone(),
        },
        ActionTarget::Bookmark { url } => PersistedTarget::Bookmark { url: url.clone() },
        ActionTarget::Web { query } => PersistedTarget::Web {
            query: query.clone(),
        },
    }
}

fn from_persisted_target(raw: PersistedTarget) -> Option<ActionTarget> {
    match raw {
        PersistedTarget::App { id, name, launcher } => {
            let id = clean_path(&id, MAX_ID_CHARS);
            let name = clean_text(&name, MAX_ID_CHARS);
            if id.is_empty() || name.is_empty() {
                return None;
            }
            let launcher = match launcher {
                PersistedLauncher::Aumid { value } => {
                    let value = clean_path(&value, MAX_ID_CHARS);
                    if value.is_empty() {
                        return None;
                    }
                    CatalogLauncher::Aumid(value)
                }
                PersistedLauncher::Shortcut { value } => {
                    CatalogLauncher::Shortcut(clean_launcher_path(&value)?)
                }
                PersistedLauncher::Exe { value } => {
                    CatalogLauncher::Exe(clean_launcher_path(&value)?)
                }
            };
            Some(ActionTarget::App {
                id: AppId::new(id),
                name,
                launcher,
            })
        }
        PersistedTarget::File { path } => {
            let path = clean_path(&path, MAX_PATH_CHARS);
            (!path.is_empty()).then_some(ActionTarget::File { path })
        }
        PersistedTarget::Folder { path } => {
            let path = clean_path(&path, MAX_PATH_CHARS);
            (!path.is_empty()).then_some(ActionTarget::Folder { path })
        }
        PersistedTarget::Setting { page, row } => {
            let page = clean_text(&page, MAX_KEY_CHARS);
            let row = clean_text(&row, MAX_KEY_CHARS);
            if page.is_empty() || row.is_empty() {
                None
            } else {
                Some(ActionTarget::Setting { page, row })
            }
        }
        PersistedTarget::Bookmark { url } => {
            let url = clean_path(&url, MAX_URL_CHARS);
            if is_http_url(&url) {
                Some(ActionTarget::Bookmark { url })
            } else {
                None
            }
        }
        PersistedTarget::Web { query } => {
            let query = clean_text(&query, MAX_WEB_QUERY_CHARS);
            if query.is_empty() {
                None
            } else {
                Some(ActionTarget::Web { query })
            }
        }
    }
}

fn clean_launcher_path(raw: &str) -> Option<PathBuf> {
    let cleaned = clean_path(raw, MAX_PATH_CHARS);
    if cleaned.is_empty() {
        None
    } else {
        Some(PathBuf::from(cleaned))
    }
}

#[derive(Serialize, Deserialize)]
struct PersistedUsage {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    entries: Vec<PersistedEntry>,
}

#[derive(Serialize, Deserialize)]
struct PersistedEntry {
    target: PersistedTarget,
    #[serde(default)]
    count: u32,
    #[serde(default)]
    last_used_unix_secs: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum PersistedTarget {
    App {
        id: String,
        name: String,
        launcher: PersistedLauncher,
    },
    File {
        path: String,
    },
    Folder {
        path: String,
    },
    Setting {
        page: String,
        row: String,
    },
    Bookmark {
        url: String,
    },
    Web {
        query: String,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "style", rename_all = "snake_case")]
enum PersistedLauncher {
    Aumid { value: String },
    Shortcut { value: String },
    Exe { value: String },
}

#[cfg(test)]
#[path = "usage_tests.rs"]
mod tests;
