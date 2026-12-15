//! The shared monochrome icon catalogue used by the panel and settings entry point.
//!
//! Every glyph except the two original Openotch identity marks below is
//! re-exported from [`crate::icons_ms`], the Material Symbols Rounded set
//! (Google LLC, Apache-2.0; see `app/THIRD_PARTY_NOTICES.md`). The identity
//! marks stay original Openotch drawings: `WORDMARK` and `WINDOWS`.
//!
//! Bodies paint in the element's `.color()` through `currentColor`.

use rune::Icon;

pub use crate::icons_ms::*;

/// The Openotch notch wordmark used by the settings header tile.
///
/// Original Openotch drawing, not from the icon set.
pub const WORDMARK: Icon = Icon {
    name: "openotch-wordmark",
    view: 24.0,
    body: r#"<path d="M2 5h20a1 1 0 0 1 1 1v5a1 1 0 0 1-1 1h-4a6 6 0 0 0-12 0H2a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1z" fill="currentColor"/>"#,
};

/// The Windows logo: four tilted panes, used by the bar's Start affordance.
///
/// This is an original four-pane drawing, not a copied Windows asset.
pub const WINDOWS: Icon = Icon {
    name: "openotch-windows",
    view: 24.0,
    body: r#"<path d="M3 5.4 11 4.2v7.3H3zM13 4 21 2.8v8.7h-8zM3 12.5h8v7.3l-8-1.2zM13 12.5h8v8.7l-8-1.2z" fill="currentColor"/>"#,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons_ms;
    use rune::Icon;

    const ORIGINAL_WORDMARK_BODY: &str = r#"<path d="M2 5h20a1 1 0 0 1 1 1v5a1 1 0 0 1-1 1h-4a6 6 0 0 0-12 0H2a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1z" fill="currentColor"/>"#;
    const ORIGINAL_WINDOWS_BODY: &str = r#"<path d="M3 5.4 11 4.2v7.3H3zM13 4 21 2.8v8.7h-8zM3 12.5h8v7.3l-8-1.2zM13 12.5h8v8.7l-8-1.2z" fill="currentColor"/>"#;

    #[test]
    fn identity_marks_stay_original_openotch_drawings() {
        assert_eq!(WORDMARK.name, "openotch-wordmark");
        assert_eq!(WORDMARK.view, 24.0);
        assert_eq!(WORDMARK.body, ORIGINAL_WORDMARK_BODY);
        assert_eq!(WORDMARK.view_box(), Some([0.0, 0.0, 24.0, 24.0]));
        assert!(WORDMARK.body.contains(r#"fill="currentColor""#));
        assert_eq!(WINDOWS.name, "openotch-windows");
        assert_eq!(WINDOWS.view, 24.0);
        assert_eq!(WINDOWS.body, ORIGINAL_WINDOWS_BODY);
        assert_eq!(WINDOWS.view_box(), Some([0.0, 0.0, 24.0, 24.0]));
        assert!(WINDOWS.body.contains(r#"fill="currentColor""#));
    }

    #[test]
    fn every_canonical_icon_has_a_unique_openotch_name_and_pure_current_color_body() {
        let all: Vec<&Icon> = icons_ms::MS_ICONS
            .iter()
            .copied()
            .chain(core::iter::once(&icons_ms::HOTSPOT))
            .chain([&WORDMARK, &WINDOWS])
            .collect();
        let mut names: Vec<&'static str> = Vec::new();
        for icon in all {
            assert!(
                icon.name.starts_with("openotch-"),
                "{} keeps the Openotch prefix",
                icon.name
            );
            assert!(
                !names.contains(&icon.name),
                "duplicate icon name {}",
                icon.name
            );
            names.push(icon.name);
            assert!(
                icon.body.contains(r#"fill="currentColor""#),
                "{} must inherit the element colour",
                icon.name
            );
            let body = icon.body.to_ascii_lowercase();
            assert!(!body.contains("<script"), "{} contains a script", icon.name);
            assert!(
                !body.contains("javascript"),
                "{} contains javascript",
                icon.name
            );
        }
        assert_eq!(names.len(), 67);
    }

    #[test]
    fn shared_glyphs_are_re_exported_from_icons_ms() {
        for (here, shared) in [
            (SEARCH, icons_ms::SEARCH),
            (POWER, icons_ms::POWER),
            (LOCK, icons_ms::LOCK),
            (SLEEP, icons_ms::SLEEP),
            (RESTART, icons_ms::RESTART),
            (SHUTDOWN, icons_ms::SHUTDOWN),
            (CHEVRON_LEFT, icons_ms::CHEVRON_LEFT),
            (CHEVRON_RIGHT, icons_ms::CHEVRON_RIGHT),
            (CHEVRON_DOWN, icons_ms::CHEVRON_DOWN),
            (USER, icons_ms::USER),
            (AIRPLANE, icons_ms::AIRPLANE),
            (CAST, icons_ms::CAST),
            (ACCESSIBILITY, icons_ms::ACCESSIBILITY),
            (FILE, icons_ms::FILE),
            (FILES, icons_ms::FILES),
            (NOTIFICATIONS, icons_ms::NOTIFICATIONS),
            (GEAR, icons_ms::GEAR),
            (BRIGHTNESS, icons_ms::BRIGHTNESS),
            (CALENDAR, icons_ms::CALENDAR),
            (FOLDER, icons_ms::FOLDER),
            (GLOBE, icons_ms::GLOBE),
            (PHONE, icons_ms::PHONE),
            (HEADPHONES, icons_ms::HEADPHONES),
            (CAMERA, icons_ms::CAMERA),
            (TIMER, icons_ms::TIMER),
            (CLIPBOARD, icons_ms::CLIPBOARD),
            (MUSIC, icons_ms::MUSIC),
            (ACTIVITY, icons_ms::ACTIVITY),
            (SLIDERS, icons_ms::SLIDERS),
            (CALCULATOR, icons_ms::CALCULATOR),
            (MORE, icons_ms::MORE),
            (PIN, icons_ms::PIN),
            (BATTERY, icons_ms::BATTERY),
            (CPU, icons_ms::CPU),
            (MEMORY, icons_ms::MEMORY),
            (VOLUME_UP, icons_ms::VOLUME_UP),
            (VOLUME_DOWN, icons_ms::VOLUME_DOWN),
            (MUTE, icons_ms::MUTE),
            (PLAY, icons_ms::PLAY),
            (PAUSE, icons_ms::PAUSE),
            (PREVIOUS, icons_ms::PREVIOUS),
            (NEXT, icons_ms::NEXT),
            (WIFI, icons_ms::WIFI),
            (WIFI_FILLED, icons_ms::WIFI_FILLED),
            (WIFI_OFF, icons_ms::WIFI_OFF),
            (ETHERNET, icons_ms::ETHERNET),
            (HOTSPOT, icons_ms::HOTSPOT),
            (BLUETOOTH, icons_ms::BLUETOOTH),
            (BLUETOOTH_FILLED, icons_ms::BLUETOOTH_FILLED),
            (BATTERY_CHARGING, icons_ms::BATTERY_CHARGING),
            (BATTERY_ALERT, icons_ms::BATTERY_ALERT),
            (BATTERY_UNKNOWN, icons_ms::BATTERY_UNKNOWN),
            (BELL, icons_ms::BELL),
            (BELL_FILLED, icons_ms::BELL_FILLED),
            (BELL_OFF, icons_ms::BELL_OFF),
            (MOON, icons_ms::MOON),
            (MOON_FILLED, icons_ms::MOON_FILLED),
            (SUN, icons_ms::SUN),
            (SUN_FILLED, icons_ms::SUN_FILLED),
            (FOCUS, icons_ms::FOCUS),
            (FOCUS_FILLED, icons_ms::FOCUS_FILLED),
            (MUTE_FILLED, icons_ms::MUTE_FILLED),
            (VOLUME_UP_FILLED, icons_ms::VOLUME_UP_FILLED),
            (VOLUME_DOWN_FILLED, icons_ms::VOLUME_DOWN_FILLED),
            (CLOCK, icons_ms::CLOCK),
            (DOTS, icons_ms::DOTS),
            (GRID, icons_ms::GRID),
        ] {
            assert_eq!(here.name, shared.name);
            assert_eq!(here.view, shared.view);
            assert_eq!(here.body, shared.body);
        }
    }
}
