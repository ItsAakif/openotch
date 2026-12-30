//! The stacked volume and brightness pill slider rows.
//!
//! Capabilities choose the pill anatomy: Step keeps the step targets around a
//! rounded pill, Drag paints one full-width pill. Every row uses
//! `openotch_ui::slider::slider_pill`: the accent fill grows from the left
//! with a capsule floor and the label, glyph and value sit over the pill with
//! ink that flips between the accent fill and the unfilled track. Volume steps
//! send VolumeDown and VolumeUp, drags and arrow keys send SetPercent;
//! brightness sends absolute +/-10 steps. An unavailable row keeps its label
//! and track but has no fill, hit region or focus.

use openotch_platform::audio::AudioCommand;
use openotch_platform::brightness::BrightnessCommand;
use openotch_ui::haze_tokens;
use openotch_ui::icons;
use openotch_ui::rune::{Drag, El, Icon, Key, KeyEvent, Phase, Tx, el, icon, row, text};
use openotch_ui::slider::{SliderPill, slider_pill};
use openotch_ui::theme::{BarTokens, ControlCardTokens, PanelTokens, SliderStyle};
use openotch_ui::tokens;

use super::super::BarState;
use super::super::islands::{request_audio, request_brightness};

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

/// One slider row: step targets around the pill on Step themes, or the pill
/// itself on Drag themes. Content inks flip when the fill reaches them.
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
    on_set: G,
) -> El
where
    D: Fn(&mut BarState) + 'static,
    U: Fn(&mut BarState) + 'static,
    G: Fn(&mut BarState, u8) + Clone + 'static,
{
    let quick = &panel.quick;
    let haze = super::haze::is_haze(panel);
    let fraction = clamp_fraction(fraction);
    let inner = panel.content_width(panel_width);
    let pill_height = quick.slider_height;
    let pill_radius = quick.slider_radius;
    let disabled_ink = if haze {
        haze_tokens::TEXT_FAINT
    } else {
        quick.slider_ink_off.alpha(0.45)
    };
    let left_ink = if !enabled {
        disabled_ink
    } else if fraction >= tokens::SLIDER_INK_ON_FILL_AT {
        quick.slider_ink_on
    } else {
        quick.slider_ink_off
    };
    let right_ink = if !enabled {
        disabled_ink
    } else if fraction >= tokens::SLIDER_INK_ON_VALUE_AT {
        quick.slider_ink_on
    } else {
        quick.slider_ink_off
    };
    let mut labels = row().grow(1.0).min_w(0.0).gap(tokens::BAR_LABEL_GAP).child(
        text(String::from(title))
            .font(panel.label_text)
            .color(left_ink)
            .truncate(),
    );
    if quick.slider_output
        && let Some(output) = output
    {
        labels = labels.child(
            text(output)
                .font(panel.meta_text)
                .color(left_ink)
                .truncate(),
        );
    }
    let content = row()
        .w_full()
        .h_full()
        .px(quick.slider_pad)
        .gap(quick.slider_gap)
        .items_center()
        .child(icon(glyph, quick.slider_glyph).color(left_ink))
        .child(labels)
        .child(text(value).font(panel.meta_text).color(right_ink));
    let track_width = match quick.slider_style {
        SliderStyle::Step => (inner - quick.slider_step_target * 2.0 - quick.slider_gap * 2.0)
            .max(pill_height.min(inner)),
        SliderStyle::Drag => inner,
    };
    let pill = SliderPill::new(
        track_width,
        pill_height,
        quick.slider_track,
        quick.slider_fill,
        fraction,
    )
    .radius(pill_radius)
    .key(format!("{key}-track"))
    .fill_key(format!("{key}-fill"))
    .content(content);
    let pill = if enabled { pill } else { pill.disabled() };
    let on_key_set = on_set.clone();
    let mut track = slider_pill(pill)
        .role("slider")
        .label(format!("{title} slider"))
        .focusable(enabled);
    if enabled {
        track = track
            .hit()
            .on_drag(move |s: &mut BarState, drag: &mut Drag, _tx| {
                if matches!(drag.phase, Phase::Down) {
                    drag.data = f32::from(percent) + 1.0;
                }
                let next = pill_percent(drag.x, drag.w);
                let marker = f32::from(next) + 1.0;
                if (drag.data - marker).abs() > f32::EPSILON {
                    drag.data = marker;
                    on_set(s, next);
                }
            })
            .on_key(move |s: &mut BarState, event: &KeyEvent, _tx: &mut Tx| {
                drag_key(s, event, percent, &on_key_set)
            });
    }
    let lower = if key == "control-volume" {
        "Lower volume"
    } else {
        "Lower brightness"
    };
    let raise = if key == "control-volume" {
        "Raise volume"
    } else {
        "Raise brightness"
    };
    let mut root = row()
        .w_full()
        .h(quick.slider_row)
        .key(format!("{key}-slider"))
        .items_center()
        .gap(quick.slider_gap);
    match quick.slider_style {
        SliderStyle::Step => {
            root = root
                .child(step_target(
                    bar,
                    panel,
                    &format!("{key}-down"),
                    "-",
                    lower,
                    enabled,
                    down,
                ))
                .child(track)
                .child(step_target(
                    bar,
                    panel,
                    &format!("{key}-up"),
                    "+",
                    raise,
                    enabled,
                    up,
                ));
        }
        SliderStyle::Drag => {
            root = root.child(track);
        }
    }
    root
}

/// One step button with its visible minus or plus.
fn step_target(
    bar: &BarTokens,
    panel: &PanelTokens,
    key: &str,
    symbol: &'static str,
    accessible: &'static str,
    enabled: bool,
    action: impl Fn(&mut BarState) + 'static,
) -> El {
    let size = panel.quick.slider_step_target;
    let mut target = el()
        .size(size, size)
        .key(key)
        .radius(panel.row_radius)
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
            .hover(panel.state_hover)
            .hover_motion(bar.hover_motion, bar.hover_motion)
            .press_scale(tokens::PRESS_SCALE)
            .press_motion(bar.press_motion, bar.press_motion)
            .on_press(move |s: &mut BarState| action(s));
    }
    target
}

/// The compact Material volume pill: one full-width accent-fill pill.
pub(super) fn compact_volume_pill(
    state: &BarState,
    _bar: &BarTokens,
    card: &ControlCardTokens,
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
    let glyph: &'static Icon = if !available || muted {
        &icons::MUTE
    } else if percent < tokens::BAR_QS_VOLUME_LOW_BELOW {
        &icons::VOLUME_DOWN
    } else {
        &icons::VOLUME_UP
    };
    compact_slider_pill(
        card,
        "control-volume",
        "Volume",
        glyph,
        fraction,
        percent,
        available,
        |s: &mut BarState, percent| request_audio(s, AudioCommand::SetPercent(percent)),
    )
}

/// The compact Material brightness pill: one full-width accent-fill pill.
pub(super) fn compact_brightness_pill(
    state: &BarState,
    _bar: &BarTokens,
    card: &ControlCardTokens,
) -> El {
    let brightness = &state.tray.brightness;
    let supported = brightness.supported;
    let percent = brightness.percent.unwrap_or(0);
    let fraction = if supported {
        f32::from(percent) / 100.0
    } else {
        0.0
    };
    compact_slider_pill(
        card,
        "control-brightness",
        "Brightness",
        &icons::SUN,
        fraction,
        percent,
        supported,
        |s: &mut BarState, percent| {
            request_brightness(s, BrightnessCommand::SetPercent(percent));
        },
    )
}

/// One compact Material slider pill: the accent fill itself is the bar and
/// the glyph overlays it; there is no inner track line or thumb.
// The pill receives its tokens, key, glyph, value, enablement and set callback.
#[allow(clippy::too_many_arguments)]
fn compact_slider_pill<G>(
    card: &ControlCardTokens,
    key: &'static str,
    title: &'static str,
    glyph: &'static Icon,
    fraction: f32,
    percent: u8,
    enabled: bool,
    on_set: G,
) -> El
where
    G: Fn(&mut BarState, u8) + Clone + 'static,
{
    let width = compact_pill_width(card);
    let fraction = clamp_fraction(fraction);
    let glyph_ink = if !enabled {
        card.text_disabled
    } else if fraction > 0.0 {
        card.on_accent
    } else {
        card.text_muted
    };
    let content = row()
        .w_full()
        .h_full()
        .px(card.slider_pad)
        .gap(card.slider_gap)
        .items_center()
        .child(icon(glyph, card.slider_glyph).color(glyph_ink));
    let pill = SliderPill::new(width, card.slider_h, card.track, card.accent, fraction)
        .radius(card.slider_radius)
        .key(format!("{key}-track"))
        .fill_key(format!("{key}-fill"))
        .content(content);
    let pill = if enabled { pill } else { pill.disabled() };
    let on_key_set = on_set.clone();
    let mut slot = slider_pill(pill)
        .role("slider")
        .label(format!("{title} slider"))
        .focusable(enabled);
    if enabled {
        slot = slot
            .hit()
            .on_drag(move |s: &mut BarState, drag: &mut Drag, _tx| {
                if matches!(drag.phase, Phase::Down) {
                    drag.data = f32::from(percent) + 1.0;
                }
                let next = pill_percent(drag.x, drag.w);
                let marker = f32::from(next) + 1.0;
                if (drag.data - marker).abs() > f32::EPSILON {
                    drag.data = marker;
                    on_set(s, next);
                }
            })
            .on_key(move |s: &mut BarState, event: &KeyEvent, _tx: &mut Tx| {
                drag_key(s, event, percent, &on_key_set)
            });
    }
    row()
        .w(width)
        .h(card.slider_h)
        .key(format!("{key}-slider"))
        .radius(card.slider_radius)
        .child(slot)
}

/// The full content width of one compact slider pill.
fn compact_pill_width(card: &ControlCardTokens) -> f32 {
    (card.width - card.padding * 2.0).max(0.0)
}

/// The percentage a pointer x maps to on a pill whose fill grows from the left.
///
/// The pill has no separate thumb travel: `x == 0` is 0% and `x == width` is
/// 100%. A non-finite pointer or width maps to 0 instead of producing a NaN.
#[must_use]
pub(crate) fn pill_percent(x: f32, width: f32) -> u8 {
    if !x.is_finite() || !width.is_finite() || width <= 0.0 {
        return 0;
    }
    ((x / width).clamp(0.0, 1.0) * 100.0).round() as u8
}

/// The legacy thumb-travel mapping kept for the geometry unit tests.
#[cfg(test)]
///
/// The thumb centre travels between half its diameter and the track width
/// minus half, so the very left edge is 0% and the very right edge is 100%.
#[must_use]
pub(crate) fn drag_percent(x: f32, track: f32, thumb: f32) -> u8 {
    if !x.is_finite() || !track.is_finite() {
        return 0;
    }
    let travel = track - thumb;
    if travel <= 0.0 {
        return 50;
    }
    let position = (x - thumb / 2.0).clamp(0.0, travel);
    (position / travel * 100.0).round().clamp(0.0, 100.0) as u8
}

/// The keyboard handler of a drag slider track: arrow keys step by five.
fn drag_key<G>(state: &mut BarState, event: &KeyEvent, percent: u8, on_set: &G) -> bool
where
    G: Fn(&mut BarState, u8),
{
    match event.key {
        Key::Left | Key::Down => {
            let next = percent.saturating_sub(5);
            if next != percent {
                on_set(state, next);
            }
            true
        }
        Key::Right | Key::Up => {
            let next = percent.saturating_add(5).min(100);
            if next != percent {
                on_set(state, next);
            }
            true
        }
        _ => false,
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
