//! iOS alias layer over the shared Material Symbols Rounded icon set.
//!
//! The iOS theme keeps its ink and size tokens; its glyphs are the shared
//! icons in [`crate::icons_ms`]. The `&str` SVG statics and `*_ICON` statics
//! below keep every existing iOS caller compiling and point at the same shared
//! values (no second icon family; see `app/THIRD_PARTY_NOTICES.md`).

use rune::Icon;

use crate::icons_ms;

/// iOS SVG string alias of [`crate::icons_ms::MUSIC`].
pub static MUSIC: &str = icons_ms::MUSIC.body;

/// iOS SVG string alias of [`crate::icons_ms::GLOBE`].
pub static GLOBE: &str = icons_ms::GLOBE.body;

/// iOS SVG string alias of [`crate::icons_ms::BELL`].
pub static BELL: &str = icons_ms::BELL.body;

/// iOS SVG string alias of [`crate::icons_ms::FOLDER`].
pub static FOLDER: &str = icons_ms::FOLDER.body;

/// iOS SVG string alias of [`crate::icons_ms::CLIPBOARD`].
pub static CLIPBOARD: &str = icons_ms::CLIPBOARD.body;

/// iOS SVG string alias of [`crate::icons_ms::GRID`]. Legacy iOS name; closest shared glyph is `grid_view` (alias `GRID`).
pub static GRID: &str = icons_ms::GRID.body;

/// iOS SVG string alias of [`crate::icons_ms::SLIDERS`].
pub static SLIDERS: &str = icons_ms::SLIDERS.body;

/// iOS SVG string alias of [`crate::icons_ms::DOTS`]. Legacy 3x3 dots now map to `more_horiz` per spec 4.3.
pub static DOTS: &str = icons_ms::DOTS.body;

/// iOS SVG string alias of [`crate::icons_ms::PHONE`].
pub static PHONE: &str = icons_ms::PHONE.body;

/// iOS SVG string alias of [`crate::icons_ms::HEADPHONES`].
pub static HEADPHONES: &str = icons_ms::HEADPHONES.body;

/// iOS SVG string alias of [`crate::icons_ms::GEAR`].
pub static GEAR: &str = icons_ms::GEAR.body;

/// iOS SVG string alias of [`crate::icons_ms::CLOCK`]. Closest shared glyph is Material `schedule` (`CLOCK`).
pub static CLOCK: &str = icons_ms::CLOCK.body;

/// iOS SVG string alias of [`crate::icons_ms::BATTERY`].
pub static BATTERY: &str = icons_ms::BATTERY.body;

/// iOS SVG string alias of [`crate::icons_ms::BATTERY_CHARGING`].
pub static BATTERY_CHARGING: &str = icons_ms::BATTERY_CHARGING.body;

/// iOS SVG string alias of [`crate::icons_ms::WIFI`].
pub static WIFI: &str = icons_ms::WIFI.body;

/// iOS SVG string alias of [`crate::icons_ms::VOLUME_DOWN`].
pub static VOLUME_DOWN: &str = icons_ms::VOLUME_DOWN.body;

/// iOS SVG string alias of [`crate::icons_ms::VOLUME_UP`].
pub static VOLUME_UP: &str = icons_ms::VOLUME_UP.body;

/// iOS SVG string alias of [`crate::icons_ms::MUTE`]. Mute glyph is Material `volume_off`.
pub static MUTE: &str = icons_ms::MUTE.body;

/// iOS SVG string alias of [`crate::icons_ms::TASK_VIEW`]. Legacy overlapping windows now map to `grid_view` per spec 4.3.
pub static TASK_VIEW: &str = icons_ms::TASK_VIEW.body;

/// iOS SVG string alias of [`crate::icons_ms::PIN`].
pub static PIN: &str = icons_ms::PIN.body;

/// iOS SVG string alias of [`crate::icons_ms::PLUS`].
pub static PLUS: &str = icons_ms::PLUS.body;

/// iOS SVG string alias of [`crate::icons_ms::CHEVRON_DOWN`].
pub static CHEVRON_DOWN: &str = icons_ms::CHEVRON_DOWN.body;

/// iOS SVG string alias of [`crate::icons_ms::MIC`].
pub static MIC: &str = icons_ms::MIC.body;

/// iOS SVG string alias of [`crate::icons_ms::CAMERA`].
pub static CAMERA: &str = icons_ms::CAMERA.body;

/// iOS SVG string alias of [`crate::icons_ms::DOWNLOAD`].
pub static DOWNLOAD: &str = icons_ms::DOWNLOAD.body;

/// iOS SVG string alias of [`crate::icons_ms::SEND`].
pub static SEND: &str = icons_ms::SEND.body;

/// iOS glyph alias of [`crate::icons_ms::CLOCK`]. Closest shared glyph is Material `schedule` (`CLOCK`).
pub static CLOCK_ICON: Icon = icons_ms::CLOCK;

/// iOS glyph alias of [`crate::icons_ms::MUSIC`].
pub static MUSIC_ICON: Icon = icons_ms::MUSIC;

/// iOS glyph alias of [`crate::icons_ms::GLOBE`].
pub static GLOBE_ICON: Icon = icons_ms::GLOBE;

/// iOS glyph alias of [`crate::icons_ms::BELL`].
pub static BELL_ICON: Icon = icons_ms::BELL;

/// iOS glyph alias of [`crate::icons_ms::FOLDER`].
pub static FOLDER_ICON: Icon = icons_ms::FOLDER;

/// iOS glyph alias of [`crate::icons_ms::CLIPBOARD`].
pub static CLIPBOARD_ICON: Icon = icons_ms::CLIPBOARD;

/// iOS glyph alias of [`crate::icons_ms::GRID`]. Legacy iOS name; closest shared glyph is `grid_view` (alias `GRID`).
pub static GRID_ICON: Icon = icons_ms::GRID;

/// iOS glyph alias of [`crate::icons_ms::SLIDERS`].
pub static SLIDERS_ICON: Icon = icons_ms::SLIDERS;

/// iOS glyph alias of [`crate::icons_ms::DOTS`]. Legacy 3x3 dots now map to `more_horiz` per spec 4.3.
pub static DOTS_ICON: Icon = icons_ms::DOTS;

/// iOS glyph alias of [`crate::icons_ms::PHONE`].
pub static PHONE_ICON: Icon = icons_ms::PHONE;

/// iOS glyph alias of [`crate::icons_ms::HEADPHONES`].
pub static HEADPHONES_ICON: Icon = icons_ms::HEADPHONES;

/// iOS glyph alias of [`crate::icons_ms::GEAR`].
pub static GEAR_ICON: Icon = icons_ms::GEAR;

/// iOS glyph alias of [`crate::icons_ms::BATTERY`].
pub static BATTERY_ICON: Icon = icons_ms::BATTERY;

/// iOS glyph alias of [`crate::icons_ms::BATTERY_CHARGING`].
pub static BATTERY_CHARGING_ICON: Icon = icons_ms::BATTERY_CHARGING;

/// iOS glyph alias of [`crate::icons_ms::WIFI`].
pub static WIFI_ICON: Icon = icons_ms::WIFI;

/// iOS glyph alias of [`crate::icons_ms::VOLUME_DOWN`].
pub static VOLUME_DOWN_ICON: Icon = icons_ms::VOLUME_DOWN;

/// iOS glyph alias of [`crate::icons_ms::VOLUME_UP`].
pub static VOLUME_UP_ICON: Icon = icons_ms::VOLUME_UP;

/// iOS glyph alias of [`crate::icons_ms::MUTE`]. Mute glyph is Material `volume_off`.
pub static MUTE_ICON: Icon = icons_ms::MUTE;

/// iOS glyph alias of [`crate::icons_ms::TASK_VIEW`]. Legacy overlapping windows now map to `grid_view` per spec 4.3.
pub static TASK_VIEW_ICON: Icon = icons_ms::TASK_VIEW;

/// iOS glyph alias of [`crate::icons_ms::MIC`].
pub static MIC_ICON: Icon = icons_ms::MIC;

/// iOS glyph alias of [`crate::icons_ms::CAMERA`].
pub static CAMERA_ICON: Icon = icons_ms::CAMERA;

/// iOS glyph alias of [`crate::icons_ms::PLUS`].
pub static PLUS_ICON: Icon = icons_ms::PLUS;

/// iOS glyph alias of [`crate::icons_ms::DOWNLOAD`].
pub static DOWNLOAD_ICON: Icon = icons_ms::DOWNLOAD;

/// iOS glyph alias of [`crate::icons_ms::CHEVRON_DOWN`].
pub static CHEVRON_DOWN_ICON: Icon = icons_ms::CHEVRON_DOWN;

/// iOS glyph alias of [`crate::icons_ms::POWER`].
pub static POWER_ICON: Icon = icons_ms::POWER;

/// iOS glyph alias of [`crate::icons_ms::LOCK`].
pub static LOCK_ICON: Icon = icons_ms::LOCK;

/// iOS glyph alias of [`crate::icons_ms::SLEEP`].
pub static SLEEP_ICON: Icon = icons_ms::SLEEP;

/// iOS glyph alias of [`crate::icons_ms::RESTART`].
pub static RESTART_ICON: Icon = icons_ms::RESTART;

/// iOS glyph alias of [`crate::icons_ms::SHUTDOWN`].
pub static SHUTDOWN_ICON: Icon = icons_ms::SHUTDOWN;

/// iOS glyph alias of [`crate::icons_ms::CHEVRON_LEFT`].
pub static CHEVRON_LEFT_ICON: Icon = icons_ms::CHEVRON_LEFT;

/// iOS glyph alias of [`crate::icons_ms::CHEVRON_RIGHT`].
pub static CHEVRON_RIGHT_ICON: Icon = icons_ms::CHEVRON_RIGHT;

/// iOS glyph alias of [`crate::icons_ms::USER`].
pub static USER_ICON: Icon = icons_ms::USER;

/// iOS glyph alias of [`crate::icons_ms::AIRPLANE`].
pub static AIRPLANE_ICON: Icon = icons_ms::AIRPLANE;

/// iOS glyph alias of [`crate::icons_ms::CAST`].
pub static CAST_ICON: Icon = icons_ms::CAST;

/// iOS glyph alias of [`crate::icons_ms::ACCESSIBILITY`].
pub static ACCESSIBILITY_ICON: Icon = icons_ms::ACCESSIBILITY;

/// iOS glyph alias of [`crate::icons_ms::FILE`].
pub static FILE_ICON: Icon = icons_ms::FILE;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons_ms;

    #[test]
    fn every_svg_static_is_a_shared_body_on_the_960_grid() {
        let svgs: [(&str, &str, &str); 26] = [
            ("MUSIC", MUSIC, icons_ms::MUSIC.body),
            ("GLOBE", GLOBE, icons_ms::GLOBE.body),
            ("BELL", BELL, icons_ms::BELL.body),
            ("FOLDER", FOLDER, icons_ms::FOLDER.body),
            ("CLIPBOARD", CLIPBOARD, icons_ms::CLIPBOARD.body),
            ("GRID", GRID, icons_ms::GRID.body),
            ("SLIDERS", SLIDERS, icons_ms::SLIDERS.body),
            ("DOTS", DOTS, icons_ms::DOTS.body),
            ("PHONE", PHONE, icons_ms::PHONE.body),
            ("HEADPHONES", HEADPHONES, icons_ms::HEADPHONES.body),
            ("GEAR", GEAR, icons_ms::GEAR.body),
            ("CLOCK", CLOCK, icons_ms::CLOCK.body),
            ("BATTERY", BATTERY, icons_ms::BATTERY.body),
            (
                "BATTERY_CHARGING",
                BATTERY_CHARGING,
                icons_ms::BATTERY_CHARGING.body,
            ),
            ("WIFI", WIFI, icons_ms::WIFI.body),
            ("VOLUME_DOWN", VOLUME_DOWN, icons_ms::VOLUME_DOWN.body),
            ("VOLUME_UP", VOLUME_UP, icons_ms::VOLUME_UP.body),
            ("MUTE", MUTE, icons_ms::MUTE.body),
            ("TASK_VIEW", TASK_VIEW, icons_ms::TASK_VIEW.body),
            ("PIN", PIN, icons_ms::PIN.body),
            ("PLUS", PLUS, icons_ms::PLUS.body),
            ("CHEVRON_DOWN", CHEVRON_DOWN, icons_ms::CHEVRON_DOWN.body),
            ("MIC", MIC, icons_ms::MIC.body),
            ("CAMERA", CAMERA, icons_ms::CAMERA.body),
            ("DOWNLOAD", DOWNLOAD, icons_ms::DOWNLOAD.body),
            ("SEND", SEND, icons_ms::SEND.body),
        ];
        for (name, svg, shared) in svgs {
            assert_eq!(svg, shared, "{name} body");
            assert!(
                svg.starts_with(r#"<svg viewBox="0 -960 960 960">"#),
                "{name} root viewBox"
            );
            assert!(svg.contains(r#"fill="currentColor""#), "{name} paint");
            assert!(!svg.contains("<script"), "{name} script");
            assert!(!svg.contains("javascript"), "{name} javascript");
        }
    }

    #[test]
    fn every_icon_static_aliases_the_shared_catalogue() {
        let icons: [(&str, &Icon, &Icon); 36] = [
            ("CLOCK_ICON", &CLOCK_ICON, &icons_ms::CLOCK),
            ("MUSIC_ICON", &MUSIC_ICON, &icons_ms::MUSIC),
            ("GLOBE_ICON", &GLOBE_ICON, &icons_ms::GLOBE),
            ("BELL_ICON", &BELL_ICON, &icons_ms::BELL),
            ("FOLDER_ICON", &FOLDER_ICON, &icons_ms::FOLDER),
            ("CLIPBOARD_ICON", &CLIPBOARD_ICON, &icons_ms::CLIPBOARD),
            ("GRID_ICON", &GRID_ICON, &icons_ms::GRID),
            ("SLIDERS_ICON", &SLIDERS_ICON, &icons_ms::SLIDERS),
            ("DOTS_ICON", &DOTS_ICON, &icons_ms::DOTS),
            ("PHONE_ICON", &PHONE_ICON, &icons_ms::PHONE),
            ("HEADPHONES_ICON", &HEADPHONES_ICON, &icons_ms::HEADPHONES),
            ("GEAR_ICON", &GEAR_ICON, &icons_ms::GEAR),
            ("BATTERY_ICON", &BATTERY_ICON, &icons_ms::BATTERY),
            (
                "BATTERY_CHARGING_ICON",
                &BATTERY_CHARGING_ICON,
                &icons_ms::BATTERY_CHARGING,
            ),
            ("WIFI_ICON", &WIFI_ICON, &icons_ms::WIFI),
            (
                "VOLUME_DOWN_ICON",
                &VOLUME_DOWN_ICON,
                &icons_ms::VOLUME_DOWN,
            ),
            ("VOLUME_UP_ICON", &VOLUME_UP_ICON, &icons_ms::VOLUME_UP),
            ("MUTE_ICON", &MUTE_ICON, &icons_ms::MUTE),
            ("TASK_VIEW_ICON", &TASK_VIEW_ICON, &icons_ms::TASK_VIEW),
            ("MIC_ICON", &MIC_ICON, &icons_ms::MIC),
            ("CAMERA_ICON", &CAMERA_ICON, &icons_ms::CAMERA),
            ("PLUS_ICON", &PLUS_ICON, &icons_ms::PLUS),
            ("DOWNLOAD_ICON", &DOWNLOAD_ICON, &icons_ms::DOWNLOAD),
            (
                "CHEVRON_DOWN_ICON",
                &CHEVRON_DOWN_ICON,
                &icons_ms::CHEVRON_DOWN,
            ),
            ("POWER_ICON", &POWER_ICON, &icons_ms::POWER),
            ("LOCK_ICON", &LOCK_ICON, &icons_ms::LOCK),
            ("SLEEP_ICON", &SLEEP_ICON, &icons_ms::SLEEP),
            ("RESTART_ICON", &RESTART_ICON, &icons_ms::RESTART),
            ("SHUTDOWN_ICON", &SHUTDOWN_ICON, &icons_ms::SHUTDOWN),
            (
                "CHEVRON_LEFT_ICON",
                &CHEVRON_LEFT_ICON,
                &icons_ms::CHEVRON_LEFT,
            ),
            (
                "CHEVRON_RIGHT_ICON",
                &CHEVRON_RIGHT_ICON,
                &icons_ms::CHEVRON_RIGHT,
            ),
            ("USER_ICON", &USER_ICON, &icons_ms::USER),
            ("AIRPLANE_ICON", &AIRPLANE_ICON, &icons_ms::AIRPLANE),
            ("CAST_ICON", &CAST_ICON, &icons_ms::CAST),
            (
                "ACCESSIBILITY_ICON",
                &ACCESSIBILITY_ICON,
                &icons_ms::ACCESSIBILITY,
            ),
            ("FILE_ICON", &FILE_ICON, &icons_ms::FILE),
        ];
        for (name, icon, shared) in icons {
            assert_eq!(icon.name, shared.name, "{name} name");
            assert_eq!(icon.view, shared.view, "{name} view");
            assert_eq!(icon.body, shared.body, "{name} body");
        }
    }
}
