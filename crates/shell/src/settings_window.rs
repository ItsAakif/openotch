//! The separate settings window: an ordinary, focusable 520 x 468 window.
//!
//! Unlike the notch overlay, this window takes focus, has OS chrome and is never
//! click-through. It shares [`Shape`] with the notch and mirrors a shape change
//! onto the live overlay without persisting it a second time.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::Duration;

use openotch_platform::appbar::AppBarError;
use openotch_ui::rune::tok::type_;
use openotch_ui::rune::{AppSpec, Cx, El, OverlayHandle, Tx, col, el, row, text};
use openotch_ui::{fonts, tokens};

use crate::notch::{NotchState, Settings, Shape, Surface};

/// How often the settings window checks a pending top-space worker result.
const RESERVE_POLL_MS: u64 = 16;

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

/// A section heading in the settings column.
fn section_label(label: &str) -> El {
    text(label)
        .font(type_::SECTION)
        .color(tokens::TEXT_SECONDARY)
}

/// One silhouette choice. Colour and geometry come from tokens only.
fn shape_button(key: &'static str, label: &str, shape: Shape, selected: bool) -> El {
    let fill = if selected {
        tokens::SURFACE_HOVER
    } else {
        tokens::SURFACE_RAISED
    };
    let color = if selected {
        tokens::TEXT_PRIMARY
    } else {
        tokens::TEXT_SECONDARY
    };
    el().key(key)
        .padding(tokens::CONTROL_PADDING)
        .min_h(tokens::CONTROL_HEIGHT)
        .radius(tokens::CONTROL_RADIUS)
        .fill(fill)
        .center()
        .on_press(move |s: &mut SettingsWindowState| {
            s.set_shape(shape);
        })
        .child(text(label).font(type_::LABEL).color(color))
}

/// One notch body surface choice. Colour and geometry come from tokens only.
fn surface_button(key: &'static str, label: &'static str, surface: Surface, selected: bool) -> El {
    let fill = if selected {
        tokens::SURFACE_HOVER
    } else {
        tokens::SURFACE_RAISED
    };
    let color = if selected {
        tokens::TEXT_PRIMARY
    } else {
        tokens::TEXT_SECONDARY
    };
    el().key(key)
        .padding(tokens::CONTROL_PADDING)
        .min_h(tokens::CONTROL_HEIGHT)
        .radius(tokens::CONTROL_RADIUS)
        .fill(fill)
        .center()
        .role("button")
        .label_static(label)
        .focusable(true)
        .on_press(move |s: &mut SettingsWindowState| {
            s.set_surface(surface);
        })
        .child(text(label).font(type_::LABEL).color(color))
}

/// The top-space control: a button labelled with the confirmed state.
fn reserve_toggle(state: &SettingsWindowState) -> El {
    let label = if state.reserve_space { "On" } else { "Off" };
    el().key("reserve-toggle")
        .padding(tokens::CONTROL_PADDING)
        .min_h(tokens::CONTROL_HEIGHT)
        .radius(tokens::CONTROL_RADIUS)
        .fill(tokens::SURFACE_RAISED)
        .center()
        .on_press_tx(|s: &mut SettingsWindowState, tx| {
            if s.begin_toggle_reserve() {
                tx.wake_after(Duration::from_millis(RESERVE_POLL_MS));
            }
        })
        .child(text(label).font(type_::LABEL).color(tokens::TEXT_PRIMARY))
}

/// The reserve row: title and description on the left, state on the right.
fn reserve_row(state: &SettingsWindowState) -> El {
    row()
        .gap(tokens::CONTENT_GAP)
        .w_full()
        .min_h(tokens::CONTROL_HEIGHT)
        .justify_between()
        .items_center()
        .child(
            col()
                .gap(tokens::LIST_ROW_GAP)
                .child(
                    text("Reserve top space")
                        .font(type_::LABEL)
                        .color(tokens::TEXT_PRIMARY),
                )
                .child(
                    text("Maximized windows start below the notch")
                        .font(type_::BODY)
                        .color(tokens::TEXT_SECONDARY),
                ),
        )
        .child(reserve_toggle(state))
}

/// The capture-exclusion control: a button labelled with the current state.
fn capture_toggle(state: &SettingsWindowState) -> El {
    let label = if state.exclude_from_capture {
        "On"
    } else {
        "Off"
    };
    el().key("capture-toggle")
        .padding(tokens::CONTROL_PADDING)
        .min_h(tokens::CONTROL_HEIGHT)
        .radius(tokens::CONTROL_RADIUS)
        .fill(tokens::SURFACE_RAISED)
        .center()
        .on_press(|s: &mut SettingsWindowState| {
            s.toggle_capture_exclusion();
        })
        .child(text(label).font(type_::LABEL).color(tokens::TEXT_PRIMARY))
}

/// The capture row: title and description on the left, state on the right.
fn capture_row(state: &SettingsWindowState) -> El {
    row()
        .gap(tokens::CONTENT_GAP)
        .w_full()
        .min_h(tokens::CONTROL_HEIGHT)
        .justify_between()
        .items_center()
        .child(
            col()
                .gap(tokens::LIST_ROW_GAP)
                .child(
                    text("Hide from screenshots")
                        .font(type_::LABEL)
                        .color(tokens::TEXT_PRIMARY),
                )
                .child(
                    text("Keep the notch out of screen captures and recordings")
                        .font(type_::BODY)
                        .color(tokens::TEXT_SECONDARY),
                ),
        )
        .child(capture_toggle(state))
}

/// The launch-at-login control: a button labelled with the current state.
fn startup_toggle(state: &SettingsWindowState) -> El {
    let label = if state.launch_at_startup { "On" } else { "Off" };
    el().key("startup-toggle")
        .padding(tokens::CONTROL_PADDING)
        .min_h(tokens::CONTROL_HEIGHT)
        .radius(tokens::CONTROL_RADIUS)
        .fill(tokens::SURFACE_RAISED)
        .center()
        .on_press(|s: &mut SettingsWindowState| {
            let next = s.toggle_startup();
            if let Some(writer) = s.startup {
                writer.apply(next);
            }
        })
        .child(text(label).font(type_::LABEL).color(tokens::TEXT_PRIMARY))
}

/// Build the settings window's view.
pub fn view(state: &SettingsWindowState, _cx: &mut Cx<SettingsWindowState>) -> El {
    col()
        .w_full()
        .h_full()
        .padding(tokens::SETTINGS_PADDING)
        .gap(tokens::SETTINGS_SECTION_GAP)
        .fill(tokens::SURFACE_BASE)
        .child(
            col()
                .gap(tokens::CONTENT_GAP)
                .child(
                    text("Settings")
                        .font(type_::TITLE)
                        .color(tokens::TEXT_PRIMARY),
                )
                .child(
                    text("Openotch")
                        .font(type_::BODY)
                        .color(tokens::TEXT_SECONDARY),
                ),
        )
        .child(
            col()
                .gap(tokens::CONTENT_GAP)
                .child(section_label("Shape"))
                .child(
                    row()
                        .gap(tokens::CONTENT_GAP)
                        .child(shape_button(
                            "settings-shape-notch",
                            "Notch",
                            Shape::Notch,
                            state.shape == Shape::Notch,
                        ))
                        .child(shape_button(
                            "settings-shape-island",
                            "Island",
                            Shape::Island,
                            state.shape == Shape::Island,
                        )),
                ),
        )
        .child(
            col()
                .gap(tokens::CONTENT_GAP)
                .child(section_label("Appearance"))
                .child(
                    row()
                        .gap(tokens::CONTENT_GAP)
                        .min_h(tokens::CONTROL_HEIGHT)
                        .items_center()
                        .child(
                            text("Surface")
                                .font(type_::LABEL)
                                .color(tokens::TEXT_PRIMARY),
                        )
                        .child(surface_button(
                            "surface-black",
                            "Black",
                            Surface::Black,
                            state.surface == Surface::Black,
                        ))
                        .child(surface_button(
                            "surface-graphite",
                            "Graphite",
                            Surface::Graphite,
                            state.surface == Surface::Graphite,
                        ))
                        .child(surface_button(
                            "surface-glass",
                            "Glass",
                            Surface::Glass,
                            state.surface == Surface::Glass,
                        )),
                ),
        )
        .child(
            col()
                .gap(tokens::CONTENT_GAP)
                .child(section_label("Window"))
                .child(
                    row()
                        .gap(tokens::CONTENT_GAP)
                        .min_h(tokens::CONTROL_HEIGHT)
                        .child(
                            text("Launch at login")
                                .font(type_::LABEL)
                                .color(tokens::TEXT_PRIMARY),
                        )
                        .child(startup_toggle(state)),
                )
                .child(reserve_row(state))
                .child(capture_row(state)),
        )
        .child(
            row()
                .gap(tokens::CONTENT_GAP)
                .child(
                    text("About")
                        .font(type_::LABEL)
                        .color(tokens::TEXT_SECONDARY),
                )
                .child(
                    text("Openotch")
                        .font(type_::BODY)
                        .color(tokens::TEXT_SECONDARY),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use openotch_ui::rune::{Env, Runtime};

    #[test]
    fn set_shape_updates_state_and_sends_one_settings() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut state = SettingsWindowState {
            settings_tx: Some(tx),
            launch_at_startup: true,
            ..SettingsWindowState::default()
        };

        assert!(state.set_shape(Shape::Island));
        assert_eq!(state.shape, Shape::Island);
        assert_eq!(
            rx.try_recv(),
            Ok(Settings {
                schema: 1,
                shape: Shape::Island,
                surface: Surface::Black,
                launch_at_startup: true,
                reserve_space: false,
                exclude_from_capture: false,
            }),
            "a shape change carries the current launch flag"
        );
        assert!(rx.try_recv().is_err(), "exactly one settings message");

        assert!(!state.set_shape(Shape::Island));
        assert!(rx.try_recv().is_err(), "no message for a no-op");
    }

    #[test]
    fn set_surface_updates_state_and_sends_one_settings() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut state = SettingsWindowState {
            settings_tx: Some(tx),
            shape: Shape::Island,
            ..SettingsWindowState::default()
        };

        assert_eq!(state.surface, Surface::Black, "the surface starts Black");
        assert!(state.set_surface(Surface::Glass));
        assert_eq!(state.surface, Surface::Glass);
        assert_eq!(
            rx.try_recv(),
            Ok(Settings {
                schema: 1,
                shape: Shape::Island,
                surface: Surface::Glass,
                launch_at_startup: false,
                reserve_space: false,
                exclude_from_capture: false,
            }),
            "a surface change carries the current shape"
        );
        assert!(rx.try_recv().is_err(), "exactly one settings message");

        assert!(!state.set_surface(Surface::Glass));
        assert!(rx.try_recv().is_err(), "no message for a no-op");
    }

    #[test]
    fn toggle_startup_flips_state_and_sends_one_settings() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut state = SettingsWindowState {
            settings_tx: Some(tx),
            ..SettingsWindowState::default()
        };

        assert!(!state.launch_at_startup, "launch at login starts off");
        assert!(state.toggle_startup(), "the first press turns it on");
        assert!(state.launch_at_startup);
        assert_eq!(
            rx.try_recv(),
            Ok(Settings {
                schema: 1,
                shape: Shape::Notch,
                surface: Surface::Black,
                launch_at_startup: true,
                reserve_space: false,
                exclude_from_capture: false,
            })
        );
        assert!(rx.try_recv().is_err(), "exactly one settings message");

        assert!(!state.toggle_startup(), "the second press turns it off");
        assert!(!state.launch_at_startup);
        assert_eq!(
            rx.try_recv(),
            Ok(Settings {
                schema: 1,
                shape: Shape::Notch,
                surface: Surface::Black,
                launch_at_startup: false,
                reserve_space: false,
                exclude_from_capture: false,
            })
        );
        assert!(rx.try_recv().is_err(), "exactly one settings message");
    }

    #[test]
    fn view_has_both_shape_selector_buttons_and_the_startup_toggle() {
        let viewport = (tokens::SETTINGS_WIDTH, tokens::SETTINGS_HEIGHT);
        let mut rt = Runtime::new(
            SettingsWindowState::default(),
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        assert!(
            rt.find("settings-shape-notch").is_some(),
            "the settings window has a Notch selector"
        );
        assert!(
            rt.find("settings-shape-island").is_some(),
            "the settings window has an Island selector"
        );
        assert!(
            rt.find("surface-black").is_some(),
            "the settings window has a Black surface selector"
        );
        assert!(
            rt.find("surface-graphite").is_some(),
            "the settings window has a Graphite surface selector"
        );
        assert!(
            rt.find("surface-glass").is_some(),
            "the settings window has a Glass surface selector"
        );
        assert!(
            has_text(&rt, "Appearance"),
            "the surface controls sit in an Appearance section"
        );
        assert!(
            has_text(&rt, "Surface"),
            "the surface controls carry a Surface label"
        );
        assert!(
            rt.find("startup-toggle").is_some(),
            "the settings window has a real launch-at-login control"
        );
        assert!(
            rt.find("reserve-toggle").is_some(),
            "the settings window has a top-space control"
        );
        assert!(
            has_text(&rt, "Reserve top space"),
            "the top-space row carries its title"
        );
        assert!(
            has_text(&rt, "Maximized windows start below the notch"),
            "the top-space row carries its description"
        );
        assert!(
            rt.find("capture-toggle").is_some(),
            "the settings window has a capture-exclusion control"
        );
        assert!(
            has_text(&rt, "Hide from screenshots"),
            "the capture row carries its title"
        );
        assert!(
            has_text(&rt, "Keep the notch out of screen captures and recordings"),
            "the capture row carries its description"
        );
        assert!(has_text(&rt, "Off"), "launch at login starts off");
    }

    /// Whether any element in `rt` renders exactly `wanted`.
    fn has_text(rt: &Runtime<SettingsWindowState>, wanted: &str) -> bool {
        rt.elements()
            .iter()
            .any(|element| element.text.as_deref() == Some(wanted))
    }

    #[test]
    fn startup_toggle_press_flips_state_and_sends_one_settings() {
        let (tx, rx) = std::sync::mpsc::channel();
        let viewport = (tokens::SETTINGS_WIDTH, tokens::SETTINGS_HEIGHT);
        // `startup: None` keeps this test off the real Run key; the live app
        // supplies a `StartupWriter`.
        let mut rt = Runtime::new(
            SettingsWindowState {
                settings_tx: Some(tx),
                ..SettingsWindowState::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        let (x, y) = rt.find("startup-toggle").expect("startup toggle");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);

        assert!(
            rt.state.launch_at_startup,
            "the press flips the local state"
        );
        assert_eq!(
            rx.try_recv(),
            Ok(Settings {
                schema: 1,
                shape: Shape::Notch,
                surface: Surface::Black,
                launch_at_startup: true,
                reserve_space: false,
                exclude_from_capture: false,
            })
        );
        assert!(rx.try_recv().is_err(), "exactly one settings message");
        assert!(has_text(&rt, "On"), "the control shows the new state");
    }

    #[test]
    fn settings_column_fits_the_fixed_window() {
        let viewport = (tokens::SETTINGS_WIDTH, tokens::SETTINGS_HEIGHT);
        let mut rt = Runtime::new(
            SettingsWindowState::default(),
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        // The capture row is inside the window and fully laid out.
        let (x, y) = rt.find("capture-toggle").expect("capture toggle lays out");
        assert!(
            y < tokens::SETTINGS_HEIGHT - tokens::CONTROL_HEIGHT,
            "the capture control starts above the window bottom: y {y}"
        );
        assert!(x > 0.0);

        // The About row keeps a full bottom inset instead of being clipped.
        let about = rt
            .elements()
            .into_iter()
            .find(|element| element.text.as_deref() == Some("About"))
            .map(|element| element.rect[1] + element.rect[3])
            .expect("the About row lays out");
        assert!(
            about + tokens::SETTINGS_PADDING <= tokens::SETTINGS_HEIGHT + 0.5,
            "the About row overflows the window: {about} + inset"
        );
    }

    #[test]
    fn capture_toggle_flips_state_and_sends_one_settings() {
        let (tx, rx) = std::sync::mpsc::channel();
        let viewport = (tokens::SETTINGS_WIDTH, tokens::SETTINGS_HEIGHT);
        // `overlay: None` keeps this test off the live overlay; the live app
        // supplies the handle.
        let mut rt = Runtime::new(
            SettingsWindowState {
                settings_tx: Some(tx),
                ..SettingsWindowState::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        let (x, y) = rt.find("capture-toggle").expect("capture toggle");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);

        assert!(
            rt.state.exclude_from_capture,
            "the press flips the local state"
        );
        assert_eq!(
            rx.try_recv(),
            Ok(Settings {
                schema: 1,
                shape: Shape::Notch,
                surface: Surface::Black,
                launch_at_startup: false,
                reserve_space: false,
                exclude_from_capture: true,
            })
        );
        assert!(rx.try_recv().is_err(), "exactly one settings message");
        assert!(has_text(&rt, "On"), "the control shows the new state");

        let (x, y) = rt.find("capture-toggle").expect("capture toggle");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);

        assert!(
            !rt.state.exclude_from_capture,
            "the second press turns it off"
        );
        assert_eq!(
            rx.try_recv(),
            Ok(Settings {
                schema: 1,
                shape: Shape::Notch,
                surface: Surface::Black,
                launch_at_startup: false,
                reserve_space: false,
                exclude_from_capture: false,
            })
        );
        assert!(rx.try_recv().is_err(), "exactly one settings message");
    }

    #[test]
    fn surface_button_press_updates_state_and_sends_one_settings() {
        let (tx, rx) = std::sync::mpsc::channel();
        let viewport = (tokens::SETTINGS_WIDTH, tokens::SETTINGS_HEIGHT);
        let mut rt = Runtime::new(
            SettingsWindowState {
                settings_tx: Some(tx),
                ..SettingsWindowState::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        let (x, y) = rt.find("surface-graphite").expect("graphite button");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.surface, Surface::Graphite);
        assert_eq!(
            rx.try_recv(),
            Ok(Settings {
                schema: 1,
                shape: Shape::Notch,
                surface: Surface::Graphite,
                launch_at_startup: false,
                reserve_space: false,
                exclude_from_capture: false,
            })
        );
        assert!(rx.try_recv().is_err(), "one press sends one Settings");

        // Re-pressing the selected surface is a no-op and sends nothing.
        let (x, y) = rt.find("surface-graphite").expect("graphite button");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(rx.try_recv().is_err(), "no message for a no-op");

        let (x, y) = rt.find("surface-glass").expect("glass button");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.surface, Surface::Glass);
        assert_eq!(
            rx.try_recv(),
            Ok(Settings {
                schema: 1,
                shape: Shape::Notch,
                surface: Surface::Glass,
                launch_at_startup: false,
                reserve_space: false,
                exclude_from_capture: false,
            })
        );
        assert!(rx.try_recv().is_err(), "one press sends one Settings");
    }

    /// Fake writer that records each requested value and reports a fixed result.
    struct FakeAppBar {
        calls: std::sync::Mutex<Vec<bool>>,
        result: Result<(), AppBarError>,
    }

    impl FakeAppBar {
        fn new(result: Result<(), AppBarError>) -> Arc<Self> {
            Arc::new(Self {
                calls: std::sync::Mutex::new(Vec::new()),
                result,
            })
        }

        fn calls(&self) -> Vec<bool> {
            self.calls
                .lock()
                .map(|calls| calls.clone())
                .unwrap_or_default()
        }
    }

    impl AppBarWriter for FakeAppBar {
        fn apply(&self, enabled: bool, reply: Sender<Result<(), AppBarError>>) {
            if let Ok(mut calls) = self.calls.lock() {
                calls.push(enabled);
            }
            let _ = reply.send(self.result);
        }
    }

    #[test]
    fn reserve_toggle_applies_on_success_and_sends_one_settings() {
        let (tx, rx) = std::sync::mpsc::channel();
        let appbar = FakeAppBar::new(Ok(()));
        let writer: Arc<dyn AppBarWriter> = appbar.clone();
        let mut state = SettingsWindowState {
            settings_tx: Some(tx),
            appbar: Some(writer),
            ..SettingsWindowState::default()
        };

        assert!(!state.reserve_space, "reservation starts off");
        assert!(
            state.begin_toggle_reserve(),
            "the press starts exactly one request"
        );
        assert!(
            !state.reserve_space,
            "the setting changes only after the worker succeeds"
        );
        assert!(
            rx.try_recv().is_err(),
            "nothing is persisted before the result"
        );

        assert!(state.settle_reserve(), "a success reply flips the setting");
        assert!(state.reserve_space);
        assert!(
            state.reserve_pending.is_none(),
            "the pending request is settled"
        );
        assert_eq!(
            rx.try_recv(),
            Ok(Settings {
                schema: 1,
                shape: Shape::Notch,
                surface: Surface::Black,
                launch_at_startup: false,
                reserve_space: true,
                exclude_from_capture: false,
            })
        );
        assert!(rx.try_recv().is_err(), "exactly one settings message");
        assert_eq!(appbar.calls(), vec![true]);

        assert!(state.begin_toggle_reserve());
        assert!(state.settle_reserve());
        assert!(!state.reserve_space);
        assert_eq!(
            rx.try_recv(),
            Ok(Settings {
                schema: 1,
                shape: Shape::Notch,
                surface: Surface::Black,
                launch_at_startup: false,
                reserve_space: false,
                exclude_from_capture: false,
            })
        );
        assert!(rx.try_recv().is_err(), "exactly one settings message");
        assert_eq!(appbar.calls(), vec![true, false]);
    }

    #[test]
    fn reserve_toggle_failure_keeps_the_setting_off() {
        let (tx, rx) = std::sync::mpsc::channel();
        let appbar = FakeAppBar::new(Err(AppBarError::SetPos));
        let writer: Arc<dyn AppBarWriter> = appbar.clone();
        let mut state = SettingsWindowState {
            settings_tx: Some(tx),
            appbar: Some(writer),
            ..SettingsWindowState::default()
        };

        assert!(state.begin_toggle_reserve());
        assert!(
            !state.settle_reserve(),
            "a refused AppBar call changes nothing visible"
        );
        assert!(!state.reserve_space, "the setting stays off");
        assert!(rx.try_recv().is_err(), "a failed request persists nothing");
        assert_eq!(appbar.calls(), vec![true]);
    }

    #[test]
    fn reserve_toggle_press_settles_and_persists_one_settings() {
        let (tx, rx) = std::sync::mpsc::channel();
        let appbar = FakeAppBar::new(Ok(()));
        let writer: Arc<dyn AppBarWriter> = appbar.clone();
        let viewport = (tokens::SETTINGS_WIDTH, tokens::SETTINGS_HEIGHT);
        let mut rt = openotch_ui::rune::App::new(app_spec())
            .init(move || SettingsWindowState {
                settings_tx: Some(tx),
                appbar: Some(writer),
                ..SettingsWindowState::default()
            })
            .headless_runtime(viewport, Env::new(true, 1.0));
        rt.frame(0.0);

        let (x, y) = rt.find("reserve-toggle").expect("reserve toggle");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);

        assert!(
            rt.state.reserve_space,
            "the worker result flips the local state"
        );
        assert_eq!(
            rx.try_recv(),
            Ok(Settings {
                schema: 1,
                shape: Shape::Notch,
                surface: Surface::Black,
                launch_at_startup: false,
                reserve_space: true,
                exclude_from_capture: false,
            })
        );
        assert!(rx.try_recv().is_err(), "exactly one settings message");
        assert!(has_text(&rt, "On"), "the control shows the new state");
        assert_eq!(appbar.calls(), vec![true]);
    }
}
