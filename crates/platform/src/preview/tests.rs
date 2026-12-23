//! Fake-only tests for the preview host port, model and controller.
//!
//! No test creates a native window, touches DWM, posts `SC_CLOSE` or activates
//! a real window; the production backend is never constructed here.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::mpsc;

use super::controller::{HostController, HostSignal, PreviewBackend};
use super::fake::FakePreviewHost;
use super::model::{RawPreviewWindow, sanitize_reason, sanitize_title, select_windows};
use super::{
    LivePreviewHost, MAX_PREVIEW_TITLE_CHARS, MAX_PREVIEW_WINDOWS, PreviewCard, PreviewCardSpec,
    PreviewCommand, PreviewEvent, PreviewFallback, PreviewHost, PreviewHostError, PreviewPoint,
    PreviewRect, PreviewSize, PreviewSkin, PreviewWindow, PreviewWindowId, WindowQuery,
};
use crate::taskbar::AppId;

/// Backend calls recorded by the fake in order.
#[derive(Clone, Debug, PartialEq)]
enum Call {
    /// `query_windows` with the requested app.
    Query(AppId),
    /// `show` with the normalized card count.
    Show(usize, u16),
    /// `move_spec` with the normalized card count.
    Move(usize, u16),
    /// `hide`.
    Hide,
    /// `close_window`.
    Close(PreviewWindowId),
    /// `activate_window`.
    Activate(PreviewWindowId),
    /// `recompute_dpi`.
    RecomputeDpi,
    /// `shutdown`.
    Shutdown,
}

/// Recording fake backend with injectable failures, signals and registrations.
struct FakeBackend {
    /// Calls in order.
    calls: Vec<Call>,
    /// Windows currently registered as thumbnails.
    registered: Vec<PreviewWindowId>,
    /// Answer returned by `query_windows`.
    query: WindowQuery,
    /// Optional override returned by `show` and `move_spec`.
    resolved: Option<WindowQuery>,
    /// Injectable command failures.
    fail_query: Option<String>,
    fail_show: Option<String>,
    fail_move: Option<String>,
    fail_hide: Option<String>,
    fail_close: Option<String>,
    fail_activate: Option<String>,
    fail_dpi: Option<String>,
    /// Queued signals for `poll_signals`.
    signals: VecDeque<HostSignal>,
    /// How many times `poll_signals` was called.
    poll_calls: usize,
    /// How many times `shutdown` was called.
    shutdown_calls: usize,
    /// Shared counter observed after the controller (and backend) is dropped.
    shared_shutdowns: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}

impl FakeBackend {
    /// An empty fake backend with no windows.
    fn new() -> Self {
        Self {
            calls: Vec::new(),
            registered: Vec::new(),
            query: WindowQuery::default(),
            resolved: None,
            fail_query: None,
            fail_show: None,
            fail_move: None,
            fail_hide: None,
            fail_close: None,
            fail_activate: None,
            fail_dpi: None,
            signals: VecDeque::new(),
            poll_calls: 0,
            shutdown_calls: 0,
            shared_shutdowns: std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0)),
        }
    }

    /// Replace the fake's registered set with the spec's cards (max 18).
    fn apply(&mut self, spec: &PreviewCardSpec) {
        self.registered = spec.cards.iter().map(|card| card.window).collect();
    }

    /// The current resolved answer for show/move.
    fn resolved_query(&self) -> WindowQuery {
        self.resolved.clone().unwrap_or_else(|| self.query.clone())
    }
}

impl PreviewBackend for FakeBackend {
    fn query_windows(&mut self, app: &AppId) -> Result<WindowQuery, String> {
        self.calls.push(Call::Query(app.clone()));
        if let Some(reason) = &self.fail_query {
            return Err(reason.clone());
        }
        Ok(self.query.clone())
    }

    fn show(&mut self, spec: &PreviewCardSpec) -> Result<WindowQuery, String> {
        self.calls
            .push(Call::Show(spec.cards.len(), spec.scale_percent));
        if let Some(reason) = &self.fail_show {
            return Err(reason.clone());
        }
        self.apply(spec);
        Ok(self.resolved_query())
    }

    fn move_spec(&mut self, spec: &PreviewCardSpec) -> Result<WindowQuery, String> {
        self.calls
            .push(Call::Move(spec.cards.len(), spec.scale_percent));
        if let Some(reason) = &self.fail_move {
            return Err(reason.clone());
        }
        self.apply(spec);
        Ok(self.resolved_query())
    }

    fn hide(&mut self) -> Result<(), String> {
        self.calls.push(Call::Hide);
        self.registered.clear();
        match &self.fail_hide {
            Some(reason) => Err(reason.clone()),
            None => Ok(()),
        }
    }

    fn close_window(&mut self, window: PreviewWindowId) -> Result<(), String> {
        self.calls.push(Call::Close(window));
        if let Some(reason) = &self.fail_close {
            return Err(reason.clone());
        }
        self.registered.retain(|registered| *registered != window);
        Ok(())
    }

    fn activate_window(&mut self, window: PreviewWindowId) -> Result<(), String> {
        self.calls.push(Call::Activate(window));
        match &self.fail_activate {
            Some(reason) => Err(reason.clone()),
            None => Ok(()),
        }
    }

    fn recompute_dpi(&mut self) -> Result<(), String> {
        self.calls.push(Call::RecomputeDpi);
        match &self.fail_dpi {
            Some(reason) => Err(reason.clone()),
            None => Ok(()),
        }
    }

    fn poll_signals(&mut self) -> Option<HostSignal> {
        self.poll_calls += 1;
        self.signals.pop_front()
    }

    fn shutdown(&mut self) {
        self.calls.push(Call::Shutdown);
        self.registered.clear();
        self.shutdown_calls += 1;
        self.shared_shutdowns
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
}

/// The example app group used across tests.
fn app() -> AppId {
    AppId::new("shell:AppsFolder\\Example.App_123!App")
}

/// A thumbnail-capable window with the given raw id and title.
fn window(raw: i64, title: &str) -> PreviewWindow {
    PreviewWindow {
        id: PreviewWindowId::from_raw(raw),
        app: app(),
        title: String::from(title),
        minimized: false,
        fallback: PreviewFallback::Thumbnail,
    }
}

/// A card rectangle inside a 640x480 popup.
fn card(id: PreviewWindowId, index: usize) -> PreviewCard {
    let column = (index % 6) as f32;
    let row = (index / 6) as f32;
    let left = column * 204.0 + 4.0;
    let top = row * 160.0 + 4.0;
    PreviewCard {
        window: id,
        card: PreviewRect {
            left_dip: left,
            top_dip: top,
            right_dip: left + 196.0,
            bottom_dip: top + 152.0,
        },
        hole: PreviewRect {
            left_dip: left,
            top_dip: top + 28.0,
            right_dip: left + 196.0,
            bottom_dip: top + 152.0,
        },
    }
}

/// A popup spec showing one card per window in the list.
fn spec(windows: &[PreviewWindow]) -> PreviewCardSpec {
    PreviewCardSpec {
        origin: PreviewPoint {
            x_dip: 100.0,
            y_dip: 40.0,
        },
        size: PreviewSize {
            width_dip: 1240.0,
            height_dip: 480.0,
        },
        cards: windows
            .iter()
            .enumerate()
            .map(|(index, window)| card(window.id, index))
            .collect(),
        scale_percent: 100,
        skin: PreviewSkin::Material,
    }
}

/// Run one controller command and collect its emitted events.
fn command(
    controller: &mut HostController<FakeBackend>,
    value: PreviewCommand,
) -> (bool, Vec<PreviewEvent>) {
    let mut events = Vec::new();
    let keep = controller.command(value, &mut |event| events.push(event));
    (keep, events)
}

/// Run one controller signal and collect its emitted events.
fn signal(controller: &mut HostController<FakeBackend>, value: HostSignal) -> Vec<PreviewEvent> {
    let mut events = Vec::new();
    controller.signal(value, &mut |event| events.push(event));
    events
}

/// Run one controller tick and collect its emitted events.
fn tick(controller: &mut HostController<FakeBackend>) -> Vec<PreviewEvent> {
    let mut events = Vec::new();
    controller.tick(&mut |event| events.push(event));
    events
}

/// Query and show two example windows; returns the controller and ids.
fn shown_controller() -> (HostController<FakeBackend>, Vec<PreviewWindowId>) {
    let windows = vec![window(0x101, "First"), window(0x202, "Second")];
    let ids = windows.iter().map(|window| window.id).collect::<Vec<_>>();
    let mut backend = FakeBackend::new();
    backend.query = WindowQuery {
        windows: windows.clone(),
        overflow: 0,
    };
    let mut controller = HostController::new(backend);
    let (_, events) = command(&mut controller, PreviewCommand::QueryWindows { app: app() });
    assert_eq!(events.len(), 1, "query must answer with one window list");
    let (_, events) = command(&mut controller, PreviewCommand::Show(spec(&windows)));
    assert!(events.is_empty(), "unchanged show must not re-emit windows");
    (controller, ids)
}

#[test]
fn query_windows_emits_windows_without_registering_thumbnails() {
    let mut backend = FakeBackend::new();
    let windows = vec![window(1, "One"), window(2, "Two")];
    backend.query = WindowQuery {
        windows: windows.clone(),
        overflow: 3,
    };
    let mut controller = HostController::new(backend);
    let (keep, events) = command(&mut controller, PreviewCommand::QueryWindows { app: app() });
    assert!(keep, "query must keep the worker running");
    assert_eq!(
        events,
        vec![PreviewEvent::Windows {
            app: app(),
            windows,
            overflow: 3,
        }]
    );
    let backend = &controller.backend;
    assert_eq!(backend.calls, vec![Call::Query(app())]);
    assert!(
        backend.registered.is_empty(),
        "querying windows must not register thumbnails"
    );
}

#[test]
fn query_failure_reports_sanitized_host_unavailable() {
    let mut backend = FakeBackend::new();
    backend.fail_query = Some(String::from("  enumeration\t   failed  "));
    let mut controller = HostController::new(backend);
    let (_, events) = command(&mut controller, PreviewCommand::QueryWindows { app: app() });
    assert_eq!(
        events,
        vec![PreviewEvent::HostUnavailable {
            reason: String::from("enumeration failed"),
        }]
    );
}

#[test]
fn show_registers_cards_and_hide_unregisters_once() {
    let (mut controller, ids) = shown_controller();
    assert_eq!(
        controller.backend.registered, ids,
        "cards must be registered"
    );
    assert_eq!(
        controller.backend.calls,
        vec![Call::Query(app()), Call::Show(2, 100)]
    );

    let (_, events) = command(&mut controller, PreviewCommand::Hide);
    assert!(events.is_empty());
    assert!(
        controller.backend.registered.is_empty(),
        "hide unregisters all"
    );
    assert_eq!(
        controller.backend.calls,
        vec![Call::Query(app()), Call::Show(2, 100), Call::Hide]
    );

    let (_, events) = command(&mut controller, PreviewCommand::Hide);
    assert!(events.is_empty());
    assert_eq!(
        controller.backend.calls.len(),
        3,
        "hiding an already hidden host must not call the backend again"
    );
}

#[test]
fn show_fallback_update_emits_only_when_windows_change() {
    let windows = vec![window(1, "One"), window(2, "Two")];
    let mut backend = FakeBackend::new();
    backend.query = WindowQuery {
        windows: windows.clone(),
        overflow: 0,
    };
    let mut changed = windows.clone();
    changed[1].fallback = PreviewFallback::Icon;
    backend.resolved = Some(WindowQuery {
        windows: changed.clone(),
        overflow: 0,
    });
    let mut controller = HostController::new(backend);
    let (_, _) = command(&mut controller, PreviewCommand::QueryWindows { app: app() });
    let (_, events) = command(&mut controller, PreviewCommand::Show(spec(&windows)));
    assert_eq!(
        events,
        vec![PreviewEvent::Windows {
            app: app(),
            windows: changed,
            overflow: 0,
        }],
        "a show-time fallback change must refresh the shell window rows"
    );
    let (_, events) = command(&mut controller, PreviewCommand::Move(spec(&windows)));
    assert!(events.is_empty(), "unchanged move must not re-emit windows");
}

#[test]
fn show_with_empty_cards_hides_without_registering() {
    let mut backend = FakeBackend::new();
    backend.query = WindowQuery {
        windows: vec![window(1, "One")],
        overflow: 0,
    };
    let mut controller = HostController::new(backend);
    let empty = spec(&[]);
    let (_, events) = command(&mut controller, PreviewCommand::Show(empty.clone()));
    assert!(events.is_empty());
    assert!(
        controller.backend.calls.is_empty(),
        "empty show while hidden must not touch the backend"
    );

    let (mut controller, _) = shown_controller();
    let (_, events) = command(&mut controller, PreviewCommand::Show(empty));
    assert!(events.is_empty());
    assert!(controller.backend.registered.is_empty());
    assert_eq!(
        controller.backend.calls.last(),
        Some(&Call::Hide),
        "empty show while open behaves as hide"
    );
}

#[test]
fn show_failure_cleans_up_and_reports_unavailable() {
    let mut backend = FakeBackend::new();
    backend.query = WindowQuery {
        windows: vec![window(1, "One")],
        overflow: 0,
    };
    backend.fail_show = Some(String::from("popup refused"));
    let mut controller = HostController::new(backend);
    let (_, _) = command(&mut controller, PreviewCommand::QueryWindows { app: app() });
    let (_, events) = command(
        &mut controller,
        PreviewCommand::Show(spec(&[window(1, "One")])),
    );
    assert_eq!(
        events,
        vec![PreviewEvent::HostUnavailable {
            reason: String::from("popup refused"),
        }]
    );
    assert!(controller.backend.registered.is_empty());
    assert_eq!(controller.backend.calls.last(), Some(&Call::Hide));
    assert!(
        controller.shown.is_none(),
        "failed show must leave the controller hidden"
    );
}

#[test]
fn move_while_hidden_is_ignored_and_while_shown_updates() {
    let one = window(1, "One");
    let mut controller = HostController::new(FakeBackend::new());
    let (_, events) = command(
        &mut controller,
        PreviewCommand::Move(spec(std::slice::from_ref(&one))),
    );
    assert!(events.is_empty());
    assert!(
        controller.backend.calls.is_empty(),
        "move while hidden is stale and must not reach the backend"
    );

    let (mut controller, _ids) = shown_controller();
    let (_, events) = command(
        &mut controller,
        PreviewCommand::Move(spec(std::slice::from_ref(&one))),
    );
    assert!(events.is_empty());
    assert_eq!(controller.backend.calls.last(), Some(&Call::Move(1, 100)));
    assert_eq!(
        controller.backend.registered,
        vec![PreviewWindowId::from_raw(1)],
        "move replaces the registered set with the new cards"
    );
}

#[test]
fn show_caps_cards_and_clamps_scale_before_the_backend() {
    let windows = (0..24)
        .map(|index| window(100 + index, "W"))
        .collect::<Vec<_>>();
    let mut backend = FakeBackend::new();
    backend.query = WindowQuery {
        windows: windows.clone(),
        overflow: 6,
    };
    let mut controller = HostController::new(backend);
    let mut big = spec(&windows);
    big.scale_percent = 999;
    let (_, _) = command(&mut controller, PreviewCommand::Show(big));
    assert_eq!(
        controller.backend.calls.last(),
        Some(&Call::Show(MAX_PREVIEW_WINDOWS, 200)),
        "show must truncate to 18 cards and clamp scale to 200%"
    );
    assert_eq!(controller.backend.registered.len(), MAX_PREVIEW_WINDOWS);
}

#[test]
fn stale_close_and_activate_commands_are_ignored() {
    let mut controller = HostController::new(FakeBackend::new());
    let unknown = PreviewWindowId::from_raw(9);
    command(
        &mut controller,
        PreviewCommand::CloseWindow { hwnd: unknown },
    );
    command(
        &mut controller,
        PreviewCommand::ActivateWindow { hwnd: unknown },
    );
    assert!(
        controller.backend.calls.is_empty(),
        "hidden actions are stale"
    );

    let (mut controller, ids) = shown_controller();
    command(
        &mut controller,
        PreviewCommand::CloseWindow { hwnd: unknown },
    );
    command(
        &mut controller,
        PreviewCommand::ActivateWindow { hwnd: unknown },
    );
    assert_eq!(
        controller.backend.calls,
        vec![Call::Query(app()), Call::Show(2, 100)],
        "actions for windows outside the shown cards must be ignored"
    );

    let (_, events) = command(
        &mut controller,
        PreviewCommand::CloseWindow { hwnd: ids[0] },
    );
    assert!(events.is_empty());
    assert_eq!(controller.backend.calls.last(), Some(&Call::Close(ids[0])));
    assert_eq!(controller.backend.registered, vec![ids[1]]);

    command(
        &mut controller,
        PreviewCommand::CloseWindow { hwnd: ids[0] },
    );
    assert_eq!(
        controller.backend.calls.last(),
        Some(&Call::Close(ids[0])),
        "a repeated close for an already closed card must be ignored"
    );

    let (_, events) = command(
        &mut controller,
        PreviewCommand::ActivateWindow { hwnd: ids[1] },
    );
    assert!(events.is_empty());
    assert_eq!(
        controller.backend.calls.last(),
        Some(&Call::Activate(ids[1]))
    );
}

#[test]
fn close_and_activate_failures_emit_action_failed() {
    let (mut controller, ids) = shown_controller();
    controller.backend.fail_close = Some(String::from("  refused \n close "));
    let (_, events) = command(
        &mut controller,
        PreviewCommand::CloseWindow { hwnd: ids[0] },
    );
    assert_eq!(
        events,
        vec![PreviewEvent::ActionFailed {
            reason: String::from("refused close"),
        }]
    );
    assert_eq!(
        controller.backend.registered, ids,
        "a failed close keeps the thumbnail registration"
    );
    controller.backend.fail_activate = Some(String::from("foreground refused"));
    let (_, events) = command(
        &mut controller,
        PreviewCommand::ActivateWindow { hwnd: ids[1] },
    );
    assert_eq!(
        events,
        vec![PreviewEvent::ActionFailed {
            reason: String::from("foreground refused"),
        }]
    );
}

#[test]
fn focus_loss_and_display_change_cleanup_only_when_shown() {
    let mut controller = HostController::new(FakeBackend::new());
    signal(&mut controller, HostSignal::FocusLost);
    signal(&mut controller, HostSignal::DisplayChanged);
    assert!(
        controller.backend.calls.is_empty(),
        "hidden signals must not touch the backend"
    );

    let (mut controller, _) = shown_controller();
    let call_count = controller.backend.calls.len();
    signal(&mut controller, HostSignal::FocusLost);
    assert_eq!(controller.backend.calls.last(), Some(&Call::Hide));
    assert!(controller.backend.registered.is_empty());
    let after_hide = controller.backend.calls.len();
    assert_eq!(after_hide, call_count + 1);
    signal(&mut controller, HostSignal::FocusLost);
    assert_eq!(
        controller.backend.calls.len(),
        after_hide,
        "a repeated focus loss while hidden must be ignored"
    );

    let windows = vec![window(0x101, "First"), window(0x202, "Second")];
    let (_, _) = command(&mut controller, PreviewCommand::Show(spec(&windows)));
    assert_eq!(controller.backend.registered.len(), 2);
    signal(&mut controller, HostSignal::DisplayChanged);
    assert_eq!(controller.backend.calls.last(), Some(&Call::Hide));
    assert!(controller.backend.registered.is_empty());
}

#[test]
fn dpi_change_recomputes_only_while_shown() {
    let mut controller = HostController::new(FakeBackend::new());
    signal(&mut controller, HostSignal::DpiChanged);
    assert!(controller.backend.calls.is_empty(), "hidden DPI is stale");

    let (mut controller, ids) = shown_controller();
    signal(&mut controller, HostSignal::DpiChanged);
    assert_eq!(controller.backend.calls.last(), Some(&Call::RecomputeDpi));
    assert_eq!(
        controller.backend.registered, ids,
        "a successful DPI recompute keeps the shown registrations"
    );

    controller.backend.fail_dpi = Some(String::from("dpi refused"));
    let events = signal(&mut controller, HostSignal::DpiChanged);
    assert_eq!(
        events,
        vec![PreviewEvent::HostUnavailable {
            reason: String::from("dpi refused"),
        }]
    );
    assert_eq!(controller.backend.calls.last(), Some(&Call::Hide));
    assert!(controller.backend.registered.is_empty());
}

#[test]
fn pointer_recheck_emits_transitions_only_while_shown() {
    let mut controller = HostController::new(FakeBackend::new());
    let hidden = signal(
        &mut controller,
        HostSignal::PointerCheck {
            over_app: true,
            over_popup: true,
        },
    );
    assert!(hidden.is_empty(), "pointer signals while hidden are stale");

    let (mut controller, _) = shown_controller();
    let events = signal(
        &mut controller,
        HostSignal::PointerCheck {
            over_app: true,
            over_popup: false,
        },
    );
    assert_eq!(
        events,
        vec![PreviewEvent::PointerRecheck {
            over_app: Some(app()),
            over_popup: false,
        }]
    );
    let entered = signal(
        &mut controller,
        HostSignal::PointerCheck {
            over_app: false,
            over_popup: true,
        },
    );
    assert_eq!(
        entered,
        vec![
            PreviewEvent::PointerEnteredPopup,
            PreviewEvent::PointerRecheck {
                over_app: None,
                over_popup: true,
            },
        ]
    );
    let repeat = signal(
        &mut controller,
        HostSignal::PointerCheck {
            over_app: false,
            over_popup: true,
        },
    );
    assert_eq!(
        repeat,
        vec![PreviewEvent::PointerRecheck {
            over_app: None,
            over_popup: true,
        }],
        "staying inside the popup must not repeat PointerEnteredPopup"
    );
    let left = signal(
        &mut controller,
        HostSignal::PointerCheck {
            over_app: false,
            over_popup: false,
        },
    );
    assert_eq!(
        left,
        vec![
            PreviewEvent::PointerLeftPopup,
            PreviewEvent::PointerRecheck {
                over_app: None,
                over_popup: false,
            },
        ]
    );
}

#[test]
fn tick_polls_signals_only_while_shown() {
    let mut backend = FakeBackend::new();
    backend.signals.push_back(HostSignal::FocusLost);
    let mut controller = HostController::new(backend);
    let events = tick(&mut controller);
    assert!(events.is_empty());
    assert_eq!(
        controller.backend.poll_calls, 0,
        "hidden worker must not poll backend signals"
    );

    let (mut controller, _) = shown_controller();
    controller.backend.signals.push_back(HostSignal::FocusLost);
    let events = tick(&mut controller);
    assert!(events.is_empty());
    assert_eq!(controller.backend.poll_calls, 1);
    assert_eq!(controller.backend.calls.last(), Some(&Call::Hide));
    assert!(controller.backend.registered.is_empty());
    let _ = tick(&mut controller);
    assert_eq!(
        controller.backend.poll_calls, 1,
        "after focus-loss cleanup the tick stops polling"
    );
}

#[test]
fn shutdown_unregisters_once_and_ignores_late_commands() {
    let (mut controller, _) = shown_controller();
    let (keep, events) = command(&mut controller, PreviewCommand::Shutdown);
    assert!(!keep, "shutdown stops the worker");
    assert!(events.is_empty());
    assert_eq!(
        controller.backend.calls.last(),
        Some(&Call::Shutdown),
        "shutdown releases the host after hiding"
    );
    assert_eq!(
        controller.backend.calls[controller.backend.calls.len() - 2],
        Call::Hide
    );
    assert_eq!(controller.backend.shutdown_calls, 1);
    assert!(controller.backend.registered.is_empty());

    let count = controller.backend.calls.len();
    let (keep, _) = command(&mut controller, PreviewCommand::Hide);
    assert!(!keep);
    let events = signal(&mut controller, HostSignal::FocusLost);
    assert!(events.is_empty());
    assert_eq!(
        controller.backend.calls.len(),
        count,
        "closed controllers ignore late commands and signals"
    );
}

#[test]
fn drop_releases_the_host_once_even_after_shutdown() {
    let windows = vec![window(1, "One")];
    let mut backend = FakeBackend::new();
    backend.query = WindowQuery {
        windows: windows.clone(),
        overflow: 0,
    };
    let shared = std::sync::Arc::clone(&backend.shared_shutdowns);
    let mut controller = HostController::new(backend);
    let (_, _) = command(&mut controller, PreviewCommand::QueryWindows { app: app() });
    let (_, _) = command(&mut controller, PreviewCommand::Show(spec(&windows)));
    let (_, _) = command(&mut controller, PreviewCommand::Shutdown);
    drop(controller);
    assert_eq!(
        shared.load(std::sync::atomic::Ordering::SeqCst),
        1,
        "shutdown followed by drop must release the backend exactly once"
    );

    let mut backend = FakeBackend::new();
    backend.query = WindowQuery {
        windows: windows.clone(),
        overflow: 0,
    };
    let shared = std::sync::Arc::clone(&backend.shared_shutdowns);
    let mut controller = HostController::new(backend);
    let (_, _) = command(&mut controller, PreviewCommand::Show(spec(&windows)));
    assert_eq!(controller.backend.registered.len(), 1);
    drop(controller);
    assert_eq!(
        shared.load(std::sync::atomic::Ordering::SeqCst),
        1,
        "dropping an open controller must hide and release the backend"
    );
}

#[test]
fn card_spec_normalization_clamps_everything() {
    let low = PreviewCardSpec {
        origin: PreviewPoint {
            x_dip: f32::NAN,
            y_dip: f32::INFINITY,
        },
        size: PreviewSize {
            width_dip: 200.0,
            height_dip: 100.0,
        },
        cards: vec![
            PreviewCard {
                window: PreviewWindowId::from_raw(1),
                card: PreviewRect {
                    left_dip: -50.0,
                    top_dip: 10.0,
                    right_dip: 500.0,
                    bottom_dip: 400.0,
                },
                hole: PreviewRect {
                    left_dip: f32::NAN,
                    top_dip: 120.0,
                    right_dip: 40.0,
                    bottom_dip: 30.0,
                },
            };
            MAX_PREVIEW_WINDOWS + 5
        ],
        scale_percent: 10,
        skin: PreviewSkin::Nthing,
    }
    .normalized();
    assert_eq!(low.scale_percent, 60);
    assert_eq!(low.origin, PreviewPoint::default());
    assert_eq!(low.cards.len(), MAX_PREVIEW_WINDOWS);
    assert_eq!(low.cards[0].card.left_dip, 0.0);
    assert_eq!(low.cards[0].card.right_dip, 200.0);
    assert_eq!(low.cards[0].card.bottom_dip, 100.0);
    assert_eq!(low.cards[0].hole.left_dip, 0.0);
    assert_eq!(low.cards[0].hole.top_dip, 100.0);
    assert_eq!(low.cards[0].hole.right_dip, 40.0);
    assert_eq!(low.cards[0].hole.bottom_dip, 100.0);
    assert_eq!(low.cards[0].card.width_dip(), 200.0);
    assert_eq!(low.cards[0].card.height_dip(), 90.0);

    let high = PreviewCardSpec {
        scale_percent: 500,
        ..spec(&[window(1, "One")])
    }
    .normalized();
    assert_eq!(high.scale_percent, 200);
}

#[test]
fn titles_and_reasons_are_sanitized_and_truncated() {
    assert_eq!(sanitize_title("  A\x07\tB \n  C  "), "A B C");
    assert_eq!(sanitize_title(" \x01\x02 "), "Window");
    let long: String = "x".repeat(200);
    let cleaned = sanitize_title(&long);
    assert_eq!(cleaned.chars().count(), MAX_PREVIEW_TITLE_CHARS);
    assert!(cleaned.chars().all(|character| character == 'x'));
    let spaced = format!("{} tail", "y".repeat(200));
    let cleaned = sanitize_title(&spaced);
    assert_eq!(cleaned.chars().count(), MAX_PREVIEW_TITLE_CHARS);
    assert!(
        !cleaned.ends_with(' '),
        "truncation must not leave a trailing space"
    );

    assert_eq!(sanitize_reason("  boom\x07 "), "boom");
    assert_eq!(sanitize_reason("\x00"), "the preview host is unavailable");
    let long_reason = "z".repeat(600);
    assert_eq!(sanitize_reason(&long_reason).chars().count(), 256);
}

#[test]
fn select_windows_groups_caps_and_counts_overflow() {
    let other = AppId::new("shell:AppsFolder\\Other_9!App");
    let mut raw = Vec::new();
    raw.push(RawPreviewWindow {
        hwnd: 1,
        group: app(),
        title: String::from("  Alpha\x07  "),
        minimized: true,
        elevated_or_protected: false,
        icon_only: false,
    });
    raw.push(RawPreviewWindow {
        hwnd: 2,
        group: other.clone(),
        title: String::from("Other"),
        minimized: false,
        elevated_or_protected: false,
        icon_only: false,
    });
    raw.push(RawPreviewWindow {
        hwnd: 3,
        group: app(),
        title: String::from("Beta"),
        minimized: false,
        elevated_or_protected: true,
        icon_only: false,
    });
    for index in 0..25 {
        raw.push(RawPreviewWindow {
            hwnd: 100 + index,
            group: app(),
            title: format!("Window {index}"),
            minimized: false,
            elevated_or_protected: false,
            icon_only: false,
        });
    }
    let query = select_windows(&raw, &app());
    assert_eq!(query.windows.len(), MAX_PREVIEW_WINDOWS);
    assert_eq!(query.overflow, 9, "27 matching windows minus 18 cards");
    assert_eq!(query.windows[0].id, PreviewWindowId::from_raw(1));
    assert_eq!(query.windows[0].title, "Alpha");
    assert!(query.windows[0].minimized);
    assert_eq!(query.windows[0].fallback, PreviewFallback::Thumbnail);
    assert_eq!(query.windows[1].id, PreviewWindowId::from_raw(3));
    assert_eq!(query.windows[1].fallback, PreviewFallback::Icon);
    assert_eq!(query.windows[17].title, "Window 15");
    assert!(query.windows.iter().all(|window| window.app == app()));

    let other_query = select_windows(&raw, &other);
    assert_eq!(other_query.windows.len(), 1);
    assert_eq!(other_query.overflow, 0);
    assert_eq!(other_query.windows[0].title, "Other");
}

#[test]
fn grouping_reuses_the_taskbar_identity_rules() {
    use crate::taskbar::enumerate::resolve_identity;

    let (id, _, _) = resolve_identity(
        Some("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"),
        Some(Path::new(r"C:\Windows\System32\ApplicationFrameHost.exe")),
        10,
    );
    assert_eq!(
        id.as_str(),
        "shell:AppsFolder\\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"
    );
    let (id, _, _) = resolve_identity(None, Some(Path::new(r"C:\Windows\notepad.exe")), 20);
    assert_eq!(id.as_str(), r"c:\windows\notepad.exe");
    let (id, _, _) = resolve_identity(None, None, 42);
    assert_eq!(id.as_str(), "process:42");
}

#[test]
fn fake_preview_host_records_commands_and_injects_events() {
    let mut fake = FakePreviewHost::new();
    let windows = vec![window(1, "One")];
    fake.send(PreviewCommand::QueryWindows { app: app() })
        .expect("fake accepts commands");
    fake.send(PreviewCommand::Show(spec(&windows)))
        .expect("fake accepts show");
    fake.send(PreviewCommand::Hide).expect("fake accepts hide");
    assert_eq!(fake.commands().len(), 3);
    assert_eq!(
        fake.commands()[0],
        PreviewCommand::QueryWindows { app: app() }
    );

    fake.push_windows(app(), windows.clone(), 4);
    fake.push_event(PreviewEvent::PointerEnteredPopup);
    fake.push_event(PreviewEvent::WindowClicked {
        hwnd: windows[0].id,
    });
    fake.push_event(PreviewEvent::WindowCloseRequested {
        hwnd: windows[0].id,
    });
    fake.push_event(PreviewEvent::WindowMiddleClicked {
        hwnd: windows[0].id,
    });
    fake.push_event(PreviewEvent::PointerRecheck {
        over_app: Some(app()),
        over_popup: true,
    });
    fake.push_event(PreviewEvent::ActionFailed {
        reason: String::from("refused"),
    });
    fake.push_event(PreviewEvent::HostUnavailable {
        reason: String::from("gone"),
    });
    assert_eq!(fake.queued_events(), 8);
    assert_eq!(
        fake.poll(),
        Some(PreviewEvent::Windows {
            app: app(),
            windows,
            overflow: 4,
        })
    );
    assert_eq!(fake.poll(), Some(PreviewEvent::PointerEnteredPopup));
    assert!(matches!(
        fake.poll(),
        Some(PreviewEvent::WindowClicked { .. })
    ));
    assert!(matches!(
        fake.poll(),
        Some(PreviewEvent::WindowCloseRequested { .. })
    ));
    assert!(matches!(
        fake.poll(),
        Some(PreviewEvent::WindowMiddleClicked { .. })
    ));
    assert!(matches!(
        fake.poll(),
        Some(PreviewEvent::PointerRecheck {
            over_popup: true,
            ..
        })
    ));
    assert_eq!(
        fake.poll(),
        Some(PreviewEvent::ActionFailed {
            reason: String::from("refused"),
        })
    );
    assert_eq!(
        fake.poll(),
        Some(PreviewEvent::HostUnavailable {
            reason: String::from("gone"),
        })
    );
    assert_eq!(fake.poll(), None);

    fake.fail("host busy");
    assert_eq!(
        fake.send(PreviewCommand::Hide),
        Err(PreviewHostError::HostUnavailable(String::from("host busy")))
    );
    assert_eq!(fake.commands().len(), 3, "failed sends are not recorded");
    fake.recover();
    fake.send(PreviewCommand::Hide)
        .expect("recovered fake accepts commands");
    assert_eq!(fake.take_commands().len(), 4);
    assert!(fake.commands().is_empty());

    fake.close();
    assert!(matches!(
        fake.send(PreviewCommand::Hide),
        Err(PreviewHostError::HostUnavailable(_))
    ));
}

#[test]
fn live_host_reports_busy_and_stopped_and_drains_events() {
    let (command_tx, command_rx) = mpsc::sync_channel(1);
    let (event_tx, event_rx) = mpsc::sync_channel(2);
    let mut host = LivePreviewHost::from_channels(command_tx, event_rx);
    host.send(PreviewCommand::Hide)
        .expect("first command fits the bounded queue");
    assert_eq!(
        host.send(PreviewCommand::Hide),
        Err(PreviewHostError::unavailable("the preview host is busy"))
    );
    drop(command_rx);
    assert_eq!(
        host.send(PreviewCommand::Hide),
        Err(PreviewHostError::unavailable(
            "the preview host has stopped"
        ))
    );

    assert_eq!(host.poll(), None, "no events yet");
    event_tx
        .send(PreviewEvent::PointerEnteredPopup)
        .expect("event channel accepts one event");
    event_tx
        .send(PreviewEvent::PointerLeftPopup)
        .expect("event channel accepts a second event");
    assert_eq!(host.poll(), Some(PreviewEvent::PointerEnteredPopup));
    assert_eq!(host.poll(), Some(PreviewEvent::PointerLeftPopup));
    assert_eq!(host.poll(), None);

    drop(event_tx);
    assert_eq!(
        host.poll(),
        Some(PreviewEvent::HostUnavailable {
            reason: String::from("the preview host has stopped"),
        }),
        "a dropped worker reports HostUnavailable once"
    );
    assert_eq!(host.poll(), None);
}

#[test]
fn fixture_windows_mint_opaque_ids_without_an_os_call() {
    let app = AppId::new("fixture-app");
    let first = PreviewWindowId::fixture(42);
    assert_eq!(first, PreviewWindowId::fixture(42));
    assert_ne!(first, PreviewWindowId::fixture(43));
    let window = PreviewWindow::fixture(app.clone(), 42, "Fixture document");
    assert_eq!(window.id, first);
    assert_eq!(window.app, app);
    assert_eq!(window.title, "Fixture document");
    assert!(!window.minimized);
    assert_eq!(window.fallback, PreviewFallback::Thumbnail);
    // Fixture windows are plain data: grouping, card specs and normalized
    // specs never need a real handle or OS call.
    let other = PreviewWindow::fixture(app.clone(), 43, "Other");
    let raw = vec![
        RawPreviewWindow {
            hwnd: 42,
            group: app.clone(),
            title: String::from("Fixture document"),
            minimized: false,
            elevated_or_protected: false,
            icon_only: false,
        },
        RawPreviewWindow {
            hwnd: 43,
            group: app.clone(),
            title: String::from("Other"),
            minimized: false,
            elevated_or_protected: true,
            icon_only: false,
        },
    ];
    let query = select_windows(&raw, &app);
    assert_eq!(query.windows.len(), 2);
    assert_eq!(query.windows[0].id, first);
    assert_eq!(query.windows[0].fallback, PreviewFallback::Thumbnail);
    assert_eq!(query.windows[1].id, other.id);
    assert_eq!(query.windows[1].fallback, PreviewFallback::Icon);
    let spec = PreviewCardSpec {
        origin: PreviewPoint {
            x_dip: 10.0,
            y_dip: 20.0,
        },
        size: PreviewSize {
            width_dip: 200.0,
            height_dip: 120.0,
        },
        cards: vec![PreviewCard {
            window: first,
            card: PreviewRect {
                left_dip: 0.0,
                top_dip: 0.0,
                right_dip: 100.0,
                bottom_dip: 80.0,
            },
            hole: PreviewRect {
                left_dip: 0.0,
                top_dip: 28.0,
                right_dip: 100.0,
                bottom_dip: 80.0,
            },
        }],
        scale_percent: 100,
        skin: PreviewSkin::Ios,
    }
    .normalized();
    assert_eq!(spec.cards[0].window, first);
    assert!(spec.cards[0].hole.height_dip() > 0.0);
}

#[test]
fn preview_host_error_display_names_the_failure() {
    let spawn = PreviewHostError::Spawn(String::from("thread limit"));
    assert_eq!(
        spawn.to_string(),
        "preview host could not start: thread limit"
    );
    let unavailable = PreviewHostError::unavailable("busy");
    assert_eq!(unavailable.to_string(), "preview host unavailable: busy");
}
