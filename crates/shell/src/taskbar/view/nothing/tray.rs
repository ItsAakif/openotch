//! The Nothing capsule's live tray, clock and actions.
//!
//! The five status targets keep the 36 x 52 hit area and 20 DIP glyphs, and
//! now open the shared panels through the panel host: Wi-Fi, volume and
//! battery open Quick Settings anchored to their own target, the bell opens the
//! combined notification centre, the clock opens its calendar and the chevron
//! opens the hidden tray-overflow flyout anchored to its own target. The
//! show-desktop sliver keeps the native Windows chord.

use openotch_platform::notifications::NotificationAccess;
use openotch_ui::rune::{Color, El, Tx, col, el, icon, row, text};
use openotch_ui::theme::BarTokens;
use openotch_ui::{components, icons_nothing, tokens};

use crate::taskbar::BarState;
use crate::taskbar::flyout::FlyoutKind;
use crate::taskbar::geometry::Rect;
use crate::taskbar::panels::{open_panel, toggle_tray_overflow};

use super::super::{apply_clock_align, show_desktop_sliver};
use super::{Anchors, nothing_date, panel_anchor};

/// The Nothing capsule's live tray row.
pub(super) fn tray_row(state: &BarState, bar: &BarTokens, layout: &Anchors) -> El {
    let tray = &state.tray;
    let wifi_color = if tray.wifi_is_on() {
        bar.text
    } else {
        bar.text_secondary
    };
    let (volume_glyph, volume_color) = if !tray.audio.available || tray.audio.muted {
        (&icons_nothing::MUTE, bar.text_secondary)
    } else if tray.audio.volume_percent >= 50 {
        (&icons_nothing::VOLUME_UP, bar.text)
    } else {
        (&icons_nothing::VOLUME_DOWN, bar.text)
    };
    let snapshot = &tray.system.snapshot;
    let battery_percent = snapshot.battery_percent;
    let battery_charging = snapshot.charging == Some(true);
    let battery_color = if battery_percent.is_some() {
        bar.battery_live
    } else {
        bar.text_secondary
    };
    // While charging the fill steps back to the raised chip so the white
    // charging bolt stays legible; the outline stays the live white ink.
    let battery_fill = if battery_charging {
        bar.chip
    } else {
        battery_color
    };
    let battery_glyph = components::battery_icon(
        battery_percent,
        battery_charging,
        bar.tray_glyph,
        bar.tray_glyph,
        battery_color,
        battery_fill,
        bar.battery_live,
    );
    let notification_color = if tray.notifications.access == NotificationAccess::Allowed {
        bar.text
    } else {
        bar.text_secondary
    };
    let unread = tray.unread_notifications();
    let dot = (unread > 0).then_some(bar.unread_dot);
    let capsule_y = layout.capsule.y;
    let wifi_anchor = panel_anchor(layout.wifi, capsule_y);
    let volume_anchor = panel_anchor(layout.volume, capsule_y);
    let battery_anchor = panel_anchor(layout.battery, capsule_y);
    let bell_anchor = panel_anchor(layout.bell, capsule_y);
    let clock_anchor = panel_anchor(layout.clock, capsule_y);
    let chevron_anchor = layout.chevron;
    let overflow_open = state.flyout.kind() == Some(FlyoutKind::TrayOverflow);
    let targets = row()
        .gap(bar.tray_gap)
        .items_center()
        .child(tray_slot(
            bar,
            "bar-hidden-icons",
            String::from("Show hidden icons"),
            super::super::tray_chevron_icon(
                &icons_nothing::CHEVRON_DOWN,
                bar.tray_glyph,
                bar.text_secondary,
                overflow_open,
            ),
            None,
            move |s: &mut BarState, _tx: &mut Tx| {
                toggle_tray_overflow(s, chevron_anchor);
            },
        ))
        .child(tray_slot(
            bar,
            "bar-wifi",
            tray.wifi_label(),
            icon(&icons_nothing::WIFI, bar.tray_glyph).color(wifi_color),
            None,
            move |s: &mut BarState, _tx: &mut Tx| {
                open_panel(s, FlyoutKind::QuickSettings, wifi_anchor);
            },
        ))
        .child(tray_slot(
            bar,
            "bar-volume",
            tray.audio_label(),
            icon(volume_glyph, bar.tray_glyph).color(volume_color),
            None,
            move |s: &mut BarState, _tx: &mut Tx| {
                open_panel(s, FlyoutKind::QuickSettings, volume_anchor);
            },
        ))
        .child(tray_slot(
            bar,
            "bar-battery",
            tray.battery_label(),
            battery_glyph,
            None,
            move |s: &mut BarState, _tx: &mut Tx| {
                open_panel(s, FlyoutKind::QuickSettings, battery_anchor);
            },
        ))
        .child(tray_slot(
            bar,
            "bar-notifications",
            tray.notifications_label(),
            icon(&icons_nothing::BELL, bar.tray_glyph).color(notification_color),
            dot,
            move |s: &mut BarState, tx: &mut Tx| {
                open_panel(s, FlyoutKind::Notifications, bell_anchor);
                tx.focus_when_shown("centre-notification-list", false);
            },
        ));
    row()
        .gap(bar.tray_section_gap)
        .items_center()
        .child(targets)
        .child(clock_target(state, bar, clock_anchor))
        .child(show_desktop_sliver(bar))
}

/// One tray indicator with its measured Nothing look and panel action.
fn tray_slot<F>(
    bar: &BarTokens,
    key: &'static str,
    label: String,
    glyph: El,
    dot: Option<Color>,
    on_press: F,
) -> El
where
    F: Fn(&mut BarState, &mut Tx) + 'static,
{
    let mut target = el()
        .size(bar.tray_target, bar.tray_height)
        .key(key)
        .radius(bar.tile_radius)
        .fill(tokens::TRANSPARENT)
        .center()
        .hit()
        .role("button")
        .label(label.clone())
        .help(label)
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion);
    if bar.press.a > 0.0 {
        target = target.press(bar.press);
    }
    target = target
        .on_press_tx(move |s: &mut BarState, tx: &mut Tx| on_press(s, tx))
        .child(glyph);
    if let Some(dot) = dot {
        let (dot_x, dot_y) = bar.unread_dot_offset();
        let mut dot_el = el()
            .size(bar.unread_size, bar.unread_size)
            .radius(bar.unread_size / 2.0)
            .fill(dot)
            .absolute(dot_x, dot_y);
        if let Some(ink) = bar.unread_ink {
            dot_el = dot_el.border(tokens::NOTHING_HAIRLINE_WIDTH, ink);
        }
        target = target.child(dot_el);
    }
    target
}

/// The 84 pt clock column; a press opens the combined calendar panel.
fn clock_target(state: &BarState, bar: &BarTokens, anchor: Rect) -> El {
    let column = col()
        .key("bar-clock-target")
        .min_w(bar.clock_width)
        .h(bar.tray_height)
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
        .on_press_tx(move |s: &mut BarState, tx: &mut Tx| {
            open_panel(s, FlyoutKind::Calendar, anchor);
            tx.focus_when_shown("centre-calendar-grid", false);
        })
        .child(
            text(state.clock_label.clone())
                .key("bar-clock")
                .font(tokens::NOTHING_CLOCK_TEXT)
                .color(bar.text),
        )
        .child(
            text(nothing_date(&state.date_label))
                .key("bar-date")
                .font(bar.date_text)
                .color(bar.text_secondary)
                .truncate(),
        );
    apply_clock_align(column, bar)
}
