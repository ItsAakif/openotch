//! Shared search-surface seam reused by Start search and the HyperSearch overlay.
//!
//! The result list and action pane render any state that exposes the shared
//! pure [`SearchUiState`] and executes its events through
//! [`SearchSurface::apply_surface_event`]. `BarState` owns its inline Start and
//! Spotlight search; the dedicated HyperSearch overlay owns its own surface.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use openotch_platform::search::{AppId, QueryId};
use openotch_ui::rune::Pixels;

use super::state::{SearchUiEvent, SearchUiState};

/// Shared monotonic query id allocator for surfaces using one search worker.
///
/// Start search and HyperSearch share one `SearchService`; allocating ids from
/// one sequence keeps the worker's latest-wins comparison and each surface's
/// snapshot guard consistent across both surfaces.
#[derive(Clone, Debug, Default)]
pub struct QueryIds(Arc<AtomicU64>);

impl QueryIds {
    /// Create an allocator whose first query id is one.
    #[must_use]
    pub fn new() -> Self {
        Self(Arc::new(AtomicU64::new(0)))
    }

    /// Allocate the next id in the shared sequence, never zero.
    #[must_use]
    pub fn next(&self) -> QueryId {
        let value = self.0.fetch_add(1, Ordering::Relaxed).saturating_add(1);
        QueryId(if value == 0 { 1 } else { value })
    }
}

/// The state the shared result list, action pane and footer render and mutate.
pub trait SearchSurface: Sized + 'static {
    /// The shared pure search state.
    fn search_ui(&self) -> &SearchUiState;

    /// Uploaded icon pixels for an app id, when this surface owns a catalog.
    fn app_icon(&self, _id: &AppId) -> Option<&Pixels> {
        None
    }

    /// Apply one search UI event and execute its typed effects.
    fn apply_surface_event(&mut self, event: SearchUiEvent);
}
