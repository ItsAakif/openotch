//! Uploaded artwork handles for the shell.
//!
//! The platform worker decodes album art off the UI thread and hands the shell
//! straight-alpha RGBA bytes. This module turns those bytes into a Rune
//! [`rune::Pixels`] handle once per track: the element drawing it can be rebuilt
//! every frame without re-uploading, and the image cache wakes the view when a
//! larger decode finishes. Headless snapshots and tests use [`ArtworkCache::detached`],
//! whose waker does nothing.

use std::sync::{Arc, Mutex, Weak};

use rune::{Color, El, SurfaceFit, Waker, el};

use crate::srgb8;

/// One cache shared by the notch state. The inner `Arc` keeps `NotchState`
/// cheap to clone while still owning one image cache and one last-artwork slot.
#[derive(Clone)]
pub struct ArtworkCache {
    inner: Arc<CacheInner>,
}

/// The cache's owned state: the Rune image cache and the last uploaded handle.
///
/// The last upload's source buffer is held only weakly. The cache keeps the
/// uploaded pixels, not a second copy of the raw RGBA bytes; the weak is enough
/// to recognise the same shared buffer again while its owner still holds it.
struct CacheInner {
    images: rune::ImageCache,
    last: Mutex<Option<(Weak<[u8]>, Artwork)>>,
}

impl ArtworkCache {
    /// Build a cache that wakes `waker` when a decode finishes.
    ///
    /// The waker is the one Rune supplies to `ConfiguredOverlay::setup`; a large
    /// image finishes on Rune's decoder workers and wakes the next frame.
    #[must_use]
    pub fn new(waker: Waker) -> Self {
        Self {
            inner: Arc::new(CacheInner {
                images: rune::ImageCache::new(waker),
                last: Mutex::new(None),
            }),
        }
    }

    /// A cache whose waker does nothing, for headless snapshots and tests.
    ///
    /// Small straight-alpha RGBA images decode inline, so no wake is needed. A larger image
    /// would still decode on Rune's workers but never ask the view to redraw.
    #[must_use]
    pub fn detached() -> Self {
        Self::new(Arc::new(|| {}))
    }

    /// Upload straight-alpha sRGB RGBA bytes and return the drawable handle.
    ///
    /// When `rgba` is the same shared buffer as the previous upload, this returns
    /// a clone of the previous handle and does no cache work. The slot holds a
    /// `Weak` to the previous buffer, so the cache never keeps the raw pixels
    /// alive: while the weak exists its allocation cannot be reused, which keeps
    /// the pointer check sound without retaining the bytes.
    pub fn upload(&self, width: u32, height: u32, rgba: Arc<[u8]>) -> Artwork {
        let mut last = self
            .inner
            .last
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let weak = Arc::downgrade(&rgba);
        if let Some((previous, artwork)) = last.as_ref()
            && Weak::ptr_eq(previous, &weak)
        {
            return artwork.clone();
        }
        let image = self.inner.images.rgba(width, height, rgba);
        let artwork = Artwork(image.pixels().clone());
        *last = Some((weak, artwork.clone()));
        artwork
    }
}

/// A drawable album-art handle. Cloning it shares the same uploaded pixels.
#[derive(Clone, Debug)]
pub struct Artwork(rune::Pixels);

impl Artwork {
    /// Bytes the uploaded pixels occupy as RGBA8.
    #[must_use]
    pub fn byte_len(&self) -> usize {
        let (width, height) = self.0.size();
        (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(4)
    }

    /// An element showing the pixels, covering its rect and cropping overflow.
    ///
    /// The caller adds the size, radius and clip. `SurfaceFit::Fill` is Rune's
    /// cover: aspect ratio is preserved and the spare side is cropped.
    #[must_use]
    pub fn el(&self) -> El {
        el().pixels_fit(&self.0, SurfaceFit::Fill)
    }
}

/// A tint from raw accent bytes at `alpha`: the palette wash over artwork.
///
/// Built on [`crate::srgb8`], so the accent bytes decode exactly like every other
/// design colour and no caller hand-converts the gamma curve.
#[must_use]
pub fn accent_tint(accent: [u8; 3], alpha: f32) -> Color {
    srgb8(accent[0], accent[1], accent[2]).alpha(alpha)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upload_roundtrips_a_small_rgba_image() {
        let cache = ArtworkCache::detached();
        let bytes: Arc<[u8]> = Arc::from([
            255u8, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255,
        ]);
        let artwork = cache.upload(2, 2, bytes.clone());
        let (width, height, readback) = artwork
            .0
            .to_rgba()
            .expect("a small RGBA upload is decoded inline");
        assert_eq!((width, height), (2, 2));
        assert_eq!(readback.as_slice(), &bytes[..]);
    }

    #[test]
    fn repeated_upload_reuses_the_handle_and_detached_needs_no_waker() {
        let cache = ArtworkCache::detached();
        let bytes: Arc<[u8]> = Arc::from([10u8, 20, 30, 255, 40, 50, 60, 255]);
        let first = cache.upload(2, 1, bytes.clone());
        let second = cache.upload(2, 1, bytes);
        assert_eq!(first.0.size(), (2, 1));
        assert_eq!(second.0.size(), (2, 1));
        assert!(
            first.0.signature() == second.0.signature(),
            "the same shared buffer must not upload twice"
        );
    }

    #[test]
    fn byte_len_counts_rgba_bytes() {
        let cache = ArtworkCache::detached();
        let bytes: Arc<[u8]> = Arc::from(vec![0u8; 3 * 5 * 4]);
        let artwork = cache.upload(3, 5, bytes);
        assert_eq!(artwork.byte_len(), 60);
    }

    #[test]
    fn accent_tint_keeps_the_accent_hue_at_the_requested_alpha() {
        let tint = accent_tint([0x5B, 0xD7, 0xE8], 0.25);
        let expected = crate::tokens::ACCENT_CYAN;
        assert!((tint.r - expected.r).abs() < 1e-4);
        assert!((tint.g - expected.g).abs() < 1e-4);
        assert!((tint.b - expected.b).abs() < 1e-4);
        assert!((tint.a - 0.25).abs() < 1e-6);
    }
}
