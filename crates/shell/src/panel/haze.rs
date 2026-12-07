//! The Haze bento panel: a flat page, raised 107 x 57 tiles and a boxy footer.
//!
//! The skin keeps the measured Fenn-inspired geometry: a 16 pt page gutter, a
//! 34 pt header, a 12 pt gap, a 4 x 2 bento grid of 107 x 57 pt tiles with 12 pt
//! gaps and 12 pt radii, then a 34 pt tab footer. The calculator drops the
//! header so its five 32 pt key rows fit the 172 pt content band. Every action
//! is wired to the same state the other skins use; the skin only changes the
//! geometry and the Haze token set.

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

/// One raised Haze tile with the measured radius, border and fill.
#[must_use]
pub(super) fn bento(state: &NotchState, key: impl Into<String>, columns: u16, rows: u16) -> El {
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
    title: &'static str,
    hint: &'static str,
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

/// The panel title for a tab, or `None` for the headerless calculator.
fn title(panel: PanelTab) -> Option<&'static str> {
    match panel {
        PanelTab::Timer => Some("Timer"),
        PanelTab::Clipboard => Some("Clipboard"),
        PanelTab::Media => Some("Media"),
        PanelTab::System => Some("System"),
        PanelTab::Controls => Some("Controls"),
        PanelTab::Calculator => None,
        PanelTab::More => Some("Tools"),
        PanelTab::Links => Some("Quick links"),
        PanelTab::Notifications => Some("Notifications"),
        PanelTab::Shelf => Some("Shelf"),
        PanelTab::Calls => Some("Calls"),
        PanelTab::Headphones => Some("Headphones"),
    }
}

/// The short right-hand status in the header. Static text keeps the view free
/// of formatting allocations.
fn status(state: &NotchState) -> &'static str {
    match state.panel {
        PanelTab::Timer => {
            if state.timer.is_running() {
                "Running"
            } else {
                "25 min"
            }
        }
        PanelTab::Clipboard => "Recent",
        PanelTab::Media => {
            if state.media.playing {
                "Playing"
            } else if state.media.available {
                "Paused"
            } else {
                "Idle"
            }
        }
        PanelTab::System => "Live",
        PanelTab::Controls => "Live",
        PanelTab::Calculator => "",
        PanelTab::More => "8 tools",
        PanelTab::Links => "Saved in memory",
        PanelTab::Notifications => "Bounded",
        PanelTab::Shelf => "Drop zone",
        PanelTab::Calls => "Local test",
        PanelTab::Headphones => "Not built",
    }
}

/// The 34 pt header: the tab name on the left and its status on the right.
fn header(state: &NotchState, title: &'static str) -> El {
    let palette = state.palette();
    row()
        .w_full()
        .h(tokens::HAZE_HEADER_HEIGHT)
        .items_center()
        .justify_between()
        .child(
            text(title)
                .font(tokens::HAZE_TITLE_TEXT)
                .color(palette.outline),
        )
        .child(
            text(status(state))
                .font(tokens::HAZE_CAPTION_TEXT)
                .color(palette.outline_faint),
        )
}

/// The Haze panel: header, one bento content band and the boxy tab footer.
pub(super) fn view(state: &NotchState) -> El {
    let mut column = col()
        .key("haze-panel")
        .w_full()
        .h_full()
        .padding(tokens::HAZE_PANEL_PADDING)
        .gap(tokens::HAZE_GAP);
    if let Some(title) = title(state.panel) {
        column = column.child(header(state, title));
    }
    let height = content_height(state.panel);
    column
        .child(content(state).w_full().h(height))
        .child(footer(state))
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
        PanelTab::Clipboard
        | PanelTab::Links
        | PanelTab::Notifications
        | PanelTab::Shelf
        | PanelTab::Calls
        | PanelTab::Headphones => haze_extra::content(state, state.panel),
    }
}

/// The tab that owns the footer selection: the four primary tools, or More for
/// every overflow tab.
fn footer_selected(panel: PanelTab) -> PanelTab {
    match panel {
        PanelTab::Timer
        | PanelTab::Clipboard
        | PanelTab::Media
        | PanelTab::System
        | PanelTab::Controls => panel,
        _ => PanelTab::More,
    }
}

/// The boxy Haze tab footer: six 64 x 34 targets and the 32 x 34 gear. Six
/// tabs, six 8 pt gaps and the gear span exactly the 464 pt bento width.
pub(super) fn footer(state: &NotchState) -> El {
    let selected = footer_selected(state.panel);
    let mut bar = row()
        .key("haze-footer")
        .w_full()
        .h(tokens::HAZE_FOOTER_HEIGHT)
        .items_center()
        .gap(tokens::HAZE_TAB_GAP);
    for (key, glyph, label, tab) in [
        ("tab-timer", &icons_haze::TIMER, "Timer", PanelTab::Timer),
        (
            "tab-clipboard",
            &icons_haze::CLIPBOARD,
            "Clipboard",
            PanelTab::Clipboard,
        ),
        ("tab-media", &icons_haze::MUSIC, "Media", PanelTab::Media),
        (
            "tab-system",
            &icons_haze::ACTIVITY,
            "System",
            PanelTab::System,
        ),
        (
            "tab-controls",
            &icons_haze::SLIDERS,
            "Controls",
            PanelTab::Controls,
        ),
        ("tab-more", &icons_haze::MORE, "Tools", PanelTab::More),
    ] {
        bar = bar.child(footer_tab(state, key, glyph, label, tab, selected == tab));
    }
    bar.child(footer_gear(state))
}

/// One boxy footer tab: a teal wash when selected, a hover wash otherwise.
fn footer_tab(
    state: &NotchState,
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
    tab: PanelTab,
    selected: bool,
) -> El {
    let palette = state.palette();
    let (fill, color) = if selected {
        (palette.selected, palette.on_selected)
    } else {
        (tokens::TRANSPARENT, palette.outline_secondary)
    };
    let mut button = el()
        .key(key)
        .size(tokens::HAZE_TAB_WIDTH, tokens::HAZE_FOOTER_HEIGHT)
        .radius(tokens::CONTROL_RADIUS)
        .fill(fill)
        .center()
        .role("tab")
        .label_static(label)
        .checked(selected)
        .focusable(true)
        .on_press(move |s: &mut NotchState| s.panel = tab)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE);
    if !selected {
        button = button
            .hover(tokens::HAZE_HOVER)
            .hover_motion(motion::SNAPPY, motion::SNAPPY);
    }
    button.child(
        col()
            .w_full()
            .items_center()
            .justify_center()
            .gap(tokens::TAB_DOT_GAP)
            .child(icon(glyph, tokens::HAZE_RAIL_GLYPH).color(color))
            .child(
                text(label)
                    .w_full()
                    .font(tokens::HAZE_TAB_LABEL_TEXT)
                    .color(color)
                    .truncate(),
            ),
    )
}

/// The footer gear, the only control that leaves the overlay.
fn footer_gear(state: &NotchState) -> El {
    let palette = state.palette();
    el().key("open-settings")
        .size(tokens::HAZE_GEAR_WIDTH, tokens::HAZE_FOOTER_HEIGHT)
        .radius(tokens::CONTROL_RADIUS)
        .fill(tokens::TRANSPARENT)
        .hover(tokens::HAZE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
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
        .press_scale(tokens::PRESS_SCALE)
        .child(icon(&icons_haze::GEAR, tokens::HAZE_GEAR_GLYPH).color(palette.outline_secondary))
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
    bento(state, key, columns, rows)
        .fill(fill)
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

/// The Media tab: a 2 x 2 art tile, a 2 x 1 progress tile and a 2 x 1 transport
/// tile. There is no full-panel bleed, so the page stays flat behind the tiles.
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
    let art = bento(state, "media-art-tile", 2, 2)
        .padding(tokens::HAZE_TILE_PADDING)
        .child(
            row()
                .w_full()
                .h_full()
                .gap(tokens::CARD_GAP)
                .items_center()
                .child(media_art(state))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(tokens::TAB_DOT_GAP)
                        .child(
                            text(state.media.title.clone())
                                .key("media-title")
                                .font(tokens::HAZE_TILE_TITLE_TEXT)
                                .color(palette.outline)
                                .truncate(),
                        )
                        .child(
                            text(state.media.artist.clone())
                                .key("media-artist")
                                .font(tokens::HAZE_CAPTION_TEXT)
                                .color(palette.outline_secondary)
                                .truncate(),
                        ),
                ),
        );
    let width = span_size(2, 1).0 - 2.0 * tokens::HAZE_TILE_PADDING;
    let fraction =
        components::progress_fraction(state.media.position_secs, state.media.duration_secs);
    let progress = bento(state, "media-progress-tile", 2, 1)
        .padding(tokens::HAZE_TILE_PADDING)
        .child(
            col()
                .w_full()
                .h_full()
                .justify_center()
                .gap(tokens::CARD_GAP)
                .child(components::progress_bar(
                    fraction,
                    width,
                    palette.accent,
                    tokens::PROGRESS_KNOB_SIZE,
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
                                .color(palette.outline_secondary),
                        )
                        .child(
                            text(if state.media.playing {
                                "Playing"
                            } else {
                                "Paused"
                            })
                            .font(tokens::HAZE_CAPTION_TEXT)
                            .color(palette.outline_faint),
                        ),
                ),
        );
    let transport = bento(state, "media-transport-tile", 2, 1)
        .padding(tokens::HAZE_TILE_PADDING)
        .child(
            row()
                .w_full()
                .h_full()
                .items_center()
                .justify_between()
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
        .child(art)
        .child(col().gap(tokens::HAZE_GAP).child(progress).child(transport))
}

/// The 45 pt album art, or the flat placeholder with the Haze glyph.
fn media_art(state: &NotchState) -> El {
    let palette = state.palette();
    if let Some(art) = &state.art {
        return art
            .el()
            .key("media-art")
            .size(tokens::HAZE_MEDIA_ART_SIZE, tokens::HAZE_MEDIA_ART_SIZE)
            .radius(tokens::HAZE_TILE_RADIUS)
            .clip_rounded(tokens::HAZE_TILE_RADIUS);
    }
    el().key("media-art")
        .size(tokens::HAZE_MEDIA_ART_SIZE, tokens::HAZE_MEDIA_ART_SIZE)
        .radius(tokens::HAZE_TILE_RADIUS)
        .fill(palette.hover)
        .center()
        .child(icon(&icons_haze::MUSIC, tokens::HAZE_TILE_GLYPH).color(palette.accent))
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
        .size(tokens::CONTROL_HEIGHT, tokens::CONTROL_HEIGHT)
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
        .h(tokens::CONTROL_HEIGHT)
        .px(tokens::CONTROL_PADDING)
        .gap(tokens::TAB_DOT_GAP)
        .radius(tokens::CONTROL_RADIUS)
        .fill(palette.selected)
        .items_center()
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
        (
            "more-notifications",
            &icons_haze::NOTIFICATIONS,
            "Alerts",
            PanelTab::Notifications,
        ),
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

    #[test]
    fn the_bento_grid_uses_107_by_57_tiles_on_a_12_pt_grid() {
        assert_eq!(span_size(4, 1), (464.0, 57.0));
        assert_eq!(span_size(1, 2), (107.0, 126.0));
        assert_eq!(span_size(2, 2), (226.0, 126.0));
        assert_eq!(span_size(4, 2), (464.0, 126.0));
    }

    #[test]
    fn six_footer_tabs_and_the_gear_fit_the_464_pt_band() {
        let width =
            6.0 * tokens::HAZE_TAB_WIDTH + 6.0 * tokens::HAZE_TAB_GAP + tokens::HAZE_GEAR_WIDTH;
        assert_eq!(width, 464.0);
        assert!(width <= 500.0 - 2.0 * tokens::HAZE_PANEL_PADDING);
    }

    #[test]
    fn every_tab_builds_a_haze_panel_with_the_boxy_footer() {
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
            PanelTab::Headphones,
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
                    .any(|element| element.key.as_deref() == Some("haze-footer")),
                "{panel:?} must draw the boxy footer"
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
