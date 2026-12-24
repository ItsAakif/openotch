//! The shared panel layers above the Nothing capsules.
//!
//! Every layer is a display-coordinate sibling of the capsules: the shared
//! panel host paints open flyouts, the shared power menu floats above Start's
//! footer, and the jump menu and window preview anchor to the app plates.
//! Trailing popups (Quick Settings, notifications, calendar and tray overflow)
//! align to the display's right edge above the tray capsule; Start stays left
//! and Overflow centered. Nothing here matches a theme or paints a second
//! panel skin.

use openotch_ui::rune::El;
use openotch_ui::theme::BarTokens;

use crate::taskbar::BarState;
use crate::taskbar::flyout::FlyoutKind;
use crate::taskbar::geometry::Rect;
use crate::taskbar::panels::{self, PanelAlign, PanelHost};
use crate::taskbar::power_menu;

use super::super::app_plan;
use super::{anchors, panel_anchor};

/// The full display rectangle in points for this bar state.
fn display_rect(state: &BarState) -> Rect {
    let width = if state.bar_width.is_finite() && state.bar_width > 0.0 {
        state.bar_width
    } else {
        openotch_ui::tokens::BAR_WIDTH
    };
    let height = if state.bar_height.is_finite() && state.bar_height > 0.0 {
        state.bar_height
    } else {
        openotch_ui::tokens::BAR_ISLAND_WINDOW_HEIGHT
    };
    Rect::new(0.0, 0.0, width, height)
}

/// The panel host for the open flyout, anchored at a capsule top edge.
///
/// Start and Spotlight use the app capsule top (486 at the 540 pt floor) so
/// their room is the full 478/658/682 rather than five points less from the
/// centred 36 pt plate. Overflow centres on its overflow plate in the app
/// capsule; Quick Settings, notifications, calendar and tray overflow anchor
/// to the tray capsule and mark the host trailing so they align to the display
/// right edge.
pub(crate) fn panel_host(state: &BarState, _bar: &BarTokens) -> Option<PanelHost> {
    let kind = state.flyout.kind()?;
    let display = display_rect(state);
    let bar = crate::taskbar::dock_scale::nothing_bar_tokens(state);
    let layout = anchors(state, &bar);
    let capsule_y = layout.capsule.y;
    let (anchor, align) = match kind {
        // Nothing's Start panel centres on the display instead of the Start
        // plate; Spotlight and Overflow keep their target anchors.
        FlyoutKind::Start => (
            panel_anchor(layout.start, capsule_y),
            PanelAlign::DisplayCentered,
        ),
        FlyoutKind::Spotlight => (panel_anchor(layout.search, capsule_y), PanelAlign::Center),
        FlyoutKind::Overflow => (
            panel_anchor(layout.overflow.unwrap_or(layout.capsule), capsule_y),
            PanelAlign::Center,
        ),
        FlyoutKind::QuickSettings
        | FlyoutKind::Notifications
        | FlyoutKind::Calendar
        | FlyoutKind::TrayOverflow => (
            panel_anchor(layout.tray_capsule, capsule_y),
            PanelAlign::Trailing,
        ),
        FlyoutKind::Clipboard => (panel_anchor(layout.capsule, capsule_y), PanelAlign::Center),
    };
    Some(PanelHost {
        display,
        anchor,
        inset_x: 0.0,
        align,
    })
}

/// The display-local x centre of one visible app plate, when it is on the bar.
#[must_use]
pub(crate) fn app_plate_centre(state: &BarState, _bar: &BarTokens, index: usize) -> Option<f32> {
    let bar = crate::taskbar::dock_scale::nothing_bar_tokens(state);
    let (visible, _) = app_plan(state);
    let slot = visible.iter().position(|&candidate| candidate == index)?;
    let layout = anchors(state, &bar);
    let search_advance = if layout.search.width > 0.0 {
        bar.gap + layout.search.width
    } else {
        0.0
    };
    Some(
        layout.start.right()
            + search_advance
            + bar.gap
            + slot as f32 * (bar.gap + bar.tile_size)
            + bar.tile_size / 2.0,
    )
}

/// The display-local rectangle of one visible app plate in the app capsule.
///
/// The plate's top edge is the app capsule's top edge, so the hover preview
/// anchors above the Nothing app capsule rather than the whole display or the
/// right-hand tray capsule.
#[must_use]
pub(crate) fn app_plate_rect(state: &BarState, bar: &BarTokens, index: usize) -> Option<Rect> {
    let scaled = crate::taskbar::dock_scale::nothing_bar_tokens(state);
    let centre = app_plate_centre(state, bar, index)?;
    let layout = anchors(state, &scaled);
    Some(Rect::new(
        centre - scaled.tile_size * 0.5,
        layout.capsule.y,
        scaled.tile_size,
        scaled.height,
    ))
}

/// The hovered app plate's centre and the capsule top for the preview card.
fn preview_anchor(state: &BarState, bar: &BarTokens) -> Option<(f32, f32)> {
    let index = super::super::hovered_app_index(state)?;
    let centre = app_plate_centre(state, bar, index)?;
    let layout = anchors(state, bar);
    Some((centre, layout.capsule.y))
}

/// The shared layers above the capsule, in paint order.
pub(crate) fn layers(state: &BarState, bar: &BarTokens) -> Vec<El> {
    let panel_tokens = state.tokens().panel();
    let mut layers = Vec::new();
    if let Some(host) = panel_host(state, bar) {
        if let Some(panel) = panels::panel(state, bar, &host) {
            layers.push(panel);
        }
        if let Some(power) = power_menu::power_menu(state, bar, &panel_tokens, &host) {
            layers.push(power);
        }
        if let Some(account) = panels::account_menu(state, bar, &panel_tokens, &host) {
            layers.push(account);
        }
    }
    let capsule_y = anchors(state, bar).capsule.y;
    if let Some(menu_state) = state.menu.as_ref()
        && let Some(menu) = panels::jump_menu(state, bar, &panel_tokens, menu_state.x, capsule_y)
    {
        layers.push(menu);
    }
    if crate::taskbar::preview::proxy_preview_allowed(state)
        && let Some((x, y)) = preview_anchor(state, bar)
        && let Some(preview) = panels::preview(state, bar, &panel_tokens, x, y)
    {
        layers.push(preview);
    }
    layers
}
