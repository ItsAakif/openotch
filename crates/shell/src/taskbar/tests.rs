//! Bar state, model and view tests.

use std::sync::mpsc;

use openotch_platform::media::{MediaCommand, MediaSnapshot};
use openotch_platform::notifications::{NotificationCommand, NotificationSnapshot};
use openotch_platform::power::{PowerAction, PowerResult};
use openotch_platform::taskbar::AppsCommand;
use openotch_ui::ios_tokens;
use openotch_ui::rune::{App, ElementInfo, Env, Runtime, WindowBackdrop};
use openotch_ui::theme::{Theme, ThemeTokens};
use openotch_ui::tokens;

use crate::config::TaskbarLayout;

use super::flyout::FlyoutState;
use super::model::{BarApps, BarTray};
use super::state::Event;
use super::view::{app_plan, slide_offset};
use super::{
    BarMode, BarState, DockSize, ShellAction, State, app_spec, islands_resting_height,
    reserves_space, resting_height, step, view,
};

/// A deterministic state for one theme.
fn bar(theme: Theme) -> BarState {
    let accent = if theme == Theme::Nthing {
        tokens::NOTHING_ACCENT
    } else {
        tokens::ACCENT_CYAN
    };
    BarState {
        theme,
        accent,
        visibility: State::Shown,
        apps: BarApps::fixture(),
        tray: BarTray::fixture(),
        edge_inset: tokens::BAR_BOTTOM_MARGIN,
        // Legacy single-body tests keep the compact icon affordance.
        search_affordance: super::SearchAffordance::Icon,
        ..BarState::default()
    }
}

/// A deterministic dock-local hover point inside the warped second tile.
fn dock_hover_pointer(state: &BarState) -> f32 {
    let metrics = super::view::dock_metrics(state);
    let tile = state.dock_size.tile();
    let pitch = tile + tile * tokens::BAR_DOCK_GAP_FACTOR;
    super::geometry::dock_overflow_margin(&metrics)
        + metrics.side_pad
        + super::geometry::dock_painted_center(&metrics, pitch, tile, pitch + tile / 2.0)
}

/// A runtime sized for the bar canvas and its context menu.
fn runtime(state: BarState) -> Runtime<BarState> {
    Runtime::new(
        state,
        view,
        (tokens::BAR_WIDTH, tokens::BAR_WINDOW_HEIGHT + 40.0),
        Env::new(true, 1.0),
    )
}

/// Press one keyed element.
fn press(rt: &mut Runtime<BarState>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

/// One laid-out element with a key.
fn element(rt: &Runtime<BarState>, key: &str) -> ElementInfo {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing {key}"))
}

/// The stable identity key of snapshot app `index`.
fn app_key(state: &BarState, index: usize) -> String {
    format!("bar-app-{}", state.apps.snapshot.apps[index].id)
}

#[test]
fn the_visibility_machine_has_one_path_per_mode() {
    // Off shows, hides silently and toggles.
    assert_eq!(step(State::Off, Event::Show, false).0, State::Shown);
    assert_eq!(step(State::Off, Event::Hide, false).0, State::Off);
    assert_eq!(step(State::Off, Event::Toggle, false).0, State::Shown);
    assert!(!step(State::Off, Event::Hide, false).1.changed);
    assert!(!step(State::Off, Event::Hide, false).1.visible);

    // A visible bar only peeks when auto-hide is on.
    assert_eq!(
        step(State::Shown, Event::Hover(false), false).0,
        State::Shown
    );
    assert_eq!(step(State::Shown, Event::Hover(false), true).0, State::Peek);
    assert_eq!(step(State::Peek, Event::Hover(true), true).0, State::Shown);
    assert_eq!(step(State::Peek, Event::Hover(false), true).0, State::Peek);

    // Hide and Toggle always end hidden, from either visible state.
    for state in [State::Shown, State::Peek] {
        assert_eq!(step(state, Event::Hide, false).0, State::Off);
        assert_eq!(step(state, Event::Toggle, true).0, State::Off);
        assert!(!step(state, Event::Hide, false).1.visible);
    }
    assert_eq!(step(State::Shown, Event::Show, true).0, State::Shown);
}

#[test]
fn pinned_apps_come_first_and_the_fixture_is_deterministic() {
    let first = BarApps::fixture();
    let second = BarApps::fixture();
    assert_eq!(first.snapshot, second.snapshot);
    assert_eq!(first.snapshot.apps.len(), 6);
    assert_eq!(first.snapshot.running_count(), 6);
    assert_eq!(first.snapshot.pinned_count(), 2);

    let order = first.ordered();
    assert_eq!(order, vec![1, 3, 0, 2, 4, 5]);
    assert_eq!(first.snapshot.apps[order[0]].name, "Notepad");
    assert_eq!(first.snapshot.apps[order[1]].name, "Media Player");
    assert!(
        first.snapshot.apps.iter().any(|app| app.icon.is_none()),
        "one fixture app exercises the monogram fallback"
    );
}

#[test]
fn every_theme_draws_the_same_ordered_targets() {
    for theme in [Theme::Ios, Theme::Material, Theme::Nthing] {
        let expected = ThemeTokens::for_theme(theme).bar();
        let state = bar(theme);
        let (visible, _) = super::view::app_plan(&state);
        let mut rt = runtime(state);
        rt.frame(0.0);

        let body = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("bar-body"))
            .unwrap_or_else(|| panic!("{theme:?} must draw a body"));
        let expected_height = if theme == Theme::Ios {
            tokens::BAR_MAX_HEIGHT
        } else {
            expected.height
        };
        assert!(
            (body.rect[3] - expected_height).abs() < 0.6,
            "{theme:?} body must be {expected_height} pt, got {:?}",
            body.rect
        );

        for index in visible {
            let key = app_key(&rt.state, index);
            let target = rt
                .elements()
                .into_iter()
                .find(|element| element.key.as_deref() == Some(key.as_str()))
                .unwrap_or_else(|| panic!("{theme:?} must draw {key}"));
            assert_eq!(target.role, "button", "{theme:?} {key} role");
            // iOS dock icons are paint-only; the strip is the single focusable
            // and hit region that maps pointer x to an index.
            if theme != Theme::Ios {
                assert!(target.focusable, "{theme:?} {key} focusable");
            } else {
                assert!(!target.focusable, "iOS dock {key} must be paint-only");
            }
            assert!(
                target
                    .label
                    .as_deref()
                    .is_some_and(|label| !label.is_empty()),
                "{theme:?} {key} must have an accessible label"
            );
        }

        let first = rt
            .elements()
            .into_iter()
            .find(|element| {
                element
                    .key
                    .as_deref()
                    .is_some_and(|key| key.starts_with("bar-app-"))
            })
            .expect("first target");
        assert!(
            first
                .label
                .as_deref()
                .is_some_and(|label| label.starts_with("Notepad:")),
            "{theme:?} first target is the pinned app, got {:?}",
            first.label
        );
    }
}

#[test]
fn nothing_never_falls_back_to_a_letter_monogram() {
    let mut rt = runtime(bar(Theme::Nthing));
    rt.frame(0.0);
    // The fixture's no-icon app is "Design Review Studio"; a monogram fallback
    // would draw a lone "D". Nthing must draw the neutral folder glyph instead.
    assert!(
        rt.elements()
            .iter()
            .all(|element| element.text.as_deref() != Some("D")),
        "Nthing must never draw a letter monogram"
    );
}

#[test]
fn every_legacy_theme_magnifies_the_hovered_app_on_bar_magnify_motion() {
    for theme in [Theme::Material, Theme::Nthing] {
        let mut rt = runtime(bar(theme));
        rt.frame(0.0);
        let first_key = app_key(&rt.state, 1);
        let (x, y) = rt.find(&first_key).expect("first app target");
        rt.pointer_move(x, y);
        rt.frame(0.0);
        assert_eq!(
            rt.state.hovered,
            Some(1),
            "{theme:?} tracks the hovered app"
        );
        let start = element(&rt, &first_key).scale;
        assert!(
            start < tokens::BAR_MAGNIFY,
            "{theme:?} starts below the magnified scale: {start}"
        );
        for _ in 0..90 {
            rt.frame(1.0 / 120.0);
        }
        let settled = element(&rt, &first_key).scale;
        assert!(
            (settled - tokens::BAR_MAGNIFY).abs() <= 0.005,
            "{theme:?} lands on BAR_MAGNIFY, got {settled}"
        );
        let other = rt
            .elements()
            .into_iter()
            .find(|element| {
                element.key.as_deref().is_some_and(|key| {
                    key.starts_with("bar-app-")
                        && !key.starts_with("bar-app-hover-")
                        && key != first_key
                })
            })
            .unwrap_or_else(|| panic!("{theme:?} draws another app target"));
        assert!(
            (other.scale - 1.0).abs() <= 0.001,
            "{theme:?} keeps unhovered targets at rest: {}",
            other.scale
        );
    }
}

#[test]
fn pressing_an_app_sends_one_activation() {
    let (tx, rx) = mpsc::sync_channel(4);
    let mut state = bar(Theme::Ios);
    state.apps_tx = Some(tx);
    let mut rt = runtime(state);
    rt.frame(0.0);
    // iOS icons are paint-only: the strip maps the pointer x to an index, so
    // move the pointer over the tile before pressing.
    let key = app_key(&rt.state, 1);
    let (x, y) = rt.find(&key).expect("first app tile");
    rt.pointer_move(x, y);
    rt.frame(0.0);
    // Notepad is snapshot entry 1 but draws first because it is pinned.
    press(&mut rt, &key);
    assert_eq!(
        rx.try_recv(),
        Ok(AppsCommand::Activate {
            app: openotch_platform::taskbar::AppId::new(r"c:\windows\system32\notepad.exe"),
            hwnd: 101,
        })
    );
    assert!(
        rx.try_recv().is_err(),
        "one press sends exactly one activation"
    );
}

#[test]
fn pressing_start_asks_the_native_shell_once() {
    let (tx, rx) = mpsc::channel();
    let mut state = bar(Theme::Material);
    state.shell_tx = Some(tx);
    let mut rt = runtime(state);
    rt.frame(0.0);
    press(&mut rt, "bar-start");
    assert_eq!(rx.try_recv(), Ok(ShellAction::Start));
    assert!(rx.try_recv().is_err());
    assert!(
        rt.find("bar-search").is_some(),
        "Search stays a visible affordance"
    );
    assert!(
        rt.find("bar-taskview").is_none(),
        "the removed Task View target never comes back"
    );
}

#[test]
fn the_search_field_submits_its_text_once() {
    use super::SearchAffordance;
    let (tx, rx) = mpsc::channel();
    let mut state = bar(Theme::Material);
    state.shell_tx = Some(tx);
    state.search_affordance = SearchAffordance::Field;
    state.search_text = String::from("notepad");
    let mut rt = runtime(state);
    rt.frame(0.0);
    assert!(
        rt.find("bar-search").is_none(),
        "the icon is replaced by the field"
    );
    press(&mut rt, "bar-search-field");
    assert_eq!(
        rx.try_recv(),
        Ok(ShellAction::SearchText(String::from("notepad")))
    );
    assert!(rx.try_recv().is_err(), "one press sends one action");
}

#[test]
fn the_search_icon_keeps_the_legacy_win_s_action_on_the_windows_engine() {
    let (tx, rx) = mpsc::channel();
    let mut state = bar(Theme::Material);
    state.shell_tx = Some(tx);
    let mut rt = runtime(state);
    rt.frame(0.0);
    press(&mut rt, "bar-search");
    assert_eq!(rx.try_recv(), Ok(ShellAction::Search));
    assert!(rx.try_recv().is_err(), "one press sends one action");
}

#[test]
fn hiding_the_search_affordance_removes_the_target_and_layout_gap() {
    use super::SearchAffordance;
    let (tx, rx) = mpsc::channel();
    let mut state = bar(Theme::Material);
    state.shell_tx = Some(tx);
    state.search_affordance = SearchAffordance::Hide;
    let bar_tokens = state.tokens().bar();
    let metrics = super::view::metrics(&state, &bar_tokens);
    assert_eq!(
        metrics.control_widths.search, 0.0,
        "hidden search owns no width"
    );
    assert_eq!(
        metrics.control_widths.total(),
        metrics.control_widths.start,
        "a hidden search adds no gap to the controls"
    );
    let frame = super::view::frame(&state, &bar_tokens);
    assert!(
        (frame.controls.width - metrics.control_widths.start).abs() <= 0.5,
        "the control run is Start alone: {:?}",
        frame.controls
    );
    let mut rt = runtime(state);
    rt.frame(0.0);
    assert!(rt.find("bar-search").is_none(), "icon target is omitted");
    assert!(
        rt.find("bar-search-field").is_none(),
        "field target is omitted"
    );
    assert!(rx.try_recv().is_err(), "nothing is sent on mount");
    let start = rt.find("bar-start").expect("start stays");
    let first_key = app_key(&rt.state, 1);
    let first_app = rt.find(&first_key).expect("apps stay");
    assert!(
        start.0 < first_app.0,
        "apps follow Start directly with no search slot between"
    );
}

#[test]
fn hypersearch_engine_search_entries_open_the_overlay_and_never_inject_win_s() {
    use super::{SearchAffordance, SearchEngine};
    for affordance in [SearchAffordance::Icon, SearchAffordance::Field] {
        let (shell_tx, shell_rx) = mpsc::channel();
        let (overlay_tx, overlay_rx) = mpsc::channel();
        let mut state = bar(Theme::Material);
        state.shell_tx = Some(shell_tx);
        state.search_overlay_tx = Some(overlay_tx);
        state.search_engine = SearchEngine::HyperSearch;
        state.display = String::from(r"\\.\DISPLAY1");
        state.search_affordance = affordance;
        state.search_text = String::from("notepad");
        let mut rt = runtime(state);
        rt.frame(0.0);
        let field = affordance == SearchAffordance::Field;
        let key = if field {
            "bar-search-field"
        } else {
            "bar-search"
        };
        press(&mut rt, key);
        assert_eq!(
            overlay_rx.try_recv(),
            Ok(crate::search::SearchOverlayCommand::Open {
                display: String::from(r"\\.\DISPLAY1"),
                seed: if field {
                    String::from("notepad")
                } else {
                    String::new()
                },
            }),
            "{key} opens HyperSearch on the bar display"
        );
        assert!(
            shell_rx.try_recv().is_err(),
            "{key} never injects Win+S or SearchText when HyperSearch is on"
        );
        assert!(
            matches!(rt.state.flyout, FlyoutState::None),
            "{key} leaves no legacy search panel open"
        );
    }
}

#[test]
fn a_missing_overlay_host_leaves_an_honest_notice_instead_of_injecting_win_s() {
    use super::SearchEngine;
    let (shell_tx, shell_rx) = mpsc::channel();
    let mut state = bar(Theme::Material);
    state.shell_tx = Some(shell_tx);
    state.search_engine = SearchEngine::HyperSearch;
    let mut rt = runtime(state);
    rt.frame(0.0);
    press(&mut rt, "bar-search");
    assert!(shell_rx.try_recv().is_err(), "no Win+S fallback");
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("HyperSearch is unavailable in this run")
    );
}

#[test]
fn a_static_bar_reserves_and_an_auto_hidden_bar_never_does() {
    assert!(!reserves_space(BarMode::Off, false));
    assert!(!reserves_space(BarMode::Takeover, true));
    assert!(reserves_space(BarMode::Takeover, false));
    assert!(reserves_space(BarMode::Augment, false));
}

#[test]
fn the_reserved_height_is_the_visible_body_not_the_overlay_window() {
    let medium = resting_height(Theme::Ios, DockSize::Medium);
    let expected = tokens::BAR_DOCK_MEDIUM_TILE * tokens::BAR_DOCK_ARTWORK_FACTOR
        + tokens::BAR_DOCK_ARTWORK_PAD * 2.0;
    assert!((medium - expected).abs() < 1e-3);
    assert!(
        medium < tokens::BAR_DOCK_WINDOW_HEIGHT,
        "the reservation is the glass, not the magnification headroom"
    );

    assert!(
        (resting_height(Theme::Material, DockSize::Medium) - tokens::BAR_MATERIAL_HEIGHT).abs()
            < 1e-3
    );
    assert!(
        (resting_height(Theme::Nthing, DockSize::Medium)
            - (tokens::BAR_NOTHING_HEIGHT + tokens::BAR_THEME_BOTTOM_MARGIN))
            .abs()
            < 1e-3
    );
}

#[test]
fn the_island_reservation_is_the_plate_plus_its_margin() {
    assert!(
        (islands_resting_height(Theme::Ios) - 56.0).abs() < 1e-3,
        "iOS reserves the 48 pt plate plus the 8 pt margin"
    );
    assert!(
        (islands_resting_height(Theme::Material) - 60.0).abs() < 1e-3,
        "the Material islands reserve 52 + 8"
    );
    assert!(
        (resting_height(Theme::Material, DockSize::Medium) - 44.0).abs() < 1e-3,
        "the legacy Material bar still reserves its 44 pt body"
    );
    assert!(
        (islands_resting_height(Theme::Haze) - 56.0).abs() < 1e-3,
        "the Haze islands reserve 48 + 8"
    );
    assert!(
        (resting_height(Theme::Haze, DockSize::Medium) - 56.0).abs() < 1e-3,
        "Haze always reserves the island strip, never the legacy band"
    );
}

#[test]
fn auto_hide_slides_the_body_below_an_edge_trigger() {
    let mut state = bar(Theme::Ios);
    state.auto_hide = true;
    state.visibility = State::Peek;
    state.reduce_motion = true;
    let mut rt = runtime(state);
    rt.frame(0.0);
    let body = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("bar-body"))
        .expect("body");
    assert_eq!(body.opacity, 1.0, "peek slides, it does not dim");
    assert!(
        rt.find("bar-edge").is_some(),
        "a peeked bar keeps a bottom-edge trigger"
    );
    assert!(slide_offset(true, State::Peek, 46.0, 0.0) > 0.0);
    assert_eq!(slide_offset(true, State::Shown, 46.0, 0.0), 0.0);
    assert_eq!(slide_offset(false, State::Peek, 46.0, 0.0), 0.0);

    let mut shown = bar(Theme::Ios);
    shown.auto_hide = false;
    let mut rt = runtime(shown);
    rt.frame(0.0);
    assert!(
        rt.find("bar-edge").is_none(),
        "a static bar owns the whole body and needs no edge trigger"
    );
}

#[test]
fn a_centered_bar_joins_start_search_and_apps_and_flushes_the_tray_right() {
    let mut rt = runtime(bar(Theme::Material));
    rt.frame(0.0);
    let body = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("bar-body"))
        .expect("body");
    let start = rt.find("bar-start").expect("start");
    let search = rt.find("bar-search").expect("search");
    let first_key = app_key(&rt.state, 1);
    let first_app = rt.find(&first_key).expect("first app");
    assert!(
        start.0 < search.0 && search.0 < first_app.0,
        "Start, Search and the apps must form one contiguous cluster"
    );
    let show_desktop = rt.find("bar-show-desktop").expect("show desktop");
    let body_right = body.rect[0] + body.rect[2];
    assert!(
        body_right - (show_desktop.0 + tokens::BAR_SHOW_DESKTOP_WIDTH / 2.0)
            <= tokens::BAR_PADDING + tokens::BAR_TRAY_PADDING + 4.0,
        "the show-desktop sliver must sit at the tray's trailing edge"
    );
}

#[test]
fn the_rendered_cluster_is_centred_and_never_touches_the_tray() {
    let mut centred = bar(Theme::Material);
    centred.bar_width = 1280.0;
    let tokens = centred.tokens().bar();
    let frame = super::view::frame(&centred, &tokens);
    assert!(
        (frame.cluster.center_x() - 640.0).abs() <= 0.5,
        "a roster that fits is monitor-centred, got {:?}",
        frame.cluster
    );

    let mut crowded = bar(Theme::Material);
    crowded.bar_width = 1280.0;
    crowded.apps = BarApps::fixture_overflow();
    let tokens = crowded.tokens().bar();
    let frame = super::view::frame(&crowded, &tokens);
    assert!(
        !frame.apps.overlaps(frame.tray),
        "the capacity must shrink before the app run reaches the tray"
    );
    assert_eq!(
        frame.visible_slots + frame.overflow_slots,
        crowded.apps.snapshot.apps.len()
    );
}

#[test]
fn split_layout_pins_start_and_search_to_the_leading_edge() {
    let mut state = bar(Theme::Material);
    state.layout = TaskbarLayout::Split;
    let mut rt = runtime(state);
    rt.frame(0.0);
    let body = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("bar-body"))
        .expect("body");
    let start = rt.find("bar-start").expect("start");
    let body_left = body.rect[0];
    assert!(
        start.0 - body_left < 56.0,
        "Split must keep Start near the leading edge, got x {} in {:?}",
        start.0,
        body.rect
    );
}

#[test]
fn every_theme_draws_windows_controls_and_the_tray_cluster() {
    for theme in [Theme::Material, Theme::Nthing] {
        let mut state = bar(theme);
        // Nothing honours the tray toggle; this fixture keeps the tray on.
        state.taskbar_tray = true;
        let mut rt = runtime(state);
        rt.frame(0.0);
        for key in [
            "bar-start",
            "bar-search",
            "bar-hidden-icons",
            "bar-wifi",
            "bar-volume",
            "bar-battery",
            "bar-notifications",
            "bar-clock",
            "bar-date",
            "bar-show-desktop",
        ] {
            assert!(rt.find(key).is_some(), "{theme:?} must draw {key}");
        }
        let notification = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("bar-notifications"))
            .expect("notifications target");
        assert_eq!(
            notification.label.as_deref(),
            Some("2 unread notifications"),
            "{theme:?} must read the fixture's unread count"
        );
        let wifi = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("bar-wifi"))
            .expect("Wi-Fi target");
        assert_eq!(wifi.label.as_deref(), Some("Wi-Fi on"));
    }
}

#[test]
fn an_unavailable_tray_names_every_missing_port() {
    let mut state = bar(Theme::Material);
    state.tray = BarTray::default();
    let mut rt = runtime(state);
    rt.frame(0.0);
    for (key, label) in [
        ("bar-wifi", "Wi-Fi unavailable"),
        ("bar-volume", "Volume unavailable"),
        ("bar-battery", "Battery unavailable"),
        ("bar-notifications", "Notifications unavailable"),
    ] {
        let element = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing {key}"));
        assert_eq!(element.label.as_deref(), Some(label), "{key}");
    }
}

#[test]
fn a_right_click_opens_the_themed_menu_and_choosing_an_action_closes_it() {
    let (tx, rx) = mpsc::channel();
    let mut state = bar(Theme::Material);
    state.shell_tx = Some(tx);
    let mut rt = runtime(state);
    rt.frame(0.0);
    let (x, y) = rt.find("bar-body").expect("bar body");
    rt.secondary_down(x, y);
    rt.secondary_up(x, y);
    rt.frame(0.0);
    assert!(rt.find("bar-menu-taskmgr").is_some(), "the menu opens");
    assert!(rt.find("bar-menu-taskbar").is_some());

    let (x, y) = rt.find("bar-menu-taskmgr").expect("task manager row");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(rx.try_recv(), Ok(ShellAction::TaskManager));
    assert!(rx.try_recv().is_err(), "one press sends one action");
    assert!(
        rt.find("bar-menu-taskmgr").is_none(),
        "choosing an action closes the menu"
    );
}

#[test]
fn a_missing_port_names_the_reason_instead_of_faking_an_app() {
    let mut state = bar(Theme::Material);
    state.apps = BarApps::default();
    let mut rt = runtime(state);
    rt.frame(0.0);
    assert!(
        rt.elements()
            .iter()
            .any(|element| element.text.as_deref() == Some("No open apps"))
    );

    let mut state = bar(Theme::Nthing);
    state.apps = BarApps::default();
    state
        .apps
        .set_unavailable("Windows notification access is unavailable");
    let mut rt = runtime(state);
    rt.frame(0.0);
    assert!(
        rt.elements().iter().any(|element| element
            .text
            .as_deref()
            .is_some_and(|text| text.contains("unavailable"))),
        "the honest reason is drawn"
    );
}

#[test]
fn the_clock_allocates_only_on_a_new_minute() {
    let mut state = bar(Theme::Ios);
    state.clock_hhmm = u16::MAX;
    assert!(!state.set_clock(9, 41), "9:41 is already the fixture label");
    assert_eq!(state.clock_label, "9:41");
    assert_eq!(state.clock_ampm, "9:41 AM");
    assert!(!state.set_clock(9, 41), "a repeated minute changes nothing");
    assert!(state.set_clock(9, 42));
    assert_eq!(state.clock_label, "9:42");
    assert!(!state.set_clock(9, 42));
}

#[test]
fn every_bar_scene_is_named_and_deterministic() {
    let spec = app_spec();
    let names: Vec<&str> = spec.scenes.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        names,
        vec![
            "taskbar-off",
            "taskbar-replace",
            "taskbar-replace-split",
            "taskbar-replace-unconfirmed",
            "taskbar-ios",
            "taskbar-ios-magnify",
            "taskbar-ios-hover-edge",
            "taskbar-ios-peek",
            "taskbar-ios-revealed",
            "taskbar-ios-running",
            "taskbar-ios-multi-window",
            "taskbar-ios-minimized",
            "taskbar-ios-launch",
            "taskbar-ios-small",
            "taskbar-ios-large",
            "taskbar-ios-apps-dynamic",
            "taskbar-ios-tray",
            "taskbar-ios-tray-overflow",
            "taskbar-ios-preview",
            "taskbar-material",
            "taskbar-material-search-hidden",
            "taskbar-material-preview",
            "taskbar-material-menu",
            "taskbar-material-tray-overflow",
            "taskbar-material-tray-overflow-unavailable",
            "taskbar-material-apps-dynamic",
            "taskbar-overflow"
        ]
    );
    for (_, scene) in spec.scenes {
        let mut first = BarState::default();
        scene(&mut first);
        let mut second = BarState::default();
        scene(&mut second);
        assert_eq!(first.theme, second.theme);
        assert_eq!(first.mode, second.mode);
        assert_eq!(first.apps.snapshot, second.apps.snapshot);
        assert_eq!(first.pointer_x, second.pointer_x);
        assert_eq!(first.clock_label, "9:41");
        if first.visibility != State::Off {
            let expected_inset = match first.theme {
                Theme::Ios => 0.0,
                Theme::Nthing => tokens::BAR_THEME_BOTTOM_MARGIN,
                Theme::Haze => tokens::BAR_ISLAND_MARGIN,
                Theme::Material => tokens::BAR_BOTTOM_MARGIN,
            };
            assert_eq!(first.edge_inset, expected_inset);
            if first.auto_hide {
                assert!(
                    matches!(first.visibility, State::Shown | State::Peek),
                    "an auto-hidden scene is shown or peeked, got {:?}",
                    first.visibility
                );
            } else {
                assert_eq!(first.visibility, State::Shown);
            }
            assert_eq!(first.tray.unread_notifications(), 2);
        }
    }
}

#[test]
fn the_true_foreground_app_is_marked_in_the_snapshot() {
    let apps = BarApps::fixture();
    assert_eq!(
        apps.foreground(),
        Some(1),
        "Notepad is the fixture's foreground app"
    );
    assert!(apps.snapshot.apps[1].foreground);
    assert_eq!(
        apps.snapshot.foreground_app().map(|app| app.name.as_str()),
        Some("Notepad")
    );
    assert_eq!(
        apps.snapshot
            .apps
            .iter()
            .filter(|app| app.foreground)
            .count(),
        1,
        "GetForegroundWindow identifies exactly one app"
    );
}

#[test]
fn the_overflow_button_opens_the_extra_apps_and_never_scrolls() {
    let state = {
        let mut state = bar(Theme::Material);
        state.apps = BarApps::fixture_overflow();
        state
    };
    let capacity = super::view::app_capacity(&state);
    let (visible, overflow) = app_plan(&state);
    assert_eq!(visible.len(), capacity - 1);
    assert_eq!(
        overflow.len(),
        12 - (capacity - 1),
        "twelve apps leave the rest in the flyout"
    );

    let mut rt = runtime(state);
    rt.frame(0.0);
    assert!(rt.find("bar-overflow").is_some(), "the ... button appears");
    assert!(
        rt.find("bar-overflow-panel").is_none(),
        "the flyout is closed until pressed"
    );
    press(&mut rt, "bar-overflow");
    assert!(matches!(rt.state.flyout, FlyoutState::Overflow { .. }));
    rt.frame(0.0);
    assert!(
        rt.find("bar-overflow-panel").is_some(),
        "a press opens the second row"
    );
    let last = *overflow.last().expect("the overflow roster is non-empty");
    let last_key = app_key(&rt.state, last);
    assert!(
        rt.find(&last_key).is_some(),
        "the extra apps are drawable from the flyout"
    );
}

#[test]
fn the_roster_filters_to_the_display_and_keeps_pinned_apps_everywhere() {
    let mut apps = BarApps::fixture();
    apps.snapshot.apps[0].windows[0].monitor = String::from("\\\\.\\display2");
    let filtered = apps.filtered("\\\\.\\display2");
    let names: Vec<&str> = filtered
        .snapshot
        .apps
        .iter()
        .map(|app| app.name.as_str())
        .collect();
    assert!(names.contains(&"File Explorer"), "the moved window appears");
    assert!(
        names.contains(&"Notepad"),
        "a pinned app appears everywhere"
    );
    assert!(
        names.contains(&"Media Player"),
        "the second pinned app appears everywhere"
    );
    assert!(
        !names.contains(&"Windows Terminal"),
        "a window on another display is omitted"
    );
}

#[test]
fn ios_dock_draws_only_apps_with_one_separator_and_a_peak_label() {
    let mut state = bar(Theme::Ios);
    state.pointer_x = Some(dock_hover_pointer(&state));
    let mut rt = runtime(state);
    rt.frame(0.0);
    assert!(rt.find("bar-ios-apps").is_some(), "the shared-edge strip");
    assert!(rt.find("bar-ios-separator").is_some(), "one separator");
    assert!(rt.find("bar-start").is_none(), "the dock has no Start");
    assert!(
        rt.find("bar-wifi").is_none(),
        "the dock is dock-only by default"
    );
    assert!(
        rt.find("bar-ios-tray").is_none(),
        "no tray plate by default"
    );
    for index in 0..6 {
        let key = app_key(&rt.state, index);
        assert!(rt.find(&key).is_some(), "the dock draws app {index}");
    }
    assert!(
        rt.elements()
            .iter()
            .any(|element| element.text.as_deref() == Some("Media Player")),
        "the hovered app name sits above the peak"
    );
}

#[test]
fn ios_dock_apps_are_paint_only_but_the_strip_is_the_hit_region() {
    let mut rt = runtime(bar(Theme::Ios));
    rt.frame(0.0);
    let strip = element(&rt, "bar-ios-apps");
    assert_eq!(strip.role, "toolbar");
    assert!(strip.focusable, "the strip owns keyboard focus and hits");
    for index in 0..6 {
        let key = app_key(&rt.state, index);
        let tile = element(&rt, &key);
        assert!(!tile.focusable, "{key} must be paint-only");
        assert_eq!(tile.role, "button", "the label stays readable");
        assert!(
            tile.label.as_deref().is_some_and(|label| !label.is_empty()),
            "{key} keeps its accessible name"
        );
    }
}

#[test]
fn ios_dock_tray_is_opt_in_and_primary_only() {
    let mut state = bar(Theme::Ios);
    state.bar_width = 1920.0;
    state.taskbar_tray = true;
    let mut rt = runtime(state);
    rt.frame(0.0);
    assert!(rt.find("bar-ios-tray").is_some(), "the tray plate appears");
    for key in [
        "bar-hidden-icons",
        "bar-wifi",
        "bar-volume",
        "bar-battery",
        "bar-notifications",
        "bar-clock",
    ] {
        assert!(rt.find(key).is_some(), "the dock keeps {key} with the tray");
    }

    let mut secondary = bar(Theme::Ios);
    secondary.bar_width = 1920.0;
    secondary.taskbar_tray = true;
    secondary.is_primary = false;
    let mut rt = runtime(secondary);
    rt.frame(0.0);
    assert!(
        rt.find("bar-ios-tray").is_none(),
        "a secondary display never duplicates the tray"
    );
}

#[test]
fn ios_dock_tiles_are_small_and_the_peak_is_bounded() {
    let medium = crate::config::DockSize::Medium.tile();
    assert_eq!(medium, tokens::BAR_DOCK_MEDIUM_TILE);
    assert!(
        (40.0..=50.0).contains(&medium),
        "the base tile stays near 44"
    );

    for size in [
        crate::config::DockSize::Small,
        crate::config::DockSize::Medium,
        crate::config::DockSize::Large,
    ] {
        let tile = size.tile();
        let peak = (tile * tokens::BAR_DOCK_PEAK_FACTOR).min(tokens::BAR_DOCK_PEAK_MAX);
        assert!(
            peak <= tile * tokens::BAR_DOCK_PEAK_FACTOR + 0.01,
            "{size:?} peak exceeds the 1.6x ceiling"
        );
        assert!(peak <= 96.0, "{size:?} peak exceeds the 96 pt ceiling");
    }

    let mut state = bar(Theme::Ios);
    state.pointer_x = Some(tokens::BAR_DOCK_MEDIUM_TILE / 2.0);
    let mut rt = runtime(state);
    rt.frame(0.0);
    let first_key = app_key(&rt.state, 1);
    let tile = element(&rt, &first_key);
    assert!(tile.rect[2] >= tokens::BAR_DOCK_MEDIUM_TILE);
}

#[test]
fn pressing_the_warped_dock_strip_activates_the_mapped_app() {
    let (tx, rx) = mpsc::sync_channel(4);
    let mut state = bar(Theme::Ios);
    state.apps_tx = Some(tx);
    // Hover and press the painted centre of the second tile (Media Player), the
    // same map the view lays its children out with.
    state.pointer_x = Some(dock_hover_pointer(&state));
    let mut rt = runtime(state);
    rt.frame(0.0);
    let key = app_key(&rt.state, 3);
    let (x, y) = rt.find(&key).expect("Media Player tile");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(
        rx.try_recv(),
        Ok(AppsCommand::Activate {
            app: openotch_platform::taskbar::AppId::new(r"c:\openotch\apps\media player.exe"),
            hwnd: 105,
        }),
        "the strip maps the press to the icon it paints under the pointer"
    );
    assert!(rx.try_recv().is_err(), "one press sends one activation");
}

#[test]
fn every_dock_tile_center_activates_its_own_app() {
    let fixture = BarApps::fixture();
    // A stable magnified frame: each painted tile centre must resolve to that
    // tile, because the single strip hit region carries the same cumulative
    // edges the row lays out. A fresh runtime per tile keeps the press's own
    // pointer update from re-laying the next tile's frame.
    for index in fixture.ordered() {
        let (tx, rx) = mpsc::sync_channel(4);
        let mut state = bar(Theme::Ios);
        state.apps = fixture.clone();
        state.apps_tx = Some(tx);
        state.pointer_x = Some(dock_hover_pointer(&state));
        let mut rt = runtime(state);
        rt.frame(0.0);
        let key = app_key(&rt.state, index);
        let (x, y) = rt
            .find(&key)
            .unwrap_or_else(|| panic!("missing {key} at its painted centre"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        let expected = &fixture.snapshot.apps[index];
        let hwnd = expected.windows.first().map_or(0, |window| window.hwnd);
        assert_eq!(
            rx.try_recv(),
            Ok(AppsCommand::Activate {
                app: expected.id.clone(),
                hwnd,
            }),
            "{key} must activate its own app"
        );
        assert!(rx.try_recv().is_err(), "{key} sends one activation");
    }
}

#[test]
fn the_dock_separator_and_gaps_are_not_app_targets() {
    let (tx, rx) = mpsc::sync_channel(4);
    let mut state = bar(Theme::Ios);
    state.apps_tx = Some(tx);
    state.pointer_x = Some(dock_hover_pointer(&state));
    let mut rt = runtime(state);
    rt.frame(0.0);
    let (x, y) = rt.find("bar-ios-separator").expect("separator");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(rx.try_recv().is_err(), "the separator owns no activation");
}

#[test]
fn the_dock_floor_is_translucent_and_asks_for_glass_where_supported() {
    // The dock recipe is clean deep blue-black glass: a #0C0F14 55% to
    // #05070A 66% gradient, 75% dense fallback, a crisp 55/22% rim and an 8%
    // sheen; the plate gradient is dark glass, never a white tint, and stays
    // darker and denser than the Haze neutral body (#1C1C1E at 50/67%).
    const {
        assert!((ios_tokens::IOS_DOCK_GLASS_TOP.a - 0.55).abs() < 0.001);
        assert!((ios_tokens::IOS_DOCK_GLASS_BOTTOM.a - 0.66).abs() < 0.001);
        assert!(ios_tokens::IOS_DOCK_GLASS_BOTTOM.a > ios_tokens::IOS_DOCK_GLASS_TOP.a);
        assert!(ios_tokens::IOS_DOCK_GLASS_TOP.r < 0.05);
        assert!(ios_tokens::IOS_DOCK_GLASS_TOP.g < 0.05);
        assert!(ios_tokens::IOS_DOCK_GLASS_TOP.b < 0.05);
        assert!(ios_tokens::IOS_DOCK_GLASS_BOTTOM.r < 0.05);
        assert!(ios_tokens::IOS_DOCK_GLASS_BOTTOM.g < 0.05);
        assert!(ios_tokens::IOS_DOCK_GLASS_BOTTOM.b < 0.05);
        assert!(ios_tokens::IOS_DOCK_RIM_TOP.a > ios_tokens::IOS_DOCK_RIM_BOTTOM.a);
        assert!(ios_tokens::IOS_DOCK_RIM_BOTTOM.a > 0.2);
        assert!(ios_tokens::IOS_DOCK_GLASS_FALLBACK.a > ios_tokens::IOS_GLASS_TINT.a);
        assert!((ios_tokens::IOS_DOCK_GLASS_FALLBACK.a - 0.75).abs() < 0.001);
        assert!((ios_tokens::IOS_GLASS_SHEEN.a - 0.08).abs() < 0.001);
    }
    let luma = |c: openotch_ui::rune::Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
    let haze = openotch_ui::haze_tokens::HAZE_GLASS_FALLBACK;
    assert!(
        luma(ios_tokens::IOS_DOCK_GLASS_FALLBACK) < luma(haze)
            && ios_tokens::IOS_DOCK_GLASS_FALLBACK.a > haze.a,
        "the iOS dock fallback is darker and denser than Haze"
    );
    assert!(
        luma(ios_tokens::IOS_DOCK_GLASS_TOP) < luma(haze)
            && luma(ios_tokens::IOS_DOCK_GLASS_BOTTOM) < luma(haze),
        "both dock gradient stops are darker than the Haze body"
    );
    assert_eq!(ios_tokens::IOS_DOCK_SATURATION, 1.6);
    assert_eq!(
        ios_tokens::IOS_DOCK_GLASS_TOP,
        ios_tokens::IOS_GLASS_GRADIENT_TOP,
        "the dock plate uses the tuned dark glass gradient, not a white tint"
    );
    assert_eq!(
        ios_tokens::IOS_DOCK_GLASS_BOTTOM,
        ios_tokens::IOS_GLASS_GRADIENT_BOTTOM
    );
    assert_eq!(
        ios_tokens::IOS_DOCK_GLASS_FALLBACK,
        ios_tokens::IOS_GLASS_FALLBACK
    );
    assert_eq!(
        ios_tokens::IOS_DOCK_LUMINOSITY,
        ios_tokens::IOS_GLASS_LUMINOSITY
    );
    assert_eq!(
        ios_tokens::IOS_DOCK_TINT_OPACITY,
        ios_tokens::IOS_GLASS_TINT_OPACITY
    );

    let mut rt = runtime(bar(Theme::Ios));
    rt.frame(0.0);
    let floor = element(&rt, "bar-ios-floor");
    assert_eq!(
        floor.fill,
        ios_tokens::IOS_DOCK_GLASS_FALLBACK,
        "headless paints the dense fallback over the fixture wallpaper"
    );
    assert!(floor.fill.a > 0.35, "the fallback stays readable");
    assert_eq!(floor.backdrop_blur, 0.0, "no fixture wallpaper, no blur");
    assert!(!floor.focusable, "the glass floor owns no input");
    let body = element(&rt, "bar-body");
    assert!(
        !body.focusable,
        "the dock body above the strip owns no input"
    );
    assert!(
        rt.system_materials().is_empty(),
        "headless draws the painted fallback, not a native material"
    );

    rt.set_window_backdrop_supported(WindowBackdrop::Acrylic, true);
    rt.frame(0.0);
    // The fill change animates from the dense fallback to the translucent tint.
    for _ in 0..240 {
        rt.frame(1.0 / 120.0);
    }
    let draws = rt.system_materials();
    assert_eq!(draws.len(), 1, "one Glass material on the dock floor");
    let floor = element(&rt, "bar-ios-floor");
    assert_eq!(
        floor.fill,
        ios_tokens::IOS_GLASS_TINT,
        "native glass keeps the translucent dark tint"
    );
    assert!(
        floor.fill.a < 0.5,
        "the native fill stays translucent under the Glass material"
    );
    assert_eq!(
        draws[0].material,
        openotch_ui::rune::SystemMaterial::Glass,
        "the dock requests Rune's Glass material"
    );
    let params = draws[0].params();
    assert_eq!(
        params.get_tint_opacity(),
        Some(ios_tokens::IOS_DOCK_TINT_OPACITY)
    );
    assert_eq!(
        params.get_luminosity_opacity(),
        Some(ios_tokens::IOS_DOCK_LUMINOSITY)
    );
    assert_eq!(
        params.get_saturation(),
        Some(ios_tokens::IOS_DOCK_SATURATION),
        "the dock glass boosts backdrop saturation"
    );
}

#[test]
fn the_dock_fixture_blur_frosts_the_wallpaper_behind_the_floor() {
    let mut state = bar(Theme::Ios);
    state.fixture_glass_blur = crate::glass::FIXTURE_GLASS_BLUR;
    let mut rt = runtime(state);
    rt.frame(0.0);
    let floor = element(&rt, "bar-ios-floor");
    assert_eq!(
        floor.fill,
        ios_tokens::IOS_DOCK_GLASS_FALLBACK,
        "the fixture scene paints the dense glass fallback"
    );
    assert_eq!(
        floor.backdrop_blur,
        crate::glass::FIXTURE_GLASS_BLUR,
        "the fixture blur frosts the wallpaper behind the dock floor"
    );
}

#[test]
fn the_dock_overlay_height_is_the_floor_plus_the_peak_label_headroom() {
    let tile = tokens::BAR_DOCK_LARGE_TILE;
    let peak = (tile * tokens::BAR_DOCK_PEAK_FACTOR).min(tokens::BAR_DOCK_PEAK_MAX);
    let peak_artwork = tile * tokens::BAR_DOCK_ARTWORK_FACTOR * peak / tile;
    let needed = tokens::BAR_DOCK_ARTWORK_PAD
        + peak_artwork
        + tokens::BAR_DOCK_LABEL_GAP
        + tokens::BAR_DOCK_LABEL_HEIGHT;
    assert!(
        tokens::BAR_DOCK_WINDOW_HEIGHT >= needed,
        "the dock overlay ({}) must fit the largest peak label ({needed})",
        tokens::BAR_DOCK_WINDOW_HEIGHT
    );
    assert!(
        tokens::BAR_DOCK_WINDOW_HEIGHT - needed <= 8.0,
        "the dock overlay keeps no large dead band"
    );
    const {
        assert!(tokens::BAR_DOCK_WINDOW_HEIGHT < tokens::BAR_WINDOW_HEIGHT);
    }
}

#[test]
fn a_secondary_bar_omits_the_tray_targets() {
    let mut state = bar(Theme::Material);
    state.is_primary = false;
    state.display = String::from("\\\\.\\display2");
    let mut rt = runtime(state);
    rt.frame(0.0);
    assert!(rt.find("bar-start").is_some(), "the app bar still draws");
    assert!(
        rt.find("bar-wifi").is_none(),
        "the secondary surface owns no tray workers or indicators"
    );
    assert!(rt.find("bar-clock-target").is_none());
}

#[test]
fn media_fixture_is_deterministic_and_playing() {
    let media = BarTray::fixture_media();
    assert_eq!(media, BarTray::fixture_media());
    assert!(media.available);
    assert!(media.playing);
    assert!(!media.title.is_empty());
    assert!(!media.artist.is_empty());
    assert!(media.duration_secs > media.position_secs);
    assert!(media.artwork.is_none(), "the fixture reads no artwork");
    assert_eq!(
        BarTray::fixture().media,
        MediaSnapshot::empty(),
        "the default control-centre fixture keeps nothing playing"
    );
    assert_eq!(BarTray::default().media, MediaSnapshot::empty());
}

#[test]
fn request_media_sends_once_and_reports_a_stopped_worker_honestly() {
    let mut tray = BarTray {
        media: BarTray::fixture_media(),
        ..BarTray::default()
    };
    assert!(!tray.request_media(), "no worker attached changes nothing");
    assert!(tray.media.available);
    let (tx, rx) = mpsc::channel();
    tray.media_tx = Some(tx);
    assert!(
        !tray.request_media(),
        "a live send is not itself a visible change"
    );
    assert_eq!(rx.try_recv(), Ok(MediaCommand::Refresh));
    assert!(rx.try_recv().is_err(), "one open sends one refresh");
    drop(rx);
    assert!(
        tray.request_media(),
        "a stopped worker clears visible media"
    );
    assert_eq!(tray.media, MediaSnapshot::empty());
    assert!(
        !tray.request_media(),
        "already empty is not a visible change"
    );
}

#[test]
fn send_media_forwards_commands_and_clears_on_a_stopped_worker() {
    let mut tray = BarTray {
        media: BarTray::fixture_media(),
        ..BarTray::default()
    };
    assert!(!tray.send_media(MediaCommand::Next), "no worker attached");
    assert!(tray.media.available, "a missing worker invents no state");
    let (tx, rx) = mpsc::channel();
    tray.media_tx = Some(tx);
    assert!(tray.send_media(MediaCommand::TogglePlayPause));
    assert_eq!(rx.try_recv(), Ok(MediaCommand::TogglePlayPause));
    assert!(tray.send_media(MediaCommand::SeekTo { fraction_bp: 5_000 }));
    assert_eq!(
        rx.try_recv(),
        Ok(MediaCommand::SeekTo { fraction_bp: 5_000 })
    );
    drop(rx);
    assert!(!tray.send_media(MediaCommand::Previous));
    assert_eq!(tray.media, MediaSnapshot::empty());
}

#[test]
fn user_name_trims_and_falls_back_to_openotch() {
    assert_eq!(super::DEFAULT_USER_NAME, "Openotch");
    assert_eq!(super::user_name_from(None), "Openotch");
    assert_eq!(super::user_name_from(Some("")), "Openotch");
    assert_eq!(super::user_name_from(Some("  \t ")), "Openotch");
    assert_eq!(super::user_name_from(Some("  Ada  ")), "Ada");
    assert_eq!(BarState::default().user_name, "Openotch");
    assert_eq!(
        bar(Theme::Ios).user_name,
        "Openotch",
        "the headless fixture keeps the default name"
    );
}

#[test]
fn legacy_clocks_align_and_fit_their_content_columns() {
    for theme in [Theme::Ios, Theme::Material] {
        let mut state = bar(theme);
        state.taskbar_tray = theme == Theme::Ios;
        state.bar_width = 960.0;
        let tokens = state.tokens().bar();
        let spec = super::app_spec();
        let mut rt = App::new(spec).init(move || state.clone()).headless_runtime(
            (960.0, tokens::BAR_WINDOW_HEIGHT + 40.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        let clock = element(&rt, "bar-clock-target").rect;
        assert!(
            clock[2] >= tokens.clock_width - 0.5,
            "{theme:?}: clock width never falls below its token: {clock:?}"
        );
        let time = element(&rt, "bar-clock");
        let date = element(&rt, "bar-date");
        match tokens.clock_align {
            openotch_ui::theme::ClockAlign::Start => {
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
            openotch_ui::theme::ClockAlign::Center => {
                let center = clock[0] + clock[2] / 2.0;
                for (name, text) in [("time", &time), ("date", &date)] {
                    let got = text.rect[0] + text.rect[2] / 2.0;
                    assert!(
                        (got - center).abs() <= 0.6,
                        "{theme:?}: {name} is centered: {got} vs {center}"
                    );
                }
            }
        }
    }
}

#[test]
fn legacy_clocks_fit_the_widest_time_and_date_strings() {
    for theme in [Theme::Ios, Theme::Material] {
        for scale in [1.0_f32, 1.5] {
            let mut state = bar(theme);
            state.taskbar_tray = theme == Theme::Ios;
            state.clock_ampm = String::from("10:38 PM");
            state.clock_label = String::from("10:38 PM");
            state.date_label = String::from("Sunday, December 6");
            state.bar_width = if scale > 1.0 { 1280.0 } else { 960.0 };
            let width = state.bar_width;
            let spec = super::app_spec();
            let mut rt = App::new(spec).init(move || state.clone()).headless_runtime(
                (width, tokens::BAR_WINDOW_HEIGHT + 40.0),
                Env::new(true, scale),
            );
            rt.frame(0.0);
            let clock = element(&rt, "bar-clock-target").rect;
            let time = element(&rt, "bar-clock");
            let date = element(&rt, "bar-date");
            assert!(!time.text_cut, "{theme:?}@{scale}: time was cut");
            assert!(!date.text_cut, "{theme:?}@{scale}: date was cut");
            for (name, text) in [("time", &time), ("date", &date)] {
                let size = text
                    .text_size
                    .unwrap_or_else(|| panic!("{theme:?}@{scale}: {name} has no text size"));
                assert!(
                    size[0] <= clock[2] + 0.5,
                    "{theme:?}@{scale}: {name} {size:?} is wider than {clock:?}"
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
fn tray_and_clock_targets_request_the_real_windows_surfaces() {
    let (tx, rx) = mpsc::channel();
    let mut state = bar(Theme::Material);
    state.shell_tx = Some(tx);
    let mut rt = runtime(state);
    rt.frame(0.0);
    for (key, action) in [
        ("bar-wifi", ShellAction::QuickSettings),
        ("bar-volume", ShellAction::QuickSettings),
        ("bar-battery", ShellAction::QuickSettings),
        ("bar-notifications", ShellAction::NotificationCenter),
        ("bar-show-desktop", ShellAction::ShowDesktop),
        ("bar-clock-target", ShellAction::NotificationCenter),
    ] {
        press(&mut rt, key);
        assert_eq!(rx.try_recv(), Ok(action), "{key} must open its surface");
    }
}

#[test]
fn send_power_reports_missing_and_stopped_workers_and_forwards_actions() {
    let mut state = bar(Theme::Ios);
    assert!(!state.tray.power_available());
    assert!(!state.send_power(PowerAction::Lock));
    assert_eq!(
        state.notice.as_deref(),
        Some("Power actions are unavailable in this run")
    );
    let (tx, rx) = mpsc::channel();
    state.notice = None;
    state.tray.power_tx = Some(tx);
    assert!(state.tray.power_available());
    assert!(state.send_power(PowerAction::Sleep));
    assert_eq!(rx.try_recv(), Ok(PowerAction::Sleep));
    assert_eq!(state.notice, None);
    drop(rx);
    assert!(!state.send_power(PowerAction::Restart));
    assert_eq!(
        state.notice.as_deref(),
        Some("The power worker has stopped")
    );
}

#[test]
fn power_results_show_failures_and_only_clear_the_power_notice() {
    let mut state = bar(Theme::Ios);
    assert!(state.apply_power_result(PowerResult {
        action: PowerAction::Restart,
        result: Err(String::from("access denied")),
    }));
    assert_eq!(
        state.notice.as_deref(),
        Some("Could not restart this PC: access denied")
    );
    assert!(
        !state.apply_power_result(PowerResult {
            action: PowerAction::Restart,
            result: Err(String::from("access denied")),
        }),
        "the same notice changes nothing"
    );
    state.notice = Some(String::from("Clipboard copied"));
    assert!(
        !state.apply_power_result(PowerResult {
            action: PowerAction::Restart,
            result: Ok(()),
        }),
        "a success never clears an unrelated notice"
    );
    assert_eq!(state.notice.as_deref(), Some("Clipboard copied"));
    assert!(state.apply_power_result(PowerResult {
        action: PowerAction::Shutdown,
        result: Err(String::from("denied")),
    }));
    assert_eq!(
        state.notice.as_deref(),
        Some("Could not shut down this PC: denied")
    );
    assert!(state.apply_power_result(PowerResult {
        action: PowerAction::Shutdown,
        result: Ok(()),
    }));
    assert_eq!(state.notice, None);
    assert!(!state.apply_power_result(PowerResult {
        action: PowerAction::Lock,
        result: Ok(()),
    }));
}

#[test]
fn clear_notifications_sends_clear_all_and_handles_missing_or_stopped_workers() {
    let mut tray = BarTray::fixture();
    let before = tray.notifications.clone();
    assert!(!tray.clear_notifications(), "no worker attached");
    assert_eq!(
        tray.notifications, before,
        "a missing worker changes nothing"
    );
    let (tx, rx) = mpsc::channel();
    tray.notifications_tx = Some(tx);
    assert!(tray.clear_notifications());
    assert_eq!(rx.try_recv(), Ok(NotificationCommand::ClearAll));
    drop(rx);
    assert!(!tray.clear_notifications(), "stopped worker");
    assert_eq!(tray.notifications, NotificationSnapshot::empty());
}

#[test]
fn open_settings_maps_to_the_bar_command_and_headless_settings_stay_unavailable() {
    assert!(!BarState::default().settings_available);
    assert!(!bar(Theme::Ios).settings_available);
    assert_eq!(
        super::view::shell_key(&ShellAction::OpenSettings),
        "bar-settings"
    );
    let (tx, rx) = mpsc::channel();
    let mut state = bar(Theme::Ios);
    state.shell_tx = Some(tx);
    super::view::request_shell(&mut state, ShellAction::OpenSettings);
    assert_eq!(rx.try_recv(), Ok(ShellAction::OpenSettings));
}

/// One live-shaped state for the per-theme search routing matrix.
fn matrix_state(theme: Theme, islands: bool) -> BarState {
    let (accent, inset, height) = match theme {
        Theme::Ios => (tokens::ACCENT_CYAN, tokens::BAR_ISLAND_MARGIN, 540.0),
        Theme::Material => (
            tokens::MATERIAL_SECONDARY,
            if islands {
                tokens::BAR_ISLAND_MARGIN
            } else {
                tokens::BAR_BOTTOM_MARGIN
            },
            if islands { 540.0 } else { 120.0 },
        ),
        Theme::Haze => (tokens::HAZE_ACCENT, tokens::BAR_ISLAND_MARGIN, 540.0),
        Theme::Nthing => (
            tokens::NOTHING_ACCENT,
            tokens::BAR_THEME_BOTTOM_MARGIN,
            540.0,
        ),
    };
    BarState {
        theme,
        accent,
        visibility: State::Shown,
        islands,
        layout: TaskbarLayout::Centered,
        apps: BarApps::fixture(),
        tray: BarTray::fixture(),
        edge_inset: inset,
        bar_width: 1920.0,
        bar_height: height,
        display: String::from(r"\\.\DISPLAY1"),
        taskbar_tray: true,
        ..BarState::default()
    }
}

#[test]
fn view_metrics_report_zero_tile_and_field_search_widths() {
    use super::{SearchAffordance, view::metrics};
    let mut state = bar(Theme::Material);
    let bar_tokens = state.tokens().bar();
    state.search_affordance = SearchAffordance::Field;
    assert_eq!(
        metrics(&state, &bar_tokens).control_widths.search,
        tokens::BAR_MENU_WIDTH
    );
    state.search_affordance = SearchAffordance::Icon;
    assert_eq!(
        metrics(&state, &bar_tokens).control_widths.search,
        bar_tokens.tile_size
    );
    state.search_affordance = SearchAffordance::Hide;
    let hidden = metrics(&state, &bar_tokens);
    assert_eq!(hidden.control_widths.search, 0.0);
    assert_eq!(hidden.control_widths.total(), hidden.control_widths.start);
}

#[test]
fn every_theme_routes_every_affordance_by_engine_with_fake_channels() {
    use super::{SearchAffordance, SearchEngine};
    use std::sync::mpsc;

    // (theme, islands, expected search key suffix / key per affordance)
    let surfaces = [
        (Theme::Material, false),
        (Theme::Material, true),
        (Theme::Haze, true),
        (Theme::Nthing, false),
        (Theme::Ios, true),
    ];
    for (theme, islands) in surfaces {
        for affordance in [
            SearchAffordance::Field,
            SearchAffordance::Icon,
            SearchAffordance::Hide,
        ] {
            for engine in [SearchEngine::Windows, SearchEngine::HyperSearch] {
                let mut state = matrix_state(theme, islands);
                state.search_affordance = affordance;
                state.search_engine = engine;
                state.search_text = String::from("notepad");
                let (shell_tx, shell_rx) = mpsc::channel();
                let (overlay_tx, overlay_rx) = mpsc::channel();
                state.shell_tx = Some(shell_tx);
                state.search_overlay_tx = Some(overlay_tx);
                let mut rt = Runtime::new(state, view, (1920.0, 540.0), Env::new(true, 1.0));
                rt.frame(0.0);
                let key = match (theme, islands, affordance) {
                    (_, _, SearchAffordance::Hide) => None,
                    (Theme::Material | Theme::Haze, true, SearchAffordance::Field) => {
                        Some("island-search")
                    }
                    (Theme::Material | Theme::Haze, true, SearchAffordance::Icon) => {
                        Some("island-search")
                    }
                    (Theme::Ios, true, SearchAffordance::Field) => Some("island-search"),
                    (Theme::Ios, true, SearchAffordance::Icon) => Some("island-search"),
                    (Theme::Nthing, false, SearchAffordance::Field) => Some("bar-search-field"),
                    (Theme::Nthing, false, SearchAffordance::Icon) => Some("bar-search"),
                    (Theme::Material, false, SearchAffordance::Field) => Some("bar-search-field"),
                    (Theme::Material, false, SearchAffordance::Icon) => Some("bar-search"),
                    _ => None,
                };
                match key {
                    Some(key) => {
                        assert!(
                            rt.find(key).is_some(),
                            "{theme:?} islands={islands} {affordance:?} draws {key}"
                        );
                        if islands && affordance == SearchAffordance::Field {
                            // The editable input consumes a press in its centre;
                            // pressing the field's leading icon routes the seed
                            // while the input itself stays editable.
                            let rect = rt
                                .elements()
                                .into_iter()
                                .find(|element| element.key.as_deref() == Some(key))
                                .map(|element| element.rect)
                                .unwrap_or_else(|| panic!("missing {key}"));
                            let (x, y) = (rect[0] + 3.0, rect[1] + rect[3] / 2.0);
                            rt.pointer_down(x, y);
                            rt.pointer_up(x, y);
                            rt.frame(0.0);
                        } else {
                            press(&mut rt, key);
                        }
                        let seed = if affordance == SearchAffordance::Field {
                            String::from("notepad")
                        } else {
                            String::new()
                        };
                        match engine {
                            SearchEngine::Windows => {
                                let expected = if seed.is_empty() {
                                    ShellAction::Search
                                } else {
                                    ShellAction::SearchText(seed.clone())
                                };
                                assert_eq!(
                                    shell_rx.try_recv(),
                                    Ok(expected),
                                    "{theme:?} islands={islands} {affordance:?} Windows routes Win+S"
                                );
                                assert!(
                                    overlay_rx.try_recv().is_err(),
                                    "{theme:?} {affordance:?} Windows never opens HyperSearch"
                                );
                            }
                            SearchEngine::HyperSearch => {
                                assert_eq!(
                                    overlay_rx.try_recv(),
                                    Ok(crate::search::SearchOverlayCommand::Open {
                                        display: String::from(r"\\.\DISPLAY1"),
                                        seed: seed.clone(),
                                    }),
                                    "{theme:?} islands={islands} {affordance:?} HyperSearch opens overlay"
                                );
                                assert!(
                                    shell_rx.try_recv().is_err(),
                                    "{theme:?} {affordance:?} HyperSearch never injects Win+S"
                                );
                            }
                        }
                        assert_eq!(
                            rt.state.flyout.kind(),
                            None,
                            "{theme:?} {affordance:?} never opens internal Spotlight"
                        );
                    }
                    None => {
                        for absent in ["bar-search", "bar-search-field", "island-search"] {
                            assert!(
                                rt.find(absent).is_none(),
                                "{theme:?} islands={islands} Hide omits {absent}"
                            );
                        }
                        assert!(shell_rx.try_recv().is_err());
                        assert!(overlay_rx.try_recv().is_err());
                    }
                }
            }
        }
    }

    // The legacy iOS dock keeps no Start/Search pair by design.
    for affordance in [
        SearchAffordance::Field,
        SearchAffordance::Icon,
        SearchAffordance::Hide,
    ] {
        let mut state = matrix_state(Theme::Ios, false);
        state.search_affordance = affordance;
        state.search_engine = SearchEngine::Windows;
        let (shell_tx, shell_rx) = mpsc::channel();
        state.shell_tx = Some(shell_tx);
        let mut rt = Runtime::new(state, view, (1920.0, 160.0), Env::new(true, 1.0));
        rt.frame(0.0);
        for absent in ["bar-search", "bar-search-field", "island-search"] {
            assert!(
                rt.find(absent).is_none(),
                "the legacy iOS dock has no search pair: {absent}"
            );
        }
        assert!(shell_rx.try_recv().is_err());
    }
}

#[test]
fn win_key_routes_open_openotch_start_and_never_native_start_menu() {
    use super::flyout::FlyoutKind;

    let mut state = bar(Theme::Material);
    let (shell_tx, shell_rx) = mpsc::channel();
    state.shell_tx = Some(shell_tx);
    assert!(state.open_windows_key_entry());
    assert_eq!(state.flyout.kind(), Some(FlyoutKind::Start));
    assert!(
        shell_rx.try_recv().is_err(),
        "the lone Windows key never opens the native Start menu"
    );
    assert!(state.open_windows_key_entry());
    assert_eq!(
        state.flyout.kind(),
        None,
        "a repeated Windows key toggles Openotch Start closed"
    );
    state.mode = BarMode::Off;
    assert!(
        !state.open_windows_key_entry(),
        "a non-takeover bar ignores the Windows key"
    );
    assert_eq!(state.flyout.kind(), None);
}

#[test]
fn win_key_start_from_peek_raises_and_holds_against_poll_and_pointer_leave() {
    use super::flyout::FlyoutKind;
    use openotch_platform::focus::{FocusCommand, OverlayFocusId};
    use openotch_ui::rune::Tx;

    let owner = OverlayFocusId(41);
    let (focus_tx, focus_rx) = mpsc::channel();
    let mut state = bar(Theme::Material);
    state.overlay_id = owner;
    state.focus_tx = Some(focus_tx);
    state.auto_hide = true;
    state.visibility = State::Peek;

    assert!(state.open_windows_key_entry());
    assert_eq!(state.visibility, State::Shown, "Peek is raised for Start");
    assert_eq!(state.flyout.kind(), Some(FlyoutKind::Start));
    assert_eq!(focus_rx.try_recv(), Ok(FocusCommand::Arm { owner }));
    assert!(state.flyout_deferred_peek);

    let mut tx = Tx::default();
    let _ = super::poll(&mut state, 0.0, &mut tx);
    assert_eq!(state.visibility, State::Shown);
    assert_eq!(
        state.flyout.kind(),
        Some(FlyoutKind::Start),
        "a poll after Win open never closes Start or peeks"
    );

    let _ = super::preview::bar_hover_change(&mut state, false, 0);
    assert_eq!(state.visibility, State::Shown);
    assert_eq!(state.flyout.kind(), Some(FlyoutKind::Start));
    assert!(state.flyout_deferred_peek);

    assert!(super::dismiss_transient(
        &mut state,
        super::DismissReason::Action
    ));
    assert_eq!(state.flyout.kind(), None);
    let mut tx = Tx::default();
    assert!(
        super::poll(&mut state, 0.0, &mut tx),
        "closing Start with the pointer gone peeks the bar"
    );
    assert_eq!(state.visibility, State::Peek);
    assert!(!state.flyout_deferred_peek);
}

#[test]
fn win_key_start_toggles_open_close_open_repeatedly() {
    use super::flyout::FlyoutKind;
    use openotch_ui::rune::Tx;

    let mut state = bar(Theme::Material);
    state.auto_hide = true;
    state.visibility = State::Peek;
    assert!(state.open_windows_key_entry());
    assert_eq!(state.visibility, State::Shown);
    assert_eq!(state.flyout.kind(), Some(FlyoutKind::Start));
    assert!(state.open_windows_key_entry());
    assert_eq!(
        state.flyout.kind(),
        None,
        "the second Win press closes Start"
    );
    let mut tx = Tx::default();
    let _ = super::poll(&mut state, 0.0, &mut tx);
    assert_eq!(state.visibility, State::Peek);
    assert!(state.open_windows_key_entry());
    assert_eq!(state.visibility, State::Shown);
    assert_eq!(state.flyout.kind(), Some(FlyoutKind::Start));
    assert!(state.open_windows_key_entry());
    assert_eq!(state.flyout.kind(), None);
}

#[test]
fn pointer_leave_while_start_is_open_does_not_peek_and_after_dismiss_does() {
    use super::flyout::FlyoutKind;
    use super::geometry::Rect;
    use openotch_ui::rune::Tx;

    let mut state = bar(Theme::Material);
    state.auto_hide = true;
    super::panels::open_panel(
        &mut state,
        FlyoutKind::Start,
        Rect::new(0.0, 0.0, 10.0, 10.0),
    );
    let _ = super::preview::bar_hover_change(&mut state, false, 0);
    assert_eq!(state.visibility, State::Shown);
    assert_eq!(state.flyout.kind(), Some(FlyoutKind::Start));
    assert!(super::dismiss_transient(
        &mut state,
        super::DismissReason::Action
    ));
    let mut tx = Tx::default();
    assert!(super::poll(&mut state, 0.0, &mut tx));
    assert_eq!(state.visibility, State::Peek);

    // After dismissal a fresh leave slides immediately without waiting for poll.
    let mut state = bar(Theme::Material);
    state.auto_hide = true;
    super::panels::open_panel(
        &mut state,
        FlyoutKind::Start,
        Rect::new(0.0, 0.0, 10.0, 10.0),
    );
    let _ = super::preview::bar_hover_change(&mut state, false, 0);
    assert!(super::dismiss_transient(
        &mut state,
        super::DismissReason::Action
    ));
    let _ = super::preview::bar_hover_change(&mut state, false, 10);
    assert_eq!(state.visibility, State::Peek);
}

#[test]
fn windows_engine_win_s_start_from_peek_raises_and_holds() {
    use super::SearchEngine;
    use super::flyout::FlyoutKind;
    use openotch_ui::rune::Tx;

    let mut state = bar(Theme::Material);
    state.auto_hide = true;
    state.visibility = State::Peek;
    state.search_engine = SearchEngine::Windows;
    assert!(state.open_system_search_entry());
    assert_eq!(state.visibility, State::Shown);
    assert_eq!(state.flyout.kind(), Some(FlyoutKind::Start));
    let mut tx = Tx::default();
    let _ = super::poll(&mut state, 0.0, &mut tx);
    assert_eq!(state.visibility, State::Shown);
    assert_eq!(state.flyout.kind(), Some(FlyoutKind::Start));
}

#[test]
fn opening_a_panel_leaves_off_and_disabled_bars_unchanged() {
    use super::flyout::FlyoutKind;
    use super::geometry::Rect;
    use openotch_ui::rune::Tx;

    let anchor = Rect::new(0.0, 0.0, 10.0, 10.0);
    let mut off_state = bar(Theme::Material);
    off_state.auto_hide = true;
    off_state.visibility = State::Off;
    super::panels::open_panel(&mut off_state, FlyoutKind::Start, anchor);
    assert_eq!(off_state.visibility, State::Off, "Off stays hidden");

    let mut disabled = bar(Theme::Material);
    disabled.mode = BarMode::Off;
    disabled.auto_hide = true;
    disabled.visibility = State::Peek;
    super::panels::open_panel(&mut disabled, FlyoutKind::Start, anchor);
    assert_eq!(
        disabled.visibility,
        State::Peek,
        "mode Off never force-shows"
    );

    let mut peek_with_flyout = bar(Theme::Material);
    peek_with_flyout.auto_hide = true;
    peek_with_flyout.visibility = State::Peek;
    peek_with_flyout.flyout = FlyoutState::open(FlyoutKind::Start, anchor);
    let mut tx = Tx::default();
    let _ = super::poll(&mut peek_with_flyout, 0.0, &mut tx);
    assert_eq!(peek_with_flyout.visibility, State::Shown);
    assert_eq!(
        peek_with_flyout.flyout.kind(),
        Some(FlyoutKind::Start),
        "poll promotes Peek instead of closing an open flyout"
    );
}

#[test]
fn system_search_entry_routes_hypersearch_or_openotch_start_without_native_win_s() {
    use super::SearchEngine;
    use super::flyout::FlyoutKind;

    let mut state = bar(Theme::Material);
    let (shell_tx, shell_rx) = mpsc::channel();
    let (overlay_tx, overlay_rx) = mpsc::channel();
    state.shell_tx = Some(shell_tx);
    state.search_overlay_tx = Some(overlay_tx);
    state.search_engine = SearchEngine::HyperSearch;
    state.display = String::from(r"\\.\DISPLAY1");
    assert!(state.open_system_search_entry());
    assert_eq!(
        overlay_rx.try_recv(),
        Ok(crate::search::SearchOverlayCommand::Open {
            display: String::from(r"\\.\DISPLAY1"),
            seed: String::new(),
        }),
        "Win+S/Win+Q opens HyperSearch when that engine is selected"
    );
    assert!(
        shell_rx.try_recv().is_err(),
        "the intercepted chord never reaches native Win+S or Start"
    );
    assert_eq!(state.flyout.kind(), None);

    for theme in [Theme::Material, Theme::Nthing] {
        let mut state = bar(theme);
        let (shell_tx, shell_rx) = mpsc::channel();
        let (overlay_tx, overlay_rx) = mpsc::channel();
        state.shell_tx = Some(shell_tx);
        state.search_overlay_tx = Some(overlay_tx);
        state.search_engine = SearchEngine::Windows;
        assert!(state.open_system_search_entry());
        assert_eq!(
            state.flyout.kind(),
            Some(FlyoutKind::Start),
            "{theme:?}: the Windows engine opens Openotch's own Start search"
        );
        assert!(
            shell_rx.try_recv().is_err(),
            "{theme:?}: intercepted Win+S must never recurse into a native Search shell action"
        );
        assert!(overlay_rx.try_recv().is_err());
    }

    let mut off = bar(Theme::Material);
    off.mode = BarMode::Off;
    assert!(!off.open_system_search_entry());
    assert_eq!(off.flyout.kind(), None);
}

#[test]
fn bar_tokens_follow_the_live_accent_and_dynamic_flag_for_every_theme() {
    use openotch_ui::tokens;

    let accent = tokens::ACCENT_AMBER;
    for theme in [Theme::Ios, Theme::Material, Theme::Haze, Theme::Nthing] {
        let mut state = BarState {
            theme,
            accent,
            material_dynamic: false,
            ..BarState::default()
        };
        let plain = state.tokens();
        if theme == Theme::Nthing {
            assert_eq!(plain.accent, accent, "Nothing takes the live accent");
        } else if theme == Theme::Ios {
            assert_eq!(plain.accent, accent, "iOS takes the live accent");
        } else {
            assert_ne!(
                plain.accent,
                tokens::ACCENT_CYAN,
                "accent reaches {theme:?}"
            );
        }
        state.material_dynamic = true;
        let tinted = state.tokens();
        assert_eq!(tinted.accent, plain.accent);
        if theme.uses_dynamic_color() {
            assert_ne!(
                tinted.surface, plain.surface,
                "{theme:?}: dynamic tint lifts the surface"
            );
        } else {
            assert_eq!(
                tinted.surface, plain.surface,
                "{theme:?}: dynamic tint is ignored"
            );
        }
    }
}

#[test]
fn transparent_legacy_hit_targets_carry_a_visible_alpha_step_for_cpu_overlays() {
    let floor = 1.0 / 255.0;
    let mut peek = bar(Theme::Material);
    peek.auto_hide = true;
    peek.visibility = State::Peek;
    let mut rt = runtime(peek);
    rt.frame(0.0);
    let edge = element(&rt, "bar-edge");
    assert!(
        edge.fill.a >= floor && edge.fill.a < 0.01,
        "bar-edge needs alpha >= 1/255 under ULW_ALPHA, got {}",
        edge.fill.a
    );

    let mut rt = runtime(bar(Theme::Material));
    rt.frame(0.0);
    let body = element(&rt, "bar-body");
    assert!(
        body.fill.a >= floor && body.fill.a < 0.01,
        "the legacy hit band needs alpha >= 1/255 across its transparent gaps, got {}",
        body.fill.a
    );

    let mut rt = runtime(bar(Theme::Ios));
    rt.frame(0.0);
    let strip = element(&rt, "bar-ios-apps");
    assert!(
        strip.fill.a >= floor && strip.fill.a < 0.01,
        "the iOS dock hit strip needs alpha >= 1/255 above its floor, got {}",
        strip.fill.a
    );
}

#[test]
fn opening_quick_settings_requests_wifi_bluetooth_and_network_workers() {
    use openotch_platform::bluetooth::BluetoothCommand;
    use openotch_platform::network::NetworkCommand;
    use openotch_platform::wifi::WifiCommand;

    let mut state = bar(Theme::Material);
    let (network_tx, network_rx) = mpsc::channel();
    let (wifi_tx, wifi_rx) = mpsc::channel();
    let (bluetooth_tx, bluetooth_rx) = mpsc::channel();
    state.tray.network_tx = Some(network_tx);
    state.tray.wifi_tx = Some(wifi_tx);
    state.tray.bluetooth_tx = Some(bluetooth_tx);
    super::panels::open_panel(
        &mut state,
        super::flyout::FlyoutKind::QuickSettings,
        super::geometry::Rect::new(0.0, 0.0, 40.0, 40.0),
    );
    assert_eq!(network_rx.try_recv(), Ok(NetworkCommand::Refresh));
    assert_eq!(wifi_rx.try_recv(), Ok(WifiCommand::Refresh));
    assert_eq!(bluetooth_rx.try_recv(), Ok(BluetoothCommand::Refresh));
    assert!(network_rx.try_recv().is_err());
    assert!(wifi_rx.try_recv().is_err());
    assert!(bluetooth_rx.try_recv().is_err());
}

#[test]
fn search_overlay_failure_sets_and_dedupes_an_honest_bar_notice() {
    let mut state = bar(Theme::Material);
    assert!(state.report_search_overlay_failure("  HyperSearch could not be created  "));
    assert_eq!(
        state.notice.as_deref(),
        Some("HyperSearch could not be created")
    );
    assert!(!state.report_search_overlay_failure("HyperSearch could not be created"));
    assert!(state.report_search_overlay_failure("   "));
    assert_eq!(state.notice.as_deref(), Some("HyperSearch could not open"));
}

#[test]
fn legacy_capacity_grows_with_width_past_the_old_sixteen_cap() {
    let mut state = bar(Theme::Material);
    state.bar_width = 1920.0;
    state.apps = BarApps::fixture_many(24);
    let bar_tokens = state.tokens().bar();
    assert!(
        super::view::capacity(&state, &bar_tokens) >= 24,
        "the free band fits all 24 apps at 1920"
    );
    let (visible, hidden) = app_plan(&state);
    assert_eq!(visible.len(), 24);
    assert!(hidden.is_empty());
    let mut rt = Runtime::new(
        state,
        view,
        (1920.0, tokens::BAR_WINDOW_HEIGHT + 40.0),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    assert!(
        rt.find("bar-overflow").is_none(),
        "no ... tile when every app fits"
    );
    for index in 0..24usize {
        let key = app_key(&rt.state, index);
        assert!(
            rt.find(&key).is_some(),
            "app {index} renders without a fixed cap"
        );
    }

    let mut narrow = bar(Theme::Material);
    narrow.bar_width = 960.0;
    narrow.apps = BarApps::fixture_many(24);
    let (visible, hidden) = app_plan(&narrow);
    assert!(!hidden.is_empty());
    assert_eq!(visible.len() + hidden.len(), 24);
    let mut rt = Runtime::new(
        narrow,
        view,
        (960.0, tokens::BAR_WINDOW_HEIGHT + 40.0),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    assert!(rt.find("bar-overflow").is_some());
}

#[test]
fn ios_dock_capacity_follows_width_and_overflows_only_when_needed() {
    let mut wide = bar(Theme::Ios);
    wide.bar_width = 1280.0;
    wide.apps = BarApps::fixture_many(18);
    let (visible, hidden) = app_plan(&wide);
    assert_eq!(visible.len(), 18, "the dock shows every fitting app");
    assert!(hidden.is_empty());
    let mut rt = Runtime::new(
        wide,
        view,
        (1280.0, tokens::BAR_MAX_HEIGHT),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    assert!(
        rt.find("bar-overflow").is_none(),
        "no overflow tile at 1280"
    );
    for index in 0..18usize {
        let key = app_key(&rt.state, index);
        assert!(rt.find(&key).is_some(), "app {index} renders in the dock");
    }

    let mut narrow = bar(Theme::Ios);
    narrow.bar_width = 960.0;
    narrow.apps = BarApps::fixture_many(18);
    let (visible, hidden) = app_plan(&narrow);
    assert!(!hidden.is_empty(), "eighteen apps overflow 960");
    assert_eq!(visible.len(), 15);
    assert_eq!(hidden.len(), 3);
    let mut rt = Runtime::new(
        narrow,
        view,
        (960.0, tokens::BAR_WINDOW_HEIGHT + 40.0),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    let painted = rt
        .elements()
        .iter()
        .filter(|element| {
            element
                .key
                .as_deref()
                .is_some_and(|key| key.starts_with("bar-app-"))
        })
        .count();
    assert_eq!(painted, visible.len());
    assert!(rt.find("bar-overflow").is_some());
    press(&mut rt, "bar-overflow");
    assert!(matches!(rt.state.flyout, FlyoutState::Overflow { .. }));
    rt.frame(0.0);
    assert!(
        rt.find("bar-overflow-panel").is_some(),
        "the overflow row lists the hidden apps"
    );
    for index in &hidden {
        let key = app_key(&rt.state, *index);
        assert!(
            rt.find(&key).is_some(),
            "hidden app {index} reaches the overflow row"
        );
    }
}
