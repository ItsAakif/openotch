//! The clipboard history section embedded in the Shelf panel: filter chips,
//! rows, pin buttons and the copy target.
//!
//! The section owns no viewport of its own; it renders inside the Shelf's
//! shared scroll region so files and clipboard history scroll together.

use openotch_ui::rune::tok::{motion, type_};
use openotch_ui::rune::{DragItem, El, col, el, icon, row, text};
use openotch_ui::{components, icons, icons_material, tokens};

use super::themed_glyph;

use openotch_platform::clipboard::ClipboardWrite;

use crate::clipboard::{ClipboardEntry, ClipboardFilter};
use crate::notch::NotchState;

/// Maximum clipboard rows mounted in the panel. Three 32 pt tiles fit the
/// header and footer; the shared scroll region handles any extra rows and
/// reveals its chevrons once more than three match.
const CLIPBOARD_ROWS: usize = 64;

/// The drag payload for the clipboard entry with stable `id`.
///
/// Text carries its string; an image is decoded from its bounded original DIB
/// into straight RGBA and encoded as PNG by Rune's `DragItem::rgba`. The lookup
/// runs only when a drag actually starts, never while building the view.
pub(super) fn drag_item(state: &NotchState, id: u64) -> Option<DragItem> {
    let entry = state
        .clipboard
        .filtered(ClipboardFilter::All, state.clipboard.len())
        .find(|entry| entry.id() == id)?;
    match entry {
        ClipboardEntry::Text { text, .. } if !text.is_empty() => {
            Some(DragItem::new().text(text.clone()))
        }
        ClipboardEntry::Text { .. } => None,
        ClipboardEntry::Image { dib, .. } => {
            let (width, height, rgba) = openotch_platform::clipboard::dib_rgba(dib)?;
            Some(DragItem::new().rgba(width, height, &rgba))
        }
    }
}

/// Mark the clipboard row with stable `id` as the active drag source.
pub(super) fn drag_started(state: &mut NotchState, id: u64) {
    state.clipboard_dragging = Some(id);
}

/// Clear the drag source marker once its session ends.
pub(super) fn drag_ended(state: &mut NotchState, id: u64) {
    if state.clipboard_dragging == Some(id) {
        state.clipboard_dragging = None;
    }
}

/// The matching entries in display order: pinned first, then the rest, both
/// newest first. Used by the gated category views.
pub(super) fn ordered_filtered(
    state: &NotchState,
    count: usize,
) -> impl Iterator<Item = &ClipboardEntry> {
    let total = state.clipboard.len();
    let pinned = state
        .clipboard
        .filtered(state.clipboard_filter, total)
        .filter(|entry| entry.is_pinned())
        .take(count);
    let unpinned = state
        .clipboard
        .filtered(state.clipboard_filter, total)
        .filter(|entry| !entry.is_pinned())
        .take(count);
    pinned.chain(unpinned).take(count)
}

/// The one-line preview text of a clipboard entry.
pub(super) fn preview_text(entry: &ClipboardEntry) -> String {
    match entry {
        ClipboardEntry::Text { text, .. } => text.clone(),
        ClipboardEntry::Image { .. } => String::from("Image"),
    }
}

/// The muted kind/size meta line of a clipboard entry. Clipboard entries carry
/// no timestamp, so no time is invented.
pub(super) fn meta_text(entry: &ClipboardEntry) -> String {
    match entry {
        ClipboardEntry::Text { .. } => String::from("Text"),
        ClipboardEntry::Image { width, height, .. } => {
            format!("{width} x {height}")
        }
    }
}

/// The clipboard history section: four filter chips plus Clear, then the
/// newest matching entries as rows, or a compact honest empty block.
pub(super) fn panel(state: &NotchState) -> El {
    if state.clipboard.is_empty() {
        return col()
            .key("clipboard-panel")
            .w_full()
            .gap(tokens::CARD_GAP)
            .clip_rounded(0.0)
            .child(clipboard_empty(
                state,
                "Nothing copied yet",
                "Copy text in any app",
            ));
    }
    if state.extras.clipboard_categories {
        return categories_panel(state);
    }

    let header = clipboard_header(state);
    // Insetting the row fill keeps its rounded hit and hover surface inside the
    // content width; the section root also clips, so a row can never paint past
    // the 500 x 250 panel silhouette.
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
        clipboard_empty(state, "Nothing in this filter", "Try another filter")
    };

    col()
        .key("clipboard-panel")
        .w_full()
        .gap(tokens::CARD_GAP)
        .clip_rounded(0.0)
        .child(header)
        .child(body)
}

/// The gated categorized clipboard view: segmented pill chips over 52 pt rows
/// with a 32 pt leading tile, one-line preview, muted meta and pin button.
/// Pinned entries sort first in every filter; no synthetic file category is
/// offered because the platform clipboard only carries text and bitmaps.
fn categories_panel(state: &NotchState) -> El {
    let header = categories_header(state);
    let mut rows = col()
        .gap(tokens::LIST_ROW_GAP)
        .w_full()
        .px(tokens::LIST_ROW_INSET);
    let mut matched = false;
    for (index, entry) in ordered_filtered(state, CLIPBOARD_ROWS).enumerate() {
        matched = true;
        rows = rows.child(clipboard_category_row(state, index, entry));
    }
    let body = if matched {
        rows
    } else {
        clipboard_empty(state, "Nothing in this filter", "Try another filter")
    };
    col()
        .key("clipboard-panel")
        .w_full()
        .gap(tokens::CARD_GAP)
        .clip_rounded(0.0)
        .child(header)
        .child(body)
}

/// The categorized header: a pill track of All/Text/Images/Pinned chips plus
/// Clear. Files are intentionally absent while the platform copy port only
/// watches CF_UNICODETEXT and CF_DIB.
fn categories_header(state: &NotchState) -> El {
    let palette = state.palette();
    let track_height = tokens::CHIP_LABEL_HEIGHT + 2.0 * tokens::TAB_DOT_GAP;
    let mut track = row()
        .key("clipboard-categories")
        .gap(tokens::TAB_DOT_GAP)
        .padding(tokens::TAB_DOT_GAP)
        .radius(track_height / 2.0)
        .fill(palette.raised)
        .items_center();
    for (key, label, filter) in [
        ("clipboard-filter-all", "All", ClipboardFilter::All),
        ("clipboard-filter-text", "Text", ClipboardFilter::Text),
        ("clipboard-filter-images", "Images", ClipboardFilter::Images),
        ("clipboard-filter-pinned", "Pinned", ClipboardFilter::Pinned),
    ] {
        track = track.child(category_chip(
            state,
            key,
            label,
            filter,
            state.clipboard_filter == filter,
        ));
    }
    row()
        .w_full()
        .min_h(track_height)
        .items_center()
        .justify_between()
        .child(track)
        .child(clipboard_clear_button(state))
}

/// One segmented pill chip. The selected chip takes the accent tint and ink;
/// idle chips stay transparent on the raised track.
fn category_chip(
    state: &NotchState,
    key: &'static str,
    label: &'static str,
    filter: ClipboardFilter,
    selected: bool,
) -> El {
    let palette = state.palette();
    let (fill, color) = if selected {
        (
            palette.accent.alpha(tokens::CHIP_TINT_ALPHA),
            palette.accent,
        )
    } else {
        (tokens::TRANSPARENT, palette.outline_secondary)
    };
    el().key(key)
        .min_h(tokens::CHIP_LABEL_HEIGHT)
        .px(tokens::CLIPBOARD_CATEGORY_CHIP_PADDING)
        .radius(tokens::CHIP_LABEL_RADIUS)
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
        .child(text(label).font(tokens::PILL_TEXT).color(color))
}

/// One categorized clipboard row: copy, drag-out, pin and clear behaviors stay
/// the same as the list rows while the height, leading tile and meta change.
fn clipboard_category_row(state: &NotchState, index: usize, entry: &ClipboardEntry) -> El {
    // The press closure is `'static`, so it owns a clone of the write request.
    let write = match entry {
        ClipboardEntry::Text { text, .. } => ClipboardWrite::Text(text.clone()),
        ClipboardEntry::Image { dib, .. } => ClipboardWrite::Dib(dib.clone()),
    };
    let palette = state.palette();
    let id = entry.id();
    let dragging = state.clipboard_dragging == Some(id);
    row()
        .key(format!("clipboard-row-{index}"))
        .w_full()
        .min_h(tokens::CLIPBOARD_CATEGORY_ROW_HEIGHT)
        .px(tokens::CONTROL_PADDING)
        .gap(tokens::CARD_GAP)
        .radius(tokens::LIST_ROW_RADIUS)
        .fill(if dragging {
            palette.accent.alpha(tokens::CHIP_TINT_ALPHA)
        } else {
            palette.hover
        })
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .items_center()
        .role("button")
        .label_static("Copy")
        .focusable(true)
        .on_press(move |s: &mut NotchState| {
            if let Some(tx) = &s.clipboard_copy_tx {
                // A closed worker leaves the history intact; the press is inert.
                let _ = tx.send(write.clone());
            }
        })
        .drag_out(move |s: &NotchState| drag_item(s, id))
        .on_drag_start(move |s: &mut NotchState, _tx| drag_started(s, id))
        .on_drag_end(move |s: &mut NotchState, _outcome, _tx| drag_ended(s, id))
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(category_leading(state, entry, index))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(tokens::CLIPBOARD_CATEGORY_TEXT_GAP)
                .child(
                    text(preview_text(entry))
                        .key(format!("clipboard-{index}"))
                        .font(openotch_ui::rune::tok::type_::BODY)
                        .color(tokens::TEXT_PRIMARY)
                        .truncate(),
                )
                .child(
                    text(meta_text(entry))
                        .key(format!("clipboard-meta-{index}"))
                        .font(tokens::CLIPBOARD_CATEGORY_META_TEXT)
                        .color(tokens::TEXT_SECONDARY)
                        .truncate(),
                ),
        )
        .child(clipboard_pin_button(state, index, entry))
}

/// The 32 pt leading tile of a categorized row: a tonal text glyph chip, the
/// uploaded image thumbnail, or an honest missing-thumbnail fallback.
fn category_leading(state: &NotchState, entry: &ClipboardEntry, index: usize) -> El {
    let glyph = themed_glyph(state, &icons_material::CLIPBOARD, &icons::CLIPBOARD);
    match entry {
        ClipboardEntry::Text { .. } => el()
            .size(
                tokens::CLIPBOARD_CATEGORY_TILE_SIZE,
                tokens::CLIPBOARD_CATEGORY_TILE_SIZE,
            )
            .radius(tokens::CLIPBOARD_CATEGORY_TILE_RADIUS)
            .fill(tokens::ACCENT_BLUE.alpha(tokens::CHIP_TINT_ALPHA))
            .center()
            .child(icon(glyph, tokens::ICON_CHIP_GLYPH).color(tokens::ACCENT_BLUE)),
        ClipboardEntry::Image {
            thumb: Some(art), ..
        } => el()
            .key(format!("clipboard-thumb-{index}"))
            .size(
                tokens::CLIPBOARD_CATEGORY_TILE_SIZE,
                tokens::CLIPBOARD_CATEGORY_TILE_SIZE,
            )
            .radius(tokens::CLIPBOARD_CATEGORY_TILE_RADIUS)
            .clip_rounded(tokens::CLIPBOARD_CATEGORY_TILE_RADIUS)
            .child(art.el().size(
                tokens::CLIPBOARD_CATEGORY_TILE_SIZE,
                tokens::CLIPBOARD_CATEGORY_TILE_SIZE,
            )),
        ClipboardEntry::Image { thumb: None, .. } => el()
            .key(format!("clipboard-thumb-{index}"))
            .size(
                tokens::CLIPBOARD_CATEGORY_TILE_SIZE,
                tokens::CLIPBOARD_CATEGORY_TILE_SIZE,
            )
            .radius(tokens::CLIPBOARD_CATEGORY_TILE_RADIUS)
            .clip_rounded(tokens::CLIPBOARD_CATEGORY_TILE_RADIUS)
            .fill(tokens::SURFACE_HOVER)
            .center()
            .child(icon(glyph, tokens::ICON_CHIP_GLYPH).color(tokens::TEXT_FAINT)),
    }
}

/// A compact honest empty block inside the clipboard section.
///
/// It keeps a fixed minimum height instead of growing, so the combined Shelf
/// scroll content stays measurable in both empty and populated states.
fn clipboard_empty(state: &NotchState, title: &'static str, hint: &'static str) -> El {
    let palette = state.palette();
    let glyph = themed_glyph(state, &icons_material::CLIPBOARD, &icons::CLIPBOARD);
    let block = if palette.no_border {
        el().w_full()
            .min_h(tokens::SHELF_DROP_HEIGHT)
            .radius(tokens::MATERIAL_CARD_RADIUS)
            .fill(palette.raised)
            .padding(tokens::CARD_PADDING)
    } else {
        components::dashed_card()
            .w_full()
            .min_h(tokens::SHELF_DROP_HEIGHT)
    };
    block.center().child(
        row()
            .gap(tokens::CARD_GAP)
            .items_center()
            .child(components::empty_plate(glyph, tokens::ACCENT_BLUE))
            .child(
                col()
                    .gap(tokens::TAB_DOT_GAP)
                    .child(text(title).font(tokens::TITLE_TEXT).color(palette.outline))
                    .child(
                        text(hint)
                            .font(type_::BODY)
                            .color(palette.outline_secondary),
                    ),
            ),
    )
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
    let id = entry.id();
    let dragging = state.clipboard_dragging == Some(id);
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
        .fill(if dragging {
            palette.accent.alpha(tokens::CHIP_TINT_ALPHA)
        } else {
            palette.hover
        })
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
        .drag_out(move |s: &NotchState| drag_item(s, id))
        .on_drag_start(move |s: &mut NotchState, _tx| drag_started(s, id))
        .on_drag_end(move |s: &mut NotchState, _outcome, _tx| drag_ended(s, id))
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

/// The Clear chip for the clipboard section.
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// A 40-byte BITMAPINFOHEADER plus a 2 x 1 24 bpp BGR row (red, red).
    fn red_dib() -> Vec<u8> {
        let mut dib = vec![0u8; 40];
        dib[0..4].copy_from_slice(&40u32.to_le_bytes());
        dib[4..8].copy_from_slice(&2i32.to_le_bytes());
        dib[8..12].copy_from_slice(&1i32.to_le_bytes());
        dib[12..14].copy_from_slice(&1u16.to_le_bytes());
        dib[14..16].copy_from_slice(&24u16.to_le_bytes());
        dib.extend_from_slice(&[0x00, 0x00, 0xFF, 0x00, 0x00, 0xFF, 0x00, 0x00]);
        dib
    }

    #[test]
    fn text_entries_drag_as_plain_text_and_images_as_png() {
        let mut state = NotchState::default();
        state.clipboard.push(String::from("drag me"));
        let text_id = state.clipboard.recent(1).next().expect("text entry").id();
        let item = drag_item(&state, text_id).expect("text drag item");
        assert_eq!(item.plain_text(), Some("drag me"));
        assert!(item.png_data().is_none());

        let _ = state.clipboard.push_image(2, 1, Arc::from(red_dib()));
        let image = state.clipboard.recent(1).next().expect("image entry");
        let image_id = image.id();
        let png = drag_item(&state, image_id).expect("image drag item");
        let bytes = png.png_data().expect("the image drag carries PNG bytes");
        assert!(
            bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
            "the DIB is encoded as PNG for other apps"
        );
        assert!(png.plain_text().is_none());

        // An opaque fixture DIB that cannot decode still yields no drag payload.
        let _ = state
            .clipboard
            .push_image(640, 480, Arc::from(vec![0x33u8; 80]));
        let broken = state
            .clipboard
            .recent(1)
            .next()
            .expect("fixture image")
            .id();
        assert!(drag_item(&state, broken).is_none());
        assert!(drag_item(&state, 9_999).is_none());
    }

    #[test]
    fn drag_start_and_end_track_the_source_row_once() {
        let mut state = NotchState::default();
        assert_eq!(state.clipboard_dragging, None);
        drag_started(&mut state, 7);
        assert_eq!(state.clipboard_dragging, Some(7));
        drag_ended(&mut state, 8);
        assert_eq!(state.clipboard_dragging, Some(7), "a stale end is ignored");
        drag_ended(&mut state, 7);
        assert_eq!(state.clipboard_dragging, None);
    }

    #[test]
    fn category_order_puts_pinned_first_and_meta_stays_honest() {
        let mut state = NotchState::default();
        state.clipboard.push(String::from("oldest"));
        state.clipboard.push(String::from("pinned"));
        state.clipboard.push(String::from("newest"));
        let pinned_id = state
            .clipboard
            .recent(3)
            .find(|entry| entry.text() == Some("pinned"))
            .expect("pinned fixture")
            .id();
        state.clipboard.toggle_pin(pinned_id);
        let order: Vec<String> = ordered_filtered(&state, 10)
            .filter_map(|entry| entry.text().map(str::to_string))
            .collect();
        assert_eq!(order, vec!["pinned", "newest", "oldest"]);
        let texts: Vec<&ClipboardEntry> = ordered_filtered(&state, 10).collect();
        assert_eq!(preview_text(texts[0]), "pinned");
        assert_eq!(meta_text(texts[0]), "Text");

        let _ = state
            .clipboard
            .push_image(640, 480, Arc::from(vec![0x33u8; 80]));
        let image = state.clipboard.recent(1).next().expect("image fixture");
        assert_eq!(preview_text(image), "Image");
        assert_eq!(meta_text(image), "640 x 480");
    }
}
