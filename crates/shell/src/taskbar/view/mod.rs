//! The shared bar view and the five theme bodies.
//!
//! The view is pure: it reads `BarState` and returns an element tree. Only the
//! app targets, the system targets and the bar body are hit regions; the rest
//! of the display stays click-through because the overlay uses
//! `OverlayInput::Regions`. The bar never requests keys and never takes focus.

use std::time::Duration;

use openotch_platform::taskbar::AppEntry;
use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{
    Color, Cx, El, Icon, PointerPress, SurfaceFit, WindowBackdrop, col, el, icon, row, text,
};
use openotch_ui::theme::{BarTokens, Theme};
use openotch_ui::{icons, icons_haze, icons_ios, icons_material, icons_nothing, tokens};

use super::flyout::{FlyoutEvent, FlyoutState, step};
use super::geometry::{
    self, BarFrame, BarMetrics, ClusterLayout, ControlWidths, LayoutInput, MonitorFrame, Rect,
    Size, StateMetrics,
};
use super::state::{Event, State, step as visibility_step};
use super::{BarState, ShellAction};

mod haze;
mod ios;
mod macos;
mod material;
mod nothing;

/// Build the bar view for the full overlay canvas.
pub fn view(state: &BarState, cx: &mut Cx<BarState>) -> El {
    cx.reduced_motion(state.reduce_motion);
    if state.visibility == State::Off {
        return col().w_full().h_full();
    }
    let bar = state.tokens().bar();
    // The iOS dock asks for Rune's per-element system material only when the
    // window reports blur support; every other path is the authored tint, rim,
    // shadow and static grain fallback. No whole-window acrylic is requested.
    let native_material = cx.window_backdrop_supported(WindowBackdrop::Blur);
    let body = match state.theme {
        Theme::Ios => ios::body(state, &bar, native_material),
        Theme::Material => material::body(state, &bar),
        Theme::Haze => haze::body(state, &bar),
        Theme::Nthing => nothing::body(state, &bar),
        Theme::Macos => macos::body(state, &bar, native_material),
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
    let leave_delay = if matches!(state.theme, Theme::Ios | Theme::Macos) {
        Duration::from_millis(tokens::BAR_IOS_AUTO_HIDE_MS)
    } else {
        Duration::from_millis(tokens::BAR_AUTO_HIDE_MS)
    };
    let mut body = body
        .key("bar-body")
        .hit()
        .offset(0.0, slide)
        .offset_motion(motion::SMOOTH)
        .hover_delays(Duration::ZERO, leave_delay)
        .on_hover_change(move |s: &mut BarState, inside, tx| {
            let (next, effects) = visibility_step(s.visibility, Event::Hover(inside), s.auto_hide);
            if effects.changed {
                s.visibility = next;
                s.hovered = None;
                s.pointer_x = None;
                if !s.reduce_motion {
                    tx.animated();
                }
            }
        })
        .on_press(|s: &mut BarState| {
            s.menu = None;
            let (next, _) = step(&s.flyout, FlyoutEvent::PressBar);
            s.flyout = next;
        })
        .on_secondary_press(|s: &mut BarState, press: PointerPress, _tx| {
            s.menu = Some(super::MenuState {
                x: press.x,
                y: press.y,
            });
            s.hovered = None;
            s.flyout.close();
        });
    if let Some(notice) = &state.notice {
        body = body.help(notice.clone());
    }
    let mut root = col()
        .w_full()
        .h_full()
        .items_center()
        .justify_end()
        .pb(state.edge_inset);
    if matches!(state.flyout, FlyoutState::Overflow { .. })
        && !slid
        && let Some(flyout) = overflow_flyout(state, &bar)
    {
        root = root.child(flyout);
    }
    if let Some(notice) = &state.notice {
        root = root.child(notice_banner(&bar, notice));
    }
    root = root.child(body);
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
                }),
        );
    }
    if let Some(menu) = context_menu(state, &bar) {
        root = root.child(menu);
    }
    root
}

/// The measured metrics the pure layout consumes for this theme and state.
#[must_use]
pub(super) fn metrics(state: &BarState, bar: &BarTokens) -> BarMetrics {
    let search_width = if state.search_bar {
        tokens::BAR_MENU_WIDTH
    } else {
        bar.tile_size
    };
    BarMetrics {
        band: bar.height,
        tile: Size {
            width: bar.tile_size,
            height: bar.button_height,
        },
        icon: bar.icon_size,
        radius: bar.radius,
        gutter: bar.padding,
        bottom_margin: state.edge_inset,
        control_widths: ControlWidths {
            start: bar.tile_size,
            search: search_width,
            gap: bar.gap,
        },
        tray_width: tray_width(),
        app_gap: bar.gap,
        state: StateMetrics {
            running_width: tokens::BAR_STATE_RUNNING_WIDTH,
            running_height: tokens::BAR_STATE_RUNNING_HEIGHT,
            inset: tokens::BAR_STATE_PILL_BOTTOM,
        },
    }
}

/// The tray run's measured content width.
///
/// The old capacity used a hardcoded 320 pt reserve. This sums the actual
/// targets, gaps, clock column and trailing sliver so capacity follows the real
/// content.
#[must_use]
fn tray_width() -> f32 {
    let targets = 5.0 * tokens::BAR_SYSTEM_TARGET;
    let gaps = 6.0 * tokens::BAR_TRAY_GAP;
    let clock = tokens::BAR_CLOCK_WIDTH;
    let sliver = tokens::BAR_SHOW_DESKTOP_WIDTH;
    targets + gaps + clock + sliver + tokens::BAR_TRAY_PADDING * 2.0
}

/// The pure frame for this state. The display width is the live overlay width
/// or the headless scene width, never a flex guess.
#[must_use]
pub(super) fn frame(state: &BarState, bar: &BarTokens) -> BarFrame {
    let width = if state.bar_width.is_finite() && state.bar_width > 0.0 {
        state.bar_width
    } else {
        bar.width
    };
    let bounds = Rect::new(0.0, 0.0, width, bar.height);
    let input = LayoutInput {
        monitor: MonitorFrame {
            bounds,
            work_area: bounds,
            scale: 1.0,
            primary: true,
        },
        metrics: metrics(state, bar),
        layout: match state.layout {
            super::TaskbarLayout::Centered => ClusterLayout::Centered,
            super::TaskbarLayout::Split => ClusterLayout::Split,
        },
        roster: state.apps.snapshot.apps.len(),
        tray: state.is_primary,
    };
    geometry::layout(&input)
}

/// The app slots the free band fits, bounded by the token maximum.
#[must_use]
pub(super) fn capacity(state: &BarState, bar: &BarTokens) -> usize {
    geometry::capacity(&LayoutInput {
        monitor: MonitorFrame {
            bounds: Rect::new(0.0, 0.0, state.bar_width.max(bar.width), bar.height),
            work_area: Rect::new(0.0, 0.0, state.bar_width.max(bar.width), bar.height),
            scale: 1.0,
            primary: true,
        },
        metrics: metrics(state, bar),
        layout: match state.layout {
            super::TaskbarLayout::Centered => ClusterLayout::Centered,
            super::TaskbarLayout::Split => ClusterLayout::Split,
        },
        roster: state.apps.snapshot.apps.len(),
        tray: state.is_primary,
    })
    .min(tokens::BAR_APP_CAPACITY_MAX)
}

/// Lay out the bar from [`frame`]: controls leading in `Split`, one cluster
/// centred on the display, tray flush right.
///
/// The middle spacer grows instead of the cluster, so the cluster keeps its
/// monitor-centred x even when the body is wider than the preferred bar.
pub(super) fn windows_row(
    state: &BarState,
    bar: &BarTokens,
    left: El,
    center: El,
    right: El,
) -> El {
    let frame = frame(state, bar);
    let trailing = el().w(bar.padding);
    let mut row = row().w_full().h_full().items_center();
    match state.layout {
        super::TaskbarLayout::Centered => {
            row = row
                .child(el().w(frame.cluster.x))
                .child(center.w(frame.cluster.width).justify_center())
                .child(el().grow(1.0))
                .child(right.w(frame.tray.width))
                .child(trailing);
        }
        super::TaskbarLayout::Split => {
            let after_controls = (frame.cluster.x - frame.controls.right()).max(0.0);
            row = row
                .child(el().w(frame.controls.x))
                .child(left.w(frame.controls.width))
                .child(el().w(after_controls))
                .child(center.w(frame.cluster.width).justify_center())
                .child(el().grow(1.0))
                .child(right.w(frame.tray.width))
                .child(trailing);
        }
    }
    row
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
            start: &icons::WINDOWS,
            search: &icons::SEARCH,
            wifi: &icons_ios::WIFI_ICON,
            volume_up: &icons_ios::VOLUME_UP_ICON,
            volume_down: &icons_ios::VOLUME_DOWN_ICON,
            mute: &icons_ios::MUTE_ICON,
            battery: &icons_ios::BATTERY_ICON,
            battery_charging: &icons_ios::BATTERY_CHARGING_ICON,
            bell: &icons_ios::BELL_ICON,
        },
        Theme::Macos => BarGlyphs {
            start: &icons::WINDOWS,
            search: &icons::SEARCH,
            wifi: &icons_ios::WIFI_ICON,
            volume_up: &icons_ios::VOLUME_UP_ICON,
            volume_down: &icons_ios::VOLUME_DOWN_ICON,
            mute: &icons_ios::MUTE_ICON,
            battery: &icons_ios::BATTERY_ICON,
            battery_charging: &icons_ios::BATTERY_CHARGING_ICON,
            bell: &icons_ios::BELL_ICON,
        },
        Theme::Material => BarGlyphs {
            start: &icons::WINDOWS,
            search: &icons::SEARCH,
            wifi: &icons_material::WIFI,
            volume_up: &icons_material::VOLUME_UP,
            volume_down: &icons_material::VOLUME_DOWN,
            mute: &icons_material::MUTE,
            battery: &icons_material::BATTERY,
            battery_charging: &icons_material::BATTERY_CHARGING,
            bell: &icons_material::BELL,
        },
        Theme::Haze => BarGlyphs {
            start: &icons::WINDOWS,
            search: &icons::SEARCH,
            wifi: &icons_haze::WIFI,
            volume_up: &icons_haze::VOLUME_UP,
            volume_down: &icons_haze::VOLUME_DOWN,
            mute: &icons_haze::MUTE,
            battery: &icons_haze::BATTERY,
            battery_charging: &icons_haze::BATTERY_CHARGING,
            bell: &icons_haze::BELL,
        },
        Theme::Nthing => BarGlyphs {
            start: &icons::WINDOWS,
            search: &icons_nothing::SEARCH,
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

/// One program icon, or a neutral glyph when the slot has no artwork.
///
/// Nthing never falls back to a letter monogram: it tints the real program
/// artwork to one ink, and a missing icon gets a neutral app glyph. Material's
/// selected tile tints the artwork with the on-primary ink so the 24 pt glyph
/// reads as filled inside the primary circle.
pub(super) fn program_icon(
    state: &BarState,
    index: usize,
    entry: &AppEntry,
    bar: &BarTokens,
) -> El {
    let size = bar.icon_size;
    let frame = el().size(size, size).center();
    if let Some(pixels) = state.apps.icon(index) {
        let mut art = el().w_full().h_full().pixels_fit(pixels, SurfaceFit::Fit);
        match state.theme {
            Theme::Nthing => art = art.pixels_tint(bar.text),
            Theme::Material if entry.foreground => art = art.pixels_tint(bar.on_accent),
            _ => {}
        }
        return frame.child(art);
    }
    if state.theme == Theme::Nthing {
        return frame.child(icon(&icons_nothing::FOLDER, size).color(bar.text));
    }
    let ink = if state.theme == Theme::Material && entry.foreground {
        bar.on_accent
    } else {
        bar.accent
    };
    let mut fallback = frame
        .radius(size * tokens::BAR_MONOGRAM_RADIUS_FACTOR)
        .fill(ink.alpha(tokens::CHIP_TINT_ALPHA))
        .center();
    if state.theme == Theme::Material && entry.foreground {
        // The primary circle is already the fill behind a selected tile.
        fallback = fallback.fill(tokens::TRANSPARENT);
    }
    fallback.child(text(initial(entry)).font(bar.label_text).color(ink))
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
        .help(app_label(entry))
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .scale(if state.hovered == Some(index) {
            tokens::BAR_MAGNIFY
        } else {
            1.0
        })
        .scale_motion(bar.magnify_motion)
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
    state.flyout.close();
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
        ShellAction::QuickSettings => "bar-quick-settings",
        ShellAction::NotificationCenter => "bar-notifications-centre",
        ShellAction::HiddenIcons => "bar-hidden-icons",
        ShellAction::ShowDesktop => "bar-show-desktop",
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
    el().size(bar.tile_size, bar.button_height)
        .key(shell_key(&action))
        .radius(bar.tile_radius)
        .fill(surface)
        .hit()
        .center()
        .role("button")
        .label_static(label)
        .help(label)
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut BarState| request_shell(s, action.clone()))
        .child(icon(glyph, tokens::BAR_CONTROL_GLYPH).color(bar.text))
}

/// The two Windows controls: the real Start menu and the real Search surface.
///
/// When `search_bar` is on, Search is a field instead of one icon. Pressing the
/// field submits its text; Win+S with no text is the honest fallback.
pub(super) fn controls_row(state: &BarState, bar: &BarTokens, surface: Color) -> El {
    let glyph = glyphs(state.theme);
    let mut row = row().gap(bar.gap).items_center().child(control_target(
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
        .h(tokens::BAR_APP_BUTTON_HEIGHT)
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
        .child(icon(glyph, tokens::BAR_CONTROL_GLYPH).color(bar.text_secondary))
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
            TrayItem {
                glyph: &icons::CHEVRON_DOWN,
                label: String::from("Show hidden icons"),
                action: ShellAction::HiddenIcons,
                key: "bar-hidden-icons",
                color: bar.text_secondary,
                dot: None,
            },
        ))
        .child(tray_target(
            bar,
            surface,
            TrayItem {
                glyph: glyph.wifi,
                label: tray.wifi_label(),
                action: ShellAction::QuickSettings,
                key: "bar-wifi",
                color: wifi_color,
                dot: None,
            },
        ))
        .child(tray_target(
            bar,
            surface,
            TrayItem {
                glyph: volume_glyph,
                label: tray.audio_label(),
                action: ShellAction::QuickSettings,
                key: "bar-volume",
                color: volume_color,
                dot: None,
            },
        ))
        .child(tray_target(
            bar,
            surface,
            TrayItem {
                glyph: battery_glyph,
                label: tray.battery_label(),
                action: ShellAction::QuickSettings,
                key: "bar-battery",
                color: battery_color,
                dot: None,
            },
        ));
    let unread = tray.unread_notifications();
    let dot = (unread > 0).then_some(tokens::ACCENT_RED);
    tray_row = tray_row.child(tray_target(
        bar,
        surface,
        TrayItem {
            glyph: glyph.bell,
            label: tray.notifications_label(),
            action: ShellAction::NotificationCenter,
            key: "bar-notifications",
            color: notification_color,
            dot,
        },
    ));
    tray_row
        .gap(tokens::BAR_TRAY_GAP)
        .child(clock_column(
            state,
            bar,
            state.theme == Theme::Ios,
            ShellAction::NotificationCenter,
        ))
        .child(show_desktop_sliver(bar))
}

/// One tray affordance's glyph, label, action and tone.
pub(super) struct TrayItem {
    pub glyph: &'static Icon,
    pub label: String,
    pub action: ShellAction,
    pub key: &'static str,
    pub color: Color,
    pub dot: Option<Color>,
}

/// One tray indicator that opens the real Windows surface it names.
pub(super) fn tray_target(bar: &BarTokens, surface: Color, item: TrayItem) -> El {
    let mut target = el()
        .size(tokens::BAR_SYSTEM_TARGET, bar.button_height)
        .key(item.key)
        .radius(bar.tile_radius)
        .fill(surface)
        .center()
        .hit()
        .role("button")
        .label(item.label.clone())
        .help(item.label)
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut BarState| request_shell(s, item.action.clone()))
        .child(icon(item.glyph, tokens::BAR_SYSTEM_GLYPH).color(item.color));
    if let Some(dot) = item.dot {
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

/// The trailing sliver that minimizes every window, exactly like the Windows
/// show-desktop button.
pub(super) fn show_desktop_sliver(bar: &BarTokens) -> El {
    el().w(tokens::BAR_SHOW_DESKTOP_WIDTH)
        .h_full()
        .key("bar-show-desktop")
        .hit()
        .role("button")
        .label_static("Show desktop")
        .focusable(true)
        .hover(bar.hover)
        .press_scale(tokens::PRESS_SCALE)
        .on_press(|s: &mut BarState| request_shell(s, ShellAction::ShowDesktop))
}

/// Ask the native shell worker for one action, or name why it is unavailable.
pub(super) fn request_shell(state: &mut BarState, action: ShellAction) {
    state.menu = None;
    state.flyout.close();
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

/// The visible honest notice above the bar.
///
/// A mode or restore failure must be readable, not hidden in a tooltip. The
/// banner names the reason and sits above the body without becoming a target.
fn notice_banner(bar: &BarTokens, notice: &str) -> El {
    row()
        .key("bar-notice")
        .mb(tokens::BAR_OVERFLOW_GAP)
        .radius(tokens::BAR_OVERFLOW_RADIUS)
        .fill(menu_fill(bar))
        .border(tokens::BAR_GLASS_RIM_WIDTH, bar.rim)
        .padding(tokens::BAR_NESTED_PADDING)
        .role("alert")
        .label(notice.to_owned())
        .child(
            text(notice.to_owned())
                .font(bar.label_text)
                .color(bar.text_secondary),
        )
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

/// The clock plus date column used by every tray; a press opens the real
/// Windows notification centre (Win+N).
pub(super) fn clock_column(
    state: &BarState,
    bar: &BarTokens,
    ampm: bool,
    action: ShellAction,
) -> El {
    let time = if ampm {
        state.clock_ampm.clone()
    } else {
        state.clock_label.clone()
    };
    col()
        .key("bar-clock-target")
        .items_start()
        .justify_center()
        .gap(tokens::BAR_LABEL_GAP)
        .hit()
        .role("button")
        .label_static("Open notification centre")
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut BarState| request_shell(s, action.clone()))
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

/// The snapshot indices the bar draws, in pinned-first order.
pub(super) fn ordered(state: &BarState) -> Vec<usize> {
    state.apps.ordered()
}

/// The app entry at a snapshot index.
pub(super) fn entry(state: &BarState, index: usize) -> Option<&AppEntry> {
    state.apps.snapshot.apps.get(index)
}

/// How many app slots the current bar width fits beside Start, Search and the
/// measured tray, bounded by [`tokens::BAR_APP_CAPACITY_MAX`].
#[must_use]
pub(super) fn app_capacity(state: &BarState) -> usize {
    let bar = state.tokens().bar();
    capacity(state, &bar).max(1)
}

/// The visible app slots and the overflow slots.
///
/// The bar draws as many buttons as the width fits. When the roster is larger,
/// the last slot becomes the `...` button, so the pill always shrinks to the
/// number of apps instead of scrolling sideways.
#[must_use]
pub(super) fn app_plan(state: &BarState) -> (Vec<usize>, Vec<usize>) {
    let mut order = ordered(state);
    let capacity = app_capacity(state);
    if order.len() <= capacity {
        return (order, Vec::new());
    }
    let visible = capacity.saturating_sub(1);
    let overflow = order.split_off(visible);
    (order, overflow)
}

/// The shared app cluster: Start and Search are appended by the caller, this
/// returns the app buttons plus the `...` overflow button.
///
/// iOS is the exception: its dock icons are paint-only and one strip hit region
/// maps the pointer x to an index, so magnification never chases per-tile hit
/// regions.
pub(super) fn app_strip(state: &BarState, bar: &BarTokens) -> El {
    if state.theme == Theme::Ios {
        return ios_app_strip(state, bar);
    }
    let mut strip = row()
        .gap(bar.gap)
        .items_center()
        .max_w(tokens::BAR_APPS_MAX_WIDTH)
        .min_w(0.0);
    if roster_empty(state) {
        return strip.child(
            text(roster_note(state))
                .font(bar.label_text)
                .color(bar.text_secondary)
                .truncate(),
        );
    }
    let (visible, overflow) = app_plan(state);
    for index in visible {
        if let Some(entry) = entry(state, index) {
            let target = app_target(state, index, entry, bar);
            strip = strip.child(app_button(state, index, entry, bar, target));
        }
    }
    if !overflow.is_empty() {
        strip = strip.child(overflow_button(state, bar));
    }
    strip
}

/// The iOS dock run: one hit strip, distance-based cosine magnification.
fn ios_app_strip(state: &BarState, bar: &BarTokens) -> El {
    let mut strip = row()
        .gap(bar.gap)
        .items_center()
        .max_w(tokens::BAR_APPS_MAX_WIDTH)
        .min_w(0.0);
    if roster_empty(state) {
        return strip.key("bar-ios-apps").hit().child(
            text(roster_note(state))
                .font(bar.label_text)
                .color(bar.text_secondary)
                .truncate(),
        );
    }
    let (visible, overflow) = app_plan(state);
    let slot = bar.tile_size + bar.gap;
    let apps_width = if visible.is_empty() {
        0.0
    } else {
        visible.len() as f32 * bar.tile_size + (visible.len() - 1) as f32 * bar.gap
    };
    for (position, index) in visible.iter().enumerate() {
        let Some(entry) = entry(state, *index) else {
            continue;
        };
        let center = position as f32 * slot + bar.tile_size / 2.0;
        let scale = state.pointer_x.map_or(1.0, |x| {
            geometry::magnify(x - center, bar.tile_size, tokens::BAR_IOS_MAGNIFY)
        });
        let tile = app_target(state, *index, entry, bar)
            .key(format!("bar-app-{index}"))
            .role("button")
            .label(app_label(entry))
            .help(app_label(entry))
            .scale(scale)
            .scale_motion(bar.magnify_motion);
        strip = strip.child(tile);
    }
    if !overflow.is_empty() {
        strip = strip.child(overflow_button(state, bar));
    }
    let press_visible = visible;
    strip
        .key("bar-ios-apps")
        .hit()
        .on_pointer_move_local(move |s: &mut BarState, pointer, tx| {
            s.pointer_x = Some(pointer.x);
            tx.animated();
        })
        .on_hover_change(|s: &mut BarState, inside, tx| {
            if !inside {
                s.pointer_x = None;
                tx.animated();
            }
        })
        .on_press(move |s: &mut BarState| {
            let Some(x) = s.pointer_x else {
                return;
            };
            if x < 0.0 || x > apps_width || press_visible.is_empty() {
                return;
            }
            let position = (x / slot).floor() as usize;
            let Some(&index) = press_visible.get(position) else {
                return;
            };
            let Some(entry) = s.apps.snapshot.apps.get(index) else {
                return;
            };
            let hwnd = entry.windows.first().map_or(0, |window| window.hwnd);
            activate(s, entry.id.clone(), hwnd);
        })
}

/// One themed app target at the theme's measured size.
///
/// iOS paints a paint-only 40 pt dock tile with a mono running dot and no
/// Windows foreground pill. Material paints the selected 44 pt primary circle
/// inside a dark tile. Nthing paints an opaque 52 pt chip with a 4 pt red live
/// dot. Haze paints a raised tile from its deterministic tint.
pub(super) fn app_target(state: &BarState, index: usize, entry: &AppEntry, bar: &BarTokens) -> El {
    let width = bar.tile_size;
    let height = bar.button_height;
    let mut target = el().size(width, height).center().radius(bar.tile_radius);
    match state.theme {
        Theme::Nthing => target = target.fill(bar.chip),
        Theme::Haze => {
            let tint = bar.tile_tints[index % bar.tile_tints.len()];
            target = target
                .fill(tint.alpha(tokens::BAR_HAZE_TILE_TINT))
                .border(tokens::BAR_GLASS_RIM_WIDTH, bar.rim);
        }
        Theme::Material if entry.foreground => {
            target = target.fill(bar.segment);
            let circle = tokens::BAR_MATERIAL_SELECTED_CIRCLE.min(width).min(height);
            target = target.child(
                el().size(circle, circle)
                    .radius(circle / 2.0)
                    .fill(tokens::MATERIAL_PRIMARY)
                    .absolute((width - circle) / 2.0, (height - circle) / 2.0),
            );
        }
        _ => {}
    }
    target = target.child(program_icon(state, index, entry, bar));
    match state.theme {
        Theme::Ios => {
            if entry.running || entry.foreground {
                target = target.child(state_dot(
                    tokens::BAR_DOT,
                    bar.text_secondary,
                    width,
                    height,
                ));
            }
        }
        Theme::Macos => {
            if entry.running || entry.foreground {
                target = target.child(state_dot(
                    tokens::BAR_MACOS_DOT_WIDTH,
                    bar.live,
                    width,
                    height,
                ));
            }
        }
        Theme::Nthing => {
            if entry.running || entry.foreground {
                target = target.child(state_dot(tokens::BAR_NOTHING_DOT, bar.live, width, height));
            }
        }
        Theme::Material => {
            if !entry.foreground && entry.running {
                target = target.child(state_pill(
                    tokens::BAR_STATE_RUNNING_WIDTH,
                    tokens::BAR_STATE_RUNNING_HEIGHT,
                    bar.text_secondary,
                    width,
                    height,
                ));
            }
        }
        Theme::Haze => {
            if entry.foreground {
                target = target.child(underline(bar.accent, width, height));
            } else if entry.running {
                target = target.child(state_pill(
                    tokens::BAR_STATE_RUNNING_WIDTH,
                    tokens::BAR_STATE_RUNNING_HEIGHT,
                    bar.text_secondary,
                    width,
                    height,
                ));
            }
        }
    }
    target
}

/// A round running/live dot centred on the app target's bottom edge.
fn state_dot(diameter: f32, fill: Color, target_width: f32, target_height: f32) -> El {
    el().size(diameter, diameter)
        .radius(diameter / 2.0)
        .fill(fill)
        .absolute(
            (target_width - diameter) / 2.0,
            target_height - tokens::BAR_STATE_PILL_BOTTOM - diameter,
        )
}

/// One state pill, absolutely placed on the app target's bottom edge.
fn state_pill(width: f32, height: f32, fill: Color, target_width: f32, target_height: f32) -> El {
    el().w(width)
        .h(height)
        .radius(height / 2.0)
        .fill(fill)
        .absolute(
            (target_width - width) / 2.0,
            target_height - tokens::BAR_STATE_PILL_BOTTOM - height,
        )
}

/// The 14 x 2 Haze live underline.
fn underline(fill: Color, target_width: f32, target_height: f32) -> El {
    el().w(tokens::BAR_UNDERLINE_WIDTH)
        .h(tokens::BAR_UNDERLINE_HEIGHT)
        .radius(tokens::BAR_UNDERLINE_HEIGHT / 2.0)
        .fill(fill)
        .absolute(
            (target_width - tokens::BAR_UNDERLINE_WIDTH) / 2.0,
            target_height - tokens::BAR_UNDERLINE_INSET - tokens::BAR_UNDERLINE_HEIGHT,
        )
}

/// The `...` overflow affordance; a press opens the second-row flyout.
pub(super) fn overflow_button(state: &BarState, bar: &BarTokens) -> El {
    row()
        .size(bar.tile_size, bar.button_height)
        .key("bar-overflow")
        .center()
        .radius(bar.tile_radius)
        .hit()
        .role("button")
        .label_static("More apps")
        .help("More apps")
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press({
            let bar = *bar;
            move |s: &mut BarState| {
                s.menu = None;
                let (next, _) = if matches!(s.flyout, FlyoutState::Overflow { .. }) {
                    step(&s.flyout, FlyoutEvent::Close)
                } else {
                    let frame = frame(s, &bar);
                    let anchor = frame.overflow.unwrap_or(frame.apps);
                    step(
                        &s.flyout,
                        FlyoutEvent::Open(super::FlyoutKind::Overflow, anchor),
                    )
                };
                s.flyout = next;
            }
        })
        .child(text(String::from("...")).font(bar.label_text).color(
            if matches!(state.flyout, FlyoutState::Overflow { .. }) {
                bar.accent
            } else {
                bar.text_secondary
            },
        ))
}

/// The second row of apps that did not fit, drawn above the bar.
pub(super) fn overflow_flyout(state: &BarState, bar: &BarTokens) -> Option<El> {
    let (_, overflow) = app_plan(state);
    if overflow.is_empty() {
        return None;
    }
    let mut rows = col().gap(tokens::BAR_OVERFLOW_ROW_GAP).items_center();
    for chunk in overflow.chunks(app_capacity(state).max(1)) {
        let mut line = row().gap(tokens::BAR_APP_GAP).items_center();
        for &index in chunk {
            let Some(entry) = entry(state, index) else {
                continue;
            };
            let target = app_target(state, index, entry, bar);
            line = line.child(app_button(state, index, entry, bar, target));
        }
        rows = rows.child(line);
    }
    Some(
        col()
            .key("bar-overflow-panel")
            .radius(tokens::BAR_OVERFLOW_RADIUS)
            .fill(menu_fill(bar))
            .border(tokens::BAR_GLASS_RIM_WIDTH, bar.rim)
            .box_shadow(bar.shadow)
            .padding(tokens::BAR_OVERFLOW_PADDING)
            .mb(tokens::BAR_OVERFLOW_GAP)
            .hit()
            .child(rows),
    )
}
