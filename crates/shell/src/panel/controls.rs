//! The Controls tab: brightness and volume slabs, the quick-settings grid and
//! the power-mode footer.

use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{Color, El, Phase, col, el, icon, row, text};
use openotch_ui::{components, icons, tokens};

use openotch_platform::audio::AudioCommand;
use openotch_platform::brightness::BrightnessCommand;
use openotch_platform::radios::RadioCommand;

use crate::notch::NotchState;

/// The Controls tab: two tall fill slabs and a 3 x 2 grid of quick tiles.
///
/// The body is pulled 8 pt into each surrounding panel gap so the slabs reach
/// their measured ~140 pt height while the rail stays 34 pt and the footer 39.
pub(super) fn panel(state: &NotchState) -> El {
    row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .my(tokens::CONTROLS_BODY_NUDGE)
        .gap(tokens::PANEL_GAP)
        .child(brightness_slab(state))
        .child(volume_slab(state))
        .child(controls_grid(state))
}

/// One tall fill slab: a raised track with a bone fill from the bottom.
///
/// The fill and the content are two absolute layers over the same box, so the
/// value can sit inside the top while the glyph sits inside the bottom fill.
fn slab_shell(state: &NotchState, fraction: f32, fill_key: &'static str) -> El {
    let fraction = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut fill = col().absolute(0.0, 0.0).w_full().h_full();
    if fraction < 1.0 {
        fill = fill.child(el().w_full().grow(1.0 - fraction).min_h(0.0));
    }
    if fraction > 0.0 {
        fill = fill.child(
            el().key(fill_key)
                .w_full()
                .grow(fraction)
                .min_h(0.0)
                .fill(tokens::PILL_BONE),
        );
    }
    el().w(tokens::CONTROL_SLAB_WIDTH)
        .h_full()
        .min_w(0.0)
        .radius(tokens::CONTROL_SLAB_RADIUS)
        .fill(state.surface.raised())
        .clip_rounded(tokens::CONTROL_SLAB_RADIUS)
        .child(fill)
}

/// The value inside a slab's top edge: ink over a full fill, bone over the track.
fn slab_value(key: &'static str, label: String, fraction: f32) -> El {
    text(label)
        .key(key)
        .font(tokens::CONTROL_TILE_TITLE_TEXT)
        .color(slab_ink(fraction))
}

/// The ink colour for a slab value or glyph at this fill fraction.
pub(super) fn slab_ink(fraction: f32) -> Color {
    if fraction.is_finite() && fraction >= tokens::CONTROL_SLAB_INK_FRACTION {
        tokens::PILL_INK
    } else {
        tokens::TEXT_PRIMARY
    }
}

/// The ink colour for a glyph or step that sits inside the bottom fill.
pub(super) fn slab_glyph_ink(fraction: f32) -> Color {
    if fraction.is_finite() && fraction >= tokens::CONTROL_SLAB_GLYPH_INK_FRACTION {
        tokens::PILL_INK
    } else {
        tokens::TEXT_PRIMARY
    }
}

/// The ink colour for a step or sun sitting near the slab's bottom edge.
pub(super) fn slab_step_ink(fraction: f32) -> Color {
    if fraction.is_finite() && fraction >= tokens::CONTROL_SLAB_STEP_INK_FRACTION {
        tokens::PILL_INK
    } else {
        tokens::TEXT_PRIMARY
    }
}

/// The brightness slab: a sun glyph and the reported value inside the fill.
///
/// A supported display gets the same tall fill track as Volume, bound to the
/// reported percentage; dragging the slab sends one `SetPercent` on release, so
/// the worker's next snapshot stays the source of truth.
fn brightness_slab(state: &NotchState) -> El {
    if !state.brightness.supported {
        return brightness_unavailable(state.brightness.reason.as_deref());
    }

    let fraction = (f32::from(state.brightness.percent.unwrap_or(0)) / tokens::VOLUME_MAX_PERCENT)
        .clamp(0.0, 1.0);
    let value = match state.brightness.percent {
        Some(percent) => format!("{percent}%"),
        None => String::from("--"),
    };
    slab_shell(state, fraction, "brightness-fill")
        .key("brightness-slider")
        .on_drag(|s: &mut NotchState, d, _tx| {
            // The fill grows from the bottom, so a release at the top is 100%
            // and one at the bottom is 0%.
            if d.phase == Phase::Up
                && !d.cancelled()
                && let Some(tx) = &s.brightness_tx
            {
                let percent = percent_from_slider(d.y, d.h);
                // A closed worker leaves the last snapshot on screen.
                let _ = tx.send(BrightnessCommand::SetPercent(percent));
            }
        })
        .child(
            col()
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .padding(tokens::CONTROL_SLAB_PADDING)
                .justify_between()
                .items_center()
                .child(slab_value("brightness-value", value, fraction))
                .child(
                    icon(&icons::BRIGHTNESS, tokens::CONTROL_SLAB_GLYPH)
                        .color(slab_step_ink(fraction)),
                ),
        )
}

/// The volume slab: the live value inside the top and a speaker, `-` and `+`
/// inside the bottom fill. The fill is the real 0-100% master volume.
fn volume_slab(state: &NotchState) -> El {
    let fraction =
        (f32::from(state.audio.volume_percent) / tokens::VOLUME_MAX_PERCENT).clamp(0.0, 1.0);
    let glyph = if state.audio.muted {
        &icons::MUTE
    } else {
        &icons::VOLUME_UP
    };
    slab_shell(state, fraction, "volume-fill")
        .key("volume-slab")
        .child(
            col()
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .padding(tokens::CONTROL_SLAB_PADDING)
                .justify_between()
                .items_center()
                .child(slab_value(
                    "audio-volume",
                    state.audio.volume_label(),
                    fraction,
                ))
                .child(
                    col()
                        .items_center()
                        .gap(tokens::TAB_DOT_GAP)
                        .child(
                            icon(glyph, tokens::CONTROL_SLAB_GLYPH).color(slab_glyph_ink(fraction)),
                        )
                        .child(
                            row()
                                .gap(tokens::TAB_DOT_GAP)
                                .child(volume_step_button(
                                    "vol-down",
                                    "-",
                                    "Volume down",
                                    AudioCommand::VolumeDown,
                                    fraction,
                                ))
                                .child(volume_step_button(
                                    "vol-up",
                                    "+",
                                    "Volume up",
                                    AudioCommand::VolumeUp,
                                    fraction,
                                )),
                        ),
                ),
        )
}

/// One 32 pt volume step inside the volume slab.
fn volume_step_button(
    key: &'static str,
    label: &'static str,
    accessible: &'static str,
    command: AudioCommand,
    fraction: f32,
) -> El {
    el().key(key)
        .size(tokens::CONTROL_HEIGHT, tokens::CONTROL_HEIGHT)
        .radius(tokens::CONTROL_HEIGHT / 2.0)
        .fill(tokens::TRANSPARENT)
        .center()
        .role("button")
        .label_static(accessible)
        .focusable(true)
        .on_press(move |s: &mut NotchState| {
            if let Some(tx) = &s.audio_tx {
                // A closed worker leaves the last snapshot on screen.
                let _ = tx.send(command);
            }
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(
            text(label)
                .font(tokens::TITLE_TEXT)
                .color(slab_step_ink(fraction)),
        )
}

/// The dashed Brightness placeholder for a display without DDC/CI brightness.
///
/// The headless default carries no reason and renders the honest "not available
/// yet" note. A live read that fails adds the platform's sentence instead of
/// pretending the slab can move.
fn brightness_unavailable(reason: Option<&str>) -> El {
    let card = col()
        .key("brightness-slab")
        .w(tokens::CONTROL_SLAB_WIDTH)
        .h_full()
        .min_w(0.0)
        .padding(tokens::CONTROL_SLAB_PADDING)
        .radius(tokens::CONTROL_SLAB_RADIUS)
        .border(tokens::CARD_BORDER_WIDTH, tokens::DASH_BORDER)
        .border_dash(tokens::DASH_ON, tokens::DASH_OFF)
        .items_center()
        .justify_between()
        .child(
            text("Brightness")
                .font(tokens::CAPTION_TEXT)
                .color(tokens::TEXT_FAINT),
        );
    match reason {
        Some(reason) => card
            .child(
                text("Not available yet")
                    .font(tokens::CONTROL_TILE_STATE_TEXT)
                    .color(tokens::TEXT_FAINT),
            )
            .child(
                text(reason.to_string())
                    .key("brightness-note")
                    .font(tokens::CONTROL_TILE_STATE_TEXT)
                    .color(tokens::TEXT_FAINT)
                    .wrap(),
            )
            .child(icon(&icons::BRIGHTNESS, tokens::CONTROL_SLAB_GLYPH).color(tokens::TEXT_FAINT)),
        None => card
            .child(
                text("Not available yet")
                    .key("brightness-note")
                    .font(tokens::CONTROL_TILE_STATE_TEXT)
                    .color(tokens::TEXT_FAINT)
                    .wrap(),
            )
            .child(icon(&icons::BRIGHTNESS, tokens::CONTROL_SLAB_GLYPH).color(tokens::TEXT_FAINT)),
    }
}

/// Map a vertical release on the fill track to a whole percent.
///
/// The fill grows from the bottom, so `y == 0` is 100% and `y == height` is 0%.
/// A zero or non-finite height is treated as 0%.
#[must_use]
pub(super) fn percent_from_slider(y: f32, height: f32) -> u8 {
    if !height.is_finite() || height <= 0.0 || !y.is_finite() {
        return 0;
    }
    let fraction = (1.0 - y / height).clamp(0.0, 1.0);
    (fraction * 100.0).round() as u8
}

/// The quick-settings grid: Wi-Fi, Bluetooth and Night light above Focus, Mute
/// and Battery. Three equal columns and two equal rows fill the content band.
fn controls_grid(state: &NotchState) -> El {
    col()
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .gap(tokens::PANEL_GAP)
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(tokens::PANEL_GAP)
                .child(radio_tile(
                    state,
                    "qs-wifi",
                    "controls-wifi",
                    &icons::ACTIVITY,
                    "Wi-Fi",
                    true,
                    tokens::ACCENT_BLUE,
                ))
                .child(radio_tile(
                    state,
                    "qs-bluetooth",
                    "controls-bluetooth",
                    &icons::MUSIC,
                    "Bluetooth",
                    false,
                    tokens::ACCENT_BLUE,
                ))
                .child(unavailable_tile(
                    "qs-nightlight",
                    "controls-nightlight",
                    &icons::BRIGHTNESS,
                    "Night light",
                    tokens::TEXT_SECONDARY,
                )),
        )
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(tokens::PANEL_GAP)
                .child(unavailable_tile(
                    "qs-focus",
                    "controls-focus",
                    &icons::TIMER,
                    "Focus",
                    tokens::ACCENT_PURPLE,
                ))
                .child(mute_tile(state))
                .child(battery_tile(state)),
        )
}

/// The body of one quick-settings tile: a 28 pt icon circle, a 13/600 title and
/// an 11 pt state line, all left-aligned in the tile.
fn qs_tile_body(
    icon_key: &'static str,
    glyph: &'static openotch_ui::rune::Icon,
    tint: Color,
    title: &'static str,
    status: impl Into<String>,
    faint: bool,
    status_key: Option<&'static str>,
) -> El {
    let mut status_text = text(status)
        .font(tokens::CONTROL_TILE_STATE_TEXT)
        .color(if faint {
            tokens::TEXT_FAINT
        } else {
            tokens::TEXT_SECONDARY
        })
        .truncate();
    if let Some(key) = status_key {
        status_text = status_text.key(key);
    }
    col()
        .w_full()
        .h_full()
        .gap(tokens::CONTROL_TILE_ICON_GAP)
        .items_start()
        .child(
            el().key(icon_key)
                .size(
                    tokens::CONTROL_TILE_ICON_SIZE,
                    tokens::CONTROL_TILE_ICON_SIZE,
                )
                .radius(tokens::CONTROL_TILE_ICON_RADIUS)
                .fill(tint.alpha(tokens::CHIP_TINT_ALPHA))
                .center()
                .child(icon(glyph, tokens::CONTROL_TILE_GLYPH).color(if faint {
                    tokens::TEXT_FAINT
                } else {
                    tint
                })),
        )
        .child(
            text(title)
                .font(tokens::CONTROL_TILE_TITLE_TEXT)
                .color(if faint {
                    tokens::TEXT_FAINT
                } else {
                    tokens::TEXT_PRIMARY
                })
                .truncate(),
        )
        .child(status_text)
}

/// One Wi-Fi or Bluetooth tile: a real toggle when the radio exists, an honest
/// unavailable tile carrying the missing-radio reason when it does not.
fn radio_tile(
    state: &NotchState,
    key: &'static str,
    icon_key: &'static str,
    glyph: &'static openotch_ui::rune::Icon,
    label: &'static str,
    wifi: bool,
    tint: Color,
) -> El {
    let radio_state = if wifi {
        state.radios.wifi
    } else {
        state.radios.bluetooth
    };
    let Some(on) = radio_state else {
        return unavailable_tile(key, icon_key, glyph, label, tint);
    };
    components::tinted_tile(tint)
        .key(key)
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .padding(tokens::CONTROL_TILE_INSET)
        .radius(tokens::CONTROL_TILE_RADIUS)
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .role("button")
        .label_static(radio_label(wifi, on))
        .focusable(true)
        .on_press(move |s: &mut NotchState| {
            if let Some(tx) = &s.radios_tx {
                // A closed worker leaves the last snapshot on screen.
                let _ = tx.send(RadioCommand::Set { wifi, on: !on });
            }
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(qs_tile_body(
            icon_key,
            glyph,
            tint,
            label,
            if on { "On" } else { "Off" },
            false,
            None,
        ))
}

/// The accessible name for a radio toggle, including its current state.
#[must_use]
fn radio_label(wifi: bool, on: bool) -> &'static str {
    match (wifi, on) {
        (true, true) => "Wi-Fi on",
        (true, false) => "Wi-Fi off",
        (false, true) => "Bluetooth on",
        (false, false) => "Bluetooth off",
    }
}

/// The Mute tile: the whole tile is the toggle and reports the endpoint state.
fn mute_tile(state: &NotchState) -> El {
    let (glyph, action_label) = if state.audio.muted {
        (&icons::VOLUME_UP, "Unmute")
    } else {
        (&icons::MUTE, "Mute")
    };
    let status = match state.audio.state_label() {
        "On" => "Sound on",
        other => other,
    };
    components::tile(state.surface.hover())
        .key("mute-toggle")
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .padding(tokens::CONTROL_TILE_INSET)
        .radius(tokens::CONTROL_TILE_RADIUS)
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .role("button")
        .label_static(action_label)
        .focusable(true)
        .on_press(|s: &mut NotchState| {
            if let Some(tx) = &s.audio_tx {
                // A closed worker leaves the last snapshot on screen.
                let _ = tx.send(AudioCommand::ToggleMute);
            }
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(qs_tile_body(
            "qs-mute",
            glyph,
            tokens::TEXT_SECONDARY,
            "Mute",
            status,
            !state.audio.available,
            Some("audio-state"),
        ))
}

/// The Battery tile: a readout, not a toggle.
fn battery_tile(state: &NotchState) -> El {
    components::tinted_tile(tokens::ACCENT_GREEN)
        .key("qs-battery")
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .padding(tokens::CONTROL_TILE_INSET)
        .radius(tokens::CONTROL_TILE_RADIUS)
        .child(qs_tile_body(
            "controls-battery",
            &icons::BATTERY,
            tokens::ACCENT_GREEN,
            "Battery",
            state.system.battery_label(),
            false,
            None,
        ))
}

/// One honest unavailable tile: no press, no switch, a plain "Unavailable".
fn unavailable_tile(
    key: &'static str,
    icon_key: &'static str,
    glyph: &'static openotch_ui::rune::Icon,
    label: &'static str,
    tint: Color,
) -> El {
    components::tinted_tile(tint)
        .key(key)
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .padding(tokens::CONTROL_TILE_INSET)
        .radius(tokens::CONTROL_TILE_RADIUS)
        // Consume the press so a disabled tile never bubbles to the notch pin.
        .on_background_press(|_s: &mut NotchState| {})
        .role("button")
        .label_static(label)
        .disabled(true)
        .child(qs_tile_body(
            icon_key,
            glyph,
            tint,
            label,
            "Unavailable",
            true,
            None,
        ))
}

/// The Controls footer tray: one segmented Battery / Balanced / Performance tray.
///
/// No power-mode port exists in this build, so every segment is rendered, named
/// and visible but inert and disabled; Battery is therefore also disabled when no
/// battery is present. Balanced keeps the bone selected pill so the tray still
/// reads as a control, ready for a real port.
pub(super) fn footer(state: &NotchState) -> El {
    row()
        .key("controls-powermode")
        .w_full()
        .h(tokens::FOOTER_TRAY_HEIGHT)
        .padding(tokens::POWER_TRAY_PADDING)
        .gap(tokens::POWER_SEGMENT_GAP)
        .radius(tokens::POWER_TRAY_RADIUS)
        .fill(state.surface.raised())
        .role("group")
        .label_static("Power mode")
        .child(power_segment("qs-power-battery", "Battery", false, true))
        .child(power_segment("qs-power-balanced", "Balanced", true, true))
        .child(power_segment(
            "qs-power-performance",
            "Performance",
            false,
            true,
        ))
}

/// One power segment: the selected pill is bone with ink text, an unavailable
/// segment keeps its label visible in faint text.
fn power_segment(key: &'static str, label: &'static str, selected: bool, disabled: bool) -> El {
    let (fill, color) = if selected {
        (tokens::PILL_BONE, tokens::PILL_INK)
    } else if disabled {
        (tokens::TRANSPARENT, tokens::TEXT_FAINT)
    } else {
        (tokens::TRANSPARENT, tokens::TEXT_SECONDARY)
    };
    el().key(key)
        .grow(1.0)
        .h(tokens::POWER_SEGMENT_HEIGHT)
        .px(tokens::POWER_SEGMENT_PADDING)
        .radius(tokens::POWER_SEGMENT_RADIUS)
        .fill(fill)
        .center()
        .role("button")
        .label_static(label)
        .checked(selected)
        .disabled(disabled)
        .child(text(label).font(tokens::POWER_SEGMENT_TEXT).color(color))
}
