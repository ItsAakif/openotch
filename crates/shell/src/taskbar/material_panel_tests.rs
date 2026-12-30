//! Material full-panel tests: Start, Search, Quick Settings, the combined
//! centre, menus, scene registration and shared-body token rules.

use std::sync::mpsc;

use openotch_platform::bluetooth::BluetoothSnapshot;
use openotch_platform::media::MediaCommand;
use openotch_platform::notifications::{
    NotificationAccess, NotificationCommand, NotificationSnapshot,
};
use openotch_platform::search::{
    FIXTURE_NOW_UNIX_SECS as SEARCH_NOW, SearchScope, fixture_snapshot,
};
use openotch_ui::rune::{App, ElementInfo, Env, Key, KeyEvent, Mods, Runtime};
use openotch_ui::theme::{PanelTokens, Theme};
use openotch_ui::tokens;

use super::flyout::{FlyoutKind, FlyoutState};
use super::model::{BarApps, BarCatalog, BarRecent, BarTray, MenuState};
use super::panels::PanelRoom;
use super::{BarState, PowerMenuState, StartFocus, StartPage, State};

const TEST_WIDTH: f32 = tokens::BAR_WIDTH * 2.0;
const ROOM_OFFSET: f32 =
    tokens::BAR_ISLAND_MARGIN + tokens::M3E_ISLAND_HEIGHT + tokens::BAR_PANEL_ANCHOR_GAP;

fn material_state() -> BarState {
    let mut state = BarState {
        theme: Theme::Material,
        accent: tokens::MATERIAL_SECONDARY,
        visibility: State::Shown,
        islands: true,
        apps: BarApps::fixture(),
        tray: BarTray::fixture(),
        edge_inset: tokens::BAR_ISLAND_MARGIN,
        bar_width: TEST_WIDTH,
        today_ymd: (2026, 12, 6),
        centre_month: (2026, 12),
        taskbar_tray: true,
        ..BarState::default()
    };
    state.sync_start_pins(&BarApps::fixture_base_start_pins());
    state
}

fn seed_search(state: &mut BarState, query: &str) {
    let snapshot = fixture_snapshot(SearchScope::Start, query, SEARCH_NOW);
    state.set_search_text(query);
    state.search = crate::search::SearchUiState::fixture(query, snapshot);
}

fn runtime_sized(state: BarState, width: f32, height: f32) -> Runtime<BarState> {
    let mut rt = Runtime::new(
        state,
        super::view::view,
        (width, height),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    rt
}

fn runtime(state: BarState) -> Runtime<BarState> {
    runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT)
}

/// Open one flyout on its measured anchor at an explicit overlay height.
fn open_flyout(kind: FlyoutKind, overlay_h: f32) -> BarState {
    let mut state = material_state();
    state.bar_height = overlay_h;
    let frame = super::islands::frame(&state);
    let anchor = match kind {
        FlyoutKind::Start | FlyoutKind::Spotlight => frame.left,
        FlyoutKind::Overflow => frame.middle,
        _ => frame.right,
    };
    state.flyout = FlyoutState::open(kind, anchor);
    state
}

fn open_panel(state: BarState, kind: FlyoutKind, room_height: f32) -> Runtime<BarState> {
    let mut state = state;
    let height = room_height + ROOM_OFFSET;
    state.bar_height = height;
    let frame = super::islands::frame(&state);
    let anchor = match kind {
        FlyoutKind::Start | FlyoutKind::Spotlight => frame.left,
        FlyoutKind::Overflow => frame.middle,
        _ => frame.right,
    };
    state.flyout = FlyoutState::open(kind, anchor);
    runtime_sized(state, TEST_WIDTH, height)
}

fn element(rt: &Runtime<BarState>, key: &str) -> ElementInfo {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing {key}"))
}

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

fn press(rt: &mut Runtime<BarState>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

fn send_key(rt: &mut Runtime<BarState>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    rt.frame(0.0);
}

fn text_element(rt: &Runtime<BarState>, label: &str) -> ElementInfo {
    rt.elements()
        .into_iter()
        .find(|element| element.text.as_deref() == Some(label))
        .unwrap_or_else(|| panic!("missing text {label:?}"))
}

fn style(rt: &Runtime<BarState>, label: &str) -> (f32, f32) {
    let style = text_element(rt, label)
        .text_style
        .unwrap_or_else(|| panic!("{label:?} has no style"));
    (style.size, style.weight)
}

fn color(rt: &Runtime<BarState>, label: &str) -> openotch_ui::rune::Color {
    text_element(rt, label)
        .text_color
        .unwrap_or_else(|| panic!("{label:?} has no colour"))
}

fn has_text(rt: &Runtime<BarState>, label: &str) -> bool {
    rt.elements()
        .iter()
        .any(|element| element.text.as_deref() == Some(label))
}

fn room(height: f32) -> PanelRoom {
    PanelRoom {
        width: TEST_WIDTH,
        height,
    }
}

fn plan(pinned: usize, recent: usize, height: f32) -> super::start::StartPlan {
    super::start::start_plan(pinned, recent, &PanelTokens::material(), room(height))
}

fn with_notifications_tx(mut state: BarState) -> (BarState, mpsc::Receiver<NotificationCommand>) {
    let (tx, rx) = mpsc::channel();
    state.tray.notifications_tx = Some(tx);
    (state, rx)
}

fn scene_builder(name: &'static str) -> fn(&mut BarState) {
    super::island_app_spec()
        .scenes
        .iter()
        .find(|(candidate, _)| *candidate == name)
        .map(|(_, build)| *build)
        .unwrap_or_else(|| panic!("missing scene {name}"))
}

#[test]
fn material_start_planner_fills_the_three_rooms() {
    let small = plan(20, 6, 472.0);
    assert_eq!((small.pinned_shown, small.recent_shown), (6, 4));
    assert_eq!(small.height, 470.0);
    assert!(small.pinned_more_line && !small.recent_more_line);

    let tall = plan(20, 6, 652.0);
    assert_eq!((tall.pinned_shown, tall.recent_shown), (12, 6));
    assert_eq!(tall.pinned_more, 8);
    assert_eq!(tall.recent_more, 0);
    assert!(tall.pinned_more_line, "the 8 more line fits the room");
    assert_eq!(tall.height, 602.0);

    let full = plan(20, 6, 676.0);
    assert_eq!((full.pinned_shown, full.recent_shown), (18, 6));
    assert_eq!(full.pinned_more, 2);
    assert!(
        !full.pinned_more_line,
        "the full body leaves no more-line slack"
    );
    assert_eq!(full.height, 656.0);
}

#[test]
fn material_start_planner_outcomes_render_in_the_tree() {
    for (overlay_h, room_height, expected_cells, expected_recent, expected_height) in [
        (540.0, 472.0, 6usize, 4usize, 470.0),
        (720.0, 652.0, 12, 6, 602.0),
        (744.0, 676.0, 18, 6, 656.0),
    ] {
        let mut state = material_state();
        state.bar_height = overlay_h;
        state.apps = BarApps::fixture_pinned_many();
        state.catalog = BarCatalog::fixture();
        state.recent = BarRecent::fixture();
        state.sync_start_pins(&BarApps::fixture_start_pins());
        let frame = super::islands::frame(&state);
        state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
        let rt = runtime_sized(state, TEST_WIDTH, overlay_h);
        let panel = element(&rt, "island-panel-start").rect;
        assert_eq!(panel[2], 560.0, "room {room_height}");
        assert_eq!(panel[3], expected_height, "room {room_height}");
        assert_eq!(
            keyed(&rt, "start-app-").len(),
            expected_cells,
            "pinned cells at room {room_height}"
        );
        assert_eq!(
            keyed(&rt, "start-recent-file-").len(),
            expected_recent,
            "recent files at room {room_height}"
        );
        assert!(panel[1] >= 0.0, "room {room_height}");
        assert_eq!(
            keyed(&rt, "start-pinned-more").len(),
            usize::from(room_height != 676.0)
        );
    }
}

#[test]
fn material_start_header_footer_and_focus_ring() {
    let mut state = open_flyout(FlyoutKind::Start, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    state.catalog = BarCatalog::fixture();
    let rt = runtime(state);
    let panel = element(&rt, "island-panel-start").rect;
    assert_eq!((panel[2], panel[3]), (560.0, 440.0));
    let header_top = panel[1] + tokens::M3E_PANEL_PADDING;
    let title = text_element(&rt, "Start");
    assert_eq!(style(&rt, "Start"), (16.0, 500.0));
    assert_eq!(style(&rt, "Sunday, December 6"), (12.0, 500.0));
    assert_eq!(
        color(&rt, "Sunday, December 6"),
        tokens::MATERIAL_ON_SURFACE_VARIANT
    );
    let date = text_element(&rt, "Sunday, December 6");
    assert!(
        title.rect[1] >= header_top - 0.5 && date.rect[1] + date.rect[3] <= header_top + 44.5,
        "the stacked header keeps title and date inside 44 pt: {title:?} {date:?}"
    );
    assert!(
        date.rect[1] >= title.rect[1] + title.rect[3] - 0.5,
        "the date subtitle stacks below the title"
    );
    let field = element(&rt, "start-search-row").rect;
    assert_eq!(field[3], 48.0);
    assert_eq!(field[1], header_top + 44.0 + tokens::M3E_PANEL_GAP);
    assert_eq!(element(&rt, "start-search-row").radius, 12.0);
    assert_eq!(
        element(&rt, "start-search-row").fill,
        tokens::MATERIAL_SURFACE_CONTAINER_HIGH
    );

    let cells = keyed(&rt, "start-app-");
    assert_eq!(cells.len(), 2);
    assert!((cells[0].rect[2] - 82.0).abs() <= 0.05);
    assert_eq!(cells[0].rect[3], 76.0);
    assert_eq!(style(&rt, "Notepad"), (12.0, 500.0));

    let footer = element(&rt, "start-footer").rect;
    assert_eq!(footer[3], 48.0);
    let avatar = rt
        .elements()
        .into_iter()
        .find(|element| {
            (element.rect[2] - 28.0).abs() <= 0.05 && (element.rect[3] - 28.0).abs() <= 0.05
        })
        .expect("the 28 pt footer avatar");
    assert_eq!(avatar.fill, tokens::MATERIAL_SURFACE_CONTAINER_HIGH);
    assert_eq!(avatar.radius, 14.0);
    assert!(
        avatar.border_color.is_none(),
        "the Material avatar has no rim"
    );
    assert_eq!(color(&rt, "O"), tokens::MATERIAL_TEXT);
    assert_eq!(style(&rt, "Openotch"), (14.0, 500.0));
    let gear = element(&rt, "start-gear");
    assert_eq!((gear.rect[2], gear.rect[3]), (40.0, 40.0));
    assert_eq!(gear.label.as_deref(), Some("Settings"));
    assert!(gear.focusable, "the Windows Settings gear is always active");
    let power = element(&rt, "start-power");
    assert_eq!((power.rect[2], power.rect[3]), (40.0, 40.0));
    assert!(power.focusable);
    assert!(keyed(&rt, "start-app-1")[0].border_color.is_none());

    let mut state = open_flyout(FlyoutKind::Start, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    state.start_focus = Some(StartFocus::Pinned(1));
    let rt = runtime(state);
    let focused = keyed(&rt, "start-app-1");
    assert_eq!(focused.len(), 1);
    assert_eq!(
        focused[0].border_color,
        Some(tokens::MATERIAL_PRIMARY),
        "the focused cell paints the 3 pt primary ring"
    );
    assert_eq!(focused[0].fill, PanelTokens::material().state_focus);
}

#[test]
fn material_start_footer_gear_power_and_power_menu() {
    let mut state = open_flyout(FlyoutKind::Start, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    assert!(!state.settings_available);
    let (shell_tx, shell_rx) = mpsc::channel();
    state.shell_tx = Some(shell_tx);
    let mut rt = runtime(state);
    let gear = element(&rt, "start-gear");
    assert_eq!(gear.label.as_deref(), Some("Settings"));
    assert!(gear.focusable);
    press(&mut rt, "start-gear");
    assert_eq!(shell_rx.try_recv(), Ok(super::ShellAction::WindowsSettings));

    let mut state = open_flyout(FlyoutKind::Start, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    state.catalog = BarCatalog::fixture();
    state.recent = BarRecent::fixture();
    let (power_tx, power_rx) = mpsc::channel();
    state.tray.power_tx = Some(power_tx);
    let mut rt = runtime(state);
    press(&mut rt, "start-power");
    assert!(matches!(rt.state.power_menu, PowerMenuState::Open { .. }));
    let menu = element(&rt, "island-power-menu");
    assert_eq!((menu.rect[2], menu.rect[3]), (200.0, 220.0));
    assert_eq!(
        (menu.radius, menu.fill),
        (tokens::M3E_MENU_RADIUS, tokens::MATERIAL_MENU_SURFACE)
    );
    assert_eq!(menu.border_color, Some(tokens::M3E_PANEL_GLASS_RIM_TOP));
    let mut previous_bottom: Option<f32> = None;
    for (key, label) in [
        ("power-lock", "Lock"),
        ("power-sleep", "Sleep"),
        ("power-restart", "Restart"),
        ("power-shutdown", "Shut down"),
    ] {
        let row = element(&rt, key);
        assert_eq!((row.rect[3], row.radius), (48.0, 16.0), "{key}");
        assert!(row.focusable, "{key}");
        assert!(has_text(&rt, label));
        if let Some(bottom) = previous_bottom {
            assert!((row.rect[1] - bottom - 4.0).abs() <= 0.5, "{key} gap");
        }
        previous_bottom = Some(row.rect[1] + row.rect[3]);
    }
    send_key(&mut rt, Key::Escape);
    assert_eq!(rt.state.power_menu, PowerMenuState::Closed);
    assert!(rt.state.flyout.is_open());
    assert!(power_rx.try_recv().is_err());

    let mut state = open_flyout(FlyoutKind::Start, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    state.power_menu = PowerMenuState::Open {
        armed: None,
        focus: None,
    };
    let rt = runtime(state);
    let menu = element(&rt, "island-power-menu");
    assert_eq!((menu.rect[2], menu.rect[3]), (200.0, 252.0));
    assert_eq!(menu.fill, tokens::MATERIAL_MENU_SURFACE);
    let lock = element(&rt, "power-lock");
    assert_eq!(lock.label.as_deref(), Some("Lock: unavailable"));
    assert!(!lock.focusable);
    assert_eq!(element(&rt, "power-reason").rect[3], 32.0);
    assert!(
        has_text(&rt, "Lock") && !has_text(&rt, "Lock: unavailable"),
        "the Material row keeps its action name and the reason row carries the state"
    );
    assert_eq!(color(&rt, "Lock").a, tokens::MATERIAL_STATE_DISABLED);
}

#[test]
fn material_all_apps_has_back_sections_rows_and_new_chip() {
    let mut state = material_state();
    scene_builder("taskbar-material-islands-start-all")(&mut state);
    assert_eq!(state.start_page, StartPage::All);
    assert_eq!(state.catalog.snapshot.entries.len(), 4);
    let mut rt = runtime(state);
    let panel = element(&rt, "island-panel-start").rect;
    assert_eq!(panel[2], 560.0);
    assert_eq!(element(&rt, "start-back").rect[2], 40.0);
    assert_eq!(element(&rt, "start-back").rect[3], 40.0);
    assert_eq!(element(&rt, "start-back").radius, 20.0);
    assert_eq!(style(&rt, "All apps"), (16.0, 500.0));
    let sections = keyed(&rt, "start-section-");
    assert_eq!(sections.len(), 2, "C and P sections");
    for section in &sections {
        assert_eq!(section.rect[3], 20.0);
    }
    let rows = keyed(&rt, "start-app-row-");
    assert_eq!(rows.len(), 4);
    for row in &rows {
        assert_eq!((row.rect[3], row.radius), (48.0, 16.0));
    }
    let chips = keyed(&rt, "start-new-");
    assert_eq!(chips.len(), 1, "Photos is the New app");
    assert_eq!(
        (chips[0].rect[3], chips[0].radius, chips[0].fill),
        (24.0, 8.0, tokens::MATERIAL_PRIMARY_CONTAINER)
    );
    assert_eq!(color(&rt, "New"), tokens::MATERIAL_ON_PRIMARY_CONTAINER);
    assert!(
        rt.elements().iter().any(|element| element.scroll_axes[1]),
        "the merged All apps list is a scroll viewport"
    );
    let footer = element(&rt, "start-footer").rect;
    let last = rows
        .iter()
        .map(|row| row.rect[1] + row.rect[3])
        .fold(0.0_f32, f32::max);
    assert!(
        last <= footer[1] + 0.5,
        "the four rows fit above the footer: {last} vs {}",
        footer[1]
    );
    press(&mut rt, "start-back");
    assert_eq!(rt.state.start_page, StartPage::Home);
    assert!(rt.find("start-back").is_none());
}

#[test]
fn material_search_uses_shared_tokens_and_new_copy() {
    let panel = PanelTokens::material();
    let mut state = material_state();
    state.bar_height = 540.0;
    let frame = super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::Spotlight, frame.left);
    let rt = runtime(state);
    let panel_rect = element(&rt, "island-panel-search").rect;
    assert_eq!((panel_rect[2], panel_rect[3]), (360.0, 272.0));
    assert!(has_text(&rt, "Type to search apps, settings and files"));
    assert_eq!(element(&rt, "search-field-row").rect[3], 48.0);
    assert_eq!(element(&rt, "search-field-row").radius, 12.0);
    assert_eq!(style(&rt, "Search"), (16.0, 500.0));

    let mut empty = material_state();
    empty.bar_height = 540.0;
    empty.catalog = BarCatalog::fixture();
    seed_search(&mut empty, "zzz");
    let frame = super::islands::frame(&empty);
    empty.flyout = FlyoutState::open(FlyoutKind::Spotlight, frame.left);
    let rt = runtime(empty);
    assert!(has_text(&rt, "No results for \"zzz\""));
    assert!(rt.find("search-empty").is_some());

    let mut note = material_state();
    note.bar_height = 540.0;
    note.catalog = BarCatalog::fixture();
    seed_search(&mut note, "note");
    let frame = super::islands::frame(&note);
    note.flyout = FlyoutState::open(FlyoutKind::Spotlight, frame.left);
    let rt = runtime(note);
    let rows = keyed(&rt, "search-result-");
    assert!(!rows.is_empty());
    for row in &rows {
        assert_eq!((row.rect[3], row.radius), (44.0, 16.0));
    }
    assert!(
        rt.elements()
            .iter()
            .any(|element| element.text.as_deref() == Some("Ctrl+Shift+Enter"))
    );
    assert!(
        rt.elements()
            .iter()
            .all(|element| element.text.as_deref() != Some("Shift+Enter"))
    );
    assert_eq!(panel.search.pane_width, 196.0);

    let mut query = material_state();
    query.catalog = BarCatalog::fixture();
    seed_search(&mut query, "calc");
    let height = super::start::panel_height(&query, &panel, room(472.0));
    assert!(
        height > 0.0 && height <= 472.0,
        "a Start search query is content-driven and clamped to the room: {height}"
    );
}

#[test]
fn material_quick_settings_is_compact_with_pills_sliders_tiles_and_footer() {
    let mut state = open_flyout(FlyoutKind::QuickSettings, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    state.tray.radios.wifi = Some(true);
    state.tray.radios.bluetooth = Some(false);
    state.tray.audio.output_name = Some(String::from("Speakers"));
    let (radio_tx, _radio_rx) = mpsc::channel();
    state.tray.radios_tx = Some(radio_tx);
    let card = PanelTokens::material()
        .quick
        .card
        .expect("Material selects the compact card");
    let rt = runtime(state);
    let panel = element(&rt, "island-panel-control");
    assert_eq!((panel.rect[2], panel.rect[3]), (360.0, 460.0));
    assert_eq!(
        panel.rect[1] + panel.rect[3],
        tokens::BAR_ISLAND_WINDOW_HEIGHT
            - tokens::BAR_ISLAND_MARGIN
            - tokens::M3E_ISLAND_HEIGHT
            - card.float_margin
    );
    assert_eq!(panel.radius, 28.0);
    assert_eq!(panel.fill, tokens::M3E_CONTROL_GLASS);
    assert_eq!(panel.border_color, Some(tokens::M3E_CONTROL_RIM));

    let wifi = element(&rt, "control-wifi");
    let bluetooth = element(&rt, "control-bluetooth");
    assert_eq!((wifi.rect[3], wifi.radius), (56.0, 18.0));
    assert_eq!(wifi.fill, tokens::M3E_CONTROL_CONTAINER_HIGH);
    assert_eq!(
        text_element(&rt, "HomeNet").text_color,
        Some(tokens::M3E_CONTROL_ON_SURFACE_MUTED)
    );
    let title = text_element(&rt, "Wi-Fi")
        .text_style
        .expect("compact pill title style");
    assert_eq!((title.size, title.weight), (14.0, 600.0));
    let subtitle = text_element(&rt, "HomeNet")
        .text_style
        .expect("compact pill subtitle style");
    assert_eq!((subtitle.size, subtitle.weight), (12.0, 500.0));
    assert_eq!(bluetooth.fill, tokens::M3E_CONTROL_CONTAINER);
    assert_eq!(
        text_element(&rt, "Bluetooth").text_color,
        Some(tokens::M3E_CONTROL_ON_SURFACE)
    );
    let pill_width = (360.0 - 28.0 - 10.0) / 2.0;
    assert!((wifi.rect[2] - pill_width).abs() <= 0.5);
    assert!(
        (bluetooth.rect[0] - (wifi.rect[0] + wifi.rect[2]) - 10.0).abs() <= 0.5,
        "two pills per row with the 10 pt gap"
    );
    let sound = element(&rt, "control-sound");
    let power = element(&rt, "control-power-mode");
    assert_eq!(sound.rect[3], 56.0);
    assert_eq!(power.rect[3], 56.0);
    assert!((sound.rect[1] - (wifi.rect[1] + wifi.rect[3]) - 10.0).abs() <= 0.5);
    assert_eq!(element(&rt, "control-wifi-icon").rect[2], 34.0);
    assert_eq!(element(&rt, "control-wifi-chevron").rect[2], 14.0);

    assert!(rt.find("control-media").is_none(), "idle has no media pill");
    assert!(!has_text(&rt, "Nothing playing"));

    let volume = element(&rt, "control-volume-slider");
    let brightness = element(&rt, "control-brightness-slider");
    assert_eq!((volume.rect[3], brightness.rect[3]), (44.0, 44.0));
    assert_eq!((volume.radius, brightness.radius), (22.0, 22.0));
    assert!((volume.rect[2] - 332.0).abs() <= 0.5);
    assert!((brightness.rect[2] - 332.0).abs() <= 0.5);
    assert!((volume.rect[1] - (sound.rect[1] + sound.rect[3]) - 10.0).abs() <= 0.5);
    assert!((brightness.rect[1] - (volume.rect[1] + volume.rect[3]) - 10.0).abs() <= 0.5);
    assert!(!has_text(&rt, "Volume"));
    assert!(!has_text(&rt, "62%"));
    let track = element(&rt, "control-volume-track");
    assert_eq!(track.role, "slider");
    assert!((track.rect[2] - 332.0).abs() <= 0.5);
    assert_eq!(track.rect[3], 44.0, "the track is the 44 pt pill itself");
    let fill = element(&rt, "control-volume-fill");
    assert_eq!(fill.rect[3], 44.0);
    assert_eq!(fill.fill, tokens::MATERIAL_PRIMARY);
    assert!(
        (fill.rect[2] - (0.62_f32 * 332.0).max(44.0)).abs() <= 0.6,
        "the accent fill grows from the left: {:?}",
        fill.rect
    );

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
    let tile_width = (332.0 - 30.0) / 4.0;
    let first = element(&rt, keys[0]).rect;
    assert!((first[1] - (brightness.rect[1] + brightness.rect[3]) - 10.0).abs() <= 0.6);
    for (index, key) in keys.iter().enumerate() {
        let tile = element(&rt, key);
        assert!((tile.rect[2] - tile_width).abs() <= 0.6, "{key} width");
        assert_eq!((tile.rect[3], tile.radius), (72.0, 18.0), "{key}");
        let expected_x = first[0] + (index % 4) as f32 * (tile_width + 10.0);
        let expected_y = first[1] + (index / 4) as f32 * (72.0 + 10.0);
        assert!((tile.rect[0] - expected_x).abs() <= 0.6, "{key} x");
        assert!((tile.rect[1] - expected_y).abs() <= 0.6, "{key} y");
    }
    assert_eq!(element(&rt, "control-airplane").fill, card.container);
    assert!(keyed(&rt, "control-toggle-").is_empty());

    let footer = element(&rt, "control-footer");
    assert_eq!(footer.rect[3], 28.0);
    assert_eq!(
        element(&rt, "control-status-battery").label.as_deref(),
        Some("Battery: 87% - Plugged in")
    );
    let gear = element(&rt, "control-gear");
    assert_eq!((gear.rect[2], gear.rect[3]), (28.0, 28.0));
    assert_eq!(gear.label.as_deref(), Some("Settings: unavailable"));
    assert!(!gear.focusable);
    assert_eq!(
        element(&rt, "control-lock").label.as_deref(),
        Some("Lock: unavailable")
    );
    assert!(!element(&rt, "control-lock").focusable);
    assert!(element(&rt, "control-power").focusable);

    let mut expanded = open_flyout(FlyoutKind::QuickSettings, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    expanded.tray.radios.wifi = Some(true);
    expanded.tray.radios.bluetooth = Some(false);
    let (radio_tx, radio_rx) = mpsc::channel();
    expanded.tray.radios_tx = Some(radio_tx);
    let mut rt = runtime(expanded);
    press(&mut rt, "control-bluetooth");
    assert_eq!(
        rt.state.quick_page,
        super::QuickPage::Bluetooth,
        "the Bluetooth pill expands its inline detail card"
    );
    rt.frame(1.0);
    rt.frame(0.0);
    assert!(rt.find("bluetooth-detail").is_some());
    assert!(
        rt.find("control-bluetooth").is_some(),
        "the connectivity pills stay visible"
    );
    assert!(
        radio_rx.try_recv().is_err(),
        "the pill body never toggles the radio"
    );
}

#[test]
fn material_quick_settings_media_and_mixed_states() {
    let mut state = open_flyout(FlyoutKind::QuickSettings, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    state.tray.apply_media(BarTray::fixture_media_with_art());
    let (media_tx, media_rx) = mpsc::channel();
    state.tray.media_tx = Some(media_tx);
    let mut rt = runtime(state);
    let media = element(&rt, "control-media");
    assert_eq!((media.rect[3], media.radius), (56.0, 18.0));
    assert!(has_text(&rt, "Headless Fixture"));
    assert!(has_text(&rt, "Openotch Scene"));
    assert!(!has_text(&rt, "0:46 / 3:00"));
    let art = element(&rt, "control-media-art");
    assert_eq!((art.rect[2], art.rect[3]), (34.0, 34.0));
    assert_eq!(
        (
            element(&rt, "control-media-art-pixels").rect[2],
            element(&rt, "control-media-art-pixels").rect[3]
        ),
        (34.0, 34.0)
    );
    let play = element(&rt, "control-media-play");
    assert!(play.focusable);
    press(&mut rt, "control-media-play");
    assert_eq!(media_rx.try_recv(), Ok(MediaCommand::TogglePlayPause));
    press(&mut rt, "control-media-next");
    assert_eq!(media_rx.try_recv(), Ok(MediaCommand::Next));
    assert!(rt.find("control-media-prev").is_none());

    let mut state = open_flyout(FlyoutKind::QuickSettings, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    state.tray.radios.wifi = Some(true);
    state.tray.radios.bluetooth = Some(false);
    state.tray.audio.muted = true;
    state.tray.audio.volume_percent = 45;
    state.tray.audio.output_name = Some(String::from("Speakers"));
    state.tray.brightness.supported = true;
    state.tray.brightness.percent = Some(64);
    state.tray.system.snapshot.battery_percent = Some(31);
    state.tray.system.snapshot.charging = Some(false);
    state.settings_available = true;
    state.tray.apply_media(BarTray::fixture_media_with_art());
    let (shell_tx, shell_rx) = mpsc::channel();
    state.shell_tx = Some(shell_tx);
    let mut rt = runtime(state);
    let card = PanelTokens::material()
        .quick
        .card
        .expect("Material selects the compact card");
    assert_eq!(
        element(&rt, "control-wifi").fill,
        tokens::M3E_CONTROL_CONTAINER_HIGH
    );
    assert_eq!(
        element(&rt, "control-bluetooth").fill,
        tokens::M3E_CONTROL_CONTAINER
    );
    assert_eq!(
        element(&rt, "control-sound").fill,
        tokens::M3E_CONTROL_CONTAINER
    );
    assert!(has_text(&rt, "Muted"));
    assert!(!has_text(&rt, "45%"));
    assert!(!has_text(&rt, "64%"));
    assert!(has_text(&rt, "31%"));
    assert_eq!(
        element(&rt, "control-mute").fill,
        card.accent,
        "the muted Mute tile is the saturated accent"
    );
    assert_eq!(text_element(&rt, "Mute").text_color, Some(card.on_accent));
    let gear = element(&rt, "control-gear");
    assert_eq!(gear.label.as_deref(), Some("Settings"));
    assert!(gear.focusable);
    rt.update(|_, tx| tx.focus_when_shown("control-gear", false));
    rt.frame(0.0);
    rt.key(KeyEvent {
        key: Key::Text(String::from(" ")),
        mods: Mods::default(),
    });
    rt.frame(0.0);
    assert_eq!(shell_rx.try_recv(), Ok(super::ShellAction::WindowsSettings));
}

#[test]
fn material_quick_settings_unavailable_disables_controls_without_hit() {
    let mut state = open_flyout(FlyoutKind::QuickSettings, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    state.tray.radios.wifi = None;
    state.tray.radios.bluetooth = None;
    state.tray.wifi =
        openotch_platform::wifi::WifiSnapshot::unavailable("Access denied by Windows");
    state.tray.bluetooth = BluetoothSnapshot::unavailable("Access denied by Windows");
    state.tray.audio = openotch_platform::audio::AudioSnapshot::unavailable();
    state.tray.brightness = openotch_platform::brightness::BrightnessSnapshot::unsupported();
    state.tray.system.snapshot.battery_percent = None;
    state.tray.system.snapshot.charging = None;
    state
        .tray
        .apply_media(openotch_platform::media::MediaSnapshot::empty());
    state.settings_available = false;
    let (radio_tx, radio_rx) = mpsc::channel();
    state.tray.radios_tx = Some(radio_tx);
    let rt = runtime(state);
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
            "{key}"
        );
    }
    assert_eq!(
        text_element(&rt, "Wi-Fi").text_color,
        Some(card.text_disabled)
    );
    for key in [
        "control-lock",
        "control-gear",
        "control-volume-track",
        "control-brightness-track",
    ] {
        assert!(!element(&rt, key).focusable, "{key}");
    }
    assert!(rt.find("control-volume-fill").is_none());
    assert!(rt.find("control-brightness-fill").is_none());
    assert!(rt.find("control-media").is_none());
    assert!(!has_text(&rt, "Nothing playing"));
    assert!(has_text(&rt, "Battery unavailable"));
    assert_eq!(
        element(&rt, "control-status-battery").label.as_deref(),
        Some("Battery: Battery unavailable")
    );
    assert!(radio_rx.try_recv().is_err());
    assert_eq!(element(&rt, "island-panel-control").rect[3], 460.0);
}

#[test]
fn material_centre_has_fixed_372_rows_and_calendar_geometry() {
    for (room_height, expected_rows) in [(468.0, 1usize), (648.0, 4), (672.0, 4)] {
        let mut state = material_state();
        state.tray.notifications = BarTray::fixture_notifications_many();
        let (state, _rx) = with_notifications_tx(state);
        let rt = open_panel(state, FlyoutKind::Notifications, room_height);
        let panel = element(&rt, "island-panel-notifications").rect;
        assert_eq!((panel[2], panel[3]), (360.0, room_height));
        assert_eq!(element(&rt, "centre-calendar").rect[3], 252.0);
        assert_eq!(element(&rt, "centre-calendar-header").rect[3], 24.0);
        assert_eq!(element(&rt, "centre-calendar-weekdays").rect[3], 16.0);
        assert_eq!(element(&rt, "centre-calendar-grid").rect[3], 168.0);
        assert_eq!(element(&rt, "centre-calendar-events").rect[3], 36.0);
        let scroll = element(&rt, "centre-scroll").rect;
        let rows: Vec<_> = keyed(&rt, "notification-")
            .into_iter()
            .filter(|row| row.role == "article")
            .collect();
        assert_eq!(rows.len(), 6);
        for row in &rows {
            assert_eq!(row.rect[3], 64.0);
        }
        assert!(
            (rows[1].rect[1] - (rows[0].rect[1] + rows[0].rect[3]) - 8.0).abs() <= 0.5,
            "notification rows use an 8 pt gap"
        );
        let full = rows
            .iter()
            .filter(|row| {
                row.rect[1] >= scroll[1] - 0.5
                    && row.rect[1] + row.rect[3] <= scroll[1] + scroll[3] + 0.5
            })
            .count();
        assert_eq!(
            full, expected_rows,
            "visible full rows at room {room_height}"
        );
        assert_eq!(rt.scroll_at_bottom("centre-scroll"), Some(false));
        assert!(rt.state.flyout.is_open());
    }

    let (state, _rx) = with_notifications_tx(material_state());
    let mut rt = open_panel(state, FlyoutKind::Calendar, 468.0);
    let today = element(&rt, "centre-today");
    assert_eq!(
        (today.rect[2], today.rect[3], today.radius, today.fill),
        (24.0, 24.0, 12.0, tokens::MATERIAL_PRIMARY_CONTAINER)
    );
    assert_eq!(color(&rt, "6"), tokens::MATERIAL_ON_PRIMARY_CONTAINER);
    assert_eq!(style(&rt, "December 2026"), (16.0, 500.0));
    for weekday in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"] {
        assert_eq!(style(&rt, weekday), (12.0, 500.0));
    }
    assert_eq!(style(&rt, "No events today"), (12.0, 500.0));
    let days = keyed(&rt, "centre-day-");
    assert_eq!(days.len(), 42);
    assert_eq!(days.iter().filter(|day| day.rect[3] == 28.0).count(), 42);
    let min_width = days.iter().map(|day| day.rect[2]).fold(f32::MAX, f32::min);
    let max_width = days.iter().map(|day| day.rect[2]).fold(0.0_f32, f32::max);
    assert!(max_width - min_width <= 0.5);
    assert!((min_width - 332.0 / 7.0).abs() <= 0.1);
    for key in [
        "centre-calendar-prev",
        "centre-calendar-next",
        "centre-calendar-today",
    ] {
        assert_eq!(element(&rt, key).rect[3], 28.0, "{key}");
    }
    press(&mut rt, "centre-calendar-prev");
    assert_eq!(rt.state.centre_month, (2026, 11));
    press(&mut rt, "centre-calendar-next");
    assert_eq!(rt.state.centre_month, (2026, 12));
    rt.update(|_, tx| tx.focus_when_shown("centre-calendar-grid", false));
    rt.frame(0.0);
    send_key(&mut rt, Key::Right);
    assert_eq!(rt.state.centre_month, (2027, 1));
}

#[test]
fn material_centre_meta_line_clear_all_empty_and_denied() {
    let (state, rx) = with_notifications_tx(material_state());
    let mut rt = open_panel(state, FlyoutKind::Notifications, 468.0);
    let panel = element(&rt, "island-panel-notifications").rect;
    assert_eq!((panel[2], panel[3]), (360.0, 468.0));
    let newest = element(&rt, "notification-2");
    assert_eq!(newest.rect[3], 64.0);
    assert_eq!(
        newest.label.as_deref(),
        Some("Design review: Weekly review starts in 10 minutes")
    );
    assert_eq!(
        style(&rt, "Weekly review starts in 10 minutes"),
        (14.0, 500.0)
    );
    assert_eq!(style(&rt, "Design review \u{00b7} 9:41 AM"), (12.0, 500.0));
    assert_eq!(
        color(&rt, "Design review \u{00b7} 9:41 AM"),
        tokens::MATERIAL_ON_SURFACE_VARIANT
    );
    let icon = element(&rt, "notification-icon-2");
    assert_eq!((icon.rect[2], icon.rect[3]), (24.0, 24.0));
    assert_eq!(icon.fill.a, 0.0);
    assert!(rt.find("notification-time-2").is_none());
    assert_eq!(style(&rt, "Notifications"), (12.0, 500.0));
    let clear = element(&rt, "notifications-clear");
    assert_eq!(
        (clear.rect[3], clear.radius, clear.fill),
        (40.0, 16.0, tokens::TRANSPARENT)
    );
    assert_eq!(color(&rt, "Clear all"), tokens::MATERIAL_PRIMARY);
    assert_eq!(style(&rt, "Clear all"), (14.0, 500.0));
    assert!(clear.focusable);
    press(&mut rt, "notifications-clear");
    assert_eq!(rx.try_recv(), Ok(NotificationCommand::ClearAll));
    assert!(rx.try_recv().is_err());
    assert_eq!(rt.state.tray.notifications.items.len(), 2);

    let rt = open_panel(material_state(), FlyoutKind::Notifications, 468.0);
    assert_eq!(element(&rt, "island-panel-notifications").rect[3], 454.0);
    assert!(rt.find("notifications-clear").is_none());
    assert_eq!(
        keyed(&rt, "notification-")
            .iter()
            .filter(|row| row.role == "article")
            .count(),
        2
    );

    let mut state = material_state();
    state.tray.notifications = BarTray::fixture_notifications_empty();
    let (state, _rx) = with_notifications_tx(state);
    let rt = open_panel(state, FlyoutKind::Notifications, 468.0);
    assert_eq!(element(&rt, "island-panel-notifications").rect[3], 366.0);
    assert!(has_text(&rt, "No notifications"));
    assert!(rt.find("notifications-clear").is_none());
    assert!(
        keyed(&rt, "notification-")
            .iter()
            .all(|row| row.role != "article")
    );

    let mut state = material_state();
    state.tray.notifications = BarTray::fixture_notifications_denied();
    let (state, _rx) = with_notifications_tx(state);
    let rt = open_panel(state, FlyoutKind::Notifications, 468.0);
    assert_eq!(element(&rt, "island-panel-notifications").rect[3], 366.0);
    let reason = "Windows denied notification access. Allow Openotch in Settings > Privacy & security > Notifications.";
    assert!(has_text(&rt, reason));
    assert!(!has_text(&rt, "No notifications"));
    assert!(rt.find("notifications-clear").is_none());
    assert!(
        keyed(&rt, "notification-")
            .iter()
            .all(|row| row.role != "article")
    );

    let mut state = material_state();
    state.tray.notifications = NotificationSnapshot::empty();
    let rt = open_panel(state, FlyoutKind::Notifications, 468.0);
    assert_eq!(element(&rt, "island-panel-notifications").rect[3], 366.0);
    assert!(has_text(&rt, "Notifications unavailable"));
    assert!(rt.find("notifications-clear").is_none());
}

#[test]
fn material_jump_bar_and_preview_menus_use_their_surfaces() {
    let frame = super::islands::frame(&material_state());
    let mut state = material_state();
    let index = *state.apps.ordered().first().expect("fixture apps");
    let app = state.apps.snapshot.apps.get(index).expect("fixture app");
    state.menu = Some(MenuState {
        x: frame.middle.center_x(),
        y: frame.middle.y,
        app: Some(app.id.clone()),
    });
    let rt = runtime(state);
    let jump = element(&rt, "app-menu");
    assert_eq!(
        (jump.rect[2], jump.rect[3]),
        (200.0, 464.0),
        "the menu caps at the 464 pt room above the plate and scrolls"
    );
    assert_eq!(
        (jump.radius, jump.fill),
        (tokens::M3E_MENU_RADIUS, tokens::MATERIAL_MENU_SURFACE)
    );
    for key in [
        "app-menu-runas",
        "app-menu-location",
        "app-menu-pin-dock",
        "app-menu-pin-start",
        "app-menu-properties",
        "app-menu-fit",
        "app-menu-close",
        "app-menu-endtask",
    ] {
        let row = element(&rt, key);
        assert_eq!((row.rect[3], row.radius), (48.0, 16.0), "{key}");
    }

    let mut state = material_state();
    state.menu = Some(MenuState {
        x: 700.0,
        y: 500.0,
        app: None,
    });
    let rt = runtime(state);
    let bar = element(&rt, "bar-context-menu");
    assert_eq!((bar.rect[2], bar.rect[3]), (200.0, 116.0));
    assert_eq!(
        (bar.radius, bar.fill),
        (tokens::M3E_MENU_RADIUS, tokens::MATERIAL_MENU_SURFACE)
    );
    assert_eq!(bar.fill, tokens::MATERIAL_SURFACE_CONTAINER_LOW);

    let mut state = material_state();
    let visible = state.apps.ordered();
    let slot = visible
        .iter()
        .position(|&candidate| state.apps.snapshot.apps[candidate].name == "File Explorer")
        .expect("File Explorer is running");
    state.hovered = visible.get(slot).copied();
    state.pointer_x = Some(super::islands::middle_slot_pointer(
        &state,
        slot,
        visible.len(),
    ));
    let rt = runtime(state);
    let preview = element(&rt, "island-preview");
    assert_eq!(preview.rect[2], 416.0);
    assert!(
        rt.elements().iter().any(|card| {
            card.fill == tokens::MATERIAL_SURFACE_CONTAINER_HIGH && card.radius == 12.0
        }),
        "the preview card is surface-container-high at r12"
    );
}

#[test]
fn material_panel_scenes_register_and_gate_fixtures() {
    let spec = super::island_app_spec();
    let names: Vec<_> = spec.scenes.iter().map(|(name, _)| *name).collect();
    let material_names: Vec<_> = names
        .iter()
        .copied()
        .filter(|name| name.starts_with("taskbar-material-islands"))
        .collect();
    assert_eq!(material_names.len(), 36);
    for name in [
        "taskbar-material-islands-control-wifi-password",
        "taskbar-material-islands-start-pinned-many",
        "taskbar-material-islands-start-all",
        "taskbar-material-islands-start-recommended-many",
        "taskbar-material-islands-start-focus",
        "taskbar-material-islands-start-account",
        "taskbar-material-islands-search-empty",
        "taskbar-material-islands-search-actions",
        "taskbar-material-islands-search-confirm",
        "taskbar-material-islands-search-unavailable",
        "taskbar-material-islands-power-menu",
        "taskbar-material-islands-control-media",
        "taskbar-material-islands-control-mixed",
        "taskbar-material-islands-control-unavailable",
        "taskbar-material-islands-control-status",
        "taskbar-material-islands-control-wifi",
        "taskbar-material-islands-control-bluetooth",
        "taskbar-material-islands-notifications-many",
        "taskbar-material-islands-notifications-empty",
        "taskbar-material-islands-notifications-denied",
        "taskbar-material-islands-tray-overflow-many",
        "taskbar-material-islands-apps-dynamic",
    ] {
        assert!(names.contains(&name), "missing scene {name}");
    }
    let build = |name: &'static str| {
        let mut state = material_state();
        state.bar_height = tokens::BAR_ISLAND_WINDOW_HEIGHT;
        scene_builder(name)(&mut state);
        state
    };
    let start = build("taskbar-material-islands-start");
    assert_eq!(start.catalog.snapshot.entries.len(), 20);
    assert!(matches!(start.flyout, FlyoutState::Start { .. }));
    let pinned = build("taskbar-material-islands-start-pinned-many");
    assert_eq!(pinned.apps.pinned_indices().len(), 20);
    assert_eq!(pinned.start_pins.len(), 20);
    assert_eq!(pinned.search.start_pinned.len(), 20);
    assert_eq!(pinned.catalog.snapshot.entries.len(), 20);
    assert_eq!(pinned.recent.snapshot.entries.len(), 6);
    let all = build("taskbar-material-islands-start-all");
    assert_eq!(all.start_page, StartPage::All);
    assert_eq!(all.catalog.snapshot.entries.len(), 4);
    assert!(
        all.catalog
            .snapshot
            .entries
            .iter()
            .any(|entry| entry.name == "Photos")
    );
    let recommended = build("taskbar-material-islands-start-recommended-many");
    assert_eq!(recommended.recent.snapshot.entries.len(), 6);
    let focus = build("taskbar-material-islands-start-focus");
    assert_eq!(focus.start_focus, Some(StartFocus::Pinned(1)));
    let search = build("taskbar-material-islands-search");
    assert_eq!(search.search_text, "notes");
    assert_eq!(search.catalog.snapshot.entries.len(), 20);
    let search_empty = build("taskbar-material-islands-search-empty");
    assert_eq!(search_empty.search_text, "zzz");
    let power = build("taskbar-material-islands-power-menu");
    assert!(matches!(power.flyout, FlyoutState::Start { .. }));
    assert!(matches!(power.power_menu, PowerMenuState::Open { .. }));
    assert_eq!(power.catalog.snapshot.entries.len(), 20);
    assert_eq!(power.recent.snapshot.entries.len(), 6);

    let media = build("taskbar-material-islands-control-media");
    assert!(media.tray.media.available);
    assert!(media.tray.media_art.is_some());
    assert!(matches!(media.flyout, FlyoutState::QuickSettings { .. }));
    let mixed = build("taskbar-material-islands-control-mixed");
    assert_eq!(mixed.tray.radios.wifi, Some(true));
    assert_eq!(mixed.tray.radios.bluetooth, Some(false));
    assert!(mixed.tray.audio.muted);
    assert_eq!(mixed.tray.audio.volume_percent, 45);
    assert_eq!(mixed.tray.brightness.percent, Some(64));
    assert_eq!(mixed.tray.system.snapshot.battery_percent, Some(31));
    assert!(mixed.settings_available);
    assert!(mixed.tray.media_art.is_some());
    let unavailable = build("taskbar-material-islands-control-unavailable");
    assert_eq!(unavailable.tray.radios.wifi, None);
    assert_eq!(unavailable.tray.radios.bluetooth, None);
    assert_eq!(
        unavailable.tray.media,
        openotch_platform::media::MediaSnapshot::empty()
    );
    assert!(!unavailable.settings_available);
    assert!(unavailable.tray.network.reason.is_some());
    assert_eq!(
        mixed.tray.network,
        openotch_platform::network::NetworkSnapshot::connected("Ethernet 2")
    );
    let status = build("taskbar-material-islands-control-status");
    assert_eq!(
        status.tray.network,
        openotch_platform::network::NetworkSnapshot::not_connected()
    );
    assert_eq!(status.tray.system.snapshot.battery_percent, None);
    assert_eq!(status.tray.system.snapshot.charging, Some(false));

    for name in [
        "taskbar-material-islands-notifications",
        "taskbar-material-islands-calendar",
    ] {
        let state = build(name);
        assert_eq!(state.tray.notifications.items.len(), 2, "{name}");
        assert!(state.tray.notifications_tx.is_some(), "{name} clears");
    }
    let many = build("taskbar-material-islands-notifications-many");
    assert_eq!(many.tray.notifications.items.len(), 6);
    assert!(many.tray.notifications_tx.is_some());
    let empty_note = build("taskbar-material-islands-notifications-empty");
    assert!(empty_note.tray.notifications.items.is_empty());
    assert_eq!(
        empty_note.tray.notifications.access,
        NotificationAccess::Allowed
    );
    assert!(empty_note.tray.notifications_tx.is_none());
    let denied = build("taskbar-material-islands-notifications-denied");
    assert_eq!(denied.tray.notifications.access, NotificationAccess::Denied);
    assert!(denied.tray.notifications.reason.is_some());
    assert!(denied.tray.notifications_tx.is_none());

    let rest = build("taskbar-material-islands");
    assert!(matches!(rest.flyout, FlyoutState::None));
    assert!(rest.catalog.snapshot.entries.is_empty());
    assert!(rest.tray.notifications_tx.is_none());
    for (name, builder) in spec.scenes {
        if !name.starts_with("taskbar-material-islands") {
            continue;
        }
        let mut state = material_state();
        builder(&mut state);
        assert_eq!(state.theme, Theme::Material, "{name}");
        assert!(state.islands, "{name}");
        assert_eq!(state.edge_inset, tokens::BAR_ISLAND_MARGIN, "{name}");
        assert_eq!(state.accent, tokens::MATERIAL_SECONDARY, "{name}");
    }
}

#[test]
fn material_150_percent_scenes_fit_the_652_room() {
    let mut start = material_state();
    start.bar_width = 1280.0;
    start.bar_height = 720.0;
    scene_builder("taskbar-material-islands-start-pinned-many")(&mut start);
    let rt = runtime_sized(start, 1280.0, 720.0);
    let panel = element(&rt, "island-panel-start").rect;
    assert_eq!((panel[2], panel[3]), (560.0, 602.0));
    assert_eq!(keyed(&rt, "start-app-").len(), 12);
    assert!(has_text(&rt, "8 more pinned"));

    let mut control = material_state();
    control.bar_width = 1280.0;
    control.bar_height = 720.0;
    scene_builder("taskbar-material-islands-control")(&mut control);
    let rt = runtime_sized(control, 1280.0, 720.0);
    assert_eq!(element(&rt, "island-panel-control").rect[3], 460.0);

    let mut many = material_state();
    many.bar_width = 1280.0;
    many.bar_height = 720.0;
    scene_builder("taskbar-material-islands-notifications-many")(&mut many);
    let rt = runtime_sized(many, 1280.0, 720.0);
    let panel = element(&rt, "island-panel-notifications").rect;
    assert_eq!((panel[2], panel[3]), (360.0, 652.0));
    let scroll = element(&rt, "centre-scroll").rect;
    let rows: Vec<_> = keyed(&rt, "notification-")
        .into_iter()
        .filter(|row| row.role == "article")
        .collect();
    let full = rows
        .iter()
        .filter(|row| {
            row.rect[1] >= scroll[1] - 0.5
                && row.rect[1] + row.rect[3] <= scroll[1] + scroll[3] + 0.5
        })
        .count();
    assert_eq!(full, 4, "652 room shows four full rows");
}

#[test]
fn material_shared_bodies_have_no_theme_matches() {
    for (name, source) in [
        ("panels/mod.rs", include_str!("panels/mod.rs")),
        ("panels/host.rs", include_str!("panels/host.rs")),
        ("panels/shell.rs", include_str!("panels/shell.rs")),
        ("panels/overflow.rs", include_str!("panels/overflow.rs")),
        (
            "panels/popovers/menu.rs",
            include_str!("panels/popovers/menu.rs"),
        ),
        (
            "panels/popovers/preview.rs",
            include_str!("panels/popovers/preview.rs"),
        ),
        ("account_menu.rs", include_str!("account_menu.rs")),
        (
            "panels/popovers/account.rs",
            include_str!("panels/popovers/account.rs"),
        ),
        ("power_menu.rs", include_str!("power_menu.rs")),
        ("start/mod.rs", include_str!("start/mod.rs")),
        ("start/home.rs", include_str!("start/home.rs")),
        ("start/all.rs", include_str!("start/all.rs")),
        ("start/results.rs", include_str!("start/results.rs")),
        ("start/footer.rs", include_str!("start/footer.rs")),
        ("start/plan.rs", include_str!("start/plan.rs")),
        ("search.rs", include_str!("search.rs")),
        (
            "control_centre/mod.rs",
            include_str!("control_centre/mod.rs"),
        ),
        (
            "control_centre/compact.rs",
            include_str!("control_centre/compact.rs"),
        ),
        (
            "control_centre/tiles.rs",
            include_str!("control_centre/tiles.rs"),
        ),
        (
            "control_centre/media.rs",
            include_str!("control_centre/media.rs"),
        ),
        (
            "control_centre/sliders.rs",
            include_str!("control_centre/sliders.rs"),
        ),
        (
            "control_centre/features.rs",
            include_str!("control_centre/features.rs"),
        ),
        (
            "control_centre/footer.rs",
            include_str!("control_centre/footer.rs"),
        ),
        (
            "notification_centre/mod.rs",
            include_str!("notification_centre/mod.rs"),
        ),
        (
            "notification_centre/calendar.rs",
            include_str!("notification_centre/calendar.rs"),
        ),
        (
            "notification_centre/notifications.rs",
            include_str!("notification_centre/notifications.rs"),
        ),
    ] {
        assert!(
            !source.contains("Theme::"),
            "{name} must stay token-driven without Theme matches"
        );
    }
    assert!(
        !include_str!("control_centre/mod.rs").contains("legacy"),
        "the legacy control-centre dispatch is gone"
    );
}

#[test]
fn material_scenes_render_geist_without_display_face_text() {
    let display = openotch_ui::fonts::DISPLAY_FAMILY;
    let sans = openotch_ui::fonts::SANS_FAMILY;
    let mono = openotch_ui::fonts::MONO_FAMILY;
    let mut seen_sans = false;
    for (name, builder) in super::island_app_spec().scenes {
        if !name.starts_with("taskbar-material-islands") {
            continue;
        }
        let mut state = material_state();
        state.bar_height = tokens::BAR_ISLAND_WINDOW_HEIGHT;
        builder(&mut state);
        let spec = super::island_app_spec();
        let mut rt = App::new(spec).init(move || state.clone()).headless_runtime(
            (TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        for element in rt.elements() {
            let Some(style) = element.text_style.as_ref() else {
                continue;
            };
            let family = style.family.as_deref();
            assert_ne!(
                family,
                Some(display),
                "{name}: Material uses no display face"
            );
            if family == Some(sans) {
                seen_sans = true;
            } else if family != Some(mono) {
                panic!("{name}: unexpected font family {family:?}");
            }
        }
    }
    assert!(seen_sans, "the Material scenes render Geist");
}
