//! Tray-overflow flyout state, chevron wiring, keyboard and failure tests.

use std::sync::mpsc;

use openotch_platform::focus::FocusCommand;
use openotch_platform::tray_overflow::{TrayOverflowCommand, TrayOverflowEvent};
use openotch_ui::rune::{ElementInfo, Env, Key, KeyEvent, Mods, Runtime};
use openotch_ui::theme::Theme;
use openotch_ui::tokens;

use super::flyout::{FlyoutKind, FlyoutState};
use super::geometry::Rect;
use super::model::{BarApps, BarTray};
use super::{BarMode, BarState, DismissReason, QuickPage, State, TrayOverflowPhase, view};

fn key_event(key: Key) -> KeyEvent {
    KeyEvent {
        key,
        mods: Mods::default(),
    }
}

fn runtime(state: BarState) -> Runtime<BarState> {
    let mut rt = Runtime::new(state, view, (960.0, 540.0), Env::new(true, 1.0));
    rt.frame(0.0);
    rt
}

fn material_state() -> BarState {
    BarState {
        theme: Theme::Material,
        accent: tokens::ACCENT_CYAN,
        mode: BarMode::Takeover,
        visibility: State::Shown,
        apps: BarApps::fixture(),
        tray: BarTray::fixture(),
        edge_inset: tokens::BAR_BOTTOM_MARGIN,
        bar_width: 960.0,
        bar_height: 540.0,
        ..BarState::default()
    }
}

fn nothing_state() -> BarState {
    BarState {
        theme: Theme::Nthing,
        accent: tokens::NOTHING_ACCENT,
        mode: BarMode::Takeover,
        visibility: State::Shown,
        apps: BarApps::fixture(),
        tray: BarTray::fixture(),
        edge_inset: tokens::BAR_THEME_BOTTOM_MARGIN,
        bar_width: 960.0,
        bar_height: 540.0,
        taskbar_tray: true,
        ..BarState::default()
    }
}

fn ios_tray_state() -> BarState {
    BarState {
        theme: Theme::Ios,
        accent: tokens::ACCENT_CYAN,
        mode: BarMode::Takeover,
        visibility: State::Shown,
        apps: BarApps::fixture(),
        tray: BarTray::fixture(),
        taskbar_tray: true,
        edge_inset: 0.0,
        bar_width: 960.0,
        bar_height: 540.0,
        ..BarState::default()
    }
}

fn open_tray_overflow(state: &mut BarState) {
    state
        .tray_overflow
        .apply_snapshot(BarTray::fixture_tray_overflow());
    let bar = state.tokens().bar();
    let anchor = super::view::tray_chevron_anchor(state, &bar);
    state.flyout = FlyoutState::open(FlyoutKind::TrayOverflow, anchor);
}

fn press(rt: &mut Runtime<BarState>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

fn element(rt: &Runtime<BarState>, key: &str) -> ElementInfo {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing {key}"))
}

fn text_present(rt: &Runtime<BarState>, wanted: &str) -> bool {
    rt.elements().iter().any(|element| {
        element.text.as_deref() == Some(wanted)
            || element
                .label
                .as_deref()
                .is_some_and(|label| label.contains(wanted))
    })
}

/// Buttons painted inside the tray-overflow flyout (not the bar chrome).
fn flyout_buttons(rt: &Runtime<BarState>) -> Vec<ElementInfo> {
    rt.elements()
        .into_iter()
        .filter(|element| {
            element.role == "button"
                && element
                    .key
                    .as_deref()
                    .is_some_and(|key| key.starts_with("tray-overflow-"))
        })
        .collect()
}

#[test]
fn material_chevron_opens_tray_overflow_anchored_to_its_rect_without_shell_action() {
    let (shell_tx, shell_rx) = mpsc::channel();
    let (worker_tx, worker_rx) = mpsc::channel();
    let mut state = material_state();
    state.shell_tx = Some(shell_tx);
    state.tray_overflow.tx = Some(worker_tx);
    let mut rt = runtime(state);
    let chevron = element(&rt, "bar-hidden-icons");
    press(&mut rt, "bar-hidden-icons");
    assert_eq!(rt.state.flyout.kind(), Some(FlyoutKind::TrayOverflow));
    let anchor = rt.state.flyout.anchor().expect("anchor");
    assert!(
        (anchor.x - chevron.rect[0]).abs() < 0.6,
        "x {anchor:?} vs {:?}",
        chevron.rect
    );
    assert!(
        (anchor.y - chevron.rect[1]).abs() < 0.6,
        "y {anchor:?} vs {:?}",
        chevron.rect
    );
    assert!((anchor.width - chevron.rect[2]).abs() < 0.6);
    assert!((anchor.height - chevron.rect[3]).abs() < 0.6);
    assert_eq!(
        worker_rx.try_recv(),
        Ok(TrayOverflowCommand::Refresh),
        "opening sends exactly one Refresh"
    );
    assert!(worker_rx.try_recv().is_err(), "no duplicate Refresh");
    assert!(
        shell_rx.try_recv().is_err(),
        "no HiddenIcons or Win+B shell action"
    );
    assert_eq!(rt.state.quick_page, QuickPage::Root);
    assert_ne!(rt.state.flyout.kind(), Some(FlyoutKind::QuickSettings));
    assert_eq!(rt.state.tray_overflow.phase, TrayOverflowPhase::Loading);
}

#[test]
fn nothing_chevron_opens_tray_overflow_anchored_to_its_target() {
    let (shell_tx, shell_rx) = mpsc::channel();
    let (worker_tx, worker_rx) = mpsc::channel();
    let mut state = nothing_state();
    state.shell_tx = Some(shell_tx);
    state.tray_overflow.tx = Some(worker_tx);
    let layout = super::view::nothing::anchors(&state, &state.tokens().bar());
    let mut rt = runtime(state);
    let chevron = element(&rt, "bar-hidden-icons");
    press(&mut rt, "bar-hidden-icons");
    assert_eq!(rt.state.flyout.kind(), Some(FlyoutKind::TrayOverflow));
    let anchor = rt.state.flyout.anchor().expect("anchor");
    assert!((anchor.x - layout.chevron.x).abs() < 0.01);
    assert!((anchor.y - layout.chevron.y).abs() < 0.01);
    assert!((anchor.x - chevron.rect[0]).abs() < 0.6);
    assert_eq!(worker_rx.try_recv(), Ok(TrayOverflowCommand::Refresh));
    assert!(worker_rx.try_recv().is_err());
    assert!(shell_rx.try_recv().is_err(), "the chevron sends no chord");
    assert_ne!(rt.state.flyout.kind(), Some(FlyoutKind::QuickSettings));
    assert!(rt.find("island-panel-tray-overflow").is_some());
}

#[test]
fn ios_tray_chevron_opens_tray_overflow_anchored_to_its_target() {
    let (worker_tx, worker_rx) = mpsc::channel();
    let mut state = ios_tray_state();
    state.tray_overflow.tx = Some(worker_tx);
    let mut rt = runtime(state);
    let chevron = element(&rt, "bar-hidden-icons");
    press(&mut rt, "bar-hidden-icons");
    assert_eq!(rt.state.flyout.kind(), Some(FlyoutKind::TrayOverflow));
    let anchor = rt.state.flyout.anchor().expect("anchor");
    assert!(
        (anchor.x - chevron.rect[0]).abs() < 6.0,
        "the opt-in dock tray clock may exceed its minimum width: {anchor:?} vs {:?}",
        chevron.rect
    );
    assert!(
        (anchor.y - chevron.rect[1]).abs() < 0.6,
        "{anchor:?} vs {:?}",
        chevron.rect
    );
    assert_eq!(worker_rx.try_recv(), Ok(TrayOverflowCommand::Refresh));
    assert!(rt.find("island-panel-tray-overflow").is_some());
}

#[test]
fn fixture_renders_monogram_plates_and_accessible_names_with_no_fake_logos() {
    let mut state = material_state();
    open_tray_overflow(&mut state);
    let rt = runtime(state);
    let panel = element(&rt, "island-panel-tray-overflow");
    let strip_width = tokens::TRAY_OVERFLOW_TARGET * 3.0
        + tokens::TRAY_OVERFLOW_GRID_GAP * 2.0
        + tokens::TRAY_OVERFLOW_PADDING * 2.0;
    let strip_height = tokens::TRAY_OVERFLOW_ROW + tokens::TRAY_OVERFLOW_PADDING * 2.0;
    assert!(
        (panel.rect[2] - strip_width).abs() < 0.6,
        "three icons are a fit-content strip: {:?}",
        panel.rect
    );
    assert!(
        (panel.rect[3] - strip_height).abs() < 0.6,
        "three icons are one 52 pt row: {:?}",
        panel.rect
    );
    assert!(rt.find("tray-overflow-icon-0").is_some());
    assert!(rt.find("tray-overflow-icon-1").is_some());
    assert!(rt.find("tray-overflow-icon-2").is_some());
    assert!(rt.find("tray-overflow-icon-3").is_none());
    assert!(text_present(&rt, "USB eject"));
    assert!(text_present(&rt, "Docker"));
    assert!(text_present(&rt, "Background sync"));
    assert!(
        rt.elements().iter().all(|element| !matches!(
            element.text.as_deref(),
            Some("USB eject" | "Docker" | "Background sync" | "Hidden tray icons")
        )),
        "the compact grid paints icons only: names live in labels and tooltips"
    );
    for (key, label, help, monogram) in [
        (
            "tray-overflow-icon-0",
            "USB eject",
            "Safely remove hardware",
            "UE",
        ),
        ("tray-overflow-icon-1", "Docker", "Docker Desktop", "D"),
        (
            "tray-overflow-icon-2",
            "Background sync",
            "Background sync",
            "BS",
        ),
    ] {
        let target = element(&rt, key);
        assert_eq!(target.role, "button");
        assert_eq!(target.label.as_deref(), Some(label));
        assert_eq!(target.help.as_deref(), Some(help));
        assert!(target.focusable);
        assert!(
            text_present(&rt, monogram),
            "monogram {monogram} for {label}"
        );
    }
    let item = element(&rt, "tray-overflow-icon-0");
    assert!((item.rect[3] - tokens::TRAY_OVERFLOW_ROW).abs() < 0.6);
    assert_eq!(
        super::monogram_label("USB eject"),
        "UE",
        "two-word names use two initials"
    );
    assert_eq!(super::monogram_label("Docker"), "D");
    assert_eq!(super::monogram_label("   "), "?");
}

#[test]
fn compact_overflow_is_an_icon_only_strip_and_ignores_removable_drives() {
    let anchor = Rect::new(500.0, 492.0, 40.0, 40.0);
    let mut state = material_state();
    let mut snapshot = BarTray::fixture_tray_overflow();
    snapshot.items[0].icon = Some(openotch_platform::tray_overflow::TrayIconImage {
        width: 2,
        height: 2,
        rgba: vec![255; 16],
    });
    state.tray_overflow.apply_snapshot(snapshot);
    state
        .tray_overflow
        .apply_removable_snapshot(BarTray::fixture_removable());
    state.flyout = FlyoutState::open(FlyoutKind::TrayOverflow, anchor);
    let rt = runtime(state);
    let panel = element(&rt, "island-panel-tray-overflow").rect;
    assert!(
        (panel[2] - 132.0).abs() <= 0.6,
        "three icons fit content at 132 DIP: {panel:?}"
    );
    assert!(
        (panel[3] - 52.0).abs() <= 0.6,
        "three icons form one 52 DIP strip: {panel:?}"
    );
    assert!(panel[2] < tokens::TRAY_OVERFLOW_PANEL_WIDTH);
    assert!(panel[3] < 60.0);

    // Real pixels replace the monogram plate and fill the 24 pt glyph box.
    let glyph = element(&rt, "tray-overflow-glyph-0").rect;
    assert!(
        (glyph[2] - tokens::TRAY_OVERFLOW_GLYPH).abs() <= 0.6,
        "real icon glyph box: {glyph:?}"
    );
    assert!(rt.find("tray-overflow-monogram-0").is_none());
    assert!(rt.find("tray-overflow-monogram-1").is_some());
    assert!(rt.find("tray-overflow-monogram-2").is_some());

    let cells: Vec<_> = (0..3)
        .map(|index| element(&rt, &format!("tray-overflow-icon-{index}")).rect)
        .collect();
    for (index, cell) in cells.iter().enumerate() {
        assert!(
            (cell[2] - tokens::TRAY_OVERFLOW_TARGET).abs() <= 0.6
                && (cell[3] - tokens::TRAY_OVERFLOW_ROW).abs() <= 0.6,
            "cell {index} is a 36 pt square: {cell:?}"
        );
        assert!(
            (cell[1] - cells[0][1]).abs() <= 0.6,
            "the three icons share one row"
        );
    }
    assert!(cells[0][0] < cells[1][0] && cells[1][0] < cells[2][0]);
    assert!(
        (cells[1][0]
            - cells[0][0]
            - (tokens::TRAY_OVERFLOW_TARGET + tokens::TRAY_OVERFLOW_GRID_GAP))
            .abs()
            <= 0.6,
        "cells keep a tight 4 pt gap"
    );
    assert!(
        (cells[0][0] - (panel[0] + tokens::TRAY_OVERFLOW_PADDING)).abs() <= 0.6,
        "the strip starts at the 8 pt padding"
    );

    // The flyout paints no Manage row, removable-drive list, Eject pill or
    // header; those backend states stay in the model but not in this panel.
    for key in [
        "tray-overflow-manage",
        "tray-overflow-manage-title",
        "tray-overflow-manage-taskmgr",
        "tray-overflow-manage-diskmgmt",
        "tray-overflow-manage-safely-remove",
        "tray-overflow-drives",
        "tray-overflow-drive-0",
        "tray-overflow-eject-0",
        "tray-overflow-header",
    ] {
        assert!(rt.find(key).is_none(), "no {key} in the icon-only flyout");
    }
    assert!(
        rt.elements().iter().all(|element| !matches!(
            element.text.as_deref(),
            Some(
                "USB eject"
                    | "Docker"
                    | "Background sync"
                    | "Hidden tray icons"
                    | "Manage"
                    | "Task Manager"
                    | "Disk Management"
                    | "Safely Remove Hardware"
                    | "USB Drive"
                    | "Backup Disk"
                    | "Eject"
                    | "Removable drives"
            )
        )),
        "only icons are painted: names, tips and actions live in labels/help"
    );
    let buttons = flyout_buttons(&rt);
    assert_eq!(buttons.len(), 3, "only the three icons are buttons");
    assert!(buttons.iter().all(|button| {
        button
            .key
            .as_deref()
            .is_some_and(|key| key.starts_with("tray-overflow-icon-"))
    }));
}

#[test]
fn many_icons_fill_one_single_row_and_wrap_past_eight() {
    let anchor = Rect::new(500.0, 492.0, 40.0, 40.0);
    let mut state = material_state();
    state
        .tray_overflow
        .apply_snapshot(BarTray::fixture_tray_overflow_many());
    state.flyout = FlyoutState::open(FlyoutKind::TrayOverflow, anchor);
    let rt = runtime(state);
    let panel = element(&rt, "island-panel-tray-overflow").rect;
    let columns = tokens::TRAY_OVERFLOW_COLUMNS as f32;
    let gaps = (columns - 1.0) * tokens::TRAY_OVERFLOW_GRID_GAP;
    let cell =
        (tokens::TRAY_OVERFLOW_PANEL_WIDTH - tokens::TRAY_OVERFLOW_PADDING * 2.0 - gaps) / columns;
    assert!(
        (panel[2] - tokens::TRAY_OVERFLOW_PANEL_WIDTH).abs() <= 0.6,
        "eight icons fill one compact 320 DIP strip: {panel:?}"
    );
    assert!(
        panel[2] >= 300.0 && panel[2] <= 320.6,
        "eight-icon width stays in the compact strip range: {panel:?}"
    );
    assert!(
        (panel[3] - (cell + tokens::TRAY_OVERFLOW_PADDING * 2.0)).abs() <= 0.6,
        "eight icons stay one ~52 DIP row: {panel:?}"
    );
    assert!(panel[3] >= 48.0 && panel[3] <= 56.0, "{panel:?}");

    let cells: Vec<_> = (0..8)
        .map(|index| element(&rt, &format!("tray-overflow-icon-{index}")).rect)
        .collect();
    for (index, rect) in cells.iter().enumerate() {
        assert!(
            (rect[2] - cell).abs() <= 0.6 && (rect[3] - cell).abs() <= 0.6,
            "cell {index} is square and fits the strip: {rect:?}"
        );
        assert!(
            rect[2] >= 32.0,
            "cell {index} clears the 32 pt hit floor: {rect:?}"
        );
        assert!(
            (rect[1] - cells[0][1]).abs() <= 0.6,
            "icon {index} stays in the single row"
        );
    }
    for pair in cells.windows(2) {
        assert!(pair[0][0] < pair[1][0], "icons keep left-to-right order");
    }

    // Past eight icons the strip wraps onto a second row, same width.
    let mut wide = material_state();
    let mut snapshot = BarTray::fixture_tray_overflow_many();
    let template = snapshot.items[0].clone();
    for index in 8..20u64 {
        let mut item = template.clone();
        item.id = 501 + index;
        item.name = format!("Icon {index}");
        snapshot.items.push(item);
    }
    wide.tray_overflow.apply_snapshot(snapshot);
    wide.flyout = FlyoutState::open(FlyoutKind::TrayOverflow, anchor);
    let rt = runtime(wide);
    let panel = element(&rt, "island-panel-tray-overflow").rect;
    let rows = 3.0;
    let natural_height = rows * cell
        + (rows - 1.0) * tokens::TRAY_OVERFLOW_GRID_GAP
        + tokens::TRAY_OVERFLOW_PADDING * 2.0;
    assert!(
        (panel[2] - tokens::TRAY_OVERFLOW_PANEL_WIDTH).abs() <= 0.6,
        "wrapped rows keep the same strip width: {panel:?}"
    );
    assert!(
        (panel[3] - natural_height).abs() <= 0.6,
        "twenty icons wrap to three rows: {panel:?}"
    );
    assert!(panel[3] <= tokens::TRAY_OVERFLOW_MAX_HEIGHT);
    let first = element(&rt, "tray-overflow-icon-0").rect;
    let ninth = element(&rt, "tray-overflow-icon-8").rect;
    let seventeenth = element(&rt, "tray-overflow-icon-16").rect;
    assert!(ninth[1] > first[1] + 0.6, "icon 8 starts the second row");
    assert!((ninth[0] - first[0]).abs() <= 0.6, "rows share a left edge");
    assert!(
        seventeenth[1] > ninth[1] + 0.6,
        "icon 16 starts the third row"
    );
    assert!((seventeenth[0] - first[0]).abs() <= 0.6);
    let last = element(&rt, "tray-overflow-icon-19").rect;
    assert!(last[1] > ninth[1] + 0.6, "icon 19 stays on the third row");

    // A short room clamps the height and turns on the inner vertical scroll.
    let mut short = material_state();
    let mut snapshot = BarTray::fixture_tray_overflow_many();
    let template = snapshot.items[0].clone();
    for index in 8..20u64 {
        let mut item = template.clone();
        item.id = 501 + index;
        item.name = format!("Icon {index}");
        snapshot.items.push(item);
    }
    short.tray_overflow.apply_snapshot(snapshot);
    short.flyout = FlyoutState::open(
        FlyoutKind::TrayOverflow,
        Rect::new(500.0, 110.0, 40.0, 40.0),
    );
    let rt = runtime(short);
    let panel = element(&rt, "island-panel-tray-overflow").rect;
    assert!(
        panel[3] < natural_height && panel[1] >= 0.0,
        "the room clamps the wrapped strip: {panel:?}"
    );
    assert!(
        element(&rt, "tray-overflow-content").scroll_axes[1],
        "a room-clamped strip scrolls vertically"
    );
}

#[test]
fn loading_empty_and_unavailable_states_are_written_and_honest() {
    let anchor = Rect::new(500.0, 492.0, 40.0, 40.0);
    let mut loading = material_state();
    loading.flyout = FlyoutState::open(FlyoutKind::TrayOverflow, anchor);
    let rt = runtime(loading);
    assert!(text_present(&rt, "Reading tray icons..."));
    let panel = element(&rt, "island-panel-tray-overflow").rect;
    assert!(
        (panel[3] - (tokens::TRAY_OVERFLOW_EMPTY_HEIGHT + tokens::TRAY_OVERFLOW_PADDING * 2.0))
            .abs()
            <= 0.6,
        "loading is one 36 DIP caption row: {panel:?}"
    );
    assert!(panel[3] <= 40.0);
    assert!(
        flyout_buttons(&rt).is_empty(),
        "a caption state paints no flyout buttons"
    );

    let mut empty = material_state();
    empty
        .tray_overflow
        .apply_snapshot(BarTray::fixture_tray_overflow());
    empty.tray_overflow.items.clear();
    empty.tray_overflow.phase = TrayOverflowPhase::Ready;
    empty.flyout = FlyoutState::open(FlyoutKind::TrayOverflow, anchor);
    let rt = runtime(empty);
    assert!(text_present(&rt, "No hidden tray icons"));
    assert!(rt.find("tray-overflow-icon-0").is_none());
    let panel = element(&rt, "island-panel-tray-overflow").rect;
    assert!(panel[3] <= 40.0, "empty is a minimal caption: {panel:?}");
    assert!(
        flyout_buttons(&rt).is_empty(),
        "an empty caption paints no flyout buttons"
    );

    let mut unavailable = material_state();
    unavailable
        .tray_overflow
        .apply_snapshot(BarTray::fixture_tray_overflow_unavailable(
            "The notification area is managed by another shell",
        ));
    unavailable
        .tray_overflow
        .apply_removable_snapshot(BarTray::fixture_removable());
    unavailable.flyout = FlyoutState::open(FlyoutKind::TrayOverflow, anchor);
    let rt = runtime(unavailable);
    assert!(text_present(&rt, "Tray icons unavailable"));
    let state = element(&rt, "tray-overflow-unavailable");
    assert_eq!(state.role, "status");
    assert!(
        state.label.as_deref().is_some_and(
            |label| label.contains("The notification area is managed by another shell")
        ),
        "the reason stays accessible on the caption"
    );
    assert!(rt.find("tray-overflow-icon-0").is_none());
    let panel = element(&rt, "island-panel-tray-overflow").rect;
    assert!(
        panel[3] <= 40.0,
        "unavailable is a minimal caption: {panel:?}"
    );
    assert!(
        flyout_buttons(&rt).is_empty(),
        "an unavailable caption paints no flyout buttons"
    );
    for key in [
        "tray-overflow-manage",
        "tray-overflow-manage-taskmgr",
        "tray-overflow-drives",
        "tray-overflow-drive-0",
        "tray-overflow-eject-0",
    ] {
        assert!(rt.find(key).is_none(), "no {key} in a caption state");
    }
}

#[test]
fn keyboard_navigation_moves_focus_and_enter_invokes_the_focused_item() {
    let (worker_tx, worker_rx) = mpsc::channel();
    let mut state = material_state();
    open_tray_overflow(&mut state);
    state.tray_overflow.tx = Some(worker_tx);
    let mut tx = openotch_ui::rune::Tx::default();
    assert!(super::key_preview(
        &mut state,
        &key_event(Key::Down),
        &mut tx
    ));
    assert_eq!(state.tray_overflow.focus, Some(0));
    assert!(super::key_preview(
        &mut state,
        &key_event(Key::Right),
        &mut tx
    ));
    assert_eq!(state.tray_overflow.focus, Some(1));
    assert!(super::key_preview(
        &mut state,
        &key_event(Key::Enter),
        &mut tx
    ));
    assert_eq!(
        worker_rx.try_recv(),
        Ok(TrayOverflowCommand::Invoke { id: 502 })
    );
    assert!(worker_rx.try_recv().is_err());
    assert!(super::key_preview(
        &mut state,
        &key_event(Key::End),
        &mut tx
    ));
    assert_eq!(state.tray_overflow.focus, Some(2));
    assert!(super::key_preview(
        &mut state,
        &key_event(Key::Text(String::from(" "))),
        &mut tx
    ));
    assert_eq!(
        worker_rx.try_recv(),
        Ok(TrayOverflowCommand::Invoke { id: 503 })
    );
}

#[test]
fn pressing_a_target_invokes_without_an_os_call_and_result_closes_or_notices() {
    let (worker_tx, worker_rx) = mpsc::channel();
    let mut state = material_state();
    open_tray_overflow(&mut state);
    state.tray_overflow.tx = Some(worker_tx);
    let mut rt = runtime(state);
    press(&mut rt, "tray-overflow-icon-1");
    assert_eq!(
        worker_rx.try_recv(),
        Ok(TrayOverflowCommand::Invoke { id: 502 })
    );
    assert_eq!(rt.state.tray_overflow.focus, Some(1));
    assert_eq!(rt.state.flyout.kind(), Some(FlyoutKind::TrayOverflow));

    let mut changed = false;
    rt.update(|state, _tx| {
        changed = state.apply_tray_overflow_event(TrayOverflowEvent::InvokeResult {
            id: 502,
            result: Err(String::from("Access denied")),
        });
    });
    rt.frame(0.0);
    assert!(changed);
    assert_eq!(rt.state.flyout.kind(), Some(FlyoutKind::TrayOverflow));
    assert_eq!(
        rt.state.tray_overflow.notice.as_deref(),
        Some("Access denied")
    );
    assert_eq!(element(&rt, "tray-overflow-notice").role, "alert");
    assert!(text_present(&rt, "Access denied"));

    rt.update(|state, _tx| {
        changed = state.apply_tray_overflow_event(TrayOverflowEvent::InvokeResult {
            id: 502,
            result: Ok(()),
        });
    });
    rt.frame(0.0);
    assert!(changed);
    assert_eq!(rt.state.flyout.kind(), None, "success closes the flyout");
    assert_eq!(rt.state.tray_overflow.notice, None);
}

#[test]
fn escape_closes_tray_overflow_without_touching_quick_settings_and_focus_loss_dismisses() {
    let (focus_tx, focus_rx) = mpsc::channel::<FocusCommand>();
    let mut state = material_state();
    open_tray_overflow(&mut state);
    state.focus_tx = Some(focus_tx);
    state.quick_page = QuickPage::Wifi;
    state.wifi_focus = Some(super::WifiFocus::Rescan);
    let mut tx = openotch_ui::rune::Tx::default();
    assert!(super::key_preview(
        &mut state,
        &key_event(Key::Escape),
        &mut tx
    ));
    assert_eq!(state.flyout.kind(), None);
    assert_eq!(
        state.quick_page,
        QuickPage::Wifi,
        "closing tray overflow leaves Quick Settings state untouched"
    );
    assert_eq!(state.wifi_focus, Some(super::WifiFocus::Rescan));
    assert!(
        focus_rx.try_recv().is_ok(),
        "explicit Escape releases the lease once"
    );
    assert!(focus_rx.try_recv().is_err());

    for reason in [DismissReason::FocusLost, DismissReason::OutsideClick] {
        let (focus_tx, focus_rx) = mpsc::channel::<FocusCommand>();
        let mut state = material_state();
        open_tray_overflow(&mut state);
        state.focus_tx = Some(focus_tx);
        state.tray_overflow.focus = Some(1);
        assert!(super::dismiss_transient(&mut state, reason));
        assert_eq!(state.flyout.kind(), None, "{reason:?} closes TrayOverflow");
        assert_eq!(state.tray_overflow.focus, None);
        assert!(
            focus_rx.try_recv().is_err(),
            "{reason:?} never restores or releases focus"
        );
        assert!(
            !super::dismiss_transient(&mut state, reason),
            "{reason:?} is idempotent"
        );
    }
}

#[test]
fn late_invoke_results_never_touch_a_reopened_flyout() {
    let (worker_tx, worker_rx) = mpsc::channel();
    let mut state = material_state();
    open_tray_overflow(&mut state);
    state.tray_overflow.tx = Some(worker_tx);
    let bar = state.tokens().bar();
    let anchor = super::view::tray_chevron_anchor(&state, &bar);
    assert!(state.tray_overflow.invoke(1));
    assert_eq!(
        worker_rx.try_recv(),
        Ok(TrayOverflowCommand::Invoke { id: 502 })
    );
    // The user closes and reopens the flyout while the invoke is in flight.
    super::panels::open_panel(&mut state, FlyoutKind::TrayOverflow, anchor);
    assert_eq!(worker_rx.try_recv(), Ok(TrayOverflowCommand::Refresh));
    for result in [Ok(()), Err(String::from("Access denied"))] {
        assert!(
            !state.apply_tray_overflow_event(TrayOverflowEvent::InvokeResult { id: 502, result }),
            "a late result for the old snapshot changes nothing"
        );
        assert_eq!(state.flyout.kind(), Some(FlyoutKind::TrayOverflow));
        assert_eq!(state.tray_overflow.notice, None);
    }
    let mut fresh = BarTray::fixture_tray_overflow();
    fresh.items[1].id = 601;
    assert!(state.tray_overflow.apply_snapshot(fresh));
    assert!(
        !state.apply_tray_overflow_event(TrayOverflowEvent::InvokeResult {
            id: 502,
            result: Ok(()),
        }),
        "an old id cannot close the reopened flyout"
    );
    assert_eq!(state.flyout.kind(), Some(FlyoutKind::TrayOverflow));
    assert!(state.tray_overflow.invoke(1));
    assert_eq!(
        worker_rx.try_recv(),
        Ok(TrayOverflowCommand::Invoke { id: 601 })
    );
    assert!(
        state.apply_tray_overflow_event(TrayOverflowEvent::InvokeResult {
            id: 601,
            result: Ok(()),
        })
    );
    assert_eq!(state.flyout.kind(), None, "the current invoke still closes");
}

#[test]
fn tray_overflow_panel_stays_inside_the_display_for_edge_anchors() {
    for anchor in [
        Rect::new(4.0, 492.0, 40.0, 40.0),
        Rect::new(916.0, 492.0, 40.0, 40.0),
        Rect::new(940.0, 12.0, 40.0, 40.0),
    ] {
        let mut state = material_state();
        state
            .tray_overflow
            .apply_snapshot(BarTray::fixture_tray_overflow());
        state.flyout = FlyoutState::open(FlyoutKind::TrayOverflow, anchor);
        let rt = runtime(state);
        let panel = element(&rt, "island-panel-tray-overflow");
        assert!(panel.rect[0] >= 0.0, "{anchor:?} -> {:?}", panel.rect);
        assert!(panel.rect[1] >= 0.0, "{anchor:?} -> {:?}", panel.rect);
        assert!(panel.rect[0] + panel.rect[2] <= 960.0 + 0.6);
        assert!(panel.rect[1] + panel.rect[3] <= 540.0 + 0.6);
    }
}

#[test]
fn legacy_tray_overflow_panels_right_align_to_the_safe_edge() {
    let safe_right = 960.0 - tokens::BAR_ISLAND_MARGIN;
    for mut state in [material_state(), ios_tray_state()] {
        let theme = state.theme;
        open_tray_overflow(&mut state);
        let anchor = state.flyout.anchor().expect("anchor");
        let rt = runtime(state);
        let panel = element(&rt, "island-panel-tray-overflow").rect;
        assert!(
            (panel[0] + panel[2] - safe_right).abs() <= 0.6,
            "{theme:?} right edge {} lands on the safe edge {safe_right}",
            panel[0] + panel[2]
        );
        assert!(
            panel[0] >= tokens::BAR_ISLAND_MARGIN - 0.6,
            "{theme:?} clamps inside the safe edge"
        );
        let centred = anchor.center_x() - panel[2] / 2.0;
        assert!(
            (panel[0] - centred).abs() > 1.0,
            "{theme:?} must not centre on the chevron"
        );
    }
}

fn island_state(theme: Theme) -> BarState {
    BarState {
        theme,
        accent: match theme {
            Theme::Material => tokens::MATERIAL_SECONDARY,
            Theme::Haze => tokens::HAZE_ACCENT,
            _ => tokens::ACCENT_CYAN,
        },
        mode: BarMode::Takeover,
        visibility: State::Shown,
        islands: true,
        apps: BarApps::fixture(),
        tray: BarTray::fixture(),
        taskbar_tray: true,
        edge_inset: tokens::BAR_ISLAND_MARGIN,
        bar_width: 960.0,
        bar_height: 540.0,
        ..BarState::default()
    }
}

#[test]
fn tray_chevron_toggles_overflow_closed_and_reopens_across_themes() {
    for (name, mut state, key) in [
        ("ios islands", island_state(Theme::Ios), "bar-tray-overflow"),
        (
            "material islands",
            island_state(Theme::Material),
            "bar-tray-overflow",
        ),
        (
            "haze islands",
            island_state(Theme::Haze),
            "bar-tray-overflow",
        ),
        ("legacy material", material_state(), "bar-hidden-icons"),
        ("legacy ios dock", ios_tray_state(), "bar-hidden-icons"),
        ("nothing", nothing_state(), "bar-hidden-icons"),
    ] {
        let (worker_tx, worker_rx) = mpsc::channel();
        let (focus_tx, focus_rx) = mpsc::channel::<FocusCommand>();
        state.tray_overflow.tx = Some(worker_tx);
        state.focus_tx = Some(focus_tx);
        let mut rt = runtime(state);
        let owner = rt.state.overlay_id;

        press(&mut rt, key);
        assert_eq!(
            rt.state.flyout.kind(),
            Some(FlyoutKind::TrayOverflow),
            "{name}: first press opens the overflow tray"
        );
        assert_eq!(
            worker_rx.try_recv(),
            Ok(TrayOverflowCommand::Refresh),
            "{name}: opening sends one Refresh"
        );
        assert!(
            worker_rx.try_recv().is_err(),
            "{name}: no duplicate Refresh"
        );
        assert_eq!(
            focus_rx.try_recv(),
            Ok(FocusCommand::Arm { owner }),
            "{name}: opening arms the focus lease"
        );
        assert!(focus_rx.try_recv().is_err());
        assert!(
            rt.find("island-panel-tray-overflow").is_some(),
            "{name}: the overflow panel is visible"
        );

        rt.update(|state, _tx| {
            state.tray_overflow.focus = Some(0);
            state.tray_overflow.notice = Some(String::from("invoke failed"));
            state.tray_overflow.drive_notice = Some(String::from("eject failed"));
        });
        rt.frame(0.0);

        press(&mut rt, key);
        assert_eq!(
            rt.state.flyout.kind(),
            None,
            "{name}: second press closes the overflow tray"
        );
        assert_eq!(rt.state.tray_overflow.focus, None, "{name}: cursor cleared");
        assert_eq!(
            rt.state.tray_overflow.notice, None,
            "{name}: notice cleared"
        );
        assert_eq!(
            rt.state.tray_overflow.drive_notice, None,
            "{name}: drive notice cleared"
        );
        assert!(
            worker_rx.try_recv().is_err(),
            "{name}: closing never requests a refresh"
        );
        assert_eq!(
            focus_rx.try_recv(),
            Ok(FocusCommand::Release { owner }),
            "{name}: closing releases the focus lease"
        );
        assert!(focus_rx.try_recv().is_err());
        assert!(
            rt.find("island-panel-tray-overflow").is_none(),
            "{name}: the overflow panel is gone"
        );

        press(&mut rt, key);
        assert_eq!(
            rt.state.flyout.kind(),
            Some(FlyoutKind::TrayOverflow),
            "{name}: third press reopens the overflow tray"
        );
        assert_eq!(
            worker_rx.try_recv(),
            Ok(TrayOverflowCommand::Refresh),
            "{name}: reopening sends one Refresh"
        );
        assert!(worker_rx.try_recv().is_err());
        assert_eq!(
            focus_rx.try_recv(),
            Ok(FocusCommand::Arm { owner }),
            "{name}: reopening arms the focus lease"
        );
        assert!(focus_rx.try_recv().is_err());
        assert!(
            rt.find("island-panel-tray-overflow").is_some(),
            "{name}: the reopened panel is visible"
        );
    }
}

#[test]
fn tray_chevrons_point_up_closed_and_down_while_the_overflow_tray_is_open() {
    use std::f32::consts::PI;

    fn rotation(rt: &Runtime<BarState>, name: &str) -> f32 {
        rt.presented_pose("tray-overflow-chevron")
            .unwrap_or_else(|| panic!("{name}: chevron pose"))
            .rotation()
    }

    for (name, state, key) in [
        ("ios islands", island_state(Theme::Ios), "bar-tray-overflow"),
        (
            "material islands",
            island_state(Theme::Material),
            "bar-tray-overflow",
        ),
        (
            "haze islands",
            island_state(Theme::Haze),
            "bar-tray-overflow",
        ),
        ("legacy material", material_state(), "bar-hidden-icons"),
        ("legacy ios dock", ios_tray_state(), "bar-hidden-icons"),
        ("nothing", nothing_state(), "bar-hidden-icons"),
    ] {
        let mut rt = runtime(state);
        assert_eq!(rt.state.flyout.kind(), None, "{name}: starts closed");
        let closed = rotation(&rt, name);
        assert!(
            (closed - PI).abs() < 0.01,
            "{name}: closed chevron points up (rotated PI), got {closed}"
        );
        press(&mut rt, key);
        assert_eq!(
            rt.state.flyout.kind(),
            Some(FlyoutKind::TrayOverflow),
            "{name}: the chevron opens the overflow tray"
        );
        // The turn settles on its rotation spring; advance the virtual clock.
        for _ in 0..180 {
            rt.frame(1.0 / 60.0);
        }
        let open = rotation(&rt, name);
        assert!(
            open.abs() < 0.01,
            "{name}: open chevron points down (unrotated), got {open}"
        );
        press(&mut rt, key);
        assert_eq!(
            rt.state.flyout.kind(),
            None,
            "{name}: second press closes the overflow tray"
        );
        for _ in 0..180 {
            rt.frame(1.0 / 60.0);
        }
        let closed_again = rotation(&rt, name);
        assert!(
            (closed_again - PI).abs() < 0.01,
            "{name}: closed chevron points up again, got {closed_again}"
        );
        press(&mut rt, key);
        assert_eq!(
            rt.state.flyout.kind(),
            Some(FlyoutKind::TrayOverflow),
            "{name}: third press reopens the overflow tray"
        );
        for _ in 0..180 {
            rt.frame(1.0 / 60.0);
        }
        let reopened = rotation(&rt, name);
        assert!(
            reopened.abs() < 0.01,
            "{name}: reopened chevron points down again, got {reopened}"
        );
    }
}

#[test]
fn island_trays_expose_the_overflow_chevron_and_open_anchored_to_the_right_plate() {
    for theme in [Theme::Ios, Theme::Material, Theme::Haze] {
        let (worker_tx, worker_rx) = mpsc::channel();
        let mut state = island_state(theme);
        state.tray_overflow.tx = Some(worker_tx);
        let frame = super::islands::frame(&state);
        let mut rt = runtime(state);
        let plate = element(&rt, "island-right").rect;
        assert!(
            (plate[2]
                - super::islands::right_overflow_width(super::islands::IslandPlate::of(theme)))
            .abs()
                <= 0.6,
            "{theme:?}: the right plate takes the overflow width: {plate:?}"
        );
        let chevron = element(&rt, "bar-tray-overflow");
        assert_eq!(chevron.label.as_deref(), Some("Show hidden icons"));
        assert_eq!(chevron.role, "button");
        assert!(chevron.focusable);
        let mut keys = vec![
            "bar-tray-overflow",
            "island-wifi",
            "island-volume",
            "island-battery",
            "island-bell",
            "island-clock",
        ];
        if theme != Theme::Material {
            keys.push("island-bluetooth");
        }
        let mut targets: Vec<(&str, [f32; 4])> = keys
            .iter()
            .map(|key| (*key, element(&rt, key).rect))
            .collect();
        for (key, rect) in &targets {
            assert!(
                rect[0] >= plate[0] - 0.6 && rect[0] + rect[2] <= plate[0] + plate[2] + 0.6,
                "{theme:?}: {key} stays inside the right plate: {rect:?} vs {plate:?}"
            );
        }
        targets.sort_by(|left, right| left.1[0].total_cmp(&right.1[0]));
        for pair in targets.windows(2) {
            assert!(
                pair[0].1[0] + pair[0].1[2] <= pair[1].1[0] + 0.6,
                "{theme:?}: {} and {} never overlap",
                pair[0].0,
                pair[1].0
            );
        }
        press(&mut rt, "bar-tray-overflow");
        assert_eq!(
            rt.state.flyout.kind(),
            Some(FlyoutKind::TrayOverflow),
            "{theme:?}"
        );
        let anchor = rt.state.flyout.anchor().expect("anchor");
        assert!(
            (anchor.x - frame.right.x).abs() < 0.01
                && (anchor.y - frame.right.y).abs() < 0.01
                && (anchor.width - frame.right.width).abs() < 0.01
                && (anchor.height - frame.right.height).abs() < 0.01,
            "{theme:?}: the flyout anchors to the right island rect: {anchor:?} vs {:?}",
            frame.right
        );
        assert_eq!(worker_rx.try_recv(), Ok(TrayOverflowCommand::Refresh));
        assert!(worker_rx.try_recv().is_err(), "{theme:?}: one Refresh");
        let panel = element(&rt, "island-panel-tray-overflow").rect;
        assert!(
            panel[0] >= -0.6 && panel[0] + panel[2] <= 960.0 + 0.6,
            "{theme:?}: the flyout stays inside the display: {panel:?}"
        );
    }
}

#[test]
fn island_tray_overflow_stays_compact_without_overlap_when_narrow() {
    for theme in [Theme::Ios, Theme::Material, Theme::Haze] {
        let mut state = island_state(theme);
        state.bar_width = tokens::M3E_ISLAND_FULL_DISPLAY;
        let rt = runtime(state);
        assert!(
            rt.find("bar-tray-overflow").is_none(),
            "{theme:?}: the chevron hides when the full overflow plate does not fit"
        );
        let frame = super::islands::frame(&rt.state);
        assert!(
            frame.left.right() <= frame.right.x + 0.6,
            "{theme:?}: plates never overlap"
        );
    }
}

#[test]
fn unavailable_probe_renders_only_a_compact_caption() {
    let mut state = material_state();
    state
        .tray_overflow
        .apply_snapshot(BarTray::fixture_tray_overflow_unavailable(
            "The notification area is managed by another shell",
        ));
    state
        .tray_overflow
        .apply_removable_snapshot(BarTray::fixture_removable());
    let anchor = Rect::new(500.0, 492.0, 40.0, 40.0);
    state.flyout = FlyoutState::open(FlyoutKind::TrayOverflow, anchor);
    let rt = runtime(state);
    assert!(text_present(&rt, "Tray icons unavailable"));
    let panel = element(&rt, "island-panel-tray-overflow").rect;
    assert!(
        panel[3] <= 40.0,
        "unavailable stays a tiny caption: {panel:?}"
    );
    assert!(
        flyout_buttons(&rt).is_empty(),
        "the unavailable flyout paints no buttons"
    );
    for key in [
        "tray-overflow-manage",
        "tray-overflow-manage-taskmgr",
        "tray-overflow-drive-0",
        "tray-overflow-eject-0",
    ] {
        assert!(rt.find(key).is_none(), "no {key} when unavailable");
    }
    assert!(
        rt.elements().iter().all(|element| !matches!(
            element.text.as_deref(),
            Some("Manage" | "Task Manager" | "Disk Management" | "USB Drive" | "Eject")
        )),
        "no Manage or drive text is painted when unavailable"
    );
}

#[test]
fn manage_commands_stay_wired_without_flyout_buttons() {
    use openotch_platform::tray_overflow::TrayManageAction;

    let anchor = Rect::new(500.0, 492.0, 40.0, 40.0);
    let (worker_tx, worker_rx) = mpsc::channel();
    let mut state = material_state();
    state.tray_overflow.tx = Some(worker_tx);
    state
        .tray_overflow
        .apply_snapshot(BarTray::fixture_tray_overflow_unavailable(
            "The notification area is managed by another shell",
        ));
    state.flyout = FlyoutState::open(FlyoutKind::TrayOverflow, anchor);
    let mut rt = runtime(state);
    assert!(
        rt.elements().iter().all(|element| !element
            .key
            .as_deref()
            .is_some_and(|key| key.starts_with("tray-overflow-manage"))),
        "the flyout paints no Manage controls"
    );
    let mut sent = false;
    rt.update(|state, _tx| {
        sent = state
            .tray_overflow
            .send_manage(TrayManageAction::DiskManagement);
    });
    assert!(sent);
    assert_eq!(
        worker_rx.try_recv(),
        Ok(TrayOverflowCommand::Manage {
            action: TrayManageAction::DiskManagement
        })
    );
    sent = false;
    rt.update(|state, _tx| {
        sent = state
            .tray_overflow
            .send_manage(TrayManageAction::SafelyRemoveHardware);
    });
    assert!(sent);
    assert_eq!(
        worker_rx.try_recv(),
        Ok(TrayOverflowCommand::Manage {
            action: TrayManageAction::SafelyRemoveHardware
        })
    );

    let mut changed = false;
    rt.update(|state, _tx| {
        changed = state.apply_tray_overflow_event(TrayOverflowEvent::ManageResult {
            action: TrayManageAction::DiskManagement,
            result: Err(String::from("Disk Management could not open")),
        });
    });
    rt.frame(0.0);
    assert!(changed);
    assert_eq!(
        rt.state.tray_overflow.notice.as_deref(),
        Some("Disk Management could not open")
    );
    assert_eq!(element(&rt, "tray-overflow-notice").role, "alert");
    assert!(text_present(&rt, "Disk Management could not open"));

    rt.update(|state, _tx| {
        changed = state.apply_tray_overflow_event(TrayOverflowEvent::ManageResult {
            action: TrayManageAction::SafelyRemoveHardware,
            result: Ok(()),
        });
    });
    rt.frame(0.0);
    assert!(changed);
    assert_eq!(
        rt.state.flyout.kind(),
        None,
        "a launched Manage action closes the flyout"
    );

    let mut offline = material_state();
    assert!(
        !offline
            .tray_overflow
            .send_manage(TrayManageAction::DiskManagement)
    );
    assert_eq!(
        offline.tray_overflow.notice.as_deref(),
        Some("Disk Management is unavailable in this run")
    );
}

#[test]
fn removable_eject_backend_stays_wired_while_flyout_hides_drives() {
    let (worker_tx, worker_rx) = mpsc::channel();
    let mut state = material_state();
    state.tray_overflow.tx = Some(worker_tx);
    state
        .tray_overflow
        .apply_snapshot(BarTray::fixture_tray_overflow());
    state
        .tray_overflow
        .apply_removable_snapshot(BarTray::fixture_removable());
    let anchor = Rect::new(500.0, 492.0, 40.0, 40.0);
    state.flyout = FlyoutState::open(FlyoutKind::TrayOverflow, anchor);
    let mut rt = runtime(state);
    for key in [
        "tray-overflow-drives",
        "tray-overflow-drive-0",
        "tray-overflow-eject-0",
        "tray-overflow-eject-1",
    ] {
        assert!(rt.find(key).is_none(), "no {key} in the icon-only flyout");
    }
    assert!(
        rt.elements().iter().all(|element| !matches!(
            element.text.as_deref(),
            Some("USB Drive" | "Backup Disk" | "Eject")
        )),
        "removable drives are not painted"
    );
    let mut sent = false;
    rt.update(|state, _tx| {
        sent = state.tray_overflow.eject(0);
    });
    assert!(sent);
    assert_eq!(
        worker_rx.try_recv(),
        Ok(TrayOverflowCommand::Eject { id: 701 })
    );

    let mut changed = false;
    rt.update(|state, _tx| {
        changed = state.apply_tray_overflow_event(TrayOverflowEvent::EjectResult {
            id: 701,
            result: Err(String::from("the drive could not be ejected: busy")),
        });
    });
    assert!(changed);
    assert_eq!(
        rt.state.tray_overflow.drives.len(),
        2,
        "a failed eject keeps the drive"
    );
    assert_eq!(
        rt.state.tray_overflow.drive_notice.as_deref(),
        Some("the drive could not be ejected: busy")
    );

    rt.update(|state, _tx| {
        changed = state.apply_tray_overflow_event(TrayOverflowEvent::EjectResult {
            id: 701,
            result: Ok(()),
        });
    });
    assert!(changed);
    assert_eq!(
        rt.state.tray_overflow.drives.len(),
        1,
        "a successful eject removes the drive"
    );
    assert_eq!(rt.state.tray_overflow.drive_notice, None);
    assert_eq!(rt.state.tray_overflow.drives[0].mount, "F:");
    assert_eq!(
        worker_rx.try_recv(),
        Ok(TrayOverflowCommand::RefreshRemovable),
        "a successful eject resyncs the drive list"
    );
    assert!(
        !rt.state
            .apply_tray_overflow_event(TrayOverflowEvent::EjectResult {
                id: 701,
                result: Ok(()),
            }),
        "an eject result for a removed drive changes nothing"
    );
    rt.frame(0.0);
    assert!(rt.find("tray-overflow-drive-notice").is_none());
    assert!(
        rt.elements()
            .iter()
            .all(|element| !matches!(element.text.as_deref(), Some("Eject")))
    );

    let mut offline = material_state();
    offline
        .tray_overflow
        .apply_removable_snapshot(BarTray::fixture_removable());
    assert!(!offline.tray_overflow.eject(0));
    assert_eq!(
        offline.tray_overflow.drive_notice.as_deref(),
        Some("Removable drives are unavailable in this run")
    );
}

#[test]
fn flyout_renders_only_icons_even_with_removable_drives() {
    let anchor = Rect::new(500.0, 492.0, 40.0, 40.0);
    let mut with_drives = material_state();
    with_drives
        .tray_overflow
        .apply_snapshot(BarTray::fixture_tray_overflow());
    with_drives
        .tray_overflow
        .apply_removable_snapshot(BarTray::fixture_removable());
    with_drives.flyout = FlyoutState::open(FlyoutKind::TrayOverflow, anchor);
    let rt = runtime(with_drives);
    let panel = element(&rt, "island-panel-tray-overflow").rect;
    assert!(
        (panel[2] - 132.0).abs() <= 0.6,
        "drives never widen the strip: {panel:?}"
    );
    assert!(
        (panel[3] - 52.0).abs() <= 0.6,
        "drives never raise the strip: {panel:?}"
    );
    for key in [
        "tray-overflow-drives",
        "tray-overflow-drive-0",
        "tray-overflow-eject-0",
        "tray-overflow-manage",
        "tray-overflow-manage-taskmgr",
    ] {
        assert!(rt.find(key).is_none(), "no {key}");
    }
    assert!(
        rt.elements().iter().all(|element| !matches!(
            element.text.as_deref(),
            Some(
                "USB Drive"
                    | "Backup Disk"
                    | "Eject"
                    | "Manage"
                    | "No removable drives detected"
                    | "Removable drives"
            )
        )),
        "no drive or manage text is painted"
    );

    let mut unavailable = material_state();
    unavailable
        .tray_overflow
        .apply_snapshot(BarTray::fixture_tray_overflow());
    unavailable
        .tray_overflow
        .apply_removable_snapshot(BarTray::fixture_removable_unavailable(
            "Access denied by Windows",
        ));
    unavailable.flyout = FlyoutState::open(FlyoutKind::TrayOverflow, anchor);
    let rt = runtime(unavailable);
    assert!(
        rt.elements().iter().all(|element| !matches!(
            element.text.as_deref(),
            Some("Access denied by Windows" | "Removable drives are unavailable")
        )),
        "an unavailable drive probe paints no drive text"
    );
    assert_eq!(rt.state.tray_overflow.items.len(), 3);
    assert_eq!(rt.state.tray_overflow.drives.len(), 0);
}
