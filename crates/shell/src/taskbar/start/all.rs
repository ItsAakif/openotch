//! Start's All apps page.
//!
//! The full iOS page merges the running roster with the installed catalog by
//! app id, prefers catalog metadata, sorts A-Z with a # section and draws the
//! New chip only for entries inside the seven-day window. The Material legacy
//! two-column grid stays unchanged until its own slice.

use openotch_platform::taskbar::{AppEntry, AppId};
use openotch_ui::rune::{El, ScrollSpec, col, el, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens, StartPlanKind};
use openotch_ui::tokens;

use super::super::model::{AppHit, is_new_app};
use super::super::panels::focus_ink;
use super::super::view::{activate, app_label, program_icon_sized};
use super::super::{BarState, StartFocus};
use super::home::window_detail;
use super::reason_row;
use super::results::{activate_hit, empty_note, hit_icon, hit_key};

/// One All apps row after merging the roster and the installed catalog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct AllRow {
    /// Which source launches this row.
    pub hit: AppHit,
    /// Catalog-preferred display name.
    pub name: String,
    /// Running window detail or the honest not-running line.
    pub detail: String,
    /// Whether the catalog installed this app within seven days.
    pub is_new: bool,
    /// Screen-reader label and help line.
    pub label: String,
}

/// Whether the catalog carries an honest unavailable reason.
fn catalog_reason(state: &BarState) -> Option<String> {
    state
        .catalog
        .error
        .clone()
        .or_else(|| state.catalog.snapshot.unavailable.clone())
}

/// The merged, alphabetically sectioned All apps rows.
pub(super) fn all_rows(state: &BarState) -> Vec<AllRow> {
    let mut rows: Vec<AllRow> = Vec::new();
    for (index, app) in state.apps.snapshot.apps.iter().enumerate() {
        let catalog = state.catalog.entry_by_id(&app.id);
        let (name, is_new) = match catalog {
            Some(entry) => (
                entry.name.clone(),
                is_new_app(entry.installed_at, state.now_unix_secs),
            ),
            None => (app.name.clone(), false),
        };
        let label = format!("{}: {}", name, status_text(app));
        rows.push(AllRow {
            hit: AppHit::Running(index),
            detail: window_detail(app),
            name,
            is_new,
            label,
        });
    }
    for (index, entry) in state.catalog.snapshot.entries.iter().enumerate() {
        if state
            .apps
            .snapshot
            .apps
            .iter()
            .any(|app| app.id == entry.id)
        {
            continue;
        }
        rows.push(AllRow {
            hit: AppHit::Catalog(index),
            name: entry.name.clone(),
            detail: String::from("Not running"),
            is_new: is_new_app(entry.installed_at, state.now_unix_secs),
            label: format!("{}: Not running", entry.name),
        });
    }
    rows.sort_by(|left, right| {
        let left_letter = section_letter(&left.name);
        let right_letter = section_letter(&right.name);
        section_rank(left_letter)
            .cmp(&section_rank(right_letter))
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
            .then_with(|| hit_order(left.hit).cmp(&hit_order(right.hit)))
    });
    rows
}

/// The a11y status line for a running app, matching `app_label`.
fn status_text(app: &AppEntry) -> String {
    let count = app.windows.len();
    let minimized = app.windows.iter().any(|window| window.minimized);
    if count > 1 {
        if minimized {
            format!("{count} windows, one minimized")
        } else {
            format!("{count} windows")
        }
    } else if minimized {
        String::from("Minimized")
    } else if app.running {
        String::from("Running")
    } else if app.pinned {
        String::from("Pinned")
    } else {
        String::from("Not running")
    }
}

/// The alphabetical section letter of a name; non-letters join `#`.
fn section_letter(name: &str) -> char {
    name.chars()
        .next()
        .filter(|character| character.is_ascii_alphabetic())
        .map(|character| character.to_ascii_uppercase())
        .unwrap_or('#')
}

/// A-Z after the `#` bucket.
fn section_rank(letter: char) -> usize {
    if letter == '#' {
        0
    } else {
        (letter as u8).saturating_sub(b'A') as usize + 1
    }
}

/// Deterministic tie-break between running and catalog hits.
fn hit_order(hit: AppHit) -> (usize, usize) {
    match hit {
        AppHit::Running(index) => (0, index),
        AppHit::Catalog(index) => (1, index),
    }
}

/// Contiguous section ranges over the sorted rows.
fn section_ranges(rows: &[AllRow]) -> Vec<(char, std::ops::Range<usize>)> {
    let mut ranges = Vec::new();
    let mut start = 0usize;
    while start < rows.len() {
        let letter = section_letter(&rows[start].name);
        let mut end = start + 1;
        while end < rows.len() && section_letter(&rows[end].name) == letter {
            end += 1;
        }
        ranges.push((letter, start..end));
        start = end;
    }
    ranges
}

/// The content height of the merged All apps list, matching its gaps.
pub(super) fn all_apps_height(state: &BarState, panel: &PanelTokens) -> f32 {
    let rows = all_rows(state);
    if rows.is_empty() {
        return panel.empty;
    }
    let sections = section_ranges(&rows);
    let gaps = tokens::BAR_LABEL_GAP;
    let mut height = sections.len() as f32 * panel.section + rows.len() as f32 * panel.row;
    height += rows.len() as f32 * gaps;
    height += sections.len().saturating_sub(1) as f32 * panel.gap;
    if catalog_reason(state).is_some() {
        height += panel.gap + panel.row;
    }
    height
}

/// The All apps body for the panel's Start mode.
pub(super) fn all_apps(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    if panel.start_plan == StartPlanKind::FillRoom {
        merged_apps(state, bar, panel)
    } else {
        legacy_apps(state, bar, panel)
    }
}

/// The full iOS merged list with letter sections and the New chip.
fn merged_apps(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let rows = all_rows(state);
    let reason = catalog_reason(state);
    let mut list = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(panel.gap)
        .scroll(ScrollSpec::default());
    if rows.is_empty() {
        let note = reason.unwrap_or_else(|| String::from("No apps are open on this display"));
        return list.child(empty_note(bar, panel, note));
    }
    for (letter, range) in section_ranges(&rows) {
        let mut section = col().w_full().gap(tokens::BAR_LABEL_GAP).child(
            row()
                .w_full()
                .h(panel.section)
                .items_center()
                .key(format!("start-section-{letter}"))
                .child(
                    text(letter.to_string())
                        .font(panel.section_text)
                        .color(bar.text_secondary)
                        .truncate(),
                ),
        );
        for entry in &rows[range] {
            section = section.child(all_row(state, bar, panel, entry));
        }
        list = list.child(section);
    }
    if let Some(reason) = reason {
        list = list.child(reason_row(bar, panel, "start-all-reason", reason));
    }
    list
}

/// One merged All apps row: 24 pt icon, name, detail and the optional chip.
fn all_row(state: &BarState, bar: &BarTokens, panel: &PanelTokens, entry: &AllRow) -> El {
    let hit = entry.hit;
    let name = entry.name.clone();
    let detail = entry.detail.clone();
    let label = entry.label.clone();
    let focused = state.start_focus == Some(StartFocus::Hit(hit));
    let icon_el = hit_icon(state, hit, bar, panel.row_icon)
        .unwrap_or_else(|| el().size(panel.row_icon, panel.row_icon));
    let mut row_el = row()
        .w_full()
        .h(panel.row)
        .key(hit_key("start-app-row", hit))
        .radius(panel.row_radius)
        .px(panel.gap)
        .gap(panel.gap)
        .items_center()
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
        .on_press(move |s: &mut BarState| activate_hit(s, hit))
        .child(icon_el)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(tokens::BAR_LABEL_GAP)
                .child(text(name).font(panel.label_text).color(bar.text).truncate())
                .child(
                    text(detail)
                        .font(panel.meta_text)
                        .color(bar.text_secondary)
                        .truncate(),
                ),
        );
    if entry.is_new {
        row_el = row_el.child(new_chip(panel, hit));
    }
    if focused {
        row_el = row_el.border(panel.focus_ring, focus_ink(bar, panel));
    }
    row_el
}

/// The accent-wash New chip shown only inside the seven-day window.
fn new_chip(panel: &PanelTokens, hit: AppHit) -> El {
    row()
        .h(panel.chip_h)
        .radius(panel.chip_r)
        .px(panel.gap)
        .items_center()
        .key(hit_key("start-new", hit))
        .fill(panel.chip_fill)
        .child(
            text(String::from(panel.chip_label))
                .font(panel.chip_text)
                .color(panel.chip_ink),
        )
}

/// The Material legacy two-column roster order, alphabetically by name.
pub(super) fn legacy_all_order(state: &BarState) -> Vec<usize> {
    let mut order = state.apps.search("");
    order.sort_by_key(|&index| {
        state
            .apps
            .snapshot
            .apps
            .get(index)
            .map(|app| app.name.to_lowercase())
            .unwrap_or_default()
    });
    order
}

/// The Material legacy two-column grid.
fn legacy_apps(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let order = legacy_all_order(state);
    let mut grid = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::BAR_LABEL_GAP)
        .scroll(ScrollSpec::default());
    if order.is_empty() {
        grid = grid.child(empty_note(
            bar,
            panel,
            String::from("No apps are open on this display"),
        ));
    }
    for chunk in order.chunks(2) {
        let mut line = row().w_full().gap(panel.gap);
        for &index in chunk {
            if let Some(app) = state.apps.snapshot.apps.get(index) {
                line = line.child(legacy_app_row(state, bar, panel, index, app));
            }
        }
        if chunk.len() == 1 {
            line = line.child(el().grow(1.0));
        }
        grid = grid.child(line);
    }
    grid
}

/// One legacy list row: 28 pt mark, name and window detail.
fn legacy_app_row(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    index: usize,
    app: &AppEntry,
) -> El {
    let hwnd = app.windows.first().map_or(0, |window| window.hwnd);
    let id: AppId = app.id.clone();
    let focused = state.start_focus == Some(StartFocus::Hit(AppHit::Running(index)));
    let detail = window_detail(app);
    let mut row_el = row()
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .h(panel.row)
        .key(format!("start-app-row-{index}"))
        .radius(panel.row_radius)
        .px(panel.gap)
        .gap(panel.gap)
        .items_center()
        .fill(if focused {
            panel.state_focus
        } else {
            tokens::TRANSPARENT
        })
        .hit()
        .role("button")
        .label(app_label(app))
        .help(app_label(app))
        .focusable(true)
        .hover(panel.state_hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut BarState| activate(s, id.clone(), hwnd))
        .child(program_icon_sized(
            state,
            index,
            app,
            bar,
            panel.recent_icon,
        ));
    let mut labels = col().grow(1.0).min_w(0.0).gap(tokens::BAR_LABEL_GAP).child(
        text(app.name.clone())
            .font(panel.label_text)
            .color(bar.text)
            .truncate(),
    );
    if !detail.is_empty() {
        labels = labels.child(
            text(detail)
                .font(panel.detail_text)
                .color(bar.text_secondary)
                .truncate(),
        );
    }
    row_el = row_el.child(labels);
    if focused {
        row_el = row_el.border(panel.focus_ring, focus_ink(bar, panel));
    }
    row_el
}
