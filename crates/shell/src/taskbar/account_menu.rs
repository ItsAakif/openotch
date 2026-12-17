//! The Start footer account menu.
//!
//! The menu is an independent layer above Start, mutually exclusive with the
//! power menu and the bar context menu. Its state machine is pure: Up and Down
//! move among the three rows, Enter or Space activates the focused row, and
//! Escape or Close dismisses the menu without touching Start. Change account
//! settings and Personal folder dispatch shell actions; Lock sends the
//! existing power Lock command through the tray channel. There is no Sign out
//! row.

use openotch_platform::power::PowerAction;
use openotch_ui::icons;
use openotch_ui::rune::{Icon, Key};

use super::view::request_shell;
use super::{BarState, ShellAction};

/// The three account menu rows in menu order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountAction {
    /// Open Windows Settings' account page.
    ChangeAccountSettings,
    /// Open the user's profile folder in File Explorer.
    PersonalFolder,
    /// Lock the current session through the existing power worker.
    Lock,
}

/// Every account action in menu order.
pub const ACCOUNT_ACTIONS: [AccountAction; 3] = [
    AccountAction::ChangeAccountSettings,
    AccountAction::PersonalFolder,
    AccountAction::Lock,
];

impl AccountAction {
    /// The visible and accessible row label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::ChangeAccountSettings => "Change account settings",
            Self::PersonalFolder => "Personal folder",
            Self::Lock => "Lock",
        }
    }

    /// The stable element key for the row.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::ChangeAccountSettings => "account-settings",
            Self::PersonalFolder => "account-folder",
            Self::Lock => "account-lock",
        }
    }

    /// The row's leading glyph from the shared icon set.
    #[must_use]
    pub fn glyph(self) -> &'static Icon {
        match self {
            Self::ChangeAccountSettings => &icons::USER,
            Self::PersonalFolder => &icons::FOLDER,
            Self::Lock => &icons::LOCK,
        }
    }
}

/// The account menu's explicit state machine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AccountMenuState {
    /// No account menu is open.
    #[default]
    Closed,
    /// The menu is open; `focus` is the keyboard cursor, if moved into it.
    Open {
        /// The focused row, if the keyboard has moved into the menu.
        focus: Option<AccountAction>,
    },
}

/// What happened to the account menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountMenuEvent {
    /// Open a closed menu or close an open one.
    Toggle,
    /// Open the menu when it is closed.
    Open,
    /// Close the menu without an action.
    Close,
    /// `Esc` was pressed while the menu was open.
    Escape,
    /// A row was activated.
    Press(AccountAction),
    /// The keyboard cursor moved by one row (Up = -1, Down = +1).
    MoveFocus(isize),
}

/// The effects of one pure account-menu step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AccountMenuEffects {
    /// The visible state changed.
    pub changed: bool,
    /// The action the caller must dispatch, if any.
    pub action: Option<AccountAction>,
    /// The event was consumed by the open menu.
    pub consumed: bool,
}

/// Apply one event to the account menu state without performing any I/O.
#[must_use]
pub fn step(
    state: AccountMenuState,
    event: AccountMenuEvent,
) -> (AccountMenuState, AccountMenuEffects) {
    let changed = |next: AccountMenuState, action: Option<AccountAction>, consumed: bool| {
        (
            next,
            AccountMenuEffects {
                changed: next != state || action.is_some(),
                action,
                consumed,
            },
        )
    };
    match event {
        AccountMenuEvent::Toggle => match state {
            AccountMenuState::Closed => changed(AccountMenuState::Open { focus: None }, None, true),
            AccountMenuState::Open { .. } => changed(AccountMenuState::Closed, None, true),
        },
        AccountMenuEvent::Open => match state {
            AccountMenuState::Closed => changed(AccountMenuState::Open { focus: None }, None, true),
            AccountMenuState::Open { .. } => changed(state, None, true),
        },
        AccountMenuEvent::Close | AccountMenuEvent::Escape => match state {
            AccountMenuState::Open { .. } => changed(AccountMenuState::Closed, None, true),
            AccountMenuState::Closed => changed(AccountMenuState::Closed, None, false),
        },
        AccountMenuEvent::MoveFocus(delta) => {
            let AccountMenuState::Open { focus } = state else {
                return changed(AccountMenuState::Closed, None, false);
            };
            let index = focus.and_then(|action| {
                ACCOUNT_ACTIONS
                    .iter()
                    .position(|candidate| *candidate == action)
            });
            let next_index = match index {
                Some(index) => {
                    (index as isize + delta).rem_euclid(ACCOUNT_ACTIONS.len() as isize) as usize
                }
                None if delta >= 0 => 0,
                None => ACCOUNT_ACTIONS.len() - 1,
            };
            changed(
                AccountMenuState::Open {
                    focus: Some(ACCOUNT_ACTIONS[next_index]),
                },
                None,
                true,
            )
        }
        AccountMenuEvent::Press(action) => {
            let AccountMenuState::Open { .. } = state else {
                return changed(AccountMenuState::Closed, None, false);
            };
            changed(AccountMenuState::Closed, Some(action), true)
        }
    }
}

/// Apply one event to the bar state and dispatch the selected action.
///
/// Opening closes the power menu and the context menu so only one transient
/// menu is ever visible. Change account settings and Personal folder use the
/// native shell channel; Lock uses the existing power channel. A missing or
/// stopped channel becomes the honest notice those helpers already set.
pub(super) fn apply(state: &mut BarState, event: AccountMenuEvent) -> bool {
    let was_open = matches!(state.account_menu, AccountMenuState::Open { .. });
    let (next, effects) = step(state.account_menu, event);
    state.account_menu = next;
    if !was_open && matches!(next, AccountMenuState::Open { .. }) {
        state.close_power_menu();
        state.menu = None;
        state.arm_focus();
    }
    if let Some(action) = effects.action {
        match action {
            AccountAction::ChangeAccountSettings => {
                request_shell(state, ShellAction::AccountSettings);
            }
            AccountAction::PersonalFolder => {
                request_shell(state, ShellAction::PersonalFolder);
            }
            AccountAction::Lock => {
                state.send_power(PowerAction::Lock);
            }
        }
    }
    effects.changed
}

/// Handle one root-preview key while the account menu is open.
///
/// Returns `true` when the key belonged to the menu. Text keys other than
/// Space are left for the focused field, so typing never gets stolen.
pub(super) fn key(state: &mut BarState, key: &Key) -> bool {
    if !matches!(state.account_menu, AccountMenuState::Open { .. }) {
        return false;
    }
    match key {
        Key::Up => {
            apply(state, AccountMenuEvent::MoveFocus(-1));
            true
        }
        Key::Down => {
            apply(state, AccountMenuEvent::MoveFocus(1));
            true
        }
        Key::Enter => {
            press_focused(state);
            true
        }
        Key::Text(text) if text == " " => {
            press_focused(state);
            true
        }
        Key::Escape => {
            apply(state, AccountMenuEvent::Escape);
            true
        }
        _ => false,
    }
}

/// Activate the row under the keyboard cursor, when one is focused.
fn press_focused(state: &mut BarState) {
    if let AccountMenuState::Open {
        focus: Some(action),
    } = state.account_menu
    {
        apply(state, AccountMenuEvent::Press(action));
    }
}
