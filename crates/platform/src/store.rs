//! A small atomic JSON store for settings and other app-owned state.
//!
//! Values are written to `<name>.tmp`, synced, then renamed over the target so a
//! crash leaves either the old file or the new one. The Windows fallback removes
//! the target before retrying when the rename cannot replace it; that window is
//! short but not fully atomic. No OS-specific code or unsafe is used.

use std::ffi::OsStr;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::paths;

/// What went wrong while loading or saving a store entry.
#[derive(Debug)]
pub enum StoreError {
    /// The entry name was not a simple file name.
    InvalidName,
    /// Reading, writing, syncing or renaming the file failed.
    Io(io::Error),
    /// The file was not valid JSON, or the value could not be encoded.
    Json(serde_json::Error),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidName => f.write_str("store entry name must be a simple file name"),
            Self::Io(error) => write!(f, "store file access failed: {error}"),
            Self::Json(error) => write!(f, "store JSON failed: {error}"),
        }
    }
}

impl std::error::Error for StoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidName => None,
            Self::Io(error) => Some(error),
            Self::Json(error) => Some(error),
        }
    }
}

impl From<io::Error> for StoreError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<serde_json::Error> for StoreError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

/// Load a stored value by file name.
///
/// Returns `Ok(None)` when the file does not exist, so a first run needs no
/// special case. The name must be a simple file name inside the data directory.
pub fn load<T: DeserializeOwned>(name: &str) -> Result<Option<T>, StoreError> {
    load_from(&paths::data_dir(), name)
}

/// Save a value by file name, replacing any previous file atomically.
///
/// The name must be a simple file name inside the data directory. The directory
/// is created on first save.
pub fn save<T: Serialize>(name: &str, value: &T) -> Result<(), StoreError> {
    save_to(&paths::data_dir(), name, value)
}

pub(crate) fn load_from<T: DeserializeOwned>(
    dir: &Path,
    name: &str,
) -> Result<Option<T>, StoreError> {
    let target = entry_path(dir, name)?;
    let bytes = match fs::read(&target) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(StoreError::Io(error)),
    };
    let value = serde_json::from_slice(&bytes)?;
    Ok(Some(value))
}

pub(crate) fn save_to<T: Serialize>(dir: &Path, name: &str, value: &T) -> Result<(), StoreError> {
    let target = entry_path(dir, name)?;
    fs::create_dir_all(dir)?;
    let temp = dir.join(format!("{name}.tmp"));

    let file = fs::File::create(&temp)?;
    serde_json::to_writer_pretty(&file, value)?;
    file.sync_all()?;
    // Windows cannot rename over a file that is still open; close before moving.
    drop(file);

    replace(&temp, &target)
}

fn replace(temp: &Path, target: &Path) -> Result<(), StoreError> {
    match fs::rename(temp, target) {
        Ok(()) => Ok(()),
        Err(error) => {
            if target.exists() {
                // Windows sharing violations surface here. The temp file is already
                // written and synced, so this fallback loses atomicity but not data.
                fs::remove_file(target)?;
                fs::rename(temp, target)?;
                Ok(())
            } else {
                Err(StoreError::Io(error))
            }
        }
    }
}

fn entry_path(dir: &Path, name: &str) -> Result<PathBuf, StoreError> {
    let path = Path::new(name);
    let simple = !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains("..")
        && path
            .file_name()
            .is_some_and(|file| file == OsStr::new(name));
    if simple {
        Ok(dir.join(name))
    } else {
        Err(StoreError::InvalidName)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    /// A fresh temp directory per test; no dependency on a real user profile.
    fn temp_dir(label: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("openotch-store-{}-{label}-{n}", std::process::id()));
        // Best effort: a previous run of the same pid may have left the folder.
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn clean(dir: &Path) {
        // Best effort cleanup; a failed remove only leaves temp files behind.
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn round_trip_writes_and_reads_the_same_value() {
        let dir = temp_dir("round-trip");
        save_to(&dir, "settings.json", &"hello".to_string()).expect("save should succeed");
        let loaded = load_from::<String>(&dir, "settings.json").expect("load should succeed");
        assert_eq!(loaded, Some("hello".to_string()));
        clean(&dir);
    }

    #[test]
    fn missing_file_returns_none() {
        let dir = temp_dir("missing");
        let loaded = load_from::<String>(&dir, "settings.json").expect("load should succeed");
        assert_eq!(loaded, None);
        clean(&dir);
    }

    #[test]
    fn invalid_json_is_an_error() {
        let dir = temp_dir("invalid-json");
        fs::create_dir_all(&dir).expect("create temp dir");
        fs::write(dir.join("settings.json"), b"{not json").expect("write invalid fixture");
        let error =
            load_from::<String>(&dir, "settings.json").expect_err("must reject invalid JSON");
        assert!(matches!(error, StoreError::Json(_)), "got {error:?}");
        clean(&dir);
    }

    #[test]
    fn invalid_names_are_rejected() {
        let dir = temp_dir("invalid-name");
        for name in [
            "",
            ".",
            "..",
            "../escape.json",
            "sub/file.json",
            "sub\\file.json",
        ] {
            assert!(
                matches!(entry_path(&dir, name), Err(StoreError::InvalidName)),
                "{name:?} must be rejected"
            );
        }
        clean(&dir);
    }

    #[test]
    fn overwrite_replaces_the_previous_value() {
        let dir = temp_dir("overwrite");
        save_to(&dir, "settings.json", &"first".to_string()).expect("first save");
        save_to(&dir, "settings.json", &"second".to_string()).expect("second save");
        let loaded = load_from::<String>(&dir, "settings.json").expect("load should succeed");
        assert_eq!(loaded, Some("second".to_string()));
        clean(&dir);
    }
}
