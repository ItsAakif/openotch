//! Haze Start: the PixelPerch-style bento Start panel.
//!
//! Layout, radii and colour values follow PixelPerch's MIT-licensed Start
//! (Rover1218; `src/taskbar/launcher/{layout,draw,scenery,apps}.rs` and
//! `docs/pictures/start.png`), adapted to Openotch's Haze sheet: a
//! neutral charcoal glass body holding a hero clock card, a now-playing card, the
//! pinned grid with "Recently added", the recent card with its shortcut row
//! and the footer bar with avatar, search pill, gear and power.
//!
//! Every colour and size below is a documented local token: the shared `ui`
//! tokens are frozen by a parallel slice, so the Haze Start palette and
//! geometry live beside the view they serve. Values carry their straight sRGB
//! source in comments, converted to linear sRGB for Rune like `openotch_ui::tokens`.
//!
//! Real data only: pins resolve through `super::plan::resolve_start_pins`,
//! "Recently added" reads the catalog's new entries, Recent reads
//! `state.recent`, and the now-playing card reads `state.tray.media`; each
//! missing source draws an honest empty or unavailable state.

mod cards;
mod footer;
mod palette;
mod shade;
mod tiles;

use openotch_ui::rune::{El, col, row};
use openotch_ui::theme::{BarTokens, PanelTokens};

use cards::{hero, now_playing};
use footer::{all_card, footer, results_card};
pub(super) use palette::GRID_COLUMNS;
use palette::*;
use tiles::{pinned_card, recent_card, recent_reason, recently_added_indices};

use super::super::model::AppHit;
use super::super::panels::PanelRoom;
use super::super::{BarState, StartFocus, StartFooter, StartPage};
use super::plan::resolve_start_pins;

/// The Haze Start panel body for the current page and query.
pub(super) fn start_panel(state: &BarState, bar: &BarTokens, room: PanelRoom) -> El {
    let panel = state.tokens().panel();
    let width = panel.start_width.min(room.width);
    let height = panel_height(state, &panel, room);
    let body_h = (height - panel.padding * 2.0).max(0.0);
    let body_w = (width - panel.padding * 2.0).max(0.0);
    let query = state.search_text.trim();
    let content = if !query.is_empty() {
        let card_h = (body_h - panel.start_footer - GAP).max(0.0);
        col()
            .w_full()
            .h(body_h)
            .gap(GAP)
            .child(results_card(state, bar, &panel, body_w, card_h))
            .child(footer(state, bar, &panel, room))
    } else if state.start_page == StartPage::All {
        let card_h = (body_h - panel.start_footer - GAP).max(0.0);
        col()
            .w_full()
            .h(body_h)
            .gap(GAP)
            .child(all_card(state, bar, &panel, card_h))
            .child(footer(state, bar, &panel, room))
    } else {
        home(state, bar, &panel, room, body_w, body_h)
    };
    let recipe = openotch_ui::glass::haze::glass();
    let mut sheet = openotch_ui::glass::glass_surface(
        col().key("start-haze-body").w_full().h_full().gap(0.0),
        &recipe,
        state.native_glass_available(),
        state.fixture_glass(),
    )
    .radius(panel.radius);
    if panel.crown {
        sheet = sheet.box_shadow(openotch_ui::tokens::PANEL_CROWN_LIGHT);
    }
    let mut root = sheet
        .child(openotch_ui::glass::sheen(panel.radius, recipe.sheen))
        .child(
            col()
                .w_full()
                .h_full()
                .padding(panel.padding)
                .gap(0.0)
                .child(content),
        );
    if let Some(confirm) = state.search.confirm_uninstall.as_ref() {
        root = root.child(crate::search::confirm_overlay(state, bar, &panel, confirm));
    }
    root
}

/// The whole Haze Start panel height for the current page and query.
pub(super) fn panel_height(state: &BarState, panel: &PanelTokens, room: PanelRoom) -> f32 {
    let query = state.search_text.trim();
    if query.is_empty() && state.start_page == StartPage::Home {
        return HOME_HEIGHT.min(room.height).max(0.0);
    }
    let max_h = room.height.max(panel.start_min_height);
    let body = if !query.is_empty() {
        let card_w =
            (panel.start_width.min(room.width) - panel.padding * 2.0 - CARD_PAD * 2.0).max(0.0);
        crate::search::body_height(state, panel, card_w)
    } else {
        ALL_HEADING_H + super::all::all_apps_height(state, panel)
    };
    let total = panel.padding * 2.0 + panel.start_footer + GAP + CARD_PAD * 2.0 + body;
    total.clamp(panel.start_min_height.min(max_h), max_h)
}

/// The selectable items on the Haze Home page for arrow-key focus.
pub(super) fn home_focus_items(state: &BarState) -> Vec<StartFocus> {
    let pinned = resolve_start_pins(state);
    let mut items: Vec<StartFocus> = (0..pinned.len()).map(StartFocus::Pinned).collect();
    for index in recently_added_indices(state, &pinned) {
        items.push(StartFocus::Hit(AppHit::Catalog(index)));
    }
    if recent_reason(state).is_none() {
        for index in 0..state.recent.snapshot.entries.len() {
            items.push(StartFocus::RecentFile(index));
        }
    }
    items.push(StartFocus::Footer(StartFooter::User));
    items.push(StartFocus::Footer(StartFooter::Gear));
    items.push(StartFocus::Footer(StartFooter::Power));
    items
}

/// The Haze Home body: top cards, pinned/recent cards and the footer bar.
fn home(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    room: PanelRoom,
    body_w: f32,
    body_h: f32,
) -> El {
    let footer_h = panel.start_footer;
    let middle_h = (body_h - TOP_ROW_H - GAP * 2.0 - footer_h).max(0.0);
    let hero_w = (body_w - GAP - NOW_W).max(80.0);
    col()
        .w_full()
        .h(body_h)
        .gap(GAP)
        .child(
            row()
                .w_full()
                .h(TOP_ROW_H)
                .gap(GAP)
                .child(hero(state, hero_w))
                .child(now_playing(state, bar)),
        )
        .child(
            row()
                .w_full()
                .h(middle_h)
                .gap(GAP)
                .child(pinned_card(
                    state,
                    bar,
                    panel,
                    (body_w - GAP - RECENT_W).max(0.0),
                    middle_h,
                ))
                .child(recent_card(state, bar, middle_h)),
        )
        .child(footer(state, bar, panel, room))
}

/// The greeting for the stored clock hour (PixelPerch `draw::hello`).
fn greeting(hour: Option<u32>) -> &'static str {
    match hour {
        Some(5..=11) => "Good morning",
        Some(12..=16) => "Good afternoon",
        Some(_) => "Good evening",
        None => "Hello",
    }
}

/// The stored hour of day from the packed `clock_hhmm`, if known.
fn stored_hour(state: &BarState) -> Option<u32> {
    (state.clock_hhmm != u16::MAX).then(|| u32::from(state.clock_hhmm >> 8) % 24)
}

/// The greeting line with the user's first name (PixelPerch `first_name`).
fn greeting_line(state: &BarState) -> String {
    let salutation = greeting(stored_hour(state));
    let first = state.user_name.split_whitespace().next().unwrap_or("");
    if first.is_empty() {
        String::from(salutation)
    } else {
        format!("{salutation}, {first}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    use super::shade::{hsv_to_rgb, rgb_to_hsv, shade_of_rgba};
    use super::tiles::folder_label;

    #[test]
    fn greeting_follows_the_stored_hour_and_first_name() {
        assert_eq!(greeting(Some(5)), "Good morning");
        assert_eq!(greeting(Some(11)), "Good morning");
        assert_eq!(greeting(Some(12)), "Good afternoon");
        assert_eq!(greeting(Some(16)), "Good afternoon");
        assert_eq!(greeting(Some(17)), "Good evening");
        assert_eq!(greeting(Some(23)), "Good evening");
        assert_eq!(greeting(Some(2)), "Good evening");
        assert_eq!(greeting(None), "Hello");
        let mut state = BarState {
            clock_hhmm: (21 << 8) | 27,
            user_name: String::from("Ada Lovelace"),
            ..BarState::default()
        };
        assert_eq!(greeting_line(&state), "Good evening, Ada");
        state.clock_hhmm = u16::MAX;
        state.user_name = String::from("   ");
        assert_eq!(greeting_line(&state), "Hello");
    }

    #[test]
    fn folder_label_names_the_parent_folder() {
        assert_eq!(
            folder_label(Path::new(r"C:\Openotch\Documents\Project plan.docx")),
            "Documents"
        );
        assert_eq!(folder_label(Path::new(r"Budget.xlsx")), "Budget.xlsx");
    }

    #[test]
    fn shade_of_rgba_keeps_colour_and_ignores_grey_or_clear_pixels() {
        let clear = [0u8; 4 * 16];
        assert!(shade_of_rgba(&clear, 8, 2).is_none());
        let grey = [120u8, 120, 120, 255].repeat(16);
        assert!(shade_of_rgba(&grey, 8, 2).is_none());
        let red = [220u8, 30, 30, 255].repeat(16);
        let shade = shade_of_rgba(&red, 8, 2).expect("red icon has a shade");
        assert!(
            shade.r > shade.g && shade.r > shade.b && shade.r > 0.6,
            "shade {shade:?} stays red"
        );
    }

    #[test]
    fn hsv_round_trips_primary_colours() {
        for (rgb, hue) in [
            ((1.0, 0.0, 0.0), 0.0),
            ((0.0, 1.0, 0.0), 120.0),
            ((0.0, 0.0, 1.0), 240.0),
        ] {
            let (h, s, v) = rgb_to_hsv(rgb.0, rgb.1, rgb.2);
            assert!((h - hue).abs() < 1e-3, "{hue}");
            let back = hsv_to_rgb(h, s, v);
            assert!(
                (back.0 - rgb.0).abs() < 1e-4
                    && (back.1 - rgb.1).abs() < 1e-4
                    && (back.2 - rgb.2).abs() < 1e-4
            );
        }
    }
}
