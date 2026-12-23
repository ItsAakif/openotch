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
    /// Whether the window must use the icon fallback as a last resort because
    /// its source rectangle is invalid or missing.
    pub(crate) icon_only: bool,
}

/// How one enumerated source rectangle should be presented.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SourceKind {
    /// Attempt DWM registration; source failures fall back to the icon later.
    Thumbnail,
    /// Keep the card with the app-icon fallback because no valid rect exists.
    IconOnly,
    /// Skip the window: it has no readable source rectangle and is not icon-only.
    Skip,
}

/// Classify one enumerated window's source for DWM thumbnail registration.
///
/// Any readable positive rectangle - including minimized off-screen windows,
/// no-redirection composition surfaces and small sources - remains a thumbnail
/// candidate; `register_thumbnail` falls back to the icon only when DWM
/// actually refuses or reports a source below the thumbnail minimum.
/// Minimized windows with an invalid or missing rectangle keep their card as an
/// icon-only last resort; other invalid rectangles are skipped as before.
pub(crate) const fn classify_source(
    have_rect: bool,
    minimized: bool,
    width_px: i64,
    height_px: i64,
) -> SourceKind {
    if have_rect && width_px > 0 && height_px > 0 {
        return SourceKind::Thumbnail;
    }
    if minimized {
        return SourceKind::IconOnly;
    }
    SourceKind::Skip
}

/// Select the windows belonging to `app, in enumeration order.
///
/// At most [`MAX_PREVIEW_WINDOWS`] cards are kept; every remaining matching
/// window is counted in `overflow`. Elevated or protected windows and
/// minimized windows with no readable rectangle keep their card but use the
/// icon fallback; all other sources are offered to DWM, which decides any
/// fallback on registration failure.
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
            fallback: if candidate.elevated_or_protected || candidate.icon_only {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> AppId {
        AppId::new("fixture-app")
    }

    #[test]
    fn classify_source_keeps_minimized_and_small_rects_as_thumbnails() {
        assert_eq!(
            classify_source(true, true, 640, 480),
            SourceKind::Thumbnail,
            "a minimized window is still a thumbnail candidate"
        );
        assert_eq!(
            classify_source(true, true, 160, 28),
            SourceKind::Thumbnail,
            "a minimized off-screen rect with positive size stays a candidate"
        );
        assert_eq!(
            classify_source(true, false, 63, 480),
            SourceKind::Thumbnail,
            "a narrow source attempts DWM before any icon fallback"
        );
        assert_eq!(
            classify_source(true, false, 480, 63),
            SourceKind::Thumbnail,
            "a short source attempts DWM before any icon fallback"
        );
        assert_eq!(classify_source(true, false, 64, 64), SourceKind::Thumbnail);
        assert_eq!(
            classify_source(true, false, 640, 480),
            SourceKind::Thumbnail,
            "a normal visible window stays a live thumbnail"
        );
        assert_eq!(
            classify_source(true, true, 0, 0),
            SourceKind::IconOnly,
            "a minimized window with an invalid rect keeps its card as a last resort"
        );
        assert_eq!(
            classify_source(false, true, 0, 0),
            SourceKind::IconOnly,
            "a minimized window with a missing rect keeps its card as a last resort"
        );
        assert_eq!(
            classify_source(true, false, 0, 0),
            SourceKind::Skip,
            "a non-minimized invalid rect is dropped as before"
        );
        assert_eq!(classify_source(false, false, 0, 0), SourceKind::Skip);
    }

    #[test]
    fn minimized_and_normal_sources_select_thumbnail_and_icon_only_last_resort() {
        let raw = [
            RawPreviewWindow {
                hwnd: 1,
                group: app(),
                title: String::from("Minimized off-screen"),
                minimized: true,
                elevated_or_protected: false,
                icon_only: false,
            },
            RawPreviewWindow {
                hwnd: 2,
                group: app(),
                title: String::from("Composition surface"),
                minimized: false,
                elevated_or_protected: false,
                icon_only: false,
            },
            RawPreviewWindow {
                hwnd: 3,
                group: app(),
                title: String::from("Invalid rect last resort"),
                minimized: true,
                elevated_or_protected: false,
                icon_only: true,
            },
            RawPreviewWindow {
                hwnd: 4,
                group: app(),
                title: String::from("Elevated"),
                minimized: false,
                elevated_or_protected: true,
                icon_only: false,
            },
            RawPreviewWindow {
                hwnd: 5,
                group: app(),
                title: String::from("Normal"),
                minimized: false,
                elevated_or_protected: false,
                icon_only: false,
            },
        ];
        let query = select_windows(&raw, &app());
        assert_eq!(query.windows.len(), 5, "all matching cards are kept");
        assert_eq!(query.windows[0].fallback, PreviewFallback::Thumbnail);
        assert_eq!(query.windows[1].fallback, PreviewFallback::Thumbnail);
        assert_eq!(query.windows[2].fallback, PreviewFallback::Icon);
        assert_eq!(query.windows[3].fallback, PreviewFallback::Icon);
        assert_eq!(query.windows[4].fallback, PreviewFallback::Thumbnail);
    }
}
