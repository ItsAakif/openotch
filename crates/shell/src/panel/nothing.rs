//! The Nothing panel: monochrome surfaces, 1 px hairlines and dot-matrix type.
//!
//! The skin keeps one 16 pt gutter, an 8 pt grid, 40 pt squircle rows and a
//! single red live accent. Every control is transparent with a hairline; the
//! selected rail entry is marked by a dotted underline instead of a fill. The
//! display face is dot-matrix, used only for the clock, titles and large values, while
//! labels and body copy stay on the Geist Mono face. Motion is a 120 ms opacity
//! fade, never a spring.

use std::time::Duration;

use openotch_ui::rune::{Color, El, Icon, col, el, icon, row, text, text_input};
use openotch_ui::{components, icons_nothing, tokens};

use crate::notch::{NotchState, PanelTab};

use super::nothing_calc;
use super::nothing_controls;
use super::nothing_extra;

/// A 40 pt transparent squircle with the 1 px Nothing hairline.
#[must_use]
pub(super) fn squircle(key: impl Into<String>, height: f32) -> El {
    el().key(key)
        .h(height)
        .radius(tokens::NOTHING_RADIUS)
        .fill(tokens::TRANSPARENT)
        .border(tokens::NOTHING_HAIRLINE_WIDTH, tokens::NOTHING_HAIRLINE)
}

/// A 40 pt interactive squircle: transparent, hairline and a 120 ms hover fade.
#[must_use]
pub(super) fn control(key: impl Into<String>, height: f32) -> El {
    squircle(key, height)
        .hover(tokens::NOTHING_HOVER)
        .hover_motion(tokens::NOTHING_FADE, tokens::NOTHING_FADE)
        .press_motion(tokens::NOTHING_FADE, tokens::NOTHING_FADE)
}

/// One round Nothing dot.
#[must_use]
pub(super) fn dot(color: Color, size: f32) -> El {
    el().size(size, size).radius(size / 2.0).fill(color)
}

/// A horizontal progress rail: a hairline track and an accent fill, no knob.
///
/// The fill and the remainder are proportional grow cells, so the caller never
/// passes a measured width and the rail follows its container.
#[must_use]
pub(super) fn progress(fraction: f32, accent: Color) -> El {
    let f = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut bar = row()
        .w_full()
        .h(2.0)
        .radius(1.0)
        .fill(tokens::NOTHING_TRACK);
    if f > 0.0 {
        bar = bar.child(
            el().h_full()
                .grow(f)
                .min_w(0.0)
                .fill(accent)
                .frame_motion(tokens::NOTHING_FADE),
        );
    }
    if f < 1.0 {
        bar = bar.child(el().h_full().grow(1.0 - f).min_w(0.0));
    }
    bar
}

/// The boxy Nothing media progress: equal blocks, no round knob.
///
/// The blocks grow to fill the row, so the meter follows the content width and
/// stays sharp at every DPI. Only the filled blocks take the state accent.
#[must_use]
pub(super) fn media_meter(fraction: f32, accent: Color) -> El {
    let count = tokens::NOTHING_MEDIA_SEGMENTS;
    let filled = super::media::filled_segments(fraction, count);
    let mut bar = row()
        .key("media-progress")
        .w_full()
        .h(tokens::NOTHING_MEDIA_BLOCK_HEIGHT)
        .gap(tokens::NOTHING_MEDIA_BLOCK_GAP);
    for index in 0..count {
        bar = bar.child(
            el().grow(1.0)
                .min_w(0.0)
                .h_full()
                .radius(tokens::NOTHING_MEDIA_BLOCK_RADIUS)
                .fill(if index < filled {
                    accent
                } else {
                    tokens::NOTHING_TRACK
                }),
        );
    }
    bar
}

/// A two-row dot meter: 16 dots, the first `fraction` lit.
#[must_use]
pub(super) fn dot_meter(fraction: f32, accent: Option<Color>) -> El {
    let f = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let total = tokens::NOTHING_METER_COLUMNS * tokens::NOTHING_METER_ROWS;
    let lit = (f * total as f32).round() as usize;
    let colour = accent.unwrap_or(tokens::NOTHING_TEXT);
    let mut grid = col().gap(tokens::NOTHING_DOT_GAP);
    for index in 0..tokens::NOTHING_METER_ROWS {
        let mut line = row().gap(tokens::NOTHING_DOT_GAP);
        for column in 0..tokens::NOTHING_METER_COLUMNS {
            let on = index * tokens::NOTHING_METER_COLUMNS + column < lit;
            line = line.child(dot(
                if on {
                    colour
                } else {
                    tokens::NOTHING_TEXT_FAINT
                },
                tokens::NOTHING_DOT,
            ));
        }
        grid = grid.child(line);
    }
    grid
}

/// A full-band honest empty state on one hairline squircle.
#[must_use]
pub(super) fn empty(
    state: &NotchState,
    glyph: &'static Icon,
    title: impl Into<String>,
    hint: impl Into<String>,
) -> El {
    let palette = state.palette();
    squircle("nothing-empty", tokens::NOTHING_TILE_HEIGHT)
        .w_full()
        .grow(1.0)
        .center()
        .child(
            col()
                .items_center()
                .justify_center()
                .gap(tokens::NOTHING_GAP)
                .child(
                    el().size(40.0, 40.0)
                        .radius(20.0)
                        .fill(tokens::TRANSPARENT)
                        .border(tokens::NOTHING_HAIRLINE_WIDTH, tokens::NOTHING_HAIRLINE)
                        .center()
                        .child(icon(glyph, 18.0).color(palette.accent)),
                )
                .child(
                    text(title)
                        .font(tokens::NOTHING_TITLE_TEXT)
                        .color(palette.outline),
                )
                .child(
                    text(hint)
                        .font(tokens::NOTHING_CAPTION_TEXT)
                        .color(palette.outline_secondary),
                ),
        )
}

/// The Nothing panel: the icon rail, one content band and a status footer.
pub(super) fn view(state: &NotchState) -> El {
    col()
        .key("nothing-panel")
        .w_full()
        .h_full()
        .padding(tokens::NOTHING_PANEL_PADDING)
        .pt(tokens::NOTHING_PANEL_PADDING_TOP)
        // The Nothing page runs to the bottom edge: no lower gutter under the
        // name plate.
        .pb(0.0)
        .gap(tokens::NOTHING_PANEL_GAP)
        .transition_motion(tokens::NOTHING_FADE, tokens::NOTHING_FADE)
        .child(super::nothing_rail(state))
        .child(content(state).w_full().grow(1.0).min_h(0.0))
        .child(footer(state))
}

/// The footer: the editable name plate on the left and the active tab's
/// state on the right.
fn footer(state: &NotchState) -> El {
    let palette = state.palette();
    row()
        .key("nothing-footer")
        .w_full()
        .h(tokens::NOTHING_FOOTER_HEIGHT)
        .items_center()
        .justify_between()
        .child(name_plate(state))
        .child(
            row()
                .gap(tokens::NOTHING_GAP)
                .items_center()
                .child(dot(
                    if live(state) {
                        palette.accent
                    } else {
                        tokens::NOTHING_TEXT_FAINT
                    },
                    4.0,
                ))
                .child(
                    text(status(state))
                        .font(tokens::NOTHING_CAPTION_TEXT)
                        .color(palette.outline_faint),
                ),
        )
}

/// The name/text plate that replaces the fixed wordmark.
///
/// The persisted string is edited in place: pressing the plate mounts a
/// single-line field, Return commits it and writes the settings file. An empty
/// value shows the wordmark "NOTHING".
fn name_plate(state: &NotchState) -> El {
    let palette = state.palette();
    if state.nothing_name_editing {
        return text_input(&state.nothing_name, tokens::NOTHING_TITLE_TEXT)
            .key("nothing-name-input")
            .single_line()
            .max_len(tokens::NOTHING_NAME_MAX_CHARS)
            .placeholder("NOTHING", palette.outline_faint)
            .on_edit(|state: &mut NotchState| &mut state.nothing_name)
            .on_submit(|state: &mut NotchState, _tx| state.commit_nothing_name());
    }
    let label = if state.settings.nothing_name.is_empty() {
        "NOTHING"
    } else {
        state.settings.nothing_name.as_str()
    };
    el().key("nothing-name")
        .h(tokens::NOTHING_NAME_PLATE_HEIGHT)
        .px(tokens::CONTROL_PADDING / 2.0)
        .radius(tokens::NOTHING_RADIUS / 2.0)
        .fill(tokens::TRANSPARENT)
        .hover(tokens::NOTHING_HOVER)
        .hover_motion(tokens::NOTHING_FADE, tokens::NOTHING_FADE)
        .center()
        .role("button")
        .label_static("Edit Nothing name plate")
        .focusable(true)
        .on_press_tx(|state: &mut NotchState, tx| {
            state.begin_nothing_name();
            tx.focus_when_shown("nothing-name-input", true);
        })
        .press_motion(tokens::NOTHING_FADE, tokens::NOTHING_FADE)
        .child(
            text(label)
                .font(tokens::NOTHING_TITLE_TEXT)
                .color(palette.outline_secondary),
        )
}

/// Whether the active tab is showing live data.
fn live(state: &NotchState) -> bool {
    matches!(
        state.panel,
        PanelTab::System | PanelTab::Controls | PanelTab::Apps
    ) || (state.panel == PanelTab::Media && state.media.playing)
        || (state.panel == PanelTab::Timer && state.timer.is_running())
}

/// The footer's short state label.
fn status(state: &NotchState) -> &'static str {
    match state.panel {
        PanelTab::Timer => {
            if state.timer.is_running() {
                "RUNNING"
            } else {
                "25 MIN"
            }
        }
        PanelTab::Clipboard => "RECENT",
        PanelTab::Media => {
            if state.media.playing {
                "PLAYING"
            } else if state.media.available {
                "PAUSED"
            } else {
                "IDLE"
            }
        }
        PanelTab::System => "LIVE",
        PanelTab::Controls => "LIVE",
        PanelTab::Calculator => "IMMEDIATE",
        PanelTab::More => "11 TOOLS",
        PanelTab::Links => "SAVED",
        PanelTab::Notifications => "BOUNDED",
        PanelTab::Shelf => "DROP",
        PanelTab::Calls => "LOCAL",
        PanelTab::Apps => "OPEN",
    }
}

/// The active tab's content.
fn content(state: &NotchState) -> El {
    match state.panel {
        PanelTab::Timer => timer(state),
        PanelTab::Media => media(state),
        PanelTab::System => system(state),
        PanelTab::Controls => nothing_controls::controls(state),
        PanelTab::Calculator => nothing_calc::calculator(state),
        PanelTab::More => more(state),
        PanelTab::Apps => super::apps::panel(state),
        PanelTab::Clipboard
        | PanelTab::Links
        | PanelTab::Notifications
        | PanelTab::Shelf
        | PanelTab::Calls => nothing_extra::content(state, state.panel),
    }
}

/// The Timer tab: a large dot-matrix clock beside the countdown, then actions.
fn timer(state: &NotchState) -> El {
    let palette = state.palette();
    let running = state.timer.is_running();
    let (label, hint) = if running {
        ("PAUSE", "FOCUS RUNNING")
    } else {
        ("START", "25 MINUTE FOCUS")
    };
    let clock = col()
        .grow(1.0)
        .min_w(0.0)
        .justify_center()
        .gap(2.0)
        .child(
            text(state.clock_label.clone())
                .key("clock")
                .font(tokens::NOTHING_CLOCK_FACE_TEXT)
                .color(palette.outline),
        )
        .child(
            text("LOCAL TIME")
                .font(tokens::NOTHING_CAPTION_TEXT)
                .color(palette.outline_faint),
        );
    let countdown = col()
        .items_end()
        .justify_center()
        .gap(2.0)
        .child(
            text(state.timer.label())
                .key("timer-value")
                .font(tokens::NOTHING_TIMER_TEXT)
                .color(if running {
                    palette.accent
                } else {
                    palette.outline
                }),
        )
        .child(
            text(if running { "REMAINING" } else { hint })
                .font(tokens::NOTHING_CAPTION_TEXT)
                .color(palette.outline_faint),
        );
    let actions = row()
        .w_full()
        .h(tokens::NOTHING_TILE_HEIGHT)
        .gap(tokens::NOTHING_GAP)
        .child(
            action_button(state, "timer-toggle", label, true).on_press_tx(
                |s: &mut NotchState, tx| {
                    s.timer.toggle(tx.clock());
                    tx.wake_after(Duration::ZERO);
                },
            ),
        )
        .child(
            action_button(state, "timer-reset", "RESET", false).on_press_tx(
                |s: &mut NotchState, tx| {
                    s.timer.reset();
                    tx.wake_after(Duration::ZERO);
                },
            ),
        );
    col()
        .w_full()
        .h_full()
        .gap(tokens::NOTHING_GAP)
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(tokens::NOTHING_GAP)
                .items_center()
                .child(clock)
                .child(countdown),
        )
        .child(actions)
}

/// A 40 pt action squircle with a centred dot-matrix label.
pub(super) fn action_button(
    state: &NotchState,
    key: &'static str,
    label: &'static str,
    primary: bool,
) -> El {
    let palette = state.palette();
    let color = if primary {
        palette.accent
    } else {
        palette.outline
    };
    control(key, tokens::NOTHING_TILE_HEIGHT)
        .grow(1.0)
        .min_w(0.0)
        .center()
        .role("button")
        .label_static(label)
        .focusable(true)
        .child(text(label).font(tokens::NOTHING_TITLE_TEXT).color(color))
}

/// The Media tab: the cover is the panel backdrop, with the track, the boxy
/// block meter and the transport anchored to the bottom edge.
///
/// The hairline track row and keys sit over a monochrome scrim; only the
/// progress blocks and live states take the Nothing red. There is no extra
/// bottom gutter, so the stack ends on the footer line like the reference.
fn media(state: &NotchState) -> El {
    if !state.media.available {
        return empty(
            state,
            &icons_nothing::MUSIC,
            "NOTHING PLAYING",
            "Play something in any app",
        );
    }
    let palette = state.palette();
    let track = squircle("media-track", tokens::NOTHING_MEDIA_ART)
        .w_full()
        .px(10.0)
        .gap(10.0)
        .items_center()
        .child(media_art(state))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(state.media.title.clone())
                        .key("media-title")
                        .w_full()
                        .font(tokens::NOTHING_VALUE_TEXT)
                        .color(palette.outline)
                        .truncate(),
                )
                .child(
                    text(state.media.artist.clone())
                        .key("media-artist")
                        .w_full()
                        .font(tokens::NOTHING_CAPTION_TEXT)
                        .color(palette.outline_secondary)
                        .truncate(),
                ),
        )
        .child(dot(
            if state.media.playing {
                palette.accent
            } else {
                tokens::NOTHING_TEXT_FAINT
            },
            6.0,
        ));
    let fraction = state.media_scrub.unwrap_or_else(|| {
        components::progress_fraction(state.media.position_secs, state.media.duration_secs)
    });
    let progress_row = squircle("media-progress-tile", tokens::NOTHING_TILE_HEIGHT)
        .w_full()
        .px(12.0)
        .child(
            col()
                .w_full()
                .h_full()
                .justify_center()
                .gap(6.0)
                .child(media_meter(fraction, palette.accent))
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(
                            text(state.media.position_label())
                                .key("media-position")
                                .font(tokens::NOTHING_CAPTION_TEXT)
                                .color(palette.outline_secondary),
                        )
                        .child(
                            text(if state.media.playing {
                                "PLAYING"
                            } else {
                                "PAUSED"
                            })
                            .font(tokens::NOTHING_CAPTION_TEXT)
                            .color(palette.outline_faint),
                        ),
                ),
        );
    let transport = row()
        .w_full()
        .h(tokens::NOTHING_TILE_HEIGHT)
        .gap(tokens::NOTHING_GAP)
        .child(transport_button(
            state,
            "media-prev",
            &icons_nothing::PREVIOUS,
            "Previous",
            openotch_platform::media::MediaCommand::Previous,
        ))
        .child(media_toggle(state))
        .child(transport_button(
            state,
            "media-next",
            &icons_nothing::NEXT,
            "Next",
            openotch_platform::media::MediaCommand::Next,
        ));
    col()
        .w_full()
        .h_full()
        .justify_end()
        .gap(tokens::NOTHING_GAP)
        .child(track)
        .child(progress_row)
        .child(transport)
}

/// The 64 pt monochrome album square. The artwork stays sharp; the scrim lives
/// on the panel backdrop, not on this tile.
fn media_art(state: &NotchState) -> El {
    let palette = state.palette();
    let art = el()
        .key("media-art")
        .size(tokens::NOTHING_MEDIA_ART, tokens::NOTHING_MEDIA_ART)
        .radius(tokens::NOTHING_RADIUS)
        .fill(tokens::NOTHING_RAISED)
        .border(tokens::NOTHING_HAIRLINE_WIDTH, tokens::NOTHING_HAIRLINE);
    if let Some(album) = &state.art {
        return art.clip_rounded(tokens::NOTHING_RADIUS).child(
            album
                .el()
                .size(tokens::NOTHING_MEDIA_ART, tokens::NOTHING_MEDIA_ART),
        );
    }
    art.center()
        .child(icon(&icons_nothing::MUSIC, 22.0).color(palette.outline_secondary))
}

/// One 40 pt transport key.
fn transport_button(
    state: &NotchState,
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
    command: openotch_platform::media::MediaCommand,
) -> El {
    let palette = state.palette();
    control(key, tokens::NOTHING_TILE_HEIGHT)
        .grow(1.0)
        .min_w(0.0)
        .center()
        .role("button")
        .label_static(label)
        .focusable(true)
        .on_press(move |s: &mut NotchState| {
            if let Some(tx) = &s.media_tx {
                let _ = tx.send(command);
            }
        })
        .child(icon(glyph, 16.0).color(palette.outline))
}

/// The play/pause key: the red live action.
fn media_toggle(state: &NotchState) -> El {
    let palette = state.palette();
    let (glyph, label, action) = if state.media.playing {
        (&icons_nothing::PAUSE, "Pause", "PAUSE")
    } else {
        (&icons_nothing::PLAY, "Play", "PLAY")
    };
    control("media-toggle", tokens::NOTHING_TILE_HEIGHT)
        .grow(1.0)
        .min_w(0.0)
        .center()
        .role("button")
        .label_static(label)
        .focusable(true)
        .on_press(|s: &mut NotchState| {
            if let Some(tx) = &s.media_tx {
                let _ = tx.send(openotch_platform::media::MediaCommand::TogglePlayPause);
            }
        })
        .child(
            col()
                .items_center()
                .justify_center()
                .gap(2.0)
                .child(icon(glyph, 16.0).color(palette.accent))
                .child(
                    text(action)
                        .font(tokens::NOTHING_CAPTION_TEXT)
                        .color(palette.accent),
                ),
        )
}

/// The System tab: three dot-grid readouts and a live tile.
fn system(state: &NotchState) -> El {
    let snapshot = &state.system.snapshot;
    let memory = if snapshot.memory_total_bytes > 0 {
        snapshot.memory_used_bytes as f32 / snapshot.memory_total_bytes as f32
    } else {
        0.0
    };
    let battery = snapshot
        .battery_percent
        .map(|percent| f32::from(percent) / 100.0)
        .unwrap_or(0.0);
    col()
        .w_full()
        .h_full()
        .gap(tokens::NOTHING_GAP)
        .child(
            row()
                .w_full()
                .h(tokens::NOTHING_TILE_HEIGHT * 2.0 + tokens::NOTHING_GAP)
                .min_h(0.0)
                .gap(tokens::NOTHING_GAP)
                .child(readout(
                    state,
                    "system-cpu",
                    "CPU",
                    state.system.cpu_label(),
                    snapshot.cpu_percent / 100.0,
                    &icons_nothing::CPU,
                ))
                .child(readout(
                    state,
                    "system-memory",
                    "MEM",
                    state.system.memory_label(),
                    memory,
                    &icons_nothing::MEMORY,
                ))
                .child(readout(
                    state,
                    "system-battery",
                    "BATTERY",
                    state.system.battery_label(),
                    battery,
                    &icons_nothing::BATTERY,
                ))
                .child(live_tile(state)),
        )
        .child(
            row()
                .w_full()
                .h(tokens::NOTHING_TILE_HEIGHT)
                .gap(tokens::NOTHING_GAP)
                .child(
                    squircle("system-sample", tokens::NOTHING_TILE_HEIGHT)
                        .grow(1.0)
                        .min_w(0.0)
                        .px(12.0)
                        .items_center()
                        .child(
                            text("1 SECOND SAMPLE")
                                .font(tokens::NOTHING_CAPTION_TEXT)
                                .color(state.palette().outline_faint),
                        ),
                ),
        )
}

/// One dot-grid system readout.
fn readout(
    state: &NotchState,
    key: &'static str,
    label: &'static str,
    value: String,
    fraction: f32,
    glyph: &'static Icon,
) -> El {
    let palette = state.palette();
    squircle(key, tokens::NOTHING_TILE_HEIGHT * 2.0 + tokens::NOTHING_GAP)
        .grow(1.0)
        .min_w(0.0)
        .padding(10.0)
        .child(
            col()
                .w_full()
                .h_full()
                .justify_between()
                .gap(2.0)
                .child(
                    row()
                        .gap(6.0)
                        .items_center()
                        .child(icon(glyph, 13.0).color(palette.outline_secondary))
                        .child(
                            text(label)
                                .font(tokens::NOTHING_CAPTION_TEXT)
                                .color(palette.outline_secondary),
                        ),
                )
                .child(
                    text(value)
                        .key(key)
                        .w_full()
                        .font(tokens::NOTHING_SMALL_VALUE_TEXT)
                        .color(palette.outline)
                        .wrap(),
                )
                .child(dot_meter(fraction, None)),
        )
}

/// The red live tile closes the System row.
fn live_tile(state: &NotchState) -> El {
    let palette = state.palette();
    squircle(
        "system-live",
        tokens::NOTHING_TILE_HEIGHT * 2.0 + tokens::NOTHING_GAP,
    )
    .grow(1.0)
    .min_w(0.0)
    .padding(10.0)
    .child(
        col()
            .w_full()
            .h_full()
            .justify_between()
            .child(
                row()
                    .gap(6.0)
                    .items_center()
                    .child(dot(palette.accent, 6.0))
                    .child(
                        text("LIVE")
                            .font(tokens::NOTHING_CAPTION_TEXT)
                            .color(palette.accent),
                    ),
            )
            .child(
                text("1s")
                    .font(tokens::NOTHING_VALUE_TEXT)
                    .color(palette.outline),
            )
            .child(dot_meter(1.0, Some(palette.accent))),
    )
}

/// The More drawer: every tab in a 4 x 3 squircle grid.
fn more(state: &NotchState) -> El {
    let tools = [
        (
            "more-timer",
            &icons_nothing::TIMER,
            "TIMER",
            PanelTab::Timer,
        ),
        (
            "more-clipboard",
            &icons_nothing::CLIPBOARD,
            "CLIP",
            PanelTab::Clipboard,
        ),
        (
            "more-media",
            &icons_nothing::MUSIC,
            "MEDIA",
            PanelTab::Media,
        ),
        (
            "more-system",
            &icons_nothing::ACTIVITY,
            "SYSTEM",
            PanelTab::System,
        ),
        (
            "more-controls",
            &icons_nothing::SLIDERS,
            "CTRL",
            PanelTab::Controls,
        ),
        (
            "more-calculator",
            &icons_nothing::CALCULATOR,
            "CALC",
            PanelTab::Calculator,
        ),
        (
            "more-links",
            &icons_nothing::GLOBE,
            "LINKS",
            PanelTab::Links,
        ),
        (
            "more-notifications",
            &icons_nothing::BELL,
            "ALERTS",
            PanelTab::Notifications,
        ),
        (
            "more-shelf",
            &icons_nothing::FOLDER,
            "SHELF",
            PanelTab::Shelf,
        ),
        (
            "more-calls",
            &icons_nothing::PHONE,
            "CALLS",
            PanelTab::Calls,
        ),
        ("more-apps", &icons_nothing::MORE, "APPS", PanelTab::Apps),
        ("more-more", &icons_nothing::MORE, "TOOLS", PanelTab::More),
    ];
    let mut rows = col()
        .w_full()
        .h_full()
        .gap(tokens::NOTHING_GAP)
        .justify_between();
    for chunk in tools.chunks(4) {
        let mut line = row().w_full().gap(tokens::NOTHING_GAP);
        for &(key, glyph, label, tab) in chunk {
            line = line.child(more_tile(state, key, glyph, label, tab));
        }
        rows = rows.child(line);
    }
    rows
}

/// One 40 pt More tile.
fn more_tile(
    state: &NotchState,
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
    tab: PanelTab,
) -> El {
    let palette = state.palette();
    control(key, tokens::NOTHING_TILE_HEIGHT)
        .grow(1.0)
        .min_w(0.0)
        .center()
        .role("button")
        .label_static(label)
        .focusable(true)
        .on_press(move |s: &mut NotchState| s.panel = tab)
        .child(
            row()
                .items_center()
                .justify_center()
                .gap(6.0)
                .child(icon(glyph, 14.0).color(palette.outline_secondary))
                .child(
                    text(label)
                        .font(tokens::NOTHING_CAPTION_TEXT)
                        .color(palette.outline),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use openotch_ui::rune::{Env, Runtime};
    use openotch_ui::theme::Theme;

    #[test]
    fn nothing_rows_are_40_pt_squircles_on_an_8_pt_grid() {
        assert_eq!(tokens::NOTHING_TILE_HEIGHT, 40.0);
        assert_eq!(tokens::NOTHING_RADIUS, 16.0);
        assert_eq!(tokens::NOTHING_GAP, 8.0);
        assert_eq!(tokens::NOTHING_HAIRLINE_WIDTH, 1.0);
    }

    #[test]
    fn the_footer_runs_to_the_bottom_edge_with_no_lower_gutter() {
        let state = NotchState {
            theme: Theme::Nthing,
            visibility: crate::notch::Visibility::Open,
            ..NotchState::default()
        };
        let mut runtime = Runtime::new(
            state,
            |state: &NotchState, _cx| view(state),
            (tokens::PANEL_WIDTH, tokens::PANEL_HEIGHT),
            Env::new(true, 1.0),
        );
        runtime.frame(0.0);
        let footer = runtime
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("nothing-footer"))
            .expect("the footer lays out");
        assert!(
            (footer.rect[1] + footer.rect[3] - tokens::PANEL_HEIGHT).abs() < 0.5,
            "the footer sits on the bottom edge, got {:?}",
            footer.rect
        );
    }

    #[test]
    fn media_content_ends_on_the_footer_line_with_a_boxy_progress() {
        let state = NotchState {
            theme: Theme::Nthing,
            panel: PanelTab::Media,
            visibility: crate::notch::Visibility::Open,
            media: crate::media::MediaState {
                title: String::from("Track"),
                artist: String::from("Artist"),
                playing: true,
                position_secs: 46,
                duration_secs: 180,
                available: true,
            },
            ..NotchState::default()
        };
        let mut runtime = Runtime::new(
            state,
            |state: &NotchState, _cx| view(state),
            (tokens::PANEL_WIDTH, tokens::PANEL_HEIGHT),
            Env::new(true, 1.0),
        );
        runtime.frame(0.0);
        let elements = runtime.elements();
        let find = |key: &str| {
            elements
                .iter()
                .find(|element| element.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("missing {key}"))
                .rect
        };
        let transport = find("media-next");
        let footer = find("nothing-footer");
        assert!(
            (transport[1] + transport[3] - (footer[1] - tokens::NOTHING_PANEL_GAP)).abs() < 0.5,
            "the media stack ends on the footer line, got transport {transport:?} footer {footer:?}"
        );
        assert!(
            runtime.find("media-progress").is_some(),
            "the Nothing media meter is drawn"
        );
    }

    #[test]
    fn the_name_plate_shows_the_saved_string_or_the_wordmark() {
        for (saved, wanted) in [("", "NOTHING"), ("STUDIO", "STUDIO")] {
            let state = NotchState {
                theme: Theme::Nthing,
                visibility: crate::notch::Visibility::Open,
                settings: crate::config::Settings {
                    nothing_name: String::from(saved),
                    ..crate::config::Settings::default()
                },
                ..NotchState::default()
            };
            let mut runtime = Runtime::new(
                state,
                |state: &NotchState, _cx| view(state),
                (tokens::PANEL_WIDTH, tokens::PANEL_HEIGHT),
                Env::new(true, 1.0),
            );
            runtime.frame(0.0);
            assert!(
                runtime
                    .elements()
                    .iter()
                    .any(|element| element.text.as_deref() == Some(wanted)),
                "the plate shows {wanted}"
            );
        }
    }

    #[test]
    fn pressing_the_name_plate_mounts_the_editor_and_commit_clears_edit_mode() {
        let mut state = NotchState {
            theme: Theme::Nthing,
            visibility: crate::notch::Visibility::Open,
            ..NotchState::default()
        };
        state.begin_nothing_name();
        assert!(state.nothing_name_editing);
        state.nothing_name = openotch_ui::rune::TextEdit::new("DESK");
        state.commit_nothing_name();
        assert!(!state.nothing_name_editing, "Return leaves the editor");
        assert_eq!(state.settings.nothing_name, "DESK");
    }

    #[test]
    fn every_tab_builds_the_nothing_rail_and_footer() {
        for panel in [
            PanelTab::Timer,
            PanelTab::Clipboard,
            PanelTab::Media,
            PanelTab::System,
            PanelTab::Controls,
            PanelTab::Calculator,
            PanelTab::More,
            PanelTab::Links,
            PanelTab::Notifications,
            PanelTab::Shelf,
            PanelTab::Calls,
            PanelTab::Apps,
        ] {
            let state = NotchState {
                theme: Theme::Nthing,
                panel,
                visibility: crate::notch::Visibility::Open,
                ..NotchState::default()
            };
            let mut runtime = Runtime::new(
                state,
                |state: &NotchState, _cx| view(state),
                (tokens::PANEL_WIDTH, tokens::PANEL_HEIGHT),
                Env::new(true, 1.0),
            );
            runtime.frame(0.0);
            let elements = runtime.elements();
            assert!(
                elements
                    .iter()
                    .any(|element| element.key.as_deref() == Some("nothing-panel")),
                "{panel:?} must draw the Nothing panel"
            );
            assert!(
                elements
                    .iter()
                    .any(|element| element.key.as_deref() == Some("nothing-footer")),
                "{panel:?} must draw the Nothing footer"
            );
        }
    }
}
