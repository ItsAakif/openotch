//! The shell theme identity and the tokens each theme renders with.
//!
//! [`Theme`] is the persisted choice. [`ThemeTokens`] is the value the view
//! reads instead of matching the theme at every call site. The iOS shell keeps
//! its measured glass/token set, Haze has its own flat bento tokens, Material
//! keeps its tonal surfaces, and Nothing has its own monochrome hairline set.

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
    /// The Fenn-inspired Haze skin: flat page, boxy bento tiles and a tab footer.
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

    /// Whether this shell exposes a user-selectable accent source.
    ///
    /// iOS keeps a fixed glass identity, so its accent controls stay disabled.
    /// Nothing lets the accent picker drive its single live red; it ignores the
    /// dynamic surface tint.
    #[must_use]
    pub const fn uses_accent_controls(self) -> bool {
        matches!(self, Theme::Material | Theme::Haze | Theme::Nothing)
    }

    /// Whether this shell can lift its body with the dynamic secondary tint.
    ///
    /// Material and Haze own a tonal body. iOS keeps measured glass and Nothing
    /// keeps its monochrome page, so both ignore the persisted dynamic flag.
    #[must_use]
    pub const fn uses_dynamic_color(self) -> bool {
        matches!(self, Theme::Material | Theme::Haze)
    }
}

/// The glyph family a theme's rail uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconSet {
    /// The iOS line icons in `icons_ios`.
    Ios,
    /// The Material glyphs in `icons_material`.
    Material,
    /// The boxy Haze glyphs in `icons_haze`.
    Haze,
    /// The monochrome Nothing glyphs in `icons_nothing`.
    Nothing,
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
/// The view reads this value instead of matching [`Theme`] per element. iOS
/// keeps its measured glass, Haze has its flat bento value, Material keeps its
/// tonal surfaces, and Nothing has its monochrome hairline value.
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
            Theme::Haze => Self::haze_default(),
            Theme::Nothing => Self::nothing_default(),
            Theme::Material => Self::material_default(),
        }
    }

    /// The token value for `theme` with the live secondary and dynamic tint.
    ///
    /// The iOS shell ignores both arguments so its glass tokens never move. The
    /// Material and Haze shells blend the secondary into their body and cards
    /// only when the dynamic tint is on. Nothing takes the live secondary but
    /// always ignores the dynamic tint, keeping its body monochrome.
    #[must_use]
    pub fn for_accent(theme: Theme, accent: Color, dynamic_color: bool) -> Self {
        match theme {
            Theme::Ios => Self::ios(),
            Theme::Haze => Self::haze_tinted(accent, dynamic_color),
            Theme::Nothing => Self::nothing_accent(accent),
            Theme::Material => Self::material_tinted(accent, dynamic_color),
        }
    }

    /// The dark grey behind an unfilled slider or capsule track.
    ///
    /// The empty part of a slider is a mix of the page and the raised surface,
    /// never a pale tint of the accent, so the bright fill stays the only accent
    /// half. The value and glyph sit in page-coloured chips over either half.
    #[must_use]
    pub fn slider_track(&self) -> Color {
        tokens::mix(self.surface, self.raised, tokens::SLIDER_TRACK_RAISED_MIX)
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

    /// The Haze bento value: a lifted page, raised tiles, a saturated teal
    /// selection and a 12 pt grid. The accent is the bright reference cyan
    /// until a live accent supplies a hue.
    const fn haze_default() -> Self {
        Self {
            surface: tokens::HAZE_PAGE,
            body_top: tokens::HAZE_BODY_TOP,
            body_bottom: tokens::HAZE_BODY_BOTTOM,
            body_fill: tokens::HAZE_PAGE,
            raised: tokens::HAZE_RAISED,
            hover: tokens::HAZE_HOVER,
            selected: tokens::HAZE_TEAL,
            on_selected: tokens::TEXT_PRIMARY,
            accent: tokens::HAZE_ACCENT,
            outline: tokens::TEXT_PRIMARY,
            outline_secondary: tokens::TEXT_SECONDARY,
            outline_faint: tokens::TEXT_FAINT,
            track: tokens::HAZE_TRACK,
            radius: tokens::HAZE_TILE_RADIUS,
            gap: tokens::HAZE_GAP,
            tile_height: tokens::HAZE_TILE_HEIGHT,
            rail_width: tokens::HAZE_NAV_WIDTH,
            rail_height: tokens::HAZE_NAV_HEIGHT,
            rail_gap: tokens::HAZE_NAV_GAP,
            icon_size: tokens::HAZE_NAV_GLYPH,
            panel_padding: tokens::HAZE_PANEL_PADDING,
            panel_padding_top: tokens::HAZE_PANEL_PADDING_TOP,
            panel_gap: tokens::HAZE_GAP,
            tile_radius: tokens::HAZE_TILE_RADIUS,
            chip_radius: tokens::CONTROL_RADIUS,
            card_radius: tokens::HAZE_TILE_RADIUS,
            type_scale: TypeScale {
                clock: tokens::HAZE_CLOCK_TEXT,
                title: tokens::HAZE_TITLE_TEXT,
                body: tokens::HAZE_CAPTION_TEXT,
                caption: tokens::HAZE_CAPTION_TEXT,
            },
            icon_set: IconSet::Haze,
        }
    }

    /// The Haze value with the live secondary and optional dynamic tint.
    ///
    /// The accent is always lifted to the bright Haze floor, so a muted Windows
    /// accent only rotates the hue of the reference cyan. The page and raised
    /// tiles take a small accent mix only when the dynamic tint is on; the
    /// selected control keeps the teal wash. The accent always drives live
    /// rings, progress, the active tab and the power selection.
    fn haze_tinted(accent: Color, dynamic_color: bool) -> Self {
        let base = Self::haze_default();
        let accent = tokens::bright_accent(accent, tokens::HAZE_ACCENT);
        if !dynamic_color {
            return Self { accent, ..base };
        }
        let surface = tokens::mix(tokens::HAZE_PAGE, accent, 0.05);
        Self {
            surface,
            body_top: tokens::mix(tokens::HAZE_BODY_TOP, accent, 0.05),
            body_bottom: surface,
            body_fill: surface,
            raised: tokens::mix(tokens::HAZE_RAISED, accent, 0.08),
            hover: tokens::mix(tokens::HAZE_HOVER, accent, 0.10),
            selected: tokens::mix(tokens::HAZE_TEAL, accent, 0.10),
            accent,
            track: tokens::mix(tokens::HAZE_TRACK, accent, 0.18),
            ..base
        }
    }

    /// The Nothing monochrome value: a flat near-black body, transparent
    /// controls, 1 px hairlines, 16 pt squircles and the single red live accent.
    const fn nothing_default() -> Self {
        Self {
            surface: tokens::NOTHING_BODY,
            body_top: tokens::NOTHING_BODY,
            body_bottom: tokens::NOTHING_BODY,
            body_fill: tokens::NOTHING_BODY,
            raised: tokens::NOTHING_RAISED,
            hover: tokens::NOTHING_HOVER,
            selected: tokens::TRANSPARENT,
            on_selected: tokens::NOTHING_TEXT,
            accent: tokens::NOTHING_ACCENT,
            outline: tokens::NOTHING_TEXT,
            outline_secondary: tokens::NOTHING_TEXT_SECONDARY,
            outline_faint: tokens::NOTHING_TEXT_FAINT,
            track: tokens::NOTHING_TRACK,
            radius: tokens::NOTHING_RADIUS,
            gap: tokens::NOTHING_GAP,
            tile_height: tokens::NOTHING_TILE_HEIGHT,
            rail_width: tokens::NOTHING_RAIL_WIDTH,
            rail_height: tokens::NOTHING_RAIL_HEIGHT,
            rail_gap: tokens::NOTHING_GAP,
            icon_size: tokens::NOTHING_RAIL_GLYPH,
            panel_padding: tokens::NOTHING_PANEL_PADDING,
            panel_padding_top: tokens::NOTHING_PANEL_PADDING_TOP,
            panel_gap: tokens::NOTHING_PANEL_GAP,
            tile_radius: tokens::NOTHING_RADIUS,
            chip_radius: tokens::NOTHING_RADIUS,
            card_radius: tokens::NOTHING_RADIUS,
            type_scale: TypeScale {
                clock: tokens::NOTHING_CLOCK_TEXT,
                title: tokens::NOTHING_TITLE_TEXT,
                body: tokens::NOTHING_BODY_TEXT,
                caption: tokens::NOTHING_CAPTION_TEXT,
            },
            icon_set: IconSet::Nothing,
        }
    }

    /// The Nothing value with the live accent and no wallpaper tint.
    ///
    /// The accent drives the selected rail dots, live states and progress
    /// fills. Every surface stays on the monochrome body regardless of the
    /// persisted wallpaper-tint flag.
    fn nothing_accent(accent: Color) -> Self {
        Self {
            accent,
            ..Self::nothing_default()
        }
    }
    /// The neutral Material value used by const callers and tests.
    ///
    /// The measured reference palette: a `#05090B` page, dark raised pills,
    /// vivid pastel teal fills and an accent selected pill with ink content.
    const fn material_default() -> Self {
        Self {
            surface: tokens::MATERIAL_PAGE,
            body_top: tokens::MATERIAL_BODY_TOP,
            body_bottom: tokens::MATERIAL_BODY_BOTTOM,
            body_fill: tokens::MATERIAL_PAGE,
            raised: tokens::MATERIAL_CONTAINER,
            hover: tokens::MATERIAL_CONTAINER_HOVER,
            selected: tokens::MATERIAL_LIGHT_CONTAINER,
            on_selected: tokens::MATERIAL_ON_CONTAINER,
            accent: tokens::MATERIAL_SECONDARY,
            outline: tokens::MATERIAL_TEXT,
            outline_secondary: tokens::MATERIAL_TEXT_SECONDARY,
            outline_faint: tokens::MATERIAL_TEXT_FAINT,
            track: tokens::MATERIAL_TRACK,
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

    /// The Material value with the live secondary and dynamic tint applied.
    ///
    /// The accent is lifted to the bright Material floor first, so a muted
    /// Windows accent only rotates the hue of the reference teal. Dynamic
    /// colour lifts the near-black page and its containers with a blend of the
    /// secondary. With the toggle off every surface stays on the measured page,
    /// while the selected container and the quick-settings fills stay on the
    /// vivid accent with ink content.
    fn material_tinted(accent: Color, dynamic_color: bool) -> Self {
        let accent = tokens::bright_accent(accent, tokens::MATERIAL_SECONDARY);
        let base = Self::material_default();
        let surface = if dynamic_color {
            tokens::mix(tokens::MATERIAL_PAGE, accent, tokens::MATERIAL_SURFACE_TINT)
        } else {
            tokens::MATERIAL_PAGE
        };
        let body_top = if dynamic_color {
            tokens::mix(
                tokens::MATERIAL_BODY_TOP,
                accent,
                tokens::MATERIAL_SURFACE_TINT,
            )
        } else {
            tokens::MATERIAL_BODY_TOP
        };
        Self {
            surface,
            body_top,
            body_bottom: surface,
            body_fill: surface,
            raised: if dynamic_color {
                tokens::mix(base.raised, accent, tokens::MATERIAL_RAISED_TINT)
            } else {
                base.raised
            },
            hover: if dynamic_color {
                tokens::mix(base.hover, accent, tokens::MATERIAL_HOVER_TINT)
            } else {
                base.hover
            },
            selected: accent,
            accent,
            track: tokens::mix(tokens::MATERIAL_TRACK, accent, tokens::MATERIAL_TRACK_TINT),
            ..base
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{IconSet, Theme, ThemeTokens};

    #[test]
    fn nothing_has_its_own_monochrome_hairline_tokens() {
        let nothing = ThemeTokens::for_theme(Theme::Nothing);
        let material = ThemeTokens::for_theme(Theme::Material);
        assert_eq!(nothing.icon_set, IconSet::Nothing);
        assert_eq!(nothing.surface, crate::tokens::NOTHING_BODY);
        assert_eq!(nothing.body_top, crate::tokens::NOTHING_BODY);
        assert_eq!(nothing.body_bottom, crate::tokens::NOTHING_BODY);
        assert_eq!(nothing.accent, crate::tokens::NOTHING_ACCENT);
        assert_eq!(nothing.selected, crate::tokens::TRANSPARENT);
        assert_eq!(nothing.gap, crate::tokens::NOTHING_GAP);
        assert_eq!(nothing.tile_height, crate::tokens::NOTHING_TILE_HEIGHT);
        assert_eq!(nothing.tile_radius, crate::tokens::NOTHING_RADIUS);
        assert_ne!(nothing.tile_radius, material.tile_radius);
        assert_ne!(nothing.selected, material.selected);
    }

    #[test]
    fn nothing_takes_the_live_accent_and_ignores_wallpaper_tint() {
        let accent = crate::srgb8(0x5B, 0xD7, 0xE8);
        let plain = ThemeTokens::for_accent(Theme::Nothing, accent, false);
        let tinted = ThemeTokens::for_accent(Theme::Nothing, accent, true);
        assert_eq!(plain.accent, accent);
        assert_eq!(tinted.accent, accent);
        assert_eq!(plain.surface, crate::tokens::NOTHING_BODY);
        assert_eq!(
            tinted.surface, plain.surface,
            "Nothing never takes a wallpaper tint"
        );
        assert_eq!(tinted.body_top, plain.body_top);
        assert_eq!(tinted.raised, plain.raised);
    }
    #[test]
    fn haze_has_its_own_bento_tokens() {
        let haze = ThemeTokens::for_theme(Theme::Haze);
        let material = ThemeTokens::for_theme(Theme::Material);
        assert_eq!(haze.icon_set, IconSet::Haze);
        assert_eq!(haze.surface, crate::tokens::HAZE_PAGE);
        assert_eq!(haze.body_top, crate::tokens::HAZE_BODY_TOP);
        assert_eq!(haze.body_bottom, crate::tokens::HAZE_BODY_BOTTOM);
        assert_ne!(haze.body_top, haze.body_bottom);
        assert_eq!(haze.raised, crate::tokens::HAZE_RAISED);
        assert_eq!(haze.selected, crate::tokens::HAZE_TEAL);
        assert_eq!(haze.accent, crate::tokens::HAZE_ACCENT);
        assert_eq!(haze.gap, crate::tokens::HAZE_GAP);
        assert_eq!(haze.tile_height, crate::tokens::HAZE_TILE_HEIGHT);
        assert_eq!(haze.tile_radius, crate::tokens::HAZE_TILE_RADIUS);
        assert_ne!(haze.surface, material.surface);
        assert_ne!(haze.selected, material.selected);
    }

    #[test]
    fn haze_accent_keeps_the_bright_floor_and_rotates_the_hue() {
        let accent = crate::srgb8(0xF2, 0xB4, 0x4C);
        let plain = ThemeTokens::for_accent(Theme::Haze, accent, false);
        assert_eq!(plain.surface, crate::tokens::HAZE_PAGE);
        assert_eq!(plain.selected, crate::tokens::HAZE_TEAL);
        assert_ne!(
            plain.accent, accent,
            "the accent takes the bright Haze floor"
        );
        assert!(
            plain.accent.r > plain.accent.g && plain.accent.g > plain.accent.b,
            "the custom amber hue survives the floor, got {:?}",
            plain.accent
        );

        let tinted = ThemeTokens::for_accent(Theme::Haze, accent, true);
        assert_ne!(tinted.surface, plain.surface);
        assert_ne!(tinted.selected, plain.selected);
        assert_ne!(
            tinted.body_top, tinted.body_bottom,
            "the tinted Haze body keeps its gradient"
        );
        assert_eq!(tinted.accent, plain.accent);
    }

    #[test]
    fn muted_accents_fall_back_to_the_bright_theme_default() {
        let muted = crate::srgb8(0x7A, 0x7A, 0x7A);
        let material = ThemeTokens::for_accent(Theme::Material, muted, false);
        assert_eq!(material.accent, crate::tokens::MATERIAL_SECONDARY);
        assert_eq!(material.selected, crate::tokens::MATERIAL_SECONDARY);

        let haze = ThemeTokens::for_accent(Theme::Haze, muted, false);
        assert_eq!(haze.accent, crate::tokens::HAZE_ACCENT);
    }

    #[test]
    fn material_accent_blends_the_body_only_when_dynamic_is_on() {
        let accent = crate::srgb8(0x5B, 0xD7, 0xE8);
        let plain = ThemeTokens::for_accent(Theme::Material, accent, false);
        assert_eq!(plain.surface, crate::tokens::MATERIAL_PAGE);
        assert_eq!(plain.raised, crate::tokens::MATERIAL_CONTAINER);

        let tinted = ThemeTokens::for_accent(Theme::Material, accent, true);
        assert_ne!(tinted.surface, plain.surface);
        assert_ne!(tinted.raised, plain.raised);
        assert_ne!(
            tinted.body_top, tinted.body_bottom,
            "the tinted Material body keeps its gradient"
        );
        assert_eq!(
            tinted.selected, plain.selected,
            "the selected container is always the accent, even without wallpaper tint"
        );
        assert_eq!(tinted.selected, tinted.accent);
        assert_eq!(tinted.accent, plain.accent);
        assert!(
            tinted.selected.r > tinted.surface.r,
            "the selected container stays brighter than the body"
        );

        let ios = ThemeTokens::for_accent(Theme::Ios, accent, true);
        assert_eq!(ios.surface, crate::tokens::GLASS_BASE);
        assert_eq!(ios.selected, crate::tokens::RAIL_HOVER);
    }

    #[test]
    fn material_uses_the_measured_teal_palette() {
        let material = ThemeTokens::for_theme(Theme::Material);
        assert_eq!(material.surface, crate::tokens::MATERIAL_PAGE);
        assert_eq!(material.body_top, crate::tokens::MATERIAL_BODY_TOP);
        assert_eq!(material.body_bottom, crate::tokens::MATERIAL_BODY_BOTTOM);
        assert_ne!(material.body_top, material.body_bottom);
        assert_eq!(material.raised, crate::tokens::MATERIAL_CONTAINER);
        assert_eq!(material.hover, crate::tokens::MATERIAL_CONTAINER_HOVER);
        assert_eq!(material.selected, crate::tokens::MATERIAL_LIGHT_CONTAINER);
        assert_eq!(material.selected, material.accent);
        assert_eq!(material.on_selected, crate::tokens::MATERIAL_ON_CONTAINER);
        assert_eq!(material.accent, crate::tokens::MATERIAL_SECONDARY);
        assert_eq!(material.outline, crate::tokens::MATERIAL_TEXT);
        assert_eq!(material.track, crate::tokens::MATERIAL_TRACK);

        let dynamic =
            ThemeTokens::for_accent(Theme::Material, crate::tokens::MATERIAL_SECONDARY, true);
        assert_ne!(dynamic.surface, material.surface);
        assert_ne!(dynamic.raised, material.raised);
    }

    #[test]
    fn material_and_haze_get_a_lit_body_while_ios_and_nothing_stay_flat() {
        for theme in [Theme::Material, Theme::Haze] {
            let tokens = ThemeTokens::for_theme(theme);
            assert_ne!(
                tokens.body_top, tokens.body_bottom,
                "{theme:?} must use a real vertical body gradient"
            );
            assert_eq!(
                tokens.body_bottom, tokens.surface,
                "{theme:?} lands its gradient on the body page"
            );
        }
        let ios = ThemeTokens::for_theme(Theme::Ios);
        assert_eq!(ios.body_top, crate::tokens::BODY_TOP_BLACK);
        assert_eq!(ios.body_bottom, crate::tokens::BODY_BOTTOM_BLACK);

        let nothing = ThemeTokens::for_theme(Theme::Nothing);
        assert_eq!(nothing.body_top, crate::tokens::NOTHING_BODY);
        assert_eq!(nothing.body_bottom, crate::tokens::NOTHING_BODY);
    }

    #[test]
    fn the_empty_slider_track_is_a_dark_page_raised_mix() {
        for theme in [Theme::Material, Theme::Haze] {
            let tokens = ThemeTokens::for_theme(theme);
            let track = tokens.slider_track();
            assert_eq!(
                track,
                crate::tokens::mix(
                    tokens.surface,
                    tokens.raised,
                    crate::tokens::SLIDER_TRACK_RAISED_MIX
                ),
                "{theme:?} track is the page-and-raised grey"
            );
            assert_ne!(track, tokens.accent, "{theme:?} track is not accent");
            assert!(
                track.r < tokens.accent.r,
                "{theme:?} empty track must be darker than the bright fill"
            );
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
        assert!(Theme::Nothing.uses_accent_controls());
        assert!(Theme::Material.uses_dynamic_color());
        assert!(Theme::Haze.uses_dynamic_color());
        assert!(!Theme::Ios.uses_dynamic_color());
        assert!(!Theme::Nothing.uses_dynamic_color());
    }
}
