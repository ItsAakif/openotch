//! Haze (PixelPerch) quick-settings skin: neutral frosted glass and live accent.
//!
//! The shared control-centre body never matches a theme; it asks this module
//! whether the panel tokens belong to the Haze Sheet family, then swaps only
//! the surface and ink tokens so every control, key and action stays shared.

use openotch_ui::haze_tokens;
use openotch_ui::theme::{PanelStyle, PanelTokens};

/// Whether `panel` belongs to the Haze sheet family (neutral glass).
pub(super) fn is_haze(panel: &PanelTokens) -> bool {
    panel.style == PanelStyle::Sheet
}

/// The Haze quick tile corner radius.
pub(super) const TILE_RADIUS: f32 = haze_tokens::TILE_RADIUS;

/// Wrap the Haze quick-settings body in the neutral frosted-glass panel.
///
/// The shared shell paints the panel surface; this frame pins a rounded
/// gradient backdrop to the full panel and returns the scrolled body above it.
pub(super) fn frame(
    panel: &openotch_ui::theme::PanelTokens,
    body: openotch_ui::rune::El,
) -> openotch_ui::rune::El {
    use openotch_ui::rune::{col, el};
    let inset = -panel.padding;
    col()
        .key("control-haze-frame")
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(
            col()
                .pin(Some(inset), Some(inset), Some(inset), Some(inset))
                .radius(panel.radius)
                .fill(haze_tokens::PANEL_BASE)
                .gradient(haze_tokens::PANEL_TOP, haze_tokens::PANEL_BOTTOM)
                .border_gradient(panel.rim, haze_tokens::RIM_TOP, haze_tokens::RIM_BOTTOM)
                .child(
                    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .clip_rounded(panel.radius)
                        .child(openotch_ui::grain::grain_layer().pin(
                            Some(0.0),
                            Some(0.0),
                            Some(0.0),
                            Some(0.0),
                        )),
                ),
        )
        .child(body)
}
