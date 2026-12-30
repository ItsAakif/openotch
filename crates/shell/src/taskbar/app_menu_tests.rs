//! App menu capabilities, jump-list resolution and menu placement tests.

use std::sync::mpsc;

use openotch_platform::taskbar::{
    AppEntry, AppId, AppJumpItem, AppJumpList, AppJumpSection, AppJumpTarget, AppMenuAction,
    AppMenuCommand, AppMenuEvent, AppWindow, AppsCommand, CatalogLauncher,
};
use openotch_ui::rune::{ElementInfo, Env, Runtime};
use openotch_ui::theme::Theme;
use openotch_ui::tokens;

use crate::config::TaskbarLayout;

use super::app_menu::{
    AppMenuUi, MAX_JUMP_ROWS, MAX_WINDOW_ROWS, capabilities, failure_notice,
    fixture_compact_jump_list, fixture_jump_list, fixture_long_jump_list, fixture_single_jump_list,
    resolve_jump_sections,
};
use super::model::{BarApps, BarCatalog, BarTray, MenuState};
use super::panels::app_menu_geometry;
use super::{BarMode, BarState, SearchAffordance, State, view};

fn app_entry(id: &str, name: &str, windows: &[(i64, &str, bool)]) -> AppEntry {
    AppEntry {
        id: AppId::new(id),
        name: String::from(name),
        pinned: false,
        running: !windows.is_empty(),
        foreground: false,
        windows: windows
            .iter()
            .map(|(hwnd, title, minimized)| AppWindow {
                hwnd: *hwnd,
                title: String::from(*title),
                monitor: String::from(r"\\.\display1"),
                minimized: *minimized,
            })
            .collect(),
        icon: None,
    }
}

fn menu_state(theme: Theme, width: f32, height: f32) -> BarState {
    let mut state = BarState {
        theme,
        mode: BarMode::Takeover,
        accent: match theme {
            Theme::Nthing => tokens::NOTHING_ACCENT,
            Theme::Haze => tokens::HAZE_ACCENT,
            Theme::Material => tokens::MATERIAL_SECONDARY,
            Theme::Ios => tokens::ACCENT_CYAN,
        },
        visibility: State::Shown,
        layout: TaskbarLayout::Centered,
        islands: theme != Theme::Nthing,
        apps: BarApps::fixture(),
        catalog: BarCatalog::fixture(),
        tray: BarTray::fixture(),
        edge_inset: if theme == Theme::Nthing {
            tokens::BAR_THEME_BOTTOM_MARGIN
        } else if theme == Theme::Material {
            0.0
        } else {
            tokens::BAR_ISLAND_MARGIN
        },
        bar_width: width,
        bar_height: height,
        search_affordance: SearchAffordance::Icon,
        taskbar_tray: theme != Theme::Nthing && theme != Theme::Material,
        clock_label: String::from("9:41"),
        date_label: String::from("Sunday, December 6"),
        clock_hhmm: u16::MAX,
        ..BarState::default()
    };
    state.sync_start_pins(&BarApps::fixture_base_start_pins());
    state
}

fn runtime(state: BarState) -> Runtime<BarState> {
    let (width, height) = (state.bar_width, state.bar_height);
    let mut rt = Runtime::new(state, view, (width, height), Env::new(true, 1.0));
    rt.frame(0.0);
    rt
}

fn element(rt: &Runtime<BarState>, key: &str) -> ElementInfo {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing {key}"))
}

fn has_key(rt: &Runtime<BarState>, key: &str) -> bool {
    rt.elements()
        .iter()
        .any(|element| element.key.as_deref() == Some(key))
}

fn press(rt: &mut Runtime<BarState>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

fn right_press(rt: &mut Runtime<BarState>, x: f32, y: f32) {
    rt.secondary_down(x, y);
    rt.secondary_up(x, y);
    rt.frame(0.0);
}

fn open_on(state: &mut BarState, index: usize, jump: AppJumpList) {
    let id = state.apps.snapshot.apps[index].id.clone();
    let name = state.apps.snapshot.apps[index].name.clone();
    let frame = super::islands::frame(state);
    state.app_menu = AppMenuUi {
        jump_app: Some(id.clone()),
        jump,
        requested: true,
    };
    state.menu = Some(MenuState {
        x: frame.middle.center_x(),
        y: frame.middle.y,
        app: Some(id),
    });
    let _ = name;
}

fn build_scene(name: &str, spec: openotch_ui::rune::AppSpec<BarState>) -> BarState {
    let mut state = BarState::default();
    let (_, build) = spec
        .scenes
        .iter()
        .find(|(scene, _)| *scene == name)
        .unwrap_or_else(|| panic!("missing scene {name}"));
    build(&mut state);
    state
}

#[test]
fn capabilities_enable_desktop_rows_and_disable_rows_without_a_window() {
    let exe = CatalogLauncher::Exe(std::path::PathBuf::from(r"C:\Apps\Sample.exe"));
    let lnk = CatalogLauncher::Shortcut(std::path::PathBuf::from(r"C:\Apps\Sample.lnk"));
    let aumid = CatalogLauncher::Aumid(String::from("Contoso.Sample_123!App"));
    let text = CatalogLauncher::Exe(std::path::PathBuf::from(r"C:\Apps\notes.txt"));

    let desktop = capabilities(Some(&exe), true);
    assert!(desktop.run_as_admin.is_enabled());
    assert!(desktop.open_file_location.is_enabled());
    assert!(desktop.properties.is_enabled());
    assert!(desktop.fit_to_screen.is_enabled());
    assert!(desktop.close_window.is_enabled());
    assert!(desktop.end_task.is_enabled());

    let shortcut = capabilities(Some(&lnk), false);
    assert!(shortcut.run_as_admin.is_enabled());
    assert!(shortcut.open_file_location.is_enabled());
    assert!(shortcut.properties.is_enabled());
    assert_eq!(
        shortcut.fit_to_screen.reason(),
        Some("This app has no open window")
    );
    assert_eq!(
        shortcut.close_window.reason(),
        Some("This app has no open window")
    );
    assert_eq!(
        shortcut.end_task.reason(),
        Some("This app has no running window")
    );

    let packaged = capabilities(Some(&aumid), false);
    assert_eq!(
        packaged.run_as_admin.reason(),
        Some("Only available for desktop apps")
    );
    assert_eq!(
        packaged.open_file_location.reason(),
        Some("This app has no file location available")
    );
    assert_eq!(
        packaged.properties.reason(),
        Some("Only available for desktop apps")
    );

    let unknown = capabilities(None, false);
    assert_eq!(
        unknown.run_as_admin.reason(),
        Some("This app's file location is unknown")
    );
    assert_eq!(
        unknown.open_file_location.reason(),
        Some("This app's file location is unknown")
    );
    assert_eq!(
        unknown.properties.reason(),
        Some("This app's file location is unknown")
    );
    assert_eq!(
        unknown.fit_to_screen.reason(),
        Some("This app has no open window")
    );
    assert_eq!(
        unknown.end_task.reason(),
        Some("This app has no running window")
    );

    let non_executable = capabilities(Some(&text), true);
    assert_eq!(
        non_executable.run_as_admin.reason(),
        Some("Only available for executable-like apps")
    );
    assert!(non_executable.properties.is_enabled());
}

#[test]
fn jump_sections_list_windows_then_bounded_app_sections() {
    let mut state = menu_state(Theme::Ios, 1920.0, 744.0);
    let app = app_entry(
        r"c:\windows\explorer.exe",
        "File Explorer",
        &[
            (102, "Projects", false),
            (103, "Downloads", true),
            (104, "Projects", false),
            (105, "Fourth", false),
        ],
    );
    state.app_menu = AppMenuUi {
        jump_app: Some(app.id.clone()),
        jump: fixture_jump_list(),
        requested: true,
    };
    let sections = resolve_jump_sections(&state, &app);
    assert_eq!(sections[0].title, "Windows");
    assert_eq!(sections[0].items.len(), MAX_WINDOW_ROWS);
    assert_eq!(sections[0].items[0].title, "Projects");
    assert_eq!(sections[0].items[1].title, "Downloads (minimized)");
    assert_eq!(sections[0].items[2].title, "Projects (2)");
    assert!(matches!(
        sections[0].items[0].action,
        super::MenuJumpAction::Window(102)
    ));
    let titles: Vec<&str> = sections.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(
        titles,
        vec!["Windows", "Projects", "Recent sessions", "Tasks"]
    );
    let total: usize = sections.iter().map(|s| s.items.len()).sum();
    assert!(total <= MAX_JUMP_ROWS, "bounded jump rows: {total}");
    assert!(sections.iter().skip(1).all(|section| {
        section
            .items
            .iter()
            .all(|item| matches!(item.action, super::MenuJumpAction::Launch(_)))
    }));

    // A cache belonging to another app never leaks rows into this menu.
    let other = app_entry(r"c:\apps\other.exe", "Other", &[]);
    assert!(resolve_jump_sections(&state, &other).is_empty());
    state.app_menu.open_for(&other.id);
    assert!(state.app_menu.sections_for(&app.id).is_empty());
    assert!(state.app_menu.sections_for(&other.id).is_empty());
}

#[test]
fn jump_sections_hide_empty_fixture_sections_and_bound_worker_data() {
    let mut state = menu_state(Theme::Nthing, 1920.0, 744.0);
    let app = app_entry("fixture", "Fixture", &[]);
    state.app_menu = AppMenuUi {
        jump_app: Some(app.id.clone()),
        jump: AppJumpList {
            sections: vec![
                AppJumpSection {
                    title: String::from("Empty"),
                    items: Vec::new(),
                },
                AppJumpSection {
                    title: String::from("Big"),
                    items: (0..10)
                        .map(|index| AppJumpItem {
                            title: format!("Item {index}"),
                            target: AppJumpTarget::Path(std::path::PathBuf::from(format!(
                                r"C:\Projects\item-{index}.md"
                            ))),
                        })
                        .collect(),
                },
            ],
            unavailable: None,
        },
        requested: true,
    };
    let sections = resolve_jump_sections(&state, &app);
    assert_eq!(sections.len(), 1);
    assert_eq!(sections[0].title, "Big");
    assert!(sections[0].items.len() <= MAX_JUMP_ROWS);

    let compact = fixture_compact_jump_list();
    assert_eq!(compact.sections.len(), 2);
    assert!(
        compact
            .sections
            .iter()
            .all(|section| !section.items.is_empty())
    );
    let long = fixture_long_jump_list();
    assert!(long.sections.len() > compact.sections.len());
}

#[test]
fn failure_notice_names_the_action_and_reason() {
    use openotch_platform::taskbar::AppMenuActionKind;
    assert_eq!(
        failure_notice(AppMenuActionKind::RunAsAdmin, "UAC was dismissed"),
        "Could not run as administrator: UAC was dismissed"
    );
    assert_eq!(
        failure_notice(AppMenuActionKind::EndTask, "protected process"),
        "Could not end the task: protected process"
    );
    assert_eq!(
        failure_notice(AppMenuActionKind::OpenFileLocation, "missing"),
        "Could not open the file location: missing"
    );
    assert_eq!(
        failure_notice(AppMenuActionKind::Properties, "missing"),
        "Could not open properties: missing"
    );
    assert_eq!(
        failure_notice(AppMenuActionKind::FitToScreen, "closed"),
        "Could not fit the window to the screen: closed"
    );
    assert_eq!(
        failure_notice(AppMenuActionKind::CloseWindow, "closed"),
        "Could not close the window: closed"
    );
    assert_eq!(
        failure_notice(AppMenuActionKind::Launch, "gone"),
        "Could not open the item: gone"
    );
}

#[test]
fn menu_placement_caps_height_to_the_room_above_the_anchor_and_clamps_x() {
    let state = menu_state(Theme::Material, 1920.0, 744.0);
    let panel = state.tokens().panel();
    let empty: Vec<super::ResolvedJumpSection> = Vec::new();
    let left = app_menu_geometry(&state, &panel, &empty, 2.0, 600.0);
    assert_eq!(left.x, 0.0, "a left-edge anchor clamps the menu to x = 0");
    let right = app_menu_geometry(&state, &panel, &empty, 1918.0, 600.0);
    assert_eq!(
        right.x,
        1920.0 - panel.jump.width,
        "a right-edge anchor keeps the whole menu on screen"
    );
    assert!(!left.scrolls, "eight rows fit above the anchor at 744");
    let expected = left.content_height + panel.jump.padding * 2.0;
    assert!((left.height - expected).abs() <= 0.01);
    assert!(
        (left.y - (600.0 - tokens::BAR_PANEL_ANCHOR_GAP - left.height)).abs() <= 0.01,
        "the popup bottom sits one anchor gap above the anchor"
    );
    assert!(left.y >= 0.0);

    // A low anchor near the top of the overlay caps the height and scrolls.
    let low = app_menu_geometry(&state, &panel, &empty, 960.0, 400.0);
    assert!(low.scrolls, "eight 48 pt rows overflow 400 pt minus gaps");
    assert!((low.height - (400.0 - 2.0 * tokens::BAR_PANEL_GAP)).abs() <= 0.01);
    assert!((low.y - tokens::BAR_PANEL_GAP).abs() <= 0.01);
    assert!(low.y + low.height <= 400.0 - tokens::BAR_PANEL_ANCHOR_GAP + 0.01);

    // The long fixture list scrolls on the tall-row Material theme while the
    // compact fixture fits.
    let visible = state.apps.ordered();
    let app = &state.apps.snapshot.apps[visible[0]];
    let mut long_state = state.clone();
    long_state.app_menu = AppMenuUi {
        jump_app: Some(app.id.clone()),
        jump: fixture_long_jump_list(),
        requested: true,
    };
    let long_sections = resolve_jump_sections(&long_state, app);
    let long = app_menu_geometry(&long_state, &panel, &long_sections, 960.0, 688.0);
    assert!(
        long.scrolls,
        "the long jump list overflows 744 pt on Material"
    );
    assert!(long.height <= 688.0);
    assert!(long.y >= 0.0);
    // Material's compact two-section fixture still exceeds the room above the
    // plate and scrolls; the single-section fixture used by its scene fits.
    let mut compact_state = state.clone();
    compact_state.app_menu = AppMenuUi {
        jump_app: Some(app.id.clone()),
        jump: fixture_compact_jump_list(),
        requested: true,
    };
    let compact_sections = resolve_jump_sections(&compact_state, app);
    let compact = app_menu_geometry(&compact_state, &panel, &compact_sections, 960.0, 684.0);
    assert!(
        compact.scrolls,
        "two one-item sections plus two windows overflow 668"
    );
    let mut single_state = state.clone();
    single_state.app_menu = AppMenuUi {
        jump_app: Some(app.id.clone()),
        jump: fixture_single_jump_list(),
        requested: true,
    };
    let notepad = app_entry(
        r"c:\windows\system32\notepad.exe",
        "Notepad",
        &[(101, "Untitled - Notepad", false)],
    );
    let single_sections = resolve_jump_sections(&single_state, &notepad);
    let single = app_menu_geometry(&single_state, &panel, &single_sections, 960.0, 684.0);
    assert!(
        !single.scrolls,
        "the Material scene fixture fits the 668 pt room at 1080p: height {} vs room",
        single.height
    );
    let at_150 = app_menu_geometry(&single_state, &panel, &single_sections, 960.0, 660.0);
    assert!(
        !at_150.scrolls,
        "the Material scene fixture also fits the 644 pt room at 150%: {}",
        at_150.height
    );
}

#[test]
fn disabled_menu_rows_name_their_reason_and_ignore_presses() {
    let mut state = menu_state(Theme::Material, 1920.0, 744.0);
    let index = 2; // Calculator, packaged AUMID
    {
        let app = &mut state.apps.snapshot.apps[index];
        app.windows.clear();
        app.running = false;
        app.foreground = false;
    }
    open_on(&mut state, index, AppJumpList::default());
    let (command_tx, command_rx) = mpsc::sync_channel(4);
    state.app_menu_tx = Some(command_tx);
    let mut rt = runtime(state);
    for (key, reason) in [
        ("app-menu-runas", "Only available for desktop apps"),
        (
            "app-menu-location",
            "This app has no file location available",
        ),
        ("app-menu-properties", "Only available for desktop apps"),
        ("app-menu-fit", "This app has no open window"),
        ("app-menu-close", "This app has no open window"),
        ("app-menu-endtask", "This app has no running window"),
    ] {
        let row = element(&rt, key);
        assert!(!row.focusable, "{key} is not focusable when disabled");
        let label = row.label.unwrap_or_default();
        assert!(
            label.contains(reason),
            "{key} names its honest reason: {label:?} missing {reason:?}"
        );
        press(&mut rt, key);
        assert!(
            rt.state.menu.is_some(),
            "{key}: a disabled row never fires an action"
        );
        assert!(command_rx.try_recv().is_err(), "{key}: no worker command");
    }
    let dock = element(&rt, "app-menu-pin-dock");
    assert!(dock.focusable, "Pin to the dock stays enabled");
    let start = element(&rt, "app-menu-pin-start");
    assert!(start.focusable, "Pin to Start stays enabled");
}

#[test]
fn packaged_app_with_a_window_allows_window_rows_and_disables_file_rows() {
    let mut state = menu_state(Theme::Ios, 1920.0, 744.0);
    open_on(&mut state, 2, AppJumpList::default()); // Calculator has a window
    let rt = runtime(state);
    assert!(!element(&rt, "app-menu-runas").focusable);
    assert!(!element(&rt, "app-menu-location").focusable);
    assert!(!element(&rt, "app-menu-properties").focusable);
    assert!(element(&rt, "app-menu-fit").focusable);
    assert!(element(&rt, "app-menu-close").focusable);
    assert!(element(&rt, "app-menu-endtask").focusable);
}

#[test]
fn right_click_opens_the_app_menu_on_every_taskbar_theme() {
    // Islands themes: right-click the first visible slot's resting centre.
    for theme in [Theme::Ios, Theme::Material, Theme::Haze] {
        let mut state = menu_state(theme, 1920.0, 744.0);
        state.apps = BarApps::fixture();
        state.sync_start_pins(&BarApps::fixture_base_start_pins());
        let frame = super::islands::frame(&state);
        let visible = state.apps.ordered();
        let x = super::islands::middle_slot_center(&state, frame.middle, 0, visible.len());
        let y = frame.middle.y + frame.middle.height / 2.0;
        let mut rt = runtime(state);
        rt.frame(0.0);
        right_press(&mut rt, x, y);
        let menu = rt
            .state
            .menu
            .as_ref()
            .unwrap_or_else(|| panic!("{theme:?} menu"));
        assert_eq!(
            menu.app.as_ref(),
            Some(&rt.state.apps.snapshot.apps[visible[0]].id),
            "{theme:?} right-click targets the app under the pointer"
        );
        assert!(has_key(&rt, "app-menu"), "{theme:?} draws the app menu");
        assert!(
            !has_key(&rt, "bar-context-menu"),
            "{theme:?}: not the bar menu"
        );
        assert_eq!(rt.state.hovered, None, "{theme:?} clears hover");
    }

    // Nothing capsule: right-click one app plate.
    {
        let mut state = menu_state(Theme::Nthing, 1920.0, 744.0);
        state.islands = false;
        let mut rt = runtime(state);
        rt.frame(0.0);
        let (x, y) = rt
            .find(r"bar-app-c:\windows\system32\notepad.exe")
            .expect("Nothing app plate");
        right_press(&mut rt, x, y);
        let menu = rt.state.menu.as_ref().expect("Nothing app menu");
        assert_eq!(
            menu.app.as_ref().map(|id| id.as_str()),
            Some(r"c:\windows\system32\notepad.exe")
        );
        assert!(has_key(&rt, "app-menu"));
        assert!(!has_key(&rt, "bar-context-menu"));
    }

    // Legacy bodies (Material and Nothing without islands).
    for theme in [Theme::Material, Theme::Nthing] {
        let mut state = menu_state(theme, 1920.0, 1080.0);
        state.islands = false;
        let mut rt = runtime(state);
        rt.frame(0.0);
        let (x, y) = rt
            .find(r"bar-app-c:\windows\system32\notepad.exe")
            .unwrap_or_else(|| panic!("{theme:?} app target"));
        right_press(&mut rt, x, y);
        let menu = rt
            .state
            .menu
            .as_ref()
            .unwrap_or_else(|| panic!("{theme:?} legacy menu"));
        assert_eq!(
            menu.app.as_ref().map(|id| id.as_str()),
            Some(r"c:\windows\system32\notepad.exe"),
            "{theme:?} legacy app right-click"
        );
        assert!(has_key(&rt, "app-menu"), "{theme:?} legacy menu draws");
        assert!(!has_key(&rt, "bar-context-menu"));
    }

    // Legacy iOS dock strip: right-click one painted dock tile.
    {
        let mut state = menu_state(Theme::Ios, 1920.0, 1080.0);
        state.islands = false;
        state.edge_inset = 0.0;
        state.taskbar_tray = false;
        let mut rt = runtime(state);
        rt.frame(0.0);
        let (x, y) = rt.find("bar-ios-apps").expect("legacy dock hit strip");
        right_press(&mut rt, x, y);
        assert!(
            rt.state
                .menu
                .as_ref()
                .is_some_and(|menu| menu.app.is_some()),
            "legacy iOS dock opens an app menu"
        );
        assert!(has_key(&rt, "app-menu"));
    }
}

#[test]
fn menu_actions_queue_pin_runas_launch_and_window_activation() {
    let mut state = menu_state(Theme::Ios, 1920.0, 744.0);
    open_on(&mut state, 0, fixture_jump_list());
    let (command_tx, command_rx) = mpsc::sync_channel(8);
    let (apps_tx, apps_rx) = mpsc::sync_channel(8);
    let (start_tx, start_rx) = mpsc::channel();
    state.app_menu_tx = Some(command_tx);
    state.apps_tx = Some(apps_tx);
    state.start_pins_tx = Some(start_tx);
    let mut rt = runtime(state);
    rt.frame(0.0);
    let explorer = rt.state.apps.snapshot.apps[0].id.clone();
    let expected_launcher = Some(CatalogLauncher::Exe(std::path::PathBuf::from(
        r"C:\Windows\explorer.exe",
    )));

    // Pin to Start flips and persists through the Start pin relay.
    assert!(!rt.state.is_start_pinned(&explorer));
    press(&mut rt, "app-menu-pin-start");
    assert!(rt.state.is_start_pinned(&explorer));
    assert_eq!(
        start_rx.try_recv(),
        Ok(vec![
            String::from(r"c:\windows\system32\notepad.exe"),
            String::from(r"c:\openotch\apps\media player.exe"),
            String::from(r"c:\windows\explorer.exe"),
        ]),
        "the Start pin relay receives the full existing list plus File Explorer"
    );
    assert!(rt.state.menu.is_none(), "pin toggles close the menu");
    assert!(rt.state.search.is_start_pinned(&explorer));

    // Run as administrator closes the menu and posts one worker command.
    rt.update(|state, _tx| open_on(state, 0, fixture_jump_list()));
    rt.frame(0.0);
    press(&mut rt, "app-menu-runas");
    match command_rx.try_recv() {
        Ok(AppMenuCommand::Perform {
            app,
            launcher,
            hwnds,
            action,
        }) => {
            assert_eq!(app, explorer);
            assert_eq!(launcher, expected_launcher);
            assert_eq!(
                hwnds,
                vec![102, 103],
                "every app window is forwarded in foreground-first order"
            );
            assert_eq!(action, AppMenuAction::RunAsAdmin);
        }
        other => panic!("expected one RunAsAdmin command, got {other:?}"),
    }
    assert!(rt.state.menu.is_none());

    // End task forwards every candidate window of the app, not just the first.
    rt.update(|state, _tx| open_on(state, 0, fixture_jump_list()));
    rt.frame(0.0);
    press(&mut rt, "app-menu-endtask");
    match command_rx.try_recv() {
        Ok(AppMenuCommand::Perform {
            app, hwnds, action, ..
        }) => {
            assert_eq!(app, explorer);
            assert_eq!(hwnds, vec![102, 103]);
            assert_eq!(action, AppMenuAction::EndTask);
        }
        other => panic!("expected one EndTask command, got {other:?}"),
    }
    assert!(rt.state.menu.is_none());

    // A platform jump row launches its validated target through the worker.
    rt.update(|state, _tx| open_on(state, 0, fixture_jump_list()));
    rt.frame(0.0);
    press(&mut rt, "app-menu-jump-2");
    match command_rx.try_recv() {
        Ok(AppMenuCommand::Perform { action, .. }) => match action {
            AppMenuAction::Launch(AppJumpTarget::Path(path)) => {
                assert!(
                    path.to_string_lossy().contains("Q4 planning board.md"),
                    "the first platform jump row carries its fixture target: {path:?}"
                );
            }
            other => panic!("expected a launch action, got {other:?}"),
        },
        other => panic!("expected one launch command, got {other:?}"),
    }
    assert!(rt.state.menu.is_none());

    // A window jump row activates the exact window handle through the app worker.
    rt.update(|state, _tx| open_on(state, 0, fixture_jump_list()));
    rt.frame(0.0);
    press(&mut rt, "app-menu-jump-0");
    match apps_rx.try_recv() {
        Ok(AppsCommand::Activate { app, hwnd }) => {
            assert_eq!(app, explorer);
            assert_eq!(hwnd, 102);
        }
        other => panic!("expected one window activation, got {other:?}"),
    }
    assert!(rt.state.menu.is_none());
}

#[test]
fn missing_and_stopped_action_channels_leave_honest_notices() {
    let mut state = menu_state(Theme::Material, 1920.0, 744.0);
    open_on(&mut state, 0, AppJumpList::default());
    let mut rt = runtime(state);
    rt.frame(0.0);
    press(&mut rt, "app-menu-properties");
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("App actions are unavailable in this run")
    );
    assert!(rt.state.menu.is_none());

    let mut busy = menu_state(Theme::Material, 1920.0, 744.0);
    open_on(&mut busy, 0, AppJumpList::default());
    let (tx, _rx) = mpsc::sync_channel(1);
    tx.try_send(AppMenuCommand::Shutdown).expect("fill queue");
    busy.app_menu_tx = Some(tx);
    let mut rt = runtime(busy);
    rt.frame(0.0);
    press(&mut rt, "app-menu-fit");
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("The app action worker is busy")
    );

    let mut stopped = menu_state(Theme::Material, 1920.0, 744.0);
    open_on(&mut stopped, 0, AppJumpList::default());
    let (tx, rx) = mpsc::sync_channel(1);
    drop(rx);
    stopped.app_menu_tx = Some(tx);
    let mut rt = runtime(stopped);
    rt.frame(0.0);
    press(&mut rt, "app-menu-close");
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("The app action worker has stopped")
    );
}

#[test]
fn worker_events_accept_only_the_open_menu_and_report_failed_actions() {
    let mut state = menu_state(Theme::Ios, 1920.0, 744.0);
    let explorer = state.apps.snapshot.apps[0].id.clone();
    open_on(&mut state, 0, AppJumpList::default());
    let list = AppJumpList {
        sections: fixture_jump_list().sections,
        unavailable: None,
    };
    assert!(state.apply_app_menu_event(AppMenuEvent::JumpList {
        app: explorer.clone(),
        list: list.clone(),
    }));
    assert!(!state.apply_app_menu_event(AppMenuEvent::JumpList {
        app: explorer.clone(),
        list,
    }));
    assert!(!state.apply_app_menu_event(AppMenuEvent::JumpList {
        app: AppId::new("other"),
        list: fixture_jump_list(),
    }));
    state.menu = None;
    assert!(!state.apply_app_menu_event(AppMenuEvent::JumpList {
        app: explorer,
        list: fixture_jump_list(),
    }));
    assert!(
        !state.app_menu.requested,
        "a jump list answered after the menu closed clears its request guard so reopening retries"
    );
    let failed = AppMenuEvent::Finished {
        app: state.apps.snapshot.apps[0].id.clone(),
        action: openotch_platform::taskbar::AppMenuActionKind::EndTask,
        result: Err(String::from("explorer.exe is a protected Windows process")),
    };
    assert!(state.apply_app_menu_event(failed.clone()));
    assert_eq!(
        state.notice.as_deref(),
        Some("Could not end the task: explorer.exe is a protected Windows process")
    );
    assert!(
        !state.apply_app_menu_event(failed),
        "same notice is idempotent"
    );
    assert!(!state.apply_app_menu_event(AppMenuEvent::Finished {
        app: state.apps.snapshot.apps[0].id.clone(),
        action: openotch_platform::taskbar::AppMenuActionKind::FitToScreen,
        result: Ok(()),
    }));
}

#[test]
fn finished_roster_changing_actions_request_a_roster_refresh() {
    use openotch_platform::taskbar::AppMenuActionKind;

    let mut state = menu_state(Theme::Ios, 1920.0, 744.0);
    let app = state.apps.snapshot.apps[0].id.clone();
    for action in [AppMenuActionKind::EndTask, AppMenuActionKind::CloseWindow] {
        state.apps.requested = true;
        let finished = AppMenuEvent::Finished {
            app: app.clone(),
            action,
            result: Ok(()),
        };
        assert!(
            state.apply_app_menu_event(finished.clone()),
            "{action:?} clears the per-showing guard"
        );
        assert!(
            !state.apps.requested,
            "{action:?} asks the next poll for one fresh roster"
        );
        assert!(
            !state.apply_app_menu_event(finished),
            "{action:?} is idempotent while the refresh is already pending"
        );
    }

    // Window-state actions leave the roster guard alone and change nothing.
    state.apps.requested = true;
    assert!(!state.apply_app_menu_event(AppMenuEvent::Finished {
        app: app.clone(),
        action: AppMenuActionKind::FitToScreen,
        result: Ok(()),
    }));
    assert!(state.apps.requested);

    // The next visible poll consumes the cleared guard with one Refresh.
    let (apps_tx, apps_rx) = mpsc::sync_channel(4);
    state.apps_tx = Some(apps_tx);
    state.apps.requested = false;
    let (hour, minute, _) = openotch_platform::clock::now_hms();
    state.set_clock(hour, minute);
    state.tray.requested = true;
    let mut tx = openotch_ui::rune::Tx::default();
    let _ = super::poll(&mut state, 0.0, &mut tx);
    assert_eq!(apps_rx.try_recv(), Ok(AppsCommand::Refresh));
    assert!(state.apps.requested, "the poll re-arms the guard");
    let _ = super::poll(&mut state, 0.0, &mut tx);
    assert!(
        apps_rx.try_recv().is_err(),
        "an armed guard sends no second refresh"
    );

    // A failed action still surfaces its notice and leaves the guard alone.
    state.apps.requested = true;
    assert!(state.apply_app_menu_event(AppMenuEvent::Finished {
        app: app.clone(),
        action: AppMenuActionKind::EndTask,
        result: Err(String::from("explorer.exe is a protected Windows process")),
    }));
    assert_eq!(
        state.notice.as_deref(),
        Some("Could not end the task: explorer.exe is a protected Windows process")
    );
    assert!(state.apps.requested);
}

#[test]
fn opening_the_app_menu_closes_transients_hover_and_preview() {
    let mut state = menu_state(Theme::Material, 1920.0, 744.0);
    let id = state.apps.snapshot.apps[0].id.clone();
    let (command_tx, _command_rx) = mpsc::sync_channel(4);
    state.app_menu_tx = Some(command_tx);
    state.hovered = Some(0);
    state.pointer_x = Some(120.0);
    state.flyout = super::flyout::FlyoutState::open(
        super::flyout::FlyoutKind::Start,
        super::geometry::Rect::new(0.0, 0.0, 40.0, 40.0),
    );
    assert!(state.open_app_menu(id.clone(), 300.0, 420.0));
    assert_eq!(
        state.menu.as_ref().and_then(|menu| menu.app.as_ref()),
        Some(&id)
    );
    assert_eq!(state.hovered, None);
    assert_eq!(state.pointer_x, None);
    assert!(!state.flyout.is_open());
    assert!(state.preview_hover.is_none());
    assert!(state.preview_state.active_timer().is_none());
    assert_eq!(state.app_menu.jump_app.as_ref(), Some(&id));
    assert!(state.app_menu.requested);
}

#[test]
fn app_menu_scenes_fit_the_canvas_and_show_sections_or_disabled_rows() {
    // iOS islands menu: full fixture jump list with sections and standard rows.
    let ios = build_scene("taskbar-islands-menu", super::scenes::island_app_spec());
    let mut rt = runtime(ios);
    rt.frame(0.0);
    let menu = element(&rt, "app-menu").rect;
    assert!(menu[1] >= 0.0 && menu[1] + menu[3] <= tokens::BAR_ISLAND_WINDOW_HEIGHT + 0.5);
    for key in [
        "app-menu-header",
        "app-menu-section-0",
        "app-menu-section-1",
        "app-menu-section-2",
        "app-menu-section-3",
        "app-menu-jump-0",
        "app-menu-runas",
        "app-menu-endtask",
    ] {
        assert!(has_key(&rt, key), "iOS app menu scene draws {key}");
    }

    // Disabled iOS scene: packaged app without a window greys the file rows
    // and the window rows.
    let disabled = build_scene(
        "taskbar-islands-app-menu-disabled",
        super::scenes::island_app_spec(),
    );
    let rt = runtime(disabled);
    for key in [
        "app-menu-runas",
        "app-menu-location",
        "app-menu-properties",
        "app-menu-fit",
        "app-menu-close",
        "app-menu-endtask",
    ] {
        assert!(!element(&rt, key).focusable, "disabled scene {key}");
    }
    assert!(element(&rt, "app-menu-pin-dock").focusable);

    // Material long menu: fits the canvas and scrolls inside a bounded height.
    let long = build_scene(
        "taskbar-material-islands-menu-long",
        super::scenes::island_app_spec(),
    );
    let mut rt = runtime(long);
    rt.frame(0.0);
    let menu = element(&rt, "app-menu").rect;
    assert!(
        menu[1] >= -0.01 && menu[1] + menu[3] <= tokens::BAR_ISLAND_WINDOW_HEIGHT + 0.5,
        "the long Material menu stays inside the overlay: {menu:?}"
    );
    assert!(
        rt.elements()
            .iter()
            .any(|element| element.key.is_none() && element.scroll_axes[1]),
        "the bounded long menu body scrolls vertically"
    );

    // Legacy Material + Nothing scenes draw the app menu with their own skins.
    let legacy = build_scene("taskbar-material-menu", super::scenes::app_spec());
    let rt = runtime(legacy);
    assert_eq!(
        element(&rt, "app-menu").radius,
        tokens::M3E_MENU_RADIUS,
        "the Material menu wears the 16 pt large shape"
    );
    assert!(has_key(&rt, "app-menu-runas"));
    let nothing = build_scene("taskbar-nothing-menu", super::scenes::nthing_app_spec());
    let rt = runtime(nothing);
    assert_eq!(
        element(&rt, "app-menu").radius,
        tokens::NOTHING_RADIUS_PANEL
    );
    assert!(has_key(&rt, "app-menu-header"));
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
        assert!(has_key(&rt, key), "Nothing app menu scene draws {key}");
    }
}
