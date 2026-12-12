//! The bar's visibility state machine.
//!
//! One state, one event and one step function. No cluster of booleans, options
//! or timestamps encodes the mode: a hidden bar is `Off`, a fully interactive
//! bar is `Shown`, and an auto-hidden bar rests in `Peek` until the pointer
//! arrives. The step function is pure and returns effects instead of touching
//! the overlay, so every transition is unit-testable without a GPU.

/// Whether the floating bar is hidden, interactive or resting in peek.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// No surface: the overlay is hidden and polls no clock.
    #[default]
    Off,
    /// The bar is visible and every target is interactive.
    Shown,
    /// The auto-hidden bar has slid below the bottom edge until the pointer
    /// reaches the edge trigger.
    Peek,
}

/// What happened to the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The setting or a shortcut asks for the bar.
    Show,
    /// The setting or a shortcut hides the bar.
    Hide,
    /// The shortcut asks for the opposite of the current state.
    Toggle,
    /// The pointer entered (`true`) or left (`false`) the bar body.
    Hover(bool),
}

/// What the caller should do after a step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Effects {
    /// The visible state changed, so the view needs a frame.
    pub changed: bool,
    /// The new state has a surface.
    pub visible: bool,
}

/// Whether an active bar must reserve its visible height from the work area.
///
/// The reservation is a consequence of auto-hide, never an independent choice:
/// a bar that peeks below the edge reserves nothing, and a static bar always
/// reserves so a maximized window stops above it. An inactive bar owns no
/// surface and reserves nothing.
#[must_use]
pub const fn reserves_space(mode: super::BarMode, auto_hide: bool) -> bool {
    !matches!(mode, super::BarMode::Off) && !auto_hide
}

/// Apply one event and return the next state with its effects.
///
/// `auto_hide` turns a pointer leave into `Peek` (slid below the edge) instead
/// of keeping the bar `Shown`. The bottom-edge trigger promotes back to `Shown`,
/// so the hidden and interactive bar share one transition path.
#[must_use]
pub fn step(state: State, event: Event, auto_hide: bool) -> (State, Effects) {
    let next = match (state, event) {
        (State::Off, Event::Show | Event::Toggle) => State::Shown,
        (State::Peek, Event::Show) => State::Shown,
        (State::Peek, Event::Hover(true)) => State::Shown,
        (State::Shown, Event::Hover(false)) if auto_hide => State::Peek,
        (State::Shown | State::Peek, Event::Hide | Event::Toggle) => State::Off,
        _ => state,
    };
    (
        next,
        Effects {
            changed: next != state,
            visible: next != State::Off,
        },
    )
}
