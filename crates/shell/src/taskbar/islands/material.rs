//! The Material tonal painters for the three floating islands.
//!
//! Every surface here is a flat tonal fill: no glass, no rim, no border, no
//! shadow, no gradient and no system material. The shared anatomy in the parent
//! module owns layout, hit regions, drag and every panel; these painters replace
//! only the Material plate, the nav slot with its filled indicator, the Start
//! and search targets, the tray targets, the clock and the overflow mark.
//!
//! State layers follow Material 3: a translucent role is never painted on the
//! fill. Each layer is `tokens::state_layer(fill, layer, alpha)`, composited
//! in sRGB, so the painted pixel is one opaque value from the token set.

use openotch_platform::notifications::NotificationAccess;
use openotch_platform::taskbar::AppEntry;
use openotch_ui::rune::{
    Color, El, PointerPress, Transition, col, el, icon, row, text, text_input,
};
use openotch_ui::theme::{BarTokens, IslandTokens};
use openotch_ui::{components, icons, icons_material, tokens};

use super::super::BarState;
use super::super::flyout::{FlyoutKind, FlyoutState};
use super::super::geometry::{DockMetrics, Rect};
use super::super::model::MenuState;
use super::super::panels::toggle_tray_overflow;
use super::super::view::{apply_clock_align, compact_date};
use super::{PlatePress, open_panel};

/// One flat tonal island plate at a display-local rectangle.
///
/// Radius 16, the low surface container and nothing else: no border, no rim,
/// no shadow, no gradient and no native material. It is the plate's pointer
/// target: a press either closes the open popover or opens Start.
pub(super) fn plate(
    island: &IslandTokens,
    rect: Rect,
    key: &'static str,
    action: PlatePress,
) -> El {
    el().absolute(rect.x, rect.y)
        .w(rect.width)
        .h(rect.height)
        .radius(island.plate_radius.min(rect.height / 2.0))
        .fill(island.plate)
        .key(key)
        .hit()
        .on_press(move |s: &mut BarState| match action {
            PlatePress::Close => {
                s.menu = None;
                s.flyout.close();
                s.close_power_menu();
                s.close_account_menu();
            }
            PlatePress::Start => open_panel(s, FlyoutKind::Start, rect),
        })
        .on_secondary_press(|s: &mut BarState, press: PointerPress, _tx| {
            s.menu = Some(MenuState {
                x: press.x,
                y: press.y,
                app: None,
            });
            s.hovered = None;
            s.flyout.close();
            s.close_power_menu();
            s.close_account_menu();
            s.arm_focus();
        })
}

/// One nav slot with the Material state indicator.
///
/// The paint and hit box is 56 pt wide and fills the 52 pt plate; the
/// indicator is a compact 44 x 32 chip centred in it, with 6 pt side margins
/// and the shared medium corner radius (`M3E_SHAPE_MD`), never a full-width
/// capsule. An idle slot is transparent, a running app carries the 4 pt
/// on-surface-variant dot, and the foreground app carries the filled
/// primary-container chip with a 24 pt on-primary-container icon and a 4 pt
/// primary dot. Non-foreground slots reuse the same inset chip for their
/// hover/drag state layer. The hovered slot scales by `BAR_MAGNIFY` on the
/// bar's `magnify_motion` curve, matching the iOS dock's hover magnification.
///
/// The eight parameters are the slot's whole input on purpose: the strip calls
/// the iOS or the Material painter with one expression.
#[allow(clippy::too_many_arguments)]
pub(super) fn slot(
    state: &BarState,
    bar: &BarTokens,
    island: &IslandTokens,
    _metrics: &DockMetrics,
    slot: usize,
    index: usize,
    app: &AppEntry,
    width: f32,
) -> El {
    let height = island.slot_height;
    let foreground = app.foreground;
    let running = app.running || app.foreground;
    let hovered = super::super::view::hovered_app_index(state) == Some(index);
    let dragged = state.drag.as_ref().is_some_and(|drag| drag.app == app.id);
    // The chip hugs the icon: a token width/height, clamped to the slot so a
    // scaled or narrow slot can never overflow. Its radius is the slot radius,
    // the shared M3E medium shape, never half the height.
    let indicator_w = island.indicator_width.min(width);
    let indicator_h = island.indicator_height.min(height);
    let indicator_x = (width - indicator_w) / 2.0;
    let indicator_y = (height - indicator_h) / 2.0;
    let layer = if dragged {
        tokens::MATERIAL_STATE_DRAGGED
    } else if hovered {
        tokens::MATERIAL_STATE_HOVER
    } else {
        0.0
    };
    // The indicator box is the state-layer surface: an idle slot shows only the
    // hover or drag layer, a foreground slot shows its fill with the
    // on-primary-container layer on top. Every layer composites in sRGB, so a
    // 16% drag on the near-black plate is a tonal lift, never an iOS grey.
    let fill = if foreground {
        tokens::state_layer(island.indicator, island.indicator_ink, layer)
    } else {
        tokens::state_layer(
            tokens::MATERIAL_SURFACE_CONTAINER_LOW,
            tokens::MATERIAL_TEXT,
            if layer > 0.0 {
                layer
            } else {
                tokens::MATERIAL_STATE_HOVER
            },
        )
    };
    let mut body = el()
        .w(width)
        .h(height)
        .key(format!("island-app-{slot}"))
        .role("button")
        .label(super::super::view::app_label(app))
        .help(super::super::view::app_label(app))
        .scale(if hovered { tokens::BAR_MAGNIFY } else { 1.0 })
        .scale_motion(bar.magnify_motion);
    if foreground {
        // The running/foreground indicator keeps its spatial spring motion.
        body = body.child(
            el().size(indicator_w, indicator_h)
                .radius(island.slot_radius)
                .fill(fill)
                .absolute(indicator_x, indicator_y)
                .key(format!("island-indicator-{slot}"))
                .transition(Transition::opacity())
                .transition_motion(tokens::M3E_SPATIAL_FAST, tokens::M3E_SPATIAL_FAST),
        );
    } else {
        // A persistent hover/drag layer whose opacity tweens on a short
        // ease-out curve: no spring overshoot, no mount pop-in and no exit
        // jump when the pointer moves between slots.
        let opacity = if layer > 0.0 { 1.0 } else { 0.0 };
        body = body.child(
            el().size(indicator_w, indicator_h)
                .radius(island.slot_radius)
                .fill(fill)
                .absolute(indicator_x, indicator_y)
                .key(format!("island-slot-layer-{slot}"))
                .opacity(opacity)
                .opacity_motion(tokens::M3E_HOVER_LAYER_FADE),
        );
    }
    let icon = match super::slot_icon(state, island, bar, &app.id, foreground) {
        super::SlotIcon::Artwork => {
            super::super::view::program_icon_untainted(state, &app.id, bar, island.icon)
        }
        super::SlotIcon::Fallback(ink) => neutral_glyph(island.icon, ink),
    };
    body = body.child(
        el().size(island.icon, island.icon)
            .absolute((width - island.icon) / 2.0, (height - island.icon) / 2.0)
            .center()
            .child(icon),
    );
    if running {
        let dot = if foreground {
            island.accent
        } else {
            tokens::MATERIAL_ON_SURFACE_VARIANT
        };
        body = body.child(
            el().size(island.dot, island.dot)
                .radius(island.dot / 2.0)
                .fill(dot)
                .absolute(
                    (width - island.dot) / 2.0,
                    (height - island.dot_inset - island.dot).max(0.0),
                ),
        );
    }
    body
}

/// The neutral glyph for an app with no extracted icon, in one token ink.
fn neutral_glyph(size: f32, ink: Color) -> El {
    icon(&icons_material::FOLDER, size).color(ink)
}

/// The Start target: a 48 pt square with a 24 pt Windows mark.
pub(super) fn start(state: &BarState, bar: &BarTokens, island: &IslandTokens, anchor: Rect) -> El {
    let open = matches!(state.flyout, FlyoutState::Start { .. });
    el().size(island.start_width, island.start_width)
        .key("island-start")
        .radius(tokens::M3E_SHAPE_MD)
        .fill(if open {
            island.state_focus
        } else {
            tokens::TRANSPARENT
        })
        .center()
        .hit()
        .role("button")
        .label_static("Start")
        .help("Open Start")
        .focusable(true)
        .hover(island.state_hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press(island.state_press)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .focus_fill(island.state_focus)
        .on_press_tx(move |s: &mut BarState, tx| {
            open_panel(s, FlyoutKind::Start, anchor);
            tx.focus_when_shown("start-search-field", false);
        })
        .child(icon(&icons::WINDOWS, tokens::M3E_ICON).color(bar.text))
}

/// The search field: a 236 x 48 field with a 24 pt magnifier and body-large
/// text. Submitting or pressing routes the typed seed through `open_search_entry`.
pub(super) fn search(state: &BarState, bar: &BarTokens, island: &IslandTokens) -> El {
    let (label, accessible) = super::super::view::search_entry_labels(state);
    row()
        .key("island-search")
        .w(tokens::M3E_SEARCH_WIDTH)
        .h(island.start_width)
        .ml(island.gap)
        .radius(tokens::M3E_SHAPE_MD)
        .fill(tokens::MATERIAL_SURFACE_CONTAINER_HIGH)
        .px(tokens::M3E_CONTROL_TILE_PAD)
        .gap(tokens::BAR_PANEL_GAP)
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
            icon(&icons::SEARCH, tokens::M3E_ICON)
                .key("island-search-icon")
                .color(bar.text_secondary),
        )
        .child(super::super::view::search_field_press_launch(
            text_input(&state.search_edit, tokens::M3E_BODY_LARGE)
                .key("island-search-input")
                .grow(1.0)
                .min_w(0.0)
                .single_line()
                .placeholder("Search apps", tokens::MATERIAL_ON_SURFACE_VARIANT)
                .label_static("Search apps")
                .on_edit(|s: &mut BarState| &mut s.search_edit)
                .on_input_change(|s: &mut BarState, _tx| s.sync_search_text())
                .on_submit(move |s: &mut BarState, _tx| {
                    let seed = s.search_text.clone();
                    s.open_search_entry(Some(seed));
                }),
        ))
}

/// The compact search target: a 48 pt tile on the field's tonal fill.
pub(super) fn search_icon(bar: &BarTokens, island: &IslandTokens) -> El {
    el().size(island.start_width, island.start_width)
        .key("island-search")
        .ml(island.gap)
        .radius(tokens::M3E_SHAPE_MD)
        .fill(tokens::MATERIAL_SURFACE_CONTAINER_HIGH)
        .center()
        .hit()
        .role("button")
        .label_static("Search")
        .help("Search")
        .focusable(true)
        .hover(island.state_hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press(island.state_press)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .focus_fill(island.state_focus)
        .on_press(|s: &mut BarState| {
            s.open_search_entry(None);
        })
        .child(icon(&icons::SEARCH, tokens::M3E_ICON).color(bar.text_secondary))
}

/// The right plate's status run, the bell and the two-line clock.
///
/// The targets are 40 pt squares on a 4 pt gap; the run sits 12 pt left of the
/// clock with no divider line. A secondary display draws the bell and the clock
/// only.
pub(super) fn tray(state: &BarState, bar: &BarTokens, island: &IslandTokens, rect: Rect) -> El {
    let mut status = row().gap(island.tray_gap).items_center();
    // A narrow display drops the status symbols with the search field: only
    // the full-width primary plate has room for them beside the clock, and the
    // spec moves them into Start and the control centre instead.
    let full_width = rect.width + 0.5 >= tokens::M3E_ISLAND_RIGHT_WIDTH_OVERFLOW;
    if state.is_primary && full_width {
        let open = state.flyout.kind() == Some(FlyoutKind::TrayOverflow);
        status = status
            .child(overflow_target(bar, island, rect, open))
            .child(wifi(state, bar, island, rect))
            .child(volume(state, bar, island, rect))
            .child(battery(state, bar, island, rect))
            .child(bell(state, bar, island, rect));
    } else if state.is_primary {
        // A narrow primary plate still keeps the battery beside the clock.
        status = status.child(battery(state, bar, island, rect));
    } else {
        status = status.child(bell(state, bar, island, rect));
    }
    row()
        .gap(island.space)
        .items_center()
        .child(status)
        .child(clock(state, bar, island, rect))
}

/// The hidden-icons chevron that opens the tray-overflow flyout.
fn overflow_target(bar: &BarTokens, island: &IslandTokens, rect: Rect, open: bool) -> El {
    tray_target(
        island,
        bar,
        "bar-tray-overflow",
        String::from("Show hidden icons"),
        super::super::view::tray_chevron_icon(
            &icons::CHEVRON_DOWN,
            tokens::M3E_ICON,
            bar.text_secondary,
            open,
        ),
    )
    .on_press(move |s: &mut BarState| toggle_tray_overflow(s, rect))
}

/// The Wi-Fi symbol with the real radio state.
fn wifi(state: &BarState, bar: &BarTokens, island: &IslandTokens, rect: Rect) -> El {
    let tray = &state.tray;
    let on = tray.wifi_is_on();
    let glyph = if on {
        &icons_material::WIFI_FILLED
    } else {
        &icons_material::WIFI
    };
    quick_target(
        island,
        bar,
        rect,
        "island-wifi",
        tray.wifi_label(),
        icon(glyph, tokens::M3E_ICON).color(ink(bar, on)),
    )
}

/// The volume symbol with the real audio state.
fn volume(state: &BarState, bar: &BarTokens, island: &IslandTokens, rect: Rect) -> El {
    let tray = &state.tray;
    let on = tray.audio.available && !tray.audio.muted;
    let glyph = if on {
        &icons_material::VOLUME_UP
    } else {
        &icons_material::MUTE
    };
    quick_target(
        island,
        bar,
        rect,
        "island-volume",
        tray.audio_label(),
        icon(glyph, tokens::M3E_ICON).color(ink(bar, on)),
    )
}

/// The battery glyph, filled to the real percentage; the bolt shows while charging.
fn battery(state: &BarState, bar: &BarTokens, island: &IslandTokens, rect: Rect) -> El {
    let snapshot = &state.tray.system.snapshot;
    let percent = snapshot.battery_percent;
    let charging = snapshot.charging == Some(true);
    let known = percent.is_some();
    let ink = ink(bar, known);
    let fill = if charging { island.accent } else { ink };
    quick_target(
        island,
        bar,
        rect,
        "island-battery",
        state.tray.battery_label(),
        components::battery_icon(
            percent,
            charging,
            tokens::M3E_ICON,
            tokens::M3E_ICON,
            ink,
            fill,
            bar.on_accent,
        ),
    )
}

/// One status symbol that opens the control centre with the real state.
fn quick_target(
    island: &IslandTokens,
    bar: &BarTokens,
    rect: Rect,
    key: &'static str,
    label: String,
    glyph: El,
) -> El {
    tray_target(island, bar, key, label, glyph)
        .on_press(move |s: &mut BarState| open_panel(s, FlyoutKind::QuickSettings, rect))
}

/// The bell with its unread badge; it opens the notification panel.
fn bell(state: &BarState, bar: &BarTokens, island: &IslandTokens, rect: Rect) -> El {
    let unread = state.tray.unread_notifications();
    let available = state.tray.notifications.access == NotificationAccess::Allowed;
    let mut target = tray_target(
        island,
        bar,
        "island-bell",
        state.tray.notifications_label(),
        icon(&icons_material::BELL, tokens::M3E_ICON).color(ink(bar, available)),
    )
    .on_press(move |s: &mut BarState| open_panel(s, FlyoutKind::Notifications, rect));
    if unread > 0 {
        let badge = if unread > 99 {
            String::from("99+")
        } else {
            unread.to_string()
        };
        target = target.child(
            el().size(tokens::BAR_UNREAD_BADGE, tokens::BAR_UNREAD_BADGE)
                .radius(tokens::BAR_UNREAD_BADGE / 2.0)
                .fill(island.accent)
                .absolute(
                    island.tray_target - tokens::BAR_UNREAD_BADGE
                        + tokens::BAR_UNREAD_BADGE_OVERHANG,
                    -tokens::BAR_UNREAD_BADGE_OVERHANG,
                )
                .center()
                .child(
                    text(badge)
                        .font(tokens::BAR_UNREAD_BADGE_FONT)
                        .color(bar.on_accent),
                ),
        );
    }
    target
}

/// Whether a live status symbol is on (`bar.text`) or off (`text_secondary`).
fn ink(bar: &BarTokens, on: bool) -> Color {
    if on { bar.text } else { bar.text_secondary }
}

/// One 40 pt tray target with its state layers.
pub(super) fn tray_target(
    island: &IslandTokens,
    bar: &BarTokens,
    key: &'static str,
    label: String,
    glyph: El,
) -> El {
    el().size(island.tray_target, island.tray_target)
        .key(key)
        .radius(island.slot_radius)
        .center()
        .hit()
        .role("button")
        .label(label.clone())
        .help(label)
        .focusable(true)
        .hover(island.state_hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press(island.state_press)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .focus_fill(island.state_focus)
        .child(glyph)
}

/// The overflow mark: the 24 pt MORE glyph in a static slot, no running dot.
pub(super) fn overflow(bar: &BarTokens) -> El {
    icon(&icons_material::MORE, tokens::M3E_ICON).color(bar.text_secondary)
}

/// The two-line clock: label-large time over a label-medium date in an 84 x 48
/// content-fit block. It opens the calendar panel.
pub(super) fn clock(state: &BarState, bar: &BarTokens, island: &IslandTokens, rect: Rect) -> El {
    let open = matches!(state.flyout, FlyoutState::Calendar { .. });
    let column = col()
        .w(island.clock_width)
        .h(island.start_width)
        .key("island-clock")
        .radius(island.slot_radius)
        .fill(if open {
            island.state_focus
        } else {
            tokens::TRANSPARENT
        })
        .justify_center()
        .gap(bar.clock_line_gap)
        .hit()
        .role("button")
        .label_static("Open calendar")
        .focusable(true)
        .hover(island.state_hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press(island.state_press)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .focus_fill(island.state_focus)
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
        );
    apply_clock_align(column, bar)
}
