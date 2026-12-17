//! Token-driven Quick Settings layouts across all four themes.
//!
//! Every theme uses the same stacked body with its own tokens. Every command
//! goes to a fake channel; no test runs a real worker.

use std::sync::mpsc;

use openotch_platform::audio::{AudioCommand, AudioSnapshot};
use openotch_platform::brightness::{BrightnessCommand, BrightnessSnapshot};
use openotch_ui::rune::{ElementInfo, Key};
use openotch_ui::theme::{
    PanelTokens, QuickLayout, SliderStyle, Theme, TileOrientation, TileStyle,
};
use openotch_ui::tokens;

use super::ShellAction;
use super::control_test_support::{
    element, has_text, keyed, open_control, open_stacked, press, send_key, text_element, themed,
};

fn assert_gap(before: &ElementInfo, after: &ElementInfo, gap: f32) {
    let measured = after.rect[1] - (before.rect[1] + before.rect[3]);
    assert!(
        (measured - gap).abs() <= 0.6,
        "expected a {gap} pt gap between {before:?} and {after:?}, measured {measured}"
    );
}

#[test]
fn stacked_token_capabilities_match_the_four_themes() {
    let ios = PanelTokens::ios();
    assert!(ios.quick.stacked);
    assert_eq!(ios.quick.layout, QuickLayout::Rows);
    assert_eq!(ios.quick.tile_rows, 1);
    assert_eq!(ios.quick.columns, 2);
    assert_eq!(ios.quick.tile_width, 0.0);
    assert_eq!(ios.quick.tile_orient, TileOrientation::Beside);
    assert_eq!(ios.quick.tile_style, TileStyle::CircleBeside);
    assert!(ios.quick.tile_detail);
    assert_eq!(ios.quick.row_gap, 8.0);
    assert!(!ios.quick.combine_battery_gear);
    assert_eq!(ios.quick.slider_style, SliderStyle::Step);
    assert_eq!(ios.quick.slider_thumb, 20.0);
    assert_eq!(ios.quick.slider_track_h, 4.0);
    assert_eq!(ios.quick.slider_thumb_ring, 2.0);
    assert_eq!(ios.quick.slider_step_target, 28.0);

    let material = PanelTokens::material();
    assert!(material.quick.stacked, "Material paints the stacked body");
    assert_eq!(material.quick.layout, QuickLayout::Grid);
    assert_eq!(material.quick.tile_rows, 2);
    assert_eq!(material.quick.columns, 3);
    assert_eq!(material.quick.tile_orient, TileOrientation::Above);
    assert_eq!(material.quick.tile_style, TileStyle::BareAboveCentred);
    assert!(!material.quick.tile_detail);
    assert_eq!(material.quick.row_gap, 12.0);
    assert!(material.quick.combine_battery_gear);
    assert_eq!(material.quick.toggle_count, 0);
    assert_eq!(material.quick.status_row, 0.0);
    assert_eq!(material.quick.slider_style, SliderStyle::Drag);
    assert_eq!(material.quick.slider_thumb, 20.0);
    assert_eq!(material.quick.slider_step_target, 0.0);

    let nothing = PanelTokens::nothing();
    assert!(nothing.quick.stacked);
    assert_eq!(nothing.quick.layout, QuickLayout::Rows);
    assert_eq!(nothing.quick.tile_style, TileStyle::BareBeside);
    assert_eq!(nothing.quick.row_gap, 10.0);
    assert_eq!(nothing.quick.slider_style, SliderStyle::Drag);
    assert_eq!(nothing.quick.slider_thumb, 12.0);
    assert_eq!(nothing.quick.slider_track_h, 4.0);
    assert_eq!(nothing.quick.slider_thumb_ring, 0.0);
    assert_eq!(nothing.quick.slider_fill, tokens::NOTHING_ACCENT);
    assert_eq!(nothing.quick.slider_track, tokens::NOTHING_TRACK);

    let haze = PanelTokens::haze(tokens::HAZE_ACCENT);
    assert!(haze.quick.stacked);
    assert_eq!(haze.quick.layout, QuickLayout::Rows);
    assert_eq!(haze.quick.tile_style, TileStyle::BareBeside);
    assert_eq!(haze.quick.row_gap, 8.0);
    assert_eq!(haze.quick.slider_style, SliderStyle::Step);
    assert_eq!(haze.quick.slider_row, 68.0);
    assert_eq!(haze.quick.tile_on_fill, Some(tokens::HAZE_TEAL));
    assert_eq!(haze.quick.tile_on_ink, Some(tokens::TEXT_PRIMARY));
    assert_eq!(haze.quick.battery_radius, 16.0);
    assert_eq!(
        haze.quick.status_strip_h,
        tokens::HAZE_PANEL_QS_STATUS_STRIP_H
    );
    assert!(haze.quick.status_strip);
    assert_eq!(haze.quick.status_strip_radius, 16.0);
    assert_eq!(haze.quick.status_strip_padding, 12.0);
    assert_eq!(haze.quick.status_strip_gap, 8.0);
    assert_eq!(
        haze.quick.status_strip_glyph,
        tokens::HAZE_PANEL_QS_TILE_GLYPH
    );
}

#[test]
fn material_stacked_grid_drag_sliders_and_combined_row() {
    let mut state = themed(Theme::Material, tokens::ACCENT_CYAN);
    state.tray.radios.wifi = Some(true);
    state.tray.radios.bluetooth = Some(false);
    let (radio_tx, radio_rx) = mpsc::channel();
    let (audio_tx, audio_rx) = mpsc::channel();
    let (bright_tx, bright_rx) = mpsc::channel();
    state.tray.radios_tx = Some(radio_tx);
    state.tray.audio_tx = Some(audio_tx);
    state.tray.brightness_tx = Some(bright_tx);
    let panel = PanelTokens::material();
    let mut rt = open_control(state);

    let wifi = element(&rt, "control-wifi");
    assert_eq!((wifi.rect[3], wifi.radius), (56.0, 12.0));
    assert_eq!(wifi.fill, tokens::MATERIAL_PRIMARY_CONTAINER);
    assert_eq!(
        text_element(&rt, "HomeNet").text_color,
        Some(tokens::MATERIAL_ON_PRIMARY_CONTAINER)
    );
    let title = text_element(&rt, "HomeNet")
        .text_style
        .expect("material tile title style");
    assert_eq!((title.size, title.weight), (12.0, 500.0));
    let bluetooth = element(&rt, "control-bluetooth");
    assert_eq!(bluetooth.fill, tokens::MATERIAL_SURFACE_CONTAINER_HIGH);
    assert_eq!(
        text_element(&rt, "Bluetooth").text_color,
        Some(tokens::MATERIAL_TEXT)
    );
    let tile_width = (328.0 - 2.0 * 12.0) / 3.0;
    assert!(
        (wifi.rect[2] - tile_width).abs() <= 0.6,
        "wifi {:?} vs expected width {tile_width}",
        wifi.rect
    );
    assert!(
        (bluetooth.rect[0] - (wifi.rect[0] + wifi.rect[2]) - 12.0).abs() <= 0.6,
        "wifi {:?} bluetooth {:?}",
        wifi.rect,
        bluetooth.rect
    );
    assert!(!has_text(&rt, "On"), "Material hides tile detail lines");
    assert!(!has_text(&rt, "Off"));
    assert!(!has_text(&rt, "Unavailable"));

    let placeholders = [
        (
            "control-toggle-airplane-mode",
            "Airplane mode: unavailable",
            (0usize, 2usize),
        ),
        (
            "control-toggle-night-light",
            "Night light: unavailable",
            (1, 0),
        ),
        ("control-toggle-cast", "Cast: unavailable", (1, 1)),
        (
            "control-toggle-accessibility",
            "Accessibility: unavailable",
            (1, 2),
        ),
    ];
    assert_eq!(keyed(&rt, "control-toggle-").len(), 4);
    for (key, label, (row, col)) in placeholders {
        let tile = element(&rt, key);
        assert_eq!(tile.label.as_deref(), Some(label));
        assert!(!tile.focusable);
        assert_eq!(tile.fill, panel.quick.tile_disabled_fill);
        assert_eq!((tile.rect[3], tile.radius), (56.0, 12.0));
        assert!((tile.rect[2] - tile_width).abs() <= 0.6);
        let expected_x = wifi.rect[0] + col as f32 * (tile_width + 12.0);
        let expected_y = wifi.rect[1] + row as f32 * (56.0 + 12.0);
        assert!((tile.rect[0] - expected_x).abs() <= 0.6);
        assert!((tile.rect[1] - expected_y).abs() <= 0.6);
        press(&mut rt, key);
    }
    assert!(
        radio_rx.try_recv().is_err(),
        "disabled grid tiles never send"
    );
    assert!(rt.find("control-toggles").is_none());
    assert!(rt.find("control-toggle-wifi").is_none());
    assert!(rt.find("control-status").is_none());
    assert_eq!(element(&rt, "control-status-strip").rect[3], 48.0);

    let media = element(&rt, "control-media");
    assert_eq!((media.rect[3], media.radius), (64.0, 12.0));
    let art = element(&rt, "control-media-art");
    assert_eq!((art.rect[2], art.rect[3]), (40.0, 40.0));
    for key in [
        "control-media-prev",
        "control-media-play",
        "control-media-next",
    ] {
        let control = element(&rt, key);
        assert_eq!((control.rect[2], control.rect[3]), (40.0, 40.0));
    }
    assert_eq!(element(&rt, "control-media-progress").rect[3], 4.0);
    let tile_bottom = wifi.rect[1] + 2.0 * 56.0 + 12.0;
    assert!((media.rect[1] - tile_bottom - 12.0).abs() <= 0.6);

    let volume = element(&rt, "control-volume-slider");
    let brightness = element(&rt, "control-brightness-slider");
    assert_eq!(volume.rect[3], 48.0);
    assert_eq!(brightness.rect[3], 48.0);
    assert_gap(&media, &volume, 12.0);
    assert_gap(&volume, &brightness, 12.0);
    for key in [
        "control-volume-down",
        "control-volume-up",
        "control-brightness-down",
        "control-brightness-up",
    ] {
        assert!(
            rt.find(key).is_none(),
            "drag sliders hide step target {key}"
        );
    }
    let track = element(&rt, "control-volume-track");
    assert_eq!(track.role, "slider");
    assert_eq!(track.label.as_deref(), Some("Volume slider"));
    assert!((track.rect[2] - 328.0).abs() <= 0.6);
    let handle = element(&rt, "control-volume-handle");
    assert!(handle.border_color.is_none());
    assert_eq!((handle.rect[2], handle.rect[3]), (20.0, 20.0));
    assert_eq!(handle.fill, tokens::MATERIAL_PRIMARY);

    let strip = element(&rt, "control-status-strip");
    assert_eq!((strip.rect[3], strip.radius), (48.0, 0.0));
    assert_eq!(strip.fill, tokens::TRANSPARENT);
    assert_gap(&brightness, &strip, 12.0);
    let gear = element(&rt, "control-gear");
    assert_eq!((gear.rect[2], gear.rect[3]), (40.0, 40.0));
    assert_eq!(gear.label.as_deref(), Some("Settings: unavailable"));
    assert!(!gear.focusable);
    assert!((gear.rect[0] + gear.rect[2] - (strip.rect[0] + strip.rect[2])).abs() <= 0.6);
    assert!(
        gear.rect[0]
            >= element(&rt, "control-status-battery").rect[0]
                + element(&rt, "control-status-battery").rect[2]
    );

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
    assert!(radio_rx.try_recv().is_err());

    let mut state = themed(Theme::Material, tokens::ACCENT_CYAN);
    state.settings_available = true;
    let (shell_tx, shell_rx) = mpsc::channel();
    state.shell_tx = Some(shell_tx);
    let mut rt = open_control(state);
    let gear = element(&rt, "control-gear");
    assert_eq!(gear.label.as_deref(), Some("Settings"));
    assert!(gear.focusable);
    press(&mut rt, "control-gear");
    assert_eq!(shell_rx.try_recv(), Ok(ShellAction::OpenSettings));
}

#[test]
fn material_drag_sliders_disable_without_handles_or_focus() {
    let mut state = themed(Theme::Material, tokens::ACCENT_CYAN);
    state.tray.audio = AudioSnapshot::unavailable();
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
    press(&mut rt, "control-volume-track");
    press(&mut rt, "control-brightness-track");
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
fn nothing_stacked_uses_gap10_drag_sliders_and_nine_toggles() {
    let mut state = themed(Theme::Nthing, tokens::NOTHING_ACCENT);
    state.tray.radios.wifi = Some(true);
    state.tray.radios.bluetooth = Some(false);
    let (audio_tx, audio_rx) = mpsc::channel();
    state.tray.audio_tx = Some(audio_tx);
    let mut rt = open_stacked(state, PanelTokens::nothing());

    let wifi = element(&rt, "control-wifi");
    let bluetooth = element(&rt, "control-bluetooth");
    assert_eq!((wifi.rect[3], wifi.radius), (56.0, 16.0));
    assert_eq!((bluetooth.rect[3], bluetooth.radius), (56.0, 16.0));
    assert_eq!(wifi.fill, tokens::NOTHING_RAISED);
    assert!(
        (wifi.rect[2] - 169.0).abs() <= 0.6,
        "wifi {:?} bluetooth {:?}",
        wifi.rect,
        bluetooth.rect
    );
    assert!((bluetooth.rect[2] - wifi.rect[2]).abs() <= 0.6);
    assert!((bluetooth.rect[0] - (wifi.rect[0] + wifi.rect[2]) - 10.0).abs() <= 0.6);
    assert_eq!(
        text_element(&rt, "HomeNet").text_color,
        Some(tokens::NOTHING_TEXT)
    );
    assert_eq!(
        text_element(&rt, "Bluetooth").text_color,
        Some(tokens::NOTHING_TEXT_SECONDARY)
    );
    assert_eq!(
        text_element(&rt, "Connected").text_color,
        Some(tokens::NOTHING_TEXT_SECONDARY)
    );
    assert!(
        !rt.elements()
            .iter()
            .any(|element| element.radius == 18.0 && element.rect[2] == 36.0),
        "bare tiles paint no circle"
    );

    let strip = element(&rt, "control-status-strip");
    let media = element(&rt, "control-media");
    let volume = element(&rt, "control-volume-slider");
    let brightness = element(&rt, "control-brightness-slider");
    let toggles = element(&rt, "control-toggles");
    let status = element(&rt, "control-status");
    assert_eq!((strip.rect[3], strip.radius), (40.0, 16.0));
    assert_eq!((media.rect[3], media.radius), (64.0, 16.0));
    let art = element(&rt, "control-media-art");
    assert_eq!((art.rect[2], art.rect[3]), (40.0, 40.0));
    for key in [
        "control-media-prev",
        "control-media-play",
        "control-media-next",
    ] {
        let control = element(&rt, key);
        assert_eq!((control.rect[2], control.rect[3]), (32.0, 32.0));
    }
    assert_eq!(element(&rt, "control-media-progress").rect[3], 2.0);
    assert_eq!(volume.rect[3], 48.0);
    assert_eq!(brightness.rect[3], 48.0);
    assert_eq!(toggles.rect[3], 36.0);
    assert_eq!(status.rect[3], 32.0);
    assert_gap(&wifi, &strip, 10.0);
    assert_gap(&strip, &media, 10.0);
    assert_gap(&media, &volume, 10.0);
    assert_gap(&volume, &brightness, 10.0);
    assert_gap(&brightness, &toggles, 10.0);
    assert_gap(&toggles, &status, 10.0);
    assert!((status.rect[1] + status.rect[3] - (416.0 - 16.0)).abs() <= 0.6);
    assert_eq!(keyed(&rt, "control-toggle-").len(), 9);
    let gear = element(&rt, "control-gear");
    assert_eq!((gear.rect[2], gear.rect[3]), (28.0, 28.0));

    for key in [
        "control-volume-down",
        "control-volume-up",
        "control-brightness-down",
        "control-brightness-up",
    ] {
        assert!(rt.find(key).is_none());
    }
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
}

#[test]
fn haze_stacked_460_uses_step_sliders_and_teal_on_fill() {
    let mut state = themed(Theme::Haze, tokens::HAZE_ACCENT);
    state.tray.radios.wifi = Some(true);
    state.tray.radios.bluetooth = Some(false);
    let (radio_tx, radio_rx) = mpsc::channel();
    state.tray.radios_tx = Some(radio_tx);
    let mut rt = open_control(state);
    rt.frame(1.0);

    let panel = element(&rt, "island-panel-control");
    assert_eq!((panel.rect[2], panel.rect[3]), (380.0, 460.0));
    let wifi = element(&rt, "control-wifi");
    let bluetooth = element(&rt, "control-bluetooth");
    assert_eq!((wifi.rect[3], wifi.radius), (64.0, 16.0));
    assert_eq!(wifi.fill, tokens::HAZE_TEAL);
    assert_eq!(bluetooth.fill, tokens::HAZE_RAISED);
    assert!((wifi.rect[2] - 170.0).abs() <= 0.6);
    assert!((wifi.rect[0] - (panel.rect[0] + 16.0)).abs() <= 0.6);
    assert_eq!(
        text_element(&rt, "HomeNet").text_color,
        Some(tokens::TEXT_PRIMARY)
    );
    assert_eq!(
        text_element(&rt, "Connected").text_color,
        Some(tokens::TEXT_SECONDARY)
    );
    assert_eq!(
        text_element(&rt, "HomeNet")
            .text_style
            .expect("Haze tile title style")
            .size,
        13.0
    );

    let toggles = element(&rt, "control-toggles");
    assert_eq!(toggles.rect[3], 40.0);
    assert_eq!(keyed(&rt, "control-toggle-").len(), 9);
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
        "the on tile and the on toggle circle both use HAZE_TEAL"
    );

    let strip = element(&rt, "control-status-strip");
    let media = element(&rt, "control-media");
    assert_eq!((strip.rect[3], strip.radius), (40.0, 16.0));
    assert_eq!(strip.fill, tokens::HAZE_RAISED);
    assert_eq!((media.rect[3], media.radius), (72.0, 16.0));
    let art = element(&rt, "control-media-art");
    assert_eq!((art.rect[2], art.rect[3], art.radius), (48.0, 48.0, 8.0));
    let volume = element(&rt, "control-volume-slider");
    let brightness = element(&rt, "control-brightness-slider");
    assert_eq!(volume.rect[3], 68.0);
    assert_eq!(brightness.rect[3], 68.0);
    assert_gap(&wifi, &strip, 8.0);
    assert_gap(&strip, &media, 8.0);
    assert_gap(&media, &volume, 8.0);
    assert_gap(&volume, &brightness, 8.0);
    assert_gap(&brightness, &toggles, 8.0);
    let status = element(&rt, "control-status");
    assert_eq!(status.rect[3], 28.0);
    assert_gap(&toggles, &status, 8.0);
    let gear = element(&rt, "control-gear");
    assert_eq!((gear.rect[2], gear.rect[3]), (28.0, 28.0));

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
}

#[test]
fn step_and_drag_sliders_emit_commands_on_keyboard_and_drag() {
    // iOS uses Step sliders: Left/Right on the focused track still adjusts.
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

    // Dragging either Step track lands near the pointer and sends absolute values.
    for key in ["control-volume-track", "control-brightness-track"] {
        let track = element(&rt, key).rect;
        let y = track[1] + track[3] / 2.0;
        rt.pointer_down(track[0] + track[2] * 0.2, y);
        rt.frame(0.0);
        rt.pointer_move(track[0] + track[2] * 0.8, y);
        rt.frame(0.0);
        rt.pointer_up(track[0] + track[2] * 0.8, y);
        rt.frame(0.0);
        let mut sent = Vec::new();
        if key == "control-volume-track" {
            while let Ok(command) = audio_rx.try_recv() {
                if let AudioCommand::SetPercent(percent) = command {
                    sent.push(percent);
                }
            }
        } else {
            while let Ok(command) = bright_rx.try_recv() {
                if let BrightnessCommand::SetPercent(percent) = command {
                    sent.push(percent);
                }
            }
        }
        let last = sent
            .pop()
            .unwrap_or_else(|| panic!("{key} drag sent a command"));
        assert!(
            (70..=90).contains(&last),
            "{key} landed at {last}% ({sent:?})"
        );
    }

    // Material uses Drag sliders: the same pointer path sends absolute values.
    let mut state = themed(Theme::Material, tokens::ACCENT_CYAN);
    let (audio_tx, audio_rx) = mpsc::channel();
    let (bright_tx, bright_rx) = mpsc::channel();
    state.tray.audio_tx = Some(audio_tx);
    state.tray.brightness_tx = Some(bright_tx);
    let mut rt = open_control(state);
    for key in ["control-volume-track", "control-brightness-track"] {
        let track = element(&rt, key).rect;
        let y = track[1] + track[3] / 2.0;
        rt.pointer_down(track[0] + track[2] * 0.25, y);
        rt.frame(0.0);
        rt.pointer_move(track[0] + track[2] * 0.75, y);
        rt.frame(0.0);
        rt.pointer_up(track[0] + track[2] * 0.75, y);
        rt.frame(0.0);
        let mut sent = Vec::new();
        if key == "control-volume-track" {
            while let Ok(command) = audio_rx.try_recv() {
                if let AudioCommand::SetPercent(percent) = command {
                    sent.push(percent);
                }
            }
        } else {
            while let Ok(command) = bright_rx.try_recv() {
                if let BrightnessCommand::SetPercent(percent) = command {
                    sent.push(percent);
                }
            }
        }
        let last = sent
            .pop()
            .unwrap_or_else(|| panic!("{key} drag sent a command"));
        assert!(
            (65..=90).contains(&last),
            "{key} landed at {last}% ({sent:?})"
        );
    }
}

#[test]
fn unavailable_slider_tracks_take_no_drag_and_send_nothing() {
    let mut state = themed(Theme::Ios, tokens::ACCENT_CYAN);
    state.tray.audio = openotch_platform::audio::AudioSnapshot::unavailable();
    state.tray.brightness = openotch_platform::brightness::BrightnessSnapshot::unsupported();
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
