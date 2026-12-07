//! The System tab: CPU, memory and battery tiles plus the live footer.

use openotch_ui::rune::{Color, El, col, el, icon, row, text};
use openotch_ui::{components, icons, icons_material, tokens};

use super::themed_glyph;

use crate::notch::NotchState;

use super::footer_tray;

/// The System tab: three washed tiles.
pub(super) fn panel(state: &NotchState) -> El {
    row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::PANEL_GAP)
        .child(system_tile(
            state,
            "system-cpu",
            "CPU",
            state.system.cpu_label(),
            themed_glyph(state, &icons_material::ACTIVITY, &icons::CPU),
            tokens::ACCENT_BLUE,
        ))
        .child(system_tile(
            state,
            "system-memory",
            "Memory",
            state.system.memory_label(),
            themed_glyph(state, &icons_material::SLIDERS, &icons::MEMORY),
            tokens::ACCENT_PURPLE,
        ))
        .child(system_tile(
            state,
            "system-battery",
            "Battery",
            state.system.battery_label(),
            themed_glyph(state, &icons_material::BATTERY, &icons::BATTERY),
            tokens::ACCENT_GREEN,
        ))
}

/// One System tile: a whole-tile wash, a 28 pt icon plate, a label and a value.
fn system_tile(
    state: &NotchState,
    key: &'static str,
    label: &'static str,
    value: String,
    glyph: &'static openotch_ui::rune::Icon,
    tint: Color,
) -> El {
    let palette = state.palette();
    let mut tile = if palette.no_border {
        el().radius(tokens::MATERIAL_CARD_RADIUS)
            .fill(palette.raised)
            .padding(tokens::CARD_PADDING)
    } else {
        components::tinted_tile(tint)
    };
    tile = tile
        .key(format!("{key}-tile"))
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .child(
            col()
                .w_full()
                .h_full()
                .gap(tokens::TILE_GAP)
                .justify_between()
                .child(
                    row()
                        .gap(tokens::CHIP_LABEL_GAP)
                        .items_center()
                        .child(if palette.no_border {
                            el().size(
                                tokens::MATERIAL_ICON_CHIP_SIZE,
                                tokens::MATERIAL_ICON_CHIP_SIZE,
                            )
                            .radius(tokens::MATERIAL_ICON_CHIP_RADIUS)
                            .fill(tint.alpha(tokens::CHIP_TINT_ALPHA))
                            .center()
                            .child(icon(glyph, tokens::MATERIAL_TILE_GLYPH).color(tint))
                        } else {
                            components::icon_chip(glyph, tint)
                        })
                        .child(
                            text(label)
                                .font(tokens::CAPTION_TEXT)
                                .color(palette.outline_secondary),
                        ),
                )
                .child(
                    text(value)
                        .key(key)
                        .font(tokens::TILE_VALUE_TEXT)
                        .color(palette.outline)
                        .w_full()
                        .truncate(),
                ),
        );
    tile
}

/// The System footer tray: a live-sampling status line.
pub(super) fn footer(state: &NotchState) -> El {
    footer_tray(state.palette().raised)
        .justify_between()
        .child(
            row()
                .gap(tokens::CHIP_LABEL_GAP)
                .items_center()
                .child(
                    el().size(tokens::TAB_DOT_SIZE, tokens::TAB_DOT_SIZE)
                        .radius(tokens::TAB_DOT_SIZE / 2.0)
                        .fill(tokens::ACCENT_GREEN),
                )
                .child(
                    text("Live")
                        .font(tokens::STATUS_TEXT)
                        .color(tokens::TEXT_SECONDARY),
                ),
        )
        .child(
            text("Updates every second")
                .font(tokens::CAPTION_TEXT)
                .color(tokens::TEXT_FAINT),
        )
}
