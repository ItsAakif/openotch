//! Openotch's UI facade.
//!
//! This is the only crate that names `rune`; every crate above it depends on the
//! re-export here. Tokens, bundled fonts and the icon catalog live beside the
//! facade so no slice or app carries raw colours, radii, spacing or SVG bodies.

pub use rune;
pub mod components;
pub mod fonts;
pub mod icons;
pub mod tokens;
