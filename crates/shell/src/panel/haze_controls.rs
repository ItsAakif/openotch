//! The Haze Controls tab: a segmented power row over two rows, each one wide
//! slider beside three 84 x 57 pt icon tiles.
//!
//! Row 1 is Brightness with Wi-Fi, Bluetooth and Clock; row 2 is Battery, Sound
//! and Focus with Volume trailing, so the two sliders sit on opposite corners of
//! the grid like the Haze reference. Every tile is the bright accent with ink
//! content and the tighter 8 pt Controls radius. A slider fills from its bottom
//! edge in the accent over a deep accent track, so its percentage stays legible
//! at every value. A control with no port keeps its honest face: an absent radio
//! or the unported Focus tile says so instead of pretending to work.

use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{Color, El, Icon, Phase, col, el, icon, row, text};
use openotch_ui::{icons_haze, tokens};

use openotch_platform::audio::AudioCommand;
use openotch_platform::brightness::BrightnessCommand;
use openotch_platform::radios::RadioCommand;

use crate::notch::{NotchState, PanelTab};

use super::controls::percent_from_slider;
use super::haze::bevel;

/// The ink for a glyph, caption or value drawn on a bright Haze tile.
const TILE_INK: Color = tokens::PILL_INK;

/// The Controls tab: two slider rows under the power row that `haze` draws.
pub(super) fn controls(state: &NotchState) -> El {
    col()
        .w_full()
        .h_full()
        .gap(tokens::HAZE_GAP)
        .child(
            row()
                .w_full()
                .h(tokens::HAZE_TILE_HEIGHT)
                .gap(tokens::HAZE_GAP)
                .child(brightness_slider(state))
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
                .child(clock_tile(state)),
        )
        .child(
            row()
                .w_full()
                .h(tokens::HAZE_TILE_HEIGHT)
                .gap(tokens::HAZE_GAP)
                .child(battery_tile(state))
                .child(sound_tile(state))
                .child(focus_tile(state))
                .child(volume_slider(state)),
        )
}

/// The deep accent track behind a slider's bright fill.
fn slider_track(state: &NotchState) -> Color {
    tokens::mix(
        tokens::HAZE_PAGE,
        state.palette().accent,
        tokens::HAZE_SLIDER_TRACK_MIX,
    )
}

/// The bright hover step for an enabled tile; it lifts the accent instead of
/// dropping the tile onto the dark raised surface.
fn bright_hover(state: &NotchState) -> Color {
    tokens::lighten(state.palette().accent, 0.10)
}

/// One wide slider tile: the accent track, the accent fill rising from the
/// bottom edge for `fraction` of the height, and the shared Haze bevel.
///
/// The caller adds the ink row and the drag gesture, so the shell is the same
/// for Brightness and Volume.
fn slider_shell(
    state: &NotchState,
    key: &'static str,
    fraction: f32,
    fill_key: &'static str,
) -> El {
    let fraction = clamp_fraction(fraction);
    let radius = tokens::HAZE_CONTROL_RADIUS;
    let track = el()
        .key(key)
        .size(tokens::HAZE_SLIDER_WIDTH, tokens::HAZE_TILE_HEIGHT)
        .radius(radius)
        .clip_rounded(radius)
        .fill(slider_track(state))
        .border(tokens::CARD_BORDER_WIDTH, tokens::HAZE_BORDER);
    let filled = if fraction > 0.0 {
        track.child(
            el().key(fill_key)
                .pin(Some(0.0), None, Some(0.0), Some(0.0))
                .w_full()
                .h(tokens::HAZE_TILE_HEIGHT * fraction)
                .fill(state.palette().accent),
        )
    } else {
        track
    };
    bevel(filled)
}

/// The slider's ink row: the glyph on the leading edge and the live value on the
/// trailing edge, both in ink so they read over the deep track and the fill.
fn slider_row(glyph: &'static Icon, value: String, value_key: &'static str) -> El {
    row()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .px(tokens::HAZE_TILE_PADDING)
        .items_center()
        .justify_between()
        .child(icon(glyph, tokens::HAZE_CONTROL_GLYPH).color(TILE_INK))
        .child(
            text(value)
                .key(value_key)
                .font(tokens::HAZE_SMALL_VALUE_TEXT)
                .color(TILE_INK),
        )
}

/// The real brightness slider, or an honest face when DDC/CI and WMI both
/// refuse the display.
///
/// A drag release maps its vertical position into one `SetPercent`, so the
/// worker's next snapshot stays the source of truth. The gesture matches the
/// fill: the top of the tile is 100% and the bottom is 0%.
fn brightness_slider(state: &NotchState) -> El {
    if !state.brightness.supported {
        return brightness_unavailable(state);
    }
    let fraction = f32::from(state.brightness.percent.unwrap_or(0)) / tokens::VOLUME_MAX_PERCENT;
    let value = match state.brightness.percent {
        Some(percent) => format!("{percent}%"),
        None => String::from("--"),
    };
    slider_shell(state, "brightness-slider", fraction, "brightness-fill")
        .hover(bright_hover(state))
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .on_drag(|s: &mut NotchState, d, _tx| {
            if d.phase == Phase::Up
                && !d.cancelled()
                && let Some(tx) = &s.brightness_tx
            {
                let _ = tx.send(BrightnessCommand::SetPercent(percent_from_slider(d.y, d.h)));
            }
        })
        .child(slider_row(
            &icons_haze::BRIGHTNESS,
            value,
            "brightness-value",
        ))
}

/// The honest Brightness face: a raised dashed track carrying the platform's
/// reason instead of a fake 0% fill.
fn brightness_unavailable(state: &NotchState) -> El {
    let reason = state
        .brightness
        .reason
        .as_deref()
        .unwrap_or("Not available");
    let radius = tokens::HAZE_CONTROL_RADIUS;
    el().key("brightness-slider")
        .size(tokens::HAZE_SLIDER_WIDTH, tokens::HAZE_TILE_HEIGHT)
        .radius(radius)
        .clip_rounded(radius)
        .fill(state.palette().raised)
        .border(tokens::CARD_BORDER_WIDTH, tokens::DASH_BORDER)
        .border_dash(tokens::DASH_ON, tokens::DASH_OFF)
        // Consume the press so a disabled tile never bubbles to the notch pin.
        .on_background_press(|_s: &mut NotchState| {})
        .role("button")
        .label_static("Brightness unavailable")
        .disabled(true)
        .child(
            row()
                .w_full()
                .h_full()
                .px(tokens::HAZE_TILE_PADDING)
                .gap(tokens::HAZE_TILE_PADDING)
                .items_center()
                .child(
                    icon(&icons_haze::BRIGHTNESS, tokens::HAZE_CONTROL_GLYPH)
                        .color(tokens::TEXT_FAINT),
                )
                .child(
                    col().grow(1.0).min_w(0.0).items_end().child(
                        text(reason.to_string())
                            .key("brightness-note")
                            .w_full()
                            .font(tokens::HAZE_CAPTION_TEXT)
                            .color(tokens::TEXT_FAINT)
                            .truncate(),
                    ),
                ),
        )
}

/// The real 0-100% volume slider. The music glyph marks it as the media volume
/// and turns into the mute glyph while the endpoint is muted.
fn volume_slider(state: &NotchState) -> El {
    let fraction = f32::from(state.audio.volume_percent) / tokens::VOLUME_MAX_PERCENT;
    let glyph = if state.audio.muted {
        &icons_haze::MUTE
    } else {
        &icons_haze::MUSIC
    };
    slider_shell(state, "volume-slab", fraction, "volume-fill")
        .hover(bright_hover(state))
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .on_drag(|s: &mut NotchState, d, _tx| {
            if d.phase == Phase::Up
                && !d.cancelled()
                && let Some(tx) = &s.audio_tx
            {
                let _ = tx.send(AudioCommand::SetPercent(percent_from_slider(d.y, d.h)));
            }
        })
        .child(slider_row(
            glyph,
            state.audio.volume_label(),
            "audio-volume",
        ))
}

/// The bright 84 x 57 icon tile: the accent fill, the 8 pt Controls radius and
/// the shared Haze bevel.
fn icon_tile(state: &NotchState, key: &'static str) -> El {
    let radius = tokens::HAZE_CONTROL_RADIUS;
    bevel(
        el().key(key)
            .size(tokens::HAZE_CONTROL_TILE_WIDTH, tokens::HAZE_TILE_HEIGHT)
            .radius(radius)
            .clip_rounded(radius)
            .fill(state.palette().accent)
            .border(tokens::CARD_BORDER_WIDTH, tokens::HAZE_BORDER),
    )
}

/// The centred glyph over its state caption, both dimmed together when the
/// control is off or unavailable.
fn tile_body(glyph: &'static Icon, caption: impl Into<String>, opacity: f32) -> El {
    col()
        .w_full()
        .h_full()
        .px(tokens::HAZE_CONTROL_TILE_PADDING)
        .items_center()
        .justify_center()
        .gap(tokens::TAB_DOT_GAP)
        .opacity(opacity)
        .child(icon(glyph, tokens::HAZE_CONTROL_GLYPH).color(TILE_INK))
        .child(
            text(caption)
                .font(tokens::HAZE_TILE_CAPTION_TEXT)
                .color(TILE_INK)
                .truncate(),
        )
}

/// One bright radio tile, or the honest unavailable face when the port is
/// absent. The glyph and the caption dim together while the radio is off.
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
    let opacity = if on {
        1.0
    } else {
        tokens::HAZE_CONTROL_IDLE_OPACITY
    };
    icon_tile(state, key)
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
        .child(tile_body(glyph, if on { "On" } else { "Off" }, opacity))
}

/// The Clock tile: the live 12-hour label, and a press opens the clock tab.
fn clock_tile(state: &NotchState) -> El {
    icon_tile(state, "qs-clock")
        .hover(bright_hover(state))
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .role("button")
        .label_static("Clock")
        .focusable(true)
        .on_press(|s: &mut NotchState| s.panel = PanelTab::Timer)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(tile_body(
            &icons_haze::TIMER,
            state.clock_label.clone(),
            1.0,
        ))
}

/// The Battery readout: `87%`, `Plugged in` or an honest `No battery`.
fn battery_tile(state: &NotchState) -> El {
    icon_tile(state, "qs-battery")
        .role("group")
        .label_static("Battery")
        .child(tile_body(
            &icons_haze::BATTERY,
            state.system.battery_label(),
            1.0,
        ))
}

/// The Sound tile on the same live endpoint as the volume slider: the bell reads
/// as the sound control while it is on and the mute glyph takes over when muted.
fn sound_tile(state: &NotchState) -> El {
    let muted = state.audio.muted;
    let (glyph, action) = if muted {
        (&icons_haze::MUTE, "Unmute")
    } else {
        (&icons_haze::BELL, "Mute")
    };
    let opacity = if state.audio.available {
        1.0
    } else {
        tokens::HAZE_CONTROL_IDLE_OPACITY
    };
    icon_tile(state, "mute-toggle")
        .hover(bright_hover(state))
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .role("button")
        .label_static(action)
        .checked(muted)
        .focusable(true)
        .on_press(|s: &mut NotchState| {
            if let Some(tx) = &s.audio_tx {
                let _ = tx.send(AudioCommand::ToggleMute);
            }
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(tile_body(glyph, state.audio.state_label(), opacity))
}

/// The Focus tile: no focus-assist port exists in this build, so it stays a
/// visible, named, disabled tile that says `Unavailable`.
fn focus_tile(state: &NotchState) -> El {
    unavailable_tile(state, "qs-focus", &icons_haze::MOON, "Focus")
}

/// One honest icon tile: no press, no toggle, a plain `Unavailable` caption.
fn unavailable_tile(
    state: &NotchState,
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
) -> El {
    icon_tile(state, key)
        // Consume the press so a disabled tile never bubbles to the notch pin.
        .on_background_press(|_s: &mut NotchState| {})
        .role("button")
        .label_static(label)
        .disabled(true)
        .child(tile_body(
            glyph,
            "Unavailable",
            tokens::HAZE_CONTROL_IDLE_OPACITY,
        ))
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

/// Clamp a fill fraction to `0.0..=1.0`, treating NaN as zero.
fn clamp_fraction(fraction: f32) -> f32 {
    if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    }
}
