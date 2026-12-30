//! Haze Start middle cards: the pinned grid, Recently added, recent files and shortcuts.
//!
//! Layout, chip radii and the icon-shade palette follow PixelPerch's
//! MIT-licensed Start (`draw::draw_plate`, `draw::draw_recent`,
//! `draw::draw_pins`, `docs/pictures/start.png`).

use std::f32::consts::PI;
use std::path::Path;

use openotch_platform::recent::RecentSnapshot;
use openotch_platform::taskbar::AppId;
use openotch_ui::rune::{Align, Color, El, ScrollSpec, SurfaceFit, col, el, icon, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens};
use openotch_ui::{icons, tokens};

use super::super::plan::{StartPin, StartPinSource, resolve_start_pins};
use super::super::results::{activate_hit, activate_pin, hit_key};
use super::palette::*;
use super::shade::{pin_shade, shade_of_icon};
use crate::taskbar::model::{AppHit, is_new_app};
use crate::taskbar::view::{app_label, program_icon_by_id, request_shell};
use crate::taskbar::{BarState, ShellAction, StartFocus, StartPage};

/// Catalog indices installed inside the New window and not already pinned.
pub(super) fn recently_added_indices(state: &BarState, pinned: &[StartPin]) -> Vec<usize> {
    state
        .catalog
        .snapshot
        .entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| {
            is_new_app(entry.installed_at, state.now_unix_secs)
                && !pinned.iter().any(|pin| pin.id == entry.id)
        })
        .map(|(index, _)| index)
        .take(GRID_COLUMNS)
        .collect()
}

/// The pinned card: heading with All apps, the pinned grid and Recently added.
pub(super) fn pinned_card(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    width: f32,
    height: f32,
) -> El {
    let pinned = resolve_start_pins(state);
    let added = recently_added_indices(state, &pinned);
    let inner_w = (width - CARD_PAD * 2.0).max(0.0);
    let tile_w = ((inner_w - TILE_GAP * (GRID_COLUMNS - 1) as f32) / GRID_COLUMNS as f32).max(0.0);
    let mut scroll = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(TILE_GAP)
        .scroll(ScrollSpec::default());
    if pinned.is_empty() {
        scroll = scroll.child(
            el().w_full().h(tokens::HAZE_PANEL_EMPTY).center().child(
                text(String::from(
                    "No pinned apps yet. Search for an app and choose Pin to Start.",
                ))
                .font(NOTE_TEXT)
                .color(tokens::TEXT_SECONDARY)
                .align(Align::Center)
                .wrap(),
            ),
        );
    } else {
        for (row_index, chunk) in pinned.chunks(GRID_COLUMNS).enumerate() {
            let mut line = row().w_full().gap(TILE_GAP);
            for (offset, pin) in chunk.iter().enumerate() {
                let index = row_index * GRID_COLUMNS + offset;
                line = line.child(pin_tile(state, bar, index, pin, tile_w));
            }
            if chunk.len() < GRID_COLUMNS {
                line = line.child(el().grow((GRID_COLUMNS - chunk.len()) as f32));
            }
            scroll = scroll.child(line);
        }
    }
    if !added.is_empty() {
        scroll = scroll.child(
            row()
                .w_full()
                .h(18.0)
                .key("start-recently-added")
                .items_center()
                .child(
                    text(String::from("Recently added"))
                        .font(SECTION_LABEL)
                        .color(tokens::TEXT_SECONDARY)
                        .truncate(),
                ),
        );
        let mut line = row().w_full().gap(TILE_GAP);
        for catalog_index in added {
            line = line.child(added_tile(state, bar, catalog_index, tile_w));
        }
        scroll = scroll.child(line);
    }
    glass_card("start-pinned-card", width, height)
        .padding(CARD_PAD)
        .gap(2.0)
        .child(
            row()
                .w_full()
                .h(22.0)
                .items_center()
                .gap(GAP)
                .child(
                    text(String::from(panel.pinned_title))
                        .font(CARD_HEADING)
                        .color(tokens::TEXT_PRIMARY)
                        .grow(1.0)
                        .truncate(),
                )
                .child(all_apps_pill(panel)),
        )
        .child(scroll)
}

/// The "All apps" pill in the Pinned heading (PixelPerch `word_button`).
fn all_apps_pill(panel: &PanelTokens) -> El {
    row()
        .key("start-all-apps")
        .h(22.0)
        .radius(11.0)
        .fill(HOVER)
        .px(8.0)
        .gap(3.0)
        .items_center()
        .hit()
        .role("button")
        .label_static(panel.all_apps_title)
        .help(panel.all_apps_title)
        .focusable(true)
        .hover(CARD_TOP)
        .press_scale(tokens::PRESS_SCALE)
        .focus_ring(FOCUS_RING, 0.0, tokens::HAZE_ACCENT)
        .on_press(|s: &mut BarState| {
            s.start_page = StartPage::All;
            s.start_focus = None;
        })
        .child(
            text(String::from(panel.all_apps_title))
                .font(CARD_ACTION)
                .color(tokens::TEXT_PRIMARY),
        )
        .child(
            icon(&icons::CHEVRON_DOWN, 9.0)
                .color(tokens::TEXT_PRIMARY)
                .rotate(-PI / 2.0),
        )
}

/// A translucent glass card with the Haze Start rim and radius.
pub(super) fn glass_card(key: &'static str, width: f32, height: f32) -> El {
    let mut card = col()
        .key(key)
        .h(height.max(0.0))
        .radius(CARD_RADIUS)
        .clip_rounded(CARD_RADIUS)
        .fill(tokens::TRANSPARENT)
        .linear_gradient(PI, [(0.0, CARD_TOP), (1.0, CARD_BOTTOM)])
        .border_gradient(1.0, RIM_TOP, RIM_BOTTOM);
    card = if width > 0.0 {
        card.w(width)
    } else {
        card.w_full()
    };
    card
}

/// One pinned app tile: a chip in the icon's own colour, artwork and name.
fn pin_tile(state: &BarState, bar: &BarTokens, index: usize, pin: &StartPin, tile_w: f32) -> El {
    let focused = state.start_focus == Some(StartFocus::Pinned(index));
    let foreground = match pin.source {
        StartPinSource::Running(roster_index) => state
            .apps
            .snapshot
            .apps
            .get(roster_index)
            .is_some_and(|app| app.foreground),
        StartPinSource::Catalog => false,
    };
    let label = match pin.source {
        StartPinSource::Running(roster_index) => state
            .apps
            .snapshot
            .apps
            .get(roster_index)
            .map_or_else(|| format!("{}: Pinned", pin.name), app_label),
        StartPinSource::Catalog => format!("{}: Pinned", pin.name),
    };
    let shade = pin_shade(state, &pin.id);
    let name = pin.name.clone();
    let press_pin = pin.clone();
    let mut cell = col()
        .w(tile_w)
        .h(TILE_H)
        .key(format!("start-app-{index}"))
        .radius(12.0)
        .center()
        .gap(2.0)
        .fill(if focused {
            FOCUS_WASH
        } else {
            tokens::TRANSPARENT
        })
        .hit()
        .role("button")
        .label(label.clone())
        .help(label)
        .focusable(true)
        .hover(HOVER)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut BarState| activate_pin(s, &press_pin))
        .child(app_chip(state, bar, &pin.id, foreground, shade, TILE_ICON))
        .child(
            text(name)
                .font(TILE_LABEL)
                .color(tokens::TEXT_PRIMARY)
                .w((tile_w - 2.0).max(0.0))
                .align(Align::Center)
                .truncate(),
        );
    if focused {
        cell = cell.border(FOCUS_RING, tokens::HAZE_ACCENT);
    }
    cell
}

/// One "Recently added" tile resolved from the catalog.
fn added_tile(state: &BarState, bar: &BarTokens, catalog_index: usize, tile_w: f32) -> El {
    let Some(entry) = state.catalog.entry(catalog_index) else {
        return el().w(tile_w).h(TILE_H);
    };
    let id = entry.id.clone();
    let name = entry.name.clone();
    let shade = entry.icon.as_ref().and_then(shade_of_icon);
    let hit = AppHit::Catalog(catalog_index);
    let focused = state.start_focus == Some(StartFocus::Hit(hit));
    let label = format!("{name}: Recently added");
    let mut cell = col()
        .w(tile_w)
        .h(TILE_H)
        .key(hit_key("start-app-row", hit))
        .radius(12.0)
        .center()
        .gap(2.0)
        .fill(if focused {
            FOCUS_WASH
        } else {
            tokens::TRANSPARENT
        })
        .hit()
        .role("button")
        .label(label.clone())
        .help(label)
        .focusable(true)
        .hover(HOVER)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut BarState| activate_hit(s, hit))
        .child(app_chip(state, bar, &id, false, shade, TILE_ICON))
        .child(
            text(name)
                .font(TILE_LABEL)
                .color(tokens::TEXT_PRIMARY)
                .w((tile_w - 2.0).max(0.0))
                .align(Align::Center)
                .truncate(),
        );
    if focused {
        cell = cell.border(FOCUS_RING, tokens::HAZE_ACCENT);
    }
    cell
}

/// The rounded-square chip in the icon's own colour with its real artwork.
fn app_chip(
    state: &BarState,
    bar: &BarTokens,
    id: &AppId,
    foreground: bool,
    shade: Option<Color>,
    icon_size: f32,
) -> El {
    let chip = el().size(CHIP, CHIP).radius(CHIP_RADIUS).center();
    let chip = match shade {
        Some(color) => chip
            .fill(color.alpha(0.42))
            .gradient(color.alpha(0.52), color.alpha(0.18))
            .border(1.0, color.alpha(0.45)),
        None => chip
            .fill(CHIP_NEUTRAL_BOTTOM)
            .gradient(CHIP_NEUTRAL_TOP, CHIP_NEUTRAL_BOTTOM)
            .border(1.0, CHIP_NEUTRAL_RIM),
    };
    chip.child(program_icon_by_id(state, id, foreground, bar, icon_size))
}

/// The recent card: heading, Clear, real recent files and four shortcuts.
pub(super) fn recent_card(state: &BarState, bar: &BarTokens, height: f32) -> El {
    let entries = &state.recent.snapshot.entries;
    let reason = recent_reason(state);
    let mut heading = row().w_full().h(22.0).items_center().gap(4.0).child(
        text(String::from("Recent"))
            .font(CARD_HEADING)
            .color(tokens::TEXT_PRIMARY)
            .grow(1.0)
            .truncate(),
    );
    if reason.is_none() && !entries.is_empty() {
        heading = heading.child(clear_button());
    }
    let mut list = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(RECENT_LIST_GAP)
        .key("start-recent-list")
        .scroll(ScrollSpec::default());
    if let Some(reason) = reason {
        list = list.child(reason_note(reason));
    } else if entries.is_empty() {
        list = list.child(
            el().w_full().h(tokens::HAZE_PANEL_EMPTY).center().child(
                text(String::from("No recent files"))
                    .font(NOTE_TEXT)
                    .color(tokens::TEXT_SECONDARY),
            ),
        );
    } else {
        for (index, entry) in entries.iter().enumerate() {
            list = list.child(recent_row(state, index, entry, bar));
        }
    }
    glass_card("start-recent-card", RECENT_W, height)
        .padding(CARD_PAD)
        .gap(4.0)
        .child(heading)
        .child(list)
        .child(shortcut_row(bar))
}

/// The honest unavailable reason for the recent list, when it failed.
pub(super) fn recent_reason(state: &BarState) -> Option<String> {
    state
        .recent
        .error
        .clone()
        .or_else(|| state.recent.snapshot.unavailable.clone())
}

/// A muted note naming why the recent list is missing.
fn reason_note(reason: String) -> El {
    el().w_full().padding(4.0).child(
        text(reason)
            .font(NOTE_TEXT)
            .color(tokens::TEXT_SECONDARY)
            .wrap(),
    )
}

/// The Clear action: empties the session's recent snapshot.
///
/// The platform recent worker is read-only (Windows Recent shortcuts), so
/// Clear empties the displayed list for this session until the next refresh.
fn clear_button() -> El {
    el().key("start-recent-clear")
        .h(22.0)
        .px(6.0)
        .radius(11.0)
        .center()
        .hit()
        .role("button")
        .label_static("Clear recent files")
        .help("Clear the recent list for this session")
        .focusable(true)
        .hover(HOVER)
        .press_scale(tokens::PRESS_SCALE)
        .focus_ring(FOCUS_RING, 0.0, tokens::HAZE_ACCENT)
        .on_press(|s: &mut BarState| {
            s.recent.apply(RecentSnapshot::empty());
            if matches!(s.start_focus, Some(StartFocus::RecentFile(_))) {
                s.start_focus = None;
            }
        })
        .child(
            text(String::from("Clear"))
                .font(CARD_ACTION)
                .color(tokens::TEXT_SECONDARY),
        )
}

/// One recent file row: chip, name and its muted parent folder.
fn recent_row(
    state: &BarState,
    index: usize,
    entry: &openotch_platform::recent::RecentEntry,
    bar: &BarTokens,
) -> El {
    let focused = state.start_focus == Some(StartFocus::RecentFile(index));
    let label = format!("Open {}", entry.name);
    let mut chip = el()
        .size(RECENT_CHIP, RECENT_CHIP)
        .radius(RECENT_CHIP_RADIUS)
        .center()
        .fill(RECENT_CHIP_BOTTOM)
        .gradient(RECENT_CHIP_TOP, RECENT_CHIP_BOTTOM)
        .border(1.0, CHIP_NEUTRAL_RIM);
    match state.recent.icon(index).filter(|pixels| {
        let (width, height) = pixels.size();
        width > 0 && height > 0
    }) {
        Some(pixels) => {
            chip = chip.child(el().w_full().h_full().pixels_fit(pixels, SurfaceFit::Fit));
        }
        None => {
            chip = chip.child(icon(&icons::FILE, 13.0).color(HERO_TEXT.alpha(0.82)));
        }
    }
    let mut cell = row()
        .w_full()
        .h(RECENT_ROW_H)
        .key(format!("start-recent-file-{index}"))
        .radius(10.0)
        .px(4.0)
        .gap(6.0)
        .items_center()
        .fill(if focused {
            FOCUS_WASH
        } else {
            tokens::TRANSPARENT
        })
        .hit()
        .role("button")
        .label(label.clone())
        .help(label)
        .focusable(true)
        .hover(HOVER)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut BarState| {
            if s.activate_recent(index) {
                s.flyout.close();
                s.close_power_menu();
                s.close_account_menu();
                s.start_focus = None;
            }
        })
        .child(chip)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(0.0)
                .child(
                    text(entry.name.clone())
                        .font(RECENT_NAME)
                        .color(tokens::TEXT_PRIMARY)
                        .truncate(),
                )
                .child(
                    text(folder_label(&entry.path))
                        .font(RECENT_FOLDER)
                        .color(tokens::TEXT_SECONDARY)
                        .truncate(),
                ),
        );
    if focused {
        cell = cell.border(FOCUS_RING, tokens::HAZE_ACCENT);
    }
    cell
}

/// The muted parent folder of a recent path (PixelPerch's detail line).
pub(super) fn folder_label(path: &Path) -> String {
    path.parent()
        .and_then(Path::file_name)
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .map_or_else(|| path.display().to_string(), str::to_owned)
}

/// The four round shortcuts along the recent card's bottom edge.
fn shortcut_row(bar: &BarTokens) -> El {
    row()
        .w_full()
        .h(SHORTCUT_H)
        .key("start-shortcuts")
        .items_center()
        .justify_between()
        .px(2.0)
        .child(shortcut(
            bar,
            "start-shortcut-folder",
            "Personal folder",
            &icons::FOLDER,
            SHORTCUT_BLUE_TOP,
            SHORTCUT_BLUE_BOTTOM,
            ShellAction::PersonalFolder,
        ))
        .child(shortcut(
            bar,
            "start-shortcut-account",
            "Account settings",
            &icons::USER,
            SHORTCUT_GREEN_TOP,
            SHORTCUT_GREEN_BOTTOM,
            ShellAction::AccountSettings,
        ))
        .child(shortcut(
            bar,
            "start-shortcut-taskmgr",
            "Task Manager",
            &icons::GRID,
            SHORTCUT_PURPLE_TOP,
            SHORTCUT_PURPLE_BOTTOM,
            ShellAction::TaskManager,
        ))
        .child(shortcut(
            bar,
            "start-shortcut-openotch",
            "Openotch settings",
            &icons::SLIDERS,
            SHORTCUT_ORANGE_TOP,
            SHORTCUT_ORANGE_BOTTOM,
            ShellAction::OpenSettings,
        ))
}

/// One circular shortcut button wired to a real Windows/Openotch action.
#[allow(clippy::too_many_arguments)]
fn shortcut(
    bar: &BarTokens,
    key: &'static str,
    label: &'static str,
    glyph: &'static openotch_ui::rune::Icon,
    top: Color,
    bottom: Color,
    action: ShellAction,
) -> El {
    el().size(SHORTCUT, SHORTCUT)
        .key(key)
        .radius(SHORTCUT / 2.0)
        .fill(top)
        .gradient(top, bottom)
        .border(1.0, RIM_TOP)
        .center()
        .hit()
        .role("button")
        .label_static(label)
        .help(label)
        .focusable(true)
        .hover(HOVER)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .focus_ring(FOCUS_RING, 0.0, tokens::HAZE_ACCENT)
        .on_press(move |s: &mut BarState| request_shell(s, action.clone()))
        .child(icon(glyph, 14.0).color(GLYPH_WHITE))
}
