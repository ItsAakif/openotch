//! The shared bar view and the four theme bodies.
//!
//! The view is pure: it reads `BarState` and returns an element tree. Only the
//! app targets, the system targets and the bar body are hit regions; the rest
//! of the display stays click-through because the overlay uses
//! `OverlayInput::Regions`. The bar never requests keys and never takes focus.

use openotch_platform::taskbar::AppEntry;
use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{
    Color, Cx, El, Icon, PointerPress, SurfaceFit, WindowBackdrop, col, el, icon, row, text,
};
use openotch_ui::theme::{BarTokens, Theme};
use openotch_ui::{icons_haze, icons_ios, icons_material, icons_nothing, tokens};

use super::state::{Event, State, step};
use super::{BarState, ShellAction};

mod haze;
mod ios;
mod material;
mod nothing;

/// Build the bar view for the full overlay canvas.
pub fn view(state: &BarState, cx: &mut Cx<BarState>) -> El {
    cx.reduced_motion(state.reduce_motion);
    let bar = state.tokens().bar();
    // Acrylic is an explicit beta opt-in and only when DWM reports support;
    // otherwise the theme's measured tint-and-rim glass is the fallback.
    let acrylic = state.acrylic && cx.window_backdrop_supported(WindowBackdrop::Acrylic);
    let body = match state.theme {
        Theme::Ios => ios::body(state, &bar, acrylic),
        Theme::Material => material::body(state, &bar),
        Theme::Haze => haze::body(state, &bar),
        Theme::Nothing => nothing::body(state, &bar),
    };
    // Auto-hide slides the whole body below the bottom edge and leaves a thin
    // bottom-edge trigger. The body and the trigger share the same step path, so
    // the pointer can never land in a state with neither surface.
    let slid = state.auto_hide && state.visibility == State::Peek;
    let slide = slide_offset(
        state.auto_hide,
        state.visibility,
        bar.height,
        state.edge_inset,
    );
    let mut body = body
        .key("bar-body")
        .hit()
        .offset(0.0, slide)
        .offset_motion(motion::SMOOTH)
        .on_hover_change(move |s: &mut BarState, inside, tx| {
            let (next, effects) = step(s.visibility, Event::Hover(inside), s.auto_hide);
            if effects.changed {
                s.visibility = next;
                s.hovered = None;
                if !s.reduce_motion {
                    tx.animated();
                }
            }
        })
        .on_press(|s: &mut BarState| s.menu = None)
        .on_secondary_press(|s: &mut BarState, press: PointerPress, _tx| {
            s.menu = Some(super::MenuState {
                x: press.x,
                y: press.y,
            });
            s.hovered = None;
        });
    if let Some(notice) = &state.notice {
        body = body.help(notice.clone());
    }
    let mut root = col()
        .w_full()
        .h_full()
        .items_center()
        .justify_end()
        .pb(state.edge_inset)
        .child(body);
    if slid {
        root = root.child(
            row()
                .w_full()
                .h(tokens::BAR_PADDING)
                .key("bar-edge")
                .hit()
                .role("button")
                .label_static("Show taskbar")
                .focusable(true)
                .on_hover_change(move |s: &mut BarState, inside, tx| {
                    if !inside {
                        return;
                    }
                    let (next, effects) = step(s.visibility, Event::Hover(true), true);
                    if effects.changed {
                        s.visibility = next;
                        if !s.reduce_motion {
                            tx.animated();
                        }
                    }
                })
                .on_press(|s: &mut BarState| {
                    let (next, effects) = step(s.visibility, Event::Show, true);
                    if effects.changed {
                        s.visibility = next;
                    }
                }),
        );
    }
    if let Some(menu) = context_menu(state, &bar) {
        root = root.child(menu);
    }
    root
}

/// The body fill for a glass theme, switching to the thinner acrylic tint when
/// DWM can blur behind it.
pub(super) fn glass_body(bar: &BarTokens, acrylic: bool) -> openotch_ui::rune::Color {
    if bar.glass && acrylic {
        tokens::BAR_ACRYLIC_BODY
    } else {
        bar.body
    }
}

/// Lay out the bar the Windows way: system controls at the leading edge, the
/// app strip centred, the tray at the trailing edge.
///
/// The two side sections grow by the same amount, so the app strip stays on
/// the bar's centre line even when the two side clusters are different widths.
pub(super) fn windows_row(left: El, center: El, right: El, gap: f32) -> El {
    row()
        .w_full()
        .h_full()
        .justify_center()
        .items_center()
        .child(
            row()
                .pin(Some(gap), Some(0.0), None, Some(0.0))
                .justify_start()
                .items_center()
                .child(left),
        )
        .child(center)
        .child(
            row()
                .pin(None, Some(0.0), Some(gap), Some(0.0))
                .justify_end()
                .items_center()
                .child(right),
        )
}

/// The distance the body has slid below the bottom edge.
///
/// `Peek` with auto-hide on is the only state that moves; a static bar and a
/// shown bar both rest at zero.
#[must_use]
pub(super) fn slide_offset(
    auto_hide: bool,
    visibility: State,
    bar_height: f32,
    edge_inset: f32,
) -> f32 {
    if auto_hide && visibility == State::Peek {
        bar_height + edge_inset + tokens::BAR_PADDING
    } else {
        0.0
    }
}

/// The icons one theme's bar draws.
pub(super) struct BarGlyphs {
    pub start: &'static Icon,
    pub search: &'static Icon,
    pub wifi: &'static Icon,
    pub volume_up: &'static Icon,
    pub volume_down: &'static Icon,
    pub mute: &'static Icon,
    pub battery: &'static Icon,
    pub battery_charging: &'static Icon,
    pub bell: &'static Icon,
}

/// The Start, Search, Task View and tray glyphs for one theme.
pub(super) fn glyphs(theme: Theme) -> BarGlyphs {
    match theme {
        Theme::Ios => BarGlyphs {
            start: &icons_ios::GRID_ICON,
            search: &icons_ios::GLOBE_ICON,
            wifi: &icons_ios::WIFI_ICON,
            volume_up: &icons_ios::VOLUME_UP_ICON,
            volume_down: &icons_ios::VOLUME_DOWN_ICON,
            mute: &icons_ios::MUTE_ICON,
            battery: &icons_ios::BATTERY_ICON,
            battery_charging: &icons_ios::BATTERY_CHARGING_ICON,
            bell: &icons_ios::BELL_ICON,
        },
        Theme::Material => BarGlyphs {
            start: &icons_material::MORE,
            search: &icons_material::GLOBE,
            wifi: &icons_material::WIFI,
            volume_up: &icons_material::VOLUME_UP,
            volume_down: &icons_material::VOLUME_DOWN,
            mute: &icons_material::MUTE,
            battery: &icons_material::BATTERY,
            battery_charging: &icons_material::BATTERY_CHARGING,
            bell: &icons_material::BELL,
        },
        Theme::Haze => BarGlyphs {
            start: &icons_haze::MORE,
            search: &icons_haze::GLOBE,
            wifi: &icons_haze::WIFI,
            volume_up: &icons_haze::VOLUME_UP,
            volume_down: &icons_haze::VOLUME_DOWN,
            mute: &icons_haze::MUTE,
            battery: &icons_haze::BATTERY,
            battery_charging: &icons_haze::BATTERY_CHARGING,
            bell: &icons_haze::BELL,
        },
        Theme::Nothing => BarGlyphs {
            start: &icons_nothing::MORE,
            search: &icons_nothing::GLOBE,
            wifi: &icons_nothing::WIFI,
            volume_up: &icons_nothing::VOLUME_UP,
            volume_down: &icons_nothing::VOLUME_DOWN,
            mute: &icons_nothing::MUTE,
            battery: &icons_nothing::BATTERY,
            battery_charging: &icons_nothing::BATTERY_CHARGING,
            bell: &icons_nothing::BELL,
        },
    }
}

/// A short, honest window state for the accessible label.
pub(super) fn app_label(entry: &AppEntry) -> String {
    let count = entry.windows.len();
    let minimized = entry.windows.iter().any(|window| window.minimized);
    let status = if count > 1 {
        if minimized {
            format!("{count} windows, one minimized")
        } else {
            format!("{count} windows")
        }
    } else if minimized {
        String::from("Minimized")
    } else if entry.running {
        String::from("Running")
    } else if entry.pinned {
        String::from("Pinned")
    } else {
        String::from("Not running")
    };
    format!("{}: {status}", entry.name)
}

/// One program icon, or the monogram fallback for a missing or monochrome slot.
pub(super) fn program_icon(
    state: &BarState,
    index: usize,
    entry: &AppEntry,
    bar: &BarTokens,
) -> El {
    let size = bar.icon_size;
    let frame = el().size(size, size).center();
    if bar.monochrome {
        return frame.child(
            text(initial(entry))
                .font(tokens::BAR_NOTHING_LABEL_TEXT)
                .color(bar.text),
        );
    }
    if let Some(pixels) = state.apps.icon(index) {
        return frame.child(el().w_full().h_full().pixels_fit(pixels, SurfaceFit::Fit));
    }
    frame
        .radius(size * tokens::BAR_MONOGRAM_RADIUS_FACTOR)
        .fill(bar.accent.alpha(tokens::CHIP_TINT_ALPHA))
        .center()
        .child(
            text(initial(entry))
                .font(tokens::BAR_LABEL_TEXT)
                .color(bar.accent),
        )
}

/// The uppercase first letter of an app name.
fn initial(entry: &AppEntry) -> String {
    entry.name.chars().next().map_or_else(
        || String::from("?"),
        |letter| letter.to_uppercase().collect(),
    )
}

/// Make one app target pressable, focusable and magnifying.
pub(super) fn app_button(
    state: &BarState,
    index: usize,
    entry: &AppEntry,
    bar: &BarTokens,
    target: El,
) -> El {
    let hwnd = entry.windows.first().map_or(0, |window| window.hwnd);
    let app = entry.id.clone();
    target
        .key(format!("bar-app-{index}"))
        .hit()
        .role("button")
        .label(app_label(entry))
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .scale(if state.hovered == Some(index) {
            tokens::BAR_MAGNIFY
        } else {
            1.0
        })
        .scale_motion(motion::POP)
        .on_press(move |s: &mut BarState| activate(s, app.clone(), hwnd))
        .on_hover_change(move |s: &mut BarState, inside, _tx| {
            if inside {
                s.hovered = Some(index);
            } else if s.hovered == Some(index) {
                s.hovered = None;
            }
        })
}

/// Send one activation command to the app worker.
fn activate(state: &mut BarState, app: openotch_platform::taskbar::AppId, hwnd: i64) {
    state.menu = None;
    if hwnd == 0 {
        state.notice = Some(String::from("This app has no window to activate"));
        return;
    }
    match &state.apps_tx {
        Some(apps_tx) => {
            if apps_tx
                .send(openotch_platform::taskbar::AppsCommand::Activate { app, hwnd })
                .is_err()
            {
                state.notice = Some(String::from("The app worker has stopped"));
            }
        }
        None => state.notice = Some(String::from("App activation is unavailable in this run")),
    }
}

/// The stable key for a control or menu action.
pub(super) const fn shell_key(action: &ShellAction) -> &'static str {
    match action {
        ShellAction::Start => "bar-start",
        ShellAction::Search => "bar-search",
        ShellAction::SearchText(_) => "bar-search-field",
        ShellAction::TaskManager => "bar-menu-taskmgr",
        ShellAction::TaskbarSettings => "bar-menu-taskbar",
    }
}

/// One 32 pt Start, Search or Task View target.
pub(super) fn control_target(
    bar: &BarTokens,
    surface: Color,
    glyph: &'static Icon,
    label: &'static str,
    action: ShellAction,
) -> El {
    el().size(tokens::BAR_SYSTEM_TARGET, tokens::BAR_SYSTEM_TARGET)
        .key(shell_key(&action))
        .radius(bar.tile_radius)
        .fill(surface)
        .hit()
        .center()
        .role("button")
        .label_static(label)
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .on_press(move |s: &mut BarState| request_shell(s, action.clone()))
        .child(icon(glyph, tokens::BAR_SYSTEM_GLYPH).color(bar.text))
}

/// The two Windows controls: the real Start menu and the real Search surface.
///
/// When `search_bar` is on, Search is a field instead of one icon. Pressing the
/// field submits its text; Win+S with no text is the honest fallback.
pub(super) fn controls_row(state: &BarState, bar: &BarTokens, surface: Color) -> El {
    let glyph = glyphs(state.theme);
    let mut row = row()
        .gap(tokens::BAR_ITEM_GAP)
        .items_center()
        .child(control_target(
            bar,
            surface,
            glyph.start,
            "Start",
            ShellAction::Start,
        ));
    if state.search_bar {
        row = row.child(search_field_target(state, bar, surface, glyph.search));
    } else {
        row = row.child(control_target(
            bar,
            surface,
            glyph.search,
            "Search",
            ShellAction::Search,
        ));
    }
    row
}

/// The compact search field: a magnifier, the typed text or its placeholder.
fn search_field_target(
    state: &BarState,
    bar: &BarTokens,
    surface: Color,
    glyph: &'static Icon,
) -> El {
    let typed = state.search_text.clone();
    let label = if typed.is_empty() {
        String::from("Search")
    } else {
        typed.clone()
    };
    row()
        .key("bar-search-field")
        .w(tokens::BAR_MENU_WIDTH)
        .h(tokens::BAR_SYSTEM_TARGET)
        .radius(bar.tile_radius)
        .fill(surface)
        .px(tokens::BAR_PADDING)
        .gap(tokens::BAR_LABEL_GAP)
        .items_center()
        .hit()
        .role("textbox")
        .label(format!("Search Windows: {label}"))
        .help(label.clone())
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .on_press(|s: &mut BarState| {
            let text = s.search_text.clone();
            request_shell(s, ShellAction::SearchText(text));
        })
        .child(icon(glyph, tokens::BAR_SYSTEM_GLYPH).color(bar.text_secondary))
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

/// The four read-only tray indicators plus the clock over date.
pub(super) fn tray_row(state: &BarState, bar: &BarTokens, surface: Color) -> El {
    let glyph = glyphs(state.theme);
    let tray = &state.tray;
    let wifi_color = if tray.radios.wifi == Some(true) {
        bar.text
    } else {
        bar.text_secondary
    };
    let (volume_glyph, volume_color) = if !tray.audio.available || tray.audio.muted {
        (glyph.mute, bar.text_secondary)
    } else if tray.audio.volume_percent >= 50 {
        (glyph.volume_up, bar.text)
    } else {
        (glyph.volume_down, bar.text)
    };
    let (battery_glyph, battery_color) = match tray.system.snapshot.battery_percent {
        Some(_) if tray.system.snapshot.charging == Some(true) => {
            (glyph.battery_charging, tokens::ACCENT_GREEN)
        }
        Some(_) => (glyph.battery, tokens::ACCENT_GREEN),
        None => (glyph.battery, bar.text_secondary),
    };
    let notification_color = if tray.notifications.access
        == openotch_platform::notifications::NotificationAccess::Allowed
    {
        bar.text
    } else {
        bar.text_secondary
    };
    let mut tray_row = row()
        .gap(tokens::BAR_ITEM_GAP)
        .items_center()
        .child(tray_target(
            bar,
            surface,
            glyph.wifi,
            tray.wifi_label(),
            "bar-wifi",
            wifi_color,
            None,
        ))
        .child(tray_target(
            bar,
            surface,
            volume_glyph,
            tray.audio_label(),
            "bar-volume",
            volume_color,
            None,
        ))
        .child(tray_target(
            bar,
            surface,
            battery_glyph,
            tray.battery_label(),
            "bar-battery",
            battery_color,
            None,
        ));
    let unread = tray.unread_notifications();
    let dot = (unread > 0).then_some(tokens::ACCENT_RED);
    tray_row = tray_row.child(tray_target(
        bar,
        surface,
        glyph.bell,
        tray.notifications_label(),
        "bar-notifications",
        notification_color,
        dot,
    ));
    tray_row
        .gap(tokens::BAR_TRAY_GAP)
        .child(clock_column(state, bar, state.theme == Theme::Ios))
}

/// One read-only 32 pt tray indicator, optionally with an unread dot.
pub(super) fn tray_target(
    bar: &BarTokens,
    surface: Color,
    glyph: &'static Icon,
    label: String,
    key: &'static str,
    color: Color,
    dot: Option<Color>,
) -> El {
    let mut target = el()
        .size(tokens::BAR_SYSTEM_TARGET, tokens::BAR_SYSTEM_TARGET)
        .key(key)
        .radius(bar.tile_radius)
        .fill(surface)
        .center()
        .role("image")
        .label(label.clone())
        .help(label)
        .child(icon(glyph, tokens::BAR_SYSTEM_GLYPH).color(color));
    if let Some(dot) = dot {
        target = target.child(
            el().size(tokens::BAR_UNREAD_DOT, tokens::BAR_UNREAD_DOT)
                .radius(tokens::BAR_UNREAD_DOT / 2.0)
                .fill(dot)
                .absolute(
                    tokens::BAR_SYSTEM_TARGET
                        - tokens::BAR_UNREAD_DOT
                        - tokens::BAR_UNREAD_DOT_INSET,
                    tokens::BAR_UNREAD_DOT_INSET,
                ),
        );
    }
    target
}

/// Ask the native shell worker for one action, or name why it is unavailable.
pub(super) fn request_shell(state: &mut BarState, action: ShellAction) {
    state.menu = None;
    match &state.shell_tx {
        Some(shell_tx) => {
            if shell_tx.send(action).is_err() {
                state.notice = Some(String::from("The shell action worker has stopped"));
            }
        }
        None => {
            state.notice = Some(String::from(
                "The native shell action is unavailable in this run",
            ));
        }
    }
}

/// The themed right-click menu above the bar body.
pub(super) fn context_menu(state: &BarState, bar: &BarTokens) -> Option<El> {
    let menu = state.menu?;
    let width = tokens::BAR_MENU_WIDTH;
    let height = tokens::BAR_MENU_ITEM_HEIGHT * 2.0
        + tokens::BAR_MENU_ITEM_GAP
        + tokens::BAR_MENU_PADDING * 2.0;
    let x = (menu.x - width / 2.0).clamp(0.0, (state.bar_width - width).max(0.0));
    let y = (menu.y - height - tokens::BAR_MENU_GAP).max(0.0);
    Some(
        col()
            .absolute(x, y)
            .w(width)
            .radius(tokens::BAR_MENU_RADIUS)
            .fill(menu_fill(bar))
            .border(tokens::BAR_GLASS_RIM_WIDTH, bar.rim)
            .box_shadow(bar.shadow)
            .padding(tokens::BAR_MENU_PADDING)
            .gap(tokens::BAR_MENU_ITEM_GAP)
            .child(menu_item(bar, "Task Manager", ShellAction::TaskManager))
            .child(menu_item(
                bar,
                "Taskbar settings",
                ShellAction::TaskbarSettings,
            )),
    )
}

/// The menu surface: the body where it is opaque, the chip where it is not.
fn menu_fill(bar: &BarTokens) -> Color {
    if bar.body.a >= 0.5 {
        bar.body
    } else {
        bar.chip
    }
}

/// One themed context-menu row.
fn menu_item(bar: &BarTokens, title: &'static str, action: ShellAction) -> El {
    row()
        .h(tokens::BAR_MENU_ITEM_HEIGHT)
        .w_full()
        .radius(tokens::CONTROL_RADIUS)
        .items_center()
        .px(tokens::BAR_MENU_PADDING * 2.0)
        .key(shell_key(&action))
        .hit()
        .role("button")
        .label_static(title)
        .focusable(true)
        .hover(bar.hover)
        .press_scale(tokens::PRESS_SCALE)
        .on_press(move |s: &mut BarState| request_shell(s, action.clone()))
        .child(text(title).font(tokens::BAR_MENU_TEXT).color(bar.text))
}

/// The clock plus date column used by every tray.
pub(super) fn clock_column(state: &BarState, bar: &BarTokens, ampm: bool) -> El {
    let time = if ampm {
        state.clock_ampm.clone()
    } else {
        state.clock_label.clone()
    };
    col()
        .items_start()
        .justify_center()
        .gap(tokens::BAR_LABEL_GAP)
        .child(
            text(time)
                .key("bar-clock")
                .font(bar.clock_text)
                .color(bar.text),
        )
        .child(
            text(state.date_label.clone())
                .key("bar-date")
                .font(tokens::BAR_DATE_TEXT)
                .color(bar.text_secondary)
                .truncate(),
        )
}

/// A running-state dot; Nothing keeps the only red.
pub(super) fn live_dot(bar: &BarTokens) -> El {
    el().size(tokens::BAR_DOT, tokens::BAR_DOT)
        .radius(tokens::BAR_DOT / 2.0)
        .fill(bar.live)
}

/// A short accent underline under the focused or running app.
pub(super) fn underline(fill: openotch_ui::rune::Color) -> El {
    el().w(tokens::BAR_UNDERLINE_WIDTH)
        .h(tokens::BAR_UNDERLINE_HEIGHT)
        .radius(tokens::BAR_UNDERLINE_HEIGHT / 2.0)
        .fill(fill)
}

/// The app roster summary for an empty or unavailable bar.
pub(super) fn roster_note(state: &BarState) -> String {
    if let Some(reason) = state.apps.error.as_deref() {
        return String::from(reason);
    }
    String::from("No open apps")
}

/// Whether the bar should draw its honest note instead of app targets.
pub(super) fn roster_empty(state: &BarState) -> bool {
    state.apps.snapshot.apps.is_empty()
}

/// The snapshot index of the active app: the first entry with a window.
///
/// Stage A sorts entries by first-seen z-order and each app's windows by
/// foreground order, so the first app with a window is the most recently
/// focused one. The bar draws a short accent underline under it.
pub(super) fn active(state: &BarState) -> Option<usize> {
    state
        .apps
        .snapshot
        .apps
        .iter()
        .position(|app| !app.windows.is_empty())
}

/// The snapshot indices the bar draws, in pinned-first order.
pub(super) fn ordered(state: &BarState) -> Vec<usize> {
    state.apps.ordered()
}

/// The app entry at a snapshot index.
pub(super) fn entry(state: &BarState, index: usize) -> Option<&AppEntry> {
    state.apps.snapshot.apps.get(index)
}
