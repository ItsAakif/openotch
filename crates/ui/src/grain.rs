//! The static Haze grain layer.
//!
//! A tiny deterministic noise tile is built once, uploaded once and drawn with
//! `pixels_tile` in repeat mode. It never animates and never touches a shader,
//! so it adds material texture without adding per-frame work.

use std::sync::OnceLock;

use rune::{El, ImageFilter, Pixels, el};

use crate::tokens;

/// The side of the noise tile, in texels. A 16 x 16 tile repeats every 16 pt.
const TILE_SIDE: u32 = 16;

/// The one noise handle shared by every Haze scene and live window.
static GRAIN: OnceLock<Pixels> = OnceLock::new();

/// Build the deterministic noise tile once.
fn noise() -> &'static Pixels {
    GRAIN.get_or_init(|| {
        let texels = (TILE_SIDE * TILE_SIDE) as usize;
        let mut rgba = vec![0u8; texels * 4];
        // A fixed LCG keeps the pattern identical in every run and snapshot.
        let mut seed = 0x9E37_79B9u32;
        for index in 0..texels {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            if seed.is_multiple_of(19) {
                let alpha = 40 + ((seed >> 24) % 140) as u8;
                let offset = index * 4;
                rgba[offset] = 255;
                rgba[offset + 1] = 255;
                rgba[offset + 2] = 255;
                rgba[offset + 3] = alpha;
            }
        }
        let pixels = Pixels::new();
        pixels.set(TILE_SIDE, TILE_SIDE, rgba);
        pixels
    })
}

/// A full-size layer of static grain, tinted by [`tokens::HAZE_GRAIN`].
///
/// The caller pins it to the shape and paints content over it. Nearest sampling
/// keeps the tiny specks crisp at every DPI.
#[must_use]
pub fn grain_layer() -> El {
    el().pixels_tile(noise(), [tokens::HAZE_GRAIN_TILE, tokens::HAZE_GRAIN_TILE])
        .pixels_tint(tokens::HAZE_GRAIN)
        .image_filter(ImageFilter::Nearest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grain_is_a_fixed_small_tile() {
        let first = noise();
        let second = noise();
        assert_eq!(first.size(), (TILE_SIDE, TILE_SIDE));
        assert!(
            first.signature() == second.signature(),
            "the grain handle is built once and reused"
        );
        let (_, _, rgba) = first.to_rgba().expect("a tiny RGBA tile decodes inline");
        assert!(rgba.as_chunks::<4>().0.iter().any(|texel| texel[3] > 0));
    }
}
