//! A pure, deterministic six-week month grid for the bar's calendar panel.
//!
//! The grid is always six Monday-first weeks (42 cells) so the calendar
//! geometry never jumps between months. It reads no clock: the shell stores
//! today's structured date from `clock::today_ymd()` and marks the matching
//! cell with [`MonthGrid::select_today`]. Adjacent-month padding days stay
//! visible and are flagged with [`MonthDay::in_month`].

/// Weeks in every month grid, kept fixed for a stable calendar layout.
pub const GRID_ROWS: usize = 6;
/// Days in one week, Monday first.
pub const GRID_COLUMNS: usize = 7;
/// Number of day cells in every month grid.
pub const GRID_CELLS: usize = GRID_ROWS * GRID_COLUMNS;

/// One day cell in a [`MonthGrid`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MonthDay {
    /// Day of the month, `1..=31`.
    pub day: u8,
    /// Whether this day belongs to the displayed month; `false` for the
    /// adjacent-month padding days before the first and after the last.
    pub in_month: bool,
}

/// A six-week, Monday-first calendar grid for one month.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonthGrid {
    /// The displayed year.
    pub year: i32,
    /// The displayed month, `1..=12`.
    pub month: u8,
    /// The 42 cells in reading order, Monday first.
    pub days: [MonthDay; GRID_CELLS],
    /// Index into [`Self::days`] of the cell selected as today, when marked.
    pub today: Option<usize>,
}

impl MonthGrid {
    /// Select the cell holding `(year, month, day)` as today, clearing any
    /// previous marker.
    ///
    /// Returns the selected cell index, or `None` when the date is invalid or
    /// outside this grid's six weeks. A padding day from an adjacent month can
    /// be selected when it is one of the 42 visible cells.
    pub fn select_today(&mut self, year: i32, month: u8, day: u8) -> Option<usize> {
        self.today = None;
        if !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
            return None;
        }
        let first = days_from_civil(self.year, self.month, 1);
        let lead = weekday_index(self.year, self.month, 1) as i64;
        let start = first - lead;
        let offset = days_from_civil(year, month, day) - start;
        let index = usize::try_from(offset)
            .ok()
            .filter(|&index| index < GRID_CELLS)?;
        self.today = Some(index);
        Some(index)
    }

    /// Whether `index` names the selected today cell.
    #[must_use]
    pub fn is_today(&self, index: usize) -> bool {
        self.today == Some(index)
    }
}

/// Build the six-week Monday-first grid for `year` and `month`.
///
/// Out-of-range months clamp to January (`1`) or December (`12`) so a bad
/// caller value can never panic or produce an empty grid. No today marker is
/// set; the caller supplies the stored local date through
/// [`MonthGrid::select_today`].
#[must_use]
pub fn month_grid(year: i32, month: u8) -> MonthGrid {
    let month = clamp_month(month);
    let first = days_from_civil(year, month, 1);
    let lead = weekday_index(year, month, 1) as i64;
    let start = first - lead;
    let mut days = [MonthDay::default(); GRID_CELLS];
    for (index, cell) in days.iter_mut().enumerate() {
        let serial = start + index as i64;
        let (cell_year, cell_month, day) = civil_from_days(serial);
        let cell_year =
            i32::try_from(cell_year).unwrap_or(if cell_year < 0 { i32::MIN } else { i32::MAX });
        *cell = MonthDay {
            day,
            in_month: cell_year == year && cell_month == month,
        };
    }
    MonthGrid {
        year,
        month,
        days,
        today: None,
    }
}

/// The month before `(year, month)`, rolling January back to December.
///
/// Out-of-range months clamp to `1..=12` first; the year saturates at the
/// `i32` bounds instead of overflowing.
#[must_use]
pub fn prev_month(year: i32, month: u8) -> (i32, u8) {
    match clamp_month(month) {
        1 => (year.saturating_sub(1), 12),
        month => (year, month - 1),
    }
}

/// The month after `(year, month)`, rolling December forward to January.
///
/// Out-of-range months clamp to `1..=12` first; the year saturates at the
/// `i32` bounds instead of overflowing.
#[must_use]
pub fn next_month(year: i32, month: u8) -> (i32, u8) {
    match clamp_month(month) {
        12 => (year.saturating_add(1), 1),
        month => (year, month + 1),
    }
}

/// Clamp an arbitrary month value into the real calendar range.
fn clamp_month(month: u8) -> u8 {
    month.clamp(1, 12)
}

/// Whether `year` is a Gregorian leap year.
fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

/// Days in `month` of `year`, treating an out-of-range month as clamped.
fn days_in_month(year: i32, month: u8) -> u8 {
    match clamp_month(month) {
        2 if is_leap_year(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Count of days since 1970-01-01 for a proleptic Gregorian date.
///
/// This is the standard civil-date bijection on `i64`, so every `i32` year
/// stays far from overflow.
fn days_from_civil(year: i32, month: u8, day: u8) -> i64 {
    let month = i64::from(clamp_month(month));
    let year = i64::from(year);
    let y = year - i64::from(month <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The proleptic Gregorian `(year, month, day)` for days since 1970-01-01.
fn civil_from_days(days: i64) -> (i64, u8, u8) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    let year = y + i64::from(month <= 2);
    (
        year,
        u8::try_from(month).unwrap_or(1),
        u8::try_from(day).unwrap_or(1),
    )
}

/// Monday-first weekday index, `0` for Monday through `6` for Sunday.
fn weekday_index(year: i32, month: u8, day: u8) -> usize {
    (days_from_civil(year, month, day) + 3).rem_euclid(7) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn december_2026_starts_on_tuesday_with_november_padding() {
        let grid = month_grid(2026, 12);
        assert_eq!(grid.year, 2026);
        assert_eq!(grid.month, 12);
        assert_eq!(grid.days.len(), 42);
        let first_row: Vec<_> = grid.days[..7]
            .iter()
            .map(|day| (day.day, day.in_month))
            .collect();
        assert_eq!(
            first_row,
            vec![
                (30, false),
                (1, true),
                (2, true),
                (3, true),
                (4, true),
                (5, true),
                (6, true),
            ],
            "the first row is Mon Nov 30 through Sun Dec 6"
        );
        assert_eq!(
            weekday_index(2026, 12, 1),
            1,
            "2026-12-01 is Tuesday when Monday is 0"
        );
    }

    #[test]
    fn every_month_is_six_monday_first_weeks_of_42_cells() {
        for month in 1..=12u8 {
            let grid = month_grid(2026, month);
            assert_eq!(grid.days.len(), GRID_CELLS);
            assert_eq!(GRID_CELLS, 42);
            let expected_days = days_in_month(2026, month);
            let in_month: Vec<_> = grid.days.iter().filter(|day| day.in_month).collect();
            assert_eq!(in_month.len() as u8, expected_days, "month {month}");
            assert_eq!(in_month[0].day, 1, "month {month} starts on the 1st");
            assert_eq!(
                in_month.last().map(|day| day.day),
                Some(expected_days),
                "month {month} ends on its last day"
            );
            let lead = grid
                .days
                .iter()
                .position(|day| day.in_month)
                .expect("an in-month cell exists");
            assert_eq!(
                lead,
                weekday_index(2026, month, 1),
                "month {month}'s first day lands under its weekday"
            );
            for day in &grid.days {
                assert!((1..=31).contains(&day.day), "month {month}: {day:?}");
            }
            for pair in grid.days.windows(2) {
                if pair[0].in_month && pair[1].in_month {
                    assert_eq!(pair[1].day, pair[0].day + 1, "month {month} is contiguous");
                }
            }
        }
    }

    #[test]
    fn leap_year_february_has_29_days_and_a_common_year_28() {
        let leap: Vec<_> = month_grid(2024, 2)
            .days
            .iter()
            .filter(|day| day.in_month)
            .map(|day| day.day)
            .collect();
        assert_eq!(leap.len(), 29, "2024 is a leap year");
        assert_eq!(leap.last(), Some(&29));

        let common: Vec<_> = month_grid(2025, 2)
            .days
            .iter()
            .filter(|day| day.in_month)
            .map(|day| day.day)
            .collect();
        assert_eq!(common.len(), 28, "2025 is a common year");
        assert_eq!(common.last(), Some(&28));

        assert_eq!(
            month_grid(2000, 2)
                .days
                .iter()
                .filter(|day| day.in_month)
                .count(),
            29,
            "2000 is divisible by 400"
        );
        assert_eq!(
            month_grid(1900, 2)
                .days
                .iter()
                .filter(|day| day.in_month)
                .count(),
            28,
            "1900 is divisible by 100 but not 400"
        );
    }

    #[test]
    fn month_rollover_crosses_year_boundaries() {
        assert_eq!(prev_month(2026, 1), (2025, 12));
        assert_eq!(next_month(2026, 12), (2027, 1));
        assert_eq!(prev_month(2026, 12), (2026, 11));
        assert_eq!(next_month(2026, 1), (2026, 2));
        assert_eq!(prev_month(2026, 0), (2025, 12), "month 0 clamps to January");
        assert_eq!(
            next_month(2026, 13),
            (2027, 1),
            "month 13 clamps to December"
        );
        assert_eq!(prev_month(i32::MIN, 1), (i32::MIN, 12));
        assert_eq!(next_month(i32::MAX, 12), (i32::MAX, 1));
    }

    #[test]
    fn invalid_month_clamps_to_a_full_grid() {
        let january = month_grid(2026, 0);
        assert_eq!(january.month, 1);
        assert_eq!(january.days.len(), 42);
        assert_eq!(january.days.iter().filter(|day| day.in_month).count(), 31);

        let december = month_grid(2026, 13);
        assert_eq!(december.month, 12);
        assert_eq!(december.days.len(), 42);
        assert_eq!(december.days.iter().filter(|day| day.in_month).count(), 31);

        assert_eq!(month_grid(2026, 255).month, 12);
        assert_eq!(month_grid(i32::MAX, 12).days.len(), 42);
    }

    #[test]
    fn today_marker_selects_one_cell_inside_the_grid() {
        let mut grid = month_grid(2026, 12);
        assert_eq!(grid.today, None);
        assert!(!grid.is_today(1));
        assert_eq!(
            grid.select_today(2026, 12, 6),
            Some(6),
            "2026-12-06 is the Sunday of the first row"
        );
        assert_eq!(grid.today, Some(6));
        assert!(grid.is_today(6));
        assert!(!grid.is_today(7));
        assert_eq!(
            grid.days[6],
            MonthDay {
                day: 6,
                in_month: true
            }
        );
        assert_eq!(
            grid.select_today(2026, 11, 30),
            Some(0),
            "a leading adjacent-month padding day can be marked"
        );
        assert_eq!(grid.today, Some(0));
        assert!(!grid.days[0].in_month);
        assert_eq!(
            grid.select_today(2027, 1, 15),
            None,
            "a date outside the six weeks clears the marker"
        );
        assert_eq!(grid.today, None);
        assert_eq!(grid.select_today(2026, 2, 30), None);
        assert_eq!(grid.select_today(2026, 13, 1), None);
        assert_eq!(grid.today, None);
    }
}
