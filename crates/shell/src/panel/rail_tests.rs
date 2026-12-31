//! Runtime checks for the Material and iOS rails, the Clock tab and the
//! collapsed iOS bar.

use crate::config::Theme;
use crate::notch::{NotchState, PanelTab, Shape, Visibility, view};
use openotch_ui::rune::{Env, Runtime};
use openotch_ui::tokens;
use std::sync::Arc;

fn render(state: NotchState) -> Runtime<NotchState> {
    let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
    let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
    rt.frame(0.0);
    rt
}

fn element(rt: &Runtime<NotchState>, key: &str) -> openotch_ui::rune::ElementInfo {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing {key}"))
}

fn has_text(rt: &Runtime<NotchState>, wanted: &str) -> bool {
    rt.elements()
        .iter()
        .any(|element| element.text.as_deref() == Some(wanted))
}

#[test]
fn every_theme_draws_the_same_ten_tab_slots() {
    let keys = [
        "tab-media",
        "tab-timer",
        "tab-links",
        "tab-notifications",
        "tab-shelf",
        "tab-calculator",
        "tab-controls",
        "tab-system",
        "tab-apps",
        "tab-calls",
    ];
    for theme in [Theme::Ios, Theme::Material, Theme::Haze, Theme::Nthing] {
        let rt = render(NotchState {
            visibility: Visibility::Open,
            theme,
            ..Default::default()
        });
        let mut previous = f32::NEG_INFINITY;
        for key in keys {
            let tab = element(&rt, key);
            assert_eq!(tab.role, "tab", "{theme:?} {key} must be a tab");
            assert!(tab.focusable, "{theme:?} {key} must take focus");
            assert!(
                tab.rect[0] > previous,
                "{theme:?} {key} must sit in the shared left-to-right order"
            );
            previous = tab.rect[0];
        }
        assert!(
            rt.find("open-settings").is_some(),
            "{theme:?} keeps the gear"
        );
        assert!(
            rt.find("tab-headphones").is_none(),
            "{theme:?} has no headphones tab"
        );
        assert!(
            rt.find("tab-more").is_none(),
            "{theme:?} has no More tab after its removal"
        );
        let divider = element(&rt, "rail-divider");
        let gear = element(&rt, "open-settings");
        let previous_right = keys
            .iter()
            .map(|key| {
                let rect = element(&rt, key).rect;
                rect[0] + rect[2]
            })
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            previous_right <= divider.rect[0] + 0.1,
            "{theme:?} tabs end at {previous_right}, before divider {}",
            divider.rect[0]
        );
        assert!(
            divider.rect[0] + divider.rect[2] <= gear.rect[0] + 0.1,
            "{theme:?} divider {:?} stays before gear {:?}",
            divider.rect,
            gear.rect
        );
        for pair in keys.windows(2) {
            let left = element(&rt, pair[0]).rect;
            let right = element(&rt, pair[1]).rect;
            assert!(
                left[0] + left[2] <= right[0] + 0.1,
                "{theme:?} {} {:?} must not overlap {} {:?}",
                pair[0],
                left,
                pair[1],
                right
            );
        }
        let rail = rt
            .elements()
            .into_iter()
            .find(|element| element.role == "tablist")
            .expect("the rail lays out");
        let padding = openotch_ui::theme::ThemeTokens::for_theme(theme).panel_padding;
        assert!(
            (rail.rect[2] - (tokens::PANEL_WIDTH - 2.0 * padding)).abs() < 0.5,
            "{theme:?} rail must span the content width, got {:?}",
            rail.rect
        );
    }
}

#[test]
fn ios_rail_keeps_the_measured_target_and_centres_the_group() {
    let rt = render(NotchState {
        visibility: Visibility::Open,
        ..Default::default()
    });
    let first = element(&rt, "tab-media");
    let last = element(&rt, "tab-calls");
    assert!(
        (first.rect[2] - tokens::IOS_TAB_BUTTON_WIDTH).abs() < 0.5
            && (first.rect[3] - tokens::IOS_TAB_BUTTON_HEIGHT).abs() < 0.5,
        "the iOS target stays 30 x 30, got {:?}",
        first.rect
    );
    let rail = rt
        .elements()
        .into_iter()
        .find(|element| element.role == "tablist")
        .expect("the rail lays out");
    let reserved = tokens::PANEL_PADDING
        + tokens::RAIL_DIVIDER_WIDTH
        + tokens::IOS_TAB_GAP
        + tokens::IOS_TAB_BUTTON_WIDTH;
    let free = rail.rect[2] - reserved;
    let left_gap = first.rect[0] - rail.rect[0];
    let right_gap = rail.rect[0] + free - (last.rect[0] + last.rect[2]);
    assert!(
        left_gap >= 0.0 && (left_gap - right_gap).abs() < 1.0,
        "the tab group is centred before the reserved gear: left {left_gap}, right {right_gap}"
    );
    let divider = element(&rt, "rail-divider");
    assert!(
        last.rect[0] + last.rect[2] <= divider.rect[0] + 0.1,
        "the last tab must not overlap the rail divider"
    );

    // The gear is right-aligned to the same gutter as the panel padding.
    let gear = element(&rt, "open-settings");
    let gear_inset = rail.rect[0] + rail.rect[2] - (gear.rect[0] + gear.rect[2]);
    assert!(
        (gear_inset - tokens::PANEL_PADDING).abs() < 0.5,
        "the gear inset {gear_inset} matches the {0} pt gutter",
        tokens::PANEL_PADDING
    );
    let divider = element(&rt, "rail-divider");
    assert!(
        divider.rect[0] < gear.rect[0],
        "the divider sits before the gear"
    );

    let rail_center = rail.rect[1] + rail.rect[3] / 2.0;
    let tab_center = first.rect[1] + first.rect[3] / 2.0;
    assert!((tab_center - rail_center).abs() < 0.5);
}

#[test]
fn material_haze_and_nothing_label_every_tab() {
    for theme in [Theme::Material, Theme::Haze, Theme::Nthing] {
        let rt = render(NotchState {
            visibility: Visibility::Open,
            theme,
            ..Default::default()
        });
        for (key, label) in [
            ("tab-media", "Music"),
            ("tab-timer", "Clock"),
            ("tab-links", "Links"),
            ("tab-notifications", "Alerts"),
            ("tab-shelf", "Shelf"),
            ("tab-calculator", "Calc"),
            ("tab-controls", "Sliders"),
            ("tab-system", "System"),
            ("tab-apps", "Apps"),
            ("tab-calls", "Calls"),
        ] {
            let tab = element(&rt, key);
            assert_eq!(
                tab.label.as_deref(),
                Some(match label {
                    "Alerts" => "Notifications",
                    "Calc" => "Calculator",
                    "Sliders" => "Controls",
                    _ => label,
                }),
                "{theme:?} {key} accessible name"
            );
            assert!(
                has_text(&rt, label),
                "{theme:?} {key} must draw the {label} label"
            );
        }
    }
}

#[test]
fn material_marks_the_active_tab_with_inverse_surface() {
    let rt = render(NotchState {
        visibility: Visibility::Open,
        theme: Theme::Material,
        panel: PanelTab::Controls,
        ..Default::default()
    });
    let active = element(&rt, "tab-controls");
    assert_eq!(
        active.fill,
        tokens::MATERIAL_INVERSE_SURFACE,
        "the Material rail selection is the measured inverse surface, not the accent"
    );
    assert_ne!(
        active.fill,
        rt.state.theme_tokens().accent,
        "the active tab must not become a filled accent pill"
    );
}

#[test]
fn haze_marks_the_active_tab_with_the_accent() {
    let rt = render(NotchState {
        visibility: Visibility::Open,
        theme: Theme::Haze,
        panel: PanelTab::Controls,
        accent: tokens::ACCENT_CYAN,
        ..Default::default()
    });
    let active = element(&rt, "tab-controls");
    let bright = rt.state.theme_tokens().accent;
    assert_eq!(
        active.fill, bright,
        "Haze keeps its bright accent rail selection"
    );
    assert_ne!(
        active.fill,
        tokens::PILL_BONE,
        "Haze must not fall back to bone"
    );
}

#[test]
fn ios_open_starts_on_music() {
    let rt = render(NotchState {
        visibility: Visibility::Open,
        ..Default::default()
    });
    assert_eq!(
        rt.state.panel,
        PanelTab::Media,
        "iOS opens on Music, not the second-slot Clock"
    );
    assert!(has_text(&rt, "Nothing playing"), "the Music pane mounts");
    assert!(
        rt.find("timer-value").is_none(),
        "the Clock pane is not the default"
    );
}

#[test]
fn ios_clock_tab_shows_time_date_and_the_timer_keys() {
    let rt = render(NotchState {
        visibility: Visibility::Open,
        panel: PanelTab::Timer,
        ..Default::default()
    });

    assert!(rt.find("clock-face").is_some(), "the clock face mounts");
    assert!(rt.find("clock-date").is_some(), "the date line mounts");
    assert_eq!(
        element(&rt, "clock-face").text.as_deref(),
        Some("9:41"),
        "the clock face shows the local time"
    );
    assert_eq!(
        element(&rt, "clock-date").text.as_deref(),
        Some("Sunday, December 6")
    );
    for key in ["timer-ring", "timer-value", "timer-toggle", "timer-reset"] {
        assert!(rt.find(key).is_some(), "the Clock tab keeps {key}");
    }
    assert_eq!(element(&rt, "timer-value").text.as_deref(), Some("25:00"));
    assert!(
        !has_text(&rt, "Not built"),
        "the Clock tab is a real tool, not a placeholder"
    );
}

#[test]
fn ios_links_tab_shows_the_add_tile_and_footer() {
    let rt = render(NotchState {
        visibility: Visibility::Open,
        panel: PanelTab::Links,
        ..Default::default()
    });
    assert!(rt.find("links-add").is_some(), "the add tile mounts");
    assert!(has_text(&rt, "Add a site"));
    assert!(has_text(
        &rt,
        "Add a site: any page, signed in, one click away."
    ));
    assert!(
        !has_text(&rt, "YouTube"),
        "the empty tab invents no saved pages"
    );

    let mut state = NotchState {
        visibility: Visibility::Open,
        panel: PanelTab::Links,
        ..Default::default()
    };
    for address in ["docs.rs", "github.com", "openotch.example"] {
        state.links.draft = openotch_ui::rune::TextEdit::new(address);
        assert!(state.links.submit());
    }
    let rt = render(state);
    assert_eq!(
        element(&rt, "link-title-0").text.as_deref(),
        Some("openotch.example")
    );
    assert_eq!(
        element(&rt, "link-url-0").text.as_deref(),
        Some("https://openotch.example")
    );

    let panel_bottom = element(&rt, "notch").rect[1] + tokens::PANEL_HEIGHT;
    let add = element(&rt, "links-add");
    assert!(
        add.rect[1] + add.rect[3]
            <= panel_bottom - tokens::PANEL_PADDING - tokens::FOOTER_HINT_HEIGHT,
        "the add tile stays above the footer, got {:?}",
        add.rect
    );
    for index in 0..3 {
        let card = element(&rt, &format!("link-card-{index}"));
        assert!(
            card.rect[1] >= add.rect[1] + add.rect[3] - 0.6,
            "card {index} must sit below the add tile, got {:?}",
            card.rect
        );
    }
    assert!(
        rt.find("links-panel-scroll-down").is_some(),
        "three saved links overflow the two visible rows and reveal the chevrons"
    );
}

#[test]
fn ios_links_add_tile_opens_the_inline_address_field() {
    let mut rt = render(NotchState {
        visibility: Visibility::Open,
        panel: PanelTab::Links,
        ..Default::default()
    });
    let (x, y) = rt.find("links-add").expect("add tile");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(rt.state.links.editing, "the press opens the inline field");
    assert!(rt.find("links-input").is_some(), "the address field mounts");
}

#[test]
fn ios_shelf_tab_shows_the_drop_zone_and_disabled_handoff() {
    let rt = render(NotchState {
        visibility: Visibility::Open,
        panel: PanelTab::Shelf,
        ..Default::default()
    });
    assert!(rt.find("shelf-drop").is_some(), "the drop zone mounts");
    assert!(has_text(&rt, "Drop files here"));
    assert!(has_text(&rt, "They wait here until you need them"));
    let send = element(&rt, "shelf-send");
    assert!(!send.focusable, "the LAN handoff takes no focus");
    assert!(has_text(&rt, "Send to phone"));
    assert!(
        rt.elements().iter().any(|element| {
            element
                .label
                .as_deref()
                .is_some_and(|label| label.contains("unavailable"))
        }),
        "the disabled handoff names the missing port"
    );
}

/// A system snapshot with a known battery level for the panel glyph tests.
fn battery_system(percent: u8, charging: bool) -> crate::system::SystemState {
    crate::system::SystemState {
        snapshot: openotch_platform::system::SystemSnapshot {
            cpu_percent: 12.0,
            memory_used_bytes: 4 * 1024 * 1024 * 1024,
            memory_total_bytes: 16 * 1024 * 1024 * 1024,
            battery_percent: Some(percent),
            charging: Some(charging),
        },
        ..Default::default()
    }
}

#[test]
fn panel_battery_glyphs_fill_from_the_system_snapshot_for_every_theme() {
    for theme in [Theme::Ios, Theme::Material, Theme::Haze, Theme::Nthing] {
        for panel in [PanelTab::Controls, PanelTab::System] {
            let mut full_width = 0.0;
            for percent in [100u8, 0, 31, 87] {
                let rt = render(NotchState {
                    visibility: Visibility::Open,
                    panel,
                    theme,
                    system: battery_system(percent, false),
                    ..Default::default()
                });
                let fill = rt
                    .elements()
                    .into_iter()
                    .find(|element| element.key.as_deref() == Some("battery-fill"));
                if percent == 0 {
                    assert!(
                        fill.is_none(),
                        "{theme:?} {panel:?} 0% draws an empty battery outline"
                    );
                } else {
                    let fill = fill.unwrap_or_else(|| {
                        panic!("{theme:?} {panel:?} {percent}% draws the battery fill")
                    });
                    if percent == 100 {
                        full_width = fill.rect[2];
                        assert!(full_width > 0.0, "{theme:?} {panel:?} full fill width");
                    } else {
                        let ratio = fill.rect[2] / full_width;
                        let want = f32::from(percent) / 100.0;
                        assert!(
                            (ratio - want).abs() < 0.01,
                            "{theme:?} {panel:?} {percent}% fill ratio {ratio} must be {want}"
                        );
                    }
                }
                assert!(
                    rt.elements()
                        .iter()
                        .all(|element| element.key.as_deref() != Some("battery-charging")),
                    "{theme:?} {panel:?} an idle battery draws no charging mark"
                );
            }

            let rt = render(NotchState {
                visibility: Visibility::Open,
                panel,
                theme,
                system: battery_system(80, true),
                ..Default::default()
            });
            assert!(
                rt.elements()
                    .iter()
                    .any(|element| element.key.as_deref() == Some("battery-charging")),
                "{theme:?} {panel:?} a charging battery draws the charging mark"
            );
        }
    }
}

/// Whether a native hit region matches an element rect (x, y, w, h).
fn hit_region_matches(rt: &Runtime<NotchState>, rect: [f32; 4]) -> bool {
    let want = [rect[0], rect[1], rect[0] + rect[2], rect[1] + rect[3]];
    rt.hit_regions().iter().any(|region| {
        region
            .iter()
            .zip(want.iter())
            .all(|(got, want)| (got - want).abs() < 1.0)
    })
}

#[test]
fn shelf_drop_hit_region_follows_the_files_section_across_themes() {
    for theme in [Theme::Ios, Theme::Material, Theme::Haze, Theme::Nthing] {
        let rt = render(NotchState {
            visibility: Visibility::Open,
            panel: PanelTab::Shelf,
            theme,
            ..Default::default()
        });
        let drop = element(&rt, "shelf-drop");
        let drop_rect = drop.rect;
        assert!(
            hit_region_matches(&rt, drop_rect),
            "{theme:?} empty shelf drop zone {drop_rect:?} must publish a native hit region: {:?}",
            rt.hit_regions()
        );
        assert!(
            drop.fill.a >= 1.0 / 255.0,
            "{theme:?} empty shelf drop zone alpha {} must be at least 1/255 so the layered window is hit-testable",
            drop.fill.a
        );

        let mut with_file = NotchState {
            visibility: Visibility::Open,
            panel: PanelTab::Shelf,
            theme,
            ..Default::default()
        };
        with_file.shelf_files = vec![std::path::PathBuf::from("notes.txt")];
        with_file.shelf_sizes = vec![5];
        let rt = render(with_file);
        let list = element(&rt, "shelf-drop-list");
        let list_rect = list.rect;
        assert!(
            hit_region_matches(&rt, list_rect),
            "{theme:?} shelf drop list {list_rect:?} must publish a native hit region: {:?}",
            rt.hit_regions()
        );
        assert!(
            list.fill.a >= 1.0 / 255.0,
            "{theme:?} shelf drop list alpha {} must be at least 1/255 so the layered window is hit-testable",
            list.fill.a
        );

        let mut clipboard = NotchState {
            visibility: Visibility::Open,
            panel: PanelTab::Shelf,
            theme,
            ..Default::default()
        };
        clipboard.shelf_section = crate::notch::ShelfSection::Clipboard;
        let rt = render(clipboard);
        assert!(
            rt.find("shelf-drop").is_none() && rt.find("shelf-drop-list").is_none(),
            "{theme:?} clipboard section mounts no shelf drop surface"
        );
        assert!(
            !hit_region_matches(&rt, list_rect),
            "{theme:?} clipboard section must release the shelf drop hit region"
        );
    }
}

#[test]
fn ios_calls_tab_shows_the_mic_orb_and_honest_checks() {
    let rt = render(NotchState {
        visibility: Visibility::Open,
        panel: PanelTab::Calls,
        ..Default::default()
    });
    assert!(has_text(&rt, "Ready for calls"));
    assert!(has_text(&rt, "Mic on"));
    assert!(has_text(&rt, "Click to mute"));
    let orb = element(&rt, "calls-mic");
    assert!(
        (orb.rect[2] - tokens::TIMER_RING_SIZE).abs() < 0.5
            && (orb.rect[3] - tokens::TIMER_RING_SIZE).abs() < 0.5,
        "the mic orb is the 88 pt reference size, got {:?}",
        orb.rect
    );
    assert!(rt.find("calls-test-output").is_some());
    assert!(rt.find("calls-test-input").is_some());
    assert!(has_text(&rt, "Check camera"));
    assert!(
        !has_text(&rt, "Camera port not built") && !has_text(&rt, "Input port not built"),
        "unavailable rows carry no explanatory copy"
    );
    assert!(
        rt.elements().iter().any(|element| {
            element
                .label
                .as_deref()
                .is_some_and(|label| label.contains("unavailable"))
        }),
        "the disabled controls keep an accessible name"
    );
}

#[test]
fn ios_notifications_tab_is_empty_and_the_clock_toggle_switches() {
    let rt = render(NotchState {
        visibility: Visibility::Open,
        panel: PanelTab::Notifications,
        ..Default::default()
    });
    assert!(has_text(&rt, "No notifications yet"));
    assert!(has_text(&rt, "New alerts appear here"));
    assert!(rt.find("notifications-clock-toggle").is_some());

    let mut state = NotchState {
        visibility: Visibility::Open,
        panel: PanelTab::Notifications,
        ..Default::default()
    };
    state
        .notifications
        .push(crate::panel::notifications::NotificationEntry::new(
            1,
            "Build",
            "Build finished",
            "Openotch release",
            22 * 60,
            String::from("14:32"),
        ));
    let rt = render(state.clone());
    assert_eq!(
        element(&rt, "notification-time-0").text.as_deref(),
        Some("22m")
    );
    state.notifications_clock_times = true;
    let rt = render(state);
    assert_eq!(
        element(&rt, "notification-time-0").text.as_deref(),
        Some("14:32")
    );
}

#[test]
fn the_bell_tab_shows_an_unread_count_and_caps_at_nine_plus() {
    let mut state = NotchState {
        visibility: Visibility::Open,
        panel: PanelTab::Notifications,
        ..Default::default()
    };
    state
        .notifications
        .push(crate::panel::notifications::NotificationEntry::new(
            1,
            "App",
            "One",
            "Body",
            60,
            String::from("14:32"),
        ));
    let rt = render(state.clone());
    assert_eq!(
        element(&rt, "tab-notifications-badge-count")
            .text
            .as_deref(),
        Some("1")
    );

    for id in 2..=12 {
        state
            .notifications
            .push(crate::panel::notifications::NotificationEntry::new(
                id,
                "App",
                "Many",
                "Body",
                60,
                String::from("14:32"),
            ));
    }
    let rt = render(state);
    assert_eq!(
        element(&rt, "tab-notifications-badge-count")
            .text
            .as_deref(),
        Some("9+"),
        "more than nine unread notifications show a capped badge"
    );
}

#[test]
fn ios_collapsed_bar_shows_the_ampm_clock_and_battery_pill() {
    let rt = render(NotchState {
        shape: crate::notch::Shape::Notch,
        visibility: Visibility::Collapsed,
        battery_percent: Some(100),
        battery_charging: Some(true),
        ..Default::default()
    });
    assert_eq!(
        element(&rt, "clock").text.as_deref(),
        Some("9:41 AM"),
        "the collapsed iOS clock has an AM/PM suffix"
    );
    assert_eq!(
        element(&rt, "battery").text.as_deref(),
        Some("100%"),
        "the battery pill shows the charge"
    );
    let battery_icon = element(&rt, "battery-icon");
    assert!(
        (battery_icon.rect[2] - tokens::IOS_BATTERY_GLYPH).abs() < 0.5
            && (battery_icon.rect[3] - tokens::IOS_BATTERY_GLYPH).abs() < 0.5,
        "the battery glyph is the larger {0} pt token, got {1:?}",
        tokens::IOS_BATTERY_GLYPH,
        battery_icon.rect
    );
    let clock = element(&rt, "clock");
    let clock_center = clock.rect[1] + clock.rect[3] / 2.0;
    let icon_center = battery_icon.rect[1] + battery_icon.rect[3] / 2.0;
    assert!(
        (clock_center - icon_center).abs() <= 1.0,
        "the battery glyph and clock sit on one line, clock centre {clock_center}, icon centre {icon_center}"
    );
    let clock_style = element(&rt, "clock")
        .text_style
        .expect("the iOS clock resolves its type");
    assert_eq!(clock_style.size, tokens::IOS_CLOCK_TEXT.size);
    assert_eq!(clock_style.weight, tokens::IOS_CLOCK_TEXT.weight);
    assert!(
        clock_style
            .family
            .as_deref()
            .unwrap_or_default()
            .contains("Mono"),
        "the iOS clock is mono so its digits never jitter"
    );
}

#[test]
fn ios_collapsed_bar_hides_the_pill_without_a_battery() {
    let rt = render(NotchState {
        shape: crate::notch::Shape::Notch,
        visibility: Visibility::Collapsed,
        ..Default::default()
    });
    assert!(rt.find("clock").is_some(), "the clock stays");
    assert!(rt.find("battery").is_none(), "no battery means no pill");
}

#[test]
fn material_haze_and_nothing_collapsed_bars_show_the_battery_and_charging() {
    for (theme, clock) in [
        (Theme::Material, "9:41"),
        (Theme::Haze, "9:41"),
        (Theme::Nthing, "9:41"),
    ] {
        let rt = render(NotchState {
            shape: Shape::Notch,
            visibility: Visibility::Collapsed,
            theme,
            battery_percent: Some(80),
            battery_charging: Some(true),
            ..Default::default()
        });
        assert_eq!(
            element(&rt, "clock").text.as_deref(),
            Some(clock),
            "{theme:?} keeps its clock"
        );
        assert_eq!(
            element(&rt, "battery").text.as_deref(),
            Some("80%"),
            "{theme:?} shows the battery percentage"
        );
        let battery_icon = element(&rt, "battery-icon");
        assert_eq!(
            battery_icon.text_style, None,
            "the battery glyph is an icon, not text"
        );
        assert!(
            (battery_icon.rect[2] - tokens::IOS_BATTERY_GLYPH).abs() < 0.5,
            "{theme:?} battery glyph uses the 18 pt collapsed size, got {:?}",
            battery_icon.rect
        );
    }
}

#[test]
fn material_haze_and_nothing_collapsed_bars_fall_back_to_the_clock_without_battery() {
    for theme in [Theme::Material, Theme::Haze, Theme::Nthing] {
        let rt = render(NotchState {
            shape: Shape::Notch,
            visibility: Visibility::Collapsed,
            theme,
            battery_percent: None,
            battery_charging: None,
            ..Default::default()
        });
        assert_eq!(
            element(&rt, "clock").text.as_deref(),
            Some("9:41"),
            "{theme:?} keeps the clock"
        );
        assert!(
            rt.find("battery-group").is_none() && rt.find("battery-icon").is_none(),
            "{theme:?} hides the battery group without a battery"
        );
    }
}

/// An empty state root is drawn straight on the panel sheet: no fill, no
/// border and no rounded card rectangle.
fn assert_borderless(rt: &Runtime<NotchState>, key: &str, label: &str) {
    let root = element(rt, key);
    assert_eq!(
        root.fill.a, 0.0,
        "{label}: the empty state root must not paint a card fill"
    );
    assert!(
        root.border_color.is_none(),
        "{label}: the empty state root must not draw a card or dashed border"
    );
    assert!(
        root.radius.abs() < 0.01,
        "{label}: the empty state root must not be a rounded rectangle"
    );
}

#[test]
fn empty_states_are_borderless_across_themes() {
    for theme in [Theme::Ios, Theme::Material] {
        for panel in [PanelTab::Media, PanelTab::Notifications] {
            let rt = render(NotchState {
                visibility: Visibility::Open,
                theme,
                panel,
                ..Default::default()
            });
            let label = format!("{theme:?} {panel:?}");
            assert_borderless(&rt, "panel-empty", &label);
            let badge = element(&rt, "empty-badge");
            assert!(
                (badge.radius - badge.rect[2] / 2.0).abs() < 0.01,
                "{label}: the glyph badge stays circular, got {:?}",
                badge.rect
            );
            assert!(
                (badge.rect[2] - tokens::EMPTY_PLATE_SIZE).abs() < 0.5,
                "{label}: the glyph badge stays small, got {:?}",
                badge.rect
            );
        }
    }
    for theme in [Theme::Ios, Theme::Material, Theme::Haze, Theme::Nthing] {
        let rt = render(NotchState {
            visibility: Visibility::Open,
            theme,
            panel: PanelTab::Apps,
            ..Default::default()
        });
        assert_borderless(&rt, "apps-empty", &format!("{theme:?} Apps"));
    }
    for theme in [Theme::Ios, Theme::Material] {
        let rt = render(NotchState {
            visibility: Visibility::Open,
            theme,
            panel: PanelTab::Shelf,
            shelf_section: crate::notch::ShelfSection::Clipboard,
            ..Default::default()
        });
        assert_borderless(&rt, "clipboard-empty", &format!("{theme:?} Clipboard"));
    }
    for panel in [PanelTab::Media, PanelTab::Notifications, PanelTab::Links] {
        let rt = render(NotchState {
            visibility: Visibility::Open,
            theme: Theme::Nthing,
            panel,
            ..Default::default()
        });
        let key = if panel == PanelTab::Links {
            "links-add"
        } else {
            "nothing-empty"
        };
        assert_borderless(&rt, key, &format!("Nothing {panel:?}"));
    }
    let mut state = NotchState {
        visibility: Visibility::Open,
        theme: Theme::Nthing,
        panel: PanelTab::Shelf,
        shelf_section: crate::notch::ShelfSection::Clipboard,
        ..Default::default()
    };
    let _ = state.clipboard.push_image(1, 1, Arc::from(vec![0u8; 4]));
    state.clipboard_filter = crate::clipboard::ClipboardFilter::Text;
    let rt = render(state);
    assert!(
        rt.find("nothing-clipboard-empty").is_some(),
        "the filtered Nothing clipboard shows its empty state"
    );
    assert_borderless(&rt, "nothing-clipboard-empty", "Nothing Clipboard filter");
}

#[test]
fn clipboard_image_rows_are_inset_and_clipped_inside_the_panel() {
    let cache = openotch_ui::art::ArtworkCache::detached();
    let thumb = cache.upload(32, 32, Arc::from(vec![0u8; 32 * 32 * 4]));
    let mut state = NotchState {
        shape: Shape::Notch,
        visibility: Visibility::Open,
        panel: PanelTab::Shelf,
        shelf_section: crate::notch::ShelfSection::Clipboard,
        art_cache: Some(cache),
        ..Default::default()
    };
    for index in 0..3u8 {
        let hash = state
            .clipboard
            .push_image(1920, 1080, Arc::from(vec![index + 1; 64]));
        state.clipboard.attach_thumb(hash, thumb.clone());
    }
    let rt = render(state);

    let panel = element(&rt, "notch");
    let panel_bottom = panel.rect[1] + tokens::PANEL_HEIGHT;
    let tab = element(&rt, "clipboard-panel");
    assert!(
        tab.clips,
        "the clipboard section clips its rows to the panel"
    );
    let up = element(&rt, "shelf-panel-scroll-up");
    assert!(
        tab.rect[0] + tab.rect[2] <= up.rect[0] + 0.1,
        "the three-row clipboard viewport stops before the reserved chevron column"
    );

    let row_left = tab.rect[0] + tokens::LIST_ROW_INSET;
    let row_right = tab.rect[0] + tab.rect[2] - tokens::LIST_ROW_INSET;
    for index in 0..3 {
        let row = element(&rt, &format!("clipboard-row-{index}"));
        assert!(
            (row.rect[0] - row_left).abs() < 0.6,
            "row {index} left {} must sit at the inset content edge {row_left}",
            row.rect[0]
        );
        assert!(
            (row.rect[0] + row.rect[2] - row_right).abs() < 0.6,
            "row {index} right {} must sit at the inset content edge {row_right}",
            row.rect[0] + row.rect[2]
        );
        if index == 0 {
            // The redesigned image clip card is taller than the old 32 pt row:
            // the newest card fits whole above the footer and the rest scroll
            // inside the clipped viewport.
            assert!(
                row.rect[1] + row.rect[3] <= panel_bottom + 0.6,
                "row {index} must stay above the panel bottom"
            );
            assert!(
                row.rect[1] + row.rect[3] <= tab.rect[1] + tab.rect[3] + 0.6,
                "row {index} must fit above the footer without clipping"
            );
            assert!(
                (row.visible[3] - row.rect[3]).abs() < 0.6,
                "row {index} must not be cut by the section clip"
            );
        }

        let thumb = element(&rt, &format!("clipboard-thumb-{index}"));
        assert!(thumb.clips, "thumbnail {index} clips itself to its radius");
        assert!(
            (thumb.radius - super::clipboard::CARD_THUMB_RADIUS).abs() < 0.01,
            "thumbnail radius {} must match the 12 pt card thumbnail radius",
            thumb.radius
        );
        assert!(thumb.rect[0] >= row.rect[0] && thumb.rect[1] >= row.rect[1]);
        assert!(
            thumb.rect[0] + thumb.rect[2] <= row.rect[0] + row.rect[2] + 0.1
                && thumb.rect[1] + thumb.rect[3] <= row.rect[1] + row.rect[3] + 0.1,
            "thumbnail {index} must stay inside its row"
        );
    }
}

#[test]
fn shelf_chevrons_reserve_a_gutter_so_controls_stay_visible_and_clickable() {
    // Clipboard: three rows reveal both chevrons, and Clear must sit fully to
    // the left of the reserved column while staying clickable.
    for theme in [Theme::Ios, Theme::Material] {
        let mut state = NotchState {
            visibility: Visibility::Open,
            panel: PanelTab::Shelf,
            shelf_section: crate::notch::ShelfSection::Clipboard,
            theme,
            ..Default::default()
        };
        for index in 0..3 {
            state.clipboard.push(format!("entry {index}"));
        }
        let mut rt = render(state);
        let clear = element(&rt, "clipboard-clear");
        let up = element(&rt, "shelf-panel-scroll-up");
        let down = element(&rt, "shelf-panel-scroll-down");
        assert!(
            clear.rect[0] + clear.rect[2] <= up.rect[0] + 0.1,
            "{theme:?} Clear right {} must clear the up chevron left {}",
            clear.rect[0] + clear.rect[2],
            up.rect[0]
        );
        assert!(
            clear.rect[0] + clear.rect[2] <= down.rect[0] + 0.1,
            "{theme:?} Clear stays in the column left of the chevrons"
        );
        let (x, y) = (
            clear.rect[0] + clear.rect[2] / 2.0,
            clear.rect[1] + clear.rect[3] / 2.0,
        );
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(
            rt.state.clipboard.is_empty(),
            "{theme:?} Clear stays clickable beside the chevrons"
        );
    }

    // Files: four rows reveal both chevrons; the Clear chip and the handoff
    // pill both stop before the reserved column.
    for theme in [Theme::Ios, Theme::Material] {
        let state = NotchState {
            visibility: Visibility::Open,
            panel: PanelTab::Shelf,
            theme,
            shelf_files: vec![
                std::path::PathBuf::from("Design brief.pdf"),
                std::path::PathBuf::from("Budget FY27.xlsx"),
                std::path::PathBuf::from("team-photo.png"),
                std::path::PathBuf::from("Release notes.md"),
            ],
            shelf_sizes: vec![2_411_724, 18_432, 3_145_728, 4_096],
            ..Default::default()
        };
        let rt = render(state);
        let clear = element(&rt, "shelf-clear");
        let send = element(&rt, "shelf-send");
        let up = element(&rt, "shelf-panel-scroll-up");
        let down = element(&rt, "shelf-panel-scroll-down");
        assert!(
            clear.rect[0] + clear.rect[2] <= send.rect[0] + 0.1,
            "{theme:?} the file Clear chip precedes the handoff pill"
        );
        assert!(
            send.rect[0] + send.rect[2] <= up.rect[0] + 0.1
                && send.rect[0] + send.rect[2] <= down.rect[0] + 0.1,
            "{theme:?} Send to phone right {} must clear the chevron column at {}",
            send.rect[0] + send.rect[2],
            up.rect[0]
        );
        let row = element(&rt, "shelf-file-0");
        let pin_right = row.rect[0] + row.rect[2];
        assert!(
            pin_right <= up.rect[0] + 0.1 && pin_right <= down.rect[0] + 0.1,
            "{theme:?} the file row stops before the chevron column"
        );
    }
}
