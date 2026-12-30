//! The System tab: CPU, memory and battery tiles plus the live footer.

use openotch_ui::rune::{Color, El, Icon, col, el, icon, row, text};
use openotch_ui::{components, icons, icons_material, ios_tokens, tokens};

use super::themed_glyph;

use crate::notch::NotchState;

use super::footer_tray;

/// The panel-sized glyph for a System tile: 18 pt in Material, 16 pt on iOS.
fn system_glyph(state: &NotchState, glyph: &'static Icon, tint: Color) -> El {
    let palette = state.palette();
    let size = if palette.no_border {
        tokens::MATERIAL_TILE_GLYPH
    } else {
        tokens::ICON_CHIP_GLYPH
    };
    let ink = ios_tokens::neutral_tint(state.theme, tint, palette.outline_secondary);
    icon(glyph, size).color(ink)
}

/// The icon plate behind a System tile glyph: Material's 32 pt tonal chip, or
/// iOS's 28 pt neutral frosted-glass chip.
fn system_chip(state: &NotchState, tint: Color, glyph: El) -> El {
    let palette = state.palette();
    let (size, radius) = if palette.no_border {
        (
            tokens::MATERIAL_ICON_CHIP_SIZE,
            tokens::MATERIAL_ICON_CHIP_RADIUS,
        )
    } else {
        (tokens::ICON_CHIP_SIZE, tokens::ICON_CHIP_RADIUS)
    };
    el().size(size, size)
        .radius(radius)
        .fill(ios_tokens::chip_fill(state.theme, tint))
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
    let battery_ink =
        ios_tokens::neutral_tint(state.theme, tokens::ACCENT_GREEN, palette.outline_secondary);
    let battery = components::battery_icon(
        snapshot.battery_percent,
        snapshot.charging == Some(true),
        battery_size,
        battery_size,
        battery_ink,
        battery_ink,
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
        components::tile(palette.hover)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notch::{NotchState, PanelTab, Visibility, view};
    use openotch_ui::rune::{Env, Runtime};
    use openotch_ui::theme::Theme;

    fn render(theme: Theme) -> Runtime<NotchState> {
        let state = NotchState {
            theme,
            visibility: Visibility::Open,
            panel: PanelTab::System,
            ..NotchState::default()
        };
        let mut rt = Runtime::new(
            state,
            view,
            (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        rt
    }

    fn paints(element: &openotch_ui::rune::ElementInfo, color: Color) -> bool {
        element.fill == color
            || element.text_color == Some(color)
            || element.border_color == Some(color)
    }

    #[test]
    fn ios_system_tiles_use_neutral_glass_and_keep_legible_values() {
        let ios = render(Theme::Ios);
        for element in ios.elements() {
            assert!(
                !paints(&element, tokens::ACCENT_BLUE),
                "iOS System paints no saturated blue on {:?}",
                element.key
            );
            assert!(
                !paints(&element, tokens::ACCENT_PURPLE),
                "iOS System paints no saturated purple on {:?}",
                element.key
            );
        }
        let value = ios
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("system-cpu"))
            .expect("the CPU value renders");
        assert_eq!(
            value.text_color,
            Some(tokens::TEXT_PRIMARY),
            "the CPU value stays primary ink"
        );

        let material = render(Theme::Material);
        assert!(
            material
                .elements()
                .iter()
                .any(|element| paints(element, tokens::ACCENT_BLUE)),
            "Material keeps its blue System glyph and chip wash"
        );
    }
}
