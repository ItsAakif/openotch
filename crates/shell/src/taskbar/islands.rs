//! The three floating islands: Start/search, apps and tray/clock.
//!
//! This is the dock's taskbar parity surface. The left island opens Openotch's
//! own Start panel and search results, the middle island draws the pinned and
//! running apps with labelled window previews, a jump menu and horizontal drag
//! reordering, and the right island shows the live tray state and opens the
//! control centre, calendar and notifications. Every island is a separate
//! painted plate inside the one per-display overlay; only the plates and the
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
use openotch_platform::taskbar::{AppEntry, AppId, AppsCommand};
use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{
    Color, Drag, El, Icon, Phase, PointerPress, SystemMaterial, col, el, icon, row, text,
};
use openotch_ui::theme::BarTokens;
use openotch_ui::tokens;
use openotch_ui::{icons, icons_material};

use super::BarState;
use super::State as Visibility;
use super::flyout::{FlyoutEvent, FlyoutKind, FlyoutState, step as flyout_step};
use super::geometry::{IslandFrame, IslandMetrics, Rect, Size, island_layout};
use super::model::{DockDrag, MenuState};
use super::state::Event;
use super::state::step as visibility_step;
use super::view::{activate, app_label, entry, menu_fill, program_icon};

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
    let slid = state.auto_hide && state.visibility == Visibility::Peek;
    if slid {
        return root.child(edge_trigger());
    }
    let frame = frame(state);
    let display = display_rect(state);
    // A transparent bridge covers only the space between the islands, so the
    // root's hover state survives a pointer crossing a gap. It adds no visual
    // and no target beyond that measured bottom band.
    let bridge = el()
        .absolute(frame.left.x, frame.middle.y)
        .w((frame.right.right() - frame.left.x).max(0.0))
        .h(tokens::BAR_ISLAND_MIDDLE_HEIGHT)
        .key("island-hover-band")
        .hit();
    root = root
        .child(bridge)
        .child(side_island(
            state,
            bar,
            native_material,
            frame.left,
            Kind::Left,
        ))
        .child(middle_island(state, bar, native_material, frame.middle))
        .child(side_island(
            state,
            bar,
            native_material,
            frame.right,
            Kind::Right,
        ));
    if let Some(panel) = panel(state, bar, &frame, display) {
        root = root.child(panel);
    }
    if let Some(menu) = jump_menu(state, bar, frame.middle) {
        root = root.child(menu);
    }
    if let Some(preview) = preview(state, bar, frame.middle) {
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
    Rect::new(0.0, 0.0, width, tokens::BAR_ISLAND_WINDOW_HEIGHT)
}

/// The measured island metrics for this state.
fn metrics(state: &BarState) -> IslandMetrics {
    let order = state.apps.ordered().len();
    let tiles = order.max(1);
    let tile = tokens::BAR_ISLAND_TILE;
    let gap = tokens::BAR_ISLAND_APP_GAP;
    let desired =
        tiles as f32 * tile + tiles.saturating_sub(1) as f32 * gap + tokens::BAR_ISLAND_PAD * 2.0;
    IslandMetrics {
        left_width: tokens::BAR_ISLAND_LEFT_WIDTH,
        middle_width: desired.clamp(tokens::BAR_ISLAND_MIDDLE_MIN, tokens::BAR_ISLAND_MIDDLE_MAX),
        right_width: tokens::BAR_ISLAND_RIGHT_WIDTH,
        side_height: tokens::BAR_ISLAND_HEIGHT,
        middle_height: tokens::BAR_ISLAND_MIDDLE_HEIGHT,
        margin: state.edge_inset.max(tokens::BAR_ISLAND_MARGIN),
        gap: tokens::BAR_ISLAND_SPACE,
    }
}

/// The three laid-out island rectangles.
pub(super) fn frame(state: &BarState) -> IslandFrame {
    island_layout(display_rect(state), metrics(state))
}

/// The edge trigger left by the auto-hidden dock.
fn edge_trigger() -> El {
    row()
        .key("island-edge")
        .w_full()
        .h(tokens::BAR_ISLAND_MARGIN)
        .absolute(
            0.0,
            tokens::BAR_ISLAND_WINDOW_HEIGHT - tokens::BAR_ISLAND_MARGIN,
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

/// One painted glass island plate at a display-local rectangle.
fn plate(native_material: bool, rect: Rect, key: &'static str) -> El {
    let mut island = el()
        .absolute(rect.x, rect.y)
        .w(rect.width)
        .h(rect.height)
        .radius(tokens::BAR_ISLAND_RADIUS.min(rect.height / 2.0))
        .continuous_corners()
        .fill(tokens::BAR_DOCK_GLASS_BOTTOM)
        .gradient(tokens::BAR_DOCK_GLASS_TOP, tokens::BAR_DOCK_GLASS_BOTTOM)
        .border_gradient(
            tokens::BAR_DOCK_RIM_WIDTH,
            tokens::BAR_DOCK_RIM_TOP,
            tokens::BAR_DOCK_RIM_BOTTOM,
        )
        .box_shadow(tokens::BAR_DOCK_SHADOW)
        .clip_rounded(tokens::BAR_ISLAND_RADIUS)
        .key(key)
        .hit()
        .on_press(|s: &mut BarState| {
            s.menu = None;
            s.flyout.close();
        })
        .on_secondary_press(|s: &mut BarState, press: PointerPress, _tx| {
            s.menu = Some(MenuState {
                x: press.x,
                y: press.y,
                app: None,
            });
            s.hovered = None;
            s.flyout.close();
        });
    if native_material {
        island = island.system_material(SystemMaterial::Glass);
    }
    island
}

/// The left and right islands.
fn side_island(
    state: &BarState,
    bar: &BarTokens,
    native_material: bool,
    rect: Rect,
    kind: Kind,
) -> El {
    let mut island = plate(
        native_material,
        rect,
        match kind {
            Kind::Left => "island-left",
            Kind::Right => "island-right",
        },
    )
    .justify_center();
    match kind {
        Kind::Left => {
            let anchor = rect;
            island = island
                .px(tokens::BAR_ISLAND_PAD)
                .child(start_target(state, bar, anchor))
                .child(search_target(state, bar, anchor));
        }
        Kind::Right => {
            island = island
                .px(tokens::BAR_ISLAND_PAD)
                .child(tray_row(state, bar, rect));
        }
    }
    island
}

/// The Start logo target: opens Openotch's own Start panel.
fn start_target(state: &BarState, bar: &BarTokens, anchor: Rect) -> El {
    let open = matches!(state.flyout, FlyoutState::Start { .. });
    el().size(tokens::BAR_ISLAND_TILE, tokens::BAR_ISLAND_TILE)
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
        .on_press(move |s: &mut BarState| open_panel(s, FlyoutKind::Start, anchor))
        .child(icon(&icons::WINDOWS, tokens::BAR_ISLAND_ICON).color(bar.text))
}

/// The search field target: opens the search panel with the current query.
fn search_target(state: &BarState, bar: &BarTokens, anchor: Rect) -> El {
    let open = matches!(state.flyout, FlyoutState::Spotlight { .. });
    let typed = state.search_text.trim();
    let label = if typed.is_empty() {
        String::from("Search apps")
    } else {
        typed.to_owned()
    };
    row()
        .key("island-search")
        .w(tokens::BAR_ISLAND_SEARCH_WIDTH)
        .h(tokens::BAR_ISLAND_TILE)
        .ml(tokens::BAR_ISLAND_GAP)
        .radius(tokens::BAR_ISLAND_TILE_RADIUS)
        .fill(if open { bar.hover } else { bar.segment })
        .px(tokens::BAR_ISLAND_PAD)
        .gap(tokens::BAR_ISLAND_GAP)
        .items_center()
        .hit()
        .role("textbox")
        .label(format!("Search apps: {label}"))
        .help(label.clone())
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .on_press(move |s: &mut BarState| open_panel(s, FlyoutKind::Spotlight, anchor))
        .child(icon(&icons::SEARCH, tokens::BAR_ISLAND_ICON).color(bar.text_secondary))
        .child(
            text(label)
                .font(bar.label_text)
                .color(if typed.is_empty() {
                    bar.text_secondary
                } else {
                    bar.text
                })
                .truncate(),
        )
}

/// The right island's live tray, clock and bell.
fn tray_row(state: &BarState, bar: &BarTokens, rect: Rect) -> El {
    let mut row = row()
        .key("island-tray")
        .gap(tokens::BAR_ISLAND_GAP)
        .items_center()
        .justify_end();
    if state.is_primary {
        row = row
            .child(status_target(state, bar, rect, Status::Wifi))
            .child(status_target(state, bar, rect, Status::Volume))
            .child(status_target(state, bar, rect, Status::Battery));
    }
    row.child(bell_target(state, bar, rect))
        .child(clock_target(state, bar, rect))
}

/// One live status symbol.
#[derive(Clone, Copy)]
enum Status {
    Wifi,
    Volume,
    Battery,
}

/// A status symbol that opens the control centre with the real state.
fn status_target(state: &BarState, bar: &BarTokens, rect: Rect, status: Status) -> El {
    let tray = &state.tray;
    let (glyph, color, label): (&'static Icon, Color, String) = match status {
        Status::Wifi => {
            let (glyph, on) = if tray.radios.wifi == Some(true) {
                (&icons_material::WIFI_FILLED, true)
            } else {
                (&icons_material::WIFI, false)
            };
            (
                glyph,
                if on { bar.text } else { bar.text_secondary },
                tray.wifi_label(),
            )
        }
        Status::Volume => {
            let (glyph, on) = if !tray.audio.available || tray.audio.muted {
                (&icons_material::MUTE, false)
            } else if tray.audio.volume_percent >= 50 {
                (&icons_material::VOLUME_UP_FILLED, true)
            } else {
                (&icons_material::VOLUME_DOWN_FILLED, true)
            };
            (
                glyph,
                if on { bar.text } else { bar.text_secondary },
                tray.audio_label(),
            )
        }
        Status::Battery => {
            let charging = tray.system.snapshot.charging == Some(true);
            (
                if charging {
                    &icons_material::BATTERY_CHARGING
                } else {
                    &icons_material::BATTERY
                },
                if tray.system.snapshot.battery_percent.is_some() {
                    tokens::ACCENT_GREEN
                } else {
                    bar.text_secondary
                },
                tray.battery_label(),
            )
        }
    };
    el().size(tokens::BAR_SYSTEM_TARGET, tokens::BAR_ISLAND_TILE)
        .key(match status {
            Status::Wifi => "island-wifi",
            Status::Volume => "island-volume",
            Status::Battery => "island-battery",
        })
        .radius(tokens::BAR_ISLAND_TILE_RADIUS)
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
        .child(icon(glyph, tokens::BAR_SYSTEM_GLYPH).color(color))
}

/// The bell with its unread badge.
fn bell_target(state: &BarState, bar: &BarTokens, rect: Rect) -> El {
    let unread = state.tray.unread_notifications();
    let available = state.tray.notifications.access == NotificationAccess::Allowed;
    let mut target = el()
        .size(tokens::BAR_SYSTEM_TARGET, tokens::BAR_ISLAND_TILE)
        .key("island-bell")
        .radius(tokens::BAR_ISLAND_TILE_RADIUS)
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
            icon(&icons_material::BELL, tokens::BAR_SYSTEM_GLYPH).color(if available {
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
            el().size(tokens::BAR_UNREAD_DOT, tokens::BAR_UNREAD_DOT)
                .radius(tokens::BAR_UNREAD_DOT / 2.0)
                .fill(tokens::ACCENT_RED)
                .absolute(
                    tokens::BAR_SYSTEM_TARGET - tokens::BAR_UNREAD_DOT,
                    tokens::BAR_UNREAD_DOT_INSET,
                )
                .child(
                    text(badge)
                        .font(tokens::BAR_DOCK_LABEL_TEXT)
                        .color(tokens::TEXT_PRIMARY),
                ),
        );
    }
    target
}

/// The clock and date; a press opens the calendar panel.
fn clock_target(state: &BarState, bar: &BarTokens, rect: Rect) -> El {
    let open = matches!(state.flyout, FlyoutState::Calendar { .. });
    col()
        .h(tokens::BAR_ISLAND_TILE)
        .w(tokens::BAR_ISLAND_CLOCK_WIDTH)
        .key("island-clock")
        .radius(tokens::BAR_ISLAND_TILE_RADIUS)
        .fill(if open { bar.hover } else { tokens::TRANSPARENT })
        .px(tokens::BAR_ISLAND_GAP)
        .justify_center()
        .items_start()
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
                .font(bar.clock_text)
                .color(bar.text),
        )
        .child(
            text(state.date_label.clone())
                .font(tokens::BAR_DATE_TEXT)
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
}

/// The middle app island.
fn middle_island(state: &BarState, bar: &BarTokens, native_material: bool, rect: Rect) -> El {
    let mut island = plate(native_material, rect, "island-middle")
        .px(tokens::BAR_ISLAND_PAD)
        .justify_center();
    let order = state.apps.ordered();
    if order.is_empty() {
        return island.child(
            text(super::view::roster_note(state))
                .font(bar.label_text)
                .color(bar.text_secondary)
                .truncate(),
        );
    }
    let capacity = app_capacity(rect.width);
    let (visible, overflow) = split_order(order, capacity);
    let strip = app_strip(state, bar, rect, &visible, !overflow.is_empty());
    island = island.child(strip);
    if let Some(drag) = &state.drag {
        let y = rect.y - tokens::BAR_DOCK_LABEL_GAP - tokens::BAR_DOCK_LABEL_HEIGHT;
        island = island.child(
            text(format!(
                "Move {} {} -> {}",
                app_name(state, &drag.app),
                drag.from,
                drag.target
            ))
            .key("island-drag-label")
            .absolute(rect.x + tokens::BAR_ISLAND_PAD, y)
            .font(tokens::BAR_DOCK_LABEL_TEXT)
            .color(bar.text),
        );
    }
    island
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

/// How many tiles fit in the middle island.
fn app_capacity(width: f32) -> usize {
    let inner = (width - tokens::BAR_ISLAND_PAD * 2.0 + tokens::BAR_ISLAND_APP_GAP).max(0.0);
    let pitch = tokens::BAR_ISLAND_TILE + tokens::BAR_ISLAND_APP_GAP;
    if pitch <= 0.0 {
        return 1;
    }
    ((inner / pitch).floor() as usize).clamp(
        1,
        tokens::BAR_ISLAND_APP_CAPACITY.min(tokens::BAR_APP_CAPACITY_MAX),
    )
}

/// The app row and its drag reorder gesture.
fn app_strip(
    state: &BarState,
    bar: &BarTokens,
    rect: Rect,
    visible: &[usize],
    overflow: bool,
) -> El {
    let strip_width = (rect.width - tokens::BAR_ISLAND_PAD * 2.0).max(0.0);
    let slots = visible.to_vec();
    let mut strip = row()
        .key("island-apps")
        .gap(tokens::BAR_ISLAND_APP_GAP)
        .items_center()
        .hit()
        .claims_drag_axis(true)
        .on_drag(move |s: &mut BarState, drag: &mut Drag, tx| {
            let index = slot_index(drag.x, strip_width);
            match drag.phase {
                Phase::Down => {
                    if let Some(&snapshot) = slots.get(index)
                        && let Some(app) = entry(s, snapshot)
                    {
                        s.drag = Some(DockDrag {
                            app: app.id.clone(),
                            from: index,
                            target: index,
                        });
                    }
                }
                Phase::Move => {
                    if let Some(active) = s.drag.as_mut() {
                        let pitch = tokens::BAR_ISLAND_TILE + tokens::BAR_ISLAND_APP_GAP;
                        let steps = if pitch > 0.0 && drag.dx.abs() >= tokens::BAR_DRAG_THRESHOLD {
                            (drag.dx / pitch).round() as i32
                        } else {
                            0
                        };
                        active.target = (active.from as i32 + steps)
                            .clamp(0, slots.len().saturating_sub(1) as i32)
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
        });
    for (slot, &snapshot) in visible.iter().enumerate() {
        if let Some(app) = entry(state, snapshot) {
            strip = strip.child(app_tile(state, bar, slot, snapshot, app));
        }
    }
    if overflow {
        strip = strip.child(overflow_tile(state, bar, rect));
    }
    strip
}

/// The ordered slot the pointer names inside the app row.
fn slot_index(x: f32, width: f32) -> usize {
    let inner = width.max(0.0);
    let pitch = tokens::BAR_ISLAND_TILE + tokens::BAR_ISLAND_APP_GAP;
    if pitch <= 0.0 {
        return 0;
    }
    let local = x.clamp(0.0, inner);
    (local / pitch).floor() as usize
}

/// One app tile: icon, running dot, activation, preview hover and jump menu.
fn app_tile(state: &BarState, bar: &BarTokens, slot: usize, index: usize, app: &AppEntry) -> El {
    let hwnd = app.windows.first().map_or(0, |window| window.hwnd);
    let id = app.id.clone();
    let jump_id = app.id.clone();
    let mut tile = el()
        .size(tokens::BAR_ISLAND_TILE, tokens::BAR_ISLAND_TILE)
        .key(format!("island-app-{slot}"))
        .radius(tokens::BAR_ISLAND_TILE_RADIUS)
        .center()
        .hit()
        .role("button")
        .label(app_label(app))
        .help(app_label(app))
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut BarState| activate(s, id.clone(), hwnd))
        .on_hover_change(move |s: &mut BarState, inside, _tx| {
            if inside {
                s.hovered = Some(index);
            } else if s.hovered == Some(index) {
                s.hovered = None;
            }
        })
        .on_secondary_press(move |s: &mut BarState, press: PointerPress, _tx| {
            open_jump(s, jump_id.clone(), press);
        })
        .child(program_icon(state, index, app, bar));
    if app.running || app.foreground {
        tile = tile.child(
            el().size(tokens::BAR_ISLAND_DOT, tokens::BAR_ISLAND_DOT)
                .radius(tokens::BAR_ISLAND_DOT / 2.0)
                .fill(tokens::BAR_DOCK_DOT)
                .absolute(
                    (tokens::BAR_ISLAND_TILE - tokens::BAR_ISLAND_DOT) / 2.0,
                    tokens::BAR_ISLAND_TILE - tokens::BAR_ISLAND_DOT_INSET - tokens::BAR_ISLAND_DOT,
                ),
        );
    }
    if app.foreground {
        tile = tile.border(tokens::BAR_DOCK_RIM_WIDTH, bar.accent);
    }
    tile
}

/// The overflow tile that opens the rest of a long roster.
fn overflow_tile(state: &BarState, bar: &BarTokens, rect: Rect) -> El {
    let open = matches!(state.flyout, FlyoutState::Overflow { .. });
    el().size(tokens::BAR_ISLAND_TILE, tokens::BAR_ISLAND_TILE)
        .key("island-overflow")
        .radius(tokens::BAR_ISLAND_TILE_RADIUS)
        .center()
        .hit()
        .role("button")
        .label_static("More apps")
        .help("More apps")
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut BarState| open_panel(s, FlyoutKind::Overflow, rect))
        .child(
            text(String::from("..."))
                .font(bar.label_text)
                .color(if open { bar.accent } else { bar.text_secondary }),
        )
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

/// The open flyout panel, placed above its island.
fn panel(state: &BarState, bar: &BarTokens, frame: &IslandFrame, display: Rect) -> Option<El> {
    let kind = state.flyout.kind()?;
    let anchor = state.flyout.anchor()?;
    let (width, height) = panel_size(state, kind);
    // Keep every panel a margin inside the display so its rim is never cut by
    // the screenshot or the overlay edge.
    let inset = tokens::BAR_ISLAND_MARGIN;
    let safe_display = Rect::new(
        display.x + inset,
        display.y,
        (display.width - inset * 2.0).max(1.0),
        display.height,
    );
    let placed = FlyoutState::anchor_for(
        safe_display,
        Size { width, height },
        anchor,
        tokens::BAR_PANEL_ANCHOR_GAP,
    );
    let body = match kind {
        FlyoutKind::Start => start_panel(state, bar),
        FlyoutKind::Spotlight => search_panel(state, bar),
        FlyoutKind::QuickSettings => control_centre(state, bar),
        FlyoutKind::Notifications => notifications_panel(state, bar),
        FlyoutKind::Calendar => calendar_panel(state, bar),
        FlyoutKind::Overflow => overflow_panel(state, bar, frame),
        FlyoutKind::Clipboard => return None,
    };
    Some(panel_shell(bar, placed, kind, body))
}

/// The measured panel size for one flyout.
fn panel_size(state: &BarState, kind: FlyoutKind) -> (f32, f32) {
    match kind {
        FlyoutKind::Start => {
            let compact = state.apps.ordered().len() <= tokens::BAR_PANEL_GRID_COLUMNS * 2;
            (
                tokens::BAR_PANEL_WIDTH,
                if compact {
                    tokens::BAR_PANEL_START_HEIGHT
                } else {
                    tokens::BAR_PANEL_HEIGHT
                },
            )
        }
        FlyoutKind::Clipboard => (tokens::BAR_PANEL_WIDTH, tokens::BAR_PANEL_HEIGHT),
        FlyoutKind::QuickSettings => (tokens::BAR_PANEL_WIDTH, tokens::BAR_PANEL_CONTROL_HEIGHT),
        FlyoutKind::Spotlight
        | FlyoutKind::Notifications
        | FlyoutKind::Calendar
        | FlyoutKind::Overflow => (tokens::BAR_PANEL_WIDTH, tokens::BAR_PANEL_LIST_HEIGHT),
    }
}

/// The shared painted panel shell.
fn panel_shell(bar: &BarTokens, rect: Rect, kind: FlyoutKind, body: El) -> El {
    col()
        .absolute(rect.x, rect.y)
        .w(rect.width)
        .h(rect.height)
        .radius(tokens::BAR_PANEL_RADIUS)
        .continuous_corners()
        .fill(menu_fill(bar))
        .border(tokens::BAR_DOCK_RIM_WIDTH, bar.rim)
        .box_shadow(bar.shadow)
        .clip_rounded(tokens::BAR_PANEL_RADIUS)
        .padding(tokens::BAR_PANEL_PADDING)
        .gap(tokens::BAR_PANEL_GAP)
        .key(match kind {
            FlyoutKind::Start => "island-panel-start",
            FlyoutKind::Spotlight => "island-panel-search",
            FlyoutKind::QuickSettings => "island-panel-control",
            FlyoutKind::Notifications => "island-panel-notifications",
            FlyoutKind::Calendar => "island-panel-calendar",
            FlyoutKind::Overflow => "island-panel-overflow",
            FlyoutKind::Clipboard => "island-panel-clipboard",
        })
        .hit()
        .role("dialog")
        .child(body)
}

/// A panel heading and optional secondary line.
fn heading(bar: &BarTokens, title: &str, subtitle: Option<String>) -> El {
    let mut column = col().w_full().gap(tokens::BAR_LABEL_GAP).child(
        text(title.to_owned())
            .font(tokens::BAR_MENU_TEXT)
            .color(bar.text),
    );
    if let Some(subtitle) = subtitle {
        column = column.child(
            text(subtitle)
                .font(tokens::BAR_DATE_TEXT)
                .color(bar.text_secondary)
                .truncate(),
        );
    }
    column
}

/// The Start panel: a search field and a grid of launchable apps.
fn start_panel(state: &BarState, bar: &BarTokens) -> El {
    let anchor = state.flyout.anchor().unwrap_or_default();
    let typed = state.search_text.trim();
    let field_label = if typed.is_empty() {
        String::from("Search apps")
    } else {
        typed.to_owned()
    };
    let field = row()
        .key("start-search-field")
        .w_full()
        .h(tokens::BAR_PANEL_ROW_HEIGHT)
        .radius(tokens::BAR_ISLAND_TILE_RADIUS)
        .fill(bar.segment)
        .px(tokens::BAR_PANEL_PADDING)
        .gap(tokens::BAR_ISLAND_GAP)
        .items_center()
        .hit()
        .role("textbox")
        .label(format!("Search apps: {field_label}"))
        .focusable(true)
        .hover(bar.hover)
        .on_press(move |s: &mut BarState| open_panel(s, FlyoutKind::Spotlight, anchor))
        .child(icon(&icons::SEARCH, tokens::BAR_SYSTEM_GLYPH).color(bar.text_secondary))
        .child(
            text(field_label)
                .font(bar.label_text)
                .color(bar.text_secondary)
                .truncate(),
        );
    let order = state.apps.search(typed);
    let mut grid = col().w_full().gap(tokens::BAR_PANEL_GAP);
    if order.is_empty() {
        grid = grid.child(
            text(String::from("No apps match this search"))
                .font(bar.label_text)
                .color(bar.text_secondary),
        );
    }
    for chunk in order.chunks(tokens::BAR_PANEL_GRID_COLUMNS) {
        let mut line = row().w_full().gap(tokens::BAR_PANEL_GAP);
        for &index in chunk {
            if let Some(app) = entry(state, index) {
                line = line.child(start_cell(state, bar, index, app));
            }
        }
        grid = grid.child(line);
    }
    col()
        .w_full()
        .h_full()
        .gap(tokens::BAR_PANEL_GAP)
        .child(heading(bar, "Start", Some(state.date_label.clone())))
        .child(field)
        .child(grid)
}

/// One app cell in the Start grid.
fn start_cell(state: &BarState, bar: &BarTokens, index: usize, app: &AppEntry) -> El {
    let hwnd = app.windows.first().map_or(0, |window| window.hwnd);
    let id = app.id.clone();
    col()
        .w(tokens::BAR_PANEL_TILE)
        .h(tokens::BAR_PANEL_TILE)
        .key(format!("start-app-{index}"))
        .radius(tokens::BAR_ISLAND_TILE_RADIUS)
        .center()
        .gap(tokens::BAR_LABEL_GAP)
        .hit()
        .role("button")
        .label(app_label(app))
        .help(app_label(app))
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut BarState| activate(s, id.clone(), hwnd))
        .child(program_icon(state, index, app, bar))
        .child(
            text(app.name.clone())
                .font(tokens::BAR_DOCK_LABEL_TEXT)
                .color(bar.text_secondary)
                .truncate(),
        )
}

/// The search panel: the query and matching apps.
fn search_panel(state: &BarState, bar: &BarTokens) -> El {
    let query = state.search_text.trim();
    let results = state.apps.search(query);
    let mut list = col().w_full().gap(tokens::BAR_PANEL_GAP);
    if results.is_empty() {
        list = list.child(
            text(if query.is_empty() {
                String::from("No apps are open")
            } else {
                format!("No apps match {query}")
            })
            .font(bar.label_text)
            .color(bar.text_secondary),
        );
    }
    for index in results.into_iter().take(tokens::BAR_PREVIEW_ROWS * 2) {
        if let Some(app) = entry(state, index) {
            list = list.child(panel_app_row(state, bar, index, app, "search-result"));
        }
    }
    col()
        .w_full()
        .h_full()
        .gap(tokens::BAR_PANEL_GAP)
        .child(heading(
            bar,
            "Search",
            Some(if query.is_empty() {
                String::from("Every app on this display")
            } else {
                format!("Results for {query}")
            }),
        ))
        .child(list)
}

/// One app row in a list panel.
fn panel_app_row(
    state: &BarState,
    bar: &BarTokens,
    index: usize,
    app: &AppEntry,
    key_prefix: &'static str,
) -> El {
    let hwnd = app.windows.first().map_or(0, |window| window.hwnd);
    let id = app.id.clone();
    let detail = match app.windows.len() {
        0 => String::from("Not running"),
        1 => app.windows[0].title.clone(),
        count => format!("{count} windows"),
    };
    let mut detail_column = col().grow(1.0).gap(tokens::BAR_LABEL_GAP).child(
        text(app.name.clone())
            .font(bar.label_text)
            .color(bar.text)
            .truncate(),
    );
    detail_column = detail_column.child(
        text(detail)
            .font(tokens::BAR_DATE_TEXT)
            .color(bar.text_secondary)
            .truncate(),
    );
    row()
        .w_full()
        .h(tokens::BAR_PANEL_ROW_HEIGHT)
        .key(format!("{key_prefix}-{index}"))
        .radius(tokens::BAR_ISLAND_TILE_RADIUS)
        .px(tokens::BAR_PANEL_PADDING)
        .gap(tokens::BAR_PANEL_GAP)
        .items_center()
        .hit()
        .role("button")
        .label(app_label(app))
        .help(app_label(app))
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut BarState| activate(s, id.clone(), hwnd))
        .child(program_icon(state, index, app, bar))
        .child(detail_column)
}

/// The control centre: Wi-Fi, Bluetooth, volume and brightness.
fn control_centre(state: &BarState, bar: &BarTokens) -> El {
    let tray = &state.tray;
    let wifi_on = tray.radios.wifi == Some(true);
    let bt_on = tray.radios.bluetooth == Some(true);
    let volume = if !tray.audio.available {
        String::from("Unavailable")
    } else if tray.audio.muted {
        String::from("Muted")
    } else {
        format!("{}%", tray.audio.volume_percent)
    };
    let brightness = match tray.brightness.percent {
        Some(percent) if tray.brightness.supported => format!("{percent}%"),
        _ => String::from("Unavailable"),
    };
    let mut grid = col().w_full().gap(tokens::BAR_PANEL_GAP);
    grid = grid.child(
        row()
            .w_full()
            .gap(tokens::BAR_PANEL_GAP)
            .child(control_card(
                bar,
                "control-wifi",
                &icons_material::WIFI,
                "Wi-Fi",
                &match tray.radios.wifi {
                    Some(true) => String::from("On"),
                    Some(false) => String::from("Off"),
                    None => String::from("Unavailable"),
                },
                wifi_on,
                RadioCommand::Set {
                    wifi: true,
                    on: !wifi_on,
                },
            ))
            .child(control_card(
                bar,
                "control-bluetooth",
                &icons_material::BLUETOOTH,
                "Bluetooth",
                &match tray.radios.bluetooth {
                    Some(true) => String::from("On"),
                    Some(false) => String::from("Off"),
                    None => String::from("Unavailable"),
                },
                bt_on,
                RadioCommand::Set {
                    wifi: false,
                    on: !bt_on,
                },
            )),
    );
    grid = grid.child(
        row()
            .w_full()
            .gap(tokens::BAR_PANEL_GAP)
            .child(volume_card(state, bar, volume))
            .child(brightness_card(state, bar, brightness)),
    );
    col()
        .w_full()
        .h_full()
        .gap(tokens::BAR_PANEL_GAP)
        .child(heading(bar, "Control centre", None))
        .child(grid)
}

/// One radio toggle card.
fn control_card(
    bar: &BarTokens,
    key: &'static str,
    glyph: &'static Icon,
    title: &'static str,
    detail: &str,
    on: bool,
    command: RadioCommand,
) -> El {
    let mut labels = col().grow(1.0).gap(tokens::BAR_LABEL_GAP).child(
        text(String::from(title))
            .font(bar.label_text)
            .color(bar.text),
    );
    labels = labels.child(
        text(detail.to_owned())
            .font(tokens::BAR_DATE_TEXT)
            .color(bar.text_secondary)
            .truncate(),
    );
    row()
        .grow(1.0)
        .h(tokens::BAR_PANEL_ROW_HEIGHT + tokens::BAR_PANEL_ROW_HEIGHT)
        .key(key)
        .radius(tokens::BAR_PANEL_RADIUS / 2.0)
        .fill(if on { bar.hover } else { bar.segment })
        .padding(tokens::BAR_PANEL_PADDING)
        .gap(tokens::BAR_PANEL_GAP)
        .items_center()
        .hit()
        .role("button")
        .label_static(title)
        .help(title)
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut BarState| request_radio(s, command))
        .child(icon(glyph, tokens::BAR_SYSTEM_GLYPH).color(if on {
            bar.accent
        } else {
            bar.text_secondary
        }))
        .child(labels)
}

/// The volume card with down/up steps and a mute toggle.
fn volume_card(state: &BarState, bar: &BarTokens, detail: String) -> El {
    let percent = state.tray.audio.volume_percent;
    let muted = state.tray.audio.muted;
    col()
        .grow(1.0)
        .h(tokens::BAR_PANEL_ROW_HEIGHT + tokens::BAR_PANEL_ROW_HEIGHT)
        .key("control-volume")
        .radius(tokens::BAR_PANEL_RADIUS / 2.0)
        .fill(if muted { bar.segment } else { bar.hover })
        .padding(tokens::BAR_PANEL_PADDING)
        .gap(tokens::BAR_PANEL_GAP)
        .items_center()
        .child(
            row()
                .w_full()
                .gap(tokens::BAR_PANEL_GAP)
                .items_center()
                .child(
                    icon(
                        if muted || !state.tray.audio.available {
                            &icons_material::MUTE
                        } else {
                            &icons_material::VOLUME_UP
                        },
                        tokens::BAR_SYSTEM_GLYPH,
                    )
                    .color(bar.accent),
                )
                .child(
                    text(String::from("Volume"))
                        .font(bar.label_text)
                        .color(bar.text),
                )
                .child(el().grow(1.0))
                .child(
                    row()
                        .key("control-volume-mute")
                        .h(tokens::BAR_ISLAND_TILE)
                        .px(tokens::BAR_PANEL_GAP)
                        .items_center()
                        .hit()
                        .role("button")
                        .label_static("Mute")
                        .focusable(true)
                        .hover(bar.hover)
                        .on_press(|s: &mut BarState| request_audio(s, AudioCommand::ToggleMute))
                        .child(
                            text(detail)
                                .font(tokens::BAR_DATE_TEXT)
                                .color(bar.text_secondary),
                        ),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(tokens::BAR_PANEL_GAP)
                .items_center()
                .child(step_button(
                    bar,
                    "control-volume-down",
                    "-",
                    AudioCommand::VolumeDown,
                ))
                .child(step_button(
                    bar,
                    "control-volume-up",
                    "+",
                    AudioCommand::VolumeUp,
                ))
                .child(el().grow(1.0))
                .child(
                    text(format!("{percent}%"))
                        .font(tokens::BAR_DATE_TEXT)
                        .color(bar.text_secondary),
                ),
        )
}

/// The brightness card with down/up steps.
fn brightness_card(state: &BarState, bar: &BarTokens, detail: String) -> El {
    let percent = state.tray.brightness.percent.unwrap_or(0);
    let down = BrightnessCommand::SetPercent(percent.saturating_sub(10));
    let up = BrightnessCommand::SetPercent(percent.saturating_add(10).min(100));
    col()
        .grow(1.0)
        .h(tokens::BAR_PANEL_ROW_HEIGHT + tokens::BAR_PANEL_ROW_HEIGHT)
        .key("control-brightness")
        .radius(tokens::BAR_PANEL_RADIUS / 2.0)
        .fill(if state.tray.brightness.supported {
            bar.hover
        } else {
            bar.segment
        })
        .padding(tokens::BAR_PANEL_PADDING)
        .gap(tokens::BAR_PANEL_GAP)
        .items_center()
        .child(
            row()
                .w_full()
                .gap(tokens::BAR_PANEL_GAP)
                .items_center()
                .child(icon(&icons_material::SUN, tokens::BAR_SYSTEM_GLYPH).color(bar.accent))
                .child(
                    text(String::from("Brightness"))
                        .font(bar.label_text)
                        .color(bar.text),
                )
                .child(el().grow(1.0))
                .child(
                    text(detail)
                        .font(tokens::BAR_DATE_TEXT)
                        .color(bar.text_secondary),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(tokens::BAR_PANEL_GAP)
                .items_center()
                .child(brightness_step(bar, "control-brightness-down", "-", down))
                .child(brightness_step(bar, "control-brightness-up", "+", up)),
        )
}

/// One small volume step target.
fn step_button(
    bar: &BarTokens,
    key: &'static str,
    label: &'static str,
    command: AudioCommand,
) -> El {
    el().size(tokens::BAR_SYSTEM_TARGET, tokens::BAR_ISLAND_TILE)
        .key(key)
        .radius(tokens::BAR_ISLAND_TILE_RADIUS)
        .fill(bar.segment)
        .center()
        .hit()
        .role("button")
        .label_static(label)
        .focusable(true)
        .hover(bar.hover)
        .on_press(move |s: &mut BarState| request_audio(s, command))
        .child(
            text(String::from(label))
                .font(bar.label_text)
                .color(bar.text),
        )
}

/// One small brightness step target.
fn brightness_step(
    bar: &BarTokens,
    key: &'static str,
    label: &'static str,
    command: BrightnessCommand,
) -> El {
    el().size(tokens::BAR_SYSTEM_TARGET, tokens::BAR_ISLAND_TILE)
        .key(key)
        .radius(tokens::BAR_ISLAND_TILE_RADIUS)
        .fill(bar.segment)
        .center()
        .hit()
        .role("button")
        .label_static(label)
        .focusable(true)
        .hover(bar.hover)
        .on_press(move |s: &mut BarState| request_brightness(s, command))
        .child(
            text(String::from(label))
                .font(bar.label_text)
                .color(bar.text),
        )
}

/// The bell's notification panel.
fn notifications_panel(state: &BarState, bar: &BarTokens) -> El {
    let tray = &state.tray;
    let mut list = col().w_full().gap(tokens::BAR_PANEL_GAP);
    if tray.notifications.access != NotificationAccess::Allowed {
        list = list.child(
            text(
                tray.notifications
                    .reason
                    .clone()
                    .unwrap_or_else(|| tray.notifications_label()),
            )
            .font(bar.label_text)
            .color(bar.text_secondary),
        );
    } else if tray.notifications.items.is_empty() {
        list = list.child(
            text(String::from("No notifications"))
                .font(bar.label_text)
                .color(bar.text_secondary),
        );
    } else {
        for item in tray
            .notifications
            .items
            .iter()
            .take(tokens::BAR_PREVIEW_ROWS * 2)
        {
            let time = openotch_platform::clock::format_hm_ampm(item.clock_hour, item.clock_minute);
            list = list.child(
                col()
                    .w_full()
                    .padding(tokens::BAR_PANEL_GAP)
                    .radius(tokens::BAR_ISLAND_TILE_RADIUS)
                    .fill(bar.segment)
                    .gap(tokens::BAR_LABEL_GAP)
                    .child(
                        text(item.title.clone())
                            .font(bar.label_text)
                            .color(bar.text)
                            .truncate(),
                    )
                    .child(
                        text(format!("{}  {time}", item.app_name))
                            .font(tokens::BAR_DATE_TEXT)
                            .color(bar.text_secondary)
                            .truncate(),
                    ),
            );
        }
    }
    col()
        .w_full()
        .h_full()
        .gap(tokens::BAR_PANEL_GAP)
        .child(heading(
            bar,
            "Notifications",
            Some(tray.notifications_label()),
        ))
        .child(list)
}

/// The clock's calendar panel.
fn calendar_panel(state: &BarState, bar: &BarTokens) -> El {
    let today = state
        .date_label
        .split(',')
        .next()
        .unwrap_or(&state.date_label)
        .to_owned();
    let weekdays = [
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
        "Sunday",
    ];
    let mut week = row().w_full().gap(tokens::BAR_LABEL_GAP);
    for day in weekdays {
        let active = day == today;
        week =
            week.child(
                el().grow(1.0)
                    .h(tokens::BAR_PANEL_ROW_HEIGHT)
                    .key(format!("calendar-{day}"))
                    .radius(tokens::BAR_ISLAND_TILE_RADIUS)
                    .fill(if active {
                        bar.hover
                    } else {
                        tokens::TRANSPARENT
                    })
                    .center()
                    .child(text(day[..3].to_owned()).font(tokens::BAR_DATE_TEXT).color(
                        if active {
                            bar.accent
                        } else {
                            bar.text_secondary
                        },
                    )),
            );
    }
    col()
        .w_full()
        .h_full()
        .gap(tokens::BAR_PANEL_GAP)
        .child(heading(bar, "Calendar", Some(state.date_label.clone())))
        .child(week)
        .child(
            text(String::from("No events today"))
                .font(bar.label_text)
                .color(bar.text_secondary),
        )
}

/// The overflow panel: the apps that did not fit the middle island.
fn overflow_panel(state: &BarState, bar: &BarTokens, frame: &IslandFrame) -> El {
    let capacity = app_capacity(frame.middle.width);
    let (_, overflow) = split_order(state.apps.ordered(), capacity);
    let mut list = col().w_full().gap(tokens::BAR_PANEL_GAP);
    if overflow.is_empty() {
        list = list.child(
            text(String::from("Every app is already on the dock"))
                .font(bar.label_text)
                .color(bar.text_secondary),
        );
    }
    for index in overflow {
        if let Some(app) = entry(state, index) {
            list = list.child(panel_app_row(state, bar, index, app, "overflow-app"));
        }
    }
    col()
        .w_full()
        .h_full()
        .gap(tokens::BAR_PANEL_GAP)
        .child(heading(bar, "More apps", None))
        .child(list)
}

/// The app's labelled window preview, or the honest fallback when it has none.
fn preview(state: &BarState, bar: &BarTokens, middle: Rect) -> Option<El> {
    if state.menu.is_some() || state.flyout.is_open() {
        return None;
    }
    let index = state.hovered?;
    let app = entry(state, index)?;
    let rows = app.windows.len().clamp(1, tokens::BAR_PREVIEW_ROWS);
    let height = tokens::BAR_DOCK_LABEL_HEIGHT
        + tokens::BAR_PANEL_PADDING * 2.0
        + tokens::BAR_PANEL_GAP
        + rows as f32 * tokens::BAR_PANEL_ACTION_HEIGHT
        + rows.saturating_sub(1) as f32 * tokens::BAR_LABEL_GAP;
    let width = tokens::BAR_PREVIEW_WIDTH;
    let x =
        (middle.center_x() - width / 2.0).clamp(0.0, (state.bar_width.max(width) - width).max(0.0));
    let y = (middle.y - tokens::BAR_PANEL_ANCHOR_GAP - height).max(0.0);
    let mut rows_column = col().w_full().gap(tokens::BAR_LABEL_GAP);
    if app.windows.is_empty() {
        rows_column = rows_column.child(
            text(String::from("No open windows"))
                .font(tokens::BAR_DATE_TEXT)
                .color(bar.text_secondary),
        );
    } else {
        for window in app.windows.iter().take(tokens::BAR_PREVIEW_ROWS) {
            let title = if window.minimized {
                format!("{} (minimized)", window.title)
            } else {
                window.title.clone()
            };
            rows_column = rows_column.child(
                row()
                    .w_full()
                    .h(tokens::BAR_PANEL_ACTION_HEIGHT)
                    .px(tokens::BAR_PANEL_PADDING)
                    .gap(tokens::BAR_PANEL_GAP)
                    .items_center()
                    .radius(tokens::BAR_ISLAND_TILE_RADIUS)
                    .fill(bar.segment)
                    .child(
                        text(title)
                            .font(tokens::BAR_DATE_TEXT)
                            .color(bar.text)
                            .truncate(),
                    ),
            );
        }
    }
    Some(
        col()
            .absolute(x, y)
            .w(width)
            .radius(tokens::BAR_PANEL_RADIUS)
            .fill(menu_fill(bar))
            .border(tokens::BAR_DOCK_RIM_WIDTH, bar.rim)
            .box_shadow(bar.shadow)
            .padding(tokens::BAR_PANEL_PADDING)
            .gap(tokens::BAR_PANEL_GAP)
            .key("island-preview")
            .hit()
            .child(
                text(app.name.clone())
                    .font(tokens::BAR_DOCK_LABEL_TEXT)
                    .color(bar.text),
            )
            .child(rows_column),
    )
}

/// The app jump menu: open, pin/unpin and close.
fn jump_menu(state: &BarState, bar: &BarTokens, middle: Rect) -> Option<El> {
    let menu = state.menu.as_ref()?;
    let app_id = menu.app.as_ref()?;
    let app = state
        .apps
        .snapshot
        .apps
        .iter()
        .find(|app| &app.id == app_id)?;
    let hwnd = app.windows.first().map_or(0, |window| window.hwnd);
    let id = app.id.clone();
    let pinned = state.apps.is_pinned(app_id);
    let height = tokens::BAR_PANEL_PADDING * 2.0
        + tokens::BAR_DOCK_LABEL_HEIGHT
        + tokens::BAR_PANEL_GAP
        + tokens::BAR_PANEL_ACTION_HEIGHT * 3.0
        + tokens::BAR_LABEL_GAP * 2.0;
    let width = tokens::BAR_JUMP_WIDTH;
    let x = (menu.x - width / 2.0).clamp(0.0, (state.bar_width.max(width) - width).max(0.0));
    let y = (menu.y - height - tokens::BAR_PANEL_ANCHOR_GAP)
        .max(middle.y - height - tokens::BAR_PANEL_ANCHOR_GAP)
        .max(0.0);
    let open_id = id.clone();
    let close_id = id.clone();
    let pin_id = id;
    let mut menu_column = col()
        .absolute(x, y)
        .w(width)
        .radius(tokens::BAR_PANEL_RADIUS)
        .fill(menu_fill(bar))
        .border(tokens::BAR_DOCK_RIM_WIDTH, bar.rim)
        .box_shadow(bar.shadow)
        .padding(tokens::BAR_PANEL_PADDING)
        .gap(tokens::BAR_LABEL_GAP)
        .key("island-jump-menu")
        .hit()
        .child(
            text(app.name.clone())
                .font(tokens::BAR_DOCK_LABEL_TEXT)
                .color(bar.text)
                .truncate(),
        );
    menu_column = menu_column
        .child(action_row(
            bar,
            "jump-open",
            "Open",
            false,
            move |s: &mut BarState| {
                activate(s, open_id.clone(), hwnd);
            },
        ))
        .child(action_row(
            bar,
            "jump-pin",
            if pinned {
                "Unpin from dock"
            } else {
                "Pin to dock"
            },
            pinned,
            move |s: &mut BarState| {
                s.apps.toggle_pin(&pin_id);
                s.menu = None;
            },
        ))
        .child(action_row(
            bar,
            "jump-close",
            "Close",
            false,
            move |s: &mut BarState| {
                close_app(s, close_id.clone(), hwnd);
            },
        ));
    Some(menu_column)
}

/// One jump-menu action row.
fn action_row(
    bar: &BarTokens,
    key: &'static str,
    label: &'static str,
    active: bool,
    action: impl Fn(&mut BarState) + 'static,
) -> El {
    row()
        .w_full()
        .h(tokens::BAR_PANEL_ACTION_HEIGHT)
        .key(key)
        .radius(tokens::BAR_ISLAND_TILE_RADIUS)
        .px(tokens::BAR_PANEL_PADDING)
        .items_center()
        .hit()
        .role("button")
        .label_static(label)
        .focusable(true)
        .hover(bar.hover)
        .press_scale(tokens::PRESS_SCALE)
        .on_press(move |s: &mut BarState| action(s))
        .child(
            text(String::from(label))
                .font(bar.label_text)
                .color(if active { bar.accent } else { bar.text }),
        )
}

/// Post one close request from the jump menu.
fn close_app(state: &mut BarState, app: AppId, hwnd: i64) {
    state.menu = None;
    state.hovered = None;
    if hwnd == 0 {
        state.notice = Some(String::from("This app has no window to close"));
        return;
    }
    match &state.apps_tx {
        Some(tx) => {
            if tx.send(AppsCommand::Close { app, hwnd }).is_err() {
                state.notice = Some(String::from("The app worker has stopped"));
            }
        }
        None => state.notice = Some(String::from("App closing is unavailable in this run")),
    }
}

/// Ask the radio worker to change one radio.
fn request_radio(state: &mut BarState, command: RadioCommand) {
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
fn request_audio(state: &mut BarState, command: AudioCommand) {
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
fn request_brightness(state: &mut BarState, command: BrightnessCommand) {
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
