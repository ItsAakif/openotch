//! The Material glass painters for the three floating islands.
//!
//! Every surface matches the floating Material control card: a near-black
//! glass plate (`M3E_DOCK_GLASS`, `#101010` at 88%), a 1 pt hairline rim
//! (`M3E_DOCK_RIM`, white at 10%) and a soft contact shadow
//! (`M3E_DOCK_SHADOW`). The shared anatomy in the parent module owns layout,
//! hit regions, drag and every panel; these painters replace only the Material
//! plate, the nav slot with its soft chip and accent underline, the Start and
//! search pills, the tray targets, the clock and the overflow mark.
//!
//! State layers are neutral translucent white washes over the glass, and the
//! live accent is reserved for the foreground underline, charging battery and
//! the open state fill.

use openotch_platform::notifications::NotificationAccess;
use openotch_platform::taskbar::AppEntry;
use openotch_ui::glass::{glass_surface, material, sheen};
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

/// One Material glass island plate at a display-local rectangle.
///
/// The plate uses the shared Smooth glass recipe: the translucent pane tint
/// over Rune's native Glass material when the window supports it, the dense
/// fallback otherwise, the 28 pt panel radius (clamped to the plate height),
/// the gradient rim, the Soft + Tight shadows and the top sheen. Headless
/// fixture scenes pass a blur so the wallpaper frosts behind the plate. It is
/// the plate's pointer target: a press either closes the open popover or opens
/// Start.
pub(super) fn plate(
    island: &IslandTokens,
    native_glass: bool,
    fixture_blur: f32,
    rect: Rect,
    key: &'static str,
    action: PlatePress,
) -> El {
    let recipe = material::glass();
    let radius = island.plate_radius.min(rect.height / 2.0);
    let base = el()
        .absolute(rect.x, rect.y)
        .w(rect.width)
        .h(rect.height)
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
        });
    glass_surface(base, &recipe, native_glass, fixture_blur)
        .radius(radius)
        .child(sheen(radius, recipe.sheen))
}

/// One nav slot with the Material active chip and accent underline.
///
/// The paint and hit box is 56 pt wide and fills the 52 pt plate; the chip is
/// a compact 44 x 32 soft tonal glass chip centred in it, with 6 pt side
/// margins and a 14 pt corner radius (`M3E_DOCK_CHIP_RADIUS`), never a
/// full-width box. An idle slot is transparent, a running app carries the 4 pt
/// muted dot, and the foreground app carries the soft chip with a 24 pt
/// on-surface icon and a 16 x 3 accent underline at the slot bottom.
/// Non-foreground slots reuse the same inset chip for their hover/drag state
/// layer. The hovered slot scales by `BAR_MAGNIFY` on the bar's
/// `magnify_motion` curve, matching the iOS dock's hover magnification.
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
    let layer = dragged || hovered;
    // The chip is the state surface: a neutral translucent wash that lifts off
    // the glass plate. A foreground slot paints the resting soft chip plus the
    // accent underline; a background slot keeps the chip at zero opacity until
    // hovered or dragged, then fades the same tint in.
    let fill = if dragged {
        tokens::M3E_DOCK_CHIP_DRAG
    } else {
        island.indicator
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
        // The foreground chip keeps its spatial spring motion, with the accent
        // underline pinned to the slot bottom below it.
        let underline_w = tokens::M3E_DOCK_UNDERLINE_W.min(width);
        let underline_h = tokens::M3E_DOCK_UNDERLINE_H;
        body = body
            .child(
                el().size(indicator_w, indicator_h)
                    .radius(island.slot_radius)
                    .fill(fill)
                    .absolute(indicator_x, indicator_y)
                    .key(format!("island-indicator-{slot}"))
                    .transition(Transition::opacity())
                    .transition_motion(tokens::M3E_SPATIAL_FAST, tokens::M3E_SPATIAL_FAST),
            )
            .child(
                el().size(underline_w, underline_h)
                    .radius(tokens::M3E_DOCK_UNDERLINE_RADIUS)
                    .fill(island.accent)
                    .absolute(
                        (width - underline_w) / 2.0,
                        (height - tokens::M3E_DOCK_UNDERLINE_INSET - underline_h).max(0.0),
                    )
                    .key(format!("island-underline-{slot}")),
            );
    } else {
        // A persistent hover/drag layer whose opacity tweens on a short
        // ease-out curve: no spring overshoot, no mount pop-in and no exit
        // jump when the pointer moves between slots.
        let opacity = if layer { 1.0 } else { 0.0 };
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
    let ink = if foreground {
        island.indicator_ink
    } else {
        tokens::M3E_DOCK_MUTED
    };
    let icon = match super::slot_icon(state, island, bar, &app.id, foreground) {
        super::SlotIcon::Artwork => {
            super::super::view::program_icon_untainted(state, &app.id, bar, island.icon)
        }
        super::SlotIcon::Fallback(_) => neutral_glyph(island.icon, ink),
    };
    body = body.child(
        el().size(island.icon, island.icon)
            .absolute((width - island.icon) / 2.0, (height - island.icon) / 2.0)
            .center()
            .child(icon),
    );
    if running && !foreground {
        body = body.child(
            el().size(island.dot, island.dot)
                .radius(island.dot / 2.0)
                .fill(tokens::M3E_DOCK_MUTED)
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

/// The Start target: a 48 pt tonal circle carrying the 24 pt Windows mark.
pub(super) fn start(state: &BarState, bar: &BarTokens, island: &IslandTokens, anchor: Rect) -> El {
    let open = matches!(state.flyout, FlyoutState::Start { .. });
    el().size(island.start_width, island.start_width)
        .key("island-start")
        .radius(tokens::M3E_DOCK_PILL_RADIUS)
        .fill(if open {
            island.state_focus
        } else {
            tokens::M3E_DOCK_CONTAINER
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
        .child(icon(&icons::WINDOWS, tokens::M3E_ICON).color(tokens::M3E_DOCK_ON_SURFACE))
}

/// The search pill: a 236 x 40 glass pill with a 20 pt magnifier, a muted
/// "Search apps" placeholder and label-large text. Submitting or pressing
/// routes the typed seed through `open_search_entry`.
pub(super) fn search(state: &BarState, _bar: &BarTokens, island: &IslandTokens) -> El {
    let (label, accessible) = super::super::view::search_entry_labels(state);
    row()
        .key("island-search")
        .w(tokens::M3E_SEARCH_WIDTH)
        .h(tokens::M3E_DOCK_SEARCH_H)
        .ml(island.gap)
        .radius(tokens::M3E_DOCK_SEARCH_RADIUS)
        .fill(tokens::M3E_DOCK_FIELD)
        .px(tokens::M3E_DOCK_SEARCH_PAD)
        .gap(tokens::M3E_DOCK_SEARCH_GAP)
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
            icon(&icons::SEARCH, tokens::M3E_DOCK_SEARCH_GLYPH)
                .key("island-search-icon")
                .color(tokens::M3E_DOCK_MUTED),
        )
        .child(super::super::view::search_field_press_launch(
            text_input(&state.search_edit, tokens::M3E_DOCK_SEARCH_TEXT)
                .key("island-search-input")
                .grow(1.0)
                .min_w(0.0)
                .single_line()
                .placeholder("Search apps", tokens::M3E_DOCK_MUTED)
                .label_static("Search apps")
                .on_edit(|s: &mut BarState| &mut s.search_edit)
                .on_input_change(|s: &mut BarState, _tx| s.sync_search_text())
                .on_submit(move |s: &mut BarState, _tx| {
                    let seed = s.search_text.clone();
                    s.open_search_entry(Some(seed));
                }),
        ))
}

/// The compact search target: a 48 pt tonal circle on the glass plate.
pub(super) fn search_icon(bar: &BarTokens, island: &IslandTokens) -> El {
    el().size(island.start_width, island.start_width)
        .key("island-search")
        .ml(island.gap)
        .radius(tokens::M3E_DOCK_PILL_RADIUS)
        .fill(tokens::M3E_DOCK_CONTAINER)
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
        .child(
            icon(&icons::SEARCH, tokens::M3E_DOCK_SEARCH_GLYPH).color(tokens::M3E_DOCK_ON_SURFACE),
        )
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
            tokens::M3E_DOCK_MUTED,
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
        let size = tokens::M3E_DOCK_BADGE_SIZE;
        target = target.child(
            el().key("island-unread-dot")
                .size(size, size)
                .radius(size / 2.0)
                .fill(tokens::M3E_DOCK_BADGE)
                .absolute(
                    island.tray_target - size - tokens::M3E_DOCK_BADGE_INSET,
                    tokens::M3E_DOCK_BADGE_INSET,
                ),
        );
    }
    target
}

/// Whether a live status symbol is on (`M3E_DOCK_ON_SURFACE`) or off (muted).
fn ink(_bar: &BarTokens, on: bool) -> Color {
    if on {
        tokens::M3E_DOCK_ON_SURFACE
    } else {
        tokens::M3E_DOCK_MUTED
    }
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
pub(super) fn overflow(_bar: &BarTokens) -> El {
    icon(&icons_material::MORE, tokens::M3E_ICON).color(tokens::M3E_DOCK_MUTED)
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
                .color(tokens::M3E_DOCK_ON_SURFACE),
        )
        .child(
            text(compact_date(&state.date_label).to_uppercase())
                .font(island.date_text)
                .color(tokens::M3E_DOCK_MUTED)
                .truncate(),
        );
    apply_clock_align(column, bar)
}
