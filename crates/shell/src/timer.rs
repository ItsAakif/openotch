//! The configurable focus countdown shown in the open panel and collapsed bar.
//!
//! The timer keeps only what it needs to stay pure: the whole seconds it last
//! showed, whether it is running, the clock instant the run started at, the
//! fraction of a second left at that instant, and the configured duration.
//! Start, pause, resume, reset, duration edits and completion are ordinary
//! state transitions fed by Rune's logical clock, with no timer thread and no
//! wall-clock reads.

use std::time::Duration;

/// Default timer length, 25 minutes, in seconds.
pub const DEFAULT_TIMER_DURATION_SECS: u32 = 25 * 60;

/// Shortest configurable timer length, one minute, in seconds.
pub const MIN_TIMER_DURATION_SECS: u32 = 60;

/// Longest configurable timer length, 180 minutes, in seconds.
pub const MAX_TIMER_DURATION_SECS: u32 = 180 * 60;

/// Step applied by the minus and plus duration controls, in seconds.
pub const TIMER_DURATION_STEP_SECS: u32 = 60;

const MIN_MINUTES: u32 = MIN_TIMER_DURATION_SECS / 60;
const MAX_MINUTES: u32 = MAX_TIMER_DURATION_SECS / 60;

/// Clamp a duration to whole minutes in `1..=180`, rounding to the nearest minute.
#[must_use]
pub fn clamp_timer_duration_secs(secs: u32) -> u32 {
    let minutes = (secs.saturating_add(TIMER_DURATION_STEP_SECS / 2) / TIMER_DURATION_STEP_SECS)
        .clamp(MIN_MINUTES, MAX_MINUTES);
    minutes * TIMER_DURATION_STEP_SECS
}

/// A configurable focus countdown driven by Rune's logical clock.
#[derive(Clone, Debug, PartialEq)]
pub struct TimerState {
    /// Whole seconds left, as last shown.
    pub remaining_secs: u32,
    /// Whether the countdown is running.
    pub running: bool,
    /// Clock time when the current run started; `None` while paused.
    pub started_at: Option<f64>,
    /// Seconds left when the current run started, kept fractional so a resume
    /// loses no time.
    pub remaining_at_start: f64,
    /// Configured countdown length in whole seconds, always one to 180 minutes.
    pub duration_secs: u32,
    /// Whether the last run reached zero and has not been reset or restarted.
    finished: bool,
    /// Whether completion has not yet been reported to the shell poll.
    just_finished: bool,
}

impl Default for TimerState {
    fn default() -> Self {
        Self {
            remaining_secs: DEFAULT_TIMER_DURATION_SECS,
            running: false,
            started_at: None,
            remaining_at_start: f64::from(DEFAULT_TIMER_DURATION_SECS),
            duration_secs: DEFAULT_TIMER_DURATION_SECS,
            finished: false,
            just_finished: false,
        }
    }
}

impl TimerState {
    /// Start a paused timer, or pause a running one at the current clock time.
    ///
    /// Starting a timer that reached zero restarts it from the configured
    /// duration.
    pub fn toggle(&mut self, now: f64) {
        if self.running {
            self.pause(now);
            return;
        }
        if self.finished || self.remaining_secs == 0 {
            self.restart();
        }
        self.started_at = Some(now);
        self.running = true;
        self.finished = false;
        self.just_finished = false;
    }

    /// Stop the timer and return it to a paused state at the configured duration.
    pub fn reset(&mut self) {
        self.restart();
    }

    /// Change the configured duration, clamped to whole minutes in `1..=180`.
    ///
    /// The countdown resets to the new duration and pauses. Returns whether
    /// anything visible changed, so restoring the persisted value at startup
    /// is a no-op.
    pub fn set_duration(&mut self, secs: u32) -> bool {
        let duration = clamp_timer_duration_secs(secs);
        let changed = self.duration_secs != duration
            || self.remaining_secs != duration
            || self.running
            || self.finished
            || self.started_at.is_some()
            || self.remaining_at_start != f64::from(duration);
        self.duration_secs = duration;
        self.restart();
        changed
    }

    /// Add `delta` minutes to the configured duration, clamped to `1..=180`.
    pub fn add_minutes(&mut self, delta: i32) -> bool {
        let current = i64::from(self.duration_secs / TIMER_DURATION_STEP_SECS);
        let next =
            (current + i64::from(delta)).clamp(i64::from(MIN_MINUTES), i64::from(MAX_MINUTES));
        let next_secs = u32::try_from(next).map_or(MAX_TIMER_DURATION_SECS, |minutes| {
            minutes.saturating_mul(TIMER_DURATION_STEP_SECS)
        });
        self.set_duration(next_secs)
    }

    /// Apply the clock time and report whether the visible countdown changed.
    ///
    /// Only a running timer changes. Whole seconds are rounded up so `25:00`
    /// stays on screen for the first full second; the countdown stops at `00:00`
    /// and never goes negative. Reaching zero marks the timer finished once.
    pub fn tick(&mut self, now: f64) -> bool {
        if !self.running {
            return false;
        }
        let remaining = self.remaining(now);
        let secs = remaining.ceil() as u32;
        let mut changed = secs != self.remaining_secs;
        self.remaining_secs = secs;
        if remaining <= 0.0 {
            self.running = false;
            self.started_at = None;
            self.remaining_at_start = 0.0;
            if !self.finished {
                self.finished = true;
                self.just_finished = true;
            }
            changed = true;
        }
        changed
    }

    /// Whether the countdown reached zero and has not been reset or restarted.
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.finished
    }

    /// Take the one-shot completion signal produced by reaching zero.
    pub fn take_just_finished(&mut self) -> bool {
        std::mem::take(&mut self.just_finished)
    }

    /// The countdown text, `mm:ss`, for the whole seconds left.
    #[must_use]
    pub fn label(&self) -> String {
        format_mmss(self.remaining_secs)
    }

    /// Whether the countdown is running.
    #[must_use]
    pub fn is_running(&self) -> bool {
        self.running
    }

    /// Whole seconds left, as last shown.
    #[must_use]
    pub fn remaining_secs(&self) -> u32 {
        self.remaining_secs
    }

    /// The configured duration in whole seconds.
    #[must_use]
    pub fn duration_secs(&self) -> u32 {
        self.duration_secs
    }

    /// Delay until the visible countdown next changes, or `None` while paused.
    ///
    /// The label rounds up, so it changes when the fraction crosses an integer:
    /// wake then, not on a fixed one-second grid.
    #[must_use]
    pub fn next_tick_in(&self, now: f64) -> Option<Duration> {
        if !self.running {
            return None;
        }
        let started_at = self.started_at?;
        let remaining = (self.remaining_at_start - (now - started_at)).max(0.0);
        let seconds = if remaining > 0.0 {
            remaining - (remaining.ceil() - 1.0)
        } else {
            0.0
        };
        Some(Duration::from_secs_f64(seconds.max(0.001)))
    }

    /// Seconds left at `now`, clamped at zero.
    fn remaining(&self, now: f64) -> f64 {
        let elapsed = self
            .started_at
            .map_or(0.0, |started_at| (now - started_at).max(0.0));
        (self.remaining_at_start - elapsed).max(0.0)
    }

    /// Pause at `now`, keeping the fractional remainder for an exact resume.
    fn pause(&mut self, now: f64) {
        let remaining = self.remaining(now);
        self.remaining_secs = remaining.ceil() as u32;
        self.remaining_at_start = remaining;
        self.started_at = None;
        self.running = false;
    }

    /// Return to a paused countdown at the configured duration.
    fn restart(&mut self) {
        self.remaining_secs = self.duration_secs;
        self.remaining_at_start = f64::from(self.duration_secs);
        self.running = false;
        self.started_at = None;
        self.finished = false;
        self.just_finished = false;
    }
}

/// Format whole seconds as `mm:ss`, e.g. `1500` as `25:00`.
#[must_use]
pub fn format_mmss(seconds: u32) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_mmss_pads_minutes_and_seconds() {
        assert_eq!(format_mmss(1500), "25:00");
        assert_eq!(format_mmss(300), "05:00");
        assert_eq!(format_mmss(0), "00:00");
        assert_eq!(format_mmss(59), "00:59");
        assert_eq!(format_mmss(3599), "59:59");
    }

    #[test]
    fn default_is_a_paused_25_minutes() {
        let timer = TimerState::default();
        assert!(!timer.is_running());
        assert!(!timer.is_finished());
        assert_eq!(timer.remaining_secs(), 1500);
        assert_eq!(timer.duration_secs(), 1500);
        assert_eq!(timer.started_at, None);
        assert_eq!(timer.remaining_at_start, 1500.0);
        assert_eq!(timer.label(), "25:00");
    }

    #[test]
    fn start_tick_pause_and_resume_keep_the_remainder() {
        let mut timer = TimerState::default();

        timer.toggle(10.0);
        assert!(timer.is_running());
        assert_eq!(timer.started_at, Some(10.0));
        assert_eq!(timer.remaining_at_start, 1500.0);

        // Half a second stays on 25:00: whole seconds round up.
        assert!(!timer.tick(10.5));
        assert_eq!(timer.label(), "25:00");

        // The first whole second takes the label to 24:59.
        assert!(timer.tick(11.0));
        assert_eq!(timer.remaining_secs(), 1499);
        assert_eq!(timer.label(), "24:59");

        // Pause at 11.25 keeps 1498.75 seconds for an exact resume.
        timer.toggle(11.25);
        assert!(!timer.is_running());
        assert_eq!(timer.started_at, None);
        assert!((timer.remaining_at_start - 1498.75).abs() < 1e-9);
        assert_eq!(timer.label(), "24:59");

        // A paused timer ignores the clock.
        assert!(!timer.tick(30.0));
        assert_eq!(timer.label(), "24:59");

        // Resuming at 20.0 and stepping 0.75 s lands exactly on 1498.0.
        timer.toggle(20.0);
        assert!(timer.is_running());
        assert!(timer.tick(20.75));
        assert_eq!(timer.remaining_secs(), 1498);
        assert_eq!(timer.label(), "24:58");
    }

    #[test]
    fn reset_returns_to_a_paused_25_minutes() {
        let mut timer = TimerState::default();
        timer.toggle(0.0);
        timer.tick(60.0);
        assert_ne!(timer.label(), "25:00");

        timer.reset();
        assert!(!timer.is_running());
        assert!(!timer.is_finished());
        assert_eq!(timer.started_at, None);
        assert_eq!(timer.remaining_secs(), 1500);
        assert_eq!(timer.label(), "25:00");

        // A reset timer does not change until started again.
        assert!(!timer.tick(1000.0));
        assert_eq!(timer.label(), "25:00");
    }

    #[test]
    fn tick_clamps_at_zero_stops_and_signals_completion_once() {
        let mut timer = TimerState::default();
        timer.toggle(0.0);

        assert!(timer.tick(1500.0));
        assert_eq!(timer.remaining_secs(), 0);
        assert_eq!(timer.label(), "00:00");
        assert!(!timer.is_running());
        assert!(timer.is_finished());
        assert!(timer.take_just_finished(), "completion fires once");
        assert!(!timer.take_just_finished(), "completion is not repeated");

        // A stopped timer never goes negative or changes again.
        assert!(!timer.tick(2000.0));
        assert_eq!(timer.remaining_secs(), 0);
        assert_eq!(timer.label(), "00:00");
        assert!(!timer.take_just_finished());
    }

    #[test]
    fn durations_round_to_whole_minutes_and_clamp_to_180() {
        assert_eq!(clamp_timer_duration_secs(0), 60);
        assert_eq!(clamp_timer_duration_secs(29), 60);
        assert_eq!(clamp_timer_duration_secs(30), 60);
        assert_eq!(clamp_timer_duration_secs(89), 60);
        assert_eq!(clamp_timer_duration_secs(90), 120);
        assert_eq!(clamp_timer_duration_secs(1500), 1500);
        assert_eq!(clamp_timer_duration_secs(10_800), 10_800);
        assert_eq!(clamp_timer_duration_secs(10_830), 10_800);
        assert_eq!(clamp_timer_duration_secs(u32::MAX), 10_800);
    }

    #[test]
    fn set_duration_and_add_minutes_reset_paused_and_clamp() {
        let mut timer = TimerState::default();
        assert!(timer.set_duration(300));
        assert_eq!(timer.duration_secs(), 300);
        assert_eq!(timer.remaining_secs(), 300);
        assert_eq!(timer.label(), "05:00");
        assert!(!timer.is_running());
        assert!(
            !timer.set_duration(300),
            "restoring the same value is a no-op"
        );

        assert!(timer.add_minutes(2));
        assert_eq!(timer.duration_secs(), 420);
        assert_eq!(timer.remaining_secs(), 420);
        assert_eq!(timer.label(), "07:00");

        assert!(timer.set_duration(1));
        assert_eq!(timer.duration_secs(), MIN_TIMER_DURATION_SECS);
        assert_eq!(timer.label(), "01:00");
        assert!(!timer.add_minutes(-1), "the lower bound clamps");
        assert_eq!(timer.duration_secs(), MIN_TIMER_DURATION_SECS);

        assert!(timer.set_duration(u32::MAX));
        assert_eq!(timer.duration_secs(), MAX_TIMER_DURATION_SECS);
        assert_eq!(timer.label(), "180:00");
        assert!(!timer.add_minutes(5), "the upper bound clamps");
        assert_eq!(timer.duration_secs(), MAX_TIMER_DURATION_SECS);
    }

    #[test]
    fn custom_duration_runs_resets_and_restarts_from_the_new_length() {
        let mut timer = TimerState::default();
        timer.set_duration(5 * 60);
        timer.toggle(0.0);
        assert!(timer.tick(60.0));
        assert_eq!(timer.label(), "04:00");
        assert!(timer.tick(120.0));
        assert_eq!(timer.label(), "03:00");
        assert!(!timer.take_just_finished());

        timer.reset();
        assert!(!timer.is_running());
        assert_eq!(timer.label(), "05:00");
        assert_eq!(timer.remaining_secs(), 300);

        // A running timer restarted by a duration change resets paused.
        timer.toggle(200.0);
        assert!(timer.tick(260.0));
        assert!(timer.set_duration(120));
        assert!(!timer.is_running());
        assert_eq!(timer.label(), "02:00");

        // Finish the two-minute timer, then Start restarts it in full.
        timer.toggle(300.0);
        assert!(timer.tick(420.0));
        assert!(timer.is_finished());
        assert!(timer.take_just_finished());
        timer.toggle(500.0);
        assert!(timer.is_running());
        assert!(!timer.is_finished());
        assert_eq!(timer.label(), "02:00");
    }

    #[test]
    fn next_tick_in_follows_the_fractional_boundary() {
        let mut timer = TimerState::default();
        assert_eq!(timer.next_tick_in(0.0), None);
        timer.toggle(10.0);
        let wait = timer.next_tick_in(10.5).expect("a running timer wakes");
        assert!((wait.as_secs_f64() - 0.5).abs() < 1e-6, "{wait:?}");
        let wait = timer.next_tick_in(11.0).expect("a running timer wakes");
        assert!((wait.as_secs_f64() - 1.0).abs() < 1e-6, "{wait:?}");
        timer.reset();
        assert_eq!(timer.next_tick_in(12.0), None);
    }
}
