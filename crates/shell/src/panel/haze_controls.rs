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

/// The Controls tab: two 2 x 1 sliders above four 1 x 1 tiles.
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
                .child(brightness_tile(state)),
        )
        .child(
            row()
                .w_full()
                .gap(tokens::HAZE_GAP)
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
                ))
                .child(unavailable_tile(
                    state,
                    "qs-nightlight",
                    &icons_haze::MOON,
                    "Night light",
                ))
                .child(battery_tile(state)),
        )
}

/// A 2 x 1 horizontal fill tile.
fn slider_shell(
    state: &NotchState,
    key: &'static str,
    fill_key: &'static str,
    fraction: f32,
) -> El {
    let palette = state.palette();
    let fraction = clamp_fraction(fraction);
    let mut fill = row().absolute(0.0, 0.0).w_full().h_full();
    if fraction > 0.0 {
        fill = fill.child(
            el().key(fill_key)
                .h_full()
                .grow(fraction)
                .min_w(0.0)
                .fill(palette.accent),
        );
    }
    if fraction < 1.0 {
        fill = fill.child(el().h_full().grow(1.0 - fraction).min_w(0.0));
    }
    bento(state, key, 2, 1).child(fill)
}

/// The real 0-100% volume tile; the speaker chip toggles mute and a horizontal
/// release sets the master volume.
fn volume_tile(state: &NotchState) -> El {
    let palette = state.palette();
    let fraction = f32::from(state.audio.volume_percent) / tokens::VOLUME_MAX_PERCENT;
    let (glyph, action) = if state.audio.muted {
        (&icons_haze::MUTE, "Unmute")
    } else {
        (&icons_haze::VOLUME_UP, "Mute")
    };
    slider_shell(state, "volume-slab", "volume-fill", fraction)
        .on_drag(|s: &mut NotchState, d, _tx| {
            if d.phase == Phase::Up
                && !d.cancelled()
                && let Some(tx) = &s.audio_tx
            {
                let _ = tx.send(AudioCommand::SetPercent(percent_from_horizontal(d.x, d.w)));
            }
        })
        .child(
            row()
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .px(tokens::HAZE_TILE_PADDING)
                .gap(tokens::CARD_GAP)
                .items_center()
                .child(
                    el().key("mute-toggle")
                        .size(tokens::CONTROL_HEIGHT, tokens::CONTROL_HEIGHT)
                        .radius(tokens::CONTROL_RADIUS)
                        .fill(palette.outline_secondary.alpha(tokens::CHIP_TINT_ALPHA))
                        .center()
                        .role("button")
                        .label_static(action)
                        .focusable(true)
                        .on_press(|s: &mut NotchState| {
                            if let Some(tx) = &s.audio_tx {
                                let _ = tx.send(AudioCommand::ToggleMute);
                            }
                        })
                        .press_motion(motion::SNAPPY, motion::SNAPPY)
                        .press_scale(tokens::PRESS_SCALE)
                        .child(icon(glyph, tokens::HAZE_TILE_GLYPH).color(palette.outline)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(tokens::TAB_DOT_GAP)
                        .child(
                            text("Volume")
                                .font(tokens::HAZE_TILE_TITLE_TEXT)
                                .color(palette.outline),
                        )
                        .child(
                            row()
                                .gap(tokens::TAB_DOT_GAP)
                                .items_center()
                                .child(
                                    text(state.audio.volume_label())
                                        .key("audio-volume")
                                        .font(tokens::HAZE_CAPTION_TEXT)
                                        .color(palette.on_selected),
                                )
                                .child(
                                    text(state.audio.state_label())
                                        .key("audio-state")
                                        .font(tokens::HAZE_CAPTION_TEXT)
                                        .color(palette.on_selected),
                                ),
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
        return bento(state, "brightness-slider", 2, 1)
            .padding(tokens::HAZE_TILE_PADDING)
            .child(
                row()
                    .w_full()
                    .h_full()
                    .gap(tokens::CARD_GAP)
                    .items_center()
                    .child(
                        icon(&icons_haze::BRIGHTNESS, tokens::HAZE_TILE_GLYPH)
                            .color(palette.outline_faint),
                    )
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .child(
                                text("Brightness")
                                    .font(tokens::HAZE_TILE_TITLE_TEXT)
                                    .color(palette.outline_secondary),
                            )
                            .child(
                                text(reason.to_string())
                                    .key("brightness-note")
                                    .font(tokens::HAZE_CAPTION_TEXT)
                                    .color(palette.outline_faint)
                                    .truncate(),
                            ),
                    ),
            );
    }
    let fraction = f32::from(state.brightness.percent.unwrap_or(0)) / tokens::VOLUME_MAX_PERCENT;
    let value = match state.brightness.percent {
        Some(percent) => format!("{percent}%"),
        None => String::from("--"),
    };
    slider_shell(state, "brightness-slider", "brightness-fill", fraction)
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
            row()
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .px(tokens::HAZE_TILE_PADDING)
                .items_center()
                .justify_between()
                .child(
                    row()
                        .gap(tokens::CARD_GAP)
                        .items_center()
                        .child(
                            icon(&icons_haze::BRIGHTNESS, tokens::HAZE_TILE_GLYPH)
                                .color(palette.outline),
                        )
                        .child(
                            text("Brightness")
                                .font(tokens::HAZE_TILE_TITLE_TEXT)
                                .color(palette.outline),
                        ),
                )
                .child(
                    text(value)
                        .key("brightness-value")
                        .font(tokens::HAZE_TILE_TITLE_TEXT)
                        .color(palette.outline),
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
    el().key(key)
        .size(tokens::HAZE_TILE_WIDTH, tokens::HAZE_TILE_HEIGHT)
        .radius(tokens::HAZE_TILE_RADIUS)
        .clip_rounded(tokens::HAZE_TILE_RADIUS)
        .fill(if on { palette.hover } else { palette.raised })
        .border(tokens::CARD_BORDER_WIDTH, tokens::HAZE_BORDER)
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
