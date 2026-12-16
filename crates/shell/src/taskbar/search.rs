//! The search panel above the left island.
//!
//! The field, the result list and Start's inline query share one hit row and
//! the same catalog-aware search. A query filters running and installed apps;
//! arrows move a visible cursor, Enter launches it and Escape clears the query
//! before it closes the panel. The panel height is content-driven and clamps
//! to the runtime room, so one result is a short card, not an empty window.

use openotch_ui::icons;
use openotch_ui::rune::{
    Align, El, Key, KeyEvent, ScrollSpec, Tx, col, el, icon, row, text, text_input,
};
use openotch_ui::theme::{BarTokens, PanelTokens};
use openotch_ui::tokens;

use super::panels::PanelRoom;
use super::start::{activate_hit, first_hit_focus, hit_key, hit_row};
use super::{BarState, StartFocus};

/// The Search panel height for the current query, clamped to the room.
pub(super) fn panel_height(state: &BarState, panel: &PanelTokens, room: PanelRoom) -> f32 {
    let query = state.search_text.trim();
    let count = state.search_all(query).len();
    let rows = if count == 0 {
        panel.empty
    } else {
        count as f32 * panel.search_row + count.saturating_sub(1) as f32 * tokens::BAR_LABEL_GAP
    };
    let height = panel.padding * 2.0 + panel.header + panel.gap * 2.0 + panel.field + rows;
    height
        .clamp(panel.search_min_height, panel.search_height)
        .min(room.height)
}

/// The search panel body.
pub(super) fn search_panel(state: &BarState, bar: &BarTokens, _room: PanelRoom) -> El {
    let query = state.search_text.trim();
    let hits = state.search_all(query);
    let count = hits.len();
    let panel = state.tokens().panel();
    let mut list = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::BAR_LABEL_GAP)
        .scroll(ScrollSpec::default());
    if hits.is_empty() {
        let note = if query.is_empty() {
            String::from(panel.search_empty_note)
        } else if panel.quote_query {
            format!("No apps match \"{query}\"")
        } else {
            String::from("No apps match")
        };
        list = list.child(
            el().w_full()
                .grow(1.0)
                .min_h(panel.empty)
                .center()
                .child(text(note).font(panel.empty_text).color(bar.text_secondary)),
        );
    }
    for hit in hits {
        if let Some(row_el) = hit_row(
            state,
            bar,
            &panel,
            hit,
            "search-result",
            panel.search_row,
            panel.recent_icon,
        ) {
            list = list.child(row_el);
        }
    }
    col()
        .w_full()
        .h_full()
        .gap(panel.gap)
        .child(header(bar, &panel, query.is_empty(), count))
        .child(search_field(state, bar, &panel))
        .child(list)
}

/// The Search header: title plus either the scope line or the result count.
fn header(bar: &BarTokens, panel: &PanelTokens, query_empty: bool, count: usize) -> El {
    let meta = if query_empty {
        String::from("Every open app")
    } else {
        match count {
            0 => String::from("No results"),
            1 => String::from("1 result"),
            count => format!("{count} results"),
        }
    };
    row()
        .w_full()
        .h(panel.header)
        .items_center()
        .gap(panel.gap)
        .child(
            text(String::from(panel.search_title))
                .font(panel.search_title_text)
                .color(bar.text),
        )
        .child(
            text(meta)
                .font(panel.meta_text)
                .color(bar.text_secondary)
                .grow(1.0)
                .align(Align::End)
                .truncate(),
        )
}

/// The real single-line search field.
fn search_field(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    row()
        .key("search-field-row")
        .w_full()
        .h(panel.field)
        .radius(panel.field_radius)
        .fill(panel.field_fill)
        .px(panel.padding)
        .gap(panel.field_gap)
        .items_center()
        .child(icon(&icons::SEARCH, panel.field_icon).color(bar.text_secondary))
        .child(
            text_input(&state.panel_search_edit, panel.field_text)
                .key("search-field")
                .grow(1.0)
                .min_w(0.0)
                .single_line()
                .placeholder("Search apps", bar.text_secondary)
                .label_static("Search apps")
                .autofocus()
                .on_edit(|s: &mut BarState| &mut s.panel_search_edit)
                .on_input_change(|s: &mut BarState, _tx| {
                    let text = s.panel_search_edit.text.clone();
                    s.search_text = text.clone();
                    s.search_edit.replace_text(text);
                    s.start_focus = first_hit_focus(s);
                })
                .on_input_key(search_key)
                .on_submit(|s: &mut BarState, _tx| activate_focused(s)),
        )
}

/// The search field's key handler.
fn search_key(state: &mut BarState, event: &KeyEvent, tx: &mut Tx) -> bool {
    match event.key {
        Key::Escape => {
            if state.search_text.trim().is_empty() {
                state.flyout.close();
                state.start_focus = None;
                state.close_power_menu();
            } else {
                state.clear_search();
            }
            true
        }
        Key::Up => {
            move_focus(state, -1, tx);
            true
        }
        Key::Down => {
            move_focus(state, 1, tx);
            true
        }
        Key::Enter => {
            activate_focused(state);
            true
        }
        _ => false,
    }
}

/// The selectable hits for the current query.
fn focus_items(state: &BarState) -> Vec<StartFocus> {
    state
        .search_all(state.search_text.trim())
        .into_iter()
        .map(StartFocus::Hit)
        .collect()
}

/// Move the visible cursor through the current results.
fn move_focus(state: &mut BarState, delta: isize, tx: &mut Tx) {
    let items = focus_items(state);
    if items.is_empty() {
        state.start_focus = None;
        return;
    }
    let next = match state
        .start_focus
        .and_then(|focus| items.iter().position(|candidate| *candidate == focus))
    {
        Some(current) => (current as isize + delta).clamp(0, items.len() as isize - 1) as usize,
        None if delta >= 0 => 0,
        None => items.len() - 1,
    };
    let focus = items[next];
    state.start_focus = Some(focus);
    if let StartFocus::Hit(hit) = focus {
        tx.scroll_into_view(hit_key("search-result", hit));
    }
}

/// Launch the app under the visible cursor.
fn activate_focused(state: &mut BarState) {
    let items = focus_items(state);
    let Some(first) = items.first().copied() else {
        return;
    };
    let focus = state
        .start_focus
        .filter(|focus| items.contains(focus))
        .unwrap_or(first);
    if let StartFocus::Hit(hit) = focus {
        activate_hit(state, hit);
    }
}
