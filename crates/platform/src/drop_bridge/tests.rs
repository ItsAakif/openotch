use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};

use super::*;

fn fake_shared(capacity: usize) -> (Arc<DropShared>, Receiver<ShelfDropEvent>, Arc<AtomicUsize>) {
    let (events, receiver) = mpsc::sync_channel(capacity);
    let wakes = Arc::new(AtomicUsize::new(0));
    let wakes_ref = Arc::clone(&wakes);
    let shared = Arc::new(DropShared {
        accepting: AtomicBool::new(false),
        registered: AtomicBool::new(false),
        shutting_down: AtomicBool::new(false),
        hovering: AtomicBool::new(false),
        events,
        waker: Arc::new(move || {
            wakes_ref.fetch_add(1, Ordering::AcqRel);
        }),
    });
    (shared, receiver, wakes)
}

fn fake_bridge(capacity: usize) -> (ShelfDropBridge, Receiver<ShelfDropEvent>, Arc<AtomicUsize>) {
    let (shared, receiver, wakes) = fake_shared(capacity);
    (ShelfDropBridge::new(shared, "Openotch"), receiver, wakes)
}

fn paths(names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(PathBuf::from).collect()
}

#[test]
fn bound_drop_paths_keeps_non_empty_paths_in_order_up_to_the_cap() {
    let mut names: Vec<String> = vec![String::from(""), String::from("folder")];
    names.extend((0..70).map(|index| format!("file-{index}.txt")));
    let raw: Vec<PathBuf> = names.into_iter().map(PathBuf::from).collect();
    let kept = bound_drop_paths(raw.clone(), MAX_DROP_FILES);
    assert_eq!(kept.len(), MAX_DROP_FILES, "the Shelf cap is enforced");
    assert_eq!(kept.first(), Some(&PathBuf::from("folder")));
    assert_eq!(
        kept.last(),
        Some(&PathBuf::from("file-62.txt")),
        "raw paths are kept without a filesystem pre-filter"
    );

    assert_eq!(
        bound_drop_paths(raw, 2),
        paths(&["folder", "file-0.txt"]),
        "the cap keeps leading non-empty entries in order"
    );
}

/// Extended style of the live notch overlay window (ex=0x082C01B8):
/// tool window, topmost, layered, no redirection bitmap, app window,
/// transparent and no-activate bits. Its retained WS_CAPTION style is not
/// part of the candidate and never affects matching.
const LIVE_OVERLAY_EX_STYLE: u32 = 0x082C_01B8;
/// Extended style of the live Openotch Settings window (ex=0x00040110).
const SETTINGS_EX_STYLE: u32 = 0x0004_0110;

fn overlay_candidate() -> WindowCandidate<'static> {
    WindowCandidate {
        pid: 42,
        visible: true,
        title: "Openotch",
        ex_style: LIVE_OVERLAY_EX_STYLE,
    }
}

#[test]
fn window_matches_accepts_the_live_notch_overlay() {
    let candidate = overlay_candidate();
    assert!(
        window_matches(&candidate, 42, "Openotch"),
        "the live overlay carries tool-window, topmost and layered/no-redirection markers"
    );
}

#[test]
fn window_matches_accepts_layered_or_no_redirection_markers() {
    let base = overlay_candidate();
    for ex_style in [
        EX_STYLE_TOOLWINDOW | EX_STYLE_TOPMOST | EX_STYLE_LAYERED,
        EX_STYLE_TOOLWINDOW | EX_STYLE_TOPMOST | EX_STYLE_NOREDIRECTIONBITMAP,
    ] {
        let candidate = WindowCandidate { ex_style, ..base };
        assert!(
            window_matches(&candidate, 42, "Openotch"),
            "ex_style {ex_style:#010x} has tool-window, topmost and a composition marker"
        );
    }
    assert!(
        window_matches(&base, 42, "Openotch"),
        "the live extra bits (app window, transparent, no-activate) are tolerated"
    );
}

#[test]
fn window_matches_rejects_windows_without_the_overlay_markers() {
    let base = overlay_candidate();
    assert!(
        !window_matches(
            &WindowCandidate {
                title: "OpenotchBar",
                ..base
            },
            42,
            "Openotch"
        ),
        "the bar shares the markers but not the title"
    );
    assert!(
        !window_matches(
            &WindowCandidate {
                ex_style: SETTINGS_EX_STYLE,
                ..base
            },
            42,
            "Openotch"
        ),
        "settings has no tool-window, topmost or layered/no-redirection marker"
    );
    assert!(
        !window_matches(
            &WindowCandidate {
                ex_style: EX_STYLE_TOOLWINDOW | EX_STYLE_TOPMOST,
                ..base
            },
            42,
            "Openotch"
        ),
        "tool-window and topmost alone are not enough"
    );
    assert!(
        !window_matches(
            &WindowCandidate {
                title: "Openotch Settings",
                ..base
            },
            42,
            "Openotch"
        ),
        "titles must match the overlay exactly"
    );
    for (reason, ex_style) in [
        (
            "without tool-window",
            LIVE_OVERLAY_EX_STYLE & !EX_STYLE_TOOLWINDOW,
        ),
        ("without topmost", LIVE_OVERLAY_EX_STYLE & !EX_STYLE_TOPMOST),
        (
            "without layered or no-redirection",
            LIVE_OVERLAY_EX_STYLE & !(EX_STYLE_LAYERED | EX_STYLE_NOREDIRECTIONBITMAP),
        ),
    ] {
        let candidate = WindowCandidate { ex_style, ..base };
        assert!(!window_matches(&candidate, 42, "Openotch"), "{reason}");
    }
}

#[test]
fn window_matches_requires_own_process_and_visibility() {
    let candidate = overlay_candidate();
    assert!(
        !window_matches(&candidate, 7, "Openotch"),
        "another process is ignored"
    );
    assert!(
        !window_matches(
            &WindowCandidate {
                visible: false,
                ..candidate
            },
            42,
            "Openotch"
        ),
        "hidden overlays are ignored"
    );
}

#[test]
fn drop_gate_requires_acceptance_and_a_file_list() {
    assert!(!drop_allowed(false, true));
    assert!(!drop_allowed(true, false));
    assert!(drop_allowed(true, true));
}

#[test]
fn registration_plan_covers_accepting_and_window_state() {
    assert_eq!(
        registration_plan(true, false, false),
        RegistrationPlan::Register,
        "accepting without a registration registers"
    );
    assert_eq!(
        registration_plan(true, false, true),
        RegistrationPlan::Register,
        "the validity flag only applies to an existing registration"
    );
    assert_eq!(
        registration_plan(true, true, true),
        RegistrationPlan::Hold,
        "accepting with a live registration is already settled"
    );
    assert_eq!(
        registration_plan(true, true, false),
        RegistrationPlan::Reregister,
        "a registration whose window vanished is revoked and replaced"
    );
    assert_eq!(
        registration_plan(false, true, true),
        RegistrationPlan::Revoke,
        "leaving acceptance revokes the registration"
    );
    assert_eq!(
        registration_plan(false, true, false),
        RegistrationPlan::Revoke,
        "leaving acceptance still revokes a stale registration"
    );
    assert_eq!(
        registration_plan(false, false, false),
        RegistrationPlan::Hold,
        "unregistered and not accepting is a no-op"
    );
    assert_eq!(
        registration_plan(false, false, true),
        RegistrationPlan::Hold,
        "unregistered and not accepting ignores the validity flag"
    );
}

#[test]
fn bridge_starts_unregistered_and_disable_or_shutdown_never_register() {
    let (bridge, receiver, wakes) = fake_bridge(EVENT_QUEUE_CAPACITY);
    assert!(!bridge.is_registered(), "a new bridge registers nothing");
    bridge.set_accepting(false);
    assert!(!bridge.is_registered());
    assert!(receiver.try_recv().is_err());
    assert_eq!(wakes.load(Ordering::Acquire), 0);

    bridge.refresh();
    assert!(
        !bridge.is_registered(),
        "refresh without acceptance stays unregistered"
    );

    bridge.shutdown();
    bridge.shutdown();
    assert!(!bridge.is_registered(), "shutdown is idempotent");
    bridge.set_accepting(true);
    assert!(
        !bridge.is_registered(),
        "a shut-down bridge never accepts again"
    );
    assert!(receiver.try_recv().is_err());
    assert_eq!(wakes.load(Ordering::Acquire), 0);
}

#[test]
fn acceptance_flag_controls_hover_and_file_delivery() {
    let (shared, receiver, wakes) = fake_shared(EVENT_QUEUE_CAPACITY);
    assert!(
        !shared.deliver_files(paths(&["a.txt"])),
        "a closed drop zone rejects files"
    );
    assert!(receiver.try_recv().is_err());
    assert_eq!(wakes.load(Ordering::Acquire), 0);

    assert!(shared.set_accepting(true), "false to true changes");
    assert!(!shared.set_accepting(true), "repeat is idempotent");
    shared.set_hover(true);
    assert_eq!(receiver.try_recv(), Ok(ShelfDropEvent::Hover(true)));
    let wakes_after_hover = wakes.load(Ordering::Acquire);
    assert_eq!(wakes_after_hover, 1, "the UI is woken once for hover");
    shared.set_hover(true);
    assert!(receiver.try_recv().is_err(), "repeated hover is suppressed");
    assert_eq!(wakes.load(Ordering::Acquire), wakes_after_hover);

    assert!(shared.deliver_files(paths(&["a.txt", "b.txt"])));
    assert_eq!(
        receiver.try_recv(),
        Ok(ShelfDropEvent::Files(paths(&["a.txt", "b.txt"])))
    );
    assert_eq!(wakes.load(Ordering::Acquire), 2);

    // Turning acceptance off clears hover and rejects the next drop.
    assert!(shared.set_accepting(false));
    assert_eq!(receiver.try_recv(), Ok(ShelfDropEvent::Hover(false)));
    assert!(!shared.deliver_files(paths(&["c.txt"])));
    assert!(receiver.try_recv().is_err());
}

#[test]
fn full_event_queue_drops_without_blocking_and_without_waking() {
    let (shared, receiver, wakes) = fake_shared(1);
    shared.set_accepting(true);
    assert!(shared.deliver_files(paths(&["first.txt"])));
    assert!(
        !shared.deliver_files(paths(&["second.txt"])),
        "try_send fails instead of blocking the OLE callback"
    );
    assert_eq!(
        wakes.load(Ordering::Acquire),
        1,
        "no wake when nothing queued"
    );
    assert_eq!(
        receiver.try_recv(),
        Ok(ShelfDropEvent::Files(paths(&["first.txt"])))
    );
    assert!(shared.deliver_files(paths(&["third.txt"])));
    assert_eq!(
        receiver.try_recv(),
        Ok(ShelfDropEvent::Files(paths(&["third.txt"])))
    );
}

#[test]
fn empty_file_drop_is_rejected() {
    let (shared, receiver, wakes) = fake_shared(EVENT_QUEUE_CAPACITY);
    shared.set_accepting(true);
    assert!(!shared.deliver_files(Vec::new()));
    assert!(receiver.try_recv().is_err());
    assert_eq!(wakes.load(Ordering::Acquire), 0);
}
