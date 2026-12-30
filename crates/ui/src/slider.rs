//! Shared pill slider visual component.
//!
//! A pill slider is one rounded track with an accent fill growing from the
//! left and the caller's content row overlaid on top. The fill is itself the
//! handle: it has a capsule floor so small values still read as a rounded
//! pill, and its right end is the accent's rounded edge. The module paints
//! only; the shell keeps keys, focus, drag and value text.

use rune::{Color, El, el};

/// The height of the small media progress pill in points.
pub const MEDIA_PILL_HEIGHT: f32 = 12.0;

/// Visual description of one pill slider.
///
/// The caller passes its known track width and height; Rune children are
/// positioned in absolute points, so the fill needs the width before layout.
#[derive(Clone)]
pub struct SliderPill {
    width: f32,
    height: f32,
    radius: f32,
    fraction: f32,
    track: Color,
    fill: Color,
    content: El,
    key: Option<String>,
    fill_key: Option<String>,
    disabled: bool,
}

impl std::fmt::Debug for SliderPill {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SliderPill")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("radius", &self.radius)
            .field("fraction", &self.fraction)
            .field("track", &self.track)
            .field("fill", &self.fill)
            .field("key", &self.key)
            .field("fill_key", &self.fill_key)
            .field("disabled", &self.disabled)
            .finish_non_exhaustive()
    }
}

impl SliderPill {
    /// A new pill slider of `width` by `height` with a fully round radius.
    #[must_use]
    pub fn new(width: f32, height: f32, track: Color, fill: Color, fraction: f32) -> Self {
        let width = if width.is_finite() {
            width.max(0.0)
        } else {
            0.0
        };
        let height = if height.is_finite() {
            height.max(0.0)
        } else {
            0.0
        };
        Self {
            width,
            height,
            radius: height / 2.0,
            fraction,
            track,
            fill,
            content: el(),
            key: None,
            fill_key: None,
            disabled: false,
        }
    }

    /// Override the pill corner radius in points.
    #[must_use]
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = if radius.is_finite() {
            radius.max(0.0)
        } else {
            self.height / 2.0
        };
        self
    }

    /// Set the outer pill key.
    #[must_use]
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Set the key of the accent fill child.
    #[must_use]
    pub fn fill_key(mut self, key: impl Into<String>) -> Self {
        self.fill_key = Some(key.into());
        self
    }

    /// Set the content row overlaid on the pill.
    #[must_use]
    pub fn content(mut self, content: El) -> Self {
        self.content = content;
        self
    }

    /// Paint the track only, with no fill.
    #[must_use]
    pub fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    /// Whether the pill paints as a disabled track.
    #[must_use]
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// The pill's outer width in points.
    #[must_use]
    pub fn width(&self) -> f32 {
        self.width
    }

    /// The pill's height in points.
    #[must_use]
    pub fn height(&self) -> f32 {
        self.height
    }

    /// The clamped fraction the pill paints.
    #[must_use]
    pub fn fraction(&self) -> f32 {
        if self.fraction.is_finite() {
            self.fraction.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// The painted accent fill width in points; zero when disabled or empty.
    #[must_use]
    pub fn fill_width(&self) -> f32 {
        if self.disabled {
            0.0
        } else {
            capsule_fill_width(self.width, self.height, self.fraction)
        }
    }
}

/// The fill width of a pill slider: `max(height, fraction * width)`, clamped
/// to `0..=width`.
///
/// A non-finite or non-positive fraction paints no fill. The capsule floor
/// keeps a small fraction a round pill instead of a sliver.
#[must_use]
pub fn capsule_fill_width(width: f32, height: f32, fraction: f32) -> f32 {
    if !width.is_finite()
        || !height.is_finite()
        || width <= 0.0
        || height <= 0.0
        || !fraction.is_finite()
        || fraction <= 0.0
    {
        return 0.0;
    }
    let filled = fraction.min(1.0) * width;
    filled.max(height.min(width)).min(width)
}

/// Build the pill slider element.
///
/// The outer element is the rounded track clipped to `radius`; the accent
/// fill is an absolute child at the left edge, and the content is drawn on top
/// at the full pill size. Callers chain hit, focus, drag, role and handler
/// methods on the returned element.
#[must_use]
pub fn slider_pill(pill: SliderPill) -> El {
    let fill_width = pill.fill_width();
    let SliderPill {
        width,
        height,
        radius,
        track,
        fill,
        content,
        key,
        fill_key,
        ..
    } = pill;
    let mut outer = el()
        .w(width)
        .h(height)
        .radius(radius)
        .fill(track)
        .clip_rounded(radius);
    if let Some(key) = key {
        outer = outer.key(key);
    }
    if fill_width > 0.0 {
        let mut fill = el()
            .absolute(0.0, 0.0)
            .w(fill_width)
            .h(height)
            .radius(radius)
            .fill(fill);
        if let Some(key) = fill_key {
            fill = fill.key(key);
        }
        outer = outer.child(fill);
    }
    outer.child(content.absolute(0.0, 0.0).w(width).h(height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fill_width_clamps_and_keeps_the_capsule_floor() {
        assert_eq!(capsule_fill_width(300.0, 48.0, 0.0), 0.0);
        assert_eq!(capsule_fill_width(300.0, 48.0, -0.5), 0.0);
        assert_eq!(capsule_fill_width(300.0, 48.0, f32::NAN), 0.0);
        assert_eq!(capsule_fill_width(0.0, 48.0, 0.5), 0.0);
        assert_eq!(capsule_fill_width(300.0, 48.0, 0.01), 48.0, "capsule floor");
        assert_eq!(capsule_fill_width(300.0, 48.0, 0.5), 150.0);
        assert_eq!(capsule_fill_width(300.0, 48.0, 1.0), 300.0);
        assert_eq!(capsule_fill_width(300.0, 48.0, 1.5), 300.0, "clamped high");
        assert_eq!(
            capsule_fill_width(30.0, 48.0, 0.5),
            30.0,
            "never wider than the pill"
        );
    }

    #[test]
    fn the_pill_defaults_to_half_round_and_respects_override_and_disabled() {
        let pill = SliderPill::new(200.0, 44.0, Color::BLACK, Color::WHITE, 0.5);
        assert_eq!(pill.radius, 22.0);
        assert_eq!(pill.fill_width(), 100.0);
        assert!(!pill.is_disabled());

        let square = pill.clone().radius(14.0);
        assert_eq!(square.radius, 14.0);
        assert_eq!(square.fill_width(), 100.0);

        let disabled = pill.disabled();
        assert!(disabled.is_disabled());
        assert_eq!(disabled.fill_width(), 0.0);
        assert_eq!(disabled.fraction(), 0.5);

        let clamped = SliderPill::new(200.0, 44.0, Color::BLACK, Color::WHITE, f32::INFINITY);
        assert_eq!(clamped.fraction(), 0.0);
        assert_eq!(clamped.fill_width(), 0.0);
    }
}
