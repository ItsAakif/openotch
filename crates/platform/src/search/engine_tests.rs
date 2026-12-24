use std::path::PathBuf;
use std::sync::Arc;

use super::*;
use crate::search::sanitize::{MAX_SUBTITLE_CHARS, MAX_TITLE_CHARS};
use crate::search::types::{
    ActionEntry, ActionTarget, AppId, CatalogLauncher, QueryId, RecentFile, SearchActionKind,
    SearchApp, SearchBookmark, SearchFile, SearchQuery, SearchScope, SearchSnapshot, SectionKind,
    SettingsEntry,
};
use crate::search::usage::UsageEntry;

fn app(id: &str, name: &str) -> SearchApp {
    SearchApp::new(
        AppId::new(id),
        name,
        CatalogLauncher::Exe(PathBuf::from(format!(r"C:\Openotch\Apps\{id}.exe"))),
    )
}

fn push_file(corpus: &mut SearchCorpus, file: SearchFile) {
    let mut files = corpus.files.to_vec();
    files.push(file);
    corpus.files = Arc::from(files);
}

fn request(text: &str, scope: SearchScope) -> SearchQuery {
    SearchQuery {
        request: QueryId(1),
        text: text.to_owned(),
        scope,
        file_limit: 7,
    }
}

fn section(snapshot: &SearchSnapshot, kind: SectionKind) -> Option<&SearchSection> {
    snapshot
        .sections
        .iter()
        .find(|section| section.kind == kind)
}

fn titles(snapshot: &SearchSnapshot, kind: SectionKind) -> Vec<String> {
    section(snapshot, kind)
        .map(|section| section.hits.iter().map(|hit| hit.title.clone()).collect())
        .unwrap_or_default()
}

fn find_action(actions: &[ActionEntry], kind: SearchActionKind) -> &ActionEntry {
    actions
        .iter()
        .find(|entry| entry.action == kind)
        .expect("action row")
}

fn app_target(app: &SearchApp) -> ActionTarget {
    ActionTarget::App {
        id: app.id.clone(),
        name: app.name.clone(),
        launcher: app.launcher.clone(),
    }
}

#[test]
fn normalize_query_strips_controls_collapses_space_and_lowercases_unicode() {
    assert_eq!(
        normalize_query("  Aurora\t\t  NOTES\u{0007}  "),
        "aurora notes"
    );
    assert_eq!(
        normalize_query("\u{00dc}BER Caf\u{00e9}"),
        "\u{00fc}ber caf\u{00e9}"
    );
    assert_eq!(normalize_query(" \u{0000}\t\n "), "");
    let long = "A".repeat(10_000);
    let normalized = normalize_query(&long);
    assert_eq!(normalized.chars().count(), MAX_QUERY_CHARS);
    let many = (0..20)
        .map(|index| format!("word{index}"))
        .collect::<Vec<_>>()
        .join(" ");
    let tokenized = normalize_query(&many);
    assert_eq!(query_tokens(&tokenized).len(), MAX_QUERY_TOKENS);
}

#[test]
fn overlong_control_and_unicode_inputs_never_panic_and_stay_bounded() {
    let mut corpus = SearchCorpus::default();
    let mut long_app = app(
        "long",
        &format!("{}\u{0001}\n{}", "A".repeat(400), "Z".repeat(400)),
    );
    long_app.publisher = Some(format!("Publisher\u{0002}{}", "p".repeat(400)));
    corpus.apps.push(long_app);
    let mut dirty_path = String::from(r"C:\Openotch\Docs\");
    dirty_path.push_str(&"x".repeat(1000));
    dirty_path.push('\u{0004}');
    push_file(
        &mut corpus,
        SearchFile::new(format!("{}\u{0003}", "F".repeat(400)), dirty_path, false),
    );
    let long_query = SearchQuery {
        request: QueryId(9),
        text: format!(" {}\t\u{0007} ", "A\u{00dc}".repeat(5_000)),
        scope: SearchScope::Global,
        file_limit: 255,
    };
    let snapshot = query(&corpus, &long_query, 1_796_550_060);
    assert!(snapshot.query.chars().count() <= MAX_QUERY_CHARS);
    assert!(!snapshot.query.chars().any(char::is_control));
    for section in &snapshot.sections {
        for hit in &section.hits {
            assert!(hit.title.chars().count() <= MAX_TITLE_CHARS);
            assert!(hit.subtitle.chars().count() <= MAX_SUBTITLE_CHARS);
            assert!(!hit.title.chars().any(char::is_control));
            assert!(!hit.subtitle.chars().any(char::is_control));
        }
    }
    let control_only = request("\u{0000}\t\n", SearchScope::Start);
    let empty = query(&corpus, &control_only, 1_796_550_060);
    assert!(empty.sections.is_empty());
    assert!(empty.empty_reason.is_some());
}

#[test]
fn match_tiers_rank_exact_prefix_word_start_substring_initials_and_path() {
    let mut corpus = SearchCorpus::default();
    for (id, name) in [
        ("a1", "Cal"),
        ("a2", "Calendar"),
        ("a3", "My Calendar"),
        ("a4", "Recalibrate"),
        ("a5", "Classic Alarm List"),
    ] {
        corpus.apps.push(app(id, name));
    }
    let snapshot = query(&corpus, &request("cal", SearchScope::Start), 1_796_550_060);
    assert_eq!(
        titles(&snapshot, SectionKind::Apps),
        vec![
            "Cal",
            "Calendar",
            "My Calendar",
            "Recalibrate",
            "Classic Alarm List"
        ]
    );
    assert!(
        !section(&snapshot, SectionKind::Apps)
            .expect("apps")
            .truncated
    );

    let mut files = SearchCorpus::default();
    for (name, path) in [
        ("proj", r"C:\Openotch\Notes\proj"),
        ("projects", r"C:\Openotch\Notes\projects"),
        ("my proj", r"C:\Openotch\Notes\my proj"),
        ("xproj", r"C:\Openotch\Notes\xproj"),
        ("P R O J", r"C:\Openotch\Notes\P R O J"),
        ("notes", r"C:\Openotch\Projects\notes"),
    ] {
        push_file(&mut files, SearchFile::new(name, path, false));
    }
    let snapshot = query(&files, &request("proj", SearchScope::Start), 1_796_550_060);
    assert_eq!(
        titles(&snapshot, SectionKind::Files),
        vec!["proj", "projects", "my proj", "xproj", "P R O J", "notes"]
    );
}

#[test]
fn path_depth_penalty_prefers_shallower_files() {
    let mut corpus = SearchCorpus::default();
    push_file(
        &mut corpus,
        SearchFile::new("report", r"C:\Openotch\A\B\C\report", false),
    );
    push_file(
        &mut corpus,
        SearchFile::new("report", r"C:\Openotch\report", false),
    );
    let snapshot = query(
        &corpus,
        &request("report", SearchScope::Start),
        1_796_550_060,
    );
    let hits = &section(&snapshot, SectionKind::Files).expect("files").hits;
    assert_eq!(
        hits[0].target,
        ActionTarget::File {
            path: String::from(r"C:\Openotch\report")
        }
    );
    assert_eq!(
        hits[1].target,
        ActionTarget::File {
            path: String::from(r"C:\Openotch\A\B\C\report")
        }
    );
}

#[test]
fn recent_file_recency_boost_ranks_matching_files() {
    let now = 1_796_550_060;
    let mut corpus = SearchCorpus::default();
    push_file(
        &mut corpus,
        SearchFile::new("Report A.txt", r"C:\Openotch\Documents\Report A.txt", false),
    );
    push_file(
        &mut corpus,
        SearchFile::new("Report B.txt", r"C:\Openotch\Documents\Report B.txt", false),
    );
    corpus.recent_files.push(RecentFile {
        name: String::from("Report B.txt"),
        path: String::from(r"C:\Openotch\Documents\Report B.txt"),
        used_unix_secs: now - 10,
    });
    let snapshot = query(&corpus, &request("report", SearchScope::Start), now);
    assert_eq!(
        titles(&snapshot, SectionKind::Files),
        vec!["Report B.txt", "Report A.txt"]
    );
}

#[test]
fn multi_token_requires_every_token_and_prefers_title_matches() {
    let mut corpus = SearchCorpus::default();
    corpus.apps.push(app("a1", "Blue Notes"));
    corpus.apps.push(app("a2", "Blue Sky"));
    let mut split = app("a3", "Notes Archive");
    split.publisher = Some(String::from("Blue"));
    corpus.apps.push(split);
    push_file(
        &mut corpus,
        SearchFile::new("notes", r"C:\Openotch\Blue\notes", false),
    );
    push_file(
        &mut corpus,
        SearchFile::new("blue", r"C:\Openotch\Other\blue", false),
    );
    let snapshot = query(
        &corpus,
        &request("blue notes", SearchScope::Start),
        1_796_550_060,
    );
    assert_eq!(
        titles(&snapshot, SectionKind::Apps),
        vec!["Blue Notes", "Notes Archive"]
    );
    assert_eq!(titles(&snapshot, SectionKind::Files), vec!["notes"]);
}

#[test]
fn stable_ties_use_title_and_id_even_with_shuffled_corpus_order() {
    let mut forward = SearchCorpus::default();
    forward.apps.push(app("b", "Aurora"));
    forward.apps.push(app("a", "Aurora"));
    forward.apps.push(app("c", "aurora"));
    let mut reversed = SearchCorpus::default();
    reversed.apps.push(app("c", "aurora"));
    reversed.apps.push(app("a", "Aurora"));
    reversed.apps.push(app("b", "Aurora"));
    let query_text = request("aurora", SearchScope::Start);
    let first = query(&forward, &query_text, 1_796_550_060);
    let second = query(&reversed, &query_text, 1_796_550_060);
    assert_eq!(first, second);
    let ids: Vec<&str> = section(&first, SectionKind::Apps)
        .expect("apps")
        .hits
        .iter()
        .map(|hit| hit.id.as_str())
        .collect();
    assert_eq!(ids, vec!["app:a", "app:b", "app:c"]);
}

#[test]
fn pinned_and_usage_boosts_change_order_within_bounds() {
    let mut corpus = SearchCorpus::default();
    let pinned = app("z", "Aurora");
    let mut pinned = pinned;
    pinned.pinned = true;
    corpus.apps.push(app("u", "Aurora"));
    corpus.apps.push(app("s", "Aurora"));
    corpus.apps.push(pinned);
    let snapshot = query(
        &corpus,
        &request("aurora", SearchScope::Start),
        1_796_550_060,
    );
    let ids: Vec<&str> = section(&snapshot, SectionKind::Apps)
        .expect("apps")
        .hits
        .iter()
        .map(|hit| hit.id.as_str())
        .collect();
    assert_eq!(ids, vec!["app:z", "app:s", "app:u"]);

    let mut usage_corpus = SearchCorpus::default();
    let u = app("u", "Aurora");
    let v = app("v", "Aurora");
    usage_corpus.apps.push(u.clone());
    usage_corpus.apps.push(v.clone());
    usage_corpus.usage.push(UsageEntry {
        target: app_target(&v),
        count: 1,
        last_used_unix_secs: 1_796_550_060 - 30,
    });
    let snapshot = query(
        &usage_corpus,
        &request("aurora", SearchScope::Start),
        1_796_550_060,
    );
    let ids: Vec<&str> = section(&snapshot, SectionKind::Apps)
        .expect("apps")
        .hits
        .iter()
        .map(|hit| hit.id.as_str())
        .collect();
    assert_eq!(ids, vec!["app:v", "app:u"]);

    usage_corpus.usage.clear();
    usage_corpus.usage.push(UsageEntry {
        target: app_target(&v),
        count: 1,
        last_used_unix_secs: 1_796_550_060 - 10,
    });
    usage_corpus.usage.push(UsageEntry {
        target: app_target(&u),
        count: 20,
        last_used_unix_secs: 1_796_550_060 - 1_000_000,
    });
    let snapshot = query(
        &usage_corpus,
        &request("aurora", SearchScope::Start),
        1_796_550_060,
    );
    let ids: Vec<&str> = section(&snapshot, SectionKind::Apps)
        .expect("apps")
        .hits
        .iter()
        .map(|hit| hit.id.as_str())
        .collect();
    assert_eq!(ids, vec!["app:v", "app:u"]);

    let saturated = UsageEntry {
        target: app_target(&u),
        count: u32::MAX,
        last_used_unix_secs: 1_796_550_060,
    };
    assert_eq!(usage_boost(&saturated, 1_796_550_060), 620);
    let ancient = UsageEntry {
        target: app_target(&u),
        count: 0,
        last_used_unix_secs: 0,
    };
    assert_eq!(usage_boost(&ancient, 1_796_550_060), 0);
}

fn matching_corpus(files: usize) -> SearchCorpus {
    let mut corpus = SearchCorpus::default();
    for index in 0..6 {
        corpus
            .apps
            .push(app(&format!("app{index}"), &format!("Match App {index}")));
    }
    for index in 0..4 {
        corpus.settings.push(SettingsEntry::new(
            "page",
            "Page",
            format!("row{index}"),
            format!("Match Setting {index}"),
        ));
    }
    for index in 0..files {
        push_file(
            &mut corpus,
            SearchFile::new(
                format!("match {index}"),
                format!(r"C:\Openotch\Files\match {index}.txt"),
                false,
            ),
        );
    }
    for index in 0..5 {
        corpus.bookmarks.push(SearchBookmark {
            title: format!("Match Bookmark {index}"),
            url: format!("https://example.test/{index}"),
            folder: String::from("Docs"),
        });
    }
    corpus
}

#[test]
fn scope_sections_caps_truncation_and_web_last_in_global_only() {
    let corpus = matching_corpus(10);
    let start = query(
        &corpus,
        &request("match", SearchScope::Start),
        1_796_550_060,
    );
    let kinds: Vec<SectionKind> = start.sections.iter().map(|section| section.kind).collect();
    assert_eq!(
        kinds,
        vec![SectionKind::Apps, SectionKind::Settings, SectionKind::Files]
    );
    let apps = section(&start, SectionKind::Apps).expect("apps");
    assert_eq!(apps.hits.len(), APPS_CAP);
    assert!(apps.truncated);
    let settings = section(&start, SectionKind::Settings).expect("settings");
    assert_eq!(settings.hits.len(), SETTINGS_CAP);
    assert!(settings.truncated);
    let files = section(&start, SectionKind::Files).expect("files");
    assert_eq!(files.hits.len(), 7);
    assert!(files.truncated);
    assert!(section(&start, SectionKind::Bookmarks).is_none());
    assert!(section(&start, SectionKind::Web).is_none());

    let global = query(
        &corpus,
        &request("match", SearchScope::Global),
        1_796_550_060,
    );
    let kinds: Vec<SectionKind> = global.sections.iter().map(|section| section.kind).collect();
    assert_eq!(
        kinds,
        vec![
            SectionKind::Apps,
            SectionKind::Settings,
            SectionKind::Files,
            SectionKind::Bookmarks,
            SectionKind::Web
        ]
    );
    let bookmarks = section(&global, SectionKind::Bookmarks).expect("bookmarks");
    assert_eq!(bookmarks.hits.len(), BOOKMARKS_CAP);
    assert!(bookmarks.truncated);
    let web = section(&global, SectionKind::Web).expect("web");
    assert_eq!(web.hits.len(), 1);
    assert_eq!(
        web.hits[0].target,
        ActionTarget::Web {
            query: String::from("match")
        }
    );
    assert_eq!(web.hits[0].kind, HitKind::Web);
    assert_eq!(
        global.sections.last().map(|section| section.kind),
        Some(SectionKind::Web)
    );
    assert!(global.empty_reason.is_none());
}

#[test]
fn file_limit_is_honored_clamped_and_total_rows_stay_bounded() {
    let corpus = matching_corpus(10);
    let mut request_two = request("match", SearchScope::Start);
    request_two.file_limit = 2;
    let snapshot = query(&corpus, &request_two, 1_796_550_060);
    let files = section(&snapshot, SectionKind::Files).expect("files");
    assert_eq!(files.hits.len(), 2);
    assert!(files.truncated);

    request_two.file_limit = 0;
    let snapshot = query(&corpus, &request_two, 1_796_550_060);
    assert_eq!(
        section(&snapshot, SectionKind::Files)
            .expect("files")
            .hits
            .len(),
        usize::from(MIN_FILE_LIMIT)
    );

    let many = matching_corpus(16);
    let mut maximum = request("match", SearchScope::Global);
    maximum.file_limit = 255;
    let snapshot = query(&many, &maximum, 1_796_550_060);
    let total: usize = snapshot
        .sections
        .iter()
        .map(|section| section.hits.len())
        .sum();
    assert_eq!(total, MAX_SNAPSHOT_ROWS);
    let files = section(&snapshot, SectionKind::Files).expect("files");
    assert!(files.truncated);
    assert_eq!(files.hits.len(), 12);
    assert!(section(&snapshot, SectionKind::Web).is_some());
}

#[test]
fn query_with_no_local_hits_keeps_web_only_in_global_and_empty_reason() {
    let mut corpus = SearchCorpus::default();
    corpus.bookmarks.push(SearchBookmark {
        title: String::from("Zebra"),
        url: String::from("https://example.test/zebra"),
        folder: String::from("Docs"),
    });
    let start = query(
        &corpus,
        &request("zebra", SearchScope::Start),
        1_796_550_060,
    );
    assert!(start.sections.is_empty(), "bookmarks stay out of Start");
    let reason = start.empty_reason.expect("empty reason");
    assert!(reason.contains("No results for \"zebra\""), "{reason}");
    let global = query(
        &corpus,
        &request("giraffe", SearchScope::Global),
        1_796_550_060,
    );
    assert_eq!(global.sections.len(), 1);
    assert_eq!(global.sections[0].kind, SectionKind::Web);
    assert!(global.empty_reason.is_some());
}

#[test]
fn bookmarks_require_enabled_setting_and_http_urls() {
    let mut corpus = SearchCorpus::default();
    corpus.bookmarks.push(SearchBookmark {
        title: String::from("Match Secure"),
        url: String::from("https://example.test/secure"),
        folder: String::from("Docs"),
    });
    corpus.bookmarks.push(SearchBookmark {
        title: String::from("Match Plain"),
        url: String::from("http://example.test/plain"),
        folder: String::from("Docs"),
    });
    corpus.bookmarks.push(SearchBookmark {
        title: String::from("Match Script"),
        url: String::from("javascript:alert(1)"),
        folder: String::from("Docs"),
    });
    let enabled = query(
        &corpus,
        &request("match", SearchScope::Global),
        1_796_550_060,
    );
    let bookmarks = section(&enabled, SectionKind::Bookmarks).expect("bookmarks");
    assert_eq!(bookmarks.hits.len(), 2);
    assert!(bookmarks.hits.iter().all(|hit| hit.target
        != ActionTarget::Bookmark {
            url: String::from("javascript:alert(1)")
        }));

    corpus.options.search_bookmarks = false;
    let disabled = query(
        &corpus,
        &request("match", SearchScope::Global),
        1_796_550_060,
    );
    assert!(section(&disabled, SectionKind::Bookmarks).is_none());
    assert!(section(&disabled, SectionKind::Web).is_some());
    assert!(disabled.empty_reason.is_some());
}

#[test]
fn empty_query_returns_recent_or_an_honest_empty_reason() {
    let now = 1_796_550_060;
    let mut corpus = SearchCorpus::default();
    let aurora = app("aurora", "Aurora Notes");
    corpus.apps.push(aurora.clone());
    corpus.usage.push(UsageEntry {
        target: app_target(&aurora),
        count: 2,
        last_used_unix_secs: now - 10,
    });
    corpus.recent_files.push(RecentFile {
        name: String::from("Report.txt"),
        path: String::from(r"C:\Openotch\Documents\Report.txt"),
        used_unix_secs: now - 20,
    });
    corpus.recent_files.push(RecentFile {
        name: String::from("Older.txt"),
        path: String::from(r"C:\Openotch\Documents\Older.txt"),
        used_unix_secs: now - 50,
    });
    let snapshot = query(&corpus, &request("", SearchScope::Start), now);
    assert_eq!(snapshot.sections.len(), 1);
    assert_eq!(snapshot.sections[0].kind, SectionKind::Recent);
    let recent = &snapshot.sections[0].hits;
    assert_eq!(recent[0].kind, HitKind::RecentApp);
    assert_eq!(recent[0].title, "Aurora Notes");
    assert!(
        recent[0]
            .actions
            .iter()
            .any(|entry| entry.action == SearchActionKind::PinToStart && entry.enabled)
    );
    assert_eq!(
        find_action(&recent[0].actions, SearchActionKind::Reveal).label,
        "Open file location"
    );
    assert_eq!(recent[1].kind, HitKind::RecentFile);
    assert_eq!(recent[1].title, "Report.txt");
    assert_eq!(recent[2].title, "Older.txt");
    assert!(snapshot.empty_reason.is_none());

    let global_empty = query(&corpus, &request(" \t\n", SearchScope::Global), now);
    assert_eq!(global_empty.sections.len(), 1);
    assert_eq!(global_empty.sections[0].kind, SectionKind::Recent);

    corpus.options.show_recent_when_empty = false;
    let disabled = query(&corpus, &request("", SearchScope::Global), now);
    assert!(disabled.sections.is_empty());
    assert!(
        disabled
            .empty_reason
            .as_deref()
            .is_some_and(|reason| reason.contains("Start typing"))
    );

    let empty = query(
        &SearchCorpus::default(),
        &request("", SearchScope::Start),
        now,
    );
    assert!(empty.sections.is_empty());
    assert!(empty.empty_reason.is_some());
}

#[test]
fn recent_rows_are_capped_at_eight_and_marked_truncated() {
    let now = 1_796_550_060;
    let mut corpus = SearchCorpus::default();
    for index in 0..10 {
        let item = app(&format!("app{index}"), &format!("Recent App {index}"));
        corpus.apps.push(item.clone());
        corpus.usage.push(UsageEntry {
            target: app_target(&item),
            count: 1,
            last_used_unix_secs: now - index as u64,
        });
    }
    corpus.recent_files.push(RecentFile {
        name: String::from("Extra.txt"),
        path: String::from(r"C:\Openotch\Extra.txt"),
        used_unix_secs: now + 10,
    });
    let snapshot = query(&corpus, &request("", SearchScope::Start), now);
    let recent = &snapshot.sections[0];
    assert_eq!(recent.kind, SectionKind::Recent);
    assert_eq!(recent.hits.len(), RECENT_CAP);
    assert!(recent.truncated);
    assert_eq!(recent.hits[0].title, "Extra.txt");
}

#[test]
fn actions_are_computed_per_hit_kind_and_capability() {
    let mut corpus = SearchCorpus::default();
    corpus.apps.push(SearchApp::new(
        AppId::new("exe"),
        "Probe Exe",
        CatalogLauncher::Exe(PathBuf::from(r"C:\Openotch\Apps\Probe.exe")),
    ));
    corpus.apps.push(SearchApp::new(
        AppId::new("packaged"),
        "Probe Packaged",
        CatalogLauncher::Aumid(String::from("Openotch.Synthetic.Probe!App")),
    ));
    push_file(
        &mut corpus,
        SearchFile::new(
            "Probe Setup.exe",
            r"C:\Openotch\Files\Probe Setup.exe",
            false,
        ),
    );
    push_file(
        &mut corpus,
        SearchFile::new(
            "Probe Notes.txt",
            r"C:\Openotch\Files\Probe Notes.txt",
            false,
        ),
    );
    push_file(
        &mut corpus,
        SearchFile::new("Probe Docs", r"C:\Openotch\Files\Probe Docs", true),
    );
    corpus.settings.push(SettingsEntry::new(
        "search",
        "Search",
        "probe",
        "Probe Setting",
    ));
    corpus.bookmarks.push(SearchBookmark {
        title: String::from("Probe Bookmark"),
        url: String::from("https://example.test/probe"),
        folder: String::from("Docs"),
    });
    let snapshot = query(
        &corpus,
        &request("probe", SearchScope::Global),
        1_796_550_060,
    );

    let apps = &section(&snapshot, SectionKind::Apps).expect("apps").hits;
    let exe_app = apps
        .iter()
        .find(|hit| hit.title == "Probe Exe")
        .expect("exe app");
    assert_eq!(exe_app.primary, SearchActionKind::Open);
    let exe_actions = &exe_app.actions;
    assert!(find_action(exe_actions, SearchActionKind::Open).enabled);
    assert!(find_action(exe_actions, SearchActionKind::RunAsAdmin).enabled);
    let reveal = find_action(exe_actions, SearchActionKind::Reveal);
    assert!(reveal.enabled);
    assert_eq!(reveal.label, "Open file location");
    assert_eq!(reveal.hint, Some("Ctrl+Enter"));
    assert!(find_action(exe_actions, SearchActionKind::PinToDock).enabled);
    let pin_start = find_action(exe_actions, SearchActionKind::PinToStart);
    assert!(pin_start.enabled);
    assert_eq!(pin_start.label, "Pin to Start");
    assert!(pin_start.reason.is_none());
    let uninstall = find_action(exe_actions, SearchActionKind::Uninstall);
    assert!(
        uninstall.enabled,
        "Uninstall is available for every app hit"
    );
    assert!(uninstall.reason.is_none());
    assert!(find_action(exe_actions, SearchActionKind::CopyPath).enabled);

    let packaged = apps
        .iter()
        .find(|hit| hit.title == "Probe Packaged")
        .expect("packaged app");
    assert!(!find_action(&packaged.actions, SearchActionKind::RunAsAdmin).enabled);
    let packaged_reveal = find_action(&packaged.actions, SearchActionKind::Reveal);
    assert!(!packaged_reveal.enabled);
    assert_eq!(packaged_reveal.label, "Open file location");
    assert_eq!(
        packaged_reveal.reason.as_deref(),
        Some("This app has no file location available")
    );
    let packaged_pin = find_action(&packaged.actions, SearchActionKind::PinToStart);
    assert!(packaged_pin.enabled);
    assert!(packaged_pin.reason.is_none());
    assert!(!find_action(&packaged.actions, SearchActionKind::CopyPath).enabled);

    let files = &section(&snapshot, SectionKind::Files).expect("files").hits;
    let setup = files
        .iter()
        .find(|hit| hit.title == "Probe Setup.exe")
        .expect("setup");
    assert!(find_action(&setup.actions, SearchActionKind::RunAsAdmin).enabled);
    let notes = files
        .iter()
        .find(|hit| hit.title == "Probe Notes.txt")
        .expect("notes");
    let notes_admin = find_action(&notes.actions, SearchActionKind::RunAsAdmin);
    assert!(!notes_admin.enabled);
    assert!(notes_admin.reason.is_some());
    let docs = files
        .iter()
        .find(|hit| hit.title == "Probe Docs")
        .expect("docs");
    assert_eq!(docs.kind, HitKind::Folder);
    assert!(find_action(&docs.actions, SearchActionKind::Open).enabled);
    let docs_reveal = find_action(&docs.actions, SearchActionKind::Reveal);
    assert!(docs_reveal.enabled);
    assert_eq!(docs_reveal.label, "Reveal in Explorer");
    assert_eq!(docs_reveal.hint, Some("Ctrl+Enter"));
    assert!(find_action(&docs.actions, SearchActionKind::CopyPath).enabled);
    let setup_reveal = find_action(&setup.actions, SearchActionKind::Reveal);
    assert_eq!(setup_reveal.label, "Reveal in Explorer");
    assert!(
        docs.actions
            .iter()
            .all(|entry| entry.action != SearchActionKind::RunAsAdmin)
    );

    let setting = &section(&snapshot, SectionKind::Settings)
        .expect("settings")
        .hits[0];
    assert_eq!(setting.actions.len(), 1);
    assert_eq!(setting.actions[0].action, SearchActionKind::Open);
    assert_eq!(setting.actions[0].label, "Open settings");
    let bookmark = &section(&snapshot, SectionKind::Bookmarks)
        .expect("bookmarks")
        .hits[0];
    assert_eq!(bookmark.actions.len(), 1);
    assert_eq!(bookmark.actions[0].action, SearchActionKind::Open);
    let web = &section(&snapshot, SectionKind::Web).expect("web").hits[0];
    assert_eq!(web.actions.len(), 1);
    assert_eq!(web.actions[0].label, "Search the web");
}

#[test]
fn file_and_folder_ties_break_by_kind_order_and_clean_titles() {
    let mut corpus = SearchCorpus::default();
    push_file(
        &mut corpus,
        SearchFile::new("Alpha", r"C:\Openotch\Things\Alpha", true),
    );
    push_file(
        &mut corpus,
        SearchFile::new("Alpha", r"C:\Openotch\Things\Alpha.txt", false),
    );
    let snapshot = query(
        &corpus,
        &request("alpha", SearchScope::Start),
        1_796_550_060,
    );
    let hits = &section(&snapshot, SectionKind::Files).expect("files").hits;
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].kind, HitKind::File);
    assert_eq!(hits[1].kind, HitKind::Folder);
}

#[test]
fn settings_and_apps_metadata_and_subtitles_are_sanitized() {
    let mut corpus = SearchCorpus::default();
    let mut item = app("meta", "  Aurora\n Notes\u{0007} ");
    item.publisher = Some(String::from("Openotch\nLabs"));
    item.version = Some(String::from(" 2.4.0 "));
    corpus.apps.push(item);
    let snapshot = query(
        &corpus,
        &request("aurora", SearchScope::Start),
        1_796_550_060,
    );
    let hit = &section(&snapshot, SectionKind::Apps).expect("apps").hits[0];
    assert_eq!(hit.title, "Aurora Notes");
    assert_eq!(hit.subtitle, "Openotch Labs - 2.4.0");
    assert_eq!(hit.kind, HitKind::App);
    assert_eq!(hit.primary, SearchActionKind::Open);
}
fn score_files_reference(
    corpus: &SearchCorpus,
    tokens: &[&str],
    whole: &str,
    usage: &BTreeMap<String, &UsageEntry>,
    recent: &BTreeMap<String, u64>,
    now_unix_secs: u64,
) -> Vec<ScoredHit> {
    let mut hits = Vec::new();
    for file in corpus.files.iter() {
        let Some(hit) = make_file_hit(file) else {
            continue;
        };
        let title = normalize_bounded(&hit.title, MAX_FIELD_MATCH_CHARS);
        let path = normalize_bounded(&file.path, MAX_PATH_MATCH_CHARS);
        let input = MatchInput {
            title: &title,
            secondary: &[],
            path: Some(&path),
        };
        let Some(base) = score_candidate(tokens, whole, &input) else {
            continue;
        };
        let mut score = base + KIND_WEIGHT_FILE;
        score -= path_depth(&file.path) * DEPTH_PENALTY_STEP;
        if let Some(used) = usage.get(&hit.target.target_key()) {
            score += usage_boost(used, now_unix_secs);
        }
        if let Some(&used) = recent.get(&file.path.to_lowercase()) {
            score += recency_boost(now_unix_secs, used);
        }
        hits.push(scored(hit, score));
    }
    hits
}

fn keyed_hits(hits: &[ScoredHit]) -> Vec<(i64, String, String, SearchHit)> {
    hits.iter()
        .map(|entry| {
            (
                entry.score,
                entry.title_key.clone(),
                entry.id_key.clone(),
                entry.hit.clone(),
            )
        })
        .collect()
}

#[test]
fn file_prefilter_matches_the_allocating_reference_exactly() {
    let now = 1_796_550_060;
    let mut corpus = SearchCorpus::default();
    let long_path = format!(r"C:\Openotch\{}\far.txt", r"deep\".repeat(300));
    let entries: Vec<SearchFile> = vec![
        SearchFile::new(
            "Report Q1.txt",
            r"C:\Openotch\Documents\Report Q1.txt",
            false,
        ),
        SearchFile::new(
            "Quarterly Report.pdf",
            r"C:\Openotch\Archive\Quarterly Report.pdf",
            false,
        ),
        SearchFile::new("Report Docs", r"C:\Openotch\Report Docs", true),
        SearchFile::new(
            "Classic Alarm List.txt",
            r"C:\Openotch\Tools\Classic Alarm List.txt",
            false,
        ),
        SearchFile::new(
            "opaque.txt",
            r"C:\Openotch\Hidden\Needle Folder\opaque.txt",
            false,
        ),
        SearchFile::new(
            "\u{00dc}ber Bericht.txt",
            "C:\\Openotch\\\u{00dc}ber Bericht.txt",
            false,
        ),
        SearchFile::new(
            "  Foo\u{0002}  Bar.txt ",
            "C:\\Openotch\\  Foo\u{0002}  Bar.txt ",
            false,
        ),
        SearchFile::new("", r"C:\Openotch\Leaf Only.txt", false),
        SearchFile::new(
            "control\u{0001}.txt",
            "C:\\Openotch\\bad\u{0003}path",
            false,
        ),
        SearchFile::new("far.txt", &long_path, false),
    ];
    corpus.files = Arc::from(entries);
    corpus.recent_files.push(RecentFile {
        name: String::from("Report Q1.txt"),
        path: String::from(r"C:\Openotch\Documents\Report Q1.txt"),
        used_unix_secs: now - 60,
    });
    corpus.recent_files.push(RecentFile {
        name: String::from("Quarterly Report.pdf"),
        path: String::from(r"C:\OPENOTCH\ARCHIVE\quarterly report.pdf"),
        used_unix_secs: now - 600,
    });
    corpus.usage.push(UsageEntry {
        target: ActionTarget::File {
            path: String::from(r"C:\Openotch\Documents\Report Q1.txt"),
        },
        count: 2,
        last_used_unix_secs: now - 30,
    });
    let usage = usage_index(&corpus);
    let recent = recent_file_index(&corpus);
    assert!(!recent.is_empty());
    let empty_recent = BTreeMap::new();
    for text in [
        "report",
        "rep q1",
        "cal",
        "foo bar",
        "needle",
        "leaf",
        "bericht",
        "\u{00fc}ber",
        "deep",
        "far",
        "zzz",
        "control",
    ] {
        let normalized = normalize_query(text);
        let tokens = query_tokens(&normalized);
        let got = score_files(&corpus, &tokens, &normalized, &usage, &recent, now);
        let want = score_files_reference(&corpus, &tokens, &normalized, &usage, &recent, now);
        assert_eq!(keyed_hits(&got), keyed_hits(&want), "query {text:?}");
        let got_empty = score_files(&corpus, &tokens, &normalized, &usage, &empty_recent, now);
        let want_empty =
            score_files_reference(&corpus, &tokens, &normalized, &usage, &empty_recent, now);
        assert_eq!(
            keyed_hits(&got_empty),
            keyed_hits(&want_empty),
            "empty recent query {text:?}"
        );
    }

    let normalized = normalize_query("report");
    let tokens = query_tokens(&normalized);
    let hits = score_files(&corpus, &tokens, &normalized, &usage, &recent, now);
    assert!(!hits.is_empty(), "report matches files");
    let empty_hits = score_files(&corpus, &tokens, &normalized, &usage, &empty_recent, now);
    assert!(!empty_hits.is_empty(), "empty recent still matches files");
    assert_eq!(
        empty_hits[0].hit.title, "Report Q1.txt",
        "usage boost still ranks the opened file first"
    );
    let cal = normalize_query("cal");
    let cal_hits = score_files(
        &corpus,
        &query_tokens(&cal),
        &cal,
        &usage,
        &empty_recent,
        now,
    );
    assert!(
        cal_hits
            .iter()
            .any(|entry| entry.hit.title == "Classic Alarm List.txt"),
        "acronym match survives the prefilter"
    );
}

#[test]
fn file_prefilter_rejects_only_non_matching_candidates() {
    let mut corpus = SearchCorpus::default();
    push_file(
        &mut corpus,
        SearchFile::new("notes.txt", r"C:\Openotch\Documents\notes.txt", false),
    );
    let tokens = ["report"];
    assert!(!file_may_match(&corpus.files[0], &tokens));
    let tokens = ["nts"];
    assert!(file_may_match(&corpus.files[0], &tokens));
}
