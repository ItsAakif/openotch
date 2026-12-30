//! Deterministic fixture wallpaper for headless glass scenes.
//!
//! Glass themes cannot show their real host backdrop in a headless render, so
//! a scene fixture paints this fixed soft wallpaper inside the window behind
//! the overlay and passes a fixture blur sigma to `ui::glass::glass_surface`.
//! Theme scene functions add it as the back layer with
//! `.child(fixture_wallpaper())`; nothing here is text, interactive or derived
//! from the live accent, and there is no randomness or clock input.

use openotch_ui::rune::{Color, El, el};
use openotch_ui::tokens;

/// One muted wallpaper blob mixed from a base tone and a semantic hue.
fn blob(base: Color, hue: Color, amount: f32, alpha: f32) -> Color {
    tokens::mix(base, hue, amount).alpha(alpha)
}

/// A deterministic full-display fixture wallpaper with soft muted blue, rose
/// and amber blobs on a dark base.
///
/// Pin it behind the overlay in headless scenes; it is static, has no text
/// and never reads the live accent. Pass the scene's fixture blur sigma when
/// building glass surfaces so `backdrop_blur` frosts this wallpaper.
#[must_use]
pub fn fixture_wallpaper() -> El {
    let base = tokens::SURFACE_BASE;
    let top = tokens::mix(base, tokens::ACCENT_BLUE, 0.18);
    let bottom = tokens::mix(base, tokens::ACCENT_RED, 0.10);
    let clear = Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };
    let blue = blob(base, tokens::ACCENT_BLUE, 0.55, 0.62);
    let rose = blob(base, tokens::ACCENT_RED, 0.45, 0.46);
    let amber = blob(base, tokens::ACCENT_AMBER, 0.50, 0.44);
    el().key("fixture-wallpaper")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(base)
        .gradient(top, bottom)
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .radial_gradient([0.22, 0.28], 640.0, [(0.0, blue), (1.0, clear)]),
        )
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .radial_gradient([0.78, 0.34], 560.0, [(0.0, rose), (1.0, clear)]),
        )
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .radial_gradient([0.55, 0.86], 620.0, [(0.0, amber), (1.0, clear)]),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fixture_wallpaper_blobs_are_muted_and_deterministic() {
        let base = tokens::SURFACE_BASE;
        let blue = blob(base, tokens::ACCENT_BLUE, 0.55, 0.62);
        let blue_again = blob(base, tokens::ACCENT_BLUE, 0.55, 0.62);
        assert_eq!(blue, blue_again, "no randomness in the fixture wallpaper");
        assert!(blue.a < 1.0, "the blobs stay translucent");
        assert_ne!(blue, tokens::ACCENT_BLUE);
        for hue in [
            tokens::ACCENT_BLUE,
            tokens::ACCENT_RED,
            tokens::ACCENT_AMBER,
        ] {
            let muted = blob(base, hue, 0.5, 0.5);
            assert_ne!(muted, hue, "the blobs are muted, never the live accent");
            assert!(muted.a < 1.0);
        }
    }
}
