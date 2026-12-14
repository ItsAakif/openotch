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

use openotch_platform::audio::AudioCommand;
use openotch_platform::brightness::BrightnessCommand;
use openotch_platform::notifications::NotificationAccess;
use openotch_platform::radios::RadioCommand;
use openotch_platform::taskbar::AppId;
use openotch_ui::rune::{
    Color, Drag, El, Phase, PointerPress, col, el, icon, row, text, text_input,
};
use openotch_ui::theme::{BarTokens, IslandTokens, Theme};
use openotch_ui::tokens;
use openotch_ui::{icons, icons_ios, icons_material};

use super::State as Visibility;
use super::flyout::{FlyoutEvent, FlyoutKind, FlyoutState, step as flyout_step};
use super::geometry::{
    DockMetrics, DockSlot, IslandFrame, IslandMetrics, Rect, dock_edge, dock_hit_test,
    dock_overflow_margin, dock_peak_width, dock_span, island_layout,
};
use super::model::{DockDrag, MenuState};
use super::state::Event;
use super::state::step as visibility_step;
use super::view::{activate, compact_date, entry};
use super::{BarState, StartPage};
use panels::panel;
pub(super) use panels::panel_header;
use popovers::{context_menu, jump_menu, preview};

mod ios;
mod material;
pub(super) mod panels;
pub(super) mod popovers;

/// Build the complete three-island view for the overlay canvas.
pub fn view(state: &BarState, bar: &BarTokens, native_material: bool) -> El {
    let mut root = el().w_full().h_full().key("island-root").on_hover_change(
        |s: &mut BarState, inside, tx| {
            let (next, effects) = visibility_step(s.visibility, Event::Hover(inside), s.auto_hide);
            if effects.changed {
                s.visibility = next;
                if !s.reduce_motion {
                    tx.animated();
                }
            }
        },
    );
    let display = display_rect(state);
    let slid = state.auto_hide && state.visibility == Visibility::Peek;
    if slid {
        return root.child(edge_trigger(display));
    }
    let island = state.tokens().islands();
    let plate = IslandPlate::of(state.theme);
    let strip = Strip::of(&island, plate);
    let frame = frame_with(state, &island);
    // A display too narrow for the middle plate drops it entirely: there is no
    // app strip to paint, hit or hover, so no label, preview or drop feedback
    // may survive either. The bridge keeps the hover state across the gap.
    let middle_painted = frame.middle.width > 0.0;
    let bridge = el()
        .absolute(frame.left.x, frame.middle.y)
        .w((frame.right.right() - frame.left.x).max(0.0))
        .h(island.middle_height)
        .key("island-hover-band")
        .hit();
    root = root.child(bridge).child(side_island(
        state,
        bar,
        &island,
        plate,
        native_material,
        frame.left,
        Kind::Left,
    ));
    if middle_painted {
        root = root.child(middle_island(
            state,
            bar,
            &island,
            plate,
            &strip,
            native_material,
            frame.middle,
        ));
    }
    root = root.child(side_island(
        state,
        bar,
        &island,
        plate,
        native_material,
        frame.right,
        Kind::Right,
    ));
    if middle_painted {
        if let Some(label) = magnify_label(state, bar, &island, &strip, frame.middle) {
            root = root.child(label);
        }
        if let Some(label) = drag_label(state, bar, frame.middle) {
            root = root.child(label);
        }
    }
    if let Some(panel) = panel(state, bar, &island, plate, &strip, &frame, display) {
        root = root.child(panel);
    }
    if let Some(menu) = jump_menu(state, bar, frame.middle) {
        root = root.child(menu);
    }
    if let Some(menu) = context_menu(state, bar) {
        root = root.child(menu);
    }
    if middle_painted && let Some(preview) = preview(state, bar, &island, &strip, frame.middle) {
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
/// dropped so the two side plates keep one 12 pt gap. iOS keeps its measured
/// widths at every size.
pub(super) fn metrics(
    state: &BarState,
    island: &IslandTokens,
    plate: IslandPlate,
) -> IslandMetrics {
    let display = display_rect(state);
    let material = plate == IslandPlate::Tonal;
    let tiny = material && display.width < tokens::M3E_ISLAND_NARROW_DISPLAY;
    let narrow = material && display.width < tokens::M3E_ISLAND_FULL_DISPLAY;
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
    IslandMetrics {
        left_width: if narrow {
            tokens::M3E_ISLAND_LEFT_NARROW
        } else {
            island.left_width
        },
        middle_width: if tiny {
            0.0
        } else {
            desired.clamp(island.middle_min, island.middle_max)
        },
        right_width: if narrow || !state.is_primary {
            island.right_secondary_width
        } else {
            island.right_width
        },
        side_height: island.plate_height,
        middle_height: island.middle_height,
        margin: state.edge_inset.max(island.margin),
        gap: island.space,
    }
}

/// The three laid-out island rectangles.
pub(super) fn frame(state: &BarState) -> IslandFrame {
    frame_with(state, &state.tokens().islands())
}

/// The three laid-out island rectangles for an explicit island value.
///
/// The seam exists so a test can move one token and prove the frame follows it
/// instead of a hidden constant.
pub(super) fn frame_with(state: &BarState, island: &IslandTokens) -> IslandFrame {
    let plate = IslandPlate::of(state.theme);
    island_layout(display_rect(state), metrics(state, island, plate))
}

/// The two island surface painters.
///
/// One value per theme keeps the anatomy free of a theme match: the frame, the
/// strip and the panels read the same island tokens, and only the painter
/// changes. Both variants are constructed by the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum IslandPlate {
    /// The measured iOS glass plate.
    Glass,
    /// The flat Material tonal plate.
    Tonal,
}

impl IslandPlate {
    /// The plate painter of one theme.
    pub(super) fn of(theme: Theme) -> Self {
        match theme {
            Theme::Material => Self::Tonal,
            Theme::Ios | Theme::Haze | Theme::Nthing => Self::Glass,
        }
    }

    /// The app-slot painter that belongs to this plate.
    fn slot(self) -> IslandSlot {
        match self {
            Self::Glass => IslandSlot::Artwork,
            Self::Tonal => IslandSlot::Indicator,
        }
    }

    /// The horizontal padding between the middle plate's edge and its slots.
    fn nav_pad(self, island: &IslandTokens) -> f32 {
        match self {
            Self::Glass => island.pad,
            Self::Tonal => tokens::M3E_NAV_PAD,
        }
    }
}

/// The two app-slot painters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum IslandSlot {
    /// The iOS magnifying artwork tile.
    Artwork,
    /// The Material static slot with its filled indicator.
    Indicator,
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
            IslandSlot::Indicator => tile,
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
                IslandSlot::Indicator => island.middle_height,
            },
            slot,
        }
    }
}

/// The middle strip for the current state.
pub(super) fn strip_of(state: &BarState) -> Strip {
    Strip::of(&state.tokens().islands(), IslandPlate::of(state.theme))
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
    index: usize,
    foreground: bool,
) -> SlotIcon {
    if state.apps.icon(index).is_some() {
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
/// plate and never asks for a native material.
fn plate(
    island: &IslandTokens,
    plate: IslandPlate,
    native_material: bool,
    rect: Rect,
    key: &'static str,
    action: PlatePress,
) -> El {
    match plate {
        IslandPlate::Glass => ios::plate(island, native_material, rect, key),
        IslandPlate::Tonal => material::plate(island, rect, key, action),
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
        (IslandPlate::Tonal, Kind::Left) => PlatePress::Start,
        (IslandPlate::Glass, _) | (IslandPlate::Tonal, Kind::Right) => PlatePress::Close,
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
    )
    .justify_center()
    .items_center();
    match (kind, painter) {
        (Kind::Left, IslandPlate::Glass) => {
            let anchor = rect;
            body = body
                .px(island.pad)
                .child(start_target(state, bar, anchor))
                .child(search_target(state, bar, anchor));
        }
        (Kind::Left, IslandPlate::Tonal) => {
            let anchor = rect;
            let mut left = body
                .px(island.pad)
                .child(material::start(state, bar, island, anchor));
            // The narrow fallback drops the field, so Start stands alone in the
            // 112 pt plate and the search lives in the Start panel instead.
            if rect.width >= tokens::M3E_ISLAND_LEFT_WIDTH {
                left = left.child(material::search(state, bar, island, anchor));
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
    }
    body
}

/// The Start logo target: opens Openotch's own Start panel.
///
/// The logo is a bare mark on the plate at rest; a hover or press fill is the
/// only chrome, so it never reads as a permanently pressed button.
fn start_target(state: &BarState, bar: &BarTokens, anchor: Rect) -> El {
    let open = matches!(state.flyout, FlyoutState::Start { .. });
    el().size(tokens::BAR_ISLAND_TARGET, tokens::BAR_ISLAND_TARGET)
        .key("island-start")
        .radius(tokens::BAR_ISLAND_TILE_RADIUS)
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
fn search_target(state: &BarState, bar: &BarTokens, anchor: Rect) -> El {
    row()
        .key("island-search")
        .w(tokens::BAR_ISLAND_SEARCH_WIDTH)
        .h(tokens::BAR_ISLAND_TILE)
        .ml(tokens::BAR_ISLAND_GAP)
        .radius(tokens::BAR_ISLAND_TILE / 2.0)
        .fill(bar.segment)
        .px(tokens::BAR_ISLAND_PAD)
        .gap(tokens::BAR_ISLAND_GAP)
        .items_center()
        .child(icon(&icons::SEARCH, tokens::BAR_ISLAND_ICON).color(bar.text_secondary))
        .child(
            text_input(&state.search_edit, bar.label_text)
                .key("island-search-input")
                .grow(1.0)
                .min_w(0.0)
                .single_line()
                .placeholder("Search apps", bar.text_secondary)
                .label_static("Search apps")
                .on_edit(|s: &mut BarState| &mut s.search_edit)
                .on_input_change(|s: &mut BarState, _tx| s.sync_search_text())
                .on_submit(move |s: &mut BarState, tx| {
                    open_search(s, anchor);
                    tx.focus_when_shown("search-field", false);
                }),
        )
}

/// Open the search panel with the current field text.
fn open_search(state: &mut BarState, anchor: Rect) {
    state.flyout = FlyoutState::Spotlight {
        anchor,
        query: state.search_text.clone(),
        focus: true,
    };
    state.hovered = None;
    state.menu = None;
    state.start_focus = None;
}

/// The right island's live tray, clock and bell.
///
/// The targets share one 12 pt gap so the run reads as an even row rather than
/// a set of clusters with runt gaps. The battery is a drawn fill, not a stock
/// glyph, so its level is the real value.
fn tray_row(state: &BarState, bar: &BarTokens, island: &IslandTokens, rect: Rect) -> El {
    let mut tray = row()
        .key("island-tray")
        .gap(island.tray_gap)
        .items_center()
        .justify_end();
    if state.is_primary {
        tray = tray
            .child(status_target(state, bar, island, rect, Status::Wifi))
            .child(status_target(state, bar, island, rect, Status::Bluetooth))
            .child(status_target(state, bar, island, rect, Status::Volume))
            .child(battery_target(state, bar, island, rect));
    }
    tray.child(bell_target(state, bar, island, rect))
        .child(ios::tray_separator(bar))
        .child(clock_target(state, bar, island, rect))
}

/// One live status symbol.
#[derive(Clone, Copy)]
enum Status {
    Wifi,
    Bluetooth,
    Volume,
}

/// A status symbol that opens the control centre with the real state.
fn status_target(
    state: &BarState,
    bar: &BarTokens,
    island: &IslandTokens,
    rect: Rect,
    status: Status,
) -> El {
    let tray = &state.tray;
    let (key, label, glyph): (&'static str, String, El) = match status {
        Status::Wifi => {
            let on = tray.radios.wifi == Some(true);
            (
                "island-wifi",
                tray.wifi_label(),
                icon(&icons_ios::WIFI_ICON, tokens::BAR_ISLAND_TRAY_GLYPH).color(if on {
                    bar.text
                } else {
                    bar.text_secondary
                }),
            )
        }
        Status::Bluetooth => {
            let on = tray.radios.bluetooth == Some(true);
            (
                "island-bluetooth",
                tray.bluetooth_label(),
                icon(
                    &icons_material::BLUETOOTH,
                    tokens::BAR_ISLAND_BLUETOOTH_GLYPH,
                )
                .color(if on { bar.text } else { bar.text_secondary }),
            )
        }
        Status::Volume => {
            let (glyph, on) = if !tray.audio.available || tray.audio.muted {
                (&icons_ios::MUTE_ICON, false)
            } else {
                (&icons_ios::VOLUME_UP_ICON, true)
            };
            (
                "island-volume",
                tray.audio_label(),
                icon(glyph, tokens::BAR_ISLAND_TRAY_GLYPH).color(if on {
                    bar.text
                } else {
                    bar.text_secondary
                }),
            )
        }
    };
    tray_slot(bar, island, rect, key, label, glyph)
}

/// One tray glyph in its even target-width by island-height hit target.
fn tray_slot(
    bar: &BarTokens,
    island: &IslandTokens,
    rect: Rect,
    key: &'static str,
    label: String,
    glyph: El,
) -> El {
    el().size(island.tray_target, island.plate_height)
        .key(key)
        .radius(island.slot_radius)
        .center()
        .hit()
        .role("button")
        .label(label.clone())
        .help(label)
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut BarState| open_panel(s, FlyoutKind::QuickSettings, rect))
        .child(glyph)
}

/// The battery and its real fill level; the bolt appears only while charging.
fn battery_target(state: &BarState, bar: &BarTokens, island: &IslandTokens, rect: Rect) -> El {
    let label = state.tray.battery_label();
    tray_slot(
        bar,
        island,
        rect,
        "island-battery",
        label,
        battery_glyph(state, bar),
    )
}

/// A drawn battery: a hairline shell and the measured fill.
///
/// While charging, the tray shows the charging glyph with its bolt instead of a
/// dark bolt painted over a white fill, which read as a damaged battery at 16 pt.
fn battery_glyph(state: &BarState, bar: &BarTokens) -> El {
    let percent = state.tray.system.snapshot.battery_percent;
    let charging = state.tray.system.snapshot.charging == Some(true);
    let shell = tokens::BAR_ISLAND_BATTERY_WIDTH;
    let height = tokens::BAR_ISLAND_BATTERY_HEIGHT;
    let inset = tokens::BAR_ISLAND_BATTERY_INSET;
    let inner = (shell - inset * 2.0).max(0.0);
    let fraction = percent.map_or(0.0, |value| f32::from(value.min(100)) / 100.0);
    let ink = if percent.is_some() {
        bar.text
    } else {
        bar.text_secondary
    };
    let mut body = el()
        .size(shell, height)
        .radius(tokens::BAR_ISLAND_BATTERY_RADIUS)
        .border(tokens::BAR_ISLAND_BATTERY_STROKE, ink);
    if fraction > 0.0 {
        body = body.child(
            el().absolute(inset, inset)
                .w(inner * fraction)
                .h((height - inset * 2.0).max(0.0))
                .radius((tokens::BAR_ISLAND_BATTERY_RADIUS - inset).max(0.0))
                .fill(if charging {
                    tokens::ACCENT_GREEN
                } else {
                    bar.text
                }),
        );
    }
    row()
        .items_center()
        .gap(tokens::BAR_ISLAND_RIM_WIDTH)
        .child(body)
        .child(
            el().w(tokens::BAR_ISLAND_BATTERY_NUB_WIDTH)
                .h(tokens::BAR_ISLAND_BATTERY_NUB_HEIGHT)
                .radius(tokens::BAR_ISLAND_BATTERY_NUB_WIDTH / 2.0)
                .fill(ink),
        )
}

/// The bell with its unread badge.
fn bell_target(state: &BarState, bar: &BarTokens, island: &IslandTokens, rect: Rect) -> El {
    let unread = state.tray.unread_notifications();
    let available = state.tray.notifications.access == NotificationAccess::Allowed;
    let mut target = el()
        .size(island.tray_target, island.plate_height)
        .key("island-bell")
        .radius(island.slot_radius)
        .center()
        .hit()
        .role("button")
        .label(state.tray.notifications_label())
        .help(state.tray.notifications_label())
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut BarState| open_panel(s, FlyoutKind::Notifications, rect))
        .child(
            icon(&icons_material::BELL, tokens::BAR_ISLAND_TRAY_GLYPH).color(if available {
                bar.text
            } else {
                bar.text_secondary
            }),
        );
    if unread > 0 {
        let badge = if unread > 99 {
            String::from("99+")
        } else {
            unread.to_string()
        };
        target = target.child(
            el().size(tokens::BAR_UNREAD_BADGE, tokens::BAR_UNREAD_BADGE)
                .radius(tokens::BAR_UNREAD_BADGE / 2.0)
                .fill(tokens::ACCENT_RED)
                .absolute(
                    island.tray_target - tokens::BAR_UNREAD_BADGE
                        + tokens::BAR_UNREAD_BADGE_OVERHANG,
                    -tokens::BAR_UNREAD_BADGE_OVERHANG,
                )
                .center()
                .child(
                    text(badge)
                        .font(tokens::BAR_UNREAD_BADGE_FONT)
                        .color(tokens::TEXT_PRIMARY),
                ),
        );
    }
    target
}

/// The clock and date; a press opens the calendar panel.
fn clock_target(state: &BarState, bar: &BarTokens, island: &IslandTokens, rect: Rect) -> El {
    let open = matches!(state.flyout, FlyoutState::Calendar { .. });
    col()
        .h(island.plate_height)
        .w(island.clock_width)
        .key("island-clock")
        .radius(island.slot_radius)
        .fill(if open { bar.hover } else { tokens::TRANSPARENT })
        .justify_center()
        .items_end()
        .hit()
        .role("button")
        .label_static("Open calendar")
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut BarState| open_panel(s, FlyoutKind::Calendar, rect))
        .child(
            text(state.clock_ampm.clone())
                .font(island.clock_text)
                .color(bar.text),
        )
        .child(
            text(compact_date(&state.date_label))
                .font(island.date_text)
                .color(bar.text_secondary)
                .truncate(),
        )
}

/// Open one of the island panels, replacing any open flyout.
fn open_panel(state: &mut BarState, kind: FlyoutKind, anchor: Rect) {
    let (next, _) = flyout_step(&state.flyout, FlyoutEvent::Open(kind, anchor));
    state.flyout = next;
    state.hovered = None;
    state.menu = None;
    state.start_focus = None;
    if kind == FlyoutKind::Start {
        state.start_page = StartPage::Home;
    }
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
    let island = state.tokens().islands();
    let strip = Strip::of(&island, IslandPlate::of(state.theme));
    let capacity = app_capacity(&strip, &island, middle.width);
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
fn middle_peak_center(
    state: &BarState,
    island: &IslandTokens,
    strip: &Strip,
    middle: Rect,
) -> Option<f32> {
    // Reduced motion paints the strip at rest, so there is no peak to anchor to.
    if state.reduce_motion {
        return None;
    }
    let pointer = state.pointer_x?;
    let capacity = app_capacity(strip, island, middle.width);
    let (visible, overflow) = split_order(state.apps.ordered(), capacity);
    if visible.is_empty() {
        return None;
    }
    let (_, centre) = middle_pointer_slot(strip, pointer, visible.len())?;
    Some(middle_strip_origin(strip, middle, visible.len(), capacity, !overflow.is_empty()) + centre)
}

/// The island-local y of the top of the magnified artwork.
///
/// The peak tile is bottom-aligned with the plate and its artwork keeps the
/// resting bottom inset, so the artwork top is the plate bottom minus half the
/// scaled resting tile plus artwork.
fn middle_peak_artwork_top(strip: &Strip, middle: Rect) -> f32 {
    let metrics = &strip.metrics;
    let painted = dock_peak_width(metrics);
    let scale = if metrics.tile > 0.0 {
        painted / metrics.tile
    } else {
        1.0
    };
    middle.bottom() - (metrics.tile + metrics.artwork) * 0.5 * scale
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
    if strip.slot == IslandSlot::Indicator && overflow {
        band += metrics.gap + metrics.tile;
    }
    let inner = (middle.width - strip.pad * 2.0).max(0.0);
    middle.x + strip.pad + (inner - band) / 2.0
}

/// The app name above the magnified peak tile while the pointer is over the strip.
///
/// The Material indicator slot has no magnified peak, so it never shows the
/// name label; the preview still anchors on its hovered slot.
fn magnify_label(
    state: &BarState,
    bar: &BarTokens,
    island: &IslandTokens,
    strip: &Strip,
    middle: Rect,
) -> Option<El> {
    if strip.slot == IslandSlot::Indicator {
        return None;
    }
    let pointer = state.pointer_x?;
    if state.reduce_motion || state.drag.is_some() || state.flyout.is_open() || state.menu.is_some()
    {
        return None;
    }
    let capacity = app_capacity(strip, island, middle.width);
    let (visible, _) = split_order(state.apps.ordered(), capacity);
    if visible.is_empty() {
        return None;
    }
    let (slot, _) = middle_pointer_slot(strip, pointer, visible.len())?;
    let index = *visible.get(slot)?;
    let app = entry(state, index)?;
    let width = tokens::BAR_DOCK_LABEL_WIDTH;
    let centre = middle_peak_center(state, island, strip, middle)?;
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
    let capacity = app_capacity(strip, island, rect.width);
    let (visible, overflow) = split_order(order, capacity);
    let apps = app_strip(state, bar, island, strip, &visible, !overflow.is_empty());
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

/// How many tiles fit in the middle island after the magnification margin.
fn app_capacity(strip: &Strip, island: &IslandTokens, width: f32) -> usize {
    let metrics = &strip.metrics;
    let margin = dock_overflow_margin(metrics);
    let inner = (width - strip.pad * 2.0 - margin * 2.0 + metrics.gap).max(0.0);
    let pitch = metrics.tile + metrics.gap;
    if pitch <= 0.0 {
        return 1;
    }
    // The warped peak lands a fraction of a point inside its resting pitch, so
    // a roster that exactly fills the island keeps every tile instead of
    // spilling one into the overflow tile on a rounding error.
    ((inner / pitch + 0.01).floor() as usize)
        .clamp(1, island.capacity.min(tokens::BAR_APP_CAPACITY_MAX))
}

/// The app strip: one hit region, paint-only tiles.
fn app_strip(
    state: &BarState,
    bar: &BarTokens,
    island: &IslandTokens,
    strip: &Strip,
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
    let overflow_extra = if overflow && strip.slot == IslandSlot::Indicator {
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

    let mut tiles = row().h(strip_height).items_end();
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
            s.hovered = dock_hit_test(pointer.x - margin, &hover_metrics, &hover_slots);
            tx.animated();
        })
        .on_hover_change(move |s: &mut BarState, inside, tx| {
            if !inside {
                s.pointer_x = None;
                s.hovered = None;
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
/// the 24 pt MORE mark in a static 56 pt slot with no running dot.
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
    };
    el().w(width)
        .h(width)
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

/// Open the app jump menu at the press point.
fn open_jump(state: &mut BarState, app: AppId, press: PointerPress) {
    state.menu = Some(MenuState {
        x: press.x,
        y: press.y,
        app: Some(app),
    });
    state.hovered = None;
    state.flyout.close();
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
