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
use openotch_ui::theme::{BarTokens, PanelTokens, StartPlanKind};
use openotch_ui::tokens;
use openotch_ui::{icons, icons_ios};

use super::BarState;
use super::StartPage;
use super::panels::PanelRoom;
use super::view::{activate, app_label, entry};

/// The Start panel body.
pub(super) fn start_panel(state: &BarState, bar: &BarTokens, room: PanelRoom) -> El {
    let query = state.search_text.trim();
    let panel = state.tokens().panel();
    let body = if !query.is_empty() {
        results(state, bar, &panel, query)
    } else if state.start_page == StartPage::All {
        all_apps(state, bar, &panel)
    } else {
        home(state, bar, &panel, room)
    };
    col()
        .w_full()
        .h_full()
        .gap(panel.gap)
        .child(header(state, bar, &panel))
        .child(search_field(state, bar, &panel, room))
        .child(body)
        .child(footer(bar, &panel))
}

/// The compact header: Start and the date, or All apps and a Back target.
fn header(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    if state.start_page == StartPage::All && state.search_text.trim().is_empty() {
        return row()
            .w_full()
            .h(panel.header)
            .items_center()
            .gap(panel.gap)
            .child(
                text(String::from("All apps"))
                    .font(panel.title_text)
                    .color(bar.text)
                    .grow(1.0),
            )
            .child(
                el().size(tokens::BAR_PANEL_BACK_WIDTH, tokens::BAR_PANEL_BACK_HEIGHT)
                    .key("start-back")
                    .radius(tokens::BAR_PANEL_BACK_HEIGHT / 2.0)
                    .fill(panel.field_fill)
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
                            .font(panel.meta_text)
                            .color(bar.text),
                    ),
            );
    }
    row()
        .w_full()
        .h(panel.header)
        .items_center()
        .gap(panel.gap)
        .child(
            text(String::from("Start"))
                .font(panel.title_text)
                .color(bar.text),
        )
        .child(
            text(state.date_label.clone())
                .font(panel.meta_text)
                .color(bar.text_secondary)
                .grow(1.0)
                .align(Align::End)
                .truncate(),
        )
}

/// The real single-line search field.
fn search_field(state: &BarState, bar: &BarTokens, panel: &PanelTokens, room: PanelRoom) -> El {
    row()
        .key("start-search-row")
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
                .on_input_key(move |s: &mut BarState, event: &KeyEvent, tx: &mut Tx| {
                    start_key(s, event, tx, room)
                })
                .on_submit(move |s: &mut BarState, _tx| activate_focused(s, room)),
        )
}

/// The Home page: pinned grid, recommended list and the user footer.
///
/// The plan decides how many apps the panel can show. A capped block reports
/// the rest in a compact "N more" line, so the footer never cuts a row.
fn home(state: &BarState, bar: &BarTokens, panel: &PanelTokens, room: PanelRoom) -> El {
    let pinned = state.apps.pinned_indices();
    let recent = state.apps.recent_indices();
    let plan = start_plan(pinned.len(), recent.len(), panel, room);
    let pinned_shown = &pinned[..plan.pinned_shown.min(pinned.len())];
    let recent_shown = &recent[..plan.recent_shown.min(recent.len())];
    let mut body = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(panel.gap)
        .scroll(ScrollSpec::default());
    body = body
        .child(
            row()
                .w_full()
                .h(panel.section)
                .items_center()
                .gap(panel.gap)
                .key("start-section-pinned")
                .child(
                    text(String::from("Pinned"))
                        .font(panel.section_text)
                        .color(bar.text_secondary)
                        .grow(1.0),
                )
                .child(all_apps_action(bar, panel)),
        )
        .child(if pinned.is_empty() {
            empty_note(bar, panel, "No pinned apps yet")
        } else {
            pinned_grid(state, bar, panel, pinned_shown)
        });
    if plan.pinned_more > 0 {
        body = body.child(more_row(
            bar,
            panel,
            "start-pinned-more",
            format!("{} more pinned", plan.pinned_more),
        ));
    }
    body = body.child(
        text(String::from("Recommended"))
            .font(panel.section_text)
            .color(bar.text_secondary)
            .key("start-section-recommended")
            .h(panel.section),
    );
    if recent.is_empty() {
        body = body.child(empty_note(bar, panel, "Nothing is running on this display"));
    } else if !recent_shown.is_empty() {
        body = body.child(recent_list(state, bar, panel, recent_shown));
    }
    if plan.recent_more > 0 {
        body = body.child(more_row(
            bar,
            panel,
            "start-recent-more",
            format!("{} more apps", plan.recent_more),
        ));
    }
    body
}

/// One compact line that reports the apps a capped Home block did not draw.
fn more_row(bar: &BarTokens, panel: &PanelTokens, key: &'static str, label: String) -> El {
    row()
        .w_full()
        .h(panel.section)
        .key(key)
        .items_center()
        .child(
            text(label)
                .font(panel.meta_text)
                .color(bar.text_secondary)
                .truncate(),
        )
}

/// One planned Home page: the apps drawn, the apps reported and the height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct StartPlan {
    /// Pinned cells drawn.
    pub pinned_shown: usize,
    /// Pinned apps the more line reports.
    pub pinned_more: usize,
    /// Recent cells drawn.
    pub recent_shown: usize,
    /// Recent apps the more line reports.
    pub recent_more: usize,
    /// The whole panel height the plan needs, in points.
    pub height: f32,
}

/// The panel chrome above and below the Home body.
fn home_chrome(panel: &PanelTokens) -> f32 {
    panel.padding * 2.0
        + panel.header
        + panel.gap
        + panel.field
        + panel.gap
        + panel.gap
        + panel.footer
}

/// The Material Home body for the rows the plan draws.
fn home_body(
    panel: &PanelTokens,
    pinned_shown: usize,
    pinned_more: usize,
    recent_shown: usize,
    recent_more: usize,
) -> f32 {
    let pinned_rows = pinned_shown.div_ceil(panel.grid_columns);
    let pinned_content = if pinned_shown == 0 && pinned_more == 0 {
        panel.empty
    } else if pinned_shown == 0 {
        0.0
    } else {
        pinned_rows as f32 * panel.grid_cell + pinned_rows.saturating_sub(1) as f32 * panel.grid_gap
    };
    let recent_rows = recent_shown.div_ceil(panel.recent_columns);
    let recent_content = if recent_shown == 0 && recent_more == 0 {
        panel.empty
    } else if recent_shown == 0 {
        0.0
    } else {
        recent_rows as f32 * panel.recent_height
            + recent_rows.saturating_sub(1) as f32 * tokens::BAR_LABEL_GAP
    };
    // The rendered body is a column: section, content, [more], section,
    // content, [more], with one gap between each pair.
    let mut total = panel.section;
    let mut add = |height: f32| {
        total += panel.gap + height;
    };
    add(pinned_content);
    if pinned_more > 0 {
        add(panel.section);
    }
    add(panel.section);
    add(recent_content);
    if recent_more > 0 {
        add(panel.section);
    }
    total
}

/// The iOS Home body: every row drawn, exactly the measured content height.
fn ios_home_body(panel: &PanelTokens, pinned: usize, recent: usize) -> f32 {
    let pinned_rows = pinned.div_ceil(tokens::BAR_PANEL_GRID_COLUMNS).max(1);
    let recent_rows = recent.div_ceil(panel.recent_columns).max(1);
    panel.section
        + panel.gap
        + pinned_rows as f32 * panel.grid_cell
        + pinned_rows.saturating_sub(1) as f32 * panel.grid_gap
        + panel.gap
        + panel.section
        + panel.gap
        + recent_rows as f32 * panel.recent_height
        + recent_rows.saturating_sub(1) as f32 * tokens::BAR_LABEL_GAP
}

/// Plan the Home page and its height for one roster and panel value.
///
/// The glass panel keeps its scrolling body and draws every app. The flat
/// Material panel plans to the room above its plate: one pinned grid row and
/// two Recommended rows at most, with the rest reported in a more line.
#[must_use]
pub(super) fn start_plan(
    pinned_count: usize,
    recent_count: usize,
    panel: &PanelTokens,
    room: PanelRoom,
) -> StartPlan {
    // The panel floor is never relaxed, even on a display shorter than it; the
    // outer panel size still clamps the final height to the room.
    let max_height = room.height.max(panel.start_min_height);
    match panel.start_plan {
        StartPlanKind::ShowAllThenClamp => {
            let height = (home_chrome(panel) + ios_home_body(panel, pinned_count, recent_count))
                .clamp(panel.start_min_height, max_height);
            StartPlan {
                pinned_shown: pinned_count,
                pinned_more: 0,
                recent_shown: recent_count,
                recent_more: 0,
                height,
            }
        }
        StartPlanKind::CapToRoom => {
            let pinned_shown = pinned_count.min(panel.grid_columns);
            let pinned_more = pinned_count - pinned_shown;
            let mut recent_shown = recent_count.min(panel.recent_columns * panel.recent_rows_max);
            let mut recent_more = recent_count - recent_shown;
            let max_body = (max_height - home_chrome(panel)).max(0.0);
            let mut body = home_body(panel, pinned_shown, pinned_more, recent_shown, recent_more);
            while body > max_body && recent_shown > 0 {
                recent_shown = recent_shown.saturating_sub(panel.recent_columns);
                recent_more = recent_count - recent_shown;
                body = home_body(panel, pinned_shown, pinned_more, recent_shown, recent_more);
            }
            let height = (home_chrome(panel) + body).clamp(panel.start_min_height, max_height);
            StartPlan {
                pinned_shown,
                pinned_more,
                recent_shown,
                recent_more,
                height,
            }
        }
    }
}

/// The whole Start panel height for the current page.
///
/// Home plans its visible rows; the All-apps and query pages scroll, so they
/// ask for every row and let the panel's floor and room bound the height.
pub(super) fn panel_height(state: &BarState, panel: &PanelTokens, room: PanelRoom) -> f32 {
    let query = state.search_text.trim();
    if query.is_empty() && state.start_page == StartPage::Home {
        return start_plan(
            state.apps.pinned_indices().len(),
            state.apps.recent_indices().len(),
            panel,
            room,
        )
        .height;
    }
    let rows = if !query.is_empty() {
        let count = state.apps.search(query).len();
        if count == 0 {
            panel.empty
        } else {
            count as f32 * panel.row + count.saturating_sub(1) as f32 * tokens::BAR_LABEL_GAP
        }
    } else {
        let count = state.apps.search("").len();
        if count == 0 {
            panel.empty
        } else {
            let rows = count.div_ceil(panel.recent_columns);
            rows as f32 * panel.row + rows.saturating_sub(1) as f32 * tokens::BAR_LABEL_GAP
        }
    };
    (home_chrome(panel) + rows).clamp(
        panel.start_min_height,
        room.height.max(panel.start_min_height),
    )
}

/// The "All apps" action inside the Pinned header.
fn all_apps_action(bar: &BarTokens, panel: &PanelTokens) -> El {
    row()
        .h(panel.section)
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
                .font(panel.meta_text)
                .color(bar.text_secondary),
        )
        .child(
            icon(&icons_ios::CHEVRON_DOWN_ICON, panel.meta_text.size)
                .color(bar.text_secondary)
                .rotate(-std::f32::consts::FRAC_PI_2),
        )
}

/// The four-column pinned grid.
fn pinned_grid(state: &BarState, bar: &BarTokens, panel: &PanelTokens, indices: &[usize]) -> El {
    let mut rows = col().w_full().gap(panel.grid_gap);
    for chunk in indices.chunks(tokens::BAR_PANEL_GRID_COLUMNS) {
        let mut line = row().w_full().gap(panel.grid_gap);
        for &index in chunk {
            if let Some(app) = entry(state, index) {
                line = line.child(start_cell(state, bar, panel, index, app));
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

/// One pinned app cell: the theme's mark over a single-line name.
fn start_cell(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    index: usize,
    app: &AppEntry,
) -> El {
    let hwnd = app.windows.first().map_or(0, |window| window.hwnd);
    let id = app.id.clone();
    let focused = state.start_focus == Some(index);
    let mut cell = col()
        .grow(1.0)
        .max_w(panel.grid_cell_width)
        .h(panel.grid_cell)
        .key(format!("start-app-{index}"))
        .radius(panel.row_radius)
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
            panel.grid_icon,
        ))
        .child({
            let label = text(app.name.clone())
                .font(panel.grid_text)
                .color(bar.text_secondary)
                .truncate();
            if panel.grid_text_width > 0.0 {
                label.w(panel.grid_text_width).align(Align::Center)
            } else {
                label
            }
        });
    if focused {
        cell = cell.border(tokens::BAR_ISLAND_RIM_WIDTH, bar.accent);
    }
    cell
}

/// The two-column recommended list.
fn recent_list(state: &BarState, bar: &BarTokens, panel: &PanelTokens, indices: &[usize]) -> El {
    let mut grid = col().w_full().gap(tokens::BAR_LABEL_GAP);
    for chunk in indices.chunks(2) {
        let mut line = row().w_full().gap(panel.gap);
        for &index in chunk {
            if let Some(app) = entry(state, index) {
                line = line.child(recent_cell(state, bar, panel, index, app));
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
fn recent_cell(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    index: usize,
    app: &AppEntry,
) -> El {
    let hwnd = app.windows.first().map_or(0, |window| window.hwnd);
    let id = app.id.clone();
    let focused = state.start_focus == Some(index);
    let detail = window_detail(app);
    let mut cell = row()
        .grow(1.0)
        .min_w(0.0)
        .h(panel.recent_height)
        .key(format!("start-recent-{index}"))
        .radius(panel.row_radius)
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
            panel.recent_icon,
        ))
        .child(
            col()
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
                ),
        );
    if focused {
        cell = cell.border(tokens::BAR_ISLAND_RIM_WIDTH, bar.accent);
    }
    cell
}

/// The user footer: a neutral avatar, the product name and the power target.
fn footer(bar: &BarTokens, panel: &PanelTokens) -> El {
    row()
        .w_full()
        .h(panel.footer)
        .key("start-footer")
        .items_center()
        .gap(panel.gap)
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
                .font(panel.label_text)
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
fn all_apps(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let order = all_order(state);
    let mut grid = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::BAR_LABEL_GAP)
        .scroll(ScrollSpec::default());
    if order.is_empty() {
        grid = grid.child(empty_note(bar, panel, "No apps are open on this display"));
    }
    for chunk in order.chunks(2) {
        let mut line = row().w_full().gap(panel.gap);
        for &index in chunk {
            if let Some(app) = entry(state, index) {
                line = line.child(app_row(state, bar, panel, index, app, "start-app-row"));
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
fn results(state: &BarState, bar: &BarTokens, panel: &PanelTokens, query: &str) -> El {
    let order = state.apps.search(query);
    let mut list = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::BAR_LABEL_GAP)
        .scroll(ScrollSpec::default());
    if order.is_empty() {
        let note = if panel.quote_query {
            format!("No apps match \"{query}\"")
        } else {
            format!("No apps match {query}")
        };
        list = list.child(empty_note(bar, panel, note));
    }
    for index in order {
        if let Some(app) = entry(state, index) {
            list = list.child(app_row(state, bar, panel, index, app, "start-result"));
        }
    }
    list
}

/// One selectable list row with its 28 pt mark and window detail.
fn app_row(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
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
        .h(panel.row)
        .key(format!("{prefix}-{index}"))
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
pub(super) fn window_detail(app: &AppEntry) -> String {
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
fn empty_note(bar: &BarTokens, panel: &PanelTokens, note: impl Into<String>) -> El {
    el().w_full().grow(1.0).min_h(panel.empty).center().child(
        text(note.into())
            .font(panel.empty_text)
            .color(bar.text_secondary),
    )
}

/// The selectable apps on the current Start page.
fn selectable(state: &BarState, room: PanelRoom) -> Vec<usize> {
    let query = state.search_text.trim();
    if !query.is_empty() {
        return state.apps.search(query);
    }
    match state.start_page {
        StartPage::Home => {
            let panel = state.tokens().panel();
            let plan = start_plan(
                state.apps.pinned_indices().len(),
                state.apps.recent_indices().len(),
                &panel,
                room,
            );
            home_order(state, &plan)
        }
        StartPage::All => all_order(state),
    }
}

/// The drawn pinned apps followed by the drawn recent apps.
fn home_order(state: &BarState, plan: &StartPlan) -> Vec<usize> {
    let mut order = state.apps.pinned_indices();
    order.truncate(plan.pinned_shown);
    for index in state
        .apps
        .recent_indices()
        .into_iter()
        .take(plan.recent_shown)
    {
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
fn move_focus(state: &mut BarState, delta: isize, room: PanelRoom) {
    let order = selectable(state, room);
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
fn start_key(state: &mut BarState, event: &KeyEvent, _tx: &mut Tx, room: PanelRoom) -> bool {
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
            move_focus(state, -step, room);
            true
        }
        Key::Down => {
            let step = if state.start_page == StartPage::Home && state.search_text.trim().is_empty()
            {
                tokens::BAR_PANEL_GRID_COLUMNS as isize
            } else {
                1
            };
            move_focus(state, step, room);
            true
        }
        Key::Left if state.search_text.trim().is_empty() => {
            move_focus(state, -1, room);
            true
        }
        Key::Right if state.search_text.trim().is_empty() => {
            move_focus(state, 1, room);
            true
        }
        Key::Enter => {
            activate_focused(state, room);
            true
        }
        _ => false,
    }
}

/// Launch the app under the visible cursor.
fn activate_focused(state: &mut BarState, room: PanelRoom) {
    let order = selectable(state, room);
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
