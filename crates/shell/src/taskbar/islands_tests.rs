//! The three-island dock tests: layout, panels, previews and jump actions.

use std::sync::mpsc;

use openotch_platform::audio::AudioCommand;
use openotch_platform::brightness::BrightnessCommand;
use openotch_platform::radios::RadioCommand;
use openotch_platform::taskbar::AppsCommand;
use openotch_ui::rune::{ElementInfo, Env, Key, KeyEvent, Mods, Runtime};
use openotch_ui::theme::Theme;
use openotch_ui::tokens;

use super::flyout::{FlyoutKind, FlyoutState};
use super::model::{BarApps, BarTray, MenuState};
use super::{BarState, StartPage, State};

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
    runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT)
}

/// A runtime with an explicit overlay size, for display-height and narrow-width cases.
fn runtime_sized(state: BarState, width: f32, height: f32) -> Runtime<BarState> {
    let mut runtime = Runtime::new(
        state,
        super::view::view,
        (width, height),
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
fn the_left_island_has_start_and_a_real_search_field() {
    let rt = runtime(islands());
    assert_eq!(element(&rt, "island-start").role, "button");
    assert_eq!(element(&rt, "island-search-input").role, "textbox");
    let start = element(&rt, "island-start").rect;
    let search = element(&rt, "island-search").rect;
    assert!(start[0] + start[2] <= search[0], "Start precedes search");
    assert!(
        (search[3] - tokens::BAR_ISLAND_TILE).abs() <= 0.5,
        "the search field is the island's 40 pt pill"
    );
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
    let mut rt = runtime(state);
    rt.update(|_, tx| tx.focus_when_shown("start-search-field", false));
    rt.frame(0.0);
    assert_eq!(element(&rt, "island-panel-start").role, "dialog");
    assert_eq!(element(&rt, "start-search-field").role, "textbox");
    assert!(
        element(&rt, "start-search-field").focused,
        "the Start field owns the keyboard while the panel is open"
    );
    for key in [
        "start-section-pinned",
        "start-section-recommended",
        "start-all-apps",
    ] {
        assert!(
            rt.elements()
                .iter()
                .any(|element| element.key.as_deref() == Some(key)),
            "the Home page draws {key}"
        );
    }
    // The two pinned fixture apps fill the pinned grid; the four running apps
    // fill the two-column recommended list.
    for index in [1, 3] {
        assert!(
            rt.elements()
                .iter()
                .any(|element| element.key.as_deref() == Some(&format!("start-app-{index}"))),
            "the pinned grid draws app {index}"
        );
    }
    for index in [0, 2, 4, 5] {
        assert!(
            rt.elements()
                .iter()
                .any(|element| element.key.as_deref() == Some(&format!("start-recent-{index}"))),
            "the recommended list draws app {index}"
        );
    }
    assert!(
        rt.elements()
            .iter()
            .any(|element| element.key.as_deref() == Some("start-power")),
        "the footer carries the power target"
    );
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
fn a_reordered_snapshot_keeps_the_first_seen_dock_order() {
    let mut apps = BarApps::fixture();
    let before = apps.ordered_ids();
    let mut snapshot = apps.snapshot.clone();
    // Windows reports the foreground window first; that z-order must not move
    // a tile. Only a drag reorders the dock.
    snapshot.apps.reverse();
    apps.apply(snapshot);
    assert_eq!(apps.ordered_ids(), before);
}

#[test]
fn a_missing_island_icon_draws_a_neutral_glyph_not_a_monogram() {
    let rt = runtime(islands());
    assert!(
        rt.elements()
            .iter()
            .all(|element| element.text.as_deref() != Some("D")),
        "the no-icon fixture app must not fall back to a letter plate"
    );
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
fn the_control_centre_keeps_its_handles_inside_a_narrow_panel() {
    let mut state = islands();
    state.bar_width = 320.0;
    state.tray.audio.available = true;
    state.tray.audio.muted = false;
    state.tray.audio.volume_percent = 100;
    state.tray.brightness.supported = true;
    state.tray.brightness.percent = Some(100);
    let frame = super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, frame.right);
    let rt = runtime_sized(state, 320.0, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let panel = element(&rt, "island-panel-control").rect;
    for key in ["control-volume-handle", "control-brightness-handle"] {
        let handle = element(&rt, key).rect;
        assert!(
            handle[0] >= panel[0] - 0.5 && handle[0] + handle[2] <= panel[0] + panel[2] + 0.5,
            "{key} at 100% must stay inside the panel: handle {handle:?}, panel {panel:?}"
        );
    }
}

#[test]
fn dragging_the_volume_slider_posts_an_absolute_percentage() {
    let mut state = islands();
    let frame = super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, frame.right);
    let (tx, rx) = mpsc::channel();
    state.tray.audio_tx = Some(tx);
    let mut rt = runtime(state);
    let track = element(&rt, "control-volume-track").rect;
    let y = track[1] + track[3] / 2.0;
    let x0 = track[0] + track[2] * 0.2;
    let x1 = track[0] + track[2] * 0.8;
    rt.pointer_down(x0, y);
    rt.frame(0.0);
    rt.pointer_move(x1, y);
    rt.frame(0.0);
    let mut sent = Vec::new();
    while let Ok(command) = rx.try_recv() {
        if let AudioCommand::SetPercent(percent) = command {
            sent.push(percent);
        }
    }
    let last = sent.pop().expect("a track drag sends a volume percentage");
    assert!(
        (70..=90).contains(&last),
        "the drag landed at {last}% (all sends: {sent:?})"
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
fn pressing_an_app_only_changes_foreground_and_keeps_the_order() {
    let mut state = islands();
    let (tx, rx) = mpsc::sync_channel(4);
    state.apps_tx = Some(tx);
    let before = state.apps.ordered_ids();
    let mut rt = runtime(state);
    press(&mut rt, "island-app-0");
    match rx.try_recv() {
        Ok(AppsCommand::Activate { hwnd, .. }) => assert_eq!(hwnd, 101),
        other => panic!("expected one activation, got {other:?}"),
    }
    assert_eq!(
        rt.state.apps.ordered_ids(),
        before,
        "a click must not reorder the dock"
    );
    assert_eq!(
        rt.state.apps.foreground(),
        Some(1),
        "the clicked app becomes the only foreground app"
    );
}

#[test]
fn the_middle_slot_helper_names_a_slot_and_leaves_far_tiles_at_rest() {
    let metrics = super::islands::middle_dock_metrics();
    let margin = super::geometry::dock_overflow_margin(&metrics);
    let pointer = super::islands::middle_slot_pointer(2, 6);
    let (slot, centre) = super::islands::middle_pointer_slot(pointer, 6)
        .expect("the helper's pointer lands on a visible slot");
    assert_eq!(slot, 2, "the helper points at the slot it names");
    assert!(
        (centre - pointer).abs() < 0.01,
        "a centred pointer paints back on its own centre: {centre} vs {pointer}"
    );
    let pitch = metrics.tile + metrics.gap;
    let peak = super::geometry::dock_tile_width(&metrics, 2.0 * pitch, pointer - margin);
    let rest = super::geometry::dock_tile_width(&metrics, 5.0 * pitch, pointer - margin);
    let peak_art = metrics.artwork * peak / metrics.tile;
    let rest_art = metrics.artwork * rest / metrics.tile;
    assert!(
        peak_art > rest_art * 1.4,
        "the peak artwork is {peak_art} against {rest_art} at rest"
    );
    assert!(
        (rest - metrics.tile).abs() < 0.001,
        "a far tile stays exactly at rest, got {rest}"
    );
}

#[test]
fn hovering_every_warped_slot_marks_the_app_under_it() {
    let mut rt = runtime(islands());
    let visible = rt.state.apps.ordered();
    for (slot, &index) in visible.iter().enumerate() {
        let tile = element(&rt, &format!("island-app-{slot}")).rect;
        let (x, y) = (tile[0] + tile[2] / 2.0, tile[1] + tile[3] / 2.0);
        rt.pointer_move(x, y);
        rt.frame(0.0);
        assert_eq!(
            rt.state.hovered,
            Some(index),
            "slot {slot} centre {x},{y} must mark its own app"
        );
    }
}

#[test]
fn the_preview_scene_puts_the_peak_under_the_pointer_and_names_its_app() {
    let mut state = islands();
    let visible = state.apps.ordered();
    state.hovered = visible.get(1).copied();
    state.pointer_x = Some(super::islands::middle_slot_pointer(1, visible.len()));
    let rt = runtime(state);
    assert!(
        rt.elements()
            .iter()
            .any(|element| element.key.as_deref() == Some("island-magnify-label")),
        "the peak tile carries an app-name label"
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
    let peak = tiles
        .iter()
        .map(|element| element.rect[2])
        .fold(0.0_f32, f32::max);
    assert!(
        peak > tokens::BAR_ISLAND_TILE * 1.4 && peak < tokens::BAR_ISLAND_TILE * 1.5,
        "the peak tile is 1.45x, got {peak}"
    );
}

#[test]
fn reduced_motion_anchors_the_preview_on_the_resting_slot() {
    let mut state = islands();
    state.reduce_motion = true;
    let visible = state.apps.ordered();
    let slot = 1;
    state.hovered = visible.get(slot).copied();
    state.pointer_x = Some(super::islands::middle_slot_pointer(slot, visible.len()) + 15.0);
    let rt = runtime(state);
    let middle = element(&rt, "island-middle").rect;
    let middle_rect = super::geometry::Rect::new(middle[0], middle[1], middle[2], middle[3]);
    let expected = super::islands::middle_slot_center(middle_rect, slot, visible.len())
        - tokens::BAR_PREVIEW_WIDTH / 2.0;
    let preview = element(&rt, "island-preview").rect;
    assert!(
        (preview[0] - expected).abs() <= 1.0,
        "the resting preview must anchor on the slot, got {} vs {expected}",
        preview[0]
    );
}

#[test]
fn start_lists_every_app_and_keeps_a_keyboard_cursor() {
    let mut state = islands();
    let (tx, rx) = mpsc::sync_channel(4);
    state.apps_tx = Some(tx);
    state.set_search_text("note");
    let frame = super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
    let mut rt = runtime(state);
    rt.update(|_, tx| tx.focus_when_shown("start-search-field", false));
    rt.frame(0.0);
    assert!(element(&rt, "start-search-field").focused);
    rt.key(KeyEvent {
        key: Key::Down,
        mods: Mods::default(),
    });
    rt.frame(0.0);
    assert_eq!(
        rt.state.start_focus,
        Some(1),
        "Down puts the cursor on the Notepad result"
    );
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::default(),
    });
    rt.frame(0.0);
    match rx.try_recv() {
        Ok(AppsCommand::Activate { hwnd, .. }) => assert_eq!(hwnd, 101),
        other => panic!("expected the focused app to launch, got {other:?}"),
    }
    assert!(
        rx.try_recv().is_err(),
        "Enter must launch once, not once from the input key and again from submit"
    );
}

#[test]
fn start_all_apps_lists_the_whole_roster_and_offers_back() {
    let mut state = islands();
    state.start_page = StartPage::All;
    let frame = super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
    let rt = runtime(state);
    assert!(
        rt.elements()
            .iter()
            .any(|element| element.key.as_deref() == Some("start-back"))
    );
    for index in 0..6 {
        assert!(
            rt.elements()
                .iter()
                .any(|element| element.key.as_deref() == Some(&format!("start-app-row-{index}"))),
            "All apps draws app {index}"
        );
    }
}

#[test]
fn the_right_island_has_bluetooth_and_a_clock_separator() {
    let rt = runtime(islands());
    assert_eq!(element(&rt, "island-bluetooth").role, "button");
    assert!(
        rt.elements()
            .iter()
            .any(|element| element.key.as_deref() == Some("island-separator"))
    );
    let bluetooth = element(&rt, "island-bluetooth").rect;
    let clock = element(&rt, "island-clock").rect;
    assert!(bluetooth[0] + bluetooth[2] <= clock[0]);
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
fn the_auto_hidden_edge_trigger_stays_on_the_bottom_at_150_percent() {
    let mut state = islands();
    state.auto_hide = true;
    state.visibility = State::Peek;
    state.bar_height = 720.0;
    let rt = runtime_sized(state, TEST_WIDTH, 720.0);
    let edge = element(&rt, "island-edge").rect;
    assert!(
        (edge[1] + edge[3] - 720.0).abs() <= 0.5,
        "the 150% edge trigger must sit on the display bottom, got {edge:?}"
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
