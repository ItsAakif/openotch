//! The separate settings window: an ordinary, focusable 520 x 420 window.
//!
//! Unlike the notch overlay, this window takes focus, has OS chrome and is never
//! click-through. It shares [`Shape`] with the notch and mirrors a shape change
//! onto the live overlay without persisting it a second time.

use std::sync::mpsc::Sender;

use openotch_ui::rune::tok::type_;
use openotch_ui::rune::{AppSpec, Cx, El, OverlayHandle, col, el, row, text};
use openotch_ui::{fonts, tokens};

use crate::notch::{NotchState, Settings, Shape};

/// State for the separate settings window.
#[derive(Default)]
pub struct SettingsWindowState {
    /// The silhouette currently selected in this window.
    pub shape: Shape,
    /// Whether launch at login is currently on.
    pub launch_at_startup: bool,
    /// Forwards a settings change to the persistence worker; `None` in headless runs.
    pub settings_tx: Option<Sender<Settings>>,
    /// Mirrors a shape change onto the live notch; `None` in headless runs.
    pub overlay: Option<OverlayHandle<NotchState>>,
    /// Applies a launch-at-login change to the OS; `None` in headless runs and tests.
    pub startup: Option<StartupWriter>,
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
            launch_at_startup: self.launch_at_startup,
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
}

/// The Rune application specification for the settings window.
pub fn app_spec() -> AppSpec<SettingsWindowState> {
    AppSpec {
        min_size: Some((tokens::SETTINGS_WIDTH, tokens::SETTINGS_HEIGHT)),
        fonts: fonts::FONTS,
        families: (fonts::SANS_FAMILY, fonts::MONO_FAMILY),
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
                .child(section_label("Startup"))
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
                ),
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
                launch_at_startup: true,
            }),
            "a shape change carries the current launch flag"
        );
        assert!(rx.try_recv().is_err(), "exactly one settings message");

        assert!(!state.set_shape(Shape::Island));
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
                launch_at_startup: true,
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
                launch_at_startup: false,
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
            rt.find("startup-toggle").is_some(),
            "the settings window has a real launch-at-login control"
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
                launch_at_startup: true,
            })
        );
        assert!(rx.try_recv().is_err(), "exactly one settings message");
        assert!(has_text(&rt, "On"), "the control shows the new state");
    }
}
