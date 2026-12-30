//! Openotch's shell.
//!
//! The notch is the primary surface: both silhouettes, their hover/pin state,
//! metrics and the Rune app specification. Stage B adds an optional floating
//! bottom bar slice beside it; the composition root decides whether it exists.

pub mod audio;
pub mod calculator;
pub mod clipboard;
pub mod config;
pub mod glass;
pub mod media;
pub mod notch;
pub mod panel;
pub mod search;
pub mod settings_window;
pub mod system;
pub mod taskbar;
pub mod timer;

pub use audio::AudioState;
pub use calculator::{CalculatorState, Operator};
pub use clipboard::{ClipboardCount, ClipboardEntry, ClipboardHistory};
pub use config::{
    AccentSource, BarMode, OpenTrigger, ProgressStyle, Settings, TaskbarLayout, Theme,
};
pub use media::{MediaState, format_position};
pub use notch::{
    DisplayChoice, LastTool, NotchEvent, NotchMetrics, NotchState, PanelTab, Shape, Surface,
    Visibility, app_spec, collapse_unpinned, metrics, poll, set_clock, step, view,
};
pub use settings_window::{
    AppBarWriter, LiveAppBarWriter, MonitorTargets, SettingsWindowState, StartupWriter,
};
pub use system::SystemState;
pub use taskbar::{
    BarApps, BarState, ShellAction, State as BarVisibility, app_spec as bar_app_spec,
    poll as bar_poll, step as bar_step, view as bar_view,
};
pub use timer::{TimerState, format_mmss};
