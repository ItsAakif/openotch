//! Settings-local row grammar and controls in the compact OpenPixel style.
//!
//! These mirror the shared `openotch-ui` components with the settings tokens in
//! `openotch_ui::settings_tokens`, so other surfaces keep their own skins while
//! the settings window gets its translucent cards, 38 x 22 toggles, raised
//! segmented pills and 30 pt pill buttons. Geometry and colour come only from
//! tokens.

use std::rc::Rc;

use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{El, Tx, col, el, row, text};
use openotch_ui::{components, settings_tokens as st, tokens};

/// Type-erased callback for one segment press in a [`segmented`] control.
type SelectFn<S> = Rc<dyn Fn(&mut S, usize)>;

/// An uppercase settings section caption in muted, letter-spaced type.
pub(super) fn section_label(label: &str) -> El {
    text(label.to_uppercase())
        .font(st::SECTION_LABEL_TEXT)
        .color(tokens::TEXT_FAINT)
}

/// The gap between a section caption and its card.
pub(super) fn label_gap() -> El {
    el().h(st::SECTION_LABEL_GAP)
}

/// One section: an uppercase caption above a grouped card of rows.
pub(super) fn section(label: &str, rows: Vec<El>) -> El {
    let key = label.to_ascii_lowercase().replace(' ', "-");
    col()
        .w_full()
        .child(section_label(label))
        .child(label_gap())
        .child(card(&key, rows))
}

/// A rounded, translucent hairline group of rows.
pub(super) fn card(key: &str, rows: Vec<El>) -> El {
    let mut column = col()
        .key(format!("settings-card-{key}"))
        .w_full()
        .radius(st::CARD_RADIUS)
        .fill(st::CARD_FILL)
        .border(st::CARD_BORDER_WIDTH, st::CARD_BORDER)
        .role("group");
    for (index, row) in rows.into_iter().enumerate() {
        if index > 0 {
            column = column.child(card_hairline());
        }
        column = column.child(row.px(st::ROW_PADDING_X));
    }
    column
}

/// A hairline inset to the card row's text edge.
pub(super) fn card_hairline() -> El {
    el().w_full()
        .px(st::ROW_PADDING_X)
        .child(components::hairline())
}

/// One settings row: title and wrapped description on the left, control right.
pub(super) fn settings_row(title: &str, description: &str, control: El) -> El {
    row()
        .w_full()
        .min_h(st::ROW_MIN_HEIGHT)
        .py(st::ROW_PADDING_Y)
        .gap(st::ROW_GAP)
        .items_center()
        .justify_between()
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(st::ROW_TEXT_GAP)
                .child(
                    text(title)
                        .font(st::ROW_TITLE_TEXT)
                        .color(tokens::TEXT_PRIMARY),
                )
                .child(
                    text(description)
                        .font(st::ROW_DESCRIPTION_TEXT)
                        .color(tokens::TEXT_SECONDARY)
                        .wrap(),
                ),
        )
        .child(control)
}

/// A row of compact segmented pills with the selected pill raised.
///
/// The caller's callback receives the pressed segment index. A disabled
/// segment keeps its key and label, is not focusable and takes no press.
pub(super) fn segmented<S: 'static>(
    items: &[components::Segment],
    on_select: impl Fn(&mut S, usize) + 'static,
) -> El {
    let on_select: SelectFn<S> = Rc::new(on_select);
    let mut track = row()
        .min_h(st::SEGMENTED_HEIGHT)
        .gap(st::SEGMENTED_GAP)
        .padding(st::SEGMENTED_PADDING)
        .radius(st::SEGMENTED_RADIUS)
        .fill(st::SEGMENTED_TRACK_FILL)
        .border(st::CARD_BORDER_WIDTH, st::CARD_BORDER);
    for (index, item) in items.iter().enumerate() {
        let select = Rc::clone(&on_select);
        track = track.child(segment(item, move |s: &mut S| select(s, index)));
    }
    track
}

/// One segment pill inside a [`segmented`] control.
fn segment<S: 'static>(item: &components::Segment, on_press: impl Fn(&mut S) + 'static) -> El {
    let fill = if item.selected {
        st::SEGMENTED_SELECTED_FILL
    } else {
        tokens::TRANSPARENT
    };
    let color = if !item.enabled {
        tokens::TEXT_FAINT
    } else if item.selected {
        tokens::TEXT_PRIMARY
    } else {
        tokens::TEXT_SECONDARY
    };
    let font = if item.selected {
        st::SEGMENTED_TEXT_SELECTED
    } else {
        st::SEGMENTED_TEXT
    };
    let mut button = el()
        .key(item.key)
        .px(st::SEGMENTED_ITEM_PADDING)
        .min_h(st::SEGMENTED_ITEM_HEIGHT)
        .radius(st::SEGMENTED_ITEM_RADIUS)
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
    button.child(text(item.label).font(font).color(color))
}

/// A compact 38 x 22 switch with an 18 pt knob that slides on the accent track.
///
/// The whole track is one keyboard-focusable `switch` target; the caller's
/// callback receives the press and the transaction so it can arm a wake.
pub(super) fn switch<S: 'static>(
    key: &'static str,
    label: &'static str,
    checked: bool,
    on_toggle: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let (track_fill, knob_x) = if checked {
        (st::TOGGLE_ON_FILL, st::TOGGLE_TRAVEL)
    } else {
        (st::TOGGLE_OFF_FILL, 0.0)
    };
    el().key(key)
        .size(st::TOGGLE_WIDTH, st::TOGGLE_HEIGHT)
        .radius(st::TOGGLE_RADIUS)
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
            el().size(st::TOGGLE_KNOB_SIZE, st::TOGGLE_KNOB_SIZE)
                .radius(st::TOGGLE_KNOB_RADIUS)
                .fill(st::TOGGLE_KNOB_FILL)
                .absolute(st::TOGGLE_INSET, st::TOGGLE_INSET)
                .offset(knob_x, 0.0)
                .offset_motion(motion::SNAPPY),
        )
}

/// Colour role of a small pill button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PillTone {
    /// Normal foreground text.
    Neutral,
    /// Destructive action, shown in the danger accent.
    Danger,
}

/// A small 30 pt pill button; disabled buttons stay visible but inert.
///
/// The caller chains the press handler; disabled buttons are muted, unfocusable
/// and emit no press.
pub(super) fn pill_button(
    key: impl Into<String>,
    label: impl Into<String>,
    accessible_label: impl Into<String>,
    enabled: bool,
    tone: PillTone,
) -> El {
    let key = key.into();
    let label = label.into();
    let accessible = accessible_label.into();
    let color = match (enabled, tone) {
        (false, _) => tokens::TEXT_FAINT,
        (true, PillTone::Danger) => tokens::ACCENT_RED,
        (true, PillTone::Neutral) => tokens::TEXT_PRIMARY,
    };
    let mut button = row()
        .key(key)
        .w_fit()
        .min_h(st::BUTTON_HEIGHT)
        .px(st::BUTTON_PADDING_X)
        .radius(st::BUTTON_RADIUS)
        .fill(if enabled {
            st::BUTTON_FILL
        } else {
            tokens::TRANSPARENT
        })
        .border(
            st::CARD_BORDER_WIDTH,
            if enabled {
                st::BUTTON_BORDER
            } else {
                tokens::HAIRLINE
            },
        )
        .center()
        .role("button")
        .label(accessible)
        .focusable(enabled);
    if enabled {
        button = button.hover(tokens::RAIL_HOVER);
    } else {
        button = button.disabled(true);
    }
    button.child(text(label).font(st::BUTTON_TEXT).color(color))
}

/// A read-only value pill, right-aligned in a row.
///
/// `value_key` names the inner text element so tests and callers can address the
/// readout itself; the pill carries `key`.
pub(super) fn value_pill(
    key: String,
    value_key: Option<String>,
    value: &str,
    color: openotch_ui::rune::Color,
) -> El {
    let mut label = text(value).font(st::VALUE_TEXT).color(color);
    if let Some(value_key) = value_key {
        label = label.key(value_key);
    }
    el().key(key)
        .w(st::VALUE_PILL_WIDTH)
        .h(st::VALUE_PILL_HEIGHT)
        .radius(st::VALUE_PILL_RADIUS)
        .fill(st::VALUE_PILL_FILL)
        .center()
        .child(label)
}
