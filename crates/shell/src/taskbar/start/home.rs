//! Start's Home page: pinned grid and Recommended list.
//!
//! Relative times read the stored clock value; the view never calls a clock.

use openotch_platform::taskbar::AppEntry;
use openotch_ui::rune::{Align, El, ScrollSpec, SurfaceFit, col, el, icon, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens};
use openotch_ui::{icons, tokens};

use super::super::panels::{PanelRoom, focus_ink};
use super::super::view::{activate, app_label, entry, program_icon_by_id, program_icon_sized};
use super::super::{BarState, StartFocus, relative_time};
use super::plan::{
    RecentFeed, StartPin, StartPinSource, recent_feed, resolve_start_pins, start_plan,
};
use super::results::activate_pin;
use super::{more_row, reason_row};

/// The Home body: pinned grid followed by Recommended.
pub(super) fn home(state: &BarState, bar: &BarTokens, panel: &PanelTokens, room: PanelRoom) -> El {
    let pinned = resolve_start_pins(state);
    let feed = recent_feed(state);
    let recent_len = match &feed {
        RecentFeed::Files(count) => *count,
        RecentFeed::Apps(indices) => indices.len(),
        RecentFeed::Unavailable(_) | RecentFeed::Empty => 0,
    };
    let plan = start_plan(pinned.len(), recent_len, panel, room);
    let pinned_shown = &pinned[..plan.pinned_shown.min(pinned.len())];
    let mut body = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(panel.gap)
        .scroll(ScrollSpec::default());
    body = body
        .child(pinned_section_header(bar, panel))
        .child(if pinned.is_empty() {
            empty_note(
                bar,
                panel,
                "No pinned apps yet. Search for an app and choose Pin to Start.",
            )
        } else {
            pinned_grid(state, bar, panel, pinned_shown)
        });
    if plan.pinned_more_line {
        body = body.child(more_row(
            bar,
            panel,
            "start-pinned-more",
            format!("{} more pinned", plan.pinned_more),
        ));
    }
    body = body.child(
        text(String::from(panel.recommended_title))
            .font(panel.section_text)
            .color(bar.text_secondary)
            .key("start-section-recommended")
            .h(panel.section),
    );
    match &feed {
        RecentFeed::Unavailable(reason) => {
            body = body.child(reason_row(
                bar,
                panel,
                "start-recent-reason",
                reason.clone(),
            ));
        }
        RecentFeed::Empty => {
            body = body.child(empty_note(bar, panel, "No recent files"));
        }
        RecentFeed::Files(count) => {
            let shown = (*count).min(plan.recent_shown);
            if shown > 0 {
                body = body.child(recent_file_grid(state, bar, panel, shown));
            }
        }
        RecentFeed::Apps(indices) => {
            if plan.recent_shown > 0 {
                let shown = &indices[..plan.recent_shown.min(indices.len())];
                body = body.child(recent_app_grid(state, bar, panel, shown));
            }
        }
    }
    if plan.recent_more_line {
        let noun = match &feed {
            RecentFeed::Files(_) => "files",
            RecentFeed::Apps(_) | RecentFeed::Unavailable(_) | RecentFeed::Empty => "apps",
        };
        body = body.child(more_row(
            bar,
            panel,
            "start-recent-more",
            format!("{} more {noun}", plan.recent_more),
        ));
    }
    body
}

/// The Pinned section header with its All apps action.
fn pinned_section_header(bar: &BarTokens, panel: &PanelTokens) -> El {
    row()
        .w_full()
        .h(panel.section)
        .items_center()
        .gap(panel.gap)
        .key("start-section-pinned")
        .child(
            text(String::from(panel.pinned_title))
                .font(panel.section_text)
                .color(bar.text_secondary)
                .grow(1.0),
        )
        .child(all_apps_action(bar, panel))
}

/// The "All apps" action inside the Pinned header.
fn all_apps_action(bar: &BarTokens, panel: &PanelTokens) -> El {
    row()
        .h(panel.section)
        .gap(tokens::BAR_LABEL_GAP)
        .items_center()
        .key("start-all-apps")
        .hit()
        .role("button")
        .label_static(panel.all_apps_title)
        .help(panel.all_apps_title)
        .focusable(true)
        .on_press(|s: &mut BarState| {
            s.start_page = super::super::StartPage::All;
            s.start_focus = None;
        })
        .child(
            text(String::from(panel.all_apps_title))
                .font(panel.meta_text)
                .color(bar.text_secondary),
        )
        .child(
            icon(&icons::CHEVRON_DOWN, panel.meta_text.size)
                .color(bar.text_secondary)
                .rotate(-std::f32::consts::FRAC_PI_2),
        )
}

/// The pinned grid with the row's full column count and filler cells.
fn pinned_grid(state: &BarState, bar: &BarTokens, panel: &PanelTokens, pins: &[StartPin]) -> El {
    let cols = panel.grid_columns.max(1);
    let mut rows = col().w_full().gap(panel.grid_gap);
    for (chunk_index, chunk) in pins.chunks(cols).enumerate() {
        let mut line = row().w_full().justify_center().gap(panel.grid_gap);
        for (offset, pin) in chunk.iter().enumerate() {
            let index = chunk_index * cols + offset;
            line = line.child(start_cell(state, bar, panel, index, pin));
        }
        if chunk.len() < cols {
            line = line.child(el().grow((cols - chunk.len()) as f32));
        }
        rows = rows.child(line);
    }
    rows
}

/// The a11y status line for a resolved Start pin.
fn pin_label(state: &BarState, pin: &StartPin) -> String {
    match pin.source {
        StartPinSource::Running(index) => state
            .apps
            .snapshot
            .apps
            .get(index)
            .map_or_else(|| format!("{}: Pinned", pin.name), app_label),
        StartPinSource::Catalog => format!("{}: Pinned", pin.name),
    }
}

/// One pinned app cell: the theme's mark over a single-line name.
fn start_cell(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    index: usize,
    pin: &StartPin,
) -> El {
    let focused = state.start_focus == Some(StartFocus::Pinned(index));
    let foreground = match pin.source {
        StartPinSource::Running(roster_index) => state
            .apps
            .snapshot
            .apps
            .get(roster_index)
            .is_some_and(|app| app.foreground),
        StartPinSource::Catalog => false,
    };
    let label = pin_label(state, pin);
    let press_pin = pin.clone();
    let name = pin.name.clone();
    let mut cell = col()
        .w(panel.grid_cell_width)
        .h(panel.grid_cell)
        .key(format!("start-app-{index}"))
        .radius(panel.row_radius)
        .center()
        .gap(tokens::BAR_LABEL_GAP)
        .fill(if focused {
            panel.state_focus
        } else {
            tokens::TRANSPARENT
        })
        .hit()
        .role("button")
        .label(label.clone())
        .help(label)
        .focusable(true)
        .hover(panel.state_hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut BarState| activate_pin(s, &press_pin))
        .child(program_icon_by_id(
            state,
            &pin.id,
            foreground,
            bar,
            panel.grid_icon,
        ))
        .child({
            let label = text(name)
                .font(panel.grid_text)
                .color(bar.text_secondary)
                .truncate();
            if panel.grid_text_width > 0.0 {
                label.w(panel.grid_text_width).align(Align::Center)
            } else {
                label
            }
        });
    if focused {
        cell = cell.border(panel.focus_ring, focus_ink(bar, panel));
    }
    cell
}

/// Draw one two-column Recommended grid from cells.
fn recent_grid(panel: &PanelTokens, cells: Vec<El>) -> El {
    let cols = panel.recent_columns.max(1);
    let mut grid = col().w_full().gap(panel.recent_row_gap);
    let mut cells = cells.into_iter();
    loop {
        let mut line = row().w_full().gap(panel.recent_col_gap);
        let mut count = 0usize;
        for _ in 0..cols {
            let Some(cell) = cells.next() else {
                break;
            };
            line = line.child(cell);
            count += 1;
        }
        if count == 0 {
            break;
        }
        if count < cols {
            line = line.child(el().grow((cols - count) as f32));
        }
        grid = grid.child(line);
    }
    grid
}

/// The recent-files Recommended grid: file glyph, name and relative time.
fn recent_file_grid(state: &BarState, bar: &BarTokens, panel: &PanelTokens, shown: usize) -> El {
    let mut cells = Vec::with_capacity(shown);
    for index in 0..shown {
        let Some(entry) = state.recent.entry(index) else {
            continue;
        };
        let detail = relative_time(state.now_unix_secs as i64, entry.used_unix_secs as i64);
        let frame = el()
            .size(panel.recent_icon, panel.recent_icon)
            .center()
            .key(format!("start-recent-icon-{index}"));
        let icon_el = match state.recent.icon(index).filter(|pixels| {
            let (width, height) = pixels.size();
            width > 0 && height > 0
        }) {
            Some(pixels) => frame.child(
                el().w_full()
                    .h_full()
                    .key(format!("start-recent-pixels-{index}"))
                    .pixels_fit(pixels, SurfaceFit::Fit),
            ),
            None => frame.child(
                icon(&icons::FILE, panel.recent_icon)
                    .key(format!("start-recent-glyph-{index}"))
                    .color(bar.text_secondary),
            ),
        };
        let label = format!("Open {}", entry.name);
        let name = entry.name.clone();
        let focus = StartFocus::RecentFile(index);
        let path_taken = index;
        cells.push(recent_row(
            state,
            bar,
            panel,
            format!("start-recent-file-{index}"),
            icon_el,
            &name,
            &detail,
            focus,
            label.clone(),
            label,
            move |s: &mut BarState| {
                if s.activate_recent(path_taken) {
                    s.flyout.close();
                    s.close_power_menu();
                    s.close_account_menu();
                    s.start_focus = None;
                }
            },
        ));
    }
    recent_grid(panel, cells)
}

/// The running-app fallback grid, used when no recent snapshot exists.
fn recent_app_grid(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    indices: &[usize],
) -> El {
    let mut cells = Vec::with_capacity(indices.len());
    for &index in indices {
        let Some(app) = entry(state, index) else {
            continue;
        };
        let hwnd = app.windows.first().map_or(0, |window| window.hwnd);
        let id = app.id.clone();
        let detail = window_detail(app);
        let label = app_label(app);
        let icon_el = program_icon_sized(state, app, bar, panel.recent_icon);
        cells.push(recent_row(
            state,
            bar,
            panel,
            format!("start-recent-{index}"),
            icon_el,
            &app.name,
            &detail,
            StartFocus::RecentApp(index),
            label.clone(),
            label,
            move |s: &mut BarState| activate(s, id.clone(), hwnd),
        ));
    }
    recent_grid(panel, cells)
}

/// One Recommended row: a 28 pt mark, its name and its detail line.
#[allow(clippy::too_many_arguments)]
fn recent_row(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    key: String,
    icon_el: El,
    name: &str,
    detail: &str,
    focus: StartFocus,
    label: String,
    help: String,
    action: impl Fn(&mut BarState) + 'static,
) -> El {
    let focused = state.start_focus == Some(focus);
    let mut cell = row()
        .grow(1.0)
        .min_w(0.0)
        .h(panel.recent_height)
        .key(key)
        .radius(panel.row_radius)
        .px(tokens::BAR_ISLAND_GAP)
        .gap(tokens::BAR_LABEL_GAP + tokens::BAR_LABEL_GAP)
        .items_center()
        .fill(if focused {
            panel.state_focus
        } else {
            tokens::TRANSPARENT
        })
        .hit()
        .role("button")
        .label(label)
        .help(help)
        .focusable(true)
        .hover(panel.state_hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut BarState| action(s))
        .child(icon_el)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(tokens::BAR_LABEL_GAP)
                .child(
                    text(name.to_owned())
                        .font(panel.label_text)
                        .color(bar.text)
                        .truncate(),
                )
                .child(
                    text(detail.to_owned())
                        .font(panel.meta_text)
                        .color(bar.text_secondary)
                        .truncate(),
                ),
        );
    if focused {
        cell = cell.border(panel.focus_ring, focus_ink(bar, panel));
    }
    cell
}

/// A centred empty line inside the Start body; long copy wraps and centres.
fn empty_note(bar: &BarTokens, panel: &PanelTokens, note: impl Into<String>) -> El {
    el().w_full().grow(1.0).min_h(panel.empty).center().child(
        text(note.into())
            .font(panel.empty_text)
            .color(bar.text_secondary)
            .align(Align::Center)
            .wrap(),
    )
}

/// The app's window title, with an honest suffix when it owns more than one.
///
/// A window title that merely repeats the app name (Calculator's "Calculator")
/// is never drawn as a duplicate subtitle: the row reports the running state
/// instead, or the minimized state when that is the truth.
pub(crate) fn window_detail(app: &AppEntry) -> String {
    let Some(window) = app.windows.first() else {
        return String::from("Not running");
    };
    let duplicate =
        window.title.trim().is_empty() || window.title.trim().eq_ignore_ascii_case(app.name.trim());
    if duplicate {
        return if window.minimized {
            String::from("Minimized")
        } else if app.running {
            String::from("Running")
        } else {
            String::from("Not running")
        };
    }
    let title = if window.minimized {
        format!("{} (minimized)", window.title)
    } else {
        window.title.clone()
    };
    match app.windows.len() {
        1 => title,
        count => format!("{title} \u{00b7} {count} windows"),
    }
}
