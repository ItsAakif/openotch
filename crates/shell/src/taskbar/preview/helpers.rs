//! Shared transition helpers for the pure preview state machine.

use openotch_platform::taskbar::AppId;

use super::model::{
    PreviewEffects, PreviewPointer, PreviewState, PreviewTimerKind, PreviewWindows, ShownPreview,
    hide_action, timer,
};

pub(super) fn snapshot(
    app: &AppId,
    windows: &PreviewWindows,
    pointer: PreviewPointer,
    hover_target: Option<&AppId>,
    scale_percent: u8,
) -> ShownPreview {
    ShownPreview {
        app: app.clone(),
        windows: windows.clone(),
        pointer,
        hover_target: hover_target.cloned(),
        scale_percent,
    }
}

pub(super) fn snapshot_with_pointer(
    snapshot: &ShownPreview,
    pointer: PreviewPointer,
) -> ShownPreview {
    ShownPreview {
        app: snapshot.app.clone(),
        windows: snapshot.windows.clone(),
        pointer,
        hover_target: snapshot.hover_target.clone(),
        scale_percent: snapshot.scale_percent,
    }
}

pub(super) fn shown_state(
    app: &AppId,
    windows: &PreviewWindows,
    pointer: PreviewPointer,
    hover_target: Option<&AppId>,
    scale_percent: u8,
    changed_flag: bool,
) -> (PreviewState, PreviewEffects) {
    (
        PreviewState::Shown {
            app: app.clone(),
            windows: windows.clone(),
            pointer,
            hover_target: hover_target.cloned(),
            scale_percent,
        },
        PreviewEffects {
            changed: changed_flag,
            ..PreviewEffects::default()
        },
    )
}

pub(super) fn start_swap(
    app: &AppId,
    windows: &PreviewWindows,
    pointer: PreviewPointer,
    scale_percent: u8,
    target: AppId,
    now_ms: u64,
) -> (PreviewState, PreviewEffects) {
    let previous = snapshot(app, windows, pointer.with_icon(false), None, scale_percent);
    let timer = timer(PreviewTimerKind::Swap, now_ms, &target);
    (
        PreviewState::PendingSwap {
            app: target,
            previous: Box::new(previous),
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

pub(super) fn close_or_stay(
    snap: &ShownPreview,
    pointer: PreviewPointer,
    now_ms: u64,
) -> (PreviewState, PreviewEffects) {
    if pointer.has_overlay() {
        return (
            PreviewState::Shown {
                app: snap.app.clone(),
                windows: snap.windows.clone(),
                pointer,
                hover_target: snap.hover_target.clone(),
                scale_percent: snap.scale_percent,
            },
            PreviewEffects {
                changed: pointer != snap.pointer,
                ..PreviewEffects::default()
            },
        );
    }
    let next = snapshot_with_pointer(snap, pointer);
    let timer = timer(PreviewTimerKind::Close, now_ms, &snap.app);
    (
        PreviewState::PendingClose {
            shown: Box::new(next),
            timer: timer.clone(),
        },
        PreviewEffects {
            changed: true,
            wake: Some(timer),
            ..PreviewEffects::default()
        },
    )
}

pub(super) fn hidden_hide(app: &AppId) -> PreviewEffects {
    PreviewEffects {
        changed: true,
        actions: vec![hide_action(Some(app.clone()))],
        ..PreviewEffects::default()
    }
}
