//! The Haze Controls tab: the PixelPerch quick controls layout.
//!
//! A neutral glass band with a left column of two stacked cards - Volume (mute
//! chip, value, accent slider and the output row) and Brightness (sun chip,
//! value and accent slider) - over a battery and settings footer, beside a
//! 3 x 2 grid of quick tiles: Wi-Fi, Bluetooth and Airplane mode on the first
//! row; Accessibility, Energy saver and Live captions on the second. Wi-Fi and
//! Bluetooth are split tiles: the left half toggles the radio and the right
//! chevron opens the matching Windows settings page. Every control drives the
//! existing state and command channels; features this build cannot read stay
//! visibly disabled and say Unavailable.

use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{Color, El, Icon, Phase, col, el, icon, row, text};
use openotch_ui::slider::{SliderPill, slider_pill};
use openotch_ui::{components, haze_tokens, icons_haze, tokens as ui_tokens};

use openotch_platform::audio::AudioCommand;
use openotch_platform::brightness::BrightnessCommand;
use openotch_platform::radios::RadioCommand;

use crate::notch::NotchState;

use super::haze::bevel;

/// Width of a slider inside a left-column card: the column less its padding.
const SLIDER_WIDTH: f32 = haze_tokens::LEFT_COLUMN_WIDTH - 2.0 * haze_tokens::CARD_PADDING;
/// The existing open-settings action: route through the host's lazy opener
/// so a closed settings window is reopened safely. Headless runs have no
/// opener and stay inert.
fn open_settings(state: &mut NotchState) {
    state.open_settings();
}

/// The Controls tab: left card column and the right 3 x 2 quick tile grid.
pub(super) fn controls(state: &NotchState) -> El {
    col()
        .key("haze-controls")
        .w_full()
        .h_full()
        .gap(haze_tokens::COLUMN_GAP)
        .child(
            row()
                .w_full()
                .h_full()
                .gap(haze_tokens::COLUMN_GAP)
                .child(left_column(state))
                .child(tile_grid(state)),
        )
}

/// The left column: Volume card, Brightness card and the battery footer.
fn left_column(state: &NotchState) -> El {
    col()
        .w(haze_tokens::LEFT_COLUMN_WIDTH)
        .h_full()
        .gap(haze_tokens::CARD_STACK_GAP)
        .child(volume_card(state))
        .child(brightness_card(state))
        .child(footer(state))
}

/// One translucent glass card shell with the PixelPerch radius and hairline.
fn glass_card(key: &'static str, width: f32, height: f32) -> El {
    col()
        .key(key)
        .w(width)
        .h(height)
        .radius(haze_tokens::CARD_RADIUS)
        .clip_rounded(haze_tokens::CARD_RADIUS)
        .fill(haze_tokens::GLASS_CARD)
        .border(
            openotch_ui::tokens::CARD_BORDER_WIDTH,
            haze_tokens::HAIRLINE,
        )
}

/// The round glyph chip at the left of a card heading.
fn chip(glyph: &'static Icon, ink: Color, glyph_size: f32) -> El {
    el().size(haze_tokens::CHIP_DIAMETER, haze_tokens::CHIP_DIAMETER)
        .radius(haze_tokens::CHIP_DIAMETER / 2.0)
        .fill(haze_tokens::GLASS_CARD_STRONG)
        .center()
        .child(icon(glyph, glyph_size).color(ink))
}

/// The Volume card: mute chip, heading and value, accent slider and output row.
fn volume_card(state: &NotchState) -> El {
    let accent = state.palette().accent;
    let audio = &state.audio;
    let available = audio.available;
    let muted = available && audio.muted;
    let glyph = if !available || muted {
        &icons_haze::MUTE
    } else {
        &icons_haze::VOLUME_UP
    };
    let fraction = if available {
        f32::from(audio.volume_percent) / 100.0
    } else {
        0.0
    };
    let value = if available {
        audio.volume_label()
    } else {
        String::from("Unavailable")
    };
    let mut chip_button = el()
        .key("mute-toggle")
        .size(haze_tokens::CHIP_DIAMETER, haze_tokens::CHIP_DIAMETER)
        .radius(haze_tokens::CHIP_DIAMETER / 2.0)
        .fill(if muted {
            accent.alpha(0.28)
        } else {
            haze_tokens::GLASS_CARD_STRONG
        })
        .center()
        .role("button")
        .label_static(if !available {
            "Volume unavailable"
        } else if muted {
            "Unmute"
        } else {
            "Mute"
        })
        .checked(muted)
        .focusable(available)
        .child(icon(glyph, haze_tokens::CHIP_GLYPH).color(if muted {
            accent
        } else {
            haze_tokens::TEXT_PRIMARY
        }));
    if available {
        chip_button = chip_button
            .hover(haze_tokens::GLASS_TILE_HOVER)
            .hover_motion(motion::SNAPPY, motion::SNAPPY)
            .press_motion(motion::SNAPPY, motion::SNAPPY)
            .press_scale(openotch_ui::tokens::PRESS_SCALE)
            .on_press(|s: &mut NotchState| {
                if let Some(tx) = &s.audio_tx {
                    let _ = tx.send(AudioCommand::ToggleMute);
                }
            });
    } else {
        chip_button = chip_button.on_background_press(|_s: &mut NotchState| {});
    }
    let header = row()
        .w_full()
        .h(haze_tokens::CARD_HEADER_HEIGHT)
        .gap(haze_tokens::CARD_PADDING)
        .items_center()
        .child(chip_button)
        .child(
            text("Volume")
                .font(haze_tokens::TITLE_TEXT)
                .color(haze_tokens::TEXT_PRIMARY)
                .grow(1.0)
                .min_w(0.0),
        )
        .child(
            text(value)
                .key("audio-volume")
                .font(haze_tokens::VALUE_TEXT)
                .color(haze_tokens::TEXT_SECONDARY),
        );
    glass_card(
        "haze-volume-card",
        haze_tokens::LEFT_COLUMN_WIDTH,
        haze_tokens::VOLUME_CARD_HEIGHT,
    )
    .padding(haze_tokens::CARD_PADDING)
    .gap(haze_tokens::CARD_ROW_GAP)
    .child(header)
    .child(slider_row(
        state,
        "volume-slab",
        "volume-fill",
        fraction,
        SliderKind::Volume,
        available,
    ))
    .child(output_row(state, available))
}

/// The output-device row: speaker glyph, the device label and the selector.
fn output_row(state: &NotchState, available: bool) -> El {
    let _ = state;
    let label = if available {
        "Speakers"
    } else {
        "No output device"
    };
    let ink = if available {
        haze_tokens::TEXT_PRIMARY
    } else {
        haze_tokens::TEXT_MUTED
    };
    let mut selector = el()
        .key("volume-output-select")
        .size(
            haze_tokens::OUTPUT_ROW_HEIGHT,
            haze_tokens::OUTPUT_ROW_HEIGHT,
        )
        .radius(haze_tokens::OUTPUT_ROW_HEIGHT / 2.0)
        .fill(haze_tokens::GLASS_CARD_STRONG)
        .center()
        .role("button")
        .label_static(if available {
            "Sound output settings"
        } else {
            "Sound output unavailable"
        })
        .help(if available {
            "Open Openotch settings"
        } else {
            "Unavailable"
        })
        .focusable(available)
        .child(icon(&icons_haze::SLIDERS, 11.0).color(ink));
    if available {
        selector = selector
            .hover(haze_tokens::GLASS_TILE_HOVER)
            .hover_motion(motion::SNAPPY, motion::SNAPPY)
            .press_motion(motion::SNAPPY, motion::SNAPPY)
            .press_scale(openotch_ui::tokens::PRESS_SCALE)
            .on_press(open_settings);
    } else {
        selector = selector.on_background_press(|_s: &mut NotchState| {});
    }
    row()
        .key("volume-output")
        .w_full()
        .h(haze_tokens::OUTPUT_ROW_HEIGHT)
        .px(haze_tokens::CARD_PADDING)
        .gap(haze_tokens::CARD_PADDING)
        .radius(haze_tokens::ROW_RADIUS)
        .fill(haze_tokens::GLASS_ROW)
        .items_center()
        .role("button")
        .label_static("Output device")
        .child(icon(&icons_haze::VOLUME_UP, 12.0).color(haze_tokens::TEXT_SECONDARY))
        .child(
            text(label)
                .font(haze_tokens::CAPTION_TEXT)
                .color(haze_tokens::TEXT_SECONDARY)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(selector)
}

/// The Brightness card: sun chip, heading and value, and the accent slider.
fn brightness_card(state: &NotchState) -> El {
    let supported = state.brightness.supported;
    let percent = state.brightness.percent;
    let fraction = if supported {
        f32::from(percent.unwrap_or(0)) / 100.0
    } else {
        0.0
    };
    let value = match percent {
        Some(value) if supported => format!("{value}%"),
        _ => String::from("--"),
    };
    let header = row()
        .w_full()
        .h(haze_tokens::CARD_HEADER_HEIGHT)
        .gap(haze_tokens::CARD_PADDING)
        .items_center()
        .child(chip(
            &icons_haze::BRIGHTNESS,
            if supported {
                haze_tokens::TEXT_PRIMARY
            } else {
                haze_tokens::TEXT_MUTED
            },
            14.0,
        ))
        .child(
            text("Brightness")
                .font(haze_tokens::TITLE_TEXT)
                .color(if supported {
                    haze_tokens::TEXT_PRIMARY
                } else {
                    haze_tokens::TEXT_MUTED
                })
                .grow(1.0)
                .min_w(0.0),
        )
        .child(
            text(value)
                .key("brightness-value")
                .font(haze_tokens::VALUE_TEXT)
                .color(haze_tokens::TEXT_SECONDARY),
        );
    let body = if supported {
        slider_row(
            state,
            "brightness-slider",
            "brightness-fill",
            fraction,
            SliderKind::Brightness,
            true,
        )
    } else {
        let reason = state
            .brightness
            .reason
            .as_deref()
            .unwrap_or("Not adjustable");
        el().key("brightness-slider")
            .w(SLIDER_WIDTH)
            .h(haze_tokens::SLIDER_PILL_HEIGHT)
            .role("button")
            .label_static("Brightness unavailable")
            .disabled(true)
            .on_background_press(|_s: &mut NotchState| {})
            .child(
                text(reason.to_string())
                    .key("brightness-note")
                    .w_full()
                    .font(haze_tokens::CAPTION_TEXT)
                    .color(haze_tokens::TEXT_MUTED)
                    .truncate(),
            )
    };
    glass_card(
        "haze-brightness-card",
        haze_tokens::LEFT_COLUMN_WIDTH,
        haze_tokens::BRIGHTNESS_CARD_HEIGHT,
    )
    .padding(haze_tokens::CARD_PADDING)
    .gap(haze_tokens::CARD_ROW_GAP)
    .child(header)
    .child(body)
}

/// Which command channel a slider drives.
#[derive(Clone, Copy)]
enum SliderKind {
    Volume,
    Brightness,
}

/// One accent slider pill: the live accent fill grows from the left with a
/// glyph on the left and the value on the right; ink flips over the fill.
fn slider_row(
    state: &NotchState,
    key: &'static str,
    fill_key: &'static str,
    fraction: f32,
    kind: SliderKind,
    enabled: bool,
) -> El {
    let accent = state.palette().accent;
    let fraction = clamp_fraction(fraction);
    let left_ink = if !enabled {
        haze_tokens::TEXT_FAINT
    } else if fraction >= ui_tokens::SLIDER_INK_ON_FILL_AT {
        ui_tokens::PILL_INK
    } else {
        haze_tokens::TEXT_PRIMARY
    };
    let right_ink = if !enabled {
        haze_tokens::TEXT_FAINT
    } else if fraction >= ui_tokens::SLIDER_INK_ON_VALUE_AT {
        ui_tokens::PILL_INK
    } else {
        haze_tokens::TEXT_PRIMARY
    };
    let glyph: &'static Icon = match kind {
        SliderKind::Volume => &icons_haze::VOLUME_UP,
        SliderKind::Brightness => &icons_haze::BRIGHTNESS,
    };
    let value = match kind {
        SliderKind::Volume => format!("{}%", state.audio.volume_percent),
        SliderKind::Brightness => match state.brightness.percent {
            Some(percent) => format!("{percent}%"),
            None => String::from("--"),
        },
    };
    let content = row()
        .w_full()
        .h_full()
        .px(haze_tokens::CARD_PADDING)
        .gap(haze_tokens::CARD_PADDING)
        .items_center()
        .child(icon(glyph, 14.0).color(left_ink))
        .child(el().grow(1.0))
        .child(text(value).font(haze_tokens::VALUE_TEXT).color(right_ink));
    let pill = SliderPill::new(
        SLIDER_WIDTH,
        haze_tokens::SLIDER_PILL_HEIGHT,
        haze_tokens::TRACK,
        accent,
        fraction,
    )
    .radius(haze_tokens::SLIDER_PILL_RADIUS)
    .key(format!("{key}-track"))
    .fill_key(fill_key)
    .content(content);
    let pill = if enabled { pill } else { pill.disabled() };
    let label = match kind {
        SliderKind::Volume => "Volume",
        SliderKind::Brightness => "Brightness",
    };
    let mut slot = el()
        .key(key)
        .w(SLIDER_WIDTH)
        .h(haze_tokens::SLIDER_PILL_HEIGHT)
        .center()
        .role("slider")
        .label_static(label)
        .focusable(enabled)
        .child(slider_pill(pill));
    if enabled {
        slot = slot.on_drag(move |s: &mut NotchState, d, _tx| {
            if d.phase != Phase::Up || d.cancelled() {
                return;
            }
            let percent = percent_from_slider_x(d.x, d.w);
            match kind {
                SliderKind::Volume => {
                    if let Some(tx) = &s.audio_tx {
                        let _ = tx.send(AudioCommand::SetPercent(percent));
                    }
                }
                SliderKind::Brightness => {
                    if let Some(tx) = &s.brightness_tx {
                        let _ = tx.send(BrightnessCommand::SetPercent(percent));
                    }
                }
            }
        });
    }
    slot
}

/// The footer under the left cards: battery percentage and the settings gear.
fn footer(state: &NotchState) -> El {
    let accent = state.palette().accent;
    let snapshot = &state.system.snapshot;
    let percent = snapshot.battery_percent;
    let charging = snapshot.charging == Some(true);
    let label = percent.map_or_else(|| String::from("No battery"), |value| format!("{value}%"));
    let ink = if percent.is_some() {
        haze_tokens::TEXT_PRIMARY
    } else {
        haze_tokens::TEXT_MUTED
    };
    let battery = components::battery_icon(
        percent,
        charging,
        haze_tokens::TILE_GLYPH,
        haze_tokens::TILE_GLYPH,
        ink,
        if charging { accent } else { ink },
        openotch_ui::tokens::PILL_INK,
    );
    row()
        .key("haze-controls-footer")
        .w_full()
        .h(haze_tokens::FOOTER_HEIGHT)
        .items_center()
        .justify_between()
        .child(
            row()
                .key("qs-battery")
                .gap(haze_tokens::CARD_PADDING)
                .items_center()
                .role("group")
                .label(state.system.battery_label())
                .child(battery)
                .child(
                    text(label)
                        .key("qs-battery-value")
                        .font(haze_tokens::VALUE_TEXT)
                        .color(ink),
                ),
        )
        .child(
            el().key("haze-controls-gear")
                .size(haze_tokens::FOOTER_HEIGHT, haze_tokens::FOOTER_HEIGHT)
                .radius(haze_tokens::FOOTER_HEIGHT / 2.0)
                .center()
                .role("button")
                .label_static("Settings")
                .help("Open settings")
                .focusable(true)
                .hover(haze_tokens::GLASS_TILE_HOVER)
                .hover_motion(motion::SNAPPY, motion::SNAPPY)
                .press_motion(motion::SNAPPY, motion::SNAPPY)
                .press_scale(openotch_ui::tokens::PRESS_SCALE)
                .on_press(open_settings)
                .child(icon(&icons_haze::GEAR, 14.0).color(haze_tokens::TEXT_SECONDARY)),
        )
}

/// The right column: two rows of three tiles, each with its label underneath.
fn tile_grid(state: &NotchState) -> El {
    col()
        .key("haze-quick-grid")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .justify_center()
        .gap(haze_tokens::TILE_ROW_GAP)
        .child(
            row()
                .w_full()
                .gap(haze_tokens::TILE_GAP)
                .items_start()
                .child(radio_tile(
                    state,
                    "qs-wifi",
                    true,
                    &icons_haze::WIFI,
                    "Wi-Fi",
                ))
                .child(radio_tile(
                    state,
                    "qs-bluetooth",
                    false,
                    &icons_haze::BLUETOOTH,
                    "Bluetooth",
                ))
                .child(airplane_tile(state)),
        )
        .child(
            row()
                .w_full()
                .gap(haze_tokens::TILE_GAP)
                .items_start()
                .child(accessibility_tile(state))
                .child(unavailable_tile(
                    "qs-energy",
                    &openotch_ui::icons::POWER,
                    "Energy saver",
                ))
                .child(unavailable_tile(
                    "qs-captions",
                    &openotch_ui::icons::TASK_VIEW,
                    "Live captions",
                )),
        )
}

/// One tile column: the button above its centred label.
fn tile_column(button: El, label: &'static str, label_ink: Color) -> El {
    col()
        .grow(1.0)
        .min_w(0.0)
        .gap(haze_tokens::TILE_LABEL_GAP)
        .items_center()
        .child(button)
        .child(
            text(label)
                .font(haze_tokens::LABEL_TEXT)
                .color(label_ink)
                .truncate(),
        )
}

/// One split radio tile: the left half toggles, the chevron opens settings.
fn radio_tile(
    state: &NotchState,
    key: &'static str,
    wifi: bool,
    glyph: &'static Icon,
    label: &'static str,
) -> El {
    let accent = state.palette().accent;
    let radio_state = if wifi {
        state.radios.wifi
    } else {
        state.radios.bluetooth
    };
    let chevron_key = if wifi {
        "qs-wifi-chevron"
    } else {
        "qs-bluetooth-chevron"
    };
    let settings_label = "Open settings";
    let Some(on) = radio_state else {
        return tile_column(
            disabled_button(
                key,
                glyph,
                haze_tokens::TILE_GLYPH,
                format!("{label}: unavailable"),
            ),
            label,
            haze_tokens::TEXT_FAINT,
        );
    };
    let fill = if on { accent } else { haze_tokens::GLASS_TILE };
    let ink = if on {
        openotch_ui::tokens::PILL_INK
    } else {
        haze_tokens::TEXT_PRIMARY
    };
    let toggle = el()
        .key(key)
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .center()
        .role("button")
        .label_static(if on {
            if wifi { "Wi-Fi on" } else { "Bluetooth on" }
        } else if wifi {
            "Wi-Fi off"
        } else {
            "Bluetooth off"
        })
        .checked(on)
        .focusable(true)
        .hover(if on {
            haze_tokens::accent_hover(accent)
        } else {
            haze_tokens::GLASS_TILE_HOVER
        })
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(openotch_ui::tokens::PRESS_SCALE)
        .on_press(move |s: &mut NotchState| {
            if let Some(tx) = &s.radios_tx {
                let _ = tx.send(RadioCommand::Set { wifi, on: !on });
            }
        })
        .child(icon(glyph, haze_tokens::TILE_GLYPH).color(ink));
    let chevron = el()
        .key(chevron_key)
        .w(28.0)
        .h_full()
        .center()
        .role("button")
        .label_static(settings_label)
        .help(settings_label)
        .focusable(true)
        .hover(if on {
            haze_tokens::accent_hover(accent)
        } else {
            haze_tokens::GLASS_TILE_HOVER
        })
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(openotch_ui::tokens::PRESS_SCALE)
        .on_press(open_settings)
        .child(icon(&openotch_ui::icons::CHEVRON_RIGHT, 14.0).color(ink));
    let split = row()
        .key(format!("{key}-tile"))
        .w_full()
        .h(haze_tokens::TILE_HEIGHT)
        .radius(haze_tokens::TILE_RADIUS)
        .clip_rounded(haze_tokens::TILE_RADIUS)
        .fill(fill)
        .items_center()
        .role("group")
        .label_static(label)
        .child(toggle)
        .child(
            el().w(1.0)
                .h(haze_tokens::TILE_HEIGHT - 20.0)
                .fill(ink.alpha(0.35)),
        )
        .child(chevron);
    tile_column(split, label, haze_tokens::TEXT_PRIMARY)
}

/// The Airplane mode tile: sets the known Wi-Fi and Bluetooth radios, or stays
/// visibly disabled when neither radio can be read.
fn airplane_tile(state: &NotchState) -> El {
    let accent = state.palette().accent;
    let wifi = state.radios.wifi;
    let bluetooth = state.radios.bluetooth;
    let available = wifi.is_some() || bluetooth.is_some();
    if !available {
        return tile_column(
            disabled_button(
                "qs-airplane",
                &openotch_ui::icons::AIRPLANE,
                haze_tokens::TILE_GLYPH,
                String::from("Airplane mode: unavailable"),
            ),
            "Airplane mode",
            haze_tokens::TEXT_FAINT,
        );
    }
    let on = wifi != Some(true) && bluetooth != Some(true);
    let fill = if on { accent } else { haze_tokens::GLASS_TILE };
    let ink = if on {
        openotch_ui::tokens::PILL_INK
    } else {
        haze_tokens::TEXT_PRIMARY
    };
    let target = !on;
    let button = el()
        .key("qs-airplane")
        .w_full()
        .h(haze_tokens::TILE_HEIGHT)
        .radius(haze_tokens::TILE_RADIUS)
        .clip_rounded(haze_tokens::TILE_RADIUS)
        .fill(fill)
        .center()
        .role("button")
        .label_static(if on {
            "Airplane mode on: turn Wi-Fi and Bluetooth on"
        } else {
            "Airplane mode off: turn Wi-Fi and Bluetooth off"
        })
        .checked(on)
        .focusable(true)
        .hover(if on {
            haze_tokens::accent_hover(accent)
        } else {
            haze_tokens::GLASS_TILE_HOVER
        })
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(openotch_ui::tokens::PRESS_SCALE)
        .on_press(move |s: &mut NotchState| {
            if let Some(tx) = &s.radios_tx {
                if s.radios.wifi.is_some() {
                    let _ = tx.send(RadioCommand::Set {
                        wifi: true,
                        on: target,
                    });
                }
                if s.radios.bluetooth.is_some() {
                    let _ = tx.send(RadioCommand::Set {
                        wifi: false,
                        on: target,
                    });
                }
            }
        })
        .child(icon(&openotch_ui::icons::AIRPLANE, haze_tokens::TILE_GLYPH).color(ink));
    tile_column(button, "Airplane mode", haze_tokens::TEXT_PRIMARY)
}

/// The Accessibility tile: opens the Windows Accessibility settings page.
fn accessibility_tile(_state: &NotchState) -> El {
    let button = el()
        .key("qs-accessibility")
        .w_full()
        .h(haze_tokens::TILE_HEIGHT)
        .radius(haze_tokens::TILE_RADIUS)
        .clip_rounded(haze_tokens::TILE_RADIUS)
        .fill(haze_tokens::GLASS_TILE)
        .center()
        .role("button")
        .label_static("Accessibility")
        .help("Open settings")
        .focusable(true)
        .hover(haze_tokens::GLASS_TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(openotch_ui::tokens::PRESS_SCALE)
        .on_press(open_settings)
        .child(
            row()
                .gap(haze_tokens::CARD_ROW_GAP)
                .items_center()
                .child(
                    icon(&openotch_ui::icons::ACCESSIBILITY, haze_tokens::TILE_GLYPH)
                        .color(haze_tokens::TEXT_PRIMARY),
                )
                .child(
                    icon(&openotch_ui::icons::CHEVRON_RIGHT, 12.0)
                        .color(haze_tokens::TEXT_SECONDARY),
                ),
        );
    tile_column(button, "Accessibility", haze_tokens::TEXT_PRIMARY)
}

/// One honest disabled tile for a feature this build has no port for.
fn unavailable_tile(key: &'static str, glyph: &'static Icon, label: &'static str) -> El {
    tile_column(
        disabled_button(
            key,
            glyph,
            haze_tokens::TILE_GLYPH,
            format!("{label}: unavailable"),
        ),
        label,
        haze_tokens::TEXT_FAINT,
    )
}

/// The disabled glass tile: no press, no focus and an Unavailable tooltip.
fn disabled_button(key: &'static str, glyph: &'static Icon, size: f32, label: String) -> El {
    bevel(
        el().key(key)
            .w_full()
            .h(haze_tokens::TILE_HEIGHT)
            .radius(haze_tokens::TILE_RADIUS)
            .clip_rounded(haze_tokens::TILE_RADIUS)
            .fill(haze_tokens::GLASS_TILE)
            .border(openotch_ui::tokens::CARD_BORDER_WIDTH, haze_tokens::HAIRLINE),
        haze_tokens::GLASS_TILE,
    )
    .center()
    // Consume the press so a disabled tile never bubbles to the notch pin.
    .on_background_press(|_s: &mut NotchState| {})
    .role("button")
    .label(label)
    .help("Unavailable")
    .disabled(true)
    .child(icon(glyph, size).color(haze_tokens::TEXT_FAINT))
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
    use super::percent_from_slider_x;
    use crate::notch::{NotchState, PanelTab, Visibility};
    use openotch_ui::rune::{Env, Runtime};
    use openotch_ui::theme::Theme;
    use openotch_ui::{haze_tokens, tokens};

    #[test]
    fn the_horizontal_slider_maps_left_to_right() {
        assert_eq!(percent_from_slider_x(0.0, 180.0), 0);
        assert_eq!(percent_from_slider_x(180.0, 180.0), 100);
        assert_eq!(percent_from_slider_x(90.0, 180.0), 50);
        assert_eq!(percent_from_slider_x(-5.0, 180.0), 0);
        assert_eq!(percent_from_slider_x(200.0, 180.0), 100);
        assert_eq!(percent_from_slider_x(10.0, 0.0), 0);
    }

    #[test]
    fn the_slider_fill_tracks_the_reported_fraction() {
        let state = NotchState {
            visibility: Visibility::Open,
            theme: Theme::Haze,
            panel: PanelTab::Controls,
            brightness: openotch_platform::brightness::BrightnessSnapshot {
                percent: Some(75),
                supported: true,
                reason: None,
            },
            ..NotchState::default()
        };
        let mut rt = Runtime::new(
            state,
            crate::notch::view,
            (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        let elements = rt.elements();
        let accent = NotchState {
            theme: Theme::Haze,
            ..NotchState::default()
        }
        .palette()
        .accent;
        let find = |key: &str| {
            elements
                .iter()
                .find(|element| element.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("missing {key}"))
        };
        let track = find("brightness-slider-track");
        let fill = find("brightness-fill");
        assert_eq!(track.fill, haze_tokens::TRACK);
        assert_eq!(fill.fill, accent);
        let expected = (0.75 * track.rect[2]).max(haze_tokens::SLIDER_PILL_HEIGHT);
        assert!(
            (fill.rect[2] - expected).abs() < 0.6,
            "fill width {}",
            fill.rect[2]
        );
        assert_eq!(
            (track.rect[3], track.radius),
            (
                haze_tokens::SLIDER_PILL_HEIGHT,
                haze_tokens::SLIDER_PILL_RADIUS
            )
        );
        assert!(
            elements
                .iter()
                .all(|element| element.key.as_deref() != Some("brightness-thumb")),
            "the pill fill replaced the thumb"
        );
    }

    #[test]
    fn the_output_selector_routes_through_the_host_settings_opener_safely() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};

        use crate::audio::AudioState;

        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let audio = AudioState {
            volume_percent: 60,
            muted: false,
            available: true,
            has_sample: true,
        };
        // Headless: no opener and no window handle. The press is inert and
        // must never panic on the missing settings window.
        let inert = NotchState {
            visibility: Visibility::Open,
            theme: Theme::Haze,
            panel: PanelTab::Controls,
            audio,
            ..NotchState::default()
        };
        let mut rt = Runtime::new(inert, crate::notch::view, viewport, Env::new(true, 1.0));
        rt.frame(0.0);
        let selector = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("volume-output-select"))
            .expect("the Speakers selector lays out");
        let (x, y) = (
            selector.rect[0] + selector.rect[2] / 2.0,
            selector.rect[1] + selector.rect[3] / 2.0,
        );
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(
            rt.find("volume-output-select").is_some(),
            "the headless press leaves the row mounted"
        );

        // Live host: the press asks the installed lazy opener to show the
        // settings window instead of touching a raw handle.
        let opened = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&opened);
        let live = NotchState {
            visibility: Visibility::Open,
            theme: Theme::Haze,
            panel: PanelTab::Controls,
            audio,
            settings_open: Some(Arc::new(move || {
                flag.store(true, Ordering::SeqCst);
            })),
            ..NotchState::default()
        };
        let mut rt = Runtime::new(live, crate::notch::view, viewport, Env::new(true, 1.0));
        rt.frame(0.0);
        let selector = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("volume-output-select"))
            .expect("the Speakers selector lays out");
        let (x, y) = (
            selector.rect[0] + selector.rect[2] / 2.0,
            selector.rect[1] + selector.rect[3] / 2.0,
        );
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(
            opened.load(Ordering::SeqCst),
            "the Speakers selector requests the host settings opener"
        );
    }
}
