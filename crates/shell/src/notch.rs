//! The Stage 0 notch: state, metrics and view.
//!
//! Collapsed is a small pill; open is a panel with the product name and stage. The
//! view is pure: it reads state and returns an element tree, with no I/O and no
//! direct platform access.

use openotch_ui::rune::tok::type_;
use openotch_ui::rune::{AppSpec, Cx, El, col, el, text};
use openotch_ui::tokens;

/// What the notch currently shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NotchState {
    /// The small pill at the top edge.
    #[default]
    Collapsed,
    /// The open panel with the product name and stage.
    Open,
}

/// Size and corner radius of the notch in points.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NotchMetrics {
    /// Width in points.
    pub width: f32,
    /// Height in points.
    pub height: f32,
    /// Corner radius in points.
    pub radius: f32,
}

/// Size and corner radius of the notch showing `state`, in points.
pub fn metrics(state: NotchState) -> NotchMetrics {
    match state {
        NotchState::Open => NotchMetrics {
            width: tokens::PANEL_WIDTH,
            height: tokens::PANEL_HEIGHT,
            radius: tokens::PANEL_RADIUS,
        },
        NotchState::Collapsed => NotchMetrics {
            width: tokens::PILL_WIDTH,
            height: tokens::PILL_HEIGHT,
            radius: tokens::PILL_RADIUS,
        },
    }
}

/// Build the notch view for `state` inside the full-display transparent window.
pub fn view(state: &NotchState, _cx: &mut Cx<NotchState>) -> El {
    let metrics = metrics(*state);

    let content = match state {
        NotchState::Open => col()
            .gap(tokens::CONTENT_GAP)
            .child(
                text("Openotch")
                    .font(type_::TITLE)
                    .color(tokens::TEXT_PRIMARY),
            )
            .child(
                text("Stage 0")
                    .font(type_::BODY)
                    .color(tokens::TEXT_SECONDARY),
            ),
        NotchState::Collapsed => {
            col().child(text("9:41").font(type_::BODY).color(tokens::TEXT_PRIMARY))
        }
    };

    let notch = el()
        .key("notch")
        .size(metrics.width, metrics.height)
        .radius(metrics.radius)
        .fill(tokens::SURFACE_BASE)
        .border(tokens::RIM_WIDTH, tokens::RIM)
        .center()
        .child(content);

    col()
        .w_full()
        .h_full()
        .items_center()
        .justify_start()
        .padding(tokens::EDGE_GAP)
        .child(notch)
}

/// The Rune application specification, including both snapshot scenes.
pub fn app_spec() -> AppSpec<NotchState> {
    AppSpec {
        scenes: &[
            ("collapsed", |state| *state = NotchState::Collapsed),
            ("open", |state| *state = NotchState::Open),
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

    #[test]
    fn collapsed_uses_the_pill_metrics() {
        assert_eq!(
            metrics(NotchState::Collapsed),
            NotchMetrics {
                width: 168.0,
                height: 40.0,
                radius: 20.0,
            }
        );
    }

    #[test]
    fn open_uses_the_panel_metrics() {
        assert_eq!(
            metrics(NotchState::Open),
            NotchMetrics {
                width: 680.0,
                height: 360.0,
                radius: 26.0,
            }
        );
    }
}
