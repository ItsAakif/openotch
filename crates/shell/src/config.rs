//! The persisted shell settings contract.
//!
//! `Settings` is the only JSON shape the app writes. The view types it names
//! (`Shape`, `Surface`, `DisplayChoice`) stay beside the notch state; this
//! module owns the stable field names, defaults and the schema 2 migration.

use openotch_ui::tokens;
use serde::{Deserialize, Deserializer, Serialize};

use crate::notch::{DisplayChoice, Shape, Surface};

/// The settings schema this build writes.
pub const CURRENT_SCHEMA: u32 = 2;

/// The largest persisted hover-open delay, in milliseconds.
pub const MAX_HOVER_OPEN_DELAY_MS: u32 = 1_000;
/// The largest persisted hover-leave delay, in milliseconds.
pub const MAX_HOVER_LEAVE_DELAY_MS: u32 = 2_000;

/// What opens the notch, before any click pins it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OpenTrigger {
    /// The pointer resting over the notch opens it after the hover delay.
    #[default]
    Hover,
    /// Only a press opens it; hovering previews nothing.
    Click,
}

/// The persisted shell settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// Schema version for migrations.
    pub schema: u32,
    /// Which silhouette the surface uses.
    #[serde(default)]
    pub shape: Shape,
    /// Which material preset the notch body uses.
    #[serde(default)]
    pub surface: Surface,
    /// Which monitor the notch overlay is placed on.
    #[serde(default)]
    pub display: DisplayChoice,
    /// Whether Openotch writes the current user's launch-at-login entry.
    #[serde(default)]
    pub launch_at_startup: bool,
    /// Whether Openotch reserves a top strip of the primary work area.
    #[serde(default)]
    pub reserve_space: bool,
    /// Whether screen captures and recordings leave the notch out.
    #[serde(default)]
    pub exclude_from_capture: bool,
    /// Whether hovering or a press opens the notch.
    #[serde(default, deserialize_with = "deserialize_open_on")]
    pub open_on: OpenTrigger,
    /// Delay before a hover opens the notch, in milliseconds.
    #[serde(default = "default_hover_open_delay_ms")]
    pub hover_open_delay_ms: u32,
    /// Delay before a hover that left collapses the notch, in milliseconds.
    #[serde(default = "default_hover_leave_delay_ms")]
    pub hover_leave_delay_ms: u32,
    /// Whether shape motion is instant.
    #[serde(default)]
    pub reduce_motion: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema: CURRENT_SCHEMA,
            shape: Shape::Notch,
            surface: Surface::Black,
            display: DisplayChoice::Primary,
            launch_at_startup: false,
            reserve_space: false,
            exclude_from_capture: false,
            open_on: OpenTrigger::Hover,
            hover_open_delay_ms: default_hover_open_delay_ms(),
            hover_leave_delay_ms: default_hover_leave_delay_ms(),
            reduce_motion: false,
        }
    }
}

impl Settings {
    /// Clamp the motion values and stamp an older file with the current schema.
    ///
    /// Loading never writes. This only changes the in-memory snapshot; the
    /// first real settings change persists the normalized file.
    #[must_use]
    pub fn normalize(mut self) -> Self {
        self.hover_open_delay_ms = self.hover_open_delay_ms.min(MAX_HOVER_OPEN_DELAY_MS);
        self.hover_leave_delay_ms = self.hover_leave_delay_ms.min(MAX_HOVER_LEAVE_DELAY_MS);
        if self.schema < CURRENT_SCHEMA {
            self.schema = CURRENT_SCHEMA;
        }
        self
    }
}

/// The compiled hover-open delay as the persisted default.
#[must_use]
pub const fn default_hover_open_delay_ms() -> u32 {
    tokens::HOVER_OPEN_DELAY_MS as u32
}

/// The compiled hover-leave delay as the persisted default.
#[must_use]
pub const fn default_hover_leave_delay_ms() -> u32 {
    tokens::HOVER_LEAVE_DELAY_MS as u32
}

/// Read an open trigger, falling back to [`OpenTrigger::Hover`] for an unknown
/// string. This keeps a hand-edited or downgraded file loadable.
fn deserialize_open_on<'de, D>(deserializer: D) -> Result<OpenTrigger, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = Option::<String>::deserialize(deserializer)?;
    Ok(match raw.as_deref() {
        Some("click") => OpenTrigger::Click,
        Some("hover") | None => OpenTrigger::Hover,
        Some(_) => OpenTrigger::Hover,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v1_file_loads_and_normalizes_to_schema_two() {
        let v1: Settings = serde_json::from_str(
            r#"{"schema":1,"shape":"island","surface":"glass","display":"followcursor","launch_at_startup":true,"reserve_space":true,"exclude_from_capture":true}"#,
        )
        .expect("a v1 file must still load");
        assert_eq!(v1.schema, 1);
        assert_eq!(v1.shape, Shape::Island);
        assert_eq!(v1.surface, Surface::Glass);
        assert_eq!(v1.display, DisplayChoice::FollowCursor);
        assert!(v1.launch_at_startup);
        assert!(v1.reserve_space);
        assert!(v1.exclude_from_capture);
        assert_eq!(v1.open_on, OpenTrigger::Hover);
        assert_eq!(v1.hover_open_delay_ms, tokens::HOVER_OPEN_DELAY_MS as u32);
        assert_eq!(v1.hover_leave_delay_ms, tokens::HOVER_LEAVE_DELAY_MS as u32);
        assert!(!v1.reduce_motion);

        let normalized = v1.normalize();
        assert_eq!(normalized.schema, CURRENT_SCHEMA);
        assert_eq!(normalized.shape, Shape::Island);
        assert_eq!(normalized.surface, Surface::Glass);
        assert_eq!(normalized.display, DisplayChoice::FollowCursor);
        assert!(normalized.launch_at_startup);
        assert!(normalized.reserve_space);
        assert!(normalized.exclude_from_capture);
    }

    #[test]
    fn missing_motion_fields_default() {
        let settings: Settings =
            serde_json::from_str(r#"{"schema":1,"shape":"notch"}"#).expect("a minimal file loads");
        assert_eq!(settings.open_on, OpenTrigger::Hover);
        assert_eq!(
            settings.hover_open_delay_ms,
            tokens::HOVER_OPEN_DELAY_MS as u32
        );
        assert_eq!(
            settings.hover_leave_delay_ms,
            tokens::HOVER_LEAVE_DELAY_MS as u32
        );
        assert!(!settings.reduce_motion);
    }

    #[test]
    fn unknown_trigger_falls_back_to_hover() {
        let unknown: Settings = serde_json::from_str(
            r#"{"schema":2,"shape":"notch","open_on":"sideways","hover_open_delay_ms":200}"#,
        )
        .expect("an unknown trigger must not fail the file");
        assert_eq!(unknown.open_on, OpenTrigger::Hover);
        assert_eq!(unknown.hover_open_delay_ms, 200);
    }

    #[test]
    fn delays_clamp_on_normalize_without_losing_other_fields() {
        let settings: Settings = serde_json::from_str(
            r#"{"schema":1,"shape":"island","surface":"graphite","display":"secondary","launch_at_startup":true,"reserve_space":true,"exclude_from_capture":true,"hover_open_delay_ms":9000,"hover_leave_delay_ms":9000,"reduce_motion":true}"#,
        )
        .expect("out-of-range delays still parse");
        let normalized = settings.normalize();
        assert_eq!(normalized.hover_open_delay_ms, MAX_HOVER_OPEN_DELAY_MS);
        assert_eq!(normalized.hover_leave_delay_ms, MAX_HOVER_LEAVE_DELAY_MS);
        assert_eq!(normalized.schema, CURRENT_SCHEMA);
        assert_eq!(normalized.shape, Shape::Island);
        assert_eq!(normalized.surface, Surface::Graphite);
        assert_eq!(normalized.display, DisplayChoice::Secondary);
        assert!(normalized.launch_at_startup);
        assert!(normalized.reserve_space);
        assert!(normalized.exclude_from_capture);
        assert!(normalized.reduce_motion);
    }

    #[test]
    fn new_fields_round_trip_and_serialise_lowercase() {
        let settings = Settings {
            open_on: OpenTrigger::Click,
            hover_open_delay_ms: 400,
            hover_leave_delay_ms: 600,
            reduce_motion: true,
            ..Settings::default()
        };
        let json = serde_json::to_string(&settings).expect("settings serialise");
        assert!(json.contains(r#""open_on":"click""#), "{json}");
        let back: Settings = serde_json::from_str(&json).expect("settings round-trip");
        assert_eq!(back, settings);
    }

    #[test]
    fn a_higher_schema_is_left_alone() {
        let settings = Settings {
            schema: 9,
            ..Settings::default()
        };
        assert_eq!(settings.normalize().schema, 9);
    }
}
