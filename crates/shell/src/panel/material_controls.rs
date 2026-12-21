//! The Material Controls body: two flat slider rails, two dark radio pills
//! with a 44 pt primary icon circle, four tonal tiles and the fixed-primary
//! footer.
//!
//! The measured Material anatomy keeps the surfaces flat: no gradient, crown
//! light or inner shadow. A radio pill stays a dark container and only its
//! 44 pt icon circle fills with primary when the radio is on, so the control
//! never becomes one bright block. Tiles are primary with on-primary ink when
//! active; the rail selection is inverse surface and the footer selection is
//! primary fixed. Missing ports stay visibly disabled with an honest label.

use openotch_ui::rune::{Color, El, Icon, Phase, col, el, icon, row, text};
use openotch_ui::{components, icons_material, tokens};

use openotch_platform::audio::AudioCommand;
use openotch_platform::brightness::BrightnessCommand;
use openotch_platform::radios::RadioCommand;

use crate::notch::NotchState;

use super::controls::{percent_from_slider, radio_label};
use super::{slider_glyph, slider_value};

/// The Material Controls body: a fixed slider-rail pair on the left and the
/// growing pill/tile column on the right.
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

/// The two tall slider rails share one fixed left column.
fn tall_slabs(state: &NotchState) -> El {
    row()
        .w(tokens::MATERIAL_SLAB_WIDTH * 2.0 + tokens::MATERIAL_SLAB_GAP)
        .h_full()
        .min_w(0.0)
        .gap(tokens::MATERIAL_SLAB_GAP)
        .child(brightness_slab(state))
        .child(volume_slab(state))
}

/// One flat tall Material slider: a dark tonal track with a primary fill from
/// the bottom, the value near the top and the glyph inside the bottom.
///
/// The hover, press/drag and focus layers are the measured 8/16/10 percent
/// on-surface washes, not a second fill colour.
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
    el().w(tokens::MATERIAL_SLAB_WIDTH)
        .h_full()
        .min_w(0.0)
        .radius(tokens::MATERIAL_TALL_SLAB_RADIUS)
        .fill(track)
        .clip_rounded(tokens::MATERIAL_TALL_SLAB_RADIUS)
        .hover(palette.outline.alpha(tokens::MATERIAL_STATE_HOVER))
        .press(palette.outline.alpha(tokens::MATERIAL_STATE_DRAGGED))
        .focus_fill(palette.outline.alpha(tokens::MATERIAL_STATE_FOCUS))
        .hover_motion(tokens::M3E_EFFECTS_FAST, tokens::M3E_EFFECTS_FAST)
        .press_motion(tokens::M3E_SPATIAL_FAST, tokens::M3E_EFFECTS_FAST)
        .child(fill)
}

/// The ink for the slider's top value at this fill fraction.
///
/// The value sits near the top, so it stays light ink over the dark track until
/// the primary fill nearly reaches it, then flips to on-primary dark ink.
fn slab_value_ink(state: &NotchState, fraction: f32) -> Color {
    let palette = state.palette();
    if fraction.is_finite() && fraction >= tokens::MATERIAL_SLAB_VALUE_INK_FRACTION {
        palette.on_selected
    } else {
        palette.outline
    }
}

/// The ink for the slider's bottom glyph at this fill fraction.
///
/// The glyph sits near the bottom, so a small fill already covers it and it
/// flips to on-primary dark ink early; an empty rail keeps light ink.
fn slab_glyph_ink(state: &NotchState, fraction: f32) -> Color {
    let palette = state.palette();
    if fraction.is_finite() && fraction > tokens::MATERIAL_SLAB_GLYPH_INK_FRACTION {
        palette.on_selected
    } else {
        palette.outline
    }
}

/// The brightness rail, bound to the real DDC/CI percentage.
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
                    tokens::MATERIAL_QS_VALUE_TEXT,
                    slab_value_ink(state, fraction),
                ))
                .child(slider_glyph(
                    &icons_material::SUN,
                    tokens::CONTROL_SLAB_GLYPH,
                    slab_glyph_ink(state, fraction),
                )),
        )
}

/// The volume rail, bound to the real 0-100% master volume.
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
                    tokens::MATERIAL_QS_VALUE_TEXT,
                    slab_value_ink(state, fraction),
                ))
                .child(slider_glyph(
                    glyph,
                    tokens::CONTROL_SLAB_GLYPH,
                    slab_glyph_ink(state, fraction),
                )),
        )
}

/// An honest unavailable rail: no fill, a faint glyph and the reason line.
fn unavailable_slab(
    state: &NotchState,
    key: &'static str,
    note_key: &'static str,
    glyph: &'static Icon,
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
                .font(tokens::MATERIAL_QS_STATE_TEXT)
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
            &icons_material::WIFI_FILLED,
            "Wi-Fi",
            true,
        ))
        .child(radio_pill(
            state,
            "qs-bluetooth",
            "controls-bluetooth",
            &icons_material::BLUETOOTH,
            &icons_material::BLUETOOTH_FILLED,
            "Bluetooth",
            false,
        ))
}

/// One wide pill: a dark tonal container whose 44 pt icon circle is primary
/// only when the radio is on. The pill fill itself never becomes the accent.
fn radio_pill(
    state: &NotchState,
    key: &'static str,
    icon_key: &'static str,
    outline: &'static Icon,
    filled: &'static Icon,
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
        return unavailable_pill(state, key, icon_key, outline, label);
    };
    let (circle_fill, circle_ink, glyph) = if on {
        (palette.accent, palette.on_selected, filled)
    } else {
        (
            tokens::MATERIAL_CONTAINER_LOW,
            tokens::MATERIAL_ON_SURFACE_VARIANT,
            outline,
        )
    };
    el().key(key)
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .radius(tokens::MATERIAL_PILL_HEIGHT / 2.0)
        .fill(palette.raised)
        .hover(palette.outline.alpha(tokens::MATERIAL_STATE_HOVER))
        .press(palette.outline.alpha(tokens::MATERIAL_STATE_PRESSED))
        .focus_fill(palette.outline.alpha(tokens::MATERIAL_STATE_FOCUS))
        .hover_motion(tokens::M3E_EFFECTS_FAST, tokens::M3E_EFFECTS_FAST)
        .role("button")
        .label_static(radio_label(wifi, on))
        .focusable(true)
        .on_press(move |s: &mut NotchState| {
            if let Some(tx) = &s.radios_tx {
                let _ = tx.send(RadioCommand::Set { wifi, on: !on });
            }
        })
        .press_motion(tokens::M3E_SPATIAL_FAST, tokens::M3E_EFFECTS_FAST)
        .press_scale(tokens::PRESS_SCALE)
        .child(
            row()
                .w_full()
                .h_full()
                .px(tokens::MATERIAL_PILL_PADDING)
                .gap(tokens::MATERIAL_PILL_CONTENT_GAP)
                .items_center()
                .child(
                    el().key(icon_key)
                        .size(tokens::MATERIAL_ICON_CIRCLE, tokens::MATERIAL_ICON_CIRCLE)
                        .radius(tokens::MATERIAL_ICON_CIRCLE_RADIUS)
                        .fill(circle_fill)
                        .center()
                        .child(icon(glyph, tokens::MATERIAL_QS_GLYPH).color(circle_ink)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(tokens::CONTROL_TILE_ICON_GAP)
                        .child(
                            text(label)
                                .font(tokens::MATERIAL_QS_LABEL_TEXT)
                                .color(palette.outline)
                                .truncate(),
                        )
                        .child(
                            text(if on { "On" } else { "Off" })
                                .font(tokens::MATERIAL_QS_STATE_TEXT)
                                .color(tokens::MATERIAL_ON_SURFACE_VARIANT),
                        ),
                ),
        )
}

/// One honest unavailable pill: no press, a faint circle and a faint reason.
fn unavailable_pill(
    state: &NotchState,
    key: &'static str,
    icon_key: &'static str,
    glyph: &'static Icon,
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
                .gap(tokens::MATERIAL_PILL_CONTENT_GAP)
                .items_center()
                .child(
                    el().key(icon_key)
                        .size(tokens::MATERIAL_ICON_CIRCLE, tokens::MATERIAL_ICON_CIRCLE)
                        .radius(tokens::MATERIAL_ICON_CIRCLE_RADIUS)
                        .fill(tokens::MATERIAL_CONTAINER_LOW)
                        .center()
                        .child(icon(glyph, tokens::MATERIAL_QS_GLYPH).color(palette.outline_faint)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(tokens::CONTROL_TILE_ICON_GAP)
                        .child(
                            text(label)
                                .font(tokens::MATERIAL_QS_LABEL_TEXT)
                                .color(palette.outline_faint)
                                .truncate(),
                        )
                        .child(
                            text("Unavailable")
                                .font(tokens::MATERIAL_QS_STATE_TEXT)
                                .color(palette.outline_faint),
                        ),
                ),
        )
}

/// The four equal tonal tiles: Night light, Focus, Mute and Battery.
///
/// An active tile is primary with on-primary ink; an off, muted or unavailable
/// tile keeps the dark raised surface with readable on-surface-variant ink.
fn squircle_tiles(state: &NotchState) -> El {
    let palette = state.palette();
    let snapshot = &state.system.snapshot;
    let mute_active = state.audio.available && !state.audio.muted;
    let mute_glyph = if state.audio.muted {
        &icons_material::VOLUME_UP
    } else {
        &icons_material::MUTE_FILLED
    };
    let mute_ink = if mute_active {
        palette.on_selected
    } else {
        tokens::MATERIAL_ON_SURFACE_VARIANT
    };
    let battery_glyph = components::battery_icon(
        snapshot.battery_percent,
        snapshot.charging == Some(true),
        tokens::MATERIAL_QS_GLYPH,
        tokens::MATERIAL_QS_GLYPH,
        palette.on_selected,
        palette.on_selected,
        palette.accent,
    );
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
            icon(mute_glyph, tokens::MATERIAL_QS_GLYPH).color(mute_ink),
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
            battery_glyph,
            "Battery",
            false,
            true,
            |_s: &mut NotchState| {},
        ))
}

/// One tonal tile: primary with on-primary ink when active, a dark raised
/// container with on-surface-variant ink when off.
#[expect(
    clippy::too_many_arguments,
    reason = "a declarative view helper: each argument is one visual field"
)]
fn squircle_tile(
    state: &NotchState,
    key: &'static str,
    icon_key: &'static str,
    glyph: El,
    label: &'static str,
    focusable: bool,
    active: bool,
    press: impl Fn(&mut NotchState) + 'static,
) -> El {
    let palette = state.palette();
    let (fill, wash) = if active {
        (palette.accent, palette.on_selected)
    } else {
        (palette.raised, palette.outline)
    };
    el().key(key)
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .radius(tokens::MATERIAL_TILE_RADIUS)
        .fill(fill)
        .hover(wash.alpha(tokens::MATERIAL_STATE_HOVER))
        .press(wash.alpha(tokens::MATERIAL_STATE_PRESSED))
        .focus_fill(wash.alpha(tokens::MATERIAL_STATE_FOCUS))
        .hover_motion(tokens::M3E_EFFECTS_FAST, tokens::M3E_EFFECTS_FAST)
        .center()
        .role("button")
        .label_static(label)
        .focusable(focusable)
        .on_press(move |s: &mut NotchState| press(s))
        .press_motion(tokens::M3E_SPATIAL_FAST, tokens::M3E_EFFECTS_FAST)
        .press_scale(tokens::PRESS_SCALE)
        .child(glyph.key(icon_key))
}

/// One honest off tile: the dark raised surface with a readable glyph, visible
/// but disabled, and no fake state.
fn unavailable_squircle(
    state: &NotchState,
    key: &'static str,
    icon_key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
) -> El {
    let palette = state.palette();
    el().key(key)
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .radius(tokens::MATERIAL_TILE_RADIUS)
        .fill(palette.raised)
        .center()
        .on_background_press(|_s: &mut NotchState| {})
        .role("button")
        .label_static(label)
        .disabled(true)
        .child(
            icon(glyph, tokens::MATERIAL_QS_GLYPH)
                .key(icon_key)
                .color(tokens::MATERIAL_ON_SURFACE_VARIANT),
        )
}

/// The Material power footer: a 44 pt dark tray whose selected segment is the
/// fixed primary chip with on-primary ink.
pub(super) fn footer(state: &NotchState) -> El {
    let palette = state.palette();
    el().key("controls-powermode")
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

/// One power segment: the selected chip is primary fixed with on-primary ink;
/// every segment stays disabled because no power-mode port exists.
fn power_segment(state: &NotchState, key: &'static str, label: &'static str, selected: bool) -> El {
    let palette = state.palette();
    let fill = if selected {
        tokens::MATERIAL_QS_FOOTER_SELECTED
    } else {
        palette.raised
    };
    let ink = if selected {
        tokens::MATERIAL_ON_PRIMARY
    } else {
        tokens::MATERIAL_ON_SURFACE_VARIANT
    };
    el().key(key)
        .grow(1.0)
        .h(tokens::MATERIAL_POWER_SEGMENT_HEIGHT)
        .px(tokens::POWER_SEGMENT_PADDING)
        .radius(tokens::MATERIAL_POWER_SEGMENT_HEIGHT / 2.0)
        .fill(fill)
        .center()
        .role("button")
        .label_static(label)
        .checked(selected)
        .disabled(true)
        .child(text(label).font(tokens::MATERIAL_QS_VALUE_TEXT).color(ink))
}

#[cfg(test)]
mod tests {
    use super::{slab_glyph_ink, slab_value_ink};
    use crate::notch::{NotchState, PanelTab, Visibility, view};
    use openotch_ui::rune::{Env, Runtime};
    use openotch_ui::theme::Theme;
    use openotch_ui::tokens;

    fn material_state() -> NotchState {
        NotchState {
            theme: Theme::Material,
            visibility: Visibility::Open,
            panel: PanelTab::Controls,
            ..NotchState::default()
        }
    }

    fn render(state: NotchState) -> Runtime<NotchState> {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
        rt.frame(0.0);
        rt
    }

    fn element(rt: &Runtime<NotchState>, key: &str) -> openotch_ui::rune::ElementInfo {
        rt.elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing {key}"))
    }

    #[test]
    fn capsule_ink_follows_the_fill_edges() {
        let state = material_state();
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
            "a non-finite fraction is treated as an empty rail"
        );
    }

    #[test]
    fn the_icon_circle_is_primary_without_filling_the_pill() {
        let mut state = material_state();
        state.radios.wifi = Some(true);
        state.radios.bluetooth = Some(false);
        let palette = state.palette();
        let rt = render(state);

        let wifi = element(&rt, "qs-wifi");
        let bluetooth = element(&rt, "qs-bluetooth");
        assert_eq!(
            wifi.fill, palette.raised,
            "the on pill stays the dark container"
        );
        assert_eq!(
            bluetooth.fill, palette.raised,
            "the off pill stays the dark container"
        );
        assert_ne!(wifi.fill, palette.accent, "the pill is never accent-filled");

        let wifi_circle = element(&rt, "controls-wifi");
        assert_eq!(
            wifi_circle.fill, palette.accent,
            "the on circle is the measured primary"
        );
        assert!(
            (wifi_circle.rect[2] - tokens::MATERIAL_ICON_CIRCLE).abs() < 0.1
                && (wifi_circle.rect[3] - tokens::MATERIAL_ICON_CIRCLE).abs() < 0.1,
            "the circle is 44 x 44 pt, got {:?}",
            wifi_circle.rect
        );
        let bluetooth_circle = element(&rt, "controls-bluetooth");
        assert_eq!(
            bluetooth_circle.fill,
            tokens::MATERIAL_CONTAINER_LOW,
            "the off circle is the low container, not the accent"
        );
    }

    #[test]
    fn active_tiles_are_primary_and_the_footer_is_fixed_primary() {
        let mut state = material_state();
        state.audio.volume_percent = 52;
        state.audio.available = true;
        state.audio.has_sample = true;
        state.audio.muted = false;
        let palette = state.palette();
        let rt = render(state);

        let mute = element(&rt, "mute-toggle");
        assert_eq!(mute.fill, palette.accent, "the active tile is primary");
        let mute_glyph = element(&rt, "qs-mute");
        assert!(
            (mute_glyph.rect[2] - tokens::MATERIAL_QS_GLYPH).abs() < 0.1
                && (mute_glyph.rect[3] - tokens::MATERIAL_QS_GLYPH).abs() < 0.1,
            "the active glyph is 24 pt, got {:?}",
            mute_glyph.rect
        );

        let footer = element(&rt, "controls-powermode");
        assert!(
            (footer.rect[3] - 44.0).abs() < 0.1,
            "the footer is 44 pt high, got {}",
            footer.rect[3]
        );
        let selected = element(&rt, "qs-power-balanced");
        assert_eq!(
            selected.fill,
            tokens::MATERIAL_QS_FOOTER_SELECTED,
            "the selected footer chip is fixed primary"
        );
    }

    #[test]
    fn the_pill_label_uses_the_14_on_20_scale() {
        let mut state = material_state();
        state.radios.wifi = Some(true);
        let rt = render(state);
        let label = rt
            .elements()
            .into_iter()
            .find(|element| element.text.as_deref() == Some("Wi-Fi"))
            .expect("the Wi-Fi label mounts");
        let style = label.text_style.expect("the label resolves its type");
        assert_eq!(style.size, 14.0);
        assert_eq!(style.line_height, 20.0);
    }

    #[test]
    fn off_state_and_footer_ink_meet_the_contrast_floor() {
        let ratio = |a: openotch_ui::rune::Color, b: openotch_ui::rune::Color| {
            let (hi, lo) = if a.luminance() >= b.luminance() {
                (a.luminance(), b.luminance())
            } else {
                (b.luminance(), a.luminance())
            };
            (hi + 0.05) / (lo + 0.05)
        };
        assert!(
            ratio(
                tokens::MATERIAL_ON_SURFACE_VARIANT,
                tokens::MATERIAL_CONTAINER
            ) >= 4.5
        );
        assert!(
            ratio(
                tokens::MATERIAL_ON_PRIMARY,
                tokens::MATERIAL_QS_FOOTER_SELECTED
            ) >= 4.5
        );
    }
}
