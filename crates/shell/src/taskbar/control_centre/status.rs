//! The shared Quick Settings Ethernet and battery status strip.
//!
//! One token-driven row shows the live Ethernet state and battery value in
//! every theme. It occupies the measured battery-strip slot, so every panel
//! keeps its height and fits its room. The strip is read-only, names both
//! readouts in its accessible label, and paints the theme's settings gear when
//! the combined battery/gear layout asks for it.

use openotch_platform::network::EthernetState;
use openotch_ui::components;
use openotch_ui::haze_tokens;
use openotch_ui::icons;
use openotch_ui::rune::{Color, El, col, icon, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens};

use super::super::BarState;
use super::footer::gear_target;

/// Whether the token set paints the Ethernet/battery status strip.
pub(super) fn shown(panel: &PanelTokens) -> bool {
    panel.quick.status_strip && panel.quick.status_strip_h > 0.0
}

/// The read-only Ethernet and battery status strip.
pub(super) fn status_strip(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let quick = &panel.quick;
    let haze = super::haze::is_haze(panel);
    let tray = &state.tray;
    let ethernet = tray.ethernet_label();
    let battery = tray.battery_status_label();
    let ethernet_unavailable = matches!(tray.network.ethernet, EthernetState::Unavailable);
    let ethernet_connected = matches!(tray.network.ethernet, EthernetState::Connected { .. });
    let ethernet_icon_ink = if haze {
        if ethernet_unavailable {
            haze_tokens::TEXT_FAINT
        } else if ethernet_connected {
            bar.accent
        } else {
            haze_tokens::TEXT_SECONDARY
        }
    } else if ethernet_unavailable {
        quick.status_strip_unavailable_ink
    } else if ethernet_connected {
        quick.status_strip_active_ink
    } else {
        quick.status_strip_known_ink
    };
    let snapshot = &tray.system.snapshot;
    let battery_available = snapshot.battery_percent.is_some() || snapshot.charging.is_some();
    let battery_plugged = snapshot.charging == Some(true);
    let battery_icon_ink = if haze {
        if !battery_available {
            haze_tokens::TEXT_FAINT
        } else if battery_plugged {
            bar.accent
        } else {
            haze_tokens::TEXT_SECONDARY
        }
    } else if !battery_available {
        quick.status_strip_unavailable_ink
    } else if battery_plugged {
        quick.status_strip_active_ink
    } else {
        quick.status_strip_known_ink
    };
    let battery_glyph = components::battery_icon(
        snapshot.battery_percent,
        battery_plugged && battery_available,
        quick.status_strip_glyph,
        quick.status_strip_glyph,
        battery_icon_ink,
        if battery_plugged && battery_available {
            quick.status_strip_active_ink
        } else {
            battery_icon_ink
        },
        bar.on_accent,
    );
    let ethernet_help = tray.ethernet_adapter().map_or_else(
        || format!("Ethernet: {ethernet}"),
        |name| format!("Ethernet adapter: {name}"),
    );
    let ethernet_ink = if haze {
        if ethernet_unavailable {
            haze_tokens::TEXT_FAINT
        } else {
            haze_tokens::TEXT_PRIMARY
        }
    } else if ethernet_unavailable {
        quick.status_strip_unavailable_ink
    } else {
        bar.text
    };
    let battery_ink = if haze {
        if battery_available {
            haze_tokens::TEXT_PRIMARY
        } else {
            haze_tokens::TEXT_FAINT
        }
    } else if battery_available {
        bar.text
    } else {
        quick.status_strip_unavailable_ink
    };
    let mut strip = row()
        .w_full()
        .h(quick.status_strip_h)
        .key("control-status-strip")
        .radius(if haze {
            haze_tokens::ROW_RADIUS
        } else {
            quick.status_strip_radius
        })
        .fill(if haze {
            haze_tokens::GLASS_CARD
        } else {
            quick.status_strip_fill
        })
        .px(quick.status_strip_padding)
        .gap(quick.status_strip_gap)
        .items_center()
        .min_h(0.0)
        .role("status")
        .label(format!("Ethernet: {ethernet}; Battery: {battery}"))
        .child(readout(
            panel,
            bar,
            "control-status-ethernet",
            icon(&icons::ETHERNET, quick.status_strip_glyph).color(ethernet_icon_ink),
            "Ethernet",
            ethernet,
            ethernet_ink,
            Some(ethernet_help),
        ))
        .child(readout(
            panel,
            bar,
            "control-status-battery",
            battery_glyph,
            "Battery",
            battery,
            battery_ink,
            None,
        ));
    if haze {
        strip = strip.border(
            openotch_ui::tokens::CARD_BORDER_WIDTH,
            haze_tokens::HAIRLINE,
        );
    }
    if quick.combine_battery_gear {
        strip = strip.child(gear_target(state, bar, panel));
    }
    strip
}

/// One two-line readout: caption above its live value beside a glyph.
#[allow(clippy::too_many_arguments)]
fn readout(
    panel: &PanelTokens,
    bar: &BarTokens,
    key: &'static str,
    glyph: El,
    caption: &'static str,
    value: String,
    value_ink: Color,
    help: Option<String>,
) -> El {
    let quick = &panel.quick;
    let mut cell = row()
        .grow(1.0)
        .min_w(0.0)
        .gap(quick.status_strip_icon_gap)
        .items_center()
        .key(key)
        .role("group")
        .label(format!("{caption}: {value}"))
        .child(glyph)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(0.0)
                .justify_center()
                .child(
                    text(String::from(caption))
                        .font(quick.status_strip_label_text)
                        .color(if super::haze::is_haze(panel) {
                            haze_tokens::TEXT_SECONDARY
                        } else {
                            bar.text_secondary
                        })
                        .truncate(),
                )
                .child(
                    text(value)
                        .font(quick.status_strip_value_text)
                        .color(value_ink)
                        .truncate(),
                ),
        );
    if let Some(help) = help {
        cell = cell.help(help);
    }
    cell
}
