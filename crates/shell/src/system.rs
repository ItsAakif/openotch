//! The CPU, memory and battery state shown in the open panel's System tab.
//!
//! [`SystemState`] owns the platform [`SystemSampler`], so the panel samples
//! only while this tab is visible. The view reads labels and performs no I/O;
//! before the first sample the state is the deterministic zero/unknown default.

use openotch_platform::system::{SystemSampler, SystemSnapshot};

/// Bytes in one gibibyte, the unit the design uses for the memory row.
const BYTES_PER_GIB: f64 = 1024.0 * 1024.0 * 1024.0;

/// The visible system snapshot and the sampler behind the next reading.
#[derive(Clone, Debug, Default)]
pub struct SystemState {
    /// The last sampled values; zero/unknown until the first sample.
    pub snapshot: SystemSnapshot,
    /// Previous CPU counters used to derive the next percentage.
    pub sampler: SystemSampler,
    /// Whether a live sample has been taken since this state was created.
    pub has_sample: bool,
}

impl SystemState {
    /// Take one sample and report whether anything visible changed.
    ///
    /// The caller decides the cadence: the shell calls this at most once per
    /// second only while the System tab is open. It never touches the disk,
    /// network or a worker thread.
    pub fn sample(&mut self) -> bool {
        let next = self.sampler.sample();
        let changed = !self.has_sample || next != self.snapshot;
        self.snapshot = next;
        self.has_sample = true;
        changed
    }

    /// The CPU row value, e.g. `42%`.
    #[must_use]
    pub fn cpu_label(&self) -> String {
        format_cpu(self.snapshot.cpu_percent)
    }

    /// The memory row value, e.g. `8.2 / 15.9 GB`.
    #[must_use]
    pub fn memory_label(&self) -> String {
        format_memory(
            self.snapshot.memory_used_bytes,
            self.snapshot.memory_total_bytes,
        )
    }

    /// The battery row value, e.g. `87% charging`, `Plugged in` or `No battery`.
    #[must_use]
    pub fn battery_label(&self) -> String {
        format_battery(self.snapshot.battery_percent, self.snapshot.charging)
    }
}

/// Format a CPU percentage as a whole number with a per-cent sign.
fn format_cpu(percent: f32) -> String {
    format!("{:.0}%", percent.clamp(0.0, 100.0))
}

/// Format used and total memory as gibibytes with one decimal.
fn format_memory(used_bytes: u64, total_bytes: u64) -> String {
    format!(
        "{:.1} / {:.1} GB",
        used_bytes as f64 / BYTES_PER_GIB,
        total_bytes as f64 / BYTES_PER_GIB
    )
}

/// Format the battery charge and AC state as one honest row value.
fn format_battery(percent: Option<u8>, charging: Option<bool>) -> String {
    match (percent, charging) {
        (Some(percent), Some(true)) => format!("{percent}% charging"),
        (Some(percent), _) => format!("{percent}%"),
        (None, Some(true)) => String::from("Plugged in"),
        (None, _) => String::from("No battery"),
    }
}

/// Format the battery charge and AC state for the Quick Settings status strip.
///
/// Percent on AC power reads `87% - Plugged in`; other percent states reuse
/// [`format_battery`], and an unreadable charge with no AC answer reads
/// `Battery unavailable` instead of claiming there is no battery.
pub(crate) fn format_battery_status(percent: Option<u8>, charging: Option<bool>) -> String {
    match (percent, charging) {
        (Some(percent), Some(true)) => format!("{percent}% - Plugged in"),
        (Some(percent), flag) => format_battery(Some(percent), flag),
        (None, Some(true)) => format_battery(None, Some(true)),
        (None, Some(false)) => format_battery(None, Some(false)),
        (None, None) => String::from("Battery unavailable"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battery_formats_every_state() {
        assert_eq!(format_battery(Some(87), Some(true)), "87% charging");
        assert_eq!(format_battery(Some(87), Some(false)), "87%");
        assert_eq!(format_battery(Some(87), None), "87%");
        assert_eq!(format_battery(None, Some(true)), "Plugged in");
        assert_eq!(format_battery(None, Some(false)), "No battery");
        assert_eq!(format_battery(None, None), "No battery");
    }

    #[test]
    fn status_battery_formats_plugged_percent_and_unavailable() {
        assert_eq!(
            format_battery_status(Some(100), Some(true)),
            "100% - Plugged in"
        );
        assert_eq!(format_battery_status(Some(31), Some(false)), "31%");
        assert_eq!(format_battery_status(Some(31), None), "31%");
        assert_eq!(format_battery_status(None, Some(true)), "Plugged in");
        assert_eq!(format_battery_status(None, Some(false)), "No battery");
        assert_eq!(format_battery_status(None, None), "Battery unavailable");
    }

    #[test]
    fn default_is_zero_and_unknown_until_sampled() {
        let state = SystemState::default();
        assert!(!state.has_sample);
        assert_eq!(state.snapshot, SystemSnapshot::default());
        assert_eq!(state.cpu_label(), "0%");
        assert_eq!(state.memory_label(), "0.0 / 0.0 GB");
        assert_eq!(state.battery_label(), "No battery");
    }

    #[test]
    fn memory_uses_gibibytes_with_one_decimal() {
        let gib = BYTES_PER_GIB as u64;
        assert_eq!(format_memory(0, 0), "0.0 / 0.0 GB");
        assert_eq!(format_memory(8 * gib, 16 * gib), "8.0 / 16.0 GB");
        assert_eq!(format_memory(gib / 2, 16 * gib), "0.5 / 16.0 GB");
    }

    #[test]
    fn cpu_rounds_and_clamps() {
        assert_eq!(format_cpu(0.0), "0%");
        assert_eq!(format_cpu(42.4), "42%");
        assert_eq!(format_cpu(99.6), "100%");
        assert_eq!(format_cpu(120.0), "100%");
        assert_eq!(format_cpu(-5.0), "0%");
    }
}
