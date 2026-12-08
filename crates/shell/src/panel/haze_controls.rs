//! The Haze Controls tab: eight equal bright primary tiles, with the real
//! volume and brightness shown as a value over a visible ink meter.
//!
//! Every tile shares the same 107 x 57 pt bright cyan primary container, the
//! 16 pt squircle and the bevel's 1 pt top light over a soft bottom inner
//! shadow. The volume and brightness tiles keep their real ports and add a
//! clearly visible percentage plus a bottom fill meter; the remaining six tiles
//! are the honest radios, night light, battery, mute and focus controls.

use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{Color, El, Icon, Phase, col, el, icon, row, text};
use openotch_ui::{icons_haze, tokens};

use openotch_platform::audio::AudioCommand;
use openotch_platform::brightness::BrightnessCommand;
use openotch_platform::radios::RadioCommand;

use crate::notch::NotchState;

use super::haze::bento;

/// The ink for a glyph, title or value drawn on a bright Haze tile.
const TILE_INK: Color = tokens::PILL_INK;

/// The Controls tab: eight equal 1 x 1 bright primary tiles, with volume and
/// brightness carrying their live value and a visible fill meter.
pub(super) fn controls(state: &NotchState) -> El {
    col()
        .w_full()
        .h_full()
        .gap(tokens::HAZE_GAP)
        .child(
            row()
                .w_full()
                .gap(tokens::HAZE_GAP)
                .child(volume_tile(state))
                .child(brightness_tile(state))
                .child(radio_tile(
                    state,
                    "qs-wifi",
                    &icons_haze::WIFI,
                    "Wi-Fi",
                    true,
                ))
                .child(radio_tile(
                    state,
                    "qs-bluetooth",
                    &icons_haze::BLUETOOTH,
                    "Bluetooth",
                    false,
                )),
        )
        .child(
            row()
                .w_full()
                .gap(tokens::HAZE_GAP)
                .child(unavailable_tile(
                    state,
                    "qs-nightlight",
                    &icons_haze::MOON,
                    "Night light",
                ))
                .child(battery_tile(state))
                .child(mute_tile(state))
                .child(unavailable_tile(
                    state,
                    "qs-focus",
                    &icons_haze::FOCUS,
                    "Focus",
                )),
        )
}

/// One bright primary tile: the solid accent fill, the 16 pt squircle and the
/// same bevel every Haze bento tile uses.
fn bright_tile(state: &NotchState, key: &'static str) -> El {
    bento(state, key, 1, 1).fill(state.palette().accent)
}

/// The bright hover step for an enabled tile; it lifts the accent instead of
/// dropping the tile onto the dark raised surface.
fn bright_hover(state: &NotchState) -> Color {
    tokens::lighten(state.palette().accent, 0.10)
}

/// The dark ink meter pinned to the bottom edge of a value tile.
///
/// The filled portion is the live percentage, so the tile shows both the number
/// and a clear fill without turning the card dark.
fn value_meter(fraction: f32, fill_key: &'static str) -> El {
    let fraction = clamp_fraction(fraction);
    let width = tokens::HAZE_TILE_WIDTH * fraction;
    let mut meter = el()
        .pin(Some(0.0), None, Some(0.0), Some(0.0))
        .w_full()
        .h(tokens::HAZE_PROGRESS_HEIGHT)
        .fill(TILE_INK.alpha(0.16));
    if width > 0.0 {
        meter = meter.child(el().key(fill_key).w(width).h_full().fill(TILE_INK));
    }
    meter
}

/// The real 0-100% volume tile. A horizontal release sets the master volume;
/// the speaker key in the second row toggles mute.
fn volume_tile(state: &NotchState) -> El {
    let fraction = f32::from(state.audio.volume_percent) / tokens::VOLUME_MAX_PERCENT;
    let value = state.audio.volume_label();
    let state_label = state.audio.state_label();
    bright_tile(state, "volume-slab")
        .hover(bright_hover(state))
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .on_drag(|s: &mut NotchState, d, _tx| {
            if d.phase == Phase::Up
                && !d.cancelled()
                && let Some(tx) = &s.audio_tx
            {
                let _ = tx.send(AudioCommand::SetPercent(percent_from_horizontal(d.x, d.w)));
            }
        })
        .child(
            col()
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .px(tokens::HAZE_TILE_PADDING)
                .pt(tokens::HAZE_POWER_PADDING)
                .pb(tokens::HAZE_POWER_PADDING + tokens::HAZE_PROGRESS_HEIGHT)
                .justify_center()
                .gap(tokens::TAB_DOT_GAP)
                .child(
                    row()
                        .gap(tokens::TAB_DOT_GAP)
                        .items_center()
                        .child(
                            icon(&icons_haze::VOLUME_UP, tokens::HAZE_TILE_GLYPH).color(TILE_INK),
                        )
                        .child(
                            text("Volume")
                                .font(tokens::HAZE_TILE_TITLE_TEXT)
                                .color(TILE_INK),
                        ),
                )
                .child(
                    row()
                        .items_center()
                        .gap(tokens::TAB_DOT_GAP)
                        .child(
                            text(value)
                                .key("audio-volume")
                                .font(tokens::HAZE_SMALL_VALUE_TEXT)
                                .color(TILE_INK),
                        )
                        .child(
                            text(state_label)
                                .key("audio-state")
                                .font(tokens::HAZE_CAPTION_TEXT)
                                .color(TILE_INK.alpha(0.70)),
                        ),
                ),
        )
        .child(value_meter(fraction, "volume-fill"))
}

/// The real brightness tile, or an honest reason when DDC/CI does not answer.
/// The unavailable face still keeps the bright primary fill; only its copy
/// lowers to the disabled ink.
fn brightness_tile(state: &NotchState) -> El {
    if !state.brightness.supported {
        let reason = state
            .brightness
            .reason
            .as_deref()
            .unwrap_or("Not available");
        return bright_tile(state, "brightness-slider")
            .role("button")
            .label_static("Brightness unavailable")
            .disabled(true)
            .child(
                col()
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .px(tokens::HAZE_TILE_PADDING)
                    .py(tokens::HAZE_POWER_PADDING)
                    .justify_center()
                    .gap(tokens::TAB_DOT_GAP)
                    .child(
                        row()
                            .gap(tokens::TAB_DOT_GAP)
                            .items_center()
                            .child(
                                icon(&icons_haze::BRIGHTNESS, tokens::HAZE_TILE_GLYPH)
                                    .color(TILE_INK),
                            )
                            .child(
                                text("Brightness")
                                    .font(tokens::HAZE_TILE_TITLE_TEXT)
                                    .color(TILE_INK),
                            ),
                    )
                    .child(
                        text(reason.to_string())
                            .key("brightness-note")
                            .font(tokens::HAZE_CAPTION_TEXT)
                            .color(TILE_INK.alpha(0.70))
                            .truncate(),
                    ),
            );
    }
    let fraction = f32::from(state.brightness.percent.unwrap_or(0)) / tokens::VOLUME_MAX_PERCENT;
    let value = match state.brightness.percent {
        Some(percent) => format!("{percent}%"),
        None => String::from("--"),
    };
    bright_tile(state, "brightness-slider")
        .hover(bright_hover(state))
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .on_drag(|s: &mut NotchState, d, _tx| {
            if d.phase == Phase::Up
                && !d.cancelled()
                && let Some(tx) = &s.brightness_tx
            {
                let _ = tx.send(BrightnessCommand::SetPercent(percent_from_horizontal(
                    d.x, d.w,
                )));
            }
        })
        .child(
            col()
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .px(tokens::HAZE_TILE_PADDING)
                .pt(tokens::HAZE_POWER_PADDING)
                .pb(tokens::HAZE_POWER_PADDING + tokens::HAZE_PROGRESS_HEIGHT)
                .justify_center()
                .gap(tokens::TAB_DOT_GAP)
                .child(
                    row()
                        .gap(tokens::TAB_DOT_GAP)
                        .items_center()
                        .child(
                            icon(&icons_haze::BRIGHTNESS, tokens::HAZE_TILE_GLYPH).color(TILE_INK),
                        )
                        .child(
                            text("Brightness")
                                .font(tokens::HAZE_TILE_TITLE_TEXT)
                                .color(TILE_INK),
                        ),
                )
                .child(
                    text(value)
                        .key("brightness-value")
                        .font(tokens::HAZE_SMALL_VALUE_TEXT)
                        .color(TILE_INK),
                ),
        )
        .child(value_meter(fraction, "brightness-fill"))
}

/// One bright 1 x 1 radio tile, or the honest unavailable face when the port is
/// absent.
fn radio_tile(
    state: &NotchState,
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
    wifi: bool,
) -> El {
    let radio_state = if wifi {
        state.radios.wifi
    } else {
        state.radios.bluetooth
    };
    let Some(on) = radio_state else {
        return unavailable_tile(state, key, glyph, label);
    };
    bright_tile(state, key)
        .hover(bright_hover(state))
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .role("button")
        .label_static(radio_label(wifi, on))
        .focusable(true)
        .on_press(move |s: &mut NotchState| {
            if let Some(tx) = &s.radios_tx {
                let _ = tx.send(RadioCommand::Set { wifi, on: !on });
            }
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(
            col()
                .w_full()
                .h_full()
                .items_center()
                .justify_center()
                .gap(tokens::TAB_DOT_GAP)
                .child(icon(glyph, tokens::HAZE_TILE_GLYPH).color(TILE_INK))
                .child(
                    text(label)
                        .font(tokens::HAZE_TILE_TITLE_TEXT)
                        .color(TILE_INK),
                )
                .child(
                    text(if on { "On" } else { "Off" })
                        .font(tokens::HAZE_CAPTION_TEXT)
                        .color(TILE_INK.alpha(0.70)),
                ),
        )
}

/// The mute tile: the same live endpoint as the volume slab.
fn mute_tile(state: &NotchState) -> El {
    let muted = state.audio.muted;
    let (glyph, label) = if muted {
        (&icons_haze::MUTE, "Unmute")
    } else {
        (&icons_haze::VOLUME_UP, "Mute")
    };
    bright_tile(state, "mute-toggle")
        .hover(bright_hover(state))
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .role("button")
        .label_static(label)
        .checked(muted)
        .focusable(true)
        .on_press(|s: &mut NotchState| {
            if let Some(tx) = &s.audio_tx {
                let _ = tx.send(AudioCommand::ToggleMute);
            }
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(
            col()
                .w_full()
                .h_full()
                .items_center()
                .justify_center()
                .gap(tokens::TAB_DOT_GAP)
                .child(icon(glyph, tokens::HAZE_TILE_GLYPH).color(TILE_INK))
                .child(
                    text(if muted { "Muted" } else { "Sound" })
                        .font(tokens::HAZE_TILE_TITLE_TEXT)
                        .color(TILE_INK),
                )
                .child(
                    text(state.audio.state_label())
                        .font(tokens::HAZE_CAPTION_TEXT)
                        .color(TILE_INK.alpha(0.70)),
                ),
        )
}

/// The accessible name for a radio toggle, including its current state.
fn radio_label(wifi: bool, on: bool) -> &'static str {
    match (wifi, on) {
        (true, true) => "Wi-Fi on",
        (true, false) => "Wi-Fi off",
        (false, true) => "Bluetooth on",
        (false, false) => "Bluetooth off",
    }
}

/// One honest 1 x 1 unavailable toggle on the bright primary fill.
fn unavailable_tile(
    state: &NotchState,
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
) -> El {
    bright_tile(state, key)
        .on_background_press(|_s: &mut NotchState| {})
        .role("button")
        .label_static(label)
        .disabled(true)
        .child(
            col()
                .w_full()
                .h_full()
                .items_center()
                .justify_center()
                .gap(tokens::TAB_DOT_GAP)
                .child(icon(glyph, tokens::HAZE_TILE_GLYPH).color(TILE_INK))
                .child(
                    text(label)
                        .font(tokens::HAZE_TILE_TITLE_TEXT)
                        .color(TILE_INK),
                )
                .child(
                    text("Unavailable")
                        .font(tokens::HAZE_CAPTION_TEXT)
                        .color(TILE_INK.alpha(0.70)),
                ),
        )
}

/// The Battery readout closes the Controls row.
fn battery_tile(state: &NotchState) -> El {
    bright_tile(state, "qs-battery").child(
        col()
            .w_full()
            .h_full()
            .items_center()
            .justify_center()
            .gap(tokens::TAB_DOT_GAP)
            .child(icon(&icons_haze::BATTERY, tokens::HAZE_TILE_GLYPH).color(TILE_INK))
            .child(
                text("Battery")
                    .font(tokens::HAZE_TILE_TITLE_TEXT)
                    .color(TILE_INK),
            )
            .child(
                text(state.system.battery_label())
                    .font(tokens::HAZE_CAPTION_TEXT)
                    .color(TILE_INK.alpha(0.70))
                    .truncate(),
            ),
    )
}

/// Clamp a fill fraction to `0.0..=1.0`, treating NaN as zero.
fn clamp_fraction(fraction: f32) -> f32 {
    if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Map a horizontal release on a 2 x 1 tile to a whole percent.
fn percent_from_horizontal(x: f32, width: f32) -> u8 {
    if !width.is_finite() || width <= 0.0 || !x.is_finite() {
        return 0;
    }
    ((x / width).clamp(0.0, 1.0) * 100.0).round() as u8
}
