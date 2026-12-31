//! Shared parity Quick Settings geometry, token capabilities and sliders
//! across all four themes. Every command goes to a fake channel; no test runs
//! a real worker.

use std::sync::mpsc;

use openotch_platform::audio::AudioCommand;
use openotch_platform::brightness::{BrightnessCommand, BrightnessSnapshot};
use openotch_platform::power::PowerAction;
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
    let card = material.card.expect("Material selects the compact card");
    assert_eq!(card.width, tokens::M3E_CONTROL_WIDTH);
    assert_eq!(card.width, 360.0);
    assert!(card.max_height <= 420.0);
    assert_eq!(card.radius, 28.0);
    assert_eq!(card.float_margin, 12.0);
    assert_eq!(card.padding, 14.0);
    assert_eq!(card.gap, 10.0);
    assert_eq!(card.pill_h, 56.0);
    assert_eq!(card.pill_radius, 18.0);
    assert_eq!(card.chip_size, 34.0);
    assert_eq!(card.slider_h, 44.0);
    assert_eq!(card.slider_radius, 22.0);
    assert_eq!(card.tile_h, 72.0);
    assert_eq!(card.tile_radius, 18.0);
    assert_eq!(card.tile_columns, 4);
    assert_eq!(card.tile_rows, 2);
    assert_eq!(card.media_h, 56.0);
    assert_eq!(card.media_art, 34.0);
    assert_eq!(card.footer_target, 28.0);
    assert_eq!(card.surface, tokens::M3E_CONTROL_GLASS);
    assert_eq!(card.rim, tokens::M3E_CONTROL_RIM);
    assert_eq!(card.rim_width, 1.0);
    assert_eq!(card.track, tokens::M3E_CONTROL_TRACK);
    assert_eq!(ios.card, None);
    assert_eq!(PanelTokens::nothing().quick.card, None);
    assert_eq!(PanelTokens::haze(tokens::HAZE_ACCENT).quick.card, None);

    let nothing = PanelTokens::nothing().quick;
    assert_eq!(nothing.tile_gap, tokens::NOTHING_QS_GAP);
    assert_eq!(nothing.row_gap, 10.0);
    assert_eq!(nothing.slider_style, SliderStyle::Drag);
    assert_eq!(nothing.slider_fill, tokens::NOTHING_TEXT);
    assert_eq!(nothing.slider_ink_on, tokens::NOTHING_BODY);
    assert_eq!(nothing.slider_ink_off, tokens::NOTHING_TEXT);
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
    assert_eq!((panel[2], panel[3]), (380.0, 476.0));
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
    assert_eq!(strip.fill, openotch_ui::ios_tokens::IOS_RAISED_FILL);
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
fn material_compact_card_is_360_wide_with_2x2_connectivity_pills() {
    let mut state = themed(Theme::Material, tokens::ACCENT_CYAN);
    state.tray.radios.wifi = Some(true);
    state.tray.radios.bluetooth = Some(false);
    let frame = super::islands::frame(&state);
    let rt = open_control(state);
    let card = PanelTokens::material()
        .quick
        .card
        .expect("Material selects the compact card");
    let panel = element(&rt, "island-panel-control");
    assert_eq!(panel.rect[2], card.width);
    assert!(panel.rect[2] <= 360.0);
    assert_eq!(panel.radius, card.radius);
    assert_eq!(panel.radius, 28.0);
    assert_eq!(panel.fill, card.surface);
    assert_eq!(panel.border_color, Some(card.rim));
    assert!(
        (panel.rect[1] + panel.rect[3] - (frame.right.y - card.float_margin)).abs() <= 0.5,
        "the compact card floats 12 pt above the tray island: {panel:?} vs {:?}",
        frame.right
    );
    assert_eq!(
        panel.rect[3], 460.0,
        "the idle compact card fits the 468 pt room without scrolling"
    );
    assert!(element(&rt, "control-body").scroll_axes[1]);

    let wifi = element(&rt, "control-wifi");
    let bluetooth = element(&rt, "control-bluetooth");
    let sound = element(&rt, "control-sound");
    let power = element(&rt, "control-power-mode");
    for pill in [&wifi, &bluetooth, &sound, &power] {
        assert_eq!(pill.rect[3], card.pill_h, "pill height");
        assert_eq!(pill.rect[3], 56.0, "pill height");
        assert_eq!(pill.radius, card.pill_radius, "pill radius");
        assert_eq!(pill.radius, 18.0, "pill radius");
    }
    let content_width = card.width - card.padding * 2.0;
    let pill_width = (content_width - card.pill_gap) / 2.0;
    assert!((wifi.rect[2] - pill_width).abs() <= 0.5);
    assert!((bluetooth.rect[2] - pill_width).abs() <= 0.5);
    assert!((sound.rect[2] - pill_width).abs() <= 0.5);
    assert!((power.rect[2] - pill_width).abs() <= 0.5);
    assert!((bluetooth.rect[0] - (wifi.rect[0] + wifi.rect[2]) - card.pill_gap).abs() <= 0.5);
    assert!((power.rect[0] - (sound.rect[0] + sound.rect[2]) - card.pill_gap).abs() <= 0.5);
    assert!((sound.rect[1] - (wifi.rect[1] + wifi.rect[3]) - card.pill_gap).abs() <= 0.5);
    assert!((power.rect[1] - sound.rect[1]).abs() <= 0.5);
    assert!((wifi.rect[1] - bluetooth.rect[1]).abs() <= 0.5);
    assert!(
        bluetooth.rect[0] >= wifi.rect[0] + wifi.rect[2],
        "row cells never overlap"
    );
    assert!(power.rect[0] >= sound.rect[0] + sound.rect[2]);
    assert!(sound.rect[1] >= wifi.rect[1] + wifi.rect[3]);
    assert!((wifi.rect[0] - (panel.rect[0] + card.padding)).abs() <= 0.5);
    assert!((sound.rect[1] - (panel.rect[1] + card.padding + 56.0 + 10.0)).abs() <= 0.5);
    assert_eq!(wifi.fill, card.container_high, "an on Wi-Fi pill is lifted");
    assert_eq!(
        bluetooth.fill, card.container,
        "an off Bluetooth pill rests"
    );
    assert_eq!(sound.fill, card.container_high, "unmuted sound is lifted");
    assert_eq!(sound.role, "button");
    assert!(sound.focusable);
    assert_eq!(power.role, "status");
    assert!(!power.focusable, "the battery readout is read-only");

    let title = text_element(&rt, "Wi-Fi")
        .text_style
        .expect("pill title style");
    assert_eq!((title.size, title.weight), (14.0, 600.0));
    let subtitle = text_element(&rt, "HomeNet")
        .text_style
        .expect("pill subtitle style");
    assert_eq!((subtitle.size, subtitle.weight), (12.0, 500.0));
    assert_eq!(
        text_element(&rt, "HomeNet").text_color,
        Some(card.text_muted)
    );
    let chip = element(&rt, "control-wifi-icon");
    assert_eq!((chip.rect[2], chip.rect[3]), (34.0, 34.0));
    assert_eq!(chip.radius, 17.0);
    let chevron = element(&rt, "control-wifi-chevron");
    assert_eq!((chevron.rect[2], chevron.rect[3]), (14.0, 14.0));
    let bluetooth_chevron = element(&rt, "control-bluetooth-chevron");
    assert_eq!(
        (bluetooth_chevron.rect[2], bluetooth_chevron.rect[3]),
        (14.0, 14.0)
    );
    assert_eq!(
        element(&rt, "control-wifi").label.as_deref(),
        Some("Wi-Fi: HomeNet, connected")
    );
    assert_eq!(
        text_element(&rt, "Speakers").text_color,
        Some(card.text_muted),
        "the sound subtitle names the real output"
    );
}

#[test]
fn material_compact_sliders_are_44_tall_full_width_pills() {
    let mut state = themed(Theme::Material, tokens::ACCENT_CYAN);
    let (audio_tx, audio_rx) = mpsc::channel();
    let (bright_tx, bright_rx) = mpsc::channel();
    state.tray.audio_tx = Some(audio_tx);
    state.tray.brightness_tx = Some(bright_tx);
    let mut rt = open_control(state);
    let card = PanelTokens::material()
        .quick
        .card
        .expect("Material selects the compact card");
    let panel = element(&rt, "island-panel-control").rect;
    let wifi = element(&rt, "control-wifi").rect;
    let volume = element(&rt, "control-volume-slider");
    let brightness = element(&rt, "control-brightness-slider");
    let content_width = card.width - card.padding * 2.0;
    for slider in [&volume, &brightness] {
        assert_eq!(slider.rect[3], 44.0);
        assert_eq!(slider.radius, 22.0);
        assert!((slider.rect[2] - content_width).abs() <= 0.5);
        assert!((slider.rect[0] - (panel[0] + card.padding)).abs() <= 0.5);
    }
    assert!(
        (volume.rect[1] - (wifi[1] + 56.0 + 10.0 + 56.0 + 10.0)).abs() <= 0.5,
        "sliders start one gap below the 2x2 pill block"
    );
    assert!((brightness.rect[1] - (volume.rect[1] + 44.0) - 10.0).abs() <= 0.5);
    assert!(!has_text(&rt, "Volume"), "no separate slider label line");
    assert!(!has_text(&rt, "62%"), "no separate percent line");

    let track = element(&rt, "control-volume-track");
    assert_eq!(track.role, "slider");
    let expected_track = card.width - card.padding * 2.0;
    assert!((track.rect[2] - expected_track).abs() <= 0.5);
    assert_eq!(track.rect[3], 44.0, "the track is the 44 pt pill itself");
    let fill = element(&rt, "control-volume-fill");
    assert_eq!(fill.rect[3], 44.0);
    assert_eq!(fill.fill, card.accent);
    assert!(
        (fill.rect[2] - (0.62 * expected_track).max(44.0)).abs() <= 0.6,
        "the accent fill grows from the left to 62% with a capsule floor: {:?}",
        fill.rect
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
fn material_compact_tiles_are_two_by_four_inside_the_card() {
    let mut state = themed(Theme::Material, tokens::ACCENT_CYAN);
    state.tray.audio.muted = true;
    let rt = open_control(state);
    let card = PanelTokens::material()
        .quick
        .card
        .expect("Material selects the compact card");
    let panel = element(&rt, "island-panel-control").rect;
    let keys = [
        "control-airplane",
        "control-night-light",
        "control-cast",
        "control-accessibility",
        "control-mute",
        "control-lock-tile",
        "control-task-manager",
        "control-show-desktop",
    ];
    let content_width = card.width - card.padding * 2.0;
    let tile_width = (content_width - 3.0 * card.tile_gap) / 4.0;
    let first = element(&rt, keys[0]).rect;
    let brightness = element(&rt, "control-brightness-slider").rect;
    assert!(
        (first[1] - (brightness[1] + brightness[3] + 10.0)).abs() <= 0.6,
        "the tile grid starts one block gap below the slider block"
    );
    for (index, key) in keys.iter().enumerate() {
        let tile = element(&rt, key);
        assert_eq!(tile.rect[3], 72.0, "{key} height");
        assert!((tile.rect[2] - tile_width).abs() <= 0.6, "{key} width");
        assert_eq!(tile.radius, 18.0, "{key} radius");
        let expected_x = first[0] + (index % 4) as f32 * (tile_width + 10.0);
        let expected_y = first[1] + (index / 4) as f32 * (72.0 + 10.0);
        assert!((tile.rect[0] - expected_x).abs() <= 0.6, "{key} x");
        assert!((tile.rect[1] - expected_y).abs() <= 0.6, "{key} y");
        assert!(tile.rect[0] >= panel[0] + card.padding - 0.5, "{key} left");
        assert!(
            tile.rect[0] + tile.rect[2] <= panel[0] + panel[2] - card.padding + 0.5,
            "{key} right"
        );
        if *key == "control-lock-tile" {
            assert!(!tile.focusable, "Lock is disabled without a power worker");
        } else {
            assert!(tile.focusable, "{key} is a working real tile");
            assert!(tile.label.is_some(), "{key} has an accessible label");
        }
    }
    assert_eq!(
        element(&rt, "control-mute").fill,
        card.accent,
        "a muted Mute tile uses the saturated accent"
    );
    assert_eq!(text_element(&rt, "Mute").text_color, Some(card.on_accent));
    assert_eq!(
        element(&rt, "control-airplane").fill,
        card.container,
        "a rest tile is the tonal container"
    );
    assert!(keyed(&rt, "control-toggle-").is_empty());
}

#[test]
fn material_compact_media_row_is_conditional_and_footer_is_present() {
    let idle = themed(Theme::Material, tokens::ACCENT_CYAN);
    let rt = open_control(idle);
    assert!(
        rt.find("control-media").is_none(),
        "idle removes the empty Nothing playing block"
    );
    assert!(!has_text(&rt, "Nothing playing"));
    let footer = element(&rt, "control-footer");
    assert_eq!(footer.rect[3], 28.0);
    let readout = element(&rt, "control-status-battery");
    assert_eq!(readout.role, "group");
    assert_eq!(readout.label.as_deref(), Some("Battery: 87% - Plugged in"));
    assert!(has_text(&rt, "87% - Plugged in"));
    let footer_text = rt
        .elements()
        .into_iter()
        .find(|element| {
            element.text.as_deref() == Some("87% - Plugged in")
                && element
                    .text_style
                    .as_ref()
                    .is_some_and(|style| (style.size, style.weight) == (11.5, 500.0))
        })
        .expect("footer battery text uses the 11.5 muted type");
    assert!(!footer_text.text_cut, "the footer battery text is not cut");
    let lock = element(&rt, "control-lock");
    let gear = element(&rt, "control-gear");
    let power = element(&rt, "control-power");
    for icon in [&lock, &gear, &power] {
        assert_eq!((icon.rect[2], icon.rect[3]), (28.0, 28.0));
    }
    assert!(!lock.focusable, "no power worker disables Lock");
    assert!(!gear.focusable, "no settings opener disables Settings");
    assert!(power.focusable, "the power menu target is always reachable");

    let mut playing = themed(Theme::Material, tokens::ACCENT_CYAN);
    playing
        .tray
        .apply_media(super::model::BarTray::fixture_media_with_art());
    let rt = open_control(playing);
    let media = element(&rt, "control-media");
    assert_eq!(media.rect[3], 56.0);
    assert_eq!(media.radius, 18.0);
    assert_eq!(media.role, "group");
    assert_eq!(media.label.as_deref(), Some("Now playing"));
    let last_tile = element(&rt, "control-show-desktop").rect;
    assert!(
        (media.rect[1] - (last_tile[1] + last_tile[3]) - 10.0).abs() <= 0.6,
        "the media pill follows the tile grid"
    );
    let art = element(&rt, "control-media-art");
    assert_eq!((art.rect[2], art.rect[3]), (34.0, 34.0));
    assert!(has_text(&rt, "Headless Fixture"));
    assert!(has_text(&rt, "Openotch Scene"));
    for key in ["control-media-play", "control-media-next"] {
        let control = element(&rt, key);
        assert_eq!((control.rect[2], control.rect[3]), (32.0, 32.0));
        assert!(control.focusable, "{key}");
    }
    assert!(
        rt.find("control-media-prev").is_none(),
        "the compact media pill keeps play/pause and next only"
    );
    assert!(rt.find("control-media-progress").is_none());
}

#[test]
fn material_compact_footer_actions_and_ios_branch_stay_independent() {
    let mut state = themed(Theme::Material, tokens::ACCENT_CYAN);
    state.settings_available = true;
    let (shell_tx, shell_rx) = mpsc::channel();
    let (power_tx, power_rx) = mpsc::channel();
    state.shell_tx = Some(shell_tx);
    state.tray.power_tx = Some(power_tx);
    let mut rt = open_control(state);
    assert!(element(&rt, "control-lock").focusable);
    activate(&mut rt, "control-lock");
    assert_eq!(power_rx.try_recv(), Ok(PowerAction::Lock));
    assert!(element(&rt, "control-gear").focusable);
    activate(&mut rt, "control-gear");
    assert_eq!(shell_rx.try_recv(), Ok(ShellAction::WindowsSettings));

    let mut state = themed(Theme::Material, tokens::ACCENT_CYAN);
    state.settings_available = true;
    let mut rt = open_control(state);
    press(&mut rt, "control-power");
    assert!(matches!(
        rt.state.power_menu,
        super::power_menu::PowerMenuState::Open { .. }
    ));
    assert!(rt.find("island-power-menu").is_some());
    send_key(&mut rt, Key::Escape);
    assert!(matches!(
        rt.state.power_menu,
        super::power_menu::PowerMenuState::Closed
    ));

    let ios = open_control(islands());
    assert!(PanelTokens::ios().quick.card.is_none());
    assert_eq!(element(&ios, "control-wifi").rect[3], 64.0);
    assert_eq!(element(&ios, "control-wifi").radius, 16.0);
    assert!(ios.find("control-status-strip").is_some());
    assert!(ios.find("control-sound").is_none());
    assert!(ios.find("control-mute").is_none());
    assert!(ios.find("control-power-mode").is_none());
    assert_eq!(
        element(&ios, "island-panel-control").fill,
        openotch_ui::ios_tokens::IOS_GLASS_FALLBACK
    );
}

#[test]
fn material_compact_disabled_controls_and_unavailable_states_are_honest() {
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
    let card = PanelTokens::material()
        .quick
        .card
        .expect("Material selects the compact card");
    for key in ["control-wifi", "control-bluetooth", "control-sound"] {
        let pill = element(&rt, key);
        assert_eq!(pill.fill, card.container);
        assert!(!pill.focusable, "{key}");
        assert!(
            pill.label
                .as_deref()
                .is_some_and(|label| label.ends_with("unavailable")),
            "{key}: {:?}",
            pill.label
        );
    }
    assert_eq!(
        text_element(&rt, "Wi-Fi").text_color,
        Some(card.text_disabled)
    );
    assert!(!element(&rt, "control-airplane").focusable);
    assert!(!element(&rt, "control-volume-track").focusable);
    assert!(!element(&rt, "control-brightness-track").focusable);
    assert!(rt.find("control-volume-fill").is_none());
    assert!(rt.find("control-brightness-fill").is_none());
    assert!(rt.find("control-media").is_none());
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
    assert_eq!(shell_rx.try_recv(), Ok(ShellAction::WindowsSettings));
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
    assert_eq!((track.rect[3], track.radius), (48.0, 16.0));
    assert_eq!(track.fill, tokens::NOTHING_TRACK);
    let fill = element(&rt, "control-volume-fill");
    assert_eq!(fill.fill, tokens::NOTHING_TEXT);
    assert_eq!(fill.rect[3], 48.0);
    assert!(
        (fill.rect[2] - (0.62_f32 * 348.0).max(48.0)).abs() <= 0.6,
        "Nothing fills white from the left: {:?}",
        fill.rect
    );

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
    let accent = rt.state.tokens().bar().accent;

    let panel = element(&rt, "island-panel-control");
    assert_eq!((panel.rect[2], panel.rect[3]), (380.0, 476.0));
    let wifi = element(&rt, "control-wifi");
    let bluetooth = element(&rt, "control-bluetooth");
    assert_eq!(
        (wifi.rect[3], wifi.radius),
        (64.0, openotch_ui::haze_tokens::TILE_RADIUS)
    );
    assert_eq!(wifi.fill, accent);
    assert_eq!(bluetooth.fill, openotch_ui::haze_tokens::GLASS_TILE);
    assert!((wifi.rect[2] - 170.0).abs() <= 0.6);
    assert!((wifi.rect[0] - (panel.rect[0] + 16.0)).abs() <= 0.6);
    assert_eq!(
        text_element(&rt, "Wi-Fi").text_color,
        Some(openotch_ui::tokens::PILL_INK),
        "the on tile uses dark ink on the bright cyan fill"
    );
    assert_eq!(
        text_element(&rt, "HomeNet").text_color,
        Some(openotch_ui::tokens::PILL_INK.alpha(0.75)),
        "the connected SSID is the muted on-tile subtitle"
    );
    assert_eq!(
        text_element(&rt, "Wi-Fi")
            .text_style
            .expect("Haze tile title style")
            .size,
        13.0
    );
    assert!(keyed(&rt, "control-toggle-").is_empty());
    let accent_fills = rt
        .elements()
        .iter()
        .filter(|element| {
            element.fill == accent
                && element.rect[1] >= panel.rect[1]
                && element.rect[1] + element.rect[3] <= panel.rect[1] + panel.rect[3]
        })
        .count();
    assert!(
        accent_fills >= 1,
        "the on tile paints the bright cyan accent"
    );

    let last_row = element(&rt, "control-accessibility");
    let strip = element(&rt, "control-status-strip");
    let media = element(&rt, "control-media");
    assert_eq!(
        (strip.rect[3], strip.radius),
        (40.0, openotch_ui::haze_tokens::ROW_RADIUS)
    );
    assert_eq!(strip.fill, openotch_ui::haze_tokens::GLASS_CARD);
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
    assert_eq!((track.rect[3], track.radius), (54.0, 14.0));
    assert_eq!(track.fill, tokens::HAZE_TRACK);
    let fill = element(&rt, "control-volume-fill");
    assert_eq!(fill.fill, tokens::HAZE_ACCENT);
    assert_eq!(fill.rect[3], 54.0);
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
    assert_eq!(wifi.fill, openotch_ui::haze_tokens::GLASS_CARD);
    assert!(rt.find("control-volume-fill").is_none());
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

#[test]
fn haze_control_frame_uses_one_flush_glass_sheet_with_fixture_blur_and_native_material() {
    let mut fixture = themed(Theme::Haze, tokens::HAZE_ACCENT);
    fixture.set_fixture_wallpaper(crate::glass::FIXTURE_GLASS_BLUR);
    let rt = open_control(fixture);
    let panel = element(&rt, "island-panel-control");
    assert_eq!(
        panel.fill,
        openotch_ui::rune::Color::TRANSPARENT,
        "the shared shell paints no second surface around the QS frame"
    );
    let glass = element(&rt, "control-haze-glass");
    assert_eq!(
        glass.fill,
        openotch_ui::haze_tokens::HAZE_GLASS_FALLBACK,
        "the fixture keeps the dense fallback tint"
    );
    assert_eq!(
        glass.rect, panel.rect,
        "the one QS glass sheet fills the panel silhouette flush"
    );
    assert!(
        (glass.backdrop_blur - crate::glass::FIXTURE_GLASS_BLUR).abs() < 0.01,
        "the fixture blur reaches the quick-settings glass"
    );
    assert!(rt.find("fixture-wallpaper").is_some());

    let mut rt = open_control(themed(Theme::Haze, tokens::HAZE_ACCENT));
    let glass = element(&rt, "control-haze-glass");
    assert_eq!(glass.fill, openotch_ui::haze_tokens::HAZE_GLASS_FALLBACK);
    assert_eq!(glass.backdrop_blur, 0.0);
    assert!(rt.system_materials().is_empty());

    rt.set_window_backdrop_supported(openotch_ui::rune::WindowBackdrop::Acrylic, true);
    rt.frame(2.0);
    let glass = element(&rt, "control-haze-glass");
    assert_eq!(
        glass.fill,
        openotch_ui::haze_tokens::HAZE_GLASS_FALLBACK,
        "Haze quick settings keeps the authored translucent fill natively"
    );
    assert!(glass.fill.a < 1.0);
    assert_eq!(
        glass.radius,
        openotch_ui::tokens::HAZE_PANEL_RADIUS,
        "the one QS glass sheet keeps its rounded corners"
    );
    assert!(
        rt.system_materials().is_empty(),
        "Haze quick settings requests no host Glass material"
    );
}
