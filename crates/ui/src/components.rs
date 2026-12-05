//! Reusable panel surfaces.
//!
//! The open panel is built from one raised card, coloured icon chips, bone
//! pills, dashed empty cards and small progress bars. Keeping those shapes here
//! means every tab shares the same radii, fills and motion, and no slice view
//! carries a raw colour or pixel value. All values come from [`crate::tokens`].

use rune::tok::{motion, type_};
use rune::{Color, El, Icon, el, icon, row, text};

use crate::tokens;

/// A raised panel card: 14 pt radius, a 1 px 8% outline and 12 pt inner padding.
///
/// The caller supplies the raised fill for the active [`crate::tokens`] surface
/// preset, so the same card shape works for Black, Graphite and Glass.
pub fn card(fill: Color) -> El {
    el().w_full()
        .grow(1.0)
        .radius(tokens::CARD_RADIUS)
        .fill(fill)
        .border(tokens::CARD_BORDER_WIDTH, tokens::CARD_BORDER)
        .padding(tokens::CARD_PADDING)
}

/// A raised tile inside the content card. No border: tiles are separated by
/// fill contrast and gaps, not by nested outlines.
pub fn tile(fill: Color) -> El {
    el().radius(tokens::TILE_RADIUS)
        .fill(fill)
        .padding(tokens::TILE_PADDING)
}

/// A 28 x 28 coloured icon chip with an 8 pt radius and a tinted fill.
pub fn icon_chip(glyph: &'static Icon, tint: Color) -> El {
    el().size(tokens::ICON_CHIP_SIZE, tokens::ICON_CHIP_SIZE)
        .radius(tokens::ICON_CHIP_RADIUS)
        .fill(tint.alpha(tokens::CHIP_TINT_ALPHA))
        .center()
        .child(icon(glyph, tokens::ICON_CHIP_GLYPH).color(tint))
}

/// A 24 x 24 icon chip for compact clipboard rows.
pub fn small_icon_chip(glyph: &'static Icon, tint: Color) -> El {
    el().size(tokens::SMALL_CHIP_SIZE, tokens::SMALL_CHIP_SIZE)
        .radius(tokens::SMALL_CHIP_RADIUS)
        .fill(tint.alpha(tokens::CHIP_TINT_ALPHA))
        .center()
        .child(icon(glyph, tokens::SMALL_CHIP_GLYPH).color(tint))
}

/// A small chip label such as `Text`: a glyph and a short caption on a chip.
pub fn chip_label(glyph: &'static Icon, label: &'static str, tint: Color) -> El {
    row()
        .min_h(tokens::CHIP_LABEL_HEIGHT)
        .px(tokens::CONTROL_PADDING)
        .gap(tokens::CHIP_LABEL_GAP)
        .radius(tokens::CHIP_LABEL_RADIUS)
        .fill(tokens::SURFACE_HOVER)
        .items_center()
        .child(icon(glyph, tokens::CHIP_LABEL_GLYPH).color(tint))
        .child(
            text(label)
                .font(tokens::CAPTION_TEXT)
                .color(tokens::TEXT_PRIMARY),
        )
}

/// A bone-filled primary pill or a hairline secondary pill.
///
/// The caller adds the key, accessible role, label and press handler. The
/// visible text is the pill's content.
pub fn pill_button(label: &'static str, primary: bool) -> El {
    let (fill, border, text_color) = if primary {
        (tokens::PILL_BONE, tokens::PILL_BONE, tokens::PILL_INK)
    } else {
        (
            tokens::TRANSPARENT,
            tokens::CARD_BORDER,
            tokens::TEXT_PRIMARY,
        )
    };
    row()
        .min_h(tokens::BUTTON_PILL_HEIGHT)
        .px(tokens::BUTTON_PILL_PADDING)
        .radius(tokens::BUTTON_PILL_RADIUS)
        .fill(fill)
        .border(tokens::CARD_BORDER_WIDTH, border)
        .center()
        .hover(pill_hover(primary))
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .child(text(label).font(tokens::PILL_TEXT).color(text_color))
}

/// An icon-and-text pill, for controls whose glyph is not self-evident.
pub fn pill_icon_text(glyph: &'static Icon, label: &'static str, primary: bool) -> El {
    let (fill, border, text_color) = if primary {
        (tokens::PILL_BONE, tokens::PILL_BONE, tokens::PILL_INK)
    } else {
        (
            tokens::TRANSPARENT,
            tokens::CARD_BORDER,
            tokens::TEXT_PRIMARY,
        )
    };
    row()
        .min_h(tokens::BUTTON_PILL_HEIGHT)
        .px(tokens::BUTTON_PILL_PADDING)
        .gap(tokens::CHIP_LABEL_GAP)
        .radius(tokens::BUTTON_PILL_RADIUS)
        .fill(fill)
        .border(tokens::CARD_BORDER_WIDTH, border)
        .center()
        .hover(pill_hover(primary))
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .child(icon(glyph, tokens::ICON_SIZE).color(text_color))
        .child(text(label).font(tokens::PILL_TEXT).color(text_color))
}

/// A subtle square icon button on a card: transparent until hovered.
pub fn icon_button(glyph: &'static Icon) -> El {
    el().size(tokens::CONTROL_HEIGHT, tokens::CONTROL_HEIGHT)
        .radius(tokens::CONTROL_RADIUS)
        .fill(tokens::TRANSPARENT)
        .hover(tokens::RAIL_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
        .child(icon(glyph, tokens::ICON_SIZE).color(tokens::TEXT_PRIMARY))
}

/// A 4 pt progress track with an accent fill whose width animates on change.
///
/// `fraction` is clamped to `0.0..=1.0` and `width` is the laid-out track width
/// in points, so the fill needs no percentage sizing. `accent` is the caller's
/// state accent: the Windows accent live, [`tokens::ACCENT_CYAN`] headless.
pub fn progress_bar(fraction: f32, width: f32, accent: Color) -> El {
    let fraction = clamp_fraction(fraction);
    row()
        .w(width)
        .h(tokens::PROGRESS_HEIGHT)
        .radius(tokens::PROGRESS_RADIUS)
        .fill(tokens::TRACK)
        .child(
            el().w(width * fraction)
                .h_full()
                .radius(tokens::PROGRESS_RADIUS)
                .fill(accent)
                .frame_motion(motion::SNAPPY),
        )
}

/// A 1 px hairline separator inset inside a card.
pub fn separator() -> El {
    el().w_full().h(tokens::SEPARATOR_HEIGHT).fill(tokens::RIM)
}

/// The dashed empty/add card: a 14 pt radius, a faint fill and a dashed outline.
pub fn dashed_card() -> El {
    el().radius(tokens::CARD_RADIUS)
        .fill(tokens::DASH_FILL)
        .border(tokens::CARD_BORDER_WIDTH, tokens::DASH_BORDER)
        .border_dash(tokens::DASH_ON, tokens::DASH_OFF)
        .padding(tokens::CARD_PADDING)
}

/// A designed empty state: a tinted icon chip, a short title and one hint line.
pub fn empty_card(
    glyph: &'static Icon,
    tint: Color,
    title: &'static str,
    hint: &'static str,
) -> El {
    dashed_card().w_full().grow(1.0).center().child(
        row()
            .gap(tokens::CARD_GAP)
            .items_center()
            .justify_center()
            .child(icon_chip(glyph, tint))
            .child(
                row()
                    .gap(tokens::CHIP_LABEL_GAP)
                    .items_center()
                    .child(
                        text(title)
                            .font(tokens::CARD_TITLE_TEXT)
                            .color(tokens::TEXT_PRIMARY),
                    )
                    .child(text(hint).font(type_::BODY).color(tokens::TEXT_SECONDARY)),
            ),
    )
}

/// The fill overlay a pill shows on hover: a dark wash on bone, a light wash on
/// transparent.
fn pill_hover(primary: bool) -> Color {
    if primary {
        tokens::PILL_INK.alpha(tokens::RAIL_HOVER.a)
    } else {
        tokens::RAIL_HOVER
    }
}

/// Clamp a progress fraction to `0.0..=1.0`; a zero duration reads as zero.
#[must_use]
pub fn progress_fraction(position_secs: u64, duration_secs: u64) -> f32 {
    if duration_secs == 0 {
        0.0
    } else {
        clamp_fraction(position_secs as f32 / duration_secs as f32)
    }
}

/// Clamp `fraction` to the closed unit interval, treating NaN as zero.
fn clamp_fraction(fraction: f32) -> f32 {
    if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_fraction_clamps_and_handles_zero_duration() {
        assert_eq!(progress_fraction(0, 0), 0.0);
        assert_eq!(progress_fraction(63, 225), 63.0 / 225.0);
        assert_eq!(progress_fraction(300, 225), 1.0);
        assert_eq!(progress_fraction(f32::MAX as u64, 1), 1.0);
        assert_eq!(clamp_fraction(f32::NAN), 0.0);
    }
}
