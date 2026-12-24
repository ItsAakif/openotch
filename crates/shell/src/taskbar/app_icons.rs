//! Unified raw app-icon book and per-surface lazy pixel cache.
//!
//! One shared [`AppIconBook`] holds every extracted roster and catalog icon as
//! raw RGBA bytes; each bar or HyperSearch surface owns an [`AppIconCache`] that
//! uploads a Rune pixel handle only for the app ids it actually shows. The book
//! never holds a GPU handle, so it can be shared across windows and threads
//! behind a mutex. Roster icons win over catalog icons for the same app id, and
//! both the book and every cache are bounded by entries and RGBA bytes.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};

use openotch_platform::taskbar::{AppId, AppsSnapshot, CatalogSnapshot, IconImage};
use openotch_ui::rune::Pixels;

/// Longest roster icon set kept in the book (matches the platform roster cap).
pub const MAX_BOOK_ROSTER_ICONS: usize = 48;
/// Longest catalog icon set kept in the book (matches the platform catalog cap).
pub const MAX_BOOK_CATALOG_ICONS: usize = 160;
/// Roster icon edge the book budgets for, in pixels (matches platform extraction).
pub const MAX_BOOK_ICON_EDGE: u32 = 128;
/// Catalog and recent icon edge the book budgets for, in pixels.
const BOOK_CATALOG_ICON_EDGE: u32 = 64;
/// Hard ingest edge for stored artwork, in pixels. Headless fixture artwork is
/// still painted at 192 px; live extraction tops out at 128 px and the byte
/// budget below evicts any oversized entries first.
const MAX_INGEST_ICON_EDGE: u32 = 192;
/// Byte budget: 48 roster icons at 128 px plus 160 catalog icons at 64 px.
pub const MAX_BOOK_BYTES: usize =
    MAX_BOOK_ROSTER_ICONS * (MAX_BOOK_ICON_EDGE as usize) * (MAX_BOOK_ICON_EDGE as usize) * 4
        + MAX_BOOK_CATALOG_ICONS
            * (BOOK_CATALOG_ICON_EDGE as usize)
            * (BOOK_CATALOG_ICON_EDGE as usize)
            * 4;
/// Longest per-surface cache entries: the bounded roster plus catalog.
pub const MAX_CACHE_ENTRIES: usize = MAX_BOOK_ROSTER_ICONS + MAX_BOOK_CATALOG_ICONS;
/// Byte budget for one surface cache: the same computed icon budget.
pub const MAX_CACHE_BYTES: usize = MAX_BOOK_BYTES;

/// Where one icon in the book came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppIconOrigin {
    /// A running or pinned roster icon, extracted at 128 px.
    Roster,
    /// An installed catalog icon, extracted at 64 px.
    Catalog,
}

/// A cloneable shared handle to the one raw-icon book.
pub type SharedAppIconBook = Arc<Mutex<AppIconBook>>;

/// One bounded set of raw icons with a deterministic recency order.
#[derive(Clone, Debug)]
struct IconSet {
    entries: HashMap<AppId, IconImage>,
    order: VecDeque<AppId>,
    bytes: usize,
    capacity: usize,
}

impl IconSet {
    fn new(capacity: usize) -> Self {
        Self {
            entries: HashMap::new(),
            order: VecDeque::new(),
            bytes: 0,
            capacity,
        }
    }

    fn get(&self, id: &AppId) -> Option<&IconImage> {
        self.entries.get(id)
    }

    fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
        self.bytes = 0;
    }

    fn push(&mut self, id: AppId, image: IconImage) {
        self.bytes = self.bytes.saturating_add(image.byte_len());
        self.entries.insert(id.clone(), image);
        self.order.push_back(id);
        while self.entries.len() > self.capacity {
            if self.remove_oldest().is_none() {
                break;
            }
        }
    }

    fn remove_oldest(&mut self) -> Option<IconImage> {
        let id = self.order.pop_front()?;
        let image = self.entries.remove(&id)?;
        self.bytes = self.bytes.saturating_sub(image.byte_len());
        Some(image)
    }
}

/// The shell-wide raw icon book fed by roster and catalog snapshots.
///
/// Icons are stored as [`IconImage`] clones (the RGBA buffer is shared by
/// `Arc`), so feeding a repeated snapshot is cheap and never uploads pixels.
#[derive(Clone, Debug)]
pub struct AppIconBook {
    roster: IconSet,
    catalog: IconSet,
    bytes: usize,
    generation: u64,
}

impl Default for AppIconBook {
    fn default() -> Self {
        Self {
            roster: IconSet::new(MAX_BOOK_ROSTER_ICONS),
            catalog: IconSet::new(MAX_BOOK_CATALOG_ICONS),
            bytes: 0,
            generation: 0,
        }
    }
}

impl AppIconBook {
    /// An empty icon book.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Replace the roster icon set; returns whether anything changed.
    pub fn set_roster(&mut self, icons: impl IntoIterator<Item = (AppId, IconImage)>) -> bool {
        self.replace(AppIconOrigin::Roster, icons)
    }

    /// Replace the catalog icon set; returns whether anything changed.
    pub fn set_catalog(&mut self, icons: impl IntoIterator<Item = (AppId, IconImage)>) -> bool {
        self.replace(AppIconOrigin::Catalog, icons)
    }

    /// Replace the roster icons with the artwork carried by `snapshot`.
    pub fn apply_roster(&mut self, snapshot: &AppsSnapshot) -> bool {
        self.set_roster(
            snapshot
                .apps
                .iter()
                .filter_map(|app| app.icon.as_ref().map(|icon| (app.id.clone(), icon.clone()))),
        )
    }

    /// Replace the catalog icons with the artwork carried by `snapshot`.
    pub fn apply_catalog(&mut self, snapshot: &CatalogSnapshot) -> bool {
        self.set_catalog(snapshot.entries.iter().filter_map(|entry| {
            entry
                .icon
                .as_ref()
                .map(|icon| (entry.id.clone(), icon.clone()))
        }))
    }

    fn replace(
        &mut self,
        origin: AppIconOrigin,
        icons: impl IntoIterator<Item = (AppId, IconImage)>,
    ) -> bool {
        let capacity = match origin {
            AppIconOrigin::Roster => MAX_BOOK_ROSTER_ICONS,
            AppIconOrigin::Catalog => MAX_BOOK_CATALOG_ICONS,
        };
        let mut next: Vec<(AppId, IconImage)> = Vec::with_capacity(capacity.min(64));
        let mut seen: HashSet<AppId> = HashSet::new();
        for (id, image) in icons {
            if next.len() >= capacity {
                break;
            }
            if !valid_icon(&image) || !seen.insert(id.clone()) {
                continue;
            }
            next.push((id, image));
        }
        let set = match origin {
            AppIconOrigin::Roster => &mut self.roster,
            AppIconOrigin::Catalog => &mut self.catalog,
        };
        if same_contents(set, &next) {
            return false;
        }
        set.clear();
        for (id, image) in next {
            set.push(id, image);
        }
        self.recompute_bytes();
        self.evict_over_budget();
        self.generation = self.generation.wrapping_add(1);
        true
    }

    fn recompute_bytes(&mut self) {
        self.bytes = self.roster.bytes.saturating_add(self.catalog.bytes);
    }

    /// Keep the roster and drop the oldest catalog entries first under pressure.
    fn evict_over_budget(&mut self) {
        while self.bytes > MAX_BOOK_BYTES {
            let removed = if self.catalog.remove_oldest().is_some() {
                true
            } else {
                self.roster.remove_oldest().is_some()
            };
            if !removed {
                break;
            }
            self.recompute_bytes();
        }
    }

    /// The raw icon for `id`; the roster wins over the catalog.
    #[must_use]
    pub fn get(&self, id: &AppId) -> Option<&IconImage> {
        self.roster.get(id).or_else(|| self.catalog.get(id))
    }

    /// Where the icon for `id` came from, when present.
    #[must_use]
    pub fn origin(&self, id: &AppId) -> Option<AppIconOrigin> {
        if self.roster.get(id).is_some() {
            Some(AppIconOrigin::Roster)
        } else if self.catalog.get(id).is_some() {
            Some(AppIconOrigin::Catalog)
        } else {
            None
        }
    }

    /// Whether the book holds no icon at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.roster.entries.is_empty() && self.catalog.entries.is_empty()
    }

    /// Total book entries across the roster and catalog sets.
    #[must_use]
    pub fn len(&self) -> usize {
        self.roster.entries.len() + self.catalog.entries.len()
    }

    /// Roster entries kept in the book.
    #[must_use]
    pub fn roster_len(&self) -> usize {
        self.roster.entries.len()
    }

    /// Catalog entries kept in the book.
    #[must_use]
    pub fn catalog_len(&self) -> usize {
        self.catalog.entries.len()
    }

    /// RGBA bytes held by both sets together.
    #[must_use]
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// Monotonic content generation; bumps only when an icon set changed.
    #[must_use]
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Drop every icon and invalidate every surface cache.
    pub fn clear(&mut self) {
        if self.is_empty() {
            return;
        }
        self.roster.clear();
        self.catalog.clear();
        self.bytes = 0;
        self.generation = self.generation.wrapping_add(1);
    }
}

/// Whether two icons carry the same edge and bytes (pointer-equal buffers skip
/// the byte comparison for repeated snapshots).
fn same_icon(left: &IconImage, right: &IconImage) -> bool {
    left.width == right.width
        && left.height == right.height
        && (Arc::ptr_eq(&left.rgba, &right.rgba) || left.rgba == right.rgba)
}

/// Whether the set already holds exactly `next` in the same order.
fn same_contents(set: &IconSet, next: &[(AppId, IconImage)]) -> bool {
    if set.order.len() != next.len() {
        return false;
    }
    set.order
        .iter()
        .zip(next)
        .all(|(id, (next_id, next_image))| {
            id == next_id
                && set
                    .entries
                    .get(id)
                    .is_some_and(|current| same_icon(current, next_image))
        })
}

/// Whether an icon fits the bounded square edge and carries exact RGBA bytes.
fn valid_icon(image: &IconImage) -> bool {
    if image.width == 0
        || image.height == 0
        || image.width > MAX_INGEST_ICON_EDGE
        || image.height > MAX_INGEST_ICON_EDGE
    {
        return false;
    }
    let Some(expected) = (image.width as usize)
        .checked_mul(image.height as usize)
        .and_then(|pixels| pixels.checked_mul(4))
    else {
        return false;
    };
    image.as_bytes().len() == expected
}

/// One uploaded icon and the byte count it occupies in a surface cache.
#[derive(Clone)]
struct CachedIcon {
    pixels: Pixels,
    bytes: usize,
}

/// A per-surface lazy cache of uploaded Rune pixel handles.
///
/// The cache clears itself whenever the book's content generation changes, and
/// only uploads ids passed to [`Self::ensure`], once per generation.
#[derive(Clone, Default)]
pub struct AppIconCache {
    entries: HashMap<AppId, CachedIcon>,
    order: VecDeque<AppId>,
    bytes: usize,
    generation: Option<u64>,
}

impl AppIconCache {
    /// An empty cache.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Upload pixels for the requested ids; returns how many new uploads ran.
    ///
    /// Already-cached ids are skipped, missing or invalid icons are ignored and
    /// both entry and byte bounds hold after every call.
    pub fn ensure<'a>(
        &mut self,
        book: &AppIconBook,
        ids: impl IntoIterator<Item = &'a AppId>,
    ) -> usize {
        let generation = book.generation();
        if self.generation != Some(generation) {
            self.entries.clear();
            self.order.clear();
            self.bytes = 0;
            self.generation = Some(generation);
        }
        let mut uploaded = 0usize;
        for id in ids {
            if self.entries.contains_key(id) {
                self.touch(id);
                continue;
            }
            let Some(image) = book.get(id) else {
                continue;
            };
            let Some(pixels) = upload(image) else {
                continue;
            };
            let bytes = image.byte_len();
            if bytes > MAX_CACHE_BYTES {
                continue;
            }
            self.insert(id.clone(), pixels, bytes);
            uploaded += 1;
        }
        uploaded
    }

    fn touch(&mut self, id: &AppId) {
        if let Some(position) = self.order.iter().position(|candidate| candidate == id) {
            let _ = self.order.remove(position);
        }
        self.order.push_back(id.clone());
    }

    fn insert(&mut self, id: AppId, pixels: Pixels, bytes: usize) {
        if let Some(previous) = self.entries.remove(&id) {
            self.bytes = self.bytes.saturating_sub(previous.bytes);
            if let Some(position) = self.order.iter().position(|candidate| candidate == &id) {
                let _ = self.order.remove(position);
            }
        }
        self.bytes = self.bytes.saturating_add(bytes);
        self.entries
            .insert(id.clone(), CachedIcon { pixels, bytes });
        self.order.push_back(id);
        while self.entries.len() > MAX_CACHE_ENTRIES || self.bytes > MAX_CACHE_BYTES {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if let Some(removed) = self.entries.remove(&oldest) {
                self.bytes = self.bytes.saturating_sub(removed.bytes);
            }
        }
    }

    /// The uploaded pixels for `id`, when cached.
    #[must_use]
    pub fn get(&self, id: &AppId) -> Option<&Pixels> {
        self.entries.get(id).map(|entry| &entry.pixels)
    }

    /// Whether `id` has uploaded pixels in this cache.
    #[must_use]
    pub fn contains(&self, id: &AppId) -> bool {
        self.entries.contains_key(id)
    }

    /// Whether the cache holds no uploaded icon.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Number of uploaded icons currently cached.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// RGBA bytes of the currently cached icons.
    #[must_use]
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// Drop every uploaded handle; the next `ensure` re-uploads.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
        self.bytes = 0;
        self.generation = None;
    }
}

/// Copy one validated raw icon into a Rune pixel handle.
fn upload(image: &IconImage) -> Option<Pixels> {
    if !valid_icon(image) {
        return None;
    }
    let pixels = Pixels::new();
    pixels.set(image.width, image.height, image.as_bytes().to_vec());
    Some(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;
    use openotch_platform::taskbar::{AppEntry, CatalogEntry, CatalogLauncher};

    fn image(edge: u32, fill: u8) -> IconImage {
        let bytes = (edge as usize) * (edge as usize) * 4;
        IconImage::new(edge, edge, vec![fill; bytes]).expect("bounded RGBA fixture")
    }

    fn id(name: &str) -> AppId {
        AppId::new(name)
    }

    #[test]
    fn book_bounds_entries_and_dedupes_by_id() {
        let mut book = AppIconBook::new();
        assert!(book.is_empty());
        assert_eq!(book.generation(), 0);

        let mut roster = vec![(id("first"), image(2, 1))];
        roster.push((id("first"), image(2, 9)));
        for index in 1..60 {
            roster.push((id(&format!("r-{index:02}")), image(2, (index % 251) as u8)));
        }
        assert!(book.set_roster(roster));
        assert_eq!(book.roster_len(), MAX_BOOK_ROSTER_ICONS);
        assert_eq!(book.len(), MAX_BOOK_ROSTER_ICONS);
        assert_eq!(
            book.get(&id("first")),
            Some(&image(2, 1)),
            "the first duplicate id wins"
        );
        assert_eq!(book.generation(), 1);
        let same: Vec<(AppId, IconImage)> = (0..MAX_BOOK_ROSTER_ICONS)
            .map(|index| {
                let name = if index == 0 {
                    String::from("first")
                } else {
                    format!("r-{index:02}")
                };
                let fill = if index == 0 { 1 } else { (index % 251) as u8 };
                (id(&name), image(2, fill))
            })
            .collect();
        assert!(
            !book.set_roster(same),
            "an identical roster snapshot does not bump the generation"
        );
        assert_eq!(book.generation(), 1);

        let catalog: Vec<(AppId, IconImage)> = (0..(MAX_BOOK_CATALOG_ICONS + 12))
            .map(|index| (id(&format!("c-{index:03}")), image(2, (index % 251) as u8)))
            .collect();
        assert!(book.set_catalog(catalog));
        assert_eq!(book.catalog_len(), MAX_BOOK_CATALOG_ICONS);
        assert_eq!(book.len(), MAX_BOOK_ROSTER_ICONS + MAX_BOOK_CATALOG_ICONS);
        assert!(book.bytes() <= MAX_BOOK_BYTES);
        assert_eq!(book.generation(), 2);
    }

    #[test]
    fn book_budget_matches_the_128_px_roster_and_64_px_catalog_edges() {
        assert_eq!(MAX_BOOK_ICON_EDGE, 128);
        assert_eq!(
            MAX_BOOK_BYTES,
            MAX_BOOK_ROSTER_ICONS * 128 * 128 * 4 + MAX_BOOK_CATALOG_ICONS * 64 * 64 * 4
        );
        assert_eq!(MAX_BOOK_BYTES, 5_767_168);
        assert_eq!(MAX_CACHE_BYTES, MAX_BOOK_BYTES);
    }

    #[test]
    fn book_enforces_the_byte_budget_evicting_catalog_first() {
        let edge = MAX_BOOK_ICON_EDGE as usize;
        let icon_bytes = edge * edge * 4;
        let mut book = AppIconBook::new();
        let roster: Vec<(AppId, IconImage)> = (0..MAX_BOOK_ROSTER_ICONS)
            .map(|index| {
                (
                    id(&format!("r-{index:02}")),
                    image(MAX_BOOK_ICON_EDGE, index as u8),
                )
            })
            .collect();
        assert!(book.set_roster(roster));
        assert_eq!(book.bytes(), MAX_BOOK_ROSTER_ICONS * icon_bytes);

        let catalog: Vec<(AppId, IconImage)> = (0..60)
            .map(|index| {
                (
                    id(&format!("c-{index:02}")),
                    image(MAX_BOOK_ICON_EDGE, 100 + index as u8),
                )
            })
            .collect();
        assert!(book.set_catalog(catalog));
        assert!(book.bytes() <= MAX_BOOK_BYTES);
        assert_eq!(book.roster_len(), MAX_BOOK_ROSTER_ICONS);
        assert_eq!(
            book.catalog_len(),
            40,
            "twenty oldest catalog icons are evicted to fit the byte budget"
        );
        assert_eq!(book.bytes(), 88 * icon_bytes);
        assert_eq!(book.bytes(), MAX_BOOK_BYTES);
        assert!(book.get(&id("c-00")).is_none());
        assert!(book.get(&id("c-19")).is_none());
        assert_eq!(book.origin(&id("c-20")), Some(AppIconOrigin::Catalog));
        assert_eq!(book.origin(&id("r-00")), Some(AppIconOrigin::Roster));
        assert_eq!(
            book.get(&id("c-59")),
            Some(&image(MAX_BOOK_ICON_EDGE, 100 + 59)),
            "the newest catalog icon stays"
        );
    }

    #[test]
    fn roster_icons_win_over_catalog_icons_for_the_same_id() {
        let mut book = AppIconBook::new();
        let same = id("shared-app");
        assert!(book.set_catalog(vec![
            (same.clone(), image(2, 1)),
            (id("catalog-only"), image(2, 2)),
        ]));
        assert!(book.set_roster(vec![(same.clone(), image(2, 3))]));
        assert_eq!(book.origin(&same), Some(AppIconOrigin::Roster));
        assert_eq!(book.get(&same), Some(&image(2, 3)));
        assert_eq!(book.len(), 3, "both sources stay stored");

        assert!(book.set_roster(Vec::new()));
        assert_eq!(book.origin(&same), Some(AppIconOrigin::Catalog));
        assert_eq!(book.get(&same), Some(&image(2, 1)));
        assert_eq!(book.get(&id("catalog-only")), Some(&image(2, 2)));

        book.clear();
        assert!(book.is_empty());
        assert!(book.get(&same).is_none());
        book.clear();
    }

    #[test]
    fn book_rejects_invalid_icons_and_snapshots_map_icons() {
        let oversized_edge = MAX_INGEST_ICON_EDGE + 1;
        let oversized_bytes = (oversized_edge as usize) * (oversized_edge as usize) * 4;
        let invalid = [
            IconImage {
                width: 0,
                height: 0,
                rgba: Arc::from(Vec::new()),
            },
            IconImage {
                width: 2,
                height: 2,
                rgba: Arc::from(vec![0u8; 3]),
            },
            IconImage {
                width: oversized_edge,
                height: oversized_edge,
                rgba: Arc::from(vec![0u8; oversized_bytes]),
            },
        ];
        let mut book = AppIconBook::new();
        assert!(
            !book.set_roster(
                invalid
                    .into_iter()
                    .enumerate()
                    .map(|(index, image)| (id(&format!("bad-{index}")), image))
            )
        );
        assert!(book.is_empty());
        assert!(
            book.set_roster(vec![(id("fixture"), image(MAX_INGEST_ICON_EDGE, 6))]),
            "headless fixture artwork at the ingest edge is accepted"
        );
        assert_eq!(
            book.get(&id("fixture")),
            Some(&image(MAX_INGEST_ICON_EDGE, 6))
        );

        let app = AppEntry {
            id: id("notepad"),
            name: String::from("Notepad"),
            pinned: true,
            running: true,
            foreground: false,
            windows: Vec::new(),
            icon: Some(image(MAX_BOOK_ICON_EDGE, 4)),
        };
        let snapshot = AppsSnapshot {
            apps: vec![app],
            generated_at: 0,
            unavailable: None,
        };
        assert!(book.apply_roster(&snapshot));
        assert_eq!(
            book.get(&id("notepad")),
            Some(&image(MAX_BOOK_ICON_EDGE, 4))
        );

        let entry = CatalogEntry {
            id: id("calc"),
            name: String::from("Calculator"),
            installed_at: 0,
            launcher: CatalogLauncher::Exe(std::path::PathBuf::from(r"C:\calc.exe")),
            icon: Some(image(64, 5)),
        };
        let snapshot = CatalogSnapshot {
            entries: vec![entry],
            unavailable: None,
        };
        assert!(book.apply_catalog(&snapshot));
        assert_eq!(book.origin(&id("calc")), Some(AppIconOrigin::Catalog));
    }

    #[test]
    fn cache_uploads_only_requested_ids_once_and_clears_on_change() {
        let mut book = AppIconBook::new();
        let (a, b, c, d, e) = (id("a"), id("b"), id("c"), id("d"), id("e"));
        assert!(book.set_roster(vec![(a.clone(), image(2, 1)), (b.clone(), image(2, 2))]));
        assert!(book.set_catalog(vec![(c.clone(), image(2, 3)), (d.clone(), image(2, 4)),]));

        let mut cache = AppIconCache::new();
        assert!(cache.is_empty());
        assert_eq!(
            cache.ensure(&book, [&a, &a, &b]),
            2,
            "dedupes ids in one call"
        );
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.bytes(), 32);
        assert!(cache.contains(&a));
        assert!(cache.get(&b).is_some());
        assert!(!cache.contains(&c), "unrequested catalog icons stay lazy");

        assert_eq!(cache.ensure(&book, [&a, &b, &c]), 1);
        assert_eq!(cache.ensure(&book, [&c, &id("missing")]), 0);
        assert_eq!(cache.len(), 3);

        // A content change bumps the generation and replaces the cache.
        assert!(book.set_catalog(vec![(c.clone(), image(2, 30)), (e.clone(), image(2, 5)),]));
        assert_eq!(cache.ensure(&book, [&a, &e]), 2);
        assert_eq!(cache.len(), 2);
        assert!(cache.contains(&a));
        assert!(cache.contains(&e));
        assert!(!cache.contains(&b), "stale generation entries are cleared");

        // Equal content rebuilt from new buffers keeps the generation.
        let generation = book.generation();
        assert!(!book.set_roster(vec![(a.clone(), image(2, 1)), (b.clone(), image(2, 2)),]));
        assert_eq!(book.generation(), generation);
        assert_eq!(cache.ensure(&book, [&a]), 0);
        assert_eq!(cache.ensure(&book, [&b]), 1, "the new roster entry uploads");

        cache.clear();
        assert!(cache.is_empty());
        assert_eq!(cache.bytes(), 0);
        assert_eq!(cache.ensure(&book, [&a]), 1, "clear forces a fresh upload");
        assert_eq!(cache.ensure(&book, [&a]), 0);
    }

    #[test]
    fn cache_enforces_entry_and_byte_bounds() {
        let mut book = AppIconBook::new();
        let roster: Vec<(AppId, IconImage)> = (0..MAX_BOOK_ROSTER_ICONS)
            .map(|index| (id(&format!("r-{index:02}")), image(2, index as u8)))
            .collect();
        let catalog: Vec<(AppId, IconImage)> = (0..MAX_BOOK_CATALOG_ICONS)
            .map(|index| (id(&format!("c-{index:03}")), image(2, index as u8)))
            .collect();
        assert!(book.set_roster(roster));
        assert!(book.set_catalog(catalog));
        let ids: Vec<AppId> = book
            .roster
            .order
            .iter()
            .chain(book.catalog.order.iter())
            .cloned()
            .collect();
        assert_eq!(ids.len(), MAX_CACHE_ENTRIES);

        let mut cache = AppIconCache::new();
        assert_eq!(
            cache.ensure(&book, ids.iter()),
            MAX_BOOK_ROSTER_ICONS + MAX_BOOK_CATALOG_ICONS
        );
        assert_eq!(cache.len(), MAX_CACHE_ENTRIES);
        assert_eq!(cache.bytes(), MAX_CACHE_ENTRIES * 16);
        assert!(cache.bytes() <= MAX_CACHE_BYTES);
        assert_eq!(cache.ensure(&book, ids.iter()), 0);

        // Entry eviction: direct inserts beyond the entry bound.
        let mut entries = AppIconCache::new();
        let pixels = Pixels::new();
        pixels.set(1, 1, vec![0u8; 4]);
        for index in 0..(MAX_CACHE_ENTRIES + 8) {
            entries.insert(id(&format!("e-{index}")), pixels.clone(), 4);
        }
        assert_eq!(entries.len(), MAX_CACHE_ENTRIES);
        assert!(entries.bytes() <= MAX_CACHE_BYTES);
        assert!(!entries.contains(&id("e-0")));
        assert!(entries.contains(&id(&format!("e-{}", MAX_CACHE_ENTRIES + 7))));

        // Byte eviction: 128 px-sized entries fit 88 whole icons in the budget.
        let edge = MAX_BOOK_ICON_EDGE as usize;
        let icon_bytes = edge * edge * 4;
        let mut bytes_cache = AppIconCache::new();
        for index in 0..95 {
            bytes_cache.insert(id(&format!("big-{index:02}")), pixels.clone(), icon_bytes);
        }
        assert_eq!(bytes_cache.len(), 88);
        assert_eq!(bytes_cache.bytes(), 88 * icon_bytes);
        assert_eq!(bytes_cache.bytes(), MAX_CACHE_BYTES);
        assert!(bytes_cache.bytes() <= MAX_CACHE_BYTES);
        assert!(!bytes_cache.contains(&id("big-00")));
        assert!(bytes_cache.contains(&id("big-94")));
    }

    #[test]
    fn shared_icon_book_is_send_and_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<SharedAppIconBook>();
        let book: SharedAppIconBook = SharedAppIconBook::default();
        let clone = Arc::clone(&book);
        assert!(clone.lock().expect("fresh mutex").is_empty());
    }
}
