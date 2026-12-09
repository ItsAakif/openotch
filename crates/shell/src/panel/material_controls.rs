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
use super::{lit_tile, slider_glyph, slider_value};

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

/// One tall Material capsule: a dark grey track with an accent fill from the
/// bottom and the value near the top, the glyph inside the bottom.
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
    let track = state.theme_tokens().slider_track();
    lit_tile(
        el().w(tokens::MATERIAL_SLAB_WIDTH)
            .h_full()
            .min_w(0.0)
            .radius(tokens::MATERIAL_TALL_SLAB_RADIUS)
            .fill(track)
            .clip_rounded(tokens::MATERIAL_TALL_SLAB_RADIUS)
            .child(fill),
        track,
    )
}

/// The ink for the capsule's top value at this fill fraction.
///
/// The value sits near the top, so it stays light ink over the dark track until
/// the accent fill nearly reaches it, then flips to dark ink on the bright fill.
fn slab_value_ink(state: &NotchState, fraction: f32) -> Color {
    if fraction.is_finite() && fraction >= tokens::MATERIAL_SLAB_VALUE_INK_FRACTION {
        state.palette().on_selected
    } else {
        state.palette().outline
    }
}

/// The ink for the capsule's bottom glyph at this fill fraction.
///
/// The glyph sits near the bottom, so a small fill already covers it and it
/// flips to dark ink early; an empty or near-empty capsule keeps light ink.
fn slab_glyph_ink(state: &NotchState, fraction: f32) -> Color {
    if fraction.is_finite() && fraction > tokens::MATERIAL_SLAB_GLYPH_INK_FRACTION {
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
                .child(slider_value(
                    value,
                    "brightness-value",
                    tokens::CONTROL_TILE_TITLE_TEXT,
                    slab_value_ink(state, fraction),
                ))
                .child(slider_glyph(
                    &icons_material::SUN,
                    tokens::CONTROL_SLAB_GLYPH,
                    slab_glyph_ink(state, fraction),
                )),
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
                .child(slider_value(
                    state.audio.volume_label(),
                    "audio-volume",
                    tokens::CONTROL_TILE_TITLE_TEXT,
                    slab_value_ink(state, fraction),
                ))
                .child(slider_glyph(
                    glyph,
                    tokens::CONTROL_SLAB_GLYPH,
                    slab_glyph_ink(state, fraction),
                )),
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
    lit_tile(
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
            .child(icon(glyph, tokens::CONTROL_SLAB_GLYPH).color(palette.outline_faint)),
        palette.raised,
    )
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

/// One wide pill: the bright accent with ink content when on, the visible
/// raised surface with a light chip and label when off.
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
    let (fill, hover, chip, chip_ink, label_ink, state_ink) = if on {
        (
            palette.accent,
            tokens::lighten(palette.accent, 0.08),
            palette.on_selected.alpha(tokens::CHIP_TINT_ALPHA),
            palette.on_selected,
            palette.on_selected,
            palette.on_selected,
        )
    } else {
        (
            palette.raised,
            palette.hover,
            palette.hover,
            palette.outline_secondary,
            palette.outline,
            palette.outline_secondary,
        )
    };
    lit_tile(
        el().key(key)
            .grow(1.0)
            .h_full()
            .min_w(0.0)
            .radius(tokens::MATERIAL_PILL_HEIGHT / 2.0)
            .fill(fill),
        fill,
    )
    .hover(hover)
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
    lit_tile(
        el().key(key)
            .grow(1.0)
            .h_full()
            .min_w(0.0)
            .radius(tokens::MATERIAL_PILL_HEIGHT / 2.0)
            .fill(palette.raised),
        palette.raised,
    )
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
                    .child(icon(glyph, tokens::MATERIAL_TILE_GLYPH).color(palette.outline_faint)),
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
/// A live tile is the bright accent with ink content; an off, muted or
/// unavailable tile keeps the visible raised surface with a light glyph, so the
/// row always shows which controls are actually carrying state.
fn squircle_tiles(state: &NotchState) -> El {
    let mute_active = state.audio.available && !state.audio.muted;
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
        ))
        .child(unavailable_squircle(
            state,
            "controls-focus",
            "qs-focus",
            &icons_material::FOCUS,
            "Focus (unavailable)",
        ))
        .child(squircle_tile(
            state,
            "mute-toggle",
            "qs-mute",
            mute_glyph,
            if state.audio.muted { "Unmute" } else { "Mute" },
            state.audio.available,
            mute_active,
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
            true,
            |_s: &mut NotchState| {},
        ))
}

/// One squircle tile: ink on the bright accent when active, a light glyph on
/// the raised surface when off.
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
    active: bool,
    press: impl Fn(&mut NotchState) + 'static,
) -> El {
    let palette = state.palette();
    let (fill, glyph_ink) = if active {
        (palette.accent, palette.on_selected)
    } else {
        (palette.raised, palette.outline_secondary)
    };
    lit_tile(
        el().key(key)
            .grow(1.0)
            .h_full()
            .min_w(0.0)
            .radius(tokens::MATERIAL_TILE_RADIUS)
            .fill(fill),
        fill,
    )
    .hover(if active {
        tokens::lighten(palette.accent, 0.10)
    } else {
        palette.hover
    })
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
            .color(glyph_ink),
    )
}

/// One honest off squircle: the raised surface with a light glyph, visible but
/// disabled, and no fake state.
fn unavailable_squircle(
    state: &NotchState,
    key: &'static str,
    icon_key: &'static str,
    glyph: &'static openotch_ui::rune::Icon,
    label: &'static str,
) -> El {
    let palette = state.palette();
    lit_tile(
        el().key(key)
            .grow(1.0)
            .h_full()
            .min_w(0.0)
            .radius(tokens::MATERIAL_TILE_RADIUS)
            .fill(palette.raised),
        palette.raised,
    )
    .center()
    .on_background_press(|_s: &mut NotchState| {})
    .role("button")
    .label_static(label)
    .disabled(true)
    .child(
        icon(glyph, tokens::MATERIAL_TILE_GLYPH)
            .key(icon_key)
            .color(palette.outline_secondary),
    )
}

/// The Material power footer: one segmented tray with a light selected pill.
pub(super) fn footer(state: &NotchState) -> El {
    let palette = state.palette();
    lit_tile(
        row()
            .key("controls-powermode")
            .mx(tokens::MATERIAL_POWER_TRAY_INSET)
            .h(tokens::MATERIAL_POWER_TRAY_HEIGHT)
            .padding(tokens::MATERIAL_POWER_TRAY_PADDING)
            .gap(tokens::POWER_SEGMENT_GAP)
            .radius(tokens::MATERIAL_POWER_TRAY_RADIUS)
            .fill(palette.raised),
        palette.raised,
    )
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
    let fill = if selected {
        palette.accent
    } else {
        tokens::TRANSPARENT
    };
    let segment = el()
        .key(key)
        .grow(1.0)
        .h(tokens::MATERIAL_POWER_SEGMENT_HEIGHT)
        .px(tokens::POWER_SEGMENT_PADDING)
        .radius(tokens::MATERIAL_POWER_SEGMENT_HEIGHT / 2.0)
        .fill(fill);
    let segment = if selected {
        lit_tile(segment, fill)
    } else {
        segment
    };
    segment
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

#[cfg(test)]
mod tests {
    use super::{slab_glyph_ink, slab_value_ink};
    use crate::notch::NotchState;
    use openotch_ui::theme::Theme;

    #[test]
    fn capsule_ink_follows_the_fill_edges() {
        let state = NotchState {
            theme: Theme::Material,
            ..NotchState::default()
        };
        let dark = state.palette().on_selected;
        let light = state.palette().outline;

        assert_eq!(
            slab_value_ink(&state, 0.84),
            light,
            "the top value stays light while the fill is below it"
        );
        assert_eq!(
            slab_value_ink(&state, 0.85),
            dark,
            "the top value turns dark once the fill nearly reaches it"
        );
        assert_eq!(
            slab_glyph_ink(&state, 0.15),
            light,
            "the bottom glyph is light at a nearly empty fill"
        );
        assert_eq!(
            slab_glyph_ink(&state, 0.16),
            dark,
            "the bottom glyph turns dark once the fill covers it"
        );
        assert_eq!(
            slab_glyph_ink(&state, f32::NAN),
            light,
            "a non-finite fraction is treated as an empty capsule"
        );
    }
}
