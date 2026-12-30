//! Haze HyperSearch overlay: PixelPerch-style dock search.
//!
//! Layout, radii, selection treatment and palette follow PixelPerch's
//! MIT-licensed dock search (Rover1218; `src/search/panel.rs`,
//! `src/taskbar/launcher/{draw,layout}.rs`, `docs/pictures/dock-search.png`):
//! a frosted dark-purple search pill, a rounded result card whose selected row
//! is PixelPerch cyan with dark ink, right-aligned kind labels and the web
//! fallback row. Every colour and size is a documented local token because
//! the shared `ui` tokens are frozen by a parallel slice.

use std::f32::consts::PI;

use openotch_platform::search::{HitKind, IconRef, SearchActionKind, SearchHit};
use openotch_ui::rune::{
    Align, Color, El, ScrollSpec, SurfaceFit, Tx, col, el, icon, row, text, text_input,
};
use openotch_ui::theme::{BarTokens, PanelTokens, SearchTokens, ThemeTokens};
use openotch_ui::{icons, tokens};

use super::overlay_surface::overlay_input_key;
use super::{
    HyperSearchEvent, HyperSearchSurface, INPUT_KEY, INPUT_PLACEHOLDER, UNFOCUSED_HINT,
    hypersearch_key_preview,
};
use crate::search::state::{SearchPane, SearchPhase, SearchUiEvent, SearchUiState};
use crate::search::surface::SearchSurface;
use crate::search::{actions, commands, results};

// ---------------------------------------------------------------------------
// Haze theme: PixelPerch-style dock search (MIT, (c) 2026 Rover1218)
// ---------------------------------------------------------------------------

/// Haze HyperSearch palette, sizes and type (PixelPerch `docs/pictures/dock-search.png`).
mod pixel {
    use openotch_ui::rune::Color;
    use openotch_ui::rune::tok::TextStyle;

    /// Field glass top: `#3A3153`.
    pub(super) const FIELD_TOP: Color = Color {
        r: 0.0423,
        g: 0.0307,
        b: 0.0865,
        a: 1.0,
    };
    /// Field glass bottom: `#2A223D`.
    pub(super) const FIELD_BOTTOM: Color = Color {
        r: 0.0232,
        g: 0.0160,
        b: 0.0467,
        a: 1.0,
    };
    /// Result card glass top: `#342B4C`.
    pub(super) const CARD_TOP: Color = Color {
        r: 0.0343,
        g: 0.0242,
        b: 0.0723,
        a: 1.0,
    };
    /// Result card glass bottom: `#201A30`.
    pub(super) const CARD_BOTTOM: Color = Color {
        r: 0.0144,
        g: 0.0103,
        b: 0.0296,
        a: 1.0,
    };
    /// Selected row gradient top: PixelPerch accent `#2FE8EE`.
    pub(super) const SELECT_TOP: Color = Color {
        r: 0.0284,
        g: 0.8070,
        b: 0.8550,
        a: 1.0,
    };
    /// Selected row gradient bottom: PixelPerch accent `#27DDE3`.
    pub(super) const SELECT_BOTTOM: Color = Color {
        r: 0.0203,
        g: 0.7231,
        b: 0.7682,
        a: 1.0,
    };
    /// Dark ink on the selected cyan row (PixelPerch `ink_on`: `#121418`).
    pub(super) const SELECT_INK: Color = Color {
        r: 0.0060,
        g: 0.0070,
        b: 0.0091,
        a: 1.0,
    };
    /// Glass rim top: white at 24%.
    pub(super) const RIM_TOP: Color = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 0.24,
    };
    /// Glass rim bottom: white at 7%.
    pub(super) const RIM_BOTTOM: Color = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 0.07,
    };
    /// Row hover wash: white at 8%.
    pub(super) const ROW_HOVER: Color = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 0.08,
    };
    /// Magnifier icon: white at 62%.
    pub(super) const FIELD_ICON: Color = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 0.62,
    };
    /// Placeholder text: white at 52%.
    pub(super) const PLACEHOLDER: Color = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 0.52,
    };

    /// Search pill height (PixelPerch `SPOT_H` scaled to the overlay).
    pub(super) const FIELD_H: f32 = 48.0;
    /// Search pill corner radius.
    pub(super) const FIELD_RADIUS: f32 = 18.0;
    /// Leading magnifier size.
    pub(super) const FIELD_ICON_SIZE: f32 = 18.0;
    /// Horizontal padding inside the field pill.
    pub(super) const FIELD_PAD_X: f32 = 16.0;
    /// Gap between the field icon and the query.
    pub(super) const FIELD_GAP: f32 = 10.0;
    /// Result card corner radius.
    pub(super) const CARD_RADIUS: f32 = 22.0;
    /// Result card inner padding (PixelPerch `SPOT_PAD`).
    pub(super) const CARD_PAD: f32 = 8.0;
    /// One result row height (PixelPerch `DOCK_ROW_H` 38).
    pub(super) const ROW_H: f32 = 38.0;
    /// Selected and hovered row corner radius.
    pub(super) const ROW_RADIUS: f32 = 11.0;
    /// Horizontal padding inside one row (PixelPerch `x + 11`).
    pub(super) const ROW_PAD_X: f32 = 14.0;
    /// Gap between the row icon and title.
    pub(super) const ROW_GAP: f32 = 12.0;
    /// App artwork slot (PixelPerch `DOCK_ROW_ICON` 22).
    pub(super) const ROW_ICON: f32 = 24.0;
    /// Non-app glyph size.
    pub(super) const ROW_GLYPH: f32 = 18.0;
    /// Gap between the field, card and hint footer.
    pub(super) const GAP: f32 = 8.0;

    /// Query text: 17 / 450 (PixelPerch dock field 17).
    pub(super) const FIELD_TEXT: TextStyle = TextStyle::new(17.0, 450.0);
    /// Unfocused hint text.
    pub(super) const UNFOCUSED_TEXT: TextStyle = TextStyle::new(17.0, 450.0);
    /// Unselected row title: 13.5 / 450.
    pub(super) const ROW_TITLE: TextStyle = TextStyle::new(13.5, 450.0);
    /// Selected row title: 13.5 / 600.
    pub(super) const ROW_TITLE_SELECTED: TextStyle = TextStyle::new(13.5, 600.0);
    /// Right-aligned kind label: 11.5 / 500.
    pub(super) const ROW_META: TextStyle = TextStyle::new(11.5, 500.0);
    /// Empty/loading note title: 12.5 / 500.
    pub(super) const NOTE_TITLE: TextStyle = TextStyle::new(12.5, 500.0);
    /// Empty/loading note detail: 11 / 450.
    pub(super) const NOTE_DETAIL: TextStyle = TextStyle::new(11.0, 450.0);
    /// Footer hint key: 11 / 600.
    pub(super) const HINT_KEY: TextStyle = TextStyle::new(11.0, 600.0);
    /// Footer hint label: 11 / 500.
    pub(super) const HINT_LABEL: TextStyle = TextStyle::new(11.0, 500.0);
}

/// The Haze overlay's rendered height for the current content.
pub(super) fn haze_overlay_height(state: &HyperSearchSurface, panel: &PanelTokens) -> f32 {
    let ui = state.search_ui();
    let search = panel.search;
    let content = haze_card_content(ui, &search);
    let total =
        pixel::FIELD_H + pixel::GAP + pixel::CARD_PAD * 2.0 + content + pixel::GAP + search.footer;
    total.clamp(search.overlay_min_height, search.overlay_max_height)
}

/// The desired content height inside the Haze result card.
fn haze_card_content(ui: &SearchUiState, search: &SearchTokens) -> f32 {
    let single = ui.phase.is_unavailable() || ui.snapshot.is_none();
    let base = if single {
        search.empty_height
    } else if ui.pane == SearchPane::Actions {
        actions::action_pane_height(ui, search, true)
    } else if ui.hit_count() == 0 {
        search.empty_height
    } else {
        ui.hit_count() as f32 * pixel::ROW_H
    };
    let notice = if ui.notice.is_some() {
        search.notice_row + search.row_gap
    } else {
        0.0
    };
    base + notice
}

/// Build the Haze HyperSearch overlay: frosted field pill, result card, hints.
pub(super) fn haze_overlay_view(state: &HyperSearchSurface, tokens: &ThemeTokens) -> El {
    let bar = tokens.bar();
    let panel = tokens.panel();
    let search = panel.search;
    let height = haze_overlay_height(state, &panel);
    let unfocused = state.machine.is_unfocused_hint();
    let card_h = (height - pixel::FIELD_H - pixel::GAP * 2.0 - search.footer).max(0.0);
    let mut shell = col()
        .key("hypersearch-panel")
        .w(search.overlay_width)
        .h(height)
        .gap(0.0)
        .hit()
        .role("dialog")
        .label_static("HyperSearch")
        .on_press_tx(|s: &mut HyperSearchSurface, tx: &mut Tx| {
            if s.machine.is_unfocused_hint() {
                s.enter_focused(tx);
            }
        })
        .child(haze_field(state, unfocused))
        .child(el().h(pixel::GAP))
        .child(haze_card(state, &bar, &panel, card_h))
        .child(el().h(pixel::GAP))
        .child(haze_footer(state, &bar, &search));
    if let Some(confirm) = state.search_ui().confirm_uninstall.as_ref() {
        shell = shell.child(crate::search::confirm_overlay(state, &bar, &panel, confirm));
    }
    col()
        .key("hypersearch-canvas")
        .w_full()
        .h_full()
        .fill(tokens::TRANSPARENT)
        .items_center()
        .justify_start()
        .pt(search.overlay_top)
        .on_key_preview(hypersearch_key_preview)
        .child(shell)
}

/// The frosted dark-purple field pill with magnifier and real query input.
fn haze_field(state: &HyperSearchSurface, unfocused: bool) -> El {
    let field = row()
        .key("hypersearch-field")
        .w_full()
        .h(pixel::FIELD_H)
        .radius(pixel::FIELD_RADIUS)
        .fill(pixel::FIELD_BOTTOM)
        .linear_gradient(PI, [(0.0, pixel::FIELD_TOP), (1.0, pixel::FIELD_BOTTOM)])
        .border_gradient(1.0, pixel::RIM_TOP, pixel::RIM_BOTTOM)
        .px(pixel::FIELD_PAD_X)
        .gap(pixel::FIELD_GAP)
        .items_center()
        .child(icon(&icons::SEARCH, pixel::FIELD_ICON_SIZE).color(pixel::FIELD_ICON));
    if unfocused {
        return field
            .hit()
            .role("button")
            .label_static(UNFOCUSED_HINT)
            .help(UNFOCUSED_HINT)
            .focusable(true)
            .on_press_tx(|s: &mut HyperSearchSurface, tx: &mut Tx| {
                s.enter_focused(tx);
            })
            .child(
                text(String::from(UNFOCUSED_HINT))
                    .key("hypersearch-unfocused-hint")
                    .font(pixel::UNFOCUSED_TEXT)
                    .color(pixel::FIELD_ICON),
            );
    }
    field.child(
        text_input(&state.input, pixel::FIELD_TEXT)
            .key(INPUT_KEY)
            .grow(1.0)
            .min_w(0.0)
            .single_line()
            .placeholder(INPUT_PLACEHOLDER, pixel::PLACEHOLDER)
            .label_static(INPUT_PLACEHOLDER)
            .on_edit(|s: &mut HyperSearchSurface| &mut s.input)
            .on_input_change(|s: &mut HyperSearchSurface, _tx| {
                let text = s.input.text.clone();
                s.apply_surface_event(SearchUiEvent::EditQuery(text));
            })
            .on_input_key(overlay_input_key)
            .on_submit(|s: &mut HyperSearchSurface, tx: &mut Tx| {
                let _ = s.apply_event(HyperSearchEvent::Search(SearchUiEvent::Activate), tx);
            }),
    )
}

/// The rounded result card holding rows, action pane or an honest note.
fn haze_card(state: &HyperSearchSurface, bar: &BarTokens, panel: &PanelTokens, height: f32) -> El {
    let search = panel.search;
    let ui = state.search_ui();
    let single = ui.phase.is_unavailable() || ui.snapshot.is_none();
    let body = if let Some(reason) = ui.phase.unavailable_reason() {
        haze_note(
            bar,
            &search,
            "search-unavailable",
            format!("Search is unavailable: {reason}"),
            Some(String::from("Type a new query to try again")),
        )
    } else if single {
        let (key, note) = match ui.phase {
            SearchPhase::Idle => (
                "search-idle",
                String::from("Type to search apps, settings and files"),
            ),
            SearchPhase::Loading | SearchPhase::Ready | SearchPhase::Unavailable { .. } => {
                ("search-loading", String::from("Searching..."))
            }
        };
        haze_note(bar, &search, key, note, None)
    } else if ui.pane == SearchPane::Actions {
        actions::action_pane(state, bar, &search, true)
    } else if ui.hit_count() == 0 {
        let note = ui
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.empty_reason.clone())
            .unwrap_or_else(|| {
                let query = ui
                    .snapshot
                    .as_ref()
                    .map_or("", |snapshot| snapshot.query.as_str());
                format!("No results for \"{query}\"")
            });
        haze_note(bar, &search, "search-empty", note, None)
    } else {
        haze_results(state, bar)
    };
    let mut card = col()
        .key("hypersearch-card")
        .w_full()
        .h(height.max(0.0))
        .radius(pixel::CARD_RADIUS)
        .clip_rounded(pixel::CARD_RADIUS)
        .fill(pixel::CARD_BOTTOM)
        .linear_gradient(PI, [(0.0, pixel::CARD_TOP), (1.0, pixel::CARD_BOTTOM)])
        .border_gradient(1.0, pixel::RIM_TOP, pixel::RIM_BOTTOM)
        .padding(pixel::CARD_PAD)
        .gap(0.0)
        .child(body);
    if let Some(notice) = &ui.notice {
        card = card.child(
            row()
                .w_full()
                .h(search.notice_row)
                .key("search-notice")
                .role("status")
                .items_center()
                .child(
                    text(notice.clone())
                        .font(pixel::NOTE_DETAIL)
                        .color(bar.text_secondary)
                        .truncate(),
                ),
        );
    }
    card
}

/// A centred honest note for loading, empty and unavailable states.
fn haze_note(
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
                .font(pixel::NOTE_TITLE)
                .color(bar.text_secondary)
                .align(Align::Center),
        );
    if let Some(detail) = detail {
        column = column.child(
            text(detail)
                .font(pixel::NOTE_DETAIL)
                .color(bar.text_secondary)
                .align(Align::Center),
        );
    }
    column
}

/// The flat PixelPerch-style result list: rows, selected cyan, kind labels.
fn haze_results<S: SearchSurface>(state: &S, bar: &BarTokens) -> El {
    let ui = state.search_ui();
    let mut list = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .key("search-results")
        .role("listbox")
        .label_static("Search results")
        .gap(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(tokens::PANEL_SCROLL_FADE);
    let Some(snapshot) = &ui.snapshot else {
        return list;
    };
    let mut flat = 0usize;
    for section in &snapshot.sections {
        for hit in &section.hits {
            list = list.child(haze_row(state, bar, hit, flat));
            flat += 1;
        }
    }
    list
}

/// One Haze result row: coloured icon, title, right-aligned kind; cyan when chosen.
fn haze_row<S: SearchSurface>(state: &S, bar: &BarTokens, hit: &SearchHit, index: usize) -> El {
    let ui = state.search_ui();
    let selected = ui.selected.as_ref() == Some(&hit.id);
    let (title_style, title_ink, meta_ink, glyph_ink) = if selected {
        (
            pixel::ROW_TITLE_SELECTED,
            pixel::SELECT_INK,
            pixel::SELECT_INK.alpha(0.72),
            pixel::SELECT_INK,
        )
    } else {
        (
            pixel::ROW_TITLE,
            tokens::TEXT_PRIMARY,
            tokens::TEXT_SECONDARY,
            tokens::TEXT_SECONDARY,
        )
    };
    let subtitle = if hit.subtitle.trim().is_empty() {
        actions::hit_kind_label(hit).to_owned()
    } else {
        hit.subtitle.clone()
    };
    let label = format!("{}: {}", hit.title, subtitle);
    let id = hit.id.clone();
    let kind = haze_kind_label(hit);
    let mut row_el = row()
        .w_full()
        .h(pixel::ROW_H)
        .key(results::hit_key(index))
        .radius(pixel::ROW_RADIUS)
        .px(pixel::ROW_PAD_X)
        .gap(pixel::ROW_GAP)
        .items_center()
        .fill(if selected {
            pixel::SELECT_BOTTOM
        } else {
            tokens::TRANSPARENT
        })
        .hit()
        .role("option")
        .label(label.clone())
        .help(label)
        .focusable(true)
        .focus_selected(selected)
        .hover(if selected {
            tokens::TRANSPARENT
        } else {
            pixel::ROW_HOVER
        })
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut S| {
            s.apply_surface_event(SearchUiEvent::SelectHit(id.clone()));
            s.apply_surface_event(SearchUiEvent::Activate);
        })
        .child(haze_hit_icon(state, hit, glyph_ink))
        .child(
            text(hit.title.clone())
                .font(title_style)
                .color(title_ink)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        );
    if let Some(kind) = kind {
        row_el = row_el.child(text(kind).font(pixel::ROW_META).color(meta_ink).truncate());
    }
    if selected {
        row_el =
            row_el.linear_gradient(PI, [(0.0, pixel::SELECT_TOP), (1.0, pixel::SELECT_BOTTOM)]);
    }
    row_el
}

/// The right-aligned kind label: "App", "Settings", "File"; none for Web.
fn haze_kind_label(hit: &SearchHit) -> Option<String> {
    if hit.kind == HitKind::Web {
        return None;
    }
    let label = match actions::hit_kind_label(hit) {
        "Application" => "App",
        "Setting" => "Settings",
        other => other,
    };
    (!label.is_empty()).then(|| label.to_owned())
}

/// A hit's leading artwork: real app icon pixels, else its neutral glyph.
fn haze_hit_icon<S: SearchSurface>(state: &S, hit: &SearchHit, ink: Color) -> El {
    let frame = el().size(pixel::ROW_ICON, pixel::ROW_ICON).center();
    match &hit.icon {
        IconRef::App(id) => match state.app_icon(id) {
            Some(pixels) => frame.child(el().w_full().h_full().pixels_fit(pixels, SurfaceFit::Fit)),
            None => frame.child(icon(&icons::GRID, pixel::ROW_GLYPH).color(ink)),
        },
        IconRef::Glyph(glyph) => {
            frame.child(icon(results::glyph_icon(*glyph), pixel::ROW_GLYPH).color(ink))
        }
        IconRef::None => frame.child(icon(&icons::SEARCH, pixel::ROW_GLYPH).color(ink)),
    }
}

/// The keyboard hint strip under the Haze result card (same bindings as iOS).
fn haze_footer(state: &HyperSearchSurface, bar: &BarTokens, search: &SearchTokens) -> El {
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
            if commands::is_quick_command_hit(hit) && hit.primary == SearchActionKind::CopyPath {
                "Copy"
            } else {
                "Open"
            }
        });
        hints.push(("Enter", enter));
        if let Some(hit) = ui.selected_hit() {
            if actions::action_available(hit, SearchActionKind::Reveal) {
                hints.push(("Ctrl+Enter", "Reveal"));
            }
            if actions::action_available(hit, SearchActionKind::RunAsAdmin) {
                hints.push(("Ctrl+Shift+Enter", "Admin"));
            }
        }
        hints.push(("Tab", "Actions"));
        hints.push(("Esc", "Close"));
    }
    let mut footer = row()
        .w_full()
        .h(search.footer)
        .key("search-footer-hints")
        .role("group")
        .label_static("Search keys")
        .items_center()
        .justify_center()
        .gap(search.hint_gap);
    for (key, label) in hints {
        footer = footer.child(
            row()
                .items_center()
                .gap(search.hint_pair_gap)
                .child(
                    text(String::from(key))
                        .font(pixel::HINT_KEY)
                        .color(tokens::TEXT_PRIMARY),
                )
                .child(
                    text(String::from(label))
                        .font(pixel::HINT_LABEL)
                        .color(bar.text_secondary),
                ),
        );
    }
    footer
}
