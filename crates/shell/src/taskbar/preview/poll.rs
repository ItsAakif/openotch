//! Preview polling, effect execution and BarState integration.
//!
//! The live app installs a real overlay controller and host channel in R12c;
//! this stage only provides the placeholder trait, a bounded command channel
//! and one-shot poll/wake wiring. No live window or host is created here.

use std::sync::mpsc::TrySendError;

use openotch_platform::preview::PreviewCommand;
use openotch_platform::taskbar::AppId;
use openotch_ui::rune::Tx;

use super::super::BarState;
use super::model::{
    PreviewAction, PreviewDismiss, PreviewEffects, PreviewEvent, PreviewSettings, PreviewState,
    PreviewWindows, hidden,
};
use super::step::step;

/// Placeholder Rune preview overlay controller hook for R12c.
pub trait PreviewOverlayController: Send + Sync {
    /// Show or update the overlay for `app` with its windows and settings.
    fn show(&self, app: &AppId, windows: &PreviewWindows, settings: PreviewSettings);
    /// Re-layout the visible overlay after windows or scale changed.
    fn relayout(&self, app: &AppId, windows: &PreviewWindows, settings: PreviewSettings);
    /// Hide the overlay; the host Hide follows.
    fn hide(&self);
}

/// Apply one event to the bar's preview state and run its effects.
pub fn apply_preview_event(state: &mut BarState, event: PreviewEvent, now_ms: u64) -> bool {
    let (next, effects) = step(&state.preview_state, event, state.preview_settings, now_ms);
    state.preview_state = next;
    apply_effects(state, effects)
}

/// Apply effects: host commands through the placeholder channel and overlay
/// hooks, plus any notice. No production host is created here.
pub fn apply_effects(state: &mut BarState, effects: PreviewEffects) -> bool {
    let mut changed = effects.changed;
    if let Some(notice) = effects.notice
        && state.notice.as_deref() != Some(notice.as_str())
    {
        state.notice = Some(notice);
        changed = true;
    }
    let overlay = state.preview_overlay.clone();
    for action in effects.actions {
        match action {
            PreviewAction::QueryWindows { app } => {
                changed |= send_host(state, PreviewCommand::QueryWindows { app });
            }
            PreviewAction::Show { app } => {
                if let Some(controller) = &overlay {
                    let windows = state.preview_state.displayed_windows();
                    if let Some(windows) = windows {
                        controller.show(&app, windows, state.preview_settings);
                    }
                }
            }
            PreviewAction::Relayout { app } => {
                if let Some(controller) = &overlay {
                    let windows = state.preview_state.displayed_windows();
                    if let Some(windows) = windows {
                        controller.relayout(&app, windows, state.preview_settings);
                    }
                }
            }
            PreviewAction::Hide { .. } => {
                if let Some(controller) = &overlay {
                    controller.hide();
                }
                changed |= send_host(state, PreviewCommand::Hide);
            }
            PreviewAction::CloseWindow { hwnd } => {
                changed |= send_host(state, PreviewCommand::CloseWindow { hwnd });
            }
            PreviewAction::ActivateWindow { hwnd } => {
                changed |= send_host(state, PreviewCommand::ActivateWindow { hwnd });
            }
        }
    }
    changed
}

fn send_host(state: &mut BarState, command: PreviewCommand) -> bool {
    let Some(tx) = &state.preview_host_tx else {
        return false;
    };
    match tx.try_send(command) {
        Ok(()) => false,
        Err(TrySendError::Full(_)) | Err(TrySendError::Disconnected(_)) => {
            let notice = String::from("The preview host is unavailable");
            if state.notice.as_deref() == Some(notice.as_str()) {
                false
            } else {
                state.notice = Some(notice);
                true
            }
        }
    }
}

/// Handle a settings change immediately: disable hides, scale re-layouts.
pub fn apply_settings(state: &mut BarState, settings: PreviewSettings, now_ms: u64) -> bool {
    state.preview_settings = settings.normalized();
    apply_preview_event(state, PreviewEvent::SettingsChanged, now_ms)
}

/// Reset the preview when the bar hides or turns off.
pub fn clear_preview(state: &mut BarState) -> bool {
    let was_visible = state.preview_state.is_visible();
    match &mut state.preview_state {
        PreviewState::Hidden { suppressed_app } => {
            return suppressed_app.take().is_some();
        }
        _ => {
            state.preview_state = hidden(None);
        }
    }
    if was_visible {
        apply_effects(
            state,
            PreviewEffects {
                changed: true,
                actions: vec![PreviewAction::Hide { app: None }],
                ..PreviewEffects::default()
            },
        )
    } else {
        true
    }
}

/// Poll the preview one-shot timer and hidden-bar dismissal.
///
/// Arms at most one `wake_at` while a timer is active and arms none while
/// hidden/closed, so idle frames stay at zero.
pub fn poll_preview(state: &mut BarState, t: f64, tx: &mut Tx) -> bool {
    let now_ms = clock_ms(t);
    let mut changed = false;
    if let Some(cause) = state.preview_dismiss_cause()
        && !matches!(state.preview_state, PreviewState::Hidden { .. })
    {
        changed |= apply_preview_event(state, PreviewEvent::Dismiss(cause), now_ms);
    }
    if let Some(timer) = state.preview_state.active_timer().cloned()
        && now_ms >= timer.deadline_ms()
    {
        changed |= apply_preview_event(
            state,
            PreviewEvent::TimerElapsed {
                token: timer.token.clone(),
            },
            now_ms,
        );
    }
    if let Some(timer) = state.preview_state.active_timer() {
        let due = timer.deadline_ms() as f64 / 1000.0;
        tx.wake_at(due);
    }
    changed
}

fn clock_ms(t: f64) -> u64 {
    if !t.is_finite() || t <= 0.0 {
        0
    } else {
        (t * 1000.0).floor() as u64
    }
}

impl BarState {
    fn preview_dismiss_cause(&self) -> Option<PreviewDismiss> {
        if !self.visible() {
            return Some(PreviewDismiss::BarHidden);
        }
        if !self.preview_settings.enabled {
            return Some(PreviewDismiss::Disabled);
        }
        if self.flyout.is_open() {
            return Some(PreviewDismiss::Flyout);
        }
        if self.menu.is_some() {
            return Some(PreviewDismiss::Menu);
        }
        if !matches!(self.power_menu, super::super::PowerMenuState::Closed) {
            return Some(PreviewDismiss::PowerMenu);
        }
        if !matches!(self.account_menu, super::super::AccountMenuState::Closed) {
            return Some(PreviewDismiss::AccountMenu);
        }
        None
    }
}
