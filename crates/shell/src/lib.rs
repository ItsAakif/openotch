//! Openotch's shell.
//!
//! Stage 1 owns exactly one surface, the notch, and exposes both silhouettes,
//! their hover/pin state, metrics and the Rune app specification to the
//! composition root.

pub mod audio;
pub mod calculator;
pub mod clipboard;
pub mod config;
pub mod media;
pub mod notch;
pub mod panel;
pub mod settings_window;
pub mod system;
pub mod timer;

pub use audio::AudioState;
pub use calculator::{CalculatorState, Operator};
pub use clipboard::{ClipboardCount, ClipboardEntry, ClipboardHistory};
pub use config::{AccentSource, OpenTrigger, ProgressStyle, Settings, Theme};
pub use media::{MediaState, format_position};
pub use notch::{
    DisplayChoice, LastTool, NotchEvent, NotchMetrics, NotchState, PanelTab, Shape, Surface,
    Visibility, app_spec, collapse_unpinned, metrics, poll, set_clock, step, view,
};
pub use settings_window::{
    AppBarWriter, LiveAppBarWriter, MonitorTargets, SettingsWindowState, StartupWriter,
};
pub use system::SystemState;
pub use timer::{TimerState, format_mmss};
