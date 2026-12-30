//! The long-form Nothing tabs: Quick links, Notifications, the merged Shelf
//! (Files and Clipboard) and Calls. Every tab is a hairline row list or a single
//! hairline frame; no row takes a fill.

use openotch_ui::rune::{
    Align, DragItem, El, Key, ScrollSpec, col, el, icon, row, text, text_input,
};
use openotch_ui::{icons_nothing, tokens};

use openotch_platform::clipboard::ClipboardWrite;

use crate::clipboard::{ClipboardEntry, ClipboardFilter};
use crate::notch::{NotchState, PanelTab, ShelfSection};

use super::nothing::{EMPTY_BADGE, EMPTY_GLYPH, ROW_HEIGHT, control, dot, empty, squircle};

/// Maximum clipboard rows shown in the Nothing list.
const CLIPBOARD_ROWS: usize = 3;

/// Width of the two-state clock-times switch: 34 DIP, derived from the 40 pt
/// tile height less the 6 pt tile gap.
const SWITCH_W: f32 = tokens::NOTHING_TILE_HEIGHT - tokens::NOTHING_TILE_GAP;
/// Height of the clock-times switch: the 20 pt chip height.
const SWITCH_H: f32 = tokens::NOTHING_CHIP_H;
/// Knob diameter: the 20 pt chip height less the 8 pt panel gap.
const SWITCH_KNOB: f32 = tokens::NOTHING_CHIP_H - tokens::NOTHING_PANEL_GAP;
/// Inset of the knob inside the switch track.
const SWITCH_PAD: f32 = tokens::NOTHING_DOT_GAP;
/// Horizontal knob travel between off and on: 16 DIP.
const SWITCH_TRAVEL: f32 = SWITCH_W - SWITCH_KNOB - SWITCH_PAD * 2.0;
/// Size of a compact Nothing glyph inside a clipboard thumb fallback.
const THUMB_GLYPH: f32 = tokens::SMALL_CHIP_GLYPH;

/// The content of one long-form Nothing tab.
pub(super) fn content(state: &NotchState, panel: PanelTab) -> El {
    match panel {
        PanelTab::Links => links(state),
        PanelTab::Notifications => notifications(state),
        PanelTab::Shelf => shelf(state),
        PanelTab::Calls => calls(state),
        _ => empty(state, &icons_nothing::MORE, "UNAVAILABLE", ""),
    }
}

/// A small text action with no fill; the selected state is white ink.
fn text_action(state: &NotchState, key: &'static str, label: &'static str, selected: bool) -> El {
    let palette = state.palette();
    el().key(key)
        .h(tokens::NOTHING_CHIP_H)
        .px(tokens::NOTHING_TILE_GAP)
        .radius(tokens::NOTHING_RADIUS_CHIP)
        .fill(tokens::TRANSPARENT)
        .hover(tokens::NOTHING_HOVER)
        .hover_motion(tokens::NOTHING_FADE, tokens::NOTHING_FADE)
        .press_motion(tokens::NOTHING_FADE, tokens::NOTHING_FADE)
        .center()
        .role("button")
        .label_static(label)
        .checked(selected)
        .focusable(true)
        .child(
            text(label)
                .font(tokens::NOTHING_CAPTION_TEXT)
                .color(if selected {
                    palette.outline
                } else {
                    palette.outline_secondary
                }),
        )
}

/// The Shelf tab: the Files section (dropped files, hairline drop frame and
/// honest disabled phone handoff) or the Clipboard section, chosen by the Shelf
/// segment row.
fn shelf(state: &NotchState) -> El {
    match state.shelf_section {
        ShelfSection::Files => shelf_files(state),
        ShelfSection::Clipboard => clipboard(state),
    }
}

/// The Shelf's Clipboard section: the segment row above the filter actions and
/// three hairline rows.
fn clipboard(state: &NotchState) -> El {
    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(tokens::NOTHING_GAP)
        .child(super::shelf::section_row(state))
        .child(clipboard_body(state))
}

/// The Clipboard section body: filter actions over three hairline rows.
fn clipboard_body(state: &NotchState) -> El {
    if state.clipboard.is_empty() {
        return empty(
            state,
            &icons_nothing::CLIPBOARD,
            "NOTHING COPIED YET",
            "Copy text in any app",
        );
    }
    let mut filters = row().gap(tokens::NOTHING_TIGHT_GAP).items_center();
    for (key, label, filter) in [
        ("clipboard-filter-all", "ALL", ClipboardFilter::All),
        ("clipboard-filter-text", "TEXT", ClipboardFilter::Text),
        ("clipboard-filter-images", "IMAGES", ClipboardFilter::Images),
        ("clipboard-filter-pinned", "PINNED", ClipboardFilter::Pinned),
    ] {
        filters = filters.child(filter_action(
            state,
            key,
            label,
            filter,
            state.clipboard_filter == filter,
        ));
    }
    let header = row()
        .w_full()
        .h(tokens::CHIP_LABEL_HEIGHT)
        .items_center()
        .justify_between()
        .child(filters)
        .child(
            text_action(state, "clipboard-clear", "CLEAR", false)
                .on_press(|s: &mut NotchState| s.clipboard.clear()),
        );
    let mut list = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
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
        squircle("nothing-clipboard-empty", tokens::NOTHING_TILE_HEIGHT)
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .center()
            .child(
                text("NOTHING IN THIS FILTER")
                    .font(tokens::NOTHING_CAPTION_TEXT)
                    .color(state.palette().outline_faint),
            )
    };
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::NOTHING_GAP)
        .child(header)
        .child(body)
}

/// One Clipboard filter action. The selected filter carries a white dot.
fn filter_action(
    state: &NotchState,
    key: &'static str,
    label: &'static str,
    filter: ClipboardFilter,
    selected: bool,
) -> El {
    let mut action = text_action(state, key, label, selected)
        .on_press(move |s: &mut NotchState| s.clipboard_filter = filter);
    if selected {
        action = action.child(dot(tokens::NOTHING_TEXT, tokens::NOTHING_DOT));
    }
    action
}

/// One hairline clipboard row.
fn clipboard_row(state: &NotchState, index: usize, entry: &ClipboardEntry) -> El {
    let write = match entry {
        ClipboardEntry::Text { text, .. } => ClipboardWrite::Text(text.clone()),
        ClipboardEntry::Image { dib, .. } => ClipboardWrite::Dib(dib.clone()),
    };
    let id = entry.id();
    let dragging = state.clipboard_dragging == Some(id);
    row()
        .key(format!("clipboard-row-{index}"))
        .w_full()
        .h(if state.extras.clipboard_categories {
            tokens::CLIPBOARD_CATEGORY_ROW_HEIGHT
        } else {
            ROW_HEIGHT
        })
        .px(tokens::NOTHING_ROW_PADDING)
        .gap(tokens::NOTHING_GAP)
        .fill(if dragging {
            tokens::NOTHING_GLASS_RAISED
        } else {
            tokens::TRANSPARENT
        })
        .border_sides(
            [0.0, 0.0, tokens::NOTHING_HAIRLINE_WIDTH, 0.0],
            tokens::NOTHING_HAIRLINE_FAINT,
        )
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
        .press_motion(tokens::NOTHING_FADE, tokens::NOTHING_FADE)
        .child(clipboard_leading(state, entry, index))
        .child(clipboard_label(state, entry, index))
        .child(clipboard_pin(state, index, entry))
}

/// The leading glyph or 24 pt thumbnail.
fn clipboard_leading(state: &NotchState, entry: &ClipboardEntry, index: usize) -> El {
    if state.extras.clipboard_categories {
        let size = tokens::CLIPBOARD_CATEGORY_TILE_SIZE;
        let radius = tokens::CLIPBOARD_CATEGORY_TILE_RADIUS;
        let palette = state.palette();
        return match entry {
            ClipboardEntry::Text { .. } => el()
                .size(size, size)
                .radius(radius)
                .fill(tokens::TRANSPARENT)
                .border(tokens::NOTHING_HAIRLINE_WIDTH, tokens::NOTHING_HAIRLINE)
                .center()
                .child(
                    icon(&icons_nothing::CLIPBOARD, tokens::ICON_CHIP_GLYPH)
                        .color(palette.outline_secondary),
                ),
            ClipboardEntry::Image {
                thumb: Some(art), ..
            } => el()
                .key(format!("clipboard-thumb-{index}"))
                .size(size, size)
                .radius(radius)
                .clip_rounded(radius)
                .border(tokens::NOTHING_HAIRLINE_WIDTH, tokens::NOTHING_HAIRLINE)
                .child(art.el().size(size, size))
                .child(
                    el().absolute(0.0, 0.0)
                        .size(size, size)
                        .radius(radius)
                        .fill(tokens::PILL_INK.alpha(0.45)),
                ),
            ClipboardEntry::Image { thumb: None, .. } => el()
                .key(format!("clipboard-thumb-{index}"))
                .size(size, size)
                .radius(radius)
                .fill(tokens::TRANSPARENT)
                .border(tokens::NOTHING_HAIRLINE_WIDTH, tokens::NOTHING_HAIRLINE)
                .center()
                .child(
                    icon(&icons_nothing::CLIPBOARD, tokens::ICON_CHIP_GLYPH)
                        .color(tokens::NOTHING_TEXT_FAINT),
                ),
        };
    }
    match entry {
        ClipboardEntry::Text { .. } => {
            icon(&icons_nothing::CLIPBOARD, THUMB_GLYPH).color(state.palette().outline_secondary)
        }
        ClipboardEntry::Image {
            thumb: Some(art), ..
        } => el()
            .key(format!("clipboard-thumb-{index}"))
            .size(tokens::NOTHING_ROW_ICON, tokens::NOTHING_ROW_ICON)
            .radius(tokens::NOTHING_RADIUS_CHIP)
            .clip_rounded(tokens::NOTHING_RADIUS_CHIP)
            .border(tokens::NOTHING_HAIRLINE_WIDTH, tokens::NOTHING_HAIRLINE)
            .child(
                art.el()
                    .size(tokens::NOTHING_ROW_ICON, tokens::NOTHING_ROW_ICON),
            )
            .child(
                el().absolute(0.0, 0.0)
                    .size(tokens::NOTHING_ROW_ICON, tokens::NOTHING_ROW_ICON)
                    .radius(tokens::NOTHING_RADIUS_CHIP)
                    .fill(tokens::PILL_INK.alpha(0.45)),
            ),
        ClipboardEntry::Image { thumb: None, .. } => el()
            .key(format!("clipboard-thumb-{index}"))
            .size(tokens::NOTHING_ROW_ICON, tokens::NOTHING_ROW_ICON)
            .radius(tokens::NOTHING_RADIUS_CHIP)
            .fill(tokens::TRANSPARENT)
            .border(tokens::NOTHING_HAIRLINE_WIDTH, tokens::NOTHING_HAIRLINE)
            .center()
            .child(
                icon(&icons_nothing::CLIPBOARD, tokens::NOTHING_MINI_GLYPH)
                    .color(tokens::NOTHING_TEXT_FAINT),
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
                    .font(tokens::NOTHING_SANS_BODY)
                    .color(tokens::NOTHING_TEXT)
                    .truncate(),
            )
            .child(
                text(super::clipboard::meta_text(entry))
                    .key(format!("clipboard-meta-{index}"))
                    .font(tokens::NOTHING_CAPTION_TEXT)
                    .color(tokens::NOTHING_TEXT_SECONDARY)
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
            .font(tokens::NOTHING_SANS_BODY)
            .color(tokens::NOTHING_TEXT)
            .truncate(),
        ClipboardEntry::Image { width, height, .. } => text(format!("Image {width} x {height}"))
            .key(format!("clipboard-{index}"))
            .grow(1.0)
            .min_w(0.0)
            .font(tokens::NOTHING_SANS_BODY)
            .color(tokens::NOTHING_TEXT)
            .truncate(),
    }
}

/// The pin toggle at the right of a row.
fn clipboard_pin(state: &NotchState, index: usize, entry: &ClipboardEntry) -> El {
    let pinned = entry.is_pinned();
    let id = entry.id();
    let palette = state.palette();
    el().key(format!("clipboard-pin-{index}"))
        .size(tokens::NOTHING_ROW_ICON, tokens::NOTHING_ROW_ICON)
        .radius(tokens::NOTHING_RADIUS_CHIP)
        .fill(tokens::TRANSPARENT)
        .border(
            tokens::NOTHING_HAIRLINE_WIDTH,
            if pinned {
                tokens::NOTHING_TEXT
            } else {
                tokens::NOTHING_HAIRLINE_FAINT
            },
        )
        .hover(tokens::NOTHING_HOVER)
        .hover_motion(tokens::NOTHING_FADE, tokens::NOTHING_FADE)
        .center()
        .role("button")
        .label_static(if pinned { "Unpin" } else { "Pin" })
        .checked(pinned)
        .focusable(true)
        .on_press(move |s: &mut NotchState| s.clipboard.toggle_pin(id))
        .press_motion(tokens::NOTHING_FADE, tokens::NOTHING_FADE)
        .child(
            icon(&icons_nothing::PIN, tokens::NOTHING_MINI_GLYPH).color(if pinned {
                palette.outline
            } else {
                palette.outline_secondary
            }),
        )
}

/// The Quick links tab: every saved page as a hairline row, or the inline
/// address editor.
fn links(state: &NotchState) -> El {
    if state.links.editing {
        return link_editor(state);
    }
    if state.links.links.is_empty() {
        let palette = state.palette();
        return squircle("links-add", tokens::NOTHING_TILE_HEIGHT)
            .w_full()
            .grow(1.0)
            .center()
            .role("button")
            .label_static("Add a site")
            .focusable(true)
            .hover(tokens::NOTHING_HOVER)
            .hover_motion(tokens::NOTHING_FADE, tokens::NOTHING_FADE)
            .press_motion(tokens::NOTHING_FADE, tokens::NOTHING_FADE)
            .on_press_tx(|s: &mut NotchState, tx| {
                s.links.begin();
                tx.focus_when_shown("links-input", true);
            })
            .child(
                col()
                    .items_center()
                    .justify_center()
                    .gap(tokens::NOTHING_GAP)
                    .child(
                        el().size(EMPTY_BADGE, EMPTY_BADGE)
                            .radius(EMPTY_BADGE / 2.0)
                            .fill(tokens::NOTHING_GLASS_RAISED)
                            .border(tokens::NOTHING_HAIRLINE_WIDTH, tokens::NOTHING_HAIRLINE)
                            .center()
                            .child(icon(&icons_nothing::PLUS, EMPTY_GLYPH).color(palette.outline)),
                    )
                    .child(
                        text("NO SAVED PAGES")
                            .font(tokens::NOTHING_SANS_TITLE)
                            .color(palette.outline),
                    )
                    .child(
                        text("ADD A SITE TO KEEP IT CLOSE")
                            .font(tokens::NOTHING_SANS_BODY)
                            .color(tokens::NOTHING_TEXT_FAINT),
                    ),
            );
    }
    let palette = state.palette();
    let header = row()
        .w_full()
        .h(tokens::CHIP_LABEL_HEIGHT)
        .items_center()
        .justify_between()
        .child(
            text(format!("{} SAVED", state.links.links.len()))
                .font(tokens::NOTHING_CAPTION_TEXT)
                .color(palette.outline_faint),
        )
        .child(text_action(state, "links-add", "ADD", false).on_press_tx(
            |s: &mut NotchState, tx| {
                s.links.begin();
                tx.focus_when_shown("links-input", true);
            },
        ));
    let mut list = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default());
    for (index, link) in state.links.links.iter().enumerate() {
        list = list.child(link_row(state, index, link));
    }
    col()
        .w_full()
        .h_full()
        .gap(tokens::NOTHING_GAP)
        .child(header)
        .child(list)
}

/// One hairline saved-page row. Pressing it opens the validated address.
fn link_row(state: &NotchState, index: usize, link: &crate::panel::links::QuickLink) -> El {
    let palette = state.palette();
    row()
        .key(format!("link-card-{index}"))
        .w_full()
        .h(ROW_HEIGHT)
        .px(tokens::NOTHING_ROW_PADDING)
        .gap(tokens::NOTHING_GAP)
        .border_sides(
            [0.0, 0.0, tokens::NOTHING_HAIRLINE_WIDTH, 0.0],
            tokens::NOTHING_HAIRLINE_FAINT,
        )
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
        .press_motion(tokens::NOTHING_FADE, tokens::NOTHING_FADE)
        .child(
            el().size(tokens::SMALL_CHIP_SIZE, tokens::SMALL_CHIP_SIZE)
                .radius(tokens::SMALL_CHIP_SIZE / 2.0)
                .border(tokens::NOTHING_HAIRLINE_WIDTH, tokens::NOTHING_HAIRLINE)
                .center()
                .child(
                    text(link.mark.clone())
                        .font(tokens::NOTHING_CAPTION_TEXT)
                        .color(palette.outline),
                ),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(
                    text(link.title.clone())
                        .key(format!("link-title-{index}"))
                        .font(tokens::NOTHING_SANS_BODY)
                        .color(palette.outline)
                        .truncate(),
                )
                .child(
                    text(link.url.clone())
                        .key(format!("link-url-{index}"))
                        .font(tokens::NOTHING_CAPTION_TEXT)
                        .color(palette.outline_secondary)
                        .truncate(),
                ),
        )
        .child(
            el().key(format!("link-remove-{index}"))
                .h(tokens::CONTROL_HEIGHT)
                .px(tokens::CONTROL_PADDING)
                .radius(tokens::NOTHING_RADIUS_CHIP)
                .fill(tokens::TRANSPARENT)
                .border(
                    tokens::NOTHING_HAIRLINE_WIDTH,
                    tokens::NOTHING_HAIRLINE_FAINT,
                )
                .hover(tokens::NOTHING_HOVER)
                .hover_motion(tokens::NOTHING_FADE, tokens::NOTHING_FADE)
                .center()
                .role("button")
                .label_static("Remove link")
                .focusable(true)
                .on_press(move |s: &mut NotchState| {
                    // A stale index removes nothing; the visible list is the result.
                    let _ = s.remove_link(index);
                })
                .press_motion(tokens::NOTHING_FADE, tokens::NOTHING_FADE)
                .child(
                    text("REMOVE")
                        .font(tokens::NOTHING_CAPTION_TEXT)
                        .color(palette.outline_secondary),
                ),
        )
}

/// The full-band inline address editor.
fn link_editor(state: &NotchState) -> El {
    let palette = state.palette();
    let placeholder = if state.links.error {
        "ENTER A PAGE ADDRESS LIKE EXAMPLE.COM"
    } else {
        "PASTE A PAGE ADDRESS"
    };
    col()
        .w_full()
        .h_full()
        .justify_center()
        .gap(tokens::NOTHING_GAP)
        .child(
            text_input(&state.links.draft, tokens::NOTHING_SANS_BODY)
                .key("links-input")
                .w_full()
                .h(tokens::NOTHING_FIELD_H)
                .align_y(Align::Center)
                .radius(tokens::NOTHING_RADIUS_CHIP)
                .fill(tokens::NOTHING_GLASS_RAISED)
                .border(tokens::NOTHING_HAIRLINE_WIDTH, tokens::NOTHING_HAIRLINE)
                .px(tokens::NOTHING_TILE_PAD)
                .single_line()
                .placeholder(placeholder, tokens::NOTHING_TEXT_FAINT)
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
                .w_full()
                .h(tokens::NOTHING_TILE_HEIGHT)
                .gap(tokens::NOTHING_GAP)
                .child(
                    control("links-add-site", tokens::NOTHING_TILE_HEIGHT)
                        .radius(tokens::NOTHING_RADIUS_CHIP)
                        .grow(1.0)
                        .min_w(0.0)
                        .center()
                        .role("button")
                        .label_static("Add")
                        .focusable(true)
                        .on_press(|state: &mut NotchState| {
                            state.links.submit();
                        })
                        .child(
                            text("ADD")
                                .font(tokens::NOTHING_LABEL_TEXT)
                                .color(palette.outline),
                        ),
                )
                .child(
                    control("links-cancel", tokens::NOTHING_TILE_HEIGHT)
                        .radius(tokens::NOTHING_RADIUS_CHIP)
                        .grow(1.0)
                        .min_w(0.0)
                        .center()
                        .role("button")
                        .label_static("Cancel")
                        .focusable(true)
                        .on_press(|state: &mut NotchState| {
                            state.links.cancel();
                        })
                        .child(
                            text("CANCEL")
                                .font(tokens::NOTHING_LABEL_TEXT)
                                .color(palette.outline),
                        ),
                ),
        )
}
/// The Notifications tab: the clock-times hairline switch and the row list.
fn notifications(state: &NotchState) -> El {
    if let Some((title, hint)) = crate::panel::notifications::unavailable_copy(state) {
        return empty(state, &icons_nothing::BELL, title.to_uppercase(), hint);
    }
    if state.notifications.is_empty() {
        return empty(
            state,
            &icons_nothing::BELL,
            "NO NOTIFICATIONS YET",
            "New alerts appear here",
        );
    }
    let palette = state.palette();
    let mut list = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default());
    for (index, entry) in state.notifications.entries().iter().enumerate() {
        list = list.child(notification_row(state, index, entry));
    }
    col()
        .w_full()
        .h_full()
        .gap(tokens::NOTHING_GAP)
        .child(
            row()
                .w_full()
                .h(tokens::CHIP_LABEL_HEIGHT)
                .items_center()
                .justify_between()
                .child(
                    text("NOTIFICATIONS")
                        .font(tokens::NOTHING_CAPTION_TEXT)
                        .color(palette.outline_faint),
                )
                .child(
                    row()
                        .gap(tokens::NOTHING_TILE_GAP)
                        .items_center()
                        .child(
                            text("CLOCK TIMES")
                                .font(tokens::NOTHING_CAPTION_TEXT)
                                .color(palette.outline_secondary),
                        )
                        .child(notification_switch(state)),
                ),
        )
        .child(list)
}

/// A hairline switch: a transparent track and a red ON knob when checked.
fn notification_switch(state: &NotchState) -> El {
    let palette = state.palette();
    let checked = state.notifications_clock_times;
    let knob_x = if checked { SWITCH_TRAVEL } else { 0.0 };
    el().key("notifications-clock-toggle")
        .size(SWITCH_W, SWITCH_H)
        .radius(SWITCH_H / 2.0)
        .fill(tokens::TRANSPARENT)
        .border(tokens::NOTHING_HAIRLINE_WIDTH, tokens::NOTHING_HAIRLINE)
        .role("switch")
        .label_static("Clock times")
        .checked(checked)
        .focusable(true)
        .on_press(|state: &mut NotchState| {
            state.notifications_clock_times = !state.notifications_clock_times;
        })
        .child(
            el().size(SWITCH_KNOB, SWITCH_KNOB)
                .radius(SWITCH_KNOB / 2.0)
                .fill(if checked {
                    palette.accent
                } else {
                    palette.outline_secondary
                })
                .absolute(SWITCH_PAD, SWITCH_PAD)
                .offset(knob_x, 0.0)
                .offset_motion(tokens::NOTHING_FADE),
        )
}

/// One hairline notification row.
fn notification_row(
    state: &NotchState,
    index: usize,
    entry: &crate::panel::notifications::NotificationEntry,
) -> El {
    let palette = state.palette();
    row()
        .key(format!("notification-row-{index}"))
        .w_full()
        .h(ROW_HEIGHT)
        .px(tokens::NOTHING_ROW_PADDING)
        .gap(tokens::NOTHING_GAP)
        .border_sides(
            [0.0, 0.0, tokens::NOTHING_HAIRLINE_WIDTH, 0.0],
            tokens::NOTHING_HAIRLINE_FAINT,
        )
        .items_center()
        .child(icon(&icons_nothing::BELL, tokens::NOTHING_TILE_GLYPH).color(palette.outline))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(tokens::NOTHING_TIGHT_GAP)
                .child(
                    text(entry.title.clone())
                        .font(tokens::NOTHING_SANS_BODY)
                        .color(palette.outline)
                        .truncate(),
                )
                .child(
                    text(entry.detail.clone())
                        .font(tokens::NOTHING_CAPTION_TEXT)
                        .color(palette.outline_secondary)
                        .truncate(),
                ),
        )
        .child(
            text(entry.time_label(state.notifications_clock_times))
                .key(format!("notification-time-{index}"))
                .font(tokens::NOTHING_CAPTION_TEXT)
                .color(palette.outline_faint),
        )
}

/// The Shelf's Files section: real dropped files in a hairline frame, or the
/// compact drop frame, with the honest disabled phone handoff.
fn shelf_files(state: &NotchState) -> El {
    let palette = state.palette();
    let frame = if state.shelf_files.is_empty() {
        squircle("shelf-drop", tokens::NOTHING_TILE_HEIGHT)
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .fill(tokens::HIT_TARGET_FILL)
            .border(
                tokens::NOTHING_HAIRLINE_WIDTH,
                if state.shelf_hover {
                    palette.outline
                } else {
                    tokens::NOTHING_HAIRLINE
                },
            )
            .center()
            .child(
                row()
                    .gap(tokens::NOTHING_GAP)
                    .items_center()
                    .child(
                        el().size(tokens::SMALL_CHIP_SIZE, tokens::SMALL_CHIP_SIZE)
                            .radius(tokens::SMALL_CHIP_SIZE / 2.0)
                            .fill(tokens::TRANSPARENT)
                            .border(tokens::NOTHING_HAIRLINE_WIDTH, tokens::NOTHING_HAIRLINE)
                            .center()
                            .child(
                                icon(&icons_nothing::FOLDER, tokens::SMALL_CHIP_GLYPH)
                                    .color(palette.outline),
                            ),
                    )
                    .child(
                        col()
                            .gap(tokens::TAB_DOT_GAP)
                            .child(
                                text("DROP FILES HERE")
                                    .font(tokens::NOTHING_SANS_TITLE)
                                    .color(palette.outline),
                            )
                            .child(
                                text("THEY WAIT HERE UNTIL YOU NEED THEM")
                                    .font(tokens::NOTHING_CAPTION_TEXT)
                                    .color(palette.outline_secondary),
                            ),
                    ),
            )
    } else {
        let header = row()
            .w_full()
            .h(tokens::NOTHING_FOOTER_HEIGHT)
            .items_center()
            .justify_between()
            .child(
                text(format!("{} FILES", state.shelf_files.len()))
                    .font(tokens::NOTHING_CAPTION_TEXT)
                    .color(palette.outline_faint),
            )
            .child(
                text("SEND TO PHONE UNAVAILABLE")
                    .font(tokens::NOTHING_CAPTION_TEXT)
                    .color(palette.outline_faint),
            );
        let list = if state.extras.shelf_tiles {
            col()
                .w_full()
                .min_h(0.0)
                .gap(tokens::NOTHING_GAP)
                .child(super::shelf::tile_row(state))
        } else {
            let mut list = col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(tokens::NOTHING_GAP)
                .scroll(ScrollSpec::default());
            for index in 0..state.shelf_files.len() {
                list = list.child(shelf_row(state, index));
            }
            list
        };
        squircle("shelf-drop-list", tokens::NOTHING_TILE_HEIGHT)
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .fill(tokens::HIT_TARGET_FILL)
            .border(
                tokens::NOTHING_HAIRLINE_WIDTH,
                if state.shelf_hover {
                    palette.outline
                } else {
                    tokens::NOTHING_HAIRLINE
                },
            )
            .padding(tokens::NOTHING_GAP)
            .child({
                let mut body = col().w_full().h_full().min_h(0.0).gap(tokens::NOTHING_GAP);
                if !state.extras.shelf_tiles {
                    body = body.child(header);
                }
                body.child(list)
            })
    };
    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .gap(tokens::NOTHING_GAP)
        .child(super::shelf::section_row(state))
        .child(super::shelf::drop_target(frame))
        .child(
            row()
                .w_full()
                .h(ROW_HEIGHT)
                .px(tokens::NOTHING_ROW_PADDING)
                .gap(tokens::NOTHING_GAP)
                .radius(tokens::NOTHING_RADIUS_TILE)
                .border(
                    tokens::NOTHING_HAIRLINE_WIDTH,
                    tokens::NOTHING_HAIRLINE_FAINT,
                )
                .items_center()
                .role("button")
                .label_static("Send to phone (unavailable)")
                .focusable(false)
                .disabled(true)
                .child(
                    icon(&icons_nothing::PHONE, tokens::SMALL_CHIP_GLYPH)
                        .color(palette.outline_faint),
                )
                .child(
                    text("SEND TO PHONE")
                        .font(tokens::NOTHING_CAPTION_TEXT)
                        .color(palette.outline_faint),
                )
                .child(el().grow(1.0))
                .child(
                    text("UNAVAILABLE")
                        .font(tokens::NOTHING_CAPTION_TEXT)
                        .color(palette.outline_faint),
                ),
        )
}

/// One hairline Shelf file row: glyph, name and size, Reveal and Remove.
fn shelf_row(state: &NotchState, index: usize) -> El {
    let palette = state.palette();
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
        .h(ROW_HEIGHT)
        .px(tokens::NOTHING_ROW_PADDING)
        .gap(tokens::NOTHING_GAP)
        .fill(if dragging {
            tokens::NOTHING_GLASS_RAISED
        } else {
            tokens::TRANSPARENT
        })
        .border_sides(
            [0.0, 0.0, tokens::NOTHING_HAIRLINE_WIDTH, 0.0],
            tokens::NOTHING_HAIRLINE_FAINT,
        )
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
        .press_motion(tokens::NOTHING_FADE, tokens::NOTHING_FADE)
        .child(
            icon(&icons_nothing::FOLDER, tokens::SMALL_CHIP_GLYPH).color(palette.outline_secondary),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(
                    text(name)
                        .key(format!("shelf-name-{index}"))
                        .font(tokens::NOTHING_SANS_BODY)
                        .color(palette.outline)
                        .truncate(),
                )
                .child(
                    text(size)
                        .key(format!("shelf-size-{index}"))
                        .font(tokens::NOTHING_CAPTION_TEXT)
                        .color(palette.outline_secondary),
                ),
        )
        .child(shelf_action(
            state,
            "shelf-reveal",
            index,
            "REVEAL",
            "Reveal in Explorer",
            true,
        ))
        .child(shelf_action(
            state,
            "shelf-remove",
            index,
            "REMOVE",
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

/// One compact Nothing Shelf action chip.
fn shelf_action(
    state: &NotchState,
    key: &'static str,
    index: usize,
    label: &'static str,
    accessible: &'static str,
    reveal: bool,
) -> El {
    let palette = state.palette();
    el().key(format!("{key}-{index}"))
        .h(tokens::CONTROL_HEIGHT)
        .px(tokens::CONTROL_PADDING)
        .radius(tokens::NOTHING_RADIUS_CHIP)
        .fill(tokens::TRANSPARENT)
        .border(
            tokens::NOTHING_HAIRLINE_WIDTH,
            tokens::NOTHING_HAIRLINE_FAINT,
        )
        .hover(tokens::NOTHING_HOVER)
        .hover_motion(tokens::NOTHING_FADE, tokens::NOTHING_FADE)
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
        .press_motion(tokens::NOTHING_FADE, tokens::NOTHING_FADE)
        .child(
            text(label)
                .font(tokens::NOTHING_CAPTION_TEXT)
                .color(palette.outline_secondary),
        )
}
/// The Calls tab: the local mic test and two device rows as a hairline list.
fn calls(state: &NotchState) -> El {
    let palette = state.palette();
    let (label, hint, color) = if state.calls.muted {
        ("MIC OFF", "CLICK TO UNMUTE", palette.outline_faint)
    } else {
        ("MIC ON", "CLICK TO MUTE", palette.outline)
    };
    col()
        .w_full()
        .h_full()
        .child(
            row()
                .w_full()
                .h(ROW_HEIGHT)
                .px(tokens::NOTHING_ROW_PADDING)
                .gap(tokens::NOTHING_GAP)
                .border_sides(
                    [0.0, 0.0, tokens::NOTHING_HAIRLINE_WIDTH, 0.0],
                    tokens::NOTHING_HAIRLINE_FAINT,
                )
                .items_center()
                .child(
                    el().key("calls-mic")
                        .size(tokens::NOTHING_ROW_ICON, tokens::NOTHING_ROW_ICON)
                        .radius(tokens::NOTHING_RADIUS_CHIP)
                        .fill(tokens::TRANSPARENT)
                        .border(tokens::NOTHING_HAIRLINE_WIDTH, tokens::NOTHING_HAIRLINE)
                        .hover(tokens::NOTHING_HOVER)
                        .hover_motion(tokens::NOTHING_FADE, tokens::NOTHING_FADE)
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
                        .press_motion(tokens::NOTHING_FADE, tokens::NOTHING_FADE)
                        .child(icon(&icons_nothing::MIC, tokens::NOTHING_MINI_GLYPH).color(color)),
                )
                .child(
                    text("MIC TEST")
                        .font(tokens::NOTHING_CAPTION_TEXT)
                        .color(palette.outline_secondary),
                )
                .child(el().grow(1.0))
                .child(
                    text(label)
                        .key("calls-mic-label")
                        .font(tokens::NOTHING_CAPTION_TEXT)
                        .color(color),
                )
                .child(
                    text(hint)
                        .font(tokens::NOTHING_CAPTION_TEXT)
                        .color(palette.outline_faint),
                ),
        )
        .child(device_row(
            state,
            "calls-output",
            &icons_nothing::HEADPHONES,
            "SYSTEM OUTPUT",
            output_status(state),
        ))
        .child(device_row(
            state,
            "calls-input",
            &icons_nothing::MIC,
            "DEFAULT MICROPHONE",
            String::from("UNAVAILABLE"),
        ))
}

/// One hairline device row with a disabled Test action.
fn device_row(
    state: &NotchState,
    key: &'static str,
    glyph: &'static openotch_ui::rune::Icon,
    name: &'static str,
    detail: String,
) -> El {
    let palette = state.palette();
    row()
        .key(key)
        .w_full()
        .h(ROW_HEIGHT)
        .px(tokens::NOTHING_ROW_PADDING)
        .gap(tokens::NOTHING_GAP)
        .border_sides(
            [0.0, 0.0, tokens::NOTHING_HAIRLINE_WIDTH, 0.0],
            tokens::NOTHING_HAIRLINE_FAINT,
        )
        .items_center()
        .child(icon(glyph, tokens::NOTHING_TILE_GLYPH).color(palette.outline_secondary))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(tokens::NOTHING_TIGHT_GAP)
                .child(
                    text(name)
                        .font(tokens::NOTHING_SANS_BODY)
                        .color(palette.outline)
                        .truncate(),
                )
                .child(
                    text(detail)
                        .font(tokens::NOTHING_CAPTION_TEXT)
                        .color(palette.outline_faint)
                        .truncate(),
                ),
        )
        .child(
            el().key(format!("{key}-test"))
                .h(tokens::NOTHING_CHIP_H)
                .px(tokens::NOTHING_ROW_PADDING)
                .radius(tokens::NOTHING_RADIUS_CHIP)
                .fill(tokens::TRANSPARENT)
                .border(
                    tokens::NOTHING_HAIRLINE_WIDTH,
                    tokens::NOTHING_HAIRLINE_FAINT,
                )
                .center()
                .role("button")
                .label_static("Test sound (unavailable)")
                .focusable(false)
                .disabled(true)
                .child(
                    text("TEST")
                        .font(tokens::NOTHING_CAPTION_TEXT)
                        .color(palette.outline_faint),
                ),
        )
}

/// The real output endpoint status, or its honest absence.
fn output_status(state: &NotchState) -> String {
    if state.audio.available {
        format!(
            "{} · {}",
            state.audio.volume_label(),
            state.audio.state_label().to_ascii_uppercase()
        )
    } else {
        String::from("UNAVAILABLE")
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
            theme: Theme::Nthing,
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
                "Nothing shelf file row {index} is a drag-out source"
            );
            assert_eq!(
                row.fill,
                tokens::TRANSPARENT,
                "an idle Nothing shelf row {index} keeps its transparent fill"
            );
        }
        for key in ["shelf-reveal-0", "shelf-remove-0", "shelf-drop-list"] {
            assert!(
                !element(&rt, key).drag_out,
                "Nothing {key} stays a click or drop target, not a drag source"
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
            tokens::TRANSPARENT,
            "the row beside the drag keeps its transparent fill"
        );
        assert_eq!(
            element(&rt, "shelf-file-1").fill,
            tokens::NOTHING_GLASS_RAISED,
            "the dragged Nothing row takes the white raised wash"
        );
    }
}
