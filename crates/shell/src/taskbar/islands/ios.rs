//! The iOS surface painters for the three floating islands.
//!
//! These are the measured glass surfaces: the plate's tint, rim, top light and
//! contact shadow, the magnifying app artwork tile and the tray's hairline. The
//! shared anatomy in the parent module owns layout, hit regions, drag and every
//! panel, so a second plate painter can replace only these surfaces.

use openotch_platform::taskbar::AppEntry;
use openotch_ui::rune::{El, PointerPress, SystemMaterial, el};
use openotch_ui::theme::{BarTokens, IslandTokens};
use openotch_ui::tokens;

use super::super::BarState;
use super::super::geometry::{DockMetrics, Rect};
use super::super::model::MenuState;

/// One painted iOS glass island plate at a display-local rectangle.
///
/// The plate is the measured tint, a vertical body gradient, a 1 pt rim, the
/// contact shadow and one pixel of top light clipped by its continuous corners.
/// It is the plate's only pointer target: a press closes the open popover and a
/// secondary press opens the bar context menu.
pub(super) fn plate(
    island: &IslandTokens,
    native_material: bool,
    rect: Rect,
    key: &'static str,
) -> El {
    let mut plate = el()
        .absolute(rect.x, rect.y)
        .w(rect.width)
        .h(rect.height)
        .radius(island.plate_radius.min(rect.height / 2.0))
        .fill(island.plate)
        .gradient(tokens::BAR_DOCK_GLASS_TOP, island.plate)
        .border(tokens::BAR_ISLAND_RIM_WIDTH, tokens::BAR_ISLAND_RIM)
        .box_shadow(tokens::BAR_ISLAND_SHADOW)
        .clip_rounded(island.plate_radius)
        .key(key)
        .hit()
        .on_press(|s: &mut BarState| {
            s.menu = None;
            s.flyout.close();
            s.close_power_menu();
            s.close_account_menu();
        })
        .on_secondary_press(|s: &mut BarState, press: PointerPress, _tx| {
            s.menu = Some(MenuState {
                x: press.x,
                y: press.y,
                app: None,
            });
            s.hovered = None;
            s.flyout.close();
            s.close_power_menu();
            s.close_account_menu();
            s.arm_focus();
        })
        // One pixel of top light, clipped by the plate's continuous corners. It
        // is the only inner chrome: no second outline, no corner glow.
        .child(
            el().absolute(0.0, 0.0)
                .w_full()
                .h(tokens::BAR_ISLAND_HIGHLIGHT_HEIGHT)
                .gradient(
                    tokens::BAR_ISLAND_HIGHLIGHT_TOP,
                    tokens::BAR_ISLAND_HIGHLIGHT_BOTTOM,
                ),
        );
    if native_material {
        plate = plate.system_material(SystemMaterial::Glass);
    }
    plate
}

/// One paint-only app tile: artwork, a mono running dot and foreground rim.
///
/// The artwork grows with the magnified slot, the dot keeps its token size and
/// the selection is a quiet accent ring; hover adds no ring at all, so two apps
/// can never both read as selected.
///
/// The eight parameters are the slot's whole input on purpose: the Material
/// painter takes the same (state, bar, tokens, metrics, slot, index, app,
/// width) signature, so the strip calls either painter with one expression.
#[allow(clippy::too_many_arguments)]
pub(super) fn app_tile(
    state: &BarState,
    bar: &BarTokens,
    island: &IslandTokens,
    metrics: &DockMetrics,
    slot: usize,
    index: usize,
    app: &AppEntry,
    width: f32,
) -> El {
    let scale = if metrics.tile > 0.0 {
        width / metrics.tile
    } else {
        1.0
    };
    let artwork_size = metrics.artwork * scale;
    let artwork_radius = metrics.artwork_radius * scale;
    let artwork_top = (width - artwork_size) / 2.0;
    // The dot keeps its token size and sits a named gap under the artwork, so
    // it stays clear of the artwork and inside the plate at every scale.
    let dot_top = artwork_top + artwork_size + tokens::BAR_ISLAND_DOT_GAP;

    let artwork = el()
        .size(artwork_size, artwork_size)
        .radius(artwork_radius)
        .continuous_corners()
        .absolute((width - artwork_size) / 2.0, artwork_top)
        .key(format!("island-artwork-{slot}"))
        .center()
        .child(super::super::view::program_icon_sized(
            state,
            index,
            app,
            bar,
            artwork_size,
        ));

    let mut tile = el()
        .w(width)
        .h(width)
        .key(format!("island-app-{slot}"))
        .role("button")
        .label(super::super::view::app_label(app))
        .help(super::super::view::app_label(app))
        .radius(island.slot_radius * scale)
        .child(artwork);
    if app.running || app.foreground {
        tile = tile.child(
            el().w(island.dot)
                .h(island.dot)
                .radius(island.dot / 2.0)
                .fill(tokens::BAR_DOCK_DOT)
                .key(format!("island-dot-{slot}"))
                .absolute((width - island.dot) / 2.0, dot_top),
        );
    }
    if app.foreground {
        tile = tile.border(
            tokens::BAR_ISLAND_SELECTION_RING,
            bar.accent.alpha(tokens::BAR_ISLAND_SELECTION_ALPHA),
        );
    }
    tile
}

/// The hairline between the tray status targets and the clock.
pub(super) fn tray_separator(bar: &BarTokens) -> El {
    el().w(tokens::BAR_ISLAND_SEPARATOR_WIDTH)
        .h(tokens::BAR_ISLAND_SEPARATOR_HEIGHT)
        .key("island-separator")
        .radius(tokens::BAR_ISLAND_SEPARATOR_WIDTH / 2.0)
        .fill(bar.rim)
}
