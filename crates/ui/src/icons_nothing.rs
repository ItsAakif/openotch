//! The Nothing glyph set: original monochrome line icons for the hairline skin.
//!
//! Every icon is a 24-unit square drawn in the element's `.color()` with a
//! 1.6-unit stroke, square caps and mitred joins, so it reads as a thin,
//! geometric mark rather than a rounded Material or iOS glyph. Several marks
//! add a filled dot to echo the Nothing dot-matrix language. None of these are
//! copied from a proprietary package.

use rune::Icon;

/// The timer and clock.
pub const TIMER: Icon = Icon {
    name: "openotch-nothing-timer",
    view: 24.0,
    body: r#"<circle cx="12" cy="13" r="8" fill="none" stroke="currentColor" stroke-width="1.6"/><path d="M12 9v4.5l3 1.8M9 2h6M12 2v3" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="square"/><circle cx="12" cy="13" r="1.2" fill="currentColor"/>"#,
};

/// Clipboard history.
pub const CLIPBOARD: Icon = Icon {
    name: "openotch-nothing-clipboard",
    view: 24.0,
    body: r#"<rect x="5" y="4" width="14" height="17" rx="3" fill="none" stroke="currentColor" stroke-width="1.6"/><path d="M9 4V2.5h6V4M8 10h8M8 14h8M8 18h5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="square"/>"#,
};

/// Now playing.
pub const MUSIC: Icon = Icon {
    name: "openotch-nothing-music",
    view: 24.0,
    body: r#"<path d="M9 18V6l10-2v12" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="square"/><circle cx="6.5" cy="18" r="2.5" fill="none" stroke="currentColor" stroke-width="1.6"/><circle cx="16.5" cy="16" r="2.5" fill="none" stroke="currentColor" stroke-width="1.6"/>"#,
};

/// System activity.
pub const ACTIVITY: Icon = Icon {
    name: "openotch-nothing-activity",
    view: 24.0,
    body: r#"<path d="M3 12h4l2.5-5.5 4 11 2.5-5.5h5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="square" stroke-linejoin="miter"/><circle cx="3" cy="12" r="1.2" fill="currentColor"/>"#,
};

/// Quick controls.
pub const SLIDERS: Icon = Icon {
    name: "openotch-nothing-sliders",
    view: 24.0,
    body: r#"<path d="M4 6.5h16M4 12h16M4 17.5h16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="square"/><rect x="7" y="4.5" width="4" height="4" rx="2" fill="currentColor"/><rect x="13" y="10" width="4" height="4" rx="2" fill="currentColor"/><rect x="6" y="15.5" width="4" height="4" rx="2" fill="currentColor"/>"#,
};

/// The More drawer.
pub const MORE: Icon = Icon {
    name: "openotch-nothing-more",
    view: 24.0,
    body: r#"<rect x="4" y="4" width="6.5" height="6.5" rx="2" fill="none" stroke="currentColor" stroke-width="1.6"/><rect x="13.5" y="4" width="6.5" height="6.5" rx="2" fill="none" stroke="currentColor" stroke-width="1.6"/><rect x="4" y="13.5" width="6.5" height="6.5" rx="2" fill="none" stroke="currentColor" stroke-width="1.6"/><rect x="13.5" y="13.5" width="6.5" height="6.5" rx="2" fill="none" stroke="currentColor" stroke-width="1.6"/><circle cx="16.75" cy="16.75" r="1.1" fill="currentColor"/>"#,
};

/// The calculator.
pub const CALCULATOR: Icon = Icon {
    name: "openotch-nothing-calculator",
    view: 24.0,
    body: r#"<rect x="5" y="3" width="14" height="18" rx="3" fill="none" stroke="currentColor" stroke-width="1.6"/><rect x="8" y="6" width="8" height="3" rx="1" fill="none" stroke="currentColor" stroke-width="1.4"/><circle cx="9" cy="13" r="1.1" fill="currentColor"/><circle cx="12" cy="13" r="1.1" fill="currentColor"/><circle cx="15" cy="13" r="1.1" fill="currentColor"/><circle cx="9" cy="17" r="1.1" fill="currentColor"/><circle cx="12" cy="17" r="1.1" fill="currentColor"/><circle cx="15" cy="17" r="1.1" fill="currentColor"/>"#,
};

/// Settings.
pub const GEAR: Icon = Icon {
    name: "openotch-nothing-gear",
    view: 24.0,
    body: r#"<path d="M9.6 3h4.8l.8 2.3 2.3 1.3 2.3-.6 2.4 4.2-1.7 1.7v2.6l1.7 1.7-2.4 4.2-2.3-.6-2.3 1.3-.8 2.3H9.6l-.8-2.3-2.3-1.3-2.3.6-2.4-4.2 1.7-1.7v-2.6L1.8 10.2l2.4-4.2 2.3.6 2.3-1.3z" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="miter"/><circle cx="12" cy="12" r="3" fill="none" stroke="currentColor" stroke-width="1.6"/>"#,
};

/// Play.
pub const PLAY: Icon = Icon {
    name: "openotch-nothing-play",
    view: 24.0,
    body: r#"<path d="M7 4.5l12 7.5-12 7.5z" fill="currentColor"/>"#,
};

/// Pause.
pub const PAUSE: Icon = Icon {
    name: "openotch-nothing-pause",
    view: 24.0,
    body: r#"<rect x="6" y="4.5" width="4" height="15" rx="1" fill="currentColor"/><rect x="14" y="4.5" width="4" height="15" rx="1" fill="currentColor"/>"#,
};

/// Previous track.
pub const PREVIOUS: Icon = Icon {
    name: "openotch-nothing-previous",
    view: 24.0,
    body: r#"<rect x="4" y="4.5" width="3" height="15" rx="1" fill="currentColor"/><path d="M20 4.5L8 12l12 7.5z" fill="currentColor"/>"#,
};

/// Next track.
pub const NEXT: Icon = Icon {
    name: "openotch-nothing-next",
    view: 24.0,
    body: r#"<rect x="17" y="4.5" width="3" height="15" rx="1" fill="currentColor"/><path d="M4 4.5L16 12 4 19.5z" fill="currentColor"/>"#,
};

/// Volume up.
pub const VOLUME_UP: Icon = Icon {
    name: "openotch-nothing-volume-up",
    view: 24.0,
    body: r#"<path d="M4 9h4l6-5v16l-6-5H4z" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="miter"/><path d="M17 9.5a4 4 0 0 1 0 5M19.5 7a7.5 7.5 0 0 1 0 10" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="square"/>"#,
};

/// Volume down.
pub const VOLUME_DOWN: Icon = Icon {
    name: "openotch-nothing-volume-down",
    view: 24.0,
    body: r#"<path d="M4 9h4l6-5v16l-6-5H4z" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="miter"/><path d="M17 9.5a4 4 0 0 1 0 5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="square"/>"#,
};

/// Mute.
pub const MUTE: Icon = Icon {
    name: "openotch-nothing-mute",
    view: 24.0,
    body: r#"<path d="M4 9h4l6-5v16l-6-5H4z" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="miter"/><path d="M16.5 9.5l5 5M21.5 9.5l-5 5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="square"/>"#,
};

/// Wi-Fi.
pub const WIFI: Icon = Icon {
    name: "openotch-nothing-wifi",
    view: 24.0,
    body: r#"<path d="M3.5 9.5a13 13 0 0 1 17 0M6.5 13a8.5 8.5 0 0 1 11 0M9.5 16.5a4 4 0 0 1 5 0" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="square"/><circle cx="12" cy="20" r="1.4" fill="currentColor"/>"#,
};

/// Bluetooth.
pub const BLUETOOTH: Icon = Icon {
    name: "openotch-nothing-bluetooth",
    view: 24.0,
    body: r#"<path d="M12 3v18l6-5-12-8 12-8-6-5z" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="square" stroke-linejoin="miter"/>"#,
};

/// Night light moon.
pub const MOON: Icon = Icon {
    name: "openotch-nothing-moon",
    view: 24.0,
    body: r#"<path d="M20 14.5A8.5 8.5 0 0 1 9.5 4 8.5 8.5 0 1 0 20 14.5z" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="miter"/><circle cx="16" cy="6" r="1.2" fill="currentColor"/>"#,
};

/// Brightness.
pub const BRIGHTNESS: Icon = Icon {
    name: "openotch-nothing-brightness",
    view: 24.0,
    body: r#"<circle cx="12" cy="12" r="4" fill="none" stroke="currentColor" stroke-width="1.6"/><path d="M12 2v3M12 19v3M2 12h3M19 12h3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M19.1 4.9L17 7M7 17l-2.1 2.1" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="square"/>"#,
};

/// Battery.
pub const BATTERY: Icon = Icon {
    name: "openotch-nothing-battery",
    view: 24.0,
    body: r#"<rect x="3" y="7" width="16" height="10" rx="3" fill="none" stroke="currentColor" stroke-width="1.6"/><path d="M21 10.5v3" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="square"/><rect x="6" y="10" width="7" height="4" rx="1" fill="currentColor"/>"#,
};

/// Battery charging.
pub const BATTERY_CHARGING: Icon = Icon {
    name: "openotch-nothing-battery-charging",
    view: 24.0,
    body: r#"<rect x="3" y="7" width="16" height="10" rx="3" fill="none" stroke="currentColor" stroke-width="1.6"/><path d="M21 10.5v3" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="square"/><path d="M12.6 8.5L9.6 12.2h2.3L10.6 15.5l3.6-4.1h-2.3z" fill="currentColor"/>"#,
};

/// Task View: two overlapping windows.
pub const TASK_VIEW: Icon = Icon {
    name: "openotch-nothing-task-view",
    view: 24.0,
    body: r#"<rect x="3.5" y="5" width="12" height="9.5" rx="2" fill="none" stroke="currentColor" stroke-width="1.6"/><path d="M8.5 18.5h10a2 2 0 0 0 2-2v-7" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="square"/>"#,
};

/// CPU.
pub const CPU: Icon = Icon {
    name: "openotch-nothing-cpu",
    view: 24.0,
    body: r#"<rect x="6" y="6" width="12" height="12" rx="2.5" fill="none" stroke="currentColor" stroke-width="1.6"/><rect x="9.5" y="9.5" width="5" height="5" rx="1" fill="none" stroke="currentColor" stroke-width="1.4"/><path d="M9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="square"/>"#,
};

/// Memory.
pub const MEMORY: Icon = Icon {
    name: "openotch-nothing-memory",
    view: 24.0,
    body: r#"<rect x="3" y="6" width="18" height="12" rx="3" fill="none" stroke="currentColor" stroke-width="1.6"/><path d="M7 10v4M11 10v4M15 10v4M19 10v4" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="square"/>"#,
};

/// Pin.
pub const PIN: Icon = Icon {
    name: "openotch-nothing-pin",
    view: 24.0,
    body: r#"<path d="M9 3h6l-1 6 3 2v3H7v-3l3-2z" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="miter"/><path d="M12 14v7" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="square"/>"#,
};

/// Search: a magnifier.
pub const SEARCH: Icon = Icon {
    name: "openotch-nothing-search",
    view: 24.0,
    body: r#"<circle cx="10.5" cy="10.5" r="6.5" fill="none" stroke="currentColor" stroke-width="1.6"/><path d="M15.2 15.2 21 21" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="square"/>"#,
};

/// Quick links globe.
pub const GLOBE: Icon = Icon {
    name: "openotch-nothing-globe",
    view: 24.0,
    body: r#"<circle cx="12" cy="12" r="9" fill="none" stroke="currentColor" stroke-width="1.6"/><path d="M3 12h18M12 3c2.5 2.6 3.8 5.6 3.8 9S14.5 18.4 12 21c-2.5-2.6-3.8-5.6-3.8-9S9.5 5.6 12 3z" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="square" stroke-linejoin="miter"/>"#,
};

/// Add.
pub const PLUS: Icon = Icon {
    name: "openotch-nothing-plus",
    view: 24.0,
    body: r#"<path d="M12 4v16M4 12h16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="square"/>"#,
};

/// Folder / shelf.
pub const FOLDER: Icon = Icon {
    name: "openotch-nothing-folder",
    view: 24.0,
    body: r#"<path d="M3 7h7l2 2h9v10H3z" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="miter"/><path d="M3 10h18" fill="none" stroke="currentColor" stroke-width="1.6"/>"#,
};

/// Phone.
pub const PHONE: Icon = Icon {
    name: "openotch-nothing-phone",
    view: 24.0,
    body: r#"<rect x="6.5" y="2.5" width="11" height="19" rx="3" fill="none" stroke="currentColor" stroke-width="1.6"/><path d="M10 18.5h4" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="square"/><circle cx="12" cy="5.5" r="0.9" fill="currentColor"/>"#,
};

/// Headphones.
pub const HEADPHONES: Icon = Icon {
    name: "openotch-nothing-headphones",
    view: 24.0,
    body: r#"<path d="M4 14v-2a8 8 0 0 1 16 0v2" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="square"/><rect x="3" y="13" width="4" height="7" rx="2" fill="none" stroke="currentColor" stroke-width="1.6"/><rect x="17" y="13" width="4" height="7" rx="2" fill="none" stroke="currentColor" stroke-width="1.6"/>"#,
};

/// Notification bell.
pub const BELL: Icon = Icon {
    name: "openotch-nothing-bell",
    view: 24.0,
    body: r#"<path d="M6 16v-5a6 6 0 0 1 12 0v5l2 2H4z" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="miter"/><path d="M10 21h4" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="square"/><circle cx="12" cy="4" r="1.1" fill="currentColor"/>"#,
};

/// Microphone.
pub const MIC: Icon = Icon {
    name: "openotch-nothing-mic",
    view: 24.0,
    body: r#"<rect x="9" y="3" width="6" height="11" rx="3" fill="none" stroke="currentColor" stroke-width="1.6"/><path d="M5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v3M9 21h6" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="square"/>"#,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_nothing_icon_is_monochrome_on_the_24_unit_grid() {
        for icon in [
            &TIMER,
            &CLIPBOARD,
            &MUSIC,
            &ACTIVITY,
            &SLIDERS,
            &MORE,
            &CALCULATOR,
            &GEAR,
            &PLAY,
            &PAUSE,
            &PREVIOUS,
            &NEXT,
            &VOLUME_UP,
            &VOLUME_DOWN,
            &MUTE,
            &WIFI,
            &BLUETOOTH,
            &MOON,
            &BRIGHTNESS,
            &BATTERY,
            &BATTERY_CHARGING,
            &TASK_VIEW,
            &CPU,
            &MEMORY,
            &PIN,
            &SEARCH,
            &GLOBE,
            &PLUS,
            &FOLDER,
            &PHONE,
            &HEADPHONES,
            &BELL,
            &MIC,
        ] {
            assert_eq!(icon.view, 24.0, "{} view box", icon.name);
            assert!(
                icon.name.starts_with("openotch-nothing-"),
                "{} name",
                icon.name
            );
            assert!(
                icon.body.contains("currentColor"),
                "{} paints with currentColor",
                icon.name
            );
        }
    }
}
