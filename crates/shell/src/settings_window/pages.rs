//! The settings window's page sections.
//!
//! Each section groups a few rows under one uppercase label.

use openotch_ui::rune::{El, text};
use openotch_ui::{components, tokens};

use super::SettingsWindowState;
use super::rows::{
    capture_row, monitor_row, reserve_row, section, shape_row, startup_row, surface_row,
};

/// The Appearance section: silhouette and surface.
pub(super) fn appearance_section(state: &SettingsWindowState) -> El {
    section("Appearance", vec![shape_row(state), surface_row(state)])
}

/// The Window section: monitor, reservation, login and capture.
pub(super) fn window_section(state: &SettingsWindowState) -> El {
    section(
        "Window",
        vec![
            monitor_row(state),
            reserve_row(state),
            startup_row(state),
            capture_row(state),
        ],
    )
}

/// The About section: version and licence.
pub(super) fn about_section() -> El {
    section(
        "About",
        vec![components::settings_row(
            "Openotch",
            "MIT licensed · github.com/ItsAakif/openotch",
            text("0.1.0")
                .font(tokens::CAPTION_TEXT)
                .color(tokens::TEXT_FAINT),
        )],
    )
}
