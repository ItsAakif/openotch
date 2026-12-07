//! The Haze Controls tab: real volume and brightness sliders over four 1 x 1
//! quick-settings tiles, all on the same 107 x 57 bento grid.

use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{El, Icon, Phase, col, el, icon, row, text};
use openotch_ui::{icons_haze, tokens};

use openotch_platform::audio::AudioCommand;
use openotch_platform::brightness::BrightnessCommand;
use openotch_platform::radios::RadioCommand;

use crate::notch::NotchState;

use super::haze::bento;

/// The Controls tab: eight equal 1 x 1 squircle tiles, with volume and
/// brightness filled as slabs inside the grid.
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

/// One 1 x 1 tile with a horizontal fill slab behind its content.
fn fill_tile(state: &NotchState, key: &'static str, fill_key: &'static str, fraction: f32) -> El {
    let palette = state.palette();
    let fraction = clamp_fraction(fraction);
    let mut tile = el()
        .key(key)
        .size(tokens::HAZE_TILE_WIDTH, tokens::HAZE_TILE_HEIGHT)
        .radius(tokens::HAZE_TILE_RADIUS)
        .clip_rounded(tokens::HAZE_TILE_RADIUS)
        .fill(palette.raised)
        .border(tokens::CARD_BORDER_WIDTH, tokens::HAZE_BORDER);
    if fraction > 0.0 {
        tile = tile.child(
            el().key(fill_key)
                .absolute(0.0, 0.0)
                .w(tokens::HAZE_TILE_WIDTH * fraction)
                .h_full()
                .fill(palette.selected),
        );
    }
    super::haze::bevel(tile)
}

/// The real 0-100% volume tile. A horizontal release sets the master volume;
/// the speaker key in the second row toggles mute.
fn volume_tile(state: &NotchState) -> El {
    let palette = state.palette();
    let fraction = f32::from(state.audio.volume_percent) / tokens::VOLUME_MAX_PERCENT;
    fill_tile(state, "volume-slab", "volume-fill", fraction)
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
                .py(tokens::HAZE_POWER_PADDING)
                .justify_center()
                .gap(tokens::TAB_DOT_GAP)
                .child(
                    row()
                        .gap(tokens::TAB_DOT_GAP)
                        .items_center()
                        .child(
                            icon(&icons_haze::VOLUME_UP, tokens::HAZE_TILE_GLYPH)
                                .color(palette.on_selected),
                        )
                        .child(
                            text("Volume")
                                .font(tokens::HAZE_TILE_TITLE_TEXT)
                                .color(palette.on_selected),
                        ),
                )
                .child(
                    row()
                        .items_center()
                        .gap(tokens::TAB_DOT_GAP)
                        .child(
                            text(state.audio.volume_label())
                                .key("audio-volume")
                                .font(tokens::HAZE_TILE_VALUE_TEXT)
                                .color(palette.on_selected),
                        )
                        .child(
                            text(state.audio.state_label())
                                .key("audio-state")
                                .font(tokens::HAZE_CAPTION_TEXT)
                                .color(palette.on_selected),
                        ),
                ),
        )
}

/// The real brightness tile, or an honest reason when DDC/CI does not answer.
fn brightness_tile(state: &NotchState) -> El {
    let palette = state.palette();
    if !state.brightness.supported {
        let reason = state
            .brightness
            .reason
            .as_deref()
            .unwrap_or("Not available");
        return bento(state, "brightness-slider", 1, 1)
            .padding(tokens::HAZE_TILE_PADDING)
            .child(
                col()
                    .w_full()
                    .h_full()
                    .justify_center()
                    .gap(tokens::TAB_DOT_GAP)
                    .child(
                        row()
                            .gap(tokens::TAB_DOT_GAP)
                            .items_center()
                            .child(
                                icon(&icons_haze::BRIGHTNESS, tokens::HAZE_TILE_GLYPH)
                                    .color(palette.outline_faint),
                            )
                            .child(
                                text("Brightness")
                                    .font(tokens::HAZE_TILE_TITLE_TEXT)
                                    .color(palette.outline_secondary),
                            ),
                    )
                    .child(
                        text(reason.to_string())
                            .key("brightness-note")
                            .font(tokens::HAZE_CAPTION_TEXT)
                            .color(palette.outline_faint)
                            .truncate(),
                    ),
            );
    }
    let fraction = f32::from(state.brightness.percent.unwrap_or(0)) / tokens::VOLUME_MAX_PERCENT;
    let value = match state.brightness.percent {
        Some(percent) => format!("{percent}%"),
        None => String::from("--"),
    };
    fill_tile(state, "brightness-slider", "brightness-fill", fraction)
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
                .py(tokens::HAZE_POWER_PADDING)
                .justify_center()
                .gap(tokens::TAB_DOT_GAP)
                .child(
                    row()
                        .gap(tokens::TAB_DOT_GAP)
                        .items_center()
                        .child(
                            icon(&icons_haze::BRIGHTNESS, tokens::HAZE_TILE_GLYPH)
                                .color(palette.on_selected),
                        )
                        .child(
                            text("Brightness")
                                .font(tokens::HAZE_TILE_TITLE_TEXT)
                                .color(palette.on_selected),
                        ),
                )
                .child(
                    text(value)
                        .key("brightness-value")
                        .font(tokens::HAZE_TILE_VALUE_TEXT)
                        .color(palette.on_selected),
                ),
        )
}

/// One 1 x 1 radio tile, or the honest unavailable face when the port is absent.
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
    let palette = state.palette();
    let tint = if on {
        palette.accent
    } else {
        palette.outline_secondary
    };
    bento(state, key, 1, 1)
        .fill(if on { palette.hover } else { palette.raised })
        .hover(tokens::HAZE_HOVER)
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
                .child(icon(glyph, tokens::HAZE_TILE_GLYPH).color(tint))
                .child(
                    text(label)
                        .font(tokens::HAZE_TILE_TITLE_TEXT)
                        .color(palette.outline),
                )
                .child(
                    text(if on { "On" } else { "Off" })
                        .font(tokens::HAZE_CAPTION_TEXT)
                        .color(tint),
                ),
        )
}

/// The mute tile: the same live endpoint as the volume slab.
fn mute_tile(state: &NotchState) -> El {
    let palette = state.palette();
    let muted = state.audio.muted;
    let (glyph, label) = if muted {
        (&icons_haze::MUTE, "Unmute")
    } else {
        (&icons_haze::VOLUME_UP, "Mute")
    };
    bento(state, "mute-toggle", 1, 1)
        .fill(if muted {
            palette.selected
        } else {
            palette.raised
        })
        .hover(tokens::HAZE_HOVER)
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
                .child(icon(glyph, tokens::HAZE_TILE_GLYPH).color(if muted {
                    palette.on_selected
                } else {
                    palette.outline
                }))
                .child(
                    text(if muted { "Muted" } else { "Sound" })
                        .font(tokens::HAZE_TILE_TITLE_TEXT)
                        .color(palette.outline),
                )
                .child(
                    text(state.audio.state_label())
                        .font(tokens::HAZE_CAPTION_TEXT)
                        .color(palette.outline_secondary),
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

/// One honest 1 x 1 unavailable toggle.
fn unavailable_tile(
    state: &NotchState,
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
) -> El {
    let palette = state.palette();
    bento(state, key, 1, 1)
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
                .child(icon(glyph, tokens::HAZE_TILE_GLYPH).color(tokens::TEXT_FAINT))
                .child(
                    text(label)
                        .font(tokens::HAZE_TILE_TITLE_TEXT)
                        .color(palette.outline_faint),
                )
                .child(
                    text("Unavailable")
                        .font(tokens::HAZE_CAPTION_TEXT)
                        .color(palette.outline_faint),
                ),
        )
}

/// The Battery readout closes the Controls row.
fn battery_tile(state: &NotchState) -> El {
    let palette = state.palette();
    bento(state, "qs-battery", 1, 1).child(
        col()
            .w_full()
            .h_full()
            .items_center()
            .justify_center()
            .gap(tokens::TAB_DOT_GAP)
            .child(icon(&icons_haze::BATTERY, tokens::HAZE_TILE_GLYPH).color(tokens::ACCENT_GREEN))
            .child(
                text("Battery")
                    .font(tokens::HAZE_TILE_TITLE_TEXT)
                    .color(palette.outline),
            )
            .child(
                text(state.system.battery_label())
                    .font(tokens::HAZE_CAPTION_TEXT)
                    .color(palette.outline_secondary)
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
