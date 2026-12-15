//! Shared Material Symbols Rounded icon catalogue (Apache-2.0).
//!
//! Sources: Google Material Symbols Rounded (`google/material-design-icons`,
//! commit `10ecc14790612ca8fd164e3f4ffe9c16fc50d5b7`), plus AOSP SystemUI
//! `ic_hotspot` (`aosp-mirror/platform_frameworks_base`, commit
//! `ad29e938d4976913a62f9c01713583e5b4c278b2`). Paths were extracted to
//! `Icon::svg` / `Icon` consts and painted with `currentColor`; see
//! `app/THIRD_PARTY_NOTICES.md` for attribution and modifications. Every glyph
//! uses the 960 grid (`viewBox="0 -960 960 960"`) except AOSP `HOTSPOT`,
//! which keeps its 24 grid.
//!
//! Module layout:
//! - [`system`]: connectivity, battery, sound, notifications, display modes and
//!   system actions.
//! - [`media`]: media transport, calls, files, links and communications.
//! - [`tabs_panels`]: drawer tabs, tools, system metrics and the pin.

pub mod media;
pub mod system;
pub mod tabs_panels;

pub use media::*;
pub use system::*;
pub use tabs_panels::*;

use rune::Icon;

/// Sleep (legacy name): alias of [`MOON`], Material `bedtime`.
pub const SLEEP: Icon = MOON;

/// Display brightness: alias of [`SUN`], Material `brightness_high`.
pub const BRIGHTNESS: Icon = SUN;

/// Shut down: alias of [`POWER`], Material `power_settings_new`; Material `power_off` is a plug and is deliberately unused.
pub const SHUTDOWN: Icon = POWER;

/// Files (legacy name): alias of [`FILE`], Material `description`.
pub const FILES: Icon = FILE;

/// Overflow dots (legacy iOS name): alias of [`MORE`], Material `more_horiz`.
pub const DOTS: Icon = MORE;

/// Task-view grid (legacy iOS name): alias of [`TASK_VIEW`], Material `grid_view`.
pub const GRID: Icon = TASK_VIEW;

/// Notifications (legacy name): alias of [`BELL`], Material `notifications`.
pub const NOTIFICATIONS: Icon = BELL;

/// Every canonical Material Symbols icon, for catalogue and alias tests.
#[cfg(test)]
pub(crate) const MS_ICONS: [&Icon; 64] = [
    &WIFI,
    &WIFI_FILLED,
    &WIFI_OFF,
    &ETHERNET,
    &BLUETOOTH,
    &BLUETOOTH_FILLED,
    &BATTERY,
    &BATTERY_CHARGING,
    &BATTERY_ALERT,
    &BATTERY_UNKNOWN,
    &VOLUME_UP,
    &VOLUME_UP_FILLED,
    &VOLUME_DOWN,
    &VOLUME_DOWN_FILLED,
    &MUTE,
    &MUTE_FILLED,
    &BELL,
    &BELL_FILLED,
    &BELL_OFF,
    &MOON,
    &MOON_FILLED,
    &SUN,
    &SUN_FILLED,
    &FOCUS,
    &FOCUS_FILLED,
    &AIRPLANE,
    &CAST,
    &ACCESSIBILITY,
    &LOCK,
    &RESTART,
    &POWER,
    &GEAR,
    &SEARCH,
    &USER,
    &CHEVRON_LEFT,
    &CHEVRON_RIGHT,
    &CHEVRON_DOWN,
    &MUSIC,
    &PLAY,
    &PAUSE,
    &PREVIOUS,
    &NEXT,
    &MIC,
    &HEADPHONES,
    &PHONE,
    &CAMERA,
    &SEND,
    &DOWNLOAD,
    &PLUS,
    &GLOBE,
    &FOLDER,
    &FILE,
    &CALENDAR,
    &CLOCK,
    &TIMER,
    &CLIPBOARD,
    &ACTIVITY,
    &SLIDERS,
    &CALCULATOR,
    &MORE,
    &PIN,
    &TASK_VIEW,
    &MEMORY,
    &CPU,
];

#[cfg(test)]
mod tests {
    use super::*;
    use rune::Icon;

    const ALIASES: [(&str, &Icon, &Icon); 7] = [
        ("SLEEP", &SLEEP, &MOON),
        ("BRIGHTNESS", &BRIGHTNESS, &SUN),
        ("SHUTDOWN", &SHUTDOWN, &POWER),
        ("FILES", &FILES, &FILE),
        ("DOTS", &DOTS, &MORE),
        ("GRID", &GRID, &TASK_VIEW),
        ("NOTIFICATIONS", &NOTIFICATIONS, &BELL),
    ];

    #[test]
    fn every_ms_icon_uses_the_960_grid_and_current_color() {
        for icon in MS_ICONS {
            assert_eq!(
                icon.view_box(),
                Some([0.0, -960.0, 960.0, 960.0]),
                "{} view box",
                icon.name
            );
            assert!(
                icon.name.starts_with("openotch-ms-"),
                "{} keeps the Material Symbols prefix",
                icon.name
            );
            assert!(
                icon.body.contains(r#"fill="currentColor""#),
                "{} must inherit the element colour",
                icon.name
            );
            assert_eq!(
                icon.body.matches("<path").count(),
                1,
                "{} holds one path element",
                icon.name
            );
            assert!(
                icon.body
                    .starts_with(r#"<svg viewBox="0 -960 960 960"><path "#),
                "{} is wrapped in the 960 viewBox",
                icon.name
            );
            assert!(
                icon.body.ends_with("/></svg>"),
                "{} closes the path and root svg",
                icon.name
            );
        }
    }

    #[test]
    fn hotspot_keeps_its_24_grid_aosp_body() {
        assert_eq!(HOTSPOT.view, 24.0);
        assert_eq!(HOTSPOT.view_box(), Some([0.0, 0.0, 24.0, 24.0]));
        assert_eq!(HOTSPOT.name, "openotch-aosp-ic_hotspot");
        assert!(
            HOTSPOT
                .body
                .starts_with(r#"<path fill="currentColor" d="M"#)
        );
        assert!(HOTSPOT.body.ends_with("/>"));
        assert_eq!(HOTSPOT.body.matches("<path").count(), 1);
    }

    #[test]
    fn icon_names_are_unique_and_bodies_are_pure_paths() {
        let all = MS_ICONS.iter().copied().chain(core::iter::once(&HOTSPOT));
        let mut names: Vec<&'static str> = Vec::new();
        for icon in all {
            assert!(
                !names.contains(&icon.name),
                "duplicate icon name {}",
                icon.name
            );
            names.push(icon.name);
            assert!(icon.name.starts_with("openotch-"), "{} prefix", icon.name);
            let body = icon.body.to_ascii_lowercase();
            for banned in [
                "<script",
                "<style",
                "<use",
                "<image",
                "href",
                "javascript",
                "<!--",
                "&",
            ] {
                assert!(!body.contains(banned), "{} contains {banned}", icon.name);
            }
        }
    }

    #[test]
    fn filled_wifi_and_bluetooth_differ_from_their_outline_symbols() {
        for (filled, outline, name) in [
            (&WIFI_FILLED, &WIFI, "openotch-ms-network_wifi"),
            (
                &BLUETOOTH_FILLED,
                &BLUETOOTH,
                "openotch-ms-bluetooth_connected",
            ),
        ] {
            assert_eq!(filled.name, name);
            assert_eq!(
                filled.view_box(),
                Some([0.0, -960.0, 960.0, 960.0]),
                "{} view box",
                filled.name
            );
            assert!(
                filled.body.contains(r#"fill="currentColor""#),
                "{} must inherit the element colour",
                filled.name
            );
            assert_ne!(
                filled.body, outline.body,
                "{} must render differently from {}",
                filled.name, outline.name
            );
        }
        assert_eq!(BELL_FILLED.name, "openotch-ms-notifications_active");
        assert_ne!(BELL_FILLED.body, BELL.body);
    }

    #[test]
    fn aliases_match_their_shared_icons() {
        for (label, alias, target) in ALIASES {
            assert_eq!(alias.name, target.name, "{label} name");
            assert_eq!(alias.view, target.view, "{label} view");
            assert_eq!(alias.body, target.body, "{label} body");
        }
    }
}
