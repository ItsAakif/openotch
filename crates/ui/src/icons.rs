//! The monochrome icon catalog used by the panel and settings entry point.
//!
//! Every icon is a 24-unit square SVG body drawn in the element's `.color()`.
//! They are original line drawings: 1.8-unit strokes with round caps and joins,
//! so they stay legible at the 18 pt size the panel uses. None of these are
//! copied from a proprietary package.

use rune::Icon;

/// The 25 minute timer tab.
pub const TIMER: Icon = Icon {
    name: "openotch-timer",
    view: 24.0,
    body: r#"<circle cx="12" cy="13" r="8" fill="none" stroke="currentColor" stroke-width="1.8"/><path d="M12 9v4l2.5 1.5M9 2h6M12 2v3" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The clipboard history tab.
pub const CLIPBOARD: Icon = Icon {
    name: "openotch-clipboard",
    view: 24.0,
    body: r#"<rect x="5" y="4" width="14" height="17" rx="2" fill="none" stroke="currentColor" stroke-width="1.8"/><path d="M9 4V2h6v2M8 10h8M8 14h8M8 18h5" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The now-playing media tab.
pub const MUSIC: Icon = Icon {
    name: "openotch-music",
    view: 24.0,
    body: r#"<path d="M9 18V6l10-2v12" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><circle cx="6.5" cy="18" r="2.5" fill="none" stroke="currentColor" stroke-width="1.8"/><circle cx="16.5" cy="16" r="2.5" fill="none" stroke="currentColor" stroke-width="1.8"/>"#,
};

/// The system activity tab.
pub const ACTIVITY: Icon = Icon {
    name: "openotch-activity",
    view: 24.0,
    body: r#"<path d="M3 12h4l2.5-6 4 12 2.5-6h5" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The quick controls tab.
pub const SLIDERS: Icon = Icon {
    name: "openotch-sliders",
    view: 24.0,
    body: r#"<path d="M4 7h16M4 12h16M4 17h16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/><circle cx="9" cy="7" r="2" fill="currentColor"/><circle cx="15" cy="12" r="2" fill="currentColor"/><circle cx="8" cy="17" r="2" fill="currentColor"/>"#,
};

/// The immediate calculator tab.
pub const CALCULATOR: Icon = Icon {
    name: "openotch-calculator",
    view: 24.0,
    body: r#"<rect x="5" y="3" width="14" height="18" rx="2" fill="none" stroke="currentColor" stroke-width="1.8"/><path d="M8 7h8M8 11h2M14 11h2M8 15h2M14 15h2" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>"#,
};

/// The Openotch notch wordmark used by the settings header tile.
pub const WORDMARK: Icon = Icon {
    name: "openotch-wordmark",
    view: 24.0,
    body: r#"<path d="M2 5h20a1 1 0 0 1 1 1v5a1 1 0 0 1-1 1h-4a6 6 0 0 0-12 0H2a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1z" fill="currentColor"/>"#,
};

/// The settings entry point.
pub const GEAR: Icon = Icon {
    name: "openotch-gear",
    view: 24.0,
    body: r#"<circle cx="12" cy="12" r="3.5" fill="none" stroke="currentColor" stroke-width="1.8"/><circle cx="12" cy="12" r="7.5" fill="none" stroke="currentColor" stroke-width="1.8"/><path d="M12 2v2M12 20v2M2 12h2M20 12h2M5 5l1.5 1.5M17.5 17.5L19 19M19 5l-1.5 1.5M6.5 17.5L5 19" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>"#,
};

/// Output volume down.
pub const VOLUME_DOWN: Icon = Icon {
    name: "openotch-volume-down",
    view: 24.0,
    body: r#"<path d="M4 9h3l5-4v14l-5-4H4z" fill="currentColor"/><path d="M16 12h5" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>"#,
};

/// Output volume up.
pub const VOLUME_UP: Icon = Icon {
    name: "openotch-volume-up",
    view: 24.0,
    body: r#"<path d="M4 9h3l5-4v14l-5-4H4z" fill="currentColor"/><path d="M16 12h5M18.5 9.5v5" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>"#,
};

/// Output muted.
pub const MUTE: Icon = Icon {
    name: "openotch-mute",
    view: 24.0,
    body: r#"<path d="M4 9h3l5-4v14l-5-4H4z" fill="currentColor"/><path d="M16 9l5 6M21 9l-5 6" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>"#,
};

/// The previous transport control.
pub const PREVIOUS: Icon = Icon {
    name: "openotch-previous",
    view: 24.0,
    body: r#"<path d="M6 5v14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/><path d="M20 6l-9 6 9 6V6z" fill="currentColor"/>"#,
};

/// The next transport control.
pub const NEXT: Icon = Icon {
    name: "openotch-next",
    view: 24.0,
    body: r#"<path d="M18 5v14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/><path d="M4 6l9 6-9 6V6z" fill="currentColor"/>"#,
};

/// The play transport control.
pub const PLAY: Icon = Icon {
    name: "openotch-play",
    view: 24.0,
    body: r#"<path d="M8 5l11 7-11 7V5z" fill="currentColor"/>"#,
};

/// The pause transport control.
pub const PAUSE: Icon = Icon {
    name: "openotch-pause",
    view: 24.0,
    body: r#"<rect x="7" y="5" width="3.5" height="14" rx="1" fill="currentColor"/><rect x="13.5" y="5" width="3.5" height="14" rx="1" fill="currentColor"/>"#,
};

/// Processor load on the System tab.
pub const CPU: Icon = Icon {
    name: "openotch-cpu",
    view: 24.0,
    body: r#"<rect x="7" y="7" width="10" height="10" rx="2" fill="none" stroke="currentColor" stroke-width="1.8"/><rect x="10" y="10" width="4" height="4" rx="1" fill="none" stroke="currentColor" stroke-width="1.8"/><path d="M9 4v3M15 4v3M9 17v3M15 17v3M4 9h3M4 15h3M17 9h3M17 15h3" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>"#,
};

/// Memory use on the System tab.
pub const MEMORY: Icon = Icon {
    name: "openotch-memory",
    view: 24.0,
    body: r#"<rect x="3" y="7" width="18" height="10" rx="2" fill="none" stroke="currentColor" stroke-width="1.8"/><path d="M8 7V4M12 7V4M16 7V4M8 20v-3M12 20v-3M16 20v-3" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>"#,
};

/// Battery charge on the System tab.
pub const BATTERY: Icon = Icon {
    name: "openotch-battery",
    view: 24.0,
    body: r#"<rect x="3" y="8" width="16" height="9" rx="2" fill="none" stroke="currentColor" stroke-width="1.8"/><path d="M21 11v3" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/><rect x="6" y="11" width="6" height="3" rx="1" fill="currentColor"/>"#,
};

/// A pushpin, used to pin one clipboard entry.
pub const PIN: Icon = Icon {
    name: "openotch-pin",
    view: 24.0,
    body: r#"<path d="M9 3h6l-1 5 3 3v2H7v-2l3-3z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"/><path d="M12 13v8" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>"#,
};

/// Display brightness, used by the disabled brightness tile.
pub const BRIGHTNESS: Icon = Icon {
    name: "openotch-brightness",
    view: 24.0,
    body: r#"<circle cx="12" cy="12" r="4" fill="none" stroke="currentColor" stroke-width="1.8"/><path d="M12 2v3M12 19v3M2 12h3M19 12h3M5 5l2 2M17 17l2 2M19 5l-2 2M7 17l-2 2" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>"#,
};

/// The More drawer tab: a 3 x 3 grid of dots.
pub const MORE: Icon = Icon {
    name: "openotch-more",
    view: 24.0,
    body: r#"<circle cx="6" cy="6" r="1.7" fill="currentColor"/><circle cx="12" cy="6" r="1.7" fill="currentColor"/><circle cx="18" cy="6" r="1.7" fill="currentColor"/><circle cx="6" cy="12" r="1.7" fill="currentColor"/><circle cx="12" cy="12" r="1.7" fill="currentColor"/><circle cx="18" cy="12" r="1.7" fill="currentColor"/><circle cx="6" cy="18" r="1.7" fill="currentColor"/><circle cx="12" cy="18" r="1.7" fill="currentColor"/><circle cx="18" cy="18" r="1.7" fill="currentColor"/>"#,
};

/// The planned Files tool: a folder.
pub const FILES: Icon = Icon {
    name: "openotch-files",
    view: 24.0,
    body: r#"<path d="M3.5 7a2 2 0 0 1 2-2h4.2l2.1 2.1H18.5a2 2 0 0 1 2 2V18a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2V7z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"/><path d="M3.5 9.5h17" fill="none" stroke="currentColor" stroke-width="1.8"/>"#,
};

/// The planned Calendar tool: a month page.
pub const CALENDAR: Icon = Icon {
    name: "openotch-calendar",
    view: 24.0,
    body: r#"<rect x="3.5" y="5" width="17" height="16" rx="2.5" fill="none" stroke="currentColor" stroke-width="1.8"/><path d="M3.5 9.5h17M8 3v4M16 3v4" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/><path d="M8 13h2M14 13h2M8 17h2M14 17h2" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>"#,
};

/// The Windows logo: four tilted panes, used by the bar's Start affordance.
///
/// This is an original four-pane drawing, not a copied Windows asset.
pub const WINDOWS: Icon = Icon {
    name: "openotch-windows",
    view: 24.0,
    body: r#"<path d="M3 5.4 11 4.2v7.3H3zM13 4 21 2.8v8.7h-8zM3 12.5h8v7.3l-8-1.2zM13 12.5h8v8.7l-8-1.2z" fill="currentColor"/>"#,
};

/// Search: a magnifier, never a browser globe.
pub const SEARCH: Icon = Icon {
    name: "openotch-search",
    view: 24.0,
    body: r#"<circle cx="10.5" cy="10.5" r="6.5" fill="none" stroke="currentColor" stroke-width="1.8"/><path d="M15.4 15.4 21 21" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>"#,
};

/// Hidden notification icons: a downward chevron.
pub const CHEVRON_DOWN: Icon = Icon {
    name: "openotch-chevron-down",
    view: 24.0,
    body: r#"<path d="M6 9.5l6 6 6-6" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// The planned Notifications tool: a bell.
pub const NOTIFICATIONS: Icon = Icon {
    name: "openotch-notifications",
    view: 24.0,
    body: r#"<path d="M6.5 10a5.5 5.5 0 0 1 11 0c0 3.2 1 4.8 1.8 5.7.3.35.06.8-.35.8H5.05c-.41 0-.65-.45-.35-.8C5.5 14.8 6.5 13.2 6.5 10z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"/><path d="M10 19.5a2.2 2.2 0 0 0 4 0" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>"#,
};
