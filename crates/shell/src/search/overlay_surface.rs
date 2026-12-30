//! Rune state, typed channels and effect execution for the HyperSearch overlay.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, SyncSender};
use std::time::Duration;

use openotch_platform::clipboard::ClipboardWrite;
use openotch_platform::focus::{FocusCommand, OverlayFocusId};
use openotch_platform::search::{IconRef, Revision, SearchActionCommand, SearchCommand};
use openotch_ui::rune::{Color, Key, KeyEvent, Pixels, TextEdit, Tx};
use openotch_ui::tokens;

use super::{
    FOCUS_GRACE_MS, HyperSearchEffects, HyperSearchEvent, HyperSearchState, INPUT_KEY, step,
};
use crate::Theme;
use crate::search::SearchKey;
use crate::search::map_key;
use crate::search::state::{SearchPane, SearchUiEffects, SearchUiEvent, SearchUiState};
use crate::search::surface::{QueryIds, SearchSurface};
use crate::search::view;
use crate::taskbar::{AppIconCache, SharedAppIconBook, ShellAction};

/// Most app-hit ids whose icons one HyperSearch surface ensures per update.
const MAX_OVERLAY_ICON_IDS: usize = 32;

/// Command sent from a bar surface to the live HyperSearch host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SearchOverlayCommand {
    /// Open the overlay on `display` (lowercased monitor name) with `seed`.
    Open {
        /// Lowercased monitor device name the bar surface draws on.
        display: String,
        /// Text from the bar field, usually empty.
        seed: String,
    },
}

/// A signal from the overlay Rune state back to the live host controller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HyperSearchHostSignal {
    /// Show the overlay owned by `owner`.
    Show {
        /// Stable focus owner id of the display overlay.
        owner: OverlayFocusId,
        /// Whether a keyboard entry point opened it.
        keyboard: bool,
    },
    /// Ask Rune to take keyboard focus for the overlay owned by `owner`.
    RequestKeys {
        /// Stable focus owner id of the display overlay.
        owner: OverlayFocusId,
    },
    /// Hide the overlay owned by `owner`.
    Hide {
        /// Stable focus owner id of the display overlay.
        owner: OverlayFocusId,
    },
    /// One-shot catalog refresh after Windows removed a package.
    RefreshAfterUninstall,
}

/// Channels the overlay Rune state uses to execute typed effects.
#[derive(Clone, Default)]
pub struct HyperSearchChannels {
    /// Query/corpus channel to the unified search worker.
    pub search_tx: Option<Sender<SearchCommand>>,
    /// Action channel to the search action worker.
    pub search_action_tx: Option<SyncSender<SearchActionCommand>>,
    /// Clipboard copy channel shared with the bar workers.
    pub clipboard_tx: Option<Sender<ClipboardWrite>>,
    /// Dock pin relay channel.
    pub pins_tx: Option<Sender<Vec<String>>>,
    /// Openotch Start pin relay channel.
    pub start_pins_tx: Option<Sender<Vec<String>>>,
    /// Native shell action channel (settings opener).
    pub shell_tx: Option<Sender<ShellAction>>,
    /// Shared focus broker command channel.
    pub focus_tx: Option<Sender<FocusCommand>>,
    /// Live host controller signal channel.
    pub host_tx: Option<Sender<HyperSearchHostSignal>>,
    /// Shared monotonic query id allocator.
    pub query_ids: Option<QueryIds>,
    /// Shared raw roster and catalog icon book.
    pub icon_book: Option<SharedAppIconBook>,
}

/// The Rune state of one HyperSearch overlay window.
pub struct HyperSearchSurface {
    /// Pure lifecycle machine.
    pub machine: HyperSearchState,
    /// Theme the overlay renders with.
    pub theme: Theme,
    /// Live accent for focus rings and selection.
    pub accent: Color,
    /// Editable query field model.
    pub input: TextEdit,
    /// Stable focus owner id of this overlay.
    pub overlay_id: OverlayFocusId,
    /// Typed channels executed by effects.
    pub channels: HyperSearchChannels,
    /// Armed one-shot grace timer: `(session, deadline_secs)`.
    pub grace: Option<(u64, f64)>,
    /// Shared `extras.quick_commands` gate updated at runtime by the host.
    pub quick_commands: Arc<AtomicBool>,
    /// Headless fixture wallpaper blur sigma; live runs keep `0.0`.
    ///
    /// Headless scenes set it through [`Self::set_fixture_wallpaper`] so the
    /// overlay draws the in-window fixture wallpaper behind the panel and
    /// glass surfaces frost it; live overlays leave it zero and draw no
    /// wallpaper.
    pub fixture_glass_blur: f32,
    /// Explicit native host-glass override; live views scope the real answer.
    pub native_glass: bool,
    empty: SearchUiState,
    icon_cache: AppIconCache,
}

impl Default for HyperSearchSurface {
    fn default() -> Self {
        Self {
            machine: HyperSearchState::default(),
            theme: Theme::Ios,
            accent: tokens::ACCENT_CYAN,
            input: TextEdit::default(),
            overlay_id: OverlayFocusId(0),
            channels: HyperSearchChannels::default(),
            grace: None,
            quick_commands: Arc::new(AtomicBool::new(false)),
            fixture_glass_blur: 0.0,
            native_glass: false,
            empty: SearchUiState::default(),
            icon_cache: AppIconCache::default(),
        }
    }
}

impl HyperSearchSurface {
    /// Build a deterministic scene surface from an already-built machine state.
    #[must_use]
    pub fn fixture(machine: HyperSearchState, theme: Theme, accent: Color) -> Self {
        let input = TextEdit::new(
            machine
                .search()
                .map_or_else(String::new, |ui| ui.query.clone()),
        );
        Self {
            machine,
            theme,
            accent,
            input,
            ..Self::default()
        }
    }

    /// The headless fixture blur sigma; zero in live runs.
    #[must_use]
    pub fn fixture_glass(&self) -> f32 {
        self.fixture_glass_blur
    }

    /// Whether host Glass is available for this overlay build.
    ///
    /// True for an explicit scene/test override or the live capability scoped
    /// by [`crate::glass::glass_native`] while the view builds.
    #[must_use]
    pub fn native_glass_available(&self) -> bool {
        self.native_glass || crate::glass::current_native_glass()
    }

    /// Opt this surface into the headless fixture wallpaper with `blur` sigma.
    pub fn set_fixture_wallpaper(&mut self, blur: f32) {
        self.fixture_glass_blur = if blur.is_finite() { blur.max(0.0) } else { 0.0 };
        self.native_glass = false;
    }

    /// Builder form of [`Self::set_fixture_wallpaper`].
    #[must_use]
    pub fn with_fixture_wallpaper(mut self, blur: f32) -> Self {
        self.set_fixture_wallpaper(blur);
        self
    }

    /// Replace the live theme and accent without resetting the open search.
    ///
    /// Returns `true` when either value changed. The view derives its tokens
    /// from these fields on every frame, so the next commit repaints the
    /// overlay with the resolved bar appearance while query, results and focus
    /// stay untouched.
    pub fn set_appearance(&mut self, theme: Theme, accent: Color) -> bool {
        let changed = self.theme != theme || self.accent != accent;
        self.theme = theme;
        self.accent = accent;
        changed
    }

    fn send_focus(&self, command: FocusCommand) {
        if let Some(tx) = &self.channels.focus_tx {
            // A stopped focus worker cannot ack; the caller finishes the close.
            let _ = tx.send(command);
        }
    }

    fn signal(&self, signal: HyperSearchHostSignal) {
        if let Some(tx) = &self.channels.host_tx {
            // A stopped host can no longer show or hide this overlay.
            let _ = tx.send(signal);
        }
    }

    fn set_notice(&mut self, notice: &str) -> bool {
        let Some(ui) = self.machine.search_mut() else {
            return false;
        };
        if ui.notice.as_deref() == Some(notice) {
            return false;
        }
        ui.notice = Some(notice.to_owned());
        true
    }

    fn set_unavailable(&mut self, reason: &str) -> bool {
        let Some(ui) = self.machine.search_mut() else {
            return false;
        };
        ui.set_unavailable(reason);
        true
    }

    /// Ensure uploaded pixels for the bounded app hits in the current snapshot.
    ///
    /// Called on open and whenever a search snapshot applies; already cached
    /// ids re-use their pixel handle and never upload again.
    pub(crate) fn ensure_hit_icons(&mut self) -> usize {
        let Some(handle) = self.channels.icon_book.as_ref().map(Arc::clone) else {
            return 0;
        };
        let mut ids: Vec<openotch_platform::search::AppId> = Vec::new();
        if let Some(ui) = self.machine.search()
            && let Some(snapshot) = &ui.snapshot
        {
            'hits: for section in &snapshot.sections {
                for hit in &section.hits {
                    if let IconRef::App(id) = &hit.icon {
                        if ids.len() >= MAX_OVERLAY_ICON_IDS {
                            break 'hits;
                        }
                        ids.push(id.clone());
                    }
                }
            }
        }
        if ids.is_empty() {
            return 0;
        }
        let book = crate::taskbar::lock_icon_book(&handle);
        self.icon_cache.ensure(&book, ids.iter())
    }

    /// Re-sync the quick-command row against the current gate and query.
    fn sync_quick_commands(&mut self, select_quick: bool) -> bool {
        let enabled = self.quick_commands.load(Ordering::Acquire);
        let Some(ui) = self.machine.search_mut() else {
            return false;
        };
        crate::search::commands::sync_quick_command(ui, enabled, select_quick)
    }

    /// Set the quick-command gate and re-sync the visible row immediately.
    ///
    /// Used by headless scenes and tests; the live host shares the same
    /// `AtomicBool` so runtime settings updates arrive without a restart.
    pub fn set_quick_commands(&mut self, enabled: bool) -> bool {
        self.quick_commands.store(enabled, Ordering::Release);
        self.sync_quick_commands(enabled)
    }

    /// Apply one event to the machine and execute its effects.
    pub fn apply_event(&mut self, event: HyperSearchEvent, tx: &mut Tx) -> bool {
        let refresh_icons = matches!(
            &event,
            HyperSearchEvent::HotkeyPressed { .. }
                | HyperSearchEvent::OpenFromBar { .. }
                | HyperSearchEvent::FocusGained
                | HyperSearchEvent::Search(SearchUiEvent::Snapshot(_))
        );
        let select_quick = matches!(
            &event,
            HyperSearchEvent::HotkeyPressed { .. }
                | HyperSearchEvent::OpenFromBar { .. }
                | HyperSearchEvent::Search(
                    SearchUiEvent::Snapshot(_) | SearchUiEvent::EditQuery(_)
                )
        );
        let previous = self.machine.clone();
        let (next, effects) = step(previous.clone(), event);
        self.machine = next;
        let mut changed = self.machine != previous;
        changed |= self.run_effects(effects, Some(tx));
        if let Some(ui) = self.machine.search()
            && self.input.text != ui.query
        {
            self.input.replace_text(ui.query.clone());
            changed = true;
        }
        changed |= self.sync_quick_commands(select_quick);
        if refresh_icons && self.machine.is_visible() {
            changed |= self.ensure_hit_icons() > 0;
        }
        changed
    }

    fn run_effects(&mut self, effects: Vec<HyperSearchEffects>, mut tx: Option<&mut Tx>) -> bool {
        let mut changed = false;
        let mut queue = effects;
        let mut rounds = 0u8;
        while !queue.is_empty() && rounds < 4 {
            rounds += 1;
            let mut follow = Vec::new();
            for effect in queue {
                match effect {
                    HyperSearchEffects::FocusInput => {
                        // Focus arrived before the one-shot grace timer fired;
                        // the timer is no longer needed.
                        self.grace = None;
                        if let Some(tx) = tx.as_deref_mut() {
                            let key = if self.search_ui().confirm_uninstall.is_some() {
                                crate::search::CONFIRM_NO_KEY
                            } else {
                                INPUT_KEY
                            };
                            tx.focus(key, false);
                            changed = true;
                        }
                    }
                    HyperSearchEffects::Show { keyboard, .. } => {
                        self.signal(HyperSearchHostSignal::Show {
                            owner: self.overlay_id,
                            keyboard,
                        });
                    }
                    HyperSearchEffects::RequestKeys => {
                        self.signal(HyperSearchHostSignal::RequestKeys {
                            owner: self.overlay_id,
                        });
                    }
                    HyperSearchEffects::Hide => {
                        self.grace = None;
                        self.icon_cache.clear();
                        self.signal(HyperSearchHostSignal::Hide {
                            owner: self.overlay_id,
                        });
                    }
                    HyperSearchEffects::ArmFocus => {
                        self.send_focus(FocusCommand::Arm {
                            owner: self.overlay_id,
                        });
                    }
                    HyperSearchEffects::StartGraceTimer { session } => {
                        if let Some(tx) = tx.as_deref_mut() {
                            let deadline = tx.clock() + (FOCUS_GRACE_MS as f64) / 1000.0;
                            self.grace = Some((session, deadline));
                            tx.wake_after(Duration::from_millis(FOCUS_GRACE_MS));
                            changed = true;
                        }
                    }
                    HyperSearchEffects::ReleaseFocus => {
                        let sent = self.channels.focus_tx.as_ref().is_some_and(|focus| {
                            focus
                                .send(FocusCommand::Release {
                                    owner: self.overlay_id,
                                })
                                .is_ok()
                        });
                        if !sent {
                            // No focus broker can acknowledge: finish the close
                            // so the overlay never stays stuck in Closing.
                            let (next, more) = step(
                                self.machine.clone(),
                                HyperSearchEvent::Released { restored: false },
                            );
                            let before = self.machine.clone();
                            self.machine = next;
                            changed |= self.machine != before;
                            follow.extend(more);
                        }
                    }
                    HyperSearchEffects::HandOffFocus => {
                        self.send_focus(FocusCommand::HandOff {
                            owner: self.overlay_id,
                        });
                    }
                    HyperSearchEffects::Search(effect) => {
                        changed |= self.execute_search_effect(effect);
                    }
                }
            }
            queue = follow;
        }
        changed
    }

    fn execute_search_effect(&mut self, effect: SearchUiEffects) -> bool {
        match effect {
            SearchUiEffects::SendQuery(mut query) => {
                if let Some(ids) = &self.channels.query_ids {
                    let real = ids.next();
                    query.request = real;
                    if let Some(ui) = self.machine.search_mut() {
                        ui.request_id = real;
                        ui.last_revision = Revision(0);
                    }
                }
                if let Some(tx) = &self.channels.search_tx {
                    if tx.send(SearchCommand::Query(query)).is_err() {
                        self.set_unavailable("The search worker has stopped");
                        return true;
                    }
                } else {
                    self.set_unavailable("Search is unavailable in this run");
                    return true;
                }
                false
            }
            SearchUiEffects::ExecuteAction { request, .. } => {
                if let Some(tx) = &self.channels.search_action_tx {
                    if tx.try_send(SearchActionCommand::Execute(request)).is_err() {
                        if let Some(ui) = self.machine.search_mut() {
                            ui.pending_action = None;
                        }
                        self.set_notice("The search action worker is unavailable");
                        return true;
                    }
                } else {
                    if let Some(ui) = self.machine.search_mut() {
                        ui.pending_action = None;
                    }
                    self.set_notice("Search actions are unavailable in this run");
                    return true;
                }
                false
            }
            SearchUiEffects::PinToDock { .. } => {
                let Some(tx) = self.channels.pins_tx.clone() else {
                    return self.set_notice("Pinned apps cannot be saved in this run");
                };
                let (ids, app_ids) = match self.machine.search() {
                    Some(ui) => (
                        ui.pinned
                            .iter()
                            .map(|id| id.as_str().to_owned())
                            .collect::<Vec<_>>(),
                        ui.pinned.clone(),
                    ),
                    None => (Vec::new(), Vec::new()),
                };
                let saved = tx.send(ids).is_ok();
                if let Some(search_tx) = self.channels.search_tx.clone() {
                    // Keep the shared corpus's pinned set in step with the relay.
                    let _ = search_tx.send(SearchCommand::SetPinnedApps(app_ids));
                }
                if !saved {
                    return self.set_notice("Pinned apps could not be saved");
                }
                false
            }
            SearchUiEffects::PinToStart { app_id, pinned } => {
                let Some(tx) = self.channels.start_pins_tx.clone() else {
                    return self.set_notice("Start pins cannot be saved in this run");
                };
                let mut ids: Vec<String> = match self.machine.search() {
                    Some(ui) => ui
                        .start_pinned
                        .iter()
                        .map(|id| id.as_str().to_owned())
                        .collect(),
                    None => Vec::new(),
                };
                if pinned {
                    if !ids.iter().any(|id| id == app_id.as_str()) {
                        ids.push(app_id.as_str().to_owned());
                    }
                } else {
                    ids.retain(|id| id != app_id.as_str());
                }
                if tx.send(ids).is_err() {
                    return self.set_notice("Start pins could not be saved");
                }
                false
            }
            SearchUiEffects::CopyPath(path) => {
                let quick_result = self
                    .machine
                    .search()
                    .and_then(|ui| ui.selected_hit())
                    .is_some_and(|hit| {
                        crate::search::commands::is_copy_quick_command_id(hit.id.as_str())
                    });
                let notice = match &self.channels.clipboard_tx {
                    Some(tx) if tx.send(ClipboardWrite::Text(path)).is_ok() => {
                        String::from(if quick_result {
                            "Result copied"
                        } else {
                            "Path copied"
                        })
                    }
                    Some(_) => String::from("The clipboard worker has stopped"),
                    None => String::from(if quick_result {
                        "Copy result is unavailable in this run"
                    } else {
                        "Copy path is unavailable in this run"
                    }),
                };
                self.set_notice(&notice);
                true
            }
            SearchUiEffects::OpenSettings { .. } => {
                if let Some(tx) = &self.channels.shell_tx {
                    if tx.send(ShellAction::OpenSettings).is_err() {
                        self.set_notice("Settings are unavailable in this run");
                        return true;
                    }
                } else {
                    self.set_notice("Settings are unavailable in this run");
                    return true;
                }
                false
            }
            SearchUiEffects::RefreshAfterUninstall => {
                if let Some(tx) = &self.channels.search_tx {
                    // Best effort: the host refreshes the catalog feed too.
                    let _ = tx.send(SearchCommand::RefreshAux);
                }
                if let Some(host) = &self.channels.host_tx {
                    let _ = host.send(HyperSearchHostSignal::RefreshAfterUninstall);
                }
                false
            }
            SearchUiEffects::Select(_) | SearchUiEffects::CloseSurface => false,
        }
    }

    /// Click on the unfocused hint (or panel): open the editable field.
    pub fn enter_focused(&mut self, tx: &mut Tx) {
        let _ = self.apply_event(HyperSearchEvent::FocusGained, tx);
    }

    /// Show or clear one honest service notice while the overlay is open.
    pub fn apply_service_notice(&mut self, notice: &str) -> bool {
        self.set_notice(notice)
    }

    /// Record an honest failure when the host could not create or show this overlay.
    ///
    /// The notice lands on the opening or open overlay and returns whether it
    /// changed; a closed surface has nowhere to show it and returns `false`,
    /// so the host reports that case on the bar through
    /// `BarState::report_search_overlay_failure` instead.
    pub fn open_failed(&mut self, reason: &str) -> bool {
        let reason = reason.trim();
        let notice = if reason.is_empty() {
            "HyperSearch could not open"
        } else {
            reason
        };
        self.set_notice(notice)
    }
}

impl SearchSurface for HyperSearchSurface {
    fn search_ui(&self) -> &SearchUiState {
        self.machine.search().unwrap_or(&self.empty)
    }

    fn app_icon(&self, id: &openotch_platform::search::AppId) -> Option<&Pixels> {
        self.icon_cache.get(id)
    }

    fn apply_surface_event(&mut self, event: SearchUiEvent) {
        let snapshot_arrived = matches!(event, SearchUiEvent::Snapshot(_));
        let select_quick = matches!(
            event,
            SearchUiEvent::Snapshot(_) | SearchUiEvent::EditQuery(_)
        );
        let (next, effects) = step(self.machine.clone(), HyperSearchEvent::Search(event));
        self.machine = next;
        let _ = self.run_effects(effects, None);
        let _ = self.sync_quick_commands(select_quick);
        if snapshot_arrived && self.machine.is_visible() {
            let _ = self.ensure_hit_icons();
        }
    }
}

/// Rune's `on_focus` callback for one HyperSearch overlay.
pub fn hypersearch_focus(state: &mut HyperSearchSurface, focused: bool, tx: &mut Tx) {
    if focused {
        let _ = state.apply_event(HyperSearchEvent::FocusGained, tx);
        state.send_focus(FocusCommand::OverlayFocused {
            owner: state.overlay_id,
        });
    } else {
        let _ = state.apply_event(HyperSearchEvent::FocusLost, tx);
        state.send_focus(FocusCommand::OverlayBlurred {
            owner: state.overlay_id,
        });
    }
}

/// One-shot timer poll: fires the grace timer once at its deadline.
pub fn hypersearch_poll(state: &mut HyperSearchSurface, t: f64, tx: &mut Tx) -> bool {
    let Some((session, deadline)) = state.grace else {
        return false;
    };
    if t < deadline {
        return false;
    }
    state.grace = None;
    state.apply_event(HyperSearchEvent::GraceTimer { session }, tx)
}

fn is_action_pane_key(key: &Key) -> bool {
    matches!(key, Key::Up | Key::Down | Key::Enter | Key::Tab)
        || matches!(key, Key::Text(text) if text == " ")
}

/// Root key preview for the HyperSearch overlay: Escape closes, and the
/// action pane owns Up/Down/Enter/Tab/Space while it is focused.
pub fn hypersearch_key_preview(
    state: &mut HyperSearchSurface,
    event: &KeyEvent,
    tx: &mut Tx,
) -> bool {
    if state.search_ui().confirm_uninstall.is_some() {
        if let Some(ui_event) = crate::search::confirm_event(event, state.search_ui()) {
            let _ = state.apply_event(HyperSearchEvent::Search(ui_event), tx);
        }
        return true;
    }
    if event.key == Key::Escape {
        if state.machine.is_closed() {
            return false;
        }
        let _ = state.apply_event(HyperSearchEvent::Escape, tx);
        return true;
    }
    let (pane, visible) = match &state.machine {
        HyperSearchState::Open { pane, .. } => (*pane, true),
        HyperSearchState::Opening { search, .. } => (search.pane, true),
        HyperSearchState::Closed { .. } | HyperSearchState::Closing { .. } => {
            (SearchPane::Results, false)
        }
    };
    if !visible || pane != SearchPane::Actions || !is_action_pane_key(&event.key) {
        return false;
    }
    match map_key(event, pane) {
        SearchKey::Event(ui) => {
            let _ = state.apply_event(HyperSearchEvent::Search(ui), tx);
            if let Some(key) = view::selected_scroll_key_for(&*state) {
                tx.scroll_into_view(key);
            }
            true
        }
        SearchKey::Consumed => true,
        SearchKey::Ignore => false,
    }
}

pub(super) fn overlay_input_key(
    state: &mut HyperSearchSurface,
    event: &KeyEvent,
    tx: &mut Tx,
) -> bool {
    if state.search_ui().confirm_uninstall.is_some() {
        if let Some(ui_event) = crate::search::confirm_event(event, state.search_ui()) {
            let _ = state.apply_event(HyperSearchEvent::Search(ui_event), tx);
        }
        return true;
    }
    let pane = state.search_ui().pane;
    match map_key(event, pane) {
        SearchKey::Event(ui) => {
            let _ = state.apply_event(HyperSearchEvent::Search(ui), tx);
            if let Some(key) = view::selected_scroll_key_for(&*state) {
                tx.scroll_into_view(key);
            }
            true
        }
        SearchKey::Consumed => true,
        SearchKey::Ignore => false,
    }
}
