//! The iOS Notifications tab: the bounded 24-item history and its clock-times
//! toggle.
//!
//! No notification port exists in this build, so the live feed starts empty and
//! the tab says so. The bounded list is still implemented and tested with
//! explicit entries; nothing fabricates a notification to fill the panel.

use openotch_ui::rune::{El, ScrollSpec, col, row, text};
use openotch_ui::{components, icons_ios, icons_material, tokens};

use super::themed_glyph;

use crate::notch::NotchState;

/// The notification history length the tab keeps, matching the settings copy
/// "the last 24 things the island said".
pub const MAX_NOTIFICATIONS: usize = 24;

/// One notification shown by the tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotificationEntry {
    /// The source or heading of the notification.
    pub title: String,
    /// The short body line.
    pub detail: String,
    /// How many minutes ago it arrived.
    pub age_minutes: u32,
    /// The wall-clock label, e.g. `14:32`.
    pub clock: String,
}

impl NotificationEntry {
    /// The right-hand time label: a clock time or an age.
    #[must_use]
    pub fn time_label(&self, clock_times: bool) -> String {
        if clock_times {
            return self.clock.clone();
        }
        if self.age_minutes == 0 {
            String::from("now")
        } else {
            format!("{}m", self.age_minutes)
        }
    }
}

/// The newest-first, bounded notification history.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NotificationFeed {
    entries: Vec<NotificationEntry>,
}

impl NotificationFeed {
    /// Add one notification, dropping the oldest beyond the 24-item limit.
    pub fn push(&mut self, entry: NotificationEntry) {
        self.entries.insert(0, entry);
        self.entries.truncate(MAX_NOTIFICATIONS);
    }

    /// Whether the feed has no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The newest-first entries currently kept.
    #[must_use]
    pub fn entries(&self) -> &[NotificationEntry] {
        &self.entries
    }
}

/// The Notifications tab: the heading with its clock-times switch, then the
/// bounded list or an honest empty state.
pub(super) fn panel(state: &NotchState) -> El {
    col()
        .key("notifications-panel")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::CARD_GAP)
        .child(header(state))
        .child(if state.notifications.is_empty() {
            super::empty_state(
                state,
                themed_glyph(state, &icons_material::BELL, &icons_ios::BELL_ICON),
                tokens::ACCENT_AMBER,
                "No notifications yet",
                "Notification port not built",
            )
        } else {
            notification_list(state)
        })
}

/// The heading row: the title on the left, the clock-times switch on the right.
fn header(state: &NotchState) -> El {
    row()
        .w_full()
        .min_h(tokens::CHIP_LABEL_HEIGHT)
        .items_center()
        .justify_between()
        .child(
            text("Notifications")
                .font(tokens::PANEL_TITLE_TEXT)
                .color(state.palette().outline),
        )
        .child(
            row()
                .gap(tokens::CHIP_LABEL_GAP)
                .items_center()
                .child(
                    text("Clock times")
                        .font(tokens::CAPTION_TEXT)
                        .color(tokens::TEXT_SECONDARY),
                )
                .child(components::switch(
                    "notifications-clock-toggle",
                    "Clock times",
                    state.notifications_clock_times,
                    |state: &mut NotchState, _tx| {
                        state.notifications_clock_times = !state.notifications_clock_times;
                    },
                )),
        )
}

/// The scrollable newest-first list.
fn notification_list(state: &NotchState) -> El {
    let mut list = col()
        .key("notifications-list")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::LIST_ROW_GAP)
        .scroll(ScrollSpec::default());
    for (index, entry) in state.notifications.entries().iter().enumerate() {
        list = list.child(notification_row(
            state,
            index,
            entry,
            state.notifications_clock_times,
        ));
    }
    list
}

/// One notification row: a bell chip, its two text lines and the time label.
fn notification_row(
    state: &NotchState,
    index: usize,
    entry: &NotificationEntry,
    clock_times: bool,
) -> El {
    let palette = state.palette();
    row()
        .key(format!("notification-row-{index}"))
        .w_full()
        .min_h(tokens::LIST_ROW_HEIGHT)
        .px(tokens::CONTROL_PADDING)
        .radius(if palette.no_border {
            tokens::MATERIAL_CHIP_RADIUS
        } else {
            tokens::LIST_ROW_RADIUS
        })
        .fill(palette.hover)
        .items_center()
        .gap(tokens::CARD_GAP)
        .child(components::small_icon_chip(
            themed_glyph(state, &icons_material::BELL, &icons_ios::BELL_ICON),
            tokens::ACCENT_AMBER,
        ))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(
                    text(entry.title.clone())
                        .font(tokens::CARD_TITLE_TEXT)
                        .color(palette.outline)
                        .truncate(),
                )
                .child(
                    text(entry.detail.clone())
                        .font(tokens::CAPTION_TEXT)
                        .color(palette.outline_secondary)
                        .truncate(),
                ),
        )
        .child(
            text(entry.time_label(clock_times))
                .key(format!("notification-time-{index}"))
                .font(tokens::MEDIA_TIME_TEXT)
                .color(palette.outline_faint),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(title: &str, age_minutes: u32) -> NotificationEntry {
        NotificationEntry {
            title: String::from(title),
            detail: String::from("Detail"),
            age_minutes,
            clock: String::from("14:32"),
        }
    }

    #[test]
    fn the_feed_keeps_the_newest_twenty_four() {
        let mut feed = NotificationFeed::default();
        for index in 0..30 {
            feed.push(entry(&format!("item {index}"), index));
        }
        assert_eq!(feed.entries().len(), MAX_NOTIFICATIONS);
        assert_eq!(feed.entries()[0].title, "item 29");
        assert_eq!(feed.entries()[MAX_NOTIFICATIONS - 1].title, "item 6");
    }

    #[test]
    fn the_time_label_switches_between_age_and_clock_time() {
        let item = entry("Build finished", 22);
        assert_eq!(item.time_label(false), "22m");
        assert_eq!(item.time_label(true), "14:32");
        let fresh = entry("Now", 0);
        assert_eq!(fresh.time_label(false), "now");
    }
}
