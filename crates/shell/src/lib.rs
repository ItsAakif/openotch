//! Openotch's shell.
//!
//! Stage 0 owns exactly one surface, the notch, and exposes its state, metrics
//! and Rune app specification to the composition root.

pub mod notch;

pub use notch::{NotchState, app_spec, metrics, view};
