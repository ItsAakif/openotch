//! Deterministic tests for the pure relative-time helper.

use super::time::relative_time;

const NOW: i64 = 1_800_000_000;

#[test]
fn relative_time_formats_the_design_examples() {
    assert_eq!(relative_time(NOW, NOW), "Just now");
    assert_eq!(relative_time(NOW, NOW - 12 * 60), "12 min ago");
    assert_eq!(relative_time(NOW, NOW - 2 * 3_600), "2 h ago");
    assert_eq!(relative_time(NOW, NOW - 26 * 3_600), "Yesterday");
    assert_eq!(relative_time(NOW, NOW - 3 * 86_400), "3 d ago");
}

#[test]
fn relative_time_treats_future_timestamps_as_now() {
    assert_eq!(relative_time(NOW, NOW + 1), "Just now");
    assert_eq!(relative_time(NOW, NOW + 86_400), "Just now");
    assert_eq!(relative_time(i64::MIN, i64::MIN), "Just now");
}

#[test]
fn relative_time_hits_each_boundary_once() {
    assert_eq!(relative_time(NOW, NOW - 59), "Just now", "under a minute");
    assert_eq!(relative_time(NOW, NOW - 60), "1 min ago");
    assert_eq!(relative_time(NOW, NOW - 3_599), "59 min ago");
    assert_eq!(relative_time(NOW, NOW - 3_600), "1 h ago");
    assert_eq!(relative_time(NOW, NOW - 86_399), "23 h ago");
    assert_eq!(relative_time(NOW, NOW - 86_400), "Yesterday");
    assert_eq!(relative_time(NOW, NOW - 172_799), "Yesterday");
    assert_eq!(relative_time(NOW, NOW - 172_800), "2 d ago");
    assert_eq!(relative_time(NOW, NOW - 30 * 86_400), "30 d ago");
}
