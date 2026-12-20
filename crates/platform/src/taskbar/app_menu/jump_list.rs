//! Bounded Windows jump-list reading for packaged apps.
//!
//! The worker asks `IApplicationDocumentLists` for the Recent and Frequent
//! lists of one explicit AppUserModelID, turns shell items into validated
//! path or http/https targets and bounds, deduplicates and cleans the result.
//! Custom jump-list categories and tasks are written through the write-only
//! custom-destination API, so they are not readable here and are never faked.

use std::collections::HashSet;
use std::path::Path;

use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::Common::IObjectArray;
use windows::Win32::UI::Shell::{
    ADLT_FREQUENT, ADLT_RECENT, APPDOCLISTTYPE, ApplicationDocumentLists,
    IApplicationDocumentLists, IShellItem, SIGDN, SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_FILESYSPATH,
    SIGDN_NORMALDISPLAY,
};
use windows::core::{IUnknown, Interface, PCWSTR};

use super::super::icons::{ComGuard, free_shell_string};
use super::super::shortcut::wide;
use super::{AppJumpItem, AppJumpSection, AppJumpTarget, validate_path};

/// Longest URL accepted for a jump-list item, in characters.
const MAX_TARGET_URL_CHARS: usize = 2048;
/// Longest AppUserModelID accepted, in characters.
const MAX_AUMID_CHARS: usize = 512;

/// Most jump-list items returned for one app across every section.
pub const MAX_JUMP_ITEMS: usize = 12;
/// Most titled jump-list sections returned for one app.
pub const MAX_JUMP_SECTIONS: usize = 4;
/// Longest jump-list item or section title kept, in characters.
pub const MAX_JUMP_TITLE_CHARS: usize = 80;

/// Validate one AppUserModelID before it reaches the activation manager.
fn validate_aumid(raw: &str) -> Result<(), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.chars().count() > MAX_AUMID_CHARS
        || trimmed.chars().any(char::is_control)
        || !trimmed.contains('!')
    {
        return Err(String::from("The app identity is invalid"));
    }
    Ok(())
}

/// Validate one jump-list target before launching it.
pub(super) fn validate_jump_target(target: &AppJumpTarget) -> Result<AppJumpTarget, String> {
    match target {
        AppJumpTarget::Path(path) => Ok(AppJumpTarget::Path(validate_path(path)?)),
        AppJumpTarget::Url(url) => {
            let trimmed = url.trim();
            if trimmed.is_empty() {
                return Err(String::from("The item URL is empty"));
            }
            if trimmed.chars().count() > MAX_TARGET_URL_CHARS {
                return Err(format!(
                    "The URL is longer than {MAX_TARGET_URL_CHARS} characters"
                ));
            }
            if trimmed
                .chars()
                .any(|ch| ch.is_control() || ch.is_whitespace())
            {
                return Err(String::from("The item URL is not a valid web address"));
            }
            if !is_http_url(trimmed) {
                return Err(String::from("Only http and https links can be opened"));
            }
            Ok(AppJumpTarget::Url(trimmed.to_owned()))
        }
        AppJumpTarget::Aumid(aumid) => {
            validate_aumid(aumid)?;
            Ok(AppJumpTarget::Aumid(aumid.trim().to_owned()))
        }
    }
}

/// Whether a string is a plain http or https URL.
fn is_http_url(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"));
    rest.is_some_and(|rest| {
        !rest.is_empty() && !rest.starts_with('/') && !rest.chars().any(char::is_control)
    })
}

/// Trim and bound one jump-list title, removing control characters.
fn clean_title(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.chars().count() <= MAX_JUMP_TITLE_CHARS {
        return trimmed.to_owned();
    }
    let mut bounded: String = trimmed.chars().take(MAX_JUMP_TITLE_CHARS - 1).collect();
    bounded.push('\u{2026}');
    bounded
}

/// Stable dedupe key for one jump-list target.
fn target_key(target: &AppJumpTarget) -> String {
    match target {
        AppJumpTarget::Path(path) => format!(
            "path:{}",
            path.to_string_lossy()
                .replace('/', "\\")
                .to_ascii_lowercase()
        ),
        AppJumpTarget::Url(url) => format!("url:{}", url.trim().to_ascii_lowercase()),
        AppJumpTarget::Aumid(aumid) => format!("aumid:{}", aumid.trim().to_ascii_lowercase()),
    }
}

/// Normalize jump-list sections: clean titles, hide empty sections, dedupe
/// targets and bound sections and items.
#[must_use]
pub fn normalize_jump_sections(raw: Vec<AppJumpSection>) -> Vec<AppJumpSection> {
    let mut kept = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut total = 0usize;
    for section in raw {
        let title = clean_title(&section.title);
        if title.is_empty() {
            continue;
        }
        let mut items = Vec::new();
        for item in section.items {
            if total >= MAX_JUMP_ITEMS {
                break;
            }
            let title = clean_title(&item.title);
            if title.is_empty() || !seen.insert(target_key(&item.target)) {
                continue;
            }
            items.push(AppJumpItem {
                title,
                target: item.target,
            });
            total += 1;
        }
        if !items.is_empty() {
            kept.push(AppJumpSection { title, items });
            if kept.len() >= MAX_JUMP_SECTIONS {
                break;
            }
        }
    }
    kept
}

/// Read Windows' Recent and Frequent jump lists for one packaged app.
pub(super) fn query_document_lists(aumid: &str) -> Result<Vec<AppJumpSection>, String> {
    validate_aumid(aumid)?;
    let _com = ComGuard::new();
    let wide_aumid = wide(aumid.trim());
    // SAFETY: `ApplicationDocumentLists` is an in-process COM class and the
    // returned interface stays on this worker thread.
    let lists: IApplicationDocumentLists = unsafe {
        CoCreateInstance(
            &ApplicationDocumentLists,
            None::<&IUnknown>,
            CLSCTX_INPROC_SERVER,
        )
    }
    .map_err(|_| String::from("Windows jump lists are unavailable"))?;
    // SAFETY: `wide_aumid` is NUL-terminated and outlives the call.
    unsafe { lists.SetAppID(PCWSTR(wide_aumid.as_ptr())) }
        .map_err(|_| String::from("Windows has no jump list for this app"))?;
    let mut sections = Vec::new();
    for (kind, title) in [(ADLT_RECENT, "Recent"), (ADLT_FREQUENT, "Frequent")] {
        let items = read_document_list(&lists, kind, MAX_JUMP_ITEMS).unwrap_or_default();
        if !items.is_empty() {
            sections.push(AppJumpSection {
                title: String::from(title),
                items,
            });
        }
    }
    Ok(sections)
}

/// Read one bounded document list from the application document lists.
fn read_document_list(
    lists: &IApplicationDocumentLists,
    kind: APPDOCLISTTYPE,
    limit: usize,
) -> Result<Vec<AppJumpItem>, String> {
    let wanted = limit.min(MAX_JUMP_ITEMS) as u32;
    // SAFETY: `lists` is live on this thread and `GetList` returns an in-proc
    // shell item array that stays on this thread.
    let array: IObjectArray = unsafe { lists.GetList::<IObjectArray>(kind, wanted) }
        .map_err(|_| String::from("Windows could not read the jump list"))?;
    // SAFETY: `array` is live on this thread; the count bounds every GetAt.
    let count = unsafe { array.GetCount() }.unwrap_or(0).min(wanted);
    let mut items = Vec::new();
    for index in 0..count {
        // SAFETY: `index` is below the count Windows just returned.
        let Ok(unknown) = (unsafe { array.GetAt::<IUnknown>(index) }) else {
            continue;
        };
        let Ok(item) = unknown.cast::<IShellItem>() else {
            // Shell links and other non-item payloads are skipped honestly.
            continue;
        };
        let Some(title) = shell_item_name(&item, SIGDN_NORMALDISPLAY) else {
            continue;
        };
        let Some(target) = shell_item_target(&item) else {
            continue;
        };
        items.push(AppJumpItem { title, target });
    }
    Ok(items)
}

/// Read one display name from a shell item and free the task string.
fn shell_item_name(item: &IShellItem, kind: SIGDN) -> Option<String> {
    // SAFETY: `item` is live on this thread; `GetDisplayName` returns a
    // task-allocated NUL-terminated string freed exactly once below.
    let pointer = unsafe { item.GetDisplayName(kind) }.ok()?;
    // SAFETY: the Shell returned a NUL-terminated task-allocated UTF-16 string.
    let value = unsafe { pointer.to_string() }.ok();
    free_shell_string(pointer);
    value
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
}

/// Resolve one shell item to a filesystem path or an http/https URL.
fn shell_item_target(item: &IShellItem) -> Option<AppJumpTarget> {
    if let Some(path) = shell_item_name(item, SIGDN_FILESYSPATH) {
        return validate_path(Path::new(&path))
            .ok()
            .map(AppJumpTarget::Path);
    }
    let parsing = shell_item_name(item, SIGDN_DESKTOPABSOLUTEPARSING)?;
    let target = AppJumpTarget::Url(parsing);
    validate_jump_target(&target).ok()
}
