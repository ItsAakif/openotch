//! In-memory clipboard history for the open panel.
//!
//! Newest text or image is first. Pushing text that already exists moves it
//! back to the front instead of adding a duplicate; images are deduplicated by
//! an FNV-1a hash of their original DIB bytes. Both de-dupe paths keep the
//! existing entry's pinned state and stable id.
//!
//! Each entry carries a monotonic id, so a pin press keeps targeting the same
//! entry after a newer copy arrives. The history keeps at most the configured
//! entry count and at most [`IMAGE_BYTES_BUDGET`] of image bytes: the DIB needed
//! for copy-back plus the uploaded 128 px thumbnail, never a second raw
//! thumbnail buffer. Eviction drops the oldest unpinned entry or image first and
//! only drops pinned entries when nothing unpinned is left. It never touches the
//! disk or network; it is cleared when the process exits.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use openotch_ui::art::Artwork;

use crate::config::{DEFAULT_CLIPBOARD_LIMIT, clamp_clipboard_limit};

/// Most image bytes kept across all entries, before the oldest unpinned images
/// are dropped. A 1920 x 1080 RGBA DIB is about 8 MiB, so the budget keeps
/// roughly two full-screen captures or many smaller ones.
pub const IMAGE_BYTES_BUDGET: usize = 16 * 1024 * 1024;

/// The slice of the history the Clipboard tab shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClipboardFilter {
    /// Every stored entry.
    #[default]
    All,
    /// Text entries only.
    Text,
    /// Image entries only.
    Images,
    /// Entries with the pin set, text or image.
    Pinned,
}

impl ClipboardFilter {
    /// Whether `entry` belongs in this filter.
    #[must_use]
    fn matches(self, entry: &ClipboardEntry) -> bool {
        match self {
            Self::All => true,
            Self::Text => entry.text().is_some(),
            Self::Images => entry.hash().is_some(),
            Self::Pinned => entry.is_pinned(),
        }
    }
}

/// One stored clipboard entry: text or a captured image.
#[derive(Clone, Debug)]
pub enum ClipboardEntry {
    /// Copied text.
    Text {
        /// The copied text.
        text: String,
        /// Stable id assigned when the entry was first pushed.
        id: u64,
        /// Whether the user pinned this entry.
        pinned: bool,
    },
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
        /// Stable id assigned when the entry was first pushed.
        id: u64,
        /// Whether the user pinned this entry.
        pinned: bool,
    },
}

impl ClipboardEntry {
    /// The stable id assigned when the entry was first pushed.
    #[must_use]
    pub fn id(&self) -> u64 {
        match self {
            Self::Text { id, .. } | Self::Image { id, .. } => *id,
        }
    }

    /// Whether the user pinned this entry.
    #[must_use]
    pub fn is_pinned(&self) -> bool {
        match self {
            Self::Text { pinned, .. } | Self::Image { pinned, .. } => *pinned,
        }
    }

    /// The text of a text entry, or `None` for an image.
    #[must_use]
    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Text { text, .. } => Some(text),
            Self::Image { .. } => None,
        }
    }

    /// The image dimensions, or `None` for text.
    #[must_use]
    pub fn dimensions(&self) -> Option<(u32, u32)> {
        match self {
            Self::Text { .. } => None,
            Self::Image { width, height, .. } => Some((*width, *height)),
        }
    }

    /// The DIB hash of an image, or `None` for text.
    #[must_use]
    pub fn hash(&self) -> Option<u64> {
        match self {
            Self::Text { .. } => None,
            Self::Image { hash, .. } => Some(*hash),
        }
    }

    /// Original DIB bytes held by an image, or `None` for text.
    #[must_use]
    pub fn dib(&self) -> Option<&Arc<[u8]>> {
        match self {
            Self::Text { .. } => None,
            Self::Image { dib, .. } => Some(dib),
        }
    }

    /// The uploaded thumbnail of an image, or `None` for text or an upload miss.
    #[must_use]
    pub fn thumb(&self) -> Option<&Artwork> {
        match self {
            Self::Text { .. } => None,
            Self::Image { thumb, .. } => thumb.as_ref(),
        }
    }

    /// Bytes this entry adds to the image budget: the DIB kept for copy-back
    /// and the uploaded 128 px thumbnail.
    fn image_bytes(&self) -> usize {
        match self {
            Self::Text { .. } => 0,
            Self::Image { dib, thumb, .. } => dib
                .len()
                .saturating_add(thumb.as_ref().map_or(0, Artwork::byte_len)),
        }
    }

    /// Whether this entry is an image.
    fn is_image(&self) -> bool {
        matches!(self, Self::Image { .. })
    }
}

/// A bounded, newest-first history of copied text and images.
#[derive(Clone, Debug)]
pub struct ClipboardHistory {
    entries: VecDeque<ClipboardEntry>,
    limit: usize,
    next_id: u64,
}

impl Default for ClipboardHistory {
    fn default() -> Self {
        Self {
            entries: VecDeque::new(),
            limit: usize::from(DEFAULT_CLIPBOARD_LIMIT),
            next_id: 1,
        }
    }
}

impl ClipboardHistory {
    /// Add text as the newest entry, moving any duplicate to the front.
    ///
    /// Empty text is ignored, and the oldest unpinned entry is dropped once the
    /// history reaches the configured limit or the image budget.
    pub fn push(&mut self, text: String) {
        self.push_text(text);
    }

    /// Add text as the newest entry, moving any duplicate to the front.
    ///
    /// A duplicate keeps the existing entry's stable id and pinned state.
    pub fn push_text(&mut self, text: String) {
        if text.is_empty() {
            return;
        }
        if let Some(index) = self.entries.iter().position(|entry| {
            matches!(entry, ClipboardEntry::Text { text: existing, .. } if existing == &text)
        }) {
            if let Some(entry) = self.entries.remove(index) {
                self.entries.push_front(entry);
            }
            self.trim();
            return;
        }
        let id = self.take_id();
        self.entries.push_front(ClipboardEntry::Text {
            text,
            id,
            pinned: false,
        });
        self.trim();
    }

    /// Add an image as the newest entry and return its DIB hash.
    ///
    /// A duplicate hash moves the existing entry to the front with its already
    /// uploaded thumbnail, stable id and pinned state kept. The caller uploads a
    /// thumbnail, if one is available, and passes it to [`Self::attach_thumb`].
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
        let id = self.take_id();
        self.entries.push_front(ClipboardEntry::Image {
            width,
            height,
            thumb: None,
            dib,
            hash,
            id,
            pinned: false,
        });
        self.trim();
        hash
    }

    /// Fill the uploaded thumbnail on the image entry with `hash`.
    ///
    /// A missing entry is a no-op, so a thumbnail that arrives after Clear never
    /// resurrects an image. The upload counts toward the image budget, so the
    /// oldest unpinned image can go once its thumbnail is in.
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
                self.trim_images(IMAGE_BYTES_BUDGET);
                return;
            }
        }
    }

    /// Flip the pin on the entry with `id`.
    ///
    /// A missing id is a no-op, so a press queued against an entry that Clear
    /// removed changes nothing.
    pub fn toggle_pin(&mut self, id: u64) {
        for entry in &mut self.entries {
            match entry {
                ClipboardEntry::Text {
                    id: entry_id,
                    pinned,
                    ..
                }
                | ClipboardEntry::Image {
                    id: entry_id,
                    pinned,
                    ..
                } if *entry_id == id => {
                    *pinned = !*pinned;
                    return;
                }
                _ => {}
            }
        }
    }

    /// The newest `count` entries that match `filter`, newest first.
    pub fn filtered(
        &self,
        filter: ClipboardFilter,
        count: usize,
    ) -> impl Iterator<Item = &ClipboardEntry> + '_ {
        self.entries
            .iter()
            .filter(move |entry| filter.matches(entry))
            .take(count)
    }

    /// Change the retained-entry limit, trimming the oldest unpinned entries at
    /// once.
    pub fn set_limit(&mut self, limit: u16) {
        self.limit = usize::from(clamp_clipboard_limit(limit));
        self.trim_entries();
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

    /// Reserve the next monotonic entry id.
    fn take_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    /// Drop the oldest unpinned entries beyond the limit, then the oldest
    /// pinned entries if the history is still over.
    fn trim(&mut self) {
        self.trim_entries();
        self.trim_images(IMAGE_BYTES_BUDGET);
    }

    /// Drop the oldest unpinned entries until the count fits, then the oldest
    /// pinned entries. Pinned entries are never exempt from the limit itself.
    fn trim_entries(&mut self) {
        while self.entries.len() > self.limit {
            let Some(index) = self.entries.iter().rposition(|entry| !entry.is_pinned()) else {
                break;
            };
            self.entries.remove(index);
        }
        while self.entries.len() > self.limit {
            self.entries.pop_back();
        }
    }

    /// Drop the oldest unpinned images until their total bytes fit `budget`,
    /// then the oldest pinned images if it is still over.
    fn trim_images(&mut self, budget: usize) {
        let mut bytes = self
            .entries
            .iter()
            .map(ClipboardEntry::image_bytes)
            .sum::<usize>();
        while bytes > budget {
            let oldest_unpinned = self
                .entries
                .iter()
                .rposition(|entry| entry.is_image() && !entry.is_pinned());
            let Some(index) =
                oldest_unpinned.or_else(|| self.entries.iter().rposition(ClipboardEntry::is_image))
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

    fn id_of_text(history: &ClipboardHistory, text: &str) -> u64 {
        history
            .recent(history.len())
            .find(|entry| entry.text() == Some(text))
            .map(ClipboardEntry::id)
            .expect("the pushed text is present")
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
        assert_eq!(IMAGE_BYTES_BUDGET, 16 * 1024 * 1024);
        let mut history = ClipboardHistory::default();
        history.push(String::from("keep me"));
        let oldest = history.push_image(10, 10, image(10, 10, 3, 10));
        let newest = history.push_image(20, 20, image(20, 20, 4, 10));
        assert_eq!(history.len(), 3);

        // A smaller budget makes the eviction visible without a 16 MiB test.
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
            .map(|entry| entry.thumb().is_some())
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

    #[test]
    fn filter_selects_text_images_and_pinned_entries() {
        let mut history = ClipboardHistory::default();
        history.push(String::from("text one"));
        let pinned_text = id_of_text(&history, "text one");
        history.toggle_pin(pinned_text);
        let image_hash = history.push_image(8, 8, image(8, 8, 1, 8));
        history.push(String::from("text two"));

        let all = history.filtered(ClipboardFilter::All, 10).count();
        let text = history.filtered(ClipboardFilter::Text, 10).count();
        let images = history.filtered(ClipboardFilter::Images, 10).count();
        let pinned = history
            .filtered(ClipboardFilter::Pinned, 10)
            .collect::<Vec<_>>();

        assert_eq!(all, 3);
        assert_eq!(text, 2);
        assert_eq!(images, 1);
        assert_eq!(pinned.len(), 1, "only the pinned text matches");
        assert_eq!(pinned[0].text(), Some("text one"));
        assert_eq!(
            history
                .filtered(ClipboardFilter::Images, 10)
                .next()
                .and_then(|entry| entry.hash()),
            Some(image_hash)
        );
        assert_eq!(
            history.filtered(ClipboardFilter::All, 2).count(),
            2,
            "the count bounds the newest matches"
        );
    }

    #[test]
    fn pin_toggle_survives_a_new_push() {
        let mut history = ClipboardHistory::default();
        history.push(String::from("alpha"));
        let id = id_of_text(&history, "alpha");
        history.toggle_pin(id);
        assert!(
            history
                .recent(1)
                .next()
                .expect("alpha is present")
                .is_pinned()
        );

        history.push(String::from("beta"));
        let alpha = history
            .recent(2)
            .find(|entry| entry.text() == Some("alpha"))
            .expect("alpha survives a newer push");
        assert_eq!(alpha.id(), id, "the id is stable across a new copy");
        assert!(
            alpha.is_pinned(),
            "the pin follows the entry, not the index"
        );

        history.toggle_pin(id);
        assert!(
            !history
                .recent(2)
                .find(|entry| entry.text() == Some("alpha"))
                .expect("alpha is present")
                .is_pinned(),
            "a second toggle unpins by the same stable id"
        );
        history.toggle_pin(999);
        assert_eq!(history.len(), 2, "an unknown id changes nothing");
    }

    #[test]
    fn eviction_prefers_unpinned_entries() {
        let mut history = ClipboardHistory::default();
        history.set_limit(10);
        for index in 0..10 {
            history.push(format!("item-{index}"));
        }
        let oldest_id = id_of_text(&history, "item-0");
        history.toggle_pin(oldest_id);
        history.push(String::from("item-10"));

        assert_eq!(history.len(), 10, "the limit still caps the history");
        assert!(
            history
                .recent(10)
                .any(|entry| entry.text() == Some("item-0") && entry.is_pinned()),
            "the pinned oldest entry survives eviction"
        );
        assert!(
            !history
                .recent(10)
                .any(|entry| entry.text() == Some("item-1")),
            "the oldest unpinned entry is dropped instead"
        );

        // Pinned entries are not exempt: once nothing unpinned is left, the
        // oldest pinned entry goes too.
        for entry in history.entries.iter_mut() {
            match entry {
                ClipboardEntry::Text { pinned, .. } | ClipboardEntry::Image { pinned, .. } => {
                    *pinned = true;
                }
            }
        }
        // The public setter clamps to ten, so drive the internal limit directly
        // to prove the rule when nothing unpinned is left.
        history.limit = 9;
        history.trim_entries();
        assert_eq!(history.len(), 9, "the limit applies to pinned entries");
        assert!(
            !history
                .recent(20)
                .any(|entry| entry.text() == Some("item-0")),
            "the oldest pinned entry is dropped once all are pinned"
        );
    }

    #[test]
    fn image_budget_prefers_unpinned_images() {
        let mut history = ClipboardHistory::default();
        let oldest = history.push_image(1, 1, image(1, 1, 1, 10));
        let middle = history.push_image(2, 2, image(2, 2, 2, 10));
        let newest = history.push_image(3, 3, image(3, 3, 3, 10));
        let pinned_id = history
            .recent(3)
            .find(|entry| entry.hash() == Some(oldest))
            .map(ClipboardEntry::id)
            .expect("the oldest image is present");
        history.toggle_pin(pinned_id);

        history.trim_images(20);
        let hashes = history
            .recent(3)
            .filter_map(ClipboardEntry::hash)
            .collect::<Vec<_>>();
        assert_eq!(
            hashes,
            vec![newest, oldest],
            "the middle unpinned image is dropped before the pinned oldest one"
        );

        history.trim_images(10);
        assert_eq!(
            history
                .recent(3)
                .filter_map(ClipboardEntry::hash)
                .collect::<Vec<_>>(),
            vec![oldest],
            "the newer unpinned image goes before the pinned one"
        );

        history.trim_images(0);
        assert_eq!(
            history.len(),
            0,
            "pinned images are evicted once nothing else is left"
        );
        assert_ne!(middle, oldest, "the three fixture hashes are distinct");
    }

    #[test]
    fn dedupe_keeps_the_pinned_state_and_id() {
        let mut history = ClipboardHistory::default();
        history.push(String::from("alpha"));
        let text_id = id_of_text(&history, "alpha");
        history.toggle_pin(text_id);

        history.push(String::from("beta"));
        history.push(String::from("alpha"));
        let alpha = history
            .recent(2)
            .next()
            .expect("the duplicate moved to the front");
        assert_eq!(alpha.text(), Some("alpha"));
        assert_eq!(alpha.id(), text_id, "the text id survives de-dupe");
        assert!(alpha.is_pinned(), "the text pin survives de-dupe");

        let first = history.push_image(4, 4, image(4, 4, 4, 8));
        let image_id = history
            .recent(history.len())
            .find(|entry| entry.hash() == Some(first))
            .map(ClipboardEntry::id)
            .expect("the image is present");
        history.toggle_pin(image_id);
        history.push_image(8, 8, image(8, 8, 8, 8));
        history.push_image(4, 4, image(4, 4, 4, 8));

        let image_entry = history
            .recent(1)
            .next()
            .expect("the duplicate image moved to the front");
        assert_eq!(image_entry.hash(), Some(first));
        assert_eq!(image_entry.id(), image_id, "the image id survives de-dupe");
        assert!(image_entry.is_pinned(), "the image pin survives de-dupe");
    }
}
