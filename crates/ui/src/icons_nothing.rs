//! Nothing theme alias layer over the shared Material Symbols Rounded set.
//!
//! The theme keeps its ink and size tokens; glyphs come from the shared
//! Material Symbols Rounded catalogue in [`crate::icons_ms`] so all themes
//! share one family (see `app/THIRD_PARTY_NOTICES.md`). Every name this module
//! used to export stays available and aliases the shared const.

pub use crate::icons_ms::{
    ACTIVITY, BATTERY, BATTERY_CHARGING, BELL, BLUETOOTH, BRIGHTNESS, CALCULATOR, CLIPBOARD, CPU,
    FOLDER, GEAR, GLOBE, HEADPHONES, MEMORY, MIC, MOON, MORE, MUSIC, MUTE, NEXT, PAUSE, PHONE, PIN,
    PLAY, PLUS, PREVIOUS, SEARCH, SLIDERS, TASK_VIEW, TIMER, VOLUME_DOWN, VOLUME_UP, WIFI,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons_ms;
    use rune::Icon;

    #[test]
    fn every_nothing_export_aliases_the_shared_catalogue() {
        let icons: [(&str, Icon, Icon); 33] = [
            ("ACTIVITY", ACTIVITY, icons_ms::ACTIVITY),
            ("BATTERY", BATTERY, icons_ms::BATTERY),
            (
                "BATTERY_CHARGING",
                BATTERY_CHARGING,
                icons_ms::BATTERY_CHARGING,
            ),
            ("BELL", BELL, icons_ms::BELL),
            ("BLUETOOTH", BLUETOOTH, icons_ms::BLUETOOTH),
            ("BRIGHTNESS", BRIGHTNESS, icons_ms::BRIGHTNESS),
            ("CALCULATOR", CALCULATOR, icons_ms::CALCULATOR),
            ("CLIPBOARD", CLIPBOARD, icons_ms::CLIPBOARD),
            ("CPU", CPU, icons_ms::CPU),
            ("FOLDER", FOLDER, icons_ms::FOLDER),
            ("GEAR", GEAR, icons_ms::GEAR),
            ("GLOBE", GLOBE, icons_ms::GLOBE),
            ("HEADPHONES", HEADPHONES, icons_ms::HEADPHONES),
            ("MEMORY", MEMORY, icons_ms::MEMORY),
            ("MIC", MIC, icons_ms::MIC),
            ("MOON", MOON, icons_ms::MOON),
            ("MORE", MORE, icons_ms::MORE),
            ("MUSIC", MUSIC, icons_ms::MUSIC),
            ("MUTE", MUTE, icons_ms::MUTE),
            ("NEXT", NEXT, icons_ms::NEXT),
            ("PAUSE", PAUSE, icons_ms::PAUSE),
            ("PHONE", PHONE, icons_ms::PHONE),
            ("PIN", PIN, icons_ms::PIN),
            ("PLAY", PLAY, icons_ms::PLAY),
            ("PLUS", PLUS, icons_ms::PLUS),
            ("PREVIOUS", PREVIOUS, icons_ms::PREVIOUS),
            ("SEARCH", SEARCH, icons_ms::SEARCH),
            ("SLIDERS", SLIDERS, icons_ms::SLIDERS),
            ("TASK_VIEW", TASK_VIEW, icons_ms::TASK_VIEW),
            ("TIMER", TIMER, icons_ms::TIMER),
            ("VOLUME_DOWN", VOLUME_DOWN, icons_ms::VOLUME_DOWN),
            ("VOLUME_UP", VOLUME_UP, icons_ms::VOLUME_UP),
            ("WIFI", WIFI, icons_ms::WIFI),
        ];
        for (label, icon, shared) in icons {
            assert_eq!(icon.name, shared.name, "{label} name");
            assert_eq!(icon.view, shared.view, "{label} view");
            assert_eq!(icon.body, shared.body, "{label} body");
        }
    }
}
