//! The control centre above the right island.
//!
//! Two tonal tiles carry the radio state as a glanceable pair, two measured
//! slider rows change volume and brightness by dragging the track or by their
//! step targets, and a battery strip reports the last value. An "on" tile is an
//! accent-tinted fill with an accent glyph and label, never an outline. Nothing
//! here invents a value; an unavailable port says so in its own row and the
//! slider, its handle and its step targets disable.

use openotch_platform::audio::AudioCommand;
use openotch_platform::brightness::BrightnessCommand;
use openotch_platform::radios::RadioCommand;
use openotch_ui::icons_ios;
use openotch_ui::icons_material;
use openotch_ui::rune::{Drag, El, Phase, col, el, icon, row, text};
use openotch_ui::theme::BarTokens;
use openotch_ui::tokens;

use super::BarState;
use super::islands::{panel_header, request_audio, request_brightness, request_radio};

/// The control-centre body.
pub(super) fn control_centre(state: &BarState, bar: &BarTokens, panel_width: f32) -> El {
    let tray = &state.tray;
    let wifi_on = tray.radios.wifi == Some(true);
    let bt_on = tray.radios.bluetooth == Some(true);
    let audio_on = tray.audio.available && !tray.audio.muted;
    let volume = if !tray.audio.available {
        String::from("Unavailable")
    } else if tray.audio.muted {
        String::from("Muted")
    } else {
        format!("{}%", tray.audio.volume_percent)
    };
    let volume_fraction = if audio_on {
        f32::from(tray.audio.volume_percent) / 100.0
    } else {
        0.0
    };
    let volume_percent = if tray.audio.available {
        tray.audio.volume_percent
    } else {
        0
    };
    col()
        .w_full()
        .h_full()
        .gap(tokens::BAR_PANEL_GAP)
        .child(panel_header(
            bar,
            "Control centre",
            Some(state.date_label.clone()),
        ))
        .child(
            row()
                .w_full()
                .gap(tokens::BAR_PANEL_GAP)
                .child(tile(
                    bar,
                    "control-wifi",
                    icon(&icons_ios::WIFI_ICON, tokens::BAR_CONTROL_CIRCLE_GLYPH).color(
                        if wifi_on {
                            bar.accent
                        } else {
                            bar.text_secondary
                        },
                    ),
                    "Wi-Fi",
                    match tray.radios.wifi {
                        Some(true) => String::from("On"),
                        Some(false) => String::from("Off"),
                        None => String::from("Unavailable"),
                    },
                    wifi_on,
                    RadioCommand::Set {
                        wifi: true,
                        on: !wifi_on,
                    },
                ))
                .child(tile(
                    bar,
                    "control-bluetooth",
                    icon(&icons_material::BLUETOOTH, tokens::BAR_CONTROL_CIRCLE_GLYPH).color(
                        if bt_on {
                            bar.accent
                        } else {
                            bar.text_secondary
                        },
                    ),
                    "Bluetooth",
                    match tray.radios.bluetooth {
                        Some(true) => String::from("On"),
                        Some(false) => String::from("Off"),
                        None => String::from("Unavailable"),
                    },
                    bt_on,
                    RadioCommand::Set {
                        wifi: false,
                        on: !bt_on,
                    },
                )),
        )
        .child(
            col()
                .w_full()
                .gap(tokens::BAR_PANEL_GAP)
                .child(slider(
                    bar,
                    panel_width,
                    "control-volume",
                    "Volume",
                    volume,
                    &icons_ios::VOLUME_UP_ICON,
                    volume_fraction,
                    volume_percent,
                    tray.audio.available,
                    AudioCommand::VolumeDown,
                    AudioCommand::VolumeUp,
                    |s: &mut BarState, percent| {
                        request_audio(s, AudioCommand::SetPercent(percent));
                    },
                ))
                .child(brightness_slider(state, bar, panel_width)),
        )
        .child(battery_strip(state, bar))
}

/// One tonal radio tile: glyph circle, title and state.
fn tile(
    bar: &BarTokens,
    key: &'static str,
    glyph: El,
    title: &'static str,
    detail: String,
    on: bool,
    command: RadioCommand,
) -> El {
    let action = if on { "Turn off" } else { "Turn on" };
    let label = format!("{title}: {}", action.to_lowercase());
    row()
        .grow(1.0)
        .min_w(tokens::BAR_CONTROL_TILE_MIN_WIDTH)
        .h(tokens::BAR_CONTROL_TILE_HEIGHT)
        .key(key)
        .radius(tokens::BAR_CONTROL_TILE_RADIUS)
        .fill(if on {
            bar.accent.alpha(tokens::BAR_CONTROL_ON_WASH_ALPHA)
        } else {
            bar.segment
        })
        .px(tokens::BAR_CONTROL_CIRCLE * 0.3)
        .gap(tokens::BAR_PANEL_GAP)
        .items_center()
        .hit()
        .role("button")
        .label(label.clone())
        .help(label)
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut BarState| request_radio(s, command))
        .child(
            el().size(tokens::BAR_CONTROL_CIRCLE, tokens::BAR_CONTROL_CIRCLE)
                .radius(tokens::BAR_CONTROL_CIRCLE / 2.0)
                .fill(if on {
                    bar.accent.alpha(tokens::BAR_CONTROL_CIRCLE_WASH_ALPHA)
                } else {
                    bar.hover
                })
                .center()
                .child(glyph),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(tokens::BAR_LABEL_GAP)
                .child(
                    text(title)
                        .font(tokens::BAR_CONTROL_LABEL_TEXT)
                        .color(if on { bar.accent } else { bar.text_secondary })
                        .truncate(),
                )
                .child(
                    text(detail)
                        .font(tokens::BAR_CONTROL_STATE_TEXT)
                        .color(bar.text_secondary)
                        .truncate(),
                ),
        )
}

/// One measured slider row: label and value, then step - track +.
#[allow(clippy::too_many_arguments)]
fn slider(
    bar: &BarTokens,
    panel_width: f32,
    key: &'static str,
    title: &'static str,
    detail: String,
    glyph: &'static openotch_ui::rune::Icon,
    fraction: f32,
    percent: u8,
    enabled: bool,
    down: AudioCommand,
    up: AudioCommand,
    on_drag: impl Fn(&mut BarState, u8) + 'static,
) -> El {
    col()
        .w_full()
        .h(tokens::BAR_CONTROL_SLIDER_HEIGHT)
        .key(format!("{key}-slider"))
        .gap(tokens::BAR_ISLAND_GAP)
        .justify_center()
        .child(
            row()
                .w_full()
                .items_center()
                .gap(tokens::BAR_ISLAND_GAP)
                .child(icon(glyph, tokens::BAR_ISLAND_TRAY_GLYPH).color(bar.text_secondary))
                .child(
                    text(title)
                        .font(tokens::BAR_PANEL_TITLE_TEXT)
                        .color(bar.text),
                )
                .child(el().grow(1.0))
                .child(
                    text(detail)
                        .font(tokens::BAR_PANEL_META_TEXT)
                        .color(bar.text_secondary),
                ),
        )
        .child(
            row()
                .w_full()
                .items_center()
                .gap(tokens::BAR_ISLAND_GAP)
                .child(step_target(
                    bar,
                    &format!("{key}-down"),
                    "-",
                    "Lower",
                    enabled,
                    down,
                ))
                .child(track(
                    bar,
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
                    &format!("{key}-up"),
                    "+",
                    "Raise",
                    enabled,
                    up,
                )),
        )
}

/// The brightness slider, whose steps set an absolute percentage.
fn brightness_slider(state: &BarState, bar: &BarTokens, panel_width: f32) -> El {
    let supported = state.tray.brightness.supported;
    let percent = state.tray.brightness.percent.unwrap_or(0);
    let down = BrightnessCommand::SetPercent(percent.saturating_sub(10));
    let up = BrightnessCommand::SetPercent(percent.saturating_add(10).min(100));
    let fraction = if supported {
        f32::from(percent) / 100.0
    } else {
        0.0
    };
    let detail = if supported {
        format!("{percent}%")
    } else {
        String::from("Unavailable")
    };
    col()
        .w_full()
        .h(tokens::BAR_CONTROL_SLIDER_HEIGHT)
        .key("control-brightness-slider")
        .gap(tokens::BAR_ISLAND_GAP)
        .justify_center()
        .child(
            row()
                .w_full()
                .items_center()
                .gap(tokens::BAR_ISLAND_GAP)
                .child(
                    icon(&icons_material::SUN, tokens::BAR_ISLAND_TRAY_GLYPH)
                        .color(bar.text_secondary),
                )
                .child(
                    text(String::from("Brightness"))
                        .font(tokens::BAR_PANEL_TITLE_TEXT)
                        .color(bar.text),
                )
                .child(el().grow(1.0))
                .child(
                    text(detail)
                        .font(tokens::BAR_PANEL_META_TEXT)
                        .color(bar.text_secondary),
                ),
        )
        .child(
            row()
                .w_full()
                .items_center()
                .gap(tokens::BAR_ISLAND_GAP)
                .child(brightness_step(
                    bar,
                    "control-brightness-down",
                    "-",
                    "Lower brightness",
                    supported,
                    down,
                ))
                .child(track(
                    bar,
                    "control-brightness",
                    "Brightness",
                    fraction,
                    percent,
                    supported,
                    panel_width,
                    |s: &mut BarState, percent| {
                        request_brightness(s, BrightnessCommand::SetPercent(percent));
                    },
                ))
                .child(brightness_step(
                    bar,
                    "control-brightness-up",
                    "+",
                    "Raise brightness",
                    supported,
                    up,
                )),
        )
}

/// One volume step target.
fn step_target(
    bar: &BarTokens,
    key: &str,
    label: &'static str,
    accessible: &'static str,
    enabled: bool,
    command: AudioCommand,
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
        .hit()
        .role("button")
        .label_static(accessible)
        .help(accessible)
        .focusable(enabled)
        .hover(bar.hover)
        .press_scale(tokens::PRESS_SCALE)
        .child(
            text(String::from(label))
                .font(tokens::BAR_PANEL_TITLE_TEXT)
                .color(if enabled {
                    bar.text
                } else {
                    bar.text_secondary
                }),
        );
    if enabled {
        target = target.on_press(move |s: &mut BarState| request_audio(s, command));
    }
    target
}

/// One brightness step target.
fn brightness_step(
    bar: &BarTokens,
    key: &'static str,
    label: &'static str,
    accessible: &'static str,
    enabled: bool,
    command: BrightnessCommand,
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
        .hit()
        .role("button")
        .label_static(accessible)
        .help(accessible)
        .focusable(enabled)
        .hover(bar.hover)
        .press_scale(tokens::PRESS_SCALE)
        .child(
            text(String::from(label))
                .font(tokens::BAR_PANEL_TITLE_TEXT)
                .color(if enabled {
                    bar.text
                } else {
                    bar.text_secondary
                }),
        );
    if enabled {
        target = target.on_press(move |s: &mut BarState| request_brightness(s, command));
    }
    target
}

/// The measured width left for a track inside one control row.
fn track_width(panel_width: f32) -> f32 {
    (panel_width
        - tokens::BAR_ISLAND_RIM_WIDTH * 2.0
        - tokens::BAR_PANEL_PADDING * 2.0
        - tokens::BAR_CONTROL_STEP * 2.0
        - tokens::BAR_ISLAND_GAP * 2.0)
        .max(tokens::BAR_CONTROL_HANDLE)
}

/// A 4 pt track with the accent fill and a round handle at the filled end.
///
/// The fill stops at the handle centre; the handle travels between half its
/// diameter and the track width minus half, so it never leaves the track. The
/// whole 28 pt row is the drag target: the 4 pt visual is too thin to hit, and
/// a drag maps its local x to an absolute percentage.
#[allow(clippy::too_many_arguments)]
fn track(
    bar: &BarTokens,
    key: &'static str,
    title: &'static str,
    fraction: f32,
    percent: u8,
    enabled: bool,
    panel_width: f32,
    on_drag: impl Fn(&mut BarState, u8) + 'static,
) -> El {
    let width = track_width(panel_width);
    let handle = tokens::BAR_CONTROL_HANDLE;
    let fraction = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let centre = handle / 2.0 + fraction * (width - handle).max(0.0);
    let mut visual = el()
        .w(width)
        .h(tokens::BAR_CONTROL_TRACK_HEIGHT)
        .radius(tokens::BAR_CONTROL_TRACK_HEIGHT / 2.0)
        .fill(bar.rim);
    if enabled && fraction > 0.0 {
        visual = visual.child(
            el().absolute(0.0, 0.0)
                .w(centre)
                .h(tokens::BAR_CONTROL_TRACK_HEIGHT)
                .radius(tokens::BAR_CONTROL_TRACK_HEIGHT / 2.0)
                .fill(bar.accent),
        );
    }
    if enabled {
        visual = visual.child(
            el().key(format!("{key}-handle"))
                .absolute(
                    centre - handle / 2.0,
                    -(handle - tokens::BAR_CONTROL_TRACK_HEIGHT) / 2.0,
                )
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
        .hit()
        .role("slider")
        .label(format!("{title} slider"))
        .focusable(enabled);
    if enabled {
        slot = slot.on_drag(move |s: &mut BarState, drag: &mut Drag, _tx| {
            if matches!(drag.phase, Phase::Down) {
                // Start from the value the track already shows, so a press on
                // the handle does not resend the same percentage.
                drag.data = f32::from(percent) + 1.0;
            }
            let travel = drag.w.max(1.0);
            let next = (drag.x / travel * 100.0).round().clamp(0.0, 100.0) as u8;
            let marker = f32::from(next) + 1.0;
            if (drag.data - marker).abs() > f32::EPSILON {
                drag.data = marker;
                on_drag(s, next);
            }
        });
    }
    slot.child(visual)
}

/// The read-only battery strip.
fn battery_strip(state: &BarState, bar: &BarTokens) -> El {
    let snapshot = &state.tray.system.snapshot;
    let charging = snapshot.charging == Some(true);
    let value = match (snapshot.battery_percent, snapshot.charging) {
        (Some(percent), Some(true)) => format!("{percent}% \u{00b7} Charging"),
        (Some(percent), _) => format!("{percent}%"),
        (None, Some(true)) => String::from("Charging"),
        (None, _) => String::from("Unavailable"),
    };
    row()
        .w_full()
        .h(tokens::BAR_CONTROL_STEP + tokens::BAR_PANEL_GAP)
        .key("control-battery")
        .radius(tokens::BAR_PANEL_PADDING)
        .fill(bar.segment)
        .px(tokens::BAR_PANEL_GAP + tokens::BAR_LABEL_GAP)
        .gap(tokens::BAR_PANEL_GAP)
        .items_center()
        .role("status")
        .label(state.tray.battery_label())
        .child(
            icon(
                if charging {
                    &icons_material::BATTERY_CHARGING
                } else {
                    &icons_material::BATTERY
                },
                tokens::BAR_ISLAND_TRAY_GLYPH,
            )
            .color(if charging {
                tokens::ACCENT_GREEN
            } else {
                bar.text_secondary
            }),
        )
        .child(
            text(String::from("Battery"))
                .font(tokens::BAR_PANEL_TITLE_TEXT)
                .color(bar.text)
                .grow(1.0),
        )
        .child(
            text(value)
                .font(tokens::BAR_PANEL_TITLE_TEXT)
                .color(bar.text),
        )
}
