//! The Nothing Controls tab: neutral glass cards over the 8 pt grid, with
//! volume and brightness rails over four squircle toggles. Only an ON toggle
//! fills with the one red accent; rails, values and levels stay monochrome.

use openotch_ui::rune::{El, Icon, Phase, col, el, icon, row, text};
use openotch_ui::slider::{SliderPill, slider_pill};
use openotch_ui::{components, icons_nothing, tokens};

use openotch_platform::audio::AudioCommand;
use openotch_platform::brightness::BrightnessCommand;
use openotch_platform::radios::RadioCommand;

use crate::notch::NotchState;

use super::nothing::{control, dot, squircle};

/// The Controls tab: two sliders, four toggles and the output row.
pub(super) fn controls(state: &NotchState) -> El {
    col()
        .w_full()
        .h_full()
        .gap(tokens::NOTHING_GAP)
        .child(
            row()
                .w_full()
                .h(tokens::NOTHING_TILE_HEIGHT)
                .gap(tokens::NOTHING_GAP)
                .child(volume_tile(state))
                .child(brightness_tile(state)),
        )
        .child(
            row()
                .w_full()
                .h(tokens::NOTHING_TILE_HEIGHT)
                .gap(tokens::NOTHING_GAP)
                .child(radio_tile(
                    state,
                    "qs-wifi",
                    &icons_nothing::WIFI,
                    "WIFI",
                    true,
                ))
                .child(radio_tile(
                    state,
                    "qs-bluetooth",
                    &icons_nothing::BLUETOOTH,
                    "BT",
                    false,
                ))
                .child(unavailable_tile(
                    state,
                    "qs-nightlight",
                    &icons_nothing::MOON,
                    "NIGHT",
                ))
                .child(battery_tile(state)),
        )
        .child(output_row(state))
}

/// The real 0-100% volume rail; the speaker key toggles mute.
fn volume_tile(state: &NotchState) -> El {
    let palette = state.palette();
    let fraction = f32::from(state.audio.volume_percent) / tokens::VOLUME_MAX_PERCENT;
    let (glyph, action) = if state.audio.muted {
        (&icons_nothing::MUTE, "Unmute")
    } else {
        (&icons_nothing::VOLUME_UP, "Mute")
    };
    squircle("volume-slab", tokens::NOTHING_TILE_HEIGHT)
        .grow(1.0)
        .min_w(0.0)
        .px(tokens::NOTHING_TILE_PAD)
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
                .w_full()
                .h_full()
                .justify_center()
                .gap(tokens::NOTHING_TILE_STACK_GAP)
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .gap(tokens::NOTHING_TILE_GAP)
                        .child(
                            el().key("mute-toggle")
                                .size(tokens::NOTHING_MINI_TARGET, tokens::NOTHING_MINI_TARGET)
                                .radius(tokens::NOTHING_MINI_RADIUS)
                                .fill(tokens::NOTHING_GLASS_RAISED)
                                .border(tokens::NOTHING_HAIRLINE_WIDTH, tokens::NOTHING_HAIRLINE)
                                .center()
                                .role("button")
                                .label_static(action)
                                .focusable(true)
                                .on_press(|s: &mut NotchState| {
                                    if let Some(tx) = &s.audio_tx {
                                        let _ = tx.send(AudioCommand::ToggleMute);
                                    }
                                })
                                .press_motion(tokens::NOTHING_FADE, tokens::NOTHING_FADE)
                                .child(
                                    icon(glyph, tokens::NOTHING_MINI_GLYPH).color(palette.outline),
                                ),
                        )
                        .child(
                            text("VOLUME")
                                .font(tokens::NOTHING_CAPTION_TEXT)
                                .color(palette.outline_secondary),
                        )
                        .child(el().grow(1.0))
                        .child(
                            text(state.audio.volume_label())
                                .key("audio-volume")
                                .font(tokens::NOTHING_LABEL_TEXT)
                                .color(if state.audio.muted {
                                    palette.outline_faint
                                } else {
                                    palette.outline
                                }),
                        ),
                )
                .child(pill_slider("volume-slab", fraction)),
        )
}

/// The real brightness rail, or an honest reason when DDC/CI does not answer.
fn brightness_tile(state: &NotchState) -> El {
    let palette = state.palette();
    if !state.brightness.supported {
        let reason = state
            .brightness
            .reason
            .as_deref()
            .unwrap_or("Not available");
        return squircle("brightness-slider", tokens::NOTHING_TILE_HEIGHT)
            .grow(1.0)
            .min_w(0.0)
            .px(tokens::NOTHING_TILE_PAD)
            .child(
                row()
                    .w_full()
                    .h_full()
                    .items_center()
                    .gap(tokens::NOTHING_TILE_GAP)
                    .child(
                        icon(&icons_nothing::BRIGHTNESS, tokens::NOTHING_TILE_GLYPH)
                            .color(palette.outline_faint),
                    )
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .child(
                                text("BRIGHTNESS")
                                    .font(tokens::NOTHING_CAPTION_TEXT)
                                    .color(palette.outline_secondary),
                            )
                            .child(
                                text(reason.to_string())
                                    .key("brightness-note")
                                    .font(tokens::NOTHING_CAPTION_TEXT)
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
    squircle("brightness-slider", tokens::NOTHING_TILE_HEIGHT)
        .grow(1.0)
        .min_w(0.0)
        .px(tokens::NOTHING_TILE_PAD)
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
                .w_full()
                .h_full()
                .justify_center()
                .gap(tokens::NOTHING_TILE_STACK_GAP)
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .gap(tokens::NOTHING_TILE_GAP)
                        .child(
                            icon(&icons_nothing::BRIGHTNESS, tokens::NOTHING_TILE_GLYPH)
                                .color(palette.outline),
                        )
                        .child(
                            text("BRIGHTNESS")
                                .font(tokens::NOTHING_CAPTION_TEXT)
                                .color(palette.outline_secondary),
                        )
                        .child(el().grow(1.0))
                        .child(
                            text(value)
                                .key("brightness-value")
                                .font(tokens::NOTHING_LABEL_TEXT)
                                .color(palette.outline),
                        ),
                )
                .child(pill_slider("brightness-slider", fraction)),
        )
}

/// One 40 pt radio toggle, or the honest unavailable face.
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
    // The only red in Controls: the fill of a toggle that is ON. Everything on
    // the tile flips to the contrast ink chosen for the accent.
    let ink = if on {
        tokens::accent_ink(palette.accent, tokens::NOTHING_BODY, tokens::NOTHING_TEXT)
    } else {
        palette.outline
    };
    let secondary = if on { ink } else { palette.outline_secondary };
    let base = control(key, tokens::NOTHING_TILE_HEIGHT);
    let base = if on {
        base.fill(palette.accent)
            .border(tokens::NOTHING_HAIRLINE_WIDTH, palette.accent)
    } else {
        base
    };
    base.grow(1.0)
        .min_w(0.0)
        .px(tokens::NOTHING_TILE_PAD)
        .role("button")
        .label_static(radio_label(wifi, on))
        .checked(on)
        .focusable(true)
        .on_press(move |s: &mut NotchState| {
            if let Some(tx) = &s.radios_tx {
                let _ = tx.send(RadioCommand::Set { wifi, on: !on });
            }
        })
        .child(
            row()
                .w_full()
                .h_full()
                .items_center()
                .gap(tokens::NOTHING_TILE_GAP)
                .child(icon(glyph, tokens::NOTHING_TILE_GLYPH).color(ink))
                .child(
                    text(label)
                        .grow(1.0)
                        .min_w(0.0)
                        .font(tokens::NOTHING_CAPTION_TEXT)
                        .color(ink)
                        .truncate(),
                )
                .child(dot(secondary, tokens::NOTHING_DOT))
                .child(
                    text(if on { "ON" } else { "OFF" })
                        .font(tokens::NOTHING_CAPTION_TEXT)
                        .color(if on { ink } else { palette.outline_faint }),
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

/// One honest unavailable toggle.
fn unavailable_tile(
    state: &NotchState,
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
) -> El {
    let palette = state.palette();
    control(key, tokens::NOTHING_TILE_HEIGHT)
        .grow(1.0)
        .min_w(0.0)
        .px(tokens::NOTHING_TILE_PAD)
        .role("button")
        .label_static(label)
        .disabled(true)
        .child(
            row()
                .w_full()
                .h_full()
                .items_center()
                .gap(tokens::NOTHING_TILE_GAP)
                .child(icon(glyph, tokens::NOTHING_TILE_GLYPH).color(tokens::NOTHING_TEXT_FAINT))
                .child(
                    text(label)
                        .grow(1.0)
                        .min_w(0.0)
                        .font(tokens::NOTHING_CAPTION_TEXT)
                        .color(palette.outline_faint)
                        .truncate(),
                )
                .child(
                    text("N/A")
                        .font(tokens::NOTHING_CAPTION_TEXT)
                        .color(palette.outline_faint),
                ),
        )
}

/// The Battery readout closes the toggle row.
fn battery_tile(state: &NotchState) -> El {
    let palette = state.palette();
    let snapshot = &state.system.snapshot;
    let glyph = components::battery_icon(
        snapshot.battery_percent,
        snapshot.charging == Some(true),
        tokens::SMALL_CHIP_GLYPH,
        tokens::SMALL_CHIP_GLYPH,
        palette.outline_secondary,
        palette.outline_secondary,
        palette.outline,
    );
    squircle("qs-battery", tokens::NOTHING_TILE_HEIGHT)
        .grow(1.0)
        .min_w(0.0)
        .px(tokens::NOTHING_TILE_PAD)
        .child(
            row()
                .w_full()
                .h_full()
                .items_center()
                .gap(tokens::NOTHING_TILE_GAP)
                .child(glyph)
                .child(
                    text("BATT")
                        .grow(1.0)
                        .min_w(0.0)
                        .font(tokens::NOTHING_CAPTION_TEXT)
                        .color(palette.outline)
                        .truncate(),
                )
                .child(
                    text(match state.system.snapshot.battery_percent {
                        Some(percent) => format!("{percent}%"),
                        None => String::from("--"),
                    })
                    .font(tokens::NOTHING_CAPTION_TEXT)
                    .color(palette.outline_faint),
                ),
        )
}

/// The output row: the current endpoint and its live state.
fn output_row(state: &NotchState) -> El {
    let palette = state.palette();
    let muted = state.audio.muted;
    let (glyph, action) = if muted {
        (&icons_nothing::MUTE, "Unmute")
    } else {
        (&icons_nothing::VOLUME_UP, "Mute")
    };
    row()
        .key("nothing-output")
        .w_full()
        .h(tokens::NOTHING_TILE_HEIGHT)
        .px(tokens::NOTHING_TILE_PAD)
        .gap(tokens::NOTHING_GAP)
        .radius(tokens::NOTHING_RADIUS_TILE)
        .fill(tokens::NOTHING_GLASS)
        .border(tokens::NOTHING_HAIRLINE_WIDTH, tokens::NOTHING_HAIRLINE)
        .items_center()
        .child(
            el().key("output-mute")
                .size(tokens::NOTHING_MINI_TARGET, tokens::NOTHING_MINI_TARGET)
                .radius(tokens::NOTHING_MINI_RADIUS)
                .fill(tokens::NOTHING_GLASS_RAISED)
                .border(tokens::NOTHING_HAIRLINE_WIDTH, tokens::NOTHING_HAIRLINE)
                .center()
                .role("button")
                .label_static(action)
                .focusable(true)
                .on_press(|s: &mut NotchState| {
                    if let Some(tx) = &s.audio_tx {
                        let _ = tx.send(AudioCommand::ToggleMute);
                    }
                })
                .press_motion(tokens::NOTHING_FADE, tokens::NOTHING_FADE)
                .child(icon(glyph, tokens::NOTHING_MINI_GLYPH).color(palette.outline)),
        )
        .child(
            text("OUTPUT")
                .font(tokens::NOTHING_CAPTION_TEXT)
                .color(palette.outline_secondary),
        )
        .child(el().grow(1.0))
        .child(dot(
            if muted || !state.audio.available {
                tokens::NOTHING_TEXT_FAINT
            } else {
                tokens::NOTHING_TEXT
            },
            tokens::NOTHING_DOT,
        ))
        .child(
            text(format!(
                "{} · {}",
                state.audio.volume_label(),
                state.audio.state_label()
            ))
            .font(tokens::NOTHING_CAPTION_TEXT)
            .color(palette.outline_faint),
        )
}

/// One monochrome white-fill pill slider inside a Controls tile.
///
/// The tile itself owns the drag; this paints the 12 pt rounded fill from the
/// left with the white Nothing ink, never the red state accent.
fn pill_slider(key: &'static str, fraction: f32) -> El {
    let tile_width =
        (tokens::NOTHING_QS_WIDTH - 2.0 * tokens::NOTHING_PANEL_PADDING - tokens::NOTHING_GAP)
            / 2.0;
    let width = (tile_width - 2.0 * tokens::NOTHING_TILE_PAD).max(0.0);
    let fraction = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    slider_pill(
        SliderPill::new(
            width,
            tokens::NOTHING_SLIDER_PILL_H,
            tokens::NOTHING_TRACK,
            tokens::NOTHING_TEXT,
            fraction,
        )
        .radius(tokens::NOTHING_SLIDER_PILL_RADIUS)
        .key(format!("{key}-track"))
        .fill_key(format!("{key}-pill-fill")),
    )
}

/// Map a horizontal release on a tile to a whole percent.
fn percent_from_horizontal(x: f32, width: f32) -> u8 {
    if !width.is_finite() || width <= 0.0 || !x.is_finite() {
        return 0;
    }
    ((x / width).clamp(0.0, 1.0) * 100.0).round() as u8
}
