//! Runtime checks for the Haze bento panel.

use openotch_ui::rune::{Env, Runtime};
use openotch_ui::theme::Theme;
use openotch_ui::tokens;

use crate::notch::{NotchState, PanelTab, Visibility};

use super::haze::view;

#[test]
fn the_power_row_is_controls_only() {
    for panel in [
        PanelTab::Timer,
        PanelTab::Clipboard,
        PanelTab::Media,
        PanelTab::System,
        PanelTab::Controls,
        PanelTab::Calculator,
        PanelTab::More,
        PanelTab::Links,
        PanelTab::Notifications,
        PanelTab::Shelf,
        PanelTab::Calls,
    ] {
        let state = NotchState {
            theme: Theme::Haze,
            panel,
            visibility: Visibility::Open,
            ..NotchState::default()
        };
        let mut runtime = Runtime::new(
            state,
            |state: &NotchState, _cx| view(state),
            (tokens::PANEL_WIDTH, tokens::PANEL_HEIGHT),
            Env::new(true, 1.0),
        );
        runtime.frame(0.0);
        let has_power = runtime
            .elements()
            .iter()
            .any(|element| element.key.as_deref() == Some("haze-power"));
        assert_eq!(
            has_power,
            panel == PanelTab::Controls,
            "{panel:?} must only draw the power row on Controls"
        );
    }
}
