//! Now-playing data from the Windows System Media Transport Controls (SMTC).
//!
//! One worker thread initialises COM/WinRT in the multithreaded apartment,
//! obtains the session manager and then blocks on the command channel. Each
//! command reads the current session's media properties, playback state and
//! timeline, performs the requested transport action and sends one snapshot.
//! The worker never polls on its own and exits when the command channel closes;
//! every WinRT failure becomes an empty snapshot instead of a panic.
//!
//! Artwork is intentionally out of scope: this module never opens a thumbnail
//! stream, touches the disk or talks to the network.
#![allow(unsafe_code)]

use std::fmt;
use std::sync::mpsc::{self, Receiver, Sender};

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};

/// A request handled by the media worker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaCommand {
    /// Re-read the current session and send a snapshot.
    Refresh,
    /// Pause a playing session, or play a paused one.
    TogglePlayPause,
    /// Ask the current session to skip to the next track.
    Next,
    /// Ask the current session to skip to the previous track.
    Previous,
}

/// One observable state of the current media session.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MediaSnapshot {
    /// Track title, empty when unavailable.
    pub title: String,
    /// Track artist, empty when unavailable.
    pub artist: String,
    /// Whether the session reports itself as playing.
    pub playing: bool,
    /// Playback position in whole seconds.
    pub position_secs: u64,
    /// Track length in whole seconds.
    pub duration_secs: u64,
    /// Whether a media session existed when this snapshot was taken.
    pub available: bool,
}

impl MediaSnapshot {
    /// The honest "nothing playing" snapshot.
    #[must_use]
    pub fn empty() -> Self {
        Self::default()
    }
}

/// Why the media worker could not start or read the session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MediaError {
    /// The worker thread could not be spawned.
    Spawn,
    /// A WinRT call failed.
    Runtime(String),
}

impl fmt::Display for MediaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn => f.write_str("media worker thread could not start"),
            Self::Runtime(reason) => write!(f, "media session unavailable: {reason}"),
        }
    }
}

impl std::error::Error for MediaError {}

/// Starts the now-playing worker.
#[derive(Clone, Copy, Debug, Default)]
pub struct MediaService;

impl MediaService {
    /// Start the worker thread and return its command and snapshot channels.
    ///
    /// The snapshot channel receives one message per command, including an
    /// empty snapshot when no session exists. The worker stops when the command
    /// sender is dropped.
    ///
    /// # Errors
    ///
    /// Returns [`MediaError::Spawn`] when the worker thread cannot be created.
    pub fn start() -> Result<(Sender<MediaCommand>, Receiver<MediaSnapshot>), MediaError> {
        let (command_tx, command_rx) = mpsc::channel();
        let (snapshot_tx, snapshot_rx) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name(String::from("openotch-media"))
            .spawn(move || run(command_rx, snapshot_tx));
        if spawned.is_err() {
            return Err(MediaError::Spawn);
        }
        // The join handle is dropped on purpose: the worker owns its session
        // for the process lifetime and is stopped by dropping the command sender.
        Ok((command_tx, snapshot_rx))
    }
}

/// Number of 100-nanosecond ticks in one second.
const TICKS_PER_SECOND: i64 = 10_000_000;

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
fn run(commands: Receiver<MediaCommand>, snapshots: Sender<MediaSnapshot>) {
    let _runtime = RuntimeGuard::init();
    let mut manager: Option<GlobalSystemMediaTransportControlsSessionManager> = None;

    while let Ok(command) = commands.recv() {
        // A failed request is retried on the next command; the worker stays up
        // so a session that appears later still reaches the panel.
        if manager.is_none() {
            manager = request_manager();
        }
        if let Some(current) = manager.as_ref() {
            // The snapshot below is the source of truth, so a rejected
            // transport request is not fatal and is not logged per press.
            let _ = perform(current, command);
        }
        if snapshots.send(snapshot(manager.as_ref())).is_err() {
            break;
        }
    }
}

/// Ask WinRT for the session manager, or `None` when the call fails.
fn request_manager() -> Option<GlobalSystemMediaTransportControlsSessionManager> {
    GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .ok()?
        .join()
        .ok()
}

/// Perform one transport action against the current session.
fn perform(
    manager: &GlobalSystemMediaTransportControlsSessionManager,
    command: MediaCommand,
) -> Result<(), MediaError> {
    if command == MediaCommand::Refresh {
        return Ok(());
    }
    let session = manager.GetCurrentSession().map_err(runtime_error)?;
    match command {
        MediaCommand::Refresh => Ok(()),
        MediaCommand::TogglePlayPause => {
            let playing = session
                .GetPlaybackInfo()
                .and_then(|info| info.PlaybackStatus())
                .is_ok_and(|status| status == Status::Playing);
            let operation = if playing {
                session.TryPauseAsync()
            } else {
                session.TryPlayAsync()
            };
            // The operation's bool only says whether the source app accepted
            // the request; the snapshot sent afterwards is the real state.
            let _accepted = operation
                .map_err(runtime_error)?
                .join()
                .map_err(runtime_error)?;
            Ok(())
        }
        MediaCommand::Next => {
            let _accepted = session
                .TrySkipNextAsync()
                .map_err(runtime_error)?
                .join()
                .map_err(runtime_error)?;
            Ok(())
        }
        MediaCommand::Previous => {
            let _accepted = session
                .TrySkipPreviousAsync()
                .map_err(runtime_error)?
                .join()
                .map_err(runtime_error)?;
            Ok(())
        }
    }
}

/// Read the current session into a snapshot; no session is an empty snapshot.
fn snapshot(manager: Option<&GlobalSystemMediaTransportControlsSessionManager>) -> MediaSnapshot {
    let Some(manager) = manager else {
        return MediaSnapshot::empty();
    };
    let Ok(session) = manager.GetCurrentSession() else {
        return MediaSnapshot::empty();
    };

    let (title, artist) = media_properties(&session);
    let playing = session
        .GetPlaybackInfo()
        .and_then(|info| info.PlaybackStatus())
        .is_ok_and(|status| status == Status::Playing);
    let (position_secs, duration_secs) = timeline(&session);

    MediaSnapshot {
        title,
        artist,
        playing,
        position_secs,
        duration_secs,
        available: true,
    }
}

/// Title and artist for [session], or empty strings when the read fails.
fn media_properties(session: &GlobalSystemMediaTransportControlsSession) -> (String, String) {
    let properties = session
        .TryGetMediaPropertiesAsync()
        .and_then(|operation| operation.join());
    match properties {
        Ok(properties) => (
            properties
                .Title()
                .map(|value| value.to_string_lossy())
                .unwrap_or_default(),
            properties
                .Artist()
                .map(|value| value.to_string_lossy())
                .unwrap_or_default(),
        ),
        Err(_) => (String::new(), String::new()),
    }
}

/// Position and length for [session], in whole seconds.
fn timeline(session: &GlobalSystemMediaTransportControlsSession) -> (u64, u64) {
    let Ok(timeline) = session.GetTimelineProperties() else {
        return (0, 0);
    };
    let position = timeline.Position().map_or(0, |span| span.Duration);
    let start = timeline.StartTime().map_or(0, |span| span.Duration);
    let end = timeline.EndTime().map_or(0, |span| span.Duration);
    (
        ticks_to_secs(position),
        ticks_to_secs(end.saturating_sub(start)),
    )
}

/// Convert a WinRT `TimeSpan` in 100 ns ticks to whole seconds, clamped at zero.
fn ticks_to_secs(ticks: i64) -> u64 {
    u64::try_from(ticks.max(0) / TICKS_PER_SECOND).unwrap_or(0)
}

/// Map a WinRT error into a typed media error.
fn runtime_error(error: windows::core::Error) -> MediaError {
    MediaError::Runtime(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_convert_to_whole_seconds_and_clamp_negative() {
        assert_eq!(ticks_to_secs(0), 0);
        assert_eq!(ticks_to_secs(TICKS_PER_SECOND - 1), 0);
        assert_eq!(ticks_to_secs(TICKS_PER_SECOND), 1);
        assert_eq!(ticks_to_secs(TICKS_PER_SECOND * 225), 225);
        assert_eq!(ticks_to_secs(-TICKS_PER_SECOND), 0);
    }

    #[test]
    fn empty_snapshot_is_unavailable_and_zeroed() {
        let snapshot = MediaSnapshot::empty();
        assert!(!snapshot.available);
        assert_eq!(snapshot.title, "");
        assert_eq!(snapshot.artist, "");
        assert!(!snapshot.playing);
        assert_eq!(snapshot.position_secs, 0);
        assert_eq!(snapshot.duration_secs, 0);
    }

    #[test]
    fn error_display_names_the_failure() {
        assert!(MediaError::Spawn.to_string().contains("thread"));
        assert!(
            MediaError::Runtime(String::from("no session"))
                .to_string()
                .contains("no session")
        );
    }
}
