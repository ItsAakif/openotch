//! The Haze glyph set: original boxy line icons for the bento skin.
//!
//! Every icon is a 24-unit square drawn in the element's \`.color()\` with a
//! 1.5-unit stroke, square caps and mitred joins, so it reads as a flat, dense
//! silhouette rather than a rounded Material or iOS glyph. None of these are
//! copied from a proprietary package.

use rune::Icon;

/// The timer and clock.
pub const TIMER: Icon = Icon {
    name: "openotch-haze-timer",
    view: 24.0,
    body: r#"<rect x="4" y="4" width="16" height="16" rx="4" fill="none" stroke="currentColor" stroke-width="1.5"/><path d="M12 8v4.5l3 1.8" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square"/>"#,
};

/// Clipboard history.
pub const CLIPBOARD: Icon = Icon {
    name: "openotch-haze-clipboard",
    view: 24.0,
    body: r#"<rect x="5" y="4" width="14" height="17" rx="2" fill="none" stroke="currentColor" stroke-width="1.5"/><path d="M9 4V2.5h6V4M8 10h8M8 14h8M8 18h5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square"/>"#,
};

/// Now playing.
pub const MUSIC: Icon = Icon {
    name: "openotch-haze-music",
    view: 24.0,
    body: r#"<path d="M9 18V6l10-2v12" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square"/><rect x="4" y="15.5" width="5" height="5" rx="1" fill="currentColor"/><rect x="14" y="13.5" width="5" height="5" rx="1" fill="currentColor"/>"#,
};

/// System activity.
pub const ACTIVITY: Icon = Icon {
    name: "openotch-haze-activity",
    view: 24.0,
    body: r#"<path d="M3 12h4l2.5-5.5 4 11 2.5-5.5h5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square" stroke-linejoin="miter"/>"#,
};

/// Quick controls.
pub const SLIDERS: Icon = Icon {
    name: "openotch-haze-sliders",
    view: 24.0,
    body: r#"<path d="M4 6.5h16M4 12h16M4 17.5h16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square"/><rect x="7" y="4.5" width="4" height="4" rx="1" fill="currentColor"/><rect x="13" y="10" width="4" height="4" rx="1" fill="currentColor"/><rect x="6" y="15.5" width="4" height="4" rx="1" fill="currentColor"/>"#,
};

/// The More drawer.
pub const MORE: Icon = Icon {
    name: "openotch-haze-more",
    view: 24.0,
    body: r#"<rect x="4" y="4" width="6.5" height="6.5" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.5"/><rect x="13.5" y="4" width="6.5" height="6.5" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.5"/><rect x="4" y="13.5" width="6.5" height="6.5" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.5"/><rect x="13.5" y="13.5" width="6.5" height="6.5" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.5"/>"#,
};

/// Settings: a clean eight-tooth cog with a centred ring.
pub const GEAR: Icon = Icon {
    name: "openotch-haze-gear",
    view: 24.0,
    body: r#"<path d="M12 5v-2.2M12 21.2V19M5 12H2.8M21.2 12H19M7.05 7.05 5.5 5.5M18.5 18.5l-1.55-1.55M16.95 7.05 18.5 5.5M5.5 18.5l1.55-1.55" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square"/><circle cx="12" cy="12" r="6.7" fill="none" stroke="currentColor" stroke-width="1.5"/><circle cx="12" cy="12" r="3.1" fill="none" stroke="currentColor" stroke-width="1.5"/>"#,
};

/// Play.
pub const PLAY: Icon = Icon {
    name: "openotch-haze-play",
    view: 24.0,
    body: r#"<path d="M7 4.5l12 7.5-12 7.5z" fill="currentColor"/>"#,
};

/// Pause.
pub const PAUSE: Icon = Icon {
    name: "openotch-haze-pause",
    view: 24.0,
    body: r#"<rect x="6" y="4.5" width="4" height="15" rx="1" fill="currentColor"/><rect x="14" y="4.5" width="4" height="15" rx="1" fill="currentColor"/>"#,
};

/// Previous track.
pub const PREVIOUS: Icon = Icon {
    name: "openotch-haze-previous",
    view: 24.0,
    body: r#"<rect x="4" y="4.5" width="3" height="15" rx="1" fill="currentColor"/><path d="M20 4.5L8 12l12 7.5z" fill="currentColor"/>"#,
};

/// Next track.
pub const NEXT: Icon = Icon {
    name: "openotch-haze-next",
    view: 24.0,
    body: r#"<rect x="17" y="4.5" width="3" height="15" rx="1" fill="currentColor"/><path d="M4 4.5L16 12 4 19.5z" fill="currentColor"/>"#,
};

/// Volume up.
pub const VOLUME_UP: Icon = Icon {
    name: "openotch-haze-volume-up",
    view: 24.0,
    body: r#"<path d="M4 9h4l6-5v16l-6-5H4z" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="miter"/><path d="M17 9.5a4 4 0 0 1 0 5M19.5 7a7.5 7.5 0 0 1 0 10" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square"/>"#,
};

/// Volume down.
pub const VOLUME_DOWN: Icon = Icon {
    name: "openotch-haze-volume-down",
    view: 24.0,
    body: r#"<path d="M4 9h4l6-5v16l-6-5H4z" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="miter"/><path d="M17 10a3.5 3.5 0 0 1 0 4" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square"/>"#,
};

/// Mute.
pub const MUTE: Icon = Icon {
    name: "openotch-haze-mute",
    view: 24.0,
    body: r#"<path d="M4 9h4l6-5v16l-6-5H4z" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="miter"/><path d="M16.5 9.5l5 5M21.5 9.5l-5 5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square"/>"#,
};

/// Wi-Fi.
pub const WIFI: Icon = Icon {
    name: "openotch-haze-wifi",
    view: 24.0,
    body: r#"<path d="M3.5 9a13 13 0 0 1 17 0M6.5 12.5a8.5 8.5 0 0 1 11 0M9.5 16a4 4 0 0 1 5 0" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square"/><rect x="10.5" y="18.5" width="3" height="3" rx="1" fill="currentColor"/>"#,
};

/// Bluetooth.
pub const BLUETOOTH: Icon = Icon {
    name: "openotch-haze-bluetooth",
    view: 24.0,
    body: r#"<path d="M12 3v18l6-4.5-12-9 12-4.5z" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square" stroke-linejoin="miter"/>"#,
};

/// Night light.
pub const MOON: Icon = Icon {
    name: "openotch-haze-moon",
    view: 24.0,
    body: r#"<path d="M20 14.5A8.5 8.5 0 0 1 9.5 4a8.5 8.5 0 1 0 10.5 10.5z" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="miter"/>"#,
};

/// Focus.
pub const FOCUS: Icon = Icon {
    name: "openotch-haze-focus",
    view: 24.0,
    body: r#"<path d="M9 4H4v5M15 4h5v5M9 20H4v-5M15 20h5v-5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square"/><rect x="9" y="9" width="6" height="6" rx="1" fill="none" stroke="currentColor" stroke-width="1.5"/>"#,
};

/// Display brightness.
pub const BRIGHTNESS: Icon = Icon {
    name: "openotch-haze-brightness",
    view: 24.0,
    body: r#"<rect x="8" y="8" width="8" height="8" rx="1" fill="none" stroke="currentColor" stroke-width="1.5"/><path d="M12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3M5.3 5.3l2.1 2.1M16.6 16.6l2.1 2.1M18.7 5.3l-2.1 2.1M7.4 16.6l-2.1 2.1" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square"/>"#,
};

/// Battery.
pub const BATTERY: Icon = Icon {
    name: "openotch-haze-battery",
    view: 24.0,
    body: r#"<rect x="2.5" y="6" width="17" height="12" rx="2" fill="none" stroke="currentColor" stroke-width="1.5"/><rect x="21" y="10" width="2" height="4" fill="currentColor"/><rect x="5.5" y="9" width="8" height="6" rx="1" fill="currentColor"/>"#,
};

/// Battery charging.
pub const BATTERY_CHARGING: Icon = Icon {
    name: "openotch-haze-battery-charging",
    view: 24.0,
    body: r#"<rect x="2.5" y="6" width="17" height="12" rx="2" fill="none" stroke="currentColor" stroke-width="1.5"/><rect x="21" y="10" width="2" height="4" fill="currentColor"/><path d="M12.6 8L9.5 12.2h2.4L10.8 16l3.7-4.4h-2.4z" fill="currentColor"/>"#,
};

/// Task View: two overlapping windows.
pub const TASK_VIEW: Icon = Icon {
    name: "openotch-haze-task-view",
    view: 24.0,
    body: r#"<rect x="3.5" y="5" width="12" height="9.5" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.5"/><path d="M8.5 18.5h10a2 2 0 0 0 2-2v-7" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square" stroke-linejoin="miter"/>"#,
};

/// CPU.
pub const CPU: Icon = Icon {
    name: "openotch-haze-cpu",
    view: 24.0,
    body: r#"<rect x="6" y="6" width="12" height="12" rx="2" fill="none" stroke="currentColor" stroke-width="1.5"/><rect x="9.5" y="9.5" width="5" height="5" rx="1" fill="none" stroke="currentColor" stroke-width="1.5"/><path d="M9 2.5v3M15 2.5v3M9 18.5v3M15 18.5v3M2.5 9h3M18.5 9h3M2.5 15h3M18.5 15h3" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square"/>"#,
};

/// Memory.
pub const MEMORY: Icon = Icon {
    name: "openotch-haze-memory",
    view: 24.0,
    body: r#"<rect x="3" y="6" width="18" height="12" rx="2" fill="none" stroke="currentColor" stroke-width="1.5"/><rect x="6" y="9" width="4" height="6" rx="1" fill="currentColor"/><rect x="14" y="9" width="4" height="6" rx="1" fill="currentColor"/><path d="M7 3v3M12 3v3M17 3v3" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square"/>"#,
};

/// Pin.
pub const PIN: Icon = Icon {
    name: "openotch-haze-pin",
    view: 24.0,
    body: r#"<path d="M8 3.5h8M9.5 3.5v4l-2 3h9l-2-3v-4M12 10.5v10" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square" stroke-linejoin="miter"/>"#,
};

/// Globe and links.
pub const GLOBE: Icon = Icon {
    name: "openotch-haze-globe",
    view: 24.0,
    body: r#"<rect x="3.5" y="3.5" width="17" height="17" rx="8.5" fill="none" stroke="currentColor" stroke-width="1.5"/><path d="M3.5 12h17M12 3.5c3 3 3 14 0 17M12 3.5c-3 3-3 14 0 17" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square"/>"#,
};

/// Add.
pub const PLUS: Icon = Icon {
    name: "openotch-haze-plus",
    view: 24.0,
    body: r#"<path d="M12 4v16M4 12h16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square"/>"#,
};

/// Files and the shelf.
pub const FOLDER: Icon = Icon {
    name: "openotch-haze-folder",
    view: 24.0,
    body: r#"<path d="M3 19V5h6l2 3h10v11z" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="miter"/>"#,
};

/// Download.
pub const DOWNLOAD: Icon = Icon {
    name: "openotch-haze-download",
    view: 24.0,
    body: r#"<path d="M12 3v11M7.5 10L12 14.5l4.5-4.5M4 17v2h16v-2" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square" stroke-linejoin="miter"/>"#,
};

/// Send.
pub const SEND: Icon = Icon {
    name: "openotch-haze-send",
    view: 24.0,
    body: r#"<path d="M21 3L3 10l7 3 3 7z" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="miter"/><path d="M21 3L10 13" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square"/>"#,
};

/// Phone.
pub const PHONE: Icon = Icon {
    name: "openotch-haze-phone",
    view: 24.0,
    body: r#"<path d="M5 5h4l2 4-2.5 2a11 11 0 0 0 4.5 4.5l2-2.5 4 2v4h-2A15.5 15.5 0 0 1 5 7z" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="miter"/>"#,
};

/// Microphone.
pub const MIC: Icon = Icon {
    name: "openotch-haze-mic",
    view: 24.0,
    body: r#"<rect x="9" y="2.5" width="6" height="11" rx="2" fill="none" stroke="currentColor" stroke-width="1.5"/><path d="M6 11.5a6 6 0 0 0 12 0M12 17.5V21M8.5 21h7" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square"/>"#,
};

/// Camera.
pub const CAMERA: Icon = Icon {
    name: "openotch-haze-camera",
    view: 24.0,
    body: r#"<rect x="3" y="7" width="18" height="13" rx="2" fill="none" stroke="currentColor" stroke-width="1.5"/><path d="M8 7l1.5-3h5L16 7" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="miter"/><rect x="9" y="11.5" width="6" height="6" rx="3" fill="none" stroke="currentColor" stroke-width="1.5"/>"#,
};

/// Headphones.
pub const HEADPHONES: Icon = Icon {
    name: "openotch-haze-headphones",
    view: 24.0,
    body: r#"<path d="M4 14v-2a8 8 0 0 1 16 0v2" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square"/><rect x="3" y="13" width="4.5" height="7" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.5"/><rect x="16.5" y="13" width="4.5" height="7" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.5"/>"#,
};

/// Notifications.
pub const BELL: Icon = Icon {
    name: "openotch-haze-bell",
    view: 24.0,
    body: r#"<path d="M6.5 17v-6a5.5 5.5 0 0 1 11 0v6zM4.5 17h15M10.5 20h3" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square" stroke-linejoin="miter"/>"#,
};

/// Calculator.
pub const CALCULATOR: Icon = Icon {
    name: "openotch-haze-calculator",
    view: 24.0,
    body: r#"<rect x="5" y="3" width="14" height="18" rx="2" fill="none" stroke="currentColor" stroke-width="1.5"/><rect x="8" y="6" width="8" height="3" rx="1" fill="currentColor"/><rect x="8" y="12" width="2.5" height="2.5" fill="currentColor"/><rect x="13.5" y="12" width="2.5" height="2.5" fill="currentColor"/><rect x="8" y="16.5" width="2.5" height="2.5" fill="currentColor"/><rect x="13.5" y="16.5" width="2.5" height="2.5" fill="currentColor"/>"#,
};

/// Files.
pub const FILES: Icon = Icon {
    name: "openotch-haze-files",
    view: 24.0,
    body: r#"<path d="M7 3h7l4 4v11H7z" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="miter"/><path d="M4 7v14h10" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square"/>"#,
};

/// Calendar.
pub const CALENDAR: Icon = Icon {
    name: "openotch-haze-calendar",
    view: 24.0,
    body: r#"<rect x="3.5" y="5" width="17" height="15" rx="2" fill="none" stroke="currentColor" stroke-width="1.5"/><path d="M3.5 9.5h17M8 3v4M16 3v4" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square"/><rect x="7" y="12" width="3" height="3" fill="currentColor"/><rect x="13" y="12" width="4" height="3" fill="currentColor"/>"#,
};

/// Notification history (a bell with an unread mark).
pub const NOTIFICATIONS: Icon = Icon {
    name: "openotch-haze-notifications",
    view: 24.0,
    body: r#"<path d="M6.5 17v-6a5.5 5.5 0 0 1 11 0v6zM4.5 17h15M10.5 20h3" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square" stroke-linejoin="miter"/><rect x="17" y="3" width="4" height="4" rx="1" fill="currentColor"/>"#,
};
