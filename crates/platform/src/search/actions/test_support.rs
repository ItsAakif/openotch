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
    msix_records: Mutex<Vec<MsixPackage>>,
    msix_lookup: Mutex<Option<PackageLookup>>,
    msix_resolved: Mutex<Vec<(String, String)>>,
    msix_removed: Mutex<Vec<String>>,
    msix_remove_error: Mutex<Option<String>>,
    msix_progress: Mutex<Vec<Option<u8>>>,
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
            msix_records: Mutex::new(Vec::new()),
            msix_lookup: Mutex::new(None),
            msix_resolved: Mutex::new(Vec::new()),
            msix_removed: Mutex::new(Vec::new()),
            msix_remove_error: Mutex::new(None),
            msix_progress: Mutex::new(Vec::new()),
        })
    }

    pub(super) fn set_msix_records(&self, records: Vec<MsixPackage>) {
        *self.msix_records.lock().expect("fake msix records lock") = records;
    }

    pub(super) fn set_msix_lookup(&self, lookup: Option<PackageLookup>) {
        *self.msix_lookup.lock().expect("fake msix lookup lock") = lookup;
    }

    pub(super) fn set_msix_progress(&self, progress: Vec<Option<u8>>) {
        *self.msix_progress.lock().expect("fake msix progress lock") = progress;
    }

    pub(super) fn set_msix_remove_error(&self, error: Option<&str>) {
        *self.msix_remove_error.lock().expect("fake msix error lock") = error.map(str::to_owned);
    }

    pub(super) fn msix_resolved(&self) -> Vec<(String, String)> {
        self.msix_resolved
            .lock()
            .expect("fake msix resolved lock")
            .clone()
    }

    pub(super) fn msix_removed(&self) -> Vec<String> {
        self.msix_removed
            .lock()
            .expect("fake msix removed lock")
            .clone()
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

impl FakeBackend {
    fn resolve_msix_state(&self, app_id: &AppId, aumid: &str) -> PackageLookup {
        self.state
            .msix_resolved
            .lock()
            .expect("fake msix resolved lock")
            .push((app_id.as_str().to_owned(), aumid.to_owned()));
        if let Some(lookup) = self
            .state
            .msix_lookup
            .lock()
            .expect("fake msix lookup lock")
            .clone()
        {
            return lookup;
        }
        let records = self
            .state
            .msix_records
            .lock()
            .expect("fake msix records lock")
            .clone();
        super::resolve_msix_records(&records, aumid)
    }

    fn remove_msix_state(
        &self,
        full_name: &str,
        progress: &mut dyn FnMut(Option<u8>),
    ) -> Result<(), String> {
        self.state
            .msix_removed
            .lock()
            .expect("fake msix removed lock")
            .push(full_name.to_owned());
        let script = self
            .state
            .msix_progress
            .lock()
            .expect("fake msix progress lock")
            .clone();
        for percent in script {
            progress(percent);
        }
        if let Some(error) = self
            .state
            .msix_remove_error
            .lock()
            .expect("fake msix error lock")
            .clone()
        {
            return Err(error);
        }
        Ok(())
    }
}

impl PackageBackend for FakeBackend {
    fn resolve_msix(&mut self, app_id: &AppId, aumid: &str) -> PackageLookup {
        self.resolve_msix_state(app_id, aumid)
    }

    fn remove_msix(
        &mut self,
        full_name: &str,
        progress: &mut dyn FnMut(Option<u8>),
    ) -> Result<(), String> {
        self.remove_msix_state(full_name, progress)
    }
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

    fn resolve_msix(&self, app_id: &AppId, aumid: &str) -> PackageLookup {
        self.resolve_msix_state(app_id, aumid)
    }

    fn remove_msix(
        &self,
        full_name: &str,
        progress: &mut dyn FnMut(Option<u8>),
    ) -> Result<(), String> {
        self.remove_msix_state(full_name, progress)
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

pub(super) fn msix_package(
    full_name: &str,
    family_name: &str,
    display_name: &str,
    aumid: &str,
) -> MsixPackage {
    MsixPackage {
        full_name: String::from(full_name),
        family_name: String::from(family_name),
        display_name: String::from(display_name),
        aumids: vec![String::from(aumid)],
        framework: false,
        resource: false,
        bundle: false,
        stub: false,
        own: false,
        system: false,
        protected: false,
    }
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
