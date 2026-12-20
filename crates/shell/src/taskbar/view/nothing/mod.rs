//! The Nothing bar: a centred app capsule and a right-edge tray capsule.
//!
//! Two opaque content-width capsules (46 DIP high, 23 DIP corners,
//! `NOTHING_BODY` fill and a 1 DIP hairline) sit side by side. The app capsule
//! carries a 36 x 36 plate for Start, Search, each app and the overflow slot;
//! the tray capsule carries the chevron, status targets, clock and
//! show-desktop sliver, right-aligned to the display edge. App artwork is the
//! real extracted icon, never tinted or monogrammed; a missing icon falls back
//! to the 20 DIP folder glyph in secondary ink. State is the single Nothing
//! red: a 4 DIP dot while running and a 12 x 4 capsule while foreground.
//!
//! Every geometry decision is pure: [`anchors`] computes the exact display
//! rectangles the view paints, and [`layers`] mounts the shared panel host,
//! power menu, jump menu and window preview as display-coordinate siblings of
//! the capsules.

use openotch_platform::taskbar::AppEntry;
use openotch_ui::rune::{El, Tx, col, el, icon, row, text};
use openotch_ui::theme::BarTokens;
use openotch_ui::{icons_nothing, tokens};

use crate::config::{SearchAffordance, TaskbarLayout};
use crate::taskbar::flyout::{FlyoutEvent, FlyoutKind, FlyoutState, step as flyout_step};
use crate::taskbar::geometry::Rect;
use crate::taskbar::panels::open_panel;
use crate::taskbar::{BarState, MenuState};
use openotch_platform::search::SearchEngine;

use super::{app_button, app_target, entry, roster_empty, roster_note};

mod layers;
mod tray;

pub(crate) use layers::{app_plate_centre, app_plate_rect, layers};

/// The display-local rectangles of the Nothing bar's targets.
///
/// Coordinates are display-local points, the same space the overlay paints in:
/// the capsules sit `edge_inset` above the bottom edge and `anchor.y` is the
/// panel host's anchor line. Tray-only fields are zero rectangles when the
/// display does not own the tray.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Anchors {
    /// The app capsule: Start, Search, apps and overflow.
    pub capsule: Rect,
    /// The right-aligned tray, clock and show-desktop capsule.
    pub tray_capsule: Rect,
    /// The Start plate.
    pub start: Rect,
    /// The Search plate (or the wider search field when enabled).
    pub search: Rect,
    /// The tray run inside the capsule.
    pub tray: Rect,
    /// The hidden-icons chevron target.
    pub chevron: Rect,
    /// The Wi-Fi target.
    pub wifi: Rect,
    /// The volume target.
    pub volume: Rect,
    /// The battery target.
    pub battery: Rect,
    /// The notification bell target.
    pub bell: Rect,
    /// The clock column target.
    pub clock: Rect,
    /// The show-desktop sliver.
    pub show_desktop: Rect,
    /// The `...` overflow plate, when the roster overflows the capsule.
    pub overflow: Option<Rect>,
    /// The power target anchor, when a bar-level power control exists.
    ///
    /// The N1 bar has no separate power plate: the power menu lives in the
    /// Start footer, so this stays `None`.
    pub power: Option<Rect>,
}

/// Float slack so an exact app-capacity division never floors one slot short.
const CAPACITY_EPSILON: f32 = 0.0001;

/// The pure capsule plan shared by the view and [`anchors`].
struct Plan {
    anchors: Anchors,
    visible: Vec<usize>,
    note: bool,
}

/// The display-local rectangles of the Nothing bar's targets.
///
/// Pure: it reads `state` and the dock-size scaled bar tokens and never
/// touches layout or I/O.
#[must_use]
pub(crate) fn anchors(state: &BarState, _bar: &BarTokens) -> Anchors {
    let bar = crate::taskbar::dock_scale::nothing_bar_tokens(state);
    plan(state, &bar).anchors
}

/// A panel anchor rectangle at the capsule top edge.
///
/// A plate is centred inside the 46 DIP capsule, so its own top edge sits five
/// points lower. Panels always anchor to the capsule top so their room is
/// 478/658/682 at the adaptive overlay heights instead of shrinking by five.
pub(super) fn panel_anchor(rect: Rect, capsule_y: f32) -> Rect {
    Rect::new(rect.x, capsule_y, rect.width, rect.height)
}

/// Compute the two capsules, plates, tray and state anchors for one bar state.
///
/// The app capsule is centred on `Centered` or leading on `Split`, then
/// clamped left of the tray capsule. When the roster cannot fit the space
/// beside the tray capsule the visible app capacity shrinks to an overflow
/// plate; if even that cannot fit the capsule falls back to Start+Search and
/// finally Start alone so no control leaves the display or overlaps the tray.
fn plan(state: &BarState, bar: &BarTokens) -> Plan {
    let display_width = if state.bar_width.is_finite() && state.bar_width > 0.0 {
        state.bar_width
    } else {
        bar.width
    };
    let plate = bar.tile_size;
    let plate_h = bar.button_height;
    let pad = bar.padding;
    let gap = bar.gap;
    let capsule_y = (state.bar_height - state.edge_inset - bar.height).max(0.0);
    let tray_shown = state.is_primary && state.taskbar_tray;
    let tray_content = if tray_shown {
        super::tray_width(bar)
    } else {
        0.0
    };
    let tray_capsule_w = if tray_shown {
        tray_content + pad * 2.0
    } else {
        0.0
    };
    let tray_capsule = if tray_shown {
        Rect::new(
            (display_width - tokens::NOTHING_BAR_EDGE_MARGIN - tray_capsule_w).max(0.0),
            capsule_y,
            tray_capsule_w,
            bar.height,
        )
    } else {
        Rect::default()
    };
    let cluster_limit = if tray_capsule.width > 0.0 {
        (tray_capsule.x - tokens::NOTHING_BAR_CLUSTER_GAP).max(0.0)
    } else {
        display_width
    };
    let available_content = (cluster_limit - pad * 2.0).max(0.0);
    let requested_search = state.search_affordance != SearchAffordance::Hide;
    let search_w = match state.search_affordance {
        SearchAffordance::Field => tokens::NOTHING_BAR_MENU_WIDTH,
        SearchAffordance::Icon => plate,
        SearchAffordance::Hide => 0.0,
    };
    let with_search = plate
        + if requested_search {
            gap + search_w
        } else {
            0.0
        };
    let search_visible = requested_search && with_search <= available_content;
    let controls_width = if search_visible { with_search } else { plate };
    let mut visible = Vec::new();
    let mut overflow = false;
    let mut note = false;
    let mut main_width = controls_width;
    if roster_empty(state) {
        note = controls_width + gap + tokens::NOTHING_NOTE_WIDTH <= available_content;
        if note {
            main_width += gap + tokens::NOTHING_NOTE_WIDTH;
        }
    } else {
        let order = super::ordered(state);
        let count = order.len();
        let pitch = plate + gap;
        let capacity = if available_content >= controls_width && pitch > 0.0 {
            (((available_content - controls_width) / pitch + CAPACITY_EPSILON)
                .floor()
                .max(0.0) as usize)
                .min(tokens::BAR_APP_CAPACITY_MAX)
        } else {
            0
        };
        if count > 0 && capacity >= count {
            visible = order;
            main_width = controls_width + count as f32 * pitch;
        } else if count > 0 && capacity > 0 {
            visible = order.into_iter().take(capacity - 1).collect();
            overflow = true;
            main_width = controls_width + capacity as f32 * pitch;
        }
    }
    let capsule_width = main_width + pad * 2.0;
    let centered_x = ((display_width - capsule_width) / 2.0).max(0.0);
    let max_x = (cluster_limit - capsule_width).max(0.0);
    let capsule_x = match state.layout {
        TaskbarLayout::Centered => centered_x.min(max_x),
        TaskbarLayout::Split => 0.0,
    };
    let capsule = Rect::new(capsule_x, capsule_y, capsule_width, bar.height);
    let inner_x = capsule_x + pad;
    let plate_y = capsule_y + (bar.height - plate_h) / 2.0;

    let start = Rect::new(inner_x, plate_y, plate, plate_h);
    let search = if search_visible {
        let search_x = inner_x + plate + gap;
        Rect::new(search_x, plate_y, search_w, plate_h)
    } else {
        Rect::default()
    };
    let overflow_rect = if overflow {
        let overflow_x = inner_x + controls_width + visible.len() as f32 * (plate + gap) + gap;
        Some(Rect::new(overflow_x, plate_y, plate, plate_h))
    } else {
        None
    };

    let mut anchors = Anchors {
        capsule,
        tray_capsule,
        start,
        search,
        overflow: overflow_rect,
        ..Anchors::default()
    };
    if tray_capsule.width > 0.0 {
        let tray_x = tray_capsule.x + pad;
        let tray_y = capsule_y + (bar.height - bar.tray_height) / 2.0;
        anchors.tray = Rect::new(tray_x, tray_y, tray_content, bar.tray_height);
        let mut target_x = tray_x;
        for slot in [
            &mut anchors.chevron,
            &mut anchors.wifi,
            &mut anchors.volume,
            &mut anchors.battery,
            &mut anchors.bell,
        ] {
            *slot = Rect::new(target_x, tray_y, bar.tray_target, bar.tray_height);
            target_x += bar.tray_target + bar.tray_gap;
        }
        let clock_x = tray_x + 5.0 * bar.tray_target + 4.0 * bar.tray_gap + bar.tray_section_gap;
        anchors.clock = Rect::new(clock_x, tray_y, bar.clock_width, bar.tray_height);
        let sliver_x = clock_x + bar.clock_width + bar.tray_section_gap;
        anchors.show_desktop = Rect::new(sliver_x, tray_y, bar.show_desktop_width, bar.tray_height);
    }
    Plan {
        anchors,
        visible,
        note,
    }
}

/// The visible and hidden app indices under the split-capsule plan.
///
/// The hidden list is the ordered roster behind the overflow plate, so the
/// overflow panel and plate centres follow the capsule capacity instead of the
/// legacy whole-bar capacity.
pub(super) fn app_plan(state: &BarState) -> (Vec<usize>, Vec<usize>) {
    let bar = crate::taskbar::dock_scale::nothing_bar_tokens(state);
    let plan = plan(state, &bar);
    let hidden = if plan.anchors.overflow.is_some() {
        super::ordered(state)
            .into_iter()
            .skip(plan.visible.len())
            .collect()
    } else {
        Vec::new()
    };
    (plan.visible, hidden)
}

/// The 3 x 3 Nothing Start mark: nine 3 DIP dots on a 7 DIP pitch.
///
/// The 17 DIP box is `3 * 3 + 2 * 4` gap, so the grids read as the dot-matrix
/// identity without borrowing the Windows logo.
#[must_use]
pub(crate) fn start_mark() -> El {
    let gap = tokens::NOTHING_START_MARK_PITCH - tokens::NOTHING_START_MARK_DOT;
    let mut mark = col()
        .size(
            tokens::NOTHING_START_MARK_BOX,
            tokens::NOTHING_START_MARK_BOX,
        )
        .key("start-mark")
        .gap(gap)
        .items_center()
        .justify_center();
    for _ in 0..tokens::NOTHING_START_MARK_GRID {
        let mut line = row().gap(gap).items_center();
        for _ in 0..tokens::NOTHING_START_MARK_GRID {
            line = line.child(
                el().size(
                    tokens::NOTHING_START_MARK_DOT,
                    tokens::NOTHING_START_MARK_DOT,
                )
                .radius(tokens::NOTHING_START_MARK_DOT / 2.0)
                .fill(tokens::NOTHING_TEXT),
            );
        }
        mark = mark.child(line);
    }
    mark
}

/// The tray's short uppercase date: `Sunday, December 6` -> `SUN, DEC 6`.
///
/// Pure and allocation-light: an unparseable label is uppercased unchanged.
#[must_use]
pub(crate) fn nothing_date(label: &str) -> String {
    let Some((weekday, rest)) = label.split_once(',') else {
        return label.trim().to_ascii_uppercase();
    };
    let mut parts = rest.split_whitespace();
    let (Some(month), Some(day)) = (parts.next(), parts.next()) else {
        return label.trim().to_ascii_uppercase();
    };
    let weekday: String = weekday
        .trim()
        .chars()
        .take(3)
        .collect::<String>()
        .to_ascii_uppercase();
    let month: String = month
        .chars()
        .take(3)
        .collect::<String>()
        .to_ascii_uppercase();
    format!("{weekday}, {month} {day}")
}

/// A zero-height horizontal spacer of the measured gap width.
fn spacer(width: f32) -> El {
    el().w(width)
}

/// The Nothing state mark on one app plate.
///
/// A foreground app gets a 12 x 4 red capsule; a running app gets a 4 DIP red
/// dot; a pinned-only app gets none. Both marks are centred on the plate bottom
/// with a 3 DIP inset, in the signature Nothing red.
pub(super) fn state_mark(bar: &BarTokens, entry: &AppEntry, width: f32, height: f32) -> Option<El> {
    if entry.foreground {
        let capsule_w = tokens::NOTHING_STATE_CAPSULE_W;
        let capsule_h = tokens::NOTHING_STATE_CAPSULE_H;
        return Some(
            el().size(capsule_w, capsule_h)
                .radius(capsule_h / 2.0)
                .fill(bar.live)
                .absolute(
                    (width - capsule_w) / 2.0,
                    height - tokens::NOTHING_STATE_INSET - capsule_h,
                ),
        );
    }
    if entry.running {
        let dot = tokens::NOTHING_STATE_DOT;
        return Some(
            el().size(dot, dot)
                .radius(dot / 2.0)
                .fill(bar.live)
                .absolute(
                    (width - dot) / 2.0,
                    height - tokens::NOTHING_STATE_INSET - dot,
                ),
        );
    }
    None
}

/// The Start plate: a dark plate carrying the 3 x 3 dot mark.
fn start_target(bar: &BarTokens, anchor: Rect) -> El {
    plate(bar, "bar-start", "Start")
        .on_press_tx(move |s: &mut BarState, tx: &mut Tx| {
            open_panel(s, FlyoutKind::Start, anchor);
            tx.focus_when_shown("start-search-field", false);
        })
        .child(start_mark())
}

/// The Search plate, or the wider search field when that affordance is on.
fn search_target(state: &BarState, bar: &BarTokens, _anchor: Rect) -> El {
    if state.search_affordance == SearchAffordance::Field {
        let typed = state.search_text.clone();
        let label = if typed.is_empty() {
            String::from("Search")
        } else {
            typed.clone()
        };
        let accessible = match state.search_engine {
            SearchEngine::HyperSearch => format!("Search HyperSearch: {label}"),
            SearchEngine::Windows => format!("Search Windows: {label}"),
        };
        return row()
            .key("bar-search-field")
            .w(tokens::NOTHING_BAR_MENU_WIDTH)
            .h(bar.button_height)
            .radius(bar.tile_radius)
            .fill(bar.chip)
            .px(bar.padding)
            .gap(bar.gap)
            .items_center()
            .hit()
            .role("textbox")
            .label(accessible)
            .help(label.clone())
            .focusable(true)
            .hover(bar.hover)
            .hover_motion(bar.hover_motion, bar.hover_motion)
            .press_scale(tokens::PRESS_SCALE)
            .press_motion(bar.press_motion, bar.press_motion)
            .press(bar.press)
            .on_press_tx(move |s: &mut BarState, _tx: &mut Tx| {
                let seed = s.search_text.clone();
                s.open_search_entry(Some(seed));
            })
            .child(
                icon(&icons_nothing::SEARCH, tokens::NOTHING_RAIL_GLYPH).color(bar.text_secondary),
            )
            .child(
                text(label)
                    .font(bar.label_text)
                    .color(if typed.is_empty() {
                        bar.text_secondary
                    } else {
                        bar.text
                    })
                    .truncate(),
            );
    }
    plate(bar, "bar-search", "Search")
        .on_press(|s: &mut BarState| {
            s.open_search_entry(None);
        })
        .child(icon(&icons_nothing::SEARCH, tokens::NOTHING_RAIL_GLYPH).color(bar.text))
}

/// One 40 x 40 r20 Nothing plate with the shared press, focus and hit semantics.
fn plate(bar: &BarTokens, key: &'static str, label: &'static str) -> El {
    el().size(bar.tile_size, bar.button_height)
        .key(key)
        .center()
        .radius(bar.tile_radius)
        .fill(bar.chip)
        .press(bar.press)
        .hit()
        .role("button")
        .label_static(label)
        .help(label)
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
}

/// The `...` overflow plate; a press opens or closes the shared overflow panel.
fn overflow_target(state: &BarState, bar: &BarTokens, anchor: Rect) -> El {
    let open = matches!(state.flyout, FlyoutState::Overflow { .. });
    row()
        .size(bar.tile_size, bar.button_height)
        .key("bar-overflow")
        .center()
        .radius(bar.tile_radius)
        .fill(bar.chip)
        .press(bar.press)
        .hit()
        .role("button")
        .label_static("More apps")
        .help("More apps")
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut BarState| {
            if matches!(s.flyout, FlyoutState::Overflow { .. }) {
                s.flyout.close();
            } else {
                open_panel(s, FlyoutKind::Overflow, anchor);
            }
        })
        .child(
            text(String::from("..."))
                .font(bar.label_text)
                .color(if open { bar.accent } else { bar.text_secondary }),
        )
}

/// One opaque Nothing hairline capsule at its display-local plan rectangle.
///
/// The capsule is its own hit target: pressing its background dismisses an
/// open panel and a secondary press opens the bar context menu, matching the
/// single-capsule behaviour before the split.
fn capsule_shell(bar: &BarTokens, rect: Rect, key: &'static str) -> El {
    row()
        .absolute(rect.x, 0.0)
        .w(rect.width)
        .h(rect.height)
        .key(key)
        .radius(bar.radius)
        .fill(bar.body)
        .border(tokens::NOTHING_HAIRLINE_WIDTH, bar.rim)
        .clip_rounded(bar.radius)
        .px(bar.padding)
        .items_center()
        .hit()
        .on_press(|s: &mut BarState| {
            s.menu = None;
            let (next, _) = flyout_step(&s.flyout, FlyoutEvent::PressBar);
            s.flyout = next;
            s.tray_overflow.clear_transient();
            s.close_power_menu();
            s.close_account_menu();
        })
        .on_secondary_press(|s: &mut BarState, press, _tx| {
            s.menu = Some(MenuState {
                x: press.x,
                y: press.y,
                app: None,
            });
            s.hovered = None;
            s.flyout.close();
            s.tray_overflow.clear_transient();
            s.close_account_menu();
            s.arm_focus();
        })
}

/// The Nothing body: the app capsule and the right-edge tray capsule at their
/// pure display rectangles inside a full-width `bar.height` band.
pub(super) fn body(state: &BarState, bar: &BarTokens) -> El {
    let plan = plan(state, bar);
    let layout = plan.anchors;
    let mut app = capsule_shell(bar, layout.capsule, "bar-body");
    app = app.child(start_target(
        bar,
        panel_anchor(layout.start, layout.capsule.y),
    ));
    if layout.search.width > 0.0 {
        app = app.child(spacer(bar.gap)).child(search_target(
            state,
            bar,
            panel_anchor(layout.search, layout.capsule.y),
        ));
    }
    if plan.note {
        app = app.child(spacer(bar.gap)).child(
            text(roster_note(state))
                .font(bar.label_text)
                .color(bar.text_secondary)
                .w(tokens::NOTHING_NOTE_WIDTH)
                .truncate(),
        );
    } else if !roster_empty(state) {
        for index in plan.visible {
            if let Some(app_entry) = entry(state, index) {
                let target = app_target(state, app_entry, bar);
                let app_id = app_entry.id.clone();
                let hover_rect = app_plate_rect(state, bar, index);
                let button = app_button(state, index, app_entry, bar, target, hover_rect)
                    .on_secondary_press(move |s: &mut BarState, press, _tx| {
                        s.menu = Some(MenuState {
                            x: press.x,
                            y: press.y,
                            app: Some(app_id.clone()),
                        });
                        s.hovered = None;
                        s.flyout.close();
                        s.close_power_menu();
                        s.close_account_menu();
                        s.arm_focus();
                    });
                app = app.child(spacer(bar.gap)).child(button);
            }
        }
        if let Some(overflow) = layout.overflow {
            app = app.child(spacer(bar.gap)).child(overflow_target(
                state,
                bar,
                panel_anchor(overflow, layout.capsule.y),
            ));
        }
    }
    let mut root = el().w_full().h(bar.height).key("bar-nothing-root");
    root = root.child(app);
    if layout.tray_capsule.width > 0.0 {
        let tray_capsule = capsule_shell(bar, layout.tray_capsule, "bar-tray-capsule")
            .child(tray::tray_row(state, bar, &layout));
        root = root.child(tray_capsule);
    }
    root
}
