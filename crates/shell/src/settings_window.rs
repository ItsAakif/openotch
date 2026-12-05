//! The separate settings window: an ordinary, focusable 520 x 468 window.
//!
//! Unlike the notch overlay, this window takes focus, has OS chrome and is never
//! click-through. It shares [`Shape`] with the notch and mirrors a shape change
//! onto the live overlay without persisting it a second time.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::Duration;

use openotch_platform::appbar::AppBarError;
use openotch_ui::rune::{AppSpec, Cx, DisplayTarget, El, OverlayHandle, ScrollSpec, Tx, col};
use openotch_ui::{fonts, tokens};

use crate::notch::{DisplayChoice, NotchState, Settings, Shape, Surface};

use self::pages::{about_section, appearance_section, window_section};
use self::rows::header;

mod pages;
mod rows;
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

/// State for the separate settings window.
#[derive(Default)]
pub struct SettingsWindowState {
    /// The silhouette currently selected in this window.
    pub shape: Shape,
    /// The notch body surface selected in this window.
    pub surface: Surface,
    /// The monitor choice selected in this window.
    pub display: DisplayChoice,
    /// The live display targets built from the displays list.
    pub monitors: MonitorTargets,
    /// Whether launch at login is currently on.
    pub launch_at_startup: bool,
    /// Whether a top strip is reserved below the notch.
    pub reserve_space: bool,
    /// Whether screen captures and recordings leave the notch out.
    pub exclude_from_capture: bool,
    /// Forwards a settings change to the persistence worker; `None` in headless runs.
    pub settings_tx: Option<Sender<Settings>>,
    /// Mirrors a shape change onto the live notch; `None` in headless runs.
    pub overlay: Option<OverlayHandle<NotchState>>,
    /// Applies a launch-at-login change to the OS; `None` in headless runs and tests.
    pub startup: Option<StartupWriter>,
    /// Applies a top-space change to the OS; `None` in headless runs and tests.
    pub appbar: Option<Arc<dyn AppBarWriter>>,
    /// A top-space request whose worker result has not arrived yet.
    pub reserve_pending: Option<ReservePending>,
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

impl SettingsWindowState {
    /// The full settings snapshot this window would persist.
    fn current_settings(&self) -> Settings {
        Settings {
            schema: 1,
            shape: self.shape,
            surface: self.surface,
            display: self.display,
            launch_at_startup: self.launch_at_startup,
            reserve_space: self.reserve_space,
            exclude_from_capture: self.exclude_from_capture,
        }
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
    /// most one [`Settings`] message (including the current launch-at-login
    /// flag) and updates the overlay directly, so the notch does not persist
    /// the same choice again.
    pub fn set_shape(&mut self, shape: Shape) -> bool {
        if self.shape == shape {
            return false;
        }
        self.shape = shape;
        self.persist();
        if let Some(overlay) = &self.overlay {
            // Assign the field directly instead of forwarding another send.
            overlay.update(move |state, _| state.shape = shape);
        }
        true
    }

    /// Select a notch body surface, persist it once, and mirror it onto the live
    /// notch.
    ///
    /// Choosing the current surface is a no-op. A real change sends at most one
    /// [`Settings`] message and updates the overlay directly, so the notch does
    /// not persist the same choice again. No OS call is made: the surface is
    /// purely a fill choice.
    pub fn set_surface(&mut self, surface: Surface) -> bool {
        if self.surface == surface {
            return false;
        }
        self.surface = surface;
        self.persist();
        if let Some(overlay) = &self.overlay {
            // Assign the field directly instead of forwarding another send.
            overlay.update(move |state, _| state.surface = surface);
        }
        true
    }

    /// Select a monitor, persist it once, and point the live overlay at it.
    ///
    /// `Secondary` is a no-op when no secondary display exists, so a disabled
    /// control cannot set an unreachable target. A real change sends at most one
    /// [`Settings`] message; the overlay receives the resolved target and the
    /// pointer-follow flag in the same breath.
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
        }
        true
    }

    /// Flip launch at login, persist the full settings once, and return the new
    /// value.
    ///
    /// Persisting is best-effort. The caller applies the OS change separately
    /// so this method stays pure enough to unit-test without a registry.
    pub fn toggle_startup(&mut self) -> bool {
        self.launch_at_startup = !self.launch_at_startup;
        self.persist();
        self.launch_at_startup
    }

    /// Flip capture exclusion, persist the full settings once, and mirror it onto
    /// the live notch.
    ///
    /// Rune applies the Windows display affinity itself, so this needs no
    /// worker. Returns the new value.
    pub fn toggle_capture_exclusion(&mut self) -> bool {
        let next = !self.exclude_from_capture;
        self.exclude_from_capture = next;
        self.persist();
        if let Some(overlay) = &self.overlay {
            overlay.set_exclude_from_capture(next);
        }
        next
    }

    /// Start one top-space change on the writer and park its result for `poll`.
    ///
    /// The local setting and the persisted file change only after the worker
    /// reports success, so a refused AppBar call leaves the toggle unchanged.
    /// Returns whether a request was started.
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
                true
            }
            Err(error) => {
                eprintln!("openotch: could not update top-space reservation: {error}");
                false
            }
        }
    }
}

/// Settle a pending top-space worker result and re-arm a short check while it
/// is still running. Idle settings windows arm no wake.
fn poll(state: &mut SettingsWindowState, _t: f64, tx: &mut Tx) -> bool {
    if state.reserve_pending.is_none() {
        return false;
    }
    let changed = state.settle_reserve();
    if state.reserve_pending.is_some() {
        tx.wake_after(Duration::from_millis(RESERVE_POLL_MS));
    }
    changed
}

/// The Rune application specification for the settings window.
pub fn app_spec() -> AppSpec<SettingsWindowState> {
    AppSpec {
        min_size: Some((tokens::SETTINGS_WIDTH, tokens::SETTINGS_HEIGHT)),
        fonts: fonts::FONTS,
        families: (fonts::SANS_FAMILY, fonts::MONO_FAMILY),
        poll: Some(poll),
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
        .padding(tokens::SETTINGS_PADDING)
        .gap(tokens::SETTINGS_SECTION_GAP)
        .fill(tokens::SURFACE_BASE)
        .child(header())
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(
                    col()
                        .w_full()
                        .gap(tokens::SETTINGS_SECTION_GAP)
                        .child(appearance_section(state))
                        .child(window_section(state))
                        .child(about_section()),
                ),
        )
}
