//! Versioned binary persistence for the filename index.
//!
//! The file has a fixed header (magic, version, flags, entry count, payload
//! length, saved time, roots signature, journal cursor, FNV-1a checksum) and a
//! bounded payload of length-prefixed entries. Writes go to a temp file, sync
//! and rename over `search-index.bin`. Corrupt, wrong-version, oversized and
//! non-UTF-8 files are rejected without panicking; callers rebuild instead.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use super::super::types::SearchFile;
use super::usn::JournalCursor;
use super::walk::{
    MAX_INDEX_DISK_BYTES, MAX_INDEX_ENTRIES, MAX_INDEX_MEMORY_BYTES, MAX_INDEX_NAME_CHARS,
    MAX_INDEX_PATH_CHARS, entry_memory_bytes,
};

/// File name of the persisted filename index under the app data directory.
pub const SEARCH_INDEX_FILE_NAME: &str = "search-index.bin";
/// Temporary sibling used for atomic replacement.
pub const SEARCH_INDEX_TEMP_NAME: &str = "search-index.bin.tmp";
/// Format magic written at the start of every index file.
pub const INDEX_FORMAT_MAGIC: [u8; 8] = *b"OTIDX\0\0\0";
/// Current binary format version.
pub const INDEX_FORMAT_VERSION: u32 = 1;

const HEADER_LEN: usize = 64;
const ENTRY_HEADER_LEN: usize = 7;
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// Metadata stored in the header alongside the entries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StoreMeta {
    /// Unix seconds when the index was saved.
    pub saved_unix: u64,
    /// USN journal cursor, when the index was reconciled from a journal.
    pub cursor: Option<JournalCursor>,
    /// Signature of the normalized roots and exclusions this index covers.
    pub roots_signature: u64,
    /// Whether the crawl stopped at a budget or unreadable folder.
    pub partial: bool,
}

/// Complete decoded index file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StoredIndex {
    /// Indexed files and folders.
    pub entries: Vec<SearchFile>,
    /// Unix seconds when the index was saved.
    pub saved_unix: u64,
    /// USN journal cursor, when present.
    pub cursor: Option<JournalCursor>,
    /// Signature of the normalized roots and exclusions this index covers.
    pub roots_signature: u64,
    /// Whether the index was saved as partial.
    pub partial: bool,
}

impl StoredIndex {
    /// Header metadata for this file.
    #[must_use]
    pub fn meta(&self) -> StoreMeta {
        StoreMeta {
            saved_unix: self.saved_unix,
            cursor: self.cursor,
            roots_signature: self.roots_signature,
            partial: self.partial,
        }
    }
}

/// Why loading or saving the binary index failed.
#[derive(Debug)]
pub enum IndexStoreError {
    /// Reading, writing, syncing or renaming failed.
    Io(io::Error),
    /// The header magic was not `OTIDX`.
    InvalidMagic,
    /// The header version is not supported by this build.
    UnsupportedVersion(u32),
    /// A structural bound or UTF-8 validation failed.
    Corrupt(&'static str),
    /// The checksum did not match the header and payload.
    ChecksumMismatch,
    /// The encoded file exceeded the 128 MiB disk cap.
    Oversized,
    /// The header declared more than 250,000 entries.
    TooManyEntries,
    /// The decoded entries exceeded the 64 MiB memory cap.
    MemoryLimit,
}

impl std::fmt::Display for IndexStoreError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "index file access failed: {error}"),
            Self::InvalidMagic => formatter.write_str("index file magic is invalid"),
            Self::UnsupportedVersion(version) => {
                write!(formatter, "index file version {version} is not supported")
            }
            Self::Corrupt(reason) => write!(formatter, "index file is corrupt: {reason}"),
            Self::ChecksumMismatch => formatter.write_str("index file checksum does not match"),
            Self::Oversized => formatter.write_str("index file exceeds the 128 MiB limit"),
            Self::TooManyEntries => formatter.write_str("index file declares too many entries"),
            Self::MemoryLimit => {
                formatter.write_str("index entries exceed the 64 MiB memory limit")
            }
        }
    }
}

impl std::error::Error for IndexStoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for IndexStoreError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    let mut raw = [0u8; 4];
    raw.copy_from_slice(&bytes[offset..offset + 4]);
    u32::from_le_bytes(raw)
}

fn read_u64(bytes: &[u8], offset: usize) -> u64 {
    let mut raw = [0u8; 8];
    raw.copy_from_slice(&bytes[offset..offset + 8]);
    u64::from_le_bytes(raw)
}

fn read_i64(bytes: &[u8], offset: usize) -> i64 {
    let mut raw = [0u8; 8];
    raw.copy_from_slice(&bytes[offset..offset + 8]);
    i64::from_le_bytes(raw)
}

fn valid_entry_parts(entry: &SearchFile) -> Result<(), IndexStoreError> {
    if entry.name.is_empty()
        || entry.name.chars().count() > MAX_INDEX_NAME_CHARS
        || entry.name.chars().any(char::is_control)
    {
        return Err(IndexStoreError::Corrupt("invalid entry name"));
    }
    if entry.path.is_empty()
        || entry.path.chars().count() > MAX_INDEX_PATH_CHARS
        || entry.path.chars().any(char::is_control)
    {
        return Err(IndexStoreError::Corrupt("invalid entry path"));
    }
    Ok(())
}

fn encode_iter<'a, I>(entries: I, meta: &StoreMeta) -> Result<Vec<u8>, IndexStoreError>
where
    I: IntoIterator<Item = &'a SearchFile>,
{
    let mut payload: Vec<u8> = Vec::new();
    let mut memory_bytes: usize = 0;
    let mut count: u32 = 0;
    for entry in entries {
        if count >= MAX_INDEX_ENTRIES {
            return Err(IndexStoreError::TooManyEntries);
        }
        valid_entry_parts(entry)?;
        let name_len = u16::try_from(entry.name.len())
            .map_err(|_| IndexStoreError::Corrupt("entry name is too long"))?;
        let path_len = u32::try_from(entry.path.len())
            .map_err(|_| IndexStoreError::Corrupt("entry path is too long"))?;
        let memory_add = entry_memory_bytes(entry.name.len(), entry.path.len());
        memory_bytes = memory_bytes
            .checked_add(memory_add)
            .ok_or(IndexStoreError::MemoryLimit)?;
        if memory_bytes > MAX_INDEX_MEMORY_BYTES {
            return Err(IndexStoreError::MemoryLimit);
        }
        let entry_size = ENTRY_HEADER_LEN + entry.name.len() + entry.path.len();
        let projected = HEADER_LEN
            .checked_add(payload.len())
            .and_then(|len| len.checked_add(entry_size))
            .ok_or(IndexStoreError::Oversized)?;
        if projected > MAX_INDEX_DISK_BYTES {
            return Err(IndexStoreError::Oversized);
        }
        payload.push(u8::from(entry.is_dir));
        payload.extend_from_slice(&name_len.to_le_bytes());
        payload.extend_from_slice(&path_len.to_le_bytes());
        payload.extend_from_slice(entry.name.as_bytes());
        payload.extend_from_slice(entry.path.as_bytes());
        count += 1;
    }
    let mut header = [0u8; HEADER_LEN];
    header[0..8].copy_from_slice(&INDEX_FORMAT_MAGIC);
    header[8..12].copy_from_slice(&INDEX_FORMAT_VERSION.to_le_bytes());
    let flags = u32::from(meta.cursor.is_some()) | (u32::from(meta.partial) << 1);
    header[12..16].copy_from_slice(&flags.to_le_bytes());
    header[16..20].copy_from_slice(&count.to_le_bytes());
    header[20..24].copy_from_slice(&(payload.len() as u32).to_le_bytes());
    header[24..32].copy_from_slice(&meta.saved_unix.to_le_bytes());
    header[32..40].copy_from_slice(&meta.roots_signature.to_le_bytes());
    let (journal_id, next_usn) = meta
        .cursor
        .map_or((0u64, 0i64), |cursor| (cursor.journal_id, cursor.next_usn));
    header[40..48].copy_from_slice(&journal_id.to_le_bytes());
    header[48..56].copy_from_slice(&next_usn.to_le_bytes());
    let checksum = fnv1a_update(fnv1a_update(FNV_OFFSET, &header[..56]), &payload);
    header[56..64].copy_from_slice(&checksum.to_le_bytes());
    let mut out = Vec::with_capacity(HEADER_LEN + payload.len());
    out.extend_from_slice(&header);
    out.extend_from_slice(&payload);
    Ok(out)
}

/// Encode a complete stored index into its versioned binary representation.
///
/// # Errors
///
/// Returns a bound error when the entries exceed the entry, memory or disk cap,
/// or a validation error for invalid entry strings.
pub fn encode(index: &StoredIndex) -> Result<Vec<u8>, IndexStoreError> {
    encode_iter(index.entries.iter(), &index.meta())
}

/// Decode a versioned binary index, rejecting invalid or oversized input.
///
/// # Errors
///
/// Returns an [`IndexStoreError`] for any malformed header, checksum mismatch,
/// unsupported version, invalid UTF-8 or exceeded bound.
pub fn decode(bytes: &[u8]) -> Result<StoredIndex, IndexStoreError> {
    decode_bounded(bytes, MAX_INDEX_DISK_BYTES)
}

fn decode_bounded(bytes: &[u8], max_bytes: usize) -> Result<StoredIndex, IndexStoreError> {
    if bytes.len() > max_bytes || bytes.len() > MAX_INDEX_DISK_BYTES {
        return Err(IndexStoreError::Oversized);
    }
    if bytes.len() < HEADER_LEN {
        return Err(IndexStoreError::Corrupt("truncated header"));
    }
    if bytes[0..8] != INDEX_FORMAT_MAGIC {
        return Err(IndexStoreError::InvalidMagic);
    }
    let version = read_u32(bytes, 8);
    if version != INDEX_FORMAT_VERSION {
        return Err(IndexStoreError::UnsupportedVersion(version));
    }
    let flags = read_u32(bytes, 12);
    if flags & !3 != 0 {
        return Err(IndexStoreError::Corrupt("unknown header flags"));
    }
    let count = read_u32(bytes, 16);
    if count > MAX_INDEX_ENTRIES {
        return Err(IndexStoreError::TooManyEntries);
    }
    let payload_len = read_u32(bytes, 20) as usize;
    let payload = bytes
        .get(HEADER_LEN..)
        .ok_or(IndexStoreError::Corrupt("missing payload"))?;
    if payload.len() != payload_len {
        return Err(IndexStoreError::Corrupt("payload length does not match"));
    }
    let expected = read_u64(bytes, 56);
    let actual = fnv1a_update(fnv1a_update(FNV_OFFSET, &bytes[..56]), payload);
    if expected != actual {
        return Err(IndexStoreError::ChecksumMismatch);
    }
    let cursor = if flags & 1 != 0 {
        Some(JournalCursor {
            journal_id: read_u64(bytes, 40),
            next_usn: read_i64(bytes, 48),
        })
    } else {
        None
    };
    let mut entries = Vec::new();
    let mut offset: usize = 0;
    let mut memory_bytes: usize = 0;
    for _ in 0..count {
        let entry_header = payload
            .get(offset..offset.saturating_add(ENTRY_HEADER_LEN))
            .ok_or(IndexStoreError::Corrupt("truncated entry header"))?;
        if entry_header[0] & !1 != 0 {
            return Err(IndexStoreError::Corrupt("unknown entry flags"));
        }
        let is_dir = entry_header[0] & 1 != 0;
        let name_len = usize::from(u16::from_le_bytes([entry_header[1], entry_header[2]]));
        let path_len = u32::from_le_bytes([
            entry_header[3],
            entry_header[4],
            entry_header[5],
            entry_header[6],
        ]) as usize;
        offset += ENTRY_HEADER_LEN;
        let name_end = offset
            .checked_add(name_len)
            .ok_or(IndexStoreError::Corrupt("entry name length overflow"))?;
        let name_bytes = payload
            .get(offset..name_end)
            .ok_or(IndexStoreError::Corrupt("truncated entry name"))?;
        offset = name_end;
        let path_end = offset
            .checked_add(path_len)
            .ok_or(IndexStoreError::Corrupt("entry path length overflow"))?;
        let path_bytes = payload
            .get(offset..path_end)
            .ok_or(IndexStoreError::Corrupt("truncated entry path"))?;
        offset = path_end;
        let name = std::str::from_utf8(name_bytes)
            .map_err(|_| IndexStoreError::Corrupt("entry name is not UTF-8"))?
            .to_owned();
        let path = std::str::from_utf8(path_bytes)
            .map_err(|_| IndexStoreError::Corrupt("entry path is not UTF-8"))?
            .to_owned();
        let entry = SearchFile::new(name, path, is_dir);
        valid_entry_parts(&entry)?;
        let memory_add = entry_memory_bytes(entry.name.len(), entry.path.len());
        memory_bytes = memory_bytes
            .checked_add(memory_add)
            .ok_or(IndexStoreError::MemoryLimit)?;
        if memory_bytes > MAX_INDEX_MEMORY_BYTES {
            return Err(IndexStoreError::MemoryLimit);
        }
        entries.push(entry);
    }
    if offset != payload.len() {
        return Err(IndexStoreError::Corrupt("trailing payload bytes"));
    }
    Ok(StoredIndex {
        entries,
        saved_unix: read_u64(bytes, 24),
        cursor,
        roots_signature: read_u64(bytes, 32),
        partial: flags & 2 != 0,
    })
}

fn replace(temp: &Path, target: &Path) -> Result<(), IndexStoreError> {
    match fs::rename(temp, target) {
        Ok(()) => Ok(()),
        Err(error) => {
            if target.exists() {
                // Windows sharing violations surface here. The temp file is
                // already written and synced; this fallback loses atomicity but
                // keeps the previous data intact until the remove.
                fs::remove_file(target)?;
                fs::rename(temp, target)?;
                Ok(())
            } else {
                Err(IndexStoreError::Io(error))
            }
        }
    }
}

fn write_bytes(dir: &Path, name: &str, bytes: &[u8]) -> Result<(), IndexStoreError> {
    fs::create_dir_all(dir)?;
    let temp = dir.join(SEARCH_INDEX_TEMP_NAME);
    let target = dir.join(name);
    let mut file = fs::File::create(&temp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    replace(&temp, &target)
}

/// Save a complete stored index atomically into `dir/search-index.bin`.
///
/// # Errors
///
/// Returns an encoding, I/O or os error; the previous file stays in place
/// unless the final rename needs the Windows remove fallback.
pub fn save_to(dir: &Path, index: &StoredIndex) -> Result<(), IndexStoreError> {
    let bytes = encode(index)?;
    write_bytes(dir, SEARCH_INDEX_FILE_NAME, &bytes)
}

/// Save a borrowed entry iterator atomically with explicit header metadata.
///
/// # Errors
///
/// Returns an encoding, I/O or os error.
pub(crate) fn save_refs_to<'a, I>(
    dir: &Path,
    entries: I,
    meta: &StoreMeta,
) -> Result<(), IndexStoreError>
where
    I: IntoIterator<Item = &'a SearchFile>,
{
    let bytes = encode_iter(entries, meta)?;
    write_bytes(dir, SEARCH_INDEX_FILE_NAME, &bytes)
}

/// Save an entry slice atomically with explicit header metadata.
///
/// # Errors
///
/// Returns an encoding, I/O or os error.
pub fn save_entries_to(
    dir: &Path,
    entries: &[SearchFile],
    meta: &StoreMeta,
) -> Result<(), IndexStoreError> {
    save_refs_to(dir, entries.iter(), meta)
}

/// Load and validate `dir/search-index.bin`, returning `None` when missing.
///
/// # Errors
///
/// Returns an error when the file is unreadable, oversized, corrupt or from an
/// unsupported format version; callers discard it and rebuild.
pub fn load_from(dir: &Path) -> Result<Option<StoredIndex>, IndexStoreError> {
    let target = dir.join(SEARCH_INDEX_FILE_NAME);
    let metadata = match fs::metadata(&target) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(IndexStoreError::Io(error)),
    };
    if metadata.len() > MAX_INDEX_DISK_BYTES as u64 {
        return Err(IndexStoreError::Oversized);
    }
    let bytes = fs::read(&target)?;
    if bytes.len() > MAX_INDEX_DISK_BYTES {
        return Err(IndexStoreError::Oversized);
    }
    decode(&bytes).map(Some)
}

/// Live app-data directory used by the `search-index.bin` helpers.
#[must_use]
pub fn live_dir() -> PathBuf {
    crate::paths::data_dir()
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
