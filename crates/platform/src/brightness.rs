//! Display brightness for the Controls tab.
//!
//! One worker thread blocks on the command channel and enumerates the primary
//! monitor's physical outputs per command (cheap, at most once a second). The
//! first output whose DDC/CI brightness can be read supplies the percentage;
//! `SetPercent` writes the mapped device value and sends the value the device
//! reports afterwards. A display that never answers returns `supported: false`
//! with an honest reason instead of pretending to be at 100%. The worker never
//! polls on its own and exits when the command channel closes.
#![allow(unsafe_code)]

use std::fmt;
use std::sync::mpsc::{self, Receiver, Sender};

use windows_sys::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
    GetPhysicalMonitorsFromHMONITOR, PHYSICAL_MONITOR, SetMonitorBrightness,
};
use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::Graphics::Gdi::{MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint};

/// Highest representable brightness percentage.
const MAX_PERCENT: u8 = 100;
/// The one honest reason shown when no physical monitor exposes brightness.
const UNSUPPORTED_REASON: &str = "This display does not expose brightness";

/// A request handled by the brightness worker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrightnessCommand {
    /// Re-read the display brightness and send a snapshot.
    Refresh,
    /// Set the display brightness to a whole percentage, clamped to the device range.
    SetPercent(u8),
}

/// One observable state of the display brightness.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrightnessSnapshot {
    /// The current brightness in whole percent, when a display answered.
    pub percent: Option<u8>,
    /// Whether a physical monitor exposed a readable brightness range.
    pub supported: bool,
    /// Why brightness is unavailable, when [`Self::supported`] is false.
    pub reason: Option<String>,
}

impl BrightnessSnapshot {
    /// The honest, silent "nothing read yet" snapshot.
    ///
    /// Headless scenes start here: it claims no support and carries no reason,
    /// so the existing dashed placeholder renders unchanged.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            percent: None,
            supported: false,
            reason: None,
        }
    }

    /// The honest "no display answers" snapshot with the user-facing reason.
    #[must_use]
    pub fn unsupported() -> Self {
        Self {
            percent: None,
            supported: false,
            reason: Some(String::from(UNSUPPORTED_REASON)),
        }
    }
}

/// Why the brightness worker could not start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrightnessError {
    /// The worker thread could not be spawned.
    Spawn,
    /// A monitor enumeration or brightness call failed.
    Runtime(String),
}

impl fmt::Display for BrightnessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn => f.write_str("brightness worker thread could not start"),
            Self::Runtime(reason) => write!(f, "brightness display unavailable: {reason}"),
        }
    }
}

impl std::error::Error for BrightnessError {}

/// Starts the display brightness worker.
#[derive(Clone, Copy, Debug, Default)]
pub struct BrightnessService;

impl BrightnessService {
    /// Start the worker thread and return its command and snapshot channels.
    ///
    /// The snapshot channel receives one message per command, including an
    /// unsupported snapshot when no physical monitor exposes brightness. The
    /// worker stops when the command sender is dropped.
    ///
    /// # Errors
    ///
    /// Returns [`BrightnessError::Spawn`] when the worker thread cannot be created.
    pub fn start()
    -> Result<(Sender<BrightnessCommand>, Receiver<BrightnessSnapshot>), BrightnessError> {
        let (command_tx, command_rx) = mpsc::channel();
        let (snapshot_tx, snapshot_rx) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name(String::from("openotch-brightness"))
            .spawn(move || run(command_rx, snapshot_tx));
        if spawned.is_err() {
            return Err(BrightnessError::Spawn);
        }
        // The join handle is dropped on purpose: the worker owns the monitor
        // handles for the process lifetime and is stopped by dropping the
        // command sender.
        Ok((command_tx, snapshot_rx))
    }
}

/// Read commands until the channel closes, sending one snapshot per command.
fn run(commands: Receiver<BrightnessCommand>, snapshots: Sender<BrightnessSnapshot>) {
    while let Ok(command) = commands.recv() {
        let snapshot = match command {
            BrightnessCommand::Refresh => read_snapshot(),
            BrightnessCommand::SetPercent(percent) => set_snapshot(percent),
        };
        if snapshots.send(snapshot).is_err() {
            break;
        }
    }
}

/// The physical outputs of the primary monitor, released on drop.
struct PhysicalMonitors {
    monitors: Vec<PHYSICAL_MONITOR>,
}

impl PhysicalMonitors {
    /// Enumerate the primary monitor's physical outputs, or `None` on failure.
    fn open() -> Option<Self> {
        // SAFETY: `MonitorFromPoint` only reads the passed point value; it
        // retains no pointer and returns a monitor handle or null.
        let monitor = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
        if monitor.is_null() {
            return None;
        }
        let mut count = 0u32;
        // SAFETY: `monitor` is a live handle and `count` points at a local.
        let counted = unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(monitor, &mut count) };
        if counted == 0 || count == 0 {
            return None;
        }
        let capacity = usize::try_from(count).ok()?;
        let mut monitors = vec![PHYSICAL_MONITOR::default(); capacity];
        // SAFETY: `monitors` has room for exactly `count` entries, which the
        // preceding call reported for this monitor.
        let filled =
            unsafe { GetPhysicalMonitorsFromHMONITOR(monitor, count, monitors.as_mut_ptr()) };
        if filled == 0 {
            return None;
        }
        Some(Self { monitors })
    }
}

impl Drop for PhysicalMonitors {
    fn drop(&mut self) {
        if self.monitors.is_empty() {
            return;
        }
        // SAFETY: `monitors` was filled by `GetPhysicalMonitorsFromHMONITOR`
        // exactly once, so every entry is a live handle that this call frees.
        unsafe {
            DestroyPhysicalMonitors(self.monitors.len() as u32, self.monitors.as_ptr());
        }
    }
}

/// Read `(min, current, max)` for one physical monitor, or `None` when it has
/// no DDC/CI brightness range.
fn read_brightness(monitor: &PHYSICAL_MONITOR) -> Option<(u32, u32, u32)> {
    let mut min = 0u32;
    let mut current = 0u32;
    let mut max = 0u32;
    // SAFETY: the handle came from a successful physical-monitor enumeration
    // and the three output pointers are valid locals.
    let ok =
        unsafe { GetMonitorBrightness(monitor.hPhysicalMonitor, &mut min, &mut current, &mut max) };
    (ok != 0 && max > min).then_some((min, current, max))
}

/// The first physical monitor that exposes a readable brightness range.
fn first_brightness_monitor(monitors: &PhysicalMonitors) -> Option<&PHYSICAL_MONITOR> {
    monitors
        .monitors
        .iter()
        .find(|monitor| read_brightness(monitor).is_some())
}

/// A supported snapshot for `percent`.
fn supported(percent: u8) -> BrightnessSnapshot {
    BrightnessSnapshot {
        percent: Some(percent.min(MAX_PERCENT)),
        supported: true,
        reason: None,
    }
}

/// Read the current brightness from the first monitor that answers.
fn read_snapshot() -> BrightnessSnapshot {
    let Some(monitors) = PhysicalMonitors::open() else {
        return BrightnessSnapshot::unsupported();
    };
    let Some(monitor) = first_brightness_monitor(&monitors) else {
        return BrightnessSnapshot::unsupported();
    };
    let Some((min, current, max)) = read_brightness(monitor) else {
        return BrightnessSnapshot::unsupported();
    };
    supported(percent_from_brightness(current, min, max))
}

/// Write `percent`, then report the value the device holds afterwards.
fn set_snapshot(percent: u8) -> BrightnessSnapshot {
    let Some(monitors) = PhysicalMonitors::open() else {
        return BrightnessSnapshot::unsupported();
    };
    let Some(monitor) = first_brightness_monitor(&monitors) else {
        return BrightnessSnapshot::unsupported();
    };
    let Some((min, _, max)) = read_brightness(monitor) else {
        return BrightnessSnapshot::unsupported();
    };
    let written = brightness_from_percent(percent, min, max);
    // SAFETY: the handle came from a successful physical-monitor enumeration
    // and the value is clamped into the range that call just reported.
    // A rejected write is not fatal; the read below is the source of truth.
    let _accepted = unsafe { SetMonitorBrightness(monitor.hPhysicalMonitor, written) };
    match read_brightness(monitor) {
        Some((min, current, max)) => supported(percent_from_brightness(current, min, max)),
        None => supported(percent_from_brightness(written, min, max)),
    }
}

/// Map a device brightness value into a rounded whole percentage.
#[must_use]
fn percent_from_brightness(current: u32, min: u32, max: u32) -> u8 {
    if max <= min {
        return 0;
    }
    let span = u64::from(max - min);
    let relative = u64::from(current.clamp(min, max) - min);
    // Round half up, then clamp: `(cur - min) * 100 / (max - min)`.
    let percent = (relative * 100 + span / 2) / span;
    percent.min(u64::from(MAX_PERCENT)) as u8
}

/// Map a whole percentage into the device range, clamped at both ends.
#[must_use]
fn brightness_from_percent(percent: u8, min: u32, max: u32) -> u32 {
    if max <= min {
        return min;
    }
    let percent = u64::from(percent.min(MAX_PERCENT));
    let offset = percent * u64::from(max - min) / 100;
    u32::try_from(u64::from(min) + offset)
        .unwrap_or(max)
        .min(max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_maps_the_device_range_and_rounds() {
        assert_eq!(percent_from_brightness(0, 0, 100), 0);
        assert_eq!(percent_from_brightness(100, 0, 100), 100);
        assert_eq!(percent_from_brightness(50, 0, 100), 50);
        assert_eq!(percent_from_brightness(1, 0, 3), 33);
        assert_eq!(percent_from_brightness(2, 0, 3), 67);
        assert_eq!(percent_from_brightness(15, 10, 20), 50);
        assert_eq!(
            percent_from_brightness(5, 10, 20),
            0,
            "a value below the device minimum clamps to 0%"
        );
        assert_eq!(
            percent_from_brightness(25, 10, 20),
            100,
            "a value above the device maximum clamps to 100%"
        );
        assert_eq!(
            percent_from_brightness(10, 10, 10),
            0,
            "a degenerate range cannot divide by zero"
        );
    }

    #[test]
    fn set_maps_percent_into_the_device_range_and_clamps() {
        assert_eq!(brightness_from_percent(0, 0, 100), 0);
        assert_eq!(brightness_from_percent(100, 0, 100), 100);
        assert_eq!(brightness_from_percent(50, 0, 100), 50);
        assert_eq!(brightness_from_percent(50, 10, 20), 15);
        assert_eq!(brightness_from_percent(0, 10, 20), 10);
        assert_eq!(brightness_from_percent(100, 10, 20), 20);
        assert_eq!(
            brightness_from_percent(200, 10, 20),
            20,
            "an over-range percentage clamps to the device maximum"
        );
        assert_eq!(
            brightness_from_percent(50, 10, 10),
            10,
            "a degenerate range stays at the device minimum"
        );
    }

    #[test]
    fn round_trip_keeps_the_endpoints_and_stays_in_range() {
        for percent in [0u8, 1, 50, 99, 100] {
            let raw = brightness_from_percent(percent, 10, 250);
            assert!((10..=250).contains(&raw), "{percent}% maps to {raw}");
            let back = percent_from_brightness(raw, 10, 250);
            assert!(back <= MAX_PERCENT);
            if percent == 0 {
                assert_eq!(back, 0);
            }
            if percent == 100 {
                assert_eq!(back, 100);
            }
        }
    }

    #[test]
    fn unsupported_snapshot_names_the_reason() {
        let snapshot = BrightnessSnapshot::unsupported();
        assert!(!snapshot.supported);
        assert_eq!(snapshot.percent, None);
        assert_eq!(
            snapshot.reason.as_deref(),
            Some("This display does not expose brightness")
        );
    }

    #[test]
    fn empty_snapshot_claims_nothing_and_says_nothing() {
        let snapshot = BrightnessSnapshot::empty();
        assert!(!snapshot.supported);
        assert_eq!(snapshot.percent, None);
        assert!(snapshot.reason.is_none());
    }

    #[test]
    fn error_display_names_the_failure() {
        assert!(BrightnessError::Spawn.to_string().contains("thread"));
        assert!(
            BrightnessError::Runtime(String::from("dxva2.dll"))
                .to_string()
                .contains("dxva2.dll")
        );
    }
}
