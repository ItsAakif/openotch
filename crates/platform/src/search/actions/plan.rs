//! Action planning, target validation and conservative uninstall matching.
//!
//! Every target here is untrusted input: paths must be absolute, free of
//! traversal, bounded and exist where required; URLs must be http/https; web
//! search uses one fixed engine template with a percent-encoded query.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::super::engine::normalize_query;
use super::super::sanitize::{clean_text, is_http_url};
use super::super::settings::UninstallMode;
use super::super::types::{
    ActionTarget, CatalogLauncher, MAX_TARGET_PATH_CHARS, MAX_TARGET_URL_CHARS,
};
use super::uninstall::entry_is_hidden;
use super::{
    ActionBackend, ActionCapability, ActionResult, MsixTarget, PackageLookup, PlannedAction,
    SearchAction, UninstallEntry, UninstallPlan,
};

/// Fixed Google search template used by the Web row in the MVP.
pub const GOOGLE_SEARCH_TEMPLATE: &str = "https://www.google.com/search?q=";
/// Settings page opened for the honest uninstall fallback and Windows Settings mode.
pub const UNINSTALL_SETTINGS_URI: &str = "ms-settings:appsfeatures";
/// Settings URI prefix for one packaged app when its family name is known.
pub const UNINSTALL_APPS_FEATURES_APP_PREFIX: &str = "ms-settings:appsfeatures-app?";
/// Longest failure or unavailable reason kept, in characters.
const MAX_REASON_CHARS: usize = 300;
/// Longest package full name accepted from the package backend, in characters.
const MAX_PACKAGE_FULL_NAME_CHARS: usize = 512;
/// Longest package family name accepted, in characters.
const MAX_PACKAGE_FAMILY_CHARS: usize = 256;
/// Longest package display name kept, in characters.
const MAX_PACKAGE_DISPLAY_NAME_CHARS: usize = 512;
/// Longest AUMID considered valid, in characters.
const MAX_AUMID_CHARS: usize = 512;
/// Longest uninstall command read from the registry, in characters.
const MAX_UNINSTALL_COMMAND_CHARS: usize = 4096;
/// Longest uninstall arguments passed to ShellExecute, in characters.
const MAX_UNINSTALL_ARGUMENTS_CHARS: usize = 2048;
/// Minimum directory depth for a registry install location to be trusted.
const MIN_INSTALL_LOCATION_DEPTH: usize = 2;

/// Plan one action from untrusted target data.
///
/// Fails with [`ActionResult::Unavailable`] and a reason when the target,
/// action or capability is not valid; never launches or reads anything beyond
/// the backend checks needed for planning.
///
/// # Errors
///
/// Returns [`ActionResult::Unavailable`] with a human-readable reason.
pub fn plan_action(
    target: &ActionTarget,
    action: SearchAction,
    backend: &dyn ActionBackend,
) -> Result<PlannedAction, ActionResult> {
    plan_action_with_mode(target, action, backend, UninstallMode::Direct)
}

/// Plan one action using the worker's current uninstall mode.
///
/// # Errors
///
/// Returns [`ActionResult::Unavailable`] with a human-readable reason when the
/// target or action is invalid.
pub fn plan_action_with_mode(
    target: &ActionTarget,
    action: SearchAction,
    backend: &dyn ActionBackend,
    mode: UninstallMode,
) -> Result<PlannedAction, ActionResult> {
    match action {
        SearchAction::PinToStart => Err(unavailable("Pin to Start is handled by the shell")),
        SearchAction::CopyPath => Err(unavailable("Copy path is handled by the clipboard worker")),
        SearchAction::Open => plan_open(target, backend),
        SearchAction::Reveal => plan_reveal(target, backend),
        SearchAction::RunAsAdmin => plan_run_as_admin(target, backend),
        SearchAction::Uninstall => plan_uninstall(target, backend, mode),
        SearchAction::WebSearch => plan_web_search_target(target),
    }
}

/// Report whether `action` can run now and the reason when it cannot.
#[must_use]
pub fn action_capability(
    target: &ActionTarget,
    action: SearchAction,
    backend: &dyn ActionBackend,
) -> ActionCapability {
    match plan_action(target, action, backend) {
        Ok(_) => ActionCapability {
            enabled: true,
            reason: None,
        },
        Err(ActionResult::Unavailable(reason)) => ActionCapability {
            enabled: false,
            reason: Some(reason),
        },
        Err(ActionResult::Failed(reason)) => ActionCapability {
            enabled: false,
            reason: Some(reason),
        },
        Err(ActionResult::Done | ActionResult::DoneUninstall(_)) => ActionCapability {
            enabled: false,
            reason: Some(String::from("The action is unavailable")),
        },
    }
}

fn plan_open(
    target: &ActionTarget,
    backend: &dyn ActionBackend,
) -> Result<PlannedAction, ActionResult> {
    match target {
        ActionTarget::App { launcher, .. } => {
            let launcher = validate_launcher(launcher, backend)?;
            Ok(PlannedAction::LaunchApp { launcher })
        }
        ActionTarget::File { path } | ActionTarget::Folder { path } => {
            let path = validate_existing_path(path, backend)?;
            Ok(PlannedAction::OpenPath { path })
        }
        ActionTarget::Bookmark { url } => {
            let url = validate_http_url(url)?;
            Ok(PlannedAction::OpenUrl { url })
        }
        ActionTarget::Web { query } => plan_web_search(query),
        ActionTarget::Setting { .. } => {
            Err(unavailable("Settings are opened by the settings window"))
        }
    }
}

fn plan_reveal(
    target: &ActionTarget,
    backend: &dyn ActionBackend,
) -> Result<PlannedAction, ActionResult> {
    match target {
        ActionTarget::File { path } | ActionTarget::Folder { path } => {
            let path = validate_existing_path(path, backend)?;
            Ok(PlannedAction::Reveal { path })
        }
        ActionTarget::App {
            launcher: CatalogLauncher::Exe(path),
            ..
        } => {
            let path = validate_existing_path(&path.to_string_lossy(), backend)?;
            Ok(PlannedAction::Reveal { path })
        }
        ActionTarget::App {
            launcher: CatalogLauncher::Shortcut(path),
            ..
        } => {
            let shortcut = validate_existing_path(&path.to_string_lossy(), backend)?;
            let Some(resolved) = backend.resolve_shortcut_target(&shortcut) else {
                return Err(unavailable("The app's file location could not be resolved"));
            };
            let path = validate_existing_path(&resolved.to_string_lossy(), backend)?;
            Ok(PlannedAction::Reveal { path })
        }
        ActionTarget::App {
            launcher: CatalogLauncher::Aumid(_),
            ..
        } => Err(unavailable("This app has no file location available")),
        _ => Err(unavailable(
            "Reveal is only available for files, folders and desktop apps",
        )),
    }
}

fn plan_run_as_admin(
    target: &ActionTarget,
    backend: &dyn ActionBackend,
) -> Result<PlannedAction, ActionResult> {
    let program = match target {
        ActionTarget::File { path } => validate_existing_path(path, backend)?,
        ActionTarget::App {
            launcher: CatalogLauncher::Exe(path) | CatalogLauncher::Shortcut(path),
            ..
        } => validate_existing_path(&path.to_string_lossy(), backend)?,
        ActionTarget::App {
            launcher: CatalogLauncher::Aumid(_),
            ..
        } => {
            return Err(unavailable(
                "Run as administrator is only available for desktop apps",
            ));
        }
        _ => {
            return Err(unavailable(
                "Run as administrator is only available for executable files",
            ));
        }
    };
    if !is_executable_like(&program) {
        return Err(unavailable(
            "Run as administrator is only available for executable-like targets",
        ));
    }
    Ok(PlannedAction::RunAsAdmin { program })
}

fn plan_web_search_target(target: &ActionTarget) -> Result<PlannedAction, ActionResult> {
    match target {
        ActionTarget::Web { query } => plan_web_search(query),
        _ => Err(unavailable("Web search is only available for web results")),
    }
}

fn plan_web_search(raw_query: &str) -> Result<PlannedAction, ActionResult> {
    let query = normalize_query(raw_query);
    if query.is_empty() {
        return Err(unavailable("Type something to search the web"));
    }
    let url = format!("{GOOGLE_SEARCH_TEMPLATE}{}", percent_encode_query(&query));
    let url = validate_http_url(&url)?;
    Ok(PlannedAction::OpenUrl { url })
}

fn plan_uninstall(
    target: &ActionTarget,
    backend: &dyn ActionBackend,
    mode: UninstallMode,
) -> Result<PlannedAction, ActionResult> {
    let ActionTarget::App { id, name, launcher } = target else {
        return Err(unavailable(
            "Only registered applications can be uninstalled",
        ));
    };
    if mode == UninstallMode::WindowsSettings {
        return Ok(settings_fallback());
    }
    let (candidate, shortcut_name) = match launcher {
        CatalogLauncher::Aumid(aumid) => {
            return Ok(plan_packaged_uninstall(id, aumid, backend));
        }
        CatalogLauncher::Exe(path) => (
            validate_candidate_path(path)
                .ok()
                .map(|path| path.to_string_lossy().to_lowercase()),
            None,
        ),
        CatalogLauncher::Shortcut(path) => {
            let shortcut_name = Path::new(path)
                .file_stem()
                .and_then(|stem| stem.to_str())
                .map(str::to_owned);
            let candidate = validate_candidate_path(path)
                .ok()
                .and_then(|shortcut| backend.resolve_shortcut_target(&shortcut))
                .and_then(|resolved| validate_candidate_path(&resolved).ok())
                .map(|path| path.to_string_lossy().to_lowercase());
            (candidate, shortcut_name)
        }
    };
    let entries = backend.uninstall_entries();
    let matcher = UninstallMatcher {
        name: name.trim(),
        shortcut_name: shortcut_name.as_deref(),
        candidate: candidate.as_deref(),
        backend,
    };
    match match_uninstall_entries(&entries, &matcher) {
        Ok(plan) => Ok(PlannedAction::Uninstall(plan)),
        Err(_) => Ok(settings_fallback()),
    }
}

/// Plan one catalog packaged app: direct MSIX removal when resolvable for the
/// current user, otherwise the app-scoped or generic Apps settings fallback.
fn plan_packaged_uninstall(
    app_id: &super::super::types::AppId,
    aumid: &str,
    backend: &dyn ActionBackend,
) -> PlannedAction {
    let Some((family, _)) = split_aumid(aumid) else {
        return settings_fallback_for(aumid);
    };
    let trimmed = aumid.trim();
    if trimmed.chars().count() > MAX_AUMID_CHARS || trimmed.chars().any(char::is_control) {
        return settings_fallback_for(aumid);
    }
    match backend.resolve_msix(app_id, trimmed) {
        PackageLookup::Found(target) => {
            if target.family_name.trim().eq_ignore_ascii_case(family)
                && let Some(plan) = validate_msix_target(target)
            {
                return PlannedAction::Uninstall(plan);
            }
            settings_fallback_for(aumid)
        }
        PackageLookup::NotFound
        | PackageLookup::Ambiguous
        | PackageLookup::NotRemovable(_)
        | PackageLookup::Unavailable(_) => settings_fallback_for(aumid),
    }
}

/// Validate one resolved package target before storing it in the plan.
fn validate_msix_target(target: MsixTarget) -> Option<UninstallPlan> {
    let full_name = target.full_name.trim();
    let family_name = target.family_name.trim();
    if full_name.is_empty()
        || full_name.chars().count() > MAX_PACKAGE_FULL_NAME_CHARS
        || full_name
            .chars()
            .any(|ch| ch.is_control() || ch.is_whitespace())
    {
        return None;
    }
    if family_name.is_empty()
        || family_name.chars().count() > MAX_PACKAGE_FAMILY_CHARS
        || family_name
            .chars()
            .any(|ch| ch.is_control() || ch.is_whitespace())
    {
        return None;
    }
    let display_name = clean_text(&target.display_name, MAX_PACKAGE_DISPLAY_NAME_CHARS);
    Some(UninstallPlan::Msix {
        package_full_name: full_name.to_owned(),
        package_family_name: family_name.to_owned(),
        display_name,
    })
}

fn settings_fallback() -> PlannedAction {
    PlannedAction::Uninstall(UninstallPlan::OpenSettings {
        uri: String::from(UNINSTALL_SETTINGS_URI),
    })
}

fn settings_fallback_for(aumid: &str) -> PlannedAction {
    let uri = match split_aumid(aumid) {
        Some((family, _)) if valid_package_family(family) => {
            format!("{UNINSTALL_APPS_FEATURES_APP_PREFIX}{family}")
        }
        _ => String::from(UNINSTALL_SETTINGS_URI),
    };
    PlannedAction::Uninstall(UninstallPlan::OpenSettings { uri })
}

/// Parse one bounded catalog `PFN!AppId` AUMID into family and app id.
pub(super) fn split_aumid(raw: &str) -> Option<(&str, &str)> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.chars().count() > MAX_AUMID_CHARS
        || trimmed.chars().any(char::is_control)
    {
        return None;
    }
    let (family, app) = trimmed.split_once('!')?;
    if family.is_empty()
        || app.is_empty()
        || !valid_package_family(family)
        || app.chars().any(char::is_whitespace)
    {
        return None;
    }
    Some((family, app))
}

/// Whether one package family name is bounded and safe in a Settings URI.
fn valid_package_family(family: &str) -> bool {
    !family.is_empty()
        && family.chars().count() <= MAX_PACKAGE_FAMILY_CHARS
        && family
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
}

fn validate_launcher(
    launcher: &CatalogLauncher,
    backend: &dyn ActionBackend,
) -> Result<CatalogLauncher, ActionResult> {
    match launcher {
        CatalogLauncher::Aumid(aumid) => {
            let trimmed = aumid.trim();
            if trimmed.is_empty()
                || trimmed.chars().count() > MAX_AUMID_CHARS
                || trimmed.chars().any(char::is_control)
                || !trimmed.contains('!')
            {
                return Err(unavailable("The app identity is invalid"));
            }
            Ok(CatalogLauncher::Aumid(trimmed.to_owned()))
        }
        CatalogLauncher::Exe(path) => {
            let path = validate_existing_path(&path.to_string_lossy(), backend)?;
            Ok(CatalogLauncher::Exe(path))
        }
        CatalogLauncher::Shortcut(path) => {
            let path = validate_existing_path(&path.to_string_lossy(), backend)?;
            Ok(CatalogLauncher::Shortcut(path))
        }
    }
}

fn validate_candidate_path(path: &Path) -> Result<PathBuf, ActionResult> {
    normalize_path(&path.to_string_lossy()).map_err(unavailable)
}

fn validate_existing_path(raw: &str, backend: &dyn ActionBackend) -> Result<PathBuf, ActionResult> {
    let path = normalize_path(raw).map_err(unavailable)?;
    if !backend.path_exists(&path) {
        return Err(unavailable("The target path does not exist"));
    }
    Ok(path)
}

fn validate_http_url(raw: &str) -> Result<String, ActionResult> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(unavailable("The URL is empty"));
    }
    if trimmed.chars().count() > MAX_TARGET_URL_CHARS {
        return Err(unavailable(format!(
            "The URL is longer than {MAX_TARGET_URL_CHARS} characters"
        )));
    }
    if trimmed
        .chars()
        .any(|ch| ch.is_control() || ch.is_whitespace())
    {
        return Err(unavailable("The URL is not a valid web address"));
    }
    if !is_http_url(trimmed) {
        return Err(unavailable("Only http and https URLs can be opened"));
    }
    Ok(trimmed.to_owned())
}

/// Validate and normalize an absolute Windows path, rejecting traversal.
fn normalize_path(raw: &str) -> Result<PathBuf, String> {
    if raw.chars().count() > MAX_TARGET_PATH_CHARS {
        return Err(format!(
            "The path is longer than {MAX_TARGET_PATH_CHARS} characters"
        ));
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(String::from("The path is empty"));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(String::from("The path contains control characters"));
    }
    let unified: String = trimmed
        .chars()
        .map(|ch| if ch == '/' { '\\' } else { ch })
        .collect();
    let bytes = unified.as_bytes();
    if bytes.len() >= 4
        && bytes[0] == b'\\'
        && bytes[1] == b'\\'
        && matches!(bytes[2], b'?' | b'.')
        && bytes[3] == b'\\'
    {
        return Err(String::from("The path uses a device namespace"));
    }
    if bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'\\' {
        let drive = char::from(bytes[0]).to_ascii_uppercase();
        let mut normalized = format!("{drive}:");
        let tail = unified.get(3..).unwrap_or("");
        append_components(&mut normalized, tail)?;
        if normalized.len() == 2 {
            normalized.push('\\');
        }
        return Ok(PathBuf::from(normalized));
    }
    if bytes.len() >= 2 && bytes[0] == b'\\' && bytes[1] == b'\\' {
        let after = unified.get(2..).unwrap_or("");
        let mut parts = after.split('\\');
        let Some(server) = parts.next().filter(|part| !part.is_empty()) else {
            return Err(String::from("The path is not an absolute path"));
        };
        let Some(share) = parts.next().filter(|part| !part.is_empty()) else {
            return Err(String::from("The path is not an absolute path"));
        };
        validate_component(server)?;
        validate_component(share)?;
        let mut normalized = format!("\\\\{server}\\{share}");
        for part in parts {
            if part.is_empty() {
                continue;
            }
            validate_component(part)?;
            normalized.push('\\');
            normalized.push_str(part);
        }
        return Ok(PathBuf::from(normalized));
    }
    Err(String::from("The path is not an absolute path"))
}

/// Append validated, normalized components to a drive-rooted path.
fn append_components(normalized: &mut String, tail: &str) -> Result<(), String> {
    for part in tail.split('\\') {
        if part.is_empty() {
            continue;
        }
        validate_component(part)?;
        normalized.push('\\');
        normalized.push_str(part);
    }
    Ok(())
}

/// Validate one path component against traversal and invalid characters.
fn validate_component(part: &str) -> Result<(), String> {
    if part == ".." {
        return Err(String::from("The path contains a parent-directory segment"));
    }
    if part == "." {
        return Err(String::from(
            "The path contains a current-directory segment",
        ));
    }
    if part
        .chars()
        .any(|ch| ch.is_control() || matches!(ch, '"' | '<' | '>' | '|' | '?' | '*' | ':'))
    {
        return Err(String::from("The path contains unsupported characters"));
    }
    Ok(())
}

/// Whether the extension is one of the executable-like RunAsAdmin targets.
fn is_executable_like(path: &Path) -> bool {
    extension_lower(path)
        .is_some_and(|ext| matches!(ext.as_str(), "exe" | "msi" | "lnk" | "bat" | "cmd" | "com"))
}

/// Whether the extension may be launched as a registry uninstaller.
fn is_uninstaller_executable(path: &Path) -> bool {
    extension_lower(path)
        .is_some_and(|ext| matches!(ext.as_str(), "exe" | "msi" | "bat" | "cmd" | "com"))
}

fn extension_lower(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
}

/// Percent-encode a query for a URL component (RFC 3986 unreserved kept).
fn percent_encode_query(value: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(value.len());
    for &byte in value.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            let high = usize::from(byte >> 4);
            let low = usize::from(byte & 0x0f);
            out.push('%');
            out.push(char::from(HEX[high]));
            out.push(char::from(HEX[low]));
        }
    }
    out
}

/// Match context for one uninstall target.
struct UninstallMatcher<'a> {
    /// Catalog display name of the app target.
    name: &'a str,
    /// Shortcut file stem (without `.lnk`) when the target is a shortcut.
    shortcut_name: Option<&'a str>,
    /// Normalized lower-case resolved executable path, when resolvable.
    candidate: Option<&'a str>,
    /// Backend used for the bounded registry and shortcut reads.
    backend: &'a dyn ActionBackend,
}

/// Match one app target against fixture or registry entries.
///
/// Path-based matches (install location, display icon, uninstaller directory
/// or normalized shortcut/exe path) win over a case-insensitive exact app name
/// or shortcut-name match, so an unrelated entry that happens to share a name
/// never makes a real path match ambiguous. Hidden, update, system and parent
/// entries are skipped. Ambiguity, a missing command, an invalid GUID or an
/// uninstalled MSI product is an error the caller turns into an Apps settings
/// fallback.
fn match_uninstall_entries(
    entries: &[UninstallEntry],
    matcher: &UninstallMatcher<'_>,
) -> Result<UninstallPlan, String> {
    let mut seen = BTreeSet::new();
    let mut path_matches: Vec<&UninstallEntry> = Vec::new();
    let mut name_matches: Vec<&UninstallEntry> = Vec::new();
    for entry in entries {
        if entry_is_hidden(entry) {
            continue;
        }
        let identity = (
            entry.display_name.to_lowercase(),
            entry.install_location.as_deref().map(str::to_lowercase),
            entry.uninstall_string.as_deref().map(str::to_lowercase),
            entry.display_icon.as_deref().map(str::to_lowercase),
            entry.windows_installer,
            entry.product_code.as_deref().map(str::to_lowercase),
        );
        if !seen.insert(identity) {
            continue;
        }
        if uninstall_entry_matches_path(entry, matcher) {
            path_matches.push(entry);
        } else if uninstall_entry_matches_name(entry, matcher) {
            name_matches.push(entry);
        }
    }
    let entry = match (path_matches.as_slice(), name_matches.as_slice()) {
        ([entry], _) => *entry,
        ([], [entry]) => *entry,
        ([], []) => {
            return Err(String::from(
                "No registered uninstall entry matches this app",
            ));
        }
        _ => {
            return Err(String::from(
                "More than one registered uninstall entry matches this app",
            ));
        }
    };
    resolve_uninstall_entry(entry, matcher.backend)
}

/// Plan the matched entry: MSI removal when flagged or invoking msiexec,
/// otherwise the parsed direct uninstaller command.
fn resolve_uninstall_entry(
    entry: &UninstallEntry,
    backend: &dyn ActionBackend,
) -> Result<UninstallPlan, String> {
    let msi_command = entry
        .uninstall_string
        .as_deref()
        .is_some_and(command_is_msiexec);
    if entry.windows_installer || msi_command {
        let Some(product_code) = extract_product_code(entry) else {
            return Err(String::from("The MSI product code is invalid"));
        };
        if !backend.msi_product_installed(&product_code) {
            return Err(String::from("The MSI product is not installed"));
        }
        return Ok(UninstallPlan::Msi {
            product_code,
            registry_key: entry.registry_key.clone(),
        });
    }
    let Some(raw_command) = entry.uninstall_string.as_deref() else {
        return Err(String::from("The matched uninstall entry has no command"));
    };
    let Some((program, arguments)) = parse_uninstall_command(raw_command, backend) else {
        return Err(String::from(
            "The matched uninstall entry has no safe uninstall executable",
        ));
    };
    Ok(UninstallPlan::Direct {
        program,
        arguments,
        registry_key: entry.registry_key.clone(),
    })
}

/// Longest braced MSI product code kept, in ASCII bytes.
const PRODUCT_CODE_BYTES: usize = 38;

/// Validate one braced 8-4-4-4-12 GUID and normalize it to upper-case hex.
pub(super) fn normalize_product_code(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() != PRODUCT_CODE_BYTES
        || bytes[0] != b'{'
        || bytes[PRODUCT_CODE_BYTES - 1] != b'}'
    {
        return None;
    }
    for (index, byte) in bytes.iter().enumerate().skip(1).take(36) {
        if matches!(index, 9 | 14 | 19 | 24) {
            if *byte != b'-' {
                return None;
            }
        } else if !byte.is_ascii_hexdigit() {
            return None;
        }
    }
    Some(trimmed.to_ascii_uppercase())
}

/// Extract a validated braced product code from the entry's field, key or command.
fn extract_product_code(entry: &UninstallEntry) -> Option<String> {
    if let Some(code) = entry
        .product_code
        .as_deref()
        .and_then(normalize_product_code)
    {
        return Some(code);
    }
    if let Some(code) = find_product_code(&entry.registry_key) {
        return Some(code);
    }
    entry
        .uninstall_string
        .as_deref()
        .and_then(find_product_code)
}

fn find_product_code(text: &str) -> Option<String> {
    for (index, _) in text.match_indices('{') {
        let Some(candidate) = text.get(index..index.saturating_add(PRODUCT_CODE_BYTES)) else {
            continue;
        };
        if let Some(code) = normalize_product_code(candidate) {
            return Some(code);
        }
    }
    None
}

/// Arguments passed to the fixed system `msiexec.exe` for confirmed MSI removal.
///
/// Never adds a quiet flag.
pub(super) fn msi_uninstall_arguments(product_code: &str) -> String {
    format!("/x {product_code}")
}

/// Whether one registry entry matches the target by exact app or shortcut name.
fn uninstall_entry_matches_name(entry: &UninstallEntry, matcher: &UninstallMatcher<'_>) -> bool {
    let display = entry.display_name.trim();
    if display.is_empty() {
        return false;
    }
    (!matcher.name.is_empty() && display.eq_ignore_ascii_case(matcher.name))
        || matcher.shortcut_name.is_some_and(|shortcut| {
            !shortcut.trim().is_empty() && display.eq_ignore_ascii_case(shortcut.trim())
        })
}

/// Whether one registry entry matches a candidate path by directory or file.
fn uninstall_entry_matches_path(entry: &UninstallEntry, matcher: &UninstallMatcher<'_>) -> bool {
    let Some(candidate) = matcher.candidate else {
        return false;
    };
    let candidate_dir = parent_directory(candidate);
    if let Some(location) = entry
        .install_location
        .as_deref()
        .and_then(install_location_prefix)
    {
        if path_is_inside(candidate, &location) {
            return true;
        }
        if candidate_dir.is_some_and(|dir| directories_related(dir, &location)) {
            return true;
        }
    }
    if let Some(icon_path) = entry.display_icon.as_deref().and_then(registry_icon_path) {
        if icon_path == candidate {
            return true;
        }
        if let (Some(dir), Some(icon_dir)) = (candidate_dir, parent_directory(&icon_path))
            && directories_related(dir, icon_dir)
        {
            return true;
        }
    }
    if let Some((program, _)) = entry
        .uninstall_string
        .as_deref()
        .and_then(|raw| parse_uninstall_command(raw, matcher.backend))
    {
        let program_lower = program.to_string_lossy().to_lowercase();
        if program_lower == candidate {
            return true;
        }
        if let (Some(dir), Some(program_dir)) = (candidate_dir, parent_directory(&program_lower))
            && directories_related(dir, program_dir)
        {
            return true;
        }
    }
    false
}

/// Lowercased parent directory of a normalized lower-case absolute path.
fn parent_directory(path_lower: &str) -> Option<&str> {
    let index = path_lower.rfind('\\')?;
    let directory = path_lower.get(..index)?;
    (directory.len() > 3).then_some(directory)
}

/// Number of directory components below the drive or UNC share root.
fn path_depth(text: &str) -> usize {
    if text.as_bytes().starts_with(b"\\\\") {
        text.trim_start_matches('\\')
            .split('\\')
            .filter(|part| !part.is_empty())
            .count()
            .saturating_sub(2)
    } else {
        text.get(3..)
            .unwrap_or("")
            .split('\\')
            .filter(|part| !part.is_empty())
            .count()
    }
}

/// Normalize a directory path when it is at least `min_depth` deep.
fn guarded_directory(raw: &str, min_depth: usize) -> Option<String> {
    let trimmed = raw.trim().trim_matches('"');
    let path = normalize_path(trimmed).ok()?;
    let text = path.to_string_lossy().to_lowercase();
    (path_depth(&text) >= min_depth).then_some(text)
}

/// Whether two directories are the same or one lies inside the other.
fn directories_related(candidate_dir: &str, entry_dir: &str) -> bool {
    let Some(candidate_dir) = guarded_directory(candidate_dir, 1) else {
        return false;
    };
    let Some(entry_dir) = guarded_directory(entry_dir, 1) else {
        return false;
    };
    if candidate_dir == entry_dir {
        return true;
    }
    (path_depth(&candidate_dir) >= MIN_INSTALL_LOCATION_DEPTH
        && path_is_inside(&candidate_dir, &entry_dir))
        || (path_depth(&entry_dir) >= MIN_INSTALL_LOCATION_DEPTH
            && path_is_inside(&entry_dir, &candidate_dir))
}

/// Normalize a registry install location when it is a narrow directory prefix.
fn install_location_prefix(raw: &str) -> Option<String> {
    guarded_directory(raw, MIN_INSTALL_LOCATION_DEPTH)
}

/// Whether `candidate` lies strictly below `location` on a component boundary.
fn path_is_inside(candidate: &str, location: &str) -> bool {
    candidate.len() > location.len()
        && candidate.starts_with(location)
        && candidate.as_bytes().get(location.len()) == Some(&b'\\')
}

/// Extract an executable path from a `DisplayIcon` value such as `path,0`.
fn registry_icon_path(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let path_part = if let Some(rest) = trimmed.strip_prefix('"') {
        let end = rest.find('"')?;
        rest.get(..end)?
    } else if let Some(index) = trimmed.rfind(',') {
        let suffix = trimmed.get(index + 1..).unwrap_or("").trim();
        let digits = suffix.trim_start_matches('-');
        if !digits.is_empty() && digits.chars().all(|ch| ch.is_ascii_digit()) {
            trimmed.get(..index)?
        } else {
            trimmed
        }
    } else {
        trimmed
    };
    let path = normalize_path(path_part).ok()?;
    Some(path.to_string_lossy().to_lowercase())
}

/// First executable-like token of a command line, unquoted when quoted.
fn command_program_token(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix('"') {
        let end = rest.find('"')?;
        return rest.get(..end);
    }
    trimmed.split_whitespace().next()
}

/// Whether one uninstall command invokes the system Windows Installer.
fn command_is_msiexec(raw: &str) -> bool {
    let Some(token) = command_program_token(raw) else {
        return false;
    };
    let lower = token.to_ascii_lowercase();
    let file = lower.rsplit(['\\', '/']).next().unwrap_or(&lower);
    file == "msiexec" || file == "msiexec.exe"
}

/// Parse one registry uninstall command into an absolute executable and args.
///
/// Quoted paths may contain spaces. Unquoted paths with spaces are split at
/// every whitespace boundary that ends an executable extension; when several
/// prefixes look valid, the first existing uninstaller on disk wins, otherwise
/// the first valid command line is kept.
fn parse_uninstall_command(raw: &str, backend: &dyn ActionBackend) -> Option<(PathBuf, String)> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.chars().count() > MAX_UNINSTALL_COMMAND_CHARS
        || trimmed.chars().any(char::is_control)
    {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix('"') {
        let end = rest.find('"')?;
        let program_text = rest.get(..end)?;
        let arguments = rest.get(end + 1..).unwrap_or("").trim();
        return finish_uninstall_command(program_text, arguments);
    }
    let mut candidates = Vec::new();
    for (index, ch) in trimmed.char_indices() {
        if !ch.is_whitespace() {
            continue;
        }
        let program_text = trimmed.get(..index)?;
        if !has_uninstaller_extension(program_text) {
            continue;
        }
        let arguments = trimmed.get(index..).unwrap_or("").trim();
        if let Some(command) = finish_uninstall_command(program_text, arguments) {
            candidates.push(command);
        }
    }
    if has_uninstaller_extension(trimmed)
        && let Some(command) = finish_uninstall_command(trimmed, "")
    {
        candidates.push(command);
    }
    if candidates.len() <= 1 {
        return candidates.into_iter().next();
    }
    let existing = candidates
        .iter()
        .position(|(program, _)| backend.path_exists(program));
    let index = existing.unwrap_or(0);
    candidates.into_iter().nth(index)
}

/// Whether a program token carries an uninstaller executable extension.
fn has_uninstaller_extension(program_text: &str) -> bool {
    is_uninstaller_executable(Path::new(program_text))
}

/// Validate and normalize one parsed executable and its verbatim arguments.
fn finish_uninstall_command(program_text: &str, arguments: &str) -> Option<(PathBuf, String)> {
    if program_text.is_empty()
        || arguments.chars().count() > MAX_UNINSTALL_ARGUMENTS_CHARS
        || arguments.chars().any(char::is_control)
    {
        return None;
    }
    let program = normalize_path(program_text).ok()?;
    if !is_uninstaller_executable(&program) {
        return None;
    }
    Some((program, arguments.to_owned()))
}

/// Clip a reason to a bounded, control-free user-facing string.
pub(super) fn bound_reason(raw: String) -> String {
    let cleaned = clean_text(&raw, MAX_REASON_CHARS);
    if cleaned.is_empty() {
        String::from("The action is unavailable")
    } else {
        cleaned
    }
}

fn unavailable(reason: impl Into<String>) -> ActionResult {
    ActionResult::Unavailable(bound_reason(reason.into()))
}
