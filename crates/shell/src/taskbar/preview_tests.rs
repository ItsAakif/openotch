//! Pure tests for preview state, timings, layout and zero-idle polling.

use openotch_platform::preview::{PreviewRect, PreviewSkin, PreviewWindow};
use openotch_platform::taskbar::AppId;
use openotch_ui::rune::Tx;
use openotch_ui::theme::PreviewTokens;
use openotch_ui::tokens;

use super::BarState;
use super::preview::*;

fn app(id: &str) -> AppId {
    AppId::new(id)
}

fn settings(size: u8) -> PreviewSettings {
    PreviewSettings {
        size_percent: size,
        ..PreviewSettings::default()
    }
}

#[test]
fn default_timings_and_scale_tokens_match_parity() {
    assert_eq!(DWELL_MS, 80);
    assert_eq!(SWAP_MS, 200);
    assert_eq!(CLOSE_MS, 300);
    assert_eq!(SCALE_MIN_PERCENT, 60);
    assert_eq!(SCALE_MAX_PERCENT, 200);
    assert_eq!(SCALE_DEFAULT_PERCENT, 100);
    let defaults = PreviewSettings::default();
    assert!(defaults.enabled);
    assert_eq!(defaults.size_percent, 100);
    assert!(!defaults.middle_click_close);
    assert_eq!(settings(20).normalized().size_percent, 60);
    assert_eq!(settings(240).normalized().size_percent, 200);
    for constructor in [
        PreviewTokens::ios,
        PreviewTokens::material,
        PreviewTokens::nothing,
        PreviewTokens::haze,
    ] {
        let p = constructor();
        assert_eq!(p.width, 196.0);
        assert_eq!(p.title_row, 28.0);
        assert_eq!(p.icon, 16.0);
        assert_eq!(p.close, 22.0);
        assert_eq!((p.columns, p.rows), (6, 3));
        assert_eq!(p.dwell_ms, 80);
        assert_eq!(p.swap_ms, 200);
        assert_eq!(p.close_ms, 300);
        assert_eq!(p.scale_min_percent, 60);
        assert_eq!(p.scale_max_percent, 200);
    }
}

#[test]
fn dwell_queries_once_then_windows_show_and_stale_timer_is_ignored() {
    let a = app("calc");
    let (state, effects) = step(
        &PreviewState::default(),
        PreviewEvent::PointerEnterIcon { app: a.clone() },
        PreviewSettings::default(),
        1000,
    );
    assert!(effects.changed);
    let timer = effects.wake.clone().expect("dwell timer");
    assert_eq!(timer.deadline_ms(), 1080);
    assert!(matches!(
        state,
        PreviewState::PendingDwell {
            awaiting_windows: false,
            ..
        }
    ));
    assert_eq!(state.active_timer(), Some(&timer));

    let (state, effects) = step(
        &state,
        PreviewEvent::TimerElapsed {
            token: timer.token.clone(),
        },
        PreviewSettings::default(),
        1079,
    );
    assert!(!effects.changed);
    assert_eq!(effects.actions.len(), 0);

    let (state, effects) = step(
        &state,
        PreviewEvent::TimerElapsed {
            token: timer.token.clone(),
        },
        PreviewSettings::default(),
        1080,
    );
    assert_eq!(
        effects.actions,
        vec![PreviewAction::QueryWindows { app: a.clone() }]
    );
    assert!(state.active_timer().is_none());

    let (state, effects) = step(
        &state,
        PreviewEvent::Windows {
            app: a.clone(),
            windows: Vec::new(),
            overflow: 20,
        },
        PreviewSettings::default(),
        1100,
    );
    assert_eq!(
        effects.actions,
        vec![PreviewAction::Show { app: a.clone() }]
    );
    if let PreviewState::Shown {
        windows,
        pointer,
        hover_target,
        ..
    } = &state
    {
        assert_eq!(pointer, &PreviewPointer::Icon);
        assert_eq!(hover_target.as_ref(), Some(&a));
        assert_eq!(windows.status(), Some(PreviewStatus::Empty));
    } else {
        panic!("expected shown, got {state:?}");
    }
    let old = timer.token.clone();
    let (same, effects) = step(
        &state,
        PreviewEvent::TimerElapsed { token: old },
        PreviewSettings::default(),
        5000,
    );
    assert_eq!(same, state);
    assert!(!effects.changed);
}

#[test]
fn click_suppresses_until_pointer_leaves_then_hover_reopens() {
    let a = app("calc");
    let (state, _) = step(
        &PreviewState::default(),
        PreviewEvent::PointerEnterIcon { app: a.clone() },
        PreviewSettings::default(),
        0,
    );
    let (state, effects) = step(&state, PreviewEvent::Click, PreviewSettings::default(), 10);
    assert!(effects.changed);
    assert!(matches!(
        state,
        PreviewState::Hidden {
            suppressed_app: Some(_)
        }
    ));

    let (still, effects) = step(
        &state,
        PreviewEvent::PointerEnterIcon { app: a.clone() },
        PreviewSettings::default(),
        20,
    );
    assert!(!effects.changed);
    assert_eq!(still, state);

    let (left, effects) = step(
        &state,
        PreviewEvent::PointerLeaveIcon { app: a.clone() },
        PreviewSettings::default(),
        30,
    );
    assert!(effects.changed);
    assert!(matches!(
        left,
        PreviewState::Hidden {
            suppressed_app: None
        }
    ));

    let (reopen, effects) = step(
        &left,
        PreviewEvent::PointerEnterIcon { app: a.clone() },
        PreviewSettings::default(),
        40,
    );
    assert!(effects.changed);
    assert!(effects.wake.is_some());
    assert!(matches!(reopen, PreviewState::PendingDwell { .. }));
}

fn shown_state(a: &AppId, scale: u8) -> PreviewState {
    let (state, _) = step(
        &PreviewState::default(),
        PreviewEvent::PointerEnterIcon { app: a.clone() },
        PreviewSettings::default(),
        0,
    );
    let timer = state.active_timer().cloned().expect("dwell");
    let (state, _) = step(
        &state,
        PreviewEvent::TimerElapsed { token: timer.token },
        PreviewSettings::default(),
        80,
    );
    let (state, _) = step(
        &state,
        PreviewEvent::Windows {
            app: a.clone(),
            windows: Vec::new(),
            overflow: 0,
        },
        settings(scale),
        100,
    );
    state
}

#[test]
fn leaving_icon_and_overlay_closes_after_300ms_but_overlay_hover_keeps_open() {
    let a = app("calc");
    let state = shown_state(&a, 100);
    let (state, effects) = step(
        &state,
        PreviewEvent::PointerEnterOverlay,
        PreviewSettings::default(),
        200,
    );
    assert!(effects.changed);
    assert!(matches!(state, PreviewState::Shown { .. }));

    let (state, effects) = step(
        &state,
        PreviewEvent::PointerLeaveIcon { app: a.clone() },
        PreviewSettings::default(),
        250,
    );
    assert!(effects.changed);
    assert!(
        matches!(state, PreviewState::Shown { .. }),
        "overlay hover keeps the card open"
    );
    assert!(effects.wake.is_none());

    let (state, effects) = step(
        &state,
        PreviewEvent::PointerLeaveOverlay,
        PreviewSettings::default(),
        300,
    );
    let timer = effects.wake.expect("close timer");
    assert_eq!(timer.deadline_ms(), 600);
    assert_eq!(timer.token.kind, PreviewTimerKind::Close);

    let (state, effects) = step(
        &state,
        PreviewEvent::TimerElapsed {
            token: timer.token.clone(),
        },
        PreviewSettings::default(),
        599,
    );
    assert!(!effects.changed);
    let (state, effects) = step(
        &state,
        PreviewEvent::TimerElapsed { token: timer.token },
        PreviewSettings::default(),
        600,
    );
    assert!(effects.changed);
    assert_eq!(
        effects.actions,
        vec![PreviewAction::Hide {
            app: Some(a.clone())
        }]
    );
    assert!(matches!(state, PreviewState::Hidden { .. }));
}

#[test]
fn hovering_another_app_swaps_after_200ms_and_late_windows_are_ignored() {
    let a = app("calc");
    let b = app("notepad");
    let state = shown_state(&a, 100);
    let (state, effects) = step(
        &state,
        PreviewEvent::PointerEnterIcon { app: b.clone() },
        PreviewSettings::default(),
        100,
    );
    let timer = effects.wake.expect("swap timer");
    assert_eq!(timer.deadline_ms(), 300);
    assert_eq!(timer.token.kind, PreviewTimerKind::Swap);
    assert!(matches!(
        state,
        PreviewState::PendingSwap {
            awaiting_windows: false,
            ..
        }
    ));

    let (state, effects) = step(
        &state,
        PreviewEvent::TimerElapsed {
            token: timer.token.clone(),
        },
        PreviewSettings::default(),
        300,
    );
    assert_eq!(
        effects.actions,
        vec![
            PreviewAction::Hide { app: Some(a) },
            PreviewAction::QueryWindows { app: b.clone() },
        ]
    );

    let (state, effects) = step(
        &state,
        PreviewEvent::Windows {
            app: app("other"),
            windows: Vec::new(),
            overflow: 0,
        },
        PreviewSettings::default(),
        310,
    );
    assert!(!effects.changed);
    assert!(matches!(
        state,
        PreviewState::PendingSwap {
            awaiting_windows: true,
            ..
        }
    ));

    let (state, effects) = step(
        &state,
        PreviewEvent::Windows {
            app: b.clone(),
            windows: Vec::new(),
            overflow: 0,
        },
        PreviewSettings::default(),
        320,
    );
    assert_eq!(effects.actions, vec![PreviewAction::Show { app: b }]);
    assert!(matches!(state, PreviewState::Shown { .. }));
}

#[test]
fn dismiss_disable_and_scale_changes_are_immediate() {
    let a = app("calc");
    let state = shown_state(&a, 100);
    let (state, effects) = step(
        &state,
        PreviewEvent::Dismiss(PreviewDismiss::Flyout),
        PreviewSettings::default(),
        200,
    );
    assert!(effects.changed);
    assert_eq!(
        effects.actions,
        vec![PreviewAction::Hide {
            app: Some(a.clone())
        }]
    );
    assert!(matches!(state, PreviewState::Hidden { .. }));

    let state = shown_state(&a, 100);
    let disabled = PreviewSettings {
        enabled: false,
        ..PreviewSettings::default()
    };
    let (hidden_state, effects) = step(&state, PreviewEvent::SettingsChanged, disabled, 200);
    assert!(effects.changed);
    assert_eq!(
        effects.actions,
        vec![PreviewAction::Hide {
            app: Some(a.clone())
        }]
    );
    assert!(matches!(hidden_state, PreviewState::Hidden { .. }));
    let (still, effects) = step(
        &hidden_state,
        PreviewEvent::PointerEnterIcon { app: a.clone() },
        disabled,
        210,
    );
    assert!(!effects.changed);
    assert!(effects.actions.is_empty());
    assert!(effects.wake.is_none());
    assert!(matches!(still, PreviewState::Hidden { .. }));

    let state = shown_state(&a, 100);
    let (moved, effects) = step(&state, PreviewEvent::SettingsChanged, settings(150), 200);
    assert!(effects.changed);
    assert_eq!(
        effects.actions,
        vec![PreviewAction::Relayout { app: a.clone() }]
    );
    if let PreviewState::Shown { scale_percent, .. } = moved {
        assert_eq!(scale_percent, 150);
    } else {
        panic!("expected shown");
    }
}

#[test]
fn recheck_only_acts_while_open_and_outside_starts_close() {
    let a = app("calc");
    let hidden = PreviewState::default();
    let (still, effects) = step(
        &hidden,
        PreviewEvent::PointerRecheck {
            over_app: None,
            over_popup: false,
        },
        PreviewSettings::default(),
        0,
    );
    assert_eq!(still, hidden);
    assert!(!effects.changed);
    let state = shown_state(&a, 100);
    let (state, effects) = step(
        &state,
        PreviewEvent::PointerRecheck {
            over_app: None,
            over_popup: false,
        },
        PreviewSettings::default(),
        500,
    );
    let timer = effects.wake.expect("close timer");
    assert_eq!(timer.deadline_ms(), 800);
    assert_eq!(timer.token.kind, PreviewTimerKind::Close);
    assert!(matches!(state, PreviewState::PendingClose { .. }));
}

#[test]
fn layout_matches_parity_grid_scale_holes_and_clamping() {
    let p = PreviewTokens::ios();
    let bounds = PreviewRect {
        left_dip: 0.0,
        top_dip: 0.0,
        right_dip: 1920.0,
        bottom_dip: 1080.0,
    };
    let layout = layout_preview(&p, 2, 0, 100, None, 960.0, 1000.0, bounds, PreviewSkin::Ios);
    assert_eq!(layout.scale_percent, 100);
    assert_eq!(layout.card_width, 196.0);
    assert_eq!(layout.cards.len(), 2);
    assert_eq!(layout.columns, 2);
    assert_eq!(layout.rows, 1);
    let card = layout.cards[0].card;
    assert!((card.right_dip - card.left_dip - 196.0).abs() < 0.01);
    let expected_h = p.title_row + 196.0 / (16.0 / 9.0);
    assert!(
        (card.bottom_dip - card.top_dip - expected_h).abs() < 0.01,
        "card height {}",
        card.bottom_dip - card.top_dip
    );
    let hole = layout.cards[0].hole;
    assert!((hole.right_dip - hole.left_dip - 196.0).abs() < 0.01);
    assert!((hole.bottom_dip - hole.top_dip - 196.0 / (16.0 / 9.0)).abs() < 0.01);
    assert!(
        (layout.popup.right_dip - layout.popup.left_dip - (2.0 * 196.0 + 8.0 + 16.0)).abs() < 0.01
    );
    assert!((layout.popup.bottom_dip - (1000.0 - tokens::BAR_PANEL_ANCHOR_GAP)).abs() < 0.01);
    let title = layout.cards[0].title_row;
    assert!((title.bottom_dip - title.top_dip - 28.0).abs() < 0.01);
    let icon = layout.cards[0].icon;
    assert!((icon.right_dip - icon.left_dip - 16.0).abs() < 0.01);
    let close = layout.cards[0].close;
    assert!((close.right_dip - close.left_dip - 22.0).abs() < 0.01);

    let scaled = layout_preview(&p, 1, 0, 150, None, 960.0, 1000.0, bounds, PreviewSkin::Ios);
    assert_eq!(scaled.scale_percent, 150);
    assert!((scaled.card_width - 294.0).abs() < 0.01);
    assert!((scaled.title_row_height - 42.0).abs() < 0.01);
    assert!((scaled.icon - 24.0).abs() < 0.01);
    assert!((scaled.close - 33.0).abs() < 0.01);
    let clamped = layout_preview(&p, 1, 0, 500, None, 960.0, 1000.0, bounds, PreviewSkin::Ios);
    assert_eq!(clamped.scale_percent, 200);
    let low = layout_preview(&p, 1, 0, 5, None, 960.0, 1000.0, bounds, PreviewSkin::Ios);
    assert_eq!(low.scale_percent, 60);

    let edge = layout_preview(&p, 0, 0, 100, None, 5.0, 5.0, bounds, PreviewSkin::Haze);
    assert!(edge.popup.left_dip >= 0.0 && edge.popup.top_dip >= 0.0);
    assert!(edge.popup.right_dip <= 1920.0 && edge.popup.bottom_dip <= 1080.0);
    assert!(edge.is_empty());
    assert_eq!(edge.status_rect().left_dip, edge.padding);
}

#[test]
fn layout_folds_beyond_18_into_overflow_and_shares_tallest_row() {
    let p = PreviewTokens::material();
    let bounds = PreviewRect {
        left_dip: 0.0,
        top_dip: 0.0,
        right_dip: 1920.0,
        bottom_dip: 1080.0,
    };
    let aspects = vec![Some(16.0 / 9.0); 20];
    let layout = layout_preview_aspects(
        &p,
        &aspects,
        0,
        100,
        960.0,
        1000.0,
        bounds,
        PreviewSkin::Material,
    );
    assert_eq!(layout.cards.len(), 18);
    assert_eq!(layout.overflow, 2);
    assert_eq!((layout.columns, layout.rows), (6, 3));
    assert!(layout.overflow_rect.is_some());
    let uniform = layout_preview(
        &p,
        20,
        0,
        100,
        None,
        960.0,
        1000.0,
        bounds,
        PreviewSkin::Material,
    );
    assert_eq!(uniform.cards.len(), 18);
    assert_eq!(
        uniform.overflow, 2,
        "uniform layout folds beyond 18 into overflow"
    );
    let mixed = vec![Some(2.0), Some(1.0), Some(2.0)];
    let layout = layout_preview_aspects(
        &p,
        &mixed,
        0,
        100,
        500.0,
        1000.0,
        bounds,
        PreviewSkin::Material,
    );
    let h0 = layout.cards[0].card.bottom_dip - layout.cards[0].card.top_dip;
    let h1 = layout.cards[1].card.bottom_dip - layout.cards[1].card.top_dip;
    let h2 = layout.cards[2].card.bottom_dip - layout.cards[2].card.top_dip;
    assert!(
        (h0 - h1).abs() < 0.01 && (h0 - h2).abs() < 0.01,
        "row cards share tallest height"
    );
    let bad = layout_preview(
        &p,
        1,
        0,
        100,
        Some(f32::NAN),
        960.0,
        1000.0,
        bounds,
        PreviewSkin::Material,
    );
    let expected = p.title_row + 196.0 / (16.0 / 9.0);
    let got = bad.cards[0].card.bottom_dip - bad.cards[0].card.top_dip;
    assert!((got - expected).abs() < 0.01);
}

fn fake_tx(
    capacity: usize,
) -> (
    std::sync::mpsc::SyncSender<openotch_platform::preview::PreviewCommand>,
    std::sync::mpsc::Receiver<openotch_platform::preview::PreviewCommand>,
) {
    std::sync::mpsc::sync_channel(capacity)
}

#[test]
fn bar_state_dispatches_query_show_hide_and_resets_on_hidden() {
    let a = app("calc");
    let (tx, rx) = fake_tx(8);
    let mut state = BarState {
        visibility: super::State::Shown,
        preview_host_tx: Some(tx),
        ..BarState::default()
    };
    let mut t = Tx::default();
    assert!(!poll_preview(&mut state, 0.0, &mut t));
    assert!(state.preview_state.active_timer().is_none());

    assert!(apply_preview_event(
        &mut state,
        PreviewEvent::PointerEnterIcon { app: a.clone() },
        0
    ));
    let timer = state.preview_state.active_timer().cloned().expect("dwell");
    assert!(!poll_preview(&mut state, 0.05, &mut t));
    assert!(rx.try_recv().is_err(), "not due yet");
    assert!(apply_preview_event(
        &mut state,
        PreviewEvent::TimerElapsed { token: timer.token },
        80
    ));
    assert_eq!(
        rx.try_recv(),
        Ok(openotch_platform::preview::PreviewCommand::QueryWindows { app: a.clone() })
    );
    let window = PreviewWindow::fixture(a.clone(), 7, "Notes");
    assert!(apply_preview_event(
        &mut state,
        PreviewEvent::Windows {
            app: a.clone(),
            windows: vec![window.clone()],
            overflow: 0,
        },
        90
    ));
    assert!(state.preview_state.is_visible());
    let shown = rx.try_recv().expect("Show command sent");
    match shown {
        openotch_platform::preview::PreviewCommand::Show(spec) => {
            assert_eq!(
                spec.cards.len(),
                1,
                "non-empty fixture cards reach the host"
            );
            assert_eq!(spec.cards[0].window, window.id);
            assert!(spec.cards[0].hole.width_dip() > 0.0);
            assert!(spec.cards[0].hole.height_dip() > 0.0);
            assert!(spec.cards[0].card.height_dip() > spec.cards[0].hole.height_dip());
        }
        other => panic!("expected Show spec, got {other:?}"),
    }

    // Hiding the bar clears the preview and sends Hide without arming a wake.
    assert!(clear_preview(&mut state));
    assert!(matches!(state.preview_state, PreviewState::Hidden { .. }));
    assert!(state.preview_state.active_timer().is_none());
    assert_eq!(
        rx.try_recv(),
        Ok(openotch_platform::preview::PreviewCommand::Hide)
    );
    assert!(!poll_preview(&mut state, 100.0, &mut t));
    assert!(state.preview_state.active_timer().is_none());
}

#[test]
fn live_bottom_pinned_bar_translates_hover_targets_into_display_points() {
    use openotch_ui::theme::Theme;

    use super::State;
    use super::geometry::Rect;
    let a = app("fixture-app");
    // A 1920x1080 DIP display with a 960x540 bottom-pinned bar overlay at
    // (480, 540): the theme view records the hover target in bar-window
    // points, far below the display top.
    let mut state = BarState {
        theme: Theme::Ios,
        visibility: State::Shown,
        bar_width: 960.0,
        bar_height: 540.0,
        display_width: 1920.0,
        display_height: 1080.0,
        window_origin_x: 480.0,
        window_origin_y: 540.0,
        preview_hover: Some(PreviewHoverTarget {
            app: a.clone(),
            rect: Rect::new(470.0, 500.0, 40.0, 40.0),
        }),
        preview_state: PreviewState::Shown {
            app: a.clone(),
            windows: PreviewWindows::Ready {
                windows: vec![PreviewWindow::fixture(a.clone(), 21, "Document")],
                overflow: 0,
            },
            pointer: PreviewPointer::Icon,
            hover_target: Some(a.clone()),
            scale_percent: 100,
        },
        preview_settings: PreviewSettings::default(),
        ..BarState::default()
    };
    let bounds = display_bounds(&state);
    assert_eq!(
        (bounds.x, bounds.y, bounds.width, bounds.height),
        (0.0, 0.0, 1920.0, 1080.0)
    );
    let presentation = presentation_for(&state).expect("presentation");
    assert_eq!(
        presentation.anchor_x,
        480.0 + 490.0,
        "the target centre is translated to display-local x"
    );
    assert_eq!(
        presentation.anchor_y,
        540.0 + 500.0,
        "the target top is translated to display-local y"
    );
    let popup = presentation.layout.popup;
    let popup_height = popup.bottom_dip - popup.top_dip;
    assert_eq!(presentation.spec.origin.y_dip, popup.top_dip);
    assert!(
        (popup.bottom_dip - (1040.0 - tokens::BAR_PANEL_ANCHOR_GAP)).abs() <= 0.51,
        "the popup bottom sits one anchor gap above the hovered app: {}",
        popup.bottom_dip
    );
    assert!(
        (popup.top_dip - (1040.0 - tokens::BAR_PANEL_ANCHOR_GAP - popup_height)).abs() <= 0.51,
        "the popup opens directly above the app at display y, not near the top: {}",
        popup.top_dip
    );
    assert!(
        popup.top_dip > 540.0,
        "the live popup is never clamped to the display top: {}",
        popup.top_dip
    );
    assert!(popup.bottom_dip <= 1032.0 + 0.51);
    assert!(popup.left_dip >= 0.0 && popup.right_dip <= 1920.0 + 0.01);

    // Moving the bar window to the bottom of a 1920x1080 display with a
    // 960x540 window: its local top lands at 540, so a target near the bottom
    // of the window still anchors near 1080 minus its offset.
    state.window_origin_y = 540.0;
    state.preview_hover = Some(PreviewHoverTarget {
        app: a.clone(),
        rect: Rect::new(470.0, 500.0, 40.0, 40.0),
    });
    let moved = presentation_for(&state).expect("moved presentation");
    assert!((moved.anchor_y - 1040.0).abs() <= 0.01);
    assert!((moved.spec.origin.y_dip - moved.layout.popup.top_dip).abs() <= 0.01);
}

#[test]
fn missing_display_fields_keep_the_headless_canvas_as_the_clamp_bounds() {
    use super::State;
    use super::geometry::Rect;
    let state = BarState {
        visibility: State::Shown,
        bar_width: 960.0,
        bar_height: 540.0,
        ..BarState::default()
    };
    let bounds = display_bounds(&state);
    assert_eq!(
        (bounds.width, bounds.height),
        (960.0, 540.0),
        "headless scenes clamp inside their full canvas"
    );
    let target = Rect::new(300.0, 320.0, 40.0, 40.0);
    assert_eq!(display_target_rect(&state, target), target);
    assert_eq!(anchor_for(target, bounds), (320.0, 320.0));
}
