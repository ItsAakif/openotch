//! The HyperGlass stage-0 test pattern.
//!
//! The producer writes straight-alpha BGRA8. Rune's native-surface shader
//! premultiplies it (`video.wgsl`: `vec4(rgb * a, a)`) and blends with
//! `PREMULTIPLIED_ALPHA_BLENDING`; handing it premultiplied bytes would
//! multiply the colour twice.

/// Test-pattern width in texels.
pub const WIDTH: u32 = 320;
/// Test-pattern height in texels.
pub const HEIGHT: u32 = 160;

/// Bytes one `width` x `height` frame occupies.
#[must_use]
pub const fn frame_len(width: u32, height: u32) -> usize {
    width as usize * height as usize * 4
}

/// Fill `pixels` with a moving, straight-alpha BGRA8 test pattern.
///
/// The left third is opaque colour bands, a soft transparent disc in the
/// middle proves per-pixel alpha, and the right third fades to fully
/// transparent. `phase` advances the bands so two captures differ.
///
/// Does nothing when `pixels` is too small; the caller owns the allocation.
pub fn fill_pattern(pixels: &mut [u8], width: u32, height: u32, phase: f32) {
    if width == 0 || height == 0 || pixels.len() < frame_len(width, height) {
        return;
    }
    let w = width as f32;
    let h = height as f32;
    for y in 0..height {
        let v = y as f32 / (h - 1.0).max(1.0);
        for x in 0..width {
            let u = x as f32 / (w - 1.0).max(1.0);
            let i = (y as usize * width as usize + x as usize) * 4;

            // Three phase-shifted sine bands: an unmistakable animated colour field.
            let r = 0.5 + 0.5 * (phase + u * std::f32::consts::TAU + v * 1.2).sin();
            let g = 0.5 + 0.5 * (phase * 0.7 + v * 5.0 + 2.0).sin();
            let b = 0.5 + 0.5 * (phase * 1.3 + (u + v) * 4.0 + 4.0).sin();

            // A bright moving scanline, so a still frame is also obviously offset.
            let scan = ((u - phase * 0.12).rem_euclid(1.0) - 0.5).abs();
            let lift = if scan < 0.02 { 0.85 } else { 0.0 };

            // Straight alpha: opaque left, fully transparent right.
            let mut alpha = (1.0 - u).clamp(0.0, 1.0);
            // A transparent disc in the middle proves the surface is composited.
            let dx = u - 0.5;
            let dy = v - 0.5;
            let disc = (dx * dx + dy * dy).sqrt();
            if disc < 0.16 {
                alpha = 0.0;
            } else if disc < 0.24 {
                alpha *= (disc - 0.16) / 0.08;
            }
            let a = (alpha * 255.0).round() as u8;

            let channel = |value: f32| ((value + lift).clamp(0.0, 1.0) * 255.0).round() as u8;
            // BGRA order, straight alpha.
            pixels[i] = channel(b);
            pixels[i + 1] = channel(g);
            pixels[i + 2] = channel(r);
            pixels[i + 3] = a;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{HEIGHT, WIDTH, fill_pattern, frame_len};

    #[test]
    fn pattern_fills_exactly_and_covers_every_alpha_band() {
        let mut pixels = vec![0u8; frame_len(WIDTH, HEIGHT)];
        fill_pattern(&mut pixels, WIDTH, HEIGHT, 0.0);
        assert_eq!(pixels.len(), frame_len(WIDTH, HEIGHT));

        let (texels, _) = pixels.as_chunks::<4>();
        let alphas: Vec<u8> = texels.iter().map(|p| p[3]).collect();
        assert!(alphas.contains(&255), "the left edge stays opaque");
        assert!(
            alphas.contains(&0),
            "the disc and right edge are transparent"
        );
        assert!(
            alphas.iter().any(|a| *a > 0 && *a < 255),
            "a soft edge proves partial alpha"
        );
    }

    #[test]
    fn pattern_is_straight_alpha_and_animated() {
        let mut first = vec![0u8; frame_len(WIDTH, HEIGHT)];
        let mut second = vec![0u8; frame_len(WIDTH, HEIGHT)];
        fill_pattern(&mut first, WIDTH, HEIGHT, 0.0);
        fill_pattern(&mut second, WIDTH, HEIGHT, 1.7);
        assert_ne!(first, second, "phase must move the pattern");

        // Straight alpha keeps colour above the alpha step somewhere; a
        // premultiplied buffer never does.
        let (texels, _) = first.as_chunks::<4>();
        assert!(
            texels
                .iter()
                .any(|p| p[0] > p[3] || p[1] > p[3] || p[2] > p[3]),
            "test pattern must be straight-alpha BGRA"
        );
    }

    #[test]
    fn same_phase_is_deterministic_and_small_buffers_are_ignored() {
        let mut first = vec![0u8; frame_len(WIDTH, HEIGHT)];
        let mut second = vec![0u8; frame_len(WIDTH, HEIGHT)];
        fill_pattern(&mut first, WIDTH, HEIGHT, 0.75);
        fill_pattern(&mut second, WIDTH, HEIGHT, 0.75);
        assert_eq!(first, second);

        let mut tiny = vec![0u8; 3];
        fill_pattern(&mut tiny, WIDTH, HEIGHT, 0.0);
        assert_eq!(tiny, vec![0u8; 3], "a short buffer is left untouched");
    }
}
