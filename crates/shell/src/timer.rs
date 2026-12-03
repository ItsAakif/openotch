//! The 25 minute timer shown in the open panel.
//!
//! The timer keeps only what it needs to stay pure: the whole seconds it last
//! showed, whether it is running, the clock instant the run started at, and the
//! fraction of a second left at that instant. Start, pause, resume and reset are
//! then ordinary state transitions fed by Rune's logical clock, with no timer
//! thread and no wall-clock reads.

/// The default timer length, 25 minutes, in seconds.
const DEFAULT_SECS: u32 = 25 * 60;

/// A 25 minute countdown driven by Rune's logical clock.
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
}

impl Default for TimerState {
    fn default() -> Self {
        Self {
            remaining_secs: DEFAULT_SECS,
            running: false,
            started_at: None,
            remaining_at_start: f64::from(DEFAULT_SECS),
        }
    }
}

impl TimerState {
    /// Start a paused timer, or pause a running one at the current clock time.
    pub fn toggle(&mut self, now: f64) {
        if self.running {
            self.pause(now);
        } else {
            self.started_at = Some(now);
            self.running = true;
        }
    }

    /// Stop the timer and return it to a paused 25:00.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Apply the clock time and report whether the visible countdown changed.
    ///
    /// Only a running timer changes. Whole seconds are rounded up so `25:00`
    /// stays on screen for the first full second; the countdown stops at `00:00`
    /// and never goes negative.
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
            changed = true;
        }
        changed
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
        assert_eq!(timer.remaining_secs(), 1500);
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
        assert_eq!(timer.started_at, None);
        assert_eq!(timer.remaining_secs(), 1500);
        assert_eq!(timer.label(), "25:00");

        // A reset timer does not change until started again.
        assert!(!timer.tick(1000.0));
        assert_eq!(timer.label(), "25:00");
    }

    #[test]
    fn tick_clamps_at_zero_and_stops() {
        let mut timer = TimerState::default();
        timer.toggle(0.0);

        assert!(timer.tick(1500.0));
        assert_eq!(timer.remaining_secs(), 0);
        assert_eq!(timer.label(), "00:00");
        assert!(!timer.is_running());

        // A stopped timer never goes negative or changes again.
        assert!(!timer.tick(2000.0));
        assert_eq!(timer.remaining_secs(), 0);
        assert_eq!(timer.label(), "00:00");
    }
}
