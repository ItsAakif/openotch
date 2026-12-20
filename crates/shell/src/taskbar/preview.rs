//! Hover window previews: pure state, timings, layout and poll hooks.
//!
//! One `PreviewState` and one pure `step` own dwell/swap/close behaviour;
//! `layout_preview` owns the 196 DIP x scale 6x3 card grid; `poll_preview`
//! arms at most one `wake_at` while a timer is active and none when hidden.
//! No live window, host thread or Win32 call is created in this module.

mod helpers;
mod hover;
mod layout;
mod model;
mod pending;
mod poll;
mod present;
mod shown;
mod step;

pub use hover::{bar_hover_change, click_app, hover_app, leave_all, leave_app, now_ms};
pub use layout::{
    EMPTY_COPY, LOADING_COPY, MAX_VISIBLE_CARDS, PreviewCardLayout, PreviewLayout, PreviewSlotKind,
    PreviewStatus, UNAVAILABLE_COPY, layout_preview, layout_preview_aspects, overflow_copy,
    platform_skin, proxy_slot_kind, slot_kind, window_title,
};
pub use model::{
    CLOSE_MS, DWELL_MS, PreviewAction, PreviewDismiss, PreviewEffects, PreviewEvent,
    PreviewPointer, PreviewSettings, PreviewState, PreviewTimer, PreviewTimerKind, PreviewToken,
    PreviewWindows, SCALE_DEFAULT_PERCENT, SCALE_MAX_PERCENT, SCALE_MIN_PERCENT, SWAP_MS,
    ShownPreview,
};
pub use poll::{
    MAX_PREVIEW_INBOX, PreviewOverlayController, apply_effects, apply_preview_event,
    apply_settings, clear_preview, flush_outbox, poll_preview, push_preview_event,
};
pub use present::{
    PreviewHoverTarget, PreviewPresentation, anchor_for, display_bounds, display_target_rect,
    presentation_for, preview_fill, proxy_preview_allowed,
};
pub use step::step;
