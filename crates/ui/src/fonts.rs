//! The bundled typefaces, embedded as static byte slices.
//!
//! Geist ships under the SIL Open Font License; the licence text lives beside
//! it in `assets/fonts/geist-OFL.txt`. The display face `dotmatrix.otf` was
//! supplied by the project owner as free for any use; see
//! `assets/fonts/dotmatrix-NOTICE.txt`. They are registered through
//! `AppSpec::fonts` and selected by the family names below, so the app never
//! depends on a font installed on the host.

/// Geist Regular, the UI sans face.
pub static GEIST: &[u8] = include_bytes!("../../../assets/fonts/geist.ttf");

/// Geist Mono Regular, used for tabular numerals.
pub static GEIST_MONO: &[u8] = include_bytes!("../../../assets/fonts/geist-mono.ttf");

/// The Nthing dot-matrix display face, supplied by the project owner.
///
/// The raw file is `assets/fonts/dotmatrix.otf`; its family is
/// [`DISPLAY_FAMILY`]. It replaces Doto and is used only by the Nthing skin.
pub static DOTMATRIX: &[u8] = include_bytes!("../../../assets/fonts/dotmatrix.otf");

/// Family name of the bundled UI sans face.
pub const SANS_FAMILY: &str = "Geist";

/// Family name of the bundled tabular mono face.
pub const MONO_FAMILY: &str = "Geist Mono";

/// Family name of the bundled dot-matrix display face.
pub const DISPLAY_FAMILY: &str = "Nothing Font (5x7)";

/// Every bundled face, in the order Rune registers them.
pub const FONTS: &[&[u8]] = &[GEIST, GEIST_MONO, DOTMATRIX];
