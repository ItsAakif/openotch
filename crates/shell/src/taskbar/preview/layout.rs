//! Pure geometry for the parity hover-preview grid.
//!
//! One card is a 196 DIP base width scaled by the clamped 60..=200 percent
//! setting: a 28 DIP title row with a 16 DIP app icon and 22 DIP close target
//! above a picture following the window's source aspect (16:9 fallback).
//! Up to 6 columns x 3 rows show 18 cards; rows share their tallest height and
//! any extra windows collapse into an overflow count. The popup is centred
//! above the hovered app target and clamped to the display or work area. The
//! geometry is shared by the Rune proxy card, the live overlay and the native
//! `thumbHost` card specs; no pixel or OS call lives here.

use openotch_platform::preview::{
    MAX_PREVIEW_WINDOWS, PreviewCard, PreviewCardSpec, PreviewPoint, PreviewRect, PreviewSize,
    PreviewSkin, PreviewWindow,
};
use openotch_ui::theme::{PreviewSkinKind, PreviewTokens};
use openotch_ui::tokens;

/// Map the theme's UI skin family to the platform preview overlay skin.
#[must_use]
pub const fn platform_skin(skin: PreviewSkinKind) -> PreviewSkin {
    match skin {
        PreviewSkinKind::Ios => PreviewSkin::Ios,
        PreviewSkinKind::Material => PreviewSkin::Material,
        PreviewSkinKind::Haze => PreviewSkin::Haze,
        PreviewSkinKind::Nthing => PreviewSkin::Nthing,
    }
}

/// Maximum cards visible in one preview grid: 6 columns x 3 rows.
pub const MAX_VISIBLE_CARDS: usize = tokens::PREVIEW_GRID_COLUMNS * tokens::PREVIEW_GRID_ROWS;
/// Loading copy while the host enumerates windows.
pub const LOADING_COPY: &str = "Loading windows...";
/// Empty copy when the app has no open windows.
pub const EMPTY_COPY: &str = "No open windows";
/// Unavailable copy when the preview host or enumeration failed.
pub const UNAVAILABLE_COPY: &str = "Window previews are unavailable";

/// What a card's picture area can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewSlotKind {
    /// A live DWM thumbnail (a minimized window keeps its last frame).
    Live,
    /// The minimized last frame or a small placeholder still needs fallback
    /// treatment; the proxy shows the app icon.
    Minimized,
    /// DWM refused, failed, the window is elevated/protected or too small.
    IconFallback,
}

/// Copy shown by the preview card when it has no cards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewStatus {
    /// Waiting for the host's window list.
    Loading,
    /// The group has no open windows.
    Empty,
    /// The preview host or enumeration failed.
    Unavailable,
}

impl PreviewStatus {
    /// The user-facing line for this status.
    #[must_use]
    pub const fn copy(self) -> &'static str {
        match self {
            Self::Loading => LOADING_COPY,
            Self::Empty => EMPTY_COPY,
            Self::Unavailable => UNAVAILABLE_COPY,
        }
    }
}

/// How one platform window uses its card picture area.
#[must_use]
pub const fn slot_kind(window: &PreviewWindow) -> PreviewSlotKind {
    match window.fallback {
        openotch_platform::preview::PreviewFallback::Icon => PreviewSlotKind::IconFallback,
        openotch_platform::preview::PreviewFallback::Thumbnail if window.minimized => {
            PreviewSlotKind::Minimized
        }
        openotch_platform::preview::PreviewFallback::Thumbnail => PreviewSlotKind::Live,
    }
}

/// How one proxy app window uses its card picture area.
#[must_use]
pub const fn proxy_slot_kind(minimized: bool) -> PreviewSlotKind {
    if minimized {
        PreviewSlotKind::Minimized
    } else {
        PreviewSlotKind::Live
    }
}

/// The title line for one card; minimized windows keep the suffix.
#[must_use]
pub fn window_title(title: &str, minimized: bool) -> String {
    if minimized {
        format!("{title} (minimized)")
    } else {
        title.to_owned()
    }
}

/// The overflow badge copy for windows beyond the 18 visible cards.
#[must_use]
pub fn overflow_copy(overflow: usize) -> String {
    format!("+{overflow} more")
}

/// One card's popup-local rectangles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreviewCardLayout {
    /// Whole card within the popup.
    pub card: PreviewRect,
    /// Title row above the picture.
    pub title_row: PreviewRect,
    /// App icon target in the title row.
    pub icon: PreviewRect,
    /// Truncated title text area between the icon and close target.
    pub title: PreviewRect,
    /// Close hit target in the title row.
    pub close: PreviewRect,
    /// Transparent thumbnail hole below the title row.
    pub hole: PreviewRect,
}

/// The complete pure preview layout.
#[derive(Clone, Debug, PartialEq)]
pub struct PreviewLayout {
    /// Popup rectangle in display-local DIPs, already clamped.
    pub popup: PreviewRect,
    /// Popup origin in display-local DIPs for the platform card spec.
    pub origin: PreviewPoint,
    /// Popup size in DIPs for the platform card spec.
    pub size: PreviewSize,
    /// Cards in row-major order, in popup-local DIPs.
    pub cards: Vec<PreviewCardLayout>,
    /// Windows beyond the 18 visible cards.
    pub overflow: usize,
    /// Footer row for the overflow count, when `overflow > 0`.
    pub overflow_rect: Option<PreviewRect>,
    /// Clamped scale percent used for this layout.
    pub scale_percent: u16,
    /// Theme skin chosen by the active theme.
    pub skin: PreviewSkin,
    /// Columns actually used by this grid.
    pub columns: usize,
    /// Rows actually used by this grid.
    pub rows: usize,
    /// Scaled card width.
    pub card_width: f32,
    /// Scaled title row height.
    pub title_row_height: f32,
    /// Scaled icon edge.
    pub icon: f32,
    /// Scaled close target edge.
    pub close: f32,
    /// Scaled gap between cards and title-row items.
    pub gap: f32,
    /// Scaled card padding.
    pub padding: f32,
    /// Whether the layout represents an empty/loading/unavailable body.
    pub empty: bool,
}

impl PreviewLayout {
    /// Whether any card is laid out.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }

    /// The card rectangle in display-local DIPs.
    #[must_use]
    pub fn absolute_card(&self, index: usize) -> Option<PreviewRect> {
        let card = self.cards.get(index)?;
        Some(offset_rect(
            card.card,
            self.popup.left_dip,
            self.popup.top_dip,
        ))
    }

    /// The thumbnail hole rectangle in display-local DIPs.
    #[must_use]
    pub fn absolute_hole(&self, index: usize) -> Option<PreviewRect> {
        let card = self.cards.get(index)?;
        Some(offset_rect(
            card.hole,
            self.popup.left_dip,
            self.popup.top_dip,
        ))
    }

    /// The overflow footer rectangle in display-local DIPs.
    #[must_use]
    pub fn absolute_overflow(&self) -> Option<PreviewRect> {
        self.overflow_rect
            .map(|rect| offset_rect(rect, self.popup.left_dip, self.popup.top_dip))
    }

    /// The status body rectangle in popup-local DIPs for an empty layout.
    #[must_use]
    pub fn status_rect(&self) -> PreviewRect {
        inset_rect(self.popup_local_zero(), self.padding)
    }

    /// Build the platform `Show`/`Move` card specification for these windows.
    ///
    /// Cards whose window is absent are dropped; extra windows beyond the
    /// layout's card count are reported by the caller's overflow count.
    #[must_use]
    pub fn card_spec(&self, windows: &[PreviewWindow]) -> PreviewCardSpec {
        let cards = self
            .cards
            .iter()
            .zip(windows.iter())
            .map(|(layout, window)| PreviewCard {
                window: window.id,
                card: layout.card,
                hole: layout.hole,
            })
            .collect();
        PreviewCardSpec {
            origin: self.origin,
            size: self.size,
            cards,
            scale_percent: self.scale_percent,
            skin: self.skin,
        }
    }

    /// Popup-local zero rect, used by the proxy body placement.
    #[must_use]
    pub fn popup_local_zero(&self) -> PreviewRect {
        PreviewRect {
            left_dip: 0.0,
            top_dip: 0.0,
            right_dip: self.size.width_dip,
            bottom_dip: self.size.height_dip,
        }
    }
}

/// Lay out a uniform preview where every card follows one source aspect.
///
/// `anchor_x` is the hovered app target's centre x and `anchor_y` its top
/// edge in display-local DIPs. The popup sits 8 DIP above the target and is
/// clamped inside `bounds` (the display work area). Cards beyond the 18-card
/// cap fold into the overflow count.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "pure layout takes tokens, cards, scale, anchor, bounds and skin without a context allocation"
)]
pub fn layout_preview(
    tokens: &PreviewTokens,
    card_count: usize,
    overflow: usize,
    scale_percent: u16,
    source_aspect: Option<f32>,
    anchor_x: f32,
    anchor_y: f32,
    bounds: PreviewRect,
    skin: PreviewSkin,
) -> PreviewLayout {
    let visible = card_count.min(MAX_VISIBLE_CARDS);
    let aspects = vec![source_aspect; visible];
    let overflow = overflow.saturating_add(card_count.saturating_sub(visible));
    layout_preview_aspects(
        tokens,
        &aspects,
        overflow,
        scale_percent,
        anchor_x,
        anchor_y,
        bounds,
        skin,
    )
}

/// Lay out a preview with one optional source aspect per window.
///
/// Each `None` or invalid aspect falls back to 16:9. Cards past 18 fold into
/// the overflow count. Rows share the tallest card height in that row.
#[must_use]
#[expect(
    clippy::too_many_arguments,
    reason = "pure layout takes aspects, overflow, scale, anchor, bounds and skin without a context allocation"
)]
pub fn layout_preview_aspects(
    tokens: &PreviewTokens,
    aspects: &[Option<f32>],
    overflow: usize,
    scale_percent: u16,
    anchor_x: f32,
    anchor_y: f32,
    bounds: PreviewRect,
    skin: PreviewSkin,
) -> PreviewLayout {
    let min_scale = tokens.scale_min_percent.max(1);
    let max_scale = tokens.scale_max_percent.max(min_scale);
    let clamped_scale = scale_percent.clamp(min_scale, max_scale);
    let scale = f32::from(clamped_scale) / 100.0;
    let card_width = tokens.width * scale;
    let title_h = tokens.title_row * scale;
    let icon = tokens.icon * scale;
    let close = tokens.close * scale;
    let gap = tokens.gap * scale;
    let padding = tokens.padding * scale;
    let cols = tokens.columns.max(1);
    let max_cards = (cols * tokens.rows.max(1)).min(MAX_VISIBLE_CARDS);
    let visible = aspects.len().min(max_cards).min(MAX_PREVIEW_WINDOWS);
    let extra_overflow = aspects.len().saturating_sub(visible);
    let overflow = overflow.saturating_add(extra_overflow);

    let card_heights: Vec<f32> = aspects
        .iter()
        .take(visible)
        .map(|aspect| title_h + picture_height(card_width, *aspect))
        .collect();
    let cols_used = visible.min(cols);
    let rows_used = if cols_used == 0 {
        0
    } else {
        visible.div_ceil(cols_used)
    };
    let row_heights: Vec<f32> = (0..rows_used)
        .map(|row| {
            let start = row * cols_used;
            let end = (start + cols_used).min(visible);
            card_heights[start..end]
                .iter()
                .copied()
                .fold(title_h, f32::max)
        })
        .collect();
    let grid_width = if cols_used == 0 {
        card_width
    } else {
        cols_used as f32 * card_width + cols_used.saturating_sub(1) as f32 * gap
    };
    let grid_height: f32 = if rows_used == 0 {
        title_h
    } else {
        row_heights.iter().sum::<f32>() + rows_used.saturating_sub(1) as f32 * gap
    };
    let overflow_height = if overflow > 0 { title_h } else { 0.0 };
    let overflow_gap = if overflow > 0 { gap } else { 0.0 };
    let popup_width = grid_width + padding * 2.0;
    let popup_height = padding * 2.0 + grid_height + overflow_gap + overflow_height;

    let bounds = sanitize_bounds(bounds);
    let left = {
        let max = (bounds.right_dip - popup_width).max(bounds.left_dip);
        (anchor_x - popup_width * 0.5).clamp(bounds.left_dip, max)
    };
    let top = {
        let max = (bounds.bottom_dip - popup_height).max(bounds.top_dip);
        (anchor_y - tokens::BAR_PANEL_ANCHOR_GAP - popup_height).clamp(bounds.top_dip, max)
    };
    let popup = rect(left, top, popup_width, popup_height);

    let mut cards = Vec::with_capacity(visible);
    for index in 0..visible {
        let col = index % cols_used.max(1);
        let row = index / cols_used.max(1);
        let x = padding + col as f32 * (card_width + gap);
        let y = padding + row_heights[..row].iter().sum::<f32>() + row as f32 * gap;
        let height = row_heights.get(row).copied().unwrap_or(title_h);
        let card = rect(x, y, card_width, height);
        let title_row = rect(x, y, card_width, title_h);
        let icon_x = x + padding;
        let icon_y = y + (title_h - icon) * 0.5;
        let close_x = x + card_width - padding - close;
        let close_y = y + (title_h - close) * 0.5;
        let title_x = icon_x + icon + gap;
        let title_right = (close_x - gap).max(title_x);
        cards.push(PreviewCardLayout {
            card,
            title_row,
            icon: rect(icon_x, icon_y, icon, icon),
            title: rect(title_x, y, title_right - title_x, title_h),
            close: rect(close_x, close_y, close, close),
            hole: rect(x, y + title_h, card_width, (height - title_h).max(0.0)),
        });
    }
    let overflow_rect = (overflow > 0).then(|| {
        rect(
            padding,
            padding + grid_height + overflow_gap,
            grid_width,
            title_h,
        )
    });
    PreviewLayout {
        popup,
        origin: PreviewPoint {
            x_dip: popup.left_dip,
            y_dip: popup.top_dip,
        },
        size: PreviewSize {
            width_dip: popup_width,
            height_dip: popup_height,
        },
        cards,
        overflow,
        overflow_rect,
        scale_percent: clamped_scale,
        skin,
        columns: cols_used,
        rows: rows_used,
        card_width,
        title_row_height: title_h,
        icon,
        close,
        gap,
        padding,
        empty: visible == 0,
    }
}

/// Aspect-safe picture height for one card width.
fn picture_height(card_width: f32, aspect: Option<f32>) -> f32 {
    let aspect = aspect
        .filter(|value| value.is_finite() && *value > 0.0)
        .unwrap_or(tokens::PREVIEW_SOURCE_ASPECT);
    if !card_width.is_finite() || card_width <= 0.0 {
        0.0
    } else {
        card_width / aspect
    }
}

fn sanitize_bounds(bounds: PreviewRect) -> PreviewRect {
    let finite = |value: f32, fallback: f32| {
        if value.is_finite() { value } else { fallback }
    };
    let left = finite(bounds.left_dip, 0.0);
    let top = finite(bounds.top_dip, 0.0);
    let right = finite(bounds.right_dip, left).max(left);
    let bottom = finite(bounds.bottom_dip, top).max(top);
    PreviewRect {
        left_dip: left,
        top_dip: top,
        right_dip: right,
        bottom_dip: bottom,
    }
}

fn rect(left: f32, top: f32, width: f32, height: f32) -> PreviewRect {
    PreviewRect {
        left_dip: left,
        top_dip: top,
        right_dip: left + width.max(0.0),
        bottom_dip: top + height.max(0.0),
    }
}

fn inset_rect(rect: PreviewRect, inset: f32) -> PreviewRect {
    let left = (rect.left_dip + inset).min(rect.right_dip);
    let top = (rect.top_dip + inset).min(rect.bottom_dip);
    let right = (rect.right_dip - inset).max(left);
    let bottom = (rect.bottom_dip - inset).max(top);
    PreviewRect {
        left_dip: left,
        top_dip: top,
        right_dip: right,
        bottom_dip: bottom,
    }
}

fn offset_rect(rect: PreviewRect, x: f32, y: f32) -> PreviewRect {
    PreviewRect {
        left_dip: rect.left_dip + x,
        top_dip: rect.top_dip + y,
        right_dip: rect.right_dip + x,
        bottom_dip: rect.bottom_dip + y,
    }
}
