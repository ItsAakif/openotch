//! The mounted settings pages.
//!
//! The registry below is the only source for the nav and the search index, so
//! a page that is not listed here cannot appear in either.

use openotch_platform::search::SettingsEntry;
use openotch_ui::rune::{El, col, el, text};
use openotch_ui::{settings_tokens as st, tokens};

use crate::config::{CURRENT_SCHEMA, Extras};
use crate::notch::{CollapsedStyle, NotchMetrics, Shape, Surface, Visibility};

use super::SettingsWindowState;
use super::rows::{
    accent_hex_row, accent_source_row, ai_usage_row, capture_row, capture_tools_row,
    clipboard_categories_row, clipboard_clear_row, clipboard_limit_row, clipboard_manager_row,
    clock_seconds_row, close_delay_row, collapsed_style_row, copy_diagnostics_row, dock_extras_row,
    dynamic_color_row, github_row, github_user_row, label_gap, live_wallpaper_row,
    media_lyrics_row, media_progress_style_row, memory_auto_clean_row, memory_auto_threshold_row,
    memory_panel_row, monitor_row, open_delay_row, open_on_row, preview_enabled_row,
    preview_middle_click_row, preview_size_row, quick_commands_row, quick_look_row,
    reduce_motion_row, remember_last_tool_row, reserve_row, reset_settings_row,
    search_bookmarks_row, search_capture_row, search_engine_row, search_file_limit_row,
    search_hypersearch_row, search_recent_row, search_shortcut_row, search_uninstall_mode_row,
    search_web_engine_row, secondary_color_row, section, section_label, shape_row, shelf_tiles_row,
    startup_row, status_row, storage_cleaner_row, system_widgets_row, taskbar_acrylic_row,
    taskbar_all_displays_row, taskbar_auto_hide_row, taskbar_dock_size_row, taskbar_islands_row,
    taskbar_layout_row, taskbar_mode_row, taskbar_search_affordance_row, taskbar_theme_row,
    taskbar_tray_row, theme_row, todo_row, wallpaper_picker_row, weather_city_row, weather_row,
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
    /// Media progress style.
    Media,
    /// Last tool, clock and hover previews.
    Panels,
    /// The Windows taskbar replacement and its work-area reservation.
    Taskbar,
    /// HyperSearch, its shortcut, result scope and bar entry.
    Search,
    /// Fast filename index, detected drives, exclusions and live status.
    SearchIndex,
    /// In-memory clipboard history.
    Clipboard,
    /// Opt-in extra features and widgets.
    Extras,
    /// Desktop wallpapers from the user's own pictures, while gated on.
    Wallpaper,
    /// Motion preferences.
    Accessibility,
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
            Page::Extras => "extras",
            Page::Wallpaper => "wallpaper",
            Page::Accessibility => "accessibility",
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
        key: "collapsed-style",
        title: "Collapsed style",
        description: "The full bar, or a thin line that opens on hover",
        synonyms: &[
            "minimal",
            "minimal line",
            "minimal-line",
            "thin line",
            "collapsed",
            "bar",
        ],
        keywords: &["appearance", "notch"],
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
        key: "secondary",
        title: "Accent colour",
        description: "Pick a preset accent; every shell follows it",
        synonyms: &[
            "secondary",
            "accent",
            "colour",
            "color",
            "teal",
            "cyan",
            "palette",
            "preset",
            "swatches",
        ],
        keywords: &["appearance", "theme"],
    },
    RowSpec {
        key: "accent-hex",
        title: "Custom accent hex",
        description: "Pick a custom accent from a #RRGGBB colour",
        synonyms: &[
            "hex",
            "hex colour",
            "hex color",
            "hex picker",
            "picker",
            "colour",
            "color",
            "colour picker",
            "color picker",
            "rrggbb",
            "custom",
            "custom colour",
            "custom color",
        ],
        keywords: &["appearance", "theme", "accent"],
    },
    RowSpec {
        key: "dynamic",
        title: "Dynamic colour",
        description: "Lift the near-black body with a lighter secondary tint",
        synonyms: &["dynamic", "wallpaper", "tint", "haze", "background"],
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

const MEDIA_ROWS: &[RowSpec] = &[RowSpec {
    key: "media-progress",
    title: "Progress style",
    description: "How the media bar shows its position",
    synonyms: &["progress", "style", "line", "segments", "slim"],
    keywords: &["media", "progress"],
}];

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
        title: "Capture Windows key and Win+S",
        description: "Intercept Win, Win+S and Win+Q while Openotch replaces the taskbar",
        synonyms: &[
            "win q",
            "win s",
            "windows key",
            "capture",
            "hook",
            "keyboard",
            "win key",
        ],
        keywords: &["search", "shortcut", "keyboard", "taskbar"],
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
        description: "Empty the in-memory clipboard history",
        synonyms: &["clear", "empty", "history"],
        keywords: &["clipboard"],
    },
];

const EXTRAS_ROWS: &[RowSpec] = &[
    RowSpec {
        key: "memory-panel",
        title: "Memory panel",
        description: "Show the Memory & storage tab in the notch",
        synonyms: &["memory", "ram", "panel", "storage", "memory panel"],
        keywords: &["extras", "memory", "ram"],
    },
    RowSpec {
        key: "memory-auto-clean",
        title: "Auto-clean RAM",
        description: "Trim memory when usage passes the threshold",
        synonyms: &["auto clean", "ram", "memory", "trim", "threshold"],
        keywords: &["extras", "memory", "ram"],
    },
    RowSpec {
        key: "memory-auto-threshold",
        title: "Auto-clean threshold",
        description: "Memory usage that triggers auto-clean",
        synonyms: &["threshold", "memory", "ram", "percent", "auto clean"],
        keywords: &["extras", "memory", "ram"],
    },
    RowSpec {
        key: "storage-cleaner",
        title: "Storage cleaner",
        description: "Scan and clear temporary caches",
        synonyms: &["storage", "temp", "cache", "temporary", "disk", "clean"],
        keywords: &["extras", "storage", "temp"],
    },
    RowSpec {
        key: "shelf-tiles",
        title: "Shelf tile view",
        description: "Show shelf files as a paged grid of tiles",
        synonyms: &["shelf", "tiles", "grid", "files", "paged"],
        keywords: &["extras", "shelf"],
    },
    RowSpec {
        key: "clipboard-categories",
        title: "Clipboard categories",
        description: "Filter clipboard history by type and pinned items",
        synonyms: &["clipboard", "categories", "filter", "pinned", "history"],
        keywords: &["extras", "clipboard"],
    },
    RowSpec {
        key: "clipboard-manager",
        title: "Clipboard manager shortcut",
        description: "Open clipboard history from a global shortcut \u{2014} coming soon",
        synonyms: &["clipboard", "manager", "shortcut", "hotkey", "win v"],
        keywords: &["extras", "clipboard"],
    },
    RowSpec {
        key: "quick-look",
        title: "Quick Look previews",
        description: "Preview files with Space without opening them \u{2014} coming soon",
        synonyms: &["quick look", "preview", "space", "files"],
        keywords: &["extras", "preview"],
    },
    RowSpec {
        key: "wallpaper-picker",
        title: "Wallpaper picker",
        description: "Choose desktop wallpapers from a thumbnail grid",
        synonyms: &["wallpaper", "picker", "thumbnails", "desktop", "background"],
        keywords: &["extras", "wallpaper"],
    },
    RowSpec {
        key: "live-wallpaper",
        title: "Live video wallpaper",
        description: "Play a video behind the desktop (paused when covered) \u{2014} coming soon",
        synonyms: &["wallpaper", "live", "video", "desktop", "background"],
        keywords: &["extras", "wallpaper", "video"],
    },
    RowSpec {
        key: "quick-commands",
        title: "Quick commands",
        description: "Math, units and commands in HyperSearch",
        synonyms: &["commands", "math", "units", "calculator", "hypersearch"],
        keywords: &["extras", "commands"],
    },
    RowSpec {
        key: "system-widgets",
        title: "System widgets",
        description: "CPU, memory, disk and network widgets \u{2014} coming soon",
        synonyms: &["widgets", "cpu", "memory", "disk", "network", "system"],
        keywords: &["extras", "widgets"],
    },
    RowSpec {
        key: "weather",
        title: "Weather",
        description: "Show the weather widget in the notch \u{2014} coming soon",
        synonyms: &["weather", "forecast", "temperature", "widget"],
        keywords: &["extras", "weather"],
    },
    RowSpec {
        key: "weather-city",
        title: "Weather city",
        description: "City for the weather widget; empty uses your location",
        synonyms: &["weather", "city", "location", "forecast"],
        keywords: &["extras", "weather"],
    },
    RowSpec {
        key: "github",
        title: "GitHub contributions",
        description: "Show your GitHub contribution graph \u{2014} coming soon",
        synonyms: &["github", "contributions", "graph", "widget"],
        keywords: &["extras", "github"],
    },
    RowSpec {
        key: "github-user",
        title: "GitHub user",
        description: "GitHub username for the contributions graph",
        synonyms: &["github", "user", "username", "contributions"],
        keywords: &["extras", "github"],
    },
    RowSpec {
        key: "ai-usage",
        title: "AI usage monitor",
        description: "Show local AI token usage in the notch \u{2014} coming soon",
        synonyms: &["ai", "usage", "tokens", "monitor", "claude", "codex"],
        keywords: &["extras", "ai"],
    },
    RowSpec {
        key: "media-lyrics",
        title: "Media lyrics",
        description: "Fetch synced lyrics for the playing track \u{2014} coming soon",
        synonyms: &["lyrics", "media", "music", "song"],
        keywords: &["extras", "lyrics", "media"],
    },
    RowSpec {
        key: "todo",
        title: "To-do & reminders",
        description: "Keep a local to-do list and reminders \u{2014} coming soon",
        synonyms: &["todo", "to-do", "reminders", "tasks", "list"],
        keywords: &["extras", "todo"],
    },
    RowSpec {
        key: "capture-tools",
        title: "Screenshot & colour picker",
        description: "Take screenshots, pick colours and annotate",
        synonyms: &["screenshot", "snip", "colour", "color", "picker", "capture"],
        keywords: &["extras", "screenshot", "capture"],
    },
    RowSpec {
        key: "dock-extras",
        title: "Dock extras",
        description: "Add dock magnification, Recycle Bin and window hotkeys \u{2014} coming soon",
        synonyms: &[
            "dock",
            "magnify",
            "magnification",
            "recycle bin",
            "hotkeys",
            "taskbar",
        ],
        keywords: &["extras", "dock", "taskbar"],
    },
];

const WALLPAPER_ROWS: &[RowSpec] = &[
    RowSpec {
        key: "pictures-folder",
        title: "Pictures folder",
        description: "Choose a folder of your own pictures",
        synonyms: &[
            "wallpaper",
            "desktop",
            "background",
            "picture",
            "pictures",
            "folder",
        ],
        keywords: &["wallpaper", "folder"],
    },
    RowSpec {
        key: "fit",
        title: "Fit",
        description: "How Windows scales the picture on your desktop",
        synonyms: &[
            "wallpaper",
            "desktop",
            "background",
            "fill",
            "stretch",
            "center",
            "centre",
            "span",
            "scale",
        ],
        keywords: &["wallpaper", "fit"],
    },
];

const ACCESSIBILITY_ROWS: &[RowSpec] = &[RowSpec {
    key: "reduce-motion",
    title: "Reduce motion",
    description: "Remove the opening spring",
    synonyms: &["animation", "motion", "accessibility"],
    keywords: &["motion"],
}];

const ADVANCED_ROWS: &[RowSpec] = &[
    RowSpec {
        key: "settings-file",
        title: "Settings file",
        description: "Stored in the app data folder",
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
        description: "Installed app version",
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
        subtitle: "How the media card shows progress.",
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
        page: Page::Extras,
        title: "Extras",
        subtitle: "Optional tools you choose to turn on",
        rows: EXTRAS_ROWS,
    },
    PageSpec {
        page: Page::Wallpaper,
        title: "Wallpaper",
        subtitle: "Choose a desktop wallpaper from your own pictures",
        rows: WALLPAPER_ROWS,
    },
    PageSpec {
        page: Page::Accessibility,
        title: "Accessibility",
        subtitle: "Motion preferences.",
        rows: ACCESSIBILITY_ROWS,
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

/// The page the window actually shows: Wallpaper falls back to Extras while
/// its `extras.wallpaper_picker` gate is off.
#[must_use]
pub fn effective_page(page: Page, extras: &Extras) -> Page {
    if page == Page::Wallpaper && !extras.wallpaper_picker {
        Page::Extras
    } else {
        page
    }
}

/// The page body for the selected page.
pub fn view(state: &SettingsWindowState) -> El {
    match effective_page(state.page, &state.extras) {
        Page::General => general(state),
        Page::Appearance => appearance(state),
        Page::Motion => motion(state),
        Page::Media => media(state),
        Page::Panels => panels(state),
        Page::Taskbar => taskbar(state),
        Page::Search => search(state),
        Page::SearchIndex => super::search_index::view(state),
        Page::Clipboard => clipboard(state),
        Page::Extras => extras(state),
        Page::Wallpaper => super::wallpaper::view(state),
        Page::Accessibility => accessibility(state),
        Page::Advanced => advanced(state),
        Page::About => about(),
    }
}

/// The one-line subtitle for `page`.
pub fn subtitle(page: Page) -> &'static str {
    PAGE_SPECS
        .iter()
        .find(|spec| spec.page == page)
        .map_or("", |spec| spec.subtitle)
}

/// The fixed page title block: caption, large title and muted subtitle.
pub(super) fn page_head(page: Page) -> El {
    let heading = title(page);
    col()
        .key(format!("settings-page-{}", page.key()))
        .w_full()
        .gap(st::PAGE_HEAD_GAP)
        .child(
            text("SETTINGS")
                .key("settings-page-eyebrow")
                .font(st::PAGE_CAPTION_TEXT)
                .color(tokens::TEXT_SECONDARY),
        )
        .child(
            text(heading)
                .key("settings-page-title")
                .font(st::PAGE_TITLE_TEXT)
                .color(tokens::TEXT_PRIMARY)
                .role("heading")
                .label(heading),
        )
        .child(
            text(subtitle(page))
                .key("settings-page-subtitle")
                .font(st::PAGE_SUBTITLE_TEXT)
                .color(tokens::TEXT_SECONDARY)
                .wrap(),
        )
}

/// General: display, startup, reservation and capture.
fn general(state: &SettingsWindowState) -> El {
    col()
        .w_full()
        .gap(st::SECTION_GAP)
        .child(section("Display", vec![monitor_row(state)]))
        .child(section("Startup", vec![startup_row(state)]))
        .child(section(
            "Window",
            vec![reserve_row(state), capture_row(state)],
        ))
}

/// Appearance: the compact live silhouette preview first under the page head,
/// then silhouette, theme, collapsed style, accent source, accent presets,
/// custom accent hex and dynamic tint. The preview is visible without
/// scrolling; the rows below stay reachable by scrolling.
fn appearance(state: &SettingsWindowState) -> El {
    col()
        .w_full()
        .gap(st::SECTION_GAP)
        .child(preview_section(state))
        .child(section(
            "Appearance",
            vec![
                shape_row(state),
                theme_row(state),
                collapsed_style_row(state),
                accent_source_row(state),
                secondary_color_row(state),
                accent_hex_row(state),
                dynamic_color_row(state),
            ],
        ))
}

/// The compact live silhouette preview, directly under the page head.
///
/// It re-renders from `state.shape`, `state.collapsed_style` and the surface
/// whenever the page is rebuilt by a press, so there is no second state or
/// per-frame loop. The iOS shell is always glass; only the Material shell
/// keeps its saved body preset.
fn preview_section(state: &SettingsWindowState) -> El {
    let surface = state.effective_surface();
    let caption = preview_caption(state.shape, surface, state.collapsed_style);
    let content = match state.collapsed_style {
        CollapsedStyle::Bar => col()
            .key("settings-preview-screen")
            .w_frac(tokens::SETTINGS_PREVIEW_SCREEN_WIDTH_FRAC)
            .h(tokens::SETTINGS_PREVIEW_SCREEN_HEIGHT)
            .radius(tokens::SETTINGS_PREVIEW_SCREEN_RADIUS)
            .fill(tokens::SURFACE_RAISED)
            .border(st::CARD_BORDER_WIDTH, tokens::CARD_BORDER)
            .items_center()
            .justify_start()
            .child(preview_silhouette(state.shape, surface)),
        CollapsedStyle::MinimalLine => preview_minimal_line(state.shape),
    };
    col()
        .key("settings-preview-section")
        .w_full()
        .child(section_label("Live preview"))
        .child(label_gap())
        .child(
            col()
                .w_full()
                .gap(st::SECTION_LABEL_GAP)
                .child(
                    el().key("settings-preview")
                        .w_full()
                        .py(st::SECTION_LABEL_GAP)
                        .px(st::CONTENT_PADDING)
                        .radius(st::CARD_RADIUS)
                        .fill(tokens::SURFACE_HOVER)
                        .border(st::CARD_BORDER_WIDTH, st::CARD_BORDER)
                        .center()
                        // A selection press lands the preview at once; the live notch keeps
                        // its own shape spring, but the settings stage must not lag the rows.
                        .instant_changes()
                        .role("image")
                        .label(caption)
                        .child(content),
                )
                .child(
                    text(caption)
                        .key("preview-caption")
                        .font(tokens::CAPTION_TEXT)
                        .color(tokens::TEXT_SECONDARY),
                ),
        )
}

/// The live MinimalLine silhouette: a transparent top-edge strip carrying the
/// same thin centred line the notch draws when collapsed, at the same top gap.
fn preview_minimal_line(shape: Shape) -> El {
    let metrics =
        crate::notch::metrics_for_style(CollapsedStyle::MinimalLine, shape, Visibility::Collapsed);
    col()
        .key("settings-preview-top-edge")
        .w_frac(tokens::SETTINGS_PREVIEW_SCREEN_WIDTH_FRAC)
        .h(tokens::SETTINGS_PREVIEW_SCREEN_HEIGHT)
        .items_center()
        .justify_start()
        .pt(metrics.top_gap)
        .child(
            el().key("preview-minimal-line")
                .size(
                    tokens::HAZE_ISLAND_INDICATOR_WIDTH,
                    tokens::HAZE_ISLAND_INDICATOR_HEIGHT,
                )
                .radius(tokens::HAZE_ISLAND_INDICATOR_HEIGHT / 2.0)
                .fill(tokens::TEXT_SECONDARY),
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

/// The caption and accessible name for the current shape, surface and style.
fn preview_caption(shape: Shape, surface: Surface, style: CollapsedStyle) -> &'static str {
    match (style, shape, surface) {
        (CollapsedStyle::Bar, Shape::Notch, Surface::Black) => "Notch · Black",
        (CollapsedStyle::Bar, Shape::Notch, Surface::Graphite) => "Notch · Graphite",
        (CollapsedStyle::Bar, Shape::Notch, Surface::Glass) => "Notch · Glass",
        (CollapsedStyle::Bar, Shape::Island, Surface::Black) => "Island · Black",
        (CollapsedStyle::Bar, Shape::Island, Surface::Graphite) => "Island · Graphite",
        (CollapsedStyle::Bar, Shape::Island, Surface::Glass) => "Island · Glass",
        (CollapsedStyle::MinimalLine, Shape::Notch, Surface::Black) => {
            "Minimal line · Notch · Black"
        }
        (CollapsedStyle::MinimalLine, Shape::Notch, Surface::Graphite) => {
            "Minimal line · Notch · Graphite"
        }
        (CollapsedStyle::MinimalLine, Shape::Notch, Surface::Glass) => {
            "Minimal line · Notch · Glass"
        }
        (CollapsedStyle::MinimalLine, Shape::Island, Surface::Black) => {
            "Minimal line · Island · Black"
        }
        (CollapsedStyle::MinimalLine, Shape::Island, Surface::Graphite) => {
            "Minimal line · Island · Graphite"
        }
        (CollapsedStyle::MinimalLine, Shape::Island, Surface::Glass) => {
            "Minimal line · Island · Glass"
        }
    }
}

/// Motion: trigger and delays. Reduce motion lives on Accessibility.
fn motion(state: &SettingsWindowState) -> El {
    col().w_full().gap(st::SECTION_GAP).child(section(
        "Motion",
        vec![
            open_on_row(state),
            open_delay_row(state),
            close_delay_row(state),
        ],
    ))
}

/// Media: the progress style row.
fn media(state: &SettingsWindowState) -> El {
    col()
        .w_full()
        .gap(st::SECTION_GAP)
        .child(section("Progress", vec![media_progress_style_row(state)]))
}

/// Panels: last tool, clock seconds and hover previews.
fn panels(state: &SettingsWindowState) -> El {
    col()
        .w_full()
        .gap(st::SECTION_GAP)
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
}

/// Taskbar: the replacement, its theme, work area and beta acrylic.
fn taskbar(state: &SettingsWindowState) -> El {
    col()
        .w_full()
        .gap(st::SECTION_GAP)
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
        .gap(st::SECTION_GAP)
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
            vec![search_engine_row(state), search_capture_row(state)],
        ))
}

/// Clipboard: the retained-entry limit and Clear history.
fn clipboard(state: &SettingsWindowState) -> El {
    col().w_full().gap(st::SECTION_GAP).child(section(
        "History",
        vec![clipboard_limit_row(state), clipboard_clear_row(state)],
    ))
}

/// Extras: opt-in tools grouped by the area they extend.
fn extras(state: &SettingsWindowState) -> El {
    col()
        .w_full()
        .gap(st::SECTION_GAP)
        .child(section(
            "Memory & storage",
            vec![
                memory_panel_row(state),
                memory_auto_clean_row(state),
                memory_auto_threshold_row(state),
                storage_cleaner_row(state),
            ],
        ))
        .child(section(
            "Shelf & clipboard",
            vec![
                shelf_tiles_row(state),
                clipboard_categories_row(state),
                clipboard_manager_row(state),
                quick_look_row(state),
            ],
        ))
        .child(section(
            "Wallpaper",
            vec![wallpaper_picker_row(state), live_wallpaper_row(state)],
        ))
        .child(section(
            "Tools & widgets",
            vec![
                quick_commands_row(state),
                system_widgets_row(state),
                weather_row(state),
                weather_city_row(state),
                github_row(state),
                github_user_row(state),
                ai_usage_row(state),
                media_lyrics_row(state),
                todo_row(state),
                capture_tools_row(state),
                dock_extras_row(state),
            ],
        ))
}

/// Accessibility: the reduce-motion switch.
fn accessibility(state: &SettingsWindowState) -> El {
    col()
        .w_full()
        .gap(st::SECTION_GAP)
        .child(section("Motion", vec![reduce_motion_row(state)]))
}

/// Advanced: the settings file, diagnostics copy and the two-press reset.
fn advanced(state: &SettingsWindowState) -> El {
    let schema = format!("Schema {CURRENT_SCHEMA}");
    let settings_file = format!("Schema {CURRENT_SCHEMA}, stored in the app data folder");
    col()
        .w_full()
        .gap(st::SECTION_GAP)
        .child(section(
            "Data",
            vec![status_row(
                "settings-file",
                "Settings file",
                &settings_file,
                &schema,
            )],
        ))
        .child(section("Support", vec![copy_diagnostics_row(state)]))
        .child(section("Reset", vec![reset_settings_row(state)]))
}

/// About: build, licence, source and the local-only statement.
fn about() -> El {
    col().w_full().gap(st::SECTION_GAP).child(section(
        "About",
        vec![
            status_row("version", "Version", "Installed app version", "0.1.0"),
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
