//! Shared parity Quick Settings geometry, token capabilities and sliders
//! across all four themes. Every command goes to a fake channel; no test runs
//! a real worker.

use std::sync::mpsc;

use openotch_platform::audio::AudioCommand;
use openotch_platform::brightness::{BrightnessCommand, BrightnessSnapshot};
use openotch_ui::rune::{ElementInfo, Key};
use openotch_ui::theme::{PanelTokens, SliderStyle, Theme};
use openotch_ui::tokens;

use super::ShellAction;
use super::control_test_support::{
    activate, element, has_text, islands, keyed, open_control, open_stacked, press, send_key,
    text_element, themed,
};

fn assert_gap(before: &ElementInfo, after: &ElementInfo, gap: f32) {
    let measured = after.rect[1] - (before.rect[1] + before.rect[3]);
    assert!(
        (measured - gap).abs() <= 0.6,
        "expected a {gap} pt gap between {before:?} and {after:?}, measured {measured}"
    );
}

#[test]
fn parity_token_capabilities_match_the_four_themes() {
    for (name, quick) in [
        ("ios", PanelTokens::ios().quick),
        ("material", PanelTokens::material().quick),
        ("nothing", PanelTokens::nothing().quick),
        ("haze", PanelTokens::haze(tokens::HAZE_ACCENT).quick),
    ] {
        assert_eq!(quick.columns, tokens::QUICK_TILE_COLUMNS, "{name}");
        assert_eq!(quick.columns, 2, "{name}");
        assert_eq!(quick.grid_rows, tokens::QUICK_TILE_ROWS, "{name}");
        assert_eq!(quick.grid_rows, 3, "{name}");
        assert_eq!(quick.tile_h, 64.0, "{name}");
        assert_eq!(
            quick.tile_icon_action,
            tokens::QUICK_TILE_ICON_ACTION,
            "{name}"
        );
        assert_eq!(quick.tile_icon_action, 40.0, "{name}");
        assert_eq!(quick.tile_chevron, tokens::QUICK_TILE_CHEVRON, "{name}");
        assert_eq!(quick.tile_chevron, 14.0, "{name}");
        assert_eq!(quick.detail_row, tokens::QUICK_DETAIL_ROW, "{name}");
        assert_eq!(quick.detail_row, 30.0, "{name}");
        assert_eq!(quick.detail_visible_rows, 5, "{name}");
        assert_eq!(quick.detail_spring, tokens::QUICK_DETAIL_SPRING, "{name}");
        assert_eq!(quick.detail_spring.duration, 0.38, "{name}");
    }

    let ios = PanelTokens::ios().quick;
    assert_eq!(ios.tile_off_ink, tokens::TEXT_PRIMARY);
    assert_eq!(ios.tile_on_fill, Some(tokens::BAR_QS_TILE_ON_FILL));
    assert_eq!(ios.tile_circle_on_fill, tokens::BAR_QS_TILE_CIRCLE_ON_FILL);
    assert_eq!(ios.row_gap, 8.0);
    assert!(!ios.combine_battery_gear);
    assert_eq!(ios.slider_style, SliderStyle::Step);

    let material = PanelTokens::material().quick;
    assert_eq!(material.columns, tokens::M3E_QS_COLUMNS);
    assert_eq!(material.tile_h, tokens::M3E_CONTROL_TILE_H);
    assert_eq!(material.tile_gap, tokens::M3E_QS_TILE_GAP);
    assert_eq!(material.row_gap, tokens::M3E_PANEL_GAP);
    assert!(material.combine_battery_gear);
    assert_eq!(material.slider_style, SliderStyle::Drag);
    assert_eq!(
        material.tile_on_fill,
        Some(tokens::MATERIAL_PRIMARY_CONTAINER)
    );

    let nothing = PanelTokens::nothing().quick;
    assert_eq!(nothing.tile_gap, tokens::NOTHING_QS_GAP);
    assert_eq!(nothing.row_gap, 10.0);
    assert_eq!(nothing.slider_style, SliderStyle::Drag);
    assert_eq!(nothing.slider_fill, tokens::NOTHING_ACCENT);
    assert_eq!(nothing.tile_border, tokens::NOTHING_HAIRLINE_WIDTH);

    let haze = PanelTokens::haze(tokens::HAZE_ACCENT).quick;
    assert_eq!(haze.tile_gap, 8.0);
    assert_eq!(haze.row_gap, 8.0);
    assert_eq!(haze.slider_style, SliderStyle::Step);
    assert_eq!(haze.slider_row, 68.0);
    assert_eq!(haze.tile_on_fill, Some(tokens::HAZE_TEAL));
    assert_eq!(haze.tile_on_ink, Some(tokens::TEXT_PRIMARY));
    assert_eq!(haze.status_strip_h, 40.0);
}

#[test]
fn ios_control_root_clamps_to_the_room_with_scrollable_sections() {
    let mut state = islands();
    state.tray.radios.wifi = Some(true);
    state.tray.radios.bluetooth = Some(false);
    let rt = open_control(state);
    let ios = PanelTokens::ios();
    let panel = element(&rt, "island-panel-control").rect;
    assert_eq!((panel[2], panel[3]), (380.0, 472.0));
    assert!(element(&rt, "control-body").scroll_axes[1]);
    let inset = ios.rim + ios.padding;
    let content_width = panel[2] - inset * 2.0;
    let left = panel[0] + inset;
    let right = panel[0] + panel[2] - inset;

    let wifi = element(&rt, "control-wifi");
    let bluetooth = element(&rt, "control-bluetooth");
    assert_eq!((wifi.rect[3], wifi.radius), (64.0, 16.0));
    assert_eq!((bluetooth.rect[3], bluetooth.radius), (64.0, 16.0));
    assert!(
        (wifi.rect[2] - (content_width - ios.quick.tile_gap) / 2.0).abs() <= 0.5,
        "wifi tile fills half the rim-inset content width: {:?}",
        wifi.rect
    );
    assert!((wifi.rect[0] - left).abs() <= 0.5);
    assert!((bluetooth.rect[0] + bluetooth.rect[2] - right).abs() <= 0.5);
    assert!((wifi.rect[1] - (panel[1] + inset)).abs() <= 0.5);
    for key in [
        "control-airplane",
        "control-night-light",
        "control-cast",
        "control-accessibility",
    ] {
        assert!(rt.find(key).is_some(), "{key}");
    }

    let last_row = element(&rt, "control-accessibility").rect;
    let strip = element(&rt, "control-status-strip");
    assert_eq!((strip.rect[3], strip.radius), (40.0, 16.0));
    assert_eq!(strip.fill, tokens::BAR_GLASS_RAISED);
    assert_eq!(
        strip.label.as_deref(),
        Some("Ethernet: Connected; Battery: 87% - Plugged in")
    );
    assert!((strip.rect[1] - (last_row[1] + last_row[3]) - 8.0).abs() <= 0.5);
    let media = element(&rt, "control-media");
    assert_eq!((media.rect[3], media.radius), (72.0, 16.0));
    assert_gap(&strip, &media, 8.0);
    let art = element(&rt, "control-media-art");
    assert_eq!((art.rect[2], art.rect[3], art.radius), (48.0, 48.0, 8.0));
    let volume = element(&rt, "control-volume-slider");
    let brightness = element(&rt, "control-brightness-slider");
    assert_eq!((volume.rect[3], brightness.rect[3]), (68.0, 68.0));
    assert_gap(&media, &volume, 8.0);
    assert_gap(&volume, &brightness, 8.0);
    let status = element(&rt, "control-status");
    assert_eq!(status.rect[3], 28.0);
    assert_gap(&brightness, &status, 8.0);
    let gear = element(&rt, "control-gear");
    assert_eq!((gear.rect[2], gear.rect[3]), (28.0, 28.0));
    assert!((gear.rect[0] + gear.rect[2] - right).abs() <= 0.5);
}

#[test]
fn material_uses_the_two_column_grid_and_keeps_drag_sliders_and_combined_row() {
    let mut state = themed(Theme::Material, tokens::ACCENT_CYAN);
    state.tray.radios.wifi = Some(true);
    state.tray.radios.bluetooth = Some(false);
    let (radio_tx, radio_rx) = mpsc::channel();
    state.tray.radios_tx = Some(radio_tx);
    let mut rt = open_control(state);
    let panel = element(&rt, "island-panel-control").rect;
    assert_eq!((panel[2], panel[3]), (360.0, 468.0));
    assert!(element(&rt, "control-body").scroll_axes[1]);

    let wifi = element(&rt, "control-wifi");
    let bluetooth = element(&rt, "control-bluetooth");
    assert_eq!((wifi.rect[3], wifi.radius), (64.0, 12.0));
    assert_eq!(wifi.fill, tokens::MATERIAL_PRIMARY_CONTAINER);
    assert_eq!(
        text_element(&rt, "Wi-Fi").text_color,
        Some(tokens::MATERIAL_ON_PRIMARY_CONTAINER)
    );
    assert_eq!(
        text_element(&rt, "HomeNet").text_color,
        Some(tokens::MATERIAL_ON_PRIMARY_CONTAINER),
        "the connected SSID is the on-tile subtitle"
    );
    let title = text_element(&rt, "Wi-Fi")
        .text_style
        .expect("material tile title style");
    assert_eq!((title.size, title.weight), (12.0, 500.0));
    assert_eq!(bluetooth.fill, tokens::MATERIAL_SURFACE_CONTAINER_HIGH);
    assert_eq!(
        text_element(&rt, "Bluetooth").text_color,
        Some(tokens::MATERIAL_TEXT)
    );
    let tile_width = (328.0 - 12.0) / 2.0;
    assert!(
        (wifi.rect[2] - tile_width).abs() <= 0.6,
        "wifi {:?} vs expected width {tile_width}",
        wifi.rect
    );
    assert!(
        (bluetooth.rect[0] - (wifi.rect[0] + wifi.rect[2]) - 12.0).abs() <= 0.6,
        "two tiles per row with 12 pt gap"
    );
    // All six tiles are real; Material now shows the detail line.
    let airplane = element(&rt, "control-airplane");
    let night_light = element(&rt, "control-night-light");
    let cast = element(&rt, "control-cast");
    let accessibility = element(&rt, "control-accessibility");
    let row1 = wifi.rect[1] + 64.0 + 12.0;
    let row2 = row1 + 64.0 + 12.0;
    assert!((airplane.rect[1] - row1).abs() <= 0.6);
    assert!((night_light.rect[1] - row1).abs() <= 0.6);
    assert!((airplane.rect[0] - wifi.rect[0]).abs() <= 0.6);
    assert!((night_light.rect[0] - bluetooth.rect[0]).abs() <= 0.6);
    assert!((cast.rect[1] - row2).abs() <= 0.6);
    assert!((accessibility.rect[1] - row2).abs() <= 0.6);
    for tile in [airplane, night_light, cast, accessibility] {
        assert!(tile.focusable);
        assert!((tile.rect[2] - tile_width).abs() <= 0.6);
        assert_eq!(tile.rect[3], 64.0);
    }
    assert!(keyed(&rt, "control-toggle-").is_empty());
    assert!(
        rt.find("control-status").is_none(),
        "combine_battery_gear drops the status row"
    );
    assert!(
        has_text(&rt, "HomeNet"),
        "Material shows the connected SSID subtitle"
    );
    assert_eq!(
        text_element(&rt, "HomeNet").text_color,
        Some(tokens::MATERIAL_ON_PRIMARY_CONTAINER),
        "Material subtitle ink follows the on-tile ink"
    );
    press(&mut rt, "control-bluetooth");
    assert_eq!(rt.state.quick_page, super::QuickPage::Bluetooth);
    assert!(
        radio_rx.try_recv().is_err(),
        "body expands, never toggles radio"
    );
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("Bluetooth control is unavailable in this run")
    );
}

#[test]
fn material_media_card_and_drag_sliders_follow_the_parity_grid() {
    let mut state = themed(Theme::Material, tokens::ACCENT_CYAN);
    state
        .tray
        .apply_media(super::model::BarTray::fixture_media_with_art());
    let (audio_tx, audio_rx) = mpsc::channel();
    let (bright_tx, bright_rx) = mpsc::channel();
    state.tray.audio_tx = Some(audio_tx);
    state.tray.brightness_tx = Some(bright_tx);
    let mut rt = open_control(state);
    let last_row = element(&rt, "control-accessibility").rect;
    let media = element(&rt, "control-media");
    assert_eq!((media.rect[3], media.radius), (64.0, 12.0));
    assert_gap(&element(&rt, "control-accessibility"), &media, 12.0);
    assert_eq!(element(&rt, "control-media-art-pixels").rect[3], 40.0);
    assert!(has_text(&rt, "Headless Fixture"));
    for key in [
        "control-media-prev",
        "control-media-play",
        "control-media-next",
    ] {
        let control = element(&rt, key);
        assert_eq!((control.rect[2], control.rect[3]), (40.0, 40.0));
        assert!(control.focusable);
    }
    let _ = last_row;
    let volume = element(&rt, "control-volume-slider");
    let brightness = element(&rt, "control-brightness-slider");
    assert_eq!((volume.rect[3], brightness.rect[3]), (48.0, 48.0));
    assert_gap(&media, &volume, 12.0);
    assert_gap(&volume, &brightness, 12.0);
    for key in [
        "control-volume-down",
        "control-volume-up",
        "control-brightness-down",
        "control-brightness-up",
    ] {
        assert!(rt.find(key).is_none(), "drag slider hides {key}");
    }
    let track = element(&rt, "control-volume-track");
    assert_eq!(track.role, "slider");
    assert!((track.rect[2] - 328.0).abs() <= 0.6);
    let handle = element(&rt, "control-volume-handle");
    assert!((handle.rect[2] - 20.0).abs() <= 0.6);
    assert_eq!(handle.fill, tokens::MATERIAL_PRIMARY);
    let strip = element(&rt, "control-status-strip");
    assert_eq!(strip.rect[3], 48.0);
    assert_gap(&brightness, &strip, 12.0);
    let gear = element(&rt, "control-gear");
    assert_eq!((gear.rect[2], gear.rect[3]), (40.0, 40.0));

    rt.update(|_, tx| tx.focus_when_shown("control-volume-track", false));
    rt.frame(0.0);
    send_key(&mut rt, Key::Right);
    assert_eq!(audio_rx.try_recv(), Ok(AudioCommand::SetPercent(67)));
    send_key(&mut rt, Key::Left);
    assert_eq!(audio_rx.try_recv(), Ok(AudioCommand::SetPercent(57)));
    rt.update(|_, tx| tx.focus_when_shown("control-brightness-track", false));
    rt.frame(0.0);
    send_key(&mut rt, Key::Right);
    assert_eq!(bright_rx.try_recv(), Ok(BrightnessCommand::SetPercent(79)));
    send_key(&mut rt, Key::Left);
    assert_eq!(bright_rx.try_recv(), Ok(BrightnessCommand::SetPercent(69)));

    // Drag the volume track: absolute values follow the pointer.
    let rect = element(&rt, "control-volume-track").rect;
    let y = rect[1] + rect[3] / 2.0;
    rt.pointer_down(rect[0] + rect[2] * 0.25, y);
    rt.frame(0.0);
    rt.pointer_move(rect[0] + rect[2] * 0.75, y);
    rt.frame(0.0);
    rt.pointer_up(rect[0] + rect[2] * 0.75, y);
    rt.frame(0.0);
    let mut sent = Vec::new();
    while let Ok(command) = audio_rx.try_recv() {
        if let AudioCommand::SetPercent(percent) = command {
            sent.push(percent);
        }
    }
    let last = sent.pop().expect("the drag sends a percentage");
    assert!(
        (65..=90).contains(&last),
        "drag landed at {last}% ({sent:?})"
    );
}

#[test]
fn material_drag_sliders_disable_without_handles_or_focus() {
    let mut state = themed(Theme::Material, tokens::ACCENT_CYAN);
    state.tray.audio = openotch_platform::audio::AudioSnapshot::unavailable();
    state.tray.brightness = BrightnessSnapshot::unsupported();
    let (audio_tx, audio_rx) = mpsc::channel();
    let (bright_tx, bright_rx) = mpsc::channel();
    state.tray.audio_tx = Some(audio_tx);
    state.tray.brightness_tx = Some(bright_tx);
    let mut rt = open_control(state);
    assert!(rt.find("control-volume-handle").is_none());
    assert!(rt.find("control-brightness-handle").is_none());
    assert!(!element(&rt, "control-volume-track").focusable);
    assert!(!element(&rt, "control-brightness-track").focusable);
    rt.update(|_, tx| tx.focus_when_shown("control-volume-track", false));
    rt.frame(0.0);
    send_key(&mut rt, Key::Right);
    assert!(audio_rx.try_recv().is_err());
    assert!(bright_rx.try_recv().is_err());
    assert_eq!(
        rt.elements()
            .iter()
            .filter(|element| element.text.as_deref() == Some("Unavailable"))
            .count(),
        2
    );
}

#[test]
fn material_disabled_tiles_and_gear_are_honest() {
    let mut state = themed(Theme::Material, tokens::ACCENT_CYAN);
    state.tray.radios.wifi = None;
    state.tray.radios.bluetooth = None;
    state.tray.audio = openotch_platform::audio::AudioSnapshot::unavailable();
    state.tray.brightness = BrightnessSnapshot::unsupported();
    state.tray.wifi =
        openotch_platform::wifi::WifiSnapshot::unavailable("Access denied by Windows");
    state.tray.bluetooth =
        openotch_platform::bluetooth::BluetoothSnapshot::unavailable("Access denied by Windows");
    let (radio_tx, radio_rx) = mpsc::channel();
    state.tray.radios_tx = Some(radio_tx);
    let rt = open_control(state);
    for key in ["control-wifi", "control-bluetooth"] {
        let tile = element(&rt, key);
        assert_eq!(tile.fill, PanelTokens::material().quick.tile_disabled_fill);
        assert!(!tile.focusable);
        assert!(
            tile.label
                .as_deref()
                .is_some_and(|label| label.ends_with("unavailable")),
            "{key}"
        );
    }
    assert_eq!(
        text_element(&rt, "Wi-Fi").text_color,
        Some(PanelTokens::material().quick.tile_disabled_ink)
    );
    assert!(!element(&rt, "control-airplane").focusable);
    assert!(!element(&rt, "control-volume-track").focusable);
    assert!(!element(&rt, "control-brightness-track").focusable);
    assert!(has_text(&rt, "Nothing playing"));
    assert!(rt.find("control-volume-handle").is_none());
    assert!(rt.find("control-brightness-handle").is_none());
    assert!(radio_rx.try_recv().is_err());

    let mut state = themed(Theme::Material, tokens::ACCENT_CYAN);
    state.settings_available = true;
    let (shell_tx, shell_rx) = mpsc::channel();
    state.shell_tx = Some(shell_tx);
    let mut rt = open_control(state);
    let gear = element(&rt, "control-gear");
    assert_eq!(gear.label.as_deref(), Some("Settings"));
    assert!(gear.focusable);
    activate(&mut rt, "control-gear");
    assert_eq!(shell_rx.try_recv(), Ok(ShellAction::OpenSettings));
}

#[test]
fn nothing_uses_64_dip_tiles_gap10_drag_sliders_and_no_toggles() {
    let mut state = themed(Theme::Nthing, tokens::NOTHING_ACCENT);
    state.tray.radios.wifi = Some(true);
    state.tray.radios.bluetooth = Some(false);
    let (radio_tx, radio_rx) = mpsc::channel();
    let (audio_tx, audio_rx) = mpsc::channel();
    state.tray.radios_tx = Some(radio_tx);
    state.tray.audio_tx = Some(audio_tx);
    let mut rt = open_stacked(state, PanelTokens::nothing());

    let wifi = element(&rt, "control-wifi");
    let bluetooth = element(&rt, "control-bluetooth");
    assert_eq!((wifi.rect[3], wifi.radius), (64.0, 16.0));
    assert_eq!((bluetooth.rect[3], bluetooth.radius), (64.0, 16.0));
    assert_eq!(wifi.fill, tokens::NOTHING_RAISED);
    assert!(
        (wifi.rect[2] - 169.0).abs() <= 0.6,
        "wifi {:?} bluetooth {:?}",
        wifi.rect,
        bluetooth.rect
    );
    assert!((bluetooth.rect[0] - (wifi.rect[0] + wifi.rect[2]) - 10.0).abs() <= 0.6);
    assert_eq!(
        text_element(&rt, "Wi-Fi").text_color,
        Some(tokens::NOTHING_TEXT)
    );
    assert_eq!(
        text_element(&rt, "Bluetooth").text_color,
        Some(tokens::NOTHING_TEXT_SECONDARY)
    );
    assert_eq!(
        text_element(&rt, "HomeNet").text_color,
        Some(tokens::NOTHING_TEXT_SECONDARY),
        "the connected SSID is the secondary subtitle"
    );
    for key in [
        "control-wifi-icon",
        "control-bluetooth-icon",
        "control-airplane-icon",
        "control-night-light-icon",
        "control-cast-icon",
        "control-accessibility-icon",
    ] {
        let icon = element(&rt, key);
        assert_eq!((icon.rect[2], icon.rect[3]), (40.0, 40.0), "{key}");
        assert_eq!(icon.radius, 20.0, "{key}");
    }

    let strip = element(&rt, "control-status-strip");
    let media = element(&rt, "control-media");
    let volume = element(&rt, "control-volume-slider");
    let brightness = element(&rt, "control-brightness-slider");
    let status = element(&rt, "control-status");
    assert_eq!((strip.rect[3], strip.radius), (40.0, 16.0));
    assert_eq!((media.rect[3], media.radius), (64.0, 16.0));
    assert_eq!(element(&rt, "control-media-art").rect[2], 40.0);
    assert_eq!(volume.rect[3], 48.0);
    assert_eq!(brightness.rect[3], 48.0);
    assert_eq!(status.rect[3], 32.0);
    assert_gap(&last_row_element(&rt), &strip, 10.0);
    assert_gap(&strip, &media, 10.0);
    assert_gap(&media, &volume, 10.0);
    assert_gap(&volume, &brightness, 10.0);
    assert_gap(&brightness, &status, 10.0);
    assert!(keyed(&rt, "control-toggle-").is_empty());
    let gear = element(&rt, "control-gear");
    assert_eq!((gear.rect[2], gear.rect[3]), (28.0, 28.0));
    let track = element(&rt, "control-volume-track");
    assert!((track.rect[2] - 348.0).abs() <= 0.6);
    let handle = element(&rt, "control-volume-handle");
    assert_eq!((handle.rect[2], handle.rect[3]), (12.0, 12.0));
    assert_eq!(handle.fill, tokens::NOTHING_TEXT);
    assert!(handle.border_color.is_none());

    rt.update(|_, tx| tx.focus_when_shown("control-volume-track", false));
    rt.frame(0.0);
    send_key(&mut rt, Key::Right);
    assert_eq!(audio_rx.try_recv(), Ok(AudioCommand::SetPercent(67)));
    rt.update(|state, _| state.quick_page = super::QuickPage::Root);
    rt.frame(0.0);
    rt.update(|_, tx| tx.focus_when_shown("control-wifi-icon", false));
    rt.frame(0.0);
    send_key(&mut rt, Key::Text(String::from(" ")));
    assert_eq!(
        radio_rx.try_recv(),
        Ok(openotch_platform::radios::RadioCommand::Set {
            wifi: true,
            on: false
        })
    );
}

fn last_row_element(rt: &openotch_ui::rune::Runtime<super::BarState>) -> ElementInfo {
    element(rt, "control-accessibility")
}

#[test]
fn haze_uses_the_parity_grid_step_sliders_and_teal_on_fill() {
    let mut state = themed(Theme::Haze, tokens::HAZE_ACCENT);
    state.tray.radios.wifi = Some(true);
    state.tray.radios.bluetooth = Some(false);
    let (radio_tx, radio_rx) = mpsc::channel();
    state.tray.radios_tx = Some(radio_tx);
    let mut rt = open_control(state);
    rt.frame(1.0);

    let panel = element(&rt, "island-panel-control");
    assert_eq!((panel.rect[2], panel.rect[3]), (380.0, 472.0));
    let wifi = element(&rt, "control-wifi");
    let bluetooth = element(&rt, "control-bluetooth");
    assert_eq!((wifi.rect[3], wifi.radius), (64.0, 16.0));
    assert_eq!(wifi.fill, tokens::HAZE_TEAL);
    assert_eq!(bluetooth.fill, tokens::HAZE_RAISED);
    assert!((wifi.rect[2] - 170.0).abs() <= 0.6);
    assert!((wifi.rect[0] - (panel.rect[0] + 16.0)).abs() <= 0.6);
    assert_eq!(
        text_element(&rt, "Wi-Fi").text_color,
        Some(tokens::TEXT_PRIMARY)
    );
    assert_eq!(
        text_element(&rt, "HomeNet").text_color,
        Some(tokens::TEXT_SECONDARY),
        "the connected SSID is the secondary subtitle"
    );
    assert_eq!(
        text_element(&rt, "Wi-Fi")
            .text_style
            .expect("Haze tile title style")
            .size,
        13.0
    );
    assert!(keyed(&rt, "control-toggle-").is_empty());
    let teal_fills = rt
        .elements()
        .iter()
        .filter(|element| {
            element.fill == tokens::HAZE_TEAL
                && element.rect[1] >= panel.rect[1]
                && element.rect[1] + element.rect[3] <= panel.rect[1] + panel.rect[3]
        })
        .count();
    assert_eq!(
        teal_fills, 2,
        "the on tile and its 40 DIP round icon action both use HAZE_TEAL"
    );

    let last_row = element(&rt, "control-accessibility");
    let strip = element(&rt, "control-status-strip");
    let media = element(&rt, "control-media");
    assert_eq!((strip.rect[3], strip.radius), (40.0, 16.0));
    assert_eq!(strip.fill, tokens::HAZE_RAISED);
    assert_eq!((media.rect[3], media.radius), (72.0, 16.0));
    let volume = element(&rt, "control-volume-slider");
    let brightness = element(&rt, "control-brightness-slider");
    assert_eq!(volume.rect[3], 68.0);
    assert_eq!(brightness.rect[3], 68.0);
    assert_gap(&last_row, &strip, 8.0);
    assert_gap(&strip, &media, 8.0);
    assert_gap(&media, &volume, 8.0);
    assert_gap(&volume, &brightness, 8.0);
    let status = element(&rt, "control-status");
    assert_eq!(status.rect[3], 28.0);
    assert_gap(&brightness, &status, 8.0);

    let up = element(&rt, "control-volume-up");
    assert_eq!((up.rect[2], up.rect[3]), (28.0, 28.0));
    let track = element(&rt, "control-volume-track");
    assert_eq!(track.role, "slider");
    assert!((track.rect[2] - 280.0).abs() <= 0.6);
    let handle = element(&rt, "control-volume-handle");
    assert_eq!((handle.rect[2], handle.rect[3]), (20.0, 20.0));
    assert_eq!(handle.fill, tokens::HAZE_ACCENT);
    assert_eq!(handle.border_color, Some(tokens::SURFACE_BASE));
    assert!(rt.state.notice.is_none());
    assert!(radio_rx.try_recv().is_err());

    let mut unavailable = themed(Theme::Haze, tokens::HAZE_ACCENT);
    unavailable.tray.radios.wifi = None;
    unavailable.tray.radios.bluetooth = None;
    unavailable.tray.wifi =
        super::model::BarTray::fixture_wifi_unavailable("Access denied by Windows");
    unavailable.tray.audio = openotch_platform::audio::AudioSnapshot::unavailable();
    let rt = open_control(unavailable);
    let wifi = element(&rt, "control-wifi");
    assert!(!wifi.focusable);
    assert_eq!(wifi.label.as_deref(), Some("Wi-Fi: unavailable"));
    assert_eq!(wifi.fill, tokens::HAZE_RAISED);
    assert!(rt.find("control-volume-handle").is_none());
    assert_eq!(
        element(&rt, "control-gear").label.as_deref(),
        Some("Settings: unavailable")
    );
}

#[test]
fn step_and_drag_sliders_emit_commands_on_keyboard_and_drag() {
    let mut state = themed(Theme::Ios, tokens::ACCENT_CYAN);
    let (audio_tx, audio_rx) = mpsc::channel();
    let (bright_tx, bright_rx) = mpsc::channel();
    state.tray.audio_tx = Some(audio_tx);
    state.tray.brightness_tx = Some(bright_tx);
    let mut rt = open_control(state);
    rt.update(|_, tx| tx.focus_when_shown("control-volume-track", false));
    rt.frame(0.0);
    send_key(&mut rt, Key::Right);
    assert_eq!(audio_rx.try_recv(), Ok(AudioCommand::SetPercent(67)));
    send_key(&mut rt, Key::Left);
    assert_eq!(audio_rx.try_recv(), Ok(AudioCommand::SetPercent(57)));
    rt.update(|_, tx| tx.focus_when_shown("control-brightness-track", false));
    rt.frame(0.0);
    send_key(&mut rt, Key::Right);
    assert_eq!(bright_rx.try_recv(), Ok(BrightnessCommand::SetPercent(79)));
    send_key(&mut rt, Key::Left);
    assert_eq!(bright_rx.try_recv(), Ok(BrightnessCommand::SetPercent(69)));

    // Drag the visible volume track; the lower brightness track requires no
    // pointer path here because its keyboard path is proven above.
    let track = element(&rt, "control-volume-track").rect;
    let y = track[1] + track[3] / 2.0;
    rt.pointer_down(track[0] + track[2] * 0.2, y);
    rt.frame(0.0);
    rt.pointer_move(track[0] + track[2] * 0.8, y);
    rt.frame(0.0);
    rt.pointer_up(track[0] + track[2] * 0.8, y);
    rt.frame(0.0);
    let mut sent = Vec::new();
    while let Ok(command) = audio_rx.try_recv() {
        if let AudioCommand::SetPercent(percent) = command {
            sent.push(percent);
        }
    }
    let last = sent.pop().expect("volume drag sent a command");
    assert!(
        (70..=90).contains(&last),
        "volume landed at {last}% ({sent:?})"
    );
}

#[test]
fn unavailable_slider_tracks_take_no_drag_and_send_nothing() {
    let mut state = themed(Theme::Ios, tokens::ACCENT_CYAN);
    state.tray.audio = openotch_platform::audio::AudioSnapshot::unavailable();
    state.tray.brightness = BrightnessSnapshot::unsupported();
    let (audio_tx, audio_rx) = mpsc::channel();
    let (bright_tx, bright_rx) = mpsc::channel();
    state.tray.audio_tx = Some(audio_tx);
    state.tray.brightness_tx = Some(bright_tx);
    let mut rt = open_control(state);
    for key in ["control-volume-track", "control-brightness-track"] {
        let track = element(&rt, key).rect;
        assert!(!element(&rt, key).focusable);
        rt.pointer_down(track[0] + track[2] * 0.5, track[1] + track[3] / 2.0);
        rt.pointer_up(track[0] + track[2] * 0.5, track[1] + track[3] / 2.0);
        rt.frame(0.0);
    }
    assert!(audio_rx.try_recv().is_err());
    assert!(bright_rx.try_recv().is_err());
}
