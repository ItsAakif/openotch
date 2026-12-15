//! The control centre above the right island.
//!
//! Two tonal tiles carry the radio state as a glanceable pair, two measured
//! slider rows change volume and brightness, and a battery strip reports the
//! last value. The iOS panel keeps its accent-washed tiles and 28 pt step
//! targets; the flat Material panel paints the M3 tonal pair, a 4/20 track with
//! pointer drag and an honest disabled state. Neither path invents a value: an
//! unavailable port says so in its own row and the slider disables.

use openotch_platform::audio::AudioCommand;
use openotch_platform::brightness::BrightnessCommand;
use openotch_platform::radios::RadioCommand;
use openotch_ui::icons_ios;
use openotch_ui::icons_material;
use openotch_ui::rune::{Drag, El, Icon, Key, KeyEvent, Phase, col, el, icon, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens};
use openotch_ui::tokens;

use super::BarState;
use super::islands::panels::PanelRoom;
use super::islands::{panel_header, request_audio, request_brightness, request_radio};

/// The control-centre body.
///
/// The height planner clamps to `room`; the body keeps its current rows until
/// a later slice reflows it.
pub(super) fn control_centre(
    state: &BarState,
    bar: &BarTokens,
    panel_width: f32,
    _room: PanelRoom,
) -> El {
    let panel = state.tokens().panel();
    let flat = panel.rim <= 0.0;
    let tray = &state.tray;
    let wifi_on = tray.radios.wifi == Some(true);
    let bt_on = tray.radios.bluetooth == Some(true);
    let audio_available = tray.audio.available;
    let volume = if !audio_available {
        String::from("Unavailable")
    } else if tray.audio.muted {
        String::from("Muted")
    } else {
        format!("{}%", tray.audio.volume_percent)
    };
    let volume_fraction = if audio_available && !tray.audio.muted {
        f32::from(tray.audio.volume_percent) / 100.0
    } else {
        0.0
    };
    let volume_percent = if audio_available {
        tray.audio.volume_percent
    } else {
        0
    };
    let wifi_glyph = if flat {
        if wifi_on {
            &icons_material::WIFI_FILLED
        } else {
            &icons_material::WIFI
        }
    } else {
        &icons_ios::WIFI_ICON
    };
    let mut body = col()
        .w_full()
        .h_full()
        .gap(panel.gap)
        .child(panel_header(
            bar,
            &panel,
            "Control centre",
            Some(state.date_label.clone()),
        ))
        .child(
            row()
                .w_full()
                .gap(panel.gap)
                .child(tile(
                    bar,
                    &panel,
                    "control-wifi",
                    wifi_glyph,
                    "Wi-Fi",
                    match tray.radios.wifi {
                        Some(true) => String::from("On"),
                        Some(false) => String::from("Off"),
                        None => String::from("Unavailable"),
                    },
                    tray.radios.wifi.is_some(),
                    wifi_on,
                    RadioCommand::Set {
                        wifi: true,
                        on: !wifi_on,
                    },
                ))
                .child(tile(
                    bar,
                    &panel,
                    "control-bluetooth",
                    &icons_material::BLUETOOTH,
                    "Bluetooth",
                    match tray.radios.bluetooth {
                        Some(true) => String::from("On"),
                        Some(false) => String::from("Off"),
                        None => String::from("Unavailable"),
                    },
                    tray.radios.bluetooth.is_some(),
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
                .gap(panel.gap)
                .child(if flat {
                    material_slider(
                        bar,
                        &panel,
                        panel_width,
                        "control-volume",
                        "Volume",
                        volume,
                        volume_fraction,
                        volume_percent,
                        audio_available,
                        SliderKind::Volume,
                    )
                } else {
                    slider(
                        bar,
                        panel_width,
                        "control-volume",
                        "Volume",
                        volume,
                        &icons_ios::VOLUME_UP_ICON,
                        volume_fraction,
                        volume_percent,
                        audio_available,
                        AudioCommand::VolumeDown,
                        AudioCommand::VolumeUp,
                        |s: &mut BarState, percent| {
                            request_audio(s, AudioCommand::SetPercent(percent));
                        },
                    )
                })
                .child(if flat {
                    material_brightness_slider(state, bar, &panel, panel_width)
                } else {
                    brightness_slider(state, bar, panel_width)
                }),
        )
        .child(if flat {
            material_battery_row(state, bar, &panel)
        } else {
            battery_strip(state, bar)
        });
    if flat {
        body = body.child(material_power_row(bar, &panel));
    }
    body
}

/// The whole control-centre height for one panel value and runtime room.
///
/// Every row is a part of the sum, so a row change cannot silently overflow the
/// overlay. The iOS value is [`tokens::BAR_CONTROL_PANEL_HEIGHT`]; the Material
/// value is [`tokens::M3E_CONTROL_PANEL_HEIGHT`], which includes the documented
/// power footer row. The result clamps to the room above the island anchor.
pub(super) fn panel_height(panel: &PanelTokens, room: PanelRoom) -> f32 {
    let flat = panel.rim <= 0.0;
    let slider = if flat {
        tokens::M3E_SLIDER_ROW
    } else {
        tokens::BAR_CONTROL_SLIDER_HEIGHT
    };
    let battery = if flat {
        tokens::M3E_BATTERY_ROW
    } else {
        tokens::BAR_CONTROL_STEP + tokens::BAR_PANEL_GAP
    };
    let power = if flat { tokens::M3E_POWER_ROW } else { 0.0 };
    let sliders = slider * 2.0 + panel.gap;
    let mut height = panel.padding * 2.0
        + panel.header
        + panel.gap
        + panel.tile
        + panel.gap
        + sliders
        + panel.gap
        + battery;
    if power > 0.0 {
        height += panel.gap + power;
    }
    height.min(room.height)
}

/// The ink of a disabled Material control: on-surface at 38%.
fn disabled_ink(panel: &PanelTokens) -> openotch_ui::rune::Color {
    tokens::state_layer(
        panel.surface,
        tokens::MATERIAL_TEXT,
        tokens::MATERIAL_STATE_DISABLED,
    )
}

/// The fill of a disabled Material control: the low container at 12%.
fn disabled_fill() -> openotch_ui::rune::Color {
    tokens::state_layer(
        tokens::MATERIAL_SURFACE_CONTAINER_LOW,
        tokens::MATERIAL_TEXT,
        tokens::MATERIAL_STATE_DISABLED_CONTAINER,
    )
}

/// One radio tile: glyph, title and state.
///
/// The iOS tile keeps its accent wash and 36 pt circle. The Material tile is a
/// flat tonal container with a 24 pt glyph, no border and no circle: an on tile
/// is `primary-container` with `on-primary-container` ink, an off tile is
/// `surface-container-high` with `on-surface-variant` ink, and an unknown radio
/// is the 12% disabled container with 38% ink and no press.
#[allow(clippy::too_many_arguments)]
fn tile(
    bar: &BarTokens,
    panel: &PanelTokens,
    key: &'static str,
    glyph: &'static Icon,
    title: &'static str,
    detail: String,
    available: bool,
    on: bool,
    command: RadioCommand,
) -> El {
    let flat = panel.rim <= 0.0;
    let disabled = flat && !available;
    let fill = if disabled {
        disabled_fill()
    } else if on && flat {
        tokens::MATERIAL_PRIMARY_CONTAINER
    } else if on {
        bar.accent.alpha(tokens::BAR_CONTROL_ON_WASH_ALPHA)
    } else if flat {
        tokens::MATERIAL_SURFACE_CONTAINER_HIGH
    } else {
        bar.segment
    };
    let ink = if disabled {
        disabled_ink(panel)
    } else if on && flat {
        tokens::MATERIAL_ON_PRIMARY_CONTAINER
    } else if on {
        bar.accent
    } else {
        bar.text_secondary
    };
    let action = if !available {
        "unavailable"
    } else if on {
        "turn off"
    } else {
        "turn on"
    };
    let label = format!("{title}: {action}");
    let hover = if !flat {
        bar.hover
    } else if on {
        tokens::state_layer(
            tokens::MATERIAL_PRIMARY_CONTAINER,
            tokens::MATERIAL_ON_PRIMARY_CONTAINER,
            tokens::MATERIAL_STATE_HOVER,
        )
    } else {
        tokens::state_layer(
            tokens::MATERIAL_SURFACE_CONTAINER_HIGH,
            tokens::MATERIAL_TEXT,
            tokens::MATERIAL_STATE_HOVER,
        )
    };
    let radius = if flat {
        tokens::M3E_SHAPE_MD
    } else {
        tokens::BAR_CONTROL_TILE_RADIUS
    };
    let mut body = row()
        .grow(1.0)
        .min_w(tokens::BAR_CONTROL_TILE_MIN_WIDTH)
        .h(panel.tile)
        .key(key)
        .radius(radius)
        .fill(fill)
        .px(if flat {
            tokens::M3E_CONTROL_TILE_PAD
        } else {
            tokens::BAR_CONTROL_CIRCLE * 0.3
        })
        .gap(panel.gap)
        .items_center()
        .role("button")
        .label(label.clone())
        .help(label);
    if !disabled {
        body = body
            .hit()
            .focusable(true)
            .hover(hover)
            .hover_motion(bar.hover_motion, bar.hover_motion)
            .press_scale(tokens::PRESS_SCALE)
            .press_motion(bar.press_motion, bar.press_motion)
            .on_press(move |s: &mut BarState| request_radio(s, command));
    }
    if flat {
        body = body.child(icon(glyph, tokens::M3E_ICON).color(ink));
    } else {
        body = body.child(
            el().size(tokens::BAR_CONTROL_CIRCLE, tokens::BAR_CONTROL_CIRCLE)
                .radius(tokens::BAR_CONTROL_CIRCLE / 2.0)
                .fill(if on {
                    bar.accent.alpha(tokens::BAR_CONTROL_CIRCLE_WASH_ALPHA)
                } else {
                    bar.hover
                })
                .center()
                .child(icon(glyph, tokens::BAR_CONTROL_CIRCLE_GLYPH).color(if on {
                    bar.accent
                } else {
                    bar.text_secondary
                })),
        );
    }
    body.child(
        col()
            .grow(1.0)
            .min_w(0.0)
            .gap(tokens::BAR_LABEL_GAP)
            .child(text(title).font(panel.label_text).color(ink).truncate())
            .child(
                text(detail)
                    .font(panel.meta_text)
                    .color(if flat { ink } else { bar.text_secondary })
                    .truncate(),
            ),
    )
}

/// One iOS slider row: label and value, then step - track +.
#[allow(clippy::too_many_arguments)]
fn slider(
    bar: &BarTokens,
    panel_width: f32,
    key: &'static str,
    title: &'static str,
    detail: String,
    glyph: &'static Icon,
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

/// Which absolute percentage command a Material slider sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SliderKind {
    /// Volume, through the audio worker.
    Volume,
    /// Brightness, through the display worker.
    Brightness,
}

/// Send one absolute percentage to the matching worker.
fn send_percent(state: &mut BarState, kind: SliderKind, percent: u8) {
    match kind {
        SliderKind::Volume => request_audio(state, AudioCommand::SetPercent(percent)),
        SliderKind::Brightness => {
            request_brightness(state, BrightnessCommand::SetPercent(percent));
        }
    }
}

/// The percentage a pointer x maps to on a track with a 20 pt handle.
///
/// The handle travels between half its diameter and the track width minus half,
/// so the very left edge is 0% and the very right edge is 100%. A non-finite
/// pointer or width maps to 0 instead of producing a NaN cast.
#[must_use]
pub(super) fn slider_percent(x: f32, track: f32) -> u8 {
    if !x.is_finite() || !track.is_finite() {
        return 0;
    }
    let handle = tokens::M3E_SLIDER_HANDLE;
    let travel = track - handle;
    if travel <= 0.0 {
        // No handle travel means no pointer x can name a percentage; a
        // centred neutral is the only value that cannot move the control.
        return 50;
    }
    let position = (x - handle / 2.0).clamp(0.0, travel);
    (position / travel * 100.0).round().clamp(0.0, 100.0) as u8
}

/// The width left for a Material track inside one control row.
fn material_track_width(panel_width: f32, panel: &PanelTokens) -> f32 {
    (panel_width - panel.padding * 2.0).max(tokens::M3E_SLIDER_HANDLE)
}

/// One Material slider row: a label and value line over a 4/20 draggable track.
///
/// The row is 48 high and carries no step targets: a drag or the arrow keys send
/// one absolute `SetPercent` per changed integer, so the track is the whole
/// control. An unavailable value paints the track only, with no handle.
#[allow(clippy::too_many_arguments)]
fn material_slider(
    bar: &BarTokens,
    panel: &PanelTokens,
    panel_width: f32,
    key: &'static str,
    title: &'static str,
    detail: String,
    fraction: f32,
    percent: u8,
    enabled: bool,
    kind: SliderKind,
) -> El {
    let ink = if enabled {
        bar.text
    } else {
        disabled_ink(panel)
    };
    let value_ink = if enabled {
        bar.text_secondary
    } else {
        disabled_ink(panel)
    };
    let width = material_track_width(panel_width, panel);
    let handle = tokens::M3E_SLIDER_HANDLE;
    let track_height = tokens::M3E_SLIDER_TRACK;
    let fraction = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let centre = handle / 2.0 + fraction * (width - handle).max(0.0);
    let mut visual = el()
        .w_full()
        .h(track_height)
        .radius(track_height / 2.0)
        .fill(tokens::MATERIAL_TRACK);
    if enabled && fraction > 0.0 {
        visual = visual.child(
            el().absolute(0.0, 0.0)
                .w(centre)
                .h(track_height)
                .radius(track_height / 2.0)
                .fill(tokens::MATERIAL_PRIMARY),
        );
    }
    if enabled {
        visual = visual.child(
            el().key(format!("{key}-handle"))
                .absolute(centre - handle / 2.0, -(handle - track_height) / 2.0)
                .size(handle, handle)
                .radius(handle / 2.0)
                .fill(tokens::MATERIAL_PRIMARY),
        );
    }
    let mut target = el()
        .w_full()
        .h(handle)
        .key(format!("{key}-track"))
        .center()
        .role("slider")
        .label(format!("{title} slider"));
    if enabled {
        target = target
            .hit()
            .focusable(true)
            .on_drag(move |s: &mut BarState, drag: &mut Drag, _tx| {
                if matches!(drag.phase, Phase::Down) {
                    // Start from the painted value, so a press on the handle
                    // does not resend the percentage it already shows.
                    drag.data = f32::from(percent) + 1.0;
                }
                let next = slider_percent(drag.x, drag.w);
                let marker = f32::from(next) + 1.0;
                if (drag.data - marker).abs() > f32::EPSILON {
                    drag.data = marker;
                    send_percent(s, kind, next);
                }
            })
            .on_key(
                move |s: &mut BarState, event: &KeyEvent, _tx| match event.key {
                    Key::Left | Key::Down => {
                        let next = percent.saturating_sub(5);
                        if next != percent {
                            send_percent(s, kind, next);
                        }
                        true
                    }
                    Key::Right | Key::Up => {
                        let next = percent.saturating_add(5).min(100);
                        if next != percent {
                            send_percent(s, kind, next);
                        }
                        true
                    }
                    _ => false,
                },
            );
    }
    col()
        .w_full()
        .h(tokens::M3E_SLIDER_ROW)
        .key(format!("{key}-slider"))
        .gap(tokens::M3E_SLIDER_GAP)
        .justify_center()
        .child(
            row()
                .w_full()
                .items_center()
                .child(text(title).font(tokens::M3E_LABEL_LARGE).color(ink))
                .child(el().grow(1.0))
                .child(text(detail).font(tokens::M3E_LABEL_LARGE).color(value_ink)),
        )
        .child(target.child(visual))
}

/// The Material brightness slider, whose value may be unsupported.
fn material_brightness_slider(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    panel_width: f32,
) -> El {
    let supported = state.tray.brightness.supported;
    let percent = state.tray.brightness.percent.unwrap_or(0);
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
    material_slider(
        bar,
        panel,
        panel_width,
        "control-brightness",
        "Brightness",
        detail,
        fraction,
        percent,
        supported,
        SliderKind::Brightness,
    )
}

/// The iOS brightness slider, whose steps set an absolute percentage.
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

/// The measured width left for an iOS track inside one control row.
fn track_width(panel_width: f32) -> f32 {
    (panel_width
        - tokens::BAR_ISLAND_RIM_WIDTH * 2.0
        - tokens::BAR_PANEL_PADDING * 2.0
        - tokens::BAR_CONTROL_STEP * 2.0
        - tokens::BAR_ISLAND_GAP * 2.0)
        .max(tokens::BAR_CONTROL_HANDLE)
}

/// The iOS 4 pt track with the accent fill and a round handle at the filled end.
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

/// The battery value: percent, charging and the honest unavailable fallback.
fn battery_value(state: &BarState) -> String {
    let snapshot = &state.tray.system.snapshot;
    match (snapshot.battery_percent, snapshot.charging) {
        (Some(percent), Some(true)) => format!("{percent}% \u{00b7} Charging"),
        (Some(percent), _) => format!("{percent}%"),
        (None, Some(true)) => String::from("Charging"),
        (None, _) => String::from("Unavailable"),
    }
}

/// The iOS read-only battery strip.
fn battery_strip(state: &BarState, bar: &BarTokens) -> El {
    let snapshot = &state.tray.system.snapshot;
    let charging = snapshot.charging == Some(true);
    let value = battery_value(state);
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

/// The Material battery row: a 48 pt flat status line with honest ink.
fn material_battery_row(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let snapshot = &state.tray.system.snapshot;
    let known = snapshot.battery_percent.is_some();
    let charging = snapshot.charging == Some(true);
    let value = battery_value(state);
    let ink = if known { bar.text } else { disabled_ink(panel) };
    row()
        .w_full()
        .h(tokens::M3E_BATTERY_ROW)
        .key("control-battery")
        .gap(panel.gap)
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
                tokens::M3E_ICON,
            )
            .color(if charging {
                tokens::MATERIAL_PRIMARY
            } else if known {
                bar.text_secondary
            } else {
                disabled_ink(panel)
            }),
        )
        .child(
            text(String::from("Battery"))
                .font(tokens::M3E_LABEL_LARGE)
                .color(ink)
                .grow(1.0),
        )
        .child(text(value).font(tokens::M3E_LABEL_LARGE).color(ink))
}

/// The Material power footer row: a 48 pt row that posts the honest notice.
fn material_power_row(bar: &BarTokens, panel: &PanelTokens) -> El {
    row()
        .w_full()
        .h(tokens::M3E_POWER_ROW)
        .key("control-power")
        .radius(tokens::M3E_SHAPE_MD)
        .gap(panel.gap)
        .items_center()
        .hit()
        .role("button")
        .label_static("Power")
        .help("Power")
        .focusable(true)
        .hover(panel.state_hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(|s: &mut BarState| {
            s.flyout.close();
            s.notice = Some(String::from(
                "Power actions are not available in this build",
            ));
        })
        .child(power_glyph(bar, panel))
        .child(
            text(String::from("Power"))
                .font(tokens::M3E_LABEL_LARGE)
                .color(bar.text),
        )
}

/// A power ring with a stem and a gap at the top, on the panel surface.
fn power_glyph(bar: &BarTokens, panel: &PanelTokens) -> El {
    let glyph = tokens::M3E_ICON;
    let stroke = tokens::BAR_PANEL_POWER_STROKE;
    el().size(glyph, glyph)
        .child(
            el().absolute(0.0, 0.0)
                .size(glyph, glyph)
                .radius(glyph / 2.0)
                .border(stroke, bar.text_secondary),
        )
        .child(
            el().absolute(glyph / 2.0 - stroke, -1.0)
                .w(stroke * 2.0)
                .h(stroke * 3.0)
                .fill(panel.surface),
        )
        .child(
            el().absolute(glyph / 2.0 - stroke / 2.0, 1.0)
                .w(stroke)
                .h(glyph / 2.0)
                .radius(stroke / 2.0)
                .fill(bar.text_secondary),
        )
}
