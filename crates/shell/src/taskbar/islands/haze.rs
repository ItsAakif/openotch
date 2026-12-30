//! The Haze sheet painters for the three floating islands.
//!
//! Every plate is the Haze sheet recipe: opaque page fill, a vertical body
//! gradient, a top-lit gradient rim, the outer contact shadow, the inset crown
//! light, rounded clipping and the static grain layer under the content. No
//! inner slabs and no hue tile boxes sit behind the untinted app artwork.
//! The shared anatomy in the parent module owns layout, hit regions, drag and
//! every panel; this module paints the Haze plate, slot, Start, search field,
//! tray, clock and overflow mark.

use openotch_platform::notifications::NotificationAccess;
use openotch_platform::taskbar::AppEntry;
use openotch_ui::rune::{
    Color, El, PointerPress, SystemMaterial, col, el, icon, row, text, text_input,
};
use openotch_ui::theme::{BarTokens, IslandTokens};
use openotch_ui::{components, grain, haze_tokens, icons, icons_haze, tokens};

use super::super::BarState;
use super::super::flyout::{FlyoutKind, FlyoutState};
use super::super::geometry::{DockMetrics, Rect};
use super::super::model::MenuState;
use super::super::panels::toggle_tray_overflow;
use super::super::view::{apply_clock_align, compact_date};
use super::{PlatePress, open_panel};

/// One Haze sheet island plate at a display-local rectangle.
///
/// The opaque recipe is the authored default. When the acrylic opt-in is on
/// and the platform reports a native material, the fill and gradient drop to
/// the 35% acrylic tokens and the plate asks for the Glass material; the rim,
/// crown and grain stay. `acrylic` is already gated on `state.acrylic` and a
/// reported native material by the caller, so an unsupported platform falls
/// back to the opaque recipe.
pub(super) fn plate(
    island: &IslandTokens,
    acrylic: bool,
    rect: Rect,
    key: &'static str,
    action: PlatePress,
) -> El {
    let (fill, top, bottom, rim_top, rim_bottom) = if acrylic {
        (
            tokens::HAZE_ACRYLIC_BODY,
            tokens::HAZE_ACRYLIC_TOP,
            tokens::HAZE_ACRYLIC_BODY,
            tokens::PANEL_EDGE_TOP,
            tokens::PANEL_EDGE_BOTTOM,
        )
    } else {
        (
            haze_tokens::PANEL_BASE,
            haze_tokens::PANEL_TOP,
            haze_tokens::PANEL_BOTTOM,
            haze_tokens::RIM_TOP,
            haze_tokens::RIM_BOTTOM,
        )
    };
    // The outer element paints the rim and keeps the drop shadow unclipped; a
    // rounded clip on the same element would also clip its own outer shadow.
    // The grain sits in its own rounded clip layer under every content child.
    let mut body = el()
        .absolute(rect.x, rect.y)
        .w(rect.width)
        .h(rect.height)
        .radius(island.plate_radius.min(rect.height / 2.0))
        .fill(fill)
        .gradient(top, bottom)
        .border_gradient(tokens::PANEL_EDGE_WIDTH, rim_top, rim_bottom)
        .box_shadow(tokens::PANEL_DROP_SHADOW)
        .box_shadow(tokens::PANEL_CROWN_LIGHT)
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
        // The static grain sits under every content child and never animates.
        .child(
            el().absolute(0.0, 0.0)
                .w(rect.width)
                .h(rect.height)
                .clip_rounded(island.plate_radius)
                .child(
                    grain::grain_layer().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)),
                ),
        );
    if acrylic {
        body = body.system_material(SystemMaterial::Glass);
    }
    body
}

/// The Start target: a 40 pt r12 target with the 20 pt Windows mark.
pub(super) fn start(state: &BarState, bar: &BarTokens, island: &IslandTokens, anchor: Rect) -> El {
    let open = matches!(state.flyout, FlyoutState::Start { .. });
    el().size(island.slot, island.slot_height)
        .key("island-start")
        .radius(island.slot_radius)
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
        .child(icon(&icons::WINDOWS, tokens::HAZE_ISLAND_START_LOGO).color(bar.text))
}

/// The search field: a 220 x 40 r12 raised field with a 16 pt magnifier and a
/// real editable input. Submitting or pressing routes the typed seed through
/// `open_search_entry`.
pub(super) fn search(state: &BarState, bar: &BarTokens, island: &IslandTokens) -> El {
    let (label, accessible) = super::super::view::search_entry_labels(state);
    row()
        .key("island-search")
        .w(tokens::HAZE_ISLAND_SEARCH_WIDTH)
        .h(island.slot)
        .ml(island.gap)
        .radius(tokens::HAZE_ISLAND_SEARCH_RADIUS)
        .fill(tokens::HAZE_RAISED)
        .border(tokens::HAZE_BORDER_WIDTH, tokens::HAZE_BORDER)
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
            icon(&icons::SEARCH, tokens::HAZE_ISLAND_SEARCH_ICON)
                .key("island-search-icon")
                .color(bar.text_secondary),
        )
        .child(super::super::view::search_field_press_launch(
            text_input(&state.search_edit, tokens::HAZE_PANEL_LABEL_TEXT)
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

/// The compact search target: a 40 pt r12 raised tile matching the field.
pub(super) fn search_icon(bar: &BarTokens, island: &IslandTokens) -> El {
    el().size(island.slot, island.slot)
        .key("island-search")
        .ml(island.gap)
        .radius(tokens::HAZE_ISLAND_SEARCH_RADIUS)
        .fill(tokens::HAZE_RAISED)
        .border(tokens::HAZE_BORDER_WIDTH, tokens::HAZE_BORDER)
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
        .child(icon(&icons::SEARCH, tokens::HAZE_ISLAND_SEARCH_ICON).color(bar.text_secondary))
}

/// One Haze app slot: a 40 x 40 r12 target with untinted 26 pt artwork.
///
/// A foreground slot paints the teal plate and the 14 x 2 accent underline at
/// the bottom inset; a running background slot keeps the 6 x 3 secondary pill.
/// Hover and drag use the sheet state washes, and the hovered slot scales by
/// `BAR_MAGNIFY` on the bar's `magnify_motion` curve. A missing icon falls
/// back to the neutral folder glyph; there is no monogram and no hue tile.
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
    let height = island.slot_height.max(width);
    let foreground = app.foreground;
    let running = app.running || app.foreground;
    let hovered = super::super::view::hovered_app_index(state) == Some(index);
    let dragged = state.drag.as_ref().is_some_and(|drag| drag.app == app.id);
    let fill = if foreground {
        island.state_focus
    } else if dragged {
        island.state_drag
    } else if hovered {
        island.state_hover
    } else {
        tokens::TRANSPARENT
    };
    let glyph = match super::slot_icon(state, island, bar, &app.id, foreground) {
        super::SlotIcon::Artwork => {
            super::super::view::program_icon_untainted(state, &app.id, bar, island.icon)
        }
        super::SlotIcon::Fallback(ink) => neutral_glyph(island.icon, ink),
    };
    let mut body = el()
        .w(width)
        .h(height)
        .key(format!("island-app-{slot}"))
        .radius(island.slot_radius)
        .fill(fill)
        .role("button")
        .label(super::super::view::app_label(app))
        .help(super::super::view::app_label(app))
        .scale(if hovered { tokens::BAR_MAGNIFY } else { 1.0 })
        .scale_motion(bar.magnify_motion)
        .child(
            el().size(island.icon, island.icon)
                .absolute((width - island.icon) / 2.0, (height - island.icon) / 2.0)
                .key(format!("island-artwork-{slot}"))
                .center()
                .child(glyph),
        );
    if foreground {
        body = body.child(
            el().w(island.indicator_width)
                .h(island.indicator_height)
                .radius(island.indicator_height / 2.0)
                .fill(island.indicator)
                .absolute(
                    (width - island.indicator_width) / 2.0,
                    height - tokens::HAZE_ISLAND_INDICATOR_INSET - island.indicator_height,
                )
                .key(format!("island-underline-{slot}")),
        );
    } else if running {
        let pill_w = tokens::BAR_STATE_RUNNING_WIDTH;
        let pill_h = tokens::BAR_STATE_RUNNING_HEIGHT;
        body = body.child(
            el().w(pill_w)
                .h(pill_h)
                .radius(pill_h / 2.0)
                .fill(bar.text_secondary)
                .absolute(
                    (width - pill_w) / 2.0,
                    height - tokens::BAR_STATE_PILL_BOTTOM - pill_h,
                )
                .key(format!("island-running-{slot}")),
        );
    }
    body
}

/// The neutral folder glyph for an app with no extracted artwork.
fn neutral_glyph(size: f32, ink: Color) -> El {
    icon(&icons_haze::FOLDER, size).color(ink)
}

/// The right plate's status run, bell and two-line clock.
///
/// The full-width primary plate carries Wi-Fi, Bluetooth, volume, battery and
/// the bell on a 4 pt gap, then the 84 pt clock on the 8 pt plate gap, with no
/// divider. A narrow or secondary plate keeps only the bell and the clock.
pub(super) fn tray(state: &BarState, bar: &BarTokens, island: &IslandTokens, rect: Rect) -> El {
    let mut status = row().gap(island.tray_gap).items_center();
    let full_width = rect.width + 0.5 >= tokens::HAZE_ISLAND_RIGHT_WIDTH_OVERFLOW;
    if state.is_primary && full_width {
        let open = state.flyout.kind() == Some(FlyoutKind::TrayOverflow);
        status = status
            .child(overflow_target(bar, island, rect, open))
            .child(wifi(state, bar, island, rect))
            .child(bluetooth(state, bar, island, rect))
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
            tokens::HAZE_ISLAND_TRAY_GLYPH,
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
    quick_target(
        island,
        bar,
        rect,
        "island-wifi",
        tray.wifi_label(),
        icon(&icons_haze::WIFI, tokens::HAZE_ISLAND_TRAY_GLYPH).color(ink(bar, on)),
    )
}

/// The Bluetooth symbol with the real radio state.
fn bluetooth(state: &BarState, bar: &BarTokens, island: &IslandTokens, rect: Rect) -> El {
    let tray = &state.tray;
    let on = tray.bluetooth_is_on();
    quick_target(
        island,
        bar,
        rect,
        "island-bluetooth",
        tray.bluetooth_label(),
        icon(&icons_haze::BLUETOOTH, tokens::HAZE_ISLAND_TRAY_GLYPH).color(ink(bar, on)),
    )
}

/// The volume symbol with the real audio state.
fn volume(state: &BarState, bar: &BarTokens, island: &IslandTokens, rect: Rect) -> El {
    let tray = &state.tray;
    let on = tray.audio.available && !tray.audio.muted;
    let glyph = if on {
        &icons_haze::VOLUME_UP
    } else {
        &icons_haze::MUTE
    };
    quick_target(
        island,
        bar,
        rect,
        "island-volume",
        tray.audio_label(),
        icon(glyph, tokens::HAZE_ISLAND_TRAY_GLYPH).color(ink(bar, on)),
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
            tokens::HAZE_ISLAND_TRAY_GLYPH,
            tokens::HAZE_ISLAND_TRAY_GLYPH,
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
        icon(&icons_haze::BELL, tokens::HAZE_ISLAND_TRAY_GLYPH).color(ink(bar, available)),
    )
    .on_press_tx(move |s: &mut BarState, tx| {
        open_panel(s, FlyoutKind::Notifications, rect);
        tx.focus_when_shown("centre-notification-list", false);
    });
    if unread > 0 {
        let badge = if unread > 99 {
            String::from("99+")
        } else {
            unread.to_string()
        };
        target = target.child(
            el().size(tokens::BAR_UNREAD_BADGE, tokens::BAR_UNREAD_BADGE)
                .radius(tokens::BAR_UNREAD_BADGE / 2.0)
                .fill(island.indicator)
                .absolute(
                    island.tray_target - tokens::BAR_UNREAD_BADGE
                        + tokens::BAR_UNREAD_BADGE_OVERHANG,
                    -tokens::BAR_UNREAD_BADGE_OVERHANG,
                )
                .center()
                .child(
                    text(badge)
                        .font(tokens::BAR_UNREAD_BADGE_FONT)
                        .color(tokens::PILL_INK),
                ),
        );
    }
    target
}

/// Whether a live status symbol is on (`bar.text`) or off (`bar.text_secondary`).
fn ink(bar: &BarTokens, on: bool) -> Color {
    if on { bar.text } else { bar.text_secondary }
}

/// One 32 x 40 tray target with the Haze sheet state layers.
fn tray_target(
    island: &IslandTokens,
    bar: &BarTokens,
    key: &'static str,
    label: String,
    glyph: El,
) -> El {
    el().size(island.tray_target, island.slot)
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

/// The overflow mark: the 20 pt MORE glyph in a static 40 pt slot.
pub(super) fn overflow(bar: &BarTokens) -> El {
    icon(&icons_haze::MORE, tokens::HAZE_ISLAND_TRAY_GLYPH).color(bar.text_secondary)
}

/// The two-line clock: 14 pt mono time over the 11 pt date in an 84 x 40
/// content-fit block.
fn clock(state: &BarState, bar: &BarTokens, island: &IslandTokens, rect: Rect) -> El {
    let open = matches!(state.flyout, FlyoutState::Calendar { .. });
    let column = col()
        .w(island.clock_width)
        .h(island.slot)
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
