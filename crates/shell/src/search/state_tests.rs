//! Pure search state, selection, action and late-snapshot tests.

use openotch_platform::search::{
    ActionEntry, ActionId, ActionProgress, ActionResult, ActionTarget, AppId, CatalogLauncher,
    FIXTURE_NOW_UNIX_SECS, HitId, HitKind, IconRef, QueryId, Revision, SearchAction,
    SearchActionEvent, SearchActionKind, SearchGlyph, SearchHit, SearchScope, SearchSection,
    SearchSnapshot, SectionKind, UninstallVia, fixture_snapshot,
};

use super::actions;
use super::confirm::{confirm_event, map_confirm_key};
use super::key::{SearchKey, map_key};
use super::state::{
    ConfirmButton, ConfirmUninstall, SearchPane, SearchPhase, SearchUiEffects, SearchUiEvent,
    SearchUiState, action_event, step,
};
use openotch_ui::rune::{Key, KeyEvent, Mods};

fn fixture(query: &str) -> SearchSnapshot {
    fixture_snapshot(SearchScope::Start, query, FIXTURE_NOW_UNIX_SECS)
}

fn ready(query: &str) -> SearchUiState {
    SearchUiState::fixture(query, fixture(query))
}

fn key_event(key: Key, mods: Mods) -> KeyEvent {
    KeyEvent { key, mods }
}

fn first_hit(state: &SearchUiState) -> &openotch_platform::search::SearchHit {
    state.hits().next().expect("fixture hit")
}

#[test]
fn edit_query_increments_request_ids_and_keeps_start_scope() {
    let state = SearchUiState::default();
    let (state, effects) = step(state, SearchUiEvent::EditQuery(String::from("a")));
    assert_eq!(state.phase, SearchPhase::Loading);
    assert_eq!(state.request_id, QueryId(1));
    assert_eq!(state.scope, SearchScope::Start);
    assert_eq!(effects.len(), 1);
    let SearchUiEffects::SendQuery(query) = &effects[0] else {
        panic!("expected SendQuery, got {effects:?}");
    };
    assert_eq!(query.request, QueryId(1));
    assert_eq!(query.text, "a");
    assert_eq!(query.scope, SearchScope::Start);
    let (state, effects) = step(state, SearchUiEvent::EditQuery(String::from("ab")));
    assert_eq!(state.request_id, QueryId(2));
    let SearchUiEffects::SendQuery(query) = &effects[0] else {
        panic!("expected SendQuery, got {effects:?}");
    };
    assert_eq!(query.request, QueryId(2));
    assert_eq!(query.scope, SearchScope::Start);
}

#[test]
fn late_snapshot_guard_drops_old_requests_and_old_revisions() {
    let (state, _) = step(
        SearchUiState::default(),
        SearchUiEvent::EditQuery(String::from("a")),
    );
    let mut snapshot = fixture("a");
    snapshot.request = QueryId(1);
    snapshot.revision = Revision(1);
    let (state, effects) = step(state, SearchUiEvent::Snapshot(snapshot.clone()));
    assert_eq!(state.phase, SearchPhase::Ready);
    assert_eq!(state.last_revision, Revision(1));
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, SearchUiEffects::Select(_)))
    );

    let (same, effects) = step(state.clone(), SearchUiEvent::Snapshot(snapshot.clone()));
    assert_eq!(same, state, "same request and revision is ignored");
    assert!(effects.is_empty());

    let older = SearchSnapshot {
        revision: Revision(0),
        ..snapshot.clone()
    };
    let (same, effects) = step(state.clone(), SearchUiEvent::Snapshot(older));
    assert_eq!(
        same, state,
        "same request with an older revision is ignored"
    );
    assert!(effects.is_empty());

    let newer = SearchSnapshot {
        revision: Revision(2),
        ..snapshot.clone()
    };
    let (accepted, _) = step(state.clone(), SearchUiEvent::Snapshot(newer));
    assert_eq!(accepted.last_revision, Revision(2));

    let (state, _) = step(accepted, SearchUiEvent::EditQuery(String::from("aurora")));
    let late_old = SearchSnapshot {
        request: QueryId(1),
        revision: Revision(3),
        ..snapshot
    };
    let (same, effects) = step(state.clone(), SearchUiEvent::Snapshot(late_old));
    assert_eq!(same, state, "an older request id is dropped");
    assert!(effects.is_empty());
}

#[test]
fn selection_crosses_sections_and_is_retained_by_hit_id() {
    let snapshot = fixture("a");
    assert!(
        snapshot.sections.len() >= 2,
        "query a spans apps and settings"
    );
    let first_section_hits = snapshot.sections[0].hits.len();
    assert!(first_section_hits >= 1);
    let state = SearchUiState::fixture("a", snapshot.clone());
    assert_eq!(state.selected_index(), Some(0));
    let last_first = state
        .hits()
        .nth(first_section_hits - 1)
        .expect("last first-section hit")
        .id
        .clone();
    let second_section_first = state
        .hits()
        .nth(first_section_hits)
        .expect("first second-section hit")
        .id
        .clone();
    let (state, effects) = step(
        SearchUiState {
            selected: Some(last_first),
            ..state
        },
        SearchUiEvent::Move(1),
    );
    assert_eq!(state.selected.as_ref(), Some(&second_section_first));
    assert!(effects.iter().any(
        |effect| matches!(effect, SearchUiEffects::Select(id) if id == &second_section_first)
    ));

    let mut updated = snapshot.clone();
    updated.revision = Revision(2);
    let (state, _) = step(state, SearchUiEvent::Snapshot(updated.clone()));
    assert_eq!(state.selected.as_ref(), Some(&second_section_first));

    let mut shortened = updated;
    shortened.revision = Revision(3);
    for section in &mut shortened.sections {
        section.hits.retain(|hit| hit.id != second_section_first);
    }
    let (state, _) = step(state, SearchUiEvent::Snapshot(shortened));
    assert_eq!(
        state.selected_index(),
        Some(0),
        "missing selected id falls back to first hit"
    );
}

#[test]
fn disabled_action_rows_are_skipped_and_pin_to_start_is_enabled() {
    let state = ready("aurora");
    let hit = first_hit(&state).clone();
    assert_eq!(hit.kind, HitKind::App);
    let normalized = actions::normalized_actions(&hit);
    let pin_start = normalized
        .iter()
        .find(|entry| entry.action == SearchActionKind::PinToStart)
        .expect("Pin to Start row");
    assert!(
        pin_start.enabled,
        "Pin to Start toggles Openotch's Start list"
    );
    assert_eq!(pin_start.label, "Pin to Start");
    assert!(pin_start.reason.is_none());
    let reveal = normalized
        .iter()
        .find(|entry| entry.action == SearchActionKind::Reveal)
        .expect("Open file location row");
    assert!(reveal.enabled);
    assert_eq!(reveal.label, "Open file location");
    let uninstall = normalized
        .iter()
        .find(|entry| entry.action == SearchActionKind::Uninstall)
        .expect("Uninstall row");
    assert!(
        uninstall.enabled,
        "Uninstall is always enabled for app hits"
    );
    assert_eq!(uninstall.label, "Uninstall");
    assert!(uninstall.reason.is_none());

    // A stale disabled row from an older worker is normalized enabled.
    let mut stale = hit.clone();
    for entry in &mut stale.actions {
        if entry.action == SearchActionKind::Uninstall {
            entry.enabled = false;
            entry.label = "Uninstall unavailable";
            entry.reason = Some(String::from("No registered uninstaller"));
        }
    }
    let normalized_stale = actions::normalized_actions(&stale);
    let uninstall = normalized_stale
        .iter()
        .find(|entry| entry.action == SearchActionKind::Uninstall)
        .expect("Uninstall row");
    assert!(uninstall.enabled);
    assert_eq!(uninstall.label, "Uninstall");
    assert!(uninstall.reason.is_none());
    assert!(actions::action_reason(&stale, SearchActionKind::Uninstall).is_empty());

    let (state, _) = step(state, SearchUiEvent::TogglePane);
    assert_eq!(state.pane, SearchPane::Actions);
    assert_eq!(state.action_focus, Some(SearchActionKind::Open));
    let mut state = state;
    let mut focus = state.action_focus;
    let mut visited = vec![focus.expect("first enabled action")];
    for _ in 0..8 {
        let (next, _) = step(state.clone(), SearchUiEvent::MoveAction(1));
        focus = next.action_focus;
        if let Some(kind) = focus
            && visited.last() != Some(&kind)
        {
            visited.push(kind);
        }
        state = next;
    }
    assert_eq!(
        visited,
        vec![
            SearchActionKind::Open,
            SearchActionKind::RunAsAdmin,
            SearchActionKind::Reveal,
            SearchActionKind::PinToDock,
            SearchActionKind::Uninstall,
            SearchActionKind::PinToStart,
        ],
        "navigation reaches the enabled Uninstall row"
    );

    let non_app = ready("plan");
    let file_hit = first_hit(&non_app).clone();
    let kinds: Vec<SearchActionKind> = actions::normalized_actions(&file_hit)
        .into_iter()
        .map(|entry| entry.action)
        .collect();
    assert!(!kinds.contains(&SearchActionKind::Uninstall));
    assert!(!kinds.contains(&SearchActionKind::PinToStart));
}

#[test]
fn pin_to_start_toggles_from_the_delivered_list_and_ignores_non_app_hits() {
    let state = ready("aurora");
    let hit = first_hit(&state).clone();
    let app_id = match &hit.target {
        ActionTarget::App { id, .. } => id.clone(),
        other => panic!("expected app target, got {other:?}"),
    };
    assert!(!state.is_start_pinned(&app_id));
    let (pinned, effects) = step(
        state.clone(),
        SearchUiEvent::SelectAction(SearchActionKind::PinToStart),
    );
    assert!(pinned.is_start_pinned(&app_id));
    assert!(effects.iter().any(|effect| matches!(
        effect,
        SearchUiEffects::PinToStart { app_id: id, pinned: true } if id == &app_id
    )));
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, SearchUiEffects::CloseSurface)),
        "pinning keeps the panel open"
    );

    let other = AppId::new("delivered-app");
    let (delivered, effects) = step(
        pinned.clone(),
        SearchUiEvent::SetStartPinned(vec![other.clone(), app_id.clone(), other.clone()]),
    );
    assert!(effects.is_empty());
    assert_eq!(delivered.start_pinned, vec![other.clone(), app_id.clone()]);
    let (unchanged, _) = step(
        delivered.clone(),
        SearchUiEvent::SetStartPinned(vec![other.clone(), app_id.clone()]),
    );
    assert_eq!(unchanged, delivered, "a repeated delivery is a no-op");
    let (cleared, _) = step(delivered, SearchUiEvent::SetStartPinned(Vec::new()));
    assert!(cleared.start_pinned.is_empty());

    let (unpinned, effects) = step(
        pinned,
        SearchUiEvent::SelectAction(SearchActionKind::PinToStart),
    );
    assert!(!unpinned.is_start_pinned(&app_id));
    assert!(effects.iter().any(|effect| matches!(
        effect,
        SearchUiEffects::PinToStart { app_id: id, pinned: false } if id == &app_id
    )));

    let file_state = ready("plan");
    let file_hit = first_hit(&file_state).clone();
    assert!(matches!(file_hit.target, ActionTarget::File { .. }));
    let (same, effects) = step(
        file_state.clone(),
        SearchUiEvent::SelectAction(SearchActionKind::PinToStart),
    );
    assert_eq!(same, file_state, "non-app hits emit no Start pin effect");
    assert!(effects.is_empty());
}

#[test]
fn enter_open_reveal_admin_pin_copy_and_settings_emit_typed_effects() {
    let state = ready("aurora");
    let (state, effects) = step(state, SearchUiEvent::Activate);
    let mut execute = None;
    let mut closed = false;
    for effect in effects {
        match effect {
            SearchUiEffects::ExecuteAction { request, .. } => execute = Some(request),
            SearchUiEffects::CloseSurface => closed = true,
            _ => {}
        }
    }
    let request = execute.expect("Open action request");
    assert_eq!(request.action, SearchAction::Open);
    let action_id = request.id;
    assert!(
        action_id.0 > 0,
        "action ids are process-global and monotonic"
    );
    assert!(closed);
    assert!(state.pending_action.is_some());

    let (state, effects) = step(
        state,
        SearchUiEvent::ActionFinished {
            id: action_id,
            action: SearchActionKind::Open,
            result: ActionResult::Done,
        },
    );
    assert!(state.pending_action.is_none());
    assert!(effects.is_empty());

    let ready_aurora = ready("aurora");
    let reveal = step(ready_aurora.clone(), SearchUiEvent::Reveal).1;
    assert!(reveal.iter().any(|effect| matches!(
        effect,
        SearchUiEffects::ExecuteAction { request, .. } if request.action == SearchAction::Reveal
    )));
    let admin = step(ready_aurora, SearchUiEvent::RunAsAdmin).1;
    assert!(admin.iter().any(|effect| matches!(
        effect,
        SearchUiEffects::ExecuteAction { request, .. } if request.action == SearchAction::RunAsAdmin
    )));

    let (state, effects) = step(
        ready("aurora"),
        SearchUiEvent::SelectAction(SearchActionKind::PinToDock),
    );
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, SearchUiEffects::PinToDock { pinned: true, .. }))
    );
    let app_id = match &first_hit(&state).target {
        ActionTarget::App { id, .. } => id.clone(),
        other => panic!("expected app target, got {other:?}"),
    };
    assert!(state.is_pinned(&app_id));
    let (state, effects) = step(
        state,
        SearchUiEvent::SelectAction(SearchActionKind::PinToDock),
    );
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, SearchUiEffects::PinToDock { pinned: false, .. }))
    );
    assert!(!state.is_pinned(&app_id));

    let file = ready("plan");
    let hit = first_hit(&file);
    assert!(matches!(
        hit.target,
        ActionTarget::File { .. } | ActionTarget::Folder { .. }
    ));
    let (_, effects) = step(
        file,
        SearchUiEvent::SelectAction(SearchActionKind::CopyPath),
    );
    assert!(effects.iter().any(|effect| matches!(effect, SearchUiEffects::CopyPath(path) if path.ends_with("Project plan.docx"))));

    let setting = ready("hyper");
    let hit = first_hit(&setting);
    assert_eq!(hit.kind, HitKind::Setting);
    assert_eq!(hit.subtitle, "Settings - Search");
    let (_, effects) = step(setting, SearchUiEvent::Activate);
    assert!(effects.iter().any(|effect| matches!(
        effect,
        SearchUiEffects::OpenSettings { page, row } if page == "search" && row == "hypersearch"
    )));
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, SearchUiEffects::CloseSurface))
    );
}

#[test]
fn packet_aumid_reports_disabled_reveal_and_admin_without_invoking_worker() {
    let state = ready("cobalt");
    let hit = first_hit(&state);
    assert!(matches!(
        hit.target,
        ActionTarget::App {
            launcher: CatalogLauncher::Aumid(_),
            ..
        }
    ));
    let (state, effects) = step(state, SearchUiEvent::Reveal);
    assert!(effects.is_empty());
    assert!(state.notice.is_some());
    let (state, effects) = step(ready("cobalt"), SearchUiEvent::RunAsAdmin);
    assert!(effects.is_empty());
    assert!(state.notice.is_some());
}

fn uninstallable_state() -> SearchUiState {
    let hit = SearchHit {
        id: HitId::new("app:uninstallable"),
        kind: HitKind::App,
        title: String::from("Uninstallable"),
        subtitle: String::from("Publisher - 1.0"),
        icon: IconRef::Glyph(SearchGlyph::Setting),
        target: ActionTarget::App {
            id: AppId::new(r"c:\openotch\apps\uninstallable.exe"),
            name: String::from("Uninstallable"),
            launcher: CatalogLauncher::Exe(std::path::PathBuf::from(
                r"C:\Openotch\Apps\Uninstallable.exe",
            )),
        },
        actions: vec![
            ActionEntry {
                action: SearchActionKind::Open,
                label: "Open",
                hint: Some("Enter"),
                enabled: true,
                reason: None,
            },
            ActionEntry {
                action: SearchActionKind::Uninstall,
                label: "Uninstall",
                hint: None,
                enabled: true,
                reason: None,
            },
        ],
        primary: SearchActionKind::Open,
    };
    let snapshot = SearchSnapshot {
        request: QueryId(1),
        revision: Revision(1),
        query: String::from("uninstallable"),
        sections: vec![SearchSection {
            kind: SectionKind::Apps,
            title: String::from("Apps"),
            hits: vec![hit],
            truncated: false,
        }],
        empty_reason: None,
        index: Default::default(),
    };
    SearchUiState::fixture("uninstallable", snapshot)
}

fn open_confirm() -> SearchUiState {
    let (opened, effects) = step(
        uninstallable_state(),
        SearchUiEvent::SelectAction(SearchActionKind::Uninstall),
    );
    assert!(effects.is_empty());
    opened
}

#[test]
fn uninstall_opens_confirm_dialog_with_no_default_and_inert_surface() {
    let state = uninstallable_state();
    let (opened, effects) = step(
        state.clone(),
        SearchUiEvent::SelectAction(SearchActionKind::Uninstall),
    );
    assert!(
        effects.is_empty(),
        "selecting Uninstall only opens the dialog"
    );
    assert!(
        opened.pending_action.is_none(),
        "no two-press arming exists"
    );
    assert_eq!(
        opened.confirm_uninstall,
        Some(ConfirmUninstall {
            hit_id: HitId::new("app:uninstallable"),
            name: String::from("Uninstallable"),
            focus: ConfirmButton::No,
        })
    );
    assert_eq!(ConfirmButton::default(), ConfirmButton::No);
    assert_eq!(opened.snapshot, state.snapshot, "the surface stays open");
    for event in [
        SearchUiEvent::EditQuery(String::from("other")),
        SearchUiEvent::Move(1),
        SearchUiEvent::MoveAction(1),
        SearchUiEvent::TogglePane,
        SearchUiEvent::SetPane(SearchPane::Results),
        SearchUiEvent::Activate,
        SearchUiEvent::Reveal,
        SearchUiEvent::RunAsAdmin,
        SearchUiEvent::SelectAction(SearchActionKind::Uninstall),
        SearchUiEvent::SelectAction(SearchActionKind::Open),
        SearchUiEvent::SelectHit(HitId::new("app:uninstallable")),
    ] {
        let (same, effects) = step(opened.clone(), event.clone());
        assert_eq!(same, opened, "{event:?} is ignored behind the dialog");
        assert!(effects.is_empty(), "{event:?}");
    }
}

#[test]
fn confirm_moves_and_cancels_keep_surface_open() {
    let opened = open_confirm();
    let (right, effects) = step(opened.clone(), SearchUiEvent::ConfirmMove(1));
    assert!(effects.is_empty());
    let Some(confirm) = right.confirm_uninstall.as_ref() else {
        panic!("dialog stays open while moving focus");
    };
    assert_eq!(confirm.focus, ConfirmButton::Yes);
    let (back, _) = step(right.clone(), SearchUiEvent::ConfirmMove(-1));
    let Some(confirm) = back.confirm_uninstall.as_ref() else {
        panic!("dialog stays open while moving focus");
    };
    assert_eq!(confirm.focus, ConfirmButton::No);
    let (clamped_left, _) = step(back.clone(), SearchUiEvent::ConfirmMove(-1));
    let Some(confirm) = clamped_left.confirm_uninstall.as_ref() else {
        panic!("dialog stays open while moving focus");
    };
    assert_eq!(confirm.focus, ConfirmButton::No, "focus clamps at No");
    let (yes, _) = step(back.clone(), SearchUiEvent::ConfirmMove(1));
    let (clamped_right, _) = step(yes, SearchUiEvent::ConfirmMove(1));
    let Some(confirm) = clamped_right.confirm_uninstall.as_ref() else {
        panic!("dialog stays open while moving focus");
    };
    assert_eq!(confirm.focus, ConfirmButton::Yes, "focus clamps at Yes");

    let (cancelled, effects) = step(right, SearchUiEvent::ConfirmCancel);
    assert!(cancelled.confirm_uninstall.is_none());
    assert!(cancelled.pending_action.is_none());
    assert!(cancelled.snapshot.is_some(), "Esc cancels the popup only");
    assert!(cancelled.selected.is_some());
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, SearchUiEffects::CloseSurface))
    );
}

#[test]
fn confirm_yes_sends_once_keeps_surface_and_notices_are_exact() {
    let opened = open_confirm();
    let (yes, _) = step(opened, SearchUiEvent::ConfirmMove(1));
    let (sent, effects) = step(yes, SearchUiEvent::ConfirmYes);
    assert!(sent.confirm_uninstall.is_none());
    let pending = sent.pending_action.clone().expect("pending uninstall");
    assert!(
        pending.id.0 > 0,
        "action ids are process-global and monotonic"
    );
    assert_eq!(pending.action, SearchActionKind::Uninstall);
    let request = effects
        .iter()
        .find_map(|effect| match effect {
            SearchUiEffects::ExecuteAction { request, .. } => Some(request),
            _ => None,
        })
        .expect("one ExecuteAction");
    assert_eq!(request.action, SearchAction::Uninstall);
    assert_eq!(request.id, pending.id);
    let action_id = pending.id.0;
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, SearchUiEffects::CloseSurface)),
        "the surface stays open through execution"
    );

    let (duplicate, duplicate_effects) = step(sent.clone(), SearchUiEvent::ConfirmYes);
    assert_eq!(duplicate, sent, "Yes sends only once");
    assert!(duplicate_effects.is_empty());

    let event = |id: u64, result: ActionResult| {
        action_event(SearchActionEvent::Finished {
            id: ActionId(id),
            action: SearchAction::Uninstall,
            result,
        })
    };
    let (wrong, wrong_effects) = step(
        sent.clone(),
        event(
            action_id + 1,
            ActionResult::DoneUninstall(UninstallVia::Direct),
        ),
    );
    assert_eq!(wrong, sent, "a wrong action id is ignored");
    assert!(wrong_effects.is_empty());

    let direct = step(
        sent.clone(),
        event(action_id, ActionResult::DoneUninstall(UninstallVia::Direct)),
    )
    .0;
    assert!(direct.pending_action.is_none());
    assert!(direct.snapshot.is_some(), "the surface stays open");
    assert!(direct.selected.is_some());
    assert_eq!(
        direct.notice.as_deref(),
        Some("Opened the uninstaller for Uninstallable. Finish in its window.")
    );
    assert!(
        !direct
            .notice
            .as_deref()
            .unwrap_or("")
            .to_ascii_lowercase()
            .contains("uninstalled")
    );
    let (repeated, repeated_effects) = step(
        direct.clone(),
        event(action_id, ActionResult::DoneUninstall(UninstallVia::Direct)),
    );
    assert_eq!(repeated, direct, "a repeated finished id changes nothing");
    assert!(repeated_effects.is_empty());

    let msi = step(
        sent.clone(),
        event(action_id, ActionResult::DoneUninstall(UninstallVia::Msi)),
    )
    .0;
    assert_eq!(
        msi.notice.as_deref(),
        Some("Opened the uninstaller for Uninstallable. Finish in its window.")
    );
    let settings = step(
        sent,
        event(
            action_id,
            ActionResult::DoneUninstall(UninstallVia::AppsSettings),
        ),
    )
    .0;
    assert_eq!(
        settings.notice.as_deref(),
        Some("Opened Apps settings. Finish uninstalling Uninstallable there.")
    );
    assert!(settings.snapshot.is_some());
}

#[test]
fn action_progress_updates_only_the_matching_in_flight_uninstall() {
    let (sent, _) = step(open_confirm(), SearchUiEvent::ConfirmYes);
    assert_eq!(
        sent.pending_action
            .as_ref()
            .and_then(|pending| pending.progress),
        None,
        "a new pending uninstall has no percentage yet"
    );
    let action_id = sent
        .pending_action
        .as_ref()
        .expect("pending uninstall")
        .id
        .0;
    let progress = |id: u64, action: SearchAction, percent: Option<u8>| {
        action_event(SearchActionEvent::Progress {
            id: ActionId(id),
            action,
            progress: ActionProgress::Uninstall { percent },
        })
    };
    let (updated, effects) = step(
        sent.clone(),
        progress(action_id, SearchAction::Uninstall, Some(42)),
    );
    assert!(effects.is_empty(), "progress has no side effects");
    assert_eq!(
        updated
            .pending_action
            .as_ref()
            .and_then(|pending| pending.progress),
        Some(42)
    );
    let (clamped, _) = step(
        updated.clone(),
        progress(action_id, SearchAction::Uninstall, Some(250)),
    );
    assert_eq!(
        clamped
            .pending_action
            .as_ref()
            .and_then(|pending| pending.progress),
        Some(100),
        "percent is bounded to 100"
    );
    let (same, same_effects) = step(
        clamped.clone(),
        progress(action_id, SearchAction::Uninstall, Some(100)),
    );
    assert_eq!(same, clamped, "a duplicate percent changes nothing");
    assert!(same_effects.is_empty());
    let (stale, stale_effects) = step(
        clamped.clone(),
        progress(action_id + 1, SearchAction::Uninstall, Some(10)),
    );
    assert_eq!(stale, clamped, "a stale action id is ignored");
    assert!(stale_effects.is_empty());
    let (wrong_action, wrong_effects) = step(
        clamped.clone(),
        progress(action_id, SearchAction::Open, Some(10)),
    );
    assert_eq!(
        wrong_action, clamped,
        "a progress echo for another action kind is ignored"
    );
    assert!(wrong_effects.is_empty());
    let idle = ready("aurora");
    let (ignored, ignored_effects) = step(
        idle.clone(),
        progress(action_id, SearchAction::Uninstall, Some(10)),
    );
    assert_eq!(
        ignored, idle,
        "progress without a pending action is ignored"
    );
    assert!(ignored_effects.is_empty());
}

#[test]
fn msix_finished_notice_is_honest_and_requests_one_refresh() {
    let (sent, _) = step(open_confirm(), SearchUiEvent::ConfirmYes);
    let action_id = sent.pending_action.as_ref().expect("pending uninstall").id;
    let finish = |result: ActionResult| {
        action_event(SearchActionEvent::Finished {
            id: action_id,
            action: SearchAction::Uninstall,
            result,
        })
    };
    let (done, effects) = step(
        sent.clone(),
        finish(ActionResult::DoneUninstall(UninstallVia::Msix)),
    );
    assert!(done.pending_action.is_none());
    assert_eq!(
        done.notice.as_deref(),
        Some("Windows finished removing Uninstallable.")
    );
    assert!(
        done.snapshot.is_some() && done.selected.is_some(),
        "the surface stays open with its selection and snapshot"
    );
    assert_eq!(
        effects
            .iter()
            .filter(|effect| matches!(effect, SearchUiEffects::RefreshAfterUninstall))
            .count(),
        1,
        "one catalog/search refresh is requested"
    );
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, SearchUiEffects::CloseSurface)),
        "the surface never closes on finish"
    );
    let (repeated, repeated_effects) = step(
        done.clone(),
        finish(ActionResult::DoneUninstall(UninstallVia::Msix)),
    );
    assert_eq!(repeated, done);
    assert!(
        repeated_effects.is_empty(),
        "a repeated finished id never refreshes again"
    );
    let (stale_progress, stale_effects) = step(
        done.clone(),
        action_event(SearchActionEvent::Progress {
            id: action_id,
            action: SearchAction::Uninstall,
            progress: ActionProgress::Uninstall { percent: Some(80) },
        }),
    );
    assert_eq!(stale_progress, done, "progress after completion is ignored");
    assert!(stale_effects.is_empty());
}

#[test]
fn uninstall_failure_keeps_surface_open_and_stale_ids_are_ignored() {
    let (sent, _) = step(open_confirm(), SearchUiEvent::ConfirmYes);
    let action_id = sent.pending_action.as_ref().expect("pending uninstall").id;
    let event = |result: ActionResult| {
        action_event(SearchActionEvent::Finished {
            id: action_id,
            action: SearchAction::Uninstall,
            result,
        })
    };
    let (failed, effects) = step(
        sent.clone(),
        event(ActionResult::Failed(String::from(
            "The uninstaller could not start",
        ))),
    );
    assert!(failed.pending_action.is_none());
    assert_eq!(
        failed.notice.as_deref(),
        Some("The uninstaller could not start")
    );
    assert!(failed.snapshot.is_some(), "failure keeps the surface open");
    assert!(failed.selected.is_some(), "selection stays");
    assert!(effects.is_empty());
    let (unavailable, _) = step(
        sent,
        event(ActionResult::Unavailable(String::from(
            "No registered uninstaller",
        ))),
    );
    assert!(unavailable.snapshot.is_some());
    assert!(unavailable.selected.is_some());
    assert_eq!(
        unavailable.notice.as_deref(),
        Some("No registered uninstaller")
    );

    let stale_confirm = SearchUiState {
        confirm_uninstall: Some(ConfirmUninstall {
            hit_id: HitId::new("app:missing"),
            name: String::from("Missing"),
            focus: ConfirmButton::Yes,
        }),
        ..uninstallable_state()
    };
    let (ignored, effects) = step(stale_confirm, SearchUiEvent::ConfirmYes);
    assert!(ignored.confirm_uninstall.is_none(), "stale confirm clears");
    assert!(ignored.pending_action.is_none());
    assert!(effects.is_empty(), "a stale hit id never sends an action");

    let opened = open_confirm();
    let empty_snapshot = SearchSnapshot {
        request: QueryId(1),
        revision: Revision(2),
        query: String::from("uninstallable"),
        sections: Vec::new(),
        empty_reason: None,
        index: Default::default(),
    };
    let (next, _) = step(opened, SearchUiEvent::Snapshot(empty_snapshot));
    assert!(
        next.confirm_uninstall.is_none(),
        "a snapshot without the hit cancels the dialog"
    );
}

#[test]
fn confirm_keys_map_escape_moves_enter_space_and_ignore_printable() {
    let plain = |key: Key| KeyEvent {
        key,
        mods: Mods::default(),
    };
    let shift = |key: Key| KeyEvent {
        key,
        mods: Mods {
            shift: true,
            ..Mods::default()
        },
    };
    assert_eq!(
        map_confirm_key(&plain(Key::Escape), ConfirmButton::No),
        Some(SearchUiEvent::ConfirmCancel)
    );
    assert_eq!(
        map_confirm_key(&plain(Key::Left), ConfirmButton::Yes),
        Some(SearchUiEvent::ConfirmMove(-1))
    );
    assert_eq!(
        map_confirm_key(&plain(Key::Right), ConfirmButton::No),
        Some(SearchUiEvent::ConfirmMove(1))
    );
    assert_eq!(
        map_confirm_key(&plain(Key::Tab), ConfirmButton::No),
        Some(SearchUiEvent::ConfirmMove(1))
    );
    assert_eq!(
        map_confirm_key(&shift(Key::Tab), ConfirmButton::Yes),
        Some(SearchUiEvent::ConfirmMove(-1))
    );
    assert_eq!(
        map_confirm_key(&plain(Key::Enter), ConfirmButton::No),
        Some(SearchUiEvent::ConfirmCancel)
    );
    assert_eq!(
        map_confirm_key(&plain(Key::Text(String::from(" "))), ConfirmButton::No),
        Some(SearchUiEvent::ConfirmCancel)
    );
    assert_eq!(
        map_confirm_key(&plain(Key::Enter), ConfirmButton::Yes),
        Some(SearchUiEvent::ConfirmYes)
    );
    assert_eq!(
        map_confirm_key(&plain(Key::Text(String::from(" "))), ConfirmButton::Yes),
        Some(SearchUiEvent::ConfirmYes)
    );
    assert_eq!(
        map_confirm_key(&plain(Key::Text(String::from("a"))), ConfirmButton::Yes),
        None,
        "printable keys are consumed and ignored"
    );
    assert_eq!(map_confirm_key(&plain(Key::Up), ConfirmButton::Yes), None);
    let ctrl_escape = KeyEvent {
        key: Key::Escape,
        mods: Mods {
            ctrl: true,
            ..Mods::default()
        },
    };
    assert_eq!(map_confirm_key(&ctrl_escape, ConfirmButton::No), None);

    let opened = open_confirm();
    assert_eq!(
        confirm_event(&plain(Key::Tab), &opened),
        Some(SearchUiEvent::ConfirmMove(1))
    );
    assert_eq!(
        confirm_event(&plain(Key::Escape), &opened),
        Some(SearchUiEvent::ConfirmCancel)
    );
}

#[test]
fn service_unavailable_has_no_fallback_hits() {
    let mut state = ready("a");
    let (next, effects) = step(
        state.clone(),
        SearchUiEvent::ServiceUnavailable(String::from("the worker stopped")),
    );
    assert!(next.phase.is_unavailable());
    assert!(next.snapshot.is_none());
    assert!(next.selected.is_none());
    assert_eq!(next.hit_count(), 0);
    assert!(effects.is_empty());
    state = next;
    assert!(state.hits().next().is_none());
}

#[test]
fn key_map_covers_enter_modifiers_tab_and_shift_enter_unbound() {
    let plain = key_event(Key::Enter, Mods::default());
    assert_eq!(
        map_key(&plain, SearchPane::Results),
        SearchKey::Event(SearchUiEvent::Activate)
    );
    let ctrl = key_event(
        Key::Enter,
        Mods {
            ctrl: true,
            cmd: true,
            ..Mods::default()
        },
    );
    assert_eq!(
        map_key(&ctrl, SearchPane::Results),
        SearchKey::Event(SearchUiEvent::Reveal)
    );
    let admin = key_event(
        Key::Enter,
        Mods {
            ctrl: true,
            cmd: true,
            shift: true,
            ..Mods::default()
        },
    );
    assert_eq!(
        map_key(&admin, SearchPane::Results),
        SearchKey::Event(SearchUiEvent::RunAsAdmin)
    );
    let shift_enter = key_event(
        Key::Enter,
        Mods {
            shift: true,
            ..Mods::default()
        },
    );
    assert_eq!(
        map_key(&shift_enter, SearchPane::Results),
        SearchKey::Consumed
    );
    assert_eq!(
        map_key(&key_event(Key::Tab, Mods::default()), SearchPane::Results),
        SearchKey::Event(SearchUiEvent::TogglePane)
    );
    assert_eq!(
        map_key(&key_event(Key::Up, Mods::default()), SearchPane::Actions),
        SearchKey::Event(SearchUiEvent::MoveAction(-1))
    );
    let space = key_event(Key::Text(String::from(" ")), Mods::default());
    assert_eq!(
        map_key(&space, SearchPane::Actions),
        SearchKey::Event(SearchUiEvent::Activate)
    );
    assert_eq!(map_key(&space, SearchPane::Results), SearchKey::Ignore);
}

#[test]
fn file_and_folder_action_rows_route_and_copy_path() {
    let state = ready("note");
    let exe = state
        .hits()
        .find(|hit| hit.title == "Note Keeper.exe")
        .expect("exe-like fixture file");
    assert_eq!(exe.kind, HitKind::File);
    let exe_actions = actions::normalized_actions(exe);
    let kinds: Vec<SearchActionKind> = exe_actions.iter().map(|entry| entry.action).collect();
    assert_eq!(
        kinds,
        vec![
            SearchActionKind::Open,
            SearchActionKind::RunAsAdmin,
            SearchActionKind::Reveal,
            SearchActionKind::CopyPath,
        ]
    );
    assert!(exe_actions.iter().all(|entry| entry.enabled));
    assert!(!kinds.contains(&SearchActionKind::Uninstall));
    assert!(!kinds.contains(&SearchActionKind::PinToStart));

    let non_exe = state
        .hits()
        .find(|hit| hit.title == "Design notes.md")
        .expect("non-exe file");
    let non_exe_kinds: Vec<SearchActionKind> = actions::normalized_actions(non_exe)
        .into_iter()
        .map(|entry| entry.action)
        .collect();
    assert_eq!(
        non_exe_kinds,
        vec![
            SearchActionKind::Open,
            SearchActionKind::Reveal,
            SearchActionKind::CopyPath,
        ],
        "disabled admin row is omitted for non-executable files"
    );

    let folder = state
        .hits()
        .find(|hit| hit.title == "Notes")
        .expect("folder fixture");
    assert_eq!(folder.kind, HitKind::Folder);
    assert_eq!(folder.icon, IconRef::Glyph(SearchGlyph::Folder));
    let folder_kinds: Vec<SearchActionKind> = actions::normalized_actions(folder)
        .into_iter()
        .map(|entry| entry.action)
        .collect();
    assert_eq!(
        folder_kinds,
        vec![
            SearchActionKind::Open,
            SearchActionKind::Reveal,
            SearchActionKind::CopyPath,
        ]
    );

    let mut selected = state.clone();
    selected.selected = Some(exe.id.clone());
    for (event, expected) in [
        (SearchUiEvent::Activate, SearchAction::Open),
        (SearchUiEvent::Reveal, SearchAction::Reveal),
        (SearchUiEvent::RunAsAdmin, SearchAction::RunAsAdmin),
    ] {
        let (_, effects) = step(selected.clone(), event);
        assert!(effects.iter().any(|effect| matches!(
            effect,
            SearchUiEffects::ExecuteAction { request, .. } if request.action == expected
        )));
    }
    let (_, copy) = step(
        selected,
        SearchUiEvent::SelectAction(SearchActionKind::CopyPath),
    );
    assert!(copy.iter().any(|effect| matches!(
        effect,
        SearchUiEffects::CopyPath(path) if path.ends_with("Note Keeper.exe")
    )));
    let mut folder_state = state.clone();
    folder_state.selected = Some(folder.id.clone());
    let (_, copy_folder) = step(
        folder_state,
        SearchUiEvent::SelectAction(SearchActionKind::CopyPath),
    );
    assert!(copy_folder.iter().any(|effect| matches!(
        effect,
        SearchUiEffects::CopyPath(path) if path.ends_with(r"Openotch\Notes")
    )));
}

#[test]
fn bar_state_file_limit_updates_reach_start_queries() {
    use crate::taskbar::BarState;
    use openotch_platform::search::SearchCommand;

    let (tx, rx) = std::sync::mpsc::channel();
    let mut bar = BarState {
        search_tx: Some(tx),
        ..BarState::default()
    };
    assert_eq!(bar.search.file_limit, 7);
    assert!(bar.set_search_file_limit(4));
    assert_eq!(bar.search.file_limit, 4);
    assert!(!bar.set_search_file_limit(4));
    assert!(bar.set_search_file_limit(0));
    assert_eq!(bar.search.file_limit, 1);
    assert!(bar.set_search_file_limit(99));
    assert_eq!(bar.search.file_limit, 14);
    bar.set_search_file_limit(5);
    bar.set_search_text("note");
    assert!(bar.apply_search_event(SearchUiEvent::EditQuery(String::from("note"))));
    match rx.try_recv() {
        Ok(SearchCommand::Query(query)) => assert_eq!(query.file_limit, 5),
        other => panic!("expected Query command, got {other:?}"),
    }
}
