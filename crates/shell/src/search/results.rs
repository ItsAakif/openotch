//! Shared token-only search result list with section headers and hit rows.

use openotch_platform::search::{IconRef, SearchGlyph, SearchHit, SearchSection, SectionKind};
use openotch_ui::rune::{El, ScrollSpec, SurfaceFit, col, el, icon, row, text};
use openotch_ui::theme::{BarTokens, SearchTokens};
use openotch_ui::{icons, tokens};

use super::actions;
use super::commands;
use super::state::{SearchPane, SearchPhase, SearchUiEvent, SearchUiState};
use super::surface::SearchSurface;

/// Stable section key suffix.
#[must_use]
pub(crate) const fn section_key(kind: SectionKind) -> &'static str {
    match kind {
        SectionKind::Apps => "apps",
        SectionKind::Settings => "settings",
        SectionKind::Files => "files",
        SectionKind::Bookmarks => "bookmarks",
        SectionKind::Web => "web",
        SectionKind::Recent => "recent",
    }
}

/// The section key, unique for the synthesized quick-command section.
fn section_key_for(section: &SearchSection) -> &'static str {
    if commands::is_quick_section(section) {
        "quick-command"
    } else {
        section_key(section.kind)
    }
}

/// The element key for a flattened hit row index.
#[must_use]
pub(crate) fn hit_key(index: usize) -> String {
    format!("search-result-{index}")
}

/// The leading glyph for a non-app hit.
#[must_use]
pub(crate) const fn glyph_icon(glyph: SearchGlyph) -> &'static openotch_ui::rune::Icon {
    match glyph {
        SearchGlyph::File => &icons::FILE,
        SearchGlyph::Folder => &icons::FOLDER,
        SearchGlyph::Setting => &icons::GEAR,
        SearchGlyph::Bookmark => &icons::PIN,
        SearchGlyph::Web => &icons::GLOBE,
        SearchGlyph::Recent => &icons::CLOCK,
    }
}

/// One hit's artwork: the uploaded app icon when present, else a neutral glyph.
pub(crate) fn hit_icon<S: SearchSurface>(
    state: &S,
    hit: &SearchHit,
    bar: &BarTokens,
    size: f32,
) -> El {
    let frame = el().size(size, size).center();
    match &hit.icon {
        IconRef::App(id) => {
            if let Some(pixels) = state.app_icon(id) {
                frame.child(el().w_full().h_full().pixels_fit(pixels, SurfaceFit::Fit))
            } else {
                frame.child(icon(&icons::GRID, size).color(bar.text_secondary))
            }
        }
        IconRef::Glyph(glyph) => {
            frame.child(icon(glyph_icon(*glyph), size).color(bar.text_secondary))
        }
        IconRef::None => frame.child(icon(&icons::SEARCH, size).color(bar.text_secondary)),
    }
}

/// The content height of the result list for the current state.
pub(crate) fn results_height(ui: &SearchUiState, search: &SearchTokens) -> f32 {
    if ui.phase.is_unavailable() {
        return search.empty_height;
    }
    let Some(snapshot) = &ui.snapshot else {
        return search.empty_height;
    };
    if ui.hit_count() == 0 {
        return search.empty_height;
    }
    let mut total = 0.0;
    let mut sections = 0usize;
    for section in &snapshot.sections {
        if section.hits.is_empty() {
            continue;
        }
        if sections > 0 {
            total += search.row_gap;
        }
        let hits = section.hits.len() as f32;
        total += search.section_header + hits * search.result_row + (hits + 1.0) * search.row_gap;
        sections += 1;
    }
    total
}

/// Build the scrollable results column.
pub(crate) fn results_pane<S: SearchSurface>(
    state: &S,
    bar: &BarTokens,
    search: &SearchTokens,
) -> El {
    let ui = state.search_ui();
    let mut list = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .key("search-results")
        .role("listbox")
        .label_static("Search results")
        .gap(search.row_gap)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(tokens::PANEL_SCROLL_FADE);
    if let Some(reason) = ui.phase.unavailable_reason() {
        return list.child(note_block(
            bar,
            search,
            "search-unavailable",
            format!("Search is unavailable: {reason}"),
            Some(String::from("Type a new query to try again")),
        ));
    }
    let Some(snapshot) = &ui.snapshot else {
        let (key, note) = match ui.phase {
            SearchPhase::Idle => (
                "search-idle",
                String::from("Type to search apps, settings and files"),
            ),
            SearchPhase::Loading | SearchPhase::Ready | SearchPhase::Unavailable { .. } => {
                ("search-loading", String::from("Searching..."))
            }
        };
        return list.child(note_block(bar, search, key, note, None));
    };
    if ui.hit_count() == 0 {
        let note = snapshot
            .empty_reason
            .clone()
            .unwrap_or_else(|| format!("No results for \"{}\"", snapshot.query));
        return list.child(note_block(bar, search, "search-empty", note, None));
    }
    let mut flat = 0usize;
    for section in &snapshot.sections {
        if section.hits.is_empty() {
            continue;
        }
        let mut section_col = col()
            .w_full()
            .key(format!("search-section-{}", section_key_for(section)))
            .gap(search.row_gap)
            .child(
                row()
                    .w_full()
                    .h(search.section_header)
                    .items_center()
                    .key(format!(
                        "search-section-header-{}",
                        section_key_for(section)
                    ))
                    .child(
                        text(section.title.clone())
                            .font(search.section_text)
                            .color(bar.text_secondary)
                            .truncate(),
                    ),
            );
        for hit in &section.hits {
            let index = flat;
            flat += 1;
            section_col = section_col.child(hit_row(state, bar, search, hit, index));
        }
        list = list.child(section_col);
    }
    list
}

fn hit_row<S: SearchSurface>(
    state: &S,
    bar: &BarTokens,
    search: &SearchTokens,
    hit: &SearchHit,
    index: usize,
) -> El {
    let ui = state.search_ui();
    let selected = ui.selected.as_ref() == Some(&hit.id);
    let focused = selected && ui.pane == SearchPane::Results;
    let subtitle = if hit.subtitle.trim().is_empty() {
        actions::hit_kind_label(hit).to_owned()
    } else {
        hit.subtitle.clone()
    };
    let label = format!("{}: {}", hit.title, subtitle);
    let id = hit.id.clone();
    let mut row_el = row()
        .w_full()
        .h(search.result_row)
        .key(hit_key(index))
        .radius(search.row_radius)
        .px(search.row_padding)
        .gap(search.icon_gap)
        .items_center()
        .fill(if selected {
            search.selected_fill
        } else {
            tokens::TRANSPARENT
        })
        .hit()
        .role("option")
        .label(label.clone())
        .help(label)
        .focusable(true)
        .focus_selected(selected)
        .hover(search.hover_fill)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut S| {
            s.apply_surface_event(SearchUiEvent::SelectHit(id.clone()));
            s.apply_surface_event(SearchUiEvent::Activate);
        })
        .child(hit_icon(state, hit, bar, search.hit_icon))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(tokens::BAR_LABEL_GAP)
                .child(
                    text(hit.title.clone())
                        .font(search.hit_title_text)
                        .color(bar.text)
                        .truncate(),
                )
                .child(
                    text(subtitle)
                        .font(search.hit_meta_text)
                        .color(bar.text_secondary)
                        .truncate(),
                ),
        );
    if focused {
        row_el = row_el.border(
            search.focus_ring,
            search.focus_ring_color.unwrap_or(bar.accent),
        );
    }
    row_el
}

fn note_block(
    bar: &BarTokens,
    search: &SearchTokens,
    key: &'static str,
    note: String,
    detail: Option<String>,
) -> El {
    let mut column = col()
        .w_full()
        .grow(1.0)
        .min_h(search.empty_height)
        .key(key)
        .center()
        .gap(search.meta_gap)
        .child(
            text(note)
                .font(search.empty_text)
                .color(bar.text_secondary)
                .align(openotch_ui::rune::Align::Center),
        );
    if let Some(detail) = detail {
        column = column.child(
            text(detail)
                .font(search.hit_meta_text)
                .color(bar.text_secondary)
                .align(openotch_ui::rune::Align::Center),
        );
    }
    column
}
