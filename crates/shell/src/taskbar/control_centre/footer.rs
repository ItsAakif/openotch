//! The stacked date status row and the shared settings gear.
//!
//! The date row reports the current day and the gear opens settings when the
//! host installed an opener. The battery and Ethernet readouts live in the
//! shared [`super::status`] strip; when `combine_battery_gear` is set that
//! strip paints the gear at its trailing edge instead of a date row.

use openotch_ui::icons;
use openotch_ui::rune::{El, el, icon, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens};
use openotch_ui::tokens;

use super::super::view::request_shell;
use super::super::{BarState, ShellAction};

/// The date status row with its settings gear.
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

/// The settings gear, enabled only when the host installed an opener.
pub(super) fn gear_target(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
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
            .on_press(|s: &mut BarState| request_shell(s, ShellAction::OpenSettings));
    }
    target
}
