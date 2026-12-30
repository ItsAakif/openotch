//! Shared native-glass and headless fixture-glass plumbing.
//!
//! Both the notch and the taskbar overlay ask the same questions: can this
//! window host Rune's per-element Glass material, and is this a headless scene
//! that frosts an in-window fixture wallpaper? The view functions compute the
//! native capability from `Cx::window_backdrop_supported` and scope it for the
//! synchronous view build, while scene fixtures opt in through their state's
//! `fixture_glass_blur`.

use std::cell::Cell;

use openotch_ui::rune::{Cx, WindowBackdrop};

/// Blur sigma headless glass scenes use for the in-window fixture wallpaper.
pub const FIXTURE_GLASS_BLUR: f32 = 24.0;

thread_local! {
    static CURRENT_NATIVE_GLASS: Cell<Option<bool>> = const { Cell::new(None) };
}

/// Whether the live window can host Rune's per-element Glass material.
///
/// Windows 11 reports the Acrylic capability and Wayland reports Blur; every
/// other platform, and headless runs, report false.
#[must_use]
pub fn glass_native<S>(cx: &Cx<S>) -> bool {
    cx.window_backdrop_supported(WindowBackdrop::Acrylic)
        || cx.window_backdrop_supported(WindowBackdrop::Blur)
}

/// Scope a native-glass answer for the duration of one synchronous view build.
///
/// The previous answer is restored on drop, so nested views and parallel tests
/// never leak one window's capability into another.
#[must_use]
pub fn scope_glass_native(native: bool) -> GlassNativeScope {
    let previous = CURRENT_NATIVE_GLASS.with(|cell| cell.replace(Some(native)));
    GlassNativeScope(previous)
}

/// The native-glass answer scoped for the current view build, or false.
#[must_use]
pub fn current_native_glass() -> bool {
    CURRENT_NATIVE_GLASS.with(|cell| cell.get().unwrap_or(false))
}

/// Restores the previous scoped native-glass answer when dropped.
pub struct GlassNativeScope(Option<bool>);

impl Drop for GlassNativeScope {
    fn drop(&mut self) {
        CURRENT_NATIVE_GLASS.with(|cell| cell.set(self.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixture_setters_opt_in_without_native_glass() {
        let notch = crate::NotchState::default();
        assert_eq!(notch.fixture_glass(), 0.0);
        assert!(!notch.native_glass_available());
        let notch = notch.with_fixture_wallpaper(FIXTURE_GLASS_BLUR);
        assert_eq!(notch.fixture_glass(), FIXTURE_GLASS_BLUR);
        assert!(!notch.native_glass_available());
        let bar = crate::BarState::default();
        assert_eq!(bar.fixture_glass(), 0.0);
        assert!(!bar.native_glass_available());
        let mut bar = bar;
        bar.set_fixture_wallpaper(FIXTURE_GLASS_BLUR);
        assert_eq!(bar.fixture_glass(), FIXTURE_GLASS_BLUR);
        assert!(!bar.native_glass_available());
    }

    #[test]
    fn scoped_native_glass_restores_the_previous_answer() {
        assert!(!current_native_glass());
        {
            let _scope = scope_glass_native(true);
            assert!(current_native_glass());
            {
                let _inner = scope_glass_native(false);
                assert!(!current_native_glass());
            }
            assert!(current_native_glass(), "the outer scope returns");
        }
        assert!(!current_native_glass());
    }
}
