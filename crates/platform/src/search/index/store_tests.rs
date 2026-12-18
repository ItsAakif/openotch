use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::*;

fn temp_dir(label: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "openotch-index-store-{}-{label}-{n}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn clean(dir: &Path) {
    let _ = fs::remove_dir_all(dir);
}

fn sample() -> StoredIndex {
    StoredIndex {
        entries: vec![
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
        ],
        saved_unix: 1_796_550_060,
        cursor: Some(JournalCursor {
            journal_id: 42,
            next_usn: 9001,
        }),
        roots_signature: 0xdead_beef_cafe_babe,
        partial: true,
    }
}

#[test]
fn binary_round_trip_preserves_entries_and_cursor() {
    let dir = temp_dir("round-trip");
    let original = sample();
    save_to(&dir, &original).expect("save index");
    assert!(
        !dir.join(SEARCH_INDEX_TEMP_NAME).exists(),
        "temp file is renamed away"
    );
    let loaded = load_from(&dir).expect("load index").expect("present");
    assert_eq!(loaded, original);
    let encoded = encode(&original).expect("encode");
    assert_eq!(decode(&encoded).expect("decode"), original);
    clean(&dir);
}

#[test]
fn missing_file_returns_none() {
    let dir = temp_dir("missing");
    assert_eq!(load_from(&dir).expect("missing is ok"), None);
    clean(&dir);
}

#[test]
fn corrupt_wrong_version_and_truncated_files_are_rejected() {
    let original = sample();
    let bytes = encode(&original).expect("encode");

    let mut bad_magic = bytes.clone();
    bad_magic[0] = b'X';
    assert!(matches!(
        decode(&bad_magic),
        Err(IndexStoreError::InvalidMagic)
    ));

    let mut wrong_version = bytes.clone();
    wrong_version[8..12].copy_from_slice(&99u32.to_le_bytes());
    assert!(matches!(
        decode(&wrong_version),
        Err(IndexStoreError::UnsupportedVersion(99))
    ));

    let mut bad_checksum = bytes.clone();
    let last = bad_checksum.len() - 1;
    bad_checksum[last] ^= 0x55;
    assert!(matches!(
        decode(&bad_checksum),
        Err(IndexStoreError::ChecksumMismatch)
    ));

    assert!(matches!(
        decode(&bytes[..HEADER_LEN - 1]),
        Err(IndexStoreError::Corrupt(_))
    ));
    let mut bad_length = bytes.clone();
    bad_length[20..24].copy_from_slice(&0u32.to_le_bytes());
    assert!(matches!(
        decode(&bad_length),
        Err(IndexStoreError::Corrupt(_))
    ));

    let dir = temp_dir("corrupt");
    fs::create_dir_all(&dir).expect("create dir");
    fs::write(dir.join(SEARCH_INDEX_FILE_NAME), b"not an index").expect("write corrupt");
    assert!(load_from(&dir).is_err());
    clean(&dir);
}

#[test]
fn oversized_files_are_rejected_without_reading_them() {
    let bytes = encode(&sample()).expect("encode");
    assert!(matches!(
        decode_bounded(&bytes, 16),
        Err(IndexStoreError::Oversized)
    ));
    let dir = temp_dir("oversized");
    fs::create_dir_all(&dir).expect("create dir");
    let target = dir.join(SEARCH_INDEX_FILE_NAME);
    let file = fs::File::create(&target).expect("create sparse file");
    file.set_len(MAX_INDEX_DISK_BYTES as u64 + 1)
        .expect("extend sparse file");
    drop(file);
    assert!(matches!(load_from(&dir), Err(IndexStoreError::Oversized)));
    clean(&dir);
}

#[test]
fn too_many_entries_counts_are_rejected() {
    let bytes = encode(&sample()).expect("encode");
    let mut too_many = bytes.clone();
    too_many[16..20].copy_from_slice(&(MAX_INDEX_ENTRIES + 1).to_le_bytes());
    assert!(matches!(
        decode(&too_many),
        Err(IndexStoreError::TooManyEntries)
    ));
}

#[test]
fn empty_index_round_trips() {
    let dir = temp_dir("empty");
    let empty = StoredIndex::default();
    save_to(&dir, &empty).expect("save empty");
    assert_eq!(load_from(&dir).expect("load"), Some(empty));
    clean(&dir);
}
