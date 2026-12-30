//! The replacing bottom bar (ADR-0002 Stage B/C).
//!
//! In the product path Openotch replaces the Windows taskbar: the native bar is
//! hidden behind the safety watchdog and this slice draws the visible bar. The
//! dev-only `Augment` mode exists for local verification and is never selected
//! by the normal UI. This slice owns the bar's one visibility state machine, its
//! pinned-first app model, four theme views (iOS, Material, Haze and Nothing),
//! the deterministic snapshot scenes and the minute clock. The iOS bar is the
//! measured glass dock; its panel stays the iOS panel. The view is pure: it
//! reads state and returns an element tree with no I/O and no Win32 call.
//! Activation is a short worker command, exactly as the panel's Apps tab does
//! it.

use std::collections::{HashSet, VecDeque};
use std::sync::mpsc::{Sender, SyncSender, TrySendError};
use std::sync::{Arc, MutexGuard};

use openotch_platform::clipboard::ClipboardWrite;
use openotch_platform::clock;
use openotch_platform::focus::{FocusCommand, OverlayFocusId};
use openotch_platform::power::{PowerAction, PowerResult};
use openotch_platform::recent::{RecentCommand, RecentEvent};
use openotch_platform::search::{
    IconRef, MAX_FILE_LIMIT, MIN_FILE_LIMIT, Revision, SearchActionCommand, SearchActionEvent,
    SearchCommand, SearchEngine, SearchScope, SearchSnapshot,
};
use openotch_platform::taskbar::{
    AppId, AppMenuCommand, AppsCommand, AppsSnapshot, CatalogCommand, CatalogEvent, MAX_CATALOG,
};
use openotch_ui::rune::{Color, Pixels, TextEdit, Tx, is_headless};
use openotch_ui::theme::{Theme, ThemeTokens};
use openotch_ui::tokens;

pub use crate::config::{BarMode, DockSize, SearchAffordance, TaskbarLayout};

mod account_menu;
#[cfg(test)]
mod account_menu_tests;
mod app_icons;
pub mod app_menu;
#[cfg(test)]
mod app_menu_tests;
mod control_centre;
#[cfg(test)]
mod control_centre_bluetooth_tests;
#[cfg(test)]
mod control_centre_tests;
#[cfg(test)]
mod control_centre_wifi_tests;
#[cfg(test)]
mod control_layout_tests;
#[cfg(test)]
mod control_media_tests;
#[cfg(test)]
mod control_status_tests;
#[cfg(test)]
mod control_test_support;
mod dock_scale;
mod fixture_icons;
pub(crate) use fixture_icons::fixture_app_art;
pub mod flyout;
#[cfg(test)]
mod flyout_tests;
pub mod geometry;
#[cfg(test)]
mod geometry_tests;
#[cfg(test)]
mod haze_panel_tests;
pub mod input;
#[cfg(test)]
mod input_tests;
pub mod islands;
#[cfg(test)]
mod islands_tests;
#[cfg(test)]
mod material_panel_tests;
pub mod model;
#[cfg(test)]
mod model_tests;
#[cfg(test)]
mod nothing_panel_tests;
#[cfg(test)]
mod nothing_tests;
mod notification_centre;
#[cfg(test)]
mod notification_centre_tests;
mod panels;
#[cfg(test)]
mod ports_tests;
mod power_menu;
#[cfg(test)]
mod power_menu_tests;
pub mod preview;
#[cfg(test)]
mod preview_bridge_tests;
#[cfg(test)]
mod preview_tests;
pub mod scenes;
mod search;
mod start;
#[cfg(test)]
mod start_focus_tests;
#[cfg(test)]
mod start_tests;
mod state;
#[cfg(test)]
mod tests;
pub mod time;
#[cfg(test)]
mod time_tests;
mod tray_overflow;
#[cfg(test)]
mod tray_overflow_tests;
mod view;

/// Most app-hit ids whose icons one bar search snapshot ensures per update.
const MAX_SURFACE_SEARCH_ICON_HITS: usize = 32;

pub use account_menu::AccountMenuState;
pub use app_icons::{AppIconBook, AppIconCache, AppIconOrigin, SharedAppIconBook};
pub use app_menu::{
    AppMenuAvailability, AppMenuCapabilities, AppMenuUi, MenuJumpAction, ResolvedJumpItem,
    ResolvedJumpSection, capabilities, fixture_jump_list, resolve_jump_sections,
};
pub use control_centre::{
    BluetoothFocus, QuickFeature, QuickPage, RadioEffects, RadioKind, RadioPending,
    RadioPendingEvent, RadioTarget, WifiConnecting, WifiFocus, WifiPasswordUi,
};
pub use dock_scale::islands_rest_height;
pub use flyout::{FlyoutEvent, FlyoutKind, FlyoutState};
pub use input::{DismissReason, dismiss_transient, key_preview, overlay_focus};
pub use model::{
    AppHit, BarApps, BarCatalog, BarRecent, BarTray, DEFAULT_USER_NAME, DockDrag, MenuState,
    NEW_APP_WINDOW_SECS, filter_snapshot, is_new_app, user_name_from,
};
pub use openotch_platform::recent::FIXTURE_NOW_UNIX_SECS;
pub(crate) use panels::{PopoverClip, popover_surface};
pub use power_menu::PowerMenuState;
pub use scenes::{BarSceneClass, app_spec, island_app_spec, nthing_app_spec, scene_class};
pub use state::{Event, State, reserves_space, step};
pub use time::relative_time;
pub use tray_overflow::{TrayOverflowPhase, TrayOverflowUi, monogram_label};
pub use view::{islands_resting_height, resting_height, view};

/// A native shell action the bar can ask for.
///
/// The bar calls the native shells; it never builds a Start menu, a search
/// index or a Task View of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShellAction {
    /// The real Windows Start menu, opened by simulating the Windows key.
    Start,
    /// The real Windows Search surface, opened by simulating Win+S.
    Search,
    /// The real Windows Search surface with typed text (Win+S then SendInput).
    SearchText(String),
    /// Windows Task Manager.
    TaskManager,
    /// Settings > Personalization > Taskbar.
    TaskbarSettings,
    /// Open Openotch's settings window through the host opener.
    OpenSettings,
    /// Open Windows Settings at its home page (`ms-settings:`).
    WindowsSettings,
    /// The real Windows Quick Settings surface (Win+A): Wi-Fi, volume, battery.
    QuickSettings,
    /// The real Windows notification centre (Win+N): the clock and the bell.
    NotificationCenter,
    /// Minimize every window and show the desktop (Win+D): the trailing sliver.
    ShowDesktop,
    /// Open Windows Settings' account page (`ms-settings:yourinfo`).
    AccountSettings,
    /// Open the user's profile folder in File Explorer.
    PersonalFolder,
    /// Open Windows Settings' Wi-Fi page (`ms-settings:network-wifi`).
    WifiSettings,
    /// Open Windows Settings' Bluetooth page (`ms-settings:bluetooth`).
    BluetoothSettings,
    /// Open the Windows Cast surface with Win+K.
    Cast,
    /// Open Windows Settings' Accessibility page (`ms-settings:easeofaccess`).
    AccessibilitySettings,
    /// Open Windows Settings' Night light page (`ms-settings:nightlight`).
    NightLightSettings,
    /// Open Windows Settings' Location privacy page (`ms-settings:privacy-location`).
    LocationPrivacySettings,
}

/// The page the Start panel shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StartPage {
    /// Pinned apps, recent apps and the All apps affordance.
    #[default]
    Home,
    /// Every app in the roster, as a scrollable list.
    All,
}

/// The keyboard cursor in Start or Search.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartFocus {
    /// A pinned app cell, by resolved Start pin index.
    Pinned(usize),
    /// A recent-file row, by recent-snapshot index.
    RecentFile(usize),
    /// A running fallback app in Recommended, by snapshot index.
    RecentApp(usize),
    /// A search or All-apps hit.
    Hit(AppHit),
    /// A footer target.
    Footer(StartFooter),
}

/// Which Start footer target owns the keyboard cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartFooter {
    /// The account avatar that opens the account menu.
    User,
    /// The settings gear.
    Gear,
    /// The power target that opens the power menu.
    Power,
}

/// Everything the bar view and poll read.
#[derive(Clone)]
pub struct BarState {
    /// Hidden, interactive or peeked.
    pub visibility: State,
    /// Which bar mode the surface belongs to: off, dev-only second bar, or the
    /// replacement.
    pub mode: BarMode,
    /// Which of the four theme views draws the bar.
    pub theme: Theme,
    /// Whether Start, Search and the apps share one centred cluster or split.
    pub layout: TaskbarLayout,
    /// The iOS dock's resting tile size.
    pub dock_size: DockSize,
    /// Whether the iOS dock keeps the Windows tray cluster beside it.
    pub taskbar_tray: bool,
    /// Whether the three floating islands replace the one unified pill.
    pub islands: bool,
    /// The live accent for underlines and Start glyphs.
    pub accent: Color,
    /// Whether the theme's dynamic surface tint is on (Material and Haze only).
    pub material_dynamic: bool,
    /// Whether the bar slides away on leave and returns on a bottom-edge hover.
    pub auto_hide: bool,
    /// How the bar draws its search entry: field, compact icon or hidden.
    pub search_affordance: SearchAffordance,
    /// Which engine the bar search entry opens.
    pub search_engine: SearchEngine,
    /// The text a search-field press submits to the routed search entry.
    pub search_text: String,
    /// The editable model behind the island search field.
    pub search_edit: TextEdit,
    /// The editable model behind the Start and Spotlight panel fields.
    ///
    /// It is separate from `search_edit` so Rune's per-field focus flag sync never
    /// collides while the island field stays mounted behind an open panel.
    pub panel_search_edit: TextEdit,
    /// Which page the Start panel shows.
    pub start_page: StartPage,
    /// The keyboard cursor in Start or Search.
    pub start_focus: Option<StartFocus>,
    /// Which Quick Settings detail card is expanded, if any.
    pub quick_page: QuickPage,
    /// The optimistic Wi-Fi or Bluetooth radio toggle awaiting confirmation.
    pub radio_pending: Option<RadioPending>,
    /// The keyboard cursor inside the Wi-Fi inline detail card, if moved into it.
    pub wifi_focus: Option<WifiFocus>,
    /// The inline masked Wi-Fi password editor; cleared on cancel, collapse, close and submit.
    pub wifi_password: WifiPasswordUi,
    /// The optimistic 16 second `Connecting...` display for one SSID.
    pub wifi_connecting: Option<WifiConnecting>,
    /// Whether the Wi-Fi detail card asked the worker to watch notifications.
    pub wifi_watching: bool,
    /// The keyboard cursor inside the Bluetooth inline detail card, if moved into it.
    pub bluetooth_focus: Option<BluetoothFocus>,
    /// Whether the Bluetooth detail card asked the worker to watch devices.
    pub bluetooth_watching: bool,
    /// Whether motion is instant.
    pub reduce_motion: bool,
    /// The persisted acrylic opt-in; the view only uses it when DWM supports it.
    pub acrylic: bool,
    /// The app roster.
    pub apps: BarApps,
    /// The installed-app catalog.
    pub catalog: BarCatalog,
    /// The recent-files list and uploaded icons.
    pub recent: BarRecent,
    /// Shared raw roster and catalog icons, also used by HyperSearch.
    pub icon_book: SharedAppIconBook,
    /// This surface's lazily uploaded icon pixels, resolved by app id.
    pub icon_cache: AppIconCache,
    /// The read-only tray snapshots and their workers.
    pub tray: BarTray,
    /// Forwards refresh and activation commands to the app worker.
    pub apps_tx: Option<SyncSender<AppsCommand>>,
    /// Forwards refresh and launch commands to the catalog worker.
    pub catalog_tx: Option<SyncSender<CatalogCommand>>,
    /// Forwards refresh and open commands to the recent-files worker.
    pub recent_tx: Option<SyncSender<RecentCommand>>,
    /// Persists the dock's pin list through the shared pin worker.
    pub pins_tx: Option<Sender<Vec<String>>>,
    /// Openotch's persisted Start pin ids, in pin order; unknown ids stay here
    /// and are hidden by the Start resolver.
    pub start_pins: Vec<AppId>,
    /// Persists the Start pin list through the shared Start pin worker.
    pub start_pins_tx: Option<Sender<Vec<String>>>,
    /// Forwards Start/Search/Task View and the context-menu actions to the
    /// native shell worker.
    pub shell_tx: Option<Sender<ShellAction>>,
    /// Forwards focus lease commands to the live focus worker; `None` in
    /// tests, headless scenes and runs without a focus worker.
    pub focus_tx: Option<Sender<FocusCommand>>,
    /// Shared Start/HyperSearch result state and action pane.
    pub search: crate::search::SearchUiState,
    /// Forwards queries to the unified search worker; `None` in tests/headless.
    pub search_tx: Option<Sender<SearchCommand>>,
    /// Forwards validated actions to the search action worker.
    pub search_action_tx: Option<SyncSender<SearchActionCommand>>,
    /// Forwards bar search presses to the live HyperSearch overlay host.
    pub search_overlay_tx: Option<Sender<crate::search::SearchOverlayCommand>>,
    /// Shared monotonic query id allocator; `None` keeps local ids in tests/scenes.
    pub query_ids: Option<crate::search::QueryIds>,
    /// Forwards copied paths to the existing clipboard copy worker.
    pub clipboard_tx: Option<Sender<ClipboardWrite>>,
    /// The stable focus-lease owner id for this overlay surface.
    pub overlay_id: OverlayFocusId,
    /// The open right-click menu's press point, if any.
    pub menu: Option<MenuState>,
    /// Per-surface app-menu jump-list cache and request guard.
    pub app_menu: app_menu::AppMenuUi,
    /// Forwards app menu jump-list reads and actions to the app-menu worker.
    pub app_menu_tx: Option<SyncSender<AppMenuCommand>>,
    /// The one open flyout above the bar, or none.
    pub flyout: FlyoutState,
    /// The hidden tray-overflow flyout's snapshot, cursor and worker channel.
    pub tray_overflow: TrayOverflowUi,
    /// The bar's stored wall clock in Unix seconds for relative times and New.
    ///
    /// Headless scenes keep [`FIXTURE_NOW_UNIX_SECS`]; the live minute poll
    /// refreshes it so the view never reads a clock.
    pub now_unix_secs: u64,
    /// The shared power menu state above Start's footer.
    pub power_menu: PowerMenuState,
    /// The account menu state above Start's footer avatar.
    pub account_menu: AccountMenuState,
    /// The 12-hour clock label.
    pub clock_label: String,
    /// The same time with an AM/PM suffix for the iOS tray.
    pub clock_ampm: String,
    /// The local date under the clock.
    pub date_label: String,
    /// Today's local calendar date as `(year, month, day)`.
    ///
    /// Headless scenes keep the deterministic fixture `(2026, 12, 6)`; the
    /// live minute poll refreshes it with the date label so the calendar never
    /// reads a clock from the view.
    pub today_ymd: (i32, u8, u8),
    /// The month the combined notification centre displays, `(year, month)`.
    ///
    /// Reset to today's month whenever the bell or clock opens the centre;
    /// scenes keep December 2026.
    pub centre_month: (i32, u8),
    /// Packed `hour << 8 | minute`; `u16::MAX` forces the first poll to read.
    pub clock_hhmm: u16,
    /// The hovered app index, used for the non-dock magnify scale.
    pub hovered: Option<usize>,
    /// Pure hover-preview state machine.
    pub preview_state: preview::PreviewState,
    /// Hover-preview settings mirrored from schema 14.
    pub preview_settings: preview::PreviewSettings,
    /// Preview host command channel; `None` in tests, headless scenes and runs without a host.
    pub preview_host_tx: Option<SyncSender<openotch_platform::preview::PreviewCommand>>,
    /// Rune preview overlay controller hook; `None` in tests, headless and without a host.
    pub preview_overlay: Option<Arc<dyn preview::PreviewOverlayController>>,
    /// Last hovered running app target recorded by a theme view for anchoring.
    pub preview_hover: Option<preview::PreviewHoverTarget>,
    /// The app target currently under the bar pointer, cleared on leave.
    ///
    /// Platform pointer rechecks see desktop windows and the popup but never
    /// bar icons, so this live hover is merged into their `over_app`.
    pub preview_hover_app: Option<AppId>,
    /// Bounded queue of host and overlay events pumped for the next poll.
    pub preview_inbox: VecDeque<preview::PreviewEvent>,
    /// Host commands waiting for space in the bounded host channel.
    ///
    /// Commands are retried on the next poll and while the queue is non-empty
    /// a short one-shot wake is armed, so a full channel can never drop a
    /// Hide and leave a stale topmost thumbnail or overlay behind.
    pub preview_host_outbox: VecDeque<openotch_platform::preview::PreviewCommand>,
    /// Whether the pointer left the bar body while a preview was visible.
    ///
    /// Auto-hide waits for the preview to close before sliding to peek, so the
    /// bar never slides out from under an open preview.
    pub preview_deferred_peek: bool,
    /// Whether the pointer left the bar body or the bar rested in Peek while a
    /// flyout was open.
    ///
    /// Auto-hide waits for the flyout to close before sliding to peek, so an
    /// open panel never slides away; the next poll after the flyout closes
    /// slides a still-shown auto-hidden bar to Peek.
    pub flyout_deferred_peek: bool,
    /// Whether a fullscreen foreground window currently hides this surface.
    ///
    /// The live set hides the overlay and dismisses open previews and
    /// transients while this is true; the user's Peek/Shown intent in
    /// [`Self::visibility`] is preserved so leaving fullscreen restores the bar.
    pub fullscreen: bool,
    /// The pointer's x within the iOS dock strip, in strip-local points.
    ///
    /// The dock uses this one value to compute every tile's cosine scale, so a
    /// paint-only icon never owns a per-tile hit region.
    pub pointer_x: Option<f32>,
    /// The iOS dock launch bounce: the app index and its normalised phase.
    ///
    /// A bounce is a paint offset only; it arms no idle tick when `None`.
    pub dock_bounce: Option<(usize, f32)>,
    /// The app drag currently in flight on the middle island, if any.
    pub drag: Option<DockDrag>,
    /// The last honest failure shown by the view.
    pub notice: Option<String>,
    /// Space below the body inside the window. The live Edge overlay supplies
    /// its own margin, so this stays zero; headless scenes place the bar inside
    /// the full display with the same margin.
    pub edge_inset: f32,
    /// The full width the live bar overlay occupies, used to keep the context
    /// menu inside the surface. Headless scenes keep the token default.
    pub bar_width: f32,
    /// The full height the bar overlay occupies, in view points.
    ///
    /// The live island overlay is the design's 540 pt window pinned to the
    /// display bottom; a headless export carries the whole display, so its
    /// height is passed here and the islands stay pinned to the real bottom
    /// edge at every scale.
    pub bar_height: f32,
    /// The logical display width in DIPs, or zero to clamp inside `bar_width`.
    ///
    /// Headless scenes leave this zero so their canvas is the clamp bounds;
    /// live surfaces carry the host display's logical width so display-local
    /// overlays (hover previews) clamp to the real monitor.
    pub display_width: f32,
    /// The logical display height in DIPs, or zero to clamp inside `bar_height`.
    pub display_height: f32,
    /// Display-local x of the bar overlay's top-left corner, in DIPs.
    ///
    /// Theme views record hover targets and anchors in bar-window-local
    /// points; hover previews add this origin to reach display-local points.
    pub window_origin_x: f32,
    /// Display-local y of the bar overlay's top-left corner, in DIPs.
    pub window_origin_y: f32,
    /// The monitor device name this surface draws on, lowercased. The app roster
    /// is filtered to windows on this display; empty means the deterministic
    /// fixture or a headless scene and shows every app.
    pub display: String,
    /// The display name shown in Start's footer: the live `USERNAME` trimmed,
    /// or [`DEFAULT_USER_NAME`] for headless scenes and an empty environment.
    pub user_name: String,
    /// Whether the host installed the settings opener for this live surface.
    /// Headless scenes keep `false` and disable the gear.
    pub settings_available: bool,
    /// Whether this surface owns the tray indicators and their workers. Only
    /// the primary display sets this, so a multi-display setup has one tray.
    pub is_primary: bool,
    /// Headless fixture wallpaper blur sigma; live runs keep `0.0`.
    ///
    /// Glass theme slices pass this to `ui::glass::glass_surface` as the
    /// fixture blur. Scenes set it through [`Self::set_fixture_wallpaper`] /
    /// [`Self::with_fixture_wallpaper`]; live code leaves it zero and no
    /// wallpaper is drawn.
    pub fixture_glass_blur: f32,
    /// Explicit native host-glass override; live views scope the real
    /// `Cx::window_backdrop_supported` answer instead.
    pub native_glass: bool,
}

impl Default for BarState {
    fn default() -> Self {
        Self {
            visibility: State::default(),
            mode: BarMode::default(),
            theme: Theme::Ios,
            layout: TaskbarLayout::Centered,
            dock_size: DockSize::Medium,
            taskbar_tray: false,
            islands: false,
            accent: tokens::ACCENT_CYAN,
            material_dynamic: false,
            auto_hide: false,
            search_affordance: SearchAffordance::Field,
            search_engine: SearchEngine::Windows,
            search_text: String::new(),
            search_edit: TextEdit::default(),
            panel_search_edit: TextEdit::default(),
            start_page: StartPage::Home,
            start_focus: None,
            quick_page: QuickPage::Root,
            radio_pending: None,
            wifi_focus: None,
            wifi_password: WifiPasswordUi::default(),
            wifi_connecting: None,
            wifi_watching: false,
            bluetooth_focus: None,
            bluetooth_watching: false,
            reduce_motion: false,
            acrylic: false,
            fixture_glass_blur: 0.0,
            native_glass: false,
            apps: BarApps::default(),
            catalog: BarCatalog::default(),
            recent: BarRecent::default(),
            icon_book: SharedAppIconBook::default(),
            icon_cache: AppIconCache::default(),
            tray: BarTray::default(),
            apps_tx: None,
            catalog_tx: None,
            recent_tx: None,
            pins_tx: None,
            start_pins: Vec::new(),
            start_pins_tx: None,
            shell_tx: None,
            focus_tx: None,
            search: crate::search::SearchUiState::default(),
            search_tx: None,
            search_action_tx: None,
            search_overlay_tx: None,
            query_ids: None,
            clipboard_tx: None,
            overlay_id: OverlayFocusId(0),
            menu: None,
            app_menu: app_menu::AppMenuUi::default(),
            app_menu_tx: None,
            flyout: FlyoutState::None,
            tray_overflow: TrayOverflowUi::default(),
            now_unix_secs: FIXTURE_NOW_UNIX_SECS,
            power_menu: PowerMenuState::Closed,
            account_menu: AccountMenuState::Closed,
            clock_label: String::from("9:41"),
            clock_ampm: String::from("9:41 AM"),
            date_label: String::from("Sunday, December 6"),
            today_ymd: (2026, 12, 6),
            centre_month: (2026, 12),
            clock_hhmm: u16::MAX,
            hovered: None,
            preview_state: preview::PreviewState::default(),
            preview_settings: preview::PreviewSettings::default(),
            preview_host_tx: None,
            preview_overlay: None,
            preview_hover: None,
            preview_hover_app: None,
            preview_inbox: VecDeque::new(),
            preview_host_outbox: VecDeque::new(),
            preview_deferred_peek: false,
            flyout_deferred_peek: false,
            fullscreen: false,
            pointer_x: None,
            dock_bounce: None,
            drag: None,
            notice: None,
            edge_inset: 0.0,
            bar_width: tokens::BAR_WIDTH,
            bar_height: tokens::BAR_ISLAND_WINDOW_HEIGHT,
            display_width: 0.0,
            display_height: 0.0,
            window_origin_x: 0.0,
            window_origin_y: 0.0,
            display: String::new(),
            user_name: String::from(DEFAULT_USER_NAME),
            settings_available: false,
            is_primary: true,
        }
    }
}

impl BarState {
    /// The headless fixture blur sigma; zero in live runs.
    #[must_use]
    pub fn fixture_glass(&self) -> f32 {
        self.fixture_glass_blur
    }

    /// Whether host Glass is available for this taskbar build.
    ///
    /// True for an explicit scene/test override or the live capability scoped
    /// by [`crate::glass::glass_native`] while the view builds. Headless
    /// fixture scenes leave it false and use the dense fallback plus wallpaper.
    #[must_use]
    pub fn native_glass_available(&self) -> bool {
        self.native_glass || crate::glass::current_native_glass()
    }

    /// Opt this state into the headless fixture wallpaper with `blur` sigma.
    pub fn set_fixture_wallpaper(&mut self, blur: f32) {
        self.fixture_glass_blur = if blur.is_finite() { blur.max(0.0) } else { 0.0 };
        self.native_glass = false;
    }

    /// Builder form of [`Self::set_fixture_wallpaper`].
    #[must_use]
    pub fn with_fixture_wallpaper(mut self, blur: f32) -> Self {
        self.set_fixture_wallpaper(blur);
        self
    }
    /// Send one focus command when a live focus worker is attached.
    fn send_focus(&self, command: FocusCommand) {
        if let Some(tx) = &self.focus_tx {
            // A stopped worker cannot restore focus; the bar stays usable and
            // the bridge reports worker failures through the notice.
            let _ = tx.send(command);
        }
    }

    /// Arm the focus lease before opening a panel or menu.
    pub fn arm_focus(&self) {
        self.send_focus(FocusCommand::Arm {
            owner: self.overlay_id,
        });
    }

    /// Explicitly release the lease so the previous window can be restored.
    pub fn release_focus(&self) {
        self.send_focus(FocusCommand::Release {
            owner: self.overlay_id,
        });
    }

    /// Report that Rune observed keyboard focus on this overlay.
    pub fn overlay_focused(&self) {
        self.send_focus(FocusCommand::OverlayFocused {
            owner: self.overlay_id,
        });
    }

    /// Report that Rune observed keyboard blur on this overlay.
    pub fn overlay_blurred(&self) {
        self.send_focus(FocusCommand::OverlayBlurred {
            owner: self.overlay_id,
        });
    }

    /// The stable Rune key of the open panel's text field, when it has one.
    #[must_use]
    pub fn open_panel_focus_key(&self) -> Option<&'static str> {
        let kind = self.flyout.kind()?;
        if self.search.confirm_uninstall.is_some() {
            return Some(crate::search::CONFIRM_NO_KEY);
        }
        match kind {
            FlyoutKind::Start => Some("start-search-field"),
            FlyoutKind::Spotlight => Some("search-field"),
            _ => None,
        }
    }

    /// The theme tokens for the bar's live accent and dynamic-tint preference.
    ///
    /// Only Material and Haze honour the dynamic tint; every theme takes the
    /// live accent, including iOS and Nothing.
    #[must_use]
    pub fn tokens(&self) -> ThemeTokens {
        let dynamic = self.material_dynamic && self.theme.uses_dynamic_color();
        ThemeTokens::for_accent(self.theme, self.accent, dynamic)
    }

    /// Apply one radio snapshot through the optimistic radio state machine.
    ///
    /// A snapshot matching the pending target confirms it; a disagreeing or
    /// unavailable snapshot rolls it back with an honest notice. Returns
    /// whether visible state changed. The bar worker calls this for every
    /// radio snapshot so the tile never shows a stale optimistic state.
    pub fn apply_radio_snapshot(
        &mut self,
        snapshot: openotch_platform::radios::RadioSnapshot,
    ) -> bool {
        control_centre::radio_snapshot(self, snapshot)
    }

    /// Apply one Wi-Fi worker snapshot through the card's state guards.
    ///
    /// A snapshot confirming the connected SSID clears the bounded connecting
    /// display, and a snapshot resolving or removing the password target closes
    /// the masked editor. Returns whether visible state changed.
    pub fn apply_wifi_snapshot(&mut self, snapshot: openotch_platform::wifi::WifiSnapshot) -> bool {
        control_centre::wifi_snapshot(self, snapshot)
    }

    /// Apply one Bluetooth worker snapshot through the card's stale-focus guard.
    ///
    /// A focused device row that disappeared or became inert is cleared, and an
    /// identical snapshot reports no visible change. Returns whether visible
    /// state changed.
    pub fn apply_bluetooth_snapshot(
        &mut self,
        snapshot: openotch_platform::bluetooth::BluetoothSnapshot,
    ) -> bool {
        control_centre::bluetooth_snapshot(self, snapshot)
    }

    /// Apply one pure search event and execute its typed effects.
    ///
    /// Returns whether visible state changed. Effects are sent through the
    /// injected search, action, pins, clipboard and shell channels; a missing
    /// channel becomes an honest notice instead of fabricated fallback hits.
    pub fn apply_search_event(&mut self, event: crate::search::SearchUiEvent) -> bool {
        use crate::search::SearchUiEffects;
        let snapshot_arrived = matches!(event, crate::search::SearchUiEvent::Snapshot(_));
        let (next, effects) = crate::search::state::step(self.search.clone(), event);
        let mut changed = next != self.search;
        self.search = next;
        for effect in effects {
            match effect {
                SearchUiEffects::SendQuery(mut query) => {
                    if let Some(tx) = &self.search_tx {
                        if let Some(ids) = &self.query_ids {
                            // Share one monotonic request sequence with the
                            // HyperSearch overlay so both surfaces agree with
                            // the worker's latest-wins guard.
                            let real = ids.next();
                            query.request = real;
                            self.search.request_id = real;
                            self.search.last_revision = Revision(0);
                            changed = true;
                        }
                        if tx.send(SearchCommand::Query(query)).is_err() {
                            self.search.set_unavailable("The search worker has stopped");
                            changed = true;
                        }
                    } else {
                        self.search
                            .set_unavailable("Search is unavailable in this run");
                        changed = true;
                    }
                }
                SearchUiEffects::ExecuteAction { request, .. } => {
                    if let Some(tx) = &self.search_action_tx {
                        if tx.try_send(SearchActionCommand::Execute(request)).is_err() {
                            self.search.notice =
                                Some(String::from("The search action worker is unavailable"));
                            self.search.pending_action = None;
                            changed = true;
                        }
                    } else {
                        self.search.notice =
                            Some(String::from("Search actions are unavailable in this run"));
                        self.search.pending_action = None;
                        changed = true;
                    }
                }
                SearchUiEffects::PinToDock { app_id, pinned } => {
                    if self.apps.is_pinned(&app_id) != pinned {
                        self.toggle_pin(&app_id);
                    }
                    self.search.set_pinned_app(&app_id, pinned);
                    if let Some(tx) = &self.search_tx {
                        let ids: Vec<AppId> =
                            self.apps.pin_ids().into_iter().map(AppId::new).collect();
                        let _ = tx.send(SearchCommand::SetPinnedApps(ids));
                    }
                    changed = true;
                }
                SearchUiEffects::PinToStart { app_id, pinned } => {
                    if let Some(notice) = self.set_start_pin(&app_id, pinned) {
                        self.search.notice = Some(String::from(notice));
                    }
                    changed = true;
                }
                SearchUiEffects::CopyPath(path) => {
                    let notice = match &self.clipboard_tx {
                        Some(tx) if tx.send(ClipboardWrite::Text(path)).is_ok() => {
                            String::from("Path copied")
                        }
                        Some(_) => String::from("The clipboard worker has stopped"),
                        None => String::from("Copy path is unavailable in this run"),
                    };
                    self.search.notice = Some(notice);
                    changed = true;
                }
                SearchUiEffects::OpenSettings { .. } => {
                    view::request_shell(self, ShellAction::OpenSettings);
                    changed = true;
                }
                SearchUiEffects::RefreshAfterUninstall => {
                    if let Some(tx) = &self.catalog_tx {
                        if tx.try_send(CatalogCommand::Refresh).is_ok() {
                            self.catalog.requested = true;
                            changed = true;
                        } else {
                            // A full queue leaves the request for the next
                            // poll's existing minute wake instead of blocking.
                            self.catalog.requested = false;
                        }
                    }
                    if let Some(tx) = &self.search_tx {
                        // Best effort: the catalog snapshot feeds the corpus.
                        let _ = tx.send(SearchCommand::RefreshAux);
                    }
                }
                SearchUiEffects::Select(_) => {}
                SearchUiEffects::CloseSurface => {
                    if self.flyout.is_open() {
                        self.flyout.close();
                        changed = true;
                    }
                    if self.start_focus.take().is_some() {
                        changed = true;
                    }
                    self.close_power_menu();
                    self.close_account_menu();
                }
            }
        }
        if snapshot_arrived {
            let _ = self.ensure_surface_icons();
        }
        changed
    }

    /// Apply one search worker snapshot through the late-snapshot guard.
    pub fn apply_search_snapshot(&mut self, snapshot: SearchSnapshot) -> bool {
        self.apply_search_event(crate::search::SearchUiEvent::Snapshot(snapshot))
    }

    /// Show the honest unavailable search state with no fallback hits.
    pub fn apply_search_unavailable(&mut self, reason: impl Into<String>) -> bool {
        self.apply_search_event(crate::search::SearchUiEvent::ServiceUnavailable(
            reason.into(),
        ))
    }

    /// Apply one search action worker event to the owning surface.
    pub fn apply_search_action_event(&mut self, event: SearchActionEvent) -> bool {
        self.apply_search_event(crate::search::state::action_event(event))
    }

    /// Reset the shared search surface for Start search (scope `Start`).
    pub fn reset_search_for_start(&mut self) {
        self.search.reset_for_scope(SearchScope::Start);
    }

    /// Update the configured Files result limit for Start search, clamped.
    pub fn set_search_file_limit(&mut self, file_limit: u8) -> bool {
        let limit = file_limit.clamp(MIN_FILE_LIMIT, MAX_FILE_LIMIT);
        if self.search.file_limit == limit {
            return false;
        }
        self.search.file_limit = limit;
        true
    }

    /// Mirror persisted pins into the search state and corpus.
    pub fn sync_search_pins(&mut self, pins: &[String]) {
        let ids: Vec<AppId> = pins.iter().cloned().map(AppId::new).collect();
        self.search.set_pinned_ids(&ids);
        if let Some(tx) = &self.search_tx {
            let _ = tx.send(SearchCommand::SetPinnedApps(ids));
        }
    }

    /// Replace the persisted Start pin list and mirror it into search state.
    ///
    /// The list is sanitized like dock pins (trim, non-empty, dedupe, bounded);
    /// unknown ids stay persisted in pin order and are hidden by Start's
    /// resolver when no catalog or roster entry matches them.
    pub fn sync_start_pins(&mut self, pins: &[String]) {
        let clean = crate::config::sanitize_taskbar_pins(pins);
        self.start_pins = clean.iter().cloned().map(AppId::new).collect();
        self.search.set_start_pinned_ids(&self.start_pins);
    }

    /// The persisted Start pin ids, in pin order, for relay delivery.
    #[must_use]
    pub fn start_pin_ids(&self) -> Vec<String> {
        self.start_pins
            .iter()
            .map(|id| id.as_str().to_owned())
            .collect()
    }

    /// Close bar transients and route one bar search entry press.
    ///
    /// This is the one router every theme and every affordance (field or
    /// compact icon) calls. The configured engine decides the destination:
    /// - `Windows`: empty/None seed sends `ShellAction::Search` (Win+S); a
    ///   non-empty seed sends `ShellAction::SearchText(text)` (Win+S then
    ///   SendInput). It never opens the overlay or internal Spotlight.
    /// - `HyperSearch`: sends one [`crate::search::SearchOverlayCommand::Open`]
    ///   with the seed and never injects Win+S.
    ///
    /// Returns whether the command was queued. A missing or stopped channel
    /// records an honest notice instead of pretending it worked.
    pub fn open_search_entry(&mut self, seed: Option<String>) -> bool {
        self.menu = None;
        self.flyout.close();
        self.start_focus = None;
        self.close_power_menu();
        self.close_account_menu();
        match self.search_engine {
            SearchEngine::Windows => self.open_windows_search(seed),
            SearchEngine::HyperSearch => self.open_hypersearch_from_bar(seed.unwrap_or_default()),
        }
    }

    /// Send one Windows Search shell action; missing or stopped shell workers
    /// leave an honest notice.
    fn open_windows_search(&mut self, seed: Option<String>) -> bool {
        let action = match seed {
            Some(text) if !text.is_empty() => ShellAction::SearchText(text),
            _ => ShellAction::Search,
        };
        let notice = match &self.shell_tx {
            Some(tx) => match tx.send(action) {
                Ok(()) => return true,
                Err(_) => "The shell action worker has stopped",
            },
            None => "Windows Search is unavailable in this run",
        };
        self.notice = Some(String::from(notice));
        false
    }

    /// Close bar transients and open HyperSearch from a bar search entry.
    ///
    /// Returns whether the open command was queued; a missing host channel
    /// leaves an honest notice on the bar.
    pub fn open_hypersearch_entry(&mut self, seed: String) -> bool {
        self.menu = None;
        self.flyout.close();
        self.start_focus = None;
        self.close_power_menu();
        self.close_account_menu();
        self.open_hypersearch_from_bar(seed)
    }

    /// Show an honest bar notice when a HyperSearch open request fails after
    /// it left the bar (no overlay could be created, or the host refused it).
    ///
    /// The bar-side companion to `HyperSearchSurface::open_failed`: call this
    /// when no overlay surface exists to carry the notice. An empty reason
    /// uses a written fallback so the bar never shows a blank banner.
    pub fn report_search_overlay_failure(&mut self, reason: impl Into<String>) -> bool {
        let reason = reason.into();
        let trimmed = reason.trim();
        let notice = String::from(if trimmed.is_empty() {
            "HyperSearch could not open"
        } else {
            trimmed
        });
        if self.notice.as_deref() == Some(notice.as_str()) {
            return false;
        }
        self.notice = Some(notice);
        true
    }

    /// Send one HyperSearch overlay open command for this surface's display.
    ///
    /// A missing or stopped host channel records an honest notice instead of
    /// pretending it opened.
    pub fn open_hypersearch_from_bar(&mut self, seed: String) -> bool {
        let command = crate::search::SearchOverlayCommand::Open {
            display: self.display.clone(),
            seed,
        };
        let opened = self
            .search_overlay_tx
            .as_ref()
            .is_some_and(|tx| tx.send(command).is_ok());
        if !opened {
            self.notice = Some(String::from("HyperSearch is unavailable in this run"));
        }
        opened
    }

    /// Route a lone Windows key press to Openotch's own Start panel.
    ///
    /// Only active while Openotch replaces the Windows taskbar in takeover
    /// mode. An already open Start closes so repeated presses toggle it, and a
    /// non-takeover surface ignores the press (the native taskbar handles it).
    pub fn open_windows_key_entry(&mut self) -> bool {
        if self.mode != BarMode::Takeover {
            return false;
        }
        if self.flyout.kind() == Some(FlyoutKind::Start) {
            return dismiss_transient(self, DismissReason::Action);
        }
        let bar = self.tokens().bar();
        let anchor = view::start_anchor(self, &bar);
        panels::open_panel(self, FlyoutKind::Start, anchor);
        true
    }

    /// Route Win+S / Win+Q to Openotch's search path without native Win+S.
    ///
    /// HyperSearch opens the dedicated overlay; every other engine opens
    /// Openotch's own Start search page and never injects a Windows key chord,
    /// so the low-level hook can never recurse into the native taskbar search.
    pub fn open_system_search_entry(&mut self) -> bool {
        if self.mode != BarMode::Takeover {
            return false;
        }
        match self.search_engine {
            SearchEngine::HyperSearch => self.open_hypersearch_from_bar(String::new()),
            SearchEngine::Windows => {
                let bar = self.tokens().bar();
                let anchor = view::start_anchor(self, &bar);
                panels::open_panel(self, FlyoutKind::Start, anchor);
                true
            }
        }
    }

    /// Toggle one app's pin on the dock and persist the new list.
    ///
    /// Returns the new pinned state. The local flag always flips immediately.
    /// A live surface sends its full pin list through `pins_tx`; a stopped
    /// channel sets an honest notice so the press never pretends the list was
    /// saved. A headless scene has no channel and stays silent.
    pub fn toggle_pin(&mut self, id: &AppId) -> bool {
        let pinned = self.apps.toggle_pin(id);
        let failed = match &self.pins_tx {
            // The channel is unbounded, so this send never blocks the UI
            // thread; it only fails when the live pin worker has stopped.
            Some(tx) => tx.send(self.apps.pin_ids()).is_err(),
            None => false,
        };
        if failed {
            self.notice = Some(String::from("Pinned apps could not be saved"));
        }
        pinned
    }

    /// Ask the catalog worker to launch one installed app.
    ///
    /// Returns `true` when the command was queued. An unknown id, a missing
    /// channel or a stopped/full channel sets an honest notice and returns
    /// `false`.
    pub fn launch_catalog(&mut self, id: &AppId) -> bool {
        let Some(entry) = self.catalog.entry_by_id(id).cloned() else {
            self.notice = Some(String::from("This app is not in the installed catalog"));
            return false;
        };
        let Some(tx) = &self.catalog_tx else {
            self.notice = Some(String::from("Installed apps are unavailable in this run"));
            return false;
        };
        let command = CatalogCommand::Launch {
            name: entry.name,
            launcher: entry.launcher,
        };
        match tx.try_send(command) {
            Ok(()) => true,
            Err(TrySendError::Full(_)) => {
                self.notice = Some(String::from("The installed app catalog is busy"));
                false
            }
            Err(TrySendError::Disconnected(_)) => {
                self.notice = Some(String::from("The installed app catalog has stopped"));
                false
            }
        }
    }

    /// Ask the recent-files worker to open one snapshot entry.
    ///
    /// Returns `true` when the command was queued. A missing entry, a missing
    /// channel or a stopped/full channel sets an honest notice and returns
    /// `false`.
    pub fn activate_recent(&mut self, index: usize) -> bool {
        let Some(entry) = self.recent.entry(index).cloned() else {
            self.notice = Some(String::from("That recent file is no longer available"));
            return false;
        };
        let Some(tx) = &self.recent_tx else {
            self.notice = Some(String::from("Recent files are unavailable in this run"));
            return false;
        };
        match tx.try_send(RecentCommand::Open { path: entry.path }) {
            Ok(()) => true,
            Err(TrySendError::Full(_)) => {
                self.notice = Some(String::from("The recent-files worker is busy"));
                false
            }
            Err(TrySendError::Disconnected(_)) => {
                self.notice = Some(String::from("The recent-files worker has stopped"));
                false
            }
        }
    }

    /// Apply one catalog worker event.
    ///
    /// A snapshot replaces the list and uploads icons; a launch failure only
    /// sets the visible notice so the last good catalog stays usable. Returns
    /// whether the event changed visible state.
    pub fn apply_catalog_event(&mut self, event: CatalogEvent) -> bool {
        match event {
            CatalogEvent::Snapshot(snapshot) => {
                self.catalog.apply(snapshot);
                {
                    let mut book = lock_icon_book(&self.icon_book);
                    let _ = book.apply_catalog(&self.catalog.snapshot);
                }
                let _ = self.ensure_surface_icons();
                true
            }
            CatalogEvent::Failed(reason) => {
                if self.notice.as_deref() == Some(reason.as_str()) {
                    return false;
                }
                self.notice = Some(reason);
                true
            }
        }
    }

    /// Apply one recent-files worker event.
    ///
    /// A snapshot replaces the list; a failure sets the visible notice. Scan
    /// failures already travel as a snapshot's `unavailable` field. Returns
    /// whether the event changed visible state.
    pub fn apply_recent_event(&mut self, event: RecentEvent) -> bool {
        match event {
            RecentEvent::Snapshot(snapshot) => {
                self.recent.apply(snapshot);
                true
            }
            RecentEvent::Failed(reason) => {
                if self.notice.as_deref() == Some(reason.as_str()) {
                    return false;
                }
                self.notice = Some(reason);
                true
            }
        }
    }

    /// Whether the bar's interactive surface is on screen.
    ///
    /// A `Peek` bar has slid below the bottom edge, so it keeps no clock wake
    /// and no worker traffic until the edge trigger brings it back.
    #[must_use]
    pub fn visible(&self) -> bool {
        self.visibility == State::Shown
    }

    /// Close the shared power menu, if it is open.
    pub fn close_power_menu(&mut self) {
        self.power_menu = PowerMenuState::Closed;
    }

    /// Close the account menu, if it is open.
    pub fn close_account_menu(&mut self) {
        self.account_menu = AccountMenuState::Closed;
    }

    /// Replace the stored wall clock and report whether relative times moved.
    ///
    /// The live poll calls this on the minute change; scenes and tests set it
    /// directly so views never touch a system clock.
    pub fn set_now_unix_secs(&mut self, now: u64) -> bool {
        if self.now_unix_secs == now {
            return false;
        }
        self.now_unix_secs = now;
        true
    }

    /// Replace the search text and its editable model together, so a scene or
    /// a test sees the same query the field shows.
    pub fn set_search_text(&mut self, text: impl Into<String>) {
        let text = text.into();
        self.search_text = text.clone();
        self.search_edit.replace_text(text.clone());
        self.panel_search_edit.replace_text(text);
        self.start_focus = None;
    }

    /// Copy the stored query into the Start/Search panel field model.
    pub fn load_panel_search(&mut self) {
        self.panel_search_edit = TextEdit::new(self.search_text.clone());
    }

    /// Clear every search field model and the stored query together.
    pub fn clear_search(&mut self) {
        self.search_text.clear();
        self.search_edit.clear();
        self.panel_search_edit.clear();
        self.start_focus = None;
        self.search.clear_for_close();
    }

    /// Mirror the field's current text into the query the panels filter on.
    pub fn sync_search_text(&mut self) {
        self.search_text = self.search_edit.text.clone();
    }

    /// Point the clock at `hour:minute` and report whether the visible text
    /// changed. A repeated minute allocates nothing.
    pub fn set_clock(&mut self, hour: u8, minute: u8) -> bool {
        let packed = (u16::from(hour) << 8) | u16::from(minute);
        if self.clock_hhmm == packed {
            return false;
        }
        let label = clock::format_hhmm(hour, minute);
        let changed = label != self.clock_label;
        self.clock_label = label;
        self.clock_ampm = clock::format_hm_ampm(hour, minute);
        self.clock_hhmm = packed;
        changed
    }

    /// Ask the power worker to perform one action.
    ///
    /// Returns `true` when the request reached the worker. With no attached
    /// worker or a stopped worker, sets an honest notice and returns `false`.
    pub fn send_power(&mut self, action: PowerAction) -> bool {
        let notice = match &self.tray.power_tx {
            Some(tx) if tx.send(action).is_ok() => return true,
            Some(_) => "The power worker has stopped",
            None => "Power actions are unavailable in this run",
        };
        let notice = String::from(notice);
        self.tray.power_error = Some(notice.clone());
        self.notice = Some(notice);
        false
    }

    /// Apply one power worker result to the visible notice.
    ///
    /// A failure shows an action-specific honest notice. A success clears only
    /// the notice this state set after a power failure, so an unrelated notice
    /// from another feature is preserved. Returns whether the visible notice
    /// changed.
    pub fn apply_power_result(&mut self, result: PowerResult) -> bool {
        match result.result {
            Err(reason) => {
                let notice = result.action.failure_notice(&reason);
                if self.notice.as_deref() == Some(notice.as_str())
                    && self.tray.power_error.as_deref() == Some(notice.as_str())
                {
                    return false;
                }
                self.tray.power_error = Some(notice.clone());
                self.notice = Some(notice);
                true
            }
            Ok(()) => {
                let Some(power_notice) = self.tray.power_error.take() else {
                    return false;
                };
                if self.notice.as_deref() == Some(power_notice.as_str()) {
                    self.notice = None;
                    true
                } else {
                    false
                }
            }
        }
    }

    /// The uploaded icon pixels for `id` from the unified roster and catalog book.
    #[must_use]
    pub fn app_icon(&self, id: &AppId) -> Option<&Pixels> {
        self.icon_cache.get(id)
    }

    /// Whether the unified icon cache currently holds pixels for `id`.
    #[must_use]
    pub fn has_app_icon(&self, id: &AppId) -> bool {
        self.icon_cache.contains(id)
    }

    /// Ensure uploaded pixels for `ids`; returns how many uploads ran.
    pub fn ensure_app_icons(&mut self, ids: &[AppId]) -> usize {
        let book = lock_icon_book(&self.icon_book);
        self.icon_cache.ensure(&book, ids.iter())
    }

    /// Replace the shared icon book handle and refill this surface's cache.
    pub fn set_icon_book(&mut self, book: SharedAppIconBook) {
        if !Arc::ptr_eq(&self.icon_book, &book) {
            self.icon_book = book;
        }
        self.icon_cache.clear();
        let _ = self.ensure_surface_icons();
    }

    /// Feed this state's roster and catalog icons into the shared book and cache.
    pub fn sync_app_icons(&mut self) {
        {
            let mut book = lock_icon_book(&self.icon_book);
            let _ = book.apply_roster(&self.apps.snapshot);
            let _ = book.apply_catalog(&self.catalog.snapshot);
        }
        let _ = self.ensure_surface_icons();
    }

    /// Replace the roster and upload the icons this surface still needs.
    pub fn apply_apps_snapshot(&mut self, snapshot: AppsSnapshot) {
        self.apps.apply(snapshot);
        let _ = self.ensure_surface_icons();
    }

    /// Whether Start or Spotlight search is open on this surface.
    fn search_surface_open(&self) -> bool {
        matches!(
            self.flyout.kind(),
            Some(FlyoutKind::Start | FlyoutKind::Spotlight)
        )
    }

    /// Upload pixels for the roster, Start catalog and search app-hit ids.
    ///
    /// Bounded to the roster cap, the catalog cap and a fixed app-hit cap, so a
    /// surface uploads at most one bounded batch on open or update.
    pub fn ensure_surface_icons(&mut self) -> usize {
        let mut ids: Vec<AppId> = Vec::new();
        let mut seen: HashSet<AppId> = HashSet::new();
        let mut push = |id: &AppId| {
            if seen.insert(id.clone()) {
                ids.push(id.clone());
            }
        };
        for app in self.apps.snapshot.apps.iter().take(model::MAX_BAR_ICONS) {
            push(&app.id);
        }
        if self.search_surface_open() {
            for entry in self.catalog.snapshot.entries.iter().take(MAX_CATALOG) {
                push(&entry.id);
            }
            if let Some(snapshot) = &self.search.snapshot {
                let mut hits = 0usize;
                'hits: for section in &snapshot.sections {
                    for hit in &section.hits {
                        if let IconRef::App(id) = &hit.icon {
                            if hits >= MAX_SURFACE_SEARCH_ICON_HITS {
                                break 'hits;
                            }
                            hits += 1;
                            push(id);
                        }
                    }
                }
            }
        }
        let book = lock_icon_book(&self.icon_book);
        self.icon_cache.ensure(&book, ids.iter())
    }
}

/// Lock the shared app-icon book, recovering from a poisoned worker panic.
pub(crate) fn lock_icon_book(book: &SharedAppIconBook) -> MutexGuard<'_, AppIconBook> {
    book.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl crate::search::SearchSurface for BarState {
    fn search_ui(&self) -> &crate::search::SearchUiState {
        &self.search
    }

    fn app_icon(&self, id: &AppId) -> Option<&Pixels> {
        BarState::app_icon(self, id)
    }

    fn apply_surface_event(&mut self, event: crate::search::SearchUiEvent) {
        let _ = self.apply_search_event(event);
    }
}

/// Read the local clock once a minute and ask for the app roster once.
///
/// A hidden bar returns before reading anything and arms no wake, so idle means
/// zero frames and zero worker traffic. A visible bar wakes on the next whole
/// minute, never on a fixed polling grid, and asks the app worker once per
/// showing.
pub fn poll(state: &mut BarState, t: f64, tx: &mut Tx) -> bool {
    if is_headless() {
        return false;
    }
    if !state.visible() {
        if state.visibility == State::Peek && state.flyout.is_open() && state.mode != BarMode::Off {
            // A flyout owns the bar while it is open: keep it shown instead of
            // closing the panel merely because auto-hide left the resting
            // state in Peek before the panel could promote it. Remember the
            // pending peek so the poll after the flyout closes slides the bar
            // back if the pointer never returned to the bar body.
            state.visibility = State::Shown;
            state.flyout_deferred_peek = true;
        } else {
            // A hidden bar arms no wake and forgets the last showing, so the
            // next show asks the workers exactly once more.
            state.apps.requested = false;
            state.catalog.requested = false;
            state.recent.requested = false;
            state.tray.requested = false;
            state.hovered = None;
            let _ = preview::clear_preview(state);
            state.preview_hover = None;
            state.preview_hover_app = None;
            state.preview_deferred_peek = false;
            state.flyout_deferred_peek = false;
            state.preview_inbox.clear();
            state.pointer_x = None;
            state.dock_bounce = None;
            state.drag = None;
            state.start_focus = None;
            state.menu = None;
            state.app_menu.clear();
            state.radio_pending = None;
            if state.quick_page == QuickPage::Wifi
                || state.wifi_watching
                || state.wifi_password.open
            {
                control_centre::stop_wifi_watch(state);
            }
            if state.quick_page == QuickPage::Bluetooth || state.bluetooth_watching {
                control_centre::stop_bluetooth_watch(state);
            }
            state.quick_page = QuickPage::Root;
            state.wifi_focus = None;
            state.wifi_connecting = None;
            state.bluetooth_focus = None;
            state.icon_cache.clear();
            state.flyout.close();
            state.close_power_menu();
            state.close_account_menu();
            if !state.preview_host_outbox.is_empty() {
                let _ = preview::flush_outbox(state);
                if !state.preview_host_outbox.is_empty() {
                    // A full host channel retries shortly; the wake ends as soon
                    // as the queued Hide reaches the worker.
                    tx.wake_after(std::time::Duration::from_millis(20));
                }
            }
            return false;
        }
    }
    let first_clock = state.clock_hhmm == u16::MAX;
    let (hour, minute, second) = clock::now_hms();
    let mut changed = control_centre::poll(state, t);
    changed |= state.set_clock(hour, minute);
    if changed {
        state.date_label = clock::today_label();
        state.today_ymd = clock::today_ymd();
    }
    if first_clock || changed {
        state.set_now_unix_secs(clock::now_unix_secs());
    }
    // The tray is read once on the first showing and again when the minute
    // changes; it never adds a per-second wake.
    if !state.tray.requested || changed {
        state.tray.requested = true;
        changed |= state.tray.request_refresh();
    }
    if !state.apps.requested {
        state.apps.requested = true;
        match &state.apps_tx {
            Some(apps_tx) => {
                if apps_tx.send(AppsCommand::Refresh).is_err() {
                    changed |= state.apps.set_unavailable("The app worker has stopped");
                }
            }
            None if state.apps.snapshot.is_empty() && state.apps.snapshot.unavailable.is_none() => {
                changed |= state
                    .apps
                    .set_unavailable("App enumeration is unavailable in this run");
            }
            None => {}
        }
    }
    if !state.catalog.requested {
        match &state.catalog_tx {
            Some(tx) => match tx.try_send(CatalogCommand::Refresh) {
                Ok(()) => state.catalog.requested = true,
                // A full queue leaves the flag false so the next wake retries;
                // the existing minute wake is the only timer.
                Err(TrySendError::Full(_)) => {}
                Err(TrySendError::Disconnected(_)) => {
                    state.catalog.requested = true;
                    changed |= state
                        .catalog
                        .set_unavailable("The installed app catalog has stopped");
                }
            },
            None if state.is_primary
                && state.catalog.is_empty()
                && state.catalog.error.is_none() =>
            {
                state.catalog.requested = true;
                changed |= state
                    .catalog
                    .set_unavailable("Installed apps are unavailable in this run");
            }
            None => {}
        }
    }
    if !state.recent.requested {
        match &state.recent_tx {
            Some(tx) => match tx.try_send(RecentCommand::Refresh) {
                Ok(()) => state.recent.requested = true,
                Err(TrySendError::Full(_)) => {}
                Err(TrySendError::Disconnected(_)) => {
                    state.recent.requested = true;
                    changed |= state
                        .recent
                        .set_unavailable("The recent-files worker has stopped");
                }
            },
            None if state.is_primary && state.recent.is_empty() && state.recent.error.is_none() => {
                state.recent.requested = true;
                changed |= state
                    .recent
                    .set_unavailable("Recent files are unavailable in this run");
            }
            None => {}
        }
    }
    let wait_seconds = if second == 0 {
        60
    } else {
        60 - u64::from(second)
    };
    tx.wake_after(std::time::Duration::from_secs(wait_seconds));
    if state.flyout.is_open() {
        // A flyout keeps the bar up even after the pointer left or a preview
        // handed over its deferred peek; remember the pending peek so the poll
        // after the flyout closes slides the bar back if the pointer is gone.
        if state.preview_deferred_peek && state.auto_hide && state.visibility == State::Shown {
            state.flyout_deferred_peek = true;
        }
        state.preview_deferred_peek = false;
    } else if state.flyout_deferred_peek {
        if state.auto_hide && state.visibility == State::Shown {
            if state.preview_state.is_visible() {
                state.preview_deferred_peek = true;
            } else {
                state.visibility = State::Peek;
                state.hovered = None;
                state.pointer_x = None;
                changed = true;
            }
        }
        state.flyout_deferred_peek = false;
    }
    changed |= preview::poll_preview(state, t, tx);
    changed
}
