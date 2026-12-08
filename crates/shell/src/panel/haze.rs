//! The Haze bento panel: a grain page, a segmented power row, one bento content
//! band and the labelled tab rail along the bottom.
//!
//! The skin follows the Haze reference: the power row sits above the band and
//! the shaded rail is the footer. Controls takes the band as two live rows - a
//! wide slider beside three icon tiles each - while every other tab keeps the
//! 4 x 2 grid of 107 x 57 pt squircle tiles. Every tile shares one 12 pt gap, a
//! continuous 16 pt squircle and the Material/Haze light model: a subtle top-lit
//! gradient, a 1 pt inset crown light and a soft inner bottom shadow. The
//! calculator drops the power row so its five 32 pt key rows still fit. Every
//! action is wired to the same state the other skins use; the skin only changes
//! the geometry and the Haze token set.

use std::time::Duration;

use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{Color, El, Icon, col, el, icon, row, text};
use openotch_ui::{components, icons_haze, tokens};

use crate::calculator;
use crate::notch::{NotchState, PanelTab};

use super::haze_controls;
use super::haze_extra;

/// The number of 107 pt bento columns in the content band.
const BENTO_COLUMNS: u16 = 4;

/// The result of a bento tile spanning `columns` x `rows` cells.
///
/// A span includes the 12 pt gaps between its cells, so four columns measure
/// 464 pt and two rows measure 126 pt.
#[must_use]
pub(super) fn span_size(columns: u16, rows: u16) -> (f32, f32) {
    let columns = f32::from(columns.max(1));
    let rows = f32::from(rows.max(1));
    (
        columns * tokens::HAZE_TILE_WIDTH + (columns - 1.0) * tokens::HAZE_GAP,
        rows * tokens::HAZE_TILE_HEIGHT + (rows - 1.0) * tokens::HAZE_GAP,
    )
}

/// The content height of a tab: two bento rows, or the calculator's five keys.
fn content_height(panel: PanelTab) -> f32 {
    match panel {
        PanelTab::Calculator => {
            5.0 * tokens::HAZE_CALC_KEY_HEIGHT + 4.0 * tokens::HAZE_CALC_KEY_GAP
        }
        _ => span_size(BENTO_COLUMNS, 2).1,
    }
}

/// Add the shared Material/Haze light model to a sized and clipped tile.
///
/// The tile's fill relative to `base` becomes a subtle vertical gradient, and
/// two inset layers read as a natural edge: a 1 pt crown light along the top and
/// a soft inner shadow at the bottom. `continuous_corners` gives the fill Rune's
/// Apple-style curve instead of a circular arc.
#[must_use]
pub(super) fn bevel(tile: El, base: Color) -> El {
    super::lit_tile(tile, base)
}

/// One raised Haze tile with the measured radius, border and fill.
///
/// The light model sits inside the squircle clip and the content is drawn over
/// it, so the tile keeps a subtle physical edge without a hard outline.
#[must_use]
pub(super) fn bento(state: &NotchState, key: impl Into<String>, columns: u16, rows: u16) -> El {
    let base = state.palette().raised;
    bevel(bento_shell(state, key, columns, rows), base)
}

/// The unlit Haze tile shell, for controls that need their own fill.
fn bento_shell(state: &NotchState, key: impl Into<String>, columns: u16, rows: u16) -> El {
    let (width, height) = span_size(columns, rows);
    el().key(key)
        .size(width, height)
        .radius(tokens::HAZE_TILE_RADIUS)
        .clip_rounded(tokens::HAZE_TILE_RADIUS)
        .fill(state.palette().raised)
        .border(tokens::CARD_BORDER_WIDTH, tokens::HAZE_BORDER)
}

/// A full-band honest empty tile: an accent plate, a title and a hint.
#[must_use]
pub(super) fn empty(
    state: &NotchState,
    glyph: &'static Icon,
    title: impl Into<String>,
    hint: impl Into<String>,
) -> El {
    let palette = state.palette();
    bento(state, "haze-empty", BENTO_COLUMNS, 2).center().child(
        col()
            .items_center()
            .justify_center()
            .gap(tokens::CARD_GAP)
            .child(
                el().size(tokens::EMPTY_PLATE_SIZE, tokens::EMPTY_PLATE_SIZE)
                    .radius(tokens::EMPTY_PLATE_SIZE / 2.0)
                    .fill(palette.accent.alpha(tokens::CHIP_TINT_ALPHA))
                    .center()
                    .child(icon(glyph, tokens::EMPTY_PLATE_GLYPH).color(palette.accent)),
            )
            .child(
                text(title)
                    .font(tokens::HAZE_TILE_TITLE_TEXT)
                    .color(palette.outline),
            )
            .child(
                text(hint)
                    .font(tokens::HAZE_CAPTION_TEXT)
                    .color(palette.outline_secondary),
            ),
    )
}

/// One segmented power mode, inert until a real power port exists.
fn power_segment(state: &NotchState, key: &'static str, label: &'static str, selected: bool) -> El {
    let palette = state.palette();
    let (fill, color) = if selected {
        (palette.accent, tokens::PILL_INK)
    } else {
        (palette.raised, palette.outline_secondary)
    };
    bevel(
        el().key(key)
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .px(tokens::HAZE_POWER_PADDING)
            .radius(tokens::HAZE_POWER_RADIUS)
            .clip_rounded(tokens::HAZE_POWER_RADIUS)
            .fill(fill),
        fill,
    )
    .center()
    .role("button")
    .label_static(label)
    .checked(selected)
    .disabled(true)
    .child(text(label).font(tokens::HAZE_TILE_TITLE_TEXT).color(color))
}

/// The top segmented power row from the Haze reference.
///
/// It belongs to the Controls tab only. No power-mode port exists, so the three
/// segments stay visible but inert; Balanced keeps the accent selected fill so
/// the row reads as a control.
fn power_row(state: &NotchState) -> El {
    row()
        .key("haze-power")
        .w_full()
        .h(tokens::HAZE_POWER_HEIGHT)
        .gap(tokens::HAZE_POWER_GAP)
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

/// The Haze panel: the Controls power row, one bento content band and the
/// labelled tab rail along the bottom edge.
pub(super) fn view(state: &NotchState) -> El {
    let mut column = col()
        .key("haze-panel")
        .w_full()
        .h_full()
        .padding(tokens::HAZE_PANEL_PADDING)
        .pt(tokens::HAZE_PANEL_PADDING_TOP)
        .pb(tokens::HAZE_PANEL_PADDING)
        .gap(tokens::HAZE_SECTION_GAP);
    let height = content_height(state.panel);
    // Apps is a live list rather than a fixed bento band: it takes the whole
    // band between the padding and the rail so its scroll viewport is bounded
    // by the panel, not by one row of content.
    if state.panel == PanelTab::Apps {
        return column
            .child(content(state).w_full().grow(1.0).min_h(0.0))
            .child(super::haze_rail(state));
    }
    // Only Controls owns the power row. The other tabs centre their bento band
    // in the freed space and keep the rail on the bottom edge.
    let controls = state.panel == PanelTab::Controls;
    if controls {
        column = column.child(power_row(state));
    }
    let column = if controls || state.panel == PanelTab::Calculator {
        column.child(content(state).w_full().h(height))
    } else {
        column
            .child(el().grow(1.0).min_h(0.0))
            .child(content(state).w_full().h(height))
            .child(el().grow(1.0).min_h(0.0))
    };
    column.child(super::haze_rail(state))
}

/// The tab content. The simple tabs live here; the long-form tabs in
/// `haze_extra` keep this module small.
fn content(state: &NotchState) -> El {
    match state.panel {
        PanelTab::Timer => timer(state),
        PanelTab::Media => media(state),
        PanelTab::System => system(state),
        PanelTab::Controls => haze_controls::controls(state),
        PanelTab::Calculator => {
            calculator::view::<NotchState>(&state.calculator, state.palette().accent)
        }
        PanelTab::More => more(state),
        PanelTab::Apps => super::apps::panel(state),
        PanelTab::Clipboard
        | PanelTab::Links
        | PanelTab::Notifications
        | PanelTab::Shelf
        | PanelTab::Calls => haze_extra::content(state, state.panel),
    }
}

/// A tile-shaped action with a centred label.
fn action_tile(
    state: &NotchState,
    key: &'static str,
    columns: u16,
    rows: u16,
    label: &'static str,
    primary: bool,
) -> El {
    let palette = state.palette();
    let (fill, color) = if primary {
        (palette.selected, palette.on_selected)
    } else {
        (palette.raised, palette.outline)
    };
    bevel(bento_shell(state, key, columns, rows).fill(fill), fill)
        .hover(tokens::HAZE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
        .role("button")
        .label_static(label)
        .focusable(true)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(text(label).font(tokens::HAZE_TILE_TITLE_TEXT).color(color))
}

/// The Timer tab: a 2 x 2 countdown and two 2 x 1 actions.
fn timer(state: &NotchState) -> El {
    let palette = state.palette();
    let running = state.timer.is_running();
    let (label, hint) = if running {
        ("Pause", "Focus running")
    } else {
        ("Start", "25 minute focus")
    };
    let countdown = bento(state, "haze-timer-value-tile", 2, 2).center().child(
        col()
            .items_center()
            .justify_center()
            .gap(tokens::CARD_GAP)
            .child(
                text(state.timer.label())
                    .key("timer-value")
                    .font(tokens::HAZE_VALUE_TEXT)
                    .color(palette.outline),
            )
            .child(
                text(hint)
                    .font(tokens::HAZE_CAPTION_TEXT)
                    .color(palette.outline_secondary),
            ),
    );
    let toggle = action_tile(state, "timer-toggle", 2, 1, label, true).on_press_tx(
        |s: &mut NotchState, tx| {
            s.timer.toggle(tx.clock());
            tx.wake_after(Duration::ZERO);
        },
    );
    let reset = action_tile(state, "timer-reset", 2, 1, "Reset", false).on_press_tx(
        |s: &mut NotchState, tx| {
            s.timer.reset();
            tx.wake_after(Duration::ZERO);
        },
    );
    row()
        .w_full()
        .h_full()
        .gap(tokens::HAZE_GAP)
        .child(countdown)
        .child(col().gap(tokens::HAZE_GAP).child(toggle).child(reset))
}

/// The Media tab: the cover is the panel backdrop, and the content is one art
/// tile, the track, the boxy segmented progress and the transport.
///
/// This mirrors the iOS/Material media reader (art bleed, wash, scrim, artwork
/// tile) while the progress stays the Haze block bar with no round knob.
fn media(state: &NotchState) -> El {
    if !state.media.available {
        return empty(
            state,
            &icons_haze::MUSIC,
            "Nothing playing",
            "Play something in any app",
        );
    }
    let palette = state.palette();
    let fraction = state.media_scrub.unwrap_or_else(|| {
        components::progress_fraction(state.media.position_secs, state.media.duration_secs)
    });
    let status = row()
        .h(tokens::HAZE_CHIP_HEIGHT)
        .px(tokens::CONTROL_PADDING)
        .gap(tokens::TAB_DOT_GAP)
        .radius(tokens::HAZE_CHIP_HEIGHT / 2.0)
        .fill(tokens::PILL_INK.alpha(0.55))
        .items_center()
        .child(
            el().size(tokens::TAB_DOT_SIZE, tokens::TAB_DOT_SIZE)
                .radius(tokens::TAB_DOT_SIZE / 2.0)
                .fill(if state.media.playing {
                    palette.accent
                } else {
                    tokens::TEXT_FAINT
                }),
        )
        .child(
            text(if state.media.playing {
                "Playing"
            } else {
                "Paused"
            })
            .font(tokens::HAZE_CAPTION_TEXT)
            .color(tokens::TEXT_SECONDARY),
        );
    let track = col()
        .grow(1.0)
        .min_w(0.0)
        .justify_center()
        .gap(tokens::CARD_GAP)
        .child(
            row()
                .w_full()
                .items_end()
                .justify_between()
                .gap(tokens::CARD_GAP)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(tokens::TAB_DOT_GAP)
                        .child(
                            text(state.media.title.clone())
                                .key("media-title")
                                .w_full()
                                .font(tokens::HAZE_TILE_VALUE_TEXT)
                                .color(tokens::TEXT_PRIMARY)
                                .truncate(),
                        )
                        .child(
                            text(state.media.artist.clone())
                                .key("media-artist")
                                .w_full()
                                .font(tokens::HAZE_CAPTION_TEXT)
                                .color(tokens::TEXT_SECONDARY)
                                .truncate(),
                        ),
                )
                .child(status),
        )
        .child(segmented_progress(fraction, palette.accent))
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
                    text(if state.media.playing {
                        "Playing"
                    } else {
                        "Paused"
                    })
                    .font(tokens::HAZE_CAPTION_TEXT)
                    .color(tokens::TEXT_FAINT),
                ),
        )
        .child(
            row()
                .w_full()
                .h(tokens::CONTROL_HEIGHT)
                .gap(tokens::HAZE_GAP)
                .child(transport_button(
                    state,
                    "media-prev",
                    &icons_haze::PREVIOUS,
                    "Previous",
                    openotch_platform::media::MediaCommand::Previous,
                ))
                .child(media_toggle(state))
                .child(transport_button(
                    state,
                    "media-next",
                    &icons_haze::NEXT,
                    "Next",
                    openotch_platform::media::MediaCommand::Next,
                )),
        );
    row()
        .w_full()
        .h_full()
        .gap(tokens::HAZE_GAP)
        .items_center()
        .child(media_art(state))
        .child(track)
}

/// The boxy segmented media progress: equal blocks, no round knob.
fn segmented_progress(fraction: f32, accent: Color) -> El {
    let count = tokens::HAZE_PROGRESS_SEGMENTS;
    let filled = super::media::filled_segments(fraction, count);
    let mut bar = row()
        .key("media-progress")
        .w_full()
        .h(tokens::HAZE_PROGRESS_HEIGHT)
        .gap(tokens::HAZE_PROGRESS_GAP);
    for index in 0..count {
        bar = bar.child(
            el().grow(1.0)
                .min_w(0.0)
                .h_full()
                .radius(tokens::HAZE_PROGRESS_RADIUS)
                .fill(if index < filled {
                    accent
                } else {
                    tokens::HAZE_TRACK
                }),
        );
    }
    bar
}

/// The 88 pt art tile, or a raised placeholder with the Haze glyph.
fn media_art(state: &NotchState) -> El {
    let palette = state.palette();
    let size = tokens::HAZE_MEDIA_ART_SIZE;
    let tile = bevel(
        el().key("media-art")
            .size(size, size)
            .radius(tokens::HAZE_TILE_RADIUS)
            .clip_rounded(tokens::HAZE_TILE_RADIUS)
            .fill(palette.hover)
            .border(tokens::CARD_BORDER_WIDTH, tokens::HAZE_BORDER),
        palette.hover,
    );
    if let Some(art) = &state.art {
        return tile.child(art.el().size(size, size));
    }
    tile.center().child(
        col()
            .items_center()
            .gap(tokens::CARD_GAP)
            .child(icon(&icons_haze::MUSIC, tokens::HAZE_ART_GLYPH).color(palette.accent))
            .child(
                text("No artwork")
                    .font(tokens::HAZE_CAPTION_TEXT)
                    .color(palette.outline_secondary),
            ),
    )
}

/// One 32 pt transport button.
fn transport_button(
    state: &NotchState,
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
    command: openotch_platform::media::MediaCommand,
) -> El {
    let palette = state.palette();
    el().key(key)
        .grow(1.0)
        .min_w(0.0)
        .h(tokens::CONTROL_HEIGHT)
        .radius(tokens::CONTROL_RADIUS)
        .fill(tokens::TRANSPARENT)
        .hover(tokens::HAZE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
        .role("button")
        .label_static(label)
        .focusable(true)
        .on_press(move |s: &mut NotchState| {
            if let Some(tx) = &s.media_tx {
                let _ = tx.send(command);
            }
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(icon(glyph, tokens::HAZE_TILE_GLYPH).color(palette.outline))
}

/// The play/pause control with its action word.
fn media_toggle(state: &NotchState) -> El {
    let palette = state.palette();
    let (glyph, label) = if state.media.playing {
        (&icons_haze::PAUSE, "Pause")
    } else {
        (&icons_haze::PLAY, "Play")
    };
    row()
        .key("media-toggle")
        .grow(1.0)
        .min_w(0.0)
        .h(tokens::CONTROL_HEIGHT)
        .px(tokens::CONTROL_PADDING)
        .gap(tokens::TAB_DOT_GAP)
        .radius(tokens::CONTROL_RADIUS)
        .fill(palette.selected)
        .items_center()
        .justify_center()
        .role("button")
        .label_static(label)
        .focusable(true)
        .on_press(|s: &mut NotchState| {
            if let Some(tx) = &s.media_tx {
                let _ = tx.send(openotch_platform::media::MediaCommand::TogglePlayPause);
            }
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(icon(glyph, tokens::HAZE_TILE_GLYPH).color(palette.on_selected))
        .child(
            text(label)
                .font(tokens::HAZE_TILE_TITLE_TEXT)
                .color(palette.on_selected),
        )
}

/// The System tab: three 1 x 2 readouts and a live tile.
fn system(state: &NotchState) -> El {
    let mut row = row().w_full().h_full().gap(tokens::HAZE_GAP);
    for (key, label, value, glyph, tint) in [
        (
            "system-cpu",
            "CPU",
            state.system.cpu_label(),
            &icons_haze::CPU,
            tokens::ACCENT_BLUE,
        ),
        (
            "system-memory",
            "Memory",
            state.system.memory_label(),
            &icons_haze::MEMORY,
            tokens::ACCENT_PURPLE,
        ),
        (
            "system-battery",
            "Battery",
            state.system.battery_label(),
            &icons_haze::BATTERY,
            tokens::ACCENT_GREEN,
        ),
    ] {
        row = row.child(readout_tile(state, key, label, value, glyph, tint));
    }
    row.child(live_tile(state))
}

/// One 1 x 2 system readout: the glyph and label above the value.
fn readout_tile(
    state: &NotchState,
    key: &'static str,
    label: &'static str,
    value: String,
    glyph: &'static Icon,
    tint: Color,
) -> El {
    let palette = state.palette();
    bento(state, key, 1, 2)
        .padding(tokens::HAZE_TILE_PADDING)
        .child(
            col()
                .w_full()
                .h_full()
                .justify_between()
                .child(
                    row()
                        .gap(tokens::TAB_DOT_GAP)
                        .items_center()
                        .child(icon(glyph, tokens::HAZE_TILE_GLYPH).color(tint))
                        .child(
                            text(label)
                                .font(tokens::HAZE_CAPTION_TEXT)
                                .color(palette.outline_secondary),
                        ),
                )
                .child(
                    text(value)
                        .key(key)
                        .w_full()
                        .font(tokens::HAZE_SMALL_VALUE_TEXT)
                        .color(palette.outline)
                        .wrap(),
                ),
        )
}

/// The green live tile closes the System row.
fn live_tile(state: &NotchState) -> El {
    let palette = state.palette();
    bento(state, "system-live", 1, 2)
        .padding(tokens::HAZE_TILE_PADDING)
        .child(
            col()
                .w_full()
                .h_full()
                .justify_between()
                .child(
                    row()
                        .gap(tokens::TAB_DOT_GAP)
                        .items_center()
                        .child(
                            el().size(tokens::TAB_DOT_SIZE, tokens::TAB_DOT_SIZE)
                                .radius(tokens::TAB_DOT_SIZE / 2.0)
                                .fill(tokens::ACCENT_GREEN),
                        )
                        .child(
                            text("Live")
                                .font(tokens::HAZE_CAPTION_TEXT)
                                .color(tokens::ACCENT_GREEN),
                        ),
                )
                .child(
                    text("1 second")
                        .font(tokens::HAZE_CAPTION_TEXT)
                        .color(palette.outline_faint),
                ),
        )
}

/// The More drawer: eight 1 x 1 tool tiles in two 4-column rows.
fn more(state: &NotchState) -> El {
    let mut rows = col().w_full().h_full().gap(tokens::HAZE_GAP);
    for chunk in [
        ("more-timer", &icons_haze::TIMER, "Timer", PanelTab::Timer),
        (
            "more-clipboard",
            &icons_haze::CLIPBOARD,
            "Clipboard",
            PanelTab::Clipboard,
        ),
        ("more-media", &icons_haze::MUSIC, "Media", PanelTab::Media),
        (
            "more-system",
            &icons_haze::ACTIVITY,
            "System",
            PanelTab::System,
        ),
        (
            "more-controls",
            &icons_haze::SLIDERS,
            "Controls",
            PanelTab::Controls,
        ),
        (
            "more-calculator",
            &icons_haze::CALCULATOR,
            "Calculator",
            PanelTab::Calculator,
        ),
        ("more-links", &icons_haze::GLOBE, "Links", PanelTab::Links),
        ("more-apps", &icons_haze::MORE, "Apps", PanelTab::Apps),
    ]
    .chunks(4)
    {
        let mut row = row().w_full().gap(tokens::HAZE_GAP);
        for &(key, glyph, label, tab) in chunk {
            row = row.child(more_tile(state, key, glyph, label, tab));
        }
        rows = rows.child(row);
    }
    rows
}

/// One 1 x 1 tool tile that switches to its tab.
fn more_tile(
    state: &NotchState,
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
    tab: PanelTab,
) -> El {
    let palette = state.palette();
    bento(state, key, 1, 1)
        .hover(tokens::HAZE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .role("button")
        .label_static(label)
        .focusable(true)
        .on_press(move |s: &mut NotchState| s.panel = tab)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(
            col()
                .w_full()
                .h_full()
                .items_center()
                .justify_center()
                .gap(tokens::TAB_DOT_GAP)
                .child(icon(glyph, tokens::HAZE_TILE_GLYPH).color(palette.outline))
                .child(
                    text(label)
                        .font(tokens::HAZE_TILE_TITLE_TEXT)
                        .color(palette.outline),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use openotch_ui::rune::{Env, Runtime};
    use openotch_ui::theme::Theme;

    use openotch_platform::brightness::BrightnessSnapshot;
    use openotch_platform::radios::RadioSnapshot;

    use crate::audio::AudioState;

    #[test]
    fn the_bento_grid_uses_107_by_57_tiles_on_a_12_pt_grid() {
        assert_eq!(span_size(4, 1), (464.0, 57.0));
        assert_eq!(span_size(1, 2), (107.0, 126.0));
        assert_eq!(span_size(2, 2), (226.0, 126.0));
        assert_eq!(span_size(4, 2), (464.0, 126.0));
    }

    #[test]
    fn the_shared_ten_tab_rail_fits_the_464_pt_band() {
        let width = 10.0 * tokens::HAZE_NAV_WIDTH + 9.0 * tokens::HAZE_NAV_GAP;
        assert!(width <= 500.0 - 2.0 * tokens::HAZE_PANEL_PADDING);
    }

    #[test]
    fn the_reference_layout_puts_the_power_row_above_two_slider_rows_and_the_rail_below() {
        let mut runtime = Runtime::new(
            controls_state(),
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
        let power = find("haze-power");
        let brightness = find("brightness-slider");
        let volume = find("volume-slab");
        let clock = find("qs-clock");
        let rail = find("theme-rail");
        assert!(
            power[1] + power[3] < brightness[1],
            "the power row sits above the first slider row"
        );
        assert!(
            (brightness[1] + brightness[3] + tokens::HAZE_GAP - volume[1]).abs() < 0.5,
            "the two slider rows share one 12 pt gap"
        );
        assert!(
            rail[1] > volume[1] + volume[3],
            "the labelled rail is the bottom edge"
        );
        for key in ["brightness-slider", "volume-slab"] {
            let rect = find(key);
            assert!(
                (rect[2] - tokens::HAZE_SLIDER_WIDTH).abs() < 0.5
                    && (rect[3] - tokens::HAZE_TILE_HEIGHT).abs() < 0.5,
                "{key} must be the wide two-cell slider, got {rect:?}"
            );
        }
        for key in [
            "qs-wifi",
            "qs-bluetooth",
            "qs-clock",
            "qs-battery",
            "mute-toggle",
            "qs-focus",
        ] {
            let rect = find(key);
            assert!(
                (rect[2] - tokens::HAZE_CONTROL_TILE_WIDTH).abs() < 0.5
                    && (rect[3] - tokens::HAZE_TILE_HEIGHT).abs() < 0.5,
                "{key} must be one 84 x 57 icon tile, got {rect:?}"
            );
        }
        // Row 1 closes on Clock and row 2 on Volume, so both rows span the same
        // content band and no leftover cell is left over.
        let content_right = power[0] + power[2];
        assert!(
            (clock[0] + clock[2] - content_right).abs() < 0.5,
            "Clock closes the first row"
        );
        assert!(
            (volume[0] + volume[2] - content_right).abs() < 0.5,
            "Volume closes the second row"
        );
        assert!(
            (find("qs-battery")[0] - brightness[0]).abs() < 0.5,
            "both rows share the content left edge"
        );
        assert!(
            (find("qs-wifi")[0] - (brightness[0] + brightness[2] + tokens::HAZE_GAP)).abs() < 0.5,
            "the icon tiles sit one 12 pt gap after the slider"
        );
    }

    #[test]
    fn the_controls_sliders_fill_from_the_left_and_keep_honest_faces() {
        let state = controls_state();
        let palette = state.palette();
        let accent = palette.accent;
        let track = state.theme_tokens().slider_track();
        let mut runtime = Runtime::new(
            state,
            |state: &NotchState, _cx| view(state),
            (tokens::PANEL_WIDTH, tokens::PANEL_HEIGHT),
            Env::new(true, 1.0),
        );
        runtime.frame(0.0);
        let elements = runtime.elements();
        let element = |key: &str| {
            elements
                .iter()
                .find(|element| element.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("missing {key}"))
        };
        let find = |key: &str| element(key).rect;
        let text_of = |key: &str| element(key).text.clone();
        let brightness = find("brightness-slider");
        let brightness_fill = find("brightness-fill");
        assert!(
            (brightness_fill[0] - brightness[0]).abs() < 0.6,
            "the brightness fill starts at the left edge"
        );
        assert!(
            (brightness_fill[2] - brightness[2] * 0.8).abs() < 0.6,
            "the brightness fill is the reported 80%, got {}",
            brightness_fill[2]
        );
        assert!(
            (brightness_fill[3] - brightness[3]).abs() < 0.6,
            "the brightness fill keeps the full track height"
        );
        let volume = find("volume-slab");
        let volume_fill = find("volume-fill");
        assert!(
            (volume_fill[0] - volume[0]).abs() < 0.6,
            "the volume fill starts at the left edge"
        );
        assert!(
            (volume_fill[2] - volume[2] * 0.62).abs() < 0.6,
            "the volume fill is the live 62%, got {}",
            volume_fill[2]
        );
        assert_eq!(text_of("brightness-value").as_deref(), Some("80%"));
        assert_eq!(text_of("audio-volume").as_deref(), Some("62%"));
        // The dark grey empty track, the bright fill and the grey off tile.
        assert_eq!(
            element("brightness-slider").fill,
            track,
            "the empty track is a page-and-raised grey, never a pale accent tint"
        );
        assert_ne!(
            track, accent,
            "the empty track must not be the accent colour"
        );
        assert_eq!(element("brightness-fill").fill, accent);
        assert_eq!(element("qs-wifi").fill, accent, "Wi-Fi is a live tile");
        assert_eq!(
            element("qs-bluetooth").fill,
            palette.raised,
            "Bluetooth is off and keeps the raised surface"
        );
        assert_ne!(element("qs-wifi").fill, element("qs-bluetooth").fill);
        assert_eq!(element("qs-focus").fill, palette.raised);
        assert_eq!(
            element("brightness-value").text_color,
            Some(palette.outline),
            "the value is light ink on its page-coloured chip"
        );
        assert_eq!(element("audio-volume").text_color, Some(palette.outline));
        // The unported Focus tile and the off Bluetooth tile stay honest.
        assert!(
            elements
                .iter()
                .any(|element| element.text.as_deref() == Some("Unavailable")),
            "the Focus tile says Unavailable"
        );
        assert!(
            elements
                .iter()
                .any(|element| element.text.as_deref() == Some("Off")),
            "the Bluetooth tile shows Off"
        );
    }

    /// The scenes' Controls state: a live brightness, volume and radio set.
    fn controls_state() -> NotchState {
        NotchState {
            theme: Theme::Haze,
            panel: PanelTab::Controls,
            visibility: crate::notch::Visibility::Open,
            brightness: BrightnessSnapshot {
                percent: Some(80),
                supported: true,
                reason: None,
            },
            audio: AudioState {
                volume_percent: 62,
                muted: false,
                available: true,
                has_sample: true,
            },
            radios: RadioSnapshot {
                wifi: Some(true),
                bluetooth: Some(false),
                reason: None,
            },
            ..NotchState::default()
        }
    }
    #[test]
    fn every_tab_builds_a_haze_panel_with_the_shared_rail() {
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
        ] {
            let state = NotchState {
                theme: Theme::Haze,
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
                    .any(|element| element.key.as_deref() == Some("theme-rail")),
                "{panel:?} must draw the shared tab rail"
            );
            assert!(
                elements
                    .iter()
                    .any(|element| element.key.as_deref() == Some("haze-panel")),
                "{panel:?} must draw the Haze panel"
            );
        }
    }
}
