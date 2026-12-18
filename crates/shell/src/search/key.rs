//! Key mapping for the shared search surface.

use openotch_ui::rune::{Key, KeyEvent};

use super::state::{SearchPane, SearchUiEvent};

/// What a consumed key means for the surface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SearchKey {
    /// Feed this event into [`step`].
    Event(SearchUiEvent),
    /// The key is unbound and intentionally consumed (Shift+Enter).
    Consumed,
    /// Not a search-pane key.
    Ignore,
}

/// Map one key event inside the search surface to a search event.
///
/// Shift+Enter is intentionally unbound and consumed; it is never shown in
/// footer hints.
#[must_use]
pub fn map_key(event: &KeyEvent, pane: SearchPane) -> SearchKey {
    let ctrl = event.mods.ctrl || event.mods.cmd;
    let shift = event.mods.shift;
    match &event.key {
        Key::Up => SearchKey::Event(if pane == SearchPane::Actions {
            SearchUiEvent::MoveAction(-1)
        } else {
            SearchUiEvent::Move(-1)
        }),
        Key::Down => SearchKey::Event(if pane == SearchPane::Actions {
            SearchUiEvent::MoveAction(1)
        } else {
            SearchUiEvent::Move(1)
        }),
        Key::Tab => SearchKey::Event(SearchUiEvent::TogglePane),
        Key::Enter if ctrl && shift => SearchKey::Event(SearchUiEvent::RunAsAdmin),
        Key::Enter if ctrl => SearchKey::Event(SearchUiEvent::Reveal),
        Key::Enter if shift => SearchKey::Consumed,
        Key::Enter => SearchKey::Event(SearchUiEvent::Activate),
        Key::Text(text) if text == " " && pane == SearchPane::Actions && !ctrl => {
            SearchKey::Event(SearchUiEvent::Activate)
        }
        _ => SearchKey::Ignore,
    }
}
