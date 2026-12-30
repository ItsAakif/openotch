//! The app menu and the bar right-click menu.
//!
//! The app menu follows the Windows 11 taskbar menu order: an app header,
//! app-specific jump-list sections when the app provides any, then the
//! standard rows from Run as administrator through End task. Menus take
//! explicit anchor coordinates, read their measured values from the panel
//! menu tokens, size themselves from the rows they contain and clamp inside
//! the bar canvas; a menu taller than the room above its anchor scrolls.
//! Disabled rows stay greyed with an honest reason in their help and label.

use openotch_platform::taskbar::{AppId, AppMenuAction};
use openotch_ui::rune::{Anim, Color, El, ScrollSpec, Transition, col, el, icon, row, text};
use openotch_ui::theme::{BarTokens, MenuTokens, PanelTokens};
use openotch_ui::{icons, tokens};

use super::super::super::app_menu::{
    AppMenuAvailability, AppMenuCapabilities, MenuJumpAction, ResolvedJumpSection, capabilities,
    resolve_jump_sections,
};
use super::super::super::view::{program_icon_sized, request_shell, shell_key};
use super::super::super::{BarState, ShellAction};
use super::super::shell::{PopoverClip, popover_outline, popover_surface};
use super::popover_fill;

/// Standard app-menu rows after the jump list, in Windows 11 order.
const STANDARD_ROWS: usize = 8;

/// Measured placement and height of one app menu in bar-window points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct AppMenuGeometry {
    /// Natural inner content height (rows and separators, without padding).
    pub(crate) content_height: f32,
    /// Local left edge of the popover.
    pub(crate) x: f32,
    /// Local top edge of the popover.
    pub(crate) y: f32,
    /// Outer popover height after capping to the room above the anchor.
    pub(crate) height: f32,
    /// Whether the rows overflow the bounded height and must scroll.
    pub(crate) scrolls: bool,
}

/// Compute the row content height for the app menu's exact child order.
fn app_menu_content_height(
    menu: &MenuTokens,
    section_header: f32,
    sections: &[ResolvedJumpSection],
) -> f32 {
    let header = menu.header.max(0.0);
    let item = menu.item.max(0.0);
    let gap = menu.item_gap.max(0.0);
    let separator = if menu.separators {
        tokens::BAR_ISLAND_SEPARATOR_WIDTH
    } else {
        0.0
    };
    let section_gap = if menu.separators { separator } else { gap };
    let mut height = 0.0;
    if header > 0.0 {
        height += header;
        height += if menu.separators {
            separator
        } else {
            menu.title_gap.max(0.0)
        };
    }
    for (index, section) in sections.iter().enumerate() {
        if index > 0 {
            height += section_gap;
        }
        height += section_header.max(0.0);
        let items = section.items.len() as f32;
        if items > 0.0 {
            height += items * item + (items - 1.0) * gap;
        }
    }
    if !sections.is_empty() {
        height += section_gap;
    }
    let rows = STANDARD_ROWS as f32;
    height + rows * item + (rows - 1.0) * gap
}

/// Place one app menu inside the bar canvas above `anchor_y`, capping its
/// height to the room above the anchor and flagging overflow for scrolling.
#[must_use]
pub(crate) fn app_menu_geometry(
    state: &BarState,
    panel: &PanelTokens,
    sections: &[ResolvedJumpSection],
    anchor_x: f32,
    anchor_y: f32,
) -> AppMenuGeometry {
    let menu = &panel.jump;
    let content_height = app_menu_content_height(menu, panel.search.section_header, sections);
    let padding = menu.padding.max(0.0) * 2.0;
    let natural = content_height + padding;
    let width = menu.width.max(0.0);
    let canvas_width = if state.bar_width.is_finite() && state.bar_width > 0.0 {
        state.bar_width
    } else {
        tokens::BAR_WIDTH
    };
    let canvas_height = if state.bar_height.is_finite() && state.bar_height > 0.0 {
        state.bar_height
    } else {
        tokens::BAR_ISLAND_WINDOW_HEIGHT
    };
    let anchor_gap = tokens::BAR_PANEL_ANCHOR_GAP;
    let top_margin = tokens::BAR_PANEL_GAP;
    let minimum = menu.item.max(0.0) + padding;
    let room = (anchor_y - anchor_gap - top_margin).max(minimum);
    let height = natural.min(room).min(canvas_height.max(minimum));
    let scrolls = natural > height + 0.5;
    let x = if anchor_x.is_finite() {
        (anchor_x - width / 2.0).clamp(0.0, (canvas_width.max(width) - width).max(0.0))
    } else {
        ((canvas_width - width) / 2.0).max(0.0)
    };
    let preferred_y = if anchor_y.is_finite() {
        anchor_y - anchor_gap - height
    } else {
        top_margin
    };
    let y = preferred_y.clamp(0.0, (canvas_height - height).max(0.0));
    AppMenuGeometry {
        content_height,
        x,
        y,
        height,
        scrolls,
    }
}

/// Build the Windows 11-style app menu anchored above `anchor_y`.
pub(crate) fn jump_menu(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    anchor_x: f32,
    anchor_y: f32,
) -> Option<El> {
    let menu_state = state.menu.as_ref()?;
    let app_id = menu_state.app.as_ref()?;
    let app = state
        .apps
        .snapshot
        .apps
        .iter()
        .find(|app| &app.id == app_id)?;
    let launcher = state.app_launcher(app_id);
    let hwnd = app.windows.first().map_or(0, |window| window.hwnd);
    let caps = capabilities(launcher.as_ref(), hwnd != 0);
    let sections = resolve_jump_sections(state, app);
    let geometry = app_menu_geometry(state, panel, &sections, anchor_x, anchor_y);
    let menu = panel.jump;
    let id = app.id.clone();
    let pinned = state.apps.is_pinned(app_id);
    let start_pinned = state.is_start_pinned(app_id);

    let mut content = col().w_full().gap(0.0);
    if menu.header > 0.0 {
        content = content.child(app_header(state, bar, app, &menu));
        content = content.child(after_block(bar, &menu, menu.title_gap));
    }
    let mut jump_index = 0usize;
    for (section_index, section) in sections.iter().enumerate() {
        if section_index > 0 {
            content = content.child(after_block(bar, &menu, menu.item_gap));
        }
        content = content.child(section_header_row(
            bar,
            panel,
            &menu,
            section_index,
            &section.title,
        ));
        for (item_index, item) in section.items.iter().enumerate() {
            if item_index > 0 && menu.item_gap > 0.0 {
                content = content.child(el().w_full().h(menu.item_gap));
            }
            content = content.child(jump_row(bar, panel, &menu, &id, jump_index, item));
            jump_index += 1;
        }
    }
    if !sections.is_empty() {
        content = content.child(after_block(bar, &menu, menu.item_gap));
    }

    let rows = standard_rows(
        bar,
        panel,
        &menu,
        &caps,
        &id,
        &app.name,
        pinned,
        start_pinned,
    );
    for (index, row) in rows.into_iter().enumerate() {
        if index > 0 && menu.item_gap > 0.0 {
            content = content.child(el().w_full().h(menu.item_gap));
        }
        content = content.child(row);
    }

    let fill = popover_fill(bar, menu.surface);
    let body = if geometry.scrolls {
        let viewport = col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(0.0)
            .scroll(ScrollSpec::default())
            .child(content);
        col()
            .w_full()
            .h_full()
            .min_h(0.0)
            .padding(menu.padding)
            .gap(0.0)
            .child(viewport)
    } else {
        col().w_full().padding(menu.padding).gap(0.0).child(content)
    };
    let mut frame = popover_surface(panel, bar, fill, menu.radius, PopoverClip::Unclipped, body)
        .absolute(geometry.x, geometry.y)
        .w(menu.width)
        .key("app-menu");
    if geometry.scrolls {
        frame = frame.h(geometry.height);
    }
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

/// The header row: app icon and name, keyed for scene and tree assertions.
fn app_header(
    state: &BarState,
    bar: &BarTokens,
    app: &openotch_platform::taskbar::AppEntry,
    menu: &MenuTokens,
) -> El {
    row()
        .w_full()
        .h(menu.header)
        .key("app-menu-header")
        .px(menu.header_padding)
        .gap(tokens::BAR_PANEL_GAP)
        .items_center()
        .child(program_icon_sized(state, app, bar, menu.header_icon))
        .child(
            text(app.name.clone())
                .font(menu.header_text)
                .color(bar.text)
                .truncate()
                .grow(1.0),
        )
}

/// The block after a header, a section or the jump list: a hairline when the
/// theme separates rows, otherwise a zero or sparse spacer of `gap` height.
fn after_block(bar: &BarTokens, menu: &MenuTokens, gap: f32) -> El {
    if menu.separators {
        menu_separator(bar)
    } else if gap > 0.0 {
        el().w_full().h(gap)
    } else {
        el().w_full().h(0.0)
    }
}

/// One jump-list section header.
fn section_header_row(
    bar: &BarTokens,
    panel: &PanelTokens,
    menu: &MenuTokens,
    index: usize,
    title: &str,
) -> El {
    row()
        .w_full()
        .h(panel.search.section_header)
        .key(format!("app-menu-section-{index}"))
        .px(menu.row_padding)
        .items_center()
        .child(
            text(title.to_owned())
                .font(panel.search.section_text)
                .color(bar.text_secondary)
                .truncate(),
        )
}

/// One app-specific jump-list row: a window row or a launch target.
fn jump_row(
    bar: &BarTokens,
    panel: &PanelTokens,
    menu: &MenuTokens,
    app: &AppId,
    index: usize,
    item: &super::super::super::app_menu::ResolvedJumpItem,
) -> El {
    let title = item.title.clone();
    let label = title.clone();
    let app_id = app.clone();
    let action = item.action.clone();
    row()
        .w_full()
        .h(menu.item)
        .key(format!("app-menu-jump-{index}"))
        .radius(menu.item_radius)
        .px(menu.row_padding)
        .items_center()
        .hit()
        .role("button")
        .label(label)
        .help(title.clone())
        .focusable(true)
        .hover(hover_fill(panel))
        .press_scale(tokens::PRESS_SCALE)
        .on_press(move |s: &mut BarState| match &action {
            MenuJumpAction::Window(hwnd) => {
                let _ = s.activate_menu_window(&app_id, *hwnd);
            }
            MenuJumpAction::Launch(target) => {
                let _ = s.perform_app_menu_action(&app_id, AppMenuAction::Launch(target.clone()));
            }
        })
        .child(
            text(title)
                .font(menu.text)
                .color(bar.text)
                .truncate()
                .grow(1.0),
        )
}

/// The eight standard Windows 11 rows in screenshot order.
#[allow(clippy::too_many_arguments)]
fn standard_rows(
    bar: &BarTokens,
    panel: &PanelTokens,
    menu: &MenuTokens,
    caps: &AppMenuCapabilities,
    id: &AppId,
    _name: &str,
    pinned: bool,
    start_pinned: bool,
) -> Vec<El> {
    let run_id = id.clone();
    let location_id = id.clone();
    let dock_id = id.clone();
    let start_id = id.clone();
    let properties_id = id.clone();
    let fit_id = id.clone();
    let close_id = id.clone();
    let end_id = id.clone();
    let dock_label = if pinned {
        "Unpin from dock"
    } else {
        "Pin to the dock"
    };
    let start_label = if start_pinned {
        "Unpin from Start"
    } else {
        "Pin to Start"
    };
    vec![
        standard_row(
            bar,
            panel,
            menu,
            "app-menu-runas",
            &icons::LOCK,
            "Run as administrator",
            caps.run_as_admin,
            false,
            move |s| {
                let _ = s.perform_app_menu_action(&run_id, AppMenuAction::RunAsAdmin);
            },
        ),
        standard_row(
            bar,
            panel,
            menu,
            "app-menu-location",
            &icons::FOLDER,
            "Open file location",
            caps.open_file_location,
            false,
            move |s| {
                let _ = s.perform_app_menu_action(&location_id, AppMenuAction::OpenFileLocation);
            },
        ),
        standard_row(
            bar,
            panel,
            menu,
            "app-menu-pin-dock",
            &icons::PIN,
            dock_label,
            AppMenuAvailability::Enabled,
            pinned,
            move |s| {
                s.toggle_pin(&dock_id);
                s.menu = None;
            },
        ),
        standard_row(
            bar,
            panel,
            menu,
            "app-menu-pin-start",
            &icons::PIN,
            start_label,
            AppMenuAvailability::Enabled,
            start_pinned,
            move |s| {
                s.toggle_start_pin(&start_id);
                s.menu = None;
            },
        ),
        standard_row(
            bar,
            panel,
            menu,
            "app-menu-properties",
            &icons::GEAR,
            "Properties",
            caps.properties,
            false,
            move |s| {
                let _ = s.perform_app_menu_action(&properties_id, AppMenuAction::Properties);
            },
        ),
        standard_row(
            bar,
            panel,
            menu,
            "app-menu-fit",
            &icons::TASK_VIEW,
            "Fit to screen",
            caps.fit_to_screen,
            false,
            move |s| {
                let _ = s.perform_app_menu_action(&fit_id, AppMenuAction::FitToScreen);
            },
        ),
        standard_row(
            bar,
            panel,
            menu,
            "app-menu-close",
            &icons::PLUS,
            "Close window",
            caps.close_window,
            false,
            move |s| {
                let _ = s.perform_app_menu_action(&close_id, AppMenuAction::CloseWindow);
            },
        ),
        standard_row(
            bar,
            panel,
            menu,
            "app-menu-endtask",
            &icons::POWER,
            "End task",
            caps.end_task,
            false,
            move |s| {
                let _ = s.perform_app_menu_action(&end_id, AppMenuAction::EndTask);
            },
        ),
    ]
}

/// One hairline between two popover groups.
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

/// One standard popover action row, enabled or honestly disabled.
#[allow(clippy::too_many_arguments)]
fn standard_row(
    bar: &BarTokens,
    panel: &PanelTokens,
    menu: &MenuTokens,
    key: &'static str,
    glyph: &'static openotch_ui::rune::Icon,
    label: &'static str,
    availability: AppMenuAvailability,
    active: bool,
    action: impl Fn(&mut BarState) + 'static,
) -> El {
    if let Some(reason) = availability.reason() {
        let ink = bar.text_secondary.alpha(panel.disabled_alpha);
        let mut glyph_el = icon(glyph, menu.glyph).color(ink);
        if key == "app-menu-close" {
            glyph_el = glyph_el.rotate(std::f32::consts::FRAC_PI_4);
        }
        return row()
            .w_full()
            .h(menu.item)
            .key(key)
            .radius(menu.item_radius)
            .px(menu.row_padding)
            .gap(tokens::BAR_PANEL_GAP)
            .items_center()
            .role("button")
            .disabled(true)
            .label(format!("{label}: {reason}"))
            .help(reason)
            .focusable(false)
            .child(glyph_el)
            .child(
                text(String::from(label))
                    .font(menu.text)
                    .color(ink)
                    .grow(1.0)
                    .min_w(0.0)
                    .wrap(),
            );
    }
    let ink = if active { bar.accent } else { bar.text };
    let mut glyph_el = icon(glyph, menu.glyph).color(ink);
    if key == "app-menu-close" {
        glyph_el = glyph_el.rotate(std::f32::consts::FRAC_PI_4);
    }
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
        .child(glyph_el)
        .child(
            text(String::from(label))
                .font(menu.text)
                .color(ink)
                .grow(1.0)
                .min_w(0.0)
                .wrap(),
        )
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
    // The bar's own menu, not an app's menu.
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
    body = popover_outline(panel, bar, menu.radius, body);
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
