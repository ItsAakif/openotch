//! Openotch's composition root.
//!
//! Live: `App::windowless` runs a bounded top-center, region-input Rune overlay
//! (full display only while following the cursor) plus a 1x1 hidden host
//! window. Only the shape marked `.hit()` takes input; every other click lands
//! on the desktop.
//!
//! Headless: Rune's `--snap`/`--tree` cannot export native overlay surfaces, so
//! the same state and view render through `WindowOptions::overlay` on a
//! full-display window. That keeps all four shape/visibility scenes snapshotable
//! without changing what the live app draws.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

mod bar_set;
mod bar_workers;
mod file_index_host;
mod focus_bridge;
mod live_services;
mod preview_host;
mod search_host;
mod shell_integration;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use openotch_platform::drop_bridge::{
    ShelfDropBridge, ShelfDropEvent, start_shelf_drop_bridge, trace_note,
};
use openotch_platform::hotkey::{HotkeyRegistration, WinKeyAction, WinKeyHook, WinKeyHookService};
use openotch_platform::instance;
use openotch_platform::{accent, appbar, clipboard, store, taskbar};
use openotch_shell::config::{
    AccentSource, BarTheme, DockSize, TaskbarLayout, sanitize_taskbar_pins,
};
use openotch_shell::settings_window::{SearchSettingsApplier, TaskbarWriter};
use openotch_shell::taskbar as bar;

use bar_set::{BarPrefs, DisplayKey, LiveBarSet, PinsSink, StartPinsSink, SurfaceEntry};
use live_services::{LiveServiceChannels, LiveServices};
use openotch_shell::notch::{NotchEvent, ShelfSection};
use openotch_shell::{
    ClipboardCount, DisplayChoice, LastTool, LiveAppBarWriter, MonitorTargets, NotchState,
    PanelTab, Settings, SettingsWindowState, Shape, StartupWriter, Surface, Theme, Visibility,
    app_spec, settings_window, view,
};
use openotch_ui::rune::{
    AnyWindowSpec, App, AppHandle, Color, Display, DisplayTarget, KeyPolicy, OverlayHandle,
    OverlayInput, OverlayOptions, OverlaySpec, RunOptions, TextEdit, Tx, WindowHandle,
    WindowOptions, WindowSpec, WindowsWindowOptions, is_headless, open_window, run_windows_with,
};
use openotch_ui::settings_tokens::{
    WINDOW_HEIGHT, WINDOW_MIN_HEIGHT, WINDOW_MIN_WIDTH, WINDOW_WIDTH,
};
use openotch_ui::{srgb8, tokens};

/// Start the live app as the floating Island instead of the configured shape.
const ISLAND_FLAG: &str = "--island";
/// Show the separate settings window at launch (live verification only).
const SETTINGS_FLAG: &str = "--settings";
/// Enable the bottom bar for this launch (live verification only). It selects
/// the same replacement mode the settings window uses; there is no second bar.
const TASKBAR_FLAG: &str = "--taskbar";
/// Force the gated replacement path for this launch without reading a saved
/// acknowledgement (development verification only).
const TAKEOVER_FLAG: &str = "--takeover";
/// File name of the persisted shell settings in the app data directory.
const SETTINGS_FILE: &str = "settings.json";
/// Reveal the native taskbar without reading settings, taking the single
/// instance lock or creating a GPU window.
const RESTORE_TASKBAR_FLAG: &str = "--restore-taskbar";
/// Write a JSON app snapshot and exit without a window (Stage A evidence).
const APPS_DUMP_FLAG: &str = "--apps-dump";
/// Elevated memory-clean helper: trims memory, prints one line and exits.
const CLEAN_RAM_FLAG: &str = "--clean-ram";
/// Per-session named mutex that makes a second live launch exit immediately.
const SINGLE_INSTANCE: &str = "Local\\Openotch.SingleInstance";
/// Live display choice and display list shared with the settings window.
type NotchLive = Arc<Mutex<(DisplayChoice, Vec<Display>)>>;

fn main() {
    // The watchdog is a separate, detached, windowless run of this binary. It
    // touches no settings, GPU, single-instance lock or UI; it only watches the
    // parent and restores the native taskbar.
    if let Some(parent) = argument_value(taskbar::guard::GUARD_FLAG) {
        let parent_pid = match parent.parse::<u32>() {
            Ok(pid) => pid,
            Err(error) => {
                eprintln!("openotch: --taskbar-guard needs a process id: {error}");
                std::process::exit(2);
            }
        };
        if let Err(error) = taskbar::guard::run(parent_pid) {
            eprintln!("openotch: taskbar guard stopped: {error}");
            std::process::exit(1);
        }
        return;
    }
    // The elevated memory-clean helper is a separate, windowless run of this
    // binary. It touches no settings, instance lock, GPU, tray or window.
    if std::env::args().any(|arg| arg == CLEAN_RAM_FLAG) {
        std::process::exit(openotch_platform::memory::run_clean_ram_helper());
    }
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
    // HyperSearch overlay scenes render the full-display transparent canvas.
    let hypersearch_scene = if headless {
        argument_value("--scene").filter(|name| name.starts_with("hypersearch-"))
    } else {
        None
    };
    // Live runs claim the single-instance mutex before any window, tray or
    // worker exists. Headless exports skip it so two renders can run at once.
    // Holding the guard for the rest of `main` keeps the name for this process.
    // An access-denied mutex failure is treated like an existing instance: a
    // launch at another integrity level cannot open the first instance's mutex
    // and must not start a duplicate full UI.
    let _instance_guard = if headless {
        None
    } else {
        match instance::acquire_decision(instance::acquire(SINGLE_INSTANCE)) {
            instance::AcquireDecision::Run(guard) => Some(guard),
            instance::AcquireDecision::Exit => {
                // Another instance owns the tray and overlay; this one exits
                // before creating windows or workers.
                std::process::exit(0);
            }
            instance::AcquireDecision::ContinueDegraded(error) => {
                // An unexpected mutex failure must not stop the app from
                // starting; log the degradation and continue without the guard.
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
            } else if hypersearch_scene.is_some() {
                vec![search_host::headless_hypersearch_window(display)]
            } else if let Some(scene) = bar_scene.as_deref() {
                vec![headless_bar_window(
                    display,
                    bar::scenes::scene_class(scene),
                )]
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
            let all_displays = displays.to_vec();
            vec![live_window(
                display,
                &all_displays,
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
    if taskbar_at_launch || takeover_at_launch {
        // Both live flags select the replacement mode. `--taskbar` mirrors what
        // the settings switch does, while `--takeover` remains the deliberate
        // development override; neither adds a second bar beside the native one.
        settings.taskbar_mode = openotch_shell::config::BarMode::Takeover;
        settings.takeover_ack = true;
    }
    settings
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

/// Owns the optional per-display `OpenotchBar` surfaces and their bottom
/// work-area reservation.
///
/// The overlay is created on the first enable and closed on disable, so an off
/// bar owns no surface, worker or GPU. The settings window drives this through
/// the [`TaskbarWriter`] trait, and the tray Quit path calls [`shutdown`].
struct LiveTaskbarWriter {
    /// The displays reported at launch, replaced by every `on_displays` event.
    displays: Mutex<Vec<Display>>,
    monitor: appbar::Monitor,
    prefs: Arc<Mutex<BarPrefs>>,
    /// Persists preview settings through the single writer queue.
    settings_writer: SettingsWriter,
    /// Session permission to hide the native taskbar. Closed on a normal launch.
    gate: Mutex<taskbar::takeover::TakeoverGate>,
    bars: Mutex<LiveBarSet>,
    /// The Win-key capture hook and its display status, active only while the
    /// acknowledged takeover runs with capture enabled.
    win_key: Mutex<WinKeyState>,
}

/// Worker-side state for the Win-key hook lifecycle.
struct WinKeyState {
    hook: Option<WinKeyHook>,
    status: HotkeyRegistration,
    /// Whether a hook install was already attempted for this activation, so a
    /// failure logs once instead of on every mode sync.
    attempted: bool,
}

impl LiveTaskbarWriter {
    /// Capture the launch-time displays and appearance for the bar.
    // The composition root passes the resolved launch spec in one call.
    #[allow(clippy::too_many_arguments)]
    fn new(
        app: AppHandle<NotchState>,
        displays: Vec<Display>,
        preferred: Option<DisplayKey>,
        follow_pointer: bool,
        monitor: appbar::Monitor,
        accent: Color,
        settings: &Settings,
        settings_writer: SettingsWriter,
        clipboard_tx: Option<Sender<clipboard::ClipboardWrite>>,
        live_services: Option<LiveServiceChannels>,
    ) -> Self {
        let prefs = Arc::new(Mutex::new(BarPrefs {
            resolved: settings.resolved_bar_theme(),
            layout: settings.taskbar_layout,
            dock_size: settings.taskbar_dock_size,
            tray: settings.taskbar_tray,
            islands: settings.taskbar_islands,
            auto_hide: settings.taskbar_auto_hide,
            search_affordance: settings.taskbar_search_affordance,
            search_engine: settings.search.bar_search_engine,
            acrylic: settings.taskbar_acrylic,
            reduce_motion: settings.reduce_motion,
            exclude_from_capture: settings.exclude_from_capture,
            mode: openotch_shell::config::BarMode::Off,
            takeover_ack: settings.takeover_ack,
            all_displays: settings.taskbar_all_displays,
            accent,
            accent_source: settings.accent_source,
            material_secondary: settings.material_secondary,
            material_dynamic: settings.material_dynamic,
            capture_windows_key: settings.capture_windows_key,
            preview_enabled: settings.preview_enabled,
            preview_size_percent: settings.preview_size_percent,
            preview_middle_click_close: settings.preview_middle_click_close,
            fullscreen: false,
        }));
        let preview_writer = settings_writer.clone();
        let start_writer = settings_writer.clone();
        let pins_sink: PinsSink = Arc::new(move |pins: &[String]| settings_writer.set_pins(pins));
        let start_pins_sink: StartPinsSink =
            Arc::new(move |pins: &[String]| start_writer.set_start_pins(pins));
        let mut bars = LiveBarSet::live(
            app,
            settings.taskbar_pins.clone(),
            settings.start_pins.clone(),
            Some(pins_sink),
            Some(start_pins_sink),
            clipboard_tx,
            live_services,
        );
        bars.set_preferred(preferred);
        bars.set_follow_pointer(follow_pointer);
        bars.set_all_displays(settings.taskbar_all_displays, &displays, *lock(&prefs));
        Self {
            displays: Mutex::new(displays),
            monitor,
            prefs,
            settings_writer: preview_writer,
            // The writer starts with no surface; the launch path selects the
            // acknowledged replacement mode or leaves the bar off.
            gate: Mutex::new(taskbar::takeover::TakeoverGate::default()),
            bars: Mutex::new(bars),
            win_key: Mutex::new(WinKeyState {
                hook: None,
                status: HotkeyRegistration::Disabled,
                attempted: false,
            }),
        }
    }

    /// Start or stop the Win-key hook so it runs only while the acknowledged
    /// takeover is active and capture is enabled.
    ///
    /// Idempotent: a failed install logs once per activation and leaves the
    /// status honest without crashing the frame loop.
    fn sync_win_key_hook(&self) {
        let prefs = *self.prefs();
        let want = prefs.mode == openotch_shell::config::BarMode::Takeover
            && prefs.takeover_ack
            && prefs.capture_windows_key
            && self.gate().granted();
        if !want {
            let mut state = lock(&self.win_key);
            if let Some(hook) = state.hook.take() {
                hook.stop();
            }
            state.status = HotkeyRegistration::Disabled;
            state.attempted = false;
            return;
        }
        let surfaces = self.search_surfaces();
        let mut state = lock(&self.win_key);
        if state.hook.is_some() || state.attempted {
            return;
        }
        state.attempted = true;
        let result = WinKeyHookService::start(move |action: WinKeyAction| {
            // The hook thread only queues UI updates; locking the surface list
            // is brief and the overlay update never blocks on the UI thread.
            let entries = lock(&surfaces);
            for entry in entries.iter() {
                entry.update_state(Box::new(move |state| match action {
                    WinKeyAction::WindowsKey => {
                        let _ = state.open_windows_key_entry();
                    }
                    WinKeyAction::SystemSearch => {
                        let _ = state.open_system_search_entry();
                    }
                }));
            }
        });
        match result {
            Ok(hook) => {
                state.hook = Some(hook);
                state.status = HotkeyRegistration::Registered;
            }
            Err(error) => {
                eprintln!("openotch: Win-key capture unavailable: {error}");
                state.status = HotkeyRegistration::from_result(Err(error));
            }
        }
    }

    /// Stop the Win-key hook and report Disabled, e.g. on shutdown.
    fn stop_win_key_hook(&self) {
        let mut state = lock(&self.win_key);
        if let Some(hook) = state.hook.take() {
            hook.stop();
        }
        state.status = HotkeyRegistration::Disabled;
        state.attempted = false;
    }

    fn search_surfaces(&self) -> Arc<Mutex<Vec<SurfaceEntry>>> {
        self.bars().surfaces_handle()
    }

    fn search_pins(&self) -> Arc<Mutex<Vec<String>>> {
        self.bars().pins_handle()
    }

    fn search_pin_sender(&self) -> Sender<Vec<String>> {
        self.bars().pin_sender()
    }

    fn search_start_pins(&self) -> Arc<Mutex<Vec<String>>> {
        self.bars().start_pins_handle()
    }

    fn search_start_pin_sender(&self) -> Sender<Vec<String>> {
        self.bars().start_pin_sender()
    }

    /// Ask the running bar workers to re-enumerate apps, e.g. when the
    /// settings window shows or hides. A no-op while the bar is off.
    fn refresh_apps(&self) -> bool {
        self.bars().refresh_apps()
    }

    fn set_search_host(&self, host: search_host::SearchHost) {
        self.bars().set_search_host(host);
    }

    #[cfg_attr(
        test,
        expect(
            dead_code,
            reason = "live-only preview host installer used by live_window"
        )
    )]
    fn set_preview_host(
        &self,
        tx: Option<mpsc::SyncSender<openotch_platform::preview::PreviewCommand>>,
        overlay: Option<Arc<dyn openotch_shell::taskbar::preview::PreviewOverlayController>>,
    ) {
        self.bars().set_preview_host(tx, overlay);
    }

    fn gate(&self) -> std::sync::MutexGuard<'_, taskbar::takeover::TakeoverGate> {
        self.gate
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn prefs(&self) -> std::sync::MutexGuard<'_, BarPrefs> {
        lock(&self.prefs)
    }

    fn bars(&self) -> std::sync::MutexGuard<'_, LiveBarSet> {
        lock(&self.bars)
    }

    fn displays(&self) -> Vec<Display> {
        lock(&self.displays).clone()
    }

    /// Whether this launch may hide the native taskbar.
    ///
    /// Replacement covers every display or none: if the user limited the bar to
    /// one display on a multi-monitor machine, hiding the native taskbar would
    /// leave another display with no bar at all.
    fn takeover_refusal(&self, displays: usize) -> Option<&'static str> {
        if displays > 1 && !self.prefs().all_displays {
            Some(
                "Replacing the Windows taskbar needs one bar on every display; turn on All displays",
            )
        } else {
            None
        }
    }

    /// Create the per-display surfaces on first use, or show existing ones.
    ///
    /// `Off` never owns a surface. The dev-only `Augment` creates and closes the
    /// overlays with no native-taskbar call, no backup and no watchdog.
    /// `Takeover` is only reached after [`Self::set_mode`] has hidden the native
    /// taskbar, and a static bar has reserved its strip first.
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
        let displays = self.displays();
        if prefs.mode == openotch_shell::config::BarMode::Takeover
            && let Some(reason) = self.takeover_refusal(displays.len())
        {
            eprintln!("openotch: {reason}");
            return;
        }
        self.bars().show(&displays, prefs);
        // The reservation follows auto-hide: a peeking dock reserves nothing,
        // a static bar reserves its visible height. Takeover may already have
        // reserved before hiding the native bar; this call is idempotent.
        self.apply_reservation();
    }

    /// Close every surface without touching the native taskbar.
    fn close_overlay(&self) {
        self.bars().close();
    }

    /// Keep the display list and the surfaces in step after a hot-plug, unplug,
    /// move or primary switch. A display that would lose its bar ends a running
    /// replacement safely.
    fn on_displays(self: &Arc<Self>, displays: &[Display]) {
        *lock(&self.displays) = displays.to_vec();
        let mut prefs = *self.prefs();
        if prefs.mode == openotch_shell::config::BarMode::Off {
            return;
        }
        if prefs.mode == openotch_shell::config::BarMode::Takeover
            && self.takeover_refusal(displays.len()).is_some()
        {
            eprintln!(
                "openotch: a display is no longer covered by a bar; restoring the native taskbar"
            );
            self.gate().disable();
            prefs.mode = openotch_shell::config::BarMode::Off;
            self.prefs().mode = prefs.mode;
            self.bars().update_all(move |state| state.mode = prefs.mode);
            self.bars().close();
            self.sync_win_key_hook();
            // The verified restore is a Win32 call; keep it off the UI thread.
            let writer = Arc::clone(self);
            let spawned = std::thread::Builder::new()
                .name(String::from("openotch-takeover-display"))
                .spawn(move || {
                    if taskbar::takeover::active()
                        && let Err(error) = takeover_restore()
                    {
                        eprintln!(
                            "openotch: could not restore the native taskbar after a display change: {error}. Run `openotch --restore-taskbar`."
                        );
                    }
                    writer.spawn_reservation(false, writer.reservation_thickness(), None);
                });
            if let Err(error) = spawned {
                eprintln!("openotch: takeover display worker unavailable: {error}");
            }
            return;
        }
        self.bars().sync(displays, prefs);
    }

    /// Reserve the bottom strip when the bar is static, then hide the native
    /// taskbar, in that order.
    ///
    /// An auto-hidden dock owns no strip, so it hides the native bar without a
    /// reservation. A refused reservation leaves the native taskbar visible. A
    /// refused hide removes the reservation again, so there is never a hidden
    /// taskbar without a bar or a reservation without a bar.
    fn setup_takeover(&self) -> Result<(), String> {
        struct Ports<'a>(&'a LiveTaskbarWriter);
        impl TakeoverPorts for Ports<'_> {
            fn reserve(&mut self) -> Result<(), String> {
                // An auto-hidden dock peeks below the edge and owns no strip.
                // Only a static bar reserves before the native bar is hidden.
                if self.0.prefs().auto_hide {
                    return Ok(());
                }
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

    /// The visible height the current bar reserves from the work area.
    ///
    /// Derived from the theme tokens: Nothing 54 (46 + 8), legacy Material 44,
    /// iOS and Haze islands 56 (48 + 8) and Material islands 60 (52 + 8).
    fn reservation_thickness(&self) -> f32 {
        reservation_height(&self.prefs())
    }

    /// Whether the current bar needs a bottom strip: active and static.
    fn should_reserve(&self) -> bool {
        let prefs = *self.prefs();
        bar::reserves_space(prefs.mode, prefs.auto_hide)
    }

    /// Apply the current reservation policy without waiting for the worker.
    fn apply_reservation(&self) {
        let enabled = self.should_reserve();
        self.spawn_reservation(enabled, self.reservation_thickness(), None);
    }

    /// Re-reserve after a theme or dock-size change moved the visible height.
    fn reconfigure_reservation(&self) {
        let thickness = self.reservation_thickness();
        if !self.should_reserve() {
            self.spawn_reservation(false, thickness, None);
            return;
        }
        // `ABM_SETPOS` only runs once per thread, so a new height needs a
        // release and a fresh reservation inside one worker.
        let monitor = self.monitor;
        let spawned = std::thread::Builder::new()
            .name(String::from("openotch-bar-appbar"))
            .spawn(move || {
                let key = appbar::AppBarKey::BottomBar;
                let edge = appbar::Edge::Bottom;
                let _ = appbar::set_reserved(key, edge, monitor, thickness, false);
                if let Err(error) = appbar::set_reserved(key, edge, monitor, thickness, true) {
                    eprintln!("openotch: could not update bottom space: {error}");
                }
                reassert_takeover_hidden();
            });
        if let Err(error) = spawned {
            eprintln!("openotch: bottom-space worker unavailable: {error}");
        }
    }

    /// Remove the bottom strip synchronously, returning its typed result.
    fn reserve_bottom(&self, enabled: bool) -> Result<(), appbar::AppBarError> {
        let (tx, rx) = mpsc::channel();
        self.spawn_reservation(enabled, self.reservation_thickness(), Some(tx));
        match rx.recv_timeout(Duration::from_secs(3)) {
            Ok(result) => result,
            Err(_) => Err(appbar::AppBarError::Worker),
        }
    }

    /// Ask the platform controller for a bottom strip, optionally reporting back.
    fn spawn_reservation(
        &self,
        enabled: bool,
        thickness: f32,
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
                    thickness,
                    enabled,
                );
                reassert_takeover_hidden();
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

impl LiveTaskbarWriter {
    /// Persist the three preview settings through the single writer queue.
    fn persist_preview(&self) {
        let prefs = *self.prefs();
        let settings = bar::preview::PreviewSettings {
            enabled: prefs.preview_enabled,
            size_percent: prefs.preview_size_percent,
            middle_click_close: prefs.preview_middle_click_close,
        };
        self.settings_writer.set_preview(settings);
        let surfaces = self.bars().surfaces_handle();
        crate::bar_workers::apply_preview_settings(&surfaces, settings);
    }
}

impl TaskbarWriter for LiveTaskbarWriter {
    fn set_mode(&self, mode: openotch_shell::config::BarMode) -> Result<(), String> {
        use openotch_shell::config::BarMode;
        let previous = self.prefs().mode;
        if previous == mode {
            return Ok(());
        }
        if mode == BarMode::Takeover {
            let prefs = *self.prefs();
            if !prefs.takeover_ack {
                return Err(String::from(
                    "Takeover needs an acknowledgement; the native taskbar stays visible",
                ));
            }
            let displays = self.displays();
            if let Some(reason) = self.takeover_refusal(displays.len()) {
                return Err(String::from(reason));
            }
        }
        // Leaving takeover always restores the native taskbar before the surface
        // changes. A failed restore keeps the current mode and the bar visible.
        if previous == BarMode::Takeover && mode != BarMode::Takeover {
            if taskbar::takeover::active()
                && let Err(error) = takeover_restore()
            {
                return Err(format!(
                    "could not leave takeover: {error}. The Openotch bar stays visible; run `openotch --restore-taskbar`."
                ));
            }
            let _ = self.reserve_bottom(false);
            self.gate().disable();
        }
        if mode == BarMode::Takeover {
            self.gate().enable();
            if let Err(reason) = self.setup_takeover() {
                self.gate().disable();
                return Err(format!("{reason}; the native taskbar was left visible"));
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
            BarMode::Augment | BarMode::Takeover => {
                self.show();
                if mode == BarMode::Takeover {
                    // The takeover reserved before it hid the native taskbar, so
                    // the proposed rect still included that bar. Re-apply now
                    // that it is hidden so a static dock reserves exactly its
                    // visible height instead of a stacked strip.
                    self.reconfigure_reservation();
                }
            }
        }
        self.sync_win_key_hook();
        Ok(())
    }

    fn set_theme(&self, _theme: BarTheme, resolved: Theme) {
        let prefs = {
            let mut prefs = self.prefs();
            prefs.resolved = resolved;
            *prefs
        };
        // HyperSearch follows the resolved bar theme even while the bar is off.
        self.bars()
            .set_search_appearance(resolved, bar_set::accent_for(&prefs));
        if prefs.mode == openotch_shell::config::BarMode::Off {
            // No surface exists while the bar is off; the pref is applied on show.
            return;
        }
        // The dock's overlay is only as tall as its glass, while the other
        // themes keep the context-menu band. Re-place existing surfaces when the
        // resolved theme crosses that line; this is a theme change, not a
        // per-frame resize.
        let displays = self.displays();
        self.bars().sync(&displays, prefs);
        // A different shell paints a different visible height, so a static bar
        // re-reserves its strip with the new thickness.
        self.reconfigure_reservation();
    }

    fn set_auto_hide(&self, enabled: bool) {
        self.prefs().auto_hide = enabled;
        self.bars()
            .update_all(move |state| bar_set::apply_auto_hide(state, enabled));
        // On reserves nothing and releases any strip; Off keeps the bar
        // visible and reserves its visible height.
        self.apply_reservation();
    }

    fn set_search_affordance(&self, affordance: openotch_shell::config::SearchAffordance) {
        self.prefs().search_affordance = affordance;
        self.bars().set_search_affordance(affordance);
    }

    fn set_acrylic(&self, enabled: bool) {
        self.prefs().acrylic = enabled;
        self.bars().set_acrylic(enabled);
        self.bars().update_all(move |state| state.acrylic = enabled);
    }

    fn set_accent(
        &self,
        source: AccentSource,
        secondary: [u8; 3],
        dynamic: bool,
        windows: [u8; 3],
        resolved: Theme,
    ) {
        let prefs = {
            let mut prefs = self.prefs();
            prefs.accent_source = source;
            prefs.material_secondary = secondary;
            prefs.material_dynamic = dynamic;
            prefs.accent = srgb8(windows[0], windows[1], windows[2]);
            prefs.resolved = resolved;
            *prefs
        };
        let accent = bar_set::accent_for(&prefs);
        // Keep HyperSearch's open and future overlays on the resolved appearance.
        self.bars().set_search_appearance(resolved, accent);
        let material_dynamic = prefs.material_dynamic;
        self.bars().update_all(move |state| {
            state.theme = resolved;
            state.accent = accent;
            state.material_dynamic = material_dynamic;
        });
    }

    fn set_capture_windows_key(&self, enabled: bool) {
        self.prefs().capture_windows_key = enabled;
        self.sync_win_key_hook();
    }

    fn win_key_status(&self) -> HotkeyRegistration {
        lock(&self.win_key).status.clone()
    }

    fn set_preview_enabled(&self, enabled: bool) {
        self.prefs().preview_enabled = enabled;
        self.persist_preview();
    }

    fn set_preview_size_percent(&self, percent: u8) {
        let percent = openotch_shell::config::clamp_preview_size_percent(percent);
        self.prefs().preview_size_percent = percent;
        self.persist_preview();
    }

    fn set_preview_middle_click(&self, enabled: bool) {
        self.prefs().preview_middle_click_close = enabled;
        self.persist_preview();
    }

    fn set_fullscreen(&self, fullscreen: bool) {
        let prefs = {
            let mut prefs = self.prefs();
            prefs.fullscreen = fullscreen;
            *prefs
        };
        let displays = self.displays();
        self.bars().set_fullscreen(fullscreen, &displays, prefs);
    }

    fn set_layout(&self, layout: TaskbarLayout) {
        self.prefs().layout = layout;
        self.bars().update_all(move |state| {
            state.layout = layout;
            dismiss_preview_geometry(state);
        });
    }

    fn set_dock_size(&self, size: DockSize) {
        self.prefs().dock_size = size;
        self.bars().update_all(move |state| {
            state.dock_size = size;
            dismiss_preview_geometry(state);
        });
        // The iOS resting floor grows or shrinks with the tile size.
        self.reconfigure_reservation();
    }

    fn set_islands(&self, enabled: bool) {
        let prefs = {
            let mut prefs = self.prefs();
            prefs.islands = enabled;
            *prefs
        };
        if prefs.mode == openotch_shell::config::BarMode::Off {
            // No surface exists while the bar is off; the pref applies on show.
            return;
        }
        let displays = self.displays();
        // The island overlay is taller than the single pill; syncing re-places
        // every existing surface and creates any that a display just gained.
        self.bars().sync(&displays, prefs);
        let haze = prefs.resolved == Theme::Haze;
        self.bars().update_all(move |state| {
            // Haze always uses the islands and the 8 pt plate margin.
            state.islands = enabled || haze;
            state.edge_inset = if enabled || haze {
                tokens::BAR_ISLAND_MARGIN
            } else {
                0.0
            };
            dismiss_preview_geometry(state);
        });
        self.reconfigure_reservation();
    }

    fn set_tray(&self, enabled: bool) {
        self.prefs().tray = enabled;
        self.bars().update_all(move |state| {
            state.taskbar_tray = enabled;
            dismiss_preview_geometry(state);
        });
        // The tray capsule shares the island/Nothing height, so the visible
        // reservation thickness is unchanged; the state update re-runs the
        // view layout without leaving an empty gap.
    }

    fn set_all_displays(&self, enabled: bool) {
        let prefs = {
            let mut prefs = self.prefs();
            prefs.all_displays = enabled;
            *prefs
        };
        let displays = self.displays();
        self.bars().set_all_displays(enabled, &displays, prefs);
    }

    fn set_takeover_ack(&self, ack: bool) {
        self.prefs().takeover_ack = ack;
    }

    fn set_taskbar_pins(&self, pins: &[String]) {
        if !self.bars().set_pins(pins) {
            eprintln!("openotch: could not save pinned apps: the pin worker has stopped");
        }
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
        self.stop_win_key_hook();
        shutdown_shelf_drop_bridge();
        self.close_overlay();
        self.bars().shutdown_preview();
        if let Err(error) = self.reserve_bottom(false) {
            eprintln!("openotch: could not release bottom space: {error}");
        }
        self.prefs().mode = openotch_shell::config::BarMode::Off;
        self.gate().disable();
    }
}

/// Re-assert the takeover ghost after a work-area change.
///
/// Runs on the reservation workers, never the UI thread. Releasing and
/// re-adding the bottom AppBar lets the shell re-apply the native taskbar's
/// window styles, which can bring it back under the Openotch bar.
fn reassert_takeover_hidden() {
    if !taskbar::takeover::active() {
        return;
    }
    if let Err(error) = taskbar::takeover::reassert() {
        eprintln!(
            "openotch: could not re-hide the native taskbar after a work-area change: {error}"
        );
    }
}

/// The visible height a bar reserves for its theme, islands flag and dock size.
///
/// Haze always draws the three islands, so it reserves the island strip even
/// when the stored islands flag is off. iOS, Haze and Nothing scale that height
/// with the dock size, and Material scales it while its islands are on.
fn reservation_height(prefs: &BarPrefs) -> f32 {
    if (prefs.islands && prefs.resolved.uses_islands()) || prefs.resolved == Theme::Haze {
        bar::islands_rest_height(prefs.resolved, prefs.dock_size)
    } else {
        bar::resting_height(prefs.resolved, prefs.dock_size)
    }
}

/// Hide any visible preview when the bar geometry it anchored to changed.
fn dismiss_preview_geometry(state: &mut openotch_shell::taskbar::BarState) {
    if !matches!(
        state.preview_state,
        bar::preview::PreviewState::Hidden { .. }
    ) {
        let _ = bar::preview::apply_preview_event(
            state,
            bar::preview::PreviewEvent::Dismiss(bar::preview::PreviewDismiss::DisplayChanged),
            0,
        );
    }
}

/// Lock one mutex without panicking on poisoning.
fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// One write for the single settings writer thread.
#[derive(Debug)]
enum SettingsWrite {
    /// Persist a full settings snapshot; the writer forces the latest dock
    /// pins, latest Start pins and preserved preview fields.
    Save(Box<Settings>),
    /// Replace the persisted dock pin list and save the full latest settings.
    Pins(Vec<String>),
    /// Replace the persisted Start pin list and save the full latest settings.
    StartPins(Vec<String>),
    /// Apply changed preview settings while preserving pins and other fields.
    Preview(openotch_shell::taskbar::preview::PreviewSettings),
}

/// Pure merge state for the settings writer, testable without disk I/O.
#[derive(Debug)]
struct SettingsWriterCore {
    latest: Settings,
    /// Latest Start pins, forced on saves and updated by StartPins writes.
    start_pins: Vec<String>,
    /// Latest preview settings, preserved until the R12 preview rows land.
    preview_enabled: bool,
    preview_size_percent: u8,
    preview_middle_click_close: bool,
}

impl SettingsWriterCore {
    /// Start from the loaded settings with sanitized pin lists and clamped
    /// preview values.
    fn new(initial: Settings) -> Self {
        let mut latest = initial;
        latest.taskbar_pins = sanitize_taskbar_pins(&latest.taskbar_pins);
        latest.start_pins = sanitize_taskbar_pins(&latest.start_pins);
        latest.preview_size_percent =
            openotch_shell::config::clamp_preview_size_percent(latest.preview_size_percent);
        let start_pins = latest.start_pins.clone();
        let preview_enabled = latest.preview_enabled;
        let preview_size_percent = latest.preview_size_percent;
        let preview_middle_click_close = latest.preview_middle_click_close;
        Self {
            latest,
            start_pins,
            preview_enabled,
            preview_size_percent,
            preview_middle_click_close,
        }
    }

    /// Apply one write and return the full settings snapshot to persist.
    ///
    /// A stale settings-window save can never clobber pins or the preserved
    /// preview fields: [`Save`] always takes the writer's latest values for
    /// them. [`Pins`] and [`StartPins`] sanitize their own list and save the
    /// whole latest settings snapshot atomically without touching the other
    /// pin list.
    ///
    /// [`Save`]: SettingsWrite::Save
    /// [`Pins`]: SettingsWrite::Pins
    /// [`StartPins`]: SettingsWrite::StartPins
    fn apply(&mut self, write: SettingsWrite) -> Settings {
        match write {
            SettingsWrite::Save(settings) => {
                let mut settings = *settings;
                settings.taskbar_pins = self.latest.taskbar_pins.clone();
                settings.start_pins = self.start_pins.clone();
                settings.preview_enabled = self.preview_enabled;
                settings.preview_size_percent = self.preview_size_percent;
                settings.preview_middle_click_close = self.preview_middle_click_close;
                self.latest = settings.clone();
                settings
            }
            SettingsWrite::Pins(pins) => {
                self.latest.taskbar_pins = sanitize_taskbar_pins(&pins);
                self.latest.clone()
            }
            SettingsWrite::StartPins(pins) => {
                self.start_pins = sanitize_taskbar_pins(&pins);
                self.latest.start_pins = self.start_pins.clone();
                self.latest.clone()
            }
            SettingsWrite::Preview(preview) => {
                let preview = preview.normalized();
                self.preview_enabled = preview.enabled;
                self.preview_size_percent = preview.size_percent;
                self.preview_middle_click_close = preview.middle_click_close;
                self.latest.preview_enabled = preview.enabled;
                self.latest.preview_size_percent = preview.size_percent;
                self.latest.preview_middle_click_close = preview.middle_click_close;
                self.latest.clone()
            }
        }
    }
}

/// The settings writer handle shared by the settings window and the bar pins.
///
/// The existing [`Sender<Settings>`] channel is preserved for every caller; a
/// small proxy forwards each snapshot into the bounded writer queue so one
/// thread owns [`SettingsWriterCore::latest`] and every store save.
#[derive(Clone)]
pub(crate) struct SettingsWriter {
    settings_tx: Sender<Settings>,
    pins_tx: SyncSender<SettingsWrite>,
}

impl SettingsWriter {
    /// The legacy settings channel used by the window and the notch.
    fn settings_tx(&self) -> Sender<Settings> {
        self.settings_tx.clone()
    }

    /// Replace the persisted pin list through the single writer thread.
    ///
    /// A briefly full queue waits on this background caller; a stopped writer
    /// is reported on stderr and the in-memory bar pins still stand.
    pub(crate) fn set_pins(&self, pins: &[String]) {
        // Called from the background pins worker, never the UI thread, so a
        // briefly full writer queue can wait; only a stopped writer fails.
        if let Err(error) = self.pins_tx.send(SettingsWrite::Pins(pins.to_vec())) {
            eprintln!("openotch: could not save pinned apps: {error}");
        }
    }

    /// Replace the persisted Start pin list through the single writer thread.
    ///
    /// A briefly full queue waits on this background caller; a stopped writer
    /// is reported on stderr and the in-memory Start pins still stand.
    pub(crate) fn set_start_pins(&self, pins: &[String]) {
        // Called from the background Start-pins worker, never the UI thread.
        if let Err(error) = self.pins_tx.send(SettingsWrite::StartPins(pins.to_vec())) {
            eprintln!("openotch: could not save Start pins: {error}");
        }
    }

    /// Apply changed preview settings on the single writer thread.
    pub(crate) fn set_preview(&self, preview: openotch_shell::taskbar::preview::PreviewSettings) {
        if let Err(error) = self.pins_tx.send(SettingsWrite::Preview(preview)) {
            eprintln!("openotch: could not save preview settings: {error}");
        }
    }
}

/// Receive shape changes and pin updates on one background writer thread.
///
/// The unbounded settings channel is non-blocking for the UI. A failed save is
/// reported on stderr only; it never interrupts the frame loop. Every applied
/// settings snapshot also refreshes the shared `extras.quick_commands` gate so
/// HyperSearch sees the toggle without a restart.
fn spawn_settings_writer(initial: Settings, quick_commands: Arc<AtomicBool>) -> SettingsWriter {
    let (command_tx, command_rx) = mpsc::sync_channel::<SettingsWrite>(8);
    let (settings_tx, settings_rx) = mpsc::channel::<Settings>();
    let proxy_tx = command_tx.clone();
    let proxy = std::thread::Builder::new()
        .name(String::from("openotch-settings-proxy"))
        .spawn(move || {
            for settings in settings_rx {
                if proxy_tx
                    .send(SettingsWrite::Save(Box::new(settings)))
                    .is_err()
                {
                    break;
                }
            }
        });
    if let Err(error) = proxy {
        eprintln!("openotch: settings proxy thread unavailable: {error}");
    }
    let spawned = std::thread::Builder::new()
        .name(String::from("openotch-settings-write"))
        .spawn(move || {
            let mut core = SettingsWriterCore::new(initial);
            for write in command_rx {
                let settings = core.apply(write);
                quick_commands.store(settings.extras.quick_commands, Ordering::Release);
                if let Err(error) = store::save(SETTINGS_FILE, &settings) {
                    eprintln!("openotch: could not save settings: {error}");
                }
            }
        });
    if let Err(error) = spawned {
        eprintln!("openotch: settings writer thread unavailable: {error}");
    }
    SettingsWriter {
        settings_tx,
        pins_tx: command_tx,
    }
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

/// Settings-window visibility hook used to refresh the running-app rosters.
static SETTINGS_VISIBILITY_HOOK: OnceLock<Arc<dyn Fn(bool) + Send + Sync>> = OnceLock::new();
/// Set when the settings window is asked to show; the first drawn frame clears
/// it and refreshes the rosters only once the native window is visible.
static SETTINGS_SHOW_REFRESH_PENDING: AtomicBool = AtomicBool::new(false);

/// Notify the app-side settings visibility hook; a no-op in headless runs.
fn after_settings_visibility_change(visible: bool) {
    if let Some(hook) = SETTINGS_VISIBILITY_HOOK.get() {
        hook(visible);
    }
}

/// Settings window visibility callback: keeps the shell's own state machine
/// and refreshes the app rosters whenever the window shows or hides.
fn live_settings_visibility(state: &mut SettingsWindowState, visible: bool, tx: &mut Tx) {
    settings_window::on_visibility(state, visible, tx);
    after_settings_visibility_change(visible);
}

/// The live shelf OLE drop bridge; created eagerly at live launch with
/// `accepting=false` and no thread or OLE call, so the first overlay poll
/// registers the whole notch as the Shelf drop field on the UI thread.
static SHELF_DROP_BRIDGE: OnceLock<Arc<ShelfDropBridge>> = OnceLock::new();
/// Bounded drop events drained on the notch overlay's UI poll.
static SHELF_DROP_RX: OnceLock<Mutex<Option<Receiver<ShelfDropEvent>>>> = OnceLock::new();
/// Waker installed by `live_window` for the drop bridge created at launch.
static SHELF_DROP_WAKER: OnceLock<Arc<dyn Fn() + Send + Sync>> = OnceLock::new();
/// Waker installed by `live_window` for the memory worker; each event wakes the
/// overlay so its next poll drains the bounded event channel.
static MEMORY_WAKER: OnceLock<Arc<dyn Fn() + Send + Sync>> = OnceLock::new();
/// Set when a start attempt failed so an unavailable bridge is not retried
/// on every poll.
static SHELF_DROP_START_FAILED: AtomicBool = AtomicBool::new(false);
/// The overlay UI thread that owns the OLE drop target; recorded at live launch.
static SHELF_DROP_UI_THREAD: OnceLock<std::thread::ThreadId> = OnceLock::new();
/// Set when shutdown is requested off the UI thread; the next UI poll revokes
/// the OLE registration on its owning thread.
static SHELF_DROP_SHUTDOWN_PENDING: AtomicBool = AtomicBool::new(false);

/// Install the live drop-bridge waker and create the bridge eagerly.
///
/// The bridge handle and its bounded event channel are created at live launch,
/// before the overlay accepts anything. Creation spawns no thread and makes no
/// OLE call; the bridge starts non-accepting, and `sync_shelf_drop` accepts
/// and registers the overlay's OLE drop target synchronously on this UI thread
/// for the whole notch lifetime. Drop and hover events wake the overlay once
/// through its UI-thread update queue so no idle frames run. Unit tests never
/// touch OLE: `ensure_shelf_drop_bridge` returns `None` under `cfg(test)`.
fn start_shelf_drop_bridge_live(overlay: OverlayHandle<NotchState>) {
    let on_event: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        overlay.update(|_, _| {});
    });
    let _ = SHELF_DROP_WAKER.set(on_event);
    // OLE registration must run on the thread that owns the overlay HWND;
    // `live_window` runs on that thread, and poll runs on it too.
    let _ = SHELF_DROP_UI_THREAD.set(std::thread::current().id());
    // The waker is installed first so the eager start can use it; a failed
    // start is remembered in SHELF_DROP_START_FAILED and never retried.
    let _ = ensure_shelf_drop_bridge();
}

/// Fallback start check for `sync_shelf_drop` when live launch installed no
/// bridge (for example a missing waker).
///
/// The whole notch accepts drops while live, so starting depends only on the
/// bridge state, once per process: an installed or failed bridge never starts
/// again.
fn shelf_drop_should_start(installed: bool, failed: bool) -> bool {
    !installed && !failed
}

/// Create the OLE drop bridge handle, returning the installed handle.
///
/// Called eagerly from `start_shelf_drop_bridge_live` at live launch and as a
/// fallback from `sync_shelf_drop` when the notch accepts drops. Unit tests
/// never create OLE state; `cfg(test)` returns `None`.
fn ensure_shelf_drop_bridge() -> Option<Arc<ShelfDropBridge>> {
    if let Some(bridge) = SHELF_DROP_BRIDGE.get() {
        return Some(Arc::clone(bridge));
    }
    if SHELF_DROP_START_FAILED.load(Ordering::Acquire) {
        return None;
    }
    if cfg!(test) {
        return None;
    }
    let waker = SHELF_DROP_WAKER.get()?.clone();
    match start_shelf_drop_bridge("Openotch", waker) {
        Ok((bridge, receiver)) => {
            let _ = SHELF_DROP_RX.set(Mutex::new(Some(receiver)));
            let bridge = Arc::new(bridge);
            match SHELF_DROP_BRIDGE.set(Arc::clone(&bridge)) {
                Ok(()) => Some(bridge),
                // Another path won the race; ours never registered, so dropping it is safe.
                Err(_) => SHELF_DROP_BRIDGE.get().map(Arc::clone),
            }
        }
        Err(error) => {
            SHELF_DROP_START_FAILED.store(true, Ordering::Release);
            eprintln!("openotch: shelf drop bridge unavailable: {error}");
            None
        }
    }
}

/// Reconcile the overlay's OLE drop target, e.g. after a display change.
///
/// Runs on the overlay UI thread through Rune's display hook.
fn refresh_shelf_drop_bridge() {
    if let Some(bridge) = SHELF_DROP_BRIDGE.get() {
        bridge.refresh();
    }
}

/// Whether the current thread is the overlay UI thread that owns the OLE target.
fn shelf_drop_on_ui_thread() -> bool {
    SHELF_DROP_UI_THREAD
        .get()
        .is_some_and(|ui_thread| *ui_thread == std::thread::current().id())
}

/// Stop accepting drops and revoke the OLE registration on its owning UI thread.
///
/// `LiveTaskbarWriter::shutdown` runs from Rune's tray callback, which on
/// Windows is the tray worker thread, while `RevokeDragDrop` belongs on the
/// window-owning thread. An off-thread request is deferred to the next overlay
/// poll; a UI-thread call revokes synchronously.
fn shutdown_shelf_drop_bridge() {
    let Some(bridge) = SHELF_DROP_BRIDGE.get() else {
        return;
    };
    if shelf_drop_on_ui_thread() {
        bridge.shutdown();
        return;
    }
    // Off the UI thread: wake the overlay so the next poll calls `shutdown`
    // on the thread that owns the OLE registration.
    SHELF_DROP_SHUTDOWN_PENDING.store(true, Ordering::Release);
    if let Some(waker) = SHELF_DROP_WAKER.get() {
        waker();
    }
}

/// The whole live notch is the Shelf drop field; every notch state accepts.
fn shelf_drop_accepting(_state: &NotchState) -> bool {
    true
}

/// Append one content-free Shelf drop diagnostic line; tests skip the real log.
fn trace_shelf_drop(note: &str) {
    if !cfg!(test) {
        trace_note(note);
    }
}

/// Open the notch on Shelf > Files for a drag or drop over any part of it.
fn reveal_shelf_files_drop_field(state: &mut NotchState) -> bool {
    let mut changed = false;
    if state.visibility != Visibility::Open {
        changed |= openotch_shell::notch::step(state, NotchEvent::Press);
    }
    if state.panel != PanelTab::Shelf {
        state.panel = PanelTab::Shelf;
        changed = true;
    }
    if state.shelf_section != ShelfSection::Files {
        state.shelf_section = ShelfSection::Files;
        changed = true;
    }
    changed
}

/// Apply one drop-bridge event to the notch state; returns whether it changed.
///
/// The whole notch is the Shelf drop field: hovering or dropping over any tab
/// or the collapsed bar opens the notch on Shelf > Files.
fn apply_shelf_drop_event(state: &mut NotchState, event: ShelfDropEvent) -> bool {
    match event {
        ShelfDropEvent::Hover(true) => {
            let mut changed = reveal_shelf_files_drop_field(state);
            if !state.shelf_hover {
                state.shelf_hover = true;
                changed = true;
            }
            changed
        }
        ShelfDropEvent::Hover(false) => std::mem::replace(&mut state.shelf_hover, false),
        ShelfDropEvent::Files(files) => {
            let mut changed = reveal_shelf_files_drop_field(state);
            if std::mem::replace(&mut state.shelf_hover, false) {
                changed = true;
            }
            let added = state.add_shelf_files(&files);
            trace_shelf_drop(&format!(
                "apply files received={} added={added} total={}",
                files.len(),
                state.shelf_files.len()
            ));
            changed || added > 0
        }
    }
}

/// Sync the drop bridge with the Shelf drop zone and drain queued drops.
///
/// Runs only from the overlay poll on the overlay UI thread, so an idle notch
/// posts nothing and blocks on nothing; reading the bounded event channel is
/// non-blocking. `set_accepting` enables and registers the OLE target
/// synchronously on this thread (the thread that owns the overlay HWND), and
/// `refresh` runs every poll so a recreated overlay HWND registers again; a
/// live registration is a cheap `Hold`. A shutdown deferred from an off-thread
/// call revokes here as well. `shelf_drop_should_start` remains the fallback
/// start path if live launch installed no bridge.
fn sync_shelf_drop(state: &mut NotchState) -> bool {
    if SHELF_DROP_SHUTDOWN_PENDING.swap(false, Ordering::AcqRel)
        && let Some(bridge) = SHELF_DROP_BRIDGE.get()
    {
        bridge.shutdown();
    }
    let accepting = shelf_drop_accepting(state);
    let installed = SHELF_DROP_BRIDGE.get().is_some();
    let failed = SHELF_DROP_START_FAILED.load(Ordering::Acquire);
    let bridge = if shelf_drop_should_start(installed, failed) {
        ensure_shelf_drop_bridge()
    } else {
        SHELF_DROP_BRIDGE.get().map(Arc::clone)
    };
    if let Some(bridge) = bridge {
        bridge.set_accepting(accepting);
        // Reconcile every poll: a live registration is a cheap Hold, and a
        // recreated overlay HWND registers again on the next poll.
        bridge.refresh();
    }
    let mut changed = false;
    if let Some(slot) = SHELF_DROP_RX.get() {
        let guard = lock(slot);
        if let Some(receiver) = guard.as_ref() {
            for event in receiver.try_iter() {
                changed |= apply_shelf_drop_event(state, event);
            }
        }
    }
    changed
}

/// Builds the separate settings window on its first request.
///
/// Every field is captured at launch, when the old code created a hidden
/// window; the window itself waits for a tray click, a panel open or the
/// `--settings` flag.
struct SettingsOpener {
    /// Latest settings snapshot; notch-panel edits update it so a lazily
    /// created or already open window never saves a stale timer, links or
    /// Shelf list.
    settings: Mutex<Settings>,
    windows_accent: [u8; 3],
    last_tool: LastTool,
    display: DisplayChoice,
    monitors: MonitorTargets,
    /// Live display choice and display list shared with the settings window,
    /// so a runtime choice change re-centers the notch without a relaunch.
    notch_live: NotchLive,
    clipboard_count: ClipboardCount,
    settings_tx: Sender<Settings>,
    copy_tx: Option<Sender<clipboard::ClipboardWrite>>,
    overlay: OverlayHandle<NotchState>,
    taskbar: Option<Arc<dyn TaskbarWriter>>,
    search_applier: Arc<dyn SearchSettingsApplier>,
    /// App handle for pushing index status into the settings window state.
    state_handle: Arc<Mutex<Option<AppHandle<SettingsWindowState>>>>,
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
        let settings = lock(&self.settings).clone();
        let settings = &settings;
        // No native window until the first `show()`: a queued window is
        // created deferred, so only the handle and its state exist until a
        // request actually opens it. Closing hides instead of ending the
        // window, so the tray can reopen the same state. The app handle lets
        // the live index status sink update the Search index page on the UI
        // thread only while that page is mounted and visible.
        // `keep_running` turns the close button into a hide, so the same
        // handle reopens the same state after the user closes it.
        let app = App::new(settings_window::app_spec())
            .windowless()
            .keep_running();
        let state_handle = app.handle();
        let spec = WindowSpec::from_app("settings", app)
            .on_visibility(live_settings_visibility)
            .on_frame_drawn(|_rt| {
                if SETTINGS_SHOW_REFRESH_PENDING.swap(false, Ordering::AcqRel) {
                    after_settings_visibility_change(true);
                }
            })
            .state(SettingsWindowState {
                shape: settings.shape,
                surface: settings.surface,
                theme: settings.theme,
                collapsed_style: settings.collapsed_style,
                timer_duration_secs: settings.timer_duration_secs,
                shelf_files: settings.shelf_files.clone(),
                links: settings.links.clone(),
                accent_source: settings.accent_source,
                material_secondary: settings.material_secondary,
                windows_accent: self.windows_accent,
                material_dynamic: settings.material_dynamic,
                capture_windows_key: settings.capture_windows_key,
                capture_status: self
                    .taskbar
                    .as_ref()
                    .map_or(HotkeyRegistration::Disabled, |taskbar| {
                        taskbar.win_key_status()
                    }),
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
                search_settings: settings.search.clone(),
                hotkey_status: self.search_applier.status(&settings.search),
                search_applier: Some(self.search_applier.clone()),
                taskbar_mode: settings.taskbar_mode,
                taskbar_all_displays: settings.taskbar_all_displays,
                takeover_ack: settings.takeover_ack,
                taskbar_theme: settings.taskbar_theme,
                taskbar_layout: settings.taskbar_layout,
                taskbar_dock_size: settings.taskbar_dock_size,
                taskbar_tray: settings.taskbar_tray,
                taskbar_islands: settings.taskbar_islands,
                taskbar_reserve_space: settings.taskbar_reserve_space,
                taskbar_auto_hide: settings.taskbar_auto_hide,
                taskbar_search_affordance: settings.taskbar_search_affordance,
                taskbar_acrylic: settings.taskbar_acrylic,
                taskbar_pins: settings.taskbar_pins.clone(),
                start_pins: settings.start_pins.clone(),
                preview_enabled: settings.preview_enabled,
                preview_size_percent: settings.preview_size_percent,
                preview_middle_click_close: settings.preview_middle_click_close,
                clipboard_count: Some(self.clipboard_count.clone()),
                monitors: self.monitors.clone(),
                notch_live: Some(Arc::clone(&self.notch_live)),
                launch_at_startup: settings.launch_at_startup,
                reserve_space: settings.reserve_space,
                exclude_from_capture: settings.exclude_from_capture,
                settings_tx: Some(self.settings_tx.clone()),
                copy_tx: self.copy_tx.clone(),
                overlay: Some(self.overlay.clone()),
                startup: Some(StartupWriter),
                appbar: Some(Arc::new(LiveAppBarWriter)),
                taskbar: self.taskbar.clone(),
                extras: settings.extras.clone(),
                weather_city_input: TextEdit::new(settings.extras.weather_city.clone()),
                github_user_input: TextEdit::new(settings.extras.github_user.clone()),
                ..SettingsWindowState::default()
            })
            .options(WindowOptions {
                visible: false,
                // The settings view draws its own draggable title bar and close
                // button, so the native caption bar (a second close) is off.
                borderless: true,
                resizable: false,
                physical_size: Some((
                    (self.size.0 * self.scale).round() as u32,
                    (self.size.1 * self.scale).round() as u32,
                )),
                min_size: Some((self.size.0, self.size.1)),
                max_size: Some((self.size.0, self.size.1)),
                ..Default::default()
            });
        let handle = open_window(apply_settings_memory_policy(spec));
        *self
            .state_handle
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(state_handle);
        *slot = Some(handle.clone());
        handle
    }

    /// Show and focus the settings window, creating it on first request.
    fn show(&self) {
        let handle = self.handle();
        // The first show happens before the window's first commit, so Rune's
        // visibility callback may not fire; refresh on the first drawn frame
        // instead of before the native window is visible.
        SETTINGS_SHOW_REFRESH_PENDING.store(true, Ordering::Release);
        handle.show();
        handle.focus();
    }

    /// Mirror notch-panel edits into the opener snapshot and any open settings
    /// window, so its next save never clobbers timer, links or Shelf changes.
    fn sync_notch_edits(&self, settings: &Settings) {
        {
            let mut latest = lock(&self.settings);
            latest.timer_duration_secs = settings.timer_duration_secs;
            latest.links.clone_from(&settings.links);
            latest.shelf_files.clone_from(&settings.shelf_files);
        }
        // The mutex above keeps the opener snapshot current for a lazily
        // created window; the state handle keeps an open window in step.
        let handle = self
            .state_handle
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        if let Some(handle) = handle {
            let timer_duration_secs = settings.timer_duration_secs;
            let links = settings.links.clone();
            let shelf_files = settings.shelf_files.clone();
            handle.update(move |state, _| {
                state.timer_duration_secs = timer_duration_secs;
                state.links = links;
                state.shelf_files = shelf_files;
            });
        }
    }
}

/// Whether the host installed the settings opener that live bar surfaces use.
pub(crate) fn settings_available() -> bool {
    SETTINGS_OPENER.get().is_some()
}

/// Open the settings window from a UI-thread request, or record an honest
/// fallback notice when no opener is installed.
///
/// The bar's live poll calls this on the UI thread after the shell worker has
/// only set a pending flag. Returns whether the visible bar notice changed;
/// opening the settings window itself does not change bar state.
pub(crate) fn open_settings_from_ui(state: &mut bar::BarState) -> bool {
    if let Some(opener) = SETTINGS_OPENER.get() {
        opener.show();
        return false;
    }
    eprintln!("openotch: settings opener unavailable; the settings window was not opened");
    let notice = String::from("Settings are unavailable in this run");
    if state.notice.as_deref() == Some(notice.as_str()) {
        return false;
    }
    state.notice = Some(notice);
    true
}

/// The shell's poll plus the live-only lazy settings window.
///
/// The panel's Settings gear reads `NotchState::settings_window` and does
/// nothing when it is empty, so the handle is filled when the panel first
/// opens: the gear can only be pressed after that.
fn poll(state: &mut NotchState, t: f64, tx: &mut Tx) -> bool {
    // Attach or release the memory worker before the shell poll so a gate turned
    // on this frame can send its one refresh in the same pass.
    let memory = ensure_memory_service(state);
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
    let dropped = sync_shelf_drop(state);
    let persisted = persist_notch_edits(state);
    changed || created || dropped || persisted || memory
}

/// Keep the memory worker attached exactly while `extras.memory_panel` is on.
///
/// The worker starts on the first poll after the gate turns on, so a gate-off
/// run spawns no thread or channel; turning the gate off drops the channels so
/// the worker exits. The gate can be toggled at runtime without a restart.
/// Tests and headless runs never start a worker.
fn ensure_memory_service(state: &mut NotchState) -> bool {
    if cfg!(test) {
        return false;
    }
    if !state.extras.memory_panel {
        return state
            .memory_panel
            .ensure_service(false, || Err(String::from("the memory panel is disabled")));
    }
    let Some(waker) = MEMORY_WAKER.get().cloned() else {
        return false;
    };
    state.memory_panel.ensure_service(true, || {
        openotch_platform::memory_service::MemoryService::start(waker)
            .map_err(|error| error.to_string())
    })
}

/// Fold notch-panel user edits (timer duration, links, Shelf files) into the
/// persisted settings snapshot and queue one non-blocking writer write.
///
/// Restoring settings never arms these dirty flags, so boot and Reset write
/// nothing here. Returns whether any edit was present.
fn persist_notch_edits(state: &mut NotchState) -> bool {
    let mut dirty = false;
    if state.take_timer_duration_dirty() {
        state.settings.timer_duration_secs = state.timer_duration_secs();
        dirty = true;
    }
    if state.take_links_dirty() {
        state.settings.links = state.links_snapshot();
        dirty = true;
    }
    if state.take_shelf_dirty() {
        state.settings.shelf_files = state.shelf_files();
        trace_shelf_drop(&format!(
            "persist shelf count={}",
            state.settings.shelf_files.len()
        ));
        dirty = true;
    }
    if !dirty {
        return false;
    }
    let snapshot = state.settings.clone();
    if let Some(tx) = &state.settings_tx {
        // The worker may have exited; the in-memory settings still stand.
        let _ = tx.send(snapshot.clone());
    }
    if let Some(opener) = SETTINGS_OPENER.get() {
        opener.sync_notch_edits(&snapshot);
    }
    true
}

/// Memory policy for the opaque settings window: give its GPU device and
/// renderer back when the window closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SettingsMemoryPolicy {
    release_gpu_when_closed: bool,
}

/// The settings window's memory policy.
fn settings_memory_policy() -> SettingsMemoryPolicy {
    SettingsMemoryPolicy {
        release_gpu_when_closed: true,
    }
}

/// Apply the settings window memory policy to its Rune window spec.
fn apply_settings_memory_policy<S: 'static>(spec: WindowSpec<S>) -> WindowSpec<S> {
    if settings_memory_policy().release_gpu_when_closed {
        spec.release_gpu_when_closed()
    } else {
        spec
    }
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

/// Headless export for the `taskbar-*` scenes.
///
/// The window is the full display, exactly like the notch export, so the bar
/// lands at the bottom edge with its real margin and the same view the live
/// overlay draws. Rune's `--scale` renders the same scene at 100% or 150%.
/// The Nothing class uses the adaptive 540..744 overlay height (720 at 150%)
/// and its own 720 x 540 canvas, matching the live Nthing surface.
fn headless_bar_window(display: &Display, class: bar::BarSceneClass) -> AnyWindowSpec {
    let scale = if display.scale > 0.0 {
        display.scale as f32
    } else {
        1.0
    };
    let width = (display.size.0 as f32 / scale).max(tokens::BAR_WIDTH);
    let logical_h = display.size.1 as f32 / scale;
    let adaptive = matches!(
        class,
        bar::BarSceneClass::Islands | bar::BarSceneClass::Nothing
    );
    let state = bar::BarState {
        bar_width: width,
        // The headless overlay is the whole display, so the islands and the
        // Nothing capsule use the same adaptive clamp the live overlay computes
        // for their logical height; the legacy bar keeps its full height.
        bar_height: if adaptive {
            bar::geometry::island_window_height(logical_h)
        } else {
            logical_h.max(tokens::BAR_ISLAND_WINDOW_HEIGHT)
        },
        edge_inset: if adaptive {
            tokens::BAR_ISLAND_MARGIN
        } else {
            tokens::BAR_BOTTOM_MARGIN
        },
        ..bar::BarState::default()
    };
    let spec = match class {
        bar::BarSceneClass::Islands => bar::island_app_spec(),
        bar::BarSceneClass::Nothing => bar::nthing_app_spec(),
        bar::BarSceneClass::Legacy => bar::app_spec(),
    };
    let app = App::new(spec).init(move || state.clone());
    WindowSpec::from_app("taskbar", app)
        .configured_options(WindowOptions::overlay(display).into())
        .into()
}

/// Headless settings export: the real 1080 x 720 window and its scenes.
///
/// `--scene settings-general` (or another `settings-*` name) selects this path
/// instead of the notch, so the same `--snap`/`--tree` flags render the settings
/// window without a second renderer.
fn headless_settings_window(display: &Display, settings: Settings) -> AnyWindowSpec {
    let state = SettingsWindowState {
        shape: settings.shape,
        surface: settings.surface,
        theme: settings.theme,
        collapsed_style: settings.collapsed_style,
        timer_duration_secs: settings.timer_duration_secs,
        shelf_files: settings.shelf_files.clone(),
        links: settings.links.clone(),
        accent_source: settings.accent_source,
        material_secondary: settings.material_secondary,
        windows_accent: tokens::ACCENT_CYAN_RGB,
        material_dynamic: settings.material_dynamic,
        capture_windows_key: settings.capture_windows_key,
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
        search_settings: settings.search.clone(),
        taskbar_mode: settings.taskbar_mode,
        taskbar_all_displays: settings.taskbar_all_displays,
        takeover_ack: settings.takeover_ack,
        taskbar_theme: settings.taskbar_theme,
        taskbar_layout: settings.taskbar_layout,
        taskbar_dock_size: settings.taskbar_dock_size,
        taskbar_tray: settings.taskbar_tray,
        taskbar_islands: settings.taskbar_islands,
        taskbar_reserve_space: settings.taskbar_reserve_space,
        taskbar_auto_hide: settings.taskbar_auto_hide,
        taskbar_search_affordance: settings.taskbar_search_affordance,
        taskbar_acrylic: settings.taskbar_acrylic,
        taskbar_pins: settings.taskbar_pins.clone(),
        start_pins: settings.start_pins.clone(),
        preview_enabled: settings.preview_enabled,
        preview_size_percent: settings.preview_size_percent,
        preview_middle_click_close: settings.preview_middle_click_close,
        launch_at_startup: settings.launch_at_startup,
        reserve_space: settings.reserve_space,
        exclude_from_capture: settings.exclude_from_capture,
        extras: settings.extras.clone(),
        weather_city_input: TextEdit::new(settings.extras.weather_city.clone()),
        github_user_input: TextEdit::new(settings.extras.github_user.clone()),
        ..SettingsWindowState::default()
    };
    WindowSpec::new("settings", settings_window::app_spec())
        .state(state)
        .options(WindowOptions {
            position: Some(display.position),
            borderless: true,
            resizable: false,
            min_size: Some((WINDOW_MIN_WIDTH, WINDOW_MIN_HEIGHT)),
            max_size: Some((WINDOW_WIDTH, WINDOW_HEIGHT)),
            ..Default::default()
        })
        .into()
}

/// HyperGlass stage 0: pushes the D3D11 producer's named BGRA8 texture into
/// Rune's `NativeSurface`. The surface wakes the overlay after each push.
#[cfg(all(feature = "glass-spike", target_os = "windows"))]
struct GlassSurfaceSink {
    surface: openotch_ui::rune::NativeSurface,
    ready: Arc<std::sync::atomic::AtomicBool>,
}

#[cfg(all(feature = "glass-spike", target_os = "windows"))]
impl openotch_platform::glass::FrameSink for GlassSurfaceSink {
    fn present(&self, name: &str, width: u32, height: u32, frame_id: u64) {
        let shared =
            openotch_ui::rune::native_surface::windows::SharedTexture::named(name, width, height);
        match self.surface.push_shared(shared, frame_id) {
            Ok(()) => self.ready.store(true, std::sync::atomic::Ordering::Release),
            Err(error) => eprintln!("openotch: glass spike push failed: {error}"),
        }
    }
}

/// Start the opt-in HyperGlass stage-0 producer when `--glass-spike` is passed.
///
/// The producer waits for Rune's window device to publish its adapter LUID,
/// then creates a D3D11 device on that adapter and a named BGRA8 shared texture.
/// Until its first frame arrives the notch keeps the painted fallback.
#[cfg(all(feature = "glass-spike", target_os = "windows"))]
fn install_glass_spike(state: &mut NotchState) {
    if !std::env::args().any(|arg| arg == "--glass-spike") {
        return;
    }
    let surface = openotch_ui::rune::NativeSurface::new();
    let sink = GlassSurfaceSink {
        surface: surface.clone(),
        ready: Arc::clone(&state.glass_ready),
    };
    let pid = std::process::id();
    let name = format!("Openotch.HyperGlass.Stage0.{pid}");
    let spike = openotch_platform::glass::spawn(
        sink,
        name,
        openotch_ui::rune::native_surface::windows::adapter_luid,
    );
    state.glass = Some(surface);
    state.glass_spike = Some(Arc::new(spike));
}

/// Live path: a windowless app whose bounded notch overlay takes input only on the shape.
fn live_window(
    display: &Display,
    displays: &[Display],
    settings: Settings,
    open_settings: bool,
    secondary_target: Option<DisplayTarget>,
    deliberate_takeover: bool,
) -> AnyWindowSpec {
    let monitor_targets = MonitorTargets {
        primary: DisplayTarget::Primary,
        secondary: secondary_target,
        follow: DisplayTarget::UnderPointer,
    };
    // Resolve the saved monitor choice against this session's displays. A stale
    // Secondary choice on a single-monitor machine falls back to Primary.
    let display_choice = match settings.display {
        DisplayChoice::Secondary if monitor_targets.secondary.is_none() => DisplayChoice::Primary,
        choice => choice,
    };
    let display_target = monitor_targets.target_for(display_choice);
    let follow_pointer = matches!(display_choice, DisplayChoice::FollowCursor);
    let notch_placement = monitor_targets.notch_placement(displays, display_choice);
    // Shared live monitor choice and display list: the settings window updates
    // the choice and the display-change handler updates the list, so both can
    // recompute the notch placement from the current choice without relaunching.
    let notch_live: NotchLive = Arc::new(Mutex::new((display_choice, displays.to_vec())));
    // The bar shares the notch's display choice when it is not on every display.
    let preferred_display = match display_choice {
        DisplayChoice::Primary | DisplayChoice::FollowCursor => displays
            .iter()
            .find(|display| display.primary)
            .or_else(|| displays.first()),
        DisplayChoice::Secondary => displays.iter().find(|display| !display.primary),
    }
    .or(Some(display));
    let preferred_key = preferred_display.map(DisplayKey::from_display);

    // A saved replacement is a preference, not permission to hide blindly: the
    // user must have confirmed it. A crash can leave the bar hidden with a
    // backup file, so reveal that first. `--takeover` still forces the path for
    // development by carrying its acknowledgement through `live_settings`.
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

    // One shared service stack for the notch and any live bar: taskbar apps,
    // media, notifications, audio, brightness, radios, catalog and recent
    // workers start once and are fanned out to both consumers. Headless runs
    // never reach `live_window`; the test build starts no OS worker.
    let mut live_services = LiveServices::start();
    let service_channels = live_services.channels();
    // Shared `extras.quick_commands` gate: seeded from launch settings and
    // refreshed by the settings writer whenever the Extras toggle persists.
    let quick_commands = Arc::new(AtomicBool::new(settings.extras.quick_commands));
    let settings_writer = spawn_settings_writer(settings.clone(), Arc::clone(&quick_commands));
    let settings_tx = settings_writer.settings_tx();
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
    // its diagnostics block; the bar search Copy path action shares it too.
    let settings_copy_tx = clipboard_copy_tx.clone();
    let bar_copy_tx = clipboard_copy_tx.clone();
    // Live runs read the current Windows accent once at startup; DWM failing or
    // reporting no colour keeps the deterministic cyan default. Headless runs
    // never reach this path, so their accent stays the default too.
    let windows_accent =
        accent::windows_accent().map_or(tokens::ACCENT_CYAN_RGB, |(r, g, b)| [r, g, b]);
    let accent_color = srgb8(windows_accent[0], windows_accent[1], windows_accent[2]);
    let mut state = NotchState {
        accent: accent_color,
        media_tx: service_channels.media_tx.clone(),
        audio_tx: service_channels.audio_tx.clone(),
        brightness_tx: service_channels.brightness_tx.clone(),
        radios_tx: service_channels.radios_tx.clone(),
        notifications_tx: service_channels.notifications_tx.clone(),
        settings_tx: Some(settings_tx.clone()),
        clipboard_count: clipboard_count.clone(),
        clipboard_copy_tx,
        apps_tx: service_channels.apps_tx.clone(),
        ..NotchState::default()
    };
    state.apply_settings(&settings);
    // Every notch settings control routes through the host's lazy opener, so
    // a closed or stale settings window is reopened without touching a raw
    // handle. Headless runs install no opener and stay inert.
    state.settings_open = Some(Arc::new(|| {
        if let Some(opener) = SETTINGS_OPENER.get() {
            opener.show();
        } else {
            eprintln!("openotch: settings opener unavailable; the settings window was not opened");
        }
    }));
    #[cfg(all(feature = "glass-spike", target_os = "windows"))]
    install_glass_spike(&mut state);
    let last_tool = state.last_tool.clone();
    let mut app = app(state.clone()).windowless();
    let overlay = app.overlay(
        OverlaySpec::new(
            "Openotch",
            (tokens::NOTCH_OVERLAY_WIDTH, tokens::NOTCH_OVERLAY_HEIGHT),
            view,
        )
        .options(OverlayOptions {
            placement: Some(notch_placement),
            display: display_target,
            follow_pointer,
            input: OverlayInput::Regions,
            keys: KeyPolicy::None,
            exclude_from_capture: settings.exclude_from_capture,
            ..Default::default()
        })
        // No hidden prewarm at startup: the bounded top-center surface exists
        // only while the notch is shown, and hiding gives it back. Its logical
        // size is fixed to the notch overlay bounds; only FollowCursor switches
        // placement to FullScreen so Rune can follow the pointer across displays.
        .release_gpu_when_hidden()
        // Live-only: the overlay owns the artwork image cache. Headless window
        // specs never install this, so their scenes use the detached cache.
        .setup(|state: &mut NotchState, waker| {
            // HyperGlass stage 0: a producer push must wake this overlay, even
            // before the native-surface element has drawn, so the first shared
            // frame is what brings the layer in.
            #[cfg(all(feature = "glass-spike", target_os = "windows"))]
            if let Some(surface) = &state.glass {
                surface.set_waker(Arc::clone(&waker));
            }
            state.art_cache = Some(openotch_ui::art::ArtworkCache::new(waker));
        }),
        state,
    );
    // Live-only: the gated memory worker wakes the overlay after each event so
    // the next poll drains its bounded channel. Installed before the first show
    // so a gate enabled at launch starts immediately on the first poll.
    let memory_waker_overlay = overlay.clone();
    let _ = MEMORY_WAKER.set(Arc::new(move || {
        memory_waker_overlay.update(|_, _| {});
    }));
    overlay.show();
    // Live-only: Explorer file drops reach the overlay through the drop bridge
    // created here on the overlay UI thread; the first poll registers it on
    // the whole notch for the overlay's lifetime.
    start_shelf_drop_bridge_live(overlay.clone());

    // One fan-out per shared stream feeds the notch overlay and any live bar
    // surfaces; no service is started a second time when the bar opens.
    live_services.attach_overlay(overlay.clone());

    // Stage B: the optional floating bottom bar. The controller creates the
    // overlay on the first enable and closes it on disable, so an off bar owns
    // no surface, GPU or bar-only worker, and enabling never needs a restart.
    let bar_monitor = appbar::Monitor {
        left: display.position.0,
        top: display.position.1,
        right: display.position.0.saturating_add(display.size.0 as i32),
        bottom: display.position.1.saturating_add(display.size.1 as i32),
        dpi: (display.scale * 96.0).round() as u32,
    };
    let taskbar = Arc::new(LiveTaskbarWriter::new(
        app.handle(),
        displays.to_vec(),
        preferred_key,
        follow_pointer,
        bar_monitor,
        accent_color,
        &settings,
        settings_writer,
        bar_copy_tx.clone(),
        Some(service_channels.clone()),
    ));
    // Live-only unified search, HyperSearch shortcuts and hidden per-display
    // overlays. The host shares the bar surface list and the FocusService with
    // the bar, and works even while the bar itself is off.
    // Search host actions arrive on a worker pump, and Rune's `open_window`
    // queues the window on the UI thread's thread-local list. Bounce the
    // settings opener through the main overlay's UI-thread update queue.
    let settings_overlay = overlay.clone();
    let show_settings: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        let overlay = settings_overlay.clone();
        overlay.update(move |_, _| {
            if let Some(opener) = SETTINGS_OPENER.get() {
                opener.show();
            } else {
                eprintln!(
                    "openotch: settings opener unavailable; the settings window was not opened"
                );
            }
        });
    });
    let settings_state_handle: Arc<Mutex<Option<AppHandle<SettingsWindowState>>>> =
        Arc::new(Mutex::new(None));
    let index_status_sink: Option<crate::file_index_host::IndexStatusSink> = {
        let slot = Arc::clone(&settings_state_handle);
        Some(Arc::new(
            move |status: openotch_platform::search::IndexStatus| {
                let handle = slot
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .clone();
                if let Some(handle) = handle {
                    handle.update_if(move |state, _tx| state.receive_index_status(status));
                }
            },
        ))
    };
    // Pin senders are resolved lazily: HyperSearch asks for them only when its
    // first overlay is created, so an off bar with HyperSearch unused spawns no
    // pin worker threads.
    let pin_sender: search_host::PinSenderFactory = {
        let taskbar = Arc::clone(&taskbar);
        Arc::new(move || taskbar.search_pin_sender())
    };
    let start_pin_sender: search_host::PinSenderFactory = {
        let taskbar = Arc::clone(&taskbar);
        Arc::new(move || taskbar.search_start_pin_sender())
    };
    let search_runtime = search_host::start_live(search_host::LiveSearchStart {
        app: app.handle(),
        displays,
        settings: &settings,
        icon_book: live_services.icon_book(),
        surfaces: taskbar.search_surfaces(),
        pins: taskbar.search_pins(),
        pin_tx: pin_sender,
        start_pins: taskbar.search_start_pins(),
        start_pin_tx: start_pin_sender,
        clipboard_tx: bar_copy_tx,
        theme: settings.resolved_bar_theme(),
        accent: accent_color,
        open_settings: show_settings,
        index_status_sink,
        quick_commands,
    });
    search_runtime
        .host
        .quick_commands
        .store(settings.extras.quick_commands, Ordering::Release);
    live_services.install_search_host(&search_runtime.host);
    taskbar.set_search_host(search_runtime.host.clone());
    // Live-only hover-preview host: native thumbHost worker, Rune preview
    // overlay controller and the host event pump. Headless runs never start it.
    #[cfg(not(test))]
    {
        let preview_runtime = preview_host::start_live(
            app.handle(),
            taskbar.search_surfaces(),
            Arc::clone(&search_runtime.host.icon_book),
        );
        if let Some(runtime) = preview_runtime {
            taskbar.set_preview_host(
                Some(runtime.command_tx.clone()),
                Some(runtime.overlay.clone()),
            );
        }
    }
    // Hot-plug and primary changes arrive on the UI thread with the updated
    // list; the writer and search host reconcile surfaces without a per-frame
    // query.
    let bar_for_displays = Arc::clone(&taskbar);
    let search_for_displays = search_runtime.clone();
    let notch_for_displays = Arc::clone(&notch_live);
    let overlay_for_displays = overlay.clone();
    app = app.on_displays(move |_event, displays| {
        bar_for_displays.on_displays(displays);
        search_for_displays.on_displays(displays);
        refresh_shelf_drop_bridge();
        // Re-resolve the notch placement for the current monitor choice on the
        // updated display list: a disconnected secondary falls back to the
        // primary rect, and FollowCursor stays FullScreen.
        let (placement, target, follow_pointer) = {
            let mut live = lock(&notch_for_displays);
            live.1 = displays.to_vec();
            let choice = live.0;
            let targets = MonitorTargets::from_displays(displays);
            (
                targets.notch_placement(displays, choice),
                targets.target_for(choice),
                matches!(choice, DisplayChoice::FollowCursor),
            )
        };
        overlay_for_displays.set_placement(Some(placement));
        overlay_for_displays.set_display(target);
        overlay_for_displays.set_follow_pointer(follow_pointer);
    });
    // Startup: an acknowledged replacement hides the Windows taskbar and draws
    // the Openotch bar. It may hide only when every display gets a bar; otherwise
    // the native taskbar stays visible and the reason is reported. There is no
    // augment startup path, so the app never starts with two visible bars.
    let every_display_covered = displays.len() <= 1 || settings.taskbar_all_displays;
    let take_over = launch.take_over && every_display_covered;
    if launch.take_over && !take_over {
        eprintln!(
            "openotch: replacement needs one bar on every display; the Windows taskbar stays visible"
        );
    }
    let startup_mode = if take_over {
        openotch_shell::config::BarMode::Takeover
    } else {
        openotch_shell::config::BarMode::Off
    };

    // The separate settings window is created on first request - a tray click,
    // the panel's gear, the bar's gear or the live-only `--settings` flag - so
    // startup holds no hidden window and no second GPU surface. It keeps OS
    // chrome and focus: it is not an overlay and never click-through. Install
    // the opener before the bar surfaces are created so their gear knows the
    // host can open it.
    let ((_, _), (work_w, work_h)) = display.work_area();
    let scale = if display.scale > 0.0 {
        display.scale as f32
    } else {
        1.0
    };
    let (settings_w, settings_h) =
        settings_window::clamped_size(work_w as f32 / scale, work_h as f32 / scale);
    // Refresh both running-app rosters whenever the Settings window shows or
    // hides, so its own taskbar entry appears and disappears without polling.
    let hook_bars = Arc::clone(&taskbar);
    let hook_overlay = overlay.clone();
    let visibility_hook: Arc<dyn Fn(bool) + Send + Sync> = Arc::new(move |_visible: bool| {
        hook_bars.refresh_apps();
        let overlay = hook_overlay.clone();
        overlay.update(move |state: &mut NotchState, _| {
            if let Some(tx) = &state.apps_tx {
                let _ = tx.try_send(taskbar::AppsCommand::Refresh);
            }
        });
    });
    let _ = SETTINGS_VISIBILITY_HOOK.set(visibility_hook);
    let opener = Arc::new(SettingsOpener {
        settings: Mutex::new(settings),
        windows_accent,
        last_tool,
        display: display_choice,
        monitors: monitor_targets,
        notch_live: Arc::clone(&notch_live),
        clipboard_count: clipboard_count.clone(),
        settings_tx,
        copy_tx: settings_copy_tx,
        overlay: overlay.clone(),
        taskbar: Some(taskbar.clone() as Arc<dyn TaskbarWriter>),
        search_applier: search_runtime.applier.clone(),
        state_handle: settings_state_handle,
        size: (settings_w, settings_h),
        scale,
        handle: Mutex::new(None),
    });

    // The panel's gear is filled by `poll` once the panel first opens; bar
    // surfaces read whether this opener is installed before they are created.
    let _ = SETTINGS_OPENER.set(Arc::clone(&opener));

    if open_settings {
        opener.show();
    }

    // Live-only shell integration: the tray icon, its Settings item, the
    // global show/hide shortcut and the fullscreen watcher. Install it before
    // the startup bar surfaces are created so the watcher's initial fullscreen
    // reading can keep them hidden instead of flashing over a fullscreen app.
    // Headless runs never reach `live_window`.
    shell_integration::install(
        overlay.clone(),
        app.handle(),
        Some(Arc::clone(&opener)),
        clipboard_count,
        Some(Arc::clone(&taskbar) as Arc<dyn TaskbarWriter>),
    );

    if startup_mode != openotch_shell::config::BarMode::Off
        && let Err(reason) = taskbar.set_mode(startup_mode)
    {
        eprintln!("openotch: {reason}");
    }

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
mod settings_writer_tests {
    use super::{Settings, SettingsWrite, SettingsWriterCore};

    #[test]
    fn stale_saves_preserve_the_latest_pins() {
        let mut core = SettingsWriterCore::new(Settings {
            taskbar_pins: vec![String::from("notepad")],
            ..Settings::default()
        });
        let saved = core.apply(SettingsWrite::Save(Box::new(Settings {
            taskbar_pins: Vec::new(),
            ..Settings::default()
        })));
        assert_eq!(saved.taskbar_pins, vec![String::from("notepad")]);

        let pinned = core.apply(SettingsWrite::Pins(vec![
            String::from("  calculator  "),
            String::from(""),
            String::from("calculator"),
            String::from("bad\nid"),
        ]));
        assert_eq!(pinned.taskbar_pins, vec![String::from("calculator")]);

        let stale = core.apply(SettingsWrite::Save(Box::default()));
        assert_eq!(
            stale.taskbar_pins,
            vec![String::from("calculator")],
            "a settings-window save never clobbers pins"
        );
    }

    #[test]
    fn initial_pins_are_sanitized_and_saves_keep_other_fields() {
        let mut core = SettingsWriterCore::new(Settings {
            taskbar_pins: vec![
                String::from("  "),
                String::from(" notepad "),
                String::from("notepad"),
            ],
            ..Settings::default()
        });
        assert_eq!(core.latest.taskbar_pins, vec![String::from("notepad")]);

        let saved = core.apply(SettingsWrite::Save(Box::new(Settings {
            reduce_motion: true,
            ..Settings::default()
        })));
        assert!(saved.reduce_motion);
        assert_eq!(saved.taskbar_pins, vec![String::from("notepad")]);
        assert!(core.latest.reduce_motion);
    }

    #[test]
    fn saves_preserve_start_pins_and_preview_fields() {
        let mut core = SettingsWriterCore::new(Settings {
            taskbar_pins: vec![String::from("notepad")],
            start_pins: vec![
                String::from("  calc  "),
                String::from("calc"),
                String::new(),
                String::from("badid"),
            ],
            preview_enabled: true,
            preview_size_percent: 150,
            preview_middle_click_close: true,
            ..Settings::default()
        });
        assert_eq!(core.latest.start_pins, vec![String::from("calc")]);

        let stale = core.apply(SettingsWrite::Save(Box::new(Settings {
            taskbar_pins: Vec::new(),
            start_pins: vec![String::from("clobbered")],
            preview_enabled: false,
            preview_size_percent: 60,
            preview_middle_click_close: false,
            taskbar_search_affordance: openotch_shell::config::SearchAffordance::Hide,
            ..Settings::default()
        })));
        assert_eq!(
            stale.taskbar_pins,
            vec![String::from("notepad")],
            "a stale save never clobbers dock pins"
        );
        assert_eq!(
            stale.start_pins,
            vec![String::from("calc")],
            "a stale save never clobbers Start pins"
        );
        assert!(stale.preview_enabled, "preview enabled is preserved");
        assert_eq!(stale.preview_size_percent, 150, "preview size is preserved");
        assert!(
            stale.preview_middle_click_close,
            "preview middle-click close is preserved"
        );
        assert_eq!(
            stale.taskbar_search_affordance,
            openotch_shell::config::SearchAffordance::Hide,
            "ordinary settings-window fields still save"
        );

        let pinned = core.apply(SettingsWrite::Pins(vec![String::from("calc")]));
        assert_eq!(pinned.start_pins, vec![String::from("calc")]);
        assert_eq!(pinned.taskbar_pins, vec![String::from("calc")]);
        assert_eq!(pinned.preview_size_percent, 150);
    }

    #[test]
    fn start_pin_writes_persist_sanitized_lists_and_survive_saves_without_dock_crosstalk() {
        let mut core = SettingsWriterCore::new(Settings {
            taskbar_pins: vec![String::from("notepad")],
            ..Settings::default()
        });
        let pinned = core.apply(SettingsWrite::StartPins(vec![
            String::from("  calc  "),
            String::new(),
            String::from("calc"),
            String::from("bad\nid"),
        ]));
        assert_eq!(pinned.start_pins, vec![String::from("calc")]);
        assert_eq!(
            pinned.taskbar_pins,
            vec![String::from("notepad")],
            "a Start pin write never touches dock pins"
        );
        assert_eq!(core.latest.start_pins, vec![String::from("calc")]);

        let stale = core.apply(SettingsWrite::Save(Box::new(Settings {
            taskbar_pins: vec![String::from("clobbered")],
            start_pins: vec![String::from("clobbered")],
            ..Settings::default()
        })));
        assert_eq!(
            stale.start_pins,
            vec![String::from("calc")],
            "a stale save forces the latest Start pins"
        );
        assert_eq!(
            stale.taskbar_pins,
            vec![String::from("notepad")],
            "a stale save forces the latest dock pins"
        );

        let dock = core.apply(SettingsWrite::Pins(vec![String::from("terminal")]));
        assert_eq!(dock.taskbar_pins, vec![String::from("terminal")]);
        assert_eq!(
            dock.start_pins,
            vec![String::from("calc")],
            "a dock pin write never touches Start pins"
        );
        let cleared = core.apply(SettingsWrite::StartPins(Vec::new()));
        assert!(cleared.start_pins.is_empty());
        assert_eq!(cleared.taskbar_pins, vec![String::from("terminal")]);
    }

    #[test]
    fn preview_writes_update_latest_only_and_survive_other_writers() {
        use openotch_shell::taskbar::preview::PreviewSettings;
        let mut core = SettingsWriterCore::new(Settings {
            taskbar_pins: vec![String::from("notepad")],
            start_pins: vec![String::from("calc")],
            preview_enabled: true,
            preview_size_percent: 100,
            preview_middle_click_close: false,
            ..Settings::default()
        });
        let updated = core.apply(SettingsWrite::Preview(PreviewSettings {
            enabled: false,
            size_percent: 240,
            middle_click_close: true,
        }));
        assert!(!updated.preview_enabled);
        assert_eq!(updated.preview_size_percent, 200, "preview scale clamps");
        assert!(updated.preview_middle_click_close);
        assert_eq!(updated.taskbar_pins, vec![String::from("notepad")]);
        assert_eq!(updated.start_pins, vec![String::from("calc")]);

        let stale = core.apply(SettingsWrite::Save(Box::new(Settings {
            preview_enabled: true,
            preview_size_percent: 150,
            preview_middle_click_close: false,
            ..Settings::default()
        })));
        assert!(
            !stale.preview_enabled,
            "a stale save keeps latest preview enabled"
        );
        assert_eq!(stale.preview_size_percent, 200);
        assert!(stale.preview_middle_click_close);
        assert_eq!(stale.taskbar_pins, vec![String::from("notepad")]);
        assert_eq!(stale.start_pins, vec![String::from("calc")]);

        let pinned = core.apply(SettingsWrite::Pins(vec![String::from("terminal")]));
        assert_eq!(pinned.taskbar_pins, vec![String::from("terminal")]);
        assert_eq!(pinned.start_pins, vec![String::from("calc")]);
        assert_eq!(pinned.preview_size_percent, 200);
        assert!(!pinned.preview_enabled);

        let low = core.apply(SettingsWrite::Preview(PreviewSettings {
            enabled: true,
            size_percent: 5,
            middle_click_close: false,
        }));
        assert!(low.preview_enabled);
        assert_eq!(low.preview_size_percent, 60);
        assert!(!low.preview_middle_click_close);
    }

    #[test]
    fn initial_preview_size_is_clamped_and_start_pins_are_sanitized() {
        let core = SettingsWriterCore::new(Settings {
            preview_size_percent: 240,
            start_pins: vec![String::from("  "), String::from(" calc ")],
            ..Settings::default()
        });
        assert_eq!(core.latest.preview_size_percent, 200);
        assert_eq!(core.start_pins, vec![String::from("calc")]);
        let low = SettingsWriterCore::new(Settings {
            preview_size_percent: 1,
            ..Settings::default()
        });
        assert_eq!(low.preview_size_percent, 60);
    }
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

#[cfg(test)]
mod integration_tests {
    use std::path::PathBuf;
    use std::sync::atomic::Ordering;
    use std::sync::{Arc, Mutex};

    use super::{
        SETTINGS_VISIBILITY_HOOK, SHELF_DROP_BRIDGE, SHELF_DROP_SHUTDOWN_PENDING, SHELF_DROP_WAKER,
        after_settings_visibility_change, apply_shelf_drop_event, lock, persist_notch_edits,
        reservation_height, settings_memory_policy, shelf_drop_accepting, shelf_drop_should_start,
        shutdown_shelf_drop_bridge, sync_shelf_drop,
    };
    use crate::bar_set::BarPrefs;
    use openotch_platform::drop_bridge::ShelfDropEvent;
    use openotch_shell::config::DockSize;
    use openotch_shell::notch::ShelfSection;
    use openotch_shell::panel::links::SavedLink;
    use openotch_shell::{NotchState, PanelTab, Settings, Theme, Visibility};

    #[test]
    fn reservation_height_follows_dock_size_and_islands() {
        let mut prefs = BarPrefs {
            resolved: Theme::Ios,
            islands: true,
            dock_size: DockSize::Medium,
            ..BarPrefs::default()
        };
        let medium = reservation_height(&prefs);
        assert_eq!(medium, 56.0);
        prefs.dock_size = DockSize::Small;
        let small = reservation_height(&prefs);
        prefs.dock_size = DockSize::Large;
        let large = reservation_height(&prefs);
        assert!(small < medium, "small {small} < medium {medium}");
        assert!(medium < large, "medium {medium} < large {large}");

        for theme in [Theme::Ios, Theme::Material, Theme::Haze, Theme::Nthing] {
            let mut sized = BarPrefs {
                resolved: theme,
                islands: true,
                dock_size: DockSize::Small,
                ..BarPrefs::default()
            };
            let small = reservation_height(&sized);
            sized.dock_size = DockSize::Large;
            let large = reservation_height(&sized);
            assert!(small < large, "{theme:?}: {small} < {large}");
        }

        let legacy = BarPrefs {
            resolved: Theme::Material,
            islands: false,
            dock_size: DockSize::Small,
            ..BarPrefs::default()
        };
        let mut legacy_large = legacy;
        legacy_large.dock_size = DockSize::Large;
        assert_eq!(
            reservation_height(&legacy),
            reservation_height(&legacy_large),
            "the legacy Material bar keeps its fixed height"
        );
    }

    #[test]
    fn haze_reserves_the_same_bottom_strip_as_the_ios_islands() {
        for dock_size in [DockSize::Small, DockSize::Medium, DockSize::Large] {
            let ios = BarPrefs {
                resolved: Theme::Ios,
                islands: true,
                dock_size,
                ..BarPrefs::default()
            };
            for islands in [false, true] {
                let haze = BarPrefs {
                    resolved: Theme::Haze,
                    islands,
                    dock_size,
                    ..BarPrefs::default()
                };
                assert_eq!(
                    reservation_height(&haze),
                    reservation_height(&ios),
                    "Haze ({dock_size:?}, islands {islands}) reserves the same strip as iOS islands"
                );
            }
        }
    }

    #[test]
    fn notch_panel_edits_fold_into_settings_once() {
        let mut state = NotchState::default();
        let (tx, rx) = std::sync::mpsc::channel();
        state.settings_tx = Some(tx);
        assert!(
            !persist_notch_edits(&mut state),
            "clean state writes nothing"
        );
        assert!(state.add_timer_minutes(5));
        assert!(persist_notch_edits(&mut state));
        let sent: Settings = rx.try_recv().expect("timer edit persists");
        assert_eq!(sent.timer_duration_secs, 30 * 60);
        assert!(rx.try_recv().is_err(), "one write per edit batch");
        assert!(!persist_notch_edits(&mut state), "dirty flags are one-shot");

        assert!(state.set_links(vec![SavedLink {
            title: String::from("Docs"),
            url: String::from("https://example.com/"),
        }]));
        assert!(!state.take_links_dirty(), "restoring links is not an edit");
        assert!(state.add_link("https://example.org/", Some("Org")));
        assert!(persist_notch_edits(&mut state));
        let sent: Settings = rx.try_recv().expect("links edit persists");
        assert_eq!(sent.links.len(), 2);
        assert_eq!(sent.links[0].url, "https://example.org");

        let file =
            std::env::temp_dir().join(format!("openotch-shelf-test-{}.txt", std::process::id()));
        if std::fs::write(&file, b"shelf").is_ok() {
            assert_eq!(state.add_shelf_files(std::slice::from_ref(&file)), 1);
            assert!(persist_notch_edits(&mut state));
            let sent: Settings = rx.try_recv().expect("shelf edit persists");
            assert_eq!(sent.shelf_files, vec![file.clone()]);
            // Best-effort cleanup of the fixture file.
            let _ = std::fs::remove_file(&file);
        }
    }

    #[test]
    fn settings_window_policy_releases_gpu_when_closed() {
        assert!(settings_memory_policy().release_gpu_when_closed);
    }

    /// Create a uniquely named temporary drop fixture; `None` when writing fails.
    fn temp_drop_file(tag: &str, payload: &[u8]) -> Option<PathBuf> {
        let path =
            std::env::temp_dir().join(format!("openotch-drop-{tag}-{}.txt", std::process::id()));
        if std::fs::write(&path, payload).is_ok() {
            Some(path)
        } else {
            None
        }
    }

    #[test]
    fn shelf_drop_acceptance_is_always_on_for_the_live_notch() {
        let mut state = NotchState::default();
        assert!(shelf_drop_accepting(&state), "a collapsed notch accepts");
        for (visibility, panel, section) in [
            (Visibility::Collapsed, PanelTab::Shelf, ShelfSection::Files),
            (Visibility::Open, PanelTab::Shelf, ShelfSection::Files),
            (Visibility::Open, PanelTab::Shelf, ShelfSection::Clipboard),
            (Visibility::Open, PanelTab::Timer, ShelfSection::Files),
            (Visibility::Open, PanelTab::Media, ShelfSection::Clipboard),
            (Visibility::Collapsed, PanelTab::Links, ShelfSection::Files),
        ] {
            state.visibility = visibility;
            state.panel = panel;
            state.shelf_section = section;
            assert!(
                shelf_drop_accepting(&state),
                "{visibility:?} {panel:?} {section:?} keeps whole-notch drops accepting"
            );
        }
    }

    #[test]
    fn shelf_drop_bridge_fallback_start_only_skips_installed_or_failed_bridges() {
        assert!(!shelf_drop_should_start(true, false));
        assert!(!shelf_drop_should_start(true, true));
        assert!(!shelf_drop_should_start(false, true));
        assert!(shelf_drop_should_start(false, false));

        // Live launch creates the bridge eagerly with accepting=false; under
        // cfg(test) ensure_shelf_drop_bridge returns None, so sync never touches
        // OLE and leaves the bridge static unset on every surface.
        let mut state = NotchState::default();
        for (visibility, panel, section) in [
            (Visibility::Collapsed, PanelTab::Shelf, ShelfSection::Files),
            (Visibility::Open, PanelTab::Shelf, ShelfSection::Clipboard),
            (Visibility::Open, PanelTab::Timer, ShelfSection::Files),
            (Visibility::Open, PanelTab::Shelf, ShelfSection::Files),
        ] {
            state.visibility = visibility;
            state.panel = panel;
            state.shelf_section = section;
            assert!(shelf_drop_accepting(&state));
            assert!(!sync_shelf_drop(&mut state));
            assert!(
                SHELF_DROP_BRIDGE.get().is_none(),
                "no drop bridge is installed by sync under cfg(test)"
            );
        }
        assert!(
            SHELF_DROP_WAKER.get().is_none(),
            "tests install no live waker that could start the bridge"
        );
        assert!(
            SHELF_DROP_BRIDGE.get().is_none(),
            "unit tests never create the OLE bridge"
        );
    }

    #[test]
    fn shelf_drop_shutdown_without_a_bridge_is_a_no_op() {
        assert!(SHELF_DROP_BRIDGE.get().is_none());
        shutdown_shelf_drop_bridge();
        assert!(
            !SHELF_DROP_SHUTDOWN_PENDING.load(Ordering::Acquire),
            "no bridge means nothing to defer to the UI poll"
        );
        assert!(SHELF_DROP_BRIDGE.get().is_none());
    }

    #[test]
    fn shelf_drop_hover_opens_collapsed_notch_on_shelf_files() {
        let mut state = NotchState::default();
        assert_eq!(state.visibility, Visibility::Collapsed);
        state.panel = PanelTab::Timer;
        state.shelf_section = ShelfSection::Clipboard;
        assert!(apply_shelf_drop_event(
            &mut state,
            ShelfDropEvent::Hover(true)
        ));
        assert_eq!(state.visibility, Visibility::Open);
        assert!(
            state.transient_open,
            "Press opens transiently so pointer leave can collapse it"
        );
        assert_eq!(state.panel, PanelTab::Shelf);
        assert_eq!(state.shelf_section, ShelfSection::Files);
        assert!(state.shelf_hover);
        assert!(!apply_shelf_drop_event(
            &mut state,
            ShelfDropEvent::Hover(true)
        ));
        assert!(apply_shelf_drop_event(
            &mut state,
            ShelfDropEvent::Hover(false)
        ));
        assert!(!state.shelf_hover);
        assert!(!apply_shelf_drop_event(
            &mut state,
            ShelfDropEvent::Hover(false)
        ));
    }

    #[test]
    fn shelf_drop_hover_switches_any_open_tab_to_shelf_files() {
        for panel in [PanelTab::Media, PanelTab::Timer, PanelTab::Links] {
            let mut state = NotchState {
                visibility: Visibility::Open,
                panel,
                shelf_section: ShelfSection::Clipboard,
                ..Default::default()
            };
            assert!(apply_shelf_drop_event(
                &mut state,
                ShelfDropEvent::Hover(true)
            ));
            assert_eq!(state.visibility, Visibility::Open);
            assert_eq!(state.panel, PanelTab::Shelf);
            assert_eq!(state.shelf_section, ShelfSection::Files);
            assert!(state.shelf_hover);
        }

        let mut clipboard = NotchState {
            visibility: Visibility::Open,
            panel: PanelTab::Shelf,
            shelf_section: ShelfSection::Clipboard,
            ..Default::default()
        };
        assert!(apply_shelf_drop_event(
            &mut clipboard,
            ShelfDropEvent::Hover(true)
        ));
        assert_eq!(clipboard.panel, PanelTab::Shelf);
        assert_eq!(clipboard.shelf_section, ShelfSection::Files);
        assert!(clipboard.shelf_hover);
    }

    #[test]
    fn shelf_drop_events_accumulate_files_and_persist_both() {
        let Some(first) = temp_drop_file("sequence-one", b"first") else {
            return;
        };
        let Some(second) = temp_drop_file("sequence-two", b"second") else {
            let _ = std::fs::remove_file(&first);
            return;
        };
        let missing = first.with_extension("missing");

        let mut state = NotchState::default();
        let (tx, rx) = std::sync::mpsc::channel();
        state.settings_tx = Some(tx);
        assert!(apply_shelf_drop_event(
            &mut state,
            ShelfDropEvent::Hover(true)
        ));
        assert!(apply_shelf_drop_event(
            &mut state,
            ShelfDropEvent::Files(vec![first.clone()])
        ));
        assert!(!state.shelf_hover, "a dropped file clears hover");
        assert_eq!(state.shelf_files, vec![first.clone()]);
        assert!(state.shelf_dirty, "first drop marks the Shelf dirty");
        assert!(state.take_shelf_dirty());

        assert!(apply_shelf_drop_event(
            &mut state,
            ShelfDropEvent::Files(vec![second.clone()])
        ));
        assert_eq!(state.shelf_files, vec![first.clone(), second.clone()]);
        assert!(state.shelf_dirty, "second drop marks the Shelf dirty");
        assert!(persist_notch_edits(&mut state));
        let sent: Settings = rx.try_recv().expect("both drops persist");
        assert_eq!(sent.shelf_files, vec![first.clone(), second.clone()]);
        assert_eq!(
            state.settings.shelf_files,
            vec![first.clone(), second.clone()]
        );
        assert!(!state.shelf_dirty);

        assert!(
            !apply_shelf_drop_event(&mut state, ShelfDropEvent::Files(vec![first.clone()])),
            "a duplicate adds nothing"
        );
        assert!(
            !apply_shelf_drop_event(&mut state, ShelfDropEvent::Files(vec![missing])),
            "a missing path adds nothing"
        );
        assert!(!state.shelf_dirty, "rejected drops are not edits");
        assert!(rx.try_recv().is_err(), "rejected drops persist nothing");

        let _ = std::fs::remove_file(&first);
        let _ = std::fs::remove_file(&second);
    }

    #[test]
    fn shelf_drop_files_opens_shelf_files_from_collapsed_and_other_tabs() {
        let Some(first) = temp_drop_file("collapsed-drop", b"collapsed") else {
            return;
        };
        let Some(second) = temp_drop_file("other-tab-drop", b"other") else {
            let _ = std::fs::remove_file(&first);
            return;
        };

        let mut collapsed = NotchState {
            panel: PanelTab::Timer,
            shelf_section: ShelfSection::Clipboard,
            shelf_hover: true,
            ..Default::default()
        };
        assert!(apply_shelf_drop_event(
            &mut collapsed,
            ShelfDropEvent::Files(vec![first.clone()])
        ));
        assert_eq!(collapsed.visibility, Visibility::Open);
        assert_eq!(collapsed.panel, PanelTab::Shelf);
        assert_eq!(collapsed.shelf_section, ShelfSection::Files);
        assert!(!collapsed.shelf_hover);
        assert_eq!(collapsed.shelf_files, vec![first.clone()]);
        assert!(collapsed.take_shelf_dirty());

        let mut other_tab = NotchState {
            visibility: Visibility::Open,
            panel: PanelTab::Media,
            shelf_section: ShelfSection::Clipboard,
            ..Default::default()
        };
        assert!(apply_shelf_drop_event(
            &mut other_tab,
            ShelfDropEvent::Files(vec![second.clone()])
        ));
        assert_eq!(other_tab.visibility, Visibility::Open);
        assert_eq!(other_tab.panel, PanelTab::Shelf);
        assert_eq!(other_tab.shelf_section, ShelfSection::Files);
        assert!(!other_tab.shelf_hover);
        assert_eq!(other_tab.shelf_files, vec![second.clone()]);
        assert!(other_tab.take_shelf_dirty());

        let _ = std::fs::remove_file(&first);
        let _ = std::fs::remove_file(&second);
    }

    #[test]
    fn shelf_drop_files_event_respects_the_shelf_cap() {
        let dir = std::env::temp_dir().join(format!("openotch-drop-cap-{}", std::process::id()));
        if std::fs::create_dir_all(&dir).is_err() {
            return;
        }
        let max = openotch_shell::panel::shelf::MAX_SHELF_FILES;
        let mut files = Vec::with_capacity(max + 2);
        for index in 0..(max + 2) {
            let path = dir.join(format!("cap-{index}.txt"));
            if std::fs::write(&path, [index as u8]).is_err() {
                let _ = std::fs::remove_dir_all(&dir);
                return;
            }
            files.push(path);
        }
        let Some(extra) = files.pop() else {
            let _ = std::fs::remove_dir_all(&dir);
            return;
        };
        let mut state = NotchState {
            visibility: Visibility::Open,
            panel: PanelTab::Shelf,
            shelf_section: ShelfSection::Files,
            ..Default::default()
        };
        assert!(apply_shelf_drop_event(
            &mut state,
            ShelfDropEvent::Files(files.clone())
        ));
        assert_eq!(state.shelf_files.len(), max);
        assert_eq!(state.shelf_files, files[..max].to_vec());
        let _ = state.take_shelf_dirty();
        assert!(
            !apply_shelf_drop_event(&mut state, ShelfDropEvent::Files(vec![extra])),
            "a full shelf rejects another file"
        );
        assert_eq!(state.shelf_files.len(), max);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_visibility_change_reaches_the_registered_hook() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let seen_hook = Arc::clone(&seen);
        let installed = SETTINGS_VISIBILITY_HOOK.set(Arc::new(move |visible| {
            lock(&seen_hook).push(visible);
        }));
        assert!(installed.is_ok(), "single live visibility hook");
        after_settings_visibility_change(true);
        after_settings_visibility_change(false);
        assert_eq!(*lock(&seen), vec![true, false]);
    }
}
