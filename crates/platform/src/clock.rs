//! Local wall-clock reads and 12-hour formatting for the collapsed bar.

use chrono::{Datelike, Local, Timelike};

/// The current local wall-clock time as `(hour, minute, second)`, 24-hour.
///
/// Seconds are returned so callers can align the next wake to the minute
/// boundary instead of polling every second.
pub fn now_hms() -> (u8, u8, u8) {
    let now = Local::now();
    (now.hour() as u8, now.minute() as u8, now.second() as u8)
}

/// Format a 24-hour `hour:minute` as 12-hour text with no leading hour zero.
///
/// `00:05` becomes `12:05`, `09:41` becomes `9:41`, and `13:07` becomes
/// `1:07`. Midnight and noon both render as `12`.
pub fn format_hhmm(hour: u8, minute: u8) -> String {
    let hour12 = match hour % 12 {
        0 => 12,
        hour => hour,
    };
    format!("{hour12}:{minute:02}")
}

/// Format a 24-hour `hour:minute` as 12-hour text with an `AM`/`PM` suffix.
///
/// The iOS collapsed bar and clock face use this label; `00` and `12` both read
/// as 12, and the suffix follows the 24-hour hour.
pub fn format_hm_ampm(hour: u8, minute: u8) -> String {
    let suffix = if hour < 12 { "AM" } else { "PM" };
    format!("{} {suffix}", format_hhmm(hour, minute))
}

/// The local date as `Weekday, Month D`, e.g. `Sunday, December 6`.
///
/// The shell stores this label; the view never formats a date itself, so a
/// headless snapshot stays deterministic.
pub fn today_label() -> String {
    let now = Local::now();
    format!("{}, {} {}", now.format("%A"), now.format("%B"), now.day())
}

/// Format Unix seconds as a local `YYYY-MM-DD HH:MM` minute stamp.
///
/// Formats a stored timestamp such as `IndexStatus::last_saved_unix`; it never
/// reads the current clock. Returns `None` when `unix_secs` is outside
/// chrono's representable range.
pub fn format_unix_minute(unix_secs: u64) -> Option<String> {
    let secs = i64::try_from(unix_secs).ok()?;
    let utc = chrono::DateTime::from_timestamp(secs, 0)?;
    Some(
        utc.with_timezone(&Local)
            .format("%Y-%m-%d %H:%M")
            .to_string(),
    )
}

/// The current local date as `(year, month, day)`, with `month` in `1..=12`.
///
/// The shell stores this structured date so views never call the clock; the
/// calendar marks today from the stored triple with
/// `calendar::MonthGrid::select_today`.
pub fn today_ymd() -> (i32, u8, u8) {
    let now = Local::now();
    (now.year(), now.month() as u8, now.day() as u8)
}

/// The current local wall-clock time as Unix seconds since the epoch.
///
/// The shell stores this value in the bar state so Start's relative times and
/// the New chip never read a clock from the view.
pub fn now_unix_secs() -> u64 {
    u64::try_from(Local::now().timestamp()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midnight_renders_as_twelve() {
        assert_eq!(format_hhmm(0, 5), "12:05");
        assert_eq!(format_hhmm(0, 0), "12:00");
    }

    #[test]
    fn morning_has_no_leading_hour_zero() {
        assert_eq!(format_hhmm(9, 41), "9:41");
    }

    #[test]
    fn noon_renders_as_twelve() {
        assert_eq!(format_hhmm(12, 0), "12:00");
    }

    #[test]
    fn evening_is_pm_without_a_leading_hour_zero() {
        assert_eq!(format_hhmm(13, 7), "1:07");
        assert_eq!(format_hhmm(23, 59), "11:59");
    }

    #[test]
    fn today_ymd_is_a_valid_local_calendar_date() {
        let (year, month, day) = today_ymd();
        assert!((2000..=9999).contains(&year), "unexpected year {year}");
        assert!((1..=12).contains(&month), "month {month} is out of range");
        let max_day = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 => 29,
            _ => 0,
        };
        assert!(
            (1..=max_day).contains(&day),
            "day {day} is out of range for {year}-{month}"
        );
    }

    #[test]
    fn unix_seconds_are_after_the_calendar_floor() {
        assert!(now_unix_secs() > 1_700_000_000);
    }

    #[test]
    fn unix_minute_stamp_is_bounded_and_formatted() {
        let stamp = format_unix_minute(0).expect("epoch formats");
        assert_eq!(stamp.len(), 16, "YYYY-MM-DD HH:MM: {stamp}");
        assert!(stamp.contains(':'), "{stamp}");
        assert_eq!(format_unix_minute(u64::MAX), None, "out-of-range is None");
    }

    #[test]
    fn am_pm_suffix_follows_the_24_hour() {
        assert_eq!(format_hm_ampm(9, 41), "9:41 AM");
        assert_eq!(format_hm_ampm(0, 5), "12:05 AM");
        assert_eq!(format_hm_ampm(12, 0), "12:00 PM");
        assert_eq!(format_hm_ampm(17, 25), "5:25 PM");
        assert_eq!(format_hm_ampm(23, 59), "11:59 PM");
    }
}
