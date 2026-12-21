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
    assert!((panel.rect[2] - tokens::TRAY_OVERFLOW_PANEL_WIDTH).abs() < 0.6);
    assert!(rt.find("tray-overflow-icon-0").is_some());
    assert!(rt.find("tray-overflow-icon-1").is_some());
    assert!(rt.find("tray-overflow-icon-2").is_some());
    assert!(rt.find("tray-overflow-icon-3").is_none());
    assert!(text_present(&rt, "Hidden tray icons"));
    assert!(text_present(&rt, "USB eject"));
    assert!(text_present(&rt, "Docker"));
    assert!(text_present(&rt, "Background sync"));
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
fn loading_empty_and_unavailable_states_are_written_and_honest() {
    let mut loading = material_state();
    let anchor = Rect::new(500.0, 492.0, 40.0, 40.0);
    loading.flyout = FlyoutState::open(FlyoutKind::TrayOverflow, anchor);
    let rt = runtime(loading);
    assert!(text_present(&rt, "Reading tray icons..."));
    assert!(text_present(&rt, "Checking the Windows notification area."));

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

    let mut unavailable = material_state();
    unavailable
        .tray_overflow
        .apply_snapshot(BarTray::fixture_tray_overflow_unavailable(
            "The notification area is managed by another shell",
        ));
    unavailable.flyout = FlyoutState::open(FlyoutKind::TrayOverflow, anchor);
    let rt = runtime(unavailable);
    assert!(text_present(&rt, "Tray icons are not available"));
    assert!(text_present(
        &rt,
        "The notification area is managed by another shell"
    ));
    let state = element(&rt, "tray-overflow-unavailable");
    assert_eq!(state.role, "status");
    assert!(
        state.label.as_deref().is_some_and(
            |label| label.contains("The notification area is managed by another shell")
        )
    );
    assert!(rt.find("tray-overflow-icon-0").is_none());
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
fn unavailable_probe_still_renders_manage_rows_and_removable_drives() {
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
    assert!(text_present(&rt, "Tray icons are not available"));
    assert_eq!(
        element(&rt, "tray-overflow-manage-taskmgr")
            .label
            .as_deref(),
        Some("Task Manager")
    );
    assert_eq!(
        element(&rt, "tray-overflow-manage-diskmgmt")
            .label
            .as_deref(),
        Some("Disk Management")
    );
    assert_eq!(
        element(&rt, "tray-overflow-manage-safely-remove")
            .label
            .as_deref(),
        Some("Safely Remove Hardware")
    );
    for key in [
        "tray-overflow-manage-taskmgr",
        "tray-overflow-manage-diskmgmt",
        "tray-overflow-manage-safely-remove",
    ] {
        assert_eq!(element(&rt, key).role, "button", "{key}");
        assert!(element(&rt, key).focusable, "{key}");
    }
    let drive = element(&rt, "tray-overflow-drive-0");
    assert_eq!(
        drive.label.as_deref(),
        Some("Removable drive E:: USB Drive")
    );
    assert!(text_present(&rt, "USB Drive"));
    assert_eq!(
        element(&rt, "tray-overflow-eject-0").label.as_deref(),
        Some("Eject E:")
    );
    assert!(rt.find("tray-overflow-eject-1").is_some());
}

#[test]
fn manage_actions_dispatch_shell_and_worker_commands_and_report_failures() {
    use super::ShellAction;

    // Task Manager uses the existing bar shell worker and closes the flyout.
    let (shell_tx, shell_rx) = mpsc::channel();
    let mut state = material_state();
    state.shell_tx = Some(shell_tx);
    open_tray_overflow(&mut state);
    let anchor = state.flyout.anchor().expect("anchor");
    state.flyout = FlyoutState::open(FlyoutKind::TrayOverflow, anchor);
    let mut rt = runtime(state);
    press(&mut rt, "tray-overflow-manage-taskmgr");
    assert_eq!(shell_rx.try_recv(), Ok(ShellAction::TaskManager));
    assert_eq!(
        rt.state.flyout.kind(),
        None,
        "Task Manager closes the flyout"
    );

    // Disk Management and Safely Remove Hardware go through the tray worker,
    // and the Manage rows stay reachable while the icon probe is unavailable.
    let (worker_tx, worker_rx) = mpsc::channel();
    let mut state = material_state();
    state.tray_overflow.tx = Some(worker_tx);
    state
        .tray_overflow
        .apply_snapshot(BarTray::fixture_tray_overflow_unavailable(
            "The notification area is managed by another shell",
        ));
    state.flyout = FlyoutState::open(
        FlyoutKind::TrayOverflow,
        Rect::new(500.0, 492.0, 40.0, 40.0),
    );
    let mut rt = runtime(state);
    press(&mut rt, "tray-overflow-manage-diskmgmt");
    assert_eq!(
        worker_rx.try_recv(),
        Ok(TrayOverflowCommand::Manage {
            action: openotch_platform::tray_overflow::TrayManageAction::DiskManagement
        })
    );
    assert_eq!(rt.state.flyout.kind(), Some(FlyoutKind::TrayOverflow));
    press(&mut rt, "tray-overflow-manage-safely-remove");
    assert_eq!(
        worker_rx.try_recv(),
        Ok(TrayOverflowCommand::Manage {
            action: openotch_platform::tray_overflow::TrayManageAction::SafelyRemoveHardware
        })
    );

    let mut changed = false;
    rt.update(|state, _tx| {
        changed = state.apply_tray_overflow_event(TrayOverflowEvent::ManageResult {
            action: openotch_platform::tray_overflow::TrayManageAction::DiskManagement,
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
            action: openotch_platform::tray_overflow::TrayManageAction::SafelyRemoveHardware,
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

    // No worker channel names the action honestly instead of pretending.
    let mut offline = material_state();
    offline
        .tray_overflow
        .apply_snapshot(BarTray::fixture_tray_overflow_unavailable(
            "The notification area is managed by another shell",
        ));
    offline.flyout = FlyoutState::open(
        FlyoutKind::TrayOverflow,
        Rect::new(500.0, 492.0, 40.0, 40.0),
    );
    let mut rt = runtime(offline);
    press(&mut rt, "tray-overflow-manage-diskmgmt");
    assert_eq!(
        rt.state.tray_overflow.notice.as_deref(),
        Some("Disk Management is unavailable in this run")
    );
    assert_eq!(rt.state.flyout.kind(), Some(FlyoutKind::TrayOverflow));
}

#[test]
fn removable_drive_eject_sends_the_command_and_updates_or_notices() {
    let (worker_tx, worker_rx) = mpsc::channel();
    let mut state = material_state();
    state.tray_overflow.tx = Some(worker_tx);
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
    let mut rt = runtime(state);
    press(&mut rt, "tray-overflow-eject-0");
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
    rt.frame(0.0);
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
    assert_eq!(element(&rt, "tray-overflow-drive-notice").role, "alert");
    assert!(text_present(&rt, "the drive could not be ejected: busy"));

    rt.update(|state, _tx| {
        changed = state.apply_tray_overflow_event(TrayOverflowEvent::EjectResult {
            id: 701,
            result: Ok(()),
        });
    });
    rt.frame(0.0);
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
    assert!(rt.find("tray-overflow-drive-notice").is_none());
    assert!(
        rt.find("tray-overflow-drive-1").is_none(),
        "the remaining drive reindexes to 0"
    );

    // No worker channel: pressing Eject names the reason in the drive notice.
    let mut offline = material_state();
    offline
        .tray_overflow
        .apply_removable_snapshot(BarTray::fixture_removable());
    offline.flyout = FlyoutState::open(FlyoutKind::TrayOverflow, anchor);
    let mut rt = runtime(offline);
    press(&mut rt, "tray-overflow-eject-0");
    assert_eq!(
        rt.state.tray_overflow.drive_notice.as_deref(),
        Some("Removable drives are unavailable in this run")
    );
}

#[test]
fn removable_states_are_written_honestly() {
    let anchor = Rect::new(500.0, 492.0, 40.0, 40.0);
    let mut empty = material_state();
    empty
        .tray_overflow
        .apply_snapshot(BarTray::fixture_tray_overflow());
    empty.tray_overflow.apply_removable_snapshot(
        openotch_platform::tray_overflow::RemovableSnapshot::ready(Vec::new()),
    );
    empty.flyout = FlyoutState::open(FlyoutKind::TrayOverflow, anchor);
    let rt = runtime(empty);
    assert!(text_present(&rt, "No removable drives detected"));
    assert!(rt.find("tray-overflow-eject-0").is_none());

    let mut unavailable = material_state();
    unavailable
        .tray_overflow
        .apply_removable_snapshot(BarTray::fixture_removable_unavailable(
            "Access denied by Windows",
        ));
    unavailable.flyout = FlyoutState::open(FlyoutKind::TrayOverflow, anchor);
    let rt = runtime(unavailable);
    assert!(text_present(&rt, "Access denied by Windows"));
    let note = element(&rt, "tray-overflow-drives-unavailable");
    assert_eq!(note.role, "status");
    assert!(rt.find("tray-overflow-eject-0").is_none());
}
