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
// Haze Start neutral frosted-glass palette
// ---------------------------------------------------------------------------

/// Root neutral glass top: `#1D1D21`.
pub(super) const GLASS_TOP: Color = Color {
    r: 0.012_286,
    g: 0.012_286,
    b: 0.015_209,
    a: 1.0,
};
/// Root neutral glass middle: `#19191C`.
pub(super) const GLASS_MID: Color = Color {
    r: 0.009_721,
    g: 0.009_721,
    b: 0.011_612,
    a: 1.0,
};
/// Root neutral glass bottom: `#131315`.
pub(super) const GLASS_BOTTOM: Color = Color {
    r: 0.006_512,
    g: 0.006_512,
    b: 0.007_499,
    a: 1.0,
};
/// Hero glass top: `#202024`.
pub(super) const HERO_TOP: Color = Color {
    r: 0.014_444,
    g: 0.014_444,
    b: 0.017_642,
    a: 1.0,
};
/// Hero glass middle: `#1B1B1F`.
pub(super) const HERO_MID: Color = Color {
    r: 0.010_960,
    g: 0.010_960,
    b: 0.013_702,
    a: 1.0,
};
/// Hero glass bottom: `#161618`.
pub(super) const HERO_BOTTOM: Color = Color {
    r: 0.008_023,
    g: 0.008_023,
    b: 0.009_134,
    a: 1.0,
};
/// Hero and card primary text: white at 94%.
pub(super) const HERO_TEXT: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.94,
};
/// Now-playing glass top: `#202024`.
pub(super) const NOW_TOP: Color = Color {
    r: 0.014_444,
    g: 0.014_444,
    b: 0.017_642,
    a: 1.0,
};
/// Now-playing glass bottom: `#18181B`.
pub(super) const NOW_BOTTOM: Color = Color {
    r: 0.009_134,
    g: 0.009_134,
    b: 0.010_960,
    a: 1.0,
};
/// Now-playing deep bottom: `#121214`.
pub(super) const NOW_DEEP: Color = Color {
    r: 0.006_049,
    g: 0.006_049,
    b: 0.006_995,
    a: 1.0,
};
/// Neutral moon disc top: `#E2E2E6`.
pub(super) const MOON_TOP: Color = Color {
    r: 0.760_525,
    g: 0.760_525,
    b: 0.791_298,
    a: 1.0,
};
/// Neutral moon disc bottom: `#A6A6AE`.
pub(super) const MOON_BOTTOM: Color = Color {
    r: 0.381_326,
    g: 0.381_326,
    b: 0.423_268,
    a: 1.0,
};
/// Search pill top: `#1E1E22`.
pub(super) const SEARCH_TOP: Color = Color {
    r: 0.012_983,
    g: 0.012_983,
    b: 0.015_996,
    a: 1.0,
};
/// Search pill bottom: `#151518`.
pub(super) const SEARCH_BOTTOM: Color = Color {
    r: 0.007_499,
    g: 0.007_499,
    b: 0.009_134,
    a: 1.0,
};
/// Card glass top: white at 7.5%.
pub(super) const CARD_TOP: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.075,
};
/// Card glass bottom: white at 4%.
pub(super) const CARD_BOTTOM: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.04,
};
/// Card rim top: white at 14%.
pub(super) const RIM_TOP: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.14,
};
/// Card rim bottom: white at 5%.
pub(super) const RIM_BOTTOM: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.05,
};
/// Row hover wash: white at 9%.
pub(super) const HOVER: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.09,
};
/// Focused cell wash: white at 12%.
pub(super) const FOCUS_WASH: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.12,
};
/// Neutral chip glass top: white at 14%.
pub(super) const CHIP_NEUTRAL_TOP: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.14,
};
/// Neutral chip glass bottom: white at 6%.
pub(super) const CHIP_NEUTRAL_BOTTOM: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.06,
};
/// Neutral chip rim: white at 14%.
pub(super) const CHIP_NEUTRAL_RIM: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.14,
};
/// Recent row chip top: white at 10%.
pub(super) const RECENT_CHIP_TOP: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.10,
};
/// Recent row chip bottom: white at 5%.
pub(super) const RECENT_CHIP_BOTTOM: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.05,
};
/// Soft white ink for placeholder and secondary hero text: white at 62%.
pub(super) const WHITE_SOFT: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.62,
};
/// Near-white ink for glyphs on glass chips: white at 94%.
pub(super) const GLYPH_WHITE: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.94,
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
