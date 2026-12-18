//! Live focus worker bridge for the bar surfaces.
//!
//! `FocusService` runs on its own worker thread; this module starts it once
//! for the live bar set, forwards each worker event into every surface's bar
//! state update closure and turns `FocusLost` into the same transient
//! dismissal as a click outside. Tests drive the bridge with fake channels
//! only: no Win32 focus call or real worker starts here.

use std::sync::mpsc::Receiver;
#[cfg(not(test))]
use std::sync::mpsc::Sender;
#[cfg(not(test))]
use std::sync::{Arc, Mutex};

use openotch_platform::focus::FocusEvent;
#[cfg(not(test))]
use openotch_platform::focus::{FocusCommand, FocusService};
use openotch_shell::taskbar::{self, BarState};

#[cfg(not(test))]
use crate::bar_set::{SurfaceEntry, lock};

/// Apply one focus worker event to one bar state.
///
/// Returns whether visible state changed. A `FocusLost` for this surface's
/// owner dismisses every transient surface without requesting a restore;
/// stale owner ids and informational events change nothing. A worker failure
/// surfaces as an honest notice.
pub(crate) fn apply_focus_event(state: &mut BarState, event: FocusEvent) -> bool {
    match event {
        FocusEvent::FocusLost { owner } if owner == state.overlay_id => {
            taskbar::dismiss_transient(state, taskbar::DismissReason::FocusLost)
        }
        FocusEvent::Failed { owner, reason } if owner == state.overlay_id => {
            if state.notice.as_deref() == Some(reason.as_str()) {
                false
            } else {
                state.notice = Some(reason);
                true
            }
        }
        FocusEvent::FocusLost { .. }
        | FocusEvent::Released { .. }
        | FocusEvent::ForegroundDisplayHint { .. }
        | FocusEvent::Failed { .. } => false,
    }
}

/// Spawn the event pump from the worker channel onto `on_event`.
///
/// Returns false when the pump thread cannot start. The channel and callback
/// are plain values so tests exercise this with fake channels only.
pub(crate) fn spawn_bridge(
    events: Receiver<FocusEvent>,
    on_event: impl Fn(FocusEvent) + Send + 'static,
) -> bool {
    let spawned = std::thread::Builder::new()
        .name(String::from("openotch-bar-focus"))
        .spawn(move || {
            for event in events {
                on_event(event);
            }
        });
    if let Err(error) = spawned {
        eprintln!("openotch: bar focus bridge unavailable: {error}");
        return false;
    }
    true
}

/// Forward one focus event to every open surface's state closure.
#[cfg(not(test))]
fn update_surfaces(surfaces: &Arc<Mutex<Vec<SurfaceEntry>>>, event: FocusEvent) {
    for entry in lock(surfaces).iter() {
        let event = event.clone();
        entry.update_state(Box::new(move |state| {
            apply_focus_event(state, event);
        }));
    }
}

/// Start the live focus worker and its event bridge.
///
/// Every event first reaches the optional extra sink (the HyperSearch overlay
/// host), then updates the bar surfaces. Called only from the live search host
/// startup; tests never invoke this and instead exercise [`spawn_bridge`] and
/// [`apply_focus_event`] with fake channels.
#[cfg(not(test))]
pub(crate) fn start_live(
    surfaces: Arc<Mutex<Vec<SurfaceEntry>>>,
    extra: Option<Arc<dyn Fn(FocusEvent) + Send + Sync>>,
) -> Option<Sender<FocusCommand>> {
    let (command_tx, events) = FocusService::start();
    let sink = Arc::clone(&surfaces);
    let started = spawn_bridge(events, move |event| {
        if let Some(extra) = &extra {
            extra(event.clone());
        }
        update_surfaces(&sink, event);
    });
    if started { Some(command_tx) } else { None }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use openotch_platform::focus::{FocusCommand, OverlayFocusId};
    use openotch_shell::taskbar::flyout::{FlyoutKind, FlyoutState};
    use openotch_shell::taskbar::geometry::Rect;

    use super::*;
    use crate::bar_set::lock;

    fn open_start_state(owner: OverlayFocusId) -> BarState {
        BarState {
            overlay_id: owner,
            flyout: FlyoutState::open(FlyoutKind::Start, Rect::new(0.0, 0.0, 100.0, 40.0)),
            ..BarState::default()
        }
    }

    #[test]
    fn focus_lost_event_dismisses_an_open_start_panel_without_release() {
        let owner = OverlayFocusId(7);
        let (focus_tx, focus_rx) = mpsc::channel::<FocusCommand>();
        let mut state = open_start_state(owner);
        state.set_search_text("note");
        state.focus_tx = Some(focus_tx);
        let shared = Arc::new(Mutex::new(state));
        let (event_tx, event_rx) = mpsc::channel::<FocusEvent>();
        let (done_tx, done_rx) = mpsc::channel::<bool>();
        let sink = Arc::clone(&shared);
        assert!(spawn_bridge(event_rx, move |event| {
            let changed = {
                let mut state = lock(&sink);
                apply_focus_event(&mut state, event)
            };
            let _ = done_tx.send(changed);
        }));
        event_tx
            .send(FocusEvent::FocusLost { owner })
            .expect("focus event queued");
        let changed = done_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("bridge delivered the event");
        assert!(changed, "dismissing Start changed visible state");
        let state = lock(&shared);
        assert!(
            !state.flyout.is_open(),
            "FocusLost closes the open Start panel"
        );
        assert_eq!(state.search_text, "");
        assert_eq!(state.panel_search_edit.text, "");
        assert!(
            focus_rx.try_recv().is_err(),
            "FocusLost never sends Release or any other focus command"
        );
        drop(event_tx);
        assert!(
            done_rx.recv_timeout(Duration::from_secs(2)).is_err(),
            "the bridge ends when the event channel closes"
        );
    }

    #[test]
    fn stale_owner_focus_lost_is_ignored() {
        let mut state = open_start_state(OverlayFocusId(7));
        let changed = apply_focus_event(
            &mut state,
            FocusEvent::FocusLost {
                owner: OverlayFocusId(8),
            },
        );
        assert!(!changed);
        assert!(
            state.flyout.is_open(),
            "another overlay's loss leaves Start open"
        );
    }

    #[test]
    fn duplicate_focus_lost_events_are_idempotent_and_send_no_release() {
        let owner = OverlayFocusId(3);
        let (focus_tx, focus_rx) = mpsc::channel::<FocusCommand>();
        let mut state = open_start_state(owner);
        state.focus_tx = Some(focus_tx);
        assert!(apply_focus_event(
            &mut state,
            FocusEvent::FocusLost { owner }
        ));
        assert!(!apply_focus_event(
            &mut state,
            FocusEvent::FocusLost { owner }
        ));
        assert!(!state.flyout.is_open());
        assert!(focus_rx.try_recv().is_err());
    }

    #[test]
    fn worker_failure_sets_an_honest_notice_once() {
        let owner = OverlayFocusId(4);
        let mut state = BarState {
            overlay_id: owner,
            ..BarState::default()
        };
        let event = FocusEvent::Failed {
            owner,
            reason: String::from("the foreground focus hook could not be installed"),
        };
        assert!(apply_focus_event(&mut state, event.clone()));
        assert_eq!(
            state.notice.as_deref(),
            Some("the foreground focus hook could not be installed")
        );
        assert!(!apply_focus_event(&mut state, event));
    }

    #[test]
    fn released_and_display_hint_events_do_not_touch_visible_state() {
        let owner = OverlayFocusId(5);
        let mut state = open_start_state(owner);
        assert!(!apply_focus_event(
            &mut state,
            FocusEvent::Released {
                owner,
                restored: false,
            }
        ));
        assert!(!apply_focus_event(
            &mut state,
            FocusEvent::ForegroundDisplayHint {
                rect_px: Some((0, 0, 1920, 1080)),
            }
        ));
        assert!(state.flyout.is_open());
    }
}
