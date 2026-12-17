//! Shared result rows for Start's inline query and Spotlight search.
//!
//! Both surfaces search the running roster and the installed catalog through
//! [`BarState::search_all`], dedupe by app id and launch catalog hits through
//! the catalog worker. The rows are one component so the field, focus ring and
//! labels stay identical on both pages.

use openotch_ui::rune::{El, ScrollSpec, SurfaceFit, col, el, icon, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens};
use openotch_ui::{icons, tokens};

use super::super::panels::focus_ink;
use super::super::view::{activate, app_label, program_icon_sized};
use super::super::{AppHit, BarState, StartFocus};
use super::home::window_detail;

/// The stable element key for one hit row.
pub(crate) fn hit_key(prefix: &str, hit: AppHit) -> String {
    match hit {
        AppHit::Running(index) => format!("{prefix}-{index}"),
        AppHit::Catalog(index) => format!("{prefix}-catalog-{index}"),
    }
}

/// The first search hit, used to give a typed query a visible cursor.
pub(crate) fn first_hit_focus(state: &BarState) -> Option<StartFocus> {
    let query = state.search_text.trim();
    if query.is_empty() {
        return None;
    }
    state
        .search_all(query)
        .first()
        .copied()
        .map(StartFocus::Hit)
}

/// Launch the app named by one hit.
pub(crate) fn activate_hit(state: &mut BarState, hit: AppHit) {
    match hit {
        AppHit::Running(index) => {
            let Some((id, hwnd)) = state.apps.snapshot.apps.get(index).map(|app| {
                (
                    app.id.clone(),
                    app.windows.first().map_or(0, |window| window.hwnd),
                )
            }) else {
                return;
            };
            activate(state, id, hwnd);
            state.start_focus = None;
        }
        AppHit::Catalog(index) => {
            let Some(id) = state.catalog.entry(index).map(|entry| entry.id.clone()) else {
                return;
            };
            if state.launch_catalog(&id) {
                state.flyout.close();
                state.close_power_menu();
                state.close_account_menu();
                state.start_focus = None;
            }
        }
    }
}

/// One catalog entry's artwork, or the neutral folder fallback.
pub(super) fn catalog_icon(state: &BarState, index: usize, bar: &BarTokens, size: f32) -> El {
    let frame = el().size(size, size).center();
    if let Some(pixels) = state.catalog.icon(index) {
        return frame.child(el().w_full().h_full().pixels_fit(pixels, SurfaceFit::Fit));
    }
    frame.child(icon(&icons::FOLDER, size).color(bar.text_secondary))
}

/// The icon for one hit: running artwork or the catalog entry's artwork.
pub(super) fn hit_icon(state: &BarState, hit: AppHit, bar: &BarTokens, size: f32) -> Option<El> {
    match hit {
        AppHit::Running(index) => state
            .apps
            .snapshot
            .apps
            .get(index)
            .map(|app| program_icon_sized(state, index, app, bar, size)),
        AppHit::Catalog(index) => state
            .catalog
            .entry(index)
            .map(|_| catalog_icon(state, index, bar, size)),
    }
}

/// One selectable result row: icon, name, detail and the keyboard cursor.
///
/// `prefix` chooses the key family ("start-result" or "search-result") and
/// `height` and `icon_size` let Start's inline list and Spotlight share it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn hit_row(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    hit: AppHit,
    prefix: &str,
    height: f32,
    icon_size: f32,
) -> Option<El> {
    let (name, detail, label, icon_el) = match hit {
        AppHit::Running(index) => {
            let app = state.apps.snapshot.apps.get(index)?;
            (
                app.name.clone(),
                window_detail(app),
                app_label(app),
                program_icon_sized(state, index, app, bar, icon_size),
            )
        }
        AppHit::Catalog(index) => {
            let entry = state.catalog.entry(index)?;
            let label = format!("{}: Not running", entry.name);
            (
                entry.name.clone(),
                String::from("Not running"),
                label,
                catalog_icon(state, index, bar, icon_size),
            )
        }
    };
    let focused = state.start_focus == Some(StartFocus::Hit(hit));
    let labels = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(tokens::BAR_LABEL_GAP)
        .child(text(name).font(panel.label_text).color(bar.text).truncate())
        .child(
            text(detail)
                .font(panel.meta_text)
                .color(bar.text_secondary)
                .truncate(),
        );
    let mut row = row()
        .w_full()
        .h(height)
        .key(hit_key(prefix, hit))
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
        .child(labels);
    if focused {
        row = row.border(panel.focus_ring, focus_ink(bar, panel));
    }
    Some(row)
}

/// Collect the result rows for one query in search order.
pub(super) fn hit_rows(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    hits: &[AppHit],
    prefix: &str,
    height: f32,
    icon_size: f32,
) -> Vec<El> {
    hits.iter()
        .filter_map(|&hit| hit_row(state, bar, panel, hit, prefix, height, icon_size))
        .collect()
}

/// The Start inline-query results page.
pub(super) fn results_page(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    query: &str,
) -> El {
    let hits = state.search_all(query);
    let mut list = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::BAR_LABEL_GAP)
        .scroll(ScrollSpec::default());
    if hits.is_empty() {
        let note = if panel.quote_query {
            format!("No apps match \"{query}\"")
        } else {
            format!("No apps match {query}")
        };
        list = list.child(empty_note(bar, panel, note));
    }
    for row in hit_rows(
        state,
        bar,
        panel,
        &hits,
        "start-result",
        panel.search_row,
        panel.recent_icon,
    ) {
        list = list.child(row);
    }
    list
}

/// A centred empty line inside a Start or Search list.
pub(super) fn empty_note(bar: &BarTokens, panel: &PanelTokens, note: String) -> El {
    el().w_full()
        .grow(1.0)
        .min_h(panel.empty)
        .center()
        .child(text(note).font(panel.empty_text).color(bar.text_secondary))
}
