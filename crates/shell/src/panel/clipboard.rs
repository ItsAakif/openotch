//! The clipboard history section embedded in the Shelf panel: filter chips,
//! rows, pin buttons and the copy target.
//!
//! The section owns no viewport of its own; it renders inside the Shelf's
//! shared scroll region so files and clipboard history scroll together.

use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{DragItem, El, TextStyle, col, el, icon, row, text};
use openotch_ui::{icons, icons_ios, icons_material, ios_tokens, tokens};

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

/// Corner radius of a clipboard glass card (16 pt).
pub(super) const CARD_RADIUS: f32 = 16.0;
/// Corner radius of an image thumbnail inside a card (12 pt).
pub(super) const CARD_THUMB_RADIUS: f32 = 12.0;
/// Height of an image card's rounded thumbnail strip.
const CARD_THUMB_HEIGHT: f32 = 28.0;
/// Horizontal padding inside a card.
const CARD_PADDING_X: f32 = 8.0;
/// Vertical padding inside a card.
const CARD_PADDING_Y: f32 = 3.0;
/// Gap between the badge row, thumbnail and dimension pill.
const CARD_GAP_INNER: f32 = 2.0;
/// Height of the segmented filter track.
const TRACK_HEIGHT: f32 = 26.0;
/// Height of one filter chip inside the track.
const TRACK_CHIP_HEIGHT: f32 = 22.0;
/// Height of a kind badge pill.
const BADGE_HEIGHT: f32 = 16.0;
/// Horizontal padding of a kind badge pill.
const BADGE_PADDING: f32 = 6.0;
/// Glyph size inside a kind badge pill.
const BADGE_GLYPH: f32 = 11.0;
/// Gap between a badge glyph and its label.
const BADGE_GAP: f32 = 4.0;
/// Height of the dimensions pill.
const DIM_HEIGHT: f32 = 18.0;
/// Horizontal padding of the dimensions pill.
const DIM_PADDING: f32 = 8.0;
/// Size of the small grid button beside Clear.
const GRID_BUTTON_SIZE: f32 = 24.0;
/// Kind badge label style (11 pt semibold).
const BADGE_TEXT: TextStyle = TextStyle::new(11.0, 600.0);
/// Preview text of a text clip (13 pt semibold).
const PREVIEW_TEXT: TextStyle = TextStyle::new(13.0, 600.0);
/// Dimensions pill text (11 pt medium, mono for stable digits).
const DIM_TEXT: TextStyle = TextStyle::new(11.0, 500.0).mono();
/// Gap between the empty block glyph, title and hint.
const EMPTY_COPY_GAP: f32 = 4.0;

/// The clipboard history section: the segmented filter track plus Clear, then
/// the matching entries as glass clip cards or a compact honest empty block.
///
/// The refined card view applies to every theme. iOS keeps its neutral bone
/// selection and a dashed glass empty card; Material keeps its no-border
/// containers. Pinned entries sort first only in the gated categories view;
/// the default view keeps the plain newest-first order.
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
    let header = clipboard_header(state);
    let (rows, matched) = if state.extras.clipboard_categories {
        card_list(state, ordered_filtered(state, CLIPBOARD_ROWS))
    } else {
        card_list(
            state,
            state
                .clipboard
                .filtered(state.clipboard_filter, CLIPBOARD_ROWS),
        )
    };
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

/// The card list for one set of matching entries, inset to the section edge.
fn card_list<'a>(
    state: &NotchState,
    entries: impl Iterator<Item = &'a ClipboardEntry>,
) -> (El, bool) {
    let mut rows = col()
        .gap(tokens::LIST_ROW_GAP)
        .w_full()
        .px(tokens::LIST_ROW_INSET);
    let mut matched = false;
    for (index, entry) in entries.enumerate() {
        matched = true;
        rows = rows.child(clipboard_card(state, index, entry));
    }
    (rows, matched)
}

/// The clipboard header: a raised segmented track of All, Text, Images and
/// Snippets chips on the left, then Clear and the small grid button on the right.
fn clipboard_header(state: &NotchState) -> El {
    let palette = state.palette();
    let track_fill = if palette.no_border {
        palette.raised
    } else {
        ios_tokens::IOS_TRACK_FILL
    };
    let mut track = row()
        .key("clipboard-categories")
        .gap(2.0)
        .padding(2.0)
        .radius(TRACK_HEIGHT / 2.0)
        .fill(track_fill)
        .items_center();
    for (key, label, filter) in [
        ("clipboard-filter-all", "All", ClipboardFilter::All),
        ("clipboard-filter-text", "Text", ClipboardFilter::Text),
        ("clipboard-filter-images", "Images", ClipboardFilter::Images),
        // Pinned keeps the saved clips worth keeping on iOS; Material keeps its
        // existing Snippets label.
        (
            "clipboard-filter-pinned",
            if palette.no_border {
                "Snippets"
            } else {
                "Pinned"
            },
            ClipboardFilter::Pinned,
        ),
    ] {
        track = track.child(filter_chip(
            state,
            key,
            label,
            filter,
            state.clipboard_filter == filter,
        ));
    }
    row()
        .w_full()
        .min_h(TRACK_HEIGHT)
        .items_center()
        .justify_between()
        .child(track)
        .child(
            row()
                .gap(tokens::CHIP_LABEL_GAP)
                .items_center()
                .child(clipboard_clear_button(state))
                .child(clipboard_grid_button(state)),
        )
}

/// One segmented pill chip. The selected chip is the white/raised bone fill
/// with ink text; idle chips stay transparent on the raised track.
fn filter_chip(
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
        (tokens::TRANSPARENT, palette.outline_secondary)
    };
    el().key(key)
        .min_h(TRACK_CHIP_HEIGHT)
        .px(tokens::CLIPBOARD_CATEGORY_CHIP_PADDING)
        .radius(TRACK_CHIP_HEIGHT / 2.0)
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

/// One clipboard clip card: a glass rounded card with a badge row, then the
/// image thumbnail and dimension pill or the text preview.
///
/// Copy on press, drag-out, pin and Clear keep the same keys and actions as the
/// old rows: `clipboard-row-{index}`, `clipboard-{index}`, `clipboard-thumb-{index}`,
/// `clipboard-meta-{index}` and `clipboard-pin-{index}`.
fn clipboard_card(state: &NotchState, index: usize, entry: &ClipboardEntry) -> El {
    // The press closure is `'static`, so it owns a clone of the write request.
    let write = match entry {
        ClipboardEntry::Text { text, .. } => ClipboardWrite::Text(text.clone()),
        ClipboardEntry::Image { dib, .. } => ClipboardWrite::Dib(dib.clone()),
    };
    let palette = state.palette();
    let id = entry.id();
    let dragging = state.clipboard_dragging == Some(id);
    let radius = if palette.no_border {
        tokens::MATERIAL_CARD_RADIUS
    } else {
        ios_tokens::IOS_CLIPBOARD_RADIUS
    };
    let (padding_x, padding_y) = if palette.no_border {
        (CARD_PADDING_X, CARD_PADDING_Y)
    } else {
        (
            ios_tokens::IOS_CLIPBOARD_PADDING_X,
            ios_tokens::IOS_CLIPBOARD_PADDING_Y,
        )
    };
    let card = col()
        .key(format!("clipboard-row-{index}"))
        .w_full()
        .px(padding_x)
        .py(padding_y)
        .gap(CARD_GAP_INNER)
        .radius(radius)
        .fill(if dragging {
            palette.accent.alpha(tokens::CHIP_TINT_ALPHA)
        } else {
            palette.hover
        })
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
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
        .press_scale(tokens::PRESS_SCALE);
    let card = if palette.no_border {
        card
    } else {
        card.border(tokens::CARD_BORDER_WIDTH, ios_tokens::IOS_CARD_RIM)
    };
    match entry {
        ClipboardEntry::Image {
            width,
            height,
            thumb,
            ..
        } => card
            .child(card_top_row(state, index, entry, true))
            .child(image_thumb(state, index, thumb.as_ref()))
            .child(dim_pill(state, index, *width, *height)),
        ClipboardEntry::Text {
            text: entry_text, ..
        } => card.child(card_top_row(state, index, entry, false)).child(
            text(entry_text.clone())
                .key(format!("clipboard-{index}"))
                .w_full()
                .font(PREVIEW_TEXT)
                .color(palette.outline)
                .truncate(),
        ),
    }
}

/// The top row of a clip card: a kind badge on the left and the pin on the
/// right. An image gets the green `Image` badge; text gets the accent `Text`
/// badge. No time is shown because clipboard entries carry no timestamp.
fn card_top_row(state: &NotchState, index: usize, entry: &ClipboardEntry, image: bool) -> El {
    let palette = state.palette();
    let (fill, ink, glyph, label) = if image {
        (
            tokens::ACCENT_GREEN.alpha(tokens::CHIP_TINT_ALPHA),
            tokens::ACCENT_GREEN,
            themed_glyph(state, &icons_material::CAMERA, &icons_ios::CAMERA_ICON),
            String::from("Image"),
        )
    } else {
        (
            palette.accent.alpha(tokens::CHIP_TINT_ALPHA),
            palette.accent,
            themed_glyph(state, &icons_material::CLIPBOARD, &icons::CLIPBOARD),
            meta_text(entry),
        )
    };
    let label_key = if image {
        format!("clipboard-{index}")
    } else {
        format!("clipboard-meta-{index}")
    };
    let badge = row()
        .h(BADGE_HEIGHT)
        .px(BADGE_PADDING)
        .gap(BADGE_GAP)
        .radius(BADGE_HEIGHT / 2.0)
        .fill(fill)
        .items_center()
        .child(icon(glyph, BADGE_GLYPH).color(ink))
        .child(text(label).key(label_key).font(BADGE_TEXT).color(ink));
    row()
        .w_full()
        .items_center()
        .justify_between()
        .child(badge)
        .child(clipboard_pin_button(state, index, entry))
}

/// The rounded, cover-cropped image thumbnail, or an honest neutral fallback.
fn image_thumb(state: &NotchState, index: usize, thumb: Option<&openotch_ui::art::Artwork>) -> El {
    let palette = state.palette();
    let frame = el()
        .key(format!("clipboard-thumb-{index}"))
        .w_full()
        .h(CARD_THUMB_HEIGHT)
        .radius(CARD_THUMB_RADIUS)
        .clip_rounded(CARD_THUMB_RADIUS);
    match thumb {
        Some(art) => frame.child(art.el().w_full().h_full()),
        None => frame.fill(palette.raised).center().child(
            icon(
                themed_glyph(state, &icons_material::CLIPBOARD, &icons::CLIPBOARD),
                tokens::ICON_CHIP_GLYPH,
            )
            .color(palette.outline_faint),
        ),
    }
}

/// The dark dimensions pill under an image thumbnail, e.g. `1022 x 355`.
fn dim_pill(state: &NotchState, index: usize, width: u32, height: u32) -> El {
    let palette = state.palette();
    row().w_full().items_center().child(
        row()
            .h(DIM_HEIGHT)
            .px(DIM_PADDING)
            .radius(DIM_HEIGHT / 2.0)
            .fill(palette.surface)
            .items_center()
            .child(
                text(format!("{width} x {height}"))
                    .key(format!("clipboard-meta-{index}"))
                    .font(DIM_TEXT)
                    .color(palette.outline_secondary),
            ),
    )
}

/// A compact honest empty block inside the clipboard section: a neutral
/// clipboard glyph over the title and hint, on a glass dashed card.
fn clipboard_empty(state: &NotchState, title: &'static str, hint: &'static str) -> El {
    let palette = state.palette();
    let glyph = themed_glyph(state, &icons_material::CLIPBOARD, &icons::CLIPBOARD);
    let radius = if palette.no_border {
        tokens::MATERIAL_CARD_RADIUS
    } else {
        ios_tokens::IOS_CLIPBOARD_RADIUS
    };
    let fill = if palette.no_border {
        palette.raised
    } else {
        palette.hover
    };
    let mut block = el()
        .w_full()
        .min_h(tokens::SHELF_DROP_HEIGHT)
        .radius(radius)
        .fill(fill);
    if !palette.no_border {
        block = block
            .border(tokens::CARD_BORDER_WIDTH, ios_tokens::IOS_DASH_RIM)
            .border_dash(tokens::DASH_ON, tokens::DASH_OFF);
    }
    block.center().child(
        col()
            .items_center()
            .justify_center()
            .gap(EMPTY_COPY_GAP)
            .child(icon(glyph, tokens::ICON_CHIP_GLYPH).color(palette.outline_secondary))
            .child(
                text(title)
                    .font(tokens::CARD_TITLE_TEXT)
                    .color(palette.outline),
            )
            .child(
                text(hint)
                    .font(tokens::CLIPBOARD_CATEGORY_META_TEXT)
                    .color(palette.outline_secondary),
            ),
    )
}

/// The small pin button at the right of a card's badge row: an accent-tinted
/// filled pin when pinned, a muted outline when not. It toggles by stable id,
/// so a newer copy never makes it hit the wrong entry.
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
    row()
        .key("clipboard-clear")
        .min_h(tokens::CHIP_LABEL_HEIGHT)
        .px(tokens::CLIPBOARD_CATEGORY_CHIP_PADDING)
        .radius(tokens::CHIP_LABEL_RADIUS)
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

/// The small grid icon button beside Clear: the reference's compact clear-all
/// affordance, with the same honest action and an accessible name.
fn clipboard_grid_button(state: &NotchState) -> El {
    let palette = state.palette();
    el().key("clipboard-clear-icon")
        .size(GRID_BUTTON_SIZE, GRID_BUTTON_SIZE)
        .radius(GRID_BUTTON_SIZE / 2.0)
        .fill(palette.hover)
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
        .role("button")
        .label_static("Clear clipboard")
        .focusable(true)
        .on_press(|s: &mut NotchState| s.clipboard.clear())
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(
            icon(&icons_material::GRID, tokens::CHIP_LABEL_GLYPH).color(palette.outline_secondary),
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
