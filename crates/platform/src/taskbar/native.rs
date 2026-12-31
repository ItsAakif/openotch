//! Native taskbar geometry and the tray windows a takeover must hide.
//!
//! The takeover never guesses where the Windows taskbar is: it enumerates the
//! primary `Shell_TrayWnd` and every `Shell_SecondaryTrayWnd`, reads their
//! physical rectangles, and reports the owning monitor and its DPI. Callers
//! convert that physical geometry to points with [`NativeTaskbar::dpi`], so a
//! 125% or 150% monitor never uses the wrong scale.
//!
//! This module only reads geometry. The mutation and the backup live in
//! [`super::takeover`]. Every Win32 handle stays private.

#![allow(unsafe_code)]

use std::mem::size_of;

use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowRect, GetWindowThreadProcessId, IsWindow,
};
use windows_sys::core::BOOL;

/// The primary taskbar window class.
pub const PRIMARY_CLASS: &str = "Shell_TrayWnd";
/// Every secondary monitor's taskbar window class.
pub const SECONDARY_CLASS: &str = "Shell_SecondaryTrayWnd";
/// Longest class name read from a window.
const CLASS_NAME_CHARS: usize = 128;

/// A physical-pixel rectangle with exclusive right/bottom edges.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    /// Left edge in desktop pixels.
    pub left: i32,
    /// Top edge in desktop pixels.
    pub top: i32,
    /// Right edge in desktop pixels (exclusive).
    pub right: i32,
    /// Bottom edge in desktop pixels (exclusive).
    pub bottom: i32,
}

impl Rect {
    /// Width in physical pixels, clamped at zero.
    #[must_use]
    pub fn width(self) -> i32 {
        (self.right - self.left).max(0)
    }

    /// Height in physical pixels, clamped at zero.
    #[must_use]
    pub fn height(self) -> i32 {
        (self.bottom - self.top).max(0)
    }
}

/// The primary taskbar's physical rectangle plus its monitor work area and DPI.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NativeTaskbar {
    /// The taskbar window rectangle.
    pub rect: Rect,
    /// The owning monitor's full rectangle.
    pub monitor: Rect,
    /// The owning monitor's work area (excluding the taskbar and app bars).
    pub work: Rect,
    /// The taskbar window's DPI; `0` falls back to 96.
    pub dpi: u32,
}

impl NativeTaskbar {
    /// Whether the taskbar is docked at the bottom of its monitor.
    #[must_use]
    pub fn is_bottom_docked(self) -> bool {
        let bottom_gap = (self.monitor.bottom - self.rect.bottom).abs();
        self.rect.top >= self.monitor.top && bottom_gap <= 2 && self.rect.top > self.monitor.top
    }

    /// The part of the bottom taskbar that the work area does not already
    /// exclude, in points.
    ///
    /// Edge-placed overlays anchor to the work area. If the work area already
    /// ends at the taskbar top this is zero; if it still includes the taskbar
    /// (auto-hide, a shell that has not recomputed `rcWork` yet) this is the
    /// taskbar's real height, so the caller can move a surface above it.
    #[must_use]
    pub fn bottom_inset_points(self) -> f32 {
        if !self.is_bottom_docked() {
            return 0.0;
        }
        let inset = (self.work.bottom - self.rect.top).max(0);
        let dpi = if self.dpi >= 48 { self.dpi } else { 96 };
        inset as f32 * 96.0 / dpi as f32
    }
}

/// The primary taskbar geometry, or `None` when Explorer's shell is absent.
#[must_use]
pub fn primary() -> Option<NativeTaskbar> {
    let window = find_class(PRIMARY_CLASS)?;
    geometry(window)
}

/// Read the geometry of one tray window.
fn geometry(window: HWND) -> Option<NativeTaskbar> {
    // SAFETY: `window` is an OS handle from the enumeration or `FindWindowW`.
    if unsafe { IsWindow(window) } == 0 {
        return None;
    }
    let mut rect = RECT::default();
    // SAFETY: `window` is a live OS handle and `rect` is writable.
    if unsafe { GetWindowRect(window, &mut rect) } == 0 {
        return None;
    }
    // SAFETY: `window` is a live OS handle; the nearest-monitor flag needs no
    // other state.
    let monitor = unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) };
    if monitor.is_null() {
        return None;
    }
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..MONITORINFO::default()
    };
    // SAFETY: `info.cbSize` names this struct and the monitor handle is live.
    let have_monitor = unsafe { GetMonitorInfoW(monitor, &mut info) } != 0;
    let (monitor_rect, work) = if have_monitor {
        (rect_from(info.rcMonitor), rect_from(info.rcWork))
    } else {
        (rect_from(rect), rect_from(rect))
    };
    // SAFETY: `window` is a live OS handle; a failed query reports the primary
    // monitor's DPI rather than reading memory.
    let dpi = unsafe { GetDpiForWindow(window) };
    Some(NativeTaskbar {
        rect: rect_from(rect),
        monitor: monitor_rect,
        work,
        dpi,
    })
}

/// Convert a Win32 rectangle into the module's plain value.
const fn rect_from(rect: RECT) -> Rect {
    Rect {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    }
}

/// The primary and every secondary tray window.
///
/// The list is private to the taskbar port: the takeover mutates these handles
/// and nothing above `platform` ever sees a Win32 type.
pub(super) fn tray_windows() -> Vec<HWND> {
    let mut windows: Vec<HWND> = Vec::new();
    // SAFETY: the callback only appends matched live handles to the Vec whose
    // pointer is passed as `LPARAM`; the Vec outlives the enumeration.
    unsafe {
        EnumWindows(Some(collect), (&raw mut windows) as LPARAM);
    }
    if windows.is_empty()
        && let Some(primary) = find_class(PRIMARY_CLASS)
    {
        windows.push(primary);
    }
    windows
}

/// Whether any native tray window exists.
#[must_use]
pub fn present() -> bool {
    !tray_windows().is_empty()
}

/// An `EnumWindows` callback that keeps both taskbar classes.
///
/// Openotch's own hidden tray-overflow host shares the `Shell_TrayWnd` class,
/// so windows owned by this process are skipped: the takeover manages only the
/// shell's taskbars and never re-styles or reveals its own host.
unsafe extern "system" fn collect(window: HWND, param: LPARAM) -> BOOL {
    // SAFETY: `param` is the `Vec<HWND>` pointer passed by `tray_windows`, which
    // stays alive for the whole enumeration.
    let windows = unsafe { &mut *(param as *mut Vec<HWND>) };
    if class_name_equals(window, PRIMARY_CLASS) || class_name_equals(window, SECONDARY_CLASS) {
        let mut owner = 0u32;
        // SAFETY: `window` is live during enumeration and `owner` is writable.
        unsafe {
            GetWindowThreadProcessId(window, &mut owner);
        }
        // SAFETY: `GetCurrentProcessId` has no preconditions.
        let own = unsafe { GetCurrentProcessId() };
        if owner != own {
            windows.push(window);
        }
    }
    1
}

/// Find one top-level window by class name.
fn find_class(class: &str) -> Option<HWND> {
    let wide = wide(class);
    // SAFETY: `wide` is a NUL-terminated UTF-16 class name that outlives the
    // call; the window name is deliberately `None`.
    let window = unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW(wide.as_ptr(), std::ptr::null())
    };
    (!window.is_null()).then_some(window)
}

/// Compare a window's class name without allocating a `String`.
fn class_name_equals(window: HWND, wanted: &str) -> bool {
    let mut buffer = [0u16; CLASS_NAME_CHARS];
    // SAFETY: `buffer` has room for `CLASS_NAME_CHARS` UTF-16 units.
    let length = unsafe { GetClassNameW(window, buffer.as_mut_ptr(), buffer.len() as i32) };
    if length <= 0 {
        return false;
    }
    let length = length as usize;
    let wanted = wanted.as_bytes();
    length == wanted.len()
        && buffer[..length]
            .iter()
            .zip(wanted)
            .all(|(&actual, &expected)| actual == u16::from(expected))
}

/// A NUL-terminated UTF-16 copy of `text`.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn taskbar(rect: Rect, monitor: Rect, work: Rect, dpi: u32) -> NativeTaskbar {
        NativeTaskbar {
            rect,
            monitor,
            work,
            dpi,
        }
    }

    #[test]
    fn bottom_docked_requires_the_monitor_bottom_edge() {
        let monitor = Rect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        let docked = taskbar(
            Rect {
                left: 0,
                top: 1032,
                right: 1920,
                bottom: 1080,
            },
            monitor,
            Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            120,
        );
        assert!(docked.is_bottom_docked());

        let top_docked = taskbar(
            Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 48,
            },
            monitor,
            Rect {
                left: 0,
                top: 48,
                right: 1920,
                bottom: 1080,
            },
            120,
        );
        assert!(!top_docked.is_bottom_docked());
        assert_eq!(top_docked.bottom_inset_points(), 0.0);
    }

    #[test]
    fn inset_covers_only_the_work_area_overlap() {
        let monitor = Rect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        // Work area already ends at the taskbar top: no extra inset.
        let excluded = taskbar(
            Rect {
                left: 0,
                top: 1032,
                right: 1920,
                bottom: 1080,
            },
            monitor,
            Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1032,
            },
            96,
        );
        assert_eq!(excluded.bottom_inset_points(), 0.0);

        // Auto-hide leaves the work area full: the whole 48 px bar is inset.
        let included = taskbar(
            Rect {
                left: 0,
                top: 1032,
                right: 1920,
                bottom: 1080,
            },
            monitor,
            Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            120,
        );
        assert!((included.bottom_inset_points() - 38.4).abs() < 0.01);
    }

    #[test]
    fn rect_dimensions_clamp_at_zero() {
        let rect = Rect {
            left: 10,
            top: 20,
            right: 4,
            bottom: 12,
        };
        assert_eq!(rect.width(), 0);
        assert_eq!(rect.height(), 0);
    }
}
