//! Openotch's platform adapters.
//!
//! This crate owns OS-facing helpers behind plain functions. It imports no
//! shell, slice or UI type, so a feature can depend on it without pulling in
//! Rune. The clock reads the local wall clock and formats it for display; the
//! store persists typed values as JSON under the user's local app data.

#![forbid(unsafe_code)]

pub mod clock;
pub mod paths;
pub mod store;
