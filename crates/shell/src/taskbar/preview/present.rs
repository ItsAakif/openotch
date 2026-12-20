//! Resolved preview presentation shared by the overlay, host and tests.

use openotch_platform::preview::{PreviewCardSpec, PreviewWindow};
use openotch_platform::taskbar::AppId;
use openotch_ui::rune::Color;
use openotch_ui::theme::{BarTokens, PreviewTokens, Theme, ThemeTokens};
use openotch_ui::tokens;

use super::super::BarState;
use super::super::geometry::Rect;
use super::layout::{PreviewLayout, layout_preview_aspects, platform_skin};
use super::model::{PreviewSettings, PreviewWindows};

/// The last hovered running app target recorded by a theme view.
#[derive(Clone, Debug, PartialEq)]
pub struct PreviewHoverTarget {
    /// The hovered app group.
    pub app: AppId,
    /// Bar-window-local target rectangle whose centre and top anchor the popup.
    ///
    /// Live bar overlays are bottom-pinned windows whose origin is far below
    /// the display top; the presentation adds `window_origin_x/y` to reach
    /// display-local points. Headless scenes keep a zero origin.
    pub rect: Rect,
}

/// One fully resolved preview handed to the Rune overlay controller.
#[derive(Clone, Debug)]
pub struct PreviewPresentation {
    /// The displayed app group.
    pub app: AppId,
    /// Window list including loading/empty/unavailable status.
    pub windows: PreviewWindows,
    /// Pure popup-local card grid layout.
    pub layout: PreviewLayout,
    /// Platform card specification sent with Show and Move.
    pub spec: PreviewCardSpec,
    /// Active theme whose preview tokens the overlay draws with.
    pub theme: Theme,
    /// Complete theme tokens for the active surface accent.
    pub tokens: ThemeTokens,
    /// Settings applied to this presentation.
    pub settings: PreviewSettings,
    /// Anchor centre x in display-local DIPs.
    pub anchor_x: f32,
    /// Anchor top y in display-local DIPs.
    pub anchor_y: f32,
}

/// The opaque popover fill for preview cards: the token role, or the bar's
/// measured menu fill. Shared by the Rune overlay and the proxy card.
#[must_use]
pub fn preview_fill(bar: &BarTokens, tokens: &PreviewTokens) -> Color {
    let fallback = super::super::view::menu_fill(bar);
    tokens.surface.unwrap_or(fallback)
}

/// Whether the legacy in-bar preview proxy may paint for this state.
///
/// A live preview overlay controller owns the single live representation:
/// the native thumbnails stay transparent behind the Rune overlay, so the
/// in-bar proxy is suppressed while the controller is attached. Headless
/// scenes and tests without a controller keep the proxy unchanged.
#[must_use]
pub fn proxy_preview_allowed(state: &BarState) -> bool {
    state.preview_overlay.is_none()
}

/// The logical display width in DIPs, falling back to the bar canvas.
fn display_width(state: &BarState) -> f32 {
    if state.display_width.is_finite() && state.display_width > 0.0 {
        state.display_width
    } else if state.bar_width.is_finite() && state.bar_width > 0.0 {
        state.bar_width
    } else {
        tokens::BAR_WIDTH
    }
}

/// The logical display height in DIPs, falling back to the bar canvas.
fn display_height(state: &BarState) -> f32 {
    if state.display_height.is_finite() && state.display_height > 0.0 {
        state.display_height
    } else if state.bar_height.is_finite() && state.bar_height > 0.0 {
        state.bar_height
    } else {
        tokens::BAR_ISLAND_WINDOW_HEIGHT
    }
}

/// The display-local bounds previews clamp inside for this bar state.
///
/// Live surfaces carry the host display's logical size; headless scenes leave
/// the display fields zero so their full canvas is the clamp rectangle.
#[must_use]
pub fn display_bounds(state: &BarState) -> Rect {
    Rect::new(0.0, 0.0, display_width(state), display_height(state))
}

/// Translate one bar-window-local rectangle into display-local DIPs.
///
/// The bar overlay is a bottom-pinned window: its local origin sits at
/// `(window_origin_x, window_origin_y)` on the display, so a target recorded by
/// a theme view needs that origin added before the popup clamps against
/// [`display_bounds`].
#[must_use]
pub fn display_target_rect(state: &BarState, target: Rect) -> Rect {
    let origin_x = if state.window_origin_x.is_finite() {
        state.window_origin_x
    } else {
        0.0
    };
    let origin_y = if state.window_origin_y.is_finite() {
        state.window_origin_y
    } else {
        0.0
    };
    Rect::new(
        target.x + origin_x,
        target.y + origin_y,
        target.width,
        target.height,
    )
}

/// Resolve the popup anchor above one hovered target, clamped to the display.
///
/// The returned point is the target's centre x and top edge y; the pure layout
/// then places the popup one anchor gap above it and clamps the popup inside
/// the bounds.
#[must_use]
pub fn anchor_for(target: Rect, bounds: Rect) -> (f32, f32) {
    let centre = target.x + target.width * 0.5;
    let x = if centre.is_finite() {
        centre.clamp(bounds.x, bounds.right())
    } else {
        bounds.center_x()
    };
    let y = if target.y.is_finite() {
        target.y.clamp(bounds.y, bounds.bottom())
    } else {
        bounds.bottom()
    };
    (x, y)
}

/// Build the overlay presentation for the currently displayed preview, if any.
///
/// The anchor comes from the target rectangle recorded by the hovered theme
/// view; states without a recorded target (pure state tests and headless
/// fixtures) fall back to the display's bottom centre.
#[must_use]
pub fn presentation_for(state: &BarState) -> Option<PreviewPresentation> {
    let app = state.preview_state.displayed_app()?.clone();
    let windows = state.preview_state.displayed_windows()?.clone();
    let settings = state.preview_settings.normalized();
    let theme_tokens = state.tokens();
    let preview_tokens = theme_tokens.panel().preview;
    let bounds = display_bounds(state);
    let target = state
        .preview_hover
        .as_ref()
        .filter(|hover| hover.app == app)
        .or(state.preview_hover.as_ref())
        .map_or_else(
            || Rect::new(bounds.center_x(), bounds.bottom(), 0.0, 0.0),
            |hover| display_target_rect(state, hover.rect),
        );
    let (anchor_x, anchor_y) = anchor_for(target, bounds);
    let (card_windows, overflow): (&[PreviewWindow], usize) = match &windows {
        PreviewWindows::Ready { windows, overflow } => (windows.as_slice(), *overflow),
        PreviewWindows::Loading | PreviewWindows::Unavailable { .. } => (&[], 0),
    };
    let aspects = vec![None; card_windows.len().min(super::MAX_VISIBLE_CARDS)];
    let layout = layout_preview_aspects(
        &preview_tokens,
        &aspects,
        overflow,
        u16::from(settings.size_percent),
        anchor_x,
        anchor_y,
        openotch_platform::preview::PreviewRect {
            left_dip: bounds.x,
            top_dip: bounds.y,
            right_dip: bounds.right(),
            bottom_dip: bounds.bottom(),
        },
        platform_skin(preview_tokens.skin),
    );
    let spec = layout.card_spec(card_windows);
    Some(PreviewPresentation {
        app,
        windows,
        layout,
        spec,
        theme: state.theme,
        tokens: theme_tokens,
        settings,
        anchor_x,
        anchor_y,
    })
}
