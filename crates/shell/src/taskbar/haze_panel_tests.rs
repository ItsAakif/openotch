//! Haze full-panel integration tests: Start, Search, footer, popovers, Quick
//! Settings, the combined centre and the scene registry. Every worker command
//! goes to a fake channel; no live worker is started.

use std::sync::mpsc;

use openotch_platform::notifications::{NotificationAccess, NotificationCommand};
use openotch_platform::power::PowerAction;
use openotch_platform::search::{
    FIXTURE_NOW_UNIX_SECS as SEARCH_NOW, SearchScope, fixture_snapshot,
};
use openotch_ui::rune::{App, ElementInfo, Env, Key, KeyEvent, Mods, Runtime};
use openotch_ui::theme::{CentreLayout, PanelTokens, StartPlanKind, Theme};
use openotch_ui::tokens;

use super::flyout::{FlyoutKind, FlyoutState};
use super::model::{BarApps, BarCatalog, BarRecent, BarTray, MenuState};
use super::panels::PanelRoom;
use super::power_menu::PowerMenuState;
use super::start::start_plan;
use super::{BarMode, BarState, ShellAction, StartPage, State, view};

const HAZE_WIDTH: f32 = tokens::BAR_WIDTH * 2.0;

fn haze_state(width: f32, height: f32) -> BarState {
    let mut state = BarState {
        theme: Theme::Haze,
        mode: BarMode::Takeover,
        accent: tokens::HAZE_ACCENT,
        visibility: State::Shown,
        islands: true,
        apps: BarApps::fixture(),
        tray: BarTray::fixture(),
        edge_inset: tokens::BAR_ISLAND_MARGIN,
        bar_width: width,
        bar_height: height,
        clock_label: String::from("9:41"),
        clock_ampm: String::from("9:41 AM"),
        date_label: String::from("Sunday, December 6"),
        today_ymd: (2026, 12, 6),
        centre_month: (2026, 12),
        clock_hhmm: u16::MAX,
        taskbar_tray: true,
        ..BarState::default()
    };
    state.sync_start_pins(&BarApps::fixture_base_start_pins());
    state
}

fn runtime(state: BarState) -> Runtime<BarState> {
    let width = state.bar_width;
    let height = state.bar_height;
    let mut rt = Runtime::new(state, view, (width, height), Env::new(true, 1.0));
    rt.frame(0.0);
    rt.frame(1.0);
    rt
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
    rt.frame(1.0);
}

fn send_key(rt: &mut Runtime<BarState>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    rt.frame(0.0);
    rt.frame(1.0);
}

fn text_element(rt: &Runtime<BarState>, label: &str) -> ElementInfo {
    rt.elements()
        .into_iter()
        .find(|element| element.text.as_deref() == Some(label))
        .unwrap_or_else(|| panic!("missing text {label:?}"))
}

fn has_text(rt: &Runtime<BarState>, label: &str) -> bool {
    rt.elements()
        .iter()
        .any(|element| element.text.as_deref() == Some(label))
}

fn panel_bottom(rect: [f32; 4]) -> f32 {
    rect[1] + rect[3]
}

fn open_start(state: &mut BarState) {
    let frame = super::islands::frame(state);
    state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
}

fn open_spotlight(state: &mut BarState) {
    let frame = super::islands::frame(state);
    state.flyout = FlyoutState::open(FlyoutKind::Spotlight, frame.left);
}

fn seed_search(state: &mut BarState, query: &str) {
    let snapshot = fixture_snapshot(SearchScope::Start, query, SEARCH_NOW);
    state.set_search_text(query);
    state.search = crate::search::SearchUiState::fixture(query, snapshot);
}

fn open_control(state: &mut BarState) {
    let frame = super::islands::frame(state);
    state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, frame.right);
}

#[test]
fn haze_start_plan_uses_fill_room_six_columns_and_the_new_footer() {
    let panel = PanelTokens::haze(tokens::HAZE_ACCENT);
    assert_eq!(panel.start_plan, StartPlanKind::FillRoom);
    assert_eq!(panel.start_width, 560.0);
    assert_eq!(panel.start_header, 40.0);
    assert_eq!(panel.grid_columns, 6);
    assert!((panel.grid_cell_width - 81.333_33).abs() < 0.01);
    assert_eq!((panel.grid_cell, panel.grid_icon), (80.0, 40.0));
    assert_eq!(panel.recent_columns, 2);
    assert_eq!(panel.recent_height, 48.0);
    assert_eq!(panel.recent_col_gap, 8.0);
    assert_eq!(panel.recent_row_gap, 8.0);
    assert_eq!(panel.start_footer, 48.0);
    assert!(panel.footer_gear);
    assert!(panel.avatar_initial);
    assert_eq!(panel.search_width, 420.0);

    let plan = |room_height: f32| {
        start_plan(
            20,
            6,
            &panel,
            PanelRoom {
                width: 720.0,
                height: room_height,
            },
        )
    };
    let at_472 = plan(472.0);
    assert_eq!(at_472.pinned_shown, 6);
    assert_eq!(at_472.pinned_more, 14);
    assert_eq!(at_472.recent_shown, 4);
    assert_eq!(at_472.recent_more, 2);
    assert_eq!(at_472.height, 472.0);
    assert!(at_472.pinned_more_line && !at_472.recent_more_line);
    let at_652 = plan(652.0);
    assert_eq!(at_652.pinned_shown, 12);
    assert_eq!(at_652.recent_shown, 6);
    assert_eq!(at_652.pinned_more, 8);
    assert_eq!(at_652.height, 616.0);
    assert!(at_652.pinned_more_line && !at_652.recent_more_line);
    let at_676 = plan(676.0);
    assert_eq!(at_676.pinned_shown, 18);
    assert_eq!(at_676.recent_shown, 6);
    assert_eq!(at_676.pinned_more, 2);
    assert_eq!(at_676.height, 676.0);
    assert!(!at_676.pinned_more_line && !at_676.recent_more_line);

    // Two pinned apps leave room for a "more apps" line under four recent files.
    let recommended = start_plan(
        2,
        6,
        &panel,
        PanelRoom {
            width: 720.0,
            height: 472.0,
        },
    );
    assert_eq!(recommended.pinned_shown, 2);
    assert_eq!(recommended.recent_shown, 4);
    assert_eq!(recommended.recent_more, 2);
    assert!(recommended.recent_more_line);
    assert_eq!(recommended.height, 472.0);
}

#[test]
fn haze_start_renders_560_header_grid_footer_and_avatar() {
    let mut state = haze_state(HAZE_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    state.catalog = BarCatalog::fixture();
    open_start(&mut state);
    let rt = runtime(state);
    let panel = element(&rt, "island-panel-start");
    assert_eq!(panel.rect[2], 560.0);
    assert_eq!(panel.rect[3], 444.0);
    assert_eq!(panel.fill, tokens::HAZE_PAGE);
    assert_eq!(panel.radius, tokens::HAZE_PANEL_RADIUS);
    let frame = super::islands::frame(&rt.state);
    assert!((panel.rect[0] - frame.left.x).abs() <= 0.6);
    assert!((panel_bottom(panel.rect) - (frame.left.y - 8.0)).abs() <= 0.6);

    let title = text_element(&rt, "Start");
    let title_style = title.text_style.expect("Start title style");
    assert_eq!((title_style.size, title_style.weight), (16.0, 650.0));
    assert!(has_text(&rt, "Sunday, December 6"));
    let field = element(&rt, "start-search-row");
    assert_eq!((field.rect[3], field.radius), (44.0, 12.0));
    assert_eq!(field.fill, tokens::HAZE_RAISED);
    assert!(has_text(&rt, "Pinned") && has_text(&rt, "Recommended"));
    assert!(rt.find("start-all-apps").is_some());
    let cells = keyed(&rt, "start-app-");
    assert!(!cells.is_empty() && cells.len() <= 6);
    for cell in &cells {
        assert!((cell.rect[2] - 81.333_33).abs() <= 0.05, "{:?}", cell.rect);
        assert_eq!(cell.rect[3], 80.0);
        assert_eq!(cell.radius, 12.0);
    }
    let footer = element(&rt, "start-footer");
    assert_eq!(footer.rect[3], 48.0);
    let user = text_element(&rt, "Openotch");
    let user_style = user.text_style.expect("user style");
    assert_eq!((user_style.size, user_style.weight), (13.0, 650.0));
    assert!(has_text(&rt, "O"), "the avatar shows the initial");
    let gear = element(&rt, "start-gear");
    assert_eq!((gear.rect[2], gear.rect[3]), (28.0, 28.0));
    assert!(!gear.focusable);
    assert_eq!(gear.label.as_deref(), Some("Settings: unavailable"));
    let power = element(&rt, "start-power");
    assert_eq!((power.rect[2], power.rect[3]), (28.0, 28.0));
}

#[test]
fn haze_footer_gear_and_power_menu_use_the_shared_actions() {
    let (shell_tx, shell_rx) = mpsc::channel();
    let mut state = haze_state(HAZE_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    state.settings_available = false;
    state.shell_tx = Some(shell_tx.clone());
    open_start(&mut state);
    let mut rt = runtime(state);
    press(&mut rt, "start-gear");
    assert!(shell_rx.try_recv().is_err(), "disabled gear sends nothing");
    assert!(matches!(rt.state.flyout, FlyoutState::Start { .. }));

    let mut state = haze_state(HAZE_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    state.settings_available = true;
    state.shell_tx = Some(shell_tx);
    open_start(&mut state);
    let mut rt = runtime(state);
    let gear = element(&rt, "start-gear");
    assert!(gear.focusable);
    assert_eq!(gear.label.as_deref(), Some("Settings"));
    press(&mut rt, "start-gear");
    assert_eq!(shell_rx.try_recv(), Ok(ShellAction::OpenSettings));
    assert_eq!(rt.state.flyout.kind(), None, "settings closes Start");

    let mut state = haze_state(HAZE_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    open_start(&mut state);
    let mut rt = runtime(state);
    press(&mut rt, "start-power");
    assert!(matches!(rt.state.power_menu, PowerMenuState::Open { .. }));
    let menu = element(&rt, "island-power-menu");
    assert_eq!((menu.rect[2], menu.rect[3]), (220.0, 214.0));
    assert_eq!(menu.fill, tokens::HAZE_PAGE);
    assert_eq!(menu.radius, 12.0);
    assert_eq!(menu.border_color, Some(tokens::HAZE_BORDER));
    assert_eq!(element(&rt, "power-lock").rect[3], 40.0);
    assert_eq!(element(&rt, "power-reason").rect[3], 32.0);
    assert!(!element(&rt, "power-restart").focusable);
    press(&mut rt, "start-power");
    assert!(matches!(rt.state.power_menu, PowerMenuState::Closed));

    let (power_tx, power_rx) = mpsc::channel();
    let mut state = haze_state(HAZE_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    state.tray.power_tx = Some(power_tx);
    open_start(&mut state);
    let mut rt = runtime(state);
    press(&mut rt, "start-power");
    let menu = element(&rt, "island-power-menu");
    assert_eq!((menu.rect[2], menu.rect[3]), (220.0, 182.0));
    assert_eq!(menu.border_color, Some(tokens::HAZE_BORDER));
    press(&mut rt, "power-restart");
    assert!(power_rx.try_recv().is_err(), "first press only arms");
    assert!(has_text(&rt, "Press again to restart"));
    press(&mut rt, "power-restart");
    assert_eq!(power_rx.try_recv(), Ok(PowerAction::Restart));
    assert!(matches!(rt.state.power_menu, PowerMenuState::Closed));

    press(&mut rt, "start-power");
    press(&mut rt, "power-shutdown");
    assert!(power_rx.try_recv().is_err());
    send_key(&mut rt, Key::Escape);
    assert!(matches!(rt.state.power_menu, PowerMenuState::Closed));
    assert_eq!(
        rt.state.flyout.kind(),
        Some(FlyoutKind::Start),
        "Escape closes only the power menu first"
    );
}

#[test]
fn haze_all_apps_merges_the_catalog_and_search_counts_and_empty_copy() {
    let mut state = haze_state(HAZE_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    state.catalog = BarCatalog::fixture();
    state.start_page = StartPage::All;
    open_start(&mut state);
    let rt = runtime(state);
    let panel = element(&rt, "island-panel-start");
    assert_eq!(
        (panel.rect[2], panel.rect[3]),
        (560.0, 476.0),
        "the full 20-entry catalog clamps and scrolls inside the 476 room"
    );
    let title = text_element(&rt, "All apps");
    let style = title.text_style.expect("All apps title style");
    assert_eq!((style.size, style.weight), (16.0, 650.0));
    let back = element(&rt, "start-back");
    assert_eq!((back.rect[2], back.rect[3]), (56.0, 28.0));
    assert!(
        has_text(&rt, "Photos"),
        "catalog entries join the merged list"
    );
    assert!(has_text(&rt, "Snipping Tool"));
    assert!(has_text(&rt, "New"), "the New chip appears on Photos");
    assert!(keyed(&rt, "start-section-").len() > 1);

    let mut state = haze_state(HAZE_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    state.catalog = BarCatalog::fixture();
    seed_search(&mut state, "notes");
    open_spotlight(&mut state);
    let rt = runtime(state);
    let panel = element(&rt, "island-panel-search");
    let frame = super::islands::frame(&rt.state);
    assert_eq!(panel.rect[2], 420.0);
    assert_eq!(panel.rect[3], 380.0);
    assert!((panel.rect[0] - (frame.left.x + 54.0)).abs() <= 0.6);
    assert!((panel_bottom(panel.rect) - (frame.left.y - 8.0)).abs() <= 0.6);
    assert_eq!(panel.fill, tokens::HAZE_PAGE);
    assert_eq!(panel.radius, 16.0);
    let title = text_element(&rt, "Search");
    assert_eq!(
        title.text_style.map(|style| (style.size, style.weight)),
        Some((16.0, 650.0))
    );
    assert!(
        has_text(&rt, "3 results"),
        "the engine fixture counts the Apps and Files rows"
    );
    let rows = keyed(&rt, "search-result-");
    assert_eq!(rows.len(), 3);
    for row in &rows {
        assert_eq!(row.rect[3], 44.0);
    }

    let mut state = haze_state(HAZE_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    state.catalog = BarCatalog::fixture();
    seed_search(&mut state, "zzz");
    open_spotlight(&mut state);
    let rt = runtime(state);
    assert!(has_text(&rt, "No results"));
    assert!(has_text(&rt, "No results for \"zzz\""));
    assert_eq!(element(&rt, "island-panel-search").rect[3], 264.0);

    let mut state = haze_state(HAZE_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    state.apps = BarApps::default();
    state.catalog = BarCatalog::default();
    open_spotlight(&mut state);
    let rt = runtime(state);
    assert!(has_text(&rt, "Type to search apps, settings and files"));
    assert_eq!(element(&rt, "island-panel-search").rect[3], 264.0);
}

#[test]
fn haze_panels_fit_the_476_656_680_rooms_and_keep_their_anchors() {
    for (overlay_h, room_h) in [(540.0, 476.0), (720.0, 656.0), (744.0, 680.0)] {
        let mut state = haze_state(HAZE_WIDTH, overlay_h);
        state.apps = BarApps::fixture_pinned_many();
        state.catalog = BarCatalog::fixture();
        state.recent = BarRecent::fixture();
        state.sync_start_pins(&BarApps::fixture_start_pins());
        open_start(&mut state);
        let frame = super::islands::frame(&state);
        let rt = runtime(state);
        let panel = element(&rt, "island-panel-start").rect;
        assert_eq!(panel[2], 560.0);
        assert!(panel[3] <= room_h + 0.6, "at {overlay_h}: {panel:?}");
        assert!((panel[0] - frame.left.x).abs() <= 0.6);
        assert!((panel_bottom(panel) - (frame.left.y - 8.0)).abs() <= 0.6);
    }
    let mut state = haze_state(HAZE_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    state.catalog = BarCatalog::fixture();
    seed_search(&mut state, "note");
    open_spotlight(&mut state);
    let frame = super::islands::frame(&state);
    let rt = runtime(state);
    let panel = element(&rt, "island-panel-search").rect;
    assert!((panel[0] - (frame.left.x + 54.0)).abs() <= 0.6);
    assert!((panel_bottom(panel) - (frame.left.y - 8.0)).abs() <= 0.6);
}

#[test]
fn haze_jump_context_and_preview_are_opaque_page_with_bone_hairline_and_caret() {
    let mut state = haze_state(HAZE_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let frame = super::islands::frame(&state);
    let visible = state.apps.ordered();
    let id = state.apps.snapshot.apps[0].id.clone();
    let x = super::islands::middle_slot_center(&state, frame.middle, 0, visible.len());
    state.menu = Some(MenuState {
        x,
        y: frame.middle.y,
        app: Some(id.clone()),
    });
    let rt = runtime(state);
    let menu = element(&rt, "app-menu");
    assert_eq!(menu.rect[2], 220.0);
    assert_eq!(menu.radius, 12.0);
    assert_eq!(menu.fill, tokens::HAZE_PAGE);
    assert_eq!(menu.border_color, Some(tokens::HAZE_BORDER));
    assert!(panel_bottom(menu.rect) <= frame.middle.y - 8.0 + 0.6);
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
        assert_eq!(element(&rt, key).rect[3], 36.0, "{key}");
    }
    assert_eq!(
        text_element(&rt, "File Explorer")
            .text_style
            .map(|style| (style.size, style.weight)),
        Some((16.0, 650.0))
    );

    let mut state = haze_state(HAZE_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    state.menu = Some(MenuState {
        x: 900.0,
        y: 500.0,
        app: None,
    });
    let rt = runtime(state);
    let context = element(&rt, "bar-context-menu");
    assert_eq!(context.rect[2], 188.0);
    assert_eq!(context.radius, 12.0);
    assert_eq!(context.fill, tokens::HAZE_PAGE);
    assert_eq!(context.border_color, Some(tokens::HAZE_BORDER));
    assert_eq!(element(&rt, "bar-menu-taskmgr").rect[3], 36.0);

    let mut state = haze_state(HAZE_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let visible = state.apps.ordered();
    let slot = 1.min(visible.len().saturating_sub(1));
    state.hovered = visible.get(slot).copied();
    state.pointer_x = Some(super::islands::middle_slot_pointer(
        &state,
        slot,
        visible.len(),
    ));
    let rt = runtime(state);
    let preview = element(&rt, "island-preview");
    assert_eq!(preview.rect[2], 212.0);
    let inside: Vec<ElementInfo> = rt
        .elements()
        .into_iter()
        .filter(|element| {
            element.rect[0] >= preview.rect[0] - 0.6
                && element.rect[1] >= preview.rect[1] - 0.6
                && element.rect[0] + element.rect[2] <= preview.rect[0] + preview.rect[2] + 1.0
                && element.rect[1] + element.rect[3] <= preview.rect[1] + preview.rect[3] + 7.0
        })
        .collect();
    assert!(
        inside.iter().any(|element| {
            element.radius == 16.0
                && element.fill == tokens::HAZE_PAGE
                && element.border_color == Some(tokens::HAZE_BORDER)
        }),
        "the preview card is the opaque page with the bone hairline"
    );
    assert!(
        inside
            .iter()
            .any(|element| element.radius == 2.0 && element.fill == tokens::HAZE_PAGE),
        "the preview caret matches the opaque page surface"
    );
    assert!(
        !inside
            .iter()
            .any(|element| element.fill == tokens::HAZE_BODY_TOP),
        "no popover paints the sheet gradient top"
    );
}

#[test]
fn haze_control_clamps_to_476_with_parity_grid_step_sliders_and_status() {
    let mut state = haze_state(HAZE_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    state.tray.radios.wifi = Some(true);
    state.tray.radios.bluetooth = Some(false);
    open_control(&mut state);
    let rt = runtime(state);
    let panel = element(&rt, "island-panel-control");
    assert_eq!((panel.rect[2], panel.rect[3]), (380.0, 476.0));
    assert_eq!(panel.fill, tokens::HAZE_PAGE);
    assert!((panel_bottom(panel.rect) - 476.0).abs() <= 0.6);
    assert!(element(&rt, "control-body").scroll_axes[1]);
    let wifi = element(&rt, "control-wifi");
    let bluetooth = element(&rt, "control-bluetooth");
    assert_eq!((wifi.rect[3], wifi.radius), (64.0, 16.0));
    assert_eq!((bluetooth.rect[3], bluetooth.radius), (64.0, 16.0));
    assert!((wifi.rect[2] - 170.0).abs() <= 0.6);
    assert_eq!(element(&rt, "control-wifi-icon").rect[2], 40.0);
    assert_eq!(element(&rt, "control-wifi-chevron").rect[2], 14.0);
    assert_eq!(wifi.fill, tokens::HAZE_TEAL);
    assert_eq!(bluetooth.fill, tokens::HAZE_RAISED);
    let title = text_element(&rt, "Wi-Fi");
    let title_style = title.text_style.expect("tile title style");
    assert_eq!((title_style.size, title_style.weight), (13.0, 650.0));
    assert_eq!(title.text_color, Some(tokens::TEXT_PRIMARY));
    let detail = text_element(&rt, "HomeNet");
    let detail_style = detail.text_style.expect("tile subtitle style");
    assert_eq!((detail_style.size, detail_style.weight), (11.0, 500.0));
    assert_eq!(detail.text_color, Some(tokens::TEXT_SECONDARY));
    assert_eq!(element(&rt, "control-status-strip").rect[3], 40.0);
    let media = element(&rt, "control-media");
    assert_eq!((media.rect[3], media.radius), (72.0, 16.0));
    let art = element(&rt, "control-media-art");
    assert_eq!((art.rect[2], art.rect[3], art.radius), (48.0, 48.0, 8.0));
    for key in ["control-volume", "control-brightness"] {
        assert_eq!(element(&rt, &format!("{key}-slider")).rect[3], 68.0);
        assert_eq!(element(&rt, &format!("{key}-up")).rect[3], 28.0);
    }
    let track = element(&rt, "control-volume-track");
    assert_eq!(track.role, "slider");
    assert!((track.rect[2] - 280.0).abs() <= 0.6);
    let handle = element(&rt, "control-volume-handle");
    assert_eq!((handle.rect[2], handle.rect[3]), (20.0, 20.0));
    assert_eq!(handle.fill, tokens::HAZE_ACCENT);
    assert_eq!(handle.border_color, Some(tokens::SURFACE_BASE));
    assert!(
        keyed(&rt, "control-toggle-").is_empty(),
        "no dead toggle row"
    );
    assert!(rt.find("control-toggles").is_none());
    assert_eq!(element(&rt, "control-status").rect[3], 28.0);
    let gear = element(&rt, "control-gear");
    assert_eq!((gear.rect[2], gear.rect[3]), (28.0, 28.0));
    assert!(!gear.focusable);
    let gear_icon = rt
        .elements()
        .into_iter()
        .find(|element| {
            element.role == "icon"
                && element.rect[0] >= gear.rect[0]
                && element.rect[0] + element.rect[2] <= gear.rect[0] + gear.rect[2] + 0.6
                && element.rect[1] >= gear.rect[1]
                && element.rect[1] + element.rect[3] <= gear.rect[1] + gear.rect[3] + 0.6
        })
        .expect("the status row draws its gear glyph");
    assert_eq!(
        gear_icon.rect[2], 16.0,
        "the Haze status gear glyph is 16 pt"
    );

    let mut state = haze_state(HAZE_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    state.tray.apply_media(BarTray::fixture_media_with_art());
    open_control(&mut state);
    let rt = runtime(state);
    assert!(rt.find("control-media-art-pixels").is_some());
    let media_title = text_element(&rt, "Headless Fixture");
    assert_eq!(
        media_title
            .text_style
            .map(|style| (style.size, style.weight)),
        Some((13.0, 650.0))
    );

    let mut state = haze_state(HAZE_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    state.tray.radios.wifi = None;
    state.tray.radios.bluetooth = None;
    state.tray.wifi = BarTray::fixture_wifi_unavailable("Access denied by Windows");
    state.tray.audio = openotch_platform::audio::AudioSnapshot::unavailable();
    state.tray.brightness = openotch_platform::brightness::BrightnessSnapshot::unsupported();
    state.tray.system.snapshot.battery_percent = None;
    state.tray.system.snapshot.charging = None;
    state.settings_available = false;
    open_control(&mut state);
    let rt = runtime(state);
    let wifi = element(&rt, "control-wifi");
    assert!(!wifi.focusable);
    assert_eq!(wifi.label.as_deref(), Some("Wi-Fi: unavailable"));
    assert_eq!(wifi.fill, tokens::HAZE_RAISED);
    assert!(rt.find("control-volume-handle").is_none());
    assert_eq!(
        element(&rt, "control-gear").label.as_deref(),
        Some("Settings: unavailable")
    );
}

#[test]
fn haze_centre_combines_calendar_244_and_notifications_with_clear_all() {
    let panel = PanelTokens::haze(tokens::HAZE_ACCENT);
    assert_eq!(panel.centre_layout, CentreLayout::Combined);
    assert_eq!(panel.centre_width, 380.0);
    assert_eq!(panel.notification_header, 24.0);
    assert_eq!(panel.notification_gap, 4.0);
    assert_eq!(panel.notification_row, 56.0);
    assert_eq!(panel.clear_height, 32.0);
    assert_eq!(panel.calendar.month_text.size, 15.0);
    assert_eq!(panel.calendar.month_text.weight, 650.0);
    assert_eq!(panel.calendar.cell_text.size, 12.0);
    assert_eq!(panel.calendar.cell_text.weight, 500.0);

    let (tx, rx) = mpsc::channel();
    let mut state = haze_state(HAZE_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    state.tray.notifications_tx = Some(tx);
    state.centre_month = (2025, 1);
    let mut rt = runtime(state);
    press(&mut rt, "island-bell");
    assert_eq!(rt.state.flyout.kind(), Some(FlyoutKind::Notifications));
    assert_eq!(rt.state.centre_month, (2026, 12));
    assert!(element(&rt, "centre-notification-list").focused);
    let panel = element(&rt, "island-panel-notifications");
    assert_eq!((panel.rect[2], panel.rect[3]), (380.0, 464.0));
    assert_eq!(panel.fill, tokens::HAZE_PAGE);
    assert_eq!(panel.radius, 16.0);
    assert!((panel_bottom(panel.rect) - 476.0).abs() <= 0.6);
    let calendar = element(&rt, "centre-calendar");
    assert_eq!(calendar.rect[3], 244.0);
    assert_eq!(element(&rt, "centre-calendar-header").rect[3], 24.0);
    assert_eq!(element(&rt, "centre-calendar-weekdays").rect[3], 16.0);
    assert_eq!(element(&rt, "centre-calendar-events").rect[3], 32.0);
    let month = text_element(&rt, "December 2026");
    let month_style = month.text_style.expect("month style");
    assert_eq!((month_style.size, month_style.weight), (15.0, 650.0));
    let weekday = text_element(&rt, "Mo");
    let weekday_style = weekday.text_style.expect("weekday style");
    assert_eq!((weekday_style.size, weekday_style.weight), (12.0, 500.0));
    let today = element(&rt, "centre-today");
    assert_eq!((today.rect[2], today.rect[3]), (24.0, 24.0));
    assert_eq!(today.fill, tokens::HAZE_ACCENT);
    let today_ink = rt
        .elements()
        .into_iter()
        .find(|element| {
            element.text.as_deref() == Some("6") && element.text_color == Some(tokens::HAZE_PAGE)
        })
        .expect("today numeral is page ink on the accent disc");
    assert_eq!(
        today_ink.text_style.map(|style| (style.size, style.weight)),
        Some((12.0, 500.0))
    );
    let adjacent = text_element(&rt, "30");
    let adjacent_ink = adjacent.text_color.expect("adjacent ink");
    assert!((adjacent_ink.a - 0.38).abs() <= 0.01);
    assert!(
        text_element(&rt, "Mo")
            .text_style
            .is_some_and(|style| style.size == 12.0)
    );

    assert!(has_text(&rt, "Notifications"));
    assert_eq!(element(&rt, "notification-2").rect[3], 56.0);
    let first = element(&rt, "notification-2").rect;
    let next = element(&rt, "notification-1").rect;
    assert!((next[1] - (first[1] + first[3]) - 4.0).abs() <= 0.6);
    let plate = rt.elements().into_iter().find(|element| {
        element.radius == 9.0
            && element.fill == tokens::HAZE_RAISED
            && element.rect[0] >= first[0]
            && element.rect[1] >= first[1]
            && element.rect[1] + element.rect[3] <= first[1] + first[3] + 0.6
    });
    assert!(
        plate.is_some(),
        "the 30 pt r9 notification icon plate paints"
    );
    let clear = element(&rt, "notifications-clear");
    assert_eq!(clear.rect[3], 32.0);
    assert_eq!(clear.radius, 16.0);
    assert_eq!(clear.fill, tokens::HAZE_RAISED);
    assert!(clear.border_color.is_none());
    assert!(has_text(&rt, "Clear all"));
    press(&mut rt, "notifications-clear");
    assert_eq!(rx.try_recv(), Ok(NotificationCommand::ClearAll));
    assert!(rx.try_recv().is_err());

    let mut state = haze_state(HAZE_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    state.tray.notifications_tx = Some(mpsc::channel().0);
    state.centre_month = (2024, 6);
    let mut rt = runtime(state);
    press(&mut rt, "island-clock");
    assert_eq!(rt.state.flyout.kind(), Some(FlyoutKind::Calendar));
    assert_eq!(rt.state.centre_month, (2026, 12));
    assert_eq!(element(&rt, "island-panel-calendar").rect[2], 380.0);
    assert!(element(&rt, "centre-calendar-grid").focused);
    assert!(rt.find("centre-notifications").is_some());
}

#[test]
fn haze_centre_many_empty_denied_and_no_tx_states_are_honest() {
    let mut state = haze_state(HAZE_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    state.tray.notifications = BarTray::fixture_notifications_many();
    state.tray.notifications_tx = Some(mpsc::channel().0);
    let mut rt = runtime(state);
    press(&mut rt, "island-bell");
    let panel = element(&rt, "island-panel-notifications");
    assert_eq!(panel.rect[3], 476.0);
    assert_eq!(element(&rt, "centre-body").rect[3], 444.0);
    assert!(rt.find("centre-scroll").is_some());
    assert!(has_text(&rt, "Clear all"));

    let mut state = haze_state(1280.0, 720.0);
    state.tray.notifications = BarTray::fixture_notifications_many();
    state.tray.notifications_tx = Some(mpsc::channel().0);
    let mut rt = runtime(state);
    press(&mut rt, "island-bell");
    assert_eq!(element(&rt, "island-panel-notifications").rect[3], 656.0);

    let mut state = haze_state(HAZE_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    state.tray.notifications = BarTray::fixture_notifications_empty();
    state.tray.notifications_tx = Some(mpsc::channel().0);
    let mut rt = runtime(state);
    press(&mut rt, "island-bell");
    assert!(has_text(&rt, "No notifications"));
    assert!(rt.find("notifications-clear").is_none());
    assert_eq!(element(&rt, "island-panel-notifications").rect[3], 376.0);

    let mut state = haze_state(HAZE_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    state.tray.notifications = BarTray::fixture_notifications_denied();
    state.tray.notifications_tx = Some(mpsc::channel().0);
    let mut rt = runtime(state);
    press(&mut rt, "island-bell");
    assert_eq!(
        rt.state.tray.notifications.access,
        NotificationAccess::Denied
    );
    assert!(rt.find("notifications-clear").is_none());
    assert!(
        rt.elements().iter().any(|element| {
            element
                .text
                .as_deref()
                .is_some_and(|text| text.contains("Windows denied notification access"))
        }),
        "the denied reason is shown in the panel"
    );
    assert_eq!(element(&rt, "island-panel-notifications").rect[3], 376.0);

    let mut state = haze_state(HAZE_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    state.tray.notifications_tx = None;
    let mut rt = runtime(state);
    press(&mut rt, "island-bell");
    assert!(
        rt.find("notifications-clear").is_none(),
        "no Clear all without a command channel"
    );
    assert_eq!(element(&rt, "island-panel-notifications").rect[3], 428.0);
}

#[test]
fn haze_scenes_register_and_arm_haze_only_fixtures() {
    let spec = super::island_app_spec();
    let build = |name: &str| {
        let (_, builder) = spec
            .scenes
            .iter()
            .find(|(candidate, _)| *candidate == name)
            .unwrap_or_else(|| panic!("missing scene {name}"));
        let mut state = BarState {
            bar_width: HAZE_WIDTH,
            bar_height: tokens::BAR_ISLAND_WINDOW_HEIGHT,
            ..BarState::default()
        };
        builder(&mut state);
        state
    };
    let names = [
        "taskbar-haze-islands-start",
        "taskbar-haze-islands-start-pinned-many",
        "taskbar-haze-islands-start-all",
        "taskbar-haze-islands-start-recommended-many",
        "taskbar-haze-islands-start-focus",
        "taskbar-haze-islands-start-account",
        "taskbar-haze-islands-search",
        "taskbar-haze-islands-search-empty",
        "taskbar-haze-islands-search-actions",
        "taskbar-haze-islands-search-confirm",
        "taskbar-haze-islands-search-unavailable",
        "taskbar-haze-islands-power-menu",
        "taskbar-haze-islands-menu",
        "taskbar-haze-islands-preview",
        "taskbar-haze-islands-overflow",
        "taskbar-haze-islands-control",
        "taskbar-haze-islands-control-media",
        "taskbar-haze-islands-control-mixed",
        "taskbar-haze-islands-control-unavailable",
        "taskbar-haze-islands-control-status",
        "taskbar-haze-islands-control-wifi",
        "taskbar-haze-islands-control-bluetooth",
        "taskbar-haze-islands-notifications",
        "taskbar-haze-islands-calendar",
        "taskbar-haze-islands-notifications-many",
        "taskbar-haze-islands-notifications-empty",
        "taskbar-haze-islands-notifications-denied",
    ];
    assert_eq!(spec.scenes.len(), 108);
    for name in names {
        assert!(
            spec.scenes.iter().any(|(scene, _)| *scene == name),
            "{name}"
        );
        let state = build(name);
        assert_eq!(state.theme, Theme::Haze, "{name}");
        assert!(state.islands, "{name}");
        assert_eq!(state.edge_inset, tokens::BAR_ISLAND_MARGIN, "{name}");
        assert_eq!(state.accent, tokens::HAZE_ACCENT, "{name}");
    }
    let start = build("taskbar-haze-islands-start");
    assert_eq!(start.catalog.snapshot.entries.len(), 20);
    assert!(matches!(start.flyout, FlyoutState::Start { .. }));
    let pinned = build("taskbar-haze-islands-start-pinned-many");
    assert_eq!(pinned.apps.pinned_indices().len(), 20);
    assert_eq!(pinned.start_pins.len(), 20);
    assert_eq!(pinned.search.start_pinned.len(), 20);
    assert_eq!(pinned.catalog.snapshot.entries.len(), 20);
    assert_eq!(pinned.recent.snapshot.entries.len(), 6);
    assert!(matches!(pinned.flyout, FlyoutState::Start { .. }));
    let all = build("taskbar-haze-islands-start-all");
    assert_eq!(all.start_page, StartPage::All);
    assert_eq!(all.catalog.snapshot.entries.len(), 4);
    assert!(
        all.catalog
            .snapshot
            .entries
            .iter()
            .any(|entry| entry.name == "Photos")
    );
    let recommended = build("taskbar-haze-islands-start-recommended-many");
    assert_eq!(recommended.recent.snapshot.entries.len(), 6);
    let focus = build("taskbar-haze-islands-start-focus");
    assert_eq!(focus.start_focus, Some(super::StartFocus::Pinned(1)));
    let search = build("taskbar-haze-islands-search");
    assert_eq!(search.search_text, "notes");
    assert_eq!(search.catalog.snapshot.entries.len(), 20);
    assert!(matches!(search.flyout, FlyoutState::Start { .. }));
    assert!(search.search.hit_count() > 0);
    let empty = build("taskbar-haze-islands-search-empty");
    assert_eq!(empty.search_text, "zzz");
    assert_eq!(empty.search.hit_count(), 0);
    let power = build("taskbar-haze-islands-power-menu");
    assert!(matches!(power.flyout, FlyoutState::Start { .. }));
    assert!(matches!(power.power_menu, PowerMenuState::Open { .. }));

    let media = build("taskbar-haze-islands-control-media");
    assert!(media.tray.media.available);
    assert!(media.tray.media_art.is_some());
    assert!(matches!(media.flyout, FlyoutState::QuickSettings { .. }));
    let mixed = build("taskbar-haze-islands-control-mixed");
    assert_eq!(mixed.tray.radios.wifi, Some(true));
    assert_eq!(mixed.tray.radios.bluetooth, Some(false));
    assert!(mixed.tray.audio.muted);
    assert_eq!(mixed.tray.system.snapshot.battery_percent, Some(31));
    assert!(mixed.settings_available);
    assert_eq!(
        mixed.tray.network,
        openotch_platform::network::NetworkSnapshot::connected("Ethernet 2")
    );
    let unavailable = build("taskbar-haze-islands-control-unavailable");
    assert_eq!(unavailable.tray.radios.wifi, None);
    assert_eq!(
        unavailable.tray.media,
        openotch_platform::media::MediaSnapshot::empty()
    );
    assert!(!unavailable.settings_available);
    assert!(unavailable.tray.network.reason.is_some());
    let status = build("taskbar-haze-islands-control-status");
    assert_eq!(
        status.tray.network,
        openotch_platform::network::NetworkSnapshot::not_connected()
    );
    assert_eq!(status.tray.system.snapshot.battery_percent, None);
    assert_eq!(status.tray.system.snapshot.charging, Some(false));

    for name in [
        "taskbar-haze-islands-notifications",
        "taskbar-haze-islands-calendar",
    ] {
        let state = build(name);
        assert_eq!(state.tray.notifications.items.len(), 2, "{name}");
        assert!(
            state.tray.notifications_tx.is_some(),
            "{name} shows Clear all"
        );
    }
    let many = build("taskbar-haze-islands-notifications-many");
    assert_eq!(many.tray.notifications.items.len(), 6);
    assert!(many.tray.notifications_tx.is_some());
    let empty_note = build("taskbar-haze-islands-notifications-empty");
    assert!(empty_note.tray.notifications.items.is_empty());
    assert_eq!(
        empty_note.tray.notifications.access,
        NotificationAccess::Allowed
    );
    assert!(empty_note.tray.notifications_tx.is_none());
    let denied = build("taskbar-haze-islands-notifications-denied");
    assert_eq!(denied.tray.notifications.access, NotificationAccess::Denied);
    assert!(denied.tray.notifications.reason.is_some());
    assert!(denied.tray.notifications_tx.is_none());

    let overflow = build("taskbar-haze-islands-overflow");
    assert_eq!(overflow.apps.snapshot.apps.len(), 12);
    assert!(matches!(overflow.flyout, FlyoutState::Overflow { .. }));
    let menu = build("taskbar-haze-islands-menu");
    assert!(menu.menu.as_ref().is_some_and(|menu| menu.app.is_some()));
    let preview = build("taskbar-haze-islands-preview");
    assert!(preview.hovered.is_some());

    // The H1 rest, peek and secondary scenes keep their pre-existing setup.
    let rest = build("taskbar-haze-islands");
    assert!(matches!(rest.flyout, FlyoutState::None));
    assert_eq!(rest.apps.snapshot.apps.len(), 6);
    assert!(rest.catalog.snapshot.entries.is_empty());
    assert!(rest.tray.notifications_tx.is_none());
    let peek = build("taskbar-haze-islands-peek");
    assert!(peek.auto_hide);
    assert_eq!(peek.visibility, State::Peek);
    let secondary = build("taskbar-haze-islands-secondary");
    assert!(!secondary.is_primary);
}

#[test]
fn haze_shared_panel_bodies_have_no_theme_matches() {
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
}

#[test]
fn haze_scenes_render_geist_without_display_face_text() {
    let display = openotch_ui::fonts::DISPLAY_FAMILY;
    let sans = openotch_ui::fonts::SANS_FAMILY;
    let mono = openotch_ui::fonts::MONO_FAMILY;
    let mut seen_geist = false;
    let mut display_texts = 0usize;
    for (name, build) in super::island_app_spec().scenes {
        if !name.starts_with("taskbar-haze-islands") {
            continue;
        }
        let mut state = BarState {
            bar_width: HAZE_WIDTH,
            bar_height: tokens::BAR_ISLAND_WINDOW_HEIGHT,
            ..BarState::default()
        };
        build(&mut state);
        let mut rt = App::new(super::island_app_spec())
            .init(move || state.clone())
            .headless_runtime(
                (HAZE_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT),
                Env::new(true, 1.0),
            );
        rt.frame(0.0);
        for element in rt.elements() {
            let Some(style) = element.text_style.as_ref() else {
                continue;
            };
            let family = style.family.as_deref();
            if let Some(text) = element.text.as_deref()
                && family == Some(display)
            {
                display_texts += 1;
                assert!(
                    style.size >= 13.0,
                    "{name}: display text {text:?} is too small"
                );
                assert!(
                    text.chars().all(|c| {
                        c.is_ascii_uppercase() || c.is_ascii_digit() || " .,:-".contains(c)
                    }),
                    "{name}: display text {text:?} breaks the uppercase/numerals rule"
                );
            }
            if family == Some(sans) || family == Some(mono) {
                seen_geist = true;
            }
        }
    }
    assert!(
        seen_geist,
        "the Haze scenes render with the bundled Geist faces"
    );
    assert_eq!(display_texts, 0, "Haze uses no dot-matrix display text");
}
