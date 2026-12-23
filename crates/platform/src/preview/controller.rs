//! Preview host controller: only-open registrations, cleanup and stale guards.
//!
//! The controller sits between the shell channels and a backend seam. It is
//! deterministic and runs the same code on the live worker thread and in fake
//! backend tests: thumbnails are shown only between Show/Move and Hide, host
//! signals while hidden are ignored, and actions for windows outside the
//! current cards never reach the backend.

use super::model::sanitize_reason;
use super::{
    MAX_PREVIEW_WINDOWS, PreviewCardSpec, PreviewCommand, PreviewEvent, PreviewWindow,
    PreviewWindowId, WindowQuery,
};
use crate::taskbar::AppId;

/// An asynchronous host signal handled on the worker thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HostSignal {
    /// Another window took the foreground; the popup must unregister and hide.
    FocusLost,
    /// A periodic pointer recheck while the popup is shown only.
    PointerCheck {
        /// Whether the pointer is over one of the shown app's windows.
        over_app: bool,
        /// Whether the pointer is over the popup rectangle.
        over_popup: bool,
    },
    /// The host DPI changed; recompute thumbnail rectangles while shown.
    DpiChanged,
    /// A display change; unregister and hide while shown.
    DisplayChanged,
}

/// The backend seam of the preview host.
///
/// Production implements it with the native thumbHost window and DWM
/// thumbnails; tests implement it with a recording fake and never touch an
/// HWND, DWM or window activation. Every method runs on the worker thread.
pub(crate) trait PreviewBackend {
    /// Enumerate eligible windows grouped to `app`, registering nothing.
    fn query_windows(&mut self, app: &AppId) -> Result<WindowQuery, String>;
    /// Show (or replace) the visible popup and register only card thumbnails.
    fn show(&mut self, spec: &PreviewCardSpec) -> Result<WindowQuery, String>;
    /// Move/resize the visible popup and update only its card thumbnails.
    fn move_spec(&mut self, spec: &PreviewCardSpec) -> Result<WindowQuery, String>;
    /// Hide the popup and unregister every thumbnail.
    fn hide(&mut self) -> Result<(), String>;
    /// Verify ownership and visibility, then request a graceful close.
    fn close_window(&mut self, window: PreviewWindowId) -> Result<(), String>;
    /// Activate one shown window through the verified focus pipeline.
    fn activate_window(&mut self, window: PreviewWindowId) -> Result<(), String>;
    /// Recompute the native popup and thumbnail rectangles after a DPI change.
    fn recompute_dpi(&mut self) -> Result<(), String>;
    /// Read one pointer/focus signal while shown; never called while hidden.
    fn poll_signals(&mut self) -> Option<HostSignal>;
    /// Release the native host and unregister every thumbnail.
    fn shutdown(&mut self);
}

/// State while the popup is shown.
pub(super) struct ShownState {
    /// The app group that opened the preview, when one was queried.
    app: Option<AppId>,
    /// The windows currently presented as cards, used to reject stale actions.
    windows: Vec<PreviewWindow>,
    /// Whether the pointer was last seen inside the popup rectangle.
    pointer_in_popup: bool,
}

/// Deterministic host controller shared by the live worker and fake tests.
pub(crate) struct HostController<B: PreviewBackend> {
    /// Worker-thread-only backend.
    pub(super) backend: B,
    /// Popup state; `None` means hidden and unregistered.
    pub(super) shown: Option<ShownState>,
    /// The most recently queried app group.
    active_app: Option<AppId>,
    /// The last window list sent to the shell.
    active_windows: Option<WindowQuery>,
    /// Set once shutdown ran; later commands and signals are ignored.
    closed: bool,
}

impl<B: PreviewBackend> HostController<B> {
    /// Wrap one backend that is already bound to the worker thread.
    pub(crate) fn new(backend: B) -> Self {
        Self {
            backend,
            shown: None,
            active_app: None,
            active_windows: None,
            closed: false,
        }
    }

    /// Handle one shell command; returns `false` when the worker must stop.
    pub(crate) fn command(
        &mut self,
        command: PreviewCommand,
        emit: &mut dyn FnMut(PreviewEvent),
    ) -> bool {
        if self.closed {
            return false;
        }
        match command {
            PreviewCommand::QueryWindows { app } => match self.backend.query_windows(&app) {
                Ok(query) => {
                    let query = normalize_query(query);
                    self.active_app = Some(app.clone());
                    self.active_windows = Some(query.clone());
                    emit(PreviewEvent::Windows {
                        app,
                        windows: query.windows,
                        overflow: query.overflow,
                    });
                }
                Err(reason) => emit(PreviewEvent::HostUnavailable {
                    reason: sanitize_reason(&reason),
                }),
            },
            PreviewCommand::Show(spec) => {
                let spec = spec.normalized();
                if spec.cards.is_empty() {
                    self.hide_shown(emit);
                    return true;
                }
                match self.backend.show(&spec) {
                    Ok(query) => {
                        let query = normalize_query(query);
                        self.shown = Some(ShownState {
                            app: self.active_app.clone(),
                            windows: query.windows.clone(),
                            pointer_in_popup: false,
                        });
                        self.emit_if_changed(query, emit);
                    }
                    Err(reason) => {
                        // Best-effort cleanup: a failed show must leave no registration.
                        let _ = self.backend.hide();
                        self.shown = None;
                        emit(PreviewEvent::HostUnavailable {
                            reason: sanitize_reason(&reason),
                        });
                    }
                }
            }
            PreviewCommand::Move(spec) => {
                if self.shown.is_none() {
                    return true;
                }
                let spec = spec.normalized();
                if spec.cards.is_empty() {
                    self.hide_shown(emit);
                    return true;
                }
                match self.backend.move_spec(&spec) {
                    Ok(query) => {
                        let query = normalize_query(query);
                        if let Some(shown) = self.shown.as_mut() {
                            shown.windows = query.windows.clone();
                        }
                        self.emit_if_changed(query, emit);
                    }
                    Err(reason) => {
                        // Best-effort cleanup: a failed move hides the popup.
                        let _ = self.backend.hide();
                        self.shown = None;
                        emit(PreviewEvent::HostUnavailable {
                            reason: sanitize_reason(&reason),
                        });
                    }
                }
            }
            PreviewCommand::Hide => self.hide_shown(emit),
            PreviewCommand::CloseWindow { hwnd } => {
                let Some(shown) = self.shown.as_mut() else {
                    return true;
                };
                if !shown.windows.iter().any(|window| window.id == hwnd) {
                    // Stale click for a card that is no longer shown.
                    return true;
                }
                match self.backend.close_window(hwnd) {
                    Ok(()) => {
                        shown.windows.retain(|window| window.id != hwnd);
                        if let Some(query) = self.active_windows.as_mut() {
                            query.windows.retain(|window| window.id != hwnd);
                        }
                    }
                    Err(reason) => emit(PreviewEvent::ActionFailed {
                        reason: sanitize_reason(&reason),
                    }),
                }
            }
            PreviewCommand::ActivateWindow { hwnd } => {
                let Some(shown) = self.shown.as_ref() else {
                    return true;
                };
                if !shown.windows.iter().any(|window| window.id == hwnd) {
                    // Stale click for a card that is no longer shown.
                    return true;
                }
                if let Err(reason) = self.backend.activate_window(hwnd) {
                    emit(PreviewEvent::ActionFailed {
                        reason: sanitize_reason(&reason),
                    });
                }
            }
            PreviewCommand::Shutdown => {
                self.shutdown();
                return false;
            }
        }
        true
    }

    /// Handle one asynchronous host signal; hidden-state signals are ignored.
    pub(crate) fn signal(&mut self, signal: HostSignal, emit: &mut dyn FnMut(PreviewEvent)) {
        if self.closed {
            return;
        }
        match signal {
            HostSignal::FocusLost | HostSignal::DisplayChanged => self.hide_shown(emit),
            HostSignal::DpiChanged => {
                if self.shown.is_none() {
                    return;
                }
                if let Err(reason) = self.backend.recompute_dpi() {
                    // Best-effort cleanup: a failed DPI recompute hides the popup.
                    let _ = self.backend.hide();
                    self.shown = None;
                    emit(PreviewEvent::HostUnavailable {
                        reason: sanitize_reason(&reason),
                    });
                }
            }
            HostSignal::PointerCheck {
                over_app,
                over_popup,
            } => {
                let Some(shown) = self.shown.as_mut() else {
                    return;
                };
                let app = shown.app.clone();
                if over_popup && !shown.pointer_in_popup {
                    emit(PreviewEvent::PointerEnteredPopup);
                }
                if !over_popup && shown.pointer_in_popup {
                    emit(PreviewEvent::PointerLeftPopup);
                }
                shown.pointer_in_popup = over_popup;
                emit(PreviewEvent::PointerRecheck {
                    over_app: if over_app { app } else { None },
                    over_popup,
                });
            }
        }
    }

    /// Poll the backend for one pointer/focus signal while shown only.
    pub(crate) fn tick(&mut self, emit: &mut dyn FnMut(PreviewEvent)) {
        if self.closed || self.shown.is_none() {
            return;
        }
        if let Some(signal) = self.backend.poll_signals() {
            self.signal(signal, emit);
        }
    }

    /// Release registrations and the native host exactly once.
    pub(crate) fn shutdown(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        if self.shown.take().is_some() {
            // Best-effort cleanup during shutdown; the host is closing anyway.
            let _ = self.backend.hide();
        }
        self.backend.shutdown();
    }

    /// Hide the shown popup and unregister its thumbnails; hidden is a no-op.
    fn hide_shown(&mut self, emit: &mut dyn FnMut(PreviewEvent)) {
        if self.shown.take().is_some()
            && let Err(reason) = self.backend.hide()
        {
            emit(PreviewEvent::HostUnavailable {
                reason: sanitize_reason(&reason),
            });
        }
    }

    /// Emit a refreshed window list only when it differs from the last one.
    fn emit_if_changed(&mut self, query: WindowQuery, emit: &mut dyn FnMut(PreviewEvent)) {
        let Some(app) = self.active_app.clone() else {
            return;
        };
        if self.active_windows.as_ref() == Some(&query) {
            return;
        }
        self.active_windows = Some(query.clone());
        emit(PreviewEvent::Windows {
            app,
            windows: query.windows,
            overflow: query.overflow,
        });
    }
}

impl<B: PreviewBackend> Drop for HostController<B> {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Truncate an oversized backend answer to the card cap and count the rest.
fn normalize_query(mut query: WindowQuery) -> WindowQuery {
    if query.windows.len() > MAX_PREVIEW_WINDOWS {
        let excess = query.windows.len() - MAX_PREVIEW_WINDOWS;
        query.windows.truncate(MAX_PREVIEW_WINDOWS);
        query.overflow = query.overflow.saturating_add(excess);
    }
    query
}

#[cfg(test)]
mod tests {
    use super::super::{
        PreviewCard, PreviewFallback, PreviewPoint, PreviewRect, PreviewSize, PreviewSkin,
    };
    use super::*;

    /// Fake backend whose Show simulates one DWM registration failure.
    struct RegisterFailureBackend {
        windows: Vec<PreviewWindow>,
        shown: Option<WindowQuery>,
        registered: Vec<PreviewWindowId>,
    }

    impl PreviewBackend for RegisterFailureBackend {
        fn query_windows(&mut self, _app: &AppId) -> Result<WindowQuery, String> {
            Ok(WindowQuery {
                windows: self.windows.clone(),
                overflow: 0,
            })
        }

        fn show(&mut self, _spec: &PreviewCardSpec) -> Result<WindowQuery, String> {
            let mut windows = self.windows.clone();
            for window in &mut windows {
                if window.id == PreviewWindowId::from_raw(2)
                    && window.fallback == PreviewFallback::Thumbnail
                {
                    // The normal window's source is too small or DWM refused it.
                    window.fallback = PreviewFallback::Icon;
                } else if window.fallback == PreviewFallback::Thumbnail {
                    self.registered.push(window.id);
                }
            }
            let query = WindowQuery {
                windows,
                overflow: 0,
            };
            self.shown = Some(query.clone());
            Ok(query)
        }

        fn move_spec(&mut self, _spec: &PreviewCardSpec) -> Result<WindowQuery, String> {
            self.shown
                .clone()
                .ok_or_else(|| String::from("the preview popup is not shown"))
        }

        fn hide(&mut self) -> Result<(), String> {
            self.registered.clear();
            self.shown = None;
            Ok(())
        }

        fn close_window(&mut self, _window: PreviewWindowId) -> Result<(), String> {
            Ok(())
        }

        fn activate_window(&mut self, _window: PreviewWindowId) -> Result<(), String> {
            Ok(())
        }

        fn recompute_dpi(&mut self) -> Result<(), String> {
            Ok(())
        }

        fn poll_signals(&mut self) -> Option<HostSignal> {
            None
        }

        fn shutdown(&mut self) {
            self.registered.clear();
            self.shown = None;
        }
    }

    fn window(raw: i64, title: &str, minimized: bool, fallback: PreviewFallback) -> PreviewWindow {
        PreviewWindow {
            id: PreviewWindowId::from_raw(raw),
            app: AppId::new("fixture-app"),
            title: String::from(title),
            minimized,
            fallback,
        }
    }

    fn card(window: PreviewWindowId, index: usize) -> PreviewCard {
        let top = index as f32 * 160.0;
        PreviewCard {
            window,
            card: PreviewRect {
                left_dip: 0.0,
                top_dip: top,
                right_dip: 196.0,
                bottom_dip: top + 152.0,
            },
            hole: PreviewRect {
                left_dip: 0.0,
                top_dip: top + 28.0,
                right_dip: 196.0,
                bottom_dip: top + 152.0,
            },
        }
    }

    #[test]
    fn register_failure_and_icon_only_show_present_icon_fallback() {
        let icon_only = window(1, "Minimized", true, PreviewFallback::Icon);
        let normal = window(2, "Normal", false, PreviewFallback::Icon);
        let backend = RegisterFailureBackend {
            windows: vec![
                icon_only.clone(),
                window(2, "Normal", false, PreviewFallback::Thumbnail),
            ],
            shown: None,
            registered: Vec::new(),
        };
        let mut controller = HostController::new(backend);
        let mut events = Vec::new();
        let keep = controller.command(
            PreviewCommand::QueryWindows {
                app: AppId::new("fixture-app"),
            },
            &mut |event| events.push(event),
        );
        assert!(keep);
        events.clear();
        let spec = PreviewCardSpec {
            origin: PreviewPoint {
                x_dip: 0.0,
                y_dip: 0.0,
            },
            size: PreviewSize {
                width_dip: 200.0,
                height_dip: 320.0,
            },
            cards: vec![card(icon_only.id, 0), card(normal.id, 1)],
            scale_percent: 100,
            skin: PreviewSkin::Ios,
        };
        let keep = controller.command(PreviewCommand::Show(spec), &mut |event| events.push(event));
        assert!(keep);
        let presented = vec![icon_only, normal];
        assert_eq!(
            events,
            vec![PreviewEvent::Windows {
                app: AppId::new("fixture-app"),
                windows: presented.clone(),
                overflow: 0,
            }],
            "register failure and icon-only rows emit the icon fallback update"
        );
        assert_eq!(
            controller.shown.as_ref().map(|shown| shown.windows.clone()),
            Some(presented),
            "the controller remembers the Icon fallback rows it presented"
        );
        assert!(
            controller.backend.registered.is_empty(),
            "neither the icon-only nor the failed window registers a thumbnail"
        );
    }
}
