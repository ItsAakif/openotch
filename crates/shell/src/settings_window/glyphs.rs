//! Small original glyphs used only by the settings chrome.
//!
//! The rail reuses the shared Material Symbols catalogue; these two marks cover
//! the close button and the About category, which have no shared glyph. Both
//! paint with `currentColor` and stay local to the settings window.

use openotch_ui::rune::{El, Icon, el};
use openotch_ui::settings_tokens as st;

/// Close cross: two crossed bars, original Openotch drawing.
pub(super) const CLOSE: Icon = Icon {
    name: "openotch-settings-close",
    view: 24.0,
    body: r#"<path d="M6.4 4.9 12 10.5l5.6-5.6 1.5 1.5L13.5 12l5.6 5.6-1.5 1.5L12 13.5l-5.6 5.6-1.5-1.5L10.5 12 4.9 6.4z" fill="currentColor"/>"#,
};

/// Information mark: a ring, a dot and a stem, original Openotch drawing.
pub(super) const INFO: Icon = Icon {
    name: "openotch-settings-info",
    view: 24.0,
    body: r#"<path d="M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20Zm0 2a8 8 0 1 1 0 16 8 8 0 0 1 0-16Zm-1 6h2v6h-2v-6Zm0-4h2v2h-2V6Z" fill="currentColor"/>"#,
};

/// The Openotch brand mark drawn from El primitives only.
///
/// Mirrors the flat black/white cutout in `assets/brand/openotch-logo.svg`:
/// a black squircle tile inside a thin white rim, a white hanging notch with a
/// black camera dot, a white rounded-square O ring and a short white bar below.
/// Geometry and colours come only from `settings_tokens`.
pub(super) fn brand_mark(size: f32) -> El {
    let rim = size * st::BRAND_RIM_RATIO;
    let radius = size * st::BRAND_MARK_RADIUS_RATIO;
    let notch_width = size * st::BRAND_NOTCH_WIDTH_RATIO;
    let notch_height = size * st::BRAND_NOTCH_HEIGHT_RATIO;
    let notch_radius = size * st::BRAND_NOTCH_RADIUS_RATIO;
    let camera = size * st::BRAND_CAMERA_DIAMETER_RATIO;
    let ring = size * st::BRAND_RING_SIZE_RATIO;
    el().key("settings-brand-mark")
        .size(size, size)
        .radius(radius)
        .fill(st::BRAND_WHITE)
        .child(
            el().key("settings-brand-tile")
                .absolute(rim, rim)
                .size(size - 2.0 * rim, size - 2.0 * rim)
                .radius(radius - rim)
                .fill(st::BRAND_BLACK),
        )
        .child(
            el().key("settings-brand-notch")
                .absolute(size * st::BRAND_NOTCH_LEFT_RATIO, 0.0)
                .size(notch_width, notch_height)
                .corners([0.0, 0.0, notch_radius, notch_radius])
                .fill(st::BRAND_WHITE),
        )
        .child(
            el().key("settings-brand-camera")
                .absolute((size - camera) / 2.0, (notch_height - camera) / 2.0)
                .size(camera, camera)
                .radius(camera / 2.0)
                .fill(st::BRAND_BLACK),
        )
        .child(
            el().key("settings-brand-ring")
                .absolute(
                    size * st::BRAND_RING_LEFT_RATIO,
                    size * st::BRAND_RING_TOP_RATIO,
                )
                .size(ring, ring)
                .radius(size * st::BRAND_RING_RADIUS_RATIO)
                .border(size * st::BRAND_RING_STROKE_RATIO, st::BRAND_WHITE),
        )
        .child(
            el().key("settings-brand-bar")
                .absolute(
                    size * st::BRAND_BAR_LEFT_RATIO,
                    size * st::BRAND_BAR_TOP_RATIO,
                )
                .size(
                    size * st::BRAND_BAR_WIDTH_RATIO,
                    size * st::BRAND_BAR_HEIGHT_RATIO,
                )
                .radius(size * st::BRAND_BAR_RADIUS_RATIO)
                .fill(st::BRAND_WHITE),
        )
}
