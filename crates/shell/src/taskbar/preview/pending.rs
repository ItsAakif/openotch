//! Pure transitions for swap and close pending states.

use openotch_platform::taskbar::AppId;

use super::helpers::{hidden_hide, snapshot_with_pointer};
use super::model::{
    PreviewEffects, PreviewEvent, PreviewPointer, PreviewSettings, PreviewState, PreviewTimer,
    PreviewTimerKind, ShownPreview, changed, hidden, hide_action, prepare_windows,
    reason_or_unavailable, timer,
};

pub(super) fn swap_step(
    app: &AppId,
    previous: &ShownPreview,
    timer: &PreviewTimer,
    awaiting: bool,
    event: PreviewEvent,
    settings: PreviewSettings,
    now_ms: u64,
) -> (PreviewState, PreviewEffects) {
    let keep = || {
        (
            PreviewState::PendingSwap {
                app: app.clone(),
                previous: Box::new(previous.clone()),
                timer: timer.clone(),
                awaiting_windows: awaiting,
            },
            PreviewEffects::default(),
        )
    };
    match event {
        PreviewEvent::TimerElapsed { token }
            if token == timer.token && !awaiting && now_ms >= timer.deadline_ms() =>
        {
            (
                PreviewState::PendingSwap {
                    app: app.clone(),
                    previous: Box::new(previous.clone()),
                    timer: timer.clone(),
                    awaiting_windows: true,
                },
                PreviewEffects {
                    changed: true,
                    actions: vec![
                        hide_action(Some(previous.app.clone())),
                        super::model::PreviewAction::QueryWindows { app: app.clone() },
                    ],
                    ..PreviewEffects::default()
                },
            )
        }
        PreviewEvent::Windows {
            app: answered,
            windows,
            overflow,
        } if &answered == app && awaiting => (
            PreviewState::Shown {
                app: app.clone(),
                windows: prepare_windows(windows, overflow),
                pointer: PreviewPointer::Icon,
                hover_target: Some(app.clone()),
                scale_percent: settings.size_percent,
            },
            PreviewEffects {
                changed: true,
                actions: vec![super::model::PreviewAction::Show { app: app.clone() }],
                ..PreviewEffects::default()
            },
        ),
        PreviewEvent::PointerEnterIcon { app: entered } | PreviewEvent::AppHover(Some(entered)) => {
            if &entered == app {
                return keep();
            }
            if entered == previous.app && !awaiting {
                let mut restored =
                    snapshot_with_pointer(previous, previous.pointer.with_icon(true));
                restored.hover_target = Some(entered);
                return (
                    restored.into_shown(),
                    PreviewEffects {
                        changed: true,
                        ..PreviewEffects::default()
                    },
                );
            }
            if awaiting {
                return keep();
            }
            let next_timer = super::model::timer(PreviewTimerKind::Swap, now_ms, &entered);
            (
                PreviewState::PendingSwap {
                    app: entered,
                    previous: Box::new(previous.clone()),
                    timer: next_timer.clone(),
                    awaiting_windows: false,
                },
                PreviewEffects {
                    changed: true,
                    wake: Some(next_timer),
                    ..PreviewEffects::default()
                },
            )
        }
        PreviewEvent::PointerEnterOverlay if !awaiting => {
            let restored = snapshot_with_pointer(previous, previous.pointer.with_overlay(true));
            (
                restored.into_shown(),
                PreviewEffects {
                    changed: true,
                    ..PreviewEffects::default()
                },
            )
        }
        PreviewEvent::PointerLeaveIcon { app: left }
            if awaiting || &left == app || left == previous.app =>
        {
            leave_swap(previous, awaiting, now_ms)
        }
        PreviewEvent::AppHover(None) => leave_swap(previous, awaiting, now_ms),
        PreviewEvent::PointerRecheck {
            over_app,
            over_popup,
        } if !awaiting => {
            if over_app.as_ref() == Some(app) {
                return keep();
            }
            if over_popup {
                let restored = snapshot_with_pointer(previous, previous.pointer.with_overlay(true));
                return (
                    restored.into_shown(),
                    PreviewEffects {
                        changed: true,
                        ..PreviewEffects::default()
                    },
                );
            }
            leave_swap(previous, false, now_ms)
        }
        PreviewEvent::Click => {
            let actions = if awaiting {
                Vec::new()
            } else {
                vec![hide_action(Some(previous.app.clone()))]
            };
            (
                hidden(Some(app.clone())),
                PreviewEffects {
                    changed: true,
                    actions,
                    ..PreviewEffects::default()
                },
            )
        }
        PreviewEvent::Dismiss(_) => {
            let effects = if awaiting {
                PreviewEffects {
                    changed: true,
                    ..PreviewEffects::default()
                }
            } else {
                hidden_hide(&previous.app)
            };
            (hidden(None), effects)
        }
        PreviewEvent::HostUnavailable { reason } => {
            let actions = if awaiting {
                Vec::new()
            } else {
                vec![hide_action(Some(previous.app.clone()))]
            };
            (
                hidden(None),
                PreviewEffects {
                    changed: true,
                    actions,
                    notice: Some(reason_or_unavailable(reason)),
                    ..PreviewEffects::default()
                },
            )
        }
        PreviewEvent::ActionFailed { reason } => (
            keep().0,
            PreviewEffects {
                changed: true,
                notice: Some(reason),
                ..PreviewEffects::default()
            },
        ),
        _ => keep(),
    }
}

fn leave_swap(
    previous: &ShownPreview,
    awaiting: bool,
    now_ms: u64,
) -> (PreviewState, PreviewEffects) {
    if awaiting {
        return (hidden(None), changed());
    }
    let close_timer = timer(PreviewTimerKind::Close, now_ms, &previous.app);
    (
        PreviewState::PendingClose {
            shown: Box::new(previous.clone()),
            timer: close_timer.clone(),
        },
        PreviewEffects {
            changed: true,
            wake: Some(close_timer),
            ..PreviewEffects::default()
        },
    )
}

pub(super) fn close_step(
    shown: &ShownPreview,
    timer: &PreviewTimer,
    event: PreviewEvent,
    settings: PreviewSettings,
    now_ms: u64,
) -> (PreviewState, PreviewEffects) {
    let keep = |shown: &ShownPreview, changed_flag: bool| {
        (
            PreviewState::PendingClose {
                shown: Box::new(shown.clone()),
                timer: timer.clone(),
            },
            PreviewEffects {
                changed: changed_flag,
                ..PreviewEffects::default()
            },
        )
    };
    match event {
        PreviewEvent::TimerElapsed { token }
            if token == timer.token && now_ms >= timer.deadline_ms() =>
        {
            (hidden(None), hidden_hide(&shown.app))
        }
        PreviewEvent::PointerEnterOverlay => {
            let restored = snapshot_with_pointer(shown, shown.pointer.with_overlay(true));
            (
                restored.into_shown(),
                PreviewEffects {
                    changed: true,
                    ..PreviewEffects::default()
                },
            )
        }
        PreviewEvent::PointerLeaveOverlay => {
            let next = snapshot_with_pointer(shown, shown.pointer.with_overlay(false));
            if next.pointer.has_icon() {
                (
                    next.clone().into_shown(),
                    PreviewEffects {
                        changed: true,
                        ..PreviewEffects::default()
                    },
                )
            } else {
                keep(&next, next.pointer != shown.pointer)
            }
        }
        PreviewEvent::PointerEnterIcon { app: entered } | PreviewEvent::AppHover(Some(entered)) => {
            if entered == shown.app {
                let mut restored = snapshot_with_pointer(shown, shown.pointer.with_icon(true));
                restored.hover_target = Some(entered);
                (
                    restored.into_shown(),
                    PreviewEffects {
                        changed: true,
                        ..PreviewEffects::default()
                    },
                )
            } else {
                let previous = snapshot_with_pointer(shown, shown.pointer.with_icon(false));
                let swap = super::model::timer(PreviewTimerKind::Swap, now_ms, &entered);
                (
                    PreviewState::PendingSwap {
                        app: entered,
                        previous: Box::new(previous),
                        timer: swap.clone(),
                        awaiting_windows: false,
                    },
                    PreviewEffects {
                        changed: true,
                        wake: Some(swap),
                        ..PreviewEffects::default()
                    },
                )
            }
        }
        PreviewEvent::PointerLeaveIcon { app: left } => {
            let mut next = shown.clone();
            if left == shown.app || next.hover_target.as_ref() == Some(&left) {
                next.pointer = next.pointer.with_icon(false);
                next.hover_target = None;
            }
            if next.pointer.has_overlay() {
                (
                    next.clone().into_shown(),
                    PreviewEffects {
                        changed: true,
                        ..PreviewEffects::default()
                    },
                )
            } else {
                keep(&next, next.pointer != shown.pointer)
            }
        }
        PreviewEvent::AppHover(None) => {
            let mut next = shown.clone();
            next.pointer = next.pointer.with_icon(false);
            next.hover_target = None;
            if next.pointer.has_overlay() {
                (
                    next.clone().into_shown(),
                    PreviewEffects {
                        changed: true,
                        ..PreviewEffects::default()
                    },
                )
            } else {
                keep(&next, next.pointer != shown.pointer)
            }
        }
        PreviewEvent::PointerRecheck {
            over_app,
            over_popup,
        } => {
            if over_popup {
                // The pointer returned to the popup inside the grace: revive it.
                let mut restored =
                    snapshot_with_pointer(shown, PreviewPointer::None.with_overlay(true));
                restored.hover_target = over_app;
                (
                    restored.into_shown(),
                    PreviewEffects {
                        changed: true,
                        ..PreviewEffects::default()
                    },
                )
            } else if over_app.as_ref() == Some(&shown.app) {
                // An icon re-entry is delivered as AppHover/PointerEnterIcon;
                // a bare recheck never revives a closing preview by itself.
                keep(shown, false)
            } else if let Some(other) = over_app {
                let previous = snapshot_with_pointer(shown, PreviewPointer::None);
                let swap = super::model::timer(PreviewTimerKind::Swap, now_ms, &other);
                (
                    PreviewState::PendingSwap {
                        app: other,
                        previous: Box::new(previous),
                        timer: swap.clone(),
                        awaiting_windows: false,
                    },
                    PreviewEffects {
                        changed: true,
                        wake: Some(swap),
                        ..PreviewEffects::default()
                    },
                )
            } else {
                let next = snapshot_with_pointer(shown, PreviewPointer::None);
                keep(&next, next.pointer != shown.pointer)
            }
        }
        PreviewEvent::Windows {
            app: answered,
            windows,
            overflow,
        } if answered == shown.app => {
            let mut next = shown.clone();
            next.windows = prepare_windows(windows, overflow);
            next.scale_percent = settings.size_percent;
            (
                PreviewState::PendingClose {
                    shown: Box::new(next),
                    timer: timer.clone(),
                },
                PreviewEffects {
                    changed: true,
                    actions: vec![super::model::PreviewAction::Relayout {
                        app: shown.app.clone(),
                    }],
                    ..PreviewEffects::default()
                },
            )
        }
        PreviewEvent::WindowClicked { hwnd } => (
            hidden(Some(shown.app.clone())),
            // Activate before Hide: the host verifies the window against its
            // shown cards and ignores actions once the popup is hidden.
            PreviewEffects {
                changed: true,
                actions: vec![
                    super::model::PreviewAction::ActivateWindow { hwnd },
                    hide_action(Some(shown.app.clone())),
                ],
                ..PreviewEffects::default()
            },
        ),
        PreviewEvent::WindowCloseRequested { hwnd } => {
            let mut effects = PreviewEffects::default();
            effects
                .actions
                .push(super::model::PreviewAction::CloseWindow { hwnd });
            (keep(shown, false).0, effects)
        }
        PreviewEvent::WindowMiddleClicked { hwnd } => {
            let mut effects = PreviewEffects::default();
            if settings.middle_click_close {
                effects
                    .actions
                    .push(super::model::PreviewAction::CloseWindow { hwnd });
            }
            (keep(shown, false).0, effects)
        }
        PreviewEvent::Click => (hidden(Some(shown.app.clone())), hidden_hide(&shown.app)),
        PreviewEvent::Dismiss(_) => (hidden(None), hidden_hide(&shown.app)),
        PreviewEvent::HostUnavailable { reason } => (
            hidden(None),
            PreviewEffects {
                changed: true,
                actions: vec![hide_action(Some(shown.app.clone()))],
                notice: Some(reason_or_unavailable(reason)),
                ..PreviewEffects::default()
            },
        ),
        PreviewEvent::ActionFailed { reason } => (
            keep(shown, false).0,
            PreviewEffects {
                changed: true,
                notice: Some(reason),
                ..PreviewEffects::default()
            },
        ),
        _ => keep(shown, false),
    }
}
