//! Windows toast notifications for the Notifications tab.
//!
//! One worker thread initialises WinRT in the multithreaded apartment, obtains
//! the current `UserNotificationListener`, requests access once and then
//! answers each command with one snapshot: refresh re-reads toasts, and clear
//! all removes them through Windows and re-reads the remaining state. Only
//! toast notifications are read: `GetNotificationsAsync(NotificationKinds::Toast)`
//! is the single source. No notification database, file or network request is
//! involved.
//!
//! Access is the first fact: an unpackaged desktop app is commonly
//! `Unspecified` or `Denied`. In that case the snapshot carries the exact
//! status and an actionable reason instead of fabricated rows. Each item maps
//! the app name/id, title, body, creation time, relative age, clock time and a
//! bounded app-logo thumbnail when the package exposes one.
//!
//! The worker never polls on its own and exits when the command channel closes.
//! Every WinRT failure becomes a typed reason on the snapshot, never a panic.
#![allow(unsafe_code)]

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{Local, Timelike};
use windows::ApplicationModel::AppDisplayInfo;
use windows::ApplicationModel::AppInfo;
use windows::Foundation::{DateTime, Size};
use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapBufferAccessMode, BitmapDecoder, BitmapPixelFormat, SoftwareBitmap,
};
use windows::UI::Notifications::Management::{
    UserNotificationListener, UserNotificationListenerAccessStatus as Status,
};
use windows::UI::Notifications::{NotificationBinding, NotificationKinds, UserNotification};
use windows::Win32::System::WinRT::{
    IMemoryBufferByteAccess, RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize,
};
use windows::core::{HSTRING, Interface};

/// The notification history bound shared with the shell.
pub const MAX_NOTIFICATIONS: usize = 24;

/// Longest title kept from one toast, in characters.
const MAX_TITLE_CHARS: usize = 256;

/// Longest body kept from one toast, in characters.
const MAX_BODY_CHARS: usize = 1_024;

/// Longest accepted app-logo side, in pixels. Larger logos are dropped.
const MAX_ICON_SIDE: u32 = 64;

/// Preferred app-logo side requested from the package.
const ICON_REQUEST_SIDE: f32 = 32.0;

/// Most app logos kept between snapshots.
const MAX_ICON_CACHE: usize = 64;

/// 100-nanosecond ticks in one second.
const TICKS_PER_SECOND: i64 = 10_000_000;

/// Seconds from the Windows FILETIME epoch (1601) to the Unix epoch (1970).
const WINDOWS_TO_UNIX_SECS: i64 = 11_644_473_600;

/// The `ToastGeneric` binding name used by every modern toast.
const TOAST_GENERIC: &str = "ToastGeneric";

/// A request handled by the notification worker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotificationCommand {
    /// Re-read the current toast notifications and send one snapshot.
    Refresh,
    /// Clear every toast through Windows and send the resulting snapshot.
    ClearAll,
}

/// The Windows notification-listener permission at one snapshot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NotificationAccess {
    /// Windows has not decided or the app has no package identity.
    #[default]
    Unspecified,
    /// The listener may read toast notifications.
    Allowed,
    /// The user or Windows denied the listener.
    Denied,
}

impl NotificationAccess {
    /// Map a WinRT access status onto the shell's three honest states.
    fn from_status(status: Status) -> Self {
        if status == Status::Allowed {
            Self::Allowed
        } else if status == Status::Denied {
            Self::Denied
        } else {
            Self::Unspecified
        }
    }

    /// The user-facing reason for a state that cannot show notifications.
    fn reason(self) -> Option<String> {
        match self {
            Self::Allowed => None,
            Self::Denied => Some(String::from(
                "Windows denied notification access. Allow Openotch in Settings > Privacy & security > Notifications.",
            )),
            Self::Unspecified => Some(String::from(
                "Windows has not granted notification access. The user notification listener usually requires a packaged app.",
            )),
        }
    }
}

/// One decoded app logo, shared between snapshots of the same app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotificationIcon {
    /// Decoded width in pixels.
    pub width: u32,
    /// Decoded height in pixels.
    pub height: u32,
    /// Straight-alpha sRGB RGBA8 pixels, shared between snapshots.
    pub rgba: Arc<[u8]>,
}

/// One real toast notification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotificationItem {
    /// The listener's stable notification id.
    pub id: u32,
    /// The app's AppUserModelId, empty when Windows cannot report it.
    pub app_id: String,
    /// The app's display name, or a readable fallback derived from the id.
    pub app_name: String,
    /// The toast title, empty when the binding has no first text element.
    pub title: String,
    /// The remaining toast text joined into one body line.
    pub detail: String,
    /// Creation time as Unix seconds, clamped at zero.
    pub created_unix_secs: u64,
    /// Whole seconds between creation and this snapshot.
    pub age_secs: u64,
    /// Local creation hour, 0-23.
    pub clock_hour: u8,
    /// Local creation minute, 0-59.
    pub clock_minute: u8,
    /// The app logo when the package exposed a bounded one.
    pub icon: Option<NotificationIcon>,
}

/// One observable state of the notification listener.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NotificationSnapshot {
    /// Whether Windows allowed the listener.
    pub access: NotificationAccess,
    /// Newest-first toast notifications, capped at [`MAX_NOTIFICATIONS`].
    pub items: Vec<NotificationItem>,
    /// Why the list is unavailable or empty despite access, when known.
    pub reason: Option<String>,
}

impl NotificationSnapshot {
    /// The honest "nothing read yet" snapshot.
    #[must_use]
    pub fn empty() -> Self {
        Self::default()
    }
}

/// Why the notification worker could not start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotificationError {
    /// The worker thread could not be spawned.
    Spawn,
    /// A WinRT call failed before the worker could read a snapshot.
    Runtime(String),
}

impl fmt::Display for NotificationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn => f.write_str("notification worker thread could not start"),
            Self::Runtime(reason) => write!(f, "notification listener unavailable: {reason}"),
        }
    }
}

impl std::error::Error for NotificationError {}

/// Starts the toast-notification worker.
#[derive(Clone, Copy, Debug, Default)]
pub struct NotificationService;

impl NotificationService {
    /// Start the worker and return its command and snapshot channels.
    ///
    /// The snapshot channel receives exactly one message per command, including
    /// a denied/unspecified snapshot when Windows blocks the listener. The
    /// worker stops when the command sender is dropped.
    ///
    /// # Errors
    ///
    /// Returns [`NotificationError::Spawn`] when the worker thread cannot be created.
    pub fn start()
    -> Result<(Sender<NotificationCommand>, Receiver<NotificationSnapshot>), NotificationError>
    {
        let (command_tx, command_rx) = mpsc::channel();
        let (snapshot_tx, snapshot_rx) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name(String::from("openotch-notifications"))
            .spawn(move || run(command_rx, snapshot_tx));
        if spawned.is_err() {
            return Err(NotificationError::Spawn);
        }
        // The join handle is dropped on purpose: the worker owns its listener
        // for the process lifetime and is stopped by dropping the command sender.
        Ok((command_tx, snapshot_rx))
    }
}

/// The WinRT apartment guard for the worker thread.
struct RuntimeGuard;

impl RuntimeGuard {
    /// Initialise the multithreaded apartment, or report failure by `None`.
    fn init() -> Option<Self> {
        // SAFETY: called once at the start of the worker thread; there is no
        // competing initialisation on this thread.
        let initialised = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
        initialised.is_ok().then_some(Self)
    }
}

impl Drop for RuntimeGuard {
    fn drop(&mut self) {
        // SAFETY: this guard exists only after a successful `RoInitialize` on
        // this thread, so the apartment is still owned here.
        unsafe {
            RoUninitialize();
        }
    }
}

/// Read commands until the channel closes, sending one snapshot per command.
fn run(commands: Receiver<NotificationCommand>, snapshots: Sender<NotificationSnapshot>) {
    let _runtime = RuntimeGuard::init();
    let mut listener: Option<UserNotificationListener> = None;
    let mut access = AccessState::default();
    let mut icons = IconCache::default();

    while let Ok(command) = commands.recv() {
        if listener.is_none() {
            listener = UserNotificationListener::Current().ok();
        }
        let snapshot = match listener.as_ref() {
            Some(current) => match command {
                NotificationCommand::Refresh => read_snapshot(current, &mut access, &mut icons),
                NotificationCommand::ClearAll => clear_snapshot(current, &mut access, &mut icons),
            },
            None => NotificationSnapshot {
                access: NotificationAccess::Unspecified,
                items: Vec::new(),
                reason: Some(String::from(
                    "Windows did not expose the user notification listener to this process.",
                )),
            },
        };
        if snapshots.send(snapshot).is_err() {
            break;
        }
    }
}

/// The one-time access request plus the latest WinRT status.
#[derive(Default)]
struct AccessState {
    requested: bool,
    status: NotificationAccess,
    reason: Option<String>,
}

impl AccessState {
    /// Request access once, then follow `GetAccessStatus` on later refreshes.
    fn refresh(&mut self, listener: &UserNotificationListener) -> NotificationAccess {
        if !self.requested {
            self.requested = true;
            match listener
                .RequestAccessAsync()
                .and_then(|operation| operation.join())
            {
                Ok(status) => {
                    self.status = NotificationAccess::from_status(status);
                    self.reason = self.status.reason();
                }
                Err(error) => {
                    self.status = NotificationAccess::Unspecified;
                    self.reason = Some(format!(
                        "Windows notification access request failed: {error}"
                    ));
                }
            }
            // One line at the boundary: the live probe and a user running from a
            // terminal can see the exact Windows status the UI is showing.
            eprintln!("openotch: notification access status: {:?}", self.status);
            if let Some(reason) = &self.reason {
                eprintln!("openotch: notification access reason: {reason}");
            }
        }
        if let Ok(status) = listener.GetAccessStatus() {
            let status = NotificationAccess::from_status(status);
            if status != self.status {
                self.status = status;
                self.reason = status.reason();
            }
        }
        self.status
    }
}

/// Read the listener once and package the result as a snapshot.
fn read_snapshot(
    listener: &UserNotificationListener,
    access: &mut AccessState,
    icons: &mut IconCache,
) -> NotificationSnapshot {
    let status = access.refresh(listener);
    if status != NotificationAccess::Allowed {
        return unavailable_snapshot(status, access.reason.clone());
    }
    read_allowed_snapshot(listener, icons)
}

/// Clear every toast when the listener is allowed, then report the real state.
fn clear_snapshot(
    listener: &UserNotificationListener,
    access: &mut AccessState,
    icons: &mut IconCache,
) -> NotificationSnapshot {
    let status = access.refresh(listener);
    if status != NotificationAccess::Allowed {
        // An unavailable listener is reported exactly as a refresh would report
        // it; clearing must never invent an empty list.
        return unavailable_snapshot(status, access.reason.clone());
    }
    let clear = listener
        .ClearNotifications()
        .map_err(|error| error.to_string());
    if let Err(error) = &clear {
        eprintln!("openotch: could not clear notifications: {error}");
    }
    let snapshot = read_allowed_snapshot(listener, icons);
    apply_clear_result(snapshot, clear)
}

/// The honest snapshot for a listener that cannot read notifications.
fn unavailable_snapshot(
    access: NotificationAccess,
    reason: Option<String>,
) -> NotificationSnapshot {
    NotificationSnapshot {
        access,
        items: Vec::new(),
        reason,
    }
}

/// Read notifications for an allowed listener, or keep the read failure honest.
fn read_allowed_snapshot(
    listener: &UserNotificationListener,
    icons: &mut IconCache,
) -> NotificationSnapshot {
    match read_items(listener, icons) {
        Ok(items) => NotificationSnapshot {
            access: NotificationAccess::Allowed,
            items,
            reason: None,
        },
        Err(reason) => NotificationSnapshot {
            access: NotificationAccess::Allowed,
            items: Vec::new(),
            reason: Some(reason),
        },
    }
}

/// Apply a clear result to a freshly read snapshot.
///
/// A denied or unspecified listener is returned unchanged: the worker never
/// fabricates a cleared list for a listener it cannot use. For an allowed
/// listener, success keeps the read snapshot's reason (cleared on a normal
/// read), while a failed clear keeps the real re-read items and adds an honest
/// reason the UI can show. Pure so the success, failure and denied cases are
/// unit-tested without Windows.
fn apply_clear_result(
    mut snapshot: NotificationSnapshot,
    clear: Result<(), String>,
) -> NotificationSnapshot {
    if snapshot.access != NotificationAccess::Allowed {
        return snapshot;
    }
    match clear {
        Ok(()) => snapshot,
        Err(reason) => {
            let clear_reason = format!("Could not clear notifications: {reason}");
            snapshot.reason = Some(match snapshot.reason.take() {
                Some(read_reason) => format!("{clear_reason}; {read_reason}"),
                None => clear_reason,
            });
            snapshot
        }
    }
}

/// Read every toast notification, newest first and bounded.
fn read_items(
    listener: &UserNotificationListener,
    icons: &mut IconCache,
) -> Result<Vec<NotificationItem>, String> {
    let operation = listener
        .GetNotificationsAsync(NotificationKinds::Toast)
        .map_err(|error| format!("Windows could not list notifications: {error}"))?;
    let notifications = operation
        .join()
        .map_err(|error| format!("Windows did not finish listing notifications: {error}"))?;
    let count = notifications
        .Size()
        .map_err(|error| format!("Windows did not report the notification count: {error}"))?;
    let now = now_unix_secs();
    let mut items = Vec::with_capacity(count as usize);
    for index in 0..count {
        let Ok(notification) = notifications.GetAt(index) else {
            continue;
        };
        if let Some(item) = map_notification(&notification, now, icons) {
            items.push(item);
        }
    }
    items.sort_by(|left, right| {
        right
            .created_unix_secs
            .cmp(&left.created_unix_secs)
            .then(right.id.cmp(&left.id))
    });
    items.truncate(MAX_NOTIFICATIONS);
    Ok(items)
}

/// Map one WinRT notification, returning `None` only when it has no stable id.
fn map_notification(
    notification: &UserNotification,
    now_unix_secs: u64,
    icons: &mut IconCache,
) -> Option<NotificationItem> {
    let id = notification.Id().ok()?;
    let app_info = notification.AppInfo().ok();
    let (app_id, app_name, icon) = app_details(app_info.as_ref(), icons);
    let (raw_title, raw_detail) = notification_text(notification);
    let title = if raw_title.is_empty() {
        if app_name.is_empty() {
            String::from("Notification")
        } else {
            app_name.clone()
        }
    } else {
        raw_title
    };
    let created_unix_secs = notification
        .CreationTime()
        .map_or(now_unix_secs, unix_secs_from_datetime);
    // A zero stamp means Windows could not report one; show "now" instead of
    // a 1970 clock time.
    let created_unix_secs = if created_unix_secs == 0 {
        now_unix_secs
    } else {
        created_unix_secs
    };
    let (clock_hour, clock_minute) = local_hhmm(created_unix_secs);
    Some(NotificationItem {
        id,
        app_id,
        app_name,
        title,
        detail: raw_detail,
        created_unix_secs,
        age_secs: age_seconds(created_unix_secs, now_unix_secs),
        clock_hour,
        clock_minute,
        icon,
    })
}

/// App id, readable name and bounded logo for one toast.
fn app_details(
    app_info: Option<&AppInfo>,
    icons: &mut IconCache,
) -> (String, String, Option<NotificationIcon>) {
    let Some(app_info) = app_info else {
        return (String::new(), String::new(), None);
    };
    let app_id = app_info
        .AppUserModelId()
        .map(|value| clean_text(&value.to_string_lossy(), MAX_TITLE_CHARS))
        .unwrap_or_default();
    let display = app_info.DisplayInfo().ok();
    let mut app_name = display
        .as_ref()
        .and_then(|info| info.DisplayName().ok())
        .map(|value| clean_text(&value.to_string_lossy(), MAX_TITLE_CHARS))
        .unwrap_or_default();
    if app_name.is_empty() {
        app_name = app_name_from_id(&app_id);
    }
    let icon = display.as_ref().and_then(|info| icons.icon(&app_id, info));
    (app_id, app_name, icon)
}

/// Title and body from the toast's generic binding.
fn notification_text(notification: &UserNotification) -> (String, String) {
    let Ok(toast) = notification.Notification() else {
        return (String::new(), String::new());
    };
    let Ok(visual) = toast.Visual() else {
        return (String::new(), String::new());
    };
    let binding = visual
        .GetBinding(&HSTRING::from(TOAST_GENERIC))
        .or_else(|_| visual.Bindings().and_then(|bindings| bindings.GetAt(0)));
    let Ok(binding) = binding else {
        return (String::new(), String::new());
    };
    text_from_binding(&binding)
}

/// Collect the binding's text elements: first is the title, the rest the body.
fn text_from_binding(binding: &NotificationBinding) -> (String, String) {
    let Ok(elements) = binding.GetTextElements() else {
        return (String::new(), String::new());
    };
    let Ok(count) = elements.Size() else {
        return (String::new(), String::new());
    };
    let mut title = String::new();
    let mut body = String::new();
    for index in 0..count {
        let Ok(element) = elements.GetAt(index) else {
            continue;
        };
        let Ok(text) = element.Text() else {
            continue;
        };
        let text = clean_text(&text.to_string_lossy(), MAX_BODY_CHARS);
        if text.is_empty() {
            continue;
        }
        if title.is_empty() {
            title = text;
        } else if body.is_empty() {
            body = text;
        } else {
            body.push(' ');
            body.push_str(&text);
        }
    }
    (
        clean_text(&title, MAX_TITLE_CHARS),
        clean_text(&body, MAX_BODY_CHARS),
    )
}

/// A readable app name from an AppUserModelId when DisplayName is empty.
fn app_name_from_id(app_id: &str) -> String {
    let base = app_id.split('!').next().unwrap_or(app_id);
    let base = base.rsplit('\\').next().unwrap_or(base);
    let trimmed = base.trim();
    if trimmed.is_empty() {
        String::new()
    } else {
        String::from(trimmed)
    }
}

/// Collapse control characters and truncate to `max_chars` characters.
fn clean_text(value: &str, max_chars: usize) -> String {
    let mut out = String::with_capacity(value.len().min(max_chars.saturating_mul(4)));
    for (count, character) in value.chars().enumerate() {
        if count >= max_chars {
            break;
        }
        let character = if character.is_control() {
            ' '
        } else {
            character
        };
        out.push(character);
    }
    out.trim().to_string()
}

/// Convert a WinRT `DateTime` to Unix seconds, clamped at the Unix epoch.
fn unix_secs_from_datetime(time: DateTime) -> u64 {
    unix_secs_from_ticks(time.UniversalTime)
}

/// Convert 100 ns Windows ticks to Unix seconds, clamped at zero.
fn unix_secs_from_ticks(ticks: i64) -> u64 {
    let seconds = ticks / TICKS_PER_SECOND;
    let unix = seconds.saturating_sub(WINDOWS_TO_UNIX_SECS);
    u64::try_from(unix).unwrap_or(0)
}

/// The current Unix time in whole seconds.
fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

/// Whole seconds between a timestamp and now, clamped at zero.
fn age_seconds(created_unix_secs: u64, now_unix_secs: u64) -> u64 {
    now_unix_secs.saturating_sub(created_unix_secs)
}

/// The local hour and minute for a Unix timestamp.
fn local_hhmm(unix_secs: u64) -> (u8, u8) {
    let Ok(unix) = i64::try_from(unix_secs) else {
        return (0, 0);
    };
    let Some(utc) = chrono::DateTime::from_timestamp(unix, 0) else {
        return (0, 0);
    };
    let local = utc.with_timezone(&Local);
    (local.hour() as u8, local.minute() as u8)
}

/// Worker-local cache of app logos, bounded by app count.
#[derive(Default)]
struct IconCache {
    entries: HashMap<String, Option<NotificationIcon>>,
}

impl IconCache {
    /// Return the cached logo for this app, decoding it on first sight.
    fn icon(&mut self, app_id: &str, display: &AppDisplayInfo) -> Option<NotificationIcon> {
        let key = if app_id.is_empty() {
            String::from("unknown")
        } else {
            String::from(app_id)
        };
        if let Some(icon) = self.entries.get(&key) {
            return icon.clone();
        }
        if self.entries.len() >= MAX_ICON_CACHE {
            self.entries.clear();
        }
        let icon = decode_logo(display);
        self.entries.insert(key, icon.clone());
        icon
    }
}

/// Decode the package logo into bounded straight-alpha RGBA.
fn decode_logo(display: &AppDisplayInfo) -> Option<NotificationIcon> {
    let size = Size {
        Width: ICON_REQUEST_SIDE,
        Height: ICON_REQUEST_SIDE,
    };
    let reference = display.GetLogo(size).ok()?;
    let stream = reference.OpenReadAsync().ok()?.join().ok()?;
    let decoder = BitmapDecoder::CreateAsync(&stream).ok()?.join().ok()?;
    let bitmap = decoder.GetSoftwareBitmapAsync().ok()?.join().ok()?;
    let converted = SoftwareBitmap::ConvertWithAlpha(
        &bitmap,
        BitmapPixelFormat::Bgra8,
        BitmapAlphaMode::Premultiplied,
    )
    .ok()?;
    let (width, height, bgra) = read_bitmap(&converted)?;
    icon_from_bgra(width, height, &bgra)
}

/// Copy a locked software bitmap out as tightly packed premultiplied BGRA.
fn read_bitmap(bitmap: &SoftwareBitmap) -> Option<(u32, u32, Vec<u8>)> {
    let width = u32::try_from(bitmap.PixelWidth().ok()?).ok()?;
    let height = u32::try_from(bitmap.PixelHeight().ok()?).ok()?;
    if width == 0 || height == 0 {
        return None;
    }
    let buffer = bitmap.LockBuffer(BitmapBufferAccessMode::Read).ok()?;
    let plane = buffer.GetPlaneDescription(0).ok()?;
    let reference = buffer.CreateReference().ok()?;
    // SAFETY: `reference` is the live memory reference of the locked bitmap
    // buffer. The pointer and capacity come back from WinRT and are valid for
    // as long as the lock (held by `buffer`) is alive; every copied byte is
    // bounds-checked against that capacity first.
    let access = reference.cast::<IMemoryBufferByteAccess>().ok()?;
    let mut data = std::ptr::null_mut();
    let mut capacity = 0u32;
    unsafe {
        access.GetBuffer(&mut data, &mut capacity).ok()?;
    }
    if data.is_null() {
        return None;
    }
    let start = usize::try_from(plane.StartIndex).ok()?;
    let stride = usize::try_from(plane.Stride).ok()?;
    let row_bytes = usize::try_from(width).ok()?.checked_mul(4)?;
    let last_row = usize::try_from(height)
        .ok()?
        .checked_sub(1)?
        .checked_mul(stride)?;
    let end = start.checked_add(last_row)?.checked_add(row_bytes)?;
    if end > usize::try_from(capacity).ok()? {
        return None;
    }

    let mut bgra = Vec::with_capacity(row_bytes.checked_mul(usize::try_from(height).ok()?)?);
    for row in 0..usize::try_from(height).ok()? {
        let offset = start + row * stride;
        // SAFETY: `offset..offset + row_bytes` was proven inside `capacity`
        // above, and `data` points at a buffer at least `capacity` bytes long.
        let src = unsafe { std::slice::from_raw_parts(data.add(offset), row_bytes) };
        bgra.extend_from_slice(src);
    }
    Some((width, height, bgra))
}

/// Convert premultiplied BGRA to straight RGBA and reject oversized logos.
fn icon_from_bgra(width: u32, height: u32, bgra: &[u8]) -> Option<NotificationIcon> {
    if width == 0 || height == 0 || width > MAX_ICON_SIDE || height > MAX_ICON_SIDE {
        return None;
    }
    if bgra.len() != usize::try_from(width).ok()? * usize::try_from(height).ok()? * 4 {
        return None;
    }
    let mut rgba = Vec::with_capacity(bgra.len());
    for pixel in bgra.as_chunks::<4>().0 {
        let (b, g, r, a) = (pixel[0], pixel[1], pixel[2], pixel[3]);
        if a == 0 || a == 255 {
            rgba.extend_from_slice(&[r, g, b, a]);
            continue;
        }
        let unpremultiply = |channel: u8| {
            ((u16::from(channel) * 255 + u16::from(a) / 2) / u16::from(a)).min(255) as u8
        };
        rgba.extend_from_slice(&[unpremultiply(r), unpremultiply(g), unpremultiply(b), a]);
    }
    Some(NotificationIcon {
        width,
        height,
        rgba: Arc::from(rgba),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: u32, created: u64) -> NotificationItem {
        NotificationItem {
            id,
            app_id: String::from("App"),
            app_name: String::from("App"),
            title: String::from("Title"),
            detail: String::from("Detail"),
            created_unix_secs: created,
            age_secs: 0,
            clock_hour: 14,
            clock_minute: 32,
            icon: None,
        }
    }

    #[test]
    fn windows_ticks_map_to_unix_and_clamp_before_the_epoch() {
        let unix_epoch = WINDOWS_TO_UNIX_SECS * TICKS_PER_SECOND;
        assert_eq!(unix_secs_from_ticks(unix_epoch), 0);
        assert_eq!(unix_secs_from_ticks(unix_epoch + 90 * TICKS_PER_SECOND), 90);
        assert_eq!(unix_secs_from_ticks(unix_epoch - TICKS_PER_SECOND), 0);
        assert_eq!(unix_secs_from_ticks(i64::MIN), 0);
    }

    #[test]
    fn text_is_cleaned_and_clamped() {
        assert_eq!(clean_text("  hello\nworld  ", 64), "hello world");
        assert_eq!(clean_text("abcdef", 3), "abc");
        assert_eq!(clean_text("a\u{0007}b", 8), "a b");
        assert_eq!(clean_text("   ", 8), "");
    }

    #[test]
    fn app_names_fall_back_to_the_id() {
        assert_eq!(
            app_name_from_id("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"),
            "Microsoft.WindowsCalculator_8wekyb3d8bbwe"
        );
        assert_eq!(app_name_from_id(""), "");
    }

    #[test]
    fn access_reasons_are_honest_and_silent_when_allowed() {
        assert!(NotificationAccess::Allowed.reason().is_none());
        assert!(NotificationAccess::Denied.reason().is_some());
        assert!(NotificationAccess::Unspecified.reason().is_some());
        assert!(
            NotificationAccess::Denied
                .reason()
                .is_some_and(|reason| reason.contains("Settings"))
        );
    }

    #[test]
    fn icons_accept_small_buffers_and_reject_oversized_or_mismatched_ones() {
        let small = vec![10u8, 20, 30, 255];
        let icon = icon_from_bgra(1, 1, &small).expect("a 1x1 RGBA buffer is valid");
        assert_eq!((icon.width, icon.height), (1, 1));
        assert_eq!(&icon.rgba[..], &[30, 20, 10, 255]);
        assert!(
            icon_from_bgra(MAX_ICON_SIDE + 1, 1, &small).is_none(),
            "an oversized logo is dropped"
        );
        assert!(
            icon_from_bgra(2, 2, &small).is_none(),
            "a short buffer is dropped"
        );
        assert!(icon_from_bgra(0, 1, &[]).is_none());
    }

    #[test]
    fn age_seconds_clamp_a_future_timestamp() {
        assert_eq!(age_seconds(100, 250), 150);
        assert_eq!(age_seconds(300, 250), 0);
    }

    #[test]
    fn items_are_sorted_newest_first_and_capped() {
        let mut items: Vec<NotificationItem> = (0..(MAX_NOTIFICATIONS as u32 + 6))
            .map(|id| item(id, u64::from(id)))
            .collect();
        items.reverse();
        items.sort_by(|left, right| {
            right
                .created_unix_secs
                .cmp(&left.created_unix_secs)
                .then(right.id.cmp(&left.id))
        });
        items.truncate(MAX_NOTIFICATIONS);
        assert_eq!(items.len(), MAX_NOTIFICATIONS);
        assert_eq!(items[0].id, MAX_NOTIFICATIONS as u32 + 5);
        assert_eq!(items[MAX_NOTIFICATIONS - 1].id, 6);
    }

    #[test]
    fn empty_snapshot_claims_nothing_and_error_display_names_the_failure() {
        let snapshot = NotificationSnapshot::empty();
        assert_eq!(snapshot.access, NotificationAccess::Unspecified);
        assert!(snapshot.items.is_empty());
        assert!(snapshot.reason.is_none());
        assert!(NotificationError::Spawn.to_string().contains("thread"));
        assert!(
            NotificationError::Runtime(String::from("blocked"))
                .to_string()
                .contains("blocked")
        );
    }

    #[test]
    fn clear_result_reports_failure_and_keeps_denied_snapshots_unchanged() {
        let denied = NotificationSnapshot {
            access: NotificationAccess::Denied,
            items: Vec::new(),
            reason: NotificationAccess::Denied.reason(),
        };
        assert_eq!(
            apply_clear_result(denied.clone(), Ok(())),
            denied,
            "a denied listener is never faked empty by a clear"
        );
        assert_eq!(
            apply_clear_result(denied.clone(), Err(String::from("no access"))),
            denied,
            "a denied listener keeps the same honest reason"
        );
        let unspecified = NotificationSnapshot::empty();
        assert_eq!(
            apply_clear_result(unspecified.clone(), Ok(())),
            unspecified,
            "an unspecified listener keeps its snapshot"
        );

        let allowed = NotificationSnapshot {
            access: NotificationAccess::Allowed,
            items: vec![item(7, 120)],
            reason: None,
        };
        let failed = apply_clear_result(allowed.clone(), Err(String::from("access denied")));
        assert_eq!(
            failed.items, allowed.items,
            "a failed clear keeps the real re-read items"
        );
        assert_eq!(
            failed.reason.as_deref(),
            Some("Could not clear notifications: access denied")
        );

        let read_failed = NotificationSnapshot {
            access: NotificationAccess::Allowed,
            items: Vec::new(),
            reason: Some(String::from("listing failed")),
        };
        let combined = apply_clear_result(read_failed, Err(String::from("access denied")));
        let reason = combined.reason.as_deref().unwrap_or_default();
        assert!(reason.contains("Could not clear notifications: access denied"));
        assert!(reason.contains("listing failed"));
    }

    #[test]
    fn clear_success_leaves_no_clear_reason() {
        let cleared = NotificationSnapshot {
            access: NotificationAccess::Allowed,
            items: Vec::new(),
            reason: None,
        };
        let success = apply_clear_result(cleared, Ok(()));
        assert_eq!(success.access, NotificationAccess::Allowed);
        assert!(success.items.is_empty());
        assert!(success.reason.is_none(), "success clears the reason");
        assert_ne!(
            NotificationCommand::Refresh,
            NotificationCommand::ClearAll,
            "clear all is a distinct command"
        );
    }
}
