//! The bundled Geist typefaces, embedded as static byte slices.
//!
//! Both faces ship under the SIL Open Font License; the licence text lives beside
//! them in `assets/fonts/geist-OFL.txt`. They are registered through
//! `AppSpec::fonts` and selected by the family names below, so the app never
//! depends on a font installed on the host.

/// Geist Regular, the UI sans face.
pub static GEIST: &[u8] = include_bytes!("../../../assets/fonts/geist.ttf");

/// Geist Mono Regular, used for tabular numerals.
pub static GEIST_MONO: &[u8] = include_bytes!("../../../assets/fonts/geist-mono.ttf");

/// Family name of the bundled UI sans face.
pub const SANS_FAMILY: &str = "Geist";

/// Family name of the bundled tabular mono face.
pub const MONO_FAMILY: &str = "Geist Mono";

/// Every bundled face, in the order Rune registers them.
pub const FONTS: &[&[u8]] = &[GEIST, GEIST_MONO];
