//! The standalone Search panel above the left island.
//!
//! It shares the unified search state, result list, action pane and footer
//! hints with Start search. The field edits the shared query, arrows move
//! across sections, Tab toggles the action pane in the narrow panel and the
//! root key preview closes the panel in one press on Escape.

use openotch_ui::icons;
use openotch_ui::rune::{Align, El, KeyEvent, Tx, col, icon, row, text, text_input};
use openotch_ui::theme::{BarTokens, PanelTokens};

use super::BarState;
use super::input::search_key;
use super::panels::PanelRoom;

/// The Search panel height for the current query, clamped to the room.
pub(super) fn panel_height(state: &BarState, panel: &PanelTokens, room: PanelRoom) -> f32 {
    let width = panel.search_width.min(room.width);
    let body = crate::search::body_height(state, panel, width);
    let height = panel.padding * 2.0 + panel.header + panel.field + panel.gap * 2.0 + body;
    height
        .clamp(panel.search_min_height, panel.search_height)
        .min(room.height)
}

/// The Search panel body.
pub(super) fn search_panel(state: &BarState, bar: &BarTokens, room: PanelRoom) -> El {
    let panel = state.tokens().panel();
    let width = panel.search_width.min(room.width);
    let mut body = col()
        .w_full()
        .h_full()
        .gap(panel.gap)
        .child(header(state, bar, &panel))
        .child(search_field(state, bar, &panel))
        .child(crate::search::search_body(state, bar, &panel, width));
    if let Some(confirm) = state.search.confirm_uninstall.as_ref() {
        body = body.child(crate::search::confirm_overlay(state, bar, &panel, confirm));
    }
    body
}

/// The Search header: title plus the result count or status.
fn header(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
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
            text(crate::search::result_meta(state))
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
                .placeholder("Search apps, settings and files", bar.text_secondary)
                .label_static("Search apps, settings and files")
                .autofocus()
                .on_edit(|s: &mut BarState| &mut s.panel_search_edit)
                .on_input_change(|s: &mut BarState, _tx| {
                    let text = s.panel_search_edit.text.clone();
                    s.search_text = text.clone();
                    s.search_edit.replace_text(text.clone());
                    s.start_focus = None;
                    s.apply_search_event(crate::search::SearchUiEvent::EditQuery(text));
                })
                .on_input_key(|s: &mut BarState, event: &KeyEvent, tx: &mut Tx| {
                    if s.search.confirm_uninstall.is_some() {
                        if let Some(ui_event) = crate::search::confirm_event(event, &s.search) {
                            s.apply_search_event(ui_event);
                        }
                        return true;
                    }
                    search_key(s, event, tx)
                })
                .on_submit(|s: &mut BarState, _tx| {
                    s.apply_search_event(crate::search::SearchUiEvent::Activate);
                }),
        )
}
