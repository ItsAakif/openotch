//! The bundled typefaces, embedded as static byte slices.
//!
//! All faces ship under the SIL Open Font License; the licence texts live beside
//! them in `assets/fonts/geist-OFL.txt` and `assets/fonts/doto-OFL.txt`. They
//! are registered through `AppSpec::fonts` and selected by the family names
//! below, so the app never depends on a font installed on the host.

/// Geist Regular, the UI sans face.
pub static GEIST: &[u8] = include_bytes!("../../../assets/fonts/geist.ttf");

/// Geist Mono Regular, used for tabular numerals.
pub static GEIST_MONO: &[u8] = include_bytes!("../../../assets/fonts/geist-mono.ttf");

/// Doto Medium, the Nothing dot-matrix display face.
///
/// Doto is an OFL 1.1 display face; the static instance is pinned at ROND 0 and
/// weight 500 from the upstream variable font. It is selected by
/// [`DISPLAY_FAMILY`] and used only by the Nothing skin.
pub static DOTO: &[u8] = include_bytes!("../../../assets/fonts/doto.ttf");

/// Family name of the bundled UI sans face.
pub const SANS_FAMILY: &str = "Geist";

/// Family name of the bundled tabular mono face.
pub const MONO_FAMILY: &str = "Geist Mono";

/// Family name of the bundled dot-matrix display face.
pub const DISPLAY_FAMILY: &str = "Doto";

/// Every bundled face, in the order Rune registers them.
pub const FONTS: &[&[u8]] = &[GEIST, GEIST_MONO, DOTO];
