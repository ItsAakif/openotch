//! On-disk locations for Openotch data.
//!
//! Resolution is pure: it reads environment variables but performs no I/O.
//! `store` creates the directory lazily when it first writes.

use std::path::PathBuf;

/// The application's per-user data directory.
///
/// Uses `%LOCALAPPDATA%\Openotch`, falls back to `%APPDATA%\Openotch`, and then
/// to `Openotch` in the current directory when neither variable is set.
pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("APPDATA"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Openotch")
}
