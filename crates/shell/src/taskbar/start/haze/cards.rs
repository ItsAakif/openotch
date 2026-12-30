//! Haze Start top cards: the hero clock and now-playing cards.
//!
//! Layout and radii follow PixelPerch's MIT-licensed Start (`draw::draw_hero`,
//! `draw::draw_now`, `docs/pictures/start.png`).

use std::f32::consts::PI;

use openotch_platform::media::MediaCommand;
use openotch_ui::rune::{Color, El, SurfaceFit, col, el, icon, row, text};
use openotch_ui::theme::BarTokens;
use openotch_ui::{icons, tokens};

use super::palette::*;
use crate::taskbar::BarState;

/// The hero clock card: greeting, clock, date and a stylised ridge landscape.
pub(super) fn hero(state: &BarState, width: f32) -> El {
    let clock = if !state.clock_ampm.is_empty() {
        state.clock_ampm.clone()
    } else if !state.clock_label.is_empty() {
        state.clock_label.clone()
    } else {
        String::from("--:--")
    };
    // The PixelPerch hero's soft ridge landscape: layered rounded hills clipped
    // by the card radius and painted under the text.
    col()
        .key("start-hero")
        .grow(1.0)
        .h(TOP_ROW_H)
        .radius(CARD_RADIUS)
        .clip_rounded(CARD_RADIUS)
        .fill(HERO_TOP)
        .linear_gradient(PI, [(0.0, HERO_TOP), (0.48, HERO_MID), (1.0, HERO_BOTTOM)])
        .padding(12.0)
        .gap(0.0)
        .role("group")
        .label_static("Clock and date")
        .child(hill(
            -46.0,
            44.0,
            width * 0.86,
            92.0,
            HILL_FAR_TOP,
            HILL_FAR_BOTTOM,
        ))
        .child(hill(
            width * 0.52,
            52.0,
            width * 0.62,
            82.0,
            HILL_FAR_TOP,
            HILL_FAR_BOTTOM,
        ))
        .child(hill(
            -22.0,
            62.0,
            width * 0.72,
            78.0,
            HILL_MID_TOP,
            HILL_MID_BOTTOM,
        ))
        .child(hill(
            width * 0.36,
            68.0,
            width * 0.78,
            72.0,
            HILL_MID_TOP,
            HILL_MID_BOTTOM,
        ))
        .child(hill(
            width * 0.08,
            80.0,
            width * 0.9,
            60.0,
            HILL_NEAR_TOP,
            HILL_NEAR_BOTTOM,
        ))
        .child(
            text(super::greeting_line(state))
                .key("start-greeting")
                .font(HERO_GREETING)
                .color(HERO_TEXT.alpha(0.92))
                .truncate(),
        )
        .child(
            text(clock)
                .key("start-clock")
                .font(HERO_CLOCK)
                .color(HERO_TEXT)
                .truncate(),
        )
        .child(el().grow(1.0))
        .child(
            text(state.date_label.clone())
                .key("start-date")
                .font(HERO_DATE)
                .color(HERO_TEXT.alpha(0.85))
                .truncate(),
        )
}

/// One rounded ridge silhouette inside the hero card.
fn hill(left: f32, top: f32, width: f32, height: f32, top_color: Color, bottom_color: Color) -> El {
    el().absolute(left, top)
        .w(width.max(1.0))
        .h(height.max(1.0))
        .radius(height.max(1.0) / 2.0)
        .fill(top_color)
        .gradient(top_color, bottom_color)
}

/// The now-playing card: circular album art or moon, track, artist, transport.
pub(super) fn now_playing(state: &BarState, bar: &BarTokens) -> El {
    let media = &state.tray.media;
    let empty = !media.available || media.title.is_empty();
    let card = col()
        .key("start-now")
        .w(NOW_W)
        .h(TOP_ROW_H)
        .radius(CARD_RADIUS)
        .clip_rounded(CARD_RADIUS)
        .fill(NOW_BOTTOM)
        .linear_gradient(PI, [(0.0, NOW_TOP), (0.55, NOW_BOTTOM), (1.0, NOW_DEEP)])
        .border_gradient(1.0, RIM_TOP, RIM_BOTTOM)
        .padding(10.0)
        .gap(0.0)
        .role("group")
        .label_static(if empty {
            "Nothing playing"
        } else {
            "Now playing"
        });
    if empty {
        let art = el()
            .size(28.0, 28.0)
            .radius(14.0)
            .fill(CHIP_NEUTRAL_TOP)
            .border(1.0, CHIP_NEUTRAL_RIM)
            .center()
            .child(icon(&icons::MUSIC, 14.0).color(HERO_TEXT.alpha(0.8)));
        return card
            .child(row().w_full().justify_center().child(art))
            .child(el().grow(1.0))
            .child(
                text(String::from("Nothing playing"))
                    .key("start-now-title")
                    .font(NOW_TITLE)
                    .color(HERO_TEXT)
                    .truncate(),
            )
            .child(
                text(String::from("Open a player to see it here"))
                    .key("start-now-artist")
                    .font(NOW_ARTIST)
                    .color(HERO_TEXT.alpha(0.72))
                    .truncate(),
            );
    }
    let art = match &state.tray.media_art {
        Some(pixels) => el()
            .size(28.0, 28.0)
            .radius(14.0)
            .clip_rounded(14.0)
            .fill(MOON_BOTTOM)
            .child(el().w_full().h_full().pixels_fit(pixels, SurfaceFit::Fill)),
        None => el()
            .size(28.0, 28.0)
            .radius(14.0)
            .fill(MOON_BOTTOM)
            .gradient(MOON_TOP, MOON_BOTTOM)
            .border(1.0, RIM_TOP),
    };
    let (play_glyph, play_label) = if media.playing {
        (&icons::PAUSE, "Pause")
    } else {
        (&icons::PLAY, "Play")
    };
    card.child(
        row()
            .key("start-now-art")
            .w_full()
            .justify_center()
            .child(art),
    )
    .child(
        text(media.title.clone())
            .key("start-now-title")
            .font(NOW_TITLE)
            .color(HERO_TEXT)
            .truncate(),
    )
    .child(
        text(media.artist.clone())
            .key("start-now-artist")
            .font(NOW_ARTIST)
            .color(HERO_TEXT.alpha(0.78))
            .truncate(),
    )
    .child(el().grow(1.0))
    .child(
        row()
            .w_full()
            .h(22.0)
            .gap(6.0)
            .items_center()
            .child(media_button(
                bar,
                "start-media-prev",
                "Previous track",
                &icons::PREVIOUS,
                20.0,
                10.0,
                HOVER,
                HERO_TEXT,
                MediaCommand::Previous,
            ))
            .child(media_button(
                bar,
                "start-media-play",
                play_label,
                play_glyph,
                22.0,
                11.0,
                NOW_PLAY,
                NOW_PLAY_INK,
                MediaCommand::TogglePlayPause,
            ))
            .child(media_button(
                bar,
                "start-media-next",
                "Next track",
                &icons::NEXT,
                20.0,
                10.0,
                HOVER,
                HERO_TEXT,
                MediaCommand::Next,
            )),
    )
}

/// One round transport button inside the now-playing card.
#[allow(clippy::too_many_arguments)]
fn media_button(
    bar: &BarTokens,
    key: &'static str,
    label: &'static str,
    glyph: &'static openotch_ui::rune::Icon,
    size: f32,
    glyph_size: f32,
    fill: Color,
    ink: Color,
    command: MediaCommand,
) -> El {
    el().size(size, size)
        .key(key)
        .radius(size / 2.0)
        .fill(fill)
        .center()
        .hit()
        .role("button")
        .label_static(label)
        .help(label)
        .focusable(true)
        .hover(HOVER)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .focus_ring(FOCUS_RING, 0.0, tokens::HAZE_ACCENT)
        .on_press(move |s: &mut BarState| send_media(s, command))
        .child(icon(glyph, glyph_size).color(ink))
}

/// Forward one transport command and report an honest failure notice.
fn send_media(state: &mut BarState, command: MediaCommand) {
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
