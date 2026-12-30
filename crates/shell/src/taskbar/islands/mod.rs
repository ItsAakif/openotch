//! The three floating islands: Start/search, apps and tray/clock.
//!
//! This is the dock's taskbar parity surface. The left island is a real search
//! field plus the Start target, the middle island draws the pinned and running
//! apps under one magnifying strip, and the right island shows the live tray
//! state, its clock and the bell. Every island is a separate painted plate
//! inside the one per-display overlay; only the plates, the app strip and the
//! open panel are hit regions, so the desktop keeps every other click.
//!
//! The view is pure: it reads BarState and returns an element tree. Workers
//! are reached only through the existing channels on BarState; nothing here
//! enumerates, reads a sensor or blocks. No panel opens a timer, so an idle
//! dock still presents zero frames.

use std::time::Duration;

use openotch_platform::audio::AudioCommand;
use openotch_platform::brightness::BrightnessCommand;
use openotch_platform::radios::RadioCommand;
use openotch_platform::taskbar::AppId;
use openotch_ui::icons;
use openotch_ui::rune::{Color, Drag, El, Phase, PointerPress, el, icon, row, text, text_input};
use openotch_ui::theme::{BarTokens, IslandTokens, Theme};
use openotch_ui::tokens;

use super::BarState;
use super::SearchAffordance;
use super::State as Visibility;
use super::dock_scale;
use super::flyout::{FlyoutKind, FlyoutState};
use super::geometry::{
    DockMetrics, DockSlot, IslandFrame, IslandMetrics, Rect, dock_edge, dock_hit_test,
    dock_overflow_margin, dock_peak_width, dock_span, island_layout,
};
use super::model::DockDrag;
pub(super) use super::panels::open_panel;
use super::panels::{PanelAlign, PanelHost};
use super::panels::{context_menu, jump_menu, preview};
use super::preview as hover_preview;
use super::state::Event;
use super::state::step as visibility_step;
use super::view::{activate, entry};
use tray::tray_row;

mod haze;
mod ios;
mod material;
mod tray;

/// Build the complete three-island view for the overlay canvas.
pub fn view(state: &BarState, bar: &BarTokens, native_material: bool) -> El {
    let _glass_scope = crate::glass::scope_glass_native(native_material);
    let mut root = el()
        .w_full()
        .h_full()
        .key("island-root")
        .on_key_preview(super::input::key_preview);
    if state.fixture_glass_blur > 0.0 {
        root = root.child(super::scenes::backdrop::fixture_wallpaper());
    }
    let display = display_rect(state);
    let slid = state.auto_hide && state.visibility == Visibility::Peek;
    if slid {
        return root.child(edge_trigger(display));
    }
    let island = dock_scale::island_tokens_for(state);
    let plate = IslandPlate::of(state.theme);
    let strip = Strip::of(&island, plate);
    let frame = frame_with(state, &island);
    // A display too narrow for the middle plate drops it entirely: there is no
    // app strip to paint, hit or hover, so no label, preview or drop feedback
    // may survive either. The bridge keeps the hover state across the gap.
    let middle_painted = frame.middle.width > 0.0;
    let right_edge = if frame.right.width > 0.0 {
        frame.right.right()
    } else {
        display.right()
    };
    let band_top = frame.left.y.min(frame.middle.y).min(frame.right.y);
    // The dock content sits in an origin container inside the hover band so
    // its absolute display-local coordinates stay unchanged while the band's
    // own bounds cover only the visible dock strip: plate top through the
    // bottom margin. The band paints nothing and takes no press or hit.
    let mut dock = el()
        .absolute(-frame.left.x, -band_top)
        .w(display.width)
        .h(display.height);
    let bridge = el()
        .absolute(frame.left.x, frame.middle.y)
        .w((right_edge - frame.left.x).max(0.0))
        .h(island.middle_height)
        .key("island-hover-band")
        .fill(tokens::HIT_TARGET_FILL)
        .hit();
    dock = dock.child(bridge).child(side_island(
        state,
        bar,
        &island,
        plate,
        native_material,
        frame.left,
        Kind::Left,
    ));
    if middle_painted {
        dock = dock.child(middle_island(
            state,
            bar,
            &island,
            plate,
            &strip,
            native_material,
            frame.middle,
        ));
    }
    if frame.right.width > 0.0 {
        dock = dock.child(side_island(
            state,
            bar,
            &island,
            plate,
            native_material,
            frame.right,
            Kind::Right,
        ));
    }
    let band = el()
        .absolute(frame.left.x, band_top)
        .w((right_edge - frame.left.x).max(0.0))
        .h((display.bottom() - band_top).max(0.0))
        .on_hover_change(|s: &mut BarState, inside, tx| {
            if hover_preview::bar_hover_change(s, inside, hover_preview::now_ms(tx.clock()))
                && !s.reduce_motion
            {
                tx.animated();
            }
        })
        .hover_delays(
            Duration::ZERO,
            super::view::auto_hide_leave_delay(state.theme),
        )
        .child(dock);
    root = root.child(band);
    if middle_painted {
        if let Some(label) = magnify_label(state, bar, &strip, frame.middle) {
            root = root.child(label);
        }
        if let Some(label) = drag_label(state, bar, frame.middle) {
            root = root.child(label);
        }
    }
    let panel_tokens = state.tokens().panel();
    if let Some(host) = panel_host(state, &frame, display) {
        if let Some(panel) = super::panels::panel(state, bar, &host) {
            root = root.child(panel);
        }
        if let Some(power) = super::power_menu::power_menu(state, bar, &panel_tokens, &host) {
            root = root.child(power);
        }
        if let Some(account) = super::panels::account_menu(state, bar, &panel_tokens, &host) {
            root = root.child(account);
        }
    }
    if let Some(menu_state) = state.menu.as_ref() {
        if let Some(menu) = jump_menu(state, bar, &panel_tokens, menu_state.x, frame.middle.y) {
            root = root.child(menu);
        }
        if let Some(menu) = context_menu(state, bar, &panel_tokens, menu_state.x, menu_state.y) {
            root = root.child(menu);
        }
    }
    if middle_painted
        && hover_preview::proxy_preview_allowed(state)
        && let Some((anchor_x, anchor_y)) = preview_anchor(state, &strip, frame.middle)
        && let Some(preview) = preview(state, bar, &panel_tokens, anchor_x, anchor_y)
    {
        root = root.child(preview);
    }
    if let Some(notice) = &state.notice {
        root = root.child(super::view::notice_banner(bar, notice));
    }
    root
}

/// Which side island is being built.
#[derive(Clone, Copy)]
enum Kind {
    Left,
    Right,
}

/// The display the three islands lay out on.
fn display_rect(state: &BarState) -> Rect {
    let width = if state.bar_width.is_finite() && state.bar_width > 0.0 {
        state.bar_width
    } else {
        tokens::BAR_WIDTH
    };
    let height = if state.bar_height.is_finite() && state.bar_height > 0.0 {
        state.bar_height
    } else {
        tokens::BAR_ISLAND_WINDOW_HEIGHT
    };
    Rect::new(0.0, 0.0, width, height)
}

/// The measured island metrics for this state and island value.
///
/// The Material layout has three bands: the full plates at or above
/// [`tokens::M3E_ISLAND_FULL_DISPLAY`], the narrow plates down to
/// [`tokens::M3E_ISLAND_NARROW_DISPLAY`], and below that the middle plate is
/// dropped so the two side plates keep one 12 pt gap. The Haze sheet mirrors
/// that with its own [`tokens::HAZE_ISLAND_FULL_DISPLAY`] and
/// [`tokens::HAZE_ISLAND_NARROW_DISPLAY`] thresholds, dropping the search
/// field and status symbols first. iOS keeps its measured widths at every size.
/// Whether the display is too narrow for the left plate's search affordance.
fn is_narrow(state: &BarState, plate: IslandPlate) -> bool {
    let display = display_rect(state);
    match plate {
        IslandPlate::Tonal => display.width < tokens::M3E_ISLAND_FULL_DISPLAY_OVERFLOW,
        IslandPlate::Sheet => display.width < tokens::HAZE_ISLAND_FULL_DISPLAY_OVERFLOW,
        IslandPlate::Glass => false,
    }
}

/// Width of one theme's right plate when the hidden-icons target is shown.
pub(super) fn right_overflow_width(plate: IslandPlate) -> f32 {
    match plate {
        IslandPlate::Glass => tokens::BAR_ISLAND_RIGHT_WIDTH_OVERFLOW,
        IslandPlate::Tonal => tokens::M3E_ISLAND_RIGHT_WIDTH_OVERFLOW,
        IslandPlate::Sheet => tokens::HAZE_ISLAND_RIGHT_WIDTH_OVERFLOW,
    }
}

/// Whether the display fits the full layout with the hidden-icons target.
///
/// The Material and Haze narrow thresholds already fold this in; the iOS plate
/// keeps its measured side widths at every size, so it falls back to the old
/// right width (and hides the chevron) on displays narrower than the three
/// full plates plus the app plate and margins.
fn overflow_right_fits(state: &BarState, plate: IslandPlate) -> bool {
    let display = display_rect(state);
    match plate {
        IslandPlate::Glass => display.width >= tokens::BAR_ISLAND_FULL_DISPLAY_OVERFLOW,
        IslandPlate::Tonal => display.width >= tokens::M3E_ISLAND_FULL_DISPLAY_OVERFLOW,
        IslandPlate::Sheet => display.width >= tokens::HAZE_ISLAND_FULL_DISPLAY_OVERFLOW,
    }
}

/// The search affordance this plate actually paints.
///
/// A narrow display drops the search affordance consistently: Field, Icon and
/// Hide all fall back to no search target, so the plate width and the element
/// tree always agree.
pub(super) fn effective_affordance(state: &BarState, plate: IslandPlate) -> SearchAffordance {
    if is_narrow(state, plate) {
        SearchAffordance::Hide
    } else {
        state.search_affordance
    }
}

/// The left plate width for one search affordance and theme token set.
///
/// Field uses the theme's measured left width, Icon shrinks to padding plus
/// two targets on the inner gap, and Hide keeps only Start and the padding, so
/// the centred middle plate recentres beside the narrower plate.
pub(super) fn left_width(affordance: SearchAffordance, island: &IslandTokens) -> f32 {
    let start = island.start_width;
    match affordance {
        SearchAffordance::Field => island.left_width,
        SearchAffordance::Icon => island.pad * 2.0 + start * 2.0 + island.gap,
        SearchAffordance::Hide => island.pad * 2.0 + start,
    }
}

pub(super) fn metrics(
    state: &BarState,
    island: &IslandTokens,
    plate: IslandPlate,
) -> IslandMetrics {
    let display = display_rect(state);
    let material = plate == IslandPlate::Tonal;
    let sheet = plate == IslandPlate::Sheet;
    let tiny = (material && display.width < tokens::M3E_ISLAND_NARROW_DISPLAY)
        || (sheet && display.width < tokens::HAZE_ISLAND_NARROW_DISPLAY);
    let narrow = is_narrow(state, plate);
    let affordance = effective_affordance(state, plate);
    let strip = Strip::of(island, plate);
    let order = state.apps.ordered().len();
    let tiles = order.max(1);
    let tile = strip.metrics.tile;
    let gap = strip.metrics.gap;
    let overflow = dock_overflow_margin(&strip.metrics);
    let desired = tiles as f32 * tile
        + tiles.saturating_sub(1) as f32 * gap
        + strip.pad * 2.0
        + overflow * 2.0;
    let left = left_width(affordance, island);
    let right = if !state.taskbar_tray {
        0.0
    } else if narrow || !state.is_primary {
        island.right_secondary_width
    } else if overflow_right_fits(state, plate) {
        right_overflow_width(plate)
    } else {
        island.right_width
    };
    let margin = state.edge_inset.max(island.margin);
    let available = middle_available(display, left, right, margin, island.space);
    let middle_width = if tiny {
        0.0
    } else if available <= island.middle_min {
        available
    } else {
        desired.clamp(island.middle_min, available)
    };
    IslandMetrics {
        left_width: left,
        middle_width,
        right_width: right,
        side_height: island.plate_height,
        middle_height: island.middle_height,
        margin,
        gap: island.space,
    }
}

/// Width left for the middle plate after the side plates, margins and gaps.
///
/// This mirrors [`island_layout`]: a hidden right plate leaves no phantom gap.
fn middle_available(
    display: Rect,
    left_width: f32,
    right_width: f32,
    margin: f32,
    gap: f32,
) -> f32 {
    let inner_left = display.x + margin + left_width + gap;
    let inner_right = if right_width > 0.0 {
        display.right() - margin - right_width - gap
    } else {
        display.right() - margin
    };
    (inner_right - inner_left).max(0.0)
}

/// The three laid-out island rectangles.
pub(super) fn frame(state: &BarState) -> IslandFrame {
    frame_with(state, &dock_scale::island_tokens_for(state))
}

/// The three laid-out island rectangles for an explicit island value.
///
/// The seam exists so a test can move one token and prove the frame follows it
/// instead of a hidden constant.
pub(super) fn frame_with(state: &BarState, island: &IslandTokens) -> IslandFrame {
    let plate = IslandPlate::of(state.theme);
    island_layout(display_rect(state), metrics(state, island, plate))
}

/// The three island surface painters.
///
/// One value per theme keeps the anatomy free of a theme match: the frame, the
/// strip and the panels read the same island tokens, and only the painter
/// changes. Every variant is constructed by the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum IslandPlate {
    /// The measured iOS glass plate.
    Glass,
    /// The flat Material tonal plate.
    Tonal,
    /// The Haze frosted-glass plate with its tint, rim, sheen and fallback.
    Sheet,
}

impl IslandPlate {
    /// The plate painter of one theme.
    pub(super) fn of(theme: Theme) -> Self {
        match theme {
            Theme::Material => Self::Tonal,
            Theme::Haze => Self::Sheet,
            Theme::Ios | Theme::Nthing => Self::Glass,
        }
    }

    /// The app-slot painter that belongs to this plate.
    fn slot(self) -> IslandSlot {
        match self {
            Self::Glass => IslandSlot::Artwork,
            Self::Tonal => IslandSlot::Indicator,
            Self::Sheet => IslandSlot::Sheet,
        }
    }

    /// The horizontal padding between the middle plate's edge and its slots.
    fn nav_pad(self, island: &IslandTokens) -> f32 {
        match self {
            Self::Glass | Self::Sheet => island.pad,
            Self::Tonal => tokens::M3E_NAV_PAD,
        }
    }
}

/// The three app-slot painters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum IslandSlot {
    /// The iOS magnifying artwork tile.
    Artwork,
    /// The Material static slot with its filled indicator.
    Indicator,
    /// The Haze sheet slot with untinted artwork, teal plate and accent underline.
    Sheet,
}

/// The middle strip's measured dock metrics and plate padding.
///
/// The strip is the one place that knows magnification exists: the iOS artwork
/// slot scales to the measured peak factor, while the Material indicator slot
/// passes a peak equal to the tile, which makes the warped ruler the identity
/// map.
#[derive(Clone, Copy)]
pub(super) struct Strip {
    /// The shared dock metrics the strip, its hit slots and the warp read.
    pub(super) metrics: DockMetrics,
    /// Horizontal padding inside the middle plate.
    pub(super) pad: f32,
    /// Height of the strip element, and the hit band its slots own.
    pub(super) height: f32,
    /// Which slot painter the strip calls.
    pub(super) slot: IslandSlot,
}

impl Strip {
    /// The strip metrics for one island value and plate painter.
    fn of(island: &IslandTokens, plate: IslandPlate) -> Self {
        let tile = island.slot;
        let slot = plate.slot();
        let peak = match slot {
            IslandSlot::Artwork => tile * tokens::BAR_ISLAND_PEAK_FACTOR,
            IslandSlot::Indicator | IslandSlot::Sheet => tile,
        };
        Self {
            metrics: DockMetrics {
                tile,
                artwork: island.icon,
                artwork_radius: island.icon * tokens::BAR_DOCK_ARTWORK_RADIUS_FACTOR,
                gap: island.app_gap,
                pad: 0.0,
                side_pad: 0.0,
                floor_height: island.slot_height,
                floor_radius: island.plate_radius,
                separator_width: 0.0,
                separator_height: 0.0,
                separator_extra: 0.0,
                dot_width: island.dot,
                dot_height: island.dot,
                dot_offset: 0.0,
                peak,
                influence: tile * tokens::BAR_ISLAND_INFLUENCE_FACTOR,
            },
            pad: plate.nav_pad(island),
            height: match slot {
                IslandSlot::Artwork => tokens::BAR_ISLAND_STRIP_HEIGHT,
                IslandSlot::Indicator | IslandSlot::Sheet => island.middle_height,
            },
            slot,
        }
    }
}

/// The middle strip for the current state.
pub(super) fn strip_of(state: &BarState) -> Strip {
    Strip::of(
        &dock_scale::island_tokens_for(state),
        IslandPlate::of(state.theme),
    )
}

/// How one Material nav slot draws its icon.
///
/// A real app icon is never tinted, so its artwork is drawn exactly as the
/// platform extracted it. Only the neutral fallback glyph takes a token ink.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum SlotIcon {
    /// The app's own extracted artwork.
    Artwork,
    /// The neutral glyph for an app with no extracted icon, in this ink.
    Fallback(Color),
}

/// The icon an app gets in its Material slot.
///
/// The on-primary-container role is the foreground fallback ink, so the filled
/// indicator's ink is used where the design intends it without tinting a real
/// icon. A background app keeps the secondary ink on the plate.
pub(super) fn slot_icon(
    state: &BarState,
    island: &IslandTokens,
    bar: &BarTokens,
    id: &AppId,
    foreground: bool,
) -> SlotIcon {
    if state.has_app_icon(id) {
        return SlotIcon::Artwork;
    }
    SlotIcon::Fallback(if foreground {
        island.indicator_ink
    } else {
        bar.text_secondary
    })
}

/// The edge trigger left by the auto-hidden dock.
///
/// The trigger sits on the display's own bottom edge, which is the live 540 pt
/// overlay or the whole headless display at another scale; it must never use
/// the live overlay token as an absolute placement.
fn edge_trigger(display: Rect) -> El {
    row()
        .key("island-edge")
        .w_full()
        .h(tokens::BAR_ISLAND_MARGIN)
        .absolute(
            0.0,
            (display.bottom() - tokens::BAR_ISLAND_MARGIN).max(display.y),
        )
        .fill(tokens::HIT_TARGET_FILL)
        .hit()
        .role("button")
        .label_static("Show taskbar")
        .focusable(true)
        .on_hover_change(|s: &mut BarState, inside, tx| {
            if !inside {
                return;
            }
            let (next, effects) = visibility_step(s.visibility, Event::Hover(true), true);
            if effects.changed {
                s.visibility = next;
                if !s.reduce_motion {
                    tx.animated();
                }
            }
        })
        .on_press(|s: &mut BarState| {
            let (next, effects) = visibility_step(s.visibility, Event::Show, true);
            if effects.changed {
                s.visibility = next;
            }
        })
}

/// What a press on an empty part of the plate does.
#[derive(Clone, Copy)]
pub(super) enum PlatePress {
    /// Close the open popover, the iOS plate's measured behaviour.
    Close,
    /// Open Start, the Material left plate's behaviour.
    Start,
}

/// One painted island plate at a display-local rectangle.
///
/// The shared frame and hit region stay here; the surface is the theme's
/// painter. iOS keeps its measured glass plate, Material paints the flat tonal
/// plate and never asks for a native material, and Haze paints the frosted
/// glass recipe with the window's native capability and fixture blur.
#[allow(clippy::too_many_arguments)]
fn plate(
    island: &IslandTokens,
    plate: IslandPlate,
    native_material: bool,
    rect: Rect,
    key: &'static str,
    action: PlatePress,
    native_glass: bool,
    fixture_blur: f32,
) -> El {
    match plate {
        IslandPlate::Glass => ios::plate(island, native_material, rect, key),
        IslandPlate::Tonal => material::plate(island, rect, key, action),
        IslandPlate::Sheet => haze::plate(island, native_glass, fixture_blur, rect, key, action),
    }
}

/// The left and right islands.
fn side_island(
    state: &BarState,
    bar: &BarTokens,
    island: &IslandTokens,
    painter: IslandPlate,
    native_material: bool,
    rect: Rect,
    kind: Kind,
) -> El {
    let action = match (painter, kind) {
        (IslandPlate::Tonal | IslandPlate::Sheet, Kind::Left) => PlatePress::Start,
        (IslandPlate::Glass, _) | (IslandPlate::Tonal | IslandPlate::Sheet, Kind::Right) => {
            PlatePress::Close
        }
    };
    let mut body = plate(
        island,
        painter,
        native_material,
        rect,
        match kind {
            Kind::Left => "island-left",
            Kind::Right => "island-right",
        },
        action,
        state.native_glass_available(),
        state.fixture_glass(),
    )
    .justify_center()
    .items_center();
    let affordance = effective_affordance(state, painter);
    match (kind, painter) {
        (Kind::Left, IslandPlate::Glass) => {
            let anchor = rect;
            body = body
                .px(island.pad)
                .child(start_target(state, bar, island, anchor));
            match affordance {
                SearchAffordance::Field => {
                    body = body.child(search_target(state, bar, island));
                }
                SearchAffordance::Icon => {
                    body = body.child(search_icon_target(bar, island));
                }
                SearchAffordance::Hide => {}
            }
        }
        (Kind::Left, IslandPlate::Tonal) => {
            let anchor = rect;
            let mut left = body
                .px(island.pad)
                .child(material::start(state, bar, island, anchor));
            // A narrow display drops the affordance entirely, so Start stands
            // alone and the search lives in the Start panel instead.
            match affordance {
                SearchAffordance::Field => {
                    left = left.child(material::search(state, bar, island));
                }
                SearchAffordance::Icon => {
                    left = left.child(material::search_icon(bar, island));
                }
                SearchAffordance::Hide => {}
            }
            body = left;
        }
        (Kind::Right, IslandPlate::Glass) => {
            body = body
                .px(island.pad)
                .child(tray_row(state, bar, island, rect));
        }
        (Kind::Right, IslandPlate::Tonal) => {
            body = body
                .px(island.pad)
                .child(material::tray(state, bar, island, rect));
        }
        (Kind::Left, IslandPlate::Sheet) => {
            let anchor = rect;
            let mut left = body
                .px(island.pad)
                .child(haze::start(state, bar, island, anchor));
            // A narrow display drops the affordance entirely, so Start stands
            // alone and the search lives in the Start panel instead.
            match affordance {
                SearchAffordance::Field => {
                    left = left.child(haze::search(state, bar, island));
                }
                SearchAffordance::Icon => {
                    left = left.child(haze::search_icon(bar, island));
                }
                SearchAffordance::Hide => {}
            }
            body = left;
        }
        (Kind::Right, IslandPlate::Sheet) => {
            body = body
                .px(island.pad)
                .child(haze::tray(state, bar, island, rect));
        }
    }
    body
}

/// The Start logo target: opens Openotch's own Start panel.
///
/// The logo is a bare mark on the plate at rest; a hover or press fill is the
/// only chrome, so it never reads as a permanently pressed button.
fn start_target(state: &BarState, bar: &BarTokens, island: &IslandTokens, anchor: Rect) -> El {
    let open = matches!(state.flyout, FlyoutState::Start { .. });
    el().size(island.start_width, island.start_width)
        .key("island-start")
        .radius(island.slot_radius)
        .fill(if open { bar.hover } else { tokens::TRANSPARENT })
        .center()
        .hit()
        .role("button")
        .label_static("Start")
        .help("Open Start")
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press_tx(move |s: &mut BarState, tx| {
            open_panel(s, FlyoutKind::Start, anchor);
            tx.focus_when_shown("start-search-field", false);
        })
        .child(icon(&icons::WINDOWS, tokens::BAR_ISLAND_LOGO).color(bar.text))
}

/// The island search field: a real single-line input in a pill.
///
/// Submitting (or pressing) the field routes through `open_search_entry` with
/// the typed seed; the typed engine decides Windows Search or HyperSearch.
fn search_target(state: &BarState, bar: &BarTokens, island: &IslandTokens) -> El {
    let field_width =
        (island.left_width - island.pad * 2.0 - island.start_width - island.gap).max(0.0);
    let (label, accessible) = super::view::search_entry_labels(state);
    row()
        .key("island-search")
        .w(field_width)
        .h(island.slot)
        .ml(island.gap)
        .radius(island.slot / 2.0)
        .fill(bar.segment)
        .px(island.pad)
        .gap(island.gap)
        .items_center()
        .hit()
        .role("button")
        .label(accessible)
        .help(label)
        .on_press(|s: &mut BarState| {
            let seed = s.search_text.clone();
            s.open_search_entry(Some(seed));
        })
        .child(
            icon(&icons::SEARCH, tokens::BAR_ISLAND_ICON)
                .key("island-search-icon")
                .color(bar.text_secondary),
        )
        .child(super::view::search_field_press_launch(
            text_input(&state.search_edit, bar.label_text)
                .key("island-search-input")
                .grow(1.0)
                .min_w(0.0)
                .single_line()
                .placeholder("Search apps", bar.text_secondary)
                .label_static("Search apps")
                .on_edit(|s: &mut BarState| &mut s.search_edit)
                .on_input_change(|s: &mut BarState, _tx| s.sync_search_text())
                .on_submit(move |s: &mut BarState, _tx| {
                    let seed = s.search_text.clone();
                    s.open_search_entry(Some(seed));
                }),
        ))
}

/// The compact glass search target: one 40 pt tile routing an empty seed.
fn search_icon_target(bar: &BarTokens, island: &IslandTokens) -> El {
    el().size(island.start_width, island.start_width)
        .key("island-search")
        .ml(island.gap)
        .radius(island.slot_radius)
        .fill(tokens::TRANSPARENT)
        .center()
        .hit()
        .role("button")
        .label_static("Search")
        .help("Search")
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(|s: &mut BarState| {
            s.open_search_entry(None);
        })
        .child(icon(&icons::SEARCH, tokens::BAR_ISLAND_LOGO).color(bar.text))
}

/// The host a panel anchors to for the open flyout kind.
///
/// The left island uses its 40 pt Start target as the Start anchor and the
/// search field's left edge for Spotlight; the right and middle plates anchor
/// their own bodies. Start keeps zero inset so its measured left edge does not
/// move while Spotlight lands on the real field.
fn panel_host(state: &BarState, frame: &IslandFrame, display: Rect) -> Option<PanelHost> {
    let kind = state.flyout.kind()?;
    let mut anchor = match kind {
        FlyoutKind::QuickSettings | FlyoutKind::Notifications | FlyoutKind::Calendar => frame.right,
        FlyoutKind::Overflow => frame.middle,
        FlyoutKind::TrayOverflow => state.flyout.anchor().unwrap_or(frame.right),
        FlyoutKind::Start | FlyoutKind::Spotlight | FlyoutKind::Clipboard => frame.left,
    };
    if kind == FlyoutKind::QuickSettings
        && let Some(card) = state.tokens().panel().quick.card
    {
        // The compact control card floats its authored margin above the tray
        // island instead of the shared panel anchor gap.
        anchor.y -= (card.float_margin - tokens::BAR_PANEL_ANCHOR_GAP).max(0.0);
    }
    let inset_x = if kind == FlyoutKind::Spotlight {
        search_field_left(anchor, &dock_scale::island_tokens_for(state)) - anchor.x
    } else {
        0.0
    };
    let align = match kind {
        FlyoutKind::QuickSettings
        | FlyoutKind::Notifications
        | FlyoutKind::Calendar
        | FlyoutKind::TrayOverflow => PanelAlign::Trailing,
        FlyoutKind::Start
        | FlyoutKind::Spotlight
        | FlyoutKind::Overflow
        | FlyoutKind::Clipboard => PanelAlign::Center,
    };
    Some(PanelHost {
        display,
        anchor,
        inset_x,
        align,
    })
}

/// The search field's left edge inside the left island.
///
/// iOS places its field after the 40 pt Start target; Material after its 48 pt
/// target on the 8 pt Start-to-field gap, so the Search panel lands on the real
/// field in either theme.
fn search_field_left(island: Rect, tokens: &IslandTokens) -> f32 {
    island.x + tokens.pad + tokens.start_width + tokens.gap
}

/// The display-local hover target rectangle for one visible island app slot.
///
/// The centre x follows the slot's resting position in the middle strip and
/// the top edge is the plate top (or the iOS magnify label top when the preview
/// carries a caret), so the pure layout anchors the popup above the hovered app
/// target and clamps it to the display.
#[must_use]
pub fn preview_target_rect(
    state: &BarState,
    middle: Rect,
    index: usize,
    visible_len: usize,
) -> Option<Rect> {
    let island = dock_scale::island_tokens_for(state);
    let strip = Strip::of(&island, IslandPlate::of(state.theme));
    let capacity = app_capacity(&strip, middle.width);
    let (visible, _) = split_order(state.apps.ordered(), capacity);
    let slot = visible.iter().position(|&candidate| candidate == index)?;
    let centre = middle_slot_center(state, middle, slot, visible_len.max(visible.len()));
    let preview = state.tokens().panel().preview;
    let anchor_y = if preview.caret && strip.slot == IslandSlot::Artwork {
        middle_peak_artwork_top(&strip, middle)
            - tokens::BAR_PANEL_ANCHOR_GAP
            - tokens::BAR_DOCK_LABEL_HEIGHT
    } else {
        middle.y
    };
    let width = strip.metrics.tile;
    Some(Rect::new(
        centre - width * 0.5,
        anchor_y,
        width,
        middle.height.max(strip.height),
    ))
}

/// The preview's display-coordinate anchor centre and bottom edge.
fn preview_anchor(state: &BarState, strip: &Strip, middle: Rect) -> Option<(f32, f32)> {
    let index = super::view::hovered_app_index(state)?;
    let _ = entry(state, index)?;
    let preview = state.tokens().panel().preview;
    // Anchor on the hovered tile's painted centre, not the display centre.
    let capacity = app_capacity(strip, middle.width);
    let (visible, overflow) = split_order(state.apps.ordered(), capacity);
    let slot = visible.iter().position(|&candidate| candidate == index);
    let centre = middle_peak_center(state, strip, middle).unwrap_or_else(|| {
        slot.map_or(middle.center_x(), |slot| {
            middle_strip_origin(strip, middle, visible.len(), capacity, !overflow.is_empty())
                + middle_slot_pointer(state, slot, visible.len())
        })
    });
    // The iOS label sits 8 pt above the magnified artwork and the preview stacks
    // above the label; the flat Material and Haze sheet cards sit on the plate
    // top (Haze has no magnified label; the sheet preview tuning lands in H2).
    let anchor_y = if preview.caret && strip.slot == IslandSlot::Artwork {
        middle_peak_artwork_top(strip, middle)
            - tokens::BAR_PANEL_ANCHOR_GAP
            - tokens::BAR_DOCK_LABEL_HEIGHT
    } else {
        middle.y
    };
    Some((centre, anchor_y))
}

/// The strip-local pointer x for the centre of one visible slot.
///
/// `pointer_x` is measured inside the strip element, which is the resting run
/// plus the magnification margin on both sides, so a slot's centre carries that
/// margin. The warp is odd about the pointer, so a tile whose resting centre is
/// under the pointer paints back on that same centre.
pub(super) fn middle_slot_pointer(state: &BarState, index: usize, visible_len: usize) -> f32 {
    let strip = strip_of(state);
    let metrics = &strip.metrics;
    let margin = dock_overflow_margin(metrics);
    let slot = index.min(visible_len.saturating_sub(1));
    margin + slot as f32 * (metrics.tile + metrics.gap) + metrics.tile / 2.0
}

/// The display-local x of one visible slot's resting centre.
///
/// The strip is centred inside the island's padded content box and a slot's
/// centre carries the magnification margin, so this is exactly the coordinate a
/// pointer would need to sit on that slot with no warp applied. A popover
/// anchored here lands on the icon rather than on the island's centre.
pub(super) fn middle_slot_center(
    state: &BarState,
    middle: Rect,
    index: usize,
    visible_len: usize,
) -> f32 {
    let island = dock_scale::island_tokens_for(state);
    let strip = Strip::of(&island, IslandPlate::of(state.theme));
    let capacity = app_capacity(&strip, middle.width);
    let overflow = state.apps.ordered().len() > capacity;
    middle_strip_origin(&strip, middle, visible_len, capacity, overflow)
        + middle_slot_pointer(state, index, visible_len)
}

/// The visible slot under a strip-local pointer, with its painted centre.
pub(super) fn middle_pointer_slot(
    strip: &Strip,
    pointer_x: f32,
    visible_len: usize,
) -> Option<(usize, f32)> {
    let metrics = &strip.metrics;
    let margin = dock_overflow_margin(metrics);
    let content = pointer_x - margin;
    let mut rest = 0.0;
    for slot in 0..visible_len {
        let left = dock_edge(metrics, rest, content);
        let width = dock_span(rest - content, rest + metrics.tile - content, metrics);
        if content >= left && content < left + width {
            return Some((slot, left + width / 2.0 + margin));
        }
        rest += metrics.tile + metrics.gap;
    }
    None
}

/// The island-local x of the painted peak's centre, when the pointer is on the strip.
fn middle_peak_center(state: &BarState, strip: &Strip, middle: Rect) -> Option<f32> {
    // Reduced motion paints the strip at rest, so there is no peak to anchor to.
    if state.reduce_motion {
        return None;
    }
    let pointer = state.pointer_x?;
    let capacity = app_capacity(strip, middle.width);
    let (visible, overflow) = split_order(state.apps.ordered(), capacity);
    if visible.is_empty() {
        return None;
    }
    let (_, centre) = middle_pointer_slot(strip, pointer, visible.len())?;
    Some(middle_strip_origin(strip, middle, visible.len(), capacity, !overflow.is_empty()) + centre)
}

/// The island-local y of the top of the magnified artwork.
///
/// The tile is centred in the plate and the artwork is centred in the tile, so
/// the scaled artwork top is the plate centre minus half the scaled artwork.
fn middle_peak_artwork_top(strip: &Strip, middle: Rect) -> f32 {
    let metrics = &strip.metrics;
    let painted = dock_peak_width(metrics);
    let scale = if metrics.tile > 0.0 {
        painted / metrics.tile
    } else {
        1.0
    };
    middle.center_y() - metrics.artwork * scale * 0.5
}

/// The island-local x of the strip's left edge.
///
/// The iOS run centres its measured warped band, whose overflow tile sits
/// outside the hit strip. The Material grid centres every painted slot,
/// including the overflow slot, so its padding stays symmetric.
fn middle_strip_origin(
    strip: &Strip,
    middle: Rect,
    visible_len: usize,
    capacity: usize,
    overflow: bool,
) -> f32 {
    let metrics = &strip.metrics;
    let margin = dock_overflow_margin(metrics);
    let painted = if visible_len > capacity {
        capacity.saturating_sub(1).max(1)
    } else {
        visible_len
    };
    let rest = painted as f32 * metrics.tile + painted.saturating_sub(1) as f32 * metrics.gap;
    let mut band = rest + margin * 2.0;
    if strip.slot != IslandSlot::Artwork && overflow {
        band += metrics.gap + metrics.tile;
    }
    let inner = (middle.width - strip.pad * 2.0).max(0.0);
    middle.x + strip.pad + (inner - band) / 2.0
}

/// The app name above the magnified peak tile while the pointer is over the strip.
///
/// The Material indicator slot has no magnified peak, so it never shows the
/// name label; the preview still anchors on its hovered slot.
fn magnify_label(state: &BarState, bar: &BarTokens, strip: &Strip, middle: Rect) -> Option<El> {
    if strip.slot != IslandSlot::Artwork {
        return None;
    }
    let pointer = state.pointer_x?;
    if state.reduce_motion || state.drag.is_some() || state.flyout.is_open() || state.menu.is_some()
    {
        return None;
    }
    let capacity = app_capacity(strip, middle.width);
    let (visible, _) = split_order(state.apps.ordered(), capacity);
    if visible.is_empty() {
        return None;
    }
    let (slot, _) = middle_pointer_slot(strip, pointer, visible.len())?;
    let index = *visible.get(slot)?;
    let app = entry(state, index)?;
    let width = tokens::BAR_DOCK_LABEL_WIDTH;
    let centre = middle_peak_center(state, strip, middle)?;
    let x = (centre - width / 2.0).clamp(0.0, (state.bar_width.max(width) - width).max(0.0));
    // Sit 8 pt above the magnified artwork, not above the plate: the preview's
    // caret then points at this label's centre with no overlap.
    let y = middle_peak_artwork_top(strip, middle)
        - tokens::BAR_PANEL_ANCHOR_GAP
        - tokens::BAR_DOCK_LABEL_HEIGHT;
    Some(
        el().absolute(x, y)
            .w(width)
            .h(tokens::BAR_DOCK_LABEL_HEIGHT)
            .key("island-magnify-label")
            .center()
            .child(
                text(app.name.clone())
                    .font(tokens::BAR_DOCK_LABEL_TEXT)
                    .color(bar.text_secondary)
                    .truncate(),
            ),
    )
}

/// The middle app island.
fn middle_island(
    state: &BarState,
    bar: &BarTokens,
    island: &IslandTokens,
    painter: IslandPlate,
    strip: &Strip,
    native_material: bool,
    rect: Rect,
) -> El {
    let body = plate(
        island,
        painter,
        native_material,
        rect,
        "island-middle",
        PlatePress::Close,
        state.native_glass_available(),
        state.fixture_glass(),
    )
    .px(strip.pad)
    .justify_center()
    .items_center();
    let order = state.apps.ordered();
    if order.is_empty() {
        return body.child(
            text(super::view::roster_note(state))
                .font(bar.label_text)
                .color(bar.text_secondary)
                .truncate(),
        );
    }
    let capacity = app_capacity(strip, rect.width);
    let (visible, overflow) = split_order(order, capacity);
    let apps = app_strip(
        state,
        bar,
        island,
        strip,
        rect,
        &visible,
        !overflow.is_empty(),
    );
    body.child(apps)
}

/// The reorder feedback above the app island while a drag is in flight.
fn drag_label(state: &BarState, bar: &BarTokens, middle: Rect) -> Option<El> {
    let drag = state.drag.as_ref()?;
    let width = tokens::BAR_DOCK_LABEL_WIDTH;
    let x =
        (middle.center_x() - width / 2.0).clamp(0.0, (state.bar_width.max(width) - width).max(0.0));
    let y = (middle.y - tokens::BAR_PANEL_ANCHOR_GAP - tokens::BAR_DOCK_LABEL_HEIGHT).max(0.0);
    Some(
        el().absolute(x, y)
            .w(width)
            .h(tokens::BAR_DOCK_LABEL_HEIGHT)
            .center()
            .child(
                text(format!(
                    "Move {} {} -> {}",
                    app_name(state, &drag.app),
                    drag.from,
                    drag.target
                ))
                .key("island-drag-label")
                .font(tokens::BAR_DOCK_LABEL_TEXT)
                .color(bar.text)
                .truncate(),
            ),
    )
}

/// The visible app tiles and the overflow count.
fn split_order(order: Vec<usize>, capacity: usize) -> (Vec<usize>, Vec<usize>) {
    if order.len() <= capacity {
        return (order, Vec::new());
    }
    let visible = capacity.saturating_sub(1);
    let overflow = order[visible..].to_vec();
    (order[..visible].to_vec(), overflow)
}

/// Float slack so an exact-fit roster keeps every tile instead of spilling
/// one into the overflow tile on rounding error.
const CAPACITY_EPSILON: f32 = 0.001;

/// How many tiles fit in the middle island after the magnification margin.
///
/// Capacity follows the physical middle-plate width only: there is no fixed
/// app-count or width ceiling, so a wide display shows the whole roster.
fn app_capacity(strip: &Strip, width: f32) -> usize {
    let metrics = &strip.metrics;
    let margin = dock_overflow_margin(metrics);
    let inner = (width - strip.pad * 2.0 - margin * 2.0 + metrics.gap).max(0.0);
    let pitch = metrics.tile + metrics.gap;
    if pitch <= 0.0 {
        return 1;
    }
    let slots = (inner / pitch + CAPACITY_EPSILON).floor();
    if !slots.is_finite() || slots < 1.0 {
        1
    } else {
        slots as usize
    }
}

/// The visible and overflow app indices for a middle plate of the given width.
pub(crate) fn island_split(state: &BarState, width: f32) -> (Vec<usize>, Vec<usize>) {
    let island = dock_scale::island_tokens_for(state);
    let strip = Strip::of(&island, IslandPlate::of(state.theme));
    let capacity = app_capacity(&strip, width);
    split_order(state.apps.ordered(), capacity)
}

/// The app strip: one hit region, paint-only tiles.
fn app_strip(
    state: &BarState,
    bar: &BarTokens,
    island: &IslandTokens,
    strip: &Strip,
    middle: Rect,
    visible: &[usize],
    overflow: bool,
) -> El {
    let metrics = strip.metrics;
    let tile = metrics.tile;
    let gap = metrics.gap;
    let rest_width = visible.len() as f32 * tile + visible.len().saturating_sub(1) as f32 * gap;
    let margin = dock_overflow_margin(&metrics);
    // The Material grid owns every painted slot, so its strip (and its hit
    // band) includes the overflow slot and stays symmetric in the plate. The
    // iOS run keeps its measured band: its overflow tile sits beside it.
    let overflow_extra = if overflow && strip.slot != IslandSlot::Artwork {
        gap + tile
    } else {
        0.0
    };
    let strip_width = rest_width + margin * 2.0 + overflow_extra;
    let strip_height = strip.height;
    let pointer = if state.reduce_motion {
        None
    } else {
        state.pointer_x
    };
    let warp = pointer.map(|x| x - margin).filter(|_| !visible.is_empty());
    let width_of = |left: f32, width: f32| match warp {
        Some(center) => dock_span(left - center, left + width - center, &metrics),
        None => width,
    };
    let edge = |rest: f32| match warp {
        Some(center) => dock_edge(&metrics, rest, center),
        None => rest,
    };

    // The iOS tile is a square shorter than the plate, so it centres on the
    // plate; the Material slot fills the strip, where centre equals end.
    let mut tiles = row().h(strip_height).items_center();
    let mut slots: Vec<DockSlot<usize>> = Vec::with_capacity(visible.len());
    let mut rest = 0.0;
    let mut total = 0.0;
    for (slot, &index) in visible.iter().enumerate() {
        let width = width_of(rest, tile);
        if let Some(app) = entry(state, index) {
            // One dispatch per slot: the painter is chosen once for the whole
            // strip, so the hit spans, drag and press never see a theme match.
            let tile_el = match strip.slot {
                IslandSlot::Artwork => {
                    ios::app_tile(state, bar, island, &metrics, slot, index, app, width)
                }
                IslandSlot::Indicator => {
                    material::slot(state, bar, island, &metrics, slot, index, app, width)
                }
                IslandSlot::Sheet => {
                    haze::slot(state, bar, island, &metrics, slot, index, app, width)
                }
            };
            tiles = tiles.child(tile_el);
        }
        let left = edge(rest);
        slots.push(DockSlot {
            app: Some(index),
            left,
            right: left + width,
        });
        total += width;
        rest += tile;
        if rest < visible.len() as f32 * (tile + gap) - gap {
            let gap_width = width_of(rest, gap);
            tiles = tiles.child(el().w(gap_width).h(0.0));
            total += gap_width;
            rest += gap;
        }
    }
    if overflow {
        let gap_width = width_of(rest, gap);
        tiles = tiles.child(el().w(gap_width).h(0.0));
        total += gap_width;
        rest += gap;
        let width = width_of(rest, tile);
        tiles = tiles.child(overflow_tile(state, bar, island, strip, width));
        total += width;
    }

    let row_x = margin + edge(0.0);
    let row_width = total;
    let content = el()
        .absolute(row_x, 0.0)
        .w(row_width)
        .h(strip_height)
        .child(tiles.w(row_width));
    let hover_slots = slots.clone();
    let press_slots = slots.clone();
    let secondary_slots = slots.clone();
    let drag_slots = slots;
    let visible_slots = visible.to_vec();
    let hover_len = visible.len();
    let hover_middle = middle;
    let hover_metrics = metrics;
    let press_metrics = metrics;
    let drag_metrics = metrics;
    let slot_count = visible_slots.len();
    let hit = el()
        .absolute(0.0, 0.0)
        .w(strip_width)
        .h(strip_height)
        .key("island-apps")
        .hit()
        .role("toolbar")
        .label_static("Running apps")
        .focusable(true)
        .on_pointer_move_local(move |s: &mut BarState, pointer, tx| {
            s.pointer_x = Some(pointer.x);
            let next = dock_hit_test(pointer.x - margin, &hover_metrics, &hover_slots);
            s.hovered = next;
            let now = hover_preview::now_ms(tx.clock());
            let target = next.and_then(|index| {
                let app = entry(s, index)?;
                let rect = preview_target_rect(s, hover_middle, index, hover_len)?;
                Some((app.id.clone(), app.running, rect))
            });
            if let Some((app, running, rect)) = target {
                let _ = hover_preview::hover_app(s, &app, rect, running, now);
            } else {
                let _ = hover_preview::leave_all(s, now);
            }
            tx.animated();
        })
        .on_hover_change(move |s: &mut BarState, inside, tx| {
            if !inside {
                s.pointer_x = None;
                s.hovered = None;
                let _ = hover_preview::leave_all(s, hover_preview::now_ms(tx.clock()));
                tx.animated();
            }
        })
        .on_press_tx(move |s: &mut BarState, tx| {
            let x = tx.press_point().map(|press| press.x).or(s.pointer_x);
            let Some(x) = x else {
                return;
            };
            let Some(index) = dock_hit_test(x - margin, &press_metrics, &press_slots) else {
                return;
            };
            let Some((app, hwnd)) = entry(s, index).map(|app| {
                (
                    app.id.clone(),
                    app.windows.first().map_or(0, |window| window.hwnd),
                )
            }) else {
                return;
            };
            let _ = hover_preview::click_app(s);
            activate(s, app, hwnd);
        })
        .on_secondary_press_local(move |s: &mut BarState, press, _tx| {
            let Some(index) = dock_hit_test(press.x - margin, &press_metrics, &secondary_slots)
            else {
                return;
            };
            let Some(app) = entry(s, index).map(|app| app.id.clone()) else {
                return;
            };
            open_jump(s, app, press.window());
        });

    el().w(strip_width)
        .h(strip_height)
        .key("island-apps-strip")
        .claims_drag_axis(true)
        .on_drag(move |s: &mut BarState, drag: &mut Drag, tx| {
            let over =
                dock_hit_test(drag.x - margin, &drag_metrics, &drag_slots).and_then(|index| {
                    visible_slots
                        .iter()
                        .position(|&candidate| candidate == index)
                });
            match drag.phase {
                Phase::Down => {
                    if let Some(from) = over
                        && let Some(app) = entry(s, visible_slots[from])
                    {
                        s.drag = Some(DockDrag {
                            app: app.id.clone(),
                            from,
                            target: from,
                        });
                    }
                }
                Phase::Move => {
                    if let Some(active) = s.drag.as_mut() {
                        let pitch = drag_metrics.tile + drag_metrics.gap;
                        let steps = if pitch > 0.0 && drag.dx.abs() >= tokens::BAR_DRAG_THRESHOLD {
                            (drag.dx / pitch).round() as i32
                        } else {
                            0
                        };
                        active.target = (active.from as i32 + steps)
                            .clamp(0, slot_count.saturating_sub(1) as i32)
                            as usize;
                        tx.animated();
                    }
                }
                Phase::Up => {
                    if let Some(active) = s.drag.take()
                        && active.target != active.from
                        && !drag.cancelled()
                    {
                        s.apps.reorder(active.from, active.target);
                    }
                }
            }
        })
        .child(content)
        .child(hit)
}

/// The overflow tile that opens the rest of a long roster.
///
/// iOS scales its three measured dots with the magnified slot; Material draws
/// the 24 pt MORE mark in a static 56 x 52 pt slot with no running dot.
fn overflow_tile(
    state: &BarState,
    bar: &BarTokens,
    island: &IslandTokens,
    strip: &Strip,
    width: f32,
) -> El {
    let open = matches!(state.flyout, FlyoutState::Overflow { .. });
    let scale = if tokens::BAR_ISLAND_TILE > 0.0 {
        width / tokens::BAR_ISLAND_TILE
    } else {
        1.0
    };
    let (mark, radius, hover) = match strip.slot {
        IslandSlot::Artwork => {
            let dot = tokens::BAR_ISLAND_OVERFLOW_DOT * scale;
            let ink = if open { bar.accent } else { bar.text_secondary };
            let mut dots = row()
                .gap(tokens::BAR_ISLAND_OVERFLOW_GAP * scale)
                .items_center();
            for _ in 0..3 {
                dots = dots.child(el().size(dot, dot).radius(dot / 2.0).fill(ink));
            }
            (dots, tokens::BAR_ISLAND_TILE_RADIUS * scale, bar.hover)
        }
        IslandSlot::Indicator => (
            material::overflow(bar),
            island.slot_radius,
            island.state_hover,
        ),
        IslandSlot::Sheet => (haze::overflow(bar), island.slot_radius, island.state_hover),
    };
    el().w(width)
        .h(island.slot_height)
        .key("island-overflow")
        .radius(radius)
        .center()
        .hit()
        .role("button")
        .label_static("More apps")
        .help("More apps")
        .focusable(true)
        .hover(hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut BarState| {
            let anchor = frame(s).middle;
            open_panel(s, FlyoutKind::Overflow, anchor);
        })
        .child(mark)
}

/// Open the app menu at the press point.
fn open_jump(state: &mut BarState, app: AppId, press: PointerPress) {
    let _ = state.open_app_menu(app, press.x, press.y);
}

/// The app's name from the current roster.
fn app_name(state: &BarState, id: &AppId) -> String {
    state
        .apps
        .snapshot
        .apps
        .iter()
        .find(|app| &app.id == id)
        .map_or_else(|| String::from("app"), |app| app.name.clone())
}

/// Ask the radio worker to change one radio.
pub(super) fn request_radio(state: &mut BarState, command: RadioCommand) {
    match &state.tray.radios_tx {
        Some(tx) => {
            if tx.send(command).is_err() {
                state.notice = Some(String::from("The radio worker has stopped"));
            }
        }
        None => state.notice = Some(String::from("Radio control is unavailable in this run")),
    }
}

/// Ask the Wi-Fi worker to run one command.
///
/// Returns whether the command reached the worker; a missing or stopped worker
/// records its honest notice and the caller must not show optimistic progress.
pub(super) fn request_wifi(
    state: &mut BarState,
    mut command: openotch_platform::wifi::WifiCommand,
) -> bool {
    match &state.tray.wifi_tx {
        Some(tx) => {
            if let Err(error) = tx.send(command) {
                let mut command = error.0;
                command.wipe_secret();
                state.tray.wifi = openotch_platform::wifi::WifiSnapshot::unavailable(
                    "The Wi-Fi worker has stopped",
                );
                state.notice = Some(String::from("The Wi-Fi worker has stopped"));
                false
            } else {
                true
            }
        }
        None => {
            command.wipe_secret();
            state.notice = Some(String::from("Wi-Fi control is unavailable in this run"));
            false
        }
    }
}

/// Ask the Bluetooth worker to run one command.
pub(super) fn request_bluetooth(
    state: &mut BarState,
    command: openotch_platform::bluetooth::BluetoothCommand,
) {
    match &state.tray.bluetooth_tx {
        Some(tx) => {
            if tx.send(command).is_err() {
                state.tray.bluetooth = openotch_platform::bluetooth::BluetoothSnapshot::unavailable(
                    "The Bluetooth worker has stopped",
                );
                state.notice = Some(String::from("The Bluetooth worker has stopped"));
            }
        }
        None => state.notice = Some(String::from("Bluetooth control is unavailable in this run")),
    }
}

/// Ask the audio worker to change the volume.
pub(super) fn request_audio(state: &mut BarState, command: AudioCommand) {
    match &state.tray.audio_tx {
        Some(tx) => {
            if tx.send(command).is_err() {
                state.notice = Some(String::from("The audio worker has stopped"));
            }
        }
        None => state.notice = Some(String::from("Volume control is unavailable in this run")),
    }
}

/// Ask the brightness worker to change the display.
pub(super) fn request_brightness(state: &mut BarState, command: BrightnessCommand) {
    match &state.tray.brightness_tx {
        Some(tx) => {
            if tx.send(command).is_err() {
                state.notice = Some(String::from("The brightness worker has stopped"));
            }
        }
        None => {
            state.notice = Some(String::from(
                "Brightness control is unavailable in this run",
            ))
        }
    }
}
