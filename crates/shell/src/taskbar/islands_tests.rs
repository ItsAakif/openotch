//! The three-island dock tests: layout, panels, previews and jump actions.

use std::sync::mpsc;

use openotch_platform::audio::AudioCommand;
use openotch_platform::brightness::BrightnessCommand;
use openotch_platform::media::MediaCommand;
use openotch_platform::radios::RadioCommand;
use openotch_platform::search::{
    FIXTURE_NOW_UNIX_SECS as SEARCH_NOW, SearchActionCommand, SearchScope, fixture_snapshot,
};
use openotch_platform::taskbar::{AppId, AppsCommand};
use openotch_ui::ios_tokens;
use openotch_ui::rune::{App, ElementInfo, Env, Key, KeyEvent, Mods, Runtime, WindowBackdrop};
use openotch_ui::theme::{ClockAlign, IslandTokens, Theme};
use openotch_ui::tokens;

use super::flyout::{FlyoutKind, FlyoutState};
use super::geometry::Rect;
use super::model::{BarApps, BarCatalog, BarRecent, BarTray, MenuState};
use super::panels::{
    PanelAlign, PanelHost, PanelRoom, anchor_for_kind, panel_display, panel_room, panel_size,
};
use super::{BarState, DockSize, StartPage, State};

mod haze;
mod material_surfaces;

/// A deterministic three-island state wide enough for the whole fixture.
const TEST_WIDTH: f32 = tokens::BAR_WIDTH * 2.0;

fn seed_search(state: &mut BarState, query: &str) {
    let snapshot = fixture_snapshot(SearchScope::Start, query, SEARCH_NOW);
    state.set_search_text(query);
    state.search = crate::search::SearchUiState::fixture(query, snapshot);
}

/// A deterministic three-island state at a two-monitor-safe width.
fn islands() -> BarState {
    let mut state = BarState {
        theme: Theme::Ios,
        accent: tokens::ACCENT_CYAN,
        visibility: State::Shown,
        islands: true,
        apps: BarApps::fixture(),
        tray: BarTray::fixture(),
        edge_inset: tokens::BAR_ISLAND_MARGIN,
        bar_width: TEST_WIDTH,
        taskbar_tray: true,
        ..BarState::default()
    };
    state.sync_start_pins(&BarApps::fixture_base_start_pins());
    state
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

/// The runtime panel room above one island anchor for a state's overlay.
fn room_for(state: &BarState, anchor: Rect) -> PanelRoom {
    let display = Rect::new(0.0, 0.0, state.bar_width, state.bar_height);
    panel_room(anchor, panel_display(display))
}

/// Open one flyout on its measured anchor at an explicit overlay height.
fn open_flyout(mut state: BarState, kind: FlyoutKind, bar_height: f32) -> (BarState, Rect) {
    state.bar_height = bar_height;
    if kind == FlyoutKind::Spotlight {
        seed_search(&mut state, "note");
    }
    if kind == FlyoutKind::Overflow {
        state.apps = BarApps::fixture_overflow();
    }
    let frame = super::islands::frame(&state);
    let anchor = match kind {
        FlyoutKind::Start | FlyoutKind::Spotlight => frame.left,
        FlyoutKind::Overflow => frame.middle,
        _ => frame.right,
    };
    state.flyout = FlyoutState::open(kind, anchor);
    (state, anchor)
}

/// An iOS island Start state whose pinned roster is taller than the room.
fn ios_many_pinned_start_state(overlay_h: f32) -> BarState {
    let mut state = islands();
    state.bar_height = overlay_h;
    let mut snapshot = state.apps.snapshot.clone();
    let template = snapshot
        .apps
        .first()
        .expect("the fixture keeps at least one app")
        .clone();
    for index in 0..24 {
        let mut app = template.clone();
        app.id = AppId::new(format!("pinned-{index}"));
        app.name = format!("Pinned {index}");
        app.pinned = true;
        app.running = false;
        app.foreground = false;
        app.windows.clear();
        app.icon = None;
        snapshot.apps.push(app);
    }
    state.apps.apply(snapshot);
    for index in 0..state.apps.snapshot.apps.len() {
        if !state.apps.snapshot.apps[index].pinned {
            let id = state.apps.snapshot.apps[index].id.clone();
            state.apps.toggle_pin(&id);
        }
    }
    let pinned_ids: Vec<String> = state
        .apps
        .snapshot
        .apps
        .iter()
        .filter(|app| app.pinned)
        .map(|app| app.id.as_str().to_owned())
        .collect();
    state.sync_start_pins(&pinned_ids);
    let frame = super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
    state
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
    assert!(
        (middle[1] - left[1]).abs() <= 0.5,
        "the app island shares the side baseline"
    );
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
fn the_frame_comes_from_island_tokens() {
    let state = islands();
    let base = super::islands::frame(&state);
    let moved = super::islands::frame_with(
        &state,
        &IslandTokens {
            margin: 24.0,
            ..IslandTokens::ios()
        },
    );
    assert!(
        (base.left.y - moved.left.y).abs() > 1.0,
        "a larger island margin must lift the left plate: {} vs {}",
        base.left.y,
        moved.left.y
    );
    assert!(
        (base.right.y - moved.right.y).abs() > 1.0,
        "the right plate follows the same margin"
    );
    assert!(
        (base.left.x - moved.left.x).abs() > 1.0,
        "the left plate keeps its margin from the display edge"
    );
    assert_eq!(
        base.left.width, moved.left.width,
        "the margin never changes a plate width"
    );
    assert_eq!(
        base.middle.width, moved.middle.width,
        "the margin never changes the middle plate width"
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
fn the_search_panel_renders_shared_engine_sections() {
    let mut state = islands();
    state.catalog = BarCatalog::fixture();
    seed_search(&mut state, "note");
    let frame = super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::Spotlight, frame.left);
    let rt = runtime(state);
    assert_eq!(element(&rt, "island-panel-search").role, "dialog");
    assert!(
        element(&rt, "search-result-0")
            .label
            .as_deref()
            .unwrap_or_default()
            .contains("Aurora Notes")
    );
    assert!(rt.find("search-result-0").is_some());
    assert!(element(&rt, "search-section-apps").key.is_some());
    assert_eq!(element(&rt, "search-results").role, "listbox");
    assert!(rt.find("search-footer-hints").is_some());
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
    // The two resolved Start pins fill the pinned grid; the four running apps
    // fill the two-column recommended list.
    for index in [0, 1] {
        assert!(
            rt.elements()
                .iter()
                .any(|element| element.key.as_deref() == Some(&format!("start-app-{index}"))),
            "the pinned grid draws pin {index}"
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
fn the_app_menu_draws_windows_standard_rows_and_pin_toggles() {
    let mut state = islands();
    let frame = super::islands::frame(&state);
    let id = state.apps.snapshot.apps[0].id.clone();
    state.menu = Some(MenuState {
        x: frame.middle.center_x(),
        y: frame.middle.y,
        app: Some(id.clone()),
    });
    let mut rt = runtime(state);
    for key in [
        "app-menu",
        "app-menu-header",
        "app-menu-section-0",
        "app-menu-jump-0",
        "app-menu-runas",
        "app-menu-location",
        "app-menu-pin-dock",
        "app-menu-pin-start",
        "app-menu-properties",
        "app-menu-fit",
        "app-menu-close",
        "app-menu-endtask",
    ] {
        assert!(rt.find(key).is_some(), "the app menu draws {key}");
    }
    assert!(!rt.state.apps.is_pinned(&id));
    press(&mut rt, "app-menu-pin-dock");
    assert!(rt.state.apps.is_pinned(&id));
    assert!(rt.state.menu.is_none(), "a pin action closes the menu");
    assert!(rt.find("app-menu").is_none());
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
    press(&mut rt, "control-wifi-icon");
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
    rt.update(|_, tx| tx.focus_when_shown("control-brightness-down", false));
    rt.frame(0.0);
    rt.key(KeyEvent {
        key: Key::Text(String::from(" ")),
        mods: Mods::default(),
    });
    rt.frame(0.0);
    assert_eq!(
        bright_rx.try_recv().expect("one brightness command"),
        BrightnessCommand::SetPercent(64)
    );
}

#[test]
fn opening_quick_settings_requests_one_media_refresh() {
    let mut state = islands();
    let (tx, rx) = mpsc::channel();
    state.tray.media_tx = Some(tx);
    let mut rt = runtime(state);
    press(&mut rt, "island-volume");
    assert_eq!(rt.state.flyout.kind(), Some(FlyoutKind::QuickSettings));
    assert_eq!(rx.try_recv(), Ok(MediaCommand::Refresh));
    assert!(rx.try_recv().is_err(), "opening sends exactly one refresh");
}

#[test]
fn opening_quick_settings_requests_one_network_refresh() {
    let mut state = islands();
    let (tx, rx) = mpsc::channel();
    state.tray.network_tx = Some(tx);
    let mut rt = runtime(state);
    press(&mut rt, "island-volume");
    assert_eq!(rt.state.flyout.kind(), Some(FlyoutKind::QuickSettings));
    assert_eq!(
        rx.try_recv(),
        Ok(openotch_platform::network::NetworkCommand::Refresh)
    );
    assert!(
        rx.try_recv().is_err(),
        "opening sends exactly one network refresh"
    );

    let mut state = islands();
    let (tx, rx) = mpsc::channel();
    state.tray.network_tx = Some(tx);
    let mut rt = runtime(state);
    press(&mut rt, "island-start");
    assert!(rx.try_recv().is_err(), "Start never refreshes Ethernet");
}

#[test]
fn opening_start_does_not_request_media() {
    let mut state = islands();
    let (tx, rx) = mpsc::channel();
    state.tray.media_tx = Some(tx);
    let mut rt = runtime(state);
    press(&mut rt, "island-start");
    assert_eq!(rt.state.flyout.kind(), Some(FlyoutKind::Start));
    assert!(rx.try_recv().is_err(), "Start is not a media surface");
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
    for key in ["control-volume-fill", "control-brightness-fill"] {
        let fill = element(&rt, key).rect;
        assert!(
            fill[0] >= panel[0] - 0.5 && fill[0] + fill[2] <= panel[0] + panel[2] + 0.5,
            "{key} at 100% must stay inside the panel: fill {fill:?}, panel {panel:?}"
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
            .any(|element| element.text.as_deref() == Some("December 2026"))
    );
    assert!(
        rt.elements()
            .iter()
            .any(|element| element.key.as_deref() == Some("centre-today"))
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
    let state = islands();
    let strip = super::islands::strip_of(&state);
    let metrics = strip.metrics;
    let margin = super::geometry::dock_overflow_margin(&metrics);
    let pointer = super::islands::middle_slot_pointer(&state, 2, 6);
    let (slot, centre) = super::islands::middle_pointer_slot(&strip, pointer, 6)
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
        peak_art > rest_art * 1.15,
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
fn ios_island_artwork_is_centred_and_the_running_dot_clears_it() {
    let state = islands();
    let visible = state.apps.ordered();
    let rt = runtime(state);
    let middle = element(&rt, "island-middle").rect;
    let plate_centre = middle[1] + middle[3] / 2.0;
    let mut dots = 0;
    for (slot, &index) in visible.iter().enumerate() {
        let app = &rt.state.apps.snapshot.apps[index];
        let tile = element(&rt, &format!("island-app-{slot}")).rect;
        let artwork = element(&rt, &format!("island-artwork-{slot}")).rect;
        let tile_centre_y = tile[1] + tile[3] / 2.0;
        let artwork_centre_y = artwork[1] + artwork[3] / 2.0;
        assert!(
            (artwork_centre_y - plate_centre).abs() <= 0.5,
            "slot {slot} artwork centre {artwork_centre_y} must equal the plate centre {plate_centre}"
        );
        assert!(
            (tile_centre_y - plate_centre).abs() <= 0.5,
            "slot {slot} tile centre {tile_centre_y} must equal the plate centre {plate_centre}"
        );
        assert!(
            (tile[2] - tokens::BAR_ISLAND_TILE).abs() <= 0.5
                && (tile[3] - tokens::BAR_ISLAND_TILE).abs() <= 0.5,
            "slot {slot} keeps its 40x40 slot: {tile:?}"
        );
        assert!(
            (artwork[3] - tokens::BAR_ISLAND_ICON).abs() <= 0.5,
            "slot {slot} artwork stays 28 pt: {artwork:?}"
        );
        assert!(
            (artwork[0] + artwork[2] / 2.0 - (tile[0] + tile[2] / 2.0)).abs() <= 0.5,
            "slot {slot} artwork stays centred in its ring"
        );
        if app.running || app.foreground {
            dots += 1;
            let dot = element(&rt, &format!("island-dot-{slot}")).rect;
            let gap = dot[1] - (artwork[1] + artwork[3]);
            assert!(
                gap >= tokens::BAR_ISLAND_DOT_GAP - 0.01,
                "slot {slot} dot overlaps the artwork: gap {gap}"
            );
            assert!(
                (dot[0] + dot[2] / 2.0 - (artwork[0] + artwork[2] / 2.0)).abs() <= 0.5,
                "slot {slot} dot stays centred under the artwork"
            );
            assert!(
                dot[1] >= middle[1] && dot[1] + dot[3] <= middle[1] + middle[3],
                "slot {slot} dot stays inside the plate: {dot:?} vs {middle:?}"
            );
            assert!(
                (dot[2] - tokens::BAR_ISLAND_DOT).abs() <= 0.5
                    && (dot[3] - tokens::BAR_ISLAND_DOT).abs() <= 0.5,
                "slot {slot} dot keeps its token size: {dot:?}"
            );
        }
    }
    assert!(
        dots > 0,
        "the fixture must exercise at least one running dot"
    );

    // At the magnification peak the ring scales with the artwork, the dot stays
    // clear and inside the plate, and the label sits 8 pt above the artwork.
    for slot in 0..visible.len() {
        let mut state = islands();
        state.hovered = Some(visible[slot]);
        state.pointer_x = Some(super::islands::middle_slot_pointer(
            &state,
            slot,
            visible.len(),
        ));
        let rt = runtime(state);
        let middle = element(&rt, "island-middle").rect;
        let tile = element(&rt, &format!("island-app-{slot}")).rect;
        let artwork = element(&rt, &format!("island-artwork-{slot}")).rect;
        let dot = element(&rt, &format!("island-dot-{slot}")).rect;
        let label = element(&rt, "island-magnify-label").rect;
        let scale = tile[2] / tokens::BAR_ISLAND_TILE;
        assert!(
            scale > tokens::BAR_ISLAND_PEAK_FACTOR - 0.1
                && scale <= tokens::BAR_ISLAND_PEAK_FACTOR + 0.01,
            "slot {slot} peaks near 1.2x, got {scale}"
        );
        assert!(
            (tile[2] - tile[3]).abs() <= 0.5,
            "slot {slot} peak tile stays square: {tile:?}"
        );
        assert!(
            (artwork[3] - tokens::BAR_ISLAND_ICON * scale).abs() <= 0.5,
            "slot {slot} artwork scales with its tile: {artwork:?} at {scale}x"
        );
        let tile_centre_x = tile[0] + tile[2] / 2.0;
        let tile_centre_y = tile[1] + tile[3] / 2.0;
        let artwork_centre_x = artwork[0] + artwork[2] / 2.0;
        let artwork_centre_y = artwork[1] + artwork[3] / 2.0;
        assert!(
            (tile_centre_x - artwork_centre_x).abs() <= 0.5
                && (tile_centre_y - artwork_centre_y).abs() <= 0.5,
            "slot {slot} ring stays centred on the scaled artwork"
        );
        let gap = dot[1] - (artwork[1] + artwork[3]);
        assert!(
            gap >= tokens::BAR_ISLAND_DOT_GAP - 0.01,
            "slot {slot} peak dot overlaps the artwork: gap {gap}"
        );
        assert!(
            (dot[0] + dot[2] / 2.0 - artwork_centre_x).abs() <= 0.5,
            "slot {slot} peak dot stays centred under the artwork"
        );
        assert!(
            dot[1] >= middle[1] && dot[1] + dot[3] <= middle[1] + middle[3],
            "slot {slot} peak dot stays inside the plate: {dot:?} vs {middle:?}"
        );
        assert!(
            (dot[2] - tokens::BAR_ISLAND_DOT).abs() <= 0.5
                && (dot[3] - tokens::BAR_ISLAND_DOT).abs() <= 0.5,
            "slot {slot} peak dot keeps its token size: {dot:?}"
        );
        assert!(
            (artwork[1] - (label[1] + label[3]) - tokens::BAR_PANEL_ANCHOR_GAP).abs() <= 0.5,
            "slot {slot} label must sit 8 pt above the artwork: label {label:?}, artwork {artwork:?}"
        );
    }

    // The strip row is shared with Material, whose 56 x 52 slot fills its
    // 52 pt plate. Centring the row must leave every Material slot rect unchanged and
    // must not introduce the iOS-only artwork or dot keys.
    let material = runtime(material_islands());
    let material_middle = element(&material, "island-middle").rect;
    let material_centre = material_middle[1] + material_middle[3] / 2.0;
    assert!(
        keyed(&material, "island-artwork-").is_empty()
            && keyed(&material, "island-dot-").is_empty(),
        "the iOS-only artwork and dot keys stay out of Material"
    );
    for slot in 0..material.state.apps.ordered().len() {
        let tile = element(&material, &format!("island-app-{slot}")).rect;
        assert!(
            (tile[3] - tokens::M3E_ISLAND_HEIGHT).abs() <= 0.5,
            "Material slot {slot} fills the 52 pt plate: {tile:?}"
        );
        assert!(
            (tile[1] + tile[3] / 2.0 - material_centre).abs() <= 0.5,
            "Material slot {slot} stays centred in its plate: {tile:?} vs {material_centre}"
        );
    }
}

#[test]
fn the_preview_scene_puts_the_peak_under_the_pointer_and_names_its_app() {
    let mut state = islands();
    let visible = state.apps.ordered();
    state.hovered = visible.get(1).copied();
    state.pointer_x = Some(super::islands::middle_slot_pointer(
        &state,
        1,
        visible.len(),
    ));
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
        peak > tokens::BAR_ISLAND_TILE * (tokens::BAR_ISLAND_PEAK_FACTOR - 0.1)
            && peak <= tokens::BAR_ISLAND_TILE * tokens::BAR_ISLAND_PEAK_FACTOR + 0.01,
        "the peak tile stays under the 1.2x plate fit, got {peak}"
    );
}

#[test]
fn reduced_motion_anchors_the_preview_on_the_resting_slot() {
    let mut state = islands();
    state.reduce_motion = true;
    let visible = state.apps.ordered();
    let slot = 1;
    state.hovered = visible.get(slot).copied();
    state.pointer_x = Some(super::islands::middle_slot_pointer(&state, slot, visible.len()) + 15.0);
    let rt = runtime(state);
    let middle = element(&rt, "island-middle").rect;
    let middle_rect = super::geometry::Rect::new(middle[0], middle[1], middle[2], middle[3]);
    let expected_center =
        super::islands::middle_slot_center(&rt.state, middle_rect, slot, visible.len());
    let preview = element(&rt, "island-preview").rect;
    let center = preview[0] + preview[2] / 2.0;
    assert!(
        (center - expected_center).abs() <= 1.0,
        "the resting preview must anchor on the slot, got {center} vs {expected_center}"
    );
}

#[test]
fn start_search_enter_runs_the_selected_primary_action_once() {
    let mut state = islands();
    let (tx, rx) = mpsc::sync_channel(4);
    state.search_action_tx = Some(tx);
    seed_search(&mut state, "note");
    let frame = super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
    let mut rt = runtime(state);
    rt.update(|_, tx| tx.focus_when_shown("start-search-field", false));
    rt.frame(0.0);
    assert!(element(&rt, "start-search-field").focused);
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::default(),
    });
    rt.frame(0.0);
    match rx.try_recv() {
        Ok(SearchActionCommand::Execute(request)) => {
            assert_eq!(
                request.action,
                openotch_platform::search::SearchAction::Open
            );
            assert!(
                request.id.0 > 0,
                "action ids are process-global and monotonic"
            );
        }
        other => panic!("expected one Open action request, got {other:?}"),
    }
    assert!(
        rx.try_recv().is_err(),
        "Enter must run once, not once from the input key and again from submit"
    );
    assert!(!rt.state.flyout.is_open());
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
fn ios_island_plates_use_liquid_glass_native_material_and_fixture_blur() {
    let mut state = islands();
    state.fixture_glass_blur = crate::glass::FIXTURE_GLASS_BLUR;
    let mut rt = Runtime::new(
        state,
        super::view::view,
        (TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    for key in ["island-left", "island-middle", "island-right"] {
        let plate = element(&rt, key);
        assert_eq!(
            plate.fill,
            ios_tokens::IOS_DOCK_GLASS_FALLBACK,
            "{key} headless paints the dense glass fallback"
        );
        assert_eq!(
            plate.backdrop_blur,
            crate::glass::FIXTURE_GLASS_BLUR,
            "{key} frosts the fixture wallpaper behind the plate"
        );
        assert_eq!(
            plate.border_color,
            Some(ios_tokens::IOS_DOCK_RIM_TOP),
            "{key} uses the top stop of the gradient glass rim"
        );
    }
    assert!(
        rt.system_materials().is_empty(),
        "headless draws no native material"
    );

    rt.set_window_backdrop_supported(WindowBackdrop::Acrylic, true);
    rt.frame(0.0);
    // The fill change animates from the dense fallback to the translucent tint.
    for _ in 0..240 {
        rt.frame(1.0 / 120.0);
    }
    let plate = element(&rt, "island-left");
    assert_eq!(
        plate.fill,
        ios_tokens::IOS_GLASS_TINT,
        "native plates keep the translucent dark tint"
    );
    assert!(plate.fill.a < 0.5, "the native fill stays translucent");
    let draws = rt.system_materials();
    assert!(
        !draws.is_empty()
            && draws
                .iter()
                .all(|draw| draw.material == openotch_ui::rune::SystemMaterial::Glass),
        "every island plate requests Rune Glass"
    );
    let params = draws[0].params();
    assert_eq!(
        params.get_saturation(),
        Some(ios_tokens::IOS_DOCK_SATURATION)
    );
    assert_eq!(
        params.get_tint_opacity(),
        Some(ios_tokens::IOS_DOCK_TINT_OPACITY)
    );
    assert_eq!(
        params.get_luminosity_opacity(),
        Some(ios_tokens::IOS_DOCK_LUMINOSITY)
    );
    assert_eq!(
        params.get_luminosity_opacity(),
        Some(ios_tokens::IOS_GLASS_LUMINOSITY),
        "island plates share the tuned low-luminosity glass params"
    );
    assert_eq!(
        ios_tokens::IOS_DOCK_GLASS_TOP,
        ios_tokens::IOS_GLASS_GRADIENT_TOP,
        "the island plate gradient is dark glass, not a white tint"
    );
    assert_eq!(
        ios_tokens::IOS_DOCK_GLASS_BOTTOM,
        ios_tokens::IOS_GLASS_GRADIENT_BOTTOM
    );
    const {
        assert!(ios_tokens::IOS_DOCK_GLASS_TOP.r < 0.05);
        assert!(ios_tokens::IOS_DOCK_GLASS_TOP.g < 0.05);
        assert!(ios_tokens::IOS_DOCK_GLASS_TOP.b < 0.05);
        assert!((ios_tokens::IOS_DOCK_GLASS_TOP.a - 0.55).abs() < 0.001);
        assert!((ios_tokens::IOS_DOCK_GLASS_BOTTOM.a - 0.66).abs() < 0.001);
        assert!((ios_tokens::IOS_DOCK_GLASS_FALLBACK.a - 0.75).abs() < 0.001);
    }
    let luma = |c: openotch_ui::rune::Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
    let haze = openotch_ui::haze_tokens::HAZE_GLASS_FALLBACK;
    assert!(
        luma(ios_tokens::IOS_DOCK_GLASS_FALLBACK) < luma(haze)
            && ios_tokens::IOS_DOCK_GLASS_FALLBACK.a > haze.a,
        "the island fallback is darker and denser than the Haze body"
    );
    assert!(
        luma(ios_tokens::IOS_DOCK_GLASS_TOP) < luma(haze)
            && luma(ios_tokens::IOS_DOCK_GLASS_BOTTOM) < luma(haze),
        "the island plate gradient is deep dark glass, darker than Haze"
    );
}

fn island_leave_delay_ms(theme: Theme) -> u64 {
    if theme == Theme::Ios {
        tokens::BAR_IOS_AUTO_HIDE_MS
    } else {
        tokens::BAR_AUTO_HIDE_MS
    }
}

#[test]
fn auto_hide_band_peeks_after_the_leave_delay_when_the_pointer_leaves_the_dock() {
    for theme in [Theme::Ios, Theme::Material] {
        let mut state = themed_islands(theme);
        state.auto_hide = true;
        let mut rt = runtime(state);
        let middle = element(&rt, "island-middle").rect;
        let (ix, iy) = (middle[0] + middle[2] / 2.0, middle[1] + middle[3] / 2.0);
        rt.pointer_move(ix, iy);
        rt.frame(0.0);
        assert_eq!(
            rt.state.visibility,
            State::Shown,
            "{theme:?}: hovering the dock keeps it shown"
        );
        let delay = island_leave_delay_ms(theme);
        // The empty overlay area above the dock band is inside the window but
        // outside the band: the bar must still show before the delay, then
        // peek after it.
        rt.pointer_move(TEST_WIDTH / 2.0, middle[1] - 80.0);
        rt.frame(0.0);
        assert_eq!(
            rt.state.visibility,
            State::Shown,
            "{theme:?}: empty band area stays shown before the leave delay"
        );
        rt.frame((delay as f64 - 60.0) / 1000.0);
        assert_eq!(
            rt.state.visibility,
            State::Shown,
            "{theme:?}: still shown inside the leave delay"
        );
        rt.frame(0.1);
        assert_eq!(
            rt.state.visibility,
            State::Peek,
            "{theme:?}: leaving into the empty area above the dock peeks after {delay} ms"
        );

        // The bottom edge trigger reveals it again; resting in the bottom
        // margin stays inside the band instead of bouncing back to Peek.
        let edge = element(&rt, "island-edge").rect;
        let (ex, ey) = (edge[0] + edge[2] / 2.0, edge[1] + edge[3] / 2.0);
        rt.pointer_move(ex, ey);
        rt.frame(0.0);
        rt.frame(0.0);
        assert_eq!(
            rt.state.visibility,
            State::Shown,
            "{theme:?}: the bottom edge trigger reveals the dock"
        );
        rt.frame(0.2);
        assert_eq!(
            rt.state.visibility,
            State::Shown,
            "{theme:?}: the bottom margin is inside the hover band"
        );

        // Leaving the window entirely behaves the same as the empty interior.
        rt.pointer_move(ix, iy);
        rt.frame(0.0);
        assert_eq!(rt.state.visibility, State::Shown);
        rt.pointer_move(-40.0, -40.0);
        rt.frame(0.0);
        assert_eq!(
            rt.state.visibility,
            State::Shown,
            "{theme:?}: leaving the window waits out the delay"
        );
        rt.frame(delay as f64 / 1000.0 + 0.01);
        assert_eq!(
            rt.state.visibility,
            State::Peek,
            "{theme:?}: leaving the window peeks after the delay"
        );
    }
}

#[test]
fn peek_stays_peek_over_the_empty_band_and_reveals_only_from_the_bottom_edge() {
    for theme in [Theme::Ios, Theme::Material] {
        let mut state = themed_islands(theme);
        state.auto_hide = true;
        state.visibility = State::Peek;
        let frame = super::islands::frame(&state);
        let mut rt = runtime(state);
        assert!(rt.find("island-edge").is_some());
        assert!(
            rt.find("island-middle").is_none(),
            "{theme:?}: Peek mounts only the bottom edge trigger"
        );
        rt.pointer_move(frame.middle.center_x(), frame.middle.y - 20.0);
        rt.frame(0.0);
        rt.frame(0.6);
        assert_eq!(
            rt.state.visibility,
            State::Peek,
            "{theme:?}: the empty band area never reveals a peeked dock"
        );
        let edge = element(&rt, "island-edge").rect;
        rt.pointer_move(edge[0] + edge[2] / 2.0, edge[1] + edge[3] / 2.0);
        rt.frame(0.0);
        rt.frame(0.0);
        assert_eq!(
            rt.state.visibility,
            State::Shown,
            "{theme:?}: the bottom edge trigger reveals the dock"
        );
        assert!(
            rt.find("island-middle").is_some(),
            "{theme:?}: the revealed dock mounts the islands again"
        );
    }
}

#[test]
fn pressing_an_app_tile_then_leaving_still_peeks_after_the_leave_delay() {
    for theme in [Theme::Ios, Theme::Material] {
        let mut state = themed_islands(theme);
        state.auto_hide = true;
        let mut rt = runtime(state);
        let tile = element(&rt, "island-app-0").rect;
        let (tx, ty) = (tile[0] + tile[2] / 2.0, tile[1] + tile[3] / 2.0);
        rt.pointer_move(tx, ty);
        rt.frame(0.0);
        rt.pointer_down(tx, ty);
        rt.pointer_up(tx, ty);
        rt.frame(0.0);
        assert_eq!(
            rt.state.visibility,
            State::Shown,
            "{theme:?}: pressing an app tile keeps the dock shown"
        );
        let frame = super::islands::frame(&rt.state);
        rt.pointer_move(frame.middle.center_x(), frame.middle.y - 40.0);
        rt.frame(0.0);
        assert_eq!(
            rt.state.visibility,
            State::Shown,
            "{theme:?}: still shown before the leave delay"
        );
        let delay = island_leave_delay_ms(theme);
        rt.frame(delay as f64 / 1000.0 + 0.01);
        assert_eq!(
            rt.state.visibility,
            State::Peek,
            "{theme:?}: a press does not cancel the leave delay; the dock peeks after {delay} ms"
        );
    }
}

#[test]
fn every_island_scene_is_named_and_reusable() {
    let spec = super::island_app_spec();
    let names: Vec<_> = spec.scenes.iter().map(|(name, _)| *name).collect();
    for name in [
        "taskbar-islands",
        "taskbar-islands-start",
        "taskbar-islands-start-pinned-many",
        "taskbar-islands-start-all",
        "taskbar-islands-start-recommended-many",
        "taskbar-islands-start-focus",
        "taskbar-islands-start-account",
        "taskbar-islands-search",
        "taskbar-islands-search-empty",
        "taskbar-islands-power-menu",
        "taskbar-islands-control",
        "taskbar-islands-control-media",
        "taskbar-islands-control-mixed",
        "taskbar-islands-control-unavailable",
        "taskbar-islands-control-status",
        "taskbar-islands-notifications",
        "taskbar-islands-notifications-many",
        "taskbar-islands-notifications-empty",
        "taskbar-islands-notifications-denied",
        "taskbar-islands-calendar",
        "taskbar-islands-preview",
        "taskbar-islands-preview-many",
        "taskbar-islands-preview-unavailable",
        "taskbar-islands-menu",
        "taskbar-islands-secondary",
        "taskbar-islands-peek",
        "taskbar-islands-overflow",
        "taskbar-haze-islands",
        "taskbar-haze-islands-peek",
        "taskbar-haze-islands-secondary",
        "taskbar-haze-islands-start",
        "taskbar-haze-islands-start-pinned-many",
        "taskbar-haze-islands-start-all",
        "taskbar-haze-islands-start-recommended-many",
        "taskbar-haze-islands-start-focus",
        "taskbar-haze-islands-start-account",
        "taskbar-haze-islands-search",
        "taskbar-haze-islands-search-empty",
        "taskbar-haze-islands-power-menu",
        "taskbar-haze-islands-menu",
        "taskbar-haze-islands-preview",
        "taskbar-haze-islands-overflow",
        "taskbar-haze-islands-control",
        "taskbar-haze-islands-control-media",
        "taskbar-haze-islands-control-mixed",
        "taskbar-haze-islands-control-unavailable",
        "taskbar-haze-islands-control-status",
        "taskbar-haze-islands-notifications",
        "taskbar-haze-islands-calendar",
        "taskbar-haze-islands-notifications-many",
        "taskbar-haze-islands-notifications-empty",
        "taskbar-haze-islands-notifications-denied",
    ] {
        assert!(names.contains(&name), "missing scene {name}");
    }
}

/// A deterministic Material three-island state wide enough for the fixture.
fn material_islands() -> BarState {
    let mut state = BarState {
        theme: Theme::Material,
        accent: tokens::MATERIAL_SECONDARY,
        visibility: State::Shown,
        islands: true,
        apps: BarApps::fixture(),
        tray: BarTray::fixture(),
        edge_inset: tokens::BAR_ISLAND_MARGIN,
        bar_width: TEST_WIDTH,
        taskbar_tray: true,
        ..BarState::default()
    };
    state.sync_start_pins(&BarApps::fixture_base_start_pins());
    state
}

/// Every element whose key starts with `prefix`.
fn keyed(rt: &Runtime<BarState>, prefix: &str) -> Vec<ElementInfo> {
    rt.elements()
        .into_iter()
        .filter(|element| {
            element
                .key
                .as_deref()
                .is_some_and(|key| key.starts_with(prefix))
        })
        .collect()
}

#[test]
fn material_is_three_56_plates_on_one_baseline() {
    let rt = runtime(material_islands());
    let left = element(&rt, "island-left").rect;
    let middle = element(&rt, "island-middle").rect;
    let right = element(&rt, "island-right").rect;
    assert_eq!(left[3], 52.0, "the left plate is 52 high: {left:?}");
    assert_eq!(middle[3], 52.0, "the middle plate is 52 high: {middle:?}");
    assert_eq!(right[3], 52.0, "the right plate is 52 high: {right:?}");
    assert_eq!(left[1], middle[1], "left and middle share a baseline");
    assert_eq!(middle[1], right[1], "middle and right share a baseline");
    let bottom = tokens::BAR_ISLAND_WINDOW_HEIGHT - tokens::BAR_ISLAND_MARGIN;
    for (name, rect) in [("left", left), ("middle", middle), ("right", right)] {
        assert!(
            (rect[1] + rect[3] - bottom).abs() <= 0.5,
            "the {name} plate bottom is 8 above the display: {rect:?}"
        );
    }
    assert_eq!(left[2], 300.0, "the left plate uses the island width");
    assert_eq!(
        right[2],
        tokens::M3E_ISLAND_RIGHT_WIDTH_OVERFLOW,
        "the right plate uses the content-fit width with the overflow chevron"
    );
    assert!(
        (middle[2] - (16.0 + 6.0 * 56.0 + 5.0 * 4.0)).abs() <= 0.5,
        "the middle plate is pad plus six 56 pt slots on 4 pt gaps: {middle:?}"
    );
}

#[test]
fn material_middle_is_centred_and_never_overlaps() {
    let rt = runtime(material_islands());
    let left = element(&rt, "island-left").rect;
    let middle = element(&rt, "island-middle").rect;
    let right = element(&rt, "island-right").rect;
    assert!(!overlaps(left, middle), "left and middle overlap");
    assert!(!overlaps(middle, right), "middle and right overlap");
    assert!(left[0] + left[2] <= middle[0]);
    assert!(middle[0] + middle[2] <= right[0]);
    assert!(
        (middle[0] + middle[2] / 2.0 - TEST_WIDTH / 2.0).abs() <= 1.0,
        "the middle plate is centred on the display: {middle:?}"
    );
}

#[test]
fn narrow_display_drops_the_search_field() {
    let mut state = material_islands();
    state.apps = BarApps::default();
    state.bar_width = tokens::M3E_ISLAND_NARROW_DISPLAY - 1.0;
    let narrow_width = state.bar_width;
    let island = state.tokens().islands();
    let plate = super::islands::IslandPlate::of(state.theme);
    let metrics = super::islands::metrics(&state, &island, plate);
    assert_eq!(
        metrics.left_width, 56.0,
        "the narrow left plate drops the search affordance and keeps Start"
    );
    assert_eq!(metrics.right_width, 144.0, "the secondary right plate");
    assert_eq!(
        metrics.middle_width, 0.0,
        "351 pt is below the three-plate band, so the middle is dropped"
    );
    let frame = super::islands::frame(&state);
    for (name, rect) in [
        ("left", frame.left),
        ("middle", frame.middle),
        ("right", frame.right),
    ] {
        assert!(
            rect.width >= 0.0 && rect.height >= 0.0 && rect.x >= 0.0 && rect.y >= 0.0,
            "the {name} plate has no negative rect: {rect:?}"
        );
        assert!(rect.is_finite(), "the {name} plate stays finite: {rect:?}");
    }
    assert_eq!(frame.middle.width, 0.0, "the dropped middle owns no paint");
    assert!(
        frame.left.right() <= frame.right.x,
        "the two side plates never overlap: {frame:?}"
    );
    let rt = runtime_sized(state, narrow_width, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    assert!(
        keyed(&rt, "island-search").is_empty(),
        "the narrow display drops the search field"
    );
    assert!(
        keyed(&rt, "island-middle").is_empty() && keyed(&rt, "island-app-").is_empty(),
        "the dropped middle plate paints no strip"
    );
    assert_eq!(element(&rt, "island-start").rect[2], 48.0);
    for key in ["island-wifi", "island-volume", "island-bell"] {
        assert!(
            keyed(&rt, key).is_empty(),
            "the narrow right plate drops the status target {key}"
        );
    }
    let right = element(&rt, "island-right").rect;
    let battery = element(&rt, "island-battery").rect;
    let clock = element(&rt, "island-clock").rect;
    assert!(
        battery[0] >= right[0] + 4.0,
        "the battery stays inside the narrow right plate: {battery:?} vs {right:?}"
    );
    assert!(
        clock[0] + clock[2] <= right[0] + right[2] - 4.0,
        "the clock stays inside the narrow right plate: {clock:?} vs {right:?}"
    );
}

#[test]
fn material_hovered_slot_scales_by_bar_magnify_without_moving_layout() {
    let mut state = material_islands();
    let visible = state.apps.ordered();
    let slot = 1.min(visible.len().saturating_sub(1));
    let index = visible.get(slot).copied().expect("a visible Material app");
    state.hovered = Some(index);
    state.pointer_x = Some(super::islands::middle_slot_pointer(
        &state,
        slot,
        visible.len(),
    ));
    let mut rt = runtime(state);
    // The layout box stays at rest while the hovered slot scales, so sibling
    // slots and the preview anchor never move.
    for _ in 0..90 {
        rt.frame(1.0 / 120.0);
    }
    let tiles = keyed(&rt, "island-app-");
    assert!(!tiles.is_empty(), "the strip paints its slots");
    let hovered_key = format!("island-app-{slot}");
    let hovered = element(&rt, &hovered_key);
    assert!(
        (hovered.scale - tokens::BAR_MAGNIFY).abs() <= 0.005,
        "the hovered Material slot magnifies by BAR_MAGNIFY: {}",
        hovered.scale
    );
    assert!(
        (hovered.rect[2] - 56.0 * tokens::BAR_MAGNIFY).abs() <= 0.5,
        "the hovered slot paints 1.12x its 56 pt box: {:?}",
        hovered.rect
    );
    for other in tiles
        .iter()
        .filter(|tile| tile.key.as_deref() != Some(hovered_key.as_str()))
    {
        assert!(
            (other.scale - 1.0).abs() <= 0.001,
            "unhovered Material slots stay at rest: {}",
            other.scale
        );
        assert!(
            (other.rect[2] - 56.0).abs() <= 0.5 && (other.rect[3] - 52.0).abs() <= 0.5,
            "unhovered slots keep their resting 56 x 52 box: {:?}",
            other.rect
        );
    }
    // The resting pitch is unchanged: the next slot keeps its layout origin,
    // so the hovered slot's painted centre stays the preview anchor.
    let next_key = format!("island-app-{}", slot + 1);
    if let Some(next) = rt
        .elements()
        .into_iter()
        .find(|tile| tile.key.as_deref() == Some(next_key.as_str()))
    {
        let mut frame_state = rt.state.clone();
        frame_state.hovered = None;
        let frame = super::islands::frame(&frame_state);
        let resting_centre =
            super::islands::middle_slot_center(&frame_state, frame.middle, slot + 1, visible.len());
        assert!(
            (next.rect[0] + next.rect[2] / 2.0 - resting_centre).abs() <= 0.6,
            "the next slot stays at its resting centre: {next:?} vs {resting_centre}"
        );
    }
}

#[test]
fn material_hover_layer_is_persistent_and_tweens_without_overshoot() {
    let state = material_islands();
    let frame = super::islands::frame(&state);
    let visible = state.apps.ordered();
    let foreground = state.apps.foreground().expect("foreground app");
    let slot = visible
        .iter()
        .position(|&candidate| candidate != foreground)
        .expect("a non-foreground slot");
    let index = visible[slot];
    let centre_x = super::islands::middle_slot_center(&state, frame.middle, slot, visible.len());
    let y = frame.middle.y + frame.middle.height / 2.0;
    let mut rt = runtime(state);

    // Every non-foreground slot owns its hover layer even while idle.
    let idle = keyed(&rt, "island-slot-layer-");
    assert_eq!(
        idle.len(),
        visible.len().saturating_sub(1),
        "one persistent hover layer per non-foreground slot"
    );
    for layer in &idle {
        assert_eq!(
            layer.opacity, 0.0,
            "idle hover layers are fully transparent"
        );
        assert_eq!(
            (layer.rect[2], layer.rect[3]),
            (tokens::M3E_NAV_INDICATOR_W, tokens::M3E_NAV_INDICATOR_H),
            "the hover layer is the same compact chip as the indicator: {:?}",
            layer.rect
        );
        assert!(
            (layer.radius - tokens::M3E_DOCK_CHIP_RADIUS).abs() <= 0.01,
            "the hover chip is r14, never the old capsule: {}",
            layer.radius
        );
    }

    let key = format!("island-slot-layer-{slot}");
    rt.pointer_move(centre_x, y);
    rt.frame(0.0);
    assert_eq!(rt.state.hovered, Some(index), "pointer hovers the slot");
    let start = element(&rt, &key).opacity;
    assert!(start < 1.0, "the layer starts transparent: {start}");
    let mut previous = start;
    for _ in 0..18 {
        rt.frame(1.0 / 120.0);
        let opacity = element(&rt, &key).opacity;
        assert!(
            (0.0..=1.0).contains(&opacity),
            "no spring overshoot above 1.0: {opacity}"
        );
        assert!(
            opacity + 1e-4 >= previous,
            "hover fade is monotonic: {previous} -> {opacity}"
        );
        previous = opacity;
    }
    assert!(
        (previous - 1.0).abs() <= 0.01,
        "the 130 ms tween lands on 1.0: {previous}"
    );
    let settled = element(&rt, &key).opacity;

    // Leaving the slot fades the same persistent element out with no jump.
    rt.pointer_move(4.0, 4.0);
    rt.frame(0.0);
    assert_eq!(rt.state.hovered, None);
    let leaving = element(&rt, &key).opacity;
    assert!(
        leaving <= settled + 1e-3,
        "leaving never pops above the settled opacity"
    );
    for _ in 0..18 {
        rt.frame(1.0 / 120.0);
        let opacity = element(&rt, &key).opacity;
        assert!(
            (0.0..=leaving + 1e-3).contains(&opacity),
            "fade out never jumps above its start: {opacity}"
        );
    }
    assert!(
        element(&rt, &key).opacity <= 0.01,
        "the layer fades back to transparent"
    );
}

#[test]
fn material_indicator_is_only_on_the_foreground_app() {
    let state = material_islands();
    let foreground = state
        .apps
        .foreground()
        .expect("the fixture has a foreground app");
    let order = state.apps.ordered();
    let slot = order
        .iter()
        .position(|&index| index == foreground)
        .expect("the foreground app is in the strip");
    let rt = runtime(state);
    let indicators = keyed(&rt, "island-indicator");
    assert_eq!(
        indicators.len(),
        1,
        "exactly one filled indicator: {indicators:?}"
    );
    let chip = indicators[0].rect;
    assert_eq!(
        chip[2],
        tokens::M3E_NAV_INDICATOR_W,
        "the indicator is the compact chip width, not the 56 pt slot: {chip:?}"
    );
    assert!(
        chip[2] <= tokens::M3E_NAV_ITEM - 8.0,
        "the chip leaves visible side margins inside the slot: {chip:?}"
    );
    assert_eq!(
        chip[3],
        tokens::M3E_NAV_INDICATOR_H,
        "the chip keeps the 32 pt indicator height: {chip:?}"
    );
    assert!(
        (indicators[0].radius - tokens::M3E_DOCK_CHIP_RADIUS).abs() <= 0.01,
        "the chip is the r14 soft chip, never a capsule: {}",
        indicators[0].radius
    );
    assert!(
        (indicators[0].radius - chip[3] / 2.0).abs() > 1.0,
        "the radius is not half the height"
    );
    let tile = element(&rt, &format!("island-app-{slot}")).rect;
    let left_margin = chip[0] - tile[0];
    let right_margin = tile[0] + tile[2] - (chip[0] + chip[2]);
    assert!(
        left_margin >= 4.0 && (left_margin - right_margin).abs() <= 0.5,
        "the chip is centred with visible side margins: chip {chip:?} in slot {tile:?}"
    );
    assert!(
        (chip[1] + chip[3] / 2.0 - (tile[1] + tile[3] / 2.0)).abs() <= 0.5,
        "the chip is centred in its slot: {chip:?} vs {tile:?}"
    );
}

#[test]
fn material_press_in_the_slot_top_pad_activates() {
    let mut state = material_islands();
    let (tx, rx) = mpsc::sync_channel(4);
    state.apps_tx = Some(tx);
    // Notepad is the foreground app and the pinned first slot.
    let mut rt = runtime(state);
    let tile = element(&rt, "island-app-0").rect;
    let x = tile[0] + tile[2] / 2.0;
    let y = tile[1] + 4.0;
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    match rx.try_recv() {
        Ok(AppsCommand::Activate { hwnd, .. }) => assert_eq!(hwnd, 101),
        other => panic!("expected an activation from the slot's top pad, got {other:?}"),
    }
}

#[test]
fn material_right_plate_has_no_divider_and_even_targets() {
    let rt = runtime(material_islands());
    assert!(
        keyed(&rt, "island-separator").is_empty(),
        "the Material tray draws no divider"
    );
    let mut targets: Vec<_> = [
        "island-wifi",
        "island-volume",
        "island-battery",
        "island-bell",
    ]
    .iter()
    .map(|key| element(&rt, key).rect)
    .collect();
    targets.sort_by(|a, b| a[0].partial_cmp(&b[0]).unwrap_or(std::cmp::Ordering::Equal));
    for window in targets.windows(2) {
        let gap = window[1][0] - (window[0][0] + window[0][2]);
        assert!((gap - 4.0).abs() <= 0.5, "the tray gaps are even: {gap}");
    }
    for target in &targets {
        assert_eq!((target[2], target[3]), (40.0, 40.0), "a 40 pt tray target");
    }
    let clock = element(&rt, "island-clock").rect;
    assert_eq!((clock[2], clock[3]), (84.0, 48.0), "the 84 x 48 clock");
    let bell = element(&rt, "island-bell").rect;
    assert!(
        (clock[0] - (bell[0] + bell[2]) - 12.0).abs() <= 0.5,
        "the status run keeps a 12 pt gap before the clock: bell {bell:?}, clock {clock:?}"
    );
}

#[test]
fn material_clock_is_not_mono() {
    let island = IslandTokens::material();
    assert_eq!(island.clock_text, tokens::M3E_DOCK_CLOCK_TEXT);
    assert_eq!(island.date_text, tokens::M3E_DOCK_DATE_TEXT);
    assert_ne!(
        island.clock_text.family,
        tokens::BAR_CLOCK_TEXT.family,
        "the Material clock is never the mono bar clock"
    );
}

/// One island clock state for the given theme.
fn island_clock_state(theme: Theme) -> BarState {
    let accent = if theme == Theme::Haze {
        tokens::HAZE_ACCENT
    } else {
        tokens::ACCENT_CYAN
    };
    BarState {
        theme,
        accent,
        visibility: State::Shown,
        islands: true,
        apps: BarApps::fixture(),
        tray: BarTray::fixture(),
        edge_inset: tokens::BAR_ISLAND_MARGIN,
        bar_width: TEST_WIDTH,
        taskbar_tray: true,
        ..BarState::default()
    }
}

/// One element whose text equals the label.
fn text_element(rt: &Runtime<BarState>, label: &str) -> ElementInfo {
    rt.elements()
        .into_iter()
        .find(|element| element.text.as_deref() == Some(label))
        .unwrap_or_else(|| panic!("missing text {label:?}"))
}

#[test]
fn island_clocks_align_and_fit_their_content_columns() {
    for theme in [Theme::Ios, Theme::Material, Theme::Haze] {
        let state = island_clock_state(theme);
        let bar = state.tokens().bar();
        let island = state.tokens().islands();
        let rt = runtime(state);
        let clock = element(&rt, "island-clock").rect;
        assert_eq!(clock[2], island.clock_width, "{theme:?}: clock width");
        assert_eq!(
            clock[2],
            if theme == Theme::Ios { 96.0 } else { 84.0 },
            "{theme:?}: content-fit clock column"
        );
        let time = text_element(&rt, "9:41 AM");
        // The Material dock sets its date in small tracked caps; iOS and Haze
        // keep the compact sentence-case date.
        let date = text_element(
            &rt,
            if theme == Theme::Material {
                "SUN, DEC 6"
            } else {
                "Sun, Dec 6"
            },
        );
        match bar.clock_align {
            ClockAlign::Start => {
                assert!(
                    (time.rect[0] - clock[0]).abs() <= 0.5,
                    "{theme:?}: time starts at the column start: {:?} vs {clock:?}",
                    time.rect
                );
                assert!(
                    (date.rect[0] - clock[0]).abs() <= 0.5,
                    "{theme:?}: date starts at the column start: {:?} vs {clock:?}",
                    date.rect
                );
            }
            ClockAlign::Center => {
                let clock_center = clock[0] + clock[2] / 2.0;
                for (name, text) in [("time", &time), ("date", &date)] {
                    let center = text.rect[0] + text.rect[2] / 2.0;
                    assert!(
                        (center - clock_center).abs() <= 0.6,
                        "{theme:?}: {name} is centered: {center} vs {clock_center}"
                    );
                }
            }
        }
        for (name, text) in [("time", &time), ("date", &date)] {
            assert!(
                text.rect[0] >= clock[0] - 0.5
                    && text.rect[0] + text.rect[2] <= clock[0] + clock[2] + 0.5,
                "{theme:?}: {name} stays inside the clock column: {:?} vs {clock:?}",
                text.rect
            );
        }
        let right = element(&rt, "island-right").rect;
        let plate_pad = island.pad;
        assert!(
            (clock[0] + clock[2] - (right[0] + right[2] - plate_pad)).abs() <= 2.0,
            "{theme:?}: the clock ends at the plate padding, not behind dead space: \
             clock {clock:?}, plate {right:?}, pad {plate_pad}"
        );
    }
}

#[test]
fn island_clocks_fit_the_widest_time_and_date_strings() {
    for theme in [Theme::Ios, Theme::Material, Theme::Haze] {
        for scale in [1.0_f32, 1.5] {
            let mut state = island_clock_state(theme);
            state.clock_ampm = String::from("10:38 PM");
            state.date_label = String::from("Wednesday, September 30");
            state.bar_width = if scale > 1.0 { 1280.0 } else { TEST_WIDTH };
            let width = state.bar_width;
            let spec = super::island_app_spec();
            let mut rt = App::new(spec).init(move || state.clone()).headless_runtime(
                (width, tokens::BAR_ISLAND_WINDOW_HEIGHT),
                Env::new(true, scale),
            );
            rt.frame(0.0);
            let clock = element(&rt, "island-clock").rect;
            assert_eq!(
                clock[2],
                if theme == Theme::Ios { 96.0 } else { 84.0 },
                "{theme:?}@{scale}: clock column"
            );
            let time = text_element(&rt, "10:38 PM");
            let date = text_element(
                &rt,
                if theme == Theme::Material {
                    "WED, SEP 30"
                } else {
                    "Wed, Sep 30"
                },
            );
            assert!(!time.text_cut, "{theme:?}@{scale}: time was cut");
            assert!(!date.text_cut, "{theme:?}@{scale}: date was cut");
            for (name, text) in [("time", time), ("date", date)] {
                let size = text
                    .text_size
                    .unwrap_or_else(|| panic!("{theme:?}@{scale}: {name} has no text size"));
                assert!(
                    size[0] <= clock[2] + 0.5,
                    "{theme:?}@{scale}: {name} {size:?} is wider than the {clock:?} clock"
                );
                assert!(
                    text.rect[0] >= clock[0] - 0.5
                        && text.rect[0] + text.rect[2] <= clock[0] + clock[2] + 0.5,
                    "{theme:?}@{scale}: {name} overflows the clock: {:?} vs {clock:?}",
                    text.rect
                );
            }
        }
    }
}

#[test]
fn material_overflow_uses_the_more_glyph() {
    let mut state = material_islands();
    state.apps = BarApps::fixture_overflow();
    state.bar_width = 960.0;
    let rt = runtime(state);
    let overflow = element(&rt, "island-overflow").rect;
    assert_eq!((overflow[2], overflow[3]), (56.0, 52.0));
    assert!(
        !rt.elements()
            .iter()
            .any(|element| element.key.as_deref() == Some("island-running-dot")),
        "the overflow slot carries no running dot"
    );
}

#[test]
fn material_layout_bands_never_overlap() {
    for width in [
        320.0_f32, 351.0, 352.0, 400.0, 500.0, 671.0, 672.0, 731.0, 732.0, 960.0, 1280.0, 1920.0,
    ] {
        let mut state = material_islands();
        // An empty roster asks for the narrowest middle plate, so the band
        // boundaries are the display width alone.
        state.apps = BarApps::default();
        state.bar_width = width;
        let frame = super::islands::frame(&state);
        for (name, rect) in [
            ("left", frame.left),
            ("middle", frame.middle),
            ("right", frame.right),
        ] {
            assert!(
                rect.is_finite(),
                "{width}: the {name} plate is finite: {rect:?}"
            );
            assert!(
                rect.width >= 0.0 && rect.height >= 0.0,
                "{width}: the {name} plate has no negative size: {rect:?}"
            );
            assert!(
                rect.x >= 0.0 && rect.y >= 0.0,
                "{width}: the {name} plate stays on the display: {rect:?}"
            );
            assert!(
                rect.right() <= width + 0.5,
                "{width}: the {name} plate stays inside the display: {rect:?}"
            );
            assert!(
                (rect.bottom() - (tokens::BAR_ISLAND_WINDOW_HEIGHT - tokens::BAR_ISLAND_MARGIN))
                    .abs()
                    <= 0.5,
                "{width}: the {name} plate sits on the 8 pt baseline: {rect:?}"
            );
        }
        assert!(
            !frame.left.overlaps(frame.middle),
            "{width}: left and middle overlap: {frame:?}"
        );
        assert!(
            !frame.middle.overlaps(frame.right),
            "{width}: middle and right overlap: {frame:?}"
        );
        assert!(
            !frame.left.overlaps(frame.right),
            "{width}: left and right overlap: {frame:?}"
        );
        assert!(
            frame.left.right() <= frame.right.x,
            "{width}: the side plates keep their order: {frame:?}"
        );
        if width >= tokens::M3E_ISLAND_FULL_DISPLAY_OVERFLOW {
            assert_eq!(frame.left.width, 300.0, "{width}: full left plate");
            assert_eq!(
                frame.right.width,
                tokens::M3E_ISLAND_RIGHT_WIDTH_OVERFLOW,
                "{width}: full right plate"
            );
            assert!(
                frame.middle.width > 0.0,
                "{width}: the full band keeps the middle"
            );
        } else if width >= tokens::M3E_ISLAND_NARROW_DISPLAY {
            assert_eq!(
                frame.left.width, 56.0,
                "{width}: narrow left plate drops search"
            );
            assert_eq!(frame.right.width, 144.0, "{width}: narrow right plate");
            assert!(
                frame.middle.width > 0.0,
                "{width}: the narrow band keeps the middle"
            );
        } else {
            assert_eq!(frame.left.width, 56.0, "{width}: tiny left plate");
            assert_eq!(frame.right.width, 144.0, "{width}: tiny right plate");
            assert_eq!(
                frame.middle.width, 0.0,
                "{width}: the tiny band drops the middle"
            );
        }
    }
    // A dropped middle is not painted; a kept one is.
    for (width, painted) in [(320.0, false), (351.0, false), (352.0, true), (672.0, true)] {
        let mut state = material_islands();
        state.apps = BarApps::default();
        state.bar_width = width;
        let rt = runtime_sized(state, width, tokens::BAR_ISLAND_WINDOW_HEIGHT);
        assert_eq!(
            !keyed(&rt, "island-middle").is_empty(),
            painted,
            "{width}: island-middle painted = {painted}"
        );
    }
    assert_eq!(tokens::M3E_ISLAND_FULL_DISPLAY, 672.0);
    assert_eq!(tokens::M3E_ISLAND_NARROW_DISPLAY, 352.0);
}

/// A Material island state with an open Start or Search panel.
fn material_panel(kind: FlyoutKind, query: &str) -> BarState {
    let mut state = material_islands();
    if query.trim().is_empty() {
        state.set_search_text(query);
    } else {
        seed_search(&mut state, query);
    }
    let frame = super::islands::frame(&state);
    state.flyout = FlyoutState::open(kind, frame.left);
    state
}

#[test]
fn material_start_height_is_the_full_part_sum_and_fits_the_room() {
    let state = material_panel(FlyoutKind::Start, "");
    let frame = super::islands::frame(&state);
    let room = room_for(&state, frame.left);
    assert_eq!(room.height, tokens::M3E_PANEL_ROOM);
    let panel_tokens = state.tokens().panel();
    let plan = super::start::start_plan(2, 4, &panel_tokens, room);
    let rt = runtime(state);
    let panel = element(&rt, "island-panel-start");
    assert_eq!(panel.rect[2], 560.0, "the Material Start panel is 560 wide");
    let body = panel_tokens.section * 2.0
        + panel_tokens.gap * 3.0
        + panel_tokens.grid_cell
        + 2.0 * panel_tokens.recent_height
        + panel_tokens.recent_row_gap;
    let parts = panel_tokens.padding * 2.0
        + panel_tokens.start_header
        + panel_tokens.gap * 3.0
        + panel_tokens.field
        + panel_tokens.start_footer
        + body;
    assert_eq!(parts, 440.0, "two pinned, four recent and the chrome");
    assert_eq!(panel.rect[3], parts, "the panel is exactly its part sum");
    assert_eq!(panel.rect[3], plan.height);
    assert!(
        panel.rect[3] <= tokens::M3E_PANEL_ROOM,
        "the panel stays inside the 468 pt room: {}",
        panel.rect[3]
    );
    assert!(
        (panel.rect[1] + panel.rect[3] - (frame.left.y - tokens::BAR_PANEL_ANCHOR_GAP)).abs()
            <= 0.5,
        "the Start panel sits 8 pt above the left plate"
    );
    let footer = element(&rt, "start-footer").rect;
    for row in keyed(&rt, "start-app-")
        .iter()
        .chain(keyed(&rt, "start-recent-").iter())
    {
        assert!(
            row.rect[1] + row.rect[3] <= footer[1] + 0.5,
            "a Home row is cut by the footer: {:?} vs {:?}",
            row.rect,
            footer
        );
    }
    assert_eq!(panel.fill, tokens::M3E_PANEL_GLASS_FALLBACK);
    assert_eq!(panel.radius, tokens::M3E_PANEL_GLASS_RADIUS);
    assert_eq!(
        panel.border_color,
        Some(tokens::M3E_PANEL_GLASS_RIM_TOP),
        "the Material panel paints the glass rim gradient"
    );
    assert!(
        rt.elements()
            .iter()
            .all(|element| element.fill != tokens::BAR_PANEL_RIM_FILL),
        "the Material panel paints no outer rim plate"
    );
}

#[test]
fn runtime_rooms_follow_the_adaptive_overlay_height() {
    for (overlay_h, material_room, ios_room) in [
        (540.0, 472.0, 476.0),
        (720.0, 652.0, 656.0),
        (744.0, 676.0, 680.0),
    ] {
        let mut material = material_islands();
        material.bar_height = overlay_h;
        let material_frame = super::islands::frame(&material);
        let room = room_for(&material, material_frame.left);
        assert_eq!(room.height, material_room, "Material room at {overlay_h}");
        assert_eq!(
            room.width,
            material.bar_width - 2.0 * tokens::BAR_ISLAND_MARGIN,
            "Material room width keeps both island margins"
        );
        assert!(room.height <= tokens::M3E_PANEL_ROOM_MAX);

        let mut ios = islands();
        ios.bar_height = overlay_h;
        let ios_frame = super::islands::frame(&ios);
        let room = room_for(&ios, ios_frame.left);
        assert_eq!(room.height, ios_room, "iOS room at {overlay_h}");
        assert!(room.height <= tokens::BAR_PANEL_ROOM_MAX_IOS);
    }
    assert_eq!(tokens::M3E_PANEL_ROOM_MAX, 676.0);
    assert_eq!(tokens::BAR_PANEL_ROOM_MAX_IOS, 680.0);
}

#[test]
fn host_places_start_at_inset_x() {
    let display = Rect::new(0.0, 0.0, 960.0, 540.0);
    let safe = panel_display(display);
    let size = super::geometry::Size {
        width: 560.0,
        height: 400.0,
    };
    let host = PanelHost {
        display,
        anchor: Rect::new(8.0, 472.0, 300.0, 52.0),
        inset_x: 54.0,
        align: PanelAlign::Center,
    };
    let placed = anchor_for_kind(FlyoutKind::Start, safe, size, &host);
    assert_eq!(placed.x, 62.0, "Start places at anchor.x + inset_x");
    assert_eq!(
        placed.y,
        472.0 - tokens::BAR_PANEL_ANCHOR_GAP - 400.0,
        "Start sits one anchor gap above the plate"
    );
    assert_eq!((placed.width, placed.height), (560.0, 400.0));
    let clamped = PanelHost {
        anchor: Rect::new(900.0, 472.0, 10.0, 52.0),
        ..host
    };
    let placed = anchor_for_kind(FlyoutKind::Start, safe, size, &clamped);
    assert_eq!(
        placed.x,
        safe.right() - 560.0,
        "Start clamps inside the safe display"
    );
    assert_eq!(placed.x + placed.width, safe.right());
    let centered = PanelHost {
        inset_x: 0.0,
        ..host
    };
    let placed = anchor_for_kind(FlyoutKind::Start, safe, size, &centered);
    assert_eq!(placed.x, 8.0, "zero inset keeps the plate's left edge");
}

#[test]
fn trailing_host_kinds_align_right_and_clamp_inside_the_safe_display() {
    let display = Rect::new(0.0, 0.0, 1280.0, 540.0);
    let safe = panel_display(display);
    let size = super::geometry::Size {
        width: 380.0,
        height: 460.0,
    };
    let gap = tokens::BAR_PANEL_ANCHOR_GAP;
    for kind in [
        FlyoutKind::QuickSettings,
        FlyoutKind::Notifications,
        FlyoutKind::Calendar,
        FlyoutKind::TrayOverflow,
    ] {
        for anchor_x in [8.0, 600.0, 1210.0] {
            let host = PanelHost {
                display,
                anchor: Rect::new(anchor_x, 480.0, 40.0, 44.0),
                inset_x: 0.0,
                align: PanelAlign::Trailing,
            };
            let placed = anchor_for_kind(kind, safe, size, &host);
            assert_eq!(
                placed.x + placed.width,
                safe.right(),
                "{kind:?} at {anchor_x}: right edge lands on the safe edge"
            );
            assert_eq!(placed.x, safe.right() - size.width);
            assert_eq!(placed.y, 480.0 - gap - size.height);
            let target_centred = host.anchor.center_x() - size.width / 2.0;
            let max_x = safe.right() - size.width;
            if (safe.x..=max_x).contains(&target_centred) {
                let centred = FlyoutState::anchor_for(safe, size, host.anchor, gap);
                assert_ne!(
                    placed.x, centred.x,
                    "{kind:?} must not centre on its target"
                );
                assert!((placed.x - target_centred).abs() > 1.0);
            }
        }
        // Clamp on a narrow, short display.
        let narrow = Rect::new(0.0, 0.0, 320.0, 240.0);
        let narrow_safe = panel_display(narrow);
        let host = PanelHost {
            display: narrow,
            anchor: Rect::new(300.0, 200.0, 40.0, 44.0),
            inset_x: 0.0,
            align: PanelAlign::Trailing,
        };
        let placed = anchor_for_kind(kind, narrow_safe, size, &host);
        assert_eq!(placed.x, narrow_safe.x, "{kind:?} clamps left");
        assert_eq!(placed.width, narrow_safe.width, "{kind:?} clamps width");
        assert_eq!(placed.y, narrow_safe.y, "{kind:?} clamps top");
        assert_eq!(placed.height, narrow_safe.height, "{kind:?} clamps height");
    }
}

#[test]
fn center_host_keeps_trailing_kinds_centred_and_start_overflow_ignore_align() {
    let display = Rect::new(0.0, 0.0, 1280.0, 540.0);
    let safe = panel_display(display);
    let size = super::geometry::Size {
        width: 380.0,
        height: 300.0,
    };
    let gap = tokens::BAR_PANEL_ANCHOR_GAP;
    let anchor = Rect::new(600.0, 480.0, 40.0, 44.0);
    let center_host = PanelHost {
        display,
        anchor,
        inset_x: 0.0,
        align: PanelAlign::Center,
    };
    let trailing_host = PanelHost {
        align: PanelAlign::Trailing,
        ..center_host
    };
    // A trailing host leaves Start, Spotlight and Overflow placement unchanged.
    let start_size = super::geometry::Size {
        width: 560.0,
        height: 400.0,
    };
    let start_anchor = Rect::new(600.0, 480.0, 40.0, 44.0);
    let mut trailing = trailing_host;
    trailing.anchor = start_anchor;
    for kind in [FlyoutKind::Start, FlyoutKind::Spotlight] {
        let placed = anchor_for_kind(kind, safe, start_size, &trailing);
        assert_eq!(placed.x, start_anchor.x, "{kind:?} stays left anchored");
        assert_eq!(
            placed.y,
            start_anchor.y - gap - start_size.height,
            "{kind:?} keeps its vertical anchor"
        );
    }
    let overflow = anchor_for_kind(FlyoutKind::Overflow, safe, size, &trailing);
    assert_eq!(
        overflow.x,
        FlyoutState::anchor_for(safe, size, start_anchor, gap).x,
        "Overflow stays centred on its anchor even on a trailing host"
    );
    assert_eq!(
        overflow.x,
        (start_anchor.center_x() - size.width / 2.0).clamp(safe.x, safe.right() - size.width)
    );
    // On a centered host the trailing kinds stay target-centred.
    for kind in [
        FlyoutKind::QuickSettings,
        FlyoutKind::Notifications,
        FlyoutKind::Calendar,
        FlyoutKind::TrayOverflow,
    ] {
        let placed = anchor_for_kind(kind, safe, size, &center_host);
        let expected = FlyoutState::anchor_for(safe, size, anchor, gap);
        assert_eq!(placed, expected, "{kind:?} centres on a centered host");
        assert_ne!(placed.x + placed.width, safe.right());
    }
}

#[test]
fn island_trailing_panels_right_align_and_start_overflow_stay_put() {
    let safe_right = TEST_WIDTH - tokens::BAR_ISLAND_MARGIN;
    for (kind, key) in [
        (FlyoutKind::QuickSettings, "island-panel-control"),
        (FlyoutKind::Notifications, "island-panel-notifications"),
        (FlyoutKind::Calendar, "island-panel-calendar"),
        (FlyoutKind::TrayOverflow, "island-panel-tray-overflow"),
    ] {
        let (state, anchor) = open_flyout(islands(), kind, tokens::BAR_ISLAND_WINDOW_HEIGHT);
        let rt = runtime(state);
        let panel = element(&rt, key).rect;
        assert!(
            (panel[0] + panel[2] - safe_right).abs() <= 0.6,
            "{kind:?} right edge {} lands on the safe edge {safe_right}",
            panel[0] + panel[2]
        );
        assert!(
            panel[0] >= tokens::BAR_ISLAND_MARGIN - 0.6,
            "{kind:?} clamps inside the safe edge"
        );
        let centred = anchor.center_x() - panel[2] / 2.0;
        let max_x = safe_right - panel[2];
        if (tokens::BAR_ISLAND_MARGIN..=max_x).contains(&centred) {
            assert!(
                (panel[0] - centred).abs() > 1.0,
                "{kind:?} must not centre on its anchor"
            );
        }
    }
    // Start stays left-anchored on the left island.
    let (state, anchor) = open_flyout(
        islands(),
        FlyoutKind::Start,
        tokens::BAR_ISLAND_WINDOW_HEIGHT,
    );
    let rt = runtime(state);
    let start = element(&rt, "island-panel-start").rect;
    assert!(
        (start[0] - anchor.x).abs() <= 0.6,
        "Start stays on the left island: {start:?} vs {anchor:?}"
    );
    // Overflow stays centred on the middle island.
    let (state, anchor) = open_flyout(
        islands(),
        FlyoutKind::Overflow,
        tokens::BAR_ISLAND_WINDOW_HEIGHT,
    );
    let rt = runtime(state);
    let overflow = element(&rt, "island-panel-overflow").rect;
    assert!(
        ((overflow[0] + overflow[2] / 2.0) - anchor.center_x()).abs() <= 0.6,
        "Overflow centres on the middle island: {overflow:?} vs {anchor:?}"
    );
}

#[test]
fn nthing_sized_host_room_476_to_680() {
    use openotch_ui::theme::{PanelStyle, PanelTokens, RimStyle};
    let mut panel = PanelTokens::ios();
    panel.style = PanelStyle::Hairline;
    panel.rim_style = RimStyle::Solid;
    for (overlay_h, expected_room, expected_height) in [
        (540.0, 476.0, 460.0),
        (720.0, 656.0, 652.0),
        (744.0, 680.0, 652.0),
    ] {
        let state = ios_many_pinned_start_state(overlay_h);
        let display = Rect::new(0.0, 0.0, state.bar_width, overlay_h);
        let host = PanelHost {
            display,
            anchor: Rect::new(
                tokens::BAR_ISLAND_MARGIN,
                overlay_h - tokens::BAR_ISLAND_MARGIN - tokens::BAR_ISLAND_HEIGHT,
                300.0,
                tokens::BAR_ISLAND_HEIGHT,
            ),
            inset_x: 0.0,
            align: PanelAlign::Center,
        };
        let safe = panel_display(display);
        let room = panel_room(host.anchor, safe);
        assert_eq!(room.height, expected_room, "room at {overlay_h}");
        let (width, height) = panel_size(&state, &panel, FlyoutKind::Start, &host, room);
        assert_eq!(width, panel.start_width.min(room.width));
        assert_eq!(
            height, expected_height,
            "the planner clamps its content to the {expected_room} room at {overlay_h}"
        );
        assert!(height <= expected_room);
        assert!(height <= tokens::BAR_PANEL_ROOM_MAX_IOS);
    }
}

#[test]
fn start_panels_clamp_to_the_runtime_room_at_2x_and_150_percent() {
    // Material at 2x: the fixture is its exact 456 pt part sum inside the 472 room.
    let state = material_panel(FlyoutKind::Start, "");
    let frame = super::islands::frame(&state);
    let rt = runtime(state);
    let panel = element(&rt, "island-panel-start").rect;
    assert_eq!(panel[3], 440.0, "the Material Start remains its part sum");
    assert!(panel[3] <= tokens::M3E_PANEL_ROOM);
    assert!(panel[1] >= 0.0, "the panel top stays inside the display");
    assert!(
        (panel[1] + panel[3] - (frame.left.y - tokens::BAR_PANEL_ANCHOR_GAP)).abs() <= 0.5,
        "the panel stays anchored one gap above its plate"
    );

    // Material at 1.5x: a two-pinned four-recent roster keeps its content height.
    let (state, anchor) = open_flyout(material_islands(), FlyoutKind::Start, 720.0);
    let room = room_for(&state, anchor);
    assert_eq!(room.height, 652.0);
    let rt = runtime_sized(state, TEST_WIDTH, 720.0);
    let panel = element(&rt, "island-panel-start").rect;
    assert_eq!(panel[3], 440.0);
    assert!(panel[3] <= room.height);
    assert!(panel[1] >= 0.0);
    assert!((panel[1] + panel[3] - (anchor.y - tokens::BAR_PANEL_ANCHOR_GAP)).abs() <= 0.5);

    // iOS: the planner fills what fits and clamps to the room at 2x and 1.5x.
    for (overlay_h, expected_room, expected_height) in
        [(540.0, 476.0, 460.0), (720.0, 656.0, 652.0)]
    {
        let state = ios_many_pinned_start_state(overlay_h);
        let frame = super::islands::frame(&state);
        let room = room_for(&state, frame.left);
        assert_eq!(room.height, expected_room);
        let rt = runtime_sized(state, TEST_WIDTH, overlay_h);
        let panel = element(&rt, "island-panel-start").rect;
        assert_eq!(
            panel[3], expected_height,
            "the iOS Start fits the {expected_room} room at {overlay_h}"
        );
        assert!(panel[3] <= room.height);
        assert!(panel[1] >= 0.0, "the panel top stays inside the display");
        assert!(
            (panel[1] + panel[3] - (frame.left.y - tokens::BAR_PANEL_ANCHOR_GAP)).abs() <= 0.5,
            "the clamped panel still sits on the anchor gap"
        );
    }
}

#[test]
fn every_panel_fits_its_runtime_room_at_2x_and_150_percent() {
    let kinds = [
        (FlyoutKind::Start, "island-panel-start"),
        (FlyoutKind::Spotlight, "island-panel-search"),
        (FlyoutKind::QuickSettings, "island-panel-control"),
        (FlyoutKind::Notifications, "island-panel-notifications"),
        (FlyoutKind::Calendar, "island-panel-calendar"),
        (FlyoutKind::Overflow, "island-panel-overflow"),
    ];
    for (overlay_h, material_room, ios_room) in [(540.0, 472.0, 476.0), (720.0, 652.0, 656.0)] {
        // The minimum content of every panel fits both the 2x and 1.5x rooms.
        assert!(tokens::M3E_START_PANEL_HEIGHT <= material_room);
        assert!(tokens::BAR_PANEL_START_MIN_HEIGHT <= ios_room);
        assert!(tokens::BAR_PANEL_SEARCH_MIN_HEIGHT <= material_room);
        assert!(tokens::BAR_PANEL_NOTIFICATIONS_MIN_HEIGHT <= material_room);
        for (kind, key) in kinds {
            let (material, material_anchor) = open_flyout(material_islands(), kind, overlay_h);
            assert_eq!(room_for(&material, material_anchor).height, material_room);
            let rt = runtime_sized(material, TEST_WIDTH, overlay_h);
            let panel = element(&rt, key).rect;
            assert!(
                panel[3] > 0.0 && panel[3] <= material_room,
                "Material {key} at {overlay_h} fits the {material_room} room: {panel:?}"
            );
            assert!(
                panel[1] >= 0.0,
                "Material {key} stays below the display top"
            );
            let material_gap = if kind == FlyoutKind::QuickSettings {
                tokens::M3E_CONTROL_FLOAT_MARGIN
            } else {
                tokens::BAR_PANEL_ANCHOR_GAP
            };
            assert!(
                (panel[1] + panel[3] - (material_anchor.y - material_gap)).abs() <= 0.5,
                "Material {key} stays anchored above its plate"
            );

            let (ios, ios_anchor) = open_flyout(islands(), kind, overlay_h);
            let ios_actual_room = room_for(&ios, ios_anchor).height;
            assert!(ios_actual_room > 0.0 && ios_actual_room <= ios_room);
            if kind != FlyoutKind::Overflow {
                assert_eq!(ios_actual_room, ios_room);
            }
            let rt = runtime_sized(ios, TEST_WIDTH, overlay_h);
            let panel = element(&rt, key).rect;
            assert!(
                panel[3] > 0.0 && panel[3] <= ios_room,
                "iOS {key} at {overlay_h} fits the {ios_room} room: {panel:?}"
            );
            assert!(panel[1] >= 0.0, "iOS {key} stays below the display top");
            assert!(
                (panel[1] + panel[3] - (ios_anchor.y - tokens::BAR_PANEL_ANCHOR_GAP)).abs() <= 0.5,
                "iOS {key} stays anchored above its plate"
            );
        }
    }
}

#[test]
fn material_start_grid_cells_are_81_33_with_six_columns() {
    let state = material_panel(FlyoutKind::Start, "");
    let panel_tokens = state.tokens().panel();
    let label_width = panel_tokens.grid_text_width;
    let rt = runtime(state);
    let cells = keyed(&rt, "start-app-");
    assert_eq!(cells.len(), 2, "the fixture pins two apps");
    for cell in &cells {
        assert!(
            (cell.rect[2] - 82.0).abs() <= 0.05,
            "a Material grid cell is 82 wide: {:?}",
            cell.rect
        );
        assert_eq!(
            (cell.rect[2].round(), cell.rect[3]),
            (82.0, 76.0),
            "a Material grid cell is 76 high: {:?}",
            cell.rect
        );
    }
    let gap = cells[1].rect[0] - (cells[0].rect[0] + cells[0].rect[2]);
    assert!((gap - tokens::M3E_GRID_GAP).abs() <= 0.05, "grid gap {gap}");
    assert_eq!(
        panel_tokens.grid_columns as f32 * panel_tokens.grid_cell_width
            + (panel_tokens.grid_columns as f32 - 1.0) * tokens::M3E_GRID_GAP,
        532.0
    );
    let field = element(&rt, "start-search-row");
    assert_eq!(field.rect[3], 48.0, "the Start field is 48 high");
    assert_eq!(field.radius, tokens::M3E_SHAPE_MD, "the field is r12");
    assert_eq!(field.fill, tokens::MATERIAL_SURFACE_CONTAINER_HIGH);
    for name in ["Notepad", "Media Player"] {
        let label = rt
            .elements()
            .into_iter()
            .find(|element| element.text.as_deref() == Some(name))
            .unwrap_or_else(|| panic!("missing the {name} grid label"));
        assert!(
            (label.rect[2] - label_width).abs() <= 0.5,
            "the {name} label fills its {label_width} pt cell: {:?}",
            label.rect
        );
    }
}

#[test]
fn material_search_panel_is_content_high_and_quotes_a_miss() {
    let state = material_panel(FlyoutKind::Spotlight, "zzz");
    let rt = runtime(state);
    let panel = element(&rt, "island-panel-search");
    assert_eq!(
        panel.rect[2], 360.0,
        "the Material Search panel is 360 wide"
    );
    assert_eq!(
        panel.rect[3], 272.0,
        "an empty result block is padding, header, field, body and footer hints"
    );
    assert_eq!(panel.fill, tokens::M3E_PANEL_GLASS_FALLBACK);
    assert_eq!(panel.radius, tokens::M3E_PANEL_GLASS_RADIUS);
    assert!(
        rt.elements()
            .iter()
            .any(|element| element.text.as_deref() == Some("No results for \"zzz\"")),
        "the Material no-match line quotes the typed query"
    );
    let field = element(&rt, "search-field-row");
    assert_eq!(field.rect[3], 48.0, "the Search field is 48 high");
    assert_eq!(field.radius, tokens::M3E_SHAPE_MD);
}

#[test]
fn material_search_height_is_content_driven() {
    let state = material_panel(FlyoutKind::Spotlight, "notes");
    let rt = runtime(state);
    let panel = element(&rt, "island-panel-search");
    assert_eq!(
        panel.rect[3], 388.0,
        "two sections with three fixture hits and footer hints drive the Material Search height"
    );
    let state = material_panel(FlyoutKind::Spotlight, "");
    let rt = runtime(state);
    let panel = element(&rt, "island-panel-search");
    assert_eq!(
        panel.rect[3], 272.0,
        "an empty query waits on the unified service without fabricated rows"
    );
    assert!(
        rt.elements()
            .iter()
            .any(|element| element.text.as_deref()
                == Some("Type to search apps, settings and files"))
    );
}

#[test]
fn material_start_fills_the_room_with_pinned_and_recent_rows() {
    let mut state = material_panel(FlyoutKind::Start, "");
    state.apps = BarApps::fixture_pinned_many();
    state.catalog = BarCatalog::fixture();
    state.recent = BarRecent::fixture();
    state.sync_start_pins(&BarApps::fixture_start_pins());
    assert_eq!(state.apps.pinned_indices().len(), 20);
    assert_eq!(state.start_pins.len(), 20);
    assert_eq!(state.recent.snapshot.entries.len(), 6);
    let rt = runtime(state);
    assert_eq!(
        keyed(&rt, "start-app-").len(),
        6,
        "the Material home draws one six-cell pinned row at 468"
    );
    assert_eq!(
        keyed(&rt, "start-recent-file-").len(),
        4,
        "Recommended yields to two rows so the pinned row fits"
    );
    assert_eq!(
        keyed(&rt, "start-pinned-more").len(),
        1,
        "the 10 pt gaps leave room for the pinned more line"
    );
    assert!(
        keyed(&rt, "start-recent-more").is_empty(),
        "the recent more line does not fit the room"
    );
    let panel = element(&rt, "island-panel-start");
    assert_eq!(panel.rect[3], 470.0);
    assert!(
        panel.rect[3] <= tokens::M3E_PANEL_ROOM,
        "a filled home still fits the 468 pt room: {}",
        panel.rect[3]
    );
    let footer = element(&rt, "start-footer").rect;
    for row in keyed(&rt, "start-app-")
        .iter()
        .chain(keyed(&rt, "start-recent-file-").iter())
    {
        assert!(
            row.rect[1] + row.rect[3] <= footer[1] + 0.5,
            "a Home row is cut by the footer: {:?} vs {:?}",
            row.rect,
            footer
        );
    }
}

#[test]
fn material_search_rows_are_44_with_18_pt_icons() {
    let state = material_panel(FlyoutKind::Spotlight, "note");
    let panel = state.tokens().panel();
    let rt = runtime(state);
    let row = element(&rt, "search-result-0");
    assert_eq!(row.rect[3], 44.0, "the shared result row is 44 high");
    assert_eq!(row.radius, tokens::M3E_ROW_RADIUS);
    assert_eq!(panel.search.result_row, tokens::SEARCH_RESULT_ROW);
    assert_eq!(panel.search.hit_icon, tokens::SEARCH_HIT_ICON);
    assert_eq!(panel.search.pane_width, tokens::SEARCH_ACTIONS_WIDTH);
}

#[test]
fn material_fallback_glyph_uses_the_indicator_ink() {
    let mut state = material_islands();
    state.sync_app_icons();
    let island = state.tokens().islands();
    let bar = state.tokens().bar();
    let with_icon = state
        .apps
        .snapshot
        .apps
        .iter()
        .find(|app| app.icon.is_some())
        .map(|app| app.id.clone())
        .expect("the fixture keeps an app with an icon");
    let without_icon = state
        .apps
        .snapshot
        .apps
        .iter()
        .find(|app| app.icon.is_none())
        .map(|app| app.id.clone())
        .expect("the fixture keeps an app without an icon");
    assert_eq!(
        super::islands::slot_icon(&state, &island, &bar, &with_icon, true),
        super::islands::SlotIcon::Artwork,
        "a real app icon is drawn as extracted artwork, never tinted"
    );
    assert_eq!(
        super::islands::slot_icon(&state, &island, &bar, &without_icon, true),
        super::islands::SlotIcon::Fallback(island.indicator_ink),
        "the foreground fallback glyph takes the on-primary-container ink"
    );
    assert_eq!(
        super::islands::slot_icon(&state, &island, &bar, &without_icon, false),
        super::islands::SlotIcon::Fallback(bar.text_secondary),
        "a background fallback keeps the secondary ink"
    );
    assert_eq!(island.indicator_ink, tokens::M3E_DOCK_ON_SURFACE);
}

#[test]
fn island_search_submit_routes_by_engine_and_never_opens_spotlight() {
    use openotch_platform::search::SearchEngine;

    use super::ShellAction;
    for engine in [SearchEngine::Windows, SearchEngine::HyperSearch] {
        let mut state = islands();
        let (shell_tx, shell_rx) = mpsc::channel();
        let (overlay_tx, overlay_rx) = mpsc::channel();
        state.shell_tx = Some(shell_tx);
        state.search_overlay_tx = Some(overlay_tx);
        state.search_engine = engine;
        state.display = String::from(r"\\.\DISPLAY1");
        let mut rt = runtime(state);
        rt.update(|_, tx| tx.focus_when_shown("island-search-input", false));
        rt.frame(0.0);
        for ch in ["n", "o", "t", "e"] {
            rt.key(KeyEvent {
                key: Key::Text(String::from(ch)),
                mods: Mods::default(),
            });
            rt.frame(0.0);
        }
        rt.key(KeyEvent {
            key: Key::Enter,
            mods: Mods::default(),
        });
        rt.frame(0.0);
        if engine == SearchEngine::HyperSearch {
            assert_eq!(
                overlay_rx.try_recv(),
                Ok(crate::search::SearchOverlayCommand::Open {
                    display: String::from(r"\\.\DISPLAY1"),
                    seed: String::from("note"),
                })
            );
            assert!(shell_rx.try_recv().is_err(), "never injects Win+S");
        } else {
            assert_eq!(
                shell_rx.try_recv(),
                Ok(ShellAction::SearchText(String::from("note"))),
                "Windows Search receives the typed seed"
            );
            assert!(overlay_rx.try_recv().is_err(), "never opens HyperSearch");
        }
        assert_eq!(
            rt.state.flyout.kind(),
            None,
            "no internal Spotlight panel opens"
        );
    }
}

#[test]
fn left_width_follows_the_search_affordance_and_recentres_the_middle() {
    use crate::config::SearchAffordance;

    let ios = IslandTokens::ios();
    assert_eq!(
        super::islands::left_width(SearchAffordance::Field, &ios),
        tokens::BAR_ISLAND_LEFT_WIDTH
    );
    assert_eq!(
        super::islands::left_width(SearchAffordance::Icon, &ios),
        tokens::BAR_ISLAND_PAD * 2.0 + tokens::BAR_ISLAND_TARGET * 2.0 + tokens::BAR_ISLAND_GAP
    );
    assert_eq!(
        super::islands::left_width(SearchAffordance::Hide, &ios),
        tokens::BAR_ISLAND_PAD * 2.0 + tokens::BAR_ISLAND_TARGET
    );
    let material = IslandTokens::material();
    assert_eq!(
        super::islands::left_width(SearchAffordance::Field, &material),
        tokens::M3E_ISLAND_LEFT_WIDTH
    );
    assert_eq!(
        super::islands::left_width(SearchAffordance::Icon, &material),
        tokens::M3E_ISLAND_LEFT_NARROW,
        "the Material icon plate equals the measured 112 pt narrow plate"
    );
    assert_eq!(
        super::islands::left_width(SearchAffordance::Hide, &material),
        56.0
    );
    let haze = IslandTokens::haze(tokens::HAZE_ACCENT);
    assert_eq!(
        super::islands::left_width(SearchAffordance::Field, &haze),
        tokens::HAZE_ISLAND_LEFT_WIDTH
    );
    assert_eq!(
        super::islands::left_width(SearchAffordance::Icon, &haze),
        102.0
    );
    assert_eq!(
        super::islands::left_width(SearchAffordance::Hide, &haze),
        tokens::HAZE_ISLAND_LEFT_NARROW
    );

    for (affordance, expected_left) in [
        (SearchAffordance::Field, tokens::M3E_ISLAND_LEFT_WIDTH),
        (SearchAffordance::Icon, tokens::M3E_ISLAND_LEFT_NARROW),
        (SearchAffordance::Hide, 56.0),
    ] {
        let mut state = material_islands();
        state.search_affordance = affordance;
        let frame = super::islands::frame(&state);
        assert_eq!(frame.left.width, expected_left, "{affordance:?}");
        assert!(
            (frame.middle.center_x() - TEST_WIDTH / 2.0).abs() <= 1.0,
            "{affordance:?}: the middle plate stays centred"
        );
        assert!(frame.left.right() <= frame.middle.x);
        assert!(frame.middle.right() <= frame.right.x);
    }
}

#[test]
fn ios_island_icon_affordance_is_a_compact_button_and_hide_omits_search() {
    use crate::config::SearchAffordance;

    let mut icon = islands();
    icon.search_affordance = SearchAffordance::Icon;
    let (shell_tx, shell_rx) = mpsc::channel();
    icon.shell_tx = Some(shell_tx);
    let mut rt = runtime(icon);
    let search = element(&rt, "island-search");
    assert_eq!(search.role, "button");
    assert_eq!((search.rect[2], search.rect[3]), (40.0, 40.0));
    assert!(
        keyed(&rt, "island-search-input").is_empty(),
        "the compact icon has no editable input"
    );
    assert_eq!(
        element(&rt, "island-left").rect[2],
        tokens::BAR_ISLAND_TARGET * 2.0 + tokens::BAR_ISLAND_PAD * 2.0 + tokens::BAR_ISLAND_GAP
    );
    press(&mut rt, "island-search");
    assert_eq!(shell_rx.try_recv(), Ok(super::ShellAction::Search));
    assert_eq!(rt.state.flyout.kind(), None, "no internal Spotlight");

    let mut hidden = islands();
    hidden.search_affordance = SearchAffordance::Hide;
    let (shell_tx, shell_rx) = mpsc::channel();
    let (overlay_tx, overlay_rx) = mpsc::channel();
    hidden.shell_tx = Some(shell_tx);
    hidden.search_overlay_tx = Some(overlay_tx);
    let rt = runtime(hidden);
    assert!(
        keyed(&rt, "island-search").is_empty() && keyed(&rt, "island-search-input").is_empty(),
        "Hide removes the whole search affordance"
    );
    assert_eq!(
        element(&rt, "island-left").rect[2],
        tokens::BAR_ISLAND_TARGET + tokens::BAR_ISLAND_PAD * 2.0
    );
    assert!(element(&rt, "island-start").rect[2] > 0.0);
    assert!(shell_rx.try_recv().is_err());
    assert!(overlay_rx.try_recv().is_err());
}

#[test]
fn narrow_material_icons_and_hide_drop_search_consistently() {
    use crate::config::SearchAffordance;

    for affordance in [
        SearchAffordance::Field,
        SearchAffordance::Icon,
        SearchAffordance::Hide,
    ] {
        let mut state = material_islands();
        state.search_affordance = affordance;
        state.apps = BarApps::default();
        state.bar_width = tokens::M3E_ISLAND_FULL_DISPLAY - 1.0;
        let width = state.bar_width;
        let rt = runtime_sized(state, width, tokens::BAR_ISLAND_WINDOW_HEIGHT);
        assert!(
            keyed(&rt, "island-search").is_empty(),
            "{affordance:?}: a narrow display drops the search affordance"
        );
        assert_eq!(
            element(&rt, "island-left").rect[2],
            56.0,
            "{affordance:?}: the narrow plate keeps Start and padding"
        );
        assert!(element(&rt, "island-start").rect[2] > 0.0);
    }
}

#[test]
fn ios_island_field_click_focuses_and_launches_before_typed_submit() {
    let mut state = islands();
    let (shell_tx, shell_rx) = mpsc::channel();
    state.shell_tx = Some(shell_tx);
    let mut rt = runtime(state);
    press(&mut rt, "island-search-input");
    assert!(
        element(&rt, "island-search-input").focused,
        "clicking the editable field still focuses it for typing"
    );
    assert_eq!(
        shell_rx.try_recv(),
        Ok(super::ShellAction::Search),
        "clicking the input body launches the configured engine with the empty seed"
    );
    for ch in ["n", "o", "t", "e"] {
        rt.key(KeyEvent {
            key: Key::Text(String::from(ch)),
            mods: Mods::default(),
        });
        rt.frame(0.0);
    }
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::default(),
    });
    rt.frame(0.0);
    assert_eq!(
        shell_rx.try_recv(),
        Ok(super::ShellAction::SearchText(String::from("note"))),
        "Enter submits the typed seed through the router"
    );
    assert_eq!(rt.state.flyout.kind(), None);
}

/// A three-island fixture state for one theme.
fn themed_islands(theme: Theme) -> BarState {
    let mut state = match theme {
        Theme::Material => material_islands(),
        _ => islands(),
    };
    if theme == Theme::Haze {
        state.theme = Theme::Haze;
        state.accent = tokens::HAZE_ACCENT;
    }
    state
}

#[test]
fn island_dock_size_scales_heights_widths_hit_targets_and_reservation() {
    use openotch_ui::theme::ThemeTokens;

    for theme in [Theme::Ios, Theme::Material, Theme::Haze] {
        let base = ThemeTokens::for_theme(theme).islands();
        for (size, delta) in [
            (DockSize::Small, -4.0_f32),
            (DockSize::Medium, 0.0_f32),
            (DockSize::Large, 6.0_f32),
        ] {
            let mut state = themed_islands(theme);
            state.dock_size = size;
            let frame = super::islands::frame(&state);
            assert!(
                (frame.left.height - (base.plate_height + delta)).abs() <= 0.01,
                "{theme:?} {size:?}: left plate height {} vs {}",
                frame.left.height,
                base.plate_height + delta
            );
            assert!(
                (frame.middle.height - (base.middle_height + delta)).abs() <= 0.01,
                "{theme:?} {size:?}: middle plate height"
            );
            assert!(
                (frame.left.width - (base.left_width + delta)).abs() <= 0.01,
                "{theme:?} {size:?}: the search field keeps its measured width"
            );
            assert!(
                (frame.right.height - (base.plate_height + delta)).abs() <= 0.01,
                "{theme:?} {size:?}: right plate height"
            );
            let rt = runtime(state);
            for key in ["island-start", "island-search", "island-apps"] {
                let rect = element(&rt, key).rect;
                assert!(
                    rect[2] >= 32.0 && rect[3] >= 32.0,
                    "{theme:?} {size:?}: {key} hit target stays >= 32: {rect:?}"
                );
            }
            let tile = element(&rt, "island-app-0").rect;
            assert!(
                tile[3] >= 32.0,
                "{theme:?} {size:?}: app slot height stays >= 32: {tile:?}"
            );
            if theme == Theme::Material {
                let chip = element(&rt, "island-indicator-0");
                assert_eq!(
                    (chip.rect[2], chip.rect[3]),
                    (tokens::M3E_NAV_INDICATOR_W, tokens::M3E_NAV_INDICATOR_H),
                    "{size:?}: the chip keeps its compact token geometry"
                );
                assert!(
                    (chip.rect[0] - tile[0] >= 4.0)
                        && (tile[0] + tile[2] - (chip.rect[0] + chip.rect[2]) >= 4.0)
                        && (chip.rect[1] >= tile[1])
                        && (chip.rect[1] + chip.rect[3] <= tile[1] + tile[3]),
                    "{size:?}: the chip stays inset and inside the slot: chip {:?}, slot {tile:?}",
                    chip.rect
                );
                assert!(
                    (chip.radius - tokens::M3E_DOCK_CHIP_RADIUS).abs() <= 0.01,
                    "{size:?}: the chip keeps its r14 corners"
                );
            }
            let reservation = super::view::islands_resting_height_for(theme, size);
            assert!(
                (reservation - (frame.left.height.max(frame.middle.height) + base.margin)).abs()
                    <= 0.01,
                "{theme:?} {size:?}: reservation follows the chosen height"
            );
            if theme == Theme::Ios {
                let peak = (base.slot + delta) * tokens::BAR_ISLAND_PEAK_FACTOR;
                assert!(
                    peak < tokens::BAR_DOCK_PEAK_MAX,
                    "{size:?}: magnify peak {peak} stays under 96"
                );
            }
        }
        assert_eq!(
            super::view::islands_resting_height(theme),
            super::view::islands_resting_height_for(theme, DockSize::Medium),
            "{theme:?}: the legacy one-argument helper is the Medium baseline"
        );
        let mut medium = themed_islands(theme);
        medium.dock_size = DockSize::Medium;
        let medium_frame = super::islands::frame(&medium);
        assert!(
            (medium_frame.left.height - base.plate_height).abs() <= 0.01
                && (medium_frame.middle.height - base.middle_height).abs() <= 0.01
                && (medium_frame.left.width - base.left_width).abs() <= 0.01,
            "{theme:?}: Medium is the approved baseline"
        );
    }
}

#[test]
fn taskbar_tray_off_hides_the_island_tray_without_leaving_a_gap() {
    for theme in [Theme::Ios, Theme::Material, Theme::Haze] {
        let mut state = themed_islands(theme);
        state.taskbar_tray = false;
        state.bar_width = TEST_WIDTH;
        let frame = super::islands::frame(&state);
        assert_eq!(
            frame.right.width, 0.0,
            "{theme:?}: a hidden tray island claims no width"
        );
        assert!(
            (frame.middle.center_x() - TEST_WIDTH / 2.0).abs() <= 1.0,
            "{theme:?}: the app island stays centred with no empty tray gap: {:?}",
            frame.middle
        );
        let rt = runtime(state);
        assert!(
            keyed(&rt, "island-right").is_empty(),
            "{theme:?}: no tray island paints"
        );
        for key in [
            "island-wifi",
            "island-volume",
            "island-battery",
            "island-bell",
            "island-clock",
        ] {
            assert!(
                keyed(&rt, key).is_empty(),
                "{theme:?}: hidden tray omits {key}"
            );
        }
        assert!(
            !keyed(&rt, "island-left").is_empty(),
            "{theme:?}: Start remains"
        );
        assert!(
            !keyed(&rt, "island-start").is_empty(),
            "{theme:?}: Start target remains"
        );
        assert!(
            !keyed(&rt, "island-app-").is_empty(),
            "{theme:?}: apps remain"
        );
    }
}

#[test]
fn haze_hovered_slot_scales_by_bar_magnify_and_stays_inside_the_plate() {
    use crate::config::SearchAffordance;

    let mut state = islands();
    state.theme = Theme::Haze;
    state.accent = tokens::HAZE_ACCENT;
    state.search_affordance = SearchAffordance::Field;
    state.taskbar_tray = true;
    let visible = state.apps.ordered();
    let slot = 1.min(visible.len().saturating_sub(1));
    let index = visible[slot];
    state.hovered = Some(index);
    state.pointer_x = Some(super::islands::middle_slot_pointer(
        &state,
        slot,
        visible.len(),
    ));
    let mut rt = runtime(state);
    for _ in 0..90 {
        rt.frame(1.0 / 120.0);
    }
    let hovered = element(&rt, &format!("island-app-{slot}"));
    assert!(
        (hovered.scale - tokens::BAR_MAGNIFY).abs() <= 0.005,
        "the hovered Haze slot magnifies by BAR_MAGNIFY: {}",
        hovered.scale
    );
    let plate = element(&rt, "island-middle").rect;
    let painted = 40.0 * tokens::BAR_MAGNIFY;
    assert!(
        (hovered.rect[2] - painted).abs() <= 0.5,
        "the Haze slot paints 1.12x its 40 pt box: {:?}",
        hovered.rect
    );
    assert!(
        painted <= plate[3] + 0.5,
        "the magnified Haze slot fits the plate height: {painted} <= {}",
        plate[3]
    );
    assert!(
        hovered.rect[1] >= plate[1] - 0.5
            && hovered.rect[1] + hovered.rect[3] <= plate[1] + plate[3] + 0.5,
        "the magnified Haze slot stays inside the plate: slot {:?} vs plate {:?}",
        hovered.rect,
        plate
    );
    let hovered_key = format!("island-app-{slot}");
    for other in keyed(&rt, "island-app-")
        .iter()
        .filter(|tile| tile.key.as_deref() != Some(hovered_key.as_str()))
    {
        assert!(
            (other.scale - 1.0).abs() <= 0.001,
            "unhovered Haze slots stay at rest: {}",
            other.scale
        );
    }
}

#[test]
fn island_search_field_rows_are_hit_regions_covering_the_magnifier() {
    use crate::config::SearchAffordance;
    use openotch_platform::search::SearchEngine;

    use super::ShellAction;
    for theme in [Theme::Ios, Theme::Material, Theme::Haze] {
        for engine in [SearchEngine::Windows, SearchEngine::HyperSearch] {
            let mut state = islands();
            state.theme = theme;
            state.accent = match theme {
                Theme::Material => tokens::MATERIAL_SECONDARY,
                Theme::Haze => tokens::HAZE_ACCENT,
                _ => tokens::ACCENT_CYAN,
            };
            state.search_affordance = SearchAffordance::Field;
            state.search_engine = engine;
            state.display = String::from(r"\\.\DISPLAY1");
            let (shell_tx, shell_rx) = mpsc::channel();
            let (overlay_tx, overlay_rx) = mpsc::channel();
            state.shell_tx = Some(shell_tx);
            state.search_overlay_tx = Some(overlay_tx);
            let mut rt = runtime(state);
            rt.frame(0.0);
            let rect = element(&rt, "island-search").rect;
            let regions = rt.hit_regions().to_vec();
            // Hit regions are [left, top, right, bottom] in window points.
            assert!(
                regions
                    .iter()
                    .any(|region| (region[0] - rect[0]).abs() <= 0.6
                        && (region[1] - rect[1]).abs() <= 0.6
                        && (region[2] - (rect[0] + rect[2])).abs() <= 0.6
                        && (region[3] - (rect[1] + rect[3])).abs() <= 0.6),
                "{theme:?} {engine:?}: the island-search field row owns its hit region: {rect:?} vs {regions:?}"
            );
            let x = rect[0] + rect[3] * 0.35;
            let y = rect[1] + rect[3] * 0.5;
            assert!(
                regions.iter().any(|region| {
                    x >= region[0] && x <= region[2] && y >= region[1] && y <= region[3]
                }),
                "{theme:?}: the leading magnifier point is clickable"
            );
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(0.0);
            match engine {
                SearchEngine::Windows => {
                    assert_eq!(
                        shell_rx.try_recv(),
                        Ok(ShellAction::Search),
                        "{theme:?}: the Windows engine sends one search action"
                    );
                    assert!(
                        overlay_rx.try_recv().is_err(),
                        "{theme:?}: Windows never opens HyperSearch"
                    );
                }
                SearchEngine::HyperSearch => {
                    assert_eq!(
                        overlay_rx.try_recv(),
                        Ok(crate::search::SearchOverlayCommand::Open {
                            display: String::from(r"\\.\DISPLAY1"),
                            seed: String::new(),
                        }),
                        "{theme:?}: HyperSearch opens the overlay"
                    );
                    assert!(
                        shell_rx.try_recv().is_err(),
                        "{theme:?}: HyperSearch never injects Win+S"
                    );
                }
            }
            assert_eq!(
                rt.state.flyout.kind(),
                None,
                "{theme:?}: no internal Spotlight panel opens"
            );
        }
    }
}

#[test]
fn island_tray_battery_fills_by_percent_and_charges_in_every_theme() {
    for theme in [Theme::Ios, Theme::Material, Theme::Haze] {
        let mut state = islands();
        state.theme = theme;
        state.accent = match theme {
            Theme::Material => tokens::MATERIAL_SECONDARY,
            Theme::Haze => tokens::HAZE_ACCENT,
            _ => tokens::ACCENT_CYAN,
        };
        let mut widths = std::collections::BTreeMap::new();
        for percent in [None, Some(0), Some(31), Some(87), Some(100)] {
            state.tray.system.snapshot.battery_percent = percent;
            state.tray.system.snapshot.charging = Some(false);
            let rt = runtime(state.clone());
            assert!(
                rt.find("island-battery").is_some(),
                "{theme:?}: battery target"
            );
            let fills: Vec<ElementInfo> = rt
                .elements()
                .into_iter()
                .filter(|candidate| candidate.key.as_deref() == Some("battery-fill"))
                .collect();
            let bolts = rt
                .elements()
                .into_iter()
                .filter(|candidate| candidate.key.as_deref() == Some("battery-charging"))
                .count();
            assert_eq!(
                bolts, 0,
                "{theme:?}: idle battery draws no bolt at {percent:?}"
            );
            if percent.is_none() || percent == Some(0) {
                assert!(fills.is_empty(), "{theme:?}: empty outline at {percent:?}");
            } else {
                assert_eq!(fills.len(), 1, "{theme:?}: one fill at {percent:?}");
                widths.insert(percent.unwrap_or(0), fills[0].rect[2]);
            }
        }
        let full = widths[&100];
        assert!(widths[&31] < widths[&87] && widths[&87] < full, "{theme:?}");
        assert!((widths[&31] / full - 0.31).abs() < 0.01, "{theme:?}");
        assert!((widths[&87] / full - 0.87).abs() < 0.01, "{theme:?}");
        state.tray.system.snapshot.battery_percent = Some(87);
        state.tray.system.snapshot.charging = Some(true);
        let rt = runtime(state.clone());
        assert_eq!(
            rt.elements()
                .into_iter()
                .filter(|candidate| candidate.key.as_deref() == Some("battery-charging"))
                .count(),
            1,
            "{theme:?}: charging draws the bolt"
        );
    }
}

#[test]
fn islands_tray_reads_connected_snapshots_when_the_radio_snapshot_is_empty() {
    let mut state = islands();
    state.tray.radios = openotch_platform::radios::RadioSnapshot::empty();
    for theme in [Theme::Ios, Theme::Material, Theme::Haze] {
        state.theme = theme;
        state.accent = match theme {
            Theme::Material => tokens::MATERIAL_SECONDARY,
            Theme::Haze => tokens::HAZE_ACCENT,
            _ => tokens::ACCENT_CYAN,
        };
        let bar = state.tokens().bar();
        let rt = runtime(state.clone());
        let wifi = element(&rt, "island-wifi");
        assert_eq!(wifi.label.as_deref(), Some("Wi-Fi on"), "{theme:?}");
        let rect = wifi.rect;
        let active_ink = if theme == Theme::Material {
            tokens::M3E_DOCK_ON_SURFACE
        } else {
            bar.text
        };
        let lit = rt.elements().into_iter().any(|candidate| {
            candidate.text_color == Some(active_ink)
                && candidate.rect[0] >= rect[0] - 0.5
                && candidate.rect[1] >= rect[1] - 0.5
                && candidate.rect[0] + candidate.rect[2] <= rect[0] + rect[2] + 0.5
                && candidate.rect[1] + candidate.rect[3] <= rect[1] + rect[3] + 0.5
        });
        assert!(lit, "{theme:?}: the Wi-Fi glyph takes the active ink");
        if theme != Theme::Material {
            let bluetooth = element(&rt, "island-bluetooth");
            assert_eq!(
                bluetooth.label.as_deref(),
                Some("Bluetooth on"),
                "{theme:?}: a connected device proves Bluetooth on"
            );
        }
    }
    let mut unavailable = islands();
    unavailable.tray.radios = openotch_platform::radios::RadioSnapshot::empty();
    unavailable.tray.wifi = openotch_platform::wifi::WifiSnapshot::unavailable("Access denied");
    unavailable.tray.bluetooth =
        openotch_platform::bluetooth::BluetoothSnapshot::unavailable("Access denied");
    let rt = runtime(unavailable);
    assert_eq!(
        element(&rt, "island-wifi").label.as_deref(),
        Some("Wi-Fi unavailable")
    );
    assert_eq!(
        element(&rt, "island-bluetooth").label.as_deref(),
        Some("Bluetooth unavailable")
    );
}

#[test]
fn pressing_the_search_magnifier_or_field_body_launches_the_selected_engine() {
    use crate::config::SearchAffordance;
    use openotch_platform::search::SearchEngine;

    use super::ShellAction;

    for theme in [Theme::Ios, Theme::Material, Theme::Haze] {
        for engine in [SearchEngine::Windows, SearchEngine::HyperSearch] {
            for point in ["magnifier", "body"] {
                let mut state = islands();
                state.theme = theme;
                state.accent = match theme {
                    Theme::Material => tokens::MATERIAL_SECONDARY,
                    Theme::Haze => tokens::HAZE_ACCENT,
                    _ => tokens::ACCENT_CYAN,
                };
                state.search_affordance = SearchAffordance::Field;
                state.search_engine = engine;
                state.display = String::from(r"\\.\DISPLAY1");
                state.set_search_text("note");
                let (shell_tx, shell_rx) = mpsc::channel();
                let (overlay_tx, overlay_rx) = mpsc::channel();
                state.shell_tx = Some(shell_tx);
                state.search_overlay_tx = Some(overlay_tx);
                let mut rt = runtime(state);
                rt.frame(0.0);
                let row = element(&rt, "island-search").rect;
                let plate = element(&rt, "island-left").rect;
                let icon = element(&rt, "island-search-icon").rect;
                let input = element(&rt, "island-search-input").rect;
                assert!(
                    icon[2] > 0.0 && input[2] > 0.0,
                    "{theme:?} {engine:?} {point}: search glyph and input lay out"
                );
                let regions = rt.hit_regions().to_vec();
                for (name, r) in [("search row", row), ("parent plate", plate)] {
                    assert!(
                        regions.iter().any(|region| (region[0] - r[0]).abs() <= 0.6
                            && (region[1] - r[1]).abs() <= 0.6
                            && (region[2] - (r[0] + r[2])).abs() <= 0.6
                            && (region[3] - (r[1] + r[3])).abs() <= 0.6),
                        "{theme:?} {engine:?} {point}: {name} owns a hit region"
                    );
                }
                let (x, y) = if point == "magnifier" {
                    (icon[0] + icon[2] / 2.0, icon[1] + icon[3] / 2.0)
                } else {
                    (input[0] + input[2] * 0.7, input[1] + input[3] / 2.0)
                };
                assert!(
                    x >= row[0] && x <= row[0] + row[2] && y >= row[1] && y <= row[1] + row[3],
                    "{theme:?} {engine:?} {point}: press point ({x}, {y}) sits inside the search row {row:?}"
                );
                rt.pointer_down(x, y);
                rt.pointer_up(x, y);
                rt.frame(0.0);
                match engine {
                    SearchEngine::Windows => {
                        assert_eq!(
                            shell_rx.try_recv(),
                            Ok(ShellAction::SearchText(String::from("note"))),
                            "{theme:?} {point}: the Windows engine launches, not Start"
                        );
                        assert!(overlay_rx.try_recv().is_err());
                    }
                    SearchEngine::HyperSearch => {
                        assert_eq!(
                            overlay_rx.try_recv(),
                            Ok(crate::search::SearchOverlayCommand::Open {
                                display: String::from(r"\\.\DISPLAY1"),
                                seed: String::from("note"),
                            }),
                            "{theme:?} {point}: HyperSearch opens the overlay"
                        );
                        assert!(shell_rx.try_recv().is_err());
                    }
                }
                assert_eq!(
                    rt.state.flyout.kind(),
                    None,
                    "{theme:?} {engine:?} {point}: the plate press must not win (no Start/Close)"
                );
            }
        }
    }
}

#[test]
fn transparent_island_hit_bands_carry_a_visible_alpha_step_for_cpu_overlays() {
    let floor = 1.0 / 255.0;
    let rt = runtime(islands());
    let bridge = element(&rt, "island-hover-band");
    assert!(
        bridge.fill.a >= floor && bridge.fill.a < 0.01,
        "island-hover-band needs alpha >= 1/255 across the transparent gaps, got {}",
        bridge.fill.a
    );
    let mut peek = islands();
    peek.auto_hide = true;
    peek.visibility = State::Peek;
    let rt = runtime(peek);
    let edge = element(&rt, "island-edge");
    assert!(
        edge.fill.a >= floor && edge.fill.a < 0.01,
        "island-edge needs alpha >= 1/255 under ULW_ALPHA, got {}",
        edge.fill.a
    );
}

/// A three-island state at one display width with an exact app count.
fn dynamic_islands(theme: Theme, width: f32, count: usize) -> BarState {
    let accent = match theme {
        Theme::Material => tokens::MATERIAL_SECONDARY,
        Theme::Haze => tokens::HAZE_ACCENT,
        _ => tokens::ACCENT_CYAN,
    };
    let mut state = islands();
    state.theme = theme;
    state.accent = accent;
    state.bar_width = width;
    state.apps = BarApps::fixture_many(count);
    state
}

#[test]
fn wide_displays_show_every_fitting_app_without_a_fixed_cap() {
    for (theme, count_1920, count_2560) in [
        (Theme::Ios, 24usize, 30usize),
        (Theme::Material, 20, 30),
        (Theme::Haze, 24, 30),
    ] {
        let state = dynamic_islands(theme, 1920.0, count_1920);
        let frame = super::islands::frame(&state);
        let (visible, hidden) = super::islands::island_split(&state, frame.middle.width);
        assert!(
            hidden.is_empty(),
            "{theme:?}: 1920 fits all {count_1920}, hidden {:?}",
            hidden.len()
        );
        assert_eq!(visible.len(), count_1920, "{theme:?}");
        let strip = super::islands::strip_of(&state);
        let expected = count_1920 as f32 * strip.metrics.tile
            + (count_1920 - 1) as f32 * strip.metrics.gap
            + strip.pad * 2.0
            + super::geometry::dock_overflow_margin(&strip.metrics) * 2.0;
        assert!(
            (frame.middle.width - expected).abs() <= 0.6,
            "{theme:?}: middle {} vs content {expected}",
            frame.middle.width
        );
        let rt = runtime_sized(state, 1920.0, tokens::BAR_ISLAND_WINDOW_HEIGHT);
        assert_eq!(
            keyed(&rt, "island-app-").len(),
            count_1920,
            "{theme:?}: every fitting app renders"
        );
        assert!(
            rt.find("island-overflow").is_none(),
            "{theme:?}: no overflow tile when all fit"
        );

        let wide = dynamic_islands(theme, 2560.0, count_2560);
        let wide_frame = super::islands::frame(&wide);
        let (visible, hidden) = super::islands::island_split(&wide, wide_frame.middle.width);
        assert!(
            hidden.is_empty(),
            "{theme:?}: 2560 fits {count_2560}, hidden {:?}",
            hidden.len()
        );
        assert_eq!(visible.len(), count_2560, "{theme:?}");
        assert!(
            wide_frame.middle.width > frame.middle.width + 100.0,
            "{theme:?}: the plate grows with the roster and display"
        );
        let rt = runtime_sized(wide, 2560.0, tokens::BAR_ISLAND_WINDOW_HEIGHT);
        assert_eq!(keyed(&rt, "island-app-").len(), count_2560, "{theme:?}");
        assert!(rt.find("island-overflow").is_none(), "{theme:?}");

        let mut large = dynamic_islands(theme, 1920.0, count_1920);
        large.dock_size = super::DockSize::Large;
        let large_frame = super::islands::frame(&large);
        let (visible, hidden) = super::islands::island_split(&large, large_frame.middle.width);
        assert!(
            hidden.is_empty(),
            "{theme:?}: the large dock size still fits {count_1920} on 1920"
        );
        assert_eq!(visible.len(), count_1920, "{theme:?}");
        if theme != Theme::Material {
            assert!(
                large_frame.middle.width > frame.middle.width,
                "{theme:?}: larger cells grow the middle plate"
            );
        }
    }
}

#[test]
fn narrow_displays_show_fewer_apps_and_reserve_the_overflow_tile() {
    for (theme, count) in [
        (Theme::Ios, 12usize),
        (Theme::Material, 10),
        (Theme::Haze, 12),
    ] {
        let state = dynamic_islands(theme, 960.0, count);
        let frame = super::islands::frame(&state);
        let (visible, hidden) = super::islands::island_split(&state, frame.middle.width);
        assert!(!hidden.is_empty(), "{theme:?}: {count} apps overflow 960");
        assert_eq!(hidden.len(), count - visible.len());
        assert!(frame.middle.width <= 960.0 - tokens::BAR_ISLAND_MARGIN * 2.0);
        let rt = runtime_sized(state, 960.0, tokens::BAR_ISLAND_WINDOW_HEIGHT);
        assert_eq!(keyed(&rt, "island-app-").len(), visible.len(), "{theme:?}");
        assert!(
            rt.find("island-overflow").is_some(),
            "{theme:?}: overflow tile appears only when space runs out"
        );
    }
}

#[test]
fn dynamic_middle_capacity_tracks_width_without_oscillating_at_the_boundary() {
    let count = 12usize;
    let mut state = dynamic_islands(Theme::Ios, 1600.0, count);
    let reference_frame = super::islands::frame(&state);
    let (_, hidden) = super::islands::island_split(&state, reference_frame.middle.width);
    assert!(hidden.is_empty());
    let content_width = reference_frame.middle.width;
    let mut first_fit: Option<f32> = None;
    let mut width = 1000.0_f32;
    while width <= 1400.0 {
        state.bar_width = width;
        let frame = super::islands::frame(&state);
        let (visible, hidden) = super::islands::island_split(&state, frame.middle.width);
        if hidden.is_empty() {
            if first_fit.is_none() {
                first_fit = Some(width);
            }
            assert_eq!(visible.len(), count, "width {width}");
            assert!(
                (frame.middle.width - content_width).abs() <= 0.6,
                "width {width}: fit plate is content-sized {}",
                frame.middle.width
            );
        } else {
            assert!(
                first_fit.is_none(),
                "width {width}: fit regressed after {}",
                first_fit.unwrap_or(0.0)
            );
        }
        width += 0.1;
    }
    assert!(first_fit.is_some());
}

#[test]
fn grown_middle_island_keeps_preview_and_panel_anchors_on_real_slots() {
    let count = 24usize;
    let mut state = dynamic_islands(Theme::Ios, 1920.0, count);
    let order = state.apps.ordered();
    let index = order[20];
    state.hovered = Some(index);
    let frame = super::islands::frame(&state);
    let (visible, hidden) = super::islands::island_split(&state, frame.middle.width);
    assert!(hidden.is_empty());
    assert_eq!(visible.len(), count);
    let rect = super::islands::preview_target_rect(&state, frame.middle, index, visible.len())
        .expect("a visible slot has a preview target");
    let strip = super::islands::strip_of(&state);
    let margin = super::geometry::dock_overflow_margin(&strip.metrics);
    let expected_x = frame.middle.x
        + strip.pad
        + margin
        + 20.0 * (strip.metrics.tile + strip.metrics.gap)
        + strip.metrics.tile * 0.5;
    assert!(
        (rect.x + rect.width / 2.0 - expected_x).abs() <= 0.6,
        "preview stays on slot 20: {rect:?} expected x {expected_x}"
    );
    assert!(rect.x >= frame.middle.x && rect.x + rect.width <= frame.middle.right() + 0.6);

    let mut panel_state = dynamic_islands(Theme::Ios, 1920.0, count);
    panel_state.apps = BarApps::fixture_many(30);
    let frame = super::islands::frame(&panel_state);
    let (_, hidden) = super::islands::island_split(&panel_state, frame.middle.width);
    assert!(!hidden.is_empty(), "30 apps overflow the 1920 strip");
    panel_state.flyout = FlyoutState::open(FlyoutKind::Overflow, frame.middle);
    let rt = runtime_sized(panel_state, 1920.0, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let panel = element(&rt, "island-panel-overflow").rect;
    assert!(
        ((panel[0] + panel[2] / 2.0) - frame.middle.center_x()).abs() <= 0.6,
        "the overflow panel centres on the grown middle island: {panel:?} vs {}",
        frame.middle.center_x()
    );
}
