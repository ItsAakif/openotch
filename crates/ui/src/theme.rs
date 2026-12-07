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
    /// The top of the body gradient.
    pub body_top: Color,
    /// The bottom of the body gradient.
    pub body_bottom: Color,
    /// The opaque body fill under the gradient.
    pub body_fill: Color,
    /// The raised row or card surface.
    pub raised: Color,
    /// The hovered row or card surface.
    pub hover: Color,
    /// The selected control fill (tonal inversion in Material).
    pub selected: Color,
    /// Text and glyphs drawn on [`Self::selected`].
    pub on_selected: Color,
    /// The state accent.
    pub accent: Color,
    /// Primary text and outline glyphs.
    pub outline: Color,
    /// Secondary text and idle glyphs.
    pub outline_secondary: Color,
    /// Faint text for disabled labels and units.
    pub outline_faint: Color,
    /// The progress and slider track.
    pub track: Color,
    /// The control corner radius.
    pub radius: f32,
    /// The rail or row gap.
    pub gap: f32,
    /// The rail target height.
    pub tile_height: f32,
    /// The rail target width.
    pub rail_width: f32,
    /// The rail target height as a named field for the rail.
    pub rail_height: f32,
    /// The rail gap.
    pub rail_gap: f32,
    /// The glyph size inside a rail target.
    pub icon_size: f32,
    /// Outer gutter of the open panel.
    pub panel_padding: f32,
    /// Top gutter of the open panel.
    pub panel_padding_top: f32,
    /// Gap between the rail, content and footer.
    pub panel_gap: f32,
    /// The tile corner radius.
    pub tile_radius: f32,
    /// The chip corner radius.
    pub chip_radius: f32,
    /// The card corner radius.
    pub card_radius: f32,
    /// The theme's type scale.
    pub type_scale: TypeScale,
    /// The theme's icon family.
    pub icon_set: IconSet,
}

impl ThemeTokens {
    /// The token value for `theme` at the deterministic default accent.
    #[must_use]
    pub const fn for_theme(theme: Theme) -> Self {
        match theme {
            Theme::Ios => Self::ios(),
            Theme::Material | Theme::Haze | Theme::Nothing => Self::material_default(),
        }
    }

    /// The token value for `theme` with the live accent and wallpaper tint.
    ///
    /// The iOS shell ignores both arguments so its glass tokens never move. The
    /// Material-family shells blend the accent into their body and cards only
    /// when the wallpaper tint is on.
    #[must_use]
    pub fn for_accent(theme: Theme, accent: Color, wallpaper_tint: bool) -> Self {
        match theme {
            Theme::Ios => Self::ios(),
            Theme::Material | Theme::Haze | Theme::Nothing => {
                Self::material_tinted(accent, wallpaper_tint)
            }
        }
    }

    /// The measured iOS glass tokens.
    const fn ios() -> Self {
        Self {
            surface: tokens::GLASS_BASE,
            body_top: tokens::BODY_TOP_BLACK,
            body_bottom: tokens::BODY_BOTTOM_BLACK,
            body_fill: tokens::GLASS_BASE,
            raised: tokens::GLASS_RAISED,
            hover: tokens::GLASS_HOVER,
            selected: tokens::RAIL_HOVER,
            on_selected: tokens::TEXT_PRIMARY,
            accent: tokens::ACCENT_CYAN,
            outline: tokens::TEXT_PRIMARY,
            outline_secondary: tokens::TEXT_SECONDARY,
            outline_faint: tokens::TEXT_FAINT,
            track: tokens::TRACK,
            radius: tokens::CONTROL_RADIUS,
            gap: tokens::IOS_TAB_GAP,
            tile_height: tokens::IOS_TAB_BUTTON_HEIGHT,
            rail_width: tokens::IOS_TAB_BUTTON_WIDTH,
            rail_height: tokens::IOS_TAB_BUTTON_HEIGHT,
            rail_gap: tokens::IOS_TAB_GAP,
            icon_size: tokens::IOS_ICON_SIZE,
            panel_padding: tokens::PANEL_PADDING,
            panel_padding_top: tokens::PANEL_PADDING_TOP,
            panel_gap: tokens::PANEL_GAP,
            tile_radius: tokens::TILE_RADIUS,
            chip_radius: tokens::CHIP_LABEL_RADIUS,
            card_radius: tokens::CARD_RADIUS,
            type_scale: TypeScale {
                clock: tokens::IOS_CLOCK_TEXT,
                title: tokens::TITLE_TEXT,
                body: tokens::STATUS_TEXT,
                caption: tokens::CAPTION_TEXT,
            },
            icon_set: IconSet::Ios,
        }
    }

    /// The neutral Material value used by const callers and tests.
    const fn material_default() -> Self {
        Self {
            surface: tokens::MATERIAL_SURFACE,
            body_top: tokens::BODY_TOP_BLACK,
            body_bottom: tokens::BODY_BOTTOM_BLACK,
            body_fill: tokens::MATERIAL_SURFACE,
            raised: tokens::SURFACE_RAISED,
            hover: tokens::SURFACE_HOVER,
            selected: tokens::MATERIAL_LIGHT_CONTAINER,
            on_selected: tokens::PILL_INK,
            accent: tokens::ACCENT_CYAN,
            outline: tokens::TEXT_PRIMARY,
            outline_secondary: tokens::TEXT_SECONDARY,
            outline_faint: tokens::TEXT_FAINT,
            track: tokens::TRACK,
            radius: tokens::CONTROL_RADIUS,
            gap: tokens::MATERIAL_RAIL_GAP,
            tile_height: tokens::MATERIAL_TILE_HEIGHT,
            rail_width: tokens::MATERIAL_RAIL_WIDTH,
            rail_height: tokens::MATERIAL_RAIL_HEIGHT,
            rail_gap: tokens::MATERIAL_RAIL_GAP,
            icon_size: tokens::MATERIAL_ICON_SIZE,
            panel_padding: tokens::MATERIAL_PANEL_PADDING,
            panel_padding_top: tokens::MATERIAL_PANEL_PADDING_TOP,
            panel_gap: tokens::MATERIAL_PANEL_GAP,
            tile_radius: tokens::MATERIAL_TILE_RADIUS,
            chip_radius: tokens::MATERIAL_CHIP_RADIUS,
            card_radius: tokens::MATERIAL_CARD_RADIUS,
            type_scale: TypeScale {
                clock: tokens::CLOCK_TEXT,
                title: tokens::TITLE_TEXT,
                body: tokens::STATUS_TEXT,
                caption: tokens::CAPTION_TEXT,
            },
            icon_set: IconSet::Material,
        }
    }

    /// The Material value with the live accent and wallpaper tint applied.
    fn material_tinted(accent: Color, wallpaper_tint: bool) -> Self {
        let base = Self::material_default();
        let surface = if wallpaper_tint {
            tokens::mix(
                tokens::MATERIAL_SURFACE,
                accent,
                tokens::MATERIAL_SURFACE_TINT,
            )
        } else {
            tokens::MATERIAL_SURFACE
        };
        Self {
            surface,
            body_top: if wallpaper_tint {
                tokens::mix(
                    tokens::BODY_TOP_BLACK,
                    accent,
                    tokens::MATERIAL_SURFACE_TINT,
                )
            } else {
                tokens::BODY_TOP_BLACK
            },
            body_bottom: surface,
            body_fill: surface,
            raised: if wallpaper_tint {
                tokens::mix(base.raised, accent, tokens::MATERIAL_RAISED_TINT)
            } else {
                base.raised
            },
            hover: if wallpaper_tint {
                tokens::mix(base.hover, accent, tokens::MATERIAL_HOVER_TINT)
            } else {
                base.hover
            },
            selected: tokens::mix(
                tokens::MATERIAL_LIGHT_CONTAINER,
                accent,
                tokens::MATERIAL_SELECTED_TINT,
            ),
            accent,
            track: tokens::mix(tokens::TRACK, accent, tokens::MATERIAL_TRACK_TINT),
            ..base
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
    fn material_accent_blends_the_body_only_when_tint_is_on() {
        let accent = crate::srgb8(0x5B, 0xD7, 0xE8);
        let plain = ThemeTokens::for_accent(Theme::Material, accent, false);
        assert_eq!(plain.surface, crate::tokens::MATERIAL_SURFACE);
        assert_eq!(plain.raised, crate::tokens::SURFACE_RAISED);

        let tinted = ThemeTokens::for_accent(Theme::Material, accent, true);
        assert_ne!(tinted.surface, plain.surface);
        assert_ne!(tinted.raised, plain.raised);
        assert_eq!(
            tinted.selected, plain.selected,
            "the selected container is always accent-tinted, even without wallpaper tint"
        );
        assert_ne!(tinted.selected, crate::tokens::MATERIAL_LIGHT_CONTAINER);
        assert_eq!(tinted.accent, accent);
        assert!(
            tinted.selected.r > tinted.surface.r,
            "the selected container stays lighter than the body"
        );

        let ios = ThemeTokens::for_accent(Theme::Ios, accent, true);
        assert_eq!(ios.surface, crate::tokens::GLASS_BASE);
        assert_eq!(ios.selected, crate::tokens::RAIL_HOVER);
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
