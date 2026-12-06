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

/// The Controls tab: two tall fill slabs and a 3 x 2 grid of quick tiles.
///
/// The body is pulled 8 pt into each surrounding panel gap so the slabs reach
/// their measured ~140 pt height while the rail stays 34 pt and the footer 39.
fn controls_panel(state: &NotchState) -> El {
    row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .my(tokens::CONTROLS_BODY_NUDGE)
        .gap(tokens::PANEL_GAP)
        .child(brightness_slab(state))
        .child(volume_slab(state))
        .child(controls_grid(state))
}

/// One tall fill slab: a raised track with a bone fill from the bottom.
///
/// The fill and the content are two absolute layers over the same box, so the
/// value can sit inside the top while the glyph sits inside the bottom fill.
fn slab_shell(state: &NotchState, fraction: f32, fill_key: &'static str) -> El {
    let fraction = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut fill = col().absolute(0.0, 0.0).w_full().h_full();
    if fraction < 1.0 {
        fill = fill.child(el().w_full().grow(1.0 - fraction).min_h(0.0));
    }
    if fraction > 0.0 {
        fill = fill.child(
            el().key(fill_key)
                .w_full()
                .grow(fraction)
                .min_h(0.0)
                .fill(tokens::PILL_BONE),
        );
    }
    el().w(tokens::CONTROL_SLAB_WIDTH)
        .h_full()
        .min_w(0.0)
        .radius(tokens::CONTROL_SLAB_RADIUS)
        .fill(state.surface.raised())
        .clip_rounded(tokens::CONTROL_SLAB_RADIUS)
        .child(fill)
}

/// The value inside a slab's top edge: ink over a full fill, bone over the track.
fn slab_value(key: &'static str, label: String, fraction: f32) -> El {
    text(label)
        .key(key)
        .font(tokens::CONTROL_TILE_TITLE_TEXT)
        .color(slab_ink(fraction))
}

/// The ink colour for a slab value or glyph at this fill fraction.
fn slab_ink(fraction: f32) -> Color {
    if fraction.is_finite() && fraction >= tokens::CONTROL_SLAB_INK_FRACTION {
        tokens::PILL_INK
    } else {
        tokens::TEXT_PRIMARY
    }
}

/// The ink colour for a glyph or step that sits inside the bottom fill.
fn slab_glyph_ink(fraction: f32) -> Color {
    if fraction.is_finite() && fraction >= tokens::CONTROL_SLAB_GLYPH_INK_FRACTION {
        tokens::PILL_INK
    } else {
        tokens::TEXT_PRIMARY
    }
}

/// The ink colour for a step or sun sitting near the slab's bottom edge.
fn slab_step_ink(fraction: f32) -> Color {
    if fraction.is_finite() && fraction >= tokens::CONTROL_SLAB_STEP_INK_FRACTION {
        tokens::PILL_INK
    } else {
        tokens::TEXT_PRIMARY
    }
}

/// The brightness slab: a sun glyph and the reported value inside the fill.
///
/// A supported display gets the same tall fill track as Volume, bound to the
/// reported percentage; dragging the slab sends one `SetPercent` on release, so
/// the worker's next snapshot stays the source of truth.
fn brightness_slab(state: &NotchState) -> El {
    if !state.brightness.supported {
        return brightness_unavailable(state.brightness.reason.as_deref());
    }

    let fraction = (f32::from(state.brightness.percent.unwrap_or(0)) / tokens::VOLUME_MAX_PERCENT)
        .clamp(0.0, 1.0);
    let value = match state.brightness.percent {
        Some(percent) => format!("{percent}%"),
        None => String::from("--"),
    };
    slab_shell(state, fraction, "brightness-fill")
        .key("brightness-slider")
        .on_drag(|s: &mut NotchState, d, _tx| {
            // The fill grows from the bottom, so a release at the top is 100%
            // and one at the bottom is 0%.
            if d.phase == Phase::Up
                && !d.cancelled()
                && let Some(tx) = &s.brightness_tx
            {
                let percent = percent_from_slider(d.y, d.h);
                // A closed worker leaves the last snapshot on screen.
                let _ = tx.send(BrightnessCommand::SetPercent(percent));
            }
        })
        .child(
            col()
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .padding(tokens::CONTROL_SLAB_PADDING)
                .justify_between()
                .items_center()
                .child(slab_value("brightness-value", value, fraction))
                .child(
                    icon(&icons::BRIGHTNESS, tokens::CONTROL_SLAB_GLYPH)
                        .color(slab_step_ink(fraction)),
                ),
        )
}

/// The volume slab: the live value inside the top and a speaker, `-` and `+`
/// inside the bottom fill. The fill is the real 0-100% master volume.
fn volume_slab(state: &NotchState) -> El {
    let fraction =
        (f32::from(state.audio.volume_percent) / tokens::VOLUME_MAX_PERCENT).clamp(0.0, 1.0);
    let glyph = if state.audio.muted {
        &icons::MUTE
    } else {
        &icons::VOLUME_UP
    };
    slab_shell(state, fraction, "volume-fill")
        .key("volume-slab")
        .child(
            col()
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .padding(tokens::CONTROL_SLAB_PADDING)
                .justify_between()
                .items_center()
                .child(slab_value(
                    "audio-volume",
                    state.audio.volume_label(),
                    fraction,
                ))
                .child(
                    col()
                        .items_center()
                        .gap(tokens::TAB_DOT_GAP)
                        .child(
                            icon(glyph, tokens::CONTROL_SLAB_GLYPH).color(slab_glyph_ink(fraction)),
                        )
                        .child(
                            row()
                                .gap(tokens::TAB_DOT_GAP)
                                .child(volume_step_button(
                                    "vol-down",
                                    "-",
                                    "Volume down",
                                    AudioCommand::VolumeDown,
                                    fraction,
                                ))
                                .child(volume_step_button(
                                    "vol-up",
                                    "+",
                                    "Volume up",
                                    AudioCommand::VolumeUp,
                                    fraction,
                                )),
                        ),
                ),
        )
}

/// One 32 pt volume step inside the volume slab.
fn volume_step_button(
    key: &'static str,
    label: &'static str,
    accessible: &'static str,
    command: AudioCommand,
    fraction: f32,
) -> El {
    el().key(key)
        .size(tokens::CONTROL_HEIGHT, tokens::CONTROL_HEIGHT)
        .radius(tokens::CONTROL_HEIGHT / 2.0)
        .fill(tokens::TRANSPARENT)
        .center()
        .role("button")
        .label_static(accessible)
        .focusable(true)
        .on_press(move |s: &mut NotchState| {
            if let Some(tx) = &s.audio_tx {
                // A closed worker leaves the last snapshot on screen.
                let _ = tx.send(command);
            }
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(
            text(label)
                .font(tokens::TITLE_TEXT)
                .color(slab_step_ink(fraction)),
        )
}

/// The dashed Brightness placeholder for a display without DDC/CI brightness.
///
/// The headless default carries no reason and renders the honest "not available
/// yet" note. A live read that fails adds the platform's sentence instead of
/// pretending the slab can move.
fn brightness_unavailable(reason: Option<&str>) -> El {
    let card = col()
        .key("brightness-slab")
        .w(tokens::CONTROL_SLAB_WIDTH)
        .h_full()
        .min_w(0.0)
        .padding(tokens::CONTROL_SLAB_PADDING)
        .radius(tokens::CONTROL_SLAB_RADIUS)
        .border(tokens::CARD_BORDER_WIDTH, tokens::DASH_BORDER)
        .border_dash(tokens::DASH_ON, tokens::DASH_OFF)
        .items_center()
        .justify_between()
        .child(
            text("Brightness")
                .font(tokens::CAPTION_TEXT)
                .color(tokens::TEXT_FAINT),
        );
    match reason {
        Some(reason) => card
            .child(
                text("Not available yet")
                    .font(tokens::CONTROL_TILE_STATE_TEXT)
                    .color(tokens::TEXT_FAINT),
            )
            .child(
                text(reason.to_string())
                    .key("brightness-note")
                    .font(tokens::CONTROL_TILE_STATE_TEXT)
                    .color(tokens::TEXT_FAINT)
                    .wrap(),
            )
            .child(icon(&icons::BRIGHTNESS, tokens::CONTROL_SLAB_GLYPH).color(tokens::TEXT_FAINT)),
        None => card
            .child(
                text("Not available yet")
                    .key("brightness-note")
                    .font(tokens::CONTROL_TILE_STATE_TEXT)
                    .color(tokens::TEXT_FAINT)
                    .wrap(),
            )
            .child(icon(&icons::BRIGHTNESS, tokens::CONTROL_SLAB_GLYPH).color(tokens::TEXT_FAINT)),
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

/// The quick-settings grid: Wi-Fi, Bluetooth and Night light above Focus, Mute
/// and Battery. Three equal columns and two equal rows fill the content band.
fn controls_grid(state: &NotchState) -> El {
    col()
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .gap(tokens::PANEL_GAP)
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(tokens::PANEL_GAP)
                .child(radio_tile(
                    state,
                    "qs-wifi",
                    "controls-wifi",
                    &icons::ACTIVITY,
                    "Wi-Fi",
                    true,
                    tokens::ACCENT_BLUE,
                ))
                .child(radio_tile(
                    state,
                    "qs-bluetooth",
                    "controls-bluetooth",
                    &icons::MUSIC,
                    "Bluetooth",
                    false,
                    tokens::ACCENT_BLUE,
                ))
                .child(unavailable_tile(
                    "qs-nightlight",
                    "controls-nightlight",
                    &icons::BRIGHTNESS,
                    "Night light",
                    tokens::TEXT_SECONDARY,
                )),
        )
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(tokens::PANEL_GAP)
                .child(unavailable_tile(
                    "qs-focus",
                    "controls-focus",
                    &icons::TIMER,
                    "Focus",
                    tokens::ACCENT_PURPLE,
                ))
                .child(mute_tile(state))
                .child(battery_tile(state)),
        )
}

/// The body of one quick-settings tile: a 28 pt icon circle, a 13/600 title and
/// an 11 pt state line, all left-aligned in the tile.
fn qs_tile_body(
    icon_key: &'static str,
    glyph: &'static Icon,
    tint: Color,
    title: &'static str,
    status: impl Into<String>,
    faint: bool,
    status_key: Option<&'static str>,
) -> El {
    let mut status_text = text(status)
        .font(tokens::CONTROL_TILE_STATE_TEXT)
        .color(if faint {
            tokens::TEXT_FAINT
        } else {
            tokens::TEXT_SECONDARY
        })
        .truncate();
    if let Some(key) = status_key {
        status_text = status_text.key(key);
    }
    col()
        .w_full()
        .h_full()
        .gap(tokens::CONTROL_TILE_ICON_GAP)
        .items_start()
        .child(
            el().key(icon_key)
                .size(
                    tokens::CONTROL_TILE_ICON_SIZE,
                    tokens::CONTROL_TILE_ICON_SIZE,
                )
                .radius(tokens::CONTROL_TILE_ICON_RADIUS)
                .fill(tint.alpha(tokens::CHIP_TINT_ALPHA))
                .center()
                .child(icon(glyph, tokens::CONTROL_TILE_GLYPH).color(if faint {
                    tokens::TEXT_FAINT
                } else {
                    tint
                })),
        )
        .child(
            text(title)
                .font(tokens::CONTROL_TILE_TITLE_TEXT)
                .color(if faint {
                    tokens::TEXT_FAINT
                } else {
                    tokens::TEXT_PRIMARY
                })
                .truncate(),
        )
        .child(status_text)
}

/// One Wi-Fi or Bluetooth tile: a real toggle when the radio exists, an honest
/// unavailable tile carrying the missing-radio reason when it does not.
fn radio_tile(
    state: &NotchState,
    key: &'static str,
    icon_key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
    wifi: bool,
    tint: Color,
) -> El {
    let radio_state = if wifi {
        state.radios.wifi
    } else {
        state.radios.bluetooth
    };
    let Some(on) = radio_state else {
        return unavailable_tile(key, icon_key, glyph, label, tint);
    };
    components::tinted_tile(tint)
        .key(key)
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .padding(tokens::CONTROL_TILE_INSET)
        .radius(tokens::CONTROL_TILE_RADIUS)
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
        .child(qs_tile_body(
            icon_key,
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

/// The Mute tile: the whole tile is the toggle and reports the endpoint state.
fn mute_tile(state: &NotchState) -> El {
    let (glyph, action_label) = if state.audio.muted {
        (&icons::VOLUME_UP, "Unmute")
    } else {
        (&icons::MUTE, "Mute")
    };
    let status = match state.audio.state_label() {
        "On" => "Sound on",
        other => other,
    };
    components::tile(state.surface.hover())
        .key("mute-toggle")
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .padding(tokens::CONTROL_TILE_INSET)
        .radius(tokens::CONTROL_TILE_RADIUS)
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
        .child(qs_tile_body(
            "qs-mute",
            glyph,
            tokens::TEXT_SECONDARY,
            "Mute",
            status,
            !state.audio.available,
            Some("audio-state"),
        ))
}

/// The Battery tile: a readout, not a toggle.
fn battery_tile(state: &NotchState) -> El {
    components::tinted_tile(tokens::ACCENT_GREEN)
        .key("qs-battery")
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .padding(tokens::CONTROL_TILE_INSET)
        .radius(tokens::CONTROL_TILE_RADIUS)
        .child(qs_tile_body(
            "controls-battery",
            &icons::BATTERY,
            tokens::ACCENT_GREEN,
            "Battery",
            state.system.battery_label(),
            false,
            None,
        ))
}

/// One honest unavailable tile: no press, no switch, a plain "Unavailable".
fn unavailable_tile(
    key: &'static str,
    icon_key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
    tint: Color,
) -> El {
    components::tinted_tile(tint)
        .key(key)
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .padding(tokens::CONTROL_TILE_INSET)
        .radius(tokens::CONTROL_TILE_RADIUS)
        // Consume the press so a disabled tile never bubbles to the notch pin.
        .on_background_press(|_s: &mut NotchState| {})
        .role("button")
        .label_static(label)
        .disabled(true)
        .child(qs_tile_body(
            icon_key,
            glyph,
            tint,
            label,
            "Unavailable",
            true,
            None,
        ))
}

/// The Controls footer tray: one segmented Battery / Balanced / Performance tray.
///
/// No power-mode port exists in this build, so every segment is rendered, named
/// and visible but inert and disabled; Battery is therefore also disabled when no
/// battery is present. Balanced keeps the bone selected pill so the tray still
/// reads as a control, ready for a real port.
fn controls_footer(state: &NotchState) -> El {
    row()
        .key("controls-powermode")
        .w_full()
        .h(tokens::FOOTER_TRAY_HEIGHT)
        .padding(tokens::POWER_TRAY_PADDING)
        .gap(tokens::POWER_SEGMENT_GAP)
        .radius(tokens::POWER_TRAY_RADIUS)
        .fill(state.surface.raised())
        .role("group")
        .label_static("Power mode")
        .child(power_segment("qs-power-battery", "Battery", false, true))
        .child(power_segment("qs-power-balanced", "Balanced", true, true))
        .child(power_segment(
            "qs-power-performance",
            "Performance",
            false,
            true,
        ))
}

/// One power segment: the selected pill is bone with ink text, an unavailable
/// segment keeps its label visible in faint text.
fn power_segment(key: &'static str, label: &'static str, selected: bool, disabled: bool) -> El {
    let (fill, color) = if selected {
        (tokens::PILL_BONE, tokens::PILL_INK)
    } else if disabled {
        (tokens::TRANSPARENT, tokens::TEXT_FAINT)
    } else {
        (tokens::TRANSPARENT, tokens::TEXT_SECONDARY)
    };
    el().key(key)
        .grow(1.0)
        .h(tokens::POWER_SEGMENT_HEIGHT)
        .px(tokens::POWER_SEGMENT_PADDING)
        .radius(tokens::POWER_SEGMENT_RADIUS)
        .fill(fill)
        .center()
        .role("button")
        .label_static(label)
        .checked(selected)
        .disabled(disabled)
        .child(text(label).font(tokens::POWER_SEGMENT_TEXT).color(color))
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

#[cfg(test)]
mod quick_controls_tests {
    use super::*;
    use crate::audio::AudioState;
    use crate::notch::{NotchState, PanelTab, Visibility, view};
    use openotch_platform::brightness::BrightnessSnapshot;
    use openotch_ui::rune::{Env, Runtime};

    fn controls_runtime(state: NotchState) -> Runtime<NotchState> {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        Runtime::new(state, view, viewport, Env::new(true, 1.0))
    }

    fn element(rt: &Runtime<NotchState>, key: &str) -> openotch_ui::rune::ElementInfo {
        rt.elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing {key}"))
    }

    #[test]
    fn controls_exposes_the_quick_settings_keys() {
        let mut rt = controls_runtime(NotchState {
            visibility: Visibility::Open,
            panel: PanelTab::Controls,
            ..Default::default()
        });
        rt.frame(0.0);
        for key in [
            "vol-down",
            "vol-up",
            "audio-volume",
            "audio-state",
            "brightness-note",
            "qs-wifi",
            "qs-bluetooth",
            "qs-nightlight",
            "qs-focus",
            "qs-mute",
            "qs-battery",
            "qs-power-battery",
            "qs-power-balanced",
            "qs-power-performance",
        ] {
            assert!(
                rt.find(key).is_some(),
                "the Controls tab must contain {key}"
            );
        }
    }

    #[test]
    fn controls_layout_meets_the_panel_targets() {
        let mut rt = controls_runtime(NotchState {
            visibility: Visibility::Open,
            panel: PanelTab::Controls,
            brightness: BrightnessSnapshot {
                percent: Some(80),
                supported: true,
                reason: None,
            },
            ..Default::default()
        });
        rt.frame(0.0);

        let brightness = element(&rt, "brightness-slider");
        assert!(
            (brightness.rect[2] - tokens::CONTROL_SLAB_WIDTH).abs() < 0.6,
            "brightness slab width {}, want {}",
            brightness.rect[2],
            tokens::CONTROL_SLAB_WIDTH
        );
        assert!(
            brightness.rect[3] >= 128.0,
            "brightness slab height {} must reach the tall 140 pt band",
            brightness.rect[3]
        );

        let volume = element(&rt, "volume-slab");
        assert!(
            (volume.rect[2] - tokens::CONTROL_SLAB_WIDTH).abs() < 0.6,
            "volume slab width {}, want {}",
            volume.rect[2],
            tokens::CONTROL_SLAB_WIDTH
        );
        assert!(
            volume.rect[3] >= 128.0,
            "volume slab height {} must reach the tall 140 pt band",
            volume.rect[3]
        );

        for key in [
            "qs-wifi",
            "qs-bluetooth",
            "qs-nightlight",
            "qs-focus",
            "mute-toggle",
            "qs-battery",
        ] {
            let tile = element(&rt, key);
            assert!(tile.rect[2] >= 32.0, "{key} width {}", tile.rect[2]);
            assert!(tile.rect[3] >= 32.0, "{key} height {}", tile.rect[3]);
            assert!(tile.rect[2] <= 96.0, "{key} width {}", tile.rect[2]);
        }

        for key in [
            "qs-power-battery",
            "qs-power-balanced",
            "qs-power-performance",
        ] {
            let segment = element(&rt, key);
            assert!(segment.rect[2] >= 32.0, "{key} width {}", segment.rect[2]);
            assert!(
                (segment.rect[3] - tokens::POWER_SEGMENT_HEIGHT).abs() < 0.6,
                "{key} height {}, want {}",
                segment.rect[3],
                tokens::POWER_SEGMENT_HEIGHT
            );
        }
    }

    #[test]
    fn slab_value_ink_flips_only_at_a_full_fill() {
        assert_eq!(slab_ink(1.0), tokens::PILL_INK);
        assert_eq!(slab_ink(0.67), tokens::TEXT_PRIMARY);
        assert_eq!(slab_ink(f32::NAN), tokens::TEXT_PRIMARY);
        assert_eq!(slab_glyph_ink(0.67), tokens::PILL_INK);
        assert_eq!(slab_glyph_ink(0.0), tokens::TEXT_PRIMARY);
        assert_eq!(slab_glyph_ink(f32::NAN), tokens::TEXT_PRIMARY);
        assert_eq!(slab_step_ink(0.67), tokens::PILL_INK);
        assert_eq!(slab_step_ink(0.0), tokens::TEXT_PRIMARY);
        assert_eq!(slab_step_ink(f32::NAN), tokens::TEXT_PRIMARY);
    }

    #[test]
    fn slab_fills_match_their_percentages() {
        let mut rt = controls_runtime(NotchState {
            visibility: Visibility::Open,
            panel: PanelTab::Controls,
            audio: AudioState {
                volume_percent: 67,
                muted: false,
                available: true,
                has_sample: true,
            },
            brightness: BrightnessSnapshot {
                percent: Some(80),
                supported: true,
                reason: None,
            },
            ..Default::default()
        });
        rt.frame(0.0);

        let volume_slab = element(&rt, "volume-slab");
        let volume_fill = element(&rt, "volume-fill");
        assert!(
            (volume_fill.rect[3] - volume_slab.rect[3] * 0.67).abs() < 1.5,
            "volume fill {} of slab {} is not 67%",
            volume_fill.rect[3],
            volume_slab.rect[3]
        );

        let brightness_slab = element(&rt, "brightness-slider");
        let brightness_fill = element(&rt, "brightness-fill");
        assert!(
            (brightness_fill.rect[3] - brightness_slab.rect[3] * 0.80).abs() < 1.5,
            "brightness fill {} of slab {} is not 80%",
            brightness_fill.rect[3],
            brightness_slab.rect[3]
        );
    }
}
