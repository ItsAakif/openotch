//! The Start panel above the left island.
//!
//! It keeps the app roster, recent files and installed catalog the dock
//! already owns and adds no index or scanner: a real search field, a pinned
//! grid, a recommended list, an alphabetical All apps page, a user footer and
//! the power-menu entry. The field holds keyboard focus while the panel is
//! open, arrows move a visible cursor, Enter launches the item under it and
//! the root key preview closes the panel in one press on Escape.

use openotch_ui::rune::{Align, El, Key, KeyEvent, Tx, col, el, icon, row, text, text_input};
use openotch_ui::theme::{BarTokens, PanelStyle, PanelTokens, RimStyle, StartPlanKind};
use openotch_ui::{icons, tokens};

use super::account_menu::{self, AccountMenuEvent};
use super::input::search_key;
use super::panels::PanelRoom;
use super::view::{activate, entry, request_shell};
use super::{AppHit, BarState, ShellAction, StartFocus, StartFooter, StartPage};

use footer::footer;

mod all;
mod footer;
mod haze;
mod home;
mod plan;
mod results;

#[allow(unused_imports, reason = "re-exported for Start footer tests")]
pub(super) use footer::user_initial;
pub(super) use home::window_detail;
#[cfg(test)]
pub(super) use plan::StartPinSource;
pub(super) use plan::{StartPlan, resolve_start_pins, start_plan};
use results::activate_pin;
pub(super) use results::{activate_hit, hit_key};

/// Whether these panel tokens draw the gradient-rim sheet (Haze) whose Start
/// uses the PixelPerch-style bento cards instead of the shared grid.
fn sheet_start(panel: &PanelTokens) -> bool {
    panel.style == PanelStyle::Sheet && panel.rim_style == RimStyle::BorderGradient
}

/// The Start panel body.
pub(super) fn start_panel(state: &BarState, bar: &BarTokens, room: PanelRoom) -> El {
    let panel = state.tokens().panel();
    if sheet_start(&panel) {
        return haze::start_panel(state, bar, room);
    }
    let query = state.search_text.trim();
    let width = panel.start_width.min(room.width);
    let body = if !query.is_empty() {
        crate::search::search_body(state, bar, &panel, width)
    } else if state.start_page == StartPage::All {
        all::all_apps(state, bar, &panel)
    } else {
        home::home(state, bar, &panel, room)
    };
    let mut panel_col = col()
        .w_full()
        .h_full()
        .gap(panel.gap)
        .child(header(state, bar, &panel))
        .child(search_field(state, bar, &panel, room))
        .child(body)
        .child(footer(state, bar, &panel));
    if let Some(confirm) = state.search.confirm_uninstall.as_ref() {
        panel_col = panel_col.child(crate::search::confirm_overlay(state, bar, &panel, confirm));
    }
    panel_col
}

/// The compact header: Start and the date, or All apps and a Back target.
fn header(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    if state.start_page == StartPage::All && state.search_text.trim().is_empty() {
        return row()
            .w_full()
            .h(panel.start_header)
            .items_center()
            .gap(panel.gap)
            .child(
                text(String::from(panel.all_apps_title))
                    .font(panel.start_title_text)
                    .color(bar.text)
                    .grow(1.0),
            )
            .child(
                el().size(panel.back_width, panel.back_height)
                    .key("start-back")
                    .radius(panel.back_height / 2.0)
                    .fill(panel.field_fill)
                    .center()
                    .hit()
                    .role("button")
                    .label_static("Back to Start")
                    .help("Back to Start")
                    .focusable(true)
                    .hover(panel.state_hover)
                    .press_scale(tokens::PRESS_SCALE)
                    .on_press(|s: &mut BarState| {
                        s.start_page = StartPage::Home;
                        s.start_focus = None;
                        s.close_power_menu();
                        s.close_account_menu();
                    })
                    .child(
                        text(String::from("Back"))
                            .font(panel.meta_text)
                            .color(bar.text),
                    ),
            );
    }
    if panel.start_header_stacked {
        return col()
            .w_full()
            .h(panel.start_header)
            .justify_center()
            .gap(panel.header_gap)
            .child(
                text(String::from(panel.start_title))
                    .font(panel.start_title_text)
                    .color(bar.text),
            )
            .child(
                text(state.date_label.clone())
                    .font(panel.meta_text)
                    .color(bar.text_secondary)
                    .truncate(),
            );
    }
    row()
        .w_full()
        .h(panel.start_header)
        .items_center()
        .gap(panel.gap)
        .child(
            text(String::from(panel.start_title))
                .font(panel.start_title_text)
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
            text_input(&state.panel_search_edit, panel.field_text)
                .key("start-search-field")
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
                    s.search_edit.replace_text(text.clone());
                    s.start_focus = None;
                    s.apply_search_event(crate::search::SearchUiEvent::EditQuery(text));
                })
                .on_input_key(move |s: &mut BarState, event: &KeyEvent, tx: &mut Tx| {
                    if s.search.confirm_uninstall.is_some() {
                        if let Some(ui_event) = crate::search::confirm_event(event, &s.search) {
                            s.apply_search_event(ui_event);
                        }
                        return true;
                    }
                    if !s.search_text.trim().is_empty() {
                        search_key(s, event, tx)
                    } else {
                        start_key(s, event, tx, room)
                    }
                })
                .on_submit(move |s: &mut BarState, _tx| {
                    if !s.search_text.trim().is_empty() {
                        s.apply_search_event(crate::search::SearchUiEvent::Activate);
                    } else {
                        activate_focused(s, room);
                    }
                }),
        )
}

/// The whole Start panel height for the current page.
pub(super) fn panel_height(state: &BarState, panel: &PanelTokens, room: PanelRoom) -> f32 {
    if sheet_start(panel) {
        return haze::panel_height(state, panel, room);
    }
    let query = state.search_text.trim();
    if query.is_empty() && state.start_page == StartPage::Home {
        return start_plan(
            resolve_start_pins(state).len(),
            plan::recent_count(state),
            panel,
            room,
        )
        .height;
    }
    match panel.start_plan {
        StartPlanKind::FillRoom => {
            let body = if !query.is_empty() {
                crate::search::body_height(state, panel, panel.start_width.min(room.width))
            } else {
                all::all_apps_height(state, panel)
            };
            let max_height = room.height.max(panel.start_min_height);
            (plan::home_chrome(panel) + body).clamp(panel.start_min_height, max_height)
        }
        _ => {
            let rows = if !query.is_empty() {
                crate::search::body_height(state, panel, panel.start_width.min(room.width))
            } else {
                let count = state.apps.search("").len();
                if count == 0 {
                    panel.empty
                } else {
                    let rows = count.div_ceil(panel.recent_columns);
                    rows as f32 * panel.row + rows.saturating_sub(1) as f32 * tokens::BAR_LABEL_GAP
                }
            };
            (plan::home_chrome(panel) + rows).clamp(
                panel.start_min_height,
                room.height.max(panel.start_min_height),
            )
        }
    }
}

/// One compact line that reports the apps a capped block did not draw.
pub(super) fn more_row(
    bar: &BarTokens,
    panel: &PanelTokens,
    key: &'static str,
    label: String,
) -> El {
    row()
        .w_full()
        .h(panel.more_height)
        .key(key)
        .items_center()
        .child(
            text(label)
                .font(panel.meta_text)
                .color(bar.text_secondary)
                .truncate(),
        )
}

/// One honest reason row for a missing list.
pub(super) fn reason_row(
    bar: &BarTokens,
    panel: &PanelTokens,
    key: &'static str,
    note: impl Into<String>,
) -> El {
    row()
        .w_full()
        .h(panel.row)
        .key(key)
        .px(panel.gap)
        .items_center()
        .child(
            text(note.into())
                .font(panel.meta_text)
                .color(bar.text_secondary)
                .truncate(),
        )
}

/// The selectable items on the current Start page.
fn focus_items(state: &BarState, panel: &PanelTokens, room: PanelRoom) -> Vec<StartFocus> {
    let query = state.search_text.trim();
    if !query.is_empty() {
        return Vec::new();
    }
    match state.start_page {
        StartPage::All => {
            let mut items: Vec<StartFocus> = if panel.start_plan == StartPlanKind::FillRoom {
                all::all_rows(state)
                    .into_iter()
                    .map(|row| StartFocus::Hit(row.hit))
                    .collect()
            } else {
                all::legacy_all_order(state)
                    .into_iter()
                    .map(|index| StartFocus::Hit(AppHit::Running(index)))
                    .collect()
            };
            append_footer_focus(panel, &mut items);
            items
        }
        StartPage::Home => {
            if sheet_start(panel) {
                return haze::home_focus_items(state);
            }
            let pinned = resolve_start_pins(state);
            let plan: StartPlan = start_plan(pinned.len(), plan::recent_count(state), panel, room);
            let mut items: Vec<StartFocus> = (0..pinned.len().min(plan.pinned_shown))
                .map(StartFocus::Pinned)
                .collect();
            match plan::recent_feed(state) {
                plan::RecentFeed::Files(count) => {
                    for index in 0..count.min(plan.recent_shown) {
                        items.push(StartFocus::RecentFile(index));
                    }
                }
                plan::RecentFeed::Apps(indices) => {
                    for index in indices.into_iter().take(plan.recent_shown) {
                        items.push(StartFocus::RecentApp(index));
                    }
                }
                plan::RecentFeed::Unavailable(_) | plan::RecentFeed::Empty => {}
            }
            append_footer_focus(panel, &mut items);
            items
        }
    }
}

/// Add the footer targets that can take keyboard focus.
fn append_footer_focus(panel: &PanelTokens, items: &mut Vec<StartFocus>) {
    if panel.avatar_initial || panel.footer_gear {
        items.push(StartFocus::Footer(StartFooter::User));
    }
    if panel.footer_gear {
        items.push(StartFocus::Footer(StartFooter::Gear));
    }
    items.push(StartFocus::Footer(StartFooter::Power));
}

/// The key the view uses for one focused item, for scroll-into-view.
fn focus_key(state: &BarState, focus: StartFocus) -> Option<String> {
    match focus {
        StartFocus::Pinned(index) => Some(format!("start-app-{index}")),
        StartFocus::RecentFile(index) => Some(format!("start-recent-file-{index}")),
        StartFocus::RecentApp(index) => Some(format!("start-recent-{index}")),
        StartFocus::Hit(hit) => {
            if state.search_text.trim().is_empty() {
                Some(hit_key("start-app-row", hit))
            } else {
                Some(hit_key("start-result", hit))
            }
        }
        StartFocus::Footer(StartFooter::User) => Some(String::from("start-avatar")),
        StartFocus::Footer(StartFooter::Gear) => Some(String::from("start-gear")),
        StartFocus::Footer(StartFooter::Power) => Some(String::from("start-power")),
    }
}

/// Move the visible cursor by `delta` rows, scrolling the target into view.
fn move_focus(state: &mut BarState, delta: isize, vertical: bool, room: PanelRoom, tx: &mut Tx) {
    let panel = state.tokens().panel();
    let items = focus_items(state, &panel, room);
    if items.is_empty() {
        state.start_focus = None;
        return;
    }
    let next = match state
        .start_focus
        .and_then(|focus| items.iter().position(|candidate| *candidate == focus))
    {
        Some(current) => {
            let step = if vertical {
                vertical_step(state, &panel)
            } else {
                1
            };
            (current as isize + delta * step).clamp(0, items.len() as isize - 1) as usize
        }
        None if delta >= 0 => 0,
        None => items.len() - 1,
    };
    let focus = items[next];
    state.start_focus = Some(focus);
    if let Some(key) = focus_key(state, focus) {
        tx.scroll_into_view(key);
    }
}

/// The grid step on Home's pinned cells; every list steps one row.
fn vertical_step(state: &BarState, panel: &PanelTokens) -> isize {
    let home = state.start_page == StartPage::Home && state.search_text.trim().is_empty();
    if !home {
        return 1;
    }
    if sheet_start(panel) {
        return match state.start_focus {
            Some(StartFocus::Pinned(_)) | None => haze::GRID_COLUMNS as isize,
            _ => 1,
        };
    }
    match state.start_focus {
        Some(
            StartFocus::RecentFile(_)
            | StartFocus::RecentApp(_)
            | StartFocus::Footer(_)
            | StartFocus::Hit(_),
        ) => 1,
        Some(StartFocus::Pinned(_)) | None => panel.grid_columns.max(1) as isize,
    }
}

/// The Start field's key handler.
fn start_key(state: &mut BarState, event: &KeyEvent, tx: &mut Tx, room: PanelRoom) -> bool {
    match event.key {
        Key::Up => {
            move_focus(state, -1, true, room, tx);
            true
        }
        Key::Down => {
            move_focus(state, 1, true, room, tx);
            true
        }
        Key::Left if state.search_text.trim().is_empty() => {
            move_focus(state, -1, false, room, tx);
            true
        }
        Key::Right if state.search_text.trim().is_empty() => {
            move_focus(state, 1, false, room, tx);
            true
        }
        Key::Enter => {
            activate_focused(state, room);
            true
        }
        _ => false,
    }
}

/// Launch the item under the visible cursor, or the first item when none is set.
fn activate_focused(state: &mut BarState, room: PanelRoom) {
    let panel = state.tokens().panel();
    let items = focus_items(state, &panel, room);
    let Some(first) = items.first().copied() else {
        return;
    };
    let focus = state
        .start_focus
        .filter(|focus| items.contains(focus))
        .unwrap_or(first);
    match focus {
        StartFocus::Pinned(index) => {
            let pins = resolve_start_pins(state);
            let Some(pin) = pins.get(index) else {
                return;
            };
            activate_pin(state, pin);
        }
        StartFocus::RecentApp(index) => {
            let Some((id, hwnd)) = entry(state, index).map(|app| {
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
        StartFocus::RecentFile(index) => {
            if state.activate_recent(index) {
                state.flyout.close();
                state.close_power_menu();
                state.close_account_menu();
                state.start_focus = None;
            }
        }
        StartFocus::Hit(hit) => {
            activate_hit(state, hit);
            if !state.flyout.is_open() {
                state.start_focus = None;
            }
        }
        StartFocus::Footer(StartFooter::User) => {
            account_menu::apply(state, AccountMenuEvent::Toggle);
        }
        StartFocus::Footer(StartFooter::Gear) => {
            request_shell(state, ShellAction::WindowsSettings);
        }
        StartFocus::Footer(StartFooter::Power) => {
            super::power_menu::apply(state, super::power_menu::PowerMenuEvent::Toggle);
        }
    }
}
