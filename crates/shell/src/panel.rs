//! The open panel interior.
//!
//! One black object with a top icon rail and a single raised content card. Each
//! tab owns only its content; the card, chips, pills and progress bar are the
//! shared surfaces in `openotch_ui::components`. The view is pure: it reads
//! [`NotchState`] and returns an element tree.

use std::time::Duration;

use openotch_platform::audio::AudioCommand;
use openotch_platform::media::MediaCommand;
use openotch_ui::rune::tok::{motion, type_};
use openotch_ui::rune::{Color, El, Icon, Orientation, col, el, icon, row, text};
use openotch_ui::{components, icons, tokens};

use crate::calculator;
use crate::notch::{NotchState, PanelTab};

/// Maximum clipboard rows shown in the panel. Three 32 pt rows, the chip header
/// and the separator stay inside the 160 pt card content height.
const CLIPBOARD_ROWS: usize = 3;

/// Build the open panel's content: the icon rail and one raised card.
pub(crate) fn view(state: &NotchState) -> El {
    let fill = state.surface.raised();
    let card = components::card(fill).key("panel-card");
    // The five calculator key rows need the full card height, so that card alone
    // trims its vertical padding. Every other tab keeps the 12 pt card inset.
    let card = if state.panel == PanelTab::Calculator {
        card.py(tokens::CARD_PADDING_TIGHT)
    } else {
        card
    };
    let content = match state.panel {
        PanelTab::Timer => timer_panel(state),
        PanelTab::Clipboard => clipboard_panel(state),
        PanelTab::Media => media_panel(state),
        PanelTab::System => system_panel(state),
        PanelTab::Controls => controls_panel(state),
        PanelTab::Calculator => calculator::view::<NotchState>(&state.calculator, state.accent),
    };
    col()
        .w_full()
        .h_full()
        .padding(tokens::PANEL_PADDING)
        .gap(tokens::PANEL_GAP)
        .child(tab_rail(state))
        .child(card.child(content))
}

/// The top icon rail: six transparent tab targets spread across the card's full
/// width, a selected dot and the live Settings entry point on the right.
fn tab_rail(state: &NotchState) -> El {
    let mut tabs = row()
        .w_full()
        .min_h(tokens::TAB_BUTTON_HEIGHT)
        .items_center()
        .justify_between()
        .role("tablist")
        .label_static("Panel")
        .orientation(Orientation::Horizontal)
        .child(tab_button(
            "tab-timer",
            &icons::TIMER,
            "Timer",
            PanelTab::Timer,
            state.panel == PanelTab::Timer,
        ))
        .child(tab_button(
            "tab-clipboard",
            &icons::CLIPBOARD,
            "Clipboard",
            PanelTab::Clipboard,
            state.panel == PanelTab::Clipboard,
        ))
        .child(tab_button(
            "tab-media",
            &icons::MUSIC,
            "Media",
            PanelTab::Media,
            state.panel == PanelTab::Media,
        ))
        .child(tab_button(
            "tab-system",
            &icons::ACTIVITY,
            "System",
            PanelTab::System,
            state.panel == PanelTab::System,
        ))
        .child(tab_button(
            "tab-controls",
            &icons::SLIDERS,
            "Controls",
            PanelTab::Controls,
            state.panel == PanelTab::Controls,
        ))
        .child(tab_button(
            "tab-calculator",
            &icons::CALCULATOR,
            "Calculator",
            PanelTab::Calculator,
            state.panel == PanelTab::Calculator,
        ));
    // The live-only Settings pill joins the same evenly spaced row. Headless
    // runs leave it out entirely, so the six tabs reach both card edges.
    if state.settings_window.is_some() {
        tabs = tabs.child(open_settings_button());
    }
    tabs
}

/// One icon-only tab. No filled pill: selected is bright with a 3 pt dot, idle
/// is 55% grey, and the dot fades with `motion::SNAPPY` when the tab changes.
///
/// The dot is out of flow, so the icon stays centred whether the dot is shown
/// or invisible and never shifts up to make room for it.
fn tab_button(
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
    tab: PanelTab,
    selected: bool,
) -> El {
    let color = if selected {
        tokens::TEXT_PRIMARY
    } else {
        tokens::RAIL_IDLE
    };
    let dot_x = (tokens::TAB_BUTTON_WIDTH - tokens::TAB_DOT_SIZE) / 2.0;
    let dot_y = tokens::TAB_BUTTON_HEIGHT - tokens::TAB_DOT_SIZE - tokens::TAB_DOT_BOTTOM;
    el().key(key)
        .size(tokens::TAB_BUTTON_WIDTH, tokens::TAB_BUTTON_HEIGHT)
        .radius(tokens::CONTROL_RADIUS)
        .hover(tokens::RAIL_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
        .role("tab")
        .label_static(label)
        .checked(selected)
        .focusable(true)
        .on_press(move |s: &mut NotchState| s.panel = tab)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(0.98)
        .child(icon(glyph, tokens::ICON_SIZE).color(color))
        .child(
            el().size(tokens::TAB_DOT_SIZE, tokens::TAB_DOT_SIZE)
                .radius(tokens::TAB_DOT_SIZE / 2.0)
                .fill(tokens::TEXT_PRIMARY)
                .absolute(dot_x, dot_y)
                .opacity(if selected { 1.0 } else { 0.0 })
                .opacity_motion(motion::SNAPPY)
                .offset_motion(motion::SNAPPY),
        )
}

/// A compact gear + `Settings` pill. Only mounted when a live settings window
/// exists, so headless scenes keep the same tree.
fn open_settings_button() -> El {
    components::pill_icon_text(&icons::GEAR, "Settings", false)
        .key("open-settings")
        .role("button")
        .label_static("Open settings")
        .focusable(true)
        .on_press(|s: &mut NotchState| {
            if let Some(window) = &s.settings_window {
                window.show();
                window.focus();
            }
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(0.98)
}

/// The Timer tab: an accent ring around 25:00 and bone/hairline pill controls.
fn timer_panel(state: &NotchState) -> El {
    let toggle_label = if state.timer.is_running() {
        "Pause"
    } else {
        "Start"
    };
    col()
        .w_full()
        .h_full()
        .gap(tokens::CARD_GAP)
        .items_center()
        .justify_center()
        .child(
            el().size(tokens::TIMER_RING_SIZE, tokens::TIMER_RING_SIZE)
                .radius(tokens::TIMER_RING_SIZE / 2.0)
                .border(tokens::TIMER_RING_WIDTH, state.accent)
                .center()
                .child(
                    text(state.timer.label())
                        .key("timer-value")
                        .font(tokens::TIMER_TEXT)
                        .color(tokens::TEXT_PRIMARY),
                ),
        )
        .child(
            row()
                .gap(tokens::CONTENT_GAP)
                .items_center()
                .child(timer_toggle_button(toggle_label))
                .child(timer_reset_button()),
        )
}

/// The Start/Pause pill.
fn timer_toggle_button(label: &'static str) -> El {
    components::pill_button(label, true)
        .key("timer-toggle")
        .role("button")
        .label_static(label)
        .focusable(true)
        .on_press_tx(|s: &mut NotchState, tx| {
            s.timer.toggle(tx.clock());
            tx.wake_after(Duration::ZERO);
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(0.98)
}

/// The Reset pill.
fn timer_reset_button() -> El {
    components::pill_button("Reset", false)
        .key("timer-reset")
        .role("button")
        .label_static("Reset")
        .focusable(true)
        .on_press_tx(|s: &mut NotchState, tx| {
            s.timer.reset();
            tx.wake_after(Duration::ZERO);
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(0.98)
}

/// The Clipboard tab: a `Text` chip, Clear, and the newest entries as cards.
fn clipboard_panel(state: &NotchState) -> El {
    if state.clipboard.is_empty() {
        return components::empty_card(
            &icons::CLIPBOARD,
            tokens::ACCENT_BLUE,
            "Nothing copied yet",
            "Copy text in any app",
        );
    }

    let header = row()
        .w_full()
        .min_h(tokens::CHIP_LABEL_HEIGHT)
        .items_center()
        .justify_between()
        .child(components::chip_label(
            &icons::CLIPBOARD,
            "Text",
            tokens::ACCENT_BLUE,
        ))
        .child(clipboard_clear_button());

    let mut rows = col().gap(tokens::LIST_ROW_GAP).w_full();
    for (index, entry) in state.clipboard.recent(CLIPBOARD_ROWS).enumerate() {
        rows = rows.child(
            row()
                .w_full()
                .min_h(tokens::LIST_ROW_HEIGHT)
                .padding(tokens::CONTROL_PADDING)
                .gap(tokens::CARD_GAP)
                .radius(tokens::LIST_ROW_RADIUS)
                .fill(state.surface.hover())
                .hover(tokens::TILE_HOVER)
                .hover_motion(motion::SNAPPY, motion::SNAPPY)
                .items_center()
                .child(components::small_icon_chip(
                    &icons::CLIPBOARD,
                    tokens::ACCENT_BLUE,
                ))
                .child(
                    text(entry.to_string())
                        .key(format!("clipboard-{index}"))
                        .font(type_::BODY)
                        .color(tokens::TEXT_PRIMARY)
                        .truncate(),
                ),
        );
    }
    col()
        .w_full()
        .h_full()
        .gap(tokens::CARD_GAP)
        .child(header)
        .child(components::separator())
        .child(rows)
}

/// The Clear pill for the Clipboard tab.
fn clipboard_clear_button() -> El {
    components::pill_button("Clear", false)
        .key("clipboard-clear")
        .role("button")
        .label_static("Clear")
        .focusable(true)
        .on_press(|s: &mut NotchState| s.clipboard.clear())
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(0.98)
}

/// The Media tab: album placeholder, track text, progress and transport.
fn media_panel(state: &NotchState) -> El {
    if !state.media.available {
        return components::empty_card(
            &icons::MUSIC,
            tokens::ACCENT_PURPLE,
            "Nothing playing",
            "Play something in any app",
        );
    }

    let fraction =
        components::progress_fraction(state.media.position_secs, state.media.duration_secs);
    row()
        .w_full()
        .h_full()
        .gap(tokens::CARD_PADDING)
        .items_start()
        .child(media_art())
        .child(
            col()
                .grow(1.0)
                .h_full()
                .gap(tokens::CARD_GAP)
                .justify_center()
                .child(
                    text(state.media.title.clone())
                        .key("media-title")
                        .font(tokens::MEDIA_TITLE_TEXT)
                        .color(tokens::TEXT_PRIMARY)
                        .truncate(),
                )
                .child(
                    text(state.media.artist.clone())
                        .key("media-artist")
                        .font(type_::BODY)
                        .color(tokens::TEXT_SECONDARY)
                        .truncate(),
                )
                .child(components::progress_bar(
                    fraction,
                    tokens::MEDIA_PROGRESS_WIDTH,
                    state.accent,
                ))
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(
                            text(state.media.position_label())
                                .key("media-position")
                                .font(tokens::MEDIA_TIME_TEXT)
                                .color(tokens::TEXT_SECONDARY),
                        )
                        .child(
                            row()
                                .gap(tokens::CONTENT_GAP)
                                .items_center()
                                .child(media_command_button(
                                    "media-prev",
                                    &icons::PREVIOUS,
                                    "Previous",
                                    MediaCommand::Previous,
                                ))
                                .child(media_toggle_button(state.media.playing))
                                .child(media_command_button(
                                    "media-next",
                                    &icons::NEXT,
                                    "Next",
                                    MediaCommand::Next,
                                )),
                        ),
                ),
        )
}

/// The 64 x 64 album placeholder: a blue-to-purple gradient and a music glyph.
fn media_art() -> El {
    el().size(tokens::MEDIA_ART_SIZE, tokens::MEDIA_ART_SIZE)
        .radius(tokens::MEDIA_ART_RADIUS)
        .fill(tokens::SURFACE_HOVER)
        .gradient(tokens::ACCENT_BLUE, tokens::ACCENT_PURPLE)
        .border(tokens::CARD_BORDER_WIDTH, tokens::CARD_BORDER)
        .center()
        .child(icon(&icons::MUSIC, tokens::MEDIA_ART_GLYPH).color(tokens::TEXT_PRIMARY))
}

/// One icon-only transport button.
fn media_command_button(
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
    command: MediaCommand,
) -> El {
    components::icon_button(glyph)
        .key(key)
        .role("button")
        .label_static(label)
        .focusable(true)
        .on_press(move |s: &mut NotchState| {
            if let Some(tx) = &s.media_tx {
                // A closed worker leaves the last snapshot on screen; the press
                // is inert then instead of raising an error.
                let _ = tx.send(command);
            }
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(0.98)
}

/// The play/pause control, which keeps its visible action word beside the glyph.
fn media_toggle_button(playing: bool) -> El {
    let (glyph, label) = if playing {
        (&icons::PAUSE, "Pause")
    } else {
        (&icons::PLAY, "Play")
    };
    components::pill_icon_text(glyph, label, false)
        .key("media-toggle")
        .role("button")
        .label_static(label)
        .focusable(true)
        .on_press(|s: &mut NotchState| {
            if let Some(tx) = &s.media_tx {
                // A closed worker leaves the last snapshot on screen.
                let _ = tx.send(MediaCommand::TogglePlayPause);
            }
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(0.98)
}

/// The System tab: three compact coloured tiles in one row.
fn system_panel(state: &NotchState) -> El {
    row()
        .w_full()
        .h_full()
        .gap(tokens::CARD_GAP)
        .child(system_tile(
            "system-cpu",
            "CPU",
            state.system.cpu_label(),
            &icons::CPU,
            tokens::ACCENT_BLUE,
        ))
        .child(system_tile(
            "system-memory",
            "Memory",
            state.system.memory_label(),
            &icons::MEMORY,
            tokens::ACCENT_PURPLE,
        ))
        .child(system_tile(
            "system-battery",
            "Battery",
            state.system.battery_label(),
            &icons::BATTERY,
            tokens::ACCENT_GREEN,
        ))
}

/// One System tile: a whole-tile wash, a 28 pt icon plate, a label and a value.
fn system_tile(
    key: &'static str,
    label: &'static str,
    value: String,
    glyph: &'static Icon,
    tint: Color,
) -> El {
    components::tinted_tile(tint).grow(1.0).h_full().child(
        col()
            .w_full()
            .h_full()
            .gap(tokens::TILE_GAP)
            .justify_between()
            .child(
                row()
                    .gap(tokens::CHIP_LABEL_GAP)
                    .items_center()
                    .child(components::icon_chip(glyph, tint))
                    .child(
                        text(label)
                            .font(tokens::CAPTION_TEXT)
                            .color(tokens::TEXT_SECONDARY),
                    ),
            )
            .child(
                text(value)
                    .key(key)
                    .font(tokens::TILE_VALUE_TEXT)
                    .color(tokens::TEXT_PRIMARY)
                    .w_full()
                    .truncate(),
            ),
    )
}

/// The Controls tab: a tall live volume card, a Mute tile and a disabled
/// brightness card.
fn controls_panel(state: &NotchState) -> El {
    row()
        .w_full()
        .h_full()
        .gap(tokens::CARD_GAP)
        .child(volume_tile(state))
        .child(mute_tile(state))
        .child(brightness_tile())
}

/// The tall volume card. The accent fill height is the real 0-100% volume.
fn volume_tile(state: &NotchState) -> El {
    let fraction = f32::from(state.audio.volume_percent) / tokens::VOLUME_MAX_PERCENT;
    let fill_height =
        (tokens::VOLUME_TRACK_HEIGHT * fraction.clamp(0.0, 1.0)).max(tokens::RIM_WIDTH);
    components::tinted_tile(state.accent)
        .grow(1.0)
        .h_full()
        .child(
            col()
                .w_full()
                .h_full()
                .gap(tokens::TILE_GAP)
                .justify_between()
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(
                            text("Volume")
                                .font(tokens::CAPTION_TEXT)
                                .color(tokens::TEXT_SECONDARY),
                        )
                        .child(
                            text(state.audio.volume_label())
                                .key("audio-volume")
                                .font(tokens::PILL_TEXT)
                                .color(tokens::TEXT_PRIMARY),
                        ),
                )
                .child(
                    row().w_full().justify_center().child(
                        col()
                            .w(tokens::VOLUME_TRACK_WIDTH)
                            .h(tokens::VOLUME_TRACK_HEIGHT)
                            .radius(tokens::VOLUME_TRACK_RADIUS)
                            .fill(tokens::TRACK)
                            .justify_end()
                            .child(
                                el().w_full()
                                    .h(fill_height)
                                    .radius(tokens::VOLUME_TRACK_RADIUS)
                                    .fill(state.accent)
                                    .frame_motion(motion::SNAPPY),
                            ),
                    ),
                )
                .child(
                    row()
                        .w_full()
                        .justify_center()
                        .gap(tokens::CHIP_LABEL_GAP)
                        .child(volume_button(
                            "vol-down",
                            &icons::VOLUME_DOWN,
                            "Volume down",
                            AudioCommand::VolumeDown,
                        ))
                        .child(volume_button(
                            "vol-up",
                            &icons::VOLUME_UP,
                            "Volume up",
                            AudioCommand::VolumeUp,
                        )),
                ),
        )
}

/// One volume step button.
fn volume_button(
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
    command: AudioCommand,
) -> El {
    components::icon_button(glyph)
        .key(key)
        .role("button")
        .label_static(label)
        .focusable(true)
        .on_press(move |s: &mut NotchState| {
            if let Some(tx) = &s.audio_tx {
                // A closed worker leaves the last snapshot on screen.
                let _ = tx.send(command);
            }
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(0.98)
}

/// The Mute tile: the whole tile is the toggle and reports the endpoint state.
fn mute_tile(state: &NotchState) -> El {
    let (glyph, action_label) = if state.audio.muted {
        (&icons::VOLUME_UP, "Unmute")
    } else {
        (&icons::MUTE, "Mute")
    };
    components::tinted_tile(tokens::ACCENT_AMBER)
        .key("mute-toggle")
        .grow(1.0)
        .h_full()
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
        .press_scale(0.98)
        .child(
            col()
                .w_full()
                .h_full()
                .gap(tokens::TILE_GAP)
                .justify_between()
                .child(components::icon_chip(glyph, tokens::ACCENT_AMBER))
                .child(
                    col()
                        .gap(tokens::TAB_DOT_GAP)
                        .child(
                            text("Mute")
                                .font(tokens::CAPTION_TEXT)
                                .color(tokens::TEXT_SECONDARY),
                        )
                        .child(
                            text(state.audio.state_label())
                                .key("audio-state")
                                .font(tokens::CARD_TITLE_TEXT)
                                .color(tokens::TEXT_PRIMARY)
                                .truncate(),
                        ),
                ),
        )
}

/// The disabled brightness card: dashed, honest and not pretending to work.
fn brightness_tile() -> El {
    components::dashed_card().grow(1.0).h_full().child(
        col()
            .w_full()
            .h_full()
            .gap(tokens::TILE_GAP)
            .justify_between()
            .child(components::icon_chip(
                &icons::BRIGHTNESS,
                tokens::ACCENT_AMBER,
            ))
            .child(
                col()
                    .gap(tokens::TAB_DOT_GAP)
                    .child(
                        text("Brightness")
                            .font(tokens::CAPTION_TEXT)
                            .color(tokens::TEXT_FAINT),
                    )
                    .child(
                        text("Brightness comes later")
                            .key("brightness-note")
                            .font(tokens::CAPTION_TEXT)
                            .color(tokens::TEXT_FAINT)
                            .truncate(),
                    ),
            ),
    )
}
