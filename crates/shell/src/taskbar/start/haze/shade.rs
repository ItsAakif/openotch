//! Icon shade derivation for Haze Start chips.
//!
//! Adapted from PixelPerch's MIT-licensed `src/render/image.rs`
//! (`accent_from_pixels`, `rgb_to_hsv`, `hsv_to_rgb`) and
//! `src/taskbar/launcher/scenery.rs` (`shade_of`).

use openotch_platform::taskbar::{AppId, IconImage};
use openotch_ui::rune::Color;

use super::palette::{ACCENT_MIN_S, ACCENT_MIN_V, MIN_SATURATION, SHOWS_ALPHA};
use crate::taskbar::BarState;

// ---------------------------------------------------------------------------
// Icon shade: PixelPerch's accent_from_pixels ported to RGBA (MIT)
// ---------------------------------------------------------------------------

/// The chip colour derived from an icon image, if it has colour.
pub(super) fn shade_of_icon(icon: &IconImage) -> Option<Color> {
    shade_of_rgba(icon.as_bytes(), icon.width, icon.height)
}

/// The chip colour for an app id: catalog artwork first, then uploaded pixels.
pub(super) fn pin_shade(state: &BarState, id: &AppId) -> Option<Color> {
    if let Some(entry) = state.catalog.entry_by_id(id)
        && let Some(icon) = entry.icon.as_ref()
        && let Some(shade) = shade_of_icon(icon)
    {
        return Some(shade);
    }
    state
        .app_icon(id)
        .and_then(|pixels| {
            pixels.with_rgba(|width, height, rgba| shade_of_rgba(rgba, width, height))
        })
        .flatten()
}

/// A bright, saturated accent from RGBA pixels; `None` for grey or dark art.
///
/// Adapted from PixelPerch `src/render/image.rs` (`accent_from_pixels`) and
/// `src/taskbar/launcher/scenery.rs` (`shade_of`): each pixel counts by its
/// saturation squared so colourful parts win over grey backgrounds.
pub(super) fn shade_of_rgba(rgba: &[u8], width: u32, height: u32) -> Option<Color> {
    if width == 0 || height == 0 || rgba.len() < 4 {
        return None;
    }
    let (mut sr, mut sg, mut sb, mut sw, mut sat_sum, mut n) =
        (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for px in rgba.as_chunks::<4>().0 {
        if px[3] < SHOWS_ALPHA {
            continue;
        }
        let (r, g, b) = (
            f32::from(px[0]) / 255.0,
            f32::from(px[1]) / 255.0,
            f32::from(px[2]) / 255.0,
        );
        let (_, s, v) = rgb_to_hsv(r, g, b);
        let weight = s * s * v;
        sr += r * weight;
        sg += g * weight;
        sb += b * weight;
        sw += weight;
        sat_sum += s;
        n += 1.0;
    }
    if n == 0.0 || sw == 0.0 || sat_sum / n < MIN_SATURATION {
        return None;
    }
    let (h, s, v) = rgb_to_hsv(sr / sw, sg / sw, sb / sw);
    let (r, g, b) = hsv_to_rgb(h, s.max(ACCENT_MIN_S), v.max(ACCENT_MIN_V));
    let to8 = |channel: f32| (channel.clamp(0.0, 1.0) * 255.0).round() as u8;
    Some(openotch_ui::srgb8(to8(r), to8(g), to8(b)))
}

/// Hue in degrees, saturation and value from RGB (PixelPerch `rgb_to_hsv`).
pub(super) fn rgb_to_hsv(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let h = if delta == 0.0 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / delta).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / delta + 2.0)
    } else {
        60.0 * ((r - g) / delta + 4.0)
    };
    (h, if max == 0.0 { 0.0 } else { delta / max }, max)
}

/// RGB from hue in degrees, saturation and value (PixelPerch `hsv_to_rgb`).
pub(super) fn hsv_to_rgb(h: f32, s: f32, v: f32) -> (f32, f32, f32) {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match h as u32 {
        0..=59 => (c, x, 0.0),
        60..=119 => (x, c, 0.0),
        120..=179 => (0.0, c, x),
        180..=239 => (0.0, x, c),
        240..=299 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (r + m, g + m, b + m)
}
