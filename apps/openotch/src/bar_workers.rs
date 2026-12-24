//! The bar-only workers and shared-channel adoption for the live bar.
//!
//! Shared services (taskbar apps, media, audio, brightness, radios,
//! notifications, catalog and recent) run once in `crate::live_services` and
//! hand their sender clones to `BarWorkers::start`; this module starts only
//! the bar-scoped workers (shell actions, power, network, Wi-Fi, Bluetooth,
//! tray overflow and app-menu events) and the pin pipelines.
//!
//! One worker thread drains Start, Search, context-menu and footer actions.
//! The settings window is never created here: the worker only sets a
//! thread-safe request and wakes the overlays so the UI poll opens the host
//! opener on the UI thread. Account settings and the personal folder use the
//! platform Shell helpers, which run on this worker thread and never on the UI
//! thread. Tests drive the same loop through a fake backend that records each
//! action without touching the OS.

use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex};

use openotch_platform::audio::AudioCommand;
#[cfg(not(test))]
use openotch_platform::bluetooth::BluetoothService;
use openotch_platform::bluetooth::{BluetoothCommand, BluetoothSnapshot};
use openotch_platform::brightness::BrightnessCommand;
use openotch_platform::clipboard::ClipboardWrite;
use openotch_platform::focus::FocusCommand;
use openotch_platform::media::MediaCommand;
#[cfg(not(test))]
use openotch_platform::network::NetworkService;
use openotch_platform::network::{NetworkCommand, NetworkSnapshot};
use openotch_platform::notifications::NotificationCommand;
#[cfg(not(test))]
use openotch_platform::power::PowerService;
use openotch_platform::power::{PowerAction, PowerResult};
use openotch_platform::radios::RadioCommand;
use openotch_platform::recent::RecentCommand;
use openotch_platform::search::{SearchActionCommand, SearchCommand};
#[cfg(not(test))]
use openotch_platform::taskbar::AppMenuService;
use openotch_platform::taskbar::{self, AppMenuCommand, AppMenuEvent, AppsCommand, CatalogCommand};
#[cfg(not(test))]
use openotch_platform::tray_overflow::TrayOverflowService;
use openotch_platform::tray_overflow::{TrayOverflowCommand, TrayOverflowEvent};
#[cfg(not(test))]
use openotch_platform::wifi::WifiService;
use openotch_platform::wifi::{WifiCommand, WifiSnapshot};
use openotch_shell::config::sanitize_taskbar_pins;
use openotch_shell::search::{QueryIds, SearchOverlayCommand};
use openotch_shell::taskbar as bar;

use crate::bar_set::{PinsSink, StartPinsSink, SurfaceEntry, lock, request_settings_poll};
use crate::live_services::LiveServiceChannels;
use crate::search_host::{AtomicSearchAffordance, AtomicSearchEngine, SearchHost};

/// The command channels one surface shares with its siblings.
#[derive(Clone)]
pub(crate) struct BarWorkers {
    pub(crate) apps_tx: Option<SyncSender<AppsCommand>>,
    pub(crate) catalog_tx: Option<SyncSender<CatalogCommand>>,
    pub(crate) icon_book: bar::SharedAppIconBook,
    pub(crate) recent_tx: Option<SyncSender<RecentCommand>>,
    pub(crate) pins: Option<Sender<Vec<String>>>,
    pub(crate) pin_values: Arc<Mutex<Vec<String>>>,
    pub(crate) start_pins_tx: Option<Sender<Vec<String>>>,
    pub(crate) start_pin_values: Arc<Mutex<Vec<String>>>,
    pub(crate) shell_tx: Sender<bar::ShellAction>,
    pub(crate) audio_tx: Option<Sender<AudioCommand>>,
    pub(crate) radios_tx: Option<Sender<RadioCommand>>,
    pub(crate) notifications_tx: Option<Sender<NotificationCommand>>,
    pub(crate) brightness_tx: Option<Sender<BrightnessCommand>>,
    pub(crate) media_tx: Option<Sender<MediaCommand>>,
    pub(crate) network_tx: Option<Sender<NetworkCommand>>,
    pub(crate) wifi_tx: Option<Sender<WifiCommand>>,
    pub(crate) bluetooth_tx: Option<Sender<BluetoothCommand>>,
    pub(crate) tray_overflow_tx: Option<Sender<TrayOverflowCommand>>,
    pub(crate) power_tx: Option<Sender<PowerAction>>,
    pub(crate) focus_tx: Option<Sender<FocusCommand>>,
    pub(crate) search_tx: Option<Sender<SearchCommand>>,
    pub(crate) search_action_tx: Option<SyncSender<SearchActionCommand>>,
    pub(crate) search_overlay_tx: Option<Sender<SearchOverlayCommand>>,
    pub(crate) query_ids: Option<QueryIds>,
    pub(crate) search_engine: Arc<AtomicSearchEngine>,
    pub(crate) search_affordance: Arc<AtomicSearchAffordance>,
    pub(crate) clipboard_tx: Option<Sender<ClipboardWrite>>,
    pub(crate) preview_host_tx: Option<SyncSender<openotch_platform::preview::PreviewCommand>>,
    pub(crate) preview_overlay: Option<Arc<dyn bar::preview::PreviewOverlayController>>,
    pub(crate) app_menu_tx: Option<SyncSender<AppMenuCommand>>,
}

impl BarWorkers {
    /// Point the worker channels at the live search host after startup.
    ///
    /// Catalog refresh is already installed by the shared service stack, so
    /// the bar only copies the search channels and shared icon book.
    pub(crate) fn install_search_host(&mut self, host: &SearchHost) {
        self.search_tx = host.search_tx.clone();
        self.search_action_tx = host.action_tx.clone();
        self.search_overlay_tx = host.overlay_tx.clone();
        self.query_ids = host.query_ids.clone();
        self.search_engine = Arc::clone(&host.search_engine);
        self.search_affordance = Arc::clone(&host.search_affordance);
        self.focus_tx = host.focus_tx.clone();
        self.icon_book = Arc::clone(&host.icon_book);
    }

    /// Install the live preview host channel and Rune overlay controller.
    pub(crate) fn install_preview_host(
        &mut self,
        tx: Option<SyncSender<openotch_platform::preview::PreviewCommand>>,
        overlay: Option<Arc<dyn bar::preview::PreviewOverlayController>>,
    ) {
        self.preview_host_tx = tx;
        self.preview_overlay = overlay;
    }

    /// Start the bar-only workers and adopt the process-wide shared channels.
    ///
    /// Shared services (apps, catalog, recent, audio, radios, notifications,
    /// brightness, media) are owned by the live service stack; `services`
    /// supplies their sender clones so a bar toggle never restarts or
    /// duplicates one. The bar-only services start here and stop when the bar
    /// closes. Tests pass `None` or fake channels and start no OS worker.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn start(
        surfaces: Arc<Mutex<Vec<SurfaceEntry>>>,
        pin_values: Arc<Mutex<Vec<String>>>,
        pins_tx: Sender<Vec<String>>,
        start_pin_values: Arc<Mutex<Vec<String>>>,
        start_pins_tx: Sender<Vec<String>>,
        clipboard_tx: Option<Sender<ClipboardWrite>>,
        search_host: SearchHost,
        services: Option<LiveServiceChannels>,
    ) -> Self {
        let (shell_tx, shell_rx) = mpsc::channel();
        #[cfg(not(test))]
        spawn_shell_worker(shell_rx, Arc::clone(&surfaces));
        #[cfg(test)]
        let _ = shell_rx;
        let services = services.unwrap_or_default();
        let (
            apps_tx,
            catalog_tx,
            recent_tx,
            audio_tx,
            radios_tx,
            notifications_tx,
            brightness_tx,
            media_tx,
        ) = (
            services.apps_tx,
            services.catalog_tx,
            services.recent_tx,
            services.audio_tx,
            services.radios_tx,
            services.notifications_tx,
            services.brightness_tx,
            services.media_tx,
        );
        // Unit tests install fake power channels on primary surfaces, so the
        // live power worker never spawns from the test binary.
        #[cfg(not(test))]
        let (power_tx, power_rx) = match PowerService::start() {
            Ok((tx, rx)) => (Some(tx), Some(rx)),
            Err(error) => {
                eprintln!("openotch: bar power worker unavailable: {error}");
                (None, None)
            }
        };
        #[cfg(test)]
        let (power_tx, power_rx): (
            Option<Sender<PowerAction>>,
            Option<Receiver<PowerResult>>,
        ) = (None, None);
        if let Some(results) = power_rx {
            spawn_tray_fanout(
                "openotch-bar-power",
                results,
                Arc::clone(&surfaces),
                |state: &mut bar::BarState, result: PowerResult| {
                    state.apply_power_result(result);
                },
            );
        }
        // Unit tests install fake network channels on primary surfaces, so the
        // live Ethernet worker never spawns from the test binary.
        #[cfg(not(test))]
        let (network_tx, network_rx) = match NetworkService::start() {
            Ok((tx, rx)) => (Some(tx), Some(rx)),
            Err(error) => {
                eprintln!("openotch: bar network worker unavailable: {error}");
                (None, None)
            }
        };
        #[cfg(test)]
        let (network_tx, network_rx): (
            Option<Sender<NetworkCommand>>,
            Option<Receiver<NetworkSnapshot>>,
        ) = (None, None);
        if let Some(snapshots) = network_rx {
            spawn_tray_fanout(
                "openotch-bar-network",
                snapshots,
                Arc::clone(&surfaces),
                |state: &mut bar::BarState, snapshot: NetworkSnapshot| {
                    state.tray.network = snapshot;
                },
            );
        }
        // Unit tests install fake Wi-Fi channels on primary surfaces, so the
        // live WLAN worker never spawns from the test binary.
        #[cfg(not(test))]
        let (wifi_tx, wifi_rx) = match WifiService::start() {
            Ok((tx, rx)) => (Some(tx), Some(rx)),
            Err(error) => {
                eprintln!("openotch: bar Wi-Fi worker unavailable: {error}");
                (None, None)
            }
        };
        #[cfg(test)]
        let (wifi_tx, wifi_rx): (
            Option<Sender<WifiCommand>>,
            Option<Receiver<WifiSnapshot>>,
        ) = (None, None);
        if let Some(snapshots) = wifi_rx {
            spawn_tray_fanout(
                "openotch-bar-wifi",
                snapshots,
                Arc::clone(&surfaces),
                |state: &mut bar::BarState, snapshot: WifiSnapshot| {
                    let _ = state.apply_wifi_snapshot(snapshot);
                },
            );
        }
        // Unit tests install fake Bluetooth channels on primary surfaces, so
        // the live WinRT Bluetooth worker never spawns from the test binary.
        #[cfg(not(test))]
        let (bluetooth_tx, bluetooth_rx) = match BluetoothService::start() {
            Ok((tx, rx)) => (Some(tx), Some(rx)),
            Err(error) => {
                eprintln!("openotch: bar Bluetooth worker unavailable: {error}");
                (None, None)
            }
        };
        #[cfg(test)]
        let (bluetooth_tx, bluetooth_rx): (
            Option<Sender<BluetoothCommand>>,
            Option<Receiver<BluetoothSnapshot>>,
        ) = (None, None);
        if let Some(snapshots) = bluetooth_rx {
            spawn_tray_fanout(
                "openotch-bar-bluetooth",
                snapshots,
                Arc::clone(&surfaces),
                |state: &mut bar::BarState, snapshot: BluetoothSnapshot| {
                    let _ = state.apply_bluetooth_snapshot(snapshot);
                },
            );
        }
        // Unit tests install fake tray-overflow channels on primary surfaces,
        // so the live UI Automation probe never runs from the test binary.
        #[cfg(not(test))]
        let (tray_overflow_tx, tray_overflow_rx) = match TrayOverflowService::start() {
            Ok((tx, rx)) => (Some(tx), Some(rx)),
            Err(error) => {
                eprintln!("openotch: bar tray-overflow worker unavailable: {error}");
                (None, None)
            }
        };
        #[cfg(test)]
        let (tray_overflow_tx, tray_overflow_rx): (
            Option<Sender<TrayOverflowCommand>>,
            Option<Receiver<TrayOverflowEvent>>,
        ) = (None, None);
        if let Some(events) = tray_overflow_rx {
            spawn_tray_fanout(
                "openotch-bar-tray-overflow",
                events,
                Arc::clone(&surfaces),
                |state: &mut bar::BarState, event: TrayOverflowEvent| {
                    state.apply_tray_overflow_event(event);
                },
            );
        }
        // Unit tests install fake app-menu channels on surfaces, so the live
        // app-menu worker never spawns from the test binary.
        #[cfg(not(test))]
        let (app_menu_tx, app_menu_rx) = match AppMenuService::start() {
            Ok((tx, rx)) => (Some(tx), Some(rx)),
            Err(error) => {
                eprintln!("openotch: bar app-menu worker unavailable: {error}");
                (None, None)
            }
        };
        #[cfg(test)]
        let (app_menu_tx, app_menu_rx): (
            Option<SyncSender<AppMenuCommand>>,
            Option<Receiver<AppMenuEvent>>,
        ) = (None, None);
        if let Some(events) = app_menu_rx {
            spawn_app_menu_fanout(events, Arc::clone(&surfaces));
        }
        // The shared FocusService is started once by the search host at
        // launch; tests install fake channels on surfaces and never start it.
        let focus_tx = search_host.focus_tx.clone();
        Self {
            apps_tx,
            catalog_tx,
            icon_book: Arc::clone(&search_host.icon_book),
            recent_tx,
            pins: Some(pins_tx),
            pin_values,
            start_pins_tx: Some(start_pins_tx),
            start_pin_values,
            shell_tx,
            audio_tx,
            radios_tx,
            notifications_tx,
            brightness_tx,
            media_tx,
            network_tx,
            wifi_tx,
            bluetooth_tx,
            tray_overflow_tx,
            power_tx,
            focus_tx,
            search_tx: search_host.search_tx,
            search_action_tx: search_host.action_tx,
            search_overlay_tx: search_host.overlay_tx,
            query_ids: search_host.query_ids,
            search_engine: search_host.search_engine,
            search_affordance: search_host.search_affordance,
            clipboard_tx,
            preview_host_tx: None,
            preview_overlay: None,
            app_menu_tx,
        }
    }
}

/// Apply preview settings to every live surface from the UI thread.
///
/// The R12b stage has no live preview host worker yet: this only updates each
/// bar surface's pure preview settings and re-layout/hide policy.
pub(crate) fn apply_preview_settings(
    surfaces: &Mutex<Vec<SurfaceEntry>>,
    settings: openotch_shell::taskbar::preview::PreviewSettings,
) {
    let entries = lock(surfaces);
    for entry in entries.iter() {
        entry.update_state(Box::new(move |state| {
            let _ = bar::preview::apply_settings(state, settings, 0);
        }));
    }
}

/// Forward surface pin updates from the unbounded UI sender into the bounded
/// worker queue; the relay blocks on the worker, never on the UI thread.
pub(crate) fn spawn_pins_relay(updates: Receiver<Vec<String>>, worker: SyncSender<Vec<String>>) {
    let spawned = std::thread::Builder::new()
        .name(String::from("openotch-bar-pins-queue"))
        .spawn(move || {
            for update in updates {
                if worker.send(update).is_err() {
                    break;
                }
            }
        });
    if let Err(error) = spawned {
        eprintln!("openotch: bar pin queue unavailable: {error}");
    }
}

/// Apply pin-list updates from every surface and persist the sanitized list.
///
/// The worker owns the shared pin value so the next surface starts from the
/// latest list, forwards the list to the settings sink once, and updates every
/// open surface's [`bar::BarApps::set_pins`].
pub(crate) fn spawn_pins_worker(
    updates: Receiver<Vec<String>>,
    surfaces: Arc<Mutex<Vec<SurfaceEntry>>>,
    pins: Arc<Mutex<Vec<String>>>,
    persist: Option<PinsSink>,
) {
    let spawned = std::thread::Builder::new()
        .name(String::from("openotch-bar-pins"))
        .spawn(move || {
            for update in updates {
                let clean = sanitize_taskbar_pins(&update);
                *lock(&pins) = clean.clone();
                if let Some(persist) = &persist {
                    persist(&clean);
                }
                for entry in lock(&surfaces).iter() {
                    let pins = clean.clone();
                    entry.surface.update_state(Box::new(move |state| {
                        state.apps.set_pins(&pins);
                        state.sync_search_pins(&pins);
                    }));
                }
            }
        });
    if let Err(error) = spawned {
        eprintln!("openotch: bar pin worker unavailable: {error}");
    }
}

/// Apply Start pin-list updates from every surface and persist the sanitized list.
///
/// Parallel to the dock pin worker but with its own shared list, settings
/// variant and surface field, so the two persisted lists never cross-talk.
pub(crate) fn spawn_start_pins_worker(
    updates: Receiver<Vec<String>>,
    surfaces: Arc<Mutex<Vec<SurfaceEntry>>>,
    start_pins: Arc<Mutex<Vec<String>>>,
    persist: Option<StartPinsSink>,
) {
    let spawned = std::thread::Builder::new()
        .name(String::from("openotch-bar-start-pins"))
        .spawn(move || {
            for update in updates {
                let clean = sanitize_taskbar_pins(&update);
                *lock(&start_pins) = clean.clone();
                if let Some(persist) = &persist {
                    persist(&clean);
                }
                for entry in lock(&surfaces).iter() {
                    let pins = clean.clone();
                    entry.surface.update_state(Box::new(move |state| {
                        state.sync_start_pins(&pins);
                    }));
                }
            }
        });
    if let Err(error) = spawned {
        eprintln!("openotch: bar Start pin worker unavailable: {error}");
    }
}

/// Deliver app-menu worker events (jump lists and action results) to every
/// open bar surface; each surface ignores events for its closed menus.
fn spawn_app_menu_fanout(events: Receiver<AppMenuEvent>, surfaces: Arc<Mutex<Vec<SurfaceEntry>>>) {
    let spawned = std::thread::Builder::new()
        .name(String::from("openotch-bar-app-menu"))
        .spawn(move || {
            for event in events {
                for entry in lock(&surfaces).iter() {
                    let event = event.clone();
                    entry.update_state(Box::new(move |state| {
                        // update_state marks the overlay dirty itself; the
                        // event's own changed flag is not needed here.
                        let _ = state.apply_app_menu_event(event);
                    }));
                }
            }
        });
    if let Err(error) = spawned {
        eprintln!("openotch: bar app-menu events unavailable: {error}");
    }
}

/// One read-only tray snapshot fan-out to the primary surface only.
pub(crate) fn spawn_tray_fanout<T, F>(
    name: &'static str,
    snapshots: Receiver<T>,
    surfaces: Arc<Mutex<Vec<SurfaceEntry>>>,
    apply: F,
) where
    T: Clone + Send + 'static,
    F: Fn(&mut bar::BarState, T) + Send + Sync + 'static,
{
    let apply = Arc::new(apply);
    let spawned = std::thread::Builder::new()
        .name(String::from(name))
        .spawn(move || {
            for snapshot in snapshots {
                for entry in lock(&surfaces).iter().filter(|entry| entry.primary) {
                    let apply = Arc::clone(&apply);
                    let snapshot = snapshot.clone();
                    entry
                        .surface
                        .update_state(Box::new(move |state| apply(state, snapshot)));
                }
            }
        });
    if let Err(error) = spawned {
        eprintln!("openotch: {name} unavailable: {error}");
    }
}

/// The native shell operations the worker can perform.
trait ShellBackend: Send {
    /// Mark one settings-window request pending and wake every overlay.
    fn request_settings_window(&mut self, surfaces: &Mutex<Vec<SurfaceEntry>>);
    /// Open the Windows Start menu.
    fn open_start(&mut self) -> Result<(), String>;
    /// Open Windows Search.
    fn open_search(&mut self) -> Result<(), String>;
    /// Open Windows Search and type the query.
    fn open_search_with_text(&mut self, text: &str) -> Result<(), String>;
    /// Open Task Manager.
    fn open_task_manager(&mut self) -> Result<(), String>;
    /// Open the taskbar settings page.
    fn open_taskbar_settings(&mut self) -> Result<(), String>;
    /// Open the Windows Settings home page.
    fn open_windows_settings(&mut self) -> Result<(), String>;
    /// Open Windows Quick Settings.
    fn open_quick_settings(&mut self) -> Result<(), String>;
    /// Open the Windows notification centre.
    fn open_notification_center(&mut self) -> Result<(), String>;
    /// Show the desktop.
    fn show_desktop(&mut self) -> Result<(), String>;
    /// Open Windows Settings' account page.
    fn open_account_settings(&mut self) -> Result<(), String>;
    /// Open Windows Settings' Wi-Fi page.
    fn open_wifi_settings(&mut self) -> Result<(), String>;
    /// Open Windows Settings' Bluetooth page.
    fn open_bluetooth_settings(&mut self) -> Result<(), String>;
    /// Open the Windows Cast surface with Win+K.
    fn open_cast(&mut self) -> Result<(), String>;
    /// Open Windows Settings' Accessibility page.
    fn open_accessibility_settings(&mut self) -> Result<(), String>;
    /// Open Windows Settings' Night light page.
    fn open_night_light_settings(&mut self) -> Result<(), String>;
    /// Open Windows Settings' Location privacy page.
    fn open_location_privacy_settings(&mut self) -> Result<(), String>;
    /// Open the user's profile folder in Explorer.
    fn open_personal_folder(&mut self) -> Result<(), String>;
}

/// The URI that opens the Windows Settings home page.
const WINDOWS_SETTINGS_URI: &str = "ms-settings:";

/// Build the Explorer command that opens one `ms-settings:` page on a worker.
fn settings_uri_command(uri: &str) -> Command {
    let mut command = Command::new("explorer.exe");
    command.arg(uri);
    command
}

/// The production backend: platform Shell helpers and child processes.
struct RealShellBackend;

impl ShellBackend for RealShellBackend {
    fn request_settings_window(&mut self, surfaces: &Mutex<Vec<SurfaceEntry>>) {
        wake_settings_poll(surfaces);
    }

    fn open_start(&mut self) -> Result<(), String> {
        taskbar::open_start_menu().map_err(|error| error.to_string())
    }

    fn open_search(&mut self) -> Result<(), String> {
        taskbar::open_search().map_err(|error| error.to_string())
    }

    fn open_search_with_text(&mut self, text: &str) -> Result<(), String> {
        taskbar::open_search_with_text(text).map_err(|error| error.to_string())
    }

    fn open_task_manager(&mut self) -> Result<(), String> {
        Command::new("taskmgr.exe")
            .spawn()
            .map(|_| ())
            .map_err(|error| error.to_string())
    }

    fn open_taskbar_settings(&mut self) -> Result<(), String> {
        Command::new("explorer.exe")
            .arg("ms-settings:taskbar")
            .spawn()
            .map(|_| ())
            .map_err(|error| error.to_string())
    }

    fn open_windows_settings(&mut self) -> Result<(), String> {
        settings_uri_command(WINDOWS_SETTINGS_URI)
            .spawn()
            .map(|_| ())
            .map_err(|error| error.to_string())
    }

    fn open_quick_settings(&mut self) -> Result<(), String> {
        taskbar::open_quick_settings().map_err(|error| error.to_string())
    }

    fn open_notification_center(&mut self) -> Result<(), String> {
        taskbar::open_notification_center().map_err(|error| error.to_string())
    }

    fn show_desktop(&mut self) -> Result<(), String> {
        taskbar::show_desktop().map_err(|error| error.to_string())
    }

    fn open_account_settings(&mut self) -> Result<(), String> {
        taskbar::open_account_settings().map_err(|error| error.to_string())
    }

    fn open_wifi_settings(&mut self) -> Result<(), String> {
        taskbar::open_wifi_settings().map_err(|error| error.to_string())
    }

    fn open_bluetooth_settings(&mut self) -> Result<(), String> {
        taskbar::open_bluetooth_settings().map_err(|error| error.to_string())
    }

    fn open_cast(&mut self) -> Result<(), String> {
        taskbar::open_cast().map_err(|error| error.to_string())
    }

    fn open_accessibility_settings(&mut self) -> Result<(), String> {
        taskbar::open_accessibility_settings().map_err(|error| error.to_string())
    }

    fn open_night_light_settings(&mut self) -> Result<(), String> {
        taskbar::open_night_light_settings().map_err(|error| error.to_string())
    }

    fn open_location_privacy_settings(&mut self) -> Result<(), String> {
        taskbar::open_location_privacy_settings().map_err(|error| error.to_string())
    }

    fn open_personal_folder(&mut self) -> Result<(), String> {
        taskbar::open_personal_folder().map_err(|error| error.to_string())
    }
}

/// Signal a pending settings request and wake every bar poll to drain it.
///
/// `OverlayHandle::update` marks the overlay dirty even when the state closure
/// changes nothing, so the next UI frame runs the bar poll. Every surface is
/// woken because a single-surface bar can live on a non-primary display; with
/// no surface open there is nothing to show, so no stale request is left.
fn wake_settings_poll(surfaces: &Mutex<Vec<SurfaceEntry>>) {
    let entries = lock(surfaces);
    if entries.is_empty() {
        return;
    }
    request_settings_poll();
    for entry in entries.iter() {
        entry.update_state(Box::new(|_state| {}));
    }
}

/// Run one action through a backend, log a failure at the worker boundary and
/// surface an honest notice on every open bar surface.
fn dispatch<B: ShellBackend>(
    action: bar::ShellAction,
    surfaces: &Mutex<Vec<SurfaceEntry>>,
    backend: &mut B,
) {
    let result: Result<(), String> = match action {
        bar::ShellAction::OpenSettings => {
            // The worker never creates a window: it sets the thread-safe
            // request and wakes the overlays so the UI poll opens the host
            // opener on the UI thread.
            backend.request_settings_window(surfaces);
            Ok(())
        }
        bar::ShellAction::Start => backend.open_start(),
        bar::ShellAction::Search => backend.open_search(),
        bar::ShellAction::SearchText(text) => backend.open_search_with_text(&text),
        bar::ShellAction::TaskManager => backend.open_task_manager(),
        bar::ShellAction::TaskbarSettings => backend.open_taskbar_settings(),
        bar::ShellAction::WindowsSettings => backend.open_windows_settings(),
        bar::ShellAction::QuickSettings => backend.open_quick_settings(),
        bar::ShellAction::NotificationCenter => backend.open_notification_center(),
        bar::ShellAction::ShowDesktop => backend.show_desktop(),
        bar::ShellAction::AccountSettings => backend.open_account_settings(),
        bar::ShellAction::WifiSettings => backend.open_wifi_settings(),
        bar::ShellAction::BluetoothSettings => backend.open_bluetooth_settings(),
        bar::ShellAction::Cast => backend.open_cast(),
        bar::ShellAction::AccessibilitySettings => backend.open_accessibility_settings(),
        bar::ShellAction::NightLightSettings => backend.open_night_light_settings(),
        bar::ShellAction::LocationPrivacySettings => backend.open_location_privacy_settings(),
        bar::ShellAction::PersonalFolder => backend.open_personal_folder(),
    };
    if let Err(error) = result {
        eprintln!("openotch: could not open the native shell surface: {error}");
        let notice = format!("The native shell action failed: {error}");
        for entry in lock(surfaces).iter() {
            let notice = notice.clone();
            entry.update_state(Box::new(move |state| {
                state.notice = Some(notice);
            }));
        }
    }
}

/// Run Start, Search, account and context-menu actions on one worker.
#[cfg_attr(test, expect(dead_code, reason = "tests never start OS shell workers"))]
pub(crate) fn spawn_shell_worker(
    actions: Receiver<bar::ShellAction>,
    surfaces: Arc<Mutex<Vec<SurfaceEntry>>>,
) {
    let spawned = std::thread::Builder::new()
        .name(String::from("openotch-bar-shell"))
        .spawn(move || {
            let mut backend = RealShellBackend;
            for action in actions {
                dispatch(action, &surfaces, &mut backend);
            }
        });
    if let Err(error) = spawned {
        eprintln!("openotch: bar shell thread unavailable: {error}");
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;
    use crate::live_services::{LiveServiceChannels, LiveServices};

    #[derive(Debug, PartialEq, Eq)]
    enum Recorded {
        SettingsWindow,
        Start,
        Search,
        SearchText(String),
        TaskManager,
        TaskbarSettings,
        WindowsSettings(String),
        QuickSettings,
        NotificationCenter,
        ShowDesktop,
        AccountSettings,
        WifiSettings,
        BluetoothSettings,
        Cast,
        AccessibilitySettings,
        NightLightSettings,
        LocationPrivacySettings,
        PersonalFolder,
    }

    struct FakeShellBackend {
        recorded: mpsc::Sender<Recorded>,
        fail: Option<String>,
    }

    impl ShellBackend for FakeShellBackend {
        fn request_settings_window(&mut self, _surfaces: &Mutex<Vec<SurfaceEntry>>) {
            let _ = self.recorded.send(Recorded::SettingsWindow);
        }

        fn open_start(&mut self) -> Result<(), String> {
            self.record(Recorded::Start)
        }

        fn open_search(&mut self) -> Result<(), String> {
            self.record(Recorded::Search)
        }

        fn open_search_with_text(&mut self, text: &str) -> Result<(), String> {
            self.record(Recorded::SearchText(text.to_owned()))
        }

        fn open_task_manager(&mut self) -> Result<(), String> {
            self.record(Recorded::TaskManager)
        }

        fn open_taskbar_settings(&mut self) -> Result<(), String> {
            self.record(Recorded::TaskbarSettings)
        }

        fn open_windows_settings(&mut self) -> Result<(), String> {
            let command = super::settings_uri_command(super::WINDOWS_SETTINGS_URI);
            let uri = command
                .get_args()
                .next()
                .and_then(|arg| arg.to_str())
                .unwrap_or_default()
                .to_owned();
            self.record(Recorded::WindowsSettings(uri))
        }

        fn open_quick_settings(&mut self) -> Result<(), String> {
            self.record(Recorded::QuickSettings)
        }

        fn open_notification_center(&mut self) -> Result<(), String> {
            self.record(Recorded::NotificationCenter)
        }

        fn show_desktop(&mut self) -> Result<(), String> {
            self.record(Recorded::ShowDesktop)
        }

        fn open_account_settings(&mut self) -> Result<(), String> {
            self.record(Recorded::AccountSettings)
        }

        fn open_wifi_settings(&mut self) -> Result<(), String> {
            self.record(Recorded::WifiSettings)
        }

        fn open_bluetooth_settings(&mut self) -> Result<(), String> {
            self.record(Recorded::BluetoothSettings)
        }

        fn open_cast(&mut self) -> Result<(), String> {
            self.record(Recorded::Cast)
        }

        fn open_accessibility_settings(&mut self) -> Result<(), String> {
            self.record(Recorded::AccessibilitySettings)
        }

        fn open_night_light_settings(&mut self) -> Result<(), String> {
            self.record(Recorded::NightLightSettings)
        }

        fn open_location_privacy_settings(&mut self) -> Result<(), String> {
            self.record(Recorded::LocationPrivacySettings)
        }

        fn open_personal_folder(&mut self) -> Result<(), String> {
            self.record(Recorded::PersonalFolder)
        }
    }

    impl FakeShellBackend {
        fn record(&self, action: Recorded) -> Result<(), String> {
            let _ = self.recorded.send(action);
            match &self.fail {
                Some(reason) => Err(reason.clone()),
                None => Ok(()),
            }
        }
    }

    #[test]
    fn install_search_host_publishes_catalog_refresh_on_a_fake_channel() {
        let (catalog_tx, catalog_rx) = mpsc::sync_channel(4);
        let services = LiveServices::with_channels(LiveServiceChannels {
            catalog_tx: Some(catalog_tx),
            ..LiveServiceChannels::default()
        });
        let host = SearchHost::default();
        services.install_search_host(&host);
        assert_eq!(
            catalog_rx.try_recv(),
            Ok(CatalogCommand::Refresh),
            "the launch refresh seeds the corpus through the installed sender"
        );
        assert!(catalog_rx.try_recv().is_err());
        assert!(
            host.catalog_refresh.refresh(),
            "a later uninstall refresh reuses the same worker sender"
        );
        assert_eq!(catalog_rx.try_recv(), Ok(CatalogCommand::Refresh));
        assert!(catalog_rx.try_recv().is_err());

        let empty = LiveServices::with_channels(LiveServiceChannels::default());
        let host = SearchHost::default();
        empty.install_search_host(&host);
        assert!(
            !host.catalog_refresh.refresh(),
            "a stack without a catalog worker leaves refresh unavailable"
        );
    }

    #[test]
    fn fake_shell_channel_routes_account_settings_and_personal_folder() {
        let (seen_tx, seen_rx) = mpsc::channel();
        let surfaces = Arc::new(Mutex::new(Vec::new()));
        let mut backend = FakeShellBackend {
            recorded: seen_tx,
            fail: None,
        };
        dispatch(bar::ShellAction::AccountSettings, &surfaces, &mut backend);
        dispatch(bar::ShellAction::WifiSettings, &surfaces, &mut backend);
        dispatch(bar::ShellAction::BluetoothSettings, &surfaces, &mut backend);
        dispatch(bar::ShellAction::PersonalFolder, &surfaces, &mut backend);
        assert_eq!(seen_rx.try_recv(), Ok(Recorded::AccountSettings));
        assert_eq!(seen_rx.try_recv(), Ok(Recorded::WifiSettings));
        assert_eq!(seen_rx.try_recv(), Ok(Recorded::BluetoothSettings));
        assert_eq!(seen_rx.try_recv(), Ok(Recorded::PersonalFolder));
        assert!(seen_rx.try_recv().is_err());
    }

    #[test]
    fn fake_shell_channel_routes_parity_feature_actions() {
        let (seen_tx, seen_rx) = mpsc::channel();
        let surfaces = Arc::new(Mutex::new(Vec::new()));
        let mut backend = FakeShellBackend {
            recorded: seen_tx,
            fail: None,
        };
        dispatch(bar::ShellAction::Cast, &surfaces, &mut backend);
        dispatch(
            bar::ShellAction::AccessibilitySettings,
            &surfaces,
            &mut backend,
        );
        dispatch(
            bar::ShellAction::NightLightSettings,
            &surfaces,
            &mut backend,
        );
        dispatch(
            bar::ShellAction::LocationPrivacySettings,
            &surfaces,
            &mut backend,
        );
        assert_eq!(seen_rx.try_recv(), Ok(Recorded::Cast));
        assert_eq!(seen_rx.try_recv(), Ok(Recorded::AccessibilitySettings));
        assert_eq!(seen_rx.try_recv(), Ok(Recorded::NightLightSettings));
        assert_eq!(seen_rx.try_recv(), Ok(Recorded::LocationPrivacySettings));
        assert!(seen_rx.try_recv().is_err());
    }

    #[test]
    fn windows_settings_action_invokes_the_ms_settings_home_uri() {
        let (seen_tx, seen_rx) = mpsc::channel();
        let surfaces = Arc::new(Mutex::new(Vec::new()));
        let mut backend = FakeShellBackend {
            recorded: seen_tx,
            fail: None,
        };
        dispatch(bar::ShellAction::WindowsSettings, &surfaces, &mut backend);
        assert_eq!(
            seen_rx.try_recv(),
            Ok(Recorded::WindowsSettings(String::from("ms-settings:")))
        );
        assert!(seen_rx.try_recv().is_err());
        let command = super::settings_uri_command(super::WINDOWS_SETTINGS_URI);
        assert_eq!(command.get_program(), std::ffi::OsStr::new("explorer.exe"));
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            vec![std::ffi::OsStr::new("ms-settings:")]
        );
    }

    #[test]
    fn fake_shell_channel_never_opens_real_actions() {
        let (seen_tx, seen_rx) = mpsc::channel();
        let surfaces = Arc::new(Mutex::new(Vec::new()));
        let mut backend = FakeShellBackend {
            recorded: seen_tx,
            fail: Some(String::from("refused")),
        };
        dispatch(bar::ShellAction::OpenSettings, &surfaces, &mut backend);
        dispatch(bar::ShellAction::Start, &surfaces, &mut backend);
        assert_eq!(seen_rx.try_recv(), Ok(Recorded::SettingsWindow));
        assert_eq!(seen_rx.try_recv(), Ok(Recorded::Start));
        assert!(seen_rx.try_recv().is_err());
    }

    #[test]
    fn failed_shell_action_surfaces_an_honest_notice_on_every_bar_surface() {
        let (seen_tx, seen_rx) = mpsc::channel();
        let primary = Arc::new(Mutex::new(bar::BarState::default()));
        let secondary = Arc::new(Mutex::new(bar::BarState::default()));
        let surfaces = Arc::new(Mutex::new(vec![
            SurfaceEntry::test_entry("primary", Arc::clone(&primary)),
            SurfaceEntry::test_entry("secondary", Arc::clone(&secondary)),
        ]));
        let mut backend = FakeShellBackend {
            recorded: seen_tx,
            fail: Some(String::from("Windows refused the keyboard shortcut")),
        };
        dispatch(bar::ShellAction::Search, &surfaces, &mut backend);
        assert_eq!(seen_rx.try_recv(), Ok(Recorded::Search));
        let expected = "The native shell action failed: Windows refused the keyboard shortcut";
        for (name, state) in [("primary", &primary), ("secondary", &secondary)] {
            let notice = lock(state).notice.clone();
            assert_eq!(
                notice.as_deref(),
                Some(expected),
                "{name} carries the failure notice"
            );
        }
    }

    #[test]
    fn shell_channel_routes_windows_search_actions_to_the_shell_backend() {
        let (seen_tx, seen_rx) = mpsc::channel();
        let surfaces = Arc::new(Mutex::new(Vec::new()));
        let mut backend = FakeShellBackend {
            recorded: seen_tx,
            fail: None,
        };
        dispatch(bar::ShellAction::Search, &surfaces, &mut backend);
        dispatch(
            bar::ShellAction::SearchText(String::from("notepad")),
            &surfaces,
            &mut backend,
        );
        assert_eq!(seen_rx.try_recv(), Ok(Recorded::Search));
        assert_eq!(
            seen_rx.try_recv(),
            Ok(Recorded::SearchText(String::from("notepad")))
        );
        assert!(seen_rx.try_recv().is_err());
    }
}
