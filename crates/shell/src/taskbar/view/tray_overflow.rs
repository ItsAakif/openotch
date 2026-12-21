//! The legacy tray chevron target and display-coordinate tray-overflow mount.
//!
//! The legacy Material bar and the opt-in iOS dock tray share the same tray
//! row. Its chevron opens the dedicated tray-overflow flyout anchored to its
//! own target rectangle; the panel shell itself stays in the shared host.

use openotch_ui::rune::{Color, El, Icon, el};
use openotch_ui::theme::{BarTokens, Theme};
use openotch_ui::tokens;

use super::super::BarState;
use super::super::flyout::{FlyoutKind, FlyoutState};
use super::super::geometry::Rect;
use super::{dock, frame};

/// The chevron target that opens the dedicated tray-overflow flyout.
///
/// `open` points the chevron down while the flyout is open and up while it is
/// closed.
pub(super) fn tray_chevron_target(
    bar: &BarTokens,
    surface: Color,
    glyph: &'static Icon,
    anchor: Rect,
    open: bool,
) -> El {
    let mut target = el()
        .size(bar.tray_target, bar.tray_height)
        .key("bar-hidden-icons")
        .radius(bar.tile_radius)
        .fill(surface)
        .center()
        .hit()
        .role("button")
        .label_static("Show hidden icons")
        .help("Show hidden icons")
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion);
    if bar.press.a > 0.0 {
        target = target.press(bar.press);
    }
    target
        .on_press(move |s: &mut BarState| {
            super::super::panels::open_panel(s, FlyoutKind::TrayOverflow, anchor);
        })
        .child(super::tray_chevron_icon(
            glyph,
            bar.tray_glyph,
            bar.text_secondary,
            open,
        ))
}

/// The display-local rectangle of the legacy tray chevron, matching the
/// rendered target so the tray-overflow flyout anchors to its own rect.
pub(crate) fn tray_chevron_anchor(state: &BarState, bar: &BarTokens) -> Rect {
    if state.theme == Theme::Ios {
        return dock::tray_chevron_anchor(state, bar);
    }
    let frame = frame(state, bar);
    let body_top = (state.bar_height - state.edge_inset - bar.height).max(0.0);
    let y = body_top + (bar.height - bar.tray_height) / 2.0;
    Rect::new(
        frame.tray.x + bar.tray_padding,
        y,
        bar.tray_target,
        bar.tray_height,
    )
}

/// The legacy tray-overflow flyout, painted as a display-coordinate sibling.
pub(super) fn legacy_tray_overflow_panel(state: &BarState, bar: &BarTokens) -> Option<El> {
    if !matches!(state.flyout, FlyoutState::TrayOverflow { .. }) {
        return None;
    }
    let anchor = state.flyout.anchor()?;
    let width = if state.bar_width.is_finite() && state.bar_width > 0.0 {
        state.bar_width
    } else {
        tokens::BAR_WIDTH
    };
    let height = if state.bar_height.is_finite() && state.bar_height > 0.0 {
        state.bar_height
    } else {
        tokens::BAR_WINDOW_HEIGHT
    };
    let host = super::super::panels::PanelHost {
        display: Rect::new(0.0, 0.0, width, height),
        anchor,
        inset_x: 0.0,
        align: super::super::panels::PanelAlign::Trailing,
    };
    super::super::panels::panel(state, bar, &host)
}
