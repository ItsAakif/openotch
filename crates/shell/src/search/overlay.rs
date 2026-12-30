//! Dedicated HyperSearch overlay: pure state machine and Rune surface exports.
//!
//! The overlay is a full-display transparent Rune surface with one centred
//! 720 pt panel. Its lifecycle is one explicit enum and one pure `step`; the
//! surface module wraps it with the editable query field, typed channels and
//! one-shot focus-grace timer, and the view module renders shared F8 search
//! components with tokens only.

#[path = "overlay_haze.rs"]
mod overlay_haze;
#[path = "overlay_surface.rs"]
mod overlay_surface;
#[path = "overlay_view.rs"]
mod overlay_view;

pub use overlay_surface::{
    HyperSearchChannels, HyperSearchHostSignal, HyperSearchSurface, SearchOverlayCommand,
    hypersearch_focus, hypersearch_key_preview, hypersearch_poll,
};
pub use overlay_view::{
    HYPERSEARCH_SCENES, hypersearch_app_spec, hypersearch_view, overlay_height, overlay_view,
};

use openotch_platform::search::{
    AppId, MAX_FILE_LIMIT, MIN_FILE_LIMIT, QueryId, Revision, SearchQuery, SearchScope,
};

use super::state::{SearchPane, SearchPhase, SearchUiEffects, SearchUiEvent, SearchUiState};

/// The one-shot focus-grace delay for an opening overlay: 150 ms.
pub const FOCUS_GRACE_MS: u64 = 150;
/// Stable Rune key of the overlay text input.
pub const INPUT_KEY: &str = "hypersearch-input";
/// Placeholder shown by the overlay input field.
pub const INPUT_PLACEHOLDER: &str = "Search apps, files and the web";
/// Hint shown when the overlay opened but focus did not arrive.
pub const UNFOCUSED_HINT: &str = "Click to type";

/// How focus stands during the opening handshake.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HyperSearchFocus {
    /// Focus was requested on show and has not been observed yet.
    #[default]
    Requested,
    /// Focus was observed; the overlay is interactive.
    Focused,
    /// The 150 ms grace delay elapsed without focus; "Click to type" shows.
    Unfocused,
}

/// Where an open request came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HyperSearchOrigin {
    /// The global Alt+Space shortcut (requests keys and marks Show as keyboard).
    Hotkey,
    /// The bar search entry (opens on the bar's display with its seed text).
    Bar,
}

/// The overlay lifecycle state machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HyperSearchState {
    /// No overlay is visible. Carries monotonic ids so a stale timer or
    /// snapshot from a previous session can never apply to the next one.
    Closed {
        /// Next session id handed to a fresh open.
        next_session: u64,
        /// Last query request id used by this surface.
        last_request: QueryId,
    },
    /// The overlay is shown and waits for keyboard focus.
    Opening {
        /// Focus handshake state.
        focus: HyperSearchFocus,
        /// Which entry point opened it.
        origin: HyperSearchOrigin,
        /// Session id matched by the one-shot grace timer.
        session: u64,
        /// Shared search state with the initial query already issued.
        search: SearchUiState,
    },
    /// The overlay owns focus and shows results and actions.
    Open {
        /// Shared search state (query, snapshot, selection, pending action).
        search: SearchUiState,
        /// Active pane mirrored from the shared state.
        pane: SearchPane,
        /// Session id of this open.
        session: u64,
    },
    /// An explicit dismissal asked the focus broker to restore the previous
    /// foreground; the overlay hides on the acknowledgement.
    Closing {
        /// Next session id handed to a fresh open.
        next_session: u64,
        /// Last query request id used by this surface.
        last_request: QueryId,
    },
}

impl Default for HyperSearchState {
    fn default() -> Self {
        Self::closed()
    }
}

impl HyperSearchState {
    /// The closed state with monotonic counters at their start.
    #[must_use]
    pub const fn closed() -> Self {
        Self::Closed {
            next_session: 1,
            last_request: QueryId(0),
        }
    }

    /// Build an already-open fixture state for scenes and tests.
    #[must_use]
    pub fn open_fixture(search: SearchUiState, pane: SearchPane) -> Self {
        Self::Open {
            search,
            pane,
            session: 1,
        }
    }

    /// Build an opening fixture state (used by the unfocused and loading scenes).
    #[must_use]
    pub fn opening_fixture(
        focus: HyperSearchFocus,
        origin: HyperSearchOrigin,
        search: SearchUiState,
    ) -> Self {
        Self::Opening {
            focus,
            origin,
            session: 1,
            search,
        }
    }

    /// The shared search state while the overlay is opening or open.
    #[must_use]
    pub fn search(&self) -> Option<&SearchUiState> {
        match self {
            Self::Opening { search, .. } | Self::Open { search, .. } => Some(search),
            Self::Closed { .. } | Self::Closing { .. } => None,
        }
    }

    /// Mutable shared search state while the overlay is opening or open.
    pub fn search_mut(&mut self) -> Option<&mut SearchUiState> {
        match self {
            Self::Opening { search, .. } | Self::Open { search, .. } => Some(search),
            Self::Closed { .. } | Self::Closing { .. } => None,
        }
    }

    /// Whether the overlay owns no visible surface.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        matches!(self, Self::Closed { .. })
    }

    /// Whether the overlay is visible (opening, open or waiting for release).
    #[must_use]
    pub fn is_visible(&self) -> bool {
        !self.is_closed()
    }

    /// The shown pane, defaulting to results when no search is open.
    #[must_use]
    pub fn pane(&self) -> SearchPane {
        match self {
            Self::Open { pane, .. } => *pane,
            Self::Opening { search, .. } => search.pane,
            Self::Closed { .. } | Self::Closing { .. } => SearchPane::Results,
        }
    }

    /// Whether the opening handshake timed out into the unfocused hint.
    #[must_use]
    pub fn is_unfocused_hint(&self) -> bool {
        matches!(
            self,
            Self::Opening {
                focus: HyperSearchFocus::Unfocused,
                ..
            }
        )
    }

    fn counters(&self) -> (u64, QueryId) {
        match self {
            Self::Closed {
                next_session,
                last_request,
            }
            | Self::Closing {
                next_session,
                last_request,
            } => (*next_session, *last_request),
            Self::Opening {
                session, search, ..
            }
            | Self::Open {
                session, search, ..
            } => (session.saturating_add(1).max(1), search.request_id),
        }
    }
}

/// One input or service event for the HyperSearch overlay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HyperSearchEvent {
    /// The global shortcut was pressed: opens when closed, closes when open.
    HotkeyPressed {
        /// Configured file-result limit for a fresh session.
        file_limit: u8,
    },
    /// The bar search entry asked to open with `seed` text on its display.
    ///
    /// Reopens while `Closing`, so a rapid close-then-click is not dropped.
    OpenFromBar {
        /// Text typed in the bar field before opening (usually empty).
        seed: String,
        /// Configured file-result limit for a fresh session.
        file_limit: u8,
    },
    /// The overlay gained keyboard focus (Rune on_focus or a click).
    FocusGained,
    /// The overlay lost keyboard focus (Rune on_focus or the focus broker).
    FocusLost,
    /// The one-shot 150 ms grace timer fired for `session`.
    GraceTimer {
        /// Session id the timer was armed for.
        session: u64,
    },
    /// The focus broker acknowledged a Release.
    Released {
        /// Whether the previous foreground window was restored.
        restored: bool,
    },
    /// Escape was pressed while the overlay is open.
    Escape,
    /// Shared search surface event delegated to the F8 state machine.
    Search(SearchUiEvent),
    /// Replace the mirrored pinned app ids (persisted dock pins).
    SetPinned(Vec<AppId>),
    /// Replace the mirrored Start-pinned app ids (persisted Openotch Start pins).
    SetStartPinned(Vec<AppId>),
    /// Update the configured file-result limit for later queries.
    SetFileLimit(u8),
}

/// One typed effect produced by [`step`]; the host or Rune state executes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HyperSearchEffects {
    /// Show the chosen display's overlay. `keyboard` marks the hotkey origin.
    Show {
        /// Session id of the new open.
        session: u64,
        /// Whether a keyboard entry point opened it.
        keyboard: bool,
    },
    /// Hide the overlay now (focus loss, action handoff or release ack).
    Hide,
    /// Arm the focus lease before showing.
    ArmFocus,
    /// Ask Rune to request keyboard focus on the overlay.
    RequestKeys,
    /// Focus the text input by its stable key after focus gain.
    FocusInput,
    /// Arm the one-shot focus-grace timer for `session`.
    StartGraceTimer {
        /// Session id the timer belongs to.
        session: u64,
    },
    /// Ask the focus broker to restore the previous foreground before hiding.
    ReleaseFocus,
    /// Tell the focus broker a launched target takes over; never restore.
    HandOffFocus,
    /// Execute one shared search effect.
    Search(SearchUiEffects),
}

fn fresh_search(file_limit: u8) -> SearchUiState {
    SearchUiState {
        scope: SearchScope::Global,
        file_limit: file_limit.clamp(MIN_FILE_LIMIT, MAX_FILE_LIMIT),
        ..SearchUiState::default()
    }
}

fn open_state(
    next_session: u64,
    last_request: QueryId,
    origin: HyperSearchOrigin,
    seed: String,
    file_limit: u8,
) -> (HyperSearchState, Vec<HyperSearchEffects>) {
    let session = next_session.max(1);
    let mut search = fresh_search(file_limit);
    let request = QueryId(last_request.0.saturating_add(1).max(1));
    search.request_id = request;
    search.last_revision = Revision(0);
    search.query = seed.clone();
    search.phase = SearchPhase::Loading;
    let keyboard = origin == HyperSearchOrigin::Hotkey;
    let effects = vec![
        HyperSearchEffects::Show { session, keyboard },
        HyperSearchEffects::ArmFocus,
        HyperSearchEffects::RequestKeys,
        HyperSearchEffects::StartGraceTimer { session },
        HyperSearchEffects::Search(SearchUiEffects::SendQuery(SearchQuery {
            request,
            text: seed,
            scope: SearchScope::Global,
            file_limit: search.file_limit,
        })),
    ];
    (
        HyperSearchState::Opening {
            focus: HyperSearchFocus::Requested,
            origin,
            session,
            search,
        },
        effects,
    )
}

/// Re-drive an overlay that is still opening without opening a new session.
///
/// A second bar click while the first show or key request is in flight re-emits
/// the whole open handshake on the same session: Show, ArmFocus, RequestKeys
/// and the grace timer, plus a fresh query for the new seed. An overlay stuck
/// in Opening therefore never drops the later click.
fn reopen_state(
    session: u64,
    origin: HyperSearchOrigin,
    last_request: QueryId,
    seed: String,
    file_limit: u8,
) -> (HyperSearchState, Vec<HyperSearchEffects>) {
    let mut search = fresh_search(file_limit);
    let request = QueryId(last_request.0.saturating_add(1).max(1));
    search.request_id = request;
    search.last_revision = Revision(0);
    search.query = seed.clone();
    search.phase = SearchPhase::Loading;
    let keyboard = origin == HyperSearchOrigin::Hotkey;
    let effects = vec![
        HyperSearchEffects::Show { session, keyboard },
        HyperSearchEffects::ArmFocus,
        HyperSearchEffects::RequestKeys,
        HyperSearchEffects::StartGraceTimer { session },
        HyperSearchEffects::Search(SearchUiEffects::SendQuery(SearchQuery {
            request,
            text: seed,
            scope: SearchScope::Global,
            file_limit: search.file_limit,
        })),
    ];
    (
        HyperSearchState::Opening {
            focus: HyperSearchFocus::Requested,
            origin,
            session,
            search,
        },
        effects,
    )
}

fn close_with_release(state: &HyperSearchState) -> (HyperSearchState, Vec<HyperSearchEffects>) {
    let (next_session, last_request) = state.counters();
    (
        HyperSearchState::Closing {
            next_session,
            last_request,
        },
        vec![HyperSearchEffects::ReleaseFocus],
    )
}

fn close_now(state: &HyperSearchState) -> (HyperSearchState, Vec<HyperSearchEffects>) {
    let (next_session, last_request) = state.counters();
    (
        HyperSearchState::Closed {
            next_session,
            last_request,
        },
        vec![HyperSearchEffects::Hide],
    )
}

fn delegate_search(
    state: HyperSearchState,
    event: SearchUiEvent,
) -> (HyperSearchState, Vec<HyperSearchEffects>) {
    let (focus, origin, session, search, is_opening) = match &state {
        HyperSearchState::Opening {
            focus,
            origin,
            session,
            search,
        } => (*focus, *origin, *session, search.clone(), true),
        HyperSearchState::Open {
            session, search, ..
        } => (
            HyperSearchFocus::Focused,
            HyperSearchOrigin::Hotkey,
            *session,
            search.clone(),
            false,
        ),
        _ => return (state, Vec::new()),
    };
    let (next_search, search_effects) = super::state::step(search, event);
    let closes = search_effects
        .iter()
        .any(|effect| matches!(effect, SearchUiEffects::CloseSurface));
    if closes {
        let mut effects: Vec<HyperSearchEffects> = search_effects
            .into_iter()
            .filter(|effect| !matches!(effect, SearchUiEffects::CloseSurface))
            .map(HyperSearchEffects::Search)
            .collect();
        effects.push(HyperSearchEffects::HandOffFocus);
        effects.push(HyperSearchEffects::Hide);
        let next = HyperSearchState::Closed {
            next_session: session.saturating_add(1).max(1),
            last_request: next_search.request_id,
        };
        return (next, effects);
    }
    let pane = next_search.pane;
    let next = if is_opening {
        HyperSearchState::Opening {
            focus,
            origin,
            session,
            search: next_search,
        }
    } else {
        HyperSearchState::Open {
            search: next_search,
            pane,
            session,
        }
    };
    let effects = search_effects
        .into_iter()
        .map(HyperSearchEffects::Search)
        .collect();
    (next, effects)
}

/// Apply one event purely, returning the next state and typed effects.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn step(
    state: HyperSearchState,
    event: HyperSearchEvent,
) -> (HyperSearchState, Vec<HyperSearchEffects>) {
    match event {
        HyperSearchEvent::HotkeyPressed { file_limit } => match state {
            HyperSearchState::Closed {
                next_session,
                last_request,
            } => open_state(
                next_session,
                last_request,
                HyperSearchOrigin::Hotkey,
                String::new(),
                file_limit,
            ),
            HyperSearchState::Opening { .. } | HyperSearchState::Open { .. } => {
                close_with_release(&state)
            }
            other => (other, Vec::new()),
        },
        HyperSearchEvent::OpenFromBar { seed, file_limit } => match state {
            HyperSearchState::Closed {
                next_session,
                last_request,
            } => open_state(
                next_session,
                last_request,
                HyperSearchOrigin::Bar,
                seed,
                file_limit,
            ),
            HyperSearchState::Opening {
                origin,
                session,
                search,
                ..
            } => reopen_state(session, origin, search.request_id, seed, file_limit),
            HyperSearchState::Closing {
                next_session,
                last_request,
            } => open_state(
                next_session,
                last_request,
                HyperSearchOrigin::Bar,
                seed,
                file_limit,
            ),
            other => (other, Vec::new()),
        },
        HyperSearchEvent::FocusGained => match state {
            HyperSearchState::Opening {
                search, session, ..
            } => {
                let pane = search.pane;
                (
                    HyperSearchState::Open {
                        search,
                        pane,
                        session,
                    },
                    vec![HyperSearchEffects::FocusInput],
                )
            }
            HyperSearchState::Open { .. } => (state, vec![HyperSearchEffects::FocusInput]),
            other => (other, Vec::new()),
        },
        HyperSearchEvent::FocusLost => match state {
            HyperSearchState::Opening { .. } | HyperSearchState::Open { .. } => close_now(&state),
            HyperSearchState::Closing { .. } => {
                let (next_session, last_request) = state.counters();
                (
                    HyperSearchState::Closed {
                        next_session,
                        last_request,
                    },
                    vec![HyperSearchEffects::Hide],
                )
            }
            closed => (closed, Vec::new()),
        },
        HyperSearchEvent::GraceTimer { session } => match state {
            HyperSearchState::Opening {
                focus: HyperSearchFocus::Requested,
                origin,
                session: current,
                search,
            } if current == session => (
                HyperSearchState::Opening {
                    focus: HyperSearchFocus::Unfocused,
                    origin,
                    session: current,
                    search,
                },
                Vec::new(),
            ),
            other => (other, Vec::new()),
        },
        HyperSearchEvent::Released { restored: _ } => match state {
            HyperSearchState::Closing {
                next_session,
                last_request,
            } => (
                HyperSearchState::Closed {
                    next_session,
                    last_request,
                },
                vec![HyperSearchEffects::Hide],
            ),
            other => (other, Vec::new()),
        },
        HyperSearchEvent::Escape => match state {
            HyperSearchState::Opening { .. } | HyperSearchState::Open { .. } => {
                close_with_release(&state)
            }
            other => (other, Vec::new()),
        },
        HyperSearchEvent::Search(event) => delegate_search(state, event),
        HyperSearchEvent::SetPinned(ids) => {
            let next = match state {
                HyperSearchState::Opening {
                    focus,
                    origin,
                    session,
                    mut search,
                } => {
                    search.set_pinned_ids(&ids);
                    HyperSearchState::Opening {
                        focus,
                        origin,
                        session,
                        search,
                    }
                }
                HyperSearchState::Open {
                    mut search,
                    pane,
                    session,
                } => {
                    search.set_pinned_ids(&ids);
                    HyperSearchState::Open {
                        search,
                        pane,
                        session,
                    }
                }
                other => other,
            };
            (next, Vec::new())
        }
        HyperSearchEvent::SetStartPinned(ids) => {
            let next = match state {
                HyperSearchState::Opening {
                    focus,
                    origin,
                    session,
                    mut search,
                } => {
                    search.set_start_pinned_ids(&ids);
                    HyperSearchState::Opening {
                        focus,
                        origin,
                        session,
                        search,
                    }
                }
                HyperSearchState::Open {
                    mut search,
                    pane,
                    session,
                } => {
                    search.set_start_pinned_ids(&ids);
                    HyperSearchState::Open {
                        search,
                        pane,
                        session,
                    }
                }
                other => other,
            };
            (next, Vec::new())
        }
        HyperSearchEvent::SetFileLimit(limit) => {
            let limit = limit.clamp(MIN_FILE_LIMIT, MAX_FILE_LIMIT);
            let next = match state {
                HyperSearchState::Opening {
                    focus,
                    origin,
                    session,
                    mut search,
                } => {
                    search.file_limit = limit;
                    HyperSearchState::Opening {
                        focus,
                        origin,
                        session,
                        search,
                    }
                }
                HyperSearchState::Open {
                    mut search,
                    pane,
                    session,
                } => {
                    search.file_limit = limit;
                    HyperSearchState::Open {
                        search,
                        pane,
                        session,
                    }
                }
                other => other,
            };
            (next, Vec::new())
        }
    }
}
