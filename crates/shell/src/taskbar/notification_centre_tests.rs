//! Combined iOS notification centre and month calendar tests.

use std::sync::mpsc;

use openotch_platform::notifications::{NotificationCommand, NotificationSnapshot};
use openotch_ui::rune::{ElementInfo, Env, Key, KeyEvent, Mods, Runtime};
use openotch_ui::theme::{CentreLayout, PanelTokens, Theme};
use openotch_ui::tokens;

use super::flyout::{FlyoutKind, FlyoutState};
use super::model::BarTray;
use super::notification_centre::calendar::{
    calendar_grid, following_month, month_title, previous_month, today_month,
};
use super::notification_centre::centre_height;
use super::panels::PanelRoom;
use super::{BarState, State};

const TEST_WIDTH: f32 = tokens::BAR_WIDTH * 2.0;
const ROOM_OFFSET: f32 =
    tokens::BAR_ISLAND_MARGIN + tokens::BAR_ISLAND_HEIGHT + tokens::BAR_PANEL_ANCHOR_GAP;

fn islands() -> BarState {
    BarState {
        theme: Theme::Ios,
        accent: tokens::ACCENT_CYAN,
        visibility: State::Shown,
        islands: true,
        apps: super::model::BarApps::fixture(),
        tray: BarTray::fixture(),
        edge_inset: tokens::BAR_ISLAND_MARGIN,
        bar_width: TEST_WIDTH,
        today_ymd: (2026, 12, 6),
        centre_month: (2026, 12),
        taskbar_tray: true,
        ..BarState::default()
    }
}

fn runtime_sized(state: BarState, height: f32) -> Runtime<BarState> {
    let mut rt = Runtime::new(
        state,
        super::view::view,
        (TEST_WIDTH, height),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    rt
}

fn open_centre(mut state: BarState, kind: FlyoutKind, room_height: f32) -> Runtime<BarState> {
    let height = room_height + ROOM_OFFSET;
    state.bar_height = height;
    let frame = super::islands::frame(&state);
    state.flyout = FlyoutState::open(kind, frame.right);
    runtime_sized(state, height)
}

fn with_sender(mut state: BarState) -> (BarState, mpsc::Receiver<NotificationCommand>) {
    let (tx, rx) = mpsc::channel();
    state.tray.notifications_tx = Some(tx);
    (state, rx)
}

fn element(rt: &Runtime<BarState>, key: &str) -> ElementInfo {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing {key}"))
}

fn keyed(rt: &Runtime<BarState>, prefix: &str) -> Vec<ElementInfo> {
    rt.elements()
        .into_iter()
        .filter(|element| {
            element
                .key
                .as_deref()
                .is_some_and(|key| key.starts_with(prefix))
        })
        .collect()
}

fn press(rt: &mut Runtime<BarState>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

fn send_key(rt: &mut Runtime<BarState>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    rt.frame(0.0);
}

fn text_element(rt: &Runtime<BarState>, label: &str) -> ElementInfo {
    rt.elements()
        .into_iter()
        .find(|element| element.text.as_deref() == Some(label))
        .unwrap_or_else(|| panic!("missing text {label:?}"))
}

fn style(rt: &Runtime<BarState>, label: &str) -> (f32, f32) {
    let style = text_element(rt, label)
        .text_style
        .unwrap_or_else(|| panic!("{label:?} has no style"));
    (style.size, style.weight)
}

fn has_text(rt: &Runtime<BarState>, label: &str) -> bool {
    rt.elements()
        .iter()
        .any(|element| element.text.as_deref() == Some(label))
}

fn room(height: f32) -> PanelRoom {
    PanelRoom {
        width: tokens::BAR_CENTRE_WIDTH,
        height,
    }
}

#[test]
fn combined_height_and_visible_rows_match_the_rooms() {
    let panel = PanelTokens::ios();
    assert_eq!(panel.centre_layout, CentreLayout::Combined);
    let (two, _rx) = with_sender(islands());
    for height in [472.0, 652.0, 672.0] {
        assert_eq!(centre_height(&two, &panel, room(height)), 452.0);
    }
    let mut many = islands();
    many.tray.notifications = BarTray::fixture_notifications_many();
    let (many, _rx) = with_sender(many);
    assert_eq!(centre_height(&many, &panel, room(472.0)), 472.0);
    assert_eq!(centre_height(&many, &panel, room(652.0)), 652.0);
    assert_eq!(centre_height(&many, &panel, room(672.0)), 672.0);
    assert_eq!(centre_height(&many, &panel, room(676.0)), 676.0);

    let no_tx = islands();
    assert_eq!(centre_height(&no_tx, &panel, room(472.0)), 416.0);
    let mut empty = islands();
    empty.tray.notifications = BarTray::fixture_notifications_empty();
    assert_eq!(centre_height(&empty, &panel, room(472.0)), 364.0);
    let mut denied = islands();
    denied.tray.notifications = BarTray::fixture_notifications_denied();
    assert_eq!(centre_height(&denied, &panel, room(472.0)), 364.0);

    for (room_height, expected_rows) in [(472.0, 2usize), (652.0, 5), (672.0, 5)] {
        let mut state = islands();
        state.tray.notifications = BarTray::fixture_notifications_many();
        let (state, _rx) = with_sender(state);
        let mut rt = open_centre(state, FlyoutKind::Notifications, room_height);
        let panel_rect = element(&rt, "island-panel-notifications").rect;
        assert_eq!((panel_rect[2], panel_rect[3]), (380.0, room_height));
        assert!(panel_rect[1] >= 0.0);
        let scroll = element(&rt, "centre-scroll").rect;
        let rows: Vec<_> = keyed(&rt, "notification-")
            .into_iter()
            .filter(|row| row.role == "article")
            .collect();
        assert_eq!(rows.len(), 6, "all rows mount in the single scroll column");
        let full = rows
            .iter()
            .filter(|row| {
                row.rect[1] >= scroll[1] - 0.5
                    && row.rect[1] + row.rect[3] <= scroll[1] + scroll[3] + 0.5
            })
            .count();
        assert_eq!(full, expected_rows, "room {room_height} visible rows");
        assert_eq!(
            rt.scroll_at_bottom("centre-scroll"),
            Some(false),
            "a full list needs scrolling at room {room_height}"
        );
        rt.update(|_, tx| tx.scroll_to_bottom_instant("centre-scroll"));
        rt.frame(0.0);
        rt.frame(0.0);
        assert_eq!(
            rt.scroll_at_bottom("centre-scroll"),
            Some(true),
            "room {room_height} scrolls to the bottom"
        );
    }

    let (two, _rx) = with_sender(islands());
    let rt = open_centre(two, FlyoutKind::Notifications, 472.0);
    let panel_rect = element(&rt, "island-panel-notifications").rect;
    assert_eq!((panel_rect[2], panel_rect[3]), (380.0, 452.0));
    assert_eq!(element(&rt, "centre-calendar").rect[3], 244.0);
    assert_eq!(element(&rt, "centre-calendar-header").rect[3], 24.0);
    assert_eq!(element(&rt, "centre-calendar-weekdays").rect[3], 16.0);
    assert_eq!(element(&rt, "centre-calendar-grid").rect[3], 168.0);
    assert_eq!(element(&rt, "centre-calendar-events").rect[3], 32.0);
}

#[test]
fn calendar_grid_is_december_2026_six_monday_first_weeks() {
    let grid = calendar_grid((2026, 12), (2026, 12, 6));
    assert_eq!(grid.days.len(), 42);
    assert_eq!(
        grid.days[..7]
            .iter()
            .map(|day| (day.day, day.in_month))
            .collect::<Vec<_>>(),
        vec![
            (30, false),
            (1, true),
            (2, true),
            (3, true),
            (4, true),
            (5, true),
            (6, true)
        ],
        "Monday 30 November pads into the first row"
    );
    assert_eq!(grid.today, Some(6), "2026-12-06 is Sunday's column");
    assert_eq!(grid.days.chunks(7).count(), 6, "six week rows");
    assert_eq!((grid.days[31].day, grid.days[31].in_month), (31, true));
    assert_eq!((grid.days[32].day, grid.days[32].in_month), (1, false));
    assert_eq!((grid.days[41].day, grid.days[41].in_month), (10, false));
    assert_eq!(previous_month(2026, 1), (2025, 12));
    assert_eq!(following_month(2026, 12), (2027, 1));
    assert_eq!(today_month((2026, 12, 6)), (2026, 12));
    assert_eq!(month_title(2026, 12), "December 2026");

    let clamped = calendar_grid((2026, 13), (2026, 12, 32));
    assert_eq!((clamped.year, clamped.month), (2026, 12));
    assert_eq!(clamped.today, None, "an invalid day marks no disc");
    assert_eq!(month_title(2026, 0), "January 2026");
    let january = calendar_grid((2026, 0), (2026, 1, 1));
    assert_eq!((january.year, january.month), (2026, 1));
    assert_eq!(january.days.iter().filter(|day| day.in_month).count(), 31);

    let state = islands();
    let rt = open_centre(state, FlyoutKind::Calendar, 472.0);
    assert_eq!(style(&rt, "December 2026"), (15.0, 600.0));
    for weekday in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"] {
        assert_eq!(style(&rt, weekday), (12.0, 500.0), "{weekday}");
    }
    let panel = element(&rt, "island-panel-calendar").rect;
    let content_width = panel[2] - 2.0 * (tokens::BAR_ISLAND_RIM_WIDTH + tokens::BAR_PANEL_PADDING);
    let days = keyed(&rt, "centre-day-");
    assert_eq!(days.len(), 42);
    assert_eq!(days.iter().filter(|day| day.rect[3] == 28.0).count(), 42);
    let min_width = days.iter().map(|day| day.rect[2]).fold(f32::MAX, f32::min);
    let max_width = days.iter().map(|day| day.rect[2]).fold(0.0_f32, f32::max);
    assert!(max_width - min_width <= 0.5, "seven equal day columns");
    let width_sum: f32 = days.iter().take(7).map(|day| day.rect[2]).sum();
    assert!((width_sum - content_width).abs() <= 0.5);
    assert!((min_width - content_width / 7.0).abs() <= 0.5);
    assert_eq!(style(&rt, "6"), (12.0, 500.0));
    assert_eq!(style(&rt, "No events today"), (12.0, 450.0));
    let today = element(&rt, "centre-today");
    assert_eq!(
        (today.rect[2], today.rect[3], today.radius),
        (24.0, 24.0, 12.0)
    );
    assert_eq!(today.fill, tokens::ACCENT_CYAN);
    assert_eq!(
        text_element(&rt, "6").text_color,
        Some(tokens::SURFACE_BASE)
    );
    assert_eq!(
        text_element(&rt, "30").text_color,
        Some(tokens::BAR_CAL_ADJACENT_INK)
    );
    assert_eq!(element(&rt, "centre-calendar-prev").rect[3], 24.0);
    assert_eq!(element(&rt, "centre-calendar-next").rect[3], 24.0);
    assert_eq!(element(&rt, "centre-calendar-today").rect[3], 24.0);
    assert!(element(&rt, "centre-calendar-grid").focusable);
    assert_eq!(element(&rt, "centre-calendar-grid").role, "grid");
}

#[test]
fn month_buttons_grid_keys_today_and_invalid_cursor_work() {
    let mut state = islands();
    state.centre_month = (2026, 1);
    let mut rt = open_centre(state, FlyoutKind::Calendar, 472.0);
    press(&mut rt, "centre-calendar-prev");
    assert_eq!(rt.state.centre_month, (2025, 12));
    assert!(has_text(&rt, "December 2025"));
    press(&mut rt, "centre-calendar-next");
    assert_eq!(rt.state.centre_month, (2026, 1));
    press(&mut rt, "centre-calendar-next");
    assert_eq!(rt.state.centre_month, (2026, 2));

    let mut state = islands();
    state.centre_month = (2026, 12);
    let mut rt = open_centre(state, FlyoutKind::Calendar, 472.0);
    rt.update(|_, tx| tx.focus_when_shown("centre-calendar-grid", false));
    rt.frame(0.0);
    assert!(element(&rt, "centre-calendar-grid").focused);
    send_key(&mut rt, Key::Left);
    assert_eq!(rt.state.centre_month, (2026, 11));
    send_key(&mut rt, Key::Right);
    assert_eq!(rt.state.centre_month, (2026, 12));
    send_key(&mut rt, Key::Right);
    assert_eq!(rt.state.centre_month, (2027, 1));
    assert!(has_text(&rt, "January 2027"));
    send_key(&mut rt, Key::Escape);
    assert!(!rt.state.flyout.is_open());

    let mut state = islands();
    state.centre_month = (2026, 3);
    state.today_ymd = (2027, 2, 14);
    let mut rt = open_centre(state, FlyoutKind::Calendar, 472.0);
    press(&mut rt, "centre-calendar-today");
    assert_eq!(rt.state.centre_month, (2027, 2));
    assert!(has_text(&rt, "February 2027"));

    let mut state = islands();
    state.centre_month = (2026, 3);
    let mut rt = open_centre(state, FlyoutKind::Calendar, 472.0);
    rt.update(|_, tx| tx.focus_when_shown("centre-calendar-today", false));
    rt.frame(0.0);
    send_key(&mut rt, Key::Enter);
    assert_eq!(rt.state.centre_month, (2026, 12));

    let mut state = islands();
    state.centre_month = (2024, 5);
    let frame = super::islands::frame(&state);
    super::panels::open_panel(&mut state, FlyoutKind::Calendar, frame.right);
    assert_eq!(
        state.centre_month,
        (2026, 12),
        "open_panel resets the cursor"
    );
    state.centre_month = (2024, 5);
    super::panels::open_panel(&mut state, FlyoutKind::Notifications, frame.right);
    assert_eq!(state.centre_month, (2026, 12));
}

#[test]
fn notification_rows_clear_all_and_honest_states() {
    let (state, rx) = with_sender(islands());
    let bar = state.tokens().bar();
    let mut rt = open_centre(state, FlyoutKind::Notifications, 472.0);
    let panel = element(&rt, "island-panel-notifications").rect;
    assert_eq!((panel[2], panel[3]), (380.0, 452.0));
    let rows = keyed(&rt, "notification-");
    let article: Vec<_> = rows.iter().filter(|row| row.role == "article").collect();
    assert_eq!(article.len(), 2);
    let newest = element(&rt, "notification-2");
    let older = element(&rt, "notification-1");
    assert_eq!(newest.rect[3], 56.0);
    assert_eq!(older.rect[3], 56.0);
    assert!((older.rect[1] - (newest.rect[1] + 56.0) - 4.0).abs() <= 0.5);
    assert_eq!(newest.role, "article");
    assert_eq!(
        newest.label.as_deref(),
        Some("Design review: Weekly review starts in 10 minutes")
    );
    let plate = element(&rt, "notification-icon-2");
    assert_eq!(
        (plate.rect[2], plate.rect[3], plate.radius, plate.fill),
        (30.0, 30.0, 9.0, bar.segment)
    );
    assert_eq!(
        style(&rt, "Weekly review starts in 10 minutes"),
        (13.0, 600.0)
    );
    assert_eq!(style(&rt, "Design review"), (12.0, 450.0));
    let time = element(&rt, "notification-time-2");
    assert_eq!(time.text.as_deref(), Some("9:41 AM"));
    let ts = time.text_style.expect("time style");
    assert_eq!((ts.size, ts.weight), (11.0, 500.0));
    assert_eq!(time.text_color, Some(tokens::TEXT_SECONDARY));
    assert_eq!(
        style(&rt, "Windows Terminal finished copying"),
        (13.0, 600.0)
    );
    assert_eq!(
        element(&rt, "notification-time-1").text.as_deref(),
        Some("9:08 AM")
    );

    let clear = element(&rt, "notifications-clear");
    assert_eq!((clear.rect[3], clear.radius), (32.0, 16.0));
    assert_eq!(clear.fill, openotch_ui::ios_tokens::IOS_RAISED_FILL);
    assert_eq!(style(&rt, "Clear all"), (13.0, 600.0));
    assert_eq!(
        text_element(&rt, "Clear all").text_color,
        Some(tokens::TEXT_PRIMARY)
    );
    assert!(clear.focusable);
    assert_eq!(clear.label.as_deref(), Some("Clear all notifications"));
    press(&mut rt, "notifications-clear");
    assert_eq!(rx.try_recv(), Ok(NotificationCommand::ClearAll));
    assert!(rx.try_recv().is_err());
    assert_eq!(
        rt.state.tray.notifications.items.len(),
        2,
        "no local-only mutation"
    );
    rt.frame(0.0);
    assert_eq!(rt.state.tray.notifications.items.len(), 2);

    let mut state = islands();
    state.tray.notifications_tx = None;
    let rt = open_centre(state, FlyoutKind::Notifications, 472.0);
    assert_eq!(element(&rt, "island-panel-notifications").rect[3], 416.0);
    assert!(
        rt.find("notifications-clear").is_none(),
        "no command, no footer"
    );
    assert_eq!(
        keyed(&rt, "notification-")
            .iter()
            .filter(|row| row.role == "article")
            .count(),
        2
    );

    let mut state = islands();
    state.tray.notifications = BarTray::fixture_notifications_empty();
    let (state, _rx) = with_sender(state);
    let rt = open_centre(state, FlyoutKind::Notifications, 472.0);
    assert_eq!(element(&rt, "island-panel-notifications").rect[3], 364.0);
    assert!(has_text(&rt, "No notifications"));
    assert!(rt.find("notifications-clear").is_none());
    assert!(
        keyed(&rt, "notification-")
            .iter()
            .all(|row| row.role != "article")
    );

    let mut state = islands();
    state.tray.notifications = BarTray::fixture_notifications_denied();
    let rt = open_centre(state, FlyoutKind::Notifications, 472.0);
    assert_eq!(element(&rt, "island-panel-notifications").rect[3], 364.0);
    let reason = "Windows denied notification access. Allow Openotch in Settings > Privacy & security > Notifications.";
    assert!(has_text(&rt, reason));
    assert!(!has_text(&rt, "No notifications"));
    assert!(rt.find("notifications-clear").is_none());
    assert!(
        keyed(&rt, "notification-")
            .iter()
            .all(|row| row.role != "article")
    );
    assert_eq!(element(&rt, "centre-notification-list").role, "list");

    let mut state = islands();
    state.tray.notifications = NotificationSnapshot::empty();
    let rt = open_centre(state, FlyoutKind::Notifications, 472.0);
    assert_eq!(element(&rt, "island-panel-notifications").rect[3], 364.0);
    assert!(has_text(&rt, "Notifications unavailable"));
    assert!(rt.find("notifications-clear").is_none());

    let mut state = islands();
    state.tray.notifications = BarTray::fixture_notifications_many();
    let (state, _rx) = with_sender(state);
    let rt = open_centre(state, FlyoutKind::Notifications, 472.0);
    let rows: Vec<_> = keyed(&rt, "notification-")
        .into_iter()
        .filter(|row| row.role == "article")
        .collect();
    assert_eq!(rows.len(), 6);
    assert!(rt.find("notifications-clear").is_some());
    assert_eq!(
        element(&rt, "notification-time-201").text.as_deref(),
        Some("9:40 AM")
    );
    assert!(has_text(&rt, "Weekly digest"));
    assert!(has_text(&rt, "Notifications"));
    assert!(has_text(&rt, "6 unread notifications"));
}

#[test]
fn bell_and_clock_route_to_the_combined_view_with_initial_focus() {
    let mut state = islands();
    state.centre_month = (2024, 5);
    let mut rt = runtime_sized(state, 540.0);
    press(&mut rt, "island-bell");
    assert_eq!(rt.state.flyout.kind(), Some(FlyoutKind::Notifications));
    assert_eq!(rt.state.centre_month, (2026, 12));
    rt.frame(0.0);
    assert_eq!(element(&rt, "island-panel-notifications").role, "dialog");
    assert!(element(&rt, "centre-notification-list").focused);
    assert!(has_text(&rt, "December 2026"));
    send_key(&mut rt, Key::Escape);
    assert!(!rt.state.flyout.is_open());

    let mut state = islands();
    state.centre_month = (2024, 5);
    let mut rt = runtime_sized(state, 540.0);
    press(&mut rt, "island-clock");
    assert_eq!(rt.state.flyout.kind(), Some(FlyoutKind::Calendar));
    assert_eq!(rt.state.centre_month, (2026, 12));
    rt.frame(0.0);
    assert_eq!(element(&rt, "island-panel-calendar").role, "dialog");
    assert!(element(&rt, "centre-calendar-grid").focused);
    assert!(has_text(&rt, "December 2026"));
    send_key(&mut rt, Key::Escape);
    assert!(!rt.state.flyout.is_open());
}

#[test]
fn live_poll_updates_today_ymd_with_the_date_label() {
    let defaults = BarState::default();
    assert_eq!(defaults.date_label, "Sunday, December 6");
    assert_eq!(defaults.today_ymd, (2026, 12, 6));
    assert_eq!(defaults.centre_month, (2026, 12));
    let mut state = islands();
    // Pick a fixture minute that differs from the local clock, so a run at
    // 9:41 local time still sees a clock change and refreshes the date.
    let (hour, minute, _) = openotch_platform::clock::now_hms();
    state.set_clock((hour + 1) % 24, minute);
    state.tray.requested = true;
    let mut tx = openotch_ui::rune::Tx::default();
    let before = (
        openotch_platform::clock::today_ymd(),
        openotch_platform::clock::today_label(),
    );
    let changed = super::poll(&mut state, 0.0, &mut tx);
    let after = (
        openotch_platform::clock::today_ymd(),
        openotch_platform::clock::today_label(),
    );
    assert!(
        changed,
        "the fixture minute differs from the live clock and refreshes the bar"
    );
    assert!(
        state.today_ymd == before.0 || state.today_ymd == after.0,
        "today_ymd {:?} must match the live date {:?}..={:?}",
        state.today_ymd,
        before.0,
        after.0
    );
    assert!(
        state.date_label == before.1 || state.date_label == after.1,
        "date_label {:?} must match the live label {:?}..={:?}",
        state.date_label,
        before.1,
        after.1
    );
    if before == after {
        assert_eq!(state.today_ymd, after.0);
        assert_eq!(state.date_label, after.1);
    }
}

#[test]
fn focus_scrolls_the_calendar_grid_back_into_view() {
    let mut state = islands();
    state.tray.notifications = BarTray::fixture_notifications_many();
    let (state, _rx) = with_sender(state);
    let mut rt = open_centre(state, FlyoutKind::Calendar, 472.0);
    rt.update(|_, tx| tx.scroll_to_bottom_instant("centre-scroll"));
    rt.frame(0.0);
    assert_eq!(rt.scroll_at_bottom("centre-scroll"), Some(true));
    rt.update(|_, tx| tx.focus_when_shown("centre-calendar-grid", false));
    rt.frame(0.0);
    for _ in 0..30 {
        rt.frame(0.05);
    }
    let scroll = element(&rt, "centre-scroll").rect;
    let grid = element(&rt, "centre-calendar-grid").rect;
    assert!(
        grid[1] >= scroll[1] - 0.5,
        "grid top {grid:?} inside {scroll:?}"
    );
    assert!(
        grid[1] + grid[3] <= scroll[1] + scroll[3] + 0.5,
        "grid bottom stays visible in the scroll viewport"
    );
    assert_eq!(rt.scroll_at_bottom("centre-scroll"), Some(false));
}
