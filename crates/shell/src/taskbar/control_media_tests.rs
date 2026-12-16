//! Stacked iOS media card and slider row tests.

use std::sync::mpsc;

use openotch_platform::audio::AudioCommand;
use openotch_platform::brightness::BrightnessCommand;
use openotch_platform::media::{MediaCommand, MediaSnapshot};
use openotch_ui::theme::PanelTokens;

use super::control_test_support::{element, has_text, islands, open_control, press, text_element};
use super::model::BarTray;
#[test]
fn media_card_empty_playing_art_and_commands_are_honest() {
    let rt = open_control(islands());
    assert!(has_text(&rt, "Nothing playing"));
    assert!(!has_text(&rt, "Openotch Scene"));
    assert!(rt.find("control-media-progress-fill").is_none());
    assert_eq!(
        element(&rt, "control-media-art").fill,
        PanelTokens::ios().state_hover
    );
    for (key, label) in [
        ("control-media-prev", "Previous track"),
        ("control-media-play", "Play"),
        ("control-media-next", "Next track"),
    ] {
        let control = element(&rt, key);
        assert_eq!(control.label.as_deref(), Some(label));
        assert!(!control.focusable, "empty media controls cannot focus");
    }

    let mut state = islands();
    state.tray.apply_media(BarTray::fixture_media_with_art());
    let (tx, rx) = mpsc::channel();
    state.tray.media_tx = Some(tx);
    let mut rt = open_control(state);
    assert!(has_text(&rt, "Headless Fixture"));
    assert!(has_text(&rt, "Openotch Scene"));
    let time = text_element(&rt, "0:46 / 3:00");
    let style = time.text_style.expect("time style");
    assert_eq!((style.size, style.weight), (10.0, 500.0));
    let art = element(&rt, "control-media-art");
    assert_eq!((art.rect[2], art.rect[3]), (48.0, 48.0));
    assert!(art.clips);
    let pixels = element(&rt, "control-media-art-pixels");
    assert_eq!((pixels.rect[2], pixels.rect[3]), (48.0, 48.0));
    assert!(rt.find("control-media-progress-fill").is_some());
    let play = element(&rt, "control-media-play");
    assert_eq!(play.label.as_deref(), Some("Pause"));
    assert!(play.focusable);
    press(&mut rt, "control-media-prev");
    assert_eq!(rx.try_recv(), Ok(MediaCommand::Previous));
    press(&mut rt, "control-media-play");
    assert_eq!(rx.try_recv(), Ok(MediaCommand::TogglePlayPause));
    press(&mut rt, "control-media-next");
    assert_eq!(rx.try_recv(), Ok(MediaCommand::Next));
    assert!(rx.try_recv().is_err());

    let mut state = islands();
    state.tray.apply_media(BarTray::fixture_media_with_art());
    let mut rt = open_control(state);
    press(&mut rt, "control-media-play");
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("Media controls are unavailable in this run")
    );

    let mut state = islands();
    state.tray.apply_media(BarTray::fixture_media_with_art());
    let (tx, rx) = mpsc::channel();
    state.tray.media_tx = Some(tx);
    drop(rx);
    let mut rt = open_control(state);
    press(&mut rt, "control-media-next");
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("The media worker has stopped")
    );
    assert!(rt.state.tray.media_art.is_none());
    assert_eq!(rt.state.tray.media, MediaSnapshot::empty());
}

#[test]
fn sliders_show_output_name_and_unavailable_rows_have_no_handle_or_hit() {
    let mut state = islands();
    state.tray.audio.output_name = Some(String::from("Speakers"));
    let (audio_tx, audio_rx) = mpsc::channel();
    let (bright_tx, bright_rx) = mpsc::channel();
    state.tray.audio_tx = Some(audio_tx);
    state.tray.brightness_tx = Some(bright_tx);
    let mut rt = open_control(state);
    assert!(has_text(&rt, "Speakers"));
    assert!(has_text(&rt, "62%"));
    assert!(has_text(&rt, "74%"));
    let track = element(&rt, "control-volume-track");
    assert_eq!(track.role, "slider");
    assert_eq!(track.label.as_deref(), Some("Volume slider"));
    assert!(rt.find("control-volume-handle").is_some());
    press(&mut rt, "control-volume-up");
    assert_eq!(audio_rx.try_recv(), Ok(AudioCommand::VolumeUp));
    press(&mut rt, "control-volume-down");
    assert_eq!(audio_rx.try_recv(), Ok(AudioCommand::VolumeDown));
    press(&mut rt, "control-brightness-down");
    assert_eq!(bright_rx.try_recv(), Ok(BrightnessCommand::SetPercent(64)));
    press(&mut rt, "control-brightness-up");
    assert_eq!(bright_rx.try_recv(), Ok(BrightnessCommand::SetPercent(84)));

    let mut state = islands();
    state.tray.audio.output_name = None;
    let rt = open_control(state);
    assert!(!has_text(&rt, "Speakers"));
    assert!(has_text(&rt, "62%"));

    let mut state = islands();
    state.tray.audio.muted = true;
    state.tray.audio.output_name = Some(String::from("Speakers"));
    let rt = open_control(state);
    assert!(has_text(&rt, "Muted"));
    assert!(has_text(&rt, "Speakers"));
    assert!(rt.find("control-volume-handle").is_some());

    let mut state = islands();
    state.tray.audio = openotch_platform::audio::AudioSnapshot::unavailable();
    state.tray.brightness = openotch_platform::brightness::BrightnessSnapshot::unsupported();
    let (audio_tx, audio_rx) = mpsc::channel();
    let (bright_tx, bright_rx) = mpsc::channel();
    state.tray.audio_tx = Some(audio_tx);
    state.tray.brightness_tx = Some(bright_tx);
    let mut rt = open_control(state);
    assert_eq!(
        rt.elements()
            .iter()
            .filter(|element| element.text.as_deref() == Some("Unavailable"))
            .count(),
        2
    );
    assert!(rt.find("control-volume-handle").is_none());
    assert!(rt.find("control-brightness-handle").is_none());
    assert!(!element(&rt, "control-volume-track").focusable);
    assert!(!element(&rt, "control-brightness-track").focusable);
    press(&mut rt, "control-volume-up");
    press(&mut rt, "control-brightness-down");
    assert!(audio_rx.try_recv().is_err());
    assert!(bright_rx.try_recv().is_err());
}
