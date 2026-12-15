//! Nothing theme alias layer over the shared Material Symbols Rounded set.
//!
//! The theme keeps its ink and size tokens; glyphs come from the shared
//! Material Symbols Rounded catalogue in [`crate::icons_ms`] so all themes
//! share one family (see `app/THIRD_PARTY_NOTICES.md`). Every name this module
//! used to export stays available and aliases the shared const.

pub use crate::icons_ms::{
    ACTIVITY, BATTERY, BATTERY_ALERT, BATTERY_CHARGING, BELL, BELL_FILLED, BLUETOOTH, BRIGHTNESS,
    CALCULATOR, CALENDAR, CHEVRON_DOWN, CLIPBOARD, CLOCK, CPU, ETHERNET, FOLDER, GEAR, GLOBE,
    HEADPHONES, LOCK, MEMORY, MIC, MOON, MORE, MUSIC, MUTE, NEXT, PAUSE, PHONE, PIN, PLAY, PLUS,
    POWER, PREVIOUS, RESTART, SEARCH, SHUTDOWN, SLEEP, SLIDERS, TASK_VIEW, TIMER, USER,
    VOLUME_DOWN, VOLUME_UP, WIFI, WIFI_FILLED, WIFI_OFF,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons_ms;
    use rune::Icon;

    #[test]
    fn every_nothing_export_aliases_the_shared_catalogue() {
        let icons: [(&str, Icon, Icon); 47] = [
            ("ACTIVITY", ACTIVITY, icons_ms::ACTIVITY),
            ("BATTERY", BATTERY, icons_ms::BATTERY),
            ("BATTERY_ALERT", BATTERY_ALERT, icons_ms::BATTERY_ALERT),
            (
                "BATTERY_CHARGING",
                BATTERY_CHARGING,
                icons_ms::BATTERY_CHARGING,
            ),
            ("BELL", BELL, icons_ms::BELL),
            ("BELL_FILLED", BELL_FILLED, icons_ms::BELL_FILLED),
            ("BLUETOOTH", BLUETOOTH, icons_ms::BLUETOOTH),
            ("BRIGHTNESS", BRIGHTNESS, icons_ms::BRIGHTNESS),
            ("CALCULATOR", CALCULATOR, icons_ms::CALCULATOR),
            ("CALENDAR", CALENDAR, icons_ms::CALENDAR),
            ("CHEVRON_DOWN", CHEVRON_DOWN, icons_ms::CHEVRON_DOWN),
            ("CLIPBOARD", CLIPBOARD, icons_ms::CLIPBOARD),
            ("CLOCK", CLOCK, icons_ms::CLOCK),
            ("CPU", CPU, icons_ms::CPU),
            ("ETHERNET", ETHERNET, icons_ms::ETHERNET),
            ("FOLDER", FOLDER, icons_ms::FOLDER),
            ("GEAR", GEAR, icons_ms::GEAR),
            ("GLOBE", GLOBE, icons_ms::GLOBE),
            ("HEADPHONES", HEADPHONES, icons_ms::HEADPHONES),
            ("LOCK", LOCK, icons_ms::LOCK),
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
            ("POWER", POWER, icons_ms::POWER),
            ("PREVIOUS", PREVIOUS, icons_ms::PREVIOUS),
            ("RESTART", RESTART, icons_ms::RESTART),
            ("SEARCH", SEARCH, icons_ms::SEARCH),
            ("SHUTDOWN", SHUTDOWN, icons_ms::SHUTDOWN),
            ("SLEEP", SLEEP, icons_ms::SLEEP),
            ("SLIDERS", SLIDERS, icons_ms::SLIDERS),
            ("TASK_VIEW", TASK_VIEW, icons_ms::TASK_VIEW),
            ("TIMER", TIMER, icons_ms::TIMER),
            ("USER", USER, icons_ms::USER),
            ("VOLUME_DOWN", VOLUME_DOWN, icons_ms::VOLUME_DOWN),
            ("VOLUME_UP", VOLUME_UP, icons_ms::VOLUME_UP),
            ("WIFI", WIFI, icons_ms::WIFI),
            ("WIFI_FILLED", WIFI_FILLED, icons_ms::WIFI_FILLED),
            ("WIFI_OFF", WIFI_OFF, icons_ms::WIFI_OFF),
        ];
        for (label, icon, shared) in icons {
            assert_eq!(icon.name, shared.name, "{label} name");
            assert_eq!(icon.view, shared.view, "{label} view");
            assert_eq!(icon.body, shared.body, "{label} body");
        }
    }
}
