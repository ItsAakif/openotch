//! The notch shell: two silhouettes, visibility, metrics and the view.
//!
//! The Notch sits flush with the top edge and squares its top corners; the
//! Island floats below the edge with an all-round radius. Both open into the
//! same 680 x 360 panel. Hover opens, leaving collapses unless pinned, and a
//! click pins the panel open. The view is pure: it reads state and returns an
//! element tree, with no I/O and no direct platform access.

use std::time::Duration;

use openotch_ui::rune::tok::{motion, type_};
use openotch_ui::rune::{AppSpec, Cx, El, col, el, text};
use openotch_ui::tokens;

/// Which silhouette the surface uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    /// Flush with the top edge: square top corners, rounded bottom corners.
    #[default]
    Notch,
    /// The floating rounded island below the top edge.
    Island,
}

/// Whether the surface is resting closed or showing the open panel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Visibility {
    /// The thin collapsed bar.
    #[default]
    Collapsed,
    /// The open 680 x 360 panel.
    Open,
}

/// What the shape reacts to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotchEvent {
    /// The pointer entered (`true`) or left (`false`) the shape after Rune's hover delays.
    Hover(bool),
    /// A click on the shape toggles the pin.
    Press,
}

/// Current notch state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NotchState {
    /// Which silhouette is drawn.
    pub shape: Shape,
    /// Collapsed or open.
    pub visibility: Visibility,
    /// Whether a click pinned the surface open.
    pub pinned: bool,
}

/// Size, bottom radius and top gap of the shape in points.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NotchMetrics {
    /// Width in points.
    pub width: f32,
    /// Height in points.
    pub height: f32,
    /// Bottom corner radius in points (all corners for the Island).
    pub radius: f32,
    /// Distance from the top edge in points.
    pub top_gap: f32,
}

/// Apply one input event to `state` and report whether the visible shape changed.
///
/// Pure: it never reads the clock or performs I/O. Rune supplies the hover
/// delays and its own virtual clock.
pub fn step(state: &mut NotchState, event: NotchEvent) -> bool {
    let before = state.visibility;
    match event {
        NotchEvent::Hover(true) => state.visibility = Visibility::Open,
        // A pinned surface stays open when the pointer leaves; unpinning lets the
        // next leave decide, and unpinning while the pointer is inside stays open.
        NotchEvent::Hover(false) if !state.pinned => state.visibility = Visibility::Collapsed,
        NotchEvent::Hover(false) => {}
        NotchEvent::Press => {
            state.pinned = !state.pinned;
            if state.pinned {
                state.visibility = Visibility::Open;
            }
        }
    }
    state.visibility != before
}

/// Size, radius and top gap for `shape` showing `visibility`, in points.
pub fn metrics(shape: Shape, visibility: Visibility) -> NotchMetrics {
    match (shape, visibility) {
        (Shape::Notch, Visibility::Collapsed) => NotchMetrics {
            width: tokens::NOTCH_COLLAPSED_WIDTH,
            height: tokens::NOTCH_COLLAPSED_HEIGHT,
            radius: tokens::NOTCH_COLLAPSED_RADIUS,
            top_gap: tokens::NOTCH_TOP_GAP,
        },
        (Shape::Notch, Visibility::Open) => NotchMetrics {
            width: tokens::PANEL_WIDTH,
            height: tokens::PANEL_HEIGHT,
            radius: tokens::PANEL_RADIUS,
            top_gap: tokens::NOTCH_TOP_GAP,
        },
        (Shape::Island, Visibility::Collapsed) => NotchMetrics {
            width: tokens::PILL_WIDTH,
            height: tokens::PILL_HEIGHT,
            radius: tokens::PILL_RADIUS,
            top_gap: tokens::ISLAND_TOP_GAP,
        },
        (Shape::Island, Visibility::Open) => NotchMetrics {
            width: tokens::PANEL_WIDTH,
            height: tokens::PANEL_HEIGHT,
            radius: tokens::PANEL_RADIUS,
            top_gap: tokens::ISLAND_TOP_GAP,
        },
    }
}

/// Build the notch view for the full-display transparent surface.
pub fn view(state: &NotchState, _cx: &mut Cx<NotchState>) -> El {
    let metrics = metrics(state.shape, state.visibility);
    let content = match state.visibility {
        Visibility::Open => col()
            .gap(tokens::CONTENT_GAP)
            .child(
                text("Openotch")
                    .font(type_::TITLE)
                    .color(tokens::TEXT_PRIMARY),
            )
            .child(
                text("Stage 1")
                    .font(type_::BODY)
                    .color(tokens::TEXT_SECONDARY),
            ),
        Visibility::Collapsed => col().child(
            text("9:41")
                .key("clock")
                .font(type_::BODY)
                .color(tokens::TEXT_PRIMARY),
        ),
    };

    let shape = el()
        .key("notch")
        .size(metrics.width, metrics.height)
        // Only this element is a native input region. With OverlayInput::Regions
        // every click outside it passes through the full-display host.
        .hit()
        .fill(tokens::SURFACE_BASE)
        .border(tokens::RIM_WIDTH, tokens::RIM)
        .center()
        .motion(motion::SNAPPY)
        .hover_delays(
            Duration::from_millis(tokens::HOVER_OPEN_DELAY_MS),
            Duration::from_millis(tokens::HOVER_LEAVE_DELAY_MS),
        )
        .on_hover_change(|s: &mut NotchState, inside, tx| {
            if step(s, NotchEvent::Hover(inside)) {
                tx.animated();
            }
        })
        .on_press_tx(|s: &mut NotchState, tx| {
            if step(s, NotchEvent::Press) {
                tx.animated();
            }
        })
        .child(content);

    let shape = match state.shape {
        Shape::Notch => shape.corners([0.0, 0.0, metrics.radius, metrics.radius]),
        Shape::Island => shape.radius(metrics.radius),
    };

    col()
        .w_full()
        .h_full()
        .items_center()
        .justify_start()
        .pt(metrics.top_gap)
        .child(shape)
}

/// The Rune application specification, including every snapshot scene.
pub fn app_spec() -> AppSpec<NotchState> {
    AppSpec {
        scenes: &[
            ("notch-collapsed", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Collapsed;
                s.pinned = false;
            }),
            ("notch-open", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
            }),
            ("island-collapsed", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Collapsed;
                s.pinned = false;
            }),
            ("island-open", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
            }),
            // Older scene names keep working as Notch aliases.
            ("collapsed", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Collapsed;
                s.pinned = false;
            }),
            ("open", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
            }),
        ],
        ..AppSpec::new(
            "Openotch",
            (tokens::PANEL_WIDTH, tokens::PANEL_HEIGHT),
            NotchState::default,
            view,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openotch_ui::rune::{Env, Runtime};

    #[test]
    fn metrics_for_all_shape_and_visibility_combinations() {
        assert_eq!(
            metrics(Shape::Notch, Visibility::Collapsed),
            NotchMetrics {
                width: 290.0,
                height: 45.0,
                radius: 22.0,
                top_gap: 0.0,
            }
        );
        assert_eq!(
            metrics(Shape::Notch, Visibility::Open),
            NotchMetrics {
                width: 680.0,
                height: 360.0,
                radius: 26.0,
                top_gap: 0.0,
            }
        );
        assert_eq!(
            metrics(Shape::Island, Visibility::Collapsed),
            NotchMetrics {
                width: 168.0,
                height: 40.0,
                radius: 20.0,
                top_gap: 6.0,
            }
        );
        assert_eq!(
            metrics(Shape::Island, Visibility::Open),
            NotchMetrics {
                width: 680.0,
                height: 360.0,
                radius: 26.0,
                top_gap: 6.0,
            }
        );
    }

    #[test]
    fn hover_in_opens_and_hover_out_collapses() {
        let mut state = NotchState::default();
        assert!(step(&mut state, NotchEvent::Hover(true)));
        assert_eq!(state.visibility, Visibility::Open);
        assert!(step(&mut state, NotchEvent::Hover(false)));
        assert_eq!(state.visibility, Visibility::Collapsed);
    }

    #[test]
    fn hover_out_while_pinned_stays_open() {
        let mut state = NotchState {
            visibility: Visibility::Open,
            pinned: true,
            ..Default::default()
        };
        assert!(!step(&mut state, NotchEvent::Hover(false)));
        assert_eq!(state.visibility, Visibility::Open);
    }

    #[test]
    fn press_toggles_pin_and_pinning_opens() {
        let mut state = NotchState::default();
        assert!(step(&mut state, NotchEvent::Press));
        assert!(state.pinned);
        assert_eq!(state.visibility, Visibility::Open);

        // Unpinning does not close a surface the pointer is still over.
        step(&mut state, NotchEvent::Press);
        assert!(!state.pinned);
        assert_eq!(state.visibility, Visibility::Open);
    }

    #[test]
    fn collapsed_scenes_show_the_clock_and_open_scene_shows_the_panel_title() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        for shape in [Shape::Notch, Shape::Island] {
            let mut rt = Runtime::new(
                NotchState {
                    shape,
                    ..Default::default()
                },
                view,
                viewport,
                Env::new(true, 1.0),
            );
            rt.frame(0.0);
            assert!(
                rt.find("clock").is_some(),
                "{shape:?} collapsed must contain the clock"
            );
        }

        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        assert!(
            rt.elements()
                .iter()
                .any(|element| element.text.as_deref() == Some("Openotch")),
            "open scene must contain the panel title"
        );
    }

    #[test]
    fn hovering_opens_then_leaving_collapses_after_the_leave_delay() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(NotchState::default(), view, viewport, Env::new(true, 1.0));
        rt.frame(0.0);

        let (x, y) = (viewport.0 / 2.0, tokens::NOTCH_COLLAPSED_HEIGHT / 2.0);
        rt.pointer_move(x, y);
        rt.frame(tokens::HOVER_OPEN_DELAY_MS as f64 / 1_000.0 + 0.01);
        assert_eq!(rt.state.visibility, Visibility::Open);

        // Far below the open panel, still inside the virtual window.
        rt.pointer_move(x, viewport.1 - 1.0);
        rt.frame(tokens::HOVER_LEAVE_DELAY_MS as f64 / 1_000.0 + 0.01);
        assert_eq!(rt.state.visibility, Visibility::Collapsed);
    }
}
