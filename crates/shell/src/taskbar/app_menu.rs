//! Pure app right-click menu state: capabilities and jump-list rows.
//!
//! The panel view reads these helpers; nothing here performs I/O. The menu
//! itself stays anchored by `BarState::menu`, while this module owns the
//! bounded jump-list cache, the enable/disable reasons for every standard row
//! and the deterministic fixture jump list used by scenes and tests.

use openotch_platform::taskbar::{
    AppEntry, AppId, AppJumpItem, AppJumpList, AppJumpSection, AppJumpTarget, AppMenuActionKind,
    CatalogLauncher,
};

use std::sync::mpsc::TrySendError;

use openotch_platform::taskbar::{AppMenuCommand, AppMenuEvent, AppsCommand};

use super::BarState;
use super::model::MenuState;
use super::preview;

/// Most open-window rows listed in the Windows jump section.
pub const MAX_WINDOW_ROWS: usize = 3;
/// Most jump rows kept from any one worker or fixture section.
pub const MAX_JUMP_ROWS_PER_SECTION: usize = 3;
/// Most jump rows kept in total across the Windows and app-specific sections.
pub const MAX_JUMP_ROWS: usize = 8;
/// Most titled jump sections resolved after the Windows section.
pub const MAX_RESOLVED_SECTIONS: usize = 4;
/// Longest jump row title kept before truncation, in characters.
pub const MAX_ROW_TITLE_CHARS: usize = 48;

/// Per-surface cache for the open app menu's jump list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppMenuUi {
    /// The app the cached jump list belongs to.
    pub jump_app: Option<AppId>,
    /// Bounded jump-list sections returned by the worker or a scene fixture.
    pub jump: AppJumpList,
    /// Whether the worker was already asked for this app's list.
    pub requested: bool,
}

impl AppMenuUi {
    /// Point the cache at `app`, keeping the same app's list and dropping a
    /// previous app's list so stale rows can never leak into the new menu.
    pub fn open_for(&mut self, app: &AppId) {
        if self.jump_app.as_ref() == Some(app) {
            return;
        }
        self.jump_app = Some(app.clone());
        self.jump = AppJumpList::default();
        self.requested = false;
    }

    /// Drop the cache when the menu closes or the bar hides.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Jump sections that belong to `app`; empty when the cache is another app's.
    #[must_use]
    pub fn sections_for(&self, app: &AppId) -> &[AppJumpSection] {
        if self.jump_app.as_ref() == Some(app) {
            self.jump.sections.as_slice()
        } else {
            &[]
        }
    }
}

/// Whether one standard app-menu row can act on its target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppMenuAvailability {
    /// The row acts when pressed.
    Enabled,
    /// The row is greyed and names why it cannot act.
    Disabled(&'static str),
}

impl AppMenuAvailability {
    /// Whether the row may be pressed.
    #[must_use]
    pub const fn is_enabled(self) -> bool {
        matches!(self, Self::Enabled)
    }

    /// Why the row is disabled, or `None` when it is enabled.
    #[must_use]
    pub const fn reason(self) -> Option<&'static str> {
        match self {
            Self::Enabled => None,
            Self::Disabled(reason) => Some(reason),
        }
    }
}

/// Enablement for the six standard rows that depend on the target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppMenuCapabilities {
    /// Run as administrator: desktop executable-like launchers only.
    pub run_as_admin: AppMenuAvailability,
    /// Open file location: desktop exe or shortcut launchers only.
    pub open_file_location: AppMenuAvailability,
    /// Properties: desktop exe or shortcut launchers only.
    pub properties: AppMenuAvailability,
    /// Fit to screen: requires an open window.
    pub fit_to_screen: AppMenuAvailability,
    /// Close window: requires an open window.
    pub close_window: AppMenuAvailability,
    /// End task: requires an open window whose process can be guarded.
    pub end_task: AppMenuAvailability,
}

/// Resolve which standard rows may act from the app's launcher and window list.
#[must_use]
pub fn capabilities(launcher: Option<&CatalogLauncher>, has_window: bool) -> AppMenuCapabilities {
    let desktop = matches!(
        launcher,
        Some(CatalogLauncher::Exe(_) | CatalogLauncher::Shortcut(_))
    );
    let packaged = matches!(launcher, Some(CatalogLauncher::Aumid(_)));
    let executable_like = match launcher {
        Some(CatalogLauncher::Exe(path) | CatalogLauncher::Shortcut(path)) => path
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase)
            .is_some_and(|ext| {
                matches!(ext.as_str(), "exe" | "msi" | "lnk" | "bat" | "cmd" | "com")
            }),
        _ => false,
    };
    let run_as_admin = if executable_like {
        AppMenuAvailability::Enabled
    } else if desktop {
        AppMenuAvailability::Disabled("Only available for executable-like apps")
    } else if packaged {
        AppMenuAvailability::Disabled("Only available for desktop apps")
    } else {
        AppMenuAvailability::Disabled("This app's file location is unknown")
    };
    let file_row = |packaged_reason: &'static str| {
        if desktop {
            AppMenuAvailability::Enabled
        } else if packaged {
            AppMenuAvailability::Disabled(packaged_reason)
        } else {
            AppMenuAvailability::Disabled("This app's file location is unknown")
        }
    };
    let window_row = |reason: &'static str| {
        if has_window {
            AppMenuAvailability::Enabled
        } else {
            AppMenuAvailability::Disabled(reason)
        }
    };
    AppMenuCapabilities {
        run_as_admin,
        open_file_location: file_row("This app has no file location available"),
        properties: file_row("Only available for desktop apps"),
        fit_to_screen: window_row("This app has no open window"),
        close_window: window_row("This app has no open window"),
        end_task: window_row("This app has no running window"),
    }
}

/// What activating one jump row does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuJumpAction {
    /// Activate one open window of the app by its handle.
    Window(i64),
    /// Open one jump-list target through the app-menu worker.
    Launch(AppJumpTarget),
}

/// One resolved jump-list row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedJumpItem {
    /// Visible row title.
    pub title: String,
    /// What activating the row does.
    pub action: MenuJumpAction,
}

/// One resolved, non-empty jump-list section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedJumpSection {
    /// Section header copy.
    pub title: String,
    /// Rows in display order.
    pub items: Vec<ResolvedJumpItem>,
}

/// Bound and clean one row title, removing control characters.
fn row_title(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.chars().count() <= MAX_ROW_TITLE_CHARS {
        return trimmed.to_owned();
    }
    let mut bounded: String = trimmed.chars().take(MAX_ROW_TITLE_CHARS - 1).collect();
    bounded.push('\u{2026}');
    bounded
}

/// Open-window rows for the app, disambiguating duplicate titles.
fn window_section(app: &AppEntry) -> Option<ResolvedJumpSection> {
    if app.windows.is_empty() {
        return None;
    }
    let mut seen: Vec<String> = Vec::new();
    let mut items = Vec::new();
    for window in app.windows.iter().take(MAX_WINDOW_ROWS) {
        let base = if window.title.trim().is_empty() {
            String::from("Untitled window")
        } else {
            row_title(&window.title)
        };
        let label = if window.minimized {
            format!("{base} (minimized)")
        } else {
            base
        };
        let key = label.to_ascii_lowercase();
        let repeat = seen.iter().filter(|existing| **existing == key).count() + 1;
        seen.push(key);
        let title = if repeat > 1 {
            row_title(&format!("{label} ({repeat})"))
        } else {
            label
        };
        items.push(ResolvedJumpItem {
            title,
            action: MenuJumpAction::Window(window.hwnd),
        });
    }
    (!items.is_empty()).then(|| ResolvedJumpSection {
        title: String::from("Windows"),
        items,
    })
}

/// Resolve the bounded jump sections for one app: its open windows first,
/// then the platform or fixture sections when they belong to this app.
#[must_use]
pub fn resolve_jump_sections(state: &super::BarState, app: &AppEntry) -> Vec<ResolvedJumpSection> {
    let mut sections = Vec::new();
    let mut total = 0usize;
    if let Some(windows) = window_section(app) {
        total += windows.items.len();
        sections.push(windows);
    }
    for section in state.app_menu.sections_for(&app.id) {
        if sections.len() > MAX_RESOLVED_SECTIONS || total >= MAX_JUMP_ROWS {
            break;
        }
        let title = row_title(&section.title);
        if title.is_empty() {
            continue;
        }
        let mut items = Vec::new();
        for item in section.items.iter().take(MAX_JUMP_ROWS_PER_SECTION) {
            if total >= MAX_JUMP_ROWS {
                break;
            }
            let title = row_title(&item.title);
            if title.is_empty() {
                continue;
            }
            items.push(ResolvedJumpItem {
                title,
                action: MenuJumpAction::Launch(item.target.clone()),
            });
            total += 1;
        }
        if !items.is_empty() {
            sections.push(ResolvedJumpSection { title, items });
        }
    }
    sections
}

/// Build one fixture jump item under the deterministic Openotch fixture tree.
fn fixture_item(title: &str, relative: &str) -> AppJumpItem {
    AppJumpItem {
        title: title.to_owned(),
        target: AppJumpTarget::Path(std::path::PathBuf::from(format!(
            "C:\\Openotch\\{relative}"
        ))),
    }
}

/// The deterministic fixture jump list shared by app-menu scenes and tests.
///
/// This is fixture data only: live surfaces receive sections from the worker
/// for packaged apps and show their open windows for every running app.
#[must_use]
pub fn fixture_jump_list() -> AppJumpList {
    AppJumpList {
        sections: vec![
            AppJumpSection {
                title: String::from("Projects"),
                items: vec![
                    fixture_item("Q4 planning board", "Projects\\Q4 planning board.md"),
                    fixture_item("Launch checklist", "Projects\\Launch checklist.md"),
                ],
            },
            AppJumpSection {
                title: String::from("Recent sessions"),
                items: vec![fixture_item(
                    "Notebook - Design review",
                    "Notebooks\\Design review.nb",
                )],
            },
            AppJumpSection {
                title: String::from("Tasks"),
                items: vec![fixture_item(
                    "Review pull request",
                    "Tasks\\Review pull request.md",
                )],
            },
        ],
        unavailable: None,
    }
}

/// The long fixture list that overflows the bounded menu and exercises scroll.
#[must_use]
pub fn fixture_long_jump_list() -> AppJumpList {
    AppJumpList {
        sections: vec![
            AppJumpSection {
                title: String::from("Projects"),
                items: vec![
                    fixture_item("Q4 planning board", "Projects\\Q4 planning board.md"),
                    fixture_item("Launch checklist", "Projects\\Launch checklist.md"),
                    fixture_item("Roadmap review", "Projects\\Roadmap review.md"),
                ],
            },
            AppJumpSection {
                title: String::from("Recent sessions"),
                items: vec![
                    fixture_item("Notebook - Design review", "Notebooks\\Design review.nb"),
                    fixture_item("Notebook - Launch notes", "Notebooks\\Launch notes.nb"),
                    fixture_item("Notebook - Roadmap", "Notebooks\\Roadmap.nb"),
                ],
            },
            AppJumpSection {
                title: String::from("Tasks"),
                items: vec![
                    fixture_item("Review pull request", "Tasks\\Review pull request.md"),
                    fixture_item("Triage bug reports", "Tasks\\Triage bug reports.md"),
                    fixture_item("Update release notes", "Tasks\\Update release notes.md"),
                ],
            },
            AppJumpSection {
                title: String::from("Folders"),
                items: vec![
                    fixture_item("Design assets", "Folders\\Design assets"),
                    fixture_item("Meeting notes", "Folders\\Meeting notes"),
                ],
            },
        ],
        unavailable: None,
    }
}

/// The compact fixture list for Haze and Nothing, whose 36 pt rows fit two
/// one-item sections beside the open-window rows.
#[must_use]
pub fn fixture_compact_jump_list() -> AppJumpList {
    AppJumpList {
        sections: vec![
            AppJumpSection {
                title: String::from("Projects"),
                items: vec![fixture_item(
                    "Q4 planning board",
                    "Projects\\Q4 planning board.md",
                )],
            },
            AppJumpSection {
                title: String::from("Tasks"),
                items: vec![fixture_item(
                    "Review pull request",
                    "Tasks\\Review pull request.md",
                )],
            },
        ],
        unavailable: None,
    }
}

/// The single-section fixture for Material's 48 pt rows, keeping every
/// standard row inside the 744 pt overlay beside one window and one section.
#[must_use]
pub fn fixture_single_jump_list() -> AppJumpList {
    AppJumpList {
        sections: vec![AppJumpSection {
            title: String::from("Projects"),
            items: vec![fixture_item(
                "Q4 planning board",
                "Projects\\Q4 planning board.md",
            )],
        }],
        unavailable: None,
    }
}

/// The honest bar notice for one refused app-menu action.
#[must_use]
pub fn failure_notice(kind: AppMenuActionKind, reason: &str) -> String {
    let action = match kind {
        AppMenuActionKind::RunAsAdmin => "run as administrator",
        AppMenuActionKind::OpenFileLocation => "open the file location",
        AppMenuActionKind::Properties => "open properties",
        AppMenuActionKind::FitToScreen => "fit the window to the screen",
        AppMenuActionKind::CloseWindow => "close the window",
        AppMenuActionKind::EndTask => "end the task",
        AppMenuActionKind::Launch => "open the item",
    };
    format!("Could not {action}: {reason}")
}

impl BarState {
    /// The catalog launcher for one app id, when the installed catalog knows it.
    #[must_use]
    pub fn app_launcher(&self, id: &AppId) -> Option<CatalogLauncher> {
        self.catalog
            .entry_by_id(id)
            .map(|entry| entry.launcher.clone())
    }

    /// Whether one app is currently pinned to Start.
    #[must_use]
    pub fn is_start_pinned(&self, id: &AppId) -> bool {
        self.start_pins.iter().any(|pinned| pinned == id)
    }

    /// Toggle one app's Start pin, mirror search state and persist the list.
    ///
    /// Returns the new pinned state. A missing or stopped relay records the
    /// honest notice on the bar; a live relay settles silently.
    pub fn toggle_start_pin(&mut self, id: &AppId) -> bool {
        let pinned = !self.is_start_pinned(id);
        if let Some(notice) = self.set_start_pin(id, pinned) {
            self.notice = Some(String::from(notice));
        }
        pinned
    }

    /// Apply one Start pin state, mirror search state and persist the list.
    ///
    /// Returns the save failure notice when the relay is missing or stopped.
    pub(super) fn set_start_pin(&mut self, app_id: &AppId, pinned: bool) -> Option<&'static str> {
        if pinned {
            if !self.start_pins.iter().any(|id| id == app_id) {
                self.start_pins.push(app_id.clone());
            }
        } else {
            self.start_pins.retain(|id| id != app_id);
        }
        self.search.set_start_pinned_app(app_id, pinned);
        match &self.start_pins_tx {
            Some(tx) if tx.send(self.start_pin_ids()).is_ok() => None,
            Some(_) => Some("Start pins could not be saved"),
            None => Some("Start pins cannot be saved in this run"),
        }
    }

    /// Open the Windows 11-style app menu at a bar-window point.
    ///
    /// Closes other transients, clears hover and the pointer, closes any hover
    /// preview immediately and asks the worker for the app's bounded jump list
    /// at most once. Returns whether the jump-list query was queued; a missing
    /// or full channel simply leaves the jump sections empty.
    pub fn open_app_menu(&mut self, app: AppId, x: f32, y: f32) -> bool {
        self.menu = Some(MenuState {
            x,
            y,
            app: Some(app.clone()),
        });
        self.hovered = None;
        self.pointer_x = None;
        self.drag = None;
        self.flyout.close();
        self.tray_overflow.clear_transient();
        self.close_power_menu();
        self.close_account_menu();
        let _ = preview::clear_preview(self);
        self.app_menu.open_for(&app);
        self.arm_focus();
        self.request_app_menu_jump(&app)
    }

    /// Queue one jump-list read for the open menu, at most once per app.
    fn request_app_menu_jump(&mut self, app: &AppId) -> bool {
        if self.app_menu.requested || self.app_menu.jump_app.as_ref() != Some(app) {
            return false;
        }
        let Some(tx) = self.app_menu_tx.clone() else {
            return false;
        };
        let launcher = self.app_launcher(app);
        match tx.try_send(AppMenuCommand::QueryJumpList {
            app: app.clone(),
            launcher,
        }) {
            Ok(()) => {
                self.app_menu.requested = true;
                true
            }
            // Retrying on the next open is harmless; the menu is still usable
            // with its open-window rows and standard actions.
            Err(_) => false,
        }
    }

    /// Apply one app-menu worker event to this surface.
    ///
    /// A jump list is accepted only while its app's menu is open; a stale
    /// answer for a closed or switched menu changes nothing. A successful
    /// End task or Close window clears the per-showing app guard so the next
    /// poll asks the app worker for a fresh roster. A failed action records an
    /// honest notice naming the action and reason. Returns whether visible
    /// state changed.
    pub fn apply_app_menu_event(&mut self, event: AppMenuEvent) -> bool {
        match event {
            AppMenuEvent::JumpList { app, list } => {
                if self.app_menu.jump_app.as_ref() != Some(&app) {
                    return false;
                }
                let open = self
                    .menu
                    .as_ref()
                    .and_then(|menu| menu.app.as_ref())
                    .is_some_and(|open| open == &app);
                if !open {
                    // The menu closed before the answer arrived: drop the stale
                    // list (no visible change) and clear the request guard so
                    // reopening the same app asks the worker again.
                    self.app_menu.requested = false;
                    return false;
                }
                let next = AppJumpList {
                    sections: openotch_platform::taskbar::normalize_jump_sections(list.sections),
                    unavailable: list.unavailable,
                };
                if self.app_menu.jump == next {
                    return false;
                }
                self.app_menu.jump = next;
                true
            }
            AppMenuEvent::Finished {
                app: _app,
                action,
                result,
            } => match result {
                Ok(()) => match action {
                    AppMenuActionKind::EndTask | AppMenuActionKind::CloseWindow => {
                        // The roster changed on the worker: clearing the
                        // per-showing guard makes the next poll send one
                        // AppsCommand::Refresh so the killed or closed app
                        // disappears without waiting for a new showing.
                        let pending = self.apps.requested;
                        self.apps.requested = false;
                        pending
                    }
                    _ => false,
                },
                Err(reason) => {
                    let notice = failure_notice(action, &reason);
                    if self.notice.as_deref() == Some(notice.as_str()) {
                        return false;
                    }
                    self.notice = Some(notice);
                    true
                }
            },
        }
    }

    /// Execute one app-menu action through the app-menu worker.
    ///
    /// Closes the menu first and forwards every open window of the app in
    /// foreground-first order (empty when none is open). Returns whether the
    /// command was queued; a missing, full or stopped worker records an honest
    /// notice. The worker performs its own guards and reports a refusal through
    /// [`BarState::apply_app_menu_event`].
    pub fn perform_app_menu_action(
        &mut self,
        app: &AppId,
        action: openotch_platform::taskbar::AppMenuAction,
    ) -> bool {
        self.menu = None;
        let Some(tx) = self.app_menu_tx.clone() else {
            self.notice = Some(String::from("App actions are unavailable in this run"));
            return false;
        };
        let Some(entry) = self
            .apps
            .snapshot
            .apps
            .iter()
            .find(|entry| &entry.id == app)
        else {
            self.notice = Some(String::from("That app is no longer in the app list"));
            return false;
        };
        // Forward every roster window in foreground-first order: the worker
        // skips handles that closed since enumeration and uses the rest.
        let hwnds: Vec<i64> = entry.windows.iter().map(|window| window.hwnd).collect();
        let launcher = self.app_launcher(app);
        let command = AppMenuCommand::Perform {
            app: app.clone(),
            launcher,
            hwnds,
            action,
        };
        match tx.try_send(command) {
            Ok(()) => true,
            Err(TrySendError::Full(_)) => {
                self.notice = Some(String::from("The app action worker is busy"));
                false
            }
            Err(TrySendError::Disconnected(_)) => {
                self.notice = Some(String::from("The app action worker has stopped"));
                false
            }
        }
    }

    /// Activate one open-window row from the app menu by its exact handle.
    ///
    /// Closes the menu and forwards the activation to the app worker through
    /// the same path a primary app press uses.
    pub fn activate_menu_window(&mut self, app: &AppId, hwnd: i64) -> bool {
        self.menu = None;
        let _ = preview::click_app(self);
        if hwnd == 0 {
            self.notice = Some(String::from("This app has no window to activate"));
            return false;
        }
        self.apps.set_foreground(app);
        match &self.apps_tx {
            Some(tx) => match tx.send(AppsCommand::Activate {
                app: app.clone(),
                hwnd,
            }) {
                Ok(()) => true,
                Err(_) => {
                    self.notice = Some(String::from("The app worker has stopped"));
                    false
                }
            },
            None => {
                self.notice = Some(String::from("App activation is unavailable in this run"));
                false
            }
        }
    }
}
