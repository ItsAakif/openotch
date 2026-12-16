//! The combined centre's notification list, empty/denied lines and Clear all.

use openotch_platform::notifications::{NotificationAccess, NotificationItem};
use openotch_ui::rune::{Align, El, col, el, icon, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens};
use openotch_ui::{icons, tokens};

use super::super::BarState;
use super::super::panels::panel_header_styled;
use super::close_on_escape;

/// Whether the Clear-all footer is shown: allowed, non-empty and a command exists.
pub(super) fn clear_visible(state: &BarState) -> bool {
    let notifications = &state.tray.notifications;
    notifications.access == NotificationAccess::Allowed
        && !notifications.items.is_empty()
        && state.tray.notifications_tx.is_some()
}

/// The notification list height: one empty line or all rows with their gaps.
pub(super) fn notifications_height(state: &BarState, panel: &PanelTokens) -> f32 {
    let notifications = &state.tray.notifications;
    if notifications.access != NotificationAccess::Allowed || notifications.items.is_empty() {
        return panel.empty;
    }
    let count = notifications.items.len() as f32;
    count * panel.notification_row + (count - 1.0).max(0.0) * panel.notification_gap
}

/// The notifications title line and either rows, the empty line or the reason.
pub(super) fn notifications_section(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let tray = &state.tray;
    let notifications = &tray.notifications;
    let mut list = col()
        .w_full()
        .key("centre-notification-list")
        .focusable(true)
        .role("list")
        .label(tray.notifications_label())
        .gap(panel.notification_gap)
        .on_key(close_on_escape)
        .on_focus_change(
            |_: &mut BarState, focused, tx: &mut openotch_ui::rune::Tx| {
                if focused {
                    tx.scroll_into_view("centre-notification-list");
                }
            },
        );
    if notifications.access != NotificationAccess::Allowed {
        let note = notifications
            .reason
            .clone()
            .unwrap_or_else(|| tray.notifications_label());
        list = list.child(notice_row(bar, panel, note));
    } else if notifications.items.is_empty() {
        list = list.child(notice_row(bar, panel, String::from("No notifications")));
    } else {
        for item in &notifications.items {
            list = list.child(notification_row(bar, panel, item));
        }
    }
    col()
        .w_full()
        .key("centre-notifications")
        .gap(panel.notification_section_gap)
        .child(panel_header_styled(
            bar,
            panel.notification_header,
            panel.gap,
            panel.notifications_title,
            panel.notification_header_text,
            panel.meta_text,
            Some(tray.notifications_label()),
        ))
        .child(list)
}

/// The single honest empty or unavailable line in the notification list.
fn notice_row(bar: &BarTokens, panel: &PanelTokens, note: String) -> El {
    row()
        .w_full()
        .h(panel.empty)
        .px(panel.gap)
        .items_center()
        .child(
            text(note)
                .font(panel.detail_text)
                .color(bar.text_secondary)
                .grow(1.0)
                .min_w(0.0)
                .align(Align::Center)
                .wrap(),
        )
}

/// One notification row: tokenized app mark, title and either a body line
/// with a right-aligned time (iOS, Nothing, Haze) or one app and time meta
/// line under the title (Material).
fn notification_row(bar: &BarTokens, panel: &PanelTokens, item: &NotificationItem) -> El {
    let app = if item.app_name.trim().is_empty() {
        String::from("Notification")
    } else {
        item.app_name.clone()
    };
    let title = if item.title.trim().is_empty() {
        app.clone()
    } else {
        item.title.clone()
    };
    let body = if !item.detail.trim().is_empty() {
        item.detail.clone()
    } else {
        app.clone()
    };
    let time = openotch_platform::clock::format_hm_ampm(item.clock_hour, item.clock_minute);
    let row_label = format!("{app}: {title}");
    let glyph = icon(&icons::BELL, panel.notification_icon_glyph).color(bar.text_secondary);
    let mark = if panel.notification_icon_plate {
        el().size(panel.notification_icon, panel.notification_icon)
            .key(format!("notification-icon-{}", item.id))
            .radius(panel.notification_icon_radius)
            .fill(bar.segment)
            .center()
            .child(glyph)
    } else {
        el().size(panel.notification_icon, panel.notification_icon)
            .key(format!("notification-icon-{}", item.id))
            .center()
            .child(glyph)
    };
    let mut labels = col().grow(1.0).min_w(0.0).gap(tokens::BAR_LABEL_GAP).child(
        text(title)
            .font(panel.notification_title_text)
            .color(bar.text)
            .truncate(),
    );
    if panel.notification_meta_line {
        labels = labels.child(
            text(format!("{app} \u{00b7} {time}"))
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
    let mut row_el = row()
        .w_full()
        .h(panel.notification_row)
        .key(format!("notification-{}", item.id))
        .px(panel.notification_row_padding)
        .gap(panel.gap)
        .items_center()
        .role("article")
        .label(row_label)
        .child(mark)
        .child(labels);
    if !panel.notification_meta_line {
        row_el = row_el.child(
            text(time)
                .key(format!("notification-time-{}", item.id))
                .font(panel.meta_text)
                .color(bar.text_secondary),
        );
    }
    row_el
}

/// The optional Clear-all footer button; only painted while its condition holds.
pub(super) fn clear_all_footer(bar: &BarTokens, panel: &PanelTokens) -> El {
    let mut clear = el()
        .h(panel.clear_height)
        .key("notifications-clear")
        .px(panel.padding)
        .radius(panel.clear_radius)
        .fill(panel.clear_fill)
        .center();
    if panel.clear_width > 0.0 {
        clear = clear.w(panel.clear_width);
    }
    if panel.clear_border > 0.0 {
        clear = clear.border(panel.clear_border, panel.clear_border_color);
    }
    clear = clear
        .hit()
        .role("button")
        .label_static("Clear all notifications")
        .help("Clear all notifications")
        .focusable(true)
        .press_on_return()
        .hover(panel.state_hover)
        .press_scale(tokens::PRESS_SCALE)
        .on_press(|s: &mut BarState| {
            // Forward ClearAll to the notification worker; never mutate the
            // local snapshot so a failed or denied worker reports its truth.
            s.tray.clear_notifications();
        })
        .on_key(close_on_escape)
        .child(
            text(String::from(panel.clear_label))
                .font(panel.clear_text)
                .color(panel.clear_ink),
        );
    if panel.clear_motion {
        clear = clear
            .hover_motion(bar.hover_motion, bar.hover_motion)
            .press_motion(bar.press_motion, bar.press_motion);
    }
    row()
        .w_full()
        .h(panel.clear_height)
        .items_center()
        .justify_end()
        .child(clear)
}
