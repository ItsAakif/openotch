//! Shared Quick Settings Ethernet/battery status strip tests.
//!
//! Every theme paints the same token-driven strip from real snapshot values;
//! no scene or test hard-codes the Ethernet or battery copy.

use openotch_platform::network::NetworkSnapshot;
use openotch_ui::theme::{PanelTokens, Theme};
use openotch_ui::tokens;

use super::control_test_support::{
    element, has_text, islands, open_control, open_stacked, text_element, themed,
};
use super::panels::PanelRoom;

fn in_strip(
    rt: &openotch_ui::rune::Runtime<super::BarState>,
    element: &openotch_ui::rune::ElementInfo,
) -> bool {
    let strip = match rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("control-status-strip"))
    {
        Some(strip) => strip.rect,
        None => return false,
    };
    element.rect[0] >= strip[0] - 0.5
        && element.rect[0] + element.rect[2] <= strip[0] + strip[2] + 0.5
        && element.rect[1] >= strip[1] - 0.5
        && element.rect[1] + element.rect[3] <= strip[1] + strip[3] + 0.5
}

fn strip_text(
    rt: &openotch_ui::rune::Runtime<super::BarState>,
    text: &str,
) -> openotch_ui::rune::ElementInfo {
    rt.elements()
        .into_iter()
        .find(|element| element.text.as_deref() == Some(text) && in_strip(rt, element))
        .unwrap_or_else(|| panic!("missing status strip text {text:?}"))
}

fn strip_has_text(rt: &openotch_ui::rune::Runtime<super::BarState>, text: &str) -> bool {
    rt.elements()
        .into_iter()
        .any(|element| element.text.as_deref() == Some(text) && in_strip(rt, &element))
}

fn check_theme(theme: Theme, accent: openotch_ui::rune::Color, stacked: bool) {
    let mut state = themed(theme, accent);
    state
        .tray
        .apply_media(openotch_platform::media::MediaSnapshot::empty());
    let expected_bar = state.tokens().bar();
    let expected_panel = state.tokens().panel();
    let quick = expected_panel.quick;
    let rt = if stacked {
        open_stacked(state, PanelTokens::nothing())
    } else {
        open_control(state)
    };
    let strip = element(&rt, "control-status-strip");
    assert!(quick.status_strip, "{theme:?} paints the status strip");
    assert_eq!(
        strip.rect[3], quick.status_strip_h,
        "{theme:?} strip height"
    );
    let haze = theme == Theme::Haze;
    let expected_radius = if haze {
        openotch_ui::haze_tokens::ROW_RADIUS
    } else {
        quick.status_strip_radius
    };
    let expected_fill = if haze {
        openotch_ui::haze_tokens::GLASS_CARD
    } else {
        quick.status_strip_fill
    };
    assert_eq!(strip.radius, expected_radius, "{theme:?} strip radius");
    assert_eq!(strip.fill, expected_fill, "{theme:?} strip fill");
    assert_eq!(strip.role, "status");
    assert_eq!(
        strip.label.as_deref(),
        Some("Ethernet: Connected; Battery: 87% - Plugged in"),
        "{theme:?} accessible strip summary"
    );

    let ethernet = element(&rt, "control-status-ethernet");
    let battery = element(&rt, "control-status-battery");
    assert_eq!(ethernet.role, "group");
    assert_eq!(battery.role, "group");
    assert_eq!(ethernet.label.as_deref(), Some("Ethernet: Connected"));
    assert_eq!(battery.label.as_deref(), Some("Battery: 87% - Plugged in"));
    assert_eq!(
        ethernet.help.as_deref(),
        Some("Ethernet adapter: Ethernet"),
        "{theme:?} names the connected adapter"
    );
    assert!(
        ethernet.rect[0] + ethernet.rect[2] <= battery.rect[0] + 0.5,
        "{theme:?} readouts do not overlap: {ethernet:?} {battery:?}"
    );
    assert!(
        battery.rect[1] >= strip.rect[1] - 0.5
            && battery.rect[1] + battery.rect[3] <= strip.rect[1] + strip.rect[3] + 0.5,
        "{theme:?} readouts stay inside the strip"
    );
    let left = strip.rect[0] + quick.status_strip_padding;
    let right = strip.rect[0] + strip.rect[2] - quick.status_strip_padding;
    assert!(
        (ethernet.rect[0] - left).abs() <= 0.5,
        "{theme:?} leading padding"
    );
    if quick.combine_battery_gear {
        let gear = element(&rt, "control-gear");
        assert!(
            battery.rect[0] + battery.rect[2] <= gear.rect[0],
            "{theme:?} battery stays clear of the gear"
        );
        assert!((gear.rect[0] + gear.rect[2] - right).abs() <= 0.5);
    } else {
        assert!(
            (battery.rect[0] + battery.rect[2] - right).abs() <= 0.5,
            "{theme:?} trailing padding"
        );
    }

    let caption = text_element(&rt, "Ethernet");
    let caption_style = caption.text_style.expect("caption style");
    assert_eq!(
        (caption_style.size, caption_style.weight),
        (
            quick.status_strip_label_text.size,
            quick.status_strip_label_text.weight
        ),
        "{theme:?} caption type"
    );
    let expected_caption = if haze {
        openotch_ui::haze_tokens::TEXT_SECONDARY
    } else {
        expected_bar.text_secondary
    };
    assert_eq!(caption.text_color, Some(expected_caption));
    let value = strip_text(&rt, "Connected");
    assert!(
        !value.text_cut,
        "{theme:?} Ethernet value must show the full Connected copy"
    );
    let value_style = value.text_style.expect("value style");
    assert_eq!(
        (value_style.size, value_style.weight),
        (
            quick.status_strip_value_text.size,
            quick.status_strip_value_text.weight
        ),
        "{theme:?} value type"
    );
    let expected_value = if haze {
        openotch_ui::haze_tokens::TEXT_PRIMARY
    } else {
        expected_bar.text
    };
    assert_eq!(value.text_color, Some(expected_value));
    let battery_caption = text_element(&rt, "Battery")
        .text_style
        .expect("battery caption style");
    assert_eq!(
        (battery_caption.size, battery_caption.weight),
        (
            quick.status_strip_label_text.size,
            quick.status_strip_label_text.weight
        )
    );
    let battery_value_element = text_element(&rt, "87% - Plugged in");
    assert!(
        !battery_value_element.text_cut,
        "{theme:?} battery value must show the full Plugged in copy"
    );
    let battery_value = battery_value_element
        .text_style
        .expect("battery value style");
    assert_eq!(
        (battery_value.size, battery_value.weight),
        (
            quick.status_strip_value_text.size,
            quick.status_strip_value_text.weight
        )
    );
    assert!(has_text(&rt, "Ethernet"));
    assert!(has_text(&rt, "Battery"));

    if !stacked {
        let panel = element(&rt, "island-panel-control").rect;
        let wifi = element(&rt, "control-wifi").rect;
        let content_width = expected_panel.content_width(panel[2]);
        let content_right = strip.rect[0] + content_width;
        assert!(
            (strip.rect[0] - wifi[0]).abs() <= 0.5,
            "{theme:?} strip left: strip {:?} wifi {wifi:?}",
            strip.rect
        );
        assert!(
            (strip.rect[0] + strip.rect[2] - content_right).abs() <= 0.5,
            "{theme:?} strip {:?} spans the {content_width} pt panel content width",
            strip.rect
        );
        if quick.combine_battery_gear {
            assert!(
                element(&rt, "control-body").scroll_axes[1],
                "{theme:?} root content below the 2x3 grid scrolls"
            );
        } else {
            assert!(
                strip.rect[1] >= panel[1] && strip.rect[1] + strip.rect[3] <= panel[1] + panel[3],
                "{theme:?} strip stays inside the panel"
            );
        }
    }
}

#[test]
fn every_theme_draws_the_live_status_strip_from_the_snapshot() {
    check_theme(Theme::Ios, tokens::ACCENT_CYAN, false);
    check_theme(Theme::Haze, tokens::HAZE_ACCENT, false);
    check_theme(Theme::Nthing, tokens::NOTHING_ACCENT, true);
}

#[test]
fn ethernet_copies_cover_connected_not_connected_and_unavailable() {
    let ios = PanelTokens::ios();

    let mut state = islands();
    state.tray.network = NetworkSnapshot::connected("Ethernet 2");
    let rt = open_control(state);
    assert!(strip_has_text(&rt, "Connected"));
    assert_eq!(
        element(&rt, "control-status-ethernet").help.as_deref(),
        Some("Ethernet adapter: Ethernet 2")
    );

    let mut state = islands();
    state.tray.network = NetworkSnapshot::not_connected();
    let rt = open_control(state);
    assert_eq!(
        element(&rt, "control-status-strip").label.as_deref(),
        Some("Ethernet: Not connected; Battery: 87% - Plugged in")
    );
    assert!(has_text(&rt, "Not connected"));
    assert!(!strip_has_text(&rt, "Connected"));
    assert_eq!(
        text_element(&rt, "Not connected").text_color,
        Some(tokens::TEXT_PRIMARY)
    );

    let mut material = themed(Theme::Material, tokens::ACCENT_CYAN);
    material.tray.network = NetworkSnapshot::not_connected();
    material.tray.system.snapshot.battery_percent = None;
    material.tray.system.snapshot.charging = Some(false);
    let rt = open_control(material);
    assert!(
        rt.find("control-status-strip").is_none(),
        "the compact card has no Ethernet strip"
    );
    let no_battery = element(&rt, "control-status-battery");
    assert_eq!(no_battery.label.as_deref(), Some("Battery: No battery"));
    let no_battery_text = rt
        .elements()
        .into_iter()
        .find(|element| element.text.as_deref() == Some("No battery"))
        .expect("the footer battery text mounts");
    assert!(
        !no_battery_text.text_cut,
        "Material shows the full No battery copy"
    );

    let mut state = islands();
    state.tray.network = NetworkSnapshot::unavailable_reason("Access denied by Windows");
    let rt = open_control(state);
    assert!(has_text(&rt, "Access denied by Windows"));
    assert!(
        !has_text(&rt, "Not connected"),
        "unavailable never reads Not connected"
    );
    assert_eq!(
        text_element(&rt, "Access denied by Windows").text_color,
        Some(ios.quick.status_strip_unavailable_ink)
    );

    let mut state = islands();
    state.tray.network = NetworkSnapshot::empty();
    let rt = open_control(state);
    assert!(has_text(&rt, "Unavailable"));
    assert!(!has_text(&rt, "Not connected"));
}

#[test]
fn battery_copies_cover_plugged_percent_no_battery_and_unavailable() {
    let ios = PanelTokens::ios();

    let mut state = islands();
    state.tray.system.snapshot.battery_percent = Some(100);
    state.tray.system.snapshot.charging = Some(true);
    let rt = open_control(state);
    assert!(has_text(&rt, "100% - Plugged in"));

    let mut state = islands();
    state.tray.system.snapshot.battery_percent = Some(31);
    state.tray.system.snapshot.charging = Some(false);
    let rt = open_control(state);
    assert!(has_text(&rt, "31%"));
    assert!(!has_text(&rt, "31% - Plugged in"));

    let mut state = islands();
    state.tray.system.snapshot.battery_percent = None;
    state.tray.system.snapshot.charging = Some(false);
    let rt = open_control(state);
    assert!(has_text(&rt, "No battery"));
    assert_eq!(
        element(&rt, "control-status-strip").label.as_deref(),
        Some("Ethernet: Connected; Battery: No battery")
    );

    let mut state = islands();
    state.tray.system.snapshot.battery_percent = None;
    state.tray.system.snapshot.charging = None;
    let rt = open_control(state);
    assert!(has_text(&rt, "Battery unavailable"));
    assert!(!has_text(&rt, "No battery"));
    assert_eq!(
        text_element(&rt, "Battery unavailable").text_color,
        Some(ios.quick.status_strip_unavailable_ink)
    );

    let mut state = islands();
    state.tray.system.snapshot.battery_percent = None;
    state.tray.system.snapshot.charging = Some(true);
    let rt = open_control(state);
    assert!(has_text(&rt, "Plugged in"));
    assert_eq!(
        text_element(&rt, "Plugged in").text_color,
        Some(tokens::TEXT_PRIMARY)
    );
}

#[test]
fn status_strip_visibility_and_height_follow_the_tokens() {
    let room = PanelRoom {
        width: tokens::BAR_PANEL_CONTROL_WIDTH,
        height: 1000.0,
    };
    let state = super::BarState::default();
    let mut panel = PanelTokens::ios();
    let shown = super::control_centre::panel_height(&state, &panel, room);
    let strip_contribution = panel.quick.status_strip_h + panel.quick.row_gap;
    panel.quick.status_strip = false;
    let hidden = super::control_centre::panel_height(&state, &panel, room);
    assert_eq!(hidden, shown - strip_contribution);
    let rt = open_stacked(islands(), panel);
    assert!(rt.find("control-status-strip").is_none());
    assert!(rt.find("control-status-ethernet").is_none());

    let mut panel = PanelTokens::ios();
    panel.quick.status_strip_h = 0.0;
    assert_eq!(
        super::control_centre::panel_height(&state, &panel, room),
        hidden,
        "zero height hides the strip like the visibility flag"
    );
    let rt = open_stacked(islands(), panel);
    assert!(rt.find("control-status-strip").is_none());
}

#[test]
fn control_status_battery_glyph_fills_by_percent_and_marks_charging() {
    use openotch_ui::rune::{ElementInfo, Runtime};

    fn inside(elements: &[ElementInfo], root: usize, mut index: usize) -> bool {
        for _ in 0..elements.len() {
            if index == root {
                return true;
            }
            match elements[index].parent {
                Some(parent) if parent != index && parent < elements.len() => index = parent,
                _ => return false,
            }
        }
        false
    }

    fn part(rt: &Runtime<super::BarState>, key: &str) -> Option<ElementInfo> {
        let elements = rt.elements();
        let root = elements
            .iter()
            .position(|element| element.key.as_deref() == Some("control-status-battery"))
            .expect("battery readout");
        elements
            .iter()
            .enumerate()
            .find(|(index, element)| {
                element.key.as_deref() == Some(key) && inside(&elements, root, *index)
            })
            .map(|(_, element)| element.clone())
    }

    fn render(percent: Option<u8>, charging: Option<bool>) -> Runtime<super::BarState> {
        let mut state = themed(Theme::Material, tokens::MATERIAL_SECONDARY);
        state.tray.system.snapshot.battery_percent = percent;
        state.tray.system.snapshot.charging = charging;
        open_control(state)
    }

    let mut widths = Vec::new();
    for percent in [None, Some(0), Some(31), Some(87), Some(100)] {
        let rt = render(percent, Some(false));
        let body = part(&rt, "battery-body").expect("outline");
        assert!(part(&rt, "battery-nub").is_some(), "terminal nub");
        let fill = part(&rt, "battery-fill");
        if percent.is_none() || percent == Some(0) {
            assert!(
                fill.is_none(),
                "percent {percent:?} draws the empty outline with no fill child"
            );
        } else {
            let fill = fill.unwrap_or_else(|| panic!("percent {percent:?} draws a fill child"));
            assert!(fill.rect[2] > 0.0 && fill.rect[2] < body.rect[2]);
            assert!(fill.rect[3] < body.rect[3], "fill stays inside the outline");
            widths.push((percent, fill.rect[2]));
        }
        assert!(
            part(&rt, "battery-charging").is_none(),
            "percent {percent:?}: idle battery draws no bolt"
        );
    }
    let width = |wanted: u8| {
        widths
            .iter()
            .find(|(percent, _)| *percent == Some(wanted))
            .map(|(_, width)| *width)
            .expect("percent width")
    };
    let full = width(100);
    assert!(width(31) < width(87) && width(87) < full);
    assert!(
        (width(31) / full - 0.31).abs() < 0.01,
        "31% fill is 31% of the inner lane: {} of {full}",
        width(31)
    );
    assert!(
        (width(87) / full - 0.87).abs() < 0.01,
        "87% fill is 87% of the inner lane: {} of {full}",
        width(87)
    );

    let rt = render(Some(87), Some(true));
    let fill = part(&rt, "battery-fill").expect("charging fill");
    assert_eq!(
        fill.fill,
        rt.state.tokens().panel().quick.status_strip_active_ink,
        "charging fill uses the active ink"
    );
    let bolt = part(&rt, "battery-charging").expect("charging bolt");
    assert_eq!(
        bolt.text_color,
        Some(rt.state.tokens().bar().on_accent),
        "the bolt carries the contrast ink"
    );
    let rt = render(None, None);
    assert!(part(&rt, "battery-body").is_some());
    assert!(part(&rt, "battery-fill").is_none());
}

#[test]
fn material_compact_footer_reads_the_battery_snapshot() {
    let mut state = themed(Theme::Material, tokens::ACCENT_CYAN);
    state.tray.system.snapshot.battery_percent = Some(31);
    state.tray.system.snapshot.charging = Some(false);
    let rt = open_control(state);
    let readout = element(&rt, "control-status-battery");
    assert_eq!(readout.role, "group");
    assert_eq!(readout.label.as_deref(), Some("Battery: 31%"));
    assert!(has_text(&rt, "31%"));
    assert!(!has_text(&rt, "Ethernet"));
}
