//! The Nothing panel: deep black glass, neutral glass tiles, 1 px hairlines
//! and restrained monochrome type.
//!
//! The skin keeps one 16 pt gutter, an 8 pt grid, 40 pt glass squircle rows
//! and a single red accent reserved for running, playing, toggle-on, rail and
//! error states. Cards and tiles take a neutral white wash (`NOTHING_GLASS`)
//! with a soft hairline; the selected rail entry is marked by a red dotted
//! underline instead of a fill. The dot-matrix face is display-only: the
//! clock, timer and calculator numerals and the system readouts. Titles and
//! rows use Geist sans; labels and captions stay on Geist Mono. Motion is a
//! 120 ms opacity fade, never a spring.

use std::time::Duration;

use openotch_ui::rune::{Color, El, Icon, col, el, icon, row, text, text_input};
use openotch_ui::{components, icons_nothing, tokens};

use crate::notch::{NotchState, PanelTab};

use super::nothing_calc;
use super::nothing_controls;
use super::nothing_extra;

/// Height of one Nothing list row in points: the 40 pt row token plus half
/// an 8 pt gap, matching the brief's 44 pt sans rows.
pub(super) const ROW_HEIGHT: f32 = tokens::NOTHING_ROW_HEIGHT + tokens::NOTHING_PANEL_GAP * 0.5;

/// Transport glyph size in points: the 12 pt mini glyph plus the 4 pt stack
/// gap, giving the 16 pt media transport icon without a raw literal.
const TRANSPORT_GLYPH: f32 = tokens::NOTHING_MINI_GLYPH + tokens::NOTHING_TILE_STACK_GAP;

/// Diameter of the 6 pt live dot on the System live tile.
const LIVE_DOT: f32 = tokens::NOTHING_MEDIA_DOT;

/// The brief's 48 pt empty-state badge: the 40 pt badge token plus one gap.
pub(super) const EMPTY_BADGE: f32 = tokens::NOTHING_EMPTY_BADGE + tokens::NOTHING_GAP;

/// The brief's 24 pt empty-state glyph: the 18 pt glyph token plus one gap.
pub(super) const EMPTY_GLYPH: f32 = tokens::NOTHING_EMPTY_GLYPH + tokens::NOTHING_TILE_GAP;

/// A neutral glass tile with the 16 pt tile radius and 1 px hairline.
#[must_use]
pub(super) fn squircle(key: impl Into<String>, height: f32) -> El {
    el().key(key)
        .h(height)
        .radius(tokens::NOTHING_RADIUS_TILE)
        .fill(tokens::NOTHING_GLASS)
        .border(tokens::NOTHING_HAIRLINE_WIDTH, tokens::NOTHING_HAIRLINE)
}

/// A 40 pt interactive glass squircle: neutral glass, hairline and a 120 ms
/// hover fade.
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

/// The boxy Nothing media progress: equal white blocks, no round knob.
///
/// The blocks grow to fill the row, so the meter follows the content width and
/// stays sharp at every DPI. The meter stays white; red is reserved for the
/// live playing dot and the play/pause glyph.
#[must_use]
pub(super) fn media_meter(fraction: f32) -> El {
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
                    tokens::NOTHING_TEXT
                } else {
                    tokens::NOTHING_TRACK
                }),
        );
    }
    bar
}

/// A two-row white dot meter: 16 dots, the first `fraction` lit.
#[must_use]
pub(super) fn dot_meter(fraction: f32) -> El {
    let f = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let total = tokens::NOTHING_METER_COLUMNS * tokens::NOTHING_METER_ROWS;
    let lit = (f * total as f32).round() as usize;
    let mut grid = col().gap(tokens::NOTHING_DOT_GAP);
    for index in 0..tokens::NOTHING_METER_ROWS {
        let mut line = row().gap(tokens::NOTHING_DOT_GAP);
        for column in 0..tokens::NOTHING_METER_COLUMNS {
            let on = index * tokens::NOTHING_METER_COLUMNS + column < lit;
            line = line.child(dot(
                if on {
                    tokens::NOTHING_TEXT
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
                    el().size(EMPTY_BADGE, EMPTY_BADGE)
                        .radius(EMPTY_BADGE / 2.0)
                        .fill(tokens::NOTHING_GLASS_RAISED)
                        .border(tokens::NOTHING_HAIRLINE_WIDTH, tokens::NOTHING_HAIRLINE)
                        .center()
                        .child(icon(glyph, EMPTY_GLYPH).color(palette.outline_secondary)),
                )
                .child(
                    text(title)
                        .font(tokens::NOTHING_SANS_TITLE)
                        .color(palette.outline),
                )
                .child(
                    text(hint)
                        .font(tokens::NOTHING_SANS_BODY)
                        .color(palette.outline_faint),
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
                        tokens::NOTHING_TEXT
                    } else {
                        tokens::NOTHING_TEXT_FAINT
                    },
                    tokens::NOTHING_DOT,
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
        return text_input(&state.nothing_name, tokens::NOTHING_SANS_TITLE)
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
        .px(tokens::NOTHING_TILE_PAD)
        .radius(tokens::NOTHING_RADIUS_CHIP)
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
                .font(tokens::NOTHING_SANS_TITLE)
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
            } else if state.timer.is_finished() {
                "DONE"
            } else {
                "TIMER"
            }
        }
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
        PanelTab::Links => "SAVED",
        PanelTab::Notifications => "BOUNDED",
        PanelTab::Shelf => "DROP",
        PanelTab::Calls => "LOCAL",
        PanelTab::Apps => "OPEN",
        PanelTab::Capture => "SHOTS",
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
        PanelTab::Apps => super::apps::panel(state),
        PanelTab::Links | PanelTab::Notifications | PanelTab::Shelf | PanelTab::Calls => {
            nothing_extra::content(state, state.panel)
        }
        // The gated Capture tab keeps the shared Capture body on every skin.
        PanelTab::Capture => super::capture::panel(state),
    }
}

/// The Timer tab: a moderate dot-matrix clock header, the centred countdown
/// with the duration stepper, then the grouped Start/Pause and Reset actions.
fn timer(state: &NotchState) -> El {
    let palette = state.palette();
    let running = state.timer.is_running();
    let finished = state.timer.is_finished();
    let (label, hint) = if running {
        ("PAUSE", "REMAINING")
    } else if finished {
        ("START", "TIME'S UP")
    } else {
        ("START", "FOCUS TIMER")
    };
    let header = row()
        .items_center()
        .gap(tokens::CARD_GAP)
        .child(
            text(state.clock_label.clone())
                .key("clock")
                .font(tokens::NOTHING_CLOCK_TEXT)
                .color(palette.outline),
        )
        .child(
            text("LOCAL TIME")
                .font(tokens::NOTHING_CAPTION_TEXT)
                .color(palette.outline_faint),
        );
    let countdown = col()
        .items_center()
        .gap(tokens::TIMER_STACK_GAP)
        .child(
            text(state.timer.label())
                .key("timer-value")
                .font(tokens::NOTHING_TIMER_TEXT)
                .color(palette.outline),
        )
        .child(
            text(hint)
                .key("timer-notice")
                .font(tokens::NOTHING_CAPTION_TEXT)
                .color(if finished {
                    palette.outline
                } else {
                    palette.outline_faint
                }),
        )
        .child(super::timer::duration_stepper(
            state,
            tokens::NOTHING_CAPTION_TEXT,
            palette.outline_secondary,
        ));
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
        .min_h(0.0)
        .items_center()
        .justify_center()
        .gap(tokens::TIMER_STACK_GAP)
        .child(header)
        .child(countdown)
        .child(actions)
}

/// A 40 pt action tile with a centred mono caps label in white ink.
pub(super) fn action_button(
    state: &NotchState,
    key: &'static str,
    label: &'static str,
    primary: bool,
) -> El {
    let palette = state.palette();
    let base = control(key, tokens::NOTHING_TILE_HEIGHT);
    let base = if primary {
        base.fill(tokens::NOTHING_GLASS_RAISED)
            .border(tokens::NOTHING_HAIRLINE_WIDTH, tokens::NOTHING_LIP)
    } else {
        base
    };
    base.radius(tokens::NOTHING_RADIUS_CHIP)
        .grow(1.0)
        .min_w(0.0)
        .center()
        .role("button")
        .label_static(label)
        .focusable(true)
        .child(
            text(label)
                .font(tokens::NOTHING_LABEL_TEXT)
                .color(palette.outline),
        )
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
        .px(tokens::NOTHING_TILE_PAD)
        .gap(tokens::NOTHING_TILE_PAD)
        .items_center()
        .child(media_art(state))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(tokens::NOTHING_TIGHT_GAP)
                .child(
                    text(state.media.title.clone())
                        .key("media-title")
                        .w_full()
                        .font(tokens::NOTHING_SANS_TITLE)
                        .color(palette.outline)
                        .truncate(),
                )
                .child(
                    text(state.media.artist.clone())
                        .key("media-artist")
                        .w_full()
                        .font(tokens::NOTHING_SANS_BODY)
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
            tokens::NOTHING_MEDIA_DOT,
        ));
    let fraction = state.media_scrub.unwrap_or_else(|| {
        components::progress_fraction(state.media.position_secs, state.media.duration_secs)
    });
    let progress_row = squircle("media-progress-tile", tokens::NOTHING_TILE_HEIGHT)
        .w_full()
        .px(tokens::NOTHING_TILE_PAD)
        .child(
            col()
                .w_full()
                .h_full()
                .justify_center()
                .gap(tokens::NOTHING_TILE_STACK_GAP)
                .child(media_meter(fraction))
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
        .radius(tokens::NOTHING_RADIUS_TILE)
        .fill(tokens::NOTHING_GLASS_RAISED)
        .border(tokens::NOTHING_HAIRLINE_WIDTH, tokens::NOTHING_HAIRLINE);
    if let Some(album) = &state.art {
        return art.clip_rounded(tokens::NOTHING_RADIUS_TILE).child(
            album
                .el()
                .size(tokens::NOTHING_MEDIA_ART, tokens::NOTHING_MEDIA_ART),
        );
    }
    art.center().child(
        icon(&icons_nothing::MUSIC, tokens::NOTHING_RAIL_GLYPH).color(palette.outline_secondary),
    )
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
        .radius(tokens::NOTHING_RADIUS_CHIP)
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
        .child(icon(glyph, TRANSPORT_GLYPH).color(palette.outline))
}

/// The play/pause key: red only while live, white ink while paused.
fn media_toggle(state: &NotchState) -> El {
    let palette = state.palette();
    let (glyph, label, action) = if state.media.playing {
        (&icons_nothing::PAUSE, "Pause", "PAUSE")
    } else {
        (&icons_nothing::PLAY, "Play", "PLAY")
    };
    let ink = if state.media.playing {
        palette.accent
    } else {
        palette.outline
    };
    control("media-toggle", tokens::NOTHING_TILE_HEIGHT)
        .radius(tokens::NOTHING_RADIUS_CHIP)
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
                .gap(tokens::NOTHING_TIGHT_GAP)
                .child(icon(glyph, TRANSPORT_GLYPH).color(ink))
                .child(
                    text(action)
                        .font(tokens::NOTHING_LABEL_TEXT)
                        .color(palette.outline),
                ),
        )
}

/// The System tab: three dot-grid readouts and a live tile.
fn system(state: &NotchState) -> El {
    let palette = state.palette();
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
    let battery_glyph = components::battery_icon(
        snapshot.battery_percent,
        snapshot.charging == Some(true),
        tokens::SMALL_CHIP_GLYPH,
        tokens::SMALL_CHIP_GLYPH,
        palette.outline_secondary,
        palette.outline_secondary,
        palette.outline,
    );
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
                    icon(&icons_nothing::CPU, tokens::NOTHING_TILE_GLYPH)
                        .color(palette.outline_secondary),
                ))
                .child(readout(
                    state,
                    "system-memory",
                    "MEM",
                    state.system.memory_label(),
                    memory,
                    icon(&icons_nothing::MEMORY, tokens::NOTHING_TILE_GLYPH)
                        .color(palette.outline_secondary),
                ))
                .child(readout(
                    state,
                    "system-battery",
                    "BATTERY",
                    state.system.battery_label(),
                    battery,
                    battery_glyph,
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
                        .px(tokens::NOTHING_TILE_PAD)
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
    glyph: El,
) -> El {
    let palette = state.palette();
    squircle(key, tokens::NOTHING_TILE_HEIGHT * 2.0 + tokens::NOTHING_GAP)
        .grow(1.0)
        .min_w(0.0)
        .padding(tokens::NOTHING_TILE_PAD)
        .child(
            col()
                .w_full()
                .h_full()
                .justify_between()
                .gap(tokens::NOTHING_TIGHT_GAP)
                .child(
                    row()
                        .gap(tokens::NOTHING_TILE_GAP)
                        .items_center()
                        .child(glyph)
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
                        .font(tokens::NOTHING_VALUE_TEXT)
                        .color(palette.outline)
                        .wrap(),
                )
                .child(dot_meter(fraction)),
        )
}

/// The live tile closes the System row; only its 6 pt live dot is red.
fn live_tile(state: &NotchState) -> El {
    let palette = state.palette();
    squircle(
        "system-live",
        tokens::NOTHING_TILE_HEIGHT * 2.0 + tokens::NOTHING_GAP,
    )
    .grow(1.0)
    .min_w(0.0)
    .padding(tokens::NOTHING_TILE_PAD)
    .child(
        col()
            .w_full()
            .h_full()
            .justify_between()
            .child(
                row()
                    .gap(tokens::NOTHING_TILE_GAP)
                    .items_center()
                    .child(dot(palette.accent, LIVE_DOT))
                    .child(
                        text("LIVE")
                            .font(tokens::NOTHING_CAPTION_TEXT)
                            .color(palette.outline),
                    ),
            )
            .child(
                text("1s")
                    .font(tokens::NOTHING_VALUE_TEXT)
                    .color(palette.outline),
            )
            .child(dot_meter(1.0)),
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
        assert_eq!(tokens::NOTHING_RADIUS_TILE, 16.0);
        assert_eq!(tokens::NOTHING_GAP, 8.0);
        assert_eq!(tokens::NOTHING_HAIRLINE_WIDTH, 1.0);
        assert_eq!(ROW_HEIGHT, 44.0, "sans list rows are 44 pt high");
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
            PanelTab::Media,
            PanelTab::System,
            PanelTab::Controls,
            PanelTab::Calculator,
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

    fn open_panel(panel: PanelTab) -> NotchState {
        NotchState {
            theme: Theme::Nthing,
            panel,
            visibility: crate::notch::Visibility::Open,
            ..NotchState::default()
        }
    }

    fn render_panel(state: NotchState) -> Runtime<NotchState> {
        let mut runtime = Runtime::new(
            state,
            |state: &NotchState, _cx| view(state),
            (tokens::PANEL_WIDTH, tokens::PANEL_HEIGHT),
            Env::new(true, 1.0),
        );
        runtime.frame(0.0);
        runtime
    }

    fn is_under(
        elements: &[openotch_ui::rune::ElementInfo],
        mut index: usize,
        root: usize,
    ) -> bool {
        for _ in 0..elements.len() {
            match elements[index].parent {
                Some(parent) if parent == root => return true,
                Some(parent) if parent != index => index = parent,
                _ => return false,
            }
        }
        false
    }

    #[test]
    fn nothing_titles_rows_and_labels_use_the_three_type_roles() {
        let mut media = open_panel(PanelTab::Media);
        media.media = crate::media::MediaState {
            title: String::from("Track"),
            artist: String::from("Artist"),
            playing: false,
            position_secs: 0,
            duration_secs: 120,
            available: true,
        };
        let rt = render_panel(media);
        let title = rt
            .elements()
            .into_iter()
            .find(|element| element.text.as_deref() == Some("Track"))
            .and_then(|element| element.text_style)
            .expect("media title");
        assert_eq!(
            (title.size, title.weight),
            (
                tokens::NOTHING_SANS_TITLE.size,
                tokens::NOTHING_SANS_TITLE.weight
            ),
            "media titles use the 13/600 sans title role"
        );
        let artist = rt
            .elements()
            .into_iter()
            .find(|element| element.text.as_deref() == Some("Artist"))
            .and_then(|element| element.text_style)
            .expect("media artist");
        assert_eq!(
            (artist.size, artist.weight),
            (
                tokens::NOTHING_SANS_BODY.size,
                tokens::NOTHING_SANS_BODY.weight
            ),
            "media artists use the 12/500 sans body role"
        );

        // Empty state: 48 pt badge, sans title, 48% sans hint.
        let rt = render_panel(open_panel(PanelTab::Media));
        let elements = rt.elements();
        assert!(
            elements.iter().any(|element| {
                (element.rect[2] - 48.0).abs() < 0.5
                    && (element.rect[3] - 48.0).abs() < 0.5
                    && (element.radius - 24.0).abs() < 0.5
            }),
            "the Nothing empty badge is 48 pt with a 24 pt radius"
        );
        let title = elements
            .iter()
            .find(|element| element.text.as_deref() == Some("NOTHING PLAYING"))
            .expect("empty title");
        let style = title.text_style.as_ref().expect("empty title style");
        assert_eq!(
            (style.size, style.weight),
            (
                tokens::NOTHING_SANS_TITLE.size,
                tokens::NOTHING_SANS_TITLE.weight
            ),
            "empty titles use the sans title role"
        );
        assert_eq!(title.text_color, Some(tokens::NOTHING_TEXT));
        let hint = elements
            .iter()
            .find(|element| element.text.as_deref() == Some("Play something in any app"))
            .expect("empty hint");
        let style = hint.text_style.as_ref().expect("empty hint style");
        assert_eq!(
            (style.size, style.weight),
            (
                tokens::NOTHING_SANS_BODY.size,
                tokens::NOTHING_SANS_BODY.weight
            ),
            "empty hints use the sans body role"
        );
        assert_eq!(hint.text_color, Some(tokens::NOTHING_TEXT_FAINT));

        // System readouts keep the 20 pt dot-matrix display face.
        let rt = render_panel(open_panel(PanelTab::System));
        let cpu = rt
            .elements()
            .into_iter()
            .find(|element| {
                element.key.as_deref() == Some("system-cpu") && element.text_style.is_some()
            })
            .expect("cpu readout value");
        let style = cpu.text_style.as_ref().expect("cpu style");
        assert_eq!(style.size, tokens::NOTHING_VALUE_TEXT.size);
        assert_eq!(style.size, 20.0);
        assert_eq!(cpu.text_color, Some(tokens::NOTHING_TEXT));

        // Timer and calculator numerals stay on the 34 pt display face.
        let rt = render_panel(open_panel(PanelTab::Timer));
        let timer = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("timer-value"))
            .expect("timer value");
        let style = timer.text_style.as_ref().expect("timer style");
        assert_eq!(style.size, tokens::NOTHING_TIMER_TEXT.size);
        assert_eq!(style.size, 34.0);
        assert_eq!(timer.text_color, Some(tokens::NOTHING_TEXT));

        let rt = render_panel(open_panel(PanelTab::Calculator));
        let value = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("calc-value"))
            .expect("calc value");
        let style = value.text_style.as_ref().expect("calc style");
        assert_eq!(style.size, tokens::NOTHING_CALC_TEXT.size);
        assert_eq!(style.size, 34.0);
        let key = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("calc-7"))
            .expect("calc key");
        assert!(
            key.rect[3] > 0.0 && key.rect[3] <= tokens::NOTHING_CALC_KEY_H,
            "the calc key is capped by the 40 pt key token, got {}",
            key.rect[3]
        );
        assert_eq!(key.radius, tokens::NOTHING_CALC_KEY_RADIUS);
        let classes = rt.elements();
        let equals = classes
            .iter()
            .find(|element| element.key.as_deref() == Some("calc-eq"))
            .expect("equals key");
        let footer = classes
            .iter()
            .find(|element| element.key.as_deref() == Some("nothing-footer"))
            .expect("footer");
        assert!(
            equals.rect[1] + equals.rect[3] <= footer.rect[1] - tokens::NOTHING_PANEL_GAP + 0.5,
            "the five keypad rows fit above the footer: {equals:?} vs {footer:?}",
            equals = equals.rect,
            footer = footer.rect
        );
        let label = rt
            .elements()
            .into_iter()
            .find(|element| element.text.as_deref() == Some("7"))
            .and_then(|element| element.text_style)
            .expect("calc key label");
        assert_eq!(
            (label.size, label.weight),
            (
                tokens::NOTHING_SANS_BODY.size,
                tokens::NOTHING_SANS_BODY.weight
            ),
            "calc keys use the sans body role"
        );
    }

    #[test]
    fn nothing_red_is_restricted_to_state_marks_and_equals() {
        let accent = tokens::NOTHING_ACCENT;
        let red = |rt: &Runtime<NotchState>| {
            let elements = rt.elements();
            let mut fills = Vec::new();
            let mut inks = Vec::new();
            for element in &elements {
                // The selected rail's three 2 pt underline dots are the one
                // always-allowed red mark in every tab.
                let rail_dot = (element.rect[2] - tokens::NOTHING_UNDERLINE_DOT).abs() < 0.1
                    && (element.rect[3] - tokens::NOTHING_UNDERLINE_DOT).abs() < 0.1;
                if element.fill == accent && !rail_dot {
                    fills.push(element.clone());
                }
                if element.text_color == Some(accent) && !rail_dot {
                    inks.push(element.clone());
                }
            }
            (fills, inks)
        };

        let mut timer = open_panel(PanelTab::Timer);
        timer.timer.toggle(0.0);
        let rt = render_panel(timer);
        let (fills, inks) = red(&rt);
        assert!(
            fills.is_empty() && inks.is_empty(),
            "the Timer tab is monochrome, even while running"
        );

        let mut media = open_panel(PanelTab::Media);
        media.media = crate::media::MediaState {
            title: String::from("Track"),
            artist: String::from("Artist"),
            playing: true,
            position_secs: 30,
            duration_secs: 120,
            available: true,
        };
        let rt = render_panel(media);
        let elements = rt.elements();
        let progress = elements
            .iter()
            .position(|element| element.key.as_deref() == Some("media-progress"))
            .expect("media progress");
        for (index, element) in elements.iter().enumerate() {
            if is_under(&elements, index, progress) {
                assert!(
                    element.fill == tokens::NOTHING_TEXT || element.fill == tokens::NOTHING_TRACK,
                    "the Nothing media meter is white, got {:?}",
                    element.fill
                );
            }
        }
        let (fills, inks) = red(&rt);
        assert_eq!(fills.len(), 1, "only the playing dot is a red fill");
        assert_eq!(fills[0].rect[2], tokens::NOTHING_MEDIA_DOT);
        assert_eq!(inks.len(), 1, "only the play/pause glyph is red ink");
        assert_eq!(inks[0].role, "icon");

        let rt = render_panel(open_panel(PanelTab::System));
        let (fills, inks) = red(&rt);
        assert_eq!(fills.len(), 1, "only the live dot is a red fill");
        assert_eq!(fills[0].rect[2], 6.0);
        assert!(
            inks.is_empty(),
            "System labels, values and meters are white"
        );

        let mut controls = open_panel(PanelTab::Controls);
        controls.radios = openotch_platform::radios::RadioSnapshot {
            wifi: Some(true),
            bluetooth: Some(false),
            reason: None,
        };
        let rt = render_panel(controls);
        let elements = rt.elements();
        let wifi = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("qs-wifi"))
            .expect("wifi tile");
        let bluetooth = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("qs-bluetooth"))
            .expect("bluetooth tile");
        assert_eq!(wifi.fill, accent, "an ON toggle fills with the red accent");
        assert_eq!(
            bluetooth.fill,
            tokens::NOTHING_GLASS,
            "an OFF toggle stays neutral glass"
        );
        let (fills, inks) = red(&rt);
        assert_eq!(fills.len(), 1, "only the ON toggle fills red");
        assert!(inks.is_empty(), "Controls values and rails stay white");

        let rt = render_panel(open_panel(PanelTab::Links));
        let (fills, inks) = red(&rt);
        assert!(
            fills.is_empty() && inks.is_empty(),
            "the empty Links state has no red"
        );
        assert!(
            rt.elements().iter().any(|element| element.role == "icon"
                && element.text_color == Some(tokens::NOTHING_TEXT)),
            "the Links empty-state plus is white"
        );

        let rt = render_panel(open_panel(PanelTab::Calculator));
        let (fills, inks) = red(&rt);
        assert_eq!(fills.len(), 1, "only the equals key fills red");
        assert_eq!(fills[0].key.as_deref(), Some("calc-eq"));
        assert!(inks.is_empty(), "calculator keys and value stay white");
    }
}
