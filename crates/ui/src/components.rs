//! Reusable panel surfaces.
//!
//! The open panel is built from the body gradient, coloured icon chips, bone
//! pills, dashed empty cards and small progress bars. Keeping those shapes here
//! means every tab shares the same radii, fills and motion, and no slice view
//! carries a raw colour or pixel value. All values come from [`crate::tokens`].

use std::rc::Rc;

use rune::tok::{motion, type_};
use rune::{Color, El, Icon, Tx, col, el, icon, row, text};

use crate::tokens;

/// Type-erased callback for one segment press in a [`segmented`] control.
type SelectFn<S> = Rc<dyn Fn(&mut S, usize)>;

/// A raised tile inside the content card. No border: tiles are separated by
/// fill contrast and gaps, not by nested outlines.
pub fn tile(fill: Color) -> El {
    el().radius(tokens::TILE_RADIUS)
        .fill(fill)
        .padding(tokens::TILE_PADDING)
}

/// A tile washed with a semantic accent across its whole surface.
///
/// The 12% tint sits under the 28 pt icon plate, so the tile reads as one
/// coloured object instead of a grey card with a small chip.
pub fn tinted_tile(tint: Color) -> El {
    tile(tint.alpha(tokens::TILE_TINT_ALPHA))
}

/// The square brand tile in the settings header: raised fill, hairline rim and a
/// glyph in primary text.
pub fn brand_tile(glyph: &'static Icon) -> El {
    el().size(tokens::SETTINGS_BRAND_SIZE, tokens::SETTINGS_BRAND_SIZE)
        .radius(tokens::SETTINGS_BRAND_RADIUS)
        .fill(tokens::SURFACE_RAISED)
        .border(tokens::CARD_BORDER_WIDTH, tokens::CARD_BORDER)
        .center()
        .child(icon(glyph, tokens::SETTINGS_BRAND_GLYPH).color(tokens::TEXT_PRIMARY))
}

/// An uppercase settings section label in secondary text.
pub fn section_label(label: &str) -> El {
    text(label.to_uppercase())
        .font(tokens::SETTINGS_SECTION_TEXT)
        .color(tokens::TEXT_SECONDARY)
}

/// One settings row: a bold title and secondary description on the left, and the
/// caller's control right-aligned at a fixed 40 pt minimum height.
pub fn settings_row(title: &str, description: &str, control: El) -> El {
    row()
        .w_full()
        .min_h(tokens::SETTINGS_ROW_HEIGHT)
        .gap(tokens::SETTINGS_ROW_CONTROL_GAP)
        .items_center()
        .justify_between()
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(tokens::SETTINGS_ROW_TEXT_GAP)
                .child(
                    text(title)
                        .font(tokens::SETTINGS_ROW_TITLE_TEXT)
                        .color(tokens::TEXT_PRIMARY),
                )
                .child(
                    text(description)
                        .font(tokens::SETTINGS_ROW_DESCRIPTION_TEXT)
                        .color(tokens::TEXT_SECONDARY)
                        .wrap(),
                ),
        )
        .child(control)
}

/// A 1 px hairline used between settings rows.
pub fn hairline() -> El {
    el().w_full()
        .h(tokens::SEPARATOR_HEIGHT)
        .fill(tokens::HAIRLINE)
}

/// One choice in a [`segmented`] control.
#[derive(Clone, Copy, Debug)]
pub struct Segment {
    /// Stable element key used by tests and accessibility.
    pub key: &'static str,
    /// The visible label.
    pub label: &'static str,
    /// Whether this segment is the current choice.
    pub selected: bool,
    /// Whether the segment can be pressed.
    pub enabled: bool,
}

/// A row of segmented pills with the selected segment filled bone.
///
/// The caller's callback receives the pressed segment index. A disabled segment
/// keeps its key and label, is not focusable and takes no press.
pub fn segmented<S: 'static>(items: &[Segment], on_select: impl Fn(&mut S, usize) + 'static) -> El {
    let on_select: SelectFn<S> = Rc::new(on_select);
    let mut track = row()
        .gap(tokens::SEGMENTED_GAP)
        .padding(tokens::SEGMENTED_PADDING)
        .radius(tokens::SEGMENTED_RADIUS)
        .fill(tokens::SEGMENTED_TRACK_FILL)
        .border(tokens::CARD_BORDER_WIDTH, tokens::CARD_BORDER);
    for (index, item) in items.iter().enumerate() {
        let select = Rc::clone(&on_select);
        track = track.child(segment(item, move |s: &mut S| select(s, index)));
    }
    track
}

/// Build one segment button inside a [`segmented`] control.
fn segment<S: 'static>(item: &Segment, on_press: impl Fn(&mut S) + 'static) -> El {
    let fill = if item.selected {
        tokens::PILL_BONE
    } else {
        tokens::TRANSPARENT
    };
    let color = if !item.enabled {
        tokens::TEXT_FAINT
    } else if item.selected {
        tokens::PILL_INK
    } else {
        tokens::TEXT_SECONDARY
    };
    let mut button = el()
        .key(item.key)
        .px(tokens::SEGMENTED_ITEM_PADDING)
        .min_h(tokens::SEGMENTED_ITEM_HEIGHT)
        .radius(tokens::SEGMENTED_ITEM_RADIUS)
        .fill(fill)
        .center()
        .motion(motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .role("button")
        .label_static(item.label)
        .checked(item.selected)
        .focusable(item.enabled);
    if item.enabled {
        button = button.on_press(on_press);
        if !item.selected {
            button = button.hover(tokens::RAIL_HOVER);
        }
    } else {
        button = button.disabled(true);
    }
    button.child(
        text(item.label)
            .font(tokens::SETTINGS_ROW_TITLE_TEXT)
            .color(color),
    )
}

/// An iOS-style 44 x 26 switch with an animated 22 pt knob.
///
/// The whole track is one keyboard-focusable `switch` target; the caller's
/// callback receives the press and the transaction so it can arm a wake.
pub fn switch<S: 'static>(
    key: &'static str,
    label: &'static str,
    checked: bool,
    on_toggle: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    // On is a neutral bone track with an ink knob; off is a grey track with a
    // bone knob. The track never uses the state accent.
    let (track_fill, knob_fill) = if checked {
        (tokens::PILL_BONE, tokens::PILL_INK)
    } else {
        (tokens::SURFACE_HOVER, tokens::PILL_BONE)
    };
    let knob_x = if checked { tokens::SWITCH_TRAVEL } else { 0.0 };
    el().key(key)
        .size(tokens::SWITCH_WIDTH, tokens::SWITCH_HEIGHT)
        .radius(tokens::SWITCH_RADIUS)
        .fill(track_fill)
        .motion(motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .role("switch")
        .label_static(label)
        .checked(checked)
        .focusable(true)
        .on_press_tx(move |s: &mut S, tx: &mut Tx| on_toggle(s, tx))
        .child(
            el().size(tokens::SWITCH_KNOB_SIZE, tokens::SWITCH_KNOB_SIZE)
                .radius(tokens::SWITCH_KNOB_RADIUS)
                .fill(knob_fill)
                .absolute(tokens::SWITCH_INSET, tokens::SWITCH_INSET)
                .offset(knob_x, 0.0)
                .offset_motion(motion::SNAPPY),
        )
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

/// A 4 pt progress track with an accent fill and a knob whose width animates on change.
///
/// `fraction` is clamped to `0.0..=1.0` and `width` is the laid-out track width
/// in points, so the fill needs no percentage sizing. `accent` is the caller's
/// state accent: the Windows accent live, [`tokens::ACCENT_CYAN`] headless.
/// `knob` is the knob diameter; a larger scrub knob is centred on the same
/// track and the returned box keeps its normal height, so nothing shifts.
pub fn progress_bar(fraction: f32, width: f32, accent: Color, knob: f32) -> El {
    let fraction = clamp_fraction(fraction);
    let height = tokens::PROGRESS_KNOB_SIZE;
    let track_y = (height - tokens::PROGRESS_HEIGHT) / 2.0;
    let knob_y = (height - knob) / 2.0;
    let knob_x = (width * fraction - knob / 2.0).clamp(0.0, (width - knob).max(0.0));
    el().w(width)
        .h(height)
        .child(
            row()
                .w(width)
                .h(tokens::PROGRESS_HEIGHT)
                .radius(tokens::PROGRESS_RADIUS)
                .fill(tokens::TRACK)
                .absolute(0.0, track_y)
                .child(
                    el().w(width * fraction)
                        .h_full()
                        .radius(tokens::PROGRESS_RADIUS)
                        .fill(accent)
                        .frame_motion(motion::SNAPPY),
                ),
        )
        .child(
            el().size(knob, knob)
                .radius(knob / 2.0)
                .fill(accent)
                .absolute(knob_x, knob_y),
        )
}

/// The dashed empty/add card: a 14 pt radius, no fill and a dashed outline.
///
/// A dashed zone means "drop or empty", never decoration, so it draws only the
/// outline over the body and never covers the surface with a second fill.
pub fn dashed_card() -> El {
    el().radius(tokens::CARD_RADIUS)
        .fill(tokens::TRANSPARENT)
        .border(tokens::CARD_BORDER_WIDTH, tokens::DASH_BORDER)
        .border_dash(tokens::DASH_ON, tokens::DASH_OFF)
        .padding(tokens::CARD_PADDING)
}

/// A designed empty state: an illustration plate above a title and one hint line.
///
/// Stacking the plate over two centred text lines keeps the title and hint from
/// reading as one run-on sentence, and leaves add/disabled states distinct.
pub fn empty_card(
    glyph: &'static Icon,
    tint: Color,
    title: impl Into<String>,
    hint: impl Into<String>,
) -> El {
    dashed_card().w_full().grow(1.0).center().child(
        col()
            .items_center()
            .justify_center()
            .gap(tokens::CARD_GAP)
            .child(empty_plate(glyph, tint))
            .child(
                text(title)
                    .font(tokens::PANEL_TITLE_TEXT)
                    .color(tokens::TEXT_PRIMARY),
            )
            .child(text(hint).font(type_::BODY).color(tokens::TEXT_SECONDARY)),
    )
}

/// The 40 pt illustration plate above an empty state's title.
pub fn empty_plate(glyph: &'static Icon, tint: Color) -> El {
    el().size(tokens::EMPTY_PLATE_SIZE, tokens::EMPTY_PLATE_SIZE)
        .radius(tokens::EMPTY_PLATE_RADIUS)
        .fill(tint.alpha(tokens::TILE_TINT_ALPHA))
        .center()
        .child(icon(glyph, tokens::EMPTY_PLATE_GLYPH).color(tint))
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
    use rune::{Cx, Env, Runtime, col};

    #[test]
    fn progress_fraction_clamps_and_handles_zero_duration() {
        assert_eq!(progress_fraction(0, 0), 0.0);
        assert_eq!(progress_fraction(63, 225), 63.0 / 225.0);
        assert_eq!(progress_fraction(300, 225), 1.0);
        assert_eq!(progress_fraction(f32::MAX as u64, 1), 1.0);
        assert_eq!(clamp_fraction(f32::NAN), 0.0);
    }

    /// State used by the component interaction tests below.
    #[derive(Default)]
    struct ToggleState {
        on: bool,
    }

    fn switch_view(state: &ToggleState, _cx: &mut Cx<ToggleState>) -> El {
        col().size(120.0, 60.0).padding(8.0).child(switch(
            "sw",
            "Wi-Fi",
            state.on,
            |s: &mut ToggleState, _tx| s.on = !s.on,
        ))
    }

    #[test]
    fn switch_is_44_by_26_and_toggles() {
        let mut rt = Runtime::new(
            ToggleState::default(),
            switch_view,
            (120.0, 60.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        let element = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("sw"))
            .expect("the switch lays out");
        assert_eq!(element.role, "switch");
        assert_eq!(element.label.as_deref(), Some("Wi-Fi"));
        assert_eq!(
            element.fill,
            tokens::SURFACE_HOVER,
            "an off switch uses the neutral grey track"
        );
        assert!(
            (element.rect[2] - 44.0).abs() < 0.5,
            "width {}",
            element.rect[2]
        );
        assert!(
            (element.rect[3] - 26.0).abs() < 0.5,
            "height {}",
            element.rect[3]
        );
        assert!(element.focusable);

        let (x, y) = rt.find("sw").expect("switch");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0);
        assert!(rt.state.on, "a press toggles the switch");
        let element = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("sw"))
            .expect("the switch lays out");
        assert_eq!(
            element.fill,
            tokens::PILL_BONE,
            "an on switch uses the neutral bone track, never the accent"
        );
    }

    #[test]
    fn tile_radius_matches_the_shared_surface_radius() {
        assert_eq!(
            tokens::TILE_RADIUS,
            tokens::CARD_RADIUS,
            "tiles share the card's 10 pt radius"
        );
    }

    /// State used by the segmented control test.
    #[derive(Default)]
    struct ChoiceState {
        index: usize,
    }

    fn segmented_view(state: &ChoiceState, _cx: &mut Cx<ChoiceState>) -> El {
        col().size(240.0, 60.0).child(segmented(
            &[
                Segment {
                    key: "seg-a",
                    label: "Alpha",
                    selected: state.index == 0,
                    enabled: true,
                },
                Segment {
                    key: "seg-b",
                    label: "Beta",
                    selected: state.index == 1,
                    enabled: true,
                },
                Segment {
                    key: "seg-c",
                    label: "Gamma",
                    selected: false,
                    enabled: false,
                },
            ],
            |s: &mut ChoiceState, index| s.index = index,
        ))
    }

    #[test]
    fn segmented_fills_the_selection_and_ignores_disabled_items() {
        let mut rt = Runtime::new(
            ChoiceState::default(),
            segmented_view,
            (240.0, 60.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        let selected = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("seg-a"))
            .expect("the selected segment lays out");
        assert_eq!(selected.fill, tokens::PILL_BONE);
        let disabled = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("seg-c"))
            .expect("the disabled segment lays out");
        assert!(!disabled.focusable, "a disabled segment takes no focus");

        let (x, y) = rt.find("seg-b").expect("second segment");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.index, 1, "a press reports its segment index");

        let (x, y) = rt.find("seg-c").expect("disabled segment");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.index, 1, "a disabled segment changes nothing");
    }
}
