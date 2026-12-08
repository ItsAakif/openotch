//! The More drawer: shipped tool tiles above the honest planned set.

use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{El, Icon, col, el, icon, row, text};
use openotch_ui::{components, icons, icons_material, tokens};

use super::themed_glyph;

use crate::notch::{NotchState, PanelTab};

use super::footer_hint;

/// The More drawer: a 3 x 3 grid of tool tiles filling the content band.
///
/// Rows 1-2 and the first tile of row 3 are shipped, pressable tools; the last
/// two tiles are the honest planned set. The grid uses fixed 40 pt rows and
/// 10 pt gaps, so three rows plus two gaps total 140 pt inside the 142 pt band
/// above the 18 pt footer hint.
pub(super) fn panel(state: &NotchState) -> El {
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::PANEL_GAP)
        .child(more_tool_row(
            state,
            &[
                (
                    "more-timer",
                    themed_glyph(state, &icons_material::TIMER, &icons::TIMER),
                    "Timer",
                    PanelTab::Timer,
                ),
                (
                    "more-clipboard",
                    themed_glyph(state, &icons_material::CLIPBOARD, &icons::CLIPBOARD),
                    "Clipboard",
                    PanelTab::Clipboard,
                ),
                (
                    "more-media",
                    themed_glyph(state, &icons_material::MUSIC, &icons::MUSIC),
                    "Media",
                    PanelTab::Media,
                ),
            ],
        ))
        .child(more_tool_row(
            state,
            &[
                (
                    "more-system",
                    themed_glyph(state, &icons_material::ACTIVITY, &icons::ACTIVITY),
                    "System",
                    PanelTab::System,
                ),
                (
                    "more-controls",
                    themed_glyph(state, &icons_material::SLIDERS, &icons::SLIDERS),
                    "Controls",
                    PanelTab::Controls,
                ),
                (
                    "more-calculator",
                    themed_glyph(state, &icons_material::CALCULATOR, &icons::CALCULATOR),
                    "Calculator",
                    PanelTab::Calculator,
                ),
            ],
        ))
        .child(more_third_row(state))
}

/// One row of three pressable More tiles.
fn more_tool_row(
    state: &NotchState,
    tiles: &[(&'static str, &'static Icon, &'static str, PanelTab)],
) -> El {
    let mut row = row()
        .w_full()
        .h(tokens::MORE_TILE_HEIGHT)
        .gap(tokens::PANEL_GAP);
    for &(key, glyph, label, tab) in tiles {
        row = row.child(more_tile(state, key, glyph, label, tab));
    }
    row
}

/// One shipped tool tile: an 18 pt glyph and a 13/600 label, pressed to switch.
fn more_tile(
    state: &NotchState,
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
    tab: PanelTab,
) -> El {
    let palette = state.palette();
    let mut tile = if palette.no_border {
        el().radius(tokens::MATERIAL_TILE_RADIUS)
            .fill(palette.hover)
    } else {
        components::tile(state.surface.hover())
    };
    tile = tile
        .key(key)
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .padding(tokens::CONTROL_TILE_PADDING)
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .role("button")
        .label_static(label)
        .focusable(true)
        .on_press(move |s: &mut NotchState| s.panel = tab)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(
            row()
                .w_full()
                .h_full()
                .min_w(0.0)
                .gap(tokens::CHIP_LABEL_GAP)
                .items_center()
                .child(icon(glyph, tokens::MATERIAL_TILE_GLYPH).color(palette.outline))
                .child(
                    text(label)
                        .font(tokens::MORE_TILE_LABEL_TEXT)
                        .color(palette.outline)
                        .truncate(),
                ),
        );
    tile
}

/// The third row: the shipped Apps drawer followed by the two planned tools.
///
/// Apps deliberately lives here rather than in the ten-slot rail: an eleventh
/// rail target does not fit every theme at 200% DPI without clipping.
fn more_third_row(state: &NotchState) -> El {
    // The mixed row caps every tile at the same 148 pt width the two shipped
    // rows resolve to, so the disabled tiles' intrinsic text cannot widen the
    // row past the 464 pt content band.
    const TILE_WIDTH: f32 =
        (tokens::PANEL_WIDTH - 2.0 * tokens::PANEL_PADDING - 2.0 * tokens::PANEL_GAP) / 3.0;
    let mut row = row()
        .w_full()
        .h(tokens::MORE_TILE_HEIGHT)
        .gap(tokens::PANEL_GAP);
    row = row.child(
        more_tile(
            state,
            "more-apps",
            themed_glyph(state, &icons_material::MORE, &icons::MORE),
            "Apps",
            PanelTab::Apps,
        )
        .max_w(TILE_WIDTH),
    );
    for (key, glyph, label) in [
        (
            "more-files",
            themed_glyph(state, &icons_material::FOLDER, &icons::FILES),
            "Files",
        ),
        (
            "more-calendar",
            themed_glyph(state, &icons_material::GLOBE, &icons::CALENDAR),
            "Calendar",
        ),
    ] {
        row = row.child(more_unavailable_tile(state, key, glyph, label).max_w(TILE_WIDTH));
    }
    row
}

/// One planned tool tile: muted, not focusable, and a press does nothing.
fn more_unavailable_tile(
    state: &NotchState,
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
) -> El {
    let palette = state.palette();
    let mut tile = if palette.no_border {
        el().radius(tokens::MATERIAL_TILE_RADIUS)
            .fill(palette.raised)
    } else {
        components::tile(state.surface.raised())
    };
    tile = tile
        .key(key)
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .padding(tokens::MORE_TILE_PADDING)
        .role("button")
        .label_static(label)
        .disabled(true)
        // Consume the press so a muted tile never bubbles to the notch pin,
        // while it stays out of the tab order.
        .on_background_press(|_s: &mut NotchState| {})
        .child(
            col()
                .w_full()
                .h_full()
                .min_w(0.0)
                .justify_center()
                .gap(tokens::TAB_DOT_GAP)
                .child(
                    row()
                        .gap(tokens::CHIP_LABEL_GAP)
                        .items_center()
                        .child(icon(glyph, tokens::MORE_TILE_GLYPH).color(tokens::TEXT_FAINT))
                        .child(
                            text(label)
                                .font(tokens::MORE_TILE_LABEL_TEXT)
                                .color(tokens::TEXT_FAINT)
                                .truncate(),
                        ),
                )

        );
    tile
}

/// The More footer hint: the drawer name on the left, the honest tool count on
/// the right.
pub(super) fn footer() -> El {
    footer_hint()
        .child(
            text("Tools")
                .font(tokens::STATUS_TEXT)
                .color(tokens::TEXT_SECONDARY),
        )
        .child(
            text("7 available · 2 planned")
                .font(tokens::STATUS_TEXT)
                .color(tokens::TEXT_FAINT),
        )
}
