//! Hit builders and computed action capabilities for the ranking engine.

use std::path::Path;

use super::super::sanitize::{
    MAX_PATH_CHARS, MAX_SUBTITLE_CHARS, MAX_TITLE_CHARS, MAX_URL_CHARS, clean_path, clean_text,
    is_http_url,
};
use super::super::types::{
    ActionEntry, ActionTarget, CatalogLauncher, HitId, HitKind, IconRef, RecentFile,
    SearchActionKind, SearchBookmark, SearchFile, SearchGlyph, SearchHit, SettingsEntry,
};

const EXECUTABLE_EXTENSIONS: [&str; 5] = ["exe", "msi", "bat", "cmd", "com"];
const APP_PUBLISHER_CHARS: usize = 120;
const APP_VERSION_CHARS: usize = 64;

fn hit_id_for(kind: HitKind, target: &ActionTarget) -> HitId {
    let base = target.target_key();
    let id = match kind {
        HitKind::RecentApp | HitKind::RecentFile => format!("recent-{base}"),
        _ => base,
    };
    HitId::new(id)
}

pub(super) fn launcher_path_string(launcher: &CatalogLauncher) -> Option<String> {
    match launcher {
        CatalogLauncher::Exe(path) | CatalogLauncher::Shortcut(path) => {
            Some(path.to_string_lossy().into_owned())
        }
        CatalogLauncher::Aumid(_) => None,
    }
}

fn is_executable_path(path: &str) -> bool {
    Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            EXECUTABLE_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str())
        })
}

fn action_entry(
    action: SearchActionKind,
    label: &'static str,
    hint: Option<&'static str>,
    enabled: bool,
    reason: Option<&str>,
) -> ActionEntry {
    ActionEntry {
        action,
        label,
        hint,
        enabled,
        reason: reason.map(str::to_owned),
    }
}

fn app_actions(launcher: &CatalogLauncher) -> Vec<ActionEntry> {
    let has_path = launcher_path_string(launcher).is_some();
    let exe_like = match launcher {
        CatalogLauncher::Exe(path) => is_executable_path(&path.to_string_lossy()),
        CatalogLauncher::Shortcut(_) => true,
        CatalogLauncher::Aumid(_) => false,
    };
    vec![
        action_entry(SearchActionKind::Open, "Open", Some("Enter"), true, None),
        action_entry(
            SearchActionKind::RunAsAdmin,
            "Run as administrator",
            Some("Ctrl+Shift+Enter"),
            exe_like,
            (!exe_like).then_some("Run as administrator is only available for desktop apps"),
        ),
        action_entry(
            SearchActionKind::Reveal,
            "Reveal in Explorer",
            Some("Ctrl+Enter"),
            has_path,
            (!has_path).then_some("This app has no file location to reveal"),
        ),
        action_entry(SearchActionKind::PinToDock, "Pin to Dock", None, true, None),
        action_entry(
            SearchActionKind::PinToStart,
            "Pin to Start",
            None,
            false,
            Some("Pinning to Start is not available from Openotch"),
        ),
        action_entry(
            SearchActionKind::Uninstall,
            "Uninstall",
            None,
            false,
            Some("No matching uninstall entry was found"),
        ),
        action_entry(
            SearchActionKind::CopyPath,
            "Copy path",
            None,
            has_path,
            (!has_path).then_some("This app has no file path to copy"),
        ),
    ]
}

fn file_actions(path: &str, is_dir: bool) -> Vec<ActionEntry> {
    if is_dir {
        return vec![
            action_entry(SearchActionKind::Open, "Open", Some("Enter"), true, None),
            action_entry(
                SearchActionKind::Reveal,
                "Reveal in Explorer",
                Some("Ctrl+Enter"),
                true,
                None,
            ),
            action_entry(SearchActionKind::CopyPath, "Copy path", None, true, None),
        ];
    }
    let exe_like = is_executable_path(path);
    vec![
        action_entry(SearchActionKind::Open, "Open", Some("Enter"), true, None),
        action_entry(
            SearchActionKind::RunAsAdmin,
            "Run as administrator",
            Some("Ctrl+Shift+Enter"),
            exe_like,
            (!exe_like).then_some("Run as administrator is only available for executable files"),
        ),
        action_entry(
            SearchActionKind::Reveal,
            "Reveal in Explorer",
            Some("Ctrl+Enter"),
            true,
            None,
        ),
        action_entry(SearchActionKind::CopyPath, "Copy path", None, true, None),
    ]
}

fn simple_actions(label: &'static str) -> Vec<ActionEntry> {
    vec![action_entry(
        SearchActionKind::Open,
        label,
        Some("Enter"),
        true,
        None,
    )]
}

fn app_subtitle(publisher: Option<&str>, version: Option<&str>) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(publisher) = publisher {
        let cleaned = clean_text(publisher, APP_PUBLISHER_CHARS);
        if !cleaned.is_empty() {
            parts.push(cleaned);
        }
    }
    if let Some(version) = version {
        let cleaned = clean_text(version, APP_VERSION_CHARS);
        if !cleaned.is_empty() {
            parts.push(cleaned);
        }
    }
    if parts.is_empty() {
        String::from("App")
    } else {
        clean_text(&parts.join(" - "), MAX_SUBTITLE_CHARS)
    }
}

pub(super) fn make_app_hit(
    kind: HitKind,
    id: &crate::taskbar::AppId,
    raw_name: &str,
    launcher: &CatalogLauncher,
    publisher: Option<&str>,
    version: Option<&str>,
) -> Option<SearchHit> {
    let title = clean_text(raw_name, MAX_TITLE_CHARS);
    if title.is_empty() {
        return None;
    }
    let target = ActionTarget::App {
        id: id.clone(),
        name: title.clone(),
        launcher: launcher.clone(),
    };
    Some(SearchHit {
        id: hit_id_for(kind, &target),
        kind,
        subtitle: app_subtitle(publisher, version),
        icon: IconRef::App(id.clone()),
        actions: app_actions(launcher),
        primary: SearchActionKind::Open,
        title,
        target,
    })
}

pub(super) fn make_setting_hit(entry: &SettingsEntry) -> Option<SearchHit> {
    let page = clean_text(&entry.page, 64);
    let row = clean_text(&entry.row, 64);
    let title = clean_text(&entry.title, MAX_TITLE_CHARS);
    if page.is_empty() || row.is_empty() || title.is_empty() {
        return None;
    }
    let page_title = clean_text(&entry.page_title, 80);
    let page_label = if page_title.is_empty() {
        page.clone()
    } else {
        page_title
    };
    let subtitle = clean_text(&format!("Settings - {page_label}"), MAX_SUBTITLE_CHARS);
    let target = ActionTarget::Setting { page, row };
    Some(SearchHit {
        id: hit_id_for(HitKind::Setting, &target),
        kind: HitKind::Setting,
        title,
        subtitle,
        icon: IconRef::Glyph(SearchGlyph::Setting),
        actions: simple_actions("Open settings"),
        primary: SearchActionKind::Open,
        target,
    })
}

pub(super) fn make_file_hit(file: &SearchFile) -> Option<SearchHit> {
    let raw_path = clean_path(&file.path, MAX_PATH_CHARS);
    if raw_path.is_empty() {
        return None;
    }
    let cleaned_name = clean_text(&file.name, MAX_TITLE_CHARS);
    let title = if cleaned_name.is_empty() {
        last_path_component(&raw_path)
    } else {
        cleaned_name
    };
    if title.is_empty() {
        return None;
    }
    let is_dir = file.is_dir;
    let (kind, target, icon) = if is_dir {
        (
            HitKind::Folder,
            ActionTarget::Folder {
                path: raw_path.clone(),
            },
            IconRef::Glyph(SearchGlyph::Folder),
        )
    } else {
        (
            HitKind::File,
            ActionTarget::File {
                path: raw_path.clone(),
            },
            IconRef::Glyph(SearchGlyph::File),
        )
    };
    let parent = parent_folder(&raw_path);
    let subtitle = if parent.is_empty() {
        clean_text(if is_dir { "Folder" } else { "File" }, MAX_SUBTITLE_CHARS)
    } else {
        clean_text(&parent, MAX_SUBTITLE_CHARS)
    };
    Some(SearchHit {
        id: hit_id_for(kind, &target),
        kind,
        title,
        subtitle,
        icon,
        actions: file_actions(&raw_path, is_dir),
        primary: SearchActionKind::Open,
        target,
    })
}

pub(super) fn make_recent_file_hit(file: &RecentFile) -> Option<SearchHit> {
    let raw_path = clean_path(&file.path, MAX_PATH_CHARS);
    if raw_path.is_empty() {
        return None;
    }
    let cleaned_name = clean_text(&file.name, MAX_TITLE_CHARS);
    let title = if cleaned_name.is_empty() {
        last_path_component(&raw_path)
    } else {
        cleaned_name
    };
    if title.is_empty() {
        return None;
    }
    let target = ActionTarget::File {
        path: raw_path.clone(),
    };
    let parent = parent_folder(&raw_path);
    let subtitle = if parent.is_empty() {
        clean_text("File", MAX_SUBTITLE_CHARS)
    } else {
        clean_text(&parent, MAX_SUBTITLE_CHARS)
    };
    Some(SearchHit {
        id: hit_id_for(HitKind::RecentFile, &target),
        kind: HitKind::RecentFile,
        title,
        subtitle,
        icon: IconRef::Glyph(SearchGlyph::File),
        actions: file_actions(&raw_path, false),
        primary: SearchActionKind::Open,
        target,
    })
}

pub(super) fn make_bookmark_hit(bookmark: &SearchBookmark) -> Option<SearchHit> {
    let url = clean_path(&bookmark.url, MAX_URL_CHARS);
    if !is_http_url(&url) {
        return None;
    }
    let raw_title = clean_text(&bookmark.title, MAX_TITLE_CHARS);
    let title = if raw_title.is_empty() {
        url_host(&url)
    } else {
        raw_title
    };
    let title = if title.is_empty() {
        String::from("Bookmark")
    } else {
        title
    };
    let folder = clean_text(&bookmark.folder, MAX_SUBTITLE_CHARS);
    let subtitle = if folder.is_empty() {
        clean_text(&url, MAX_SUBTITLE_CHARS)
    } else {
        folder
    };
    let target = ActionTarget::Bookmark { url };
    Some(SearchHit {
        id: hit_id_for(HitKind::Bookmark, &target),
        kind: HitKind::Bookmark,
        title,
        subtitle,
        icon: IconRef::Glyph(SearchGlyph::Bookmark),
        actions: simple_actions("Open bookmark"),
        primary: SearchActionKind::Open,
        target,
    })
}

pub(super) fn web_hit(normalized_query: &str) -> SearchHit {
    let target = ActionTarget::Web {
        query: normalized_query.to_owned(),
    };
    let title = clean_text(
        &format!("Search the web for \"{normalized_query}\""),
        MAX_TITLE_CHARS,
    );
    SearchHit {
        id: hit_id_for(HitKind::Web, &target),
        kind: HitKind::Web,
        title,
        subtitle: String::from("Google Search"),
        icon: IconRef::Glyph(SearchGlyph::Web),
        actions: simple_actions("Search the web"),
        primary: SearchActionKind::Open,
        target,
    }
}

fn url_host(url: &str) -> String {
    let rest = url
        .split_once("://")
        .map_or(url, |(_, rest)| rest)
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("");
    clean_text(rest, MAX_TITLE_CHARS)
}

fn last_path_component(path: &str) -> String {
    let trimmed = path.trim_end_matches(['\\', '/']);
    trimmed
        .rsplit(['\\', '/'])
        .next()
        .map_or(String::new(), |name| clean_text(name, MAX_TITLE_CHARS))
}

fn parent_folder(path: &str) -> String {
    let trimmed = path.trim_end_matches(['\\', '/']);
    match trimmed.rfind(['\\', '/']) {
        Some(index) if index > 0 => trimmed[..index].to_owned(),
        _ => String::new(),
    }
}
