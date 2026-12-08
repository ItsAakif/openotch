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

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

mod shell_integration;

use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};

use openotch_platform::instance;
use openotch_platform::{
    accent, appbar, audio, brightness, clipboard, media, notifications, radios, store, taskbar,
};
use openotch_shell::taskbar as bar;
use openotch_shell::{
    AccentSource, ClipboardCount, DisplayChoice, LastTool, LiveAppBarWriter, MonitorTargets,
    NotchState, Settings, SettingsWindowState, Shape, StartupWriter, Surface, Theme, Visibility,
    app_spec, settings_window, view,
};
use openotch_ui::rune::{
    Align, AnyWindowSpec, App, Display, DisplayTarget, KeyPolicy, OverlayHandle, OverlayInput,
    OverlayOptions, OverlayPlacement, OverlaySpec, RunOptions, ScreenEdge, Tx, WindowBackdrop,
    WindowHandle, WindowOptions, WindowSpec, WindowsWindowOptions, is_headless, open_window,
    run_windows_with,
};
use openotch_ui::{srgb8, tokens};

/// Start the live app as the floating Island instead of the configured shape.
const ISLAND_FLAG: &str = "--island";
/// Show the separate settings window at launch (live verification only).
const SETTINGS_FLAG: &str = "--settings";
/// Enable the floating bottom bar for this launch (live verification only).
const TASKBAR_FLAG: &str = "--taskbar";
/// File name of the persisted shell settings in the app data directory.
const SETTINGS_FILE: &str = "settings.json";
/// Write a JSON app snapshot and exit without a window (Stage A evidence).
const APPS_DUMP_FLAG: &str = "--apps-dump";
/// Per-session named mutex that makes a second live launch exit immediately.
const SINGLE_INSTANCE: &str = "Local\\Openotch.SingleInstance";

fn main() {
    // `--apps-dump` is a headless evidence verb: it enumerates on the taskbar
    // worker thread, prints JSON and never creates a window, tray or worker.
    if std::env::args().any(|arg| arg == APPS_DUMP_FLAG) {
        match taskbar::dump_json() {
            Ok(json) => println!("{json}"),
            Err(error) => {
                eprintln!("openotch: could not dump running apps: {error}");
                std::process::exit(1);
            }
        }
        return;
    }
    let island = std::env::args().any(|arg| arg == ISLAND_FLAG);
    let settings_at_launch = std::env::args().any(|arg| arg == SETTINGS_FLAG);
    let taskbar_at_launch = std::env::args().any(|arg| arg == TASKBAR_FLAG);
    let headless = is_headless();
    // A settings scene renders the settings window instead of the notch. It is
    // headless-only, so a live `--scene` never changes what the tray opens.
    let settings_scene = if headless {
        argument_value("--scene").filter(|name| name.starts_with("settings-"))
    } else {
        None
    };
    // The four bottom-bar scenes render the second surface headlessly.
    let bar_scene = if headless {
        argument_value("--scene").filter(|name| name.starts_with("taskbar-"))
    } else {
        None
    };
    // Live runs claim the single-instance mutex before any window, tray or
    // worker exists. Headless exports skip it so two renders can run at once.
    // Holding the guard for the rest of `main` keeps the name for this process.
    let _instance_guard = if headless {
        None
    } else {
        match instance::acquire(SINGLE_INSTANCE) {
            Ok(guard) => Some(guard),
            Err(instance::InstanceError::AlreadyRunning) => {
                // The first instance owns the tray and overlay; this one exits
                // before doing anything.
                std::process::exit(0);
            }
            Err(error) => {
                // A denied mutex must not stop the app from starting; log the
                // degradation and continue without the guard.
                eprintln!("openotch: single-instance guard unavailable: {error}");
                None
            }
        }
    };
    // Read persisted settings once, before the event loop starts. Headless runs
    // use deterministic defaults; only live runs touch the store.
    let settings = if headless {
        headless_settings(island)
    } else {
        live_settings(island, taskbar_at_launch)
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
            if settings_scene.is_some() {
                vec![headless_settings_window(display, settings)]
            } else if bar_scene.is_some() {
                vec![headless_bar_window(display)]
            } else {
                vec![headless_window(display, settings)]
            }
        } else {
            // Secondary is the first non-primary display; the id is valid for
            // this event-loop session only, so it is rebuilt on every launch.
            let secondary = displays
                .iter()
                .find(|display| !display.primary)
                .and_then(|display| display.id.clone())
                .map(DisplayTarget::Id);
            vec![live_window(
                display,
                settings,
                settings_at_launch,
                secondary,
            )]
        }
    });
}

/// Headless runs stay deterministic: fixed defaults, no persisted file, no writer.
///
/// The scene baselines pin the legacy black body so they stay byte-identical;
/// the live iOS shell always normalizes to glass.
fn headless_settings(island: bool) -> Settings {
    Settings {
        shape: if island { Shape::Island } else { Shape::Notch },
        surface: Surface::Black,
        ..Settings::default()
    }
}

/// The value after `flag`, when it is present.
fn argument_value(flag: &str) -> Option<String> {
    let mut args = std::env::args().skip_while(|arg| arg != flag);
    args.next()?;
    args.next()
}

/// Live runs start from the saved settings; `--island` and `--taskbar` override.
fn live_settings(island: bool, taskbar_at_launch: bool) -> Settings {
    // A missing, unreadable, or malformed file falls back to defaults; the next
    // shape change writes a clean file. A v1 file is normalized in memory and
    // rewritten on the first change.
    let mut settings = store::load::<Settings>(SETTINGS_FILE)
        .ok()
        .flatten()
        .unwrap_or_default()
        .normalize();
    if island {
        settings.shape = Shape::Island;
    }
    if taskbar_at_launch {
        settings.taskbar_enabled = true;
    }
    settings
}

/// Forward bar app snapshots from the second worker into the bar overlay.
///
/// The worker owns enumeration and icon extraction; this thread only hands each
/// immutable snapshot to the overlay, so the UI thread never touches Win32.
fn install_bar_apps(overlay: OverlayHandle<bar::BarState>, events: Receiver<taskbar::AppsEvent>) {
    let spawned = std::thread::Builder::new()
        .name(String::from("openotch-bar-apps-apply"))
        .spawn(move || {
            for event in events {
                overlay.update(move |state, _| state.apps.apply_event(event));
            }
        });
    if let Err(error) = spawned {
        eprintln!("openotch: bar app apply thread unavailable: {error}");
    }
}

/// Run Start and Search requests off the UI thread.
///
/// Opening a native shell surface is a process launch, never a frame-loop call.
/// A failure is reported on stderr; the bar keeps its honest disabled notice
/// when no worker is connected.
fn install_bar_shell(actions: Receiver<bar::ShellAction>) {
    let spawned = std::thread::Builder::new()
        .name(String::from("openotch-bar-shell"))
        .spawn(move || {
            for action in actions {
                let argument = match action {
                    bar::ShellAction::Start => "shell:AppsFolder",
                    bar::ShellAction::Search => "search-ms:",
                };
                if let Err(error) = Command::new("explorer.exe").arg(argument).spawn() {
                    eprintln!("openotch: could not open the native shell: {error}");
                }
            }
        });
    if let Err(error) = spawned {
        eprintln!("openotch: bar shell thread unavailable: {error}");
    }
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

/// The live settings-window factory, installed once by [`live_window`].
///
/// The window is not created at startup: the tray, the panel's gear and
/// `--settings` create it on first request. The overlay's poll is a plain
/// `fn` pointer and cannot capture, so the live factory lives here. Headless
/// runs never install one and never create a window.
static SETTINGS_OPENER: OnceLock<Arc<SettingsOpener>> = OnceLock::new();

/// The shell's poll signature.
type ShellPoll = fn(&mut NotchState, f64, &mut Tx) -> bool;

/// The shell's own poll, kept so the live wrapper can add the settings factory
/// without replacing the clock, media and settings-write timers.
static SHELL_POLL: OnceLock<Option<ShellPoll>> = OnceLock::new();

/// Builds the separate settings window on its first request.
///
/// Every field is captured at launch, when the old code created a hidden
/// window; the window itself waits for a tray click, a panel open or the
/// `--settings` flag.
struct SettingsOpener {
    settings: Settings,
    last_tool: LastTool,
    display: DisplayChoice,
    monitors: MonitorTargets,
    clipboard_count: ClipboardCount,
    settings_tx: Sender<Settings>,
    copy_tx: Option<Sender<clipboard::ClipboardWrite>>,
    overlay: OverlayHandle<NotchState>,
    size: (f32, f32),
    scale: f32,
    handle: Mutex<Option<WindowHandle>>,
}

impl SettingsOpener {
    /// The settings window, created on first use.
    ///
    /// Must run on the UI thread: `open_window` queues the window for the end of
    /// the current turn.
    fn handle(&self) -> WindowHandle {
        let mut slot = self
            .handle
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(handle) = slot.as_ref() {
            return handle.clone();
        }
        let settings = &self.settings;
        let spec = WindowSpec::from_app(
            "settings",
            // No native window until the first `show()`: a queued window is
            // created deferred, so only the handle and its state exist until a
            // request actually opens it. Closing hides instead of ending the
            // window, so the tray can reopen the same state.
            App::new(settings_window::app_spec()).windowless(),
        )
        .state(SettingsWindowState {
            shape: settings.shape,
            surface: settings.surface,
            theme: settings.theme,
            accent_source: settings.accent_source,
            material_secondary: settings.material_secondary,
            material_dynamic: settings.material_dynamic,
            display: self.display,
            open_on: settings.open_on,
            hover_open_delay_ms: settings.hover_open_delay_ms,
            hover_leave_delay_ms: settings.hover_leave_delay_ms,
            reduce_motion: settings.reduce_motion,
            remember_last_tool: settings.remember_last_tool,
            last_tool: self.last_tool.clone(),
            clock_seconds: settings.clock_seconds,
            media_progress: settings.media_progress,
            clipboard_limit: settings.clipboard_limit,
            nothing_name: settings.nothing_name.clone(),
            taskbar_enabled: settings.taskbar_enabled,
            taskbar_theme: settings.taskbar_theme,
            taskbar_reserve_space: settings.taskbar_reserve_space,
            taskbar_auto_hide: settings.taskbar_auto_hide,
            taskbar_acrylic: settings.taskbar_acrylic,
            clipboard_count: Some(self.clipboard_count.clone()),
            monitors: self.monitors.clone(),
            launch_at_startup: settings.launch_at_startup,
            reserve_space: settings.reserve_space,
            exclude_from_capture: settings.exclude_from_capture,
            settings_tx: Some(self.settings_tx.clone()),
            copy_tx: self.copy_tx.clone(),
            overlay: Some(self.overlay.clone()),
            startup: Some(StartupWriter),
            appbar: Some(Arc::new(LiveAppBarWriter)),
            ..SettingsWindowState::default()
        })
        .options(WindowOptions {
            visible: false,
            borderless: false,
            resizable: false,
            physical_size: Some((
                (self.size.0 * self.scale).round() as u32,
                (self.size.1 * self.scale).round() as u32,
            )),
            min_size: Some((self.size.0, self.size.1)),
            max_size: Some((self.size.0, self.size.1)),
            ..Default::default()
        });
        let handle = open_window(spec);
        *slot = Some(handle.clone());
        handle
    }

    /// Show and focus the settings window, creating it on first request.
    fn show(&self) {
        let handle = self.handle();
        handle.show();
        handle.focus();
    }
}

/// The shell's poll plus the live-only lazy settings window.
///
/// The panel's Settings gear reads `NotchState::settings_window` and does
/// nothing when it is empty, so the handle is filled when the panel first
/// opens: the gear can only be pressed after that.
fn poll(state: &mut NotchState, t: f64, tx: &mut Tx) -> bool {
    let changed = SHELL_POLL
        .get()
        .copied()
        .flatten()
        .is_some_and(|poll| poll(state, t, tx));
    let created = match SETTINGS_OPENER.get() {
        Some(opener) if state.visibility == Visibility::Open && state.settings_window.is_none() => {
            state.settings_window = Some(opener.handle());
            true
        }
        _ => false,
    };
    changed || created
}

fn app(state: NotchState) -> App<NotchState> {
    let mut spec = app_spec();
    // Headless runs share this wrapper; with no opener installed it creates
    // nothing, so their scenes stay deterministic.
    let _ = SHELL_POLL.set(spec.poll);
    spec.poll = Some(poll);
    App::new(spec).init(move || state.clone())
}

/// Headless export path: a full-display transparent window carrying the same view.
fn headless_window(display: &Display, settings: Settings) -> AnyWindowSpec {
    let mut state = NotchState::default();
    state.apply_settings(&settings);
    WindowSpec::from_app("notch", app(state))
        .configured_options(WindowOptions::overlay(display).into())
        .into()
}

/// Headless export for the four `taskbar-*` scenes.
///
/// The window is the full display, exactly like the notch export, so the bar
/// lands at the bottom edge with its real margin and the same view the live
/// overlay draws. Rune's `--scale` renders the same scene at 100% or 150%.
fn headless_bar_window(display: &Display) -> AnyWindowSpec {
    WindowSpec::from_app("taskbar", App::new(bar::app_spec()))
        .configured_options(WindowOptions::overlay(display).into())
        .into()
}

/// Headless settings export: the real 720 x 560 window and its scenes.
///
/// `--scene settings-general` (or another `settings-*` name) selects this path
/// instead of the notch, so the same `--snap`/`--tree` flags render the settings
/// window without a second renderer.
fn headless_settings_window(display: &Display, settings: Settings) -> AnyWindowSpec {
    let state = SettingsWindowState {
        shape: settings.shape,
        surface: settings.surface,
        theme: settings.theme,
        accent_source: settings.accent_source,
        material_secondary: settings.material_secondary,
        material_dynamic: settings.material_dynamic,
        display: settings.display,
        open_on: settings.open_on,
        hover_open_delay_ms: settings.hover_open_delay_ms,
        hover_leave_delay_ms: settings.hover_leave_delay_ms,
        reduce_motion: settings.reduce_motion,
        remember_last_tool: settings.remember_last_tool,
        last_tool: LastTool::from_name(&settings.last_tool),
        clock_seconds: settings.clock_seconds,
        media_progress: settings.media_progress,
        clipboard_limit: settings.clipboard_limit,
        nothing_name: settings.nothing_name.clone(),
        taskbar_enabled: settings.taskbar_enabled,
        taskbar_theme: settings.taskbar_theme,
        taskbar_reserve_space: settings.taskbar_reserve_space,
        taskbar_auto_hide: settings.taskbar_auto_hide,
        taskbar_acrylic: settings.taskbar_acrylic,
        launch_at_startup: settings.launch_at_startup,
        reserve_space: settings.reserve_space,
        exclude_from_capture: settings.exclude_from_capture,
        ..SettingsWindowState::default()
    };
    WindowSpec::new("settings", settings_window::app_spec())
        .state(state)
        .options(WindowOptions {
            position: Some(display.position),
            borderless: false,
            resizable: false,
            min_size: Some((tokens::SETTINGS_WIDTH, tokens::SETTINGS_HEIGHT)),
            max_size: Some((tokens::SETTINGS_WIDTH, tokens::SETTINGS_HEIGHT)),
            ..Default::default()
        })
        .into()
}

/// Live path: a windowless app whose full-display overlay takes input only on the shape.
fn live_window(
    display: &Display,
    settings: Settings,
    open_settings: bool,
    secondary_target: Option<DisplayTarget>,
) -> AnyWindowSpec {
    // Resolve the saved monitor choice against this session's displays. A stale
    // Secondary choice on a single-monitor machine falls back to Primary.
    let display_choice = match settings.display {
        DisplayChoice::Secondary if secondary_target.is_none() => DisplayChoice::Primary,
        choice => choice,
    };
    let primary_target = DisplayTarget::Primary;
    let follow_target = DisplayTarget::UnderPointer;
    let display_target = match display_choice {
        DisplayChoice::Primary => primary_target.clone(),
        DisplayChoice::Secondary => secondary_target
            .clone()
            .unwrap_or_else(|| primary_target.clone()),
        DisplayChoice::FollowCursor => follow_target.clone(),
    };
    let follow_pointer = matches!(display_choice, DisplayChoice::FollowCursor);
    // The bar shares the notch's display choice; the clone survives the notch
    // overlay's move of its own target.
    let bar_display = display_target.clone();

    // The reservation is live-only: headless exports never touch the work area.
    // A failure is logged and leaves the work area untouched.
    if settings.reserve_space
        && let Err(error) = appbar::set_enabled(true, tokens::NOTCH_COLLAPSED_HEIGHT)
    {
        eprintln!("openotch: could not reserve top space: {error}");
    }

    // Live-only now-playing worker. Headless runs never start it, so snapshots
    // stay deterministic and the test process touches no media session.
    let media_service = match media::MediaService::start() {
        Ok(service) => Some(service),
        Err(error) => {
            eprintln!("openotch: media service unavailable: {error}");
            None
        }
    };
    // Live-only toast-notification worker. Headless runs start nothing, so a
    // snapshot never requests Windows notification access.
    let notification_service = match notifications::NotificationService::start() {
        Ok(service) => Some(service),
        Err(error) => {
            eprintln!("openotch: notification service unavailable: {error}");
            None
        }
    };
    // Live-only output mute worker. Headless runs start nothing, so snapshots
    // stay deterministic and no test touches the real endpoint.
    let audio_service = match audio::AudioService::start() {
        Ok(service) => Some(service),
        Err(error) => {
            eprintln!("openotch: audio service unavailable: {error}");
            None
        }
    };
    // Live-only display brightness worker. Headless runs start nothing, so
    // snapshots stay deterministic and no test touches a real display.
    let brightness_service = match brightness::BrightnessService::start() {
        Ok(service) => Some(service),
        Err(error) => {
            eprintln!("openotch: brightness service unavailable: {error}");
            None
        }
    };
    // Live-only Wi-Fi and Bluetooth radio worker. Headless runs start nothing,
    // so snapshots stay deterministic and no test touches a real radio.
    let radio_service = match radios::RadioService::start() {
        Ok(service) => Some(service),
        Err(error) => {
            eprintln!("openotch: radio service unavailable: {error}");
            None
        }
    };
    let settings_tx = spawn_settings_writer();
    let clipboard_count = ClipboardCount::new();
    // Live-only clipboard copy worker. Headless runs start nothing, so a row
    // press never touches the real clipboard in tests.
    let clipboard_copy_tx = match clipboard::ClipboardService::start_copy() {
        Ok(tx) => Some(tx),
        Err(error) => {
            eprintln!("openotch: clipboard copy worker unavailable: {error}");
            None
        }
    };
    // The settings window's Advanced page uses the same live copy worker for
    // its diagnostics block; headless runs keep both handles at `None`.
    let settings_copy_tx = clipboard_copy_tx.clone();
    // Live-only running-app worker. Headless runs never start it, so snapshots
    // stay deterministic and no test enumerates the real desktop.
    let apps_service = match taskbar::spawn() {
        Ok(service) => Some(service),
        Err(error) => {
            eprintln!("openotch: app worker unavailable: {error}");
            None
        }
    };
    let apps_tx = apps_service.as_ref().map(|(tx, _)| tx.clone());
    // Live runs read the current Windows accent once at startup; DWM failing or
    // reporting no colour keeps the deterministic cyan default. Headless runs
    // never reach this path, so their accent stays the default too.
    let accent_color =
        accent::windows_accent().map_or(tokens::ACCENT_CYAN, |(r, g, b)| srgb8(r, g, b));
    let mut state = NotchState {
        accent: accent_color,
        media_tx: media_service.as_ref().map(|(tx, _)| tx.clone()),
        audio_tx: audio_service.as_ref().map(|(tx, _)| tx.clone()),
        brightness_tx: brightness_service.as_ref().map(|(tx, _)| tx.clone()),
        radios_tx: radio_service.as_ref().map(|(tx, _)| tx.clone()),
        notifications_tx: notification_service.as_ref().map(|(tx, _)| tx.clone()),
        settings_tx: Some(settings_tx.clone()),
        clipboard_count: clipboard_count.clone(),
        clipboard_copy_tx,
        apps_tx,
        ..NotchState::default()
    };
    state.apply_settings(&settings);
    let last_tool = state.last_tool.clone();
    let mut app = app(state.clone()).windowless();
    let overlay = app.overlay(
        OverlaySpec::new(
            "Openotch",
            (tokens::PANEL_WIDTH, tokens::PANEL_HEIGHT),
            view,
        )
        .options(OverlayOptions {
            placement: Some(OverlayPlacement::FullScreen),
            display: display_target,
            follow_pointer,
            input: OverlayInput::Regions,
            keys: KeyPolicy::None,
            exclude_from_capture: settings.exclude_from_capture,
            ..Default::default()
        })
        // No hidden prewarm at startup: the full-display surface exists only
        // while the notch is shown, and hiding gives it back. Content sizing
        // cannot shrink this overlay because its root is the full-display
        // canvas the shape is centred in.
        .release_gpu_when_hidden()
        // Live-only: the overlay owns the artwork image cache. Headless window
        // specs never install this, so their scenes use the detached cache.
        .setup(|state: &mut NotchState, waker| {
            state.art_cache = Some(openotch_ui::art::ArtworkCache::new(waker));
        }),
        state,
    );
    overlay.show();

    if let Some((_commands, events)) = apps_service {
        shell_integration::install_apps(overlay.clone(), events);
    }
    if let Some((_command_tx, snapshots)) = media_service {
        // The overlay state already holds its own command sender, so this local
        // handle can be dropped once the snapshot bridge owns the receiver.
        shell_integration::install_media(overlay.clone(), snapshots);
    }
    if let Some((_command_tx, snapshots)) = audio_service {
        shell_integration::install_audio(overlay.clone(), snapshots);
    }
    if let Some((_command_tx, snapshots)) = brightness_service {
        shell_integration::install_brightness(overlay.clone(), snapshots);
    }
    if let Some((_command_tx, snapshots)) = radio_service {
        shell_integration::install_radios(overlay.clone(), snapshots);
    }
    if let Some((_command_tx, snapshots)) = notification_service {
        shell_integration::install_notifications(overlay.clone(), snapshots);
    }

    // Stage B: the optional floating bottom bar. Creating the overlay only when
    // enabled means an off bar owns no surface, no GPU and no worker; hiding it
    // releases the surface, so an idle bar presents zero frames.
    if settings.taskbar_enabled {
        if settings.taskbar_reserve_space {
            let monitor = appbar::Monitor {
                left: display.position.0,
                top: display.position.1,
                right: display.position.0.saturating_add(display.size.0 as i32),
                bottom: display.position.1.saturating_add(display.size.1 as i32),
                dpi: (display.scale * 96.0).round() as u32,
            };
            if let Err(error) = appbar::set_reserved(
                appbar::AppBarKey::BottomBar,
                appbar::Edge::Bottom,
                monitor,
                tokens::BAR_APPBAR_THICKNESS,
                true,
            ) {
                eprintln!("openotch: could not reserve bottom space: {error}");
            }
        }
        let (bar_apps_tx, bar_events) = match taskbar::spawn() {
            Ok((tx, rx)) => (Some(tx), Some(rx)),
            Err(error) => {
                eprintln!("openotch: bar app worker unavailable: {error}");
                (None, None)
            }
        };
        let (shell_tx, shell_rx) = mpsc::channel();
        install_bar_shell(shell_rx);
        let bar_theme = settings.resolved_bar_theme();
        let bar_accent = match settings.accent_source {
            AccentSource::Custom => srgb8(
                settings.material_secondary[0],
                settings.material_secondary[1],
                settings.material_secondary[2],
            ),
            AccentSource::Windows if bar_theme == Theme::Nothing => tokens::NOTHING_ACCENT,
            AccentSource::Windows => accent_color,
        };
        let bar_state = bar::BarState {
            visibility: if settings.taskbar_auto_hide {
                bar::State::Peek
            } else {
                bar::State::Shown
            },
            theme: bar_theme,
            accent: bar_accent,
            auto_hide: settings.taskbar_auto_hide,
            reduce_motion: settings.reduce_motion,
            acrylic: settings.taskbar_acrylic,
            apps_tx: bar_apps_tx,
            shell_tx: Some(shell_tx),
            ..bar::BarState::default()
        };
        // The bar never takes keys and only its marked regions take the
        // pointer, so the desktop outside the bar stays click-through.
        let mut configured = OverlaySpec::new(
            "OpenotchBar",
            (tokens::BAR_WIDTH, tokens::BAR_MAX_HEIGHT),
            bar::view,
        )
        .options(OverlayOptions {
            placement: Some(OverlayPlacement::Edge {
                edge: ScreenEdge::Bottom,
                margin: tokens::BAR_BOTTOM_MARGIN,
                align: Align::Center,
                inset: 0.0,
            }),
            display: bar_display,
            follow_pointer,
            input: OverlayInput::Regions,
            keys: KeyPolicy::None,
            exclude_from_capture: settings.exclude_from_capture,
            ..Default::default()
        })
        .release_gpu_when_hidden()
        .poll(bar::poll);
        // The acrylic opt-in is beta: Rune falls back to the measured glass
        // tint on a Windows build without DWM system backdrops, and the view
        // also checks support before thinning the body.
        if settings.taskbar_acrylic {
            configured = configured.window_backdrop(WindowBackdrop::Acrylic);
        }
        let bar_overlay = app.overlay(configured, bar_state);
        bar_overlay.show();
        if let Some(events) = bar_events {
            install_bar_apps(bar_overlay.clone(), events);
        }
    }

    // The separate settings window is created on first request - a tray click,
    // the panel's gear or the live-only `--settings` flag - so startup holds
    // no hidden window and no second GPU surface. It keeps OS chrome and focus:
    // it is not an overlay and never click-through.
    let ((_, _), (work_w, work_h)) = display.work_area();
    let scale = if display.scale > 0.0 {
        display.scale as f32
    } else {
        1.0
    };
    let (settings_w, settings_h) =
        settings_window::clamped_size(work_w as f32 / scale, work_h as f32 / scale);
    let opener = Arc::new(SettingsOpener {
        settings,
        last_tool,
        display: display_choice,
        monitors: MonitorTargets {
            primary: primary_target,
            secondary: secondary_target,
            follow: follow_target,
        },
        clipboard_count: clipboard_count.clone(),
        settings_tx,
        copy_tx: settings_copy_tx,
        overlay: overlay.clone(),
        size: (settings_w, settings_h),
        scale,
        handle: Mutex::new(None),
    });

    if open_settings {
        opener.show();
    }

    // Live-only shell integration: the tray icon, its Settings item and the
    // global show/hide shortcut. Headless runs never reach `live_window`.
    shell_integration::install(
        overlay.clone(),
        app.handle(),
        Some(Arc::clone(&opener)),
        clipboard_count,
    );
    // The panel's gear is filled by `poll` once the panel first opens.
    let _ = SETTINGS_OPENER.set(opener);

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
