//! Search settings, defaults and sanitization shared with the app config.
//!
//! Serialized names are stable. Missing fields take the D8 defaults, unknown
//! fields are ignored, and invalid enum strings fall back to their defaults so
//! a hand-edited or downgraded file still loads.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Smallest configured file-result limit.
pub const MIN_FILE_LIMIT: u8 = 1;
/// Largest configured file-result limit.
pub const MAX_FILE_LIMIT: u8 = 14;
/// Default file-result limit.
pub const DEFAULT_FILE_LIMIT: u8 = 7;
/// Most drive roots kept in `indexed_drives`.
pub const MAX_INDEXED_DRIVES: usize = 26;
/// Most extra excluded folders kept in `extra_exclusions`.
pub const MAX_EXTRA_EXCLUSIONS: usize = 128;
/// Longest extra excluded folder kept, in bytes.
pub const MAX_EXCLUSION_BYTES: usize = 260;

/// The validated global shortcut chord for HyperSearch.
///
/// The MVP supports only Alt+Space. The wire format is the validated chord
/// string `Alt+Space`; the app maps it to `HotkeyChord::alt_space()`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SearchShortcut {
    /// Alt+Space.
    #[default]
    AltSpace,
}

impl SearchShortcut {
    /// The stable validated chord string written to JSON.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::AltSpace => "Alt+Space",
        }
    }

    fn parse_wire(raw: &str) -> Option<Self> {
        if raw.trim().eq_ignore_ascii_case("Alt+Space") {
            Some(Self::AltSpace)
        } else {
            None
        }
    }
}

impl Serialize for SearchShortcut {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.label())
    }
}

impl<'de> Deserialize<'de> for SearchShortcut {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer).unwrap_or_default();
        Ok(Self::parse_wire(&raw).unwrap_or_default())
    }
}

/// Which web search engine the Web row targets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WebEngine {
    /// Google search.
    #[default]
    Google,
}

impl WebEngine {
    /// The stable lower-case key written to JSON.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Google => "google",
        }
    }

    /// The user-facing engine name.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Google => "Google",
        }
    }

    fn parse_wire(raw: &str) -> Option<Self> {
        if raw.trim().eq_ignore_ascii_case("google") {
            Some(Self::Google)
        } else {
            None
        }
    }
}

impl Serialize for WebEngine {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.key())
    }
}

impl<'de> Deserialize<'de> for WebEngine {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer).unwrap_or_default();
        Ok(Self::parse_wire(&raw).unwrap_or_default())
    }
}

/// Which engine handles a bar search entry press.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SearchEngine {
    /// The real Windows Search surface through Win+S.
    #[default]
    Windows,
    /// Openotch's HyperSearch overlay.
    HyperSearch,
}

impl SearchEngine {
    /// The stable lower-case key written to JSON.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::HyperSearch => "hypersearch",
        }
    }

    /// The user-facing engine name.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Windows => "Windows Search",
            Self::HyperSearch => "HyperSearch",
        }
    }

    fn parse_wire(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        if trimmed.eq_ignore_ascii_case("windows") {
            Some(Self::Windows)
        } else if trimmed.eq_ignore_ascii_case("hypersearch") {
            Some(Self::HyperSearch)
        } else {
            None
        }
    }
}

impl Serialize for SearchEngine {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.key())
    }
}

impl<'de> Deserialize<'de> for SearchEngine {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer).unwrap_or_default();
        Ok(Self::parse_wire(&raw).unwrap_or_default())
    }
}

/// How an uninstall action runs once the user confirms it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum UninstallMode {
    /// Run the app's own uninstaller or MSI package removal directly.
    #[default]
    Direct,
    /// Open Windows Settings at the installed-apps page.
    WindowsSettings,
}

impl UninstallMode {
    /// The stable lower-case wire key written to JSON.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Direct => "direct",
            Self::WindowsSettings => "windows-settings",
        }
    }

    /// The user-facing mode name.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Direct => "Direct",
            Self::WindowsSettings => "Windows Settings",
        }
    }

    fn parse_wire(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        if trimmed.eq_ignore_ascii_case("direct") {
            Some(Self::Direct)
        } else if trimmed.eq_ignore_ascii_case("windows-settings")
            || trimmed.eq_ignore_ascii_case("windowssettings")
        {
            Some(Self::WindowsSettings)
        } else {
            None
        }
    }
}

impl Serialize for UninstallMode {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.key())
    }
}

impl<'de> Deserialize<'de> for UninstallMode {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer).unwrap_or_default();
        Ok(Self::parse_wire(&raw).unwrap_or_default())
    }
}

/// Persisted search preferences (D8 defaults, schema 14 engine and uninstall mode).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchSettings {
    /// Whether HyperSearch is enabled.
    pub hypersearch_enabled: bool,
    /// Whether the global shortcut registers while the app runs.
    pub global_shortcut_enabled: bool,
    /// The validated HyperSearch chord.
    pub shortcut: SearchShortcut,
    /// Maximum Files rows (clamped to 1..=14).
    pub file_limit: u8,
    /// Web search engine.
    pub web_engine: WebEngine,
    /// Whether browser bookmarks are searched.
    pub search_bookmarks: bool,
    /// Whether an empty query shows Recent.
    pub show_recent_when_empty: bool,
    /// Which engine the bar search entry opens (schema 14 source of truth).
    pub bar_search_engine: SearchEngine,
    /// How uninstall actions run once confirmed (schema 14).
    pub uninstall_mode: UninstallMode,
    /// Legacy downgrade mirror: true only while `bar_search_engine` is HyperSearch.
    pub bar_search_opens_hypersearch: bool,
    /// Whether the fast filename index is enabled.
    pub fast_file_index: bool,
    /// Whether selected fixed hard drives are indexed.
    pub index_hard_drives: bool,
    /// Normalized fixed-drive roots such as `c:\`.
    pub indexed_drives: Vec<String>,
    /// Additional absolute excluded folders.
    pub extra_exclusions: Vec<String>,
    /// Reserved for L1; normalize always forces this off.
    pub windows_search_content: bool,
}

impl Default for SearchSettings {
    fn default() -> Self {
        Self {
            hypersearch_enabled: true,
            global_shortcut_enabled: true,
            shortcut: SearchShortcut::AltSpace,
            file_limit: DEFAULT_FILE_LIMIT,
            web_engine: WebEngine::Google,
            search_bookmarks: true,
            show_recent_when_empty: true,
            bar_search_engine: SearchEngine::Windows,
            uninstall_mode: UninstallMode::Direct,
            bar_search_opens_hypersearch: false,
            fast_file_index: true,
            index_hard_drives: false,
            indexed_drives: Vec::new(),
            extra_exclusions: Vec::new(),
            windows_search_content: false,
        }
    }
}

impl SearchSettings {
    /// Clamp and sanitize every field into a valid persisted state.
    ///
    /// Invalid drives and extra exclusions are dropped, lists are deduped and
    /// capped, `windows_search_content` is forced off until L1 exists, and
    /// the legacy mirror is rewritten from the typed bar engine.
    #[must_use]
    pub fn normalize(mut self) -> Self {
        self.file_limit = self.file_limit.clamp(MIN_FILE_LIMIT, MAX_FILE_LIMIT);
        // The typed enums only hold supported values; deserialization maps
        // unknown wire strings to these defaults.
        self.bar_search_opens_hypersearch = self.bar_search_engine == SearchEngine::HyperSearch;
        self.windows_search_content = false;
        self.indexed_drives = normalize_drives(&self.indexed_drives);
        self.extra_exclusions = normalize_exclusions(&self.extra_exclusions);
        self
    }
}

/// Normalize, dedupe and cap fixed-drive roots to `x:\` strings.
#[must_use]
pub fn normalize_drives(raw: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for value in raw {
        if out.len() >= MAX_INDEXED_DRIVES {
            break;
        }
        let Some(drive) = normalize_drive(value) else {
            continue;
        };
        if !out.iter().any(|existing| existing == &drive) {
            out.push(drive);
        }
    }
    out
}

fn normalize_drive(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() < 2 || bytes.len() > 3 {
        return None;
    }
    if !bytes[0].is_ascii_alphabetic() || bytes[1] != b':' {
        return None;
    }
    if bytes.len() == 3 && bytes[2] != b'\\' && bytes[2] != b'/' {
        return None;
    }
    let letter = (bytes[0] as char).to_ascii_lowercase();
    Some(format!("{letter}:\\"))
}

/// Sanitize, dedupe and cap extra excluded folders.
#[must_use]
pub fn normalize_exclusions(raw: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for value in raw {
        if out.len() >= MAX_EXTRA_EXCLUSIONS {
            break;
        }
        let Some(folder) = normalize_exclusion(value) else {
            continue;
        };
        let key = folder.to_lowercase();
        if !out.iter().any(|existing| existing.to_lowercase() == key) {
            out.push(folder);
        }
    }
    out
}

fn normalize_exclusion(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_EXCLUSION_BYTES {
        return None;
    }
    if trimmed.chars().any(char::is_control) {
        return None;
    }
    if !is_absolute_windows_path(trimmed) {
        return None;
    }
    if trimmed
        .split(['\\', '/'])
        .any(|part| part == ".." || part == ".")
    {
        return None;
    }
    let mut normalized = trimmed.replace('/', "\\");
    while normalized.len() > 3 && normalized.ends_with('\\') {
        normalized.pop();
    }
    if normalized.len() > MAX_EXCLUSION_BYTES {
        return None;
    }
    Some(normalized)
}

fn is_absolute_windows_path(value: &str) -> bool {
    let bytes = value.as_bytes();
    let drive_absolute = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/');
    let unc = value.starts_with("\\\\") || value.starts_with("//");
    drive_absolute || (unc && value.len() > 2)
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
