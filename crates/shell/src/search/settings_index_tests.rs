//! Settings search-corpus coverage over the mounted page registry.

use std::collections::BTreeSet;

use crate::settings_window::pages::{PAGE_SPECS, search_entries};

#[test]
fn settings_entries_cover_every_page_and_row_without_duplicates() {
    let entries = search_entries();
    assert_eq!(
        entries.len(),
        PAGE_SPECS.iter().map(|spec| spec.rows.len()).sum::<usize>()
    );
    let mut titles = BTreeSet::new();
    for spec in PAGE_SPECS {
        let page_entries: Vec<_> = entries
            .iter()
            .filter(|entry| entry.page == spec.page.key())
            .collect();
        assert_eq!(
            page_entries.len(),
            spec.rows.len(),
            "page {} has one entry per row",
            spec.page.key()
        );
        for row in spec.rows {
            let entry = page_entries
                .iter()
                .find(|entry| entry.row == row.key)
                .unwrap_or_else(|| panic!("missing {}/{}", spec.page.key(), row.key));
            assert_eq!(entry.page_title, spec.title);
            assert!(!entry.title.trim().is_empty());
            assert!(!entry.row.trim().is_empty());
            assert!(!entry.page.trim().is_empty());
            assert!(
                titles.insert(entry.title.clone()),
                "duplicate settings title {:?}",
                entry.title
            );
            let mut seen = BTreeSet::new();
            for keyword in &entry.keywords {
                let lower = keyword.to_ascii_lowercase();
                assert!(!lower.is_empty());
                assert!(
                    seen.insert(lower),
                    "duplicate keyword {keyword:?} in {}/{}",
                    entry.page,
                    entry.row
                );
            }
        }
    }
}
