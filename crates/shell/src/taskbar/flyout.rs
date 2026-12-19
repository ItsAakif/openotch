//! The one-flyout state machine above the bar.
//!
//! `FlyoutState` is an enum rather than a set of booleans: at most one flyout
//! exists, every open replaces the previous one, and dismissal is an explicit
//! event. Hover-out only arms a 250 ms leave timer; it never destroys the
//! flyout. An outside click is implemented as a consumed dismissal, while a
//! bar press, an action, a close affordance, `Esc` (only while the overlay
//! holds keys), a mode change and a display change all close it.
//!
//! The module is pure: it stores rectangles in points and imports no Rune or
//! Win32 type.

use super::geometry::{Rect, Size};

/// How long the pointer must rest away from the flyout before its leave timer
/// reports. The timer is advisory: it never closes the flyout by itself.
pub const LEAVE_DELAY_SECS: f64 = 0.25;

/// Which surface a flyout owns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlyoutKind {
    /// The `...` second row of apps.
    Overflow,
    /// The hidden tray icons above the chevron.
    TrayOverflow,
    /// The Start panel's app grid and search field.
    Start,
    /// Quick Settings.
    QuickSettings,
    /// Spotlight.
    Spotlight,
    /// Clipboard history.
    Clipboard,
    /// The clock's calendar panel.
    Calendar,
    /// The bell's notification panel.
    Notifications,
}

/// The one open flyout, or none.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum FlyoutState {
    /// No flyout is open.
    #[default]
    None,
    /// The overflow second row.
    Overflow {
        /// The affordance the flyout is anchored to.
        anchor: Rect,
    },
    /// The hidden tray overflow.
    TrayOverflow {
        /// The chevron the flyout is anchored to.
        anchor: Rect,
    },
    /// The Start panel's app grid.
    Start {
        /// The affordance the flyout is anchored to.
        anchor: Rect,
    },
    /// Quick Settings.
    QuickSettings {
        /// The affordance the flyout is anchored to.
        anchor: Rect,
    },
    /// Spotlight.
    Spotlight {
        /// The affordance the flyout is anchored to.
        anchor: Rect,
        /// The current query text.
        query: String,
        /// Whether the component currently holds the keyboard.
        focus: bool,
    },
    /// Clipboard history.
    Clipboard {
        /// The affordance the flyout is anchored to.
        anchor: Rect,
        /// The selected row, when one is selected.
        selected: Option<usize>,
    },
    /// The clock's calendar.
    Calendar {
        /// The affordance the flyout is anchored to.
        anchor: Rect,
    },
    /// The bell's notifications.
    Notifications {
        /// The affordance the flyout is anchored to.
        anchor: Rect,
    },
}

impl FlyoutState {
    /// Whether any flyout is open.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        !matches!(self, Self::None)
    }

    /// The open flyout's kind, when one is open.
    #[must_use]
    pub const fn kind(&self) -> Option<FlyoutKind> {
        match self {
            Self::None => None,
            Self::Overflow { .. } => Some(FlyoutKind::Overflow),
            Self::TrayOverflow { .. } => Some(FlyoutKind::TrayOverflow),
            Self::Start { .. } => Some(FlyoutKind::Start),
            Self::QuickSettings { .. } => Some(FlyoutKind::QuickSettings),
            Self::Spotlight { .. } => Some(FlyoutKind::Spotlight),
            Self::Clipboard { .. } => Some(FlyoutKind::Clipboard),
            Self::Calendar { .. } => Some(FlyoutKind::Calendar),
            Self::Notifications { .. } => Some(FlyoutKind::Notifications),
        }
    }

    /// The open flyout's anchor, when one is open.
    #[must_use]
    pub const fn anchor(&self) -> Option<Rect> {
        match self {
            Self::None => None,
            Self::Overflow { anchor }
            | Self::TrayOverflow { anchor }
            | Self::Start { anchor }
            | Self::QuickSettings { anchor }
            | Self::Spotlight { anchor, .. }
            | Self::Clipboard { anchor, .. }
            | Self::Calendar { anchor }
            | Self::Notifications { anchor } => Some(*anchor),
        }
    }

    /// Whether the spotlight currently holds keys.
    #[must_use]
    pub const fn holds_keys(&self) -> bool {
        matches!(self, Self::Spotlight { focus: true, .. })
    }

    /// Open one flyout, replacing whatever was open.
    #[must_use]
    pub fn open(kind: FlyoutKind, anchor: Rect) -> Self {
        match kind {
            FlyoutKind::Overflow => Self::Overflow { anchor },
            FlyoutKind::TrayOverflow => Self::TrayOverflow { anchor },
            FlyoutKind::Start => Self::Start { anchor },
            FlyoutKind::QuickSettings => Self::QuickSettings { anchor },
            FlyoutKind::Spotlight => Self::Spotlight {
                anchor,
                query: String::new(),
                focus: false,
            },
            FlyoutKind::Clipboard => Self::Clipboard {
                anchor,
                selected: None,
            },
            FlyoutKind::Calendar => Self::Calendar { anchor },
            FlyoutKind::Notifications => Self::Notifications { anchor },
        }
    }

    /// Close the flyout.
    pub fn close(&mut self) {
        *self = Self::None;
    }

    /// Place a flyout of `size` above `preferred`, clamped into `display`.
    ///
    /// The flyout is centred on the affordance and sits `gap` above it. Every
    /// edge is clamped, so a flyout opened near a corner or on a tiny display
    /// still stays inside the monitor.
    #[must_use]
    pub fn anchor_for(display: Rect, size: Size, preferred: Rect, gap: f32) -> Rect {
        if !display.is_finite() || !preferred.is_finite() {
            return Rect::default();
        }
        let width = if size.width.is_finite() && size.width > 0.0 {
            size.width.min(display.width.max(0.0))
        } else {
            0.0
        };
        let height = if size.height.is_finite() && size.height > 0.0 {
            size.height.min(display.height.max(0.0))
        } else {
            0.0
        };
        let gap = if gap.is_finite() && gap > 0.0 {
            gap
        } else {
            0.0
        };
        let max_x = (display.right() - width).max(display.x);
        let max_y = (display.bottom() - height).max(display.y);
        Rect::new(
            (preferred.center_x() - width / 2.0).clamp(display.x, max_x),
            (preferred.y - gap - height).clamp(display.y, max_y),
            width,
            height,
        )
    }

    /// Place a flyout of `size` above `anchor`, aligned to the display's
    /// trailing edge and clamped inside `display`.
    ///
    /// The right edge lands on `display.right()`; the trailing tray, clock
    /// and status popups use this instead of centring over a target. Every
    /// edge and invalid size is sanitised, so a popup on a narrow monitor or
    /// an off-screen anchor still stays inside the monitor.
    #[must_use]
    pub fn anchor_for_trailing(display: Rect, size: Size, anchor: Rect, gap: f32) -> Rect {
        if !display.is_finite() || !anchor.is_finite() {
            return Rect::default();
        }
        let width = if size.width.is_finite() && size.width > 0.0 {
            size.width.min(display.width.max(0.0))
        } else {
            0.0
        };
        let height = if size.height.is_finite() && size.height > 0.0 {
            size.height.min(display.height.max(0.0))
        } else {
            0.0
        };
        let gap = if gap.is_finite() && gap > 0.0 {
            gap
        } else {
            0.0
        };
        let x = (display.right() - width).clamp(display.x, display.right().max(display.x));
        let max_y = (display.bottom() - height).max(display.y);
        Rect::new(
            x,
            (anchor.y - gap - height).clamp(display.y, max_y),
            width,
            height,
        )
    }
}

/// What happened to the flyout.
#[derive(Clone, Debug, PartialEq)]
pub enum FlyoutEvent {
    /// Open `kind` anchored to `anchor`, replacing any open flyout.
    Open(FlyoutKind, Rect),
    /// The bar body was pressed.
    PressBar,
    /// A flyout action completed.
    Action,
    /// The close affordance was pressed.
    Close,
    /// The pointer left the flyout; this only arms the leave timer.
    HoverOut {
        /// The current logical time in seconds.
        at: f64,
    },
    /// The pointer returned before the timer matters.
    HoverIn,
    /// The leave timer elapsed. It still does not close the flyout.
    LeaveElapsed,
    /// `Esc` was pressed; it closes only while the overlay holds keys.
    Escape {
        /// Whether the component currently owns the keyboard.
        keys_held: bool,
    },
    /// A press landed outside the flyout; it dismisses and is consumed.
    OutsideClick,
    /// The bar mode changed.
    ModeChanged,
    /// The display set or the bar's display changed.
    DisplayChanged,
}

/// What the caller should do after a flyout step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FlyoutEffects {
    /// The visible flyout changed, so the bar needs a frame.
    pub changed: bool,
    /// The outside press belonged to the flyout's dismissal.
    pub consumed: bool,
    /// The monotonic deadline the leave timer should wake at, when armed.
    pub leave_deadline: Option<f64>,
}

/// Apply one event to the flyout state machine.
#[must_use]
pub fn step(state: &FlyoutState, event: FlyoutEvent) -> (FlyoutState, FlyoutEffects) {
    match event {
        FlyoutEvent::Open(kind, anchor) => {
            let next = FlyoutState::open(kind, anchor);
            let changed = next != *state;
            (
                next,
                FlyoutEffects {
                    changed,
                    consumed: false,
                    leave_deadline: None,
                },
            )
        }
        FlyoutEvent::HoverOut { at } => (
            state.clone(),
            FlyoutEffects {
                changed: false,
                consumed: false,
                leave_deadline: at.is_finite().then_some(at + LEAVE_DELAY_SECS),
            },
        ),
        FlyoutEvent::HoverIn | FlyoutEvent::LeaveElapsed => (
            state.clone(),
            FlyoutEffects {
                changed: false,
                consumed: false,
                leave_deadline: None,
            },
        ),
        FlyoutEvent::Escape { keys_held } => {
            if keys_held && state.is_open() {
                (FlyoutState::None, closed_effects())
            } else {
                (state.clone(), FlyoutEffects::default())
            }
        }
        FlyoutEvent::OutsideClick => {
            if state.is_open() {
                (
                    FlyoutState::None,
                    FlyoutEffects {
                        changed: true,
                        consumed: true,
                        leave_deadline: None,
                    },
                )
            } else {
                (
                    state.clone(),
                    FlyoutEffects {
                        consumed: true,
                        ..FlyoutEffects::default()
                    },
                )
            }
        }
        FlyoutEvent::PressBar
        | FlyoutEvent::Action
        | FlyoutEvent::Close
        | FlyoutEvent::ModeChanged
        | FlyoutEvent::DisplayChanged => {
            if state.is_open() {
                (FlyoutState::None, closed_effects())
            } else {
                (state.clone(), FlyoutEffects::default())
            }
        }
    }
}

/// The effects of a real dismissal.
const fn closed_effects() -> FlyoutEffects {
    FlyoutEffects {
        changed: true,
        consumed: false,
        leave_deadline: None,
    }
}
