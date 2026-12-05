//! The now-playing state shown in the open panel's Media tab.
//!
//! [`MediaState`] mirrors one [`MediaSnapshot`] from the platform worker. It
//! keeps no timer and performs no I/O, so the view and the tests stay pure.

use openotch_platform::media::MediaSnapshot;

/// The visible now-playing state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MediaState {
    /// Track title, empty when nothing is playing.
    pub title: String,
    /// Track artist, empty when nothing is playing.
    pub artist: String,
    /// Whether the session reports itself as playing.
    pub playing: bool,
    /// Playback position in whole seconds.
    pub position_secs: u64,
    /// Track length in whole seconds.
    pub duration_secs: u64,
    /// Whether a media session existed when the snapshot was taken.
    pub available: bool,
}

impl MediaState {
    /// Apply a snapshot and report whether any visible field changed.
    ///
    /// A repeated snapshot allocates nothing and never asks the view to redraw.
    pub fn apply(&mut self, snapshot: MediaSnapshot) -> bool {
        let next = Self {
            title: snapshot.title,
            artist: snapshot.artist,
            playing: snapshot.playing,
            position_secs: snapshot.position_secs,
            duration_secs: snapshot.duration_secs,
            available: snapshot.available,
        };
        if *self == next {
            return false;
        }
        *self = next;
        true
    }

    /// The `position / duration` label, e.g. `1:03 / 3:45`.
    #[must_use]
    pub fn position_label(&self) -> String {
        format_position(self.position_secs, self.duration_secs)
    }
}

/// Format a position and duration as `m:ss / m:ss`, e.g. `1:03 / 3:45`.
#[must_use]
pub fn format_position(position_secs: u64, duration_secs: u64) -> String {
    format!(
        "{}:{:02} / {}:{:02}",
        position_secs / 60,
        position_secs % 60,
        duration_secs / 60,
        duration_secs % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(
        title: &str,
        artist: &str,
        playing: bool,
        position_secs: u64,
        duration_secs: u64,
    ) -> MediaSnapshot {
        MediaSnapshot {
            title: title.to_string(),
            artist: artist.to_string(),
            playing,
            position_secs,
            duration_secs,
            available: true,
            artwork: None,
        }
    }

    #[test]
    fn default_is_the_empty_state() {
        let state = MediaState::default();
        assert!(!state.available);
        assert!(state.title.is_empty());
        assert!(state.artist.is_empty());
        assert!(!state.playing);
        assert_eq!(state.position_label(), "0:00 / 0:00");
    }

    #[test]
    fn apply_reports_only_visible_changes() {
        let mut state = MediaState::default();
        assert!(!state.apply(MediaSnapshot::empty()), "empty on empty");

        assert!(state.apply(snapshot("Track", "Artist", false, 63, 225)));
        assert_eq!(state.title, "Track");
        assert_eq!(state.artist, "Artist");
        assert!(state.available);

        assert!(
            !state.apply(snapshot("Track", "Artist", false, 63, 225)),
            "a repeated snapshot is not visible"
        );

        assert!(
            state.apply(snapshot("Track", "Artist", true, 64, 225)),
            "playback state and position are visible"
        );
    }

    #[test]
    fn format_position_pads_seconds_and_allows_long_minutes() {
        assert_eq!(format_position(63, 225), "1:03 / 3:45");
        assert_eq!(format_position(0, 0), "0:00 / 0:00");
        assert_eq!(format_position(3599, 3600), "59:59 / 60:00");
        assert_eq!(format_position(5, 65), "0:05 / 1:05");
    }
}
