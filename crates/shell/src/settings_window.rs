//! The separate settings window: an ordinary, focusable 520 x 420 window.
//!
//! Unlike the notch overlay, this window takes focus, has OS chrome and is never
//! click-through. It shares [`Shape`] with the notch and mirrors a shape change
//! onto the live overlay without persisting it a second time.

use std::sync::mpsc::Sender;

use openotch_ui::rune::tok::type_;
use openotch_ui::rune::{AppSpec, Cx, El, OverlayHandle, col, el, row, text};
use openotch_ui::tokens;

use crate::notch::{NotchState, Settings, Shape};

/// State for the separate settings window.
#[derive(Default)]
pub struct SettingsWindowState {
    /// The silhouette currently selected in this window.
    pub shape: Shape,
    /// Forwards a shape change to the persistence worker; `None` in headless runs.
    pub settings_tx: Option<Sender<Settings>>,
    /// Mirrors a shape change onto the live notch; `None` in headless runs.
    pub overlay: Option<OverlayHandle<NotchState>>,
}

impl SettingsWindowState {
    /// Select a silhouette, persist it once, and mirror it onto the live notch.
    ///
    /// Choosing the shape already selected is a no-op. A real change sends at
    /// most one [`Settings`] message and updates the overlay directly, so the
    /// notch's own `set_shape` does not persist the same choice again.
    pub fn set_shape(&mut self, shape: Shape) -> bool {
        if self.shape == shape {
            return false;
        }
        self.shape = shape;
        if let Some(tx) = &self.settings_tx {
            // The worker may have exited; the in-memory choice still stands.
            let _ = tx.send(Settings { schema: 1, shape });
        }
        if let Some(overlay) = &self.overlay {
            // Assign the field directly: calling `set_shape` on the notch would
            // forward the same change to persistence a second time.
            overlay.update(move |state, _| state.shape = shape);
        }
        true
    }
}

/// The Rune application specification for the settings window.
pub fn app_spec() -> AppSpec<SettingsWindowState> {
    AppSpec {
        min_size: Some((tokens::SETTINGS_WIDTH, tokens::SETTINGS_HEIGHT)),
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

/// A disabled row that explains the capability is not available yet.
fn disabled_row(title: &str, description: &str) -> El {
    row()
        .gap(tokens::CONTENT_GAP)
        .min_h(tokens::CONTROL_HEIGHT)
        .child(text(title).font(type_::LABEL).color(tokens::TEXT_FAINT))
        .child(
            text(description)
                .font(type_::BODY)
                .color(tokens::TEXT_FAINT),
        )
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
        .child(disabled_row("Startup", "Launch at login comes next"))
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
            ..SettingsWindowState::default()
        };

        assert!(state.set_shape(Shape::Island));
        assert_eq!(state.shape, Shape::Island);
        assert_eq!(
            rx.try_recv(),
            Ok(Settings {
                schema: 1,
                shape: Shape::Island,
            })
        );
        assert!(rx.try_recv().is_err(), "exactly one settings message");

        assert!(!state.set_shape(Shape::Island));
        assert!(rx.try_recv().is_err(), "no message for a no-op");
    }

    #[test]
    fn view_has_both_shape_selector_buttons() {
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
    }
}
