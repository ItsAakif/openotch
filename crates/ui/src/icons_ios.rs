//! The iOS-theme line icons for the quick settings and tab surfaces.
//!
//! Every icon is an original 24-unit SVG document drawn in the element's
//! `currentColor` with a 1.75-unit stroke, round caps and joins, and a nominal
//! 20 pt box, so it stays legible and inherits the surrounding text colour.
//! None of these are copied from a proprietary package.

use rune::Icon;

/// Now playing: an eighth note.
pub static MUSIC: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M10 18V6.5c3.5-1 6-2.2 7.5-4"/><circle cx="7.5" cy="18" r="2.5"/></svg>"#;

/// The web and search entry point.
pub static GLOBE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="8.5"/><ellipse cx="12" cy="12" rx="3.5" ry="8.5"/><path d="M3.8 9h16.4M3.8 15h16.4"/></svg>"#;

/// Notifications: a bell with a clapper.
pub static BELL: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M7 16.5v-5.5a5 5 0 0 1 10 0v5.5"/><path d="M5 16.5h14M12 6V3.5M10 3.5h4"/><path d="M9.8 19.5a2.2 2.2 0 0 0 4.4 0"/></svg>"#;

/// Files and the shelf.
pub static FOLDER: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 19V6.5a1.5 1.5 0 0 1 1.5-1.5h3.8l2.2 2.6h8.5a1.5 1.5 0 0 1 1.5 1.5V19a1.5 1.5 0 0 1-1.5 1.5H5A1.5 1.5 0 0 1 3.5 19z"/></svg>"#;

/// Clipboard history: a board with its clip and ruled lines.
pub static CLIPBOARD: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><rect x="5" y="5" width="14" height="16" rx="2.5"/><rect x="9" y="3.25" width="6" height="3.5" rx="1.5"/><path d="M8.5 11h7M8.5 14.5h7M8.5 18h4.5"/></svg>"#;

/// The app grid: four rounded squares.
pub static GRID: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><rect x="4" y="4" width="6.5" height="6.5" rx="1.5"/><rect x="13.5" y="4" width="6.5" height="6.5" rx="1.5"/><rect x="4" y="13.5" width="6.5" height="6.5" rx="1.5"/><rect x="13.5" y="13.5" width="6.5" height="6.5" rx="1.5"/></svg>"#;

/// Quick controls: three vertical faders.
pub static SLIDERS: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M6 4v16M12 4v16M18 4v16"/><rect x="3.5" y="7" width="5" height="3.5" rx="1.75"/><rect x="9.5" y="13.5" width="5" height="3.5" rx="1.75"/><rect x="15.5" y="9" width="5" height="3.5" rx="1.75"/></svg>"#;

/// The More drawer: a 3 x 3 grid of dots.
pub static DOTS: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><circle cx="6" cy="6" r="1.35" fill="currentColor" stroke="none"/><circle cx="12" cy="6" r="1.35" fill="currentColor" stroke="none"/><circle cx="18" cy="6" r="1.35" fill="currentColor" stroke="none"/><circle cx="6" cy="12" r="1.35" fill="currentColor" stroke="none"/><circle cx="12" cy="12" r="1.35" fill="currentColor" stroke="none"/><circle cx="18" cy="12" r="1.35" fill="currentColor" stroke="none"/><circle cx="6" cy="18" r="1.35" fill="currentColor" stroke="none"/><circle cx="12" cy="18" r="1.35" fill="currentColor" stroke="none"/><circle cx="18" cy="18" r="1.35" fill="currentColor" stroke="none"/></svg>"#;

/// The phone handset, used by Send to phone.
pub static PHONE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M4.5 6.2c0-1 .8-1.9 1.8-1.9 1.4 0 2.7.2 3.9.7.9.3 1.3 1.3 1 2.2l-.7 2a11.4 11.4 0 0 0 4.4 4.4l2-.7c.9-.3 1.9.1 2.2 1 .5 1.2.7 2.5.7 3.9 0 1-.8 1.9-1.8 1.9A16.3 16.3 0 0 1 4.5 6.2z"/></svg>"#;

/// Audio output: over-ear headphones.
pub static HEADPHONES: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M4.5 14v-2a7.5 7.5 0 0 1 15 0v2"/><rect x="3.5" y="13.5" width="4" height="6.5" rx="2"/><rect x="16.5" y="13.5" width="4" height="6.5" rx="2"/></svg>"#;

/// Settings: an eight-tooth cog with a centre hole.
pub static GEAR: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M18.4 12L19.9 15.3L16.5 16.5L15.3 19.9L12 18.4L8.7 19.9L7.5 16.5L4.1 15.3L5.6 12L4.1 8.7L7.5 7.5L8.7 4.1L12 5.6L15.3 4.1L16.5 7.5L19.9 8.7z"/><circle cx="12" cy="12" r="3"/></svg>"#;

/// The collapsed pill clock.
pub static CLOCK: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3.2 2"/></svg>"#;

/// Battery charge.
pub static BATTERY: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="5.5" width="18" height="13" rx="3.5"/><path d="M22 10v4"/><rect x="4.75" y="8.25" width="8.5" height="7.5" rx="1.5" fill="currentColor" stroke="none"/></svg>"#;

/// Battery charging: the same battery with one clean bolt inside.
pub static BATTERY_CHARGING: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="5.5" width="18" height="13" rx="3.5"/><path d="M22 10v4"/><path d="M13.6 7.2 9 12.7h3.2L10.4 17l4.9-5.9h-3.2z" fill="currentColor" stroke="none"/></svg>"#;

/// Wi-Fi signal: three arcs and a dot.
pub static WIFI: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M3.6 8.7a13 13 0 0 1 16.8 0M6.4 12.2a9 9 0 0 1 11.2 0M9.4 15.6a4.5 4.5 0 0 1 5.2 0"/><circle cx="12" cy="19" r="1.2" fill="currentColor" stroke="none"/></svg>"#;

/// Audio output with one wave.
pub static VOLUME_DOWN: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M4 9.5h3.5L13 5v14l-5.5-4.5H4z"/><path d="M16.5 10a4 4 0 0 1 0 4"/></svg>"#;

/// Audio output with two waves.
pub static VOLUME_UP: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M4 9.5h3.5L13 5v14l-5.5-4.5H4z"/><path d="M16.5 9.5a4.5 4.5 0 0 1 0 5M19 7a8 8 0 0 1 0 10"/></svg>"#;

/// Muted audio output.
pub static MUTE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M4 9.5h3.5L13 5v14l-5.5-4.5H4z"/><path d="M16.5 9.5l5 5M21.5 9.5l-5 5"/></svg>"#;

/// Task View: two overlapping windows.
pub static TASK_VIEW: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><rect x="3.5" y="5" width="12" height="9.5" rx="2"/><path d="M8.5 18.5h10a2 2 0 0 0 2-2v-7"/></svg>"#;

/// A thumbtack, used to pin one clipboard entry.
pub static PIN: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M8 4h8"/><path d="M9.5 4v4l-2 3h9l-2-3V4"/><path d="M12 11v9.5"/></svg>"#;

/// Add: a plus.
pub static PLUS: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M12 5v14M5 12h14"/></svg>"#;

/// Disclosure: a chevron pointing down.
pub static CHEVRON_DOWN: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M6 9.5l6 6 6-6"/></svg>"#;

/// Input: a microphone with its cradle.
pub static MIC: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="2.5" width="6" height="11" rx="3"/><path d="M6 11.5c0 3.3 2.7 6 6 6s6-2.7 6-6"/><path d="M12 17.5V21M9 21h6"/></svg>"#;

/// Camera capture.
pub static CAMERA: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="7" width="18" height="13" rx="3"/><path d="M8.5 7l1.4-2.5h4.2L15.5 7"/><circle cx="12" cy="13.5" r="3.5"/></svg>"#;

/// Download: an arrow into a tray.
pub static DOWNLOAD: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3.5v11M7.5 10l4.5 4.5 4.5-4.5"/><path d="M4 16.5v1a2.5 2.5 0 0 0 2.5 2.5h11a2.5 2.5 0 0 0 2.5-2.5v-1"/></svg>"#;

/// Send: a folded paper plane.
pub static SEND: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M21 3L3.5 10l6.5 4 4 6.5z"/><path d="M21 3l-11 11"/></svg>"#;

/// Wrap one iOS SVG document as a reusable icon value.
const fn icon(name: &'static str, body: &'static str) -> Icon {
    Icon::svg(name, body)
}

/// The iOS rail clock icon.
pub static CLOCK_ICON: Icon = icon("openotch-ios-clock", CLOCK);
/// The iOS rail now-playing icon.
pub static MUSIC_ICON: Icon = icon("openotch-ios-music", MUSIC);
/// The iOS rail web icon.
pub static GLOBE_ICON: Icon = icon("openotch-ios-globe", GLOBE);
/// The iOS rail notification icon.
pub static BELL_ICON: Icon = icon("openotch-ios-bell", BELL);
/// The iOS rail files icon.
pub static FOLDER_ICON: Icon = icon("openotch-ios-folder", FOLDER);
/// The iOS rail clipboard icon.
pub static CLIPBOARD_ICON: Icon = icon("openotch-ios-clipboard", CLIPBOARD);
/// The iOS rail calculator icon.
pub static GRID_ICON: Icon = icon("openotch-ios-grid", GRID);
/// The iOS rail quick-controls icon.
pub static SLIDERS_ICON: Icon = icon("openotch-ios-sliders", SLIDERS);
/// The iOS rail More icon.
pub static DOTS_ICON: Icon = icon("openotch-ios-dots", DOTS);
/// The iOS rail calls icon.
pub static PHONE_ICON: Icon = icon("openotch-ios-phone", PHONE);
/// The iOS rail headphones icon.
pub static HEADPHONES_ICON: Icon = icon("openotch-ios-headphones", HEADPHONES);
/// The iOS rail settings icon.
pub static GEAR_ICON: Icon = icon("openotch-ios-gear", GEAR);
/// The collapsed-bar battery icon.
pub static BATTERY_ICON: Icon = icon("openotch-ios-battery", BATTERY);
/// The collapsed-bar charging battery icon.
pub static BATTERY_CHARGING_ICON: Icon = icon("openotch-ios-battery-charging", BATTERY_CHARGING);
/// The bar tray Wi-Fi icon.
pub static WIFI_ICON: Icon = icon("openotch-ios-wifi", WIFI);
/// The bar tray lower-volume icon.
pub static VOLUME_DOWN_ICON: Icon = icon("openotch-ios-volume-down", VOLUME_DOWN);
/// The bar tray higher-volume icon.
pub static VOLUME_UP_ICON: Icon = icon("openotch-ios-volume-up", VOLUME_UP);
/// The bar tray muted-volume icon.
pub static MUTE_ICON: Icon = icon("openotch-ios-mute", MUTE);
/// The bar control Task View icon.
pub static TASK_VIEW_ICON: Icon = icon("openotch-ios-task-view", TASK_VIEW);
/// The Calls tab microphone icon.
pub static MIC_ICON: Icon = icon("openotch-ios-mic", MIC);
/// The Calls tab camera icon.
pub static CAMERA_ICON: Icon = icon("openotch-ios-camera", CAMERA);
/// The Quick links add icon.
pub static PLUS_ICON: Icon = icon("openotch-ios-plus", PLUS);
/// The Shelf drop icon.
pub static DOWNLOAD_ICON: Icon = icon("openotch-ios-download", DOWNLOAD);
/// The panel scroll affordance chevron; the up button rotates it 180 degrees.
pub static CHEVRON_DOWN_ICON: Icon = icon("openotch-ios-chevron-down", CHEVRON_DOWN);
/// The Start footer and power-menu power glyph.
pub static POWER_ICON: Icon = crate::icons::POWER;
/// The power-menu lock glyph.
pub static LOCK_ICON: Icon = crate::icons::LOCK;
/// The power-menu sleep glyph.
pub static SLEEP_ICON: Icon = crate::icons::SLEEP;
/// The power-menu restart glyph.
pub static RESTART_ICON: Icon = crate::icons::RESTART;
/// The power-menu shut-down glyph.
pub static SHUTDOWN_ICON: Icon = crate::icons::SHUTDOWN;
/// Navigation: a left-pointing chevron.
pub static CHEVRON_LEFT_ICON: Icon = crate::icons::CHEVRON_LEFT;
/// Navigation: a right-pointing chevron.
pub static CHEVRON_RIGHT_ICON: Icon = crate::icons::CHEVRON_RIGHT;
/// The account fallback glyph.
pub static USER_ICON: Icon = crate::icons::USER;
/// Airplane mode.
pub static AIRPLANE_ICON: Icon = crate::icons::AIRPLANE;
/// Cast.
pub static CAST_ICON: Icon = crate::icons::CAST;
/// Accessibility.
pub static ACCESSIBILITY_ICON: Icon = crate::icons::ACCESSIBILITY;
/// A recent file.
pub static FILE_ICON: Icon = crate::icons::FILE;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_a_current_color_svg() {
        let icons = [
            ("MUSIC", MUSIC),
            ("GLOBE", GLOBE),
            ("BELL", BELL),
            ("FOLDER", FOLDER),
            ("CLIPBOARD", CLIPBOARD),
            ("GRID", GRID),
            ("SLIDERS", SLIDERS),
            ("DOTS", DOTS),
            ("PHONE", PHONE),
            ("HEADPHONES", HEADPHONES),
            ("GEAR", GEAR),
            ("CLOCK", CLOCK),
            ("BATTERY", BATTERY),
            ("BATTERY_CHARGING", BATTERY_CHARGING),
            ("WIFI", WIFI),
            ("VOLUME_DOWN", VOLUME_DOWN),
            ("VOLUME_UP", VOLUME_UP),
            ("MUTE", MUTE),
            ("TASK_VIEW", TASK_VIEW),
            ("PIN", PIN),
            ("PLUS", PLUS),
            ("CHEVRON_DOWN", CHEVRON_DOWN),
            ("MIC", MIC),
            ("CAMERA", CAMERA),
            ("DOWNLOAD", DOWNLOAD),
            ("SEND", SEND),
        ];

        for (name, svg) in icons {
            assert!(
                svg.starts_with("<svg"),
                "{name} is not an inline SVG document"
            );
            assert!(
                svg.contains("currentColor"),
                "{name} does not paint with currentColor"
            );
            assert!(
                svg.contains(r#"viewBox="0 0 24 24""#),
                "{name} does not use the 24-unit grid"
            );
            assert!(
                svg.contains(r#"stroke-width="1.75""#),
                "{name} does not use the 1.75-unit stroke"
            );
        }
    }
}
