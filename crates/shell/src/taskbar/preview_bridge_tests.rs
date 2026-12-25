//! Fake-only bridge tests: overlay/host ordering, inbox pump, hover targets,
//! auto-hide deferral and fixture activation order. No real window or host runs.

use std::sync::{Arc, Mutex};

use openotch_platform::preview::{PreviewCommand, PreviewWindow};
use openotch_platform::taskbar::AppId;
use openotch_ui::rune::Tx;
use openotch_ui::theme::Theme;

use super::geometry::{DockSlot, Rect};
use super::preview::*;
use super::{BarApps, BarState};

fn app(id: &str) -> AppId {
    AppId::new(id)
}

fn hover(rect: Rect) -> PreviewHoverTarget {
    PreviewHoverTarget {
        app: app("fixture-app"),
        rect,
    }
}

fn ready_state(app_id: &AppId, windows: Vec<PreviewWindow>, overflow: usize) -> PreviewState {
    PreviewState::Shown {
        app: app_id.clone(),
        windows: PreviewWindows::Ready { windows, overflow },
        pointer: PreviewPointer::Icon,
        hover_target: Some(app_id.clone()),
        scale_percent: 100,
    }
}

fn fake_tx(
    capacity: usize,
) -> (
    std::sync::mpsc::SyncSender<PreviewCommand>,
    std::sync::mpsc::Receiver<PreviewCommand>,
) {
    std::sync::mpsc::sync_channel(capacity)
}

#[derive(Default)]
struct FakeOverlay {
    log: Arc<Mutex<Vec<String>>>,
    shown: Mutex<Vec<PreviewPresentation>>,
    relayouts: Mutex<Vec<PreviewPresentation>>,
    hides: Mutex<usize>,
}

impl PreviewOverlayController for FakeOverlay {
    fn show(&self, presentation: &PreviewPresentation) {
        self.log
            .lock()
            .expect("overlay log lock")
            .push(String::from("overlay-show"));
        self.shown
            .lock()
            .expect("overlay shown lock")
            .push(presentation.clone());
    }

    fn relayout(&self, presentation: &PreviewPresentation) {
        self.log
            .lock()
            .expect("overlay log lock")
            .push(String::from("overlay-relayout"));
        self.relayouts
            .lock()
            .expect("overlay relayout lock")
            .push(presentation.clone());
    }

    fn hide(&self) {
        self.log
            .lock()
            .expect("overlay log lock")
            .push(String::from("overlay-hide"));
        *self.hides.lock().expect("overlay hides lock") += 1;
    }
}

fn fake_overlay() -> (Arc<FakeOverlay>, Arc<dyn PreviewOverlayController>) {
    let fake = Arc::new(FakeOverlay::default());
    let controller: Arc<dyn PreviewOverlayController> = fake.clone();
    (fake, controller)
}

#[test]
fn window_clicked_with_fixture_cards_activates_before_hide() {
    let a = app("fixture-app");
    let first = PreviewWindow::fixture(a.clone(), 1, "First window");
    let second = PreviewWindow::fixture(a.clone(), 2, "Second window");
    let (tx, rx) = fake_tx(8);
    let (fake, controller) = fake_overlay();
    let mut state = BarState {
        visibility: super::State::Shown,
        theme: Theme::Ios,
        bar_width: 960.0,
        bar_height: 540.0,
        preview_host_tx: Some(tx),
        preview_overlay: Some(controller),
        preview_hover: Some(hover(Rect::new(100.0, 300.0, 40.0, 40.0))),
        preview_state: ready_state(&a, vec![first.clone(), second.clone()], 0),
        ..BarState::default()
    };
    let presentation = presentation_for(&state).expect("presentation with fixture cards");
    assert_eq!(presentation.layout.cards.len(), 2);
    assert_eq!(presentation.spec.cards.len(), 2);
    for (card_index, (card, layout)) in presentation
        .spec
        .cards
        .iter()
        .zip(&presentation.layout.cards)
        .enumerate()
    {
        let expected = if card_index == 0 { first.id } else { second.id };
        assert_eq!(card.window, expected);
        assert!(card.hole.width_dip() > 0.0, "hole has width");
        assert!(card.hole.height_dip() > 0.0, "hole has height");
        assert!(card.card.height_dip() > card.hole.height_dip());
        assert_eq!(card.card, layout.card);
        assert_eq!(card.hole, layout.hole);
    }
    assert!(apply_preview_event(
        &mut state,
        PreviewEvent::WindowClicked { hwnd: first.id },
        100
    ));
    let mut commands = Vec::new();
    while let Ok(command) = rx.try_recv() {
        commands.push(command);
    }
    assert_eq!(
        commands,
        vec![
            PreviewCommand::ActivateWindow { hwnd: first.id },
            PreviewCommand::Hide,
        ],
        "the host verifies ActivateWindow while cards are shown, then hides"
    );
    assert!(matches!(
        state.preview_state,
        PreviewState::Hidden {
            suppressed_app: Some(_)
        }
    ));
    assert_eq!(
        *fake.hides.lock().expect("overlay hides lock"),
        1,
        "the overlay hides with the host"
    );
}

#[test]
fn show_relayout_and_hide_drive_host_then_overlay() {
    let a = app("fixture-app");
    let window = PreviewWindow::fixture(a.clone(), 11, "Report");
    let (tx, rx) = fake_tx(8);
    let (fake, controller) = fake_overlay();
    let mut state = BarState {
        visibility: super::State::Shown,
        theme: Theme::Material,
        bar_width: 960.0,
        bar_height: 540.0,
        preview_host_tx: Some(tx),
        preview_overlay: Some(controller),
        preview_hover: Some(PreviewHoverTarget {
            app: a.clone(),
            rect: Rect::new(200.0, 320.0, 56.0, 52.0),
        }),
        ..BarState::default()
    };
    assert!(apply_preview_event(
        &mut state,
        PreviewEvent::PointerEnterIcon { app: a.clone() },
        0
    ));
    let timer = state
        .preview_state
        .active_timer()
        .cloned()
        .expect("dwell timer armed");
    assert!(rx.try_recv().is_err(), "dwell does not query yet");
    assert!(apply_preview_event(
        &mut state,
        PreviewEvent::TimerElapsed { token: timer.token },
        80
    ));
    assert_eq!(
        rx.try_recv(),
        Ok(PreviewCommand::QueryWindows { app: a.clone() })
    );
    assert!(apply_preview_event(
        &mut state,
        PreviewEvent::Windows {
            app: a.clone(),
            windows: vec![window.clone()],
            overflow: 0,
        },
        90
    ));
    match rx.try_recv() {
        Ok(PreviewCommand::Show(spec)) => {
            assert_eq!(spec.cards.len(), 1);
            assert_eq!(spec.cards[0].window, window.id);
            assert!(spec.cards[0].hole.width_dip() > 0.0);
            assert!(spec.cards[0].hole.height_dip() > 0.0);
            assert_eq!(spec.scale_percent, 100);
        }
        other => panic!("expected Show(spec), got {other:?}"),
    }
    assert_eq!(fake.shown.lock().expect("shown lock").len(), 1);
    assert_eq!(
        *fake.log.lock().expect("log lock"),
        vec![String::from("overlay-show")]
    );
    assert!(apply_settings(
        &mut state,
        PreviewSettings {
            size_percent: 150,
            ..PreviewSettings::default()
        },
        100
    ));
    match rx.try_recv() {
        Ok(PreviewCommand::Move(spec)) => {
            assert_eq!(spec.cards.len(), 1);
            assert_eq!(spec.scale_percent, 150);
            assert_eq!(spec.cards[0].window, window.id);
        }
        other => panic!("expected Move(spec), got {other:?}"),
    }
    let relayouts = fake.relayouts.lock().expect("relayout lock");
    assert_eq!(relayouts.len(), 1);
    assert_eq!(relayouts[0].layout.scale_percent, 150);
    drop(relayouts);
    assert_eq!(
        *fake.log.lock().expect("log lock"),
        vec![
            String::from("overlay-show"),
            String::from("overlay-relayout"),
        ]
    );
    assert!(apply_settings(
        &mut state,
        PreviewSettings {
            enabled: false,
            ..PreviewSettings::default()
        },
        110
    ));
    assert_eq!(rx.try_recv(), Ok(PreviewCommand::Hide));
    assert_eq!(
        *fake.log.lock().expect("log lock"),
        vec![
            String::from("overlay-show"),
            String::from("overlay-relayout"),
            String::from("overlay-hide"),
        ]
    );
    assert!(matches!(state.preview_state, PreviewState::Hidden { .. }));
}

#[test]
fn poll_drains_inbox_rechecks_only_open_and_dismisses_fullscreen() {
    let a = app("fixture-app");
    let (tx, rx) = fake_tx(8);
    let (fake, controller) = fake_overlay();
    let mut state = BarState {
        visibility: super::State::Shown,
        theme: Theme::Haze,
        bar_width: 960.0,
        bar_height: 540.0,
        preview_host_tx: Some(tx),
        preview_overlay: Some(controller),
        taskbar_tray: true,
        ..BarState::default()
    };
    let mut rune_tx = Tx::default();
    assert!(!poll_preview(&mut state, 0.0, &mut rune_tx));
    assert!(rx.try_recv().is_err(), "hidden poll sends nothing");

    push_preview_event(
        &mut state,
        PreviewEvent::PointerRecheck {
            over_app: Some(a.clone()),
            over_popup: false,
        },
    );
    assert!(!poll_preview(&mut state, 0.0, &mut rune_tx));
    assert!(rx.try_recv().is_err(), "recheck is ignored while closed");

    push_preview_event(
        &mut state,
        PreviewEvent::PointerEnterIcon { app: a.clone() },
    );
    assert!(poll_preview(&mut state, 0.0, &mut rune_tx));
    let timer = state
        .preview_state
        .active_timer()
        .cloned()
        .expect("dwell timer");
    assert_eq!(timer.deadline_ms(), 80);
    assert!(!poll_preview(&mut state, 0.07, &mut rune_tx));
    assert!(rx.try_recv().is_err(), "not due yet");
    assert!(poll_preview(&mut state, 0.08, &mut rune_tx));
    assert_eq!(
        rx.try_recv(),
        Ok(PreviewCommand::QueryWindows { app: a.clone() })
    );

    push_preview_event(
        &mut state,
        PreviewEvent::Windows {
            app: a.clone(),
            windows: vec![PreviewWindow::fixture(a.clone(), 3, "Doc")],
            overflow: 0,
        },
    );
    assert!(poll_preview(&mut state, 0.09, &mut rune_tx));
    match rx.try_recv() {
        Ok(PreviewCommand::Show(spec)) => {
            assert_eq!(spec.cards.len(), 1);
            assert!(spec.cards[0].hole.height_dip() > 0.0);
        }
        other => panic!("expected Show(spec), got {other:?}"),
    }
    assert_eq!(fake.shown.lock().expect("shown lock").len(), 1);
    assert!(state.preview_state.is_visible());

    state.fullscreen = true;
    assert!(poll_preview(&mut state, 0.10, &mut rune_tx));
    assert_eq!(rx.try_recv(), Ok(PreviewCommand::Hide));
    assert!(matches!(state.preview_state, PreviewState::Hidden { .. }));
    assert_eq!(
        *fake.hides.lock().expect("hides lock"),
        1,
        "fullscreen dismiss hides the overlay and host together"
    );
    state.fullscreen = false;
    assert!(!poll_preview(&mut state, 0.11, &mut rune_tx));
    assert!(state.preview_state.active_timer().is_none());
    assert!(rx.try_recv().is_err());
}

#[test]
fn preview_hover_defers_auto_hide_peek_until_the_preview_closes() {
    let a = app("fixture-app");
    let mut state = BarState {
        visibility: super::State::Shown,
        auto_hide: true,
        preview_hover: Some(hover(Rect::new(100.0, 300.0, 40.0, 40.0))),
        preview_state: ready_state(&a, vec![PreviewWindow::fixture(a.clone(), 1, "Doc")], 0),
        ..BarState::default()
    };
    assert!(bar_hover_change(&mut state, false, 0));
    assert_eq!(state.visibility, super::State::Shown);
    assert!(state.preview_deferred_peek);
    assert!(
        matches!(state.preview_state, PreviewState::PendingClose { .. }),
        "leaving the bar body starts the close grace instead of keeping a stale hover"
    );
    assert_eq!(state.preview_hover_app, None);
    assert!(!bar_hover_change(&mut state, true, 10));
    assert!(!state.preview_deferred_peek);
    assert!(!bar_hover_change(&mut state, false, 20));
    assert!(state.preview_deferred_peek);
    let mut rune_tx = Tx::default();
    assert!(apply_preview_event(
        &mut state,
        PreviewEvent::Dismiss(PreviewDismiss::DisplayChanged),
        0
    ));
    assert!(!state.preview_state.is_visible());
    assert!(poll_preview(&mut state, 0.0, &mut rune_tx));
    assert_eq!(state.visibility, super::State::Peek);
    assert!(!state.preview_deferred_peek);

    let mut other = BarState {
        visibility: super::State::Shown,
        auto_hide: true,
        ..BarState::default()
    };
    assert!(bar_hover_change(&mut other, false, 0));
    assert_eq!(other.visibility, super::State::Peek);
}

#[test]
fn preview_close_timer_peeks_an_auto_hidden_bar_after_the_300ms_grace() {
    let a = app("fixture-app");
    let rect = Rect::new(100.0, 300.0, 40.0, 40.0);
    let mut state = BarState {
        visibility: super::State::Shown,
        auto_hide: true,
        preview_state: ready_state(&a, vec![PreviewWindow::fixture(a.clone(), 1, "Doc")], 0),
        ..BarState::default()
    };
    assert!(hover_app(&mut state, &a, rect, true, 0));
    assert!(bar_hover_change(&mut state, false, 1000));
    assert_eq!(state.visibility, super::State::Shown);
    assert!(state.preview_deferred_peek);
    assert!(matches!(
        state.preview_state,
        PreviewState::PendingClose { .. }
    ));
    let timer = state
        .preview_state
        .active_timer()
        .cloned()
        .expect("close grace timer");
    assert_eq!(timer.deadline_ms(), 1300, "the close grace is 300 ms");
    let mut rune_tx = Tx::default();
    assert!(!poll_preview(&mut state, 1.299, &mut rune_tx));
    assert_eq!(
        state.visibility,
        super::State::Shown,
        "the bar waits for the preview close grace"
    );
    assert!(poll_preview(&mut state, 1.3, &mut rune_tx));
    assert!(matches!(state.preview_state, PreviewState::Hidden { .. }));
    assert_eq!(
        state.visibility,
        super::State::Peek,
        "once the preview is not covering the bar, auto-hide peeks"
    );
    assert!(!state.preview_deferred_peek);
}

#[test]
fn host_pointer_recheck_keeps_preview_while_the_bar_icon_stays_hovered() {
    let a = app("fixture-app");
    let b = app("fixture-other");
    let (tx, rx) = fake_tx(8);
    let (fake, controller) = fake_overlay();
    let mut state = BarState {
        visibility: super::State::Shown,
        theme: Theme::Ios,
        bar_width: 960.0,
        bar_height: 540.0,
        preview_host_tx: Some(tx),
        preview_overlay: Some(controller),
        preview_state: ready_state(&a, vec![PreviewWindow::fixture(a.clone(), 1, "Doc")], 0),
        ..BarState::default()
    };
    assert!(hover_app(
        &mut state,
        &a,
        Rect::new(100.0, 300.0, 40.0, 40.0),
        true,
        0
    ));
    // The host timer sees desktop windows and the popup, never the bar icon;
    // a recheck while the pointer rests on the icon must not start a close.
    push_preview_event(
        &mut state,
        PreviewEvent::PointerRecheck {
            over_app: None,
            over_popup: false,
        },
    );
    let mut rune_tx = Tx::default();
    assert!(!poll_preview(&mut state, 0.01, &mut rune_tx));
    assert!(matches!(state.preview_state, PreviewState::Shown { .. }));
    assert!(state.preview_state.active_timer().is_none());
    assert!(rx.try_recv().is_err());

    // Hovering a second icon starts a swap that the same recheck must keep.
    assert!(hover_app(
        &mut state,
        &b,
        Rect::new(200.0, 300.0, 40.0, 40.0),
        true,
        10
    ));
    push_preview_event(
        &mut state,
        PreviewEvent::PointerRecheck {
            over_app: None,
            over_popup: false,
        },
    );
    assert!(!poll_preview(&mut state, 0.02, &mut rune_tx));
    assert!(matches!(
        state.preview_state,
        PreviewState::PendingSwap { .. }
    ));
    assert!(state.preview_state.active_timer().is_some());

    // Once the pointer leaves the strip the same recheck starts the close
    // grace and the timer hides both the overlay and the host.
    assert!(leave_all(&mut state, 210));
    push_preview_event(
        &mut state,
        PreviewEvent::PointerRecheck {
            over_app: None,
            over_popup: false,
        },
    );
    assert!(!poll_preview(&mut state, 0.25, &mut rune_tx));
    assert!(matches!(
        state.preview_state,
        PreviewState::PendingClose { .. }
    ));
    let timer = state
        .preview_state
        .active_timer()
        .cloned()
        .expect("close timer");
    assert!(poll_preview(
        &mut state,
        timer.deadline_ms() as f64 / 1000.0,
        &mut rune_tx
    ));
    assert!(matches!(state.preview_state, PreviewState::Hidden { .. }));
    assert_eq!(rx.try_recv(), Ok(PreviewCommand::Hide));
    assert_eq!(*fake.hides.lock().expect("hides lock"), 1);
}

#[test]
fn every_theme_records_its_hover_target_and_clamps_the_anchor() {
    let cases = [
        (Theme::Ios, true),
        (Theme::Ios, false),
        (Theme::Material, true),
        (Theme::Haze, true),
        (Theme::Material, false),
        (Theme::Nthing, false),
    ];
    for (theme, islands) in cases {
        let mut state = BarState {
            visibility: super::State::Shown,
            theme,
            islands,
            bar_width: 960.0,
            bar_height: 540.0,
            apps: BarApps::fixture(),
            ..BarState::default()
        };
        let bar = state.tokens().bar();
        let ordered = state.apps.ordered();
        let ordered_len = ordered.len();
        let index = state
            .apps
            .snapshot
            .apps
            .iter()
            .position(|entry| entry.running)
            .expect("fixture roster has a running app");
        let app_id = state.apps.snapshot.apps[index].id.clone();
        let rect = if theme == Theme::Ios && !islands {
            let rect = super::view::dock_target_rect(
                0.0,
                500.0,
                10.0,
                8.0,
                &DockSlot {
                    app: Some(app_id.clone()),
                    left: 20.0,
                    right: 60.0,
                },
                48.0,
            );
            assert_eq!(rect, Rect::new(28.0, 510.0, 40.0, 48.0));
            rect
        } else if theme == Theme::Nthing {
            super::view::nothing::app_plate_rect(&state, &bar, index).expect("Nothing app plate")
        } else if islands || theme == Theme::Haze {
            let frame = super::islands::frame(&state);
            super::islands::preview_target_rect(&state, frame.middle, index, ordered_len)
                .expect("island hover target")
        } else {
            super::view::app_slot_rect(&state, &bar, index).expect("legacy app slot")
        };
        assert!(hover_app(&mut state, &app_id, rect, true, 0));
        let target = state.preview_hover.as_ref().expect("hover recorded");
        assert_eq!(target.app, app_id);
        assert_eq!(target.rect, rect);
        let bounds = display_bounds(&state);
        let (anchor_x, anchor_y) = anchor_for(rect, bounds);
        assert_eq!(anchor_x, (rect.x + rect.width * 0.5).clamp(0.0, 960.0));
        assert_eq!(anchor_y, rect.y.clamp(0.0, 540.0));
        state.preview_state = ready_state(
            &app_id,
            vec![PreviewWindow::fixture(app_id.clone(), 5, "Window")],
            0,
        );
        let presentation = presentation_for(&state).expect("presentation");
        assert_eq!(
            (presentation.anchor_x, presentation.anchor_y),
            (anchor_x, anchor_y)
        );
        let popup = presentation.layout.popup;
        assert!(popup.left_dip >= 0.0 && popup.right_dip <= 960.0 + 0.01);
        assert!(popup.top_dip >= 0.0 && popup.bottom_dip <= 540.0 + 0.01);
        assert_eq!(presentation.spec.cards.len(), 1);
        assert!(presentation.spec.cards[0].hole.width_dip() > 0.0);
        assert!(presentation.spec.cards[0].hole.height_dip() > 0.0);
    }
}

#[test]
fn hover_gates_non_running_apps_and_click_suppresses_until_leave() {
    let a = app("fixture-app");
    let rect = Rect::new(100.0, 300.0, 40.0, 40.0);
    let mut state = BarState {
        visibility: super::State::Shown,
        ..BarState::default()
    };
    assert!(!hover_app(&mut state, &a, rect, false, 0));
    assert!(matches!(state.preview_state, PreviewState::Hidden { .. }));
    assert!(state.preview_state.active_timer().is_none());

    assert!(hover_app(&mut state, &a, rect, true, 1000));
    assert_eq!(
        state
            .preview_state
            .active_timer()
            .map(|timer| timer.deadline_ms()),
        Some(1080)
    );
    assert_eq!(
        state.preview_hover.as_ref().map(|hover| &hover.app),
        Some(&a)
    );

    assert!(click_app(&mut state));
    assert!(state.preview_state.is_suppressed(&a));
    // Staying on the clicked icon does not reopen; leaving clears the suppression.
    assert!(!hover_app(&mut state, &a, rect, true, 1010));
    assert!(state.preview_state.is_suppressed(&a));
    assert!(leave_app(&mut state, &a, 1020));
    assert!(!state.preview_state.is_suppressed(&a));
    assert!(matches!(state.preview_state, PreviewState::Hidden { .. }));
    assert!(hover_app(&mut state, &a, rect, true, 1030));
    assert_eq!(
        state
            .preview_state
            .active_timer()
            .map(|timer| timer.deadline_ms()),
        Some(1110)
    );
}

#[test]
fn bar_leave_starts_close_grace_and_hides_host_and_overlay_after_timeout() {
    let a = app("fixture-app");
    let window = PreviewWindow::fixture(a.clone(), 1, "Doc");
    let (tx, rx) = fake_tx(8);
    let (fake, controller) = fake_overlay();
    let mut state = BarState {
        visibility: super::State::Shown,
        theme: Theme::Ios,
        bar_width: 960.0,
        bar_height: 540.0,
        preview_host_tx: Some(tx),
        preview_overlay: Some(controller),
        preview_hover: Some(hover(Rect::new(100.0, 300.0, 40.0, 40.0))),
        preview_state: ready_state(&a, vec![window], 0),
        ..BarState::default()
    };
    let _ = hover_app(&mut state, &a, Rect::new(100.0, 300.0, 40.0, 40.0), true, 0);
    assert!(bar_hover_change(&mut state, false, 1000));
    assert_eq!(
        state.preview_hover_app, None,
        "leaving clears the live hover"
    );
    assert!(matches!(
        state.preview_state,
        PreviewState::PendingClose { .. }
    ));
    let timer = state
        .preview_state
        .active_timer()
        .cloned()
        .expect("close grace timer");
    assert_eq!(timer.deadline_ms(), 1300);
    let mut rune_tx = Tx::default();
    assert!(!poll_preview(&mut state, 1.2, &mut rune_tx));
    assert_eq!(rx.try_recv(), Err(std::sync::mpsc::TryRecvError::Empty));
    assert!(poll_preview(&mut state, 1.3, &mut rune_tx));
    assert!(matches!(state.preview_state, PreviewState::Hidden { .. }));
    assert_eq!(rx.try_recv(), Ok(PreviewCommand::Hide));
    assert_eq!(*fake.hides.lock().expect("hides lock"), 1);
}

#[test]
fn stale_recheck_after_leave_cannot_restore_the_preview() {
    let a = app("fixture-app");
    let window = PreviewWindow::fixture(a.clone(), 2, "Doc");
    let (tx, rx) = fake_tx(8);
    let (fake, controller) = fake_overlay();
    let mut state = BarState {
        visibility: super::State::Shown,
        theme: Theme::Ios,
        bar_width: 960.0,
        bar_height: 540.0,
        preview_host_tx: Some(tx),
        preview_overlay: Some(controller),
        preview_hover: Some(hover(Rect::new(100.0, 300.0, 40.0, 40.0))),
        preview_state: ready_state(&a, vec![window], 0),
        ..BarState::default()
    };
    assert!(bar_hover_change(&mut state, false, 1000));
    push_preview_event(
        &mut state,
        PreviewEvent::PointerRecheck {
            over_app: Some(a.clone()),
            over_popup: false,
        },
    );
    let mut rune_tx = Tx::default();
    assert!(!poll_preview(&mut state, 1.05, &mut rune_tx));
    assert!(
        matches!(state.preview_state, PreviewState::PendingClose { .. }),
        "a stale icon recheck never revives a closing preview"
    );
    // Even a direct recheck naming the shown app leaves it closing.
    assert!(!apply_preview_event(
        &mut state,
        PreviewEvent::PointerRecheck {
            over_app: Some(a.clone()),
            over_popup: false,
        },
        1100,
    ));
    assert!(matches!(
        state.preview_state,
        PreviewState::PendingClose { .. }
    ));
    assert!(rx.try_recv().is_err());
    assert_eq!(*fake.hides.lock().expect("hides lock"), 0);
    // The popup itself still revives inside the grace.
    push_preview_event(
        &mut state,
        PreviewEvent::PointerRecheck {
            over_app: None,
            over_popup: true,
        },
    );
    assert!(poll_preview(&mut state, 1.15, &mut rune_tx));
    assert!(matches!(state.preview_state, PreviewState::Shown { .. }));
}

#[test]
fn full_host_channel_queues_and_retries_hide_without_dropping_it() {
    let a = app("fixture-app");
    let window = PreviewWindow::fixture(a.clone(), 3, "Doc");
    let (tx, rx) = fake_tx(1);
    tx.try_send(PreviewCommand::QueryWindows { app: a.clone() })
        .expect("filler command fills the one-slot channel");
    let (fake, controller) = fake_overlay();
    let mut state = BarState {
        visibility: super::State::Shown,
        theme: Theme::Ios,
        bar_width: 960.0,
        bar_height: 540.0,
        preview_host_tx: Some(tx),
        preview_overlay: Some(controller),
        preview_hover: Some(hover(Rect::new(100.0, 300.0, 40.0, 40.0))),
        preview_state: ready_state(&a, vec![window], 0),
        ..BarState::default()
    };
    assert!(apply_preview_event(
        &mut state,
        PreviewEvent::Dismiss(PreviewDismiss::DisplayChanged),
        1000
    ));
    assert!(matches!(state.preview_state, PreviewState::Hidden { .. }));
    assert_eq!(
        *fake.hides.lock().expect("hides lock"),
        1,
        "the overlay hides immediately"
    );
    assert!(
        state.notice.is_none(),
        "a full channel queues the Hide instead of reporting the host down"
    );
    assert_eq!(state.preview_host_outbox.len(), 1);
    assert_eq!(
        rx.try_recv(),
        Ok(PreviewCommand::QueryWindows { app: a.clone() })
    );
    let mut rune_tx = Tx::default();
    poll_preview(&mut state, 0.0, &mut rune_tx);
    assert_eq!(
        rx.try_recv(),
        Ok(PreviewCommand::Hide),
        "the queued Hide is delivered as soon as the channel has room"
    );
    assert!(state.preview_host_outbox.is_empty());
    assert!(state.notice.is_none());
}

#[test]
fn leave_and_reopen_shows_one_overlay_per_open_without_afterimage() {
    let a = app("fixture-app");
    let window = PreviewWindow::fixture(a.clone(), 4, "Doc");
    let (tx, rx) = fake_tx(8);
    let (fake, controller) = fake_overlay();
    let mut state = BarState {
        visibility: super::State::Shown,
        theme: Theme::Ios,
        bar_width: 960.0,
        bar_height: 540.0,
        preview_host_tx: Some(tx),
        preview_overlay: Some(controller),
        ..BarState::default()
    };
    let rect = Rect::new(100.0, 300.0, 40.0, 40.0);
    assert!(hover_app(&mut state, &a, rect, true, 0));
    let dwell = state.preview_state.active_timer().cloned().expect("dwell");
    assert!(apply_preview_event(
        &mut state,
        PreviewEvent::TimerElapsed { token: dwell.token },
        80
    ));
    assert!(apply_preview_event(
        &mut state,
        PreviewEvent::Windows {
            app: a.clone(),
            windows: vec![window.clone()],
            overflow: 0,
        },
        90
    ));
    assert!(matches!(state.preview_state, PreviewState::Shown { .. }));
    assert_eq!(fake.shown.lock().expect("shown lock").len(), 1);
    assert!(bar_hover_change(&mut state, false, 1000));
    let mut rune_tx = Tx::default();
    assert!(poll_preview(&mut state, 1.3, &mut rune_tx));
    assert!(matches!(state.preview_state, PreviewState::Hidden { .. }));
    assert_eq!(*fake.hides.lock().expect("hides lock"), 1);
    assert!(hover_app(&mut state, &a, rect, true, 2000));
    let dwell = state.preview_state.active_timer().cloned().expect("dwell");
    assert!(apply_preview_event(
        &mut state,
        PreviewEvent::TimerElapsed { token: dwell.token },
        2080
    ));
    assert!(apply_preview_event(
        &mut state,
        PreviewEvent::Windows {
            app: a.clone(),
            windows: vec![window],
            overflow: 0,
        },
        2090
    ));
    assert!(matches!(state.preview_state, PreviewState::Shown { .. }));
    assert_eq!(
        fake.shown.lock().expect("shown lock").len(),
        2,
        "the reopened preview shows exactly once more"
    );
    let mut commands = Vec::new();
    while let Ok(command) = rx.try_recv() {
        commands.push(command);
    }
    assert_eq!(
        commands
            .iter()
            .filter(|command| matches!(command, PreviewCommand::Show(_)))
            .count(),
        2
    );
    assert_eq!(
        commands
            .iter()
            .filter(|command| matches!(command, PreviewCommand::Hide))
            .count(),
        1
    );
}

#[test]
fn proxy_preview_renders_only_without_a_live_overlay_controller() {
    use openotch_ui::rune::{Env, Runtime};

    for (theme, islands) in [
        (Theme::Material, false),
        (Theme::Ios, true),
        (Theme::Material, true),
        (Theme::Haze, false),
        (Theme::Nthing, false),
    ] {
        for live in [false, true] {
            let mut state = BarState {
                visibility: super::State::Shown,
                theme,
                islands,
                edge_inset: if islands || theme == Theme::Haze {
                    openotch_ui::tokens::BAR_ISLAND_MARGIN
                } else {
                    0.0
                },
                bar_width: 1920.0,
                bar_height: 540.0,
                apps: BarApps::fixture(),
                tray: super::BarTray::fixture(),
                ..BarState::default()
            };
            state.taskbar_tray = true;
            let index = state.apps.ordered()[0];
            let app_id = state.apps.snapshot.apps[index].id.clone();
            state.hovered = Some(index);
            state.preview_state = ready_state(
                &app_id,
                vec![PreviewWindow::fixture(app_id.clone(), 9, "Doc")],
                0,
            );
            if live {
                let (fake, controller) = fake_overlay();
                let _keep = fake;
                state.preview_overlay = Some(controller);
            }
            let mut rt = Runtime::new(state, super::view, (1920.0, 540.0), Env::new(true, 1.0));
            rt.frame(0.0);
            let has_proxy = rt
                .elements()
                .iter()
                .any(|element| element.key.as_deref() == Some("island-preview"));
            assert_eq!(
                has_proxy, !live,
                "{theme:?} islands={islands}: the in-bar proxy paints only when no live overlay owns the preview"
            );
        }
    }
}
