//! Slider maths and the Controls tab's runtime layout checks.

use crate::audio::AudioState;
use crate::notch::{NotchState, PanelTab, Visibility, view};
use openotch_platform::brightness::BrightnessSnapshot;
use openotch_platform::radios::RadioSnapshot;
use openotch_ui::ios_tokens;
use openotch_ui::rune::{Env, Runtime};
use openotch_ui::theme::Theme;
use openotch_ui::tokens;

use super::controls::{percent_from_slider, slab_glyph_ink, slab_ink, slab_step_ink};

fn controls_runtime(state: NotchState) -> Runtime<NotchState> {
    let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
    Runtime::new(state, view, viewport, Env::new(true, 1.0))
}

fn element(rt: &Runtime<NotchState>, key: &str) -> openotch_ui::rune::ElementInfo {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing {key}"))
}

#[test]
fn slider_percent_maps_the_track_from_bottom_to_top() {
    assert_eq!(percent_from_slider(0.0, 52.0), 100, "the top is full");
    assert_eq!(percent_from_slider(52.0, 52.0), 0, "the bottom is empty");
    assert_eq!(percent_from_slider(26.0, 52.0), 50, "the middle is half");
    assert_eq!(
        percent_from_slider(10.4, 52.0),
        80,
        "a drag at one fifth from the top is 80%"
    );
    assert_eq!(
        percent_from_slider(-5.0, 52.0),
        100,
        "above the track clamps"
    );
    assert_eq!(percent_from_slider(60.0, 52.0), 0, "below the track clamps");
    assert_eq!(percent_from_slider(10.0, 0.0), 0, "a zero height is inert");
}

#[test]
fn controls_exposes_the_quick_settings_keys() {
    let mut rt = controls_runtime(NotchState {
        visibility: Visibility::Open,
        panel: PanelTab::Controls,
        ..Default::default()
    });
    rt.frame(0.0);
    for key in [
        "audio-volume",
        "audio-state",
        "brightness-note",
        "qs-wifi",
        "qs-bluetooth",
        "qs-nightlight",
        "qs-focus",
        "qs-mute",
        "qs-battery",
        "qs-power-battery",
        "qs-power-balanced",
        "qs-power-performance",
    ] {
        assert!(
            rt.find(key).is_some(),
            "the Controls tab must contain {key}"
        );
    }
    for key in ["vol-down", "vol-up"] {
        assert!(
            rt.find(key).is_none(),
            "the Controls tab must no longer draw {key}"
        );
    }
}

#[test]
fn controls_layout_meets_the_panel_targets() {
    let mut rt = controls_runtime(NotchState {
        visibility: Visibility::Open,
        panel: PanelTab::Controls,
        brightness: BrightnessSnapshot {
            percent: Some(80),
            supported: true,
            reason: None,
        },
        ..Default::default()
    });
    rt.frame(0.0);

    let brightness = element(&rt, "brightness-slider");
    assert!(
        (brightness.rect[2] - tokens::CONTROL_SLAB_WIDTH).abs() < 0.6,
        "brightness slab width {}, want {}",
        brightness.rect[2],
        tokens::CONTROL_SLAB_WIDTH
    );
    assert!(
        brightness.rect[3] >= 128.0,
        "brightness slab height {} must reach the tall 140 pt band",
        brightness.rect[3]
    );

    let volume = element(&rt, "volume-slab");
    assert!(
        (volume.rect[2] - tokens::CONTROL_SLAB_WIDTH).abs() < 0.6,
        "volume slab width {}, want {}",
        volume.rect[2],
        tokens::CONTROL_SLAB_WIDTH
    );
    assert!(
        volume.rect[3] >= 128.0,
        "volume slab height {} must reach the tall 140 pt band",
        volume.rect[3]
    );

    // The three-column grid fills whatever the two slim slabs leave: one content
    // width, less two slabs and the two panel gaps, less the grid's own two gaps.
    let grid_width = tokens::PANEL_WIDTH
        - 2.0 * tokens::PANEL_PADDING
        - 2.0 * tokens::CONTROL_SLAB_WIDTH
        - 2.0 * tokens::PANEL_GAP;
    let tile_width = (grid_width - 2.0 * tokens::PANEL_GAP) / 3.0;
    for key in [
        "qs-wifi",
        "qs-bluetooth",
        "qs-nightlight",
        "qs-focus",
        "mute-toggle",
        "qs-battery",
    ] {
        let tile = element(&rt, key);
        assert!(tile.rect[2] >= 32.0, "{key} width {}", tile.rect[2]);
        assert!(tile.rect[3] >= 32.0, "{key} height {}", tile.rect[3]);
        assert!(
            (tile.rect[2] - tile_width).abs() < 0.6,
            "{key} width {} must fill the {tile_width} pt grid cell",
            tile.rect[2]
        );
    }

    for key in [
        "qs-power-battery",
        "qs-power-balanced",
        "qs-power-performance",
    ] {
        let segment = element(&rt, key);
        assert!(segment.rect[2] >= 32.0, "{key} width {}", segment.rect[2]);
        assert!(
            (segment.rect[3] - tokens::POWER_SEGMENT_HEIGHT).abs() < 0.6,
            "{key} height {}, want {}",
            segment.rect[3],
            tokens::POWER_SEGMENT_HEIGHT
        );
    }

    let footer = element(&rt, "controls-powermode");
    let content_width = tokens::PANEL_WIDTH - 2.0 * tokens::PANEL_PADDING;
    assert!(
        (footer.rect[2] - (content_width - 2.0 * tokens::POWER_TRAY_INSET)).abs() < 0.6,
        "power tray width {} must be the {content_width} pt content less {} pt each side",
        footer.rect[2],
        tokens::POWER_TRAY_INSET
    );
    let battery_tile = element(&rt, "qs-battery");
    let gap = footer.rect[1] - (battery_tile.rect[1] + battery_tile.rect[3]);
    assert!(
        (gap - tokens::PANEL_GAP).abs() < 0.6,
        "the power tray sits {gap} pt under the tiles, want {}",
        tokens::PANEL_GAP
    );
}

#[test]
fn material_radios_keep_a_dark_pill_and_fill_only_the_icon_circle() {
    let state = NotchState {
        visibility: Visibility::Open,
        theme: Theme::Material,
        panel: PanelTab::Controls,
        radios: RadioSnapshot {
            wifi: Some(true),
            bluetooth: Some(false),
            reason: None,
        },
        ..Default::default()
    };
    let palette = state.palette();
    let mut rt = controls_runtime(state);
    rt.frame(0.0);

    let wifi = element(&rt, "qs-wifi");
    let bluetooth = element(&rt, "qs-bluetooth");
    assert_eq!(
        wifi.fill, palette.raised,
        "the on pill stays the dark container"
    );
    assert_eq!(
        bluetooth.fill, palette.raised,
        "the off pill stays the dark container"
    );
    assert_ne!(wifi.fill, palette.accent, "never a whole-pill accent fill");
    assert_ne!(bluetooth.fill, palette.accent);

    let wifi_circle = element(&rt, "controls-wifi");
    assert_eq!(
        wifi_circle.fill, palette.accent,
        "the on circle is the primary fill"
    );
    let bluetooth_circle = element(&rt, "controls-bluetooth");
    assert_eq!(
        bluetooth_circle.fill,
        tokens::MATERIAL_CONTAINER_LOW,
        "the off circle is the low container, not the accent"
    );
    assert!(
        (wifi_circle.rect[2] - tokens::MATERIAL_ICON_CIRCLE).abs() < 0.1
            && (wifi_circle.rect[3] - tokens::MATERIAL_ICON_CIRCLE).abs() < 0.1,
        "the icon circle is 44 x 44 pt, got {:?}",
        wifi_circle.rect
    );
}

#[test]
fn material_capsule_values_use_light_ink_over_the_track() {
    let state = NotchState {
        visibility: Visibility::Open,
        theme: Theme::Material,
        panel: PanelTab::Controls,
        audio: AudioState {
            volume_percent: 52,
            muted: false,
            available: true,
            has_sample: true,
        },
        brightness: BrightnessSnapshot {
            percent: Some(80),
            supported: true,
            reason: None,
        },
        ..Default::default()
    };
    let light = state.palette().outline;
    let mut rt = controls_runtime(state);
    rt.frame(0.0);

    assert_eq!(
        element(&rt, "brightness-value").text_color,
        Some(light),
        "the brightness value reads light ink over the dark track"
    );
    assert_eq!(
        element(&rt, "audio-volume").text_color,
        Some(light),
        "the volume value reads light ink over the dark track"
    );
}

#[test]
fn slab_value_ink_flips_only_at_a_full_fill() {
    assert_eq!(slab_ink(1.0), tokens::PILL_INK);
    assert_eq!(slab_ink(0.67), tokens::TEXT_PRIMARY);
    assert_eq!(slab_ink(f32::NAN), tokens::TEXT_PRIMARY);
    assert_eq!(slab_glyph_ink(0.67), tokens::PILL_INK);
    assert_eq!(slab_glyph_ink(0.0), tokens::TEXT_PRIMARY);
    assert_eq!(slab_glyph_ink(f32::NAN), tokens::TEXT_PRIMARY);
    assert_eq!(slab_step_ink(0.67), tokens::PILL_INK);
    assert_eq!(slab_step_ink(0.0), tokens::TEXT_PRIMARY);
    assert_eq!(slab_step_ink(f32::NAN), tokens::TEXT_PRIMARY);
}

#[test]
fn ios_slab_is_translucent_glass_at_full_fill() {
    let mut rt = controls_runtime(NotchState {
        visibility: Visibility::Open,
        panel: PanelTab::Controls,
        audio: AudioState {
            volume_percent: 100,
            muted: false,
            available: true,
            has_sample: true,
        },
        brightness: BrightnessSnapshot {
            percent: Some(100),
            supported: true,
            reason: None,
        },
        ..Default::default()
    });
    rt.frame(0.0);

    for (slab_key, fill_key) in [
        ("brightness-slider", "brightness-fill"),
        ("volume-slab", "volume-fill"),
    ] {
        let slab = element(&rt, slab_key);
        let fill = element(&rt, fill_key);
        assert_eq!(
            slab.fill,
            ios_tokens::IOS_SLAB_TRACK,
            "{slab_key} track is the translucent glass track"
        );
        assert!(
            slab.fill.a < 0.2,
            "{slab_key} track stays translucent, got {}",
            slab.fill.a
        );
        assert_eq!(
            slab.border_color,
            Some(ios_tokens::IOS_SLAB_RIM_TOP),
            "{slab_key} carries the glass rim gradient"
        );
        assert_eq!(
            fill.fill,
            ios_tokens::IOS_SLAB_FILL,
            "{fill_key} is the translucent white glass fill"
        );
        assert!(
            (0.55..=0.70).contains(&fill.fill.a),
            "{fill_key} alpha {} must stay in the 55-70% glass band, never a solid blob",
            fill.fill.a
        );
        assert!(
            (fill.rect[3] - slab.rect[3]).abs() < 1.5,
            "{fill_key} fills the slab at 100%: {} of {}",
            fill.rect[3],
            slab.rect[3]
        );
        assert_eq!(
            element(&rt, "brightness-value").text_color,
            Some(tokens::PILL_INK),
            "a full slab keeps its value legible with dark ink"
        );
    }

    assert_eq!(
        element(&rt, "qs-wifi").fill,
        ios_tokens::IOS_CARD_FILL,
        "quick tiles are translucent white glass washes, not grey opaque fills"
    );
    assert_eq!(
        element(&rt, "controls-powermode").fill,
        ios_tokens::IOS_TRACK_FILL,
        "the power tray is the translucent segmented track"
    );
    let balanced = element(&rt, "qs-power-balanced");
    assert_eq!(balanced.fill, ios_tokens::IOS_SLAB_FILL);
    assert!(
        balanced.fill.a < 1.0,
        "the selected power segment is translucent, not solid bone"
    );
    const {
        assert!(
            ios_tokens::IOS_SLAB_FILL_ALPHA - ios_tokens::IOS_SLAB_TRACK_ALPHA >= 0.50,
            "the slab fill stays clearly brighter than the dark glass track"
        );
        assert!(
            ios_tokens::IOS_SLAB_FILL_ALPHA - ios_tokens::IOS_CARD_ALPHA >= 0.50,
            "a filled slab out-reads the white card washes on the darker glass"
        );
        assert!(
            ios_tokens::IOS_GLASS_FALLBACK.a > 0.70,
            "the iOS sheet behind the slabs is dense dark glass"
        );
    }
}

#[test]
fn slab_fills_match_their_percentages() {
    let mut rt = controls_runtime(NotchState {
        visibility: Visibility::Open,
        panel: PanelTab::Controls,
        audio: AudioState {
            volume_percent: 67,
            muted: false,
            available: true,
            has_sample: true,
        },
        brightness: BrightnessSnapshot {
            percent: Some(80),
            supported: true,
            reason: None,
        },
        ..Default::default()
    });
    rt.frame(0.0);

    let volume_slab = element(&rt, "volume-slab");
    let volume_fill = element(&rt, "volume-fill");
    assert!(
        (volume_fill.rect[3] - volume_slab.rect[3] * 0.67).abs() < 1.5,
        "volume fill {} of slab {} is not 67%",
        volume_fill.rect[3],
        volume_slab.rect[3]
    );

    let brightness_slab = element(&rt, "brightness-slider");
    let brightness_fill = element(&rt, "brightness-fill");
    assert!(
        (brightness_fill.rect[3] - brightness_slab.rect[3] * 0.80).abs() < 1.5,
        "brightness fill {} of slab {} is not 80%",
        brightness_fill.rect[3],
        brightness_slab.rect[3]
    );
}
