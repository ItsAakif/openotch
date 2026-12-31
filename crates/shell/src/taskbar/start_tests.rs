//! iOS Start, All apps, Search and footer tests.

use std::sync::mpsc;

use crate::search::SearchUiState;
use openotch_platform::recent::{FIXTURE_NOW_UNIX_SECS, RecentCommand};
use openotch_platform::search::{
    FIXTURE_NOW_UNIX_SECS as SEARCH_NOW, SearchActionCommand, SearchScope, fixture_snapshot,
};
use openotch_platform::taskbar::{AppId, CatalogEntry, CatalogLauncher, CatalogSnapshot};
use openotch_ui::rune::{ElementInfo, Env, Key, KeyEvent, Mods, Runtime};
use openotch_ui::theme::{PanelTokens, Theme};
use openotch_ui::tokens;

use super::flyout::{FlyoutKind, FlyoutState};
use super::model::{BarApps, BarCatalog, BarRecent, BarTray};
use super::panels::PanelRoom;
use super::{BarState, ShellAction, StartPage, State};

const TEST_WIDTH: f32 = tokens::BAR_WIDTH * 2.0;

fn seed_search(state: &mut BarState, query: &str) {
    let snapshot = fixture_snapshot(SearchScope::Start, query, SEARCH_NOW);
    state.set_search_text(query);
    state.search = SearchUiState::fixture(query, snapshot);
}

fn ios_state() -> BarState {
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

fn open_start(mut state: BarState, bar_height: f32) -> BarState {
    state.bar_height = bar_height;
    let frame = super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
    state
}

fn open_spotlight(mut state: BarState, bar_height: f32) -> BarState {
    state.bar_height = bar_height;
    let frame = super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::Spotlight, frame.left);
    state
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

fn text_style(rt: &Runtime<BarState>, label: &str) -> (f32, f32) {
    let element = rt
        .elements()
        .into_iter()
        .find(|element| element.text.as_deref() == Some(label))
        .unwrap_or_else(|| panic!("missing text {label:?}"));
    let style = element
        .text_style
        .unwrap_or_else(|| panic!("{label:?} has no style"));
    (style.size, style.weight)
}

fn has_text(rt: &Runtime<BarState>, label: &str) -> bool {
    rt.elements()
        .iter()
        .any(|element| element.text.as_deref() == Some(label))
}

fn room(height: f32) -> PanelRoom {
    PanelRoom {
        width: 944.0,
        height,
    }
}

#[test]
fn ios_home_planner_fits_the_three_rooms() {
    let panel = PanelTokens::ios();
    let small = super::start::start_plan(2, 6, &panel, room(472.0));
    assert_eq!((small.pinned_shown, small.recent_shown), (2, 6));
    assert_eq!(small.height, 460.0, "156 chrome + 304 body");
    assert!(!small.pinned_more_line && !small.recent_more_line);
    let many = super::start::start_plan(20, 6, &panel, room(472.0));
    assert_eq!(
        (many.pinned_shown, many.pinned_more, many.recent_shown),
        (6, 14, 6)
    );
    assert_eq!(many.height, 460.0);
    assert!(!many.pinned_more_line, "12 pt slack fits no 44 pt line");
    let tall = super::start::start_plan(20, 6, &panel, room(652.0));
    assert_eq!(
        (tall.pinned_shown, tall.pinned_more, tall.recent_shown),
        (18, 2, 6)
    );
    assert_eq!(tall.height, 652.0, "exact fit at 652");
    assert!(!tall.pinned_more_line);
    let slack = super::start::start_plan(20, 6, &panel, room(676.0));
    assert_eq!(slack.height, 652.0, "24 pt slack stays unused at 676");
    assert_eq!((slack.pinned_shown, slack.recent_shown), (18, 6));
    assert!(slack.height > panel.start_max_height, "room, not 600, caps");
    let more = super::start::start_plan(13, 4, &panel, room(472.0));
    assert_eq!(
        (more.pinned_shown, more.pinned_more, more.recent_shown),
        (6, 7, 4)
    );
    assert!(more.pinned_more_line, "the 7 more line fits the slack");
    assert_eq!(more.height, 448.0);
    assert_eq!(more.height - 156.0, 292.0, "body 16+8+88+8+36+8+16+8+104");
}

#[test]
fn ios_start_is_560_wide_with_six_equal_82_67_cells_88_high() {
    let mut state = ios_state();
    state.apps = BarApps::fixture_pinned_many();
    state.catalog = BarCatalog::fixture();
    state.recent = BarRecent::fixture();
    state.sync_start_pins(&BarApps::fixture_start_pins());
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let panel = element(&rt, "island-panel-start").rect;
    assert_eq!(panel[2], 560.0);
    assert_eq!(panel[3], 460.0);
    let cells = keyed(&rt, "start-app-");
    assert_eq!(cells.len(), 6, "one pinned row at the 472 room");
    let cell_w = PanelTokens::ios().grid_cell_width;
    for pair in cells.windows(2) {
        assert!((pair[0].rect[2] - cell_w).abs() <= 0.05);
        assert!((pair[0].rect[3] - 88.0).abs() <= 0.05);
        let gap = pair[1].rect[0] - (pair[0].rect[0] + pair[0].rect[2]);
        assert!((gap - 8.0).abs() <= 0.05, "grid gap {gap}");
    }
    assert!(
        (cells[0].rect[0] - (panel[0] + 12.0)).abs() <= 0.05,
        "first cell {:?}",
        cells[0].rect
    );
    let last = cells.last().expect("six cells");
    assert!(
        (last.rect[0] + last.rect[2] - (panel[0] + panel[2] - 12.0)).abs() <= 0.05,
        "last cell {:?}",
        last.rect
    );
    assert_eq!(text_style(&rt, "Alarms"), (11.0, 500.0));
    let footer = element(&rt, "start-footer").rect;
    assert_eq!(footer[3], 48.0);
    let icon_frames = rt
        .elements()
        .into_iter()
        .filter(|el| (el.rect[2] - 44.0).abs() <= 0.1 && (el.rect[3] - 44.0).abs() <= 0.1)
        .count();
    assert!(icon_frames >= 6, "six 44 pt grid icons");

    let state = {
        let mut state = ios_state();
        state.apps = BarApps::fixture_pinned_many();
        state.catalog = BarCatalog::fixture();
        state.recent = BarRecent::fixture();
        state.sync_start_pins(&BarApps::fixture_start_pins());
        open_start(state, 720.0)
    };
    let rt = runtime_sized(state, TEST_WIDTH, 720.0);
    let panel = element(&rt, "island-panel-start").rect;
    assert_eq!(panel[3], 652.0, "360? no: the 652 room is filled exactly");
    assert_eq!(keyed(&rt, "start-app-").len(), 18);
    assert!(panel[1] >= 0.0);
}

#[test]
fn recommended_reads_recent_files_with_relative_times_and_activates() {
    let mut state = ios_state();
    state.recent = BarRecent::fixture();
    let (tx, rx) = mpsc::sync_channel(2);
    state.recent_tx = Some(tx);
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let path = state.recent.snapshot.entries[1].path.clone();
    let entry_name = state.recent.snapshot.entries[0].name.clone();
    let mut rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let files = keyed(&rt, "start-recent-file-");
    assert_eq!(files.len(), 6);
    for label in [
        "Just now",
        "12 min ago",
        "2 h ago",
        "Yesterday",
        "3 d ago",
        "5 d ago",
    ] {
        assert!(has_text(&rt, label), "missing relative time {label}");
    }
    assert!(has_text(&rt, &entry_name));
    assert_eq!(text_style(&rt, &entry_name), (13.0, 600.0));
    assert_eq!(text_style(&rt, "Just now"), (11.0, 500.0));
    for cell in &files {
        assert_eq!(cell.rect[3], 48.0, "recommended row is 48 high");
    }
    press(&mut rt, "start-recent-file-1");
    assert_eq!(rx.try_recv(), Ok(RecentCommand::Open { path }));
    assert!(rx.try_recv().is_err(), "one press opens one recent file");
    assert!(
        !rt.state.flyout.is_open(),
        "opening a recent file closes Start"
    );
}

#[test]
fn recommended_files_render_real_icons_and_keep_the_fallback_glyph() {
    let mut state = ios_state();
    let mut snapshot = openotch_platform::recent::RecentSnapshot::fixture();
    let art = openotch_platform::taskbar::IconImage::new(4, 4, [200u8, 40, 24, 255].repeat(16))
        .expect("valid 4 x 4 fixture icon");
    snapshot.entries[0].icon = Some(art);
    state.recent.apply(snapshot);
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let pixels = element(&rt, "start-recent-pixels-0");
    let panel = PanelTokens::ios();
    assert!(
        (pixels.rect[2] - panel.recent_icon).abs() <= 0.05
            && (pixels.rect[3] - panel.recent_icon).abs() <= 0.05,
        "the real icon fills the {} pt box, got {:?}",
        panel.recent_icon,
        pixels.rect
    );
    assert!(rt.find("start-recent-glyph-0").is_none());
    assert!(rt.find("start-recent-pixels-1").is_none());
    assert!(rt.find("start-recent-glyph-1").is_some());
}

#[test]
fn recommended_files_more_line_names_files_not_apps() {
    let mut state = ios_state();
    let mut snapshot = openotch_platform::recent::RecentSnapshot::fixture();
    let extras: Vec<_> = snapshot.entries.iter().take(2).cloned().collect();
    for (index, mut entry) in extras.into_iter().enumerate() {
        entry.name = format!("Extra {index}.txt");
        entry.path = std::path::PathBuf::from(format!(r"C:\Openotch\Documents\Extra {index}.txt"));
        snapshot.entries.push(entry);
    }
    assert_eq!(snapshot.entries.len(), 8);
    state.recent.apply(snapshot);
    let state = open_start(state, 720.0);
    let rt = runtime_sized(state, TEST_WIDTH, 720.0);
    assert!(has_text(&rt, "2 more files"));
    assert!(!has_text(&rt, "2 more apps"));
}

#[test]
fn recommended_fallback_relative_clock_unavailable_and_empty_states() {
    let state = open_start(ios_state(), tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    for index in [0, 2, 4, 5] {
        assert!(
            rt.elements()
                .iter()
                .any(|el| el.key.as_deref() == Some(&format!("start-recent-{index}"))),
            "running fallback cell {index}"
        );
    }
    assert!(has_text(&rt, "Projects \u{00b7} 2 windows"));
    assert!(keyed(&rt, "start-recent-file-").is_empty());

    let mut clocked = ios_state();
    clocked.recent = BarRecent::fixture();
    clocked.now_unix_secs = FIXTURE_NOW_UNIX_SECS + 12 * 60;
    let clocked = open_start(clocked, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let rt = runtime_sized(clocked, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    assert!(has_text(&rt, "12 min ago"));
    assert!(!has_text(&rt, "Just now"));

    let mut unavailable = ios_state();
    unavailable
        .recent
        .set_unavailable("Recent files are unavailable in this run");
    let unavailable = open_start(unavailable, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let rt = runtime_sized(unavailable, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    assert!(has_text(&rt, "Recent files are unavailable in this run"));
    assert!(keyed(&rt, "start-recent-file-").is_empty());

    let mut empty = ios_state();
    empty.apps = BarApps::default();
    let empty = open_start(empty, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let rt = runtime_sized(empty, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    assert!(has_text(
        &rt,
        "No pinned apps yet. Search for an app and choose Pin to Start."
    ));
    assert!(has_text(&rt, "No recent files"));
}

#[test]
fn all_apps_merges_catalog_sections_and_bounds_the_new_chip() {
    let mut state = ios_state();
    state.catalog = BarCatalog::fixture();
    state.start_page = StartPage::All;
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    for letter in ['A', 'C', 'D', 'F', 'M', 'N', 'P', 'S', 'T', 'W'] {
        assert!(
            rt.elements()
                .iter()
                .any(|el| el.key.as_deref() == Some(&format!("start-section-{letter}"))),
            "missing section {letter}"
        );
    }
    assert_eq!(
        keyed(&rt, "start-app-row-").len(),
        20,
        "6 running + 14 catalog-only"
    );
    assert_eq!(keyed(&rt, "start-app-row-catalog-").len(), 14);
    assert!(
        rt.elements()
            .iter()
            .all(|el| el.key.as_deref() != Some("start-app-row-catalog-10"))
    );
    assert_eq!(keyed(&rt, "start-new-").len(), 1, "only Photos is New");
    assert!(keyed(&rt, "start-new-catalog-12").len() == 1);
    assert_eq!(text_style(&rt, "Photos"), (13.0, 600.0));
    assert_eq!(text_style(&rt, "Not running"), (11.0, 500.0));
    let row = element(&rt, "start-app-row-1");
    assert_eq!(row.rect[3], 40.0);
    assert_eq!(PanelTokens::ios().row_icon, 24.0);

    let now = FIXTURE_NOW_UNIX_SECS;
    let mut catalog = BarCatalog::default();
    let installed = [now - 7 * 86_400, now - 7 * 86_400 + 1, 0, now + 60];
    let entries = ["Alpha", "Bravo", "Charlie", "Delta"]
        .into_iter()
        .zip(installed)
        .map(|(name, installed_at)| CatalogEntry {
            id: AppId::new(format!("app-{name}")),
            name: String::from(name),
            installed_at,
            launcher: CatalogLauncher::Exe(std::path::PathBuf::from(r"C:\app.exe")),
            icon: None,
        })
        .collect();
    catalog.apply(CatalogSnapshot {
        entries,
        unavailable: None,
    });
    let mut state = ios_state();
    state.apps = BarApps::default();
    state.catalog = catalog;
    state.start_page = StartPage::All;
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    assert_eq!(keyed(&rt, "start-new-").len(), 2, "Bravo and Delta are New");
    assert!(keyed(&rt, "start-new-catalog-1").len() == 1);
    assert!(keyed(&rt, "start-new-catalog-3").len() == 1);
    assert!(keyed(&rt, "start-new-catalog-0").is_empty());
    assert!(keyed(&rt, "start-new-catalog-2").is_empty());
}

#[test]
fn all_apps_hash_section_empty_and_catalog_unavailable_copy() {
    let mut catalog = BarCatalog::default();
    let entries = ["7-Zip", "Bravo", "Alpha"]
        .into_iter()
        .map(|name| CatalogEntry {
            id: AppId::new(format!("app-{name}")),
            name: String::from(name),
            installed_at: 0,
            launcher: CatalogLauncher::Exe(std::path::PathBuf::from(r"C:\app.exe")),
            icon: None,
        })
        .collect();
    catalog.apply(CatalogSnapshot {
        entries,
        unavailable: None,
    });
    let mut state = ios_state();
    state.apps = BarApps::default();
    state.catalog = catalog;
    state.start_page = StartPage::All;
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    assert!(keyed(&rt, "start-section-#").len() == 1);
    assert!(keyed(&rt, "start-section-A").len() == 1);
    assert!(keyed(&rt, "start-section-B").len() == 1);

    let mut empty = ios_state();
    empty.apps = BarApps::default();
    empty.start_page = StartPage::All;
    let empty = open_start(empty, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let rt = runtime_sized(empty, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    assert!(has_text(&rt, "No apps are open on this display"));

    let mut unavailable = ios_state();
    unavailable
        .catalog
        .set_unavailable("Installed apps are unavailable in this run");
    unavailable.start_page = StartPage::All;
    let unavailable = open_start(unavailable, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let rt = runtime_sized(unavailable, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    assert!(has_text(&rt, "Installed apps are unavailable in this run"));
    assert!(element(&rt, "start-all-reason").key.as_deref() == Some("start-all-reason"));
}

#[test]
fn spotlight_uses_the_shared_search_view_with_a_toggled_action_pane() {
    let mut state = ios_state();
    state.catalog = BarCatalog::fixture();
    seed_search(&mut state, "note");
    let (action_tx, action_rx) = mpsc::sync_channel(2);
    let mut state = open_spotlight(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    state.search_action_tx = Some(action_tx);
    let rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let panel = element(&rt, "island-panel-search").rect;
    assert_eq!(panel[2], 420.0);
    assert!(panel[3] <= tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let field = element(&rt, "search-field-row");
    assert_eq!(field.rect[3], 40.0);
    assert_eq!(field.radius, 20.0);
    assert_eq!(field.fill, openotch_ui::ios_tokens::IOS_RAISED_FILL);
    assert_eq!(element(&rt, "search-result-0").rect[3], 44.0);
    assert!(
        rt.find("search-actions-pane").is_none(),
        "toggled pane starts on results"
    );
    assert!(has_text(&rt, "Apps"));
    assert!(has_text(&rt, "Search"));
    let mut rt = rt;
    press(&mut rt, "search-result-0");
    match action_rx.try_recv() {
        Ok(SearchActionCommand::Execute(request)) => {
            assert_eq!(
                request.action,
                openotch_platform::search::SearchAction::Open
            );
        }
        other => panic!("expected a search action request, got {other:?}"),
    }
    assert!(!rt.state.flyout.is_open());
    assert!(action_rx.try_recv().is_err());
}

#[test]
fn start_search_uses_fixture_snapshot_empty_copy_and_unavailable_reason() {
    let mut state = ios_state();
    state.catalog = BarCatalog::fixture();
    seed_search(&mut state, "note");
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    assert_eq!(element(&rt, "island-panel-start").rect[2], 560.0);
    assert_eq!(element(&rt, "search-result-0").rect[3], 44.0);
    assert!(rt.find("search-result-0").is_some());
    assert!(rt.find("search-actions-pane").is_some());
    assert!(rt.find("search-footer-hints").is_some());
    assert!(!has_text(&rt, "Shift+Enter"));

    let mut empty = ios_state();
    seed_search(&mut empty, "zzz");
    let empty = open_start(empty, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let rt = runtime_sized(empty, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    assert!(has_text(&rt, "No results for \"zzz\""));
    assert!(rt.find("search-empty").is_some());
    assert!(keyed(&rt, "search-result-").is_empty());

    let mut unavailable = ios_state();
    unavailable.set_search_text("note");
    unavailable.search =
        crate::search::SearchUiState::unavailable("The search worker could not start");
    unavailable.search.query = String::from("note");
    let unavailable = open_start(unavailable, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let rt = runtime_sized(unavailable, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    assert!(has_text(
        &rt,
        "Search is unavailable: The search worker could not start"
    ));
    assert!(keyed(&rt, "search-result-").is_empty());
    assert!(rt.find("search-action-open").is_none());

    let mut state = ios_state();
    state.catalog = BarCatalog::fixture();
    let state = open_spotlight(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    assert!(has_text(&rt, "Type to search apps, settings and files"));
    assert_eq!(element(&rt, "island-panel-search").rect[2], 420.0);
}

#[test]
fn home_renders_a_more_line_only_when_slack_remains() {
    let mut apps = BarApps::fixture_pinned_many();
    let mut snapshot = apps.snapshot.clone();
    snapshot.apps.truncate(13);
    apps.apply(snapshot);
    let mut recent = BarRecent::fixture();
    let mut recent_snapshot = recent.snapshot.clone();
    recent_snapshot.entries.truncate(4);
    recent.apply(recent_snapshot);
    let pin_ids: Vec<String> = apps
        .snapshot
        .apps
        .iter()
        .map(|app| app.id.as_str().to_owned())
        .collect();
    let mut state = ios_state();
    state.apps = apps;
    state.recent = recent;
    state.sync_start_pins(&pin_ids);
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let panel = element(&rt, "island-panel-start").rect;
    assert_eq!(panel[3], 448.0, "156 chrome + 292 body");
    assert_eq!(keyed(&rt, "start-app-").len(), 6);
    assert_eq!(keyed(&rt, "start-recent-file-").len(), 4);
    assert!(has_text(&rt, "7 more pinned"));
    let more = element(&rt, "start-pinned-more").rect;
    let footer = element(&rt, "start-footer").rect;
    assert!(more[1] + more[3] <= footer[1] + 0.5);
}

fn focus_field(rt: &mut Runtime<BarState>) {
    rt.update(|_, tx| tx.focus_when_shown("start-search-field", false));
    rt.frame(0.0);
}

fn send(rt: &mut Runtime<BarState>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    rt.frame(0.0);
}

fn ctrl_mods(shift: bool) -> Mods {
    Mods {
        ctrl: true,
        cmd: true,
        shift,
        ..Mods::default()
    }
}

#[test]
fn start_search_typing_sends_increasing_query_ids_with_start_scope() {
    let mut state = ios_state();
    let (tx, rx) = mpsc::channel();
    state.search_tx = Some(tx);
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let mut rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    focus_field(&mut rt);
    send(&mut rt, Key::Text(String::from("a")), Mods::default());
    send(&mut rt, Key::Text(String::from("b")), Mods::default());
    let mut queries = Vec::new();
    while let Ok(command) = rx.try_recv() {
        if let openotch_platform::search::SearchCommand::Query(query) = command {
            queries.push(query);
        }
    }
    assert_eq!(queries.len(), 2, "each edit sends one query: {queries:?}");
    assert_eq!(queries[0].text, "a");
    assert_eq!(queries[1].text, "ab");
    assert!(queries[1].request.0 > queries[0].request.0);
    assert!(
        queries
            .iter()
            .all(|query| query.scope == SearchScope::Start),
        "Start search always uses Start scope"
    );
}

#[test]
fn start_search_up_down_crosses_sections_in_the_ui() {
    let snapshot = fixture_snapshot(SearchScope::Start, "a", SEARCH_NOW);
    assert!(snapshot.sections.len() >= 2);
    let first_section_hits = snapshot.sections[0].hits.len();
    let expected_second = snapshot.sections[1].hits[0].id.clone();
    let mut state = ios_state();
    state.catalog = BarCatalog::fixture();
    state.set_search_text("a");
    state.search = SearchUiState::fixture("a", snapshot);
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let mut rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    focus_field(&mut rt);
    for _ in 0..first_section_hits {
        send(&mut rt, Key::Down, Mods::default());
    }
    assert_eq!(rt.state.search.selected.as_ref(), Some(&expected_second));
}

#[test]
fn start_search_enter_ctrl_enter_and_ctrl_shift_enter_route_actions() {
    let mut previous_id = 0u64;
    for (mods, expected) in [
        (
            Mods::default(),
            openotch_platform::search::SearchAction::Open,
        ),
        (
            ctrl_mods(false),
            openotch_platform::search::SearchAction::Reveal,
        ),
        (
            ctrl_mods(true),
            openotch_platform::search::SearchAction::RunAsAdmin,
        ),
    ] {
        let mut state = ios_state();
        state.catalog = BarCatalog::fixture();
        let (tx, rx) = mpsc::sync_channel(2);
        state.search_action_tx = Some(tx);
        seed_search(&mut state, "aurora");
        let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
        let mut rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
        focus_field(&mut rt);
        send(&mut rt, Key::Enter, mods);
        match rx.try_recv() {
            Ok(SearchActionCommand::Execute(request)) => {
                assert_eq!(request.action, expected);
                assert!(
                    request.id.0 > previous_id,
                    "each new action id increases globally: {} after {previous_id}",
                    request.id.0
                );
                previous_id = request.id.0;
            }
            other => panic!("expected {expected:?}, got {other:?}"),
        }
        assert!(rx.try_recv().is_err());
        assert!(!rt.state.flyout.is_open());
    }
}

#[test]
fn start_search_tab_toggles_the_action_pane_and_footer_hints_match_bindings() {
    let mut state = ios_state();
    state.catalog = BarCatalog::fixture();
    seed_search(&mut state, "aurora");
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let mut rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    focus_field(&mut rt);
    for label in [
        "Enter",
        "Open",
        "Ctrl+Enter",
        "Reveal",
        "Ctrl+Shift+Enter",
        "Admin",
        "Tab",
        "Actions",
        "Esc",
        "Close",
    ] {
        assert!(has_text(&rt, label), "missing footer hint {label:?}");
    }
    assert!(!has_text(&rt, "Shift+Enter"));
    assert_eq!(rt.state.search.pane, crate::search::SearchPane::Results);
    send(&mut rt, Key::Tab, Mods::default());
    assert_eq!(rt.state.search.pane, crate::search::SearchPane::Actions);
    assert_eq!(
        rt.state.search.action_focus,
        Some(openotch_platform::search::SearchActionKind::Open)
    );
    assert!(has_text(&rt, "Run"));
    assert!(rt.find("search-actions-pane").is_some());
    assert_eq!(
        element(&rt, "search-action-reveal").label.as_deref(),
        Some("Open file location")
    );
    assert!(element(&rt, "search-action-reveal").focusable);
    assert_eq!(
        element(&rt, "search-action-pin-to-start").label.as_deref(),
        Some("Pin to Start")
    );
    assert_eq!(
        element(&rt, "search-action-uninstall").label.as_deref(),
        Some("Uninstall")
    );
    assert!(element(&rt, "search-action-pin-to-start").focusable);
    assert!(
        element(&rt, "search-action-uninstall").focusable,
        "Uninstall is enabled for every app hit"
    );
    send(&mut rt, Key::Tab, Mods::default());
    assert_eq!(rt.state.search.pane, crate::search::SearchPane::Results);
}

#[test]
fn start_pins_resolve_catalog_first_roster_fallback_and_hide_unknowns() {
    let mut state = ios_state();
    let notepad = AppId::new(r"c:\windows\system32\notepad.exe");
    let media = AppId::new(r"c:\openotch\apps\media player.exe");
    let unknown = AppId::new("missing-app");
    let catalog_entry = BarApps::fixture_catalog()
        .entries
        .into_iter()
        .find(|entry| entry.id == notepad)
        .expect("Notepad catalog entry");
    state.catalog = BarCatalog::default();
    state
        .catalog
        .apply(openotch_platform::taskbar::CatalogSnapshot {
            entries: vec![catalog_entry],
            unavailable: None,
        });
    // Duplicates and an unknown id stay persisted but never draw a cell.
    state.sync_start_pins(&[
        unknown.as_str().to_owned(),
        media.as_str().to_owned(),
        notepad.as_str().to_owned(),
        media.as_str().to_owned(),
    ]);
    let resolved = super::start::resolve_start_pins(&state);
    let ids: Vec<&str> = resolved.iter().map(|pin| pin.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![media.as_str(), notepad.as_str()],
        "order preserved"
    );
    let media_index = state
        .apps
        .snapshot
        .apps
        .iter()
        .position(|app| app.id == media)
        .expect("Media Player in roster");
    assert_eq!(
        resolved[0].source,
        super::start::StartPinSource::Running(media_index),
        "a roster-only pin activates its running window"
    );
    assert_eq!(
        resolved[1].source,
        super::start::StartPinSource::Catalog,
        "catalog wins when both lists hold the id"
    );
    assert_eq!(resolved[1].name, "Notepad");

    state.sync_start_pins(&[String::from("bad\nid"), unknown.as_str().to_owned()]);
    assert!(super::start::resolve_start_pins(&state).is_empty());
    assert_eq!(state.start_pins.len(), 1, "unknown ids stay persisted");
}

#[test]
fn pinned_cells_launch_catalog_and_activate_roster_with_fake_channels() {
    let notepad = AppId::new(r"c:\windows\system32\notepad.exe");
    let media = AppId::new(r"c:\openotch\apps\media player.exe");
    let build = || {
        let mut state = ios_state();
        let entries = BarApps::fixture_catalog()
            .entries
            .into_iter()
            .filter(|entry| entry.id == notepad)
            .collect();
        state.catalog = BarCatalog::default();
        state
            .catalog
            .apply(openotch_platform::taskbar::CatalogSnapshot {
                entries,
                unavailable: None,
            });
        state.apps = BarApps::fixture();
        state.sync_start_pins(&[media.as_str().to_owned(), notepad.as_str().to_owned()]);
        state
    };

    let mut state = build();
    let (apps_tx, apps_rx) = mpsc::sync_channel(2);
    state.apps_tx = Some(apps_tx);
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let mut rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    assert_eq!(keyed(&rt, "start-app-").len(), 2);
    assert!(has_text(&rt, "Notepad") && has_text(&rt, "Media Player"));
    press(&mut rt, "start-app-0");
    match apps_rx.try_recv() {
        Ok(openotch_platform::taskbar::AppsCommand::Activate { app, hwnd }) => {
            assert_eq!(app, media);
            assert_eq!(hwnd, 105, "the running Media Player window activates");
        }
        other => panic!("expected roster activation, got {other:?}"),
    }
    assert!(!rt.state.flyout.is_open(), "activating closes Start");

    let mut state = build();
    let (catalog_tx, catalog_rx) = mpsc::sync_channel(2);
    state.catalog_tx = Some(catalog_tx);
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let mut rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    press(&mut rt, "start-app-1");
    match catalog_rx.try_recv() {
        Ok(openotch_platform::taskbar::CatalogCommand::Launch { name, launcher }) => {
            assert_eq!(name, "Notepad");
            assert_eq!(
                launcher,
                CatalogLauncher::Exe(std::path::PathBuf::from(r"C:\Windows\System32\Notepad.exe"))
            );
        }
        other => panic!("expected catalog launch, got {other:?}"),
    }
    assert!(!rt.state.flyout.is_open(), "catalog launch closes Start");

    // Enter on a focused pinned cell takes the same launch path.
    let mut state = build();
    let (catalog_tx, catalog_rx) = mpsc::sync_channel(2);
    state.catalog_tx = Some(catalog_tx);
    state.start_focus = Some(super::StartFocus::Pinned(1));
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let mut rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    focus_field(&mut rt);
    send(&mut rt, Key::Enter, Mods::default());
    assert!(matches!(
        catalog_rx.try_recv(),
        Ok(openotch_platform::taskbar::CatalogCommand::Launch { .. })
    ));
    assert!(!rt.state.flyout.is_open());
}

#[test]
fn start_search_pin_to_start_toggles_relay_and_reports_missing_or_stopped_channels() {
    let mut state = ios_state();
    state.catalog = BarCatalog::fixture();
    let (start_tx, start_rx) = mpsc::channel();
    state.start_pins_tx = Some(start_tx);
    state.sync_start_pins(&[]);
    seed_search(&mut state, "aurora");
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let mut rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    focus_field(&mut rt);
    send(&mut rt, Key::Tab, Mods::default());
    assert_eq!(
        element(&rt, "search-action-pin-to-start").label.as_deref(),
        Some("Pin to Start")
    );
    assert!(element(&rt, "search-action-pin-to-start").focusable);
    press(&mut rt, "search-action-pin-to-start");
    let ids = start_rx
        .try_recv()
        .expect("Start pin relay receives the full list");
    assert_eq!(ids, vec![String::from(r"c:\openotch\apps\auroranotes.exe")]);
    assert!(
        rt.state
            .search
            .is_start_pinned(&AppId::new(r"c:\openotch\apps\auroranotes.exe"))
    );
    assert!(rt.state.flyout.is_open(), "pinning keeps Start search open");
    press(&mut rt, "search-action-pin-to-start");
    assert_eq!(start_rx.try_recv(), Ok(Vec::<String>::new()));
    assert!(rt.state.search.start_pinned.is_empty());
    drop(start_rx);
    press(&mut rt, "search-action-pin-to-start");
    assert_eq!(
        rt.state.search.notice.as_deref(),
        Some("Start pins could not be saved")
    );

    let mut missing = ios_state();
    missing.catalog = BarCatalog::fixture();
    missing.sync_start_pins(&[]);
    seed_search(&mut missing, "aurora");
    let missing = open_start(missing, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let mut rt = runtime_sized(missing, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    focus_field(&mut rt);
    send(&mut rt, Key::Tab, Mods::default());
    press(&mut rt, "search-action-pin-to-start");
    assert_eq!(
        rt.state.search.notice.as_deref(),
        Some("Start pins cannot be saved in this run")
    );
}

#[test]
fn empty_pinned_copy_wraps_inside_the_panel_and_unknown_ids_stay_hidden() {
    let mut state = ios_state();
    state.catalog = BarCatalog::default();
    state.apps = BarApps::default();
    state.sync_start_pins(&[String::from("unknown-app")]);
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let note = rt
        .elements()
        .into_iter()
        .find(|element| {
            element.text.as_deref()
                == Some("No pinned apps yet. Search for an app and choose Pin to Start.")
        })
        .expect("the empty pinned copy renders");
    assert!(!note.text_cut, "the empty pinned copy is not clipped");
    let panel = element(&rt, "island-panel-start").rect;
    assert!(
        note.rect[0] >= panel[0] - 0.5 && note.rect[0] + note.rect[2] <= panel[0] + panel[2] + 0.5,
        "the empty copy stays inside the panel: {:?} vs {panel:?}",
        note.rect
    );
    assert!(
        keyed(&rt, "start-app-").is_empty(),
        "unknown persisted ids never draw a pinned cell"
    );
    assert_eq!(
        rt.state.start_pins.len(),
        1,
        "the unknown id stays persisted"
    );
}

#[test]
fn start_search_pin_to_dock_calls_the_pins_relay_and_shows_pinned_indicator() {
    let mut state = ios_state();
    state.catalog = BarCatalog::fixture();
    state.apps = BarApps::default();
    let (pins_tx, pins_rx) = mpsc::channel();
    state.pins_tx = Some(pins_tx);
    seed_search(&mut state, "aurora");
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let mut rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    assert!(rt.find("search-pin-indicator").is_none());
    press(&mut rt, "search-action-pin-to-dock");
    let pins = pins_rx
        .try_recv()
        .expect("pins relay receives the pin list");
    assert_eq!(
        pins,
        vec![String::from(r"c:\openotch\apps\auroranotes.exe")]
    );
    assert!(
        rt.state
            .search
            .is_pinned(&AppId::new(r"c:\openotch\apps\auroranotes.exe"))
    );
    assert!(has_text(&rt, "Pinned"));
    assert!(rt.find("search-pin-indicator").is_some());
    assert!(rt.state.flyout.is_open(), "pinning keeps the actions open");
}

#[test]
fn start_search_settings_hit_opens_settings_with_page_in_subtitle() {
    let mut state = ios_state();
    state.catalog = BarCatalog::fixture();
    let (shell_tx, shell_rx) = mpsc::channel();
    state.shell_tx = Some(shell_tx);
    seed_search(&mut state, "hyper");
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let mut rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    assert!(has_text(&rt, "HyperSearch"));
    assert!(has_text(&rt, "Settings - Search"));
    focus_field(&mut rt);
    send(&mut rt, Key::Enter, Mods::default());
    assert_eq!(shell_rx.try_recv(), Ok(ShellAction::OpenSettings));
    assert!(shell_rx.try_recv().is_err());
    assert!(!rt.state.flyout.is_open());
}

#[test]
fn spotlight_narrow_panel_toggles_results_and_actions_in_place() {
    let mut state = ios_state();
    state.catalog = BarCatalog::fixture();
    seed_search(&mut state, "aurora");
    let state = open_spotlight(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let mut rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    rt.update(|_, tx| tx.focus_when_shown("search-field", false));
    rt.frame(0.0);
    assert!(rt.find("search-results").is_some());
    assert!(rt.find("search-actions-pane").is_none());
    send(&mut rt, Key::Tab, Mods::default());
    assert_eq!(rt.state.search.pane, crate::search::SearchPane::Actions);
    assert!(rt.find("search-actions-pane").is_some());
    assert!(
        rt.find("search-results").is_none(),
        "toggled pane replaces results"
    );
    assert!(rt.find("search-actions-back").is_some());
    send(&mut rt, Key::Tab, Mods::default());
    assert_eq!(rt.state.search.pane, crate::search::SearchPane::Results);
    assert!(rt.find("search-results").is_some());
    assert!(rt.find("search-actions-pane").is_none());
}

#[test]
fn start_msix_finish_sends_one_catalog_and_search_refresh() {
    use crate::search::SearchUiEvent;
    use openotch_platform::search::{
        ActionProgress, ActionResult, SearchAction, SearchActionEvent, SearchActionKind,
        SearchCommand, UninstallVia,
    };
    use openotch_platform::taskbar::CatalogCommand;

    let mut state = ios_state();
    state.catalog = BarCatalog::fixture();
    seed_search(&mut state, "cobalt");
    let selected = state
        .search
        .hits()
        .find(|hit| {
            matches!(
                &hit.target,
                openotch_platform::search::ActionTarget::App {
                    launcher: openotch_platform::search::CatalogLauncher::Aumid(_),
                    ..
                }
            )
        })
        .map(|hit| hit.id.clone());
    state.search.selected = selected;
    let (action_tx, action_rx) = mpsc::sync_channel(4);
    let (catalog_tx, catalog_rx) = mpsc::sync_channel(4);
    let (search_tx, search_rx) = mpsc::channel();
    state.search_action_tx = Some(action_tx);
    state.catalog_tx = Some(catalog_tx);
    state.search_tx = Some(search_tx);
    state.catalog.requested = false;
    assert!(state.apply_search_event(SearchUiEvent::SelectAction(SearchActionKind::Uninstall)));
    assert!(state.apply_search_event(SearchUiEvent::ConfirmYes));
    let request = match action_rx.try_recv() {
        Ok(SearchActionCommand::Execute(request)) => request,
        other => panic!("expected Execute, got {other:?}"),
    };
    assert!(
        state.apply_search_event(crate::search::action_event(SearchActionEvent::Progress {
            id: request.id,
            action: SearchAction::Uninstall,
            progress: ActionProgress::Uninstall { percent: Some(42) },
        }))
    );
    assert_eq!(
        state
            .search
            .pending_action
            .as_ref()
            .and_then(|pending| pending.progress),
        Some(42)
    );
    assert!(
        state.apply_search_event(crate::search::action_event(SearchActionEvent::Finished {
            id: request.id,
            action: SearchAction::Uninstall,
            result: ActionResult::DoneUninstall(UninstallVia::Msix),
        }))
    );
    assert_eq!(
        state.search.notice.as_deref(),
        Some("Windows finished removing Cobalt Mail.")
    );
    assert_eq!(catalog_rx.try_recv(), Ok(CatalogCommand::Refresh));
    assert_eq!(search_rx.try_recv(), Ok(SearchCommand::RefreshAux));
    assert!(
        state.catalog.requested,
        "the one-shot refresh marks the catalog"
    );
    assert!(catalog_rx.try_recv().is_err());
    assert!(search_rx.try_recv().is_err());
    assert!(action_rx.try_recv().is_err());
    assert!(
        request.id.0 > 0,
        "action ids are process-global and monotonic"
    );
}

#[test]
fn start_confirm_dialog_is_modal_with_no_default_and_shows_opening_then_honest_notice() {
    use crate::search::SearchUiEvent;
    use openotch_platform::search::{
        ActionResult, ActionTarget, SearchAction, SearchActionEvent, SearchActionKind, UninstallVia,
    };

    let mut state = ios_state();
    state.catalog = BarCatalog::fixture();
    seed_search(&mut state, "aurora");
    let (action_tx, action_rx) = mpsc::sync_channel(2);
    state.search_action_tx = Some(action_tx);
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let name = state
        .search
        .selected_hit()
        .map(|hit| match &hit.target {
            ActionTarget::App { name, .. } => name.clone(),
            _ => hit.title.clone(),
        })
        .expect("selected app hit");
    let mut rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    rt.update(|state, _| {
        state.apply_search_event(SearchUiEvent::SelectAction(SearchActionKind::Uninstall));
    });
    rt.frame(0.0);
    let title = format!("Uninstall {name}?");
    let popup = element(&rt, "uninstall-confirm-popup");
    assert_eq!(popup.role, "dialog");
    assert_eq!(popup.label.as_deref(), Some(title.as_str()));
    assert_eq!(
        element(&rt, "uninstall-confirm-title").text.as_deref(),
        Some(title.as_str())
    );
    let no = element(&rt, "uninstall-confirm-no");
    let yes = element(&rt, "uninstall-confirm-yes");
    assert_eq!(no.label.as_deref(), Some("No"));
    assert_eq!(yes.label.as_deref(), Some("Yes"));
    assert!(no.focused, "No is the default focus");
    assert!(!yes.focused);
    assert_ne!(yes.fill, no.fill, "Yes is emphasised with the accent fill");
    assert_ne!(yes.fill, tokens::TRANSPARENT);
    assert!(
        element(&rt, "start-search-field").inert,
        "the surface behind the modal is inert"
    );
    let query_before = rt.state.search.query.clone();
    send(&mut rt, Key::Text(String::from("z")), Mods::default());
    assert_eq!(rt.state.search.query, query_before);
    assert!(rt.state.search.confirm_uninstall.is_some());

    let (x, y) = rt.find("uninstall-confirm-yes").expect("Yes button");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(rt.state.search.confirm_uninstall.is_none());
    let action_id = match action_rx.try_recv() {
        Ok(SearchActionCommand::Execute(request)) => {
            assert_eq!(request.action, SearchAction::Uninstall);
            assert!(
                request.id.0 > 0,
                "action ids are process-global and monotonic"
            );
            request.id
        }
        other => panic!("expected Execute uninstall, got {other:?}"),
    };
    assert!(rt.state.search.pending_action.is_some());
    let pending_label = format!("Removing {name}...");
    assert_eq!(
        element(&rt, "search-action-uninstall").label.as_deref(),
        Some(pending_label.as_str())
    );
    assert!(rt.state.flyout.is_open(), "the surface stays open");

    rt.update(|state, _| {
        state.apply_search_event(crate::search::action_event(SearchActionEvent::Finished {
            id: action_id,
            action: SearchAction::Uninstall,
            result: ActionResult::DoneUninstall(UninstallVia::Direct),
        }));
    });
    rt.frame(0.0);
    let notice = format!("Opened the uninstaller for {name}. Finish in its window.");
    assert!(
        rt.elements()
            .iter()
            .any(|element| element.text.as_deref() == Some(notice.as_str())),
        "exact honest notice is rendered"
    );
    assert!(rt.state.search.pending_action.is_none());
    assert_eq!(
        element(&rt, "search-action-uninstall").label.as_deref(),
        Some("Uninstall")
    );
    assert!(rt.state.flyout.is_open(), "surface stays open after finish");
}
