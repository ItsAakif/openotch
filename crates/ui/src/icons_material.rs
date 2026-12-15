//! Material theme glyphs: alias layer over the shared Material Symbols set.
//!
//! The former kubai-icons outline paths and their MIT notice are gone. Every
//! glyph now comes from [`crate::icons_ms`] (Google Material Symbols Rounded,
//! `google/material-design-icons` commit `10ecc14790612ca8fd164e3f4ffe9c16fc50d5b7`,
//! Apache-2.0, plus AOSP `ic_hotspot`); see `app/THIRD_PARTY_NOTICES.md`.
//! Existing Material names stay exported with the same meaning, and the new
//! shared names (`WIFI_OFF`, `ETHERNET`, `HOTSPOT`, `BATTERY_ALERT`,
//! `BATTERY_UNKNOWN`, `BELL_FILLED`, `BELL_OFF`, `CLOCK`, `DOTS`...) are
//! re-exported too.

pub use crate::icons::WORDMARK;
pub use crate::icons_ms::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons_ms;

    #[test]
    fn every_material_export_aliases_the_shared_material_symbols_set() {
        for (here, shared) in [
            (TIMER, icons_ms::TIMER),
            (CLIPBOARD, icons_ms::CLIPBOARD),
            (MUSIC, icons_ms::MUSIC),
            (ACTIVITY, icons_ms::ACTIVITY),
            (SLIDERS, icons_ms::SLIDERS),
            (CALCULATOR, icons_ms::CALCULATOR),
            (WIFI, icons_ms::WIFI),
            (WIFI_FILLED, icons_ms::WIFI_FILLED),
            (BLUETOOTH, icons_ms::BLUETOOTH),
            (BLUETOOTH_FILLED, icons_ms::BLUETOOTH_FILLED),
            (MOON, icons_ms::MOON),
            (MOON_FILLED, icons_ms::MOON_FILLED),
            (FOCUS, icons_ms::FOCUS),
            (FOCUS_FILLED, icons_ms::FOCUS_FILLED),
            (VOLUME_UP, icons_ms::VOLUME_UP),
            (VOLUME_UP_FILLED, icons_ms::VOLUME_UP_FILLED),
            (VOLUME_DOWN, icons_ms::VOLUME_DOWN),
            (VOLUME_DOWN_FILLED, icons_ms::VOLUME_DOWN_FILLED),
            (MUTE, icons_ms::MUTE),
            (MUTE_FILLED, icons_ms::MUTE_FILLED),
            (SUN, icons_ms::SUN),
            (SUN_FILLED, icons_ms::SUN_FILLED),
            (BATTERY, icons_ms::BATTERY),
            (BATTERY_CHARGING, icons_ms::BATTERY_CHARGING),
            (TASK_VIEW, icons_ms::TASK_VIEW),
            (FOLDER, icons_ms::FOLDER),
            (GLOBE, icons_ms::GLOBE),
            (BELL, icons_ms::BELL),
            (PHONE, icons_ms::PHONE),
            (HEADPHONES, icons_ms::HEADPHONES),
            (GEAR, icons_ms::GEAR),
            (PLAY, icons_ms::PLAY),
            (PAUSE, icons_ms::PAUSE),
            (PREVIOUS, icons_ms::PREVIOUS),
            (NEXT, icons_ms::NEXT),
            (MORE, icons_ms::MORE),
            (WORDMARK, crate::icons::WORDMARK),
            (POWER, icons_ms::POWER),
            (LOCK, icons_ms::LOCK),
            (SLEEP, icons_ms::SLEEP),
            (RESTART, icons_ms::RESTART),
            (SHUTDOWN, icons_ms::SHUTDOWN),
            (CHEVRON_LEFT, icons_ms::CHEVRON_LEFT),
            (CHEVRON_RIGHT, icons_ms::CHEVRON_RIGHT),
            (USER, icons_ms::USER),
            (AIRPLANE, icons_ms::AIRPLANE),
            (CAST, icons_ms::CAST),
            (ACCESSIBILITY, icons_ms::ACCESSIBILITY),
            (FILE, icons_ms::FILE),
            (WIFI_OFF, icons_ms::WIFI_OFF),
            (ETHERNET, icons_ms::ETHERNET),
            (HOTSPOT, icons_ms::HOTSPOT),
            (BATTERY_ALERT, icons_ms::BATTERY_ALERT),
            (BATTERY_UNKNOWN, icons_ms::BATTERY_UNKNOWN),
            (BELL_FILLED, icons_ms::BELL_FILLED),
            (BELL_OFF, icons_ms::BELL_OFF),
            (CLOCK, icons_ms::CLOCK),
            (DOTS, icons_ms::DOTS),
            (GRID, icons_ms::GRID),
            (FILES, icons_ms::FILES),
            (NOTIFICATIONS, icons_ms::NOTIFICATIONS),
            (BRIGHTNESS, icons_ms::BRIGHTNESS),
            (CALENDAR, icons_ms::CALENDAR),
        ] {
            assert_eq!(here.name, shared.name);
            assert_eq!(here.view, shared.view);
            assert_eq!(here.body, shared.body);
        }
        assert_eq!(WORDMARK.name, "openotch-wordmark");
    }

    #[test]
    fn material_bodies_are_pure_current_color_paths() {
        for icon in [
            &WIFI,
            &WIFI_FILLED,
            &BLUETOOTH,
            &BLUETOOTH_FILLED,
            &GEAR,
            &MORE,
            &CLIPBOARD,
            &HOTSPOT,
            &WORDMARK,
        ] {
            assert!(
                icon.body.contains(r#"fill="currentColor""#),
                "{}",
                icon.name
            );
            assert!(!icon.body.contains("<script"), "{}", icon.name);
            assert!(!icon.body.contains("javascript"), "{}", icon.name);
        }
    }
}
