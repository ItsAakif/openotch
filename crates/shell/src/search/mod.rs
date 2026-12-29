//! Unified search UI: pure state, action capabilities, views and settings corpus.
//!
//! The shared result list and action pane are token-only and reused by Start
//! search and the HyperSearch overlay. The state machine is pure; the shell
//! executes its typed effects through injected channels.

pub mod actions;
pub mod commands;
mod confirm;
mod key;
pub mod overlay;
mod results;
pub mod settings_index;
pub mod state;
mod surface;
mod view;

pub use actions::GENERIC_UNAVAILABLE_REASON;
pub use commands::{QuickCommand, evaluate};
pub(crate) use confirm::{CONFIRM_NO_KEY, confirm_event, confirm_overlay};
pub use key::{SearchKey, map_key};
pub use overlay::{
    FOCUS_GRACE_MS, HYPERSEARCH_SCENES, HyperSearchChannels, HyperSearchEffects, HyperSearchEvent,
    HyperSearchFocus, HyperSearchHostSignal, HyperSearchOrigin, HyperSearchState,
    HyperSearchSurface, INPUT_KEY, SearchOverlayCommand, hypersearch_app_spec, hypersearch_focus,
    hypersearch_key_preview, hypersearch_poll, hypersearch_view, overlay_height, overlay_view,
    step as overlay_step,
};
pub use settings_index::search_entries;
pub use state::{
    ConfirmButton, ConfirmUninstall, PendingAction, SearchPane, SearchPhase, SearchUiEffects,
    SearchUiEvent, SearchUiState, action_event, step,
};
pub use surface::{QueryIds, SearchSurface};

pub(crate) use view::{body_height, result_meta, search_body, selected_scroll_key};

#[cfg(test)]
#[path = "state_tests.rs"]
mod state_tests;

#[cfg(test)]
#[path = "settings_index_tests.rs"]
mod settings_index_tests;

#[cfg(test)]
#[path = "overlay_tests.rs"]
mod overlay_tests;
