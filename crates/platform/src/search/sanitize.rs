//! Bounded display-string sanitizers shared by the search modules.
//!
//! Untrusted titles, paths, URLs and notices pass through these helpers
//! before they reach a hit, a stored usage entry or a user-facing notice.

/// Longest hit title kept for display, in characters.
pub(crate) const MAX_TITLE_CHARS: usize = 160;
/// Longest hit subtitle kept for display, in characters.
pub(crate) const MAX_SUBTITLE_CHARS: usize = 260;
/// Longest action target path kept, in characters.
pub(crate) const MAX_PATH_CHARS: usize = 4096;
/// Longest bookmark URL kept, in characters.
pub(crate) const MAX_URL_CHARS: usize = 2048;
/// Longest worker notice kept, in characters.
pub(crate) const MAX_NOTICE_CHARS: usize = 160;

/// Strip control characters, collapse whitespace, trim and bound to `max_chars`.
pub(crate) fn clean_text(raw: &str, max_chars: usize) -> String {
    let mut out = String::new();
    let mut count = 0usize;
    let mut pending_space = false;
    for ch in raw.chars() {
        if ch.is_whitespace() {
            if count > 0 {
                pending_space = true;
            }
            continue;
        }
        if ch.is_control() {
            continue;
        }
        if pending_space {
            if count >= max_chars {
                break;
            }
            out.push(' ');
            count += 1;
            pending_space = false;
        }
        if count >= max_chars {
            break;
        }
        out.push(ch);
        count += 1;
    }
    out
}

/// Whether `clean_text(raw, max_chars)` would return `raw` unchanged.
///
/// Callers that require a non-empty result check `raw.is_empty()` separately.
pub(crate) fn is_clean_text(raw: &str, max_chars: usize) -> bool {
    let mut count = 0usize;
    let mut pending_space = false;
    for ch in raw.chars() {
        if ch.is_whitespace() {
            if ch != ' ' || count == 0 || pending_space {
                return false;
            }
            pending_space = true;
        } else if ch.is_control() {
            return false;
        } else {
            pending_space = false;
        }
        count += 1;
        if count > max_chars {
            return false;
        }
    }
    !pending_space
}

/// Strip control characters, trim and bound a path or URL to `max_chars`.
pub(crate) fn clean_path(raw: &str, max_chars: usize) -> String {
    let cleaned = raw
        .chars()
        .filter(|ch| !ch.is_control())
        .take(max_chars)
        .collect::<String>();
    cleaned.trim().to_owned()
}

/// Whether `url` is a syntactically plausible http or https URL.
pub(crate) fn is_http_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty()
        || trimmed
            .chars()
            .any(|ch| ch.is_control() || ch.is_whitespace())
    {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    let rest = if let Some(rest) = lower.strip_prefix("https://") {
        rest
    } else if let Some(rest) = lower.strip_prefix("http://") {
        rest
    } else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    !host.is_empty()
}
