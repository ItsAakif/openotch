//! Recent files: the top-level Recent shortcuts resolved to existing files.
//!
//! One worker thread (`openotch-recent`) owns COM, Shell link resolution and
//! the bounded icon cache. The Recent folder's `.lnk` files are ranked by
//! their modification time, resolved through `IShellLinkW` and `IPersistFile`,
//! filtered to existing files, deduplicated by target path and capped at eight.
//! Opening runs `ShellExecuteW` on the worker. Nothing here polls, touches the
//! UI thread or panics on a Shell refusal.

#![allow(unsafe_code)]

use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, SyncSender};

use windows::Win32::UI::Shell::FOLDERID_Recent;

use super::taskbar::IconImage;
use super::taskbar::icon_cache::IconCache;
use super::taskbar::icons::{ComGuard, IconSource, RECENT_ICON_PX};
use super::taskbar::shortcut::{is_url, known_folder_path, open_path, resolve_shortcut, unix_secs};

/// Longest recent-file list kept.
pub const MAX_RECENT: usize = 8;
/// Most Recent shortcuts resolved in one scan.
const MAX_RECENT_CANDIDATES: usize = 256;
/// Command queue bound. A full queue means the worker is already busy.
const COMMAND_QUEUE: usize = 8;
/// Event queue bound. Snapshots are replaced, never accumulated.
const EVENT_QUEUE: usize = 4;
/// The deterministic "now" for [`RecentSnapshot::fixture`], 2026-12-06 09:41 UTC.
pub const FIXTURE_NOW_UNIX_SECS: u64 = 1_796_550_060;

/// One recent file in the snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecentEntry {
    /// Display name, normally the target file name.
    pub name: String,
    /// Absolute path of the existing file the shortcut points at.
    pub path: PathBuf,
    /// Unix seconds when the Recent shortcut last changed.
    pub used_unix_secs: u64,
    /// The extracted 64 px icon, when one was resolved.
    pub icon: Option<IconImage>,
}

/// An immutable recent-files snapshot.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecentSnapshot {
    /// Recent files, most recently used first, deduplicated and capped.
    pub entries: Vec<RecentEntry>,
    /// Why recent files could not be read, when they could not.
    pub unavailable: Option<String>,
}

impl RecentSnapshot {
    /// A valid empty list with no failure.
    #[must_use]
    pub fn empty() -> Self {
        Self::default()
    }

    /// The honest unavailable snapshot used when no worker is attached.
    #[must_use]
    pub fn unavailable() -> Self {
        Self::unavailable_reason("Recent files are unavailable in this run")
    }

    /// An honest unavailable snapshot carrying `reason`.
    #[must_use]
    pub fn unavailable_reason(reason: impl Into<String>) -> Self {
        Self {
            entries: Vec::new(),
            unavailable: Some(reason.into()),
        }
    }

    /// Whether the snapshot names no recent file.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The deterministic six-entry fixture shared by scenes and tests.
    ///
    /// It touches no disk, COM or clock; every timestamp is relative to
    /// [`FIXTURE_NOW_UNIX_SECS`] and icons stay `None` so the view draws its
    /// neutral file glyph.
    #[must_use]
    pub fn fixture() -> Self {
        let entries = vec![
            fixture_entry(
                "Project plan.docx",
                r"C:\Openotch\Documents\Project plan.docx",
                FIXTURE_NOW_UNIX_SECS - 20,
            ),
            fixture_entry(
                "Design notes.md",
                r"C:\Openotch\Documents\Design notes.md",
                FIXTURE_NOW_UNIX_SECS - 12 * 60,
            ),
            fixture_entry(
                "Weekly review.pdf",
                r"C:\Openotch\Documents\Weekly review.pdf",
                FIXTURE_NOW_UNIX_SECS - 2 * 3_600,
            ),
            fixture_entry(
                "Budget.xlsx",
                r"C:\Openotch\Documents\Budget.xlsx",
                FIXTURE_NOW_UNIX_SECS - 26 * 3_600,
            ),
            fixture_entry(
                "Screenshot.png",
                r"C:\Openotch\Pictures\Screenshot.png",
                FIXTURE_NOW_UNIX_SECS - 3 * 86_400,
            ),
            fixture_entry(
                "Invoices.csv",
                r"C:\Openotch\Documents\Invoices.csv",
                FIXTURE_NOW_UNIX_SECS - 5 * 86_400,
            ),
        ];
        Self {
            entries,
            unavailable: None,
        }
    }
}

/// One deterministic recent-file fixture row.
fn fixture_entry(name: &str, path: &str, used_unix_secs: u64) -> RecentEntry {
    RecentEntry {
        name: String::from(name),
        path: PathBuf::from(path),
        used_unix_secs,
        icon: None,
    }
}

/// A short request handled on the recent-files worker thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecentCommand {
    /// Re-scan the Recent folder and send a fresh snapshot.
    Refresh,
    /// Open one recent file through the Shell. Success sends no event; a
    /// refusal sends [`RecentEvent::Failed`].
    Open {
        /// Absolute path captured from the snapshot.
        path: PathBuf,
    },
    /// Stop the worker and release COM on its thread.
    Shutdown,
}

/// A message from the recent-files worker back to the shell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecentEvent {
    /// A fresh snapshot, including a valid empty one or an unavailable reason.
    Snapshot(RecentSnapshot),
    /// Opening a recent file failed with a user-facing reason.
    Failed(String),
}

/// Why the recent-files worker could not start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecentError {
    /// The worker thread could not be spawned.
    Thread(String),
}

impl std::fmt::Display for RecentError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Thread(reason) => formatter.write_str(reason),
        }
    }
}

impl std::error::Error for RecentError {}

/// Starts the recent-files worker.
#[derive(Clone, Copy, Debug, Default)]
pub struct RecentService;

impl RecentService {
    /// Start the `openotch-recent` worker and return its command and event channels.
    ///
    /// The worker performs no scan until the first `Refresh` arrives and never
    /// polls on its own. Dropping the command sender stops it after the current
    /// command. Every `Refresh` answers with exactly one snapshot.
    ///
    /// # Errors
    ///
    /// Returns [`RecentError::Thread`] when the worker thread cannot be created.
    pub fn start() -> Result<(SyncSender<RecentCommand>, Receiver<RecentEvent>), RecentError> {
        let (command_tx, command_rx) = mpsc::sync_channel(COMMAND_QUEUE);
        let (event_tx, event_rx) = mpsc::sync_channel(EVENT_QUEUE);
        let spawned = std::thread::Builder::new()
            .name(String::from("openotch-recent"))
            .spawn(move || {
                let backend = RealBackend::new();
                run_worker(command_rx, event_tx, backend);
            });
        if let Err(error) = spawned {
            return Err(RecentError::Thread(format!(
                "the recent-files worker thread could not start: {error}"
            )));
        }
        Ok((command_tx, event_rx))
    }
}

/// The test seam: production uses COM and Shell calls, tests use a fake.
trait RecentBackend {
    /// Scan recent files. `Ok` carries a valid snapshot, including empty.
    fn scan(&mut self) -> Result<RecentSnapshot, String>;
    /// Open one file; `Err` carries a plain failure detail.
    fn open(&mut self, path: &Path) -> Result<(), String>;
}

/// The production backend owning the icon cache; each operation enters a COM
/// apartment on the worker thread and leaves it on return.
struct RealBackend {
    cache: IconCache,
}

impl RealBackend {
    fn new() -> Self {
        Self {
            cache: IconCache::new(),
        }
    }
}

impl RecentBackend for RealBackend {
    fn scan(&mut self) -> Result<RecentSnapshot, String> {
        let _com = ComGuard::new();
        scan_recent(&mut self.cache)
    }

    fn open(&mut self, path: &Path) -> Result<(), String> {
        let _com = ComGuard::new();
        open_path(path)
    }
}

/// The worker loop: refresh, open, or stop when the command channel closes.
fn run_worker<B: RecentBackend>(
    commands: Receiver<RecentCommand>,
    events: SyncSender<RecentEvent>,
    mut backend: B,
) {
    while let Ok(command) = commands.recv() {
        match command {
            RecentCommand::Refresh => {
                let event = match backend.scan() {
                    Ok(snapshot) => RecentEvent::Snapshot(snapshot),
                    Err(reason) => {
                        RecentEvent::Snapshot(RecentSnapshot::unavailable_reason(reason))
                    }
                };
                // A full event queue drops this snapshot; the shell refreshes
                // on the next showing and dropping it never changes OS state.
                let _ = events.try_send(event);
            }
            RecentCommand::Open { path } => {
                if let Err(detail) = backend.open(&path) {
                    let name = path
                        .file_name()
                        .and_then(OsStr::to_str)
                        .unwrap_or("this file");
                    let _ = events.try_send(RecentEvent::Failed(format!(
                        "Windows could not open {name}: {detail}"
                    )));
                }
            }
            RecentCommand::Shutdown => break,
        }
    }
}

/// One Recent folder shortcut ranked by its modification time.
#[derive(Clone, Debug, PartialEq, Eq)]
struct LinkFile {
    lnk: PathBuf,
    used_unix_secs: u64,
}

/// One resolved existing file before dedupe and the cap.
#[derive(Clone, Debug, PartialEq, Eq)]
struct RecentCandidate {
    name: String,
    path: PathBuf,
    used_unix_secs: u64,
}

/// Read the top-level `.lnk` files in the Recent folder.
fn read_recent_links(dir: &Path) -> Result<Vec<LinkFile>, String> {
    let reader = std::fs::read_dir(dir)
        .map_err(|error| format!("Windows could not read recent files: {error}"))?;
    let mut links = Vec::new();
    for entry in reader.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(OsStr::to_str) else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if !metadata.is_file() {
            continue;
        }
        let is_lnk = path
            .extension()
            .and_then(OsStr::to_str)
            .is_some_and(|extension| extension.eq_ignore_ascii_case("lnk"));
        if !is_lnk {
            continue;
        }
        links.push(LinkFile {
            lnk: path,
            used_unix_secs: metadata.modified().map_or(0, unix_secs),
        });
    }
    Ok(links)
}

/// Rank shortcuts newest first, with a stable path tie-break.
fn rank_link_files(links: &mut [LinkFile]) {
    links.sort_by(|left, right| {
        right
            .used_unix_secs
            .cmp(&left.used_unix_secs)
            .then_with(|| {
                left.lnk
                    .to_string_lossy()
                    .to_lowercase()
                    .cmp(&right.lnk.to_string_lossy().to_lowercase())
            })
    });
}

/// Deduplicate by lowercase target path first-wins and cap at [`MAX_RECENT`].
fn finalize_recent(candidates: &[RecentCandidate]) -> Vec<RecentCandidate> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for candidate in candidates {
        if out.len() >= MAX_RECENT {
            break;
        }
        let key = candidate.path.to_string_lossy().to_lowercase();
        if seen.insert(key) {
            out.push(candidate.clone());
        }
    }
    out
}

/// Build the final entries and attach icons through `icons`.
fn attach_recent_icons(
    candidates: &[RecentCandidate],
    mut icons: impl FnMut(&IconSource) -> Option<IconImage>,
) -> Vec<RecentEntry> {
    finalize_recent(candidates)
        .into_iter()
        .map(|candidate| {
            let icon = icons(&IconSource::Path(candidate.path.clone()));
            RecentEntry {
                name: candidate.name,
                path: candidate.path,
                used_unix_secs: candidate.used_unix_secs,
                icon,
            }
        })
        .collect()
}

/// Scan the Recent folder and build the bounded snapshot.
fn scan_recent(cache: &mut IconCache) -> Result<RecentSnapshot, String> {
    let dir = known_folder_path(&FOLDERID_Recent)
        .map_err(|error| format!("Windows could not locate the Recent folder: {error}"))?;
    let mut links = read_recent_links(&dir)?;
    rank_link_files(&mut links);
    let mut candidates = Vec::new();
    for link in links.into_iter().take(MAX_RECENT_CANDIDATES) {
        let Ok(resolved) = resolve_shortcut(&link.lnk) else {
            continue;
        };
        let target_text = resolved.target.trim().trim_matches('"');
        if target_text.is_empty() || is_url(target_text) {
            continue;
        }
        let target = PathBuf::from(target_text);
        let Ok(metadata) = std::fs::metadata(&target) else {
            continue;
        };
        if !metadata.is_file() {
            continue;
        }
        let name = target
            .file_name()
            .and_then(OsStr::to_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .or_else(|| {
                link.lnk
                    .file_stem()
                    .and_then(OsStr::to_str)
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| String::from("Recent file"));
        candidates.push(RecentCandidate {
            name,
            path: target,
            used_unix_secs: link.used_unix_secs,
        });
    }
    let entries = attach_recent_icons(&candidates, |source| {
        cache.icon_sized(source, RECENT_ICON_PX)
    });
    Ok(RecentSnapshot {
        entries,
        unavailable: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::mpsc::RecvTimeoutError;
    use std::time::{Duration, UNIX_EPOCH};

    fn temp_dir(label: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("openotch-recent-{}-{label}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn image(fill: u8) -> IconImage {
        IconImage::new(2, 2, Arc::<[u8]>::from([fill; 16])).expect("2 x 2 RGBA")
    }

    fn link(name: &str, used: u64) -> LinkFile {
        LinkFile {
            lnk: PathBuf::from(format!(r"C:\Openotch\Recent\{name}.lnk")),
            used_unix_secs: used,
        }
    }

    #[test]
    fn unix_secs_handles_epoch_later_and_pre_epoch_times() {
        assert_eq!(unix_secs(UNIX_EPOCH), 0);
        assert_eq!(unix_secs(UNIX_EPOCH + Duration::from_secs(5)), 5);
        let before = UNIX_EPOCH - Duration::from_secs(5);
        assert_eq!(unix_secs(before), 0);
        assert_eq!(unix_secs(UNIX_EPOCH + Duration::from_millis(1_500)), 1);
    }

    #[test]
    fn links_rank_newest_first_with_a_path_tie_break() {
        let mut links = vec![link("b", 10), link("a", 10), link("c", 25)];
        rank_link_files(&mut links);
        let order: Vec<String> = links
            .iter()
            .map(|link| {
                link.lnk
                    .file_stem()
                    .expect("fixture link has a stem")
                    .to_string_lossy()
                    .to_string()
            })
            .collect();
        assert_eq!(order, vec!["c", "a", "b"]);
    }

    #[test]
    fn finalize_dedupes_by_lowercase_target_and_caps_at_eight() {
        let mut candidates: Vec<RecentCandidate> = vec![
            RecentCandidate {
                name: String::from("First"),
                path: PathBuf::from(r"C:\Openotch\Docs\Plan.pdf"),
                used_unix_secs: 100,
            },
            RecentCandidate {
                name: String::from("Second"),
                path: PathBuf::from(r"C:\Openotch\Docs\Plan.pdf"),
                used_unix_secs: 99,
            },
        ];
        for index in 0..10 {
            candidates.push(RecentCandidate {
                name: format!("File {index}"),
                path: PathBuf::from(format!(r"C:\Openotch\Docs\File {index}.txt")),
                used_unix_secs: 90 - index,
            });
        }
        let finalized = finalize_recent(&candidates);
        assert_eq!(finalized.len(), MAX_RECENT);
        assert_eq!(finalized[0].name, "First");
        assert_eq!(
            finalized
                .iter()
                .filter(|candidate| candidate.path.to_string_lossy().to_lowercase()
                    == r"c:\openotch\docs\plan.pdf")
                .count(),
            1
        );
        let mut calls = 0usize;
        let entries = attach_recent_icons(&finalized, |_| {
            calls += 1;
            Some(image(calls as u8))
        });
        assert_eq!(calls, MAX_RECENT);
        assert!(entries.iter().all(|entry| entry.icon.is_some()));
    }

    #[test]
    fn read_recent_links_reports_missing_folder_and_empty_folder_honestly() {
        let missing = temp_dir("missing");
        let error = read_recent_links(&missing).expect_err("missing Recent folder is an error");
        assert!(error.contains("recent files"), "{error}");

        let empty = temp_dir("empty");
        std::fs::create_dir_all(&empty).expect("fixture dir");
        let links = read_recent_links(&empty).expect("an empty folder is valid");
        assert!(links.is_empty());
        let _ = std::fs::remove_dir_all(&empty);
    }

    #[test]
    fn read_recent_links_keeps_only_top_level_lnk_files() {
        let dir = temp_dir("links");
        let nested = dir.join("Nested");
        std::fs::create_dir_all(&nested).expect("fixture dirs");
        std::fs::write(dir.join("Alpha.lnk"), b"x").expect("fixture file");
        std::fs::write(dir.join(".hidden.lnk"), b"x").expect("fixture file");
        std::fs::write(dir.join("notes.txt"), b"x").expect("fixture file");
        std::fs::write(nested.join("Deep.lnk"), b"x").expect("fixture file");
        let links = read_recent_links(&dir).expect("fixture folder");
        assert_eq!(links.len(), 1);
        assert_eq!(
            links[0].lnk.file_name().and_then(OsStr::to_str),
            Some("Alpha.lnk")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fixture_is_six_newest_first_entries_at_the_fixed_time() {
        let first = RecentSnapshot::fixture();
        let second = RecentSnapshot::fixture();
        assert_eq!(first, second);
        assert_eq!(first.entries.len(), 6);
        assert!(first.unavailable.is_none());
        assert!(first.entries.iter().all(|entry| entry.icon.is_none()));
        assert!(
            first
                .entries
                .windows(2)
                .all(|pair| pair[0].used_unix_secs > pair[1].used_unix_secs)
        );
        assert_eq!(first.entries[0].used_unix_secs, FIXTURE_NOW_UNIX_SECS - 20);
        assert_eq!(RecentSnapshot::empty().entries.len(), 0);
        assert!(RecentSnapshot::empty().unavailable.is_none());
        assert!(RecentSnapshot::unavailable().unavailable.is_some());
    }

    struct FakeBackend {
        scan: Result<RecentSnapshot, String>,
        open: Result<(), String>,
        opened: mpsc::Sender<PathBuf>,
    }

    impl RecentBackend for FakeBackend {
        fn scan(&mut self) -> Result<RecentSnapshot, String> {
            self.scan.clone()
        }

        fn open(&mut self, path: &Path) -> Result<(), String> {
            let _ = self.opened.send(path.to_path_buf());
            self.open.clone()
        }
    }

    fn spawn_fake_worker(
        scan: Result<RecentSnapshot, String>,
        open: Result<(), String>,
    ) -> (
        SyncSender<RecentCommand>,
        Receiver<RecentEvent>,
        Receiver<PathBuf>,
        std::thread::JoinHandle<()>,
    ) {
        let (command_tx, command_rx) = mpsc::sync_channel(4);
        let (event_tx, event_rx) = mpsc::sync_channel(4);
        let (opened_tx, opened_rx) = mpsc::channel();
        let backend = FakeBackend {
            scan,
            open,
            opened: opened_tx,
        };
        let handle = std::thread::spawn(move || run_worker(command_rx, event_tx, backend));
        (command_tx, event_rx, opened_rx, handle)
    }

    #[test]
    fn worker_refresh_sends_snapshots_including_empty_and_unavailable() {
        let snapshot = RecentSnapshot::fixture();
        let (tx, rx, _opened, handle) = spawn_fake_worker(Ok(snapshot.clone()), Ok(()));
        tx.send(RecentCommand::Refresh).expect("send refresh");
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).expect("snapshot"),
            RecentEvent::Snapshot(snapshot)
        );
        tx.send(RecentCommand::Shutdown).expect("shutdown");
        handle.join().expect("worker exits");

        let (tx, rx, _opened, handle) = spawn_fake_worker(Ok(RecentSnapshot::empty()), Ok(()));
        tx.send(RecentCommand::Refresh).expect("send refresh");
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2))
                .expect("empty snapshot"),
            RecentEvent::Snapshot(RecentSnapshot::empty())
        );
        tx.send(RecentCommand::Shutdown).expect("shutdown");
        handle.join().expect("worker exits");

        let (tx, rx, _opened, handle) =
            spawn_fake_worker(Err(String::from("Recent folder missing")), Ok(()));
        tx.send(RecentCommand::Refresh).expect("send refresh");
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2))
                .expect("unavailable"),
            RecentEvent::Snapshot(RecentSnapshot::unavailable_reason("Recent folder missing"))
        );
        tx.send(RecentCommand::Shutdown).expect("shutdown");
        handle.join().expect("worker exits");
    }

    #[test]
    fn worker_open_is_silent_on_success_and_fails_loudly() {
        let path = PathBuf::from(r"C:\Openotch\Documents\Plan.pdf");
        let (tx, rx, opened, handle) = spawn_fake_worker(Ok(RecentSnapshot::empty()), Ok(()));
        tx.send(RecentCommand::Open { path: path.clone() })
            .expect("send open");
        assert_eq!(
            opened
                .recv_timeout(Duration::from_secs(2))
                .expect("open seen"),
            path
        );
        assert!(
            matches!(
                rx.recv_timeout(Duration::from_millis(50)),
                Err(RecvTimeoutError::Timeout)
            ),
            "a successful open sends no event"
        );
        tx.send(RecentCommand::Shutdown).expect("shutdown");
        handle.join().expect("worker exits");

        let (tx, rx, _opened, handle) =
            spawn_fake_worker(Ok(RecentSnapshot::empty()), Err(String::from("refused")));
        tx.send(RecentCommand::Open { path }).expect("send open");
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).expect("failure"),
            RecentEvent::Failed(String::from("Windows could not open Plan.pdf: refused"))
        );
        tx.send(RecentCommand::Shutdown).expect("shutdown");
        handle.join().expect("worker exits");
    }

    #[test]
    fn dropping_the_command_sender_stops_the_worker() {
        let (tx, _rx, _opened, handle) = spawn_fake_worker(Ok(RecentSnapshot::empty()), Ok(()));
        drop(tx);
        handle.join().expect("worker stops on channel close");
    }

    #[test]
    fn recent_error_names_the_worker() {
        assert!(
            RecentError::Thread(String::from("thread failed"))
                .to_string()
                .contains("thread")
        );
    }
}
