//! Process-independent CPU, memory and battery readings for the System tab.
//!
//! [`SystemSampler`] keeps the previous `GetSystemTimes` counters so CPU use can
//! be derived from two deltas instead of a lifetime average. Memory comes from
//! `GlobalMemoryStatusEx` and the battery from `GetSystemPowerStatus`. The
//! caller decides when to sample: nothing here polls, spawns a thread or keeps a
//! timer, and an unavailable battery field is `None` rather than an error.
#![allow(unsafe_code)]

use std::mem::size_of;

use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::GetSystemTimes;

/// One cumulative CPU counter reading from `GetSystemTimes`, in 100 ns units.
///
/// Kernel time already includes idle time, so the busy share of a delta is
/// `(kernel + user - idle) / (kernel + user)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CpuTimes {
    /// Time spent idle.
    pub idle: u64,
    /// Time spent in kernel mode, including idle time.
    pub kernel: u64,
    /// Time spent in user mode.
    pub user: u64,
}

/// The visible state of the machine at one sample.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SystemSnapshot {
    /// CPU use over the last interval, in percent (`0.0..=100.0`).
    pub cpu_percent: f32,
    /// Physical memory in use, in bytes.
    pub memory_used_bytes: u64,
    /// Installed physical memory, in bytes.
    pub memory_total_bytes: u64,
    /// Battery charge in percent, or `None` when Windows reports no value.
    pub battery_percent: Option<u8>,
    /// Whether the machine is on AC power, or `None` when Windows is unsure.
    pub charging: Option<bool>,
}

/// Reads the machine once per call and remembers the previous CPU counters.
///
/// The first [`sample`](Self::sample) reports `0%` CPU because no interval has
/// elapsed yet; every later call compares against the previous reading.
#[derive(Clone, Debug, Default)]
pub struct SystemSampler {
    previous: Option<CpuTimes>,
}

impl SystemSampler {
    /// Create a sampler with no previous CPU reading.
    #[must_use]
    pub const fn new() -> Self {
        Self { previous: None }
    }

    /// Read CPU, memory and battery once and return the new snapshot.
    ///
    /// The first call reports `0%` CPU. No error is returned: a failed CPU or
    /// memory query leaves those fields at zero, and a failed battery query
    /// leaves the battery fields `None`.
    pub fn sample(&mut self) -> SystemSnapshot {
        let mut cpu = 0.0;
        if let Some(current) = cpu_times() {
            if let Some(previous) = self.previous {
                cpu = cpu_percent(previous, current);
            }
            self.previous = Some(current);
        }
        let (memory_used_bytes, memory_total_bytes) = memory_bytes();
        let (battery_percent, charging) = battery_status();
        SystemSnapshot {
            cpu_percent: cpu,
            memory_used_bytes,
            memory_total_bytes,
            battery_percent,
            charging,
        }
    }
}

/// The busy share of the interval between two CPU readings, in percent.
///
/// Idle, half-busy, fully busy and degenerate intervals all return a value in
/// `0.0..=100.0`. The first sample is the zero-delta case and returns `0.0`.
#[must_use]
pub fn cpu_percent(previous: CpuTimes, current: CpuTimes) -> f32 {
    let idle = current.idle.saturating_sub(previous.idle) as f64;
    let kernel = current.kernel.saturating_sub(previous.kernel) as f64;
    let user = current.user.saturating_sub(previous.user) as f64;
    let total = kernel + user;
    if total <= 0.0 {
        return 0.0;
    }
    let busy = (total - idle) / total * 100.0;
    (busy as f32).clamp(0.0, 100.0)
}

/// Read the cumulative CPU counters, or `None` when `GetSystemTimes` fails.
fn cpu_times() -> Option<CpuTimes> {
    let mut idle = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: all three pointers reference initialised, writable `FILETIME`
    // values owned by this stack frame.
    let succeeded = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
    if succeeded == 0 {
        return None;
    }
    Some(CpuTimes {
        idle: filetime_to_u64(idle),
        kernel: filetime_to_u64(kernel),
        user: filetime_to_u64(user),
    })
}

/// Combine the two `FILETIME` halves into one 64-bit counter.
const fn filetime_to_u64(time: FILETIME) -> u64 {
    ((time.dwHighDateTime as u64) << 32) | time.dwLowDateTime as u64
}

/// Read `(used, total)` physical memory in bytes, or `(0, 0)` on failure.
fn memory_bytes() -> (u64, u64) {
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..MEMORYSTATUSEX::default()
    };
    // SAFETY: `status` is writable and `dwLength` is set to its own size, as
    // `GlobalMemoryStatusEx` requires.
    let succeeded = unsafe { GlobalMemoryStatusEx(&mut status) };
    if succeeded == 0 {
        return (0, 0);
    }
    (
        status.ullTotalPhys.saturating_sub(status.ullAvailPhys),
        status.ullTotalPhys,
    )
}

/// Read the battery charge and AC state, with `None` for unknown values.
///
/// The collapsed iOS bar calls this on the clock's minute wake; it never polls.
pub fn battery() -> (Option<u8>, Option<bool>) {
    battery_status()
}

/// Read the battery charge and AC state, with `None` for unknown values.
fn battery_status() -> (Option<u8>, Option<bool>) {
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: `status` is an initialised, writable `SYSTEM_POWER_STATUS`.
    let succeeded = unsafe { GetSystemPowerStatus(&mut status) };
    if succeeded == 0 {
        return (None, None);
    }
    // Windows uses 255 for "unknown percentage"; a real charge is 0..=100.
    let percent = (status.BatteryLifePercent <= 100).then_some(status.BatteryLifePercent);
    let charging = match status.ACLineStatus {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    };
    (percent, charging)
}
#[cfg(test)]
mod tests {
    use super::*;

    fn times(idle: u64, kernel: u64, user: u64) -> CpuTimes {
        CpuTimes { idle, kernel, user }
    }

    #[test]
    fn first_sample_with_no_elapsed_time_is_zero() {
        assert_eq!(cpu_percent(CpuTimes::default(), CpuTimes::default()), 0.0);
        // The sampler starts with no previous reading, so its contract is the
        // same zero-delta case.
        assert_eq!(SystemSampler::new().previous, None);
    }

    #[test]
    fn fully_idle_cpu_is_zero_percent() {
        let previous = times(0, 0, 0);
        let current = times(100, 100, 0);
        assert_eq!(cpu_percent(previous, current), 0.0);
    }

    #[test]
    fn half_busy_cpu_is_fifty_percent() {
        let previous = times(100, 100, 50);
        let current = times(150, 150, 100);
        assert_eq!(cpu_percent(previous, current), 50.0);
    }

    #[test]
    fn fully_busy_cpu_is_one_hundred_percent() {
        let previous = times(0, 0, 0);
        let current = times(0, 100, 100);
        assert_eq!(cpu_percent(previous, current), 100.0);
    }

    #[test]
    fn cpu_percent_clamps_out_of_range_intervals() {
        // Idle cannot exceed kernel time in a real reading, but a stale or
        // reordered counter must never produce a negative or overflowing value.
        assert_eq!(cpu_percent(times(0, 0, 0), times(150, 100, 0)), 0.0);
        assert_eq!(cpu_percent(times(100, 100, 0), times(100, 100, 0)), 0.0);
    }

    #[test]
    fn filetime_halves_combine() {
        let time = FILETIME {
            dwLowDateTime: 0x89AB_CDEF,
            dwHighDateTime: 0x0123_4567,
        };
        assert_eq!(filetime_to_u64(time), 0x0123_4567_89AB_CDEF);
    }
}
