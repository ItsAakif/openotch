//! The three-island dock tests: layout, panels, previews and jump actions.

use std::sync::mpsc;

use openotch_platform::audio::AudioCommand;
use openotch_platform::brightness::BrightnessCommand;
use openotch_platform::radios::RadioCommand;
use openotch_platform::taskbar::AppsCommand;
use openotch_ui::rune::{ElementInfo, Env, Runtime};
use openotch_ui::theme::Theme;
use openotch_ui::tokens;

use super::BarState;
use super::State;
use super::flyout::{FlyoutKind, FlyoutState};
use super::model::{BarApps, BarTray, MenuState};

/// A deterministic three-island state wide enough for the whole fixture.
const TEST_WIDTH: f32 = tokens::BAR_WIDTH * 2.0;

/// A deterministic three-island state at a two-monitor-safe width.
fn islands() -> BarState {
    BarState {
        theme: Theme::Ios,
        accent: tokens::ACCENT_CYAN,
        visibility: State::Shown,
        islands: true,
        apps: BarApps::fixture(),
        tray: BarTray::fixture(),
        edge_inset: tokens::BAR_ISLAND_MARGIN,
        bar_width: TEST_WIDTH,
        ..BarState::default()
    }
}

/// A runtime sized for the island overlay and its panels.
fn runtime(state: BarState) -> Runtime<BarState> {
    let mut runtime = Runtime::new(
        state,
        super::view::view,
        (TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT),
        Env::new(true, 1.0),
    );
    runtime.frame(0.0);
    runtime
}

/// One laid-out element with a key.
fn element(rt: &Runtime<BarState>, key: &str) -> ElementInfo {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing {key}"))
}

/// Press one keyed element.
fn press(rt: &mut Runtime<BarState>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

/// Whether an element rect overlaps another.
fn overlaps(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

#[test]
fn three_islands_are_separate_plates_with_clear_edges() {
    let rt = runtime(islands());
    let left = element(&rt, "island-left").rect;
    let middle = element(&rt, "island-middle").rect;
    let right = element(&rt, "island-right").rect;
    assert!(left[0] < middle[0], "left precedes the app island");
    assert!(middle[0] < right[0], "the app island precedes the tray");
    assert!(!overlaps(left, middle));
    assert!(!overlaps(middle, right));
    assert!(
        (middle[0] + middle[2] / 2.0 - TEST_WIDTH / 2.0).abs() <= 1.0,
        "the app island is centred on the display"
    );
    assert!(middle[1] < left[1], "the taller app island rises higher");
    assert!(
        (left[1] + left[3] - (tokens::BAR_ISLAND_WINDOW_HEIGHT - tokens::BAR_ISLAND_MARGIN)).abs()
            <= 0.5
    );
    assert!(
        (right[1] + right[3] - (tokens::BAR_ISLAND_WINDOW_HEIGHT - tokens::BAR_ISLAND_MARGIN))
            .abs()
            <= 0.5
    );
}

#[test]
fn the_left_island_has_start_and_a_search_field() {
    let rt = runtime(islands());
    assert_eq!(element(&rt, "island-start").role, "button");
    assert_eq!(element(&rt, "island-search").role, "textbox");
    let start = element(&rt, "island-start").rect;
    let search = element(&rt, "island-search").rect;
    assert!(start[0] + start[2] <= search[0], "Start precedes search");
}

#[test]
fn middle_apps_are_pinned_first_and_a_press_activates_once() {
    let mut state = islands();
    let (tx, rx) = mpsc::sync_channel(4);
    state.apps_tx = Some(tx);
    let mut rt = runtime(state);
    assert!(
        element(&rt, "island-app-0")
            .label
            .as_deref()
            .unwrap_or_default()
            .starts_with("Notepad"),
        "the pinned app takes the first slot"
    );
    press(&mut rt, "island-app-0");
    match rx.try_recv() {
        Ok(AppsCommand::Activate { hwnd, .. }) => assert_eq!(hwnd, 101),
        other => panic!("expected one activation, got {other:?}"),
    }
    assert!(rx.try_recv().is_err(), "a press sends exactly one command");
}

#[test]
fn the_search_panel_filters_the_roster() {
    let mut state = islands();
    state.search_text = String::from("note");
    let frame = super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::Spotlight, frame.left);
    let rt = runtime(state);
    assert_eq!(element(&rt, "island-panel-search").role, "dialog");
    assert!(
        element(&rt, "search-result-1")
            .label
            .as_deref()
            .unwrap_or_default()
            .contains("Notepad")
    );
    assert!(
        rt.elements()
            .iter()
            .all(|element| element.key.as_deref() != Some("search-result-2")),
        "the query hides every app whose name does not match"
    );
}

#[test]
fn the_start_panel_is_an_app_grid_with_a_search_field() {
    let mut state = islands();
    let frame = super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
    let rt = runtime(state);
    assert_eq!(element(&rt, "island-panel-start").role, "dialog");
    assert_eq!(element(&rt, "start-search-field").role, "textbox");
    for index in 0..6 {
        assert!(
            rt.elements()
                .iter()
                .any(|element| element.key.as_deref() == Some(&format!("start-app-{index}"))),
            "the grid draws app {index}"
        );
    }
}

#[test]
fn hovering_a_running_app_shows_a_labelled_window_preview() {
    let mut state = islands();
    state.hovered = Some(0);
    let rt = runtime(state);
    assert!(
        rt.elements()
            .iter()
            .any(|element| element.key.as_deref() == Some("island-preview"))
    );
    assert!(
        rt.elements().iter().any(|element| element
            .text
            .as_deref()
            .is_some_and(|text| text.starts_with("Downloads"))),
        "the preview names the window when no live picture exists"
    );
}

#[test]
fn the_jump_menu_offers_open_pin_and_close_and_posts_a_close() {
    let mut state = islands();
    let frame = super::islands::frame(&state);
    let id = state.apps.snapshot.apps[0].id.clone();
    state.menu = Some(MenuState {
        x: frame.middle.center_x(),
        y: frame.middle.y,
        app: Some(id),
    });
    let (tx, rx) = mpsc::sync_channel(4);
    state.apps_tx = Some(tx);
    let mut rt = runtime(state);
    for key in ["island-jump-menu", "jump-open", "jump-pin", "jump-close"] {
        assert!(
            rt.elements()
                .iter()
                .any(|element| element.key.as_deref() == Some(key)),
            "the jump menu draws {key}"
        );
    }
    press(&mut rt, "jump-close");
    match rx.try_recv() {
        Ok(AppsCommand::Close { hwnd, .. }) => assert_eq!(hwnd, 102),
        other => panic!("expected one close, got {other:?}"),
    }
}

#[test]
fn pinning_is_a_local_roster_flag_that_reorders_the_roster() {
    let mut apps = BarApps::fixture();
    let id = apps.snapshot.apps[2].id.clone();
    assert!(!apps.is_pinned(&id));
    assert!(apps.toggle_pin(&id));
    assert!(apps.is_pinned(&id));
    assert!(apps.snapshot.apps[2].pinned);
    assert!(apps.ordered().contains(&2));
    assert!(!apps.toggle_pin(&id));
    assert!(!apps.is_pinned(&id));
}

#[test]
fn the_control_centre_toggles_radio_audio_and_brightness() {
    let mut state = islands();
    let frame = super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, frame.right);
    let (radio_tx, radio_rx) = mpsc::channel();
    let (audio_tx, audio_rx) = mpsc::channel();
    let (bright_tx, bright_rx) = mpsc::channel();
    state.tray.radios_tx = Some(radio_tx);
    state.tray.audio_tx = Some(audio_tx);
    state.tray.brightness_tx = Some(bright_tx);
    let mut rt = runtime(state);
    assert_eq!(element(&rt, "island-panel-control").role, "dialog");
    press(&mut rt, "control-wifi");
    assert_eq!(
        radio_rx.try_recv().expect("one radio command"),
        RadioCommand::Set {
            wifi: true,
            on: false
        }
    );
    press(&mut rt, "control-volume-up");
    assert_eq!(
        audio_rx.try_recv().expect("one audio command"),
        AudioCommand::VolumeUp
    );
    press(&mut rt, "control-brightness-down");
    assert_eq!(
        bright_rx.try_recv().expect("one brightness command"),
        BrightnessCommand::SetPercent(64)
    );
}

#[test]
fn the_notification_panel_lists_the_fixture() {
    let mut state = islands();
    let frame = super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::Notifications, frame.right);
    let rt = runtime(state);
    assert_eq!(element(&rt, "island-panel-notifications").role, "dialog");
    let texts: Vec<_> = rt
        .elements()
        .into_iter()
        .filter_map(|element| element.text)
        .collect();
    assert!(
        texts.iter().any(|text| text.starts_with("Design review")),
        "the newest toast title is shown: {texts:?}"
    );
}

#[test]
fn the_calendar_panel_names_the_day_and_has_no_fake_events() {
    let mut state = islands();
    let frame = super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::Calendar, frame.right);
    let rt = runtime(state);
    assert_eq!(element(&rt, "island-panel-calendar").role, "dialog");
    assert!(
        rt.elements()
            .iter()
            .any(|element| element.text.as_deref() == Some("No events today"))
    );
    assert!(
        rt.elements()
            .iter()
            .any(|element| element.key.as_deref() == Some("calendar-Sunday"))
    );
}

#[test]
fn a_committed_reorder_draws_the_new_first_app() {
    let mut state = islands();
    state.apps.reorder(0, 2);
    let rt = runtime(state);
    let mut tiles: Vec<_> = rt
        .elements()
        .into_iter()
        .filter(|element| {
            element
                .key
                .as_deref()
                .is_some_and(|key| key.starts_with("island-app-"))
        })
        .collect();
    tiles.sort_by(|a, b| {
        a.rect[0]
            .partial_cmp(&b.rect[0])
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    assert!(
        tiles[0]
            .label
            .as_deref()
            .unwrap_or_default()
            .starts_with("Media Player"),
        "a committed order paints first: {:?}",
        tiles[0].label
    );
}

#[test]
fn a_drag_reorders_the_apps_without_activating() {
    let mut rt = runtime(islands());
    let mut tiles: Vec<_> = rt
        .elements()
        .into_iter()
        .filter(|element| {
            element
                .key
                .as_deref()
                .is_some_and(|key| key.starts_with("island-app-"))
        })
        .collect();
    tiles.sort_by(|a, b| {
        a.rect[0]
            .partial_cmp(&b.rect[0])
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let first = tiles[0].rect;
    let third = tiles[2].rect;
    let (x0, y0) = (first[0] + first[2] / 2.0, first[1] + first[3] / 2.0);
    let (x2, y2) = (third[0] + third[2] / 2.0, third[1] + third[3] / 2.0);
    rt.pointer_down(x0, y0);
    rt.pointer_move(x2, y2);
    rt.frame(0.0);
    let drag_label = element(&rt, "island-drag-label");
    assert!(
        drag_label
            .text
            .as_deref()
            .is_some_and(|text| text.ends_with("0 -> 2")),
        "the drag reaches the strip at slot 2: {:?}",
        drag_label.text
    );
    rt.pointer_up(x2, y2);
    rt.frame(0.0);
    assert!(
        rt.elements()
            .iter()
            .all(|element| element.key.as_deref() != Some("island-drag-label")),
        "the release ends the drag"
    );
    let mut tiles: Vec<_> = rt
        .elements()
        .into_iter()
        .filter(|element| {
            element
                .key
                .as_deref()
                .is_some_and(|key| key.starts_with("island-app-"))
        })
        .collect();
    tiles.sort_by(|a, b| {
        a.rect[0]
            .partial_cmp(&b.rect[0])
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    assert!(
        tiles[0]
            .label
            .as_deref()
            .unwrap_or_default()
            .starts_with("Media Player"),
        "the dragged app left the first slot: {:?}",
        tiles[0].label
    );
    assert!(
        tiles[2]
            .label
            .as_deref()
            .unwrap_or_default()
            .starts_with("Notepad"),
        "the dragged app landed on the third slot: {:?}",
        tiles[2].label
    );
}

#[test]
fn a_secondary_island_keeps_the_clock_and_bell_but_not_the_status_symbols() {
    let mut state = islands();
    state.is_primary = false;
    let rt = runtime(state);
    assert!(
        rt.elements()
            .iter()
            .any(|element| element.key.as_deref() == Some("island-clock"))
    );
    assert!(
        rt.elements()
            .iter()
            .any(|element| element.key.as_deref() == Some("island-bell"))
    );
    assert!(
        rt.elements()
            .iter()
            .all(|element| element.key.as_deref() != Some("island-wifi"))
    );
}

#[test]
fn the_auto_hidden_state_leaves_only_the_edge_trigger() {
    let mut state = islands();
    state.auto_hide = true;
    state.visibility = State::Peek;
    let rt = runtime(state);
    assert!(
        rt.elements()
            .iter()
            .any(|element| element.key.as_deref() == Some("island-edge"))
    );
    assert!(
        rt.elements()
            .iter()
            .all(|element| element.key.as_deref() != Some("island-middle"))
    );
}

#[test]
fn every_island_scene_is_named_and_reusable() {
    let spec = super::island_app_spec();
    let names: Vec<_> = spec.scenes.iter().map(|(name, _)| *name).collect();
    for name in [
        "taskbar-islands",
        "taskbar-islands-start",
        "taskbar-islands-search",
        "taskbar-islands-control",
        "taskbar-islands-notifications",
        "taskbar-islands-calendar",
        "taskbar-islands-preview",
        "taskbar-islands-menu",
        "taskbar-islands-secondary",
        "taskbar-islands-peek",
        "taskbar-islands-overflow",
    ] {
        assert!(names.contains(&name), "missing scene {name}");
    }
}
