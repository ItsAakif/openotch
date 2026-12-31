//! Pure HyperSearch state tests and fake-channel Rune surface tests.

use std::sync::mpsc;

use openotch_platform::clipboard::ClipboardWrite;
use openotch_platform::focus::{FocusCommand, OverlayFocusId};
use openotch_platform::search::{
    ActionId, ActionProgress, ActionResult, ActionTarget, AppId, CatalogLauncher,
    FIXTURE_NOW_UNIX_SECS, QueryId, Revision, SearchAction, SearchActionCommand, SearchActionEvent,
    SearchActionKind, SearchCommand, SearchScope, SearchSnapshot, UninstallVia, fixture_snapshot,
};
use openotch_ui::rune::{Env, Key, KeyEvent, Mods, Runtime, Tx};
use openotch_ui::tokens;

use super::overlay::*;
use super::state::{
    SearchPane, SearchPhase, SearchUiEffects, SearchUiEvent, SearchUiState, action_event,
};
use super::surface::{QueryIds, SearchSurface};
use crate::Theme;
use crate::taskbar::ShellAction;

fn open_hotkey() -> (HyperSearchState, Vec<HyperSearchEffects>) {
    step(
        HyperSearchState::closed(),
        HyperSearchEvent::HotkeyPressed { file_limit: 7 },
    )
}

fn opened_focused() -> HyperSearchState {
    let (opening, _) = open_hotkey();
    let (open, _) = step(opening, HyperSearchEvent::FocusGained);
    open
}

fn global_fixture(query: &str) -> SearchUiState {
    let snapshot = fixture_snapshot(SearchScope::Global, query, FIXTURE_NOW_UNIX_SECS);
    let mut ui = SearchUiState::fixture(query, snapshot);
    ui.scope = SearchScope::Global;
    ui
}

fn surface_with(machine: HyperSearchState, channels: HyperSearchChannels) -> HyperSearchSurface {
    let mut surface = HyperSearchSurface::fixture(machine, Theme::Ios, tokens::ACCENT_CYAN);
    surface.channels = channels;
    surface.overlay_id = OverlayFocusId(42);
    surface
}

fn runtime(surface: HyperSearchSurface) -> Runtime<HyperSearchSurface> {
    let mut rt = Runtime::new(
        surface,
        hypersearch_view,
        (1280.0, 760.0),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    rt
}

fn has_text(rt: &Runtime<HyperSearchSurface>, wanted: &str) -> bool {
    rt.elements()
        .iter()
        .any(|element| element.text.as_deref() == Some(wanted))
}

fn has_text_containing(rt: &Runtime<HyperSearchSurface>, needle: &str) -> bool {
    rt.elements().iter().any(|element| {
        element
            .text
            .as_deref()
            .is_some_and(|text| text.contains(needle))
    })
}

fn all_text(rt: &Runtime<HyperSearchSurface>) -> String {
    rt.elements()
        .iter()
        .filter_map(|element| element.text.as_deref())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn open_with_empty_query_resets_and_requests_recent() {
    let (state, effects) = open_hotkey();
    match &state {
        HyperSearchState::Opening {
            focus,
            origin,
            session,
            search,
        } => {
            assert_eq!(*focus, HyperSearchFocus::Requested);
            assert_eq!(*origin, HyperSearchOrigin::Hotkey);
            assert_eq!(*session, 1);
            assert!(search.query.is_empty());
            assert!(search.selected.is_none());
            assert!(search.snapshot.is_none());
            assert_eq!(search.scope, SearchScope::Global);
            assert_eq!(search.file_limit, 7);
            assert_eq!(search.phase, SearchPhase::Loading);
        }
        other => panic!("expected Opening, got {other:?}"),
    }
    assert!(effects.contains(&HyperSearchEffects::Show {
        session: 1,
        keyboard: true,
    }));
    assert!(effects.contains(&HyperSearchEffects::ArmFocus));
    assert!(effects.contains(&HyperSearchEffects::RequestKeys));
    assert!(effects.contains(&HyperSearchEffects::StartGraceTimer { session: 1 }));
    let query = effects
        .iter()
        .find_map(|effect| match effect {
            HyperSearchEffects::Search(SearchUiEffects::SendQuery(query)) => Some(query),
            _ => None,
        })
        .expect("open sends the initial query");
    assert!(query.text.is_empty(), "empty query requests Recent");
    assert_eq!(query.scope, SearchScope::Global);
    assert_eq!(query.request, QueryId(1));
    assert_eq!(query.file_limit, 7);
}

#[test]
fn open_from_bar_uses_the_seed_and_arms_the_focus_grace_timer() {
    let (state, effects) = step(
        HyperSearchState::closed(),
        HyperSearchEvent::OpenFromBar {
            seed: String::from("note"),
            file_limit: 4,
        },
    );
    match &state {
        HyperSearchState::Opening { origin, search, .. } => {
            assert_eq!(*origin, HyperSearchOrigin::Bar);
            assert_eq!(search.query, "note");
            assert_eq!(search.file_limit, 4);
        }
        other => panic!("expected Opening, got {other:?}"),
    }
    assert!(effects.contains(&HyperSearchEffects::Show {
        session: 1,
        keyboard: false,
    }));
    assert!(
        effects.contains(&HyperSearchEffects::StartGraceTimer { session: 1 }),
        "a bar-opened overlay also waits for focus with the one-shot grace timer"
    );
    let query = effects
        .iter()
        .find_map(|effect| match effect {
            HyperSearchEffects::Search(SearchUiEffects::SendQuery(query)) => Some(query),
            _ => None,
        })
        .expect("bar open sends its seed query");
    assert_eq!(query.text, "note");
}

#[test]
fn focus_gain_opens_the_overlay_and_focuses_the_input_explicitly() {
    let (opening, _) = open_hotkey();
    let (next, effects) = step(opening, HyperSearchEvent::FocusGained);
    assert!(matches!(
        next,
        HyperSearchState::Open {
            pane: SearchPane::Results,
            ..
        }
    ));
    assert_eq!(effects, vec![HyperSearchEffects::FocusInput]);
}

#[test]
fn grace_timer_sets_unfocused_only_for_the_opening_session() {
    let (opening, _) = open_hotkey();
    let (same, effects) = step(
        opening.clone(),
        HyperSearchEvent::GraceTimer { session: 99 },
    );
    assert_eq!(same, opening);
    assert!(effects.is_empty());
    let (unfocused, _) = step(opening.clone(), HyperSearchEvent::GraceTimer { session: 1 });
    assert!(unfocused.is_unfocused_hint());
    let (again, effects) = step(
        unfocused.clone(),
        HyperSearchEvent::GraceTimer { session: 1 },
    );
    assert_eq!(again, unfocused);
    assert!(effects.is_empty());
    let (bar, _) = step(
        HyperSearchState::closed(),
        HyperSearchEvent::OpenFromBar {
            seed: String::new(),
            file_limit: 7,
        },
    );
    let (bar_after, _) = step(bar.clone(), HyperSearchEvent::GraceTimer { session: 1 });
    assert!(
        bar_after.is_unfocused_hint(),
        "a bar-opened overlay shows the hint when focus does not arrive"
    );
    let open = opened_focused();
    let (open_after, effects) = step(open.clone(), HyperSearchEvent::GraceTimer { session: 1 });
    assert_eq!(open_after, open);
    assert!(effects.is_empty());
}

#[test]
fn hotkey_press_while_open_closes_and_release_ack_hides() {
    let open = opened_focused();
    let (closing, effects) = step(open, HyperSearchEvent::HotkeyPressed { file_limit: 7 });
    assert!(matches!(closing, HyperSearchState::Closing { .. }));
    assert_eq!(effects, vec![HyperSearchEffects::ReleaseFocus]);
    let (closed, effects) = step(closing, HyperSearchEvent::Released { restored: true });
    assert!(closed.is_closed());
    assert_eq!(effects, vec![HyperSearchEffects::Hide]);
}

#[test]
fn escape_requests_release_while_focus_loss_hides_without_restore() {
    let open = opened_focused();
    let (closing, effects) = step(open.clone(), HyperSearchEvent::Escape);
    assert!(matches!(closing, HyperSearchState::Closing { .. }));
    assert_eq!(effects, vec![HyperSearchEffects::ReleaseFocus]);

    let (closed, effects) = step(open, HyperSearchEvent::FocusLost);
    assert!(closed.is_closed());
    assert_eq!(effects, vec![HyperSearchEffects::Hide]);
    assert!(
        !effects.contains(&HyperSearchEffects::ReleaseFocus),
        "focus loss never restores the previous foreground"
    );
    let (same, effects) = step(
        closed.clone(),
        HyperSearchEvent::Released { restored: true },
    );
    assert_eq!(same, closed);
    assert!(effects.is_empty());
}

#[test]
fn reopen_clears_previous_query_selection_and_ignores_the_old_timer() {
    let (opening, _) = open_hotkey();
    let (open, _) = step(opening, HyperSearchEvent::FocusGained);
    let (open, _) = step(
        open,
        HyperSearchEvent::Search(SearchUiEvent::EditQuery(String::from("note"))),
    );
    let mut snapshot = fixture_snapshot(SearchScope::Global, "note", FIXTURE_NOW_UNIX_SECS);
    snapshot.request = QueryId(2);
    snapshot.revision = Revision(1);
    let (open, _) = step(
        open,
        HyperSearchEvent::Search(SearchUiEvent::Snapshot(snapshot)),
    );
    assert!(open.search().is_some_and(|ui| ui.selected.is_some()));
    let (closing, _) = step(open, HyperSearchEvent::Escape);
    let (closed, _) = step(closing, HyperSearchEvent::Released { restored: false });
    let (reopened, effects) = step(closed, HyperSearchEvent::HotkeyPressed { file_limit: 7 });
    match &reopened {
        HyperSearchState::Opening {
            session, search, ..
        } => {
            assert_eq!(*session, 2, "session ids stay monotonic");
            assert!(search.query.is_empty());
            assert!(search.selected.is_none());
            assert!(search.snapshot.is_none());
            assert_eq!(search.phase, SearchPhase::Loading);
        }
        other => panic!("expected Opening, got {other:?}"),
    }
    let query = effects
        .iter()
        .find_map(|effect| match effect {
            HyperSearchEffects::Search(SearchUiEffects::SendQuery(query)) => Some(query),
            _ => None,
        })
        .expect("reopen requests Recent");
    assert!(query.text.is_empty());
    assert_eq!(query.request, QueryId(3), "request ids stay monotonic");
    let (after_stale, effects) = step(
        reopened.clone(),
        HyperSearchEvent::GraceTimer { session: 1 },
    );
    assert_eq!(after_stale, reopened, "old session timer is ignored");
    assert!(effects.is_empty());
}

#[test]
fn open_from_bar_while_closing_reopens_with_fresh_counters() {
    let open = opened_focused();
    let (closing, effects) = step(open, HyperSearchEvent::Escape);
    assert!(matches!(closing, HyperSearchState::Closing { .. }));
    assert_eq!(effects, vec![HyperSearchEffects::ReleaseFocus]);

    let (reopened, effects) = step(
        closing,
        HyperSearchEvent::OpenFromBar {
            seed: String::from("note"),
            file_limit: 5,
        },
    );
    match &reopened {
        HyperSearchState::Opening {
            focus,
            origin,
            session,
            search,
        } => {
            assert_eq!(*focus, HyperSearchFocus::Requested);
            assert_eq!(*origin, HyperSearchOrigin::Bar);
            assert_eq!(
                *session, 2,
                "the reopened session advances past the closing one"
            );
            assert_eq!(search.query, "note");
            assert_eq!(search.file_limit, 5);
            assert_eq!(search.phase, SearchPhase::Loading);
            assert_eq!(search.request_id, QueryId(2));
        }
        other => panic!("expected Opening, got {other:?}"),
    }
    assert!(effects.contains(&HyperSearchEffects::Show {
        session: 2,
        keyboard: false,
    }));
    assert!(effects.contains(&HyperSearchEffects::ArmFocus));
    assert!(effects.contains(&HyperSearchEffects::RequestKeys));
    assert!(effects.contains(&HyperSearchEffects::StartGraceTimer { session: 2 }));
    let query = effects
        .iter()
        .find_map(|effect| match effect {
            HyperSearchEffects::Search(SearchUiEffects::SendQuery(query)) => Some(query),
            _ => None,
        })
        .expect("reopening from Closing sends the seed query");
    assert_eq!(query.text, "note");
    assert_eq!(query.request, QueryId(2));
    assert_eq!(query.file_limit, 5);

    let (still_opening, effects) = step(
        reopened.clone(),
        HyperSearchEvent::Released { restored: true },
    );
    assert_eq!(
        still_opening, reopened,
        "a stale Closing acknowledgement never hides the reopened overlay"
    );
    assert!(effects.is_empty());
}

#[test]
fn action_completion_hands_off_focus_and_hides_without_restore() {
    let ui = global_fixture("aurora");
    let open = HyperSearchState::open_fixture(ui, SearchPane::Results);
    let (next, effects) = step(open, HyperSearchEvent::Search(SearchUiEvent::Activate));
    assert!(next.is_closed());
    assert!(
        effects.iter().any(|effect| matches!(
            effect,
            HyperSearchEffects::Search(SearchUiEffects::ExecuteAction { .. })
        )),
        "the worker action is still emitted"
    );
    assert!(effects.contains(&HyperSearchEffects::HandOffFocus));
    assert!(effects.contains(&HyperSearchEffects::Hide));
    assert!(!effects.contains(&HyperSearchEffects::ReleaseFocus));
    assert!(!effects.iter().any(|effect| matches!(
        effect,
        HyperSearchEffects::Search(SearchUiEffects::CloseSurface)
    )));
}

#[test]
fn file_limit_updates_are_clamped() {
    let open = opened_focused();
    let (next, _) = step(open, HyperSearchEvent::SetFileLimit(99));
    assert_eq!(next.search().map(|ui| ui.file_limit), Some(14));
    let (next, _) = step(next, HyperSearchEvent::SetFileLimit(0));
    assert_eq!(next.search().map(|ui| ui.file_limit), Some(1));
}

#[test]
fn start_pin_events_mirror_the_delivered_list_and_ignore_duplicates() {
    let open = opened_focused();
    let app_a = openotch_platform::search::AppId::new("app-a");
    let app_b = openotch_platform::search::AppId::new("app-b");
    let (next, effects) = step(
        open,
        HyperSearchEvent::SetStartPinned(vec![app_a.clone(), app_a.clone(), app_b.clone()]),
    );
    assert!(effects.is_empty());
    assert_eq!(
        next.search().map(|ui| ui.start_pinned.clone()),
        Some(vec![app_a.clone(), app_b.clone()])
    );
    let (same, effects) = step(
        next.clone(),
        HyperSearchEvent::SetStartPinned(vec![app_a.clone(), app_b.clone()]),
    );
    assert_eq!(same, next, "a repeated delivery is a no-op");
    assert!(effects.is_empty());
    let (cleared, _) = step(next, HyperSearchEvent::SetStartPinned(Vec::new()));
    assert!(
        cleared
            .search()
            .is_some_and(|ui| ui.start_pinned.is_empty())
    );
}

#[test]
fn surface_query_ids_are_shared_and_stale_snapshots_are_ignored() {
    let (search_tx, search_rx) = mpsc::channel::<SearchCommand>();
    let ids = QueryIds::new();
    let ui = SearchUiState {
        scope: SearchScope::Global,
        ..SearchUiState::default()
    };
    let machine = HyperSearchState::opening_fixture(
        HyperSearchFocus::Requested,
        HyperSearchOrigin::Hotkey,
        ui,
    );
    let mut surface = surface_with(
        machine,
        HyperSearchChannels {
            search_tx: Some(search_tx),
            query_ids: Some(ids),
            ..HyperSearchChannels::default()
        },
    );
    surface.apply_surface_event(SearchUiEvent::EditQuery(String::from("n")));
    surface.apply_surface_event(SearchUiEvent::EditQuery(String::from("no")));
    let first = match search_rx.try_recv() {
        Ok(SearchCommand::Query(query)) => query,
        other => panic!("expected Query, got {other:?}"),
    };
    let second = match search_rx.try_recv() {
        Ok(SearchCommand::Query(query)) => query,
        other => panic!("expected Query, got {other:?}"),
    };
    assert_eq!(first.request, QueryId(1));
    assert_eq!(second.request, QueryId(2));
    assert_eq!(second.text, "no");
    let mut snapshot = fixture_snapshot(SearchScope::Global, "no", FIXTURE_NOW_UNIX_SECS);
    snapshot.request = QueryId(2);
    snapshot.revision = Revision(1);
    surface.apply_surface_event(SearchUiEvent::Snapshot(snapshot.clone()));
    assert_eq!(surface.search_ui().phase, SearchPhase::Ready);
    assert!(surface.search_ui().selected.is_some());
    let mut stale = snapshot;
    stale.request = QueryId(1);
    stale.revision = Revision(9);
    stale.query = String::from("stale");
    surface.apply_surface_event(SearchUiEvent::Snapshot(stale));
    assert_eq!(
        surface.search_ui().snapshot.as_ref().map(|s| s.request),
        Some(QueryId(2))
    );
    assert_eq!(surface.search_ui().query, "no");
}

#[test]
fn surface_action_pin_copy_and_settings_use_fake_channels() {
    let (action_tx, action_rx) = mpsc::sync_channel(2);
    let (host_tx, host_rx) = mpsc::channel();
    let mut surface = surface_with(
        HyperSearchState::open_fixture(global_fixture("aurora"), SearchPane::Results),
        HyperSearchChannels {
            search_action_tx: Some(action_tx),
            host_tx: Some(host_tx),
            ..HyperSearchChannels::default()
        },
    );
    surface.apply_surface_event(SearchUiEvent::Activate);
    assert!(matches!(
        action_rx.try_recv(),
        Ok(SearchActionCommand::Execute(request)) if request.action == SearchAction::Open
    ));
    assert_eq!(
        host_rx.try_recv(),
        Ok(HyperSearchHostSignal::Hide {
            owner: OverlayFocusId(42)
        })
    );

    let (clip_tx, clip_rx) = mpsc::channel();
    let mut copy_ui = global_fixture("note");
    let file = copy_ui
        .hits()
        .find(|hit| {
            matches!(
                hit.kind,
                openotch_platform::search::HitKind::File
                    | openotch_platform::search::HitKind::Folder
            )
        })
        .map(|hit| hit.id.clone());
    if let Some(id) = file {
        copy_ui.selected = Some(id);
    }
    let mut copy_surface = surface_with(
        HyperSearchState::open_fixture(copy_ui, SearchPane::Results),
        HyperSearchChannels {
            clipboard_tx: Some(clip_tx),
            ..HyperSearchChannels::default()
        },
    );
    copy_surface.apply_surface_event(SearchUiEvent::SelectAction(SearchActionKind::CopyPath));
    assert!(matches!(clip_rx.try_recv(), Ok(ClipboardWrite::Text(_))));
    assert_eq!(
        copy_surface.search_ui().notice.as_deref(),
        Some("Path copied")
    );

    let (pins_tx, pins_rx) = mpsc::channel();
    let mut pin_ui = global_fixture("aurora");
    pin_ui.set_pinned_ids(&[AppId::new("other")]);
    let mut pin_surface = surface_with(
        HyperSearchState::open_fixture(pin_ui, SearchPane::Results),
        HyperSearchChannels {
            pins_tx: Some(pins_tx),
            ..HyperSearchChannels::default()
        },
    );
    pin_surface.apply_surface_event(SearchUiEvent::SelectAction(SearchActionKind::PinToDock));
    match pins_rx.try_recv() {
        Ok(ids) => {
            assert!(ids.iter().any(|id| id == "other"), "{ids:?}");
            assert!(
                ids.iter().any(|id| id.ends_with("auroranotes.exe")),
                "the app is pinned onto the mirrored list: {ids:?}"
            );
        }
        Err(error) => panic!("pin relay got nothing: {error}"),
    }

    let (start_tx, start_rx) = mpsc::channel();
    let mut start_ui = global_fixture("aurora");
    start_ui.set_start_pinned_ids(&[AppId::new("other")]);
    let mut start_surface = surface_with(
        HyperSearchState::open_fixture(start_ui, SearchPane::Results),
        HyperSearchChannels {
            start_pins_tx: Some(start_tx),
            ..HyperSearchChannels::default()
        },
    );
    start_surface.apply_surface_event(SearchUiEvent::SelectAction(SearchActionKind::PinToStart));
    match start_rx.try_recv() {
        Ok(ids) => {
            assert!(ids.iter().any(|id| id == "other"), "{ids:?}");
            assert!(
                ids.iter().any(|id| id.ends_with("auroranotes.exe")),
                "the app is pinned onto the Start list: {ids:?}"
            );
        }
        Err(error) => panic!("Start pin relay got nothing: {error}"),
    }
    assert!(
        start_surface
            .search_ui()
            .start_pinned
            .iter()
            .any(|id| id.as_str().ends_with("auroranotes.exe"))
    );
    start_surface.apply_surface_event(SearchUiEvent::SelectAction(SearchActionKind::PinToStart));
    match start_rx.try_recv() {
        Ok(ids) => assert_eq!(ids, vec![String::from("other")]),
        Err(error) => panic!("second Start pin press sent nothing: {error}"),
    }
    assert!(
        !start_surface
            .search_ui()
            .start_pinned
            .iter()
            .any(|id| id.as_str().ends_with("auroranotes.exe"))
    );

    let mut missing_start = surface_with(
        HyperSearchState::open_fixture(global_fixture("aurora"), SearchPane::Results),
        HyperSearchChannels::default(),
    );
    missing_start.apply_surface_event(SearchUiEvent::SelectAction(SearchActionKind::PinToStart));
    assert_eq!(
        missing_start.search_ui().notice.as_deref(),
        Some("Start pins cannot be saved in this run")
    );

    let (shell_tx, shell_rx) = mpsc::channel();
    let (host_tx, host_rx) = mpsc::channel();
    let mut settings_ui = global_fixture("hyper");
    let setting = settings_ui
        .hits()
        .find(|hit| hit.kind == openotch_platform::search::HitKind::Setting)
        .map(|hit| hit.id.clone());
    let Some(setting) = setting else {
        panic!("fixture query 'hyper' has a setting hit");
    };
    settings_ui.selected = Some(setting);
    let mut settings_surface = surface_with(
        HyperSearchState::open_fixture(settings_ui, SearchPane::Results),
        HyperSearchChannels {
            shell_tx: Some(shell_tx),
            host_tx: Some(host_tx),
            ..HyperSearchChannels::default()
        },
    );
    settings_surface.apply_surface_event(SearchUiEvent::Activate);
    assert_eq!(
        shell_rx.try_recv(),
        Ok(ShellAction::OpenSettings),
        "the settings opener is asked through the shell channel"
    );
    assert_eq!(
        host_rx.try_recv(),
        Ok(HyperSearchHostSignal::Hide {
            owner: OverlayFocusId(42)
        })
    );
    assert!(settings_surface.machine.is_closed());
}

#[test]
fn focus_lost_hides_without_release_on_fake_focus_channel() {
    let (focus_tx, focus_rx) = mpsc::channel::<FocusCommand>();
    let (host_tx, host_rx) = mpsc::channel();
    let surface = surface_with(
        opened_focused(),
        HyperSearchChannels {
            focus_tx: Some(focus_tx),
            host_tx: Some(host_tx),
            ..HyperSearchChannels::default()
        },
    );
    let mut rt = runtime(surface);
    rt.update(|s, tx| {
        let _ = s.apply_event(HyperSearchEvent::FocusLost, tx);
    });
    rt.frame(0.01);
    assert!(rt.state.machine.is_closed());
    assert_eq!(
        host_rx.try_recv(),
        Ok(HyperSearchHostSignal::Hide {
            owner: OverlayFocusId(42)
        })
    );
    assert!(
        focus_rx.try_recv().is_err(),
        "FocusLost sends no Release command"
    );
}

#[test]
fn escape_requests_release_and_release_ack_hides_surface() {
    let (focus_tx, focus_rx) = mpsc::channel::<FocusCommand>();
    let (host_tx, host_rx) = mpsc::channel();
    let surface = surface_with(
        opened_focused(),
        HyperSearchChannels {
            focus_tx: Some(focus_tx),
            host_tx: Some(host_tx),
            ..HyperSearchChannels::default()
        },
    );
    let mut rt = runtime(surface);
    rt.update(|s, tx| {
        let _ = s.apply_event(HyperSearchEvent::Escape, tx);
    });
    assert!(matches!(rt.state.machine, HyperSearchState::Closing { .. }));
    assert_eq!(
        focus_rx.try_recv(),
        Ok(FocusCommand::Release {
            owner: OverlayFocusId(42)
        })
    );
    assert!(
        host_rx.try_recv().is_err(),
        "hide waits for the release acknowledgement"
    );
    rt.update(|s, tx| {
        let _ = s.apply_event(HyperSearchEvent::Released { restored: true }, tx);
    });
    assert!(rt.state.machine.is_closed());
    assert_eq!(
        host_rx.try_recv(),
        Ok(HyperSearchHostSignal::Hide {
            owner: OverlayFocusId(42)
        })
    );
}

#[test]
fn escape_without_a_focus_broker_finishes_closing_instead_of_hanging() {
    let (host_tx, host_rx) = mpsc::channel();
    let surface = surface_with(
        opened_focused(),
        HyperSearchChannels {
            host_tx: Some(host_tx),
            ..HyperSearchChannels::default()
        },
    );
    let mut rt = runtime(surface);
    rt.update(|s, tx| {
        let _ = s.apply_event(HyperSearchEvent::Escape, tx);
    });
    assert!(rt.state.machine.is_closed());
    assert_eq!(
        host_rx.try_recv(),
        Ok(HyperSearchHostSignal::Hide {
            owner: OverlayFocusId(42)
        })
    );
}

#[test]
fn open_from_bar_while_closing_reopens_the_surface_and_ignores_the_stale_release_ack() {
    let (focus_tx, focus_rx) = mpsc::channel::<FocusCommand>();
    let (host_tx, host_rx) = mpsc::channel();
    let (search_tx, search_rx) = mpsc::channel::<SearchCommand>();
    let surface = surface_with(
        opened_focused(),
        HyperSearchChannels {
            focus_tx: Some(focus_tx),
            host_tx: Some(host_tx),
            search_tx: Some(search_tx),
            ..HyperSearchChannels::default()
        },
    );
    let mut rt = runtime(surface);
    rt.update(|surface, tx| {
        let _ = surface.apply_event(HyperSearchEvent::Escape, tx);
    });
    assert!(matches!(rt.state.machine, HyperSearchState::Closing { .. }));
    assert_eq!(
        focus_rx.try_recv(),
        Ok(FocusCommand::Release {
            owner: OverlayFocusId(42)
        })
    );
    assert!(
        host_rx.try_recv().is_err(),
        "closing waits for the release acknowledgement"
    );

    rt.update(|surface, tx| {
        assert!(surface.apply_event(
            HyperSearchEvent::OpenFromBar {
                seed: String::from("note"),
                file_limit: 5,
            },
            tx
        ));
    });
    rt.frame(0.0);
    match &rt.state.machine {
        HyperSearchState::Opening {
            origin,
            session,
            search,
            ..
        } => {
            assert_eq!(*origin, HyperSearchOrigin::Bar);
            assert_eq!(*session, 2, "the reopened session moves past Closing");
            assert_eq!(search.query, "note");
            assert_eq!(search.file_limit, 5);
            assert_eq!(search.request_id, QueryId(2));
        }
        other => panic!("expected Opening, got {other:?}"),
    }
    assert_eq!(
        host_rx.try_recv(),
        Ok(HyperSearchHostSignal::Show {
            owner: OverlayFocusId(42),
            keyboard: false,
        })
    );
    assert_eq!(
        host_rx.try_recv(),
        Ok(HyperSearchHostSignal::RequestKeys {
            owner: OverlayFocusId(42),
        })
    );
    assert!(host_rx.try_recv().is_err());
    assert_eq!(
        focus_rx.try_recv(),
        Ok(FocusCommand::Arm {
            owner: OverlayFocusId(42)
        })
    );
    match search_rx.try_recv() {
        Ok(SearchCommand::Query(query)) => {
            assert_eq!(query.request, QueryId(2));
            assert_eq!(query.text, "note");
            assert_eq!(query.file_limit, 5);
        }
        other => panic!("expected Query, got {other:?}"),
    }
    assert_eq!(rt.state.input.text, "note");

    rt.update(|surface, tx| {
        let _ = surface.apply_event(HyperSearchEvent::Released { restored: false }, tx);
    });
    rt.frame(0.0);
    assert!(
        matches!(rt.state.machine, HyperSearchState::Opening { .. }),
        "the stale Closing acknowledgement leaves the reopened overlay Opening"
    );
    assert!(
        host_rx.try_recv().is_err(),
        "no Hide is emitted for a stale release"
    );
}

#[test]
fn poll_fires_the_grace_timer_once_and_turns_unfocused() {
    let mut surface =
        HyperSearchSurface::fixture(HyperSearchState::closed(), Theme::Ios, tokens::ACCENT_CYAN);
    surface.overlay_id = OverlayFocusId(7);
    let mut rt = runtime(surface);
    rt.poll = Some(hypersearch_poll);
    rt.update(|s, tx| {
        let _ = s.apply_event(HyperSearchEvent::HotkeyPressed { file_limit: 7 }, tx);
    });
    assert!(matches!(
        rt.state.machine,
        HyperSearchState::Opening {
            focus: HyperSearchFocus::Requested,
            ..
        }
    ));
    assert!(rt.state.grace.is_some(), "the one-shot timer was armed");
    let fired = rt.update_if(|s, tx| hypersearch_poll(s, 0.16, tx));
    assert!(fired, "the 150 ms deadline changes the state");
    assert!(
        rt.state.machine.is_unfocused_hint(),
        "the one-shot 150 ms timer fired at its deadline"
    );
    assert!(rt.state.grace.is_none(), "the timer never re-arms");
}

#[test]
fn focus_gain_focuses_the_text_input_key() {
    let ui = SearchUiState {
        scope: SearchScope::Global,
        ..SearchUiState::default()
    };
    let surface = HyperSearchSurface::fixture(
        HyperSearchState::opening_fixture(
            HyperSearchFocus::Requested,
            HyperSearchOrigin::Hotkey,
            ui,
        ),
        Theme::Ios,
        tokens::ACCENT_CYAN,
    );
    let mut rt = runtime(surface);
    rt.update(|s, tx| hypersearch_focus(s, true, tx));
    rt.frame(0.01);
    let input = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(INPUT_KEY))
        .expect("the input field lays out");
    assert!(input.focused, "focus gain focuses {INPUT_KEY} explicitly");
}

#[test]
fn overlay_view_covers_visual_states_with_input_rows_actions_and_footer() {
    let results = runtime(HyperSearchSurface::fixture(
        HyperSearchState::open_fixture(global_fixture("note"), SearchPane::Results),
        Theme::Ios,
        tokens::ACCENT_CYAN,
    ));
    for key in [
        "hypersearch-panel",
        "hypersearch-input",
        "search-result-0",
        "search-actions-pane",
        "search-footer-hints",
    ] {
        assert!(
            results
                .elements()
                .iter()
                .any(|element| element.key.as_deref() == Some(key)),
            "overlay renders {key}"
        );
    }
    let text = all_text(&results);
    assert!(
        !results
            .elements()
            .iter()
            .any(|element| element.text.as_deref() == Some("Shift+Enter")),
        "footer never shows a plain Shift+Enter binding"
    );
    assert!(text.contains("Enter"));
    assert!(text.contains("Tab"));
    assert!(text.contains("Esc"));
    assert!(text.contains("Close"));
    assert!(!text.contains("Click to type"));

    let recent = runtime(HyperSearchSurface::fixture(
        HyperSearchState::open_fixture(global_fixture(""), SearchPane::Results),
        Theme::Ios,
        tokens::ACCENT_CYAN,
    ));
    assert!(has_text(&recent, "Recent"));

    let unfocused = runtime(HyperSearchSurface::fixture(
        HyperSearchState::opening_fixture(
            HyperSearchFocus::Unfocused,
            HyperSearchOrigin::Hotkey,
            global_fixture(""),
        ),
        Theme::Ios,
        tokens::ACCENT_CYAN,
    ));
    assert!(unfocused.find("hypersearch-unfocused-hint").is_some());
    assert!(unfocused.find("hypersearch-input").is_none());
    assert!(has_text(&unfocused, "Click to type"));

    let loading_ui = SearchUiState {
        scope: SearchScope::Global,
        query: String::from("note"),
        phase: SearchPhase::Loading,
        ..SearchUiState::default()
    };
    let loading = runtime(HyperSearchSurface::fixture(
        HyperSearchState::opening_fixture(
            HyperSearchFocus::Requested,
            HyperSearchOrigin::Hotkey,
            loading_ui,
        ),
        Theme::Ios,
        tokens::ACCENT_CYAN,
    ));
    assert!(has_text(&loading, "Searching..."));

    let unavailable = runtime(HyperSearchSurface::fixture(
        HyperSearchState::open_fixture(
            {
                let mut ui = SearchUiState::unavailable("The search worker could not start");
                ui.scope = SearchScope::Global;
                ui
            },
            SearchPane::Results,
        ),
        Theme::Ios,
        tokens::ACCENT_CYAN,
    ));
    assert!(has_text_containing(
        &unavailable,
        "Search is unavailable: The search worker could not start"
    ));

    let empty_snapshot = SearchSnapshot {
        request: QueryId(1),
        revision: Revision(1),
        query: String::new(),
        sections: Vec::new(),
        empty_reason: Some(String::from(
            "Start typing to search apps, files and the web",
        )),
        index: openotch_platform::search::IndexStatus::default(),
    };
    let mut empty_ui = SearchUiState::fixture("", empty_snapshot);
    empty_ui.scope = SearchScope::Global;
    let empty = runtime(HyperSearchSurface::fixture(
        HyperSearchState::open_fixture(empty_ui, SearchPane::Results),
        Theme::Ios,
        tokens::ACCENT_CYAN,
    ));
    assert!(has_text(
        &empty,
        "Start typing to search apps, files and the web"
    ));
}

#[test]
fn scenes_cover_the_expected_registry_and_theme_variants() {
    let names: Vec<&str> = HYPERSEARCH_SCENES.iter().map(|(name, _)| *name).collect();
    for expected in [
        "hypersearch-recent",
        "hypersearch-results",
        "hypersearch-actions",
        "hypersearch-unfocused",
        "hypersearch-loading",
        "hypersearch-empty",
        "hypersearch-unavailable",
        "hypersearch-material-results",
        "hypersearch-haze-results",
        "hypersearch-nothing-results",
    ] {
        assert!(names.contains(&expected), "scene registry has {expected}");
    }
    let spec = hypersearch_app_spec();
    assert_eq!(spec.fonts.len(), 3);
    assert_eq!(spec.families, ("Geist", "Geist Mono"));
    for (name, scene) in HYPERSEARCH_SCENES {
        let mut state = HyperSearchSurface::default();
        scene(&mut state);
        let mut rt = Runtime::new(
            state,
            hypersearch_view,
            (1280.0, 760.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        assert!(
            rt.find("hypersearch-panel").is_some(),
            "{name} renders the panel"
        );
        assert!(
            rt.find("search-footer-hints").is_some(),
            "{name} renders footer hints"
        );
    }
}

fn app_hit_ids(state: &HyperSearchSurface) -> Vec<AppId> {
    state
        .search_ui()
        .snapshot
        .iter()
        .flat_map(|snapshot| snapshot.sections.iter())
        .flat_map(|section| section.hits.iter())
        .filter_map(|hit| match &hit.icon {
            openotch_platform::search::IconRef::App(id) => Some(id.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn snapshot_apply_uploads_bounded_app_hit_icons_once_and_hide_clears_them() {
    use std::sync::{Arc, Mutex};

    use crate::taskbar::{AppIconBook, SharedAppIconBook};

    let snapshot = fixture_snapshot(SearchScope::Global, "notes", FIXTURE_NOW_UNIX_SECS);
    let hit_id = snapshot
        .sections
        .iter()
        .flat_map(|section| &section.hits)
        .find_map(|hit| match &hit.icon {
            openotch_platform::search::IconRef::App(id) => Some(id.clone()),
            _ => None,
        })
        .expect("global fixture app hit");
    let other_id = AppId::new(r"c:\openotch\apps\blueprintstudio.exe");
    let small = |fill: u8| {
        openotch_platform::taskbar::IconImage::new(2, 2, vec![fill; 16]).expect("2 x 2 RGBA")
    };
    let mut book = AppIconBook::default();
    assert!(book.set_catalog(vec![
        (hit_id.clone(), small(4)),
        (other_id.clone(), small(5)),
    ]));
    let shared: SharedAppIconBook = Arc::new(Mutex::new(book));
    let channels = HyperSearchChannels {
        icon_book: Some(shared),
        ..HyperSearchChannels::default()
    };
    let ui = SearchUiState {
        scope: SearchScope::Global,
        ..SearchUiState::default()
    };
    let mut surface = surface_with(
        HyperSearchState::open_fixture(ui, SearchPane::Results),
        channels,
    );
    let mut tx = openotch_ui::rune::Tx::default();
    assert!(surface.apply_event(
        HyperSearchEvent::Search(SearchUiEvent::Snapshot(snapshot)),
        &mut tx,
    ));
    assert!(
        SearchSurface::app_icon(&surface, &hit_id).is_some(),
        "the app hit resolves its uploaded icon"
    );
    assert!(
        SearchSurface::app_icon(&surface, &other_id).is_none(),
        "an app outside the snapshot stays lazy"
    );
    assert_eq!(
        surface.ensure_hit_icons(),
        0,
        "one upload per AppId per surface"
    );

    let mut blueprint = fixture_snapshot(SearchScope::Global, "blueprint", FIXTURE_NOW_UNIX_SECS);
    blueprint.request = QueryId(2);
    blueprint.revision = Revision(2);
    assert!(surface.apply_event(
        HyperSearchEvent::Search(SearchUiEvent::Snapshot(blueprint)),
        &mut tx,
    ));
    assert!(
        SearchSurface::app_icon(&surface, &other_id).is_some(),
        "the next snapshot uploads its app hit"
    );
    assert_eq!(surface.ensure_hit_icons(), 0);

    surface.apply_event(HyperSearchEvent::Escape, &mut tx);
    assert!(surface.machine.is_closed());
    assert!(
        SearchSurface::app_icon(&surface, &hit_id).is_none(),
        "hiding the overlay clears its uploaded pixels"
    );
}

#[test]
fn scene_app_hits_prefill_fixture_icons() {
    let scenes = HYPERSEARCH_SCENES;
    let (_, build) = scenes
        .iter()
        .find(|(candidate, _)| *candidate == "hypersearch-results")
        .expect("results scene is registered");
    let mut state = HyperSearchSurface::default();
    build(&mut state);
    assert!(state.channels.icon_book.is_some());
    let ids = app_hit_ids(&state);
    assert!(
        !ids.is_empty(),
        "the notes scene contains at least one app hit"
    );
    for id in &ids {
        assert!(
            SearchSurface::app_icon(&state, id).is_some(),
            "scene app hit {} resolves a prefilled fixture icon",
            id.as_str()
        );
    }
    for (name, build) in HYPERSEARCH_SCENES {
        let mut state = HyperSearchSurface::default();
        build(&mut state);
        for id in app_hit_ids(&state) {
            assert!(
                SearchSurface::app_icon(&state, &id).is_some(),
                "{name} app hit {} resolves a prefilled fixture icon",
                id.as_str()
            );
        }
    }
}

#[test]
fn app_hit_action_pane_uses_the_shared_app_icon() {
    use std::sync::{Arc, Mutex};

    use openotch_platform::search::HitKind;
    use openotch_platform::taskbar::IconImage;

    use crate::taskbar::AppIconBook;

    let mut ui = global_fixture("note");
    let app_hit = ui
        .hits()
        .find(|hit| hit.kind == HitKind::App)
        .cloned()
        .expect("the note query matches an app");
    let hit_id = match &app_hit.icon {
        openotch_platform::search::IconRef::App(id) => id.clone(),
        other => panic!("app hit icon must be App, got {other:?}"),
    };
    ui.selected = Some(app_hit.id.clone());
    ui.pane = SearchPane::Actions;
    ui.action_focus = Some(openotch_platform::search::SearchActionKind::Open);
    let mut book = AppIconBook::default();
    book.set_catalog(vec![(
        hit_id.clone(),
        IconImage::new(2, 2, vec![7u8; 16]).expect("2 x 2 RGBA"),
    )]);
    let channels = HyperSearchChannels {
        icon_book: Some(Arc::new(Mutex::new(book))),
        ..HyperSearchChannels::default()
    };
    let mut surface = surface_with(
        HyperSearchState::open_fixture(ui, SearchPane::Actions),
        channels,
    );
    assert_eq!(surface.ensure_hit_icons(), 1);
    assert!(SearchSurface::app_icon(&surface, &hit_id).is_some());
    let rt = runtime(surface);
    assert!(rt.find("search-action-header").is_some());
}

#[test]
fn confirm_dialog_keeps_hypersearch_open_until_finished_and_uses_honest_notice() {
    let ui = global_fixture("aurora");
    let hit = ui.selected_hit().expect("selected app hit").clone();
    let name = match &hit.target {
        openotch_platform::search::ActionTarget::App { name, .. } => name.clone(),
        other => panic!("expected app target, got {other:?}"),
    };
    let (action_tx, action_rx) = mpsc::sync_channel(4);
    let (host_tx, host_rx) = mpsc::channel();
    let mut surface = surface_with(
        HyperSearchState::open_fixture(ui, SearchPane::Results),
        HyperSearchChannels {
            search_action_tx: Some(action_tx),
            host_tx: Some(host_tx),
            ..HyperSearchChannels::default()
        },
    );
    surface.apply_surface_event(SearchUiEvent::SelectAction(SearchActionKind::Uninstall));
    let confirm = surface
        .search_ui()
        .confirm_uninstall
        .clone()
        .expect("dialog");
    assert_eq!(confirm.name, name);
    assert_eq!(confirm.focus, super::state::ConfirmButton::No);
    assert_eq!(
        surface.search_ui().pending_action,
        None,
        "no two-press arming"
    );
    assert!(surface.machine.is_visible());
    assert!(
        action_rx.try_recv().is_err(),
        "opening the dialog sends nothing"
    );

    let mut tx = Tx::default();
    let key = |key: Key| KeyEvent {
        key,
        mods: Mods::default(),
    };
    assert!(hypersearch_key_preview(
        &mut surface,
        &key(Key::Text(String::from("x"))),
        &mut tx
    ));
    assert!(surface.search_ui().confirm_uninstall.is_some());
    assert!(hypersearch_key_preview(
        &mut surface,
        &key(Key::Escape),
        &mut tx
    ));
    assert!(surface.search_ui().confirm_uninstall.is_none());
    assert!(
        !surface.machine.is_closed(),
        "Escape cancels the popup only, keeping HyperSearch open"
    );

    surface.apply_surface_event(SearchUiEvent::SelectAction(SearchActionKind::Uninstall));
    assert!(hypersearch_key_preview(
        &mut surface,
        &key(Key::Right),
        &mut tx
    ));
    assert_eq!(
        surface
            .search_ui()
            .confirm_uninstall
            .as_ref()
            .map(|c| c.focus),
        Some(super::state::ConfirmButton::Yes)
    );
    assert!(hypersearch_key_preview(
        &mut surface,
        &key(Key::Enter),
        &mut tx
    ));
    let request = match action_rx.try_recv() {
        Ok(SearchActionCommand::Execute(request)) => request,
        other => panic!("expected Execute, got {other:?}"),
    };
    assert_eq!(request.action, SearchAction::Uninstall);
    assert!(
        request.id.0 > 0,
        "action ids are process-global and monotonic"
    );
    assert!(surface.search_ui().confirm_uninstall.is_none());
    assert!(surface.search_ui().pending_action.is_some());
    assert!(
        surface.machine.is_visible(),
        "overlay stays open while running"
    );
    assert!(host_rx.try_recv().is_err(), "no Hide or HandOff while open");
    let _ = hypersearch_key_preview(&mut surface, &key(Key::Enter), &mut tx);
    assert!(action_rx.try_recv().is_err(), "Yes sends only once");

    surface.apply_surface_event(action_event(
        openotch_platform::search::SearchActionEvent::Finished {
            id: request.id,
            action: SearchAction::Uninstall,
            result: ActionResult::DoneUninstall(UninstallVia::Direct),
        },
    ));
    assert!(surface.search_ui().pending_action.is_none());
    assert!(
        surface.machine.is_visible(),
        "overlay stays open after finish"
    );
    let direct_notice = format!("Opened the uninstaller for {name}. Finish in its window.");
    assert_eq!(
        surface.search_ui().notice.as_deref(),
        Some(direct_notice.as_str())
    );
    assert!(
        host_rx.try_recv().is_err(),
        "the finished notice never hides"
    );

    // Apps settings route uses the exact second sentence.
    surface.apply_surface_event(SearchUiEvent::SelectAction(SearchActionKind::Uninstall));
    surface.apply_surface_event(SearchUiEvent::ConfirmMove(1));
    surface.apply_surface_event(SearchUiEvent::ConfirmYes);
    let request = match action_rx.try_recv() {
        Ok(SearchActionCommand::Execute(request)) => request,
        other => panic!("expected Execute, got {other:?}"),
    };
    surface.apply_surface_event(action_event(
        openotch_platform::search::SearchActionEvent::Finished {
            id: request.id,
            action: SearchAction::Uninstall,
            result: ActionResult::DoneUninstall(UninstallVia::AppsSettings),
        },
    ));
    let settings_notice = format!("Opened Apps settings. Finish uninstalling {name} there.");
    assert_eq!(
        surface.search_ui().notice.as_deref(),
        Some(settings_notice.as_str())
    );
    assert!(surface.machine.is_visible());
}

#[test]
fn confirm_failure_keeps_hypersearch_open_with_reason() {
    let ui = global_fixture("aurora");
    let (action_tx, action_rx) = mpsc::sync_channel(2);
    let mut surface = surface_with(
        HyperSearchState::open_fixture(ui, SearchPane::Results),
        HyperSearchChannels {
            search_action_tx: Some(action_tx),
            ..HyperSearchChannels::default()
        },
    );
    surface.apply_surface_event(SearchUiEvent::SelectAction(SearchActionKind::Uninstall));
    surface.apply_surface_event(SearchUiEvent::ConfirmYes);
    let request = match action_rx.try_recv() {
        Ok(SearchActionCommand::Execute(request)) => request,
        other => panic!("expected Execute, got {other:?}"),
    };
    surface.apply_surface_event(action_event(
        openotch_platform::search::SearchActionEvent::Finished {
            id: request.id,
            action: SearchAction::Uninstall,
            result: ActionResult::Failed(String::from("The uninstaller could not start")),
        },
    ));
    assert!(surface.search_ui().pending_action.is_none());
    assert!(
        surface.machine.is_visible(),
        "failure keeps the overlay open"
    );
    assert!(surface.search_ui().snapshot.is_some());
    assert_eq!(
        surface.search_ui().notice.as_deref(),
        Some("The uninstaller could not start")
    );
}

#[test]
fn msix_confirm_copy_progress_and_finish_keep_hypersearch_open() {
    let ui = global_fixture("cobalt");
    let hit = ui.selected_hit().expect("cobalt app hit").clone();
    let (name, aumid) = match &hit.target {
        ActionTarget::App {
            name,
            launcher: CatalogLauncher::Aumid(aumid),
            ..
        } => (name.clone(), aumid.clone()),
        other => panic!("expected packaged app hit, got {other:?}"),
    };
    assert_eq!(name, "Cobalt Mail");
    assert_eq!(aumid, "Openotch.Synthetic.CobaltMail!App");
    let (action_tx, action_rx) = mpsc::sync_channel(4);
    let (search_tx, search_rx) = mpsc::channel();
    let (host_tx, host_rx) = mpsc::channel();
    let surface = surface_with(
        HyperSearchState::open_fixture(ui, SearchPane::Results),
        HyperSearchChannels {
            search_action_tx: Some(action_tx),
            search_tx: Some(search_tx),
            host_tx: Some(host_tx),
            ..HyperSearchChannels::default()
        },
    );
    let mut rt = runtime(surface);
    rt.update(|s, _| {
        s.apply_surface_event(SearchUiEvent::SelectAction(SearchActionKind::Uninstall));
    });
    rt.frame(0.0);
    let msix_body = "Windows will close Cobalt Mail and remove it for your account, or open Apps settings for you to finish.";
    assert!(
        has_text(&rt, msix_body),
        "the MSIX confirm copy names the close/remove behavior"
    );
    assert!(has_text(&rt, "Uninstall Cobalt Mail?"));
    assert!(rt.state.search_ui().confirm_uninstall.is_some());
    assert!(rt.elements().iter().any(|element| {
        element.key.as_deref() == Some("uninstall-confirm-no") && element.focused
    }));

    rt.update(|s, _| {
        s.apply_surface_event(SearchUiEvent::ConfirmYes);
    });
    let request = match action_rx.try_recv() {
        Ok(SearchActionCommand::Execute(request)) => request,
        other => panic!("expected Execute, got {other:?}"),
    };
    assert_eq!(request.action, SearchAction::Uninstall);
    assert_eq!(
        rt.state
            .search_ui()
            .pending_action
            .as_ref()
            .map(|pending| pending.progress),
        Some(None),
        "no percentage arrives before progress is reported"
    );
    rt.update(|s, _| {
        s.apply_surface_event(action_event(SearchActionEvent::Progress {
            id: request.id,
            action: SearchAction::Uninstall,
            progress: ActionProgress::Uninstall { percent: Some(42) },
        }));
    });
    rt.frame(0.0);
    let pending_row = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("search-action-uninstall"))
        .expect("pending Uninstall row");
    assert_eq!(
        pending_row.label.as_deref(),
        Some("Removing Cobalt Mail... 42%"),
        "the pending row announces the name and percent"
    );
    assert!(
        has_text(&rt, "Removing Cobalt Mail...") && has_text(&rt, "42%"),
        "in-flight progress shows text and percent without truncating it"
    );
    assert!(
        rt.find("uninstall-confirm-popup").is_none(),
        "no dialog or cancel control remains after Yes"
    );
    assert!(rt.elements().iter().all(|element| {
        !element
            .key
            .as_deref()
            .is_some_and(|key| key.starts_with("uninstall-confirm-"))
    }));
    assert!(rt.elements().iter().all(|element| {
        !element
            .text
            .as_deref()
            .is_some_and(|text| text.to_ascii_lowercase().contains("cancel"))
    }));
    assert!(
        rt.elements()
            .iter()
            .all(|element| element.role != "progressbar"),
        "progress is text only in this slice"
    );
    rt.update(|s, _| {
        s.apply_surface_event(action_event(SearchActionEvent::Progress {
            id: ActionId(99),
            action: SearchAction::Uninstall,
            progress: ActionProgress::Uninstall { percent: Some(5) },
        }));
    });
    assert_eq!(
        rt.state
            .search_ui()
            .pending_action
            .as_ref()
            .and_then(|pending| pending.progress),
        Some(42),
        "stale progress is ignored"
    );
    rt.update(|s, _| {
        s.apply_surface_event(action_event(SearchActionEvent::Finished {
            id: request.id,
            action: SearchAction::Uninstall,
            result: ActionResult::DoneUninstall(UninstallVia::Msix),
        }));
    });
    rt.frame(0.0);
    assert!(rt.state.search_ui().pending_action.is_none());
    assert!(
        rt.state.machine.is_visible(),
        "the overlay stays open with the honest notice"
    );
    assert!(has_text(&rt, "Windows finished removing Cobalt Mail."));
    assert!(rt.find("search-action-uninstall").is_none() || has_text(&rt, "Uninstall"));
    assert_eq!(
        search_rx.try_recv(),
        Ok(SearchCommand::RefreshAux),
        "the overlay requests one search refresh"
    );
    assert_eq!(
        host_rx.try_recv(),
        Ok(HyperSearchHostSignal::RefreshAfterUninstall),
        "the host receives one catalog refresh request"
    );
    assert!(search_rx.try_recv().is_err());
    assert!(host_rx.try_recv().is_err());
    assert!(action_rx.try_recv().is_err(), "nothing else is sent");
}

#[test]
fn msix_progress_scene_shows_removing_text_without_cancel() {
    let (_, build) = HYPERSEARCH_SCENES
        .iter()
        .find(|(name, _)| *name == "hypersearch-msix-progress")
        .expect("progress scene");
    let mut surface = HyperSearchSurface::default();
    build(&mut surface);
    assert!(surface.machine.is_visible());
    assert_eq!(
        surface
            .search_ui()
            .pending_action
            .as_ref()
            .and_then(|pending| pending.progress),
        Some(42)
    );
    assert!(surface.search_ui().confirm_uninstall.is_none());
    let rt = runtime(surface);
    let pending_row = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("search-action-uninstall"))
        .expect("pending Uninstall row");
    assert_eq!(
        pending_row.label.as_deref(),
        Some("Removing Cobalt Mail... 42%")
    );
    assert!(has_text(&rt, "Removing Cobalt Mail...") && has_text(&rt, "42%"));
    assert!(rt.find("uninstall-confirm-popup").is_none());
    assert!(rt.elements().iter().all(|element| {
        !element
            .key
            .as_deref()
            .is_some_and(|key| key.starts_with("uninstall-confirm-"))
    }));
    assert!(
        rt.elements()
            .iter()
            .all(|element| element.role != "progressbar")
    );
}

#[test]
fn confirm_scenes_register_for_each_theme_and_render_modal_no_default() {
    let names: Vec<&str> = HYPERSEARCH_SCENES.iter().map(|(name, _)| *name).collect();
    for expected in [
        "hypersearch-app-actions",
        "hypersearch-confirm",
        "hypersearch-msix-confirm",
        "hypersearch-msix-progress",
        "hypersearch-material-confirm",
        "hypersearch-haze-confirm",
        "hypersearch-nothing-confirm",
    ] {
        assert!(names.contains(&expected), "missing scene {expected}");
    }
    for (name, build) in HYPERSEARCH_SCENES {
        if !name.ends_with("-confirm") {
            continue;
        }
        let mut surface = HyperSearchSurface::default();
        build(&mut surface);
        assert!(
            surface.search_ui().confirm_uninstall.is_some(),
            "{name} opens the confirm dialog"
        );
        assert!(surface.machine.is_visible());
        let rt = runtime(surface);
        let popup = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("uninstall-confirm-popup"))
            .unwrap_or_else(|| panic!("{name} dialog"));
        assert_eq!(popup.role, "dialog");
        assert!(
            popup
                .label
                .as_deref()
                .is_some_and(|label| label.starts_with("Uninstall ") && label.ends_with('?')),
            "{name} title"
        );
        let body = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("uninstall-confirm-body"))
            .unwrap_or_else(|| panic!("{name} body"));
        if name.contains("msix") {
            assert_eq!(
                body.text.as_deref(),
                Some(
                    "Windows will close Cobalt Mail and remove it for your account, or open Apps settings for you to finish."
                ),
                "{name} states the app closes and is removed for this account"
            );
        } else {
            assert_eq!(
                body.text.as_deref(),
                Some(
                    "This opens the app's uninstaller or Apps settings. Windows may ask for permission."
                ),
                "{name} keeps the classic uninstall confirmation copy"
            );
        }
        let no = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("uninstall-confirm-no"))
            .expect("No button");
        assert!(no.focused, "{name} focuses No");
        let yes = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("uninstall-confirm-yes"))
            .expect("Yes button");
        assert_ne!(yes.fill, no.fill, "{name} emphasises Yes");
        let field = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("hypersearch-input"))
            .expect("overlay field");
        assert!(field.inert, "{name} background field is inert");
    }
    let mut surface = HyperSearchSurface::default();
    for (name, build) in HYPERSEARCH_SCENES {
        if *name == "hypersearch-app-actions" {
            build(&mut surface);
        }
    }
    let rt = runtime(surface);
    let uninstall = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("search-action-uninstall"))
        .expect("Uninstall row");
    assert!(uninstall.focusable, "Uninstall is enabled for the app hit");
    assert_eq!(uninstall.label.as_deref(), Some("Uninstall"));
}

#[test]
fn reopened_hypersearch_allocates_a_new_increasing_action_id() {
    let (action_tx, action_rx) = mpsc::sync_channel(4);
    let mut ids = Vec::new();
    for _open in 0..2 {
        let mut surface = surface_with(
            HyperSearchState::open_fixture(global_fixture("aurora"), SearchPane::Results),
            HyperSearchChannels {
                search_action_tx: Some(action_tx.clone()),
                ..HyperSearchChannels::default()
            },
        );
        surface.apply_surface_event(SearchUiEvent::SelectAction(SearchActionKind::Uninstall));
        surface.apply_surface_event(SearchUiEvent::ConfirmYes);
        match action_rx.try_recv() {
            Ok(SearchActionCommand::Execute(request)) => {
                ids.push(request.id);
                surface.apply_surface_event(action_event(
                    openotch_platform::search::SearchActionEvent::Finished {
                        id: request.id,
                        action: SearchAction::Uninstall,
                        result: ActionResult::DoneUninstall(UninstallVia::Direct),
                    },
                ));
            }
            other => panic!("expected Execute, got {other:?}"),
        }
    }
    assert!(
        ids[1] > ids[0] && ids[0].0 > 0,
        "reopening HyperSearch allocates a strictly newer action id: {ids:?}"
    );
}

#[test]
fn set_appearance_repaints_an_open_surface_with_new_theme_and_accent() {
    let (opening, _) = open_hotkey();
    let (open, _) = step(opening, HyperSearchEvent::FocusGained);
    let mut actual = surface_with(open.clone(), HyperSearchChannels::default());
    assert!(
        !actual.set_appearance(Theme::Ios, tokens::ACCENT_CYAN),
        "storing the current appearance is a no-op"
    );
    let accent = tokens::HAZE_ACCENT;
    assert!(
        actual.set_appearance(Theme::Haze, accent),
        "a theme or accent change is reported"
    );
    assert!(!actual.set_appearance(Theme::Haze, accent));
    assert_eq!(actual.theme, Theme::Haze);
    assert_eq!(actual.accent, accent);
    assert_eq!(
        actual.machine, open,
        "changing the appearance never resets the open search"
    );
    assert_eq!(
        actual.input.text,
        HyperSearchSurface::fixture(open.clone(), Theme::Ios, tokens::ACCENT_CYAN)
            .input
            .text,
        "the query field keeps its text"
    );

    let mut expected = HyperSearchSurface::fixture(open.clone(), Theme::Haze, accent);
    expected.overlay_id = actual.overlay_id;
    let style = |surface: HyperSearchSurface| {
        let rt = runtime(surface);
        rt.elements()
            .into_iter()
            .map(|element| {
                (
                    element.key,
                    element.role,
                    element.text,
                    [
                        element.rect[0].round() as i32,
                        element.rect[1].round() as i32,
                        element.rect[2].round() as i32,
                        element.rect[3].round() as i32,
                    ],
                    element.fill,
                    element.text_color,
                )
            })
            .collect::<Vec<_>>()
    };
    let actual_style = style(actual);
    let expected_style = style(expected);
    assert_eq!(
        actual_style, expected_style,
        "the updated surface paints exactly the new theme and accent tokens"
    );
    let old_style = style(surface_with(open, HyperSearchChannels::default()));
    assert_ne!(
        actual_style, old_style,
        "the old theme and accent render differently, so the update is visible"
    );
}

#[test]
fn open_from_bar_while_opening_re_emits_show_and_request_keys() {
    let (opening, first) = step(
        HyperSearchState::closed(),
        HyperSearchEvent::OpenFromBar {
            seed: String::from("note"),
            file_limit: 7,
        },
    );
    assert!(matches!(opening, HyperSearchState::Opening { .. }));
    assert!(first.contains(&HyperSearchEffects::RequestKeys));
    let (again, effects) = step(
        opening.clone(),
        HyperSearchEvent::OpenFromBar {
            seed: String::from("notes"),
            file_limit: 5,
        },
    );
    match &again {
        HyperSearchState::Opening {
            focus,
            origin,
            session,
            search,
        } => {
            assert_eq!(*focus, HyperSearchFocus::Requested);
            assert_eq!(*origin, HyperSearchOrigin::Bar);
            assert_eq!(*session, 1, "the re-drive keeps the same session");
            assert_eq!(search.query, "notes");
            assert_eq!(search.file_limit, 5);
            assert_eq!(search.phase, SearchPhase::Loading);
            assert_eq!(search.request_id, QueryId(2));
        }
        other => panic!("expected Opening, got {other:?}"),
    }
    assert!(effects.contains(&HyperSearchEffects::Show {
        session: 1,
        keyboard: false,
    }));
    assert!(effects.contains(&HyperSearchEffects::ArmFocus));
    assert!(effects.contains(&HyperSearchEffects::RequestKeys));
    assert!(effects.contains(&HyperSearchEffects::StartGraceTimer { session: 1 }));
    let query = effects
        .iter()
        .find_map(|effect| match effect {
            HyperSearchEffects::Search(SearchUiEffects::SendQuery(query)) => Some(query),
            _ => None,
        })
        .expect("re-entry sends the new seed query");
    assert_eq!(query.text, "notes");
    assert_eq!(query.request, QueryId(2));
    assert_eq!(query.file_limit, 5);

    // An unfocused Opening (grace elapsed) also re-enters cleanly.
    let (unfocused, _) = step(opening, HyperSearchEvent::GraceTimer { session: 1 });
    assert!(unfocused.is_unfocused_hint());
    let (rearmed, effects) = step(
        unfocused,
        HyperSearchEvent::OpenFromBar {
            seed: String::new(),
            file_limit: 7,
        },
    );
    assert!(matches!(
        rearmed,
        HyperSearchState::Opening {
            focus: HyperSearchFocus::Requested,
            ..
        }
    ));
    assert!(effects.contains(&HyperSearchEffects::RequestKeys));
}

#[test]
fn opening_surface_re_emits_host_signals_and_open_failed_sets_an_honest_notice() {
    let (opening, _) = step(
        HyperSearchState::closed(),
        HyperSearchEvent::OpenFromBar {
            seed: String::from("note"),
            file_limit: 7,
        },
    );
    let (host_tx, host_rx) = mpsc::channel();
    let (focus_tx, focus_rx) = mpsc::channel();
    let surface = surface_with(
        opening,
        HyperSearchChannels {
            host_tx: Some(host_tx),
            focus_tx: Some(focus_tx),
            ..HyperSearchChannels::default()
        },
    );
    let mut rt = runtime(surface);
    rt.update(|surface, tx| {
        surface.apply_event(
            HyperSearchEvent::OpenFromBar {
                seed: String::from("notes"),
                file_limit: 7,
            },
            tx,
        );
    });
    rt.frame(0.0);
    assert_eq!(
        host_rx.try_recv(),
        Ok(HyperSearchHostSignal::Show {
            owner: OverlayFocusId(42),
            keyboard: false,
        }),
        "Opening re-entry re-emits Show"
    );
    assert_eq!(
        host_rx.try_recv(),
        Ok(HyperSearchHostSignal::RequestKeys {
            owner: OverlayFocusId(42),
        }),
        "Opening re-entry asks for keys again"
    );
    assert!(host_rx.try_recv().is_err());
    assert!(
        focus_rx.try_recv().is_ok(),
        "ArmFocus reaches the focus broker"
    );
    assert_eq!(rt.state.input.text, "notes");
    assert_eq!(
        rt.state
            .machine
            .search()
            .map(|search| search.query.as_str()),
        Some("notes")
    );

    // A visible overlay carries the failure notice; a closed one has no
    // surface to show it and reports false so the bar can name the failure.
    rt.update(|surface, _tx| {
        assert!(surface.open_failed("  The overlay window could not be created  "));
    });
    rt.frame(0.0);
    assert_eq!(
        rt.state
            .machine
            .search()
            .and_then(|search| search.notice.as_deref()),
        Some("The overlay window could not be created")
    );
    rt.update(|surface, _tx| {
        assert!(!surface.open_failed("The overlay window could not be created"));
    });
    rt.frame(0.0);
    let mut closed = surface_with(HyperSearchState::closed(), HyperSearchChannels::default());
    assert!(!closed.open_failed("no overlay"));
    assert!(closed.machine.is_closed());

    let (opening, _) = step(
        HyperSearchState::closed(),
        HyperSearchEvent::OpenFromBar {
            seed: String::new(),
            file_limit: 7,
        },
    );
    let mut blank = surface_with(opening, HyperSearchChannels::default());
    assert!(blank.open_failed("   "));
    assert_eq!(
        blank
            .machine
            .search()
            .and_then(|search| search.notice.as_deref()),
        Some("HyperSearch could not open")
    );
}

#[test]
fn haze_overlay_uses_the_pixelperch_pill_card_and_cyan_selection() {
    let ui = global_fixture("notes");
    let surface = HyperSearchSurface::fixture(
        HyperSearchState::open_fixture(ui.clone(), SearchPane::Results),
        Theme::Haze,
        tokens::HAZE_ACCENT,
    );
    let mut rt = runtime(surface);
    let field = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("hypersearch-field"))
        .expect("Haze field pill");
    assert_eq!((field.rect[2], field.rect[3]), (720.0, 48.0));
    assert_eq!(field.radius, 18.0);
    let card = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("hypersearch-card"))
        .expect("Haze result card");
    assert_eq!(card.radius, 22.0);
    assert_eq!(card.rect[2], 720.0);
    assert!((card.rect[1] - (field.rect[1] + 48.0 + 8.0)).abs() <= 0.6);
    assert!(rt.find("hypersearch-input").is_some());
    assert!(rt.find("search-results").is_some());
    assert!(rt.find("search-footer-hints").is_some());
    assert!(has_text_containing(&rt, "notes"));

    let rows: Vec<_> = rt
        .elements()
        .into_iter()
        .filter(|element| {
            element
                .key
                .as_deref()
                .is_some_and(|key| key.starts_with("search-result-"))
        })
        .collect();
    assert!(rows.len() >= 2, "the notes fixture renders several rows");
    for row in &rows {
        assert_eq!(row.role, "option");
        assert_eq!(row.rect[3], 38.0);
        assert_eq!(row.radius, 11.0);
        assert!(row.focusable);
    }
    let accent = |fill: openotch_ui::rune::Color| fill.g > 0.6 && fill.b > 0.6 && fill.a > 0.9;
    let selected: Vec<_> = rows.iter().filter(|row| accent(row.fill)).collect();
    assert_eq!(selected.len(), 1, "one selected accent row");
    let selected_title = selected[0]
        .label
        .as_deref()
        .and_then(|label| label.split(": ").next())
        .expect("selected row label");
    assert!(
        rt.elements().iter().any(|element| {
            element.text.as_deref() == Some(selected_title)
                && element
                    .text_color
                    .is_some_and(|color| color.r < 0.05 && color.g < 0.05 && color.b < 0.05)
        }),
        "selected title draws in dark ink"
    );
    assert!(
        rows.iter().any(|row| row.fill == tokens::TRANSPARENT),
        "unselected rows stay clear over the glass card"
    );
    assert!(has_text(&rt, "File") || has_text(&rt, "Folder") || has_text(&rt, "App"));

    // Moving the selection repaints exactly the newly chosen row in the accent.
    let second = rt
        .state
        .search_ui()
        .snapshot
        .as_ref()
        .into_iter()
        .flat_map(|snapshot| snapshot.sections.iter())
        .flat_map(|section| section.hits.iter())
        .filter(|hit| rt.state.search_ui().selected.as_ref() != Some(&hit.id))
        .map(|hit| hit.id.clone())
        .next()
        .expect("an unselected hit");
    rt.update(|surface, _| surface.apply_surface_event(SearchUiEvent::SelectHit(second)));
    rt.frame(0.0);
    let rows: Vec<_> = rt
        .elements()
        .into_iter()
        .filter(|element| {
            element
                .key
                .as_deref()
                .is_some_and(|key| key.starts_with("search-result-"))
        })
        .collect();
    assert_eq!(
        rows.iter().filter(|row| accent(row.fill)).count(),
        1,
        "selection moved to one row"
    );
    assert_ne!(
        rows[0].fill, rows[1].fill,
        "the new second row takes the accent"
    );

    // The action pane stays reachable inside the same Haze card.
    let mut action_ui = ui;
    action_ui.pane = SearchPane::Actions;
    let actions = HyperSearchSurface::fixture(
        HyperSearchState::open_fixture(action_ui, SearchPane::Actions),
        Theme::Haze,
        tokens::HAZE_ACCENT,
    );
    let actions = runtime(actions);
    assert!(actions.find("hypersearch-card").is_some());
    assert!(actions.find("search-actions-pane").is_some());
    assert!(actions.find("search-footer-hints").is_some());

    // The unfocused hint keeps the PixelPerch pill shape.
    let unfocused = HyperSearchSurface::fixture(
        HyperSearchState::opening_fixture(
            HyperSearchFocus::Unfocused,
            HyperSearchOrigin::Hotkey,
            global_fixture(""),
        ),
        Theme::Haze,
        tokens::HAZE_ACCENT,
    );
    let unfocused = runtime(unfocused);
    assert!(unfocused.find("hypersearch-unfocused-hint").is_some());
    assert!(unfocused.find("hypersearch-input").is_none());
    assert_eq!(
        unfocused
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("hypersearch-field"))
            .expect("unfocused pill")
            .radius,
        18.0
    );
}

#[test]
fn haze_overlay_field_and_card_use_the_glass_recipe() {
    let surface = || {
        HyperSearchSurface::fixture(
            HyperSearchState::open_fixture(global_fixture("notes"), SearchPane::Results),
            Theme::Haze,
            tokens::HAZE_ACCENT,
        )
    };
    let rt = runtime(surface());
    let field = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("hypersearch-field"))
        .expect("Haze field pill");
    let card = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("hypersearch-card"))
        .expect("Haze result card");
    assert_eq!(field.fill, openotch_ui::haze_tokens::HAZE_GLASS_FALLBACK);
    assert_eq!(card.fill, openotch_ui::haze_tokens::HAZE_GLASS_FALLBACK);
    assert_eq!(field.backdrop_blur, 0.0);
    assert!(rt.system_materials().is_empty());

    let _scope = crate::glass::scope_glass_native(true);
    let rt = runtime(surface());
    let field = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("hypersearch-field"))
        .expect("Haze field pill");
    let card = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("hypersearch-card"))
        .expect("Haze result card");
    assert_eq!(field.fill, openotch_ui::haze_tokens::HAZE_GLASS_FALLBACK);
    assert_eq!(card.fill, openotch_ui::haze_tokens::HAZE_GLASS_FALLBACK);
    assert!(
        (field.fill.a - 0.60).abs() < 1e-3 && (card.fill.a - 0.60).abs() < 1e-3,
        "authored Haze HyperSearch stays translucent natively"
    );
    assert!(
        rt.system_materials().is_empty(),
        "native Haze HyperSearch never requests host Acrylic"
    );
}

#[test]
fn themed_hypersearch_scenes_frost_the_fixture_wallpaper() {
    for theme in [Theme::Ios, Theme::Material, Theme::Nthing, Theme::Haze] {
        let surface = HyperSearchSurface::fixture(
            HyperSearchState::open_fixture(global_fixture("notes"), SearchPane::Results),
            theme,
            tokens::ACCENT_CYAN,
        )
        .with_fixture_wallpaper(crate::glass::FIXTURE_GLASS_BLUR);
        let rt = runtime(surface);
        assert!(
            rt.find("fixture-wallpaper").is_some(),
            "{theme:?} HyperSearch scene paints the fixture wallpaper"
        );
        let key = if theme == Theme::Haze {
            "hypersearch-field"
        } else {
            "hypersearch-panel"
        };
        let glass = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("{theme:?} {key} is laid out"));
        assert_eq!(
            glass.backdrop_blur,
            crate::glass::FIXTURE_GLASS_BLUR,
            "{theme:?} {key} frosts the fixture wallpaper"
        );
        assert!(
            rt.system_materials().is_empty(),
            "{theme:?} headless scene paints the dense fallback, not host Glass"
        );

        let mut native = HyperSearchSurface::fixture(
            HyperSearchState::open_fixture(global_fixture("notes"), SearchPane::Results),
            theme,
            tokens::ACCENT_CYAN,
        );
        native.native_glass = true;
        let rt = runtime(native);
        assert!(
            rt.find("fixture-wallpaper").is_none(),
            "{theme:?} live overlay adds no wallpaper"
        );
        let expects_material = matches!(theme, Theme::Ios | Theme::Material);
        assert_eq!(
            !rt.system_materials().is_empty(),
            expects_material,
            "{theme:?} host Glass follows the theme recipe; Haze and Nothing stay authored"
        );
    }
}
