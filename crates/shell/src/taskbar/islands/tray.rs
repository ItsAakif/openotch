//! The right island's live tray, clock and bell.
//!
//! The status targets, the drawn battery and the bell open their panels through
//! the shared anatomy; the clock opens the calendar. Material paints the same
//! targets through its own token path, so only iOS adds the hairline separator.

use openotch_platform::notifications::NotificationAccess;
use openotch_ui::rune::{El, col, el, icon, row, text};
use openotch_ui::theme::{BarTokens, IslandTokens};
use openotch_ui::{components, icons, icons_ios, icons_material, tokens};

use super::super::BarState;
use super::super::flyout::{FlyoutKind, FlyoutState};
use super::super::geometry::Rect;
use super::super::panels::toggle_tray_overflow;
use super::super::view::{apply_clock_align, compact_date};
use super::ios;
use super::open_panel;

/// The right island's live tray, clock and bell.
///
/// The targets share one 12 pt gap so the run reads as an even row rather than
/// a set of clusters with runt gaps. The battery is a drawn fill, not a stock
/// glyph, so its level is the real value. On the full-width primary plate the
/// hidden-icons chevron leads the run and opens the tray-overflow flyout; the
/// measured right width without the chevron keeps the old status run intact
/// on narrow displays.
pub(super) fn tray_row(state: &BarState, bar: &BarTokens, island: &IslandTokens, rect: Rect) -> El {
    let mut tray = row().key("island-tray").gap(island.tray_gap).items_center();
    let overflow_fits = rect.width + 0.5 >= tokens::BAR_ISLAND_RIGHT_WIDTH_OVERFLOW;
    if state.is_primary {
        if overflow_fits {
            let open = state.flyout.kind() == Some(FlyoutKind::TrayOverflow);
            tray = tray.child(overflow_target(bar, island, rect, open));
        }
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

/// The hidden-icons chevron that opens the tray-overflow flyout.
fn overflow_target(bar: &BarTokens, island: &IslandTokens, rect: Rect, open: bool) -> El {
    tray_slot_shell(
        bar,
        island,
        "bar-tray-overflow",
        String::from("Show hidden icons"),
        super::super::view::tray_chevron_icon(
            &icons::CHEVRON_DOWN,
            tokens::BAR_ISLAND_TRAY_GLYPH,
            bar.text_secondary,
            open,
        ),
    )
    .on_press(move |s: &mut BarState| toggle_tray_overflow(s, rect))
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
            let on = tray.wifi_is_on();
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
            let on = tray.bluetooth_is_on();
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
fn tray_slot_shell(
    bar: &BarTokens,
    island: &IslandTokens,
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
        .child(glyph)
}

/// One tray glyph that opens the control centre.
fn tray_slot(
    bar: &BarTokens,
    island: &IslandTokens,
    rect: Rect,
    key: &'static str,
    label: String,
    glyph: El,
) -> El {
    tray_slot_shell(bar, island, key, label, glyph)
        .on_press(move |s: &mut BarState| open_panel(s, FlyoutKind::QuickSettings, rect))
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

/// The drawn battery at token scale, filled to the real percentage.
///
/// The shared components helper draws the outline, proportional fill, nub and
/// charging bolt, so every taskbar surface shows the same measured charge. An
/// unknown percentage draws the empty outline in the secondary ink; while
/// charging the fill is green and the bolt carries the primary ink.
fn battery_glyph(state: &BarState, bar: &BarTokens) -> El {
    let snapshot = &state.tray.system.snapshot;
    let percent = snapshot.battery_percent;
    let charging = snapshot.charging == Some(true);
    let ink = if percent.is_some() {
        bar.text
    } else {
        bar.text_secondary
    };
    let fill = if charging { tokens::ACCENT_GREEN } else { ink };
    components::battery_icon(
        percent,
        charging,
        tokens::BAR_ISLAND_BATTERY_GLYPH_WIDTH,
        tokens::BAR_ISLAND_BATTERY_HEIGHT,
        ink,
        fill,
        tokens::TEXT_PRIMARY,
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
