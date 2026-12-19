//! Pure search UI state machine shared by Start search and HyperSearch.
//!
//! `step` owns query request ids, the late-snapshot guard, selection retention
//! by hit id, pane focus, action availability, the uninstall confirmation
//! dialog and typed effects. It performs no I/O and never sends a message.

use openotch_platform::search::{
    ActionEntry, ActionId, ActionProgress, ActionResult, ActionTarget, AppId, DEFAULT_FILE_LIMIT,
    HitId, QueryId, Revision, SearchAction, SearchActionEvent, SearchActionKind,
    SearchActionRequest, SearchHit, SearchQuery, SearchScope, SearchSnapshot, UninstallVia,
};

use super::actions;

/// The lifecycle phase of the shared search surface.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum SearchPhase {
    /// No query has been issued yet.
    #[default]
    Idle,
    /// A newer query is in flight; the previous snapshot may still be shown.
    Loading,
    /// The latest accepted snapshot is ready.
    Ready,
    /// The search service could not serve this surface; no fallback hits exist.
    Unavailable {
        /// Human-readable reason shown as "Search is unavailable: ...".
        reason: String,
    },
}

impl SearchPhase {
    /// Whether the service is unavailable.
    #[must_use]
    pub fn is_unavailable(&self) -> bool {
        matches!(self, Self::Unavailable { .. })
    }

    /// The unavailable reason, when the service failed.
    #[must_use]
    pub fn unavailable_reason(&self) -> Option<&str> {
        match self {
            Self::Unavailable { reason } => Some(reason),
            Self::Idle | Self::Loading | Self::Ready => None,
        }
    }
}

/// Which pane owns keyboard focus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SearchPane {
    /// Results list focus.
    #[default]
    Results,
    /// Action pane focus.
    Actions,
}

/// Which confirmation dialog button owns focus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConfirmButton {
    /// Safe default: closes the popup without doing anything.
    #[default]
    No,
    /// Confirms the uninstall action.
    Yes,
}

impl ConfirmButton {
    /// Move focus between the two buttons, clamped at the ends.
    #[must_use]
    pub const fn moved(self, delta: isize) -> Self {
        match (self, delta) {
            (Self::No, delta) if delta > 0 => Self::Yes,
            (Self::Yes, delta) if delta < 0 => Self::No,
            (current, _) => current,
        }
    }
}

/// An open "Uninstall <name>?" confirmation dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfirmUninstall {
    /// Hit the dialog belongs to.
    pub hit_id: HitId,
    /// App display name shown in the title and notices.
    pub name: String,
    /// Focused button; No starts focused.
    pub focus: ConfirmButton,
}

/// An action sent to the worker and awaiting completion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingAction {
    /// Hit the action belongs to.
    pub hit_id: HitId,
    /// Action kind awaiting completion.
    pub action: SearchActionKind,
    /// Monotonic worker action id.
    pub id: ActionId,
    /// Last bounded progress percentage for an in-flight uninstall, when known.
    pub progress: Option<u8>,
}

/// The complete search surface state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchUiState {
    /// Idle, loading, ready or unavailable.
    pub phase: SearchPhase,
    /// Raw user query text, matching the editable field.
    pub query: String,
    /// Latest accepted snapshot, if any.
    pub snapshot: Option<SearchSnapshot>,
    /// Selected hit identity, retained across snapshots by id.
    pub selected: Option<HitId>,
    /// Which pane owns keyboard focus.
    pub pane: SearchPane,
    /// Focused action row while the action pane owns focus.
    pub action_focus: Option<SearchActionKind>,
    /// In-flight action, if any.
    pub pending_action: Option<PendingAction>,
    /// Open uninstall confirmation dialog, if any.
    pub confirm_uninstall: Option<ConfirmUninstall>,
    /// Last honest notice or action failure shown in the results surface.
    pub notice: Option<String>,
    /// Latest issued query request id.
    pub request_id: QueryId,
    /// Revision of the latest accepted snapshot.
    pub last_revision: Revision,
    /// Surface scope; Start search is always `Start`.
    pub scope: SearchScope,
    /// Requested files limit.
    pub file_limit: u8,
    /// Next monotonic action id.
    pub next_action_id: u64,
    /// Dock-pinned app ids mirrored for the pinned indicator.
    pub pinned: Vec<AppId>,
    /// Openotch Start-pinned app ids mirrored from the persisted list.
    pub start_pinned: Vec<AppId>,
}

impl Default for SearchUiState {
    fn default() -> Self {
        Self {
            phase: SearchPhase::Idle,
            query: String::new(),
            snapshot: None,
            selected: None,
            pane: SearchPane::Results,
            action_focus: None,
            pending_action: None,
            confirm_uninstall: None,
            notice: None,
            request_id: QueryId(0),
            last_revision: Revision(0),
            scope: SearchScope::Start,
            file_limit: DEFAULT_FILE_LIMIT,
            next_action_id: 0,
            pinned: Vec::new(),
            start_pinned: Vec::new(),
        }
    }
}

/// One input or service event for the search surface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SearchUiEvent {
    /// Reset the surface for a scope (Start always resets to `SearchScope::Start`).
    ResetForScope(SearchScope),
    /// The search field text changed.
    EditQuery(String),
    /// Move the result selection by rows, crossing section boundaries.
    Move(isize),
    /// Move the action-pane focus, skipping disabled rows.
    MoveAction(isize),
    /// Tab/Shift+Tab toggles focus between results and actions.
    TogglePane,
    /// Switch directly to one pane (the toggled pane's Back target).
    SetPane(SearchPane),
    /// Enter: run the primary action or the focused action row.
    Activate,
    /// Ctrl+Enter: reveal the selected file, folder or desktop app.
    Reveal,
    /// Ctrl+Shift+Enter: run the selected target as administrator.
    RunAsAdmin,
    /// Move confirmation dialog focus between No and Yes.
    ConfirmMove(isize),
    /// Cancel the confirmation dialog only; the surface stays open.
    ConfirmCancel,
    /// Confirm the uninstall shown in the dialog.
    ConfirmYes,
    /// Select one hit by id (pointer hover/click).
    SelectHit(HitId),
    /// Click one action row.
    SelectAction(SearchActionKind),
    /// A worker snapshot arrived.
    Snapshot(SearchSnapshot),
    /// The search service failed or is not attached.
    ServiceUnavailable(String),
    /// Replace the mirrored Start-pinned app ids with the delivered list.
    SetStartPinned(Vec<AppId>),
    /// An action worker progress event arrived.
    ActionProgress {
        /// Echoed action id.
        id: ActionId,
        /// Echoed action kind.
        action: SearchActionKind,
        /// Bounded uninstall percentage, when reported.
        progress: Option<u8>,
    },
    /// An action worker result arrived.
    ActionFinished {
        /// Echoed action id.
        id: ActionId,
        /// Echoed action kind.
        action: SearchActionKind,
        /// Outcome.
        result: ActionResult,
    },
}

/// One typed effect produced by [`step`]; the shell executes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SearchUiEffects {
    /// Send this query to the search worker.
    SendQuery(SearchQuery),
    /// Execute an action through the search action worker.
    ExecuteAction {
        /// Owning hit identity.
        hit_id: HitId,
        /// Validated action request carrying a monotonic action id.
        request: SearchActionRequest,
    },
    /// Toggle an app pin through the existing dock pins relay.
    PinToDock {
        /// App identity to pin or unpin.
        app_id: AppId,
        /// Desired pinned state after the toggle.
        pinned: bool,
    },
    /// Toggle an app in the persisted Openotch Start pin list.
    PinToStart {
        /// App identity to pin or unpin.
        app_id: AppId,
        /// Desired pinned state after the toggle.
        pinned: bool,
    },
    /// Copy this path through the clipboard worker.
    CopyPath(String),
    /// Ask the host to open the settings window.
    OpenSettings {
        /// Page key.
        page: String,
        /// Row key.
        row: String,
    },
    /// One-shot catalog/search refresh after Windows removed a package.
    RefreshAfterUninstall,
    /// Selection moved to this hit (scrolling/announcing).
    Select(HitId),
    /// Close the owning surface (Start/Search panel).
    CloseSurface,
}

impl SearchUiState {
    /// Build a ready headless fixture state from an engine snapshot.
    #[must_use]
    pub fn fixture(query: impl Into<String>, mut snapshot: SearchSnapshot) -> Self {
        let selected = first_hit_id(&snapshot);
        let request_id = snapshot.request;
        let last_revision = snapshot.revision;
        snapshot.request = request_id;
        Self {
            phase: SearchPhase::Ready,
            query: query.into(),
            snapshot: Some(snapshot),
            selected,
            request_id,
            last_revision,
            ..Self::default()
        }
    }

    /// Build an unavailable state with an honest reason and no fallback hits.
    #[must_use]
    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self {
            phase: SearchPhase::Unavailable {
                reason: reason.into(),
            },
            ..Self::default()
        }
    }

    /// Whether the state currently has a snapshot with at least one hit.
    #[must_use]
    pub fn has_hits(&self) -> bool {
        self.hit_count() > 0
    }

    /// Total hit count across every section.
    #[must_use]
    pub fn hit_count(&self) -> usize {
        self.snapshot.as_ref().map_or(0, |snapshot| {
            snapshot
                .sections
                .iter()
                .map(|section| section.hits.len())
                .sum()
        })
    }

    /// Every hit in section display order.
    pub fn hits(&self) -> impl Iterator<Item = &SearchHit> {
        self.snapshot.iter().flat_map(|snapshot| {
            snapshot
                .sections
                .iter()
                .flat_map(|section| section.hits.iter())
        })
    }

    /// Find one hit by stable id.
    #[must_use]
    pub fn hit(&self, id: &HitId) -> Option<&SearchHit> {
        self.hits().find(|hit| &hit.id == id)
    }

    /// The selected hit, when the selected id still exists in the snapshot.
    #[must_use]
    pub fn selected_hit(&self) -> Option<&SearchHit> {
        self.selected.as_ref().and_then(|id| self.hit(id))
    }

    /// The selected hit's flattened index across sections.
    #[must_use]
    pub fn selected_index(&self) -> Option<usize> {
        let id = self.selected.as_ref()?;
        self.hits().position(|hit| &hit.id == id)
    }

    /// The normalized action rows for the selected hit.
    #[must_use]
    pub fn selected_actions(&self) -> Vec<ActionEntry> {
        self.selected_hit()
            .map(actions::normalized_actions)
            .unwrap_or_default()
    }

    /// Whether `app_id` is currently pinned in the mirrored pin set.
    #[must_use]
    pub fn is_pinned(&self, app_id: &AppId) -> bool {
        self.pinned.iter().any(|pinned| pinned == app_id)
    }

    /// Replace the mirrored pinned app ids from persisted pins.
    pub fn set_pinned_ids(&mut self, ids: &[AppId]) {
        self.pinned.clear();
        for id in ids {
            if !self.pinned.iter().any(|existing| existing == id) {
                self.pinned.push(id.clone());
            }
        }
    }

    /// Mirror one pin state change.
    pub fn set_pinned_app(&mut self, id: &AppId, pinned: bool) {
        if pinned {
            if !self.is_pinned(id) {
                self.pinned.push(id.clone());
            }
        } else {
            self.pinned.retain(|existing| existing != id);
        }
    }

    /// Whether `app_id` is currently pinned to Openotch Start.
    #[must_use]
    pub fn is_start_pinned(&self, app_id: &AppId) -> bool {
        self.start_pinned.iter().any(|pinned| pinned == app_id)
    }

    /// Replace the mirrored Start-pinned app ids from the persisted list.
    ///
    /// Returns whether the mirrored list changed; duplicates are dropped while
    /// order is preserved, so a repeated delivery is a no-op.
    pub fn set_start_pinned_ids(&mut self, ids: &[AppId]) -> bool {
        let mut next: Vec<AppId> = Vec::with_capacity(ids.len());
        for id in ids {
            if !next.iter().any(|existing| existing == id) {
                next.push(id.clone());
            }
        }
        if next == self.start_pinned {
            return false;
        }
        self.start_pinned = next;
        true
    }

    /// Mirror one Start pin state change.
    pub fn set_start_pinned_app(&mut self, id: &AppId, pinned: bool) {
        if pinned {
            if !self.is_start_pinned(id) {
                self.start_pinned.push(id.clone());
            }
        } else {
            self.start_pinned.retain(|existing| existing != id);
        }
    }

    /// Apply one mode/scope reset before a surface opens.
    pub fn reset_for_scope(&mut self, scope: SearchScope) {
        if self.scope != scope {
            self.scope = scope;
            self.snapshot = None;
            self.selected = None;
            self.phase = SearchPhase::Idle;
            self.last_revision = Revision(0);
        }
        self.pane = SearchPane::Results;
        self.action_focus = None;
        self.pending_action = None;
        self.confirm_uninstall = None;
        self.notice = None;
    }

    /// Clear visible results when the surface closes, keeping monotonic ids.
    pub fn clear_for_close(&mut self) {
        self.phase = SearchPhase::Idle;
        self.query.clear();
        self.snapshot = None;
        self.selected = None;
        self.pane = SearchPane::Results;
        self.action_focus = None;
        self.pending_action = None;
        self.confirm_uninstall = None;
        self.notice = None;
        self.last_revision = Revision(0);
    }

    /// Show the honest unavailable state without any fallback hits.
    pub fn set_unavailable(&mut self, reason: impl Into<String>) {
        self.phase = SearchPhase::Unavailable {
            reason: reason.into(),
        };
        self.snapshot = None;
        self.selected = None;
        self.pane = SearchPane::Results;
        self.action_focus = None;
        self.pending_action = None;
        self.confirm_uninstall = None;
    }
}

fn first_hit_id(snapshot: &SearchSnapshot) -> Option<HitId> {
    snapshot
        .sections
        .iter()
        .flat_map(|section| section.hits.iter())
        .next()
        .map(|hit| hit.id.clone())
}

fn worker_action(kind: SearchActionKind, target: &ActionTarget) -> Option<SearchAction> {
    match kind {
        SearchActionKind::Open => Some(if matches!(target, ActionTarget::Web { .. }) {
            SearchAction::WebSearch
        } else {
            SearchAction::Open
        }),
        SearchActionKind::RunAsAdmin => Some(SearchAction::RunAsAdmin),
        SearchActionKind::Reveal => Some(SearchAction::Reveal),
        SearchActionKind::Uninstall => Some(SearchAction::Uninstall),
        SearchActionKind::PinToStart | SearchActionKind::PinToDock | SearchActionKind::CopyPath => {
            None
        }
    }
}

/// Map the action worker enum back to the hit action kind.
#[must_use]
pub const fn worker_action_kind(action: SearchAction) -> SearchActionKind {
    match action {
        SearchAction::Open | SearchAction::WebSearch => SearchActionKind::Open,
        SearchAction::RunAsAdmin => SearchActionKind::RunAsAdmin,
        SearchAction::Reveal => SearchActionKind::Reveal,
        SearchAction::Uninstall => SearchActionKind::Uninstall,
        SearchAction::CopyPath => SearchActionKind::CopyPath,
        SearchAction::PinToStart => SearchActionKind::PinToStart,
    }
}

/// Convert one action worker event into a search UI event.
#[must_use]
pub fn action_event(event: SearchActionEvent) -> SearchUiEvent {
    match event {
        SearchActionEvent::Progress {
            id,
            action,
            progress: ActionProgress::Uninstall { percent },
        } => SearchUiEvent::ActionProgress {
            id,
            action: worker_action_kind(action),
            progress: percent,
        },
        SearchActionEvent::Finished { id, action, result } => SearchUiEvent::ActionFinished {
            id,
            action: worker_action_kind(action),
            result,
        },
    }
}

/// Apply one event purely, returning the next state and typed effects.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn step(state: SearchUiState, event: SearchUiEvent) -> (SearchUiState, Vec<SearchUiEffects>) {
    let mut next = state.clone();
    let mut effects = Vec::new();
    if next.confirm_uninstall.is_some()
        && matches!(
            &event,
            SearchUiEvent::EditQuery(_)
                | SearchUiEvent::Move(_)
                | SearchUiEvent::MoveAction(_)
                | SearchUiEvent::TogglePane
                | SearchUiEvent::SetPane(_)
                | SearchUiEvent::Activate
                | SearchUiEvent::Reveal
                | SearchUiEvent::RunAsAdmin
                | SearchUiEvent::SelectHit(_)
                | SearchUiEvent::SelectAction(_)
        )
    {
        return (state, effects);
    }
    match event {
        SearchUiEvent::ResetForScope(scope) => {
            next.reset_for_scope(scope);
        }
        SearchUiEvent::EditQuery(text) => {
            if next.query == text {
                return (state, effects);
            }
            next.query = text.clone();
            next.request_id = QueryId(next.request_id.0.saturating_add(1));
            if next.request_id.0 == 0 {
                next.request_id = QueryId(1);
            }
            next.phase = SearchPhase::Loading;
            next.last_revision = Revision(0);
            next.pane = SearchPane::Results;
            next.action_focus = None;
            next.pending_action = None;
            next.notice = None;
            effects.push(SearchUiEffects::SendQuery(SearchQuery {
                request: next.request_id,
                text: next.query.clone(),
                scope: next.scope,
                file_limit: next.file_limit,
            }));
        }
        SearchUiEvent::Snapshot(snapshot) => {
            if snapshot.request < next.request_id {
                return (state, effects);
            }
            if snapshot.request == next.request_id {
                let have_for_request = next
                    .snapshot
                    .as_ref()
                    .is_some_and(|current| current.request == snapshot.request);
                if have_for_request && snapshot.revision <= next.last_revision {
                    return (state, effects);
                }
            }
            if snapshot.request > next.request_id {
                next.request_id = snapshot.request;
            }
            next.last_revision = snapshot.revision;
            next.phase = SearchPhase::Ready;
            let old_selected = next.selected.clone();
            let available = first_hit_id(&snapshot);
            let retained = old_selected
                .clone()
                .filter(|id| {
                    snapshot
                        .sections
                        .iter()
                        .flat_map(|section| section.hits.iter())
                        .any(|hit| &hit.id == id)
                })
                .or(available);
            let changed_selection = retained != old_selected;
            next.selected = retained.clone();
            if changed_selection && let Some(id) = retained.clone() {
                effects.push(SearchUiEffects::Select(id));
            }
            next.snapshot = Some(snapshot);
            let stale_confirm = next
                .confirm_uninstall
                .as_ref()
                .is_some_and(|confirm| next.hit(&confirm.hit_id).is_none());
            if stale_confirm {
                next.confirm_uninstall = None;
            }
            if next.pane == SearchPane::Actions {
                let valid = next.selected_hit().and_then(|hit| {
                    next.action_focus.and_then(|focus| {
                        actions::action_entry(hit, focus)
                            .filter(|entry| entry.enabled)
                            .map(|entry| entry.action)
                    })
                });
                match valid {
                    Some(focus) => next.action_focus = Some(focus),
                    None => {
                        next.action_focus =
                            next.selected_hit().and_then(actions::first_enabled_action);
                    }
                }
            }
            if let Some(pending) = &next.pending_action {
                let valid = next
                    .selected
                    .as_ref()
                    .is_some_and(|id| id == &pending.hit_id)
                    && next.selected_hit().is_some_and(|hit| {
                        actions::action_entry(hit, pending.action)
                            .is_some_and(|entry| entry.enabled)
                    });
                if !valid {
                    next.pending_action = None;
                }
            }
        }
        SearchUiEvent::ServiceUnavailable(reason) => {
            next.set_unavailable(reason);
        }
        SearchUiEvent::Move(delta) => {
            if next.pane != SearchPane::Results {
                return (state, effects);
            }
            let ids: Vec<HitId> = next.hits().map(|hit| hit.id.clone()).collect();
            if ids.is_empty() {
                next.selected = None;
                next.action_focus = None;
                next.pending_action = None;
                return (next, effects);
            }
            let current = next
                .selected
                .as_ref()
                .and_then(|selected| ids.iter().position(|id| id == selected));
            let index = match current {
                Some(index) => (index as isize + delta).clamp(0, ids.len() as isize - 1) as usize,
                None if delta >= 0 => 0,
                None => ids.len() - 1,
            };
            let id = ids[index].clone();
            if next.selected.as_ref() != Some(&id) {
                next.selected = Some(id.clone());
                next.action_focus = None;
                next.pending_action = None;
                effects.push(SearchUiEffects::Select(id));
            }
        }
        SearchUiEvent::MoveAction(delta) => {
            if next.pane != SearchPane::Actions {
                return (state, effects);
            }
            let Some(hit) = next.selected_hit() else {
                return (state, effects);
            };
            let enabled: Vec<SearchActionKind> = actions::normalized_actions(hit)
                .into_iter()
                .filter(|entry| entry.enabled)
                .map(|entry| entry.action)
                .collect();
            if enabled.is_empty() {
                next.action_focus = None;
                next.pending_action = None;
                return (next, effects);
            }
            let current = next
                .action_focus
                .and_then(|focus| enabled.iter().position(|kind| *kind == focus));
            let index = match current {
                Some(index) => {
                    (index as isize + delta).clamp(0, enabled.len() as isize - 1) as usize
                }
                None if delta >= 0 => 0,
                None => enabled.len() - 1,
            };
            let kind = enabled[index];
            if next.action_focus != Some(kind) {
                next.action_focus = Some(kind);
                next.pending_action = None;
            }
        }
        SearchUiEvent::TogglePane => match next.pane {
            SearchPane::Results => {
                if next.snapshot.is_none() {
                    return (state, effects);
                }
                next.pane = SearchPane::Actions;
                next.action_focus = next.selected_hit().and_then(actions::first_enabled_action);
            }
            SearchPane::Actions => {
                next.pane = SearchPane::Results;
                next.action_focus = None;
                next.pending_action = None;
            }
        },
        SearchUiEvent::SetPane(pane) => {
            if next.snapshot.is_none() {
                return (state, effects);
            }
            next.pane = pane;
            if pane == SearchPane::Actions {
                next.action_focus = next.selected_hit().and_then(actions::first_enabled_action);
            } else {
                next.action_focus = None;
                next.pending_action = None;
            }
        }
        SearchUiEvent::SelectHit(id) => {
            if next.hit(&id).is_none() {
                return (state, effects);
            }
            if next.selected.as_ref() != Some(&id) {
                next.selected = Some(id.clone());
                next.action_focus = None;
                next.pending_action = None;
                effects.push(SearchUiEffects::Select(id));
            }
        }
        SearchUiEvent::SelectAction(action) => {
            if let Some(hit) = next.selected_hit().cloned() {
                if actions::action_available(&hit, action) {
                    run_action(&mut next, &hit, action, &mut effects);
                } else if let Some(entry) = actions::action_entry(&hit, action)
                    && !entry.enabled
                {
                    return (state, effects);
                }
            }
        }
        SearchUiEvent::Activate => match next.pane {
            SearchPane::Results => {
                let Some(hit) = next.selected_hit().cloned() else {
                    return (state, effects);
                };
                let primary = hit.primary;
                if actions::action_available(&hit, primary) {
                    run_action(&mut next, &hit, primary, &mut effects);
                } else {
                    let reason = actions::action_reason(&hit, primary);
                    if !reason.is_empty() {
                        next.notice = Some(reason);
                    }
                }
            }
            SearchPane::Actions => {
                let Some(hit) = next.selected_hit().cloned() else {
                    return (state, effects);
                };
                let Some(action) = next.action_focus else {
                    return (state, effects);
                };
                if actions::action_available(&hit, action) {
                    run_action(&mut next, &hit, action, &mut effects);
                }
            }
        },
        SearchUiEvent::Reveal => {
            let Some(hit) = next.selected_hit().cloned() else {
                return (state, effects);
            };
            if actions::action_available(&hit, SearchActionKind::Reveal) {
                run_action(&mut next, &hit, SearchActionKind::Reveal, &mut effects);
            } else {
                next.notice = Some(actions::action_reason(&hit, SearchActionKind::Reveal));
            }
        }
        SearchUiEvent::RunAsAdmin => {
            let Some(hit) = next.selected_hit().cloned() else {
                return (state, effects);
            };
            if actions::action_available(&hit, SearchActionKind::RunAsAdmin) {
                run_action(&mut next, &hit, SearchActionKind::RunAsAdmin, &mut effects);
            } else {
                next.notice = Some(actions::action_reason(&hit, SearchActionKind::RunAsAdmin));
            }
        }
        SearchUiEvent::SetStartPinned(ids) => {
            if !next.set_start_pinned_ids(&ids) {
                return (state, effects);
            }
        }
        SearchUiEvent::ConfirmMove(delta) => {
            if let Some(confirm) = next.confirm_uninstall.as_mut() {
                confirm.focus = confirm.focus.moved(delta);
            }
        }
        SearchUiEvent::ConfirmCancel => {
            next.confirm_uninstall = None;
        }
        SearchUiEvent::ConfirmYes => {
            let Some(confirm) = next.confirm_uninstall.take() else {
                return (state, effects);
            };
            let Some(hit) = next.hit(&confirm.hit_id).cloned() else {
                return (next, effects);
            };
            let already_pending = next.pending_action.as_ref().is_some_and(|pending| {
                pending.hit_id == hit.id && pending.action == SearchActionKind::Uninstall
            });
            if already_pending {
                return (next, effects);
            }
            if actions::action_available(&hit, SearchActionKind::Uninstall) {
                send_worker_action(&mut next, &hit, SearchActionKind::Uninstall, &mut effects);
            } else {
                next.notice = Some(actions::action_reason(&hit, SearchActionKind::Uninstall));
            }
        }
        SearchUiEvent::ActionProgress {
            id,
            action,
            progress,
        } => {
            let matching = next
                .pending_action
                .as_mut()
                .filter(|pending| pending.id == id && pending.action == action);
            let Some(pending) = matching else {
                return (state, effects);
            };
            let bounded = progress.map(|percent| percent.min(100));
            if pending.progress == bounded {
                return (state, effects);
            }
            pending.progress = bounded;
        }
        SearchUiEvent::ActionFinished { id, action, result } => {
            let pending = next
                .pending_action
                .as_ref()
                .filter(|pending| pending.id == id && pending.action == action)
                .cloned();
            if let Some(pending) = pending {
                next.pending_action = None;
                match result {
                    ActionResult::Done => {}
                    ActionResult::DoneUninstall(via) => {
                        if action == SearchActionKind::Uninstall {
                            let name = next
                                .hit(&pending.hit_id)
                                .map(super::confirm::app_display_name)
                                .unwrap_or_else(|| String::from("the app"));
                            next.notice = Some(super::confirm::uninstall_done_notice(via, &name));
                            if via == UninstallVia::Msix {
                                effects.push(SearchUiEffects::RefreshAfterUninstall);
                            }
                        }
                    }
                    ActionResult::Unavailable(reason) | ActionResult::Failed(reason) => {
                        next.notice = Some(reason);
                    }
                }
            }
        }
    }
    (next, effects)
}

fn run_action(
    state: &mut SearchUiState,
    hit: &SearchHit,
    action: SearchActionKind,
    effects: &mut Vec<SearchUiEffects>,
) {
    match action {
        SearchActionKind::PinToDock => {
            let ActionTarget::App { id, .. } = &hit.target else {
                state.notice = Some(actions::action_reason(hit, action));
                return;
            };
            let pinned = !state.is_pinned(id);
            state.set_pinned_app(id, pinned);
            effects.push(SearchUiEffects::PinToDock {
                app_id: id.clone(),
                pinned,
            });
        }
        SearchActionKind::CopyPath => {
            if let Some(path) = actions::copy_path(hit) {
                effects.push(SearchUiEffects::CopyPath(path));
            } else {
                state.notice = Some(actions::action_reason(hit, action));
            }
        }
        SearchActionKind::Open if matches!(hit.target, ActionTarget::Setting { .. }) => {
            if let Some((page, row)) = actions::settings_target(hit) {
                state.pending_action = None;
                effects.push(SearchUiEffects::OpenSettings { page, row });
                effects.push(SearchUiEffects::CloseSurface);
            }
        }
        SearchActionKind::PinToStart => {
            let ActionTarget::App { id, .. } = &hit.target else {
                state.notice = Some(actions::action_reason(hit, action));
                return;
            };
            let pinned = !state.is_start_pinned(id);
            state.set_start_pinned_app(id, pinned);
            effects.push(SearchUiEffects::PinToStart {
                app_id: id.clone(),
                pinned,
            });
        }
        SearchActionKind::Uninstall => {
            let already_pending = state.pending_action.as_ref().is_some_and(|pending| {
                pending.hit_id == hit.id && pending.action == SearchActionKind::Uninstall
            });
            if already_pending {
                return;
            }
            state.notice = None;
            state.confirm_uninstall = Some(ConfirmUninstall {
                hit_id: hit.id.clone(),
                name: super::confirm::app_display_name(hit),
                focus: ConfirmButton::No,
            });
        }
        SearchActionKind::Open | SearchActionKind::RunAsAdmin | SearchActionKind::Reveal => {
            send_worker_action(state, hit, action, effects);
        }
    }
}

fn send_worker_action(
    state: &mut SearchUiState,
    hit: &SearchHit,
    action: SearchActionKind,
    effects: &mut Vec<SearchUiEffects>,
) {
    let Some(worker) = worker_action(action, &hit.target) else {
        state.notice = Some(actions::action_reason(hit, action));
        return;
    };
    state.next_action_id = state.next_action_id.saturating_add(1);
    if state.next_action_id == 0 {
        state.next_action_id = 1;
    }
    let id = ActionId(state.next_action_id);
    state.pending_action = Some(PendingAction {
        hit_id: hit.id.clone(),
        action,
        id,
        progress: None,
    });
    state.notice = None;
    effects.push(SearchUiEffects::ExecuteAction {
        hit_id: hit.id.clone(),
        request: SearchActionRequest {
            id,
            target: hit.target.clone(),
            action: worker,
        },
    });
    if action != SearchActionKind::Uninstall {
        effects.push(SearchUiEffects::CloseSurface);
    }
}
