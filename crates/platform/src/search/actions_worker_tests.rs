use std::path::{Path, PathBuf};
use std::sync::mpsc::TrySendError;
use std::time::Duration;

use crate::search::UninstallMode;

use super::test_support::*;
use super::*;

fn entry(
    key: &str,
    install_location: Option<&str>,
    uninstall_string: Option<&str>,
    display_icon: Option<&str>,
) -> UninstallEntry {
    fixture_entry(key, install_location, uninstall_string, display_icon)
}

fn uninstall_fixture() -> Vec<UninstallEntry> {
    vec![
        entry(
            r"HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\Aurora",
            Some(r"C:\Openotch\Apps\Aurora Notes"),
            Some(r#""C:\Openotch\Apps\Aurora Notes\unins000.exe" /SILENT"#),
            None,
        ),
        entry(
            r"HKLM\Software\Broad",
            Some(r"C:\Openotch"),
            Some(r"C:\Openotch\Broad\unins.exe"),
            None,
        ),
        entry(
            r"HKLM\Software\DualA",
            Some(r"C:\Openotch\Dual\App"),
            Some(r"C:\Openotch\Dual\unins-a.exe"),
            None,
        ),
        entry(
            r"HKLM\Software\DualB",
            None,
            Some(r"C:\Openotch\Dual\unins-b.exe"),
            Some(r"C:\Openotch\Dual\App\Dual.exe,0"),
        ),
        entry(
            r"HKLM\Software\NoCommand",
            Some(r"C:\Openotch\NoCommand"),
            None,
            None,
        ),
        entry(
            r"HKLM\Software\UnsafeRel",
            Some(r"C:\Openotch\UnsafeRel"),
            Some("unins000.exe /S"),
            None,
        ),
        entry(
            r"HKLM\Software\UnsafeTraversal",
            Some(r"C:\Openotch\UnsafeTraversal"),
            Some(r"C:\Openotch\UnsafeTraversal\..\evil.exe"),
            None,
        ),
        entry(
            r"HKLM\Software\IconTool",
            None,
            Some(r"C:\Openotch\Tools\unins.exe /S"),
            Some(r#""C:\Openotch\Tools\Probe.exe",0"#),
        ),
    ]
}

fn settings_plan() -> PlannedAction {
    PlannedAction::Uninstall(UninstallPlan::OpenSettings {
        uri: String::from("ms-settings:appsfeatures"),
    })
}

#[test]
fn classic_uninstall_requires_exact_conservative_match_and_is_available() {
    let (state, backend) = fake();
    state.set_entries(uninstall_fixture());
    state.add_shortcut(
        r"C:\Openotch\Shortcuts\Aurora Notes.lnk",
        r"C:\Openotch\Apps\Aurora Notes\AuroraNotes.exe",
    );
    state.add_existing(r"C:\Openotch\Apps\Aurora Notes\AuroraNotes.exe");
    state.add_existing(r"C:\Openotch\Shortcuts\Unknown.lnk");

    let aurora = plan_action(
        &exe_target(r"C:\Openotch\Apps\Aurora Notes\AuroraNotes.exe"),
        SearchAction::Uninstall,
        &backend,
    )
    .expect("install location match");
    let expected = PlannedAction::Uninstall(UninstallPlan::Direct {
        program: PathBuf::from(r"C:\Openotch\Apps\Aurora Notes\unins000.exe"),
        arguments: String::from("/SILENT"),
        registry_key: String::from(
            r"HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\Aurora",
        ),
    });
    assert_eq!(aurora, expected, "classic command arguments stay verbatim");
    let PlannedAction::Uninstall(UninstallPlan::Direct { arguments, .. }) = &aurora else {
        panic!("expected a direct uninstall plan");
    };
    assert!(!arguments.contains("/qn"), "no quiet flag is added");

    let capability = action_capability(
        &exe_target(r"C:\Openotch\Apps\Aurora Notes\AuroraNotes.exe"),
        SearchAction::Uninstall,
        &backend,
    );
    assert!(
        capability.enabled,
        "Uninstall is available for every app hit"
    );
    assert!(capability.reason.is_none());
    let open_capability = action_capability(
        &exe_target(r"C:\Openotch\Apps\Aurora Notes\AuroraNotes.exe"),
        SearchAction::Open,
        &backend,
    );
    assert!(open_capability.enabled);
    assert!(open_capability.reason.is_none());

    let shortcut = plan_action(
        &shortcut_target(r"C:\Openotch\Shortcuts\Aurora Notes.lnk"),
        SearchAction::Uninstall,
        &backend,
    )
    .expect("resolved shortcut matches its install location");
    assert_eq!(shortcut, expected);

    assert_eq!(
        plan_action(
            &exe_target(r"C:\Openotch\Tools\Probe.exe"),
            SearchAction::Uninstall,
            &backend
        )
        .expect("display icon exact path match"),
        PlannedAction::Uninstall(UninstallPlan::Direct {
            program: PathBuf::from(r"C:\Openotch\Tools\unins.exe"),
            arguments: String::from("/S"),
            registry_key: String::from(r"HKLM\Software\IconTool"),
        })
    );

    for target in [
        r"C:\Openotch\Apps\Aurora Notes 2\Aurora.exe",
        r"C:\Openotch\Apps\Unregistered\App.exe",
        r"C:\Openotch\Dual\App\Dual.exe",
        r"C:\Openotch\NoCommand\App.exe",
        r"C:\Openotch\UnsafeRel\App.exe",
        r"C:\Openotch\UnsafeTraversal\App.exe",
    ] {
        assert_eq!(
            plan_action(&exe_target(target), SearchAction::Uninstall, &backend)
                .expect("unmatched entries fall back to Apps settings"),
            settings_plan(),
            "{target}"
        );
    }
    assert_eq!(
        plan_action(
            &shortcut_target(r"C:\Openotch\Shortcuts\Unknown.lnk"),
            SearchAction::Uninstall,
            &backend,
        )
        .expect("an unresolved shortcut falls back to Apps settings"),
        settings_plan()
    );
    assert_eq!(
        plan_action(
            &aumid_target("Openotch.Synthetic.CobaltMail!App"),
            SearchAction::Uninstall,
            &backend,
        )
        .expect("packaged apps fall back to Apps settings until R7"),
        settings_plan()
    );
    let unmatched_capability = action_capability(
        &exe_target(r"C:\Openotch\Apps\Unregistered\App.exe"),
        SearchAction::Uninstall,
        &backend,
    );
    assert!(
        unmatched_capability.enabled,
        "every app row stays enabled with an honest fallback"
    );
    assert!(unmatched_capability.reason.is_none());
    let file = unavailable_reason(plan_action(
        &file_target(FILE_PATH),
        SearchAction::Uninstall,
        &backend,
    ));
    assert!(file.contains("Only registered applications"), "{file}");

    let (tx, rx) = spawn(&state);
    tx.send(SearchActionCommand::Execute(request(
        1,
        exe_target(r"C:\Openotch\Apps\Aurora Notes\AuroraNotes.exe"),
        SearchAction::Uninstall,
    )))
    .expect("send uninstall");
    assert_eq!(
        recv_event(&rx),
        finished(
            1,
            SearchAction::Uninstall,
            ActionResult::DoneUninstall(UninstallVia::Direct),
        )
    );
    assert_eq!(state.executed(), vec![expected]);

    tx.send(SearchActionCommand::Execute(request(
        2,
        aumid_target("Openotch.Synthetic.CobaltMail!App"),
        SearchAction::Uninstall,
    )))
    .expect("send fallback uninstall");
    assert_eq!(
        recv_event(&rx),
        finished(
            2,
            SearchAction::Uninstall,
            ActionResult::DoneUninstall(UninstallVia::AppsSettings),
        )
    );
    assert_eq!(
        state.executed().last(),
        Some(&settings_plan()),
        "the fallback opens Apps settings through the backend"
    );
    tx.send(SearchActionCommand::Shutdown).expect("shutdown");
    wait_closed(&rx);
}

#[test]
fn hidden_system_update_parent_and_noremove_entries_are_skipped() {
    let (state, backend) = fake();
    let target = r"C:\Openotch\Hidden\App.exe";
    let mut entries = Vec::new();
    let mut system = entry(
        r"HKLM\Software\HiddenSystem",
        Some(r"C:\Openotch\Hidden"),
        Some(r"C:\Openotch\Hidden\unins.exe"),
        None,
    );
    system.system_component = true;
    entries.push(system);
    let mut parent = entry(
        r"HKLM\Software\HiddenParent",
        Some(r"C:\Openotch\Hidden"),
        Some(r"C:\Openotch\Hidden\unins.exe"),
        None,
    );
    parent.parent_key_name = Some(String::from("ParentKeyName"));
    entries.push(parent);
    let mut parent_display = entry(
        r"HKLM\Software\HiddenParentDisplay",
        Some(r"C:\Openotch\Hidden"),
        Some(r"C:\Openotch\Hidden\unins.exe"),
        None,
    );
    parent_display.parent_display_name = Some(String::from("Parent App"));
    entries.push(parent_display);
    let mut no_remove = entry(
        r"HKLM\Software\HiddenNoRemove",
        Some(r"C:\Openotch\Hidden"),
        Some(r"C:\Openotch\Hidden\unins.exe"),
        None,
    );
    no_remove.no_remove = true;
    entries.push(no_remove);
    for release in ["Security Update", "Hotfix", "Update"] {
        let mut hidden_release = entry(
            r"HKLM\Software\HiddenUpdate",
            Some(r"C:\Openotch\Hidden"),
            Some(r"C:\Openotch\Hidden\unins.exe"),
            None,
        );
        hidden_release.release_type = Some(String::from(release));
        entries.push(hidden_release);
    }
    state.set_entries(entries);
    assert_eq!(
        plan_action(&exe_target(target), SearchAction::Uninstall, &backend)
            .expect("only hidden entries exist, so Apps settings is the honest fallback"),
        settings_plan()
    );
    assert!(
        state.msi_queries().is_empty(),
        "hidden entries never trigger an MSI query"
    );
}

#[test]
fn direct_msi_requires_valid_guid_and_installed_default_state() {
    const CODE: &str = "{01234567-89AB-CDEF-0123-456789ABCDEF}";
    let (state, backend) = fake();
    let key = format!(r"HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\{CODE}");
    let mut msi = entry(
        &key,
        Some(r"C:\Openotch\MsiApp"),
        Some(format!("MsiExec.exe /I{CODE}").as_str()),
        None,
    );
    msi.windows_installer = true;
    state.set_entries(vec![msi]);
    let target = exe_target(r"C:\Openotch\MsiApp\App.exe");

    assert_eq!(
        plan_action(&target, SearchAction::Uninstall, &backend)
            .expect("an uninstalled MSI product falls back to Apps settings"),
        settings_plan()
    );
    assert_eq!(state.msi_queries(), vec![String::from(CODE)]);

    state.set_msi_installed(CODE);
    let expected = PlannedAction::Uninstall(UninstallPlan::Msi {
        product_code: String::from(CODE),
        registry_key: key.clone(),
    });
    assert_eq!(
        plan_action(&target, SearchAction::Uninstall, &backend).expect("installed MSI product"),
        expected
    );
    let queries = state.msi_queries();
    assert_eq!(queries.last().map(String::as_str), Some(CODE));

    // ProductCode is accepted from the value name as well as the key/command.
    let mut product_code_entry = entry(
        r"HKLM\Software\MsiProductValue",
        Some(r"C:\Openotch\MsiApp"),
        Some("MsiExec.exe /X"),
        None,
    );
    product_code_entry.windows_installer = true;
    product_code_entry.product_code = Some(String::from(CODE));
    let product_code_key = product_code_entry.registry_key.clone();
    state.set_entries(vec![product_code_entry]);
    assert_eq!(
        plan_action(&target, SearchAction::Uninstall, &backend).expect("ProductCode value"),
        PlannedAction::Uninstall(UninstallPlan::Msi {
            product_code: String::from(CODE),
            registry_key: product_code_key,
        })
    );

    // An invalid GUID never queries product state and falls back.
    let queries_before = state.msi_queries().len();
    let mut invalid = entry(
        r"HKLM\Software\InvalidMsi",
        Some(r"C:\Openotch\MsiApp"),
        Some("MsiExec.exe /X{not-a-guid}"),
        None,
    );
    invalid.windows_installer = true;
    state.set_entries(vec![invalid]);
    assert_eq!(
        plan_action(&target, SearchAction::Uninstall, &backend)
            .expect("an invalid GUID falls back to Apps settings"),
        settings_plan()
    );
    assert_eq!(
        state.msi_queries().len(),
        queries_before,
        "an invalid GUID never reaches MsiQueryProductState"
    );

    // Worker execution maps an installed MSI plan to DoneUninstall(Msi).
    let mut worker_msi = entry(
        &key,
        Some(r"C:\Openotch\MsiApp"),
        Some(format!("MsiExec.exe /I{CODE}").as_str()),
        None,
    );
    worker_msi.windows_installer = true;
    state.set_entries(vec![worker_msi]);
    let (tx, rx) = spawn(&state);
    tx.send(SearchActionCommand::Execute(request(
        1,
        target,
        SearchAction::Uninstall,
    )))
    .expect("send msi uninstall");
    assert_eq!(
        recv_event(&rx),
        finished(
            1,
            SearchAction::Uninstall,
            ActionResult::DoneUninstall(UninstallVia::Msi),
        )
    );
    assert_eq!(state.executed(), vec![expected]);
    tx.send(SearchActionCommand::Shutdown).expect("shutdown");
    wait_closed(&rx);
}

#[test]
fn windows_settings_mode_opens_apps_settings_without_registry_read() {
    let (state, backend) = fake();
    state.set_entries(uninstall_fixture());
    let target = exe_target(r"C:\Openotch\Apps\Aurora Notes\AuroraNotes.exe");
    assert_eq!(
        plan_action_with_mode(
            &target,
            SearchAction::Uninstall,
            &backend,
            UninstallMode::WindowsSettings,
        )
        .expect("Windows Settings mode redirects"),
        settings_plan()
    );
    assert_eq!(state.entry_reads(), 0, "no registry read in Settings mode");
    assert_eq!(state.shortcut_reads(), 0);
    assert_eq!(
        plan_action_with_mode(
            &shortcut_target(r"C:\Openotch\Shortcuts\Unknown.lnk"),
            SearchAction::Uninstall,
            &backend,
            UninstallMode::WindowsSettings,
        )
        .expect("shortcut targets redirect without resolving"),
        settings_plan()
    );
    assert_eq!(state.shortcut_reads(), 0);
    assert_eq!(state.entry_reads(), 0);

    let (tx, rx) = spawn(&state);
    tx.send(SearchActionCommand::SetUninstallMode(
        UninstallMode::WindowsSettings,
    ))
    .expect("set mode");
    tx.send(SearchActionCommand::Execute(request(
        1,
        target.clone(),
        SearchAction::Uninstall,
    )))
    .expect("send settings redirect");
    assert_eq!(
        recv_event(&rx),
        finished(
            1,
            SearchAction::Uninstall,
            ActionResult::DoneUninstall(UninstallVia::AppsSettings),
        )
    );
    assert_eq!(
        state.executed(),
        vec![settings_plan()],
        "the worker sends the Apps settings fallback"
    );
    assert_eq!(state.entry_reads(), 0);

    tx.send(SearchActionCommand::SetUninstallMode(UninstallMode::Direct))
        .expect("restore direct mode");
    tx.send(SearchActionCommand::Execute(request(
        2,
        target,
        SearchAction::Uninstall,
    )))
    .expect("send direct uninstall");
    assert_eq!(
        recv_event(&rx),
        finished(
            2,
            SearchAction::Uninstall,
            ActionResult::DoneUninstall(UninstallVia::Direct),
        )
    );
    assert_eq!(
        state.entry_reads(),
        1,
        "Direct mode reads the registry once"
    );
    tx.send(SearchActionCommand::Shutdown).expect("shutdown");
    wait_closed(&rx);
}

#[test]
fn web_search_percent_encodes_query_with_fixed_google_template() {
    let (_state, backend) = fake();
    let url = plan_action(
        &web_target("  C++ Notes & Caf\u{00e9}  "),
        SearchAction::Open,
        &backend,
    )
    .expect("web plan");
    assert_eq!(
        url,
        PlannedAction::OpenUrl {
            url: String::from("https://www.google.com/search?q=c%2B%2B%20notes%20%26%20caf%C3%A9",),
        }
    );
    let encoded = plan_action(
        &web_target("https://evil.test/?x=1"),
        SearchAction::WebSearch,
        &backend,
    )
    .expect("web search action");
    let PlannedAction::OpenUrl { url } = encoded else {
        panic!("web search must plan an OpenUrl");
    };
    assert!(url.starts_with(GOOGLE_SEARCH_TEMPLATE), "{url}");
    assert_eq!(
        url,
        "https://www.google.com/search?q=https%3A%2F%2Fevil.test%2F%3Fx%3D1"
    );
    let unreserved = plan_action(&web_target("a-b_c.d~e!"), SearchAction::Open, &backend)
        .expect("punctuation plan");
    assert_eq!(
        unreserved,
        PlannedAction::OpenUrl {
            url: String::from("https://www.google.com/search?q=a-b_c.d~e%21"),
        }
    );
    for empty in ["", "   ", "\u{0007}"] {
        let reason = unavailable_reason(plan_action(
            &web_target(empty),
            SearchAction::Open,
            &backend,
        ));
        assert!(reason.contains("Type something"), "{reason}");
    }
    for target in [
        file_target(FILE_PATH),
        bookmark_target("https://example.test/"),
    ] {
        let reason = unavailable_reason(plan_action(&target, SearchAction::WebSearch, &backend));
        assert!(reason.contains("web results"), "{reason}");
    }
    let bookmark = plan_action(
        &bookmark_target("http://example.test/path?q=1"),
        SearchAction::Open,
        &backend,
    )
    .expect("http bookmark");
    assert_eq!(
        bookmark,
        PlannedAction::OpenUrl {
            url: String::from("http://example.test/path?q=1"),
        }
    );
}

#[test]
fn invalid_and_stale_action_ids_are_rejected_without_execution() {
    let (state, backend) = fake();
    state.add_existing(FILE_PATH);
    state.set_failure("ShellExecute returned code 2");
    let (tx, rx) = spawn(&state);
    tx.send(SearchActionCommand::Execute(request(
        0,
        file_target(FILE_PATH),
        SearchAction::Open,
    )))
    .expect("send invalid");
    assert_eq!(
        recv_event(&rx),
        finished(
            0,
            SearchAction::Open,
            ActionResult::Unavailable(String::from("The action request id is invalid")),
        )
    );
    assert!(state.executed().is_empty());
    for (index, id) in [2u64, 1, 2].into_iter().enumerate() {
        tx.send(SearchActionCommand::Execute(request(
            id,
            file_target(FILE_PATH),
            SearchAction::Open,
        )))
        .expect("send request");
        let event = recv_event(&rx);
        if index == 0 {
            assert_eq!(
                event,
                finished(
                    id,
                    SearchAction::Open,
                    ActionResult::Failed(String::from("ShellExecute returned code 2")),
                )
            );
        } else {
            assert_eq!(
                event,
                finished(
                    id,
                    SearchAction::Open,
                    ActionResult::Unavailable(String::from("The action request is stale")),
                )
            );
        }
    }
    assert!(
        state.executed().is_empty(),
        "a failed or stale request never records an execution"
    );
    state.clear_failure();
    tx.send(SearchActionCommand::Execute(request(
        3,
        file_target(FILE_PATH),
        SearchAction::Open,
    )))
    .expect("send fresh id");
    assert_eq!(
        recv_event(&rx),
        finished(3, SearchAction::Open, ActionResult::Done)
    );
    assert_eq!(
        state.executed(),
        vec![PlannedAction::OpenPath {
            path: PathBuf::from(FILE_PATH),
        }],
        "backend failure detail is reported as Failed and a fresh id still runs"
    );
    assert!(
        backend.path_exists(Path::new(FILE_PATH)),
        "the fake seam is plain in-memory state"
    );
    tx.send(SearchActionCommand::Shutdown).expect("shutdown");
    wait_closed(&rx);
}

#[test]
fn worker_shutdown_channel_drop_and_live_start_exit() {
    let (state, _backend) = fake();
    let (tx, rx) = spawn(&state);
    tx.send(SearchActionCommand::Shutdown)
        .expect("send shutdown");
    wait_closed(&rx);
    drop(tx);

    let (state, _backend) = fake();
    let (tx, rx) = spawn(&state);
    drop(tx);
    wait_closed(&rx);

    let (tx, rx) =
        SearchActionService::start().expect("live worker starts without running actions");
    tx.send(SearchActionCommand::Shutdown)
        .expect("live worker shutdown");
    wait_closed(&rx);
}

#[test]
fn bounded_command_queue_reports_full_and_drains_in_order() {
    let (state, _backend) = fake();
    state.add_existing(FILE_PATH);
    let (started_rx, release_tx) = state.block();
    let (tx, rx) = spawn(&state);
    tx.send(SearchActionCommand::Execute(request(
        1,
        file_target(FILE_PATH),
        SearchAction::Open,
    )))
    .expect("send blocking request");
    started_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("worker reached the fake backend");
    for offset in 0..MAX_PENDING_ACTION_COMMANDS {
        let id = 2 + offset as u64;
        let result = tx.try_send(SearchActionCommand::Execute(request(
            id,
            file_target(FILE_PATH),
            SearchAction::Open,
        )));
        assert!(result.is_ok(), "queue slot {offset} accepts the command");
    }
    let overflow = tx.try_send(SearchActionCommand::Execute(request(
        2 + MAX_PENDING_ACTION_COMMANDS as u64,
        file_target(FILE_PATH),
        SearchAction::Open,
    )));
    assert!(
        matches!(overflow, Err(TrySendError::Full(_))),
        "a full bounded queue rejects the extra command"
    );
    release_tx.send(()).expect("release the blocked backend");
    let expected_events = MAX_PENDING_ACTION_COMMANDS + 1;
    for offset in 0..expected_events {
        let id = 1 + offset as u64;
        assert_eq!(
            recv_event(&rx),
            finished(id, SearchAction::Open, ActionResult::Done),
            "event {offset} stays in order"
        );
    }
    assert_eq!(state.executed().len(), expected_events);
    tx.send(SearchActionCommand::Shutdown).expect("shutdown");
    wait_closed(&rx);
}

#[test]
fn search_action_error_names_the_worker() {
    assert!(
        SearchActionError::Spawn
            .to_string()
            .contains("search action worker")
    );
}
