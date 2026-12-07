//! The Clipboard tab: filter chips, rows, pin buttons and the copy target.

use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{El, col, el, icon, row, text};
use openotch_ui::{components, icons, icons_material, tokens};

use super::themed_glyph;

use openotch_platform::clipboard::ClipboardWrite;

use crate::clipboard::{ClipboardEntry, ClipboardFilter};
use crate::notch::NotchState;

use super::{empty_state, footer_hint};

/// Maximum clipboard rows mounted in the panel. Three 32 pt tiles fit the
/// header and footer; the shared scroll region handles any extra rows and
/// reveals its chevrons once more than three match.
const CLIPBOARD_ROWS: usize = 64;

/// The Clipboard tab: four filter chips plus Clear, then the newest matching
/// entries as tiles.
pub(super) fn panel(state: &NotchState) -> El {
    if state.clipboard.is_empty() {
        return empty_state(
            state,
            themed_glyph(state, &icons_material::CLIPBOARD, &icons::CLIPBOARD),
            tokens::ACCENT_BLUE,
            "Nothing copied yet",
            "Copy text in any app",
        );
    }

    let header = clipboard_header(state);
    // Insetting the row fill keeps its rounded hit and hover surface inside the
    // content width; the tab root also clips, so a row can never paint past the
    // 500 x 250 panel silhouette.
    let mut rows = col()
        .gap(tokens::LIST_ROW_GAP)
        .w_full()
        .px(tokens::LIST_ROW_INSET);
    let mut matched = false;
    for (index, entry) in state
        .clipboard
        .filtered(state.clipboard_filter, CLIPBOARD_ROWS)
        .enumerate()
    {
        matched = true;
        rows = rows.child(clipboard_row(state, index, entry));
    }

    let body = if matched {
        rows
    } else {
        empty_state(
            state,
            themed_glyph(state, &icons_material::CLIPBOARD, &icons::CLIPBOARD),
            tokens::ACCENT_BLUE,
            "Nothing in this filter",
            "Try another filter",
        )
    };

    col()
        .key("clipboard-panel")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::CARD_GAP)
        .clip_rounded(0.0)
        .child(header)
        .child(body)
}

/// The Clipboard header: four neutral filter chips on the left and Clear on the
/// right. The selected chip is bone, never the state accent.
fn clipboard_header(state: &NotchState) -> El {
    let mut filters = row().gap(tokens::CHIP_LABEL_GAP).items_center();
    for (key, label, filter) in [
        ("clipboard-filter-all", "All", ClipboardFilter::All),
        ("clipboard-filter-text", "Text", ClipboardFilter::Text),
        ("clipboard-filter-images", "Images", ClipboardFilter::Images),
        ("clipboard-filter-pinned", "Pinned", ClipboardFilter::Pinned),
    ] {
        filters = filters.child(clipboard_filter_chip(
            state,
            key,
            label,
            filter,
            state.clipboard_filter == filter,
        ));
    }
    row()
        .w_full()
        .min_h(tokens::CHIP_LABEL_HEIGHT)
        .items_center()
        .justify_between()
        .child(filters)
        .child(clipboard_clear_button(state))
}

/// One filter chip. The selected chip is a neutral bone pill with ink text; an
/// idle chip is a raised grey pill with secondary text.
fn clipboard_filter_chip(
    state: &NotchState,
    key: &'static str,
    label: &'static str,
    filter: ClipboardFilter,
    selected: bool,
) -> El {
    let palette = state.palette();
    let (fill, color) = if selected {
        (palette.selected, palette.on_selected)
    } else {
        (palette.hover, palette.outline_secondary)
    };
    let height = if palette.no_border {
        tokens::MATERIAL_CHIP_HEIGHT
    } else {
        tokens::CHIP_LABEL_HEIGHT
    };
    let radius = if palette.no_border {
        height / 2.0
    } else {
        palette.chip_radius
    };
    el().key(key)
        .min_h(height)
        .px(tokens::CONTROL_PADDING)
        .radius(radius)
        .fill(fill)
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
        .role("button")
        .label_static(label)
        .checked(selected)
        .focusable(true)
        .on_press(move |s: &mut NotchState| s.clipboard_filter = filter)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(
            text(label)
                .font(openotch_ui::rune::tok::type_::BODY)
                .color(color),
        )
}

/// One clipboard row: text keeps the small chip and a single line; an image
/// shows its 28 pt thumbnail, the title `Image` and its source dimensions. A
/// small pin button sits at the right; it toggles the pin without copying.
fn clipboard_row(state: &NotchState, index: usize, entry: &ClipboardEntry) -> El {
    // The press closure is `'static`, so it owns a clone of the write request.
    let write = match entry {
        ClipboardEntry::Text { text, .. } => ClipboardWrite::Text(text.clone()),
        ClipboardEntry::Image { dib, .. } => ClipboardWrite::Dib(dib.clone()),
    };
    let palette = state.palette();
    let radius = if palette.no_border {
        tokens::MATERIAL_CHIP_RADIUS
    } else {
        tokens::LIST_ROW_RADIUS
    };
    row()
        .key(format!("clipboard-row-{index}"))
        .w_full()
        .min_h(tokens::LIST_ROW_HEIGHT)
        .px(tokens::CONTROL_PADDING)
        .py(if matches!(entry, ClipboardEntry::Image { .. }) {
            tokens::LIST_ROW_IMAGE_PADDING
        } else {
            tokens::CONTROL_PADDING
        })
        .gap(tokens::CARD_GAP)
        .radius(radius)
        .fill(palette.hover)
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .items_center()
        .role("button")
        .focusable(true)
        .on_press(move |s: &mut NotchState| {
            if let Some(tx) = &s.clipboard_copy_tx {
                // A closed worker leaves the history intact; the press is inert
                // then instead of raising an error.
                let _ = tx.send(write.clone());
            }
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(
            row()
                .grow(1.0)
                .min_w(0.0)
                .gap(tokens::CARD_GAP)
                .items_center()
                .child(clipboard_leading(state, entry, index))
                .child(clipboard_content(entry, index)),
        )
        .child(clipboard_pin_button(state, index, entry))
}

/// The leading chip of a clipboard row: a small icon for text, a thumbnail for
/// an image, and an honest icon fallback while the upload is missing.
///
/// The thumbnail is a rounded container that clips itself, so the artwork can
/// never paint a square corner or spill past its 28 pt chip even if the decoded
/// cover is larger than the slot.
fn clipboard_leading(state: &NotchState, entry: &ClipboardEntry, index: usize) -> El {
    let glyph = themed_glyph(state, &icons_material::CLIPBOARD, &icons::CLIPBOARD);
    match entry {
        ClipboardEntry::Text { .. } => components::small_icon_chip(glyph, tokens::ACCENT_BLUE),
        ClipboardEntry::Image {
            thumb: Some(art), ..
        } => el()
            .key(format!("clipboard-thumb-{index}"))
            .size(tokens::ICON_CHIP_SIZE, tokens::ICON_CHIP_SIZE)
            .radius(tokens::ICON_CHIP_RADIUS)
            .clip_rounded(tokens::ICON_CHIP_RADIUS)
            .child(
                art.el()
                    .size(tokens::ICON_CHIP_SIZE, tokens::ICON_CHIP_SIZE),
            ),
        ClipboardEntry::Image { thumb: None, .. } => el()
            .key(format!("clipboard-thumb-{index}"))
            .size(tokens::ICON_CHIP_SIZE, tokens::ICON_CHIP_SIZE)
            .radius(tokens::ICON_CHIP_RADIUS)
            .clip_rounded(tokens::ICON_CHIP_RADIUS)
            .fill(tokens::SURFACE_HOVER)
            .center()
            .child(icon(glyph, tokens::ICON_CHIP_GLYPH).color(tokens::TEXT_FAINT)),
    }
}

/// The title and optional description of a clipboard row.
///
/// An image keeps the title and its dimensions on one line so three image rows
/// still fit under the filter chips and above the footer; a stacked title plus
/// size made the third row overflow the 250 pt panel.
fn clipboard_content(entry: &ClipboardEntry, index: usize) -> El {
    match entry {
        ClipboardEntry::Text {
            text: entry_text, ..
        } => text(entry_text.clone())
            .key(format!("clipboard-{index}"))
            .grow(1.0)
            .min_w(0.0)
            .font(openotch_ui::rune::tok::type_::BODY)
            .color(tokens::TEXT_PRIMARY)
            .truncate(),
        ClipboardEntry::Image { width, height, .. } => row()
            .grow(1.0)
            .min_w(0.0)
            .gap(tokens::TAB_DOT_GAP)
            .items_center()
            .child(
                text("Image")
                    .key(format!("clipboard-{index}"))
                    .font(openotch_ui::rune::tok::type_::BODY)
                    .color(tokens::TEXT_PRIMARY),
            )
            .child(
                text(format!("{width} x {height}"))
                    .key(format!("clipboard-size-{index}"))
                    .font(tokens::CAPTION_TEXT)
                    .color(tokens::TEXT_SECONDARY),
            ),
    }
}

/// The small pin button at the right of a row: an accent-tinted filled pin when
/// pinned, a 55% outline when not. It toggles by stable id, so a newer copy
/// never makes it hit the wrong entry.
fn clipboard_pin_button(state: &NotchState, index: usize, entry: &ClipboardEntry) -> El {
    let pinned = entry.is_pinned();
    let id = entry.id();
    let palette = state.palette();
    let (fill, color) = if pinned {
        (
            palette.accent.alpha(tokens::CHIP_TINT_ALPHA),
            palette.accent,
        )
    } else {
        (tokens::TRANSPARENT, palette.icon_idle)
    };
    let radius = if palette.no_border {
        tokens::MATERIAL_SMALL_CHIP_RADIUS
    } else {
        tokens::SMALL_CHIP_RADIUS
    };
    el().key(format!("clipboard-pin-{index}"))
        .size(tokens::SMALL_CHIP_SIZE, tokens::SMALL_CHIP_SIZE)
        .radius(radius)
        .fill(fill)
        .hover(tokens::RAIL_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
        .role("button")
        .label_static(if pinned { "Unpin" } else { "Pin" })
        .checked(pinned)
        .focusable(true)
        .on_press(move |s: &mut NotchState| s.clipboard.toggle_pin(id))
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(icon(&icons::PIN, tokens::ICON_CHIP_GLYPH).color(color))
}

/// The Clipboard footer hint.
pub(super) fn footer() -> El {
    footer_hint().child(
        text("Click a row to copy")
            .font(tokens::STATUS_TEXT)
            .color(tokens::TEXT_SECONDARY),
    )
}

/// The Clear chip for the Clipboard tab.
fn clipboard_clear_button(state: &NotchState) -> El {
    let palette = state.palette();
    let height = if palette.no_border {
        tokens::MATERIAL_CHIP_HEIGHT
    } else {
        tokens::CHIP_LABEL_HEIGHT
    };
    let radius = if palette.no_border {
        height / 2.0
    } else {
        palette.chip_radius
    };
    row()
        .key("clipboard-clear")
        .min_h(height)
        .px(tokens::CONTROL_PADDING)
        .radius(radius)
        .fill(palette.hover)
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
        .role("button")
        .label_static("Clear")
        .focusable(true)
        .on_press(|s: &mut NotchState| s.clipboard.clear())
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(
            text("Clear")
                .font(tokens::CAPTION_TEXT)
                .color(palette.outline),
        )
}
