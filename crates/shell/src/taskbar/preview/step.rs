//! Pure event step: hidden, dwell and settings transitions.

use openotch_platform::taskbar::AppId;

use super::helpers::hidden_hide;
use super::model::{
    PreviewEffects, PreviewEvent, PreviewSettings, PreviewState, PreviewTimer, PreviewTimerKind,
    changed, hidden, reason_or_unavailable, timer,
};

/// The pure one-step transition.
#[must_use]
pub fn step(
    state: &PreviewState,
    event: PreviewEvent,
    settings: PreviewSettings,
    now_ms: u64,
) -> (PreviewState, PreviewEffects) {
    let settings = settings.normalized();
    if !settings.enabled {
        return hide_disabled(state);
    }
    if matches!(event, PreviewEvent::SettingsChanged) {
        return scale_changed(state, settings);
    }
    match state {
        PreviewState::Hidden { suppressed_app } => {
            hidden_step(suppressed_app.as_ref(), event, now_ms)
        }
        PreviewState::PendingDwell {
            app,
            timer,
            awaiting_windows,
        } => dwell_step(app, timer, *awaiting_windows, event, settings, now_ms),
        PreviewState::Shown {
            app,
            windows,
            pointer,
            hover_target,
            scale_percent,
        } => super::shown::shown_step(
            app,
            windows,
            *pointer,
            hover_target.as_ref(),
            *scale_percent,
            event,
            settings,
            now_ms,
        ),
        PreviewState::PendingSwap {
            app,
            previous,
            timer,
            awaiting_windows,
        } => super::pending::swap_step(
            app,
            previous,
            timer,
            *awaiting_windows,
            event,
            settings,
            now_ms,
        ),
        PreviewState::PendingClose { shown, timer } => {
            super::pending::close_step(shown, timer, event, settings, now_ms)
        }
    }
}

fn hide_disabled(state: &PreviewState) -> (PreviewState, PreviewEffects) {
    match state {
        PreviewState::Hidden { .. } => (state.clone(), PreviewEffects::default()),
        PreviewState::PendingDwell { .. } => (hidden(None), changed()),
        PreviewState::Shown { app, .. } => (hidden(None), hidden_hide(app)),
        PreviewState::PendingClose { shown, .. } => (hidden(None), hidden_hide(&shown.app)),
        PreviewState::PendingSwap {
            previous,
            awaiting_windows,
            ..
        } => {
            let mut effects = PreviewEffects {
                changed: true,
                ..PreviewEffects::default()
            };
            if !awaiting_windows {
                effects
                    .actions
                    .push(super::model::hide_action(Some(previous.app.clone())));
            }
            (hidden(None), effects)
        }
    }
}

fn scale_changed(
    state: &PreviewState,
    settings: PreviewSettings,
) -> (PreviewState, PreviewEffects) {
    let scale = settings.size_percent;
    match state {
        PreviewState::Hidden { .. } | PreviewState::PendingDwell { .. } => {
            (state.clone(), PreviewEffects::default())
        }
        PreviewState::Shown {
            app,
            windows,
            pointer,
            hover_target,
            scale_percent,
        } => {
            if *scale_percent == scale {
                return (state.clone(), PreviewEffects::default());
            }
            (
                PreviewState::Shown {
                    app: app.clone(),
                    windows: windows.clone(),
                    pointer: *pointer,
                    hover_target: hover_target.clone(),
                    scale_percent: scale,
                },
                relayout_effect(app),
            )
        }
        PreviewState::PendingClose { shown, timer } => {
            if shown.scale_percent == scale {
                return (state.clone(), PreviewEffects::default());
            }
            let mut next = (**shown).clone();
            next.scale_percent = scale;
            let app = next.app.clone();
            (
                PreviewState::PendingClose {
                    shown: Box::new(next),
                    timer: timer.clone(),
                },
                relayout_effect(&app),
            )
        }
        PreviewState::PendingSwap {
            app,
            previous,
            timer,
            awaiting_windows,
        } => {
            if previous.scale_percent == scale {
                return (state.clone(), PreviewEffects::default());
            }
            let mut prev = (**previous).clone();
            prev.scale_percent = scale;
            let actions = if *awaiting_windows {
                Vec::new()
            } else {
                vec![super::model::PreviewAction::Relayout {
                    app: prev.app.clone(),
                }]
            };
            let changed_flag = !actions.is_empty();
            (
                PreviewState::PendingSwap {
                    app: app.clone(),
                    previous: Box::new(prev),
                    timer: timer.clone(),
                    awaiting_windows: *awaiting_windows,
                },
                PreviewEffects {
                    changed: changed_flag,
                    actions,
                    ..PreviewEffects::default()
                },
            )
        }
    }
}

fn relayout_effect(app: &AppId) -> PreviewEffects {
    PreviewEffects {
        changed: true,
        actions: vec![super::model::PreviewAction::Relayout { app: app.clone() }],
        ..PreviewEffects::default()
    }
}

fn hidden_step(
    suppressed: Option<&AppId>,
    event: PreviewEvent,
    now_ms: u64,
) -> (PreviewState, PreviewEffects) {
    match event {
        PreviewEvent::PointerEnterIcon { app } | PreviewEvent::AppHover(Some(app)) => {
            if suppressed == Some(&app) {
                return (hidden(Some(app)), PreviewEffects::default());
            }
            let timer = timer(PreviewTimerKind::Dwell, now_ms, &app);
            (
                PreviewState::PendingDwell {
                    app,
                    timer: timer.clone(),
                    awaiting_windows: false,
                },
                PreviewEffects {
                    changed: true,
                    wake: Some(timer),
                    ..PreviewEffects::default()
                },
            )
        }
        PreviewEvent::PointerLeaveIcon { app } => {
            if suppressed == Some(&app) {
                (hidden(None), changed())
            } else {
                (hidden(suppressed.cloned()), PreviewEffects::default())
            }
        }
        PreviewEvent::AppHover(None) => {
            let flag = suppressed.is_some();
            (
                hidden(None),
                PreviewEffects {
                    changed: flag,
                    ..PreviewEffects::default()
                },
            )
        }
        PreviewEvent::Dismiss(_) => {
            let flag = suppressed.is_some();
            (
                hidden(None),
                PreviewEffects {
                    changed: flag,
                    ..PreviewEffects::default()
                },
            )
        }
        PreviewEvent::ActionFailed { reason } => (
            hidden(suppressed.cloned()),
            PreviewEffects {
                changed: true,
                notice: Some(reason),
                ..PreviewEffects::default()
            },
        ),
        PreviewEvent::HostUnavailable { reason } => (
            hidden(None),
            PreviewEffects {
                changed: true,
                notice: Some(reason_or_unavailable(reason)),
                ..PreviewEffects::default()
            },
        ),
        _ => (hidden(suppressed.cloned()), PreviewEffects::default()),
    }
}

fn dwell_step(
    app: &AppId,
    timer: &PreviewTimer,
    awaiting: bool,
    event: PreviewEvent,
    settings: PreviewSettings,
    now_ms: u64,
) -> (PreviewState, PreviewEffects) {
    let keep = |awaiting: bool| {
        (
            PreviewState::PendingDwell {
                app: app.clone(),
                timer: timer.clone(),
                awaiting_windows: awaiting,
            },
            PreviewEffects::default(),
        )
    };
    match event {
        PreviewEvent::PointerEnterIcon { app: entered } | PreviewEvent::AppHover(Some(entered)) => {
            if &entered == app {
                return keep(awaiting);
            }
            let next_timer = super::model::timer(PreviewTimerKind::Dwell, now_ms, &entered);
            (
                PreviewState::PendingDwell {
                    app: entered,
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
        PreviewEvent::PointerLeaveIcon { app: left } if &left == app => (hidden(None), changed()),
        PreviewEvent::AppHover(None) | PreviewEvent::Dismiss(_) => (hidden(None), changed()),
        PreviewEvent::Click => (hidden(Some(app.clone())), changed()),
        PreviewEvent::HostUnavailable { reason } => (
            hidden(None),
            PreviewEffects {
                changed: true,
                notice: Some(reason_or_unavailable(reason)),
                ..PreviewEffects::default()
            },
        ),
        PreviewEvent::ActionFailed { reason } => (
            keep(awaiting).0,
            PreviewEffects {
                changed: true,
                notice: Some(reason),
                ..PreviewEffects::default()
            },
        ),
        PreviewEvent::TimerElapsed { token }
            if token == timer.token && !awaiting && now_ms >= timer.deadline_ms() =>
        {
            (
                PreviewState::PendingDwell {
                    app: app.clone(),
                    timer: timer.clone(),
                    awaiting_windows: true,
                },
                PreviewEffects {
                    changed: true,
                    actions: vec![super::model::PreviewAction::QueryWindows { app: app.clone() }],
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
                windows: super::model::prepare_windows(windows, overflow),
                pointer: super::model::PreviewPointer::Icon,
                hover_target: Some(app.clone()),
                scale_percent: settings.size_percent,
            },
            PreviewEffects {
                changed: true,
                actions: vec![super::model::PreviewAction::Show { app: app.clone() }],
                ..PreviewEffects::default()
            },
        ),
        _ => keep(awaiting),
    }
}
