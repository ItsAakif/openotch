//! Stacked iOS media card and slider row tests.

use std::sync::mpsc;

use openotch_platform::audio::AudioCommand;
use openotch_platform::brightness::BrightnessCommand;
use openotch_platform::media::{MediaCommand, MediaSnapshot};
use openotch_ui::rune::Key;
use openotch_ui::theme::PanelTokens;

use super::control_test_support::{
    activate, element, has_text, islands, open_control, press, send_key, text_element,
};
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
    let fill = element(&rt, "control-volume-fill");
    assert_eq!(fill.fill, PanelTokens::ios().quick.slider_fill);
    assert!(
        fill.rect[2] > 54.0,
        "the fill is wider than the capsule floor"
    );
    press(&mut rt, "control-volume-up");
    assert_eq!(audio_rx.try_recv(), Ok(AudioCommand::VolumeUp));
    press(&mut rt, "control-volume-down");
    assert_eq!(audio_rx.try_recv(), Ok(AudioCommand::VolumeDown));
    activate(&mut rt, "control-brightness-down");
    assert_eq!(bright_rx.try_recv(), Ok(BrightnessCommand::SetPercent(64)));
    activate(&mut rt, "control-brightness-up");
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
    assert!(rt.find("control-volume-track").is_some());
    assert!(
        rt.find("control-volume-fill").is_none(),
        "muted paints track only"
    );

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
    assert!(rt.find("control-volume-fill").is_none());
    assert!(rt.find("control-brightness-fill").is_none());
    assert!(!element(&rt, "control-volume-track").focusable);
    assert!(!element(&rt, "control-brightness-track").focusable);
    press(&mut rt, "control-volume-up");
    press(&mut rt, "control-brightness-down");
    assert!(audio_rx.try_recv().is_err());
    assert!(bright_rx.try_recv().is_err());
}

#[test]
fn media_progress_seek_emits_seek_commands_on_drag_and_arrows() {
    let mut state = islands();
    state.tray.apply_media(BarTray::fixture_media_with_art());
    let (tx, rx) = mpsc::channel();
    state.tray.media_tx = Some(tx);
    let mut rt = open_control(state);
    let progress = element(&rt, "control-media-progress");
    assert_eq!(progress.role, "slider");
    assert_eq!(progress.label.as_deref(), Some("Playback position"));
    assert!(progress.focusable);

    rt.update(|_, tx| tx.focus_when_shown("control-media-progress", false));
    rt.frame(0.0);
    send_key(&mut rt, Key::Right);
    match rx.try_recv() {
        Ok(MediaCommand::SeekTo { fraction_bp }) => assert!(
            (2_900..=3_200).contains(&fraction_bp),
            "Right steps the 46 s position by 5 percent: {fraction_bp}"
        ),
        other => panic!("keyboard seek must send SeekTo, got {other:?}"),
    }
    send_key(&mut rt, Key::Left);
    match rx.try_recv() {
        Ok(MediaCommand::SeekTo { fraction_bp }) => assert!(
            (1_900..=2_200).contains(&fraction_bp),
            "Left steps the 46 s position back by 5 percent: {fraction_bp}"
        ),
        other => panic!("keyboard seek must send SeekTo, got {other:?}"),
    }

    let progress = element(&rt, "control-media-progress").rect;
    let y = progress[1] + progress[3] / 2.0;
    rt.pointer_down(progress[0] + progress[2] * 0.2, y);
    rt.frame(0.0);
    rt.pointer_move(progress[0] + progress[2] * 0.5, y);
    rt.frame(0.0);
    rt.pointer_up(progress[0] + progress[2] * 0.5, y);
    rt.frame(0.0);
    let mut seeks = Vec::new();
    while let Ok(command) = rx.try_recv() {
        if let MediaCommand::SeekTo { fraction_bp } = command {
            seeks.push(fraction_bp);
        }
    }
    let last = seeks.pop().expect("a released drag sends one seek");
    assert!(
        (4_500..=5_500).contains(&last),
        "a release at the middle seeks to about 50 percent: {last} ({seeks:?})"
    );
    assert!(rx.try_recv().is_err());
}

#[test]
fn empty_and_unavailable_media_never_pretend_seek_succeeded() {
    // Empty media: no duration, so the progress line is not a seek target.
    let rt = open_control(islands());
    let progress = element(&rt, "control-media-progress");
    assert!(!progress.focusable);
    assert_ne!(progress.role, "slider");

    // Playing media but no command channel: the drag reports the missing port.
    let mut state = islands();
    state.tray.apply_media(BarTray::fixture_media_with_art());
    let mut rt = open_control(state);
    let progress = element(&rt, "control-media-progress").rect;
    let y = progress[1] + progress[3] / 2.0;
    rt.pointer_down(progress[0] + progress[2] * 0.5, y);
    rt.pointer_up(progress[0] + progress[2] * 0.5, y);
    rt.frame(0.0);
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("Media controls are unavailable in this run")
    );
    assert_eq!(rt.state.tray.media.position_secs, 46);

    // A closed channel clears the snapshot and says the worker stopped.
    let mut state = islands();
    state.tray.apply_media(BarTray::fixture_media_with_art());
    let (tx, rx) = mpsc::channel();
    state.tray.media_tx = Some(tx);
    drop(rx);
    let mut rt = open_control(state);
    let progress = element(&rt, "control-media-progress").rect;
    let y = progress[1] + progress[3] / 2.0;
    rt.pointer_down(progress[0] + progress[2] * 0.5, y);
    rt.pointer_up(progress[0] + progress[2] * 0.5, y);
    rt.frame(0.0);
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("The media worker has stopped")
    );
    assert_eq!(rt.state.tray.media, MediaSnapshot::empty());
}
