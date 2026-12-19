//! Flyout state-machine tests: one open, explicit dismissal, bounded anchor.

use super::flyout::{FlyoutEvent, FlyoutKind, FlyoutState, LEAVE_DELAY_SECS, step};
use super::geometry::{Rect, Size};

fn anchor() -> Rect {
    Rect::new(400.0, 600.0, 44.0, 48.0)
}

#[test]
fn opening_one_flyout_replaces_the_previous() {
    let (state, _) = step(
        &FlyoutState::None,
        FlyoutEvent::Open(FlyoutKind::Overflow, anchor()),
    );
    assert_eq!(state.kind(), Some(FlyoutKind::Overflow));
    assert!(state.is_open());

    let (state, effects) = step(
        &state,
        FlyoutEvent::Open(FlyoutKind::QuickSettings, anchor()),
    );
    assert!(effects.changed);
    assert_eq!(state.kind(), Some(FlyoutKind::QuickSettings));
    assert_eq!(state.anchor(), Some(anchor()));
    assert!(
        matches!(state, FlyoutState::QuickSettings { .. }),
        "exactly one flyout is open"
    );
}

#[test]
fn dismissals_close_and_report_a_frame() {
    let open = FlyoutState::open(FlyoutKind::Clipboard, anchor());
    for event in [
        FlyoutEvent::PressBar,
        FlyoutEvent::Action,
        FlyoutEvent::Close,
        FlyoutEvent::ModeChanged,
        FlyoutEvent::DisplayChanged,
    ] {
        let (state, effects) = step(&open, event.clone());
        assert_eq!(state, FlyoutState::None, "{event:?} must close");
        assert!(effects.changed, "{event:?} requests one frame");
    }

    let (state, effects) = step(&FlyoutState::None, FlyoutEvent::PressBar);
    assert_eq!(state, FlyoutState::None);
    assert!(!effects.changed, "closing nothing is a no-op");
}

#[test]
fn outside_click_dismisses_and_is_consumed() {
    let open = FlyoutState::open(FlyoutKind::Overflow, anchor());
    let (state, effects) = step(&open, FlyoutEvent::OutsideClick);
    assert_eq!(state, FlyoutState::None);
    assert!(effects.changed);
    assert!(effects.consumed, "the outside press belongs to the flyout");

    let (state, effects) = step(&FlyoutState::None, FlyoutEvent::OutsideClick);
    assert_eq!(state, FlyoutState::None);
    assert!(
        effects.consumed,
        "a click outside a closed flyout is not swallowed"
    );
}

#[test]
fn hover_out_arms_a_timer_and_never_closes() {
    let open = FlyoutState::open(FlyoutKind::Overflow, anchor());
    let (state, effects) = step(&open, FlyoutEvent::HoverOut { at: 12.0 });
    assert_eq!(state, open);
    assert!(!effects.changed);
    assert_eq!(effects.leave_deadline, Some(12.0 + LEAVE_DELAY_SECS));

    let (state, effects) = step(&state, FlyoutEvent::LeaveElapsed);
    assert_eq!(state, open, "the leave timer must not destroy the flyout");
    assert!(!effects.changed);
    assert_eq!(effects.leave_deadline, None);

    let (state, effects) = step(&state, FlyoutEvent::HoverIn);
    assert_eq!(state, open);
    assert_eq!(effects.leave_deadline, None);
}

#[test]
fn escape_requires_the_component_to_hold_keys() {
    let open = FlyoutState::open(FlyoutKind::Spotlight, anchor());
    let (state, effects) = step(&open, FlyoutEvent::Escape { keys_held: false });
    assert_eq!(state, open, "a bar that never took keys cannot lose them");
    assert!(!effects.changed);

    let (state, effects) = step(&open, FlyoutEvent::Escape { keys_held: true });
    assert_eq!(state, FlyoutState::None);
    assert!(effects.changed);

    let (state, _) = step(&FlyoutState::None, FlyoutEvent::Escape { keys_held: true });
    assert_eq!(state, FlyoutState::None);
}

#[test]
fn a_flyout_never_escapes_the_display() {
    let display = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let size = Size {
        width: 360.0,
        height: 420.0,
    };
    for preferred in [
        Rect::new(0.0, 0.0, 44.0, 48.0),
        Rect::new(1250.0, 10.0, 44.0, 48.0),
        Rect::new(1250.0, 700.0, 44.0, 48.0),
        Rect::new(640.0, 710.0, 44.0, 48.0),
        Rect::new(-200.0, -100.0, 44.0, 48.0),
    ] {
        let placed = FlyoutState::anchor_for(display, size, preferred, 8.0);
        assert!(placed.is_finite());
        assert!(placed.x >= display.x - 0.5, "{preferred:?} -> {placed:?}");
        assert!(placed.y >= display.y - 0.5, "{preferred:?} -> {placed:?}");
        assert!(
            placed.right() <= display.right() + 0.5,
            "{preferred:?} -> {placed:?}"
        );
        assert!(
            placed.bottom() <= display.bottom() + 0.5,
            "{preferred:?} -> {placed:?}"
        );
    }

    let tiny = FlyoutState::anchor_for(
        Rect::new(0.0, 0.0, 100.0, 80.0),
        size,
        Rect::new(50.0, 40.0, 10.0, 10.0),
        8.0,
    );
    assert_eq!(tiny.width, 100.0);
    assert_eq!(tiny.height, 80.0);
}

#[test]
fn trailing_flyouts_align_to_the_right_edge_not_the_anchor_centre() {
    let display = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let size = Size {
        width: 380.0,
        height: 460.0,
    };
    let gap = 8.0;
    for anchor in [
        Rect::new(8.0, 650.0, 36.0, 46.0),
        Rect::new(600.0, 650.0, 36.0, 46.0),
        Rect::new(1236.0, 650.0, 36.0, 46.0),
        Rect::new(-80.0, 650.0, 36.0, 46.0),
    ] {
        let placed = FlyoutState::anchor_for_trailing(display, size, anchor, gap);
        assert_eq!(
            placed.x,
            display.right() - size.width,
            "right edge lands on the display for {anchor:?}"
        );
        assert_eq!(placed.x + placed.width, display.right());
        assert_eq!(placed.y, anchor.y - gap - size.height);
        assert_eq!((placed.width, placed.height), (size.width, size.height));
        let anchor_centred_x = anchor.center_x() - size.width / 2.0;
        let max_x = display.right() - size.width;
        if (display.x..=max_x).contains(&anchor_centred_x) {
            let centred = FlyoutState::anchor_for(display, size, anchor, gap);
            assert_ne!(
                placed.x, centred.x,
                "trailing placement is not the anchor-centred x"
            );
            assert!(
                (placed.x - anchor_centred_x).abs() > 1.0,
                "a target-centred x would have been {anchor_centred_x}"
            );
        }
    }
}

#[test]
fn trailing_flyouts_clamp_into_narrow_and_invalid_displays() {
    let display = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let size = Size {
        width: 380.0,
        height: 460.0,
    };
    // Anchors below or above the display clamp the y into range.
    let below =
        FlyoutState::anchor_for_trailing(display, size, Rect::new(900.0, 800.0, 36.0, 46.0), 8.0);
    assert_eq!(below.y, display.bottom() - size.height);
    assert_eq!(below.y + below.height, display.bottom());
    let above =
        FlyoutState::anchor_for_trailing(display, size, Rect::new(900.0, 20.0, 36.0, 46.0), 8.0);
    assert_eq!(above.y, display.y);
    // Negative or non-finite gap is zero; non-finite or zero size is zero.
    let zero_gap = FlyoutState::anchor_for_trailing(
        display,
        size,
        Rect::new(900.0, 600.0, 36.0, 46.0),
        f32::NAN,
    );
    assert_eq!(zero_gap.y, 600.0 - size.height);
    let zero_size = FlyoutState::anchor_for_trailing(
        display,
        Size {
            width: f32::NAN,
            height: -4.0,
        },
        Rect::new(900.0, 600.0, 36.0, 46.0),
        8.0,
    );
    assert_eq!((zero_size.width, zero_size.height), (0.0, 0.0));
    assert_eq!(zero_size.x, display.right());
    assert_eq!(zero_size.y, 592.0);
    // An oversized panel clamps to the display and pins at its top-left.
    let tiny = FlyoutState::anchor_for_trailing(
        Rect::new(16.0, 4.0, 100.0, 80.0),
        size,
        Rect::new(60.0, 70.0, 10.0, 6.0),
        8.0,
    );
    assert_eq!((tiny.x, tiny.y), (16.0, 4.0));
    assert_eq!((tiny.width, tiny.height), (100.0, 80.0));
    // A narrow display clamps the width and keeps the right edge on-screen.
    let narrow = FlyoutState::anchor_for_trailing(
        Rect::new(0.0, 0.0, 320.0, 240.0),
        size,
        Rect::new(300.0, 200.0, 36.0, 46.0),
        8.0,
    );
    assert_eq!((narrow.x, narrow.width), (0.0, 320.0));
    assert_eq!((narrow.y, narrow.height), (0.0, 240.0));
    // Invalid display or anchor falls back to the empty rectangle.
    let invalid = FlyoutState::anchor_for_trailing(
        Rect::new(f32::NAN, 0.0, 1280.0, 720.0),
        size,
        Rect::new(900.0, 650.0, 36.0, 46.0),
        8.0,
    );
    assert_eq!(invalid, Rect::default());
    let bad_anchor = FlyoutState::anchor_for_trailing(
        display,
        size,
        Rect::new(900.0, f32::INFINITY, 36.0, 46.0),
        8.0,
    );
    assert_eq!(bad_anchor, Rect::default());
}

#[test]
fn tray_overflow_is_its_own_flyout_and_closes_like_one() {
    let (state, effects) = step(
        &FlyoutState::None,
        FlyoutEvent::Open(FlyoutKind::TrayOverflow, anchor()),
    );
    assert!(effects.changed);
    assert_eq!(state.kind(), Some(FlyoutKind::TrayOverflow));
    assert_eq!(state.anchor(), Some(anchor()));
    assert!(matches!(state, FlyoutState::TrayOverflow { .. }));
    assert!(
        !state.holds_keys(),
        "the tray overflow takes keys through the root preview, not Spotlight focus"
    );

    let app_overflow = FlyoutState::open(FlyoutKind::Overflow, anchor());
    assert_ne!(
        state.kind(),
        app_overflow.kind(),
        "TrayOverflow stays separate from the app-grid Overflow"
    );

    for event in [
        FlyoutEvent::PressBar,
        FlyoutEvent::Action,
        FlyoutEvent::Close,
        FlyoutEvent::OutsideClick,
        FlyoutEvent::ModeChanged,
        FlyoutEvent::DisplayChanged,
    ] {
        let (next, effects) = step(&state, event.clone());
        assert_eq!(next, FlyoutState::None, "{event:?} must close");
        assert!(effects.changed, "{event:?} requests one frame");
    }
}

#[test]
fn only_spotlight_reports_held_keys() {
    assert!(!FlyoutState::open(FlyoutKind::Overflow, anchor()).holds_keys());
    let mut spotlight = FlyoutState::open(FlyoutKind::Spotlight, anchor());
    assert!(!spotlight.holds_keys());
    if let FlyoutState::Spotlight { focus, .. } = &mut spotlight {
        *focus = true;
    }
    assert!(spotlight.holds_keys());
}
