//! Nothing bar view, anchors, token use and palette tests.

use std::sync::mpsc;

use openotch_ui::rune::{App, ElementInfo, Env, Runtime};
use openotch_ui::theme::Theme;
use openotch_ui::tokens;

use crate::config::{SearchAffordance, TaskbarLayout};

use super::flyout::FlyoutState;
use super::model::{BarApps, BarTray};
use super::view;
use super::view::nothing::{anchors, nothing_date};
use super::{BarMode, BarState, ShellAction, State};

fn nothing_state(width: f32, height: f32) -> BarState {
    let mut state = BarState {
        theme: Theme::Nthing,
        mode: BarMode::Takeover,
        accent: tokens::NOTHING_ACCENT,
        visibility: State::Shown,
        layout: TaskbarLayout::Centered,
        apps: BarApps::fixture(),
        tray: BarTray::fixture(),
        edge_inset: tokens::BAR_THEME_BOTTOM_MARGIN,
        bar_width: width,
        bar_height: height,
        // The icon affordance keeps the capsule geometry assertions stable;
        // Field and Hide have their own cases below.
        search_affordance: SearchAffordance::Icon,
        clock_label: String::from("9:41"),
        date_label: String::from("Sunday, December 6"),
        clock_hhmm: u16::MAX,
        ..BarState::default()
    };
    state.sync_start_pins(&BarApps::fixture_base_start_pins());
    state
}

fn runtime(state: BarState) -> Runtime<BarState> {
    let width = state.bar_width;
    let height = state.bar_height;
    Runtime::new(state, view, (width, height), Env::new(true, 1.0))
}

fn element(rt: &Runtime<BarState>, key: &str) -> ElementInfo {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing {key}"))
}

fn key_index(elements: &[ElementInfo], key: &str) -> Option<usize> {
    elements
        .iter()
        .position(|element| element.key.as_deref() == Some(key))
}

fn is_descendant(elements: &[ElementInfo], mut index: usize, root: usize) -> bool {
    for _ in 0..elements.len() {
        match elements[index].parent {
            Some(parent) if parent == root => return true,
            Some(parent) if parent != index => index = parent,
            _ => return false,
        }
    }
    false
}

fn descendants(elements: &[ElementInfo], root: usize) -> Vec<&ElementInfo> {
    elements
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != root && is_descendant(elements, *index, root))
        .map(|(_, element)| element)
        .collect()
}

/// Descendants of one keyed element, failing if the key is missing.
fn children_of(rt: &Runtime<BarState>, key: &str) -> Vec<ElementInfo> {
    let elements = rt.elements();
    let root = key_index(&elements, key).unwrap_or_else(|| panic!("missing {key}"));
    descendants(&elements, root).into_iter().cloned().collect()
}

fn press(rt: &mut Runtime<BarState>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

#[test]
fn nothing_date_formats_the_short_upper_mono_date() {
    assert_eq!(nothing_date("Sunday, December 6"), "SUN, DEC 6");
    assert_eq!(nothing_date("Wednesday, January 14"), "WED, JAN 14");
    assert_eq!(nothing_date("Tuesday, September 30"), "TUE, SEP 30");
    assert_eq!(nothing_date("monday, may 4"), "MON, MAY 4");
    assert_eq!(nothing_date("Unparseable"), "UNPARSEABLE");
    assert_eq!(nothing_date("Sunday"), "SUNDAY");
}

#[test]
fn nothing_bar_is_one_opaque_hairline_capsule_with_dark_plates() {
    let state = nothing_state(960.0, 540.0);
    let layout = anchors(&state, &state.tokens().bar());
    let mut rt = runtime(state);
    rt.frame(0.0);

    let capsule = element(&rt, "bar-body");
    assert_eq!(capsule.fill, tokens::NOTHING_BODY);
    assert_eq!(capsule.fill.a, 1.0, "the capsule is opaque");
    assert_eq!(capsule.border_color, Some(tokens::NOTHING_HAIRLINE));
    assert!((capsule.radius - tokens::BAR_NOTHING_RADIUS).abs() < 0.01);
    assert!((capsule.rect[0] - layout.capsule.x).abs() < 0.6);
    assert!((capsule.rect[1] - layout.capsule.y).abs() < 0.6);
    assert!((capsule.rect[2] - layout.capsule.width).abs() < 0.6);
    assert!((capsule.rect[3] - tokens::BAR_NOTHING_HEIGHT).abs() < 0.6);
    assert!(
        (capsule.rect[2] - 676.0).abs() < 0.6,
        "the six-app capsule is 676 pt wide, got {:?}",
        capsule.rect
    );
    assert!((capsule.rect[1] - 480.0).abs() < 0.6, "8 pt bottom margin");

    for key in [
        "bar-start",
        "bar-search",
        "bar-app-1",
        "bar-app-3",
        "bar-app-0",
    ] {
        let plate = element(&rt, key);
        assert!(
            (plate.rect[2] - tokens::NOTHING_PLATE).abs() < 0.6
                && (plate.rect[3] - tokens::NOTHING_PLATE).abs() < 0.6,
            "{key} keeps its 40 x 40 plate: {:?}",
            plate.rect
        );
        assert_eq!(plate.fill, tokens::NOTHING_RAISED, "{key} plate fill");
        assert_eq!(plate.fill.hex(), "#101011ff");
        assert!(
            (plate.radius - tokens::NOTHING_PLATE_RADIUS).abs() < 0.01,
            "{key} radius"
        );
    }
    let start = element(&rt, "bar-start");
    assert!((start.rect[0] - layout.start.x).abs() < 0.6);
    assert!((start.rect[1] - layout.start.y).abs() < 0.6);
    let search = element(&rt, "bar-search");
    assert!((search.rect[0] - layout.search.x).abs() < 0.6);
    assert!(
        (search.rect[0] - (start.rect[0] + start.rect[2] + tokens::NOTHING_BAR_GAP)).abs() < 0.6,
        "plates sit on the 6 pt pitch"
    );
}

#[test]
fn nothing_start_mark_is_a_3x3_dot_grid_in_a_17_pt_box() {
    assert_eq!(tokens::NOTHING_START_MARK_DOT, 3.0);
    assert_eq!(tokens::NOTHING_START_MARK_PITCH, 7.0);
    assert_eq!(tokens::NOTHING_START_MARK_BOX, 17.0);
    assert_eq!(tokens::NOTHING_START_MARK_COUNT, 9);

    let mut rt = runtime(nothing_state(960.0, 540.0));
    rt.frame(0.0);
    let mark = element(&rt, "start-mark");
    assert!(
        (mark.rect[2] - 17.0).abs() < 0.6 && (mark.rect[3] - 17.0).abs() < 0.6,
        "the Start mark is a 17 pt box: {:?}",
        mark.rect
    );
    let dots: Vec<ElementInfo> = children_of(&rt, "start-mark")
        .into_iter()
        .filter(|element| {
            (element.rect[2] - 3.0).abs() < 0.6
                && (element.rect[3] - 3.0).abs() < 0.6
                && element.fill == tokens::NOTHING_TEXT
        })
        .collect();
    assert_eq!(dots.len(), 9, "nine 3 pt dots");
    let mut xs: Vec<f32> = dots.iter().map(|dot| dot.rect[0]).collect();
    let mut ys: Vec<f32> = dots.iter().map(|dot| dot.rect[1]).collect();
    xs.sort_by(|a, b| a.total_cmp(b));
    ys.sort_by(|a, b| a.total_cmp(b));
    xs.dedup_by(|a, b| (*a - *b).abs() < 0.1);
    ys.dedup_by(|a, b| (*a - *b).abs() < 0.1);
    assert_eq!(xs.len(), 3);
    assert_eq!(ys.len(), 3);
    for pair in xs.windows(2) {
        assert!((pair[1] - pair[0] - 7.0).abs() < 0.6, "7 pt x pitch");
    }
    for pair in ys.windows(2) {
        assert!((pair[1] - pair[0] - 7.0).abs() < 0.6, "7 pt y pitch");
    }
}

#[test]
fn nothing_artwork_is_26_and_the_fallback_is_the_20_folder_not_a_monogram() {
    let mut state = nothing_state(960.0, 540.0);
    state.sync_app_icons();
    let missing = state
        .apps
        .snapshot
        .apps
        .iter()
        .position(|app| app.icon.is_none())
        .expect("one fixture app has no icon");
    let mut rt = runtime(state);
    rt.frame(0.0);

    // Real artwork: the 26 pt pixels node with no theme tint fill.
    let notepad = children_of(&rt, "bar-app-1");
    let art = notepad
        .iter()
        .find(|element| {
            (element.rect[2] - tokens::BAR_NOTHING_ICON).abs() < 0.6
                && (element.rect[3] - tokens::BAR_NOTHING_ICON).abs() < 0.6
        })
        .unwrap_or_else(|| panic!("the 26 pt program artwork is missing"));
    assert_eq!(
        art.fill.a, 0.0,
        "the artwork node has no tint or fill overlay"
    );
    assert!(
        notepad
            .iter()
            .all(|element| !(element.role == "icon" && element.rect[2] < 24.0)),
        "a real icon never swaps to a fallback glyph"
    );

    // Missing artwork: the shared 20 pt folder glyph in secondary ink, no letter.
    let fallback = children_of(&rt, &format!("bar-app-{missing}"));
    let glyph = fallback
        .iter()
        .find(|element| {
            element.role == "icon"
                && (element.rect[2] - tokens::NOTHING_APP_FALLBACK).abs() < 0.6
                && (element.rect[3] - tokens::NOTHING_APP_FALLBACK).abs() < 0.6
        })
        .expect("the 20 pt folder fallback glyph");
    assert_eq!(glyph.text_color, Some(tokens::NOTHING_TEXT_SECONDARY));
    assert!(
        fallback.iter().all(
            |element| element.text.is_none() && element.text_color.is_none()
                || element.role == "icon"
        ),
        "no monogram text is drawn in a missing-icon plate"
    );
    assert!(
        rt.elements()
            .iter()
            .all(|element| element.text.as_deref() != Some("D")),
        "Nothing never draws a letter monogram"
    );
}

#[test]
fn nothing_tray_is_36_by_52_with_20_glyphs_and_a_84_clock() {
    let state = nothing_state(960.0, 540.0);
    let layout = anchors(&state, &state.tokens().bar());
    let mut rt = runtime(state);
    rt.frame(0.0);

    for key in [
        "bar-hidden-icons",
        "bar-wifi",
        "bar-volume",
        "bar-battery",
        "bar-notifications",
    ] {
        let target = element(&rt, key);
        assert!(
            (target.rect[2] - 36.0).abs() < 0.6 && (target.rect[3] - 52.0).abs() < 0.6,
            "{key} keeps its 36 x 52 hit target: {:?}",
            target.rect
        );
        let glyph = children_of(&rt, key)
            .into_iter()
            .find(|element| element.role == "icon")
            .unwrap_or_else(|| panic!("{key} glyph"));
        assert!(
            (glyph.rect[2] - 20.0).abs() < 0.6 && (glyph.rect[3] - 20.0).abs() < 0.6,
            "{key} glyph is 20 pt: {:?}",
            glyph.rect
        );
    }

    let clock = element(&rt, "bar-clock-target");
    assert!(
        (clock.rect[0] - layout.clock.x).abs() < 0.6
            && (clock.rect[2] - 84.0).abs() < 0.6
            && (clock.rect[3] - 52.0).abs() < 0.6,
        "the clock column is 84 x 52: {:?} vs {:?}",
        clock.rect,
        layout.clock
    );
    let time = element(&rt, "bar-clock");
    assert_eq!(time.text.as_deref(), Some("9:41"));
    let time_style = time.text_style.as_ref().expect("clock text style");
    assert_eq!(time_style.size, 20.0);
    assert_eq!(time.text_color, Some(tokens::NOTHING_TEXT));
    let date = element(&rt, "bar-date");
    assert_eq!(date.text.as_deref(), Some("SUN, DEC 6"));
    let date_style = date.text_style.as_ref().expect("date text style");
    assert_eq!(date_style.size, 9.0);
    assert_eq!(date_style.weight, 500.0);
    assert_ne!(
        date_style.family, time_style.family,
        "the date is mono, the clock is dot-matrix"
    );
    assert_eq!(date.text_color, Some(tokens::NOTHING_TEXT_SECONDARY));
    let time_center = time.rect[0] + time.rect[2] / 2.0;
    let date_center = date.rect[0] + date.rect[2] / 2.0;
    assert!(
        (time_center - date_center).abs() < 0.6,
        "the centred clock stacks time over date: {time_center} vs {date_center}"
    );
    let clock_center = clock.rect[0] + clock.rect[2] / 2.0;
    assert!(
        (time_center - clock_center).abs() < 0.6 && (date_center - clock_center).abs() < 0.6,
        "the centred clock centres time and date: {time_center}/{date_center} vs {clock_center}"
    );
    for (name, text) in [("time", &time), ("date", &date)] {
        assert!(
            text.rect[0] >= clock.rect[0] - 0.6
                && text.rect[0] + text.rect[2] <= clock.rect[0] + clock.rect[2] + 0.6,
            "the Nothing {name} stays inside the clock column: {:?} vs {:?}",
            text.rect,
            clock.rect
        );
    }

    let sliver = element(&rt, "bar-show-desktop");
    assert!(
        (sliver.rect[2] - 6.0).abs() < 0.6 && (sliver.rect[3] - 52.0).abs() < 0.6,
        "the show-desktop sliver is 6 x 52"
    );

    // Tray anchors sit inside the capsule with 2 pt target gaps and 8 pt group gaps.
    assert!((layout.tray.width - 294.0).abs() < 0.01);
    let targets = [
        layout.chevron,
        layout.wifi,
        layout.volume,
        layout.battery,
        layout.bell,
    ];
    for pair in targets.windows(2) {
        assert!((pair[1].x - pair[0].right() - 2.0).abs() < 0.01);
    }
    assert!((layout.clock.x - layout.bell.right() - 8.0).abs() < 0.01);
    assert!((layout.show_desktop.x - layout.clock.right() - 8.0).abs() < 0.01);
    assert!((layout.capsule.right() - layout.show_desktop.right() - 6.0).abs() < 0.01);
}

fn ink_of(element: &ElementInfo) -> openotch_ui::rune::Color {
    if let Some(color) = element.text_color {
        color
    } else {
        element.fill
    }
}

#[test]
fn nothing_clock_fits_the_widest_time_and_date_strings() {
    for scale in [1.0_f32, 1.5] {
        let mut state = nothing_state(
            if scale > 1.0 { 1280.0 } else { 960.0 },
            if scale > 1.0 { 720.0 } else { 540.0 },
        );
        state.clock_label = String::from("10:38 PM");
        state.date_label = String::from("Wednesday, September 30");
        let (width, height) = (state.bar_width, state.bar_height);
        let marker = state.bar_width;
        let spec = super::nthing_app_spec();
        let mut rt = App::new(spec)
            .init(move || state.clone())
            .headless_runtime((width, height), Env::new(true, scale));
        rt.frame(0.0);
        let clock = element(&rt, "bar-clock-target").rect;
        assert!(
            clock[2] >= 84.0 - 0.5,
            "@{scale}: the clock column never shrinks below its 84 pt token: {clock:?}"
        );
        let time = element(&rt, "bar-clock");
        let date = element(&rt, "bar-date");
        assert_eq!(date.text.as_deref(), Some("WED, SEP 30"));
        assert!(!time.text_cut, "@{scale}: time was cut");
        assert!(!date.text_cut, "@{scale}: date was cut");
        for (name, text) in [("time", &time), ("date", &date)] {
            let size = text
                .text_size
                .unwrap_or_else(|| panic!("@{scale}: {name} has no text size"));
            assert!(
                size[0] <= clock[2] + 0.5,
                "@{scale}: {name} {size:?} is wider than {clock:?} ({marker})"
            );
            assert!(
                text.rect[0] >= clock[0] - 0.6
                    && text.rect[0] + text.rect[2] <= clock[0] + clock[2] + 0.6,
                "@{scale}: {name} overflows the clock: {:?} vs {clock:?}",
                text.rect
            );
        }
    }
}

#[test]
fn nothing_tray_uses_white_battery_and_red_unread_with_no_green_or_pink() {
    let bar = nothing_state(960.0, 540.0).tokens().bar();
    assert_eq!(bar.battery_live, tokens::NOTHING_TEXT);
    assert_eq!(bar.unread_dot, tokens::NOTHING_ACCENT);
    assert_eq!(bar.unread_ink, Some(tokens::NOTHING_TEXT));
    assert_ne!(bar.battery_live, tokens::ACCENT_GREEN);
    assert_ne!(bar.unread_dot, tokens::ACCENT_RED);

    let mut rt = runtime(nothing_state(960.0, 540.0));
    rt.frame(0.0);
    let battery = children_of(&rt, "bar-battery");
    let battery_glyph = battery
        .iter()
        .find(|element| element.role == "icon")
        .expect("battery glyph");
    assert_eq!(
        battery_glyph.text_color,
        Some(tokens::NOTHING_TEXT),
        "the charging battery is white, never green"
    );
    let bell = children_of(&rt, "bar-notifications");
    assert!(
        bell.iter()
            .all(|element| ink_of(element) != tokens::ACCENT_GREEN),
        "no green ink in the Nothing tray"
    );
    let dot = bell
        .iter()
        .find(|element| {
            (element.rect[2] - tokens::NOTHING_UNREAD_DOT).abs() < 0.6
                && (element.rect[3] - tokens::NOTHING_UNREAD_DOT).abs() < 0.6
        })
        .expect("the 4 pt unread dot");
    assert_eq!(dot.fill, tokens::NOTHING_ACCENT);
    assert_eq!(dot.border_color, Some(tokens::NOTHING_TEXT));
    let bell_glyph = bell
        .iter()
        .find(|element| element.role == "icon")
        .expect("bell glyph");
    let dot_center = [
        dot.rect[0] + dot.rect[2] / 2.0,
        dot.rect[1] + dot.rect[3] / 2.0,
    ];
    assert!(
        (dot_center[0] - bell_glyph.rect[0] - bell_glyph.rect[2]).abs() < 0.6
            && (dot_center[1] - bell_glyph.rect[1]).abs() < 0.6,
        "the unread dot sits on the bell glyph's top-right corner: {dot_center:?} vs {:?}",
        bell_glyph.rect
    );
    for key in ["bar-battery", "bar-notifications", "bar-wifi", "bar-volume"] {
        for child in children_of(&rt, key) {
            assert_ne!(ink_of(&child), tokens::ACCENT_GREEN, "{key} green ink");
            assert_ne!(ink_of(&child), tokens::ACCENT_RED, "{key} pink ink");
            assert_ne!(child.fill, tokens::ACCENT_RED, "{key} pink fill");
        }
    }
}

#[test]
fn nothing_state_marks_use_the_red_dot_and_foreground_capsule() {
    let mut state = nothing_state(960.0, 540.0);
    // Terminal (index 4) stays pinned but not running in this state.
    state.apps.snapshot.apps[4].running = false;
    state.apps.snapshot.apps[4].foreground = false;
    let mut rt = runtime(state);
    rt.frame(0.0);
    // Notepad (index 1) is the fixture's foreground app; its capsule is 12 x 4.
    let foreground = children_of(&rt, "bar-app-1");
    let capsule = foreground
        .iter()
        .find(|element| {
            (element.rect[2] - tokens::NOTHING_STATE_CAPSULE_W).abs() < 0.6
                && (element.rect[3] - tokens::NOTHING_STATE_CAPSULE_H).abs() < 0.6
        })
        .expect("the 12 x 4 foreground capsule");
    assert_eq!(capsule.fill, tokens::NOTHING_ACCENT);
    assert!((capsule.radius - 2.0).abs() < 0.01);
    let plate = element(&rt, "bar-app-1");
    let inset = plate.rect[1] + plate.rect[3] - (capsule.rect[1] + capsule.rect[3]);
    assert!(
        (inset - tokens::NOTHING_STATE_INSET).abs() < 0.6,
        "bottom inset 3"
    );

    // Media Player (index 3) is running, not foreground: a 4 pt dot instead.
    let running = children_of(&rt, "bar-app-3");
    let dot = running
        .iter()
        .find(|element| {
            (element.rect[2] - tokens::NOTHING_STATE_DOT).abs() < 0.6
                && (element.rect[3] - tokens::NOTHING_STATE_DOT).abs() < 0.6
        })
        .expect("the 4 pt running dot");
    assert_eq!(dot.fill, tokens::NOTHING_ACCENT);

    // Terminal (index 4) is pinned only: no state mark.
    let idle = children_of(&rt, "bar-app-4");
    assert!(
        idle.iter()
            .all(|element| element.fill != tokens::NOTHING_ACCENT),
        "a pinned idle app draws no state mark"
    );
}

#[test]
fn nothing_controls_open_shared_panels_and_only_chords_stay_native() {
    use super::flyout::FlyoutKind;

    let (tx, rx) = mpsc::channel();
    let mut state = nothing_state(960.0, 540.0);
    state.shell_tx = Some(tx.clone());
    let mut rt = runtime(state);
    rt.frame(0.0);
    for (key, kind) in [
        ("bar-start", Some(FlyoutKind::Start)),
        ("bar-wifi", Some(FlyoutKind::QuickSettings)),
        ("bar-volume", Some(FlyoutKind::QuickSettings)),
        ("bar-battery", Some(FlyoutKind::QuickSettings)),
        ("bar-notifications", Some(FlyoutKind::Notifications)),
        ("bar-clock-target", Some(FlyoutKind::Calendar)),
        ("bar-hidden-icons", Some(FlyoutKind::TrayOverflow)),
    ] {
        press(&mut rt, key);
        assert_eq!(rt.state.flyout.kind(), kind, "{key}");
        assert!(
            rx.try_recv().is_err(),
            "{key} opens a shared panel, no chord"
        );
    }
    let mut state = nothing_state(960.0, 540.0);
    state.shell_tx = Some(tx.clone());
    let mut rt = runtime(state);
    rt.frame(0.0);
    // Search routes through the engine router: Windows emits Win+S and never
    // opens the internal Spotlight panel.
    press(&mut rt, "bar-search");
    assert_eq!(rx.try_recv(), Ok(ShellAction::Search));
    assert!(rx.try_recv().is_err(), "Search sends one action");
    assert_eq!(rt.state.flyout.kind(), None, "no internal Spotlight");
    press(&mut rt, "bar-show-desktop");
    assert_eq!(rx.try_recv(), Ok(ShellAction::ShowDesktop));
    assert!(rx.try_recv().is_err(), "show desktop sends one action");
}

#[test]
fn nothing_overflows_to_the_shared_panel_from_the_anchored_plate() {
    let mut state = nothing_state(900.0, 540.0);
    state.apps = BarApps::fixture_overflow();
    let layout = anchors(&state, &state.tokens().bar());
    let overflow = layout.overflow.expect("twelve apps overflow 900 pt");
    assert!((overflow.width - 40.0).abs() < 0.01);
    assert!(layout.capsule.right() <= 900.0);
    let (_, hidden) = view::app_plan(&state);
    assert!(!hidden.is_empty());

    let mut rt = runtime(state);
    rt.frame(0.0);
    let plate = element(&rt, "bar-overflow");
    assert!((plate.rect[0] - overflow.x).abs() < 0.6);
    assert!((plate.rect[1] - overflow.y).abs() < 0.6);
    assert!(rt.find("island-panel-overflow").is_none());
    assert!(rt.find("bar-overflow-panel").is_none());
    press(&mut rt, "bar-overflow");
    assert!(matches!(rt.state.flyout, FlyoutState::Overflow { .. }));
    rt.frame(0.0);
    assert!(
        rt.find("island-panel-overflow").is_some(),
        "the shared overflow panel opens"
    );
    assert!(rt.find("bar-overflow-panel").is_none());
    let last = *hidden.last().expect("overflow roster");
    assert!(rt.find(&format!("overflow-app-{last}")).is_some());
}

#[test]
fn nothing_never_magnifies_on_hover() {
    let mut rt = runtime(nothing_state(960.0, 540.0));
    rt.frame(0.0);
    let (x, y) = rt.find("bar-app-1").expect("first app");
    rt.pointer_move(x, y);
    rt.frame(0.0);
    let plate = element(&rt, "bar-app-1");
    assert!(
        (plate.scale - 1.0).abs() < 0.001,
        "no magnify: {}",
        plate.scale
    );
}

#[test]
fn nothing_anchors_track_widths_layouts_and_the_painted_tree() {
    let bar = nothing_state(960.0, 540.0).tokens().bar();
    let base_capsule = 676.0;
    for width in [1920.0, 960.0, 1280.0] {
        let state = nothing_state(width, 540.0);
        let layout = anchors(&state, &bar);
        let expected_x = (width - base_capsule) / 2.0;
        assert!(
            (layout.capsule.x - expected_x).abs() < 0.01,
            "{width}: capsule x"
        );
        assert!((layout.capsule.width - base_capsule).abs() < 0.01);
        assert!((layout.capsule.y - 480.0).abs() < 0.01);
        assert!((layout.start.x - (expected_x + 6.0)).abs() < 0.01);
        assert!((layout.start.y - 486.0).abs() < 0.01);
        assert!(
            (layout.start.y + layout.start.height
                - (layout.capsule.y + (52.0 - 40.0) / 2.0 + 40.0))
                .abs()
                < 0.01
        );
        assert!((layout.search.x - (layout.start.right() + 6.0)).abs() < 0.01);
        assert!((layout.tray.x - (expected_x + 376.0)).abs() < 0.01);
        assert!((layout.show_desktop.x - layout.clock.right() - 8.0).abs() < 0.01);
        assert!(layout.start.x >= layout.capsule.x);
        assert!(layout.show_desktop.right() <= layout.capsule.right());
        assert!(layout.power.is_none());
    }

    // Split pins the capsule to the leading edge, so Start leads at x = 6.
    let mut split = nothing_state(960.0, 540.0);
    split.layout = TaskbarLayout::Split;
    let layout = anchors(&split, &bar);
    assert_eq!(layout.capsule.x, 0.0);
    assert_eq!(layout.start.x, 6.0);
    assert_eq!(layout.search.x, 52.0);
    assert_eq!(layout.tray.x, 376.0);

    // Adaptive height moves the capsule with the bottom margin.
    let tall = nothing_state(1280.0, 720.0);
    let layout = anchors(&tall, &bar);
    assert_eq!(layout.capsule.y, 720.0 - 8.0 - 52.0);
    assert_eq!(layout.capsule.x, (1280.0 - base_capsule) / 2.0);

    // The search field widens the Search target and the capsule.
    let mut field = nothing_state(960.0, 540.0);
    field.search_affordance = SearchAffordance::Field;
    let layout = anchors(&field, &bar);
    assert_eq!(layout.search.width, tokens::NOTHING_BAR_MENU_WIDTH);
    assert_eq!(layout.search.width, 188.0);
    assert_eq!(layout.capsule.width, base_capsule + 148.0);
    assert_eq!(layout.capsule.x, (960.0 - layout.capsule.width) / 2.0);

    // A secondary display owns no tray, so the capsule shrinks to its plates.
    let mut secondary = nothing_state(960.0, 540.0);
    secondary.is_primary = false;
    let layout = anchors(&secondary, &bar);
    assert_eq!(layout.tray, crate::taskbar::geometry::Rect::default());
    assert_eq!(layout.bell, crate::taskbar::geometry::Rect::default());
    assert_eq!(layout.capsule.width, 374.0);
    assert_eq!(layout.capsule.x, (960.0 - 374.0) / 2.0);

    // Overflow anchors sit between the last visible app and the tray.
    let mut crowded = nothing_state(900.0, 540.0);
    crowded.apps = BarApps::fixture_overflow();
    let layout = anchors(&crowded, &bar);
    let overflow = layout.overflow.expect("overflow plate");
    assert!(overflow.right() + 8.0 <= layout.tray.x + 0.01);
    assert!(layout.capsule.right() <= 900.0);

    // Wide displays fit the whole twelve-app fixture without an overflow plate.
    let mut wide = nothing_state(1920.0, 540.0);
    wide.apps = BarApps::fixture_overflow();
    let layout = anchors(&wide, &bar);
    assert!(layout.overflow.is_none());
    assert!(layout.capsule.right() <= 1920.0);
}

#[test]
fn nothing_anchors_match_the_rendered_targets() {
    let state = nothing_state(960.0, 540.0);
    let layout = anchors(&state, &state.tokens().bar());
    let mut rt = runtime(state);
    rt.frame(0.0);
    for (key, rect) in [
        ("bar-start", layout.start),
        ("bar-search", layout.search),
        ("bar-hidden-icons", layout.chevron),
        ("bar-wifi", layout.wifi),
        ("bar-volume", layout.volume),
        ("bar-battery", layout.battery),
        ("bar-notifications", layout.bell),
        ("bar-clock-target", layout.clock),
        ("bar-show-desktop", layout.show_desktop),
    ] {
        let element = element(&rt, key);
        assert!((element.rect[0] - rect.x).abs() < 0.6, "{key} x");
        assert!((element.rect[1] - rect.y).abs() < 0.6, "{key} y");
        assert!((element.rect[2] - rect.width).abs() < 0.6, "{key} width");
        assert!((element.rect[3] - rect.height).abs() < 0.6, "{key} height");
    }
}

#[test]
fn nothing_split_layout_leads_with_the_controls() {
    let mut state = nothing_state(960.0, 540.0);
    state.layout = TaskbarLayout::Split;
    let mut rt = runtime(state);
    rt.frame(0.0);
    let capsule = element(&rt, "bar-body");
    let start = element(&rt, "bar-start");
    let search = element(&rt, "bar-search");
    assert!((capsule.rect[0]).abs() < 0.6, "Split anchors at x = 0");
    assert!(
        (start.rect[0] - 6.0).abs() < 0.6,
        "Start leads after gutter"
    );
    assert!(search.rect[0] > start.rect[0]);
}
