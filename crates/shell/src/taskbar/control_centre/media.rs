//! The stacked media card.
//!
//! The card height, artwork, control targets, progress height and surface all
//! come from the media tokens; the card radius follows the theme's tile radius
//! and the progress colours follow the slider fill and track tokens. An empty
//! or unavailable session says "Nothing playing", hides artist and time,
//! paints the controls at the disabled ink with no hit region or focus, and
//! keeps the progress line at zero.

use openotch_platform::media::MediaCommand;
use openotch_ui::haze_tokens;
use openotch_ui::icons;
use openotch_ui::rune::{Drag, El, Key, KeyEvent, Phase, SurfaceFit, Tx, col, el, icon, row, text};
use openotch_ui::slider::MEDIA_PILL_HEIGHT;
use openotch_ui::theme::{BarTokens, PanelTokens};
use openotch_ui::tokens;

use crate::media::format_position;

use super::super::BarState;

/// The media card with artwork, text, transport controls and progress.
pub(super) fn media_card(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let media = &state.tray.media;
    let empty = !media.available || media.title.is_empty();
    let card = &panel.media;
    let quick = &panel.quick;
    let haze = super::haze::is_haze(panel);
    let title_ink = if haze {
        haze_tokens::TEXT_PRIMARY
    } else {
        bar.text
    };
    let meta_ink = if haze {
        haze_tokens::TEXT_SECONDARY
    } else {
        bar.text_secondary
    };
    let fraction = if empty || media.duration_secs == 0 {
        0.0
    } else {
        let fraction = media.position_secs as f32 / media.duration_secs as f32;
        if fraction.is_finite() {
            fraction.clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    let artwork = artwork(state, bar, panel, empty);
    let mut info = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(tokens::BAR_LABEL_GAP)
        .justify_center();
    if empty {
        info = info.child(
            text(String::from("Nothing playing"))
                .font(panel.media_title_text)
                .color(meta_ink)
                .truncate(),
        );
    } else {
        let time = format_position(media.position_secs, media.duration_secs);
        info = info
            .child(
                text(media.title.clone())
                    .font(panel.media_title_text)
                    .color(title_ink)
                    .truncate(),
            )
            .child(if card.show_time {
                row()
                    .w_full()
                    .items_center()
                    .gap(card.info_gap)
                    .child(
                        text(media.artist.clone())
                            .font(panel.meta_text)
                            .color(meta_ink)
                            .grow(1.0)
                            .min_w(0.0)
                            .truncate(),
                    )
                    .child(
                        text(time)
                            .font(quick.time_text)
                            .color(bar.text_secondary)
                            .truncate(),
                    )
            } else {
                row().w_full().items_center().child(
                    text(media.artist.clone())
                        .font(panel.meta_text)
                        .color(meta_ink)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
            });
    }
    let seekable = !empty && media.duration_secs > 0;
    info = info.child(progress(bar, panel, fraction, seekable));
    let mut media_card = row()
        .w_full()
        .h(card.card_h)
        .key("control-media")
        .radius(if haze {
            haze_tokens::CARD_RADIUS
        } else {
            quick.tile_radius
        })
        .fill(if haze {
            haze_tokens::GLASS_CARD
        } else {
            card.surface
        });
    if haze {
        media_card = media_card.border(tokens::CARD_BORDER_WIDTH, haze_tokens::HAIRLINE);
    }
    media_card
        .px(card.padding)
        .gap(card.gap)
        .items_center()
        .role("group")
        .label_static(if empty {
            "Nothing playing"
        } else {
            "Now playing"
        })
        .child(artwork)
        .child(info)
        .child(controls(state, bar, panel, empty))
}

/// The 48 pt rounded cover, or the raised music tile when no art exists.
fn artwork(state: &BarState, bar: &BarTokens, panel: &PanelTokens, empty: bool) -> El {
    let card = &panel.media;
    let art = el()
        .size(card.art, card.art)
        .key("control-media-art")
        .radius(card.art_r)
        .clip_rounded(card.art_r);
    if !empty && let Some(pixels) = &state.tray.media_art {
        art.child(
            el().key("control-media-art-pixels")
                .w_full()
                .h_full()
                .pixels_fit(pixels, SurfaceFit::Fill),
        )
    } else {
        art.fill(if super::haze::is_haze(panel) {
            haze_tokens::GLASS_CARD_STRONG
        } else {
            panel.state_hover
        })
        .center()
        .child(icon(&icons::MUSIC, card.art_glyph).color(
            if super::haze::is_haze(panel) {
                haze_tokens::TEXT_SECONDARY
            } else {
                bar.text_secondary
            },
        ))
    }
}

/// Previous, play/pause and next controls.
fn controls(state: &BarState, bar: &BarTokens, panel: &PanelTokens, empty: bool) -> El {
    let media = &state.tray.media;
    let enabled = !empty;
    let (play_glyph, play_label) = if media.playing && enabled {
        (&icons::PAUSE, "Pause")
    } else {
        (&icons::PLAY, "Play")
    };
    row()
        .gap(panel.media.controls_gap)
        .items_center()
        .child(media_button(
            bar,
            panel,
            "control-media-prev",
            "Previous track",
            &icons::PREVIOUS,
            panel.media.action,
            panel.media.action_glyph,
            enabled,
            MediaCommand::Previous,
        ))
        .child(media_button(
            bar,
            panel,
            "control-media-play",
            play_label,
            play_glyph,
            panel.media.play,
            panel.media.play_glyph,
            enabled,
            MediaCommand::TogglePlayPause,
        ))
        .child(media_button(
            bar,
            panel,
            "control-media-next",
            "Next track",
            &icons::NEXT,
            panel.media.action,
            panel.media.action_glyph,
            enabled,
            MediaCommand::Next,
        ))
}

/// One circular transport target; disabled means 38% ink, no hit and no focus.
// The button receives its key, label, glyph, size, ink state and command.
#[allow(clippy::too_many_arguments)]
fn media_button(
    bar: &BarTokens,
    panel: &PanelTokens,
    key: &'static str,
    label: &'static str,
    glyph: &'static openotch_ui::rune::Icon,
    size: f32,
    glyph_size: f32,
    enabled: bool,
    command: MediaCommand,
) -> El {
    let ink = if super::haze::is_haze(panel) {
        if enabled {
            haze_tokens::TEXT_PRIMARY
        } else {
            haze_tokens::TEXT_FAINT
        }
    } else if enabled {
        bar.text
    } else {
        bar.text.alpha(panel.disabled_alpha)
    };
    let mut target = el()
        .size(size, size)
        .key(key)
        .radius(size / 2.0)
        .center()
        .role("button")
        .label_static(label)
        .help(label)
        .focusable(enabled)
        .child(icon(glyph, glyph_size).color(ink));
    if enabled {
        target = target
            .hit()
            .hover(panel.state_hover)
            .hover_motion(bar.hover_motion, bar.hover_motion)
            .press_scale(tokens::PRESS_SCALE)
            .press_motion(bar.press_motion, bar.press_motion)
            .on_press(move |s: &mut BarState| send_media(s, command));
    }
    target
}

/// The token progress line: slider fill over the slider track at pos / dur.
///
/// A seekable track is a slider target: a horizontal drag positions the seek
/// in basis points; Left/Right step the current position by five percent. An
/// empty or zero-duration track keeps the static line with no hit or focus.
fn progress(_bar: &BarTokens, panel: &PanelTokens, fraction: f32, seekable: bool) -> El {
    let height = panel.media.progress.max(MEDIA_PILL_HEIGHT);
    let haze = super::haze::is_haze(panel);
    let mut track = row()
        .w_full()
        .h(height)
        .key("control-media-progress")
        .gap(0.0)
        .radius(height / 2.0)
        .clip_rounded(height / 2.0)
        .fill(if haze {
            haze_tokens::TRACK
        } else {
            panel.quick.slider_track
        });
    if fraction > 0.0 {
        track = track.child(
            el().key("control-media-progress-fill")
                .h(height)
                .grow(fraction)
                .radius(height / 2.0)
                .fill(panel.quick.slider_fill),
        );
    }
    if fraction < 1.0 {
        track = track.child(el().h(height).grow(1.0 - fraction));
    }
    if seekable {
        let current = fraction.clamp(0.0, 1.0);
        track = track
            .hit()
            .focusable(true)
            .role("slider")
            .label_static("Playback position")
            .help("Seek")
            .on_key(move |s: &mut BarState, event: &KeyEvent, _tx: &mut Tx| {
                seek_key(s, event, current)
            })
            .on_drag(|s: &mut BarState, drag: &mut Drag, _tx: &mut Tx| {
                if matches!(drag.phase, Phase::Up) && !drag.cancelled() {
                    let fraction = if drag.w.is_finite() && drag.w > 0.0 {
                        (drag.x / drag.w).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    send_media(
                        s,
                        MediaCommand::SeekTo {
                            fraction_bp: basis_points(fraction),
                        },
                    );
                }
            });
    }
    track
}

/// Convert a clamped `0.0..=1.0` fraction to the seek command's basis points.
fn basis_points(fraction: f32) -> u16 {
    if !fraction.is_finite() {
        return 0;
    }
    (fraction.clamp(0.0, 1.0) * 10_000.0).round() as u16
}

/// Step a seek by five percent on Left/Down or Right/Up.
fn seek_key(state: &mut BarState, event: &KeyEvent, fraction: f32) -> bool {
    let next = match event.key {
        Key::Left | Key::Down => (fraction - 0.05).clamp(0.0, 1.0),
        Key::Right | Key::Up => (fraction + 0.05).clamp(0.0, 1.0),
        _ => return false,
    };
    send_media(
        state,
        MediaCommand::SeekTo {
            fraction_bp: basis_points(next),
        },
    );
    true
}

/// Forward one transport command and report an honest failure notice.
pub(super) fn send_media(state: &mut BarState, command: MediaCommand) {
    if state.tray.send_media(command) {
        return;
    }
    let notice = if state.tray.media_tx.is_none() {
        "Media controls are unavailable in this run"
    } else {
        "The media worker has stopped"
    };
    state.notice = Some(String::from(notice));
}
