//! The Links tab: saved pages, the add tile and the inline address field.
//!
//! Saved links live in memory until the app persists them; this module owns
//! validation, bounded storage and the restore/snapshot hooks. An address must
//! normalise to an `http` or `https` page on a dotted host, titles are trimmed
//! and bounded, and the book holds at most [`MAX_LINKS`] entries. Opening a row
//! asks the system browser through Rune's `open_url`; nothing here fetches a
//! page or pretends the user is signed in.

use openotch_ui::rune::tok::{motion, type_};
use openotch_ui::rune::{
    Align, Color, El, Key, TextEdit, Tx, col, el, icon, row, text, text_input,
};
use openotch_ui::{components, icons_ios, icons_material, ios_tokens, tokens};
use serde::{Deserialize, Serialize};

use crate::notch::NotchState;

use super::footer_hint;

/// The number of saved links the book keeps; older entries beyond this bound
/// drop when a new page is added.
pub const MAX_LINKS: usize = 32;

/// Longest saved page title, in Unicode scalar values.
pub const MAX_LINK_TITLE_CHARS: usize = 80;

/// Longest accepted page address, in bytes.
pub const MAX_LINK_URL_BYTES: usize = 2048;

/// One persisted page link: its display title and validated address.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedLink {
    /// The page title shown on the row.
    pub title: String,
    /// The normalised `http://` or `https://` address.
    pub url: String,
}

/// One saved page: its short title, address and one-letter mark.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuickLink {
    /// The title shown on the card.
    pub title: String,
    /// The normalised `scheme://host/path` address.
    pub url: String,
    /// The leading letter drawn on the coloured mark tile.
    pub mark: String,
}

impl QuickLink {
    /// Parse an address typed into the inline field.
    ///
    /// A bare host gets `https://`, `www.` is dropped from the derived title,
    /// and a query or fragment never becomes part of the host. Invalid input
    /// returns `None`; this function performs no lookup and no network work.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        Self::from_parts(raw, None)
    }

    /// Build one validated link from an address and an optional title.
    ///
    /// Only `http` and `https` addresses with a dotted host are accepted. The
    /// title is trimmed and bounded; an empty title falls back to the host.
    #[must_use]
    pub fn from_parts(raw: &str, title: Option<&str>) -> Option<Self> {
        let (url, host_title, default_mark) = normalize_url(raw)?;
        let (title, mark) = match title.and_then(sanitize_title) {
            Some(title) => {
                let mark = mark_for(&title);
                (title, mark)
            }
            None => (host_title, default_mark),
        };
        Some(Self { title, url, mark })
    }

    /// The persisted `(title, url)` form of this link.
    #[must_use]
    pub fn to_saved(&self) -> SavedLink {
        SavedLink {
            title: self.title.clone(),
            url: self.url.clone(),
        }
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
    /// Whether a user edit has not yet been reported to the shell poll.
    dirty: bool,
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
        self.insert_front(link);
        self.draft.clear();
        self.error = false;
        self.editing = false;
        true
    }

    /// Add one validated link with an optional title, newest first.
    ///
    /// Returns `false` for an invalid or non-http(s) address.
    pub fn add(&mut self, raw_url: &str, title: Option<&str>) -> bool {
        let Some(link) = QuickLink::from_parts(raw_url, title) else {
            return false;
        };
        self.insert_front(link);
        true
    }

    /// Remove the link at `index`, reporting whether one was removed.
    pub fn remove(&mut self, index: usize) -> bool {
        if index >= self.links.len() {
            return false;
        }
        self.links.remove(index);
        self.dirty = true;
        true
    }

    /// Replace the title of the link at `index`.
    ///
    /// The title is trimmed and bounded; an empty title falls back to the
    /// stored address host. Invalid indexes and unchanged titles return `false`.
    pub fn set_title(&mut self, index: usize, title: &str) -> bool {
        let Some(link) = self.links.get(index) else {
            return false;
        };
        let fallback = normalize_url(&link.url).map(|(_, host, _)| host);
        let next_title = sanitize_title(title)
            .or(fallback)
            .unwrap_or_else(|| link.title.clone());
        let mark = mark_for(&next_title);
        let Some(link) = self.links.get_mut(index) else {
            return false;
        };
        let changed = link.title != next_title || link.mark != mark;
        link.title = next_title;
        link.mark = mark;
        if changed {
            self.dirty = true;
        }
        changed
    }

    /// Replace the address and title of the link at `index`.
    ///
    /// The new address must validate as `http`/`https`. A duplicate address
    /// elsewhere in the book is folded into this row. Returns `false` when the
    /// index is missing or the address is rejected.
    pub fn edit(&mut self, index: usize, raw_url: &str, title: Option<&str>) -> bool {
        if index >= self.links.len() {
            return false;
        }
        let Some(link) = QuickLink::from_parts(raw_url, title) else {
            return false;
        };
        let url = link.url.clone();
        // Replace the edited row in place, folding any other row with the new
        // address so the book never keeps two copies.
        self.links.remove(index);
        self.links.retain(|saved| saved.url != url);
        let index = index.min(self.links.len());
        self.links.insert(index, link);
        self.links.truncate(MAX_LINKS);
        self.dirty = true;
        true
    }

    /// The persisted snapshot of every saved link, newest first.
    #[must_use]
    pub fn snapshot(&self) -> Vec<SavedLink> {
        self.links.iter().map(QuickLink::to_saved).collect()
    }

    /// Replace the book from persisted data, sanitising and bounding it.
    ///
    /// Invalid addresses are dropped, titles are sanitised and duplicates keep
    /// the first entry. Returns whether the visible list changed. Restoring is
    /// not a user edit and never marks the book dirty.
    pub fn restore(&mut self, saved: Vec<SavedLink>) -> bool {
        let mut next: Vec<QuickLink> = Vec::new();
        for entry in saved {
            let Some(link) = QuickLink::from_parts(&entry.url, Some(&entry.title)) else {
                continue;
            };
            if next.iter().any(|existing| existing.url == link.url) {
                continue;
            }
            next.push(link);
            if next.len() >= MAX_LINKS {
                break;
            }
        }
        if next == self.links {
            return false;
        }
        self.links = next;
        self.draft.clear();
        self.error = false;
        self.editing = false;
        true
    }

    /// Take the pending user-edit signal once, for the persistence hook.
    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    /// Insert one link at the front, deduplicating by address and bounding.
    fn insert_front(&mut self, link: QuickLink) {
        self.links.retain(|saved| saved.url != link.url);
        self.links.insert(0, link);
        self.links.truncate(MAX_LINKS);
        self.dirty = true;
    }
}

/// Normalise and validate a page address into `(url, host title, mark)`.
fn normalize_url(raw: &str) -> Option<(String, String, String)> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > MAX_LINK_URL_BYTES
        || trimmed.chars().any(|c| c.is_whitespace() || c.is_control())
    {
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
        None => {
            // A raw `scheme:` form without `//` (javascript:, mailto:, data:,
            // http:) is not a bare host. A dotted prefix is a host with a port.
            if let Some((prefix, _)) = trimmed.split_once(':')
                && !prefix.contains('.')
            {
                return None;
            }
            (String::from("https"), trimmed)
        }
    };
    let authority = rest.split(['/', '?', '#']).next()?.trim();
    if authority.is_empty() || authority.contains('@') || authority.contains('[') {
        return None;
    }
    let host = match authority.rsplit_once(':') {
        Some((host, port)) => {
            if port.is_empty() || port.len() > 5 || !port.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            host
        }
        None => authority,
    };
    if host.len() > 253
        || host.starts_with('.')
        || host.ends_with('.')
        || host.contains("..")
        || !host.contains('.')
        || !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
    {
        return None;
    }
    let mut url = format!("{scheme}://{rest}");
    while url.ends_with('/') {
        url.pop();
    }
    if url.len() > MAX_LINK_URL_BYTES {
        return None;
    }
    let host_title = host
        .strip_prefix("www.")
        .unwrap_or(host)
        .to_ascii_lowercase();
    let host_title = truncate_chars(&host_title, MAX_LINK_TITLE_CHARS);
    let mark = mark_for(&host_title);
    Some((url, host_title, mark))
}

/// Trim and bound a page title; control characters reject the value.
fn sanitize_title(raw: &str) -> Option<String> {
    if raw.chars().any(char::is_control) {
        return None;
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(truncate_chars(trimmed, MAX_LINK_TITLE_CHARS))
}

/// Bound a string to `max` scalar values.
fn truncate_chars(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        return value.to_string();
    }
    value.chars().take(max).collect()
}

/// The leading letter drawn on the coloured mark tile.
fn mark_for(title: &str) -> String {
    title
        .chars()
        .find(|letter| char::is_alphanumeric(*letter))
        .map(|letter| letter.to_ascii_uppercase().to_string())
        .unwrap_or_else(|| String::from("#"))
}

/// The Links tab: the add tile (or editor), then every saved page row.
pub(super) fn panel(state: &NotchState) -> El {
    let empty = state.links.links.is_empty();
    let mut column = col()
        .key("links-panel")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::CARD_GAP);
    if state.links.editing {
        column = column.child(link_editor(state));
    } else {
        column = column.child(link_add_tile(state, empty));
    }
    if !empty {
        let mut list = col().w_full().gap(tokens::LIST_ROW_GAP);
        for (index, link) in state.links.links.iter().enumerate() {
            list = list.child(link_row(state, index, link));
        }
        column = column.child(list);
    }
    column
}

/// One saved-page row: mark, title and address, with a Remove action.
///
/// Pressing the row opens the validated address in the system browser.
fn link_row(state: &NotchState, index: usize, link: &QuickLink) -> El {
    let palette = state.palette();
    let tint = link_tint(index);
    let radius = if palette.no_border {
        tokens::MATERIAL_CARD_RADIUS
    } else {
        tokens::LIST_ROW_RADIUS
    };
    let background = if palette.no_border {
        palette.raised
    } else {
        state.surface.hover()
    };
    row()
        .key(format!("link-card-{index}"))
        .w_full()
        .min_h(tokens::LIST_ROW_HEIGHT + tokens::CONTROL_PADDING)
        .px(tokens::CONTROL_PADDING)
        .gap(tokens::CARD_GAP)
        .radius(radius)
        .fill(background)
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .items_center()
        .role("button")
        .label(format!("Open {}", link.title))
        .focusable(true)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .on_press_tx(move |state: &mut NotchState, tx| {
            open_link(state, index, tx);
        })
        .child(
            el().size(tokens::ICON_CHIP_SIZE, tokens::ICON_CHIP_SIZE)
                .radius(tokens::ICON_CHIP_RADIUS)
                .fill(ios_tokens::chip_fill(state.theme, tint))
                .center()
                .child(
                    text(link.mark.clone())
                        .font(type_::BODY)
                        .color(ios_tokens::chip_glyph(
                            state.theme,
                            tint,
                            palette.outline_secondary,
                        )),
                ),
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
        )
        .child(link_remove_button(state, index))
}

/// Open the validated saved link at `index` in the system browser.
fn open_link(state: &NotchState, index: usize, tx: &mut Tx) {
    let Some(link) = state.links.links.get(index) else {
        return;
    };
    // The address was validated as http/https on entry; a rejection by Rune
    // opens nothing and leaves the saved list intact.
    let _ = tx.open_url(&link.url);
}

/// The Remove chip at the end of a saved-page row.
fn link_remove_button(state: &NotchState, index: usize) -> El {
    let palette = state.palette();
    el().key(format!("link-remove-{index}"))
        .h(tokens::CONTROL_HEIGHT)
        .px(tokens::CONTROL_PADDING)
        .radius(if palette.no_border {
            tokens::MATERIAL_CHIP_RADIUS
        } else {
            palette.chip_radius
        })
        .fill(palette.hover)
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
        .role("button")
        .label_static("Remove link")
        .focusable(true)
        .on_press(move |state: &mut NotchState| {
            state.remove_link(index);
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(
            text("Remove")
                .font(tokens::CAPTION_TEXT)
                .color(palette.outline_secondary),
        )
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
        .min_h(tokens::LIST_ROW_HEIGHT + tokens::CONTROL_PADDING)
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
        .min_h(tokens::LIST_ROW_HEIGHT + tokens::CONTROL_PADDING)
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
                        .align_y(Align::Center)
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
            "file://example.com/x",
            "javascript:alert(1)",
            "javascript://example.com/%20alert",
            "data:text/html,foo.com",
            "mailto:user@example.com",
            "localhost",
            "http://user@example.com",
            "https://example.com:",
            "https://example.com:port",
            "https://example..com",
            "https://example.com/with space",
        ] {
            assert!(QuickLink::parse(raw).is_none(), "{raw:?} must be rejected");
        }
        assert!(QuickLink::parse("http://example.com").is_some());
        assert!(QuickLink::parse("https://example.com:8443/path").is_some());
    }

    #[test]
    fn titles_are_trimmed_bounded_and_sanitised() {
        let link = QuickLink::from_parts("example.com/page", Some("  My Page  ")).expect("valid");
        assert_eq!(link.title, "My Page");
        assert_eq!(link.mark, "M");
        assert_eq!(link.url, "https://example.com/page");

        let long = "A".repeat(MAX_LINK_TITLE_CHARS + 20);
        let bounded = QuickLink::from_parts("example.com", Some(&long)).expect("valid");
        assert_eq!(bounded.title.chars().count(), MAX_LINK_TITLE_CHARS);

        let control = QuickLink::from_parts("example.com", Some("Bad\u{0007}title"));
        assert_eq!(
            control.map(|link| link.title).as_deref(),
            Some("example.com"),
            "a control title falls back to the host"
        );

        let blank = QuickLink::from_parts("example.com", Some("   ")).expect("valid");
        assert_eq!(blank.title, "example.com");
    }

    #[test]
    fn submitting_adds_dedupes_and_keeps_newest_first() {
        let mut book = LinkBook::default();
        for address in ["a.example.com", "b.example.com", "c.example.com"] {
            book.draft = TextEdit::new(address);
            assert!(book.submit());
        }
        assert_eq!(book.links.len(), 3);
        assert_eq!(book.links[0].title, "c.example.com");
        assert!(!book.editing);
        assert!(book.take_dirty(), "a submit marks the book dirty");
        assert!(!book.take_dirty(), "dirty is one-shot");

        book.draft = TextEdit::new("https://b.example.com");
        assert!(book.submit());
        assert_eq!(book.links.len(), 3);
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
        assert!(!book.take_dirty(), "a rejected submit is not a data change");
    }

    #[test]
    fn add_remove_edit_and_title_changes_are_validated_and_bounded() {
        let mut book = LinkBook::default();
        assert!(!book.add("ftp://example.com", None));
        assert!(book.links.is_empty());
        assert!(book.add("example.com", Some("Docs")));
        assert!(book.add("rust-lang.org", None));
        assert_eq!(book.links.len(), 2);
        assert!(book.take_dirty());

        assert!(!book.edit(0, "javascript:alert(1)", Some("Nope")));
        assert_eq!(
            book.links[0].title, "rust-lang.org",
            "a bad edit changes nothing"
        );
        assert!(!book.edit(99, "example.com", None));

        assert!(book.edit(0, "https://doc.rust-lang.org/book", Some("The Book")));
        assert_eq!(book.links[0].title, "The Book");
        assert_eq!(book.links[0].mark, "T");
        assert_eq!(book.links[0].url, "https://doc.rust-lang.org/book");
        assert!(book.take_dirty());
        assert!(book.edit(0, "doc.rust-lang.org/book", Some("The Book")));
        assert_eq!(book.links[0].url, "https://doc.rust-lang.org/book");
        assert!(book.take_dirty());

        assert!(book.set_title(0, "   "));
        assert_eq!(book.links[0].title, "doc.rust-lang.org");
        assert!(
            !book.set_title(0, "doc.rust-lang.org"),
            "same title is a no-op"
        );
        assert!(book.take_dirty());

        assert!(book.edit(0, "example.com", None));
        assert_eq!(
            book.links.len(),
            1,
            "an edit to an existing address folds the duplicate row"
        );
        assert_eq!(book.links[0].url, "https://example.com");

        assert!(book.remove(0));
        assert!(!book.remove(0));
        assert!(book.links.is_empty());
        assert!(book.take_dirty());
        assert!(!book.remove(5));
    }

    #[test]
    fn the_book_keeps_at_most_32_links() {
        let mut book = LinkBook::default();
        for index in 0..(MAX_LINKS + 5) {
            assert!(book.add(&format!("site{index}.example"), None));
        }
        assert_eq!(book.links.len(), MAX_LINKS);
        assert_eq!(
            book.links[0].title,
            format!("site{}.example", MAX_LINKS + 4)
        );
        assert!(
            book.links.iter().all(|link| link.title != "site0.example"),
            "the oldest link is dropped beyond the bound"
        );
    }

    #[test]
    fn snapshot_and_restore_round_trip_sanitised_data() {
        let mut book = LinkBook::default();
        assert!(book.add("docs.rs", Some("Rust Docs")));
        assert!(book.add("example.com/a", None));
        let saved = book.snapshot();
        assert_eq!(saved[0].url, "https://example.com/a");
        assert_eq!(saved[1].title, "Rust Docs");
        assert!(book.take_dirty());

        let mut restored = LinkBook::default();
        assert!(restored.restore(saved));
        assert_eq!(restored.snapshot(), book.snapshot());
        assert!(!restored.take_dirty(), "restoring is not a user edit");
        assert!(!restored.restore(book.snapshot()), "same data is a no-op");

        let dirty = vec![
            SavedLink {
                title: "Bad".to_string(),
                url: "ftp://example.com".to_string(),
            },
            SavedLink {
                title: "Good".to_string(),
                url: "https://example.com/x".to_string(),
            },
            SavedLink {
                title: "Dup".to_string(),
                url: "https://example.com/x".to_string(),
            },
        ];
        let mut target = LinkBook::default();
        assert!(target.restore(dirty));
        assert_eq!(target.links.len(), 1);
        assert_eq!(target.links[0].title, "Good");
        assert_eq!(target.links[0].mark, "G");
    }
}
