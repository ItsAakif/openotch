//! The shell theme identity and the tokens each theme renders with.
//!
//! [`Theme`] is the persisted choice. [`ThemeTokens`] is the value the view
//! reads instead of matching the theme at every call site. The iOS shell keeps
//! its measured glass/token set. Material, Haze and Nothing share today's
//! Material token set until their skins land; only the icon set changes now.

use rune::Color;
use rune::tok::TextStyle;

use crate::tokens;

/// The shell drawn by the open panel and collapsed bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    /// The iOS shell: the eleven-icon rail, glass body and clock/battery bar.
    #[default]
    Ios,
    /// The historical material shell: the seven-tab rail and the plain clock.
    Material,
    /// Reserved for the Haze skin.
    ///
    /// The layout is today's Material shell until the skin lands.
    Haze,
    /// Reserved for the Nothing skin.
    ///
    /// The layout is today's Material shell until the skin lands.
    Nothing,
}

impl Theme {
    /// The lower-case key used by the settings file.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Theme::Ios => "ios",
            Theme::Material => "material",
            Theme::Haze => "haze",
            Theme::Nothing => "nothing",
        }
    }

    /// Whether this shell exposes a user-selectable accent source and wallpaper
    /// tint.
    ///
    /// iOS and Nothing keep a fixed identity until their skins land, so their
    /// accent controls stay disabled rather than pretending to work.
    #[must_use]
    pub const fn uses_accent_controls(self) -> bool {
        matches!(self, Theme::Material | Theme::Haze)
    }
}

/// The glyph family a theme's rail uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconSet {
    /// The iOS line icons in `icons_ios`.
    Ios,
    /// The Material glyphs in `icons`.
    Material,
}

/// The type scale a theme's surface uses.
#[derive(Clone, Copy, Debug)]
pub struct TypeScale {
    /// The collapsed clock or the clock face.
    pub clock: TextStyle,
    /// A panel title or the now-playing line.
    pub title: TextStyle,
    /// A body or status line.
    pub body: TextStyle,
    /// A caption or unit line.
    pub caption: TextStyle,
}

/// The complete token value one theme renders with.
///
/// The view reads this value instead of matching [`Theme`] per element. The
/// three currently-skinned shells (Material, Haze and Nothing) share the
/// Material value; the remaining fields are the seam the later skins fill in.
#[derive(Clone, Copy, Debug)]
pub struct ThemeTokens {
    /// The body surface.
    pub surface: Color,
    /// The raised row or card surface.
    pub raised: Color,
    /// The selected control fill.
    pub selected: Color,
    /// Text and glyphs drawn on [`Self::selected`].
    pub on_selected: Color,
    /// The state accent.
    pub accent: Color,
    /// The control corner radius.
    pub radius: f32,
    /// The rail or row gap.
    pub gap: f32,
    /// The rail target height.
    pub tile_height: f32,
    /// The theme's type scale.
    pub type_scale: TypeScale,
    /// The theme's icon family.
    pub icon_set: IconSet,
}

impl ThemeTokens {
    /// The token value for `theme`.
    #[must_use]
    pub const fn for_theme(theme: Theme) -> Self {
        match theme {
            Theme::Ios => Self::ios(),
            Theme::Material | Theme::Haze | Theme::Nothing => Self::material(),
        }
    }

    /// The measured iOS glass tokens.
    const fn ios() -> Self {
        Self {
            surface: tokens::GLASS_BASE,
            raised: tokens::GLASS_RAISED,
            selected: tokens::RAIL_HOVER,
            on_selected: tokens::TEXT_PRIMARY,
            accent: tokens::ACCENT_CYAN,
            radius: tokens::CONTROL_RADIUS,
            gap: tokens::IOS_TAB_GAP,
            tile_height: tokens::IOS_TAB_BUTTON_HEIGHT,
            type_scale: TypeScale {
                clock: tokens::IOS_CLOCK_TEXT,
                title: tokens::TITLE_TEXT,
                body: tokens::STATUS_TEXT,
                caption: tokens::CAPTION_TEXT,
            },
            icon_set: IconSet::Ios,
        }
    }

    /// Today's Material tokens. Haze and Nothing share them until skinned.
    const fn material() -> Self {
        Self {
            surface: tokens::SURFACE_BASE,
            raised: tokens::SURFACE_RAISED,
            selected: tokens::SURFACE_HOVER,
            on_selected: tokens::TEXT_PRIMARY,
            accent: tokens::ACCENT_CYAN,
            radius: tokens::CONTROL_RADIUS,
            gap: tokens::TAB_GAP,
            tile_height: tokens::TAB_BUTTON_HEIGHT,
            type_scale: TypeScale {
                clock: tokens::CLOCK_TEXT,
                title: tokens::TITLE_TEXT,
                body: tokens::STATUS_TEXT,
                caption: tokens::CAPTION_TEXT,
            },
            icon_set: IconSet::Material,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{IconSet, Theme, ThemeTokens};

    #[test]
    fn material_haze_and_nothing_share_the_material_tokens() {
        let material = ThemeTokens::for_theme(Theme::Material);
        for theme in [Theme::Haze, Theme::Nothing] {
            let tokens = ThemeTokens::for_theme(theme);
            assert_eq!(tokens.icon_set, IconSet::Material, "{theme:?}");
            assert_eq!(tokens.gap, material.gap, "{theme:?}");
            assert_eq!(tokens.tile_height, material.tile_height, "{theme:?}");
            assert_eq!(tokens.surface, material.surface, "{theme:?}");
        }
    }

    #[test]
    fn ios_keeps_glass_and_the_ios_icon_set() {
        let tokens = ThemeTokens::for_theme(Theme::Ios);
        assert_eq!(tokens.icon_set, IconSet::Ios);
        assert_eq!(tokens.surface, crate::tokens::GLASS_BASE);
        assert_eq!(tokens.tile_height, crate::tokens::IOS_TAB_BUTTON_HEIGHT);
    }

    #[test]
    fn theme_keys_round_trip_the_four_shells() {
        assert_eq!(Theme::default(), Theme::Ios);
        assert_eq!(Theme::Ios.key(), "ios");
        assert_eq!(Theme::Material.key(), "material");
        assert_eq!(Theme::Haze.key(), "haze");
        assert_eq!(Theme::Nothing.key(), "nothing");
        assert!(Theme::Material.uses_accent_controls());
        assert!(Theme::Haze.uses_accent_controls());
        assert!(!Theme::Ios.uses_accent_controls());
        assert!(!Theme::Nothing.uses_accent_controls());
    }
}
