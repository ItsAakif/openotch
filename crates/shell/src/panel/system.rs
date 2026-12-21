//! The System tab: CPU, memory and battery tiles plus the live footer.

use openotch_ui::rune::{Color, El, Icon, col, el, icon, row, text};
use openotch_ui::{components, icons, icons_material, tokens};

use super::themed_glyph;

use crate::notch::NotchState;

use super::footer_tray;

/// The panel-sized glyph for a System tile: 18 pt in Material, 16 pt on iOS.
fn system_glyph(state: &NotchState, glyph: &'static Icon, tint: Color) -> El {
    let size = if state.palette().no_border {
        tokens::MATERIAL_TILE_GLYPH
    } else {
        tokens::ICON_CHIP_GLYPH
    };
    icon(glyph, size).color(tint)
}

/// The icon plate behind a System tile glyph: Material's 32 pt tonal chip, or
/// iOS's 28 pt tinted chip.
fn system_chip(state: &NotchState, tint: Color, glyph: El) -> El {
    let (size, radius) = if state.palette().no_border {
        (
            tokens::MATERIAL_ICON_CHIP_SIZE,
            tokens::MATERIAL_ICON_CHIP_RADIUS,
        )
    } else {
        (tokens::ICON_CHIP_SIZE, tokens::ICON_CHIP_RADIUS)
    };
    el().size(size, size)
        .radius(radius)
        .fill(tint.alpha(tokens::CHIP_TINT_ALPHA))
        .center()
        .child(glyph)
}

/// The System tab: three washed tiles.
pub(super) fn panel(state: &NotchState) -> El {
    let palette = state.palette();
    let snapshot = &state.system.snapshot;
    let battery_size = if palette.no_border {
        tokens::MATERIAL_TILE_GLYPH
    } else {
        tokens::ICON_CHIP_GLYPH
    };
    let battery = components::battery_icon(
        snapshot.battery_percent,
        snapshot.charging == Some(true),
        battery_size,
        battery_size,
        tokens::ACCENT_GREEN,
        tokens::ACCENT_GREEN,
        palette.outline,
    );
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
            system_glyph(
                state,
                themed_glyph(state, &icons_material::ACTIVITY, &icons::CPU),
                tokens::ACCENT_BLUE,
            ),
            tokens::ACCENT_BLUE,
        ))
        .child(system_tile(
            state,
            "system-memory",
            "Memory",
            state.system.memory_label(),
            system_glyph(
                state,
                themed_glyph(state, &icons_material::SLIDERS, &icons::MEMORY),
                tokens::ACCENT_PURPLE,
            ),
            tokens::ACCENT_PURPLE,
        ))
        .child(system_tile(
            state,
            "system-battery",
            "Battery",
            state.system.battery_label(),
            battery,
            tokens::ACCENT_GREEN,
        ))
}

/// One System tile: a whole-tile wash, a 28 pt icon plate, a label and a value.
fn system_tile(
    state: &NotchState,
    key: &'static str,
    label: &'static str,
    value: String,
    glyph: El,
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
                        .child(system_chip(state, tint, glyph))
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
