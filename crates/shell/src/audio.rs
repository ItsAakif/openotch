//! The output volume and mute state shown in the open panel's Controls tab.
//!
//! [`AudioState`] mirrors one [`AudioSnapshot`] from the platform worker. It
//! keeps no timer and performs no I/O, so the view and the tests stay pure.

use openotch_platform::audio::AudioSnapshot;

/// Highest representable master-volume percentage.
const MAX_VOLUME_PERCENT: u8 = 100;

/// The visible output volume and mute state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AudioState {
    /// Master volume in whole percent, `0..=100`.
    pub volume_percent: u8,
    /// Whether the default render endpoint is muted.
    pub muted: bool,
    /// Whether the endpoint volume and mute state could be read.
    pub available: bool,
    /// Whether a live snapshot has been received since this state was created.
    pub has_sample: bool,
}

impl AudioState {
    /// Apply a snapshot and report whether any field changed.
    ///
    /// A repeated snapshot never asks the view to redraw. The first unavailable
    /// snapshot still flips `has_sample`, but the label stays `Unavailable`.
    pub fn apply(&mut self, snapshot: AudioSnapshot) -> bool {
        let next = Self {
            volume_percent: snapshot.volume_percent.min(MAX_VOLUME_PERCENT),
            muted: snapshot.muted,
            available: snapshot.available,
            has_sample: true,
        };
        if *self == next {
            return false;
        }
        *self = next;
        true
    }

    /// The master-volume text, e.g. `62%`.
    #[must_use]
    pub fn volume_label(&self) -> String {
        format!("{}%", self.volume_percent.min(MAX_VOLUME_PERCENT))
    }

    /// The state text beside the mute control: `Muted`, `On` or `Unavailable`.
    #[must_use]
    pub fn state_label(&self) -> &'static str {
        if !self.available {
            "Unavailable"
        } else if self.muted {
            "Muted"
        } else {
            "On"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_unavailable_until_a_snapshot_arrives() {
        let state = AudioState::default();
        assert!(!state.available);
        assert!(!state.muted);
        assert_eq!(state.volume_percent, 0);
        assert!(!state.has_sample);
        assert_eq!(state.volume_label(), "0%");
        assert_eq!(state.state_label(), "Unavailable");
    }

    #[test]
    fn apply_reports_only_changes_and_tracks_volume_and_mute() {
        let mut state = AudioState::default();
        assert!(state.apply(AudioSnapshot {
            volume_percent: 62,
            muted: true,
            available: true,
            output_name: Some(String::from("Speakers")),
        }));
        assert!(state.available);
        assert!(state.muted);
        assert_eq!(state.volume_percent, 62);
        assert_eq!(state.volume_label(), "62%");
        assert!(state.has_sample);
        assert_eq!(state.state_label(), "Muted");

        assert!(
            !state.apply(AudioSnapshot {
                volume_percent: 62,
                muted: true,
                available: true,
                output_name: Some(String::from("Speakers")),
            }),
            "a repeated snapshot is not a change"
        );

        assert!(state.apply(AudioSnapshot {
            volume_percent: 67,
            muted: false,
            available: true,
            output_name: None,
        }));
        assert_eq!(state.volume_label(), "67%");
        assert_eq!(state.state_label(), "On");
    }

    #[test]
    fn apply_clamps_out_of_range_volume() {
        let mut state = AudioState::default();
        assert!(state.apply(AudioSnapshot {
            volume_percent: 200,
            muted: false,
            available: true,
            output_name: None,
        }));
        assert_eq!(state.volume_percent, MAX_VOLUME_PERCENT);
        assert_eq!(state.volume_label(), "100%");
    }

    #[test]
    fn unavailable_snapshot_clears_the_state() {
        let mut state = AudioState {
            volume_percent: 62,
            muted: true,
            available: true,
            has_sample: true,
        };
        assert!(state.apply(AudioSnapshot::unavailable()));
        assert!(!state.available);
        assert!(!state.muted);
        assert_eq!(state.volume_percent, 0);
        assert_eq!(state.volume_label(), "0%");
        assert_eq!(state.state_label(), "Unavailable");
        assert!(
            !state.apply(AudioSnapshot::unavailable()),
            "the same unavailable read is not a change"
        );
    }
}
