//! Pure transitions while the preview popup is shown.

use openotch_platform::taskbar::AppId;

use super::helpers::{
    close_or_stay, hidden_hide, shown_state, snapshot, snapshot_with_pointer, start_swap,
};
use super::model::{
    PreviewEffects, PreviewEvent, PreviewPointer, PreviewSettings, PreviewState, PreviewTimerKind,
    PreviewWindows, hidden, hide_action, prepare_windows, reason_or_unavailable, timer,
};

#[expect(
    clippy::too_many_arguments,
    reason = "pure transition receives the shown state fields, event, settings and clock"
)]
pub(super) fn shown_step(
    app: &AppId,
    windows: &PreviewWindows,
    pointer: PreviewPointer,
    hover_target: Option<&AppId>,
    scale_percent: u8,
    event: PreviewEvent,
    settings: PreviewSettings,
    now_ms: u64,
) -> (PreviewState, PreviewEffects) {
    let snap = snapshot(app, windows, pointer, hover_target, scale_percent);
    let keep = || (snap.clone().into_shown(), PreviewEffects::default());
    match event {
        PreviewEvent::PointerEnterIcon { app: entered } | PreviewEvent::AppHover(Some(entered)) => {
            if &entered == app {
                let next_pointer = pointer.with_icon(true);
                return shown_state(
                    app,
                    windows,
                    next_pointer,
                    Some(app),
                    scale_percent,
                    next_pointer != pointer || hover_target != Some(app),
                );
            }
            start_swap(app, windows, pointer, scale_percent, entered, now_ms)
        }
        PreviewEvent::PointerLeaveIcon { app: left } => {
            if &left != app && hover_target != Some(&left) {
                return keep();
            }
            close_or_stay(&snap, pointer.with_icon(false), now_ms)
        }
        PreviewEvent::AppHover(None) => close_or_stay(&snap, pointer.with_icon(false), now_ms),
        PreviewEvent::PointerEnterOverlay => {
            let next = pointer.with_overlay(true);
            shown_state(
                app,
                windows,
                next,
                hover_target,
                scale_percent,
                next != pointer,
            )
        }
        PreviewEvent::PointerLeaveOverlay => {
            let next = pointer.with_overlay(false);
            if next.has_icon() {
                shown_state(
                    app,
                    windows,
                    next,
                    hover_target,
                    scale_percent,
                    next != pointer,
                )
            } else {
                close_or_stay(&snap, next, now_ms)
            }
        }
        PreviewEvent::PointerRecheck {
            over_app,
            over_popup,
        } => {
            if let Some(target) = over_app {
                if &target != app {
                    let prev_pointer = pointer.with_icon(false).with_overlay(over_popup);
                    let mut prev = snapshot_with_pointer(&snap, prev_pointer);
                    prev.hover_target = None;
                    let timer = timer(PreviewTimerKind::Swap, now_ms, &target);
                    return (
                        PreviewState::PendingSwap {
                            app: target,
                            previous: Box::new(prev),
                            timer: timer.clone(),
                            awaiting_windows: false,
                        },
                        PreviewEffects {
                            changed: true,
                            wake: Some(timer),
                            ..PreviewEffects::default()
                        },
                    );
                }
                let next = PreviewPointer::Icon.with_overlay(over_popup);
                shown_state(
                    app,
                    windows,
                    next,
                    Some(app),
                    scale_percent,
                    next != pointer,
                )
            } else if over_popup {
                shown_state(
                    app,
                    windows,
                    PreviewPointer::Overlay,
                    None,
                    scale_percent,
                    pointer != PreviewPointer::Overlay,
                )
            } else {
                close_or_stay(&snap, PreviewPointer::None, now_ms)
            }
        }
        PreviewEvent::Click => (hidden(Some(app.clone())), hidden_hide(app)),
        PreviewEvent::Windows {
            app: answered,
            windows: new_windows,
            overflow,
        } if &answered == app => (
            PreviewState::Shown {
                app: app.clone(),
                windows: prepare_windows(new_windows, overflow),
                pointer,
                hover_target: hover_target.cloned(),
                scale_percent: settings.size_percent,
            },
            PreviewEffects {
                changed: true,
                actions: vec![super::model::PreviewAction::Relayout { app: app.clone() }],
                ..PreviewEffects::default()
            },
        ),
        PreviewEvent::WindowClicked { hwnd } => (
            hidden(Some(app.clone())),
            // Activate before Hide: the host verifies the window against its
            // shown cards and ignores actions once the popup is hidden.
            PreviewEffects {
                changed: true,
                actions: vec![
                    super::model::PreviewAction::ActivateWindow { hwnd },
                    hide_action(Some(app.clone())),
                ],
                ..PreviewEffects::default()
            },
        ),
        PreviewEvent::WindowCloseRequested { hwnd } => {
            let mut effects = PreviewEffects::default();
            effects
                .actions
                .push(super::model::PreviewAction::CloseWindow { hwnd });
            (snap.clone().into_shown(), effects)
        }
        PreviewEvent::WindowMiddleClicked { hwnd } => {
            let mut effects = PreviewEffects::default();
            if settings.middle_click_close {
                effects
                    .actions
                    .push(super::model::PreviewAction::CloseWindow { hwnd });
            }
            (snap.clone().into_shown(), effects)
        }
        PreviewEvent::ActionFailed { reason } => (
            snap.clone().into_shown(),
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
                actions: vec![hide_action(Some(app.clone()))],
                notice: Some(reason_or_unavailable(reason)),
                ..PreviewEffects::default()
            },
        ),
        PreviewEvent::Dismiss(_) => (hidden(None), hidden_hide(app)),
        _ => keep(),
    }
}
