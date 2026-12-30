//! Nothing bar view, anchors, token use and palette tests.

use std::sync::mpsc;

use openotch_ui::rune::{App, ElementInfo, Env, Runtime};
use openotch_ui::theme::Theme;
use openotch_ui::tokens;

use crate::config::{SearchAffordance, TaskbarLayout};

use super::flyout::FlyoutState;
use super::model::{BarApps, BarTray};
use super::view;
use super::view::nothing::{anchors, app_plate_centre, nothing_date};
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
        taskbar_tray: true,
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

/// The stable view key of the app at one snapshot index.
fn app_key(state: &BarState, index: usize) -> String {
    format!("bar-app-{}", state.apps.snapshot.apps[index].id)
}

/// The stable view key of the app's persistent hover wash.
fn app_hover_key(state: &BarState, index: usize) -> String {
    format!("bar-app-hover-{}", state.apps.snapshot.apps[index].id)
}

/// The stable view key of the app's artwork or fallback glyph.
fn app_icon_key(state: &BarState, index: usize) -> String {
    format!("bar-icon-{}", state.apps.snapshot.apps[index].id)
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
fn nothing_paints_two_opaque_hairline_capsules_with_dark_plates() {
    let state = nothing_state(960.0, 540.0);
    let layout = anchors(&state, &state.tokens().bar());
    let mut rt = runtime(state);
    rt.frame(0.0);

    for (key, rect) in [
        ("bar-body", layout.capsule),
        ("bar-tray-capsule", layout.tray_capsule),
    ] {
        let capsule = element(&rt, key);
        assert_eq!(capsule.fill, tokens::NOTHING_BODY, "{key} fill");
        assert_eq!(capsule.fill.a, 0.96, "{key} is deep black glass");
        assert_eq!(
            capsule.border_color,
            Some(tokens::NOTHING_HAIRLINE),
            "{key} hairline"
        );
        assert!(
            (capsule.radius - tokens::BAR_NOTHING_RADIUS).abs() < 0.01,
            "{key} radius"
        );
        assert!((capsule.rect[0] - rect.x).abs() < 0.6, "{key} x");
        assert!((capsule.rect[1] - rect.y).abs() < 0.6, "{key} y");
        assert!((capsule.rect[2] - rect.width).abs() < 0.6, "{key} width");
        assert!(
            (capsule.rect[3] - tokens::BAR_NOTHING_HEIGHT).abs() < 0.6,
            "{key} height"
        );
    }
    let app = element(&rt, "bar-body");
    let tray = element(&rt, "bar-tray-capsule");
    assert!(
        (app.rect[2] - 342.0).abs() < 0.6,
        "the six-app capsule is 342 pt wide, got {:?}",
        app.rect
    );
    assert!(
        (app.rect[1] - 486.0).abs() < 0.6,
        "8 pt bottom margin below the 46 pt capsule"
    );
    assert!(
        (tray.rect[2] - 306.0).abs() < 0.6,
        "the tray capsule is 294 pt of content plus 2 x 6 pt padding"
    );
    assert!(
        (tray.rect[0] + tray.rect[2] - (960.0 - tokens::NOTHING_BAR_EDGE_MARGIN)).abs() < 0.6,
        "the tray capsule ends 8 pt from the trailing edge"
    );
    assert!(
        (tray.rect[0] - app.rect[0] - app.rect[2] - tokens::NOTHING_BAR_CLUSTER_GAP).abs() < 0.6,
        "capsules keep the 8 pt cluster gap"
    );

    let keys = [
        String::from("bar-start"),
        String::from("bar-search"),
        app_key(&rt.state, 1),
        app_key(&rt.state, 3),
        app_key(&rt.state, 0),
    ];
    for key in &keys {
        let plate = element(&rt, key);
        assert!(
            (plate.rect[2] - tokens::NOTHING_PLATE).abs() < 0.6
                && (plate.rect[3] - tokens::NOTHING_PLATE).abs() < 0.6,
            "{key} keeps its 36 x 36 plate: {:?}",
            plate.rect
        );
        assert_eq!(plate.fill, tokens::NOTHING_GLASS, "{key} glass plate fill");
        assert_eq!(plate.fill.a, 0.07, "{key} plate is a neutral white wash");
        assert!(
            (plate.radius - tokens::NOTHING_PLATE_RADIUS).abs() < 0.01,
            "{key} radius"
        );
        assert!(
            plate.rect[0] >= app.rect[0]
                && plate.rect[0] + plate.rect[2] <= app.rect[0] + app.rect[2],
            "{key} stays inside the app capsule"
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
    let notepad_key = app_key(&rt.state, 1);
    let notepad = children_of(&rt, &notepad_key);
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
    let fallback_key = app_key(&rt.state, missing);
    let fallback = children_of(&rt, &fallback_key);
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
fn nothing_tray_is_36_by_46_with_20_glyphs_and_a_84_clock() {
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
            (target.rect[2] - 36.0).abs() < 0.6 && (target.rect[3] - 46.0).abs() < 0.6,
            "{key} keeps its 36 x 46 hit target: {:?}",
            target.rect
        );
        let descendants = children_of(&rt, key);
        if key == "bar-battery" {
            assert!(
                descendants.iter().any(|element| {
                    (element.rect[2] - 20.0).abs() < 0.6 && (element.rect[3] - 20.0).abs() < 0.6
                }),
                "{key} drawn battery keeps a 20 pt box: {:?}",
                descendants
                    .iter()
                    .map(|element| (element.key.clone(), element.rect))
                    .collect::<Vec<_>>()
            );
        } else {
            let glyph = descendants
                .into_iter()
                .find(|element| element.role == "icon")
                .unwrap_or_else(|| panic!("{key} glyph"));
            assert!(
                (glyph.rect[2] - 20.0).abs() < 0.6 && (glyph.rect[3] - 20.0).abs() < 0.6,
                "{key} glyph is 20 pt: {:?}",
                glyph.rect
            );
        }
    }

    let clock = element(&rt, "bar-clock-target");
    assert!(
        (clock.rect[0] - layout.clock.x).abs() < 0.6
            && (clock.rect[2] - 84.0).abs() < 0.6
            && (clock.rect[3] - 46.0).abs() < 0.6,
        "the clock column is 84 x 46: {:?} vs {:?}",
        clock.rect,
        layout.clock
    );
    let time = element(&rt, "bar-clock");
    assert_eq!(time.text.as_deref(), Some("9:41"));
    let time_style = time.text_style.as_ref().expect("clock text style");
    assert_eq!(
        time_style.size, 16.0,
        "the dock clock is the 16 pt dot-matrix face"
    );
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
        (sliver.rect[2] - 6.0).abs() < 0.6 && (sliver.rect[3] - 46.0).abs() < 0.6,
        "the show-desktop sliver is 6 x 46"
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
    assert!((layout.tray_capsule.right() - layout.show_desktop.right() - 6.0).abs() < 0.01);
    assert!(
        (layout.tray.x - layout.tray_capsule.x - 6.0).abs() < 0.01,
        "the tray run sits inside the 6 pt capsule gutter"
    );
    assert!(
        (layout.tray_capsule.right() - (960.0 - tokens::NOTHING_BAR_EDGE_MARGIN)).abs() < 0.01,
        "the tray capsule hugs the trailing edge margin"
    );
    for rect in [
        layout.chevron,
        layout.wifi,
        layout.volume,
        layout.battery,
        layout.bell,
        layout.clock,
        layout.show_desktop,
    ] {
        assert!(
            rect.x >= layout.tray_capsule.x && rect.right() <= layout.tray_capsule.right(),
            "every tray target stays inside the tray capsule: {rect:?} vs {:?}",
            layout.tray_capsule
        );
    }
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
    let foreground_key = app_key(&rt.state, 1);
    let foreground = children_of(&rt, &foreground_key);
    let capsule = foreground
        .iter()
        .find(|element| {
            (element.rect[2] - tokens::NOTHING_STATE_CAPSULE_W).abs() < 0.6
                && (element.rect[3] - tokens::NOTHING_STATE_CAPSULE_H).abs() < 0.6
        })
        .expect("the 12 x 4 foreground capsule");
    assert_eq!(capsule.fill, tokens::NOTHING_ACCENT);
    assert!((capsule.radius - 2.0).abs() < 0.01);
    let plate = element(&rt, &foreground_key);
    let inset = plate.rect[1] + plate.rect[3] - (capsule.rect[1] + capsule.rect[3]);
    assert!(
        (inset - tokens::NOTHING_STATE_INSET).abs() < 0.6,
        "bottom inset 3"
    );

    // Media Player (index 3) is running, not foreground: a 4 pt dot instead.
    let running_key = app_key(&rt.state, 3);
    let running = children_of(&rt, &running_key);
    let dot = running
        .iter()
        .find(|element| {
            (element.rect[2] - tokens::NOTHING_STATE_DOT).abs() < 0.6
                && (element.rect[3] - tokens::NOTHING_STATE_DOT).abs() < 0.6
        })
        .expect("the 4 pt running dot");
    assert_eq!(dot.fill, tokens::NOTHING_ACCENT);

    // Terminal (index 4) is pinned only: no state mark.
    let idle_key = app_key(&rt.state, 4);
    let idle = children_of(&rt, &idle_key);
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
    let mut state = nothing_state(720.0, 540.0);
    state.apps = BarApps::fixture_overflow();
    let layout = anchors(&state, &state.tokens().bar());
    let overflow = layout.overflow.expect("twelve apps overflow 720 pt");
    assert!((overflow.width - 36.0).abs() < 0.01);
    assert!(layout.capsule.right() <= 720.0);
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
fn nothing_overflow_roster_and_centres_follow_the_split_capsule_capacity() {
    // At 900 pt the tray capsule leaves room for ten apps plus the overflow
    // plate, while the legacy whole-bar capacity still fits all twelve.
    let mut state = nothing_state(900.0, 540.0);
    state.apps = BarApps::fixture_overflow();
    let bar = state.tokens().bar();
    let layout = anchors(&state, &bar);
    assert!(layout.overflow.is_some(), "twelve apps overflow 900 pt");
    let order = state.apps.ordered();
    let visible: Vec<usize> = order
        .iter()
        .copied()
        .filter(|&index| app_plate_centre(&state, &bar, index).is_some())
        .collect();
    assert_eq!(
        visible.len(),
        10,
        "ten app plates fit beside the tray capsule"
    );
    assert_eq!(
        visible,
        order[..10],
        "visible plates are the ordered prefix"
    );
    let (_, hidden) = view::app_plan(&state);
    assert_eq!(
        hidden,
        order[10..],
        "the overflow roster is every app the split capsule hides"
    );
    let mut rt = runtime(state);
    rt.frame(0.0);
    let plate = element(&rt, "bar-overflow");
    let overflow = layout.overflow.expect("overflow plate");
    assert!((plate.rect[0] - overflow.x).abs() < 0.6);
    press(&mut rt, "bar-overflow");
    for index in &hidden {
        assert!(
            rt.find(&format!("overflow-app-{index}")).is_some(),
            "the overflow panel lists hidden app {index}"
        );
    }
    assert!(
        rt.find(&format!("overflow-app-{}", order[10])).is_some(),
        "the first hidden app is reachable"
    );
}

#[test]
fn nothing_hover_uses_the_persistent_wash_and_ios_magnify_spring() {
    let mut rt = runtime(nothing_state(960.0, 540.0));
    rt.frame(0.0);
    let plate_key = app_key(&rt.state, 1);
    let wash_key = app_hover_key(&rt.state, 1);
    let (x, y) = rt.find(&plate_key).expect("first app");
    // The hover wash exists before the pointer arrives, fully transparent.
    let idle = element(&rt, &wash_key);
    assert_eq!(idle.opacity, 0.0, "the idle hover wash is transparent");
    assert!((element(&rt, &plate_key).scale - 1.0).abs() < 0.001);

    rt.pointer_move(x, y);
    rt.frame(0.0);
    assert_eq!(rt.state.hovered, Some(1), "the pointer hovers Notepad");
    let start_opacity = element(&rt, &wash_key).opacity;
    let start_scale = element(&rt, &plate_key).scale;
    assert!(
        start_opacity < 1.0,
        "the hover wash fades in: {start_opacity}"
    );
    assert!(
        start_scale < tokens::BAR_MAGNIFY,
        "the plate grows: {start_scale}"
    );
    let mut previous_opacity = start_opacity;
    let mut peak_scale = start_scale;
    let mut overshot = false;
    for _ in 0..72 {
        rt.frame(1.0 / 120.0);
        let opacity = element(&rt, &wash_key).opacity;
        let scale = element(&rt, &plate_key).scale;
        assert!(
            (0.0..=1.0 + 1e-3).contains(&opacity),
            "the hover wash never overshoots: {opacity}"
        );
        assert!(
            opacity + 1e-3 >= previous_opacity,
            "the hover wash fades monotonically: {previous_opacity} -> {opacity}"
        );
        if scale > tokens::BAR_MAGNIFY + 1e-4 {
            overshot = true;
        }
        if scale > peak_scale {
            peak_scale = scale;
        }
        previous_opacity = opacity;
    }
    assert!(
        previous_opacity >= 0.99,
        "the wash lands on fully opaque: {previous_opacity}"
    );
    let settled_scale = element(&rt, &plate_key).scale;
    assert!(
        (settled_scale - tokens::BAR_MAGNIFY).abs() <= 0.005,
        "plate lands on BAR_MAGNIFY: {settled_scale}"
    );
    assert!(
        overshot,
        "the iOS POP magnify spring overshoots BAR_MAGNIFY before settling: peak {peak_scale}"
    );
    let plate = element(&rt, &plate_key);
    let capsule = element(&rt, "bar-body").rect;
    let painted_h = plate.rect[3] * plate.scale;
    assert!(
        painted_h <= capsule[3] + 0.5,
        "the magnified Nothing plate stays inside the capsule clip: {painted_h} <= {}",
        capsule[3]
    );

    // Leaving the plate fades the same persistent layer out and springs back.
    rt.pointer_move(4.0, 4.0);
    rt.frame(0.0);
    assert_eq!(rt.state.hovered, None);
    let leaving = element(&rt, &wash_key).opacity;
    assert!(leaving <= previous_opacity + 1e-3, "leaving never pops");
    for _ in 0..72 {
        rt.frame(1.0 / 120.0);
        let opacity = element(&rt, &wash_key).opacity;
        assert!(
            (0.0..=leaving + 1e-3).contains(&opacity),
            "the fade-out never jumps: {opacity}"
        );
    }
    assert!(
        element(&rt, &wash_key).opacity <= 0.01,
        "the wash returns to transparent"
    );
    assert!(
        (element(&rt, &plate_key).scale - 1.0).abs() <= 0.01,
        "the plate returns to rest"
    );
}

#[test]
fn nothing_search_field_row_is_a_hit_region_covering_its_magnifier() {
    use openotch_platform::search::SearchEngine;
    let mut state = nothing_state(960.0, 540.0);
    state.search_affordance = SearchAffordance::Field;
    state.search_engine = SearchEngine::HyperSearch;
    let (overlay_tx, overlay_rx) = mpsc::channel();
    state.search_overlay_tx = Some(overlay_tx);
    let mut rt = runtime(state);
    rt.frame(0.0);
    let rect = element(&rt, "bar-search-field").rect;
    let regions = rt.hit_regions().to_vec();
    assert!(
        regions
            .iter()
            .any(|region| (region[0] - rect[0]).abs() <= 0.6
                && (region[1] - rect[1]).abs() <= 0.6
                && (region[2] - (rect[0] + rect[2])).abs() <= 0.6
                && (region[3] - (rect[1] + rect[3])).abs() <= 0.6),
        "the Nothing search field row owns a native hit region: {rect:?} vs {regions:?}"
    );
    let x = rect[0] + rect[3] * 0.35;
    let y = rect[1] + rect[3] * 0.5;
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(
        overlay_rx.try_recv(),
        Ok(crate::search::SearchOverlayCommand::Open {
            display: String::new(),
            seed: String::new(),
        }),
        "pressing the Nothing field's leading magnifier opens HyperSearch"
    );
}

#[test]
fn nothing_anchors_track_widths_layouts_and_the_painted_tree() {
    let bar = nothing_state(960.0, 540.0).tokens().bar();
    let app_capsule = 342.0;
    let tray_capsule = 306.0;
    for (width, expected_x) in [
        (1920.0, 789.0),
        (1280.0, 469.0),
        (960.0, 296.0),
        (720.0, 56.0),
    ] {
        let state = nothing_state(width, 540.0);
        let layout = anchors(&state, &bar);
        let tray_x = width - tokens::NOTHING_BAR_EDGE_MARGIN - tray_capsule;
        assert!(
            (layout.capsule.x - expected_x).abs() < 0.01,
            "{width}: capsule x {} vs {expected_x}",
            layout.capsule.x
        );
        assert!((layout.capsule.width - app_capsule).abs() < 0.01);
        assert!((layout.capsule.y - 486.0).abs() < 0.01);
        assert!((layout.start.x - (expected_x + 6.0)).abs() < 0.01);
        assert!((layout.start.y - 491.0).abs() < 0.01);
        assert!(
            (layout.start.y + layout.start.height
                - (layout.capsule.y + (46.0 - 36.0) / 2.0 + 36.0))
                .abs()
                < 0.01
        );
        assert!((layout.search.x - (layout.start.right() + 6.0)).abs() < 0.01);
        assert!((layout.tray_capsule.x - tray_x).abs() < 0.01);
        assert!((layout.tray_capsule.width - tray_capsule).abs() < 0.01);
        assert!((layout.tray_capsule.y - 486.0).abs() < 0.01);
        assert!((layout.tray.x - (tray_x + 6.0)).abs() < 0.01);
        assert!((layout.show_desktop.x - layout.clock.right() - 8.0).abs() < 0.01);
        assert!(layout.start.x >= layout.capsule.x);
        assert!(
            layout.capsule.right() + tokens::NOTHING_BAR_CLUSTER_GAP
                <= layout.tray_capsule.x + 0.01,
            "{width}: capsules never overlap"
        );
        assert!(
            (layout.tray_capsule.right() - (width - tokens::NOTHING_BAR_EDGE_MARGIN)).abs() < 0.01
        );
        assert!(layout.tray_capsule.right() <= width);
        assert!(layout.show_desktop.right() <= layout.tray_capsule.right());
        assert!(layout.power.is_none());
    }
    // At 1280 the full app capsule is genuinely centred on the display.
    let centred = anchors(&nothing_state(1280.0, 540.0), &bar);
    assert!((centred.capsule.x - (1280.0 - centred.capsule.width) / 2.0).abs() < 0.01);

    // Split pins the app capsule to the leading edge, so Start leads at x = 6.
    let mut split = nothing_state(960.0, 540.0);
    split.layout = TaskbarLayout::Split;
    let layout = anchors(&split, &bar);
    assert_eq!(layout.capsule.x, 0.0);
    assert_eq!(layout.start.x, 6.0);
    assert_eq!(layout.search.x, 48.0);
    assert_eq!(layout.tray_capsule.x, 646.0);
    assert_eq!(layout.tray.x, 652.0);
    assert!(layout.capsule.right() + tokens::NOTHING_BAR_CLUSTER_GAP <= layout.tray_capsule.x);

    // Adaptive height moves both capsules with the bottom margin.
    let tall = nothing_state(1280.0, 720.0);
    let layout = anchors(&tall, &bar);
    assert_eq!(layout.capsule.y, 720.0 - 8.0 - 46.0);
    assert_eq!(layout.tray_capsule.y, 720.0 - 8.0 - 46.0);
    assert_eq!(layout.capsule.x, (1280.0 - app_capsule) / 2.0);

    // The search field widens Search and the app capsule, still clamped left.
    let mut field = nothing_state(960.0, 540.0);
    field.search_affordance = SearchAffordance::Field;
    let layout = anchors(&field, &bar);
    assert_eq!(layout.search.width, tokens::NOTHING_BAR_MENU_WIDTH);
    assert_eq!(layout.search.width, 188.0);
    assert_eq!(layout.capsule.width, app_capsule + 152.0);
    assert_eq!(layout.capsule.x, 144.0);
    assert!(layout.capsule.right() + tokens::NOTHING_BAR_CLUSTER_GAP <= layout.tray_capsule.x);

    // Hide drops Search and keeps the centred app capsule on the display.
    let mut hidden = nothing_state(960.0, 540.0);
    hidden.search_affordance = SearchAffordance::Hide;
    let layout = anchors(&hidden, &bar);
    assert_eq!(layout.search, crate::taskbar::geometry::Rect::default());
    assert_eq!(layout.capsule.width, 300.0);
    assert_eq!(layout.capsule.x, 330.0);
    assert_eq!(layout.capsule.x, (960.0 - 300.0) / 2.0);

    // A secondary display owns no tray capsule and keeps the app capsule centred.
    let mut secondary = nothing_state(960.0, 540.0);
    secondary.is_primary = false;
    let layout = anchors(&secondary, &bar);
    assert_eq!(
        layout.tray_capsule,
        crate::taskbar::geometry::Rect::default()
    );
    assert_eq!(layout.tray, crate::taskbar::geometry::Rect::default());
    assert_eq!(layout.bell, crate::taskbar::geometry::Rect::default());
    assert_eq!(layout.chevron, crate::taskbar::geometry::Rect::default());
    assert_eq!(layout.clock, crate::taskbar::geometry::Rect::default());
    assert_eq!(
        layout.show_desktop,
        crate::taskbar::geometry::Rect::default()
    );
    assert_eq!(layout.capsule.width, app_capsule);
    assert_eq!(layout.capsule.x, (960.0 - app_capsule) / 2.0);

    // Overflow reduces the app capacity and sits between the last visible app
    // and the tray capsule without touching it.
    let mut crowded = nothing_state(900.0, 540.0);
    crowded.apps = BarApps::fixture_overflow();
    let layout = anchors(&crowded, &bar);
    let overflow = layout.overflow.expect("overflow plate");
    assert_eq!(layout.capsule.width, 552.0);
    assert_eq!(layout.capsule.x, 26.0);
    assert!((overflow.width - 36.0).abs() < 0.01);
    assert!(
        overflow.right() + 6.0 == layout.capsule.right()
            && layout.capsule.right() + tokens::NOTHING_BAR_CLUSTER_GAP <= layout.tray_capsule.x
    );
    assert!(layout.capsule.right() <= 900.0);

    // Wide displays fit the whole twelve-app fixture without an overflow plate.
    let mut wide = nothing_state(1920.0, 540.0);
    wide.apps = BarApps::fixture_overflow();
    let layout = anchors(&wide, &bar);
    assert!(layout.overflow.is_none());
    assert_eq!(layout.capsule.width, 594.0);
    assert_eq!(layout.capsule.x, (1920.0 - 594.0) / 2.0);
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
    let tray = element(&rt, "bar-tray-capsule");
    assert!(
        (tray.rect[0] - (960.0 - tokens::NOTHING_BAR_EDGE_MARGIN - 306.0)).abs() < 0.6,
        "Split keeps the tray capsule at the trailing edge"
    );
}

#[test]
fn nothing_narrow_displays_reduce_apps_and_never_overlap() {
    let bar = nothing_state(720.0, 540.0).tokens().bar();
    for width in [720.0_f32, 600.0, 480.0, 420.0, 390.0, 370.0] {
        let mut state = nothing_state(width, 540.0);
        state.apps = BarApps::fixture_overflow();
        let layout = anchors(&state, &bar);
        let tray_x = width - tokens::NOTHING_BAR_EDGE_MARGIN - layout.tray_capsule.width;
        assert!(
            (layout.tray_capsule.x - tray_x).abs() < 0.01,
            "{width}: tray capsule x"
        );
        assert!(
            layout.capsule.right() + tokens::NOTHING_BAR_CLUSTER_GAP
                <= layout.tray_capsule.x + 0.01,
            "{width}: capsules overlap: {:?} vs {:?}",
            layout.capsule,
            layout.tray_capsule
        );
        assert!(layout.capsule.x >= 0.0 && layout.capsule.right() <= width);
        assert!(layout.start.width >= 32.0 && layout.start.height >= 32.0);
        assert!(
            layout.start.x >= layout.capsule.x && layout.start.right() <= layout.capsule.right()
        );
        if layout.search.width > 0.0 {
            assert!(
                layout.search.x >= layout.capsule.x
                    && layout.search.right() <= layout.capsule.right(),
                "{width}: search stays inside the app capsule"
            );
            assert!(layout.search.width >= 32.0 && layout.search.height >= 32.0);
        }
        if let Some(overflow) = layout.overflow {
            assert!(
                overflow.right() <= layout.capsule.right()
                    && overflow.width >= 32.0
                    && overflow.height >= 32.0,
                "{width}: overflow stays inside the app capsule"
            );
        }
        for rect in [
            layout.chevron,
            layout.wifi,
            layout.volume,
            layout.battery,
            layout.bell,
            layout.clock,
            layout.show_desktop,
        ] {
            assert!(
                rect.x >= layout.tray_capsule.x && rect.right() <= layout.tray_capsule.right(),
                "{width}: tray target leaves the tray capsule"
            );
        }
    }
    // 420 pt fits Start+Search with no app slot; 390 pt drops Search; 370 pt
    // is the exact Start-only + gap + tray minimum.
    let no_apps = anchors(
        &{
            let mut s = nothing_state(420.0, 540.0);
            s.apps = BarApps::fixture_overflow();
            s
        },
        &bar,
    );
    assert!(no_apps.overflow.is_none());
    assert_eq!(no_apps.capsule.width, 90.0);
    let start_only = anchors(
        &{
            let mut s = nothing_state(390.0, 540.0);
            s.apps = BarApps::fixture_overflow();
            s
        },
        &bar,
    );
    assert_eq!(start_only.search, crate::taskbar::geometry::Rect::default());
    assert!(start_only.overflow.is_none());
    assert_eq!(start_only.capsule.width, 48.0);
}

#[test]
fn nothing_secondary_narrow_displays_stay_inside_without_a_tray() {
    let bar = nothing_state(960.0, 540.0).tokens().bar();
    for (width, icon_expected) in [(360.0, true), (200.0, true), (120.0, true), (80.0, false)] {
        let mut state = nothing_state(width, 540.0);
        state.is_primary = false;
        state.apps = BarApps::fixture_overflow();
        let layout = anchors(&state, &bar);
        assert_eq!(
            layout.tray_capsule,
            crate::taskbar::geometry::Rect::default()
        );
        assert!(layout.capsule.x >= 0.0 && layout.capsule.right() <= width);
        assert_eq!(layout.search.width > 0.0, icon_expected, "{width}");
        if let Some(overflow) = layout.overflow {
            assert!(overflow.right() <= layout.capsule.right());
        }
        assert!(layout.capsule.width >= 48.0);
    }
}

#[test]
fn nothing_app_plate_centre_tracks_visible_slots_for_every_affordance() {
    for affordance in [
        SearchAffordance::Icon,
        SearchAffordance::Field,
        SearchAffordance::Hide,
    ] {
        let mut state = nothing_state(1280.0, 540.0);
        state.search_affordance = affordance;
        let bar = state.tokens().bar();
        let indices: Vec<usize> = state.apps.ordered();
        let index = indices[1];
        let centre = app_plate_centre(&state, &bar, index).expect("slot is on the bar");
        let mut rt = runtime(state);
        rt.frame(0.0);
        let key = app_key(&rt.state, index);
        // The painted plate must sit centred on the computed x.
        let plate = element(&rt, &key);
        assert!(
            (centre - (plate.rect[0] + plate.rect[2] / 2.0)).abs() < 0.6,
            "{affordance:?}: app_plate_centre {centre} vs painted {:?}",
            plate.rect
        );
    }
}

#[test]
fn nothing_dock_size_scales_capsule_plates_and_reservation() {
    for (size, delta) in [
        (crate::config::DockSize::Small, -4.0_f32),
        (crate::config::DockSize::Medium, 0.0_f32),
        (crate::config::DockSize::Large, 6.0_f32),
    ] {
        let mut state = nothing_state(960.0, 540.0);
        state.dock_size = size;
        let bar = state.tokens().bar();
        let layout = anchors(&state, &bar);
        let height = (tokens::BAR_NOTHING_HEIGHT + delta).max(32.0);
        let plate = (tokens::NOTHING_PLATE + delta).max(32.0);
        assert!(
            (layout.capsule.height - height).abs() <= 0.01,
            "{size:?}: capsule height {} vs {height}",
            layout.capsule.height
        );
        assert!(
            (layout.start.width - plate).abs() <= 0.01
                && (layout.start.height - plate).abs() <= 0.01,
            "{size:?}: Start plate scales with the capsule: {:?}",
            layout.start
        );
        assert!(
            layout.start.width >= 32.0 && layout.start.height >= 32.0,
            "{size:?}: Start hit target stays >= 32"
        );
        let expected_rest = height + tokens::BAR_THEME_BOTTOM_MARGIN;
        assert!(
            (super::view::resting_height(Theme::Nthing, size) - expected_rest).abs() <= 0.01,
            "{size:?}: reservation follows the chosen capsule height"
        );
        let mut rt = runtime(state);
        rt.frame(0.0);
        let capsule = element(&rt, "bar-body").rect;
        assert!(
            (capsule[3] - height).abs() <= 0.5,
            "{size:?}: rendered capsule height {} vs {height}",
            capsule[3]
        );
        let start = element(&rt, "bar-start").rect;
        assert!(
            (start[2] - plate).abs() <= 0.5 && (start[3] - plate).abs() <= 0.5,
            "{size:?}: rendered Start plate {:?} vs {plate}",
            start
        );
    }
}

#[test]
fn nothing_tray_off_hides_the_tray_capsule_and_keeps_start_and_apps() {
    let mut state = nothing_state(960.0, 540.0);
    state.taskbar_tray = false;
    let bar = state.tokens().bar();
    let layout = anchors(&state, &bar);
    assert_eq!(
        layout.tray_capsule.width, 0.0,
        "no tray capsule claims space"
    );
    assert_eq!(layout.tray.width, 0.0);
    for (name, rect) in [
        ("chevron", layout.chevron),
        ("wifi", layout.wifi),
        ("volume", layout.volume),
        ("battery", layout.battery),
        ("bell", layout.bell),
        ("clock", layout.clock),
        ("show_desktop", layout.show_desktop),
    ] {
        assert_eq!(
            rect.width, 0.0,
            "{name} has no tray target when the tray is off"
        );
        assert_eq!(
            rect.height, 0.0,
            "{name} has no tray height when the tray is off"
        );
    }
    assert!(
        (layout.capsule.center_x() - 480.0).abs() <= 1.0,
        "the app capsule recentres with no empty tray gap: {:?}",
        layout.capsule
    );
    let mut rt = runtime(state);
    rt.frame(0.0);
    let elements = rt.elements();
    assert!(
        key_index(&elements, "bar-tray-capsule").is_none(),
        "the hidden tray capsule does not paint"
    );
    assert!(
        key_index(&elements, "bar-body").is_some(),
        "the app capsule remains"
    );
    assert!(key_index(&elements, "bar-start").is_some(), "Start remains");
    assert!(
        elements.iter().any(|element| element
            .key
            .as_deref()
            .is_some_and(|key| key.starts_with("bar-app-"))),
        "apps remain"
    );
}

#[test]
fn nothing_app_hover_wash_shares_the_plate_box_and_keeps_the_icon_centred() {
    for hovered in [None, Some(1)] {
        let mut state = nothing_state(960.0, 540.0);
        state.hovered = hovered;
        let mut rt = runtime(state);
        rt.frame(0.0);
        let target = element(&rt, &app_key(&rt.state, 1));
        let wash = element(&rt, &app_hover_key(&rt.state, 1));
        let icon = element(&rt, &app_icon_key(&rt.state, 1));
        for (index, value) in wash.rect.iter().enumerate() {
            assert!(
                (value - target.rect[index]).abs() <= 0.6,
                "hover {hovered:?}: wash rect {:?} must equal plate rect {:?}",
                wash.rect,
                target.rect
            );
        }
        let plate_centre = [
            target.rect[0] + target.rect[2] / 2.0,
            target.rect[1] + target.rect[3] / 2.0,
        ];
        let icon_centre = [
            icon.rect[0] + icon.rect[2] / 2.0,
            icon.rect[1] + icon.rect[3] / 2.0,
        ];
        assert!(
            (plate_centre[0] - icon_centre[0]).abs() <= 0.6
                && (plate_centre[1] - icon_centre[1]).abs() <= 0.6,
            "hover {hovered:?}: icon centre {icon_centre:?} must sit on plate centre {plate_centre:?}"
        );
        let scale = if hovered.is_some() {
            tokens::BAR_MAGNIFY
        } else {
            1.0
        };
        assert!(
            (target.rect[2] - tokens::NOTHING_TRAY_TARGET * scale).abs() <= 0.6,
            "hover {hovered:?}: the plate keeps its 36 pt box under {scale}x scale, got {:?}",
            target.rect
        );
        if hovered.is_some() {
            assert!(
                (target.scale - tokens::BAR_MAGNIFY).abs() <= 0.01,
                "the hovered capsule magnifies as one box: {}",
                target.scale
            );
        }
        // Neighbours keep their own plates: the absolute wash never widens
        // the in-flow target or overlaps the next app.
        let next = element(&rt, &app_key(&rt.state, 2));
        assert!(
            target.rect[0] + target.rect[2] <= next.rect[0] + 0.6,
            "hover {hovered:?}: plates must not overlap"
        );
    }
}

#[test]
fn nothing_capacity_grows_with_display_width_past_the_old_sixteen_cap() {
    let bar = nothing_state(1920.0, 540.0).tokens().bar();
    let mut wide = nothing_state(1920.0, 540.0);
    wide.apps = BarApps::fixture_many(24);
    let layout = anchors(&wide, &bar);
    assert!(
        layout.overflow.is_none(),
        "24 apps fit 1920 without overflow"
    );
    let (visible, hidden) = view::app_plan(&wide);
    assert_eq!(visible.len(), 24);
    assert!(hidden.is_empty());
    let plate = tokens::NOTHING_PLATE;
    let expected_capsule =
        2.0 * plate + bar.gap + 24.0 * (plate + bar.gap) + 2.0 * tokens::NOTHING_BAR_GUTTER;
    assert!(
        (layout.capsule.width - expected_capsule).abs() < 0.01,
        "the capsule grows with 24 plates: {:?}",
        layout.capsule
    );
    assert!((layout.capsule.x - (1920.0 - layout.capsule.width) / 2.0).abs() < 0.01);
    assert!(layout.capsule.right() <= 1920.0);

    let mut narrow = nothing_state(960.0, 540.0);
    narrow.apps = BarApps::fixture_many(24);
    let layout = anchors(&narrow, &bar);
    assert!(
        layout.overflow.is_some(),
        "24 apps overflow the 960 capsule beside the tray"
    );
    let (visible, hidden) = view::app_plan(&narrow);
    assert!(!hidden.is_empty());
    assert_eq!(visible.len() + hidden.len(), 24);
    assert!(visible.len() < 16, "width limits the narrow capsule");
}

/// App targets in the current tree: stable key, accessible label and rect.
fn app_tiles(rt: &Runtime<BarState>) -> Vec<(String, String, [f32; 4])> {
    let mut tiles: Vec<_> = rt
        .elements()
        .into_iter()
        .filter_map(|element| {
            let key = element.key?;
            if !key.starts_with("bar-app-") || key.starts_with("bar-app-hover-") {
                return None;
            }
            Some((key, element.label.unwrap_or_default(), element.rect))
        })
        .collect();
    tiles.sort_by(|left, right| left.0.cmp(&right.0));
    tiles
}

/// One legacy (non-island) bar for a theme at a wide display.
fn legacy_bar_state(theme: Theme) -> BarState {
    let mut state = nothing_state(1920.0, 540.0);
    state.theme = theme;
    state.islands = false;
    state.accent = if theme == Theme::Ios {
        tokens::ACCENT_CYAN
    } else {
        tokens::NOTHING_ACCENT
    };
    state.apps = BarApps::fixture();
    state.sync_start_pins(&BarApps::fixture_base_start_pins());
    state
}

#[test]
fn app_targets_keep_their_identity_keys_and_hover_across_a_roster_permutation() {
    let notepad = BarApps::fixture().snapshot.apps[1].id.clone();
    let notepad_key = format!("bar-app-{notepad}");
    for theme in [Theme::Nthing, Theme::Material, Theme::Ios] {
        let mut rt = runtime(legacy_bar_state(theme));
        rt.frame(0.0);
        let before = app_tiles(&rt);
        assert_eq!(before.len(), 6, "{theme:?}: every fixture app is keyed");
        assert!(
            before
                .iter()
                .any(|(key, label, _)| key == &notepad_key && label.starts_with("Notepad")),
            "{theme:?}: the key carries the stable app id, not the snapshot index: {before:?}"
        );
        assert!(
            before.iter().all(|(key, _, _)| {
                let suffix = key.strip_prefix("bar-app-").unwrap_or_default();
                !(!suffix.is_empty() && suffix.chars().all(|c| c.is_ascii_digit()))
            }),
            "{theme:?}: no app target is keyed by a bare snapshot index: {before:?}"
        );
        let order_before = rt.state.apps.ordered_ids();
        if theme != Theme::Ios {
            // Hover Notepad before the permutation; legacy app buttons track
            // the pointer through state.hovered and preview_hover_app.
            let (x, y) = rt.find(&notepad_key).expect("Notepad target");
            rt.pointer_move(x, y);
            rt.frame(0.0);
            for _ in 0..72 {
                rt.frame(1.0 / 120.0);
            }
            assert_eq!(
                rt.state.hovered,
                Some(1),
                "{theme:?}: hover starts on Notepad's snapshot index"
            );
            assert_eq!(
                rt.state.preview_hover_app.as_ref(),
                Some(&notepad),
                "{theme:?}: the live hover identity names Notepad"
            );
            assert!(
                (element(&rt, &notepad_key).scale - tokens::BAR_MAGNIFY).abs() <= 0.005,
                "{theme:?}: Notepad magnifies under the pointer"
            );
        }
        // The worker re-enumerates foreground-first: snapshot indices permute
        // while the stable display order keeps every tile in its slot.
        let mut permuted = rt.state.apps.snapshot.clone();
        let position = permuted
            .apps
            .iter()
            .position(|app| app.foreground)
            .expect("fixture foreground app");
        let moved = permuted.apps.remove(position);
        permuted.apps.insert(0, moved);
        rt.update(|state, _tx| state.apps.apply(permuted));
        rt.frame(0.0);
        assert_eq!(
            rt.state.apps.ordered_ids(),
            order_before,
            "{theme:?}: display order stays fixed"
        );
        let after = app_tiles(&rt);
        assert_eq!(
            before.len(),
            after.len(),
            "{theme:?}: no target appears or disappears"
        );
        for (old, new) in before.iter().zip(after.iter()) {
            assert_eq!(old.0, new.0, "{theme:?}: the key set is unchanged");
            assert_eq!(
                old.1, new.1,
                "{theme:?}: key {} stays bound to the same app label",
                new.0
            );
            let old_centre = [old.2[0] + old.2[2] / 2.0, old.2[1] + old.2[3] / 2.0];
            let new_centre = [new.2[0] + new.2[2] / 2.0, new.2[1] + new.2[3] / 2.0];
            assert!(
                (old_centre[0] - new_centre[0]).abs() <= 0.01
                    && (old_centre[1] - new_centre[1]).abs() <= 0.01,
                "{theme:?}: key {} stays centred in its painted slot: {:?} -> {:?}",
                new.0,
                old.2,
                new.2
            );
            if theme == Theme::Ios || new.0 != notepad_key {
                for (a, b) in old.2.iter().zip(new.2.iter()) {
                    assert!(
                        (a - b).abs() <= 0.01,
                        "{theme:?}: key {} keeps its slot rect: {:?} -> {:?}",
                        new.0,
                        old.2,
                        new.2
                    );
                }
            }
        }
        if theme != Theme::Ios {
            let stale_owner = &rt.state.apps.snapshot.apps[1];
            assert_ne!(
                stale_owner.id, notepad,
                "{theme:?}: snapshot index 1 now names another app"
            );
            // state.hovered still holds the pre-permutation index; the live
            // hover identity must keep the magnify on Notepad's key.
            assert_eq!(
                rt.state.hovered,
                Some(1),
                "{theme:?}: the recorded index is stale until the pointer moves"
            );
            assert!(
                (element(&rt, &notepad_key).scale - tokens::BAR_MAGNIFY).abs() <= 0.005,
                "{theme:?}: hover stays on Notepad's identity after the permute"
            );
            let other_key = format!("bar-app-{}", stale_owner.id);
            assert!(
                (element(&rt, &other_key).scale - 1.0).abs() <= 0.001,
                "{theme:?}: the app now at the stale index is not magnified"
            );
            if theme == Theme::Nthing {
                let wash = format!("bar-app-hover-{notepad}");
                let other_wash = format!("bar-app-hover-{}", stale_owner.id);
                assert!(
                    (element(&rt, &wash).opacity - 1.0).abs() <= 0.01,
                    "the wash stays on Notepad's key"
                );
                assert!(
                    element(&rt, &other_wash).opacity <= 0.01,
                    "the app now at the stale index gets no hover wash"
                );
            }
            // Leaving the bar clears the hover even though state.hovered still
            // holds the pre-permutation snapshot index.
            rt.pointer_move(4.0, 4.0);
            rt.frame(0.0);
            assert_eq!(
                rt.state.hovered, None,
                "{theme:?}: leaving clears the stale hover index"
            );
            assert!(
                rt.state.preview_hover_app.is_none(),
                "{theme:?}: leaving clears the hover identity"
            );
            for _ in 0..72 {
                rt.frame(1.0 / 120.0);
            }
            assert!(
                (element(&rt, &notepad_key).scale - 1.0).abs() <= 0.01,
                "{theme:?}: Notepad's plate returns to rest"
            );
        }
    }
}
