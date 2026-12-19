//! Root keyboard preview and transient dismissal for the bar.
//!
//! One key-preview handler is installed on every bar root. It owns Escape by
//! layer and never intercepts keys a focused field or control needs. Dismissal
//! is pure state: focus loss and outside clicks close the same transient
//! surfaces without restoring focus; an explicit action (Escape) may release
//! the focus lease.

use openotch_ui::rune::{Key, KeyEvent, Tx};

use crate::search::{SearchKey, SearchPane, map_key};

use super::account_menu::{self, AccountMenuEvent, AccountMenuState};
use super::flyout::{FlyoutKind, FlyoutState};
use super::power_menu::{self, PowerMenuEvent, PowerMenuState};
use super::{BarState, QuickPage, StartPage};

/// Why transient bar surfaces are being dismissed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DismissReason {
    /// The overlay lost foreground to another window.
    FocusLost,
    /// A press landed outside the overlay.
    OutsideClick,
    /// An explicit dismissal or completed local action.
    Action,
}

/// Close every transient bar surface and reset Start's query and cursor.
///
/// Focus loss and outside clicks never request a focus restore; an explicit
/// action sends one `Release` for this overlay's lease when anything closed.
/// Returns whether visible state changed, so duplicate events are idempotent.
pub fn dismiss_transient(state: &mut BarState, reason: DismissReason) -> bool {
    let mut changed = false;
    if state.flyout.is_open() {
        state.flyout.close();
        changed = true;
    }
    if state.menu.take().is_some() {
        changed = true;
    }
    if state.power_menu != PowerMenuState::Closed {
        state.close_power_menu();
        changed = true;
    }
    if state.account_menu != AccountMenuState::Closed {
        state.close_account_menu();
        changed = true;
    }
    if state.start_focus.take().is_some() {
        changed = true;
    }
    if state.start_page != StartPage::Home {
        state.start_page = StartPage::Home;
        changed = true;
    }
    let had_wifi_detail = state.wifi_watching || state.wifi_password.open;
    if state.quick_page == QuickPage::Wifi || had_wifi_detail {
        super::control_centre::stop_wifi_watch(state);
        changed |= had_wifi_detail;
    }
    let had_bluetooth_watch = state.bluetooth_watching;
    if state.quick_page == QuickPage::Bluetooth || had_bluetooth_watch {
        super::control_centre::stop_bluetooth_watch(state);
        changed |= had_bluetooth_watch;
    }
    if state.quick_page != QuickPage::Root {
        state.quick_page = QuickPage::Root;
        changed = true;
    }
    if state.wifi_focus.take().is_some() {
        changed = true;
    }
    if state.wifi_connecting.take().is_some() {
        changed = true;
    }
    if state.bluetooth_focus.take().is_some() {
        changed = true;
    }
    if state.tray_overflow.clear_transient() {
        changed = true;
    }
    if state.search.confirm_uninstall.take().is_some() {
        changed = true;
    }
    if !state.search_text.is_empty()
        || !state.search_edit.text.is_empty()
        || !state.panel_search_edit.text.is_empty()
    {
        state.clear_search();
        changed = true;
    }
    changed |= super::preview::clear_preview(state);
    if changed && reason == DismissReason::Action {
        state.release_focus();
    }
    changed
}

/// Rune's `on_focus` callback for a bar overlay.
///
/// On focus gain the worker verifies and binds this overlay, and the open
/// panel's text field is focused explicitly by its stable key so typing never
/// depends on `.autofocus()` running while the overlay was unfocused. On focus
/// loss every transient dismisses without a restore and the worker is told the
/// overlay blurred.
pub fn overlay_focus(state: &mut BarState, focused: bool, tx: &mut Tx) {
    if focused {
        state.overlay_focused();
        if let Some(key) = state.open_panel_focus_key() {
            tx.focus(key, false);
        }
    } else {
        dismiss_transient(state, DismissReason::FocusLost);
        state.overlay_blurred();
    }
}

/// The single root key-preview handler for every bar theme.
///
/// Escape closes the top-most layer: an open context or jump menu, then the
/// account menu, then the power menu, then an expanded Quick Settings detail
/// card, then the base flyout in one press. While the account or power menu is
/// open its navigation lives here so the root preview sees it first. Every
/// other key returns false, leaving Tab, arrows and text handling with the
/// focused field or control.
pub fn key_preview(state: &mut BarState, event: &KeyEvent, tx: &mut Tx) -> bool {
    if search_surface_open(state) && state.search.confirm_uninstall.is_some() {
        if let Some(ui_event) = crate::search::confirm_event(event, &state.search) {
            state.apply_search_event(ui_event);
        }
        return true;
    }
    if event.key != Key::Escape {
        if search_action_pane_key(state, event, tx) {
            return true;
        }
        if account_menu::key(state, &event.key) {
            return true;
        }
        if matches!(state.power_menu, PowerMenuState::Open { .. })
            && matches!(event.key, Key::Up | Key::Down | Key::Enter)
        {
            return power_menu_key(state, event.key.clone());
        }
        if state.flyout.kind() == Some(FlyoutKind::QuickSettings)
            && state.quick_page != QuickPage::Root
            && super::control_centre::page_key(state, &event.key, tx)
        {
            return true;
        }
        if state.flyout.kind() == Some(FlyoutKind::TrayOverflow)
            && super::tray_overflow::key(state, &event.key, tx)
        {
            return true;
        }
        return false;
    }
    if state.menu.take().is_some() {
        if !state.flyout.is_open()
            && !matches!(state.power_menu, PowerMenuState::Open { .. })
            && !matches!(state.account_menu, AccountMenuState::Open { .. })
        {
            state.release_focus();
        }
        return true;
    }
    if matches!(state.account_menu, AccountMenuState::Open { .. }) {
        account_menu::apply(state, AccountMenuEvent::Escape);
        return true;
    }
    if matches!(state.power_menu, PowerMenuState::Open { .. }) {
        power_menu::apply(state, PowerMenuEvent::Escape);
        return true;
    }
    if matches!(state.flyout, FlyoutState::None) {
        return false;
    }
    if state.flyout.kind() == Some(FlyoutKind::TrayOverflow) {
        // Close only the tray-overflow flyout and its cursor/notice; leave
        // Quick Settings and every other transient untouched.
        state.flyout.close();
        state.tray_overflow.clear_transient();
        state.release_focus();
        return true;
    }
    if state.flyout.kind() == Some(FlyoutKind::QuickSettings) && state.quick_page != QuickPage::Root
    {
        super::control_centre::collapse_detail(state, tx);
        return true;
    }
    dismiss_transient(state, DismissReason::Action);
    true
}

/// Whether the search surface is open (Start or standalone Search panel).
fn search_surface_open(state: &BarState) -> bool {
    matches!(
        state.flyout.kind(),
        Some(FlyoutKind::Start | FlyoutKind::Spotlight)
    )
}

/// Whether a key belongs to the action pane while it owns focus.
fn is_action_pane_key(key: &Key) -> bool {
    matches!(key, Key::Up | Key::Down | Key::Enter | Key::Tab)
        || matches!(key, Key::Text(text) if text == " ")
}

/// Route keys to the shared search state while the action pane owns focus.
fn search_action_pane_key(state: &mut BarState, event: &KeyEvent, tx: &mut Tx) -> bool {
    if state.search.pane != SearchPane::Actions || !search_surface_open(state) {
        return false;
    }
    if !is_action_pane_key(&event.key) {
        return false;
    }
    search_key(state, event, tx)
}

/// Handle one search-pane key through the shared pure state machine.
pub(super) fn search_key(state: &mut BarState, event: &KeyEvent, tx: &mut Tx) -> bool {
    match map_key(event, state.search.pane) {
        SearchKey::Event(event) => {
            state.apply_search_event(event);
            if let Some(key) = crate::search::selected_scroll_key(state) {
                tx.scroll_into_view(key);
            }
            true
        }
        SearchKey::Consumed => true,
        SearchKey::Ignore => false,
    }
}

/// Move or confirm inside the open power menu.
fn power_menu_key(state: &mut BarState, key: Key) -> bool {
    match key {
        Key::Up => {
            power_menu::apply(state, PowerMenuEvent::MoveFocus(-1));
            true
        }
        Key::Down => {
            power_menu::apply(state, PowerMenuEvent::MoveFocus(1));
            true
        }
        Key::Enter => {
            if let PowerMenuState::Open {
                focus: Some(action),
                ..
            } = state.power_menu
            {
                power_menu::apply(state, PowerMenuEvent::Press(action));
            }
            true
        }
        _ => false,
    }
}
