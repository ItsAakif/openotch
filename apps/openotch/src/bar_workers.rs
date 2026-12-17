//! The native shell action worker for the floating bar.
//!
//! One worker thread drains Start, Search, context-menu and footer actions.
//! The settings window is never created here: the worker only sets a
//! thread-safe request and wakes the overlays so the UI poll opens the host
//! opener on the UI thread. Account settings and the personal folder use the
//! platform Shell helpers, which run on this worker thread and never on the UI
//! thread. Tests drive the same loop through a fake backend that records each
//! action without touching the OS.

use std::process::Command;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};

use openotch_platform::taskbar;
use openotch_shell::taskbar as bar;

use crate::bar_set::{SurfaceEntry, lock, request_settings_poll};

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
    /// Open Windows Quick Settings.
    fn open_quick_settings(&mut self) -> Result<(), String>;
    /// Open the Windows notification centre.
    fn open_notification_center(&mut self) -> Result<(), String>;
    /// Reveal hidden notification icons.
    fn show_hidden_icons(&mut self) -> Result<(), String>;
    /// Show the desktop.
    fn show_desktop(&mut self) -> Result<(), String>;
    /// Open Windows Settings' account page.
    fn open_account_settings(&mut self) -> Result<(), String>;
    /// Open the user's profile folder in Explorer.
    fn open_personal_folder(&mut self) -> Result<(), String>;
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

    fn open_quick_settings(&mut self) -> Result<(), String> {
        taskbar::open_quick_settings().map_err(|error| error.to_string())
    }

    fn open_notification_center(&mut self) -> Result<(), String> {
        taskbar::open_notification_center().map_err(|error| error.to_string())
    }

    fn show_hidden_icons(&mut self) -> Result<(), String> {
        taskbar::show_hidden_icons().map_err(|error| error.to_string())
    }

    fn show_desktop(&mut self) -> Result<(), String> {
        taskbar::show_desktop().map_err(|error| error.to_string())
    }

    fn open_account_settings(&mut self) -> Result<(), String> {
        taskbar::open_account_settings().map_err(|error| error.to_string())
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

/// Run one action through a backend and log a failure at the worker boundary.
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
        bar::ShellAction::QuickSettings => backend.open_quick_settings(),
        bar::ShellAction::NotificationCenter => backend.open_notification_center(),
        bar::ShellAction::HiddenIcons => backend.show_hidden_icons(),
        bar::ShellAction::ShowDesktop => backend.show_desktop(),
        bar::ShellAction::AccountSettings => backend.open_account_settings(),
        bar::ShellAction::PersonalFolder => backend.open_personal_folder(),
    };
    if let Err(error) = result {
        eprintln!("openotch: could not open the native shell surface: {error}");
    }
}

/// Run Start, Search, account and context-menu actions on one worker.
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

    #[derive(Debug, PartialEq, Eq)]
    enum Recorded {
        SettingsWindow,
        Start,
        Search,
        SearchText(String),
        TaskManager,
        TaskbarSettings,
        QuickSettings,
        NotificationCenter,
        HiddenIcons,
        ShowDesktop,
        AccountSettings,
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

        fn open_quick_settings(&mut self) -> Result<(), String> {
            self.record(Recorded::QuickSettings)
        }

        fn open_notification_center(&mut self) -> Result<(), String> {
            self.record(Recorded::NotificationCenter)
        }

        fn show_hidden_icons(&mut self) -> Result<(), String> {
            self.record(Recorded::HiddenIcons)
        }

        fn show_desktop(&mut self) -> Result<(), String> {
            self.record(Recorded::ShowDesktop)
        }

        fn open_account_settings(&mut self) -> Result<(), String> {
            self.record(Recorded::AccountSettings)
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
    fn fake_shell_channel_routes_account_settings_and_personal_folder() {
        let (seen_tx, seen_rx) = mpsc::channel();
        let surfaces = Arc::new(Mutex::new(Vec::new()));
        let mut backend = FakeShellBackend {
            recorded: seen_tx,
            fail: None,
        };
        dispatch(bar::ShellAction::AccountSettings, &surfaces, &mut backend);
        dispatch(bar::ShellAction::PersonalFolder, &surfaces, &mut backend);
        assert_eq!(seen_rx.try_recv(), Ok(Recorded::AccountSettings));
        assert_eq!(seen_rx.try_recv(), Ok(Recorded::PersonalFolder));
        assert!(seen_rx.try_recv().is_err());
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
}
