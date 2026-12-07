//! The Controls tab: brightness and volume slabs, the quick-settings grid and
//! the power-mode footer.

use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{Color, El, Phase, col, el, icon, row, text};
use openotch_ui::{components, icons, icons_material, tokens};

use openotch_platform::audio::AudioCommand;
use openotch_platform::brightness::BrightnessCommand;
use openotch_platform::radios::RadioCommand;

use crate::notch::NotchState;

/// The Controls tab: Material renders full-width brightness/volume stadiums
/// above a 2 x 3 tile grid; iOS keeps the measured two-slab layout.
pub(super) fn panel(state: &NotchState) -> El {
    if state.palette().no_border {
        material_panel(state)
    } else {
        legacy_panel(state)
    }
}

/// The Material quick-settings body: one full-width brightness stadium, then
/// two rows of three 40 pt stadium tiles. The 30 + 8 + 88 layout is the 126 pt
/// body from the brief; the real volume port lives in its own tile.
fn material_panel(state: &NotchState) -> El {
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .justify_center()
        .gap(tokens::MATERIAL_PANEL_GAP)
        .child(material_brightness(state))
        .child(material_grid(state))
}

/// One full-width Material slider: a tonal stadium with a left fill from 0-100%.
fn material_slider_shell(
    state: &NotchState,
    key: &'static str,
    fill_key: &'static str,
    fraction: f32,
) -> El {
    let palette = state.palette();
    let fraction = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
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
    el().key(key)
        .w_full()
        .h(tokens::MATERIAL_SLAB_HEIGHT)
        .radius(tokens::MATERIAL_SLAB_RADIUS)
        .fill(palette.raised)
        .clip_rounded(tokens::MATERIAL_SLAB_RADIUS)
        .child(fill)
}

/// The Material brightness stadium, bound to the real DDC/CI percentage.
fn material_brightness(state: &NotchState) -> El {
    let palette = state.palette();
    if !state.brightness.supported {
        return material_unavailable_slider(
            state,
            "brightness-slider",
            "brightness-note",
            &icons_material::SUN,
            "Brightness",
            state.brightness.reason.as_deref(),
        );
    }
    let fraction = (f32::from(state.brightness.percent.unwrap_or(0)) / tokens::VOLUME_MAX_PERCENT)
        .clamp(0.0, 1.0);
    let value = match state.brightness.percent {
        Some(percent) => format!("{percent}%"),
        None => String::from("--"),
    };
    material_slider_shell(state, "brightness-slider", "brightness-fill", fraction)
        .on_drag(|s: &mut NotchState, d, _tx| {
            if d.phase == Phase::Up
                && !d.cancelled()
                && let Some(tx) = &s.brightness_tx
            {
                let percent = percent_from_horizontal_slider(d.x, d.w);
                let _ = tx.send(BrightnessCommand::SetPercent(percent));
            }
        })
        .child(
            row()
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .px(tokens::CONTROL_PADDING)
                .items_center()
                .justify_between()
                .child(
                    row()
                        .gap(tokens::CHIP_LABEL_GAP)
                        .items_center()
                        .child(
                            icon(&icons_material::SUN, tokens::MATERIAL_TILE_GLYPH)
                                .color(palette.outline),
                        )
                        .child(
                            text("Brightness")
                                .font(tokens::CONTROL_TILE_TITLE_TEXT)
                                .color(palette.outline),
                        ),
                )
                .child(
                    text(value)
                        .key("brightness-value")
                        .font(tokens::CONTROL_TILE_TITLE_TEXT)
                        .color(palette.outline),
                ),
        )
}

/// The Material volume tile: a stadium with a left fill bound to the real 0-100%
/// master volume. The speaker chip is the mute toggle; dragging anywhere else on
/// the tile sets the volume, so both real ports stay in the 2 x 3 grid.
fn material_volume_tile(state: &NotchState) -> El {
    let palette = state.palette();
    let fraction =
        (f32::from(state.audio.volume_percent) / tokens::VOLUME_MAX_PERCENT).clamp(0.0, 1.0);
    let (glyph, action_label) = if state.audio.muted {
        (&icons_material::MUTE, "Unmute")
    } else {
        (&icons_material::VOLUME_UP, "Mute")
    };
    let mut fill = row().absolute(0.0, 0.0).w_full().h_full();
    if fraction > 0.0 {
        fill = fill.child(
            el().key("volume-fill")
                .h_full()
                .grow(fraction)
                .min_w(0.0)
                .fill(palette.accent),
        );
    }
    if fraction < 1.0 {
        fill = fill.child(el().h_full().grow(1.0 - fraction).min_w(0.0));
    }
    el().key("volume-slab")
        .grow(1.0)
        .h(tokens::MATERIAL_TILE_HEIGHT)
        .min_w(0.0)
        .radius(tokens::MATERIAL_TILE_RADIUS)
        .fill(palette.raised)
        .clip_rounded(tokens::MATERIAL_TILE_RADIUS)
        .on_drag(|s: &mut NotchState, d, _tx| {
            if d.phase == Phase::Up
                && !d.cancelled()
                && let Some(tx) = &s.audio_tx
            {
                let percent = percent_from_horizontal_slider(d.x, d.w);
                let _ = tx.send(AudioCommand::SetPercent(percent));
            }
        })
        .child(fill)
        .child(
            row()
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .px(tokens::CONTROL_TILE_PADDING)
                .gap(tokens::CARD_GAP)
                .items_center()
                .child(
                    el().key("mute-toggle")
                        .size(
                            tokens::MATERIAL_ICON_CHIP_SIZE,
                            tokens::MATERIAL_ICON_CHIP_SIZE,
                        )
                        .radius(tokens::MATERIAL_ICON_CHIP_RADIUS)
                        .fill(palette.outline_secondary.alpha(tokens::CHIP_TINT_ALPHA))
                        .center()
                        .role("button")
                        .label_static(action_label)
                        .focusable(true)
                        .on_press(|s: &mut NotchState| {
                            if let Some(tx) = &s.audio_tx {
                                let _ = tx.send(AudioCommand::ToggleMute);
                            }
                        })
                        .press_motion(motion::SNAPPY, motion::SNAPPY)
                        .press_scale(tokens::PRESS_SCALE)
                        .child(icon(glyph, tokens::MATERIAL_TILE_GLYPH).color(palette.outline)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(tokens::CONTROL_TILE_ICON_GAP)
                        .child(
                            text("Volume")
                                .font(tokens::CONTROL_TILE_TITLE_TEXT)
                                .color(palette.outline)
                                .truncate(),
                        )
                        .child(
                            row()
                                .gap(tokens::TAB_DOT_GAP)
                                .items_center()
                                .child(
                                    text(state.audio.volume_label())
                                        .key("audio-volume")
                                        .font(tokens::CONTROL_TILE_STATE_TEXT)
                                        .color(palette.outline_secondary),
                                )
                                .child(
                                    text(state.audio.state_label())
                                        .key("audio-state")
                                        .font(tokens::CONTROL_TILE_STATE_TEXT)
                                        .color(palette.outline_faint),
                                ),
                        ),
                ),
        )
}

/// An honest full-width unavailable slider: tonal, no fill, and the reason line.
fn material_unavailable_slider(
    state: &NotchState,
    key: &'static str,
    note_key: &'static str,
    glyph: &'static openotch_ui::rune::Icon,
    label: &'static str,
    reason: Option<&str>,
) -> El {
    let palette = state.palette();
    let note = reason.unwrap_or("Not available yet");
    el().key(key)
        .w_full()
        .h(tokens::MATERIAL_SLAB_HEIGHT)
        .radius(tokens::MATERIAL_SLAB_RADIUS)
        .fill(palette.raised)
        .px(tokens::CONTROL_PADDING)
        .items_center()
        .justify_between()
        .child(
            row()
                .gap(tokens::CHIP_LABEL_GAP)
                .items_center()
                .child(icon(glyph, tokens::MATERIAL_TILE_GLYPH).color(palette.outline_faint))
                .child(
                    text(label)
                        .font(tokens::CONTROL_TILE_TITLE_TEXT)
                        .color(palette.outline_secondary),
                ),
        )
        .child(
            text(note)
                .key(note_key)
                .font(tokens::CONTROL_TILE_STATE_TEXT)
                .color(palette.outline_faint)
                .truncate(),
        )
}

/// The Material 2 x 3 tile grid. Every real toggle keeps its handler; missing
/// ports keep a visible reason instead of pretending to work.
fn material_grid(state: &NotchState) -> El {
    col()
        .w_full()
        .gap(tokens::MATERIAL_PANEL_GAP)
        .child(
            row()
                .w_full()
                .gap(tokens::MATERIAL_PANEL_GAP)
                .child(material_radio_tile(
                    state,
                    "qs-wifi",
                    "controls-wifi",
                    &icons_material::WIFI,
                    "Wi-Fi",
                    true,
                ))
                .child(material_radio_tile(
                    state,
                    "qs-bluetooth",
                    "controls-bluetooth",
                    &icons_material::BLUETOOTH,
                    "Bluetooth",
                    false,
                ))
                .child(material_unavailable_tile(
                    state,
                    "qs-nightlight",
                    "controls-nightlight",
                    &icons_material::MOON,
                    "Night light",
                )),
        )
        .child(
            row()
                .w_full()
                .gap(tokens::MATERIAL_PANEL_GAP)
                .child(material_unavailable_tile(
                    state,
                    "qs-focus",
                    "controls-focus",
                    &icons_material::FOCUS,
                    "Focus",
                ))
                .child(material_volume_tile(state))
                .child(material_battery_tile(state)),
        )
}

/// The horizontal layout inside a Material stadium tile.
fn material_tile_body(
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
    row()
        .w_full()
        .h_full()
        .px(tokens::CONTROL_TILE_PADDING)
        .gap(tokens::CARD_GAP)
        .items_center()
        .child(
            el().key(icon_key)
                .size(
                    tokens::MATERIAL_ICON_CHIP_SIZE,
                    tokens::MATERIAL_ICON_CHIP_SIZE,
                )
                .radius(tokens::MATERIAL_ICON_CHIP_RADIUS)
                .fill(tint.alpha(tokens::CHIP_TINT_ALPHA))
                .center()
                .child(icon(glyph, tokens::MATERIAL_TILE_GLYPH).color(if faint {
                    tokens::TEXT_FAINT
                } else {
                    tint
                })),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(tokens::CONTROL_TILE_ICON_GAP)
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
                .child(status_text),
        )
}

/// One real Material radio toggle.
fn material_radio_tile(
    state: &NotchState,
    key: &'static str,
    icon_key: &'static str,
    glyph: &'static openotch_ui::rune::Icon,
    label: &'static str,
    wifi: bool,
) -> El {
    let palette = state.palette();
    let radio_state = if wifi {
        state.radios.wifi
    } else {
        state.radios.bluetooth
    };
    let Some(on) = radio_state else {
        return material_unavailable_tile(state, key, icon_key, glyph, label);
    };
    let tint = if on {
        palette.accent
    } else {
        palette.outline_secondary
    };
    let fill = if on { palette.hover } else { palette.raised };
    let mut tile = el()
        .key(key)
        .grow(1.0)
        .h(tokens::MATERIAL_TILE_HEIGHT)
        .min_w(0.0)
        .radius(tokens::MATERIAL_TILE_RADIUS)
        .fill(fill)
        .hover(palette.hover)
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
        .press_scale(tokens::PRESS_SCALE);
    tile = tile.child(material_tile_body(
        icon_key,
        glyph,
        tint,
        label,
        if on { "On" } else { "Off" },
        false,
        None,
    ));
    tile
}

/// The Material Battery readout tile.
fn material_battery_tile(state: &NotchState) -> El {
    let palette = state.palette();
    el().key("qs-battery")
        .grow(1.0)
        .h(tokens::MATERIAL_TILE_HEIGHT)
        .min_w(0.0)
        .radius(tokens::MATERIAL_TILE_RADIUS)
        .fill(palette.raised)
        .child(material_tile_body(
            "controls-battery",
            &icons_material::BATTERY,
            palette.accent,
            "Battery",
            state.system.battery_label(),
            false,
            None,
        ))
}

/// One honest Material unavailable tile.
fn material_unavailable_tile(
    state: &NotchState,
    key: &'static str,
    icon_key: &'static str,
    glyph: &'static openotch_ui::rune::Icon,
    label: &'static str,
) -> El {
    let palette = state.palette();
    el().key(key)
        .grow(1.0)
        .h(tokens::MATERIAL_TILE_HEIGHT)
        .min_w(0.0)
        .radius(tokens::MATERIAL_TILE_RADIUS)
        .fill(palette.raised)
        .on_background_press(|_s: &mut NotchState| {})
        .role("button")
        .label_static(label)
        .disabled(true)
        .child(material_tile_body(
            icon_key,
            glyph,
            palette.outline_secondary,
            label,
            "Unavailable",
            true,
            None,
        ))
}

/// Map a horizontal release on a full-width stadium to a whole percent.
#[must_use]
fn percent_from_horizontal_slider(x: f32, width: f32) -> u8 {
    if !width.is_finite() || width <= 0.0 || !x.is_finite() {
        return 0;
    }
    ((x / width).clamp(0.0, 1.0) * 100.0).round() as u8
}

/// The iOS Controls body: two tall fill slabs and a 3 x 2 grid of quick tiles.
///
/// The two slabs and the tile grid share the full body height, so the 10 pt gap
/// above the power tray stays intact while the slabs still reach the tall band.
fn legacy_panel(state: &NotchState) -> El {
    row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::PANEL_GAP)
        .child(brightness_slab(state))
        .child(volume_slab(state))
        .child(controls_grid(state))
}

/// The slab's tube radius, clamped so opposite corners never overlap.
fn slab_radius() -> f32 {
    tokens::CONTROL_SLAB_RADIUS.min(tokens::CONTROL_SLAB_WIDTH / 2.0)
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
    let radius = slab_radius();
    el().w(tokens::CONTROL_SLAB_WIDTH)
        .h_full()
        .min_w(0.0)
        .radius(radius)
        .fill(state.surface.raised())
        .clip_rounded(radius)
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

/// The volume slab: the live value inside the top and a speaker inside the bottom
/// fill. The fill is the real 0-100% master volume.
///
/// Dragging the slab sends one `SetPercent` on release, exactly like Brightness,
/// so the worker's next snapshot stays the source of truth.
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
        .on_drag(|s: &mut NotchState, d, _tx| {
            // The fill grows from the bottom, so a release at the top is 100%
            // and one at the bottom is 0%.
            if d.phase == Phase::Up
                && !d.cancelled()
                && let Some(tx) = &s.audio_tx
            {
                let percent = percent_from_slider(d.y, d.h);
                // A closed worker leaves the last snapshot on screen.
                let _ = tx.send(AudioCommand::SetPercent(percent));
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
                .child(slab_value(
                    "audio-volume",
                    state.audio.volume_label(),
                    fraction,
                ))
                .child(icon(glyph, tokens::CONTROL_SLAB_GLYPH).color(slab_glyph_ink(fraction))),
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
        .radius(slab_radius())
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
/// an 11 pt state line, each centred horizontally in the tile.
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
        .items_center()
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

/// The Controls footer: a compact honest power-mode line for Material, the
/// measured segmented tray for iOS.
pub(super) fn footer(state: &NotchState) -> El {
    if state.palette().no_border {
        return material_footer(state);
    }
    legacy_footer(state)
}

/// The Material power footer: no port exists, so it is one honest line rather
/// than three dead stadium segments. The key is kept for tests and focus.
fn material_footer(state: &NotchState) -> El {
    let palette = state.palette();
    row()
        .key("controls-powermode")
        .w_full()
        .h(tokens::FOOTER_HINT_HEIGHT)
        .items_center()
        .justify_between()
        .role("group")
        .label_static("Power mode")
        .child(
            text("Power mode")
                .font(tokens::CAPTION_TEXT)
                .color(palette.outline_secondary),
        )
        .child(
            text("Profile port not built")
                .font(tokens::CAPTION_TEXT)
                .color(palette.outline_faint),
        )
}

/// The iOS power tray: one segmented Battery / Balanced / Performance tray.
///
/// No power-mode port exists in this build, so every segment is rendered, named
/// and visible but inert and disabled; Battery is therefore also disabled when no
/// battery is present. Balanced keeps the bone selected pill so the tray still
/// reads as a control, ready for a real port.
fn legacy_footer(state: &NotchState) -> El {
    row()
        .key("controls-powermode")
        .mx(tokens::POWER_TRAY_INSET)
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
