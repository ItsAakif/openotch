//! The shared bar view and the four theme bodies.
//!
//! The view is pure: it reads `BarState` and returns an element tree. Only the
//! app targets, the system targets and the bar body are hit regions; the rest
//! of the display stays click-through because the overlay uses
//! `OverlayInput::Regions`. The bar never requests keys and never takes focus.

use std::time::Duration;

use openotch_platform::taskbar::{AppEntry, AppId};
use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{Color, Cx, El, Icon, PointerPress, SurfaceFit, col, el, icon, row, text};
use openotch_ui::theme::{BarDateStyle, BarTokens, ClockAlign, Theme};
use openotch_ui::{components, icons, icons_ios, icons_material, icons_nothing, tokens};

use super::flyout::{FlyoutEvent, FlyoutState, step};
use super::geometry::{
    self, BarFrame, BarMetrics, ClusterLayout, ControlWidths, LayoutInput, MonitorFrame, Rect,
    Size, StateMetrics,
};
pub(super) use super::panels::context_menu;
pub(super) use super::panels::notice_banner;
use super::state::{Event, State, step as visibility_step};
use super::{BarState, DockSize, SearchAffordance, ShellAction, preview};
use openotch_platform::search::SearchEngine;

mod dock;
mod material;
pub(super) mod nothing;
mod tray_overflow;

#[cfg(test)]
pub(crate) use dock::dock_target_rect;
pub(super) use tray_overflow::tray_chevron_anchor;

/// Build the bar view for the full overlay canvas.
pub fn view(state: &BarState, cx: &mut Cx<BarState>) -> El {
    cx.reduced_motion(state.reduce_motion);
    if state.visibility == State::Off {
        return col().w_full().h_full();
    }
    // Material and Nothing keyboard focus rings: the panel value's width in
    // the primary role (Material 3 pt, Nothing 1.5 pt), drawn just outside each
    // target (radius + width) and only while the keyboard holds focus. Rune's
    // default ring is already keyboard-only, so a pointer press focuses without
    // ringing, and the slot hit boxes stay untouched. iOS keeps Rune's own
    // default ring; Haze uses its 2 pt accent ring from the sheet tokens.
    let panel = state.tokens().panel();
    if let Some(color) = panel.focus_ring_color {
        cx.focus_ring(panel.focus_ring, 0.0, color);
    }
    let bar = if state.theme == Theme::Nthing {
        super::dock_scale::nothing_bar_tokens(state)
    } else {
        state.tokens().bar()
    };
    // The iOS dock asks for Rune's per-element system material only when the
    // platform can draw glass behind a transparent overlay. Windows 11 reports
    // that through the Acrylic capability; Wayland reports it through Blur.
    // Every other path (Windows 10, effects off, headless) draws the authored
    // tint, rim, inner gradient and shadow fallback. No whole-window acrylic is
    // requested here.
    let native_material = crate::glass::glass_native(cx);
    let _glass_scope = crate::glass::scope_glass_native(native_material);
    // The iOS dock, the Material bar and Haze draw the three floating islands.
    // Haze always uses the islands, even when the stored islands flag is off;
    // the iOS and Material legacy bodies still honor that flag and keep their
    // baselines byte-identical.
    if (state.islands && state.theme.uses_islands()) || state.theme == Theme::Haze {
        return super::islands::view(state, &bar, native_material);
    }
    let body = match state.theme {
        Theme::Ios => dock::body(state, &bar, native_material),
        Theme::Material => material::body(state, &bar),
        Theme::Nthing => nothing::body(state, &bar),
        // Haze returned through the islands above; this arm only keeps the
        // match exhaustive without a panic in production.
        Theme::Haze => nothing::body(state, &bar),
    };
    // Auto-hide slides the whole body below the bottom edge and leaves a thin
    // bottom-edge trigger. The body and the trigger share the same step path, so
    // the pointer can never land in a state with neither surface.
    let slid = state.auto_hide && state.visibility == State::Peek;
    let body_height = if state.theme == Theme::Ios {
        tokens::BAR_MAX_HEIGHT
    } else {
        bar.height
    };
    let slide = slide_offset(
        state.auto_hide,
        state.visibility,
        body_height,
        state.edge_inset,
    );
    let leave_delay = auto_hide_leave_delay(state.theme);
    let mut body = body
        .offset(0.0, slide)
        .offset_motion(motion::SMOOTH)
        .hover_delays(Duration::ZERO, leave_delay)
        .on_hover_change(move |s: &mut BarState, inside, tx| {
            if preview::bar_hover_change(s, inside, preview::now_ms(tx.clock())) && !s.reduce_motion
            {
                tx.animated();
            }
        });
    // Nothing paints two absolute capsules (its app capsule owns the
    // `bar-body` key and each capsule its own press and context target), so
    // the full-width layout band carries no key, hit or press handlers.
    if state.theme != Theme::Nthing {
        body = body
            .key("bar-body")
            .on_press(|s: &mut BarState| {
                s.menu = None;
                let (next, _) = step(&s.flyout, FlyoutEvent::PressBar);
                s.flyout = next;
                s.tray_overflow.clear_transient();
                s.close_power_menu();
                s.close_account_menu();
            })
            .on_secondary_press(|s: &mut BarState, press: PointerPress, _tx| {
                s.menu = Some(super::MenuState {
                    x: press.x,
                    y: press.y,
                    app: None,
                });
                s.hovered = None;
                s.flyout.close();
                s.tray_overflow.clear_transient();
                s.close_account_menu();
                s.arm_focus();
            });
    }
    // The dock owns one app strip hit region; its paint-only icons never take a
    // native input region of their own. Other themes keep the whole body target
    // because their targets are individually hit.
    if state.theme != Theme::Ios && state.theme != Theme::Nthing {
        // The legacy band is hit as one target, including the transparent gaps
        // between its opaque pills; the 1/255 fill keeps those pixels
        // hit-testable under the CPU layered overlay.
        body = body.fill(tokens::HIT_TARGET_FILL).hit();
    }
    if let Some(notice) = &state.notice {
        body = body.help(notice.clone());
    }
    let mut root = col()
        .w_full()
        .h_full()
        .items_center()
        .justify_end()
        .pb(state.edge_inset);
    if state.fixture_glass_blur > 0.0 {
        root = root.child(super::scenes::backdrop::fixture_wallpaper());
    }
    root = root.on_key_preview(super::input::key_preview);
    if state.theme != Theme::Nthing
        && matches!(state.flyout, FlyoutState::Overflow { .. })
        && !slid
        && let Some(flyout) = overflow_flyout(state, &bar)
    {
        root = root.child(flyout);
    }
    if let Some(notice) = &state.notice {
        root = root.child(notice_banner(&bar, notice));
    }
    root = root.child(body);
    if state.theme != Theme::Nthing
        && !slid
        && let Some(flyout) = tray_overflow::legacy_tray_overflow_panel(state, &bar)
    {
        root = root.child(flyout);
    }
    if slid {
        root = root.child(
            row()
                .w_full()
                .h(tokens::BAR_PADDING)
                .key("bar-edge")
                .fill(tokens::HIT_TARGET_FILL)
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
    if let Some(menu_state) = state.menu.as_ref()
        && let Some(menu) = context_menu(state, &bar, &panel, menu_state.x, menu_state.y)
    {
        root = root.child(menu);
    }
    // Legacy bodies paint the app menu here; Nothing layers own theirs.
    if state.theme != Theme::Nthing
        && let Some(menu_state) = state.menu.as_ref()
    {
        let body_top = (state.bar_height - state.edge_inset - bar.height).max(0.0);
        if let Some(menu) = super::panels::jump_menu(state, &bar, &panel, menu_state.x, body_top) {
            root = root.child(menu);
        }
    }
    if state.theme != Theme::Nthing
        && preview::proxy_preview_allowed(state)
        && let Some(target) = legacy_preview_rect(state, &bar)
        && let Some(preview) =
            super::panels::preview(state, &bar, &panel, target.x + target.width * 0.5, target.y)
    {
        root = root.child(preview);
    }
    if state.theme == Theme::Nthing {
        for layer in nothing::layers(state, &bar) {
            root = root.child(layer);
        }
    }
    root
}

/// The display-local anchor rectangle for an Openotch Start panel opened
/// outside a theme target (for example the Win-key router).
pub(super) fn start_anchor(state: &BarState, bar: &BarTokens) -> Rect {
    if (state.islands && state.theme.uses_islands()) || state.theme == Theme::Haze {
        return super::islands::frame(state).left;
    }
    if state.theme == Theme::Nthing {
        let layout = nothing::anchors(state, bar);
        return Rect::new(
            layout.start.x,
            layout.capsule.y,
            layout.start.width,
            layout.start.height,
        );
    }
    let body_top = (state.bar_height - state.edge_inset - bar.height).max(0.0);
    Rect::new(0.0, body_top, bar.tile_size, bar.height)
}

/// The display-local hovered target that anchors a legacy bar preview.
///
/// Material uses its visible app slot; the iOS dock uses the hovered tile's
/// painted strip rectangle. Haze and Nothing anchor through their own layers.
pub(crate) fn legacy_preview_rect(state: &BarState, bar: &BarTokens) -> Option<Rect> {
    match state.theme {
        Theme::Ios => dock::preview_target_rect(state, bar),
        Theme::Material => {
            let index = hovered_app_index(state)?;
            let slot = app_slot_rect(state, bar, index)?;
            // `app_slot_rect` is bar-local; lift it onto the bottom-anchored
            // body in display coordinates.
            let body_top = (state.bar_height - state.edge_inset - bar.height).max(0.0);
            Some(Rect::new(
                slot.x,
                body_top + slot.y,
                slot.width,
                slot.height,
            ))
        }
        Theme::Haze | Theme::Nthing => None,
    }
}

/// The measured dock metrics, exposed to the deterministic hover scenes.
#[must_use]
pub(super) fn dock_metrics(state: &BarState) -> geometry::DockMetrics {
    dock::metrics(state)
}

/// The measured metrics the pure layout consumes for this theme and state.
#[must_use]
pub(super) fn metrics(state: &BarState, bar: &BarTokens) -> BarMetrics {
    let search_width = match state.search_affordance {
        SearchAffordance::Field => tokens::BAR_MENU_WIDTH,
        SearchAffordance::Icon => bar.tile_size,
        SearchAffordance::Hide => 0.0,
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
        tray_width: tray_width(bar),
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
pub(super) fn tray_width(bar: &BarTokens) -> f32 {
    let targets = 5.0 * bar.tray_target;
    let gaps = 4.0 * bar.tray_gap + 2.0 * bar.tray_section_gap;
    let clock = bar.clock_width;
    let sliver = bar.show_desktop_width;
    targets + gaps + clock + sliver + bar.tray_padding * 2.0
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

/// The app slots the free band physically fits at this display width.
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

/// The visible height the bar claims above the physical bottom edge.
///
/// A static bar reserves exactly this strip, so a maximized window stops above
/// the painted glass instead of sliding behind it. The iOS dock measures its
/// resting floor (artwork plus the fixed bottom pad); Haze always routes to
/// its island reservation; the other legacy themes use their body height plus
/// the margin they leave below it.
#[must_use]
pub fn resting_height(theme: Theme, dock_size: DockSize) -> f32 {
    match theme {
        Theme::Ios => {
            let tile = dock_size.tile();
            tile * tokens::BAR_DOCK_ARTWORK_FACTOR + tokens::BAR_DOCK_ARTWORK_PAD * 2.0
        }
        Theme::Nthing => {
            (tokens::BAR_NOTHING_HEIGHT + super::dock_scale::height_delta(dock_size)).max(32.0)
                + tokens::BAR_THEME_BOTTOM_MARGIN
        }
        Theme::Material => tokens::BAR_MATERIAL_HEIGHT + tokens::BAR_BOTTOM_MARGIN,
        Theme::Haze => islands_resting_height_for(Theme::Haze, dock_size),
    }
}

/// The visible height the three islands claim above the physical bottom edge.
///
/// The tallest island plus its bottom margin; a static dock reserves exactly
/// this strip and an auto-hidden one reserves nothing. iOS reserves 56 pt, the
/// Material plates 60 (52 + 8) and the Haze plates 56 (48 + 8).
#[must_use]
pub fn islands_resting_height(theme: Theme) -> f32 {
    islands_resting_height_for(theme, DockSize::Medium)
}

/// The visible height the three islands claim at one dock size.
///
/// Small subtracts 4 DIP and Large adds 6 DIP about the approved Medium
/// height; Medium matches [`islands_resting_height`] exactly.
#[must_use]
pub fn islands_resting_height_for(theme: Theme, dock_size: DockSize) -> f32 {
    super::dock_scale::islands_rest_height(theme, dock_size)
}

/// How long the pointer must stay away from the bar body before auto-hide
/// slides it to `Peek`. The iOS dock keeps its longer measured grace; every
/// other theme uses the shared leave delay.
pub(super) fn auto_hide_leave_delay(theme: Theme) -> Duration {
    if theme == Theme::Ios {
        Duration::from_millis(tokens::BAR_IOS_AUTO_HIDE_MS)
    } else {
        Duration::from_millis(tokens::BAR_AUTO_HIDE_MS)
    }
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
    pub chevron: &'static Icon,
    pub wifi: &'static Icon,
    pub volume_up: &'static Icon,
    pub volume_down: &'static Icon,
    pub mute: &'static Icon,
    pub bell: &'static Icon,
}

/// The Start, Search, Task View and tray glyphs for one theme.
pub(super) fn glyphs(theme: Theme) -> BarGlyphs {
    match theme {
        Theme::Ios => BarGlyphs {
            start: &icons::WINDOWS,
            search: &icons::SEARCH,
            chevron: &icons::CHEVRON_DOWN,
            wifi: &icons_ios::WIFI_ICON,
            volume_up: &icons_ios::VOLUME_UP_ICON,
            volume_down: &icons_ios::VOLUME_DOWN_ICON,
            mute: &icons_ios::MUTE_ICON,
            bell: &icons_ios::BELL_ICON,
        },
        // Haze draws the islands instead of a legacy body; grouping it with
        // Material keeps the helper total if a non-island caller ever asks.
        Theme::Material | Theme::Haze => BarGlyphs {
            start: &icons::WINDOWS,
            search: &icons::SEARCH,
            chevron: &icons::CHEVRON_DOWN,
            wifi: &icons_material::WIFI,
            volume_up: &icons_material::VOLUME_UP,
            volume_down: &icons_material::VOLUME_DOWN,
            mute: &icons_material::MUTE,
            bell: &icons_material::BELL,
        },
        Theme::Nthing => BarGlyphs {
            start: &icons::WINDOWS,
            search: &icons_nothing::SEARCH,
            chevron: &icons_nothing::CHEVRON_DOWN,
            wifi: &icons_nothing::WIFI,
            volume_up: &icons_nothing::VOLUME_UP,
            volume_down: &icons_nothing::VOLUME_DOWN,
            mute: &icons_nothing::MUTE,
            bell: &icons_nothing::BELL,
        },
    }
}

/// The visible label and engine-aware accessible label of the bar search entry.
pub(super) fn search_entry_labels(state: &BarState) -> (String, String) {
    let typed = state.search_text.clone();
    let label = if typed.is_empty() {
        String::from("Search")
    } else {
        typed
    };
    let accessible = match state.search_engine {
        SearchEngine::HyperSearch => format!("Search HyperSearch: {label}"),
        SearchEngine::Windows => format!("Search Windows: {label}"),
    };
    (label, accessible)
}

/// The tray-overflow chevron: points up while the overflow tray is closed and
/// down while it is open.
///
/// The icon set ships a single downward chevron; the closed state rotates it
/// by half a turn, matching the Quick Settings detail chevrons.
pub(super) fn tray_chevron_icon(glyph: &'static Icon, size: f32, color: Color, open: bool) -> El {
    let chevron = icon(glyph, size).key("tray-overflow-chevron").color(color);
    if open {
        chevron
    } else {
        chevron.rotate(std::f32::consts::PI)
    }
}

/// Route a press anywhere on a search field's editable input to the engine.
///
/// The nested text input consumes pointer presses for caret placement, so its
/// own press handler never reaches the field row that launches search. This
/// passive observer runs before the input's editing action: pressing the
/// magnifier or padding still triggers the row press, and pressing the input
/// body launches the configured engine with the typed seed instead of only
/// focusing the field.
pub(super) fn search_field_press_launch(field: El) -> El {
    field.on_any_press(|s: &mut BarState, button, press, _tx| {
        if button == openotch_ui::rune::PointerButton::Primary
            && press.x >= 0.0
            && press.y >= 0.0
            && press.x <= press.w
            && press.y <= press.h
        {
            let seed = s.search_text.clone();
            s.open_search_entry(Some(seed));
        }
    })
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

/// One program icon at the theme's own measured size.
pub(super) fn program_icon(state: &BarState, entry: &AppEntry, bar: &BarTokens) -> El {
    program_icon_sized(state, entry, bar, bar.icon_size)
}

/// One program icon at an explicit edge, resolved by the entry's app id.
///
/// The unified icon book's artwork is fitted into the requested slot with its
/// original colours: a real app icon is never tinted or monochromed, because
/// that reads as a placeholder. Nothing routes to the untainted helper so its
/// missing-icon fallback is the 20 pt folder glyph; every other theme keeps its
/// measured fallback and ink.
pub(super) fn program_icon_sized(
    state: &BarState,
    entry: &AppEntry,
    bar: &BarTokens,
    size: f32,
) -> El {
    program_icon_by_id(state, &entry.id, entry.foreground, bar, size)
}

/// One program icon for an app id, including catalog-only Start rows.
pub(super) fn program_icon_by_id(
    state: &BarState,
    id: &AppId,
    foreground: bool,
    bar: &BarTokens,
    size: f32,
) -> El {
    if state.theme == Theme::Nthing {
        return program_icon_untainted(state, id, bar, size);
    }
    let frame = el().size(size, size).center();
    if let Some(pixels) = state.app_icon(id) {
        return frame.child(el().w_full().h_full().pixels_fit(pixels, SurfaceFit::Fit));
    }
    let (glyph, ink) = match state.theme {
        Theme::Material if foreground => (&icons_material::FOLDER, bar.on_accent),
        Theme::Ios => (&icons_ios::GRID_ICON, bar.text_secondary),
        // Nothing returned above; the arm keeps the match exhaustive without a
        // panic in production.
        _ => (&icons_material::FOLDER, bar.text_secondary),
    };
    frame.child(icon(glyph, size).color(ink))
}

/// One app's own artwork with no theme tint, for the islands and the Nothing bar.
///
/// The extracted artwork keeps its colours; the indicator or dark plate already
/// gives it contrast. Nothing's missing-icon fallback is its 20 DIP folder glyph
/// in secondary ink, never a letter monogram plate.
pub(super) fn program_icon_untainted(
    state: &BarState,
    id: &AppId,
    bar: &BarTokens,
    size: f32,
) -> El {
    let frame = el().size(size, size).center();
    if let Some(pixels) = state.app_icon(id) {
        return frame.child(el().w_full().h_full().pixels_fit(pixels, SurfaceFit::Fit));
    }
    if state.theme == Theme::Nthing {
        return frame.child(
            icon(&icons_nothing::FOLDER, tokens::NOTHING_APP_FALLBACK).color(bar.text_secondary),
        );
    }
    frame.child(icon(&icons_material::FOLDER, size).color(bar.text_secondary))
}

/// Whether a Rune innermost hover key belongs to an app target, wash or icon.
///
/// App targets are keyed by stable identity (`bar-app-{id}`, `bar-app-hover-{id}`,
/// `bar-icon-{id}`), so any key with one of these prefixes names an app.
fn is_app_hover_key(key: &str) -> bool {
    key.starts_with("bar-app-") || key.starts_with("bar-icon-")
}

/// The snapshot index of the app currently under the pointer.
///
/// `state.hovered` is a snapshot index, and a roster refresh (for example the
/// foreground-first re-enumeration after activating an app) can permute those
/// indices while the pointer never moves. `preview_hover_app` carries the
/// live hovered app's stable identity, so it follows the app across that
/// permutation; when it is unset (pinned-only hovers and deterministic test
/// scenes that set `hovered` directly) the recorded snapshot index is used.
pub(super) fn hovered_app_index(state: &BarState) -> Option<usize> {
    if let Some(id) = &state.preview_hover_app
        && let Some(index) = state
            .apps
            .snapshot
            .apps
            .iter()
            .position(|app| &app.id == id)
    {
        return Some(index);
    }
    state.hovered
}

/// Make one app target pressable, focusable and magnifying.
///
/// Every theme magnifies the hovered target by [`tokens::BAR_MAGNIFY`] on the
/// theme's `bar.magnify_motion` curve, like the iOS dock. Nothing swaps the
/// Rune hover overlay for a persistent wash built by [`app_target`], so its
/// hover behaves like the iOS dock's magnified tile. The target is keyed by the
/// app's stable identity, never the snapshot index: a foreground refresh
/// permutes snapshot indices while the display order stays fixed, and index
/// keys would make Rune rematch icons across slots and animate them swapping.
/// `hover_target` is the target's bar-window-local rectangle when it is a live
/// bar target that may open a hover preview; overflow-flyout copies pass `None`.
pub(super) fn app_button(
    state: &BarState,
    index: usize,
    entry: &AppEntry,
    bar: &BarTokens,
    target: El,
    hover_target: Option<Rect>,
) -> El {
    let hwnd = entry.windows.first().map_or(0, |window| window.hwnd);
    let app = entry.id.clone();
    let preview_app = entry.id.clone();
    let menu_app = entry.id.clone();
    let running = entry.running;
    let hovered = hovered_app_index(state) == Some(index);
    let mut button = target
        .key(format!("bar-app-{}", entry.id))
        .hit()
        .role("button")
        .label(app_label(entry))
        .help(app_label(entry))
        .focusable(true)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .scale(if hovered { tokens::BAR_MAGNIFY } else { 1.0 })
        .scale_motion(bar.magnify_motion)
        .on_press(move |s: &mut BarState| {
            let _ = preview::click_app(s);
            activate(s, app.clone(), hwnd);
        })
        .on_secondary_press(move |s: &mut BarState, press, _tx| {
            let _ = s.open_app_menu(menu_app.clone(), press.x, press.y);
        })
        .on_hover_change(move |s: &mut BarState, inside, tx| {
            let now = preview::now_ms(tx.clock());
            if inside {
                // Resolve the app by identity: the snapshot may have
                // permuted since this handler was mounted.
                if let Some(current) = s
                    .apps
                    .snapshot
                    .apps
                    .iter()
                    .position(|candidate| candidate.id == preview_app)
                {
                    s.hovered = Some(current);
                }
                if let Some(rect) = hover_target {
                    let _ = preview::hover_app(s, &preview_app, rect, running, now);
                }
            } else {
                // Rune delivers the new hover target in this transaction:
                // moving directly to another app leaves the clear to that
                // app's enter handler; everywhere else clears the index.
                if !tx.hovered().is_some_and(is_app_hover_key) {
                    s.hovered = None;
                }
                let _ = preview::leave_app(s, &preview_app, now);
            }
        });
    if state.theme != Theme::Nthing {
        button = button
            .hover(bar.hover)
            .hover_motion(bar.hover_motion, bar.hover_motion);
    }
    button
}

/// Send one activation command to the app worker.
pub(super) fn activate(state: &mut BarState, app: openotch_platform::taskbar::AppId, hwnd: i64) {
    state.menu = None;
    state.flyout.close();
    state.close_power_menu();
    state.close_account_menu();
    if hwnd == 0 {
        state.notice = Some(String::from("This app has no window to activate"));
        return;
    }
    // The click changes the foreground app only; the dock's stable order is
    // deliberately untouched until the user drags a tile.
    state.apps.set_foreground(&app);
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
        ShellAction::OpenSettings => "bar-settings",
        ShellAction::WindowsSettings => "bar-windows-settings",
        ShellAction::QuickSettings => "bar-quick-settings",
        ShellAction::NotificationCenter => "bar-notifications-centre",
        ShellAction::ShowDesktop => "bar-show-desktop",
        ShellAction::AccountSettings => "bar-account-settings",
        ShellAction::WifiSettings => "bar-wifi-settings",
        ShellAction::BluetoothSettings => "bar-bluetooth-settings",
        ShellAction::Cast => "bar-cast",
        ShellAction::AccessibilitySettings => "bar-accessibility-settings",
        ShellAction::NightLightSettings => "bar-night-light-settings",
        ShellAction::LocationPrivacySettings => "bar-location-privacy-settings",
        ShellAction::PersonalFolder => "bar-personal-folder",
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

/// The two Windows controls: the real Start menu and the routed Search entry.
///
/// Every affordance routes through [`BarState::open_search_entry`]: Field is
/// the inline field, Icon is one compact tile and Hide omits the search target
/// and its layout gap entirely.
pub(super) fn controls_row(state: &BarState, bar: &BarTokens, surface: Color) -> El {
    let glyph = glyphs(state.theme);
    let mut row = row().gap(bar.gap).items_center().child(control_target(
        bar,
        surface,
        glyph.start,
        "Start",
        ShellAction::Start,
    ));
    match state.search_affordance {
        SearchAffordance::Field => {
            row = row.child(search_field_target(state, bar, surface, glyph.search));
        }
        SearchAffordance::Icon => {
            row = row.child(search_control_target(bar, surface, glyph.search));
        }
        SearchAffordance::Hide => {}
    }
    row
}

/// The Search icon: routes an empty seed through the typed search router.
fn search_control_target(bar: &BarTokens, surface: Color, glyph: &'static Icon) -> El {
    el().size(bar.tile_size, bar.button_height)
        .key("bar-search")
        .radius(bar.tile_radius)
        .fill(surface)
        .hit()
        .center()
        .role("button")
        .label_static("Search")
        .help("Search")
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(|s: &mut BarState| {
            s.open_search_entry(None);
        })
        .child(icon(glyph, tokens::BAR_CONTROL_GLYPH).color(bar.text))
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
    let accessible = match state.search_engine {
        SearchEngine::HyperSearch => format!("Search HyperSearch: {label}"),
        SearchEngine::Windows => format!("Search Windows: {label}"),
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
        .label(accessible)
        .help(label.clone())
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .on_press(|s: &mut BarState| {
            let text = s.search_text.clone();
            s.open_search_entry(Some(text));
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
    let wifi_color = if tray.wifi_is_on() {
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
    let snapshot = &tray.system.snapshot;
    let battery_percent = snapshot.battery_percent;
    let battery_charging = snapshot.charging == Some(true);
    let battery_color = if battery_percent.is_some() {
        bar.battery_live
    } else {
        bar.text_secondary
    };
    let battery_glyph = components::battery_icon(
        battery_percent,
        battery_charging,
        bar.tray_glyph,
        bar.tray_glyph,
        battery_color,
        if battery_charging {
            bar.battery_live
        } else {
            battery_color
        },
        tokens::TEXT_PRIMARY,
    );
    let notification_color = if tray.notifications.access
        == openotch_platform::notifications::NotificationAccess::Allowed
    {
        bar.text
    } else {
        bar.text_secondary
    };
    let unread = tray.unread_notifications();
    let dot = (unread > 0).then_some(bar.unread_dot);
    let chevron_anchor = tray_overflow::tray_chevron_anchor(state, bar);
    let targets = row()
        .gap(bar.tray_gap)
        .items_center()
        .child(tray_overflow::tray_chevron_target(
            bar,
            surface,
            glyph.chevron,
            chevron_anchor,
            state.flyout.kind() == Some(super::flyout::FlyoutKind::TrayOverflow),
        ))
        .child(tray_target(
            bar,
            surface,
            TrayItem {
                glyph: icon(glyph.wifi, bar.tray_glyph).color(wifi_color),
                label: tray.wifi_label(),
                action: ShellAction::QuickSettings,
                key: "bar-wifi",
                dot: None,
            },
        ))
        .child(tray_target(
            bar,
            surface,
            TrayItem {
                glyph: icon(volume_glyph, bar.tray_glyph).color(volume_color),
                label: tray.audio_label(),
                action: ShellAction::QuickSettings,
                key: "bar-volume",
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
                dot: None,
            },
        ))
        .child(tray_target(
            bar,
            surface,
            TrayItem {
                glyph: icon(glyph.bell, bar.tray_glyph).color(notification_color),
                label: tray.notifications_label(),
                action: ShellAction::NotificationCenter,
                key: "bar-notifications",
                dot,
            },
        ));
    row()
        .gap(bar.tray_section_gap)
        .items_center()
        .child(targets)
        .child(clock_column(
            state,
            bar,
            state.theme == Theme::Ios,
            ShellAction::NotificationCenter,
        ))
        .child(show_desktop_sliver(bar))
}

/// One tray affordance's painted glyph, label, action and badge.
pub(super) struct TrayItem {
    pub glyph: El,
    pub label: String,
    pub action: ShellAction,
    pub key: &'static str,
    pub dot: Option<Color>,
}

/// One tray indicator that opens the real Windows surface it names.
pub(super) fn tray_target(bar: &BarTokens, surface: Color, item: TrayItem) -> El {
    let TrayItem {
        glyph,
        label,
        action,
        key,
        dot,
    } = item;
    let mut target = el()
        .size(bar.tray_target, bar.tray_height)
        .key(key)
        .radius(bar.tile_radius)
        .fill(surface)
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
        .on_press(move |s: &mut BarState| request_shell(s, action.clone()))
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

/// The trailing sliver that minimizes every window, exactly like the Windows
/// show-desktop button.
pub(super) fn show_desktop_sliver(bar: &BarTokens) -> El {
    el().w(bar.show_desktop_width)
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
    if state.quick_page == super::QuickPage::Wifi || state.wifi_watching || state.wifi_password.open
    {
        super::control_centre::stop_wifi_watch(state);
    }
    if state.quick_page == super::QuickPage::Bluetooth || state.bluetooth_watching {
        super::control_centre::stop_bluetooth_watch(state);
    }
    state.wifi_connecting = None;
    state.quick_page = super::QuickPage::Root;
    state.wifi_focus = None;
    state.bluetooth_focus = None;
    state.close_power_menu();
    state.close_account_menu();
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

/// The menu surface: the body where it is opaque, the chip where it is not.
pub(super) fn menu_fill(bar: &BarTokens) -> Color {
    if bar.body.a >= 0.5 {
        bar.body
    } else {
        bar.chip
    }
}

/// The status clock's compact date: `Sunday, December 6` becomes `Sun, Dec 6`.
///
/// The tray clock reserves [`BarTokens::clock_width`], so the status line
/// shortens the weekday and month names rather than truncating the date with an
/// ellipsis. The calendar panel still shows the full label.
pub(super) fn compact_date(label: &str) -> String {
    let Some((weekday, rest)) = label.split_once(',') else {
        return label.to_owned();
    };
    let mut parts = rest.split_whitespace();
    let (Some(month), Some(day)) = (parts.next(), parts.next()) else {
        return label.to_owned();
    };
    let short = |word: &str| word.chars().take(3).collect::<String>();
    format!("{}, {} {}", short(weekday.trim()), short(month), day)
}

/// Align a clock column's time and date lines per [`BarTokens::clock_align`].
pub(super) fn apply_clock_align(column: El, bar: &BarTokens) -> El {
    match bar.clock_align {
        ClockAlign::Start => column.items_start(),
        ClockAlign::Center => column.items_center(),
    }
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
    // The pure tray measure reserves [`bar.clock_width`], so the painted column
    // claims the same width and never pushes the show-desktop sliver out of its
    // own pill. Material shortens the date to its block and Nothing uppercases
    // the short mono date so both fit their reservation.
    let date = match bar.date_style {
        BarDateStyle::Full => state.date_label.clone(),
        BarDateStyle::Compact => compact_date(&state.date_label),
        BarDateStyle::CompactUpper => nothing::nothing_date(&state.date_label),
    };
    let column = col()
        .key("bar-clock-target")
        .min_w(bar.clock_width)
        .h(bar.tray_height)
        .justify_center()
        .gap(bar.clock_line_gap)
        .hit()
        .role("button")
        .label_static("Open notification centre")
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion);
    let column = apply_clock_align(column, bar);
    column
        .on_press(move |s: &mut BarState| request_shell(s, action.clone()))
        .child(
            text(time)
                .key("bar-clock")
                .font(bar.clock_text)
                .color(bar.text),
        )
        .child(
            text(date)
                .key("bar-date")
                .font(bar.date_text)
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
/// measured tray. Capacity follows only the free width, with no fixed cap.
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
    if state.theme == Theme::Nthing {
        return nothing::app_plan(state);
    }
    if state.theme == Theme::Ios && !state.islands {
        return dock::app_plan(state);
    }
    let mut order = ordered(state);
    let capacity = app_capacity(state);
    if order.len() <= capacity {
        return (order, Vec::new());
    }
    let visible = capacity.saturating_sub(1);
    let overflow = order.split_off(visible);
    (order, overflow)
}

/// The display-local rectangle of one visible legacy app target.
///
/// Visible slots lay out left to right inside `BarFrame::apps` at the tile and
/// gap pitch; the hover preview anchors above this rectangle.
#[must_use]
pub(crate) fn app_slot_rect(state: &BarState, bar: &BarTokens, index: usize) -> Option<Rect> {
    let (visible, _) = app_plan(state);
    let slot = visible.iter().position(|&candidate| candidate == index)?;
    let frame = frame(state, bar);
    Some(Rect::new(
        frame.apps.x + slot as f32 * (bar.tile_size + bar.gap),
        frame.apps.y,
        bar.tile_size,
        frame.apps.height,
    ))
}

/// The shared app cluster: Start and Search are appended by the caller, this
/// returns the app buttons plus the `...` overflow button.
pub(super) fn app_strip(state: &BarState, bar: &BarTokens) -> El {
    let mut strip = row().gap(bar.gap).items_center().min_w(0.0);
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
            let rect = app_slot_rect(state, bar, index);
            strip = strip.child(app_button(state, index, entry, bar, target, rect));
        }
    }
    if !overflow.is_empty() {
        strip = strip.child(overflow_button(state, bar));
    }
    strip
}

/// One themed app target at the theme's measured size.
///
/// iOS paints a paint-only 40 pt dock tile with a mono running dot and no
/// Windows foreground pill. Material paints the selected 44 pt primary circle
/// inside a dark tile. Nothing paints a 36 pt r18 plate with untinted artwork,
/// a white-5% hover, white-9% press and a red state mark (4 pt dot while
/// running, 12 x 4 capsule while foreground). Haze draws its own island
/// slots instead of this legacy target.
pub(super) fn app_target(state: &BarState, index: usize, entry: &AppEntry, bar: &BarTokens) -> El {
    let width = bar.tile_size;
    let height = bar.button_height;
    let mut target = el().size(width, height).center().radius(bar.tile_radius);
    match state.theme {
        Theme::Nthing => {
            target = target.fill(bar.chip).press(bar.press);
            // Nothing's hover wash is a persistent opacity layer tweened on
            // the bar's hover motion (the iOS dock's critically damped snap):
            // no mount pop and no exit jump when the pointer moves between
            // plates. It is absolute so it covers the plate's exact box
            // without taking flow space from the centred icon: icon centre
            // stays on plate centre. The key is the stable app identity so a
            // snapshot permutation can never hand the wash to another app.
            let hovered = hovered_app_index(state) == Some(index);
            target = target.child(
                el().absolute(0.0, 0.0)
                    .size(width, height)
                    .radius(bar.tile_radius)
                    .fill(bar.hover)
                    .opacity(if hovered { 1.0 } else { 0.0 })
                    .opacity_motion(bar.hover_motion)
                    .key(format!("bar-app-hover-{}", entry.id)),
            );
        }
        Theme::Material if entry.foreground => {
            target = target.fill(bar.segment);
            let circle = tokens::BAR_MATERIAL_SELECTED_CIRCLE.min(width).min(height);
            target = target.child(
                el().size(circle, circle)
                    .radius(circle / 2.0)
                    .fill(bar.accent)
                    .absolute((width - circle) / 2.0, (height - circle) / 2.0),
            );
        }
        _ => {}
    }
    let icon = if state.theme == Theme::Nthing {
        program_icon(state, entry, bar).key(format!("bar-icon-{}", entry.id))
    } else {
        program_icon(state, entry, bar)
    };
    target = target.child(icon);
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
        Theme::Nthing => {
            if let Some(mark) = nothing::state_mark(bar, entry, width, height) {
                target = target.child(mark);
            }
        }
        Theme::Material if !entry.foreground && entry.running => {
            target = target.child(state_pill(
                tokens::BAR_STATE_RUNNING_WIDTH,
                tokens::BAR_STATE_RUNNING_HEIGHT,
                bar.text_secondary,
                width,
                height,
            ));
        }
        _ => {}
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
                    s.arm_focus();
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
            line = line.child(app_button(state, index, entry, bar, target, None));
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
