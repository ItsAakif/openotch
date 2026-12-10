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
use std::time::Duration;

use openotch_platform::audio::AudioSnapshot;
use openotch_platform::notifications::NotificationSnapshot;
use openotch_platform::radios::RadioSnapshot;

use openotch_platform::instance;
use openotch_platform::{
    accent, appbar, audio, brightness, clipboard, media, notifications, radios, store, taskbar,
};
use openotch_shell::config::BarTheme;
use openotch_shell::settings_window::TaskbarWriter;
use openotch_shell::taskbar as bar;
use openotch_shell::{
    AccentSource, ClipboardCount, DisplayChoice, LastTool, LiveAppBarWriter, MonitorTargets,
    NotchState, Settings, SettingsWindowState, Shape, StartupWriter, Surface, TaskbarLayout, Theme,
    Visibility, app_spec, settings_window, view,
};
use openotch_ui::rune::{
    Align, AnyWindowSpec, App, AppHandle, Color, Display, DisplayTarget, KeyPolicy, OverlayHandle,
    OverlayInput, OverlayOptions, OverlayPlacement, OverlaySpec, RunOptions, ScreenEdge, Tx,
    WindowBackdrop, WindowHandle, WindowOptions, WindowSpec, WindowsWindowOptions, is_headless,
    open_window, run_windows_with,
};
use openotch_ui::{srgb8, tokens};

/// Start the live app as the floating Island instead of the configured shape.
const ISLAND_FLAG: &str = "--island";
/// Show the separate settings window at launch (live verification only).
const SETTINGS_FLAG: &str = "--settings";
/// Enable the floating bottom bar for this launch (live verification only).
const TASKBAR_FLAG: &str = "--taskbar";
/// The only launch flag that may ask the gated takeover path to hide the native
/// taskbar.
const TAKEOVER_FLAG: &str = "--takeover";
/// File name of the persisted shell settings in the app data directory.
const SETTINGS_FILE: &str = "settings.json";
/// Reveal the native taskbar without reading settings, taking the single
/// instance lock or creating a GPU window.
const RESTORE_TASKBAR_FLAG: &str = "--restore-taskbar";
/// Write a JSON app snapshot and exit without a window (Stage A evidence).
const APPS_DUMP_FLAG: &str = "--apps-dump";
/// Per-session named mutex that makes a second live launch exit immediately.
const SINGLE_INSTANCE: &str = "Local\\Openotch.SingleInstance";

fn main() {
    // The kill switch runs before the single-instance lock, settings, the GPU
    // and every shell integration. It never reads the bar setting.
    if std::env::args().any(|arg| arg == RESTORE_TASKBAR_FLAG) {
        match taskbar::takeover::restore() {
            Ok(()) => {}
            Err(error) => {
                eprintln!(
                    "openotch: --restore-taskbar failed: {error}. The backup is kept for a retry."
                );
                std::process::exit(1);
            }
        }
        return;
    }
    taskbar::takeover::install_panic_restore();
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
    let takeover_at_launch = std::env::args().any(|arg| arg == TAKEOVER_FLAG);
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
        live_settings(island, taskbar_at_launch, takeover_at_launch)
    };
    // A normal return or an unwinding panic runs the verified restore. A hard
    // abort bypasses this; `--restore-taskbar` is the safety net.
    let _takeover_guard = taskbar::takeover::ExitGuard::install();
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
                takeover_at_launch,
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
fn live_settings(island: bool, taskbar_at_launch: bool, takeover_at_launch: bool) -> Settings {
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
        settings.taskbar_mode = openotch_shell::config::BarMode::Augment;
    }
    if takeover_at_launch {
        // The explicit flag is the only launch path that may hide the native
        // taskbar, and it carries the acknowledgement with it.
        settings.taskbar_mode = openotch_shell::config::BarMode::Takeover;
        settings.takeover_ack = true;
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
                let result: Result<(), String> = match action {
                    bar::ShellAction::Start => {
                        taskbar::open_start_menu().map_err(|error| error.to_string())
                    }
                    bar::ShellAction::Search => {
                        taskbar::open_search().map_err(|error| error.to_string())
                    }
                    bar::ShellAction::SearchText(text) => {
                        taskbar::open_search_with_text(&text).map_err(|error| error.to_string())
                    }
                    bar::ShellAction::TaskManager => Command::new("taskmgr.exe")
                        .spawn()
                        .map(|_| ())
                        .map_err(|error| error.to_string()),
                    bar::ShellAction::TaskbarSettings => Command::new("explorer.exe")
                        .arg("ms-settings:taskbar")
                        .spawn()
                        .map(|_| ())
                        .map_err(|error| error.to_string()),
                    bar::ShellAction::QuickSettings => {
                        taskbar::open_quick_settings().map_err(|error| error.to_string())
                    }
                    bar::ShellAction::NotificationCenter => {
                        taskbar::open_notification_center().map_err(|error| error.to_string())
                    }
                    bar::ShellAction::HiddenIcons => {
                        taskbar::show_hidden_icons().map_err(|error| error.to_string())
                    }
                    bar::ShellAction::ShowDesktop => {
                        taskbar::show_desktop().map_err(|error| error.to_string())
                    }
                };
                if let Err(error) = result {
                    eprintln!("openotch: could not open the native shell surface: {error}");
                }
            }
        });
    if let Err(error) = spawned {
        eprintln!("openotch: bar shell thread unavailable: {error}");
    }
}

/// Run one blocking takeover step on a short worker.
///
/// The file write and the Win32 calls stay off the UI thread; the caller waits
/// at most three seconds so a hung shell cannot freeze the frame loop forever.
fn takeover_on_worker(
    name: &'static str,
    operation: fn() -> Result<(), taskbar::takeover::TakeoverError>,
) -> Result<(), taskbar::takeover::TakeoverError> {
    let (tx, rx) = mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name(String::from(name))
        .spawn(move || {
            let _ = tx.send(operation());
        });
    if spawned.is_err() {
        return Err(taskbar::takeover::TakeoverError::Timeout);
    }
    match rx.recv_timeout(Duration::from_secs(3)) {
        Ok(result) => result,
        Err(_) => Err(taskbar::takeover::TakeoverError::Timeout),
    }
}

/// Enter takeover, off the UI thread.
fn takeover_enable() -> Result<(), taskbar::takeover::TakeoverError> {
    takeover_on_worker("openotch-takeover-on", taskbar::takeover::enable)
}

/// Restore the native taskbar, off the UI thread.
fn takeover_restore() -> Result<(), taskbar::takeover::TakeoverError> {
    takeover_on_worker("openotch-takeover-off", taskbar::takeover::restore)
}

/// The three ordered ports a takeover needs.
///
/// A reservation lands before the native bar may be hidden, and a failed hide
/// must remove the reservation again. Keeping the order in one small function
/// makes it unit-testable with a fake that never touches Windows.
trait TakeoverPorts {
    /// Reserve the bottom strip.
    fn reserve(&mut self) -> Result<(), String>;
    /// Hide the native taskbar.
    fn hide(&mut self) -> Result<(), String>;
    /// Remove the reservation.
    fn release(&mut self) -> Result<(), String>;
}

/// Run the reserve -> hide sequence, rolling the reservation back on a hide
/// failure. A failed reservation never hides anything.
fn run_takeover(ports: &mut impl TakeoverPorts) -> Result<(), String> {
    ports.reserve()?;
    if let Err(error) = ports.hide() {
        let _ = ports.release();
        return Err(error);
    }
    Ok(())
}

/// Normalize a taskbar left hidden by an earlier crash before this launch.
fn restore_stale_taskbar() {
    if taskbar::takeover::has_backup()
        && let Err(error) = takeover_restore()
    {
        eprintln!(
            "openotch: a stale taskbar takeover could not be restored: {error}. Run `openotch --restore-taskbar`."
        );
    }
}

/// Forward audio snapshots to the floating bar's tray.
fn install_bar_audio(overlay: OverlayHandle<bar::BarState>, snapshots: Receiver<AudioSnapshot>) {
    let spawned = std::thread::Builder::new()
        .name(String::from("openotch-bar-audio"))
        .spawn(move || {
            for snapshot in snapshots {
                overlay.update(move |state, _| state.tray.audio = snapshot);
            }
        });
    if let Err(error) = spawned {
        eprintln!("openotch: bar audio thread unavailable: {error}");
    }
}

/// Forward radio snapshots to the floating bar's tray.
fn install_bar_radios(overlay: OverlayHandle<bar::BarState>, snapshots: Receiver<RadioSnapshot>) {
    let spawned = std::thread::Builder::new()
        .name(String::from("openotch-bar-radios"))
        .spawn(move || {
            for snapshot in snapshots {
                overlay.update(move |state, _| state.tray.radios = snapshot);
            }
        });
    if let Err(error) = spawned {
        eprintln!("openotch: bar radio thread unavailable: {error}");
    }
}

/// Forward notification snapshots to the floating bar's tray.
fn install_bar_notifications(
    overlay: OverlayHandle<bar::BarState>,
    snapshots: Receiver<NotificationSnapshot>,
) {
    let spawned = std::thread::Builder::new()
        .name(String::from("openotch-bar-notifications"))
        .spawn(move || {
            for snapshot in snapshots {
                overlay.update(move |state, _| state.tray.notifications = snapshot);
            }
        });
    if let Err(error) = spawned {
        eprintln!("openotch: bar notifications thread unavailable: {error}");
    }
}

/// The live preferences the floating bar reads when it is created or re-skinned.
#[derive(Clone, Copy, Debug)]
struct BarPrefs {
    resolved: Theme,
    layout: TaskbarLayout,
    auto_hide: bool,
    search_bar: bool,
    acrylic: bool,
    reduce_motion: bool,
    exclude_from_capture: bool,
    reserve_space: bool,
    mode: openotch_shell::config::BarMode,
    takeover_ack: bool,
}

/// Owns the optional `OpenotchBar` overlay and its bottom work-area reservation.
///
/// The overlay is created on the first enable and closed on disable, so an off
/// bar owns no surface, worker or GPU. The settings window drives this through
/// the [`TaskbarWriter`] trait, and the tray Quit path calls [`shutdown`].
struct LiveTaskbarWriter {
    app: AppHandle<NotchState>,
    display: DisplayTarget,
    follow_pointer: bool,
    monitor: appbar::Monitor,
    bar_width: f32,
    accent: Color,
    accent_source: AccentSource,
    material_secondary: [u8; 3],
    prefs: Mutex<BarPrefs>,
    /// Session permission to hide the native taskbar. Closed on a normal launch.
    gate: Mutex<taskbar::takeover::TakeoverGate>,
    overlay: Mutex<Option<OverlayHandle<bar::BarState>>>,
}

impl LiveTaskbarWriter {
    /// Capture the launch-time display and appearance for the bar.
    fn new(
        app: AppHandle<NotchState>,
        display: DisplayTarget,
        follow_pointer: bool,
        monitor: appbar::Monitor,
        bar_width: f32,
        accent: Color,
        settings: &Settings,
    ) -> Self {
        Self {
            app,
            display,
            follow_pointer,
            monitor,
            bar_width,
            accent,
            accent_source: settings.accent_source,
            material_secondary: settings.material_secondary,
            prefs: Mutex::new(BarPrefs {
                resolved: settings.resolved_bar_theme(),
                layout: settings.taskbar_layout,
                auto_hide: settings.taskbar_auto_hide,
                search_bar: settings.taskbar_search_bar,
                acrylic: settings.taskbar_acrylic,
                reduce_motion: settings.reduce_motion,
                exclude_from_capture: settings.exclude_from_capture,
                reserve_space: settings.taskbar_reserve_space,
                mode: openotch_shell::config::BarMode::Off,
                takeover_ack: settings.takeover_ack,
            }),
            // The writer starts with no surface; the launch path selects the
            // saved safe mode (Augment) or the deliberate gated Takeover.
            gate: Mutex::new(taskbar::takeover::TakeoverGate::default()),
            overlay: Mutex::new(None),
        }
    }

    fn gate(&self) -> std::sync::MutexGuard<'_, taskbar::takeover::TakeoverGate> {
        self.gate
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn prefs(&self) -> std::sync::MutexGuard<'_, BarPrefs> {
        self.prefs
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn overlay(&self) -> std::sync::MutexGuard<'_, Option<OverlayHandle<bar::BarState>>> {
        self.overlay
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn accent_for(&self, resolved: Theme) -> Color {
        match self.accent_source {
            AccentSource::Custom => srgb8(
                self.material_secondary[0],
                self.material_secondary[1],
                self.material_secondary[2],
            ),
            AccentSource::Windows if resolved == Theme::Nthing => tokens::NOTHING_ACCENT,
            AccentSource::Windows => self.accent,
        }
    }

    /// Create the overlay on first use, or show an existing one, without restart.
    ///
    /// `Off` never owns a surface. `Augment` creates and closes the overlay with
    /// no native-taskbar call, no backup and no watchdog. `Takeover` is only
    /// reached after [`Self::set_mode`] has reserved the strip and hidden the
    /// native taskbar.
    fn show(&self) {
        let prefs = *self.prefs();
        if prefs.mode == openotch_shell::config::BarMode::Off {
            return;
        }
        if prefs.mode == openotch_shell::config::BarMode::Takeover
            && (!prefs.takeover_ack || !self.gate().granted())
        {
            eprintln!("openotch: refusing takeover without the safety gate and acknowledgement");
            return;
        }
        let accent = self.accent_for(prefs.resolved);
        let bar_width = self.bar_width;
        let mut slot = self.overlay();
        if let Some(overlay) = slot.as_ref() {
            overlay.update(move |state, _| {
                state.visibility = if prefs.auto_hide {
                    bar::State::Peek
                } else {
                    bar::State::Shown
                };
                state.mode = prefs.mode;
                state.theme = prefs.resolved;
                state.layout = prefs.layout;
                state.accent = accent;
                state.flyout.close();
                state.auto_hide = prefs.auto_hide;
                state.search_bar = prefs.search_bar;
                state.acrylic = prefs.acrylic;
                state.bar_width = bar_width;
            });
            overlay.show();
            return;
        }

        let (apps_tx, apps_rx) = match taskbar::spawn() {
            Ok((tx, rx)) => (Some(tx), Some(rx)),
            Err(error) => {
                eprintln!("openotch: bar app worker unavailable: {error}");
                (None, None)
            }
        };
        let (shell_tx, shell_rx) = mpsc::channel();
        install_bar_shell(shell_rx);
        let (audio_tx, audio_rx) = match audio::AudioService::start() {
            Ok((tx, rx)) => (Some(tx), Some(rx)),
            Err(error) => {
                eprintln!("openotch: bar audio worker unavailable: {error}");
                (None, None)
            }
        };
        let (radios_tx, radios_rx) = match radios::RadioService::start() {
            Ok((tx, rx)) => (Some(tx), Some(rx)),
            Err(error) => {
                eprintln!("openotch: bar radio worker unavailable: {error}");
                (None, None)
            }
        };
        let (notifications_tx, notifications_rx) = match notifications::NotificationService::start()
        {
            Ok((tx, rx)) => (Some(tx), Some(rx)),
            Err(error) => {
                eprintln!("openotch: bar notification worker unavailable: {error}");
                (None, None)
            }
        };
        let tray = bar::BarTray {
            audio_tx,
            radios_tx,
            notifications_tx,
            ..bar::BarTray::default()
        };
        let state = bar::BarState {
            visibility: if prefs.auto_hide {
                bar::State::Peek
            } else {
                bar::State::Shown
            },
            mode: prefs.mode,
            theme: prefs.resolved,
            layout: prefs.layout,
            accent,
            auto_hide: prefs.auto_hide,
            search_bar: prefs.search_bar,
            reduce_motion: prefs.reduce_motion,
            acrylic: prefs.acrylic,
            edge_inset: match prefs.resolved {
                Theme::Ios | Theme::Nthing => tokens::BAR_THEME_BOTTOM_MARGIN,
                Theme::Material | Theme::Haze => tokens::BAR_BOTTOM_MARGIN,
            },
            bar_width,
            apps_tx,
            shell_tx: Some(shell_tx),
            tray,
            ..bar::BarState::default()
        };
        // The bar never takes keys and only its marked regions take the pointer,
        // so the desktop outside the bar stays click-through. The configured
        // overlay is built inside the queued closure because its optional
        // callbacks are not `Send`; only the plain options cross threads.
        let options = OverlayOptions {
            placement: Some(OverlayPlacement::Edge {
                edge: ScreenEdge::Bottom,
                margin: tokens::BAR_BOTTOM_MARGIN,
                align: Align::Center,
                inset: 0.0,
            }),
            display: self.display.clone(),
            follow_pointer: self.follow_pointer,
            input: OverlayInput::Regions,
            keys: KeyPolicy::None,
            exclude_from_capture: prefs.exclude_from_capture,
            ..Default::default()
        };
        let acrylic = prefs.acrylic;
        let bar_width = self.bar_width;
        let overlay = self.app.overlay(move || {
            let mut configured = OverlaySpec::new(
                "OpenotchBar",
                (bar_width, tokens::BAR_WINDOW_HEIGHT),
                bar::view,
            )
            .options(options)
            .release_gpu_when_hidden()
            .poll(bar::poll);
            // The acrylic opt-in is beta: Rune falls back to the measured glass
            // tint when DWM does not support a system backdrop.
            if acrylic {
                configured = configured.window_backdrop(WindowBackdrop::Acrylic);
            }
            (configured, state)
        });
        if let Some(events) = apps_rx {
            install_bar_apps(overlay.clone(), events);
        }
        if let Some(snapshots) = audio_rx {
            install_bar_audio(overlay.clone(), snapshots);
        }
        if let Some(snapshots) = radios_rx {
            install_bar_radios(overlay.clone(), snapshots);
        }
        if let Some(snapshots) = notifications_rx {
            install_bar_notifications(overlay.clone(), snapshots);
        }
        overlay.show();
        *slot = Some(overlay);
        drop(slot);
        if prefs.reserve_space {
            self.spawn_reservation(true, None);
        }
    }

    /// Close the overlay without touching the native taskbar.
    fn close_overlay(&self) {
        if let Some(overlay) = self.overlay().take() {
            overlay.close();
        }
    }

    /// Reserve the bottom strip and hide the native taskbar, in that order.
    ///
    /// A refused reservation leaves the native taskbar visible. A refused hide
    /// removes the reservation again, so there is never a hidden taskbar without
    /// a bar or a reservation without a bar.
    fn setup_takeover(&self) -> Result<(), String> {
        struct Ports<'a>(&'a LiveTaskbarWriter);
        impl TakeoverPorts for Ports<'_> {
            fn reserve(&mut self) -> Result<(), String> {
                self.0
                    .reserve_bottom(true)
                    .map_err(|error| format!("the bottom reservation failed: {error}"))
            }

            fn hide(&mut self) -> Result<(), String> {
                takeover_enable().map_err(|error| format!("taskbar takeover unavailable: {error}"))
            }

            fn release(&mut self) -> Result<(), String> {
                self.0
                    .reserve_bottom(false)
                    .map_err(|error| format!("could not release the bottom strip: {error}"))
            }
        }
        run_takeover(&mut Ports(self))
    }

    /// Remove the bottom strip synchronously, returning its typed result.
    fn reserve_bottom(&self, enabled: bool) -> Result<(), appbar::AppBarError> {
        let (tx, rx) = mpsc::channel();
        self.spawn_reservation(enabled, Some(tx));
        match rx.recv_timeout(Duration::from_secs(3)) {
            Ok(result) => result,
            Err(_) => Err(appbar::AppBarError::Worker),
        }
    }

    /// Ask the platform controller for a bottom strip, optionally reporting back.
    fn spawn_reservation(
        &self,
        enabled: bool,
        reply: Option<Sender<Result<(), appbar::AppBarError>>>,
    ) {
        let monitor = self.monitor;
        let worker_reply = reply.clone();
        let spawned = std::thread::Builder::new()
            .name(String::from("openotch-bar-appbar"))
            .spawn(move || {
                let result = appbar::set_reserved(
                    appbar::AppBarKey::BottomBar,
                    appbar::Edge::Bottom,
                    monitor,
                    tokens::BAR_APPBAR_THICKNESS,
                    enabled,
                );
                match worker_reply {
                    Some(reply) => {
                        // The settings window may have closed; the OS result stands.
                        let _ = reply.send(result);
                    }
                    None => {
                        if let Err(error) = result {
                            eprintln!("openotch: could not update bottom space: {error}");
                        }
                    }
                }
            });
        if let Err(error) = spawned {
            eprintln!("openotch: bottom-space worker unavailable: {error}");
            if let Some(reply) = reply {
                let _ = reply.send(Err(appbar::AppBarError::Spawn));
            }
        }
    }
}

impl TaskbarWriter for LiveTaskbarWriter {
    fn set_mode(&self, mode: openotch_shell::config::BarMode) {
        use openotch_shell::config::BarMode;
        let previous = self.prefs().mode;
        if previous == mode {
            return;
        }
        if mode == BarMode::Takeover && !self.prefs().takeover_ack {
            eprintln!("openotch: takeover needs an explicit acknowledgement; staying off");
            return;
        }
        // Leaving takeover always restores the native taskbar before the surface
        // changes. A failed restore keeps the current mode and the bar visible.
        if previous == BarMode::Takeover && mode != BarMode::Takeover {
            if taskbar::takeover::active()
                && let Err(error) = takeover_restore()
            {
                eprintln!(
                    "openotch: could not leave takeover: {error}. The floating bar stays visible; run `openotch --restore-taskbar`."
                );
                return;
            }
            let _ = self.reserve_bottom(false);
            self.gate().disable();
        }
        if mode == BarMode::Takeover {
            self.gate().enable();
            if let Err(reason) = self.setup_takeover() {
                self.gate().disable();
                eprintln!("openotch: {reason}; the native taskbar was left visible");
                return;
            }
        } else {
            self.gate().disable();
        }
        self.prefs().mode = mode;
        match mode {
            BarMode::Off => {
                self.close_overlay();
                let _ = self.reserve_bottom(false);
            }
            BarMode::Augment | BarMode::Takeover => self.show(),
        }
    }

    fn set_theme(&self, _theme: BarTheme, resolved: Theme) {
        self.prefs().resolved = resolved;
        let accent = self.accent_for(resolved);
        if let Some(overlay) = self.overlay().as_ref() {
            overlay.update(move |state, _| {
                state.theme = resolved;
                state.accent = accent;
            });
        }
    }

    fn set_auto_hide(&self, enabled: bool) {
        self.prefs().auto_hide = enabled;
        if let Some(overlay) = self.overlay().as_ref() {
            overlay.update(move |state, _| {
                state.auto_hide = enabled;
                if !enabled && state.visibility == bar::State::Peek {
                    state.visibility = bar::State::Shown;
                }
            });
        }
    }

    fn set_search_bar(&self, enabled: bool) {
        self.prefs().search_bar = enabled;
        if let Some(overlay) = self.overlay().as_ref() {
            overlay.update(move |state, _| state.search_bar = enabled);
        }
    }

    fn set_acrylic(&self, enabled: bool) {
        self.prefs().acrylic = enabled;
        if let Some(overlay) = self.overlay().as_ref() {
            overlay.update(move |state, _| {
                state.acrylic = enabled;
            });
        }
    }

    fn reserve(&self, enabled: bool, reply: Sender<Result<(), appbar::AppBarError>>) {
        self.spawn_reservation(enabled, Some(reply));
    }

    fn set_reserve_hint(&self, enabled: bool) {
        self.prefs().reserve_space = enabled;
    }

    fn shutdown(&self) {
        // Contract order on exit: restore the native taskbar, close the overlay,
        // then remove the reservation.
        if taskbar::takeover::active()
            && let Err(error) = takeover_restore()
        {
            eprintln!(
                "openotch: could not restore the native taskbar on quit: {error}. Run `openotch --restore-taskbar`."
            );
        }
        self.close_overlay();
        if let Err(error) = self.reserve_bottom(false) {
            eprintln!("openotch: could not release bottom space: {error}");
        }
        self.prefs().mode = openotch_shell::config::BarMode::Off;
        self.gate().disable();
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
    taskbar: Option<Arc<dyn TaskbarWriter>>,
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
            taskbar_mode: settings.taskbar_mode,
            taskbar_all_displays: settings.taskbar_all_displays,
            takeover_ack: settings.takeover_ack,
            taskbar_theme: settings.taskbar_theme,
            taskbar_layout: settings.taskbar_layout,
            taskbar_reserve_space: settings.taskbar_reserve_space,
            taskbar_auto_hide: settings.taskbar_auto_hide,
            taskbar_search_bar: settings.taskbar_search_bar,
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
            taskbar: self.taskbar.clone(),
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
    let scale = if display.scale > 0.0 {
        display.scale as f32
    } else {
        1.0
    };
    let width = (display.size.0 as f32 / scale).max(tokens::BAR_WIDTH);
    let state = bar::BarState {
        bar_width: width,
        edge_inset: tokens::BAR_BOTTOM_MARGIN,
        ..bar::BarState::default()
    };
    let app = App::new(bar::app_spec()).init(move || state.clone());
    WindowSpec::from_app("taskbar", app)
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
        taskbar_mode: settings.taskbar_mode,
        taskbar_all_displays: settings.taskbar_all_displays,
        takeover_ack: settings.takeover_ack,
        taskbar_theme: settings.taskbar_theme,
        taskbar_layout: settings.taskbar_layout,
        taskbar_reserve_space: settings.taskbar_reserve_space,
        taskbar_auto_hide: settings.taskbar_auto_hide,
        taskbar_search_bar: settings.taskbar_search_bar,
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
    deliberate_takeover: bool,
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

    // A saved mode is a preference, not permission: only an acknowledged
    // Takeover plus the deliberate `--takeover` flag may hide the native bar.
    // A crash can leave the bar hidden with a backup file, so reveal it first.
    let takeover_selected = matches!(
        settings.taskbar_mode,
        openotch_shell::config::BarMode::Takeover
    ) && settings.takeover_ack;
    let launch = taskbar::takeover::plan_launch(
        takeover_selected,
        deliberate_takeover,
        taskbar::takeover::has_backup(),
    );
    if launch.restore_stale {
        restore_stale_taskbar();
    }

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

    // Stage B: the optional floating bottom bar. The controller creates the
    // overlay on the first enable and closes it on disable, so an off bar owns
    // no surface, worker or GPU and enabling never needs a restart.
    let bar_monitor = appbar::Monitor {
        left: display.position.0,
        top: display.position.1,
        right: display.position.0.saturating_add(display.size.0 as i32),
        bottom: display.position.1.saturating_add(display.size.1 as i32),
        dpi: (display.scale * 96.0).round() as u32,
    };
    let bar_width = if bar_monitor.dpi >= 48 {
        (bar_monitor.right - bar_monitor.left) as f32 * 96.0 / bar_monitor.dpi as f32
    } else {
        tokens::BAR_WIDTH
    }
    .max(tokens::BAR_WIDTH);
    let taskbar = Arc::new(LiveTaskbarWriter::new(
        app.handle(),
        bar_display,
        follow_pointer,
        bar_monitor,
        bar_width,
        accent_color,
        &settings,
    ));
    // Startup: a saved Augment is the safe default and opens without touching
    // the native taskbar. Takeover only runs when the deliberate flag planned
    // it; a saved Takeover without the flag leaves the bar off.
    let startup_mode = if launch.take_over {
        openotch_shell::config::BarMode::Takeover
    } else if settings.taskbar_mode == openotch_shell::config::BarMode::Augment {
        openotch_shell::config::BarMode::Augment
    } else {
        openotch_shell::config::BarMode::Off
    };
    if startup_mode != openotch_shell::config::BarMode::Off {
        taskbar.set_mode(startup_mode);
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
        taskbar: Some(taskbar.clone() as Arc<dyn TaskbarWriter>),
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
        Some(taskbar as Arc<dyn TaskbarWriter>),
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

#[cfg(test)]
mod takeover_order_tests {
    use super::{TakeoverPorts, run_takeover};

    struct Fake {
        calls: Vec<&'static str>,
        reserve: Result<(), String>,
        hide: Result<(), String>,
        release: Result<(), String>,
    }

    impl Default for Fake {
        fn default() -> Self {
            Self {
                calls: Vec::new(),
                reserve: Ok(()),
                hide: Ok(()),
                release: Ok(()),
            }
        }
    }

    impl TakeoverPorts for Fake {
        fn reserve(&mut self) -> Result<(), String> {
            self.calls.push("reserve");
            self.reserve.clone()
        }

        fn hide(&mut self) -> Result<(), String> {
            self.calls.push("hide");
            self.hide.clone()
        }

        fn release(&mut self) -> Result<(), String> {
            self.calls.push("release");
            self.release.clone()
        }
    }

    #[test]
    fn a_takeover_reserves_before_it_hides() {
        let mut fake = Fake::default();
        assert_eq!(run_takeover(&mut fake), Ok(()));
        assert_eq!(fake.calls, vec!["reserve", "hide"]);
    }

    #[test]
    fn a_failed_reservation_never_hides_and_keeps_the_native_taskbar() {
        let mut fake = Fake {
            reserve: Err(String::from("refused")),
            ..Fake::default()
        };
        assert_eq!(run_takeover(&mut fake), Err(String::from("refused")));
        assert_eq!(fake.calls, vec!["reserve"]);
        assert!(!fake.calls.contains(&"hide"));
    }

    #[test]
    fn a_failed_hide_removes_the_reservation() {
        let mut fake = Fake {
            hide: Err(String::from("hide refused")),
            ..Fake::default()
        };
        assert_eq!(run_takeover(&mut fake), Err(String::from("hide refused")));
        assert_eq!(fake.calls, vec!["reserve", "hide", "release"]);
    }
}
