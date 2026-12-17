//! The shared panel layers above the Nothing capsule.
//!
//! Every layer is a display-coordinate sibling of the capsule: the shared
//! panel host paints open flyouts, the shared power menu floats above Start's
//! footer, and the jump menu and window preview anchor to the app plates.
//! Nothing here matches a theme or paints a second panel skin.

use openotch_ui::rune::El;
use openotch_ui::theme::BarTokens;

use crate::taskbar::BarState;
use crate::taskbar::flyout::FlyoutKind;
use crate::taskbar::geometry::Rect;
use crate::taskbar::panels::{self, PanelHost};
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

/// The panel host for the open flyout, anchored at the capsule top edge.
///
/// Start and Spotlight use the capsule top above their own plates (480 at the
/// 540 pt floor) so their room is the full 472/652/676 rather than six points
/// less from the centred 40 pt plate. Status, bell, clock and overflow keep the
/// target's x, while the y always sits on the capsule top.
pub(crate) fn panel_host(state: &BarState, bar: &BarTokens) -> Option<PanelHost> {
    let kind = state.flyout.kind()?;
    let display = display_rect(state);
    let layout = anchors(state, bar);
    let stored = state.flyout.anchor().unwrap_or(layout.capsule);
    let anchor = match kind {
        FlyoutKind::Start => panel_anchor(layout.start, layout.capsule.y),
        FlyoutKind::Spotlight => panel_anchor(layout.search, layout.capsule.y),
        FlyoutKind::Overflow => {
            panel_anchor(layout.overflow.unwrap_or(layout.capsule), layout.capsule.y)
        }
        FlyoutKind::TrayOverflow => panel_anchor(layout.chevron, layout.capsule.y),
        FlyoutKind::QuickSettings | FlyoutKind::Notifications | FlyoutKind::Calendar => {
            panel_anchor(stored, layout.capsule.y)
        }
        FlyoutKind::Clipboard => panel_anchor(layout.capsule, layout.capsule.y),
    };
    Some(PanelHost {
        display,
        anchor,
        inset_x: 0.0,
    })
}

/// The display-local x centre of one visible app plate, when it is on the bar.
#[must_use]
pub(crate) fn app_plate_centre(state: &BarState, bar: &BarTokens, index: usize) -> Option<f32> {
    let (visible, _) = app_plan(state);
    let slot = visible.iter().position(|&candidate| candidate == index)?;
    let layout = anchors(state, bar);
    Some(
        layout.search.right()
            + bar.gap
            + slot as f32 * (bar.gap + bar.tile_size)
            + bar.tile_size / 2.0,
    )
}

/// The hovered app plate's centre and the capsule top for the preview card.
fn preview_anchor(state: &BarState, bar: &BarTokens) -> Option<(f32, f32)> {
    let index = state.hovered?;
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
    if let Some((x, y)) = preview_anchor(state, bar)
        && let Some(preview) = panels::preview(state, bar, &panel_tokens, x, y)
    {
        layers.push(preview);
    }
    layers
}
