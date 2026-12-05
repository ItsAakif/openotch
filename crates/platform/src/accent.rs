//! The current Windows accent colour for stateful accents.
//!
//! DWM exposes the accent as packed ARGB. The caller decides where and when to
//! use it; a failure is `None` and never stops the caller from falling back to
//! the built-in cyan default. Nothing here logs or panics.
#![allow(unsafe_code)]

use windows_sys::Win32::Graphics::Dwm::DwmGetColorizationColor;
use windows_sys::core::BOOL;

/// Read the current Windows accent colour as `(r, g, b)`.
///
/// Returns `None` when DWM reports a failure, so callers keep their own
/// fallback instead of depending on the OS value.
#[must_use]
pub fn windows_accent() -> Option<(u8, u8, u8)> {
    let mut argb: u32 = 0;
    let mut opaque_blend: BOOL = 0;
    // SAFETY: both arguments point at writable locals that live for the whole
    // call; DWM writes one packed colour and one blend flag and returns an
    // HRESULT that we check below.
    let result = unsafe { DwmGetColorizationColor(&mut argb, &mut opaque_blend) };
    if result < 0 {
        return None;
    }
    Some(rgb_from_argb(argb))
}

/// Split a packed `0xAARRGGBB` colour into its red, green and blue bytes.
fn rgb_from_argb(argb: u32) -> (u8, u8, u8) {
    (
        ((argb >> 16) & 0xFF) as u8,
        ((argb >> 8) & 0xFF) as u8,
        (argb & 0xFF) as u8,
    )
}

#[cfg(test)]
mod tests {
    use super::rgb_from_argb;

    #[test]
    fn argb_splits_into_rgb_channels() {
        assert_eq!(rgb_from_argb(0xFF5B_D7E8), (0x5B, 0xD7, 0xE8));
        assert_eq!(rgb_from_argb(0x0000_0000), (0, 0, 0));
        assert_eq!(rgb_from_argb(0x80FF_FFFF), (0xFF, 0xFF, 0xFF));
    }
}
