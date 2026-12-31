//! The long-form Haze tabs: Quick links, Notifications, the merged Shelf
//! (Files and Clipboard) and Calls.
//!
//! Each tab fills the same 4 x 2 bento band as the simple tabs and keeps the
//! actions of the other skins: copy and pin, add links, the clock-times switch,
//! the local mic test and the honest missing-port rows.

use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{
    Align, DragItem, El, Key, ScrollSpec, col, el, icon, row, text, text_input,
};
use openotch_ui::{components, haze_tokens, icons_haze, tokens};

use openotch_platform::clipboard::ClipboardWrite;

use crate::clipboard::{ClipboardEntry, ClipboardFilter};
use crate::notch::{NotchState, PanelTab, ShelfSection};

use super::haze::{bento, empty, glass_tab};

/// Maximum clipboard rows shown in the Haze bento tile.
const CLIPBOARD_ROWS: usize = 3;

/// The content of one long-form Haze tab.
pub(super) fn content(state: &NotchState, panel: PanelTab) -> El {
    match panel {
        PanelTab::Links => links(state),
        PanelTab::Notifications => notifications(state),
        PanelTab::Shelf => shelf(state),
        PanelTab::Calls => calls(state),
        // The simple tabs never route here.
        _ => empty(state, &icons_haze::MORE, "Unavailable", ""),
    }
}

/// The Shelf tab: the Files section or the Clipboard section, selected by the
/// shared Files/Clipboard segment row.
fn shelf(state: &NotchState) -> El {
    match state.shelf_section {
        ShelfSection::Files => shelf_files(state),
        ShelfSection::Clipboard => clipboard(state),
    }
}

/// The Shelf's Files section: the shared glass header, the dashed drop card or
/// the dropped-file list inside the neutral glass tab.
fn shelf_files(state: &NotchState) -> El {
    let accent = state.palette().accent;
    if state.shelf_files.is_empty() {
        let hovered = state.shelf_hover;
        let drop = el()
            .key("shelf-drop")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .radius(super::shelf::GLASS_CARD_RADIUS)
            .fill(if hovered {
                accent.alpha(0.18)
            } else {
                haze_tokens::GLASS_CARD
            })
            .border(tokens::CARD_BORDER_WIDTH, tokens::DASH_BORDER)
            .border_dash(tokens::DASH_ON, tokens::DASH_OFF)
            .center()
            .child(
                col()
                    .items_center()
                    .justify_center()
                    .gap(tokens::CARD_GAP)
                    .child(
                        el().size(tokens::ICON_CHIP_SIZE, tokens::ICON_CHIP_SIZE)
                            .radius(tokens::ICON_CHIP_SIZE / 2.0)
                            .fill(haze_tokens::GLASS_CARD_STRONG)
                            .center()
                            .child(
                                icon(&icons_haze::FOLDER, tokens::ICON_CHIP_GLYPH).color(accent),
                            ),
                    )
                    .child(
                        text("Drop files here")
                            .font(haze_tokens::TITLE_TEXT)
                            .color(haze_tokens::TEXT_PRIMARY),
                    )
                    .child(
                        text("They wait here until you need them")
                            .font(haze_tokens::CAPTION_TEXT)
                            .color(haze_tokens::TEXT_SECONDARY),
                    )
                    .child(
                        text("Send to phone unavailable")
                            .font(haze_tokens::CAPTION_TEXT)
                            .color(haze_tokens::TEXT_MUTED),
                    ),
            );
        return col()
            .key("haze-shelf")
            .w_full()
            .h_full()
            .gap(tokens::CARD_GAP)
            .child(super::shelf::section_row(state))
            .child(super::shelf::shelf_header(state, true))
            .child(super::shelf::drop_target(drop));
    }
    let list = if state.extras.shelf_tiles {
        col()
            .w_full()
            .min_h(0.0)
            .gap(tokens::LIST_ROW_GAP)
            .child(super::shelf::tile_row(state))
    } else {
        let mut list = col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(tokens::LIST_ROW_GAP)
            .scroll(ScrollSpec::default());
        for index in 0..state.shelf_files.len() {
            list = list.child(shelf_row(state, index));
        }
        list
    };
    let hovered = state.shelf_hover;
    let zone = el()
        .key("shelf-drop-list")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .radius(super::shelf::GLASS_CARD_RADIUS)
        .clip_rounded(super::shelf::GLASS_CARD_RADIUS)
        .fill(if hovered {
            accent.alpha(0.18)
        } else {
            haze_tokens::GLASS_CARD
        })
        .border(tokens::CARD_BORDER_WIDTH, haze_tokens::HAIRLINE)
        .padding(tokens::CARD_PADDING)
        .child(list);
    col()
        .key("haze-shelf-list")
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(tokens::CARD_GAP)
        .child(super::shelf::section_row(state))
        .child(super::shelf::shelf_header(state, false))
        .child(super::shelf::drop_target(zone))
}

/// One compact Shelf file row: glyph, name and size, Reveal and Remove.
fn shelf_row(state: &NotchState, index: usize) -> El {
    let accent = state.palette().accent;
    let Some(path) = state.shelf_files.get(index) else {
        return el();
    };
    let name = super::shelf::display_name(path);
    // The drag closure is `'static`, so it owns the path instead of borrowing state.
    let drag_path = path.clone();
    let dragging = state.shelf_dragging == Some(index);
    let size = state
        .shelf_sizes
        .get(index)
        .copied()
        .map_or_else(|| String::from("File"), super::shelf::format_file_size);
    row()
        .key(format!("shelf-file-{index}"))
        .w_full()
        .min_h(tokens::CONTROL_HEIGHT)
        .px(tokens::CARD_PADDING)
        .gap(tokens::CARD_GAP)
        .radius(super::shelf::GLASS_ROW_RADIUS)
        .fill(if dragging {
            accent.alpha(0.18)
        } else {
            haze_tokens::GLASS_ROW
        })
        .hover(haze_tokens::GLASS_ROW_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .items_center()
        .role("button")
        .label(format!("Open {name}"))
        .focusable(true)
        .on_press_tx(move |state: &mut NotchState, tx| {
            super::shelf::open_file(state, index, tx);
        })
        .drag_out(move |_state: &NotchState| Some(DragItem::new().file(drag_path.clone())))
        .on_drag_start(move |s: &mut NotchState, _tx| shelf_drag_started(s, index))
        .on_drag_end(move |s: &mut NotchState, _outcome, _tx| shelf_drag_ended(s, index))
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(
            el().size(tokens::SMALL_CHIP_SIZE, tokens::SMALL_CHIP_SIZE)
                .radius(haze_tokens::ROW_RADIUS)
                .fill(haze_tokens::GLASS_CARD_STRONG)
                .center()
                .child(icon(&icons_haze::FILES, 14.0).color(accent)),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(
                    text(name)
                        .key(format!("shelf-name-{index}"))
                        .font(haze_tokens::TITLE_TEXT)
                        .color(haze_tokens::TEXT_PRIMARY)
                        .truncate(),
                )
                .child(
                    text(size)
                        .key(format!("shelf-size-{index}"))
                        .font(haze_tokens::CAPTION_TEXT)
                        .color(haze_tokens::TEXT_SECONDARY),
                ),
        )
        .child(shelf_action(
            state,
            "shelf-reveal",
            index,
            "Reveal",
            "Reveal in Explorer",
            true,
        ))
        .child(shelf_action(
            state,
            "shelf-remove",
            index,
            "Remove",
            "Remove from Shelf",
            false,
        ))
}

/// Mark the Shelf file row at `index` as the active drag source.
fn shelf_drag_started(state: &mut NotchState, index: usize) {
    state.shelf_dragging = Some(index);
}

/// Clear the drag source marker once its session ends.
fn shelf_drag_ended(state: &mut NotchState, index: usize) {
    if state.shelf_dragging == Some(index) {
        state.shelf_dragging = None;
    }
}

/// One compact Shelf action chip; `reveal` selects the Explorer reveal path.
fn shelf_action(
    state: &NotchState,
    key: &'static str,
    index: usize,
    label: &'static str,
    accessible: &'static str,
    reveal: bool,
) -> El {
    let _ = state;
    el().key(format!("{key}-{index}"))
        .h(tokens::HAZE_CHIP_HEIGHT)
        .px(tokens::CARD_PADDING)
        .radius(haze_tokens::ROW_RADIUS)
        .fill(haze_tokens::GLASS_CARD_STRONG)
        .hover(haze_tokens::GLASS_TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
        .role("button")
        .label_static(accessible)
        .focusable(true)
        .on_press_tx(move |state: &mut NotchState, tx| {
            if reveal {
                super::shelf::reveal_file(state, index, tx);
            } else {
                // A stale index removes nothing; the visible list is the result.
                let _ = state.remove_shelf_file(index);
            }
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(
            text(label)
                .font(haze_tokens::CAPTION_TEXT)
                .color(haze_tokens::TEXT_SECONDARY),
        )
}

/// The Shelf's Clipboard section: the Files/Clipboard segment row, the filter
/// chips and Clear, and up to three compact copy rows in the glass card.
fn clipboard(state: &NotchState) -> El {
    if state.clipboard.is_empty() {
        return glass_tab(state, "haze-clipboard")
            .radius(super::clipboard::CARD_RADIUS)
            .padding(tokens::CARD_PADDING)
            .gap(tokens::CARD_GAP)
            .child(super::shelf::section_row(state))
            .child(inline_empty(
                state,
                &icons_haze::CLIPBOARD,
                "Nothing copied yet",
                "Copy text in any app",
            ));
    }
    let mut filters = row().gap(tokens::TAB_DOT_GAP).items_center();
    for (key, label, filter) in [
        ("clipboard-filter-all", "All", ClipboardFilter::All),
        ("clipboard-filter-text", "Text", ClipboardFilter::Text),
        ("clipboard-filter-images", "Images", ClipboardFilter::Images),
        ("clipboard-filter-pinned", "Pinned", ClipboardFilter::Pinned),
    ] {
        filters = filters.child(filter_chip(
            state,
            key,
            label,
            filter,
            state.clipboard_filter == filter,
        ));
    }
    let header = row()
        .w_full()
        .h(tokens::HAZE_CHIP_HEIGHT)
        .items_center()
        .justify_between()
        .child(filters)
        .child(
            text_chip(state, "clipboard-clear", "Clear", false)
                .on_press(|s: &mut NotchState| s.clipboard.clear()),
        );
    let mut list = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::LIST_ROW_GAP)
        .scroll(ScrollSpec::default());
    let mut matched = false;
    if state.extras.clipboard_categories {
        for (index, entry) in super::clipboard::ordered_filtered(state, CLIPBOARD_ROWS).enumerate()
        {
            matched = true;
            list = list.child(clipboard_row(state, index, entry));
        }
    } else {
        for (index, entry) in state
            .clipboard
            .filtered(state.clipboard_filter, CLIPBOARD_ROWS)
            .enumerate()
        {
            matched = true;
            list = list.child(clipboard_row(state, index, entry));
        }
    }
    let body = if matched {
        list
    } else {
        inline_empty(
            state,
            &icons_haze::CLIPBOARD,
            "Nothing in this filter",
            "Try another filter",
        )
    };
    glass_tab(state, "haze-clipboard")
        .radius(super::clipboard::CARD_RADIUS)
        .padding(tokens::CARD_PADDING)
        .gap(tokens::CARD_GAP)
        .child(super::shelf::section_row(state))
        .child(header)
        .child(body)
}

/// A compact filter chip inside the Clipboard card.
fn filter_chip(
    state: &NotchState,
    key: &'static str,
    label: &'static str,
    filter: ClipboardFilter,
    selected: bool,
) -> El {
    let accent = state.palette().accent;
    let (fill, color) = if selected && state.extras.clipboard_categories {
        (accent.alpha(0.20), accent)
    } else if selected {
        (accent, openotch_ui::tokens::PILL_INK)
    } else {
        (tokens::TRANSPARENT, haze_tokens::TEXT_SECONDARY)
    };
    el().key(key)
        .h(tokens::HAZE_CHIP_HEIGHT)
        .px(tokens::CARD_PADDING)
        .radius(haze_tokens::ROW_RADIUS)
        .fill(fill)
        .hover(haze_tokens::GLASS_ROW_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
        .role("button")
        .label_static(label)
        .checked(selected)
        .focusable(true)
        .on_press(move |s: &mut NotchState| s.clipboard_filter = filter)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(text(label).font(haze_tokens::CAPTION_TEXT).color(color))
}

/// A small text chip used by Clear and the editor.
fn text_chip(state: &NotchState, key: &'static str, label: &'static str, primary: bool) -> El {
    let accent = state.palette().accent;
    let (fill, color) = if primary {
        (accent, openotch_ui::tokens::PILL_INK)
    } else {
        (haze_tokens::GLASS_CARD_STRONG, haze_tokens::TEXT_SECONDARY)
    };
    el().key(key)
        .h(tokens::HAZE_CHIP_HEIGHT)
        .px(tokens::CARD_PADDING)
        .radius(haze_tokens::ROW_RADIUS)
        .fill(fill)
        .hover(haze_tokens::GLASS_TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
        .role("button")
        .label_static(label)
        .focusable(true)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(text(label).font(haze_tokens::CAPTION_TEXT).color(color))
}

/// One compact clipboard row: a leading glyph or thumbnail, one line of text,
/// and the pin button. Pressing the row copies its payload.
fn clipboard_row(state: &NotchState, index: usize, entry: &ClipboardEntry) -> El {
    let accent = state.palette().accent;
    let write = match entry {
        ClipboardEntry::Text { text, .. } => ClipboardWrite::Text(text.clone()),
        ClipboardEntry::Image { dib, .. } => ClipboardWrite::Dib(dib.clone()),
    };
    let id = entry.id();
    let dragging = state.clipboard_dragging == Some(id);
    row()
        .key(format!("clipboard-row-{index}"))
        .w_full()
        .min_h(if state.extras.clipboard_categories {
            tokens::CLIPBOARD_CATEGORY_ROW_HEIGHT
        } else {
            tokens::CONTROL_HEIGHT
        })
        .px(tokens::CARD_PADDING)
        .gap(tokens::CARD_GAP)
        .radius(haze_tokens::ROW_RADIUS)
        .fill(if dragging {
            accent.alpha(0.18)
        } else {
            haze_tokens::GLASS_ROW
        })
        .hover(haze_tokens::GLASS_ROW_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .items_center()
        .role("button")
        .label_static("Copy")
        .focusable(true)
        .on_press(move |s: &mut NotchState| {
            if let Some(tx) = &s.clipboard_copy_tx {
                let _ = tx.send(write.clone());
            }
        })
        .drag_out(move |s: &NotchState| super::clipboard::drag_item(s, id))
        .on_drag_start(move |s: &mut NotchState, _tx| super::clipboard::drag_started(s, id))
        .on_drag_end(move |s: &mut NotchState, _outcome, _tx| {
            super::clipboard::drag_ended(s, id);
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(clipboard_leading(state, entry, index))
        .child(clipboard_label(state, entry, index))
        .child(clipboard_pin(state, index, entry))
}

/// The leading glyph or 24 pt thumbnail of a clipboard row.
fn clipboard_leading(state: &NotchState, entry: &ClipboardEntry, index: usize) -> El {
    let accent = state.palette().accent;
    if state.extras.clipboard_categories {
        let size = tokens::CLIPBOARD_CATEGORY_TILE_SIZE;
        let radius = super::clipboard::CARD_THUMB_RADIUS;
        return match entry {
            ClipboardEntry::Text { .. } => el()
                .size(size, size)
                .radius(radius)
                .fill(accent.alpha(0.16))
                .center()
                .child(icon(&icons_haze::CLIPBOARD, tokens::ICON_CHIP_GLYPH).color(accent)),
            ClipboardEntry::Image {
                thumb: Some(art), ..
            } => el()
                .key(format!("clipboard-thumb-{index}"))
                .size(size, size)
                .radius(radius)
                .clip_rounded(radius)
                .child(art.el().size(size, size)),
            ClipboardEntry::Image { thumb: None, .. } => el()
                .key(format!("clipboard-thumb-{index}"))
                .size(size, size)
                .radius(radius)
                .fill(haze_tokens::GLASS_CARD_STRONG)
                .center()
                .child(
                    icon(&icons_haze::CLIPBOARD, tokens::ICON_CHIP_GLYPH)
                        .color(haze_tokens::TEXT_MUTED),
                ),
        };
    }
    match entry {
        ClipboardEntry::Text { .. } => {
            icon(&icons_haze::CLIPBOARD, tokens::HAZE_TILE_GLYPH).color(accent)
        }
        ClipboardEntry::Image {
            thumb: Some(art), ..
        } => el()
            .key(format!("clipboard-thumb-{index}"))
            .size(tokens::SMALL_CHIP_SIZE, tokens::SMALL_CHIP_SIZE)
            .radius(haze_tokens::ROW_RADIUS)
            .clip_rounded(haze_tokens::ROW_RADIUS)
            .child(
                art.el()
                    .size(tokens::SMALL_CHIP_SIZE, tokens::SMALL_CHIP_SIZE),
            ),
        ClipboardEntry::Image { thumb: None, .. } => el()
            .key(format!("clipboard-thumb-{index}"))
            .size(tokens::SMALL_CHIP_SIZE, tokens::SMALL_CHIP_SIZE)
            .radius(haze_tokens::ROW_RADIUS)
            .fill(haze_tokens::GLASS_CARD_STRONG)
            .center()
            .child(
                icon(&icons_haze::CLIPBOARD, tokens::HAZE_NAV_GLYPH).color(haze_tokens::TEXT_MUTED),
            ),
    }
}

/// The one-line title of a clipboard row.
fn clipboard_label(state: &NotchState, entry: &ClipboardEntry, index: usize) -> El {
    if state.extras.clipboard_categories {
        return col()
            .grow(1.0)
            .min_w(0.0)
            .gap(tokens::CLIPBOARD_CATEGORY_TEXT_GAP)
            .child(
                text(super::clipboard::preview_text(entry))
                    .key(format!("clipboard-{index}"))
                    .font(haze_tokens::CAPTION_TEXT)
                    .color(haze_tokens::TEXT_PRIMARY)
                    .truncate(),
            )
            .child(
                text(super::clipboard::meta_text(entry))
                    .key(format!("clipboard-meta-{index}"))
                    .font(tokens::CLIPBOARD_CATEGORY_META_TEXT)
                    .color(haze_tokens::TEXT_SECONDARY)
                    .truncate(),
            );
    }
    match entry {
        ClipboardEntry::Text {
            text: entry_text, ..
        } => text(entry_text.clone())
            .key(format!("clipboard-{index}"))
            .grow(1.0)
            .min_w(0.0)
            .font(haze_tokens::CAPTION_TEXT)
            .color(haze_tokens::TEXT_PRIMARY)
            .truncate(),
        ClipboardEntry::Image { width, height, .. } => text(format!("Image {width} x {height}"))
            .key(format!("clipboard-{index}"))
            .grow(1.0)
            .min_w(0.0)
            .font(haze_tokens::CAPTION_TEXT)
            .color(haze_tokens::TEXT_PRIMARY)
            .truncate(),
    }
}

/// The small pin toggle at the right of a row.
fn clipboard_pin(state: &NotchState, index: usize, entry: &ClipboardEntry) -> El {
    let accent = state.palette().accent;
    let pinned = entry.is_pinned();
    let id = entry.id();
    let (fill, color) = if pinned {
        (accent.alpha(0.18), accent)
    } else {
        (tokens::TRANSPARENT, haze_tokens::TEXT_SECONDARY)
    };
    el().key(format!("clipboard-pin-{index}"))
        .size(tokens::SMALL_CHIP_SIZE, tokens::SMALL_CHIP_SIZE)
        .radius(haze_tokens::ROW_RADIUS)
        .fill(fill)
        .hover(haze_tokens::GLASS_ROW_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
        .role("button")
        .label_static(if pinned { "Unpin" } else { "Pin" })
        .checked(pinned)
        .focusable(true)
        .on_press(move |s: &mut NotchState| s.clipboard.toggle_pin(id))
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(icon(&icons_haze::PIN, tokens::HAZE_NAV_GLYPH).color(color))
}

/// A compact empty state inside a glass tab.
fn inline_empty(
    state: &NotchState,
    glyph: &'static openotch_ui::rune::Icon,
    title: &'static str,
    hint: &'static str,
) -> El {
    let _ = state;
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .items_center()
        .justify_center()
        .gap(tokens::TAB_DOT_GAP)
        .child(icon(glyph, 24.0).color(haze_tokens::TEXT_MUTED))
        .child(
            text(title)
                .font(haze_tokens::TITLE_TEXT)
                .color(haze_tokens::TEXT_PRIMARY),
        )
        .child(
            text(hint)
                .font(haze_tokens::CAPTION_TEXT)
                .color(haze_tokens::TEXT_SECONDARY),
        )
}

/// The Quick links tab: every saved page in a scrollable list, or the inline
/// address editor.
fn links(state: &NotchState) -> El {
    let accent = state.palette().accent;
    if state.links.editing {
        return link_editor(state);
    }
    if state.links.links.is_empty() {
        // Borderless empty state: the glyph badge, title and hint sit directly
        // on the one glass sheet with no rounded card behind them.
        return col()
            .key("haze-links-empty")
            .w_full()
            .h_full()
            .center()
            .child(
                col()
                    .items_center()
                    .justify_center()
                    .gap(tokens::CARD_GAP)
                    .child(
                        el().size(tokens::EMPTY_PLATE_SIZE, tokens::EMPTY_PLATE_SIZE)
                            .radius(tokens::EMPTY_PLATE_SIZE / 2.0)
                            .fill(haze_tokens::GLASS_CARD_STRONG)
                            .center()
                            .child(
                                icon(&icons_haze::PLUS, tokens::EMPTY_PLATE_GLYPH).color(accent),
                            ),
                    )
                    .child(
                        text("No saved pages")
                            .font(haze_tokens::TITLE_TEXT)
                            .color(haze_tokens::TEXT_PRIMARY),
                    )
                    .child(
                        text("Add a site to keep it close")
                            .font(haze_tokens::CAPTION_TEXT)
                            .color(haze_tokens::TEXT_SECONDARY),
                    )
                    .child(
                        text_chip(state, "links-add", "Add a site", false).on_press_tx(
                            |s: &mut NotchState, tx| {
                                s.links.begin();
                                tx.focus_when_shown("links-input", true);
                            },
                        ),
                    ),
            );
    }
    let header = row()
        .w_full()
        .h(tokens::HAZE_CHIP_HEIGHT)
        .items_center()
        .justify_between()
        .child(
            text(format!("{} SAVED", state.links.links.len()))
                .font(haze_tokens::CAPTION_TEXT)
                .color(haze_tokens::TEXT_MUTED),
        )
        .child(text_chip(state, "links-add", "Add", false).on_press_tx(
            |s: &mut NotchState, tx| {
                s.links.begin();
                tx.focus_when_shown("links-input", true);
            },
        ));
    let mut list = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::LIST_ROW_GAP)
        .scroll(ScrollSpec::default());
    for (index, link) in state.links.links.iter().enumerate() {
        list = list.child(link_row(state, index, link));
    }
    glass_tab(state, "haze-links")
        .padding(tokens::CARD_PADDING)
        .gap(tokens::CARD_GAP)
        .child(header)
        .child(list)
}

/// One compact saved-page row: mark, title and address, then Remove.
///
/// Pressing the row opens the validated address in the system browser.
fn link_row(state: &NotchState, index: usize, link: &crate::panel::links::QuickLink) -> El {
    let _ = state;
    let tint = link_tint(index);
    row()
        .key(format!("link-card-{index}"))
        .w_full()
        .min_h(tokens::CONTROL_HEIGHT)
        .px(tokens::CARD_PADDING)
        .gap(tokens::CARD_GAP)
        .radius(haze_tokens::ROW_RADIUS)
        .fill(haze_tokens::GLASS_ROW)
        .hover(haze_tokens::GLASS_ROW_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .items_center()
        .role("button")
        .label(format!("Open {}", link.title))
        .focusable(true)
        .on_press_tx(move |s: &mut NotchState, tx| {
            if let Some(link) = s.links.links.get(index) {
                // Saved addresses are validated http/https; a rejection opens nothing.
                let _ = tx.open_url(&link.url);
            }
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(
            el().size(tokens::SMALL_CHIP_SIZE, tokens::SMALL_CHIP_SIZE)
                .radius(haze_tokens::ROW_RADIUS)
                .fill(haze_tokens::GLASS_CARD_STRONG)
                .center()
                .child(
                    text(link.mark.clone())
                        .font(haze_tokens::CAPTION_TEXT)
                        .color(tint),
                ),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(
                    text(link.title.clone())
                        .key(format!("link-title-{index}"))
                        .font(haze_tokens::TITLE_TEXT)
                        .color(haze_tokens::TEXT_PRIMARY)
                        .truncate(),
                )
                .child(
                    text(link.url.clone())
                        .key(format!("link-url-{index}"))
                        .font(haze_tokens::CAPTION_TEXT)
                        .color(haze_tokens::TEXT_SECONDARY)
                        .truncate(),
                ),
        )
        .child(
            el().key(format!("link-remove-{index}"))
                .h(tokens::HAZE_CHIP_HEIGHT)
                .px(tokens::CARD_PADDING)
                .radius(haze_tokens::ROW_RADIUS)
                .fill(haze_tokens::GLASS_CARD_STRONG)
                .hover(haze_tokens::GLASS_TILE_HOVER)
                .hover_motion(motion::SNAPPY, motion::SNAPPY)
                .center()
                .role("button")
                .label_static("Remove link")
                .focusable(true)
                .on_press(move |s: &mut NotchState| {
                    // A stale index removes nothing; the visible list is the result.
                    let _ = s.remove_link(index);
                })
                .press_motion(motion::SNAPPY, motion::SNAPPY)
                .press_scale(tokens::PRESS_SCALE)
                .child(
                    text("Remove")
                        .font(haze_tokens::CAPTION_TEXT)
                        .color(haze_tokens::TEXT_SECONDARY),
                ),
        )
}

/// The full-band inline address editor.
fn link_editor(state: &NotchState) -> El {
    let placeholder = if state.links.error {
        "Enter a page address like example.com"
    } else {
        "Paste a page address"
    };
    glass_tab(state, "links-editor")
        .padding(tokens::CARD_PADDING)
        .child(
            col()
                .w_full()
                .h_full()
                .justify_center()
                .gap(tokens::CARD_GAP)
                .child(
                    text_input(&state.links.draft, tokens::SETTINGS_SEARCH_TEXT)
                        .key("links-input")
                        .w_full()
                        .h(tokens::CONTROL_HEIGHT)
                        .align_y(Align::Center)
                        .radius(haze_tokens::ROW_RADIUS)
                        .fill(haze_tokens::GLASS_CARD_STRONG)
                        .px(tokens::CONTROL_PADDING)
                        .single_line()
                        .placeholder(placeholder, haze_tokens::TEXT_MUTED)
                        .label_static("Page address")
                        .on_edit(|state: &mut NotchState| &mut state.links.draft)
                        .on_input_key(|state: &mut NotchState, event, tx| {
                            if event.key != Key::Escape {
                                return false;
                            }
                            state.links.cancel();
                            tx.focus_when_shown("links-add", true);
                            true
                        })
                        .on_submit(|state: &mut NotchState, tx| {
                            if state.links.submit() {
                                tx.blur();
                            }
                        }),
                )
                .child(
                    row()
                        .gap(tokens::CARD_GAP)
                        .child(text_chip(state, "links-add-site", "Add", true).on_press(
                            |state: &mut NotchState| {
                                state.links.submit();
                            },
                        ))
                        .child(text_chip(state, "links-cancel", "Cancel", false).on_press(
                            |state: &mut NotchState| {
                                state.links.cancel();
                            },
                        )),
                ),
        )
}

/// The three mark tints keep neighbouring cards distinct with existing accents.
fn link_tint(index: usize) -> openotch_ui::rune::Color {
    match index % 3 {
        0 => tokens::ACCENT_BLUE,
        1 => tokens::ACCENT_GREEN,
        _ => tokens::ACCENT_PURPLE,
    }
}

/// The Notifications tab: the clock-times switch and the bounded row list.
fn notifications(state: &NotchState) -> El {
    if let Some((title, hint)) = crate::panel::notifications::unavailable_copy(state) {
        return empty(state, &icons_haze::BELL, title, hint);
    }
    if state.notifications.is_empty() {
        return empty(
            state,
            &icons_haze::BELL,
            "No notifications yet",
            "New alerts appear here",
        );
    }
    let mut list = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::LIST_ROW_GAP)
        .scroll(ScrollSpec::default());
    for (index, entry) in state.notifications.entries().iter().enumerate() {
        list = list.child(notification_row(state, index, entry));
    }
    glass_tab(state, "haze-notifications")
        .padding(tokens::CARD_PADDING)
        .gap(tokens::CARD_GAP)
        .child(
            row()
                .w_full()
                .h(tokens::HAZE_CHIP_HEIGHT)
                .items_center()
                .justify_end()
                .gap(tokens::TAB_DOT_GAP)
                .child(
                    text("Clock times")
                        .font(haze_tokens::CAPTION_TEXT)
                        .color(haze_tokens::TEXT_SECONDARY),
                )
                .child(components::switch(
                    "notifications-clock-toggle",
                    "Clock times",
                    state.notifications_clock_times,
                    |state: &mut NotchState, _tx| {
                        state.notifications_clock_times = !state.notifications_clock_times;
                    },
                )),
        )
        .child(list)
}

/// One compact notification row.
fn notification_row(
    state: &NotchState,
    index: usize,
    entry: &crate::panel::notifications::NotificationEntry,
) -> El {
    row()
        .key(format!("notification-row-{index}"))
        .w_full()
        .min_h(tokens::HAZE_CHIP_HEIGHT)
        .px(tokens::CARD_PADDING)
        .gap(tokens::CARD_GAP)
        .radius(haze_tokens::ROW_RADIUS)
        .fill(haze_tokens::GLASS_ROW)
        .items_center()
        .child(icon(&icons_haze::BELL, tokens::HAZE_NAV_GLYPH).color(tokens::ACCENT_AMBER))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(
                    text(entry.title.clone())
                        .font(haze_tokens::CAPTION_TEXT)
                        .color(haze_tokens::TEXT_PRIMARY)
                        .truncate(),
                )
                .child(
                    text(entry.detail.clone())
                        .font(haze_tokens::CAPTION_TEXT)
                        .color(haze_tokens::TEXT_SECONDARY)
                        .truncate(),
                ),
        )
        .child(
            text(entry.time_label(state.notifications_clock_times))
                .key(format!("notification-time-{index}"))
                .font(haze_tokens::CAPTION_TEXT)
                .color(haze_tokens::TEXT_MUTED),
        )
}

/// The Calls tab: the local mic test and the two device rows.
fn calls(state: &NotchState) -> El {
    row()
        .w_full()
        .h_full()
        .gap(tokens::HAZE_GAP)
        .child(mic_tile(state))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(tokens::HAZE_GAP)
                .child(device_tile(
                    state,
                    "calls-output",
                    &icons_haze::HEADPHONES,
                    tokens::ACCENT_BLUE,
                    "System output",
                    output_status(state),
                ))
                .child(device_tile(
                    state,
                    "calls-input",
                    &icons_haze::MIC,
                    tokens::ACCENT_GREEN,
                    "Default microphone",
                    String::from("Unavailable"),
                )),
        )
}

/// The 2 x 2 local mic test orb.
fn mic_tile(state: &NotchState) -> El {
    let (label, hint, glyph_color) = if state.calls.muted {
        ("Mic off", "Click to unmute", tokens::ACCENT_RED)
    } else {
        ("Mic on", "Click to mute", haze_tokens::TEXT_PRIMARY)
    };
    bento(state, "calls-mic-tile", 2, 2).center().child(
        col()
            .items_center()
            .justify_center()
            .gap(tokens::CARD_GAP)
            .child(
                el().key("calls-mic")
                    .size(tokens::EMPTY_PLATE_SIZE, tokens::EMPTY_PLATE_SIZE)
                    .radius(tokens::EMPTY_PLATE_SIZE / 2.0)
                    .fill(haze_tokens::GLASS_CARD_STRONG)
                    .hover(haze_tokens::GLASS_TILE_HOVER)
                    .hover_motion(motion::SNAPPY, motion::SNAPPY)
                    .center()
                    .role("button")
                    .label_static(if state.calls.muted {
                        "Microphone test off"
                    } else {
                        "Microphone test on"
                    })
                    .checked(state.calls.muted)
                    .focusable(true)
                    .on_press(|state: &mut NotchState| state.calls.muted = !state.calls.muted)
                    .press_motion(motion::SNAPPY, motion::SNAPPY)
                    .press_scale(tokens::PRESS_SCALE)
                    .child(icon(&icons_haze::MIC, tokens::EMPTY_PLATE_GLYPH).color(glyph_color)),
            )
            .child(
                text(label)
                    .key("calls-mic-label")
                    .font(haze_tokens::TITLE_TEXT)
                    .color(haze_tokens::TEXT_PRIMARY),
            )
            .child(
                text(hint)
                    .key("calls-mic-hint")
                    .font(haze_tokens::CAPTION_TEXT)
                    .color(haze_tokens::TEXT_SECONDARY),
            ),
    )
}

/// One 2 x 1 device row with a disabled Test chip.
fn device_tile(
    state: &NotchState,
    key: &'static str,
    glyph: &'static openotch_ui::rune::Icon,
    tint: openotch_ui::rune::Color,
    name: &'static str,
    detail: String,
) -> El {
    bento(state, key, 2, 1)
        .padding(tokens::HAZE_TILE_PADDING)
        .child(
            row()
                .w_full()
                .h_full()
                .gap(tokens::CARD_GAP)
                .items_center()
                .child(icon(glyph, tokens::HAZE_TILE_GLYPH).color(tint))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(
                            text(name)
                                .font(haze_tokens::TITLE_TEXT)
                                .color(haze_tokens::TEXT_PRIMARY)
                                .truncate(),
                        )
                        .child(
                            text(detail)
                                .font(haze_tokens::CAPTION_TEXT)
                                .color(haze_tokens::TEXT_SECONDARY)
                                .truncate(),
                        ),
                )
                .child(
                    el().key(format!("{key}-test"))
                        .h(tokens::HAZE_CHIP_HEIGHT)
                        .px(tokens::CONTROL_PADDING)
                        .radius(haze_tokens::ROW_RADIUS)
                        .fill(haze_tokens::GLASS_CARD_STRONG)
                        .center()
                        .role("button")
                        .label_static("Test sound (unavailable)")
                        .focusable(false)
                        .disabled(true)
                        .child(
                            text("Test")
                                .font(haze_tokens::CAPTION_TEXT)
                                .color(haze_tokens::TEXT_FAINT),
                        ),
                ),
        )
}

/// The real output endpoint status, or its honest absence.
fn output_status(state: &NotchState) -> String {
    if state.audio.available {
        format!(
            "{} · {}",
            state.audio.volume_label(),
            state.audio.state_label()
        )
    } else {
        String::from("Unavailable")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notch::{Visibility, view};
    use openotch_ui::rune::{Env, PathAction, Runtime};
    use openotch_ui::theme::Theme;
    use std::path::{Path, PathBuf};

    fn render(state: NotchState) -> Runtime<NotchState> {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
        rt.frame(0.0);
        rt
    }

    fn element(rt: &Runtime<NotchState>, key: &str) -> openotch_ui::rune::ElementInfo {
        rt.elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing {key}"))
    }

    fn shelf_files_state(files: &[&str], dragging: Option<usize>) -> NotchState {
        let files: Vec<PathBuf> = files.iter().map(PathBuf::from).collect();
        NotchState {
            visibility: Visibility::Open,
            panel: PanelTab::Shelf,
            shelf_section: ShelfSection::Files,
            theme: Theme::Haze,
            shelf_sizes: vec![1024; files.len()],
            shelf_files: files,
            shelf_dragging: dragging,
            ..NotchState::default()
        }
    }

    #[test]
    fn shelf_file_rows_expose_drag_out_and_keep_click_to_open() {
        let mut rt = render(shelf_files_state(
            &["Design brief.pdf", "Budget FY27.xlsx"],
            None,
        ));
        for index in 0..2 {
            let row = element(&rt, &format!("shelf-file-{index}"));
            assert!(
                row.drag_out,
                "Haze shelf file row {index} is a drag-out source"
            );
            assert_eq!(
                row.fill,
                haze_tokens::GLASS_ROW,
                "an idle Haze shelf row {index} keeps its glass fill"
            );
        }
        for key in ["shelf-reveal-0", "shelf-remove-0", "shelf-drop-list"] {
            assert!(
                !element(&rt, key).drag_out,
                "Haze {key} stays a click or drop target, not a drag source"
            );
        }

        let (x, y) = rt.find("shelf-file-0").expect("shelf file row");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        let requests = rt.take_path_requests();
        assert!(
            requests.iter().any(|request| {
                request.path.as_path() == Path::new("Design brief.pdf")
                    && request.action == PathAction::Open
            }),
            "a plain click still opens the file: {requests:?}"
        );

        // Dragging past Rune's threshold starts a drag-out instead of opening the
        // file; the headless session is cancelled, so the source marker ends clear.
        let (x, y) = rt.find("shelf-file-0").expect("shelf file row");
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_move(x + 20.0, y);
        rt.pointer_up(x + 20.0, y);
        rt.frame(0.0);
        assert!(
            rt.take_path_requests().is_empty(),
            "a drag past the threshold does not open the file"
        );
        assert_eq!(
            rt.state.shelf_dragging, None,
            "the cancelled headless drag leaves no source marker"
        );
    }

    #[test]
    fn shelf_drag_marker_tracks_one_row_and_tints_only_that_row() {
        let mut state = NotchState::default();
        shelf_drag_started(&mut state, 7);
        assert_eq!(state.shelf_dragging, Some(7));
        shelf_drag_ended(&mut state, 8);
        assert_eq!(state.shelf_dragging, Some(7), "a stale end is ignored");
        shelf_drag_ended(&mut state, 7);
        assert_eq!(state.shelf_dragging, None);

        let rt = render(shelf_files_state(
            &["Design brief.pdf", "Budget FY27.xlsx"],
            Some(1),
        ));
        assert_eq!(
            element(&rt, "shelf-file-0").fill,
            haze_tokens::GLASS_ROW,
            "the row beside the drag keeps its glass fill"
        );
        let accent = NotchState {
            theme: Theme::Haze,
            ..NotchState::default()
        }
        .palette()
        .accent;
        assert_eq!(
            element(&rt, "shelf-file-1").fill,
            accent.alpha(0.18),
            "the dragged Haze row takes the accent tint"
        );
    }
}
