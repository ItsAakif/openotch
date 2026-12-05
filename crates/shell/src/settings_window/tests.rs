//! Unit and headless tests for the settings window.

use super::*;
use openotch_ui::rune::{Env, NativeDisplayId, Runtime};

/// A stand-in secondary target; only equality and routing are asserted here.
fn fake_secondary() -> DisplayTarget {
    DisplayTarget::Native(NativeDisplayId::Windows(42))
}

#[test]
fn set_shape_updates_state_and_sends_one_settings() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut state = SettingsWindowState {
        settings_tx: Some(tx),
        launch_at_startup: true,
        ..SettingsWindowState::default()
    };

    assert!(state.set_shape(Shape::Island));
    assert_eq!(state.shape, Shape::Island);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            schema: 1,
            shape: Shape::Island,
            surface: Surface::Black,
            display: DisplayChoice::Primary,
            launch_at_startup: true,
            reserve_space: false,
            exclude_from_capture: false,
        }),
        "a shape change carries the current launch flag"
    );
    assert!(rx.try_recv().is_err(), "exactly one settings message");

    assert!(!state.set_shape(Shape::Island));
    assert!(rx.try_recv().is_err(), "no message for a no-op");
}

#[test]
fn set_surface_updates_state_and_sends_one_settings() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut state = SettingsWindowState {
        settings_tx: Some(tx),
        shape: Shape::Island,
        ..SettingsWindowState::default()
    };

    assert_eq!(state.surface, Surface::Black, "the surface starts Black");
    assert!(state.set_surface(Surface::Glass));
    assert_eq!(state.surface, Surface::Glass);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            schema: 1,
            shape: Shape::Island,
            surface: Surface::Glass,
            display: DisplayChoice::Primary,
            launch_at_startup: false,
            reserve_space: false,
            exclude_from_capture: false,
        }),
        "a surface change carries the current shape"
    );
    assert!(rx.try_recv().is_err(), "exactly one settings message");

    assert!(!state.set_surface(Surface::Glass));
    assert!(rx.try_recv().is_err(), "no message for a no-op");
}

#[test]
fn toggle_startup_flips_state_and_sends_one_settings() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut state = SettingsWindowState {
        settings_tx: Some(tx),
        ..SettingsWindowState::default()
    };

    assert!(!state.launch_at_startup, "launch at login starts off");
    assert!(state.toggle_startup(), "the first press turns it on");
    assert!(state.launch_at_startup);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            schema: 1,
            shape: Shape::Notch,
            surface: Surface::Black,
            display: DisplayChoice::Primary,
            launch_at_startup: true,
            reserve_space: false,
            exclude_from_capture: false,
        })
    );
    assert!(rx.try_recv().is_err(), "exactly one settings message");

    assert!(!state.toggle_startup(), "the second press turns it off");
    assert!(!state.launch_at_startup);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            schema: 1,
            shape: Shape::Notch,
            surface: Surface::Black,
            display: DisplayChoice::Primary,
            launch_at_startup: false,
            reserve_space: false,
            exclude_from_capture: false,
        })
    );
    assert!(rx.try_recv().is_err(), "exactly one settings message");
}

#[test]
fn view_has_both_shape_selector_buttons_and_the_startup_toggle() {
    let viewport = (tokens::SETTINGS_WIDTH, tokens::SETTINGS_HEIGHT);
    let mut rt = Runtime::new(
        SettingsWindowState::default(),
        view,
        viewport,
        Env::new(true, 1.0),
    );
    rt.frame(0.0);

    assert!(
        rt.find("settings-shape-notch").is_some(),
        "the settings window has a Notch selector"
    );
    assert!(
        rt.find("settings-shape-island").is_some(),
        "the settings window has an Island selector"
    );
    assert!(
        rt.find("surface-black").is_some(),
        "the settings window has a Black surface selector"
    );
    assert!(
        rt.find("surface-graphite").is_some(),
        "the settings window has a Graphite surface selector"
    );
    assert!(
        rt.find("surface-glass").is_some(),
        "the settings window has a Glass surface selector"
    );
    assert!(
        has_text(&rt, "APPEARANCE"),
        "the surface controls sit in an Appearance section"
    );
    assert!(
        has_text(&rt, "WINDOW"),
        "the window controls sit in a Window section"
    );
    assert!(
        has_text(&rt, "ABOUT"),
        "the about row sits in an About section"
    );
    assert!(
        has_text(&rt, "Surface"),
        "the surface controls carry a Surface label"
    );
    assert!(
        rt.find("startup-toggle").is_some(),
        "the settings window has a real launch-at-login control"
    );
    assert!(
        rt.find("reserve-toggle").is_some(),
        "the settings window has a top-space control"
    );
    assert!(
        has_text(&rt, "Reserve top space"),
        "the top-space row carries its title"
    );
    assert!(
        has_text(&rt, "Maximized windows start below the notch"),
        "the top-space row carries its description"
    );
    assert!(
        rt.find("capture-toggle").is_some(),
        "the settings window has a capture-exclusion control"
    );
    assert!(
        has_text(&rt, "Hide from screenshots"),
        "the capture row carries its title"
    );
    assert!(
        has_text(&rt, "Keep the notch out of screen captures and recordings"),
        "the capture row carries its description"
    );
}

#[test]
fn view_exposes_the_header_sections_and_switch_geometry() {
    let viewport = (tokens::SETTINGS_WIDTH, tokens::SETTINGS_HEIGHT);
    let mut rt = Runtime::new(
        SettingsWindowState::default(),
        view,
        viewport,
        Env::new(true, 1.0),
    );
    rt.frame(0.0);

    assert!(
        has_text(&rt, "Openotch"),
        "the header carries the product name"
    );
    assert!(
        has_text(&rt, "Settings · v0.1.0"),
        "the header carries the settings version line"
    );
    assert!(has_text(&rt, "0.1.0"), "the About row carries the version");
    assert!(
        has_text(&rt, "MIT licensed · github.com/ItsAakif/openotch"),
        "the About row carries the licence and repository"
    );

    let startup = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("startup-toggle"))
        .expect("the launch-at-login switch lays out");
    assert_eq!(startup.role, "switch");
    assert_eq!(startup.label.as_deref(), Some("Launch at login"));
    assert!(startup.focusable, "the switch is keyboard focusable");
    assert!(
        (startup.rect[2] - tokens::SWITCH_WIDTH).abs() < 0.5,
        "switch width {}",
        startup.rect[2]
    );
    assert!(
        (startup.rect[3] - tokens::SWITCH_HEIGHT).abs() < 0.5,
        "switch height {}",
        startup.rect[3]
    );

    let selected = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("settings-shape-notch"))
        .expect("the selected shape segment lays out");
    assert_eq!(
        selected.fill,
        tokens::PILL_BONE,
        "the selected segment uses the bone fill"
    );
}

/// Whether any element in `rt` renders exactly `wanted`.
fn has_text(rt: &Runtime<SettingsWindowState>, wanted: &str) -> bool {
    rt.elements()
        .iter()
        .any(|element| element.text.as_deref() == Some(wanted))
}

#[test]
fn startup_toggle_press_flips_state_and_sends_one_settings() {
    let (tx, rx) = std::sync::mpsc::channel();
    let viewport = (tokens::SETTINGS_WIDTH, tokens::SETTINGS_HEIGHT);
    // `startup: None` keeps this test off the real Run key; the live app
    // supplies a `StartupWriter`.
    let mut rt = Runtime::new(
        SettingsWindowState {
            settings_tx: Some(tx),
            ..SettingsWindowState::default()
        },
        view,
        viewport,
        Env::new(true, 1.0),
    );
    rt.frame(0.0);

    let (x, y) = rt.find("startup-toggle").expect("startup toggle");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);

    assert!(
        rt.state.launch_at_startup,
        "the press flips the local state"
    );
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            schema: 1,
            shape: Shape::Notch,
            surface: Surface::Black,
            display: DisplayChoice::Primary,
            launch_at_startup: true,
            reserve_space: false,
            exclude_from_capture: false,
        })
    );
    assert!(rx.try_recv().is_err(), "exactly one settings message");
}

#[test]
fn settings_column_fits_the_fixed_window() {
    let viewport = (tokens::SETTINGS_WIDTH, tokens::SETTINGS_HEIGHT);
    let mut rt = Runtime::new(
        SettingsWindowState::default(),
        view,
        viewport,
        Env::new(true, 1.0),
    );
    rt.frame(0.0);

    // The capture row is inside the window and fully laid out.
    let (x, y) = rt.find("capture-toggle").expect("capture toggle lays out");
    assert!(
        y < tokens::SETTINGS_HEIGHT - tokens::CONTROL_HEIGHT,
        "the capture control starts above the window bottom: y {y}"
    );
    assert!(x > 0.0);

    // The About row keeps a full bottom inset instead of being clipped.
    let about = rt
        .elements()
        .into_iter()
        .find(|element| element.text.as_deref() == Some("ABOUT"))
        .map(|element| element.rect[1] + element.rect[3])
        .expect("the About row lays out");
    assert!(
        about + tokens::SETTINGS_PADDING <= tokens::SETTINGS_HEIGHT + 0.5,
        "the About row overflows the window: {about} + inset"
    );
}

#[test]
fn capture_toggle_flips_state_and_sends_one_settings() {
    let (tx, rx) = std::sync::mpsc::channel();
    let viewport = (tokens::SETTINGS_WIDTH, tokens::SETTINGS_HEIGHT);
    // `overlay: None` keeps this test off the live overlay; the live app
    // supplies the handle.
    let mut rt = Runtime::new(
        SettingsWindowState {
            settings_tx: Some(tx),
            ..SettingsWindowState::default()
        },
        view,
        viewport,
        Env::new(true, 1.0),
    );
    rt.frame(0.0);

    let (x, y) = rt.find("capture-toggle").expect("capture toggle");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);

    assert!(
        rt.state.exclude_from_capture,
        "the press flips the local state"
    );
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            schema: 1,
            shape: Shape::Notch,
            surface: Surface::Black,
            display: DisplayChoice::Primary,
            launch_at_startup: false,
            reserve_space: false,
            exclude_from_capture: true,
        })
    );
    assert!(rx.try_recv().is_err(), "exactly one settings message");

    let (x, y) = rt.find("capture-toggle").expect("capture toggle");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);

    assert!(
        !rt.state.exclude_from_capture,
        "the second press turns it off"
    );
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            schema: 1,
            shape: Shape::Notch,
            surface: Surface::Black,
            display: DisplayChoice::Primary,
            launch_at_startup: false,
            reserve_space: false,
            exclude_from_capture: false,
        })
    );
    assert!(rx.try_recv().is_err(), "exactly one settings message");
}

#[test]
fn surface_button_press_updates_state_and_sends_one_settings() {
    let (tx, rx) = std::sync::mpsc::channel();
    let viewport = (tokens::SETTINGS_WIDTH, tokens::SETTINGS_HEIGHT);
    let mut rt = Runtime::new(
        SettingsWindowState {
            settings_tx: Some(tx),
            ..SettingsWindowState::default()
        },
        view,
        viewport,
        Env::new(true, 1.0),
    );
    rt.frame(0.0);

    let (x, y) = rt.find("surface-graphite").expect("graphite button");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(rt.state.surface, Surface::Graphite);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            schema: 1,
            shape: Shape::Notch,
            surface: Surface::Graphite,
            display: DisplayChoice::Primary,
            launch_at_startup: false,
            reserve_space: false,
            exclude_from_capture: false,
        })
    );
    assert!(rx.try_recv().is_err(), "one press sends one Settings");

    // Re-pressing the selected surface is a no-op and sends nothing.
    let (x, y) = rt.find("surface-graphite").expect("graphite button");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(rx.try_recv().is_err(), "no message for a no-op");

    let (x, y) = rt.find("surface-glass").expect("glass button");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(rt.state.surface, Surface::Glass);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            schema: 1,
            shape: Shape::Notch,
            surface: Surface::Glass,
            display: DisplayChoice::Primary,
            launch_at_startup: false,
            reserve_space: false,
            exclude_from_capture: false,
        })
    );
    assert!(rx.try_recv().is_err(), "one press sends one Settings");
}

/// Fake writer that records each requested value and reports a fixed result.
struct FakeAppBar {
    calls: std::sync::Mutex<Vec<bool>>,
    result: Result<(), AppBarError>,
}

impl FakeAppBar {
    fn new(result: Result<(), AppBarError>) -> Arc<Self> {
        Arc::new(Self {
            calls: std::sync::Mutex::new(Vec::new()),
            result,
        })
    }

    fn calls(&self) -> Vec<bool> {
        self.calls
            .lock()
            .map(|calls| calls.clone())
            .unwrap_or_default()
    }
}

impl AppBarWriter for FakeAppBar {
    fn apply(&self, enabled: bool, reply: Sender<Result<(), AppBarError>>) {
        if let Ok(mut calls) = self.calls.lock() {
            calls.push(enabled);
        }
        let _ = reply.send(self.result);
    }
}

#[test]
fn reserve_toggle_applies_on_success_and_sends_one_settings() {
    let (tx, rx) = std::sync::mpsc::channel();
    let appbar = FakeAppBar::new(Ok(()));
    let writer: Arc<dyn AppBarWriter> = appbar.clone();
    let mut state = SettingsWindowState {
        settings_tx: Some(tx),
        appbar: Some(writer),
        ..SettingsWindowState::default()
    };

    assert!(!state.reserve_space, "reservation starts off");
    assert!(
        state.begin_toggle_reserve(),
        "the press starts exactly one request"
    );
    assert!(
        !state.reserve_space,
        "the setting changes only after the worker succeeds"
    );
    assert!(
        rx.try_recv().is_err(),
        "nothing is persisted before the result"
    );

    assert!(state.settle_reserve(), "a success reply flips the setting");
    assert!(state.reserve_space);
    assert!(
        state.reserve_pending.is_none(),
        "the pending request is settled"
    );
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            schema: 1,
            shape: Shape::Notch,
            surface: Surface::Black,
            display: DisplayChoice::Primary,
            launch_at_startup: false,
            reserve_space: true,
            exclude_from_capture: false,
        })
    );
    assert!(rx.try_recv().is_err(), "exactly one settings message");
    assert_eq!(appbar.calls(), vec![true]);

    assert!(state.begin_toggle_reserve());
    assert!(state.settle_reserve());
    assert!(!state.reserve_space);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            schema: 1,
            shape: Shape::Notch,
            surface: Surface::Black,
            display: DisplayChoice::Primary,
            launch_at_startup: false,
            reserve_space: false,
            exclude_from_capture: false,
        })
    );
    assert!(rx.try_recv().is_err(), "exactly one settings message");
    assert_eq!(appbar.calls(), vec![true, false]);
}

#[test]
fn reserve_toggle_failure_keeps_the_setting_off() {
    let (tx, rx) = std::sync::mpsc::channel();
    let appbar = FakeAppBar::new(Err(AppBarError::SetPos));
    let writer: Arc<dyn AppBarWriter> = appbar.clone();
    let mut state = SettingsWindowState {
        settings_tx: Some(tx),
        appbar: Some(writer),
        ..SettingsWindowState::default()
    };

    assert!(state.begin_toggle_reserve());
    assert!(
        !state.settle_reserve(),
        "a refused AppBar call changes nothing visible"
    );
    assert!(!state.reserve_space, "the setting stays off");
    assert!(rx.try_recv().is_err(), "a failed request persists nothing");
    assert_eq!(appbar.calls(), vec![true]);
}

#[test]
fn reserve_toggle_press_settles_and_persists_one_settings() {
    let (tx, rx) = std::sync::mpsc::channel();
    let appbar = FakeAppBar::new(Ok(()));
    let writer: Arc<dyn AppBarWriter> = appbar.clone();
    let viewport = (tokens::SETTINGS_WIDTH, tokens::SETTINGS_HEIGHT);
    let mut rt = openotch_ui::rune::App::new(app_spec())
        .init(move || SettingsWindowState {
            settings_tx: Some(tx),
            appbar: Some(writer),
            ..SettingsWindowState::default()
        })
        .headless_runtime(viewport, Env::new(true, 1.0));
    rt.frame(0.0);

    let (x, y) = rt.find("reserve-toggle").expect("reserve toggle");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);

    assert!(
        rt.state.reserve_space,
        "the worker result flips the local state"
    );
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            schema: 1,
            shape: Shape::Notch,
            surface: Surface::Black,
            display: DisplayChoice::Primary,
            launch_at_startup: false,
            reserve_space: true,
            exclude_from_capture: false,
        })
    );
    assert!(rx.try_recv().is_err(), "exactly one settings message");
    assert_eq!(appbar.calls(), vec![true]);
}

#[test]
fn monitor_targets_map_each_choice_with_primary_fallback() {
    let targets = MonitorTargets {
        primary: DisplayTarget::Primary,
        secondary: Some(fake_secondary()),
        follow: DisplayTarget::UnderPointer,
    };
    assert_eq!(
        targets.target_for(DisplayChoice::Primary),
        DisplayTarget::Primary
    );
    assert_eq!(
        targets.target_for(DisplayChoice::Secondary),
        fake_secondary()
    );
    assert_eq!(
        targets.target_for(DisplayChoice::FollowCursor),
        DisplayTarget::UnderPointer
    );
    assert!(targets.has_secondary());

    let single = MonitorTargets::default();
    assert!(!single.has_secondary());
    assert_eq!(
        single.target_for(DisplayChoice::Secondary),
        DisplayTarget::Primary,
        "Secondary falls back to Primary when no second display exists"
    );
    assert_eq!(
        single.target_for(DisplayChoice::FollowCursor),
        DisplayTarget::UnderPointer
    );
}

#[test]
fn monitor_buttons_send_one_settings_per_real_change() {
    let (tx, rx) = std::sync::mpsc::channel();
    let viewport = (tokens::SETTINGS_WIDTH, tokens::SETTINGS_HEIGHT);
    let mut rt = Runtime::new(
        SettingsWindowState {
            monitors: MonitorTargets {
                secondary: Some(fake_secondary()),
                ..MonitorTargets::default()
            },
            settings_tx: Some(tx),
            ..SettingsWindowState::default()
        },
        view,
        viewport,
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    assert_eq!(rt.state.display, DisplayChoice::Primary);

    // Follow cursor: a real change from Primary.
    let (x, y) = rt.find("monitor-cursor").expect("follow cursor button");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(rt.state.display, DisplayChoice::FollowCursor);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            schema: 1,
            shape: Shape::Notch,
            surface: Surface::Black,
            display: DisplayChoice::FollowCursor,
            launch_at_startup: false,
            reserve_space: false,
            exclude_from_capture: false,
        })
    );
    assert!(rx.try_recv().is_err(), "exactly one settings message");

    // Primary: a real change from Follow cursor.
    let (x, y) = rt.find("monitor-primary").expect("primary button");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(rt.state.display, DisplayChoice::Primary);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            schema: 1,
            shape: Shape::Notch,
            surface: Surface::Black,
            display: DisplayChoice::Primary,
            launch_at_startup: false,
            reserve_space: false,
            exclude_from_capture: false,
        })
    );
    assert!(rx.try_recv().is_err(), "exactly one settings message");

    // Secondary: enabled because a secondary target exists.
    let (x, y) = rt.find("monitor-secondary").expect("secondary button");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(rt.state.display, DisplayChoice::Secondary);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            schema: 1,
            shape: Shape::Notch,
            surface: Surface::Black,
            display: DisplayChoice::Secondary,
            launch_at_startup: false,
            reserve_space: false,
            exclude_from_capture: false,
        })
    );
    assert!(rx.try_recv().is_err(), "exactly one settings message");

    // Re-pressing the selected choice is a no-op.
    let (x, y) = rt.find("monitor-secondary").expect("secondary button");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(rx.try_recv().is_err(), "no message for a no-op");
}

#[test]
fn secondary_monitor_button_is_disabled_without_a_secondary_target() {
    let (tx, rx) = std::sync::mpsc::channel();
    let viewport = (tokens::SETTINGS_WIDTH, tokens::SETTINGS_HEIGHT);
    let mut rt = Runtime::new(
        SettingsWindowState {
            settings_tx: Some(tx),
            ..SettingsWindowState::default()
        },
        view,
        viewport,
        Env::new(true, 1.0),
    );
    rt.frame(0.0);

    let element = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("monitor-secondary"))
        .expect("the disabled control is still laid out");
    assert_eq!(element.label.as_deref(), Some("Secondary"));
    assert!(
        !element.focusable,
        "a disabled choice must not be keyboard focusable"
    );

    let (x, y) = rt.find("monitor-secondary").expect("secondary button");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(rt.state.display, DisplayChoice::Primary);
    assert!(
        rx.try_recv().is_err(),
        "a disabled control persists nothing and applies nothing"
    );
}

#[test]
fn view_has_the_three_monitor_buttons() {
    let viewport = (tokens::SETTINGS_WIDTH, tokens::SETTINGS_HEIGHT);
    let mut rt = Runtime::new(
        SettingsWindowState::default(),
        view,
        viewport,
        Env::new(true, 1.0),
    );
    rt.frame(0.0);

    assert!(
        has_text(&rt, "Monitor"),
        "the monitor row carries its label"
    );
    for key in ["monitor-primary", "monitor-secondary", "monitor-cursor"] {
        assert!(rt.find(key).is_some(), "the settings window has {key}");
    }
    assert!(has_text(&rt, "Primary"));
    assert!(has_text(&rt, "Secondary"));
    assert!(has_text(&rt, "Follow cursor"));
}
