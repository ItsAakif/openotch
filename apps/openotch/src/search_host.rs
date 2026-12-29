//! Live-only unified search and HyperSearch overlay host.
//!
//! Starts `SearchService`, `SearchActionService`, the HyperSearch
//! `HotkeyService` registration, the shared `FocusService` bridge and one
//! hidden full-display HyperSearch overlay per connected display only in live
//! builds. Feeds the corpus from the catalog/recent/pins fan-outs and settings
//! registry, forwards snapshots and action results into bar states and open
//! overlays, and routes copies to the existing clipboard worker. Tests and
//! headless scenes never start these workers or create overlays; the pure
//! router and fake-channel helpers are exercised without Win32.

#[cfg(not(test))]
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
#[cfg(not(test))]
use std::sync::mpsc;
use std::sync::mpsc::{Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex};

use crate::file_index_host::{IndexStatusHub, IndexStatusSink};
use openotch_platform::clipboard::ClipboardWrite;
use openotch_platform::focus::{FocusCommand, OverlayFocusId};
use openotch_platform::hotkey::{HotkeyChord, HotkeyCommand, HotkeyError, HotkeyRegistration};
use openotch_platform::recent::RecentEntry;
use openotch_platform::search::{
    AppId, DEFAULT_FILE_LIMIT, IndexStatus, RecentFile, SearchActionCommand, SearchActionEvent,
    SearchApp, SearchCommand, SearchEngine, SearchEvent, SearchSettings, UninstallModeCell,
};
use openotch_platform::taskbar::{CatalogCommand, CatalogEntry};
use openotch_shell::config::{SearchAffordance, Settings};
use openotch_shell::search::{HyperSearchEvent, QueryIds, SearchOverlayCommand};
use openotch_shell::settings_window::SearchSettingsApplier;
use openotch_shell::taskbar::{BarState, SharedAppIconBook};
use openotch_shell::{NotchState, Theme};
use openotch_ui::rune::{AnyWindowSpec, AppHandle, Color, Display, WindowOptions, WindowSpec};

#[cfg(not(test))]
use openotch_platform::focus::FocusEvent;
#[cfg(not(test))]
use openotch_platform::hotkey::{HotkeyEvent, HotkeyService};
#[cfg(not(test))]
use openotch_platform::search::{SearchActionService, SearchService, SystemActionBackend};
#[cfg(not(test))]
use openotch_shell::search::{
    HyperSearchChannels, HyperSearchHostSignal, HyperSearchState, HyperSearchSurface,
    SearchUiEvent, hypersearch_focus, hypersearch_poll, hypersearch_view, search_entries,
};
#[cfg(not(test))]
use openotch_ui::rune::{
    Availability, DisplayTarget, KeyPolicy, OverlayHandle, OverlayInput, OverlayOptions,
    OverlayPlacement, OverlaySpec, Tx,
};
#[cfg(not(test))]
use std::time::Duration;

use crate::bar_set::{SurfaceEntry, lock};

/// A cloneable, testable feed into the search command channel and icon book.
#[derive(Clone, Default)]
pub(crate) struct SearchFeed {
    commands: Option<Arc<Mutex<Sender<SearchCommand>>>>,
    icon_book: SharedAppIconBook,
}

impl SearchFeed {
    /// Build a feed around a live search command sender and shared icon book.
    pub(crate) fn new(tx: Sender<SearchCommand>, icon_book: SharedAppIconBook) -> Self {
        Self {
            commands: Some(Arc::new(Mutex::new(tx))),
            icon_book,
        }
    }

    /// Build a feed with no search command channel yet, sharing `icon_book`.
    pub(crate) fn without_commands(icon_book: SharedAppIconBook) -> Self {
        Self {
            commands: None,
            icon_book,
        }
    }

    /// Replace the shared raw catalog icons without cloning them into apps.
    pub(crate) fn set_catalog_icons(&self, entries: &[CatalogEntry]) {
        let mut book = lock(&self.icon_book);
        let _ = book.set_catalog(entries.iter().filter_map(|entry| {
            entry
                .icon
                .as_ref()
                .map(|icon| (entry.id.clone(), icon.clone()))
        }));
    }

    /// Best-effort send of one corpus command; a stopped worker is ignored.
    pub(crate) fn send(&self, command: SearchCommand) {
        let Some(tx) = &self.commands else {
            return;
        };
        let guard = tx.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let _ = guard.send(command);
    }
}

/// Typed atomic wrapper for the bar's search engine.
#[derive(Debug)]
pub(crate) struct AtomicSearchEngine(AtomicU8);

impl AtomicSearchEngine {
    /// Create the atomic seeded with `engine`.
    pub(crate) fn new(engine: SearchEngine) -> Self {
        Self(AtomicU8::new(match engine {
            SearchEngine::Windows => 0,
            SearchEngine::HyperSearch => 1,
        }))
    }

    /// Load the current engine with acquire ordering.
    pub(crate) fn load(&self) -> SearchEngine {
        match self.0.load(Ordering::Acquire) {
            1 => SearchEngine::HyperSearch,
            _ => SearchEngine::Windows,
        }
    }

    /// Store the current engine with release ordering.
    pub(crate) fn store(&self, engine: SearchEngine) {
        self.0.store(
            match engine {
                SearchEngine::Windows => 0,
                SearchEngine::HyperSearch => 1,
            },
            Ordering::Release,
        );
    }
}

/// Typed atomic wrapper for the bar's search affordance.
#[derive(Debug)]
pub(crate) struct AtomicSearchAffordance(AtomicU8);

impl AtomicSearchAffordance {
    /// Create the atomic seeded with `affordance`.
    pub(crate) fn new(affordance: SearchAffordance) -> Self {
        Self(AtomicU8::new(match affordance {
            SearchAffordance::Field => 0,
            SearchAffordance::Icon => 1,
            SearchAffordance::Hide => 2,
        }))
    }

    /// Load the current affordance with acquire ordering.
    pub(crate) fn load(&self) -> SearchAffordance {
        match self.0.load(Ordering::Acquire) {
            1 => SearchAffordance::Icon,
            2 => SearchAffordance::Hide,
            _ => SearchAffordance::Field,
        }
    }

    /// Store the current affordance with release ordering.
    pub(crate) fn store(&self, affordance: SearchAffordance) {
        self.0.store(
            match affordance {
                SearchAffordance::Field => 0,
                SearchAffordance::Icon => 1,
                SearchAffordance::Hide => 2,
            },
            Ordering::Release,
        );
    }
}

/// Shared slot holding the live catalog command sender, when one exists.
#[derive(Clone, Default)]
pub(crate) struct CatalogRefresh(Arc<Mutex<Option<SyncSender<CatalogCommand>>>>);

impl CatalogRefresh {
    /// Replace the known catalog sender with the live worker channel.
    pub(crate) fn install(&self, tx: Option<SyncSender<CatalogCommand>>) {
        *lock(&self.0) = tx;
    }

    /// Ask the catalog worker for one refresh without blocking the caller.
    pub(crate) fn refresh(&self) -> bool {
        let tx = lock(&self.0).clone();
        tx.is_some_and(|tx| tx.try_send(CatalogCommand::Refresh).is_ok())
    }
}

/// Resolved live theme and accent shared by the bar and HyperSearch.
///
/// The settings window pushes the resolved bar appearance here on every accent
/// or theme change. The live host reads the current values when it builds an
/// overlay and installs an observer that refreshes every open overlay in place,
/// so HyperSearch follows the bar without a restart. Clones share one value;
/// without an installed observer (tests, headless runs, bar off) updates stay
/// a safe no-op and never block the UI thread.
#[derive(Clone)]
pub(crate) struct SearchAppearance {
    inner: Arc<SearchAppearanceInner>,
}

/// Callback invoked when the resolved appearance changes.
type AppearanceObserver = Arc<dyn Fn(Theme, Color) + Send + Sync>;

/// Shared appearance values and the optional live host observer.
struct SearchAppearanceInner {
    values: Mutex<SearchAppearanceValues>,
    observer: Mutex<Option<AppearanceObserver>>,
}

/// One resolved theme and accent pair.
#[derive(Clone, Copy, Debug, PartialEq)]
struct SearchAppearanceValues {
    theme: Theme,
    accent: Color,
}

impl Default for SearchAppearance {
    fn default() -> Self {
        Self::new(Theme::Ios, openotch_ui::tokens::ACCENT_CYAN)
    }
}

impl SearchAppearance {
    /// Create a shared appearance handle seeded with the launch values.
    #[must_use]
    pub(crate) fn new(theme: Theme, accent: Color) -> Self {
        Self {
            inner: Arc::new(SearchAppearanceInner {
                values: Mutex::new(SearchAppearanceValues { theme, accent }),
                observer: Mutex::new(None),
            }),
        }
    }

    /// The current resolved theme and accent.
    #[must_use]
    pub(crate) fn load(&self) -> (Theme, Color) {
        let values = lock(&self.inner.values);
        (values.theme, values.accent)
    }

    /// Install the live host callback that refreshes open overlays.
    pub(crate) fn set_observer(&self, observer: AppearanceObserver) {
        *lock(&self.inner.observer) = Some(observer);
    }

    /// Store a resolved theme and accent; returns whether either changed.
    pub(crate) fn set(&self, theme: Theme, accent: Color) -> bool {
        let changed = {
            let mut values = lock(&self.inner.values);
            let changed = values.theme != theme || values.accent != accent;
            if changed {
                *values = SearchAppearanceValues { theme, accent };
            }
            changed
        };
        if changed {
            self.notify(theme, accent);
        }
        changed
    }

    /// Call the installed observer outside every value lock.
    fn notify(&self, theme: Theme, accent: Color) {
        let observer = lock(&self.inner.observer).clone();
        if let Some(observer) = observer {
            observer(theme, accent);
        }
    }
}

/// The channels one live bar set shares with the search host.
#[derive(Clone)]
pub(crate) struct SearchHost {
    /// Query/corpus channel to `SearchService`.
    pub(crate) search_tx: Option<Sender<SearchCommand>>,
    /// Action channel to `SearchActionService`.
    pub(crate) action_tx: Option<SyncSender<SearchActionCommand>>,
    /// Bar search presses routed to the live HyperSearch host.
    pub(crate) overlay_tx: Option<Sender<SearchOverlayCommand>>,
    /// Shared monotonic query id sequence for Start and HyperSearch.
    pub(crate) query_ids: Option<QueryIds>,
    /// Which engine the bar search entry opens.
    pub(crate) search_engine: Arc<AtomicSearchEngine>,
    /// How the bar draws its search entry.
    pub(crate) search_affordance: Arc<AtomicSearchAffordance>,
    /// Shared Files result limit pushed to every bar state.
    pub(crate) search_file_limit: Arc<AtomicU8>,
    /// Shared `extras.quick_commands` gate for HyperSearch quick command rows.
    pub(crate) quick_commands: Arc<AtomicBool>,
    /// Shared focus broker commands for the bar and HyperSearch overlays.
    pub(crate) focus_tx: Option<Sender<FocusCommand>>,
    /// Shared raw roster and catalog icon book used by bars and overlays.
    pub(crate) icon_book: SharedAppIconBook,
    /// Shared catalog sender for one-shot post-uninstall refreshes.
    pub(crate) catalog_refresh: CatalogRefresh,
    /// Live resolved theme and accent shared with HyperSearch overlays.
    pub(crate) appearance: SearchAppearance,
}

impl Default for SearchHost {
    fn default() -> Self {
        Self {
            search_tx: None,
            action_tx: None,
            overlay_tx: None,
            query_ids: None,
            search_engine: Arc::new(AtomicSearchEngine::new(SearchEngine::Windows)),
            search_affordance: Arc::new(AtomicSearchAffordance::new(SearchAffordance::Field)),
            search_file_limit: Arc::new(AtomicU8::new(DEFAULT_FILE_LIMIT)),
            quick_commands: Arc::new(AtomicBool::new(false)),
            focus_tx: None,
            icon_book: SharedAppIconBook::default(),
            catalog_refresh: CatalogRefresh::default(),
            appearance: SearchAppearance::default(),
        }
    }
}

/// Apply the persisted uninstall mode through the shared atomic cell.
///
/// `SearchActionService` reads the cell on every Execute, so neither a full
/// bounded command queue nor a reopened overlay can leave the worker on a
/// stale mode. Storing the initial value on startup and every live settings
/// snapshot uses this one path.
pub(crate) fn send_initial_uninstall_mode(
    mode_cell: Option<&UninstallModeCell>,
    settings: &SearchSettings,
) {
    if let Some(cell) = mode_cell {
        cell.store(settings.uninstall_mode);
    }
}

/// Apply one normalized search settings snapshot to the shared bar atomics,
/// the atomic uninstall mode and every open bar surface.
///
/// The uninstall mode is stored in the shared cell before any surface update,
/// so it reaches the worker on its next Execute even when the bounded action
/// queue is full.
pub(crate) fn apply_search_settings_to_bars(
    settings: &SearchSettings,
    engine_atomic: &AtomicSearchEngine,
    file_limit_atomic: &AtomicU8,
    mode_cell: Option<&UninstallModeCell>,
    surfaces: &Arc<Mutex<Vec<SurfaceEntry>>>,
) {
    engine_atomic.store(settings.bar_search_engine);
    let file_limit = settings.file_limit;
    file_limit_atomic.store(file_limit, Ordering::Release);
    if let Some(cell) = mode_cell {
        cell.store(settings.uninstall_mode);
    }
    let engine = settings.bar_search_engine;
    for entry in lock(surfaces).iter() {
        entry.update_state(Box::new(move |state: &mut BarState| {
            state.search_engine = engine;
            state.set_search_file_limit(file_limit);
        }));
    }
}

impl SearchHost {
    /// A feed clone for corpus fan-outs.
    pub(crate) fn feed(&self) -> SearchFeed {
        SearchFeed {
            commands: self.search_tx.clone().map(|tx| Arc::new(Mutex::new(tx))),
            icon_book: Arc::clone(&self.icon_book),
        }
    }
}

/// One display reduced to what the HyperSearch host needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OverlayTarget {
    /// Lowercased monitor device name, matching the bar display name.
    pub(crate) name: String,
    /// Stable focus owner id of this display's overlay.
    pub(crate) owner: OverlayFocusId,
    /// Physical display bounds `(x, y, width, height)`.
    pub(crate) bounds: (i32, i32, u32, u32),
    /// Whether this is the primary display.
    pub(crate) primary: bool,
}

/// Host-side routing state for the global shortcut and bar entry.
#[derive(Clone, Debug)]
pub(crate) struct HyperSearchRouter {
    /// Latest normalized search settings.
    pub(crate) settings: SearchSettings,
    /// Latest shortcut registration status.
    pub(crate) hotkey_status: HotkeyRegistration,
    /// Display overlay that is opening, open or closing, if any.
    pub(crate) active: Option<OverlayFocusId>,
}

impl HyperSearchRouter {
    /// Build a router from settings; the shortcut starts unregistered.
    #[must_use]
    pub(crate) fn new(settings: SearchSettings) -> Self {
        Self {
            settings: settings.normalize(),
            hotkey_status: HotkeyRegistration::Disabled,
            active: None,
        }
    }

    /// Decide which overlay a registered hotkey press toggles or opens.
    ///
    /// Returns `None` when HyperSearch is off, the shortcut is off, or the
    /// last registration did not succeed, so a conflict can never open the
    /// overlay from the shortcut.
    #[must_use]
    pub(crate) fn hotkey(
        &mut self,
        targets: &[OverlayTarget],
        foreground: Option<(i32, i32, i32, i32)>,
        pointer: Option<(i32, i32)>,
    ) -> Option<(OverlayFocusId, HyperSearchEvent)> {
        if !self.settings.hypersearch_enabled
            || !self.settings.global_shortcut_enabled
            || self.hotkey_status != HotkeyRegistration::Registered
        {
            return None;
        }
        let owner = match self.active {
            Some(owner) if targets.iter().any(|target| target.owner == owner) => owner,
            _ => pick_overlay_display(targets, foreground, pointer)?.owner,
        };
        self.active = Some(owner);
        Some((
            owner,
            HyperSearchEvent::HotkeyPressed {
                file_limit: self.settings.file_limit,
            },
        ))
    }

    /// Choose the overlay for one bar search entry, falling back to primary.
    #[must_use]
    pub(crate) fn bar_open(
        &mut self,
        targets: &[OverlayTarget],
        display: &str,
        seed: String,
    ) -> Option<(OverlayFocusId, HyperSearchEvent)> {
        let wanted = display.to_ascii_lowercase();
        let target = targets
            .iter()
            .find(|target| target.name == wanted)
            .or_else(|| targets.iter().find(|target| target.primary))
            .or_else(|| targets.first())?;
        self.active = Some(target.owner);
        Some((
            target.owner,
            HyperSearchEvent::OpenFromBar {
                seed,
                file_limit: self.settings.file_limit,
            },
        ))
    }

    /// Clear the active overlay after its surface hid.
    pub(crate) fn hidden(&mut self, owner: OverlayFocusId) {
        if self.active == Some(owner) {
            self.active = None;
        }
    }
}

/// Pick the display overlay for a fresh hotkey open.
///
/// Foreground-window bounds choose the display with the largest overlap, then
/// the pointer picks a display, then the primary display, then the first.
#[must_use]
pub(crate) fn pick_overlay_display(
    targets: &[OverlayTarget],
    foreground: Option<(i32, i32, i32, i32)>,
    pointer: Option<(i32, i32)>,
) -> Option<&OverlayTarget> {
    if let Some(rect) = foreground {
        let mut best: Option<(&OverlayTarget, i64)> = None;
        for target in targets {
            let area = intersection_area(target.bounds, rect);
            if area > 0 && best.is_none_or(|(_, current)| area > current) {
                best = Some((target, area));
            }
        }
        if let Some((target, _)) = best {
            return Some(target);
        }
    }
    if let Some((x, y)) = pointer
        && let Some(target) = targets
            .iter()
            .find(|target| contains_point(target.bounds, x, y))
    {
        return Some(target);
    }
    targets
        .iter()
        .find(|target| target.primary)
        .or_else(|| targets.first())
}

fn contains_point(bounds: (i32, i32, u32, u32), x: i32, y: i32) -> bool {
    let left = i64::from(bounds.0);
    let top = i64::from(bounds.1);
    let right = left + i64::from(bounds.2);
    let bottom = top + i64::from(bounds.3);
    let x = i64::from(x);
    let y = i64::from(y);
    (left..right).contains(&x) && (top..bottom).contains(&y)
}

fn intersection_area(bounds: (i32, i32, u32, u32), rect: (i32, i32, i32, i32)) -> i64 {
    let left = i64::from(bounds.0).max(i64::from(rect.0));
    let top = i64::from(bounds.1).max(i64::from(rect.1));
    let right = (i64::from(bounds.0) + i64::from(bounds.2)).min(i64::from(rect.2));
    let bottom = (i64::from(bounds.1) + i64::from(bounds.3)).min(i64::from(rect.3));
    if right <= left || bottom <= top {
        0
    } else {
        (right - left) * (bottom - top)
    }
}

/// Resolves a live pin sender on demand so pin worker threads stay lazy.
pub(crate) type PinSenderFactory = Arc<dyn Fn() -> Sender<Vec<String>> + Send + Sync>;

/// Inputs the live composition root gives the search host at startup.
pub(crate) struct LiveSearchStart<'a> {
    /// The app handle that creates the hidden per-display overlays.
    pub(crate) app: AppHandle<NotchState>,
    /// Connected displays at launch.
    pub(crate) displays: &'a [Display],
    /// Normalized launch settings.
    pub(crate) settings: &'a Settings,
    /// The single raw icon book created by the shared service stack.
    pub(crate) icon_book: SharedAppIconBook,
    /// The live bar surface registry shared with the focus bridge.
    pub(crate) surfaces: Arc<Mutex<Vec<SurfaceEntry>>>,
    /// Shared persisted dock pin values.
    pub(crate) pins: Arc<Mutex<Vec<String>>>,
    /// Lazy factory for the dock pin relay sender used by overlay Pin to dock.
    pub(crate) pin_tx: PinSenderFactory,
    /// Shared persisted Openotch Start pin values.
    pub(crate) start_pins: Arc<Mutex<Vec<String>>>,
    /// Lazy factory for the Start pin relay sender used by overlay Pin to Start.
    pub(crate) start_pin_tx: PinSenderFactory,
    /// Shared clipboard copy worker channel.
    pub(crate) clipboard_tx: Option<Sender<ClipboardWrite>>,
    /// Resolved bar theme for overlay rendering.
    pub(crate) theme: Theme,
    /// Live accent for focus rings and selection.
    pub(crate) accent: Color,
    /// Opens the settings window from a search result.
    pub(crate) open_settings: Arc<dyn Fn() + Send + Sync>,
    /// App-level index status listener wired by F11; tests pass `None`.
    pub(crate) index_status_sink: Option<IndexStatusSink>,
    /// Shared `extras.quick_commands` gate updated by the settings writer.
    pub(crate) quick_commands: Arc<AtomicBool>,
}

/// The host channels and live applier returned to the app.
#[derive(Clone)]
pub(crate) struct SearchRuntime {
    /// Channels shared with the bar workers.
    pub(crate) host: SearchHost,
    /// Applies Search settings to the worker, shortcut and bar surfaces.
    pub(crate) applier: Arc<dyn SearchSettingsApplier>,
    #[cfg(not(test))]
    live: Option<Arc<LiveSearch>>,
}

impl SearchRuntime {
    /// Reconcile the hidden overlays after a display hot-plug or removal.
    pub(crate) fn on_displays(&self, displays: &[Display]) {
        #[cfg(not(test))]
        if let Some(live) = &self.live {
            live.sync_displays(displays);
        }
        #[cfg(test)]
        let _ = displays;
    }

    /// A disabled runtime with no workers, overlays or applier side effects.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn disabled() -> Self {
        Self {
            host: SearchHost::default(),
            applier: Arc::new(DisabledApplier),
        }
    }
}

/// Applier used when no live search host exists in tests.
#[cfg(test)]
struct DisabledApplier;

#[cfg(test)]
impl SearchSettingsApplier for DisabledApplier {
    fn apply(&self, _settings: &SearchSettings) -> HotkeyRegistration {
        HotkeyRegistration::Disabled
    }
}

/// Headless `hypersearch-*` window spec: the full-display transparent canvas.
///
/// The scene itself is selected by Rune's `--scene` flag from the app spec, so
/// this helper creates no overlay handle, worker or timer.
#[must_use]
pub(crate) fn headless_hypersearch_window(display: &Display) -> AnyWindowSpec {
    WindowSpec::new(
        "hypersearch",
        openotch_shell::search::hypersearch_app_spec(),
    )
    .configured_options(WindowOptions::overlay(display).into())
    .into()
}

/// Map catalog entries to search corpus apps without cloning icon buffers.
#[must_use]
pub(crate) fn search_apps(entries: &[CatalogEntry]) -> Vec<SearchApp> {
    entries
        .iter()
        .map(|entry| {
            let mut app =
                SearchApp::new(entry.id.clone(), entry.name.clone(), entry.launcher.clone());
            app.installed_at_unix_secs = entry.installed_at;
            app
        })
        .collect()
}

/// Map recent-file entries to the search corpus shape.
#[must_use]
pub(crate) fn search_recent_files(entries: &[RecentEntry]) -> Vec<RecentFile> {
    entries
        .iter()
        .map(|entry| RecentFile {
            name: entry.name.clone(),
            path: entry.path.to_string_lossy().into_owned(),
            used_unix_secs: entry.used_unix_secs,
        })
        .collect()
}

/// Map persisted pin strings to search corpus app ids.
#[must_use]
pub(crate) fn search_pinned(ids: &[String]) -> Vec<AppId> {
    ids.iter().cloned().map(AppId::new).collect()
}

/// Re-apply the search host channels to one existing bar state.
pub(crate) fn apply_bar_channels(
    state: &mut BarState,
    host: &SearchHost,
    workers: &crate::bar_workers::BarWorkers,
) {
    state.search_tx = workers.search_tx.clone();
    state.search_action_tx = workers.search_action_tx.clone();
    state.search_overlay_tx = workers.search_overlay_tx.clone();
    state.query_ids = workers.query_ids.clone();
    state.search_engine = host.search_engine.load();
    state.search_affordance = host.search_affordance.load();
    state.set_search_file_limit(host.search_file_limit.load(Ordering::Acquire));
    state.focus_tx = workers.focus_tx.clone();
    state.set_icon_book(Arc::clone(&host.icon_book));
}

/// Apply one search worker event to one bar state.
pub(crate) fn apply_search_event(state: &mut BarState, event: SearchEvent) -> bool {
    match event {
        SearchEvent::Snapshot(snapshot) => state.apply_search_snapshot(snapshot),
        SearchEvent::Notice(notice) => {
            if state.search.notice.as_deref() == Some(notice.as_str()) {
                return false;
            }
            state.search.notice = Some(notice);
            true
        }
        SearchEvent::IndexStatus(_) => false,
    }
}

/// Apply one action worker event to one bar state.
pub(crate) fn apply_action_event(state: &mut BarState, event: SearchActionEvent) -> bool {
    state.apply_search_action_event(event)
}

/// Spawn an event pump thread from a worker channel onto `on_event`.
///
/// Returns false when the thread cannot start. Fake-channel tests exercise the
/// pure apply functions and channel routing without starting production
/// services.
pub(crate) fn spawn_event_pump<E: Send + 'static>(
    name: &'static str,
    events: Receiver<E>,
    on_event: impl Fn(E) + Send + 'static,
) -> bool {
    let spawned = std::thread::Builder::new()
        .name(String::from(name))
        .spawn(move || {
            for event in events {
                on_event(event);
            }
        });
    if let Err(error) = spawned {
        eprintln!("openotch: {name} unavailable: {error}");
        return false;
    }
    true
}

/// One connected display the host can host a HyperSearch overlay on.
#[derive(Clone, Debug)]
struct HostedDisplay {
    target: OverlayTarget,
    #[cfg_attr(test, allow(dead_code))]
    display: Display,
}

/// What one bar open request needs from the live host.
#[derive(Clone, Debug, PartialEq, Eq)]
struct OpenPlan {
    owner: OverlayFocusId,
    event: HyperSearchEvent,
    create_overlay: bool,
    previous: Option<OverlayFocusId>,
}

/// The pure host state: connected displays, lazily created overlay owners and
/// the router. Syncing displays never creates an overlay; a slot is recorded
/// only when the live host creates its handle on first open.
struct LiveHostState {
    router: HyperSearchRouter,
    displays: Vec<HostedDisplay>,
    overlay_owners: Vec<OverlayFocusId>,
    #[cfg(not(test))]
    handles: Vec<(OverlayFocusId, OverlayHandle<HyperSearchSurface>)>,
}

impl LiveHostState {
    fn new(settings: SearchSettings) -> Self {
        Self {
            router: HyperSearchRouter::new(settings),
            displays: Vec::new(),
            overlay_owners: Vec::new(),
            #[cfg(not(test))]
            handles: Vec::new(),
        }
    }

    fn targets(&self) -> Vec<OverlayTarget> {
        self.displays
            .iter()
            .map(|hosted| hosted.target.clone())
            .collect()
    }

    #[cfg(not(test))]
    fn display_for(&self, owner: OverlayFocusId) -> Option<Display> {
        self.displays
            .iter()
            .find(|hosted| hosted.target.owner == owner)
            .map(|hosted| hosted.display.clone())
    }

    #[cfg(not(test))]
    fn has_display(&self, owner: OverlayFocusId) -> bool {
        self.displays
            .iter()
            .any(|hosted| hosted.target.owner == owner)
    }

    fn has_overlay(&self, owner: OverlayFocusId) -> bool {
        self.overlay_owners.contains(&owner)
    }

    /// Record an overlay owner after its handle was created.
    fn mark_overlay_created(&mut self, owner: OverlayFocusId) {
        if !self.overlay_owners.contains(&owner) {
            self.overlay_owners.push(owner);
        }
    }

    #[cfg(not(test))]
    fn handle_for(&self, owner: OverlayFocusId) -> Option<OverlayHandle<HyperSearchSurface>> {
        self.handles
            .iter()
            .find(|(candidate, _)| *candidate == owner)
            .map(|(_, handle)| handle.clone())
    }

    #[cfg(not(test))]
    fn handles(&self) -> Vec<OverlayHandle<HyperSearchSurface>> {
        self.handles
            .iter()
            .map(|(_, handle)| handle.clone())
            .collect()
    }

    #[cfg(not(test))]
    fn take_handle(&mut self, owner: OverlayFocusId) -> Option<OverlayHandle<HyperSearchSurface>> {
        let index = self
            .handles
            .iter()
            .position(|(candidate, _)| *candidate == owner)?;
        Some(self.handles.remove(index).1)
    }

    /// Reconcile connected displays without creating any overlay.
    ///
    /// Existing overlay slots stay for displays that remain; removed owners
    /// are returned so the live host can close their handles and forget focus.
    fn reconcile_displays(&mut self, displays: &[Display]) -> Vec<OverlayFocusId> {
        let next: Vec<HostedDisplay> = displays
            .iter()
            .map(|display| HostedDisplay {
                target: target_for_display(display),
                display: display.clone(),
            })
            .collect();
        let removed: Vec<OverlayFocusId> = self
            .overlay_owners
            .iter()
            .copied()
            .filter(|owner| !next.iter().any(|hosted| hosted.target.owner == *owner))
            .collect();
        self.overlay_owners.retain(|owner| !removed.contains(owner));
        self.displays = next;
        for owner in &removed {
            if self.router.active == Some(*owner) {
                self.router.active = None;
            }
        }
        removed
    }

    /// Plan one bar open: the target owner, event, previous active owner and
    /// whether the overlay handle must be created first.
    ///
    /// `Err` carries an honest reason when no connected display can host it.
    fn plan_bar_open(&mut self, display: &str, seed: String) -> Result<OpenPlan, &'static str> {
        let targets = self.targets();
        let previous = self.router.active;
        let Some((owner, event)) = self.router.bar_open(&targets, display, seed) else {
            return Err("no display is available to host HyperSearch");
        };
        Ok(OpenPlan {
            owner,
            event,
            create_overlay: !self.has_overlay(owner),
            previous,
        })
    }
}

/// The live availability observer notified by the overlay callback.
#[cfg(not(test))]
type AvailabilityObserver = Arc<dyn Fn(OverlayFocusId) + Send + Sync>;

/// Set once by the live search host; the overlay callback is a plain fn pointer.
#[cfg(not(test))]
static AVAILABILITY_OBSERVER: OnceLock<AvailabilityObserver> = OnceLock::new();

/// Rune availability callback for one HyperSearch overlay.
#[cfg(not(test))]
fn hypersearch_availability(
    state: &mut HyperSearchSurface,
    availability: Availability,
    _tx: &mut Tx,
) {
    if availability == Availability::Unavailable
        && let Some(observer) = AVAILABILITY_OBSERVER.get()
    {
        observer(state.overlay_id);
    }
}

/// The live HyperSearch host: display overlays, channels and shared state.
#[cfg(not(test))]
struct LiveSearch {
    app: AppHandle<NotchState>,
    shared: Arc<Mutex<LiveHostState>>,
    pins: Arc<Mutex<Vec<String>>>,
    start_pins: Arc<Mutex<Vec<String>>>,
    focus_tx: Option<Sender<FocusCommand>>,
    channels: HyperSearchChannels,
    pins_sender: PinSenderFactory,
    start_pins_sender: PinSenderFactory,
    surfaces: Arc<Mutex<Vec<SurfaceEntry>>>,
    catalog_refresh: CatalogRefresh,
    appearance: SearchAppearance,
    quick_commands: Arc<AtomicBool>,
    exclude_from_capture: bool,
}

/// Whether the shortcut should be registered for these settings.
fn hotkey_enabled(settings: &SearchSettings) -> bool {
    settings.hypersearch_enabled && settings.global_shortcut_enabled
}

/// Build the `Set` command for the HyperSearch chord from settings.
fn hotkey_set_command(
    settings: &SearchSettings,
    reply: Sender<Result<(), HotkeyError>>,
) -> HotkeyCommand {
    HotkeyCommand::Set {
        chord: HotkeyChord::alt_space(),
        enabled: hotkey_enabled(settings),
        reply,
    }
}

/// Send one Set request and wait briefly for the worker's typed reply.
#[cfg(not(test))]
fn request_hotkey(
    tx: Option<&Sender<HotkeyCommand>>,
    settings: &SearchSettings,
) -> HotkeyRegistration {
    let enabled = hotkey_enabled(settings);
    let Some(tx) = tx else {
        return if enabled {
            HotkeyRegistration::Unavailable(String::from("the hotkey worker is unavailable"))
        } else {
            HotkeyRegistration::Disabled
        };
    };
    let (reply_tx, reply_rx) = mpsc::channel();
    if tx.send(hotkey_set_command(settings, reply_tx)).is_err() {
        return if enabled {
            HotkeyRegistration::Unavailable(String::from("the hotkey worker has stopped"))
        } else {
            HotkeyRegistration::Disabled
        };
    }
    if !enabled {
        // Unregister is best effort: a stopped worker leaves the shortcut off.
        let _ = reply_rx.recv_timeout(Duration::from_millis(500));
        return HotkeyRegistration::Disabled;
    }
    match reply_rx.recv_timeout(Duration::from_millis(500)) {
        Ok(result) => HotkeyRegistration::from_result(result),
        Err(_) => HotkeyRegistration::Unavailable(String::from("the hotkey worker did not answer")),
    }
}

fn overlay_key(display: &Display) -> String {
    match display
        .name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
    {
        Some(name) => name.to_ascii_lowercase(),
        None => format!("{}:{}", display.position.0, display.position.1),
    }
}

/// A stable per-display HyperSearch focus owner id, distinct from bar ids.
fn hyper_overlay_owner(key: &str) -> OverlayFocusId {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in b"HyperSearch|".iter().chain(key.as_bytes()) {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    OverlayFocusId(hash | (1 << 63))
}

fn target_for_display(display: &Display) -> OverlayTarget {
    let key = overlay_key(display);
    let name = match display
        .name
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
    {
        Some(name) => name.to_ascii_lowercase(),
        None => key.clone(),
    };
    OverlayTarget {
        name,
        owner: hyper_overlay_owner(&key),
        bounds: (
            display.position.0,
            display.position.1,
            display.size.0,
            display.size.1,
        ),
        primary: display.primary,
    }
}

#[cfg(not(test))]
fn display_target(display: &Display) -> DisplayTarget {
    if let Some(id) = display.id.clone() {
        DisplayTarget::Id(id)
    } else if let Some(native) = display.native_id() {
        DisplayTarget::Native(native)
    } else {
        DisplayTarget::Primary
    }
}

#[cfg(not(test))]
fn overlay_size(display: &Display) -> (f32, f32) {
    let scale = if display.scale.is_finite() && display.scale > 0.0 {
        display.scale as f32
    } else {
        1.0
    };
    (display.size.0 as f32 / scale, display.size.1 as f32 / scale)
}

#[cfg(not(test))]
fn update_overlay_event(
    shared: &Arc<Mutex<LiveHostState>>,
    owner: OverlayFocusId,
    event: HyperSearchEvent,
) {
    let handle = lock(shared).handle_for(owner);
    let Some(handle) = handle else {
        return;
    };
    handle.update(move |surface, tx| {
        let _ = surface.apply_event(event, tx);
    });
}

#[cfg(not(test))]
fn update_overlay_notice(shared: &Arc<Mutex<LiveHostState>>, owner: OverlayFocusId, notice: &str) {
    let handle = lock(shared).handle_for(owner);
    let Some(handle) = handle else {
        return;
    };
    let notice = notice.to_owned();
    handle.update(move |surface, _tx| {
        let _ = surface.open_failed(&notice);
    });
}

/// Put one honest search notice on every open bar surface.
pub(crate) fn fanout_bar_notice(surfaces: &Arc<Mutex<Vec<SurfaceEntry>>>, notice: &str) {
    for entry in lock(surfaces).iter() {
        let notice = notice.to_owned();
        entry.update_state(Box::new(move |state: &mut BarState| {
            state.report_search_overlay_failure(notice);
        }));
    }
}

/// The bar-facing wording for an unavailable or failed HyperSearch overlay.
fn hyper_unavailable_notice(reason: &str) -> String {
    format!("HyperSearch is unavailable: {reason}")
}

#[cfg(not(test))]
impl LiveSearch {
    /// Create one display's overlay handle on first open.
    fn create_overlay(
        &self,
        owner: OverlayFocusId,
        display: &Display,
    ) -> OverlayHandle<HyperSearchSurface> {
        let size = overlay_size(display);
        let display_target = display_target(display);
        let appearance = self.appearance.clone();
        let quick_commands = Arc::clone(&self.quick_commands);
        let exclude_from_capture = self.exclude_from_capture;
        let mut channels = self.channels.clone();
        // Resolve the pin senders only when the first overlay is created, so
        // an off bar with HyperSearch unused spawns no pin threads.
        channels.pins_tx = Some((self.pins_sender)());
        channels.start_pins_tx = Some((self.start_pins_sender)());
        self.app.overlay(move || {
            // Read at creation so a hot-plugged display follows the latest
            // resolved bar theme and accent, not the launch values.
            let (theme, accent) = appearance.load();
            let mut state = HyperSearchSurface::fixture(HyperSearchState::closed(), theme, accent);
            state.overlay_id = owner;
            state.channels = channels;
            state.quick_commands = Arc::clone(&quick_commands);
            let options = OverlayOptions {
                placement: Some(OverlayPlacement::FullScreen),
                display: display_target,
                input: OverlayInput::Regions,
                keys: KeyPolicy::OnDemand,
                exclude_from_capture,
                ..OverlayOptions::default()
            };
            let configured = OverlaySpec::new("HyperSearch", size, hypersearch_view)
                .options(options)
                .on_focus(hypersearch_focus)
                .on_availability(hypersearch_availability)
                .release_gpu_when_hidden()
                .poll(hypersearch_poll);
            (configured, state)
        })
    }

    /// Return a display's overlay handle, creating it on first open and
    /// reusing it for later opens.
    fn ensure_overlay(&self, owner: OverlayFocusId) -> Option<OverlayHandle<HyperSearchSurface>> {
        let display = {
            let state = lock(&self.shared);
            if let Some(handle) = state.handle_for(owner) {
                return Some(handle);
            }
            state.display_for(owner)?
        };
        let handle = self.create_overlay(owner, &display);
        let mut state = lock(&self.shared);
        if let Some(existing) = state.handle_for(owner) {
            handle.close();
            return Some(existing);
        }
        if !state.has_display(owner) {
            handle.close();
            return None;
        }
        state.mark_overlay_created(owner);
        state.handles.push((owner, handle.clone()));
        Some(handle)
    }

    fn sync_displays(self: &Arc<Self>, displays: &[Display]) {
        let removed = {
            let mut state = lock(&self.shared);
            state.reconcile_displays(displays)
        };
        for owner in removed {
            let handle = lock(&self.shared).take_handle(owner);
            if let Some(handle) = handle {
                // A removed display closes its overlay and reports focus loss.
                handle.update(|surface, tx| {
                    let _ = surface.apply_event(HyperSearchEvent::FocusLost, tx);
                });
                handle.close();
            }
            if let Some(tx) = &self.focus_tx {
                let _ = tx.send(FocusCommand::Forget { owner });
            }
        }
    }

    fn handle_for(&self, owner: OverlayFocusId) -> Option<OverlayHandle<HyperSearchSurface>> {
        lock(&self.shared).handle_for(owner)
    }

    fn overlay_handles(&self) -> Vec<OverlayHandle<HyperSearchSurface>> {
        lock(&self.shared).handles()
    }

    /// Log one failure and surface it as a notice on the bar.
    fn notify_bars(&self, notice: &str) {
        eprintln!("openotch: {notice}");
        fanout_bar_notice(&self.surfaces, notice);
    }

    /// Surface an overlay failure as a bar notice and an in-overlay notice.
    fn notify_overlay_failure(&self, owner: OverlayFocusId, require_failure: bool) {
        let failure = self.handle_for(owner).and_then(|handle| handle.failure());
        let reason = match failure {
            Some(reason) => reason,
            None if require_failure => return,
            None => String::from("the overlay window could not be shown"),
        };
        let notice = hyper_unavailable_notice(&reason);
        self.notify_bars(&notice);
        update_overlay_notice(&self.shared, owner, &notice);
    }

    /// Push a resolved theme and accent into every open overlay.
    ///
    /// Handles queue the update on the UI thread without blocking; each
    /// overlay repaints with the new tokens while keeping its open search.
    fn apply_appearance(&self, theme: Theme, accent: Color) {
        for handle in self.overlay_handles() {
            handle.update(move |surface, _tx| {
                // The handle update already marks the overlay dirty; the
                // changed flag is not needed here.
                let _ = surface.set_appearance(theme, accent);
            });
        }
    }

    fn send_event(&self, owner: OverlayFocusId, event: HyperSearchEvent) {
        let Some(handle) = self.ensure_overlay(owner) else {
            self.notify_bars(&hyper_unavailable_notice("no display is available"));
            return;
        };
        let pinned: Vec<AppId> = lock(&self.pins).iter().cloned().map(AppId::new).collect();
        let start_pinned: Vec<AppId> = lock(&self.start_pins)
            .iter()
            .cloned()
            .map(AppId::new)
            .collect();
        handle.update(move |surface, tx| {
            let _ = surface.apply_event(event, tx);
            let _ = surface.apply_event(HyperSearchEvent::SetPinned(pinned), tx);
            let _ = surface.apply_event(HyperSearchEvent::SetStartPinned(start_pinned), tx);
        });
        // Every open event is applied even when the overlay already exists and
        // may be in its Opening state; the shell state machine re-emits show
        // and key requests for that re-entry.
        self.notify_overlay_failure(owner, true);
    }

    fn open_from_bar(&self, display: &str, seed: String) {
        let plan = {
            let mut state = lock(&self.shared);
            state.plan_bar_open(display, seed)
        };
        let plan = match plan {
            Ok(plan) => plan,
            Err(reason) => {
                self.notify_bars(&hyper_unavailable_notice(reason));
                return;
            }
        };
        if let Some(previous) = plan.previous
            && previous != plan.owner
        {
            update_overlay_event(&self.shared, previous, HyperSearchEvent::FocusLost);
        }
        // Create the overlay handle on demand; send_event also ensures it, so
        // an already Open or Opening overlay is reused and updated in place.
        if plan.create_overlay && self.ensure_overlay(plan.owner).is_none() {
            self.notify_bars(&hyper_unavailable_notice("no display is available"));
            return;
        }
        self.send_event(plan.owner, plan.event);
    }

    fn hotkey_pressed(&self) {
        let foreground = openotch_platform::focus::foreground_window_bounds();
        let pointer = openotch_platform::focus::pointer_position();
        let dispatch = {
            let mut state = lock(&self.shared);
            let targets = state.targets();
            state.router.hotkey(&targets, foreground, pointer)
        };
        if let Some((owner, event)) = dispatch {
            self.send_event(owner, event);
        }
    }

    fn handle_signal(&self, signal: HyperSearchHostSignal) {
        match signal {
            HyperSearchHostSignal::Show { owner, keyboard: _ } => {
                if let Some(handle) = self.ensure_overlay(owner) {
                    handle.show();
                    self.notify_overlay_failure(owner, true);
                } else {
                    self.notify_bars(&hyper_unavailable_notice("no display is available"));
                }
                // Refresh bookmarks on each open; the worker rate-limits reads
                // to once per five seconds.
                if let Some(tx) = &self.channels.search_tx {
                    let _ = tx.send(SearchCommand::RefreshAux);
                }
            }
            HyperSearchHostSignal::RequestKeys { owner } => {
                if let Some(handle) = self.handle_for(owner) {
                    handle.request_keys();
                    self.notify_overlay_failure(owner, true);
                }
            }
            HyperSearchHostSignal::Hide { owner } => {
                if let Some(handle) = self.handle_for(owner) {
                    handle.hide();
                }
                lock(&self.shared).router.hidden(owner);
            }
            HyperSearchHostSignal::RefreshAfterUninstall => {
                // One read-only catalog refresh feeds the shared search corpus
                // with the post-removal app list; the overlay already asked
                // SearchService for its auxiliary refresh.
                let _ = self.catalog_refresh.refresh();
            }
        }
    }

    fn fanout_search_event(&self, event: &SearchEvent) {
        match event {
            SearchEvent::Snapshot(snapshot) => {
                for handle in self.overlay_handles() {
                    let snapshot = snapshot.clone();
                    handle.update(move |surface, tx| {
                        let _ = surface.apply_event(
                            HyperSearchEvent::Search(SearchUiEvent::Snapshot(snapshot)),
                            tx,
                        );
                    });
                }
            }
            SearchEvent::Notice(notice) => {
                for handle in self.overlay_handles() {
                    let notice = notice.clone();
                    handle.update(move |surface, _tx| {
                        let _ = surface.apply_service_notice(&notice);
                    });
                }
            }
            SearchEvent::IndexStatus(_) => {}
        }
    }

    fn fanout_action_event(&self, event: &SearchActionEvent) {
        let ui_event = openotch_shell::search::action_event(event.clone());
        for handle in self.overlay_handles() {
            let ui_event = ui_event.clone();
            handle.update(move |surface, tx| {
                let _ = surface.apply_event(HyperSearchEvent::Search(ui_event), tx);
            });
        }
    }
}

/// The live applier: pushes Search settings to the worker, shortcut and bars.
#[cfg(not(test))]
struct LiveSearchApplier {
    live: Arc<LiveSearch>,
    hotkey_tx: Option<Sender<HotkeyCommand>>,
    search_tx: Option<Sender<SearchCommand>>,
    uninstall_mode: UninstallModeCell,
    surfaces: Arc<Mutex<Vec<SurfaceEntry>>>,
    search_engine: Arc<AtomicSearchEngine>,
    search_file_limit: Arc<AtomicU8>,
    index: Arc<crate::file_index_host::IndexBridge>,
    status_hub: Arc<IndexStatusHub>,
}

#[cfg(not(test))]
impl SearchSettingsApplier for LiveSearchApplier {
    fn apply(&self, settings: &SearchSettings) -> HotkeyRegistration {
        let settings = settings.clone().normalize();
        let handles = {
            let mut state = lock(&self.live.shared);
            state.router.settings = settings.clone();
            state.handles()
        };
        if let Some(tx) = &self.search_tx {
            let _ = tx.send(SearchCommand::ApplySettings(settings.clone()));
        }
        self.index.apply(&settings);
        apply_search_settings_to_bars(
            &settings,
            &self.search_engine,
            &self.search_file_limit,
            Some(&self.uninstall_mode),
            &self.surfaces,
        );
        let hypersearch_enabled = settings.hypersearch_enabled;
        let file_limit = settings.file_limit;
        for handle in handles {
            handle.update(move |surface, tx| {
                if hypersearch_enabled {
                    let _ = surface.apply_event(HyperSearchEvent::SetFileLimit(file_limit), tx);
                } else {
                    let _ = surface.apply_event(HyperSearchEvent::FocusLost, tx);
                }
            });
        }
        let status = request_hotkey(self.hotkey_tx.as_ref(), &settings);
        lock(&self.live.shared).router.hotkey_status = status.clone();
        status
    }

    fn status(&self, _settings: &SearchSettings) -> HotkeyRegistration {
        lock(&self.live.shared).router.hotkey_status.clone()
    }

    fn list_drives(&self, reply: Sender<openotch_shell::settings_window::DriveListReply>) {
        let _ = openotch_platform::search::spawn_drive_list(
            Arc::new(openotch_platform::search::SystemDrives),
            reply,
        );
    }

    fn pick_folder(&self, reply: Sender<openotch_shell::settings_window::PickFolderReply>) {
        let _ = openotch_platform::search::spawn_picker(
            Arc::new(openotch_platform::search::NativeFolderPicker),
            reply,
        );
    }

    fn rebuild_index(&self, settings: &SearchSettings) {
        self.index.rebuild(settings);
    }

    fn index_status(&self) -> Option<IndexStatus> {
        self.status_hub.latest()
    }

    fn watch_index_status(&self, watching: bool) {
        self.status_hub.watch(watching);
    }

    fn refresh_index_status(&self) {
        self.index.refresh_status();
    }
}

/// Start the live search workers, shortcut, focus bridge and overlays.
///
/// Called once from `live_window`; tests compile this out so no worker,
/// hotkey registration or overlay is ever started from the test binary.
#[cfg(not(test))]
pub(crate) fn start_live(live: LiveSearchStart<'_>) -> SearchRuntime {
    let LiveSearchStart {
        app,
        displays,
        settings,
        icon_book,
        surfaces,
        pins,
        pin_tx,
        start_pins,
        start_pin_tx,
        clipboard_tx,
        theme,
        accent,
        open_settings,
        index_status_sink,
        quick_commands,
    } = live;
    let (search_tx, search_events) = match SearchService::start() {
        Ok((tx, rx)) => (Some(tx), Some(rx)),
        Err(error) => {
            eprintln!("openotch: bar search worker unavailable: {error}");
            (None, None)
        }
    };
    let feed = search_tx.as_ref().map_or_else(
        || SearchFeed::without_commands(Arc::clone(&icon_book)),
        |tx| SearchFeed::new(tx.clone(), Arc::clone(&icon_book)),
    );
    feed.send(SearchCommand::SetSettings(search_entries()));
    feed.send(SearchCommand::ApplySettings(
        settings.search.clone().normalize(),
    ));
    let pinned = lock(&pins).clone();
    feed_pins(&feed, &pinned);
    feed.send(SearchCommand::RefreshAux);

    let status_hub = IndexStatusHub::new(index_status_sink);
    let index_bridge =
        crate::file_index_host::IndexBridge::new(feed.clone(), Some(status_hub.status_sink()));
    index_bridge.apply(&settings.search);

    let (action_tx, action_events, uninstall_mode) = match SearchActionService::start_with_mode(
        Box::new(SystemActionBackend),
        settings.search.uninstall_mode,
    ) {
        Ok((tx, rx, mode)) => (Some(tx), Some(rx), mode),
        Err(error) => {
            eprintln!("openotch: bar search action worker unavailable: {error}");
            (
                None,
                None,
                UninstallModeCell::new(settings.search.uninstall_mode),
            )
        }
    };
    send_initial_uninstall_mode(Some(&uninstall_mode), &settings.search);

    let shared = Arc::new(Mutex::new(LiveHostState::new(settings.search.clone())));
    let (overlay_cmd_tx, overlay_cmd_rx) = mpsc::channel::<SearchOverlayCommand>();
    let (host_signal_tx, host_signal_rx) = mpsc::channel::<HyperSearchHostSignal>();
    let (shell_tx, shell_rx) = mpsc::channel::<openotch_shell::taskbar::ShellAction>();
    spawn_event_pump("openotch-hypersearch-shell", shell_rx, move |action| {
        if matches!(action, openotch_shell::taskbar::ShellAction::OpenSettings) {
            open_settings();
        }
    });

    // One FocusService worker serves the bar and every HyperSearch overlay.
    let focus_shared = Arc::clone(&shared);
    let focus_extra: Arc<dyn Fn(FocusEvent) + Send + Sync> = Arc::new(move |event| match event {
        FocusEvent::FocusLost { owner } => {
            update_overlay_event(&focus_shared, owner, HyperSearchEvent::FocusLost);
        }
        FocusEvent::Released { owner, restored } => {
            update_overlay_event(
                &focus_shared,
                owner,
                HyperSearchEvent::Released { restored },
            );
        }
        FocusEvent::Failed { owner, reason } => {
            update_overlay_notice(
                &focus_shared,
                owner,
                &format!("Focus unavailable: {reason}"),
            );
        }
        FocusEvent::ForegroundDisplayHint { .. } => {}
    });
    let focus_tx = crate::focus_bridge::start_live(Arc::clone(&surfaces), Some(focus_extra));

    let query_ids = QueryIds::new();
    let channels = HyperSearchChannels {
        search_tx: search_tx.clone(),
        search_action_tx: action_tx.clone(),
        clipboard_tx,
        // Pin senders are resolved per overlay on demand in create_overlay.
        pins_tx: None,
        start_pins_tx: None,
        shell_tx: Some(shell_tx),
        focus_tx: focus_tx.clone(),
        host_tx: Some(host_signal_tx),
        query_ids: Some(query_ids.clone()),
        icon_book: Some(Arc::clone(&icon_book)),
    };
    let catalog_refresh = CatalogRefresh::default();
    let appearance = SearchAppearance::new(theme, accent);
    let live_search = Arc::new(LiveSearch {
        app,
        shared: Arc::clone(&shared),
        pins: Arc::clone(&pins),
        start_pins: Arc::clone(&start_pins),
        focus_tx: focus_tx.clone(),
        channels,
        pins_sender: pin_tx,
        start_pins_sender: start_pin_tx,
        surfaces: Arc::clone(&surfaces),
        catalog_refresh: catalog_refresh.clone(),
        appearance: appearance.clone(),
        quick_commands: Arc::clone(&quick_commands),
        exclude_from_capture: settings.exclude_from_capture,
    });
    // The live host refreshes every open overlay whenever the settings window
    // pushes a new resolved theme or accent; nothing runs while it is unchanged.
    let appearance_live = Arc::clone(&live_search);
    appearance.set_observer(Arc::new(move |theme, accent| {
        appearance_live.apply_appearance(theme, accent);
    }));
    // Rune reports an overlay that fails to show through this callback; turn
    // it into a bar notice instead of leaving a silent dead state.
    let availability_live = Arc::clone(&live_search);
    let _ = AVAILABILITY_OBSERVER.set(Arc::new(move |owner: OverlayFocusId| {
        availability_live.notify_overlay_failure(owner, false);
    }));
    // Reconcile displays only; overlays are created on first open.
    live_search.sync_displays(displays);

    let signal_live = Arc::clone(&live_search);
    spawn_event_pump(
        "openotch-hypersearch-signals",
        host_signal_rx,
        move |signal| signal_live.handle_signal(signal),
    );
    let bar_live = Arc::clone(&live_search);
    spawn_event_pump(
        "openotch-hypersearch-commands",
        overlay_cmd_rx,
        move |command| match command {
            SearchOverlayCommand::Open { display, seed } => {
                bar_live.open_from_bar(&display, seed);
            }
        },
    );

    let (hotkey_tx, hotkey_events) = match HotkeyService::start() {
        Ok((tx, rx)) => (Some(tx), Some(rx)),
        Err(error) => {
            eprintln!("openotch: HyperSearch shortcut unavailable: {error}");
            (None, None)
        }
    };
    let hotkey_status = request_hotkey(hotkey_tx.as_ref(), &settings.search);
    if hotkey_status.is_failure() {
        eprintln!(
            "openotch: HyperSearch shortcut is {}; the bar search entry still opens HyperSearch",
            hotkey_status.label()
        );
    }
    lock(&shared).router.hotkey_status = hotkey_status.clone();
    if let Some(events) = hotkey_events {
        let hotkey_live = Arc::clone(&live_search);
        spawn_event_pump("openotch-hypersearch-hotkey", events, move |event| {
            if matches!(event, HotkeyEvent::Pressed { .. }) {
                hotkey_live.hotkey_pressed();
            }
        });
    }

    if let Some(events) = search_events {
        let search_sink = Arc::clone(&surfaces);
        let live_events = Arc::clone(&live_search);
        spawn_event_pump("openotch-bar-search-events", events, move |event| {
            live_events.fanout_search_event(&event);
            for entry in lock(&search_sink).iter() {
                let event = event.clone();
                entry.update_state(Box::new(move |state| {
                    apply_search_event(state, event);
                }));
            }
        });
    }
    if let Some(events) = action_events {
        let action_sink = Arc::clone(&surfaces);
        let live_actions = Arc::clone(&live_search);
        spawn_event_pump("openotch-bar-search-actions", events, move |event| {
            live_actions.fanout_action_event(&event);
            for entry in lock(&action_sink).iter() {
                let event = event.clone();
                entry.update_state(Box::new(move |state| {
                    apply_action_event(state, event);
                }));
            }
        });
    }

    let search_engine = Arc::new(AtomicSearchEngine::new(settings.search.bar_search_engine));
    let search_affordance = Arc::new(AtomicSearchAffordance::new(
        settings.taskbar_search_affordance,
    ));
    let search_file_limit = Arc::new(AtomicU8::new(settings.search.file_limit.clamp(
        openotch_platform::search::MIN_FILE_LIMIT,
        openotch_platform::search::MAX_FILE_LIMIT,
    )));
    let applier: Arc<dyn SearchSettingsApplier> = Arc::new(LiveSearchApplier {
        live: Arc::clone(&live_search),
        hotkey_tx: hotkey_tx.clone(),
        search_tx: search_tx.clone(),
        uninstall_mode: uninstall_mode.clone(),
        surfaces: Arc::clone(&surfaces),
        search_engine: Arc::clone(&search_engine),
        search_file_limit: Arc::clone(&search_file_limit),
        index: Arc::clone(&index_bridge),
        status_hub: Arc::clone(&status_hub),
    });
    let host = SearchHost {
        search_tx,
        action_tx,
        overlay_tx: Some(overlay_cmd_tx),
        query_ids: Some(query_ids),
        search_engine,
        search_affordance,
        search_file_limit,
        focus_tx,
        icon_book,
        catalog_refresh,
        appearance,
        quick_commands,
    };
    SearchRuntime {
        host,
        applier,
        live: Some(live_search),
    }
}

/// Test-only stub: live workers and overlays never start in the test binary.
#[cfg(test)]
pub(crate) fn start_live(live: LiveSearchStart<'_>) -> SearchRuntime {
    let LiveSearchStart {
        app,
        displays,
        settings,
        icon_book,
        surfaces,
        pins,
        pin_tx,
        start_pins,
        start_pin_tx,
        clipboard_tx,
        theme,
        accent,
        open_settings,
        index_status_sink,
        quick_commands,
    } = live;
    let _ = (
        app,
        displays,
        settings,
        icon_book,
        surfaces,
        pins,
        pin_tx,
        start_pins,
        start_pin_tx,
        clipboard_tx,
        theme,
        accent,
        open_settings,
        index_status_sink,
        quick_commands,
    );
    SearchRuntime::disabled()
}

/// Feed one catalog snapshot into the shared search corpus and icon book.
pub(crate) fn feed_catalog(feed: &SearchFeed, entries: &[CatalogEntry]) {
    feed.set_catalog_icons(entries);
    feed.send(SearchCommand::SetApps(search_apps(entries)));
}

/// Feed one recent-files snapshot into the shared search corpus.
pub(crate) fn feed_recent(feed: &SearchFeed, entries: &[RecentEntry]) {
    feed.send(SearchCommand::SetRecentFiles(search_recent_files(entries)));
}

/// Feed pinned app ids into the shared search corpus.
pub(crate) fn feed_pins(feed: &SearchFeed, ids: &[String]) {
    feed.send(SearchCommand::SetPinnedApps(search_pinned(ids)));
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use std::time::Duration;

    use openotch_platform::clipboard::ClipboardWrite;
    use openotch_platform::hotkey::fake::FakeHotkey;
    use openotch_platform::hotkey::{HotkeyEvent, HotkeyRegistration};
    use openotch_platform::recent::RecentEntry;
    use openotch_platform::search::{
        ActionResult, ActionTarget, FIXTURE_NOW_UNIX_SECS, QueryId, Revision, SearchAction,
        SearchActionCommand, SearchActionEvent, SearchActionKind, SearchCommand, SearchEvent,
        SearchScope, SearchSnapshot, fixture_snapshot,
    };
    use openotch_platform::taskbar::{AppId, CatalogEntry, CatalogLauncher};
    use openotch_shell::search::{SearchUiEvent, SearchUiState};
    use openotch_shell::taskbar::ShellAction;

    use super::*;

    fn ready_state(query: &str) -> BarState {
        let snapshot = fixture_snapshot(SearchScope::Start, query, FIXTURE_NOW_UNIX_SECS);
        BarState {
            search: SearchUiState::fixture(query, snapshot),
            ..BarState::default()
        }
    }

    fn fixture_snapshot_for(request: QueryId) -> SearchSnapshot {
        let mut snapshot = fixture_snapshot(SearchScope::Start, "a", FIXTURE_NOW_UNIX_SECS);
        snapshot.request = request;
        snapshot.revision = Revision(1);
        snapshot
    }

    #[test]
    fn search_host_quick_commands_gate_defaults_off_and_shares_one_atomic() {
        let host = SearchHost::default();
        assert!(
            !host.quick_commands.load(Ordering::Acquire),
            "search host gate defaults off"
        );
        host.quick_commands.store(true, Ordering::Release);
        assert!(host.quick_commands.load(Ordering::Acquire));
    }

    #[test]
    fn index_status_hub_delivers_only_while_watching() {
        let seen: Arc<Mutex<Vec<IndexStatus>>> = Arc::new(Mutex::new(Vec::new()));
        let seen_sink = Arc::clone(&seen);
        let sink: crate::file_index_host::IndexStatusSink = Arc::new(move |status: IndexStatus| {
            seen_sink
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push(status);
        });
        let hub = IndexStatusHub::new(Some(sink));
        let bridge_sink = hub.status_sink();
        let idle = IndexStatus {
            phase: openotch_platform::search::IndexPhase::Idle,
            entries: 3,
            ..IndexStatus::default()
        };
        assert!(!hub.watching(), "the page starts unmounted");
        bridge_sink(idle.clone());
        assert_eq!(
            hub.latest(),
            Some(idle.clone()),
            "the latest status is cached even while unmounted"
        );
        assert!(
            seen.lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .is_empty(),
            "no sink call while the page is closed"
        );

        hub.watch(true);
        assert!(hub.watching());
        let building = IndexStatus {
            phase: openotch_platform::search::IndexPhase::Building {
                entries: 5,
                truncated: false,
            },
            entries: 5,
            ..IndexStatus::default()
        };
        bridge_sink(building.clone());
        {
            let seen = seen.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            assert_eq!(seen.as_slice(), std::slice::from_ref(&building));
        }

        hub.watch(false);
        bridge_sink(IndexStatus::default());
        assert_eq!(
            seen.lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .len(),
            1,
            "leaving the page stops delivery"
        );
        assert_eq!(hub.latest(), Some(IndexStatus::default()));

        let no_settings = IndexStatusHub::new(None);
        no_settings.watch(true);
        no_settings.status_sink()(idle.clone());
        assert_eq!(no_settings.latest(), Some(idle));
    }

    #[test]
    fn fake_channels_forward_index_events_through_the_gated_hub() {
        use openotch_platform::search::{
            FileIndexEvent, FileIndexFeed, FileIndexSnapshot, SearchCommand, SearchFile,
        };

        let (search_tx, search_rx) = mpsc::channel();
        let feed = SearchFeed::new(search_tx, SharedAppIconBook::default());
        let seen: Arc<Mutex<Vec<IndexStatus>>> = Arc::new(Mutex::new(Vec::new()));
        let seen_sink = Arc::clone(&seen);
        let sink: crate::file_index_host::IndexStatusSink = Arc::new(move |status: IndexStatus| {
            seen_sink
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push(status);
        });
        let hub = IndexStatusHub::new(Some(sink));
        let latest = Mutex::new(IndexStatus::default());
        let status = IndexStatus {
            phase: openotch_platform::search::IndexPhase::Idle,
            entries: 2,
            ..IndexStatus::default()
        };
        // Status before the page mounts: cached, not delivered.
        crate::file_index_host::forward_index_event(
            &feed,
            &latest,
            Some(&hub.status_sink()),
            FileIndexEvent::Status(status.clone()),
        );
        assert_eq!(hub.latest(), Some(status.clone()));
        assert!(
            seen.lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .is_empty()
        );

        hub.watch(true);
        let building = IndexStatus {
            phase: openotch_platform::search::IndexPhase::Building {
                entries: 2,
                truncated: false,
            },
            entries: 2,
            ..IndexStatus::default()
        };
        // A new status while mounted is delivered once.
        crate::file_index_host::forward_index_event(
            &feed,
            &latest,
            Some(&hub.status_sink()),
            FileIndexEvent::Status(building.clone()),
        );
        {
            let seen = seen.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            assert_eq!(seen.as_slice(), std::slice::from_ref(&building));
        }
        // A snapshot with the same status coalesces the sink call but feeds
        // the fake search channel.
        let snapshot = Arc::new(FileIndexSnapshot {
            entries: Arc::from(vec![SearchFile::new(
                "Report.txt",
                r"C:\Openotch\Report.txt",
                false,
            )]),
            status: building.clone(),
            generation: 1,
        });
        crate::file_index_host::forward_index_event(
            &feed,
            &latest,
            Some(&hub.status_sink()),
            FileIndexEvent::Snapshot(snapshot),
        );
        match search_rx.try_recv() {
            Ok(SearchCommand::SetIndex(FileIndexFeed {
                entries,
                status: fed,
            })) => {
                assert_eq!(entries.len(), 1);
                assert_eq!(fed, building);
            }
            other => panic!("expected SetIndex feed, got {other:?}"),
        }
        let seen = seen.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        assert_eq!(seen.as_slice(), std::slice::from_ref(&building));
    }
    #[test]
    fn live_workers_and_overlays_are_disabled_in_the_test_binary() {
        let runtime = SearchRuntime::disabled();
        assert!(
            runtime.host.search_tx.is_none(),
            "no SearchService in tests"
        );
        assert!(
            runtime.host.action_tx.is_none(),
            "no SearchActionService in tests"
        );
        assert!(
            runtime.host.overlay_tx.is_none(),
            "no HyperSearch overlay host in tests"
        );
        assert!(runtime.host.focus_tx.is_none(), "no FocusService in tests");
        assert_eq!(
            runtime.host.search_file_limit.load(Ordering::Acquire),
            DEFAULT_FILE_LIMIT
        );
        assert_eq!(
            runtime.applier.apply(&SearchSettings::default()),
            HotkeyRegistration::Disabled
        );
        assert_eq!(
            runtime.applier.status(&SearchSettings::default()),
            HotkeyRegistration::Disabled
        );
    }

    #[test]
    fn catalog_recent_and_pin_mappings_feed_the_search_corpus() {
        let entry = CatalogEntry {
            id: AppId::new(r"c:\openotch\apps\auroranotes.exe"),
            name: String::from("Aurora Notes"),
            installed_at: 123,
            launcher: CatalogLauncher::Exe(std::path::PathBuf::from(
                r"C:\Openotch\Apps\AuroraNotes.exe",
            )),
            icon: None,
        };
        let apps = search_apps(&[entry]);
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].name, "Aurora Notes");
        assert_eq!(apps[0].installed_at_unix_secs, 123);
        assert!(apps[0].publisher.is_none());
        let recent = search_recent_files(&[RecentEntry {
            name: String::from("Project plan.docx"),
            path: std::path::PathBuf::from(r"C:\Openotch\Documents\Project plan.docx"),
            used_unix_secs: 99,
            icon: None,
        }]);
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].path, r"C:\Openotch\Documents\Project plan.docx");
        assert_eq!(
            search_pinned(&[String::from("a"), String::from("a"), String::from("b")]).len(),
            3
        );
    }

    #[test]
    fn feed_commands_go_only_to_the_injected_fake_channel() {
        let (tx, rx) = mpsc::channel();
        let feed = SearchFeed::new(tx, SharedAppIconBook::default());
        let entry = openotch_platform::taskbar::CatalogEntry {
            id: AppId::new(r"c:\openotch\apps\auroranotes.exe"),
            name: String::from("Aurora Notes"),
            installed_at: 7,
            launcher: CatalogLauncher::Exe(std::path::PathBuf::from(
                r"C:\Openotch\Apps\AuroraNotes.exe",
            )),
            icon: None,
        };
        feed_catalog(&feed, std::slice::from_ref(&entry));
        feed_recent(
            &feed,
            &[RecentEntry {
                name: String::from("Design notes.md"),
                path: std::path::PathBuf::from(r"C:\Openotch\Documents\Design notes.md"),
                used_unix_secs: 8,
                icon: None,
            }],
        );
        feed_pins(&feed, &[String::from("pinned-a")]);
        assert!(matches!(rx.try_recv(), Ok(SearchCommand::SetApps(apps)) if apps.len() == 1));
        assert!(matches!(
            rx.try_recv(),
            Ok(SearchCommand::SetRecentFiles(files)) if files.len() == 1
        ));
        assert!(matches!(
            rx.try_recv(),
            Ok(SearchCommand::SetPinnedApps(ids)) if ids.len() == 1
        ));
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn fake_snapshot_channel_applies_the_late_snapshot_guard() {
        let (search_tx, search_rx) = mpsc::channel();
        let mut state = BarState {
            search_tx: Some(search_tx),
            ..BarState::default()
        };
        assert!(state.apply_search_event(SearchUiEvent::EditQuery(String::from("a"))));
        let query = match search_rx.try_recv() {
            Ok(SearchCommand::Query(query)) => query,
            other => panic!("expected query, got {other:?}"),
        };
        assert_eq!(query.scope, SearchScope::Start);
        let snapshot = fixture_snapshot_for(query.request);
        assert!(apply_search_event(
            &mut state,
            SearchEvent::Snapshot(snapshot.clone())
        ));
        assert_eq!(state.search.selected_index(), Some(0));

        let stale = SearchSnapshot {
            request: QueryId(0),
            revision: Revision(9),
            ..snapshot.clone()
        };
        assert!(!apply_search_event(
            &mut state,
            SearchEvent::Snapshot(stale)
        ));

        let same_revision = snapshot.clone();
        assert!(!apply_search_event(
            &mut state,
            SearchEvent::Snapshot(same_revision)
        ));

        let newer = SearchSnapshot {
            revision: Revision(2),
            ..snapshot
        };
        assert!(apply_search_event(&mut state, SearchEvent::Snapshot(newer)));
        assert_eq!(state.search.last_revision, Revision(2));
    }

    #[test]
    fn fake_action_channel_receives_execute_and_never_launches() {
        let mut state = ready_state("aurora");
        let (action_tx, action_rx) = mpsc::sync_channel(2);
        state.search_action_tx = Some(action_tx);
        assert!(state.apply_search_event(SearchUiEvent::Activate));
        let request = match action_rx.try_recv() {
            Ok(SearchActionCommand::Execute(request)) => request,
            other => panic!("expected Execute, got {other:?}"),
        };
        assert_eq!(request.action, SearchAction::Open);
        assert!(
            request.id.0 > 0,
            "action ids are process-global and monotonic"
        );
        assert!(!state.flyout.is_open());
        let event = SearchActionEvent::Finished {
            id: request.id,
            action: SearchAction::Open,
            result: ActionResult::Done,
        };
        assert!(apply_action_event(&mut state, event));
        assert!(state.search.pending_action.is_none());
        assert!(action_rx.try_recv().is_err());
    }

    #[test]
    fn fake_clipboard_pins_and_settings_channels_route_without_workers() {
        let mut state = ready_state("plan");
        let (clip_tx, clip_rx) = mpsc::channel();
        state.clipboard_tx = Some(clip_tx);
        assert!(state.apply_search_event(SearchUiEvent::SelectAction(SearchActionKind::CopyPath)));
        match clip_rx.try_recv() {
            Ok(ClipboardWrite::Text(path)) => {
                assert!(path.ends_with("Project plan.docx"), "{path}");
            }
            other => panic!("expected clipboard text, got {other:?}"),
        }
        assert_eq!(state.search.notice.as_deref(), Some("Path copied"));

        let mut pinned = ready_state("aurora");
        let (pins_tx, pins_rx) = mpsc::channel();
        let (search_tx, search_rx) = mpsc::channel();
        pinned.pins_tx = Some(pins_tx);
        pinned.search_tx = Some(search_tx);
        assert!(
            pinned.apply_search_event(SearchUiEvent::SelectAction(SearchActionKind::PinToDock))
        );
        assert!(
            pins_rx.try_recv().is_ok(),
            "pin list reaches the existing relay"
        );
        assert!(
            matches!(search_rx.try_recv(), Ok(SearchCommand::SetPinnedApps(_))),
            "pins update the search corpus"
        );
        assert!(
            pinned
                .search
                .pinned
                .iter()
                .any(|id| id.as_str().ends_with("auroranotes.exe"))
        );

        let mut started = ready_state("aurora");
        let (start_tx, start_rx) = mpsc::channel();
        started.start_pins_tx = Some(start_tx);
        assert!(
            started.apply_search_event(SearchUiEvent::SelectAction(SearchActionKind::PinToStart))
        );
        let ids = start_rx
            .try_recv()
            .expect("Start pin list reaches the Start relay");
        assert!(
            ids.iter().any(|id| id.ends_with("auroranotes.exe")),
            "{ids:?}"
        );
        assert!(
            started
                .search
                .start_pinned
                .iter()
                .any(|id| id.as_str().ends_with("auroranotes.exe")),
            "the search state mirrors the persisted Start pins"
        );
        assert!(
            pinned
                .search
                .pinned
                .iter()
                .any(|id| id.as_str().ends_with("auroranotes.exe"))
                && !pinned
                    .search
                    .start_pinned
                    .iter()
                    .any(|id| id.as_str().ends_with("auroranotes.exe")),
            "dock and Start pins stay separate lists"
        );
        assert!(
            started.apply_search_event(SearchUiEvent::SelectAction(SearchActionKind::PinToStart))
        );
        assert_eq!(
            start_rx.try_recv(),
            Ok(Vec::<String>::new()),
            "pressing Pin to Start again unpins it from the delivered list"
        );
        assert!(started.search.start_pinned.is_empty());
        drop(start_rx);
        assert!(
            started.apply_search_event(SearchUiEvent::SelectAction(SearchActionKind::PinToStart))
        );
        assert_eq!(
            started.search.notice.as_deref(),
            Some("Start pins could not be saved"),
            "a stopped Start pin worker reports an honest notice"
        );

        let mut missing = ready_state("aurora");
        assert!(
            missing.apply_search_event(SearchUiEvent::SelectAction(SearchActionKind::PinToStart))
        );
        assert_eq!(
            missing.search.notice.as_deref(),
            Some("Start pins cannot be saved in this run"),
            "a missing Start pin relay reports an honest notice"
        );

        let mut settings = ready_state("hyper");
        let (shell_tx, shell_rx) = mpsc::channel();
        settings.shell_tx = Some(shell_tx);
        assert!(settings.apply_search_event(SearchUiEvent::Activate));
        assert_eq!(shell_rx.try_recv(), Ok(ShellAction::OpenSettings));
    }

    #[test]
    fn fake_event_pump_delivers_events_without_spawning_search_workers() {
        let (events_tx, events_rx) = mpsc::channel::<SearchEvent>();
        let (done_tx, done_rx) = mpsc::channel();
        assert!(spawn_event_pump(
            "openotch-test-search-pump",
            events_rx,
            move |event| {
                let _ = done_tx.send(event);
            }
        ));
        let snapshot = fixture_snapshot_for(QueryId(1));
        events_tx
            .send(SearchEvent::Snapshot(snapshot.clone()))
            .expect("event queued");
        let delivered = done_rx
            .recv_timeout(std::time::Duration::from_secs(2))
            .expect("pump delivered the fake snapshot");
        assert_eq!(delivered, SearchEvent::Snapshot(snapshot));
        drop(events_tx);
        assert!(
            done_rx
                .recv_timeout(std::time::Duration::from_secs(2))
                .is_err(),
            "pump ends when the fake channel closes"
        );
    }

    fn targets() -> Vec<OverlayTarget> {
        vec![
            OverlayTarget {
                name: String::from(r"\\.\display1"),
                owner: OverlayFocusId(1),
                bounds: (0, 0, 1920, 1080),
                primary: true,
            },
            OverlayTarget {
                name: String::from(r"\\.\display2"),
                owner: OverlayFocusId(2),
                bounds: (1920, 0, 1280, 1024),
                primary: false,
            },
        ]
    }

    fn fake_send(
        fake: &mut FakeHotkey,
        tx: &Sender<HotkeyCommand>,
        settings: &SearchSettings,
    ) -> Result<(), HotkeyError> {
        let (reply_tx, reply_rx) = mpsc::channel();
        tx.send(hotkey_set_command(settings, reply_tx))
            .expect("fake hotkey accepts Set");
        fake.pump();
        reply_rx
            .recv_timeout(Duration::from_secs(1))
            .expect("fake hotkey replies")
    }

    #[test]
    fn display_selection_prefers_foreground_then_pointer_then_primary() {
        let targets = targets();
        let secondary =
            pick_overlay_display(&targets, Some((2000, 100, 2600, 700)), Some((10, 10)))
                .expect("a display is chosen");
        assert_eq!(secondary.owner, OverlayFocusId(2));
        // A window spanning both displays chooses the larger overlap.
        let spanning = pick_overlay_display(&targets, Some((1500, 0, 2000, 800)), None)
            .expect("overlap selects a display");
        assert_eq!(spanning.owner, OverlayFocusId(1));
        let pointer =
            pick_overlay_display(&targets, None, Some((2000, 100))).expect("pointer display");
        assert_eq!(pointer.owner, OverlayFocusId(2));
        let fallback =
            pick_overlay_display(&targets, None, Some((-50, -50))).expect("primary fallback");
        assert_eq!(fallback.owner, OverlayFocusId(1));
        let empty: Vec<OverlayTarget> = Vec::new();
        assert!(pick_overlay_display(&empty, None, None).is_none());
    }

    #[test]
    fn registered_hotkey_opens_the_foreground_display_and_toggles_closed() {
        let targets = targets();
        let mut router = HyperSearchRouter::new(SearchSettings::default());
        assert!(
            router.hotkey(&targets, None, None).is_none(),
            "unregistered"
        );

        router.hotkey_status = HotkeyRegistration::Registered;
        let (owner, event) = router
            .hotkey(&targets, Some((2000, 100, 2600, 700)), Some((10, 10)))
            .expect("registered hotkey opens");
        assert_eq!(owner, OverlayFocusId(2));
        assert_eq!(event, HyperSearchEvent::HotkeyPressed { file_limit: 7 });
        assert_eq!(router.active, Some(OverlayFocusId(2)));
        let (again_owner, again) = router
            .hotkey(&targets, Some((10, 10, 100, 100)), None)
            .expect("second press toggles the open overlay");
        assert_eq!(again_owner, OverlayFocusId(2));
        assert_eq!(again, HyperSearchEvent::HotkeyPressed { file_limit: 7 });
        router.hidden(owner);
        assert_eq!(router.active, None);
    }

    #[test]
    fn conflict_and_disabled_settings_never_open_from_the_hotkey() {
        let targets = targets();
        let mut settings = SearchSettings {
            file_limit: 3,
            ..SearchSettings::default()
        };
        let mut router = HyperSearchRouter::new(settings.clone());
        router.hotkey_status = HotkeyRegistration::Conflict;
        assert!(
            router.hotkey(&targets, None, None).is_none(),
            "a conflict never opens the overlay from the hotkey"
        );
        // The bar entry still opens the overlay and overrides active tracking.
        let (owner, event) = router
            .bar_open(&targets, r"\\.\DISPLAY2", String::from("note"))
            .expect("bar entry works despite conflict");
        assert_eq!(owner, OverlayFocusId(2));
        assert_eq!(
            event,
            HyperSearchEvent::OpenFromBar {
                seed: String::from("note"),
                file_limit: 3,
            }
        );
        assert_eq!(router.active, Some(owner));

        router.hotkey_status = HotkeyRegistration::Registered;
        settings.hypersearch_enabled = false;
        router.settings = settings.clone();
        assert!(router.hotkey(&targets, None, None).is_none());
        settings.hypersearch_enabled = true;
        settings.global_shortcut_enabled = false;
        router.settings = settings;
        assert!(router.hotkey(&targets, None, None).is_none());
    }

    #[test]
    fn bar_open_falls_back_to_primary_for_unknown_or_empty_display() {
        let targets = targets();
        let mut router = HyperSearchRouter::new(SearchSettings::default());
        let (owner, event) = router
            .bar_open(&targets, "", String::new())
            .expect("primary fallback");
        assert_eq!(owner, OverlayFocusId(1));
        assert_eq!(
            event,
            HyperSearchEvent::OpenFromBar {
                seed: String::new(),
                file_limit: 7,
            }
        );
        let empty: Vec<OverlayTarget> = Vec::new();
        assert!(router.bar_open(&empty, "", String::new()).is_none());
    }

    #[test]
    fn fake_hotkey_register_conflict_disable_re_enable_and_retry() {
        let mut fake = FakeHotkey::new();
        let tx = fake.sender();
        let mut settings = SearchSettings::default();
        let mut router = HyperSearchRouter::new(settings.clone());
        let targets = targets();

        // Registered opens the overlay on a press event.
        assert_eq!(fake_send(&mut fake, &tx, &settings), Ok(()));
        router.hotkey_status = HotkeyRegistration::Registered;
        assert!(router.hotkey(&targets, None, None).is_some());

        // A conflict reply is surfaced and blocks hotkey opens; bar still opens.
        fake.set_reply(Err(HotkeyError::Conflict));
        let reply = fake_send(&mut fake, &tx, &settings);
        router.hotkey_status = HotkeyRegistration::from_result(reply);
        assert_eq!(router.hotkey_status, HotkeyRegistration::Conflict);
        assert!(router.hotkey(&targets, None, None).is_none());
        assert!(router.bar_open(&targets, "", String::new()).is_some());

        // Disabling unregisters; re-enabling retries and registers again.
        settings.global_shortcut_enabled = false;
        fake.set_reply(Ok(()));
        assert_eq!(fake_send(&mut fake, &tx, &settings), Ok(()));
        settings.global_shortcut_enabled = true;
        assert_eq!(fake_send(&mut fake, &tx, &settings), Ok(()));
        router.hotkey_status =
            HotkeyRegistration::from_result(fake_send(&mut fake, &tx, &settings));
        assert_eq!(router.hotkey_status, HotkeyRegistration::Registered);
        assert!(router.hotkey(&targets, None, None).is_some());

        settings.hypersearch_enabled = false;
        assert_eq!(fake_send(&mut fake, &tx, &settings), Ok(()));
        assert_eq!(
            fake.recorded(),
            &[
                (HotkeyChord::alt_space(), true),
                (HotkeyChord::alt_space(), true),
                (HotkeyChord::alt_space(), false),
                (HotkeyChord::alt_space(), true),
                (HotkeyChord::alt_space(), true),
                (HotkeyChord::alt_space(), false),
            ]
        );
    }

    #[test]
    fn fake_hotkey_press_event_reaches_the_router_without_register_hotkey() {
        let mut fake = FakeHotkey::new();
        let events = fake.take_events().expect("events receiver");
        let (seen_tx, seen_rx) = mpsc::channel();
        assert!(spawn_event_pump(
            "openotch-test-hyper-hotkey",
            events,
            move |event| {
                let _ = seen_tx.send(event);
            }
        ));
        assert!(fake.inject(HotkeyEvent::Pressed {
            chord: HotkeyChord::alt_space(),
        }));
        let event = seen_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("hotkey event delivered");
        assert_eq!(
            event,
            HotkeyEvent::Pressed {
                chord: HotkeyChord::alt_space(),
            }
        );
        let mut router = HyperSearchRouter::new(SearchSettings::default());
        router.hotkey_status = HotkeyRegistration::Registered;
        assert!(router.hotkey(&targets(), None, None).is_some());
    }

    #[test]
    fn settings_applier_mapping_is_honest_without_a_live_host() {
        let mut settings = SearchSettings {
            bar_search_opens_hypersearch: false,
            hypersearch_enabled: false,
            ..SearchSettings::default()
        };
        let runtime = SearchRuntime::disabled();
        assert_eq!(
            runtime.applier.apply(&settings),
            HotkeyRegistration::Disabled
        );
        assert!(!hotkey_enabled(&settings));
        settings.hypersearch_enabled = true;
        settings.global_shortcut_enabled = false;
        assert!(!hotkey_enabled(&settings));
        settings.global_shortcut_enabled = true;
        assert!(hotkey_enabled(&settings));
    }

    #[test]
    fn catalog_snapshot_icon_buffers_go_to_the_shared_book_not_search_apps() {
        let icon = openotch_platform::taskbar::IconImage::new(2, 2, vec![9u8; 16])
            .expect("2 x 2 RGBA fixture");
        let entry = CatalogEntry {
            id: AppId::new(r"c:\openotch\apps\auroranotes.exe"),
            name: String::from("Aurora Notes"),
            installed_at: 7,
            launcher: CatalogLauncher::Exe(std::path::PathBuf::from(
                r"C:\Openotch\Apps\AuroraNotes.exe",
            )),
            icon: Some(icon.clone()),
        };
        let book = SharedAppIconBook::default();
        let (tx, rx) = mpsc::channel();
        let feed = SearchFeed::new(tx, Arc::clone(&book));
        feed_catalog(&feed, std::slice::from_ref(&entry));
        match rx.try_recv() {
            Ok(SearchCommand::SetApps(apps)) => {
                assert_eq!(apps.len(), 1);
                assert_eq!(apps[0].name, "Aurora Notes");
            }
            other => panic!("expected SetApps, got {other:?}"),
        }
        {
            let guard = lock(&book);
            assert_eq!(guard.get(&entry.id), Some(&icon));
        }
        assert!(search_apps(std::slice::from_ref(&entry)).len() == 1);
    }

    #[test]
    fn fake_file_actions_route_through_the_action_channel_without_launching() {
        let snapshot = fixture_snapshot(SearchScope::Start, "note", FIXTURE_NOW_UNIX_SECS);
        let mut state = BarState {
            search: SearchUiState::fixture("note", snapshot),
            ..BarState::default()
        };
        let exe_id = state
            .search
            .hits()
            .find(|hit| hit.title == "Note Keeper.exe")
            .map(|hit| hit.id.clone())
            .expect("exe-like fixture file");
        state.search.selected = Some(exe_id);
        for (event, expected) in [
            (SearchUiEvent::Activate, SearchAction::Open),
            (SearchUiEvent::Reveal, SearchAction::Reveal),
            (SearchUiEvent::RunAsAdmin, SearchAction::RunAsAdmin),
        ] {
            let (tx, rx) = mpsc::sync_channel(2);
            let mut attempt = state.clone();
            attempt.search_action_tx = Some(tx);
            assert!(attempt.apply_search_event(event));
            match rx.try_recv() {
                Ok(SearchActionCommand::Execute(request)) => {
                    assert_eq!(request.action, expected);
                    assert!(matches!(request.target, ActionTarget::File { .. }));
                }
                other => panic!("expected Execute {expected:?}, got {other:?}"),
            }
            assert!(rx.try_recv().is_err());
        }
    }

    #[test]
    fn settings_apply_updates_engine_atomic_bar_states_and_uninstall_mode() {
        use openotch_platform::search::UninstallMode;

        let engine = AtomicSearchEngine::new(SearchEngine::Windows);
        let limit = AtomicU8::new(DEFAULT_FILE_LIMIT);
        let mode = UninstallModeCell::new(UninstallMode::Direct);
        let surface_state = Arc::new(Mutex::new(BarState::default()));
        let surfaces = Arc::new(Mutex::new(vec![SurfaceEntry::test_entry(
            r"\\.\display1",
            Arc::clone(&surface_state),
        )]));
        let settings = SearchSettings {
            bar_search_engine: SearchEngine::HyperSearch,
            uninstall_mode: UninstallMode::WindowsSettings,
            file_limit: 9,
            ..SearchSettings::default()
        }
        .normalize();
        assert!(settings.bar_search_opens_hypersearch);

        apply_search_settings_to_bars(&settings, &engine, &limit, Some(&mode), &surfaces);
        assert_eq!(engine.load(), SearchEngine::HyperSearch);
        assert_eq!(limit.load(Ordering::Acquire), 9);
        assert_eq!(
            mode.load(),
            UninstallMode::WindowsSettings,
            "the shared mode cell reaches the worker on its next Execute"
        );
        {
            let state = lock(&surface_state);
            assert_eq!(state.search_engine, SearchEngine::HyperSearch);
            assert_eq!(state.search.file_limit, 9);
        }

        // Switching back updates the atomic, mode cell and every bar state
        // without any action channel send that a full queue could drop.
        let windows = SearchSettings {
            bar_search_engine: SearchEngine::Windows,
            uninstall_mode: UninstallMode::Direct,
            file_limit: 4,
            ..SearchSettings::default()
        }
        .normalize();
        apply_search_settings_to_bars(&windows, &engine, &limit, Some(&mode), &surfaces);
        assert_eq!(engine.load(), SearchEngine::Windows);
        assert_eq!(limit.load(Ordering::Acquire), 4);
        assert_eq!(mode.load(), UninstallMode::Direct);
        {
            let state = lock(&surface_state);
            assert_eq!(state.search_engine, SearchEngine::Windows);
            assert_eq!(state.search.file_limit, 4);
        }
        apply_search_settings_to_bars(&windows, &engine, &limit, None, &surfaces);
        assert_eq!(engine.load(), SearchEngine::Windows);
    }

    #[test]
    fn live_start_delivers_persisted_uninstall_mode_to_the_action_worker() {
        use openotch_platform::search::UninstallMode;

        let cell = UninstallModeCell::new(UninstallMode::Direct);
        let persisted = SearchSettings {
            uninstall_mode: UninstallMode::WindowsSettings,
            ..SearchSettings::default()
        };
        send_initial_uninstall_mode(Some(&cell), &persisted);
        assert_eq!(
            cell.load(),
            UninstallMode::WindowsSettings,
            "a persisted Windows Settings mode reaches the fresh worker"
        );
        let direct = SearchSettings {
            uninstall_mode: UninstallMode::Direct,
            ..SearchSettings::default()
        };
        send_initial_uninstall_mode(Some(&cell), &direct);
        assert_eq!(
            cell.load(),
            UninstallMode::Direct,
            "Direct is applied explicitly too"
        );
        send_initial_uninstall_mode(None, &direct);
    }

    #[test]
    fn full_action_queue_still_applies_a_live_uninstall_mode_change() {
        use openotch_platform::search::UninstallMode;

        let (action_tx, _action_rx) = mpsc::sync_channel(1);
        assert!(
            action_tx
                .try_send(SearchActionCommand::SetUninstallMode(UninstallMode::Direct))
                .is_ok()
        );
        assert!(
            action_tx
                .try_send(SearchActionCommand::SetUninstallMode(UninstallMode::Direct))
                .is_err(),
            "the bounded action queue is full"
        );
        let mode = UninstallModeCell::new(UninstallMode::Direct);
        let engine = AtomicSearchEngine::new(SearchEngine::Windows);
        let limit = AtomicU8::new(DEFAULT_FILE_LIMIT);
        let surfaces = Arc::new(Mutex::new(Vec::new()));
        let settings = SearchSettings {
            uninstall_mode: UninstallMode::WindowsSettings,
            ..SearchSettings::default()
        }
        .normalize();
        apply_search_settings_to_bars(&settings, &engine, &limit, Some(&mode), &surfaces);
        assert_eq!(
            mode.load(),
            UninstallMode::WindowsSettings,
            "the atomic mode cell bypasses a full command queue"
        );
    }

    #[test]
    fn catalog_refresh_handle_queues_one_refresh_through_a_fake_channel() {
        let refresh = CatalogRefresh::default();
        assert!(!refresh.refresh(), "no catalog sender is installed yet");
        let (tx, rx) = mpsc::sync_channel(2);
        refresh.install(Some(tx));
        assert!(refresh.refresh());
        assert_eq!(rx.try_recv(), Ok(CatalogCommand::Refresh));
        assert!(rx.try_recv().is_err(), "one call queues one refresh");
        refresh.install(None);
        assert!(!refresh.refresh());
    }

    #[test]
    fn fake_action_event_pump_fans_progress_to_bar_and_overlay_without_workers() {
        use openotch_platform::search::{ActionProgress, SearchAction, UninstallVia};
        use openotch_shell::search::{
            HyperSearchChannels, HyperSearchState, HyperSearchSurface, SearchPane, SearchSurface,
        };

        let packaged_id = |ui: &SearchUiState| {
            ui.hits()
                .find(|hit| {
                    matches!(
                        &hit.target,
                        ActionTarget::App {
                            launcher: CatalogLauncher::Aumid(_),
                            ..
                        }
                    )
                })
                .map(|hit| hit.id.clone())
                .expect("packaged app hit in the fixture")
        };

        let mut bar = ready_state("cobalt");
        let bar_hit = packaged_id(&bar.search);
        bar.search.selected = Some(bar_hit);
        let (bar_action_tx, bar_action_rx) = mpsc::sync_channel(2);
        bar.search_action_tx = Some(bar_action_tx);
        assert!(bar.apply_search_event(SearchUiEvent::SelectAction(SearchActionKind::Uninstall)));
        assert!(bar.apply_search_event(SearchUiEvent::ConfirmYes));
        let bar_action_id = match bar_action_rx.try_recv() {
            Ok(SearchActionCommand::Execute(request)) => request.id,
            other => panic!("expected Execute, got {other:?}"),
        };

        let snapshot = fixture_snapshot(SearchScope::Global, "cobalt", FIXTURE_NOW_UNIX_SECS);
        let mut ui = SearchUiState::fixture("cobalt", snapshot);
        ui.scope = SearchScope::Global;
        let overlay_hit = packaged_id(&ui);
        ui.selected = Some(overlay_hit);
        let (overlay_action_tx, overlay_action_rx) = mpsc::sync_channel(2);
        let mut overlay = HyperSearchSurface::fixture(
            HyperSearchState::open_fixture(ui, SearchPane::Results),
            Theme::Ios,
            openotch_ui::tokens::ACCENT_CYAN,
        );
        overlay.channels = HyperSearchChannels {
            search_action_tx: Some(overlay_action_tx),
            ..HyperSearchChannels::default()
        };
        overlay.apply_surface_event(SearchUiEvent::SelectAction(SearchActionKind::Uninstall));
        overlay.apply_surface_event(SearchUiEvent::ConfirmYes);
        let overlay_action_id = match overlay_action_rx.try_recv() {
            Ok(SearchActionCommand::Execute(request)) => request.id,
            other => panic!("expected Execute, got {other:?}"),
        };
        assert_ne!(
            bar_action_id, overlay_action_id,
            "Start and HyperSearch share one monotonic action id sequence"
        );

        let bar_state = Arc::new(Mutex::new(bar));
        let overlay_state = Arc::new(Mutex::new(overlay));
        let (events_tx, events_rx) = mpsc::channel::<SearchActionEvent>();
        let (ack_tx, ack_rx) = mpsc::channel::<SearchActionEvent>();
        let bar_sink = Arc::clone(&bar_state);
        let overlay_sink = Arc::clone(&overlay_state);
        assert!(spawn_event_pump(
            "test-fake-action-fanout",
            events_rx,
            move |event| {
                let ui_event = openotch_shell::search::action_event(event.clone());
                let _ = lock(&bar_sink).apply_search_action_event(event.clone());
                lock(&overlay_sink).apply_surface_event(ui_event);
                let _ = ack_tx.send(event);
            }
        ));
        events_tx
            .send(SearchActionEvent::Progress {
                id: bar_action_id,
                action: SearchAction::Uninstall,
                progress: ActionProgress::Uninstall { percent: Some(42) },
            })
            .expect("send fake progress");
        assert!(matches!(
            ack_rx.recv_timeout(std::time::Duration::from_secs(5)),
            Ok(SearchActionEvent::Progress { .. })
        ));
        {
            let bar = lock(&bar_state);
            assert_eq!(
                bar.search
                    .pending_action
                    .as_ref()
                    .and_then(|pending| pending.progress),
                Some(42),
                "Start search receives the progress event"
            );
        }
        {
            let overlay = lock(&overlay_state);
            assert_eq!(
                overlay
                    .search_ui()
                    .pending_action
                    .as_ref()
                    .and_then(|pending| pending.progress),
                None,
                "the overlay ignores another surface's action id"
            );
        }
        events_tx
            .send(SearchActionEvent::Progress {
                id: overlay_action_id,
                action: SearchAction::Uninstall,
                progress: ActionProgress::Uninstall { percent: Some(55) },
            })
            .expect("send overlay progress");
        assert!(matches!(
            ack_rx.recv_timeout(std::time::Duration::from_secs(5)),
            Ok(SearchActionEvent::Progress { .. })
        ));
        {
            let overlay = lock(&overlay_state);
            assert_eq!(
                overlay
                    .search_ui()
                    .pending_action
                    .as_ref()
                    .and_then(|pending| pending.progress),
                Some(55),
                "the HyperSearch overlay receives its own progress event"
            );
        }
        events_tx
            .send(SearchActionEvent::Finished {
                id: bar_action_id,
                action: SearchAction::Uninstall,
                result: ActionResult::DoneUninstall(UninstallVia::Msix),
            })
            .expect("send bar finish");
        assert!(matches!(
            ack_rx.recv_timeout(std::time::Duration::from_secs(5)),
            Ok(SearchActionEvent::Finished { .. })
        ));
        {
            let bar = lock(&bar_state);
            assert!(bar.search.pending_action.is_none());
            assert_eq!(
                bar.search.notice.as_deref(),
                Some("Windows finished removing Cobalt Mail.")
            );
        }
        {
            let overlay = lock(&overlay_state);
            assert!(
                overlay.search_ui().pending_action.is_some(),
                "the overlay stays pending until its own id finishes"
            );
        }
        events_tx
            .send(SearchActionEvent::Finished {
                id: overlay_action_id,
                action: SearchAction::Uninstall,
                result: ActionResult::DoneUninstall(UninstallVia::Msix),
            })
            .expect("send overlay finish");
        assert!(matches!(
            ack_rx.recv_timeout(std::time::Duration::from_secs(5)),
            Ok(SearchActionEvent::Finished { .. })
        ));
        drop(events_tx);
        {
            let overlay = lock(&overlay_state);
            assert!(overlay.search_ui().pending_action.is_none());
            assert_eq!(
                overlay.search_ui().notice.as_deref(),
                Some("Windows finished removing Cobalt Mail.")
            );
            assert!(overlay.machine.is_visible());
        }
    }

    #[test]
    fn live_appearance_reaches_open_and_future_hypersearch_overlays() {
        use openotch_shell::search::{HyperSearchState, HyperSearchSurface};
        use openotch_ui::tokens;

        // The shared handle starts with the launch values and preserves the
        // default (Ios, cyan) behavior when nothing pushes a change.
        let appearance = SearchAppearance::new(Theme::Ios, tokens::ACCENT_CYAN);
        assert_eq!(appearance.load(), (Theme::Ios, tokens::ACCENT_CYAN));

        // Future overlays: the factory closure reads the handle when the
        // overlay is built, exactly like LiveSearch::create_overlay.
        let factory = {
            let appearance = appearance.clone();
            move || {
                let (theme, accent) = appearance.load();
                HyperSearchSurface::fixture(HyperSearchState::closed(), theme, accent)
            }
        };
        let initial = factory();
        assert_eq!(
            (initial.theme, initial.accent),
            (Theme::Ios, tokens::ACCENT_CYAN)
        );

        // Open overlay: the observer refreshes its surface through the same
        // set_appearance call the live overlay handle update runs.
        let open = Arc::new(Mutex::new(HyperSearchSurface::fixture(
            HyperSearchState::closed(),
            Theme::Ios,
            tokens::ACCENT_CYAN,
        )));
        let updates = Arc::new(Mutex::new(Vec::new()));
        {
            let open = Arc::clone(&open);
            let updates = Arc::clone(&updates);
            appearance.set_observer(Arc::new(move |theme, accent| {
                let changed = lock(&open).set_appearance(theme, accent);
                lock(&updates).push((theme, accent, changed));
            }));
        }
        let open_pair = |open: &Arc<Mutex<HyperSearchSurface>>| {
            let surface = lock(open);
            (surface.theme, surface.accent)
        };

        // Re-storing the current values is a silent no-op.
        assert!(!appearance.set(Theme::Ios, tokens::ACCENT_CYAN));
        assert!(lock(&updates).is_empty());
        assert_eq!(open_pair(&open), (Theme::Ios, tokens::ACCENT_CYAN));

        // An accent change reaches the open overlay and every future overlay.
        let accent = tokens::HAZE_ACCENT;
        assert!(appearance.set(Theme::Ios, accent));
        assert_eq!(appearance.load(), (Theme::Ios, accent));
        assert_eq!(open_pair(&open), (Theme::Ios, accent));
        assert_eq!(lock(&updates).as_slice(), &[(Theme::Ios, accent, true)]);
        let future = factory();
        assert_eq!((future.theme, future.accent), (Theme::Ios, accent));

        // A theme change with the same accent also refreshes once.
        assert!(appearance.set(Theme::Nthing, accent));
        assert_eq!(appearance.load(), (Theme::Nthing, accent));
        assert_eq!(open_pair(&open), (Theme::Nthing, accent));
        assert_eq!(
            lock(&updates).as_slice(),
            &[(Theme::Ios, accent, true), (Theme::Nthing, accent, true)]
        );
        let future = factory();
        assert_eq!((future.theme, future.accent), (Theme::Nthing, accent));
        assert!(
            !appearance.set(Theme::Nthing, accent),
            "an identical appearance does not repaint"
        );
        assert_eq!(lock(&updates).len(), 2);
    }

    #[test]
    fn appearance_updates_without_a_host_or_overlay_are_safe_no_ops() {
        use openotch_ui::tokens;

        // Default host values are unchanged and no observer is installed.
        let host = SearchHost::default();
        assert_eq!(host.appearance.load(), (Theme::Ios, tokens::ACCENT_CYAN));
        assert!(host.appearance.set(Theme::Nthing, tokens::HAZE_ACCENT));
        assert_eq!(host.appearance.load(), (Theme::Nthing, tokens::HAZE_ACCENT));
        assert!(host.appearance.set(Theme::Haze, tokens::HAZE_ACCENT));
        assert_eq!(host.appearance.load(), (Theme::Haze, tokens::HAZE_ACCENT));

        // A runtime with no live host (tests/headless) still accepts pushes
        // safely; nothing is spawned or repainted.
        let runtime = SearchRuntime::disabled();
        assert!(
            runtime
                .host
                .appearance
                .set(Theme::Nthing, tokens::NOTHING_ACCENT)
        );
        assert_eq!(
            runtime.host.appearance.load(),
            (Theme::Nthing, tokens::NOTHING_ACCENT)
        );
    }

    fn hosted_display(name: &str, primary: bool, position: (i32, i32)) -> Display {
        Display {
            id: None,
            name: Some(String::from(name)),
            position,
            size: (1920, 1080),
            scale: 1.0,
            primary,
        }
    }

    #[test]
    fn hypersearch_overlays_are_created_on_demand_and_never_eagerly() {
        let displays = vec![
            hosted_display(r"\\.\display1", true, (0, 0)),
            hosted_display(r"\\.\display2", false, (1920, 0)),
        ];
        let mut host = LiveHostState::new(SearchSettings::default());
        let removed = host.reconcile_displays(&displays);
        assert!(removed.is_empty());
        assert!(
            host.overlay_owners.is_empty(),
            "syncing displays creates no overlay"
        );
        assert_eq!(host.targets().len(), 2);

        let first = host
            .plan_bar_open(r"\\.\DISPLAY1", String::from("note"))
            .expect("first open plans");
        assert!(first.create_overlay, "the first open creates on demand");
        assert_eq!(first.owner, host.targets()[0].owner);
        assert!(matches!(first.event, HyperSearchEvent::OpenFromBar { .. }));
        host.mark_overlay_created(first.owner);

        let reopen = host
            .plan_bar_open(r"\\.\DISPLAY1", String::from("more"))
            .expect("re-entry plans");
        assert!(!reopen.create_overlay, "an existing overlay is reused");
        assert_eq!(reopen.owner, first.owner);
        assert!(
            matches!(reopen.event, HyperSearchEvent::OpenFromBar { .. }),
            "re-entry still forwards OpenFromBar while Opening"
        );

        let other = host
            .plan_bar_open(r"\\.\DISPLAY2", String::new())
            .expect("second display plans");
        assert!(other.create_overlay);
        assert_ne!(other.owner, first.owner);
        host.mark_overlay_created(other.owner);
        assert_eq!(host.router.active, Some(other.owner));

        // Removing a display drops its overlay slot and clears active tracking.
        let removed = host.reconcile_displays(&displays[..1]);
        assert_eq!(removed, vec![other.owner]);
        assert_eq!(host.overlay_owners, vec![first.owner]);
        assert_eq!(host.router.active, None);
    }

    #[test]
    fn empty_targets_report_an_honest_unavailable_notice_and_bar_notice_fanout_lands() {
        let mut host = LiveHostState::new(SearchSettings::default());
        let reason = host
            .plan_bar_open("", String::new())
            .expect_err("no displays cannot host HyperSearch");
        assert_eq!(reason, "no display is available to host HyperSearch");

        let notice = hyper_unavailable_notice(reason);
        assert!(notice.contains(reason));
        let state = Arc::new(Mutex::new(BarState::default()));
        let surfaces = Arc::new(Mutex::new(vec![SurfaceEntry::test_entry(
            "primary",
            Arc::clone(&state),
        )]));
        fanout_bar_notice(&surfaces, &notice);
        assert_eq!(lock(&state).notice.as_deref(), Some(notice.as_str()));
    }

    #[test]
    fn search_entry_routes_both_engines_and_hypersearch_open_reaches_host_plan() {
        let displays = vec![hosted_display(r"\\.\display1", true, (0, 0))];
        let mut host = LiveHostState::new(SearchSettings::default());
        host.reconcile_displays(&displays);
        let mut bar_state = BarState::default();
        let (overlay_tx, overlay_rx) = mpsc::channel();
        let (shell_tx, shell_rx) = mpsc::channel();
        bar_state.search_overlay_tx = Some(overlay_tx);
        bar_state.shell_tx = Some(shell_tx);
        bar_state.display = String::from(r"\\.\display1");

        bar_state.search_engine = SearchEngine::Windows;
        assert!(bar_state.open_search_entry(Some(String::from("notes"))));
        assert_eq!(
            shell_rx.try_recv(),
            Ok(ShellAction::SearchText(String::from("notes")))
        );
        assert!(
            overlay_rx.try_recv().is_err(),
            "the Windows engine never opens the host overlay"
        );

        bar_state.search_engine = SearchEngine::HyperSearch;
        bar_state.search_text = String::from("notes");
        assert!(bar_state.open_search_entry(Some(String::from("notes"))));
        assert!(
            shell_rx.try_recv().is_err(),
            "HyperSearch never injects Win+S"
        );
        let command = overlay_rx
            .try_recv()
            .expect("HyperSearch queues an overlay open");
        let SearchOverlayCommand::Open { display, seed } = command;
        let plan = host
            .plan_bar_open(&display, seed)
            .expect("the host plans the queued open");
        assert_eq!(
            plan.event,
            HyperSearchEvent::OpenFromBar {
                seed: String::from("notes"),
                file_limit: 7,
            }
        );
        assert!(plan.create_overlay);
    }

    #[test]
    fn opening_overlay_reentry_reemits_show_and_key_requests_through_fake_channels() {
        use openotch_platform::focus::FocusCommand;
        use openotch_shell::search::{
            HyperSearchChannels, HyperSearchFocus, HyperSearchHostSignal, HyperSearchOrigin,
            HyperSearchState, HyperSearchSurface, hypersearch_view,
        };
        use openotch_ui::rune::{Env, Runtime};

        let opening = HyperSearchState::opening_fixture(
            HyperSearchFocus::Requested,
            HyperSearchOrigin::Bar,
            SearchUiState::default(),
        );
        let (host_tx, host_rx) = mpsc::channel();
        let (focus_tx, focus_rx) = mpsc::channel();
        let mut surface =
            HyperSearchSurface::fixture(opening, Theme::Ios, openotch_ui::tokens::ACCENT_CYAN);
        surface.overlay_id = OverlayFocusId(42);
        surface.channels = HyperSearchChannels {
            host_tx: Some(host_tx),
            focus_tx: Some(focus_tx),
            ..HyperSearchChannels::default()
        };
        let mut runtime = Runtime::new(
            surface,
            hypersearch_view,
            (1280.0, 760.0),
            Env::new(true, 1.0),
        );
        runtime.frame(0.0);
        runtime.update(|surface, tx| {
            surface.apply_event(
                HyperSearchEvent::OpenFromBar {
                    seed: String::from("notes"),
                    file_limit: 7,
                },
                tx,
            );
        });
        runtime.frame(0.0);
        assert_eq!(
            host_rx.try_recv(),
            Ok(HyperSearchHostSignal::Show {
                owner: OverlayFocusId(42),
                keyboard: false,
            }),
            "re-entry while Opening re-emits Show"
        );
        assert_eq!(
            host_rx.try_recv(),
            Ok(HyperSearchHostSignal::RequestKeys {
                owner: OverlayFocusId(42),
            }),
            "re-entry while Opening asks for keys again"
        );
        assert!(
            matches!(focus_rx.try_recv(), Ok(FocusCommand::Arm { .. })),
            "re-entry re-arms focus through the fake broker"
        );
    }
}
