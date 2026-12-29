//! Small original glyphs used only by the settings chrome.
//!
//! The rail reuses the shared Material Symbols catalogue; these two marks cover
//! the close button and the About category, which have no shared glyph. Both
//! paint with `currentColor` and stay local to the settings window.

use openotch_ui::rune::Icon;

/// Close cross: two crossed bars, original Openotch drawing.
pub(super) const CLOSE: Icon = Icon {
    name: "openotch-settings-close",
    view: 24.0,
    body: r#"<path d="M6.4 4.9 12 10.5l5.6-5.6 1.5 1.5L13.5 12l5.6 5.6-1.5 1.5L12 13.5l-5.6 5.6-1.5-1.5L10.5 12 4.9 6.4z" fill="currentColor"/>"#,
};

/// Information mark: a ring, a dot and a stem, original Openotch drawing.
pub(super) const INFO: Icon = Icon {
    name: "openotch-settings-info",
    view: 24.0,
    body: r#"<path d="M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20Zm0 2a8 8 0 1 1 0 16 8 8 0 0 1 0-16Zm-1 6h2v6h-2v-6Zm0-4h2v2h-2V6Z" fill="currentColor"/>"#,
};
