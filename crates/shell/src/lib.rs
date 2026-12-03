//! Openotch's shell.
//!
//! Stage 1 owns exactly one surface, the notch, and exposes both silhouettes,
//! their hover/pin state, metrics and the Rune app specification to the
//! composition root.

pub mod notch;
pub mod settings_window;
pub mod timer;

pub use notch::{
    NotchEvent, NotchMetrics, NotchState, Settings, Shape, Visibility, app_spec, metrics, poll,
    set_clock, step, view,
};
pub use settings_window::SettingsWindowState;
pub use timer::{TimerState, format_mmss};
