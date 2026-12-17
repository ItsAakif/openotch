use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::json;

use super::*;

fn temp_dir(label: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "openotch-search-bookmarks-{}-{label}-{n}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn clean(dir: &Path) {
    let _ = fs::remove_dir_all(dir);
}

fn write_profile(root: &Path, profile: &str, value: &serde_json::Value) {
    let dir = root.join(profile);
    fs::create_dir_all(&dir).expect("create profile dir");
    fs::write(dir.join("Bookmarks"), value.to_string()).expect("write bookmarks");
}

fn url_node(name: &str, url: &str) -> serde_json::Value {
    json!({"type": "url", "name": name, "url": url})
}

fn folder_node(name: &str, children: Vec<serde_json::Value>) -> serde_json::Value {
    json!({"type": "folder", "name": name, "children": children})
}

fn bookmarks_file(roots: serde_json::Value) -> serde_json::Value {
    json!({"version": 1, "roots": roots})
}

#[test]
fn reads_http_bookmarks_from_both_browsers_and_filters_other_urls() {
    let chrome = temp_dir("chrome");
    let edge = temp_dir("edge");
    let file = bookmarks_file(json!({
        "bookmark_bar": folder_node("Bookmarks bar", vec![
            url_node("Doc\u{0007}s\n Guide", "https://docs.example.test/guide"),
            url_node("Plain", "http://plain.example.test/page"),
            url_node("Script", "javascript:alert(1)"),
            url_node("Local", "file:///C:/Openotch/secret.txt"),
            url_node("Relative", "/relative/path"),
            url_node("No URL", ""),
            folder_node("Work", vec![url_node("Nested", "https://work.example.test/")]),
        ]),
        "other": folder_node("Other bookmarks", vec![url_node("Other", "https://other.example.test/")]),
        "synced": folder_node("Mobile bookmarks", vec![url_node("", "https://fallback.example.test/x")]),
    }));
    write_profile(&chrome, "Default", &file);
    let edge_file = bookmarks_file(json!({
        "bookmark_bar": folder_node("Bookmarks bar", vec![
            url_node("Edge Docs", "https://docs.example.test/guide"),
            url_node("Edge Own", "https://edge.example.test/"),
        ]),
    }));
    write_profile(&edge, "Default", &edge_file);
    let roots = BookmarkRoots {
        chrome: Some(chrome.clone()),
        edge: Some(edge.clone()),
    };
    let result = read_bookmarks(&roots);
    let urls: Vec<&str> = result
        .bookmarks
        .iter()
        .map(|item| item.url.as_str())
        .collect();
    assert_eq!(
        urls,
        vec![
            "https://docs.example.test/guide",
            "http://plain.example.test/page",
            "https://work.example.test/",
            "https://other.example.test/",
            "https://fallback.example.test/x",
            "https://edge.example.test/",
        ]
    );
    assert_eq!(result.bookmarks[0].title, "Docs Guide");
    assert_eq!(result.bookmarks[0].folder, "Bookmarks bar");
    assert_eq!(result.bookmarks[2].folder, "Bookmarks bar / Work");
    assert_eq!(result.bookmarks[3].folder, "Other bookmarks");
    assert_eq!(result.bookmarks[4].title, "fallback.example.test");
    assert_eq!(result.bookmarks[5].folder, "Bookmarks bar");
    let notice = result.notice.expect("invalid entries produce a notice");
    assert!(notice.contains("skipped 4 invalid bookmark(s)"), "{notice}");
    assert!(notice.chars().count() <= MAX_BOOKMARK_NOTICE_CHARS);
    clean(&chrome);
    clean(&edge);
}

#[test]
fn missing_roots_profiles_and_files_are_quiet() {
    let none = read_bookmarks(&BookmarkRoots::default());
    assert!(none.bookmarks.is_empty());
    assert!(none.notice.is_none());

    let missing = temp_dir("missing");
    let result = read_bookmarks(&BookmarkRoots {
        chrome: Some(missing.join("nope")),
        edge: None,
    });
    assert!(result.bookmarks.is_empty());
    assert!(result.notice.is_none());

    let root = temp_dir("quiet");
    fs::create_dir_all(root.join("Default")).expect("create profile");
    fs::create_dir_all(root.join("NotAProfile")).expect("create other dir");
    let result = read_bookmarks(&BookmarkRoots {
        chrome: Some(root.clone()),
        edge: None,
    });
    assert!(result.bookmarks.is_empty());
    assert!(result.notice.is_none());
    clean(&missing);
    clean(&root);
}

#[test]
fn malformed_files_are_skipped_with_a_bounded_notice() {
    let chrome = temp_dir("malformed-chrome");
    let edge = temp_dir("malformed-edge");
    for profile in ["Default", "Profile 1", "Profile 2"] {
        let dir = chrome.join(profile);
        fs::create_dir_all(&dir).expect("create chrome profile");
        fs::write(dir.join("Bookmarks"), b"{not json").expect("write corrupt");
    }
    let edge_dir = edge.join("Default");
    fs::create_dir_all(&edge_dir).expect("create edge profile");
    fs::write(
        edge_dir.join("Bookmarks"),
        bookmarks_file(json!({
            "bookmark_bar": folder_node("Bookmarks bar", vec![
                url_node("Valid", "https://valid.example.test/")
            ])
        }))
        .to_string(),
    )
    .expect("write valid");
    let result = read_bookmarks(&BookmarkRoots {
        chrome: Some(chrome.clone()),
        edge: Some(edge.clone()),
    });
    assert_eq!(result.bookmarks.len(), 1);
    assert_eq!(result.bookmarks[0].title, "Valid");
    let notice = result.notice.expect("notice");
    assert!(
        notice.contains("skipped 3 unreadable bookmark file(s)"),
        "{notice}"
    );
    assert!(notice.chars().count() <= MAX_BOOKMARK_NOTICE_CHARS);

    for index in 0..8 {
        let dir = chrome.join(format!("Profile {}", index + 3));
        fs::create_dir_all(&dir).expect("create profile");
        fs::write(dir.join("Bookmarks"), b"oops").expect("write corrupt");
    }
    let many = read_bookmarks(&BookmarkRoots {
        chrome: Some(chrome.clone()),
        edge: None,
    });
    let notice = many.notice.expect("notice");
    assert!(notice.chars().count() <= MAX_BOOKMARK_NOTICE_CHARS);
    clean(&chrome);
    clean(&edge);
}

#[test]
fn limits_profiles_to_eight_per_browser() {
    let chrome = temp_dir("profiles");
    for index in 0..=9 {
        let profile = if index == 0 {
            String::from("Default")
        } else {
            format!("Profile {index}")
        };
        let name = format!("Chrome {index}");
        let url = format!("https://p{index}.example.test/");
        write_profile(
            &chrome,
            &profile,
            &bookmarks_file(json!({
                "bookmark_bar": folder_node("Bookmarks bar", vec![url_node(&name, &url)])
            })),
        );
    }
    let result = read_bookmarks(&BookmarkRoots {
        chrome: Some(chrome.clone()),
        edge: None,
    });
    assert_eq!(result.bookmarks.len(), MAX_PROFILES_PER_BROWSER);
    let titles: Vec<&str> = result
        .bookmarks
        .iter()
        .map(|item| item.title.as_str())
        .collect();
    assert_eq!(
        titles,
        vec![
            "Chrome 0", "Chrome 1", "Chrome 2", "Chrome 3", "Chrome 4", "Chrome 5", "Chrome 6",
            "Chrome 7"
        ]
    );
    assert!(result.notice.is_none());
    clean(&chrome);
}

#[test]
fn oversized_files_are_skipped_before_parsing() {
    let chrome = temp_dir("oversized");
    let edge = temp_dir("oversized-edge");
    let dir = chrome.join("Default");
    fs::create_dir_all(&dir).expect("create profile");
    let oversized = vec![b' '; (MAX_BOOKMARK_FILE_BYTES + 1) as usize];
    fs::write(dir.join("Bookmarks"), oversized).expect("write oversized");
    write_profile(
        &edge,
        "Default",
        &bookmarks_file(json!({
            "bookmark_bar": folder_node("Bookmarks bar", vec![url_node("Edge", "https://edge.example.test/")])
        })),
    );
    let result = read_bookmarks(&BookmarkRoots {
        chrome: Some(chrome.clone()),
        edge: Some(edge.clone()),
    });
    assert_eq!(result.bookmarks.len(), 1);
    assert_eq!(result.bookmarks[0].title, "Edge");
    let notice = result.notice.expect("notice");
    assert!(notice.contains("skipped 1 unreadable"), "{notice}");
    clean(&chrome);
    clean(&edge);
}

#[test]
fn folder_depth_and_total_entries_are_bounded() {
    let deep_root = temp_dir("deep");
    let mut node = url_node("Too Deep", "https://deep.example.test/");
    for level in 0..(MAX_BOOKMARK_FOLDER_DEPTH + 4) {
        node = folder_node(&format!("Level {level}"), vec![node]);
    }
    write_profile(
        &deep_root,
        "Default",
        &bookmarks_file(json!({"bookmark_bar": folder_node("Bookmarks bar", vec![node])})),
    );
    let deep = read_bookmarks(&BookmarkRoots {
        chrome: Some(deep_root.clone()),
        edge: None,
    });
    assert!(deep.bookmarks.is_empty());
    let notice = deep.notice.expect("depth notice");
    assert!(notice.contains("invalid bookmark"), "{notice}");

    let many_root = temp_dir("many");
    let children: Vec<serde_json::Value> = (0..(MAX_BOOKMARKS + 5))
        .map(|index| {
            url_node(
                &format!("Item {index}"),
                &format!("https://m{index}.example.test/"),
            )
        })
        .collect();
    write_profile(
        &many_root,
        "Default",
        &bookmarks_file(json!({"bookmark_bar": folder_node("Bookmarks bar", children)})),
    );
    let many = read_bookmarks(&BookmarkRoots {
        chrome: Some(many_root.clone()),
        edge: None,
    });
    assert_eq!(many.bookmarks.len(), MAX_BOOKMARKS);
    let notice = many.notice.expect("cap notice");
    assert!(notice.contains("capped"), "{notice}");
    assert!(notice.chars().count() <= MAX_BOOKMARK_NOTICE_CHARS);
    clean(&deep_root);
    clean(&many_root);
}

#[test]
fn file_bookmark_source_uses_injected_roots() {
    let chrome = temp_dir("source");
    write_profile(
        &chrome,
        "Default",
        &bookmarks_file(json!({
            "bookmark_bar": folder_node("Bookmarks bar", vec![url_node("Seam", "https://seam.example.test/")])
        })),
    );
    let mut source = FileBookmarkSource::new(BookmarkRoots {
        chrome: Some(chrome.clone()),
        edge: None,
    });
    let result = source.read_bookmarks();
    assert_eq!(result.bookmarks.len(), 1);
    assert_eq!(result.bookmarks[0].title, "Seam");
    clean(&chrome);
}
