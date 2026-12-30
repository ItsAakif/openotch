//! The separate settings window, redesigned around an OpenPixel-style chrome.
//!
//! A 220 pt left rail holds the brand mark, pill search field and the thirteen
//! category rows; the right column carries a 40 pt title bar that drags the
//! window and holds the single close button, a fixed page header (caption,
//! title, subtitle) and a scrolling
//! body of grouped hairline cards. Search results replace the body when a query
//! is non-empty. Search is a pure function over a static index built from the
//! same page registry.
//!
//! The state model and OS writers live in `state`, the search index and
//! results in `search`, and the headless scenes in `scenes`.

use std::time::Duration;

use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{AppSpec, Cx, El, Key, KeyEvent, ScrollSpec, Tx, col, el, icon, row, text};
use openotch_ui::{fonts, icons, settings_tokens as st, tokens};

use self::pages::Page;
use self::rows::{header, nav_key, search_field};
use self::search::search_results;
use self::state::RESERVE_POLL_MS;

mod controls;
mod glyphs;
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
mod wallpaper;

pub use self::pages::search_entries;
pub use self::scenes::{SCENES, Scene};
pub use self::search::{Hit, SearchIndex, search};
pub use self::state::{
    AppBarWriter, DriveListReply, LiveAppBarWriter, MonitorTargets, PickFolderReply,
    ReservePending, ResetState, SearchSettingsApplier, SettingsWindowState, StartupWriter,
    TaskbarWriter, clamped_size,
};
pub use self::wallpaper::{
    LiveWallpaperBackend, LoadedWallpaper, WallpaperBackend, WallpaperCard, WallpaperLoad,
    WallpaperLoadPending, WallpaperLoadReply, WallpaperNotice, WallpaperSetPending,
    WallpaperWriteReply,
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
    changed |= state.poll_wallpaper(tx);
    changed |= state.poll_reset(t);
    if state.highlight.is_some() {
        if state.highlight_armed {
            state.highlight = None;
            state.highlight_armed = false;
            changed = true;
        } else {
            state.highlight_armed = true;
            tx.wake_after(Duration::from_millis(st::HIGHLIGHT_MS));
        }
    }
    changed
}

/// Window visibility hook: a hidden window stops index-status watching and
/// drops pending worker replies, so closing it never arms an index wake.
pub fn on_visibility(state: &mut SettingsWindowState, visible: bool, _tx: &mut Tx) {
    state.set_window_visible(visible);
    if !visible {
        state.cancel_wallpaper_work();
    }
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
        min_size: Some((st::WINDOW_MIN_WIDTH, st::WINDOW_MIN_HEIGHT)),
        fonts: fonts::FONTS,
        families: (fonts::SANS_FAMILY, fonts::MONO_FAMILY),
        scenes: SCENES,
        poll: Some(poll),
        on_key: Some(on_key),
        ..AppSpec::new(
            "Openotch Settings",
            (st::WINDOW_WIDTH, st::WINDOW_HEIGHT),
            SettingsWindowState::default,
            view,
        )
    }
}

/// Build the settings window's view: rail on the left, content on the right.
pub fn view(state: &SettingsWindowState, _cx: &mut Cx<SettingsWindowState>) -> El {
    row()
        .w_full()
        .h_full()
        .fill(tokens::SURFACE_BASE)
        .child(rail(state))
        .child(main_column(state))
}

/// The 220 pt left rail: brand header, search field and scrolling category list.
fn rail(state: &SettingsWindowState) -> El {
    col()
        .key("settings-rail")
        .w(st::RAIL_WIDTH)
        .h_full()
        .min_h(0.0)
        .child(header())
        .child(search_field(state))
        .child(rail_caption())
        .child(nav(state))
}

/// The small uppercase caption above the category list.
fn rail_caption() -> El {
    row()
        .key("settings-rail-caption")
        .w_full()
        .px(st::RAIL_PADDING_X + st::NAV_ROW_PADDING_X)
        .pt(st::RAIL_CAPTION_GAP)
        .pb(st::RAIL_CAPTION_GAP)
        .child(
            text("SETTINGS")
                .font(st::RAIL_CAPTION_TEXT)
                .color(tokens::TEXT_FAINT),
        )
}

/// The scrolling category list. Rows scroll when the rail is short, and the
/// Wallpaper row appears only while its extras gate is on.
fn nav(state: &SettingsWindowState) -> El {
    let mut items = col().w_full().py(st::NAV_PADDING_Y).gap(st::NAV_ITEM_GAP);
    let selected_page = pages::effective_page(state.page, &state.extras);
    for spec in pages::PAGE_SPECS {
        if spec.page == Page::Wallpaper && !state.extras.wallpaper_picker {
            continue;
        }
        items = items.child(nav_item(spec.page, spec.title, selected_page));
    }
    col()
        .key("settings-nav")
        .w(st::RAIL_WIDTH)
        .grow(1.0)
        .min_h(0.0)
        .px(st::RAIL_PADDING_X)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(st::SCROLL_FADE)
        .role("tablist")
        .label_static("Settings pages")
        .child(items)
}

/// One category row: icon, label and a small accent dot on the selected pill.
fn nav_item(page: Page, title: &'static str, selected_page: Page) -> El {
    let selected = selected_page == page;
    row()
        .key(nav_key(page))
        .w_full()
        .h(st::NAV_ROW_HEIGHT)
        .px(st::NAV_ROW_PADDING_X)
        .gap(st::NAV_ICON_GAP)
        .items_center()
        .radius(st::NAV_ROW_RADIUS)
        .fill(if selected {
            st::NAV_SELECTED_FILL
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
            icon(page_icon(page), st::NAV_ICON_SIZE)
                .key(format!("settings-nav-icon-{}", page.key()))
                .color(if selected {
                    st::NAV_ACCENT
                } else {
                    tokens::TEXT_SECONDARY
                }),
        )
        .child(
            text(title)
                .grow(1.0)
                .font(if selected {
                    st::NAV_TEXT_SELECTED
                } else {
                    st::NAV_TEXT
                })
                .color(if selected {
                    tokens::TEXT_PRIMARY
                } else {
                    tokens::TEXT_SECONDARY
                }),
        )
        .child(
            el().key(format!("settings-nav-marker-{}", page.key()))
                .size(st::NAV_DOT_SIZE, st::NAV_DOT_SIZE)
                .radius(st::NAV_DOT_RADIUS)
                .fill(if selected {
                    st::NAV_ACCENT
                } else {
                    tokens::TRANSPARENT
                }),
        )
}

/// The rail glyph for one category.
fn page_icon(page: Page) -> &'static openotch_ui::rune::Icon {
    match page {
        Page::General => &icons::GEAR,
        Page::Appearance => &icons::SUN,
        Page::Motion => &icons::ACTIVITY,
        Page::Media => &icons::MUSIC,
        Page::Panels => &icons::GRID,
        Page::Taskbar => &icons::TASK_VIEW,
        Page::Search => &icons::SEARCH,
        Page::SearchIndex => &icons::FOLDER,
        Page::Clipboard => &icons::CLIPBOARD,
        Page::Extras => &icons::SLIDERS,
        Page::Wallpaper => &icons::FOLDER,
        Page::Accessibility => &icons::ACCESSIBILITY,
        Page::Advanced => &icons::SLIDERS,
        Page::About => &glyphs::INFO,
    }
}

/// The right column: title bar, fixed page header, then scrollable body.
fn main_column(state: &SettingsWindowState) -> El {
    col()
        .key("settings-main")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .child(title_bar())
        .child(page_header(state))
        .child(content(state))
}

/// The 40 pt custom title bar: drags the borderless window and carries the
/// single close button at the top right.
fn title_bar() -> El {
    row()
        .key("settings-titlebar")
        .w_full()
        .h(st::TITLE_BAR_HEIGHT)
        .px(st::TITLE_BAR_PADDING_X)
        .items_center()
        .justify_end()
        .window_drag()
        .child(
            el().key("settings-close")
                .size(st::CLOSE_BUTTON_SIZE, st::CLOSE_BUTTON_SIZE)
                .radius(st::CLOSE_BUTTON_RADIUS)
                .fill(tokens::TRANSPARENT)
                .hover(tokens::RAIL_HOVER)
                .hover_motion(motion::SNAPPY, motion::SNAPPY)
                .center()
                .role("button")
                .label_static("Close settings")
                .focusable(true)
                .on_press_tx(|_s: &mut SettingsWindowState, tx: &mut Tx| {
                    tx.close_window();
                })
                .child(icon(&glyphs::CLOSE, st::CLOSE_GLYPH_SIZE).color(tokens::TEXT_SECONDARY)),
        )
}

/// The fixed 86 pt page header: caption, large title and muted subtitle.
fn page_header(state: &SettingsWindowState) -> El {
    let page = pages::effective_page(state.page, &state.extras);
    el().key("settings-page-header")
        .w_full()
        .h(st::PAGE_HEADER_HEIGHT)
        .px(st::CONTENT_PADDING)
        .pt(st::PAGE_HEADER_PADDING_TOP)
        .child(pages::page_head(page))
}

/// The scrolling content column. Search replaces the page body, not the header.
fn content(state: &SettingsWindowState) -> El {
    let body = if state.query().is_empty() {
        pages::view(state)
    } else {
        search_results(state)
    };
    col()
        .key("settings-content")
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(st::SCROLL_FADE)
        .child(
            col()
                .key("settings-body")
                .w_full()
                .max_w(st::CONTENT_MAX_WIDTH)
                .px(st::CONTENT_PADDING)
                .pt(st::CONTENT_TOP_GAP)
                .pb(st::CONTENT_BOTTOM_PADDING)
                .gap(st::SECTION_GAP)
                .child(body),
        )
}
