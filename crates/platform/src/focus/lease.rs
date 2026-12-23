//! Pure focus-lease state machine for the overlay focus broker.
//!
//! The worker feeds foreground observations and commands into `FocusLease`
//! and executes the returned outcome. Keeping the lease pure lets tests cover
//! capture, binding, release-only-if-ours, fallback, handoff and stale
//! acknowledgements without any Win32 call.

use super::OverlayFocusId;

/// Opaque native window value used by the pure lease helper.
pub(super) type RawWindow = isize;

/// The foreground window classified by process ownership.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Foreground {
    /// No foreground window is reported.
    None,
    /// A window owned by this process (an overlay or the settings window).
    Own(RawWindow),
    /// A window owned by another process, eligible as a return target.
    Foreign(RawWindow),
}

/// Where a release should send foreground, decided by the pure lease.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReleaseTarget {
    /// Restore the saved previous window.
    Saved(RawWindow),
    /// The saved window was stale; use the shell or desktop window.
    Fallback,
    /// The overlay no longer owns foreground; do not call `SetForegroundWindow`.
    Skip,
}

/// The observable result of one pure lease transition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LeaseEvent {
    /// The armed owner lost foreground to another window.
    FocusLost(OverlayFocusId),
    /// A release was processed; `restored` is true only for a saved target.
    Release {
        /// The owner being acknowledged.
        owner: OverlayFocusId,
        /// What the worker should do with foreground.
        target: ReleaseTarget,
        /// Whether a saved target (not the fallback) was chosen.
        restored: bool,
    },
}

/// The pure focus-lease state machine.
///
/// It records only foreign-process foreground windows as return targets and
/// binds an overlay handle only after Rune reports focus or an armed lease
/// for that same owner sees an own-process foreground window while its bind
/// is still pending.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct FocusLease {
    owner: Option<OverlayFocusId>,
    armed: bool,
    overlay: Option<RawWindow>,
    return_target: Option<RawWindow>,
    last_foreign: Option<RawWindow>,
}

impl FocusLease {
    /// Remember a foreign-process foreground window as the latest return target.
    pub(super) fn observe_foreign(&mut self, window: RawWindow) {
        if window != 0 {
            self.last_foreign = Some(window);
        }
    }

    /// The saved return target, if one was captured for this activation.
    pub(super) fn return_target(&self) -> Option<RawWindow> {
        self.return_target
    }

    /// Arm the lease for `owner`, capturing the current foreign foreground.
    ///
    /// An own-process foreground window is never captured as the return target.
    /// Arming a new or different owner leaves the overlay unbound: an
    /// own-process foreground window at that point belongs to another overlay
    /// (for example the bar whose search icon opened HyperSearch), so adopting
    /// it would make the activating overlay's own focus look like focus loss.
    /// Re-arming the already-owned overlay still accepts its own foreground
    /// window as the pending bind, so click-open works in either callback order.
    pub(super) fn arm(&mut self, owner: OverlayFocusId, foreground: Foreground) {
        let same_owner = self.owner == Some(owner);
        if !(same_owner && self.armed) {
            self.overlay = None;
        }
        self.owner = Some(owner);
        self.armed = true;
        match foreground {
            Foreground::Foreign(window) => {
                self.observe_foreign(window);
                self.return_target = Some(window);
            }
            Foreground::Own(window) => {
                self.return_target = self.last_foreign;
                if same_owner && self.overlay.is_none() {
                    self.overlay = Some(window);
                }
            }
            Foreground::None => {
                self.return_target = self.last_foreign;
            }
        }
    }

    /// Handle Rune's focus-gain report for `owner`.
    pub(super) fn overlay_focused(
        &mut self,
        owner: OverlayFocusId,
        foreground: Foreground,
    ) -> Option<LeaseEvent> {
        match foreground {
            Foreground::Own(window) => {
                if let Some(active) = self.owner
                    && active != owner
                {
                    if self.armed {
                        let lost = active;
                        self.clear();
                        return Some(LeaseEvent::FocusLost(lost));
                    }
                    self.clear();
                }
                self.owner = Some(owner);
                self.overlay = Some(window);
                None
            }
            Foreground::Foreign(window) => {
                self.observe_foreign(window);
                if self.armed {
                    let owner = self.owner.take()?;
                    self.clear();
                    Some(LeaseEvent::FocusLost(owner))
                } else {
                    None
                }
            }
            Foreground::None => None,
        }
    }

    /// Handle Rune's focus-loss report; the shell already dismissed its surfaces.
    pub(super) fn overlay_blurred(&mut self, owner: OverlayFocusId) {
        if self.owner == Some(owner) {
            self.clear();
        }
    }

    /// Handle one foreground change observed by the WinEvent hook.
    pub(super) fn foreground_changed(&mut self, foreground: Foreground) -> Option<LeaseEvent> {
        match foreground {
            Foreground::None => None,
            Foreground::Foreign(window) => {
                self.observe_foreign(window);
                if self.armed {
                    let owner = self.owner.take()?;
                    self.clear();
                    Some(LeaseEvent::FocusLost(owner))
                } else {
                    self.clear();
                    None
                }
            }
            Foreground::Own(window) => {
                self.owner?;
                if self.overlay == Some(window) {
                    return None;
                }
                if self.overlay.is_none() {
                    // Bind pending: an unknown own-process foreground window is
                    // accepted as the activating overlay.
                    self.overlay = Some(window);
                    return None;
                }
                let owner = self.owner;
                let was_armed = self.armed;
                self.clear();
                if was_armed {
                    owner.map(LeaseEvent::FocusLost)
                } else {
                    None
                }
            }
        }
    }

    /// Release the lease for `owner`, restoring only when the overlay still owns foreground.
    pub(super) fn release(
        &mut self,
        owner: OverlayFocusId,
        foreground: Foreground,
        saved_valid: bool,
    ) -> LeaseEvent {
        let matches = self.owner == Some(owner);
        let overlay = self.overlay;
        let saved = self.return_target;
        if matches {
            self.clear();
        }
        let ours = matches && overlay.is_some_and(|bound| foreground == Foreground::Own(bound));
        if !ours {
            return LeaseEvent::Release {
                owner,
                target: ReleaseTarget::Skip,
                restored: false,
            };
        }
        match saved {
            Some(window) if saved_valid => LeaseEvent::Release {
                owner,
                target: ReleaseTarget::Saved(window),
                restored: true,
            },
            _ => LeaseEvent::Release {
                owner,
                target: ReleaseTarget::Fallback,
                restored: false,
            },
        }
    }

    /// End the lease without restoring focus.
    pub(super) fn handoff(&mut self, owner: OverlayFocusId) {
        if self.owner == Some(owner) {
            self.clear();
        }
    }

    /// Drop the lease for a surface that is closing or destroyed.
    pub(super) fn forget(&mut self, owner: OverlayFocusId) {
        if self.owner == Some(owner) {
            self.clear();
        }
    }

    /// Clear the activation while keeping the last foreign window for the next arm.
    pub(super) fn clear(&mut self) {
        self.owner = None;
        self.armed = false;
        self.overlay = None;
        self.return_target = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWNER: OverlayFocusId = OverlayFocusId(1);
    const OTHER: OverlayFocusId = OverlayFocusId(2);

    fn bound_lease(return_target: RawWindow) -> FocusLease {
        let mut lease = FocusLease::default();
        lease.observe_foreign(return_target);
        lease.arm(OWNER, Foreground::Foreign(return_target));
        assert_eq!(lease.foreground_changed(Foreground::Own(100)), None);
        lease
    }

    #[test]
    fn capture_ignores_own_windows_and_records_only_foreign_targets() {
        let mut lease = FocusLease::default();
        assert_eq!(lease.foreground_changed(Foreground::Own(7)), None);
        assert_eq!(lease.return_target(), None);
        assert_eq!(lease.foreground_changed(Foreground::Foreign(42)), None);
        lease.arm(OWNER, Foreground::Own(7));
        assert_eq!(lease.return_target(), Some(42));
        assert_eq!(
            lease.overlay, None,
            "a new owner never adopts the own-process window that was already foreground"
        );
        assert_eq!(lease.foreground_changed(Foreground::Own(7)), None);
        assert_eq!(
            lease.overlay,
            Some(7),
            "the pending bind accepts it once observed"
        );
    }

    #[test]
    fn arm_captures_the_current_foreign_foreground_and_binds_a_pending_own_window() {
        let mut lease = FocusLease::default();
        lease.arm(OWNER, Foreground::Foreign(42));
        assert_eq!(lease.return_target(), Some(42));
        assert_eq!(lease.overlay, None, "bind waits for the overlay");
        assert_eq!(lease.foreground_changed(Foreground::Own(7)), None);
        assert_eq!(lease.overlay, Some(7));
        assert_eq!(lease.foreground_changed(Foreground::Own(7)), None);
        assert_eq!(
            lease.foreground_changed(Foreground::Own(8)),
            Some(LeaseEvent::FocusLost(OWNER))
        );
    }

    #[test]
    fn arming_a_new_owner_ignores_the_foreground_bar_window_and_binds_its_own() {
        const BAR: OverlayFocusId = OverlayFocusId(3);
        const SEARCH: OverlayFocusId = OverlayFocusId(4);

        let mut lease = FocusLease::default();
        lease.observe_foreign(42);
        lease.arm(BAR, Foreground::Foreign(42));
        assert_eq!(lease.foreground_changed(Foreground::Own(7)), None);
        assert_eq!(lease.overlay, Some(7), "the bar binds its own window");

        // Clicking the bar search icon leaves bar hwnd 7 foreground while the
        // HyperSearch owner arms. The bar window must not be adopted for search.
        lease.arm(SEARCH, Foreground::Own(7));
        assert_eq!(lease.owner, Some(SEARCH));
        assert_eq!(
            lease.overlay, None,
            "the bar window is not adopted by the new owner"
        );
        assert_eq!(lease.return_target(), Some(42));

        // RequestKeys focuses HyperSearch hwnd 8: it binds instead of counting
        // as focus loss for a different own-process window.
        assert_eq!(lease.foreground_changed(Foreground::Own(8)), None);
        assert_eq!(lease.overlay, Some(8));
        assert_eq!(lease.foreground_changed(Foreground::Own(8)), None);

        // Another own-process window (the bar) taking foreground is real loss.
        assert_eq!(
            lease.foreground_changed(Foreground::Own(7)),
            Some(LeaseEvent::FocusLost(SEARCH))
        );
        assert_eq!(lease.owner, None);
        assert_eq!(lease.overlay, None);
    }

    #[test]
    fn overlay_focused_binds_a_new_owner_after_the_bar_foreground_arm() {
        const BAR: OverlayFocusId = OverlayFocusId(3);
        const SEARCH: OverlayFocusId = OverlayFocusId(4);

        let mut lease = FocusLease::default();
        lease.observe_foreign(42);
        lease.arm(BAR, Foreground::Foreign(42));
        assert_eq!(lease.foreground_changed(Foreground::Own(7)), None);
        lease.arm(SEARCH, Foreground::Own(7));
        assert_eq!(lease.overlay, None);

        assert_eq!(lease.overlay_focused(SEARCH, Foreground::Own(8)), None);
        assert_eq!(lease.overlay, Some(8));
        assert_eq!(
            lease.foreground_changed(Foreground::Own(7)),
            Some(LeaseEvent::FocusLost(SEARCH))
        );
    }

    #[test]
    fn rearming_the_same_owner_still_adopts_its_own_foreground_when_unbound() {
        let mut lease = FocusLease::default();
        lease.observe_foreign(42);
        lease.arm(OWNER, Foreground::Foreign(42));
        assert_eq!(lease.overlay, None, "bind waits for the overlay");
        lease.arm(OWNER, Foreground::Own(7));
        assert_eq!(
            lease.overlay,
            Some(7),
            "same-owner re-arm adopts its own window"
        );
        assert_eq!(lease.return_target(), Some(42));
    }

    #[test]
    fn overlay_focused_binds_before_arm_and_arm_adopts_it() {
        let mut lease = FocusLease::default();
        lease.foreground_changed(Foreground::Foreign(42));
        assert_eq!(lease.overlay_focused(OWNER, Foreground::Own(7)), None);
        assert_eq!(lease.overlay, Some(7));
        lease.arm(OWNER, Foreground::Own(7));
        assert_eq!(lease.return_target(), Some(42));
        assert_eq!(lease.overlay, Some(7));
        assert_eq!(lease.foreground_changed(Foreground::Own(7)), None);
    }

    #[test]
    fn foreign_foreground_loses_focus_once_and_never_restores() {
        let mut lease = bound_lease(42);
        assert_eq!(
            lease.foreground_changed(Foreground::Foreign(55)),
            Some(LeaseEvent::FocusLost(OWNER))
        );
        assert_eq!(lease.foreground_changed(Foreground::Foreign(55)), None);
        assert_eq!(lease.return_target(), None);
        assert_eq!(
            lease.release(OWNER, Foreground::Foreign(55), true),
            LeaseEvent::Release {
                owner: OWNER,
                target: ReleaseTarget::Skip,
                restored: false,
            }
        );
    }

    #[test]
    fn release_restores_only_while_the_overlay_is_foreground() {
        let mut lease = bound_lease(42);
        assert_eq!(
            lease.release(OWNER, Foreground::Own(100), true),
            LeaseEvent::Release {
                owner: OWNER,
                target: ReleaseTarget::Saved(42),
                restored: true,
            }
        );
        assert_eq!(
            lease.release(OWNER, Foreground::Own(100), true),
            LeaseEvent::Release {
                owner: OWNER,
                target: ReleaseTarget::Skip,
                restored: false,
            },
            "a stale release acknowledges without restoring"
        );
    }

    #[test]
    fn release_skips_when_another_window_owns_foreground() {
        let mut lease = bound_lease(42);
        assert_eq!(
            lease.release(OWNER, Foreground::Own(101), true),
            LeaseEvent::Release {
                owner: OWNER,
                target: ReleaseTarget::Skip,
                restored: false,
            }
        );
    }

    #[test]
    fn release_falls_back_when_the_saved_target_is_stale() {
        let mut lease = bound_lease(42);
        assert_eq!(
            lease.release(OWNER, Foreground::Own(100), false),
            LeaseEvent::Release {
                owner: OWNER,
                target: ReleaseTarget::Fallback,
                restored: false,
            }
        );
    }

    #[test]
    fn handoff_ends_the_lease_without_a_restore_or_event() {
        let mut lease = bound_lease(42);
        lease.handoff(OWNER);
        assert_eq!(lease.owner, None);
        assert_eq!(
            lease.release(OWNER, Foreground::Own(100), true),
            LeaseEvent::Release {
                owner: OWNER,
                target: ReleaseTarget::Skip,
                restored: false,
            }
        );
    }

    #[test]
    fn blur_clears_the_lease_and_a_late_release_is_a_stale_ack() {
        let mut lease = bound_lease(42);
        lease.overlay_blurred(OWNER);
        assert_eq!(lease.foreground_changed(Foreground::Own(101)), None);
        assert_eq!(
            lease.release(OWNER, Foreground::Own(100), true),
            LeaseEvent::Release {
                owner: OWNER,
                target: ReleaseTarget::Skip,
                restored: false,
            }
        );
    }

    #[test]
    fn another_owner_focus_loses_the_bound_owner_once() {
        let mut lease = bound_lease(42);
        assert_eq!(
            lease.overlay_focused(OTHER, Foreground::Own(200)),
            Some(LeaseEvent::FocusLost(OWNER))
        );
        assert_eq!(lease.overlay_focused(OTHER, Foreground::Own(200)), None);
        assert_eq!(lease.owner, Some(OTHER));
        assert_eq!(lease.overlay, Some(200));
    }

    #[test]
    fn duplicate_arm_for_the_same_owner_keeps_the_bound_overlay() {
        let mut lease = bound_lease(42);
        lease.arm(OWNER, Foreground::Own(100));
        assert_eq!(lease.overlay, Some(100));
        assert_eq!(lease.return_target(), Some(42));
    }

    #[test]
    fn forget_drops_only_the_matching_owner() {
        let mut lease = bound_lease(42);
        lease.forget(OTHER);
        assert_eq!(lease.overlay, Some(100));
        lease.forget(OWNER);
        assert_eq!(lease.owner, None);
        assert_eq!(lease.overlay, None);
    }
}
