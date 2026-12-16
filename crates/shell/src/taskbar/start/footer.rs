//! Start's footer: avatar, user name, settings gear and power target.
//!
//! The iOS footer shows the user's initial and a gear gated by the host
//! opener plus the power target that toggles the shared power menu. The legacy
//! footer paints its measured neutral avatar, product name and power ring.

use openotch_ui::rune::{Align, El, el, icon, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens};
use openotch_ui::{icons, tokens};

use super::super::panels::focus_ink;
use super::super::view::request_shell;
use super::super::{BarState, ShellAction, StartFocus, StartFooter};

/// The user footer: avatar, name, settings gear and power target.
pub(super) fn footer(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    if panel.avatar_initial || panel.footer_gear {
        new_footer(state, bar, panel)
    } else {
        legacy_footer(bar, panel)
    }
}

/// The full-panel footer with the user's initial and the settings gear.
fn new_footer(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let avatar = tokens::BAR_PANEL_AVATAR;
    let initial = match user_initial(&state.user_name) {
        Some(letter) => text(letter.to_string())
            .font(panel.label_text)
            .color(bar.text)
            .align(Align::Center),
        None => icon(&icons::USER, tokens::BAR_PANEL_AVATAR_GLYPH).color(bar.text_secondary),
    };
    let mut footer_row = row()
        .w_full()
        .h(panel.start_footer)
        .key("start-footer")
        .items_center()
        .gap(panel.gap)
        .child(
            el().size(avatar, avatar)
                .radius(avatar / 2.0)
                .fill(bar.segment)
                .border(tokens::BAR_ISLAND_RIM_WIDTH, bar.rim)
                .center()
                .child(initial),
        )
        .child(
            text(state.user_name.clone())
                .font(panel.user_name_text)
                .color(bar.text)
                .grow(1.0)
                .truncate(),
        );
    if panel.footer_gear {
        footer_row = footer_row.child(gear_target(state, bar, panel));
    }
    footer_row.child(power_target_new(state, bar, panel))
}

/// The first alphabetic character of a user name, uppercased.
pub(crate) fn user_initial(name: &str) -> Option<char> {
    name.chars()
        .find(|character| character.is_alphabetic())
        .and_then(|character| character.to_uppercase().next())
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
    let focused = state.start_focus == Some(StartFocus::Footer(StartFooter::Gear));
    let mut target = el()
        .size(size, size)
        .key("start-gear")
        .radius(size / 2.0)
        .center()
        .role("button")
        .label_static(label)
        .help(help)
        .focusable(enabled)
        .child(icon(&icons::GEAR, panel.power_menu.glyph).color(ink));
    if enabled {
        target = target
            .hit()
            .hover(panel.state_hover)
            .press_scale(tokens::PRESS_SCALE)
            .on_press(|s: &mut BarState| request_shell(s, ShellAction::OpenSettings));
    }
    if focused && enabled {
        target = target.border(panel.focus_ring, focus_ink(bar, panel));
    }
    target
}

/// The 28 pt power target that toggles the shared power menu.
fn power_target_new(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let size = panel.footer_target;
    let focused = state.start_focus == Some(StartFocus::Footer(StartFooter::Power));
    let open = matches!(
        state.power_menu,
        super::super::power_menu::PowerMenuState::Open { .. }
    );
    let ink = if open { bar.accent } else { bar.text_secondary };
    let mut target = el()
        .size(size, size)
        .key("start-power")
        .radius(size / 2.0)
        .center()
        .hit()
        .role("button")
        .label_static("Power")
        .help("Power menu")
        .focusable(true)
        .hover(panel.state_hover)
        .press_scale(tokens::PRESS_SCALE)
        .on_press(|s: &mut BarState| {
            let event = if matches!(
                s.power_menu,
                super::super::power_menu::PowerMenuState::Closed
            ) {
                super::super::power_menu::PowerMenuEvent::Open
            } else {
                super::super::power_menu::PowerMenuEvent::Close
            };
            super::super::power_menu::apply(s, event);
        })
        .child(icon(&icons::POWER, panel.power_menu.glyph).color(ink));
    if focused {
        target = target.border(panel.focus_ring, focus_ink(bar, panel));
    }
    target
}

/// The legacy footer unchanged: neutral avatar, product name and power ring.
fn legacy_footer(bar: &BarTokens, panel: &PanelTokens) -> El {
    row()
        .w_full()
        .h(panel.footer)
        .key("start-footer")
        .items_center()
        .gap(panel.gap)
        .child(
            el().size(tokens::BAR_PANEL_AVATAR, tokens::BAR_PANEL_AVATAR)
                .radius(tokens::BAR_PANEL_AVATAR / 2.0)
                .fill(bar.segment)
                .border(tokens::BAR_ISLAND_RIM_WIDTH, bar.rim)
                .center()
                .child(avatar_glyph(bar)),
        )
        .child(
            text(String::from("Openotch"))
                .font(panel.label_text)
                .color(bar.text)
                .grow(1.0),
        )
        .child(legacy_power_target(bar))
}

/// A neutral person mark for the footer avatar: a head and a shoulders arc.
fn avatar_glyph(bar: &BarTokens) -> El {
    let size = tokens::BAR_PANEL_AVATAR_GLYPH;
    let ink = bar.text_secondary;
    el().size(size, size)
        .child(
            el().absolute(size * 0.30, size * 0.10)
                .size(size * 0.40, size * 0.40)
                .radius(size * 0.20)
                .fill(ink),
        )
        .child(
            el().absolute(size * 0.16, size * 0.58)
                .w(size * 0.68)
                .h(size * 0.38)
                .radius(size * 0.19)
                .fill(ink),
        )
}

/// The legacy power target: an original power ring, not a borrowed glyph.
fn legacy_power_target(bar: &BarTokens) -> El {
    let size = tokens::BAR_PANEL_POWER;
    el().size(size, size)
        .key("start-power")
        .radius(size / 2.0)
        .center()
        .hit()
        .role("button")
        .label_static("Power")
        .help("Power")
        .focusable(true)
        .hover(bar.hover)
        .press_scale(tokens::PRESS_SCALE)
        .on_press(|s: &mut BarState| {
            s.flyout.close();
            s.notice = Some(String::from(
                "Power actions are not available in this build",
            ));
        })
        .child(legacy_power_glyph(bar))
}

/// A power ring with a stem and a gap at the top.
fn legacy_power_glyph(bar: &BarTokens) -> El {
    let glyph = tokens::BAR_PANEL_POWER_GLYPH;
    let stroke = tokens::BAR_PANEL_POWER_STROKE;
    el().size(glyph, glyph)
        .child(
            el().absolute(0.0, 0.0)
                .size(glyph, glyph)
                .radius(glyph / 2.0)
                .border(stroke, bar.text_secondary),
        )
        .child(
            el().absolute(glyph / 2.0 - stroke, -1.0)
                .w(stroke * 2.0)
                .h(stroke * 3.0)
                .fill(super::super::view::menu_fill(bar)),
        )
        .child(
            el().absolute(glyph / 2.0 - stroke / 2.0, 1.0)
                .w(stroke)
                .h(glyph / 2.0)
                .radius(stroke / 2.0)
                .fill(bar.text_secondary),
        )
}
