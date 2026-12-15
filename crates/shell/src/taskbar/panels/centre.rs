//! Notification and calendar centre panel bodies.
//!
//! The centre bodies read only the panel tokens: notification height, row
//! anatomy and calendar cells are all values in the theme.

use openotch_platform::notifications::{NotificationAccess, NotificationItem};
use openotch_ui::rune::{El, col, el, icon, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens};
use openotch_ui::{icons_ios, icons_material, tokens};

use super::super::BarState;
use super::{PanelRoom, empty_note, panel_header};

/// The content-driven notification height for one panel value.
///
/// The list shows one to four rows; the footer is always present. iOS keeps
/// its measured floor, ceiling and one extra gap of breathing room. Material
/// stops at four 64 pt rows and the 420 pt cap.
pub(super) fn notifications_height(state: &BarState, panel: &PanelTokens, room: PanelRoom) -> f32 {
    let allowed = state.tray.notifications.access == NotificationAccess::Allowed;
    let count = if allowed {
        state.tray.notifications.items.len().clamp(1, 4)
    } else {
        1
    };
    let height = panel.padding * 2.0
        + panel.header
        + panel.gap * 2.0
        + count as f32 * panel.notification_row
        + count.saturating_sub(1) as f32 * panel.notification_gap
        + panel.footer
        + panel.notification_slack;
    height
        .clamp(panel.notification_min_height, panel.notification_max_height)
        .min(room.height)
}

/// The bell's notification panel.
///
/// The height planner clamps to `room`; the body keeps its fixed rows until a
/// later slice reflows the list into the room.
pub(super) fn notifications_panel(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    _room: PanelRoom,
) -> El {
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
        .gap(panel.notification_gap);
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
    if panel.notification_meta_line {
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
        .h(panel.notification_row)
        .key(format!("notification-{}", item.id))
        .radius(panel.row_radius)
        .px(panel.notification_row_padding)
        .gap(panel.gap)
        .items_center()
        .role("article")
        .label(format!("{}: {}", item.app_name, item.title));
    if panel.notification_icon_plate {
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
    } else {
        row = row.child(
            el().size(tokens::M3E_ICON, tokens::M3E_ICON)
                .center()
                .child(icon(&icons_material::BELL, tokens::M3E_ICON).color(bar.text_secondary)),
        );
    }
    row = row.child(labels);
    if !panel.notification_meta_line {
        row = row.child(text(time).font(panel.meta_text).color(bar.text_secondary));
    }
    row
}

/// The panel's "Clear all" footer.
fn clear_all_footer(bar: &BarTokens, panel: &PanelTokens, enabled: bool) -> El {
    let mut footer = row()
        .w_full()
        .h(panel.footer)
        .items_center()
        .justify_end()
        .child(el().grow(1.0));
    if !enabled {
        return footer;
    }
    let mut clear = el()
        .h(panel.clear_height)
        .px(tokens::BAR_PANEL_PADDING)
        .radius(panel.clear_radius)
        .fill(panel.clear_fill)
        .center()
        .hit()
        .role("button")
        .label_static("Clear all notifications")
        .focusable(true)
        .hover(panel.state_hover)
        .press_scale(tokens::PRESS_SCALE);
    if panel.clear_motion {
        clear = clear
            .hover_motion(bar.hover_motion, bar.hover_motion)
            .press_motion(bar.press_motion, bar.press_motion);
    }
    footer = footer.child(
        clear
            .on_press(clear_notifications)
            .key("notifications-clear")
            .child(
                text(String::from("Clear all"))
                    .font(panel.clear_text)
                    .color(panel.clear_ink),
            ),
    );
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
pub(super) fn calendar_panel(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    _room: PanelRoom,
) -> El {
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
    let week_height = panel.calendar.week_row;
    let day_height = panel.calendar.today_row;
    let mut week = row().w_full().gap(panel.calendar.week_gap);
    for weekday in weekdays {
        let active = weekday == today;
        let fill = if active {
            panel.calendar.active_fill
        } else {
            tokens::TRANSPARENT
        };
        let ink = if active {
            panel.calendar.active_ink.unwrap_or(bar.accent)
        } else {
            bar.text_secondary
        };
        week = week.child(
            el().grow(1.0)
                .h(week_height)
                .key(format!("calendar-{weekday}"))
                .radius(panel.calendar.week_radius)
                .fill(fill)
                .center()
                .child(
                    text(weekday[..3].to_owned())
                        .font(panel.meta_text)
                        .color(ink),
                ),
        );
    }
    let day_text = panel.calendar.day_text;
    let mut today_row = row()
        .w_full()
        .h(day_height)
        .radius(tokens::BAR_PANEL_PADDING)
        .fill(panel.calendar.today_fill)
        .px(panel.calendar.today_padding)
        .gap(panel.calendar.today_padding)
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
