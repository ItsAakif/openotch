//! The separate settings window: an ordinary, focusable 720 x 560 window.
//!
//! The frame is a fixed header with a search field, a 188 pt text-only nav and
//! a scrolling content column. Ten pages ship: General, Appearance, Motion,
//! Media, Panels, Clipboard, Accessibility, Shortcuts, Advanced and About.
//! Search is a pure function over a static index built from the same page
//! registry.
//!
//! The state model and OS writers live in `state`, the search index and
//! results in `search`, and the headless scenes in `scenes`.

use std::time::Duration;

use openotch_ui::rune::{AppSpec, Cx, El, Key, KeyEvent, ScrollSpec, Tx, col, el, row, text};
use openotch_ui::{components, fonts, tokens};

use self::pages::Page;
use self::rows::{header, nav_key};
use self::search::search_results;
use self::state::RESERVE_POLL_MS;

pub mod pages;
pub mod rows;
mod scenes;
mod search;
mod state;
#[cfg(test)]
mod tests;

pub use self::scenes::{SCENES, Scene};
pub use self::search::{Hit, SearchIndex, search};
pub use self::state::{
    AppBarWriter, LiveAppBarWriter, MonitorTargets, ReservePending, ResetState,
    SettingsWindowState, StartupWriter, clamped_size,
};

/// Settle a pending top-space worker result, clear an expired search highlight
/// and cancel an expired reset arm. Idle settings windows arm no wake.
fn poll(state: &mut SettingsWindowState, t: f64, tx: &mut Tx) -> bool {
    let mut changed = false;
    if state.reserve_pending.is_some() {
        changed |= state.settle_reserve();
        if state.reserve_pending.is_some() {
            tx.wake_after(Duration::from_millis(RESERVE_POLL_MS));
        }
    }
    changed |= state.poll_reset(t);
    if state.highlight.is_some() {
        if state.highlight_armed {
            state.highlight = None;
            state.highlight_armed = false;
            changed = true;
        } else {
            state.highlight_armed = true;
            tx.wake_after(Duration::from_millis(tokens::SETTINGS_HIGHLIGHT_MS));
        }
    }
    changed
}

/// `Ctrl+F` focuses search; `Esc` cancels an armed reset or clears a query.
fn on_key(state: &mut SettingsWindowState, event: &KeyEvent, tx: &mut Tx) -> bool {
    if event.is_command('f') {
        tx.focus("settings-search", true);
        return true;
    }
    if event.key == Key::Escape {
        if state.cancel_reset() {
            return true;
        }
        if !state.query().is_empty() {
            state.clear_search();
            tx.focus(nav_key(state.page), true);
            return true;
        }
    }
    false
}

/// The Rune application specification for the settings window.
pub fn app_spec() -> AppSpec<SettingsWindowState> {
    AppSpec {
        min_size: Some((tokens::SETTINGS_MIN_WIDTH, tokens::SETTINGS_MIN_HEIGHT)),
        fonts: fonts::FONTS,
        families: (fonts::SANS_FAMILY, fonts::MONO_FAMILY),
        scenes: SCENES,
        poll: Some(poll),
        on_key: Some(on_key),
        ..AppSpec::new(
            "Openotch Settings",
            (tokens::SETTINGS_WIDTH, tokens::SETTINGS_HEIGHT),
            SettingsWindowState::default,
            view,
        )
    }
}

/// Build the settings window's view.
pub fn view(state: &SettingsWindowState, _cx: &mut Cx<SettingsWindowState>) -> El {
    col()
        .w_full()
        .h_full()
        .fill(tokens::SURFACE_BASE)
        .child(header(state))
        .child(components::hairline())
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(nav(state))
                .child(
                    el().w(tokens::SEPARATOR_HEIGHT)
                        .h_full()
                        .fill(tokens::HAIRLINE),
                )
                .child(content(state)),
        )
}

/// The 188 pt text-only navigation column.
fn nav(state: &SettingsWindowState) -> El {
    let mut column = col()
        .key("settings-nav")
        .w(tokens::SETTINGS_NAV_WIDTH)
        .h_full()
        .py(tokens::SETTINGS_NAV_PADDING_Y)
        .gap(tokens::SETTINGS_NAV_ITEM_GAP)
        .role("tablist")
        .label_static("Settings pages");
    for spec in pages::PAGE_SPECS {
        column = column.child(nav_item(state, spec.page, spec.title));
    }
    column
}

/// One text-only nav item with a 3 pt selected marker.
fn nav_item(state: &SettingsWindowState, page: Page, title: &'static str) -> El {
    let selected = state.page == page;
    row()
        .key(nav_key(page))
        .w_full()
        .h(tokens::SETTINGS_NAV_ROW_HEIGHT)
        .px(tokens::SETTINGS_NAV_PADDING_X)
        .gap(tokens::SETTINGS_NAV_MARKER_GAP)
        .items_center()
        .radius(tokens::SETTINGS_NAV_ITEM_RADIUS)
        .fill(tokens::TRANSPARENT)
        .hover(tokens::RAIL_HOVER)
        .role("tab")
        .label_static(title)
        .checked(selected)
        .focusable(true)
        .on_press(move |s: &mut SettingsWindowState| {
            s.select_page(page);
        })
        .child(
            el().w(tokens::SETTINGS_NAV_MARKER_WIDTH)
                .h(tokens::SETTINGS_NAV_MARKER_HEIGHT)
                .fill(if selected {
                    tokens::PILL_BONE
                } else {
                    tokens::TRANSPARENT
                }),
        )
        .child(
            text(title)
                .font(if selected {
                    tokens::SETTINGS_NAV_TEXT_SELECTED
                } else {
                    tokens::SETTINGS_NAV_TEXT
                })
                .color(if selected {
                    tokens::TEXT_PRIMARY
                } else {
                    tokens::TEXT_SECONDARY
                }),
        )
}

/// The scrolling content column. Search replaces the page body, not the nav.
fn content(state: &SettingsWindowState) -> El {
    let body = if state.query().is_empty() {
        pages::view(state)
    } else {
        search_results(state)
    };
    col()
        .key("settings-content")
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(
            col()
                .w_full()
                .max_w(tokens::SETTINGS_CONTENT_MAX_WIDTH)
                .padding(tokens::SETTINGS_CONTENT_PADDING)
                .gap(tokens::SETTINGS_CONTENT_TOP_GAP)
                .child(body),
        )
}
