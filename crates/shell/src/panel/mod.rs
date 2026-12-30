//! The open panel interior.
//!
//! The panel is a rail, a content area and a footer, drawn directly on the
//! measured body gradient: no single raised card. Each tab owns only its
//! content; the trays, tiles, chips, pills and progress bar are the shared
//! surfaces in `openotch_ui::components`. The view is pure: it reads
//! [`NotchState`] and returns an element tree.
//!
//! Every theme draws the same ten-tab rail in the iOS order: Music, Clock,
//! Links, Notifications, Shelf, Calculator, Controls, System, Apps and Calls,
//! then a divider and the gear. With `extras.capture_tools` on, a gated
//! Capture tab sits right after Shelf for the Quick Launcher & Capture panel.
//! The Shelf holds both dropped files and the clipboard history. Material,
//! Haze and Nothing add a short label under each glyph; iOS stays icon-only. Those tabs never invent
//! data: each shows only the real in-memory or endpoint state and renders a
//! disabled treatment, with no explanatory copy, when its port is missing.

use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{
    Color, El, Icon, Orientation, ScrollSpec, TextStyle, col, el, icon, row, text,
};
use openotch_ui::theme::{IconSet, Theme, ThemeTokens};
use openotch_ui::{components, icons, icons_ios, icons_material, tokens};

use crate::calculator;
use crate::notch::{NotchState, PanelTab, ShelfSection, metrics};

pub mod apps;
pub mod calls;
pub mod capture;
mod clipboard;
mod controls;
mod haze;
mod haze_controls;
mod haze_extra;
pub mod links;
mod material_controls;
mod media;
pub mod memory;
mod nothing;
mod nothing_calc;
mod nothing_controls;
mod nothing_extra;
pub mod notifications;
pub mod shelf;
mod system;
mod timer;

#[cfg(test)]
mod controls_tests;
#[cfg(test)]
mod haze_tests;
#[cfg(test)]
mod media_tests;
#[cfg(test)]
mod memory_tests;
#[cfg(test)]
mod rail_tests;
#[cfg(test)]
mod scroll_tests;

/// Add the shared Material/Haze light model to a raised tile.
///
/// The tile's fill relative to `base` becomes a subtle vertical gradient, with a
/// 1 pt inset crown light along the top and a soft inner shadow at the bottom.
/// `continuous_corners` gives the fill Rune's Apple-style curve instead of a
/// circular arc. Only Material and Haze call this; iOS and Nothing stay on their
/// measured paints.
pub(super) fn lit_tile(tile: El, base: Color) -> El {
    tile.gradient(tokens::lighten(base, tokens::TILE_TOP_LIGHTEN), base)
        .box_shadow(tokens::TILE_CROWN_LIGHT)
        .box_shadow(tokens::TILE_INNER_SHADOW)
        .continuous_corners()
}

/// The transparent slot that keeps a slider value or glyph in its old position.
///
/// The page-coloured chip is gone: the slot keeps the same height and padding so
/// the value and glyph lay out exactly as before, but the ink is drawn directly
/// over the track or the bright fill.
pub(super) fn slider_slot() -> El {
    el().h(tokens::SLIDER_CHIP_HEIGHT)
        .px(tokens::SLIDER_CHIP_PADDING)
        .radius(tokens::SLIDER_CHIP_RADIUS)
        .center()
}

/// A slider value drawn directly over the track/fill with caller-chosen ink.
pub(super) fn slider_value(value: String, key: &'static str, font: TextStyle, ink: Color) -> El {
    slider_slot().child(text(value).key(key).font(font).color(ink))
}

/// A slider glyph drawn directly over the track/fill with caller-chosen ink.
pub(super) fn slider_glyph(glyph: &'static Icon, size: f32, ink: Color) -> El {
    slider_slot().child(icon(glyph, size).color(ink))
}

/// The open Media tab's artwork bleed, drawn behind the rail and content.
///
/// Only the Media tab with uploaded art gets a bleed. The full-panel cover is
/// clipped to the shape's own silhouette - square top corners on the Notch,
/// all-round on the Island - then a dominant-colour wash and a black scrim keep
/// the rail, title and footer legible over bright art. Every other tab and every
/// headless scene without art returns `None`, so existing snapshots are
/// unchanged.
pub(crate) fn backdrop(state: &NotchState) -> Option<El> {
    if state.panel != PanelTab::Media {
        return None;
    }
    // Nothing stays deep black glass: it never bleeds a colour cover behind
    // the panel, so the 64 pt album tile on the media card is the only art.
    if state.theme == Theme::Nthing {
        return None;
    }
    let art = state.art.as_ref()?;
    let palette = state.palette?;
    let radius = metrics(state.shape, state.visibility).radius;
    let pinned = |layer: El| layer.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    let bleed = crate::notch::clip_to_shape(
        el().key("media-backdrop")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)),
        state.shape,
        radius,
    )
    .child(pinned(art.el()))
    .child(pinned(el().fill(openotch_ui::art::accent_tint(
        palette,
        tokens::MEDIA_WASH_ALPHA,
    ))));
    Some(bleed.child(pinned(el().gradient(
        tokens::MEDIA_BLEED_SCRIM_TOP,
        tokens::MEDIA_BLEED_SCRIM_BOTTOM,
    ))))
}

/// Key for the full-size panel hit surface that consumes blank presses.
const PANEL_SURFACE_KEY: &str = "notch-panel-surface";

/// Wrap a theme's panel body in a full-size hit surface.
///
/// The surface has no fill and wraps the existing full-size body, so layout,
/// paint, child hit targets and scrolling stay the same. Its no-op press
/// handler keeps a blank panel click from reaching the notch shape behind it.
fn panel_surface(body: El) -> El {
    col()
        .key(PANEL_SURFACE_KEY)
        .w_full()
        .h_full()
        .hit()
        .on_press(|_: &mut NotchState| {})
        .child(body)
}

/// Build the open panel: a full-width rail above the active tab's content.
pub(crate) fn view(state: &NotchState) -> El {
    let theme = ThemeTokens::for_theme(state.theme);
    // The Capture tab is gated by `extras.capture_tools`; while the gate is off
    // a stale remembered selection falls back to the theme's default tab.
    let panel = if state.panel == PanelTab::Capture && !state.extras.capture_tools {
        PanelTab::default_for(state.theme)
    } else {
        state.panel
    };
    // The gated Memory & storage tools replace the System tab body only while
    // `extras.memory_panel` is on; every theme keeps its own rail and footer.
    if panel == PanelTab::System && state.extras.memory_panel {
        match theme.icon_set {
            IconSet::Haze => return panel_surface(memory::haze_view(state)),
            IconSet::Nothing => return panel_surface(memory::nothing_view(state)),
            IconSet::Ios | IconSet::Material => {}
        }
    }
    // The gated Capture tab keeps its own shell for the Haze and Nothing rails;
    // iOS and Material fall through to the shared rail layout below.
    if panel == PanelTab::Capture {
        match theme.icon_set {
            IconSet::Haze => return panel_surface(capture::haze_view(state)),
            IconSet::Nothing => return panel_surface(capture::nothing_view(state)),
            IconSet::Ios | IconSet::Material => {}
        }
    }
    if theme.icon_set == IconSet::Haze {
        return panel_surface(haze::view(state));
    }
    if theme.icon_set == IconSet::Nothing {
        return panel_surface(nothing::view(state));
    }
    let body = match panel {
        PanelTab::Timer => match theme.icon_set {
            IconSet::Ios => timer::ios_clock_panel(state),
            // Nothing returns from its own view above; this arm keeps the
            // shared Material body exhaustive.
            IconSet::Material | IconSet::Haze | IconSet::Nothing => {
                with_footer(timer::panel(state), timer::footer(state))
            }
        },
        PanelTab::Media => with_footer(media::panel(state), media::footer(state)),
        PanelTab::System if state.extras.memory_panel => with_footer(
            scroll_region(state, "memory-panel", memory::panel(state)),
            memory::footer(state),
        ),
        PanelTab::System => with_footer(system::panel(state), system::footer(state)),
        PanelTab::Controls => with_footer(controls::panel(state), controls::footer(state)),
        // The keypad needs every point of the body, so it carries no footer.
        PanelTab::Calculator => calculator::view_with_theme::<NotchState>(
            &state.calculator,
            state.palette().accent,
            state.theme,
        ),
        PanelTab::Links => with_footer(
            scroll_region(state, "links-panel", links::panel(state)),
            links::footer(),
        ),
        PanelTab::Notifications => {
            scroll_region(state, "notifications-panel", notifications::panel(state))
        }
        PanelTab::Shelf => with_footer(
            scroll_region(state, "shelf-panel", shelf::panel(state)),
            shelf::footer(state),
        ),
        PanelTab::Calls => scroll_region(state, "calls-panel", calls::panel(state)),
        PanelTab::Apps => with_footer(apps::panel(state), apps::footer(state)),
        PanelTab::Capture => with_footer(
            scroll_region(state, "capture-panel", capture::panel(state)),
            capture::footer(state),
        ),
    };
    let material = theme.icon_set == IconSet::Material;
    let (padding, padding_top, gap) = if material {
        (
            theme.panel_padding,
            theme.panel_padding_top,
            theme.panel_gap,
        )
    } else {
        (
            tokens::PANEL_PADDING,
            tokens::PANEL_PADDING_TOP,
            tokens::PANEL_GAP,
        )
    };
    panel_surface(
        col()
            .w_full()
            .h_full()
            .padding(padding)
            .pt(padding_top)
            .gap(gap)
            // Balance the rail: the top gutter and the gap below it are both
            // PANEL_PADDING_TOP, so the 30 pt row is centred in the header band
            // and the body starts on the same line as before.
            .child(tab_rail(state).mb((padding_top - gap).max(0.0)))
            .child(body),
    )
}

/// The glyph for the active skin: the Material outline set or the iOS set.
pub(super) fn themed_glyph(
    state: &NotchState,
    material: &'static Icon,
    ios: &'static Icon,
) -> &'static Icon {
    if state.palette().no_border {
        material
    } else {
        ios
    }
}

/// The glyph size for the active skin.
pub(super) fn themed_size(state: &NotchState, material: f32, ios: f32) -> f32 {
    if state.palette().no_border {
        material
    } else {
        ios
    }
}

/// The honest empty state for the active skin.
///
/// iOS keeps its dashed drop/empty card. Material replaces the outline with a
/// tonal container: no border, no shadow, and the same illustration, title and
/// hint copy.
pub(super) fn empty_state(
    state: &NotchState,
    glyph: &'static Icon,
    tint: Color,
    title: impl Into<String>,
    hint: impl Into<String>,
) -> El {
    let palette = state.palette();
    if !palette.no_border {
        return components::empty_card(glyph, tint, title, hint);
    }
    el().w_full()
        .grow(1.0)
        .radius(palette.card_radius)
        .fill(palette.raised)
        .center()
        .child(
            col()
                .items_center()
                .justify_center()
                .gap(tokens::CARD_GAP)
                .child(
                    el().size(tokens::EMPTY_PLATE_SIZE, tokens::EMPTY_PLATE_SIZE)
                        .radius(tokens::EMPTY_PLATE_SIZE / 2.0)
                        .fill(tint.alpha(tokens::CHIP_TINT_ALPHA))
                        .center()
                        .child(icon(glyph, tokens::EMPTY_PLATE_GLYPH).color(tint)),
                )
                .child(
                    text(title)
                        .font(tokens::PANEL_TITLE_TEXT)
                        .color(palette.outline),
                )
                .child(
                    text(hint)
                        .font(tokens::STATUS_TEXT)
                        .color(palette.outline_secondary),
                ),
        )
}

/// The top icon rail for the active theme.
fn tab_rail(state: &NotchState) -> El {
    match ThemeTokens::for_theme(state.theme).icon_set {
        IconSet::Material => material_rail(state),
        IconSet::Ios => ios_rail(state),
        IconSet::Haze => haze_rail(state),
        IconSet::Nothing => nothing_rail(state),
    }
}

/// Trailing gutter reserved for the Shelf's scroll chevrons, in points.
///
/// The Shelf header runs Clear and the handoff pill to the trailing edge, so
/// when its chevrons show the scroll content reserves the chevron column plus
/// one chip gap. The controls and row pins stop before the buttons instead of
/// being covered by them.
const SHELF_SCROLL_GUTTER: f32 =
    tokens::PANEL_SCROLL_BUTTON_SIZE + tokens::PANEL_SCROLL_BUTTON_INSET + tokens::CHIP_LABEL_GAP;

/// Make a tab body a scroll viewport with the shared chevron affordance.
///
/// The `key` is the body's existing stable key, so tests and accessibility keep
/// the same node while wheel input scrolls it. A 16 pt edge fade signals hidden
/// content and the two 18 pt chevrons page the viewport up or down. This is the
/// one scroll treatment every theme uses for a list that can overflow. The
/// Shelf reserves a trailing gutter for the chevrons so its `Clear`, handoff
/// pill and row pins are never painted under them.
pub(super) fn scroll_region(state: &NotchState, key: &'static str, content: El) -> El {
    let buttons = scroll_buttons(state);
    let content = if buttons && key == "shelf-panel" {
        content.pr(SHELF_SCROLL_GUTTER)
    } else {
        content
    };
    let mut area = el()
        .key(format!("{key}-scroll-area"))
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(
            content
                .scroll(ScrollSpec::default())
                .scroll_edge_fade(tokens::PANEL_SCROLL_FADE),
        );
    if buttons {
        area = area
            .child(scroll_button(state, key, true))
            .child(scroll_button(state, key, false));
    }
    area
}

/// Whether the active tab has enough rows to need the two chevrons.
///
/// The viewport and its edge fade are always present, so wheel input works the
/// moment a list grows. The buttons only appear when the bounded lists actually
/// overflow: more than three notifications, more than two saved links, more
/// than two files on the Shelf's Files section, or more than two matching rows
/// on its Clipboard section (the segment row leaves room for two full rows).
/// The fixed Calls layout fits its band, so it does not draw buttons.
fn scroll_buttons(state: &NotchState) -> bool {
    match state.panel {
        PanelTab::Notifications => state.notifications.entries().len() > 3,
        PanelTab::Links => state.links.links.len() > 2,
        PanelTab::Shelf => match state.shelf_section {
            ShelfSection::Files => state.shelf_files.len() > 2,
            ShelfSection::Clipboard => {
                state.clipboard.filtered(state.clipboard_filter, 3).count() > 2
            }
        },
        _ => false,
    }
}

/// One panel scroll chevron: the down glyph, rotated for the up direction.
fn scroll_button(state: &NotchState, viewport: &'static str, up: bool) -> El {
    let palette = state.palette();
    let glyph = icon(&icons_ios::CHEVRON_DOWN_ICON, tokens::PANEL_SCROLL_GLYPH)
        .color(palette.outline_secondary);
    let glyph = if up {
        glyph.rotate(std::f32::consts::PI)
    } else {
        glyph
    };
    let target = viewport.to_string();
    let positioning = if up {
        (None, Some(tokens::PANEL_SCROLL_BUTTON_TOP_INSET))
    } else {
        (None, None)
    };
    el().key(format!(
        "{viewport}-scroll-{}",
        if up { "up" } else { "down" }
    ))
    .size(
        tokens::PANEL_SCROLL_BUTTON_SIZE,
        tokens::PANEL_SCROLL_BUTTON_SIZE,
    )
    .radius(tokens::PANEL_SCROLL_BUTTON_SIZE / 2.0)
    .fill(palette.hover)
    .opacity(0.9)
    .center()
    .role("button")
    .label_static(if up { "Scroll up" } else { "Scroll down" })
    .focusable(true)
    .on_press_tx(move |_s: &mut NotchState, tx| {
        tx.scroll_page(target.clone(), if up { -1 } else { 1 });
    })
    .press_motion(motion::SNAPPY, motion::SNAPPY)
    .press_scale(tokens::PRESS_SCALE)
    .pin(
        positioning.0,
        positioning.1,
        Some(tokens::PANEL_SCROLL_BUTTON_INSET),
        if up {
            None
        } else {
            Some(tokens::PANEL_SCROLL_BUTTON_INSET)
        },
    )
    .child(glyph)
}

/// A content area that grows above a fixed 18 or 39 pt footer.
fn with_footer(content: El, footer: El) -> El {
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::PANEL_GAP)
        .child(content)
        .child(footer)
}

/// The rail order every theme shares with iOS. Each entry carries the stable
/// key, the accessible name and the tab it selects. System and Apps arrive
/// directly on the rail now that the More drawer is gone.
const RAIL_SLOTS: [(&str, &str, PanelTab); 10] = [
    ("tab-media", "Music", PanelTab::Media),
    ("tab-timer", "Clock", PanelTab::Timer),
    ("tab-links", "Links", PanelTab::Links),
    (
        "tab-notifications",
        "Notifications",
        PanelTab::Notifications,
    ),
    ("tab-shelf", "Shelf", PanelTab::Shelf),
    ("tab-calculator", "Calculator", PanelTab::Calculator),
    ("tab-controls", "Controls", PanelTab::Controls),
    ("tab-system", "System", PanelTab::System),
    ("tab-apps", "Apps", PanelTab::Apps),
    ("tab-calls", "Calls", PanelTab::Calls),
];

/// Short visible labels for the three labelled rails. They sit under a 30 pt
/// slot, so the long tab names would not fit at 8 pt.
const RAIL_SHORT: [&str; 10] = [
    "Music", "Clock", "Links", "Alerts", "Shelf", "Calc", "Sliders", "System", "Apps", "Calls",
];

/// The glyphs each skin draws in the shared slot order.
fn rail_glyphs(icon_set: IconSet) -> [&'static Icon; 10] {
    match icon_set {
        IconSet::Ios => [
            &icons_ios::MUSIC_ICON,
            &icons_ios::CLOCK_ICON,
            &icons_ios::GLOBE_ICON,
            &icons_ios::BELL_ICON,
            &icons_ios::FOLDER_ICON,
            &icons_ios::GRID_ICON,
            &icons_ios::SLIDERS_ICON,
            &icons::ACTIVITY,
            &icons::GRID,
            &icons_ios::PHONE_ICON,
        ],
        IconSet::Material => [
            &icons_material::MUSIC,
            &icons_material::TIMER,
            &icons_material::GLOBE,
            &icons_material::BELL,
            &icons_material::FOLDER,
            &icons_material::CALCULATOR,
            &icons_material::SLIDERS,
            &icons::ACTIVITY,
            &icons::GRID,
            &icons_material::PHONE,
        ],
        IconSet::Haze => [
            &openotch_ui::icons_haze::MUSIC,
            &openotch_ui::icons_haze::TIMER,
            &openotch_ui::icons_haze::GLOBE,
            &openotch_ui::icons_haze::BELL,
            &openotch_ui::icons_haze::FOLDER,
            &openotch_ui::icons_haze::CALCULATOR,
            &openotch_ui::icons_haze::SLIDERS,
            &icons::ACTIVITY,
            &icons::GRID,
            &openotch_ui::icons_haze::PHONE,
        ],
        IconSet::Nothing => [
            &openotch_ui::icons_nothing::MUSIC,
            &openotch_ui::icons_nothing::TIMER,
            &openotch_ui::icons_nothing::GLOBE,
            &openotch_ui::icons_nothing::BELL,
            &openotch_ui::icons_nothing::FOLDER,
            &openotch_ui::icons_nothing::CALCULATOR,
            &openotch_ui::icons_nothing::SLIDERS,
            &icons::ACTIVITY,
            &icons::GRID,
            &openotch_ui::icons_nothing::PHONE,
        ],
    }
}

/// The glyph for the gated Capture tab in each skin's icon set.
fn capture_glyph(icon_set: IconSet) -> &'static Icon {
    match icon_set {
        IconSet::Ios => &icons_ios::CAMERA_ICON,
        IconSet::Material => &icons_material::CAMERA,
        IconSet::Haze => &openotch_ui::icons_haze::CAMERA,
        IconSet::Nothing => &icons::CAMERA,
    }
}

/// The geometry and colour of one rail family.
#[derive(Clone, Copy)]
pub(super) struct RailStyle {
    /// Target width.
    pub width: f32,
    /// Target height, including a label row where one is drawn.
    pub height: f32,
    /// Gap between targets.
    pub gap: f32,
    /// Glyph size.
    pub glyph: f32,
    /// Target corner radius.
    pub radius: f32,
    /// Idle glyph and label colour.
    pub idle: Color,
    /// Selected glyph and label colour.
    pub selected_text: Color,
    /// Selected target fill; transparent for the dot and underline markers.
    pub selected_fill: Color,
    /// Hover fill.
    pub hover: Color,
    /// Whether the selected target shows the 3 pt iOS dot.
    pub dot: bool,
    /// Whether the selected target shows the Nothing three-dot underline.
    pub underline: bool,
    /// The theme's press and hover curve for a tab.
    pub motion: openotch_ui::rune::Curve,
    /// The gear's hover and press curve. It stays on the shared snappy curve
    /// for iOS, Haze and Nothing, and takes the Material effects spring.
    pub gear_motion: openotch_ui::rune::Curve,
    /// The label under the glyph, or `None` for the icon-only iOS rail.
    pub label: Option<TextStyle>,
}

/// The top rail every skin shares: centred tabs with the gear after a divider,
/// right-aligned to the same inset as the panel gutter.
pub(super) fn shared_rail(
    state: &NotchState,
    icon_set: IconSet,
    style: RailStyle,
    gear_glyph: &'static Icon,
    gear_glyph_size: f32,
    gear_label: Option<TextStyle>,
    padding: f32,
) -> El {
    let glyphs = rail_glyphs(icon_set);
    let capture = state.extras.capture_tools;
    let count = RAIL_SLOTS.len() + usize::from(capture);
    // Reserve the gear group's width on the trailing side so every tab stays
    // centred in the remaining band and never overlaps the divider or gear.
    let reserved = padding + tokens::RAIL_DIVIDER_WIDTH + style.gap + style.width;
    // The gated Capture tab adds an eleventh target; when the ten regular tabs
    // plus it would overflow the content band, tighten the gap just enough to
    // fit instead of clipping a target or pushing into the gear group.
    let available = tokens::PANEL_WIDTH - 2.0 * padding - reserved;
    let needed = count as f32 * style.width + (count - 1) as f32 * style.gap;
    let gap = if needed > available && available > count as f32 * style.width && count > 1 {
        ((available - count as f32 * style.width) / (count - 1) as f32).max(2.0)
    } else {
        style.gap
    };
    let mut tabs = row()
        .w_full()
        .pr(reserved)
        .h(style.height)
        .items_center()
        .justify_center()
        .gap(gap);
    for (index, (key, name, tab)) in RAIL_SLOTS.into_iter().enumerate() {
        tabs = tabs.child(rail_tab(
            key,
            glyphs[index],
            RAIL_SHORT[index],
            name,
            tab,
            state,
            style,
        ));
        // The gated Capture tab sits right after Shelf, next to the other
        // content tools, and is hidden entirely while its gate is off.
        if capture && tab == PanelTab::Shelf {
            tabs = tabs.child(rail_tab(
                "tab-capture",
                capture_glyph(icon_set),
                "Capture",
                "Capture",
                PanelTab::Capture,
                state,
                style,
            ));
        }
    }
    let gear = rail_gear(gear_glyph, gear_glyph_size, style, gear_label);
    let group_width = tokens::RAIL_DIVIDER_WIDTH + style.gap + style.width;
    el().key("theme-rail")
        .w_full()
        .h(style.height)
        .role("tablist")
        .label_static("Panel")
        .orientation(Orientation::Horizontal)
        .child(tabs)
        .child(
            row()
                .pin(None, Some(0.0), Some(padding), None)
                .w(group_width)
                .h(style.height)
                .items_center()
                .gap(style.gap)
                .child(rail_divider())
                .child(gear),
        )
}

/// One rail target. The icon and short label are centred; the iOS dot and the
/// Nothing underline are absolute or trailing markers on the same target.
fn rail_tab(
    key: &'static str,
    glyph: &'static Icon,
    short: &'static str,
    name: &'static str,
    tab: PanelTab,
    state: &NotchState,
    style: RailStyle,
) -> El {
    let selected = state.panel == tab;
    let unread = if tab == PanelTab::Notifications {
        state.notifications.unread_count()
    } else {
        0
    };
    let fill = if selected {
        style.selected_fill
    } else {
        tokens::TRANSPARENT
    };
    let color = if selected {
        style.selected_text
    } else {
        style.idle
    };
    let mut button = el()
        .key(key)
        .size(style.width, style.height)
        .radius(style.radius)
        .fill(fill)
        .center()
        .role("tab")
        .label_static(name)
        .checked(selected)
        .focusable(true)
        .on_press(move |s: &mut NotchState| s.panel = tab)
        .press_motion(style.motion, style.motion)
        .press_scale(tokens::PRESS_SCALE);
    if !selected {
        button = button
            .hover(style.hover)
            .hover_motion(style.motion, style.motion);
    }
    let mut content = col()
        .items_center()
        .justify_center()
        .gap(tokens::RAIL_LABEL_GAP)
        .child(icon(glyph, style.glyph).color(color));
    if let Some(label) = style.label {
        content = content.child(text(short).font(label).color(color));
    }
    if style.dot {
        let dot_x = (style.width - tokens::TAB_DOT_SIZE) / 2.0;
        let dot_y = style.height - tokens::TAB_DOT_SIZE - tokens::TAB_DOT_BOTTOM;
        button = button.child(
            el().size(tokens::TAB_DOT_SIZE, tokens::TAB_DOT_SIZE)
                .radius(tokens::TAB_DOT_SIZE / 2.0)
                .fill(tokens::TEXT_PRIMARY)
                .absolute(dot_x, dot_y)
                .opacity(if selected { 1.0 } else { 0.0 })
                .opacity_motion(style.motion)
                .offset_motion(style.motion),
        );
    }
    if style.underline {
        let underline = if selected {
            let mut dots = row()
                .key("nothing-rail-dots")
                .h(tokens::NOTHING_UNDERLINE_DOT)
                .gap(tokens::NOTHING_UNDERLINE_GAP);
            for _ in 0..tokens::NOTHING_UNDERLINE_DOTS {
                dots = dots.child(
                    el().size(tokens::NOTHING_UNDERLINE_DOT, tokens::NOTHING_UNDERLINE_DOT)
                        .radius(tokens::NOTHING_UNDERLINE_DOT / 2.0)
                        .fill(state.theme_tokens().accent),
                );
            }
            dots
        } else {
            el().h(tokens::NOTHING_UNDERLINE_DOT)
        };
        content = content.child(underline);
    }
    if unread > 0 {
        button = button.child(unread_badge(unread, style.width));
    }
    button.child(content)
}

/// The unread-count badge at the rail target's top-right corner.
fn unread_badge(count: usize, target_width: f32) -> El {
    let label = if count > 9 {
        String::from("9+")
    } else {
        count.to_string()
    };
    el().key("tab-notifications-badge")
        .size(
            tokens::NOTIFICATION_BADGE_MIN_WIDTH,
            tokens::NOTIFICATION_BADGE_HEIGHT,
        )
        .radius(tokens::NOTIFICATION_BADGE_RADIUS)
        // Red reads as an alert on every theme, including an accent-filled
        // selected target where the theme accent would disappear.
        .fill(tokens::ACCENT_RED)
        .center()
        .absolute(
            target_width
                - tokens::NOTIFICATION_BADGE_MIN_WIDTH
                - tokens::NOTIFICATION_BADGE_INSET,
            tokens::NOTIFICATION_BADGE_INSET,
        )
        .child(
            text(label)
                .key("tab-notifications-badge-count")
                .font(tokens::NOTIFICATION_BADGE_TEXT)
                .color(tokens::PILL_BONE),
        )
}

/// The gear at the right end of the rail: the same target size as a tab, with
/// the glyph on the tab's icon line and the same inset as the panel gutter.
fn rail_gear(
    glyph: &'static Icon,
    glyph_size: f32,
    style: RailStyle,
    label: Option<TextStyle>,
) -> El {
    let mut content = col()
        .items_center()
        .justify_center()
        .gap(tokens::RAIL_LABEL_GAP)
        .child(icon(glyph, glyph_size).color(style.idle));
    if let Some(label) = label {
        content = content.child(el().h(label.size));
    }
    el().key("open-settings")
        .size(style.width, style.height)
        .radius(style.radius)
        .fill(tokens::TRANSPARENT)
        .hover(style.hover)
        .hover_motion(style.gear_motion, style.gear_motion)
        .center()
        .role("button")
        .label_static("Open settings")
        .focusable(true)
        .on_press(|s: &mut NotchState| {
            if let Some(window) = &s.settings_window {
                window.show();
                window.focus();
            }
        })
        .press_motion(style.gear_motion, style.gear_motion)
        .press_scale(tokens::PRESS_SCALE)
        .child(content)
}

/// The 1 pt vertical hairline that separates the tabs from the gear.
fn rail_divider() -> El {
    el().key("rail-divider")
        .w(tokens::RAIL_DIVIDER_WIDTH)
        .h(tokens::RAIL_DIVIDER_HEIGHT)
        .fill(tokens::HAIRLINE)
}

/// The iOS rail: the measured 30 pt targets, 6 pt gaps, divider and gear. It is
/// the slot reference every other skin copies.
fn ios_rail(state: &NotchState) -> El {
    let style = RailStyle {
        width: tokens::IOS_TAB_BUTTON_WIDTH,
        height: tokens::IOS_TAB_BUTTON_HEIGHT,
        gap: tokens::IOS_TAB_GAP,
        glyph: tokens::IOS_ICON_SIZE,
        radius: tokens::CONTROL_RADIUS,
        idle: tokens::RAIL_IDLE,
        selected_text: tokens::TEXT_PRIMARY,
        selected_fill: tokens::TRANSPARENT,
        hover: tokens::RAIL_HOVER,
        dot: true,
        underline: false,
        motion: openotch_ui::rune::Curve::Spring(motion::SNAPPY),
        gear_motion: openotch_ui::rune::Curve::Spring(motion::SNAPPY),
        label: None,
    };
    shared_rail(
        state,
        IconSet::Ios,
        style,
        &icons_ios::GEAR_ICON,
        tokens::IOS_ICON_SIZE,
        None,
        state.theme_tokens().panel_padding,
    )
}

/// The Material rail: the iOS slots and order, Material glyphs, an accent
/// selection and a label under every glyph.
pub(super) fn material_rail(state: &NotchState) -> El {
    let theme = state.theme_tokens();
    let style = RailStyle {
        width: tokens::MATERIAL_RAIL_WIDTH,
        height: theme.rail_height,
        gap: tokens::MATERIAL_RAIL_GAP,
        glyph: tokens::MATERIAL_ICON_SIZE,
        radius: tokens::MATERIAL_RAIL_HEIGHT / 2.0,
        idle: theme.outline_secondary,
        selected_text: theme.on_rail_selected,
        selected_fill: theme.rail_selected,
        hover: theme.outline.alpha(tokens::MATERIAL_STATE_HOVER),
        dot: false,
        underline: false,
        motion: openotch_ui::rune::Curve::Spring(tokens::M3E_EFFECTS_FAST),
        gear_motion: openotch_ui::rune::Curve::Spring(tokens::M3E_EFFECTS_FAST),
        label: Some(tokens::MATERIAL_NAV_LABEL_TEXT),
    };
    shared_rail(
        state,
        IconSet::Material,
        style,
        &icons_material::GEAR,
        tokens::MATERIAL_ICON_SIZE,
        Some(tokens::MATERIAL_NAV_LABEL_TEXT),
        theme.panel_padding,
    )
}

/// The Nothing rail: larger monochrome glyphs, mono labels and the red dotted
/// underline on the selected target.
pub(super) fn nothing_rail(state: &NotchState) -> El {
    let theme = state.theme_tokens();
    let style = RailStyle {
        width: tokens::NOTHING_RAIL_WIDTH,
        height: theme.rail_height,
        gap: tokens::NOTHING_GAP,
        glyph: tokens::NOTHING_RAIL_GLYPH,
        radius: theme.radius,
        idle: theme.outline_secondary,
        selected_text: theme.outline,
        selected_fill: tokens::TRANSPARENT,
        hover: tokens::NOTHING_HOVER,
        dot: false,
        underline: true,
        motion: tokens::NOTHING_FADE,
        gear_motion: openotch_ui::rune::Curve::Spring(motion::SNAPPY),
        label: Some(tokens::NOTHING_NAV_LABEL_TEXT),
    };
    shared_rail(
        state,
        IconSet::Nothing,
        style,
        &openotch_ui::icons_nothing::GEAR,
        tokens::NOTHING_RAIL_GLYPH,
        Some(tokens::NOTHING_NAV_LABEL_TEXT),
        theme.panel_padding,
    )
}

/// The Haze rail: the same slots as iOS with boxy glyphs and a flat label row.
/// Only the content below it uses the raised bento material.
pub(super) fn haze_rail(state: &NotchState) -> El {
    let theme = state.theme_tokens();
    let style = RailStyle {
        width: tokens::HAZE_NAV_WIDTH,
        height: theme.rail_height,
        gap: tokens::HAZE_NAV_GAP,
        glyph: tokens::HAZE_NAV_GLYPH,
        radius: tokens::HAZE_POWER_RADIUS,
        idle: theme.outline_secondary,
        // The active tab is an accent pill with ink content, matching Material.
        selected_text: tokens::PILL_INK,
        selected_fill: theme.accent,
        hover: theme.hover,
        dot: false,
        underline: false,
        motion: openotch_ui::rune::Curve::Spring(motion::SNAPPY),
        gear_motion: openotch_ui::rune::Curve::Spring(motion::SNAPPY),
        label: Some(tokens::HAZE_NAV_LABEL_TEXT),
    };
    shared_rail(
        state,
        IconSet::Haze,
        style,
        &openotch_ui::icons_haze::GEAR,
        tokens::HAZE_GEAR_GLYPH,
        Some(tokens::HAZE_NAV_LABEL_TEXT),
        theme.panel_padding,
    )
}

/// A shared raised footer tray that spans the content edges.
pub(super) fn footer_tray(fill: openotch_ui::rune::Color) -> El {
    row()
        .w_full()
        .h(tokens::FOOTER_TRAY_HEIGHT)
        .px(tokens::CONTROL_PADDING)
        .radius(tokens::TILE_RADIUS)
        .fill(fill)
        .items_center()
}

/// A 18 pt footer hint line that spans the content edges.
pub(super) fn footer_hint() -> El {
    row()
        .w_full()
        .h(tokens::FOOTER_HINT_HEIGHT)
        .items_center()
        .justify_between()
}
