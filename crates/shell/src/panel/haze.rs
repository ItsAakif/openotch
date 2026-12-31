//! The Haze bento panel: a frosted glass sheet, one bento content band and the
//! labelled tab rail along the bottom.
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
use openotch_ui::{components, haze_tokens, icons_haze, tokens};

use crate::calculator;
use crate::notch::{NotchState, PanelTab, Shape, clip_radii};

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

/// The content height of a fixed bento tab: two rows, or the calculator keys.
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
    bento_shell(state, key, columns, rows)
}

/// The unlit Haze glass card shell, for controls that need their own fill.
fn bento_shell(state: &NotchState, key: impl Into<String>, columns: u16, rows: u16) -> El {
    let _ = state;
    let (width, height) = span_size(columns, rows);
    el().key(key)
        .size(width, height)
        .radius(haze_tokens::CARD_RADIUS)
        .clip_rounded(haze_tokens::CARD_RADIUS)
        .fill(haze_tokens::GLASS_CARD)
        .border(tokens::CARD_BORDER_WIDTH, haze_tokens::HAIRLINE)
}

/// One full-band neutral glass tab card for the long-form tabs.
#[must_use]
pub(super) fn glass_tab(state: &NotchState, key: impl Into<String>) -> El {
    let _ = state;
    col()
        .key(key)
        .w_full()
        .h_full()
        .radius(haze_tokens::CARD_RADIUS)
        .clip_rounded(haze_tokens::CARD_RADIUS)
        .fill(haze_tokens::GLASS_CARD)
        .border(tokens::CARD_BORDER_WIDTH, haze_tokens::HAIRLINE)
}

/// A full-band honest empty tile: an accent plate, a title and a hint.
#[must_use]
pub(super) fn empty(
    state: &NotchState,
    glyph: &'static Icon,
    title: impl Into<String>,
    hint: impl Into<String>,
) -> El {
    let accent = state.palette().accent;
    bento(state, "haze-empty", BENTO_COLUMNS, 2).center().child(
        col()
            .items_center()
            .justify_center()
            .gap(tokens::CARD_GAP)
            .child(
                el().size(tokens::EMPTY_PLATE_SIZE, tokens::EMPTY_PLATE_SIZE)
                    .radius(tokens::EMPTY_PLATE_SIZE / 2.0)
                    .fill(haze_tokens::GLASS_CARD_STRONG)
                    .center()
                    .child(icon(glyph, tokens::EMPTY_PLATE_GLYPH).color(accent)),
            )
            .child(
                text(title)
                    .font(haze_tokens::TITLE_TEXT)
                    .color(haze_tokens::TEXT_PRIMARY),
            )
            .child(
                text(hint)
                    .font(haze_tokens::CAPTION_TEXT)
                    .color(haze_tokens::TEXT_SECONDARY),
            ),
    )
}

/// Corner radii of the Haze panel sheet: square top on the flush Notch,
/// all-round on the floating Island.
pub(super) fn sheet_corners(shape: Shape) -> [f32; 4] {
    clip_radii(shape, tokens::PANEL_RADIUS)
}

/// The one frosted glass sheet behind every Haze tab: translucent host glass
/// with its rim, crown and sheen, flush with the panel silhouette so the sheet
/// owns the whole surface and never appears inset inside an outer frame.
fn glass_backdrop(state: &NotchState) -> El {
    let radius = tokens::PANEL_RADIUS;
    let corners = sheet_corners(state.shape);
    let recipe = openotch_ui::glass::haze::glass();
    let native = state.native_glass_available();
    let base = el()
        .key("haze-glass")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    let backdrop = if state.shape == Shape::Island && native && recipe.material.is_some() {
        // The island is all-round, so one uniform material radius is exact.
        openotch_ui::glass::glass_surface(base, &recipe, native, state.fixture_glass())
            .radius(radius)
    } else if state.shape == Shape::Notch && native && recipe.material.is_some() {
        // Rune blurs host Glass under one radius, which would round the square
        // top pair inside the notch silhouette. The outer sheet paints only the
        // rim and shadows with the notch's own corners; the material sits on a
        // child inside a wrapper clipped to those corners, starting one radius
        // above the sheet so its top pair falls outside the window and only the
        // bottom pair rounds.
        let mut outer = base.corners(corners);
        if let Some((top, bottom)) = recipe.gradient {
            outer = outer.gradient(top, bottom);
        }
        if recipe.rim_width > 0.0 {
            outer = outer.border_gradient(recipe.rim_width, recipe.rim_top, recipe.rim_bottom);
        }
        for shadow in recipe.shadows {
            outer = outer.box_shadow(*shadow);
        }
        let mut layer = el()
            .key("haze-glass-material")
            .pin(Some(0.0), Some(-radius), Some(0.0), Some(0.0))
            .radius(radius)
            .fill(recipe.tint);
        if let Some(params) = recipe.material {
            layer = layer.system_material_with(openotch_ui::rune::SystemMaterial::Glass, params);
        }
        let clip = el()
            .key("haze-glass-clip")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .radius(0.0)
            .clip_corners(corners);
        outer.child(clip.child(layer))
    } else {
        // Dense fallback (headless scenes and hosts without Glass): one sheet
        // painted with the silhouette's own corners, never an inset card frame.
        openotch_ui::glass::glass_surface(base, &recipe, false, state.fixture_glass())
            .corners(corners)
    };
    let backdrop = backdrop.box_shadow(tokens::PANEL_CROWN_LIGHT);
    backdrop.child(
        openotch_ui::glass::sheen(radius, recipe.sheen)
            .corners(corners)
            .clip_corners(corners),
    )
}

/// Wrap a padded Haze panel body in the single flush glass sheet.
pub(super) fn with_sheet(state: &NotchState, body: El) -> El {
    col()
        .key("haze-panel")
        .w_full()
        .h_full()
        .child(glass_backdrop(state))
        .child(body)
}

/// The Haze panel: the neutral glass sheet, the active tab band and the
/// labelled tab rail along the bottom edge.
pub(super) fn view(state: &NotchState) -> El {
    let column = col()
        .w_full()
        .h_full()
        .padding(tokens::HAZE_PANEL_PADDING)
        .pt(tokens::HAZE_PANEL_PADDING_TOP)
        .pb(tokens::HAZE_PANEL_PADDING)
        .gap(tokens::HAZE_SECTION_GAP);
    let height = content_height(state.panel);
    // Apps is a live list and Controls is the full quick-controls band: both
    // take every point between the padding and the rail so their viewports are
    // bounded by the panel itself.
    let column = match state.panel {
        PanelTab::Apps
        | PanelTab::Controls
        | PanelTab::Shelf
        | PanelTab::Links
        | PanelTab::Notifications => column.child(content(state).w_full().grow(1.0).min_h(0.0)),
        PanelTab::Calculator => column.child(content(state).w_full().h(height)),
        _ => column
            .child(el().grow(1.0).min_h(0.0))
            .child(content(state).w_full().h(height))
            .child(el().grow(1.0).min_h(0.0)),
    };
    with_sheet(state, column.child(super::haze_rail(state)))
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
        PanelTab::Apps => super::apps::panel(state),
        PanelTab::Links | PanelTab::Notifications | PanelTab::Shelf | PanelTab::Calls => {
            haze_extra::content(state, state.panel)
        }
        // The gated Capture tab keeps the shared Capture body on every skin.
        PanelTab::Capture => super::capture::panel(state),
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
    let accent = state.palette().accent;
    let (fill, color, hover) = if primary {
        (accent, tokens::PILL_INK, tokens::lighten(accent, 0.12))
    } else {
        (
            haze_tokens::GLASS_TILE,
            haze_tokens::TEXT_PRIMARY,
            haze_tokens::GLASS_TILE_HOVER,
        )
    };
    bento_shell(state, key, columns, rows)
        .fill(fill)
        .radius(haze_tokens::TILE_RADIUS)
        .clip_rounded(haze_tokens::TILE_RADIUS)
        .hover(hover)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
        .role("button")
        .label_static(label)
        .focusable(true)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(text(label).font(haze_tokens::TITLE_TEXT).color(color))
}

/// The Timer tab: a 2 x 2 countdown with the duration stepper and two 2 x 1
/// actions.
fn timer(state: &NotchState) -> El {
    let accent = state.palette().accent;
    let running = state.timer.is_running();
    let finished = state.timer.is_finished();
    let (label, hint) = if running {
        ("Pause", "Focus running")
    } else if finished {
        ("Start", "Time's up")
    } else {
        ("Start", "Focus timer")
    };
    let countdown = bento(state, "haze-timer-value-tile", 2, 2).center().child(
        col()
            .items_center()
            .justify_center()
            .gap(tokens::TIMER_STACK_GAP)
            .child(
                text(state.timer.label())
                    .key("timer-value")
                    .font(tokens::HAZE_VALUE_TEXT)
                    .color(if finished {
                        accent
                    } else {
                        haze_tokens::TEXT_PRIMARY
                    }),
            )
            .child(
                text(hint)
                    .key("timer-notice")
                    .font(haze_tokens::CAPTION_TEXT)
                    .color(if finished {
                        accent
                    } else {
                        haze_tokens::TEXT_SECONDARY
                    }),
            )
            .child(super::timer::duration_stepper(
                state,
                haze_tokens::CAPTION_TEXT,
                haze_tokens::TEXT_SECONDARY,
            )),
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
    let accent = state.palette().accent;
    let fraction = state.media_scrub.unwrap_or_else(|| {
        components::progress_fraction(state.media.position_secs, state.media.duration_secs)
    });
    let status = row()
        .h(tokens::HAZE_CHIP_HEIGHT)
        .px(tokens::CONTROL_PADDING)
        .gap(tokens::TAB_DOT_GAP)
        .radius(tokens::HAZE_CHIP_HEIGHT / 2.0)
        .fill(haze_tokens::GLASS_CARD_STRONG)
        .items_center()
        .child(
            el().size(tokens::TAB_DOT_SIZE, tokens::TAB_DOT_SIZE)
                .radius(tokens::TAB_DOT_SIZE / 2.0)
                .fill(if state.media.playing {
                    accent
                } else {
                    haze_tokens::TEXT_FAINT
                }),
        )
        .child(
            text(if state.media.playing {
                "Playing"
            } else {
                "Paused"
            })
            .font(haze_tokens::CAPTION_TEXT)
            .color(haze_tokens::TEXT_SECONDARY),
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
                                .color(haze_tokens::TEXT_PRIMARY)
                                .truncate(),
                        )
                        .child(
                            text(state.media.artist.clone())
                                .key("media-artist")
                                .w_full()
                                .font(haze_tokens::CAPTION_TEXT)
                                .color(haze_tokens::TEXT_SECONDARY)
                                .truncate(),
                        ),
                )
                .child(status),
        )
        .child(segmented_progress(fraction, accent))
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(
                    text(state.media.position_label())
                        .key("media-position")
                        .font(tokens::MEDIA_TIME_TEXT)
                        .color(haze_tokens::TEXT_SECONDARY),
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
                    haze_tokens::TRACK
                }),
        );
    }
    bar
}

/// The 88 pt art tile, or a raised placeholder with the Haze glyph.
fn media_art(state: &NotchState) -> El {
    let accent = state.palette().accent;
    let size = tokens::HAZE_MEDIA_ART_SIZE;
    let tile = el()
        .key("media-art")
        .size(size, size)
        .radius(haze_tokens::CARD_RADIUS)
        .clip_rounded(haze_tokens::CARD_RADIUS)
        .fill(haze_tokens::GLASS_CARD_STRONG)
        .border(tokens::CARD_BORDER_WIDTH, haze_tokens::HAIRLINE);
    if let Some(art) = &state.art {
        return tile.child(art.el().size(size, size));
    }
    tile.center().child(
        col()
            .items_center()
            .gap(tokens::CARD_GAP)
            .child(icon(&icons_haze::MUSIC, tokens::HAZE_ART_GLYPH).color(accent))
            .child(
                text("No artwork")
                    .font(haze_tokens::CAPTION_TEXT)
                    .color(haze_tokens::TEXT_SECONDARY),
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
    let _ = state;
    el().key(key)
        .grow(1.0)
        .min_w(0.0)
        .h(tokens::CONTROL_HEIGHT)
        .radius(haze_tokens::ROW_RADIUS)
        .fill(tokens::TRANSPARENT)
        .hover(haze_tokens::GLASS_TILE_HOVER)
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
        .child(icon(glyph, tokens::HAZE_TILE_GLYPH).color(haze_tokens::TEXT_PRIMARY))
}

/// The play/pause control with its action word.
fn media_toggle(state: &NotchState) -> El {
    let accent = state.palette().accent;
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
        .radius(haze_tokens::ROW_RADIUS)
        .fill(accent)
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
        .child(icon(glyph, tokens::HAZE_TILE_GLYPH).color(tokens::PILL_INK))
        .child(
            text(label)
                .font(haze_tokens::TITLE_TEXT)
                .color(tokens::PILL_INK),
        )
}

/// The System tab: three 1 x 2 readouts and a live tile.
fn system(state: &NotchState) -> El {
    let accent = state.palette().accent;
    let snapshot = &state.system.snapshot;
    let battery = components::battery_icon(
        snapshot.battery_percent,
        snapshot.charging == Some(true),
        tokens::HAZE_TILE_GLYPH,
        tokens::HAZE_TILE_GLYPH,
        haze_tokens::TEXT_PRIMARY,
        accent,
        tokens::PILL_INK,
    );
    let readouts = [
        (
            "system-cpu",
            "CPU",
            state.system.cpu_label(),
            icon(&icons_haze::CPU, tokens::HAZE_TILE_GLYPH).color(accent),
        ),
        (
            "system-memory",
            "Memory",
            state.system.memory_label(),
            icon(&icons_haze::MEMORY, tokens::HAZE_TILE_GLYPH).color(tokens::ACCENT_PURPLE),
        ),
        (
            "system-battery",
            "Battery",
            state.system.battery_label(),
            battery,
        ),
    ];
    let mut row = row().w_full().h_full().gap(tokens::HAZE_GAP);
    for (key, label, value, glyph) in readouts {
        row = row.child(readout_tile(state, key, label, value, glyph));
    }
    row.child(live_tile(state))
}

/// One 1 x 2 system readout: the glyph and label above the value.
fn readout_tile(
    state: &NotchState,
    key: &'static str,
    label: &'static str,
    value: String,
    glyph: El,
) -> El {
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
                        .child(glyph)
                        .child(
                            text(label)
                                .font(haze_tokens::CAPTION_TEXT)
                                .color(haze_tokens::TEXT_SECONDARY),
                        ),
                )
                .child(
                    text(value)
                        .key(key)
                        .w_full()
                        .font(tokens::HAZE_SMALL_VALUE_TEXT)
                        .color(haze_tokens::TEXT_PRIMARY)
                        .wrap(),
                ),
        )
}

/// The green live tile closes the System row.
fn live_tile(state: &NotchState) -> El {
    let accent = state.palette().accent;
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
                                .fill(accent),
                        )
                        .child(text("Live").font(haze_tokens::CAPTION_TEXT).color(accent)),
                )
                .child(
                    text("1 second")
                        .font(haze_tokens::CAPTION_TEXT)
                        .color(haze_tokens::TEXT_MUTED),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use openotch_ui::haze_tokens;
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
        let width = 11.0 * tokens::HAZE_NAV_WIDTH + 10.0 * tokens::HAZE_NAV_GAP;
        let gear = tokens::RAIL_DIVIDER_WIDTH + tokens::HAZE_NAV_GAP + tokens::HAZE_GEAR_WIDTH;
        assert!(
            width + gear + tokens::HAZE_PANEL_PADDING <= 500.0 - 2.0 * tokens::HAZE_PANEL_PADDING
        );
    }

    #[test]
    fn the_pixelperch_controls_layout_stacks_two_cards_beside_a_3x2_tile_grid() {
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
        let volume = find("haze-volume-card");
        let brightness = find("haze-brightness-card");
        let footer = find("haze-controls-footer");
        let wifi = find("qs-wifi-tile");
        let bluetooth = find("qs-bluetooth-tile");
        let airplane = find("qs-airplane");
        let accessibility = find("qs-accessibility");
        let energy = find("qs-energy");
        let captions = find("qs-captions");
        let rail = find("theme-rail");
        assert!(
            !elements
                .iter()
                .any(|element| element.key.as_deref() == Some("haze-power")),
            "the power-mode row is gone: PixelPerch controls own the whole band"
        );
        assert_eq!(volume[2], haze_tokens::LEFT_COLUMN_WIDTH);
        assert_eq!(brightness[2], haze_tokens::LEFT_COLUMN_WIDTH);
        assert_eq!(volume[3], haze_tokens::VOLUME_CARD_HEIGHT);
        assert_eq!(brightness[3], haze_tokens::BRIGHTNESS_CARD_HEIGHT);
        assert!(
            (brightness[1] - (volume[1] + volume[3]) - haze_tokens::CARD_STACK_GAP).abs() < 0.6,
            "the two cards stack with one 6 pt gap"
        );
        assert!(
            (wifi[1] - (volume[1] + 11.0)).abs() < 14.0,
            "the tile grid starts level with the cards"
        );
        assert!(
            (wifi[0] - (volume[0] + volume[2]) - haze_tokens::COLUMN_GAP).abs() < 0.6,
            "the tile grid sits one 12 pt gap after the left column"
        );
        assert!(
            bluetooth[0] > wifi[0] + wifi[2] && airplane[0] > bluetooth[0] + bluetooth[2],
            "row one is Wi-Fi, Bluetooth, Airplane mode"
        );
        assert!(accessibility[0] < energy[0] && energy[0] < captions[0]);
        assert!(
            accessibility[1] > wifi[1] + wifi[3],
            "row two sits under row one"
        );
        assert!(
            accessibility[1] > wifi[1] + wifi[3],
            "row two sits under row one"
        );
        for tile in [wifi, bluetooth, airplane, accessibility, energy, captions] {
            assert!(
                (tile[3] - haze_tokens::TILE_HEIGHT).abs() < 0.6,
                "a quick tile is 54 pt tall, got {tile:?}"
            );
        }
        assert_eq!(wifi[3], haze_tokens::TILE_HEIGHT);
        assert!(
            footer[1] > brightness[1] + brightness[3],
            "the battery and gear footer sits under the cards"
        );
        assert!(rail[1] > footer[1] + footer[3]);
        assert!(
            elements
                .iter()
                .any(|element| element.key.as_deref() == Some("haze-glass")),
            "the neutral glass sheet paints behind the controls"
        );
        assert!(
            elements
                .iter()
                .any(|element| element.key.as_deref() == Some("haze-quick-grid")),
            "the quick tile grid mounts"
        );
    }

    #[test]
    fn the_controls_sliders_fill_from_the_left_and_keep_honest_faces() {
        let state = controls_state();
        let accent = state.palette().accent;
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
        let pill_width = haze_tokens::LEFT_COLUMN_WIDTH - 2.0 * haze_tokens::CARD_PADDING;
        let brightness_fill = find("brightness-fill");
        assert!(
            (brightness_fill[2] - (0.8 * pill_width).max(haze_tokens::SLIDER_PILL_HEIGHT)).abs()
                < 0.6,
            "the brightness pill fill reaches 80%, got {}",
            brightness_fill[2]
        );
        assert_eq!(element("brightness-fill").fill, accent);
        let volume_fill = find("volume-fill");
        assert!(
            (volume_fill[2] - (0.62 * pill_width).max(haze_tokens::SLIDER_PILL_HEIGHT)).abs() < 0.6,
            "the volume pill fill reaches 62%, got {}",
            volume_fill[2]
        );
        assert_eq!(element("volume-fill").fill, accent);
        assert_eq!(
            element("brightness-slider-track").fill,
            haze_tokens::TRACK,
            "the empty track is translucent white, never the accent"
        );
        assert_eq!(text_of("brightness-value").as_deref(), Some("80%"));
        assert_eq!(text_of("audio-volume").as_deref(), Some("62%"));
        assert_eq!(
            element("brightness-value").text_color,
            Some(haze_tokens::TEXT_SECONDARY)
        );
        assert_eq!(
            element("audio-volume").text_color,
            Some(haze_tokens::TEXT_SECONDARY)
        );
        // Active Wi-Fi takes the live accent; off Bluetooth and the honest
        // unavailable tiles keep the translucent glass.
        assert_eq!(element("qs-wifi-tile").fill, accent);
        assert_eq!(element("qs-bluetooth-tile").fill, haze_tokens::GLASS_TILE);
        assert_ne!(
            element("qs-wifi-tile").fill,
            element("qs-bluetooth-tile").fill
        );
        assert_eq!(element("qs-accessibility").fill, haze_tokens::GLASS_TILE);
        assert_eq!(element("qs-energy").fill, haze_tokens::GLASS_TILE);
        assert_eq!(element("qs-captions").fill, haze_tokens::GLASS_TILE);
        assert_eq!(element("haze-volume-card").fill, haze_tokens::GLASS_CARD);
        assert_eq!(
            element("haze-volume-card").border_color,
            Some(haze_tokens::HAIRLINE)
        );
        assert_eq!(
            element("qs-energy").help.as_deref(),
            Some("Unavailable"),
            "Energy saver is an honest disabled tile"
        );
        assert_eq!(
            element("qs-captions").help.as_deref(),
            Some("Unavailable"),
            "Live captions is an honest disabled tile"
        );
        assert_eq!(
            element("qs-bluetooth").label.as_deref(),
            Some("Bluetooth off")
        );
        assert_eq!(
            element("qs-accessibility").label.as_deref(),
            Some("Accessibility")
        );
        assert_eq!(element("mute-toggle").label.as_deref(), Some("Mute"));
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
            PanelTab::Media,
            PanelTab::System,
            PanelTab::Controls,
            PanelTab::Calculator,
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
            assert!(
                elements
                    .iter()
                    .any(|element| element.key.as_deref() == Some("haze-glass")),
                "{panel:?} must paint the neutral glass sheet"
            );
        }
    }
}
