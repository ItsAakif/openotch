//! Dock-size scaling shared by the island and Nothing taskbar views.
//!
//! Medium is the approved baseline and leaves every token unchanged. Small
//! subtracts 4 DIP and Large adds 6 DIP to the resting heights; hit targets
//! never drop below 32 DIP and the iOS magnify peak stays under 96 DIP. The
//! legacy iOS dock keeps its own DockSize tile mapping and never calls here.

use openotch_ui::theme::{BarTokens, IslandTokens, Theme};

use super::{BarState, DockSize};

/// Smallest hit target any scaled dock control may reach, in DIP.
const MIN_HIT_TARGET: f32 = 32.0;

/// Resting height delta in DIP for one dock size (Medium is zero).
#[must_use]
pub(crate) const fn height_delta(dock_size: DockSize) -> f32 {
    match dock_size {
        DockSize::Small => -4.0,
        DockSize::Medium => 0.0,
        DockSize::Large => 6.0,
    }
}

/// Scale one island token set about its approved Medium geometry.
///
/// Heights and the square Start/slot targets follow the dock-size delta; the
/// left plate width absorbs the Start target delta so the search field keeps
/// its measured width, and right plate, clock and icon sizes stay fixed.
#[must_use]
pub(crate) fn scale_islands(base: IslandTokens, theme: Theme, dock_size: DockSize) -> IslandTokens {
    let delta = height_delta(dock_size);
    if delta == 0.0 {
        return base;
    }
    let hit = |value: f32| (value + delta).max(MIN_HIT_TARGET);
    match theme {
        Theme::Material => IslandTokens {
            plate_height: hit(base.plate_height),
            middle_height: hit(base.middle_height),
            slot_height: hit(base.slot_height),
            start_width: hit(base.start_width),
            left_width: base.left_width + delta,
            ..base
        },
        Theme::Ios | Theme::Nthing | Theme::Haze => IslandTokens {
            plate_height: hit(base.plate_height),
            middle_height: hit(base.middle_height),
            slot: hit(base.slot),
            slot_height: hit(base.slot_height),
            start_width: hit(base.start_width),
            left_width: base.left_width + delta,
            ..base
        },
    }
}

/// The scaled island tokens for one bar state.
#[must_use]
pub(crate) fn island_tokens_for(state: &BarState) -> IslandTokens {
    scale_islands(state.tokens().islands(), state.theme, state.dock_size)
}

/// Scale the Nothing capsule and plate tokens by dock size.
#[must_use]
pub(crate) fn scale_nothing_bar(mut bar: BarTokens, dock_size: DockSize) -> BarTokens {
    let delta = height_delta(dock_size);
    if delta == 0.0 {
        return bar;
    }
    bar.height = (bar.height + delta).max(MIN_HIT_TARGET);
    bar.tile_size = (bar.tile_size + delta).max(MIN_HIT_TARGET);
    bar.button_height = (bar.button_height + delta).max(MIN_HIT_TARGET);
    bar.tile_radius = bar.tile_size / 2.0;
    bar.tray_height = bar.height;
    bar
}

/// The scaled Nothing bar tokens for one bar state.
#[must_use]
pub(crate) fn nothing_bar_tokens(state: &BarState) -> BarTokens {
    scale_nothing_bar(state.tokens().bar(), state.dock_size)
}

/// The visible rest height of one theme's bar for a dock size.
///
/// This is the same height `resting_height` uses, exposed for the island
/// reservation so a static dock reserves exactly what it paints.
#[must_use]
pub fn islands_rest_height(theme: Theme, dock_size: DockSize) -> f32 {
    let base = openotch_ui::theme::ThemeTokens::for_theme(theme).islands();
    let scaled = scale_islands(base, theme, dock_size);
    scaled.middle_height.max(scaled.plate_height) + scaled.margin
}

#[cfg(test)]
mod tests {
    use super::{DockSize, islands_rest_height};
    use openotch_ui::theme::Theme;

    #[test]
    fn islands_rest_height_scales_with_dock_size_for_every_theme() {
        for theme in [Theme::Ios, Theme::Material, Theme::Haze, Theme::Nthing] {
            let small = islands_rest_height(theme, DockSize::Small);
            let medium = islands_rest_height(theme, DockSize::Medium);
            let large = islands_rest_height(theme, DockSize::Large);
            assert!(small < medium, "{theme:?}: small {small} < medium {medium}");
            assert!(medium < large, "{theme:?}: medium {medium} < large {large}");
        }
        assert_eq!(islands_rest_height(Theme::Ios, DockSize::Medium), 56.0);
        assert_eq!(islands_rest_height(Theme::Material, DockSize::Medium), 60.0);
        assert_eq!(islands_rest_height(Theme::Haze, DockSize::Medium), 56.0);
    }
}
