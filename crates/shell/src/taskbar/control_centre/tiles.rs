//! The stacked connectivity tiles.
//!
//! Token capabilities choose the grid: a Rows layout paints the Wi-Fi and
//! Bluetooth tiles in one row, while a Grid layout fills every cell with the
//! real radios plus honest disabled placeholders. Tile orientation and style
//! pick the circle-beside, bare-beside or bare-above-centred anatomy; tile
//! detail is optional. The Wi-Fi tile shows the connected SSID (or honest
//! state) and opens the Wi-Fi device page; the radio toggle lives there. The
//! Bluetooth tile remains a real radio toggle until the Bluetooth slice. An
//! unavailable or placeholder tile never takes focus, hit or a command.

use openotch_platform::radios::RadioCommand;
use openotch_platform::wifi::WifiCommand;
use openotch_ui::icons;
use openotch_ui::rune::{Align, El, Icon, Tx, col, el, icon, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens, QuickLayout, TileOrientation, TileStyle};
use openotch_ui::tokens;

use super::super::islands::{request_radio, request_wifi};
use super::super::{BarState, QuickPage};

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

/// What a connectivity tile does when pressed.
#[derive(Clone, Copy)]
enum TileAction {
    /// Open the Wi-Fi device page; the radio toggle lives there.
    OpenWifi,
    /// Toggle one radio through the radio worker.
    Radio(RadioCommand),
    /// A placeholder or unavailable tile never acts.
    None,
}

/// The connectivity tile block: one row or a filled grid from the tokens.
pub(super) fn tiles(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let quick = &panel.quick;
    let columns = quick.columns.max(1);
    let rows = quick.tile_rows.max(1);
    if quick.layout != QuickLayout::Grid && rows == 1 {
        return tile_line(state, bar, panel, 0, columns);
    }
    let mut grid = col().w_full().gap(quick.tile_gap);
    for row_index in 0..rows {
        grid = grid.child(tile_line(state, bar, panel, row_index, columns));
    }
    grid
}

/// One tile row in column order: Wi-Fi, Bluetooth, then grid placeholders.
fn tile_line(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    row_index: usize,
    columns: usize,
) -> El {
    let quick = &panel.quick;
    let bluetooth = state.tray.radios.bluetooth;
    let bluetooth_on = bluetooth == Some(true);
    let mut line = row().w_full().gap(quick.tile_gap);
    for column in 0..columns {
        let index = row_index * columns + column;
        let child = match index {
            0 => tile(
                bar,
                panel,
                "control-wifi",
                state.tray.wifi_tile_label(),
                state.tray.wifi_tile_detail(),
                state.tray.wifi_tile_accessible_label(),
                &icons::WIFI,
                &icons::WIFI_FILLED,
                state.tray.radios.wifi == Some(true)
                    || (state.tray.radios.wifi != Some(false)
                        && state.tray.wifi.connected.is_some()),
                state.tray.wifi_available(),
                TileAction::OpenWifi,
            ),
            1 => {
                let detail = match bluetooth {
                    Some(true) => "On",
                    Some(false) => "Off",
                    None => "Unavailable",
                };
                let action = if bluetooth.is_none() {
                    "unavailable"
                } else if bluetooth_on {
                    "turn off"
                } else {
                    "turn on"
                };
                tile(
                    bar,
                    panel,
                    "control-bluetooth",
                    String::from("Bluetooth"),
                    String::from(detail),
                    format!("Bluetooth: {action}"),
                    &icons::BLUETOOTH,
                    &icons::BLUETOOTH_FILLED,
                    bluetooth_on,
                    bluetooth.is_some(),
                    TileAction::Radio(RadioCommand::Set {
                        wifi: false,
                        on: !bluetooth_on,
                    }),
                )
            }
            _ if quick.layout == QuickLayout::Grid => {
                if let Some((key, name, glyph)) = GRID_PLACEHOLDERS.get(index - 2) {
                    tile(
                        bar,
                        panel,
                        key,
                        String::from(*name),
                        String::from("Unavailable"),
                        format!("{name}: unavailable"),
                        glyph,
                        glyph,
                        false,
                        false,
                        TileAction::None,
                    )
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
// Each tile supplies its key, copy, icon pair, state and action.
#[allow(clippy::too_many_arguments)]
fn tile(
    bar: &BarTokens,
    panel: &PanelTokens,
    key: &'static str,
    title: String,
    detail: String,
    accessible: String,
    icon_off: &'static Icon,
    icon_on: &'static Icon,
    on: bool,
    available: bool,
    action: TileAction,
) -> El {
    let quick = &panel.quick;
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
        .label(accessible.clone())
        .help(accessible);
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
            .on_press_tx(move |s: &mut BarState, tx: &mut Tx| match action {
                TileAction::OpenWifi => {
                    s.quick_page = QuickPage::Wifi;
                    s.wifi_focus = None;
                    request_wifi(s, WifiCommand::Refresh);
                    let focus_key = if s.tray.radios.wifi.is_some() {
                        "wifi-radio"
                    } else {
                        "wifi-back"
                    };
                    tx.focus_when_shown(focus_key, false);
                }
                TileAction::Radio(command) => request_radio(s, command),
                TileAction::None => {}
            });
    } else {
        tile = tile.focusable(false);
    }
    let glyph = if on { icon_on } else { icon_off };
    if quick.tile_orient == TileOrientation::Above {
        tile = tile
            .child(icon(glyph, quick.tile_icon).color(title_ink))
            .child(
                text(title)
                    .font(quick.tile_title_text)
                    .color(title_ink)
                    .w_full()
                    .align(Align::Center)
                    .truncate(),
            );
        if quick.tile_detail {
            tile = tile.child(
                text(detail)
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
        text(title)
            .font(quick.tile_title_text)
            .color(title_ink)
            .truncate(),
    );
    if quick.tile_detail {
        labels = labels.child(
            text(detail)
                .font(quick.tile_detail_text)
                .color(detail_ink)
                .truncate(),
        );
    }
    tile.child(labels)
}
