//! Token-only HyperSearch overlay view and deterministic headless scenes.

use std::sync::{Arc, Mutex};

use openotch_platform::search::{
    ActionId, ActionTarget, CatalogLauncher, DEFAULT_FILE_LIMIT, HitKind, SearchActionKind,
    SearchScope,
};
use openotch_ui::rune::{AppSpec, Color, Cx, El, Tx, col, icon, row, text, text_input};
use openotch_ui::theme::{BarTokens, PanelTokens, ThemeTokens};
use openotch_ui::{fonts, icons, tokens};

use super::overlay_haze::{haze_overlay_height, haze_overlay_view};
use super::overlay_surface::overlay_input_key;
use super::{
    HyperSearchEvent, HyperSearchFocus, HyperSearchOrigin, HyperSearchState, HyperSearchSurface,
    INPUT_KEY, INPUT_PLACEHOLDER, UNFOCUSED_HINT, hypersearch_key_preview,
};
use crate::Theme;
use crate::search::actions;
use crate::search::state::{PendingAction, SearchPane, SearchPhase, SearchUiEvent, SearchUiState};
use crate::search::surface::SearchSurface;
use crate::search::view;
use crate::taskbar::{AppIconBook, SharedAppIconBook};

/// The rendered panel height for the current content, clamped to the tokens.
#[must_use]
pub fn overlay_height(state: &HyperSearchSurface, panel: &PanelTokens) -> f32 {
    if state.theme == Theme::Haze {
        return haze_overlay_height(state, panel);
    }
    let search = panel.search;
    let body = view::body_height(state, panel, search.overlay_width);
    let total = panel.padding * 2.0 + search.overlay_field_height + search.overlay_field_gap + body;
    total.clamp(search.overlay_min_height, search.overlay_max_height)
}

/// Build the HyperSearch overlay view: transparent full-display canvas with
/// one centred panel, input field, shared results/actions body and footer.
#[must_use]
pub fn overlay_view(state: &HyperSearchSurface, tokens: &ThemeTokens) -> El {
    if state.theme == Theme::Haze {
        return haze_overlay_view(state, tokens);
    }
    let bar = tokens.bar();
    let panel = tokens.panel();
    let search = panel.search;
    let height = overlay_height(state, &panel);
    let unfocused = state.machine.is_unfocused_hint();
    let native = state.native_glass_available();
    let fixture_blur = state.fixture_glass();
    let base = col()
        .key("hypersearch-panel")
        .w(search.overlay_width)
        .h(height)
        .radius(search.overlay_radius)
        .padding(panel.padding)
        .gap(search.overlay_field_gap)
        .hit()
        .role("dialog")
        .label_static("HyperSearch")
        .on_press_tx(|s: &mut HyperSearchSurface, tx: &mut Tx| {
            if s.machine.is_unfocused_hint() {
                s.enter_focused(tx);
            }
        });
    let (shell, sheen_color) = match state.theme {
        Theme::Ios => {
            let recipe = openotch_ui::glass::ios::glass();
            let shell = openotch_ui::glass::glass_surface(base, &recipe, native, fixture_blur)
                .radius(search.overlay_radius);
            (shell, Some(recipe.sheen))
        }
        Theme::Material => {
            let recipe = openotch_ui::glass::material::glass();
            let shell = openotch_ui::glass::glass_surface(base, &recipe, native, fixture_blur)
                .radius(search.overlay_radius);
            (shell, Some(recipe.sheen))
        }
        Theme::Nthing => {
            let recipe = openotch_ui::glass::nothing::glass();
            let shell = openotch_ui::glass::glass_surface(base, &recipe, native, fixture_blur)
                .radius(search.overlay_radius);
            (shell, Some(recipe.sheen))
        }
        Theme::Haze => (base, None),
    };
    let mut shell = if let Some(sheen_color) = sheen_color {
        shell.child(openotch_ui::glass::sheen(
            search.overlay_radius,
            sheen_color,
        ))
    } else {
        shell
    };
    shell = shell
        .child(overlay_field(state, &bar, &panel, unfocused))
        .child(view::search_body(state, &bar, &panel, search.overlay_width));
    if let Some(confirm) = state.search_ui().confirm_uninstall.as_ref() {
        shell = shell.child(crate::search::confirm_overlay(state, &bar, &panel, confirm));
    }
    let mut root = col()
        .key("hypersearch-canvas")
        .w_full()
        .h_full()
        .fill(tokens::TRANSPARENT)
        .items_center()
        .justify_start()
        .pt(search.overlay_top)
        .on_key_preview(hypersearch_key_preview);
    if state.fixture_glass_blur > 0.0 {
        root = root.child(crate::taskbar::scenes::backdrop::fixture_wallpaper());
    }
    root.child(shell)
}

fn overlay_field(
    state: &HyperSearchSurface,
    bar: &BarTokens,
    panel: &PanelTokens,
    unfocused: bool,
) -> El {
    let search = panel.search;
    let field = row()
        .key("hypersearch-field")
        .w_full()
        .h(search.overlay_field_height)
        .radius(search.overlay_field_radius)
        .fill(search.overlay_field_fill)
        .px(tokens::SEARCH_OVERLAY_FIELD_PADDING)
        .gap(panel.field_gap)
        .items_center()
        .child(icon(&icons::SEARCH, tokens::SEARCH_OVERLAY_FIELD_ICON).color(bar.text_secondary));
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
                    .font(panel.field_text)
                    .color(bar.text_secondary),
            );
    }
    field.child(
        text_input(&state.input, panel.field_text)
            .key(INPUT_KEY)
            .grow(1.0)
            .min_w(0.0)
            .single_line()
            .placeholder(INPUT_PLACEHOLDER, bar.text_secondary)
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

/// Rune view entry point: derive the theme tokens and render the overlay.
pub fn hypersearch_view(state: &HyperSearchSurface, cx: &mut Cx<HyperSearchSurface>) -> El {
    let native = crate::glass::glass_native(cx) || crate::glass::current_native_glass();
    let _glass_scope = crate::glass::scope_glass_native(native);
    let tokens = ThemeTokens::for_accent(state.theme, state.accent, false);
    overlay_view(state, &tokens)
}

// ---------------------------------------------------------------------------
// Headless scenes (deterministic fixtures, no workers or timers)
// ---------------------------------------------------------------------------

fn scene_search(query: &str) -> SearchUiState {
    let snapshot = openotch_platform::search::fixture_snapshot(
        SearchScope::Global,
        query,
        openotch_platform::search::FIXTURE_NOW_UNIX_SECS,
    );
    let mut ui = SearchUiState::fixture(query, snapshot);
    ui.scope = SearchScope::Global;
    ui.file_limit = DEFAULT_FILE_LIMIT;
    ui
}

fn scene_accent(theme: Theme) -> Color {
    ThemeTokens::for_theme(theme).accent
}

/// Deterministic raw icon book for scenes: every fixture corpus app gets one
/// painted mark from the shared fixture icon helper.
fn fixture_icon_book() -> SharedAppIconBook {
    let corpus = openotch_platform::search::fixture_corpus();
    let mut book = AppIconBook::default();
    book.set_catalog(corpus.apps.into_iter().map(|app| {
        let icon = crate::taskbar::fixture_app_art(app.id.as_str());
        (app.id, icon)
    }));
    Arc::new(Mutex::new(book))
}

/// Build one scene surface with deterministic fixture icon pixels prefilled.
fn scene_surface(machine: HyperSearchState, theme: Theme) -> HyperSearchSurface {
    let mut surface = HyperSearchSurface::fixture(machine, theme, scene_accent(theme));
    surface.set_fixture_wallpaper(crate::glass::FIXTURE_GLASS_BLUR);
    surface.channels.icon_book = Some(fixture_icon_book());
    let _ = surface.ensure_hit_icons();
    surface
}

fn open_scene(
    theme: Theme,
    query: &str,
    select_file: bool,
    pane: SearchPane,
) -> HyperSearchSurface {
    let mut ui = scene_search(query);
    if select_file {
        let file_id = ui
            .hits()
            .find(|hit| {
                hit.kind == openotch_platform::search::HitKind::File
                    && hit.title.to_ascii_lowercase().ends_with(".exe")
            })
            .or_else(|| {
                ui.hits()
                    .find(|hit| hit.kind == openotch_platform::search::HitKind::File)
            })
            .or_else(|| {
                ui.hits()
                    .find(|hit| hit.kind == openotch_platform::search::HitKind::Folder)
            })
            .map(|hit| hit.id.clone());
        if let Some(id) = file_id {
            ui.selected = Some(id);
        }
    }
    ui.pane = pane;
    if pane == SearchPane::Actions {
        ui.action_focus = ui.selected_hit().and_then(actions::first_enabled_action);
    }
    scene_surface(HyperSearchState::open_fixture(ui, pane), theme)
}

fn scene_recent(state: &mut HyperSearchSurface) {
    *state = open_scene(Theme::Ios, "", false, SearchPane::Results);
}

fn scene_results(state: &mut HyperSearchSurface) {
    *state = open_scene(Theme::Ios, "notes", true, SearchPane::Results);
}

fn scene_actions(state: &mut HyperSearchSurface) {
    // Files action pane: Open, Run as administrator (exe-like), Reveal, Copy
    // path; no Uninstall or Pin to Start rows.
    *state = open_scene(Theme::Ios, "keeper", true, SearchPane::Actions);
}

fn scene_app_actions_surface(theme: Theme) -> HyperSearchSurface {
    let mut ui = scene_search("aurora");
    let app_id = ui
        .hits()
        .find(|hit| hit.kind == HitKind::App)
        .map(|hit| hit.id.clone());
    if let Some(id) = app_id {
        ui.selected = Some(id);
    }
    ui.pane = SearchPane::Actions;
    ui.action_focus = ui.selected_hit().and_then(actions::first_enabled_action);
    scene_surface(
        HyperSearchState::open_fixture(ui, SearchPane::Actions),
        theme,
    )
}

fn scene_app_actions(state: &mut HyperSearchSurface) {
    // App action pane: Uninstall is enabled and opens the shared confirm dialog.
    *state = scene_app_actions_surface(Theme::Ios);
}

fn scene_confirm_surface(theme: Theme) -> HyperSearchSurface {
    let mut ui = scene_search("aurora");
    let app_id = ui
        .hits()
        .find(|hit| hit.kind == HitKind::App)
        .map(|hit| hit.id.clone());
    if let Some(id) = app_id {
        ui.selected = Some(id);
    }
    let mut surface = scene_surface(
        HyperSearchState::open_fixture(ui, SearchPane::Results),
        theme,
    );
    surface.apply_surface_event(SearchUiEvent::SelectAction(SearchActionKind::Uninstall));
    surface
}

/// Select the first packaged app hit in the deterministic fixture.
fn select_packaged_app(ui: &mut SearchUiState) -> bool {
    let selected = ui
        .hits()
        .find(|hit| {
            matches!(
                &hit.target,
                ActionTarget::App {
                    launcher: CatalogLauncher::Aumid(_),
                    ..
                }
            )
        })
        .map(|hit| hit.id.clone());
    if let Some(id) = selected {
        ui.selected = Some(id);
        true
    } else {
        false
    }
}

fn scene_msix_confirm_surface(theme: Theme) -> HyperSearchSurface {
    let mut ui = scene_search("cobalt");
    let _ = select_packaged_app(&mut ui);
    let mut surface = scene_surface(
        HyperSearchState::open_fixture(ui, SearchPane::Results),
        theme,
    );
    surface.apply_surface_event(SearchUiEvent::SelectAction(SearchActionKind::Uninstall));
    surface
}

fn scene_msix_progress_surface(theme: Theme) -> HyperSearchSurface {
    let mut ui = scene_search("cobalt");
    let _ = select_packaged_app(&mut ui);
    if let Some(hit) = ui.selected_hit().cloned() {
        ui.pending_action = Some(PendingAction {
            hit_id: hit.id,
            action: SearchActionKind::Uninstall,
            id: ActionId(1),
            progress: Some(42),
        });
    }
    scene_surface(
        HyperSearchState::open_fixture(ui, SearchPane::Results),
        theme,
    )
}

fn scene_unfocused(state: &mut HyperSearchSurface) {
    let ui = scene_search("");
    *state = scene_surface(
        HyperSearchState::opening_fixture(
            HyperSearchFocus::Unfocused,
            HyperSearchOrigin::Hotkey,
            ui,
        ),
        Theme::Ios,
    );
}

fn scene_quick_commands(state: &mut HyperSearchSurface) {
    let ui = scene_search("10 km to miles");
    let mut surface = scene_surface(
        HyperSearchState::open_fixture(ui, SearchPane::Results),
        Theme::Ios,
    );
    let _ = surface.set_quick_commands(true);
    *state = surface;
}

fn scene_loading(state: &mut HyperSearchSurface) {
    let ui = SearchUiState {
        scope: SearchScope::Global,
        file_limit: DEFAULT_FILE_LIMIT,
        query: String::from("note"),
        phase: SearchPhase::Loading,
        ..SearchUiState::default()
    };
    *state = scene_surface(
        HyperSearchState::opening_fixture(
            HyperSearchFocus::Requested,
            HyperSearchOrigin::Hotkey,
            ui,
        ),
        Theme::Ios,
    );
}

fn scene_empty(state: &mut HyperSearchSurface) {
    let mut corpus = openotch_platform::search::fixture_corpus();
    corpus.options.show_recent_when_empty = false;
    let query = openotch_platform::search::fixture_query(SearchScope::Global, "");
    let snapshot = openotch_platform::search::query(
        &corpus,
        &query,
        openotch_platform::search::FIXTURE_NOW_UNIX_SECS,
    );
    let mut ui = SearchUiState::fixture("", snapshot);
    ui.scope = SearchScope::Global;
    *state = scene_surface(
        HyperSearchState::open_fixture(ui, SearchPane::Results),
        Theme::Ios,
    );
}

fn scene_unavailable(state: &mut HyperSearchSurface) {
    let mut ui = SearchUiState::unavailable("The search worker could not start");
    ui.scope = SearchScope::Global;
    *state = scene_surface(
        HyperSearchState::open_fixture(ui, SearchPane::Results),
        Theme::Ios,
    );
}

fn scene_theme_results(theme: Theme) -> fn(&mut HyperSearchSurface) {
    match theme {
        Theme::Material => |state: &mut HyperSearchSurface| {
            *state = open_scene(Theme::Material, "notes", true, SearchPane::Results);
        },
        Theme::Haze => |state: &mut HyperSearchSurface| {
            *state = open_scene(Theme::Haze, "notes", true, SearchPane::Results);
        },
        Theme::Nthing => |state: &mut HyperSearchSurface| {
            *state = open_scene(Theme::Nthing, "notes", true, SearchPane::Results);
        },
        Theme::Ios => scene_results,
    }
}

/// One named HyperSearch headless scene.
pub type HyperSearchScene = (&'static str, fn(&mut HyperSearchSurface));

/// Headless HyperSearch snapshot scenes shared by the app's spec and tests.
pub const HYPERSEARCH_SCENES: &[HyperSearchScene] = &[
    ("hypersearch-recent", scene_recent),
    ("hypersearch-quick-commands", scene_quick_commands),
    ("hypersearch-results", scene_results),
    ("hypersearch-actions", scene_actions),
    ("hypersearch-app-actions", scene_app_actions),
    ("hypersearch-confirm", |state| {
        *state = scene_confirm_surface(Theme::Ios);
    }),
    ("hypersearch-material-confirm", |state| {
        *state = scene_confirm_surface(Theme::Material);
    }),
    ("hypersearch-haze-confirm", |state| {
        *state = scene_confirm_surface(Theme::Haze);
    }),
    ("hypersearch-nothing-confirm", |state| {
        *state = scene_confirm_surface(Theme::Nthing);
    }),
    ("hypersearch-msix-confirm", |state| {
        *state = scene_msix_confirm_surface(Theme::Ios);
    }),
    ("hypersearch-msix-progress", |state| {
        *state = scene_msix_progress_surface(Theme::Ios);
    }),
    ("hypersearch-unfocused", scene_unfocused),
    ("hypersearch-loading", scene_loading),
    ("hypersearch-empty", scene_empty),
    ("hypersearch-unavailable", scene_unavailable),
    ("hypersearch-material-results", |state| {
        scene_theme_results(Theme::Material)(state)
    }),
    ("hypersearch-haze-results", |state| {
        scene_theme_results(Theme::Haze)(state)
    }),
    ("hypersearch-nothing-results", |state| {
        scene_theme_results(Theme::Nthing)(state)
    }),
];

/// The Rune application specification for headless HyperSearch scenes.
#[must_use]
pub fn hypersearch_app_spec() -> AppSpec<HyperSearchSurface> {
    AppSpec {
        fonts: fonts::FONTS,
        families: (fonts::SANS_FAMILY, fonts::MONO_FAMILY),
        scenes: HYPERSEARCH_SCENES,
        ..AppSpec::new(
            "Openotch HyperSearch",
            (
                tokens::SEARCH_OVERLAY_WIDTH,
                tokens::SEARCH_OVERLAY_MAX_HEIGHT,
            ),
            HyperSearchSurface::default,
            hypersearch_view,
        )
    }
}
