//! Openotch's platform adapters.
//!
//! This crate owns OS-facing helpers behind plain functions. It imports no
//! shell, slice or UI type, so a feature can depend on it without pulling in
//! Rune. The clock reads the local wall clock and formats it for display; the
//! store persists typed values as JSON under the user's local app data; the
//! foreground watcher reports fullscreen foreground windows from Win32 events;
//! the clipboard watcher reports text copied in any application; the media
//! service reads and controls the current Windows media session; the audio
//! service reads the output volume, mute state and default endpoint friendly
//! name and injects the volume media keys; the pure calendar module builds the
//! six-week month grid from the clock's structured local date; the
//! brightness service reads and writes the primary display's DDC/CI brightness; the
//! radio service reads and toggles the Wi-Fi and Bluetooth radios; the power
//! worker performs lock, sleep, restart and shut down on request and reports
//! failures honestly; the
//! system sampler reads CPU, memory and battery on the caller's schedule; the
//! memory worker runs RAM trimming, the deep clean and cache storage cleaning
//! off the UI thread on request; the
//! network worker summarizes Ethernet adapters through `GetAdaptersAddresses`
//! on a worker thread; the Wi-Fi worker reads the WLAN connection, available
//! networks and saved-profile connects through the Windows WLAN API on a
//! worker thread; the Bluetooth device worker lists paired/connected Bluetooth
//! devices through WinRT on a worker thread; the
//! instance guard holds a named mutex for the life of the process; the startup
//! helper writes or removes the current user's Run entry; the appbar controller
//! optionally reserves a top-edge strip of the primary monitor's work area; the
//! accent reader returns the current Windows accent colour; the taskbar port
//! enumerates running app windows, extracts their program icons and activates a
//! window; the preview host enumerates taskbar-eligible windows and hosts DWM
//! thumbnails behind a Rune preview overlay on a worker thread; the
//! tray-overflow worker probes the stock notification overflow
//! through bounded UI Automation and invokes one hidden icon; the notification
//! worker reads Windows toast notifications when the user grants access; the
//! search module provides the pure ranking engine, query worker, bounded usage
//! store, bookmark reader and app metadata resolver.

#![deny(unsafe_code)]

pub mod accent;
pub mod appbar;
pub mod audio;
pub mod bluetooth;
pub mod brightness;
pub mod calendar;
pub mod capture;
pub mod clipboard;
pub mod clock;
/// OLE file-drop bridge for the live Rune overlay window; see [`drop_bridge`].
pub mod drop_bridge;
pub mod focus;
pub mod foreground;
/// HyperGlass stage-0 D3D11 shared-texture producer; off unless the
/// `glass-spike` feature is enabled.
#[cfg(all(target_os = "windows", feature = "glass-spike"))]
pub mod glass;
pub mod hotkey;
pub mod instance;
pub mod media;
pub mod memory;
pub mod memory_service;
pub mod network;
pub mod notifications;
pub mod paths;
pub mod power;
pub mod preview;
pub mod radios;
pub mod recent;
pub mod search;
pub mod startup;
pub mod storage;
pub mod store;
pub mod system;
pub mod taskbar;
pub mod tray_overflow;
pub mod wallpaper;
pub mod wifi;
