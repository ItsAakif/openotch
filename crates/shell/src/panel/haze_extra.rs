//! The long-form Haze tabs: Clipboard, Quick links, Notifications, Shelf, Calls
//! and the Headphones placeholder.
//!
//! Each tab fills the same 4 x 2 bento band as the simple tabs and keeps the
//! actions of the other skins: copy and pin, add links, the clock-times switch,
//! the local mic test and the honest missing-port rows.

use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{El, Key, ScrollSpec, col, el, icon, row, text, text_input};
use openotch_ui::{components, icons_haze, tokens};

use openotch_platform::clipboard::ClipboardWrite;

use crate::clipboard::{ClipboardEntry, ClipboardFilter};
use crate::notch::{NotchState, PanelTab};

use super::haze::{bento, empty};

/// Maximum clipboard rows shown in the Haze bento tile.
const CLIPBOARD_ROWS: usize = 3;

/// The content of one long-form Haze tab.
pub(super) fn content(state: &NotchState, panel: PanelTab) -> El {
    match panel {
        PanelTab::Clipboard => clipboard(state),
        PanelTab::Links => links(state),
        PanelTab::Notifications => notifications(state),
        PanelTab::Shelf => shelf(state),
        PanelTab::Calls => calls(state),
        PanelTab::Headphones => empty(
            state,
            &icons_haze::HEADPHONES,
            "Not built",
            "Audio output port not built",
        ),
        // The simple tabs never route here.
        _ => empty(state, &icons_haze::MORE, "Not built", "No port yet"),
    }
}

/// The Clipboard tab: a filter row and up to three compact copy rows.
fn clipboard(state: &NotchState) -> El {
    if state.clipboard.is_empty() {
        return empty(
            state,
            &icons_haze::CLIPBOARD,
            "Nothing copied yet",
            "Copy text in any app",
        );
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
    let mut list = col().w_full().grow(1.0).min_h(0.0).gap(tokens::TAB_DOT_GAP);
    let mut matched = false;
    for (index, entry) in state
        .clipboard
        .filtered(state.clipboard_filter, CLIPBOARD_ROWS)
        .enumerate()
    {
        matched = true;
        list = list.child(clipboard_row(state, index, entry));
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
    bento(state, "haze-clipboard", 4, 2)
        .padding(tokens::HAZE_TILE_PADDING)
        .child(
            col()
                .w_full()
                .h_full()
                .gap(tokens::CARD_GAP)
                .child(header)
                .child(body),
        )
}

/// A compact filter chip inside the Clipboard tile.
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
        .h(tokens::HAZE_CHIP_HEIGHT)
        .px(tokens::CONTROL_PADDING)
        .radius(tokens::CONTROL_RADIUS)
        .fill(fill)
        .hover(tokens::HAZE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
        .role("button")
        .label_static(label)
        .checked(selected)
        .focusable(true)
        .on_press(move |s: &mut NotchState| s.clipboard_filter = filter)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(text(label).font(tokens::HAZE_CAPTION_TEXT).color(color))
}

/// A small text chip used by Clear and the editor.
fn text_chip(state: &NotchState, key: &'static str, label: &'static str, primary: bool) -> El {
    let palette = state.palette();
    let (fill, color) = if primary {
        (palette.selected, palette.on_selected)
    } else {
        (palette.hover, palette.outline_secondary)
    };
    el().key(key)
        .h(tokens::HAZE_CHIP_HEIGHT)
        .px(tokens::CONTROL_PADDING)
        .radius(tokens::CONTROL_RADIUS)
        .fill(fill)
        .hover(tokens::HAZE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
        .role("button")
        .label_static(label)
        .focusable(true)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(text(label).font(tokens::HAZE_CAPTION_TEXT).color(color))
}

/// One compact clipboard row: a leading glyph or thumbnail, one line of text,
/// and the pin button. Pressing the row copies its payload.
fn clipboard_row(state: &NotchState, index: usize, entry: &ClipboardEntry) -> El {
    let write = match entry {
        ClipboardEntry::Text { text, .. } => ClipboardWrite::Text(text.clone()),
        ClipboardEntry::Image { dib, .. } => ClipboardWrite::Dib(dib.clone()),
    };
    let palette = state.palette();
    row()
        .key(format!("clipboard-row-{index}"))
        .w_full()
        .min_h(tokens::HAZE_CHIP_HEIGHT)
        .px(tokens::CONTROL_PADDING)
        .gap(tokens::CARD_GAP)
        .radius(tokens::CONTROL_RADIUS)
        .fill(palette.hover)
        .hover(tokens::HAZE_HOVER)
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
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(clipboard_leading(state, entry, index))
        .child(clipboard_label(entry, index))
        .child(clipboard_pin(state, index, entry))
}

/// The leading glyph or 24 pt thumbnail of a clipboard row.
fn clipboard_leading(state: &NotchState, entry: &ClipboardEntry, index: usize) -> El {
    match entry {
        ClipboardEntry::Text { .. } => {
            icon(&icons_haze::CLIPBOARD, tokens::HAZE_TILE_GLYPH).color(tokens::ACCENT_BLUE)
        }
        ClipboardEntry::Image {
            thumb: Some(art), ..
        } => el()
            .key(format!("clipboard-thumb-{index}"))
            .size(tokens::SMALL_CHIP_SIZE, tokens::SMALL_CHIP_SIZE)
            .radius(tokens::CONTROL_RADIUS)
            .clip_rounded(tokens::CONTROL_RADIUS)
            .child(
                art.el()
                    .size(tokens::SMALL_CHIP_SIZE, tokens::SMALL_CHIP_SIZE),
            ),
        ClipboardEntry::Image { thumb: None, .. } => el()
            .key(format!("clipboard-thumb-{index}"))
            .size(tokens::SMALL_CHIP_SIZE, tokens::SMALL_CHIP_SIZE)
            .radius(tokens::CONTROL_RADIUS)
            .fill(state.palette().hover)
            .center()
            .child(icon(&icons_haze::CLIPBOARD, tokens::HAZE_RAIL_GLYPH).color(tokens::TEXT_FAINT)),
    }
}

/// The one-line title of a clipboard row.
fn clipboard_label(entry: &ClipboardEntry, index: usize) -> El {
    match entry {
        ClipboardEntry::Text {
            text: entry_text, ..
        } => text(entry_text.clone())
            .key(format!("clipboard-{index}"))
            .grow(1.0)
            .min_w(0.0)
            .font(tokens::HAZE_CAPTION_TEXT)
            .color(tokens::TEXT_PRIMARY)
            .truncate(),
        ClipboardEntry::Image { width, height, .. } => text(format!("Image {width} x {height}"))
            .key(format!("clipboard-{index}"))
            .grow(1.0)
            .min_w(0.0)
            .font(tokens::HAZE_CAPTION_TEXT)
            .color(tokens::TEXT_PRIMARY)
            .truncate(),
    }
}

/// The small pin toggle at the right of a row.
fn clipboard_pin(state: &NotchState, index: usize, entry: &ClipboardEntry) -> El {
    let pinned = entry.is_pinned();
    let id = entry.id();
    let palette = state.palette();
    let (fill, color) = if pinned {
        (
            palette.accent.alpha(tokens::CHIP_TINT_ALPHA),
            palette.accent,
        )
    } else {
        (tokens::TRANSPARENT, palette.outline_secondary)
    };
    el().key(format!("clipboard-pin-{index}"))
        .size(tokens::SMALL_CHIP_SIZE, tokens::SMALL_CHIP_SIZE)
        .radius(tokens::CONTROL_RADIUS)
        .fill(fill)
        .hover(tokens::HAZE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
        .role("button")
        .label_static(if pinned { "Unpin" } else { "Pin" })
        .checked(pinned)
        .focusable(true)
        .on_press(move |s: &mut NotchState| s.clipboard.toggle_pin(id))
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(icon(&icons_haze::PIN, tokens::HAZE_RAIL_GLYPH).color(color))
}

/// A compact empty state inside a bento tile.
fn inline_empty(
    state: &NotchState,
    glyph: &'static openotch_ui::rune::Icon,
    title: &'static str,
    hint: &'static str,
) -> El {
    let palette = state.palette();
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .items_center()
        .justify_center()
        .gap(tokens::TAB_DOT_GAP)
        .child(icon(glyph, tokens::HAZE_TILE_GLYPH).color(palette.outline_faint))
        .child(
            text(title)
                .font(tokens::HAZE_TILE_TITLE_TEXT)
                .color(palette.outline),
        )
        .child(
            text(hint)
                .font(tokens::HAZE_CAPTION_TEXT)
                .color(palette.outline_secondary),
        )
}

/// The Quick links tab: three 1 x 2 cards and the add tile, or the inline
/// editor when it is open.
fn links(state: &NotchState) -> El {
    if state.links.editing {
        return link_editor(state);
    }
    if state.links.links.is_empty() {
        let palette = state.palette();
        return bento(state, "links-add", 4, 2)
            .center()
            .role("button")
            .label_static("Add a site")
            .focusable(true)
            .hover(tokens::HAZE_HOVER)
            .hover_motion(motion::SNAPPY, motion::SNAPPY)
            .press_motion(motion::SNAPPY, motion::SNAPPY)
            .press_scale(tokens::PRESS_SCALE)
            .on_press_tx(|s: &mut NotchState, tx| {
                s.links.begin();
                tx.focus_when_shown("links-input", true);
            })
            .child(
                col()
                    .items_center()
                    .justify_center()
                    .gap(tokens::CARD_GAP)
                    .child(
                        el().size(tokens::EMPTY_PLATE_SIZE, tokens::EMPTY_PLATE_SIZE)
                            .radius(tokens::EMPTY_PLATE_SIZE / 2.0)
                            .fill(palette.accent.alpha(tokens::CHIP_TINT_ALPHA))
                            .center()
                            .child(
                                icon(&icons_haze::PLUS, tokens::EMPTY_PLATE_GLYPH)
                                    .color(palette.accent),
                            ),
                    )
                    .child(
                        text("No saved pages")
                            .font(tokens::HAZE_TILE_TITLE_TEXT)
                            .color(palette.outline),
                    )
                    .child(
                        text("Add a site to keep it close")
                            .font(tokens::HAZE_CAPTION_TEXT)
                            .color(palette.outline_secondary),
                    ),
            );
    }
    let mut cards = row().w_full().h_full().gap(tokens::HAZE_GAP);
    for (index, link) in state.links.links.iter().take(3).enumerate() {
        cards = cards.child(link_card(state, index, link));
    }
    cards.child(link_add_tile(state))
}

/// One 1 x 2 saved-page card.
fn link_card(state: &NotchState, index: usize, link: &crate::panel::links::QuickLink) -> El {
    let palette = state.palette();
    let tint = link_tint(index);
    bento(state, format!("link-card-{index}"), 1, 2)
        .padding(tokens::HAZE_TILE_PADDING)
        .child(
            col()
                .w_full()
                .h_full()
                .gap(tokens::CARD_GAP)
                .child(
                    el().size(tokens::ICON_CHIP_SIZE, tokens::ICON_CHIP_SIZE)
                        .radius(tokens::CONTROL_RADIUS)
                        .fill(tint.alpha(tokens::CHIP_TINT_ALPHA))
                        .center()
                        .child(
                            text(link.mark.clone())
                                .font(tokens::HAZE_TILE_TITLE_TEXT)
                                .color(tint),
                        ),
                )
                .child(
                    text(link.title.clone())
                        .key(format!("link-title-{index}"))
                        .font(tokens::HAZE_TILE_TITLE_TEXT)
                        .color(palette.outline)
                        .truncate(),
                )
                .child(
                    text(link.url.clone())
                        .key(format!("link-url-{index}"))
                        .font(tokens::HAZE_CAPTION_TEXT)
                        .color(palette.outline_secondary)
                        .truncate(),
                ),
        )
}

/// The 1 x 2 add tile at the end of a populated link row.
fn link_add_tile(state: &NotchState) -> El {
    let palette = state.palette();
    bento(state, "links-add", 1, 2)
        .center()
        .role("button")
        .label_static("Add a site")
        .focusable(true)
        .hover(tokens::HAZE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .on_press_tx(|s: &mut NotchState, tx| {
            s.links.begin();
            tx.focus_when_shown("links-input", true);
        })
        .child(
            col()
                .items_center()
                .justify_center()
                .gap(tokens::TAB_DOT_GAP)
                .child(icon(&icons_haze::PLUS, tokens::HAZE_TILE_GLYPH).color(palette.outline))
                .child(
                    text("Add")
                        .font(tokens::HAZE_CAPTION_TEXT)
                        .color(palette.outline),
                ),
        )
}

/// The full-band inline address editor.
fn link_editor(state: &NotchState) -> El {
    let palette = state.palette();
    let placeholder = if state.links.error {
        "Enter a page address like example.com"
    } else {
        "Paste a page address"
    };
    bento(state, "links-editor", 4, 2)
        .padding(tokens::HAZE_TILE_PADDING)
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
                        .radius(tokens::CONTROL_RADIUS)
                        .fill(palette.hover)
                        .px(tokens::CONTROL_PADDING)
                        .single_line()
                        .placeholder(placeholder, tokens::TEXT_FAINT)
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
    if state.notifications.is_empty() {
        return empty(
            state,
            &icons_haze::BELL,
            "No notifications yet",
            "Notification port not built",
        );
    }
    let palette = state.palette();
    let mut list = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::TAB_DOT_GAP)
        .scroll(ScrollSpec::default());
    for (index, entry) in state.notifications.entries().iter().enumerate() {
        list = list.child(notification_row(state, index, entry));
    }
    bento(state, "haze-notifications", 4, 2)
        .padding(tokens::HAZE_TILE_PADDING)
        .child(
            col()
                .w_full()
                .h_full()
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
                                .font(tokens::HAZE_CAPTION_TEXT)
                                .color(palette.outline_secondary),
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
                .child(list),
        )
}

/// One compact notification row.
fn notification_row(
    state: &NotchState,
    index: usize,
    entry: &crate::panel::notifications::NotificationEntry,
) -> El {
    let palette = state.palette();
    row()
        .key(format!("notification-row-{index}"))
        .w_full()
        .min_h(tokens::HAZE_CHIP_HEIGHT)
        .px(tokens::CONTROL_PADDING)
        .gap(tokens::CARD_GAP)
        .radius(tokens::CONTROL_RADIUS)
        .fill(palette.hover)
        .items_center()
        .child(icon(&icons_haze::BELL, tokens::HAZE_RAIL_GLYPH).color(tokens::ACCENT_AMBER))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(
                    text(entry.title.clone())
                        .font(tokens::HAZE_CAPTION_TEXT)
                        .color(palette.outline)
                        .truncate(),
                )
                .child(
                    text(entry.detail.clone())
                        .font(tokens::HAZE_CAPTION_TEXT)
                        .color(palette.outline_secondary)
                        .truncate(),
                ),
        )
        .child(
            text(entry.time_label(state.notifications_clock_times))
                .key(format!("notification-time-{index}"))
                .font(tokens::HAZE_CAPTION_TEXT)
                .color(palette.outline_faint),
        )
}

/// The Shelf tab: the honest drop zone and the disabled phone handoff.
fn shelf(state: &NotchState) -> El {
    let palette = state.palette();
    bento(state, "haze-shelf", 4, 2).center().child(
        col()
            .items_center()
            .justify_center()
            .gap(tokens::TAB_DOT_GAP)
            .child(
                el().size(tokens::ICON_CHIP_SIZE, tokens::ICON_CHIP_SIZE)
                    .radius(tokens::ICON_CHIP_SIZE / 2.0)
                    .fill(tokens::ACCENT_BLUE.alpha(tokens::CHIP_TINT_ALPHA))
                    .center()
                    .child(
                        icon(&icons_haze::FOLDER, tokens::ICON_CHIP_GLYPH)
                            .color(tokens::ACCENT_BLUE),
                    ),
            )
            .child(
                text("Drop files here")
                    .font(tokens::HAZE_TILE_TITLE_TEXT)
                    .color(palette.outline),
            )
            .child(
                text("They wait here until you need them")
                    .font(tokens::HAZE_CAPTION_TEXT)
                    .color(palette.outline_secondary),
            )
            .child(
                row()
                    .h(tokens::HAZE_CHIP_HEIGHT)
                    .px(tokens::CONTROL_PADDING)
                    .gap(tokens::TAB_DOT_GAP)
                    .radius(tokens::CONTROL_RADIUS)
                    .fill(palette.hover)
                    .items_center()
                    .role("button")
                    .label_static("Send to phone · LAN not built")
                    .focusable(false)
                    .disabled(true)
                    .child(
                        icon(&icons_haze::PHONE, tokens::HAZE_RAIL_GLYPH)
                            .color(palette.outline_faint),
                    )
                    .child(
                        text("Send to phone")
                            .font(tokens::HAZE_CAPTION_TEXT)
                            .color(palette.outline_faint),
                    ),
            ),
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
                    String::from("Input port not built"),
                )),
        )
}

/// The 2 x 2 local mic test orb.
fn mic_tile(state: &NotchState) -> El {
    let palette = state.palette();
    let (label, hint, glyph_color) = if state.calls.muted {
        ("Mic off", "Click to unmute", tokens::ACCENT_RED)
    } else {
        ("Mic on", "Click to mute", palette.outline)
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
                    .fill(palette.hover)
                    .hover(tokens::HAZE_HOVER)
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
                    .font(tokens::HAZE_TILE_TITLE_TEXT)
                    .color(palette.outline),
            )
            .child(
                text(hint)
                    .key("calls-mic-hint")
                    .font(tokens::HAZE_CAPTION_TEXT)
                    .color(palette.outline_secondary),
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
    let palette = state.palette();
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
                                .font(tokens::HAZE_TILE_TITLE_TEXT)
                                .color(palette.outline)
                                .truncate(),
                        )
                        .child(
                            text(detail)
                                .font(tokens::HAZE_CAPTION_TEXT)
                                .color(palette.outline_faint)
                                .truncate(),
                        ),
                )
                .child(
                    el().key(format!("{key}-test"))
                        .h(tokens::HAZE_CHIP_HEIGHT)
                        .px(tokens::CONTROL_PADDING)
                        .radius(tokens::CONTROL_RADIUS)
                        .fill(palette.hover)
                        .center()
                        .role("button")
                        .label_static("Test · sound test not built")
                        .focusable(false)
                        .disabled(true)
                        .child(
                            text("Test")
                                .font(tokens::HAZE_CAPTION_TEXT)
                                .color(tokens::TEXT_FAINT),
                        ),
                ),
        )
}

/// The real output endpoint status, or its honest absence.
fn output_status(state: &NotchState) -> String {
    if state.audio.available {
        format!(
            "{} · {} · test not built",
            state.audio.volume_label(),
            state.audio.state_label()
        )
    } else {
        String::from("Unavailable · test not built")
    }
}
