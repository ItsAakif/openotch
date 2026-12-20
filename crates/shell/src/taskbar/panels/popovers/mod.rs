//! The floating popover cards above the bar: preview, jump menu and bar menu.

mod account;
mod menu;
mod preview;

pub(crate) use account::account_menu;
#[cfg(test)]
pub(crate) use menu::app_menu_geometry;
pub(crate) use menu::{context_menu, jump_menu};
pub(crate) use preview::preview;

use openotch_ui::rune::Color;
use openotch_ui::theme::BarTokens;

use super::super::view::menu_fill;

/// The opaque popover fill: the token role, or the bar's measured menu fill.
pub(super) fn popover_fill(bar: &BarTokens, surface: Option<Color>) -> Color {
    surface.unwrap_or_else(|| menu_fill(bar))
}
