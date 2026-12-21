//! Pure `Shell_NotifyIcon` wire parser, icon model and pixel conversion.
//!
//! Adapted concept and wire protocol from RustyFiles (MIT License, Copyright
//! (c) 2026 Özer Güzel). The 32-bit `TRAYNOTIFYDATAW` layout is parsed,
//! applied to a bounded insertion-ordered icon model and converted from BGRA
//! to straight-alpha RGBA without any Win32 window or message loop, so every
//! rule is unit tested directly.

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::WM_LBUTTONUP;

use super::{MAX_TRAY_ICON_SIDE, TrayIcon, TrayIconImage};

/// `COPYDATASTRUCT.dwData` value carried by `Shell_NotifyIcon`.
pub(super) const SHELL_NOTIFY_ICON_DATA: usize = 1;
/// Signature at the start of `TRAYNOTIFYDATAW`.
const TRAYDATA_SIGNATURE: u32 = 0x3475_3423;
/// Header size before the embedded 32-bit `NOTIFYICONDATAW`: signature + message.
const TRAYDATA_HEADER_LEN: usize = 8;
/// Embedded 32-bit `NOTIFYICONDATAW` offsets, verified against the RustyFiles
/// `tray_wire/notify.rs` layout.
///
/// The full 32-bit layout is: cbSize 0x000, hWnd 0x004, uID 0x008, uFlags
/// 0x00C, uCallbackMessage 0x010, hIcon 0x014, szTip[128] 0x018, dwState
/// 0x118, dwStateMask 0x11C, szInfo[256] 0x120, uTimeout/uVersion 0x320,
/// szInfoTitle[64] 0x324, dwInfoFlags 0x3A4, guidItem[16] 0x3A8 and
/// hBalloonIcon 0x3B8. Only the fields this model stores are read.
const OFF_CBSIZE: usize = 0x000;
const OFF_HWND: usize = 0x004;
const OFF_UID: usize = 0x008;
const OFF_FLAGS: usize = 0x00C;
const OFF_CALLBACK: usize = 0x010;
const OFF_HICON: usize = 0x014;
const OFF_TIP: usize = 0x018;
const TIP_UNITS: usize = 128;
const OFF_TIMEOUT_VERSION: usize = 0x320;
const OFF_GUID: usize = 0x3A8;
/// Full embedded `NOTIFYICONDATAW` size (32-bit layout): ends after `hBalloonIcon`.
const NIC_TOTAL_LEN: usize = 0x3BC;
/// `NIF_MESSAGE`: `uCallbackMessage` is valid.
const NIF_MESSAGE: u32 = 0x1;
/// `NIF_ICON`: `hIcon` is valid.
const NIF_ICON: u32 = 0x2;
/// `NIF_TIP`: `szTip` is valid.
const NIF_TIP: u32 = 0x4;
/// `NIF_GUID`: `guidItem` is valid.
const NIF_GUID: u32 = 0x20;
/// Largest wire payload parsed: the header plus one `NOTIFYICONDATAW`.
pub(super) const MAX_PAYLOAD_BYTES: usize = TRAYDATA_HEADER_LEN + NIC_TOTAL_LEN;
/// Longest icon name or tooltip kept from the wire, in characters.
const MAX_ICON_TEXT_CHARS: usize = 256;
/// Most icons kept in the host model.
const MAX_HOST_ICONS: usize = 64;
/// Fallback icon name when neither tip nor process name is available.
pub(super) const DEFAULT_ICON_NAME: &str = "Tray icon";
/// Bit tag that marks a host-minted icon id (`1 << 62`).
const HOST_ID_TAG: u64 = 1 << 62;

// ---------------------------------------------------------------------------
// Wire format
// ---------------------------------------------------------------------------

/// One `Shell_NotifyIcon` message kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NotifyMessage {
    /// `NIM_ADD` (0).
    Add,
    /// `NIM_MODIFY` (1).
    Modify,
    /// `NIM_DELETE` (2).
    Delete,
    /// `NIM_SETFOCUS` (3), ignored.
    SetFocus,
    /// `NIM_SETVERSION` (4).
    SetVersion,
}

impl NotifyMessage {
    /// Map the raw `dwMessage` value; unknown values are ignored.
    fn from_raw(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::Add),
            1 => Some(Self::Modify),
            2 => Some(Self::Delete),
            3 => Some(Self::SetFocus),
            4 => Some(Self::SetVersion),
            _ => None,
        }
    }
}

/// How one tray icon is identified across notifications.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum IconKey {
    /// A registered GUID (when `NIF_GUID` carried a nonzero GUID).
    Guid([u8; 16]),
    /// Legacy identity: owner window handle low word plus icon uid.
    Owner {
        /// Owner window handle, truncated to its low 32 bits on the wire.
        hwnd: u32,
        /// Caller-defined icon uid.
        uid: u32,
    },
}

/// The fields read from one `WM_COPYDATA` tray notification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ParsedNotification {
    /// Wire `cbSize` when bounds allow; informational only because callers
    /// pass the pointer-size struct they compiled against.
    pub(super) cb_size: Option<u32>,
    /// Message kind.
    pub(super) message: NotifyMessage,
    /// Stable identity key.
    pub(super) key: IconKey,
    /// Owner window handle (low 32 bits).
    pub(super) owner_hwnd: u32,
    /// Caller-defined icon uid.
    pub(super) uid: u32,
    /// `uCallbackMessage` when `NIF_MESSAGE` is set and bounds allow.
    pub(super) callback: Option<u32>,
    /// `hIcon` when `NIF_ICON` is set and bounds allow.
    pub(super) icon_handle: Option<u32>,
    /// Sanitized tip when `NIF_TIP` is set and bounds allow.
    pub(super) tip: Option<String>,
    /// `uVersion` when `NIM_SETVERSION` and bounds allow.
    pub(super) version: Option<u32>,
}

/// Read one little-endian `u32` at `offset` when the field fits.
fn read_u32(data: &[u8], offset: usize) -> Option<u32> {
    let end = offset.checked_add(4)?;
    let bytes = data.get(offset..end)?;
    Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

/// Read one 16-byte GUID at `offset` when the field fits.
fn read_guid(data: &[u8], offset: usize) -> Option<[u8; 16]> {
    let end = offset.checked_add(16)?;
    let bytes = data.get(offset..end)?;
    let mut guid = [0u8; 16];
    guid.copy_from_slice(bytes);
    Some(guid)
}

/// Read a NUL-terminated UTF-16 fixed field; `None` when the field is out of bounds.
fn read_wide_field(data: &[u8], offset: usize, units: usize) -> Option<String> {
    let byte_len = units.checked_mul(2)?;
    let end = offset.checked_add(byte_len)?;
    let bytes = data.get(offset..end)?;
    let mut wide = Vec::with_capacity(units);
    for pair in bytes.as_chunks::<2>().0 {
        let unit = u16::from_le_bytes(*pair);
        if unit == 0 {
            break;
        }
        wide.push(unit);
    }
    Some(sanitize_text(&String::from_utf16_lossy(&wide)))
}

/// Keep a bounded, trimmed, control-free display string.
pub(super) fn sanitize_text(raw: &str) -> String {
    raw.chars()
        .filter(|character| !character.is_control())
        .take(MAX_ICON_TEXT_CHARS)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// Parse one `TRAYNOTIFYDATAW` payload. Returns `None` for foreign copy data.
///
/// Only fields whose `NIF_*` flag is set and whose bytes are inside the payload
/// are read; everything else stays `None` so a short or partial block never
/// reads past the sender's buffer.
pub(super) fn parse_notification(payload: &[u8]) -> Option<ParsedNotification> {
    if read_u32(payload, 0)? != TRAYDATA_SIGNATURE {
        return None;
    }
    let message = NotifyMessage::from_raw(read_u32(payload, 4)?)?;
    let data = payload.get(TRAYDATA_HEADER_LEN..)?;
    let cb_size = read_u32(data, OFF_CBSIZE);
    let owner_hwnd = read_u32(data, OFF_HWND).unwrap_or(0);
    let uid = read_u32(data, OFF_UID).unwrap_or(0);
    let flags = read_u32(data, OFF_FLAGS).unwrap_or(0);
    let callback = (flags & NIF_MESSAGE != 0)
        .then(|| read_u32(data, OFF_CALLBACK))
        .flatten();
    let icon_handle = (flags & NIF_ICON != 0)
        .then(|| read_u32(data, OFF_HICON))
        .flatten();
    let tip = (flags & NIF_TIP != 0)
        .then(|| read_wide_field(data, OFF_TIP, TIP_UNITS))
        .flatten();
    let guid = (flags & NIF_GUID != 0)
        .then(|| read_guid(data, OFF_GUID))
        .flatten();
    let version = (message == NotifyMessage::SetVersion)
        .then(|| read_u32(data, OFF_TIMEOUT_VERSION))
        .flatten();
    let key = match guid {
        Some(value) if value != [0u8; 16] => IconKey::Guid(value),
        _ => IconKey::Owner {
            hwnd: owner_hwnd,
            uid,
        },
    };
    Some(ParsedNotification {
        cb_size,
        message,
        key,
        owner_hwnd,
        uid,
        callback,
        icon_handle,
        tip,
        version,
    })
}

// ---------------------------------------------------------------------------
// Model
// ---------------------------------------------------------------------------

/// One icon tracked by the host model.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct HostIcon {
    /// Opaque host id handed to the shell.
    pub(super) id: u64,
    /// Stable identity key.
    key: IconKey,
    /// Owner window handle low word.
    pub(super) owner_hwnd: u32,
    /// Caller-defined icon uid.
    pub(super) uid: u32,
    /// Callback message posted to the owner window on click.
    pub(super) callback: u32,
    /// Negotiated `NOTIFYICON_VERSION` (0, 3 or 4).
    pub(super) version: u32,
    /// Display name, preferring the wire tip.
    name: String,
    /// Wire tip, when non-empty.
    tooltip: Option<String>,
    /// Extracted straight-alpha RGBA pixels.
    icon: Option<TrayIconImage>,
}

/// Bounded icon model in insertion order.
#[derive(Default)]
pub(super) struct HostModel {
    /// Icons in registration order.
    pub(super) icons: Vec<HostIcon>,
    /// Last minted sequence number.
    next_sequence: u64,
}

/// Mint an opaque host id tagged with [`HOST_ID_TAG`].
fn mint_host_id(sequence: u64) -> u64 {
    let low = sequence & (HOST_ID_TAG - 1);
    HOST_ID_TAG | if low == 0 { 1 } else { low }
}

/// Whether `id` was minted by the tray host rather than a UIA/toolbar probe.
#[must_use]
pub(super) fn is_host_id(id: u64) -> bool {
    id != 0 && (id & HOST_ID_TAG) == HOST_ID_TAG
}

/// Widen a wire handle's low 32 bits the way the 32-bit shell does.
pub(super) fn widen_handle(raw: u32) -> HWND {
    raw as i32 as isize as HWND
}

/// The name and tooltip for a tip value, using the fallback when the tip is empty.
fn icon_name(tip: Option<&str>, fallback: &str) -> (String, Option<String>) {
    match tip {
        Some(value) if !value.is_empty() => (value.to_owned(), Some(value.to_owned())),
        Some(_) => {
            let name = sanitize_text(fallback);
            let name = if name.is_empty() {
                String::from(DEFAULT_ICON_NAME)
            } else {
                name
            };
            (name, None)
        }
        None => (String::new(), None),
    }
}

/// Build one new icon; `None` when the id sequence cannot mint a unique tag.
fn new_icon(
    model: &mut HostModel,
    parsed: &ParsedNotification,
    extracted_icon: Option<TrayIconImage>,
    fallback_name: &str,
) -> HostIcon {
    model.next_sequence = model.next_sequence.wrapping_add(1);
    let (name, tooltip) = match &parsed.tip {
        Some(tip) if !tip.is_empty() => (tip.clone(), Some(tip.clone())),
        _ => {
            let (name, _) = icon_name(Some(""), fallback_name);
            (name, None)
        }
    };
    HostIcon {
        id: mint_host_id(model.next_sequence),
        key: parsed.key,
        owner_hwnd: parsed.owner_hwnd,
        uid: parsed.uid,
        callback: parsed.callback.unwrap_or(0),
        version: 0,
        name,
        tooltip,
        icon: extracted_icon,
    }
}

/// Update one existing icon from the provided fields; returns whether it changed.
fn update_icon(
    existing: &mut HostIcon,
    parsed: &ParsedNotification,
    extracted_icon: Option<TrayIconImage>,
    fallback_name: &str,
) -> bool {
    let mut changed = false;
    if parsed.owner_hwnd != 0 && existing.owner_hwnd != parsed.owner_hwnd {
        existing.owner_hwnd = parsed.owner_hwnd;
        changed = true;
    }
    if parsed.uid != 0 && existing.uid != parsed.uid {
        existing.uid = parsed.uid;
        changed = true;
    }
    if let Some(callback) = parsed.callback
        && existing.callback != callback
    {
        existing.callback = callback;
        changed = true;
    }
    if parsed.icon_handle.is_some() && existing.icon != extracted_icon {
        existing.icon = extracted_icon;
        changed = true;
    }
    if let Some(tip) = &parsed.tip {
        let name = if tip.is_empty() {
            icon_name(Some(""), fallback_name).0
        } else {
            tip.clone()
        };
        let tooltip = if tip.is_empty() {
            None
        } else {
            Some(tip.clone())
        };
        if existing.name != name {
            existing.name = name;
            changed = true;
        }
        if existing.tooltip != tooltip {
            existing.tooltip = tooltip;
            changed = true;
        }
    }
    changed
}

/// Whether a GUID is one of Explorer's own volume/network/power indicators.
fn is_shell_indicator_guid(guid: &[u8; 16]) -> bool {
    let data1 = u32::from_le_bytes([guid[0], guid[1], guid[2], guid[3]]);
    let tail = [
        0xE3, 0x23, 0x29, 0x42, 0x82, 0xC1, 0xE4, 0x1C, 0xB6, 0x7D, 0x5B, 0x9C,
    ];
    (0x7820_AE73..=0x7820_AE75).contains(&data1) && guid.get(4..16) == Some(tail.as_slice())
}

/// Whether a key names one of Explorer's own shell indicators.
pub(super) fn is_shell_indicator_key(key: &IconKey) -> bool {
    matches!(key, IconKey::Guid(guid) if is_shell_indicator_guid(guid))
}

/// Apply one parsed notification to the model.
///
/// Explorer's own volume/network/power indicators are skipped when owned by
/// Explorer, so our tray does not duplicate the bar's own Wi-Fi/volume/battery
/// buttons; third-party icons always stay.
pub(super) fn apply_parsed(
    model: &mut HostModel,
    parsed: &ParsedNotification,
    extracted_icon: Option<TrayIconImage>,
    fallback_name: &str,
    owner_is_explorer: bool,
) -> bool {
    if owner_is_explorer && is_shell_indicator_key(&parsed.key) {
        return false;
    }
    match parsed.message {
        NotifyMessage::Add | NotifyMessage::Modify => {
            if let Some(index) = model.icons.iter().position(|icon| icon.key == parsed.key) {
                update_icon(
                    &mut model.icons[index],
                    parsed,
                    extracted_icon,
                    fallback_name,
                )
            } else if parsed.message == NotifyMessage::Add
                || parsed.icon_handle.is_some()
                || parsed.tip.is_some()
            {
                if model.icons.len() >= MAX_HOST_ICONS {
                    return false;
                }
                let icon = new_icon(model, parsed, extracted_icon, fallback_name);
                model.icons.push(icon);
                true
            } else {
                false
            }
        }
        NotifyMessage::Delete => {
            let before = model.icons.len();
            model.icons.retain(|icon| icon.key != parsed.key);
            model.icons.len() != before
        }
        NotifyMessage::SetVersion => {
            let Some(version) = parsed.version else {
                return false;
            };
            if !matches!(version, 0 | 3 | 4) {
                return false;
            }
            let Some(icon) = model.icons.iter_mut().find(|icon| icon.key == parsed.key) else {
                return false;
            };
            if icon.version == version {
                false
            } else {
                icon.version = version;
                true
            }
        }
        NotifyMessage::SetFocus => false,
    }
}

/// Snapshot the model as shell icons, preserving insertion order.
#[cfg(test)]
fn snapshot_icons(model: &HostModel) -> Vec<TrayIcon> {
    snapshot_icons_where(model, |_| true)
}

/// Snapshot the icons passing one filter, preserving insertion order.
fn snapshot_icons_where(model: &HostModel, keep: impl Fn(&HostIcon) -> bool) -> Vec<TrayIcon> {
    model
        .icons
        .iter()
        .filter(|icon| keep(icon))
        .map(|icon| TrayIcon {
            id: icon.id,
            name: icon.name.clone(),
            tooltip: icon.tooltip.clone(),
            icon: icon.icon.clone(),
        })
        .collect()
}

/// Number of icons currently held by the model.
pub(super) fn icon_count(model: &HostModel) -> usize {
    model.icons.len()
}

/// Snapshot the icons whose owner handle passes `alive`, preserving order.
pub(super) fn snapshot_live_icons(model: &HostModel, alive: impl Fn(u32) -> bool) -> Vec<TrayIcon> {
    snapshot_icons_where(model, |icon| alive(icon.owner_hwnd))
}

/// The click message posted to an owner window, by negotiated icon version.
///
/// Version 4 packs the icon id into the high word of `lParam` and passes
/// coordinates in `wParam`; earlier versions pass the uid in `wParam` and the
/// mouse message in `lParam`, as the RustyFiles protocol documents.
pub(super) fn click_message(uid: u32, version: u32) -> (WPARAM, LPARAM) {
    if version >= 4 {
        let packed = ((uid & 0xFFFF) << 16) | WM_LBUTTONUP;
        (0, packed as i32 as LPARAM)
    } else {
        (uid as WPARAM, WM_LBUTTONUP as LPARAM)
    }
}

/// The local answer when no next `Shell_TrayWnd` host exists.
fn local_copy_data_answer(dw_data: usize) -> LRESULT {
    if dw_data == SHELL_NOTIFY_ICON_DATA {
        1
    } else {
        0
    }
}

/// The result returned to the sender: the next host's answer when it accepted
/// the message, otherwise the local answer.
pub(super) fn resolve_copy_data_result(forwarded: Option<LRESULT>, dw_data: usize) -> LRESULT {
    forwarded.unwrap_or_else(|| local_copy_data_answer(dw_data))
}

// ---------------------------------------------------------------------------
// Pixel conversion
// ---------------------------------------------------------------------------

/// Convert top-down BGRA bytes to straight-alpha RGBA.
pub(super) fn bgra_to_rgba(bgra: &[u8]) -> Vec<u8> {
    let mut rgba = Vec::with_capacity(bgra.len());
    for pixel in bgra.as_chunks::<4>().0 {
        rgba.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
    }
    rgba
}

/// Read one AND-mask bit (1 = transparent) from a 1-bpp top-down DIB.
fn mask_bit(bits: &[u8], stride: usize, x: u32, y: u32) -> bool {
    let Some(byte_index) = (y as usize)
        .checked_mul(stride)
        .and_then(|row| row.checked_add((x as usize) / 8))
    else {
        return false;
    };
    bits.get(byte_index)
        .is_some_and(|byte| byte & (0x80 >> ((x as usize) % 8)) != 0)
}

/// Apply a 1-bpp AND mask to RGBA alpha: mask bit 1 becomes transparent.
pub(super) fn apply_mask_alpha(
    rgba: &mut [u8],
    bits: &[u8],
    stride: usize,
    width: u32,
    height: u32,
) {
    for y in 0..height {
        for x in 0..width {
            let index = (y as usize * width as usize + x as usize) * 4 + 3;
            if let Some(alpha) = rgba.get_mut(index) {
                *alpha = if mask_bit(bits, stride, x, y) { 0 } else { 255 };
            }
        }
    }
}

/// Bound an RGBA buffer to the tray icon size, downscaling nearest-neighbour.
pub(super) fn fit_tray_icon(rgba: Vec<u8>, width: u32, height: u32) -> Option<TrayIconImage> {
    if width == 0 || height == 0 {
        return None;
    }
    let expected = (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(4)?;
    if rgba.len() != expected {
        return None;
    }
    let max_side = MAX_TRAY_ICON_SIDE;
    let (out_width, out_height, data) = if width <= max_side && height <= max_side {
        (width, height, rgba)
    } else {
        let scale = max_side as f32 / width.max(height) as f32;
        let out_width = ((width as f32 * scale).round() as u32).clamp(1, max_side);
        let out_height = ((height as f32 * scale).round() as u32).clamp(1, max_side);
        let mut out = vec![0u8; out_width as usize * out_height as usize * 4];
        for y in 0..out_height {
            let source_y = (u64::from(y) * u64::from(height) / u64::from(out_height)) as u32;
            for x in 0..out_width {
                let source_x = (u64::from(x) * u64::from(width) / u64::from(out_width)) as u32;
                let source = (source_y as usize * width as usize + source_x as usize) * 4;
                let destination = (y as usize * out_width as usize + x as usize) * 4;
                if let (Some(pixel), Some(slot)) = (
                    rgba.get(source..source + 4),
                    out.get_mut(destination..destination + 4),
                ) {
                    slot.copy_from_slice(pixel);
                }
            }
        }
        (out_width, out_height, out)
    };
    let image = TrayIconImage {
        width: out_width,
        height: out_height,
        rgba: data,
    };
    image.is_valid().then_some(image)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_u32(data: &mut [u8], offset: usize, value: u32) {
        if let Some(slot) = data.get_mut(offset..offset + 4) {
            slot.copy_from_slice(&value.to_le_bytes());
        }
    }

    fn write_wide(data: &mut [u8], offset: usize, units: usize, text: &str) {
        let encoded: Vec<u16> = text.encode_utf16().take(units).collect();
        for (index, unit) in encoded.iter().enumerate() {
            let at = offset + index * 2;
            if let Some(slot) = data.get_mut(at..at + 2) {
                slot.copy_from_slice(&unit.to_le_bytes());
            }
        }
    }

    struct Block {
        flags: u32,
        hwnd: u32,
        uid: u32,
        callback: u32,
        hicon: u32,
        tip: String,
        guid: Option<[u8; 16]>,
        version: Option<u32>,
    }

    impl Block {
        fn new(hwnd: u32, uid: u32, tip: &str) -> Self {
            Self {
                flags: NIF_TIP,
                hwnd,
                uid,
                callback: 0,
                hicon: 0,
                tip: String::from(tip),
                guid: None,
                version: None,
            }
        }
    }

    fn nic_data(block: &Block) -> Vec<u8> {
        let mut data = vec![0u8; NIC_TOTAL_LEN];
        write_u32(&mut data, OFF_CBSIZE, NIC_TOTAL_LEN as u32);
        write_u32(&mut data, OFF_HWND, block.hwnd);
        write_u32(&mut data, OFF_UID, block.uid);
        write_u32(&mut data, OFF_FLAGS, block.flags);
        if block.flags & NIF_MESSAGE != 0 {
            write_u32(&mut data, OFF_CALLBACK, block.callback);
        }
        if block.flags & NIF_ICON != 0 {
            write_u32(&mut data, OFF_HICON, block.hicon);
        }
        if block.flags & NIF_TIP != 0 {
            write_wide(&mut data, OFF_TIP, TIP_UNITS, &block.tip);
        }
        if let Some(guid) = &block.guid
            && let Some(slot) = data.get_mut(OFF_GUID..OFF_GUID + 16)
        {
            slot.copy_from_slice(guid);
        }
        if let Some(version) = block.version {
            write_u32(&mut data, OFF_TIMEOUT_VERSION, version);
        }
        data
    }

    fn payload(message: u32, block: &Block) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(TRAYDATA_HEADER_LEN + NIC_TOTAL_LEN);
        bytes.extend_from_slice(&TRAYDATA_SIGNATURE.to_le_bytes());
        bytes.extend_from_slice(&message.to_le_bytes());
        bytes.extend_from_slice(&nic_data(block));
        bytes
    }

    fn icon_pixels(width: u32, height: u32, pixel: [u8; 4]) -> TrayIconImage {
        TrayIconImage {
            width,
            height,
            rgba: pixel
                .iter()
                .copied()
                .cycle()
                .take((width * height * 4) as usize)
                .collect(),
        }
    }

    fn shell_guid(data1: u32) -> [u8; 16] {
        let mut guid = [0u8; 16];
        guid[0..4].copy_from_slice(&data1.to_le_bytes());
        guid[4..16].copy_from_slice(&[
            0xE3, 0x23, 0x29, 0x42, 0x82, 0xC1, 0xE4, 0x1C, 0xB6, 0x7D, 0x5B, 0x9C,
        ]);
        guid
    }

    #[test]
    fn parse_reads_signature_message_and_flag_gated_fields() {
        let block = Block {
            flags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_GUID,
            hwnd: 0x0001_2345,
            uid: 7,
            callback: 0x8001,
            hicon: 0x2222,
            tip: String::from("Docker Desktop"),
            guid: Some([9u8; 16]),
            version: None,
        };
        let parsed = parse_notification(&payload(0, &block)).expect("tray payload");
        assert_eq!(parsed.message, NotifyMessage::Add);
        assert_eq!(parsed.key, IconKey::Guid([9u8; 16]));
        assert_eq!(parsed.owner_hwnd, 0x0001_2345);
        assert_eq!(parsed.uid, 7);
        assert_eq!(parsed.callback, Some(0x8001));
        assert_eq!(parsed.icon_handle, Some(0x2222));
        assert_eq!(parsed.tip.as_deref(), Some("Docker Desktop"));
        assert_eq!(parsed.version, None);

        // Fields without their flags are never read, even though the bytes exist.
        let mut clear = Block::new(0x10, 3, "");
        clear.flags = NIF_TIP;
        let parsed = parse_notification(&payload(1, &clear)).expect("modify payload");
        assert_eq!(parsed.message, NotifyMessage::Modify);
        assert_eq!(parsed.callback, None);
        assert_eq!(parsed.icon_handle, None);
        assert_eq!(parsed.key, IconKey::Owner { hwnd: 0x10, uid: 3 });

        let mut foreign = payload(0, &block);
        write_u32(&mut foreign, 0, 0x1234_5678);
        assert!(
            parse_notification(&foreign).is_none(),
            "foreign signature ignored"
        );
        assert!(
            parse_notification(&payload(9, &block)).is_none(),
            "unknown message ignored"
        );
        assert!(parse_notification(&[]).is_none());
    }

    #[test]
    fn parse_keys_by_nonzero_guid_else_owner_and_widens_handles() {
        let mut zero = Block::new(0x20, 4, "USB");
        zero.flags = NIF_TIP | NIF_GUID;
        zero.guid = Some([0u8; 16]);
        let parsed = parse_notification(&payload(0, &zero)).expect("zero guid");
        assert_eq!(parsed.key, IconKey::Owner { hwnd: 0x20, uid: 4 });
        assert_eq!(
            widen_handle(0x8000_0001) as isize,
            0xFFFF_FFFF_8000_0001u64 as isize
        );
        assert_eq!(widen_handle(0x1234) as isize, 0x1234);
    }

    #[test]
    fn parse_respects_bounds_and_sanitizes_tips() {
        let mut block = Block::new(0x10, 1, "  USB\u{0007} eject  ");
        block.flags = NIF_TIP;
        let full = payload(0, &block);
        let parsed = parse_notification(&full).expect("full payload");
        assert_eq!(parsed.tip.as_deref(), Some("USB eject"));
        assert_eq!(
            parsed.callback, None,
            "NIF_MESSAGE is not set so the field is never read"
        );
        assert_eq!(
            parsed.icon_handle, None,
            "NIF_ICON is not set so the field is never read"
        );

        // Truncate inside the tip field: tip and GUID lie beyond the bounds.
        let mut partial = Block::new(0x10, 1, "USB");
        partial.flags = NIF_TIP | NIF_GUID;
        partial.guid = Some([5u8; 16]);
        let full = payload(0, &partial);
        let short = &full[..TRAYDATA_HEADER_LEN + OFF_TIP + 8];
        let parsed = parse_notification(short).expect("short payload still parses identity");
        assert_eq!(parsed.tip, None);
        assert_eq!(parsed.icon_handle, None);
        assert_eq!(parsed.key, IconKey::Owner { hwnd: 0x10, uid: 1 });

        // A full-width tip without a NUL terminator is bounded to 128 units.
        let mut long = Block::new(0x10, 1, &"a".repeat(300));
        long.flags = NIF_TIP;
        let parsed = parse_notification(&payload(0, &long)).expect("long tip");
        assert_eq!(parsed.tip.as_deref().map(str::len), Some(128));
        assert_eq!(
            sanitize_text(&"b".repeat(400)).chars().count(),
            MAX_ICON_TEXT_CHARS
        );
        assert_eq!(
            sanitize_text(
                "  
	 "
            ),
            ""
        );
    }

    #[test]
    fn model_add_modify_delete_and_version_state_machine() {
        let mut model = HostModel::default();
        let add = Block {
            flags: NIF_TIP | NIF_MESSAGE | NIF_ICON,
            hwnd: 0x100,
            uid: 5,
            callback: 0x8001,
            hicon: 0x55,
            tip: String::from("Docker Desktop"),
            guid: None,
            version: None,
        };
        let parsed = parse_notification(&payload(0, &add)).expect("add");
        let pixels = icon_pixels(2, 2, [1, 2, 3, 255]);
        assert!(apply_parsed(
            &mut model,
            &parsed,
            Some(pixels.clone()),
            "",
            false
        ));
        assert_eq!(model.icons.len(), 1);
        let first_id = model.icons[0].id;
        assert!(is_host_id(first_id));
        assert_eq!(model.icons[0].name, "Docker Desktop");
        assert_eq!(model.icons[0].tooltip.as_deref(), Some("Docker Desktop"));
        assert_eq!(model.icons[0].callback, 0x8001);
        assert_eq!(model.icons[0].icon, Some(pixels.clone()));

        // Re-adding the same key updates rather than duplicating.
        let mut update = Block::new(0x100, 5, "Docker");
        update.flags = NIF_TIP | NIF_MESSAGE;
        update.callback = 0x9001;
        let parsed = parse_notification(&payload(0, &update)).expect("re-add");
        assert!(apply_parsed(&mut model, &parsed, None, "", false));
        assert_eq!(model.icons.len(), 1);
        assert_eq!(
            model.icons[0].id, first_id,
            "the id is stable across updates"
        );
        assert_eq!(model.icons[0].name, "Docker");
        assert_eq!(model.icons[0].callback, 0x9001);
        assert_eq!(
            model.icons[0].icon,
            Some(pixels.clone()),
            "NIF_ICON absent keeps pixels"
        );

        // NIF_ICON with a zero handle clears pixels; failed extraction stores None.
        let mut clear_icon = Block::new(0x100, 5, "");
        clear_icon.flags = NIF_ICON;
        clear_icon.hicon = 0;
        let parsed = parse_notification(&payload(1, &clear_icon)).expect("clear icon");
        assert!(apply_parsed(&mut model, &parsed, None, "", false));
        assert_eq!(model.icons[0].icon, None);
        assert_eq!(
            model.icons[0].name, "Docker",
            "no NIF_TIP keeps the previous name"
        );

        // Version negotiation accepts 0/3/4 and ignores unknown versions.
        let mut version = Block::new(0x100, 5, "");
        version.flags = 0;
        version.version = Some(4);
        let parsed = parse_notification(&payload(4, &version)).expect("set version");
        assert!(apply_parsed(&mut model, &parsed, None, "", false));
        assert_eq!(model.icons[0].version, 4);
        version.version = Some(2);
        let parsed = parse_notification(&payload(4, &version)).expect("bad version");
        assert!(!apply_parsed(&mut model, &parsed, None, "", false));
        assert_eq!(model.icons[0].version, 4);

        // Unknown modify without icon/tip is ignored; with tip it is adopted.
        let mut unknown = Block::new(0x999, 1, "");
        unknown.flags = NIF_MESSAGE;
        let parsed = parse_notification(&payload(1, &unknown)).expect("bare modify");
        assert!(!apply_parsed(&mut model, &parsed, None, "", false));
        assert_eq!(model.icons.len(), 1);
        let parsed = parse_notification(&payload(1, &Block::new(0x999, 1, "Sync"))).expect("adopt");
        assert!(apply_parsed(&mut model, &parsed, None, "", false));
        assert_eq!(model.icons.len(), 2);

        // Delete removes only the matching key; a repeat delete changes nothing.
        let parsed = parse_notification(&payload(2, &Block::new(0x100, 5, ""))).expect("delete");
        assert!(apply_parsed(&mut model, &parsed, None, "", false));
        assert_eq!(model.icons.len(), 1);
        assert!(!apply_parsed(&mut model, &parsed, None, "", false));

        // SetFocus is ignored.
        let parsed = parse_notification(&payload(3, &Block::new(0x999, 1, ""))).expect("focus");
        assert!(!apply_parsed(&mut model, &parsed, None, "", false));
    }

    #[test]
    fn guid_keys_modify_and_delete_independently_of_owner_key() {
        let mut model = HostModel::default();
        let mut guid_block = Block::new(0x200, 0, "GUID icon");
        guid_block.flags = NIF_TIP | NIF_GUID;
        guid_block.guid = Some([0xAB; 16]);
        let parsed = parse_notification(&payload(0, &guid_block)).expect("guid add");
        assert!(apply_parsed(&mut model, &parsed, None, "", false));
        let owner_block = Block::new(0x200, 0, "Owner icon");
        let parsed = parse_notification(&payload(0, &owner_block)).expect("owner add");
        assert!(apply_parsed(&mut model, &parsed, None, "", false));
        assert_eq!(model.icons.len(), 2, "GUID and owner keys are distinct");

        let mut guid_update = Block::new(0x200, 0, "Renamed");
        guid_update.flags = NIF_TIP | NIF_GUID;
        guid_update.guid = Some([0xAB; 16]);
        let parsed = parse_notification(&payload(1, &guid_update)).expect("guid modify");
        assert!(apply_parsed(&mut model, &parsed, None, "", false));
        assert_eq!(model.icons[0].name, "Renamed");
        assert_eq!(model.icons[1].name, "Owner icon");

        let parsed = parse_notification(&payload(2, &guid_update)).expect("guid delete");
        assert!(apply_parsed(&mut model, &parsed, None, "", false));
        assert_eq!(model.icons.len(), 1);
        assert_eq!(
            model.icons[0].key,
            IconKey::Owner {
                hwnd: 0x200,
                uid: 0
            }
        );
    }

    #[test]
    fn empty_tip_falls_back_to_executable_name_or_default() {
        let mut model = HostModel::default();
        let parsed = parse_notification(&payload(0, &Block::new(0x30, 1, ""))).expect("empty tip");
        assert!(apply_parsed(&mut model, &parsed, None, "OneDrive", false));
        assert_eq!(model.icons[0].name, "OneDrive");
        assert_eq!(model.icons[0].tooltip, None);

        let parsed = parse_notification(&payload(0, &Block::new(0x31, 1, ""))).expect("empty tip");
        assert!(apply_parsed(&mut model, &parsed, None, "", false));
        assert_eq!(model.icons[1].name, DEFAULT_ICON_NAME);
    }

    #[test]
    fn explorer_shell_indicator_guids_are_skipped_only_for_explorer() {
        for data1 in [0x7820_AE73, 0x7820_AE74, 0x7820_AE75] {
            assert!(is_shell_indicator_guid(&shell_guid(data1)));
        }
        assert!(!is_shell_indicator_guid(&shell_guid(0x7820_AE76)));
        assert!(!is_shell_indicator_guid(&[0u8; 16]));

        let mut block = Block::new(0x40, 0, "Network");
        block.flags = NIF_TIP | NIF_GUID;
        block.guid = Some(shell_guid(0x7820_AE73));
        let parsed = parse_notification(&payload(0, &block)).expect("indicator");
        let mut model = HostModel::default();
        assert!(
            !apply_parsed(&mut model, &parsed, None, "", true),
            "Explorer's own indicator is filtered"
        );
        assert!(model.icons.is_empty());
        assert!(apply_parsed(&mut model, &parsed, None, "", false));
        assert_eq!(
            model.icons.len(),
            1,
            "the same GUID from another owner stays"
        );

        let mut third_party = block;
        third_party.guid = Some([0x11; 16]);
        let parsed = parse_notification(&payload(0, &third_party)).expect("third party");
        assert!(apply_parsed(&mut model, &parsed, None, "", true));
        assert_eq!(model.icons.len(), 2);
    }

    #[test]
    fn model_caps_at_64_icons_and_snapshots_in_insertion_order() {
        let mut model = HostModel::default();
        for index in 0..(MAX_HOST_ICONS + 5) {
            let parsed = parse_notification(&payload(
                0,
                &Block::new(0x50 + index as u32, 1, &format!("Icon {index}")),
            ))
            .expect("add");
            apply_parsed(&mut model, &parsed, None, "", false);
        }
        assert_eq!(model.icons.len(), MAX_HOST_ICONS);
        let snapshot = snapshot_icons(&model);
        assert_eq!(snapshot.len(), MAX_HOST_ICONS);
        assert_eq!(snapshot[0].name, "Icon 0");
        assert_eq!(snapshot[MAX_HOST_ICONS - 1].name, "Icon 63");
        let unique: std::collections::BTreeSet<u64> = snapshot.iter().map(|icon| icon.id).collect();
        assert_eq!(unique.len(), MAX_HOST_ICONS);
        assert!(snapshot.iter().all(|icon| is_host_id(icon.id)));
    }

    #[test]
    fn snapshot_filter_keeps_insertion_order_and_skips_dead_owners() {
        let mut model = HostModel::default();
        for (hwnd, name) in [(0x60u32, "Alive"), (0x61, "Gone"), (0x62, "Later")] {
            let parsed = parse_notification(&payload(0, &Block::new(hwnd, 1, name))).expect("add");
            apply_parsed(&mut model, &parsed, None, "", false);
        }
        let kept = snapshot_icons_where(&model, |icon| icon.owner_hwnd != 0x61);
        let names: Vec<&str> = kept.iter().map(|icon| icon.name.as_str()).collect();
        assert_eq!(names, vec!["Alive", "Later"]);
    }

    #[test]
    fn host_ids_are_tagged_and_click_messages_are_version_aware() {
        let id = mint_host_id(9);
        assert!(is_host_id(id));
        assert!(
            is_host_id(mint_host_id(0)),
            "zero sequence still mints a nonzero low word"
        );
        assert!(!is_host_id(0));
        assert!(!is_host_id(1));
        assert!(!is_host_id((1 << 20) + 1));
        assert_eq!(click_message(42, 0), (42, WM_LBUTTONUP as LPARAM));
        assert_eq!(
            click_message(42, 3),
            (42, WM_LBUTTONUP as LPARAM),
            "version 3 keeps the legacy layout"
        );
        assert_eq!(
            click_message(42, 4),
            (0, ((42u32 << 16) | WM_LBUTTONUP) as i32 as LPARAM),
            "version 4 packs the id into lParam's high word"
        );
    }

    #[test]
    fn pixel_conversion_swaps_channels_and_bounds_the_icon() {
        let bgra = [10u8, 20, 30, 255, 1, 2, 3, 128];
        let rgba = bgra_to_rgba(&bgra);
        assert_eq!(rgba, vec![30, 20, 10, 255, 3, 2, 1, 128]);

        assert!(fit_tray_icon(Vec::new(), 0, 0).is_none());
        assert!(
            fit_tray_icon(vec![0; 12], 2, 2).is_none(),
            "short buffer rejected"
        );
        let small = fit_tray_icon(vec![7; 4 * 4 * 4], 4, 4).expect("native size");
        assert_eq!((small.width, small.height), (4, 4));
        assert!(small.is_valid());

        let wide = vec![0xAA; 128 * 64 * 4];
        let fitted = fit_tray_icon(wide, 128, 64).expect("downscaled");
        assert_eq!((fitted.width, fitted.height), (64, 32));
        assert!(fitted.is_valid());
        assert_eq!(fitted.rgba.len(), 64 * 32 * 4);
    }

    #[test]
    fn mask_bits_map_transparency_and_apply_alpha() {
        // 2x2 mask: row 0 = bits 1000_0000, row 1 = 0100_0000, stride 4 bytes.
        let bits = [0x80, 0, 0, 0, 0x40, 0, 0, 0];
        assert!(mask_bit(&bits, 4, 0, 0));
        assert!(!mask_bit(&bits, 4, 1, 0));
        assert!(mask_bit(&bits, 4, 1, 1));
        assert!(!mask_bit(&bits, 4, 2, 1), "out of range reads zero");
        let mut rgba = vec![255u8; 2 * 2 * 4];
        apply_mask_alpha(&mut rgba, &bits, 4, 2, 2);
        assert_eq!(rgba[3], 0, "top-left transparent");
        assert_eq!(rgba[7], 255, "top-right opaque");
        assert_eq!(rgba[11], 255, "bottom-left opaque");
        assert_eq!(rgba[15], 0, "bottom-right transparent");
    }

    #[test]
    fn local_answer_and_forward_resolution_are_explicit() {
        assert_eq!(local_copy_data_answer(1), 1);
        assert_eq!(local_copy_data_answer(2), 0);
        assert_eq!(resolve_copy_data_result(Some(7), 1), 7);
        assert_eq!(
            resolve_copy_data_result(Some(0), 1),
            0,
            "a host's zero answer is kept"
        );
        assert_eq!(resolve_copy_data_result(None, 1), 1);
        assert_eq!(resolve_copy_data_result(None, 9), 0);
    }
}
