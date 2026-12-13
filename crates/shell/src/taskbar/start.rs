//! The Start panel above the left island.
//!
//! It keeps the app roster the dock already owns and adds no index or scanner:
//! a real search field, a pinned grid, a recommended list, an alphabetical All
//! apps page and a user footer. The field holds keyboard focus while the panel
//! is open, arrows move a visible cursor, Enter launches the app under it and
//! Escape clears the query before it closes the panel.

use openotch_platform::taskbar::AppEntry;
use openotch_ui::rune::{
    Align, El, Key, KeyEvent, ScrollSpec, TextEdit, Tx, col, el, icon, row, text, text_input,
};
use openotch_ui::theme::BarTokens;
use openotch_ui::tokens;
use openotch_ui::{icons, icons_ios};

use super::BarState;
use super::StartPage;
use super::view::{activate, app_label, entry};

/// The Start panel body.
pub(super) fn start_panel(state: &BarState, bar: &BarTokens) -> El {
    let query = state.search_text.trim();
    let body = if !query.is_empty() {
        results(state, bar, query)
    } else if state.start_page == StartPage::All {
        all_apps(state, bar)
    } else {
        home(state, bar)
    };
    col()
        .w_full()
        .h_full()
        .gap(tokens::BAR_PANEL_GAP)
        .child(header(state, bar))
        .child(search_field(state, bar))
        .child(body)
        .child(footer(bar))
}

/// The compact header: Start and the date, or All apps and a Back target.
fn header(state: &BarState, bar: &BarTokens) -> El {
    if state.start_page == StartPage::All && state.search_text.trim().is_empty() {
        return row()
            .w_full()
            .h(tokens::BAR_PANEL_HEADER_HEIGHT)
            .items_center()
            .gap(tokens::BAR_PANEL_GAP)
            .child(
                text(String::from("All apps"))
                    .font(tokens::BAR_PANEL_HEADER_TEXT)
                    .color(bar.text)
                    .grow(1.0),
            )
            .child(
                el().size(tokens::BAR_PANEL_BACK_WIDTH, tokens::BAR_PANEL_BACK_HEIGHT)
                    .key("start-back")
                    .radius(tokens::BAR_PANEL_BACK_HEIGHT / 2.0)
                    .fill(bar.segment)
                    .center()
                    .hit()
                    .role("button")
                    .label_static("Back to Start")
                    .focusable(true)
                    .hover(bar.hover)
                    .press_scale(tokens::PRESS_SCALE)
                    .on_press(|s: &mut BarState| {
                        s.start_page = StartPage::Home;
                        s.start_focus = None;
                    })
                    .child(
                        text(String::from("Back"))
                            .font(tokens::BAR_PANEL_META_TEXT)
                            .color(bar.text),
                    ),
            );
    }
    row()
        .w_full()
        .h(tokens::BAR_PANEL_HEADER_HEIGHT)
        .items_center()
        .gap(tokens::BAR_PANEL_GAP)
        .child(
            text(String::from("Start"))
                .font(tokens::BAR_PANEL_HEADER_TEXT)
                .color(bar.text),
        )
        .child(
            text(state.date_label.clone())
                .font(tokens::BAR_PANEL_META_TEXT)
                .color(bar.text_secondary)
                .grow(1.0)
                .align(Align::End)
                .truncate(),
        )
}

/// The real single-line search field.
fn search_field(state: &BarState, bar: &BarTokens) -> El {
    row()
        .key("start-search-row")
        .w_full()
        .h(tokens::BAR_PANEL_FIELD_HEIGHT)
        .radius(tokens::BAR_PANEL_FIELD_HEIGHT / 2.0)
        .fill(bar.segment)
        .px(tokens::BAR_PANEL_PADDING)
        .gap(tokens::BAR_ISLAND_GAP)
        .items_center()
        .child(icon(&icons::SEARCH, tokens::BAR_ISLAND_TRAY_GLYPH).color(bar.text_secondary))
        .child(
            text_input(&state.search_edit, bar.label_text)
                .key("start-search-field")
                .grow(1.0)
                .min_w(0.0)
                .single_line()
                .placeholder("Search apps", bar.text_secondary)
                .label_static("Search apps")
                .autofocus()
                .on_edit(|s: &mut BarState| &mut s.search_edit)
                .on_input_change(|s: &mut BarState, _tx| {
                    s.sync_search_text();
                    s.start_focus = first_result(s);
                })
                .on_input_key(start_key)
                .on_submit(|s: &mut BarState, _tx| activate_focused(s)),
        )
}

/// The Home page: pinned grid, recommended list and the user footer.
fn home(state: &BarState, bar: &BarTokens) -> El {
    let pinned = state.apps.pinned_indices();
    let recent = state.apps.recent_indices();
    let mut body = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::BAR_PANEL_GAP)
        .scroll(ScrollSpec::default());
    body = body
        .child(
            row()
                .w_full()
                .h(tokens::BAR_PANEL_SECTION_HEIGHT)
                .items_center()
                .gap(tokens::BAR_PANEL_GAP)
                .key("start-section-pinned")
                .child(
                    text(String::from("Pinned"))
                        .font(tokens::BAR_PANEL_SECTION_TEXT)
                        .color(bar.text_secondary)
                        .grow(1.0),
                )
                .child(all_apps_action(bar)),
        )
        .child(if pinned.is_empty() {
            empty_note(bar, "No pinned apps yet")
        } else {
            pinned_grid(state, bar, &pinned)
        });
    body = body
        .child(
            text(String::from("Recommended"))
                .font(tokens::BAR_PANEL_SECTION_TEXT)
                .color(bar.text_secondary)
                .key("start-section-recommended")
                .h(tokens::BAR_PANEL_SECTION_HEIGHT),
        )
        .child(if recent.is_empty() {
            empty_note(bar, "Nothing is running on this display")
        } else {
            recent_list(state, bar, &recent)
        });
    body
}

/// The "All apps" action inside the Pinned header.
fn all_apps_action(bar: &BarTokens) -> El {
    row()
        .h(tokens::BAR_PANEL_SECTION_HEIGHT)
        .gap(tokens::BAR_LABEL_GAP)
        .items_center()
        .key("start-all-apps")
        .hit()
        .role("button")
        .label_static("All apps")
        .help("All apps")
        .focusable(true)
        .on_press(|s: &mut BarState| {
            s.start_page = StartPage::All;
            s.start_focus = None;
        })
        .child(
            text(String::from("All apps"))
                .font(tokens::BAR_PANEL_META_TEXT)
                .color(bar.text_secondary),
        )
        .child(
            icon(
                &icons_ios::CHEVRON_DOWN_ICON,
                tokens::BAR_PANEL_META_TEXT.size,
            )
            .color(bar.text_secondary)
            .rotate(-std::f32::consts::FRAC_PI_2),
        )
}

/// The four-column pinned grid.
fn pinned_grid(state: &BarState, bar: &BarTokens, indices: &[usize]) -> El {
    let mut rows = col().w_full().gap(tokens::BAR_PANEL_GAP);
    for chunk in indices.chunks(tokens::BAR_PANEL_GRID_COLUMNS) {
        let mut line = row().w_full().gap(tokens::BAR_PANEL_GAP);
        for &index in chunk {
            if let Some(app) = entry(state, index) {
                line = line.child(start_cell(state, bar, index, app));
            }
        }
        if chunk.len() < tokens::BAR_PANEL_GRID_COLUMNS {
            line =
                line.child(el().grow(tokens::BAR_PANEL_GRID_COLUMNS as f32 - chunk.len() as f32));
        }
        rows = rows.child(line);
    }
    rows
}

/// One pinned app cell: the 56 pt mark over a 12 pt name.
fn start_cell(state: &BarState, bar: &BarTokens, index: usize, app: &AppEntry) -> El {
    let hwnd = app.windows.first().map_or(0, |window| window.hwnd);
    let id = app.id.clone();
    let focused = state.start_focus == Some(index);
    let mut cell = col()
        .grow(1.0)
        .max_w(tokens::BAR_PANEL_CELL_MAX)
        .h(tokens::BAR_PANEL_TILE)
        .key(format!("start-app-{index}"))
        .radius(tokens::BAR_ISLAND_TILE_RADIUS)
        .center()
        .gap(tokens::BAR_LABEL_GAP)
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
            tokens::BAR_PANEL_PINNED_ICON,
        ))
        .child(
            text(app.name.clone())
                .font(tokens::BAR_DOCK_LABEL_TEXT)
                .color(bar.text_secondary)
                .truncate(),
        );
    if focused {
        cell = cell.border(tokens::BAR_ISLAND_RIM_WIDTH, bar.accent);
    }
    cell
}

/// The two-column recommended list.
fn recent_list(state: &BarState, bar: &BarTokens, indices: &[usize]) -> El {
    let mut grid = col().w_full().gap(tokens::BAR_LABEL_GAP);
    for chunk in indices.chunks(2) {
        let mut line = row().w_full().gap(tokens::BAR_PANEL_GAP);
        for &index in chunk {
            if let Some(app) = entry(state, index) {
                line = line.child(recent_cell(state, bar, index, app));
            }
        }
        if chunk.len() == 1 {
            line = line.child(el().grow(1.0));
        }
        grid = grid.child(line);
    }
    grid
}

/// One recent app: a 28 pt mark, its name and its window title.
fn recent_cell(state: &BarState, bar: &BarTokens, index: usize, app: &AppEntry) -> El {
    let hwnd = app.windows.first().map_or(0, |window| window.hwnd);
    let id = app.id.clone();
    let focused = state.start_focus == Some(index);
    let detail = window_detail(app);
    let mut cell = row()
        .grow(1.0)
        .min_w(0.0)
        .h(tokens::BAR_PANEL_RECENT_HEIGHT)
        .key(format!("start-recent-{index}"))
        .radius(tokens::BAR_ISLAND_TILE_RADIUS)
        .px(tokens::BAR_ISLAND_GAP)
        .gap(tokens::BAR_LABEL_GAP + tokens::BAR_LABEL_GAP)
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
            tokens::BAR_PANEL_RECENT_ICON,
        ))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(tokens::BAR_LABEL_GAP)
                .child(
                    text(app.name.clone())
                        .font(tokens::BAR_PANEL_TITLE_TEXT)
                        .color(bar.text)
                        .truncate(),
                )
                .child(
                    text(detail)
                        .font(tokens::BAR_PANEL_BODY_TEXT)
                        .color(bar.text_secondary)
                        .truncate(),
                ),
        );
    if focused {
        cell = cell.border(tokens::BAR_ISLAND_RIM_WIDTH, bar.accent);
    }
    cell
}

/// The user footer: a neutral avatar, the product name and the power target.
fn footer(bar: &BarTokens) -> El {
    row()
        .w_full()
        .h(tokens::BAR_PANEL_FOOTER_HEIGHT)
        .items_center()
        .gap(tokens::BAR_PANEL_GAP)
        .child(
            el().size(tokens::BAR_PANEL_AVATAR, tokens::BAR_PANEL_AVATAR)
                .radius(tokens::BAR_PANEL_AVATAR / 2.0)
                .fill(bar.segment)
                .border(tokens::BAR_ISLAND_RIM_WIDTH, bar.rim)
                .center()
                .child(avatar_glyph(bar)),
        )
        .child(
            text(String::from("Openotch"))
                .font(tokens::BAR_PANEL_TITLE_TEXT)
                .color(bar.text)
                .grow(1.0),
        )
        .child(power_target(bar))
}

/// A neutral person mark for the footer avatar: a head and a shoulders arc.
fn avatar_glyph(bar: &BarTokens) -> El {
    let size = tokens::BAR_PANEL_AVATAR_GLYPH;
    let ink = bar.text_secondary;
    el().size(size, size)
        .child(
            el().absolute(size * 0.30, size * 0.10)
                .size(size * 0.40, size * 0.40)
                .radius(size * 0.20)
                .fill(ink),
        )
        .child(
            el().absolute(size * 0.16, size * 0.58)
                .w(size * 0.68)
                .h(size * 0.38)
                .radius(size * 0.19)
                .fill(ink),
        )
}

/// The power target: an original power ring, not a borrowed glyph.
fn power_target(bar: &BarTokens) -> El {
    let size = tokens::BAR_PANEL_POWER;
    el().size(size, size)
        .key("start-power")
        .radius(size / 2.0)
        .center()
        .hit()
        .role("button")
        .label_static("Power")
        .help("Power")
        .focusable(true)
        .hover(bar.hover)
        .press_scale(tokens::PRESS_SCALE)
        .on_press(|s: &mut BarState| {
            s.flyout.close();
            s.notice = Some(String::from(
                "Power actions are not available in this build",
            ));
        })
        .child(power_glyph(bar))
}

/// A power ring with a stem and a gap at the top.
fn power_glyph(bar: &BarTokens) -> El {
    let glyph = tokens::BAR_PANEL_POWER_GLYPH;
    let stroke = tokens::BAR_PANEL_POWER_STROKE;
    el().size(glyph, glyph)
        .child(
            el().absolute(0.0, 0.0)
                .size(glyph, glyph)
                .radius(glyph / 2.0)
                .border(stroke, bar.text_secondary),
        )
        .child(
            el().absolute(glyph / 2.0 - stroke, -1.0)
                .w(stroke * 2.0)
                .h(stroke * 3.0)
                .fill(super::view::menu_fill(bar)),
        )
        .child(
            el().absolute(glyph / 2.0 - stroke / 2.0, 1.0)
                .w(stroke)
                .h(glyph / 2.0)
                .radius(stroke / 2.0)
                .fill(bar.text_secondary),
        )
}

/// The All apps page: every app, alphabetically, in two columns.
fn all_apps(state: &BarState, bar: &BarTokens) -> El {
    let order = all_order(state);
    let mut grid = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::BAR_LABEL_GAP)
        .scroll(ScrollSpec::default());
    if order.is_empty() {
        grid = grid.child(empty_note(bar, "No apps are open on this display"));
    }
    for chunk in order.chunks(2) {
        let mut line = row().w_full().gap(tokens::BAR_PANEL_GAP);
        for &index in chunk {
            if let Some(app) = entry(state, index) {
                line = line.child(app_row(state, bar, index, app, "start-app-row"));
            }
        }
        if chunk.len() == 1 {
            line = line.child(el().grow(1.0));
        }
        grid = grid.child(line);
    }
    grid
}

/// The search results for the current query.
fn results(state: &BarState, bar: &BarTokens, query: &str) -> El {
    let order = state.apps.search(query);
    let mut list = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::BAR_LABEL_GAP)
        .scroll(ScrollSpec::default());
    if order.is_empty() {
        list = list.child(empty_note(bar, format!("No apps match {query}")));
    }
    for index in order {
        if let Some(app) = entry(state, index) {
            list = list.child(app_row(state, bar, index, app, "start-result"));
        }
    }
    list
}

/// One selectable list row with its 28 pt mark and window detail.
fn app_row(
    state: &BarState,
    bar: &BarTokens,
    index: usize,
    app: &AppEntry,
    prefix: &'static str,
) -> El {
    let hwnd = app.windows.first().map_or(0, |window| window.hwnd);
    let id = app.id.clone();
    let focused = state.start_focus == Some(index);
    let detail = window_detail(app);
    let mut row = row()
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .h(tokens::BAR_PANEL_ROW_HEIGHT)
        .key(format!("{prefix}-{index}"))
        .radius(tokens::BAR_ISLAND_TILE_RADIUS)
        .px(tokens::BAR_PANEL_GAP)
        .gap(tokens::BAR_PANEL_GAP)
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
            tokens::BAR_PANEL_RECENT_ICON,
        ));
    let mut labels = col().grow(1.0).min_w(0.0).gap(tokens::BAR_LABEL_GAP).child(
        text(app.name.clone())
            .font(tokens::BAR_PANEL_TITLE_TEXT)
            .color(bar.text)
            .truncate(),
    );
    if !detail.is_empty() {
        labels = labels.child(
            text(detail)
                .font(tokens::BAR_PANEL_BODY_TEXT)
                .color(bar.text_secondary)
                .truncate(),
        );
    }
    row = row.child(labels);
    if focused {
        row = row.border(tokens::BAR_ISLAND_RIM_WIDTH, bar.accent);
    }
    row
}

/// The app's window title, with an honest suffix when it owns more than one.
///
/// A window title that merely repeats the app name (Calculator's "Calculator")
/// is never drawn as a duplicate subtitle: the row reports the running state
/// instead, or the minimized state when that is the truth.
fn window_detail(app: &AppEntry) -> String {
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
        count => format!("{title} · {count} windows"),
    }
}

/// A centred empty line inside the Start body.
fn empty_note(bar: &BarTokens, note: impl Into<String>) -> El {
    el().w_full()
        .grow(1.0)
        .min_h(tokens::BAR_PANEL_EMPTY_HEIGHT)
        .center()
        .child(
            text(note.into())
                .font(tokens::BAR_PANEL_BODY_TEXT)
                .color(bar.text_secondary),
        )
}

/// The selectable apps on the current Start page.
fn selectable(state: &BarState) -> Vec<usize> {
    let query = state.search_text.trim();
    if !query.is_empty() {
        return state.apps.search(query);
    }
    match state.start_page {
        StartPage::Home => home_order(state),
        StartPage::All => all_order(state),
    }
}

/// Pinned apps then recent apps, in the dock's stable order.
fn home_order(state: &BarState) -> Vec<usize> {
    let mut order = state.apps.pinned_indices();
    for index in state.apps.recent_indices() {
        if !order.contains(&index) {
            order.push(index);
        }
    }
    order
}

/// Every app, alphabetically, for the All apps page.
fn all_order(state: &BarState) -> Vec<usize> {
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

/// The first matching app, so a typed query starts with a visible cursor.
fn first_result(state: &BarState) -> Option<usize> {
    state.apps.search(state.search_text.trim()).first().copied()
}

/// Move the visible cursor by `delta`, clamped to the current list.
fn move_focus(state: &mut BarState, delta: isize) {
    let order = selectable(state);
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

/// The Start field's key handler.
fn start_key(state: &mut BarState, event: &KeyEvent, _tx: &mut Tx) -> bool {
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
            let step = if state.start_page == StartPage::Home && state.search_text.trim().is_empty()
            {
                tokens::BAR_PANEL_GRID_COLUMNS as isize
            } else {
                1
            };
            move_focus(state, -step);
            true
        }
        Key::Down => {
            let step = if state.start_page == StartPage::Home && state.search_text.trim().is_empty()
            {
                tokens::BAR_PANEL_GRID_COLUMNS as isize
            } else {
                1
            };
            move_focus(state, step);
            true
        }
        Key::Left if state.search_text.trim().is_empty() => {
            move_focus(state, -1);
            true
        }
        Key::Right if state.search_text.trim().is_empty() => {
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

/// Launch the app under the visible cursor.
fn activate_focused(state: &mut BarState) {
    let order = selectable(state);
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
