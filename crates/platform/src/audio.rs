//! Master output volume, mute and device name for the Controls tab.
//!
//! One worker thread initialises COM in the multithreaded apartment, obtains the
//! default render endpoint's `IAudioEndpointVolume`, and then blocks on the
//! command channel. `Refresh` reads the master volume scalar, mute flag and the
//! default render endpoint's friendly name; `SetPercent` writes a dragged 0..100
//! value; `VolumeUp`/`VolumeDown` step the scalar by 5 percent and clamp to
//! 0..100; `ToggleMute` flips the mute flag. Every command sends one snapshot,
//! and an unavailable endpoint or COM failure sends `available: false` with no
//! device name instead of panicking. The Windows volume media key is used only
//! when endpoint activation fails. The worker never polls on its own and exits
//! when the command channel closes.
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::fmt;
use std::sync::mpsc::{self, Receiver, Sender};

use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender};
use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PropVariantToStringAlloc};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize, STGM_READ,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    KEYEVENTF_KEYUP, VK_VOLUME_DOWN, VK_VOLUME_UP, keybd_event,
};

/// Percent points moved by one volume command.
const VOLUME_STEP_PERCENT: u8 = 5;
/// Highest representable master-volume percentage.
const MAX_VOLUME_PERCENT: u8 = 100;

/// A request handled by the audio worker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioCommand {
    /// Re-read the endpoint volume and mute state and send a snapshot.
    Refresh,
    /// Read the mute state, then set the opposite.
    ToggleMute,
    /// Write a whole master-volume percentage, clamped to 0..=100.
    SetPercent(u8),
    /// Raise the endpoint volume by five percent, clamped at 100.
    VolumeUp,
    /// Lower the endpoint volume by five percent, clamped at 0.
    VolumeDown,
}

/// The observable state of the default render endpoint.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AudioSnapshot {
    /// Master volume in whole percent, `0..=100`.
    pub volume_percent: u8,
    /// Whether the endpoint is currently muted.
    pub muted: bool,
    /// Whether the endpoint volume and mute state could be read.
    pub available: bool,
    /// The default render endpoint's trimmed friendly name, when one could be
    /// read; blank, missing or failed reads stay `None` so the view omits the
    /// device line instead of drawing an empty label.
    pub output_name: Option<String>,
}

impl AudioSnapshot {
    /// The honest "endpoint unavailable" snapshot.
    #[must_use]
    pub fn unavailable() -> Self {
        Self {
            volume_percent: 0,
            muted: false,
            available: false,
            output_name: None,
        }
    }
}

/// Normalise a raw endpoint friendly name for [`AudioSnapshot::output_name`].
///
/// Surrounding whitespace is trimmed and a blank or missing name becomes
/// `None`. This is the pure conversion seam for the worker's COM read; it
/// never invents a fallback device name.
#[must_use]
pub fn output_name_from(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
}

/// Why the audio worker could not start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AudioError {
    /// The worker thread could not be spawned.
    Spawn,
}

impl fmt::Display for AudioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn => f.write_str("audio worker thread could not start"),
        }
    }
}

impl std::error::Error for AudioError {}

/// Starts the output volume worker.
#[derive(Clone, Copy, Debug, Default)]
pub struct AudioService;

impl AudioService {
    /// Start the worker thread and return its command and snapshot channels.
    ///
    /// The snapshot channel receives one message per command, including an
    /// unavailable snapshot when no render endpoint exists. The worker stops
    /// when the command sender is dropped.
    ///
    /// # Errors
    ///
    /// Returns [`AudioError::Spawn`] when the worker thread cannot be created.
    pub fn start() -> Result<(Sender<AudioCommand>, Receiver<AudioSnapshot>), AudioError> {
        let (command_tx, command_rx) = mpsc::channel();
        let (snapshot_tx, snapshot_rx) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name(String::from("openotch-audio"))
            .spawn(move || run(command_rx, snapshot_tx));
        if spawned.is_err() {
            return Err(AudioError::Spawn);
        }
        // The join handle is dropped on purpose: the worker owns its COM
        // apartment for the process lifetime and is stopped by dropping the
        // command sender.
        Ok((command_tx, snapshot_rx))
    }
}

/// One direction of a volume step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VolumeStep {
    /// Raise the master volume.
    Up,
    /// Lower the master volume.
    Down,
}

/// The COM apartment guard for the worker thread.
struct ApartmentGuard;

impl ApartmentGuard {
    /// Initialise the multithreaded apartment, or report failure by `None`.
    fn init() -> Option<Self> {
        // SAFETY: called once at the start of the worker thread; there is no
        // competing initialisation on this thread.
        let initialised = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        initialised.is_ok().then_some(Self)
    }
}

impl Drop for ApartmentGuard {
    fn drop(&mut self) {
        // SAFETY: this guard exists only after a successful `CoInitializeEx` on
        // this thread, so the apartment is still owned here.
        unsafe {
            CoUninitialize();
        }
    }
}

/// Read commands until the channel closes, sending one snapshot per command.
fn run(commands: Receiver<AudioCommand>, snapshots: Sender<AudioSnapshot>) {
    let _apartment = ApartmentGuard::init();
    let mut enumerator: Option<IMMDeviceEnumerator> = None;
    let mut volume: Option<IAudioEndpointVolume> = None;

    while let Ok(command) = commands.recv() {
        // A missing endpoint is retried on the next command; the worker stays
        // up so a device that appears later still reaches the panel.
        if volume.is_none() {
            if enumerator.is_none() {
                enumerator = create_enumerator();
            }
            if let Some(enumerator) = enumerator.as_ref() {
                volume = activate_volume(enumerator);
            }
        }
        match command {
            AudioCommand::Refresh => {}
            AudioCommand::ToggleMute => {
                if let Some(volume) = volume.as_ref()
                    && let Ok(current) = read_mute(volume)
                {
                    // A rejected write is not fatal: the snapshot below is the
                    // source of truth for what the panel shows.
                    let _ = set_mute(volume, !current);
                }
            }
            AudioCommand::SetPercent(percent) => {
                if let Some(volume) = volume.as_ref() {
                    // A rejected write is not fatal; the snapshot below stands.
                    let _ = set_volume_percent(volume, percent);
                }
            }
            AudioCommand::VolumeUp => match volume.as_ref() {
                Some(volume) => {
                    // A rejected write is not fatal; the snapshot below stands.
                    let _ = adjust_volume(volume, VolumeStep::Up);
                }
                // Endpoint activation failed; fall back to the Windows key.
                None => press_volume_key(VK_VOLUME_UP),
            },
            AudioCommand::VolumeDown => match volume.as_ref() {
                Some(volume) => {
                    // A rejected write is not fatal; the snapshot below stands.
                    let _ = adjust_volume(volume, VolumeStep::Down);
                }
                // Endpoint activation failed; fall back to the Windows key.
                None => press_volume_key(VK_VOLUME_DOWN),
            },
        }
        if snapshots
            .send(snapshot(volume.as_ref(), enumerator.as_ref()))
            .is_err()
        {
            break;
        }
    }
}

/// Create the multimedia device enumerator, or `None` when COM is unavailable.
fn create_enumerator() -> Option<IMMDeviceEnumerator> {
    // SAFETY: the worker initialised COM on this thread; `MMDeviceEnumerator` is
    // a constant class id and no outer object is required.
    unsafe {
        CoCreateInstance(
            &MMDeviceEnumerator,
            None::<&windows::core::IUnknown>,
            CLSCTX_ALL,
        )
        .ok()
    }
}

/// Activate `IAudioEndpointVolume` on the default render endpoint, or `None`.
fn activate_volume(enumerator: &IMMDeviceEnumerator) -> Option<IAudioEndpointVolume> {
    // SAFETY: `enumerator` is a live COM interface on this worker thread.
    unsafe {
        enumerator
            .GetDefaultAudioEndpoint(eRender, eMultimedia)
            .ok()?
            .Activate(CLSCTX_ALL, None)
            .ok()
    }
}

/// Read the master-volume scalar in `0.0..=1.0`.
fn read_volume_scalar(volume: &IAudioEndpointVolume) -> Result<f32, windows::core::Error> {
    // SAFETY: `volume` is a live COM interface on this worker thread.
    unsafe { volume.GetMasterVolumeLevelScalar() }
}

/// Read the endpoint mute flag.
fn read_mute(volume: &IAudioEndpointVolume) -> Result<bool, windows::core::Error> {
    // SAFETY: `volume` is a live COM interface on this worker thread.
    unsafe { volume.GetMute() }.map(|value| value.as_bool())
}

/// Set the endpoint mute flag.
fn set_mute(volume: &IAudioEndpointVolume, muted: bool) -> Result<(), windows::core::Error> {
    // SAFETY: `volume` is a live COM interface on this worker thread; a null
    // event context means no routing information is supplied.
    unsafe { volume.SetMute(muted, std::ptr::null()) }
}

/// Write a whole master-volume percentage, clamped to the endpoint's range.
fn set_volume_percent(
    volume: &IAudioEndpointVolume,
    percent: u8,
) -> Result<(), windows::core::Error> {
    // SAFETY: `volume` is a live COM interface on this worker thread; a null
    // event context means no routing information is supplied.
    unsafe { volume.SetMasterVolumeLevelScalar(scalar_from_percent(percent), std::ptr::null()) }
}

/// Step the master volume by five percent and clamp it to `0..=100`.
fn adjust_volume(
    volume: &IAudioEndpointVolume,
    step: VolumeStep,
) -> Result<(), windows::core::Error> {
    let current = percent_from_scalar(read_volume_scalar(volume)?);
    let next = stepped_percent(current, step);
    set_volume_percent(volume, next)
}

/// Compute the next whole percentage for one volume command.
#[must_use]
fn stepped_percent(current: u8, step: VolumeStep) -> u8 {
    let current = current.min(MAX_VOLUME_PERCENT);
    match step {
        VolumeStep::Up => current
            .saturating_add(VOLUME_STEP_PERCENT)
            .min(MAX_VOLUME_PERCENT),
        VolumeStep::Down => current.saturating_sub(VOLUME_STEP_PERCENT),
    }
}

/// Convert a master-volume scalar to a rounded whole percentage, clamped.
#[must_use]
fn percent_from_scalar(scalar: f32) -> u8 {
    let percent = (scalar * 100.0)
        .round()
        .clamp(0.0, f32::from(MAX_VOLUME_PERCENT));
    percent as u8
}

/// Convert a whole percentage to the `0.0..=1.0` scalar the endpoint expects.
#[must_use]
fn scalar_from_percent(percent: u8) -> f32 {
    f32::from(percent.min(MAX_VOLUME_PERCENT)) / 100.0
}

/// Read the current volume, mute and endpoint name into a snapshot.
fn snapshot(
    volume: Option<&IAudioEndpointVolume>,
    enumerator: Option<&IMMDeviceEnumerator>,
) -> AudioSnapshot {
    let Some(volume) = volume else {
        return AudioSnapshot::unavailable();
    };
    let Ok(scalar) = read_volume_scalar(volume) else {
        return AudioSnapshot::unavailable();
    };
    let Ok(muted) = read_mute(volume) else {
        return AudioSnapshot::unavailable();
    };
    let raw_name = enumerator.and_then(endpoint_friendly_name);
    AudioSnapshot {
        volume_percent: percent_from_scalar(scalar),
        muted,
        available: true,
        output_name: output_name_from(raw_name.as_deref()),
    }
}

/// Read the default render endpoint's friendly name as raw Windows text.
///
/// Any failure on the device, property store or property read yields `None`;
/// the snapshot still reports the volume when only the name is unavailable.
/// The caller normalises blank names through [`output_name_from`].
fn endpoint_friendly_name(enumerator: &IMMDeviceEnumerator) -> Option<String> {
    // Use the same role as `activate_volume` so the name describes the
    // endpoint whose volume and mute state the snapshot reports.
    // SAFETY: `enumerator` is a live COM interface on this worker thread.
    let device = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia) }.ok()?;
    // SAFETY: `device` is a live COM interface on this worker thread.
    let store = unsafe { device.OpenPropertyStore(STGM_READ) }.ok()?;
    // SAFETY: the key is the documented static PKEY and the store is live.
    let mut variant = unsafe { store.GetValue(&PKEY_Device_FriendlyName) }.ok()?;
    // SAFETY: `variant` is a live PROPVARIANT from the store.
    let text = unsafe { PropVariantToStringAlloc(&variant) }
        .ok()
        .and_then(|pointer| {
            // Check for null before `to_string`, which reads through the
            // pointer (`wcslen`); on success the API allocates a string.
            if pointer.is_null() {
                return None;
            }
            // SAFETY: the pointer is a non-null, null-terminated string that
            // `PropVariantToStringAlloc` allocated with `CoTaskMemAlloc`.
            let value = unsafe { pointer.to_string() }.ok();
            // SAFETY: `PropVariantToStringAlloc` allocated this buffer with
            // `CoTaskMemAlloc`; ownership is released exactly once here.
            unsafe { CoTaskMemFree(Some(pointer.0 as *const c_void)) };
            value
        });
    // SAFETY: the variant is not used after this clear.
    let _ = unsafe { PropVariantClear(&mut variant) };
    text
}

/// Inject one Windows volume media key as a keydown plus a keyup.
fn press_volume_key(key: u16) {
    let virtual_key = key as u8;
    // SAFETY: `keybd_event` takes plain integer arguments and injects one
    // synchronous key event; no pointers are involved.
    unsafe {
        keybd_event(virtual_key, 0, 0, 0);
        keybd_event(virtual_key, 0, KEYEVENTF_KEYUP, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_interface_is_unavailable_with_zero_volume() {
        let snapshot = snapshot(None, None);
        assert!(!snapshot.available);
        assert!(!snapshot.muted);
        assert_eq!(snapshot.volume_percent, 0);
        assert_eq!(snapshot.output_name, None);
        assert_eq!(snapshot, AudioSnapshot::unavailable());
    }

    #[test]
    fn output_name_trims_and_drops_blank_or_missing_names() {
        assert_eq!(
            output_name_from(Some("  Speakers (Realtek) \t")),
            Some(String::from("Speakers (Realtek)"))
        );
        assert_eq!(
            output_name_from(Some("Headphones")),
            Some(String::from("Headphones"))
        );
        assert_eq!(output_name_from(Some("")), None);
        assert_eq!(output_name_from(Some("   \t  ")), None);
        assert_eq!(output_name_from(None), None);
    }

    #[test]
    fn unavailable_and_default_snapshots_carry_no_output_name() {
        assert_eq!(AudioSnapshot::unavailable().output_name, None);
        assert_eq!(AudioSnapshot::default().output_name, None);
        assert_eq!(AudioSnapshot::default(), AudioSnapshot::unavailable());
    }

    #[test]
    fn scalar_to_percent_rounds_and_clamps() {
        assert_eq!(percent_from_scalar(0.0), 0);
        assert_eq!(percent_from_scalar(0.004), 0);
        assert_eq!(percent_from_scalar(0.624), 62);
        assert_eq!(percent_from_scalar(1.0), 100);
        assert_eq!(percent_from_scalar(1.2), 100);
        assert_eq!(percent_from_scalar(-0.1), 0);
    }

    #[test]
    fn percent_to_scalar_keeps_the_endpoint_range() {
        assert!((scalar_from_percent(0) - 0.0).abs() < f32::EPSILON);
        assert!((scalar_from_percent(62) - 0.62).abs() < f32::EPSILON);
        assert!((scalar_from_percent(100) - 1.0).abs() < f32::EPSILON);
        assert!((scalar_from_percent(200) - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn volume_steps_by_five_and_clamps_at_both_ends() {
        assert_eq!(stepped_percent(0, VolumeStep::Up), 5);
        assert_eq!(stepped_percent(62, VolumeStep::Up), 67);
        assert_eq!(stepped_percent(95, VolumeStep::Up), 100);
        assert_eq!(stepped_percent(100, VolumeStep::Up), 100);
        assert_eq!(stepped_percent(5, VolumeStep::Down), 0);
        assert_eq!(stepped_percent(62, VolumeStep::Down), 57);
        assert_eq!(stepped_percent(0, VolumeStep::Down), 0);
    }

    #[test]
    fn error_display_names_the_failure() {
        assert!(AudioError::Spawn.to_string().contains("thread"));
    }
}
