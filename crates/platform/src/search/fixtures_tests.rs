use super::*;
use crate::search::types::{SearchScope, SectionKind};

#[test]
fn fixture_corpus_is_synthetic_and_deterministic() {
    let corpus = fixture_corpus();
    assert_eq!(corpus, fixture_corpus());
    let debug = format!("{corpus:?}");
    assert!(!debug.contains("Users"), "personal path leaked: {debug}");
    assert!(!debug.contains("AppData"), "profile path leaked: {debug}");
    for app in &corpus.apps {
        assert!(
            app.id.as_str().starts_with(r"c:\openotch")
                || app
                    .id
                    .as_str()
                    .starts_with(r"shell:appsfolder\openotch.synthetic"),
            "unexpected app id {}",
            app.id.as_str()
        );
        match &app.launcher {
            CatalogLauncher::Exe(path) | CatalogLauncher::Shortcut(path) => {
                assert!(path.to_string_lossy().starts_with(r"C:\Openotch"));
            }
            CatalogLauncher::Aumid(value) => assert!(value.starts_with("Openotch.Synthetic.")),
        }
    }
    for file in corpus.files.iter() {
        assert!(file.path.starts_with(r"C:\Openotch"), "{}", file.path);
    }
    assert!(
        corpus
            .files
            .iter()
            .any(|file| file.name == "Note Keeper.exe" && !file.is_dir)
    );
    assert!(
        corpus
            .files
            .iter()
            .any(|file| file.name == "Notes" && file.is_dir)
    );
    for file in &corpus.recent_files {
        assert!(file.path.starts_with(r"C:\Openotch"), "{}", file.path);
    }
    for bookmark in &corpus.bookmarks {
        assert!(bookmark.url.contains(".test"), "{}", bookmark.url);
    }
    let first = fixture_snapshot(SearchScope::Start, "aurora", FIXTURE_NOW_UNIX_SECS);
    let second = fixture_snapshot(SearchScope::Start, "aurora", FIXTURE_NOW_UNIX_SECS);
    assert_eq!(first, second);
}

#[test]
fn fixture_snapshots_respect_scope_and_empty_query_sections() {
    let start = fixture_snapshot(SearchScope::Start, "aurora", FIXTURE_NOW_UNIX_SECS);
    assert_eq!(start.request, QueryId(1));
    assert!(snapshot_has_section(&start, SectionKind::Apps));
    assert!(!snapshot_has_section(&start, SectionKind::Bookmarks));
    assert!(!snapshot_has_section(&start, SectionKind::Web));
    assert_eq!(start.sections[0].hits[0].title, "Aurora Notes");

    let global = fixture_snapshot(SearchScope::Global, "docs", FIXTURE_NOW_UNIX_SECS);
    assert!(snapshot_has_section(&global, SectionKind::Bookmarks));
    let web = global.sections.last().expect("sections");
    assert_eq!(web.kind, SectionKind::Web);
    assert_eq!(web.hits.len(), 1);
    let start_docs = fixture_snapshot(SearchScope::Start, "docs", FIXTURE_NOW_UNIX_SECS);
    assert!(!snapshot_has_section(&start_docs, SectionKind::Bookmarks));
    assert!(!snapshot_has_section(&start_docs, SectionKind::Web));

    let recent = fixture_snapshot(SearchScope::Start, "", FIXTURE_NOW_UNIX_SECS);
    assert_eq!(recent.sections.len(), 1);
    assert_eq!(recent.sections[0].kind, SectionKind::Recent);
    let titles: Vec<&str> = recent.sections[0]
        .hits
        .iter()
        .map(|hit| hit.title.as_str())
        .collect();
    assert!(titles.contains(&"Aurora Notes"));
    assert!(titles.contains(&"Project plan.docx"));
    let global_recent = fixture_snapshot(SearchScope::Global, "   ", FIXTURE_NOW_UNIX_SECS);
    assert_eq!(global_recent.sections.len(), 1);
    assert_eq!(global_recent.sections[0].kind, SectionKind::Recent);
    assert!(!snapshot_has_section(&global_recent, SectionKind::Web));
}

#[test]
fn fixture_query_uses_default_limit_and_request_id() {
    let request = fixture_query(SearchScope::Global, "notes");
    assert_eq!(request.request, QueryId(1));
    assert_eq!(request.scope, SearchScope::Global);
    assert_eq!(request.text, "notes");
    assert_eq!(
        request.file_limit,
        crate::search::settings::DEFAULT_FILE_LIMIT
    );
}

#[test]
fn fixture_note_query_covers_files_and_folder_rows() {
    let start = fixture_snapshot(SearchScope::Start, "note", FIXTURE_NOW_UNIX_SECS);
    let files = start
        .sections
        .iter()
        .find(|section| section.kind == SectionKind::Files)
        .expect("Files section for note");
    assert!(files.hits.iter().any(|hit| hit.title == "Note Keeper.exe"));
    assert!(files.hits.iter().any(|hit| hit.title == "Notes"));
    assert!(files.hits.iter().any(|hit| hit.title == "Design notes.md"));
}
