//! The stacked connectivity tiles: Wi-Fi and Bluetooth.
//!
//! Each tile is a token-sized fill with a 36 pt circle, a 20 pt state glyph,
//! the label and On/Off/Unavailable detail. An unavailable radio disables its
//! tile: disabled fill and ink, no hit region and no focus, and therefore no
//! RadioCommand::Set. The old iOS bug that still sent a radio command for an
//! unavailable tile is covered by a regression test.

use openotch_platform::radios::RadioCommand;
use openotch_ui::icons;
use openotch_ui::rune::{El, Icon, col, el, icon, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens};
use openotch_ui::tokens;

use super::super::BarState;
use super::super::islands::request_radio;
use super::close_on_escape;

/// The two connectivity tiles in one equal-width row.
pub(super) fn tiles(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let wifi = state.tray.radios.wifi;
    let bluetooth = state.tray.radios.bluetooth;
    let wifi_on = wifi == Some(true);
    let bluetooth_on = bluetooth == Some(true);
    row()
        .w_full()
        .gap(panel.quick.tile_gap)
        .child(radio_tile(
            bar,
            panel,
            "control-wifi",
            "Wi-Fi",
            &icons::WIFI,
            &icons::WIFI_FILLED,
            wifi,
            RadioCommand::Set {
                wifi: true,
                on: !wifi_on,
            },
        ))
        .child(radio_tile(
            bar,
            panel,
            "control-bluetooth",
            "Bluetooth",
            &icons::BLUETOOTH,
            &icons::BLUETOOTH_FILLED,
            bluetooth,
            RadioCommand::Set {
                wifi: false,
                on: !bluetooth_on,
            },
        ))
}

/// One connectivity tile: fill, circle glyph, title and state detail.
// The tile draws from its tokens, icon pair, state and action explicitly.
#[allow(clippy::too_many_arguments)]
fn radio_tile(
    bar: &BarTokens,
    panel: &PanelTokens,
    key: &'static str,
    title: &'static str,
    icon_off: &'static Icon,
    icon_on: &'static Icon,
    radio: Option<bool>,
    command: RadioCommand,
) -> El {
    let quick = &panel.quick;
    let available = radio.is_some();
    let on = radio == Some(true);
    let fill = if !available {
        quick.tile_disabled_fill
    } else if on {
        quick
            .tile_on_fill
            .unwrap_or_else(|| bar.accent.alpha(quick.tile_on_wash_alpha))
    } else {
        quick.tile_off_fill
    };
    let on_ink = quick.tile_on_ink.unwrap_or(bar.accent);
    let title_ink = if !available {
        quick.tile_disabled_ink
    } else if on {
        on_ink
    } else {
        bar.text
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
    let circle_fill = if on && available {
        bar.accent.alpha(quick.tile_circle_wash_alpha)
    } else {
        panel.state_hover
    };
    let mut tile = row()
        .grow(1.0)
        .min_w(tokens::BAR_CONTROL_TILE_MIN_WIDTH)
        .h(quick.tile_h)
        .key(key)
        .radius(quick.tile_radius)
        .fill(fill)
        .px(quick.tile_padding)
        .gap(panel.gap)
        .items_center()
        .role("button")
        .label(label.clone())
        .help(label);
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
            .on_press(move |s: &mut BarState| request_radio(s, command))
            .on_key(close_on_escape);
    } else {
        tile = tile.focusable(false);
    }
    let glyph = if on { icon_on } else { icon_off };
    tile.child(
        el().size(quick.tile_circle, quick.tile_circle)
            .radius(quick.tile_circle / 2.0)
            .fill(circle_fill)
            .center()
            .child(icon(glyph, quick.tile_icon).color(title_ink)),
    )
    .child(
        col()
            .grow(1.0)
            .min_w(0.0)
            .gap(tokens::BAR_LABEL_GAP)
            .child(
                text(String::from(title))
                    .font(panel.label_text)
                    .color(title_ink)
                    .truncate(),
            )
            .child(
                text(String::from(detail))
                    .font(panel.meta_text)
                    .color(detail_ink)
                    .truncate(),
            ),
    )
}
