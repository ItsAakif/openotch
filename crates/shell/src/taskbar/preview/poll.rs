//! Preview polling, effect execution, host dispatch and BarState integration.
//!
//! The pure state machine emits typed actions; this module resolves the
//! presentation, sends the native host commands (Show before the overlay shows,
//! Move before it re-lays out, overlay Hide before host Hide), queues pumped
//! host events for the next poll and arms at most one one-shot wake while a
//! timer is active. No live window or host thread is created here.

use std::sync::mpsc::TrySendError;

use openotch_platform::preview::PreviewCommand;
use openotch_platform::taskbar::AppId;
use openotch_ui::rune::Tx;

use super::super::BarState;
use super::model::{
    PreviewAction, PreviewDismiss, PreviewEffects, PreviewEvent, PreviewSettings, PreviewState,
    hidden,
};
use super::present::{PreviewPresentation, presentation_for};
use super::step::step;

/// Most host or overlay events queued for one poll before the oldest is dropped.
pub const MAX_PREVIEW_INBOX: usize = 32;

/// Rune preview overlay controller hook implemented by the live host.
pub trait PreviewOverlayController: Send + Sync {
    /// Show the overlay after the native host accepted `Show(spec)`.
    fn show(&self, presentation: &PreviewPresentation);
    /// Move or re-layout the visible overlay after the host accepted `Move(spec)`.
    fn relayout(&self, presentation: &PreviewPresentation);
    /// Hide the overlay; the host Hide follows.
    fn hide(&self);
    /// Close and release the overlay window, used on app exit.
    fn close(&self) {
        self.hide();
    }
}

/// Queue one host or overlay event for the next preview poll (bounded).
pub fn push_preview_event(state: &mut BarState, event: PreviewEvent) {
    if state.preview_inbox.len() >= MAX_PREVIEW_INBOX {
        // Drop the oldest event so the queue never grows past its bound.
        let _ = state.preview_inbox.pop_front();
    }
    state.preview_inbox.push_back(event);
}

/// Apply one event to the bar's preview state and run its effects.
pub fn apply_preview_event(state: &mut BarState, event: PreviewEvent, now_ms: u64) -> bool {
    let (next, effects) = step(&state.preview_state, event, state.preview_settings, now_ms);
    state.preview_state = next;
    apply_effects(state, effects)
}

/// Apply effects: host commands, overlay hooks and any notice.
pub fn apply_effects(state: &mut BarState, effects: PreviewEffects) -> bool {
    let mut changed = effects.changed;
    if let Some(notice) = effects.notice
        && state.notice.as_deref() != Some(notice.as_str())
    {
        state.notice = Some(notice);
        changed = true;
    }
    for action in effects.actions {
        match action {
            PreviewAction::QueryWindows { app } => {
                let (flag, _) = dispatch_host(state, PreviewCommand::QueryWindows { app });
                changed |= flag;
            }
            PreviewAction::Show { app } => {
                changed |= show_presentation(state, &app);
            }
            PreviewAction::Relayout { app } => {
                changed |= relayout_presentation(state, &app);
            }
            PreviewAction::Hide { .. } => {
                if let Some(controller) = &state.preview_overlay {
                    controller.hide();
                }
                let (flag, _) = dispatch_host(state, PreviewCommand::Hide);
                changed |= flag;
            }
            PreviewAction::CloseWindow { hwnd } => {
                let (flag, _) = dispatch_host(state, PreviewCommand::CloseWindow { hwnd });
                changed |= flag;
            }
            PreviewAction::ActivateWindow { hwnd } => {
                let (flag, _) = dispatch_host(state, PreviewCommand::ActivateWindow { hwnd });
                changed |= flag;
            }
        }
    }
    changed
}

/// Resolve the presentation, send host Show, then show the Rune overlay.
fn show_presentation(state: &mut BarState, app: &AppId) -> bool {
    let Some(presentation) = presentation_for(state) else {
        return false;
    };
    if &presentation.app != app {
        return false;
    }
    let overlay = state.preview_overlay.clone();
    let (changed, accepted) = dispatch_host(state, PreviewCommand::Show(presentation.spec.clone()));
    if accepted && let Some(controller) = overlay {
        controller.show(&presentation);
    }
    changed
}

/// Resolve the presentation, send host Move, then re-layout the Rune overlay.
fn relayout_presentation(state: &mut BarState, app: &AppId) -> bool {
    let Some(presentation) = presentation_for(state) else {
        return false;
    };
    if &presentation.app != app {
        return false;
    }
    let overlay = state.preview_overlay.clone();
    let (changed, accepted) = dispatch_host(state, PreviewCommand::Move(presentation.spec.clone()));
    if accepted && let Some(controller) = overlay {
        controller.relayout(&presentation);
    }
    changed
}

/// Send one command to the host; returns (notice changed, accepted or absent).
fn dispatch_host(state: &mut BarState, command: PreviewCommand) -> (bool, bool) {
    let Some(tx) = &state.preview_host_tx else {
        return (false, true);
    };
    match tx.try_send(command) {
        Ok(()) => (false, true),
        Err(TrySendError::Full(_)) | Err(TrySendError::Disconnected(_)) => {
            let notice = String::from("The preview host is unavailable");
            (set_notice_once(state, notice), false)
        }
    }
}

fn set_notice_once(state: &mut BarState, notice: String) -> bool {
    if state.notice.as_deref() == Some(notice.as_str()) {
        false
    } else {
        state.notice = Some(notice);
        true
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
    state.preview_hover = None;
    state.preview_hover_app = None;
    state.preview_deferred_peek = false;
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

/// Poll preview host events, one-shot timers and hidden-bar dismissal.
///
/// Arms at most one `wake_at` while a timer is active and arms none while
/// hidden/closed, so idle frames stay at zero. A queued host/overlay event is
/// applied with this poll's clock so timers stay on one clock.
pub fn poll_preview(state: &mut BarState, t: f64, tx: &mut Tx) -> bool {
    let now_ms = clock_ms(t);
    let mut changed = false;
    let queued = std::mem::take(&mut state.preview_inbox);
    for event in queued {
        // The host recheck cannot see bar icons, so the live view hover is
        // authoritative while the pointer rests on a target.
        let event = match event {
            PreviewEvent::PointerRecheck {
                over_app,
                over_popup,
            } => PreviewEvent::PointerRecheck {
                over_app: state.preview_hover_app.clone().or(over_app),
                over_popup,
            },
            other => other,
        };
        changed |= apply_preview_event(state, event, now_ms);
    }
    if let Some(cause) = state.preview_dismiss_cause()
        && !matches!(state.preview_state, PreviewState::Hidden { .. })
    {
        changed |= apply_preview_event(state, PreviewEvent::Dismiss(cause), now_ms);
        state.preview_hover = None;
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
    if state.preview_deferred_peek {
        if state.auto_hide
            && state.visibility == super::super::State::Shown
            && !state.preview_state.is_visible()
        {
            state.visibility = super::super::State::Peek;
            state.preview_deferred_peek = false;
            state.hovered = None;
            state.pointer_x = None;
            changed = true;
        } else if state.visibility != super::super::State::Shown || !state.auto_hide {
            state.preview_deferred_peek = false;
        }
    }
    if let Some(timer) = state.preview_state.active_timer() {
        let due = timer.deadline_ms() as f64 / 1000.0;
        tx.wake_at(due);
    }
    changed
}

pub(super) fn clock_ms(t: f64) -> u64 {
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
        if self.fullscreen {
            return Some(PreviewDismiss::Fullscreen);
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
