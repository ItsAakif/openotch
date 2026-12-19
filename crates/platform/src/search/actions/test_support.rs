//! Shared fake backend and request helpers for the action test modules.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::*;
use crate::search::types::{ActionTarget, AppId};

pub(super) const EXE_PATH: &str = r"C:\Openotch\Apps\Aurora Notes.exe";
pub(super) const FILE_PATH: &str = r"C:\Openotch\Docs\Plan.txt";
pub(super) const FOLDER_PATH: &str = r"C:\Openotch\Pictures\Screenshots";
pub(super) const SHORTCUT_PATH: &str = r"C:\Openotch\Shortcuts\Drift Music.lnk";

fn path_key(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', "\\")
        .to_ascii_lowercase()
}

pub(super) struct Blocker {
    started: mpsc::Sender<()>,
    release: Receiver<()>,
}

pub(super) struct FakeState {
    existing: Mutex<BTreeSet<String>>,
    shortcuts: Mutex<BTreeMap<String, PathBuf>>,
    entries: Mutex<Vec<UninstallEntry>>,
    installed_msi: Mutex<BTreeSet<String>>,
    msi_queries: Mutex<Vec<String>>,
    entry_reads: AtomicUsize,
    shortcut_reads: AtomicUsize,
    executed: Mutex<Vec<PlannedAction>>,
    failure: Mutex<Option<String>>,
    blocker: Mutex<Option<Blocker>>,
}

impl FakeState {
    pub(super) fn new() -> Arc<Self> {
        Arc::new(Self {
            existing: Mutex::new(BTreeSet::new()),
            shortcuts: Mutex::new(BTreeMap::new()),
            entries: Mutex::new(Vec::new()),
            installed_msi: Mutex::new(BTreeSet::new()),
            msi_queries: Mutex::new(Vec::new()),
            entry_reads: AtomicUsize::new(0),
            shortcut_reads: AtomicUsize::new(0),
            executed: Mutex::new(Vec::new()),
            failure: Mutex::new(None),
            blocker: Mutex::new(None),
        })
    }

    pub(super) fn add_existing(&self, path: &str) {
        self.existing
            .lock()
            .expect("fake existing lock")
            .insert(path_key(Path::new(path)));
    }

    pub(super) fn add_shortcut(&self, lnk: &str, target: &str) {
        self.add_existing(lnk);
        self.shortcuts
            .lock()
            .expect("fake shortcuts lock")
            .insert(path_key(Path::new(lnk)), PathBuf::from(target));
    }

    pub(super) fn set_entries(&self, entries: Vec<UninstallEntry>) {
        *self.entries.lock().expect("fake entries lock") = entries;
    }

    pub(super) fn set_msi_installed(&self, product_code: &str) {
        self.installed_msi
            .lock()
            .expect("fake msi lock")
            .insert(product_code.to_ascii_uppercase());
    }

    pub(super) fn msi_queries(&self) -> Vec<String> {
        self.msi_queries
            .lock()
            .expect("fake msi queries lock")
            .clone()
    }

    pub(super) fn entry_reads(&self) -> usize {
        self.entry_reads.load(Ordering::SeqCst)
    }

    pub(super) fn shortcut_reads(&self) -> usize {
        self.shortcut_reads.load(Ordering::SeqCst)
    }

    pub(super) fn set_failure(&self, detail: &str) {
        *self.failure.lock().expect("fake failure lock") = Some(detail.to_owned());
    }

    pub(super) fn clear_failure(&self) {
        *self.failure.lock().expect("fake failure lock") = None;
    }

    pub(super) fn block(&self) -> (Receiver<()>, mpsc::Sender<()>) {
        let (started_tx, started_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        *self.blocker.lock().expect("fake blocker lock") = Some(Blocker {
            started: started_tx,
            release: release_rx,
        });
        (started_rx, release_tx)
    }

    pub(super) fn executed(&self) -> Vec<PlannedAction> {
        self.executed.lock().expect("fake executed lock").clone()
    }
}

#[derive(Clone)]
pub(super) struct FakeBackend {
    state: Arc<FakeState>,
}

impl ActionBackend for FakeBackend {
    fn path_exists(&self, path: &Path) -> bool {
        self.state
            .existing
            .lock()
            .expect("fake existing lock")
            .contains(&path_key(path))
    }

    fn resolve_shortcut_target(&self, path: &Path) -> Option<PathBuf> {
        self.state.shortcut_reads.fetch_add(1, Ordering::SeqCst);
        self.state
            .shortcuts
            .lock()
            .expect("fake shortcuts lock")
            .get(&path_key(path))
            .cloned()
    }

    fn uninstall_entries(&self) -> Vec<UninstallEntry> {
        self.state.entry_reads.fetch_add(1, Ordering::SeqCst);
        self.state
            .entries
            .lock()
            .expect("fake entries lock")
            .clone()
    }

    fn msi_product_installed(&self, product_code: &str) -> bool {
        let code = product_code.to_ascii_uppercase();
        self.state
            .msi_queries
            .lock()
            .expect("fake msi queries lock")
            .push(code.clone());
        self.state
            .installed_msi
            .lock()
            .expect("fake msi lock")
            .contains(&code)
    }

    fn execute(&mut self, plan: &PlannedAction) -> Result<(), String> {
        let blocker = self.state.blocker.lock().expect("fake blocker lock").take();
        if let Some(blocker) = blocker {
            let _ = blocker.started.send(());
            let _ = blocker.release.recv_timeout(Duration::from_secs(5));
        }
        let failure = self
            .state
            .failure
            .lock()
            .expect("fake failure lock")
            .clone();
        if let Some(detail) = failure {
            return Err(detail);
        }
        self.state
            .executed
            .lock()
            .expect("fake executed lock")
            .push(plan.clone());
        Ok(())
    }
}

pub(super) fn fake() -> (Arc<FakeState>, FakeBackend) {
    let state = FakeState::new();
    let backend = FakeBackend {
        state: Arc::clone(&state),
    };
    (state, backend)
}

pub(super) fn fixture_entry(
    registry_key: &str,
    install_location: Option<&str>,
    uninstall_string: Option<&str>,
    display_icon: Option<&str>,
) -> UninstallEntry {
    UninstallEntry {
        registry_key: String::from(registry_key),
        display_name: String::from("Fixture App"),
        install_location: install_location.map(str::to_owned),
        uninstall_string: uninstall_string.map(str::to_owned),
        display_icon: display_icon.map(str::to_owned),
        system_component: false,
        parent_key_name: None,
        no_remove: false,
        release_type: None,
        parent_display_name: None,
        windows_installer: false,
        product_code: None,
    }
}

pub(super) fn app_target(launcher: CatalogLauncher) -> ActionTarget {
    ActionTarget::App {
        id: AppId::new("openotch.test.app"),
        name: String::from("Aurora Notes"),
        launcher,
    }
}

pub(super) fn exe_target(path: &str) -> ActionTarget {
    app_target(CatalogLauncher::Exe(PathBuf::from(path)))
}

pub(super) fn shortcut_target(path: &str) -> ActionTarget {
    app_target(CatalogLauncher::Shortcut(PathBuf::from(path)))
}

pub(super) fn aumid_target(aumid: &str) -> ActionTarget {
    app_target(CatalogLauncher::Aumid(String::from(aumid)))
}

pub(super) fn file_target(path: &str) -> ActionTarget {
    ActionTarget::File {
        path: String::from(path),
    }
}

pub(super) fn folder_target(path: &str) -> ActionTarget {
    ActionTarget::Folder {
        path: String::from(path),
    }
}

pub(super) fn bookmark_target(url: &str) -> ActionTarget {
    ActionTarget::Bookmark {
        url: String::from(url),
    }
}

pub(super) fn web_target(query: &str) -> ActionTarget {
    ActionTarget::Web {
        query: String::from(query),
    }
}

pub(super) fn setting_target() -> ActionTarget {
    ActionTarget::Setting {
        page: String::from("search"),
        row: String::from("hypersearch"),
    }
}

pub(super) fn request(id: u64, target: ActionTarget, action: SearchAction) -> SearchActionRequest {
    SearchActionRequest {
        id: ActionId(id),
        target,
        action,
    }
}

pub(super) fn finished(id: u64, action: SearchAction, result: ActionResult) -> SearchActionEvent {
    SearchActionEvent::Finished {
        id: ActionId(id),
        action,
        result,
    }
}

pub(super) fn spawn(
    state: &Arc<FakeState>,
) -> (SyncSender<SearchActionCommand>, Receiver<SearchActionEvent>) {
    SearchActionService::start_with(Box::new(FakeBackend {
        state: Arc::clone(state),
    }))
    .expect("fake action worker starts")
}

pub(super) fn recv_event(rx: &Receiver<SearchActionEvent>) -> SearchActionEvent {
    rx.recv_timeout(Duration::from_secs(5))
        .expect("action event within timeout")
}

pub(super) fn wait_closed(rx: &Receiver<SearchActionEvent>) {
    assert!(
        matches!(
            rx.recv_timeout(Duration::from_secs(5)),
            Err(RecvTimeoutError::Disconnected)
        ),
        "the worker exits and drops its event sender"
    );
}

pub(super) fn unavailable_reason(result: Result<PlannedAction, ActionResult>) -> String {
    match result {
        Err(ActionResult::Unavailable(reason)) => reason,
        other => panic!("expected Unavailable, got {other:?}"),
    }
}
