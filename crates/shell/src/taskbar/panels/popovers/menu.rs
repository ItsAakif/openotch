//! The app jump menu and the bar right-click menu.
//!
//! Both menus take explicit anchor coordinates and read their measured values
//! from the panel menu tokens; the shared popover surface paints the rim or
//! tonal fill and its motion tokens drive the entrance and exit.

use openotch_platform::taskbar::{AppId, AppsCommand};
use openotch_ui::rune::{Anim, Color, El, Transition, col, el, icon, row, text};
use openotch_ui::theme::{BarTokens, MenuTokens, PanelTokens};
use openotch_ui::{icons, icons_ios, tokens};

use super::super::super::view::{activate, request_shell, shell_key};
use super::super::super::{BarState, ShellAction};
use super::super::shell::{PopoverClip, popover_outline, popover_surface};
use super::popover_fill;

/// The app jump menu: a header, then Open, Pin or Unpin, and Close.
pub(crate) fn jump_menu(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    anchor_x: f32,
    anchor_y: f32,
) -> Option<El> {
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
    let x = (anchor_x - width / 2.0).clamp(0.0, (state.bar_width.max(width) - width).max(0.0));
    let y = (anchor_y - tokens::BAR_PANEL_ANCHOR_GAP - height).max(0.0);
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
                .child(super::super::super::view::program_icon_sized(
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
        panel,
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
        panel,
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
        panel,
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
    let body = col().w_full().padding(menu.padding).gap(0.0).child(content);
    let mut frame = popover_surface(panel, bar, fill, menu.radius, PopoverClip::Unclipped, body)
        .absolute(x, y)
        .w(width)
        .key("island-jump-menu");
    if menu.animated {
        let exit = if menu.exit_instant {
            Anim::INSTANT
        } else {
            Anim::from(menu.exit_motion)
        };
        frame = frame
            .transition(Transition::opacity())
            .transition_motion(menu.enter_motion, exit);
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
fn hover_fill(panel: &PanelTokens) -> Color {
    panel.state_hover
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
        .hover(hover_fill(panel))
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
pub(crate) fn context_menu(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    anchor_x: f32,
    anchor_y: f32,
) -> Option<El> {
    let menu_state = state.menu.as_ref()?;
    // The bar's own menu, not an app's jump menu.
    if menu_state.app.is_some() {
        return None;
    }
    let menu = panel.bar_menu;
    let width = menu.width;
    let height = menu.padding * 2.0 + menu.item * 2.0 + menu.item_gap;
    let x = (anchor_x - width / 2.0).clamp(0.0, (state.bar_width - width).max(0.0));
    let y = (anchor_y - height - tokens::BAR_MENU_GAP).max(0.0);
    let mut body = col()
        .absolute(x, y)
        .w(width)
        .key("bar-context-menu")
        .radius(menu.radius)
        .fill(popover_fill(bar, menu.surface))
        .padding(menu.padding)
        .gap(menu.item_gap);
    body = popover_outline(panel, bar, body);
    if menu.animated {
        // The Material bar menu opens and closes on the same named curves as
        // the app jump menu.
        let exit = if menu.exit_instant {
            Anim::INSTANT
        } else {
            Anim::from(menu.exit_motion)
        };
        body = body
            .transition(Transition::opacity())
            .transition_motion(menu.enter_motion, exit);
    }
    Some(
        body.child(menu_item(
            bar,
            panel,
            &menu,
            "Task Manager",
            ShellAction::TaskManager,
        ))
        .child(menu_item(
            bar,
            panel,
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
        .hover(hover_fill(panel))
        .press_scale(tokens::PRESS_SCALE)
        .on_press(move |s: &mut BarState| request_shell(s, action.clone()))
        .child(text(title).font(menu.text).color(bar.text))
}
