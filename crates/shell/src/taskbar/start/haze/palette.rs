//! Haze Start palette, type scale and geometry tokens.
//!
//! Values follow PixelPerch's MIT-licensed Start (`src/taskbar/launcher/layout.rs`,
//! `draw.rs`, `docs/pictures/start.png`), adapted to the 560 pt Haze panel.
//! Colours carry their straight sRGB source in comments, converted to linear
//! sRGB for Rune like `openotch_ui::tokens`.

use openotch_ui::rune::Color;
use openotch_ui::rune::tok::TextStyle;

/// Pinned columns per row (PixelPerch `layout::COLS`).
pub(crate) const GRID_COLUMNS: usize = 5;
/// Home panel height: 560 x 460 keeps the PixelPerch 780 x 610 proportion.
pub(super) const HOME_HEIGHT: f32 = 460.0;
/// Top row height: the hero and now-playing cards (PixelPerch `HERO_H`).
pub(super) const TOP_ROW_H: f32 = 104.0;
/// Narrow right column: now-playing width.
pub(super) const NOW_W: f32 = 164.0;
/// Narrow right column: recent card width.
pub(super) const RECENT_W: f32 = 180.0;
/// Gap between cards and footer controls (PixelPerch `GAP`).
pub(super) const GAP: f32 = 8.0;
/// Card corner radius (PixelPerch `CARD_RADIUS`).
pub(super) const CARD_RADIUS: f32 = 18.0;
/// Inner glass corner radius inside the Haze sheet padding.
pub(super) const GLASS_RADIUS: f32 = 12.0;
/// Card inner padding (PixelPerch `PAD`).
pub(super) const CARD_PAD: f32 = 10.0;
/// All apps heading row height.
pub(super) const ALL_HEADING_H: f32 = 28.0;
/// Footer search pill height.
pub(super) const SEARCH_PILL_H: f32 = 36.0;
/// Tile height: chip, gap and label (PixelPerch `TILE_H` scaled to 560).
pub(super) const TILE_H: f32 = 62.0;
/// Gap between tiles.
pub(super) const TILE_GAP: f32 = 4.0;
/// Rounded-square app chip side (PixelPerch `PLATE`).
pub(super) const CHIP: f32 = 40.0;
/// App chip corner radius (PixelPerch `0.31 * plate`).
pub(super) const CHIP_RADIUS: f32 = 13.0;
/// App artwork inside its chip (PixelPerch `PLATE_ICON`).
pub(super) const TILE_ICON: f32 = 26.0;
/// Recent card row pitch (PixelPerch `ROW` scaled to 560).
pub(super) const RECENT_ROW_H: f32 = 34.0;
/// Recent card gap between rows.
pub(super) const RECENT_LIST_GAP: f32 = 2.0;
/// Recent row icon chip side.
pub(super) const RECENT_CHIP: f32 = 26.0;
/// Recent row icon chip radius.
pub(super) const RECENT_CHIP_RADIUS: f32 = 8.0;
/// Recent shortcut strip height (PixelPerch `FOLDER_H` scaled).
pub(super) const SHORTCUT_H: f32 = 32.0;
/// One circular shortcut button diameter.
pub(super) const SHORTCUT: f32 = 28.0;
/// Keyboard focus ring width.
pub(super) const FOCUS_RING: f32 = 2.0;

// ---------------------------------------------------------------------------
// Haze Start palette (PixelPerch reference sampled from docs/pictures/start.png)
// ---------------------------------------------------------------------------

/// Root purple glass top: `#3A3157`.
pub(super) const GLASS_TOP: Color = Color {
    r: 0.0423,
    g: 0.0307,
    b: 0.0953,
    a: 1.0,
};
/// Root purple glass middle: `#3E3050`.
pub(super) const GLASS_MID: Color = Color {
    r: 0.0482,
    g: 0.0296,
    b: 0.0802,
    a: 1.0,
};
/// Root purple glass bottom: `#241D33`.
pub(super) const GLASS_BOTTOM: Color = Color {
    r: 0.0176,
    g: 0.0123,
    b: 0.0331,
    a: 1.0,
};
/// Hero sky top: `#21465F`.
pub(super) const HERO_TOP: Color = Color {
    r: 0.0152,
    g: 0.0612,
    b: 0.1144,
    a: 1.0,
};
/// Hero sky middle: `#3C7283`.
pub(super) const HERO_MID: Color = Color {
    r: 0.0452,
    g: 0.1683,
    b: 0.2270,
    a: 1.0,
};
/// Hero sky bottom: `#173540`.
pub(super) const HERO_BOTTOM: Color = Color {
    r: 0.0086,
    g: 0.0356,
    b: 0.0513,
    a: 1.0,
};
/// Far hill top: `#3E7A83`.
pub(super) const HILL_FAR_TOP: Color = Color {
    r: 0.0482,
    g: 0.1946,
    b: 0.2270,
    a: 1.0,
};
/// Far hill bottom: `#214C55`.
pub(super) const HILL_FAR_BOTTOM: Color = Color {
    r: 0.0152,
    g: 0.0723,
    b: 0.0908,
    a: 1.0,
};
/// Middle hill top: `#245058`.
pub(super) const HILL_MID_TOP: Color = Color {
    r: 0.0176,
    g: 0.0802,
    b: 0.0976,
    a: 1.0,
};
/// Middle hill bottom: `#12303A`.
pub(super) const HILL_MID_BOTTOM: Color = Color {
    r: 0.0060,
    g: 0.0296,
    b: 0.0423,
    a: 1.0,
};
/// Near hill top: `#0F242B`.
pub(super) const HILL_NEAR_TOP: Color = Color {
    r: 0.0048,
    g: 0.0176,
    b: 0.0242,
    a: 1.0,
};
/// Near hill bottom: `#081319`.
pub(super) const HILL_NEAR_BOTTOM: Color = Color {
    r: 0.0024,
    g: 0.0065,
    b: 0.0097,
    a: 1.0,
};
/// Hero text: `#F7F4FB`.
pub(super) const HERO_TEXT: Color = Color {
    r: 0.9301,
    g: 0.9047,
    b: 0.9647,
    a: 1.0,
};
/// Now-playing glass top: `#3D3964`.
pub(super) const NOW_TOP: Color = Color {
    r: 0.0467,
    g: 0.0409,
    b: 0.1274,
    a: 1.0,
};
/// Now-playing glass bottom: `#221D3A`.
pub(super) const NOW_BOTTOM: Color = Color {
    r: 0.0160,
    g: 0.0123,
    b: 0.0423,
    a: 1.0,
};
/// Now-playing deep bottom: `#141022`.
pub(super) const NOW_DEEP: Color = Color {
    r: 0.0060,
    g: 0.0052,
    b: 0.0159,
    a: 1.0,
};
/// Now-playing play button: `#F0A26A` (PixelPerch album accent).
pub(super) const NOW_PLAY: Color = Color {
    r: 0.8714,
    g: 0.3613,
    b: 0.1441,
    a: 1.0,
};
/// Play glyph ink: `#2B1A10`.
pub(super) const NOW_PLAY_INK: Color = Color {
    r: 0.0242,
    g: 0.0103,
    b: 0.0052,
    a: 1.0,
};
/// Moon disc top: `#E9E4F4`.
pub(super) const MOON_TOP: Color = Color {
    r: 0.8148,
    g: 0.7758,
    b: 0.9047,
    a: 1.0,
};
/// Moon disc bottom: `#A9A2C4`.
pub(super) const MOON_BOTTOM: Color = Color {
    r: 0.3968,
    g: 0.3613,
    b: 0.5520,
    a: 1.0,
};
/// Shortcut blue top: `#4F8EF7`.
pub(super) const SHORTCUT_BLUE_TOP: Color = Color {
    r: 0.0782,
    g: 0.2705,
    b: 0.9301,
    a: 1.0,
};
/// Shortcut blue bottom: `#2F5FD0`.
pub(super) const SHORTCUT_BLUE_BOTTOM: Color = Color {
    r: 0.0284,
    g: 0.1144,
    b: 0.6308,
    a: 1.0,
};
/// Shortcut green top: `#4CC38A`.
pub(super) const SHORTCUT_GREEN_TOP: Color = Color {
    r: 0.0723,
    g: 0.5457,
    b: 0.2542,
    a: 1.0,
};
/// Shortcut green bottom: `#239A67`.
pub(super) const SHORTCUT_GREEN_BOTTOM: Color = Color {
    r: 0.0168,
    g: 0.3231,
    b: 0.1356,
    a: 1.0,
};
/// Shortcut purple top: `#9B7BF0`.
pub(super) const SHORTCUT_PURPLE_TOP: Color = Color {
    r: 0.3278,
    g: 0.1981,
    b: 0.8714,
    a: 1.0,
};
/// Shortcut purple bottom: `#6C4BD1`.
pub(super) const SHORTCUT_PURPLE_BOTTOM: Color = Color {
    r: 0.1500,
    g: 0.0704,
    b: 0.6376,
    a: 1.0,
};
/// Shortcut orange top: `#F09A57`.
pub(super) const SHORTCUT_ORANGE_TOP: Color = Color {
    r: 0.8714,
    g: 0.3231,
    b: 0.0953,
    a: 1.0,
};
/// Shortcut orange bottom: `#D06B2E`.
pub(super) const SHORTCUT_ORANGE_BOTTOM: Color = Color {
    r: 0.6308,
    g: 0.1470,
    b: 0.0273,
    a: 1.0,
};
/// Avatar teal top: `#58C9C4`.
pub(super) const AVATAR_TOP: Color = Color {
    r: 0.0976,
    g: 0.5841,
    b: 0.5520,
    a: 1.0,
};
/// Avatar teal bottom: `#227E82`.
pub(super) const AVATAR_BOTTOM: Color = Color {
    r: 0.0160,
    g: 0.2086,
    b: 0.2232,
    a: 1.0,
};
/// Search pill top: `#2A223E`.
pub(super) const SEARCH_TOP: Color = Color {
    r: 0.0232,
    g: 0.0160,
    b: 0.0482,
    a: 1.0,
};
/// Search pill bottom: `#1C172A`.
pub(super) const SEARCH_BOTTOM: Color = Color {
    r: 0.0116,
    g: 0.0086,
    b: 0.0232,
    a: 1.0,
};
/// Card glass top: white at 11%.
pub(super) const CARD_TOP: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.11,
};
/// Card glass bottom: white at 4.5%.
pub(super) const CARD_BOTTOM: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.045,
};
/// Card rim top: white at 22%.
pub(super) const RIM_TOP: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.22,
};
/// Card rim bottom: white at 6%.
pub(super) const RIM_BOTTOM: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.06,
};
/// Row hover wash: white at 8%.
pub(super) const HOVER: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.08,
};
/// Focused cell wash: white at 14%.
pub(super) const FOCUS_WASH: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.14,
};
/// Neutral chip glass top: white at 18%.
pub(super) const CHIP_NEUTRAL_TOP: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.18,
};
/// Neutral chip glass bottom: white at 7%.
pub(super) const CHIP_NEUTRAL_BOTTOM: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.07,
};
/// Neutral chip rim: white at 22%.
pub(super) const CHIP_NEUTRAL_RIM: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.22,
};
/// Recent row chip top: white at 13%.
pub(super) const RECENT_CHIP_TOP: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.13,
};
/// Recent row chip bottom: white at 5%.
pub(super) const RECENT_CHIP_BOTTOM: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.05,
};
/// Soft white ink for placeholder and secondary hero text.
pub(super) const WHITE_SOFT: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.62,
};
/// Near-white ink for glyphs on coloured shortcut discs.
pub(super) const GLYPH_WHITE: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.95,
};

// Haze Start type scale: PixelPerch sizes scaled to the 560 pt panel.
/// Greeting line: 11.5 / 600.
pub(super) const HERO_GREETING: TextStyle = TextStyle::new(11.5, 600.0);
/// Big clock: 36 / 300 (PixelPerch display 54 at 780 -> 38 at 560).
pub(super) const HERO_CLOCK: TextStyle = TextStyle::new(36.0, 300.0);
/// Date line: 10.5 / 450.
pub(super) const HERO_DATE: TextStyle = TextStyle::new(10.5, 450.0);
/// Card heading: 13.5 / 650.
pub(super) const CARD_HEADING: TextStyle = TextStyle::new(13.5, 650.0);
/// Card action pill text: 10.5 / 600.
pub(super) const CARD_ACTION: TextStyle = TextStyle::new(10.5, 600.0);
/// Tile label: 9.5 / 500 (PixelPerch 12 at 780 scaled to 560).
pub(super) const TILE_LABEL: TextStyle = TextStyle::new(9.5, 500.0);
/// Now-playing title: 12.5 / 650.
pub(super) const NOW_TITLE: TextStyle = TextStyle::new(12.5, 650.0);
/// Now-playing artist: 10 / 500.
pub(super) const NOW_ARTIST: TextStyle = TextStyle::new(10.0, 500.0);
/// Recent row name: 11.5 / 600.
pub(super) const RECENT_NAME: TextStyle = TextStyle::new(11.5, 600.0);
/// Recent row folder line: 9.5 / 500.
pub(super) const RECENT_FOLDER: TextStyle = TextStyle::new(9.5, 500.0);
/// Section label ("Recently added"): 10.5 / 600.
pub(super) const SECTION_LABEL: TextStyle = TextStyle::new(10.5, 600.0);
/// Footer search text: 12.5 / 500.
pub(super) const FOOTER_FIELD: TextStyle = TextStyle::new(12.5, 500.0);
/// Avatar initial: 12 / 650.
pub(super) const AVATAR_INITIAL: TextStyle = TextStyle::new(12.0, 650.0);
/// Empty/error note: 11.5 / 500.
pub(super) const NOTE_TEXT: TextStyle = TextStyle::new(11.5, 500.0);

/// PixelPerch icon-shade thresholds (`src/render/image.rs`).
pub(super) const MIN_SATURATION: f32 = 0.18;
/// Minimum saturation of a derived chip colour.
pub(super) const ACCENT_MIN_S: f32 = 0.55;
/// Minimum value of a derived chip colour.
pub(super) const ACCENT_MIN_V: f32 = 0.92;
/// Alpha at which an icon pixel counts as visible (`scenery::shade_of`).
pub(super) const SHOWS_ALPHA: u8 = 0x80;
