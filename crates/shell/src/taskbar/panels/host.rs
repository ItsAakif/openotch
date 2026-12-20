//! The shared panel host placement and sizing.
//!
//! A host carries the display, the anchor plate or target and the horizontal
//! inset the left-island panels use. Every panel kind is placed and sized from
//! this one value, so island and non-island themes share the same room clamp.

use openotch_ui::theme::PanelTokens;
use openotch_ui::tokens;

use super::super::BarState;
use super::super::flyout::{FlyoutKind, FlyoutState};
use super::super::geometry::{Rect, Size};
use super::overflow;

/// How a host places the trailing tray, clock and status panels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PanelAlign {
    /// Centre the flyout over its anchor target.
    Center,
    /// Centre the flyout on the safe display instead of its anchor target.
    DisplayCentered,
    /// Align the flyout's right edge to the safe display's trailing edge.
    Trailing,
}

/// The display, anchor, horizontal inset and trailing alignment a panel host
/// paints into.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PanelHost {
    /// The full display rectangle in points.
    pub display: Rect,
    /// The plate or target rectangle the panel anchors to, in display coords.
    pub anchor: Rect,
    /// Horizontal offset added to the anchor x for Start and Spotlight.
    pub inset_x: f32,
    /// Trailing popups align to the display edge instead of centring.
    pub align: PanelAlign,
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
    let trailing_kind = matches!(
        kind,
        FlyoutKind::QuickSettings
            | FlyoutKind::Notifications
            | FlyoutKind::Calendar
            | FlyoutKind::TrayOverflow
    );
    match kind {
        FlyoutKind::Start | FlyoutKind::Spotlight => {
            let requested = if host.align == PanelAlign::DisplayCentered {
                safe_display.center_x() - size.width / 2.0
            } else {
                anchor.x + host.inset_x
            };
            let x = requested.clamp(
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
        _ if trailing_kind && host.align == PanelAlign::Trailing => {
            FlyoutState::anchor_for_trailing(
                safe_display,
                size,
                anchor,
                tokens::BAR_PANEL_ANCHOR_GAP,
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
            super::super::control_centre::panel_height(state, panel, room),
        ),
        FlyoutKind::Spotlight => (
            panel.search_width,
            super::super::search::panel_height(state, panel, room),
        ),
        FlyoutKind::Notifications | FlyoutKind::Calendar => (
            panel.centre_width,
            super::super::notification_centre::centre_height(state, panel, room),
        ),
        FlyoutKind::Overflow => (
            panel.overflow_width,
            overflow::overflow_height(state, panel, host.anchor.width, room),
        ),
        FlyoutKind::TrayOverflow => (
            panel.tray_overflow.width,
            super::tray_overflow::tray_overflow_height(state, panel, room),
        ),
    };
    (width.min(room.width), height.min(room.height))
}
