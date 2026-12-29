//! Shared token-only search view composition for Start search and HyperSearch.
//!
//! Two columns are used when the panel is at least the toggle threshold;
//! narrower panels show a toggled results/actions pane with a Back target.

use openotch_ui::rune::{El, col, el, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens, SearchTokens};
use openotch_ui::tokens;

use super::actions;
use super::commands;
use super::results;
use super::state::{SearchPane, SearchPhase, SearchUiState};
use super::surface::SearchSurface;
use crate::taskbar::BarState;

/// Whether a panel width uses the narrow toggled pane.
#[must_use]
pub(crate) fn uses_toggled_pane(width: f32) -> bool {
    width < tokens::SEARCH_TOGGLE_WIDTH
}

/// The content height of the shared search body for one width.
pub(crate) fn body_height<S: SearchSurface>(state: &S, panel: &PanelTokens, width: f32) -> f32 {
    let search = panel.search;
    let ui = state.search_ui();
    let toggled = uses_toggled_pane(width);
    let headline = if ui.phase.is_unavailable() || ui.snapshot.is_none() {
        results::results_height(ui, &search)
    } else if toggled {
        if ui.pane == SearchPane::Actions {
            actions::action_pane_height(ui, &search, true)
        } else {
            results::results_height(ui, &search)
        }
    } else {
        results::results_height(ui, &search).max(actions::action_pane_height(ui, &search, false))
    };
    let notice = if ui.notice.is_some() {
        search.notice_row + search.row_gap
    } else {
        0.0
    };
    headline + notice + search.row_gap + search.footer
}

/// Build the shared search body: results, action pane, notice and footer hints.
pub(crate) fn search_body<S: SearchSurface>(
    state: &S,
    bar: &BarTokens,
    panel: &PanelTokens,
    width: f32,
) -> El {
    let search = panel.search;
    let ui = state.search_ui();
    let toggled = uses_toggled_pane(width);
    let mut body = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .key("search-body")
        .gap(search.row_gap);
    let single = ui.phase.is_unavailable() || ui.snapshot.is_none();
    if single {
        body = body.child(results::results_pane(state, bar, &search));
    } else if toggled {
        if ui.pane == SearchPane::Actions {
            body = body.child(actions::action_pane(state, bar, &search, true));
        } else {
            body = body.child(results::results_pane(state, bar, &search));
        }
    } else {
        let mut panes = row().w_full().grow(1.0).min_h(0.0).gap(search.pane_gap);
        panes = panes
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .min_h(0.0)
                    .h_full()
                    .key("search-results-column")
                    .child(results::results_pane(state, bar, &search)),
            )
            .child(
                el().w(search.divider_width)
                    .h_full()
                    .fill(search.divider_color)
                    .key("search-divider"),
            )
            .child(
                el().w(search.pane_width)
                    .h_full()
                    .key("search-actions-column")
                    .child(actions::action_pane(state, bar, &search, false)),
            );
        body = body.child(panes);
    }
    if let Some(notice) = &ui.notice {
        body = body.child(
            row()
                .w_full()
                .h(search.notice_row)
                .items_center()
                .key("search-notice")
                .role("status")
                .child(
                    text(notice.clone())
                        .font(search.hit_meta_text)
                        .color(bar.text_secondary)
                        .truncate(),
                ),
        );
    }
    body = body.child(footer_hints(state, bar, &search, toggled));
    body
}

fn footer_hints<S: SearchSurface>(
    state: &S,
    bar: &BarTokens,
    search: &SearchTokens,
    toggled: bool,
) -> El {
    let ui = state.search_ui();
    let mut hints: Vec<(&'static str, &'static str)> = Vec::new();
    if ui.snapshot.is_none() || ui.phase.is_unavailable() || ui.hit_count() == 0 {
        hints.push(("Esc", "Close"));
    } else if ui.pane == SearchPane::Actions {
        hints.push(("Enter", "Run"));
        hints.push(("Tab", "Results"));
        hints.push(("Esc", "Close"));
    } else {
        let enter = ui.selected_hit().map_or("Open", |hit| {
            if commands::is_quick_command_hit(hit)
                && hit.primary == openotch_platform::search::SearchActionKind::CopyPath
            {
                "Copy"
            } else {
                "Open"
            }
        });
        hints.push(("Enter", enter));
        if let Some(hit) = ui.selected_hit() {
            if actions::action_available(hit, openotch_platform::search::SearchActionKind::Reveal) {
                hints.push(("Ctrl+Enter", "Reveal"));
            }
            if actions::action_available(
                hit,
                openotch_platform::search::SearchActionKind::RunAsAdmin,
            ) {
                hints.push(("Ctrl+Shift+Enter", "Admin"));
            }
        }
        hints.push(("Tab", "Actions"));
        if !toggled {
            hints.push(("Esc", "Close"));
        }
    }
    let mut footer = row()
        .w_full()
        .h(search.footer)
        .key("search-footer-hints")
        .role("group")
        .label_static("Search keys")
        .items_center()
        .gap(search.hint_gap);
    for (key, label) in hints {
        footer = footer.child(
            row()
                .items_center()
                .gap(search.hint_pair_gap)
                .child(
                    text(String::from(key))
                        .font(search.footer_key_text)
                        .color(bar.text),
                )
                .child(
                    text(String::from(label))
                        .font(search.footer_text)
                        .color(bar.text_secondary),
                ),
        );
    }
    footer
}

/// The header meta label for one search state.
pub(crate) fn result_meta_for(ui: &SearchUiState) -> String {
    if let Some(reason) = ui.phase.unavailable_reason() {
        return format!("Unavailable: {reason}");
    }
    if ui.snapshot.is_none() {
        return match ui.phase {
            SearchPhase::Idle => String::from("Type to search"),
            SearchPhase::Loading | SearchPhase::Ready | SearchPhase::Unavailable { .. } => {
                String::from("Searching...")
            }
        };
    }
    match ui.hit_count() {
        0 => String::from("No results"),
        1 => String::from("1 result"),
        count => format!("{count} results"),
    }
}

/// The header meta label for the standalone search panel.
pub(crate) fn result_meta(state: &BarState) -> String {
    result_meta_for(&state.search)
}

/// The scroll key for the selected row of any search surface.
pub(crate) fn selected_scroll_key_for<S: SearchSurface>(state: &S) -> Option<String> {
    let ui = state.search_ui();
    if ui.pane == SearchPane::Actions {
        return ui
            .action_focus
            .map(|action| format!("search-action-{}", actions::action_key(action)));
    }
    ui.selected_index().map(results::hit_key)
}

/// The scroll key for the selected result row, when results own focus.
pub(crate) fn selected_scroll_key(state: &BarState) -> Option<String> {
    selected_scroll_key_for(state)
}
