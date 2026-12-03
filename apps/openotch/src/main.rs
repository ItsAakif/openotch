//! Openotch's composition root.
//!
//! Live: `App::windowless` runs a full-display, region-input Rune overlay plus a
//! 1x1 hidden host window. Only the shape marked `.hit()` takes input; every
//! other click lands on the desktop.
//!
//! Headless: Rune's `--snap`/`--tree` cannot export native overlay surfaces, so
//! the same state and view render through `WindowOptions::overlay` on a
//! full-display window. That keeps all four shape/visibility scenes snapshotable
//! without changing what the live app draws.

#![forbid(unsafe_code)]

use openotch_shell::{NotchState, Shape, app_spec, view};
use openotch_ui::rune::{
    AnyWindowSpec, App, Display, DisplayTarget, KeyPolicy, OverlayInput, OverlayOptions,
    OverlayPlacement, OverlaySpec, RunOptions, WindowOptions, WindowSpec, WindowsWindowOptions,
    is_headless, run_windows_with,
};
use openotch_ui::tokens;

/// Start the live app as the floating Island instead of the default Notch.
const ISLAND_FLAG: &str = "--island";

fn main() {
    let island = std::env::args().any(|arg| arg == ISLAND_FLAG);
    run_windows_with(RunOptions { accessory: true }, move |displays| {
        let Some(display) = displays
            .iter()
            .find(|display| display.primary)
            .or_else(|| displays.first())
        else {
            return Vec::new();
        };
        if is_headless() {
            vec![headless_window(display, island)]
        } else {
            vec![live_window(display, island)]
        }
    });
}

fn initial_state(island: bool) -> NotchState {
    if island {
        NotchState {
            shape: Shape::Island,
            ..NotchState::default()
        }
    } else {
        NotchState::default()
    }
}

fn app(island: bool) -> App<NotchState> {
    App::new(app_spec()).init(move || initial_state(island))
}

/// Headless export path: a full-display transparent window carrying the same view.
fn headless_window(display: &Display, island: bool) -> AnyWindowSpec {
    WindowSpec::from_app("notch", app(island))
        .configured_options(WindowOptions::overlay(display).into())
        .into()
}

/// Live path: a windowless app whose full-display overlay takes input only on the shape.
fn live_window(display: &Display, island: bool) -> AnyWindowSpec {
    let mut app = app(island).windowless();
    let overlay = app.overlay(
        OverlaySpec::new(
            "Openotch",
            (tokens::PANEL_WIDTH, tokens::PANEL_HEIGHT),
            view,
        )
        .options(OverlayOptions {
            placement: Some(OverlayPlacement::FullScreen),
            display: DisplayTarget::Primary,
            input: OverlayInput::Regions,
            keys: KeyPolicy::None,
            prewarm: true,
            ..Default::default()
        }),
        initial_state(island),
    );
    overlay.show();

    // Rune keeps the event loop alive through a host window even when the app
    // is windowless. Keep it 1x1, hidden, non-activating and out of the taskbar.
    let host = WindowOptions {
        visible: false,
        borderless: true,
        position: Some(display.position),
        physical_size: Some((1, 1)),
        min_size: Some((1.0, 1.0)),
        max_size: Some((1.0, 1.0)),
        resizable: false,
        ..Default::default()
    }
    .windows(
        WindowsWindowOptions::default()
            .tool_window(true)
            .no_activate(true),
    );
    WindowSpec::from_app("host", app)
        .configured_options(host)
        .into()
}
