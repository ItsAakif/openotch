//! Pure preview model helpers: title sanitizing, window selection and spec clamping.
//!
//! Everything here is deterministic and free of OS calls so unit tests cover
//! grouping, caps, overflow, titles and fallback flags without real windows.

use super::{
    MAX_PREVIEW_TITLE_CHARS, MAX_PREVIEW_WINDOWS, PreviewFallback, PreviewWindow, PreviewWindowId,
    WindowQuery,
};
use crate::taskbar::AppId;

/// Largest popup edge accepted from a layout spec, in DIPs.
const MAX_POPUP_DIP: f32 = 4096.0;
/// Largest desktop origin coordinate accepted from a layout spec, in DIPs.
const MAX_ORIGIN_DIP: f32 = 32_768.0;
/// Longest failure reason kept in a host event, in characters.
const MAX_REASON_CHARS: usize = 256;
/// Fallback title when a window title has no printable characters left.
const FALLBACK_TITLE: &str = "Window";
/// Fallback reason when a backend reports an empty failure sentence.
const FALLBACK_REASON: &str = "the preview host is unavailable";

/// One enumerated window before filtering to the requested app group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RawPreviewWindow {
    /// Raw window handle; kept opaque outside the platform crate.
    pub(crate) hwnd: i64,
    /// Group identity: AUMID, lowercase executable path, or process id.
    pub(crate) group: AppId,
    /// Raw unsanitized window title read from Windows.
    pub(crate) title: String,
    /// Whether the window is minimized.
    pub(crate) minimized: bool,
    /// Whether the owning process is elevated, protected or unreachable.
    pub(crate) elevated_or_protected: bool,
}

/// Select the windows belonging to `app, in enumeration order.
///
/// At most [`MAX_PREVIEW_WINDOWS`] cards are kept; every remaining matching
/// window is counted in `overflow`. Elevated or protected windows keep their
/// card but use the icon fallback instead of a DWM thumbnail.
pub(crate) fn select_windows(raw: &[RawPreviewWindow], app: &AppId) -> WindowQuery {
    let mut windows = Vec::new();
    let mut overflow = 0usize;
    for candidate in raw.iter().filter(|candidate| candidate.group == *app) {
        if windows.len() >= MAX_PREVIEW_WINDOWS {
            overflow = overflow.saturating_add(1);
            continue;
        }
        windows.push(PreviewWindow {
            id: PreviewWindowId::from_raw(candidate.hwnd),
            app: candidate.group.clone(),
            title: sanitize_title(&candidate.title),
            minimized: candidate.minimized,
            fallback: if candidate.elevated_or_protected {
                PreviewFallback::Icon
            } else {
                PreviewFallback::Thumbnail
            },
        });
    }
    WindowQuery { windows, overflow }
}

/// Keep a bounded, trimmed, control-free window title.
///
/// Whitespace runs collapse to one space; control characters separate words;
/// the result is capped at [`MAX_PREVIEW_TITLE_CHARS`] characters. A title with
/// no printable characters falls back to a neutral label.
pub(crate) fn sanitize_title(raw: &str) -> String {
    clean_text(raw, MAX_PREVIEW_TITLE_CHARS, FALLBACK_TITLE)
}

/// Keep a bounded, trimmed, control-free failure sentence.
pub(crate) fn sanitize_reason(raw: &str) -> String {
    clean_text(raw, MAX_REASON_CHARS, FALLBACK_REASON)
}

/// Collapse whitespace and control characters and cap the character count.
fn clean_text(raw: &str, max_chars: usize, fallback: &str) -> String {
    let mut cleaned = String::new();
    let mut count = 0usize;
    let mut pending_space = false;
    for character in raw.chars() {
        if character.is_control() || character.is_whitespace() {
            if count > 0 {
                pending_space = true;
            }
            continue;
        }
        let needed = usize::from(pending_space);
        if count + needed >= max_chars {
            break;
        }
        if pending_space {
            cleaned.push(' ');
            count += 1;
            pending_space = false;
        }
        cleaned.push(character);
        count += 1;
    }
    if cleaned.is_empty() {
        String::from(fallback)
    } else {
        cleaned
    }
}

/// Clamp one finite coordinate into a range; non-finite values take the floor.
pub(super) fn finite_clamped(value: f32, min: f32, max: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        min
    }
}

/// Clamp a popup origin coordinate; non-finite values become zero.
pub(super) fn finite_origin(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(-MAX_ORIGIN_DIP, MAX_ORIGIN_DIP)
    } else {
        0.0
    }
}

/// Clamp a popup dimension; non-finite values become zero.
pub(super) fn finite_size(value: f32) -> f32 {
    finite_clamped(value, 0.0, MAX_POPUP_DIP)
}
