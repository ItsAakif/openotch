//! The separate settings window: an ordinary, focusable 720 x 560 window.
//!
//! The frame is a fixed header with a search field, a 188 pt text-only nav and
//! a scrolling content column. Thirteen pages ship: General, Appearance,
//! Motion, Media, Panels, Taskbar, Search, Search index, Clipboard,
//! Accessibility, Shortcuts, Advanced and About.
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
mod search_index;
mod search_index_state;
#[cfg(test)]
mod search_index_tests;
#[cfg(test)]
mod search_tests;
mod state;
#[cfg(test)]
mod tests;

pub use self::pages::search_entries;
pub use self::scenes::{SCENES, Scene};
pub use self::search::{Hit, SearchIndex, search};
pub use self::state::{
    AppBarWriter, DriveListReply, LiveAppBarWriter, MonitorTargets, PickFolderReply,
    ReservePending, ResetState, SearchSettingsApplier, SettingsWindowState, StartupWriter,
    TaskbarWriter, clamped_size,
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
    changed |= state.poll_index_page(tx);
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

/// Window visibility hook: a hidden window stops index-status watching and
/// drops pending worker replies, so closing it never arms an index wake.
pub fn on_visibility(state: &mut SettingsWindowState, visible: bool, _tx: &mut Tx) {
    state.set_window_visible(visible);
}

/// `Ctrl+F` or `Ctrl+K` focuses search; `Esc` cancels an armed reset or
/// clears a query.
fn on_key(state: &mut SettingsWindowState, event: &KeyEvent, tx: &mut Tx) -> bool {
    if event.is_command('f') || event.is_command('k') {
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

/// The 188 pt navigation column. It scrolls so every page stays reachable;
/// the last rows sit just below the fold at the default 560 pt height.
fn nav(state: &SettingsWindowState) -> El {
    let mut items = col()
        .w_full()
        .py(tokens::SETTINGS_NAV_PADDING_Y)
        .gap(tokens::SETTINGS_NAV_ITEM_GAP);
    for spec in pages::PAGE_SPECS {
        items = items.child(nav_item(state, spec.page, spec.title));
    }
    col()
        .key("settings-nav")
        .w(tokens::SETTINGS_NAV_WIDTH)
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(tokens::SETTINGS_SCROLL_FADE)
        .role("tablist")
        .label_static("Settings pages")
        .child(items)
}

/// One nav item: a neutral raised selection and a small bone square, as the
/// iOS reference draws it, rather than an accent pill.
fn nav_item(state: &SettingsWindowState, page: Page, title: &'static str) -> El {
    let selected = state.page == page;
    let item = row()
        .key(nav_key(page))
        .w_full()
        .h(tokens::SETTINGS_NAV_ROW_HEIGHT)
        .px(tokens::SETTINGS_NAV_PADDING_X)
        .gap(tokens::SETTINGS_NAV_MARKER_GAP)
        .items_center()
        .radius(tokens::SETTINGS_NAV_ITEM_RADIUS)
        .fill(if selected {
            tokens::SURFACE_HOVER
        } else {
            tokens::TRANSPARENT
        })
        .hover(tokens::RAIL_HOVER)
        .role("tab")
        .label_static(title)
        .checked(selected)
        .focusable(true)
        .on_press(move |s: &mut SettingsWindowState| {
            s.select_page(page);
        })
        .child(
            text(title)
                .grow(1.0)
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
        );
    item.child(
        el().key(format!("settings-nav-marker-{}", page.key()))
            .size(
                tokens::SETTINGS_NAV_SELECTION_SIZE,
                tokens::SETTINGS_NAV_SELECTION_SIZE,
            )
            .radius(tokens::SETTINGS_NAV_SELECTION_RADIUS)
            .fill(if selected {
                tokens::PILL_BONE
            } else {
                tokens::TRANSPARENT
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
        .scroll_edge_fade(tokens::SETTINGS_SCROLL_FADE)
        .child(
            col()
                .key("settings-body")
                .w_full()
                .max_w(tokens::SETTINGS_CONTENT_MAX_WIDTH)
                .padding(tokens::SETTINGS_CONTENT_PADDING)
                .pb(tokens::SETTINGS_CONTENT_BOTTOM_PADDING)
                .gap(tokens::SETTINGS_CONTENT_TOP_GAP)
                .child(body),
        )
}
