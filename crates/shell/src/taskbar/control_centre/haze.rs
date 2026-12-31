//! Haze (PixelPerch) quick-settings skin: neutral frosted glass and live accent.
//!
//! The shared control-centre body never matches a theme; it asks this module
//! whether the panel tokens belong to the Haze Sheet family, then swaps only
//! the surface and ink tokens so every control, key and action stays shared.

use openotch_ui::glass::{glass_surface, haze, sheen};
use openotch_ui::haze_tokens;
use openotch_ui::theme::{PanelStyle, PanelTokens};
use openotch_ui::tokens;

/// Whether `panel` belongs to the Haze sheet family (neutral glass).
pub(super) fn is_haze(panel: &PanelTokens) -> bool {
    panel.style == PanelStyle::Sheet
}

/// The Haze quick tile corner radius.
pub(super) const TILE_RADIUS: f32 = haze_tokens::TILE_RADIUS;

/// Wrap the Haze quick-settings body in the one flush frosted-glass sheet.
///
/// The shared shell leaves the surface to this frame so the panel silhouette
/// is painted once: the glass backdrop pins to the full panel (the shell has
/// no padding for Haze Quick Settings), and the scrolled body sits inside the
/// panel padding above it. Native host blur is requested when the window
/// supports it and the headless fixture blur frosts the scene wallpaper.
pub(super) fn frame(
    panel: &PanelTokens,
    body: openotch_ui::rune::El,
    native: bool,
    fixture_blur: f32,
) -> openotch_ui::rune::El {
    use openotch_ui::rune::col;
    let recipe = haze::glass();
    let mut backdrop = glass_surface(
        col()
            .key("control-haze-glass")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)),
        &recipe,
        native,
        fixture_blur,
    )
    .radius(panel.radius);
    if panel.crown {
        backdrop = backdrop.box_shadow(tokens::PANEL_CROWN_LIGHT);
    }
    let backdrop = backdrop.child(sheen(panel.radius, recipe.sheen));
    col()
        .key("control-haze-frame")
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(backdrop)
        .child(
            col()
                .w_full()
                .h_full()
                .min_h(0.0)
                .padding(panel.padding)
                .gap(0.0)
                .child(body),
        )
}
