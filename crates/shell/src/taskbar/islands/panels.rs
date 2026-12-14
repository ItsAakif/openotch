//! The shared flyout panels, preview card, jump menu and bar context menu.
//!
//! Every island flyout is placed and sized here: the panel shell with its
//! theme surface, the Start, Search and other panel bodies, the window preview,
//! the app jump menu and the bar's right-click menu. The panel tokens choose
//! the chrome, so the caller never matches on a theme and the panel bodies
//! only read the sizes and type they draw with.

use openotch_platform::notifications::NotificationAccess;
use openotch_platform::taskbar::{AppEntry, AppId, AppsCommand};
use openotch_ui::rune::{Align, El, col, el, icon, row, text};
use openotch_ui::theme::{BarTokens, IslandTokens, PanelTokens};
use openotch_ui::{icons, icons_ios, tokens};

use super::super::flyout::{FlyoutKind, FlyoutState};
use super::super::geometry::{IslandFrame, Rect, Size};
use super::super::view::{activate, app_label, entry, menu_fill, request_shell, shell_key};
use super::super::{BarState, ShellAction};
use super::{
    IslandPlate, Strip, app_capacity, middle_peak_artwork_top, middle_peak_center,
    middle_slot_pointer, middle_strip_origin, split_order,
};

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
    let (width, height) = panel_size(state, island, strip, kind, frame, &panel);
    // Keep every panel a margin inside the display so its rim is never cut by
    // the screenshot or the overlay edge.
    let inset = tokens::BAR_ISLAND_MARGIN;
    let safe_display = Rect::new(
        display.x + inset,
        display.y,
        (display.width - inset * 2.0).max(1.0),
        display.height,
    );
    // A panel never covers the island it opens from: the design height is
    // clamped to the room above the anchor on short displays.
    let room = (anchor.y - tokens::BAR_PANEL_ANCHOR_GAP - safe_display.y).max(1.0);
    let size = Size {
        width: width.min(safe_display.width),
        height: height.min(room),
    };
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
        FlyoutKind::Start => super::super::start::start_panel(state, bar),
        FlyoutKind::Spotlight => super::super::search::search_panel(state, bar),
        FlyoutKind::QuickSettings => {
            super::super::control_centre::control_centre(state, bar, size.width)
        }
        FlyoutKind::Notifications => notifications_panel(state, bar),
        FlyoutKind::Calendar => calendar_panel(state, bar),
        FlyoutKind::Overflow => overflow_panel(state, bar, island, strip, frame),
        FlyoutKind::Clipboard => return None,
    };
    Some(panel_shell(&panel, bar, placed, kind, body))
}

/// The measured panel size for one flyout.
fn panel_size(
    state: &BarState,
    island: &IslandTokens,
    strip: &Strip,
    kind: FlyoutKind,
    frame: &IslandFrame,
    panel: &PanelTokens,
) -> (f32, f32) {
    match kind {
        FlyoutKind::Start => (
            panel.start_width,
            super::super::start::panel_height(state, panel),
        ),
        FlyoutKind::Clipboard => (tokens::BAR_PANEL_WIDTH, tokens::BAR_PANEL_HEIGHT),
        FlyoutKind::QuickSettings => (panel.control_width, panel.control_height),
        FlyoutKind::Spotlight => {
            let count = state.apps.search(state.search_text.trim()).len();
            let rows = if count == 0 {
                panel.empty
            } else {
                count as f32 * panel.search_row
                    + count.saturating_sub(1) as f32 * tokens::BAR_LABEL_GAP
            };
            let height = panel.padding * 2.0 + panel.header + panel.gap * 2.0 + panel.field + rows;
            (
                panel.search_width,
                height.clamp(panel.search_min_height, panel.search_height),
            )
        }
        FlyoutKind::Notifications => {
            let count = if state.tray.notifications.access == NotificationAccess::Allowed {
                state.tray.notifications.items.len().clamp(1, 4)
            } else {
                1
            };
            let height = tokens::BAR_PANEL_PADDING * 2.0
                + tokens::BAR_PANEL_HEADER_HEIGHT
                + tokens::BAR_PANEL_GAP * 2.0
                + count as f32 * tokens::BAR_PANEL_NOTIFICATION_ROW
                + count.saturating_sub(1) as f32 * tokens::BAR_LABEL_GAP
                + tokens::BAR_PANEL_FOOTER_HEIGHT
                + tokens::BAR_PANEL_GAP;
            (
                panel.notifications_width,
                height.clamp(
                    tokens::BAR_PANEL_NOTIFICATIONS_MIN_HEIGHT,
                    tokens::BAR_PANEL_NOTIFICATIONS_MAX_HEIGHT,
                ),
            )
        }
        FlyoutKind::Calendar => (panel.calendar_width, panel.calendar_height),
        FlyoutKind::Overflow => {
            let capacity = app_capacity(strip, island, frame.middle.width);
            let (_, overflow) = split_order(state.apps.ordered(), capacity);
            let (visible, more) = overflow_plan(overflow.len());
            let pitch = tokens::BAR_PANEL_ROW_HEIGHT + tokens::BAR_PANEL_GAP;
            let mut height = overflow_chrome() + visible as f32 * pitch
                - if visible > 0 {
                    tokens::BAR_PANEL_GAP
                } else {
                    0.0
                };
            if more > 0 {
                height += tokens::BAR_PANEL_FOOTER_HEIGHT + tokens::BAR_LABEL_GAP;
            }
            (
                panel.overflow_width,
                height.min(tokens::BAR_PANEL_OVERFLOW_MAX_HEIGHT),
            )
        }
    }
}

/// The overflow roster's header, padding and bottom breathing room.
fn overflow_chrome() -> f32 {
    tokens::BAR_PANEL_PADDING * 2.0
        + tokens::BAR_PANEL_HEADER_HEIGHT
        + tokens::BAR_PANEL_GAP
        + tokens::BAR_PANEL_OVERFLOW_BOTTOM
}

/// How many whole overflow rows fit, and how many the footer reports.
fn overflow_plan(count: usize) -> (usize, usize) {
    let pitch = tokens::BAR_PANEL_ROW_HEIGHT + tokens::BAR_PANEL_GAP;
    let room = (tokens::BAR_PANEL_OVERFLOW_MAX_HEIGHT - overflow_chrome()).max(pitch);
    let all = (room / pitch).floor().max(1.0) as usize;
    if count <= all {
        return (count, 0);
    }
    let footer = tokens::BAR_PANEL_FOOTER_HEIGHT + tokens::BAR_LABEL_GAP;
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
    index: usize,
    app: &AppEntry,
    key_prefix: &'static str,
) -> El {
    let hwnd = app.windows.first().map_or(0, |window| window.hwnd);
    let id = app.id.clone();
    let detail = match app.windows.len() {
        0 => String::from("Not running"),
        1 => app.windows[0].title.clone(),
        count => format!("{count} windows"),
    };
    let mut detail_column = col().grow(1.0).gap(tokens::BAR_LABEL_GAP).child(
        text(app.name.clone())
            .font(bar.label_text)
            .color(bar.text)
            .truncate(),
    );
    detail_column = detail_column.child(
        text(detail)
            .font(tokens::BAR_DATE_TEXT)
            .color(bar.text_secondary)
            .truncate(),
    );
    row()
        .w_full()
        .h(tokens::BAR_PANEL_ROW_HEIGHT)
        .key(format!("{key_prefix}-{index}"))
        .radius(tokens::BAR_ISLAND_TILE_RADIUS)
        .px(tokens::BAR_PANEL_PADDING)
        .gap(tokens::BAR_PANEL_GAP)
        .items_center()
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
        .child(super::super::view::program_icon_sized(
            state,
            index,
            app,
            bar,
            tokens::BAR_PANEL_ICON,
        ))
        .child(detail_column)
}

/// The bell's notification panel.
fn notifications_panel(state: &BarState, bar: &BarTokens) -> El {
    let tray = &state.tray;
    let allowed = tray.notifications.access == NotificationAccess::Allowed;
    let count = if allowed {
        tray.notifications.items.len()
    } else {
        0
    };
    let mut list = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::BAR_LABEL_GAP);
    if !allowed {
        list = list.child(empty_note(
            bar,
            tray.notifications
                .reason
                .clone()
                .unwrap_or_else(|| tray.notifications_label()),
        ));
    } else if count == 0 {
        list = list.child(empty_note(bar, String::from("No notifications")));
    } else {
        for item in tray.notifications.items.iter().take(4) {
            list = list.child(notification_row(bar, item));
        }
    }
    col()
        .w_full()
        .h_full()
        .gap(tokens::BAR_PANEL_GAP)
        .child(panel_header(
            bar,
            "Notifications",
            Some(tray.notifications_label()),
        ))
        .child(list)
        .child(clear_all_footer(bar, count > 0))
}

/// One notification: a 30 pt app mark, title, body and time.
fn notification_row(
    bar: &BarTokens,
    item: &openotch_platform::notifications::NotificationItem,
) -> El {
    let time = openotch_platform::clock::format_hm_ampm(item.clock_hour, item.clock_minute);
    let body = if item.detail.trim().is_empty() {
        item.app_name.clone()
    } else {
        item.detail.clone()
    };
    row()
        .w_full()
        .h(tokens::BAR_PANEL_NOTIFICATION_ROW)
        .key(format!("notification-{}", item.id))
        .radius(tokens::BAR_ISLAND_TILE_RADIUS)
        .px(tokens::BAR_PANEL_GAP)
        .gap(tokens::BAR_ISLAND_GAP + tokens::BAR_LABEL_GAP)
        .items_center()
        .role("article")
        .label(format!("{}: {}", item.app_name, item.title))
        .child(
            el().size(
                tokens::BAR_PANEL_NOTIFICATION_ICON,
                tokens::BAR_PANEL_NOTIFICATION_ICON,
            )
            .radius(tokens::BAR_PANEL_NOTIFICATION_RADIUS)
            .fill(bar.segment)
            .center()
            .child(icon(&icons_ios::BELL_ICON, tokens::BAR_JUMP_GLYPH).color(bar.text_secondary)),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(tokens::BAR_LABEL_GAP)
                .child(
                    text(item.title.clone())
                        .font(tokens::BAR_PANEL_TITLE_TEXT)
                        .color(bar.text)
                        .truncate(),
                )
                .child(
                    text(body)
                        .font(tokens::BAR_PANEL_BODY_TEXT)
                        .color(bar.text_secondary)
                        .truncate(),
                ),
        )
        .child(
            text(time)
                .font(tokens::BAR_PANEL_META_TEXT)
                .color(bar.text_secondary),
        )
}

/// The panel's "Clear all" footer.
fn clear_all_footer(bar: &BarTokens, enabled: bool) -> El {
    let mut footer = row()
        .w_full()
        .h(tokens::BAR_PANEL_FOOTER_HEIGHT)
        .items_center()
        .justify_end()
        .child(el().grow(1.0));
    if enabled {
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
                .on_press(|s: &mut BarState| {
                    // The port exposes no dismiss command, so the local
                    // snapshot is cleared for this showing and the next
                    // refresh repopulates anything Windows still lists.
                    s.tray.notifications.items.clear();
                })
                .child(
                    text(String::from("Clear all"))
                        .font(tokens::BAR_PANEL_TITLE_TEXT)
                        .color(bar.text),
                ),
        );
    }
    footer
}

/// The clock's calendar panel.
fn calendar_panel(state: &BarState, bar: &BarTokens) -> El {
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
    let mut week = row().w_full().gap(tokens::BAR_LABEL_GAP);
    for weekday in weekdays {
        let active = weekday == today;
        week = week.child(
            el().grow(1.0)
                .h(tokens::BAR_PANEL_WEEK_HEIGHT)
                .key(format!("calendar-{weekday}"))
                .radius(tokens::BAR_ISLAND_TILE_RADIUS)
                .fill(if active {
                    bar.hover
                } else {
                    tokens::TRANSPARENT
                })
                .center()
                .child(
                    text(weekday[..3].to_owned())
                        .font(tokens::BAR_PANEL_META_TEXT)
                        .color(if active {
                            bar.accent
                        } else {
                            bar.text_secondary
                        }),
                ),
        );
    }
    col()
        .w_full()
        .h_full()
        .gap(tokens::BAR_PANEL_GAP)
        .child(panel_header(
            bar,
            "Calendar",
            Some(state.date_label.clone()),
        ))
        .child(week)
        .child(
            row()
                .w_full()
                .h(tokens::BAR_PANEL_TODAY_HEIGHT)
                .radius(tokens::BAR_PANEL_PADDING)
                .fill(bar.segment)
                .px(tokens::BAR_PANEL_GAP + tokens::BAR_LABEL_GAP)
                .gap(tokens::BAR_PANEL_GAP + tokens::BAR_LABEL_GAP)
                .items_center()
                .key("calendar-today")
                .child(text(day).font(tokens::BAR_PANEL_DAY_TEXT).color(bar.text))
                .child(
                    col()
                        .grow(1.0)
                        .gap(tokens::BAR_LABEL_GAP)
                        .child(
                            text(today.clone())
                                .font(tokens::BAR_PANEL_TITLE_TEXT)
                                .color(bar.text)
                                .truncate(),
                        )
                        .child(
                            text(month)
                                .font(tokens::BAR_PANEL_META_TEXT)
                                .color(bar.text_secondary)
                                .truncate(),
                        ),
                ),
        )
        .child(empty_note(bar, String::from("No events today")))
}

/// A panel header with an optional right-aligned meta line.
pub(crate) fn panel_header(bar: &BarTokens, title: &str, meta: Option<String>) -> El {
    let mut header = row()
        .w_full()
        .h(tokens::BAR_PANEL_HEADER_HEIGHT)
        .items_center()
        .gap(tokens::BAR_PANEL_GAP)
        .child(
            text(title.to_owned())
                .font(tokens::BAR_PANEL_HEADER_TEXT)
                .color(bar.text),
        );
    if let Some(meta) = meta {
        header = header.child(
            text(meta)
                .font(tokens::BAR_PANEL_META_TEXT)
                .color(bar.text_secondary)
                .grow(1.0)
                .align(Align::End)
                .truncate(),
        );
    }
    header
}

/// A centred empty or error line inside a panel.
fn empty_note(bar: &BarTokens, note: String) -> El {
    el().w_full()
        .h(tokens::BAR_PANEL_EMPTY_HEIGHT)
        .center()
        .child(
            text(note)
                .font(tokens::BAR_PANEL_BODY_TEXT)
                .color(bar.text_secondary),
        )
}

/// The overflow panel: the apps that did not fit the middle island.
fn overflow_panel(
    state: &BarState,
    bar: &BarTokens,
    island: &IslandTokens,
    strip: &Strip,
    frame: &IslandFrame,
) -> El {
    let capacity = app_capacity(strip, island, frame.middle.width);
    let (_, overflow) = split_order(state.apps.ordered(), capacity);
    let (visible, more) = overflow_plan(overflow.len());
    let mut list = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::BAR_PANEL_GAP);
    if overflow.is_empty() {
        list = list.child(
            text(String::from("Every app is already on the dock"))
                .font(tokens::BAR_PANEL_BODY_TEXT)
                .color(bar.text_secondary),
        );
    }
    for index in overflow.into_iter().take(visible) {
        if let Some(app) = entry(state, index) {
            list = list.child(panel_app_row(state, bar, index, app, "overflow-app"));
        }
    }
    if more > 0 {
        list = list.child(
            row()
                .w_full()
                .h(tokens::BAR_PANEL_FOOTER_HEIGHT)
                .items_center()
                .child(
                    text(format!("{more} more apps"))
                        .font(tokens::BAR_PANEL_META_TEXT)
                        .color(bar.text_secondary),
                ),
        );
    }
    col()
        .w_full()
        .h_full()
        .gap(tokens::BAR_PANEL_GAP)
        .child(panel_header(bar, "More apps", None))
        .child(list)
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
    let rows = app.windows.len().clamp(1, tokens::BAR_PREVIEW_ROWS);
    let body = rows as f32 * tokens::BAR_PREVIEW_ROW_HEIGHT
        + rows.saturating_sub(1) as f32 * tokens::BAR_LABEL_GAP;
    let height = tokens::BAR_PANEL_PADDING * 2.0
        + tokens::BAR_PANEL_HEADER_HEIGHT
        + tokens::BAR_PANEL_GAP
        + body;
    let width = tokens::BAR_PREVIEW_WIDTH;
    // Anchor on the hovered tile's painted centre, not the display centre.
    let capacity = app_capacity(strip, island, middle.width);
    let (visible, _) = split_order(state.apps.ordered(), capacity);
    let slot = visible.iter().position(|&candidate| candidate == index);
    let centre = middle_peak_center(state, island, strip, middle).unwrap_or_else(|| {
        slot.map_or(middle.center_x(), |slot| {
            middle_strip_origin(strip, middle, visible.len(), capacity)
                + middle_slot_pointer(state, slot, visible.len())
        })
    });
    let x = (centre - width / 2.0).clamp(0.0, (state.bar_width.max(width) - width).max(0.0));
    // The label sits 8 pt above the magnified artwork; the preview stacks 8 pt
    // above the label so the caret lands on the label centre with no overlap.
    let label_y = middle_peak_artwork_top(strip, middle)
        - tokens::BAR_PANEL_ANCHOR_GAP
        - tokens::BAR_DOCK_LABEL_HEIGHT;
    let y = (label_y - tokens::BAR_PANEL_ANCHOR_GAP - height).max(0.0);
    let mut rows_column = col().w_full().gap(tokens::BAR_LABEL_GAP);
    if app.windows.is_empty() {
        rows_column = rows_column.child(
            text(String::from("No open windows"))
                .font(tokens::BAR_PANEL_BODY_TEXT)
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
                    .h(tokens::BAR_PREVIEW_ROW_HEIGHT)
                    .px(tokens::BAR_PANEL_PADDING)
                    .gap(tokens::BAR_PANEL_GAP)
                    .items_center()
                    .radius(tokens::BAR_ISLAND_TILE_RADIUS)
                    .fill(bar.segment)
                    .child(
                        text(title)
                            .font(tokens::BAR_PANEL_BODY_TEXT)
                            .color(bar.text)
                            .truncate()
                            .grow(1.0),
                    )
                    .child(
                        el().size(tokens::BAR_JUMP_GLYPH, tokens::BAR_JUMP_GLYPH)
                            .key(format!("preview-close-{hwnd}"))
                            .radius(tokens::BAR_ISLAND_TILE_RADIUS)
                            .center()
                            .hit()
                            .role("button")
                            .label_static("Close window")
                            .help("Close window")
                            .focusable(true)
                            .hover(bar.hover)
                            .press_scale(tokens::PRESS_SCALE)
                            .on_press(move |s: &mut BarState| {
                                close_window(s, app_id.clone(), hwnd);
                            })
                            .child(
                                icon(&icons_ios::PLUS_ICON, tokens::BAR_JUMP_GLYPH)
                                    .color(bar.text_secondary)
                                    .rotate(std::f32::consts::FRAC_PI_4),
                            ),
                    ),
            );
        }
    }
    let radius = tokens::BAR_PANEL_RADIUS;
    let inner = (radius - tokens::BAR_ISLAND_RIM_WIDTH).max(0.0);
    let body = col()
        .absolute(0.0, 0.0)
        .w(width)
        .h(height)
        .radius(radius)
        .fill(tokens::BAR_PANEL_RIM_FILL)
        .box_shadow(bar.shadow)
        .padding(tokens::BAR_ISLAND_RIM_WIDTH)
        .hit()
        .child(
            col()
                .w_full()
                .h_full()
                .radius(inner)
                .fill(menu_fill(bar))
                .clip_rounded(inner)
                .padding(tokens::BAR_PANEL_PADDING)
                .gap(tokens::BAR_PANEL_GAP)
                .child(
                    text(app.name.clone())
                        .font(tokens::BAR_PREVIEW_TITLE_TEXT)
                        .color(bar.text)
                        .truncate(),
                )
                .child(rows_column),
        );
    let caret_size = tokens::BAR_PREVIEW_CARET;
    let caret = el()
        .absolute((width - caret_size) / 2.0, height - caret_size * 0.6)
        .size(caret_size, caret_size)
        .radius(tokens::BAR_CONTROL_TRACK_HEIGHT / 2.0)
        .fill(menu_fill(bar))
        .rotate(std::f32::consts::FRAC_PI_4);
    Some(
        el().absolute(x, y)
            .w(width)
            .h(height)
            .key("island-preview")
            .child(body)
            .child(caret),
    )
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
    let menu = state.menu.as_ref()?;
    let app_id = menu.app.as_ref()?;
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
    let width = tokens::BAR_JUMP_WIDTH;
    let padding = tokens::BAR_ISLAND_GAP + tokens::BAR_LABEL_GAP;
    let radius = tokens::BAR_PANEL_RADIUS;
    let inner = (radius - tokens::BAR_ISLAND_RIM_WIDTH).max(0.0);
    let height = padding * 2.0
        + tokens::BAR_JUMP_HEADER_HEIGHT
        + tokens::BAR_ISLAND_SEPARATOR_WIDTH * 3.0
        + tokens::BAR_JUMP_ROW_HEIGHT * 3.0;
    let x = (menu.x - width / 2.0).clamp(0.0, (state.bar_width.max(width) - width).max(0.0));
    let y = (middle.y - tokens::BAR_PANEL_ANCHOR_GAP - height).max(0.0);
    let open_id = id.clone();
    let close_id = id.clone();
    let pin_id = id;
    let menu_column = col()
        .absolute(x, y)
        .w(width)
        .radius(radius)
        .fill(tokens::BAR_PANEL_RIM_FILL)
        .box_shadow(bar.shadow)
        .padding(tokens::BAR_ISLAND_RIM_WIDTH)
        .key("island-jump-menu")
        .hit()
        .child(
            col()
                .w_full()
                .h_full()
                .radius(inner)
                .fill(menu_fill(bar))
                .clip_rounded(inner)
                .padding(padding)
                .gap(0.0)
                .child(
                    row()
                        .w_full()
                        .h(tokens::BAR_JUMP_HEADER_HEIGHT)
                        .gap(tokens::BAR_PANEL_GAP)
                        .items_center()
                        .child(super::super::view::program_icon_sized(
                            state,
                            index,
                            app,
                            bar,
                            tokens::BAR_PANEL_ICON,
                        ))
                        .child(
                            text(app.name.clone())
                                .font(tokens::BAR_PANEL_TITLE_TEXT)
                                .color(bar.text)
                                .truncate()
                                .grow(1.0),
                        ),
                )
                .child(menu_separator(bar))
                .child(action_row(
                    bar,
                    "jump-open",
                    icon(&icons_ios::TASK_VIEW_ICON, tokens::BAR_JUMP_GLYPH).color(bar.text),
                    "Open",
                    false,
                    move |s: &mut BarState| {
                        activate(s, open_id.clone(), hwnd);
                    },
                ))
                .child(menu_separator(bar))
                .child(action_row(
                    bar,
                    "jump-pin",
                    icon(&icons::PIN, tokens::BAR_JUMP_GLYPH).color(if pinned {
                        bar.accent
                    } else {
                        bar.text
                    }),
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
                ))
                .child(menu_separator(bar))
                .child(action_row(
                    bar,
                    "jump-close",
                    icon(&icons_ios::PLUS_ICON, tokens::BAR_JUMP_GLYPH)
                        .color(bar.text)
                        .rotate(std::f32::consts::FRAC_PI_4),
                    "Close",
                    false,
                    move |s: &mut BarState| {
                        close_app(s, close_id.clone(), hwnd);
                    },
                )),
        );
    Some(menu_column)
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
                .fill(bar.rim),
        )
}

/// One popover action row.
fn action_row(
    bar: &BarTokens,
    key: &'static str,
    glyph: El,
    label: &'static str,
    active: bool,
    action: impl Fn(&mut BarState) + 'static,
) -> El {
    row()
        .w_full()
        .h(tokens::BAR_JUMP_ROW_HEIGHT)
        .key(key)
        .radius(tokens::BAR_ISLAND_TILE_RADIUS)
        .px(tokens::BAR_PANEL_GAP)
        .gap(tokens::BAR_PANEL_GAP)
        .items_center()
        .hit()
        .role("button")
        .label_static(label)
        .focusable(true)
        .hover(bar.hover)
        .press_scale(tokens::PRESS_SCALE)
        .on_press(move |s: &mut BarState| action(s))
        .child(glyph)
        .child(
            text(String::from(label))
                .font(tokens::BAR_MENU_TEXT)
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
    let menu = state.menu.as_ref()?;
    let width = tokens::BAR_MENU_WIDTH;
    let height = tokens::BAR_MENU_ITEM_HEIGHT * 2.0
        + tokens::BAR_MENU_ITEM_GAP
        + tokens::BAR_MENU_PADDING * 2.0;
    let x = (menu.x - width / 2.0).clamp(0.0, (state.bar_width - width).max(0.0));
    let y = (menu.y - height - tokens::BAR_MENU_GAP).max(0.0);
    Some(
        col()
            .absolute(x, y)
            .w(width)
            .radius(tokens::BAR_MENU_RADIUS)
            .fill(menu_fill(bar))
            .border(tokens::BAR_GLASS_RIM_WIDTH, bar.rim)
            .box_shadow(bar.shadow)
            .padding(tokens::BAR_MENU_PADDING)
            .gap(tokens::BAR_MENU_ITEM_GAP)
            .child(menu_item(bar, "Task Manager", ShellAction::TaskManager))
            .child(menu_item(
                bar,
                "Taskbar settings",
                ShellAction::TaskbarSettings,
            )),
    )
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

/// One themed context-menu row.
fn menu_item(bar: &BarTokens, title: &'static str, action: ShellAction) -> El {
    row()
        .h(tokens::BAR_MENU_ITEM_HEIGHT)
        .w_full()
        .radius(tokens::CONTROL_RADIUS)
        .items_center()
        .px(tokens::BAR_MENU_PADDING * 2.0)
        .key(shell_key(&action))
        .hit()
        .role("button")
        .label_static(title)
        .focusable(true)
        .hover(bar.hover)
        .press_scale(tokens::PRESS_SCALE)
        .on_press(move |s: &mut BarState| request_shell(s, action.clone()))
        .child(text(title).font(tokens::BAR_MENU_TEXT).color(bar.text))
}
