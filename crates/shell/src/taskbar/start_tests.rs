//! iOS Start, All apps, Search and footer tests.

use std::sync::mpsc;

use openotch_platform::recent::{FIXTURE_NOW_UNIX_SECS, RecentCommand};
use openotch_platform::taskbar::{
    AppId, CatalogCommand, CatalogEntry, CatalogLauncher, CatalogSnapshot,
};
use openotch_ui::rune::{ElementInfo, Env, Runtime};
use openotch_ui::theme::{PanelTokens, Theme};
use openotch_ui::tokens;

use super::flyout::{FlyoutKind, FlyoutState};
use super::model::{AppHit, BarApps, BarCatalog, BarRecent, BarTray};
use super::panels::PanelRoom;
use super::{BarState, StartFocus, StartPage, State};

const TEST_WIDTH: f32 = tokens::BAR_WIDTH * 2.0;

fn ios_state() -> BarState {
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
    assert!(has_text(&rt, "No pinned apps yet"));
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
fn spotlight_uses_search_all_dedupes_and_has_ios_geometry() {
    let mut state = ios_state();
    state.catalog = BarCatalog::fixture();
    state.set_search_text("note");
    assert_eq!(
        state.search_all("note"),
        vec![AppHit::Running(1), AppHit::Catalog(15)],
        "the aligned Notepad id dedupes and Sticky Notes follows"
    );
    let state = open_spotlight(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let (tx, rx) = mpsc::sync_channel(2);
    let mut state = state;
    state.catalog_tx = Some(tx);
    let rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let panel = element(&rt, "island-panel-search").rect;
    assert_eq!(panel[2], 420.0);
    assert_eq!(panel[3], 198.0, "100 chrome + 2 rows of 48 + 2 gap");
    let field = element(&rt, "search-field-row");
    assert_eq!(field.rect[3], 40.0);
    assert_eq!(field.radius, 20.0);
    assert_eq!(field.fill, tokens::BAR_GLASS_RAISED);
    let row = element(&rt, "search-result-1");
    assert_eq!(row.rect[3], 48.0);
    assert!(
        rt.elements()
            .iter()
            .any(|el| el.key.as_deref() == Some("search-result-catalog-15"))
    );
    assert!(
        rt.elements()
            .iter()
            .all(|el| el.key.as_deref() != Some("search-result-catalog-10"))
    );
    assert!(has_text(&rt, "2 results"));
    let mut rt = rt;
    press(&mut rt, "search-result-catalog-15");
    match rx.try_recv() {
        Ok(CatalogCommand::Launch { name, .. }) => assert_eq!(name, "Sticky Notes"),
        other => panic!("expected a catalog launch, got {other:?}"),
    }
    assert!(!rt.state.flyout.is_open());
    assert!(rx.try_recv().is_err());
}

#[test]
fn spotlight_empty_query_and_inline_query_copy() {
    let mut state = ios_state();
    state.catalog = BarCatalog::fixture();
    let state = open_spotlight(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    assert!(has_text(&rt, "Every open app"));
    assert_eq!(element(&rt, "island-panel-search").rect[3], 398.0);

    let mut state = ios_state();
    state.catalog = BarCatalog::fixture();
    state.set_search_text("note");
    assert_eq!(
        super::start::first_hit_focus(&state),
        Some(StartFocus::Hit(AppHit::Running(1)))
    );
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    assert_eq!(element(&rt, "island-panel-start").rect[2], 560.0);
    assert_eq!(element(&rt, "start-result-1").rect[3], 48.0);
    assert!(
        rt.elements()
            .iter()
            .any(|el| el.key.as_deref() == Some("start-result-catalog-15"))
    );

    let mut state = ios_state();
    state.catalog = BarCatalog::fixture();
    state.set_search_text("zzz");
    let state = open_start(state, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    let rt = runtime_sized(state, TEST_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT);
    assert!(has_text(&rt, "No apps match \"zzz\""));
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
    let mut state = ios_state();
    state.apps = apps;
    state.recent = recent;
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
