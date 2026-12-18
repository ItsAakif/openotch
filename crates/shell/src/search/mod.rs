//! Unified search UI: pure state, action capabilities, views and settings corpus.
//!
//! The shared result list and action pane are token-only and reused by Start
//! search now and the HyperSearch overlay in F9. The state machine is pure;
//! the shell executes its typed effects through injected channels.

pub mod actions;
mod key;
mod results;
pub mod settings_index;
pub mod state;
mod view;

pub use actions::{GENERIC_UNAVAILABLE_REASON, PIN_TO_START_REASON, UNINSTALL_DISABLED_REASON};
pub use key::{SearchKey, map_key};
pub use settings_index::search_entries;
pub use state::{
    PendingAction, SearchPane, SearchPhase, SearchUiEffects, SearchUiEvent, SearchUiState,
    action_event, step,
};

pub(crate) use view::{body_height, result_meta, search_body, selected_scroll_key};

#[cfg(test)]
#[path = "state_tests.rs"]
mod state_tests;

#[cfg(test)]
#[path = "settings_index_tests.rs"]
mod settings_index_tests;
