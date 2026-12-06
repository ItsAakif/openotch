//! The open panel interior.
//!
//! The panel is a rail, a content area and a footer, drawn directly on the
//! measured body gradient: no single raised card. Each tab owns only its
//! content; the trays, tiles, chips, pills and progress bar are the shared
//! surfaces in `openotch_ui::components`. The view is pure: it reads
//! [`NotchState`] and returns an element tree.

use std::time::Duration;

use openotch_platform::audio::AudioCommand;
use openotch_platform::brightness::BrightnessCommand;
use openotch_platform::clipboard::ClipboardWrite;
use openotch_platform::media::MediaCommand;
use openotch_platform::radios::RadioCommand;
use openotch_ui::rune::tok::{motion, type_};
use openotch_ui::rune::{Color, El, Icon, Orientation, Phase, col, el, icon, row, text};
use openotch_ui::{components, icons, tokens};

use crate::calculator;
use crate::clipboard::{ClipboardEntry, ClipboardFilter};
use crate::config::ProgressStyle;
use crate::notch::{NotchState, PanelTab, metrics};

/// Maximum clipboard rows shown in the panel. Three 32 pt tiles fit the
/// header and the footer hint without clipping.
const CLIPBOARD_ROWS: usize = 3;

/// The open Media tab's artwork bleed, drawn behind the rail and content.
///
/// Only the Media tab with uploaded art gets a bleed. The full-panel cover is
/// clipped to the shape's own silhouette - square top corners on the Notch,
/// all-round on the Island - then a dominant-colour wash and a black scrim keep
/// the rail, title and footer legible over bright art. Every other tab and every
/// headless scene without art returns `None`, so existing snapshots are
/// unchanged.
pub(crate) fn backdrop(state: &NotchState) -> Option<El> {
    if state.panel != PanelTab::Media {
        return None;
    }
    let art = state.art.as_ref()?;
    let palette = state.palette?;
    let radius = metrics(state.shape, state.visibility).radius;
    let pinned = |layer: El| layer.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    let bleed = crate::notch::clip_to_shape(
        el().key("media-backdrop")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)),
        state.shape,
        radius,
    );
    Some(
        bleed
            .child(pinned(art.el()))
            .child(pinned(el().fill(openotch_ui::art::accent_tint(
                palette,
                tokens::MEDIA_WASH_ALPHA,
            ))))
            .child(pinned(el().gradient(
                tokens::MEDIA_BLEED_SCRIM_TOP,
                tokens::MEDIA_BLEED_SCRIM_BOTTOM,
            ))),
    )
}

/// Build the open panel: a full-width rail above the active tab's content.
pub(crate) fn view(state: &NotchState) -> El {
    let body = match state.panel {
        PanelTab::Timer => with_footer(timer_panel(state), timer_footer(state)),
        PanelTab::Clipboard => with_footer(clipboard_panel(state), clipboard_footer()),
        PanelTab::Media => with_footer(media_panel(state), media_footer(state)),
        PanelTab::System => with_footer(system_panel(state), system_footer(state)),
        PanelTab::Controls => with_footer(controls_panel(state), controls_footer(state)),
        PanelTab::More => with_footer(more_panel(state), more_footer()),
        // The keypad needs every point of the body, so it carries no footer.
        PanelTab::Calculator => calculator::view::<NotchState>(&state.calculator, state.accent),
    };
    col()
        .w_full()
        .h_full()
        .padding(tokens::PANEL_PADDING)
        .gap(tokens::PANEL_GAP)
        .child(tab_rail(state))
        .child(body)
}

/// A content area that grows above a fixed 18 or 39 pt footer.
fn with_footer(content: El, footer: El) -> El {
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::PANEL_GAP)
        .child(content)
        .child(footer)
}

/// The top icon rail: six 34 pt tabs with 8 pt gaps, then the gear at the far
/// right so the row spans the full content width.
fn tab_rail(state: &NotchState) -> El {
    let mut tabs = row().gap(tokens::TAB_GAP).items_center();
    for (key, glyph, label, tab) in [
        ("tab-timer", &icons::TIMER, "Timer", PanelTab::Timer),
        (
            "tab-clipboard",
            &icons::CLIPBOARD,
            "Clipboard",
            PanelTab::Clipboard,
        ),
        ("tab-media", &icons::MUSIC, "Media", PanelTab::Media),
        ("tab-system", &icons::ACTIVITY, "System", PanelTab::System),
        (
            "tab-controls",
            &icons::SLIDERS,
            "Controls",
            PanelTab::Controls,
        ),
        (
            "tab-calculator",
            &icons::CALCULATOR,
            "Calculator",
            PanelTab::Calculator,
        ),
        ("tab-more", &icons::MORE, "More", PanelTab::More),
    ] {
        tabs = tabs.child(tab_button(key, glyph, label, tab, state.panel == tab));
    }
    row()
        .w_full()
        .min_h(tokens::TAB_BUTTON_HEIGHT)
        .items_center()
        .justify_between()
        .role("tablist")
        .label_static("Panel")
        .orientation(Orientation::Horizontal)
        .child(tabs)
        .child(settings_button())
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
        .press_scale(tokens::PRESS_SCALE)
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

/// The gear at the right end of the rail. It is always drawn so the closed
/// silhouette matches the reference; the press only opens a live settings window.
fn settings_button() -> El {
    el().key("open-settings")
        .size(tokens::TAB_BUTTON_WIDTH, tokens::TAB_BUTTON_HEIGHT)
        .radius(tokens::CONTROL_RADIUS)
        .fill(tokens::TRANSPARENT)
        .hover(tokens::RAIL_HOVER)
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
        .child(icon(&icons::GEAR, tokens::ICON_SIZE).color(tokens::RAIL_IDLE))
}

/// The Timer tab: a compact 88 pt accent ring around 25:00.
fn timer_panel(state: &NotchState) -> El {
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .items_center()
        .justify_center()
        .child(
            el().key("timer-ring")
                .size(tokens::TIMER_RING_SIZE, tokens::TIMER_RING_SIZE)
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
}

/// The Timer footer tray: compact Start/Pause and Reset pills.
fn timer_footer(state: &NotchState) -> El {
    let toggle_label = if state.timer.is_running() {
        "Pause"
    } else {
        "Start"
    };
    footer_tray(state.surface.raised())
        .justify_center()
        .gap(tokens::CONTENT_GAP)
        .child(timer_toggle_button(toggle_label))
        .child(timer_reset_button())
}

/// A shared raised footer tray that spans the content edges.
fn footer_tray(fill: Color) -> El {
    row()
        .w_full()
        .h(tokens::FOOTER_TRAY_HEIGHT)
        .px(tokens::CONTROL_PADDING)
        .radius(tokens::TILE_RADIUS)
        .fill(fill)
        .items_center()
}

/// A 18 pt footer hint line that spans the content edges.
fn footer_hint() -> El {
    row()
        .w_full()
        .h(tokens::FOOTER_HINT_HEIGHT)
        .items_center()
        .justify_between()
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
        .press_scale(tokens::PRESS_SCALE)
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
        .press_scale(tokens::PRESS_SCALE)
}

/// The Clipboard tab: four filter chips plus Clear, then the newest matching
/// entries as tiles.
fn clipboard_panel(state: &NotchState) -> El {
    if state.clipboard.is_empty() {
        return components::empty_card(
            &icons::CLIPBOARD,
            tokens::ACCENT_BLUE,
            "Nothing copied yet",
            "Copy text in any app",
        );
    }

    let header = clipboard_header(state);
    let mut rows = col().gap(tokens::LIST_ROW_GAP).w_full();
    let mut matched = false;
    for (index, entry) in state
        .clipboard
        .filtered(state.clipboard_filter, CLIPBOARD_ROWS)
        .enumerate()
    {
        matched = true;
        rows = rows.child(clipboard_row(state, index, entry));
    }

    let body = if matched {
        rows
    } else {
        components::empty_card(
            &icons::CLIPBOARD,
            tokens::ACCENT_BLUE,
            "Nothing in this filter",
            "Try another filter",
        )
    };

    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::CARD_GAP)
        .child(header)
        .child(body)
}

/// The Clipboard header: four neutral filter chips on the left and Clear on the
/// right. The selected chip is bone, never the state accent.
fn clipboard_header(state: &NotchState) -> El {
    let mut filters = row().gap(tokens::CHIP_LABEL_GAP).items_center();
    for (key, label, filter) in [
        ("clipboard-filter-all", "All", ClipboardFilter::All),
        ("clipboard-filter-text", "Text", ClipboardFilter::Text),
        ("clipboard-filter-images", "Images", ClipboardFilter::Images),
        ("clipboard-filter-pinned", "Pinned", ClipboardFilter::Pinned),
    ] {
        filters = filters.child(clipboard_filter_chip(
            key,
            label,
            filter,
            state.clipboard_filter == filter,
        ));
    }
    row()
        .w_full()
        .min_h(tokens::CHIP_LABEL_HEIGHT)
        .items_center()
        .justify_between()
        .child(filters)
        .child(clipboard_clear_button())
}

/// One filter chip. The selected chip is a neutral bone pill with ink text; an
/// idle chip is a raised grey pill with secondary text.
fn clipboard_filter_chip(
    key: &'static str,
    label: &'static str,
    filter: ClipboardFilter,
    selected: bool,
) -> El {
    let (fill, color) = if selected {
        (tokens::PILL_BONE, tokens::PILL_INK)
    } else {
        (tokens::SURFACE_HOVER, tokens::TEXT_SECONDARY)
    };
    el().key(key)
        .min_h(tokens::CHIP_LABEL_HEIGHT)
        .px(tokens::CONTROL_PADDING)
        .radius(tokens::CHIP_LABEL_RADIUS)
        .fill(fill)
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
        .role("button")
        .label_static(label)
        .checked(selected)
        .focusable(true)
        .on_press(move |s: &mut NotchState| s.clipboard_filter = filter)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(text(label).font(type_::BODY).color(color))
}

/// One clipboard row: text keeps the small chip and a single line; an image
/// shows its 28 pt thumbnail, the title `Image` and its source dimensions. A
/// small pin button sits at the right; it toggles the pin without copying.
fn clipboard_row(state: &NotchState, index: usize, entry: &ClipboardEntry) -> El {
    // The press closure is `'static`, so it owns a clone of the write request.
    let write = match entry {
        ClipboardEntry::Text { text, .. } => ClipboardWrite::Text(text.clone()),
        ClipboardEntry::Image { dib, .. } => ClipboardWrite::Dib(dib.clone()),
    };
    row()
        .key(format!("clipboard-row-{index}"))
        .w_full()
        .min_h(tokens::LIST_ROW_HEIGHT)
        .padding(tokens::CONTROL_PADDING)
        .gap(tokens::CARD_GAP)
        .radius(tokens::LIST_ROW_RADIUS)
        .fill(state.surface.hover())
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .items_center()
        .role("button")
        .focusable(true)
        .on_press(move |s: &mut NotchState| {
            if let Some(tx) = &s.clipboard_copy_tx {
                // A closed worker leaves the history intact; the press is inert
                // then instead of raising an error.
                let _ = tx.send(write.clone());
            }
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(
            row()
                .grow(1.0)
                .min_w(0.0)
                .gap(tokens::CARD_GAP)
                .items_center()
                .child(clipboard_leading(entry, index))
                .child(clipboard_content(entry, index)),
        )
        .child(clipboard_pin_button(state, index, entry))
}

/// The leading chip of a clipboard row: a small icon for text, a thumbnail for
/// an image, and an honest icon fallback while the upload is missing.
fn clipboard_leading(entry: &ClipboardEntry, index: usize) -> El {
    match entry {
        ClipboardEntry::Text { .. } => {
            components::small_icon_chip(&icons::CLIPBOARD, tokens::ACCENT_BLUE)
        }
        ClipboardEntry::Image {
            thumb: Some(art), ..
        } => art
            .el()
            .key(format!("clipboard-thumb-{index}"))
            .size(tokens::ICON_CHIP_SIZE, tokens::ICON_CHIP_SIZE)
            .radius(tokens::ICON_CHIP_RADIUS)
            .clip_rounded(tokens::ICON_CHIP_RADIUS),
        ClipboardEntry::Image { thumb: None, .. } => el()
            .key(format!("clipboard-thumb-{index}"))
            .size(tokens::ICON_CHIP_SIZE, tokens::ICON_CHIP_SIZE)
            .radius(tokens::ICON_CHIP_RADIUS)
            .fill(tokens::SURFACE_HOVER)
            .center()
            .child(icon(&icons::CLIPBOARD, tokens::ICON_CHIP_GLYPH).color(tokens::TEXT_FAINT)),
    }
}

/// The title and optional description of a clipboard row.
fn clipboard_content(entry: &ClipboardEntry, index: usize) -> El {
    match entry {
        ClipboardEntry::Text {
            text: entry_text, ..
        } => text(entry_text.clone())
            .key(format!("clipboard-{index}"))
            .grow(1.0)
            .min_w(0.0)
            .font(type_::BODY)
            .color(tokens::TEXT_PRIMARY)
            .truncate(),
        ClipboardEntry::Image { width, height, .. } => col()
            .grow(1.0)
            .min_w(0.0)
            .gap(tokens::TAB_DOT_GAP)
            .child(
                text("Image")
                    .key(format!("clipboard-{index}"))
                    .font(type_::BODY)
                    .color(tokens::TEXT_PRIMARY),
            )
            .child(
                text(format!("{width} x {height}"))
                    .key(format!("clipboard-size-{index}"))
                    .font(tokens::CAPTION_TEXT)
                    .color(tokens::TEXT_SECONDARY),
            ),
    }
}

/// The small pin button at the right of a row: an accent-tinted filled pin when
/// pinned, a 55% outline when not. It toggles by stable id, so a newer copy
/// never makes it hit the wrong entry.
fn clipboard_pin_button(state: &NotchState, index: usize, entry: &ClipboardEntry) -> El {
    let pinned = entry.is_pinned();
    let id = entry.id();
    let (fill, color) = if pinned {
        (state.accent.alpha(tokens::CHIP_TINT_ALPHA), state.accent)
    } else {
        (tokens::TRANSPARENT, tokens::RAIL_IDLE)
    };
    el().key(format!("clipboard-pin-{index}"))
        .size(tokens::SMALL_CHIP_SIZE, tokens::SMALL_CHIP_SIZE)
        .radius(tokens::SMALL_CHIP_RADIUS)
        .fill(fill)
        .hover(tokens::RAIL_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
        .role("button")
        .label_static(if pinned { "Unpin" } else { "Pin" })
        .checked(pinned)
        .focusable(true)
        .on_press(move |s: &mut NotchState| s.clipboard.toggle_pin(id))
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(icon(&icons::PIN, tokens::ICON_CHIP_GLYPH).color(color))
}

/// The Clipboard footer hint.
fn clipboard_footer() -> El {
    footer_hint().child(
        text("Click a row to copy")
            .font(tokens::STATUS_TEXT)
            .color(tokens::TEXT_SECONDARY),
    )
}

/// The Clear chip for the Clipboard tab.
fn clipboard_clear_button() -> El {
    row()
        .key("clipboard-clear")
        .min_h(tokens::CHIP_LABEL_HEIGHT)
        .px(tokens::CONTROL_PADDING)
        .radius(tokens::CHIP_LABEL_RADIUS)
        .fill(tokens::SURFACE_HOVER)
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
        .role("button")
        .label_static("Clear")
        .focusable(true)
        .on_press(|s: &mut NotchState| s.clipboard.clear())
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(
            text("Clear")
                .font(tokens::CAPTION_TEXT)
                .color(tokens::TEXT_PRIMARY),
        )
}

/// The Media tab: an 88 pt album placeholder, track text, progress and transport.
fn media_panel(state: &NotchState) -> El {
    if !state.media.available {
        return components::empty_card(
            &icons::MUSIC,
            tokens::ACCENT_PURPLE,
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

/// The Media progress bar with an out-of-flow 26 pt drag target.
///
/// The target spans the 8 pt gaps above and below the 10 pt bar, so the
/// surrounding layout and every existing snapshot stay unchanged. Scrubbing is
/// wired only when the session is seekable; otherwise the same static bar is
/// drawn, with no input.
fn media_progress(state: &NotchState, fraction: f32, knob: f32) -> El {
    let width = tokens::MEDIA_PROGRESS_WIDTH;
    let bar = match state.media_progress {
        ProgressStyle::Line => components::progress_bar(fraction, width, state.accent, knob),
        ProgressStyle::Segments => progress_segments(fraction, width, state.accent, knob),
        ProgressStyle::Slim => progress_slim(fraction, width, state.accent, knob),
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
fn filled_segments(fraction: f32, count: usize) -> usize {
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
fn scrub_fraction(x: f32, width: f32) -> f32 {
    if !x.is_finite() || !width.is_finite() || width <= 0.0 {
        return 0.0;
    }
    (x / width).clamp(0.0, 1.0)
}

/// Convert a clamped `0.0..=1.0` fraction to the seek command's basis points.
#[must_use]
fn fraction_to_basis_points(fraction: f32) -> u16 {
    let fraction = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    (fraction * 10_000.0).round() as u16
}

/// The Media footer hint: the ambient now-playing state.
fn media_footer(state: &NotchState) -> El {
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
    if let Some(art) = &state.art {
        return art
            .el()
            .key("media-art")
            .size(tokens::MEDIA_ART_SIZE, tokens::MEDIA_ART_SIZE)
            .radius(tokens::MEDIA_ART_RADIUS)
            .clip_rounded(tokens::MEDIA_ART_RADIUS)
            .border(tokens::CARD_BORDER_WIDTH, tokens::CARD_BORDER);
    }
    el().key("media-art")
        .size(tokens::MEDIA_ART_SIZE, tokens::MEDIA_ART_SIZE)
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
        .press_scale(tokens::PRESS_SCALE)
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
        .press_scale(tokens::PRESS_SCALE)
}

/// The System tab: three washed tiles.
fn system_panel(state: &NotchState) -> El {
    row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::PANEL_GAP)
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
    components::tinted_tile(tint)
        .key(format!("{key}-tile"))
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .child(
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

/// The System footer tray: a live-sampling status line.
fn system_footer(state: &NotchState) -> El {
    footer_tray(state.surface.raised())
        .justify_between()
        .child(
            row()
                .gap(tokens::CHIP_LABEL_GAP)
                .items_center()
                .child(
                    el().size(tokens::TAB_DOT_SIZE, tokens::TAB_DOT_SIZE)
                        .radius(tokens::TAB_DOT_SIZE / 2.0)
                        .fill(tokens::ACCENT_GREEN),
                )
                .child(
                    text("Live")
                        .font(tokens::STATUS_TEXT)
                        .color(tokens::TEXT_SECONDARY),
                ),
        )
        .child(
            text("Updates every second")
                .font(tokens::CAPTION_TEXT)
                .color(tokens::TEXT_FAINT),
        )
}

/// The Controls tab: two tall fill sliders and a 2 x 3 grid of tiles.
fn controls_panel(state: &NotchState) -> El {
    row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::CARD_GAP)
        .child(volume_slider(state))
        .child(brightness_slider(state))
        .child(controls_tiles(state))
}

/// The live Volume slider: a tall fill whose height is the real 0-100% value.
fn volume_slider(state: &NotchState) -> El {
    let fraction =
        (f32::from(state.audio.volume_percent) / tokens::VOLUME_MAX_PERCENT).clamp(0.0, 1.0);
    let mut track = col()
        .w(tokens::VOLUME_TRACK_WIDTH)
        .h(tokens::VOLUME_TRACK_HEIGHT)
        .radius(tokens::VOLUME_TRACK_RADIUS)
        .fill(tokens::TRACK)
        .justify_end();
    if fraction > 0.0 {
        let fill_height = (tokens::VOLUME_TRACK_HEIGHT * fraction).max(tokens::RIM_WIDTH);
        track = track.child(
            el().w_full()
                .h(fill_height)
                .radius(tokens::VOLUME_TRACK_RADIUS)
                .fill(state.accent)
                .frame_motion(motion::SNAPPY),
        );
    }
    col()
        .w(tokens::SLIDER_WIDTH)
        .h_full()
        .gap(tokens::TAB_DOT_GAP)
        .items_center()
        .child(
            text("Volume")
                .font(tokens::CAPTION_TEXT)
                .color(tokens::TEXT_SECONDARY),
        )
        .child(track)
        .child(
            text(state.audio.volume_label())
                .key("audio-volume")
                .font(tokens::PILL_TEXT)
                .color(tokens::TEXT_PRIMARY),
        )
        .child(
            row()
                .gap(tokens::TAB_DOT_GAP)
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
        )
}

/// The Brightness slider: live when a display answers, honest when it does not.
///
/// A supported display gets the same tall fill track as Volume, bound to the
/// reported percentage, with the value under the track. Dragging the track sends
/// one `SetPercent` on release; the worker's next snapshot is the source of
/// truth. An unsupported display keeps the dashed no-fill track and spells out
/// the platform's reason instead of pretending to move.
fn brightness_slider(state: &NotchState) -> El {
    if !state.brightness.supported {
        return brightness_unavailable(state.brightness.reason.as_deref());
    }

    let fraction = (f32::from(state.brightness.percent.unwrap_or(0)) / tokens::VOLUME_MAX_PERCENT)
        .clamp(0.0, 1.0);
    let mut track = col()
        .w(tokens::VOLUME_TRACK_WIDTH)
        .h(tokens::VOLUME_TRACK_HEIGHT)
        .radius(tokens::VOLUME_TRACK_RADIUS)
        .fill(tokens::TRACK)
        .justify_end();
    if fraction > 0.0 {
        let fill_height = (tokens::VOLUME_TRACK_HEIGHT * fraction).max(tokens::RIM_WIDTH);
        track = track.child(
            el().w_full()
                .h(fill_height)
                .radius(tokens::VOLUME_TRACK_RADIUS)
                .fill(state.accent)
                .frame_motion(motion::SNAPPY),
        );
    }
    let value = match state.brightness.percent {
        Some(percent) => format!("{percent}%"),
        None => String::from("--"),
    };
    col()
        .w(tokens::SLIDER_WIDTH)
        .h_full()
        .gap(tokens::TAB_DOT_GAP)
        .items_center()
        .child(
            text("Brightness")
                .font(tokens::CAPTION_TEXT)
                .color(tokens::TEXT_SECONDARY),
        )
        .child(
            track
                .key("brightness-slider")
                .on_drag(|s: &mut NotchState, d, _tx| {
                    // The track fills from the bottom, so a release at the top
                    // is 100% and one at the bottom is 0%.
                    if d.phase == Phase::Up
                        && !d.cancelled()
                        && let Some(tx) = &s.brightness_tx
                    {
                        let percent = percent_from_slider(d.y, d.h);
                        // A closed worker leaves the last snapshot on screen.
                        let _ = tx.send(BrightnessCommand::SetPercent(percent));
                    }
                }),
        )
        .child(
            text(value)
                .key("brightness-value")
                .font(tokens::PILL_TEXT)
                .color(tokens::TEXT_PRIMARY),
        )
}

/// The dashed Brightness placeholder for a display without DDC/CI brightness.
///
/// The headless default carries no reason and renders exactly the old track.
/// A live read that fails adds the platform's sentence below the honest label.
fn brightness_unavailable(reason: Option<&str>) -> El {
    let card = col()
        .w(tokens::SLIDER_WIDTH)
        .h_full()
        .gap(tokens::TAB_DOT_GAP)
        .padding(tokens::CONTROL_PADDING)
        .radius(tokens::TILE_RADIUS)
        .border(tokens::CARD_BORDER_WIDTH, tokens::DASH_BORDER)
        .border_dash(tokens::DASH_ON, tokens::DASH_OFF)
        .items_center()
        .child(
            text("Brightness")
                .font(tokens::CAPTION_TEXT)
                .color(tokens::TEXT_FAINT),
        )
        .child(
            col()
                .w(tokens::VOLUME_TRACK_WIDTH)
                .h(tokens::BRIGHTNESS_TRACK_HEIGHT)
                .radius(tokens::VOLUME_TRACK_RADIUS)
                .border(tokens::CARD_BORDER_WIDTH, tokens::DASH_BORDER)
                .border_dash(tokens::DASH_ON, tokens::DASH_OFF),
        );
    match reason {
        Some(reason) => card
            .child(
                text("Not available yet")
                    .font(tokens::CAPTION_TEXT)
                    .color(tokens::TEXT_FAINT),
            )
            .child(
                text(reason.to_string())
                    .key("brightness-note")
                    .font(tokens::CAPTION_TEXT)
                    .color(tokens::TEXT_FAINT)
                    .wrap(),
            ),
        None => card.child(
            text("Not available yet")
                .key("brightness-note")
                .font(tokens::CAPTION_TEXT)
                .color(tokens::TEXT_FAINT)
                .wrap(),
        ),
    }
}

/// Map a vertical release on the fill track to a whole percent.
///
/// The fill grows from the bottom, so `y == 0` is 100% and `y == height` is 0%.
/// A zero or non-finite height is treated as 0%.
#[must_use]
fn percent_from_slider(y: f32, height: f32) -> u8 {
    if !height.is_finite() || height <= 0.0 || !y.is_finite() {
        return 0;
    }
    let fraction = (1.0 - y / height).clamp(0.0, 1.0);
    (fraction * 100.0).round() as u8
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
        .press_scale(tokens::PRESS_SCALE)
}

/// The 2 x 3 grid of Control tiles: Mute and Battery, then honest unavailable
/// tiles. Nothing here pretends to toggle a feature the platform does not expose.
fn controls_tiles(state: &NotchState) -> El {
    col()
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .gap(tokens::TAB_DOT_GAP)
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(tokens::TAB_DOT_GAP)
                .child(mute_tile(state))
                .child(battery_tile(state)),
        )
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(tokens::TAB_DOT_GAP)
                .child(radio_tile(
                    state,
                    "controls-wifi",
                    &icons::ACTIVITY,
                    "Wi-Fi",
                    "No Wi-Fi radio",
                    true,
                    tokens::ACCENT_BLUE,
                ))
                .child(radio_tile(
                    state,
                    "controls-bluetooth",
                    &icons::MUSIC,
                    "Bluetooth",
                    "No Bluetooth radio",
                    false,
                    tokens::ACCENT_PURPLE,
                )),
        )
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(tokens::TAB_DOT_GAP)
                .child(unavailable_tile(
                    "controls-nightlight",
                    &icons::BRIGHTNESS,
                    "Night light",
                    state.surface.hover(),
                ))
                .child(unavailable_tile(
                    "controls-focus",
                    &icons::TIMER,
                    "Focus",
                    state.surface.hover(),
                )),
        )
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
        .min_w(0.0)
        .padding(tokens::CONTROL_TILE_PADDING)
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
        .press_scale(tokens::PRESS_SCALE)
        .child(control_tile_body(
            glyph,
            tokens::ACCENT_AMBER,
            "Mute",
            state.audio.state_label(),
            false,
            Some("audio-state"),
        ))
}

/// The Battery tile: a readout, not a toggle.
fn battery_tile(state: &NotchState) -> El {
    components::tinted_tile(tokens::ACCENT_GREEN)
        .key("controls-battery")
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .padding(tokens::CONTROL_TILE_PADDING)
        .child(control_tile_body(
            &icons::BATTERY,
            tokens::ACCENT_GREEN,
            "Battery",
            state.system.battery_label(),
            false,
            None,
        ))
}

/// One Wi-Fi or Bluetooth tile: a real toggle when the radio exists, an honest
/// muted tile carrying the missing-radio reason when it does not.
fn radio_tile(
    state: &NotchState,
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
    absent_reason: &'static str,
    wifi: bool,
    tint: Color,
) -> El {
    let radio_state = if wifi {
        state.radios.wifi
    } else {
        state.radios.bluetooth
    };
    let Some(on) = radio_state else {
        return unavailable_tile(key, glyph, label, state.surface.hover())
            .label_static(absent_reason);
    };
    components::tinted_tile(tint)
        .key(key)
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .padding(tokens::CONTROL_TILE_PADDING)
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .role("button")
        .label_static(radio_label(wifi, on))
        .focusable(true)
        .on_press(move |s: &mut NotchState| {
            if let Some(tx) = &s.radios_tx {
                // A closed worker leaves the last snapshot on screen.
                let _ = tx.send(RadioCommand::Set { wifi, on: !on });
            }
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(control_tile_body(
            glyph,
            tint,
            label,
            if on { "On" } else { "Off" },
            false,
            None,
        ))
}

/// The accessible name for a radio toggle, including its current state.
#[must_use]
fn radio_label(wifi: bool, on: bool) -> &'static str {
    match (wifi, on) {
        (true, true) => "Wi-Fi on",
        (true, false) => "Wi-Fi off",
        (false, true) => "Bluetooth on",
        (false, false) => "Bluetooth off",
    }
}

/// One honest unavailable tile: no press, no switch, a plain "Unavailable".
fn unavailable_tile(
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
    fill: Color,
) -> El {
    components::tile(fill)
        .key(key)
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .padding(tokens::CONTROL_TILE_PADDING)
        .child(control_tile_body(
            glyph,
            tokens::TEXT_FAINT,
            label,
            "Unavailable",
            true,
            None,
        ))
}

/// The shared body of one control tile: a small icon chip beside a label and
/// status line. A faint body marks a disabled, unavailable control.
fn control_tile_body(
    glyph: &'static Icon,
    tint: Color,
    label: &'static str,
    status: impl Into<String>,
    faint: bool,
    status_key: Option<&'static str>,
) -> El {
    let mut status_text = text(status)
        .font(tokens::CAPTION_TEXT)
        .color(if faint {
            tokens::TEXT_FAINT
        } else {
            tokens::TEXT_PRIMARY
        })
        .truncate();
    if let Some(key) = status_key {
        status_text = status_text.key(key);
    }
    row()
        .w_full()
        .h_full()
        .gap(tokens::CHIP_LABEL_GAP)
        .items_center()
        .child(components::small_icon_chip(glyph, tint))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(tokens::TAB_DOT_GAP)
                .child(text(label).font(tokens::CAPTION_TEXT).color(if faint {
                    tokens::TEXT_FAINT
                } else {
                    tokens::TEXT_SECONDARY
                }))
                .child(status_text),
        )
}

/// The Controls footer tray: the honest Power mode line and the settings hint.
fn controls_footer(state: &NotchState) -> El {
    footer_tray(state.surface.raised())
        .justify_between()
        .child(
            col()
                .gap(tokens::TAB_DOT_GAP)
                .child(
                    text("Power mode")
                        .font(tokens::CAPTION_TEXT)
                        .color(tokens::TEXT_SECONDARY),
                )
                .child(
                    text("Unavailable")
                        .key("controls-powermode")
                        .font(tokens::CAPTION_TEXT)
                        .color(tokens::TEXT_FAINT),
                ),
        )
        .child(
            row()
                .gap(tokens::CHIP_LABEL_GAP)
                .items_center()
                .child(icon(&icons::GEAR, tokens::CHIP_LABEL_GLYPH).color(tokens::TEXT_FAINT))
                .child(
                    text("More in Settings")
                        .font(tokens::CAPTION_TEXT)
                        .color(tokens::TEXT_SECONDARY),
                ),
        )
}

/// The More drawer: a 3 x 3 grid of tool tiles filling the content band.
///
/// Rows 1-2 are shipped, pressable tools; row 3 is the honest planned set. The
/// grid uses fixed 40 pt rows and 10 pt gaps, so three rows plus two gaps total
/// 140 pt inside the 142 pt band above the 18 pt footer hint.
fn more_panel(state: &NotchState) -> El {
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::PANEL_GAP)
        .child(more_tool_row(
            state,
            &[
                ("more-timer", &icons::TIMER, "Timer", PanelTab::Timer),
                (
                    "more-clipboard",
                    &icons::CLIPBOARD,
                    "Clipboard",
                    PanelTab::Clipboard,
                ),
                ("more-media", &icons::MUSIC, "Media", PanelTab::Media),
            ],
        ))
        .child(more_tool_row(
            state,
            &[
                ("more-system", &icons::ACTIVITY, "System", PanelTab::System),
                (
                    "more-controls",
                    &icons::SLIDERS,
                    "Controls",
                    PanelTab::Controls,
                ),
                (
                    "more-calculator",
                    &icons::CALCULATOR,
                    "Calculator",
                    PanelTab::Calculator,
                ),
            ],
        ))
        .child(more_planned_row(state))
}

/// One row of three pressable More tiles.
fn more_tool_row(
    state: &NotchState,
    tiles: &[(&'static str, &'static Icon, &'static str, PanelTab)],
) -> El {
    let mut row = row()
        .w_full()
        .h(tokens::MORE_TILE_HEIGHT)
        .gap(tokens::PANEL_GAP);
    for &(key, glyph, label, tab) in tiles {
        row = row.child(more_tile(state, key, glyph, label, tab));
    }
    row
}

/// One shipped tool tile: an 18 pt glyph and a 13/600 label, pressed to switch.
fn more_tile(
    state: &NotchState,
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
    tab: PanelTab,
) -> El {
    components::tile(state.surface.hover())
        .key(key)
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .padding(tokens::CONTROL_TILE_PADDING)
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .role("button")
        .label_static(label)
        .focusable(true)
        .on_press(move |s: &mut NotchState| s.panel = tab)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(
            row()
                .w_full()
                .h_full()
                .gap(tokens::CHIP_LABEL_GAP)
                .items_center()
                .child(icon(glyph, tokens::MORE_TILE_GLYPH).color(tokens::TEXT_PRIMARY))
                .child(
                    text(label)
                        .font(tokens::MORE_TILE_LABEL_TEXT)
                        .color(tokens::TEXT_PRIMARY)
                        .truncate(),
                ),
        )
}

/// The planned row: Files, Calendar and Notifications, muted and inert.
fn more_planned_row(state: &NotchState) -> El {
    let mut row = row()
        .w_full()
        .h(tokens::MORE_TILE_HEIGHT)
        .gap(tokens::PANEL_GAP);
    for (key, glyph, label, reason) in [
        (
            "more-files",
            &icons::FILES,
            "Files",
            "Storage port not built",
        ),
        (
            "more-calendar",
            &icons::CALENDAR,
            "Calendar",
            "Calendar port not built",
        ),
        (
            "more-notifications",
            &icons::NOTIFICATIONS,
            "Notifications",
            "Session port not built",
        ),
    ] {
        row = row.child(more_unavailable_tile(state, key, glyph, label, reason));
    }
    row
}

/// One planned tool tile: muted, not focusable, and a press does nothing.
fn more_unavailable_tile(
    state: &NotchState,
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
    reason: &'static str,
) -> El {
    components::tile(state.surface.raised())
        .key(key)
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .padding(tokens::MORE_TILE_PADDING)
        // Consume the press so a muted tile never bubbles to the notch pin,
        // while it keeps its non-button role and stays out of the tab order.
        .on_background_press(|_s: &mut NotchState| {})
        .child(
            col()
                .w_full()
                .h_full()
                .justify_center()
                .gap(tokens::TAB_DOT_GAP)
                .child(
                    row()
                        .gap(tokens::CHIP_LABEL_GAP)
                        .items_center()
                        .child(icon(glyph, tokens::MORE_TILE_GLYPH).color(tokens::TEXT_FAINT))
                        .child(
                            text(label)
                                .font(tokens::MORE_TILE_LABEL_TEXT)
                                .color(tokens::TEXT_FAINT)
                                .truncate(),
                        ),
                )
                .child(
                    text(reason)
                        .font(tokens::MORE_TILE_REASON_TEXT)
                        .color(tokens::TEXT_FAINT)
                        .truncate(),
                ),
        )
}

/// The More footer hint: the drawer name on the left, the honest tool count on
/// the right.
fn more_footer() -> El {
    footer_hint()
        .child(
            text("Tools")
                .font(tokens::STATUS_TEXT)
                .color(tokens::TEXT_SECONDARY),
        )
        .child(
            text("6 available · 3 planned")
                .font(tokens::STATUS_TEXT)
                .color(tokens::TEXT_FAINT),
        )
}

#[cfg(test)]
mod tests {
    use super::{filled_segments, fraction_to_basis_points, percent_from_slider, scrub_fraction};

    #[test]
    fn scrub_fraction_clamps_to_the_track() {
        assert_eq!(scrub_fraction(0.0, 360.0), 0.0);
        assert_eq!(scrub_fraction(360.0, 360.0), 1.0);
        assert_eq!(scrub_fraction(180.0, 360.0), 0.5);
        assert_eq!(scrub_fraction(-10.0, 360.0), 0.0, "left clamps");
        assert_eq!(scrub_fraction(400.0, 360.0), 1.0, "right clamps");
        assert_eq!(scrub_fraction(10.0, 0.0), 0.0, "a zero width is inert");
        assert_eq!(
            scrub_fraction(f32::NAN, 360.0),
            0.0,
            "NaN reads as the start"
        );
        assert_eq!(
            scrub_fraction(100.0, f32::INFINITY),
            0.0,
            "a bad width is inert"
        );
    }

    #[test]
    fn segmented_progress_advances_one_block_per_sixth() {
        assert_eq!(filled_segments(0.0, 6), 0, "empty");
        assert_eq!(filled_segments(1.0 / 6.0, 6), 1, "one block");
        assert_eq!(filled_segments(0.5, 6), 3, "half is three blocks");
        assert_eq!(filled_segments(0.99, 6), 6, "the last block fills");
        assert_eq!(filled_segments(1.0, 6), 6, "full");
        assert_eq!(filled_segments(2.0, 6), 6, "over 100% clamps");
        assert_eq!(filled_segments(-1.0, 6), 0, "under 0% clamps");
        assert_eq!(filled_segments(f32::NAN, 6), 0, "NaN is empty");
        assert_eq!(filled_segments(0.5, 0), 0, "a zero-block bar is empty");
    }

    #[test]
    fn basis_points_round_a_clamped_fraction() {
        assert_eq!(fraction_to_basis_points(0.0), 0);
        assert_eq!(fraction_to_basis_points(0.65), 6_500);
        assert_eq!(fraction_to_basis_points(1.0), 10_000);
        assert_eq!(fraction_to_basis_points(2.0), 10_000, "over 100% clamps");
        assert_eq!(fraction_to_basis_points(-1.0), 0, "under 0% clamps");
        assert_eq!(fraction_to_basis_points(f32::NAN), 0, "NaN is the start");
    }

    #[test]
    fn slider_percent_maps_the_track_from_bottom_to_top() {
        assert_eq!(percent_from_slider(0.0, 52.0), 100, "the top is full");
        assert_eq!(percent_from_slider(52.0, 52.0), 0, "the bottom is empty");
        assert_eq!(percent_from_slider(26.0, 52.0), 50, "the middle is half");
        assert_eq!(
            percent_from_slider(10.4, 52.0),
            80,
            "a drag at one fifth from the top is 80%"
        );
        assert_eq!(
            percent_from_slider(-5.0, 52.0),
            100,
            "above the track clamps"
        );
        assert_eq!(percent_from_slider(60.0, 52.0), 0, "below the track clamps");
        assert_eq!(percent_from_slider(10.0, 0.0), 0, "a zero height is inert");
    }
}
