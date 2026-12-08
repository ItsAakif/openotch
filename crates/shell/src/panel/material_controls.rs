//! The Material Controls body: two tall fill slabs, two wide radio pills, four
//! equal squircle tiles and the segmented power footer.
//!
//! Geometry and colours come from the measured Material quick-settings
//! reference: a 73 pt capsule slab pair, a grow-width right column and a
//! pastel accent used only for live fills and selected pills. Every missing
//! port stays visibly disabled with a faint treatment instead of pretending to
//! work.

use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{Color, El, Phase, col, el, icon, row, text};
use openotch_ui::{icons_material, tokens};

use openotch_platform::audio::AudioCommand;
use openotch_platform::brightness::BrightnessCommand;
use openotch_platform::radios::RadioCommand;

use crate::notch::NotchState;

use super::controls::{percent_from_slider, radio_label};

/// The Material Controls body: a fixed capsule pair on the left and the growing
/// pill/tile column on the right.
pub(super) fn panel(state: &NotchState) -> El {
    row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::MATERIAL_SLAB_GAP)
        .child(tall_slabs(state))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .gap(tokens::MATERIAL_QS_ROW_GAP)
                .child(radio_pills(state))
                .child(squircle_tiles(state)),
        )
}

/// The two tall capsules share one fixed left column.
fn tall_slabs(state: &NotchState) -> El {
    row()
        .w(tokens::MATERIAL_SLAB_WIDTH * 2.0 + tokens::MATERIAL_SLAB_GAP)
        .h_full()
        .min_w(0.0)
        .gap(tokens::MATERIAL_SLAB_GAP)
        .child(brightness_slab(state))
        .child(volume_slab(state))
}

/// One tall Material capsule: a raised track with an accent fill from the bottom
/// and the value near the top, the glyph inside the bottom.
fn slab_shell(state: &NotchState, fraction: f32, fill_key: &'static str) -> El {
    let palette = state.palette();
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
                .fill(palette.accent),
        );
    }
    el().w(tokens::MATERIAL_SLAB_WIDTH)
        .h_full()
        .min_w(0.0)
        .radius(tokens::MATERIAL_TALL_SLAB_RADIUS)
        .fill(palette.raised)
        .clip_rounded(tokens::MATERIAL_TALL_SLAB_RADIUS)
        .child(fill)
}

/// The ink for the value in the top of a capsule: dark once the fill reaches it.
fn value_ink(state: &NotchState, fraction: f32) -> Color {
    if fraction.is_finite() && fraction >= 0.85 {
        state.palette().on_selected
    } else {
        state.palette().outline
    }
}

/// The ink for the glyph inside the bottom of a capsule: dark once the fill
/// covers the bottom edge.
fn glyph_ink(state: &NotchState, fraction: f32) -> Color {
    if fraction.is_finite() && fraction >= 0.12 {
        state.palette().on_selected
    } else {
        state.palette().outline
    }
}

/// The brightness capsule, bound to the real DDC/CI percentage.
fn brightness_slab(state: &NotchState) -> El {
    if !state.brightness.supported {
        return unavailable_slab(
            state,
            "brightness-slider",
            "brightness-note",
            &icons_material::SUN,
            state.brightness.reason.as_deref(),
        );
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
            if d.phase == Phase::Up
                && !d.cancelled()
                && let Some(tx) = &s.brightness_tx
            {
                let percent = percent_from_slider(d.y, d.h);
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
                .child(
                    text(value)
                        .key("brightness-value")
                        .font(tokens::CONTROL_TILE_TITLE_TEXT)
                        .color(value_ink(state, fraction)),
                )
                .child(
                    icon(&icons_material::SUN, tokens::CONTROL_SLAB_GLYPH)
                        .color(glyph_ink(state, fraction)),
                ),
        )
}

/// The volume capsule, bound to the real 0-100% master volume.
fn volume_slab(state: &NotchState) -> El {
    let fraction =
        (f32::from(state.audio.volume_percent) / tokens::VOLUME_MAX_PERCENT).clamp(0.0, 1.0);
    let glyph = if state.audio.muted {
        &icons_material::MUTE
    } else {
        &icons_material::MUSIC
    };
    slab_shell(state, fraction, "volume-fill")
        .key("volume-slab")
        .on_drag(|s: &mut NotchState, d, _tx| {
            if d.phase == Phase::Up
                && !d.cancelled()
                && let Some(tx) = &s.audio_tx
            {
                let percent = percent_from_slider(d.y, d.h);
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
                .child(
                    text(state.audio.volume_label())
                        .key("audio-volume")
                        .font(tokens::CONTROL_TILE_TITLE_TEXT)
                        .color(value_ink(state, fraction)),
                )
                .child(icon(glyph, tokens::CONTROL_SLAB_GLYPH).color(glyph_ink(state, fraction))),
        )
}

/// An honest unavailable capsule: no fill, a faint glyph and the reason line.
fn unavailable_slab(
    state: &NotchState,
    key: &'static str,
    note_key: &'static str,
    glyph: &'static openotch_ui::rune::Icon,
    reason: Option<&str>,
) -> El {
    let palette = state.palette();
    el().key(key)
        .w(tokens::MATERIAL_SLAB_WIDTH)
        .h_full()
        .min_w(0.0)
        .radius(tokens::MATERIAL_TALL_SLAB_RADIUS)
        .fill(palette.raised)
        .padding(tokens::CONTROL_SLAB_PADDING)
        .justify_between()
        .items_center()
        .child(
            text(reason.unwrap_or("Unavailable"))
                .key(note_key)
                .font(tokens::CONTROL_TILE_STATE_TEXT)
                .color(palette.outline_faint)
                .wrap(),
        )
        .child(icon(glyph, tokens::CONTROL_SLAB_GLYPH).color(palette.outline_faint))
}

/// The two wide labelled radio pills.
fn radio_pills(state: &NotchState) -> El {
    row()
        .w_full()
        .h(tokens::MATERIAL_PILL_HEIGHT)
        .gap(tokens::MATERIAL_PILL_GAP)
        .child(radio_pill(
            state,
            "qs-wifi",
            "controls-wifi",
            &icons_material::WIFI,
            "Wi-Fi",
            true,
        ))
        .child(radio_pill(
            state,
            "qs-bluetooth",
            "controls-bluetooth",
            &icons_material::BLUETOOTH,
            "Bluetooth",
            false,
        ))
}

/// One wide pill: a dark raised slab with a bright teal glyph, title and state.
fn radio_pill(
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
        return unavailable_pill(state, key, icon_key, glyph, label);
    };
    // The pill stays a dark raised slab; the glyph, title and state carry the
    // bright teal accent, so a live accent never turns the radio row into a
    // muted dark-teal chip.
    let chip = palette.accent.alpha(tokens::CHIP_TINT_ALPHA);
    let chip_ink = palette.accent;
    let label_ink = palette.accent;
    let state_ink = if on {
        palette.accent
    } else {
        palette.outline_secondary
    };
    el().key(key)
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .radius(tokens::MATERIAL_PILL_HEIGHT / 2.0)
        .fill(palette.raised)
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
        .press_scale(tokens::PRESS_SCALE)
        .child(
            row()
                .w_full()
                .h_full()
                .px(tokens::MATERIAL_PILL_PADDING)
                .gap(tokens::MATERIAL_PILL_GAP)
                .items_center()
                .child(
                    el().key(icon_key)
                        .size(
                            tokens::MATERIAL_ICON_CHIP_SIZE,
                            tokens::MATERIAL_ICON_CHIP_SIZE,
                        )
                        .radius(tokens::MATERIAL_ICON_CHIP_RADIUS)
                        .fill(chip)
                        .center()
                        .child(icon(glyph, tokens::MATERIAL_TILE_GLYPH).color(chip_ink)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(tokens::CONTROL_TILE_ICON_GAP)
                        .child(
                            text(label)
                                .font(tokens::CONTROL_TILE_TITLE_TEXT)
                                .color(label_ink)
                                .truncate(),
                        )
                        .child(
                            text(if on { "On" } else { "Off" })
                                .font(tokens::CONTROL_TILE_STATE_TEXT)
                                .color(state_ink),
                        ),
                ),
        )
}

/// One honest unavailable pill: no press, faint chip and a faint reason.
fn unavailable_pill(
    state: &NotchState,
    key: &'static str,
    icon_key: &'static str,
    glyph: &'static openotch_ui::rune::Icon,
    label: &'static str,
) -> El {
    let palette = state.palette();
    el().key(key)
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .radius(tokens::MATERIAL_PILL_HEIGHT / 2.0)
        .fill(palette.raised)
        .on_background_press(|_s: &mut NotchState| {})
        .role("button")
        .label_static(label)
        .disabled(true)
        .child(
            row()
                .w_full()
                .h_full()
                .px(tokens::MATERIAL_PILL_PADDING)
                .gap(tokens::MATERIAL_PILL_GAP)
                .items_center()
                .child(
                    el().key(icon_key)
                        .size(
                            tokens::MATERIAL_ICON_CHIP_SIZE,
                            tokens::MATERIAL_ICON_CHIP_SIZE,
                        )
                        .radius(tokens::MATERIAL_ICON_CHIP_RADIUS)
                        .fill(palette.outline_faint.alpha(tokens::CHIP_TINT_ALPHA))
                        .center()
                        .child(
                            icon(glyph, tokens::MATERIAL_TILE_GLYPH).color(palette.outline_faint),
                        ),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(tokens::CONTROL_TILE_ICON_GAP)
                        .child(
                            text(label)
                                .font(tokens::CONTROL_TILE_TITLE_TEXT)
                                .color(palette.outline_faint)
                                .truncate(),
                        )
                        .child(
                            text("Unavailable")
                                .font(tokens::CONTROL_TILE_STATE_TEXT)
                                .color(palette.outline_faint),
                        ),
                ),
        )
}

/// The four equal squircle tiles: Night light, Focus, Mute and Battery.
///
/// Every tile is a bright primary container with ink content, matching the
/// reference. Unavailable ports keep their honest disabled label but never
/// fall back to a muted dark-teal fill.
fn squircle_tiles(state: &NotchState) -> El {
    let palette = state.palette();
    let mute_available = state.audio.available;
    let mute_glyph = if state.audio.muted {
        &icons_material::VOLUME_UP
    } else {
        &icons_material::MUTE
    };
    row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::MATERIAL_PILL_GAP)
        .child(unavailable_squircle(
            state,
            "controls-nightlight",
            "qs-nightlight",
            &icons_material::MOON,
            "Night light (unavailable)",
            palette.accent,
        ))
        .child(unavailable_squircle(
            state,
            "controls-focus",
            "qs-focus",
            &icons_material::FOCUS,
            "Focus (unavailable)",
            palette.accent,
        ))
        .child(squircle_tile(
            state,
            "mute-toggle",
            "qs-mute",
            mute_glyph,
            if state.audio.muted { "Unmute" } else { "Mute" },
            mute_available,
            palette.accent,
            |s: &mut NotchState| {
                if let Some(tx) = &s.audio_tx {
                    let _ = tx.send(AudioCommand::ToggleMute);
                }
            },
        ))
        .child(squircle_tile(
            state,
            "controls-battery",
            "qs-battery",
            &icons_material::BATTERY,
            "Battery",
            false,
            palette.accent,
            |_s: &mut NotchState| {},
        ))
}

/// One enabled squircle tile with a dark glyph on the pastel fill.
#[expect(
    clippy::too_many_arguments,
    reason = "a declarative view helper: each argument is one visual field"
)]
fn squircle_tile(
    state: &NotchState,
    key: &'static str,
    icon_key: &'static str,
    glyph: &'static openotch_ui::rune::Icon,
    label: &'static str,
    focusable: bool,
    fill: Color,
    press: impl Fn(&mut NotchState) + 'static,
) -> El {
    let palette = state.palette();
    let ink = palette.on_selected;
    el().key(key)
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .radius(tokens::MATERIAL_TILE_RADIUS)
        .fill(fill)
        .hover(tokens::lighten(palette.accent, 0.10))
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
        .role("button")
        .label_static(label)
        .focusable(focusable)
        .on_press(move |s: &mut NotchState| press(s))
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(
            icon(glyph, tokens::MATERIAL_TILE_GLYPH)
                .key(icon_key)
                .color(ink),
        )
}

/// One honest dim squircle: visible but disabled, with no fake state.
fn unavailable_squircle(
    state: &NotchState,
    key: &'static str,
    icon_key: &'static str,
    glyph: &'static openotch_ui::rune::Icon,
    label: &'static str,
    fill: Color,
) -> El {
    el().key(key)
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .radius(tokens::MATERIAL_TILE_RADIUS)
        .fill(fill)
        .center()
        .on_background_press(|_s: &mut NotchState| {})
        .role("button")
        .label_static(label)
        .disabled(true)
        .child(
            icon(glyph, tokens::MATERIAL_TILE_GLYPH)
                .key(icon_key)
                .color(state.palette().on_selected),
        )
}

/// The Material power footer: one segmented tray with a light selected pill.
pub(super) fn footer(state: &NotchState) -> El {
    let palette = state.palette();
    row()
        .key("controls-powermode")
        .mx(tokens::MATERIAL_POWER_TRAY_INSET)
        .h(tokens::MATERIAL_POWER_TRAY_HEIGHT)
        .padding(tokens::MATERIAL_POWER_TRAY_PADDING)
        .gap(tokens::POWER_SEGMENT_GAP)
        .radius(tokens::MATERIAL_POWER_TRAY_RADIUS)
        .fill(palette.raised)
        .role("group")
        .label_static("Power mode")
        .child(power_segment(state, "qs-power-battery", "Battery", false))
        .child(power_segment(state, "qs-power-balanced", "Balanced", true))
        .child(power_segment(
            state,
            "qs-power-performance",
            "Performance",
            false,
        ))
}

/// One power segment: the selected pill is the accent with ink text, every
/// segment stays disabled because no power-mode port exists.
fn power_segment(state: &NotchState, key: &'static str, label: &'static str, selected: bool) -> El {
    let palette = state.palette();
    el().key(key)
        .grow(1.0)
        .h(tokens::MATERIAL_POWER_SEGMENT_HEIGHT)
        .px(tokens::POWER_SEGMENT_PADDING)
        .radius(tokens::MATERIAL_POWER_SEGMENT_HEIGHT / 2.0)
        .fill(if selected {
            palette.accent
        } else {
            tokens::TRANSPARENT
        })
        .center()
        .role("button")
        .label_static(label)
        .checked(selected)
        .disabled(true)
        .child(
            text(label)
                .font(tokens::POWER_SEGMENT_TEXT)
                .color(if selected {
                    palette.on_selected
                } else {
                    palette.outline_secondary
                }),
        )
}
