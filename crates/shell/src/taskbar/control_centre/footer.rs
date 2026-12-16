//! The stacked battery strip and the date/gear status row.
//!
//! The battery row reports the measured charge or an honest 38% unavailable
//! state and uses the live accent while charging when the token opts in. The
//! status row shows the date and a 28 pt settings gear that is enabled only
//! when the host installed the settings opener.

use openotch_ui::icons;
use openotch_ui::rune::{El, el, icon, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens};
use openotch_ui::tokens;

use super::super::view::request_shell;
use super::super::{BarState, ShellAction};
use super::close_on_escape;

/// The battery value: percent, charging and the honest unavailable fallback.
fn battery_value(state: &BarState) -> String {
    let snapshot = &state.tray.system.snapshot;
    match (snapshot.battery_percent, snapshot.charging) {
        (Some(percent), Some(true)) => format!("{percent}% \u{00b7} Charging"),
        (Some(percent), _) => format!("{percent}%"),
        (None, Some(true)) => String::from("Charging"),
        (None, _) => String::from("Unavailable"),
    }
}

/// The 40 pt read-only battery row.
pub(super) fn battery_row(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let quick = &panel.quick;
    let snapshot = &state.tray.system.snapshot;
    let known = snapshot.battery_percent.is_some();
    let charging = snapshot.charging == Some(true);
    let icon_ink = if charging {
        if quick.battery_charging_live_accent {
            bar.accent
        } else {
            quick.battery_charging_ink
        }
    } else if known {
        bar.text_secondary
    } else {
        quick.battery_unavailable_icon_ink
    };
    let text_ink = if known {
        bar.text
    } else {
        quick.battery_unavailable_text_ink
    };
    row()
        .w_full()
        .h(quick.battery_row)
        .key("control-battery")
        .radius(quick.battery_radius)
        .fill(quick.battery_fill)
        .px(quick.battery_padding)
        .gap(quick.battery_gap)
        .items_center()
        .role("status")
        .label(state.tray.battery_label())
        .child(
            icon(
                if charging {
                    &icons::BATTERY_CHARGING
                } else {
                    &icons::BATTERY
                },
                quick.battery_icon,
            )
            .color(icon_ink),
        )
        .child(
            text(String::from("Battery"))
                .font(quick.battery_text)
                .color(text_ink)
                .grow(1.0),
        )
        .child(
            text(battery_value(state))
                .font(quick.battery_text)
                .color(text_ink),
        )
}

/// The 28 pt status row: the date and the settings gear.
pub(super) fn status_row(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let date = state.date_label.clone();
    row()
        .w_full()
        .h(panel.quick.status_row)
        .key("control-status")
        .gap(panel.gap)
        .items_center()
        .role("status")
        .label(date.clone())
        .child(
            text(date)
                .font(panel.meta_text)
                .color(bar.text_secondary)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(gear_target(state, bar, panel))
}

/// The 28 pt settings gear, enabled only when the host installed an opener.
fn gear_target(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let enabled = state.settings_available;
    let size = panel.footer_target;
    let ink = if enabled {
        bar.text_secondary
    } else {
        bar.text_secondary.alpha(panel.disabled_alpha)
    };
    let label = if enabled {
        "Settings"
    } else {
        "Settings: unavailable"
    };
    let help = if enabled {
        "Open settings"
    } else {
        "Settings: unavailable"
    };
    let mut target = el()
        .size(size, size)
        .key("control-gear")
        .radius(size / 2.0)
        .center()
        .role("button")
        .label_static(label)
        .help(help)
        .focusable(enabled)
        .child(icon(&icons::GEAR, panel.quick.status_glyph).color(ink));
    if enabled {
        target = target
            .hit()
            .hover(panel.state_hover)
            .hover_motion(bar.hover_motion, bar.hover_motion)
            .press_scale(tokens::PRESS_SCALE)
            .press_motion(bar.press_motion, bar.press_motion)
            .on_press(|s: &mut BarState| request_shell(s, ShellAction::OpenSettings))
            .on_key(close_on_escape);
    }
    target
}
