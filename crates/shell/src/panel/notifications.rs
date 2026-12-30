//! The iOS/Material Notifications tab: the bounded 24-item history, its
//! clock-times toggle and the real Windows listener state.
//!
//! The platform worker owns every WinRT call and sends one snapshot per poll.
//! This module only maps that snapshot into rows and keeps the unread ids; the
//! view never fabricates a notification. Access denied or unspecified renders
//! the exact Windows status as an honest empty state, not fake data.

use std::sync::Arc;

use openotch_platform::clock;
use openotch_platform::notifications::{
    NotificationAccess, NotificationItem, NotificationSnapshot,
};
use openotch_ui::art::{Artwork, ArtworkCache};
use openotch_ui::rune::{El, col, el, row, text};
use openotch_ui::{components, icons_ios, icons_material, ios_tokens, tokens};

use super::themed_glyph;

use crate::notch::NotchState;

/// The notification history length the tab keeps, matching the settings copy
/// "the last 24 things the island said".
pub const MAX_NOTIFICATIONS: usize = 24;

/// How many recently seen ids are remembered so an old toast does not return
/// as unread after it falls out of and back into the visible list.
const MAX_SEEN_IDS: usize = 128;

/// One notification shown by the tab.
#[derive(Clone, Debug)]
pub struct NotificationEntry {
    /// The listener's stable notification id.
    pub id: u32,
    /// The app that raised the toast.
    pub app_name: String,
    /// The one-character app initial drawn when no icon decoded.
    pub initial: String,
    /// The toast title.
    pub title: String,
    /// The toast body, up to two lines in the shared row.
    pub detail: String,
    /// Whole seconds between creation and the snapshot.
    pub age_secs: u64,
    /// The wall-clock label, e.g. `14:32`.
    pub clock: String,
    /// Whether this entry arrived since the tab was last left.
    pub unread: bool,
    /// The uploaded app logo, when the package exposed one.
    pub icon: Option<Artwork>,
    /// Identity of the source logo buffer, so a repeat snapshot uploads nothing.
    pub icon_key: Option<usize>,
}

impl NotificationEntry {
    /// Build an entry with no icon, used by tests and the bounded-feed helper.
    #[must_use]
    pub fn new(
        id: u32,
        app_name: impl Into<String>,
        title: impl Into<String>,
        detail: impl Into<String>,
        age_secs: u64,
        clock: String,
    ) -> Self {
        let app_name = app_name.into();
        let title = title.into();
        Self {
            id,
            initial: initial_for(&app_name, &title),
            app_name,
            title,
            detail: detail.into(),
            age_secs,
            clock,
            unread: true,
            icon: None,
            icon_key: None,
        }
    }

    /// The right-hand time label: a clock time or a relative age.
    #[must_use]
    pub fn time_label(&self, clock_times: bool) -> String {
        if clock_times {
            return self.clock.clone();
        }
        relative_label(self.age_secs)
    }
}

/// A relative age such as "now", "22m", "3h" or "2d".
#[must_use]
pub fn relative_label(age_secs: u64) -> String {
    match age_secs {
        0..=59 => String::from("now"),
        60..=3_599 => format!("{}m", age_secs / 60),
        3_600..=86_399 => format!("{}h", age_secs / 3_600),
        _ => format!("{}d", age_secs / 86_400),
    }
}

/// The first visible character of the app name, falling back to the title.
fn initial_for(app_name: &str, title: &str) -> String {
    app_name
        .chars()
        .find(|character| !character.is_whitespace())
        .or_else(|| title.chars().find(|character| !character.is_whitespace()))
        .map(|character| character.to_uppercase().collect())
        .unwrap_or_else(|| String::from("?"))
}

/// The newest-first, bounded notification history and its listener state.
#[derive(Clone, Debug, Default)]
pub struct NotificationFeed {
    entries: Vec<NotificationEntry>,
    access: NotificationAccess,
    reason: Option<String>,
    seen: Vec<u32>,
}

impl NotificationFeed {
    /// The honest denied state for a headless or blocked render.
    #[must_use]
    pub fn denied(reason: impl Into<String>) -> Self {
        Self {
            access: NotificationAccess::Denied,
            reason: Some(reason.into()),
            ..Self::default()
        }
    }

    /// Add one test-built notification, dropping the oldest beyond the limit.
    pub fn push(&mut self, entry: NotificationEntry) {
        self.entries.insert(0, entry);
        self.entries.truncate(MAX_NOTIFICATIONS);
    }

    /// Apply one platform snapshot and report whether a visible row changed.
    ///
    /// The previous app logo handles are reused when the platform sends the
    /// same shared buffer, so a two-second refresh uploads nothing.
    pub fn apply(&mut self, snapshot: NotificationSnapshot, cache: Option<&ArtworkCache>) -> bool {
        let NotificationSnapshot {
            access,
            items,
            reason,
        } = snapshot;
        let previous: Vec<(u32, Option<usize>, Option<Artwork>)> = self
            .entries
            .iter()
            .map(|entry| (entry.id, entry.icon_key, entry.icon.clone()))
            .collect();
        let mut next = Vec::with_capacity(items.len().min(MAX_NOTIFICATIONS));
        for item in items.into_iter().take(MAX_NOTIFICATIONS) {
            next.push(self.map_item(item, cache, &previous));
        }
        let changed = self.access != access
            || self.reason != reason
            || self.entries.len() != next.len()
            || self
                .entries
                .iter()
                .zip(&next)
                .any(|(old, new)| !same_visible(old, new));
        self.access = access;
        self.reason = reason;
        self.entries = next;
        changed
    }

    /// Map one platform item into a row and resolve its shared icon handle.
    fn map_item(
        &self,
        item: NotificationItem,
        cache: Option<&ArtworkCache>,
        previous: &[(u32, Option<usize>, Option<Artwork>)],
    ) -> NotificationEntry {
        let icon_key = item
            .icon
            .as_ref()
            .map(|icon| Arc::as_ptr(&icon.rgba) as *const u8 as usize);
        let icon = match (&item.icon, icon_key) {
            (Some(source), Some(key)) => previous
                .iter()
                .find(|(id, old_key, _)| *id == item.id && *old_key == Some(key))
                .and_then(|(_, _, artwork)| artwork.clone())
                .or_else(|| {
                    cache.map(|cache| {
                        cache.upload(source.width, source.height, Arc::clone(&source.rgba))
                    })
                }),
            _ => None,
        };
        let unread = !self.seen.contains(&item.id);
        let app_name = if item.app_name.is_empty() {
            String::from("Notification")
        } else {
            item.app_name
        };
        NotificationEntry {
            id: item.id,
            initial: initial_for(&app_name, &item.title),
            app_name,
            title: item.title,
            detail: item.detail,
            age_secs: item.age_secs,
            clock: clock::format_hhmm(item.clock_hour, item.clock_minute),
            unread,
            icon,
            icon_key,
        }
    }

    /// Mark every current row seen, returning whether any badge disappeared.
    pub fn mark_all_seen(&mut self) -> bool {
        if !self.entries.iter().any(|entry| entry.unread) {
            return false;
        }
        let mut changed = false;
        for index in 0..self.entries.len() {
            if self.entries[index].unread {
                self.entries[index].unread = false;
                changed = true;
            }
            let id = self.entries[index].id;
            self.remember_seen(id);
        }
        changed
    }

    /// Remember one id, evicting the oldest when the record is full.
    fn remember_seen(&mut self, id: u32) {
        if self.seen.contains(&id) {
            return;
        }
        self.seen.push(id);
        if self.seen.len() > MAX_SEEN_IDS {
            self.seen.remove(0);
        }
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

    /// The Windows listener status for this feed.
    #[must_use]
    pub fn access(&self) -> NotificationAccess {
        self.access
    }

    /// Why the feed is unavailable, when the platform reported a reason.
    #[must_use]
    pub fn reason(&self) -> Option<&str> {
        self.reason.as_deref()
    }

    /// How many entries arrived since the tab was last left.
    #[must_use]
    pub fn unread_count(&self) -> usize {
        self.entries.iter().filter(|entry| entry.unread).count()
    }
}

/// Whether two rows paint the same title, body, time and unread badge.
fn same_visible(old: &NotificationEntry, new: &NotificationEntry) -> bool {
    old.id == new.id
        && old.app_name == new.app_name
        && old.title == new.title
        && old.detail == new.detail
        && old.clock == new.clock
        && old.unread == new.unread
        && old.age_secs / 60 == new.age_secs / 60
        && old.icon_key == new.icon_key
}

/// The honest unavailable copy for the active feed, if any.
///
/// Unspecified with no reason is the untouched default (headless or before the
/// first snapshot), so the existing "No notifications yet" state stays.
pub(crate) fn unavailable_copy(state: &NotchState) -> Option<(String, String)> {
    state.notifications.reason().map(|reason| {
        (
            String::from("Notifications unavailable"),
            wrap_reason(reason),
        )
    })
}

/// Break a long Windows reason at word boundaries so no hint overflows the
/// panel. Explicit newlines are honoured by both empty-state treatments.
fn wrap_reason(reason: &str) -> String {
    const LINE_CHARS: usize = 52;
    let mut out = String::with_capacity(reason.len() + 2);
    let mut line = 0usize;
    for word in reason.split_whitespace() {
        let width = word.chars().count();
        if line > 0 && line + 1 + width > LINE_CHARS {
            out.push('\n');
            line = 0;
        } else if line > 0 {
            out.push(' ');
            line += 1;
        }
        out.push_str(word);
        line += width;
    }
    out
}

/// The Notifications tab: the heading with its clock-times switch, then the
/// bounded list, an honest denied state or the empty state.
pub(super) fn panel(state: &NotchState) -> El {
    let palette = state.palette();
    let tint =
        ios_tokens::neutral_tint(state.theme, tokens::ACCENT_AMBER, palette.outline_secondary);
    let glyph = themed_glyph(state, &icons_material::BELL, &icons_ios::BELL_ICON);
    let content = if let Some((title, hint)) = unavailable_copy(state) {
        super::empty_state(state, glyph, tint, title, hint)
    } else if state.notifications.is_empty() {
        super::empty_state(
            state,
            glyph,
            tint,
            "No notifications yet",
            "New alerts appear here",
        )
    } else {
        notification_list(state)
    };
    col()
        .key("notifications-panel")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::CARD_GAP)
        .child(header(state))
        .child(content)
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
        .gap(tokens::LIST_ROW_GAP);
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

/// One notification row: the app icon or initial, its two text lines and time.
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
        .min_h(tokens::NOTIFICATION_ROW_HEIGHT)
        .px(tokens::CONTROL_PADDING)
        .radius(if palette.no_border {
            tokens::MATERIAL_CHIP_RADIUS
        } else {
            tokens::LIST_ROW_RADIUS
        })
        .fill(palette.hover)
        .items_center()
        .gap(tokens::CARD_GAP)
        .child(app_badge(state, entry, index))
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
                        .max_lines(2),
                ),
        )
        .child(
            text(entry.time_label(clock_times))
                .key(format!("notification-time-{index}"))
                .font(tokens::MEDIA_TIME_TEXT)
                .color(palette.outline_faint),
        )
}

/// The leading app logo, or the app's initial on the accent tint.
fn app_badge(state: &NotchState, entry: &NotificationEntry, index: usize) -> El {
    let palette = state.palette();
    if let Some(icon) = &entry.icon {
        return el()
            .key(format!("notification-app-{index}"))
            .size(
                tokens::NOTIFICATION_ICON_SIZE,
                tokens::NOTIFICATION_ICON_SIZE,
            )
            .radius(tokens::NOTIFICATION_ICON_RADIUS)
            .clip_rounded(tokens::NOTIFICATION_ICON_RADIUS)
            .child(icon.el().size(
                tokens::NOTIFICATION_ICON_SIZE,
                tokens::NOTIFICATION_ICON_SIZE,
            ));
    }
    el().key(format!("notification-app-{index}"))
        .size(
            tokens::NOTIFICATION_ICON_SIZE,
            tokens::NOTIFICATION_ICON_SIZE,
        )
        .radius(tokens::NOTIFICATION_ICON_RADIUS)
        .fill(ios_tokens::chip_fill(state.theme, tokens::ACCENT_AMBER))
        .center()
        .child(
            text(entry.initial.clone())
                .font(tokens::CAPTION_TEXT)
                .color(ios_tokens::chip_glyph(
                    state.theme,
                    tokens::ACCENT_AMBER,
                    palette.outline_secondary,
                )),
        )
        .hover(palette.hover)
}

#[cfg(test)]
mod tests {
    use super::*;
    use openotch_platform::notifications::{NotificationAccess, NotificationSnapshot};
    use openotch_ui::theme::Theme;

    fn entry(title: &str, age_secs: u64) -> NotificationEntry {
        NotificationEntry::new(1, "Build", title, "Detail", age_secs, String::from("14:32"))
    }

    fn snapshot(access: NotificationAccess, age_secs: u64) -> NotificationSnapshot {
        NotificationSnapshot {
            access,
            items: vec![NotificationItem {
                id: 7,
                app_id: String::from("App"),
                app_name: String::from("App"),
                title: String::from("Title"),
                detail: String::from("Body"),
                created_unix_secs: 0,
                age_secs,
                clock_hour: 14,
                clock_minute: 32,
                icon: None,
            }],
            reason: None,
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
        let item = entry("Build finished", 22 * 60);
        assert_eq!(item.time_label(false), "22m");
        assert_eq!(item.time_label(true), "14:32");
        assert_eq!(entry("Now", 0).time_label(false), "now");
        assert_eq!(entry("Hours", 3 * 3_600).time_label(false), "3h");
        assert_eq!(entry("Days", 2 * 86_400).time_label(false), "2d");
    }

    #[test]
    fn a_snapshot_marks_new_ids_unread_and_seen_ids_read() {
        let mut feed = NotificationFeed::default();
        assert!(feed.apply(snapshot(NotificationAccess::Allowed, 0), None));
        assert_eq!(feed.unread_count(), 1);
        assert_eq!(feed.entries()[0].initial, "A");
        assert_eq!(feed.entries()[0].clock, "2:32");

        assert!(feed.mark_all_seen(), "the first pass clears it");
        assert_eq!(feed.unread_count(), 0);
        assert!(!feed.mark_all_seen(), "a second pass changes nothing");

        assert!(
            !feed.apply(snapshot(NotificationAccess::Allowed, 0), None),
            "the same seen id is not unread again"
        );
        assert_eq!(feed.unread_count(), 0);
    }

    #[test]
    fn denied_snapshot_carries_the_reason_and_no_rows() {
        let mut feed = NotificationFeed::default();
        let denied = NotificationSnapshot {
            access: NotificationAccess::Denied,
            items: vec![],
            reason: Some(String::from("blocked")),
        };
        assert!(feed.apply(denied, None));
        assert_eq!(feed.access(), NotificationAccess::Denied);
        assert_eq!(feed.reason(), Some("blocked"));
        assert!(feed.is_empty());
    }

    #[test]
    fn long_reasons_wrap_at_word_boundaries() {
        let wrapped = wrap_reason(
            "Windows did not grant notification access to this app because it is unpackaged and has no identity",
        );
        assert!(wrapped.contains('\n'), "a long reason gains line breaks");
        assert!(
            wrapped.lines().all(|line| line.chars().count() <= 52),
            "every wrapped line fits the panel: {wrapped:?}"
        );
    }

    #[test]
    fn relative_labels_cover_minutes_hours_and_days() {
        assert_eq!(relative_label(0), "now");
        assert_eq!(relative_label(59), "now");
        assert_eq!(relative_label(60), "1m");
        assert_eq!(relative_label(3_599), "59m");
        assert_eq!(relative_label(3_600), "1h");
        assert_eq!(relative_label(86_400), "1d");
    }

    #[test]
    fn ios_notification_badges_use_neutral_glass_and_material_keeps_amber() {
        let mut feed = NotificationFeed::default();
        feed.push(NotificationEntry::new(
            7,
            "Build",
            "Done",
            "All tests pass",
            0,
            String::from("14:32"),
        ));
        use crate::notch::{NotchState, PanelTab, Visibility, view};
        use openotch_ui::rune::{Env, Runtime};
        let badge_fill = |theme: Theme| {
            let state = NotchState {
                theme,
                visibility: Visibility::Open,
                panel: PanelTab::Notifications,
                notifications: feed.clone(),
                ..NotchState::default()
            };
            let mut rt = Runtime::new(
                state,
                view,
                (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0),
                Env::new(true, 1.0),
            );
            rt.frame(0.0);
            rt.elements()
                .into_iter()
                .find(|element| element.key.as_deref() == Some("notification-app-0"))
                .expect("the notification badge renders")
                .fill
        };
        assert_eq!(badge_fill(Theme::Ios), ios_tokens::IOS_GLASS_CHIP_FILL);
        assert_eq!(
            badge_fill(Theme::Material),
            tokens::ACCENT_AMBER.alpha(tokens::CHIP_TINT_ALPHA)
        );
    }
}
