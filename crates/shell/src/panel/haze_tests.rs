//! Runtime checks for the Haze PixelPerch panel.

use openotch_ui::rune::{Env, Runtime};
use openotch_ui::theme::Theme;
use openotch_ui::tokens;

use crate::audio::AudioState;
use crate::notch::{NotchState, PanelTab, Shape, Visibility};

use openotch_platform::audio::AudioCommand;
use openotch_platform::brightness::BrightnessSnapshot;
use openotch_platform::radios::{RadioCommand, RadioSnapshot};

use super::haze::{sheet_corners, view};
use super::haze_controls::percent_from_slider_x;
use openotch_ui::haze_tokens;

fn haze_panel_state() -> NotchState {
    NotchState {
        theme: Theme::Haze,
        panel: PanelTab::Timer,
        visibility: Visibility::Open,
        ..NotchState::default()
    }
}

#[test]
fn the_haze_sheet_uses_glass_with_fallback_fixture_blur_and_native_material() {
    let mut runtime = Runtime::new(
        haze_panel_state(),
        |state: &NotchState, _cx| view(state),
        (tokens::PANEL_WIDTH, tokens::PANEL_HEIGHT),
        Env::new(true, 1.0),
    );
    runtime.frame(0.0);
    let glass = runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("haze-glass"))
        .expect("Haze glass sheet");
    assert_eq!(
        glass.fill,
        haze_tokens::HAZE_GLASS_FALLBACK,
        "headless without a fixture paints the dense fallback"
    );
    assert_eq!(
        glass.rect,
        [0.0, 0.0, tokens::PANEL_WIDTH, tokens::PANEL_HEIGHT],
        "the notch sheet pins flush to the whole panel silhouette"
    );
    assert_eq!(
        glass.radius, 0.0,
        "the flush notch sheet squares its top corners (top-left radius 0)"
    );
    assert_eq!(
        sheet_corners(Shape::Notch),
        [0.0, 0.0, tokens::PANEL_RADIUS, tokens::PANEL_RADIUS],
        "the notch sheet rounds only its bottom pair"
    );
    assert_eq!(
        sheet_corners(Shape::Island),
        [tokens::PANEL_RADIUS; 4],
        "the floating island sheet rounds all four corners"
    );
    assert_eq!(glass.backdrop_blur, 0.0);
    assert!(runtime.system_materials().is_empty());
    assert!(
        runtime.elements().iter().all(|element| !element
            .key
            .as_deref()
            .unwrap_or("")
            .contains("grain")),
        "no grain layer sits under the Haze sheet"
    );

    let fixture = haze_panel_state().with_fixture_wallpaper(crate::glass::FIXTURE_GLASS_BLUR);
    let mut runtime = Runtime::new(
        fixture,
        |state: &NotchState, _cx| view(state),
        (tokens::PANEL_WIDTH, tokens::PANEL_HEIGHT),
        Env::new(true, 1.0),
    );
    runtime.frame(0.0);
    let glass = runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("haze-glass"))
        .expect("Haze glass sheet");
    assert_eq!(glass.fill, haze_tokens::HAZE_GLASS_FALLBACK);
    assert!(
        (glass.backdrop_blur - crate::glass::FIXTURE_GLASS_BLUR).abs() < 0.01,
        "the fixture blur reaches the sheet: {}",
        glass.backdrop_blur
    );

    let mut native = haze_panel_state();
    native.native_glass = true;
    let mut runtime = Runtime::new(
        native,
        |state: &NotchState, _cx| view(state),
        (tokens::PANEL_WIDTH, tokens::PANEL_HEIGHT),
        Env::new(true, 1.0),
    );
    runtime.frame(0.0);
    let glass = runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("haze-glass"))
        .expect("Haze glass sheet");
    assert_eq!(
        glass.fill,
        openotch_ui::rune::Color::TRANSPARENT,
        "the outer sheet leaves the tint to the host material layer"
    );
    let layer = runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("haze-glass-material"))
        .expect("the Haze host material layer");
    assert_eq!(layer.fill, haze_tokens::HAZE_GLASS_TINT);
    assert!(layer.fill.a < 1.0, "native glass stays translucent");
    let clip = runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("haze-glass-clip"))
        .expect("the Haze corner clip wrapper");
    assert!(
        clip.clips,
        "the material sits inside a clip to the notch corners"
    );
    let radius = tokens::PANEL_RADIUS;
    assert_eq!(
        layer.radius, radius,
        "the sheet material carries the panel radius"
    );
    assert_eq!(
        glass.rect,
        [0.0, 0.0, tokens::PANEL_WIDTH, tokens::PANEL_HEIGHT],
        "the native sheet pins flush to the whole panel silhouette"
    );
    assert_eq!(
        layer.rect[1],
        glass.rect[1] - radius,
        "the material starts one radius above the sheet so its top pair falls outside the window"
    );
    let draws = runtime.system_materials();
    assert_eq!(
        draws.len(),
        1,
        "native Haze requests one per-element Glass material"
    );
    assert_eq!(
        draws[0].radius, radius,
        "the host blur rounds only the bottom corners of the square-top sheet"
    );
}

#[test]
fn the_island_haze_sheet_is_one_all_round_rect() {
    let mut state = haze_panel_state();
    state.shape = Shape::Island;
    let mut runtime = Runtime::new(
        state,
        |state: &NotchState, _cx| view(state),
        (tokens::PANEL_WIDTH, tokens::PANEL_HEIGHT),
        Env::new(true, 1.0),
    );
    runtime.frame(0.0);
    let sheets: Vec<_> = runtime
        .elements()
        .into_iter()
        .filter(|element| element.key.as_deref() == Some("haze-glass"))
        .collect();
    assert_eq!(sheets.len(), 1, "one glass sheet paints the island panel");
    let glass = &sheets[0];
    assert_eq!(
        glass.rect,
        [0.0, 0.0, tokens::PANEL_WIDTH, tokens::PANEL_HEIGHT],
        "the island sheet fills the panel silhouette"
    );
    assert_eq!(
        glass.radius,
        tokens::PANEL_RADIUS,
        "the island sheet rounds all four corners"
    );
    assert_eq!(glass.fill, haze_tokens::HAZE_GLASS_FALLBACK);
}

fn memory_haze_sheet(
    state: &NotchState,
    _cx: &mut openotch_ui::rune::Cx<NotchState>,
) -> openotch_ui::rune::El {
    super::memory::haze_view(state)
}

fn capture_haze_sheet(
    state: &NotchState,
    _cx: &mut openotch_ui::rune::Cx<NotchState>,
) -> openotch_ui::rune::El {
    super::capture::haze_view(state)
}

#[test]
fn memory_and_capture_haze_shells_use_one_flush_sheet() {
    fn check(
        name: &str,
        view: fn(&NotchState, &mut openotch_ui::rune::Cx<NotchState>) -> openotch_ui::rune::El,
    ) {
        let mut runtime = Runtime::new(
            haze_panel_state(),
            view,
            (tokens::PANEL_WIDTH, tokens::PANEL_HEIGHT),
            Env::new(true, 1.0),
        );
        runtime.frame(0.0);
        let sheets: Vec<_> = runtime
            .elements()
            .into_iter()
            .filter(|element| element.key.as_deref() == Some("haze-glass"))
            .collect();
        assert_eq!(sheets.len(), 1, "{name}: one Haze glass sheet");
        assert_eq!(
            sheets[0].rect,
            [0.0, 0.0, tokens::PANEL_WIDTH, tokens::PANEL_HEIGHT],
            "{name}: the sheet fills the notch silhouette flush"
        );
        assert_eq!(
            sheets[0].radius, 0.0,
            "{name}: the notch sheet squares its top corners"
        );
    }
    check("memory", memory_haze_sheet);
    check("capture", capture_haze_sheet);
}

#[test]
fn the_horizontal_slider_maps_left_to_right() {
    assert_eq!(
        percent_from_slider_x(0.0, 180.0),
        0,
        "the left edge is empty"
    );
    assert_eq!(
        percent_from_slider_x(180.0, 180.0),
        100,
        "the right edge is full"
    );
    assert_eq!(percent_from_slider_x(90.0, 180.0), 50, "the middle is half");
    assert_eq!(
        percent_from_slider_x(-5.0, 180.0),
        0,
        "left of the track clamps"
    );
    assert_eq!(
        percent_from_slider_x(200.0, 180.0),
        100,
        "right of the track clamps"
    );
    assert_eq!(percent_from_slider_x(10.0, 0.0), 0, "a zero width is inert");
}

#[test]
fn the_power_row_is_gone_and_controls_keeps_the_quick_grid() {
    for panel in [
        PanelTab::Timer,
        PanelTab::Media,
        PanelTab::System,
        PanelTab::Controls,
        PanelTab::Calculator,
        PanelTab::Links,
        PanelTab::Notifications,
        PanelTab::Shelf,
        PanelTab::Calls,
        PanelTab::Apps,
    ] {
        let state = NotchState {
            theme: Theme::Haze,
            panel,
            visibility: Visibility::Open,
            ..NotchState::default()
        };
        let mut runtime = Runtime::new(
            state,
            |state: &NotchState, _cx| view(state),
            (tokens::PANEL_WIDTH, tokens::PANEL_HEIGHT),
            Env::new(true, 1.0),
        );
        runtime.frame(0.0);
        let elements = runtime.elements();
        let has_power = elements
            .iter()
            .any(|element| element.key.as_deref() == Some("haze-power"));
        assert!(!has_power, "{panel:?} must not draw a power row");
        let has_controls = elements
            .iter()
            .any(|element| element.key.as_deref() == Some("haze-controls"));
        assert_eq!(
            has_controls,
            panel == PanelTab::Controls,
            "{panel:?} must only mount the quick controls band on Controls"
        );
        let has_grid = elements
            .iter()
            .any(|element| element.key.as_deref() == Some("haze-quick-grid"));
        assert_eq!(has_grid, panel == PanelTab::Controls);
    }
}

#[test]
fn controls_mount_the_pixelperch_cards_tiles_and_footer() {
    let state = live_controls_state();
    let mut runtime = Runtime::new(
        state,
        |state: &NotchState, _cx| view(state),
        (tokens::PANEL_WIDTH, tokens::PANEL_HEIGHT),
        Env::new(true, 1.0),
    );
    runtime.frame(0.0);
    let elements = runtime.elements();
    for key in [
        "haze-volume-card",
        "haze-brightness-card",
        "haze-controls-footer",
        "volume-slab",
        "brightness-slider",
        "qs-wifi",
        "qs-bluetooth",
        "qs-airplane",
        "qs-accessibility",
        "qs-energy",
        "qs-captions",
        "qs-battery",
    ] {
        assert!(
            elements
                .iter()
                .any(|element| element.key.as_deref() == Some(key)),
            "Controls mounts {key}"
        );
    }
    for key in ["qs-wifi-chevron", "qs-bluetooth-chevron"] {
        let chevron = elements
            .iter()
            .find(|element| element.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing {key}"));
        assert!(chevron.focusable, "{key} opens the Windows settings page");
    }
    assert!(
        elements.iter().any(
            |element| element.key.as_deref() == Some("haze-controls-gear") && element.focusable
        ),
        "the footer gear is a real settings shortcut"
    );
}

/// The live controls state used by the action test.
fn live_controls_state() -> NotchState {
    NotchState {
        theme: Theme::Haze,
        panel: PanelTab::Controls,
        visibility: Visibility::Open,
        audio: AudioState {
            volume_percent: 62,
            muted: false,
            available: true,
            has_sample: true,
        },
        brightness: BrightnessSnapshot {
            percent: Some(80),
            supported: true,
            reason: None,
        },
        radios: RadioSnapshot {
            wifi: Some(true),
            bluetooth: Some(false),
            reason: None,
        },
        ..NotchState::default()
    }
}

#[test]
fn the_pixelperch_tiles_drive_the_real_radios_audio_and_settings() {
    let (radio_tx, radio_rx) = std::sync::mpsc::channel();
    let (audio_tx, audio_rx) = std::sync::mpsc::channel();
    let (brightness_tx, brightness_rx) = std::sync::mpsc::channel();
    let mut state = live_controls_state();
    state.radios_tx = Some(radio_tx);
    state.audio_tx = Some(audio_tx);
    state.brightness_tx = Some(brightness_tx);
    let mut runtime = Runtime::new(
        state,
        crate::notch::view,
        (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0),
        Env::new(true, 1.0),
    );
    runtime.frame(0.0);
    let press = |rt: &mut Runtime<NotchState>, key: &str| {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
    };
    press(&mut runtime, "qs-wifi");
    assert_eq!(
        radio_rx.try_recv(),
        Ok(RadioCommand::Set {
            wifi: true,
            on: false
        }),
        "the Wi-Fi tile toggles the real radio"
    );
    press(&mut runtime, "qs-bluetooth");
    assert_eq!(
        radio_rx.try_recv(),
        Ok(RadioCommand::Set {
            wifi: false,
            on: true
        }),
        "the Bluetooth tile toggles the real radio"
    );
    press(&mut runtime, "qs-airplane");
    let mut airplane = Vec::new();
    while let Ok(command) = radio_rx.try_recv() {
        airplane.push(command);
    }
    assert_eq!(
        airplane,
        vec![
            RadioCommand::Set {
                wifi: true,
                on: true
            },
            RadioCommand::Set {
                wifi: false,
                on: true
            },
        ],
        "airplane mode turns the known radios on while it is off"
    );
    press(&mut runtime, "mute-toggle");
    assert_eq!(audio_rx.try_recv(), Ok(AudioCommand::ToggleMute));
    press(&mut runtime, "volume-slab");
    assert!(matches!(
        audio_rx.try_recv(),
        Ok(AudioCommand::SetPercent(_))
    ));
    press(&mut runtime, "brightness-slider");
    assert!(matches!(
        brightness_rx.try_recv(),
        Ok(openotch_platform::brightness::BrightnessCommand::SetPercent(_))
    ));

    for key in [
        "qs-wifi-chevron",
        "qs-bluetooth-chevron",
        "qs-accessibility",
        "volume-output-select",
        "haze-controls-gear",
    ] {
        let target = runtime
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing {key}"));
        assert!(target.focusable, "{key} is a focusable settings shortcut");
        assert!(
            target.role == "button",
            "{key} keeps its button role for the settings action"
        );
    }
    for key in ["qs-energy", "qs-captions"] {
        let tile = runtime
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing {key}"));
        assert!(!tile.focusable, "{key} is honest-disabled");
        assert_eq!(tile.help.as_deref(), Some("Unavailable"));
    }
}
