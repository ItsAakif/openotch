//! The mounted settings pages.
//!
//! Thirteen pages ship. The registry below is the only source for the nav and the
//! search index, so a page that is not listed here cannot appear in either.

use openotch_platform::search::SettingsEntry;
use openotch_ui::rune::{El, col, el, text};
use openotch_ui::{components, tokens};

use crate::notch::{NotchMetrics, Shape, Surface, Visibility};

use super::SettingsWindowState;
use super::rows::{
    accent_source_row, capture_row, clipboard_clear_row, clipboard_limit_row, clock_seconds_row,
    close_delay_row, copy_diagnostics_row, dynamic_color_row, label_gap, media_progress_style_row,
    monitor_row, open_delay_row, open_on_row, preview_enabled_row, preview_middle_click_row,
    preview_size_row, reduce_motion_row, remember_last_tool_row, reserve_row, reset_settings_row,
    search_bookmarks_row, search_capture_row, search_engine_row, search_file_limit_row,
    search_hypersearch_row, search_recent_row, search_shortcut_row, search_uninstall_mode_row,
    search_web_engine_row, secondary_color_row, section, shape_row, startup_row, status_row,
    taskbar_acrylic_row, taskbar_all_displays_row, taskbar_auto_hide_row, taskbar_dock_size_row,
    taskbar_islands_row, taskbar_layout_row, taskbar_mode_row, taskbar_search_affordance_row,
    taskbar_theme_row, taskbar_tray_row, theme_row, unavailable_row,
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
    /// Media progress and source scope.
    Media,
    /// Last tool, clock and the planned Files shelf.
    Panels,
    /// The Windows taskbar replacement and its work-area reservation.
    Taskbar,
    /// HyperSearch, its shortcut, result scope and bar entry.
    Search,
    /// Fast filename index, detected drives, exclusions and live status.
    SearchIndex,
    /// In-memory text history.
    Clipboard,
    /// Motion and readability preferences.
    Accessibility,
    /// The global shortcut and its missing rebinding port.
    Shortcuts,
    /// Diagnostics, the settings file and the reset action.
    Advanced,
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
            Page::Media => "media",
            Page::Panels => "panels",
            Page::Taskbar => "taskbar",
            Page::Search => "search",
            Page::SearchIndex => "search-index",
            Page::Clipboard => "clipboard",
            Page::Accessibility => "accessibility",
            Page::Shortcuts => "shortcuts",
            Page::Advanced => "advanced",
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
        key: "theme",
        title: "Theme",
        description: "The iOS, Material, Haze or Nthing shell",
        synonyms: &[
            "ios", "material", "haze", "nthing", "nothing", "shell", "theme",
        ],
        keywords: &["appearance", "theme"],
    },
    RowSpec {
        key: "accent",
        title: "Accent source",
        description: "Follow Windows or use a custom colour",
        synonyms: &[
            "accent",
            "colour",
            "color",
            "windows",
            "custom",
            "wallpaper",
        ],
        keywords: &["theme"],
    },
    RowSpec {
        key: "dynamic",
        title: "Dynamic colour",
        description: "Lift the near-black body with a lighter secondary tint",
        synonyms: &["dynamic", "wallpaper", "tint", "haze", "background"],
        keywords: &["appearance", "theme"],
    },
    RowSpec {
        key: "secondary",
        title: "Secondary colour",
        description: "Pick the Material and Haze accent",
        synonyms: &[
            "secondary",
            "accent",
            "colour",
            "color",
            "teal",
            "cyan",
            "palette",
        ],
        keywords: &["appearance", "theme"],
    },
];

const MOTION_ROWS: &[RowSpec] = &[
    RowSpec {
        key: "open-on",
        title: "Open on",
        description: "Hover opens the notch; click opens it",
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

const MEDIA_ROWS: &[RowSpec] = &[
    RowSpec {
        key: "media-progress",
        title: "Progress style",
        description: "How the media bar shows its position",
        synonyms: &["progress", "style", "line", "segments", "slim"],
        keywords: &["media", "progress"],
    },
    RowSpec {
        key: "media-source",
        title: "Source allow list",
        description: "Per-app media filter not built",
        synonyms: &["source", "allow list", "app filter"],
        keywords: &["media", "source"],
    },
    RowSpec {
        key: "media-volume",
        title: "Volume in the media card",
        description: "Lives in Controls",
        synonyms: &["volume", "media card", "controls"],
        keywords: &["media"],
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
        key: "preview-enabled",
        title: "Hover window previews",
        description: "Hover a running app to show its open window cards",
        synonyms: &["preview", "window preview", "thumbnail", "hover preview"],
        keywords: &["panel", "preview"],
    },
    RowSpec {
        key: "preview-size",
        title: "Preview size",
        description: "Scale hover-preview cards from 60% to 200%",
        synonyms: &["preview scale", "thumbnail size", "zoom"],
        keywords: &["panel", "preview", "size"],
    },
    RowSpec {
        key: "preview-middle-click",
        title: "Close on middle click",
        description: "Middle-click a preview card to close its window",
        synonyms: &["middle click", "close window", "preview close"],
        keywords: &["panel", "preview", "close"],
    },
    RowSpec {
        key: "files",
        title: "Files tab",
        description: "File shelf port not built",
        synonyms: &["files", "shelf", "documents"],
        keywords: &["panel", "tab"],
    },
];

const TASKBAR_ROWS: &[RowSpec] = &[
    RowSpec {
        key: "taskbar-mode",
        title: "Replace Windows taskbar",
        description: "Off, or replace the Windows taskbar with the Openotch bar",
        synonyms: &[
            "taskbar",
            "bar",
            "enable",
            "floating",
            "replace",
            "replacement",
            "takeover",
            "off",
            "on",
            "switch",
        ],
        keywords: &["taskbar", "window"],
    },
    RowSpec {
        key: "taskbar-all-displays",
        title: "All displays",
        description: "Draw one bar on every connected display",
        synonyms: &[
            "all displays",
            "monitor",
            "secondary",
            "per display",
            "multi monitor",
        ],
        keywords: &["taskbar", "display"],
    },
    RowSpec {
        key: "taskbar-layout",
        title: "Layout",
        description: "Centre Start, Search and apps, or pin the controls left",
        synonyms: &[
            "layout",
            "centered",
            "split",
            "centre",
            "center",
            "alignment",
        ],
        keywords: &["taskbar", "layout"],
    },
    RowSpec {
        key: "taskbar-theme",
        title: "Theme",
        description: "Which shell the replacing bar draws",
        synonyms: &[
            "follow notch",
            "ios",
            "material",
            "haze",
            "nthing",
            "nothing",
            "bar theme",
            "shell",
        ],
        keywords: &["taskbar", "appearance", "theme"],
    },
    RowSpec {
        key: "taskbar-dock-size",
        title: "Dock size",
        description: "Small, Medium or Large dock tiles",
        synonyms: &["dock", "size", "small", "medium", "large", "icon", "tile"],
        keywords: &["taskbar", "appearance", "dock"],
    },
    RowSpec {
        key: "taskbar-tray",
        title: "Windows tray",
        description: "Keep the Wi-Fi, volume, battery, clock and notification cluster",
        synonyms: &[
            "tray",
            "windows tray",
            "quick settings",
            "wifi",
            "volume",
            "battery",
            "clock",
            "notifications",
        ],
        keywords: &["taskbar", "dock", "tray"],
    },
    RowSpec {
        key: "taskbar-autohide",
        title: "Auto-hide dock",
        description: "Slides below the edge on idle; off reserves bottom space",
        synonyms: &[
            "auto hide",
            "slide",
            "hover",
            "edge",
            "bottom",
            "reserve",
            "work area",
            "appbar",
        ],
        keywords: &["taskbar", "dock", "window", "motion"],
    },
    RowSpec {
        key: "taskbar-search",
        title: "Search control",
        description: "Show a search field, a search icon, or hide search on the bar",
        synonyms: &[
            "search",
            "field",
            "icon",
            "hide",
            "none",
            "start search",
            "win s",
        ],
        keywords: &["taskbar", "search"],
    },
    RowSpec {
        key: "taskbar-acrylic",
        title: "Beta acrylic",
        description: "Windows acrylic when supported; otherwise the glass tint",
        synonyms: &["acrylic", "blur", "material", "beta", "fallback", "glass"],
        keywords: &["taskbar", "appearance"],
    },
];

const SEARCH_ROWS: &[RowSpec] = &[
    RowSpec {
        key: "hypersearch",
        title: "HyperSearch",
        description: "Open a global search overlay over apps, files and the web",
        synonyms: &[
            "launcher",
            "overlay",
            "global search",
            "quick search",
            "alt space",
        ],
        keywords: &["search", "hypersearch", "overlay"],
    },
    RowSpec {
        key: "shortcut",
        title: "Global shortcut",
        description: "Alt+Space toggles HyperSearch",
        synonyms: &[
            "hotkey",
            "alt space",
            "chord",
            "keyboard",
            "conflict",
            "retry",
        ],
        keywords: &["search", "shortcut", "hotkey"],
    },
    RowSpec {
        key: "file-limit",
        title: "File result limit",
        description: "How many file results appear",
        synonyms: &["files", "results", "limit", "count"],
        keywords: &["search", "files"],
    },
    RowSpec {
        key: "web-engine",
        title: "Web search engine",
        description: "The engine behind the Web result",
        synonyms: &["google", "web", "browser"],
        keywords: &["search", "web"],
    },
    RowSpec {
        key: "bookmarks",
        title: "Search browser bookmarks",
        description: "Include Chrome and Edge bookmarks",
        synonyms: &["chrome", "edge", "bookmarks", "favourites"],
        keywords: &["search", "bookmarks"],
    },
    RowSpec {
        key: "recent",
        title: "Show recent items when empty",
        description: "Show recent apps and files before typing",
        synonyms: &["recent", "empty", "history"],
        keywords: &["search", "recent"],
    },
    RowSpec {
        key: "search-engine",
        title: "Search engine",
        description: "Windows Search opens Win+S; HyperSearch opens the Openotch overlay",
        synonyms: &[
            "bar search",
            "win s",
            "windows search",
            "hypersearch",
            "overlay",
            "engine",
            "taskbar search",
            "entry",
        ],
        keywords: &["search", "taskbar", "bar"],
    },
    RowSpec {
        key: "uninstall-mode",
        title: "Uninstall mode",
        description: "Direct opens the app's uninstaller; Windows Settings opens Apps settings",
        synonyms: &[
            "uninstall",
            "remove",
            "direct",
            "windows settings",
            "apps",
            "appsfeatures",
            "msi",
            "uninstaller",
        ],
        keywords: &["search", "uninstall"],
    },
    RowSpec {
        key: "search-capture",
        title: "Capture Win+S and Win+Q",
        description: "Not available in this version: requires a low-level keyboard hook",
        synonyms: &["win q", "win s", "capture", "hook", "keyboard"],
        keywords: &["search", "shortcut", "keyboard"],
    },
];

const CLIPBOARD_ROWS: &[RowSpec] = &[
    RowSpec {
        key: "clipboard-limit",
        title: "Keep entries",
        description: "How much history stays in memory",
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
        description: "Captured with bounded thumbnails; copy keeps the original pixels",
        synonyms: &["images", "pictures", "thumbnails"],
        keywords: &["clipboard", "capture"],
    },
    RowSpec {
        key: "clipboard-pins",
        title: "Pinned snippets",
        description: "Kept in memory until the app exits",
        synonyms: &["pins", "snippets", "favourites", "pinned", "filter"],
        keywords: &["clipboard", "pin", "pinned", "filter"],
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

const SHORTCUTS_ROWS: &[RowSpec] = &[
    RowSpec {
        key: "toggle-notch",
        title: "HyperSearch shortcut",
        description: "Alt+Space toggles HyperSearch; configure it on the Search page",
        synonyms: &["shortcut", "hotkey", "keyboard", "chord", "alt space"],
        keywords: &["shortcut", "hotkey"],
    },
    RowSpec {
        key: "change-shortcut",
        title: "Rebind shortcuts",
        description: "General rebinding is not built; the HyperSearch shortcut lives on the Search page",
        synonyms: &["shortcut", "hotkey", "rebind"],
        keywords: &["shortcut", "hotkey"],
    },
];

const ADVANCED_ROWS: &[RowSpec] = &[
    RowSpec {
        key: "settings-file",
        title: "Settings file",
        description: "Schema 5, stored in the app data folder",
        synonyms: &["config", "schema", "path"],
        keywords: &["advanced", "settings"],
    },
    RowSpec {
        key: "copy-diagnostics",
        title: "Copy diagnostics",
        description: "Copy a short support block for bug reports",
        synonyms: &["diagnostics", "support", "copy"],
        keywords: &["diagnostics"],
    },
    RowSpec {
        key: "reset-settings",
        title: "Reset settings",
        description: "Restore every setting to its default",
        synonyms: &["reset", "defaults", "restore"],
        keywords: &["reset", "defaults"],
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
        page: Page::Media,
        title: "Media",
        subtitle: "How the media card shows progress and scope.",
        rows: MEDIA_ROWS,
    },
    PageSpec {
        page: Page::Panels,
        title: "Panels",
        subtitle: "What the panel remembers and shows.",
        rows: PANELS_ROWS,
    },
    PageSpec {
        page: Page::Taskbar,
        title: "Taskbar",
        subtitle: "Replace the Windows taskbar with the Openotch bar.",
        rows: TASKBAR_ROWS,
    },
    PageSpec {
        page: Page::Search,
        title: "Search",
        subtitle: "HyperSearch, its shortcut and what results include.",
        rows: SEARCH_ROWS,
    },
    PageSpec {
        page: Page::SearchIndex,
        title: "Search index",
        subtitle: "Control the fast filename index, drives and exclusions.",
        rows: super::search_index::ROWS,
    },
    PageSpec {
        page: Page::Clipboard,
        title: "Clipboard",
        subtitle: "The in-memory clipboard history.",
        rows: CLIPBOARD_ROWS,
    },
    PageSpec {
        page: Page::Accessibility,
        title: "Accessibility",
        subtitle: "Motion and readability preferences.",
        rows: ACCESSIBILITY_ROWS,
    },
    PageSpec {
        page: Page::Shortcuts,
        title: "Shortcuts",
        subtitle: "The global shortcut and what cannot be changed yet.",
        rows: SHORTCUTS_ROWS,
    },
    PageSpec {
        page: Page::Advanced,
        title: "Advanced",
        subtitle: "Diagnostics, the settings file and a full reset.",
        rows: ADVANCED_ROWS,
    },
    PageSpec {
        page: Page::About,
        title: "About",
        subtitle: "What this build is and where it keeps its data.",
        rows: ABOUT_ROWS,
    },
];

/// Build the static search-corpus entries from the page/row registry.
///
/// Every row becomes one `SettingsEntry` naming its page, row, title and
/// deduplicated keywords. Duplicate row titles across pages gain their page
/// title as a prefix so the search corpus never carries duplicate titles.
#[must_use]
pub fn search_entries() -> Vec<SettingsEntry> {
    let mut title_counts: std::collections::BTreeMap<&'static str, usize> =
        std::collections::BTreeMap::new();
    for spec in PAGE_SPECS {
        for row in spec.rows {
            *title_counts.entry(row.title).or_insert(0) += 1;
        }
    }
    let mut entries = Vec::new();
    for spec in PAGE_SPECS {
        for row in spec.rows {
            let title = if title_counts.get(row.title).copied().unwrap_or(0) > 1 {
                format!("{} {}", spec.title, row.title)
            } else {
                row.title.to_owned()
            };
            let mut keywords: Vec<String> = Vec::new();
            for word in row.keywords.iter().chain(row.synonyms.iter()) {
                let trimmed = word.trim();
                if trimmed.is_empty()
                    || keywords
                        .iter()
                        .any(|existing| existing.eq_ignore_ascii_case(trimmed))
                {
                    continue;
                }
                keywords.push(trimmed.to_owned());
            }
            entries.push(SettingsEntry {
                page: spec.page.key().to_owned(),
                page_title: spec.title.to_owned(),
                row: row.key.to_owned(),
                title,
                keywords,
            });
        }
    }
    entries
}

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
        Page::Media => media(state),
        Page::Panels => panels(state),
        Page::Taskbar => taskbar(state),
        Page::Search => search(state),
        Page::SearchIndex => super::search_index::view(state),
        Page::Clipboard => clipboard(state),
        Page::Accessibility => accessibility(state),
        Page::Shortcuts => shortcuts(),
        Page::Advanced => advanced(state),
        Page::About => about(),
    }
}

/// The page title block shared by every page.
pub(super) fn page_head(page: Page) -> El {
    let spec = PAGE_SPECS
        .iter()
        .find(|spec| spec.page == page)
        .expect("every mounted page has a spec");
    col()
        .key(format!("settings-page-{}", page.key()))
        .w_full()
        .gap(tokens::SETTINGS_PAGE_HEAD_GAP)
        .child(
            col()
                .w_full()
                .gap(tokens::SETTINGS_PAGE_EYEBROW_GAP)
                .child(
                    text("SETTINGS")
                        .key("settings-page-eyebrow")
                        .font(tokens::SETTINGS_PAGE_EYEBROW_TEXT)
                        .color(tokens::TEXT_SECONDARY),
                )
                .child(
                    text(spec.title)
                        .key("settings-page-title")
                        .font(tokens::SETTINGS_PAGE_TITLE_TEXT)
                        .color(tokens::TEXT_PRIMARY)
                        .role("heading")
                        .label(spec.title),
                ),
        )
        .child(
            text(spec.subtitle)
                .font(tokens::SETTINGS_PAGE_SUBTITLE_TEXT)
                .color(tokens::TEXT_SECONDARY)
                .wrap(),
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

/// Appearance: a live silhouette preview, then silhouette, theme, secondary
/// colour, accent source and the dynamic surface tint.
fn appearance(state: &SettingsWindowState) -> El {
    col()
        .w_full()
        .gap(tokens::SETTINGS_SECTION_GAP)
        .child(page_head(Page::Appearance))
        .child(preview_section(state))
        .child(section(
            "Appearance",
            vec![
                shape_row(state),
                theme_row(state),
                accent_source_row(state),
                dynamic_color_row(state),
                secondary_color_row(state),
            ],
        ))
}

/// The live silhouette preview, a stage above the Shape and Theme rows.
///
/// It re-renders from `state.shape` whenever the page is rebuilt by a press, so
/// there is no second state or per-frame loop. The iOS shell is always glass;
/// only the Material shell keeps its saved body preset.
fn preview_section(state: &SettingsWindowState) -> El {
    let surface = state.effective_surface();
    let caption = preview_caption(state.shape, surface);
    col()
        .key("settings-preview-section")
        .w_full()
        .child(components::section_label("Live preview"))
        .child(label_gap())
        .child(
            col()
                .w_full()
                .gap(tokens::SETTINGS_LABEL_GAP)
                .child(
                    el().key("settings-preview")
                        .w_full()
                        .py(tokens::SETTINGS_PREVIEW_PADDING_Y)
                        .px(tokens::SETTINGS_CONTENT_PADDING)
                        .radius(tokens::CARD_RADIUS)
                        .fill(tokens::SURFACE_HOVER)
                        .border(tokens::CARD_BORDER_WIDTH, tokens::HAIRLINE)
                        .center()
                        // A selection press lands the preview at once; the live notch keeps
                        // its own shape spring, but the settings stage must not lag the rows.
                        .instant_changes()
                        .role("image")
                        .label(caption)
                        .child(
                            // A dim screen behind the bar makes the silhouette read as
                            // the top edge of a display instead of a floating swatch.
                            col().key("settings-preview-screen")
                                .w_frac(tokens::SETTINGS_PREVIEW_SCREEN_WIDTH_FRAC)
                                .h(tokens::SETTINGS_PREVIEW_SCREEN_HEIGHT)
                                .radius(tokens::SETTINGS_PREVIEW_SCREEN_RADIUS)
                                .fill(tokens::SURFACE_RAISED)
                                .border(tokens::CARD_BORDER_WIDTH, tokens::CARD_BORDER)
                                .items_center()
                                .justify_start()
                                .child(preview_silhouette(state.shape, surface)),
                        ),
                )
                .child(
                    text(caption)
                        .key("preview-caption")
                        .font(tokens::CAPTION_TEXT)
                        .color(tokens::TEXT_SECONDARY),
                ),
        )
}

/// The real collapsed silhouette at the current shape and surface.
///
/// This mirrors the notch's own fill, gradient, rim and inner band using the
/// same tokens and [`crate::notch::metrics`], so Black, Graphite and Glass read
/// in the preview exactly as they do at the top edge.
fn preview_silhouette(shape: Shape, surface: Surface) -> El {
    let metrics = crate::notch::metrics(shape, Visibility::Collapsed);
    let (body_top, body_bottom) = surface.body_gradient();
    let silhouette = el()
        .key("preview-notch")
        .size(metrics.width, metrics.height)
        .fill(surface.body_fill())
        .gradient(body_top, body_bottom)
        .center()
        .child(preview_edge(shape, metrics))
        .child(
            text("9:41")
                .key("preview-clock")
                .font(tokens::CLOCK_TEXT)
                .color(tokens::TEXT_PRIMARY),
        );
    match shape {
        Shape::Notch => silhouette
            .border(tokens::NOTCH_RIM_WIDTH, tokens::NOTCH_RIM)
            .corners([0.0, 0.0, metrics.radius, metrics.radius]),
        Shape::Island => silhouette
            .border(tokens::ISLAND_RIM_WIDTH, tokens::ISLAND_RIM)
            .radius(metrics.radius),
    }
}

/// The preview's inner edge: the same Island band and Notch bone line as the
/// live notch, pinned inside the outer rim so the silhouette never grows.
fn preview_edge(shape: Shape, metrics: NotchMetrics) -> El {
    match shape {
        Shape::Island => el()
            .key("preview-notch-inner")
            .pin(
                Some(tokens::ISLAND_RIM_WIDTH),
                Some(tokens::ISLAND_RIM_WIDTH),
                Some(tokens::ISLAND_RIM_WIDTH),
                Some(tokens::ISLAND_RIM_WIDTH),
            )
            .radius((metrics.radius - tokens::ISLAND_RIM_WIDTH).max(0.0))
            .border(tokens::ISLAND_BAND_WIDTH, tokens::ISLAND_BAND),
        Shape::Notch => el()
            .key("preview-notch-inner")
            .pin(
                Some(tokens::NOTCH_RIM_WIDTH),
                Some(tokens::NOTCH_RIM_WIDTH),
                Some(tokens::NOTCH_RIM_WIDTH),
                Some(tokens::NOTCH_RIM_WIDTH),
            )
            .corners([
                0.0,
                0.0,
                (metrics.radius - tokens::NOTCH_RIM_WIDTH).max(0.0),
                (metrics.radius - tokens::NOTCH_RIM_WIDTH).max(0.0),
            ])
            .border(tokens::NOTCH_INNER_WIDTH, tokens::NOTCH_INNER),
    }
}

/// The caption and accessible name for the current shape/surface pair.
fn preview_caption(shape: Shape, surface: Surface) -> &'static str {
    match (shape, surface) {
        (Shape::Notch, Surface::Black) => "Notch · Black",
        (Shape::Notch, Surface::Graphite) => "Notch · Graphite",
        (Shape::Notch, Surface::Glass) => "Notch · Glass",
        (Shape::Island, Surface::Black) => "Island · Black",
        (Shape::Island, Surface::Graphite) => "Island · Graphite",
        (Shape::Island, Surface::Glass) => "Island · Glass",
    }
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

/// Media: the progress style and the source and volume scope.
fn media(state: &SettingsWindowState) -> El {
    col()
        .w_full()
        .gap(tokens::SETTINGS_SECTION_GAP)
        .child(page_head(Page::Media))
        .child(section("Progress", vec![media_progress_style_row(state)]))
        .child(section(
            "Media sources",
            vec![
                unavailable_row(
                    "media-source",
                    "Source allow list",
                    "Per-app media filter not built",
                ),
                unavailable_row(
                    "media-volume",
                    "Volume in the media card",
                    "Lives in Controls",
                ),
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
            "Preview",
            vec![
                preview_enabled_row(state),
                preview_size_row(state),
                preview_middle_click_row(state),
            ],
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

/// Taskbar: the replacement, its theme, work area and beta acrylic.
fn taskbar(state: &SettingsWindowState) -> El {
    col()
        .w_full()
        .gap(tokens::SETTINGS_SECTION_GAP)
        .child(page_head(Page::Taskbar))
        .child(section(
            "Bar",
            vec![
                taskbar_mode_row(state),
                taskbar_all_displays_row(state),
                taskbar_layout_row(state),
                taskbar_theme_row(state),
            ],
        ))
        .child(section(
            "Dock",
            vec![
                taskbar_islands_row(state),
                taskbar_dock_size_row(state),
                taskbar_tray_row(state),
            ],
        ))
        .child(section(
            "Window",
            vec![
                taskbar_auto_hide_row(state),
                taskbar_search_affordance_row(state),
            ],
        ))
        .child(section("Beta", vec![taskbar_acrylic_row(state)]))
}

/// Search: HyperSearch, its shortcut, result scope and the bar entry.
fn search(state: &SettingsWindowState) -> El {
    col()
        .w_full()
        .gap(tokens::SETTINGS_SECTION_GAP)
        .child(page_head(Page::Search))
        .child(section(
            "HyperSearch",
            vec![search_hypersearch_row(state), search_shortcut_row(state)],
        ))
        .child(section("Uninstall", vec![search_uninstall_mode_row(state)]))
        .child(section(
            "Results",
            vec![
                search_file_limit_row(state),
                search_web_engine_row(),
                search_bookmarks_row(state),
                search_recent_row(state),
            ],
        ))
        .child(section(
            "Bar",
            vec![search_engine_row(state), search_capture_row()],
        ))
}

/// Clipboard: the retained-entry limit, Clear and the image status.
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
            "Capture",
            vec![status_row(
                "clipboard-images",
                "Images",
                "Captured with bounded thumbnails; copy keeps the original pixels",
                "Available",
            )],
        ))
        .child(section(
            "Memory",
            vec![status_row(
                "clipboard-pins",
                "Pinned snippets",
                "Kept in memory until the app exits",
                "Available",
            )],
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

/// Shortcuts: points at the Search page and states rebinding is not built.
fn shortcuts() -> El {
    col()
        .w_full()
        .gap(tokens::SETTINGS_SECTION_GAP)
        .child(page_head(Page::Shortcuts))
        .child(section(
            "Keyboard",
            vec![
                status_row(
                    "toggle-notch",
                    "HyperSearch shortcut",
                    "Alt+Space toggles HyperSearch; configure it on the Search page",
                    "Alt + Space",
                ),
                unavailable_row(
                    "change-shortcut",
                    "Rebind shortcuts",
                    "General rebinding is not built; the HyperSearch shortcut lives on the Search page",
                ),
            ],
        ))
}

/// Advanced: the settings file, diagnostics copy and the two-press reset.
fn advanced(state: &SettingsWindowState) -> El {
    col()
        .w_full()
        .gap(tokens::SETTINGS_SECTION_GAP)
        .child(page_head(Page::Advanced))
        .child(section(
            "Data",
            vec![status_row(
                "settings-file",
                "Settings file",
                "Schema 5, stored in the app data folder",
                "Schema 5",
            )],
        ))
        .child(section("Support", vec![copy_diagnostics_row(state)]))
        .child(section("Reset", vec![reset_settings_row(state)]))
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
