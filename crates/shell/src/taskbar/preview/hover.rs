//! Hover-target recording and bar auto-hide bridging for previews.

use openotch_platform::taskbar::AppId;

use super::super::BarState;
use super::super::geometry::Rect;
use super::model::PreviewEvent;
use super::poll::apply_preview_event;
use super::present::PreviewHoverTarget;

/// Feed one hovered app icon into the pure preview state.
///
/// `target` is the bar-window-local rectangle of the hovered app target and
/// `running` gates previews: pinned-but-closed apps only clear any hover.
/// Returns whether visible state changed.
pub fn hover_app(
    state: &mut BarState,
    app: &AppId,
    target: Rect,
    running: bool,
    now_ms: u64,
) -> bool {
    if !running {
        return leave_app(state, app, now_ms);
    }
    let next = PreviewHoverTarget {
        app: app.clone(),
        rect: target,
    };
    let moved = state.preview_hover.as_ref() != Some(&next);
    state.preview_hover = Some(next);
    state.preview_hover_app = Some(app.clone());
    let changed = apply_preview_event(state, PreviewEvent::AppHover(Some(app.clone())), now_ms);
    changed || moved
}

/// Leave one app target; a stale leave after another target took the hover is ignored.
pub fn leave_app(state: &mut BarState, app: &AppId, now_ms: u64) -> bool {
    if state
        .preview_hover
        .as_ref()
        .is_some_and(|hover| hover.app != *app)
    {
        return false;
    }
    state.preview_hover_app = None;
    apply_preview_event(state, PreviewEvent::AppHover(None), now_ms)
}

/// The pointer left the app strip or hover surface entirely.
pub fn leave_all(state: &mut BarState, now_ms: u64) -> bool {
    state.preview_hover_app = None;
    apply_preview_event(state, PreviewEvent::AppHover(None), now_ms)
}

/// A click on an app target suppresses reopening until the pointer leaves it.
pub fn click_app(state: &mut BarState) -> bool {
    apply_preview_event(state, PreviewEvent::Click, 0)
}

/// Apply one bar-body hover change; auto-hide waits for an open preview or
/// flyout to close.
///
/// Leaving the bar body always clears the live hover target and feeds
/// `AppHover(None)`: a visible preview enters its 300 ms close grace (an
/// overlay entry inside that grace revives it) so a stale bar-hover record can
/// never keep a preview alive after the pointer is gone. While a preview is
/// visible or a flyout is open the bar body never slides to peek; once both
/// close the next poll slides the bar to peek if the pointer never returned.
pub fn bar_hover_change(state: &mut BarState, inside: bool, now_ms: u64) -> bool {
    use super::super::state::{Event, State, step as visibility_step};
    if inside {
        state.preview_deferred_peek = false;
        state.flyout_deferred_peek = false;
    } else {
        state.preview_hover_app = None;
        state.hovered = None;
        state.pointer_x = None;
        let mut changed = apply_preview_event(state, PreviewEvent::AppHover(None), now_ms);
        let flyout_open = state.flyout.is_open();
        if state.preview_state.is_visible() || flyout_open {
            if state.auto_hide && state.visibility == State::Shown {
                if flyout_open {
                    state.preview_deferred_peek = false;
                    state.flyout_deferred_peek = true;
                } else {
                    state.preview_deferred_peek = true;
                }
            }
            return changed;
        }
        state.flyout_deferred_peek = false;
        let (next, effects) =
            visibility_step(state.visibility, Event::Hover(false), state.auto_hide);
        if effects.changed {
            state.visibility = next;
            changed = true;
        }
        return changed;
    }
    let (next, effects) = visibility_step(state.visibility, Event::Hover(true), state.auto_hide);
    if effects.changed {
        state.visibility = next;
        state.hovered = None;
        state.pointer_x = None;
        return true;
    }
    false
}

/// Convert one Rune handler clock in seconds to preview milliseconds.
#[must_use]
pub fn now_ms(clock_secs: f64) -> u64 {
    super::poll::clock_ms(clock_secs)
}
