use std::path::{Path, PathBuf};
use std::sync::mpsc::TrySendError;
use std::time::Duration;

use super::test_support::*;
use super::*;

fn entry(
    key: &str,
    install_location: Option<&str>,
    uninstall_string: Option<&str>,
    display_icon: Option<&str>,
) -> UninstallEntry {
    UninstallEntry {
        registry_key: String::from(key),
        display_name: String::from("Fixture App"),
        install_location: install_location.map(str::to_owned),
        uninstall_string: uninstall_string.map(str::to_owned),
        display_icon: display_icon.map(str::to_owned),
    }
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
            "HKLM\\Software\\Broad",
            Some(r"C:\Openotch"),
            Some(r"C:\Openotch\Broad\unins.exe"),
            None,
        ),
        entry(
            "HKLM\\Software\\DualA",
            Some(r"C:\Openotch\Dual\App"),
            Some(r"C:\Openotch\Dual\unins-a.exe"),
            None,
        ),
        entry(
            "HKLM\\Software\\DualB",
            None,
            Some(r"C:\Openotch\Dual\unins-b.exe"),
            Some(r"C:\Openotch\Dual\App\Dual.exe,0"),
        ),
        entry(
            "HKLM\\Software\\NoCommand",
            Some(r"C:\Openotch\NoCommand"),
            None,
            None,
        ),
        entry(
            "HKLM\\Software\\UnsafeRel",
            Some(r"C:\Openotch\UnsafeRel"),
            Some("unins000.exe /S"),
            None,
        ),
        entry(
            "HKLM\\Software\\UnsafeTraversal",
            Some(r"C:\Openotch\UnsafeTraversal"),
            Some(r"C:\Openotch\UnsafeTraversal\..\evil.exe"),
            None,
        ),
        entry(
            "HKLM\\Software\\IconTool",
            None,
            Some(r"C:\Openotch\Tools\unins.exe /S"),
            Some(r#""C:\Openotch\Tools\Probe.exe",0"#),
        ),
    ]
}

#[test]
fn uninstall_requires_exact_conservative_match_and_reports_two_step_capability() {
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
    let expected = PlannedAction::Uninstall {
        program: PathBuf::from(r"C:\Openotch\Apps\Aurora Notes\unins000.exe"),
        arguments: String::from("/SILENT"),
        registry_key: String::from(
            r"HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\Aurora",
        ),
    };
    assert_eq!(aurora, expected);

    let capability = action_capability(
        &exe_target(r"C:\Openotch\Apps\Aurora Notes\AuroraNotes.exe"),
        SearchAction::Uninstall,
        &backend,
    );
    assert!(capability.enabled);
    assert!(capability.two_step, "uninstall needs two-press confirm");
    assert!(capability.reason.is_none());
    let open_capability = action_capability(
        &exe_target(r"C:\Openotch\Apps\Aurora Notes\AuroraNotes.exe"),
        SearchAction::Open,
        &backend,
    );
    assert!(open_capability.enabled);
    assert!(!open_capability.two_step);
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
        PlannedAction::Uninstall {
            program: PathBuf::from(r"C:\Openotch\Tools\unins.exe"),
            arguments: String::from("/S"),
            registry_key: String::from(r"HKLM\Software\IconTool"),
        }
    );

    let prefix_trap = unavailable_reason(plan_action(
        &exe_target(r"C:\Openotch\Apps\Aurora Notes 2\Aurora.exe"),
        SearchAction::Uninstall,
        &backend,
    ));
    assert!(
        prefix_trap.contains("No registered uninstall"),
        "{prefix_trap}"
    );
    let unmatched = action_capability(
        &exe_target(r"C:\Openotch\Apps\Unregistered\App.exe"),
        SearchAction::Uninstall,
        &backend,
    );
    assert!(!unmatched.enabled);
    assert!(!unmatched.two_step);
    assert!(
        unmatched
            .reason
            .as_deref()
            .is_some_and(|reason| reason.contains("No registered uninstall")),
        "{unmatched:?}"
    );
    let ambiguous = unavailable_reason(plan_action(
        &exe_target(r"C:\Openotch\Dual\App\Dual.exe"),
        SearchAction::Uninstall,
        &backend,
    ));
    assert!(ambiguous.contains("More than one"), "{ambiguous}");
    let no_command = unavailable_reason(plan_action(
        &exe_target(r"C:\Openotch\NoCommand\App.exe"),
        SearchAction::Uninstall,
        &backend,
    ));
    assert!(no_command.contains("no uninstall command"), "{no_command}");
    for target in [
        r"C:\Openotch\UnsafeRel\App.exe",
        r"C:\Openotch\UnsafeTraversal\App.exe",
    ] {
        let reason = unavailable_reason(plan_action(
            &exe_target(target),
            SearchAction::Uninstall,
            &backend,
        ));
        assert!(reason.contains("no safe uninstall executable"), "{reason}");
    }
    let unresolved = unavailable_reason(plan_action(
        &shortcut_target(r"C:\Openotch\Shortcuts\Unknown.lnk"),
        SearchAction::Uninstall,
        &backend,
    ));
    assert!(unresolved.contains("resolve"), "{unresolved}");
    let packaged = unavailable_reason(plan_action(
        &aumid_target("Openotch.Synthetic.CobaltMail!App"),
        SearchAction::Uninstall,
        &backend,
    ));
    assert!(packaged.contains("No registered uninstall"), "{packaged}");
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
        finished(1, SearchAction::Uninstall, ActionResult::Done)
    );
    assert_eq!(state.executed(), vec![expected]);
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
