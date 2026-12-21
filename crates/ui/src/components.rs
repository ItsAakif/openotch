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

/// The charging bolt drawn over a charging battery, in a 24 pt icon grid.
///
/// Original Openotch drawing: a filled lightning mark that inherits the icon
/// colour through `currentColor`.
const CHARGING_BOLT: Icon = Icon {
    name: "openotch-battery-charging-mark",
    view: 24.0,
    body: r#"<path d="M13 2 5 13h5l-1 9 8-11h-5z" fill="currentColor"/>"#,
};

/// Scaled battery geometry in points, derived only from the bar-island battery
/// tokens so every surface draws the same battery at its own box size.
#[derive(Clone, Copy, Debug, PartialEq)]
struct BatteryGeometry {
    /// Left edge of the battery body inside the requested box.
    origin_x: f32,
    /// Top edge of the battery body inside the requested box.
    origin_y: f32,
    /// Outline body width.
    body_width: f32,
    /// Outline body height.
    body_height: f32,
    /// Outline corner radius.
    radius: f32,
    /// Inset of the level fill inside the outline.
    inset: f32,
    /// Width of the outline stroke.
    stroke: f32,
    /// Terminal nub width.
    nub_width: f32,
    /// Terminal nub height.
    nub_height: f32,
    /// Gap between the body and the terminal nub.
    gap: f32,
    /// Square icon box of the charging mark, overlaid on the body.
    bolt_size: f32,
}

/// Clamp a float to zero when it is negative or not a number.
const fn at_least_zero(value: f32) -> f32 {
    if value > 0.0 { value } else { 0.0 }
}

impl BatteryGeometry {
    /// Fit the reference battery tokens uniformly inside a `width x height` box.
    const fn for_box(width: f32, height: f32) -> Self {
        let width = at_least_zero(width);
        let height = at_least_zero(height);
        let reference_width = tokens::BAR_ISLAND_BATTERY_WIDTH
            + tokens::BAR_ISLAND_RIM_WIDTH
            + tokens::BAR_ISLAND_BATTERY_NUB_WIDTH;
        let scale_x = width / reference_width;
        let scale_y = height / tokens::BAR_ISLAND_BATTERY_HEIGHT;
        let scale = if scale_x < scale_y { scale_x } else { scale_y };
        let body_width = tokens::BAR_ISLAND_BATTERY_WIDTH * scale;
        let body_height = tokens::BAR_ISLAND_BATTERY_HEIGHT * scale;
        let nub_width = tokens::BAR_ISLAND_BATTERY_NUB_WIDTH * scale;
        let gap = tokens::BAR_ISLAND_RIM_WIDTH * scale;
        let total_width = body_width + gap + nub_width;
        Self {
            origin_x: (width - total_width) / 2.0,
            origin_y: (height - body_height) / 2.0,
            body_width,
            body_height,
            radius: tokens::BAR_ISLAND_BATTERY_RADIUS * scale,
            inset: tokens::BAR_ISLAND_BATTERY_INSET * scale,
            stroke: tokens::BAR_ISLAND_BATTERY_STROKE * scale,
            nub_width,
            nub_height: tokens::BAR_ISLAND_BATTERY_NUB_HEIGHT * scale,
            gap,
            bolt_size: body_height,
        }
    }

    /// Width of the fill lane inside the outline.
    const fn inner_width(&self) -> f32 {
        at_least_zero(self.body_width - self.inset * 2.0)
    }

    /// Height of the fill lane inside the outline.
    const fn inner_height(&self) -> f32 {
        at_least_zero(self.body_height - self.inset * 2.0)
    }

    /// Fill radius nested inside the outline radius.
    const fn fill_radius(&self) -> f32 {
        at_least_zero(self.radius - self.inset)
    }

    /// Fill width for a charge percentage: `None` reads as empty.
    const fn fill_width(&self, percent: Option<u8>) -> f32 {
        let clamped = match percent {
            Some(value) if value > 100 => 100,
            Some(value) => value,
            None => 0,
        };
        self.inner_width() * (clamped as f32) / 100.0
    }
}

/// A drawn battery glyph with a proportional level fill and a charging mark.
///
/// The outline and terminal nub use `ink`, the level fill uses `fill`, and a
/// charging bolt overlays the body in `charging_fill`. The fill spans
/// `clamp(percent, 0, 100) / 100` of the inner width; `None` and zero draw the
/// outline alone. Geometry comes from the bar-island battery tokens scaled
/// uniformly to fit inside the requested `width x height` box in points, so
/// themes, taskbar and panels share one glyph. Internal keys are
/// `battery-body`, `battery-fill`, `battery-nub` and `battery-charging`; the
/// geometry is plain arithmetic with no allocation.
#[must_use]
pub fn battery_icon(
    percent: Option<u8>,
    charging: bool,
    width: f32,
    height: f32,
    ink: Color,
    fill: Color,
    charging_fill: Color,
) -> El {
    let geometry = BatteryGeometry::for_box(width, height);
    let mut body = el()
        .key("battery-body")
        .absolute(geometry.origin_x, geometry.origin_y)
        .size(geometry.body_width, geometry.body_height)
        .radius(geometry.radius)
        .border(geometry.stroke, ink);
    let fill_width = geometry.fill_width(percent);
    if fill_width > 0.0 {
        body = body.child(
            el().key("battery-fill")
                .absolute(geometry.inset, geometry.inset)
                .w(fill_width)
                .h(geometry.inner_height())
                .radius(geometry.fill_radius())
                .fill(fill),
        );
    }
    if charging {
        let bolt_x = at_least_zero(geometry.body_width - geometry.bolt_size) / 2.0;
        let bolt_y = at_least_zero(geometry.body_height - geometry.bolt_size) / 2.0;
        body = body.child(
            icon(&CHARGING_BOLT, geometry.bolt_size)
                .key("battery-charging")
                .color(charging_fill)
                .absolute(bolt_x, bolt_y),
        );
    }
    let nub = el()
        .key("battery-nub")
        .absolute(
            geometry.origin_x + geometry.body_width + geometry.gap,
            geometry.origin_y + (geometry.body_height - geometry.nub_height) / 2.0,
        )
        .w(geometry.nub_width)
        .h(geometry.nub_height)
        .radius(geometry.nub_width / 2.0)
        .fill(ink);
    el().size(width, height).child(body).child(nub)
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

    /// State used by the battery glyph tests below.
    #[derive(Clone, Copy)]
    struct BatteryState {
        percent: Option<u8>,
        charging: bool,
    }

    const BATTERY_BOX: f32 = 24.0;

    fn battery_view(state: &BatteryState, _cx: &mut Cx<BatteryState>) -> El {
        col().size(40.0, 40.0).padding(8.0).child(
            battery_icon(
                state.percent,
                state.charging,
                BATTERY_BOX,
                BATTERY_BOX,
                tokens::TEXT_PRIMARY,
                tokens::ACCENT_GREEN,
                tokens::PILL_INK,
            )
            .key("battery-root"),
        )
    }

    fn battery_runtime(percent: Option<u8>, charging: bool) -> Runtime<BatteryState> {
        let mut rt = Runtime::new(
            BatteryState { percent, charging },
            battery_view,
            (40.0, 40.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        rt
    }

    fn battery_element(rt: &Runtime<BatteryState>, key: &str) -> Option<rune::ElementInfo> {
        rt.elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some(key))
    }

    #[test]
    fn battery_icon_fill_width_matches_percent() {
        let geometry = BatteryGeometry::for_box(BATTERY_BOX, BATTERY_BOX);
        let cases: [(Option<u8>, f32); 6] = [
            (None, 0.0),
            (Some(0), 0.0),
            (Some(31), 0.31),
            (Some(87), 0.87),
            (Some(100), 1.0),
            (Some(180), 1.0),
        ];
        for (percent, ratio) in cases {
            let rt = battery_runtime(percent, false);
            let root = battery_element(&rt, "battery-root").expect("the glyph root lays out");
            assert!(
                (root.rect[2] - BATTERY_BOX).abs() < 0.01
                    && (root.rect[3] - BATTERY_BOX).abs() < 0.01,
                "the glyph keeps the requested box, got {:?}",
                root.rect
            );
            let body = battery_element(&rt, "battery-body").expect("the outline lays out");
            assert_eq!(body.border_color, Some(tokens::TEXT_PRIMARY));
            let nub = battery_element(&rt, "battery-nub").expect("the terminal nub lays out");
            assert_eq!(nub.fill, tokens::TEXT_PRIMARY);
            let fill = battery_element(&rt, "battery-fill");
            if ratio == 0.0 {
                assert!(
                    fill.is_none(),
                    "percent {percent:?} draws an empty outline with no fill child"
                );
            } else {
                let fill = fill.expect("a non-zero percent draws the fill child");
                let got = fill.rect[2] / geometry.inner_width();
                assert!(
                    (got - ratio).abs() < 0.01,
                    "percent {percent:?} fill ratio {got} must be {ratio}"
                );
                assert!((fill.rect[3] - geometry.inner_height()).abs() < 0.01);
                assert_eq!(fill.fill, tokens::ACCENT_GREEN);
            }
        }
    }

    #[test]
    fn battery_icon_draws_the_charging_mark_only_while_charging() {
        let geometry = BatteryGeometry::for_box(BATTERY_BOX, BATTERY_BOX);
        let charging = battery_runtime(Some(87), true);
        let mark = battery_element(&charging, "battery-charging").expect("the bolt lays out");
        assert_eq!(
            mark.text_color,
            Some(tokens::PILL_INK),
            "the mark uses charging_fill"
        );
        assert!(
            (mark.rect[2] - geometry.bolt_size).abs() < 0.01
                && (mark.rect[3] - geometry.bolt_size).abs() < 0.01,
            "the bolt is scaled from the battery body tokens, got {:?}",
            mark.rect
        );
        let fill = battery_element(&charging, "battery-fill").expect("the level fill stays");
        assert_eq!(fill.fill, tokens::ACCENT_GREEN, "the level uses fill");

        let idle = battery_runtime(Some(87), false);
        assert!(
            battery_element(&idle, "battery-charging").is_none(),
            "an idle battery draws no bolt"
        );

        let unknown = battery_runtime(None, true);
        assert!(battery_element(&unknown, "battery-body").is_some());
        assert!(battery_element(&unknown, "battery-charging").is_some());
        assert!(battery_element(&unknown, "battery-fill").is_none());
    }

    /// One element's stable identity and paint values for tree comparisons.
    type BatterySnapshotRow = (
        Option<String>,
        [f32; 4],
        Color,
        Option<Color>,
        Option<Color>,
    );

    #[test]
    fn battery_icon_tree_is_deterministic_with_no_hidden_children() {
        fn snapshot(rt: &Runtime<BatteryState>) -> Vec<BatterySnapshotRow> {
            rt.elements()
                .into_iter()
                .map(|element| {
                    (
                        element.key,
                        element.rect,
                        element.fill,
                        element.border_color,
                        element.text_color,
                    )
                })
                .collect()
        }
        let first = battery_runtime(Some(87), false);
        let second = battery_runtime(Some(87), false);
        assert_eq!(
            snapshot(&first),
            snapshot(&second),
            "the tree is deterministic"
        );
        assert_eq!(first.elements().len(), 5, "wrapper, root, body, fill, nub");
        assert!(
            first
                .elements()
                .iter()
                .all(|element| element.text.is_none() && element.text_style.is_none()),
            "the glyph builds no text nodes or formatted labels"
        );
        let charging = battery_runtime(Some(100), true);
        assert_eq!(charging.elements().len(), 6, "charging adds only the bolt");
        let unknown = battery_runtime(None, false);
        assert_eq!(unknown.elements().len(), 4, "unknown adds no fill or bolt");
    }

    #[test]
    fn battery_geometry_is_const_evaluated_and_clamped() {
        const REFERENCE: BatteryGeometry = BatteryGeometry::for_box(23.0, 12.0);
        const FILL_NONE: f32 = REFERENCE.fill_width(None);
        const FILL_ZERO: f32 = REFERENCE.fill_width(Some(0));
        const FILL_87: f32 = REFERENCE.fill_width(Some(87));
        const FILL_OVER: f32 = REFERENCE.fill_width(Some(255));
        const NARROW: BatteryGeometry = BatteryGeometry::for_box(24.0, 12.0);
        assert_eq!(REFERENCE.body_width, tokens::BAR_ISLAND_BATTERY_WIDTH);
        assert_eq!(REFERENCE.body_height, tokens::BAR_ISLAND_BATTERY_HEIGHT);
        assert_eq!(
            NARROW.body_height,
            tokens::BAR_ISLAND_BATTERY_HEIGHT,
            "the limiting axis scales"
        );
        assert_eq!(FILL_NONE, 0.0);
        assert_eq!(FILL_ZERO, 0.0);
        assert!((FILL_87 - REFERENCE.inner_width() * 0.87).abs() < 1e-4);
        assert!((FILL_OVER - REFERENCE.inner_width()).abs() < 1e-4);
        assert_eq!(BatteryGeometry::for_box(0.0, 0.0).inner_width(), 0.0);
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
