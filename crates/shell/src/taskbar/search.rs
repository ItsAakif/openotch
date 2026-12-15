//! The search panel above the left island.
//!
//! The field and the result list share the same roster the dock owns. A query
//! filters app names; arrows move a visible cursor, Enter launches it and
//! Escape clears the query before it closes the panel. The panel's height is
//! content-driven, so one result is a short card, not a mostly-empty window.

use openotch_platform::taskbar::AppEntry;
use openotch_ui::icons;
use openotch_ui::rune::{
    Align, El, Key, KeyEvent, ScrollSpec, TextEdit, Tx, col, el, icon, row, text, text_input,
};
use openotch_ui::theme::{BarTokens, PanelTokens};
use openotch_ui::tokens;

use super::BarState;
use super::islands::panels::PanelRoom;
use super::view::{activate, app_label, entry};

/// The search panel body.
///
/// The height planner clamps to `room`; the body keeps its current flow until
/// a later slice reflows it into the room.
pub(super) fn search_panel(state: &BarState, bar: &BarTokens, _room: PanelRoom) -> El {
    let query = state.search_text.trim();
    let results = state.apps.search(query);
    let count = results.len();
    let panel = state.tokens().panel();
    let mut list = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::BAR_LABEL_GAP)
        .scroll(ScrollSpec::default());
    if results.is_empty() {
        let note = if query.is_empty() {
            String::from("No apps are open on this display")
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
    for index in results {
        if let Some(app) = entry(state, index) {
            list = list.child(result_row(state, bar, &panel, index, app));
        }
    }
    col()
        .w_full()
        .h_full()
        .gap(panel.gap)
        .child(header(bar, &panel, count))
        .child(search_field(state, bar, &panel))
        .child(list)
}

/// The Search header and the measured result count.
fn header(bar: &BarTokens, panel: &PanelTokens, count: usize) -> El {
    let count = match count {
        0 => String::from("No results"),
        1 => String::from("1 result"),
        count => format!("{count} results"),
    };
    row()
        .w_full()
        .h(panel.header)
        .items_center()
        .gap(panel.gap)
        .child(
            text(String::from("Search"))
                .font(panel.title_text)
                .color(bar.text),
        )
        .child(
            text(count)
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
            text_input(&state.search_edit, panel.field_text)
                .key("search-field")
                .grow(1.0)
                .min_w(0.0)
                .single_line()
                .placeholder("Search apps", bar.text_secondary)
                .label_static("Search apps")
                .autofocus()
                .on_edit(|s: &mut BarState| &mut s.search_edit)
                .on_input_change(|s: &mut BarState, _tx| {
                    s.sync_search_text();
                    s.start_focus = s.apps.search(s.search_text.trim()).first().copied();
                })
                .on_input_key(search_key)
                .on_submit(|s: &mut BarState, _tx| activate_focused(s)),
        )
}

/// One result row with the keyboard cursor.
fn result_row(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    index: usize,
    app: &AppEntry,
) -> El {
    let hwnd = app.windows.first().map_or(0, |window| window.hwnd);
    let id = app.id.clone();
    let focused = state.start_focus == Some(index);
    let detail = match app.windows.len() {
        0 => String::from("Not running"),
        1 => app.windows[0].title.clone(),
        count => format!("{count} windows"),
    };
    let labels = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(tokens::BAR_LABEL_GAP)
        .child(
            text(app.name.clone())
                .font(panel.label_text)
                .color(bar.text)
                .truncate(),
        )
        .child(
            text(detail)
                .font(panel.detail_text)
                .color(bar.text_secondary)
                .truncate(),
        );
    let mut row = row()
        .w_full()
        .h(panel.search_row)
        .key(format!("search-result-{index}"))
        .radius(panel.row_radius)
        .px(panel.gap)
        .gap(panel.gap)
        .items_center()
        .fill(if focused {
            bar.hover
        } else {
            tokens::TRANSPARENT
        })
        .hit()
        .role("button")
        .label(app_label(app))
        .help(app_label(app))
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut BarState| activate(s, id.clone(), hwnd))
        .child(super::view::program_icon_sized(
            state,
            index,
            app,
            bar,
            panel.recent_icon,
        ))
        .child(labels);
    if focused {
        row = row.border(tokens::BAR_ISLAND_RIM_WIDTH, bar.accent);
    }
    row
}

/// The search field's key handler.
fn search_key(state: &mut BarState, event: &KeyEvent, _tx: &mut Tx) -> bool {
    match event.key {
        Key::Escape => {
            if state.search_text.trim().is_empty() {
                state.flyout.close();
            } else {
                state.search_text.clear();
                state.search_edit = TextEdit::new("");
                state.start_focus = None;
            }
            true
        }
        Key::Up => {
            move_focus(state, -1);
            true
        }
        Key::Down => {
            move_focus(state, 1);
            true
        }
        Key::Enter => {
            activate_focused(state);
            true
        }
        _ => false,
    }
}

/// Move the visible cursor through the current results.
fn move_focus(state: &mut BarState, delta: isize) {
    let order = state.apps.search(state.search_text.trim());
    if order.is_empty() {
        state.start_focus = None;
        return;
    }
    let current = state
        .start_focus
        .and_then(|index| order.iter().position(|&candidate| candidate == index))
        .unwrap_or(0);
    let next = (current as isize + delta).clamp(0, order.len() as isize - 1) as usize;
    state.start_focus = Some(order[next]);
}

/// Launch the app under the visible cursor.
fn activate_focused(state: &mut BarState) {
    let order = state.apps.search(state.search_text.trim());
    let index = state
        .start_focus
        .filter(|focus| order.contains(focus))
        .or_else(|| order.first().copied());
    let Some(index) = index else {
        return;
    };
    let Some((id, hwnd)) = entry(state, index).map(|app| {
        (
            app.id.clone(),
            app.windows.first().map_or(0, |window| window.hwnd),
        )
    }) else {
        return;
    };
    activate(state, id, hwnd);
}
