//! The measured values a popover menu or a window preview renders with.
//!
//! Menus and the preview are the two floating popovers above the bar. They use
//! the same panel token path as a flyout: the view reads one value per theme
//! instead of matching the theme at every edge. iOS keeps today's measured
//! values exactly; Material reads the M3E menu and preview anatomy, which has
//! no rim, shadow, caret or separator.

use rune::tok::TextStyle;
use rune::{Color, Curve};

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

    /// The Nothing app jump menu: 220 wide, r22, header 44 and 36 pt rows.
    #[must_use]
    pub const fn jump_nothing() -> Self {
        Self {
            width: tokens::NOTHING_JUMP_WIDTH,
            radius: tokens::NOTHING_PANEL_RADIUS,
            padding: tokens::NOTHING_MENU_PADDING,
            header: tokens::NOTHING_JUMP_HEADER,
            header_icon: tokens::NOTHING_ROW_ICON,
            header_padding: 0.0,
            title_gap: 0.0,
            item: tokens::NOTHING_MENU_ITEM,
            item_gap: 0.0,
            item_radius: tokens::NOTHING_RADIUS,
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

    /// The Nothing bar context menu: 188 wide, r22, 6 pt pad and 36 pt rows.
    #[must_use]
    pub const fn bar_nothing() -> Self {
        Self {
            width: tokens::NOTHING_BAR_MENU_WIDTH,
            radius: tokens::NOTHING_PANEL_RADIUS,
            padding: tokens::NOTHING_MENU_PADDING,
            header: 0.0,
            header_icon: 0.0,
            header_padding: 0.0,
            title_gap: 0.0,
            item: tokens::NOTHING_MENU_ITEM,
            item_gap: 0.0,
            item_radius: tokens::NOTHING_RADIUS,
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

    /// The Nothing power menu: 220 wide, hairline r22, 8 pt pad and 40 pt rows.
    #[must_use]
    pub const fn nothing() -> Self {
        Self {
            width: tokens::NOTHING_POWER_WIDTH,
            radius: tokens::NOTHING_PANEL_RADIUS,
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

    /// The Nothing account menu: 260 wide, hairline r22, 8 pt pad, 24 pt
    /// header and three 40 pt rows.
    #[must_use]
    pub const fn nothing() -> Self {
        Self {
            width: tokens::BAR_ACCOUNT_MENU_WIDTH,
            radius: tokens::NOTHING_PANEL_RADIUS,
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

/// The measured values the app window preview renders with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreviewTokens {
    /// Card width.
    pub width: f32,
    /// Card corner radius.
    pub radius: f32,
    /// Content padding.
    pub padding: f32,
    /// Title line height.
    pub title: f32,
    /// Gap between the title and the first window row.
    pub title_gap: f32,
    /// Window row height.
    pub row: f32,
    /// Gap between two window rows.
    pub row_gap: f32,
    /// Title text style.
    pub title_text: TextStyle,
    /// Window row text style.
    pub row_text: TextStyle,
    /// Surface fill; `None` keeps the bar's measured menu fill.
    pub surface: Option<Color>,
    /// Whether the card paints the iOS caret towards its tile.
    pub caret: bool,
    /// Close hit target size.
    pub close: f32,
    /// Close glyph size.
    pub close_glyph: f32,
    /// Whether the card animates its entrance and exit.
    pub animated: bool,
    /// Enter motion curve; used only when `animated` is true.
    pub enter_motion: Curve,
    /// Exit motion curve; used when `animated` is true and the exit is not
    /// instant.
    pub exit_motion: Curve,
    /// Whether leaving lands at once instead of using `exit_motion`.
    pub exit_instant: bool,
}

impl PreviewTokens {
    /// The iOS preview: 260 wide, r18, 40 pt rows and a caret.
    #[must_use]
    pub const fn ios() -> Self {
        Self {
            width: tokens::BAR_PREVIEW_WIDTH,
            radius: tokens::BAR_PANEL_RADIUS,
            padding: tokens::BAR_PANEL_PADDING,
            title: tokens::BAR_PANEL_HEADER_HEIGHT,
            title_gap: tokens::BAR_PANEL_GAP,
            row: tokens::BAR_PREVIEW_ROW_HEIGHT,
            row_gap: tokens::BAR_LABEL_GAP,
            title_text: tokens::BAR_PREVIEW_TITLE_TEXT,
            row_text: tokens::BAR_PANEL_BODY_TEXT,
            surface: None,
            caret: true,
            close: tokens::BAR_JUMP_GLYPH,
            close_glyph: tokens::BAR_JUMP_GLYPH,
            animated: false,
            enter_motion: tokens::BAR_PANEL_ENTER,
            exit_motion: tokens::BAR_PANEL_ENTER,
            exit_instant: false,
        }
    }

    /// The Material preview: 260 wide, r12 and 32 pt rows, no caret.
    #[must_use]
    pub const fn material() -> Self {
        Self {
            width: tokens::M3E_PREVIEW_WIDTH,
            radius: tokens::M3E_SHAPE_MD,
            padding: tokens::M3E_PANEL_PADDING,
            title: tokens::M3E_PREVIEW_TITLE,
            title_gap: tokens::M3E_TITLE_GAP,
            row: tokens::M3E_PREVIEW_ROW,
            row_gap: tokens::M3E_PREVIEW_GAP,
            title_text: tokens::M3E_LABEL_LARGE,
            row_text: tokens::M3E_LABEL_LARGE,
            surface: Some(tokens::MATERIAL_SURFACE_CONTAINER_HIGH),
            caret: false,
            close: tokens::M3E_PREVIEW_ROW,
            close_glyph: tokens::M3E_ICON,
            animated: true,
            enter_motion: Curve::Spring(tokens::M3E_EFFECTS_FAST),
            exit_motion: Curve::Instant,
            exit_instant: true,
        }
    }

    /// The Nothing preview: 260 wide, r22, 16 pt pad, 40 pt rows, no caret.
    #[must_use]
    pub const fn nothing() -> Self {
        Self {
            width: tokens::NOTHING_PREVIEW_WIDTH,
            radius: tokens::NOTHING_PANEL_RADIUS,
            padding: tokens::NOTHING_PANEL_PADDING,
            title: tokens::NOTHING_HEADER_HEIGHT,
            title_gap: tokens::NOTHING_PANEL_GAP,
            row: tokens::NOTHING_PREVIEW_ROW,
            row_gap: tokens::BAR_LABEL_GAP,
            title_text: tokens::NOTHING_ROW_TITLE_TEXT,
            row_text: tokens::NOTHING_ROW_TITLE_TEXT,
            surface: Some(tokens::NOTHING_BODY),
            caret: false,
            close: tokens::NOTHING_FOOTER_TARGET,
            close_glyph: tokens::NOTHING_MENU_GLYPH,
            animated: true,
            enter_motion: tokens::NOTHING_FADE,
            exit_motion: tokens::NOTHING_FADE,
            exit_instant: false,
        }
    }

    /// The Haze preview: 260 wide, r16, 16 pt pad, 40 pt rows and a caret.
    #[must_use]
    pub const fn haze() -> Self {
        Self {
            width: tokens::HAZE_PREVIEW_WIDTH,
            radius: tokens::HAZE_PANEL_RADIUS,
            padding: tokens::HAZE_PANEL_PADDING,
            title: tokens::HAZE_PREVIEW_TITLE,
            title_gap: tokens::HAZE_PANEL_GAP,
            row: tokens::HAZE_PREVIEW_ROW,
            row_gap: tokens::HAZE_PANEL_GAP,
            title_text: tokens::HAZE_PANEL_LABEL_TEXT,
            row_text: tokens::HAZE_PANEL_BODY_TEXT,
            surface: Some(tokens::HAZE_PAGE),
            caret: true,
            close: tokens::HAZE_JUMP_GLYPH,
            close_glyph: tokens::HAZE_JUMP_GLYPH,
            animated: true,
            enter_motion: tokens::HAZE_PANEL_ENTER,
            exit_motion: tokens::HAZE_PANEL_EXIT,
            exit_instant: false,
        }
    }
}

/// The measured values the tray-overflow flyout renders with.
///
/// Every theme shares the 280 pt width, 44 pt target, 22 pt glyph and 64 pt
/// grid row; the plate fill, radius, type and title opt into the existing
/// menu/preview token families instead of matching a theme in the view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrayOverflowTokens {
    /// Flyout width.
    pub width: f32,
    /// One icon target or monogram plate edge.
    pub target: f32,
    /// Monogram/icon glyph size.
    pub glyph: f32,
    /// One grid row height including the label.
    pub row: f32,
    /// Grid columns at the flyout width.
    pub columns: usize,
    /// Largest panel height before the grid scrolls.
    pub max_height: f32,
    /// Loading/empty/unavailable block height.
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
    /// The iOS flyout: glass raised plates, bone labels and a 20 pt header.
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
            plate_fill: tokens::BAR_GLASS_RAISED,
            plate_radius: tokens::BAR_ISLAND_TILE_RADIUS,
            label_text: tokens::BAR_PANEL_META_TEXT,
            header_text: tokens::BAR_PANEL_HEADER_TEXT,
            monogram_text: tokens::TRAY_OVERFLOW_MONOGRAM_TEXT,
            title: "Hidden tray icons",
        }
    }

    /// The Material flyout: state-layer plates, label-medium rows and M3E title.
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
            plate_radius: tokens::M3E_SHAPE_MD,
            label_text: tokens::M3E_LABEL_MEDIUM,
            header_text: tokens::M3E_TITLE_MEDIUM,
            monogram_text: tokens::TRAY_OVERFLOW_MONOGRAM_TEXT,
            title: "Hidden tray icons",
        }
    }

    /// The Nothing flyout: raised hairline plates, mono labels and short title.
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
            plate_radius: tokens::NOTHING_ROW_RADIUS,
            label_text: tokens::NOTHING_LABEL_TEXT,
            header_text: tokens::NOTHING_TITLE_TEXT,
            monogram_text: tokens::TRAY_OVERFLOW_MONOGRAM_TEXT,
            title: "HIDDEN ICONS",
        }
    }

    /// The Haze flyout: opaque raised plates, sheet title and caption labels.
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
            plate_radius: tokens::HAZE_PANEL_ROW_RADIUS,
            label_text: tokens::HAZE_CAPTION_TEXT,
            header_text: tokens::HAZE_PANEL_TITLE_TEXT,
            monogram_text: tokens::TRAY_OVERFLOW_MONOGRAM_TEXT,
            title: "Hidden tray icons",
        }
    }
}
