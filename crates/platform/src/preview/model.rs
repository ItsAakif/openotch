//! Pure preview model helpers: title sanitizing, window selection and spec clamping.
//!
//! Everything here is deterministic and free of OS calls so unit tests cover
//! grouping, caps, overflow, titles and fallback flags without real windows.

use super::{
    MAX_PREVIEW_TITLE_CHARS, MAX_PREVIEW_WINDOWS, MIN_THUMBNAIL_SIDE_PX, PreviewFallback,
    PreviewWindow, PreviewWindowId, WindowQuery,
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
    /// Whether the window can only use the icon fallback: minimized, without a
    /// redirection bitmap, or smaller than the thumbnail source minimum.
    pub(crate) icon_only: bool,
}

/// How one enumerated source rectangle should be presented.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SourceKind {
    /// The source can register a live DWM thumbnail.
    Thumbnail,
    /// Keep the card, but draw the app-icon fallback instead of a thumbnail.
    IconOnly,
    /// Skip the window: it has no readable source rectangle and is not icon-only.
    Skip,
}

/// Classify one enumerated window's source before any rect junk filter.
///
/// Minimized windows, composition-only (no-redirection) surfaces and source
/// rectangles with an edge below [`MIN_THUMBNAIL_SIDE_PX`] keep their card with
/// the icon fallback, so minimized off-screen or tiny rects are never dropped
/// and never reach native thumbnail registration. A non-icon-only window still
/// needs a readable positive rectangle.
pub(crate) const fn classify_source(
    have_rect: bool,
    minimized: bool,
    no_redirection: bool,
    width_px: i64,
    height_px: i64,
) -> SourceKind {
    if minimized || no_redirection {
        return SourceKind::IconOnly;
    }
    if !have_rect {
        return SourceKind::Skip;
    }
    if width_px < MIN_THUMBNAIL_SIDE_PX as i64 || height_px < MIN_THUMBNAIL_SIDE_PX as i64 {
        return SourceKind::IconOnly;
    }
    SourceKind::Thumbnail
}

/// Select the windows belonging to `app, in enumeration order.
///
/// At most [`MAX_PREVIEW_WINDOWS`] cards are kept; every remaining matching
/// window is counted in `overflow`. Elevated, protected, minimized, tiny or
/// no-redirection windows keep their card but use the icon fallback instead of
/// a DWM thumbnail.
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
            fallback: if candidate.elevated_or_protected
                || candidate.minimized
                || candidate.icon_only
            {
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
    fn classify_source_marks_minimized_no_redirection_and_tiny_rects_icon_only() {
        assert_eq!(
            classify_source(true, true, false, 640, 480),
            SourceKind::IconOnly,
            "minimized windows use the icon fallback"
        );
        assert_eq!(
            classify_source(true, false, true, 640, 480),
            SourceKind::IconOnly,
            "no-redirection composition surfaces use the icon fallback"
        );
        assert_eq!(
            classify_source(true, false, false, 63, 480),
            SourceKind::IconOnly,
            "a narrow source uses the icon fallback"
        );
        assert_eq!(
            classify_source(true, false, false, 480, 63),
            SourceKind::IconOnly,
            "a short source uses the icon fallback"
        );
        assert_eq!(
            classify_source(true, false, false, 0, 0),
            SourceKind::IconOnly,
            "a zero source uses the icon fallback instead of a blank thumbnail"
        );
        assert_eq!(
            classify_source(true, false, false, 64, 64),
            SourceKind::Thumbnail
        );
        assert_eq!(
            classify_source(true, false, false, 640, 480),
            SourceKind::Thumbnail,
            "a normal visible window stays a live thumbnail"
        );
        assert_eq!(classify_source(false, false, false, 0, 0), SourceKind::Skip);
        assert_eq!(
            classify_source(false, true, false, 0, 0),
            SourceKind::IconOnly,
            "a minimized window with no readable rect keeps its card"
        );
    }

    #[test]
    fn minimized_offscreen_rect_keeps_its_icon_card_and_normal_keeps_thumbnail() {
        let raw = [
            RawPreviewWindow {
                hwnd: 1,
                group: app(),
                title: String::from("Minimized off-screen"),
                minimized: true,
                elevated_or_protected: false,
                icon_only: true,
            },
            RawPreviewWindow {
                hwnd: 2,
                group: app(),
                title: String::from("No redirection"),
                minimized: false,
                elevated_or_protected: false,
                icon_only: true,
            },
            RawPreviewWindow {
                hwnd: 3,
                group: app(),
                title: String::from("Normal"),
                minimized: false,
                elevated_or_protected: false,
                icon_only: false,
            },
        ];
        let query = select_windows(&raw, &app());
        assert_eq!(query.windows.len(), 3, "the off-screen card is not dropped");
        assert_eq!(query.windows[0].fallback, PreviewFallback::Icon);
        assert_eq!(query.windows[1].fallback, PreviewFallback::Icon);
        assert_eq!(query.windows[2].fallback, PreviewFallback::Thumbnail);
        let minimized = [RawPreviewWindow {
            hwnd: 4,
            group: app(),
            title: String::from("Minimized"),
            minimized: true,
            elevated_or_protected: false,
            icon_only: false,
        }];
        assert_eq!(
            select_windows(&minimized, &app()).windows[0].fallback,
            PreviewFallback::Icon,
            "minimized alone marks the fallback even without the derived flag"
        );
    }
}
