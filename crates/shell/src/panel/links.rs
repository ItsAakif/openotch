//! The iOS Quick links tab: saved pages, the add tile and the inline address
//! field.
//!
//! Links live in memory only. Adding one parses the address, derives a short
//! host title and a one-letter mark, and never opens a network connection or
//! pretends the page is signed in. The newest three cards fit inside the panel;
//! the dashed tile below them opens the inline field.

use openotch_ui::rune::tok::{motion, type_};
use openotch_ui::rune::{Color, El, Key, TextEdit, col, el, icon, row, text, text_input};
use openotch_ui::{components, icons_ios, icons_material, tokens};

use crate::notch::NotchState;

use super::footer_hint;

/// The number of saved links kept and drawn. Three cards fit one row above the
/// add tile without clipping the footer.
pub const MAX_LINKS: usize = 3;

/// One saved page: its short title, address and one-letter mark.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuickLink {
    /// The host without `www.`, used as the card title.
    pub title: String,
    /// The normalised `scheme://host/path` address.
    pub url: String,
    /// The leading letter drawn on the coloured mark tile.
    pub mark: String,
}

impl QuickLink {
    /// Parse an address typed into the inline field.
    ///
    /// A bare host gets `https://`, `www.` is dropped from the title, and a
    /// query or fragment never becomes part of the host. Invalid input returns
    /// `None`; this function performs no lookup and no network work.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
            return None;
        }
        let (scheme, rest) = match trimmed.split_once("://") {
            Some((scheme, rest)) => {
                let scheme = scheme.to_ascii_lowercase();
                if scheme != "http" && scheme != "https" {
                    return None;
                }
                (scheme, rest)
            }
            None => (String::from("https"), trimmed),
        };
        let authority = rest.split(['/', '?', '#']).next()?.trim();
        if authority.is_empty() {
            return None;
        }
        let host = authority.rsplit('@').next()?.split(':').next()?.trim();
        if host.is_empty() || host.starts_with('.') || host.ends_with('.') || !host.contains('.') {
            return None;
        }
        let url = format!("{scheme}://{rest}")
            .trim_end_matches('/')
            .to_string();
        let title = host
            .strip_prefix("www.")
            .unwrap_or(host)
            .to_ascii_lowercase();
        let mark = title
            .chars()
            .find(|letter| char::is_alphanumeric(*letter))
            .map(|letter| letter.to_ascii_uppercase().to_string())
            .unwrap_or_else(|| String::from("#"));
        Some(Self { title, url, mark })
    }
}

/// The in-memory Quick links book and its inline editor.
#[derive(Clone, Default)]
pub struct LinkBook {
    /// The newest links first.
    pub links: Vec<QuickLink>,
    /// The inline address field.
    pub draft: TextEdit,
    /// Whether the inline field is showing.
    pub editing: bool,
    /// Whether the last submit was rejected.
    pub error: bool,
}

impl LinkBook {
    /// Open the inline field with a clean draft.
    pub fn begin(&mut self) {
        self.draft.clear();
        self.error = false;
        self.editing = true;
    }

    /// Close the inline field and discard the draft.
    pub fn cancel(&mut self) {
        self.draft.clear();
        self.error = false;
        self.editing = false;
    }

    /// Add the address in the draft, or mark the field as invalid.
    ///
    /// A duplicate address moves to the front instead of appearing twice.
    /// Returns `true` when a card was added.
    pub fn submit(&mut self) -> bool {
        let Some(link) = QuickLink::parse(&self.draft.text) else {
            self.error = true;
            return false;
        };
        self.links.retain(|saved| saved.url != link.url);
        self.links.insert(0, link);
        self.links.truncate(MAX_LINKS);
        self.draft.clear();
        self.error = false;
        self.editing = false;
        true
    }
}

/// The Quick links tab: the saved cards, then the dashed add tile or editor.
pub(super) fn panel(state: &NotchState) -> El {
    let empty = state.links.links.is_empty();
    let mut column = col()
        .key("links-panel")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::CARD_GAP);
    if !empty {
        column = column.child(link_row(state));
    }
    if state.links.editing {
        column = column.child(link_editor(state));
    } else {
        column = column.child(link_add_tile(state, empty));
    }
    column
}

/// The row of saved cards: one mark, host title and address per card.
fn link_row(state: &NotchState) -> El {
    let mut cards = row().w_full().h(64.0).gap(tokens::CARD_GAP);
    for (index, link) in state.links.links.iter().take(MAX_LINKS).enumerate() {
        cards = cards.child(link_card(state, index, link));
    }
    cards
}

/// One saved-page card with its colour mark.
fn link_card(state: &NotchState, index: usize, link: &QuickLink) -> El {
    let tint = link_tint(index);
    let palette = state.palette();
    let mut card = if palette.no_border {
        el().radius(tokens::MATERIAL_CARD_RADIUS)
            .fill(palette.raised)
    } else {
        components::tile(state.surface.hover())
    };
    card = card
        .key(format!("link-card-{index}"))
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .padding(tokens::CONTROL_PADDING)
        .child(
            row()
                .w_full()
                .h_full()
                .gap(tokens::CARD_GAP)
                .items_center()
                .child(
                    el().size(tokens::ICON_CHIP_SIZE, tokens::ICON_CHIP_SIZE)
                        .radius(tokens::ICON_CHIP_RADIUS)
                        .fill(tint.alpha(tokens::CHIP_TINT_ALPHA))
                        .center()
                        .child(text(link.mark.clone()).font(type_::BODY).color(tint)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(tokens::SETTINGS_ROW_TEXT_GAP)
                        .child(
                            text(link.title.clone())
                                .key(format!("link-title-{index}"))
                                .font(tokens::CARD_TITLE_TEXT)
                                .color(palette.outline)
                                .truncate(),
                        )
                        .child(
                            text(link.url.clone())
                                .key(format!("link-url-{index}"))
                                .font(tokens::CAPTION_TEXT)
                                .color(palette.outline_secondary)
                                .truncate(),
                        ),
                ),
        );
    card
}

/// The `+ Add a site` tile. iOS keeps the dashed drop target; Material uses a
/// tonal stadium card with the same honest action and copy.
fn link_add_tile(state: &NotchState, fill: bool) -> El {
    let palette = state.palette();
    let mut tile = if palette.no_border {
        el().radius(tokens::MATERIAL_CARD_RADIUS)
            .fill(palette.hover)
            .padding(tokens::CONTROL_PADDING)
    } else {
        components::dashed_card()
    };
    tile = tile
        .key("links-add")
        .w_full()
        .min_h(48.0)
        .center()
        .role("button")
        .label_static("Add a site")
        .focusable(true)
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .on_press_tx(|state: &mut NotchState, tx| {
            state.links.begin();
            tx.focus_when_shown("links-input", true);
        })
        .child(
            row()
                .gap(tokens::CHIP_LABEL_GAP)
                .items_center()
                .child(if palette.no_border {
                    icon(&icons_material::GLOBE, tokens::MATERIAL_TILE_GLYPH)
                        .color(palette.outline_secondary)
                } else {
                    icon(&icons_ios::PLUS_ICON, tokens::ICON_CHIP_GLYPH)
                        .color(tokens::TEXT_SECONDARY)
                })
                .child(
                    text("Add a site")
                        .font(type_::BODY)
                        .color(palette.outline_secondary),
                ),
        );
    if fill { tile.grow(1.0) } else { tile }
}

/// The inline address field with Add and Cancel.
fn link_editor(state: &NotchState) -> El {
    let placeholder = if state.links.error {
        "Enter a page address like example.com"
    } else {
        "Paste a page address"
    };
    let palette = state.palette();
    let editor = if palette.no_border {
        el().radius(tokens::MATERIAL_CARD_RADIUS)
            .fill(palette.raised)
            .padding(tokens::CONTROL_PADDING)
    } else {
        components::dashed_card()
    };
    editor
        .key("links-editor")
        .w_full()
        .min_h(48.0)
        .center()
        .child(
            row()
                .w_full()
                .gap(tokens::CARD_GAP)
                .items_center()
                .child(
                    text_input(&state.links.draft, tokens::SETTINGS_SEARCH_TEXT)
                        .key("links-input")
                        .grow(1.0)
                        .min_w(0.0)
                        .h(tokens::CONTROL_HEIGHT)
                        .radius(if palette.no_border {
                            tokens::MATERIAL_CHIP_RADIUS
                        } else {
                            tokens::CONTROL_RADIUS
                        })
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
                .child(editor_button(state, "links-add-site", "Add", true))
                .child(editor_button(state, "links-cancel", "Cancel", false)),
        )
}

/// One compact editor chip.
fn editor_button(state: &NotchState, key: &'static str, label: &'static str, primary: bool) -> El {
    let palette = state.palette();
    let (fill, color) = if primary {
        (palette.selected, palette.on_selected)
    } else {
        (palette.hover, palette.outline_secondary)
    };
    el().key(key)
        .h(if palette.no_border {
            tokens::MATERIAL_CHIP_HEIGHT
        } else {
            tokens::CONTROL_HEIGHT
        })
        .px(tokens::CONTROL_PADDING)
        .radius(if palette.no_border {
            tokens::MATERIAL_CHIP_RADIUS
        } else {
            palette.chip_radius
        })
        .fill(fill)
        .center()
        .role("button")
        .label_static(label)
        .focusable(true)
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .on_press(move |state: &mut NotchState| {
            if primary {
                state.links.submit();
            } else {
                state.links.cancel();
            }
        })
        .child(text(label).font(tokens::PILL_TEXT).color(color))
}

/// The Quick links footer hint.
pub(super) fn footer() -> El {
    footer_hint().child(
        text("Add a site: any page, signed in, one click away.")
            .font(tokens::STATUS_TEXT)
            .color(tokens::TEXT_SECONDARY),
    )
}

/// The three mark tints keep neighbouring cards distinct with existing accents.
fn link_tint(index: usize) -> Color {
    match index % 3 {
        0 => tokens::ACCENT_BLUE,
        1 => tokens::ACCENT_GREEN,
        _ => tokens::ACCENT_PURPLE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bare_hosts_get_https_and_a_clean_title() {
        let link = QuickLink::parse("  www.Example.com/path?q=1#top  ").expect("valid address");
        assert_eq!(link.title, "example.com");
        assert_eq!(link.url, "https://www.Example.com/path?q=1#top");
        assert_eq!(link.mark, "E");

        let bare = QuickLink::parse("docs.rs").expect("bare host");
        assert_eq!(bare.url, "https://docs.rs");
        assert_eq!(bare.title, "docs.rs");
    }

    #[test]
    fn invalid_addresses_are_rejected_without_a_lookup() {
        for raw in [
            "",
            "   ",
            "not a url",
            "https://",
            "ftp://example.com",
            "localhost",
        ] {
            assert!(QuickLink::parse(raw).is_none(), "{raw:?} must be rejected");
        }
    }

    #[test]
    fn submitting_adds_dedupes_and_keeps_the_newest_three() {
        let mut book = LinkBook::default();
        for address in [
            "a.example.com",
            "b.example.com",
            "c.example.com",
            "d.example.com",
        ] {
            book.draft = TextEdit::new(address);
            assert!(book.submit());
        }
        assert_eq!(book.links.len(), MAX_LINKS);
        assert_eq!(book.links[0].title, "d.example.com");
        assert!(!book.editing);

        book.draft = TextEdit::new("https://b.example.com");
        assert!(book.submit());
        assert_eq!(book.links.len(), MAX_LINKS);
        assert_eq!(book.links[0].title, "b.example.com");
        assert_eq!(
            book.links
                .iter()
                .filter(|link| link.title == "b.example.com")
                .count(),
            1,
            "a duplicate address moves to the front instead of repeating"
        );
    }

    #[test]
    fn an_invalid_submit_keeps_the_field_open_with_an_error() {
        let mut book = LinkBook::default();
        book.begin();
        book.draft = TextEdit::new("still not a url");
        assert!(!book.submit());
        assert!(book.editing);
        assert!(book.error);
        assert!(book.links.is_empty());
    }
}
