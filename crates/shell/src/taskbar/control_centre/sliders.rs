//! The stacked volume and brightness slider rows.
//!
//! Capabilities choose the slider anatomy: Step keeps the measured iOS row
//! with a glyph, labels, value, step targets and a ringed thumb; Drag hides
//! the step targets and paints a full-width draggable track whose thumb,
//! track height, ring and fill come from tokens. Drag tracks also take
//! Left/Down and Right/Up in steps of five. Volume steps send VolumeDown and
//! VolumeUp, drags and arrow keys send SetPercent; brightness sends absolute
//! +/-10 steps. An unavailable row keeps its label and track but has no
//! handle, hit region or focus.

use openotch_platform::audio::AudioCommand;
use openotch_platform::brightness::BrightnessCommand;
use openotch_ui::haze_tokens;
use openotch_ui::icons;
use openotch_ui::rune::{Drag, El, Icon, Key, KeyEvent, Phase, Tx, col, el, icon, row, text};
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

/// One slider row: label line, then step targets or a full-width drag track.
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
    let title_ink = if haze {
        haze_tokens::TEXT_PRIMARY
    } else {
        bar.text
    };
    let meta_ink = if haze {
        haze_tokens::TEXT_SECONDARY
    } else {
        bar.text_secondary
    };
    let mut labels = col().grow(1.0).min_w(0.0).gap(0.0).child(
        text(String::from(title))
            .font(panel.label_text)
            .color(title_ink)
            .truncate(),
    );
    if quick.slider_output
        && let Some(output) = output
    {
        labels = labels.child(
            text(output)
                .font(panel.meta_text)
                .color(meta_ink)
                .truncate(),
        );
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
    let track_line = match quick.slider_style {
        SliderStyle::Step => row()
            .w_full()
            .items_center()
            .gap(quick.slider_gap)
            .child(step_target(
                bar,
                panel,
                &format!("{key}-down"),
                "-",
                lower,
                enabled,
                down,
            ))
            .child(track(
                panel,
                key,
                title,
                fraction,
                percent,
                enabled,
                panel_width,
                on_set,
            ))
            .child(step_target(
                bar,
                panel,
                &format!("{key}-up"),
                "+",
                raise,
                enabled,
                up,
            )),
        SliderStyle::Drag => row()
            .w_full()
            .items_center()
            .gap(quick.slider_gap)
            .child(track(
                panel,
                key,
                title,
                fraction,
                percent,
                enabled,
                panel_width,
                on_set,
            )),
    };
    let mut root = col()
        .w_full()
        .h(quick.slider_row)
        .key(format!("{key}-slider"))
        .gap(quick.slider_gap)
        .justify_center();
    if haze {
        root = root
            .radius(haze_tokens::CARD_RADIUS)
            .fill(haze_tokens::GLASS_CARD)
            .border(tokens::CARD_BORDER_WIDTH, haze_tokens::HAIRLINE);
    }
    root.child(
        row()
            .w_full()
            .items_center()
            .gap(quick.slider_gap)
            .child(icon(glyph, quick.slider_glyph).color(meta_ink))
            .child(labels)
            .child(text(value).font(panel.meta_text).color(meta_ink)),
    )
    .child(track_line)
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

/// The compact volume pill: glyph and full-width track, no label line.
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

/// The compact brightness pill: glyph and full-width track, no label line.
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

/// One compact slider pill: an embedded glyph and a draggable token track.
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
    let width = compact_track_width(card);
    let ink = if enabled {
        card.text_muted
    } else {
        card.text_disabled
    };
    let track = compact_track(card, key, title, width, fraction, percent, enabled, on_set);
    col()
        .w_full()
        .h(card.slider_h)
        .key(format!("{key}-slider"))
        .radius(card.slider_radius)
        .fill(card.container)
        .px(card.slider_pad)
        .gap(card.slider_gap)
        .justify_center()
        .role("group")
        .label(format!("{title} control"))
        .child(
            row()
                .w_full()
                .items_center()
                .gap(card.slider_gap)
                .child(icon(glyph, card.slider_glyph).color(ink))
                .child(track),
        )
}

/// The inner track width of one compact slider pill.
fn compact_track_width(card: &ControlCardTokens) -> f32 {
    (card.width - card.padding * 2.0 - card.slider_pad * 2.0 - card.slider_glyph - card.slider_gap)
        .max(card.slider_handle)
}

/// The compact token track with accent fill, thumb and a drag slot.
// The track receives its card tokens, key, width, fraction and set callback.
#[allow(clippy::too_many_arguments)]
fn compact_track<G>(
    card: &ControlCardTokens,
    key: &'static str,
    title: &'static str,
    width: f32,
    fraction: f32,
    percent: u8,
    enabled: bool,
    on_set: G,
) -> El
where
    G: Fn(&mut BarState, u8) + Clone + 'static,
{
    let thumb = card.slider_handle;
    let track_height = card.slider_track_h;
    let fraction = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let centre = thumb / 2.0 + fraction * (width - thumb).max(0.0);
    let mut visual = el()
        .w(width)
        .h(track_height)
        .radius(track_height / 2.0)
        .fill(card.track);
    if enabled && fraction > 0.0 {
        visual = visual.child(
            el().absolute(0.0, 0.0)
                .w(centre)
                .h(track_height)
                .radius(track_height / 2.0)
                .fill(card.accent),
        );
    }
    if enabled {
        visual = visual.child(
            el().key(format!("{key}-handle"))
                .absolute(centre - thumb / 2.0, -(thumb - track_height) / 2.0)
                .size(thumb, thumb)
                .radius(thumb / 2.0)
                .fill(card.accent),
        );
    }
    let on_key_set = on_set.clone();
    let mut slot = el()
        .w(width)
        .h(thumb.max(track_height))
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
                    drag.data = f32::from(percent) + 1.0;
                }
                let next = drag_percent(drag.x, drag.w, thumb);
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
    slot.child(visual)
}

/// The width left for a track inside one slider row.
fn track_width(panel_width: f32, panel: &PanelTokens) -> f32 {
    let quick = &panel.quick;
    let inner = panel.content_width(panel_width);
    match quick.slider_style {
        SliderStyle::Step => (inner - quick.slider_step_target * 2.0 - quick.slider_gap * 2.0)
            .max(quick.slider_thumb),
        SliderStyle::Drag => inner.max(quick.slider_thumb),
    }
}

/// The percentage a pointer x maps to on a drag track with a token thumb.
///
/// The thumb centre travels between half its diameter and the track width
/// minus half, so the very left edge is 0% and the very right edge is 100%.
/// A non-finite pointer or width maps to 0 instead of producing a NaN cast.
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

/// The token track with fill, thumb and a drag slot.
///
/// The fill stops at the thumb centre; the thumb travels between half its
/// diameter and the track width minus half, so it stays inside the track and
/// the panel at every width. A drag maps local x to an absolute percentage; an
/// unavailable row paints the track only with no handle and no hit region.
// The track receives its tokens, key, fraction and set callback.
#[allow(clippy::too_many_arguments)]
fn track<G>(
    panel: &PanelTokens,
    key: &'static str,
    title: &'static str,
    fraction: f32,
    percent: u8,
    enabled: bool,
    panel_width: f32,
    on_set: G,
) -> El
where
    G: Fn(&mut BarState, u8) + Clone + 'static,
{
    let quick = &panel.quick;
    let haze = super::haze::is_haze(panel);
    let width = track_width(panel_width, panel);
    let thumb = quick.slider_thumb;
    let track_height = quick.slider_track_h;
    let fraction = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let centre = thumb / 2.0 + fraction * (width - thumb).max(0.0);
    let track_fill = if haze {
        haze_tokens::TRACK
    } else {
        quick.slider_track
    };
    let fill_ink = quick.slider_fill;
    let thumb_fill = quick.slider_thumb_fill;
    let mut visual = el()
        .w(width)
        .h(track_height)
        .radius(track_height / 2.0)
        .fill(track_fill);
    if enabled && fraction > 0.0 {
        visual = visual.child(
            el().absolute(0.0, 0.0)
                .w(centre)
                .h(track_height)
                .radius(track_height / 2.0)
                .fill(fill_ink),
        );
    }
    if enabled {
        let mut handle = el()
            .key(format!("{key}-handle"))
            .absolute(centre - thumb / 2.0, -(thumb - track_height) / 2.0)
            .size(thumb, thumb)
            .radius(thumb / 2.0)
            .fill(thumb_fill);
        if quick.slider_thumb_ring > 0.0 {
            handle = handle.border(quick.slider_thumb_ring, quick.slider_thumb_ring_ink);
        }
        visual = visual.child(handle);
    }
    let style = quick.slider_style;
    let slot_height = match style {
        SliderStyle::Step => quick.slider_step_target,
        SliderStyle::Drag => thumb.max(track_height),
    };
    let on_key_set = on_set.clone();
    let mut slot = el()
        .w(width)
        .h(slot_height)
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
                let next = match style {
                    SliderStyle::Step => {
                        let travel = drag.w.max(1.0);
                        (drag.x / travel * 100.0).round().clamp(0.0, 100.0) as u8
                    }
                    SliderStyle::Drag => drag_percent(drag.x, drag.w, thumb),
                };
                let marker = f32::from(next) + 1.0;
                if (drag.data - marker).abs() > f32::EPSILON {
                    drag.data = marker;
                    on_set(s, next);
                }
            });
        slot = slot.on_key(move |s: &mut BarState, event: &KeyEvent, _tx: &mut Tx| {
            drag_key(s, event, percent, &on_key_set)
        });
    }
    slot.child(visual)
}
