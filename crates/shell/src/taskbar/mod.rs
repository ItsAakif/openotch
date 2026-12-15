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

use std::sync::mpsc::{Sender, SyncSender};

use openotch_platform::clock;
use openotch_platform::power::{PowerAction, PowerResult};
use openotch_platform::taskbar::AppsCommand;
use openotch_ui::rune::{Color, TextEdit, Tx, is_headless};
use openotch_ui::theme::{Theme, ThemeTokens};
use openotch_ui::tokens;

pub use crate::config::{BarMode, DockSize, TaskbarLayout};

mod control_centre;
mod fixture_icons;
pub mod flyout;
#[cfg(test)]
mod flyout_tests;
pub mod geometry;
#[cfg(test)]
mod geometry_tests;
pub mod islands;
#[cfg(test)]
mod islands_tests;
pub mod model;
mod panels;
pub mod scenes;
mod search;
mod start;
mod state;
#[cfg(test)]
mod tests;
pub mod time;
#[cfg(test)]
mod time_tests;
mod view;

pub use flyout::{FlyoutEvent, FlyoutKind, FlyoutState};
pub use model::{
    BarApps, BarTray, DEFAULT_USER_NAME, DockDrag, MenuState, filter_snapshot, user_name_from,
};
pub use scenes::{app_spec, island_app_spec};
pub use state::{Event, State, reserves_space, step};
pub use time::relative_time;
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
    /// The real Windows Quick Settings surface (Win+A): Wi-Fi, volume, battery.
    QuickSettings,
    /// The real Windows notification centre (Win+N): the clock and the bell.
    NotificationCenter,
    /// Reveal the hidden notification icons (Win+B): the tray chevron.
    HiddenIcons,
    /// Minimize every window and show the desktop (Win+D): the trailing sliver.
    ShowDesktop,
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
    /// Whether the bar slides away on leave and returns on a bottom-edge hover.
    pub auto_hide: bool,
    /// Whether the search affordance is a field instead of a single icon.
    pub search_bar: bool,
    /// The text a search-field press submits to the native shell.
    pub search_text: String,
    /// The editable model behind the island search field and the Start panel.
    pub search_edit: TextEdit,
    /// Which page the Start panel shows.
    pub start_page: StartPage,
    /// The keyboard cursor in Start or Search, as a snapshot app index.
    pub start_focus: Option<usize>,
    /// Whether motion is instant.
    pub reduce_motion: bool,
    /// The persisted acrylic opt-in; the view only uses it when DWM supports it.
    pub acrylic: bool,
    /// The app roster and uploaded icons.
    pub apps: BarApps,
    /// The read-only tray snapshots and their workers.
    pub tray: BarTray,
    /// Forwards refresh and activation commands to the app worker.
    pub apps_tx: Option<SyncSender<AppsCommand>>,
    /// Forwards Start/Search/Task View and the context-menu actions to the
    /// native shell worker.
    pub shell_tx: Option<Sender<ShellAction>>,
    /// The open right-click menu's press point, if any.
    pub menu: Option<MenuState>,
    /// The one open flyout above the bar, or none.
    pub flyout: FlyoutState,
    /// The 12-hour clock label.
    pub clock_label: String,
    /// The same time with an AM/PM suffix for the iOS tray.
    pub clock_ampm: String,
    /// The local date under the clock.
    pub date_label: String,
    /// Packed `hour << 8 | minute`; `u16::MAX` forces the first poll to read.
    pub clock_hhmm: u16,
    /// The hovered app index, used for the non-dock magnify scale.
    pub hovered: Option<usize>,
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
            auto_hide: false,
            search_bar: false,
            search_text: String::new(),
            search_edit: TextEdit::default(),
            start_page: StartPage::Home,
            start_focus: None,
            reduce_motion: false,
            acrylic: false,
            apps: BarApps::default(),
            tray: BarTray::default(),
            apps_tx: None,
            shell_tx: None,
            menu: None,
            flyout: FlyoutState::None,
            clock_label: String::from("9:41"),
            clock_ampm: String::from("9:41 AM"),
            date_label: String::from("Sunday, December 6"),
            clock_hhmm: u16::MAX,
            hovered: None,
            pointer_x: None,
            dock_bounce: None,
            drag: None,
            notice: None,
            edge_inset: 0.0,
            bar_width: tokens::BAR_WIDTH,
            bar_height: tokens::BAR_ISLAND_WINDOW_HEIGHT,
            display: String::new(),
            user_name: String::from(DEFAULT_USER_NAME),
            settings_available: false,
            is_primary: true,
        }
    }
}

impl BarState {
    /// The theme tokens for the bar's live accent.
    #[must_use]
    pub fn tokens(&self) -> ThemeTokens {
        ThemeTokens::for_accent(self.theme, self.accent, false)
    }

    /// Whether the bar's interactive surface is on screen.
    ///
    /// A `Peek` bar has slid below the bottom edge, so it keeps no clock wake
    /// and no worker traffic until the edge trigger brings it back.
    #[must_use]
    pub fn visible(&self) -> bool {
        self.visibility == State::Shown
    }

    /// Replace the search text and its editable model together, so a scene or
    /// a test sees the same query the field shows.
    pub fn set_search_text(&mut self, text: impl Into<String>) {
        let text = text.into();
        self.search_text = text.clone();
        self.search_edit = TextEdit::new(text);
        self.start_focus = None;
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
}

/// Read the local clock once a minute and ask for the app roster once.
///
/// A hidden bar returns before reading anything and arms no wake, so idle means
/// zero frames and zero worker traffic. A visible bar wakes on the next whole
/// minute, never on a fixed polling grid, and asks the app worker once per
/// showing.
pub fn poll(state: &mut BarState, _t: f64, tx: &mut Tx) -> bool {
    if is_headless() {
        return false;
    }
    if !state.visible() {
        // A hidden bar arms no wake and forgets the last showing, so the next
        // show asks the workers exactly once more.
        state.apps.requested = false;
        state.tray.requested = false;
        state.hovered = None;
        state.pointer_x = None;
        state.dock_bounce = None;
        state.drag = None;
        state.start_focus = None;
        state.menu = None;
        state.flyout.close();
        return false;
    }
    let (hour, minute, second) = clock::now_hms();
    let mut changed = state.set_clock(hour, minute);
    if changed {
        state.date_label = clock::today_label();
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
    let wait_seconds = if second == 0 {
        60
    } else {
        60 - u64::from(second)
    };
    tx.wake_after(std::time::Duration::from_secs(wait_seconds));
    changed
}
