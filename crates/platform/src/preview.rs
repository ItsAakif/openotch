//! Hover window preview host port, opaque DTOs and channel handle.
//!
//! The shell talks to a [`PreviewHost`] with plain commands and reads plain
//! events; no Win32 or WinRT type crosses this boundary. Production work runs
//! on one worker thread (`openotch-preview`) owning a native disabled,
//! non-activating, topmost `thumbHost` popup that hosts DWM thumbnails while a
//! Rune preview overlay draws the cards above it. Tests use
//! [`FakePreviewHost`] and never create windows, register thumbnails, post
//! `SC_CLOSE` or activate windows.
//!
//! DWM thumbnails are registered only while the popup is shown and are
//! unregistered on Hide, close, focus loss, display or DPI cleanup, disable
//! and shutdown. The worker never polls while hidden: its pointer timer runs
//! only while the popup is visible.

use std::fmt;
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError};

use crate::taskbar::AppId;

mod controller;
mod fake;
mod model;
mod real;
#[cfg(test)]
mod tests;
mod win;

pub use fake::FakePreviewHost;

/// Most window cards a preview popup shows in its 6x3 grid.
pub const MAX_PREVIEW_WINDOWS: usize = 18;
/// Smallest DWM thumbnail source edge accepted for a live picture, in pixels.
pub const MIN_THUMBNAIL_SIDE_PX: u32 = 64;
/// Lowest card scale the preview setting permits, in percent.
pub const PREVIEW_SCALE_MIN_PERCENT: u16 = 60;
/// Highest card scale the preview setting permits, in percent.
pub const PREVIEW_SCALE_MAX_PERCENT: u16 = 200;
/// Longest sanitized window title kept in a preview card, in characters.
pub const MAX_PREVIEW_TITLE_CHARS: usize = 96;
/// Bound on queued shell commands; a full queue reports the host busy.
const COMMAND_QUEUE: usize = 16;
/// Bound on queued host events before the worker applies backpressure.
const EVENT_QUEUE: usize = 32;
/// Bound on events a single live poll drains before returning one.
const POLL_BATCH: usize = 32;

/// An opaque window identity minted by the preview host.
///
/// The shell passes it back in Show cards and action commands and never sees
/// or constructs a raw window handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PreviewWindowId(i64);

impl PreviewWindowId {
    /// Mint a deterministic opaque id for tests, scenes and fake hosts.
    ///
    /// This is a data-only fixture helper: it makes no OS call and the id never
    /// names a real window handle. Production ids are minted by the preview host
    /// from enumerated windows and stay opaque to the shell.
    #[must_use]
    pub const fn fixture(index: i64) -> Self {
        Self(index)
    }

    /// Wrap one raw source handle inside the platform crate only.
    pub(crate) const fn from_raw(raw: i64) -> Self {
        Self(raw)
    }

    /// The raw source handle for the production backend only.
    pub(crate) const fn raw(self) -> i64 {
        self.0
    }
}

/// How the picture area of a preview card is filled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewFallback {
    /// A live DWM thumbnail (a minimized window uses its last DWM frame).
    Thumbnail,
    /// No thumbnail is available; draw the app icon slot instead.
    Icon,
}

/// One preview window returned for an app group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewWindow {
    /// Opaque window identity used by cards and actions.
    pub id: PreviewWindowId,
    /// Group identity: packaged AUMID, lowercase executable path or pid.
    pub app: AppId,
    /// Sanitized, truncated window title.
    pub title: String,
    /// Whether the window is minimized.
    pub minimized: bool,
    /// Whether the card should show a DWM thumbnail or the icon fallback.
    pub fallback: PreviewFallback,
}

impl PreviewWindow {
    /// Build a deterministic non-live card window for tests, scenes and fakes.
    ///
    /// No OS call is made: the id is fixture-minted and the fallback is
    /// [`PreviewFallback::Thumbnail`]. Never pass a fixture window to the real
    /// host as a live action target.
    #[must_use]
    pub fn fixture(app: AppId, index: i64, title: &str) -> Self {
        Self {
            id: PreviewWindowId::fixture(index),
            app,
            title: String::from(title),
            minimized: false,
            fallback: PreviewFallback::Thumbnail,
        }
    }
}

/// The overlay chrome skin applied to preview cards by the shell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PreviewSkin {
    /// iOS / Haze glass chrome.
    #[default]
    Ios,
    /// Material popover chrome.
    Material,
    /// Haze sheet chrome.
    Haze,
    /// Nothing dot-matrix chrome.
    Nthing,
}

/// A desktop point in logical points (96 per inch).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PreviewPoint {
    /// Horizontal position in DIPs.
    pub x_dip: f32,
    /// Vertical position in DIPs.
    pub y_dip: f32,
}

/// A size in logical points (96 per inch).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PreviewSize {
    /// Width in DIPs.
    pub width_dip: f32,
    /// Height in DIPs.
    pub height_dip: f32,
}

/// A rectangle in logical points (96 per inch), exclusive right/bottom.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PreviewRect {
    /// Left edge in DIPs.
    pub left_dip: f32,
    /// Top edge in DIPs.
    pub top_dip: f32,
    /// Right edge in DIPs.
    pub right_dip: f32,
    /// Bottom edge in DIPs.
    pub bottom_dip: f32,
}

impl PreviewRect {
    /// Width in DIPs, never negative after normalization.
    #[must_use]
    pub fn width_dip(self) -> f32 {
        self.right_dip - self.left_dip
    }

    /// Height in DIPs, never negative after normalization.
    #[must_use]
    pub fn height_dip(self) -> f32 {
        self.bottom_dip - self.top_dip
    }

    /// Clamp every edge into the popup bounds, keeping the rect non-inverted.
    fn clamped(mut self, max_width_dip: f32, max_height_dip: f32) -> Self {
        let left = model::finite_clamped(self.left_dip, 0.0, max_width_dip);
        let top = model::finite_clamped(self.top_dip, 0.0, max_height_dip);
        self.left_dip = left;
        self.top_dip = top;
        self.right_dip = model::finite_clamped(self.right_dip, left, max_width_dip);
        self.bottom_dip = model::finite_clamped(self.bottom_dip, top, max_height_dip);
        self
    }
}

/// One preview card with its popup-local card and thumbnail hole rectangles.
#[derive(Clone, Debug, PartialEq)]
pub struct PreviewCard {
    /// The window whose thumbnail fills the hole.
    pub window: PreviewWindowId,
    /// Whole card rectangle in popup-local DIPs.
    pub card: PreviewRect,
    /// Thumbnail hole rectangle in popup-local DIPs.
    pub hole: PreviewRect,
}

/// The complete popup presentation sent with Show and Move.
#[derive(Clone, Debug, PartialEq)]
pub struct PreviewCardSpec {
    /// Top-left corner of the popup on the desktop, in DIPs.
    pub origin: PreviewPoint,
    /// Popup size in DIPs.
    pub size: PreviewSize,
    /// Cards in row-major layout order, capped at [`MAX_PREVIEW_WINDOWS`].
    pub cards: Vec<PreviewCard>,
    /// Card scale in percent, clamped to 60..=200.
    pub scale_percent: u16,
    /// Overlay chrome skin chosen by the active theme.
    pub skin: PreviewSkin,
}

impl PreviewCardSpec {
    /// Return a clamped copy safe to hand to the native backend.
    ///
    /// The scale is clamped to 60..=200 percent, card count is capped at 18,
    /// non-finite coordinates become zero, and every card and hole rectangle
    /// is clamped into the popup bounds.
    #[must_use]
    pub fn normalized(mut self) -> Self {
        self.scale_percent = self
            .scale_percent
            .clamp(PREVIEW_SCALE_MIN_PERCENT, PREVIEW_SCALE_MAX_PERCENT);
        self.origin = PreviewPoint {
            x_dip: model::finite_origin(self.origin.x_dip),
            y_dip: model::finite_origin(self.origin.y_dip),
        };
        self.size = PreviewSize {
            width_dip: model::finite_size(self.size.width_dip),
            height_dip: model::finite_size(self.size.height_dip),
        };
        self.cards.truncate(MAX_PREVIEW_WINDOWS);
        let max_width = self.size.width_dip;
        let max_height = self.size.height_dip;
        for card in &mut self.cards {
            card.card = card.card.clamped(max_width, max_height);
            card.hole = card.hole.clamped(max_width, max_height);
        }
        self
    }
}

/// A request handled by the preview host.
#[derive(Clone, Debug, PartialEq)]
pub enum PreviewCommand {
    /// Enumerate eligible windows for one app group; registers nothing.
    QueryWindows {
        /// The app group identity to preview.
        app: AppId,
    },
    /// Show the popup with these cards and register their thumbnails.
    Show(PreviewCardSpec),
    /// Move or update the visible popup without re-querying windows.
    Move(PreviewCardSpec),
    /// Hide the popup and unregister every thumbnail.
    Hide,
    /// Verify the window still belongs to its app and is visible, then close.
    CloseWindow {
        /// The opaque window identity from a shown card.
        hwnd: PreviewWindowId,
    },
    /// Activate one shown window through the verified focus pipeline.
    ActivateWindow {
        /// The opaque window identity from a shown card.
        hwnd: PreviewWindowId,
    },
    /// Stop the worker and release every native resource.
    Shutdown,
}

/// One event reported by the preview host or injected by a test fake.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PreviewEvent {
    /// The answer to one [`PreviewCommand::QueryWindows`] or a fallback update.
    Windows {
        /// The queried app group.
        app: AppId,
        /// Windows in enumeration order, capped at [`MAX_PREVIEW_WINDOWS`].
        windows: Vec<PreviewWindow>,
        /// Matching windows beyond the cap, shown as an overflow count.
        overflow: usize,
    },
    /// The pointer entered the popup rectangle while shown.
    PointerEnteredPopup,
    /// The pointer left the popup rectangle while shown.
    PointerLeftPopup,
    /// A pointer recheck result while the popup is shown.
    PointerRecheck {
        /// The shown app whose window is under the pointer, when any.
        over_app: Option<AppId>,
        /// Whether the pointer is inside the popup rectangle.
        over_popup: bool,
    },
    /// A card body was clicked; the shell normally sends ActivateWindow.
    WindowClicked {
        /// The clicked card's window.
        hwnd: PreviewWindowId,
    },
    /// A card close control was clicked; the shell sends CloseWindow.
    WindowCloseRequested {
        /// The card's window.
        hwnd: PreviewWindowId,
    },
    /// A card was middle-clicked; middle-close is shell-policy only.
    WindowMiddleClicked {
        /// The middle-clicked card's window.
        hwnd: PreviewWindowId,
    },
    /// A window action failed; the shell shows an honest notice.
    ActionFailed {
        /// Bounded sanitized failure sentence.
        reason: String,
    },
    /// The host could not be created, read or updated.
    HostUnavailable {
        /// Bounded sanitized failure sentence.
        reason: String,
    },
}

/// Why a preview host command or startup failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PreviewHostError {
    /// The worker thread could not start.
    Spawn(String),
    /// The host is busy, stopped or cannot serve the request.
    HostUnavailable(String),
}

impl fmt::Display for PreviewHostError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn(reason) => write!(formatter, "preview host could not start: {reason}"),
            Self::HostUnavailable(reason) => {
                write!(formatter, "preview host unavailable: {reason}")
            }
        }
    }
}

impl std::error::Error for PreviewHostError {}

impl PreviewHostError {
    /// A typed unavailable reason.
    #[must_use]
    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self::HostUnavailable(reason.into())
    }
}

/// The shell-facing seam of the preview host.
pub trait PreviewHost {
    /// Queue one command; returns a typed error when the host is unavailable.
    ///
    /// # Errors
    ///
    /// Returns [`PreviewHostError::HostUnavailable`] when the host is busy,
    /// stopped or explicitly reports itself unavailable.
    fn send(&mut self, command: PreviewCommand) -> Result<(), PreviewHostError>;

    /// Take the next event, if one is queued, without blocking.
    fn poll(&mut self) -> Option<PreviewEvent>;
}

/// The window list returned for one app group query.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct WindowQuery {
    /// Windows in enumeration order, capped at [`MAX_PREVIEW_WINDOWS`].
    pub(crate) windows: Vec<PreviewWindow>,
    /// Matching windows beyond the cap.
    pub(crate) overflow: usize,
}

/// Handle to the live worker thread, safe to poll from the UI thread.
///
/// Sending and polling only touch bounded channels; every window, DWM and
/// activation call stays on the worker thread.
pub struct LivePreviewHost {
    /// Bounded command sender to the worker.
    commands: SyncSender<PreviewCommand>,
    /// Bounded event receiver from the worker.
    events: Receiver<PreviewEvent>,
    /// Whether a stopped worker was already reported as unavailable.
    disconnect_reported: bool,
    /// Events drained from the channel but not yet returned.
    pending: std::collections::VecDeque<PreviewEvent>,
}

impl fmt::Debug for LivePreviewHost {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LivePreviewHost")
            .field("queued", &self.pending.len())
            .field("disconnect_reported", &self.disconnect_reported)
            .finish()
    }
}

impl LivePreviewHost {
    /// Wrap the bounded channels of one spawned preview worker.
    pub(crate) fn from_channels(
        commands: SyncSender<PreviewCommand>,
        events: Receiver<PreviewEvent>,
    ) -> Self {
        Self {
            commands,
            events,
            disconnect_reported: false,
            pending: std::collections::VecDeque::new(),
        }
    }
}

impl PreviewHost for LivePreviewHost {
    fn send(&mut self, command: PreviewCommand) -> Result<(), PreviewHostError> {
        match self.commands.try_send(command) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_)) => {
                Err(PreviewHostError::unavailable("the preview host is busy"))
            }
            Err(TrySendError::Disconnected(_)) => Err(PreviewHostError::unavailable(
                "the preview host has stopped",
            )),
        }
    }

    fn poll(&mut self) -> Option<PreviewEvent> {
        if let Some(event) = self.pending.pop_front() {
            return Some(event);
        }
        if self.disconnect_reported {
            return None;
        }
        for _ in 0..POLL_BATCH {
            match self.events.try_recv() {
                Ok(event) => self.pending.push_back(event),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.disconnect_reported = true;
                    self.pending.push_back(PreviewEvent::HostUnavailable {
                        reason: String::from("the preview host has stopped"),
                    });
                    break;
                }
            }
        }
        self.pending.pop_front()
    }
}

/// Start the live preview worker with the native thumbHost backend.
///
/// The worker thread owns the popup window, DWM registrations and window
/// action calls. It is created only by the live application, never by tests
/// or headless scenes.
///
/// # Errors
///
/// Returns [`PreviewHostError::Spawn`] when the worker thread cannot start.
pub fn spawn() -> Result<LivePreviewHost, PreviewHostError> {
    let (command_tx, event_rx) = spawn_channels()?;
    Ok(LivePreviewHost::from_channels(command_tx, event_rx))
}

/// Spawn the live preview worker and return its bounded command and event channels.
///
/// The application keeps the command sender on its bar surfaces and drains the
/// event receiver on a dedicated bridge thread that forwards events into the
/// preview state; both queues stay bounded. Live only: tests never call this.
///
/// # Errors
///
/// Returns [`PreviewHostError::Spawn`] when the worker thread cannot start.
pub fn spawn_channels()
-> Result<(SyncSender<PreviewCommand>, Receiver<PreviewEvent>), PreviewHostError> {
    let (command_tx, command_rx) = mpsc::sync_channel(COMMAND_QUEUE);
    let (event_tx, event_rx) = mpsc::sync_channel(EVENT_QUEUE);
    std::thread::Builder::new()
        .name(String::from("openotch-preview"))
        .spawn(move || real::run(command_rx, event_tx))
        .map_err(|error| {
            PreviewHostError::Spawn(format!("the preview host thread could not start: {error}"))
        })?;
    Ok((command_tx, event_rx))
}
