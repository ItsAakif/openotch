//! The Media tab: album art, track text, progress styles, seek and transport.

use openotch_ui::rune::tok::{motion, type_};
use openotch_ui::rune::{Color, El, Phase, col, el, icon, row, text};
use openotch_ui::theme::Theme;
use openotch_ui::{components, icons, icons_material, ios_tokens, tokens};

use super::themed_glyph;

use openotch_platform::media::MediaCommand;

use crate::config::ProgressStyle;
use crate::notch::NotchState;

use super::{empty_state, footer_hint};

/// The Media tab: an 88 pt album placeholder, track text, progress and transport.
pub(super) fn panel(state: &NotchState) -> El {
    if !state.media.available {
        let palette = state.palette();
        let tint = ios_tokens::neutral_tint(
            state.theme,
            tokens::ACCENT_PURPLE,
            palette.outline_secondary,
        );
        return empty_state(
            state,
            themed_glyph(state, &icons_material::MUSIC, &icons::MUSIC),
            tint,
            "Nothing playing",
            "Play something in any app",
        );
    }

    let scrub = scrub_target(state);
    let fraction = match scrub {
        Some(fraction) => fraction,
        None => components::progress_fraction(state.media.position_secs, state.media.duration_secs),
    };
    let knob = if scrub.is_some() {
        tokens::PROGRESS_KNOB_SCRUB
    } else {
        match state.media_progress {
            ProgressStyle::Slim => tokens::PROGRESS_KNOB_SLIM,
            ProgressStyle::Line | ProgressStyle::Segments => tokens::PROGRESS_KNOB_SIZE,
        }
    };
    let position_label = match scrub {
        Some(fraction) => state.media.position_label_at(fraction),
        None => state.media.position_label(),
    };
    row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::PANEL_GAP)
        .items_center()
        .child(media_art(state))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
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
                .child(media_progress(state, fraction, knob))
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(
                            text(position_label)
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
                                    themed_glyph(
                                        state,
                                        &icons_material::PREVIOUS,
                                        &icons::PREVIOUS,
                                    ),
                                    "Previous",
                                    MediaCommand::Previous,
                                ))
                                .child(media_toggle_button(state))
                                .child(media_command_button(
                                    "media-next",
                                    themed_glyph(state, &icons_material::NEXT, &icons::NEXT),
                                    "Next",
                                    MediaCommand::Next,
                                )),
                        ),
                ),
        )
}

/// The Media progress bar with an out-of-flow 26 pt drag target.
///
/// The target spans the 8 pt gaps above and below the 10 pt bar, so the
/// surrounding layout and every existing snapshot stay unchanged. Scrubbing is
/// wired only when the session is seekable; otherwise the same static bar is
/// drawn, with no input.
fn media_progress(state: &NotchState, fraction: f32, knob: f32) -> El {
    let width = tokens::MEDIA_PROGRESS_WIDTH;
    let accent = state.palette().accent;
    let bar = match state.media_progress {
        ProgressStyle::Line => components::progress_bar(fraction, width, accent, knob),
        ProgressStyle::Segments => progress_segments(fraction, width, accent, knob),
        ProgressStyle::Slim => progress_slim(fraction, width, accent, knob),
    };
    let body = el().w(width).h(tokens::PROGRESS_KNOB_SIZE).child(bar);
    let offset = (tokens::PROGRESS_KNOB_SIZE - tokens::PROGRESS_HIT_HEIGHT) / 2.0;
    let mut hit = el()
        .key("media-progress-hit")
        .w(tokens::MEDIA_PROGRESS_WIDTH)
        .h(tokens::PROGRESS_HIT_HEIGHT)
        .absolute(0.0, offset);
    if state.media.available && state.media.duration_secs > 0 {
        hit = hit.on_drag(|s: &mut NotchState, d, _tx| {
            let fraction = scrub_fraction(d.x, d.w);
            match d.phase {
                Phase::Down | Phase::Move => {
                    if s.media.available && s.media.duration_secs > 0 {
                        s.media_scrub = Some(fraction);
                    }
                }
                Phase::Up => {
                    // Escape, a lost focus or a pointer taken away is a
                    // cancel; never leave a stale scrub behind.
                    if d.cancelled() || !s.media.available || s.media.duration_secs == 0 {
                        s.media_scrub = None;
                        return;
                    }
                    // The optimistic position keeps the label at the target
                    // until the worker's snapshot replaces it.
                    s.media.position_secs = s.media.position_at(fraction);
                    s.media_scrub = Some(fraction);
                    let fraction_bp = fraction_to_basis_points(fraction);
                    match &s.media_tx {
                        Some(tx) => {
                            // The worker answers every command with one
                            // snapshot that ends the scrub; a closed channel
                            // has no answer, so drop it now.
                            if tx.send(MediaCommand::SeekTo { fraction_bp }).is_err() {
                                s.media_scrub = None;
                            }
                        }
                        None => s.media_scrub = None,
                    }
                }
            }
        });
    }
    // An unseekable bar keeps the same static track; the target exists for tests
    // and for a stable key, but takes no input because it has no handler.
    body.child(hit)
}

/// The six-block segmented media progress bar.
///
/// The blocks keep the 4 pt track height and the caller's knob, so the 26 pt
/// hit band and the 10 pt body stay identical to the Line style. Filled blocks
/// take the state accent; the rest stay on the neutral track token.
fn progress_segments(fraction: f32, width: f32, accent: Color, knob: f32) -> El {
    let height = tokens::PROGRESS_KNOB_SIZE;
    let block_height = tokens::PROGRESS_HEIGHT;
    let track_y = (height - block_height) / 2.0;
    let count = tokens::PROGRESS_SEGMENTS;
    let gap = tokens::PROGRESS_SEGMENT_GAP;
    let block_width = ((width - gap * (count.saturating_sub(1)) as f32) / count as f32).max(0.0);
    let filled = filled_segments(fraction, count);
    let knob_x =
        (width * clamp_progress(fraction) - knob / 2.0).clamp(0.0, (width - knob).max(0.0));
    let knob_y = (height - knob) / 2.0;
    let mut bar = el().w(width).h(height);
    for index in 0..count {
        let x = index as f32 * (block_width + gap);
        bar = bar.child(
            el().w(block_width)
                .h(block_height)
                .radius(tokens::PROGRESS_RADIUS)
                .fill(if index < filled {
                    accent
                } else {
                    tokens::TRACK
                })
                .absolute(x, track_y),
        );
    }
    bar.child(
        el().size(knob, knob)
            .radius(knob / 2.0)
            .fill(accent)
            .absolute(knob_x, knob_y),
    )
}

/// The slim media progress bar: a 2 pt track with an 8 pt knob.
///
/// It shares the 10 pt body and 26 pt hit band with the Line and Segments
/// styles, so switching style never moves the surrounding layout.
fn progress_slim(fraction: f32, width: f32, accent: Color, knob: f32) -> El {
    let height = tokens::PROGRESS_KNOB_SIZE;
    let track_height = tokens::PROGRESS_SLIM_HEIGHT;
    let track_y = (height - track_height) / 2.0;
    let knob_x =
        (width * clamp_progress(fraction) - knob / 2.0).clamp(0.0, (width - knob).max(0.0));
    let knob_y = (height - knob) / 2.0;
    el().w(width)
        .h(height)
        .child(
            row()
                .w(width)
                .h(track_height)
                .radius(track_height / 2.0)
                .fill(tokens::TRACK)
                .absolute(0.0, track_y)
                .child(
                    el().w(width * clamp_progress(fraction))
                        .h_full()
                        .radius(track_height / 2.0)
                        .fill(accent)
                        .frame_motion(motion::SNAPPY),
                ),
        )
        .child(
            el().size(knob, knob)
                .radius(knob / 2.0)
                .fill(accent)
                .absolute(knob_x, knob_y),
        )
}

/// The number of filled blocks for a segmented bar at `fraction`.
///
/// The fraction clamps to `0.0..=1.0` and rounds to the nearest block, so the
/// bar advances at each half-block boundary instead of only at exact sixths.
#[must_use]
pub(super) fn filled_segments(fraction: f32, count: usize) -> usize {
    if count == 0 {
        return 0;
    }
    (clamp_progress(fraction) * count as f32)
        .round()
        .min(count as f32) as usize
}

/// Clamp a progress fraction to `0.0..=1.0`, treating NaN as zero.
fn clamp_progress(fraction: f32) -> f32 {
    if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// The clamped scrub fraction to draw, or `None` when the session is unseekable.
fn scrub_target(state: &NotchState) -> Option<f32> {
    if !state.media.available || state.media.duration_secs == 0 {
        return None;
    }
    state.media_scrub.map(|fraction| {
        if fraction.is_finite() {
            fraction.clamp(0.0, 1.0)
        } else {
            0.0
        }
    })
}

/// Map a horizontal drag on the media bar to a clamped `0.0..=1.0` fraction.
///
/// `x == 0` is the start and `x == width` is the end. A zero or non-finite
/// width, or a non-finite position, reads as the start.
#[must_use]
pub(super) fn scrub_fraction(x: f32, width: f32) -> f32 {
    if !x.is_finite() || !width.is_finite() || width <= 0.0 {
        return 0.0;
    }
    (x / width).clamp(0.0, 1.0)
}

/// Convert a clamped `0.0..=1.0` fraction to the seek command's basis points.
#[must_use]
pub(super) fn fraction_to_basis_points(fraction: f32) -> u16 {
    let fraction = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    (fraction * 10_000.0).round() as u16
}

/// The Media footer hint: the ambient now-playing state.
pub(super) fn footer(state: &NotchState) -> El {
    let status = if state.media.playing {
        "Playing"
    } else if state.media.available {
        "Paused"
    } else {
        "Idle"
    };
    footer_hint()
        .child(
            text("Now playing")
                .font(tokens::STATUS_TEXT)
                .color(tokens::TEXT_SECONDARY),
        )
        .child(
            text(status)
                .font(tokens::STATUS_TEXT)
                .color(tokens::TEXT_SECONDARY),
        )
}

/// The 88 pt album tile: real uploaded artwork when present, otherwise the
/// blue-to-purple gradient placeholder with a music glyph.
fn media_art(state: &NotchState) -> El {
    let palette = state.palette();
    if let Some(art) = &state.art {
        let art = art
            .el()
            .key("media-art")
            .size(tokens::MEDIA_ART_SIZE, tokens::MEDIA_ART_SIZE)
            .radius(tokens::MEDIA_ART_RADIUS)
            .clip_rounded(tokens::MEDIA_ART_RADIUS);
        return if palette.no_border {
            art
        } else {
            art.border(tokens::CARD_BORDER_WIDTH, tokens::CARD_BORDER)
        };
    }
    let ios = state.theme == Theme::Ios;
    let placeholder = el()
        .key("media-art")
        .size(tokens::MEDIA_ART_SIZE, tokens::MEDIA_ART_SIZE)
        .radius(tokens::MEDIA_ART_RADIUS)
        .fill(palette.hover);
    let placeholder = if ios {
        placeholder
    } else {
        let gradient_start = if palette.no_border {
            palette.accent
        } else {
            tokens::ACCENT_BLUE
        };
        placeholder.gradient(gradient_start, tokens::ACCENT_PURPLE)
    };
    let placeholder = if palette.no_border {
        placeholder
    } else {
        placeholder.border(tokens::CARD_BORDER_WIDTH, tokens::CARD_BORDER)
    };
    let glyph_ink =
        ios_tokens::neutral_tint(state.theme, palette.outline, palette.outline_secondary);
    placeholder.child(
        icon(
            themed_glyph(state, &icons_material::MUSIC, &icons::MUSIC),
            tokens::MEDIA_ART_GLYPH,
        )
        .color(glyph_ink),
    )
}

/// One icon-only transport button.
fn media_command_button(
    key: &'static str,
    glyph: &'static openotch_ui::rune::Icon,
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
        .press_scale(tokens::PRESS_SCALE)
}

/// The play/pause control, which keeps its visible action word beside the glyph.
fn media_toggle_button(state: &NotchState) -> El {
    let palette = state.palette();
    let (glyph, label) = if state.media.playing {
        (
            themed_glyph(state, &icons_material::PAUSE, &icons::PAUSE),
            "Pause",
        )
    } else {
        (
            themed_glyph(state, &icons_material::PLAY, &icons::PLAY),
            "Play",
        )
    };
    let mut button = if palette.no_border {
        row()
            .min_h(tokens::MATERIAL_CHIP_HEIGHT)
            .px(tokens::BUTTON_PILL_PADDING)
            .gap(tokens::CHIP_LABEL_GAP)
            .radius(tokens::MATERIAL_CHIP_RADIUS)
            .fill(palette.selected)
            .center()
    } else {
        components::pill_icon_text(glyph, label, false)
    };
    button = button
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
        .press_scale(tokens::PRESS_SCALE);
    if palette.no_border {
        button
            .child(icon(glyph, tokens::ICON_SIZE).color(palette.on_selected))
            .child(
                text(label)
                    .font(tokens::PILL_TEXT)
                    .color(palette.on_selected),
            )
    } else {
        button
    }
}
