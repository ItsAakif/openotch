//! Platform app-menu worker tests using a fake backend.

use super::end_task::{WindowCandidate, process_owned_by, select_end_task_targets};
use super::*;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Recorded {
    Jump(Option<CatalogLauncher>),
    Launch(AppJumpTarget),
    RunAsAdmin(PathBuf),
    Reveal(PathBuf),
    Resolve(PathBuf),
    Properties(PathBuf),
    Fit(Vec<i64>),
    Close(Vec<i64>),
    EndTask(Vec<i64>),
}

struct FakeBackend {
    recorded: Vec<Recorded>,
    sections: Vec<AppJumpSection>,
    jump_error: Option<String>,
    target: Option<PathBuf>,
    missing: bool,
    fail: Option<String>,
}

impl FakeBackend {
    fn new() -> Self {
        Self {
            recorded: Vec::new(),
            sections: Vec::new(),
            jump_error: None,
            target: None,
            missing: false,
            fail: None,
        }
    }
}

impl AppMenuBackend for FakeBackend {
    fn jump_list(
        &mut self,
        launcher: Option<&CatalogLauncher>,
    ) -> Result<Vec<AppJumpSection>, String> {
        self.recorded.push(Recorded::Jump(launcher.cloned()));
        match &self.jump_error {
            Some(reason) => Err(reason.clone()),
            None => Ok(self.sections.clone()),
        }
    }

    fn launch(&mut self, target: &AppJumpTarget) -> Result<(), String> {
        self.recorded.push(Recorded::Launch(target.clone()));
        self.result()
    }

    fn run_as_admin(&mut self, program: &Path) -> Result<(), String> {
        self.recorded
            .push(Recorded::RunAsAdmin(program.to_path_buf()));
        self.result()
    }

    fn reveal(&mut self, path: &Path) -> Result<(), String> {
        self.recorded.push(Recorded::Reveal(path.to_path_buf()));
        self.result()
    }

    fn resolve_shortcut_target(&mut self, shortcut: &Path) -> Option<PathBuf> {
        self.recorded
            .push(Recorded::Resolve(shortcut.to_path_buf()));
        self.target.clone()
    }

    fn path_exists(&mut self, _path: &Path) -> bool {
        !self.missing
    }

    fn properties(&mut self, path: &Path) -> Result<(), String> {
        self.recorded.push(Recorded::Properties(path.to_path_buf()));
        self.result()
    }

    fn fit_to_screen(&mut self, hwnds: &[i64]) -> Result<(), String> {
        self.recorded.push(Recorded::Fit(hwnds.to_vec()));
        self.result()
    }

    fn close_window(&mut self, hwnds: &[i64]) -> Result<(), String> {
        self.recorded.push(Recorded::Close(hwnds.to_vec()));
        self.result()
    }

    fn end_task(&mut self, _app: &AppId, hwnds: &[i64]) -> Result<(), String> {
        self.recorded.push(Recorded::EndTask(hwnds.to_vec()));
        self.result()
    }
}

impl FakeBackend {
    fn result(&self) -> Result<(), String> {
        match &self.fail {
            Some(reason) => Err(reason.clone()),
            None => Ok(()),
        }
    }
}

fn exe() -> CatalogLauncher {
    CatalogLauncher::Exe(PathBuf::from(r"C:\Apps\Sample.exe"))
}

fn shortcut() -> CatalogLauncher {
    CatalogLauncher::Shortcut(PathBuf::from(r"C:\Apps\Sample.lnk"))
}

fn aumid() -> CatalogLauncher {
    CatalogLauncher::Aumid(String::from("Contoso.Sample_123!App"))
}

fn app() -> AppId {
    AppId::new("fixture")
}

/// Run one action through the production guard path with a fixture app id.
fn run(
    backend: &mut FakeBackend,
    launcher: Option<&CatalogLauncher>,
    hwnds: &[i64],
    action: &AppMenuAction,
) -> Result<(), String> {
    execute_action(backend, &app(), launcher, hwnds, action)
}

#[test]
fn run_as_admin_requires_a_desktop_executable_that_exists() {
    let mut backend = FakeBackend::new();
    let error = run(
        &mut backend,
        Some(&aumid()),
        &[],
        &AppMenuAction::RunAsAdmin,
    )
    .expect_err("packaged app");
    assert!(error.contains("desktop apps"), "{error}");
    let error =
        run(&mut backend, None, &[], &AppMenuAction::RunAsAdmin).expect_err("unknown launcher");
    assert!(error.contains("unknown"), "{error}");
    let document = CatalogLauncher::Exe(PathBuf::from(r"C:\Apps\notes.txt"));
    let error = run(
        &mut backend,
        Some(&document),
        &[],
        &AppMenuAction::RunAsAdmin,
    )
    .expect_err("non executable");
    assert!(error.contains("executable-like"), "{error}");
    backend.missing = true;
    let error =
        run(&mut backend, Some(&exe()), &[], &AppMenuAction::RunAsAdmin).expect_err("missing file");
    assert!(error.contains("does not exist"), "{error}");
    assert!(backend.recorded.is_empty());

    backend.missing = false;
    run(&mut backend, Some(&exe()), &[], &AppMenuAction::RunAsAdmin).expect("elevation records");
    run(
        &mut backend,
        Some(&shortcut()),
        &[],
        &AppMenuAction::RunAsAdmin,
    )
    .expect("shortcut elevation records");
    assert_eq!(
        backend.recorded,
        vec![
            Recorded::RunAsAdmin(PathBuf::from(r"C:\Apps\Sample.exe")),
            Recorded::RunAsAdmin(PathBuf::from(r"C:\Apps\Sample.lnk")),
        ]
    );
}

#[test]
fn open_file_location_reveals_exe_or_resolved_shortcut() {
    let mut backend = FakeBackend::new();
    run(
        &mut backend,
        Some(&exe()),
        &[],
        &AppMenuAction::OpenFileLocation,
    )
    .expect("exe reveal");
    backend.target = Some(PathBuf::from(r"C:\Apps\Real\Program.exe"));
    run(
        &mut backend,
        Some(&shortcut()),
        &[],
        &AppMenuAction::OpenFileLocation,
    )
    .expect("shortcut target reveal");
    backend.target = None;
    let error = run(
        &mut backend,
        Some(&shortcut()),
        &[],
        &AppMenuAction::OpenFileLocation,
    )
    .expect_err("unresolved shortcut");
    assert!(error.contains("could not be resolved"), "{error}");
    let error = run(
        &mut backend,
        Some(&aumid()),
        &[],
        &AppMenuAction::OpenFileLocation,
    )
    .expect_err("packaged app");
    assert!(error.contains("no file location"), "{error}");
    assert_eq!(
        backend.recorded,
        vec![
            Recorded::Reveal(PathBuf::from(r"C:\Apps\Sample.exe")),
            Recorded::Resolve(PathBuf::from(r"C:\Apps\Sample.lnk")),
            Recorded::Reveal(PathBuf::from(r"C:\Apps\Real\Program.exe")),
            Recorded::Resolve(PathBuf::from(r"C:\Apps\Sample.lnk")),
        ]
    );
}

#[test]
fn properties_requires_an_existing_desktop_target() {
    let mut backend = FakeBackend::new();
    run(
        &mut backend,
        Some(&shortcut()),
        &[],
        &AppMenuAction::Properties,
    )
    .expect("shortcut properties");
    let error = run(
        &mut backend,
        Some(&aumid()),
        &[],
        &AppMenuAction::Properties,
    )
    .expect_err("packaged app");
    assert!(error.contains("desktop apps"), "{error}");
    backend.missing = true;
    let error =
        run(&mut backend, Some(&exe()), &[], &AppMenuAction::Properties).expect_err("missing path");
    assert!(error.contains("does not exist"), "{error}");
    assert_eq!(
        backend.recorded,
        vec![Recorded::Properties(PathBuf::from(r"C:\Apps\Sample.lnk"))]
    );
}

#[test]
fn window_actions_require_windows_and_forward_every_candidate_handle() {
    let mut backend = FakeBackend::new();
    for action in [
        AppMenuAction::FitToScreen,
        AppMenuAction::CloseWindow,
        AppMenuAction::EndTask,
    ] {
        for hwnds in [Vec::new(), vec![0]] {
            let error = run(&mut backend, None, &hwnds, &action)
                .expect_err("missing window is a typed refusal");
            assert!(!error.is_empty(), "{action:?} with {hwnds:?}");
        }
    }
    run(&mut backend, None, &[101, 100], &AppMenuAction::FitToScreen).expect("fit");
    run(&mut backend, None, &[102, 99], &AppMenuAction::CloseWindow).expect("close");
    run(&mut backend, None, &[103, 104], &AppMenuAction::EndTask).expect("end task");
    assert_eq!(
        backend.recorded,
        vec![
            Recorded::Fit(vec![101, 100]),
            Recorded::Close(vec![102, 99]),
            Recorded::EndTask(vec![103, 104]),
        ],
        "every candidate handle is forwarded in foreground-first order"
    );

    backend.fail = Some(String::from("Windows refused access to end this app"));
    let error = run(&mut backend, None, &[105, 106], &AppMenuAction::EndTask)
        .expect_err("backend refusal propagates");
    assert!(error.contains("refused access"), "{error}");
}

#[test]
fn launch_validates_jump_targets_before_opening() {
    let mut backend = FakeBackend::new();
    let jump_path = AppJumpTarget::Path(PathBuf::from(r"C:\Projects\plan.md"));
    run(
        &mut backend,
        None,
        &[],
        &AppMenuAction::Launch(jump_path.clone()),
    )
    .expect("valid path");
    let url = AppJumpTarget::Url(String::from("https://example.com/docs"));
    run(&mut backend, None, &[], &AppMenuAction::Launch(url.clone())).expect("valid url");
    let packaged = AppJumpTarget::Aumid(String::from("Contoso.Sample_123!App"));
    run(
        &mut backend,
        None,
        &[],
        &AppMenuAction::Launch(packaged.clone()),
    )
    .expect("valid aumid");
    for bad in [
        AppJumpTarget::Path(PathBuf::from(r"C:\Projects\..\secret.txt")),
        AppJumpTarget::Path(PathBuf::from("relative\\file.txt")),
        AppJumpTarget::Path(PathBuf::from(r"\\?\C:\Apps\x.exe")),
        AppJumpTarget::Url(String::from("file:///C:/secret.txt")),
        AppJumpTarget::Url(String::from("javascript:alert(1)")),
        AppJumpTarget::Aumid(String::from("no-bang")),
    ] {
        assert!(
            run(&mut backend, None, &[], &AppMenuAction::Launch(bad.clone())).is_err(),
            "{bad:?} must be rejected"
        );
    }
    assert_eq!(
        backend.recorded,
        vec![
            Recorded::Launch(jump_path),
            Recorded::Launch(url),
            Recorded::Launch(packaged),
        ]
    );
}

#[test]
fn guards_reject_own_process_protected_images_and_shell_classes() {
    assert!(guard_process(0, 10, r"C:\Apps\Sample.exe").is_err());
    let own = guard_process(10, 10, r"C:\Apps\Sample.exe").expect_err("own pid");
    assert!(own.contains("its own process"), "{own}");
    for image in [
        r"C:\Windows\explorer.exe",
        r"C:\Windows\System32\csrss.exe",
        r"C:\Windows\System32\lsass.exe",
        r"C:\Windows\System32\dwm.exe",
    ] {
        let error = guard_process(20, 10, image).expect_err("protected image");
        assert!(error.contains("protected"), "{image}: {error}");
    }
    let packaged = guard_process(20, 10, r"C:\Windows\System32\ApplicationFrameHost.exe")
        .expect_err("packaged host is shared");
    assert!(packaged.contains("Packaged app windows"), "{packaged}");
    assert!(guard_process(20, 10, r"C:\Apps\Sample.exe").is_ok());
    for class in [
        "Shell_TrayWnd",
        "shell_traywnd",
        "Progman",
        "WorkerW",
        "Windows.UI.Core.CoreWindow",
    ] {
        assert!(guard_shell_class(class).is_err(), "{class}");
    }
    assert!(guard_shell_class("Notepad").is_ok());
    assert!(guard_shell_class("Chrome_WidgetWin_1").is_ok());
}

#[test]
fn end_task_selection_skips_dead_windows_and_dedupes_pids() {
    let dead_first = [
        WindowCandidate {
            hwnd: 10,
            pid: 0,
            live: false,
            owned: false,
        },
        WindowCandidate {
            hwnd: 11,
            pid: 500,
            live: true,
            owned: true,
        },
        WindowCandidate {
            hwnd: 12,
            pid: 500,
            live: true,
            owned: true,
        },
        WindowCandidate {
            hwnd: 13,
            pid: 600,
            live: true,
            owned: true,
        },
    ];
    assert_eq!(
        select_end_task_targets(&dead_first, 1_000),
        Ok(vec![500, 600]),
        "a stale first handle falls through to the next live windows; pids are unique in order"
    );

    let all_dead = [
        WindowCandidate {
            hwnd: 1,
            pid: 500,
            live: false,
            owned: true,
        },
        WindowCandidate {
            hwnd: 0,
            pid: 0,
            live: false,
            owned: false,
        },
    ];
    let error = select_end_task_targets(&all_dead, 1_000).expect_err("all windows are closed");
    assert_eq!(error, "The app window has closed");

    let recycled = [
        WindowCandidate {
            hwnd: 2,
            pid: 700,
            live: true,
            owned: false,
        },
        WindowCandidate {
            hwnd: 3,
            pid: 800,
            live: true,
            owned: true,
        },
    ];
    assert_eq!(
        select_end_task_targets(&recycled, 1_000),
        Ok(vec![800]),
        "a live window whose process no longer owns the app is skipped"
    );

    let own_window = [
        WindowCandidate {
            hwnd: 4,
            pid: 1_000,
            live: true,
            owned: true,
        },
        WindowCandidate {
            hwnd: 5,
            pid: 900,
            live: true,
            owned: true,
        },
    ];
    assert_eq!(
        select_end_task_targets(&own_window, 1_000),
        Err(String::from("Openotch cannot end its own process")),
        "the own process is never terminated"
    );
}

#[test]
fn process_ownership_matches_desktop_paths_and_accepts_packaged_identities() {
    let desktop = AppId::new(r"c:\apps\sample.exe");
    assert!(
        process_owned_by(r"C:\Apps\Sample.EXE", &desktop),
        "Windows paths compare case-insensitively"
    );
    assert!(!process_owned_by(r"C:\Apps\Other.exe", &desktop));
    let packaged = AppId::new("shell:AppsFolder\\Contoso.Sample_123!App");
    assert!(
        process_owned_by(r"C:\Windows\System32\ApplicationFrameHost.exe", &packaged),
        "packaged identities carry no executable path"
    );
    let pid_only = AppId::new("process:42");
    assert!(process_owned_by(r"C:\Apps\anything.exe", &pid_only));
}

#[test]
fn path_and_executable_validation_is_conservative() {
    assert_eq!(
        validate_path(Path::new(r"c:/apps//sample.exe")).expect("normalized"),
        PathBuf::from(r"C:\apps\sample.exe")
    );
    assert_eq!(
        validate_path(Path::new(r"\\server\share\dir\file.txt")).expect("unc"),
        PathBuf::from(r"\\server\share\dir\file.txt")
    );
    for bad in [
        r"",
        r"relative.txt",
        r"C:\Apps\..\escape.exe",
        r"C:\Apps\.\same.exe",
        r"\\.\device",
        r"\\?\C:\Apps\x.exe",
    ] {
        assert!(validate_path(Path::new(bad)).is_err(), "{bad:?}");
    }
    assert!(
        validate_path(Path::new("C:\\Apps\\bad\u{1}.exe")).is_err(),
        "control characters are rejected"
    );
    assert!(is_executable_like(Path::new(r"C:\Apps\app.exe")));
    assert!(is_executable_like(Path::new(r"C:\Apps\app.EXE")));
    assert!(is_executable_like(Path::new(r"C:\Apps\app.lnk")));
    assert!(!is_executable_like(Path::new(r"C:\Apps\notes.txt")));
    assert!(!is_executable_like(Path::new(r"C:\Apps\app")));
}

#[test]
fn jump_sections_hide_empty_dedupe_bound_and_truncate() {
    let long_title = "x".repeat(MAX_JUMP_TITLE_CHARS + 20);
    let raw: Vec<AppJumpSection> = (0..6)
        .map(|section| AppJumpSection {
            title: format!("Section {section}"),
            items: if section == 1 {
                Vec::new()
            } else {
                (0..4)
                    .map(|item| AppJumpItem {
                        title: if section == 0 && item == 0 {
                            long_title.clone()
                        } else {
                            format!("Item {section}-{item}")
                        },
                        target: AppJumpTarget::Path(PathBuf::from(format!(
                            r"C:\Projects\item-{section}-{item}.md"
                        ))),
                    })
                    .collect()
            },
        })
        .collect();
    let sections = normalize_jump_sections(raw);
    assert!(sections.len() <= MAX_JUMP_SECTIONS);
    assert!(sections.iter().all(|section| !section.items.is_empty()));
    let total: usize = sections.iter().map(|section| section.items.len()).sum();
    assert!(total <= MAX_JUMP_ITEMS, "bounded total: {total}");
    assert_eq!(
        sections[0].items[0].title.chars().count(),
        MAX_JUMP_TITLE_CHARS
    );
    assert!(sections[0].items[0].title.ends_with('\u{2026}'));

    let first = AppJumpSection {
        title: String::from("First"),
        items: vec![AppJumpItem {
            title: String::from("Original"),
            target: AppJumpTarget::Path(PathBuf::from(r"C:\Projects\same.md")),
        }],
    };
    let duplicate = AppJumpSection {
        title: String::from("Again"),
        items: vec![AppJumpItem {
            title: String::from("Duplicate"),
            target: AppJumpTarget::Path(PathBuf::from(r"C:\PROJECTS\SAME.MD")),
        }],
    };
    let deduped = normalize_jump_sections(vec![first, duplicate]);
    assert_eq!(deduped.len(), 1);
    assert_eq!(deduped[0].items.len(), 1);
    assert_eq!(deduped[0].items[0].title, "Original");
    assert!(
        normalize_jump_sections(vec![AppJumpSection {
            title: String::from("  "),
            items: vec![AppJumpItem {
                title: String::from("Item"),
                target: AppJumpTarget::Url(String::from("https://example.com")),
            }],
        }])
        .is_empty()
    );
}

#[test]
fn normalize_treats_separator_url_and_aumid_targets_distinctly() {
    let sections = normalize_jump_sections(vec![AppJumpSection {
        title: String::from("Mixed"),
        items: vec![
            AppJumpItem {
                title: String::from("File"),
                target: AppJumpTarget::Path(PathBuf::from(r"C:\Projects\item.md")),
            },
            AppJumpItem {
                title: String::from("Other case path"),
                target: AppJumpTarget::Path(PathBuf::from(r"C:\PROJECTS\ITEM.MD")),
            },
            AppJumpItem {
                title: String::from("Site"),
                target: AppJumpTarget::Url(String::from("https://example.com/a")),
            },
            AppJumpItem {
                title: String::from("App"),
                target: AppJumpTarget::Aumid(String::from("Contoso.Sample_123!App")),
            },
        ],
    }]);
    assert_eq!(sections.len(), 1);
    assert_eq!(sections[0].items.len(), 3);
}

#[test]
fn worker_answers_jump_list_and_actions_over_fake_channels() {
    let mut backend = FakeBackend::new();
    backend.sections = vec![AppJumpSection {
        title: String::from("Recent"),
        items: vec![AppJumpItem {
            title: String::from("Plan"),
            target: AppJumpTarget::Path(PathBuf::from(r"C:\Projects\plan.md")),
        }],
    }];
    let (command_tx, command_rx) = mpsc::sync_channel(8);
    let (event_tx, event_rx) = mpsc::sync_channel(8);
    let worker = std::thread::spawn(move || run_worker(command_rx, event_tx, backend));
    let app = AppId::new("fixture");
    command_tx
        .send(AppMenuCommand::QueryJumpList {
            app: app.clone(),
            launcher: Some(aumid()),
        })
        .expect("queue jump list");
    let event = event_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("event");
    match event {
        AppMenuEvent::JumpList { app: got, list } => {
            assert_eq!(got, app);
            assert_eq!(list.sections.len(), 1);
            assert_eq!(list.sections[0].items[0].title, "Plan");
            assert!(list.unavailable.is_none());
        }
        other => panic!("unexpected event {other:?}"),
    }
    command_tx
        .send(AppMenuCommand::Perform {
            app: app.clone(),
            launcher: Some(exe()),
            hwnds: vec![55],
            action: AppMenuAction::FitToScreen,
        })
        .expect("queue action");
    let event = event_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("event");
    assert_eq!(
        event,
        AppMenuEvent::Finished {
            app: app.clone(),
            action: AppMenuActionKind::FitToScreen,
            result: Ok(()),
        }
    );
    command_tx
        .send(AppMenuCommand::Perform {
            app: app.clone(),
            launcher: Some(aumid()),
            hwnds: Vec::new(),
            action: AppMenuAction::RunAsAdmin,
        })
        .expect("queue refusal");
    let event = event_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("event");
    match event {
        AppMenuEvent::Finished { action, result, .. } => {
            assert_eq!(action, AppMenuActionKind::RunAsAdmin);
            assert!(result.is_err(), "packaged refusal is reported");
        }
        other => panic!("unexpected event {other:?}"),
    }
    command_tx.send(AppMenuCommand::Shutdown).expect("stop");
    worker.join().expect("worker stops");
}

#[test]
fn jump_list_failure_surfaces_as_unavailable_not_fake_sections() {
    let mut backend = FakeBackend::new();
    backend.jump_error = Some(String::from("Windows jump lists are unavailable"));
    let (command_tx, command_rx) = mpsc::sync_channel(8);
    let (event_tx, event_rx) = mpsc::sync_channel(8);
    let worker = std::thread::spawn(move || run_worker(command_rx, event_tx, backend));
    command_tx
        .send(AppMenuCommand::QueryJumpList {
            app: AppId::new("fixture"),
            launcher: Some(aumid()),
        })
        .expect("queue jump list");
    match event_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("event")
    {
        AppMenuEvent::JumpList { list, .. } => {
            assert!(list.sections.is_empty());
            assert_eq!(
                list.unavailable.as_deref(),
                Some("Windows jump lists are unavailable")
            );
        }
        other => panic!("unexpected event {other:?}"),
    }
    command_tx.send(AppMenuCommand::Shutdown).expect("stop");
    worker.join().expect("worker stops");
}

#[test]
fn action_kinds_name_their_failure_copy() {
    assert_eq!(
        AppMenuActionKind::RunAsAdmin.label(),
        "Run as administrator"
    );
    assert_eq!(
        AppMenuActionKind::OpenFileLocation.label(),
        "Open file location"
    );
    assert_eq!(AppMenuActionKind::Properties.label(), "Properties");
    assert_eq!(AppMenuActionKind::FitToScreen.label(), "Fit to screen");
    assert_eq!(AppMenuActionKind::CloseWindow.label(), "Close window");
    assert_eq!(AppMenuActionKind::EndTask.label(), "End task");
    assert_eq!(AppMenuActionKind::Launch.label(), "Open item");
    assert_eq!(
        AppMenuAction::Launch(AppJumpTarget::Aumid(String::from("A!B"))).kind(),
        AppMenuActionKind::Launch
    );
}
