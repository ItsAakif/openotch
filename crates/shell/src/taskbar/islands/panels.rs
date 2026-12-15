//! The shared flyout panels, preview card, jump menu and bar context menu.
//!
//! Every island flyout is placed and sized here: the panel shell with its
//! theme surface, the Start, Search and other panel bodies, the window preview,
//! the app jump menu and the bar's right-click menu. The panel tokens choose
//! the chrome, so the caller never matches on a theme and the panel bodies
//! only read the sizes and type they draw with.

use openotch_platform::notifications::{NotificationAccess, NotificationItem};
use openotch_platform::taskbar::AppEntry;
use openotch_ui::rune::{Align, El, Transition, col, el, icon, row, text};
use openotch_ui::theme::{BarTokens, IslandTokens, PanelTokens};
use openotch_ui::{icons_ios, icons_material, tokens};

use super::super::BarState;
use super::super::flyout::{FlyoutKind, FlyoutState};
use super::super::geometry::{IslandFrame, Rect, Size};
use super::super::view::{activate, app_label, entry, menu_fill};
use super::{IslandPlate, Strip, app_capacity, split_order};

/// The room a flyout panel may occupy above its island anchor.
///
/// Computed once per panel from the anchor and the safe display area so every
/// height planner clamps to the same runtime room instead of a fixed overlay
/// constant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PanelRoom {
    /// Maximum panel width inside the safe display area, in points.
    pub width: f32,
    /// Maximum panel height above the anchor, in points.
    pub height: f32,
}

/// The display area held one island margin inside the overlay edges.
pub(crate) fn panel_display(display: Rect) -> Rect {
    let inset = tokens::BAR_ISLAND_MARGIN;
    Rect::new(
        display.x + inset,
        display.y,
        (display.width - inset * 2.0).max(1.0),
        display.height,
    )
}

/// The panel room above `anchor` inside the safe display area.
pub(crate) fn panel_room(anchor: Rect, safe_display: Rect) -> PanelRoom {
    PanelRoom {
        width: safe_display.width,
        height: (anchor.y - tokens::BAR_PANEL_ANCHOR_GAP - safe_display.y).max(1.0),
    }
}

/// The open flyout panel, placed above its island.
pub(super) fn panel(
    state: &BarState,
    bar: &BarTokens,
    island: &IslandTokens,
    plate: IslandPlate,
    strip: &Strip,
    frame: &IslandFrame,
    display: Rect,
) -> Option<El> {
    let kind = state.flyout.kind()?;
    let anchor = state.flyout.anchor()?;
    let panel = state.tokens().panel();
    // Keep every panel a margin inside the display so its rim is never cut by
    // the screenshot or the overlay edge.
    let safe_display = panel_display(display);
    // A panel never covers the island it opens from: the design height is
    // clamped to the room above the anchor on short displays.
    let room = panel_room(anchor, safe_display);
    let (width, height) = panel_size(state, island, strip, kind, frame, &panel, room);
    let size = Size { width, height };
    let placed = match kind {
        FlyoutKind::Start => Rect::new(
            anchor.x.clamp(
                safe_display.x,
                (safe_display.right() - size.width).max(safe_display.x),
            ),
            anchor.y - tokens::BAR_PANEL_ANCHOR_GAP - size.height,
            size.width,
            size.height,
        ),
        FlyoutKind::Spotlight => Rect::new(
            search_field_left(anchor, plate).clamp(
                safe_display.x,
                (safe_display.right() - size.width).max(safe_display.x),
            ),
            anchor.y - tokens::BAR_PANEL_ANCHOR_GAP - size.height,
            size.width,
            size.height,
        ),
        _ => FlyoutState::anchor_for(safe_display, size, anchor, tokens::BAR_PANEL_ANCHOR_GAP),
    };
    let body = match kind {
        FlyoutKind::Start => super::super::start::start_panel(state, bar, room),
        FlyoutKind::Spotlight => super::super::search::search_panel(state, bar, room),
        FlyoutKind::QuickSettings => {
            super::super::control_centre::control_centre(state, bar, size.width, room)
        }
        FlyoutKind::Notifications => notifications_panel(state, bar, &panel, room),
        FlyoutKind::Calendar => calendar_panel(state, bar, &panel, room),
        FlyoutKind::Overflow => overflow_panel(state, bar, island, strip, frame, &panel, room),
        FlyoutKind::Clipboard => return None,
    };
    Some(panel_shell(&panel, bar, placed, kind, body))
}

/// The measured panel size for one flyout, clamped to its runtime room.
fn panel_size(
    state: &BarState,
    island: &IslandTokens,
    strip: &Strip,
    kind: FlyoutKind,
    frame: &IslandFrame,
    panel: &PanelTokens,
    room: PanelRoom,
) -> (f32, f32) {
    let (width, height) = match kind {
        FlyoutKind::Start => (
            panel.start_width,
            super::super::start::panel_height(state, panel, room),
        ),
        FlyoutKind::Clipboard => (tokens::BAR_PANEL_WIDTH, tokens::BAR_PANEL_HEIGHT),
        FlyoutKind::QuickSettings => (
            panel.control_width,
            super::super::control_centre::panel_height(panel, room),
        ),
        FlyoutKind::Spotlight => {
            let count = state.apps.search(state.search_text.trim()).len();
            let rows = if count == 0 {
                panel.empty
            } else {
                count as f32 * panel.search_row
                    + count.saturating_sub(1) as f32 * tokens::BAR_LABEL_GAP
            };
            let height = panel.padding * 2.0 + panel.header + panel.gap * 2.0 + panel.field + rows;
            let height = height
                .clamp(panel.search_min_height, panel.search_height)
                .min(room.height);
            (panel.search_width, height)
        }
        FlyoutKind::Notifications => (
            panel.notifications_width,
            notifications_height(state, panel, room),
        ),
        FlyoutKind::Calendar => (panel.calendar_width, panel.calendar_height.min(room.height)),
        FlyoutKind::Overflow => (
            panel.overflow_width,
            overflow_height(state, island, strip, frame, panel, room),
        ),
    };
    (width.min(room.width), height.min(room.height))
}

/// The content-driven notification height for one panel value.
///
/// The list shows one to four rows; the footer is always present. iOS keeps
/// its measured floor, ceiling and one extra gap of breathing room. Material
/// stops at four 64 pt rows and the 420 pt cap.
fn notifications_height(state: &BarState, panel: &PanelTokens, room: PanelRoom) -> f32 {
    let allowed = state.tray.notifications.access == NotificationAccess::Allowed;
    let count = if allowed {
        state.tray.notifications.items.len().clamp(1, 4)
    } else {
        1
    };
    let flat = panel.rim <= 0.0;
    let row = if flat {
        tokens::M3E_NOTIFICATION_ROW
    } else {
        tokens::BAR_PANEL_NOTIFICATION_ROW
    };
    let row_gap = if flat { 0.0 } else { tokens::BAR_LABEL_GAP };
    let slack = if flat { 0.0 } else { panel.gap };
    let height = panel.padding * 2.0
        + panel.header
        + panel.gap * 2.0
        + count as f32 * row
        + count.saturating_sub(1) as f32 * row_gap
        + panel.footer
        + slack;
    let height = if flat {
        height.min(tokens::M3E_NOTIFICATIONS_MAX_HEIGHT)
    } else {
        height.clamp(
            tokens::BAR_PANEL_NOTIFICATIONS_MIN_HEIGHT,
            tokens::BAR_PANEL_NOTIFICATIONS_MAX_HEIGHT,
        )
    };
    height.min(room.height)
}

/// The content-driven overflow height for one panel value.
fn overflow_height(
    state: &BarState,
    island: &IslandTokens,
    strip: &Strip,
    frame: &IslandFrame,
    panel: &PanelTokens,
    room: PanelRoom,
) -> f32 {
    let capacity = app_capacity(strip, island, frame.middle.width);
    let (_, overflow) = split_order(state.apps.ordered(), capacity);
    let (visible, more) = overflow_plan(overflow.len(), panel);
    let flat = panel.rim <= 0.0;
    let row = if flat {
        tokens::M3E_ROW_HEIGHT
    } else {
        tokens::BAR_PANEL_ROW_HEIGHT
    };
    let gap = if flat { 0.0 } else { tokens::BAR_PANEL_GAP };
    let pitch = row + gap;
    let mut height =
        overflow_chrome(panel) + visible as f32 * pitch - if visible > 0 { gap } else { 0.0 };
    if more > 0 {
        height += panel.footer + tokens::BAR_LABEL_GAP;
    }
    let max = if flat {
        tokens::M3E_OVERFLOW_MAX_HEIGHT
    } else {
        tokens::BAR_PANEL_OVERFLOW_MAX_HEIGHT
    };
    height.min(max).min(room.height)
}

/// The overflow roster's header, padding and bottom breathing room.
fn overflow_chrome(panel: &PanelTokens) -> f32 {
    panel.padding * 2.0 + panel.header + panel.gap + tokens::BAR_PANEL_OVERFLOW_BOTTOM
}

/// How many whole overflow rows fit, and how many the footer reports.
pub(crate) fn overflow_plan(count: usize, panel: &PanelTokens) -> (usize, usize) {
    let flat = panel.rim <= 0.0;
    let row = if flat {
        tokens::M3E_ROW_HEIGHT
    } else {
        tokens::BAR_PANEL_ROW_HEIGHT
    };
    let gap = if flat { 0.0 } else { tokens::BAR_PANEL_GAP };
    let pitch = row + gap;
    let max = if flat {
        tokens::M3E_OVERFLOW_MAX_HEIGHT
    } else {
        tokens::BAR_PANEL_OVERFLOW_MAX_HEIGHT
    };
    let room = (max - overflow_chrome(panel)).max(pitch);
    let all = (room / pitch).floor().max(1.0) as usize;
    if count <= all {
        return (count, 0);
    }
    let footer = panel.footer + tokens::BAR_LABEL_GAP;
    let visible = (((room - footer) / pitch).floor().max(1.0) as usize).min(count);
    (visible, count - visible)
}

/// The search field's left edge inside the left island.
///
/// iOS places its field after the 40 pt Start target; Material after its 48 pt
/// target on the 8 pt Start-to-field gap, so the Search panel lands on the real
/// field in either theme.
fn search_field_left(island: Rect, plate: IslandPlate) -> f32 {
    let offset = match plate {
        IslandPlate::Glass => {
            tokens::BAR_ISLAND_PAD + tokens::BAR_ISLAND_TARGET + tokens::BAR_ISLAND_GAP
        }
        IslandPlate::Tonal => {
            tokens::M3E_ISLAND_PAD + tokens::M3E_ICON_BUTTON + tokens::BAR_PANEL_GAP
        }
    };
    island.x + offset
}

/// The shared painted panel shell.
fn panel_shell(panel: &PanelTokens, bar: &BarTokens, rect: Rect, kind: FlyoutKind, body: El) -> El {
    let key = match kind {
        FlyoutKind::Start => "island-panel-start",
        FlyoutKind::Spotlight => "island-panel-search",
        FlyoutKind::QuickSettings => "island-panel-control",
        FlyoutKind::Notifications => "island-panel-notifications",
        FlyoutKind::Calendar => "island-panel-calendar",
        FlyoutKind::Overflow => "island-panel-overflow",
        FlyoutKind::Clipboard => "island-panel-clipboard",
    };
    if panel.rim <= 0.0 {
        // Material paints one flat tonal surface: no rim, border, gradient,
        // shadow or elevation tint. The clip keeps scrolling content inside the
        // rounded silhouette.
        //
        // The panel rises from one anchor gap below its place and fades on the
        // two named M3E curves. A Rune presence track carries one curve per
        // side, so the offset rides the panel tweens rather than a second
        // spring; Reduced Motion lands both at once.
        return col()
            .absolute(rect.x, rect.y)
            .w(rect.width)
            .h(rect.height)
            .radius(panel.radius)
            .fill(panel.surface)
            .clip_rounded(panel.radius)
            .padding(panel.padding)
            .gap(panel.gap)
            .key(key)
            .hit()
            .role("dialog")
            .transition(
                Transition::offset(0.0, tokens::BAR_PANEL_ANCHOR_GAP)
                    .combined(Transition::opacity()),
            )
            .transition_motion(tokens::M3E_PANEL_ENTER, tokens::M3E_PANEL_EXIT)
            .child(body);
    }
    // The rim is a filled plate one point larger than the panel: a stroked ring
    // thickens where a continuous corner turns and a wide border is split into
    // bands, so both leave a bright 1 px crescent at one corner. A filled outer
    // plate has a single anti-aliased silhouette and stays uniform.
    let inner = (panel.radius - panel.rim).max(0.0);
    let mut shell = col()
        .absolute(rect.x, rect.y)
        .w(rect.width)
        .h(rect.height)
        .radius(panel.radius)
        .fill(tokens::BAR_PANEL_RIM_FILL)
        .padding(panel.rim)
        .key(key)
        .hit()
        .role("dialog")
        .child(
            col()
                .w_full()
                .h_full()
                .radius(inner)
                .fill(panel.surface)
                .clip_rounded(inner)
                .padding(panel.padding)
                .gap(panel.gap)
                .child(body),
        )
        // The same 1 px crown light the islands wear, so the top edge is the
        // brightest part of the rim and every corner stays below it. It spans
        // only the straight top run, so it never draws outside the corner arc.
        .child(
            el().absolute(inner, 0.0)
                .w((rect.width - 2.0 - inner * 2.0).max(0.0))
                .h(tokens::BAR_ISLAND_HIGHLIGHT_HEIGHT)
                .gradient(
                    tokens::BAR_ISLAND_HIGHLIGHT_TOP,
                    tokens::BAR_ISLAND_HIGHLIGHT_BOTTOM,
                ),
        );
    if panel.shadow {
        shell = shell.box_shadow(bar.shadow);
    }
    shell
}

/// One app row in a list panel.
pub(super) fn panel_app_row(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    index: usize,
    app: &AppEntry,
    key_prefix: &'static str,
) -> El {
    let flat = panel.rim <= 0.0;
    let hwnd = app.windows.first().map_or(0, |window| window.hwnd);
    let id = app.id.clone();
    // The flat row uses the same honest window-title fallback as Start: a
    // window titled exactly like its app never repeats the name as a detail.
    let detail = if flat {
        super::super::start::window_detail(app)
    } else {
        match app.windows.len() {
            0 => String::from("Not running"),
            1 => app.windows[0].title.clone(),
            count => format!("{count} windows"),
        }
    };
    let name_font = if flat {
        panel.label_text
    } else {
        bar.label_text
    };
    let detail_font = if flat {
        panel.detail_text
    } else {
        tokens::BAR_DATE_TEXT
    };
    let mut detail_column = col().grow(1.0).gap(tokens::BAR_LABEL_GAP).child(
        text(app.name.clone())
            .font(name_font)
            .color(bar.text)
            .truncate(),
    );
    detail_column = detail_column.child(
        text(detail)
            .font(detail_font)
            .color(bar.text_secondary)
            .truncate(),
    );
    row()
        .w_full()
        .h(if flat {
            tokens::M3E_ROW_HEIGHT
        } else {
            tokens::BAR_PANEL_ROW_HEIGHT
        })
        .key(format!("{key_prefix}-{index}"))
        .radius(panel.row_radius)
        .px(if flat { 0.0 } else { tokens::BAR_PANEL_PADDING })
        .gap(if flat {
            panel.gap
        } else {
            tokens::BAR_PANEL_GAP
        })
        .items_center()
        .hit()
        .role("button")
        .label(app_label(app))
        .help(app_label(app))
        .focusable(true)
        .hover(if flat { panel.state_hover } else { bar.hover })
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut BarState| activate(s, id.clone(), hwnd))
        .child(super::super::view::program_icon_sized(
            state,
            index,
            app,
            bar,
            if flat {
                tokens::M3E_ICON
            } else {
                tokens::BAR_PANEL_ICON
            },
        ))
        .child(detail_column)
}

/// The bell's notification panel.
///
/// The height planner clamps to `room`; the body keeps its fixed rows until a
/// later slice reflows the list into the room.
fn notifications_panel(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    _room: PanelRoom,
) -> El {
    let flat = panel.rim <= 0.0;
    let tray = &state.tray;
    let allowed = tray.notifications.access == NotificationAccess::Allowed;
    let count = if allowed {
        tray.notifications.items.len()
    } else {
        0
    };
    let mut list =
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(if flat { 0.0 } else { tokens::BAR_LABEL_GAP });
    if !allowed {
        list = list.child(empty_note(
            bar,
            panel,
            tray.notifications
                .reason
                .clone()
                .unwrap_or_else(|| tray.notifications_label()),
        ));
    } else if count == 0 {
        list = list.child(empty_note(bar, panel, String::from("No notifications")));
    } else {
        for item in tray.notifications.items.iter().take(4) {
            list = list.child(notification_row(bar, panel, item));
        }
    }
    col()
        .w_full()
        .h_full()
        .gap(panel.gap)
        .child(panel_header(
            bar,
            panel,
            "Notifications",
            Some(tray.notifications_label()),
        ))
        .child(list)
        .child(clear_all_footer(bar, panel, count > 0))
}

/// One notification: an app mark, title, app and time.
fn notification_row(bar: &BarTokens, panel: &PanelTokens, item: &NotificationItem) -> El {
    let flat = panel.rim <= 0.0;
    let time = openotch_platform::clock::format_hm_ampm(item.clock_hour, item.clock_minute);
    let body = if item.detail.trim().is_empty() {
        item.app_name.clone()
    } else {
        item.detail.clone()
    };
    let mut labels = col().grow(1.0).min_w(0.0).gap(tokens::BAR_LABEL_GAP).child(
        text(item.title.clone())
            .font(panel.label_text)
            .color(bar.text)
            .truncate(),
    );
    if flat {
        labels = labels.child(
            text(format!("{} \u{00b7} {}", item.app_name, time))
                .font(panel.meta_text)
                .color(bar.text_secondary)
                .truncate(),
        );
    } else {
        labels = labels.child(
            text(body)
                .font(panel.detail_text)
                .color(bar.text_secondary)
                .truncate(),
        );
    }
    let mut row = row()
        .w_full()
        .h(if flat {
            tokens::M3E_NOTIFICATION_ROW
        } else {
            tokens::BAR_PANEL_NOTIFICATION_ROW
        })
        .key(format!("notification-{}", item.id))
        .radius(panel.row_radius)
        .px(if flat { 0.0 } else { tokens::BAR_PANEL_GAP })
        .gap(if flat {
            panel.gap
        } else {
            tokens::BAR_ISLAND_GAP + tokens::BAR_LABEL_GAP
        })
        .items_center()
        .role("article")
        .label(format!("{}: {}", item.app_name, item.title));
    if flat {
        row = row.child(
            el().size(tokens::M3E_ICON, tokens::M3E_ICON)
                .center()
                .child(icon(&icons_material::BELL, tokens::M3E_ICON).color(bar.text_secondary)),
        );
    } else {
        row = row.child(
            el().size(
                tokens::BAR_PANEL_NOTIFICATION_ICON,
                tokens::BAR_PANEL_NOTIFICATION_ICON,
            )
            .radius(tokens::BAR_PANEL_NOTIFICATION_RADIUS)
            .fill(bar.segment)
            .center()
            .child(icon(&icons_ios::BELL_ICON, tokens::BAR_JUMP_GLYPH).color(bar.text_secondary)),
        );
    }
    row = row.child(labels);
    if !flat {
        row = row.child(text(time).font(panel.meta_text).color(bar.text_secondary));
    }
    row
}

/// The panel's "Clear all" footer.
fn clear_all_footer(bar: &BarTokens, panel: &PanelTokens, enabled: bool) -> El {
    let flat = panel.rim <= 0.0;
    let mut footer = row()
        .w_full()
        .h(panel.footer)
        .items_center()
        .justify_end()
        .child(el().grow(1.0));
    if !enabled {
        return footer;
    }
    let clear = clear_notifications;
    if flat {
        footer = footer.child(
            el().h(panel.footer)
                .px(panel.gap)
                .radius(panel.row_radius)
                .center()
                .hit()
                .role("button")
                .label_static("Clear all notifications")
                .focusable(true)
                .hover(panel.state_hover)
                .hover_motion(bar.hover_motion, bar.hover_motion)
                .press_scale(tokens::PRESS_SCALE)
                .press_motion(bar.press_motion, bar.press_motion)
                .on_press(clear)
                .key("notifications-clear")
                .child(
                    text(String::from("Clear all"))
                        .font(tokens::M3E_LABEL_LARGE)
                        .color(tokens::MATERIAL_PRIMARY),
                ),
        );
    } else {
        footer = footer.child(
            el().h(tokens::BAR_CONTROL_STEP)
                .px(tokens::BAR_PANEL_PADDING)
                .radius(tokens::BAR_CONTROL_STEP / 2.0)
                .fill(bar.segment)
                .center()
                .hit()
                .role("button")
                .label_static("Clear all notifications")
                .focusable(true)
                .hover(bar.hover)
                .press_scale(tokens::PRESS_SCALE)
                .on_press(clear)
                .key("notifications-clear")
                .child(
                    text(String::from("Clear all"))
                        .font(tokens::BAR_PANEL_TITLE_TEXT)
                        .color(bar.text),
                ),
        );
    }
    footer
}

/// Clear the local notification snapshot for this showing.
///
/// The port exposes no dismiss command, so the next refresh repopulates
/// anything Windows still lists.
fn clear_notifications(state: &mut BarState) {
    state.tray.notifications.items.clear();
}

/// The clock's calendar panel.
///
/// The planner clamps the height to `room`; the body keeps its fixed content
/// until a later slice reflows it.
fn calendar_panel(state: &BarState, bar: &BarTokens, panel: &PanelTokens, _room: PanelRoom) -> El {
    let flat = panel.rim <= 0.0;
    let today = state
        .date_label
        .split(',')
        .next()
        .unwrap_or(&state.date_label)
        .to_owned();
    let rest = state
        .date_label
        .split_once(',')
        .map(|(_, tail)| tail.trim().to_owned())
        .unwrap_or_else(|| state.date_label.clone());
    let mut parts = rest.split_whitespace();
    let month = parts.next().unwrap_or_default().to_owned();
    let day = parts.next().unwrap_or_default().to_owned();
    let weekdays = [
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
        "Sunday",
    ];
    let week_height = if flat {
        tokens::M3E_WEEK_ROW
    } else {
        tokens::BAR_PANEL_WEEK_HEIGHT
    };
    let day_height = if flat {
        tokens::M3E_DAY_NUMBER
    } else {
        tokens::BAR_PANEL_TODAY_HEIGHT
    };
    let mut week = row().w_full().gap(if flat {
        tokens::M3E_NAV_GAP
    } else {
        tokens::BAR_LABEL_GAP
    });
    for weekday in weekdays {
        let active = weekday == today;
        let fill = if active && flat {
            tokens::MATERIAL_PRIMARY_CONTAINER
        } else if active {
            bar.hover
        } else {
            tokens::TRANSPARENT
        };
        let ink = if active && flat {
            tokens::MATERIAL_ON_PRIMARY_CONTAINER
        } else if active {
            bar.accent
        } else {
            bar.text_secondary
        };
        week = week.child(
            el().grow(1.0)
                .h(week_height)
                .key(format!("calendar-{weekday}"))
                .radius(if flat {
                    week_height / 2.0
                } else {
                    panel.row_radius
                })
                .fill(fill)
                .center()
                .child(
                    text(weekday[..3].to_owned())
                        .font(panel.meta_text)
                        .color(ink),
                ),
        );
    }
    let day_text = if flat {
        tokens::M3E_HEADLINE_SMALL
    } else {
        tokens::BAR_PANEL_DAY_TEXT
    };
    let mut today_row = row()
        .w_full()
        .h(day_height)
        .radius(tokens::BAR_PANEL_PADDING)
        .fill(if flat {
            tokens::TRANSPARENT
        } else {
            bar.segment
        })
        .px(if flat {
            panel.gap
        } else {
            tokens::BAR_PANEL_GAP + tokens::BAR_LABEL_GAP
        })
        .gap(if flat {
            panel.gap
        } else {
            tokens::BAR_PANEL_GAP + tokens::BAR_LABEL_GAP
        })
        .items_center()
        .key("calendar-today")
        .child(text(day).font(day_text).color(bar.text));
    today_row = today_row.child(
        col()
            .grow(1.0)
            .gap(tokens::BAR_LABEL_GAP)
            .child(
                text(today.clone())
                    .font(panel.label_text)
                    .color(bar.text)
                    .truncate(),
            )
            .child(
                text(month)
                    .font(panel.meta_text)
                    .color(bar.text_secondary)
                    .truncate(),
            ),
    );
    col()
        .w_full()
        .h_full()
        .gap(panel.gap)
        .child(panel_header(
            bar,
            panel,
            "Calendar",
            Some(state.date_label.clone()),
        ))
        .child(week)
        .child(today_row)
        .child(empty_note(bar, panel, String::from("No events today")))
}

/// A panel header with an optional right-aligned meta line.
pub(crate) fn panel_header(
    bar: &BarTokens,
    panel: &PanelTokens,
    title: &str,
    meta: Option<String>,
) -> El {
    let mut header = row()
        .w_full()
        .h(panel.header)
        .items_center()
        .gap(panel.gap)
        .child(
            text(title.to_owned())
                .font(panel.title_text)
                .color(bar.text),
        );
    if let Some(meta) = meta {
        header = header.child(
            text(meta)
                .font(panel.meta_text)
                .color(bar.text_secondary)
                .grow(1.0)
                .align(Align::End)
                .truncate(),
        );
    }
    header
}

/// A centred empty or error line inside a panel.
fn empty_note(bar: &BarTokens, panel: &PanelTokens, note: String) -> El {
    el().w_full()
        .h(panel.empty)
        .center()
        .child(text(note).font(panel.empty_text).color(bar.text_secondary))
}

/// The overflow panel: the apps that did not fit the middle island.
///
/// The height planner clamps to `room`; the body keeps its current rows until a
/// later slice reflows them.
fn overflow_panel(
    state: &BarState,
    bar: &BarTokens,
    island: &IslandTokens,
    strip: &Strip,
    frame: &IslandFrame,
    panel: &PanelTokens,
    _room: PanelRoom,
) -> El {
    let flat = panel.rim <= 0.0;
    let capacity = app_capacity(strip, island, frame.middle.width);
    let (_, overflow) = split_order(state.apps.ordered(), capacity);
    let (visible, more) = overflow_plan(overflow.len(), panel);
    let mut list =
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(if flat { 0.0 } else { tokens::BAR_PANEL_GAP });
    if overflow.is_empty() {
        list = if flat {
            list.child(empty_note(
                bar,
                panel,
                String::from("Every app is already on the dock"),
            ))
        } else {
            list.child(
                text(String::from("Every app is already on the dock"))
                    .font(tokens::BAR_PANEL_BODY_TEXT)
                    .color(bar.text_secondary),
            )
        };
    }
    for index in overflow.into_iter().take(visible) {
        if let Some(app) = entry(state, index) {
            list = list.child(panel_app_row(state, bar, panel, index, app, "overflow-app"));
        }
    }
    if more > 0 {
        list = list.child(
            row().w_full().h(panel.footer).items_center().child(
                text(format!("{more} more apps"))
                    .font(panel.meta_text)
                    .color(bar.text_secondary),
            ),
        );
    }
    col()
        .w_full()
        .h_full()
        .gap(panel.gap)
        .child(panel_header(bar, panel, "More apps", None))
        .child(list)
}

/// The visible honest notice above the bar.
///
/// A mode or restore failure must be readable, not hidden in a tooltip. The
/// banner names the reason and sits above the body without becoming a target.
pub(crate) fn notice_banner(bar: &BarTokens, notice: &str) -> El {
    row()
        .key("bar-notice")
        .mb(tokens::BAR_OVERFLOW_GAP)
        .radius(tokens::BAR_OVERFLOW_RADIUS)
        .fill(menu_fill(bar))
        .border(tokens::BAR_GLASS_RIM_WIDTH, bar.rim)
        .padding(tokens::BAR_NESTED_PADDING)
        .role("alert")
        .label(notice.to_owned())
        .child(
            text(notice.to_owned())
                .font(bar.label_text)
                .color(bar.text_secondary),
        )
}
