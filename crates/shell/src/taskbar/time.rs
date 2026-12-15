//! Pure relative-time formatting for Start's Recommended rows.
//!
//! The caller supplies both Unix timestamps, so this module never reads the
//! system clock and its tests are deterministic.

/// Formats how long ago `then` happened relative to `now`, in Unix seconds.
///
/// A future timestamp (`then > now`) reads "Just now", matching the design's
/// <= now rule. Under a minute is "Just now"; under an hour is "N min ago";
/// under a day is "N h ago"; under two days is "Yesterday"; otherwise "N d
/// ago".
///
/// # Examples
///
/// ```
/// use openotch_shell::taskbar::relative_time;
/// assert_eq!(relative_time(1_000, 1_000), "Just now");
/// assert_eq!(relative_time(1_720, 1_000), "12 min ago");
/// ```
/// Seconds in one minute.
const SECONDS_PER_MINUTE: i64 = 60;
/// Seconds in one hour.
const SECONDS_PER_HOUR: i64 = 60 * SECONDS_PER_MINUTE;
/// Seconds in one day.
const SECONDS_PER_DAY: i64 = 24 * SECONDS_PER_HOUR;
/// Elapsed seconds at which "Yesterday" becomes "N d ago".
const YESTERDAY_SPAN: i64 = 2 * SECONDS_PER_DAY;

#[must_use]
pub fn relative_time(now: i64, then: i64) -> String {
    let elapsed = now.saturating_sub(then);
    if elapsed < SECONDS_PER_MINUTE {
        return String::from("Just now");
    }
    if elapsed < SECONDS_PER_HOUR {
        return format!("{} min ago", elapsed / SECONDS_PER_MINUTE);
    }
    if elapsed < SECONDS_PER_DAY {
        return format!("{} h ago", elapsed / SECONDS_PER_HOUR);
    }
    if elapsed < YESTERDAY_SPAN {
        return String::from("Yesterday");
    }
    format!("{} d ago", elapsed / SECONDS_PER_DAY)
}
