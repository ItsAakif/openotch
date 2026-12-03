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

mod shell_integration;

use std::sync::mpsc::{self, Sender};

use openotch_platform::store;
use openotch_shell::{NotchState, Settings, Shape, app_spec, view};
use openotch_ui::rune::{
    AnyWindowSpec, App, Display, DisplayTarget, KeyPolicy, OverlayInput, OverlayOptions,
    OverlayPlacement, OverlaySpec, RunOptions, WindowOptions, WindowSpec, WindowsWindowOptions,
    is_headless, run_windows_with,
};
use openotch_ui::tokens;

/// Start the live app as the floating Island instead of the configured shape.
const ISLAND_FLAG: &str = "--island";
/// File name of the persisted shell settings in the app data directory.
const SETTINGS_FILE: &str = "settings.json";

fn main() {
    let island = std::env::args().any(|arg| arg == ISLAND_FLAG);
    let headless = is_headless();
    // Read persisted settings once, before the event loop starts. Headless runs
    // use deterministic defaults; only live runs touch the store.
    let settings = if headless {
        headless_settings(island)
    } else {
        live_settings(island)
    };
    run_windows_with(RunOptions { accessory: true }, move |displays| {
        let Some(display) = displays
            .iter()
            .find(|display| display.primary)
            .or_else(|| displays.first())
        else {
            return Vec::new();
        };
        if headless {
            vec![headless_window(display, settings)]
        } else {
            vec![live_window(display, settings)]
        }
    });
}

/// Headless runs stay deterministic: fixed defaults, no persisted file, no writer.
fn headless_settings(island: bool) -> Settings {
    if island {
        Settings {
            shape: Shape::Island,
            ..Settings::default()
        }
    } else {
        Settings::default()
    }
}

/// Live runs start from the saved settings; `--island` overrides the shape.
fn live_settings(island: bool) -> Settings {
    // A missing, unreadable, or malformed file falls back to defaults; the next
    // shape change writes a clean file.
    let mut settings = store::load::<Settings>(SETTINGS_FILE)
        .ok()
        .flatten()
        .unwrap_or_default();
    if island {
        settings.shape = Shape::Island;
    }
    settings
}

/// Receive shape changes on a background thread and persist each one.
///
/// The unbounded channel is non-blocking for the UI. A failed save is reported
/// on stderr only; it never interrupts the frame loop.
fn spawn_settings_writer() -> Sender<Settings> {
    let (tx, rx) = mpsc::channel::<Settings>();
    std::thread::spawn(move || {
        for settings in rx {
            if let Err(error) = store::save(SETTINGS_FILE, &settings) {
                eprintln!("openotch: could not save settings: {error}");
            }
        }
    });
    tx
}

fn app(state: NotchState) -> App<NotchState> {
    App::new(app_spec()).init(move || state.clone())
}

/// Headless export path: a full-display transparent window carrying the same view.
fn headless_window(display: &Display, settings: Settings) -> AnyWindowSpec {
    let state = NotchState {
        shape: settings.shape,
        ..NotchState::default()
    };
    WindowSpec::from_app("notch", app(state))
        .configured_options(WindowOptions::overlay(display).into())
        .into()
}

/// Live path: a windowless app whose full-display overlay takes input only on the shape.
fn live_window(display: &Display, settings: Settings) -> AnyWindowSpec {
    let state = NotchState {
        shape: settings.shape,
        settings_tx: Some(spawn_settings_writer()),
        ..NotchState::default()
    };
    let mut app = app(state.clone()).windowless();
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
        state,
    );
    overlay.show();

    // Live-only shell integration: the tray icon and the global show/hide
    // shortcut. Headless runs never reach `live_window`, so they create neither.
    shell_integration::install(overlay.clone(), app.handle());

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
