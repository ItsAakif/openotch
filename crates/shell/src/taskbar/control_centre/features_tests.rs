//! Unit tests for the Quick Settings feature table and optimistic radio state.

use std::sync::mpsc;

use openotch_platform::radios::{RadioCommand, RadioSnapshot};
use openotch_ui::rune::Tx;

use super::super::model::BarTray;
use super::super::{BarState, ShellAction};
use super::features::{
    FeatureTileState, QuickFeature, RADIO_PENDING_SECS, RadioKind, RadioPending, RadioPendingEvent,
    RadioTarget, apply_radio_snapshot, feature_state, poll_radio_pending, press_airplane,
    press_feature, step_radio_pending, toggle_radio,
};

fn tile(state: &BarState, feature: QuickFeature) -> FeatureTileState {
    feature_state(state, feature)
}

#[test]
fn pending_step_holds_for_four_seconds_and_confirms_on_matching_snapshot() {
    let target = RadioTarget {
        kind: RadioKind::Wifi,
        on: true,
    };
    let (pending, effects) =
        step_radio_pending(None, RadioPendingEvent::Begin { target, now: 10.0 });
    let pending = pending.expect("begin holds a pending target");
    assert_eq!(pending.target, target);
    assert_eq!(pending.deadline, 10.0 + RADIO_PENDING_SECS);
    assert_eq!(pending.deadline, 14.0);
    assert_eq!(effects.wake_at, Some(14.0));
    assert!(effects.notice.is_none());

    let (next, effects) = step_radio_pending(
        Some(pending),
        RadioPendingEvent::Snapshot {
            wifi: Some(true),
            bluetooth: None,
            reason: None,
        },
    );
    assert_eq!(next, None, "a matching snapshot confirms and clears");
    assert_eq!(effects.wake_at, None);
    assert!(effects.notice.is_none());
}

#[test]
fn pending_step_rolls_back_on_disagreeing_snapshot_with_reason_or_honest_copy() {
    let target = RadioTarget {
        kind: RadioKind::Wifi,
        on: true,
    };
    let (pending, _) = step_radio_pending(None, RadioPendingEvent::Begin { target, now: 0.0 });

    let (next, effects) = step_radio_pending(
        pending,
        RadioPendingEvent::Snapshot {
            wifi: Some(false),
            bluetooth: None,
            reason: Some(String::from("Access denied by Windows")),
        },
    );
    assert_eq!(next, None);
    assert_eq!(effects.notice.as_deref(), Some("Access denied by Windows"));

    let (next, effects) = step_radio_pending(
        pending,
        RadioPendingEvent::Snapshot {
            wifi: Some(false),
            bluetooth: None,
            reason: None,
        },
    );
    assert_eq!(next, None);
    assert_eq!(effects.notice.as_deref(), Some("Wi-Fi stayed off"));

    let (next, effects) = step_radio_pending(
        pending,
        RadioPendingEvent::Snapshot {
            wifi: None,
            bluetooth: None,
            reason: None,
        },
    );
    assert_eq!(next, None);
    assert_eq!(
        effects.notice.as_deref(),
        Some("Wi-Fi radio is unavailable")
    );
}

#[test]
fn pending_timeout_rolls_back_and_inert_events_arm_no_wake() {
    let target = RadioTarget {
        kind: RadioKind::Bluetooth,
        on: false,
    };
    let (pending, _) = step_radio_pending(None, RadioPendingEvent::Begin { target, now: 2.0 });
    let (next, effects) = step_radio_pending(pending, RadioPendingEvent::Timeout);
    assert_eq!(next, None);
    assert_eq!(effects.wake_at, None);
    assert_eq!(
        effects.notice.as_deref(),
        Some("Bluetooth did not respond. Check Windows radio access.")
    );

    let (next, effects) = step_radio_pending(None, RadioPendingEvent::Timeout);
    assert_eq!(next, None);
    assert_eq!(effects.wake_at, None);
    assert!(effects.notice.is_none());
    let (next, effects) = step_radio_pending(
        None,
        RadioPendingEvent::Snapshot {
            wifi: Some(true),
            bluetooth: Some(true),
            reason: None,
        },
    );
    assert_eq!(next, None);
    assert_eq!(effects.wake_at, None);
    assert!(effects.notice.is_none());
}

#[test]
fn poll_rolls_back_once_at_the_deadline_and_then_never_wakes_again() {
    let mut state = BarState::default();
    state.tray.radios.wifi = Some(true);
    state.radio_pending = Some(RadioPending {
        target: RadioTarget {
            kind: RadioKind::Wifi,
            on: false,
        },
        deadline: 4.0,
    });
    let mut tx = Tx::default();
    assert!(!poll_radio_pending(&mut state, 0.0));
    assert!(!poll_radio_pending(&mut state, 3.999));
    assert_eq!(
        state.radio_pending.map(|pending| pending.target.on),
        Some(false),
        "the optimistic target is held until the deadline"
    );
    assert!(poll_radio_pending(&mut state, 4.0));
    assert_eq!(state.radio_pending, None);
    assert_eq!(
        state.tray.radios.wifi,
        Some(true),
        "rolled back to snapshot"
    );
    assert_eq!(
        state.notice.as_deref(),
        Some("Wi-Fi did not respond. Check Windows radio access.")
    );
    for at in [4.0, 5.0, 60.0, 3600.0] {
        assert!(
            !poll_radio_pending(&mut state, at),
            "one-shot timer at {at}"
        );
    }
    let _ = &mut tx;
}

#[test]
fn radio_tile_toggle_is_optimistic_and_confirms_or_rolls_back() {
    let mut state = BarState::default();
    state.tray.radios.wifi = Some(false);
    state.tray.wifi = BarTray::fixture_wifi();
    let (radio_tx, radio_rx) = mpsc::channel();
    state.tray.radios_tx = Some(radio_tx);
    let mut tx = Tx::default();

    toggle_radio(&mut state, RadioKind::Wifi, &mut tx);
    assert_eq!(
        radio_rx.try_recv(),
        Ok(RadioCommand::Set {
            wifi: true,
            on: true
        })
    );
    let pending = state.radio_pending.expect("optimistic target held");
    assert_eq!(pending.target.kind, RadioKind::Wifi);
    assert!(pending.target.on);
    assert_eq!(
        pending.deadline, RADIO_PENDING_SECS,
        "armed for the 4 s window"
    );
    let tile_state = tile(&state, QuickFeature::Wifi);
    assert!(tile_state.on, "tile paints the optimistic on state");
    assert_eq!(
        tile_state.detail, "HomeNet",
        "connected SSID is the tile subtitle"
    );
    assert_eq!(
        tile_state.icon_label, "Wi-Fi radio: turn off",
        "the icon action toggles the optimistic target"
    );

    assert!(apply_radio_snapshot(
        &mut state,
        RadioSnapshot {
            wifi: Some(true),
            bluetooth: None,
            reason: None,
        }
    ));
    assert_eq!(state.radio_pending, None, "matching snapshot confirms");
    assert_eq!(state.notice, None);
    assert!(tile(&state, QuickFeature::Wifi).on);

    // Starting from on to off, an unconfirmed target rolls back on timeout.
    state.tray.radios.wifi = Some(true);
    toggle_radio(&mut state, RadioKind::Wifi, &mut tx);
    assert_eq!(
        radio_rx.try_recv(),
        Ok(RadioCommand::Set {
            wifi: true,
            on: false
        })
    );
    assert!(!tile(&state, QuickFeature::Wifi).on);
    assert_eq!(tile(&state, QuickFeature::Wifi).detail, "Off");
    assert_eq!(
        state.radio_pending.map(|p| p.deadline),
        Some(RADIO_PENDING_SECS)
    );
    assert!(poll_radio_pending(&mut state, RADIO_PENDING_SECS));
    assert_eq!(state.radio_pending, None);
    assert_eq!(state.tray.radios.wifi, Some(true));
    assert!(
        tile(&state, QuickFeature::Wifi).on,
        "timeout rolls the tile back"
    );
    assert!(state.notice.is_some());
}

#[test]
fn radio_toggle_without_worker_never_fakes_pending_state() {
    let mut state = BarState::default();
    state.tray.radios.wifi = Some(true);
    state.tray.wifi = BarTray::fixture_wifi();
    let mut tx = Tx::default();
    toggle_radio(&mut state, RadioKind::Wifi, &mut tx);
    assert_eq!(state.radio_pending, None);
    assert_eq!(
        state.notice.as_deref(),
        Some("Radio control is unavailable in this run")
    );

    let (radio_tx, radio_rx) = mpsc::channel();
    drop(radio_rx);
    state.tray.radios_tx = Some(radio_tx);
    toggle_radio(&mut state, RadioKind::Wifi, &mut tx);
    assert_eq!(state.radio_pending, None);
    assert_eq!(
        state.notice.as_deref(),
        Some("The radio worker has stopped")
    );

    let mut unavailable = BarState::default();
    toggle_radio(&mut unavailable, RadioKind::Bluetooth, &mut tx);
    assert_eq!(unavailable.radio_pending, None);
    assert_eq!(
        unavailable.notice.as_deref(),
        Some("The Bluetooth radio is unavailable in this run")
    );
}

#[test]
fn airplane_sends_one_set_per_known_radio_with_honest_partial_and_none() {
    // Both radios on -> two off commands.
    let mut state = BarState::default();
    state.tray.radios.wifi = Some(true);
    state.tray.radios.bluetooth = Some(true);
    let (tx, rx) = mpsc::channel();
    state.tray.radios_tx = Some(tx);
    let info = tile(&state, QuickFeature::Airplane);
    assert!(info.available && !info.on);
    assert_eq!(info.detail, "Wi-Fi + BT on");
    assert_eq!(info.accessible, "Airplane: turns Wi-Fi and Bluetooth on");
    assert!(press_airplane(&mut state));
    assert_eq!(
        rx.try_recv(),
        Ok(RadioCommand::Set {
            wifi: true,
            on: false
        })
    );
    assert_eq!(
        rx.try_recv(),
        Ok(RadioCommand::Set {
            wifi: false,
            on: false
        })
    );
    assert!(rx.try_recv().is_err());

    // Both radios off -> two on commands and the on tile state.
    let mut state = BarState::default();
    state.tray.radios.wifi = Some(false);
    state.tray.radios.bluetooth = Some(false);
    let (tx, rx) = mpsc::channel();
    state.tray.radios_tx = Some(tx);
    let info = tile(&state, QuickFeature::Airplane);
    assert!(info.on);
    assert_eq!(info.detail, "Wi-Fi + BT off");
    assert!(press_airplane(&mut state));
    assert_eq!(
        rx.try_recv(),
        Ok(RadioCommand::Set {
            wifi: true,
            on: true
        })
    );
    assert_eq!(
        rx.try_recv(),
        Ok(RadioCommand::Set {
            wifi: false,
            on: true
        })
    );
    assert!(rx.try_recv().is_err());

    // One known radio -> one command only (honest partial semantics).
    let mut state = BarState::default();
    state.tray.radios.wifi = Some(true);
    state.tray.radios.bluetooth = None;
    let (tx, rx) = mpsc::channel();
    state.tray.radios_tx = Some(tx);
    assert!(press_airplane(&mut state));
    assert_eq!(
        rx.try_recv(),
        Ok(RadioCommand::Set {
            wifi: true,
            on: false
        })
    );
    assert!(rx.try_recv().is_err());

    // None known -> disabled state and no command.
    let mut state = BarState::default();
    let (tx, rx) = mpsc::channel();
    state.tray.radios_tx = Some(tx);
    let info = tile(&state, QuickFeature::Airplane);
    assert!(!info.available);
    assert!(!info.on);
    assert_eq!(info.detail, "Unavailable");
    assert_eq!(info.accessible, "Airplane: unavailable");
    assert!(!press_airplane(&mut state));
    assert!(rx.try_recv().is_err());
}

#[test]
fn redirect_features_emit_their_typed_shell_actions() {
    let mut state = BarState::default();
    let (tx, rx) = mpsc::channel();
    state.shell_tx = Some(tx);
    for (feature, label, detail, action) in [
        (
            QuickFeature::NightLight,
            "Night light",
            "Settings",
            ShellAction::NightLightSettings,
        ),
        (QuickFeature::Cast, "Cast", "Win+K", ShellAction::Cast),
        (
            QuickFeature::Accessibility,
            "Accessibility",
            "Settings",
            ShellAction::AccessibilitySettings,
        ),
    ] {
        let info = tile(&state, feature);
        assert_eq!(info.title, label);
        assert_eq!(info.detail, detail);
        assert!(info.available && info.icon_available);
        assert!(!info.on);
        press_feature(&mut state, feature);
        assert_eq!(rx.try_recv(), Ok(action));
        assert!(rx.try_recv().is_err());
    }
    let info = tile(&state, QuickFeature::Accessibility);
    assert_eq!(info.accessible, "Accessibility: open Settings");
    let info = tile(&state, QuickFeature::Cast);
    assert_eq!(info.accessible, "Cast: open Windows Cast (Win+K)");
    let info = tile(&state, QuickFeature::NightLight);
    assert_eq!(info.accessible, "Night light: open Settings");
}

#[test]
fn snapshot_application_confirms_or_rolls_back_and_updates_the_tray() {
    let mut state = BarState::default();
    state.tray.radios.wifi = Some(false);
    state.radio_pending = Some(RadioPending {
        target: RadioTarget {
            kind: RadioKind::Wifi,
            on: true,
        },
        deadline: 4.0,
    });
    assert!(apply_radio_snapshot(
        &mut state,
        RadioSnapshot {
            wifi: Some(false),
            bluetooth: Some(true),
            reason: Some(String::from("Access denied by Windows")),
        }
    ));
    assert_eq!(state.radio_pending, None);
    assert_eq!(state.notice.as_deref(), Some("Access denied by Windows"));
    assert_eq!(state.tray.radios.bluetooth, Some(true));

    // A snapshot with no pending target still updates the tray when it changes.
    assert!(apply_radio_snapshot(
        &mut state,
        RadioSnapshot {
            wifi: Some(false),
            bluetooth: Some(true),
            reason: None,
        }
    ));
    assert!(!apply_radio_snapshot(
        &mut state,
        RadioSnapshot {
            wifi: Some(false),
            bluetooth: Some(true),
            reason: None,
        }
    ));
}
