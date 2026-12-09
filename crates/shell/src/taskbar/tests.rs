//! Bar state, model and view tests.

use std::sync::mpsc;

use openotch_platform::taskbar::AppsCommand;
use openotch_ui::rune::{Env, Runtime};
use openotch_ui::theme::{Theme, ThemeTokens};
use openotch_ui::tokens;

use super::model::{BarApps, BarTray};
use super::state::Event;
use super::view::slide_offset;
use super::{BarState, ShellAction, State, app_spec, step, view};

/// A deterministic state for one theme.
fn bar(theme: Theme) -> BarState {
    let accent = if theme == Theme::Nothing {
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
        ..BarState::default()
    }
}

/// A runtime sized for the bar canvas and its context menu.
fn runtime(state: BarState) -> Runtime<BarState> {
    Runtime::new(
        state,
        view,
        (tokens::BAR_WIDTH + 80.0, tokens::BAR_WINDOW_HEIGHT + 40.0),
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
    for theme in [Theme::Ios, Theme::Material, Theme::Haze, Theme::Nothing] {
        let expected = ThemeTokens::for_theme(theme).bar();
        let mut rt = runtime(bar(theme));
        rt.frame(0.0);

        let body = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("bar-body"))
            .unwrap_or_else(|| panic!("{theme:?} must draw a body"));
        assert!(
            (body.rect[3] - expected.height).abs() < 0.6,
            "{theme:?} body must be {} pt, got {:?}",
            expected.height,
            body.rect
        );

        for index in 0..6 {
            let key = format!("bar-app-{index}");
            let target = rt
                .elements()
                .into_iter()
                .find(|element| element.key.as_deref() == Some(key.as_str()))
                .unwrap_or_else(|| panic!("{theme:?} must draw {key}"));
            assert_eq!(target.role, "button", "{theme:?} {key} role");
            assert!(target.focusable, "{theme:?} {key} focusable");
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
fn pressing_an_app_sends_one_activation() {
    let (tx, rx) = mpsc::sync_channel(4);
    let mut state = bar(Theme::Ios);
    state.apps_tx = Some(tx);
    let mut rt = runtime(state);
    rt.frame(0.0);
    // Keys carry the snapshot index; Notepad is snapshot entry 1 but draws
    // first because it is pinned.
    press(&mut rt, "bar-app-1");
    assert_eq!(
        rx.try_recv(),
        Ok(AppsCommand::Activate {
            app: openotch_platform::taskbar::AppId::new("notepad"),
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
    let (tx, rx) = mpsc::channel();
    let mut state = bar(Theme::Material);
    state.shell_tx = Some(tx);
    state.search_bar = true;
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
fn a_static_bar_centres_the_app_strip_like_windows() {
    let mut rt = runtime(bar(Theme::Material));
    rt.frame(0.0);
    let body = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("bar-body"))
        .expect("body");
    let first = rt.find("bar-app-1").expect("first app");
    let last = rt.find("bar-app-5").expect("last app");
    let centre = (first.0 + last.0) / 2.0;
    let body_centre = body.rect[0] + body.rect[2] / 2.0;
    assert!(
        (centre - body_centre).abs() < 24.0,
        "the app strip centre {centre} must sit on the bar centre {body_centre}"
    );
}

#[test]
fn every_theme_draws_windows_controls_and_the_tray_cluster() {
    for theme in [Theme::Ios, Theme::Material, Theme::Haze, Theme::Nothing] {
        let mut rt = runtime(bar(theme));
        rt.frame(0.0);
        for key in [
            "bar-start",
            "bar-search",
            "bar-wifi",
            "bar-volume",
            "bar-battery",
            "bar-notifications",
            "bar-clock",
            "bar-date",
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
    let mut state = bar(Theme::Haze);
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
    let mut state = bar(Theme::Haze);
    state.apps = BarApps::default();
    let mut rt = runtime(state);
    rt.frame(0.0);
    assert!(
        rt.elements()
            .iter()
            .any(|element| element.text.as_deref() == Some("No open apps"))
    );

    let mut state = bar(Theme::Nothing);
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
            "taskbar-ios",
            "taskbar-material",
            "taskbar-haze",
            "taskbar-nothing"
        ]
    );
    for (_, scene) in spec.scenes {
        let mut first = BarState::default();
        scene(&mut first);
        let mut second = BarState::default();
        scene(&mut second);
        assert_eq!(first.theme, second.theme);
        assert_eq!(first.apps.snapshot, second.apps.snapshot);
        assert_eq!(first.visibility, State::Shown);
        assert_eq!(first.clock_label, "9:41");
        assert_eq!(first.edge_inset, tokens::BAR_BOTTOM_MARGIN);
        assert_eq!(first.tray.unread_notifications(), 2);
    }
}
