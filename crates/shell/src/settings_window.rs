//! The separate settings window: an ordinary, focusable 720 x 560 window.
//!
//! The frame is a fixed header with a search field, a 188 pt text-only nav and
//! a scrolling content column. Four pages ship in v2: General, Appearance,
//! Motion and About. Search is a pure function over a static index built from
//! the same page registry.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::Duration;

use openotch_platform::appbar::AppBarError;
use openotch_ui::rune::{
    AppSpec, Cx, DisplayTarget, El, Key, KeyEvent, OverlayHandle, ScrollSpec, TextEdit, Tx, col,
    el, row, text,
};
use openotch_ui::{components, fonts, tokens};

use crate::clipboard::ClipboardCount;
use crate::config::{
    MAX_HOVER_LEAVE_DELAY_MS, MAX_HOVER_OPEN_DELAY_MS, OpenTrigger, Settings, clamp_clipboard_limit,
};
use crate::notch::{DisplayChoice, LastTool, NotchState, Shape, Surface};

use self::pages::Page;
use self::rows::{header, nav_key};

pub mod pages;
pub mod rows;
#[cfg(test)]
mod tests;

/// How often the settings window checks a pending top-space worker result.
const RESERVE_POLL_MS: u64 = 16;

/// The live display targets built from the current displays list.
///
/// [`DisplayTarget::Id`] values are only valid for the event-loop session that
/// produced them, so these are rebuilt on every live launch. Headless runs use
/// [`Default`], which resolves every choice to the virtual Primary display.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonitorTargets {
    /// The primary display.
    pub primary: DisplayTarget,
    /// The first non-primary display, when the machine has one.
    pub secondary: Option<DisplayTarget>,
    /// The display under the pointer.
    pub follow: DisplayTarget,
}

impl Default for MonitorTargets {
    fn default() -> Self {
        Self {
            primary: DisplayTarget::Primary,
            secondary: None,
            follow: DisplayTarget::UnderPointer,
        }
    }
}

impl MonitorTargets {
    /// The overlay target for `choice`.
    ///
    /// A stale `Secondary` choice falls back to the primary display instead of
    /// panicking or placing the overlay nowhere.
    pub fn target_for(&self, choice: DisplayChoice) -> DisplayTarget {
        match choice {
            DisplayChoice::Primary => self.primary.clone(),
            DisplayChoice::Secondary => self
                .secondary
                .clone()
                .unwrap_or_else(|| self.primary.clone()),
            DisplayChoice::FollowCursor => self.follow.clone(),
        }
    }

    /// Whether a secondary display exists, so its button can be enabled.
    pub fn has_secondary(&self) -> bool {
        self.secondary.is_some()
    }
}

/// Clamp the fixed settings window to a monitor work area, in points.
///
/// On a tiny display the window uses the work area minus the margin; the
/// content and nav scroll instead of clipping. The floor never exceeds the
/// available work area, so Rune never rejects the min/max pair.
pub fn clamped_size(work_width: f32, work_height: f32) -> (f32, f32) {
    let avail_w = (work_width - tokens::SETTINGS_WINDOW_MARGIN).max(0.0);
    let avail_h = (work_height - tokens::SETTINGS_WINDOW_MARGIN).max(0.0);
    let width = tokens::SETTINGS_WIDTH.min(avail_w.max(tokens::SETTINGS_MIN_WIDTH.min(avail_w)));
    let height = tokens::SETTINGS_HEIGHT.min(avail_h.max(tokens::SETTINGS_MIN_HEIGHT.min(avail_h)));
    (width, height)
}

/// Applies a top-space reservation change away from the UI thread.
///
/// The live writer starts one short worker; tests use a fake that reports a
/// result without touching the Windows work area.
pub trait AppBarWriter: Send + Sync {
    /// Request `enabled` and deliver the result on `reply`.
    fn apply(&self, enabled: bool, reply: Sender<Result<(), AppBarError>>);
}

/// Live writer: runs [`openotch_platform::appbar::set_enabled`] on a worker.
#[derive(Clone, Copy, Debug, Default)]
pub struct LiveAppBarWriter;

impl AppBarWriter for LiveAppBarWriter {
    fn apply(&self, enabled: bool, reply: Sender<Result<(), AppBarError>>) {
        let worker_reply = reply.clone();
        let spawned = std::thread::Builder::new()
            .name(String::from("openotch-appbar-setting"))
            .spawn(move || {
                let result =
                    openotch_platform::appbar::set_enabled(enabled, tokens::NOTCH_COLLAPSED_HEIGHT);
                // The settings window may have closed; the OS result still stands.
                let _ = worker_reply.send(result);
            });
        if let Err(error) = spawned {
            // The settings window reports and logs the typed failure.
            eprintln!("openotch: top-space worker unavailable: {error}");
            let _ = reply.send(Err(AppBarError::Spawn));
        }
    }
}

/// A top-space request already handed to a worker.
pub struct ReservePending {
    /// The value the user asked for.
    pub next: bool,
    /// The worker's result, settled by [`poll`].
    pub reply: Receiver<Result<(), AppBarError>>,
}

/// Writes launch-at-login changes on a short worker thread.
///
/// Present only in a live run. Keeping the OS write out of the view handler
/// means the settings window never blocks on the registry, and tests can drive
/// the toggle without touching the real Run key.
#[derive(Clone, Copy, Debug, Default)]
pub struct StartupWriter;

impl StartupWriter {
    /// Spawn a short worker that writes or removes the current user's Run entry.
    ///
    /// A failure is logged once on stderr; the in-app toggle still reflects the
    /// user's choice because the registry is only its mirror, not its source.
    pub fn apply(self, enabled: bool) {
        let spawned = std::thread::Builder::new()
            .name(String::from("openotch-startup-write"))
            .spawn(move || {
                if let Err(error) = openotch_platform::startup::set_enabled(enabled) {
                    eprintln!("openotch: could not update launch at login: {error}");
                }
            });
        if let Err(error) = spawned {
            eprintln!("openotch: launch-at-login worker unavailable: {error}");
        }
    }
}

/// One search hit from the static page/row index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    /// The page that owns the row.
    pub page: Page,
    /// The row key, used to build `settings-row-{key}`.
    pub row: &'static str,
    /// The visible row title.
    pub title: &'static str,
    /// Ranked score; larger is a better match.
    pub score: u16,
}

/// One lowercased searchable row.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    page: Page,
    row: &'static str,
    title: &'static str,
    title_lower: String,
    page_title_lower: String,
    description_lower: String,
    synonyms_lower: Vec<String>,
    keywords_lower: Vec<String>,
}

impl Entry {
    fn best_score(&self, term: &str) -> Option<u16> {
        if self.title_lower == term {
            return Some(1000);
        }
        if self.title_lower.starts_with(term) {
            return Some(900);
        }
        if self
            .title_lower
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .any(|word| word.starts_with(term))
        {
            return Some(800);
        }
        if self.title_lower.contains(term) {
            return Some(700);
        }
        if self.synonyms_lower.iter().any(|synonym| synonym == term) {
            return Some(600);
        }
        if self
            .synonyms_lower
            .iter()
            .any(|synonym| synonym.starts_with(term))
        {
            return Some(500);
        }
        if self.keywords_lower.iter().any(|keyword| keyword == term) {
            return Some(450);
        }
        if self.description_lower.contains(term) {
            return Some(300);
        }
        if self.page_title_lower.contains(term) {
            return Some(200);
        }
        None
    }
}

/// The once-built static search index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchIndex {
    entries: Vec<Entry>,
}

impl Default for SearchIndex {
    fn default() -> Self {
        Self::build()
    }
}

impl SearchIndex {
    /// Build the index from the mounted page registry.
    #[must_use]
    pub fn build() -> Self {
        let mut entries = Vec::new();
        for spec in pages::PAGE_SPECS {
            for row in spec.rows {
                entries.push(Entry {
                    page: spec.page,
                    row: row.key,
                    title: row.title,
                    title_lower: row.title.to_ascii_lowercase(),
                    page_title_lower: spec.title.to_ascii_lowercase(),
                    description_lower: row.description.to_ascii_lowercase(),
                    synonyms_lower: row
                        .synonyms
                        .iter()
                        .map(|synonym| synonym.to_ascii_lowercase())
                        .collect(),
                    keywords_lower: row
                        .keywords
                        .iter()
                        .map(|keyword| keyword.to_ascii_lowercase())
                        .collect(),
                });
            }
        }
        Self { entries }
    }
}

/// Search the static index. Empty or whitespace queries return no hits.
///
/// Every whitespace-separated term must match at least one field (AND); each
/// term contributes its best field score. Ties keep registry order.
#[must_use]
pub fn search(query: &str, index: &SearchIndex) -> Vec<Hit> {
    let normalized = query.trim().to_ascii_lowercase();
    if normalized.is_empty() {
        return Vec::new();
    }
    let terms: Vec<&str> = normalized.split_whitespace().collect();
    let mut hits = Vec::new();
    for entry in &index.entries {
        let mut total = 0u32;
        let mut matched = true;
        for term in &terms {
            match entry.best_score(term) {
                Some(score) => total += u32::from(score),
                None => {
                    matched = false;
                    break;
                }
            }
        }
        if matched {
            hits.push(Hit {
                page: entry.page,
                row: entry.row,
                title: entry.title,
                score: total.min(u32::from(u16::MAX)) as u16,
            });
        }
    }
    // Stable: equal scores keep page order then row order from the registry.
    hits.sort_by_key(|hit| std::cmp::Reverse(hit.score));
    hits.truncate(20);
    hits
}

/// State for the separate settings window.
pub struct SettingsWindowState {
    /// The silhouette currently selected in this window.
    pub shape: Shape,
    /// The notch body surface selected in this window.
    pub surface: Surface,
    /// The monitor choice selected in this window.
    pub display: DisplayChoice,
    /// Whether hovering or a press opens the notch.
    pub open_on: OpenTrigger,
    /// Delay before a hover opens the notch, in milliseconds.
    pub hover_open_delay_ms: u32,
    /// Delay before a hover that left collapses the notch, in milliseconds.
    pub hover_leave_delay_ms: u32,
    /// Whether shape motion is instant.
    pub reduce_motion: bool,
    /// Whether the panel restores the last used tool on boot.
    pub remember_last_tool: bool,
    /// The shared remembered tool, read when this window persists any change.
    pub last_tool: LastTool,
    /// Whether the collapsed clock shows seconds.
    pub clock_seconds: bool,
    /// How many text clipboard entries stay in memory.
    pub clipboard_limit: u16,
    /// The live clipboard entry count shared with the panel; `None` headless.
    pub clipboard_count: Option<ClipboardCount>,
    /// The live display targets built from the displays list.
    pub monitors: MonitorTargets,
    /// Whether launch at login is currently on.
    pub launch_at_startup: bool,
    /// Whether a top strip is reserved below the notch.
    pub reserve_space: bool,
    /// Whether screen captures and recordings leave the notch out.
    pub exclude_from_capture: bool,
    /// The selected page.
    pub page: Page,
    /// The search field model.
    pub search: TextEdit,
    /// The static search index.
    pub search_index: SearchIndex,
    /// The row a search result asked to highlight.
    pub highlight: Option<&'static str>,
    /// Whether the highlight has already armed its clear wake.
    pub highlight_armed: bool,
    /// Forwards a settings change to the persistence worker; `None` in headless runs.
    pub settings_tx: Option<Sender<Settings>>,
    /// Mirrors a change onto the live notch; `None` in headless runs.
    pub overlay: Option<OverlayHandle<NotchState>>,
    /// Applies a launch-at-login change to the OS; `None` in headless runs and tests.
    pub startup: Option<StartupWriter>,
    /// Applies a top-space change to the OS; `None` in headless runs and tests.
    pub appbar: Option<Arc<dyn AppBarWriter>>,
    /// A top-space request whose worker result has not arrived yet.
    pub reserve_pending: Option<ReservePending>,
}

impl Default for SettingsWindowState {
    fn default() -> Self {
        Self {
            shape: Shape::default(),
            surface: Surface::default(),
            display: DisplayChoice::default(),
            open_on: OpenTrigger::default(),
            hover_open_delay_ms: crate::config::default_hover_open_delay_ms(),
            hover_leave_delay_ms: crate::config::default_hover_leave_delay_ms(),
            reduce_motion: false,
            remember_last_tool: true,
            last_tool: LastTool::new(),
            clock_seconds: false,
            clipboard_limit: crate::config::DEFAULT_CLIPBOARD_LIMIT,
            clipboard_count: None,
            monitors: MonitorTargets::default(),
            launch_at_startup: false,
            reserve_space: false,
            exclude_from_capture: false,
            page: Page::default(),
            search: TextEdit::default(),
            search_index: SearchIndex::default(),
            highlight: None,
            highlight_armed: false,
            settings_tx: None,
            overlay: None,
            startup: None,
            appbar: None,
            reserve_pending: None,
        }
    }
}

impl SettingsWindowState {
    /// The full settings snapshot this window would persist.
    pub fn current_settings(&self) -> Settings {
        Settings {
            schema: crate::config::CURRENT_SCHEMA,
            shape: self.shape,
            surface: self.surface,
            display: self.display,
            launch_at_startup: self.launch_at_startup,
            reserve_space: self.reserve_space,
            exclude_from_capture: self.exclude_from_capture,
            open_on: self.open_on,
            hover_open_delay_ms: self.hover_open_delay_ms,
            hover_leave_delay_ms: self.hover_leave_delay_ms,
            reduce_motion: self.reduce_motion,
            remember_last_tool: self.remember_last_tool,
            last_tool: String::from(self.last_tool.get().key()),
            clock_seconds: self.clock_seconds,
            clipboard_limit: self.clipboard_limit,
        }
    }

    /// The trimmed search query.
    pub fn query(&self) -> &str {
        self.search.text.trim()
    }

    /// Clear the query and any highlight without changing the page.
    pub fn clear_search(&mut self) {
        self.search.clear();
        self.highlight = None;
        self.highlight_armed = false;
    }

    /// Open a page, clear the query and drop any highlight.
    pub fn select_page(&mut self, page: Page) -> bool {
        let changed = self.page != page || !self.query().is_empty() || self.highlight.is_some();
        self.page = page;
        self.clear_search();
        changed
    }

    /// Navigate to a search hit, focus its nav item and reveal its row.
    pub fn open_hit(&mut self, hit: Hit, tx: &mut Tx) -> bool {
        self.page = hit.page;
        self.search.clear();
        self.highlight = Some(hit.row);
        self.highlight_armed = false;
        tx.focus(nav_key(hit.page), true);
        tx.scroll_into_view(format!("settings-row-{}", hit.row));
        true
    }

    /// Persist the full current settings once.
    fn persist(&self) {
        if let Some(tx) = &self.settings_tx {
            // The worker may have exited; the in-memory choice still stands.
            let _ = tx.send(self.current_settings());
        }
    }

    /// Select a silhouette, persist it once, and mirror it onto the live notch.
    ///
    /// Choosing the shape already selected is a no-op. A real change sends at
    /// most one [`Settings`] message and updates the overlay directly, so the
    /// notch does not persist the same choice again.
    pub fn set_shape(&mut self, shape: Shape) -> bool {
        if self.shape == shape {
            return false;
        }
        self.shape = shape;
        self.persist();
        if let Some(overlay) = &self.overlay {
            overlay.update(move |state, _| {
                state.shape = shape;
                state.settings.shape = shape;
            });
        }
        true
    }

    /// Select a notch body surface, persist it once, and mirror it onto the live
    /// notch.
    pub fn set_surface(&mut self, surface: Surface) -> bool {
        if self.surface == surface {
            return false;
        }
        self.surface = surface;
        self.persist();
        if let Some(overlay) = &self.overlay {
            overlay.update(move |state, _| {
                state.surface = surface;
                state.settings.surface = surface;
            });
        }
        true
    }

    /// Select a monitor, persist it once, and point the live overlay at it.
    pub fn set_display(&mut self, choice: DisplayChoice) -> bool {
        if choice == DisplayChoice::Secondary && !self.monitors.has_secondary() {
            return false;
        }
        if self.display == choice {
            return false;
        }
        self.display = choice;
        self.persist();
        if let Some(overlay) = &self.overlay {
            overlay.set_display(self.monitors.target_for(choice));
            overlay.set_follow_pointer(matches!(choice, DisplayChoice::FollowCursor));
            overlay.update(move |state, _| state.settings.display = choice);
        }
        true
    }

    /// Select hover or click opening, persist it once, and mirror it.
    pub fn set_open_on(&mut self, open_on: OpenTrigger) -> bool {
        if self.open_on == open_on {
            return false;
        }
        self.open_on = open_on;
        self.persist();
        if let Some(overlay) = &self.overlay {
            overlay.update(move |state, _| {
                state.open_on = open_on;
                state.settings.open_on = open_on;
            });
        }
        true
    }

    /// Set the hover-open delay, persist it once, and mirror it.
    pub fn set_hover_open_delay_ms(&mut self, value: u32) -> bool {
        let value = value.min(MAX_HOVER_OPEN_DELAY_MS);
        if self.hover_open_delay_ms == value {
            return false;
        }
        self.hover_open_delay_ms = value;
        self.persist();
        if let Some(overlay) = &self.overlay {
            overlay.update(move |state, _| {
                state.hover_open_delay_ms = value;
                state.settings.hover_open_delay_ms = value;
            });
        }
        true
    }

    /// Set the hover-leave delay, persist it once, and mirror it.
    pub fn set_hover_leave_delay_ms(&mut self, value: u32) -> bool {
        let value = value.min(MAX_HOVER_LEAVE_DELAY_MS);
        if self.hover_leave_delay_ms == value {
            return false;
        }
        self.hover_leave_delay_ms = value;
        self.persist();
        if let Some(overlay) = &self.overlay {
            overlay.update(move |state, _| {
                state.hover_leave_delay_ms = value;
                state.settings.hover_leave_delay_ms = value;
            });
        }
        true
    }

    /// Step the open delay by `delta * 20 ms`, capped at 0..=500.
    pub fn step_open_delay(&mut self, delta: i32) -> bool {
        let next = (i64::from(self.hover_open_delay_ms)
            + i64::from(delta) * i64::from(tokens::SETTINGS_STEPPER_STEP_MS))
        .clamp(0, i64::from(tokens::SETTINGS_STEPPER_OPEN_MAX_MS)) as u32;
        self.set_hover_open_delay_ms(next)
    }

    /// Step the close delay by `delta * 20 ms`, capped at 0..=800.
    pub fn step_close_delay(&mut self, delta: i32) -> bool {
        let next = (i64::from(self.hover_leave_delay_ms)
            + i64::from(delta) * i64::from(tokens::SETTINGS_STEPPER_STEP_MS))
        .clamp(0, i64::from(tokens::SETTINGS_STEPPER_CLOSE_MAX_MS)) as u32;
        self.set_hover_leave_delay_ms(next)
    }

    /// Toggle reduced motion, persist it once, and mirror it.
    pub fn set_reduce_motion(&mut self, reduce_motion: bool) -> bool {
        if self.reduce_motion == reduce_motion {
            return false;
        }
        self.reduce_motion = reduce_motion;
        self.persist();
        if let Some(overlay) = &self.overlay {
            overlay.update(move |state, _| {
                state.reduce_motion = reduce_motion;
                state.settings.reduce_motion = reduce_motion;
            });
        }
        true
    }

    /// Toggle last-tool restore, persist it once, and mirror the flag.
    ///
    /// Off leaves the current tab in place and stops the panel's automatic
    /// `last_tool` writes; the shared handle still follows the tab so enabling
    /// again persists the current tool rather than a stale one.
    pub fn set_remember_last_tool(&mut self, remember: bool) -> bool {
        if self.remember_last_tool == remember {
            return false;
        }
        self.remember_last_tool = remember;
        self.persist();
        if let Some(overlay) = &self.overlay {
            overlay.update(move |state, _| {
                state.remember_last_tool = remember;
                state.settings.remember_last_tool = remember;
            });
        }
        true
    }

    /// Toggle the collapsed clock's seconds. This opts into a 1 s repaint.
    pub fn set_clock_seconds(&mut self, seconds: bool) -> bool {
        if self.clock_seconds == seconds {
            return false;
        }
        self.clock_seconds = seconds;
        self.persist();
        if let Some(overlay) = &self.overlay {
            overlay.update(move |state, _| {
                state.clock_seconds = seconds;
                state.settings.clock_seconds = seconds;
                // The next poll rebuilds the label with or without seconds.
                state.clock_hhmm = u16::MAX;
            });
        }
        true
    }

    /// Change the clipboard history limit, persist it once, and trim the live
    /// history immediately.
    pub fn set_clipboard_limit(&mut self, limit: u16) -> bool {
        let limit = clamp_clipboard_limit(limit);
        if self.clipboard_limit == limit {
            return false;
        }
        self.clipboard_limit = limit;
        self.persist();
        if let Some(overlay) = &self.overlay {
            overlay.update(move |state, _| {
                state.clipboard_limit = limit;
                state.settings.clipboard_limit = limit;
                state.clipboard.set_limit(limit);
                state.clipboard_count.set(state.clipboard.len());
            });
        }
        true
    }

    /// Step the clipboard limit by `delta * 10 entries`, capped at 10..=200.
    pub fn step_clipboard_limit(&mut self, delta: i32) -> bool {
        let next = (i64::from(self.clipboard_limit)
            + i64::from(delta) * i64::from(tokens::SETTINGS_STEPPER_CLIPBOARD_STEP))
        .clamp(
            i64::from(crate::config::MIN_CLIPBOARD_LIMIT),
            i64::from(crate::config::MAX_CLIPBOARD_LIMIT),
        ) as u16;
        self.set_clipboard_limit(next)
    }

    /// The live clipboard entry count, or zero in a headless run.
    #[must_use]
    pub fn clipboard_items(&self) -> usize {
        self.clipboard_count.as_ref().map_or(0, ClipboardCount::get)
    }

    /// Empty the panel's clipboard history through the overlay.
    ///
    /// Returns false when the history is already empty, so the page's Clear
    /// button stays disabled.
    pub fn clear_clipboard(&mut self) -> bool {
        if self.clipboard_items() == 0 {
            return false;
        }
        if let Some(overlay) = &self.overlay {
            overlay.update(|state, _| state.clipboard.clear());
        }
        if let Some(count) = &self.clipboard_count {
            count.clear();
        }
        true
    }

    /// Flip launch at login, persist the full settings once, and return the new
    /// value.
    pub fn toggle_startup(&mut self) -> bool {
        self.launch_at_startup = !self.launch_at_startup;
        self.persist();
        let next = self.launch_at_startup;
        if let Some(overlay) = &self.overlay {
            overlay.update(move |state, _| state.settings.launch_at_startup = next);
        }
        self.launch_at_startup
    }

    /// Flip capture exclusion, persist the full settings once, and mirror it onto
    /// the live notch.
    pub fn toggle_capture_exclusion(&mut self) -> bool {
        let next = !self.exclude_from_capture;
        self.exclude_from_capture = next;
        self.persist();
        if let Some(overlay) = &self.overlay {
            overlay.set_exclude_from_capture(next);
            overlay.update(move |state, _| state.settings.exclude_from_capture = next);
        }
        next
    }

    /// Start one top-space change on the writer and park its result for `poll`.
    pub fn begin_toggle_reserve(&mut self) -> bool {
        if self.reserve_pending.is_some() {
            return false;
        }
        let Some(writer) = self.appbar.as_ref() else {
            return false;
        };
        let next = !self.reserve_space;
        let (tx, rx) = mpsc::channel();
        writer.apply(next, tx);
        self.reserve_pending = Some(ReservePending { next, reply: rx });
        true
    }

    /// Apply a worker result that has arrived, returning whether the setting
    /// visibly changed. A failure is logged and leaves the setting untouched.
    fn settle_reserve(&mut self) -> bool {
        let Some(pending) = self.reserve_pending.as_ref() else {
            return false;
        };
        let next = pending.next;
        let result = match pending.reply.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err(AppBarError::Worker),
        };
        self.reserve_pending = None;
        match result {
            Ok(()) => {
                self.reserve_space = next;
                self.persist();
                if let Some(overlay) = &self.overlay {
                    overlay.update(move |state, _| state.settings.reserve_space = next);
                }
                true
            }
            Err(error) => {
                eprintln!("openotch: could not update top-space reservation: {error}");
                false
            }
        }
    }
}

/// Settle a pending top-space worker result and clear an expired search
/// highlight. Idle settings windows arm no wake.
fn poll(state: &mut SettingsWindowState, _t: f64, tx: &mut Tx) -> bool {
    let mut changed = false;
    if state.reserve_pending.is_some() {
        changed |= state.settle_reserve();
        if state.reserve_pending.is_some() {
            tx.wake_after(Duration::from_millis(RESERVE_POLL_MS));
        }
    }
    if state.highlight.is_some() {
        if state.highlight_armed {
            state.highlight = None;
            state.highlight_armed = false;
            changed = true;
        } else {
            state.highlight_armed = true;
            tx.wake_after(Duration::from_millis(tokens::SETTINGS_HIGHLIGHT_MS));
        }
    }
    changed
}

/// `Ctrl+F` focuses search; `Esc` clears an active query.
fn on_key(state: &mut SettingsWindowState, event: &KeyEvent, tx: &mut Tx) -> bool {
    if event.is_command('f') {
        tx.focus("settings-search", true);
        return true;
    }
    if event.key == Key::Escape && !state.query().is_empty() {
        state.clear_search();
        tx.focus(nav_key(state.page), true);
        return true;
    }
    false
}

/// One named headless scene.
pub type Scene = (&'static str, fn(&mut SettingsWindowState));

/// Headless snapshot scenes for the mounted pages and search states.
pub const SCENES: &[Scene] = &[
    ("settings-general", |state| {
        state.page = Page::General;
    }),
    ("settings-appearance", |state| {
        state.page = Page::Appearance;
    }),
    ("settings-motion", |state| {
        state.page = Page::Motion;
    }),
    ("settings-panels", |state| {
        state.page = Page::Panels;
    }),
    ("settings-clipboard", |state| {
        state.page = Page::Clipboard;
    }),
    ("settings-accessibility", |state| {
        state.page = Page::Accessibility;
    }),
    ("settings-about", |state| {
        state.page = Page::About;
    }),
    ("settings-search", |state| {
        state.search = TextEdit::new("delay");
    }),
    ("settings-search-none", |state| {
        state.search = TextEdit::new("zzzz");
    }),
];

/// The Rune application specification for the settings window.
pub fn app_spec() -> AppSpec<SettingsWindowState> {
    AppSpec {
        min_size: Some((tokens::SETTINGS_MIN_WIDTH, tokens::SETTINGS_MIN_HEIGHT)),
        fonts: fonts::FONTS,
        families: (fonts::SANS_FAMILY, fonts::MONO_FAMILY),
        scenes: SCENES,
        poll: Some(poll),
        on_key: Some(on_key),
        ..AppSpec::new(
            "Openotch Settings",
            (tokens::SETTINGS_WIDTH, tokens::SETTINGS_HEIGHT),
            SettingsWindowState::default,
            view,
        )
    }
}

/// Build the settings window's view.
pub fn view(state: &SettingsWindowState, _cx: &mut Cx<SettingsWindowState>) -> El {
    col()
        .w_full()
        .h_full()
        .fill(tokens::SURFACE_BASE)
        .child(header(state))
        .child(components::hairline())
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(nav(state))
                .child(
                    el().w(tokens::SEPARATOR_HEIGHT)
                        .h_full()
                        .fill(tokens::HAIRLINE),
                )
                .child(content(state)),
        )
}

/// The 188 pt text-only navigation column.
fn nav(state: &SettingsWindowState) -> El {
    let mut column = col()
        .key("settings-nav")
        .w(tokens::SETTINGS_NAV_WIDTH)
        .h_full()
        .py(tokens::SETTINGS_NAV_PADDING_Y)
        .gap(tokens::SETTINGS_NAV_ITEM_GAP)
        .role("tablist")
        .label_static("Settings pages");
    for spec in pages::PAGE_SPECS {
        column = column.child(nav_item(state, spec.page, spec.title));
    }
    column
}

/// One text-only nav item with a 3 pt selected marker.
fn nav_item(state: &SettingsWindowState, page: Page, title: &'static str) -> El {
    let selected = state.page == page;
    row()
        .key(nav_key(page))
        .w_full()
        .h(tokens::SETTINGS_NAV_ROW_HEIGHT)
        .px(tokens::SETTINGS_NAV_PADDING_X)
        .gap(tokens::SETTINGS_NAV_MARKER_GAP)
        .items_center()
        .radius(tokens::SETTINGS_NAV_ITEM_RADIUS)
        .fill(tokens::TRANSPARENT)
        .hover(tokens::RAIL_HOVER)
        .role("tab")
        .label_static(title)
        .checked(selected)
        .focusable(true)
        .on_press(move |s: &mut SettingsWindowState| {
            s.select_page(page);
        })
        .child(
            el().w(tokens::SETTINGS_NAV_MARKER_WIDTH)
                .h(tokens::SETTINGS_NAV_MARKER_HEIGHT)
                .fill(if selected {
                    tokens::PILL_BONE
                } else {
                    tokens::TRANSPARENT
                }),
        )
        .child(
            text(title)
                .font(if selected {
                    tokens::SETTINGS_NAV_TEXT_SELECTED
                } else {
                    tokens::SETTINGS_NAV_TEXT
                })
                .color(if selected {
                    tokens::TEXT_PRIMARY
                } else {
                    tokens::TEXT_SECONDARY
                }),
        )
}

/// The scrolling content column. Search replaces the page body, not the nav.
fn content(state: &SettingsWindowState) -> El {
    let body = if state.query().is_empty() {
        pages::view(state)
    } else {
        search_results(state)
    };
    col()
        .key("settings-content")
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(
            col()
                .w_full()
                .max_w(tokens::SETTINGS_CONTENT_MAX_WIDTH)
                .padding(tokens::SETTINGS_CONTENT_PADDING)
                .gap(tokens::SETTINGS_CONTENT_TOP_GAP)
                .child(body),
        )
}

/// The ranked search results, the honest no-results state, or nothing.
fn search_results(state: &SettingsWindowState) -> El {
    let hits = search(state.query(), &state.search_index);
    let count = hits.len();
    let mut list = col()
        .key("settings-results")
        .w_full()
        .gap(tokens::SETTINGS_RESULT_GAP)
        .role("list")
        .label_static("Search results")
        .child(
            text(format!(
                "{count} setting{}",
                if count == 1 { "" } else { "s" }
            ))
            .font(tokens::CAPTION_TEXT)
            .color(tokens::TEXT_SECONDARY)
            .role("status"),
        );
    if hits.is_empty() {
        list = list.child(no_results(state));
    } else {
        for hit in hits {
            list = list.child(result_row(state, hit));
        }
    }
    list
}

/// One search result: title plus page breadcrumb.
fn result_row(state: &SettingsWindowState, hit: Hit) -> El {
    let highlighted = state.highlight == Some(hit.row) && state.page == hit.page;
    let page_title = pages::title(hit.page);
    row()
        .key(format!("settings-result-{}", hit.row))
        .w_full()
        .min_h(tokens::SETTINGS_ROW_HEIGHT)
        .px(tokens::SETTINGS_NAV_PADDING_X)
        .gap(tokens::SETTINGS_NAV_MARKER_GAP)
        .items_center()
        .radius(tokens::SETTINGS_NAV_ITEM_RADIUS)
        .fill(if highlighted {
            tokens::SURFACE_HOVER
        } else {
            tokens::TRANSPARENT
        })
        .hover(tokens::RAIL_HOVER)
        .role("button")
        .label(format!("{}, {page_title}", hit.title))
        .focusable(true)
        .on_press_tx(move |s: &mut SettingsWindowState, tx| {
            s.open_hit(hit, tx);
        })
        .child(
            col()
                .min_w(0.0)
                .gap(tokens::SETTINGS_RESULT_GAP)
                .child(
                    text(hit.title)
                        .font(tokens::SETTINGS_ROW_TITLE_TEXT)
                        .color(tokens::TEXT_PRIMARY),
                )
                .child(
                    text(page_title)
                        .font(tokens::CAPTION_TEXT)
                        .color(tokens::TEXT_SECONDARY),
                ),
        )
}

/// The no-results copy and its clear action.
fn no_results(state: &SettingsWindowState) -> El {
    let shown: String = state.query().chars().take(40).collect();
    col()
        .w_full()
        .gap(tokens::SETTINGS_RESULT_ACTION_GAP)
        .child(
            text(format!("No settings match \"{shown}\"."))
                .font(tokens::SETTINGS_ROW_TITLE_TEXT)
                .color(tokens::TEXT_PRIMARY)
                .role("status"),
        )
        .child(
            text("Try \"startup\", \"capture\", or \"delay\".")
                .font(tokens::SETTINGS_ROW_DESCRIPTION_TEXT)
                .color(tokens::TEXT_SECONDARY),
        )
        .child(
            el().key("settings-search-clear")
                .min_h(tokens::CONTROL_HEIGHT)
                .px(tokens::CONTROL_PADDING)
                .radius(tokens::CONTROL_RADIUS)
                .fill(tokens::SURFACE_RAISED)
                .hover(tokens::RAIL_HOVER)
                .role("button")
                .label_static("Clear search")
                .focusable(true)
                .on_press_tx(|s: &mut SettingsWindowState, tx| {
                    s.clear_search();
                    tx.focus("settings-search", true);
                })
                .child(
                    text("Clear search")
                        .font(tokens::PILL_TEXT)
                        .color(tokens::TEXT_PRIMARY),
                ),
        )
}
