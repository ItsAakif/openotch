//! The Haze Controls tab: two rows, each one wide horizontal slider beside
//! three 84 x 57 pt icon tiles.
//!
//! Row 1 is Brightness with Wi-Fi, Bluetooth and Clock; row 2 is Battery, Sound
//! and Focus with Volume trailing, so the two sliders sit on opposite corners of
//! the grid like the Haze reference. A live tile is the bright accent with ink
//! content; an off or unavailable tile is a grey raised component with a light
//! grey glyph, never the accent. A slider fills from its left edge in the accent
//! over a dark page-and-raised grey; the value and glyph are drawn directly with
//! ink chosen from their position over the fill, so they read at every
//! percentage. A drag release maps its horizontal position into one `SetPercent`.

use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{Color, El, Icon, Phase, col, el, icon, row, text};
use openotch_ui::{components, icons_haze, tokens};

use openotch_platform::audio::AudioCommand;
use openotch_platform::brightness::BrightnessCommand;
use openotch_platform::radios::RadioCommand;

use crate::notch::{NotchState, PanelTab};

use super::haze::bevel;
use super::{slider_glyph, slider_value};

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

/// The bright hover step for a live tile; the off tiles keep the raised hover.
fn tile_hover(state: &NotchState, active: bool) -> Color {
    if active {
        tokens::lighten(state.palette().accent, 0.10)
    } else {
        state.palette().hover
    }
}

/// The hover step for a slider stays on the dark grey track rather than turning
/// the empty half bright and hiding the fill edge.
fn slider_hover(state: &NotchState) -> Color {
    tokens::lighten(state.theme_tokens().slider_track(), 0.08)
}

/// One wide slider tile: the dark grey track, the bright accent fill growing
/// from the left edge for `fraction` of the width, and the shared light model.
///
/// The caller adds the chip row and the drag gesture, so the shell is the same
/// for Brightness and Volume.
fn slider_shell(
    state: &NotchState,
    key: &'static str,
    fraction: f32,
    fill_key: &'static str,
) -> El {
    let fraction = clamp_fraction(fraction);
    let radius = tokens::HAZE_CONTROL_RADIUS;
    let track_color = state.theme_tokens().slider_track();
    let track = el()
        .key(key)
        .size(tokens::HAZE_SLIDER_WIDTH, tokens::HAZE_TILE_HEIGHT)
        .radius(radius)
        .clip_rounded(radius)
        .fill(track_color)
        .border(tokens::CARD_BORDER_WIDTH, tokens::HAZE_BORDER);
    let filled = if fraction > 0.0 {
        track.child(
            el().key(fill_key)
                .pin(Some(0.0), Some(0.0), None, None)
                .w(tokens::HAZE_SLIDER_WIDTH * fraction)
                .h(tokens::HAZE_TILE_HEIGHT)
                .fill(state.palette().accent),
        )
    } else {
        track
    };
    bevel(filled, track_color)
}

/// The slider's content row: the glyph on the leading edge and the live value on
/// the trailing edge, each drawn directly on the track/fill.
fn slider_row(
    state: &NotchState,
    glyph: &'static Icon,
    value: String,
    value_key: &'static str,
    fraction: f32,
) -> El {
    let icon_ink = slider_ink(state, fraction, tokens::HAZE_SLIDER_ICON_INK_FRACTION);
    let value_ink = slider_ink(state, fraction, tokens::HAZE_SLIDER_VALUE_INK_FRACTION);
    row()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .px(tokens::HAZE_TILE_PADDING)
        .items_center()
        .justify_between()
        .child(slider_glyph(glyph, tokens::HAZE_CONTROL_GLYPH, icon_ink))
        .child(slider_value(
            value,
            value_key,
            tokens::HAZE_SMALL_VALUE_TEXT,
            value_ink,
        ))
}

/// The ink for a slider glyph or value at this fill fraction.
///
/// Dark ink reads on the bright accent once the fill reaches the element; light
/// ink reads on the dark track before it does. A non-finite fraction is treated
/// as empty.
fn slider_ink(state: &NotchState, fraction: f32, threshold: f32) -> Color {
    if fraction.is_finite() && fraction > threshold {
        tokens::PILL_INK
    } else {
        state.palette().outline
    }
}

/// The real brightness slider, or an honest face when DDC/CI and WMI both
/// refuse the display.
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
        .hover(slider_hover(state))
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .on_drag(|s: &mut NotchState, d, _tx| {
            if d.phase == Phase::Up
                && !d.cancelled()
                && let Some(tx) = &s.brightness_tx
            {
                let _ = tx.send(BrightnessCommand::SetPercent(percent_from_slider_x(
                    d.x, d.w,
                )));
            }
        })
        .child(slider_row(
            state,
            &icons_haze::BRIGHTNESS,
            value,
            "brightness-value",
            clamp_fraction(fraction),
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
        .hover(slider_hover(state))
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .on_drag(|s: &mut NotchState, d, _tx| {
            if d.phase == Phase::Up
                && !d.cancelled()
                && let Some(tx) = &s.audio_tx
            {
                let _ = tx.send(AudioCommand::SetPercent(percent_from_slider_x(d.x, d.w)));
            }
        })
        .child(slider_row(
            state,
            glyph,
            state.audio.volume_label(),
            "audio-volume",
            clamp_fraction(fraction),
        ))
}

/// One 84 x 57 icon tile: the bright accent when live, the grey raised
/// component when off, and the shared light model.
fn icon_tile(state: &NotchState, key: &'static str, active: bool) -> El {
    let radius = tokens::HAZE_CONTROL_RADIUS;
    let fill = if active {
        state.palette().accent
    } else {
        state.palette().raised
    };
    bevel(
        el().key(key)
            .size(tokens::HAZE_CONTROL_TILE_WIDTH, tokens::HAZE_TILE_HEIGHT)
            .radius(radius)
            .clip_rounded(radius)
            .fill(fill)
            .border(tokens::CARD_BORDER_WIDTH, tokens::HAZE_BORDER),
        fill,
    )
}

/// The ink pair for an icon tile: ink on the bright fill, a light grey glyph and
/// caption on the grey raised component.
fn tile_ink(state: &NotchState, active: bool) -> (Color, Color) {
    let palette = state.palette();
    if active {
        (TILE_INK, TILE_INK)
    } else {
        (palette.outline_secondary, palette.outline_secondary)
    }
}

/// The centred glyph over its state caption.
fn tile_body(glyph: El, caption: impl Into<String>, ink: Color) -> El {
    col()
        .w_full()
        .h_full()
        .px(tokens::HAZE_CONTROL_TILE_PADDING)
        .items_center()
        .justify_center()
        .gap(tokens::TAB_DOT_GAP)
        .child(glyph)
        .child(
            text(caption)
                .font(tokens::HAZE_TILE_CAPTION_TEXT)
                .color(ink)
                .truncate(),
        )
}

/// One live radio tile, or the honest unavailable face when the port is absent.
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
    let (glyph_ink, ink) = tile_ink(state, on);
    icon_tile(state, key, on)
        .hover(tile_hover(state, on))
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
        .child(tile_body(
            icon(glyph, tokens::HAZE_CONTROL_GLYPH).color(glyph_ink),
            if on { "On" } else { "Off" },
            ink,
        ))
}

/// The Clock tile: the live 12-hour label, and a press opens the clock tab.
fn clock_tile(state: &NotchState) -> El {
    let (glyph_ink, ink) = tile_ink(state, true);
    icon_tile(state, "qs-clock", true)
        .hover(tile_hover(state, true))
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .role("button")
        .label_static("Clock")
        .focusable(true)
        .on_press(|s: &mut NotchState| s.panel = PanelTab::Timer)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(tile_body(
            icon(&icons_haze::TIMER, tokens::HAZE_CONTROL_GLYPH).color(glyph_ink),
            state.clock_label.clone(),
            ink,
        ))
}

/// The Battery readout: `87%`, `Plugged in` or an honest `No battery`.
fn battery_tile(state: &NotchState) -> El {
    let (glyph_ink, ink) = tile_ink(state, true);
    let snapshot = &state.system.snapshot;
    let glyph = components::battery_icon(
        snapshot.battery_percent,
        snapshot.charging == Some(true),
        tokens::HAZE_CONTROL_GLYPH,
        tokens::HAZE_CONTROL_GLYPH,
        glyph_ink,
        glyph_ink,
        state.palette().accent,
    );
    icon_tile(state, "qs-battery", true)
        .role("group")
        .label_static("Battery")
        .child(tile_body(glyph, state.system.battery_label(), ink))
}

/// The Sound tile on the same live endpoint as the volume slider: the bell reads
/// as the sound control while it is on and the mute glyph takes over when muted.
/// A muted or unavailable endpoint is an off tile.
fn sound_tile(state: &NotchState) -> El {
    let muted = state.audio.muted;
    let active = state.audio.available && !muted;
    let (glyph, action) = if muted {
        (&icons_haze::MUTE, "Unmute")
    } else {
        (&icons_haze::BELL, "Mute")
    };
    let (glyph_ink, ink) = tile_ink(state, active);
    icon_tile(state, "mute-toggle", active)
        .hover(tile_hover(state, active))
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .role("button")
        .label_static(action)
        .checked(muted)
        .focusable(state.audio.available)
        .on_press(|s: &mut NotchState| {
            if let Some(tx) = &s.audio_tx {
                let _ = tx.send(AudioCommand::ToggleMute);
            }
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(tile_body(
            icon(glyph, tokens::HAZE_CONTROL_GLYPH).color(glyph_ink),
            state.audio.state_label(),
            ink,
        ))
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
    let palette = state.palette();
    icon_tile(state, key, false)
        // Consume the press so a disabled tile never bubbles to the notch pin.
        .on_background_press(|_s: &mut NotchState| {})
        .role("button")
        .label_static(label)
        .disabled(true)
        .child(tile_body(
            icon(glyph, tokens::HAZE_CONTROL_GLYPH).color(palette.outline_secondary),
            "Unavailable",
            palette.outline_secondary,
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

/// Map a horizontal release on the slider track to a whole percent.
///
/// The fill grows from the left, so `x == 0` is 0% and `x == width` is 100%.
/// A zero or non-finite width is treated as 0%.
#[must_use]
pub(super) fn percent_from_slider_x(x: f32, width: f32) -> u8 {
    if !width.is_finite() || width <= 0.0 || !x.is_finite() {
        return 0;
    }
    let fraction = (x / width).clamp(0.0, 1.0);
    (fraction * 100.0).round() as u8
}

/// Clamp a fill fraction to `0.0..=1.0`, treating NaN as zero.
fn clamp_fraction(fraction: f32) -> f32 {
    if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::{slider_ink, tile_ink};
    use crate::notch::NotchState;
    use openotch_ui::theme::Theme;
    use openotch_ui::tokens;

    #[test]
    fn slider_ink_flips_when_the_fill_reaches_the_glyph_or_value() {
        let state = NotchState {
            theme: Theme::Haze,
            ..NotchState::default()
        };
        let light = state.palette().outline;
        assert_eq!(
            slider_ink(&state, 0.05, tokens::HAZE_SLIDER_ICON_INK_FRACTION),
            light,
            "the leading glyph is light ink over the dark track"
        );
        assert_eq!(
            slider_ink(&state, 0.11, tokens::HAZE_SLIDER_ICON_INK_FRACTION),
            tokens::PILL_INK,
            "the leading glyph turns dark once the fill covers it"
        );
        assert_eq!(
            slider_ink(&state, 0.85, tokens::HAZE_SLIDER_VALUE_INK_FRACTION),
            light,
            "the trailing value stays light until the fill nearly reaches it"
        );
        assert_eq!(
            slider_ink(&state, 0.95, tokens::HAZE_SLIDER_VALUE_INK_FRACTION),
            tokens::PILL_INK,
            "the trailing value turns dark at the full end of the track"
        );
        assert_eq!(
            slider_ink(&state, f32::NAN, tokens::HAZE_SLIDER_VALUE_INK_FRACTION),
            light,
            "a non-finite fraction is treated as an empty track"
        );
    }

    #[test]
    fn off_haze_tiles_use_the_light_grey_glyph_not_the_accent() {
        let state = NotchState {
            theme: Theme::Haze,
            ..NotchState::default()
        };
        let palette = state.palette();
        assert_eq!(
            tile_ink(&state, false),
            (palette.outline_secondary, palette.outline_secondary),
            "an off tile is a grey component with a light grey glyph"
        );
        assert_ne!(tile_ink(&state, false).0, palette.accent);
        assert_eq!(tile_ink(&state, true), (tokens::PILL_INK, tokens::PILL_INK));
    }
}
