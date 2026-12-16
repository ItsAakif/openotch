//! The stacked volume and brightness slider rows.
//!
//! Each row keeps the measured 68 pt iOS slider: a 16 pt state glyph, title,
//! optional volume output-device line, value, 28 pt step targets and a 4 pt
//! track with a 20 pt handle. Volume steps send VolumeDown/VolumeUp and drags
//! send SetPercent; brightness steps send absolute +/-10 SetPercent commands.
//! An unavailable row keeps its label and track but has no handle, hit region
//! or focus.

use openotch_platform::audio::AudioCommand;
use openotch_platform::brightness::BrightnessCommand;
use openotch_ui::icons;
use openotch_ui::rune::{Drag, El, Icon, Phase, col, el, icon, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens};
use openotch_ui::tokens;

use super::super::BarState;
use super::super::islands::{request_audio, request_brightness};
use super::close_on_escape;

/// The volume slider row.
pub(super) fn volume_slider(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    panel_width: f32,
) -> El {
    let audio = &state.tray.audio;
    let available = audio.available;
    let percent = if available { audio.volume_percent } else { 0 };
    let muted = available && audio.muted;
    let fraction = if available && !muted {
        f32::from(percent) / 100.0
    } else {
        0.0
    };
    let value = if !available {
        String::from("Unavailable")
    } else if muted {
        String::from("Muted")
    } else {
        format!("{percent}%")
    };
    let glyph: &'static Icon = if !available || muted {
        &icons::MUTE
    } else if percent < tokens::BAR_QS_VOLUME_LOW_BELOW {
        &icons::VOLUME_DOWN
    } else {
        &icons::VOLUME_UP
    };
    let output = audio
        .output_name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned);
    slider_row(
        bar,
        panel,
        panel_width,
        "control-volume",
        "Volume",
        output,
        value,
        glyph,
        fraction,
        percent,
        available,
        |s: &mut BarState| request_audio(s, AudioCommand::VolumeDown),
        |s: &mut BarState| request_audio(s, AudioCommand::VolumeUp),
        |s: &mut BarState, percent| request_audio(s, AudioCommand::SetPercent(percent)),
    )
}

/// The brightness slider row.
pub(super) fn brightness_slider(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    panel_width: f32,
) -> El {
    let brightness = &state.tray.brightness;
    let supported = brightness.supported;
    let percent = brightness.percent.unwrap_or(0);
    let fraction = if supported {
        f32::from(percent) / 100.0
    } else {
        0.0
    };
    let value = if supported {
        format!("{percent}%")
    } else {
        String::from("Unavailable")
    };
    let down = percent.saturating_sub(10);
    let up = percent.saturating_add(10).min(100);
    slider_row(
        bar,
        panel,
        panel_width,
        "control-brightness",
        "Brightness",
        None,
        value,
        &icons::SUN,
        fraction,
        percent,
        supported,
        move |s: &mut BarState| {
            request_brightness(s, BrightnessCommand::SetPercent(down));
        },
        move |s: &mut BarState| {
            request_brightness(s, BrightnessCommand::SetPercent(up));
        },
        |s: &mut BarState, percent| {
            request_brightness(s, BrightnessCommand::SetPercent(percent));
        },
    )
}

/// One slider row: label line, then step targets around the draggable track.
// The row receives its tokens, text, value, enablement and three callbacks.
#[allow(clippy::too_many_arguments)]
fn slider_row<D, U, G>(
    bar: &BarTokens,
    panel: &PanelTokens,
    panel_width: f32,
    key: &'static str,
    title: &'static str,
    output: Option<String>,
    value: String,
    glyph: &'static Icon,
    fraction: f32,
    percent: u8,
    enabled: bool,
    down: D,
    up: U,
    on_drag: G,
) -> El
where
    D: Fn(&mut BarState) + 'static,
    U: Fn(&mut BarState) + 'static,
    G: Fn(&mut BarState, u8) + 'static,
{
    let quick = &panel.quick;
    let mut labels = col().grow(1.0).min_w(0.0).gap(0.0).child(
        text(String::from(title))
            .font(panel.label_text)
            .color(bar.text)
            .truncate(),
    );
    if let Some(output) = output {
        labels = labels.child(
            text(output)
                .font(panel.meta_text)
                .color(bar.text_secondary)
                .truncate(),
        );
    }
    col()
        .w_full()
        .h(quick.slider_row)
        .key(format!("{key}-slider"))
        .gap(tokens::BAR_ISLAND_GAP)
        .justify_center()
        .child(
            row()
                .w_full()
                .items_center()
                .gap(tokens::BAR_ISLAND_GAP)
                .child(icon(glyph, quick.slider_glyph).color(bar.text_secondary))
                .child(labels)
                .child(text(value).font(panel.meta_text).color(bar.text_secondary)),
        )
        .child(
            row()
                .w_full()
                .items_center()
                .gap(tokens::BAR_ISLAND_GAP)
                .child(step_target(
                    bar,
                    panel,
                    &format!("{key}-down"),
                    "-",
                    if key == "control-volume" {
                        "Lower volume"
                    } else {
                        "Lower brightness"
                    },
                    enabled,
                    down,
                ))
                .child(track(
                    bar,
                    panel,
                    key,
                    title,
                    fraction,
                    percent,
                    enabled,
                    panel_width,
                    on_drag,
                ))
                .child(step_target(
                    bar,
                    panel,
                    &format!("{key}-up"),
                    "+",
                    if key == "control-volume" {
                        "Raise volume"
                    } else {
                        "Raise brightness"
                    },
                    enabled,
                    up,
                )),
        )
}

/// One 28 pt step button with its visible minus or plus.
fn step_target(
    bar: &BarTokens,
    panel: &PanelTokens,
    key: &str,
    symbol: &'static str,
    accessible: &'static str,
    enabled: bool,
    action: impl Fn(&mut BarState) + 'static,
) -> El {
    let mut target = el()
        .size(tokens::BAR_CONTROL_STEP, tokens::BAR_CONTROL_STEP)
        .key(key)
        .radius(tokens::BAR_ISLAND_TILE_RADIUS)
        .fill(if enabled {
            bar.segment
        } else {
            tokens::TRANSPARENT
        })
        .center()
        .role("button")
        .label_static(accessible)
        .help(accessible)
        .focusable(enabled)
        .child(
            text(String::from(symbol))
                .font(panel.label_text)
                .color(if enabled {
                    bar.text
                } else {
                    bar.text_secondary
                }),
        );
    if enabled {
        target = target
            .hit()
            .hover(bar.hover)
            .hover_motion(bar.hover_motion, bar.hover_motion)
            .press_scale(tokens::PRESS_SCALE)
            .press_motion(bar.press_motion, bar.press_motion)
            .on_press(move |s: &mut BarState| action(s))
            .on_key(close_on_escape);
    }
    target
}

/// The measured width left for a track inside one slider row.
fn track_width(panel_width: f32, panel: &PanelTokens) -> f32 {
    let gap = tokens::BAR_ISLAND_GAP;
    (panel_width
        - panel.rim * 2.0
        - panel.padding * 2.0
        - tokens::BAR_CONTROL_STEP * 2.0
        - gap * 2.0)
        .max(tokens::BAR_CONTROL_HANDLE)
}

/// The 4 pt track with accent fill, round handle and a 28 pt drag target.
///
/// The fill stops at the handle centre; the handle travels between half its
/// diameter and the track width minus half, so it stays inside the track and
/// the panel at every width. A drag maps local x to an absolute percentage; an
/// unavailable row paints the track only with no handle and no hit region.
// The track receives its tokens, key, fraction and drag callback.
#[allow(clippy::too_many_arguments)]
fn track<G>(
    bar: &BarTokens,
    panel: &PanelTokens,
    key: &'static str,
    title: &'static str,
    fraction: f32,
    percent: u8,
    enabled: bool,
    panel_width: f32,
    on_drag: G,
) -> El
where
    G: Fn(&mut BarState, u8) + 'static,
{
    let width = track_width(panel_width, panel);
    let handle = tokens::BAR_CONTROL_HANDLE;
    let track_height = tokens::BAR_CONTROL_TRACK_HEIGHT;
    let fraction = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let centre = handle / 2.0 + fraction * (width - handle).max(0.0);
    let mut visual = el()
        .w(width)
        .h(track_height)
        .radius(track_height / 2.0)
        .fill(bar.rim);
    if enabled && fraction > 0.0 {
        visual = visual.child(
            el().absolute(0.0, 0.0)
                .w(centre)
                .h(track_height)
                .radius(track_height / 2.0)
                .fill(bar.accent),
        );
    }
    if enabled {
        visual = visual.child(
            el().key(format!("{key}-handle"))
                .absolute(centre - handle / 2.0, -(handle - track_height) / 2.0)
                .size(handle, handle)
                .radius(handle / 2.0)
                .fill(bar.accent)
                .border(tokens::BAR_CONTROL_HANDLE_RING, tokens::SURFACE_BASE),
        );
    }
    let mut slot = el()
        .w(width)
        .h(tokens::BAR_CONTROL_STEP)
        .key(format!("{key}-track"))
        .center()
        .role("slider")
        .label(format!("{title} slider"))
        .focusable(enabled);
    if enabled {
        slot = slot
            .hit()
            .on_drag(move |s: &mut BarState, drag: &mut Drag, _tx| {
                if matches!(drag.phase, Phase::Down) {
                    // Start from the painted value, so a press on the handle
                    // does not resend the percentage it already shows.
                    drag.data = f32::from(percent) + 1.0;
                }
                let travel = drag.w.max(1.0);
                let next = (drag.x / travel * 100.0).round().clamp(0.0, 100.0) as u8;
                let marker = f32::from(next) + 1.0;
                if (drag.data - marker).abs() > f32::EPSILON {
                    drag.data = marker;
                    on_drag(s, next);
                }
            })
            .on_key(close_on_escape);
    }
    slot.child(visual)
}
