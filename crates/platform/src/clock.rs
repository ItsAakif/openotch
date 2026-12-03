//! Local wall-clock reads and 12-hour formatting for the collapsed bar.

use chrono::{Local, Timelike};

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
}
