//! The right island's live tray, clock and bell.
//!
//! The status targets, the drawn battery and the bell open their panels through
//! the shared anatomy; the clock opens the calendar. Material paints the same
//! targets through its own token path, so only iOS adds the hairline separator.

use openotch_platform::notifications::NotificationAccess;
use openotch_ui::rune::{El, col, el, icon, row, text};
use openotch_ui::theme::{BarTokens, IslandTokens};
use openotch_ui::{icons_ios, icons_material, tokens};

use super::super::BarState;
use super::super::flyout::{FlyoutKind, FlyoutState};
use super::super::geometry::Rect;
use super::super::view::{apply_clock_align, compact_date};
use super::ios;
use super::open_panel;

/// The right island's live tray, clock and bell.
///
/// The targets share one 12 pt gap so the run reads as an even row rather than
/// a set of clusters with runt gaps. The battery is a drawn fill, not a stock
/// glyph, so its level is the real value.
pub(super) fn tray_row(state: &BarState, bar: &BarTokens, island: &IslandTokens, rect: Rect) -> El {
    let mut tray = row().key("island-tray").gap(island.tray_gap).items_center();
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
        .on_press_tx(move |s: &mut BarState, tx| {
            open_panel(s, FlyoutKind::Notifications, rect);
            tx.focus_when_shown("centre-notification-list", false);
        })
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
    let column = col()
        .h(island.plate_height)
        .w(island.clock_width)
        .key("island-clock")
        .radius(island.slot_radius)
        .fill(if open { bar.hover } else { tokens::TRANSPARENT })
        .justify_center()
        .gap(bar.clock_line_gap)
        .hit()
        .role("button")
        .label_static("Open calendar")
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press_tx(move |s: &mut BarState, tx| {
            open_panel(s, FlyoutKind::Calendar, rect);
            tx.focus_when_shown("centre-calendar-grid", false);
        })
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
