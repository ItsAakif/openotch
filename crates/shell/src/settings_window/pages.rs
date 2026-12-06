//! The mounted settings pages.
//!
//! Four pages ship in v2. The registry below is the only source for the nav
//! and the search index, so a page that is not listed here cannot appear in
//! either.

use openotch_ui::rune::{El, col, text};
use openotch_ui::tokens;

use super::SettingsWindowState;
use super::rows::{
    capture_row, clipboard_clear_row, clipboard_limit_row, clock_seconds_row, close_delay_row,
    monitor_row, open_delay_row, open_on_row, reduce_motion_row, remember_last_tool_row,
    reserve_row, section, shape_row, startup_row, status_row, surface_row, unavailable_row,
};

/// One mounted settings page, in navigation order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    /// Startup, display and window behaviour.
    #[default]
    General,
    /// Silhouette and surface.
    Appearance,
    /// Hover/click and delay behaviour.
    Motion,
    /// Last tool, clock and the planned Files shelf.
    Panels,
    /// In-memory text history.
    Clipboard,
    /// Motion and readability preferences.
    Accessibility,
    /// Version, licence and privacy.
    About,
}

impl Page {
    /// The stable key used by element keys and the search index.
    pub const fn key(self) -> &'static str {
        match self {
            Page::General => "general",
            Page::Appearance => "appearance",
            Page::Motion => "motion",
            Page::Panels => "panels",
            Page::Clipboard => "clipboard",
            Page::Accessibility => "accessibility",
            Page::About => "about",
        }
    }
}

/// One searchable row on a page.
pub struct RowSpec {
    /// Stable row key; element keys append it.
    pub key: &'static str,
    /// Visible title.
    pub title: &'static str,
    /// Visible description.
    pub description: &'static str,
    /// Extra searchable words that are not shown.
    pub synonyms: &'static [&'static str],
    /// Broad keywords for the search index.
    pub keywords: &'static [&'static str],
}

/// One mounted page with its search metadata and view.
pub struct PageSpec {
    /// The page enum value.
    pub page: Page,
    /// Navigation label.
    pub title: &'static str,
    /// Visible page subtitle.
    pub subtitle: &'static str,
    /// Rows indexed for search.
    pub rows: &'static [RowSpec],
}

const GENERAL_ROWS: &[RowSpec] = &[
    RowSpec {
        key: "display",
        title: "Display",
        description: "Where the notch appears",
        synonyms: &["monitor", "screen", "secondary", "cursor"],
        keywords: &["display", "window"],
    },
    RowSpec {
        key: "startup",
        title: "Run at login",
        description: "Start Openotch when you sign in",
        synonyms: &["startup", "launch", "login", "autostart"],
        keywords: &["startup"],
    },
    RowSpec {
        key: "reserve",
        title: "Reserve top space",
        description: "Maximized windows start below the notch",
        synonyms: &["top strip", "work area", "appbar"],
        keywords: &["window", "taskbar"],
    },
    RowSpec {
        key: "capture",
        title: "Exclude from capture",
        description: "Keep the notch out of screenshots and recordings",
        synonyms: &["screenshot", "recording", "screen capture"],
        keywords: &["screen", "privacy"],
    },
];

const APPEARANCE_ROWS: &[RowSpec] = &[
    RowSpec {
        key: "shape",
        title: "Shape",
        description: "A bar at the top edge or a floating island",
        synonyms: &["notch", "island", "silhouette"],
        keywords: &["appearance"],
    },
    RowSpec {
        key: "surface",
        title: "Surface",
        description: "The material of the notch body",
        synonyms: &["black", "graphite", "glass", "material"],
        keywords: &["appearance"],
    },
    RowSpec {
        key: "accent",
        title: "Accent",
        description: "Follows Windows",
        synonyms: &["colour", "color", "accent"],
        keywords: &["theme"],
    },
];

const MOTION_ROWS: &[RowSpec] = &[
    RowSpec {
        key: "open-on",
        title: "Open on",
        description: "Hover opens the notch; click pins it",
        synonyms: &["hover", "click", "open"],
        keywords: &["trigger"],
    },
    RowSpec {
        key: "open-delay",
        title: "Open delay",
        description: "How long the pointer rests before the notch opens",
        synonyms: &["delay", "hover delay", "timing"],
        keywords: &["motion"],
    },
    RowSpec {
        key: "close-delay",
        title: "Close delay",
        description: "How long the notch waits after the pointer leaves",
        synonyms: &["delay", "close delay", "timing"],
        keywords: &["motion"],
    },
];

const PANELS_ROWS: &[RowSpec] = &[
    RowSpec {
        key: "remember-tool",
        title: "Remember last tool",
        description: "Open the panel on the tool you used last",
        synonyms: &["tab", "last tool", "restore"],
        keywords: &["panel", "tool"],
    },
    RowSpec {
        key: "clock-seconds",
        title: "Clock seconds",
        description: "Show seconds and repaint the notch once a second",
        synonyms: &["seconds", "clock", "time"],
        keywords: &["clock", "panel"],
    },
    RowSpec {
        key: "files",
        title: "Files tab",
        description: "File shelf port not built",
        synonyms: &["files", "shelf", "documents"],
        keywords: &["panel", "tab"],
    },
];

const CLIPBOARD_ROWS: &[RowSpec] = &[
    RowSpec {
        key: "clipboard-limit",
        title: "Keep entries",
        description: "How much text history stays in memory",
        synonyms: &["history size", "limit", "entries"],
        keywords: &["clipboard", "text"],
    },
    RowSpec {
        key: "clipboard-clear",
        title: "Clear history",
        description: "Empty the in-memory text history",
        synonyms: &["clear", "empty", "history"],
        keywords: &["clipboard"],
    },
    RowSpec {
        key: "clipboard-images",
        title: "Images",
        description: "Image capture port not built",
        synonyms: &["images", "pictures", "files"],
        keywords: &["clipboard", "capture"],
    },
    RowSpec {
        key: "clipboard-pins",
        title: "Pinned snippets",
        description: "Pinned snippet store not built",
        synonyms: &["pins", "snippets", "favourites"],
        keywords: &["clipboard"],
    },
];

const ACCESSIBILITY_ROWS: &[RowSpec] = &[
    RowSpec {
        key: "reduce-motion",
        title: "Reduce motion",
        description: "Remove the opening spring",
        synonyms: &["animation", "motion", "accessibility"],
        keywords: &["motion"],
    },
    RowSpec {
        key: "contrast",
        title: "Higher contrast",
        description: "High-contrast token set not built",
        synonyms: &["contrast", "visibility"],
        keywords: &["accessibility", "text"],
    },
    RowSpec {
        key: "text-size",
        title: "Larger text",
        description: "Density setting not built",
        synonyms: &["text size", "font", "scale"],
        keywords: &["accessibility", "text"],
    },
];

const ABOUT_ROWS: &[RowSpec] = &[
    RowSpec {
        key: "version",
        title: "Version",
        description: "Openotch 0.1.0",
        synonyms: &["build", "release"],
        keywords: &["about"],
    },
    RowSpec {
        key: "licence",
        title: "Licence",
        description: "MIT",
        synonyms: &["license", "mit"],
        keywords: &["about"],
    },
    RowSpec {
        key: "repository",
        title: "Repository",
        description: "github.com/ItsAakif/openotch",
        synonyms: &["source", "github"],
        keywords: &["about"],
    },
    RowSpec {
        key: "local-only",
        title: "Local only",
        description: "No account. No telemetry. Settings stay on this PC.",
        synonyms: &["privacy", "telemetry", "offline"],
        keywords: &["about"],
    },
];

/// Every mounted page, in nav and search order.
pub const PAGE_SPECS: &[PageSpec] = &[
    PageSpec {
        page: Page::General,
        title: "General",
        subtitle: "Startup, display and window behaviour.",
        rows: GENERAL_ROWS,
    },
    PageSpec {
        page: Page::Appearance,
        title: "Appearance",
        subtitle: "The notch as a physical object.",
        rows: APPEARANCE_ROWS,
    },
    PageSpec {
        page: Page::Motion,
        title: "Motion",
        subtitle: "When and how the notch opens and closes.",
        rows: MOTION_ROWS,
    },
    PageSpec {
        page: Page::Panels,
        title: "Panels",
        subtitle: "What the panel remembers and shows.",
        rows: PANELS_ROWS,
    },
    PageSpec {
        page: Page::Clipboard,
        title: "Clipboard",
        subtitle: "The in-memory text history.",
        rows: CLIPBOARD_ROWS,
    },
    PageSpec {
        page: Page::Accessibility,
        title: "Accessibility",
        subtitle: "Motion and readability preferences.",
        rows: ACCESSIBILITY_ROWS,
    },
    PageSpec {
        page: Page::About,
        title: "About",
        subtitle: "What this build is and where it keeps its data.",
        rows: ABOUT_ROWS,
    },
];

/// The visible title for `page`.
pub fn title(page: Page) -> &'static str {
    PAGE_SPECS
        .iter()
        .find(|spec| spec.page == page)
        .map_or("Settings", |spec| spec.title)
}

/// The page body for the selected page.
pub fn view(state: &SettingsWindowState) -> El {
    match state.page {
        Page::General => general(state),
        Page::Appearance => appearance(state),
        Page::Motion => motion(state),
        Page::Panels => panels(state),
        Page::Clipboard => clipboard(state),
        Page::Accessibility => accessibility(state),
        Page::About => about(),
    }
}

/// The page title block shared by every page.
fn page_head(page: Page) -> El {
    let spec = PAGE_SPECS
        .iter()
        .find(|spec| spec.page == page)
        .expect("every mounted page has a spec");
    col()
        .key(format!("settings-page-{}", page.key()))
        .w_full()
        .gap(tokens::SETTINGS_PAGE_HEAD_GAP)
        .child(
            text(spec.title)
                .key("settings-page-title")
                .font(tokens::SETTINGS_PAGE_TITLE_TEXT)
                .color(tokens::TEXT_PRIMARY)
                .role("heading")
                .label(spec.title),
        )
        .child(
            text(spec.subtitle)
                .font(tokens::SETTINGS_PAGE_SUBTITLE_TEXT)
                .color(tokens::TEXT_SECONDARY),
        )
}

/// General: display, startup, reservation and capture.
fn general(state: &SettingsWindowState) -> El {
    col()
        .w_full()
        .gap(tokens::SETTINGS_SECTION_GAP)
        .child(page_head(Page::General))
        .child(section("Display", vec![monitor_row(state)]))
        .child(section("Startup", vec![startup_row(state)]))
        .child(section(
            "Window",
            vec![reserve_row(state), capture_row(state)],
        ))
}

/// Appearance: silhouette, surface and the Windows-owned accent.
fn appearance(state: &SettingsWindowState) -> El {
    col()
        .w_full()
        .gap(tokens::SETTINGS_SECTION_GAP)
        .child(page_head(Page::Appearance))
        .child(section(
            "Appearance",
            vec![
                shape_row(state),
                surface_row(state),
                status_row(
                    "accent",
                    "Accent",
                    "The accent follows Windows",
                    "Follows Windows",
                ),
            ],
        ))
}

/// Motion: trigger and delays. Reduce motion lives on Accessibility.
fn motion(state: &SettingsWindowState) -> El {
    col()
        .w_full()
        .gap(tokens::SETTINGS_SECTION_GAP)
        .child(page_head(Page::Motion))
        .child(section(
            "Motion",
            vec![
                open_on_row(state),
                open_delay_row(state),
                close_delay_row(state),
            ],
        ))
}

/// Panels: last tool, clock seconds and the planned Files shelf.
fn panels(state: &SettingsWindowState) -> El {
    col()
        .w_full()
        .gap(tokens::SETTINGS_SECTION_GAP)
        .child(page_head(Page::Panels))
        .child(section(
            "Panel",
            vec![remember_last_tool_row(state), clock_seconds_row(state)],
        ))
        .child(section(
            "Tools",
            vec![unavailable_row(
                "files",
                "Files tab",
                "File shelf port not built",
            )],
        ))
}

/// Clipboard: the retained-entry limit, Clear and the planned capture rows.
fn clipboard(state: &SettingsWindowState) -> El {
    col()
        .w_full()
        .gap(tokens::SETTINGS_SECTION_GAP)
        .child(page_head(Page::Clipboard))
        .child(section(
            "History",
            vec![clipboard_limit_row(state), clipboard_clear_row(state)],
        ))
        .child(section(
            "Not built",
            vec![
                unavailable_row("clipboard-images", "Images", "Image capture port not built"),
                unavailable_row(
                    "clipboard-pins",
                    "Pinned snippets",
                    "Pinned snippet store not built",
                ),
            ],
        ))
}

/// Accessibility: reduced motion now lives here, beside honest unbuilt rows.
fn accessibility(state: &SettingsWindowState) -> El {
    col()
        .w_full()
        .gap(tokens::SETTINGS_SECTION_GAP)
        .child(page_head(Page::Accessibility))
        .child(section("Motion", vec![reduce_motion_row(state)]))
        .child(section(
            "Readability",
            vec![
                unavailable_row(
                    "contrast",
                    "Higher contrast",
                    "High-contrast token set not built",
                ),
                unavailable_row("text-size", "Larger text", "Density setting not built"),
            ],
        ))
}

/// About: build, licence, source and the local-only statement.
fn about() -> El {
    col()
        .w_full()
        .gap(tokens::SETTINGS_SECTION_GAP)
        .child(page_head(Page::About))
        .child(section(
            "About",
            vec![
                status_row("version", "Version", "Openotch 0.1.0", "0.1.0"),
                status_row(
                    "licence",
                    "Licence",
                    "Released under the MIT licence",
                    "MIT",
                ),
                status_row(
                    "repository",
                    "Repository",
                    "Source is public",
                    "github.com/ItsAakif/openotch",
                ),
                status_row(
                    "local-only",
                    "Local only",
                    "No account. No telemetry. Settings stay on this PC.",
                    "On this PC",
                ),
            ],
        ))
}
