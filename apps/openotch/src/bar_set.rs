//! The per-display floating bar set and its shared workers.
//!
//! One overlay exists per connected display when `taskbar_all_displays` is on;
//! otherwise the preferred notch display owns the only surface. The shared app,
//! catalog, recent, audio, radio, notification, brightness and media workers
//! are owned process-wide by the live service stack and only cloned into the
//! bar, while the bar-only native shell, power, network, Wi-Fi, Bluetooth,
//! tray-overflow and app-menu workers are created with the bar and fanned out
//! to every surface.
//! Only the primary surface draws the tray indicators and carries their command
//! channels. A bar settings request only sets a thread-safe flag and wakes the
//! overlay so the UI poll opens the host settings window on the UI thread.
//!
//! The set reconciles from the display list the event loop hands to
//! `App::on_displays`: a removed display's overlay closes, a new one opens and a
//! primary switch moves the tray owner. No frame ever queries the display list
//! or re-enumerates the desktop for reconciliation.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard};

use openotch_platform::clipboard::ClipboardWrite;
use openotch_platform::clock;
use openotch_platform::focus::{FocusCommand, OverlayFocusId};
use openotch_platform::search::SearchEngine;
use openotch_platform::taskbar::{AppsCommand, AppsSnapshot};
use openotch_shell::config::{
    BarMode, DockSize, SearchAffordance, TaskbarLayout, sanitize_taskbar_pins,
};
use openotch_shell::taskbar as bar;
use openotch_shell::taskbar::geometry;
use openotch_shell::{AccentSource, NotchState, Theme};
use openotch_ui::rune::{
    AppHandle, Color, Display, DisplayTarget, KeyPolicy, NativeDisplayId, OverlayHandle,
    OverlayInput, OverlayOptions, OverlayPlacement, OverlaySpec, Tx,
};
use openotch_ui::{srgb8, tokens};

use crate::bar_workers::{
    BarWorkers, spawn_pins_relay, spawn_pins_worker, spawn_start_pins_worker,
};
use crate::live_services::LiveServiceChannels;
use crate::search_host::SearchHost;

#[cfg(test)]
use crate::search_host::{AtomicSearchAffordance, AtomicSearchEngine};

/// The live preferences every surface reads when it is created or re-skinned.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BarPrefs {
    /// The notch theme resolved against the bar theme choice.
    pub(crate) resolved: Theme,
    /// Centred or split controls and apps.
    pub(crate) layout: TaskbarLayout,
    /// The iOS dock's resting tile size.
    pub(crate) dock_size: DockSize,
    /// Whether the iOS dock keeps the Windows tray cluster beside it.
    pub(crate) tray: bool,
    /// Whether the dock splits into three floating islands.
    pub(crate) islands: bool,
    /// Slide away when the pointer leaves.
    pub(crate) auto_hide: bool,
    /// Draw the bar search entry as a field, an icon, or not at all.
    pub(crate) search_affordance: SearchAffordance,
    /// Which engine the bar search entry opens.
    pub(crate) search_engine: SearchEngine,
    /// The beta acrylic opt-in.
    pub(crate) acrylic: bool,
    /// Instant motion.
    pub(crate) reduce_motion: bool,
    /// The capture-exclusion opt-in.
    pub(crate) exclude_from_capture: bool,
    /// Off, the dev-only second bar, or the gated replacement.
    pub(crate) mode: BarMode,
    /// The user acknowledged the takeover safety gate.
    pub(crate) takeover_ack: bool,
    /// One surface per connected display.
    pub(crate) all_displays: bool,
    /// The live Windows accent.
    pub(crate) accent: Color,
    /// Where Material and Haze take their accent from.
    pub(crate) accent_source: AccentSource,
    /// The custom accent bytes.
    pub(crate) material_secondary: [u8; 3],
    /// Whether Material and Haze lift their surfaces with a dynamic tint.
    pub(crate) material_dynamic: bool,
    /// Whether Win-key capture is enabled for the active takeover.
    pub(crate) capture_windows_key: bool,
    /// Whether hover window previews are enabled.
    pub(crate) preview_enabled: bool,
    /// Hover-preview card scale percent (60..=200).
    pub(crate) preview_size_percent: u8,
    /// Whether middle-clicking a preview card closes its window.
    pub(crate) preview_middle_click_close: bool,
    /// Whether a fullscreen foreground window currently hides every bar surface.
    pub(crate) fullscreen: bool,
}

impl Default for BarPrefs {
    fn default() -> Self {
        Self {
            resolved: Theme::Ios,
            layout: TaskbarLayout::Centered,
            dock_size: DockSize::Medium,
            tray: false,
            // Live preferences come from Settings; the stored default keeps the
            // legacy single pill for the existing deterministic fixtures.
            islands: false,
            auto_hide: true,
            search_affordance: SearchAffordance::Field,
            search_engine: SearchEngine::Windows,
            acrylic: false,
            reduce_motion: false,
            exclude_from_capture: false,
            mode: BarMode::Off,
            takeover_ack: false,
            all_displays: true,
            accent: tokens::ACCENT_CYAN,
            accent_source: AccentSource::Windows,
            material_secondary: tokens::MATERIAL_SECONDARY_RGB,
            material_dynamic: false,
            capture_windows_key: true,
            preview_enabled: true,
            preview_size_percent: openotch_shell::config::DEFAULT_PREVIEW_SIZE_PERCENT,
            preview_middle_click_close: false,
            fullscreen: false,
        }
    }
}

/// The resolved accent for this surface.
pub(crate) fn accent_for(prefs: &BarPrefs) -> Color {
    match prefs.accent_source {
        AccentSource::Custom => srgb8(
            prefs.material_secondary[0],
            prefs.material_secondary[1],
            prefs.material_secondary[2],
        ),
        AccentSource::Windows if prefs.resolved == Theme::Nthing => tokens::NOTHING_ACCENT,
        // iOS Liquid Glass is monochrome: the dock, tray, quick settings and
        // counters use the primary ink instead of the Windows accent.
        AccentSource::Windows if prefs.resolved == Theme::Ios => tokens::TEXT_PRIMARY,
        AccentSource::Windows => prefs.accent,
    }
}

/// Whether a surface draws the three islands for this theme and flag.
///
/// Haze always draws the three islands, regardless of the stored flag; iOS and
/// Material honor it, and Nthing keeps its split app and tray capsules.
fn islands_enabled(theme: Theme, islands: bool) -> bool {
    theme == Theme::Haze || (islands && theme.uses_islands())
}

/// The bottom inset the current theme leaves under the body.
fn edge_inset(theme: Theme, islands: bool) -> f32 {
    match theme {
        // The dock is flush to the physical bottom edge; the three islands sit
        // on the measured margin above it.
        Theme::Ios if islands => tokens::BAR_ISLAND_MARGIN,
        Theme::Ios => 0.0,
        // The Material islands use the same 8 pt plate margin; the legacy
        // 44 pt bar keeps its own bottom margin when islands are off.
        Theme::Material if islands => tokens::BAR_ISLAND_MARGIN,
        Theme::Material => tokens::BAR_BOTTOM_MARGIN,
        // Haze always uses the three-island margin.
        Theme::Haze => tokens::BAR_ISLAND_MARGIN,
        Theme::Nthing => tokens::BAR_THEME_BOTTOM_MARGIN,
    }
}

/// A stable display identity for this event-loop session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum DisplayKey {
    /// A native monitor handle (the live Windows path).
    Native(NativeDisplayId),
    /// A monitor device name, when the platform exposes no native id.
    Name(String),
    /// The desktop position, as the last fallback.
    Position(i32, i32),
}

impl DisplayKey {
    /// The key for one connected display.
    pub(crate) fn from_display(display: &Display) -> Self {
        if let Some(native) = display.native_id() {
            Self::Native(native)
        } else if let Some(name) = display.name.as_deref() {
            Self::Name(name.to_ascii_lowercase())
        } else {
            Self::Position(display.position.0, display.position.1)
        }
    }
}

/// The overlay height for one resolved theme and display logical height.
///
/// The dock is only as tall as its glass floor plus the peak label; the iOS and
/// Material islands clamp the display's logical height to the adaptive
/// 540..744 pt island canvas so their panels fit above the plates. The Nothing
/// capsule and Haze always take that adaptive 540..744 pt overlay, regardless
/// of the islands flag.
fn window_height(theme: Theme, islands: bool, logical_h: f32) -> f32 {
    match theme {
        Theme::Nthing | Theme::Haze => geometry::island_window_height(logical_h),
        Theme::Ios | Theme::Material if islands => geometry::island_window_height(logical_h),
        Theme::Ios => tokens::BAR_DOCK_WINDOW_HEIGHT,
        Theme::Material => tokens::BAR_WINDOW_HEIGHT,
    }
}

/// One connected display reduced to what the bar needs.
#[derive(Clone, Debug)]
struct DisplayInfo {
    key: DisplayKey,
    /// Lowercased device name for app filtering.
    name: String,
    target: DisplayTarget,
    primary: bool,
    width: f32,
    /// The overlay height for this theme's body.
    height: f32,
    /// The host display's logical width in DIPs.
    display_width: f32,
    /// The host display's logical height in DIPs.
    display_height: f32,
    /// The display-local window rect pinned to the physical bottom edge.
    placement: geometry::Rect,
}

impl DisplayInfo {
    fn from_display(display: &Display, theme: Theme, islands: bool) -> Self {
        let key = DisplayKey::from_display(display);
        let target = if let Some(id) = display.id.clone() {
            DisplayTarget::Id(id)
        } else if let Some(native) = display.native_id() {
            DisplayTarget::Native(native)
        } else {
            DisplayTarget::Primary
        };
        let dpi = (display.scale * 96.0).round() as u32;
        let width = if dpi >= 48 {
            display.size.0 as f32 * 96.0 / dpi as f32
        } else {
            tokens::BAR_WIDTH
        }
        .max(tokens::BAR_WIDTH);
        let logical_h = if display.scale > 0.0 {
            display.size.1 as f32 / display.scale as f32
        } else {
            0.0
        };
        let height = window_height(theme, islands, logical_h);
        let placement =
            geometry::bottom_window_rect(display.size, display.scale as f32, width, height);
        // The real logical display in DIPs, matching the overlay's own units:
        // theme views record anchors in window-local points, and previews add
        // the window origin before clamping against these display bounds.
        let display_width = if display.scale > 0.0 {
            display.size.0 as f32 / display.scale as f32
        } else {
            width
        }
        .max(width);
        let display_height = if display.scale > 0.0 {
            display.size.1 as f32 / display.scale as f32
        } else {
            height
        }
        .max(height);
        Self {
            key,
            name: display
                .name
                .as_deref()
                .unwrap_or_default()
                .to_ascii_lowercase(),
            target,
            primary: display.primary,
            width,
            height,
            display_width,
            display_height,
            placement,
        }
    }

    fn spec(&self, follow_pointer: bool) -> SurfaceSpec {
        SurfaceSpec {
            name: self.name.clone(),
            target: self.target.clone(),
            primary: self.primary,
            width: self.width,
            height: self.height,
            display_width: self.display_width,
            display_height: self.display_height,
            placement: self.placement,
            follow_pointer,
        }
    }
}

/// Everything one overlay needs at creation time.
#[derive(Clone, Debug)]
pub(crate) struct SurfaceSpec {
    /// Lowercased monitor name for app filtering.
    pub(crate) name: String,
    /// Native display target.
    pub(crate) target: DisplayTarget,
    /// Whether this surface owns the tray.
    pub(crate) primary: bool,
    /// Logical bar width on this display.
    pub(crate) width: f32,
    /// Logical overlay height for this theme's body.
    pub(crate) height: f32,
    /// Logical display width in DIPs, or zero to fall back to `width`.
    pub(crate) display_width: f32,
    /// Logical display height in DIPs, or zero to fall back to `height`.
    pub(crate) display_height: f32,
    /// The display-local window rect pinned to the physical bottom edge.
    pub(crate) placement: geometry::Rect,
    /// Whether the overlay follows the pointer between displays.
    pub(crate) follow_pointer: bool,
}

/// The overlay options for one live bar surface.
///
/// The resting bar stays non-activating; `OnDemand` lets a click on a hit
/// region or an explicit `request_keys` take focus, and the focus callback
/// reports the resulting foreground state to the focus worker. Rune removes
/// `WS_EX_NOACTIVATE` itself for `OnDemand`; no style hack runs here.
fn bar_overlay_options(spec: &SurfaceSpec, prefs: BarPrefs) -> OverlayOptions {
    OverlayOptions {
        // Pin to the monitor's physical bottom instead of
        // `OverlayPlacement::Edge`: the takeover appbar shrinks the work area,
        // and an edge anchor would float above the strip the bar itself
        // reserved.
        placement: Some(OverlayPlacement::Rect {
            x: spec.placement.x,
            y: spec.placement.y,
            width: spec.placement.width,
            height: spec.placement.height,
        }),
        display: spec.target.clone(),
        follow_pointer: spec.follow_pointer,
        input: OverlayInput::Regions,
        keys: KeyPolicy::OnDemand,
        exclude_from_capture: prefs.exclude_from_capture,
        ..Default::default()
    }
}

/// A stable focus owner id for one display's bar surface.
fn overlay_id_for(name: &str) -> OverlayFocusId {
    // FNV-1a keeps the id stable across surface recreation and distinct per
    // display name; the high bit keeps id 0 reserved for default/headless states.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in name.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    OverlayFocusId(hash | (1 << 63))
}

/// Persists one sanitized dock pin list through the settings writer.
pub(crate) type PinsSink = Arc<dyn Fn(&[String]) + Send + Sync>;

/// Persists one sanitized Openotch Start pin list through the settings writer.
pub(crate) type StartPinsSink = Arc<dyn Fn(&[String]) + Send + Sync>;

/// Which persisted pin list a lazy pipeline owns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PinKind {
    Dock,
    Start,
}

/// The persist sink for one lazy pin pipeline.
enum PinPersist {
    Dock(Option<PinsSink>),
    Start(Option<StartPinsSink>),
}

/// Receivers and sinks captured until a pin pipeline actually starts.
struct PinPipeStart {
    kind: PinKind,
    updates: Receiver<Vec<String>>,
    worker_tx: SyncSender<Vec<String>>,
    worker_rx: Receiver<Vec<String>>,
    surfaces: Arc<Mutex<Vec<SurfaceEntry>>>,
    values: Arc<Mutex<Vec<String>>>,
    persist: PinPersist,
}

/// A lazily started pin pipeline.
///
/// The UI sender exists from construction so HyperSearch and settings can
/// hold it, but the worker and relay threads spawn only when the bar becomes
/// active, a pin list is read/written, or a sender is handed out to a live
/// HyperSearch overlay. An off bar that never opened HyperSearch therefore
/// spawns none of the four pin threads.
struct LazyPinPipe {
    ui_tx: Sender<Vec<String>>,
    start: Mutex<Option<PinPipeStart>>,
}

impl LazyPinPipe {
    fn new(
        kind: PinKind,
        surfaces: Arc<Mutex<Vec<SurfaceEntry>>>,
        values: Arc<Mutex<Vec<String>>>,
        persist: PinPersist,
    ) -> Self {
        let (worker_tx, worker_rx) = mpsc::sync_channel::<Vec<String>>(8);
        let (ui_tx, ui_rx) = mpsc::channel::<Vec<String>>();
        Self {
            ui_tx,
            start: Mutex::new(Some(PinPipeStart {
                kind,
                updates: ui_rx,
                worker_tx,
                worker_rx,
                surfaces,
                values,
                persist,
            })),
        }
    }

    /// Spawn the worker and relay threads once; repeat calls are no-ops.
    fn ensure_started(&self) {
        let start = lock(&self.start).take();
        let Some(PinPipeStart {
            kind,
            updates,
            worker_tx,
            worker_rx,
            surfaces,
            values,
            persist,
        }) = start
        else {
            return;
        };
        match kind {
            PinKind::Dock => {
                let persist = match persist {
                    PinPersist::Dock(sink) => sink,
                    PinPersist::Start(_) => None,
                };
                spawn_pins_worker(worker_rx, surfaces, values, persist);
            }
            PinKind::Start => {
                let persist = match persist {
                    PinPersist::Start(sink) => sink,
                    PinPersist::Dock(_) => None,
                };
                spawn_start_pins_worker(worker_rx, surfaces, values, persist);
            }
        }
        spawn_pins_relay(updates, worker_tx);
    }

    fn sender(&self) -> Sender<Vec<String>> {
        self.ensure_started();
        self.ui_tx.clone()
    }

    fn send(&self, pins: &[String]) -> bool {
        self.ensure_started();
        self.ui_tx.send(pins.to_vec()).is_ok()
    }

    #[cfg(test)]
    fn started(&self) -> bool {
        lock(&self.start).is_none()
    }
}

/// One open overlay and its display identity.
pub(crate) struct SurfaceEntry {
    key: DisplayKey,
    /// Lowercased monitor name, kept for the app fan-out filter.
    pub(crate) name: String,
    pub(crate) primary: bool,
    pub(crate) surface: Box<dyn BarSurface>,
}

impl SurfaceEntry {
    /// Queue one state change on this surface's UI thread.
    pub(crate) fn update_state(&self, apply: Box<dyn FnOnce(&mut bar::BarState) + Send>) {
        self.surface.update_state(apply);
    }

    /// A fake surface whose updates apply straight to `state`, for fake-channel tests.
    #[cfg(test)]
    pub(crate) fn test_entry(name: &str, state: Arc<Mutex<bar::BarState>>) -> Self {
        Self::test_entry_on(name, true, state)
    }

    /// A fake surface on either display role, for fake-channel fan-out tests.
    #[cfg(test)]
    pub(crate) fn test_entry_on(
        name: &str,
        primary: bool,
        state: Arc<Mutex<bar::BarState>>,
    ) -> Self {
        struct TestSurface(Arc<Mutex<bar::BarState>>);
        impl BarSurface for TestSurface {
            fn update_state(&self, apply: Box<dyn FnOnce(&mut bar::BarState) + Send>) {
                let mut state = lock(&self.0);
                apply(&mut state);
            }
            fn place(&self, _rect: geometry::Rect) {}
            fn show(&self) {}
            fn close(&self) {}
        }
        Self {
            key: DisplayKey::Name(name.to_ascii_lowercase()),
            name: name.to_ascii_lowercase(),
            primary,
            surface: Box::new(TestSurface(state)),
        }
    }
}

/// The small surface contract the set needs, also implemented by a fake in
/// tests so reconciliation runs without a GPU.
pub(crate) trait BarSurface: Send + Sync {
    /// Queue one state change on the overlay's UI thread.
    fn update_state(&self, apply: Box<dyn FnOnce(&mut bar::BarState) + Send>);
    /// Re-anchor the overlay to its display's physical bottom edge.
    fn place(&self, rect: geometry::Rect);
    /// Show the overlay.
    fn show(&self);
    /// Hide the overlay without destroying its surface, e.g. for a fullscreen
    /// foreground window.
    fn hide(&self) {}
    /// Close the overlay.
    fn close(&self);
}

/// The production surface: Rune's overlay handle.
struct OverlaySurface(OverlayHandle<bar::BarState>);

impl BarSurface for OverlaySurface {
    fn update_state(&self, apply: Box<dyn FnOnce(&mut bar::BarState) + Send>) {
        self.0.update(move |state, _| apply(state));
    }

    fn place(&self, rect: geometry::Rect) {
        self.0.set_placement(Some(OverlayPlacement::Rect {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
        }));
    }

    fn show(&self) {
        self.0.show();
    }

    fn hide(&self) {
        // Rune's hide stops presentation and, with `release_gpu_when_hidden`,
        // releases the surface and swapchain while keeping the handle alive.
        self.0.hide();
    }

    fn close(&self) {
        self.0.close();
    }
}

/// Builds one overlay for a display. A fake returns a recording surface.
type SurfaceFactory = dyn Fn(&SurfaceSpec, &BarWorkers, BarPrefs, &AppsSnapshot) -> Option<Box<dyn BarSurface>>
    + Send
    + Sync;

/// Every live bar surface, keyed by the display it belongs to.
pub(crate) struct LiveBarSet {
    surfaces: Arc<Mutex<Vec<SurfaceEntry>>>,
    factory: Box<SurfaceFactory>,
    workers: Option<BarWorkers>,
    roster: Arc<Mutex<AppsSnapshot>>,
    pins: Arc<Mutex<Vec<String>>>,
    start_pins: Arc<Mutex<Vec<String>>>,
    pins_pipe: LazyPinPipe,
    start_pins_pipe: LazyPinPipe,
    clipboard_tx: Option<Sender<ClipboardWrite>>,
    search_host: SearchHost,
    live_services: Option<LiveServiceChannels>,
    preview_host_tx: Option<mpsc::SyncSender<openotch_platform::preview::PreviewCommand>>,
    preview_overlay: Option<Arc<dyn bar::preview::PreviewOverlayController>>,
    all_displays: bool,
    follow_pointer: bool,
    preferred: Option<DisplayKey>,
    visible: bool,
}

impl LiveBarSet {
    /// Build a set with persisted dock and Start pins and optional sinks.
    fn new_with_pins(
        factory: Box<SurfaceFactory>,
        initial_pins: Vec<String>,
        initial_start_pins: Vec<String>,
        persist: Option<PinsSink>,
        persist_start: Option<StartPinsSink>,
        live_services: Option<&LiveServiceChannels>,
    ) -> Self {
        let (surfaces, roster, live_services) = match live_services {
            Some(services) => (
                Arc::clone(&services.surfaces),
                Arc::clone(&services.roster),
                Some(services.clone()),
            ),
            None => (
                Arc::new(Mutex::new(Vec::new())),
                Arc::new(Mutex::new(AppsSnapshot::default())),
                None,
            ),
        };
        let pins = Arc::new(Mutex::new(sanitize_taskbar_pins(&initial_pins)));
        let start_pins = Arc::new(Mutex::new(sanitize_taskbar_pins(&initial_start_pins)));
        let pins_pipe = LazyPinPipe::new(
            PinKind::Dock,
            Arc::clone(&surfaces),
            Arc::clone(&pins),
            PinPersist::Dock(persist),
        );
        let start_pins_pipe = LazyPinPipe::new(
            PinKind::Start,
            Arc::clone(&surfaces),
            Arc::clone(&start_pins),
            PinPersist::Start(persist_start),
        );
        Self {
            surfaces,
            factory,
            workers: None,
            roster,
            pins,
            start_pins,
            pins_pipe,
            start_pins_pipe,
            clipboard_tx: None,
            search_host: SearchHost::default(),
            live_services,
            preview_host_tx: None,
            preview_overlay: None,
            all_displays: true,
            follow_pointer: false,
            preferred: None,
            visible: false,
        }
    }

    /// The live bar surface registry shared with the focus bridge host.
    pub(crate) fn surfaces_handle(&self) -> Arc<Mutex<Vec<SurfaceEntry>>> {
        Arc::clone(&self.surfaces)
    }

    /// The shared persisted dock pin values.
    pub(crate) fn pins_handle(&self) -> Arc<Mutex<Vec<String>>> {
        Arc::clone(&self.pins)
    }

    /// The UI-thread dock pin relay sender used by HyperSearch pin actions.
    ///
    /// Handing out the sender starts the pin pipeline; HyperSearch only asks
    /// for it when it creates its first overlay on demand.
    pub(crate) fn pin_sender(&self) -> Sender<Vec<String>> {
        self.pins_pipe.sender()
    }

    /// The shared persisted Start pin values.
    pub(crate) fn start_pins_handle(&self) -> Arc<Mutex<Vec<String>>> {
        Arc::clone(&self.start_pins)
    }

    /// The UI-thread Start pin relay sender used by HyperSearch pin actions.
    pub(crate) fn start_pin_sender(&self) -> Sender<Vec<String>> {
        self.start_pins_pipe.sender()
    }

    /// Install the search host channels before or after surfaces exist.
    ///
    /// The catalog and recent workers and their search feeds stay owned by the
    /// shared service stack, so this only shares the host's search channels.
    pub(crate) fn set_search_host(&mut self, host: SearchHost) {
        self.search_host = host;
        if let Some(workers) = self.workers.as_mut() {
            workers.install_search_host(&self.search_host);
        }
        let host = self.search_host.clone();
        let Some(workers) = self.workers.clone() else {
            return;
        };
        for entry in lock(&self.surfaces).iter() {
            let (host, workers) = (host.clone(), workers.clone());
            entry.update_state(Box::new(move |state| {
                crate::search_host::apply_bar_channels(state, &host, &workers);
            }));
        }
    }

    /// Install the live preview host channel and Rune overlay controller.
    #[cfg_attr(
        test,
        expect(
            dead_code,
            reason = "live-only preview host installer used by live_window"
        )
    )]
    pub(crate) fn set_preview_host(
        &mut self,
        tx: Option<mpsc::SyncSender<openotch_platform::preview::PreviewCommand>>,
        overlay: Option<Arc<dyn bar::preview::PreviewOverlayController>>,
    ) {
        self.preview_host_tx = tx.clone();
        self.preview_overlay = overlay.clone();
        if let Some(workers) = self.workers.as_mut() {
            workers.install_preview_host(tx.clone(), overlay.clone());
        }
        for entry in lock(&self.surfaces).iter() {
            let (tx, overlay) = (tx.clone(), overlay.clone());
            entry.update_state(Box::new(move |state| {
                state.preview_host_tx = tx;
                state.preview_overlay = overlay;
            }));
        }
    }

    /// Hide any open preview and release the live host worker on app exit.
    pub(crate) fn shutdown_preview(&self) {
        if let Some(overlay) = &self.preview_overlay {
            overlay.close();
        }
        if let Some(tx) = &self.preview_host_tx {
            let _ = tx.try_send(openotch_platform::preview::PreviewCommand::Shutdown);
        }
    }

    /// Forward one pin list through the shared relay; `false` when the pin worker stopped.
    ///
    /// Both surfaces and the settings Reset path use the same queue so a pin
    /// toggle already in flight is never overtaken by a later Reset.
    pub(crate) fn set_pins(&self, pins: &[String]) -> bool {
        self.pins_pipe.send(pins)
    }

    /// Forward one Start pin list through the shared Start relay.
    #[cfg(test)]
    pub(crate) fn set_start_pins(&self, pins: &[String]) -> bool {
        self.start_pins_pipe.send(pins)
    }

    /// Whether the dock and Start pin pipelines have started, for tests.
    #[cfg(test)]
    fn pin_workers_started(&self) -> (bool, bool) {
        (self.pins_pipe.started(), self.start_pins_pipe.started())
    }

    /// Ask the running bar workers to re-enumerate apps, e.g. when the
    /// settings window shows or hides. Returns false when the bar is off.
    pub(crate) fn refresh_apps(&self) -> bool {
        let Some(workers) = self.workers.as_ref() else {
            return false;
        };
        let Some(tx) = workers.apps_tx.as_ref() else {
            return false;
        };
        tx.try_send(AppsCommand::Refresh).is_ok()
    }

    /// Update the shared search affordance and every open bar surface.
    pub(crate) fn set_search_affordance(&self, affordance: SearchAffordance) {
        self.search_host.search_affordance.store(affordance);
        self.update_all(move |state| state.search_affordance = affordance);
    }

    /// Push the resolved bar theme and accent to HyperSearch.
    ///
    /// Runs even while the bar is off and never blocks: the shared appearance
    /// refreshes open overlays through the live host observer, and future
    /// overlay factories read the new values when they are created.
    pub(crate) fn set_search_appearance(&self, theme: Theme, accent: Color) {
        self.search_host.appearance.set(theme, accent);
    }

    /// Note that the acrylic preference changed.
    ///
    /// Round 18 removed whole-window `WindowBackdrop::Acrylic`: a
    /// non-activating overlay never shows it and it made per-element
    /// `SystemMaterial::Glass` ineligible. The state flag still reaches every
    /// bar through `update_all`; per-element Glass is the mechanism now.
    pub(crate) fn set_acrylic(&self, _enabled: bool) {}

    /// The production set: each surface is a Rune overlay.
    ///
    /// `live_services` supplies the process-wide shared worker channels and
    /// the shared roster and surface registry; tests pass `None`.
    pub(crate) fn live(
        app: AppHandle<NotchState>,
        initial_pins: Vec<String>,
        initial_start_pins: Vec<String>,
        persist: Option<PinsSink>,
        persist_start: Option<StartPinsSink>,
        clipboard_tx: Option<Sender<ClipboardWrite>>,
        live_services: Option<LiveServiceChannels>,
    ) -> Self {
        let mut set = Self::new_with_pins(
            Box::new(move |spec, workers, prefs, roster| {
                let app = app.clone();
                let spec = spec.clone();
                let roster = roster.clone();
                let state = state_for(&spec, workers, prefs);
                let overlay = app.overlay(move || {
                    let mut state = state;
                    state.apply_apps_snapshot(bar::filter_snapshot(&roster, &spec.name));
                    let options = bar_overlay_options(&spec, prefs);
                    // Whole-window WindowBackdrop::Acrylic was removed in round
                    // 18: non-activating overlays never render it and it makes
                    // per-element SystemMaterial::Glass ineligible. The
                    // per-element glass eligibility is detected from
                    // window_backdrop_supported in the shell view instead.
                    let configured =
                        OverlaySpec::new("OpenotchBar", (spec.width, spec.height), bar::view)
                            .options(options)
                            .on_focus(bar::overlay_focus)
                            .release_gpu_when_hidden()
                            .poll(bar_poll);
                    (configured, state)
                });
                Some(Box::new(OverlaySurface(overlay)))
            }),
            initial_pins,
            initial_start_pins,
            persist,
            persist_start,
            live_services.as_ref(),
        );
        set.clipboard_tx = clipboard_tx;
        set
    }

    /// The display the single-surface mode should use.
    pub(crate) fn set_preferred(&mut self, key: Option<DisplayKey>) {
        self.preferred = key;
    }

    /// Keep the pointer-follow behaviour for the single-surface mode.
    pub(crate) fn set_follow_pointer(&mut self, follow: bool) {
        self.follow_pointer = follow;
    }

    /// Turn one-surface-per-display on or off and reconcile at once.
    pub(crate) fn set_all_displays(
        &mut self,
        enabled: bool,
        displays: &[Display],
        prefs: BarPrefs,
    ) {
        if self.all_displays == enabled {
            return;
        }
        self.all_displays = enabled;
        if self.visible {
            self.sync(displays, prefs);
        }
    }

    /// Show one surface per desired display and start the shared workers.
    ///
    /// While a fullscreen foreground window is up the surfaces are created and
    /// updated but stay hidden until fullscreen exits.
    pub(crate) fn show(&mut self, displays: &[Display], prefs: BarPrefs) {
        self.visible = true;
        self.sync(displays, prefs);
        if prefs.fullscreen {
            return;
        }
        for entry in lock(&self.surfaces).iter() {
            entry.surface.show();
        }
    }

    /// Hide every surface while a fullscreen foreground window is up, or
    /// reveal them again once it leaves.
    ///
    /// Entering fullscreen hides every live surface and dismisses open
    /// transients and previews without touching `state.visibility`, so the
    /// user's Peek or Shown intent survives the fullscreen window. Exiting
    /// fullscreen re-places and shows the surfaces only while the bar is
    /// active; an off or closed bar stays closed.
    pub(crate) fn set_fullscreen(
        &mut self,
        fullscreen: bool,
        displays: &[Display],
        prefs: BarPrefs,
    ) {
        self.update_all(move |state| apply_fullscreen(state, fullscreen));
        if fullscreen {
            for entry in lock(&self.surfaces).iter() {
                entry.surface.hide();
            }
            if let Some(overlay) = &self.preview_overlay {
                overlay.hide();
            }
            if let Some(tx) = &self.preview_host_tx {
                let _ = tx.try_send(openotch_platform::preview::PreviewCommand::Hide);
            }
            return;
        }
        if self.visible && prefs.mode != BarMode::Off {
            // `sync` re-places and updates every surface and shows them again
            // because the bar is visible and `prefs.fullscreen` is now false.
            self.sync(displays, prefs);
        }
    }

    /// Close every surface and stop the shared workers.
    pub(crate) fn close(&mut self) {
        self.visible = false;
        let old = {
            let mut surfaces = lock(&self.surfaces);
            std::mem::take(&mut *surfaces)
        };
        if let Some(tx) = self
            .workers
            .as_ref()
            .and_then(|workers| workers.focus_tx.as_ref())
        {
            for entry in &old {
                // Best effort: a stopped focus worker already dropped its lease.
                let _ = tx.send(FocusCommand::Forget {
                    owner: overlay_id_for(&entry.name),
                });
            }
        }
        for entry in old {
            entry.surface.close();
        }
        if let Some(overlay) = &self.preview_overlay {
            overlay.hide();
        }
        if let Some(tx) = &self.preview_host_tx {
            let _ = tx.try_send(openotch_platform::preview::PreviewCommand::Hide);
        }
        self.workers = None;
    }

    /// Reconcile the open surfaces with `displays` incrementally.
    pub(crate) fn sync(&mut self, displays: &[Display], prefs: BarPrefs) {
        let info: Vec<DisplayInfo> = displays
            .iter()
            .map(|display| DisplayInfo::from_display(display, prefs.resolved, prefs.islands))
            .collect();
        let desired: Vec<DisplayInfo> = if self.all_displays {
            info
        } else {
            let chosen = self
                .preferred
                .as_ref()
                .and_then(|key| info.iter().find(|display| &display.key == key))
                .or_else(|| info.iter().find(|display| display.primary))
                .or_else(|| info.first());
            chosen.cloned().into_iter().collect()
        };
        if desired.is_empty() {
            self.close();
            return;
        }
        self.start_workers();
        let Some(workers) = self.workers.clone() else {
            return;
        };
        let roster = lock(&self.roster).clone();
        let mut current = lock(&self.surfaces);
        current.retain(|entry| {
            let keep = desired.iter().any(|display| display.key == entry.key);
            if !keep {
                if let Some(tx) = workers.focus_tx.as_ref() {
                    // Best effort: a stopped focus worker already dropped its lease.
                    let _ = tx.send(FocusCommand::Forget {
                        owner: overlay_id_for(&entry.name),
                    });
                }
                entry.surface.close();
            }
            keep
        });
        let mut next = Vec::with_capacity(desired.len());
        for display in desired {
            let follow = self.follow_pointer && !self.all_displays && display.primary;
            let spec = display.spec(follow);
            if let Some(position) = current.iter().position(|entry| entry.key == display.key) {
                let mut entry = current.remove(position);
                entry.name.clone_from(&display.name);
                entry.primary = display.primary;
                let state_spec = spec.clone();
                let workers = workers.clone();
                entry.surface.update_state(Box::new(move |state| {
                    apply_surface(state, prefs, &state_spec, &workers);
                }));
                entry.surface.place(spec.placement);
                if self.visible && !prefs.fullscreen {
                    entry.surface.show();
                }
                next.push(entry);
            } else if let Some(surface) = (self.factory)(&spec, &workers, prefs, &roster) {
                let entry = SurfaceEntry {
                    key: display.key,
                    name: display.name,
                    primary: display.primary,
                    surface,
                };
                let state_spec = spec;
                entry.surface.place(state_spec.placement);
                let workers = workers.clone();
                entry.surface.update_state(Box::new(move |state| {
                    apply_surface(state, prefs, &state_spec, &workers);
                }));
                if self.visible && !prefs.fullscreen {
                    entry.surface.show();
                }
                next.push(entry);
            }
        }
        *current = next;
        if let Some(apps_tx) = workers.apps_tx.as_ref() {
            // A display change can change which apps belong on each surface.
            let _ = apps_tx.try_send(AppsCommand::Refresh);
        }
    }

    /// Apply one state change to every open surface.
    pub(crate) fn update_all(&self, apply: impl Fn(&mut bar::BarState) + Send + Sync + 'static) {
        let apply = Arc::new(apply);
        for entry in lock(&self.surfaces).iter() {
            let apply = Arc::clone(&apply);
            entry
                .surface
                .update_state(Box::new(move |state| apply(state)));
        }
    }

    /// The current surface count, used by tests and diagnostics.
    #[cfg(test)]
    fn len(&self) -> usize {
        lock(&self.surfaces).len()
    }

    fn start_workers(&mut self) {
        if self.workers.is_none() {
            // An active bar needs both pin pipelines; an off bar holds none.
            self.pins_pipe.ensure_started();
            self.start_pins_pipe.ensure_started();
            let mut workers = BarWorkers::start(
                Arc::clone(&self.surfaces),
                Arc::clone(&self.pins),
                self.pins_pipe.sender(),
                Arc::clone(&self.start_pins),
                self.start_pins_pipe.sender(),
                self.clipboard_tx.clone(),
                self.search_host.clone(),
                self.live_services.clone(),
            );
            workers
                .install_preview_host(self.preview_host_tx.clone(), self.preview_overlay.clone());
            self.workers = Some(workers);
        }
    }
}

/// A one-shot thread-safe request to open the settings window.
#[derive(Default)]
struct PendingSettings(AtomicBool);

impl PendingSettings {
    /// Create an empty request flag.
    const fn new() -> Self {
        Self(AtomicBool::new(false))
    }

    /// Mark one settings request pending from any thread.
    fn request(&self) {
        self.0.store(true, Ordering::Release);
    }

    /// Drain the pending request on the UI thread.
    fn take(&self) -> bool {
        self.0.swap(false, Ordering::AcqRel)
    }
}

/// Set by the shell worker and drained by the live bar poll on the UI thread.
static SETTINGS_REQUEST: PendingSettings = PendingSettings::new();

/// Mark one settings-window request pending from the shell worker.
pub(crate) fn request_settings_poll() {
    SETTINGS_REQUEST.request();
}

/// The live bar poll: the shell's poll plus the queued settings-open request.
///
/// The overlay poll runs on the UI thread, so draining the request here is
/// where the host's settings window may be created. A fallback notice redraws
/// the bar; a clean open leaves the bar state untouched.
fn bar_poll(state: &mut bar::BarState, t: f64, tx: &mut Tx) -> bool {
    let mut changed = bar::poll(state, t, tx);
    if SETTINGS_REQUEST.take() {
        changed |= crate::open_settings_from_ui(state);
    }
    changed
}

/// Apply the auto-hide transition to one surface without touching the overlay.
///
/// Enabling auto-hide dismisses an open preview, clears stale hover and
/// deferred-peek flags, and rests the bar in `Peek`. An open flyout stays open
/// with `flyout_deferred_peek` set so the bar returns to `Peek` once the panel
/// closes instead of staying `Shown`.
pub(crate) fn apply_auto_hide(state: &mut bar::BarState, enabled: bool) {
    state.auto_hide = enabled;
    if enabled {
        let _ = bar::preview::apply_preview_event(
            state,
            bar::preview::PreviewEvent::Dismiss(bar::preview::PreviewDismiss::BarHidden),
            0,
        );
        state.visibility = bar::State::Peek;
        state.hovered = None;
        state.pointer_x = None;
        state.dock_bounce = None;
        state.preview_hover = None;
        state.preview_hover_app = None;
        state.preview_deferred_peek = false;
        state.flyout_deferred_peek = state.flyout.is_open();
        state.drag = None;
    } else if state.visibility == bar::State::Peek {
        state.visibility = bar::State::Shown;
    }
}

/// Apply the fullscreen policy to one surface's state.
///
/// Entering fullscreen dismisses previews and open transients without changing
/// `state.visibility`, so the Peek or Shown intent survives until the
/// foreground leaves fullscreen.
fn apply_fullscreen(state: &mut bar::BarState, fullscreen: bool) {
    state.fullscreen = fullscreen;
    if !fullscreen {
        return;
    }
    let _ = bar::dismiss_transient(state, bar::DismissReason::FocusLost);
    state.preview_hover = None;
    state.preview_hover_app = None;
    state.preview_deferred_peek = false;
    state.flyout_deferred_peek = false;
    state.hovered = None;
    state.pointer_x = None;
    state.dock_bounce = None;
    state.drag = None;
}

/// Build the initial state for one surface; icon upload happens on the UI
/// thread inside the overlay's build closure.
fn state_for(spec: &SurfaceSpec, workers: &BarWorkers, prefs: BarPrefs) -> bar::BarState {
    let mut state = bar::BarState {
        visibility: if prefs.auto_hide {
            bar::State::Peek
        } else {
            bar::State::Shown
        },
        mode: prefs.mode,
        theme: prefs.resolved,
        layout: prefs.layout,
        dock_size: prefs.dock_size,
        taskbar_tray: prefs.tray,
        accent: accent_for(&prefs),
        material_dynamic: prefs.material_dynamic,
        auto_hide: prefs.auto_hide,
        fullscreen: prefs.fullscreen,
        search_affordance: prefs.search_affordance,
        search_engine: prefs.search_engine,
        reduce_motion: prefs.reduce_motion,
        acrylic: prefs.acrylic,
        preview_settings: bar::preview::PreviewSettings {
            enabled: prefs.preview_enabled,
            size_percent: prefs.preview_size_percent,
            middle_click_close: prefs.preview_middle_click_close,
        },
        display: spec.name.clone(),
        user_name: live_user_name(),
        settings_available: crate::settings_available(),
        now_unix_secs: clock::now_unix_secs(),
        is_primary: spec.primary,
        islands: islands_enabled(prefs.resolved, prefs.islands),
        edge_inset: edge_inset(prefs.resolved, prefs.islands),
        bar_width: spec.width,
        // The overlay height is the surface's own, not the token default: the
        // islands pin to the real bottom edge at any scale.
        bar_height: spec.height,
        display_width: spec.display_width,
        display_height: spec.display_height,
        window_origin_x: spec.placement.x,
        window_origin_y: spec.placement.y,
        apps_tx: workers.apps_tx.clone(),
        icon_book: Arc::clone(&workers.icon_book),
        shell_tx: Some(workers.shell_tx.clone()),
        focus_tx: workers.focus_tx.clone(),
        search_tx: workers.search_tx.clone(),
        search_action_tx: workers.search_action_tx.clone(),
        search_overlay_tx: workers.search_overlay_tx.clone(),
        query_ids: workers.query_ids.clone(),
        clipboard_tx: workers.clipboard_tx.clone(),
        preview_host_tx: workers.preview_host_tx.clone(),
        preview_overlay: workers.preview_overlay.clone(),
        app_menu_tx: workers.app_menu_tx.clone(),
        overlay_id: overlay_id_for(&spec.name),
        ..bar::BarState::default()
    };
    state.search_engine = workers.search_engine.load();
    state.search_affordance = workers.search_affordance.load();
    let initial_pins = lock(&workers.pin_values).clone();
    state.apps.set_pins(&initial_pins);
    state.sync_search_pins(&initial_pins);
    state.pins_tx = workers.pins.clone();
    let initial_start_pins = lock(&workers.start_pin_values).clone();
    state.sync_start_pins(&initial_start_pins);
    state.start_pins_tx = workers.start_pins_tx.clone();
    if spec.primary {
        state.tray = bar::BarTray {
            audio_tx: workers.audio_tx.clone(),
            radios_tx: workers.radios_tx.clone(),
            notifications_tx: workers.notifications_tx.clone(),
            brightness_tx: workers.brightness_tx.clone(),
            media_tx: workers.media_tx.clone(),
            network_tx: workers.network_tx.clone(),
            wifi_tx: workers.wifi_tx.clone(),
            bluetooth_tx: workers.bluetooth_tx.clone(),
            power_tx: workers.power_tx.clone(),
            ..bar::BarTray::default()
        };
        state.tray_overflow.tx = workers.tray_overflow_tx.clone();
        state.catalog_tx = workers.catalog_tx.clone();
        state.recent_tx = workers.recent_tx.clone();
    }
    state
}

/// The live display name from `USERNAME`, falling back to `Openotch`.
fn live_user_name() -> String {
    bar::user_name_from(std::env::var("USERNAME").ok().as_deref())
}

/// Update a live surface after a display move, primary change or prefs change.
fn apply_surface(
    state: &mut bar::BarState,
    prefs: BarPrefs,
    spec: &SurfaceSpec,
    workers: &BarWorkers,
) {
    let previous_theme = state.theme;
    let previous_mode = state.mode;
    let previous_display = state.display.clone();
    let previous_width = state.bar_width;
    let previous_height = state.bar_height;
    let previous_display_width = state.display_width;
    let previous_display_height = state.display_height;
    let previous_origin_x = state.window_origin_x;
    let previous_origin_y = state.window_origin_y;
    let auto_hide_enabled = prefs.auto_hide && !state.auto_hide;
    state.mode = prefs.mode;
    state.theme = prefs.resolved;
    state.layout = prefs.layout;
    state.dock_size = prefs.dock_size;
    state.taskbar_tray = prefs.tray;
    state.accent = accent_for(&prefs);
    state.material_dynamic = prefs.material_dynamic;
    state.auto_hide = prefs.auto_hide;
    state.fullscreen = prefs.fullscreen;
    state.reduce_motion = prefs.reduce_motion;
    state.acrylic = prefs.acrylic;
    let next_preview = bar::preview::PreviewSettings {
        enabled: prefs.preview_enabled,
        size_percent: prefs.preview_size_percent,
        middle_click_close: prefs.preview_middle_click_close,
    };
    let _ = bar::preview::apply_settings(state, next_preview, 0);
    if auto_hide_enabled {
        apply_auto_hide(state, true);
    }
    state.display.clone_from(&spec.name);
    state.user_name = live_user_name();
    state.settings_available = crate::settings_available();
    state.is_primary = spec.primary;
    state.islands = islands_enabled(prefs.resolved, prefs.islands);
    state.bar_width = spec.width;
    state.bar_height = spec.height;
    state.display_width = spec.display_width;
    state.display_height = spec.display_height;
    state.window_origin_x = spec.placement.x;
    state.window_origin_y = spec.placement.y;
    state.edge_inset = edge_inset(prefs.resolved, prefs.islands);
    state.apps_tx = workers.apps_tx.clone();
    state.shell_tx = Some(workers.shell_tx.clone());
    state.focus_tx = workers.focus_tx.clone();
    state.search_tx = workers.search_tx.clone();
    state.search_action_tx = workers.search_action_tx.clone();
    state.search_overlay_tx = workers.search_overlay_tx.clone();
    state.query_ids = workers.query_ids.clone();
    state.search_engine = workers.search_engine.load();
    state.search_affordance = workers.search_affordance.load();
    state.clipboard_tx = workers.clipboard_tx.clone();
    state.overlay_id = overlay_id_for(&spec.name);
    state.pins_tx = workers.pins.clone();
    let pins = lock(&workers.pin_values).clone();
    state.apps.set_pins(&pins);
    state.sync_search_pins(&pins);
    state.start_pins_tx = workers.start_pins_tx.clone();
    let start_pins = lock(&workers.start_pin_values).clone();
    state.sync_start_pins(&start_pins);
    if spec.primary {
        state.tray.audio_tx = workers.audio_tx.clone();
        state.tray.radios_tx = workers.radios_tx.clone();
        state.tray.notifications_tx = workers.notifications_tx.clone();
        state.tray.brightness_tx = workers.brightness_tx.clone();
        state.tray.media_tx = workers.media_tx.clone();
        state.tray.network_tx = workers.network_tx.clone();
        state.tray.wifi_tx = workers.wifi_tx.clone();
        state.tray.bluetooth_tx = workers.bluetooth_tx.clone();
        state.tray.power_tx = workers.power_tx.clone();
        state.tray_overflow.tx = workers.tray_overflow_tx.clone();
        state.catalog_tx = workers.catalog_tx.clone();
        state.recent_tx = workers.recent_tx.clone();
    } else {
        state.tray = bar::BarTray::default();
        state.tray_overflow = bar::TrayOverflowUi::default();
        state.catalog = bar::BarCatalog::default();
        state.recent = bar::BarRecent::default();
        state.catalog_tx = None;
        state.recent_tx = None;
        state.catalog.requested = false;
        state.recent.requested = false;
    }
    state.preview_host_tx = workers.preview_host_tx.clone();
    state.preview_overlay = workers.preview_overlay.clone();
    state.app_menu_tx = workers.app_menu_tx.clone();
    let dismiss = if state.mode != previous_mode {
        Some(bar::preview::PreviewDismiss::ModeChanged)
    } else if state.theme != previous_theme {
        Some(bar::preview::PreviewDismiss::ThemeChanged)
    } else if state.display != previous_display
        || state.bar_width != previous_width
        || state.bar_height != previous_height
        || state.display_width != previous_display_width
        || state.display_height != previous_display_height
        || state.window_origin_x != previous_origin_x
        || state.window_origin_y != previous_origin_y
    {
        Some(bar::preview::PreviewDismiss::DisplayChanged)
    } else {
        None
    };
    if let Some(cause) = dismiss
        && !matches!(
            state.preview_state,
            bar::preview::PreviewState::Hidden { .. }
        )
    {
        let _ =
            bar::preview::apply_preview_event(state, bar::preview::PreviewEvent::Dismiss(cause), 0);
    }
    state.set_icon_book(Arc::clone(&workers.icon_book));
}

/// Lock one mutex without panicking on poisoning.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::mpsc::Receiver;

    use openotch_platform::media::{MediaCommand, MediaSnapshot};
    use openotch_platform::network::{NetworkCommand, NetworkSnapshot};
    use openotch_platform::power::PowerAction;
    use openotch_platform::recent::RecentCommand;
    use openotch_platform::taskbar::AppId;
    use openotch_platform::taskbar::CatalogCommand;
    use openotch_ui::rune::Display;

    use super::*;
    use crate::bar_workers::spawn_tray_fanout;

    #[derive(Default)]
    struct FakeRecord {
        display: String,
        primary: bool,
        theme: Option<Theme>,
        islands: bool,
        edge_inset: f32,
        width: f32,
        bar_height: f32,
        mode: BarMode,
        tray: bool,
        pins: Vec<String>,
        start_pins: Vec<String>,
        start_search_pinned: Vec<String>,
        catalog: bool,
        recent: bool,
        placement: Option<geometry::Rect>,
        fullscreen: bool,
    }

    struct FakeSurface {
        record: Arc<Mutex<FakeRecord>>,
        shown: Arc<AtomicBool>,
        closed: Arc<AtomicBool>,
        shows: Arc<AtomicUsize>,
        hides: Arc<AtomicUsize>,
    }

    impl BarSurface for FakeSurface {
        fn update_state(&self, apply: Box<dyn FnOnce(&mut bar::BarState) + Send>) {
            let mut state = bar::BarState::default();
            apply(&mut state);
            let start_pins = state.start_pin_ids();
            let start_search_pinned: Vec<String> = state
                .search
                .start_pinned
                .iter()
                .map(|id| id.as_str().to_owned())
                .collect();
            let mut record = lock(&self.record);
            record.display = state.display;
            record.primary = state.is_primary;
            record.theme = Some(state.theme);
            record.islands = state.islands;
            record.edge_inset = state.edge_inset;
            record.width = state.bar_width;
            record.bar_height = state.bar_height;
            record.mode = state.mode;
            record.tray = state.tray.audio_tx.is_some();
            record.pins = state.apps.pin_ids();
            record.start_pins = start_pins;
            record.start_search_pinned = start_search_pinned;
            record.catalog = state.catalog_tx.is_some();
            record.recent = state.recent_tx.is_some();
            record.fullscreen = state.fullscreen;
        }

        fn place(&self, rect: geometry::Rect) {
            lock(&self.record).placement = Some(rect);
        }

        fn show(&self) {
            self.shown.store(true, Ordering::SeqCst);
            self.shows.fetch_add(1, Ordering::SeqCst);
        }

        fn hide(&self) {
            self.hides.fetch_add(1, Ordering::SeqCst);
        }

        fn close(&self) {
            self.closed.store(true, Ordering::SeqCst);
        }
    }

    struct FakeFactory {
        created: AtomicUsize,
        surfaces: Mutex<Vec<Arc<FakeSurface>>>,
    }

    impl FakeFactory {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                created: AtomicUsize::new(0),
                surfaces: Mutex::new(Vec::new()),
            })
        }

        fn make(self: &Arc<Self>) -> LiveBarSet {
            self.make_with_pins(Vec::new(), None)
        }

        fn make_with_pins(
            self: &Arc<Self>,
            initial_pins: Vec<String>,
            persist: Option<PinsSink>,
        ) -> LiveBarSet {
            self.make_with_pin_lists(initial_pins, Vec::new(), persist, None)
        }

        fn make_with_pin_lists(
            self: &Arc<Self>,
            initial_pins: Vec<String>,
            initial_start_pins: Vec<String>,
            persist: Option<PinsSink>,
            persist_start: Option<StartPinsSink>,
        ) -> LiveBarSet {
            self.make_with(
                initial_pins,
                initial_start_pins,
                persist,
                persist_start,
                None,
            )
        }

        fn make_with_services(self: &Arc<Self>, live_services: &LiveServiceChannels) -> LiveBarSet {
            self.make_with(Vec::new(), Vec::new(), None, None, Some(live_services))
        }

        fn make_with(
            self: &Arc<Self>,
            initial_pins: Vec<String>,
            initial_start_pins: Vec<String>,
            persist: Option<PinsSink>,
            persist_start: Option<StartPinsSink>,
            live_services: Option<&LiveServiceChannels>,
        ) -> LiveBarSet {
            let factory = Arc::clone(self);
            LiveBarSet::new_with_pins(
                Box::new(move |_spec, _workers, _prefs, _roster| {
                    factory.created.fetch_add(1, Ordering::SeqCst);
                    let surface = Arc::new(FakeSurface {
                        record: Arc::new(Mutex::new(FakeRecord::default())),
                        shown: Arc::new(AtomicBool::new(false)),
                        closed: Arc::new(AtomicBool::new(false)),
                        shows: Arc::new(AtomicUsize::new(0)),
                        hides: Arc::new(AtomicUsize::new(0)),
                    });
                    lock(&factory.surfaces).push(Arc::clone(&surface));
                    Some(Box::new(FakeSurfaceHandle(surface)))
                }),
                initial_pins,
                initial_start_pins,
                persist,
                persist_start,
                live_services,
            )
        }
    }

    struct FakeSurfaceHandle(Arc<FakeSurface>);

    impl BarSurface for FakeSurfaceHandle {
        fn update_state(&self, apply: Box<dyn FnOnce(&mut bar::BarState) + Send>) {
            self.0.update_state(apply);
        }

        fn place(&self, rect: geometry::Rect) {
            self.0.place(rect);
        }

        fn show(&self) {
            self.0.show();
        }

        fn hide(&self) {
            self.0.hide();
        }

        fn close(&self) {
            self.0.close();
        }
    }

    fn display(name: &str, primary: bool, position: (i32, i32)) -> Display {
        Display {
            id: None,
            name: Some(String::from(name)),
            position,
            size: (1920, 1080),
            scale: 1.0,
            primary,
        }
    }

    fn prefs() -> BarPrefs {
        BarPrefs {
            mode: BarMode::Takeover,
            ..BarPrefs::default()
        }
    }

    fn fake_tray_channels() -> LiveServiceChannels {
        LiveServiceChannels {
            audio_tx: Some(mpsc::channel().0),
            media_tx: Some(mpsc::channel().0),
            radios_tx: Some(mpsc::channel().0),
            notifications_tx: Some(mpsc::channel().0),
            brightness_tx: Some(mpsc::channel().0),
            ..LiveServiceChannels::default()
        }
    }

    #[test]
    fn two_displays_open_two_surfaces_with_one_tray() {
        let factory = FakeFactory::new();
        let mut set = factory.make_with_services(&fake_tray_channels());
        let displays = [
            display("\\\\.\\DISPLAY1", true, (0, 0)),
            display("\\\\.\\DISPLAY2", false, (1920, 0)),
        ];
        set.show(&displays, prefs());
        assert_eq!(set.len(), 2);
        assert_eq!(factory.created.load(Ordering::SeqCst), 2);
        let records: Vec<_> = lock(&factory.surfaces)
            .iter()
            .map(|surface| {
                let record = lock(&surface.record);
                (
                    record.display.clone(),
                    record.primary,
                    record.tray,
                    record.width,
                )
            })
            .collect();
        assert!(
            records
                .iter()
                .any(|(_, primary, tray, _)| *primary && *tray)
        );
        assert!(
            records
                .iter()
                .filter(|(_, primary, tray, _)| !*primary && !*tray)
                .count()
                == 1
        );
    }

    #[test]
    fn unplug_closes_only_the_removed_surface_and_replug_reopens_it() {
        let factory = FakeFactory::new();
        let mut set = factory.make();
        let displays = [
            display("\\\\.\\DISPLAY1", true, (0, 0)),
            display("\\\\.\\DISPLAY2", false, (1920, 0)),
        ];
        set.show(&displays, prefs());
        assert_eq!(set.len(), 2);
        set.sync(&displays[..1], prefs());
        assert_eq!(set.len(), 1);
        assert!(
            lock(&factory.surfaces)[1].closed.load(Ordering::SeqCst),
            "the unplugged surface closes"
        );
        set.sync(&displays, prefs());
        assert_eq!(set.len(), 2);
        assert_eq!(
            factory.created.load(Ordering::SeqCst),
            3,
            "the replug opens one new surface and reuses the surviving one"
        );
    }

    #[test]
    fn a_primary_switch_moves_the_tray_owner_without_reopening() {
        let factory = FakeFactory::new();
        let mut set = factory.make_with_services(&fake_tray_channels());
        let displays = [
            display("\\\\.\\DISPLAY1", true, (0, 0)),
            display("\\\\.\\DISPLAY2", false, (1920, 0)),
        ];
        set.show(&displays, prefs());
        let primary = Arc::clone(&lock(&factory.surfaces)[0]);
        let secondary = Arc::clone(&lock(&factory.surfaces)[1]);
        let switched = [
            display("\\\\.\\DISPLAY1", false, (0, 0)),
            display("\\\\.\\DISPLAY2", true, (1920, 0)),
        ];
        set.sync(&switched, prefs());
        assert!(!lock(&primary.record).primary);
        assert!(!lock(&primary.record).tray);
        assert!(lock(&secondary.record).primary);
        assert!(lock(&secondary.record).tray);
        assert_eq!(factory.created.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn each_surface_is_pinned_to_its_own_display_bottom() {
        let factory = FakeFactory::new();
        let mut set = factory.make();
        let displays = [
            Display {
                size: (1920, 1080),
                scale: 1.0,
                ..display("\\\\.\\DISPLAY1", true, (0, 0))
            },
            Display {
                size: (2560, 1440),
                scale: 1.25,
                ..display("\\\\.\\DISPLAY2", false, (1920, 0))
            },
        ];
        set.show(&displays, prefs());
        let surfaces = lock(&factory.surfaces);
        assert_eq!(surfaces.len(), 2);
        let primary = lock(&surfaces[0].record)
            .placement
            .expect("the primary surface is placed");
        let secondary = lock(&surfaces[1].record)
            .placement
            .expect("the secondary surface is placed");
        assert_eq!(
            (primary.x, primary.y, primary.width, primary.height),
            (
                0.0,
                1080.0 - tokens::BAR_DOCK_WINDOW_HEIGHT,
                1920.0,
                tokens::BAR_DOCK_WINDOW_HEIGHT
            )
        );
        assert_eq!(primary.bottom(), 1080.0);
        // The 1.25 scale display is 2048 x 1152 logical points; the same
        // physical-bottom anchor applies on its own size, not the primary's.
        assert_eq!(secondary.width, 2048.0);
        assert_eq!(secondary.bottom(), 1152.0);
        assert_eq!(secondary.y, 1152.0 - tokens::BAR_DOCK_WINDOW_HEIGHT);
    }

    #[test]
    fn the_dock_overlay_is_only_as_tall_as_its_glass_and_the_other_themes_keep_the_menu_band() {
        let factory = FakeFactory::new();
        let mut set = factory.make();
        let displays = [display("\\\\.\\DISPLAY1", true, (0, 0))];
        let dock = prefs();
        set.show(&displays, dock);
        let dock_height = {
            let surfaces = lock(&factory.surfaces);
            lock(&surfaces[0].record)
                .placement
                .expect("the dock surface is placed")
                .height
        };
        assert_eq!(dock_height, tokens::BAR_DOCK_WINDOW_HEIGHT);
        assert!(dock_height < tokens::BAR_WINDOW_HEIGHT);

        let material = BarPrefs {
            resolved: Theme::Material,
            ..dock
        };
        set.sync(&displays, material);
        let menu_height = {
            let surfaces = lock(&factory.surfaces);
            lock(&surfaces[0].record)
                .placement
                .expect("the material surface is placed")
                .height
        };
        assert_eq!(menu_height, tokens::BAR_WINDOW_HEIGHT);
    }

    #[test]
    fn a_move_updates_width_without_opening_a_second_surface() {
        let factory = FakeFactory::new();
        let mut set = factory.make();
        let first = [display("\\\\.\\DISPLAY1", true, (0, 0))];
        set.show(&first, prefs());
        let moved = [Display {
            position: (1280, 0),
            size: (2560, 1440),
            scale: 1.25,
            ..display("\\\\.\\DISPLAY1", true, (1280, 0))
        }];
        set.sync(&moved, prefs());
        assert_eq!(factory.created.load(Ordering::SeqCst), 1);
        let surfaces = lock(&factory.surfaces);
        let record = lock(&surfaces[0].record);
        assert!(record.width > tokens::BAR_WIDTH);
        let placement = record.placement.expect("the moved surface is re-anchored");
        assert_eq!(placement.bottom(), 1152.0);
    }

    #[test]
    fn one_display_mode_keeps_only_the_preferred_surface() {
        let factory = FakeFactory::new();
        let mut set = factory.make();
        let displays = [
            display("\\\\.\\DISPLAY1", true, (0, 0)),
            display("\\\\.\\DISPLAY2", false, (1920, 0)),
        ];
        set.set_all_displays(false, &displays, prefs());
        set.set_preferred(Some(DisplayKey::Name(String::from("\\\\.\\display2"))));
        set.show(&displays, prefs());
        assert_eq!(set.len(), 1);
        let surfaces = lock(&factory.surfaces);
        let record = lock(&surfaces[0].record);
        assert_eq!(record.display, "\\\\.\\display2");
    }

    #[test]
    fn material_islands_take_the_island_overlay_and_leave_the_legacy_bar_alone() {
        assert_eq!(
            window_height(Theme::Material, true, 540.0),
            tokens::BAR_ISLAND_WINDOW_HEIGHT,
            "the Material islands keep the 540 pt floor at 2x"
        );
        assert_eq!(
            edge_inset(Theme::Material, true),
            tokens::BAR_ISLAND_MARGIN,
            "the Material plates sit on the measured 8 pt margin"
        );
        assert_eq!(
            window_height(Theme::Material, false, 1080.0),
            tokens::BAR_WINDOW_HEIGHT,
            "islands off keeps the legacy 44 pt body for Material"
        );
        for islands in [false, true] {
            assert_eq!(
                window_height(Theme::Haze, islands, 1080.0),
                744.0,
                "Haze always takes the adaptive overlay even with islands off"
            );
            assert_eq!(
                window_height(Theme::Haze, islands, 720.0),
                720.0,
                "Haze follows the logical display height"
            );
            assert_eq!(
                window_height(Theme::Haze, islands, 540.0),
                540.0,
                "Haze keeps the 540 pt floor"
            );
            assert_eq!(
                edge_inset(Theme::Haze, islands),
                tokens::BAR_ISLAND_MARGIN,
                "Haze always keeps its 8 pt island margin"
            );
        }
        assert_eq!(
            window_height(Theme::Nthing, false, 1080.0),
            744.0,
            "Nothing always takes the adaptive overlay even with islands off"
        );
        assert_eq!(
            window_height(Theme::Nthing, true, 1080.0),
            744.0,
            "Nothing ignores the islands switch"
        );
        assert_eq!(
            edge_inset(Theme::Nthing, false),
            tokens::BAR_THEME_BOTTOM_MARGIN,
            "Nothing keeps its 8 pt bottom margin"
        );
        assert_eq!(
            edge_inset(Theme::Nthing, true),
            tokens::BAR_THEME_BOTTOM_MARGIN,
            "Nothing keeps its 8 pt bottom margin regardless of islands"
        );
        assert_eq!(
            edge_inset(Theme::Material, false),
            tokens::BAR_BOTTOM_MARGIN,
            "islands off keeps the legacy Material margin"
        );
        assert_eq!(
            window_height(Theme::Ios, true, 540.0),
            tokens::BAR_ISLAND_WINDOW_HEIGHT
        );
        assert_eq!(
            window_height(Theme::Ios, false, 1080.0),
            tokens::BAR_DOCK_WINDOW_HEIGHT
        );
    }

    #[test]
    fn appbar_reservations_follow_the_approved_heights() {
        assert_eq!(
            bar::resting_height(Theme::Nthing, DockSize::Medium),
            tokens::BAR_NOTHING_HEIGHT + tokens::BAR_THEME_BOTTOM_MARGIN,
        );
        assert_eq!(bar::resting_height(Theme::Nthing, DockSize::Medium), 54.0);
        assert_eq!(
            bar::resting_height(Theme::Material, DockSize::Medium),
            tokens::BAR_HEIGHT,
        );
        assert_eq!(bar::resting_height(Theme::Material, DockSize::Medium), 44.0);
        assert_eq!(
            bar::islands_resting_height(Theme::Ios),
            tokens::BAR_ISLAND_HEIGHT + tokens::BAR_ISLAND_MARGIN,
        );
        assert_eq!(bar::islands_resting_height(Theme::Ios), 56.0);
        assert_eq!(
            bar::islands_resting_height(Theme::Material),
            tokens::M3E_ISLAND_HEIGHT + tokens::BAR_ISLAND_MARGIN,
        );
        assert_eq!(bar::islands_resting_height(Theme::Material), 60.0);
        assert_eq!(bar::islands_resting_height(Theme::Haze), 56.0);
        assert_eq!(bar::resting_height(Theme::Haze, DockSize::Medium), 56.0);
    }

    #[test]
    fn island_overlay_height_uses_each_displays_logical_scale() {
        for (theme, islands) in [
            (Theme::Ios, true),
            (Theme::Material, true),
            (Theme::Haze, false),
            (Theme::Haze, true),
            (Theme::Nthing, false),
            (Theme::Nthing, true),
        ] {
            assert_eq!(
                window_height(theme, islands, 1080.0),
                744.0,
                "{theme:?} at 100% clamps to the adaptive maximum"
            );
            assert_eq!(
                window_height(theme, islands, 720.0),
                720.0,
                "{theme:?} at 150% uses the logical height"
            );
            assert_eq!(
                window_height(theme, islands, 540.0),
                540.0,
                "{theme:?} at 200% keeps the 540 floor"
            );
        }
    }

    #[test]
    fn nothing_surfaces_use_the_adaptive_height_without_the_islands_flag() {
        let factory = FakeFactory::new();
        let mut set = factory.make();
        let displays = [
            Display {
                size: (1920, 1080),
                scale: 1.0,
                ..display("\\\\.\\DISPLAY1", true, (0, 0))
            },
            Display {
                size: (1920, 1080),
                scale: 1.5,
                ..display("\\\\.\\DISPLAY2", false, (1920, 0))
            },
            Display {
                size: (1920, 1080),
                scale: 2.0,
                ..display("\\\\.\\DISPLAY3", false, (3840, 0))
            },
        ];
        let nothing_prefs = BarPrefs {
            resolved: Theme::Nthing,
            islands: false,
            ..prefs()
        };
        set.show(&displays, nothing_prefs);
        let surfaces = lock(&factory.surfaces);
        assert_eq!(surfaces.len(), 3);
        let heights: Vec<_> = surfaces
            .iter()
            .map(|surface| {
                let record = lock(&surface.record);
                (
                    record
                        .placement
                        .expect("the Nothing surface is placed")
                        .height,
                    record.bar_height,
                )
            })
            .collect();
        assert_eq!(
            heights,
            vec![(744.0, 744.0), (720.0, 720.0), (540.0, 540.0)],
            "Nothing surfaces keep their own logical height in spec and state"
        );
    }

    #[test]
    fn haze_surfaces_use_the_island_height_and_inset_without_the_islands_flag() {
        let factory = FakeFactory::new();
        let mut set = factory.make();
        let displays = [display(r"\\.\DISPLAY1", true, (0, 0))];
        let haze_prefs = BarPrefs {
            resolved: Theme::Haze,
            islands: false,
            ..prefs()
        };
        set.show(&displays, haze_prefs);
        assert_eq!(set.len(), 1);
        let surfaces = lock(&factory.surfaces);
        let record = lock(&surfaces[0].record);
        assert_eq!(record.theme, Some(Theme::Haze));
        assert!(
            record.islands,
            "Haze draws the islands even when the stored flag is off"
        );
        assert_eq!(
            record.edge_inset,
            tokens::BAR_ISLAND_MARGIN,
            "Haze keeps the 8 pt island margin"
        );
        assert_eq!(
            record.placement.expect("the Haze surface is placed").height,
            744.0,
            "Haze takes the adaptive overlay height at 100%"
        );
        assert_eq!(record.bar_height, 744.0);
    }

    #[test]
    fn haze_places_the_same_bottom_overlay_as_the_ios_islands() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let scaled = Display {
                size: (1920, 1080),
                scale,
                ..display(r"\\.\DISPLAY1", true, (0, 0))
            };
            let ios = DisplayInfo::from_display(&scaled, Theme::Ios, true);
            let haze = DisplayInfo::from_display(&scaled, Theme::Haze, false);
            assert_eq!(
                haze.height, ios.height,
                "scale {scale}: Haze takes the same overlay height as the iOS islands"
            );
            assert_eq!(
                haze.placement, ios.placement,
                "scale {scale}: Haze sits on the same bottom rect as the iOS islands"
            );
            assert_eq!(
                edge_inset(Theme::Haze, false),
                edge_inset(Theme::Ios, true),
                "scale {scale}: Haze keeps the island bottom margin"
            );
        }
        let d = display(r"\\.\DISPLAY1", true, (0, 0));
        let haze = DisplayInfo::from_display(&d, Theme::Haze, false);
        assert_eq!(
            haze.placement.y + haze.placement.height,
            1080.0,
            "the Haze overlay reaches the physical bottom edge"
        );
    }

    #[test]
    fn islands_get_one_overlay_height_per_display_scale() {
        for theme in [Theme::Ios, Theme::Material, Theme::Haze] {
            let factory = FakeFactory::new();
            let mut set = factory.make();
            let displays = [
                Display {
                    size: (1920, 1080),
                    scale: 1.0,
                    ..display("\\\\.\\DISPLAY1", true, (0, 0))
                },
                Display {
                    size: (1920, 1080),
                    scale: 1.5,
                    ..display("\\\\.\\DISPLAY2", false, (1920, 0))
                },
                Display {
                    size: (1920, 1080),
                    scale: 2.0,
                    ..display("\\\\.\\DISPLAY3", false, (3840, 0))
                },
            ];
            let island_prefs = BarPrefs {
                resolved: theme,
                islands: true,
                ..prefs()
            };
            set.show(&displays, island_prefs);
            let surfaces = lock(&factory.surfaces);
            assert_eq!(surfaces.len(), 3);
            let heights: Vec<_> = surfaces
                .iter()
                .map(|surface| {
                    let record = lock(&surface.record);
                    (
                        record
                            .placement
                            .expect("the island surface is placed")
                            .height,
                        record.bar_height,
                    )
                })
                .collect();
            assert_eq!(
                heights,
                vec![(744.0, 744.0), (720.0, 720.0), (540.0, 540.0),],
                "{theme:?} surfaces keep their own logical height in spec and state"
            );
        }
    }

    #[test]
    fn media_tx_and_user_name_follow_the_primary_surface() {
        let (apps_tx, _apps_rx) = mpsc::sync_channel(1);
        let (shell_tx, _shell_rx) = mpsc::channel();
        let (media_tx, media_rx) = mpsc::channel();
        let workers = BarWorkers {
            apps_tx: Some(apps_tx),
            catalog_tx: None,
            icon_book: Default::default(),
            recent_tx: None,
            pins: None,
            pin_values: Arc::new(Mutex::new(Vec::new())),
            start_pins_tx: None,
            start_pin_values: Arc::new(Mutex::new(Vec::new())),
            shell_tx,
            audio_tx: None,
            radios_tx: None,
            notifications_tx: None,
            brightness_tx: None,
            media_tx: Some(media_tx),
            network_tx: None,
            wifi_tx: None,
            bluetooth_tx: None,
            tray_overflow_tx: None,
            power_tx: None,
            focus_tx: None,
            search_tx: None,
            search_action_tx: None,
            search_overlay_tx: None,
            query_ids: None,
            search_engine: Arc::new(AtomicSearchEngine::new(SearchEngine::Windows)),
            search_affordance: Arc::new(AtomicSearchAffordance::new(SearchAffordance::Field)),
            clipboard_tx: None,
            preview_host_tx: None,
            preview_overlay: None,
            app_menu_tx: None,
        };
        let primary = SurfaceSpec {
            name: String::from("\\\\.\\display1"),
            target: DisplayTarget::Primary,
            primary: true,
            width: 1920.0,
            height: 540.0,
            placement: geometry::Rect::new(0.0, 0.0, 1920.0, 540.0),
            follow_pointer: false,
            display_width: 0.0,
            display_height: 0.0,
        };
        let secondary = SurfaceSpec {
            name: String::from("\\\\.\\display2"),
            primary: false,
            ..primary.clone()
        };
        let mut primary_state = state_for(&primary, &workers, prefs());
        let mut secondary_state = state_for(&secondary, &workers, prefs());
        let expected_name = bar::user_name_from(std::env::var("USERNAME").ok().as_deref());
        assert_eq!(bar::BarState::default().user_name, "Openotch");
        assert_eq!(primary_state.user_name, expected_name);
        assert_eq!(secondary_state.user_name, expected_name);
        assert!(primary_state.tray.media_tx.is_some());
        assert!(secondary_state.tray.media_tx.is_none());
        assert_eq!(bar::user_name_from(None), "Openotch");
        assert_eq!(bar::user_name_from(Some("  ")), "Openotch");
        assert_eq!(bar::user_name_from(Some("  Ada  ")), "Ada");

        assert!(!primary_state.tray.request_media());
        assert_eq!(media_rx.try_recv(), Ok(MediaCommand::Refresh));
        assert!(media_rx.try_recv().is_err());

        apply_surface(&mut secondary_state, prefs(), &primary, &workers);
        assert!(
            secondary_state.tray.media_tx.is_some(),
            "a promoted surface owns the media channel"
        );
        assert!(!secondary_state.tray.request_media());
        assert_eq!(media_rx.try_recv(), Ok(MediaCommand::Refresh));
        apply_surface(&mut secondary_state, prefs(), &secondary, &workers);
        assert!(
            secondary_state.tray.media_tx.is_none(),
            "a demoted surface drops the media channel"
        );
        assert_eq!(secondary_state.tray.media, MediaSnapshot::empty());
    }

    #[test]
    fn all_displays_toggle_adds_and_removes_incrementally() {
        let factory = FakeFactory::new();
        let mut set = factory.make();
        let displays = [
            display("\\\\.\\DISPLAY1", true, (0, 0)),
            display("\\\\.\\DISPLAY2", false, (1920, 0)),
        ];
        set.set_all_displays(false, &displays, prefs());
        set.show(&displays, prefs());
        assert_eq!(set.len(), 1);
        set.set_all_displays(true, &displays, prefs());
        assert_eq!(set.len(), 2);
        set.set_all_displays(false, &displays, prefs());
        assert_eq!(set.len(), 1);
        assert_eq!(
            factory.created.load(Ordering::SeqCst),
            2,
            "one initial surface and one added when all displays turned on"
        );
    }

    #[test]
    fn power_tx_and_settings_availability_follow_the_primary_surface() {
        let (apps_tx, _apps_rx) = mpsc::sync_channel(1);
        let (shell_tx, _shell_rx) = mpsc::channel();
        let (power_tx, power_rx) = mpsc::channel();
        let workers = BarWorkers {
            apps_tx: Some(apps_tx),
            catalog_tx: None,
            icon_book: Default::default(),
            recent_tx: None,
            pins: None,
            pin_values: Arc::new(Mutex::new(Vec::new())),
            start_pins_tx: None,
            start_pin_values: Arc::new(Mutex::new(Vec::new())),
            shell_tx,
            audio_tx: None,
            radios_tx: None,
            notifications_tx: None,
            brightness_tx: None,
            media_tx: None,
            network_tx: None,
            wifi_tx: None,
            bluetooth_tx: None,
            tray_overflow_tx: None,
            power_tx: Some(power_tx),
            focus_tx: None,
            search_tx: None,
            search_action_tx: None,
            search_overlay_tx: None,
            query_ids: None,
            search_engine: Arc::new(AtomicSearchEngine::new(SearchEngine::Windows)),
            search_affordance: Arc::new(AtomicSearchAffordance::new(SearchAffordance::Field)),
            clipboard_tx: None,
            preview_host_tx: None,
            preview_overlay: None,
            app_menu_tx: None,
        };
        let primary = SurfaceSpec {
            name: String::from("primary"),
            target: DisplayTarget::Primary,
            primary: true,
            width: 1920.0,
            height: 540.0,
            placement: geometry::Rect::new(0.0, 0.0, 1920.0, 540.0),
            follow_pointer: false,
            display_width: 0.0,
            display_height: 0.0,
        };
        let secondary = SurfaceSpec {
            name: String::from("secondary"),
            primary: false,
            ..primary.clone()
        };
        let mut primary_state = state_for(&primary, &workers, prefs());
        let mut secondary_state = state_for(&secondary, &workers, prefs());
        assert!(primary_state.tray.power_available());
        assert!(!secondary_state.tray.power_available());
        assert!(!primary_state.settings_available);
        assert!(!secondary_state.settings_available);
        assert!(primary_state.send_power(PowerAction::Lock));
        assert_eq!(power_rx.try_recv(), Ok(PowerAction::Lock));
        apply_surface(&mut secondary_state, prefs(), &primary, &workers);
        assert!(secondary_state.tray.power_available());
        apply_surface(&mut secondary_state, prefs(), &secondary, &workers);
        assert!(secondary_state.tray.power_tx.is_none());
    }

    #[test]
    fn pending_settings_request_drains_once_for_the_ui_poll() {
        let pending = PendingSettings::default();
        assert!(!pending.take());
        pending.request();
        pending.request();
        assert!(pending.take(), "queued requests drain together");
        assert!(!pending.take(), "the poll drains the flag exactly once");
    }

    #[test]
    fn opening_settings_without_an_opener_sets_an_honest_notice() {
        let mut state = bar::BarState::default();
        assert!(
            !crate::settings_available(),
            "the test process installs no live settings opener"
        );
        assert!(!state.settings_available);
        assert!(crate::open_settings_from_ui(&mut state));
        assert_eq!(
            state.notice.as_deref(),
            Some("Settings are unavailable in this run")
        );
        assert!(
            !crate::open_settings_from_ui(&mut state),
            "the same notice changes nothing"
        );
    }

    fn wait_for_fake_pins(factory: &FakeFactory, expected: &[String]) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        loop {
            let matched = {
                let surfaces = lock(&factory.surfaces);
                surfaces.iter().all(|surface| {
                    let record = lock(&surface.record);
                    record.pins == expected
                })
            };
            if matched {
                return;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "pins did not reach the fake surface"
            );
            std::thread::yield_now();
        }
    }

    #[test]
    fn pins_worker_updates_surfaces_and_persists_sanitized_ids() {
        let factory = FakeFactory::new();
        let (sink_tx, sink_rx) = mpsc::channel::<Vec<String>>();
        let persist: PinsSink = Arc::new(move |pins: &[String]| {
            let _ = sink_tx.send(pins.to_vec());
        });
        let mut set = factory.make_with_pins(vec![String::from("notepad")], Some(persist));
        let displays = [display("\\\\.\\DISPLAY1", true, (0, 0))];
        set.show(&displays, prefs());
        wait_for_fake_pins(&factory, &[String::from("notepad")]);

        assert!(set.set_pins(&[
            String::from("  calculator "),
            String::new(),
            String::from("calculator"),
            String::from("bad\nid"),
            String::from("notepad"),
        ]));
        let persisted = sink_rx
            .recv_timeout(std::time::Duration::from_secs(2))
            .expect("sanitized pins reach the settings sink");
        assert_eq!(
            persisted,
            vec![String::from("calculator"), String::from("notepad")]
        );
        wait_for_fake_pins(
            &factory,
            &[String::from("calculator"), String::from("notepad")],
        );

        assert!(set.set_pins(&[]));
        let cleared = sink_rx
            .recv_timeout(std::time::Duration::from_secs(2))
            .expect("cleared pins reach the settings sink");
        assert!(cleared.is_empty());
        wait_for_fake_pins(&factory, &[]);
    }

    fn wait_for_fake_start_pins(factory: &FakeFactory, expected: &[String]) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        loop {
            let matched = {
                let surfaces = lock(&factory.surfaces);
                surfaces.iter().all(|surface| {
                    let record = lock(&surface.record);
                    record.start_pins == expected && record.start_search_pinned == expected
                })
            };
            if matched {
                return;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "Start pins did not reach the fake surface"
            );
            std::thread::yield_now();
        }
    }

    #[test]
    fn start_pins_worker_updates_surfaces_and_persists_sanitized_ids_without_dock_crosstalk() {
        let factory = FakeFactory::new();
        let (sink_tx, sink_rx) = mpsc::channel::<Vec<String>>();
        let persist_start: StartPinsSink = Arc::new(move |pins: &[String]| {
            let _ = sink_tx.send(pins.to_vec());
        });
        let (dock_tx, dock_rx) = mpsc::channel::<Vec<String>>();
        let persist_dock: PinsSink = Arc::new(move |pins: &[String]| {
            let _ = dock_tx.send(pins.to_vec());
        });
        let mut set = factory.make_with_pin_lists(
            vec![String::from("notepad")],
            vec![String::from("calc")],
            Some(persist_dock),
            Some(persist_start),
        );
        let displays = [display("\\\\.\\DISPLAY1", true, (0, 0))];
        set.show(&displays, prefs());
        wait_for_fake_pins(&factory, &[String::from("notepad")]);
        wait_for_fake_start_pins(&factory, &[String::from("calc")]);
        {
            let surfaces = lock(&factory.surfaces);
            let record = lock(&surfaces[0].record);
            assert_eq!(record.pins, vec![String::from("notepad")]);
        }

        assert!(set.set_start_pins(&[
            String::from("  calculator "),
            String::new(),
            String::from("calculator"),
            String::from("bad\nid"),
            String::from("unknown-app"),
        ]));
        let persisted = sink_rx
            .recv_timeout(std::time::Duration::from_secs(2))
            .expect("sanitized Start pins reach the Start settings sink");
        assert_eq!(
            persisted,
            vec![String::from("calculator"), String::from("unknown-app")]
        );
        wait_for_fake_start_pins(
            &factory,
            &[String::from("calculator"), String::from("unknown-app")],
        );
        assert_eq!(
            lock(&set.pins_handle()).as_slice(),
            &[String::from("notepad")],
            "Start pin writes never touch the dock pin list"
        );
        assert!(
            dock_rx.try_recv().is_err(),
            "Start pin writes never persist dock pins"
        );

        assert!(set.set_start_pins(&[]));
        let cleared = sink_rx
            .recv_timeout(std::time::Duration::from_secs(2))
            .expect("cleared Start pins reach the Start settings sink");
        assert!(cleared.is_empty());
        wait_for_fake_start_pins(&factory, &[]);
        assert_eq!(
            lock(&set.pins_handle()).as_slice(),
            &[String::from("notepad")]
        );
        assert!(dock_rx.try_recv().is_err());
        assert!(lock(&set.start_pins_handle()).is_empty());
    }

    #[test]
    fn catalog_and_recent_follow_the_primary_while_pins_follow_every_surface() {
        let (apps_tx, _apps_rx) = mpsc::sync_channel(1);
        let (catalog_tx, catalog_rx) = mpsc::sync_channel(2);
        let (recent_tx, recent_rx) = mpsc::sync_channel(2);
        let (pins_tx, pins_rx) = mpsc::channel();
        let (start_pins_tx, start_pins_rx) = mpsc::channel();
        let (shell_tx, _shell_rx) = mpsc::channel();
        let workers = BarWorkers {
            apps_tx: Some(apps_tx),
            catalog_tx: Some(catalog_tx),
            icon_book: Default::default(),
            recent_tx: Some(recent_tx),
            pins: Some(pins_tx),
            pin_values: Arc::new(Mutex::new(vec![String::from("notepad")])),
            start_pins_tx: Some(start_pins_tx),
            start_pin_values: Arc::new(Mutex::new(vec![String::from("calculator")])),
            shell_tx,
            audio_tx: None,
            radios_tx: None,
            notifications_tx: None,
            brightness_tx: None,
            media_tx: None,
            network_tx: None,
            wifi_tx: None,
            bluetooth_tx: None,
            tray_overflow_tx: None,
            power_tx: None,
            focus_tx: None,
            search_tx: None,
            search_action_tx: None,
            search_overlay_tx: None,
            query_ids: None,
            search_engine: Arc::new(AtomicSearchEngine::new(SearchEngine::Windows)),
            search_affordance: Arc::new(AtomicSearchAffordance::new(SearchAffordance::Field)),
            clipboard_tx: None,
            preview_host_tx: None,
            preview_overlay: None,
            app_menu_tx: None,
        };
        let primary = SurfaceSpec {
            name: String::from("primary"),
            target: DisplayTarget::Primary,
            primary: true,
            width: 1920.0,
            height: 540.0,
            placement: geometry::Rect::new(0.0, 0.0, 1920.0, 540.0),
            follow_pointer: false,
            display_width: 0.0,
            display_height: 0.0,
        };
        let secondary = SurfaceSpec {
            name: String::from("secondary"),
            primary: false,
            ..primary.clone()
        };
        let primary_state = state_for(&primary, &workers, prefs());
        let mut secondary_state = state_for(&secondary, &workers, prefs());
        let notepad = openotch_platform::taskbar::AppId::new("notepad");
        assert!(primary_state.catalog_tx.is_some());
        assert!(primary_state.recent_tx.is_some());
        assert!(primary_state.pins_tx.is_some());
        assert!(primary_state.start_pins_tx.is_some());
        assert!(secondary_state.catalog_tx.is_none());
        assert!(secondary_state.recent_tx.is_none());
        assert!(
            secondary_state.pins_tx.is_some(),
            "a pin toggle on any live surface must persist"
        );
        assert!(
            secondary_state.start_pins_tx.is_some(),
            "a Start pin toggle on any live surface must persist"
        );
        let calculator = openotch_platform::taskbar::AppId::new("calculator");
        assert!(primary_state.start_pins.iter().any(|id| id == &calculator));
        assert!(
            secondary_state
                .start_pins
                .iter()
                .any(|id| id == &calculator)
        );
        assert!(primary_state.search.is_start_pinned(&calculator));
        assert!(secondary_state.search.is_start_pinned(&calculator));
        assert!(primary_state.apps.is_pinned(&notepad));
        assert!(secondary_state.apps.is_pinned(&notepad));
        assert!(
            Arc::ptr_eq(&primary_state.icon_book, &workers.icon_book),
            "state_for wires the shared icon book"
        );
        assert!(Arc::ptr_eq(&secondary_state.icon_book, &workers.icon_book));

        primary_state
            .catalog_tx
            .as_ref()
            .expect("primary catalog sender")
            .try_send(CatalogCommand::Refresh)
            .expect("catalog refresh queued");
        assert_eq!(catalog_rx.try_recv(), Ok(CatalogCommand::Refresh));
        primary_state
            .recent_tx
            .as_ref()
            .expect("primary recent sender")
            .try_send(RecentCommand::Refresh)
            .expect("recent refresh queued");
        assert_eq!(recent_rx.try_recv(), Ok(RecentCommand::Refresh));
        primary_state
            .pins_tx
            .as_ref()
            .expect("primary pins sender")
            .send(vec![String::from("notepad")])
            .expect("pins queued");
        assert_eq!(pins_rx.try_recv(), Ok(vec![String::from("notepad")]));

        assert!(secondary_state.toggle_pin(&calculator));
        assert_eq!(
            pins_rx.try_recv(),
            Ok(vec![String::from("notepad"), String::from("calculator")]),
            "a pin toggle on a secondary surface reaches the shared pin channel"
        );
        secondary_state
            .start_pins_tx
            .as_ref()
            .expect("secondary Start pins sender")
            .send(vec![String::from("calculator")])
            .expect("Start pins queued");
        assert_eq!(
            start_pins_rx.try_recv(),
            Ok(vec![String::from("calculator")])
        );

        apply_surface(&mut secondary_state, prefs(), &primary, &workers);
        assert!(secondary_state.catalog_tx.is_some());
        assert!(secondary_state.recent_tx.is_some());
        assert!(secondary_state.pins_tx.is_some());
        assert!(secondary_state.start_pins_tx.is_some());
        assert!(
            secondary_state
                .start_pins
                .iter()
                .any(|id| id == &calculator)
        );
        apply_surface(&mut secondary_state, prefs(), &secondary, &workers);
        assert!(secondary_state.catalog_tx.is_none());
        assert!(secondary_state.recent_tx.is_none());
        assert!(secondary_state.pins_tx.is_some());
        assert!(secondary_state.start_pins_tx.is_some());
        assert!(
            secondary_state
                .start_pins
                .iter()
                .any(|id| id == &calculator),
            "Start pins survive a demotion re-skin"
        );
        assert!(secondary_state.catalog.error.is_none());
        assert!(secondary_state.recent.error.is_none());
        assert!(!secondary_state.catalog.requested);
        assert!(!secondary_state.recent.requested);
        assert!(Arc::ptr_eq(&secondary_state.icon_book, &workers.icon_book));

        let host = SearchHost::default();
        crate::search_host::apply_bar_channels(&mut secondary_state, &host, &workers);
        assert!(
            Arc::ptr_eq(&secondary_state.icon_book, &host.icon_book),
            "apply_bar_channels replaces the surface icon book with the host book"
        );
    }

    #[test]
    fn media_fanout_uploads_artwork_inside_the_ui_update() {
        struct MediaSurface {
            done: mpsc::Sender<(bool, String)>,
        }
        impl BarSurface for MediaSurface {
            fn update_state(&self, apply: Box<dyn FnOnce(&mut bar::BarState) + Send>) {
                let mut state = bar::BarState::default();
                apply(&mut state);
                let _ = self.done.send((
                    state.tray.media_art.is_some(),
                    state.tray.media.title.clone(),
                ));
            }
            fn place(&self, _rect: geometry::Rect) {}
            fn show(&self) {}
            fn close(&self) {}
        }
        let (tx, rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        let surfaces = Arc::new(Mutex::new(vec![SurfaceEntry {
            key: DisplayKey::Name(String::from("test")),
            name: String::from("\\\\.\\display1"),
            primary: true,
            surface: Box::new(MediaSurface { done: done_tx }),
        }]));
        spawn_tray_fanout(
            "openotch-test-media",
            rx,
            Arc::clone(&surfaces),
            |state: &mut bar::BarState, snapshot: MediaSnapshot| state.tray.apply_media(snapshot),
        );
        tx.send(bar::BarTray::fixture_media_with_art())
            .expect("send media snapshot");
        let (has_art, title) = done_rx.recv().expect("surface updated");
        assert!(has_art, "the fanout uploads artwork through apply_media");
        assert_eq!(title, "Headless Fixture");
    }

    fn focus_spec(name: &str) -> SurfaceSpec {
        SurfaceSpec {
            name: String::from(name),
            target: DisplayTarget::Primary,
            primary: true,
            width: 1920.0,
            height: 540.0,
            placement: geometry::Rect::new(0.0, 540.0, 1920.0, 540.0),
            follow_pointer: false,
            display_width: 0.0,
            display_height: 0.0,
        }
    }

    fn workers_with_focus(focus_tx: Option<Sender<FocusCommand>>) -> BarWorkers {
        let (shell_tx, _shell_rx) = mpsc::channel();
        BarWorkers {
            apps_tx: None,
            catalog_tx: None,
            icon_book: Default::default(),
            recent_tx: None,
            pins: None,
            pin_values: Arc::new(Mutex::new(Vec::new())),
            start_pins_tx: None,
            start_pin_values: Arc::new(Mutex::new(Vec::new())),
            shell_tx,
            audio_tx: None,
            radios_tx: None,
            notifications_tx: None,
            brightness_tx: None,
            media_tx: None,
            network_tx: None,
            wifi_tx: None,
            bluetooth_tx: None,
            tray_overflow_tx: None,
            power_tx: None,
            focus_tx,
            search_tx: None,
            search_action_tx: None,
            search_overlay_tx: None,
            query_ids: None,
            search_engine: Arc::new(AtomicSearchEngine::new(SearchEngine::Windows)),
            search_affordance: Arc::new(AtomicSearchAffordance::new(SearchAffordance::Field)),
            clipboard_tx: None,
            preview_host_tx: None,
            preview_overlay: None,
            app_menu_tx: None,
        }
    }

    #[test]
    fn preview_settings_reach_surface_state_and_update_on_apply() {
        let workers = workers_with_focus(None);
        let spec = focus_spec("primary");
        let prefs = BarPrefs {
            preview_enabled: false,
            preview_size_percent: 150,
            preview_middle_click_close: true,
            ..prefs()
        };
        let mut state = state_for(&spec, &workers, prefs);
        assert_eq!(
            state.preview_settings,
            bar::preview::PreviewSettings {
                enabled: false,
                size_percent: 150,
                middle_click_close: true,
            }
        );
        let updated = BarPrefs {
            preview_enabled: true,
            preview_size_percent: 200,
            preview_middle_click_close: false,
            ..prefs
        };
        apply_surface(&mut state, updated, &spec, &workers);
        assert_eq!(
            state.preview_settings,
            bar::preview::PreviewSettings {
                enabled: true,
                size_percent: 200,
                middle_click_close: false,
            }
        );
        assert!(BarPrefs::default().preview_enabled);
        assert_eq!(
            BarPrefs::default().preview_size_percent,
            openotch_shell::config::DEFAULT_PREVIEW_SIZE_PERCENT
        );
        assert!(!BarPrefs::default().preview_middle_click_close);

        let app = openotch_platform::taskbar::AppId::new("calc");
        let (host_tx, host_rx) = mpsc::sync_channel(4);
        let shown = Arc::new(Mutex::new(bar::BarState {
            visibility: bar::State::Shown,
            preview_state: bar::preview::PreviewState::Shown {
                app: app.clone(),
                windows: bar::preview::PreviewWindows::Ready {
                    windows: Vec::new(),
                    overflow: 0,
                },
                pointer: bar::preview::PreviewPointer::Icon,
                hover_target: Some(app),
                scale_percent: 100,
            },
            preview_host_tx: Some(host_tx),
            ..bar::BarState::default()
        }));
        let idle = Arc::new(Mutex::new(bar::BarState::default()));
        let surfaces = Mutex::new(vec![
            SurfaceEntry::test_entry("primary", Arc::clone(&shown)),
            SurfaceEntry::test_entry("secondary", Arc::clone(&idle)),
        ]);
        let disabled = bar::preview::PreviewSettings {
            enabled: false,
            size_percent: 150,
            middle_click_close: true,
        };
        crate::bar_workers::apply_preview_settings(&surfaces, disabled);
        assert_eq!(lock(&shown).preview_settings, disabled);
        assert_eq!(lock(&idle).preview_settings, disabled);
        assert!(matches!(
            &lock(&shown).preview_state,
            bar::preview::PreviewState::Hidden { .. }
        ));
        assert_eq!(
            host_rx.try_recv(),
            Ok(openotch_platform::preview::PreviewCommand::Hide)
        );
    }

    #[test]
    fn bar_overlay_options_keep_regions_and_on_demand_keys() {
        let spec = focus_spec("\\\\.\\display1");
        let options = bar_overlay_options(&spec, prefs());
        assert_eq!(options.input, OverlayInput::Regions);
        assert_eq!(options.keys, KeyPolicy::OnDemand);
        assert_eq!(options.display, DisplayTarget::Primary);
        assert_eq!(options.follow_pointer, spec.follow_pointer);
        match options.placement {
            Some(OverlayPlacement::Rect {
                x,
                y,
                width,
                height,
            }) => {
                assert_eq!((x, y), (spec.placement.x, spec.placement.y));
                assert_eq!(
                    (width, height),
                    (spec.placement.width, spec.placement.height)
                );
            }
            other => panic!("expected the pinned rect placement, got {other:?}"),
        }
    }

    #[test]
    fn focus_tx_and_overlay_id_reach_state_and_emit_commands() {
        let (focus_tx, focus_rx) = mpsc::channel::<FocusCommand>();
        let workers = workers_with_focus(Some(focus_tx));
        let spec = focus_spec("primary");
        let owner = overlay_id_for("primary");
        assert_ne!(owner, OverlayFocusId(0));
        assert_eq!(owner, overlay_id_for("primary"), "the owner id is stable");
        let mut state = state_for(&spec, &workers, prefs());
        assert_eq!(state.overlay_id, owner);
        assert!(state.focus_tx.is_some());
        state.arm_focus();
        assert_eq!(focus_rx.try_recv(), Ok(FocusCommand::Arm { owner }));
        let mut tx = openotch_ui::rune::Tx::default();
        bar::overlay_focus(&mut state, true, &mut tx);
        assert_eq!(
            focus_rx.try_recv(),
            Ok(FocusCommand::OverlayFocused { owner })
        );
        bar::overlay_focus(&mut state, false, &mut tx);
        assert_eq!(
            focus_rx.try_recv(),
            Ok(FocusCommand::OverlayBlurred { owner })
        );
        assert!(
            focus_rx.try_recv().is_err(),
            "focus loss never sends Release"
        );
        apply_surface(&mut state, prefs(), &spec, &workers);
        assert!(state.focus_tx.is_some());
        assert_eq!(state.overlay_id, owner);
        state.release_focus();
        assert_eq!(focus_rx.try_recv(), Ok(FocusCommand::Release { owner }));
    }

    #[test]
    fn fake_focus_bridge_reaches_the_surface_state_closure_and_dismisses_start() {
        struct StateSurface(Arc<Mutex<bar::BarState>>);
        impl BarSurface for StateSurface {
            fn update_state(&self, apply: Box<dyn FnOnce(&mut bar::BarState) + Send>) {
                apply(&mut lock(&self.0));
            }
            fn place(&self, _rect: geometry::Rect) {}
            fn show(&self) {}
            fn close(&self) {}
        }
        let owner = overlay_id_for("primary");
        let state = Arc::new(Mutex::new(bar::BarState {
            overlay_id: owner,
            flyout: bar::FlyoutState::open(
                bar::FlyoutKind::Start,
                geometry::Rect::new(0.0, 0.0, 100.0, 40.0),
            ),
            ..bar::BarState::default()
        }));
        let surfaces = Arc::new(Mutex::new(vec![SurfaceEntry {
            key: DisplayKey::Name(String::from("primary")),
            name: String::from("primary"),
            primary: true,
            surface: Box::new(StateSurface(Arc::clone(&state))),
        }]));
        let (event_tx, event_rx) = mpsc::channel::<openotch_platform::focus::FocusEvent>();
        let (done_tx, done_rx) = mpsc::channel::<()>();
        let sink = Arc::clone(&surfaces);
        assert!(crate::focus_bridge::spawn_bridge(event_rx, move |event| {
            for entry in lock(&sink).iter() {
                let event = event.clone();
                entry.update_state(Box::new(move |state| {
                    crate::focus_bridge::apply_focus_event(state, event);
                }));
            }
            let _ = done_tx.send(());
        }));
        event_tx
            .send(openotch_platform::focus::FocusEvent::FocusLost { owner })
            .expect("focus event queued");
        done_rx
            .recv_timeout(std::time::Duration::from_secs(2))
            .expect("fake bridge reached the surface closure");
        assert!(
            !lock(&state).flyout.is_open(),
            "FocusLost dismisses the open Start panel through the surface state closure"
        );
    }

    #[test]
    fn network_tx_and_snapshot_follow_the_primary_surface() {
        let (shell_tx, _shell_rx) = mpsc::channel();
        let (network_tx, network_rx) = mpsc::channel();
        let workers = BarWorkers {
            apps_tx: None,
            catalog_tx: None,
            icon_book: Default::default(),
            recent_tx: None,
            pins: None,
            pin_values: Arc::new(Mutex::new(Vec::new())),
            start_pins_tx: None,
            start_pin_values: Arc::new(Mutex::new(Vec::new())),
            shell_tx,
            audio_tx: None,
            radios_tx: None,
            notifications_tx: None,
            brightness_tx: None,
            media_tx: None,
            network_tx: Some(network_tx),
            wifi_tx: None,
            bluetooth_tx: None,
            tray_overflow_tx: None,
            power_tx: None,
            focus_tx: None,
            search_tx: None,
            search_action_tx: None,
            search_overlay_tx: None,
            query_ids: None,
            search_engine: Arc::new(AtomicSearchEngine::new(SearchEngine::Windows)),
            search_affordance: Arc::new(AtomicSearchAffordance::new(SearchAffordance::Field)),
            clipboard_tx: None,
            preview_host_tx: None,
            preview_overlay: None,
            app_menu_tx: None,
        };
        let primary = SurfaceSpec {
            name: String::from("primary"),
            target: DisplayTarget::Primary,
            primary: true,
            width: 1920.0,
            height: 540.0,
            placement: geometry::Rect::new(0.0, 0.0, 1920.0, 540.0),
            follow_pointer: false,
            display_width: 0.0,
            display_height: 0.0,
        };
        let secondary = SurfaceSpec {
            name: String::from("secondary"),
            primary: false,
            ..primary.clone()
        };
        let mut primary_state = state_for(&primary, &workers, prefs());
        let mut secondary_state = state_for(&secondary, &workers, prefs());
        assert!(primary_state.tray.network_tx.is_some());
        assert!(secondary_state.tray.network_tx.is_none());
        assert_eq!(primary_state.tray.network, NetworkSnapshot::empty());
        assert!(!primary_state.tray.request_network());
        assert_eq!(network_rx.try_recv(), Ok(NetworkCommand::Refresh));
        assert!(network_rx.try_recv().is_err());

        apply_surface(&mut secondary_state, prefs(), &primary, &workers);
        assert!(
            secondary_state.tray.network_tx.is_some(),
            "a promoted surface owns the network channel"
        );
        apply_surface(&mut secondary_state, prefs(), &secondary, &workers);
        assert!(
            secondary_state.tray.network_tx.is_none(),
            "a demoted surface drops the network channel"
        );
        assert_eq!(secondary_state.tray.network, NetworkSnapshot::empty());

        struct NetworkSurface {
            done: mpsc::Sender<(bool, NetworkSnapshot)>,
        }
        impl BarSurface for NetworkSurface {
            fn update_state(&self, apply: Box<dyn FnOnce(&mut bar::BarState) + Send>) {
                let mut state = bar::BarState::default();
                apply(&mut state);
                let _ = self.done.send((state.is_primary, state.tray.network));
            }
            fn place(&self, _rect: geometry::Rect) {}
            fn show(&self) {}
            fn close(&self) {}
        }
        let (snapshot_tx, snapshot_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        let surfaces = Arc::new(Mutex::new(vec![
            SurfaceEntry {
                key: DisplayKey::Name(String::from("primary")),
                name: String::from("\\\\.\\display1"),
                primary: true,
                surface: Box::new(NetworkSurface {
                    done: done_tx.clone(),
                }),
            },
            SurfaceEntry {
                key: DisplayKey::Name(String::from("secondary")),
                name: String::from("\\\\.\\display2"),
                primary: false,
                surface: Box::new(NetworkSurface { done: done_tx }),
            },
        ]));
        spawn_tray_fanout(
            "openotch-test-network",
            snapshot_rx,
            Arc::clone(&surfaces),
            |state: &mut bar::BarState, snapshot: NetworkSnapshot| state.tray.network = snapshot,
        );
        let snapshot = NetworkSnapshot::connected("Ethernet");
        snapshot_tx
            .send(snapshot.clone())
            .expect("send network snapshot");
        let (primary_flag, received) = done_rx.recv().expect("primary surface updated");
        assert!(
            primary_flag,
            "only the primary surface carries the network snapshot"
        );
        assert_eq!(received, snapshot);
        assert!(
            done_rx.try_recv().is_err(),
            "secondary surfaces keep the headless fixture"
        );
    }

    #[test]
    fn wifi_tx_and_snapshot_follow_the_primary_surface() {
        use openotch_platform::wifi::{WifiCommand, WifiSnapshot};

        let (shell_tx, _shell_rx) = mpsc::channel();
        let (wifi_tx, wifi_rx) = mpsc::channel();
        let workers = BarWorkers {
            apps_tx: None,
            catalog_tx: None,
            icon_book: Default::default(),
            recent_tx: None,
            pins: None,
            pin_values: Arc::new(Mutex::new(Vec::new())),
            start_pins_tx: None,
            start_pin_values: Arc::new(Mutex::new(Vec::new())),
            shell_tx,
            audio_tx: None,
            radios_tx: None,
            notifications_tx: None,
            brightness_tx: None,
            media_tx: None,
            network_tx: None,
            wifi_tx: Some(wifi_tx),
            bluetooth_tx: None,
            tray_overflow_tx: None,
            power_tx: None,
            focus_tx: None,
            search_tx: None,
            search_action_tx: None,
            search_overlay_tx: None,
            query_ids: None,
            search_engine: Arc::new(AtomicSearchEngine::new(SearchEngine::Windows)),
            search_affordance: Arc::new(AtomicSearchAffordance::new(SearchAffordance::Field)),
            clipboard_tx: None,
            preview_host_tx: None,
            preview_overlay: None,
            app_menu_tx: None,
        };
        let primary = SurfaceSpec {
            name: String::from("primary"),
            target: DisplayTarget::Primary,
            primary: true,
            width: 1920.0,
            height: 540.0,
            placement: geometry::Rect::new(0.0, 0.0, 1920.0, 540.0),
            follow_pointer: false,
            display_width: 0.0,
            display_height: 0.0,
        };
        let secondary = SurfaceSpec {
            name: String::from("secondary"),
            primary: false,
            ..primary.clone()
        };
        let mut primary_state = state_for(&primary, &workers, prefs());
        let mut secondary_state = state_for(&secondary, &workers, prefs());
        assert!(primary_state.tray.wifi_tx.is_some());
        assert!(secondary_state.tray.wifi_tx.is_none());
        assert_eq!(primary_state.tray.wifi, WifiSnapshot::empty());
        assert!(!primary_state.tray.request_wifi());
        assert_eq!(wifi_rx.try_recv(), Ok(WifiCommand::Refresh));
        assert!(wifi_rx.try_recv().is_err());

        apply_surface(&mut secondary_state, prefs(), &primary, &workers);
        assert!(
            secondary_state.tray.wifi_tx.is_some(),
            "a promoted surface owns the Wi-Fi channel"
        );
        apply_surface(&mut secondary_state, prefs(), &secondary, &workers);
        assert!(
            secondary_state.tray.wifi_tx.is_none(),
            "a demoted surface drops the Wi-Fi channel"
        );
        assert_eq!(secondary_state.tray.wifi, WifiSnapshot::empty());

        struct WifiSurface {
            done: mpsc::Sender<(bool, WifiSnapshot)>,
        }
        impl BarSurface for WifiSurface {
            fn update_state(&self, apply: Box<dyn FnOnce(&mut bar::BarState) + Send>) {
                let mut state = bar::BarState::default();
                apply(&mut state);
                let _ = self.done.send((state.is_primary, state.tray.wifi));
            }
            fn place(&self, _rect: geometry::Rect) {}
            fn show(&self) {}
            fn close(&self) {}
        }
        let (snapshot_tx, snapshot_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        let surfaces = Arc::new(Mutex::new(vec![
            SurfaceEntry {
                key: DisplayKey::Name(String::from("primary")),
                name: String::from("\\\\.\\display1"),
                primary: true,
                surface: Box::new(WifiSurface {
                    done: done_tx.clone(),
                }),
            },
            SurfaceEntry {
                key: DisplayKey::Name(String::from("secondary")),
                name: String::from("\\\\.\\display2"),
                primary: false,
                surface: Box::new(WifiSurface { done: done_tx }),
            },
        ]));
        spawn_tray_fanout(
            "openotch-test-wifi",
            snapshot_rx,
            Arc::clone(&surfaces),
            |state: &mut bar::BarState, snapshot: WifiSnapshot| {
                let _ = state.apply_wifi_snapshot(snapshot);
            },
        );
        let snapshot = WifiSnapshot::unavailable("Access denied by Windows");
        snapshot_tx
            .send(snapshot.clone())
            .expect("send Wi-Fi snapshot");
        let (primary_flag, received) = done_rx.recv().expect("primary surface updated");
        assert!(
            primary_flag,
            "only the primary surface carries the Wi-Fi snapshot"
        );
        assert_eq!(received, snapshot);
        assert!(
            done_rx.try_recv().is_err(),
            "secondary surfaces keep the headless fixture"
        );
    }

    #[test]
    fn wifi_panel_close_stops_watching_and_snapshot_clears_password_and_connecting() {
        use openotch_platform::wifi::{WifiCommand, WifiConnection, WifiSnapshot};

        let (shell_tx, _shell_rx) = mpsc::channel();
        let (wifi_tx, wifi_rx) = mpsc::channel();
        let workers = BarWorkers {
            apps_tx: None,
            catalog_tx: None,
            icon_book: Default::default(),
            recent_tx: None,
            pins: None,
            pin_values: Arc::new(Mutex::new(Vec::new())),
            start_pins_tx: None,
            start_pin_values: Arc::new(Mutex::new(Vec::new())),
            shell_tx,
            audio_tx: None,
            radios_tx: None,
            notifications_tx: None,
            brightness_tx: None,
            media_tx: None,
            network_tx: None,
            wifi_tx: Some(wifi_tx),
            bluetooth_tx: None,
            tray_overflow_tx: None,
            power_tx: None,
            focus_tx: None,
            search_tx: None,
            search_action_tx: None,
            search_overlay_tx: None,
            query_ids: None,
            search_engine: Arc::new(AtomicSearchEngine::new(SearchEngine::Windows)),
            search_affordance: Arc::new(AtomicSearchAffordance::new(SearchAffordance::Field)),
            clipboard_tx: None,
            preview_host_tx: None,
            preview_overlay: None,
            app_menu_tx: None,
        };
        let primary = SurfaceSpec {
            name: String::from("primary"),
            target: DisplayTarget::Primary,
            primary: true,
            width: 1920.0,
            height: 540.0,
            placement: geometry::Rect::new(0.0, 0.0, 1920.0, 540.0),
            follow_pointer: false,
            display_width: 0.0,
            display_height: 0.0,
        };
        let mut state = state_for(&primary, &workers, prefs());
        state.quick_page = bar::QuickPage::Wifi;
        state.wifi_watching = true;
        state.wifi_password.open = true;
        state.wifi_password.ssid = String::from("Cafe Secure");
        state.wifi_password.edit.replace_text("hidden-secret");
        state.wifi_connecting = Some(bar::WifiConnecting {
            ssid: String::from("Office 5G"),
            deadline: 16.0,
        });
        assert!(bar::dismiss_transient(
            &mut state,
            bar::DismissReason::Action
        ));
        assert_eq!(
            wifi_rx.try_recv(),
            Ok(WifiCommand::SetWatching { active: false }),
            "panel close stops the open-only watcher"
        );
        assert_eq!(state.quick_page, bar::QuickPage::Root);
        assert!(
            !state.wifi_password.open,
            "panel close clears the password editor"
        );
        assert!(state.wifi_password.edit.text.is_empty());
        assert!(state.wifi_connecting.is_none());

        // A confirming worker snapshot clears the optimistic connecting state.
        state.wifi_connecting = Some(bar::WifiConnecting {
            ssid: String::from("Office 5G"),
            deadline: 16.0,
        });
        let mut snapshot = state.tray.wifi.clone();
        snapshot.connected = Some(WifiConnection {
            ssid: String::from("Office 5G"),
            signal: Some(70),
        });
        assert!(state.apply_wifi_snapshot(snapshot));
        assert!(state.wifi_connecting.is_none());
        assert_eq!(
            state.tray.wifi.connected.as_ref().map(|c| c.ssid.as_str()),
            Some("Office 5G")
        );
        let unavailable = WifiSnapshot::unavailable("Access denied by Windows");
        assert!(state.apply_wifi_snapshot(unavailable.clone()));
        assert_eq!(state.tray.wifi, unavailable);
    }

    #[test]
    fn bluetooth_tx_and_snapshot_follow_the_primary_surface() {
        use openotch_platform::bluetooth::{BluetoothCommand, BluetoothSnapshot};

        let (shell_tx, _shell_rx) = mpsc::channel();
        let (bluetooth_tx, bluetooth_rx) = mpsc::channel();
        let workers = BarWorkers {
            apps_tx: None,
            catalog_tx: None,
            icon_book: Default::default(),
            recent_tx: None,
            pins: None,
            pin_values: Arc::new(Mutex::new(Vec::new())),
            start_pins_tx: None,
            start_pin_values: Arc::new(Mutex::new(Vec::new())),
            shell_tx,
            audio_tx: None,
            radios_tx: None,
            notifications_tx: None,
            brightness_tx: None,
            media_tx: None,
            network_tx: None,
            wifi_tx: None,
            bluetooth_tx: Some(bluetooth_tx),
            tray_overflow_tx: None,
            power_tx: None,
            focus_tx: None,
            search_tx: None,
            search_action_tx: None,
            search_overlay_tx: None,
            query_ids: None,
            search_engine: Arc::new(AtomicSearchEngine::new(SearchEngine::Windows)),
            search_affordance: Arc::new(AtomicSearchAffordance::new(SearchAffordance::Field)),
            clipboard_tx: None,
            preview_host_tx: None,
            preview_overlay: None,
            app_menu_tx: None,
        };
        let primary = SurfaceSpec {
            name: String::from("primary"),
            target: DisplayTarget::Primary,
            primary: true,
            width: 1920.0,
            height: 540.0,
            placement: geometry::Rect::new(0.0, 0.0, 1920.0, 540.0),
            follow_pointer: false,
            display_width: 0.0,
            display_height: 0.0,
        };
        let secondary = SurfaceSpec {
            name: String::from("secondary"),
            primary: false,
            ..primary.clone()
        };
        let mut primary_state = state_for(&primary, &workers, prefs());
        let mut secondary_state = state_for(&secondary, &workers, prefs());
        assert!(primary_state.tray.bluetooth_tx.is_some());
        assert!(secondary_state.tray.bluetooth_tx.is_none());
        assert_eq!(primary_state.tray.bluetooth, BluetoothSnapshot::empty());
        assert!(!primary_state.tray.request_bluetooth());
        assert_eq!(bluetooth_rx.try_recv(), Ok(BluetoothCommand::Refresh));
        assert!(bluetooth_rx.try_recv().is_err());

        apply_surface(&mut secondary_state, prefs(), &primary, &workers);
        assert!(
            secondary_state.tray.bluetooth_tx.is_some(),
            "a promoted surface owns the Bluetooth channel"
        );
        apply_surface(&mut secondary_state, prefs(), &secondary, &workers);
        assert!(
            secondary_state.tray.bluetooth_tx.is_none(),
            "a demoted surface drops the Bluetooth channel"
        );
        assert_eq!(secondary_state.tray.bluetooth, BluetoothSnapshot::empty());

        struct BluetoothSurface {
            done: mpsc::Sender<(bool, BluetoothSnapshot)>,
        }
        impl BarSurface for BluetoothSurface {
            fn update_state(&self, apply: Box<dyn FnOnce(&mut bar::BarState) + Send>) {
                let mut state = bar::BarState::default();
                apply(&mut state);
                let _ = self.done.send((state.is_primary, state.tray.bluetooth));
            }
            fn place(&self, _rect: geometry::Rect) {}
            fn show(&self) {}
            fn close(&self) {}
        }
        let (snapshot_tx, snapshot_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        let surfaces = Arc::new(Mutex::new(vec![
            SurfaceEntry {
                key: DisplayKey::Name(String::from("primary")),
                name: String::from("\\\\.\\display1"),
                primary: true,
                surface: Box::new(BluetoothSurface {
                    done: done_tx.clone(),
                }),
            },
            SurfaceEntry {
                key: DisplayKey::Name(String::from("secondary")),
                name: String::from("\\\\.\\display2"),
                primary: false,
                surface: Box::new(BluetoothSurface { done: done_tx }),
            },
        ]));
        spawn_tray_fanout(
            "openotch-test-bluetooth",
            snapshot_rx,
            Arc::clone(&surfaces),
            |state: &mut bar::BarState, snapshot: BluetoothSnapshot| {
                let _ = state.apply_bluetooth_snapshot(snapshot);
            },
        );
        let snapshot = bar::BarTray::fixture_bluetooth();
        snapshot_tx
            .send(snapshot.clone())
            .expect("send Bluetooth snapshot");
        let (primary_flag, received) = done_rx.recv().expect("primary surface updated");
        assert!(
            primary_flag,
            "only the primary surface carries the Bluetooth snapshot"
        );
        assert_eq!(received, snapshot);
        assert!(
            done_rx.try_recv().is_err(),
            "secondary surfaces keep the headless fixture"
        );
    }

    #[test]
    fn bluetooth_panel_close_stops_watching_and_snapshot_applies() {
        use openotch_platform::bluetooth::{BluetoothCommand, BluetoothSnapshot};

        let (shell_tx, _shell_rx) = mpsc::channel();
        let (bluetooth_tx, bluetooth_rx) = mpsc::channel();
        let workers = BarWorkers {
            apps_tx: None,
            catalog_tx: None,
            icon_book: Default::default(),
            recent_tx: None,
            pins: None,
            pin_values: Arc::new(Mutex::new(Vec::new())),
            start_pins_tx: None,
            start_pin_values: Arc::new(Mutex::new(Vec::new())),
            shell_tx,
            audio_tx: None,
            radios_tx: None,
            notifications_tx: None,
            brightness_tx: None,
            media_tx: None,
            network_tx: None,
            wifi_tx: None,
            bluetooth_tx: Some(bluetooth_tx),
            tray_overflow_tx: None,
            power_tx: None,
            focus_tx: None,
            search_tx: None,
            search_action_tx: None,
            search_overlay_tx: None,
            query_ids: None,
            search_engine: Arc::new(AtomicSearchEngine::new(SearchEngine::Windows)),
            search_affordance: Arc::new(AtomicSearchAffordance::new(SearchAffordance::Field)),
            clipboard_tx: None,
            preview_host_tx: None,
            preview_overlay: None,
            app_menu_tx: None,
        };
        let primary = SurfaceSpec {
            name: String::from("primary"),
            target: DisplayTarget::Primary,
            primary: true,
            width: 1920.0,
            height: 540.0,
            placement: geometry::Rect::new(0.0, 0.0, 1920.0, 540.0),
            follow_pointer: false,
            display_width: 0.0,
            display_height: 0.0,
        };
        let mut state = state_for(&primary, &workers, prefs());
        state.quick_page = bar::QuickPage::Bluetooth;
        state.bluetooth_watching = true;
        state.bluetooth_focus = Some(bar::BluetoothFocus::Device(0));
        assert!(bar::dismiss_transient(
            &mut state,
            bar::DismissReason::Action
        ));
        assert_eq!(
            bluetooth_rx.try_recv(),
            Ok(BluetoothCommand::SetWatching { active: false }),
            "panel close stops the open-only Bluetooth watcher"
        );
        assert_eq!(state.quick_page, bar::QuickPage::Root);
        assert!(!state.bluetooth_watching);
        assert!(state.bluetooth_focus.is_none());

        // Fanout snapshots go through apply_bluetooth_snapshot: identical
        // snapshots report no change, and a snapshot that drops the focused
        // device clears the stale focus (stale snapshot guard).
        let fixture = bar::BarTray::fixture_bluetooth();
        assert!(state.apply_bluetooth_snapshot(fixture.clone()));
        assert_eq!(state.tray.bluetooth, fixture);
        assert!(!state.apply_bluetooth_snapshot(fixture.clone()));
        state.quick_page = bar::QuickPage::Bluetooth;
        state.bluetooth_focus = Some(bar::BluetoothFocus::Device(0));
        let mut reduced = fixture;
        reduced.devices.remove(0);
        assert!(state.apply_bluetooth_snapshot(reduced.clone()));
        assert!(
            state.bluetooth_focus.is_none(),
            "stale device focus clears when the snapshot drops the row"
        );
        assert_eq!(state.tray.bluetooth, reduced);
        let unavailable = BluetoothSnapshot::unavailable("Access denied by Windows");
        assert!(state.apply_bluetooth_snapshot(unavailable.clone()));
        assert_eq!(state.tray.bluetooth, unavailable);
    }

    #[test]
    fn tray_overflow_tx_follows_the_primary_surface_and_sends_typed_commands() {
        use openotch_platform::tray_overflow::{
            RemovableDrive, RemovableSnapshot, TrayManageAction, TrayOverflowCommand,
            TrayOverflowEvent,
        };

        let (shell_tx, _shell_rx) = mpsc::channel();
        let (tray_tx, tray_rx) = mpsc::channel();
        let workers = BarWorkers {
            apps_tx: None,
            catalog_tx: None,
            icon_book: Default::default(),
            recent_tx: None,
            pins: None,
            pin_values: Arc::new(Mutex::new(Vec::new())),
            start_pins_tx: None,
            start_pin_values: Arc::new(Mutex::new(Vec::new())),
            shell_tx,
            audio_tx: None,
            radios_tx: None,
            notifications_tx: None,
            brightness_tx: None,
            media_tx: None,
            network_tx: None,
            wifi_tx: None,
            bluetooth_tx: None,
            tray_overflow_tx: Some(tray_tx),
            power_tx: None,
            focus_tx: None,
            search_tx: None,
            search_action_tx: None,
            search_overlay_tx: None,
            query_ids: None,
            search_engine: Arc::new(AtomicSearchEngine::new(SearchEngine::Windows)),
            search_affordance: Arc::new(AtomicSearchAffordance::new(SearchAffordance::Field)),
            clipboard_tx: None,
            preview_host_tx: None,
            preview_overlay: None,
            app_menu_tx: None,
        };
        let primary = SurfaceSpec {
            name: String::from("primary"),
            target: DisplayTarget::Primary,
            primary: true,
            width: 1920.0,
            height: 540.0,
            placement: geometry::Rect::new(0.0, 0.0, 1920.0, 540.0),
            follow_pointer: false,
            display_width: 0.0,
            display_height: 0.0,
        };
        let secondary = SurfaceSpec {
            name: String::from("secondary"),
            primary: false,
            ..primary.clone()
        };
        let mut primary_state = state_for(&primary, &workers, prefs());
        let mut secondary_state = state_for(&secondary, &workers, prefs());
        assert!(primary_state.tray_overflow.tx.is_some());
        assert!(secondary_state.tray_overflow.tx.is_none());
        assert_eq!(
            primary_state.tray_overflow.phase,
            bar::TrayOverflowPhase::Loading
        );

        assert!(primary_state.tray_overflow.open());
        assert_eq!(tray_rx.try_recv(), Ok(TrayOverflowCommand::Refresh));
        assert!(
            tray_rx.try_recv().is_err(),
            "open sends exactly one Refresh"
        );

        assert!(
            primary_state
                .tray_overflow
                .apply_snapshot(bar::BarTray::fixture_tray_overflow())
        );
        assert_eq!(primary_state.tray_overflow.items.len(), 3);
        assert_eq!(
            primary_state.tray_overflow.phase,
            bar::TrayOverflowPhase::Ready
        );
        assert!(primary_state.tray_overflow.invoke(2));
        assert_eq!(
            tray_rx.try_recv(),
            Ok(TrayOverflowCommand::Invoke { id: 503 })
        );

        apply_surface(&mut secondary_state, prefs(), &primary, &workers);
        assert!(
            secondary_state.tray_overflow.tx.is_some(),
            "a promoted surface owns the tray-overflow channel"
        );
        apply_surface(&mut secondary_state, prefs(), &secondary, &workers);
        assert!(
            secondary_state.tray_overflow.tx.is_none(),
            "a demoted surface drops the tray-overflow channel"
        );
        assert_eq!(
            secondary_state.tray_overflow.phase,
            bar::TrayOverflowPhase::Loading
        );

        primary_state.flyout = bar::FlyoutState::open(
            bar::FlyoutKind::TrayOverflow,
            bar::geometry::Rect::new(500.0, 480.0, 40.0, 40.0),
        );
        assert!(
            primary_state.apply_tray_overflow_event(TrayOverflowEvent::InvokeResult {
                id: 503,
                result: Err(String::from("Access denied")),
            })
        );
        assert!(
            matches!(primary_state.flyout, bar::FlyoutState::TrayOverflow { .. }),
            "a failed invoke leaves the flyout open"
        );
        assert_eq!(
            primary_state.tray_overflow.notice.as_deref(),
            Some("Access denied")
        );
        assert!(
            primary_state.apply_tray_overflow_event(TrayOverflowEvent::InvokeResult {
                id: 503,
                result: Ok(()),
            })
        );
        assert!(!primary_state.flyout.is_open(), "success closes the flyout");
        assert_eq!(primary_state.tray_overflow.notice, None);

        // Removable drives and Manage actions travel the same wired worker channel.
        assert!(primary_state.tray_overflow.request_removable_refresh());
        assert_eq!(
            tray_rx.try_recv(),
            Ok(TrayOverflowCommand::RefreshRemovable)
        );
        let snapshot = RemovableSnapshot::ready(vec![RemovableDrive {
            id: 77,
            mount: String::from("E:"),
            label: String::from("USB"),
        }]);
        assert!(
            primary_state.apply_tray_overflow_event(TrayOverflowEvent::RemovableSnapshot(snapshot))
        );
        assert_eq!(primary_state.tray_overflow.drives.len(), 1);
        assert!(primary_state.tray_overflow.eject(0));
        assert_eq!(
            tray_rx.try_recv(),
            Ok(TrayOverflowCommand::Eject { id: 77 })
        );
        assert!(
            primary_state
                .tray_overflow
                .send_manage(TrayManageAction::DiskManagement)
        );
        assert_eq!(
            tray_rx.try_recv(),
            Ok(TrayOverflowCommand::Manage {
                action: TrayManageAction::DiskManagement
            })
        );
        assert!(
            primary_state
                .tray_overflow
                .send_manage(TrayManageAction::SafelyRemoveHardware)
        );
        assert_eq!(
            tray_rx.try_recv(),
            Ok(TrayOverflowCommand::Manage {
                action: TrayManageAction::SafelyRemoveHardware
            })
        );

        // Worker results reach the bar state: failures keep honest notices,
        // success removes the drive and resyncs through the same worker.
        primary_state.flyout = bar::FlyoutState::open(
            bar::FlyoutKind::TrayOverflow,
            bar::geometry::Rect::new(500.0, 480.0, 40.0, 40.0),
        );
        assert!(
            primary_state.apply_tray_overflow_event(TrayOverflowEvent::EjectResult {
                id: 77,
                result: Err(String::from("The drive is busy")),
            })
        );
        assert_eq!(
            primary_state.tray_overflow.drive_notice.as_deref(),
            Some("The drive is busy")
        );
        assert!(
            primary_state.apply_tray_overflow_event(TrayOverflowEvent::ManageResult {
                action: TrayManageAction::DiskManagement,
                result: Err(String::from("Disk Management is unavailable")),
            })
        );
        assert_eq!(
            primary_state.tray_overflow.notice.as_deref(),
            Some("Disk Management is unavailable")
        );
        primary_state.flyout = bar::FlyoutState::open(
            bar::FlyoutKind::TrayOverflow,
            bar::geometry::Rect::new(500.0, 480.0, 40.0, 40.0),
        );
        assert!(
            primary_state.apply_tray_overflow_event(TrayOverflowEvent::EjectResult {
                id: 77,
                result: Ok(()),
            })
        );
        assert!(primary_state.tray_overflow.drives.is_empty());
        assert_eq!(
            tray_rx.try_recv(),
            Ok(TrayOverflowCommand::RefreshRemovable),
            "a successful eject resyncs the drive list through the worker"
        );
    }

    #[test]
    fn tray_overflow_fanout_updates_only_the_primary_surface() {
        use openotch_platform::tray_overflow::TrayOverflowEvent;

        struct RetainedSurface {
            state: Arc<Mutex<bar::BarState>>,
            done: mpsc::Sender<bool>,
        }
        impl BarSurface for RetainedSurface {
            fn update_state(&self, apply: Box<dyn FnOnce(&mut bar::BarState) + Send>) {
                let mut state = lock(&self.state);
                apply(&mut state);
                let _ = self.done.send(state.is_primary);
            }
            fn place(&self, _rect: geometry::Rect) {}
            fn show(&self) {}
            fn close(&self) {}
        }

        let primary_state = Arc::new(Mutex::new(bar::BarState {
            is_primary: true,
            ..bar::BarState::default()
        }));
        let secondary_state = Arc::new(Mutex::new(bar::BarState::default()));
        let (done_tx, done_rx) = mpsc::channel();
        let surfaces = Arc::new(Mutex::new(vec![
            SurfaceEntry {
                key: DisplayKey::Name(String::from("primary")),
                name: String::from("\\\\.\\display1"),
                primary: true,
                surface: Box::new(RetainedSurface {
                    state: Arc::clone(&primary_state),
                    done: done_tx.clone(),
                }),
            },
            SurfaceEntry {
                key: DisplayKey::Name(String::from("secondary")),
                name: String::from("\\\\.\\display2"),
                primary: false,
                surface: Box::new(RetainedSurface {
                    state: Arc::clone(&secondary_state),
                    done: done_tx,
                }),
            },
        ]));
        let (event_tx, event_rx) = mpsc::channel();
        spawn_tray_fanout(
            "openotch-test-tray-overflow",
            event_rx,
            Arc::clone(&surfaces),
            |state: &mut bar::BarState, event: TrayOverflowEvent| {
                state.apply_tray_overflow_event(event);
            },
        );
        event_tx
            .send(TrayOverflowEvent::Snapshot(
                bar::BarTray::fixture_tray_overflow(),
            ))
            .expect("send tray snapshot");
        assert!(done_rx.recv().expect("primary updated"));
        assert!(done_rx.try_recv().is_err(), "secondary is never touched");
        {
            let state = lock(&primary_state);
            assert_eq!(state.tray_overflow.items.len(), 3);
            assert_eq!(state.tray_overflow.phase, bar::TrayOverflowPhase::Ready);
        }
        assert!(lock(&secondary_state).tray_overflow.items.is_empty());

        lock(&primary_state).flyout = bar::FlyoutState::open(
            bar::FlyoutKind::TrayOverflow,
            bar::geometry::Rect::new(500.0, 480.0, 40.0, 40.0),
        );
        event_tx
            .send(TrayOverflowEvent::InvokeResult {
                id: 501,
                result: Err(String::from("Access denied")),
            })
            .expect("send invoke failure");
        assert!(done_rx.recv().expect("primary updated"));
        assert!(done_rx.try_recv().is_err());
        {
            let state = lock(&primary_state);
            assert!(matches!(
                state.flyout,
                bar::FlyoutState::TrayOverflow { .. }
            ));
            assert_eq!(state.tray_overflow.notice.as_deref(), Some("Access denied"));
        }
        event_tx
            .send(TrayOverflowEvent::InvokeResult {
                id: 501,
                result: Ok(()),
            })
            .expect("send invoke success");
        assert!(done_rx.recv().expect("primary updated"));
        assert!(done_rx.try_recv().is_err());
        {
            let state = lock(&primary_state);
            assert!(!state.flyout.is_open());
            assert_eq!(state.tray_overflow.notice, None);
        }
    }

    #[test]
    fn display_info_and_live_state_carry_real_display_bounds_and_window_origin() {
        // 1920x1080 DIP at 100%: the islands overlay is 744 high pinned to the
        // bottom, so its top-left corner sits at y = 336 on the display.
        let full_hd = Display {
            id: None,
            name: Some(String::from("\\\\.\\DISPLAY1")),
            position: (0, 0),
            size: (1920, 1080),
            scale: 1.0,
            primary: true,
        };
        let info = DisplayInfo::from_display(&full_hd, Theme::Ios, true);
        assert_eq!(info.display_width, 1920.0);
        assert_eq!(info.display_height, 1080.0);
        assert_eq!(info.height, 744.0);
        assert!((info.placement.y - 336.0).abs() <= 0.01);
        assert_eq!(info.placement.width, 1920.0);

        // 150% scaled 2880x1620 physical display is still 1920x1080 in DIPs.
        let scaled = Display {
            size: (2880, 1620),
            scale: 1.5,
            ..full_hd.clone()
        };
        let info = DisplayInfo::from_display(&scaled, Theme::Ios, true);
        assert_eq!(info.display_width, 1920.0);
        assert_eq!(info.display_height, 1080.0);
        assert!((info.placement.y - 336.0).abs() <= 0.01);

        let spec = SurfaceSpec {
            name: String::from("\\\\.\\display1"),
            target: DisplayTarget::Primary,
            primary: true,
            width: 960.0,
            height: 540.0,
            display_width: 1920.0,
            display_height: 1080.0,
            placement: geometry::Rect::new(480.0, 540.0, 960.0, 540.0),
            follow_pointer: false,
        };
        let (workers, _rx) = bare_workers();
        let state = state_for(&spec, &workers, prefs());
        assert_eq!(state.bar_width, 960.0);
        assert_eq!(state.bar_height, 540.0);
        assert_eq!(state.display_width, 1920.0);
        assert_eq!(state.display_height, 1080.0);
        assert_eq!(state.window_origin_x, 480.0);
        assert_eq!(state.window_origin_y, 540.0);
    }

    #[test]
    fn live_shaped_preview_opens_above_the_hovered_app_not_at_the_display_top() {
        use openotch_platform::preview::PreviewWindow;
        use openotch_shell::taskbar::preview::{
            PreviewHoverTarget, PreviewPointer, PreviewState, PreviewWindows, presentation_for,
        };
        let (workers, _rx) = bare_workers();
        let spec = SurfaceSpec {
            name: String::from("\\\\.\\display1"),
            target: DisplayTarget::Primary,
            primary: true,
            width: 960.0,
            height: 540.0,
            display_width: 1920.0,
            display_height: 1080.0,
            placement: geometry::Rect::new(480.0, 540.0, 960.0, 540.0),
            follow_pointer: false,
        };
        let mut state = state_for(&spec, &workers, prefs());
        state.visibility = bar::State::Shown;
        let app = AppId::new("fixture-app");
        state.preview_hover = Some(PreviewHoverTarget {
            app: app.clone(),
            rect: geometry::Rect::new(470.0, 500.0, 40.0, 40.0),
        });
        state.preview_state = PreviewState::Shown {
            app: app.clone(),
            windows: PreviewWindows::Ready {
                windows: vec![PreviewWindow::fixture(app.clone(), 21, "Document")],
                overflow: 0,
            },
            pointer: PreviewPointer::Icon,
            hover_target: Some(app),
            scale_percent: 100,
        };
        let presentation = presentation_for(&state).expect("presentation resolves");
        let popup = presentation.layout.popup;
        assert_eq!(
            presentation.anchor_x, 970.0,
            "bar-local centre x 490 + origin 480"
        );
        assert_eq!(
            presentation.anchor_y, 1040.0,
            "bar-local y 500 + window origin 540"
        );
        assert!(
            (popup.bottom_dip - (1040.0 - tokens::BAR_PANEL_ANCHOR_GAP)).abs() <= 0.51,
            "the popup sits above the hovered app: {}",
            popup.bottom_dip
        );
        assert!(
            popup.top_dip > 540.0,
            "the live popup is not clamped near the display top: {}",
            popup.top_dip
        );
        assert!(popup.bottom_dip <= 1080.0 && popup.top_dip >= 0.0);
        assert_eq!(presentation.spec.origin.y_dip, popup.top_dip);
        assert!((presentation.spec.origin.x_dip - popup.left_dip).abs() <= 0.01);

        // Replacing the surface with a different display placement updates the
        // origin, display bounds and dismisses a stale preview.
        let moved = SurfaceSpec {
            display_height: 1200.0,
            placement: geometry::Rect::new(0.0, 300.0, 1920.0, 540.0),
            ..spec.clone()
        };
        state.preview_state = PreviewState::Shown {
            app: AppId::new("fixture-app"),
            windows: PreviewWindows::Loading,
            pointer: PreviewPointer::Icon,
            hover_target: None,
            scale_percent: 100,
        };
        state.window_origin_x = 0.0;
        state.bar_width = 1920.0;
        apply_surface(&mut state, prefs(), &moved, &workers);
        assert_eq!(state.window_origin_y, 300.0);
        assert_eq!(state.display_height, 1200.0);
        assert!(
            matches!(state.preview_state, PreviewState::Hidden { .. }),
            "a moved surface dismisses its preview"
        );
    }

    #[test]
    fn state_for_and_apply_surface_sync_engine_overlay_and_shell_channels_live() {
        use openotch_shell::search::SearchOverlayCommand;
        let (workers, rx) = bare_workers();
        let spec = SurfaceSpec {
            name: String::from("\\\\.\\display1"),
            target: DisplayTarget::Primary,
            primary: true,
            width: 1920.0,
            height: 744.0,
            display_width: 1920.0,
            display_height: 1080.0,
            placement: geometry::Rect::new(0.0, 336.0, 1920.0, 744.0),
            follow_pointer: false,
        };
        let mut state = state_for(&spec, &workers, prefs());
        assert_eq!(state.search_engine, SearchEngine::Windows);
        assert!(state.search_overlay_tx.is_some());
        assert!(state.shell_tx.is_some());
        assert!(state.app_menu_tx.is_some());
        assert_eq!(state.display, spec.name);
        assert_eq!(state.window_origin_y, 336.0);

        // A live settings change stores the new engine atomically; the next
        // surface apply picks it up and routes the search entry accordingly.
        workers.search_engine.store(SearchEngine::HyperSearch);
        apply_surface(&mut state, prefs(), &spec, &workers);
        assert_eq!(state.search_engine, SearchEngine::HyperSearch);
        state.search_text = String::from("note");
        assert!(state.open_search_entry(Some(String::from("note"))));
        assert_eq!(
            rx.overlay_rx.try_recv(),
            Ok(SearchOverlayCommand::Open {
                display: String::from("\\\\.\\display1"),
                seed: String::from("note"),
            }),
            "HyperSearch queues one overlay open for this surface's display"
        );
        assert!(rx.shell_rx.try_recv().is_err());

        workers.search_engine.store(SearchEngine::Windows);
        apply_surface(&mut state, prefs(), &spec, &workers);
        assert_eq!(state.search_engine, SearchEngine::Windows);
        assert!(state.open_search_entry(None));
        assert_eq!(
            rx.shell_rx.try_recv(),
            Ok(bar::ShellAction::Search),
            "the Windows engine queues one Win+S shell action"
        );
        assert!(rx.overlay_rx.try_recv().is_err());

        // A moved surface updates the origin and display fields together.
        let moved = SurfaceSpec {
            display_width: 1280.0,
            display_height: 720.0,
            placement: geometry::Rect::new(0.0, 0.0, 1280.0, 720.0),
            ..spec.clone()
        };
        apply_surface(&mut state, prefs(), &moved, &workers);
        assert_eq!(state.display_width, 1280.0);
        assert_eq!(state.display_height, 720.0);
        assert_eq!(state.window_origin_y, 0.0);
    }

    struct BareRx {
        shell_rx: Receiver<bar::ShellAction>,
        overlay_rx: Receiver<openotch_shell::search::SearchOverlayCommand>,
        _app_menu_rx: Receiver<openotch_platform::taskbar::AppMenuCommand>,
    }

    fn bare_workers() -> (BarWorkers, BareRx) {
        let (shell_tx, shell_rx) = mpsc::channel();
        let (overlay_tx, overlay_rx) = mpsc::channel();
        let (app_menu_tx, app_menu_rx) = mpsc::sync_channel(4);
        (
            BarWorkers {
                apps_tx: None,
                catalog_tx: None,
                icon_book: Default::default(),
                recent_tx: None,
                pins: None,
                pin_values: Arc::new(Mutex::new(Vec::new())),
                start_pins_tx: None,
                start_pin_values: Arc::new(Mutex::new(Vec::new())),
                shell_tx,
                audio_tx: None,
                radios_tx: None,
                notifications_tx: None,
                brightness_tx: None,
                media_tx: None,
                network_tx: None,
                wifi_tx: None,
                bluetooth_tx: None,
                tray_overflow_tx: None,
                power_tx: None,
                focus_tx: None,
                search_tx: None,
                search_action_tx: None,
                search_overlay_tx: Some(overlay_tx),
                query_ids: None,
                search_engine: Arc::new(AtomicSearchEngine::new(SearchEngine::Windows)),
                search_affordance: Arc::new(AtomicSearchAffordance::new(SearchAffordance::Field)),
                clipboard_tx: None,
                preview_host_tx: None,
                preview_overlay: None,
                app_menu_tx: Some(app_menu_tx),
            },
            BareRx {
                shell_rx,
                overlay_rx,
                _app_menu_rx: app_menu_rx,
            },
        )
    }

    #[test]
    fn set_search_appearance_reaches_the_shared_host_even_without_surfaces() {
        let set = FakeFactory::new().make();
        assert_eq!(
            set.search_host.appearance.load(),
            (Theme::Ios, tokens::ACCENT_CYAN)
        );
        set.set_search_appearance(Theme::Haze, tokens::HAZE_ACCENT);
        assert_eq!(
            set.search_host.appearance.load(),
            (Theme::Haze, tokens::HAZE_ACCENT)
        );
        // The live host holds a clone of the same handle, so it observes the
        // pushed appearance without the bar having to rebuild any surface.
        let host = set.search_host.clone();
        set.set_search_appearance(Theme::Nthing, tokens::NOTHING_ACCENT);
        assert_eq!(
            host.appearance.load(),
            (Theme::Nthing, tokens::NOTHING_ACCENT)
        );
        assert!(
            lock(&set.surfaces).is_empty(),
            "no bar surface is created or updated by the appearance push"
        );
    }

    #[test]
    fn ios_taskbar_default_accent_is_primary_ink_and_custom_is_respected() {
        let windows = BarPrefs {
            resolved: Theme::Ios,
            accent_source: AccentSource::Windows,
            accent: tokens::ACCENT_CYAN,
            ..BarPrefs::default()
        };
        let accent = accent_for(&windows);
        assert_eq!(
            accent,
            tokens::TEXT_PRIMARY,
            "the iOS dock does not follow the Windows accent"
        );
        let theme = openotch_ui::theme::ThemeTokens::for_accent(Theme::Ios, accent, false);
        assert_eq!(
            theme.accent,
            tokens::TEXT_PRIMARY,
            "iOS theme accent is white"
        );
        assert_eq!(
            theme.islands().accent,
            tokens::TEXT_PRIMARY,
            "iOS island selected pills and counters use white"
        );
        assert_eq!(
            theme.panel(),
            openotch_ui::theme::PanelTokens::ios_with_accent(tokens::TEXT_PRIMARY),
            "iOS quick settings and panels use white"
        );

        let custom = BarPrefs {
            accent_source: AccentSource::Custom,
            material_secondary: [0x7A, 0x9B, 0xFF],
            ..windows
        };
        assert_eq!(
            accent_for(&custom),
            srgb8(0x7A, 0x9B, 0xFF),
            "a custom accent is still respected"
        );

        for theme in [Theme::Material, Theme::Haze] {
            let prefs = BarPrefs {
                resolved: theme,
                ..windows
            };
            assert_eq!(
                accent_for(&prefs),
                tokens::ACCENT_CYAN,
                "{theme:?} keeps the live accent"
            );
        }
        let nothing = BarPrefs {
            resolved: Theme::Nthing,
            ..windows
        };
        assert_eq!(accent_for(&nothing), tokens::NOTHING_ACCENT);
    }

    #[test]
    fn pin_workers_start_lazily_on_bar_or_pin_use() {
        let factory = FakeFactory::new();
        let set = factory.make_with_pins(vec![String::from("notepad")], None);
        assert_eq!(
            set.pin_workers_started(),
            (false, false),
            "constructing the set spawns no pin threads"
        );
        assert!(set.set_pins(&[String::from("calculator")]));
        assert_eq!(
            set.pin_workers_started(),
            (true, false),
            "a dock pin write starts only the dock pipeline"
        );
        drop(set);

        let factory = FakeFactory::new();
        let set = factory.make();
        assert_eq!(set.pin_workers_started(), (false, false));
        let _dock_sender = set.pin_sender();
        assert_eq!(
            set.pin_workers_started(),
            (true, false),
            "handing out the HyperSearch dock sender starts only the dock pipeline"
        );
        let _start_sender = set.start_pin_sender();
        assert_eq!(
            set.pin_workers_started(),
            (true, true),
            "handing out the Start sender starts the Start pipeline"
        );
        drop(set);

        let factory = FakeFactory::new();
        let mut set = factory.make_with_pins(Vec::new(), None);
        assert_eq!(set.pin_workers_started(), (false, false));
        let displays = [display("\\\\.\\DISPLAY1", true, (0, 0))];
        set.show(&displays, prefs());
        assert_eq!(
            set.pin_workers_started(),
            (true, true),
            "an active bar starts both pin pipelines"
        );
    }

    #[test]
    fn refresh_apps_reaches_running_bar_workers_only() {
        let factory = FakeFactory::new();
        let mut set = factory.make();
        assert!(!set.refresh_apps(), "an off bar has no workers to refresh");
        let (mut workers, _rx) = bare_workers();
        let (apps_tx, apps_rx) = mpsc::sync_channel(4);
        workers.apps_tx = Some(apps_tx);
        set.workers = Some(workers);
        assert!(set.refresh_apps());
        assert_eq!(apps_rx.try_recv(), Ok(AppsCommand::Refresh));
        assert!(set.refresh_apps());
        assert_eq!(apps_rx.try_recv(), Ok(AppsCommand::Refresh));
        set.workers = None;
        assert!(!set.refresh_apps(), "closing the bar stops refreshes");
    }

    #[derive(Default)]
    struct FakePreviewOverlay {
        hides: AtomicUsize,
    }

    impl bar::preview::PreviewOverlayController for FakePreviewOverlay {
        fn show(&self, _presentation: &bar::preview::PreviewPresentation) {}

        fn relayout(&self, _presentation: &bar::preview::PreviewPresentation) {}

        fn hide(&self) {
            self.hides.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn preview_hover_target(app: &AppId) -> bar::preview::PreviewHoverTarget {
        bar::preview::PreviewHoverTarget {
            app: app.clone(),
            rect: geometry::Rect::new(100.0, 400.0, 40.0, 40.0),
        }
    }

    fn ready_preview(app: &AppId) -> bar::preview::PreviewState {
        bar::preview::PreviewState::Shown {
            app: app.clone(),
            windows: bar::preview::PreviewWindows::Ready {
                windows: Vec::new(),
                overflow: 0,
            },
            pointer: bar::preview::PreviewPointer::Icon,
            hover_target: Some(app.clone()),
            scale_percent: 100,
        }
    }

    #[test]
    fn fullscreen_on_hides_every_surface_and_dismisses_transients() {
        let app = AppId::new("calc");
        let mut state = bar::BarState {
            visibility: bar::State::Shown,
            flyout: bar::FlyoutState::open(
                bar::FlyoutKind::Start,
                geometry::Rect::new(10.0, 10.0, 100.0, 40.0),
            ),
            menu: Some(bar::MenuState {
                x: 4.0,
                y: 8.0,
                app: None,
            }),
            preview_hover: Some(preview_hover_target(&app)),
            preview_hover_app: Some(app.clone()),
            preview_state: ready_preview(&app),
            preview_deferred_peek: true,
            flyout_deferred_peek: true,
            hovered: Some(0),
            pointer_x: Some(12.0),
            dock_bounce: Some((0, 0.5)),
            ..bar::BarState::default()
        };
        apply_fullscreen(&mut state, true);
        assert!(state.fullscreen);
        assert_eq!(
            state.visibility,
            bar::State::Shown,
            "fullscreen must not change the user's visibility intent"
        );
        assert_eq!(state.flyout.kind(), None, "the open flyout closes");
        assert!(state.menu.is_none(), "the context menu closes");
        assert!(
            matches!(
                state.preview_state,
                bar::preview::PreviewState::Hidden { .. }
            ),
            "a visible preview is dismissed"
        );
        assert!(state.preview_hover.is_none());
        assert!(state.preview_hover_app.is_none());
        assert!(!state.preview_deferred_peek);
        assert!(!state.flyout_deferred_peek);
        assert!(state.hovered.is_none());
        assert!(state.pointer_x.is_none());
        assert!(state.dock_bounce.is_none());

        let mut peek = bar::BarState {
            visibility: bar::State::Peek,
            ..bar::BarState::default()
        };
        apply_fullscreen(&mut peek, true);
        assert_eq!(peek.visibility, bar::State::Peek);
        apply_fullscreen(&mut peek, false);
        assert!(!peek.fullscreen);
        assert_eq!(peek.visibility, bar::State::Peek);

        let factory = FakeFactory::new();
        let mut set = factory.make();
        let displays = [
            display("\\\\.\\DISPLAY1", true, (0, 0)),
            display("\\\\.\\DISPLAY2", false, (1920, 0)),
        ];
        set.show(&displays, prefs());
        let baseline: Vec<usize> = lock(&factory.surfaces)
            .iter()
            .map(|surface| surface.shows.load(Ordering::SeqCst))
            .collect();
        let (hide_tx, hide_rx) = mpsc::sync_channel(4);
        let overlay = Arc::new(FakePreviewOverlay::default());
        set.preview_host_tx = Some(hide_tx);
        set.preview_overlay =
            Some(Arc::clone(&overlay) as Arc<dyn bar::preview::PreviewOverlayController>);
        let full = BarPrefs {
            fullscreen: true,
            ..prefs()
        };
        set.set_fullscreen(true, &displays, full);
        let surfaces = lock(&factory.surfaces);
        assert_eq!(surfaces.len(), 2);
        for (index, surface) in surfaces.iter().enumerate() {
            assert_eq!(
                surface.hides.load(Ordering::SeqCst),
                1,
                "fullscreen hides every surface"
            );
            assert_eq!(
                surface.shows.load(Ordering::SeqCst),
                baseline[index],
                "hiding never re-shows a surface"
            );
            assert!(
                lock(&surface.record).fullscreen,
                "the surface state carries fullscreen"
            );
        }
        assert_eq!(overlay.hides.load(Ordering::SeqCst), 1);
        assert_eq!(
            hide_rx.try_recv(),
            Ok(openotch_platform::preview::PreviewCommand::Hide),
            "the preview host receives Hide on fullscreen entry"
        );
    }

    #[test]
    fn fullscreen_keeps_surfaces_hidden_across_sync_and_new_displays_until_exit() {
        let factory = FakeFactory::new();
        let mut set = factory.make();
        let first = [
            display("\\\\.\\DISPLAY1", true, (0, 0)),
            display("\\\\.\\DISPLAY2", false, (1920, 0)),
        ];
        set.show(&first, prefs());
        let baseline: Vec<usize> = lock(&factory.surfaces)
            .iter()
            .map(|surface| surface.shows.load(Ordering::SeqCst))
            .collect();
        let full = BarPrefs {
            fullscreen: true,
            ..prefs()
        };
        set.set_fullscreen(true, &first, full);
        let three = [
            display("\\\\.\\DISPLAY1", true, (0, 0)),
            display("\\\\.\\DISPLAY2", false, (1920, 0)),
            Display {
                size: (2560, 1440),
                scale: 1.25,
                ..display("\\\\.\\DISPLAY3", false, (3840, 0))
            },
        ];
        set.sync(&three, full);
        assert_eq!(set.len(), 3);
        {
            let surfaces = lock(&factory.surfaces);
            assert_eq!(
                surfaces[0].shows.load(Ordering::SeqCst),
                baseline[0],
                "an existing surface is not re-shown while fullscreen"
            );
            assert_eq!(surfaces[1].shows.load(Ordering::SeqCst), baseline[1]);
            assert_eq!(
                surfaces[2].shows.load(Ordering::SeqCst),
                0,
                "a surface created during fullscreen stays hidden"
            );
            assert!(
                lock(&surfaces[2].record).fullscreen,
                "the new surface state carries fullscreen"
            );
            assert!(
                lock(&surfaces[2].record).placement.is_some(),
                "a new surface is still placed while hidden"
            );
        }
        let clear = BarPrefs {
            fullscreen: false,
            ..prefs()
        };
        set.set_fullscreen(false, &three, clear);
        {
            let surfaces = lock(&factory.surfaces);
            assert_eq!(surfaces[0].shows.load(Ordering::SeqCst), baseline[0] + 1);
            assert_eq!(surfaces[1].shows.load(Ordering::SeqCst), baseline[1] + 1);
            assert_eq!(
                surfaces[2].shows.load(Ordering::SeqCst),
                1,
                "fullscreen exit shows the surface created while hidden"
            );
            for surface in surfaces.iter() {
                assert!(!lock(&surface.record).fullscreen);
            }
        }

        let factory = FakeFactory::new();
        let mut set = factory.make();
        set.show(&first, full);
        assert_eq!(set.len(), 2);
        for surface in lock(&factory.surfaces).iter() {
            assert_eq!(
                surface.shows.load(Ordering::SeqCst),
                0,
                "show() never reveals a surface while fullscreen"
            );
            assert!(lock(&surface.record).fullscreen);
        }
        set.set_fullscreen(false, &first, clear);
        for surface in lock(&factory.surfaces).iter() {
            assert_eq!(surface.shows.load(Ordering::SeqCst), 1);
            assert!(!lock(&surface.record).fullscreen);
        }
    }

    #[test]
    fn fullscreen_exit_does_not_show_an_off_or_closed_bar() {
        let factory = FakeFactory::new();
        let mut set = factory.make();
        let displays = [display("\\\\.\\DISPLAY1", true, (0, 0))];
        let full = BarPrefs {
            fullscreen: true,
            ..prefs()
        };
        let clear = BarPrefs {
            fullscreen: false,
            ..prefs()
        };
        set.set_fullscreen(true, &displays, full);
        set.set_fullscreen(false, &displays, clear);
        assert!(
            lock(&set.surfaces).is_empty(),
            "an off bar creates no surfaces on fullscreen exit"
        );

        let factory = FakeFactory::new();
        let mut set = factory.make();
        set.show(&displays, prefs());
        set.close();
        set.set_fullscreen(true, &displays, full);
        set.set_fullscreen(false, &displays, clear);
        assert_eq!(
            set.len(),
            0,
            "a closed bar is not recreated by fullscreen exit"
        );

        let factory = FakeFactory::new();
        let mut set = factory.make();
        set.show(&displays, prefs());
        let before = lock(&factory.surfaces)[0].shows.load(Ordering::SeqCst);
        let off_hidden = BarPrefs {
            mode: BarMode::Off,
            fullscreen: true,
            ..prefs()
        };
        let off = BarPrefs {
            mode: BarMode::Off,
            ..prefs()
        };
        set.set_fullscreen(true, &displays, off_hidden);
        assert_eq!(lock(&factory.surfaces)[0].hides.load(Ordering::SeqCst), 1);
        set.set_fullscreen(false, &displays, off);
        assert_eq!(
            lock(&factory.surfaces)[0].shows.load(Ordering::SeqCst),
            before,
            "a disabled bar never re-shows on fullscreen exit"
        );
    }

    #[test]
    fn state_for_and_apply_surface_carry_fullscreen() {
        let workers = workers_with_focus(None);
        let spec = focus_spec("primary");
        let full = BarPrefs {
            fullscreen: true,
            ..prefs()
        };
        let mut state = state_for(&spec, &workers, full);
        assert!(
            state.fullscreen,
            "a surface created during fullscreen knows it is hidden"
        );
        let clear = BarPrefs {
            fullscreen: false,
            ..prefs()
        };
        apply_surface(&mut state, clear, &spec, &workers);
        assert!(!state.fullscreen);
        apply_surface(&mut state, full, &spec, &workers);
        assert!(state.fullscreen);
    }

    #[test]
    fn auto_hide_toggle_clears_stale_flags_and_peeks_after_an_open_flyout_closes() {
        let app = AppId::new("calc");
        let mut state = bar::BarState {
            visibility: bar::State::Shown,
            preview_state: ready_preview(&app),
            preview_hover: Some(preview_hover_target(&app)),
            preview_hover_app: Some(app.clone()),
            preview_deferred_peek: true,
            flyout_deferred_peek: true,
            hovered: Some(1),
            pointer_x: Some(20.0),
            dock_bounce: Some((1, 0.25)),
            ..bar::BarState::default()
        };
        apply_auto_hide(&mut state, true);
        assert!(state.auto_hide);
        assert_eq!(state.visibility, bar::State::Peek);
        assert!(matches!(
            state.preview_state,
            bar::preview::PreviewState::Hidden { .. }
        ));
        assert!(state.preview_hover.is_none());
        assert!(state.preview_hover_app.is_none());
        assert!(!state.preview_deferred_peek);
        assert!(!state.flyout_deferred_peek);
        assert!(state.hovered.is_none());
        assert!(state.pointer_x.is_none());
        assert!(state.dock_bounce.is_none());
        let mut tx = openotch_ui::rune::Tx::default();
        let _ = bar::poll(&mut state, 0.0, &mut tx);
        assert_eq!(
            state.visibility,
            bar::State::Peek,
            "no stale preview or deferred flag keeps the bar shown"
        );

        let anchor = geometry::Rect::new(10.0, 10.0, 100.0, 40.0);
        let mut state = bar::BarState {
            visibility: bar::State::Shown,
            flyout: bar::FlyoutState::open(bar::FlyoutKind::Start, anchor),
            preview_state: ready_preview(&app),
            preview_hover: Some(preview_hover_target(&app)),
            preview_hover_app: Some(app.clone()),
            preview_deferred_peek: true,
            ..bar::BarState::default()
        };
        apply_auto_hide(&mut state, true);
        assert_eq!(state.visibility, bar::State::Peek);
        assert!(state.flyout.is_open());
        assert!(state.flyout_deferred_peek);
        assert!(!state.preview_deferred_peek);
        assert!(state.preview_hover.is_none());
        assert!(state.preview_hover_app.is_none());
        let _ = bar::poll(&mut state, 0.0, &mut tx);
        assert_eq!(
            state.visibility,
            bar::State::Shown,
            "an open flyout keeps the bar on screen"
        );
        assert!(state.flyout_deferred_peek);
        state.flyout.close();
        let _ = bar::poll(&mut state, 0.0, &mut tx);
        assert_eq!(
            state.visibility,
            bar::State::Peek,
            "closing the flyout returns the bar to Peek"
        );
        assert!(!state.flyout_deferred_peek);
    }

    #[test]
    fn apply_surface_auto_hide_transition_clears_preview_and_flyout_state() {
        let workers = workers_with_focus(None);
        let spec = focus_spec("primary");
        let manual = BarPrefs {
            auto_hide: false,
            ..prefs()
        };
        let app = AppId::new("calc");
        let anchor = geometry::Rect::new(10.0, 10.0, 100.0, 40.0);
        let mut state = state_for(&spec, &workers, manual);
        state.visibility = bar::State::Shown;
        state.flyout = bar::FlyoutState::open(bar::FlyoutKind::Start, anchor);
        state.preview_state = ready_preview(&app);
        state.preview_hover = Some(preview_hover_target(&app));
        state.preview_hover_app = Some(app.clone());
        state.preview_deferred_peek = true;
        apply_surface(&mut state, prefs(), &spec, &workers);
        assert!(state.auto_hide);
        assert_eq!(state.visibility, bar::State::Peek);
        assert!(state.flyout.is_open());
        assert!(state.flyout_deferred_peek);
        assert!(!state.preview_deferred_peek);
        assert!(state.preview_hover.is_none());
        assert!(state.preview_hover_app.is_none());
        assert!(matches!(
            state.preview_state,
            bar::preview::PreviewState::Hidden { .. }
        ));

        let mut closed = state_for(&spec, &workers, manual);
        closed.visibility = bar::State::Shown;
        closed.flyout_deferred_peek = true;
        apply_surface(&mut closed, prefs(), &spec, &workers);
        assert_eq!(closed.visibility, bar::State::Peek);
        assert!(
            !closed.flyout_deferred_peek,
            "a stale deferred peek is cleared when no flyout is open"
        );
    }

    #[test]
    fn bar_off_on_toggles_keep_the_same_shared_service_channel() {
        let factory = FakeFactory::new();
        let (apps_tx, apps_rx) = mpsc::sync_channel(8);
        let channels = LiveServiceChannels {
            apps_tx: Some(apps_tx),
            ..LiveServiceChannels::default()
        };
        let mut set = factory.make_with_services(&channels);
        let displays = [display("\\\\.\\DISPLAY1", true, (0, 0))];
        set.show(&displays, prefs());
        assert_eq!(
            apps_rx.try_recv(),
            Ok(AppsCommand::Refresh),
            "showing the bar refreshes through the shared service channel"
        );
        assert!(set.refresh_apps());
        assert_eq!(apps_rx.try_recv(), Ok(AppsCommand::Refresh));
        assert!(apps_rx.try_recv().is_err());
        set.close();
        assert!(!set.refresh_apps(), "a closed bar holds no workers");
        set.show(&displays, prefs());
        assert_eq!(apps_rx.try_recv(), Ok(AppsCommand::Refresh));
        assert!(set.refresh_apps());
        assert_eq!(apps_rx.try_recv(), Ok(AppsCommand::Refresh));
        assert!(
            apps_rx.try_recv().is_err(),
            "the reopened bar reuses the one shared apps worker"
        );
    }
}
