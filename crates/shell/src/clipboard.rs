//! In-memory clipboard history for the open panel.
//!
//! Newest text or image is first. Pushing text that already exists moves it
//! back to the front instead of adding a duplicate; images are deduplicated by
//! an FNV-1a hash of their original DIB bytes. The history keeps at most the
//! configured entry count and at most [`IMAGE_BYTES_BUDGET`] of image bytes,
//! dropping the oldest images first. It never touches the disk or network; it is
//! cleared when the process exits.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use openotch_ui::art::Artwork;

use crate::config::{DEFAULT_CLIPBOARD_LIMIT, clamp_clipboard_limit};

/// Most image bytes kept across all entries, before the oldest images are
/// dropped.
pub const IMAGE_BYTES_BUDGET: usize = 64 * 1024 * 1024;

/// One stored clipboard entry: text or a captured image.
#[derive(Clone, Debug)]
pub enum ClipboardEntry {
    /// Copied text.
    Text(String),
    /// A captured bitmap, with its optional uploaded 128 px thumbnail.
    Image {
        /// Original image width in pixels.
        width: u32,
        /// Original image height in pixels.
        height: u32,
        /// Uploaded thumbnail, when a live artwork cache existed.
        thumb: Option<Artwork>,
        /// The original DIB bytes, copied back unchanged on a row press.
        dib: Arc<[u8]>,
        /// FNV-1a hash of `dib`, used for de-duplication and thumbnail lookup.
        hash: u64,
    },
}

impl ClipboardEntry {
    /// The text of a text entry, or `None` for an image.
    #[must_use]
    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            Self::Image { .. } => None,
        }
    }

    /// The image dimensions, or `None` for text.
    #[must_use]
    pub fn dimensions(&self) -> Option<(u32, u32)> {
        match self {
            Self::Text(_) => None,
            Self::Image { width, height, .. } => Some((*width, *height)),
        }
    }

    /// The DIB hash of an image, or `None` for text.
    #[must_use]
    pub fn hash(&self) -> Option<u64> {
        match self {
            Self::Text(_) => None,
            Self::Image { hash, .. } => Some(*hash),
        }
    }

    /// Original DIB bytes held by an image, or `None` for text.
    #[must_use]
    pub fn dib(&self) -> Option<&Arc<[u8]>> {
        match self {
            Self::Text(_) => None,
            Self::Image { dib, .. } => Some(dib),
        }
    }

    /// Bytes this entry adds to the image budget.
    fn image_bytes(&self) -> usize {
        match self {
            Self::Text(_) => 0,
            Self::Image { dib, .. } => dib.len(),
        }
    }
}

/// A bounded, newest-first history of copied text and images.
#[derive(Clone, Debug)]
pub struct ClipboardHistory {
    entries: VecDeque<ClipboardEntry>,
    limit: usize,
}

impl Default for ClipboardHistory {
    fn default() -> Self {
        Self {
            entries: VecDeque::new(),
            limit: usize::from(DEFAULT_CLIPBOARD_LIMIT),
        }
    }
}

impl ClipboardHistory {
    /// Add text as the newest entry, moving any duplicate to the front.
    ///
    /// Empty text is ignored, and the oldest entry is dropped once the history
    /// reaches the configured limit or the image budget.
    pub fn push(&mut self, text: String) {
        self.push_text(text);
    }

    /// Add text as the newest entry, moving any duplicate to the front.
    pub fn push_text(&mut self, text: String) {
        if text.is_empty() {
            return;
        }
        if let Some(index) = self
            .entries
            .iter()
            .position(|entry| entry.text() == Some(text.as_str()))
        {
            self.entries.remove(index);
        }
        self.entries.push_front(ClipboardEntry::Text(text));
        self.trim();
    }

    /// Add an image as the newest entry and return its DIB hash.
    ///
    /// A duplicate hash moves the existing entry to the front with its already
    /// uploaded thumbnail kept. The caller uploads a thumbnail, if one is
    /// available, and passes it to [`Self::attach_thumb`].
    pub fn push_image(&mut self, width: u32, height: u32, dib: Arc<[u8]>) -> u64 {
        let hash = fnv1a(&dib);
        if let Some(index) = self
            .entries
            .iter()
            .position(|entry| entry.hash() == Some(hash))
        {
            if let Some(mut entry) = self.entries.remove(index) {
                if let ClipboardEntry::Image {
                    width: old_width,
                    height: old_height,
                    ..
                } = &mut entry
                {
                    *old_width = width;
                    *old_height = height;
                }
                self.entries.push_front(entry);
            }
            self.trim();
            return hash;
        }
        self.entries.push_front(ClipboardEntry::Image {
            width,
            height,
            thumb: None,
            dib,
            hash,
        });
        self.trim();
        hash
    }

    /// Fill the uploaded thumbnail on the image entry with `hash`.
    ///
    /// A missing entry is a no-op, so a thumbnail that arrives after Clear never
    /// resurrects an image.
    pub fn attach_thumb(&mut self, hash: u64, thumb: Artwork) {
        for entry in &mut self.entries {
            if let ClipboardEntry::Image {
                hash: entry_hash,
                thumb: slot,
                ..
            } = entry
                && *entry_hash == hash
            {
                *slot = Some(thumb);
                return;
            }
        }
    }

    /// Change the retained-entry limit, trimming the oldest entries at once.
    pub fn set_limit(&mut self, limit: u16) {
        self.limit = usize::from(clamp_clipboard_limit(limit));
        self.entries.truncate(self.limit);
    }

    /// The configured retained-entry limit.
    #[must_use]
    pub fn limit(&self) -> usize {
        self.limit
    }

    /// The number of stored entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Drop every entry.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Whether there is no stored entry.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The newest `count` entries, newest first.
    pub fn recent(&self, count: usize) -> impl Iterator<Item = &ClipboardEntry> + '_ {
        self.entries.iter().take(count)
    }

    /// Drop the oldest entries beyond the limit, then the oldest images beyond
    /// the budget.
    fn trim(&mut self) {
        self.entries.truncate(self.limit);
        self.trim_images(IMAGE_BYTES_BUDGET);
    }

    /// Drop the oldest images until their total bytes fit `budget`.
    fn trim_images(&mut self, budget: usize) {
        let mut bytes = self
            .entries
            .iter()
            .map(ClipboardEntry::image_bytes)
            .sum::<usize>();
        while bytes > budget {
            let Some(index) = self
                .entries
                .iter()
                .rposition(|entry| matches!(entry, ClipboardEntry::Image { .. }))
            else {
                break;
            };
            if let Some(entry) = self.entries.remove(index) {
                bytes = bytes.saturating_sub(entry.image_bytes());
            }
        }
    }
}

/// A 64-bit FNV-1a hash of `bytes`.
fn fnv1a(bytes: &[u8]) -> u64 {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut hash = OFFSET_BASIS;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(PRIME);
    }
    hash
}

/// A shared count of live clipboard entries.
///
/// The clipboard worker updates it as entries arrive and the settings page reads
/// it to enable Clear history. It never guards the history itself, so no UI
/// frame takes a lock.
#[derive(Clone, Debug, Default)]
pub struct ClipboardCount(Arc<AtomicUsize>);

impl ClipboardCount {
    /// Create an empty count.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The current entry count.
    #[must_use]
    pub fn get(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }

    /// Replace the count after a push or trim.
    pub fn set(&self, value: usize) {
        self.0.store(value, Ordering::Relaxed);
    }

    /// Mark the history empty after Clear.
    pub fn clear(&self) {
        self.set(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openotch_ui::art::ArtworkCache;

    fn entries(history: &ClipboardHistory, count: usize) -> Vec<String> {
        history
            .recent(count)
            .filter_map(|entry| entry.text().map(str::to_string))
            .collect()
    }

    fn image(_width: u32, _height: u32, fill: u8, len: usize) -> Arc<[u8]> {
        Arc::from(vec![fill; len])
    }

    #[test]
    fn push_is_newest_first_and_caps_at_the_configured_limit() {
        let mut history = ClipboardHistory::default();
        assert!(history.is_empty());

        history.set_limit(10);
        for index in 0..12 {
            history.push(format!("item-{index}"));
        }

        assert_eq!(
            entries(&history, 20),
            (2..12)
                .rev()
                .map(|index| format!("item-{index}"))
                .collect::<Vec<_>>(),
            "the ten newest entries are kept newest first"
        );
        assert_eq!(history.len(), 10);
    }

    #[test]
    fn default_limit_is_fifty_and_set_limit_trims_at_once() {
        let mut history = ClipboardHistory::default();
        assert_eq!(history.limit(), usize::from(DEFAULT_CLIPBOARD_LIMIT));
        for index in 0..20 {
            history.push(format!("item-{index}"));
        }
        assert_eq!(history.len(), 20);

        history.set_limit(10);
        assert_eq!(history.limit(), 10);
        assert_eq!(history.len(), 10);
        assert_eq!(
            entries(&history, 20),
            (10..20)
                .rev()
                .map(|index| format!("item-{index}"))
                .collect::<Vec<_>>(),
            "trimming drops the oldest entries, not the newest"
        );

        history.set_limit(1);
        assert_eq!(history.limit(), 10, "the limit clamps to ten");
        history.set_limit(999);
        assert_eq!(history.limit(), 200, "the limit clamps to two hundred");
    }

    #[test]
    fn push_moves_a_duplicate_to_the_front() {
        let mut history = ClipboardHistory::default();
        history.push(String::from("alpha"));
        history.push(String::from("beta"));
        history.push(String::from("alpha"));

        assert_eq!(
            entries(&history, 10),
            vec![String::from("alpha"), String::from("beta")]
        );
    }

    #[test]
    fn push_ignores_empty_text() {
        let mut history = ClipboardHistory::default();
        history.push(String::new());
        assert!(history.is_empty());
    }

    #[test]
    fn clear_empties_the_history_and_recent_is_bounded() {
        let mut history = ClipboardHistory::default();
        history.push(String::from("one"));
        history.push(String::from("two"));
        history.push(String::from("three"));

        assert_eq!(
            entries(&history, 2),
            vec![String::from("three"), String::from("two")]
        );

        history.clear();
        assert!(history.is_empty());
        assert_eq!(history.recent(4).count(), 0);
    }

    #[test]
    fn images_dedupe_by_dib_hash_and_move_to_the_front() {
        let mut history = ClipboardHistory::default();
        let first = image(1920, 1080, 1, 8);
        let second = image(1280, 720, 2, 8);
        let first_hash = history.push_image(1920, 1080, first.clone());
        let second_hash = history.push_image(1280, 720, second);

        assert_ne!(first_hash, second_hash);
        assert_eq!(history.len(), 2);
        assert_eq!(
            history
                .recent(2)
                .map(ClipboardEntry::hash)
                .collect::<Vec<_>>(),
            vec![Some(second_hash), Some(first_hash)]
        );

        history.push_image(1920, 1080, first);
        assert_eq!(
            history.len(),
            2,
            "the same DIB moves instead of duplicating"
        );
        assert_eq!(
            history
                .recent(2)
                .map(ClipboardEntry::hash)
                .collect::<Vec<_>>(),
            vec![Some(first_hash), Some(second_hash)]
        );
    }

    #[test]
    fn image_budget_drops_the_oldest_image_and_keeps_text() {
        assert_eq!(IMAGE_BYTES_BUDGET, 64 * 1024 * 1024);
        let mut history = ClipboardHistory::default();
        history.push(String::from("keep me"));
        let oldest = history.push_image(10, 10, image(10, 10, 3, 10));
        let newest = history.push_image(20, 20, image(20, 20, 4, 10));
        assert_eq!(history.len(), 3);

        // A smaller budget makes the eviction visible without a 64 MiB test.
        history.trim_images(10);
        assert_eq!(history.len(), 2, "the oldest image is dropped");
        let hashes = history
            .recent(5)
            .map(ClipboardEntry::hash)
            .collect::<Vec<_>>();
        assert_eq!(hashes, vec![Some(newest), None], "newest image then text");
        assert!(
            !history.recent(5).any(|entry| entry.hash() == Some(oldest)),
            "the oldest image is gone"
        );
        assert_eq!(entries(&history, 5), vec![String::from("keep me")]);
    }

    #[test]
    fn attach_thumb_fills_only_the_matching_image() {
        let mut history = ClipboardHistory::default();
        let target = history.push_image(4, 4, image(4, 4, 5, 16));
        let other = history.push_image(2, 2, image(2, 2, 6, 4));
        let cache = ArtworkCache::detached();
        let thumb = cache.upload(2, 2, image(2, 2, 7, 16));

        history.attach_thumb(target, thumb.clone());
        history.attach_thumb(0, thumb);
        assert_eq!(history.len(), 2, "a missing hash changes nothing");

        let thumbnails = history
            .recent(2)
            .map(|entry| match entry {
                ClipboardEntry::Image { thumb, .. } => thumb.is_some(),
                ClipboardEntry::Text(_) => false,
            })
            .collect::<Vec<_>>();
        assert_eq!(thumbnails, vec![false, true], "only the target image fills");
        assert_eq!(
            history
                .recent(2)
                .map(ClipboardEntry::hash)
                .collect::<Vec<_>>(),
            vec![Some(other), Some(target)]
        );
    }
}
