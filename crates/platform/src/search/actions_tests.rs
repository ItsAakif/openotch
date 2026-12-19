use std::path::PathBuf;

use super::test_support::*;
use super::*;
use crate::search::types::{MAX_TARGET_PATH_CHARS, MAX_TARGET_URL_CHARS};
use crate::taskbar::shortcut::RUNAS_VERB;

#[test]
fn open_app_file_folder_bookmark_and_web_execute_with_echoed_ids() {
    let (state, _backend) = fake();
    state.add_existing(EXE_PATH);
    state.add_existing(FILE_PATH);
    state.add_existing(FOLDER_PATH);
    state.add_shortcut(SHORTCUT_PATH, EXE_PATH);
    let (tx, rx) = spawn(&state);
    let shortcut_normalized = PathBuf::from(SHORTCUT_PATH);
    let file_normalized = PathBuf::from(FILE_PATH);
    let folder_normalized = PathBuf::from(FOLDER_PATH);
    let requests = vec![
        (
            request(1, exe_target(EXE_PATH), SearchAction::Open),
            PlannedAction::LaunchApp {
                launcher: CatalogLauncher::Exe(PathBuf::from(EXE_PATH)),
            },
        ),
        (
            request(
                2,
                file_target(r"C:/Openotch/Docs/Plan.txt"),
                SearchAction::Open,
            ),
            PlannedAction::OpenPath {
                path: file_normalized.clone(),
            },
        ),
        (
            request(3, folder_target(FOLDER_PATH), SearchAction::Open),
            PlannedAction::OpenPath {
                path: folder_normalized,
            },
        ),
        (
            request(
                4,
                bookmark_target("https://docs.example.test/openotch"),
                SearchAction::Open,
            ),
            PlannedAction::OpenUrl {
                url: String::from("https://docs.example.test/openotch"),
            },
        ),
        (
            request(5, web_target("Aurora Notes"), SearchAction::Open),
            PlannedAction::OpenUrl {
                url: String::from("https://www.google.com/search?q=aurora%20notes"),
            },
        ),
        (
            request(
                6,
                aumid_target("Openotch.Synthetic.Aurora!App"),
                SearchAction::Open,
            ),
            PlannedAction::LaunchApp {
                launcher: CatalogLauncher::Aumid(String::from("Openotch.Synthetic.Aurora!App")),
            },
        ),
        (
            request(7, shortcut_target(SHORTCUT_PATH), SearchAction::Open),
            PlannedAction::LaunchApp {
                launcher: CatalogLauncher::Shortcut(shortcut_normalized),
            },
        ),
    ];
    for (index, (req, _)) in requests.iter().enumerate() {
        let expected_id = req.id;
        let action = req.action;
        tx.send(SearchActionCommand::Execute(req.clone()))
            .expect("send execute");
        assert_eq!(
            recv_event(&rx),
            SearchActionEvent::Finished {
                id: expected_id,
                action,
                result: ActionResult::Done,
            },
            "event {index} echoes request id and action"
        );
    }
    let expected_plans: Vec<PlannedAction> = requests.into_iter().map(|(_, plan)| plan).collect();
    assert_eq!(state.executed(), expected_plans);
    tx.send(SearchActionCommand::Shutdown).expect("shutdown");
    wait_closed(&rx);
}

#[test]
fn paths_reject_relative_traversal_malformed_missing_and_overlong_inputs() {
    let (state, backend) = fake();
    state.add_existing(r"C:\Openotch\Docs\OK.txt");
    state.add_existing(FOLDER_PATH);
    let overlong = format!(r"C:\{}", "a".repeat(MAX_TARGET_PATH_CHARS));
    let quoted = String::from("C:\\Openotch\\Docs\\bad\"name.txt");
    let newline = String::from("C:\\Openotch\\Docs\\bad\nname.txt");
    let bad_paths = [
        "",
        "   ",
        r"relative\file.txt",
        r"C:relative\file.txt",
        r"\rooted\file.txt",
        r"C:\Openotch\..\Windows\win.ini",
        r"C:\Openotch\Docs\.\OK.txt",
        r"C:\Openotch\Docs\file.txt:stream",
        r"C:\Openotch\Docs\bad|name.txt",
        r"\\?\C:\Openotch\Docs\OK.txt",
        r"\\.\C:\Openotch\Docs\OK.txt",
        r"C:\Openotch\Docs\Missing.txt",
        overlong.as_str(),
        quoted.as_str(),
        newline.as_str(),
    ];
    for path in bad_paths {
        let reason = unavailable_reason(plan_action(
            &file_target(path),
            SearchAction::Open,
            &backend,
        ));
        assert!(!reason.is_empty(), "path {path:?} has a reason");
        let reason = unavailable_reason(plan_action(
            &folder_target(path),
            SearchAction::Reveal,
            &backend,
        ));
        assert!(!reason.is_empty(), "reveal path {path:?} has a reason");
    }
    assert!(state.executed().is_empty());

    let normalized = plan_action(
        &file_target(r"C:/Openotch/Docs/OK.txt"),
        SearchAction::Open,
        &backend,
    )
    .expect("forward slashes normalize");
    assert_eq!(
        normalized,
        PlannedAction::OpenPath {
            path: PathBuf::from(r"C:\Openotch\Docs\OK.txt"),
        }
    );
    let folder = plan_action(
        &folder_target(r"C:\Openotch\Pictures\Screenshots\\"),
        SearchAction::Open,
        &backend,
    )
    .expect("trailing separators normalize");
    assert_eq!(
        folder,
        PlannedAction::OpenPath {
            path: PathBuf::from(FOLDER_PATH),
        }
    );
    let unc = plan_action(
        &file_target(r"\\files.example.test\share\docs\Plan.txt"),
        SearchAction::Reveal,
        &backend,
    );
    assert!(
        matches!(unc, Err(ActionResult::Unavailable(_))),
        "an existing-backend check still applies to UNC paths"
    );
}

#[test]
fn bookmarks_reject_non_http_malformed_and_overlong_urls() {
    let (_state, backend) = fake();
    let overlong = format!(r"https://example.test/{}", "a".repeat(MAX_TARGET_URL_CHARS));
    let newline = String::from("https://example.test/bad\npath");
    let urls = [
        "",
        "   ",
        "javascript:alert(1)",
        "file:///C:/Openotch/Docs/Plan.txt",
        "ftp://example.test/file",
        "ms-settings:yourinfo",
        "https://",
        "http://",
        "not a url",
        "https://exa mple.test/",
        "https://example.test/bad\tpath",
        overlong.as_str(),
        newline.as_str(),
    ];
    for url in urls {
        let reason = unavailable_reason(plan_action(
            &bookmark_target(url),
            SearchAction::Open,
            &backend,
        ));
        assert!(!reason.is_empty(), "url {url:?} has a reason");
    }
    for (url, expected) in [
        ("https://example.test/path", "https://example.test/path"),
        (
            "http://example.test/path?q=1",
            "http://example.test/path?q=1",
        ),
    ] {
        assert_eq!(
            plan_action(&bookmark_target(url), SearchAction::Open, &backend)
                .expect("http and https bookmarks open"),
            PlannedAction::OpenUrl {
                url: String::from(expected),
            }
        );
    }
}

#[test]
fn reveal_accepts_only_existing_path_targets() {
    let (state, backend) = fake();
    state.add_existing(FILE_PATH);
    state.add_existing(FOLDER_PATH);
    state.add_existing(EXE_PATH);
    state.add_shortcut(SHORTCUT_PATH, EXE_PATH);
    let cases = [
        (file_target(FILE_PATH), PathBuf::from(FILE_PATH)),
        (folder_target(FOLDER_PATH), PathBuf::from(FOLDER_PATH)),
        (exe_target(EXE_PATH), PathBuf::from(EXE_PATH)),
        (shortcut_target(SHORTCUT_PATH), PathBuf::from(EXE_PATH)),
    ];
    for (target, expected) in cases {
        assert_eq!(
            plan_action(&target, SearchAction::Reveal, &backend).expect("reveal plan"),
            PlannedAction::Reveal { path: expected }
        );
    }
    let unresolved_lnk = r"C:\Openotch\Shortcuts\Unresolved.lnk";
    state.add_existing(unresolved_lnk);
    let unresolved = unavailable_reason(plan_action(
        &shortcut_target(unresolved_lnk),
        SearchAction::Reveal,
        &backend,
    ));
    assert_eq!(
        unresolved, "The app's file location could not be resolved",
        "an unresolved shortcut never reveals the .lnk itself"
    );
    let missing_target_lnk = r"C:\Openotch\Shortcuts\Missing Target.lnk";
    state.add_shortcut(missing_target_lnk, r"C:\Openotch\Apps\Gone.exe");
    let missing_target = unavailable_reason(plan_action(
        &shortcut_target(missing_target_lnk),
        SearchAction::Reveal,
        &backend,
    ));
    assert!(
        missing_target.contains("does not exist"),
        "{missing_target}"
    );
    let escape_lnk = r"C:\Openotch\Shortcuts\Escape.lnk";
    state.add_shortcut(escape_lnk, r"C:\Openotch\..\Windows\System32\cmd.exe");
    let escape = unavailable_reason(plan_action(
        &shortcut_target(escape_lnk),
        SearchAction::Reveal,
        &backend,
    ));
    assert!(escape.contains("parent-directory"), "{escape}");
    let packaged = unavailable_reason(plan_action(
        &aumid_target("Openotch.Synthetic.CobaltMail!App"),
        SearchAction::Reveal,
        &backend,
    ));
    assert_eq!(packaged, "This app has no file location available");
    for target in [
        bookmark_target("https://example.test/"),
        web_target("aurora"),
        setting_target(),
    ] {
        let reason = unavailable_reason(plan_action(&target, SearchAction::Reveal, &backend));
        assert!(reason.contains("files, folders"), "{reason}");
    }
    let missing = unavailable_reason(plan_action(
        &file_target(r"C:\Openotch\Docs\Missing.txt"),
        SearchAction::Reveal,
        &backend,
    ));
    assert!(missing.contains("does not exist"), "{missing}");
    let relative = unavailable_reason(plan_action(
        &file_target(r"Docs\Plan.txt"),
        SearchAction::Reveal,
        &backend,
    ));
    assert!(relative.contains("absolute"), "{relative}");

    let (tx, rx) = spawn(&state);
    tx.send(SearchActionCommand::Execute(request(
        1,
        file_target(FILE_PATH),
        SearchAction::Reveal,
    )))
    .expect("send reveal");
    assert_eq!(
        recv_event(&rx),
        finished(1, SearchAction::Reveal, ActionResult::Done)
    );
    tx.send(SearchActionCommand::Execute(request(
        2,
        shortcut_target(SHORTCUT_PATH),
        SearchAction::Reveal,
    )))
    .expect("send shortcut reveal");
    assert_eq!(
        recv_event(&rx),
        finished(2, SearchAction::Reveal, ActionResult::Done)
    );
    assert_eq!(
        state.executed(),
        vec![
            PlannedAction::Reveal {
                path: PathBuf::from(FILE_PATH),
            },
            PlannedAction::Reveal {
                path: PathBuf::from(EXE_PATH),
            },
        ]
    );
    tx.send(SearchActionCommand::Shutdown).expect("shutdown");
    wait_closed(&rx);
}

#[test]
fn run_as_admin_is_executable_like_only_and_uses_runas_verb_plan() {
    let (state, backend) = fake();
    let msi = r"C:\Openotch\Setup\Install.msi";
    let bat = r"C:\Openotch\Scripts\Run.BAT";
    let cmd = r"C:\Openotch\Scripts\Run.cmd";
    let txt = r"C:\Openotch\Docs\Plan.txt";
    for path in [EXE_PATH, msi, bat, cmd, txt, FOLDER_PATH, SHORTCUT_PATH] {
        state.add_existing(path);
    }
    assert_eq!(RUNAS_VERB, "runas", "the live helper uses the runas verb");
    for path in [EXE_PATH, msi, bat, cmd, SHORTCUT_PATH] {
        assert_eq!(
            plan_action(&file_target(path), SearchAction::RunAsAdmin, &backend)
                .expect("executable-like file plans runas"),
            PlannedAction::RunAsAdmin {
                program: PathBuf::from(path),
            },
            "file {path}"
        );
    }
    assert_eq!(
        plan_action(&exe_target(EXE_PATH), SearchAction::RunAsAdmin, &backend)
            .expect("exe app plans runas"),
        PlannedAction::RunAsAdmin {
            program: PathBuf::from(EXE_PATH),
        }
    );
    assert_eq!(
        plan_action(
            &shortcut_target(SHORTCUT_PATH),
            SearchAction::RunAsAdmin,
            &backend
        )
        .expect("shortcut app plans runas"),
        PlannedAction::RunAsAdmin {
            program: PathBuf::from(SHORTCUT_PATH),
        }
    );
    let document = unavailable_reason(plan_action(
        &file_target(txt),
        SearchAction::RunAsAdmin,
        &backend,
    ));
    assert!(document.contains("executable-like"), "{document}");
    let folder = unavailable_reason(plan_action(
        &folder_target(FOLDER_PATH),
        SearchAction::RunAsAdmin,
        &backend,
    ));
    assert!(folder.contains("executable files"), "{folder}");
    let packaged = unavailable_reason(plan_action(
        &aumid_target("Openotch.Synthetic.CobaltMail!App"),
        SearchAction::RunAsAdmin,
        &backend,
    ));
    assert!(packaged.contains("desktop apps"), "{packaged}");
    let missing = unavailable_reason(plan_action(
        &file_target(r"C:\Openotch\Apps\Broken.exe"),
        SearchAction::RunAsAdmin,
        &backend,
    ));
    assert!(missing.contains("does not exist"), "{missing}");
    let relative = unavailable_reason(plan_action(
        &file_target(r"Apps\Broken.exe"),
        SearchAction::RunAsAdmin,
        &backend,
    ));
    assert!(relative.contains("absolute"), "{relative}");
    let bookmark = unavailable_reason(plan_action(
        &bookmark_target("https://example.test/"),
        SearchAction::RunAsAdmin,
        &backend,
    ));
    assert!(bookmark.contains("executable files"), "{bookmark}");
    assert!(state.executed().is_empty(), "planning never executes");

    let (tx, rx) = spawn(&state);
    tx.send(SearchActionCommand::Execute(request(
        1,
        file_target(EXE_PATH),
        SearchAction::RunAsAdmin,
    )))
    .expect("send runas");
    assert_eq!(
        recv_event(&rx),
        finished(1, SearchAction::RunAsAdmin, ActionResult::Done)
    );
    assert_eq!(
        state.executed(),
        vec![PlannedAction::RunAsAdmin {
            program: PathBuf::from(EXE_PATH),
        }]
    );
    tx.send(SearchActionCommand::Shutdown).expect("shutdown");
    wait_closed(&rx);
}

#[test]
fn pin_to_start_copy_path_and_non_service_targets_are_unavailable() {
    let (state, backend) = fake();
    state.add_existing(EXE_PATH);
    state.add_existing(FILE_PATH);
    for action in [SearchAction::PinToStart, SearchAction::CopyPath] {
        let reason = unavailable_reason(plan_action(&exe_target(EXE_PATH), action, &backend));
        assert!(!reason.is_empty(), "{action:?} has a reason");
    }
    let pin_reason = unavailable_reason(plan_action(
        &exe_target(EXE_PATH),
        SearchAction::PinToStart,
        &backend,
    ));
    assert_eq!(pin_reason, "Pin to Start is handled by the shell");
    let pin_capability =
        action_capability(&exe_target(EXE_PATH), SearchAction::PinToStart, &backend);
    assert!(!pin_capability.enabled);
    assert_eq!(pin_capability.reason.as_deref(), Some(pin_reason.as_str()));
    let copy_reason = unavailable_reason(plan_action(
        &file_target(FILE_PATH),
        SearchAction::CopyPath,
        &backend,
    ));
    assert!(copy_reason.contains("clipboard"), "{copy_reason}");
    let setting = unavailable_reason(plan_action(&setting_target(), SearchAction::Open, &backend));
    assert!(setting.contains("settings window"), "{setting}");

    let (tx, rx) = spawn(&state);
    tx.send(SearchActionCommand::Execute(request(
        1,
        exe_target(EXE_PATH),
        SearchAction::PinToStart,
    )))
    .expect("send pin");
    assert_eq!(
        recv_event(&rx),
        finished(
            1,
            SearchAction::PinToStart,
            ActionResult::Unavailable(pin_reason),
        )
    );
    assert!(
        state.executed().is_empty(),
        "unavailable actions never execute"
    );
    tx.send(SearchActionCommand::Shutdown).expect("shutdown");
    wait_closed(&rx);
}

#[test]
fn msi_product_code_validation_and_fixed_msiexec_arguments() {
    use super::plan::{msi_uninstall_arguments, normalize_product_code};

    let valid = "{01234567-89ab-cdef-0123-456789abcdef}";
    assert_eq!(
        normalize_product_code(valid).as_deref(),
        Some("{01234567-89AB-CDEF-0123-456789ABCDEF}")
    );
    assert_eq!(
        normalize_product_code("  {01234567-89AB-CDEF-0123-456789ABCDEF}  ").as_deref(),
        Some("{01234567-89AB-CDEF-0123-456789ABCDEF}")
    );
    for invalid in [
        "",
        "01234567-89AB-CDEF-0123-456789ABCDEF",
        "{01234567-89AB-CDEF-0123-456789ABCDE}",
        "{01234567-89AB-CDEF-0123-456789ABCDEFG}",
        "{01234567_89AB-CDEF-0123-456789ABCDEF}",
        "{01234567-89AB-CDEF-0123-456789ABCDEF}}",
        "{0123456789AB-CDEF-0123-456789ABCDEF}",
    ] {
        assert_eq!(normalize_product_code(invalid), None, "{invalid:?}");
    }
    assert_eq!(
        msi_uninstall_arguments("{01234567-89AB-CDEF-0123-456789ABCDEF}"),
        "/x {01234567-89AB-CDEF-0123-456789ABCDEF}"
    );
    assert!(
        !msi_uninstall_arguments("{01234567-89AB-CDEF-0123-456789ABCDEF}").contains("/q"),
        "MSI removal never adds a quiet flag"
    );
}

#[test]
fn action_backend_defaults_msi_state_to_not_installed() {
    struct MinimalBackend;

    impl ActionBackend for MinimalBackend {
        fn path_exists(&self, _path: &std::path::Path) -> bool {
            false
        }

        fn resolve_shortcut_target(&self, _path: &std::path::Path) -> Option<PathBuf> {
            None
        }

        fn uninstall_entries(&self) -> Vec<UninstallEntry> {
            Vec::new()
        }

        fn execute(&mut self, _plan: &PlannedAction) -> Result<(), String> {
            Ok(())
        }
    }

    let backend = MinimalBackend;
    assert!(
        !backend.msi_product_installed("{01234567-89AB-CDEF-0123-456789ABCDEF}"),
        "a fake without MSI support never reports a product installed"
    );
    assert!(matches!(
        backend.resolve_msix(&AppId::new("openotch.test.app"), "Family!App"),
        PackageLookup::Unavailable(_)
    ));
    let mut progress_called = false;
    assert!(
        backend
            .remove_msix("Family_1.0.0.0_x64__abc", &mut |_| progress_called = true)
            .is_err()
    );
    assert!(!progress_called);
}

#[test]
fn msix_records_resolve_exact_aumid_and_skip_non_removable_packages() {
    let family = "Example.Package_8wekyb3d8bbwe";
    let full = "Example.Package_1.2.3.0_x64__8wekyb3d8bbwe";
    let aumid = "Example.Package_8wekyb3d8bbwe!App";
    let record = msix_package(full, family, "Example App", aumid);
    assert_eq!(
        super::resolve_msix_records(std::slice::from_ref(&record), aumid),
        PackageLookup::Found(MsixTarget {
            full_name: String::from(full),
            family_name: String::from(family),
            display_name: String::from("Example App"),
        })
    );
    assert_eq!(
        super::resolve_msix_records(
            std::slice::from_ref(&record),
            "Example.Package_8wekyb3d8bbwe!Other"
        ),
        PackageLookup::NotFound
    );
    assert_eq!(
        super::resolve_msix_records(
            std::slice::from_ref(&record),
            "Other.Package_8wekyb3d8bbwe!App"
        ),
        PackageLookup::NotFound
    );
    assert_eq!(
        super::resolve_msix_records(std::slice::from_ref(&record), "not-an-aumid"),
        PackageLookup::NotFound
    );
    let mut duplicate = record.clone();
    duplicate.display_name = String::from("Duplicate row");
    assert!(
        matches!(
            super::resolve_msix_records(&[record.clone(), duplicate], aumid),
            PackageLookup::Found(_)
        ),
        "the same live full name is one package"
    );
    let mut second = record.clone();
    second.full_name = String::from("Example.Package_2.0.0.0_x64__8wekyb3d8bbwe");
    assert_eq!(
        super::resolve_msix_records(&[record.clone(), second], aumid),
        PackageLookup::Ambiguous
    );
    for flag in [
        "framework",
        "resource",
        "bundle",
        "stub",
        "own",
        "system",
        "protected",
    ] {
        let mut skipped = record.clone();
        match flag {
            "framework" => skipped.framework = true,
            "resource" => skipped.resource = true,
            "bundle" => skipped.bundle = true,
            "stub" => skipped.stub = true,
            "own" => skipped.own = true,
            "system" => skipped.system = true,
            "protected" => skipped.protected = true,
            _ => unreachable!(),
        }
        assert!(
            matches!(
                super::resolve_msix_records(&[skipped], aumid),
                PackageLookup::NotRemovable(_)
            ),
            "{flag} package is skipped"
        );
    }
    assert_eq!(
        super::resolve_msix_records(&[], aumid),
        PackageLookup::NotFound
    );
}
