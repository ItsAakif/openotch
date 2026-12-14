//! The Material and glass popovers above the islands.
//!
//! The window preview, the app jump menu and the bar's right-click menu are
//! floating popovers rather than flyout panels: each anchors to a slot, a
//! press point or the bar body, and each reads its measured values from
//! \`MenuTokens\` or \`PreviewTokens\`. The theme chooses one value; no
//! element here matches on a theme. iOS keeps the glass rim, shadow, caret and
//! separators, while Material paints one flat tonal surface with no outline.

use openotch_platform::taskbar::{AppId, AppsCommand};
use openotch_ui::rune::{Anim, Color, El, Transition, col, el, icon, row, text};
use openotch_ui::theme::{BarTokens, IslandTokens, MenuTokens, PanelTokens};
use openotch_ui::{icons, icons_ios, tokens};

use super::super::geometry::Rect;
use super::super::view::{activate, entry, menu_fill, request_shell, shell_key};
use super::super::{BarState, ShellAction};
use super::{
    Strip, app_capacity, middle_peak_artwork_top, middle_peak_center, middle_slot_pointer,
    middle_strip_origin, split_order,
};

/// The opaque popover fill: the Material role, or the bar's measured menu fill.
fn popover_fill(bar: &BarTokens, surface: Option<Color>) -> Color {
    surface.unwrap_or_else(|| menu_fill(bar))
}

/// The app's labelled window preview, anchored above its hovered tile.
pub(super) fn preview(
    state: &BarState,
    bar: &BarTokens,
    island: &IslandTokens,
    strip: &Strip,
    middle: Rect,
) -> Option<El> {
    if state.menu.is_some() || state.flyout.is_open() {
        return None;
    }
    let index = state.hovered?;
    let app = entry(state, index)?;
    let panel = state.tokens().panel();
    let preview = panel.preview;
    let rows = app.windows.len().clamp(1, tokens::BAR_PREVIEW_ROWS);
    let body = rows as f32 * preview.row + rows.saturating_sub(1) as f32 * preview.row_gap;
    let height = preview.padding * 2.0 + preview.title + preview.title_gap + body;
    let width = preview.width;
    // Anchor on the hovered tile's painted centre, not the display centre.
    let capacity = app_capacity(strip, island, middle.width);
    let (visible, overflow) = split_order(state.apps.ordered(), capacity);
    let slot = visible.iter().position(|&candidate| candidate == index);
    let centre = middle_peak_center(state, island, strip, middle).unwrap_or_else(|| {
        slot.map_or(middle.center_x(), |slot| {
            middle_strip_origin(strip, middle, visible.len(), capacity, !overflow.is_empty())
                + middle_slot_pointer(state, slot, visible.len())
        })
    });
    let x = (centre - width / 2.0).clamp(0.0, (state.bar_width.max(width) - width).max(0.0));
    // The iOS label sits 8 pt above the magnified artwork and the preview stacks
    // above the label; the flat Material card sits 8 pt above its plate.
    let y = if preview.caret {
        let label_y = middle_peak_artwork_top(strip, middle)
            - tokens::BAR_PANEL_ANCHOR_GAP
            - tokens::BAR_DOCK_LABEL_HEIGHT;
        (label_y - tokens::BAR_PANEL_ANCHOR_GAP - height).max(0.0)
    } else {
        (middle.y - tokens::BAR_PANEL_ANCHOR_GAP - height).max(0.0)
    };
    let mut rows_column = col().w_full().gap(preview.row_gap);
    if app.windows.is_empty() {
        rows_column = rows_column.child(
            text(String::from("No open windows"))
                .font(panel.empty_text)
                .color(bar.text_secondary),
        );
    } else {
        for window in app.windows.iter().take(tokens::BAR_PREVIEW_ROWS) {
            let title = if window.minimized {
                format!("{} (minimized)", window.title)
            } else {
                window.title.clone()
            };
            let hwnd = window.hwnd;
            let app_id = app.id.clone();
            rows_column = rows_column.child(
                row()
                    .w_full()
                    .h(preview.row)
                    .px(preview.padding)
                    .gap(preview.title_gap)
                    .items_center()
                    .radius(panel.row_radius)
                    .fill(if preview.surface.is_some() {
                        tokens::TRANSPARENT
                    } else {
                        bar.segment
                    })
                    .child(
                        text(title)
                            .font(preview.row_text)
                            .color(bar.text)
                            .truncate()
                            .grow(1.0),
                    )
                    .child({
                        // A flat Material row owns a full 32 pt close target;
                        // the iOS row keeps its measured 16 pt close mark.
                        el().size(preview.close, preview.close)
                            .key(format!("preview-close-{hwnd}"))
                            .radius(panel.row_radius)
                            .center()
                            .hit()
                            .role("button")
                            .label_static("Close window")
                            .help("Close window")
                            .focusable(true)
                            .hover(hover_fill(&panel, bar))
                            .press_scale(tokens::PRESS_SCALE)
                            .on_press(move |s: &mut BarState| {
                                close_window(s, app_id.clone(), hwnd);
                            })
                            .child(
                                icon(&icons_ios::PLUS_ICON, preview.close_glyph)
                                    .color(bar.text_secondary)
                                    .rotate(std::f32::consts::FRAC_PI_4),
                            )
                    }),
            );
        }
    }
    let fill = popover_fill(bar, preview.surface);
    let radius = preview.radius;
    let body = if panel.rim > 0.0 {
        let inner = (radius - panel.rim).max(0.0);
        col()
            .absolute(0.0, 0.0)
            .w(width)
            .h(height)
            .radius(radius)
            .fill(tokens::BAR_PANEL_RIM_FILL)
            .box_shadow(bar.shadow)
            .padding(panel.rim)
            .hit()
            .child(
                col()
                    .w_full()
                    .h_full()
                    .radius(inner)
                    .fill(fill)
                    .clip_rounded(inner)
                    .padding(preview.padding)
                    .gap(preview.title_gap)
                    .child(
                        text(app.name.clone())
                            .font(preview.title_text)
                            .color(bar.text)
                            .truncate(),
                    )
                    .child(rows_column),
            )
    } else {
        col()
            .absolute(0.0, 0.0)
            .w(width)
            .h(height)
            .radius(radius)
            .fill(fill)
            .clip_rounded(radius)
            .padding(preview.padding)
            .gap(preview.title_gap)
            .hit()
            .child(
                text(app.name.clone())
                    .font(preview.title_text)
                    .color(bar.text)
                    .truncate(),
            )
            .child(rows_column)
    };
    let mut card = el()
        .absolute(x, y)
        .w(width)
        .h(height)
        .key("island-preview")
        .child(body);
    // The flat Material card fades in on the effects spring and leaves at
    // once: no travel, and no ghost card lingering after the pointer moves.
    if panel.rim <= 0.0 {
        card = card
            .transition(Transition::opacity())
            .transition_motion(tokens::M3E_EFFECTS_FAST, Anim::INSTANT);
    }
    if preview.caret {
        let caret_size = tokens::BAR_PREVIEW_CARET;
        let caret = el()
            .absolute((width - caret_size) / 2.0, height - caret_size * 0.6)
            .size(caret_size, caret_size)
            .radius(tokens::BAR_CONTROL_TRACK_HEIGHT / 2.0)
            .fill(fill)
            .rotate(std::f32::consts::FRAC_PI_4);
        card = card.child(caret);
    }
    Some(card)
}

/// Post one close request for one preview window.
fn close_window(state: &mut BarState, app: AppId, hwnd: i64) {
    state.hovered = None;
    if hwnd == 0 {
        state.notice = Some(String::from("This window cannot be closed"));
        return;
    }
    match &state.apps_tx {
        Some(tx) => {
            if tx.send(AppsCommand::Close { app, hwnd }).is_err() {
                state.notice = Some(String::from("The app worker has stopped"));
            }
        }
        None => state.notice = Some(String::from("App closing is unavailable in this run")),
    }
}

/// The app jump menu: a header, then Open, Pin or Unpin, and Close.
pub(super) fn jump_menu(state: &BarState, bar: &BarTokens, middle: Rect) -> Option<El> {
    let menu_state = state.menu.as_ref()?;
    let app_id = menu_state.app.as_ref()?;
    let index = state
        .apps
        .snapshot
        .apps
        .iter()
        .position(|app| &app.id == app_id)?;
    let app = state.apps.snapshot.apps.get(index)?;
    let hwnd = app.windows.first().map_or(0, |window| window.hwnd);
    let id = app.id.clone();
    let pinned = state.apps.is_pinned(app_id);
    let panel = state.tokens().panel();
    let menu = panel.jump;
    let width = menu.width;
    let height = menu.padding * 2.0
        + menu.header
        + menu.title_gap
        + menu.item * 3.0
        + menu.item_gap * 2.0
        + if menu.separators {
            tokens::BAR_ISLAND_SEPARATOR_WIDTH * 3.0
        } else {
            0.0
        };
    let x = (menu_state.x - width / 2.0).clamp(0.0, (state.bar_width.max(width) - width).max(0.0));
    let y = (middle.y - tokens::BAR_PANEL_ANCHOR_GAP - height).max(0.0);
    let open_id = id.clone();
    let close_id = id.clone();
    let pin_id = id;
    let mut content = col().w_full().gap(0.0);
    if menu.header > 0.0 {
        content = content.child(
            row()
                .w_full()
                .h(menu.header)
                .px(menu.header_padding)
                .gap(tokens::BAR_PANEL_GAP)
                .items_center()
                .child(super::super::view::program_icon_sized(
                    state,
                    index,
                    app,
                    bar,
                    menu.header_icon,
                ))
                .child(
                    text(app.name.clone())
                        .font(menu.header_text)
                        .color(bar.text)
                        .truncate()
                        .grow(1.0),
                ),
        );
        content = if menu.separators {
            content.child(menu_separator(bar))
        } else if menu.title_gap > 0.0 {
            content.child(el().h(menu.title_gap))
        } else {
            content
        };
    }
    content = content.child(action_row(
        bar,
        &panel,
        &menu,
        "jump-open",
        icon(&icons_ios::TASK_VIEW_ICON, menu.glyph).color(bar.text),
        "Open",
        false,
        move |s: &mut BarState| {
            activate(s, open_id.clone(), hwnd);
        },
    ));
    content = if menu.separators {
        content.child(menu_separator(bar))
    } else if menu.item_gap > 0.0 {
        content.child(el().h(menu.item_gap))
    } else {
        content
    };
    content = content.child(action_row(
        bar,
        &panel,
        &menu,
        "jump-pin",
        icon(&icons::PIN, menu.glyph).color(if pinned { bar.accent } else { bar.text }),
        if pinned {
            "Unpin from dock"
        } else {
            "Pin to dock"
        },
        pinned,
        move |s: &mut BarState| {
            s.apps.toggle_pin(&pin_id);
            s.menu = None;
        },
    ));
    content = if menu.separators {
        content.child(menu_separator(bar))
    } else if menu.item_gap > 0.0 {
        content.child(el().h(menu.item_gap))
    } else {
        content
    };
    content = content.child(action_row(
        bar,
        &panel,
        &menu,
        "jump-close",
        icon(&icons_ios::PLUS_ICON, menu.glyph)
            .color(bar.text)
            .rotate(std::f32::consts::FRAC_PI_4),
        "Close",
        false,
        move |s: &mut BarState| {
            close_app(s, close_id.clone(), hwnd);
        },
    ));
    let fill = popover_fill(bar, menu.surface);
    let inner = (menu.radius - panel.rim).max(0.0);
    let mut frame = col().absolute(x, y).w(width).key("island-jump-menu");
    if panel.rim > 0.0 {
        frame = frame
            .radius(menu.radius)
            .fill(tokens::BAR_PANEL_RIM_FILL)
            .box_shadow(bar.shadow)
            .padding(panel.rim)
            .hit()
            .child(
                col()
                    .w_full()
                    .radius(inner)
                    .fill(fill)
                    .clip_rounded(inner)
                    .padding(menu.padding)
                    .gap(0.0)
                    .child(content),
            );
    } else {
        // The flat menu is one fading box on the named menu curves.
        frame = frame
            .radius(menu.radius)
            .fill(fill)
            .padding(menu.padding)
            .hit()
            .transition(Transition::opacity())
            .transition_motion(tokens::M3E_MENU_ENTER, tokens::M3E_MENU_EXIT)
            .child(content);
    }
    Some(frame)
}

/// A hairline between two popover rows.
fn menu_separator(bar: &BarTokens) -> El {
    // The card padding is 8 pt, so 4 pt more insets the rule 12 pt from each
    // edge. Padding, not margin, keeps both ends inside the card width.
    row()
        .w_full()
        .px(tokens::BAR_PANEL_PADDING - tokens::BAR_ISLAND_GAP)
        .child(
            el().w_full()
                .h(tokens::BAR_ISLAND_SEPARATOR_WIDTH)
                .fill(bar.rim)
                .key("menu-separator"),
        )
}

/// The state layer over a popover surface.
fn hover_fill(panel: &PanelTokens, bar: &BarTokens) -> Color {
    if panel.rim <= 0.0 {
        panel.state_hover
    } else {
        bar.hover
    }
}

/// One popover action row.
#[allow(clippy::too_many_arguments)]
fn action_row(
    bar: &BarTokens,
    panel: &PanelTokens,
    menu: &MenuTokens,
    key: &'static str,
    glyph: El,
    label: &'static str,
    active: bool,
    action: impl Fn(&mut BarState) + 'static,
) -> El {
    row()
        .w_full()
        .h(menu.item)
        .key(key)
        .radius(menu.item_radius)
        .px(menu.row_padding)
        .gap(tokens::BAR_PANEL_GAP)
        .items_center()
        .hit()
        .role("button")
        .label_static(label)
        .focusable(true)
        .hover(hover_fill(panel, bar))
        .press_scale(tokens::PRESS_SCALE)
        .on_press(move |s: &mut BarState| action(s))
        .child(glyph)
        .child(
            text(String::from(label))
                .font(menu.text)
                .color(if active { bar.accent } else { bar.text })
                .truncate(),
        )
}

/// Post one close request from the jump menu.
fn close_app(state: &mut BarState, app: AppId, hwnd: i64) {
    state.menu = None;
    state.hovered = None;
    if hwnd == 0 {
        state.notice = Some(String::from("This app has no window to close"));
        return;
    }
    match &state.apps_tx {
        Some(tx) => {
            if tx.send(AppsCommand::Close { app, hwnd }).is_err() {
                state.notice = Some(String::from("The app worker has stopped"));
            }
        }
        None => state.notice = Some(String::from("App closing is unavailable in this run")),
    }
}

/// The themed right-click menu above the bar body.
pub(crate) fn context_menu(state: &BarState, bar: &BarTokens) -> Option<El> {
    let menu_state = state.menu.as_ref()?;
    // The bar's own menu, not an app's jump menu.
    if menu_state.app.is_some() {
        return None;
    }
    let panel = state.tokens().panel();
    let menu = panel.bar_menu;
    let width = menu.width;
    let height = menu.padding * 2.0 + menu.item * 2.0 + menu.item_gap;
    let x = (menu_state.x - width / 2.0).clamp(0.0, (state.bar_width - width).max(0.0));
    let y = (menu_state.y - height - tokens::BAR_MENU_GAP).max(0.0);
    let mut body = col()
        .absolute(x, y)
        .w(width)
        .key("bar-context-menu")
        .radius(menu.radius)
        .fill(popover_fill(bar, menu.surface))
        .padding(menu.padding)
        .gap(menu.item_gap);
    if panel.rim > 0.0 {
        body = body.border(panel.rim, bar.rim).box_shadow(bar.shadow);
    } else {
        // The Material bar menu opens and closes on the same named curves as
        // the app jump menu.
        body = body
            .transition(Transition::opacity())
            .transition_motion(tokens::M3E_MENU_ENTER, tokens::M3E_MENU_EXIT);
    }
    Some(
        body.child(menu_item(
            bar,
            &panel,
            &menu,
            "Task Manager",
            ShellAction::TaskManager,
        ))
        .child(menu_item(
            bar,
            &panel,
            &menu,
            "Taskbar settings",
            ShellAction::TaskbarSettings,
        )),
    )
}

/// One themed context-menu row.
fn menu_item(
    bar: &BarTokens,
    panel: &PanelTokens,
    menu: &MenuTokens,
    title: &'static str,
    action: ShellAction,
) -> El {
    row()
        .h(menu.item)
        .w_full()
        .radius(menu.item_radius)
        .items_center()
        .px(menu.row_padding)
        .key(shell_key(&action))
        .hit()
        .role("button")
        .label_static(title)
        .focusable(true)
        .hover(hover_fill(panel, bar))
        .press_scale(tokens::PRESS_SCALE)
        .on_press(move |s: &mut BarState| request_shell(s, action.clone()))
        .child(text(title).font(menu.text).color(bar.text))
}
