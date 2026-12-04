//! The notch shell: two silhouettes, visibility, metrics and the view.
//!
//! The Notch sits flush with the top edge and squares its top corners; the
//! Island floats below the edge with an all-round radius. Both open into the
//! same 680 x 360 panel. Hover opens, leaving collapses unless pinned, and a
//! click pins the panel open. The view is pure: it reads state and returns an
//! element tree, with no I/O and no direct platform access.

use std::sync::mpsc::Sender;
use std::time::Duration;

use openotch_platform::audio::AudioCommand;
use openotch_platform::clock;
use openotch_platform::media::MediaCommand;
use openotch_ui::rune::tok::{motion, type_};
use openotch_ui::rune::{
    AppSpec, Color, Cx, El, Icon, Orientation, Tx, WindowHandle, col, el, icon, is_headless, row,
    text,
};
use openotch_ui::{fonts, icons, tokens};
use serde::{Deserialize, Serialize};

use crate::audio::AudioState;
use crate::calculator::{self, CalculatorState};
use crate::clipboard::ClipboardHistory;
use crate::media::MediaState;
use crate::system::SystemState;
use crate::timer::TimerState;

/// Which open-panel tab is showing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PanelTab {
    /// The 25 minute countdown.
    #[default]
    Timer,
    /// Recently copied text.
    Clipboard,
    /// The current Windows media session.
    Media,
    /// CPU, memory and battery for this machine.
    System,
    /// Output volume and mute controls.
    Controls,
    /// The immediate-execution calculator.
    Calculator,
}

/// Which silhouette the surface uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    /// Flush with the top edge: square top corners, rounded bottom corners.
    #[default]
    Notch,
    /// The floating rounded island below the top edge.
    Island,
}

/// Which material preset the notch body uses.
///
/// This pass only changes the notch body fill; text, rim, tab and button fills stay
/// on their existing tokens. Glass is pure translucency: no blur or material shader.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Surface {
    /// The near-black `#0B0B0C` body.
    #[default]
    Black,
    /// A lighter opaque graphite body.
    Graphite,
    /// A translucent black body at 86% alpha, with no blur.
    Glass,
}

impl Surface {
    /// The notch body fill for this preset.
    pub fn base(self) -> Color {
        match self {
            Surface::Black => tokens::SURFACE_BASE,
            Surface::Graphite => tokens::GRAPHITE_BASE,
            Surface::Glass => tokens::GLASS_BASE,
        }
    }

    /// The raised fill for this preset.
    pub fn raised(self) -> Color {
        match self {
            Surface::Black => tokens::SURFACE_RAISED,
            Surface::Graphite => tokens::GRAPHITE_RAISED,
            Surface::Glass => tokens::GLASS_RAISED,
        }
    }

    /// The hover and selected fill for this preset.
    pub fn hover(self) -> Color {
        match self {
            Surface::Black => tokens::SURFACE_HOVER,
            Surface::Graphite => tokens::GRAPHITE_HOVER,
            Surface::Glass => tokens::GLASS_HOVER,
        }
    }
}

/// Whether the surface is resting closed or showing the open panel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Visibility {
    /// The thin collapsed bar.
    #[default]
    Collapsed,
    /// The open 680 x 360 panel.
    Open,
}

/// The persisted shell settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// Schema version for future migrations.
    pub schema: u32,
    /// Which silhouette the surface uses.
    pub shape: Shape,
    /// Which material preset the notch body uses.
    #[serde(default)]
    pub surface: Surface,
    /// Whether Openotch writes the current user's launch-at-login entry.
    #[serde(default)]
    pub launch_at_startup: bool,
    /// Whether Openotch reserves a top strip of the primary work area.
    #[serde(default)]
    pub reserve_space: bool,
    /// Whether screen captures and recordings leave the notch out.
    #[serde(default)]
    pub exclude_from_capture: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema: 1,
            shape: Shape::Notch,
            surface: Surface::Black,
            launch_at_startup: false,
            reserve_space: false,
            exclude_from_capture: false,
        }
    }
}

/// What the shape reacts to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotchEvent {
    /// The pointer entered (`true`) or left (`false`) the shape after Rune's hover delays.
    Hover(bool),
    /// A click on the shape toggles the pin.
    Press,
}

/// Current notch state.
#[derive(Clone)]
pub struct NotchState {
    /// Which silhouette is drawn.
    pub shape: Shape,
    /// Which material preset the notch body uses.
    pub surface: Surface,
    /// Collapsed or open.
    pub visibility: Visibility,
    /// Whether a click pinned the surface open.
    pub pinned: bool,
    /// The 12-hour clock text shown in the collapsed bar.
    pub clock_label: String,
    /// Packed `hour << 8 | minute` behind `clock_label`; `u16::MAX` forces the
    /// first live poll to take a reading.
    pub clock_hhmm: u16,
    /// The 25 minute countdown shown in the open panel.
    pub timer: TimerState,
    /// The text clipboard history shown in the Clipboard tab.
    pub clipboard: ClipboardHistory,
    /// The current Windows media session shown in the Media tab.
    pub media: MediaState,
    /// The CPU, memory and battery snapshot shown in the System tab.
    pub system: SystemState,
    /// The output mute state shown in the Controls tab.
    pub audio: AudioState,
    /// The keypad calculator shown in the Calculator tab.
    pub calculator: CalculatorState,
    /// Which open-panel tab is showing.
    pub panel: PanelTab,
    /// Forwards media commands to the worker; `None` in headless runs.
    pub media_tx: Option<Sender<MediaCommand>>,
    /// Forwards audio commands to the worker; `None` when it could not start.
    pub audio_tx: Option<Sender<AudioCommand>>,
    /// Clock time of the next media refresh; `0.0` refreshes on the first poll.
    pub media_next_refresh: f64,
    /// Clock time of the next audio refresh; `0.0` refreshes on the first poll.
    pub audio_next_refresh: f64,
    /// Clock time of the next system sample; `0.0` samples on the first poll.
    pub system_next_sample: f64,
    /// The separate settings window, when this is a live run; `None` headless.
    pub settings_window: Option<WindowHandle>,
}

impl Default for NotchState {
    fn default() -> Self {
        Self {
            shape: Shape::default(),
            surface: Surface::default(),
            visibility: Visibility::default(),
            pinned: false,
            clock_label: "9:41".to_string(),
            clock_hhmm: u16::MAX,
            timer: TimerState::default(),
            clipboard: ClipboardHistory::default(),
            media: MediaState::default(),
            system: SystemState::default(),
            audio: AudioState::default(),
            calculator: CalculatorState::default(),
            panel: PanelTab::default(),
            media_tx: None,
            audio_tx: None,
            media_next_refresh: 0.0,
            audio_next_refresh: 0.0,
            system_next_sample: 0.0,
            settings_window: None,
        }
    }
}

impl calculator::CalculatorHost for NotchState {
    fn calculator_mut(&mut self) -> &mut CalculatorState {
        &mut self.calculator
    }
}

/// Size, bottom radius and top gap of the shape in points.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NotchMetrics {
    /// Width in points.
    pub width: f32,
    /// Height in points.
    pub height: f32,
    /// Bottom corner radius in points (all corners for the Island).
    pub radius: f32,
    /// Distance from the top edge in points.
    pub top_gap: f32,
}

/// Apply one input event to `state` and report whether the visible shape changed.
///
/// Pure: it never reads the clock or performs I/O. Rune supplies the hover
/// delays and its own virtual clock.
pub fn step(state: &mut NotchState, event: NotchEvent) -> bool {
    let before = state.visibility;
    match event {
        NotchEvent::Hover(true) => state.visibility = Visibility::Open,
        // A pinned surface stays open when the pointer leaves; unpinning lets the
        // next leave decide, and unpinning while the pointer is inside stays open.
        NotchEvent::Hover(false) if !state.pinned => state.visibility = Visibility::Collapsed,
        NotchEvent::Hover(false) => {}
        NotchEvent::Press => {
            state.pinned = !state.pinned;
            if state.pinned {
                state.visibility = Visibility::Open;
            }
        }
    }
    state.visibility != before
}

/// Point the collapsed clock at `hour:minute` (24-hour) and report whether the
/// visible text changed.
///
/// The label is rebuilt only when the packed pair changes, so a per-frame call
/// with the same minute allocates nothing. A pair change that formats the same
/// (for example `1:08` to `13:08`) is not a visible change.
pub fn set_clock(state: &mut NotchState, hour: u8, minute: u8) -> bool {
    let packed = (u16::from(hour) << 8) | u16::from(minute);
    if state.clock_hhmm == packed {
        return false;
    }
    let label = clock::format_hhmm(hour, minute);
    let changed = label != state.clock_label;
    state.clock_label = label;
    state.clock_hhmm = packed;
    changed
}

/// Read the local clock, step the timer, refresh media, and re-arm the next wake.
///
/// Headless runs render fixed snapshots, so they stay on the deterministic
/// `9:41` clock and a paused 25:00 timer and schedule nothing. A running timer
/// wakes at its next whole-second boundary; a paused one arms no timer wake, so
/// the only remaining wake is the clock's minute. Seconds `0` waits a full 60
/// seconds rather than spinning on the boundary.
///
/// While the Media tab is open and a worker is connected, a `Refresh` is sent at
/// most once per second and the next second is armed. Any other tab arms no
/// media wake, so an idle panel still does no periodic media work.
///
/// While the Controls tab is open and an audio worker is connected, the mute
/// state is refreshed at most once per second and the next second is armed. Any
/// other tab arms no audio wake.
///
/// While the System tab is open, the in-state sampler takes one reading at most
/// once per second and the next second is armed. Every other tab samples
/// nothing, and headless runs return before any OS read.
pub fn poll(state: &mut NotchState, t: f64, tx: &mut Tx) -> bool {
    if is_headless() {
        return false;
    }
    let (hour, minute, second) = clock::now_hms();
    let mut changed = set_clock(state, hour, minute);
    changed |= state.timer.tick(t);
    if let Some(started_at) = state.timer.started_at
        && state.timer.is_running()
    {
        // The label rounds up, so it changes when the fraction crosses an
        // integer: wake then, not on a fixed one-second grid.
        let remaining = (state.timer.remaining_at_start - (t - started_at)).max(0.0);
        let seconds = if remaining > 0.0 {
            remaining - (remaining.ceil() - 1.0)
        } else {
            0.0
        };
        tx.wake_after(Duration::from_secs_f64(seconds.max(0.001)));
    }
    if state.panel == PanelTab::Media
        && let Some(media_tx) = &state.media_tx
    {
        if t >= state.media_next_refresh {
            // The worker may have exited; the last snapshot still stands.
            let _ = media_tx.send(MediaCommand::Refresh);
            state.media_next_refresh = t + 1.0;
        }
        tx.wake_after(Duration::from_secs_f64(
            (state.media_next_refresh - t).max(0.001),
        ));
    }
    if state.panel == PanelTab::System {
        if t >= state.system_next_sample {
            changed |= state.system.sample();
            state.system_next_sample = t + 1.0;
        }
        tx.wake_after(Duration::from_secs_f64(
            (state.system_next_sample - t).max(0.001),
        ));
    }
    if state.panel == PanelTab::Controls
        && let Some(audio_tx) = &state.audio_tx
    {
        if t >= state.audio_next_refresh {
            // The worker may have exited; the last snapshot still stands.
            let _ = audio_tx.send(AudioCommand::Refresh);
            state.audio_next_refresh = t + 1.0;
        }
        tx.wake_after(Duration::from_secs_f64(
            (state.audio_next_refresh - t).max(0.001),
        ));
    }
    let seconds = u64::from(second);
    let wait_seconds = if seconds == 0 { 60 } else { 60 - seconds };
    tx.wake_after(Duration::from_secs(wait_seconds));
    changed
}

/// Size, radius and top gap for `shape` showing `visibility`, in points.
pub fn metrics(shape: Shape, visibility: Visibility) -> NotchMetrics {
    match (shape, visibility) {
        (Shape::Notch, Visibility::Collapsed) => NotchMetrics {
            width: tokens::NOTCH_COLLAPSED_WIDTH,
            height: tokens::NOTCH_COLLAPSED_HEIGHT,
            radius: tokens::NOTCH_COLLAPSED_RADIUS,
            top_gap: tokens::NOTCH_TOP_GAP,
        },
        (Shape::Notch, Visibility::Open) => NotchMetrics {
            width: tokens::PANEL_WIDTH,
            height: tokens::PANEL_HEIGHT,
            radius: tokens::PANEL_RADIUS,
            top_gap: tokens::NOTCH_TOP_GAP,
        },
        (Shape::Island, Visibility::Collapsed) => NotchMetrics {
            width: tokens::PILL_WIDTH,
            height: tokens::PILL_HEIGHT,
            radius: tokens::PILL_RADIUS,
            top_gap: tokens::ISLAND_TOP_GAP,
        },
        (Shape::Island, Visibility::Open) => NotchMetrics {
            width: tokens::PANEL_WIDTH,
            height: tokens::PANEL_HEIGHT,
            radius: tokens::PANEL_RADIUS,
            top_gap: tokens::ISLAND_TOP_GAP,
        },
    }
}

/// A compact text button: 32 pt high, token padding, raised fill.
///
/// Every button carries an accessible role and a static name, so an icon-only or
/// short visible label still has a full name for assistive technology.
fn text_button(key: &'static str, label: &'static str) -> El {
    el().key(key)
        .px(tokens::CONTROL_PADDING)
        .min_h(tokens::CONTROL_HEIGHT)
        .radius(tokens::CONTROL_RADIUS)
        .fill(tokens::SURFACE_RAISED)
        .center()
        .role("button")
        .label_static(label)
        .focusable(true)
        .child(text(label).font(type_::LABEL).color(tokens::TEXT_PRIMARY))
}

/// A compact icon-and-text button, for controls whose icon is not self-evident.
fn icon_text_button(key: &'static str, glyph: &'static Icon, label: &'static str) -> El {
    el().key(key)
        .px(tokens::CONTROL_PADDING)
        .min_h(tokens::CONTROL_HEIGHT)
        .radius(tokens::CONTROL_RADIUS)
        .fill(tokens::SURFACE_RAISED)
        .center()
        .role("button")
        .label_static(label)
        .focusable(true)
        .child(
            row()
                .gap(tokens::CONTENT_GAP)
                .items_center()
                .child(icon(glyph, tokens::ICON_SIZE).color(tokens::TEXT_PRIMARY))
                .child(text(label).font(type_::LABEL).color(tokens::TEXT_PRIMARY)),
        )
}

/// A square icon-only button. The visible glyph is unnamed, so `label` is the
/// only accessible name it has.
fn icon_button(key: &'static str, glyph: &'static Icon, label: &'static str) -> El {
    el().key(key)
        .size(tokens::CONTROL_HEIGHT, tokens::CONTROL_HEIGHT)
        .radius(tokens::CONTROL_RADIUS)
        .fill(tokens::SURFACE_RAISED)
        .center()
        .role("button")
        .label_static(label)
        .focusable(true)
        .child(icon(glyph, tokens::ICON_SIZE).color(tokens::TEXT_PRIMARY))
}

/// The Start/Pause control for the open panel timer.
fn timer_toggle_button(label: &'static str) -> El {
    let button = text_button("timer-toggle", label);
    button.on_press_tx(|s: &mut NotchState, tx| {
        s.timer.toggle(tx.clock());
        tx.wake_after(Duration::ZERO);
    })
}

/// The Reset control for the open panel timer.
fn timer_reset_button() -> El {
    let button = text_button("timer-reset", "Reset");
    button.on_press_tx(|s: &mut NotchState, tx| {
        s.timer.reset();
        tx.wake_after(Duration::ZERO);
    })
}

/// A button that opens the separate settings window.
///
/// Only mounted when a live settings window exists; headless scenes never show it.
fn open_settings_button() -> El {
    el().key("open-settings")
        .px(tokens::CONTROL_PADDING)
        .min_h(tokens::CONTROL_HEIGHT)
        .radius(tokens::CONTROL_RADIUS)
        .fill(tokens::SURFACE_RAISED)
        .center()
        .role("button")
        .label_static("Open settings")
        .focusable(true)
        .on_press(|s: &mut NotchState| {
            if let Some(window) = &s.settings_window {
                window.show();
                window.focus();
            }
        })
        .child(
            row()
                .gap(tokens::CONTENT_GAP)
                .items_center()
                .child(icon(&icons::GEAR, tokens::ICON_SIZE).color(tokens::TEXT_PRIMARY))
                .child(
                    text("Settings")
                        .font(type_::LABEL)
                        .color(tokens::TEXT_PRIMARY),
                ),
        )
}

/// Maximum clipboard rows shown in the panel. Three keep the list, its Clear
/// footer and the live Settings button inside the 250 pt panel.
const CLIPBOARD_ROWS: usize = 3;

/// One icon-only tab. Selected tabs use the hover fill; the rest stay raised.
///
/// The glyph carries no text, so the accessible name is the tab's label, and
/// `checked` exposes the selected state as AccessKit `selected`.
fn tab_button(
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
    tab: PanelTab,
    selected: bool,
) -> El {
    let fill = if selected {
        tokens::SURFACE_HOVER
    } else {
        tokens::SURFACE_RAISED
    };
    let color = if selected {
        tokens::TEXT_PRIMARY
    } else {
        tokens::TEXT_SECONDARY
    };
    el().key(key)
        .size(tokens::TAB_BUTTON_WIDTH, tokens::TAB_BUTTON_HEIGHT)
        .radius(tokens::CONTROL_RADIUS)
        .fill(fill)
        .center()
        .role("tab")
        .label_static(label)
        .checked(selected)
        .focusable(true)
        .on_press(move |s: &mut NotchState| s.panel = tab)
        .child(icon(glyph, tokens::ICON_SIZE).color(color))
}

/// The six-tab rail above the panel content.
fn tab_rail(state: &NotchState) -> El {
    row()
        .gap(tokens::TAB_GAP)
        .w_full()
        .justify_center()
        .items_center()
        .role("tablist")
        .label_static("Panel")
        .orientation(Orientation::Horizontal)
        .child(tab_button(
            "tab-timer",
            &icons::TIMER,
            "Timer",
            PanelTab::Timer,
            state.panel == PanelTab::Timer,
        ))
        .child(tab_button(
            "tab-clipboard",
            &icons::CLIPBOARD,
            "Clipboard",
            PanelTab::Clipboard,
            state.panel == PanelTab::Clipboard,
        ))
        .child(tab_button(
            "tab-media",
            &icons::MUSIC,
            "Media",
            PanelTab::Media,
            state.panel == PanelTab::Media,
        ))
        .child(tab_button(
            "tab-system",
            &icons::ACTIVITY,
            "System",
            PanelTab::System,
            state.panel == PanelTab::System,
        ))
        .child(tab_button(
            "tab-controls",
            &icons::SLIDERS,
            "Controls",
            PanelTab::Controls,
            state.panel == PanelTab::Controls,
        ))
        .child(tab_button(
            "tab-calculator",
            &icons::CALCULATOR,
            "Calculator",
            PanelTab::Calculator,
            state.panel == PanelTab::Calculator,
        ))
}

/// The Timer tab: the 25:00 countdown and its controls, centred as one moment.
fn timer_panel(state: &NotchState) -> El {
    let toggle_label = if state.timer.is_running() {
        "Pause"
    } else {
        "Start"
    };
    col()
        .gap(tokens::CONTENT_GAP)
        .w_full()
        .grow(1.0)
        .items_center()
        .justify_center()
        .child(
            text(state.timer.label())
                .key("timer-value")
                .font(tokens::TIMER_TEXT)
                .color(tokens::TEXT_PRIMARY),
        )
        .child(
            row()
                .gap(tokens::CONTENT_GAP)
                .items_center()
                .child(timer_toggle_button(toggle_label))
                .child(timer_reset_button()),
        )
}

/// A centred two-line empty state for a panel with nothing to show yet.
fn empty_state(title: &'static str, hint: &'static str) -> El {
    col()
        .gap(tokens::CONTENT_GAP)
        .w_full()
        .grow(1.0)
        .items_center()
        .justify_center()
        .child(text(title).font(type_::BODY).color(tokens::TEXT_SECONDARY))
        .child(text(hint).font(type_::BODY).color(tokens::TEXT_FAINT))
}

/// The Clear control for the Clipboard tab.
fn clipboard_clear_button() -> El {
    let button = text_button("clipboard-clear", "Clear");
    button.on_press(|s: &mut NotchState| s.clipboard.clear())
}

/// The Clipboard tab: newest text first in raised chips, or the empty state.
fn clipboard_panel(state: &NotchState) -> El {
    if state.clipboard.is_empty() {
        return empty_state("Nothing copied yet", "Copy text in any app");
    }

    let mut rows = col().gap(tokens::LIST_ROW_GAP).w_full();
    for (index, entry) in state.clipboard.recent(CLIPBOARD_ROWS).enumerate() {
        rows = rows.child(
            el().w_full()
                .min_h(tokens::LIST_ROW_HEIGHT)
                .px(tokens::CONTROL_PADDING)
                .radius(tokens::CHIP_RADIUS)
                .fill(tokens::SURFACE_RAISED)
                .items_center()
                .child(
                    text(entry.to_string())
                        .key(format!("clipboard-{index}"))
                        .font(type_::BODY)
                        .color(tokens::TEXT_PRIMARY)
                        .truncate(),
                ),
        );
    }
    col()
        .w_full()
        .grow(1.0)
        .gap(tokens::CONTENT_GAP)
        .justify_between()
        .child(rows)
        .child(row().w_full().justify_end().child(clipboard_clear_button()))
}

/// One icon-only transport control for the Media tab.
fn media_command_button(
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
    command: MediaCommand,
) -> El {
    let button = icon_button(key, glyph, label);
    button.on_press(move |s: &mut NotchState| {
        if let Some(tx) = &s.media_tx {
            // A closed worker leaves the last snapshot on screen; the
            // press is inert then instead of raising an error.
            let _ = tx.send(command);
        }
    })
}

/// The play/pause control, which keeps its visible action word beside the glyph.
fn media_toggle_button(playing: bool) -> El {
    let (glyph, label) = if playing {
        (&icons::PAUSE, "Pause")
    } else {
        (&icons::PLAY, "Play")
    };
    let button = icon_text_button("media-toggle", glyph, label);
    button.on_press(|s: &mut NotchState| {
        if let Some(tx) = &s.media_tx {
            // A closed worker leaves the last snapshot on screen.
            let _ = tx.send(MediaCommand::TogglePlayPause);
        }
    })
}

/// The Media tab: the current track and a transport footer, or the empty state.
fn media_panel(state: &NotchState) -> El {
    if !state.media.available {
        return empty_state("Nothing playing", "Play something in any app");
    }

    col()
        .gap(tokens::CONTENT_GAP)
        .w_full()
        .grow(1.0)
        .justify_between()
        .child(
            col()
                .gap(tokens::LIST_ROW_GAP)
                .w_full()
                .child(
                    text(state.media.title.clone())
                        .key("media-title")
                        .font(type_::LABEL)
                        .color(tokens::TEXT_PRIMARY)
                        .truncate(),
                )
                .child(
                    text(state.media.artist.clone())
                        .key("media-artist")
                        .font(type_::BODY)
                        .color(tokens::TEXT_SECONDARY)
                        .truncate(),
                ),
        )
        .child(
            row()
                .gap(tokens::CONTENT_GAP)
                .w_full()
                .justify_between()
                .items_center()
                .child(
                    text(state.media.position_label())
                        .key("media-position")
                        .font(tokens::MEDIA_TIME_TEXT)
                        .color(tokens::TEXT_SECONDARY),
                )
                .child(
                    row()
                        .gap(tokens::CONTENT_GAP)
                        .items_center()
                        .child(media_command_button(
                            "media-prev",
                            &icons::PREVIOUS,
                            "Previous",
                            MediaCommand::Previous,
                        ))
                        .child(media_toggle_button(state.media.playing))
                        .child(media_command_button(
                            "media-next",
                            &icons::NEXT,
                            "Next",
                            MediaCommand::Next,
                        )),
                ),
        )
}

/// One label/value row: label on the left, control on the right, one height.
fn setting_row(label: &'static str, value: El) -> El {
    row()
        .gap(tokens::CONTENT_GAP)
        .w_full()
        .min_h(tokens::ROW_HEIGHT)
        .justify_between()
        .items_center()
        .child(text(label).font(type_::LABEL).color(tokens::TEXT_SECONDARY))
        .child(value)
}

/// One System row: a label on the left and the sampled value on the right.
fn system_row(key: &'static str, label: &'static str, value: String) -> El {
    setting_row(
        label,
        text(value)
            .key(key)
            .font(type_::LABEL)
            .color(tokens::TEXT_PRIMARY),
    )
}

/// The System tab: CPU, memory and battery from the last in-state sample.
fn system_panel(state: &NotchState) -> El {
    col()
        .gap(tokens::CONTENT_GAP)
        .w_full()
        .grow(1.0)
        .child(system_row("system-cpu", "CPU", state.system.cpu_label()))
        .child(system_row(
            "system-memory",
            "Memory",
            state.system.memory_label(),
        ))
        .child(system_row(
            "system-battery",
            "Battery",
            state.system.battery_label(),
        ))
}

/// One icon-only command button for the Controls tab.
fn audio_command_button(
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
    command: AudioCommand,
) -> El {
    let button = icon_button(key, glyph, label);
    button.on_press(move |s: &mut NotchState| {
        if let Some(tx) = &s.audio_tx {
            // A closed worker leaves the last snapshot on screen; the
            // press is inert then instead of raising an error.
            let _ = tx.send(command);
        }
    })
}

/// The mute toggle, labelled by the action it performs.
fn mute_button(muted: bool) -> El {
    let (glyph, label) = if muted {
        (&icons::VOLUME_UP, "Unmute")
    } else {
        (&icons::MUTE, "Mute")
    };
    let button = icon_text_button("mute-toggle", glyph, label);
    button.on_press(|s: &mut NotchState| {
        if let Some(tx) = &s.audio_tx {
            // A closed worker leaves the last snapshot on screen.
            let _ = tx.send(AudioCommand::ToggleMute);
        }
    })
}

/// The Controls tab: volume keys, mute readback and the deferred brightness note.
fn controls_panel(state: &NotchState) -> El {
    col()
        .gap(tokens::CONTENT_GAP)
        .w_full()
        .grow(1.0)
        .child(setting_row(
            "Volume",
            row()
                .gap(tokens::CONTENT_GAP)
                .items_center()
                .child(
                    text(state.audio.volume_label())
                        .key("audio-volume")
                        .font(type_::LABEL)
                        .color(tokens::TEXT_PRIMARY),
                )
                .child(audio_command_button(
                    "vol-down",
                    &icons::VOLUME_DOWN,
                    "Volume down",
                    AudioCommand::VolumeDown,
                ))
                .child(audio_command_button(
                    "vol-up",
                    &icons::VOLUME_UP,
                    "Volume up",
                    AudioCommand::VolumeUp,
                )),
        ))
        .child(setting_row(
            "Mute",
            row()
                .gap(tokens::CONTENT_GAP)
                .items_center()
                .child(
                    text(state.audio.state_label())
                        .key("audio-state")
                        .font(type_::LABEL)
                        .color(tokens::TEXT_PRIMARY),
                )
                .child(mute_button(state.audio.muted)),
        ))
        .child(
            row().w_full().child(
                text("Brightness comes later")
                    .key("brightness-note")
                    .font(type_::BODY)
                    .color(tokens::TEXT_FAINT),
            ),
        )
}

/// Build the notch view for the full-display transparent surface.
pub fn view(state: &NotchState, _cx: &mut Cx<NotchState>) -> El {
    let metrics = metrics(state.shape, state.visibility);
    let content = match state.visibility {
        Visibility::Open => {
            let mut content = col()
                .w_full()
                .h_full()
                .padding(tokens::PANEL_PADDING)
                .gap(tokens::CONTENT_GAP)
                .child(tab_rail(state))
                .child(match state.panel {
                    PanelTab::Timer => timer_panel(state),
                    PanelTab::Clipboard => clipboard_panel(state),
                    PanelTab::Media => media_panel(state),
                    PanelTab::System => system_panel(state),
                    PanelTab::Controls => controls_panel(state),
                    PanelTab::Calculator => calculator::view::<NotchState>(&state.calculator),
                });
            // The pane only gets an entry point when a settings window was
            // actually created, so headless snapshots keep the same tree.
            if state.settings_window.is_some() {
                content = content.child(
                    row()
                        .w_full()
                        .justify_center()
                        .child(open_settings_button()),
                );
            }
            content
        }
        Visibility::Collapsed => col().child(
            text(state.clock_label.clone())
                .key("clock")
                .font(type_::BODY)
                .color(tokens::TEXT_PRIMARY),
        ),
    };

    let shape = el()
        .key("notch")
        .size(metrics.width, metrics.height)
        // Only this element is a native input region. With OverlayInput::Regions
        // every click outside it passes through the full-display host.
        .hit()
        .fill(state.surface.base())
        .border(tokens::RIM_WIDTH, tokens::RIM)
        .center()
        .motion(motion::SNAPPY)
        .hover_delays(
            Duration::from_millis(tokens::HOVER_OPEN_DELAY_MS),
            Duration::from_millis(tokens::HOVER_LEAVE_DELAY_MS),
        )
        .on_hover_change(|s: &mut NotchState, inside, tx| {
            if step(s, NotchEvent::Hover(inside)) {
                tx.animated();
            }
        })
        .on_press_tx(|s: &mut NotchState, tx| {
            if step(s, NotchEvent::Press) {
                tx.animated();
            }
        })
        .child(content);

    let shape = match state.shape {
        Shape::Notch => shape.corners([0.0, 0.0, metrics.radius, metrics.radius]),
        Shape::Island => shape.radius(metrics.radius),
    };

    col()
        .w_full()
        .h_full()
        .items_center()
        .justify_start()
        .pt(metrics.top_gap)
        .child(shape)
}

/// The Rune application specification, including every snapshot scene.
pub fn app_spec() -> AppSpec<NotchState> {
    AppSpec {
        scenes: &[
            ("notch-collapsed", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Collapsed;
                s.pinned = false;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("notch-open", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Timer;
                s.clipboard.clear();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("island-collapsed", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Collapsed;
                s.pinned = false;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("island-open", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Timer;
                s.clipboard.clear();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("notch-graphite", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Timer;
                s.surface = Surface::Graphite;
                s.clipboard.clear();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("notch-glass", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Timer;
                s.surface = Surface::Glass;
                s.clipboard.clear();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("island-graphite", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Timer;
                s.surface = Surface::Graphite;
                s.clipboard.clear();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("island-glass", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Timer;
                s.surface = Surface::Glass;
                s.clipboard.clear();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("notch-clipboard", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Clipboard;
                s.clipboard.clear();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("island-clipboard", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Clipboard;
                s.clipboard.clear();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("notch-media", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Media;
                s.media = MediaState::default();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("island-media", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Media;
                s.media = MediaState::default();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("notch-system", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::System;
                s.system = SystemState::default();
                s.system_next_sample = 0.0;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("island-system", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::System;
                s.system = SystemState::default();
                s.system_next_sample = 0.0;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("notch-controls", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Controls;
                s.audio = AudioState::default();
                s.audio_next_refresh = 0.0;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("island-controls", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Controls;
                s.audio = AudioState::default();
                s.audio_next_refresh = 0.0;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("notch-calc", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Calculator;
                s.calculator = CalculatorState::default();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("island-calc", |s| {
                s.shape = Shape::Island;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Calculator;
                s.calculator = CalculatorState::default();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            // Older scene names keep working as Notch aliases.
            ("collapsed", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Collapsed;
                s.pinned = false;
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
            ("open", |s| {
                s.shape = Shape::Notch;
                s.visibility = Visibility::Open;
                s.pinned = false;
                s.panel = PanelTab::Timer;
                s.clipboard.clear();
                s.clock_label = "9:41".to_string();
                s.clock_hhmm = u16::MAX;
            }),
        ],
        fonts: fonts::FONTS,
        families: (fonts::SANS_FAMILY, fonts::MONO_FAMILY),
        poll: Some(poll),
        ..AppSpec::new(
            "Openotch",
            (tokens::PANEL_WIDTH, tokens::PANEL_HEIGHT),
            NotchState::default,
            view,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openotch_ui::rune::{App, Env, Runtime};

    #[test]
    fn app_spec_registers_the_bundled_geist_families() {
        let spec = app_spec();
        assert_eq!(spec.fonts.len(), 2, "the sans and mono faces are bundled");
        assert_eq!(spec.families, ("Geist", "Geist Mono"));
        for font in spec.fonts {
            assert_eq!(
                &font[..4],
                &[0, 1, 0, 0],
                "every bundled face is a TrueType file"
            );
        }
    }

    #[test]
    fn metrics_for_all_shape_and_visibility_combinations() {
        assert_eq!(
            metrics(Shape::Notch, Visibility::Collapsed),
            NotchMetrics {
                width: 220.0,
                height: 28.0,
                radius: 14.0,
                top_gap: 0.0,
            }
        );
        assert_eq!(
            metrics(Shape::Notch, Visibility::Open),
            NotchMetrics {
                width: 500.0,
                height: 250.0,
                radius: 22.0,
                top_gap: 0.0,
            }
        );
        assert_eq!(
            metrics(Shape::Island, Visibility::Collapsed),
            NotchMetrics {
                width: 132.0,
                height: 30.0,
                radius: 15.0,
                top_gap: 6.0,
            }
        );
        assert_eq!(
            metrics(Shape::Island, Visibility::Open),
            NotchMetrics {
                width: 500.0,
                height: 250.0,
                radius: 22.0,
                top_gap: 6.0,
            }
        );
    }

    #[test]
    fn settings_default_to_notch_with_launch_off() {
        assert_eq!(
            Settings::default(),
            Settings {
                schema: 1,
                shape: Shape::Notch,
                surface: Surface::Black,
                launch_at_startup: false,
                reserve_space: false,
                exclude_from_capture: false,
            }
        );
        assert_eq!(Settings::default().schema, 1, "schema stays at 1");
    }

    #[test]
    fn exclude_from_capture_defaults_off_and_round_trips() {
        assert!(
            !Settings::default().exclude_from_capture,
            "capture exclusion starts off"
        );

        let old: Settings = serde_json::from_str(r#"{"schema":1,"shape":"notch"}"#)
            .expect("an old settings file must still load");
        assert!(
            !old.exclude_from_capture,
            "a file without the field defaults off"
        );

        let saved: Settings =
            serde_json::from_str(r#"{"schema":1,"shape":"notch","exclude_from_capture":true}"#)
                .expect("a saved capture choice must round-trip");
        assert!(saved.exclude_from_capture);
    }

    #[test]
    fn surface_serialises_lowercase_and_defaults_to_black() {
        assert_eq!(Surface::default(), Surface::Black);
        assert_eq!(
            serde_json::to_string(&Surface::Black).expect("a surface serialises"),
            r#""black""#
        );
        assert_eq!(
            serde_json::to_string(&Surface::Graphite).expect("a surface serialises"),
            r#""graphite""#
        );
        assert_eq!(
            serde_json::to_string(&Surface::Glass).expect("a surface serialises"),
            r#""glass""#
        );
        let glass: Surface = serde_json::from_str(r#""glass""#).expect("a surface loads");
        assert_eq!(glass, Surface::Glass);
    }

    #[test]
    fn surface_helpers_return_the_token_colours() {
        assert_eq!(Surface::Black.base(), tokens::SURFACE_BASE);
        assert_eq!(Surface::Black.raised(), tokens::SURFACE_RAISED);
        assert_eq!(Surface::Black.hover(), tokens::SURFACE_HOVER);

        assert_eq!(Surface::Graphite.base(), tokens::GRAPHITE_BASE);
        assert_eq!(Surface::Graphite.raised(), tokens::GRAPHITE_RAISED);
        assert_eq!(Surface::Graphite.hover(), tokens::GRAPHITE_HOVER);

        assert_eq!(Surface::Glass.base(), tokens::GLASS_BASE);
        assert_eq!(Surface::Glass.raised(), tokens::GLASS_RAISED);
        assert_eq!(Surface::Glass.hover(), tokens::GLASS_HOVER);

        assert_eq!(Surface::Glass.base().a, 0.86, "Glass body is 86% opaque");
        assert_eq!(Surface::Glass.raised().a, 0.90);
        assert_eq!(Surface::Glass.hover().a, 0.92);
        assert_eq!(
            Surface::Glass.base().r,
            Surface::Black.base().r,
            "Glass keeps the Black body hue"
        );
        assert!(
            Surface::Graphite.base().r > Surface::Black.base().r,
            "Graphite is lighter than Black"
        );
    }

    #[test]
    fn deserialising_an_old_settings_file_defaults_launch_and_reserve_off() {
        let settings: Settings = serde_json::from_str(r#"{"schema":1,"shape":"notch"}"#)
            .expect("an old settings file must still load");
        assert_eq!(settings.shape, Shape::Notch);
        assert_eq!(
            settings.surface,
            Surface::Black,
            "surface defaults to Black"
        );
        assert!(!settings.launch_at_startup);
        assert!(!settings.reserve_space, "reserve_space defaults off");

        let island: Settings = serde_json::from_str(r#"{"schema":1,"shape":"island"}"#)
            .expect("an old island file must still load");
        assert_eq!(island.shape, Shape::Island);
        assert_eq!(island.surface, Surface::Black);
        assert!(!island.launch_at_startup);
        assert!(!island.reserve_space);

        let reserved: Settings =
            serde_json::from_str(r#"{"schema":1,"shape":"notch","reserve_space":true}"#)
                .expect("a saved reservation must round-trip");
        assert!(reserved.reserve_space);

        let glass: Settings =
            serde_json::from_str(r#"{"schema":1,"shape":"notch","surface":"glass"}"#)
                .expect("a saved surface must round-trip");
        assert_eq!(glass.surface, Surface::Glass);
    }

    #[test]
    fn hover_in_opens_and_hover_out_collapses() {
        let mut state = NotchState::default();
        assert!(step(&mut state, NotchEvent::Hover(true)));
        assert_eq!(state.visibility, Visibility::Open);
        assert!(step(&mut state, NotchEvent::Hover(false)));
        assert_eq!(state.visibility, Visibility::Collapsed);
    }

    #[test]
    fn hover_out_while_pinned_stays_open() {
        let mut state = NotchState {
            visibility: Visibility::Open,
            pinned: true,
            ..Default::default()
        };
        assert!(!step(&mut state, NotchEvent::Hover(false)));
        assert_eq!(state.visibility, Visibility::Open);
    }

    #[test]
    fn press_toggles_pin_and_pinning_opens() {
        let mut state = NotchState::default();
        assert!(step(&mut state, NotchEvent::Press));
        assert!(state.pinned);
        assert_eq!(state.visibility, Visibility::Open);

        // Unpinning does not close a surface the pointer is still over.
        step(&mut state, NotchEvent::Press);
        assert!(!state.pinned);
        assert_eq!(state.visibility, Visibility::Open);
    }

    /// The text of the element keyed `timer-value`, if it is mounted.
    fn timer_text(rt: &Runtime<NotchState>) -> Option<String> {
        rt.elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("timer-value"))
            .and_then(|element| element.text)
    }

    #[test]
    fn open_panel_has_the_timer_and_no_shape_selector() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        for key in ["timer-value", "timer-toggle", "timer-reset"] {
            assert!(rt.find(key).is_some(), "the open panel must contain {key}");
        }
        assert!(
            rt.find("shape-notch").is_none() && rt.find("shape-island").is_none(),
            "the shape selector now lives only in the settings window"
        );
        assert_eq!(timer_text(&rt).as_deref(), Some("25:00"));
    }

    /// A headless runtime attached to the real app spec, so `poll` runs each
    /// frame as it does in the app. The state opens the panel with a fresh timer.
    fn timer_runtime() -> Runtime<NotchState> {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        App::new(app_spec())
            .init(|| NotchState {
                visibility: Visibility::Open,
                ..NotchState::default()
            })
            .headless_runtime(viewport, Env::new(true, 1.0))
    }

    #[test]
    fn timer_controls_start_pause_and_reset() {
        let mut rt = timer_runtime();
        rt.frame(0.0);
        assert_eq!(timer_text(&rt).as_deref(), Some("25:00"));

        // Start.
        let (x, y) = rt.find("timer-toggle").expect("toggle button");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(rt.state.timer.is_running());
        assert!(!rt.state.pinned, "a timer press must not pin the shape");

        // One virtual second later the countdown shows 24:59.
        rt.frame(1.0);
        assert_eq!(
            timer_text(&rt).as_deref(),
            Some("24:59"),
            "timer state {:?}",
            rt.state.timer
        );

        // Pause.
        let (x, y) = rt.find("timer-toggle").expect("toggle button");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(!rt.state.timer.is_running());

        // Reset returns to 25:00 and stays paused.
        let (x, y) = rt.find("timer-reset").expect("reset button");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(timer_text(&rt).as_deref(), Some("25:00"));
        assert!(!rt.state.timer.is_running());
        assert_eq!(rt.state.timer.remaining_secs(), 1500);
    }

    #[test]
    fn set_clock_formats_and_only_reports_visible_changes() {
        let mut state = NotchState::default();
        assert_eq!(state.clock_label, "9:41");
        assert_eq!(state.clock_hhmm, u16::MAX);

        // The first reading replaces the placeholder pair and text.
        assert!(set_clock(&mut state, 13, 7));
        assert_eq!(state.clock_label, "1:07");
        assert_eq!(state.clock_hhmm, (13u16 << 8) | 7);

        // The same minute is a no-op: no relabel, not visible.
        assert!(!set_clock(&mut state, 13, 7));
        assert_eq!(state.clock_label, "1:07");

        // A new minute is visible.
        assert!(set_clock(&mut state, 13, 8));
        assert_eq!(state.clock_label, "1:08");

        // A different pair that formats the same is not a visible change.
        assert!(!set_clock(&mut state, 1, 8));
        assert_eq!(state.clock_label, "1:08");
        assert_eq!(state.clock_hhmm, (1u16 << 8) | 8);

        // Midnight renders as 12 and counts as a visible change.
        assert!(set_clock(&mut state, 0, 5));
        assert_eq!(state.clock_label, "12:05");
    }

    #[test]
    fn collapsed_scenes_show_the_clock_and_open_scene_shows_the_panel_title() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        for shape in [Shape::Notch, Shape::Island] {
            let mut rt = Runtime::new(
                NotchState {
                    shape,
                    ..Default::default()
                },
                view,
                viewport,
                Env::new(true, 1.0),
            );
            rt.frame(0.0);
            assert!(
                rt.find("clock").is_some(),
                "{shape:?} collapsed must contain the clock"
            );
            assert!(
                rt.elements().iter().any(|element| {
                    element.key.as_deref() == Some("clock")
                        && element.text.as_deref() == Some("9:41")
                }),
                "{shape:?} collapsed must show the deterministic 9:41 clock"
            );
        }

        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        assert!(
            rt.find("tab-timer").is_some(),
            "open scene must contain the Timer tab"
        );
        assert!(
            rt.find("tab-clipboard").is_some(),
            "open scene must contain the Clipboard tab"
        );
        assert!(
            rt.find("tab-media").is_some(),
            "open scene must contain the Media tab"
        );
        assert!(
            rt.find("tab-system").is_some(),
            "open scene must contain the System tab"
        );
        assert!(
            rt.elements().iter().any(|element| {
                element.key.as_deref() == Some("tab-timer")
                    && element.role == "tab"
                    && element.label.as_deref() == Some("Timer")
            }),
            "the selected Timer tab carries its accessible name and role"
        );
        assert!(
            rt.find("open-settings").is_none(),
            "headless runs have no settings window, so no Open settings button"
        );
    }

    #[test]
    fn panel_tab_defaults_to_timer() {
        assert_eq!(PanelTab::default(), PanelTab::Timer);
    }

    #[test]
    fn tab_rail_exposes_tab_roles_and_accessible_names() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        for (key, label) in [
            ("tab-timer", "Timer"),
            ("tab-clipboard", "Clipboard"),
            ("tab-media", "Media"),
            ("tab-system", "System"),
            ("tab-controls", "Controls"),
            ("tab-calculator", "Calculator"),
        ] {
            let tab = rt
                .elements()
                .into_iter()
                .find(|element| element.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("the tab rail must contain {key}"));
            assert_eq!(tab.role, "tab", "{key} must expose the tab role");
            assert_eq!(
                tab.label.as_deref(),
                Some(label),
                "{key} must carry its accessible name"
            );
            assert!(tab.focusable, "{key} must be keyboard focusable");
        }

        let rail = rt
            .elements()
            .into_iter()
            .find(|element| element.role == "tablist")
            .expect("the tab rail must expose the tablist role");
        assert_eq!(rail.label.as_deref(), Some("Panel"));
    }

    /// Whether any element in `rt` renders exactly `wanted`.
    fn has_text(rt: &Runtime<NotchState>, wanted: &str) -> bool {
        rt.elements()
            .iter()
            .any(|element| element.text.as_deref() == Some(wanted))
    }

    /// The text of the clipboard row keyed `clipboard-{index}`, if mounted.
    fn clipboard_row(rt: &Runtime<NotchState>, index: usize) -> Option<String> {
        let key = format!("clipboard-{index}");
        rt.elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some(key.as_str()))
            .and_then(|element| element.text)
    }

    #[test]
    fn clipboard_tab_switches_from_empty_state_to_rows_and_clears() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        assert!(rt.find("timer-value").is_some(), "Timer is the default tab");

        let (x, y) = rt.find("tab-clipboard").expect("clipboard tab");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.panel, PanelTab::Clipboard);
        assert!(!rt.state.pinned, "a tab press must not pin the shape");
        assert!(
            rt.find("timer-value").is_none(),
            "the Timer pane is unmounted"
        );
        assert!(has_text(&rt, "Nothing copied yet"));
        assert!(has_text(&rt, "Copy text in any app"));

        rt.state.clipboard.push(String::from("hello world"));
        rt.invalidate();
        rt.frame(0.0);
        assert_eq!(clipboard_row(&rt, 0).as_deref(), Some("hello world"));

        let (x, y) = rt.find("clipboard-clear").expect("clear button");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(rt.state.clipboard.is_empty());
        assert!(has_text(&rt, "Nothing copied yet"));

        let (x, y) = rt.find("tab-timer").expect("timer tab");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.panel, PanelTab::Timer);
        assert!(rt.find("timer-value").is_some());
    }

    /// The text of the element keyed `key`, if it is mounted.
    fn key_text(rt: &Runtime<NotchState>, key: &str) -> Option<String> {
        rt.elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some(key))
            .and_then(|element| element.text)
    }

    #[test]
    fn media_tab_shows_the_empty_state_and_switches_back() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        let (x, y) = rt.find("tab-media").expect("media tab");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.panel, PanelTab::Media);
        assert!(!rt.state.pinned, "a tab press must not pin the shape");
        assert!(has_text(&rt, "Nothing playing"));
        assert!(has_text(&rt, "Play something in any app"));
        assert!(
            rt.find("media-toggle").is_none(),
            "the empty state has no transport"
        );

        let (x, y) = rt.find("tab-timer").expect("timer tab");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.panel, PanelTab::Timer);
        assert!(rt.find("timer-value").is_some());
    }

    #[test]
    fn media_snapshot_renders_track_position_and_transport() {
        use openotch_platform::media::MediaSnapshot;

        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                panel: PanelTab::Media,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        let snapshot = MediaSnapshot {
            title: String::from("Track"),
            artist: String::from("Artist"),
            playing: false,
            position_secs: 63,
            duration_secs: 225,
            available: true,
        };
        assert!(rt.state.media.apply(snapshot));
        rt.invalidate();
        rt.frame(0.0);

        assert_eq!(key_text(&rt, "media-title").as_deref(), Some("Track"));
        assert_eq!(key_text(&rt, "media-artist").as_deref(), Some("Artist"));
        assert_eq!(
            key_text(&rt, "media-position").as_deref(),
            Some("1:03 / 3:45")
        );
        assert!(has_text(&rt, "Play"), "a paused track shows Play");
        for key in ["media-prev", "media-toggle", "media-next"] {
            assert!(rt.find(key).is_some(), "the Media pane must contain {key}");
        }

        rt.state.media.playing = true;
        rt.invalidate();
        rt.frame(0.0);
        assert!(has_text(&rt, "Pause"), "a playing track shows Pause");
        assert_eq!(
            key_text(&rt, "media-title").as_deref(),
            Some("Track"),
            "the track stays mounted across a playback change"
        );
    }

    #[test]
    fn system_tab_shows_the_three_rows_without_sampling() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        let (x, y) = rt.find("tab-system").expect("system tab");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.panel, PanelTab::System);
        assert!(!rt.state.pinned, "a tab press must not pin the shape");
        assert!(
            !rt.state.system.has_sample,
            "unit tests never touch the real sampler"
        );

        for key in ["system-cpu", "system-memory", "system-battery"] {
            assert!(rt.find(key).is_some(), "the System pane must contain {key}");
        }
        assert_eq!(key_text(&rt, "system-cpu").as_deref(), Some("0%"));
        assert_eq!(
            key_text(&rt, "system-memory").as_deref(),
            Some("0.0 / 0.0 GB")
        );
        assert_eq!(
            key_text(&rt, "system-battery").as_deref(),
            Some("No battery")
        );
        assert!(
            rt.find("timer-value").is_none(),
            "the Timer pane is unmounted"
        );

        let (x, y) = rt.find("tab-timer").expect("timer tab");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.panel, PanelTab::Timer);
        assert!(rt.find("timer-value").is_some());
    }

    #[test]
    fn controls_tab_shows_the_volume_mute_and_brightness_rows() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        let (x, y) = rt.find("tab-controls").expect("controls tab");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.panel, PanelTab::Controls);
        assert!(!rt.state.pinned, "a tab press must not pin the shape");

        for key in ["vol-down", "vol-up", "mute-toggle"] {
            assert!(
                rt.find(key).is_some(),
                "the Controls pane must contain {key}"
            );
        }
        assert!(has_text(&rt, "Brightness comes later"));
        assert_eq!(key_text(&rt, "audio-state").as_deref(), Some("Unavailable"));
        assert_eq!(key_text(&rt, "audio-volume").as_deref(), Some("0%"));
        assert!(
            has_text(&rt, "Mute"),
            "the mute control is present even when the endpoint is unavailable"
        );
        assert!(
            rt.find("timer-value").is_none(),
            "the Timer pane is unmounted"
        );
    }

    /// A headless runtime opened on Controls with a command channel attached.
    fn controls_runtime_with_audio()
    -> (Runtime<NotchState>, std::sync::mpsc::Receiver<AudioCommand>) {
        let (tx, rx) = std::sync::mpsc::channel();
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                panel: PanelTab::Controls,
                audio_tx: Some(tx),
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        (rt, rx)
    }

    #[test]
    fn mute_toggle_sends_exactly_one_command_per_press() {
        let (mut rt, rx) = controls_runtime_with_audio();
        rt.frame(0.0);

        let (x, y) = rt.find("mute-toggle").expect("mute button");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rx.try_recv(), Ok(AudioCommand::ToggleMute));
        assert!(rx.try_recv().is_err(), "one press sends one command");
    }

    #[test]
    fn volume_buttons_send_one_command_each() {
        let (mut rt, rx) = controls_runtime_with_audio();
        rt.frame(0.0);

        for (key, command) in [
            ("vol-down", AudioCommand::VolumeDown),
            ("vol-up", AudioCommand::VolumeUp),
        ] {
            let (x, y) = rt.find(key).expect("volume button");
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(0.0);
            assert_eq!(rx.try_recv(), Ok(command), "{key} sends one command");
            assert!(rx.try_recv().is_err(), "{key} sends no extra command");
        }
    }

    /// Press the element keyed `key` once and render the resulting frame.
    fn press(rt: &mut Runtime<NotchState>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
    }

    /// A headless runtime opened on the Calculator tab.
    fn calculator_runtime() -> Runtime<NotchState> {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                panel: PanelTab::Calculator,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        )
    }

    #[test]
    fn calculator_tab_evaluates_one_plus_two_and_clears() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(
            NotchState {
                visibility: Visibility::Open,
                ..Default::default()
            },
            view,
            viewport,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);

        press(&mut rt, "tab-calculator");
        assert_eq!(rt.state.panel, PanelTab::Calculator);
        assert!(!rt.state.pinned, "a tab press must not pin the shape");
        assert_eq!(key_text(&rt, "calc-value").as_deref(), Some("0"));

        press(&mut rt, "calc-1");
        assert_eq!(key_text(&rt, "calc-value").as_deref(), Some("1"));
        press(&mut rt, "calc-add");
        press(&mut rt, "calc-2");
        press(&mut rt, "calc-eq");
        assert_eq!(key_text(&rt, "calc-value").as_deref(), Some("3"));

        press(&mut rt, "calc-clear");
        assert_eq!(key_text(&rt, "calc-value").as_deref(), Some("0"));
        assert!(!rt.state.pinned, "a keypad press must not pin the shape");
    }

    #[test]
    fn calculator_division_by_zero_errors_until_clear() {
        let mut rt = calculator_runtime();
        rt.frame(0.0);

        press(&mut rt, "calc-8");
        press(&mut rt, "calc-div");
        press(&mut rt, "calc-0");
        press(&mut rt, "calc-eq");
        assert_eq!(key_text(&rt, "calc-value").as_deref(), Some("Error"));

        // Keys other than Clear are inert while the error stands.
        press(&mut rt, "calc-5");
        press(&mut rt, "calc-add");
        press(&mut rt, "calc-eq");
        assert_eq!(key_text(&rt, "calc-value").as_deref(), Some("Error"));

        press(&mut rt, "calc-clear");
        assert_eq!(key_text(&rt, "calc-value").as_deref(), Some("0"));
    }

    #[test]
    fn calculator_tab_mounts_every_key_and_the_display() {
        let mut rt = calculator_runtime();
        rt.frame(0.0);

        for key in [
            "calc-clear",
            "calc-sign",
            "calc-percent",
            "calc-div",
            "calc-7",
            "calc-8",
            "calc-9",
            "calc-mul",
            "calc-4",
            "calc-5",
            "calc-6",
            "calc-sub",
            "calc-1",
            "calc-2",
            "calc-3",
            "calc-add",
            "calc-0",
            "calc-dot",
            "calc-eq",
        ] {
            assert!(
                rt.find(key).is_some(),
                "the Calculator pane must contain {key}"
            );
        }
        assert_eq!(key_text(&rt, "calc-value").as_deref(), Some("0"));
        assert!(
            rt.find("timer-value").is_none(),
            "the Timer pane is unmounted"
        );

        let tab = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some("tab-calculator"))
            .expect("the tab rail must contain the Calculator tab");
        assert_eq!(tab.role, "tab");
        assert_eq!(tab.label.as_deref(), Some("Calculator"));
        assert!(tab.focusable, "the Calculator tab is keyboard focusable");
    }

    #[test]
    fn calculator_keys_meet_the_hit_target_and_fit_the_pane() {
        let mut rt = calculator_runtime();
        rt.frame(0.0);

        let pane_bottom = tokens::PANEL_HEIGHT - tokens::PANEL_PADDING;
        for key in ["calc-clear", "calc-7", "calc-4", "calc-1", "calc-0"] {
            let (_, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
            let element = rt
                .elements()
                .into_iter()
                .find(|element| element.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("missing {key}"));
            assert!(
                element.rect[3] >= tokens::CONTROL_HEIGHT,
                "{key} must be at least {} pt tall",
                tokens::CONTROL_HEIGHT
            );
            assert!(
                y + element.rect[3] / 2.0 <= pane_bottom,
                "{key} must stay inside the panel"
            );
        }
    }

    #[test]
    fn hovering_opens_then_leaving_collapses_after_the_leave_delay() {
        let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
        let mut rt = Runtime::new(NotchState::default(), view, viewport, Env::new(true, 1.0));
        rt.frame(0.0);

        let (x, y) = (viewport.0 / 2.0, tokens::NOTCH_COLLAPSED_HEIGHT / 2.0);
        rt.pointer_move(x, y);
        rt.frame(tokens::HOVER_OPEN_DELAY_MS as f64 / 1_000.0 + 0.01);
        assert_eq!(rt.state.visibility, Visibility::Open);

        // Far below the open panel, still inside the virtual window.
        rt.pointer_move(x, viewport.1 - 1.0);
        rt.frame(tokens::HOVER_LEAVE_DELAY_MS as f64 / 1_000.0 + 0.01);
        assert_eq!(rt.state.visibility, Visibility::Collapsed);
    }
}
