//! The shared power menu above Start's footer.
//!
//! The menu is an independent layer rather than a flyout kind, so opening it
//! leaves Start open behind it. Its state machine is pure: arming Restart or
//! Shut down sends nothing, confirming the same row sends once and closes the
//! menu, another row replaces the arm, and closing clears the arm. Lock and
//! Sleep act immediately. The view reads the panel and power-menu tokens and
//! paints through the shared popover surface, so every rim style is honoured.

use openotch_platform::power::PowerAction;
use openotch_ui::rune::{El, Key, KeyEvent, Tx, col, el, icon, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens};
use openotch_ui::{icons, tokens};

use super::flyout::{FlyoutKind, FlyoutState};
use super::geometry::{Rect, Size};
use super::panels::{
    PanelHost, PopoverClip, focus_ink, panel_display, popover_surface, start_panel_rect,
};
use super::{BarState, view};

/// The four power actions in menu order.
pub const POWER_ACTIONS: [PowerAction; 4] = [
    PowerAction::Lock,
    PowerAction::Sleep,
    PowerAction::Restart,
    PowerAction::Shutdown,
];

/// The power menu's explicit state machine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PowerMenuState {
    /// No power menu is open.
    #[default]
    Closed,
    /// The menu is open; `armed` holds the Restart/Shut down row awaiting a
    /// second press, and `focus` is the keyboard cursor.
    Open {
        /// The action waiting for a confirming second press, if any.
        armed: Option<PowerAction>,
        /// The focused row, if the keyboard has moved into the menu.
        focus: Option<PowerAction>,
    },
}

/// What happened to the power menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerMenuEvent {
    /// Open a closed menu or close an open one.
    Toggle,
    /// Open the menu when it is closed.
    Open,
    /// Close the menu and clear any armed action.
    Close,
    /// `Esc` was pressed while the menu was open.
    Escape,
    /// A row was activated.
    Press(PowerAction),
    /// The keyboard cursor moved by one row (Up = -1, Down = +1).
    MoveFocus(isize),
}

/// The effects of one pure power-menu step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PowerMenuEffects {
    /// The visible state changed.
    pub changed: bool,
    /// The action the caller must send to the power worker, if any.
    pub send: Option<PowerAction>,
    /// The event was consumed by the open menu.
    pub consumed: bool,
}

/// Whether an action needs a confirming second press.
#[must_use]
pub const fn needs_confirm(action: PowerAction) -> bool {
    matches!(action, PowerAction::Restart | PowerAction::Shutdown)
}

/// The label shown while the action is armed for a second press.
#[must_use]
pub const fn armed_label(action: PowerAction) -> &'static str {
    match action {
        PowerAction::Restart => "Press again to restart",
        PowerAction::Shutdown => "Press again to shut down",
        PowerAction::Lock => "Lock",
        PowerAction::Sleep => "Sleep",
    }
}

/// Apply one event to the power menu state without performing any I/O.
///
/// A disabled (unavailable) menu never sends and never arms. The caller sends
/// `effects.send` through the tray after applying the returned state.
#[must_use]
pub fn step(
    state: PowerMenuState,
    event: PowerMenuEvent,
    available: bool,
) -> (PowerMenuState, PowerMenuEffects) {
    let changed = |next: PowerMenuState, send: Option<PowerAction>, consumed: bool| {
        (
            next,
            PowerMenuEffects {
                changed: next != state || send.is_some(),
                send,
                consumed,
            },
        )
    };
    match event {
        PowerMenuEvent::Toggle => match state {
            PowerMenuState::Closed => changed(
                PowerMenuState::Open {
                    armed: None,
                    focus: None,
                },
                None,
                true,
            ),
            PowerMenuState::Open { .. } => changed(PowerMenuState::Closed, None, true),
        },
        PowerMenuEvent::Open => match state {
            PowerMenuState::Closed => changed(
                PowerMenuState::Open {
                    armed: None,
                    focus: None,
                },
                None,
                true,
            ),
            PowerMenuState::Open { .. } => changed(state, None, true),
        },
        PowerMenuEvent::Close | PowerMenuEvent::Escape => match state {
            PowerMenuState::Open { .. } => changed(PowerMenuState::Closed, None, true),
            PowerMenuState::Closed => changed(PowerMenuState::Closed, None, false),
        },
        PowerMenuEvent::MoveFocus(delta) => {
            let PowerMenuState::Open { armed, focus } = state else {
                return changed(PowerMenuState::Closed, None, false);
            };
            if !available {
                return changed(state, None, true);
            }
            let index = focus.and_then(|action| {
                POWER_ACTIONS
                    .iter()
                    .position(|candidate| *candidate == action)
            });
            let next_index = match index {
                Some(index) => {
                    (index as isize + delta).rem_euclid(POWER_ACTIONS.len() as isize) as usize
                }
                None if delta >= 0 => 0,
                None => POWER_ACTIONS.len() - 1,
            };
            let next = PowerMenuState::Open {
                armed,
                focus: Some(POWER_ACTIONS[next_index]),
            };
            changed(next, None, true)
        }
        PowerMenuEvent::Press(action) => {
            let PowerMenuState::Open { armed, .. } = state else {
                return changed(PowerMenuState::Closed, None, false);
            };
            if !available {
                return changed(state, None, true);
            }
            if !needs_confirm(action) {
                return changed(PowerMenuState::Closed, Some(action), true);
            }
            if armed == Some(action) {
                return changed(PowerMenuState::Closed, Some(action), true);
            }
            changed(
                PowerMenuState::Open {
                    armed: Some(action),
                    focus: Some(action),
                },
                None,
                true,
            )
        }
    }
}

/// Apply one event to the bar state and forward a confirmed action to the tray.
///
/// This is the only side effect of the menu: a confirmed `send` calls
/// [`BarState::send_power`], which reports a missing or stopped worker as an
/// honest notice. Returns whether anything changed.
pub(super) fn apply(state: &mut BarState, event: PowerMenuEvent) -> bool {
    let available = state.tray.power_available();
    let (next, effects) = step(state.power_menu, event, available);
    state.power_menu = next;
    if let Some(action) = effects.send {
        state.send_power(action);
    }
    effects.changed
}

/// Route keyboard events to the open power menu before inner handlers see them.
///
/// The handler is installed as a root key preview, so Escape closes only the
/// power menu first and never also clears Start's query or closes Start.
pub(super) fn key_preview(state: &mut BarState, event: &KeyEvent, _tx: &mut Tx) -> bool {
    if !matches!(state.power_menu, PowerMenuState::Open { .. }) {
        return false;
    }
    match event.key {
        Key::Escape => {
            apply(state, PowerMenuEvent::Escape);
            true
        }
        Key::Up => {
            apply(state, PowerMenuEvent::MoveFocus(-1));
            true
        }
        Key::Down => {
            apply(state, PowerMenuEvent::MoveFocus(1));
            true
        }
        Key::Enter => {
            if let PowerMenuState::Open {
                focus: Some(action),
                ..
            } = state.power_menu
            {
                apply(state, PowerMenuEvent::Press(action));
            }
            true
        }
        _ => false,
    }
}

/// The shared power menu element, anchored above Start's footer power target.
pub(super) fn power_menu(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    host: &PanelHost,
) -> Option<El> {
    if !matches!(state.power_menu, PowerMenuState::Open { .. })
        || state.flyout.kind() != Some(FlyoutKind::Start)
    {
        return None;
    }
    let menu = panel.power_menu;
    let available = state.tray.power_available();
    let height = menu_height(panel, available);
    let panel_rect = start_panel_rect(state, panel, host);
    let target = footer_power_target(panel_rect, panel);
    let safe = panel_display(host.display);
    let placed = FlyoutState::anchor_for(
        safe,
        Size {
            width: menu.width,
            height,
        },
        target,
        tokens::BAR_PANEL_ANCHOR_GAP,
    );
    let mut rows = col().w_full().gap(menu.item_gap);
    for action in POWER_ACTIONS {
        rows = rows.child(action_row(state, bar, panel, action, available));
    }
    let mut body = col().w_full().padding(menu.padding).gap(0.0).child(rows);
    if !available {
        let reason = unavailable_reason(state);
        body = body.child(
            row()
                .w_full()
                .h(menu.reason_h)
                .key("power-reason")
                .px(panel.padding)
                .items_center()
                .child(
                    text(reason)
                        .font(panel.meta_text)
                        .color(bar.text_secondary)
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap(),
                ),
        );
    }
    let fill = menu.surface.unwrap_or_else(|| view::menu_fill(bar));
    Some(
        popover_surface(panel, bar, fill, menu.radius, PopoverClip::Unclipped, body)
            .absolute(placed.x, placed.y)
            .w(menu.width)
            .h(height)
            .key("island-power-menu")
            .role("menu")
            .label_static("Power menu")
            .on_press(|_: &mut BarState| {})
            .on_escape(|s: &mut BarState, _tx| {
                apply(s, PowerMenuEvent::Escape);
            }),
    )
}

/// The menu's outer height: four rows plus the reason row when disabled.
fn menu_height(panel: &PanelTokens, available: bool) -> f32 {
    let menu = panel.power_menu;
    let rows = menu.padding * 2.0 + menu.item * 4.0 + menu.item_gap * 3.0;
    if available {
        rows
    } else {
        rows + menu.reason_h
    }
}

/// Start footer's power target rectangle in display coordinates.
fn footer_power_target(panel_rect: Rect, panel: &PanelTokens) -> Rect {
    let right = panel_rect.right() - panel.padding;
    let footer_top = panel_rect.bottom() - panel.padding - panel.start_footer;
    let size = panel.footer_target;
    Rect::new(
        right - size,
        footer_top + (panel.start_footer - size) / 2.0,
        size,
        size,
    )
}

/// The honest unavailable reason, appending the last worker failure if any.
fn unavailable_reason(state: &BarState) -> String {
    match state.tray.power_error.as_deref() {
        Some(reason) => format!("Power actions are unavailable in this run: {reason}"),
        None => String::from("Power actions are unavailable in this run"),
    }
}

/// One power action row.
fn action_row(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    action: PowerAction,
    available: bool,
) -> El {
    let menu = panel.power_menu;
    let (armed, focus) = match state.power_menu {
        PowerMenuState::Open { armed, focus } => (armed, focus),
        PowerMenuState::Closed => (None, None),
    };
    let name = action.label();
    let label = if !available {
        if menu.unavailable_suffix {
            format!("{name}: unavailable")
        } else {
            String::from(name)
        }
    } else if armed == Some(action) && needs_confirm(action) {
        String::from(armed_label(action))
    } else {
        String::from(name)
    };
    let accessible = if available {
        label.clone()
    } else {
        format!("{name}: unavailable")
    };
    let ink = if available {
        bar.text
    } else {
        bar.text.alpha(panel.disabled_alpha)
    };
    let focused = available && focus == Some(action);
    let mut labels = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(tokens::BAR_LABEL_GAP)
        .child(text(label.clone()).font(menu.text).color(ink).truncate());
    if available && armed == Some(action) && needs_confirm(action) {
        labels = labels.child(
            el().w(tokens::BAR_UNDERLINE_WIDTH)
                .h(tokens::BAR_UNDERLINE_HEIGHT)
                .radius(tokens::BAR_UNDERLINE_HEIGHT / 2.0)
                .fill(bar.accent)
                .key("power-armed-underline"),
        );
    }
    let mut row = row()
        .w_full()
        .h(menu.item)
        .key(action_key(action))
        .radius(menu.item_radius)
        .px(panel.padding)
        .gap(panel.gap)
        .items_center()
        .fill(if focused {
            panel.state_hover
        } else {
            tokens::TRANSPARENT
        })
        .role("button")
        .label(accessible.clone())
        .help(accessible)
        .child(icon(action_glyph(action), menu.glyph).color(ink))
        .child(labels);
    if available {
        row = row
            .hit()
            .focusable(true)
            .hover(panel.state_hover)
            .press_scale(tokens::PRESS_SCALE)
            .on_press(move |s: &mut BarState| {
                apply(s, PowerMenuEvent::Press(action));
            });
    } else {
        row = row.focusable(false);
    }
    if focused {
        row = row.border(panel.focus_ring, focus_ink(bar, panel));
    }
    row
}

/// The action's leading glyph from the shared icon set.
fn action_glyph(action: PowerAction) -> &'static openotch_ui::rune::Icon {
    match action {
        PowerAction::Lock => &icons::LOCK,
        PowerAction::Sleep => &icons::SLEEP,
        PowerAction::Restart => &icons::RESTART,
        PowerAction::Shutdown => &icons::SHUTDOWN,
    }
}

/// The stable element key for one action row.
fn action_key(action: PowerAction) -> &'static str {
    match action {
        PowerAction::Lock => "power-lock",
        PowerAction::Sleep => "power-sleep",
        PowerAction::Restart => "power-restart",
        PowerAction::Shutdown => "power-shutdown",
    }
}
