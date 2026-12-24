//! A bounded memory cache in front of a small on-disk icon cache.
//!
//! The worker thread owns the cache. Memory hits are a map lookup; a miss reads
//! one `<hash>.rgba` file, validates its header and source stamp, and otherwise
//! re-extracts through the Shell image factory. Eviction is by entries and by
//! decoded RGBA bytes. Disk writes are atomic (temp + rename) and a corrupt or
//! stale entry is ignored and replaced.

use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io::Write;
use std::path::PathBuf;

use super::IconImage;
use super::icons::{IconSource, extract_sized};

/// Maximum cached icons: the 160-entry catalog bound with headroom for the
/// 48-entry roster; the byte bound still caps larger artwork.
const MAX_ENTRIES: usize = 160;
/// Maximum cached RGBA bytes: about 64 roster icons at 128 px, or all 160
/// catalog and recent icons at 64 px with headroom.
const MAX_BYTES: usize = 4 * 1024 * 1024;
/// On-disk header magic: "OTIC" (Openotch icon cache).
const MAGIC: [u8; 4] = *b"OTIC";
/// On-disk header version. Version 4 keys entries by icon edge so the 64 px
/// catalog/recent and 128 px roster icons never overwrite each other on disk.
const VERSION: u32 = 4;
/// Header length: magic, version, width, height, stamp.
const HEADER: usize = 4 + 4 + 4 + 4 + 8;

/// The worker-owned icon cache.
pub(crate) struct IconCache {
    entries: HashMap<String, IconImage>,
    order: VecDeque<String>,
    bytes: usize,
    dir: PathBuf,
}

impl IconCache {
    /// Build a cache backed by `%LOCALAPPDATA%\Openotch\icons`.
    pub(crate) fn new() -> Self {
        Self::with_dir(crate::paths::data_dir().join("icons"))
    }

    /// Build a cache at an explicit directory, for tests.
    pub(crate) fn with_dir(dir: PathBuf) -> Self {
        Self {
            entries: HashMap::new(),
            order: VecDeque::new(),
            bytes: 0,
            dir,
        }
    }

    /// Return the icon for a source at `side` spatial pixels.
    pub(crate) fn icon_sized(&mut self, source: &IconSource, side: u32) -> Option<IconImage> {
        if matches!(source, IconSource::None) {
            return None;
        }
        let key = cache_key(source, side);
        if let Some(hit) = self.memory(&key) {
            return Some(hit);
        }
        let stamp = source.stamp();
        if let Some(image) = self.read_disk(&key, stamp) {
            self.insert(key, image.clone());
            return Some(image);
        }
        let image = extract_sized(source, side)?;
        self.insert(key.clone(), image.clone());
        self.write_disk(&key, stamp, &image);
        Some(image)
    }

    /// Look up a key and move it to the most-recent end.
    fn memory(&mut self, key: &str) -> Option<IconImage> {
        let image = self.entries.get(key)?.clone();
        if let Some(position) = self.order.iter().position(|candidate| candidate == key) {
            let _ = self.order.remove(position);
        }
        self.order.push_back(String::from(key));
        Some(image)
    }

    /// Insert one icon and evict until both bounds hold.
    fn insert(&mut self, key: String, image: IconImage) {
        if let Some(previous) = self.entries.remove(&key) {
            self.bytes = self.bytes.saturating_sub(previous.byte_len());
            if let Some(position) = self.order.iter().position(|candidate| candidate == &key) {
                let _ = self.order.remove(position);
            }
        }
        self.bytes = self.bytes.saturating_add(image.byte_len());
        self.entries.insert(key.clone(), image);
        self.order.push_back(key);
        while self.entries.len() > MAX_ENTRIES || self.bytes > MAX_BYTES {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if let Some(removed) = self.entries.remove(&oldest) {
                self.bytes = self.bytes.saturating_sub(removed.byte_len());
            }
        }
    }

    /// The disk path for a source key.
    fn path_for(&self, key: &str) -> PathBuf {
        self.dir
            .join(format!("{:016x}.rgba", fnv1a(key.as_bytes())))
    }

    /// Read and validate one disk entry; a corrupt entry is removed.
    fn read_disk(&self, key: &str, stamp: u64) -> Option<IconImage> {
        let path = self.path_for(key);
        let bytes = fs::read(&path).ok()?;
        let Some(image) = decode(&bytes, stamp) else {
            // Best effort: a corrupt cache entry is ignored and re-extracted.
            let _ = fs::remove_file(&path);
            return None;
        };
        Some(image)
    }

    /// Write one icon atomically; a failed cache write never fails the icon.
    fn write_disk(&self, key: &str, stamp: u64, image: &IconImage) {
        if fs::create_dir_all(&self.dir).is_err() {
            return;
        }
        let path = self.path_for(key);
        let temp = path.with_extension("tmp");
        let mut bytes = Vec::with_capacity(HEADER + image.byte_len());
        bytes.extend_from_slice(&MAGIC);
        bytes.extend_from_slice(&VERSION.to_le_bytes());
        bytes.extend_from_slice(&image.width.to_le_bytes());
        bytes.extend_from_slice(&image.height.to_le_bytes());
        bytes.extend_from_slice(&stamp.to_le_bytes());
        bytes.extend_from_slice(image.as_bytes());
        let written = fs::File::create(&temp).and_then(|mut file| {
            file.write_all(&bytes)?;
            file.sync_all()
        });
        if written.is_err() {
            let _ = fs::remove_file(&temp);
            return;
        }
        if fs::rename(&temp, &path).is_err() {
            // Windows cannot always replace an existing file; drop it first.
            let _ = fs::remove_file(&path);
            let _ = fs::rename(&temp, &path);
        }
    }
}

/// The memory and disk key for one source at one icon edge.
fn cache_key(source: &IconSource, side: u32) -> String {
    format!("{}@{side}", source.key())
}

/// Decode a cache file when its header and stamp match.
fn decode(bytes: &[u8], stamp: u64) -> Option<IconImage> {
    if bytes.len() < HEADER || bytes[..4] != MAGIC {
        return None;
    }
    let version = read_u32(bytes, 4)?;
    let width = read_u32(bytes, 8)?;
    let height = read_u32(bytes, 12)?;
    let stored_stamp = read_u64(bytes, 16)?;
    if version != VERSION || stored_stamp != stamp {
        return None;
    }
    let pixels = (width as usize).checked_mul(height as usize)?;
    let expected = HEADER.checked_add(pixels.checked_mul(4)?)?;
    if bytes.len() != expected {
        return None;
    }
    IconImage::new(width, height, bytes[HEADER..].to_vec())
}

/// Read a little-endian u32 at `offset`.
fn read_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(offset..offset + 4)?.try_into().ok()?,
    ))
}

/// Read a little-endian u64 at `offset`.
fn read_u64(bytes: &[u8], offset: usize) -> Option<u64> {
    Some(u64::from_le_bytes(
        bytes.get(offset..offset + 8)?.try_into().ok()?,
    ))
}

/// A stable hash for cache file names; unlike `DefaultHasher` it does not
/// change between processes.
fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn image(fill: u8) -> IconImage {
        IconImage::new(2, 2, Arc::<[u8]>::from([fill; 16])).expect("2 x 2 RGBA")
    }

    fn temp_dir(label: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("openotch-icons-{}-{label}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn memory_is_bounded_by_entries_and_bytes() {
        let mut cache = IconCache::with_dir(temp_dir("memory-bound"));
        for index in 0..(MAX_ENTRIES + 8) {
            let key = format!("app-{index}");
            cache.insert(key, image(index as u8));
        }
        assert!(cache.entries.len() <= MAX_ENTRIES);
        assert!(cache.bytes <= MAX_BYTES);
        assert_eq!(cache.entries.len(), cache.order.len());
    }

    #[test]
    fn a_round_trip_reads_the_same_icon_and_stamp() {
        let dir = temp_dir("round-trip");
        let cache = IconCache::with_dir(dir.clone());
        let original = image(42);
        cache.write_disk("notepad", 7, &original);
        let loaded = cache.read_disk("notepad", 7).expect("fresh entry");
        assert_eq!(loaded, original);
        assert!(
            cache.read_disk("notepad", 8).is_none(),
            "a different stamp invalidates the entry"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn corrupt_and_truncated_entries_are_ignored_and_removed() {
        let dir = temp_dir("corrupt");
        let cache = IconCache::with_dir(dir.clone());
        fs::create_dir_all(&dir).expect("cache dir");
        let path = cache.path_for("broken");
        fs::write(&path, b"not an icon").expect("corrupt fixture");
        assert!(cache.read_disk("broken", 0).is_none());
        assert!(
            !path.exists(),
            "a corrupt entry is removed for re-extraction"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn fnv_is_stable_and_content_sensitive() {
        assert_eq!(fnv1a(b"notepad"), fnv1a(b"notepad"));
        assert_ne!(fnv1a(b"notepad"), fnv1a(b"Notepad"));
    }

    #[test]
    fn icon_cache_keys_separate_the_catalog_and_roster_sizes() {
        use super::super::icons::{CATALOG_ICON_PX, RECENT_ICON_PX, ROSTER_ICON_PX};

        let source = IconSource::ParsingName(String::from("shell:AppsFolder\\App!Id"));
        let catalog = cache_key(&source, CATALOG_ICON_PX);
        let recent = cache_key(&source, RECENT_ICON_PX);
        let roster = cache_key(&source, ROSTER_ICON_PX);
        assert_ne!(catalog, roster, "64 px and 128 px entries never collide");
        assert_eq!(catalog, recent, "catalog and recent share the 64 px edge");
        assert!(catalog.ends_with("@64"));
        assert!(roster.ends_with("@128"));
    }

    #[test]
    fn byte_budget_evicts_oldest_icons_at_the_128_px_roster_edge() {
        use super::super::icons::ROSTER_ICON_PX;

        let mut cache = IconCache::with_dir(temp_dir("byte-bound"));
        let edge = ROSTER_ICON_PX as usize;
        let bytes = edge * edge * 4;
        let image = IconImage::new(ROSTER_ICON_PX, ROSTER_ICON_PX, vec![7u8; bytes])
            .expect("128 x 128 RGBA");
        let kept = MAX_BYTES / bytes;
        assert_eq!(kept, 64, "4 MiB holds 64 icons at 128 px");
        for index in 0..(kept + 6) {
            cache.insert(format!("roster-{index}"), image.clone());
        }
        assert_eq!(cache.entries.len(), kept);
        assert_eq!(cache.bytes, kept * bytes);
        assert!(cache.bytes <= MAX_BYTES);
        assert!(!cache.entries.contains_key("roster-0"));
        assert!(cache.entries.contains_key(&format!("roster-{}", kept + 5)));
    }
}
