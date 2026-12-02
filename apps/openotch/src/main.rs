//! Openotch's composition root.
//!
//! Stage 0 creates one transparent, click-through overlay on the primary display
//! and renders the notch.

#![forbid(unsafe_code)]

use openotch_shell::app_spec;
use openotch_ui::rune::{WindowOptions, WindowSpec, WindowsWindowOptions, run_windows};

fn main() {
    run_windows(|displays| {
        let Some(display) = displays
            .iter()
            .find(|display| display.primary)
            .or_else(|| displays.first())
        else {
            return Vec::new();
        };
        vec![
            WindowSpec::new("notch", app_spec()).configured_options(
                WindowOptions::overlay(display).windows(
                    WindowsWindowOptions::default()
                        .no_activate(true)
                        .tool_window(true),
                ),
            ),
        ]
    });
}
