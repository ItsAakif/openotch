//! The Nothing bar: one opaque content-width capsule of dark plates.
//!
//! A single capsule (52 DIP high, 26 DIP corners, `NOTHING_BODY` fill and a
//! 1 DIP hairline) carries a 40 x 40 plate for Start, Search, each app and the
//! overflow slot, then the tray inside the same capsule. App artwork is the
//! real extracted icon, never tinted or monogrammed; a missing icon falls back
//! to the 20 DIP folder glyph in secondary ink. State is the single Nothing
//! red: a 4 DIP dot while running and a 12 x 4 capsule while foreground.
//!
//! Every geometry decision is pure: [`anchors`] computes the exact display
//! rectangles the view paints, and [`layers`] mounts the shared panel host,
//! power menu, jump menu and window preview as display-coordinate siblings of
//! the capsule.

use openotch_platform::taskbar::AppEntry;
use openotch_ui::rune::{El, Tx, col, el, icon, row, text};
use openotch_ui::theme::BarTokens;
use openotch_ui::{icons_nothing, tokens};

use crate::config::TaskbarLayout;
use crate::taskbar::flyout::{FlyoutKind, FlyoutState};
use crate::taskbar::geometry::Rect;
use crate::taskbar::panels::open_panel;
use crate::taskbar::{BarState, MenuState};

use super::{app_button, app_plan, app_target, entry, roster_empty, roster_note};

mod layers;
mod tray;

pub(crate) use layers::{app_plate_centre, layers};

/// The display-local rectangles of the Nothing bar's targets.
///
/// Coordinates are display-local points, the same space the overlay paints in:
/// the capsule sits `edge_inset` above the bottom edge and `anchor.y` is the
/// panel host's anchor line. Tray-only fields are zero rectangles when the
/// display does not own the tray.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Anchors {
    /// The whole single capsule.
    pub capsule: Rect,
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

/// The pure capsule plan shared by the view and [`anchors`].
struct Plan {
    anchors: Anchors,
    visible: Vec<usize>,
}

/// The display-local rectangles of the Nothing bar's targets.
///
/// Pure: it reads `state` and `bar` and never touches layout or I/O.
#[must_use]
pub(crate) fn anchors(state: &BarState, bar: &BarTokens) -> Anchors {
    plan(state, bar).anchors
}

/// A panel anchor rectangle at the capsule top edge.
///
/// A plate is centred inside the 52 DIP capsule, so its own top edge sits six
/// points lower. Panels always anchor to the capsule top so their room is
/// 472/652/676 at the adaptive overlay heights instead of shrinking by six.
pub(super) fn panel_anchor(rect: Rect, capsule_y: f32) -> Rect {
    Rect::new(rect.x, capsule_y, rect.width, rect.height)
}

/// Compute the capsule, plates, tray and state anchors for one bar state.
fn plan(state: &BarState, bar: &BarTokens) -> Plan {
    let (visible, overflow) = app_plan(state);
    let display_width = state.bar_width;
    let plate = bar.tile_size;
    let plate_h = bar.button_height;
    let search_w = if state.search_bar {
        tokens::NOTHING_BAR_MENU_WIDTH
    } else {
        plate
    };
    let empty = roster_empty(state);
    let tray_width = if state.is_primary {
        super::tray_width(bar)
    } else {
        0.0
    };
    let main_width = plate
        + bar.gap
        + search_w
        + if empty {
            bar.gap + tokens::NOTHING_NOTE_WIDTH
        } else {
            let plates = visible.len() + usize::from(!overflow.is_empty());
            if plates == 0 {
                0.0
            } else {
                bar.gap + plates as f32 * plate + plates.saturating_sub(1) as f32 * bar.gap
            }
        };
    let content_width = main_width
        + if state.is_primary {
            bar.tray_section_gap + tray_width
        } else {
            0.0
        };
    let capsule_width = content_width + bar.padding * 2.0;
    let capsule_x = match state.layout {
        TaskbarLayout::Centered => ((display_width - capsule_width) / 2.0).max(0.0),
        TaskbarLayout::Split => 0.0,
    };
    let capsule_y = (state.bar_height - state.edge_inset - bar.height).max(0.0);
    let capsule = Rect::new(capsule_x, capsule_y, capsule_width, bar.height);
    let inner_x = capsule_x + bar.padding;
    let plate_y = capsule_y + (bar.height - plate_h) / 2.0;

    let start = Rect::new(inner_x, plate_y, plate, plate_h);
    let search_x = inner_x + plate + bar.gap;
    let search = Rect::new(search_x, plate_y, search_w, plate_h);
    let overflow_rect = if overflow.is_empty() {
        None
    } else {
        let overflow_x = search_x + search_w + visible.len() as f32 * (bar.gap + plate) + bar.gap;
        Some(Rect::new(overflow_x, plate_y, plate, plate_h))
    };

    let mut anchors = Anchors {
        capsule,
        start,
        search,
        overflow: overflow_rect,
        ..Anchors::default()
    };
    if state.is_primary {
        let tray_x = inner_x + main_width + bar.tray_section_gap;
        let tray_y = capsule_y + (bar.height - bar.tray_height) / 2.0;
        anchors.tray = Rect::new(tray_x, tray_y, tray_width, bar.tray_height);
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
    Plan { anchors, visible }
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

/// Open Spotlight with the current query, anchored to the capsule top.
fn open_spotlight(state: &mut BarState, anchor: Rect) {
    open_panel(state, FlyoutKind::Spotlight, anchor);
    state.flyout = FlyoutState::Spotlight {
        anchor,
        query: state.search_text.clone(),
        focus: true,
    };
    state.reset_search_for_start();
    state.load_panel_search();
    let text = state.search_text.clone();
    state.apply_search_event(crate::search::SearchUiEvent::EditQuery(text));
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

/// The Search plate, or the wider search field when that setting is on.
fn search_target(state: &BarState, bar: &BarTokens, anchor: Rect) -> El {
    if state.search_bar {
        let typed = state.search_text.clone();
        let label = if typed.is_empty() {
            String::from("Search")
        } else {
            typed.clone()
        };
        let accessible = if state.bar_search_opens_hypersearch {
            format!("Search HyperSearch: {label}")
        } else {
            format!("Search Windows: {label}")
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
            .on_press_tx(move |s: &mut BarState, tx: &mut Tx| {
                if s.bar_search_opens_hypersearch {
                    let seed = s.search_text.clone();
                    s.open_hypersearch_entry(seed);
                } else {
                    open_spotlight(s, anchor);
                    tx.focus_when_shown("search-field", false);
                }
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
        .on_press_tx(move |s: &mut BarState, tx: &mut Tx| {
            if s.bar_search_opens_hypersearch {
                s.open_hypersearch_entry(String::new());
            } else {
                open_spotlight(s, anchor);
                tx.focus_when_shown("search-field", false);
            }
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

/// The Nothing body: one content-width capsule with plates and the tray inside.
pub(super) fn body(state: &BarState, bar: &BarTokens) -> El {
    let plan = plan(state, bar);
    let layout = plan.anchors;
    let mut capsule = row()
        .h(bar.height)
        .radius(bar.radius)
        .fill(bar.body)
        .border(tokens::NOTHING_HAIRLINE_WIDTH, bar.rim)
        .clip_rounded(bar.radius)
        .px(bar.padding)
        .items_center();
    if state.layout == TaskbarLayout::Split {
        capsule = capsule.self_start();
    }
    capsule = capsule
        .child(start_target(
            bar,
            panel_anchor(layout.start, layout.capsule.y),
        ))
        .child(spacer(bar.gap))
        .child(search_target(
            state,
            bar,
            panel_anchor(layout.search, layout.capsule.y),
        ));
    if roster_empty(state) {
        capsule = capsule.child(spacer(bar.gap)).child(
            text(roster_note(state))
                .font(bar.label_text)
                .color(bar.text_secondary)
                .w(tokens::NOTHING_NOTE_WIDTH)
                .truncate(),
        );
    } else {
        for index in plan.visible {
            if let Some(app) = entry(state, index) {
                let target = app_target(state, index, app, bar);
                let app_id = app.id.clone();
                let button = app_button(state, index, app, bar, target).on_secondary_press(
                    move |s: &mut BarState, press, _tx| {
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
                    },
                );
                capsule = capsule.child(spacer(bar.gap)).child(button);
            }
        }
        if let Some(overflow) = layout.overflow {
            capsule = capsule.child(spacer(bar.gap)).child(overflow_target(
                state,
                bar,
                panel_anchor(overflow, layout.capsule.y),
            ));
        }
    }
    if state.is_primary {
        capsule = capsule
            .child(spacer(bar.tray_section_gap))
            .child(tray::tray_row(state, bar, &layout));
    }
    capsule
}
