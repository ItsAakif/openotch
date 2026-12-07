//! The open panel interior.
//!
//! The panel is a rail, a content area and a footer, drawn directly on the
//! measured body gradient: no single raised card. Each tab owns only its
//! content; the trays, tiles, chips, pills and progress bar are the shared
//! surfaces in `openotch_ui::components`. The view is pure: it reads
//! [`NotchState`] and returns an element tree.
//!
//! The Material theme keeps the historical seven-tab rail and the plain
//! collapsed clock. The iOS theme (the default) draws the eleven-icon rail from
//! `openotch_ui::icons_ios`, a clock/battery collapsed bar, the Clock tab with a
//! large local time above the timer ring, and the Quick links, Shelf, Calls and
//! Notifications tabs. Those four never invent data: each shows only the real
//! in-memory or endpoint state and names the port it is waiting for.

use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{Color, El, Icon, Orientation, col, el, icon, row, text};
use openotch_ui::theme::{IconSet, Theme, ThemeTokens};
use openotch_ui::{components, icons_ios, icons_material, tokens};

use crate::calculator;
use crate::notch::{NotchState, PanelTab, metrics};

pub mod calls;
mod clipboard;
mod controls;
mod haze;
mod haze_controls;
mod haze_extra;
pub mod links;
mod media;
mod more;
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
mod media_tests;
#[cfg(test)]
mod rail_tests;

/// The open Media tab's artwork bleed, drawn behind the rail and content.
///
/// Only the Media tab with uploaded art gets a bleed. The full-panel cover is
/// clipped to the shape's own silhouette - square top corners on the Notch,
/// all-round on the Island - then a dominant-colour wash and a black scrim keep
/// the rail, title and footer legible over bright art. Every other tab and every
/// headless scene without art returns `None`, so existing snapshots are
/// unchanged.
pub(crate) fn backdrop(state: &NotchState) -> Option<El> {
    if state.panel != PanelTab::Media || matches!(state.theme, Theme::Haze | Theme::Nothing) {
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
    );
    Some(
        bleed
            .child(pinned(art.el()))
            .child(pinned(el().fill(openotch_ui::art::accent_tint(
                palette,
                tokens::MEDIA_WASH_ALPHA,
            ))))
            .child(pinned(el().gradient(
                tokens::MEDIA_BLEED_SCRIM_TOP,
                tokens::MEDIA_BLEED_SCRIM_BOTTOM,
            ))),
    )
}

/// Build the open panel: a full-width rail above the active tab's content.
pub(crate) fn view(state: &NotchState) -> El {
    let theme = ThemeTokens::for_theme(state.theme);
    if theme.icon_set == IconSet::Haze {
        return haze::view(state);
    }
    if theme.icon_set == IconSet::Nothing {
        return nothing::view(state);
    }
    let body = match state.panel {
        PanelTab::Timer => match theme.icon_set {
            IconSet::Ios => timer::ios_clock_panel(state),
            // Nothing returns from its own view above; this arm keeps the
            // shared Material body exhaustive.
            IconSet::Material | IconSet::Haze | IconSet::Nothing => {
                with_footer(timer::panel(state), timer::footer(state))
            }
        },
        PanelTab::Clipboard => with_footer(clipboard::panel(state), clipboard::footer()),
        PanelTab::Media => with_footer(media::panel(state), media::footer(state)),
        PanelTab::System => with_footer(system::panel(state), system::footer(state)),
        PanelTab::Controls => with_footer(controls::panel(state), controls::footer(state)),
        PanelTab::More => with_footer(more::panel(state), more::footer()),
        // The keypad needs every point of the body, so it carries no footer.
        PanelTab::Calculator => calculator::view::<NotchState>(&state.calculator, state.accent),
        PanelTab::Links => with_footer(links::panel(state), links::footer()),
        PanelTab::Notifications => notifications::panel(state),
        PanelTab::Shelf => with_footer(shelf::panel(state), shelf::footer()),
        PanelTab::Calls => calls::panel(state),
        PanelTab::Headphones => placeholder_panel(
            state,
            &icons_ios::HEADPHONES_ICON,
            tokens::ACCENT_PURPLE,
            "Audio output port not built",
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
    col()
        .w_full()
        .h_full()
        .padding(padding)
        .pt(padding_top)
        .gap(gap)
        // Balance the rail: the top gutter and the gap below it are both
        // PANEL_PADDING_TOP, so the 30 pt row is centred in the header band and
        // the body starts on the same line as before.
        .child(tab_rail(state).mb((padding_top - gap).max(0.0)))
        .child(body)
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
    title: &'static str,
    hint: &'static str,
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

/// An honest placeholder for an iOS rail entry that has no port yet.
fn placeholder_panel(
    state: &NotchState,
    glyph: &'static Icon,
    tint: openotch_ui::rune::Color,
    reason: &'static str,
) -> El {
    empty_state(state, glyph, tint, "Not built", reason)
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

/// The top icon rail for the active theme.
fn tab_rail(state: &NotchState) -> El {
    let theme = ThemeTokens::for_theme(state.theme);
    match theme.icon_set {
        IconSet::Material => material_rail(state),
        IconSet::Ios => ios_rail(state),
        // The Haze rail is the boxy tab footer, drawn by `haze::view` itself.
        IconSet::Haze => haze::footer(state),
        // The Nothing rail is drawn by `nothing::view`; this arm is never hit.
        IconSet::Nothing => el(),
    }
}

/// The shared rail shell: a full-width tablist laid out left to right.
///
/// A hairline divider follows the last tab, then the gear sits at the same gap;
/// a flexible spacer takes the remaining width so the tabs stay left-aligned.
fn rail_shell(height: f32, gap: f32) -> El {
    row()
        .w_full()
        .min_h(height)
        .items_center()
        .gap(gap)
        .role("tablist")
        .label_static("Panel")
        .orientation(Orientation::Horizontal)
}

/// The 1 pt vertical hairline that separates the rail from its empty tail.
fn rail_divider() -> El {
    el().key("rail-divider")
        .w(tokens::RAIL_DIVIDER_WIDTH)
        .h(tokens::RAIL_DIVIDER_HEIGHT)
        .fill(tokens::HAIRLINE)
}

/// The flexible tail that pushes the tabs and gear to the left of the rail.
fn rail_tail() -> El {
    el().grow(1.0).min_w(0.0)
}

/// The Material rail: seven 40 x 30 stadium targets with 8 pt gaps, then the
/// divider and the gear. The selected target is a light tonal container behind
/// the glyph; Material drops the iOS selection dot.
fn material_rail(state: &NotchState) -> El {
    let theme = state.theme_tokens();
    let mut tabs = row().gap(theme.rail_gap).items_center();
    for (key, glyph, label, tab) in [
        (
            "tab-timer",
            &icons_material::TIMER,
            "Timer",
            PanelTab::Timer,
        ),
        (
            "tab-clipboard",
            &icons_material::CLIPBOARD,
            "Clipboard",
            PanelTab::Clipboard,
        ),
        (
            "tab-media",
            &icons_material::MUSIC,
            "Media",
            PanelTab::Media,
        ),
        (
            "tab-system",
            &icons_material::ACTIVITY,
            "System",
            PanelTab::System,
        ),
        (
            "tab-controls",
            &icons_material::SLIDERS,
            "Controls",
            PanelTab::Controls,
        ),
        (
            "tab-calculator",
            &icons_material::CALCULATOR,
            "Calculator",
            PanelTab::Calculator,
        ),
        ("tab-more", &icons_material::MORE, "More", PanelTab::More),
    ] {
        tabs = tabs.child(material_tab_button(
            state,
            key,
            glyph,
            label,
            tab,
            state.panel == tab,
        ));
    }
    rail_shell(theme.rail_height, theme.rail_gap)
        .child(tabs)
        .child(rail_divider())
        .child(material_settings_button(state))
        .child(rail_tail())
}

/// The iOS rail: Music first, then Clock, and ten more 30 pt targets with 6 pt
/// gaps; a divider then the gear closes the row.
///
/// Twelve 34 pt targets with 8 pt gaps need 496 pt, more than the 464 pt
/// content width, so the measured fallback is 12 * 30 + 12 * 6 + 1 = 433 pt.
fn ios_rail(state: &NotchState) -> El {
    let mut tabs = row().gap(tokens::IOS_TAB_GAP).items_center();
    for (key, glyph, label, tab) in [
        (
            "tab-media",
            &icons_ios::MUSIC_ICON,
            "Music",
            PanelTab::Media,
        ),
        (
            "tab-timer",
            &icons_ios::CLOCK_ICON,
            "Clock",
            PanelTab::Timer,
        ),
        (
            "tab-links",
            &icons_ios::GLOBE_ICON,
            "Links",
            PanelTab::Links,
        ),
        (
            "tab-notifications",
            &icons_ios::BELL_ICON,
            "Notifications",
            PanelTab::Notifications,
        ),
        (
            "tab-shelf",
            &icons_ios::FOLDER_ICON,
            "Shelf",
            PanelTab::Shelf,
        ),
        (
            "tab-clipboard",
            &icons_ios::CLIPBOARD_ICON,
            "Clipboard",
            PanelTab::Clipboard,
        ),
        (
            "tab-calculator",
            &icons_ios::GRID_ICON,
            "Calculator",
            PanelTab::Calculator,
        ),
        (
            "tab-controls",
            &icons_ios::SLIDERS_ICON,
            "Controls",
            PanelTab::Controls,
        ),
        ("tab-more", &icons_ios::DOTS_ICON, "More", PanelTab::More),
        (
            "tab-calls",
            &icons_ios::PHONE_ICON,
            "Calls",
            PanelTab::Calls,
        ),
        (
            "tab-headphones",
            &icons_ios::HEADPHONES_ICON,
            "Headphones",
            PanelTab::Headphones,
        ),
    ] {
        tabs = tabs.child(ios_tab_button(key, glyph, label, tab, state.panel == tab));
    }
    rail_shell(tokens::IOS_TAB_BUTTON_HEIGHT, tokens::IOS_TAB_GAP)
        .child(tabs)
        .child(rail_divider())
        .child(ios_settings_button())
        .child(rail_tail())
}

/// The size and glyph metrics for one rail target.
#[derive(Clone, Copy)]
struct TabMetrics {
    width: f32,
    height: f32,
    glyph_size: f32,
}

/// One Material icon-only tab: a 40 x 30 stadium. The selected target is a
/// light container with ink content; idle stays transparent on the dark body.
fn material_tab_button(
    state: &NotchState,
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
    tab: PanelTab,
    selected: bool,
) -> El {
    let theme = state.theme_tokens();
    let (fill, color) = if selected {
        (theme.selected, theme.on_selected)
    } else {
        (tokens::TRANSPARENT, theme.outline_secondary)
    };
    let mut button = el()
        .key(key)
        .size(theme.rail_width, theme.rail_height)
        .radius(theme.rail_height / 2.0)
        .fill(fill)
        .center()
        .role("tab")
        .label_static(label)
        .checked(selected)
        .focusable(true)
        .on_press(move |s: &mut NotchState| s.panel = tab)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE);
    if !selected {
        button = button
            .hover(theme.hover)
            .hover_motion(motion::SNAPPY, motion::SNAPPY);
    }
    button.child(icon(glyph, theme.icon_size).color(color))
}

/// One iOS icon-only tab: 30 pt, selected bright with a 3 pt dot.
fn ios_tab_button(
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
    tab: PanelTab,
    selected: bool,
) -> El {
    tab_button(
        key,
        glyph,
        label,
        tab,
        selected,
        TabMetrics {
            width: tokens::IOS_TAB_BUTTON_WIDTH,
            height: tokens::IOS_TAB_BUTTON_HEIGHT,
            glyph_size: tokens::IOS_ICON_SIZE,
        },
    )
}

/// One icon-only tab. No filled pill: selected is bright with a 3 pt dot, idle
/// is 55% grey, and the dot fades with `motion::SNAPPY` when the tab changes.
///
/// The dot is out of flow, so the icon stays centred whether the dot is shown
/// or invisible and never shifts up to make room for it.
fn tab_button(
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
    tab: PanelTab,
    selected: bool,
    metrics: TabMetrics,
) -> El {
    let color = if selected {
        tokens::TEXT_PRIMARY
    } else {
        tokens::RAIL_IDLE
    };
    let dot_x = (metrics.width - tokens::TAB_DOT_SIZE) / 2.0;
    let dot_y = metrics.height - tokens::TAB_DOT_SIZE - tokens::TAB_DOT_BOTTOM;
    el().key(key)
        .size(metrics.width, metrics.height)
        .radius(tokens::CONTROL_RADIUS)
        .hover(tokens::RAIL_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
        .role("tab")
        .label_static(label)
        .checked(selected)
        .focusable(true)
        .on_press(move |s: &mut NotchState| s.panel = tab)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(icon(glyph, metrics.glyph_size).color(color))
        .child(
            el().size(tokens::TAB_DOT_SIZE, tokens::TAB_DOT_SIZE)
                .radius(tokens::TAB_DOT_SIZE / 2.0)
                .fill(tokens::TEXT_PRIMARY)
                .absolute(dot_x, dot_y)
                .opacity(if selected { 1.0 } else { 0.0 })
                .opacity_motion(motion::SNAPPY)
                .offset_motion(motion::SNAPPY),
        )
}

/// The Material rail gear: the same 40 x 30 stadium with the Material glyph.
fn material_settings_button(state: &NotchState) -> El {
    let theme = state.theme_tokens();
    settings_button(
        theme.rail_width,
        theme.rail_height,
        theme.icon_size,
        &icons_material::GEAR,
        theme.outline_secondary,
        true,
    )
}

/// The iOS rail gear: 30 pt with the iOS glyph.
fn ios_settings_button() -> El {
    settings_button(
        tokens::IOS_TAB_BUTTON_WIDTH,
        tokens::IOS_TAB_BUTTON_HEIGHT,
        tokens::IOS_ICON_SIZE,
        &icons_ios::GEAR_ICON,
        tokens::RAIL_IDLE,
        false,
    )
}

/// The gear at the right end of the rail. It is always drawn so the closed
/// silhouette matches the reference; the press only opens a live settings window.
fn settings_button(
    width: f32,
    height: f32,
    glyph_size: f32,
    glyph: &'static Icon,
    idle: Color,
    stadium: bool,
) -> El {
    let radius = if stadium {
        height / 2.0
    } else {
        tokens::CONTROL_RADIUS
    };
    el().key("open-settings")
        .size(width, height)
        .radius(radius)
        .fill(tokens::TRANSPARENT)
        .hover(tokens::RAIL_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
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
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(icon(glyph, glyph_size).color(idle))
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
