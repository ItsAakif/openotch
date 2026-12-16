//! The combined centre's month calendar block and month keyboard navigation.

use openotch_platform::calendar::{MonthDay, MonthGrid, month_grid, next_month, prev_month};
use openotch_ui::rune::{El, Key, KeyEvent, Tx, col, el, icon, row, text};
use openotch_ui::theme::{BarTokens, CalendarTokens, PanelTokens};
use openotch_ui::{icons, tokens};

use super::super::BarState;
use super::close_on_escape;

/// Monday-first weekday labels for the seven-column month grid.
const WEEKDAYS: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];
/// Month names indexed by `month - 1`.
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// The month containing a stored calendar date, clamping an invalid month.
pub(crate) fn today_month(today: (i32, u8, u8)) -> (i32, u8) {
    (today.0, today.1.clamp(1, 12))
}

/// The month before one cursor, rolling January back to December.
pub(crate) fn previous_month(year: i32, month: u8) -> (i32, u8) {
    prev_month(year, month)
}

/// The month after one cursor, rolling December forward to January.
pub(crate) fn following_month(year: i32, month: u8) -> (i32, u8) {
    next_month(year, month)
}

/// The human month title for one calendar cursor, e.g. `December 2026`.
pub(crate) fn month_title(year: i32, month: u8) -> String {
    let index = usize::from(month.clamp(1, 12)) - 1;
    let name = MONTHS.get(index).copied().unwrap_or("January");
    format!("{name} {year}")
}

/// Build the six-week month grid for one cursor and mark today when visible.
///
/// An invalid or out-of-grid today date leaves the marker clear; the platform
/// grid clamps an invalid month and never panics.
pub(crate) fn calendar_grid(month: (i32, u8), today: (i32, u8, u8)) -> MonthGrid {
    let mut grid = month_grid(month.0, month.1);
    // An invalid or outside-six-week date simply paints no today disc.
    let _today_cell = grid.select_today(today.0, today.1, today.2);
    grid
}

/// The full month-calendar block height from its tokens: 244 pt on iOS.
pub(super) fn calendar_block_height(calendar: &CalendarTokens) -> f32 {
    calendar.header
        + calendar.weekday
        + calendar.weeks as f32 * calendar.cell_h
        + calendar.gap
        + calendar.event
}

/// The calendar block: month header, weekday strip, six-week grid and events.
pub(super) fn calendar_block(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let calendar = &panel.calendar;
    let grid = calendar_grid(state.centre_month, state.today_ymd);
    let title = month_title(grid.year, grid.month);
    let display_title = if calendar.month_upper {
        title.to_uppercase()
    } else {
        title.clone()
    };
    let header = row()
        .w_full()
        .h(calendar.header)
        .key("centre-calendar-header")
        .items_center()
        .gap(calendar.gap)
        .child(
            text(display_title)
                .font(calendar.month_text)
                .color(bar.text)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(month_nav_button(
            bar,
            panel,
            "centre-calendar-prev",
            "Previous month",
            "Show the previous month",
            &icons::CHEVRON_LEFT,
            |s: &mut BarState| {
                s.centre_month = previous_month(s.centre_month.0, s.centre_month.1);
            },
        ))
        .child(month_nav_button(
            bar,
            panel,
            "centre-calendar-next",
            "Next month",
            "Show the next month",
            &icons::CHEVRON_RIGHT,
            |s: &mut BarState| {
                s.centre_month = following_month(s.centre_month.0, s.centre_month.1);
            },
        ))
        .child(today_button(bar, panel));
    let weekdays = weekday_strip(bar, calendar);
    let days = month_grid_view(bar, panel, &grid);
    let events = row()
        .w_full()
        .h(calendar.event)
        .key("centre-calendar-events")
        .items_center()
        .justify_center()
        .child(
            text(String::from("No events today"))
                .font(panel.detail_text)
                .color(bar.text_secondary),
        );
    col()
        .w_full()
        .h(calendar_block_height(calendar))
        .key("centre-calendar")
        .child(header)
        .child(weekdays)
        .child(days)
        .child(el().w_full().h(calendar.gap))
        .child(events)
}

/// One 24 pt previous or next month target with its shared chevron glyph.
fn month_nav_button(
    bar: &BarTokens,
    panel: &PanelTokens,
    key: &'static str,
    label: &'static str,
    help: &'static str,
    glyph: &'static openotch_ui::rune::Icon,
    action: impl Fn(&mut BarState) + 'static,
) -> El {
    let size = panel.calendar.nav;
    el().size(size, size)
        .key(key)
        .radius(size / 2.0)
        .center()
        .hit()
        .role("button")
        .label_static(label)
        .help(help)
        .focusable(true)
        .press_on_return()
        .hover(panel.state_hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press_tx(move |s: &mut BarState, tx: &mut Tx| {
            action(s);
            tx.scroll_into_view("centre-calendar-grid");
        })
        .on_focus_change(|_: &mut BarState, focused, tx: &mut Tx| {
            if focused {
                tx.scroll_into_view("centre-calendar-header");
            }
        })
        .on_key(close_on_escape)
        .child(icon(glyph, panel.calendar.nav_glyph).color(bar.text_secondary))
}

/// The 24 pt Today target, resetting the calendar cursor to today's month.
fn today_button(bar: &BarTokens, panel: &PanelTokens) -> El {
    let calendar = &panel.calendar;
    row()
        .h(calendar.nav)
        .key("centre-calendar-today")
        .radius(calendar.nav / 2.0)
        .px(panel.gap)
        .center()
        .hit()
        .role("button")
        .label_static("Today")
        .help("Show today's month")
        .focusable(true)
        .press_on_return()
        .hover(panel.state_hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press_tx(|s: &mut BarState, tx: &mut Tx| {
            s.centre_month = today_month(s.today_ymd);
            tx.scroll_into_view("centre-calendar-grid");
        })
        .on_focus_change(|_: &mut BarState, focused, tx: &mut Tx| {
            if focused {
                tx.scroll_into_view("centre-calendar-header");
            }
        })
        .on_key(close_on_escape)
        .child(
            text(String::from("Today"))
                .font(calendar.today_text)
                .color(bar.text_secondary),
        )
}

/// The seven equal Monday-first weekday columns.
fn weekday_strip(bar: &BarTokens, calendar: &CalendarTokens) -> El {
    let mut strip = row()
        .w_full()
        .h(calendar.weekday)
        .key("centre-calendar-weekdays");
    for label in WEEKDAYS {
        strip = strip.child(
            el().grow(1.0).h(calendar.weekday).center().child(
                text(String::from(label))
                    .font(calendar.weekday_text)
                    .color(bar.text_secondary),
            ),
        );
    }
    strip
}

/// The six-week, seven-column day grid for the displayed month.
fn month_grid_view(bar: &BarTokens, panel: &PanelTokens, grid: &MonthGrid) -> El {
    let calendar = &panel.calendar;
    let label = format!("Calendar, {}", month_title(grid.year, grid.month));
    let mut view = col()
        .w_full()
        .key("centre-calendar-grid")
        .focusable(true)
        .role("grid")
        .label(label)
        .on_key(calendar_grid_key)
        .on_focus_change(|_: &mut BarState, focused, tx: &mut Tx| {
            if focused {
                tx.scroll_into_view("centre-calendar-grid");
            }
        });
    for week in 0..calendar.weeks {
        let mut line = row().w_full().h(calendar.cell_h);
        for column in 0..WEEKDAYS.len() {
            let index = week * WEEKDAYS.len() + column;
            line = line.child(match grid.days.get(index) {
                Some(day) => day_cell(bar, calendar, index, *day, grid.is_today(index)),
                None => el().grow(1.0).h(calendar.cell_h),
            });
        }
        view = view.child(line);
    }
    view
}

/// One day cell: a 12/500 numeral, a 24 pt accent today disc or adjacent ink.
fn day_cell(
    bar: &BarTokens,
    calendar: &CalendarTokens,
    index: usize,
    day: MonthDay,
    is_today: bool,
) -> El {
    let label = if is_today {
        format!("{} today", day.day)
    } else if day.in_month {
        day.day.to_string()
    } else {
        format!("{} outside month", day.day)
    };
    let cell = el()
        .grow(1.0)
        .h(calendar.cell_h)
        .center()
        .key(format!("centre-day-{index}"))
        .role("gridcell")
        .label(label);
    if is_today {
        let fill = calendar.today_disc_fill.unwrap_or(bar.accent);
        cell.child(
            el().size(calendar.today, calendar.today)
                .key("centre-today")
                .radius(calendar.cell_r)
                .fill(fill)
                .center()
                .child(
                    text(day.day.to_string())
                        .font(calendar.cell_text)
                        .color(calendar.today_disc_ink),
                ),
        )
    } else {
        let ink = if day.in_month {
            bar.text
        } else {
            calendar.adjacent_ink
        };
        cell.child(
            text(day.day.to_string())
                .font(calendar.cell_text)
                .color(ink),
        )
    }
}

/// Arrow keys on the focused calendar grid step the displayed month.
fn calendar_grid_key(state: &mut BarState, event: &KeyEvent, tx: &mut Tx) -> bool {
    match event.key {
        Key::Escape => {
            state.flyout.close();
            true
        }
        Key::Left | Key::Up => {
            state.centre_month = previous_month(state.centre_month.0, state.centre_month.1);
            tx.scroll_into_view("centre-calendar-grid");
            true
        }
        Key::Right | Key::Down => {
            state.centre_month = following_month(state.centre_month.0, state.centre_month.1);
            tx.scroll_into_view("centre-calendar-grid");
            true
        }
        _ => false,
    }
}
