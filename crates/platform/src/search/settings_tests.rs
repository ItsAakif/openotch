use super::*;

#[test]
fn defaults_match_d8_values() {
    let settings = SearchSettings::default();
    assert!(settings.hypersearch_enabled);
    assert!(settings.global_shortcut_enabled);
    assert_eq!(settings.shortcut, SearchShortcut::AltSpace);
    assert_eq!(settings.shortcut.label(), "Alt+Space");
    assert_eq!(settings.file_limit, 7);
    assert_eq!(settings.web_engine, WebEngine::Google);
    assert_eq!(settings.web_engine.key(), "google");
    assert_eq!(settings.web_engine.label(), "Google");
    assert!(settings.search_bookmarks);
    assert!(settings.show_recent_when_empty);
    assert!(settings.bar_search_opens_hypersearch);
    assert!(settings.fast_file_index);
    assert!(!settings.index_hard_drives);
    assert!(settings.indexed_drives.is_empty());
    assert!(settings.extra_exclusions.is_empty());
    assert!(!settings.windows_search_content);
}

#[test]
fn json_round_trip_preserves_stable_field_names_and_values() {
    let settings = SearchSettings {
        hypersearch_enabled: false,
        global_shortcut_enabled: false,
        shortcut: SearchShortcut::AltSpace,
        file_limit: 12,
        web_engine: WebEngine::Google,
        search_bookmarks: false,
        show_recent_when_empty: false,
        bar_search_opens_hypersearch: false,
        fast_file_index: false,
        index_hard_drives: true,
        indexed_drives: vec![String::from("c:\\")],
        extra_exclusions: vec![String::from(r"C:\Openotch\Secret")],
        windows_search_content: false,
    };
    let json = serde_json::to_string(&settings).expect("serialize settings");
    for key in [
        "\"hypersearch_enabled\"",
        "\"global_shortcut_enabled\"",
        "\"shortcut\":\"Alt+Space\"",
        "\"file_limit\":12",
        "\"web_engine\":\"google\"",
        "\"search_bookmarks\"",
        "\"show_recent_when_empty\"",
        "\"bar_search_opens_hypersearch\"",
        "\"fast_file_index\"",
        "\"index_hard_drives\"",
        "\"indexed_drives\"",
        "\"extra_exclusions\"",
        "\"windows_search_content\"",
    ] {
        assert!(json.contains(key), "missing {key} in {json}");
    }
    let back: SearchSettings = serde_json::from_str(&json).expect("deserialize settings");
    assert_eq!(back, settings);
}

#[test]
fn missing_fields_take_defaults_and_unknown_fields_are_ignored() {
    let empty: SearchSettings = serde_json::from_str("{}").expect("empty object loads");
    assert_eq!(empty, SearchSettings::default());
    let parsed: SearchSettings = serde_json::from_str(
        r#"{"file_limit":4,"future_field":{"nested":true},"unknown_list":[1,2,3]}"#,
    )
    .expect("unknown fields are ignored");
    assert_eq!(parsed.file_limit, 4);
    assert!(parsed.hypersearch_enabled);
    assert!(parsed.search_bookmarks);
    assert!(parsed.show_recent_when_empty);
    assert!(parsed.bar_search_opens_hypersearch);
    assert!(parsed.fast_file_index);
}

#[test]
fn invalid_enum_strings_and_corrupt_json_are_handled() {
    let parsed: SearchSettings = serde_json::from_str(
        r#"{"shortcut":"Ctrl+Alt+X","web_engine":"bing","file_limit":250,"windows_search_content":true}"#,
    )
    .expect("invalid enum strings fall back to defaults");
    assert_eq!(parsed.shortcut, SearchShortcut::AltSpace);
    assert_eq!(parsed.web_engine, WebEngine::Google);
    assert!(parsed.windows_search_content);
    let normalized = parsed.normalize();
    assert_eq!(normalized.file_limit, MAX_FILE_LIMIT);
    assert!(!normalized.windows_search_content);

    let wrong_types: SearchSettings = serde_json::from_str(r#"{"shortcut":7,"web_engine":true}"#)
        .expect("wrong enum types fall back");
    assert_eq!(wrong_types.shortcut, SearchShortcut::AltSpace);
    assert_eq!(wrong_types.web_engine, WebEngine::Google);

    assert!(serde_json::from_str::<SearchSettings>("{not json").is_err());
    assert!(serde_json::from_str::<SearchSettings>("42").is_err());
}

#[test]
fn normalize_clamps_limits_and_forces_content_search_off() {
    let low = SearchSettings {
        file_limit: 0,
        windows_search_content: true,
        ..SearchSettings::default()
    }
    .normalize();
    assert_eq!(low.file_limit, MIN_FILE_LIMIT);
    assert!(!low.windows_search_content);

    let high = SearchSettings {
        file_limit: 255,
        ..SearchSettings::default()
    }
    .normalize();
    assert_eq!(high.file_limit, MAX_FILE_LIMIT);

    let kept = SearchSettings {
        file_limit: 14,
        ..SearchSettings::default()
    }
    .normalize();
    assert_eq!(kept.file_limit, 14);
}

#[test]
fn normalize_sanitizes_drives_and_exclusions() {
    let settings = SearchSettings {
        file_limit: 7,
        indexed_drives: vec![
            String::from(" C: "),
            String::from("c:\\"),
            String::from("D:/"),
            String::from("relative"),
            String::from(r"C:\Games"),
            String::from("1:\\"),
            String::new(),
            String::from("Z:\\"),
        ],
        extra_exclusions: vec![
            String::from(r"  C:\Projects\Secret\  "),
            String::from("c:/Projects/Secret"),
            String::from(r"relative\dir"),
            String::from(r"C:\Projects\..\Secret"),
            format!(r"C:\{}", "a".repeat(300)),
            String::from("C:\\Bad\u{0007}Name"),
            String::from(r"\\server\share"),
        ],
        ..SearchSettings::default()
    };
    let normalized = settings.normalize();
    assert_eq!(normalized.indexed_drives, vec!["c:\\", "d:\\", "z:\\"]);
    assert_eq!(
        normalized.extra_exclusions,
        vec![r"C:\Projects\Secret", r"\\server\share"]
    );
    assert_eq!(normalized.clone().normalize(), normalized);
}

#[test]
fn normalize_caps_lists_and_exclusion_bytes() {
    let drives: Vec<String> = (b'a'..=b'z')
        .map(|letter| format!("{}:", letter as char))
        .chain([String::from("A:\\")])
        .collect();
    assert_eq!(normalize_drives(&drives).len(), MAX_INDEXED_DRIVES);

    let exclusions: Vec<String> = (0..200)
        .map(|index| format!(r"C:\Openotch\Exclude{index}"))
        .collect();
    assert_eq!(
        normalize_exclusions(&exclusions).len(),
        MAX_EXTRA_EXCLUSIONS
    );

    let exact = format!(r"C:\{}", "b".repeat(MAX_EXCLUSION_BYTES - 3));
    assert_eq!(exact.len(), MAX_EXCLUSION_BYTES);
    let too_long = format!(r"C:\{}", "b".repeat(MAX_EXCLUSION_BYTES - 2));
    assert_eq!(
        normalize_exclusions(&[exact.clone(), too_long]),
        vec![exact]
    );
}

#[test]
fn normalize_feeds_index_ui_fields_honestly() {
    let edited = SearchSettings {
        fast_file_index: false,
        index_hard_drives: true,
        indexed_drives: vec![String::from(" E:/ "), String::from("e:\\")],
        extra_exclusions: vec![String::from(r"  D:\Cache\  ")],
        windows_search_content: true,
        ..SearchSettings::default()
    };
    let normalized = edited.normalize();
    assert!(
        !normalized.fast_file_index,
        "the fast index toggle persists off"
    );
    assert!(
        normalized.index_hard_drives,
        "the hard-drive toggle persists on"
    );
    assert_eq!(
        normalized.indexed_drives,
        vec!["e:\\"],
        "drive roots dedupe"
    );
    assert_eq!(normalized.extra_exclusions, vec![r"D:\Cache"]);
    assert!(
        !normalized.windows_search_content,
        "the disabled Windows Search content row can never persist true"
    );
}

#[test]
fn normalize_rejects_ui_folder_edge_cases_and_caps_lists() {
    let exclusions = vec![
        String::from(r"C:\Folder"),
        String::from(r"c:\folder\"),
        String::from("C:relative"),
        String::from(r"C:\Folder\..\Parent"),
        String::from("C:\\Bad\u{0007}Name"),
    ];
    assert_eq!(normalize_exclusions(&exclusions), vec![r"C:\Folder"]);

    let full: Vec<String> = (0..MAX_EXTRA_EXCLUSIONS)
        .map(|index| format!(r"C:\Openotch\Ex{index}"))
        .collect();
    let extra = String::from(r"C:\Openotch\Overflow");
    let mut with_extra = full.clone();
    with_extra.push(extra);
    assert_eq!(normalize_exclusions(&with_extra), full);
}

#[test]
fn normalize_is_idempotent_and_keeps_bools() {
    let settings = SearchSettings {
        hypersearch_enabled: false,
        global_shortcut_enabled: false,
        search_bookmarks: false,
        show_recent_when_empty: false,
        bar_search_opens_hypersearch: false,
        fast_file_index: false,
        index_hard_drives: true,
        indexed_drives: vec![String::from("F:")],
        extra_exclusions: vec![String::from(r"D:\Cache")],
        ..SearchSettings::default()
    };
    let first = settings.normalize();
    let second = first.clone().normalize();
    assert_eq!(first, second);
    assert!(!first.hypersearch_enabled);
    assert!(!first.global_shortcut_enabled);
    assert!(!first.search_bookmarks);
    assert!(!first.show_recent_when_empty);
    assert!(!first.bar_search_opens_hypersearch);
    assert!(!first.fast_file_index);
    assert!(first.index_hard_drives);
    assert_eq!(first.indexed_drives, vec!["f:\\"]);
    assert_eq!(first.extra_exclusions, vec![r"D:\Cache"]);
}
