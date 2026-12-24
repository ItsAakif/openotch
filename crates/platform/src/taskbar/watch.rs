//! Event-driven app roster refresh: WinEvent hooks and a pure debounce.
//!
//! The taskbar worker thread installs out-of-context Win32 event hooks for
//! top-level window changes (foreground, minimize, create, destroy, show, hide
//! and DWM cloak state) and pumps its message queue while waiting for
//! commands and timers. Hook callbacks run on that thread; a short windowless
//! thread timer coalesces bursts of events into one roster refresh. While no
//! burst is pending no timer is armed and the worker blocks in `GetMessageW`,
//! so the idle path polls nothing.
//!
//! Event filtering and debounce timing are pure and unit-tested without
//! Win32; only [`WatchGuard::install`] and the hook callback call Win32. When
//! a hook cannot be installed the worker keeps running without live refresh.

#![allow(unsafe_code)]

use std::cell::RefCell;
use std::time::Instant;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Accessibility::{
    HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent, WINEVENTPROC,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, EVENT_OBJECT_CLOAKED, EVENT_OBJECT_CREATE, EVENT_OBJECT_DESTROY,
    EVENT_OBJECT_HIDE, EVENT_OBJECT_SHOW, EVENT_OBJECT_UNCLOAKED, EVENT_SYSTEM_FOREGROUND,
    EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, GA_ROOT, GetAncestor,
    GetWindowThreadProcessId, KillTimer, OBJID_WINDOW, SetTimer, WINEVENT_OUTOFCONTEXT,
};

/// Debounce window that collapses a burst of window events into one refresh.
pub(crate) const DEBOUNCE_MS: u32 = 200;

/// The debounce window on the pure state machine's millisecond clock.
const DEBOUNCE_WINDOW_MS: u64 = DEBOUNCE_MS as u64;

/// Every WinEvent id that can change the app roster.
const WATCH_EVENTS: [u32; 9] = [
    EVENT_SYSTEM_FOREGROUND,
    EVENT_SYSTEM_MINIMIZESTART,
    EVENT_SYSTEM_MINIMIZEEND,
    EVENT_OBJECT_CREATE,
    EVENT_OBJECT_DESTROY,
    EVENT_OBJECT_SHOW,
    EVENT_OBJECT_HIDE,
    EVENT_OBJECT_CLOAKED,
    EVENT_OBJECT_UNCLOAKED,
];

/// Whether an event id is one of the watched window events.
fn is_watch_event(event: u32) -> bool {
    WATCH_EVENTS.contains(&event)
}

/// Pure filter: whether one WinEvent names a watched top-level window change.
///
/// `top_level` is true when the event's window is its own root ancestor and
/// non-null; `own_process` is true when the window belongs to Openotch. Child
/// windows and non-window accessibility objects never trigger a refresh, and
/// own-process windows are skipped because the overlay changes them constantly
/// and the Settings window refreshes the roster through its own host hook.
fn event_is_relevant(
    event: u32,
    id_object: i32,
    id_child: i32,
    top_level: bool,
    own_process: bool,
) -> bool {
    is_watch_event(event)
        && id_object == OBJID_WINDOW
        && id_child == CHILDID_SELF as i32
        && top_level
        && !own_process
}

/// Pure coalescer state for one debounce burst on a millisecond clock.
///
/// Invariant: `due_ms` is `Some` exactly while a burst is pending. The first
/// accepted event of a burst sets the deadline and asks for the timer; later
/// events inside the window change nothing. The timer tick fires exactly once
/// at or after the deadline and disarms; a stale tick while disarmed does
/// nothing, and [`Self::disarm`] drops a pending burst for shutdown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct RefreshDebounce {
    due_ms: Option<u64>,
}

impl RefreshDebounce {
    /// Start disarmed.
    const fn new() -> Self {
        Self { due_ms: None }
    }

    /// Whether a burst is pending and the timer must be armed.
    const fn armed(&self) -> bool {
        self.due_ms.is_some()
    }

    /// Record one accepted event at `now_ms`; true only for the first event of
    /// a burst, which must arm the one-shot debounce timer.
    fn on_event(&mut self, now_ms: u64) -> bool {
        if self.armed() {
            return false;
        }
        self.due_ms = Some(now_ms.saturating_add(DEBOUNCE_WINDOW_MS));
        true
    }

    /// Apply one timer tick at `now_ms`; true exactly once per burst when the
    /// debounce elapsed, which then disarms until the next accepted event.
    fn on_timer(&mut self, now_ms: u64) -> bool {
        match self.due_ms {
            Some(due) if now_ms >= due => {
                self.due_ms = None;
                true
            }
            _ => false,
        }
    }

    /// Drop a pending burst so a later stale tick cannot fire.
    fn disarm(&mut self) {
        self.due_ms = None;
    }
}

/// Watcher state shared by the hook callback and the worker message loop on
/// the one thread that installed the hooks.
struct WatchRuntime {
    debounce: RefreshDebounce,
    timer_id: usize,
    started: Instant,
}

thread_local! {
    /// Set on the taskbar worker thread before the hooks are installed and
    /// read by the hook callback and timer handler on that same thread.
    static RUNTIME: RefCell<Option<WatchRuntime>> = const { RefCell::new(None) };
}

/// Installed WinEvent hooks; dropping the guard unhooks them and kills any
/// pending debounce timer, so the worker exits without leaking either.
pub(crate) struct WatchGuard {
    hooks: Vec<HWINEVENTHOOK>,
}

impl WatchGuard {
    /// Install hooks for every watched event on the calling thread.
    ///
    /// Returns `None` when any hook cannot be installed; hooks installed so
    /// far are released and the caller keeps running without live refresh.
    /// The calling thread must pump messages for out-of-context callbacks.
    pub(crate) fn install() -> Option<Self> {
        RUNTIME.with(|cell| {
            *cell.borrow_mut() = Some(WatchRuntime {
                debounce: RefreshDebounce::new(),
                timer_id: 0,
                started: Instant::now(),
            });
        });
        let callback: WINEVENTPROC = Some(on_event);
        let mut hooks = Vec::with_capacity(WATCH_EVENTS.len());
        for event in WATCH_EVENTS {
            // SAFETY: `callback` is a valid `extern "system"` function pointer,
            // `WINEVENT_OUTOFCONTEXT` needs no module handle, and the hook
            // filters the single `event` id for all processes and threads.
            let hook = unsafe {
                SetWinEventHook(
                    event,
                    event,
                    std::ptr::null_mut(),
                    callback,
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                )
            };
            if hook.is_null() {
                drop(Self { hooks });
                return None;
            }
            hooks.push(hook);
        }
        Some(Self { hooks })
    }
}

impl Drop for WatchGuard {
    fn drop(&mut self) {
        for hook in self.hooks.drain(..) {
            // SAFETY: each hook came from a successful `SetWinEventHook` call
            // on this thread and has not been released yet.
            unsafe {
                let _ = UnhookWinEvent(hook);
            }
        }
        RUNTIME.with(|cell| {
            let Ok(mut slot) = cell.try_borrow_mut() else {
                return;
            };
            if let Some(runtime) = slot.take()
                && runtime.timer_id != 0
            {
                // SAFETY: `timer_id` was returned by `SetTimer` on this thread.
                unsafe {
                    let _ = KillTimer(std::ptr::null_mut(), runtime.timer_id);
                }
            }
        });
    }
}

/// Handle one `WM_TIMER` for the debounce timer on the worker thread.
///
/// Returns true when exactly one roster refresh is due. A tick before the
/// deadline leaves the timer armed; a stale tick while disarmed fires nothing.
pub(crate) fn on_timer() -> bool {
    RUNTIME.with(|cell| {
        let Ok(mut slot) = cell.try_borrow_mut() else {
            return false;
        };
        let Some(runtime) = slot.as_mut() else {
            return false;
        };
        let now = elapsed_ms(runtime.started);
        if runtime.debounce.on_timer(now) {
            kill_timer(runtime);
            true
        } else {
            false
        }
    })
}

/// Kill and forget the armed debounce timer.
fn kill_timer(runtime: &mut WatchRuntime) {
    if runtime.timer_id != 0 {
        // SAFETY: `timer_id` was returned by `SetTimer` on this thread and has
        // not been killed yet.
        unsafe {
            let _ = KillTimer(std::ptr::null_mut(), runtime.timer_id);
        }
        runtime.timer_id = 0;
    }
}

/// Milliseconds elapsed on the worker clock, saturating instead of wrapping.
fn elapsed_ms(started: Instant) -> u64 {
    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// Read whether a window is top-level and whether it belongs to this process.
fn window_facts(window: HWND) -> (bool, bool) {
    if window.is_null() {
        return (false, false);
    }
    // SAFETY: `window` is an OS handle from the event; both calls only read.
    unsafe {
        let top_level = GetAncestor(window, GA_ROOT) == window;
        let mut process_id = 0u32;
        GetWindowThreadProcessId(window, &mut process_id);
        (top_level, process_id == std::process::id())
    }
}

/// Record one accepted event and arm the debounce timer for a new burst.
fn note_event() {
    RUNTIME.with(|cell| {
        let Ok(mut slot) = cell.try_borrow_mut() else {
            return;
        };
        let Some(runtime) = slot.as_mut() else {
            return;
        };
        let now = elapsed_ms(runtime.started);
        if !runtime.debounce.on_event(now) {
            return;
        }
        // SAFETY: a null window creates a windowless thread timer that posts
        // `WM_TIMER` to this thread's queue, and a null callback is never
        // invoked. The timer repeats until `on_timer` kills it.
        let timer_id = unsafe { SetTimer(std::ptr::null_mut(), 0, DEBOUNCE_MS, None) };
        if timer_id == 0 {
            // Without a timer the burst cannot fire; disarm so the next
            // accepted event retries instead of staying pending forever.
            runtime.debounce.disarm();
        } else {
            runtime.timer_id = timer_id;
        }
    });
}

/// The out-of-context hook callback: filter and coalesce one window event.
unsafe extern "system" fn on_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    window: HWND,
    id_object: i32,
    id_child: i32,
    _thread: u32,
    _time: u32,
) {
    if !is_watch_event(event) || id_object != OBJID_WINDOW || id_child != CHILDID_SELF as i32 {
        return;
    }
    let (top_level, own_process) = window_facts(window);
    if event_is_relevant(event, id_object, id_child, top_level, own_process) {
        note_event();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_NAMECHANGE, EVENT_SYSTEM_MENUSTART, OBJID_CLIENT,
    };

    #[test]
    fn event_filter_accepts_top_level_window_events_and_rejects_noise() {
        for event in [
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_MINIMIZESTART,
            EVENT_SYSTEM_MINIMIZEEND,
            EVENT_OBJECT_CREATE,
            EVENT_OBJECT_DESTROY,
            EVENT_OBJECT_SHOW,
            EVENT_OBJECT_HIDE,
            EVENT_OBJECT_CLOAKED,
            EVENT_OBJECT_UNCLOAKED,
        ] {
            assert!(
                event_is_relevant(event, OBJID_WINDOW, 0, true, false),
                "watched event {event:#x} for a top-level window"
            );
        }
        for event in [
            EVENT_OBJECT_LOCATIONCHANGE,
            EVENT_OBJECT_NAMECHANGE,
            EVENT_SYSTEM_MENUSTART,
        ] {
            assert!(
                !event_is_relevant(event, OBJID_WINDOW, 0, true, false),
                "unrelated event {event:#x}"
            );
        }
        assert!(
            !event_is_relevant(EVENT_OBJECT_SHOW, OBJID_WINDOW, 0, false, false),
            "a child window is not top-level"
        );
        assert!(
            !event_is_relevant(EVENT_OBJECT_SHOW, OBJID_WINDOW, 1, true, false),
            "a child element of a top-level window is ignored"
        );
        assert!(
            !event_is_relevant(EVENT_OBJECT_SHOW, OBJID_CLIENT, 0, true, false),
            "a non-window accessibility object is ignored"
        );
        assert!(
            !event_is_relevant(EVENT_SYSTEM_FOREGROUND, OBJID_WINDOW, 0, true, true),
            "own-process windows are skipped"
        );
        assert!(
            !event_is_relevant(EVENT_SYSTEM_FOREGROUND, OBJID_WINDOW, 0, false, false),
            "a null target is not a top-level window"
        );
    }

    #[test]
    fn debounce_collapses_a_burst_into_one_fire_after_200_ms() {
        let mut debounce = RefreshDebounce::new();
        assert!(!debounce.armed());
        assert!(debounce.on_event(0), "the first event arms the timer");
        assert!(debounce.armed());
        assert_eq!(debounce.due_ms, Some(DEBOUNCE_WINDOW_MS));
        assert_eq!(DEBOUNCE_WINDOW_MS, 200);
        for now in [1, 50, 120, 199] {
            assert!(!debounce.on_event(now), "burst event at {now} coalesces");
        }
        assert_eq!(
            debounce.due_ms,
            Some(200),
            "the deadline stays first event + 200 ms"
        );
        assert!(!debounce.on_timer(199), "an early tick does not fire");
        assert!(debounce.armed(), "an early tick keeps the burst pending");
        assert!(debounce.on_timer(200), "fires once at the deadline");
        assert!(!debounce.armed(), "fire disarms");
        assert!(
            !debounce.on_timer(400),
            "a stale tick after fire does nothing"
        );
        assert!(!debounce.on_timer(10_000));
    }

    #[test]
    fn debounce_rearms_after_fire_and_disarms_on_stop() {
        let mut debounce = RefreshDebounce::new();
        assert!(debounce.on_event(1_000));
        assert!(debounce.on_timer(1_200));
        assert!(debounce.on_event(1_300), "a later event re-arms");
        assert_eq!(debounce.due_ms, Some(1_500));
        assert!(!debounce.on_event(1_499));
        assert!(debounce.on_timer(1_500));
        assert!(debounce.on_event(2_000));
        debounce.disarm();
        assert!(!debounce.armed());
        assert_eq!(debounce.due_ms, None);
        assert!(!debounce.on_timer(2_200), "a stopped burst never fires");
        assert!(!debounce.on_timer(9_999));
        assert!(debounce.on_event(3_000), "events after stop arm again");
    }
}
