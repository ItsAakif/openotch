//! The token-sized quick toggle row.
//!
//! Wi-Fi, Bluetooth and Mute are real controls backed by the radio and audio
//! workers; the remaining slots up to `toggle_count` are honest disabled
//! placeholders with the disabled container and ink, no hit region and no
//! focus. Slots are spaced by the row's justify_between around the token slot
//! size. Fills and inks come from the quick tile tokens, so a theme with an
//! explicit on-tile fill and ink paints them instead of an accent wash.

use openotch_platform::audio::AudioCommand;
use openotch_platform::radios::RadioCommand;
use openotch_ui::icons;
use openotch_ui::rune::{El, Icon, el, icon, row};
use openotch_ui::theme::{BarTokens, PanelTokens};
use openotch_ui::tokens;

use super::super::BarState;
use super::super::islands::{request_audio, request_radio};
use super::close_on_escape;

/// The worker action a real toggle sends.
#[derive(Clone, Copy)]
enum ToggleAction {
    /// Toggle the Wi-Fi radio.
    Wifi { on: bool },
    /// Toggle the Bluetooth radio.
    Bluetooth { on: bool },
    /// Toggle the output mute state.
    Mute,
    /// A disabled placeholder never sends.
    None,
}

/// The toggle row: three real controls followed by six unavailable slots.
pub(super) fn toggles(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let tray = &state.tray;
    let quick = &panel.quick;
    let wifi_on = tray.radios.wifi == Some(true);
    let bluetooth_on = tray.radios.bluetooth == Some(true);
    let mut row_el = row()
        .w_full()
        .h(quick.toggle_rows)
        .key("control-toggles")
        .justify_between()
        .items_center();
    row_el = row_el
        .child(toggle_slot(
            bar,
            panel,
            "control-toggle-wifi",
            "Wi-Fi",
            &icons::WIFI,
            &icons::WIFI_FILLED,
            wifi_on,
            tray.radios.wifi.is_some(),
            ToggleAction::Wifi { on: !wifi_on },
        ))
        .child(toggle_slot(
            bar,
            panel,
            "control-toggle-bluetooth",
            "Bluetooth",
            &icons::BLUETOOTH,
            &icons::BLUETOOTH_FILLED,
            bluetooth_on,
            tray.radios.bluetooth.is_some(),
            ToggleAction::Bluetooth { on: !bluetooth_on },
        ))
        .child(toggle_slot(
            bar,
            panel,
            "control-toggle-mute",
            "Mute",
            &icons::MUTE,
            &icons::MUTE_FILLED,
            tray.audio.muted,
            tray.audio.available,
            ToggleAction::Mute,
        ));
    let placeholders: [(&str, &str, &'static Icon); 6] = [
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
        ("control-toggle-hotspot", "Hotspot", &icons::HOTSPOT),
        ("control-toggle-focus", "Focus", &icons::FOCUS),
    ];
    let placeholder_count = quick.toggle_count.saturating_sub(3).min(placeholders.len());
    for (key, name, glyph) in placeholders.into_iter().take(placeholder_count) {
        row_el = row_el.child(toggle_slot(
            bar,
            panel,
            key,
            name,
            glyph,
            glyph,
            false,
            false,
            ToggleAction::None,
        ));
    }
    row_el
}

/// One circular toggle slot with its state glyph.
// Each toggle supplies its key, name, glyph pair, state and action.
#[allow(clippy::too_many_arguments)]
fn toggle_slot(
    bar: &BarTokens,
    panel: &PanelTokens,
    key: &'static str,
    name: &'static str,
    icon_off: &'static Icon,
    icon_on: &'static Icon,
    on: bool,
    available: bool,
    action: ToggleAction,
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
    let ink = if !available {
        quick.tile_disabled_ink
    } else if on {
        on_ink
    } else {
        bar.text_secondary
    };
    let state_label = if !available {
        "unavailable"
    } else if on {
        "turn off"
    } else {
        "turn on"
    };
    let label = format!("{name}: {state_label}");
    let glyph = if on && available { icon_on } else { icon_off };
    let mut slot = el()
        .size(quick.toggle_slot, quick.toggle_slot)
        .key(key)
        .radius(quick.toggle_slot / 2.0)
        .center()
        .role("button")
        .label(label.clone())
        .help(label)
        .focusable(available)
        .child(
            el().size(quick.toggle_circle, quick.toggle_circle)
                .radius(quick.toggle_circle / 2.0)
                .fill(fill)
                .center()
                .child(icon(glyph, quick.toggle_glyph).color(ink)),
        );
    if available {
        slot = slot
            .hit()
            .hover(panel.state_hover)
            .hover_motion(bar.hover_motion, bar.hover_motion)
            .press_scale(tokens::PRESS_SCALE)
            .press_motion(bar.press_motion, bar.press_motion)
            .on_press(move |s: &mut BarState| match action {
                ToggleAction::Wifi { on } => {
                    request_radio(s, RadioCommand::Set { wifi: true, on });
                }
                ToggleAction::Bluetooth { on } => {
                    request_radio(s, RadioCommand::Set { wifi: false, on });
                }
                ToggleAction::Mute => request_audio(s, AudioCommand::ToggleMute),
                ToggleAction::None => {}
            })
            .on_key(close_on_escape);
    }
    slot
}
