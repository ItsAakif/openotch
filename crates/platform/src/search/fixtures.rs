//! Synthetic search fixtures shared by tests and future headless scenes.
//!
//! Every app, path, bookmark and usage record is invented under `C:\Openotch`
//! and the reserved `.test` domain; nothing here reads a real user profile,
//! clock, network or filesystem.

use std::path::PathBuf;
use std::sync::Arc;

use super::engine::{SearchCorpus, query};
use super::settings::{DEFAULT_FILE_LIMIT, SearchSettings};
use super::types::{
    ActionTarget, AppId, CatalogLauncher, IndexStatus, QueryId, RecentFile, Revision, SearchApp,
    SearchBookmark, SearchFile, SearchQuery, SearchScope, SearchSnapshot, SectionKind,
    SettingsEntry,
};
use super::usage::UsageEntry;

/// Deterministic "now" for fixture queries, 2026-12-06 09:41 UTC.
pub const FIXTURE_NOW_UNIX_SECS: u64 = 1_796_550_060;

/// Build the synthetic corpus used by fixtures and scene placeholders.
#[must_use]
pub fn fixture_corpus() -> SearchCorpus {
    let aurora = app(
        r"c:\openotch\apps\auroranotes.exe",
        "Aurora Notes",
        CatalogLauncher::Exe(PathBuf::from(r"C:\Openotch\Apps\AuroraNotes.exe")),
    );
    let mut aurora = aurora;
    aurora.pinned = true;
    aurora.publisher = Some(String::from("Openotch Labs"));
    aurora.version = Some(String::from("2.4.0"));

    let mut blueprint = app(
        r"c:\openotch\apps\blueprintstudio.exe",
        "Blueprint Studio",
        CatalogLauncher::Exe(PathBuf::from(r"C:\Openotch\Apps\BlueprintStudio.exe")),
    );
    blueprint.publisher = Some(String::from("Openotch Labs"));
    blueprint.version = Some(String::from("1.8.2"));

    let cobalt = app(
        r"shell:appsfolder\openotch.synthetic.cobaltmail!app",
        "Cobalt Mail",
        CatalogLauncher::Aumid(String::from("Openotch.Synthetic.CobaltMail!App")),
    );
    let drift = app(
        r"c:\openotch\shortcuts\drift music.lnk",
        "Drift Music",
        CatalogLauncher::Shortcut(PathBuf::from(r"C:\Openotch\Shortcuts\Drift Music.lnk")),
    );
    let ember = app(
        r"c:\openotch\apps\embercalculator.exe",
        "Ember Calculator",
        CatalogLauncher::Exe(PathBuf::from(r"C:\Openotch\Apps\EmberCalculator.exe")),
    );
    let fjord = app(
        r"c:\openotch\apps\fjordreader.exe",
        "Fjord Reader",
        CatalogLauncher::Exe(PathBuf::from(r"C:\Openotch\Apps\FjordReader.exe")),
    );

    let settings = vec![
        settings_entry(
            "appearance",
            "Appearance",
            "theme",
            "Theme",
            &["shell", "color"],
        ),
        settings_entry(
            "search",
            "Search",
            "hypersearch",
            "HyperSearch",
            &["overlay", "shortcut", "alt space"],
        ),
        settings_entry(
            "search",
            "Search",
            "file_limit",
            "File result limit",
            &["files", "results"],
        ),
        settings_entry(
            "taskbar",
            "Taskbar",
            "layout",
            "Taskbar layout",
            &["centered", "split"],
        ),
    ];

    let files = vec![
        SearchFile::new(
            "Project plan.docx",
            r"C:\Openotch\Documents\Project plan.docx",
            false,
        ),
        SearchFile::new(
            "Design notes.md",
            r"C:\Openotch\Documents\Design notes.md",
            false,
        ),
        SearchFile::new("Screenshots", r"C:\Openotch\Pictures\Screenshots", true),
        SearchFile::new(
            "Weekly review.pdf",
            r"C:\Openotch\Archive\Reviews\Weekly review.pdf",
            false,
        ),
        SearchFile::new("Budget.xlsx", r"C:\Openotch\Documents\Budget.xlsx", false),
        SearchFile::new("Notes", r"C:\Openotch\Notes", true),
        SearchFile::new(
            "Note Keeper.exe",
            r"C:\Openotch\Apps\Note Keeper.exe",
            false,
        ),
    ];

    let recent_files = vec![
        RecentFile {
            name: String::from("Project plan.docx"),
            path: String::from(r"C:\Openotch\Documents\Project plan.docx"),
            used_unix_secs: FIXTURE_NOW_UNIX_SECS - 20,
        },
        RecentFile {
            name: String::from("Design notes.md"),
            path: String::from(r"C:\Openotch\Documents\Design notes.md"),
            used_unix_secs: FIXTURE_NOW_UNIX_SECS - 12 * 60,
        },
        RecentFile {
            name: String::from("Weekly review.pdf"),
            path: String::from(r"C:\Openotch\Archive\Reviews\Weekly review.pdf"),
            used_unix_secs: FIXTURE_NOW_UNIX_SECS - 2 * 3_600,
        },
    ];

    let bookmarks = vec![
        SearchBookmark {
            title: String::from("Openotch Docs"),
            url: String::from("https://docs.example.test/openotch"),
            folder: String::from("Bookmarks bar / Docs"),
        },
        SearchBookmark {
            title: String::from("Rust Reference"),
            url: String::from("https://docs.example.test/rust"),
            folder: String::from("Bookmarks bar / Programming"),
        },
        SearchBookmark {
            title: String::from("Design Tokens"),
            url: String::from("https://design.example.test/tokens"),
            folder: String::from("Other bookmarks"),
        },
        SearchBookmark {
            title: String::from("Example"),
            url: String::from("https://example.test/"),
            folder: String::from("Other bookmarks"),
        },
    ];

    let usage = vec![
        UsageEntry {
            target: ActionTarget::App {
                id: aurora.id.clone(),
                name: aurora.name.clone(),
                launcher: aurora.launcher.clone(),
            },
            count: 4,
            last_used_unix_secs: FIXTURE_NOW_UNIX_SECS - 30,
        },
        UsageEntry {
            target: ActionTarget::App {
                id: cobalt.id.clone(),
                name: cobalt.name.clone(),
                launcher: cobalt.launcher.clone(),
            },
            count: 1,
            last_used_unix_secs: FIXTURE_NOW_UNIX_SECS - 300,
        },
        UsageEntry {
            target: ActionTarget::File {
                path: String::from(r"C:\Openotch\Documents\Design notes.md"),
            },
            count: 2,
            last_used_unix_secs: FIXTURE_NOW_UNIX_SECS - 120,
        },
    ];

    SearchCorpus {
        apps: vec![aurora, blueprint, cobalt, drift, ember, fjord],
        pinned_apps: vec![AppId::new(r"c:\openotch\apps\auroranotes.exe")],
        settings,
        files: Arc::from(files),
        recent_files,
        bookmarks,
        usage,
        options: SearchSettings::default(),
        revision: Revision(1),
        index: IndexStatus::default(),
    }
}

/// Build a deterministic query for `scope` and `text`.
#[must_use]
pub fn fixture_query(scope: SearchScope, text: &str) -> SearchQuery {
    SearchQuery {
        request: QueryId(1),
        text: text.to_owned(),
        scope,
        file_limit: DEFAULT_FILE_LIMIT,
    }
}

/// Run the pure engine over [`fixture_corpus`] for `scope` and `text`.
#[must_use]
pub fn fixture_snapshot(scope: SearchScope, text: &str, now_unix_secs: u64) -> SearchSnapshot {
    let corpus = fixture_corpus();
    let request = fixture_query(scope, text);
    query(&corpus, &request, now_unix_secs)
}

/// Whether a snapshot contains `kind` in its sections.
#[must_use]
pub fn snapshot_has_section(snapshot: &SearchSnapshot, kind: SectionKind) -> bool {
    snapshot.sections.iter().any(|section| section.kind == kind)
}

fn app(id: &str, name: &str, launcher: CatalogLauncher) -> SearchApp {
    SearchApp {
        id: AppId::new(id),
        name: name.to_owned(),
        launcher,
        pinned: false,
        installed_at_unix_secs: FIXTURE_NOW_UNIX_SECS - 86_400,
        publisher: None,
        version: None,
    }
}

fn settings_entry(
    page: &str,
    page_title: &str,
    row: &str,
    title: &str,
    keywords: &[&str],
) -> SettingsEntry {
    SettingsEntry {
        page: page.to_owned(),
        page_title: page_title.to_owned(),
        row: row.to_owned(),
        title: title.to_owned(),
        keywords: keywords.iter().map(|word| (*word).to_owned()).collect(),
    }
}

#[cfg(test)]
#[path = "fixtures_tests.rs"]
mod tests;
