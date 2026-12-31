//! The measured values a popover menu or a window preview renders with.
//!
//! Menus and the preview are the two floating popovers above the bar. They use
//! the same panel token path as a flyout: the view reads one value per theme
//! instead of matching the theme at every edge. iOS keeps today's measured
//! values exactly; Material reads the M3E menu and preview anatomy, which has
//! no rim, shadow, caret or separator.

use rune::tok::TextStyle;
use rune::{Color, Curve};

use crate::ios_tokens;
use crate::tokens;

/// The measured values a popover menu renders with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuTokens {
    /// Menu width.
    pub width: f32,
    /// Menu corner radius.
    pub radius: f32,
    /// Content padding.
    pub padding: f32,
    /// Header height; zero for the headerless bar menu.
    pub header: f32,
    /// Header app icon size.
    pub header_icon: f32,
    /// Header horizontal padding.
    pub header_padding: f32,
    /// Gap between the header and the first item.
    pub title_gap: f32,
    /// Item height.
    pub item: f32,
    /// Gap between two items.
    pub item_gap: f32,
    /// Item corner radius.
    pub item_radius: f32,
    /// Leading item glyph size; zero when items carry no glyph.
    pub glyph: f32,
    /// Horizontal item padding.
    pub row_padding: f32,
    /// Header text style.
    pub header_text: TextStyle,
    /// Item text style.
    pub text: TextStyle,
    /// Surface fill; `None` keeps the bar's measured menu fill.
    pub surface: Option<Color>,
    /// Whether a hairline separates the header and the items.
    pub separators: bool,
    /// Whether the menu animates its entrance and exit.
    pub animated: bool,
    /// Enter motion curve; used only when `animated` is true.
    pub enter_motion: Curve,
    /// Exit motion curve; used only when `animated` is true and the exit is
    /// not instant.
    pub exit_motion: Curve,
    /// Whether leaving lands at once instead of using `exit_motion`.
    pub exit_instant: bool,
}

impl MenuTokens {
    /// The iOS app jump menu: 220 wide, a 44 header and 32 pt rows.
    #[must_use]
    pub const fn jump_ios() -> Self {
        Self {
            width: tokens::BAR_JUMP_WIDTH,
            radius: tokens::BAR_PANEL_RADIUS,
            padding: tokens::BAR_ISLAND_GAP + tokens::BAR_LABEL_GAP,
            header: tokens::BAR_JUMP_HEADER_HEIGHT,
            header_icon: tokens::BAR_PANEL_ICON,
            header_padding: 0.0,
            title_gap: 0.0,
            item: tokens::BAR_JUMP_ROW_HEIGHT,
            item_gap: 0.0,
            item_radius: tokens::BAR_ISLAND_TILE_RADIUS,
            glyph: tokens::BAR_JUMP_GLYPH,
            row_padding: tokens::BAR_PANEL_GAP,
            header_text: tokens::BAR_PANEL_TITLE_TEXT,
            text: tokens::BAR_MENU_TEXT,
            surface: None,
            separators: true,
            animated: false,
            enter_motion: tokens::BAR_PANEL_ENTER,
            exit_motion: tokens::BAR_PANEL_ENTER,
            exit_instant: false,
        }
    }

    /// The Material app jump menu: 200 wide, r4, 8 pt pad and 48 pt rows.
    #[must_use]
    pub const fn jump_material() -> Self {
        Self {
            width: tokens::M3E_MENU_WIDTH,
            radius: tokens::M3E_MENU_RADIUS,
            padding: tokens::M3E_MENU_PADDING,
            header: tokens::M3E_MENU_TITLE,
            header_icon: tokens::M3E_MENU_TITLE,
            header_padding: tokens::M3E_MENU_PADDING * 2.0,
            title_gap: tokens::M3E_MENU_TITLE_GAP,
            item: tokens::M3E_MENU_ITEM_H,
            item_gap: tokens::M3E_ROW_GAP,
            item_radius: tokens::M3E_MENU_RADIUS,
            glyph: tokens::M3E_ICON,
            row_padding: tokens::M3E_MENU_PADDING * 2.0,
            header_text: tokens::M3E_LABEL_LARGE,
            text: tokens::M3E_LABEL_LARGE,
            surface: Some(tokens::MATERIAL_MENU_SURFACE),
            separators: false,
            animated: true,
            enter_motion: tokens::M3E_MENU_ENTER,
            exit_motion: tokens::M3E_MENU_EXIT,
            exit_instant: false,
        }
    }

    /// The iOS bar context menu: 188 wide, r12 and 34 pt rows.
    #[must_use]
    pub const fn bar_ios() -> Self {
        Self {
            width: tokens::BAR_MENU_WIDTH,
            radius: tokens::BAR_MENU_RADIUS,
            padding: tokens::BAR_MENU_PADDING,
            header: 0.0,
            header_icon: 0.0,
            header_padding: 0.0,
            title_gap: 0.0,
            item: tokens::BAR_MENU_ITEM_HEIGHT,
            item_gap: tokens::BAR_MENU_ITEM_GAP,
            item_radius: tokens::CONTROL_RADIUS,
            glyph: 0.0,
            row_padding: tokens::BAR_MENU_PADDING * 2.0,
            header_text: tokens::BAR_MENU_TEXT,
            text: tokens::BAR_MENU_TEXT,
            surface: None,
            separators: false,
            animated: false,
            enter_motion: tokens::BAR_PANEL_ENTER,
            exit_motion: tokens::BAR_PANEL_ENTER,
            exit_instant: false,
        }
    }

    /// The Material bar context menu: 200 x 116, r4 and two 48 pt rows.
    #[must_use]
    pub const fn bar_material() -> Self {
        Self {
            width: tokens::M3E_MENU_WIDTH,
            radius: tokens::M3E_MENU_RADIUS,
            padding: tokens::M3E_MENU_PADDING,
            header: 0.0,
            header_icon: 0.0,
            header_padding: 0.0,
            title_gap: 0.0,
            item: tokens::M3E_MENU_ITEM_H,
            item_gap: tokens::M3E_ROW_GAP,
            item_radius: tokens::M3E_MENU_RADIUS,
            glyph: 0.0,
            row_padding: tokens::M3E_MENU_PADDING * 2.0,
            header_text: tokens::M3E_LABEL_LARGE,
            text: tokens::M3E_LABEL_LARGE,
            surface: Some(tokens::MATERIAL_MENU_SURFACE),
            separators: false,
            animated: true,
            enter_motion: tokens::M3E_MENU_ENTER,
            exit_motion: tokens::M3E_MENU_EXIT,
            exit_instant: false,
        }
    }

    /// The Nothing app jump menu: 220 wide, r24, header 44 and 36 pt rows.
    #[must_use]
    pub const fn jump_nothing() -> Self {
        Self {
            width: tokens::NOTHING_JUMP_WIDTH,
            radius: tokens::NOTHING_RADIUS_PANEL,
            padding: tokens::NOTHING_MENU_PADDING,
            header: tokens::NOTHING_JUMP_HEADER,
            header_icon: tokens::NOTHING_ROW_ICON,
            header_padding: 0.0,
            title_gap: 0.0,
            item: tokens::NOTHING_MENU_ITEM,
            item_gap: 0.0,
            item_radius: tokens::NOTHING_RADIUS_TILE,
            glyph: tokens::NOTHING_MENU_GLYPH,
            row_padding: tokens::NOTHING_ROW_PADDING,
            header_text: tokens::NOTHING_ROW_TITLE_TEXT,
            text: tokens::NOTHING_MENU_TEXT,
            surface: Some(tokens::NOTHING_BODY),
            separators: false,
            animated: true,
            enter_motion: tokens::NOTHING_FADE,
            exit_motion: tokens::NOTHING_FADE,
            exit_instant: false,
        }
    }

    /// The Nothing bar context menu: 188 wide, r24, 6 pt pad and 36 pt rows.
    #[must_use]
    pub const fn bar_nothing() -> Self {
        Self {
            width: tokens::NOTHING_BAR_MENU_WIDTH,
            radius: tokens::NOTHING_RADIUS_PANEL,
            padding: tokens::NOTHING_MENU_PADDING,
            header: 0.0,
            header_icon: 0.0,
            header_padding: 0.0,
            title_gap: 0.0,
            item: tokens::NOTHING_MENU_ITEM,
            item_gap: 0.0,
            item_radius: tokens::NOTHING_RADIUS_TILE,
            glyph: 0.0,
            row_padding: tokens::NOTHING_ROW_PADDING,
            header_text: tokens::NOTHING_MENU_TEXT,
            text: tokens::NOTHING_MENU_TEXT,
            surface: Some(tokens::NOTHING_BODY),
            separators: false,
            animated: true,
            enter_motion: tokens::NOTHING_FADE,
            exit_motion: tokens::NOTHING_FADE,
            exit_instant: false,
        }
    }

    /// The Haze app jump menu: 220 wide, r12, 40 pt header and 36 pt rows on
    /// the opaque page surface.
    #[must_use]
    pub const fn jump_haze() -> Self {
        Self {
            width: tokens::HAZE_JUMP_WIDTH,
            radius: tokens::HAZE_MENU_RADIUS,
            padding: tokens::HAZE_MENU_PADDING,
            header: tokens::HAZE_JUMP_HEADER,
            header_icon: tokens::HAZE_PANEL_ROW_ICON,
            header_padding: 0.0,
            title_gap: 0.0,
            item: tokens::HAZE_MENU_ITEM,
            item_gap: tokens::HAZE_MENU_ITEM_GAP,
            item_radius: tokens::HAZE_PANEL_ROW_RADIUS,
            glyph: tokens::HAZE_JUMP_GLYPH,
            row_padding: tokens::HAZE_PANEL_ROW_PADDING,
            header_text: tokens::HAZE_PANEL_TITLE_TEXT,
            text: tokens::HAZE_PANEL_LABEL_TEXT,
            surface: Some(tokens::HAZE_PAGE),
            separators: false,
            animated: true,
            enter_motion: tokens::HAZE_PANEL_ENTER,
            exit_motion: tokens::HAZE_PANEL_EXIT,
            exit_instant: false,
        }
    }

    /// The Haze bar context menu: 188 wide, r12 and two 36 pt rows on the
    /// opaque page surface.
    #[must_use]
    pub const fn bar_haze() -> Self {
        Self {
            width: tokens::HAZE_BAR_MENU_WIDTH,
            radius: tokens::HAZE_MENU_RADIUS,
            padding: tokens::HAZE_MENU_PADDING,
            header: 0.0,
            header_icon: 0.0,
            header_padding: 0.0,
            title_gap: 0.0,
            item: tokens::HAZE_MENU_ITEM,
            item_gap: tokens::HAZE_MENU_ITEM_GAP,
            item_radius: tokens::HAZE_PANEL_ROW_RADIUS,
            glyph: 0.0,
            row_padding: tokens::HAZE_PANEL_ROW_PADDING,
            header_text: tokens::HAZE_PANEL_LABEL_TEXT,
            text: tokens::HAZE_PANEL_LABEL_TEXT,
            surface: Some(tokens::HAZE_PAGE),
            separators: false,
            animated: true,
            enter_motion: tokens::HAZE_PANEL_ENTER,
            exit_motion: tokens::HAZE_PANEL_EXIT,
            exit_instant: false,
        }
    }
}

/// The measured values the shared power menu renders with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PowerMenuTokens {
    /// Menu width.
    pub width: f32,
    /// Menu corner radius.
    pub radius: f32,
    /// Content padding.
    pub padding: f32,
    /// One action row height.
    pub item: f32,
    /// Gap between action rows.
    pub item_gap: f32,
    /// One action row corner radius.
    pub item_radius: f32,
    /// Leading action glyph size.
    pub glyph: f32,
    /// Action label type.
    pub text: TextStyle,
    /// Height of the unavailable reason row.
    pub reason_h: f32,
    /// Whether a disabled row's visible label keeps the ": unavailable" suffix.
    pub unavailable_suffix: bool,
    /// Surface fill; `None` keeps the bar's measured menu fill.
    pub surface: Option<Color>,
}

impl PowerMenuTokens {
    /// The iOS power menu: 220 wide, r12 glass, 8 pt pad and four 40 pt rows.
    #[must_use]
    pub const fn ios() -> Self {
        Self {
            width: tokens::BAR_POWER_MENU_WIDTH,
            radius: tokens::BAR_MENU_RADIUS,
            padding: tokens::BAR_PANEL_GAP,
            item: tokens::BAR_POWER_MENU_ITEM,
            item_gap: tokens::BAR_LABEL_GAP,
            item_radius: tokens::BAR_ISLAND_TILE_RADIUS,
            glyph: tokens::BAR_JUMP_GLYPH,
            text: tokens::BAR_PANEL_TITLE_TEXT,
            reason_h: tokens::BAR_POWER_MENU_REASON_HEIGHT,
            unavailable_suffix: true,
            surface: None,
        }
    }

    /// The Material power menu: 200 wide, r4, 8 pt pad and four 48 pt rows.
    #[must_use]
    pub const fn material() -> Self {
        Self {
            width: tokens::M3E_MENU_WIDTH,
            radius: tokens::M3E_MENU_RADIUS,
            padding: tokens::M3E_MENU_PADDING,
            item: tokens::M3E_MENU_ITEM_H,
            item_gap: tokens::M3E_ROW_GAP,
            item_radius: tokens::M3E_MENU_RADIUS,
            glyph: tokens::M3E_ICON,
            text: tokens::M3E_LABEL_LARGE,
            reason_h: tokens::BAR_POWER_MENU_REASON_HEIGHT,
            unavailable_suffix: false,
            surface: Some(tokens::MATERIAL_MENU_SURFACE),
        }
    }

    /// The Nothing power menu: 220 wide, hairline r24, 8 pt pad and 40 pt rows.
    #[must_use]
    pub const fn nothing() -> Self {
        Self {
            width: tokens::NOTHING_POWER_WIDTH,
            radius: tokens::NOTHING_RADIUS_PANEL,
            padding: tokens::NOTHING_POWER_PADDING,
            item: tokens::NOTHING_POWER_ROW,
            item_gap: 0.0,
            item_radius: tokens::NOTHING_ROW_RADIUS,
            glyph: tokens::NOTHING_MENU_GLYPH,
            text: tokens::NOTHING_MENU_TEXT,
            reason_h: tokens::NOTHING_POWER_ROW,
            unavailable_suffix: true,
            surface: Some(tokens::NOTHING_BODY),
        }
    }

    /// The Haze power menu: 220 wide, r12 sheet, 8 pt pad and 40 pt rows.
    #[must_use]
    pub const fn haze() -> Self {
        Self {
            width: tokens::HAZE_PANEL_POWER_WIDTH,
            radius: tokens::HAZE_MENU_RADIUS,
            padding: tokens::HAZE_MENU_PADDING,
            item: tokens::HAZE_PANEL_POWER_ROW,
            item_gap: tokens::HAZE_MENU_ITEM_GAP,
            item_radius: tokens::HAZE_PANEL_ROW_RADIUS,
            glyph: tokens::HAZE_JUMP_GLYPH,
            text: tokens::HAZE_PANEL_LABEL_TEXT,
            reason_h: tokens::BAR_POWER_MENU_REASON_HEIGHT,
            unavailable_suffix: true,
            surface: Some(tokens::HAZE_PAGE),
        }
    }
}

/// The measured values the account menu above Start's footer renders with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AccountMenuTokens {
    /// Menu width.
    pub width: f32,
    /// Menu corner radius.
    pub radius: f32,
    /// Content padding.
    pub padding: f32,
    /// Header line height.
    pub header: f32,
    /// Header label type.
    pub header_text: TextStyle,
    /// One action row height.
    pub item: f32,
    /// Gap between the header, rows and each other.
    pub item_gap: f32,
    /// One action row corner radius.
    pub item_radius: f32,
    /// Leading action glyph size.
    pub glyph: f32,
    /// Action label type.
    pub text: TextStyle,
    /// Surface fill; `None` keeps the bar's measured menu fill.
    pub surface: Option<Color>,
}

impl AccountMenuTokens {
    /// The iOS account menu: 260 wide, r12 glass, 8 pt pad, 24 pt header and
    /// three 40 pt rows.
    #[must_use]
    pub const fn ios() -> Self {
        Self {
            width: tokens::BAR_ACCOUNT_MENU_WIDTH,
            radius: tokens::BAR_MENU_RADIUS,
            padding: tokens::BAR_PANEL_GAP,
            header: tokens::BAR_ACCOUNT_MENU_HEADER,
            header_text: tokens::BAR_PANEL_TITLE_TEXT,
            item: tokens::BAR_POWER_MENU_ITEM,
            item_gap: tokens::BAR_LABEL_GAP,
            item_radius: tokens::BAR_ISLAND_TILE_RADIUS,
            glyph: tokens::BAR_JUMP_GLYPH,
            text: tokens::BAR_PANEL_TITLE_TEXT,
            surface: None,
        }
    }

    /// The Material account menu: 280 wide, r4, 8 pt pad, 20 pt header and
    /// three 48 pt rows on the low tonal container.
    #[must_use]
    pub const fn material() -> Self {
        Self {
            width: tokens::M3E_ACCOUNT_MENU_WIDTH,
            radius: tokens::M3E_MENU_RADIUS,
            padding: tokens::M3E_MENU_PADDING,
            header: tokens::M3E_MENU_TITLE,
            header_text: tokens::M3E_LABEL_LARGE,
            item: tokens::M3E_MENU_ITEM_H,
            item_gap: tokens::M3E_ROW_GAP,
            item_radius: tokens::M3E_MENU_RADIUS,
            glyph: tokens::M3E_ICON,
            text: tokens::M3E_LABEL_LARGE,
            surface: Some(tokens::MATERIAL_MENU_SURFACE),
        }
    }

    /// The Nothing account menu: 260 wide, hairline r24, 8 pt pad, 24 pt
    /// header and three 40 pt rows.
    #[must_use]
    pub const fn nothing() -> Self {
        Self {
            width: tokens::BAR_ACCOUNT_MENU_WIDTH,
            radius: tokens::NOTHING_RADIUS_PANEL,
            padding: tokens::NOTHING_POWER_PADDING,
            header: tokens::NOTHING_HEADER_HEIGHT,
            header_text: tokens::NOTHING_MENU_TEXT,
            item: tokens::NOTHING_POWER_ROW,
            item_gap: 0.0,
            item_radius: tokens::NOTHING_ROW_RADIUS,
            glyph: tokens::NOTHING_MENU_GLYPH,
            text: tokens::NOTHING_MENU_TEXT,
            surface: Some(tokens::NOTHING_BODY),
        }
    }

    /// The Haze account menu: 260 wide, r12 sheet, 8 pt pad, 40 pt header and
    /// three 40 pt rows on the opaque page surface.
    #[must_use]
    pub const fn haze() -> Self {
        Self {
            width: tokens::BAR_ACCOUNT_MENU_WIDTH,
            radius: tokens::HAZE_MENU_RADIUS,
            padding: tokens::HAZE_MENU_PADDING,
            header: tokens::HAZE_PANEL_HEADER,
            header_text: tokens::HAZE_PANEL_LABEL_TEXT,
            item: tokens::HAZE_PANEL_POWER_ROW,
            item_gap: tokens::HAZE_MENU_ITEM_GAP,
            item_radius: tokens::HAZE_PANEL_ROW_RADIUS,
            glyph: tokens::HAZE_JUMP_GLYPH,
            text: tokens::HAZE_PANEL_LABEL_TEXT,
            surface: Some(tokens::HAZE_PAGE),
        }
    }
}

/// The theme skin family a preview card draws with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewSkinKind {
    /// iOS / Haze glass chrome.
    Ios,
    /// Material popover chrome.
    Material,
    /// Haze opaque page chrome.
    Haze,
    /// Nothing dot-matrix chrome.
    Nthing,
}

/// The measured values the app window preview renders with.
///
/// Parity geometry is shared by every theme at 100% scale, then multiplied by
/// the clamped `60..=200` percent setting in the shell layout. Each theme
/// supplies its surface, rim, focus ink, radius, type and motion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreviewTokens {
    /// Base card width before scale: 196 DIP.
    pub width: f32,
    /// Title row above the picture: 28 DIP.
    pub title_row: f32,
    /// App icon inside the title row: 16 DIP.
    pub icon: f32,
    /// Close hit target inside the title row: 22 DIP.
    pub close: f32,
    /// Close glyph inside the hit target: 16 DIP.
    pub close_glyph: f32,
    /// Grid columns in one preview: 6.
    pub columns: usize,
    /// Grid rows in one preview: 3; 18 cards plus an overflow count.
    pub rows: usize,
    /// Gap between two cards in the grid: 8 DIP.
    pub gap: f32,
    /// Card inner padding: 8 DIP.
    pub padding: f32,
    /// Card corner radius.
    pub radius: f32,
    /// Skin family for the shell overlay.
    pub skin: PreviewSkinKind,
    /// Title row text style.
    pub title_text: TextStyle,
    /// Body, loading, empty and unavailable text style.
    pub body_text: TextStyle,
    /// Surface fill; `None` keeps the bar's measured menu fill.
    pub surface: Option<Color>,
    /// Rim hairline ink for the card skin.
    pub rim: Color,
    /// Keyboard focus ink for card close/body targets.
    pub focus: Color,
    /// Whether the card paints the iOS caret towards its tile.
    pub caret: bool,
    /// Whether the card animates its entrance and exit.
    pub animated: bool,
    /// Enter motion curve; used only when `animated` is true.
    pub enter_motion: Curve,
    /// Exit motion curve; used when `animated` is true and the exit is not
    /// instant.
    pub exit_motion: Curve,
    /// Whether leaving lands at once instead of using `exit_motion`.
    pub exit_instant: bool,
    /// Lowest allowed scale percent: 60.
    pub scale_min_percent: u16,
    /// Highest allowed scale percent: 200.
    pub scale_max_percent: u16,
    /// Hover dwell before opening, in milliseconds: 80.
    pub dwell_ms: u64,
    /// Swap delay when another app is hovered, in milliseconds: 200.
    pub swap_ms: u64,
    /// Close grace after leaving icon and popup, in milliseconds: 300.
    pub close_ms: u64,
}

impl PreviewTokens {
    /// The iOS preview at the default accent: glass surface, r18, 6x3 grid and a caret.
    #[must_use]
    pub const fn ios() -> Self {
        Self::ios_with_accent(tokens::ACCENT_CYAN)
    }

    /// The iOS preview with the live accent focus ring.
    #[must_use]
    pub const fn ios_with_accent(accent: Color) -> Self {
        Self {
            width: tokens::PREVIEW_CARD_WIDTH,
            title_row: tokens::PREVIEW_TITLE_ROW,
            icon: tokens::PREVIEW_ICON,
            close: tokens::PREVIEW_CLOSE_TARGET,
            close_glyph: tokens::PREVIEW_CLOSE_GLYPH,
            columns: tokens::PREVIEW_GRID_COLUMNS,
            rows: tokens::PREVIEW_GRID_ROWS,
            gap: tokens::PREVIEW_GRID_GAP,
            padding: tokens::PREVIEW_PADDING,
            radius: tokens::BAR_PANEL_RADIUS,
            skin: PreviewSkinKind::Ios,
            title_text: tokens::PREVIEW_TITLE_TEXT,
            body_text: tokens::BAR_PANEL_BODY_TEXT,
            surface: None,
            rim: tokens::BAR_PANEL_RIM_FILL,
            focus: accent,
            caret: true,
            animated: false,
            enter_motion: tokens::BAR_PANEL_ENTER,
            exit_motion: tokens::BAR_PANEL_ENTER,
            exit_instant: false,
            scale_min_percent: tokens::PREVIEW_SCALE_MIN_PERCENT,
            scale_max_percent: tokens::PREVIEW_SCALE_MAX_PERCENT,
            dwell_ms: tokens::PREVIEW_DWELL_MS,
            swap_ms: tokens::PREVIEW_SWAP_MS,
            close_ms: tokens::PREVIEW_CLOSE_MS,
        }
    }

    /// The Material preview at the default accent: tonal surface, r12, 6x3 grid, no caret.
    #[must_use]
    pub const fn material() -> Self {
        Self::material_with_accent(tokens::MATERIAL_SECONDARY)
    }

    /// The Material preview with the live accent focus ring.
    #[must_use]
    pub const fn material_with_accent(accent: Color) -> Self {
        Self {
            width: tokens::PREVIEW_CARD_WIDTH,
            title_row: tokens::PREVIEW_TITLE_ROW,
            icon: tokens::PREVIEW_ICON,
            close: tokens::PREVIEW_CLOSE_TARGET,
            close_glyph: tokens::PREVIEW_CLOSE_GLYPH,
            columns: tokens::PREVIEW_GRID_COLUMNS,
            rows: tokens::PREVIEW_GRID_ROWS,
            gap: tokens::PREVIEW_GRID_GAP,
            padding: tokens::PREVIEW_PADDING,
            radius: tokens::M3E_SHAPE_MD,
            skin: PreviewSkinKind::Material,
            title_text: tokens::M3E_LABEL_LARGE,
            body_text: tokens::M3E_LABEL_LARGE,
            surface: Some(tokens::MATERIAL_SURFACE_CONTAINER_HIGH),
            rim: tokens::HAIRLINE,
            focus: accent,
            caret: false,
            animated: true,
            enter_motion: Curve::Spring(tokens::M3E_EFFECTS_FAST),
            exit_motion: Curve::Instant,
            exit_instant: true,
            scale_min_percent: tokens::PREVIEW_SCALE_MIN_PERCENT,
            scale_max_percent: tokens::PREVIEW_SCALE_MAX_PERCENT,
            dwell_ms: tokens::PREVIEW_DWELL_MS,
            swap_ms: tokens::PREVIEW_SWAP_MS,
            close_ms: tokens::PREVIEW_CLOSE_MS,
        }
    }

    /// The Nothing preview at the default accent: raised hairline plate, r24, 6x3 grid, no caret.
    #[must_use]
    pub const fn nothing() -> Self {
        Self::nothing_with_accent(tokens::NOTHING_ACCENT)
    }

    /// The Nothing preview with the live accent focus ring.
    #[must_use]
    pub const fn nothing_with_accent(accent: Color) -> Self {
        Self {
            width: tokens::PREVIEW_CARD_WIDTH,
            title_row: tokens::PREVIEW_TITLE_ROW,
            icon: tokens::PREVIEW_ICON,
            close: tokens::PREVIEW_CLOSE_TARGET,
            close_glyph: tokens::PREVIEW_CLOSE_GLYPH,
            columns: tokens::PREVIEW_GRID_COLUMNS,
            rows: tokens::PREVIEW_GRID_ROWS,
            gap: tokens::PREVIEW_GRID_GAP,
            padding: tokens::PREVIEW_PADDING,
            radius: tokens::NOTHING_RADIUS_PANEL,
            skin: PreviewSkinKind::Nthing,
            title_text: tokens::NOTHING_ROW_TITLE_TEXT,
            body_text: tokens::NOTHING_ROW_TITLE_TEXT,
            surface: Some(tokens::NOTHING_BODY),
            rim: tokens::NOTHING_HAIRLINE,
            focus: accent,
            caret: false,
            animated: true,
            enter_motion: tokens::NOTHING_FADE,
            exit_motion: tokens::NOTHING_FADE,
            exit_instant: false,
            scale_min_percent: tokens::PREVIEW_SCALE_MIN_PERCENT,
            scale_max_percent: tokens::PREVIEW_SCALE_MAX_PERCENT,
            dwell_ms: tokens::PREVIEW_DWELL_MS,
            swap_ms: tokens::PREVIEW_SWAP_MS,
            close_ms: tokens::PREVIEW_CLOSE_MS,
        }
    }

    /// The Haze preview at the default accent: opaque page, r16, 6x3 grid and a caret.
    #[must_use]
    pub const fn haze() -> Self {
        Self::haze_with_accent(tokens::HAZE_ACCENT)
    }

    /// The Haze preview with the live accent focus ring.
    #[must_use]
    pub const fn haze_with_accent(accent: Color) -> Self {
        Self {
            width: tokens::PREVIEW_CARD_WIDTH,
            title_row: tokens::PREVIEW_TITLE_ROW,
            icon: tokens::PREVIEW_ICON,
            close: tokens::PREVIEW_CLOSE_TARGET,
            close_glyph: tokens::PREVIEW_CLOSE_GLYPH,
            columns: tokens::PREVIEW_GRID_COLUMNS,
            rows: tokens::PREVIEW_GRID_ROWS,
            gap: tokens::PREVIEW_GRID_GAP,
            padding: tokens::PREVIEW_PADDING,
            radius: tokens::HAZE_PANEL_RADIUS,
            skin: PreviewSkinKind::Haze,
            title_text: tokens::HAZE_PANEL_LABEL_TEXT,
            body_text: tokens::HAZE_PANEL_BODY_TEXT,
            surface: Some(tokens::HAZE_PAGE),
            rim: tokens::HAZE_BORDER,
            focus: accent,
            caret: true,
            animated: true,
            enter_motion: tokens::HAZE_PANEL_ENTER,
            exit_motion: tokens::HAZE_PANEL_EXIT,
            exit_instant: false,
            scale_min_percent: tokens::PREVIEW_SCALE_MIN_PERCENT,
            scale_max_percent: tokens::PREVIEW_SCALE_MAX_PERCENT,
            dwell_ms: tokens::PREVIEW_DWELL_MS,
            swap_ms: tokens::PREVIEW_SWAP_MS,
            close_ms: tokens::PREVIEW_CLOSE_MS,
        }
    }
}

/// The measured values the tray-overflow flyout renders with.
///
/// Every theme shares the icon-only strip tokens: 320 pt max width, 36 pt
/// square cells, 24 pt glyph, 8 columns per row and 8 pt panel padding. The
/// strip width and height are content-driven; plate fill, radius and monogram
/// type opt into the existing menu/preview token families instead of matching
/// a theme in the view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrayOverflowTokens {
    /// Largest flyout width before cells shrink to fit.
    pub width: f32,
    /// One icon target or monogram plate edge.
    pub target: f32,
    /// Monogram/icon glyph size.
    pub glyph: f32,
    /// One strip row height (square with the target).
    pub row: f32,
    /// Most icons in one row before the strip wraps.
    pub columns: usize,
    /// Largest panel height before the grid scrolls.
    pub max_height: f32,
    /// Caption or notice row height.
    pub empty_height: f32,
    /// Monogram plate fill.
    pub plate_fill: Color,
    /// Monogram plate corner radius.
    pub plate_radius: f32,
    /// Item label type.
    pub label_text: TextStyle,
    /// Header title type.
    pub header_text: TextStyle,
    /// Monogram glyph type.
    pub monogram_text: TextStyle,
    /// Header title copy.
    pub title: &'static str,
}

impl TrayOverflowTokens {
    /// The iOS strip: translucent white glass monogram plates and bone ink.
    #[must_use]
    pub const fn ios() -> Self {
        Self {
            width: tokens::TRAY_OVERFLOW_PANEL_WIDTH,
            target: tokens::TRAY_OVERFLOW_TARGET,
            glyph: tokens::TRAY_OVERFLOW_GLYPH,
            row: tokens::TRAY_OVERFLOW_ROW,
            columns: tokens::TRAY_OVERFLOW_COLUMNS,
            max_height: tokens::TRAY_OVERFLOW_MAX_HEIGHT,
            empty_height: tokens::TRAY_OVERFLOW_EMPTY_HEIGHT,
            plate_fill: ios_tokens::IOS_RAISED_FILL,
            plate_radius: tokens::TRAY_OVERFLOW_PLATE_RADIUS,
            label_text: tokens::BAR_PANEL_META_TEXT,
            header_text: tokens::BAR_PANEL_HEADER_TEXT,
            monogram_text: tokens::TRAY_OVERFLOW_MONOGRAM_TEXT,
            title: "Hidden tray icons",
        }
    }

    /// The Material strip: state-layer monogram plates and M3E label ink.
    #[must_use]
    pub fn material() -> Self {
        Self {
            width: tokens::TRAY_OVERFLOW_PANEL_WIDTH,
            target: tokens::TRAY_OVERFLOW_TARGET,
            glyph: tokens::TRAY_OVERFLOW_GLYPH,
            row: tokens::TRAY_OVERFLOW_ROW,
            columns: tokens::TRAY_OVERFLOW_COLUMNS,
            max_height: tokens::TRAY_OVERFLOW_MAX_HEIGHT,
            empty_height: tokens::TRAY_OVERFLOW_EMPTY_HEIGHT,
            plate_fill: tokens::state_layer(
                tokens::MATERIAL_SURFACE_CONTAINER,
                tokens::MATERIAL_TEXT,
                tokens::MATERIAL_STATE_HOVER,
            ),
            plate_radius: tokens::TRAY_OVERFLOW_PLATE_RADIUS,
            label_text: tokens::M3E_LABEL_MEDIUM,
            header_text: tokens::M3E_TITLE_MEDIUM,
            monogram_text: tokens::TRAY_OVERFLOW_MONOGRAM_TEXT,
            title: "Hidden tray icons",
        }
    }

    /// The Nothing strip: raised hairline monogram plates and mono ink.
    #[must_use]
    pub const fn nothing() -> Self {
        Self {
            width: tokens::TRAY_OVERFLOW_PANEL_WIDTH,
            target: tokens::TRAY_OVERFLOW_TARGET,
            glyph: tokens::TRAY_OVERFLOW_GLYPH,
            row: tokens::TRAY_OVERFLOW_ROW,
            columns: tokens::TRAY_OVERFLOW_COLUMNS,
            max_height: tokens::TRAY_OVERFLOW_MAX_HEIGHT,
            empty_height: tokens::TRAY_OVERFLOW_EMPTY_HEIGHT,
            plate_fill: tokens::NOTHING_RAISED,
            plate_radius: tokens::TRAY_OVERFLOW_PLATE_RADIUS,
            label_text: tokens::NOTHING_LABEL_TEXT,
            header_text: tokens::NOTHING_SANS_TITLE,
            monogram_text: tokens::TRAY_OVERFLOW_MONOGRAM_TEXT,
            title: "HIDDEN ICONS",
        }
    }

    /// The Haze strip: opaque raised monogram plates and caption ink.
    #[must_use]
    pub const fn haze() -> Self {
        Self {
            width: tokens::TRAY_OVERFLOW_PANEL_WIDTH,
            target: tokens::TRAY_OVERFLOW_TARGET,
            glyph: tokens::TRAY_OVERFLOW_GLYPH,
            row: tokens::TRAY_OVERFLOW_ROW,
            columns: tokens::TRAY_OVERFLOW_COLUMNS,
            max_height: tokens::TRAY_OVERFLOW_MAX_HEIGHT,
            empty_height: tokens::TRAY_OVERFLOW_EMPTY_HEIGHT,
            plate_fill: tokens::HAZE_RAISED,
            plate_radius: tokens::TRAY_OVERFLOW_PLATE_RADIUS,
            label_text: tokens::HAZE_CAPTION_TEXT,
            header_text: tokens::HAZE_PANEL_TITLE_TEXT,
            monogram_text: tokens::TRAY_OVERFLOW_MONOGRAM_TEXT,
            title: "Hidden tray icons",
        }
    }
}
