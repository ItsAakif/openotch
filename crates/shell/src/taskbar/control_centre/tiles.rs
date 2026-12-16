//! The stacked connectivity tiles.
//!
//! Token capabilities choose the grid: a Rows layout paints the Wi-Fi and
//! Bluetooth tiles in one row, while a Grid layout fills every cell with the
//! real radios plus honest disabled placeholders. Tile orientation and style
//! pick the circle-beside, bare-beside or bare-above-centred anatomy; tile
//! detail is optional. An unavailable or placeholder tile never takes focus,
//! hit or a RadioCommand::Set. The old iOS bug that still sent a radio command
//! for an unavailable tile is covered by a regression test.

use openotch_platform::radios::RadioCommand;
use openotch_ui::icons;
use openotch_ui::rune::{Align, El, Icon, col, el, icon, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens, QuickLayout, TileOrientation, TileStyle};
use openotch_ui::tokens;

use super::super::BarState;
use super::super::islands::request_radio;
use super::close_on_escape;

/// The placeholder tiles that fill a 3 x 2 grid after the two real radios.
const GRID_PLACEHOLDERS: [(&str, &str, &Icon); 4] = [
    (
        "control-toggle-airplane-mode",
        "Airplane mode",
        &icons::AIRPLANE,
    ),
    ("control-toggle-night-light", "Night light", &icons::MOON),
    ("control-toggle-cast", "Cast", &icons::CAST),
    (
        "control-toggle-accessibility",
        "Accessibility",
        &icons::ACCESSIBILITY,
    ),
];

/// The connectivity tile block: one row or a filled grid from the tokens.
pub(super) fn tiles(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let wifi = state.tray.radios.wifi;
    let bluetooth = state.tray.radios.bluetooth;
    let wifi_on = wifi == Some(true);
    let bluetooth_on = bluetooth == Some(true);
    let quick = &panel.quick;
    let columns = quick.columns.max(1);
    let rows = quick.tile_rows.max(1);
    if quick.layout != QuickLayout::Grid && rows == 1 {
        return tile_line(
            bar,
            panel,
            0,
            columns,
            wifi,
            wifi_on,
            bluetooth,
            bluetooth_on,
        );
    }
    let mut grid = col().w_full().gap(quick.tile_gap);
    for row_index in 0..rows {
        grid = grid.child(tile_line(
            bar,
            panel,
            row_index,
            columns,
            wifi,
            wifi_on,
            bluetooth,
            bluetooth_on,
        ));
    }
    grid
}

/// One tile row in column order: Wi-Fi, Bluetooth, then grid placeholders.
// The line receives its tokens, row/columns and both radio states.
#[allow(clippy::too_many_arguments)]
fn tile_line(
    bar: &BarTokens,
    panel: &PanelTokens,
    row_index: usize,
    columns: usize,
    wifi: Option<bool>,
    wifi_on: bool,
    bluetooth: Option<bool>,
    bluetooth_on: bool,
) -> El {
    let quick = &panel.quick;
    let mut line = row().w_full().gap(quick.tile_gap);
    for column in 0..columns {
        let index = row_index * columns + column;
        let child = match index {
            0 => tile(
                bar,
                panel,
                "control-wifi",
                "Wi-Fi",
                &icons::WIFI,
                &icons::WIFI_FILLED,
                wifi,
                Some(RadioCommand::Set {
                    wifi: true,
                    on: !wifi_on,
                }),
            ),
            1 => tile(
                bar,
                panel,
                "control-bluetooth",
                "Bluetooth",
                &icons::BLUETOOTH,
                &icons::BLUETOOTH_FILLED,
                bluetooth,
                Some(RadioCommand::Set {
                    wifi: false,
                    on: !bluetooth_on,
                }),
            ),
            _ if quick.layout == QuickLayout::Grid => {
                if let Some((key, name, glyph)) = GRID_PLACEHOLDERS.get(index - 2) {
                    tile(bar, panel, key, name, glyph, glyph, None, None)
                } else {
                    el().grow(1.0)
                }
            }
            _ => el().grow(1.0),
        };
        line = line.child(child);
    }
    line
}

/// One connectivity or placeholder tile built from the quick tokens.
// The tile draws from its tokens, icon pair, radio state and optional command.
#[allow(clippy::too_many_arguments)]
fn tile(
    bar: &BarTokens,
    panel: &PanelTokens,
    key: &'static str,
    title: &'static str,
    icon_off: &'static Icon,
    icon_on: &'static Icon,
    radio: Option<bool>,
    command: Option<RadioCommand>,
) -> El {
    let quick = &panel.quick;
    let available = radio.is_some() && command.is_some();
    let on = radio == Some(true);
    let on_fill = quick.tile_on_fill.unwrap_or(quick.tile_off_fill);
    let on_ink = quick.tile_on_ink.unwrap_or(bar.text);
    let fill = if !available {
        quick.tile_disabled_fill
    } else if on {
        on_fill
    } else {
        quick.tile_off_fill
    };
    let title_ink = if !available {
        quick.tile_disabled_ink
    } else if on {
        on_ink
    } else {
        quick.tile_off_ink
    };
    let detail_ink = if !available {
        quick.tile_disabled_ink
    } else if quick.tile_detail_secondary {
        bar.text_secondary
    } else {
        title_ink
    };
    let detail = match radio {
        Some(true) => "On",
        Some(false) => "Off",
        None => "Unavailable",
    };
    let action = if !available {
        "unavailable"
    } else if on {
        "turn off"
    } else {
        "turn on"
    };
    let label = format!("{title}: {action}");
    let mut body = if quick.tile_orient == TileOrientation::Above {
        col()
    } else {
        row()
    };
    if quick.tile_width > 0.0 {
        body = body.w(quick.tile_width);
    } else {
        body = body.grow(1.0);
    }
    let mut tile = body
        .min_w(0.0)
        .h(quick.tile_h)
        .key(key)
        .radius(quick.tile_radius)
        .fill(fill);
    if quick.tile_border > 0.0 {
        tile = tile.border(quick.tile_border, quick.tile_border_color);
    }
    tile = tile
        .px(quick.tile_padding)
        .gap(quick.tile_inner_gap)
        .items_center()
        .role("button")
        .label(label.clone())
        .help(label);
    if quick.tile_orient == TileOrientation::Above {
        tile = tile.justify_center();
    }
    if available {
        tile = tile
            .hit()
            .focusable(true)
            .hover(if on {
                quick.tile_hover_on
            } else {
                quick.tile_hover_off
            })
            .hover_motion(bar.hover_motion, bar.hover_motion)
            .press_scale(tokens::PRESS_SCALE)
            .press_motion(bar.press_motion, bar.press_motion)
            .on_press(move |s: &mut BarState| {
                if let Some(command) = command {
                    request_radio(s, command);
                }
            })
            .on_key(close_on_escape);
    } else {
        tile = tile.focusable(false);
    }
    let glyph = if on { icon_on } else { icon_off };
    if quick.tile_orient == TileOrientation::Above {
        tile = tile
            .child(icon(glyph, quick.tile_icon).color(title_ink))
            .child(
                text(String::from(title))
                    .font(quick.tile_title_text)
                    .color(title_ink)
                    .w_full()
                    .align(Align::Center)
                    .truncate(),
            );
        if quick.tile_detail {
            tile = tile.child(
                text(String::from(detail))
                    .font(quick.tile_detail_text)
                    .color(detail_ink)
                    .w_full()
                    .align(Align::Center)
                    .truncate(),
            );
        }
        return tile;
    }
    if matches!(quick.tile_style, TileStyle::CircleBeside) {
        let circle_fill = if on && available {
            quick.tile_circle_on_fill
        } else {
            panel.state_hover
        };
        tile = tile.child(
            el().size(quick.tile_circle, quick.tile_circle)
                .radius(quick.tile_circle / 2.0)
                .fill(circle_fill)
                .center()
                .child(icon(glyph, quick.tile_icon).color(title_ink)),
        );
    } else {
        tile = tile.child(icon(glyph, quick.tile_icon).color(title_ink));
    }
    let mut labels = col().grow(1.0).min_w(0.0).gap(tokens::BAR_LABEL_GAP).child(
        text(String::from(title))
            .font(quick.tile_title_text)
            .color(title_ink)
            .truncate(),
    );
    if quick.tile_detail {
        labels = labels.child(
            text(String::from(detail))
                .font(quick.tile_detail_text)
                .color(detail_ink)
                .truncate(),
        );
    }
    tile.child(labels)
}
