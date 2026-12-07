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
fn ios_rail_has_eleven_tabs_and_the_gear_and_fits_the_content_width() {
    let rt = render(NotchState {
        visibility: Visibility::Open,
        ..Default::default()
    });

    let keys = [
        "tab-media",
        "tab-timer",
        "tab-links",
        "tab-notifications",
        "tab-shelf",
        "tab-clipboard",
        "tab-calculator",
        "tab-controls",
        "tab-more",
        "tab-calls",
        "tab-headphones",
    ];
    let mut total = 0.0;
    for key in keys {
        let tab = element(&rt, key);
        assert_eq!(tab.role, "tab", "{key} must be a tab");
        assert!(tab.focusable, "{key} must take focus");
        assert!(
            (tab.rect[2] - tokens::IOS_TAB_BUTTON_WIDTH).abs() < 0.5
                && (tab.rect[3] - tokens::IOS_TAB_BUTTON_HEIGHT).abs() < 0.5,
            "{key} must be a 30 pt target, got {:?}",
            tab.rect
        );
        total += tab.rect[2];
    }
    assert!(rt.find("open-settings").is_some(), "the gear is present");

    let rail = rt
        .elements()
        .into_iter()
        .find(|element| element.role == "tablist")
        .expect("the rail lays out");
    let content_width = tokens::PANEL_WIDTH - 2.0 * tokens::PANEL_PADDING;
    assert!(
        (rail.rect[2] - content_width).abs() < 0.5,
        "rail width {} must span the {content_width} pt content width",
        rail.rect[2]
    );
    // Music is the first rail entry and Clock the second, so the iOS default
    // opens on Media while the clock keeps the second slot.
    let music = element(&rt, "tab-media");
    let clock = element(&rt, "tab-timer");
    assert!(
        music.rect[0] < clock.rect[0],
        "Music must sit before Clock, got Music {:?} Clock {:?}",
        music.rect,
        clock.rect
    );

    // Twelve 30 pt targets, twelve 6 pt gaps (ten between tabs and one either
    // side of the divider), plus the divider, need 433 of the 464 pt rail.
    let needed = 12.0 * tokens::IOS_TAB_BUTTON_WIDTH
        + 12.0 * tokens::IOS_TAB_GAP
        + tokens::RAIL_DIVIDER_WIDTH;
    assert!(
        needed <= content_width,
        "the iOS rail needs {needed} pt, more than {content_width}"
    );
    assert!((total - 11.0 * tokens::IOS_TAB_BUTTON_WIDTH).abs() < 0.5);

    // The divider follows the last tab at the rail gap, the gear follows the
    // divider at the same gap, and the flexible tail takes the rest.
    let last = element(&rt, "tab-headphones");
    let divider = element(&rt, "rail-divider");
    let gear = element(&rt, "open-settings");
    let divider_gap = divider.rect[0] - (last.rect[0] + last.rect[2]);
    assert!(
        (divider_gap - tokens::IOS_TAB_GAP).abs() < 0.5,
        "the divider sits {divider_gap} pt after the last tab, want {}",
        tokens::IOS_TAB_GAP
    );
    let gear_gap = gear.rect[0] - (divider.rect[0] + divider.rect[2]);
    assert!(
        (gear_gap - tokens::IOS_TAB_GAP).abs() < 0.5,
        "the gear sits {gear_gap} pt after the divider, want {}",
        tokens::IOS_TAB_GAP
    );
    assert!(
        (divider.rect[2] - tokens::RAIL_DIVIDER_WIDTH).abs() < 0.5,
        "the divider is {} pt wide, want {}",
        divider.rect[2],
        tokens::RAIL_DIVIDER_WIDTH
    );
    assert!(
        gear.rect[0] + gear.rect[2] < rail.rect[0] + rail.rect[2],
        "the gear is the last control before the tail"
    );

    // The row is centred on the rail and each tab glyph in it.
    let rail_center = rail.rect[1] + rail.rect[3] / 2.0;
    let tab_center = last.rect[1] + last.rect[3] / 2.0;
    let divider_center = divider.rect[1] + divider.rect[3] / 2.0;
    assert!(
        (tab_center - rail_center).abs() < 0.5,
        "tab centre {tab_center} must match rail centre {rail_center}"
    );
    assert!(
        (divider_center - rail_center).abs() < 0.5,
        "divider centre {divider_center} must match rail centre {rail_center}"
    );
}

#[test]
fn material_theme_keeps_the_seven_tab_rail() {
    let rt = render(NotchState {
        visibility: Visibility::Open,
        theme: Theme::Material,
        ..Default::default()
    });

    for key in [
        "tab-timer",
        "tab-clipboard",
        "tab-media",
        "tab-system",
        "tab-controls",
        "tab-calculator",
        "tab-more",
        "open-settings",
    ] {
        assert!(rt.find(key).is_some(), "the Material rail keeps {key}");
    }
    for key in [
        "tab-links",
        "tab-notifications",
        "tab-shelf",
        "tab-calls",
        "tab-headphones",
    ] {
        assert!(
            rt.find(key).is_none(),
            "the Material rail must not draw {key}"
        );
    }
    let tab = element(&rt, "tab-timer");
    assert!(
        (tab.rect[2] - tokens::MATERIAL_RAIL_WIDTH).abs() < 0.5
            && (tab.rect[3] - tokens::MATERIAL_RAIL_HEIGHT).abs() < 0.5,
        "the Material rail uses the 40 x 30 stadium target, got {:?}",
        tab.rect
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
fn ios_headphones_tab_still_renders_an_honest_placeholder() {
    let rt = render(NotchState {
        visibility: Visibility::Open,
        panel: PanelTab::Headphones,
        ..Default::default()
    });
    assert!(has_text(&rt, "Not built"));
    assert!(has_text(&rt, "Audio output port not built"));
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
            card.rect[1] + card.rect[3] <= add.rect[1] + 0.6,
            "card {index} must sit above the add tile, got {:?}",
            card.rect
        );
    }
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
                .is_some_and(|label| label.contains("LAN not built"))
        }),
        "the disabled handoff names the missing port"
    );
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
    assert!(has_text(&rt, "Camera port not built"));
    assert!(has_text(&rt, "Input port not built"));
}

#[test]
fn ios_notifications_tab_is_empty_and_the_clock_toggle_switches() {
    let rt = render(NotchState {
        visibility: Visibility::Open,
        panel: PanelTab::Notifications,
        ..Default::default()
    });
    assert!(has_text(&rt, "No notifications yet"));
    assert!(has_text(&rt, "Notification port not built"));
    assert!(rt.find("notifications-clock-toggle").is_some());

    let mut state = NotchState {
        visibility: Visibility::Open,
        panel: PanelTab::Notifications,
        ..Default::default()
    };
    state
        .notifications
        .push(crate::panel::notifications::NotificationEntry {
            title: String::from("Build finished"),
            detail: String::from("Openotch release"),
            age_minutes: 22,
            clock: String::from("14:32"),
        });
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
fn material_collapsed_bar_is_the_plain_clock() {
    let rt = render(NotchState {
        shape: crate::notch::Shape::Notch,
        visibility: Visibility::Collapsed,
        theme: Theme::Material,
        battery_percent: Some(100),
        battery_charging: Some(true),
        ..Default::default()
    });
    assert_eq!(
        element(&rt, "clock").text.as_deref(),
        Some("9:41"),
        "the Material bar keeps the plain clock"
    );
    assert!(
        rt.find("battery").is_none(),
        "the Material bar has no battery pill"
    );
}

#[test]
fn clipboard_image_rows_are_inset_and_clipped_inside_the_panel() {
    let cache = openotch_ui::art::ArtworkCache::detached();
    let thumb = cache.upload(32, 32, Arc::from(vec![0u8; 32 * 32 * 4]));
    let mut state = NotchState {
        shape: Shape::Notch,
        visibility: Visibility::Open,
        panel: PanelTab::Clipboard,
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
    let panel_left = panel.rect[0];
    let panel_bottom = panel.rect[1] + tokens::PANEL_HEIGHT;
    let tab = element(&rt, "clipboard-panel");
    assert!(tab.clips, "the clipboard tab clips its rows to the panel");

    let row_left = panel_left + tokens::PANEL_PADDING + tokens::LIST_ROW_INSET;
    let row_right =
        panel_left + tokens::PANEL_WIDTH - tokens::PANEL_PADDING - tokens::LIST_ROW_INSET;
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
            "row {index} must not be cut by the tab clip"
        );

        let thumb = element(&rt, &format!("clipboard-thumb-{index}"));
        assert!(thumb.clips, "thumbnail {index} clips itself to its radius");
        assert!(
            (thumb.radius - tokens::ICON_CHIP_RADIUS).abs() < 0.01,
            "thumbnail radius {} must match the chip radius",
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
