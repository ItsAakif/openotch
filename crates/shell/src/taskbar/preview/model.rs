//! Public preview types: settings, effects, events, state and timers.

use openotch_platform::preview::{MAX_PREVIEW_WINDOWS, PreviewWindow, PreviewWindowId};
use openotch_platform::taskbar::AppId;
use openotch_ui::tokens;

use super::layout::{PreviewStatus, UNAVAILABLE_COPY};

/// Dwell on one icon before querying windows, in milliseconds: 80 ms.
pub const DWELL_MS: u64 = tokens::PREVIEW_DWELL_MS;
/// Rest on another icon before swapping, in milliseconds: 200 ms.
pub const SWAP_MS: u64 = tokens::PREVIEW_SWAP_MS;
/// Grace after leaving icon and popup before hiding, in milliseconds: 300 ms.
pub const CLOSE_MS: u64 = tokens::PREVIEW_CLOSE_MS;
/// Lowest permitted card scale percent.
pub const SCALE_MIN_PERCENT: u8 = 60;
/// Highest permitted card scale percent.
pub const SCALE_MAX_PERCENT: u8 = 200;
/// Default card scale percent.
pub const SCALE_DEFAULT_PERCENT: u8 = crate::config::DEFAULT_PREVIEW_SIZE_PERCENT;

/// The persisted preview settings the state machine reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreviewSettings {
    /// Whether hovering a running app icon may open previews.
    pub enabled: bool,
    /// Card scale percent, clamped to 60..=200.
    pub size_percent: u8,
    /// Whether middle-clicking a card asks the host to close its window.
    pub middle_click_close: bool,
}

impl Default for PreviewSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            size_percent: SCALE_DEFAULT_PERCENT,
            middle_click_close: false,
        }
    }
}

impl PreviewSettings {
    /// The settings with the scale clamped to 60..=200 percent.
    #[must_use]
    pub fn normalized(self) -> Self {
        Self {
            size_percent: self
                .size_percent
                .clamp(SCALE_MIN_PERCENT, SCALE_MAX_PERCENT),
            ..self
        }
    }
}

/// What the caller should do after a state step.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PreviewEffects {
    /// Visible preview state changed, so a frame may be needed.
    pub changed: bool,
    /// Ordered host/overlay actions to execute.
    pub actions: Vec<PreviewAction>,
    /// Newly armed one-shot timer, if any.
    pub wake: Option<PreviewTimer>,
    /// Honest notice to show, if any.
    pub notice: Option<String>,
}

/// One typed action the shell performs after a pure step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PreviewAction {
    /// Ask the platform host to enumerate one app's windows.
    QueryWindows {
        /// The app group to enumerate.
        app: AppId,
    },
    /// Show the popup: host Show then overlay show.
    Show {
        /// The app group now shown.
        app: AppId,
    },
    /// Move/re-layout the visible popup.
    Relayout {
        /// The app group still shown.
        app: AppId,
    },
    /// Hide the overlay first, then the native thumbHost.
    Hide {
        /// The app whose preview is closing, when known.
        app: Option<AppId>,
    },
    /// Ask the host to verify pid/visibility and post SC_CLOSE.
    CloseWindow {
        /// The opaque shown window id.
        hwnd: PreviewWindowId,
    },
    /// Ask the host to activate one shown window.
    ActivateWindow {
        /// The opaque shown window id.
        hwnd: PreviewWindowId,
    },
}

/// Why the preview is being hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewDismiss {
    /// A flyout panel opened.
    Flyout,
    /// A context or jump menu opened.
    Menu,
    /// The power menu opened.
    PowerMenu,
    /// The account menu opened.
    AccountMenu,
    /// A fullscreen window covers the display.
    Fullscreen,
    /// The bar is hidden or peeking.
    BarHidden,
    /// The display or DPI changed.
    DisplayChanged,
    /// The bar mode changed.
    ModeChanged,
    /// The theme changed.
    ThemeChanged,
    /// The preview setting was disabled.
    Disabled,
}

/// Which timer is currently armed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewTimerKind {
    /// 80 ms dwell before querying windows.
    Dwell,
    /// 200 ms rest before swapping apps.
    Swap,
    /// 300 ms grace after leaving icon and popup.
    Close,
}

/// A one-shot timer token; late timers with another token are ignored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewToken {
    /// Timer purpose.
    pub kind: PreviewTimerKind,
    /// Absolute deadline in milliseconds.
    pub deadline_ms: u64,
    /// App whose transition armed the timer.
    pub app: Option<AppId>,
}

/// One armed one-shot timer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewTimer {
    /// Identity and deadline checked by pointer poll.
    pub token: PreviewToken,
}

impl PreviewTimer {
    /// Deadline in absolute milliseconds.
    #[must_use]
    pub const fn deadline_ms(&self) -> u64 {
        self.token.deadline_ms
    }
}

/// Pointer presence relative to the icon and popup.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PreviewPointer {
    /// Over neither the app icon nor the preview popup.
    #[default]
    None,
    /// Over the app icon only.
    Icon,
    /// Over the preview popup only.
    Overlay,
    /// Over both the icon and the preview popup.
    Both,
}

impl PreviewPointer {
    /// Whether the pointer is over the icon.
    #[must_use]
    pub const fn has_icon(self) -> bool {
        matches!(self, Self::Icon | Self::Both)
    }

    /// Whether the pointer is over the popup.
    #[must_use]
    pub const fn has_overlay(self) -> bool {
        matches!(self, Self::Overlay | Self::Both)
    }

    pub(super) fn with_icon(self, on: bool) -> Self {
        match (on, self.has_overlay()) {
            (true, true) => Self::Both,
            (true, false) => Self::Icon,
            (false, true) => Self::Overlay,
            (false, false) => Self::None,
        }
    }

    pub(super) fn with_overlay(self, on: bool) -> Self {
        match (self.has_icon(), on) {
            (true, true) => Self::Both,
            (true, false) => Self::Icon,
            (false, true) => Self::Overlay,
            (false, false) => Self::None,
        }
    }
}

/// The enumerated window result for one app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PreviewWindows {
    /// Waiting for the host's windows event.
    Loading,
    /// Ready windows, capped at 18, plus overflow count.
    Ready {
        /// Visible windows.
        windows: Vec<PreviewWindow>,
        /// Matching windows beyond the 18-card cap.
        overflow: usize,
    },
    /// The host could not enumerate or update this app.
    Unavailable {
        /// Honest reason.
        reason: String,
    },
}

impl PreviewWindows {
    /// The loading/empty/unavailable status, when not ready with cards.
    #[must_use]
    pub fn status(&self) -> Option<PreviewStatus> {
        match self {
            Self::Loading => Some(PreviewStatus::Loading),
            Self::Unavailable { .. } => Some(PreviewStatus::Unavailable),
            Self::Ready { windows, .. } if windows.is_empty() => Some(PreviewStatus::Empty),
            Self::Ready { .. } => None,
        }
    }
}

/// The fields of a visible preview shared by close/swap pending states.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownPreview {
    /// App group shown.
    pub app: AppId,
    /// Window list state.
    pub windows: PreviewWindows,
    /// Pointer over icon/popup.
    pub pointer: PreviewPointer,
    /// App icon currently hovered.
    pub hover_target: Option<AppId>,
    /// Scale percent the layout was last built with.
    pub scale_percent: u8,
}

impl ShownPreview {
    pub(super) fn into_shown(self) -> PreviewState {
        PreviewState::Shown {
            app: self.app,
            windows: self.windows,
            pointer: self.pointer,
            hover_target: self.hover_target,
            scale_percent: self.scale_percent,
        }
    }
}

/// The pure preview state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PreviewState {
    /// No preview is visible or pending.
    Hidden {
        /// Clicked app that will not reopen until the pointer leaves it.
        suppressed_app: Option<AppId>,
    },
    /// Waiting to query one app's windows after the dwell timer.
    PendingDwell {
        /// App under the pointer.
        app: AppId,
        /// Dwell timer token.
        timer: PreviewTimer,
        /// Whether `QueryWindows` was sent and `Windows` is awaited.
        awaiting_windows: bool,
    },
    /// The preview popup is visible for one app.
    Shown {
        /// App group shown.
        app: AppId,
        /// Window list state.
        windows: PreviewWindows,
        /// Pointer over icon/popup.
        pointer: PreviewPointer,
        /// App icon currently hovered.
        hover_target: Option<AppId>,
        /// Scale percent the layout was last built with.
        scale_percent: u8,
    },
    /// Resting on another icon before swapping.
    PendingSwap {
        /// App being swapped to.
        app: AppId,
        /// The previous visible preview, kept while the swap timer runs.
        previous: Box<ShownPreview>,
        /// Swap timer token.
        timer: PreviewTimer,
        /// Whether the previous popup was hidden and new windows awaited.
        awaiting_windows: bool,
    },
    /// Grace period after leaving icon and popup.
    PendingClose {
        /// The preview still visible until the grace expires.
        shown: Box<ShownPreview>,
        /// Close timer token.
        timer: PreviewTimer,
    },
}

impl Default for PreviewState {
    fn default() -> Self {
        Self::Hidden {
            suppressed_app: None,
        }
    }
}

impl PreviewState {
    /// The one-shot timer currently armed, if any.
    #[must_use]
    pub fn active_timer(&self) -> Option<&PreviewTimer> {
        match self {
            Self::PendingDwell {
                timer,
                awaiting_windows: false,
                ..
            }
            | Self::PendingSwap {
                timer,
                awaiting_windows: false,
                ..
            }
            | Self::PendingClose { timer, .. } => Some(timer),
            _ => None,
        }
    }

    /// Whether a preview is visible, including close/swap grace.
    #[must_use]
    pub fn is_visible(&self) -> bool {
        matches!(
            self,
            Self::Shown { .. }
                | Self::PendingClose { .. }
                | Self::PendingSwap {
                    awaiting_windows: false,
                    ..
                }
        )
    }

    /// The currently displayed app, when one exists.
    #[must_use]
    pub fn displayed_app(&self) -> Option<&AppId> {
        match self {
            Self::Shown { app, .. } => Some(app),
            Self::PendingClose { shown, .. } => Some(&shown.app),
            Self::PendingSwap {
                previous,
                awaiting_windows: false,
                ..
            } => Some(&previous.app),
            _ => None,
        }
    }

    /// The current window list for the displayed app.
    #[must_use]
    pub fn displayed_windows(&self) -> Option<&PreviewWindows> {
        match self {
            Self::Shown { windows, .. } => Some(windows),
            Self::PendingClose { shown, .. } => Some(&shown.windows),
            Self::PendingSwap {
                previous,
                awaiting_windows: false,
                ..
            } => Some(&previous.windows),
            _ => None,
        }
    }

    /// Whether a click suppresses reopening for `app`.
    #[must_use]
    pub fn is_suppressed(&self, app: &AppId) -> bool {
        matches!(
            self,
            Self::Hidden {
                suppressed_app: Some(suppressed)
            } if suppressed == app
        )
    }
}

/// Inputs from the bar, platform host and timers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PreviewEvent {
    /// Pointer entered one running app icon.
    PointerEnterIcon {
        /// The app icon under the pointer.
        app: AppId,
    },
    /// Pointer left one running app icon.
    PointerLeaveIcon {
        /// The app icon left.
        app: AppId,
    },
    /// Pointer entered the preview popup.
    PointerEnterOverlay,
    /// Pointer left the preview popup.
    PointerLeaveOverlay,
    /// App hover changed; `None` means no app icon is hovered.
    AppHover(Option<AppId>),
    /// A click on an icon/target; suppresses reopening until leaving the icon.
    Click,
    /// A one-shot timer deadline elapsed.
    TimerElapsed {
        /// Token of the armed timer.
        token: PreviewToken,
    },
    /// A menu/panel/fullscreen/bar/display/mode/theme change hides previews.
    Dismiss(PreviewDismiss),
    /// Native popup pointer recheck while open.
    PointerRecheck {
        /// App icon under the pointer, if any.
        over_app: Option<AppId>,
        /// Whether the pointer is over the popup rectangle.
        over_popup: bool,
    },
    /// Host returned the windows for one app group.
    Windows {
        /// App group answered.
        app: AppId,
        /// Windows in enumeration order.
        windows: Vec<PreviewWindow>,
        /// Matching windows beyond the cap.
        overflow: usize,
    },
    /// A card body was clicked.
    WindowClicked {
        /// The clicked window id.
        hwnd: PreviewWindowId,
    },
    /// A card close target was clicked.
    WindowCloseRequested {
        /// The window whose X was pressed.
        hwnd: PreviewWindowId,
    },
    /// A card was middle-clicked.
    WindowMiddleClicked {
        /// The middle-clicked window id.
        hwnd: PreviewWindowId,
    },
    /// A host action failed.
    ActionFailed {
        /// Bounded honest reason.
        reason: String,
    },
    /// The host or its enumeration became unavailable.
    HostUnavailable {
        /// Bounded honest reason.
        reason: String,
    },
    /// Settings changed; apply enabled/scale immediately.
    SettingsChanged,
}

pub(super) fn hidden(suppressed_app: Option<AppId>) -> PreviewState {
    PreviewState::Hidden { suppressed_app }
}

pub(super) fn changed() -> PreviewEffects {
    PreviewEffects {
        changed: true,
        ..PreviewEffects::default()
    }
}

pub(super) fn timer(kind: PreviewTimerKind, now_ms: u64, app: &AppId) -> PreviewTimer {
    let delay = match kind {
        PreviewTimerKind::Dwell => DWELL_MS,
        PreviewTimerKind::Swap => SWAP_MS,
        PreviewTimerKind::Close => CLOSE_MS,
    };
    PreviewTimer {
        token: PreviewToken {
            kind,
            deadline_ms: now_ms.saturating_add(delay),
            app: Some(app.clone()),
        },
    }
}

pub(super) fn hide_action(app: Option<AppId>) -> PreviewAction {
    PreviewAction::Hide { app }
}

pub(super) fn reason_or_unavailable(reason: String) -> String {
    if reason.trim().is_empty() {
        String::from(UNAVAILABLE_COPY)
    } else {
        reason
    }
}

pub(super) fn prepare_windows(mut windows: Vec<PreviewWindow>, overflow: usize) -> PreviewWindows {
    let extra = windows.len().saturating_sub(MAX_PREVIEW_WINDOWS);
    windows.truncate(MAX_PREVIEW_WINDOWS);
    PreviewWindows::Ready {
        windows,
        overflow: overflow.saturating_add(extra),
    }
}
