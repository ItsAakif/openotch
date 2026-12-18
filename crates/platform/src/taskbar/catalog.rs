//! Installed-app catalog: Start Menu shortcuts and packaged apps.
//!
//! One worker thread (`openotch-catalog`) owns COM, Shell link resolution,
//! packaged-app enumeration and the bounded icon cache. The UI thread sends
//! refresh/launch commands and receives immutable snapshots or an honest
//! failure message. Nothing here enumerates on the UI thread, polls on its own
//! or panics on a Shell refusal.

#![allow(unsafe_code)]

use std::collections::HashSet;
use std::ffi::{OsStr, c_void};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::time::SystemTime;

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, IBindCtx};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    AO_NONE, ApplicationActivationManager, BHID_SFObject, FOLDERID_AppsFolder,
    FOLDERID_CommonPrograms, FOLDERID_Programs, IApplicationActivationManager, IEnumIDList,
    IShellFolder, IShellItem, IShellItem2, KNOWN_FOLDER_FLAG, SHCONTF_FOLDERS, SHCONTF_NONFOLDERS,
    SHCreateItemWithParent, SHGetDesktopFolder, SHGetKnownFolderIDList, SHGetKnownFolderItem,
    SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
};
use windows::core::{IUnknown, PCWSTR};

use super::icon_cache::IconCache;
use super::icons::{ComGuard, ICON_CATALOG_SIZE, IconSource, free_shell_string};
use super::shortcut::{
    ResolvedShortcut, free_pidl, is_url, known_folder_path, open_path, resolve_shortcut, unix_secs,
    wide,
};
use super::{AppId, IconImage};

/// Longest catalog sent to the shell after dedupe and sorting.
pub const MAX_CATALOG: usize = 160;
/// Deepest Start Menu subfolder walked, with the Programs root at depth 0.
const MAX_SCAN_DEPTH: usize = 4;
/// Most files visited across the Start Menu folders in one scan.
const MAX_SCAN_FILES: usize = 4096;
/// Most AppsFolder children inspected in one scan.
const MAX_APPS_FOLDER_ITEMS: usize = 2048;
/// Command queue bound. A full queue means the worker is already busy.
const COMMAND_QUEUE: usize = 8;
/// Event queue bound. Snapshots are replaced, never accumulated.
const EVENT_QUEUE: usize = 4;

/// How one catalog entry is launched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CatalogLauncher {
    /// A packaged app activated by its AppUserModelID.
    Aumid(String),
    /// A `.lnk` shortcut opened directly so its arguments survive.
    Shortcut(PathBuf),
    /// A resolved executable opened without extra arguments.
    Exe(PathBuf),
}

/// One installed app in the catalog snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogEntry {
    /// Stable identity, matching the running-app roster when both exist.
    pub id: AppId,
    /// Human-readable display name.
    pub name: String,
    /// Unix seconds when the Start Menu shortcut was created or modified;
    /// `0` for packaged apps and unknown times.
    pub installed_at: u64,
    /// The action that launches this entry.
    pub launcher: CatalogLauncher,
    /// The extracted 64 px catalog icon, when one was resolved.
    pub icon: Option<IconImage>,
}

/// An immutable installed-app snapshot.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CatalogSnapshot {
    /// Entries in case-insensitive name order, deduplicated by id.
    pub entries: Vec<CatalogEntry>,
    /// Why the catalog could not be read, when it could not.
    pub unavailable: Option<String>,
}

impl CatalogSnapshot {
    /// A valid empty catalog with no failure.
    #[must_use]
    pub fn empty() -> Self {
        Self::default()
    }

    /// An honest unavailable snapshot carrying `reason`.
    #[must_use]
    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self {
            entries: Vec::new(),
            unavailable: Some(reason.into()),
        }
    }

    /// Whether the snapshot names no entry.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// A short request handled on the catalog worker thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CatalogCommand {
    /// Re-scan the Start Menu and AppsFolder and send a fresh snapshot.
    Refresh,
    /// Launch one catalog entry. Success sends no event; a refusal sends
    /// [`CatalogEvent::Failed`].
    Launch {
        /// The entry name used in a failure notice.
        name: String,
        /// The launcher captured from the snapshot.
        launcher: CatalogLauncher,
    },
    /// Stop the worker and release COM on its thread.
    Shutdown,
}

/// A message from the catalog worker back to the shell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CatalogEvent {
    /// A fresh snapshot, including a valid empty one or an unavailable reason.
    Snapshot(CatalogSnapshot),
    /// A launch failed with a user-facing reason.
    Failed(String),
}

/// Why the catalog worker could not start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CatalogError {
    /// The worker thread could not be spawned.
    Thread(String),
}

impl std::fmt::Display for CatalogError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Thread(reason) => formatter.write_str(reason),
        }
    }
}

impl std::error::Error for CatalogError {}

/// Starts the installed-app catalog worker.
#[derive(Clone, Copy, Debug, Default)]
pub struct CatalogService;

impl CatalogService {
    /// Start the `openotch-catalog` worker and return its command and event channels.
    ///
    /// The worker performs no scan until the first `Refresh` arrives and never
    /// polls on its own. Dropping the command sender stops it after the current
    /// command. Every `Refresh` answers with exactly one snapshot; a successful
    /// `Launch` sends no event.
    ///
    /// # Errors
    ///
    /// Returns [`CatalogError::Thread`] when the worker thread cannot be created.
    pub fn start() -> Result<(SyncSender<CatalogCommand>, Receiver<CatalogEvent>), CatalogError> {
        let (command_tx, command_rx) = mpsc::sync_channel(COMMAND_QUEUE);
        let (event_tx, event_rx) = mpsc::sync_channel(EVENT_QUEUE);
        let spawned = std::thread::Builder::new()
            .name(String::from("openotch-catalog"))
            .spawn(move || {
                let backend = RealBackend::new();
                run_worker(command_rx, event_tx, backend);
            });
        if let Err(error) = spawned {
            return Err(CatalogError::Thread(format!(
                "the catalog worker thread could not start: {error}"
            )));
        }
        Ok((command_tx, event_rx))
    }
}

/// The test seam: production uses COM and Shell calls, tests use a fake.
trait CatalogBackend {
    /// Scan the installed apps. `Ok` carries a valid snapshot, including empty.
    fn scan(&mut self) -> Result<CatalogSnapshot, String>;
    /// Launch one entry; `Err` carries a plain failure detail.
    fn launch(&mut self, name: &str, launcher: &CatalogLauncher) -> Result<(), String>;
}

/// The production backend owning the icon cache; each operation enters a COM
/// apartment on the worker thread and leaves it on return, like the app roster.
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

impl CatalogBackend for RealBackend {
    fn scan(&mut self) -> Result<CatalogSnapshot, String> {
        let _com = ComGuard::new();
        let mut raw = Vec::new();
        let mut errors = Vec::new();
        match scan_start_menu() {
            Ok(entries) => raw.extend(entries),
            Err(reason) => errors.push(reason),
        }
        match scan_apps_folder() {
            Ok(entries) => raw.extend(entries),
            Err(reason) => errors.push(reason),
        }
        if raw.is_empty() && !errors.is_empty() {
            return Err(errors.join("; "));
        }
        let cache = &mut self.cache;
        let entries = assemble(raw, |source| cache.icon_sized(source, ICON_CATALOG_SIZE));
        Ok(CatalogSnapshot {
            entries,
            unavailable: None,
        })
    }

    fn launch(&mut self, _name: &str, launcher: &CatalogLauncher) -> Result<(), String> {
        launch_launcher(launcher)
    }
}

/// Launch one catalog entry on the calling worker thread.
///
/// Enters a COM apartment, activates AUMID-packaged apps through the
/// activation manager and opens shortcuts or executables with
/// `ShellExecuteW`. Returns a plain failure detail; callers wrap it in an
/// honest notice. Never call this from the UI thread.
pub(crate) fn launch_launcher(launcher: &CatalogLauncher) -> Result<(), String> {
    let _com = ComGuard::new();
    match launcher {
        CatalogLauncher::Aumid(aumid) => activate_aumid(aumid),
        CatalogLauncher::Shortcut(path) | CatalogLauncher::Exe(path) => open_path(path),
    }
}

/// The worker loop: refresh, launch, or stop when the command channel closes.
fn run_worker<B: CatalogBackend>(
    commands: Receiver<CatalogCommand>,
    events: SyncSender<CatalogEvent>,
    mut backend: B,
) {
    while let Ok(command) = commands.recv() {
        match command {
            CatalogCommand::Refresh => {
                let event = match backend.scan() {
                    Ok(snapshot) => CatalogEvent::Snapshot(snapshot),
                    Err(reason) => CatalogEvent::Snapshot(CatalogSnapshot::unavailable(reason)),
                };
                // A full event queue drops this snapshot; the shell refreshes
                // on the next showing and dropping it never changes OS state.
                let _ = events.try_send(event);
            }
            CatalogCommand::Launch { name, launcher } => {
                if let Err(detail) = backend.launch(&name, &launcher) {
                    let _ = events.try_send(CatalogEvent::Failed(format!(
                        "Windows could not open {name}: {detail}"
                    )));
                }
            }
            CatalogCommand::Shutdown => break,
        }
    }
}

/// One entry before dedupe, sorting, truncation and icon attachment.
struct RawCatalogEntry {
    entry: CatalogEntry,
    icon_source: IconSource,
}

/// What one shortcut resolves to for the catalog.
struct ShortcutPlan {
    id: AppId,
    launcher: CatalogLauncher,
    icon_source: IconSource,
}

/// Deduplicate, sort, cap and attach an icon to every kept catalog entry.
///
/// Icons are extracted on the catalog worker thread for each unique entry up to
/// [`MAX_CATALOG`]; a refused or missing icon leaves that entry's `icon` as
/// `None` so the view draws its neutral fallback.
fn assemble(
    raw: Vec<RawCatalogEntry>,
    mut icons: impl FnMut(&IconSource) -> Option<IconImage>,
) -> Vec<CatalogEntry> {
    let mut seen: HashSet<AppId> = HashSet::with_capacity(raw.len());
    let mut unique: Vec<RawCatalogEntry> = Vec::with_capacity(raw.len());
    for item in raw {
        if seen.insert(item.entry.id.clone()) {
            unique.push(item);
        }
    }
    unique.sort_by_cached_key(|item| {
        (
            item.entry.name.to_lowercase(),
            item.entry.id.as_str().to_owned(),
        )
    });
    unique.truncate(MAX_CATALOG);
    unique
        .into_iter()
        .map(|item| {
            let mut entry = item.entry;
            entry.icon = icons(&item.icon_source);
            entry
        })
        .collect()
}

/// Enumerate both Start Menu folders and resolve each shortcut.
fn scan_start_menu() -> Result<Vec<RawCatalogEntry>, String> {
    let mut roots = Vec::new();
    let mut opened = 0usize;
    let mut last_error: Option<String> = None;
    for folder in [&FOLDERID_Programs, &FOLDERID_CommonPrograms] {
        match known_folder_path(folder) {
            Ok(root) => match std::fs::read_dir(&root) {
                Ok(_) => {
                    roots.push(root);
                    opened += 1;
                }
                Err(error) => {
                    last_error = Some(format!(
                        "Windows could not read a Start Menu folder: {error}"
                    ));
                }
            },
            Err(error) => last_error = Some(error),
        }
    }
    if opened == 0 {
        return Err(last_error
            .unwrap_or_else(|| String::from("Windows could not locate the Start Menu folders")));
    }
    let mut files = Vec::new();
    let mut files_seen = 0usize;
    for root in &roots {
        walk_lnks(root, 0, &mut files_seen, &mut files);
    }
    let mut entries = Vec::new();
    for lnk in files {
        if let Some(raw) = resolve_lnk_entry(&lnk) {
            entries.push(raw);
        }
    }
    Ok(entries)
}

/// Walk one Start Menu folder recursively with depth and file bounds.
fn walk_lnks(root: &Path, depth: usize, files_seen: &mut usize, out: &mut Vec<PathBuf>) {
    if depth > MAX_SCAN_DEPTH || *files_seen >= MAX_SCAN_FILES {
        return;
    }
    let Ok(reader) = std::fs::read_dir(root) else {
        return;
    };
    let mut paths: Vec<PathBuf> = reader
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .collect();
    paths.sort_by_key(|path| {
        path.file_name()
            .map(|name| name.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    });
    for path in paths {
        if *files_seen >= MAX_SCAN_FILES {
            break;
        }
        let Ok(link_meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if link_meta.file_type().is_symlink() {
            continue;
        }
        let Some(name) = path.file_name().and_then(OsStr::to_str) else {
            continue;
        };
        if name.starts_with('.') || name.eq_ignore_ascii_case("desktop.ini") {
            continue;
        }
        if link_meta.is_dir() {
            if depth < MAX_SCAN_DEPTH {
                walk_lnks(&path, depth + 1, files_seen, out);
            }
            continue;
        }
        if !link_meta.is_file() {
            continue;
        }
        *files_seen += 1;
        let is_lnk = path
            .extension()
            .and_then(OsStr::to_str)
            .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"));
        if is_lnk {
            out.push(path);
        }
    }
}

/// Resolve one Start Menu shortcut into a raw catalog entry.
fn resolve_lnk_entry(path: &Path) -> Option<RawCatalogEntry> {
    let name = path.file_stem().and_then(OsStr::to_str)?.trim().to_owned();
    if name.is_empty() || is_noise_name(&name) {
        return None;
    }
    let installed_at = lnk_installed_at(path);
    let resolved = resolve_shortcut(path).ok();
    let plan = classify_shortcut(path, resolved.as_ref())?;
    Some(RawCatalogEntry {
        entry: CatalogEntry {
            id: plan.id,
            name,
            installed_at,
            launcher: plan.launcher,
            icon: None,
        },
        icon_source: plan.icon_source,
    })
}

/// The shortcut's created time, falling back to its modified time.
fn lnk_installed_at(path: &Path) -> u64 {
    let Ok(metadata) = std::fs::metadata(path) else {
        return 0;
    };
    let time: Option<SystemTime> = metadata.created().ok().or_else(|| metadata.modified().ok());
    time.map_or(0, unix_secs)
}

/// Split a name into lowercase alphanumeric word tokens.
fn name_tokens(name: &str) -> Vec<String> {
    name.split(|c: char| !c.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Whether a shortcut name is installer/documentation noise.
fn is_noise_name(name: &str) -> bool {
    const NOISE_WORDS: [&str; 10] = [
        "uninstall",
        "uninstaller",
        "readme",
        "help",
        "website",
        "support",
        "manual",
        "documentation",
        "license",
        "homepage",
    ];
    let tokens = name_tokens(name);
    if tokens
        .iter()
        .any(|token| NOISE_WORDS.contains(&token.as_str()))
    {
        return true;
    }
    tokens.windows(2).any(|pair| {
        matches!(
            (pair[0].as_str(), pair[1].as_str()),
            ("release", "notes") | ("user", "guide")
        )
    })
}

/// Whether a resolved target is an uninstaller or the MSI engine.
fn is_noise_target(target: &str) -> bool {
    let path = Path::new(target.trim().trim_matches('"'));
    let file_name = path
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    let stem = path
        .file_stem()
        .and_then(OsStr::to_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    file_name == "msiexec.exe" || stem.starts_with("unins")
}

/// Whether a target string names an executable file.
fn is_executable(target: &str) -> bool {
    Path::new(target.trim().trim_matches('"'))
        .extension()
        .and_then(OsStr::to_str)
        .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"))
}

/// Extract an AUMID from a direct or explorer-hosted `shell:AppsFolder` target.
fn parse_apps_folder_aumid(target: &str, arguments: &str) -> Option<String> {
    let target = target.trim().trim_matches('"');
    if let Some(aumid) = strip_apps_folder(target) {
        return Some(aumid);
    }
    let explorer = Path::new(target)
        .file_name()
        .and_then(OsStr::to_str)
        .is_some_and(|name| name.eq_ignore_ascii_case("explorer.exe"));
    if !explorer {
        return None;
    }
    let lower = arguments.to_ascii_lowercase();
    let needle = "shell:appsfolder\\";
    let start = lower.find(needle)? + needle.len();
    let rest = &arguments[start..];
    let end = rest
        .find(|c: char| c.is_whitespace() || c == '"')
        .unwrap_or(rest.len());
    let aumid = rest[..end].trim().trim_end_matches(',').trim_matches('"');
    valid_aumid(aumid).then(|| aumid.to_owned())
}

/// Strip the `shell:AppsFolder\` prefix when it carries an AUMID.
fn strip_apps_folder(value: &str) -> Option<String> {
    let prefix = "shell:appsfolder\\";
    let lower = value.to_ascii_lowercase();
    if !lower.starts_with(prefix) {
        return None;
    }
    let aumid = value[prefix.len()..]
        .trim()
        .trim_end_matches(',')
        .trim_matches('"');
    valid_aumid(aumid).then(|| aumid.to_owned())
}

/// An AUMID always carries the package separator `!`.
fn valid_aumid(value: &str) -> bool {
    value.contains('!') && !value.is_empty()
}

/// Classify one shortcut into a catalog identity and launcher.
fn classify_shortcut(lnk: &Path, resolved: Option<&ResolvedShortcut>) -> Option<ShortcutPlan> {
    let target = resolved.map(|value| value.target.trim()).unwrap_or("");
    let arguments = resolved.map(|value| value.arguments.trim()).unwrap_or("");
    if let Some(aumid) = parse_apps_folder_aumid(target, arguments) {
        let id = format!("shell:AppsFolder\\{aumid}");
        return Some(ShortcutPlan {
            id: AppId::new(id.clone()),
            launcher: CatalogLauncher::Aumid(aumid),
            icon_source: IconSource::ParsingName(id),
        });
    }
    if !target.is_empty() && is_url(target) {
        return None;
    }
    if !target.is_empty() && is_noise_target(target) {
        return None;
    }
    if !target.is_empty() && is_executable(target) {
        let clean = target.trim_matches('"');
        let launcher = if arguments.is_empty() {
            CatalogLauncher::Exe(PathBuf::from(clean))
        } else {
            CatalogLauncher::Shortcut(lnk.to_path_buf())
        };
        return Some(ShortcutPlan {
            id: AppId::new(clean.to_lowercase()),
            launcher,
            icon_source: IconSource::Path(PathBuf::from(clean)),
        });
    }
    let id = format!("lnk:{}", lnk.to_string_lossy().to_lowercase());
    Some(ShortcutPlan {
        id: AppId::new(id),
        launcher: CatalogLauncher::Shortcut(lnk.to_path_buf()),
        icon_source: IconSource::Path(lnk.to_path_buf()),
    })
}

/// Enumerate packaged and virtual apps from the Shell's AppsFolder.
fn scan_apps_folder() -> Result<Vec<RawCatalogEntry>, String> {
    let folder = apps_folder()?;
    let mut enumerator: Option<IEnumIDList> = None;
    let flags = (SHCONTF_FOLDERS.0 | SHCONTF_NONFOLDERS.0) as u32;
    // SAFETY: the folder is live on this COM thread and `enumerator` is a
    // writable out-parameter; a null owner window is allowed.
    let result = unsafe { folder.EnumObjects(HWND(std::ptr::null_mut()), flags, &mut enumerator) };
    if result.is_err() {
        return Err(format!(
            "Windows could not enumerate the Apps folder: {result:?}"
        ));
    }
    let Some(enumerator) = enumerator else {
        return Err(String::from("Windows returned no Apps folder enumerator"));
    };
    let mut entries = Vec::new();
    for _ in 0..MAX_APPS_FOLDER_ITEMS {
        let mut pidl: *mut ITEMIDLIST = std::ptr::null_mut();
        let mut fetched = 0u32;
        // SAFETY: `pidl` is a one-element output buffer and `fetched` is
        // writable; the enumerator is live on this thread.
        let next = unsafe {
            enumerator.Next(
                std::slice::from_mut(&mut pidl),
                Some(&mut fetched as *mut u32),
            )
        };
        if next.is_err() || fetched == 0 || pidl.is_null() {
            break;
        }
        let guard = PidlGuard(pidl);
        // SAFETY: the parent folder and PIDL are live and valid for this call;
        // the created Shell item is released at the end of the iteration.
        let Ok(item) =
            (unsafe { SHCreateItemWithParent::<_, IShellItem2>(None, &folder, guard.0) })
        else {
            continue;
        };
        let Some(entry) = apps_folder_entry(&item) else {
            continue;
        };
        entries.push(entry);
        // `guard` frees the PIDL here, after the Shell item copied what it needs.
    }
    Ok(entries)
}

/// Owns one task-allocated PIDL and frees it on drop.
struct PidlGuard(*mut ITEMIDLIST);

impl Drop for PidlGuard {
    fn drop(&mut self) {
        free_pidl(self.0 as *mut c_void);
    }
}

/// The AppsFolder shell folder, falling back to the desktop bind on refusal.
fn apps_folder() -> Result<IShellFolder, String> {
    // SAFETY: the folder id is a static GUID; the returned item is a live COM
    // interface on this thread.
    let item: IShellItem =
        unsafe { SHGetKnownFolderItem(&FOLDERID_AppsFolder, KNOWN_FOLDER_FLAG::default(), None) }
            .map_err(|error| format!("Windows could not open the Apps folder: {error}"))?;
    // SAFETY: the item is live on this thread and BHID_SFObject is the
    // documented folder-object handler.
    match unsafe { item.BindToHandler(None::<&IBindCtx>, &BHID_SFObject) } {
        Ok(folder) => Ok(folder),
        Err(_) => apps_folder_from_pidl(),
    }
}

/// Fallback: bind the AppsFolder PIDL from the desktop folder.
fn apps_folder_from_pidl() -> Result<IShellFolder, String> {
    // SAFETY: the folder id is a static GUID; the result is task-allocated and
    // owned by the guard below.
    let pidl = unsafe { SHGetKnownFolderIDList(&FOLDERID_AppsFolder, 0, None) }
        .map_err(|error| format!("Windows could not locate the Apps folder: {error}"))?;
    let guard = PidlGuard(pidl);
    // SAFETY: the desktop folder is a live Shell folder on this thread.
    let desktop = unsafe { SHGetDesktopFolder() }
        .map_err(|error| format!("Windows could not open the desktop folder: {error}"))?;
    // SAFETY: the desktop folder and PIDL are live; the bind context is absent.
    unsafe { desktop.BindToObject(guard.0, None::<&IBindCtx>) }
        .map_err(|error| format!("Windows could not bind the Apps folder: {error}"))
}

/// Convert one AppsFolder Shell item into a packaged-app catalog entry.
fn apps_folder_entry(item: &IShellItem2) -> Option<RawCatalogEntry> {
    let parsing = shell_item_display_name(item, SIGDN_PARENTRELATIVEPARSING)?;
    let aumid = parsing.trim().to_owned();
    if !valid_aumid(&aumid) {
        return None;
    }
    let name = shell_item_display_name(item, SIGDN_NORMALDISPLAY)?
        .trim()
        .to_owned();
    if name.is_empty() {
        return None;
    }
    let id = format!("shell:AppsFolder\\{aumid}");
    Some(RawCatalogEntry {
        entry: CatalogEntry {
            id: AppId::new(id.clone()),
            name,
            installed_at: 0,
            launcher: CatalogLauncher::Aumid(aumid),
            icon: None,
        },
        icon_source: IconSource::ParsingName(id),
    })
}

/// Read one Shell item display name and free the task-allocated string.
fn shell_item_display_name(item: &IShellItem, kind: SIGDN) -> Option<String> {
    // SAFETY: the item is live on this COM thread and the returned string is
    // task-allocated.
    let pointer = unsafe { item.GetDisplayName(kind) }.ok()?;
    // SAFETY: the Shell returned a NUL-terminated task-allocated UTF-16 string.
    let value = unsafe { pointer.to_string() }.ok();
    free_shell_string(pointer);
    value
}

/// Activate one packaged app by AUMID through the activation manager.
fn activate_aumid(aumid: &str) -> Result<(), String> {
    // SAFETY: ApplicationActivationManager is a local-server COM class and no
    // outer object is passed; COM is initialised on the worker thread.
    let manager: IApplicationActivationManager = unsafe {
        CoCreateInstance(
            &ApplicationActivationManager,
            None::<&IUnknown>,
            windows::Win32::System::Com::CLSCTX_LOCAL_SERVER,
        )
    }
    .map_err(|error| format!("the activation manager could not be created: {error}"))?;
    let wide_aumid = wide(aumid);
    let empty = wide("");
    // SAFETY: both UTF-16 buffers are NUL-terminated and outlive the call; the
    // interface is live on this thread.
    unsafe {
        manager.ActivateApplication(PCWSTR(wide_aumid.as_ptr()), PCWSTR(empty.as_ptr()), AO_NONE)
    }
    .map_err(|error| format!("the app activation was refused: {error}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::mpsc::RecvTimeoutError;
    use std::time::Duration;

    fn temp_dir(label: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("openotch-catalog-{}-{label}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn image(fill: u8) -> IconImage {
        IconImage::new(2, 2, Arc::<[u8]>::from([fill; 16])).expect("2 x 2 RGBA")
    }

    fn plan_lnk(name: &str) -> PathBuf {
        PathBuf::from(format!(r"C:\Openotch\Start Menu\{name}.lnk"))
    }

    #[test]
    fn noise_filter_uses_word_tokens_not_substrings() {
        for name in [
            "Uninstall Tool",
            "Readme",
            "Release Notes",
            "User Guide",
            "Help",
            "Product Manual",
            "License",
            "Support Center",
            "Vendor Homepage",
        ] {
            assert!(is_noise_name(name), "{name:?} must be filtered");
        }
        for name in ["Sticky Notes", "Helpdesk", "Supported App", "Manuscript"] {
            assert!(!is_noise_name(name), "{name:?} must stay");
        }
    }

    #[test]
    fn refusals_and_urls_are_filtered() {
        assert!(is_noise_target(r"C:\Program Files\App\unins000.exe"));
        assert!(is_noise_target(r"C:\Windows\System32\msiexec.exe"));
        assert!(!is_noise_target(r"C:\Program Files\App\app.exe"));
        assert!(is_url("https://example.com"));
        assert!(is_url("http://example.com/a"));
        assert!(is_url("www.example.com"));
        assert!(is_url("mailto:someone@example.com"));
        assert!(!is_url(r"C:\Program Files\App\app.exe"));
        assert!(!is_url(r"shell:AppsFolder\Pkg!App"));
    }

    #[test]
    fn apps_folder_shortcuts_resolve_to_the_packaged_identity() {
        let aumid = "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App";
        let direct = ResolvedShortcut {
            target: format!("shell:AppsFolder\\{aumid}"),
            arguments: String::new(),
        };
        let explorer = ResolvedShortcut {
            target: String::from(r"C:\Windows\explorer.exe"),
            arguments: format!("shell:AppsFolder\\{aumid}"),
        };
        for resolved in [&direct, &explorer] {
            let lnk = plan_lnk("Calculator");
            let plan = classify_shortcut(&lnk, Some(resolved)).expect("classified");
            assert_eq!(plan.id.as_str(), format!("shell:AppsFolder\\{aumid}"));
            assert_eq!(plan.launcher, CatalogLauncher::Aumid(aumid.to_owned()));
            assert!(matches!(plan.icon_source, IconSource::ParsingName(_)));
        }
    }

    #[test]
    fn executable_shortcuts_keep_the_roster_identity() {
        let lnk = plan_lnk("Notepad");
        let resolved = ResolvedShortcut {
            target: String::from(r"C:\Windows\System32\Notepad.exe"),
            arguments: String::new(),
        };
        let plan = classify_shortcut(&lnk, Some(&resolved)).expect("classified");
        assert_eq!(plan.id.as_str(), r"c:\windows\system32\notepad.exe");
        assert_eq!(
            plan.launcher,
            CatalogLauncher::Exe(PathBuf::from(r"C:\Windows\System32\Notepad.exe"))
        );

        let with_args = ResolvedShortcut {
            target: String::from(r"C:\Windows\System32\Notepad.exe"),
            arguments: String::from(r"C:\Openotch\notes.txt"),
        };
        let plan = classify_shortcut(&lnk, Some(&with_args)).expect("classified");
        assert_eq!(plan.id.as_str(), r"c:\windows\system32\notepad.exe");
        assert_eq!(plan.launcher, CatalogLauncher::Shortcut(lnk.clone()));
    }

    #[test]
    fn unresolved_and_non_executable_shortcuts_fall_back_to_the_link() {
        let lnk = plan_lnk("Design Review");
        for resolved in [
            None,
            Some(ResolvedShortcut {
                target: String::from(r"C:\Openotch\docs\brief.pdf"),
                arguments: String::new(),
            }),
        ] {
            let plan = classify_shortcut(&lnk, resolved.as_ref()).expect("fallback");
            let expected = format!("lnk:{}", lnk.to_string_lossy().to_lowercase());
            assert_eq!(plan.id.as_str(), expected);
            assert_eq!(plan.launcher, CatalogLauncher::Shortcut(lnk.clone()));
        }
    }

    #[test]
    fn urls_and_installers_classify_to_none() {
        let lnk = plan_lnk("Vendor");
        for resolved in [
            ResolvedShortcut {
                target: String::from("https://example.com/app"),
                arguments: String::new(),
            },
            ResolvedShortcut {
                target: String::from(r"C:\Program Files\App\unins000.exe"),
                arguments: String::new(),
            },
            ResolvedShortcut {
                target: String::from(r"C:\Windows\System32\msiexec.exe"),
                arguments: String::from("/i product.msi"),
            },
        ] {
            assert!(
                classify_shortcut(&lnk, Some(&resolved)).is_none(),
                "{resolved:?} must be skipped"
            );
        }
    }

    fn raw(id: &str, name: &str) -> RawCatalogEntry {
        RawCatalogEntry {
            entry: CatalogEntry {
                id: AppId::new(id),
                name: String::from(name),
                installed_at: 0,
                launcher: CatalogLauncher::Exe(PathBuf::from(r"C:\app.exe")),
                icon: None,
            },
            icon_source: IconSource::Path(PathBuf::from(format!(r"C:\{id}.exe"))),
        }
    }

    #[test]
    fn assemble_dedupes_first_wins_sorts_and_caps() {
        use std::collections::HashSet;
        let mut items = vec![
            raw("b", "Beta"),
            raw("a", "alpha"),
            raw("a", "Duplicate"),
            raw("c", "Alpha"),
        ];
        for index in 0..170 {
            items.push(raw(&format!("extra-{index}"), &format!("Extra {index:03}")));
        }
        let entries = assemble(items, |_| Some(image(1)));
        assert_eq!(entries.len(), MAX_CATALOG);
        assert_eq!(entries[0].name, "alpha");
        assert_eq!(entries[0].id.as_str(), "a");
        assert_eq!(entries[1].name, "Alpha");
        assert_eq!(entries[1].id.as_str(), "c");
        assert_eq!(
            entries[2].name, "Beta",
            "the first duplicate id keeps its name and order"
        );
        assert!(
            entries.iter().all(|entry| entry.name != "Duplicate"),
            "the first duplicate id wins"
        );
        let ids: HashSet<&str> = entries.iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!(ids.len(), entries.len(), "ids are unique");
        let keys: Vec<(String, String)> = entries
            .iter()
            .map(|entry| (entry.name.to_lowercase(), entry.id.as_str().to_owned()))
            .collect();
        let mut sorted = keys.clone();
        sorted.sort();
        assert_eq!(keys, sorted, "entries are sorted by name then id");
    }

    #[test]
    fn assemble_attaches_icons_to_every_entry() {
        let mut items = Vec::new();
        for index in 0..(MAX_CATALOG + 10) {
            items.push(raw(&format!("app-{index:03}"), &format!("App {index:03}")));
        }
        let mut calls = 0usize;
        let entries = assemble(items, |_| {
            calls += 1;
            Some(image((calls % 251) as u8))
        });
        assert_eq!(entries.len(), MAX_CATALOG);
        assert_eq!(
            calls, MAX_CATALOG,
            "every kept unique entry asks for an icon"
        );
        assert!(
            entries.iter().all(|entry| entry.icon.is_some()),
            "entries beyond the retired 64-entry prefix keep their icon"
        );
    }

    #[test]
    fn assemble_falls_back_when_an_icon_cannot_be_extracted() {
        let mut items = Vec::new();
        for index in 0..70 {
            items.push(raw(&format!("app-{index:02}"), &format!("App {index:02}")));
        }
        let mut calls = 0usize;
        let entries = assemble(items, |source| {
            calls += 1;
            let index: usize = match source {
                IconSource::Path(path) => path
                    .to_string_lossy()
                    .trim_start_matches(r"C:\app-")
                    .trim_end_matches(".exe")
                    .parse()
                    .unwrap_or(0),
                _ => 0,
            };
            (!index.is_multiple_of(5)).then_some(image((index % 251) as u8))
        });
        assert_eq!(entries.len(), 70);
        assert_eq!(calls, 70);
        let missing: Vec<String> = entries
            .iter()
            .filter(|entry| entry.icon.is_none())
            .map(|entry| entry.id.as_str().to_owned())
            .collect();
        let expected: Vec<String> = (0..70usize)
            .filter(|index| index.is_multiple_of(5))
            .map(|index| format!("app-{index:02}"))
            .collect();
        assert_eq!(
            missing, expected,
            "refused icons keep the entry with no art"
        );
        assert!(entries.iter().any(|entry| entry.icon.is_some()));
    }

    #[test]
    fn walk_lnks_respects_depth_and_skips_hidden_and_desktop_ini() {
        let root = temp_dir("walk");
        let depth_one = root.join("One");
        let depth_two = depth_one.join("Two");
        let depth_five = depth_two.join("Three").join("Four").join("Five");
        std::fs::create_dir_all(&depth_five).expect("fixture dirs");
        std::fs::write(root.join("Alpha.lnk"), b"x").expect("fixture file");
        std::fs::write(root.join("desktop.ini"), b"x").expect("fixture file");
        std::fs::write(root.join(".hidden.lnk"), b"x").expect("fixture file");
        std::fs::write(root.join("notes.txt"), b"x").expect("fixture file");
        std::fs::write(depth_two.join("Beta.LNK"), b"x").expect("fixture file");
        std::fs::write(depth_five.join("TooDeep.lnk"), b"x").expect("fixture file");

        let mut files = Vec::new();
        let mut seen = 0;
        walk_lnks(&root, 0, &mut seen, &mut files);
        let names: Vec<String> = files
            .iter()
            .filter_map(|path| path.file_name().and_then(OsStr::to_str))
            .map(str::to_owned)
            .collect();
        assert!(names.iter().any(|name| name == "Alpha.lnk"), "{names:?}");
        assert!(names.iter().any(|name| name == "Beta.LNK"), "{names:?}");
        assert!(!names.iter().any(|name| name == ".hidden.lnk"), "{names:?}");
        assert!(!names.iter().any(|name| name == "desktop.ini"), "{names:?}");
        assert!(!names.iter().any(|name| name == "notes.txt"), "{names:?}");
        assert!(!names.iter().any(|name| name == "TooDeep.lnk"), "{names:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn walk_lnks_stops_at_4096_files() {
        let root = temp_dir("walk-cap");
        std::fs::create_dir_all(&root).expect("fixture dir");
        for index in 0..(MAX_SCAN_FILES + 10) {
            std::fs::write(root.join(format!("{index:04}.txt")), b"x").expect("fixture file");
        }
        let mut files = Vec::new();
        let mut seen = 0;
        walk_lnks(&root, 0, &mut seen, &mut files);
        assert_eq!(seen, MAX_SCAN_FILES);
        let _ = std::fs::remove_dir_all(&root);
    }

    struct FakeBackend {
        scan: Result<CatalogSnapshot, String>,
        launch: Result<(), String>,
        commands: mpsc::Sender<CatalogCommand>,
    }

    impl CatalogBackend for FakeBackend {
        fn scan(&mut self) -> Result<CatalogSnapshot, String> {
            self.scan.clone()
        }

        fn launch(&mut self, name: &str, launcher: &CatalogLauncher) -> Result<(), String> {
            let _ = self.commands.send(CatalogCommand::Launch {
                name: name.to_owned(),
                launcher: launcher.clone(),
            });
            self.launch.clone()
        }
    }

    fn spawn_fake_worker(
        scan: Result<CatalogSnapshot, String>,
        launch: Result<(), String>,
    ) -> (
        SyncSender<CatalogCommand>,
        Receiver<CatalogEvent>,
        Receiver<CatalogCommand>,
        std::thread::JoinHandle<()>,
    ) {
        let (command_tx, command_rx) = mpsc::sync_channel(4);
        let (event_tx, event_rx) = mpsc::sync_channel(4);
        let (seen_tx, seen_rx) = mpsc::channel();
        let backend = FakeBackend {
            scan,
            launch,
            commands: seen_tx,
        };
        let handle = std::thread::spawn(move || run_worker(command_rx, event_tx, backend));
        (command_tx, event_rx, seen_rx, handle)
    }

    #[test]
    fn worker_refresh_sends_snapshots_including_empty_and_unavailable() {
        let entry = CatalogEntry {
            id: AppId::new("notepad"),
            name: String::from("Notepad"),
            installed_at: 0,
            launcher: CatalogLauncher::Exe(PathBuf::from(r"C:\notepad.exe")),
            icon: None,
        };
        let (tx, rx, _seen, handle) = spawn_fake_worker(
            Ok(CatalogSnapshot {
                entries: vec![entry.clone()],
                unavailable: None,
            }),
            Ok(()),
        );
        tx.send(CatalogCommand::Refresh).expect("send refresh");
        let event = rx.recv_timeout(Duration::from_secs(2)).expect("snapshot");
        assert_eq!(
            event,
            CatalogEvent::Snapshot(CatalogSnapshot {
                entries: vec![entry],
                unavailable: None,
            })
        );
        tx.send(CatalogCommand::Shutdown).expect("shutdown");
        handle.join().expect("worker exits");

        let (tx, rx, _seen, handle) = spawn_fake_worker(Ok(CatalogSnapshot::empty()), Ok(()));
        tx.send(CatalogCommand::Refresh).expect("send refresh");
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2))
                .expect("empty snapshot"),
            CatalogEvent::Snapshot(CatalogSnapshot::empty())
        );
        tx.send(CatalogCommand::Shutdown).expect("shutdown");
        handle.join().expect("worker exits");

        let (tx, rx, _seen, handle) =
            spawn_fake_worker(Err(String::from("Start Menu missing")), Ok(()));
        tx.send(CatalogCommand::Refresh).expect("send refresh");
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2))
                .expect("unavailable"),
            CatalogEvent::Snapshot(CatalogSnapshot::unavailable("Start Menu missing"))
        );
        tx.send(CatalogCommand::Shutdown).expect("shutdown");
        handle.join().expect("worker exits");
    }

    #[test]
    fn worker_launch_is_silent_on_success_and_fails_loudly() {
        let (tx, rx, seen, handle) = spawn_fake_worker(Ok(CatalogSnapshot::empty()), Ok(()));
        let launcher = CatalogLauncher::Exe(PathBuf::from(r"C:\notepad.exe"));
        tx.send(CatalogCommand::Launch {
            name: String::from("Notepad"),
            launcher: launcher.clone(),
        })
        .expect("send launch");
        let received = seen
            .recv_timeout(Duration::from_secs(2))
            .expect("launch seen");
        assert_eq!(
            received,
            CatalogCommand::Launch {
                name: String::from("Notepad"),
                launcher: launcher.clone(),
            }
        );
        assert!(
            matches!(
                rx.recv_timeout(Duration::from_millis(50)),
                Err(RecvTimeoutError::Timeout)
            ),
            "a successful launch sends no event"
        );
        tx.send(CatalogCommand::Shutdown).expect("shutdown");
        handle.join().expect("worker exits");

        let (tx, rx, _seen, handle) =
            spawn_fake_worker(Ok(CatalogSnapshot::empty()), Err(String::from("refused")));
        tx.send(CatalogCommand::Launch {
            name: String::from("Notepad"),
            launcher,
        })
        .expect("send launch");
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).expect("failure"),
            CatalogEvent::Failed(String::from("Windows could not open Notepad: refused"))
        );
        tx.send(CatalogCommand::Shutdown).expect("shutdown");
        handle.join().expect("worker exits");
    }

    #[test]
    fn dropping_the_command_sender_stops_the_worker() {
        let (tx, _rx, _seen, handle) = spawn_fake_worker(Ok(CatalogSnapshot::empty()), Ok(()));
        drop(tx);
        handle.join().expect("worker stops on channel close");
    }

    #[test]
    fn catalog_error_names_the_worker() {
        assert!(
            CatalogError::Thread(String::from("thread failed"))
                .to_string()
                .contains("thread")
        );
    }
}
