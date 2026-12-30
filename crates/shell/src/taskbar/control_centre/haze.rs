//! Haze (PixelPerch) quick-settings skin: neutral frosted glass and live accent.
//!
//! The shared control-centre body never matches a theme; it asks this module
//! whether the panel tokens belong to the Haze Sheet family, then swaps only
//! the surface and ink tokens so every control, key and action stays shared.

use openotch_ui::glass::{glass_surface, haze, sheen};
use openotch_ui::haze_tokens;
use openotch_ui::theme::{PanelStyle, PanelTokens};

/// Whether `panel` belongs to the Haze sheet family (neutral glass).
pub(super) fn is_haze(panel: &PanelTokens) -> bool {
    panel.style == PanelStyle::Sheet
}

/// The Haze quick tile corner radius.
pub(super) const TILE_RADIUS: f32 = haze_tokens::TILE_RADIUS;

/// Wrap the Haze quick-settings body in the frosted-glass panel.
///
/// The shared shell paints the panel surface; this frame pins a rounded glass
/// backdrop to the full panel and returns the scrolled body above it. Native
/// host blur is requested when the window supports it and the headless fixture
/// blur frosts the scene wallpaper, so the cards above sit on real glass.
pub(super) fn frame(
    panel: &openotch_ui::theme::PanelTokens,
    body: openotch_ui::rune::El,
    native: bool,
    fixture_blur: f32,
) -> openotch_ui::rune::El {
    use openotch_ui::rune::col;
    let inset = -panel.padding;
    let recipe = haze::glass();
    let backdrop = glass_surface(
        col()
            .key("control-haze-glass")
            .pin(Some(inset), Some(inset), Some(inset), Some(inset)),
        &recipe,
        native,
        fixture_blur,
    )
    .radius(panel.radius)
    .child(sheen(panel.radius, recipe.sheen));
    col()
        .key("control-haze-frame")
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(backdrop)
        .child(body)
}
