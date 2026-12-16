//! The shared panel host placement and sizing.
//!
//! A host carries the display, the anchor plate or target and the horizontal
//! inset the left-island panels use. Every panel kind is placed and sized from
//! this one value, so island and non-island themes share the same room clamp.

use openotch_ui::theme::{CentreLayout, PanelTokens};
use openotch_ui::tokens;

use super::super::BarState;
use super::super::flyout::{FlyoutKind, FlyoutState};
use super::super::geometry::{Rect, Size};
use super::{centre, overflow};

/// The display, anchor and horizontal inset a panel host paints into.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PanelHost {
    /// The full display rectangle in points.
    pub display: Rect,
    /// The plate or target rectangle the panel anchors to, in display coords.
    pub anchor: Rect,
    /// Horizontal offset added to the anchor x for Start and Spotlight.
    pub inset_x: f32,
}

/// The room a flyout panel may occupy above its anchor.
///
/// Computed once per panel from the anchor and the safe display area so every
/// height planner clamps to the same runtime room instead of a fixed overlay
/// constant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PanelRoom {
    /// Maximum panel width inside the safe display area, in points.
    pub width: f32,
    /// Maximum panel height above the anchor, in points.
    pub height: f32,
}

/// The display area held one island margin inside the overlay edges.
pub(crate) fn panel_display(display: Rect) -> Rect {
    let inset = tokens::BAR_ISLAND_MARGIN;
    Rect::new(
        display.x + inset,
        display.y,
        (display.width - inset * 2.0).max(1.0),
        display.height,
    )
}

/// The panel room above an anchor inside the safe display area.
pub(crate) fn panel_room(anchor: Rect, safe_display: Rect) -> PanelRoom {
    PanelRoom {
        width: safe_display.width,
        height: (anchor.y - tokens::BAR_PANEL_ANCHOR_GAP - safe_display.y).max(1.0),
    }
}

/// Place a panel of size for a flyout kind inside the safe display.
pub(crate) fn anchor_for_kind(
    kind: FlyoutKind,
    safe_display: Rect,
    size: Size,
    host: &PanelHost,
) -> Rect {
    let anchor = host.anchor;
    match kind {
        FlyoutKind::Start | FlyoutKind::Spotlight => {
            let x = (anchor.x + host.inset_x).clamp(
                safe_display.x,
                (safe_display.right() - size.width).max(safe_display.x),
            );
            Rect::new(
                x,
                anchor.y - tokens::BAR_PANEL_ANCHOR_GAP - size.height,
                size.width,
                size.height,
            )
        }
        _ => FlyoutState::anchor_for(safe_display, size, anchor, tokens::BAR_PANEL_ANCHOR_GAP),
    }
}

/// The placed Start panel rectangle for the current host and state.
pub(crate) fn start_panel_rect(state: &BarState, panel: &PanelTokens, host: &PanelHost) -> Rect {
    let safe = panel_display(host.display);
    let room = panel_room(host.anchor, safe);
    let (width, height) = panel_size(state, panel, FlyoutKind::Start, host, room);
    anchor_for_kind(FlyoutKind::Start, safe, Size { width, height }, host)
}

/// The measured panel size for one flyout, clamped to its runtime room.
pub(crate) fn panel_size(
    state: &BarState,
    panel: &PanelTokens,
    kind: FlyoutKind,
    host: &PanelHost,
    room: PanelRoom,
) -> (f32, f32) {
    let (width, height) = match kind {
        FlyoutKind::Start => (
            panel.start_width,
            super::super::start::panel_height(state, panel, room),
        ),
        FlyoutKind::Clipboard => (tokens::BAR_PANEL_WIDTH, tokens::BAR_PANEL_HEIGHT),
        FlyoutKind::QuickSettings => (
            panel.control_width,
            super::super::control_centre::panel_height(panel, room),
        ),
        FlyoutKind::Spotlight => (
            panel.search_width,
            super::super::search::panel_height(state, panel, room),
        ),
        FlyoutKind::Notifications if panel.centre_layout == CentreLayout::Combined => (
            panel.centre_width,
            super::super::notification_centre::centre_height(state, panel, room),
        ),
        FlyoutKind::Calendar if panel.centre_layout == CentreLayout::Combined => (
            panel.centre_width,
            super::super::notification_centre::centre_height(state, panel, room),
        ),
        FlyoutKind::Notifications => (
            panel.notifications_width,
            centre::notifications_height(state, panel, room),
        ),
        FlyoutKind::Calendar => (panel.calendar_width, panel.calendar_height.min(room.height)),
        FlyoutKind::Overflow => (
            panel.overflow_width,
            overflow::overflow_height(state, panel, host.anchor.width, room),
        ),
    };
    (width.min(room.width), height.min(room.height))
}
