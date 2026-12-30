//! Haze Start footer bar, All apps card and search card.
//!
//! The footer geometry matches the shared power and account popover anchors: a
//! 48 pt row with the avatar at the leading edge and the power target at the
//! trailing edge. The search pill and cards follow PixelPerch's MIT-licensed
//! Start (`docs/pictures/start.png`).

use openotch_ui::rune::{Align, El, KeyEvent, Tx, col, el, icon, row, text, text_input};
use openotch_ui::theme::{BarTokens, PanelTokens};
use openotch_ui::{icons, tokens};

use super::palette::*;
use super::tiles::glass_card;
use crate::taskbar::account_menu::{self, AccountMenuEvent, AccountMenuState};
use crate::taskbar::panels::PanelRoom;
use crate::taskbar::view::request_shell;
use crate::taskbar::{BarState, ShellAction, StartFocus, StartFooter, StartPage};

/// The footer bar: avatar, search pill, Windows Settings gear and power.
pub(super) fn footer(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    room: PanelRoom,
) -> El {
    row()
        .w_full()
        .h(panel.start_footer)
        .key("start-footer")
        .items_center()
        .gap(GAP)
        .child(avatar_target(state, bar, panel))
        .child(search_pill(state, bar, panel, room))
        .child(round_target(state, bar, panel, RoundKind::Gear))
        .child(round_target(state, bar, panel, RoundKind::Power))
}

/// The footer avatar: the user's initial on the live accent disc, opening the account menu.
fn avatar_target(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let size = panel.avatar;
    let focused = state.start_focus == Some(StartFocus::Footer(StartFooter::User));
    let content = match super::super::user_initial(&state.user_name) {
        Some(letter) => text(letter.to_string())
            .font(AVATAR_INITIAL)
            .color(tokens::PILL_INK)
            .align(Align::Center),
        None => icon(&icons::USER, 14.0).color(tokens::PILL_INK),
    };
    let label = format!("Account: {}", state.user_name);
    let mut target = el()
        .size(size, size)
        .key("start-avatar")
        .radius(size / 2.0)
        .fill(bar.accent)
        .gradient(tokens::lighten(bar.accent, 0.10), bar.accent)
        .border(1.0, RIM_TOP)
        .center()
        .hit()
        .role("button")
        .label(label)
        .help("Account menu")
        .focusable(true)
        .hover(HOVER)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .focus_ring(FOCUS_RING, 0.0, bar.accent)
        .on_press(|s: &mut BarState| {
            let event = if matches!(s.account_menu, AccountMenuState::Closed) {
                AccountMenuEvent::Open
            } else {
                AccountMenuEvent::Close
            };
            account_menu::apply(s, event);
        })
        .child(content);
    if focused {
        target = target.border(FOCUS_RING, bar.accent);
    }
    target
}

/// Which round footer target `round_target` builds.
#[derive(Clone, Copy, PartialEq, Eq)]
enum RoundKind {
    /// Windows Settings gear.
    Gear,
    /// Shared power menu.
    Power,
}

/// The 28 pt round gear and power targets, anchored where the menus expect.
fn round_target(state: &BarState, bar: &BarTokens, panel: &PanelTokens, kind: RoundKind) -> El {
    let size = panel.footer_target;
    let (key, focus, label, help, glyph) = match kind {
        RoundKind::Gear => (
            "start-gear",
            Some(StartFocus::Footer(StartFooter::Gear)),
            "Settings",
            "Open Windows Settings",
            &icons::GEAR,
        ),
        RoundKind::Power => (
            "start-power",
            Some(StartFocus::Footer(StartFooter::Power)),
            "Power",
            "Power menu",
            &icons::POWER,
        ),
    };
    let focused = state.start_focus == focus;
    let open_power = matches!(
        state.power_menu,
        super::super::super::power_menu::PowerMenuState::Open { .. }
    );
    let ink = if kind == RoundKind::Power && open_power {
        bar.accent
    } else {
        HERO_TEXT.alpha(0.88)
    };
    let mut target = el()
        .size(size, size)
        .key(key)
        .radius(size / 2.0)
        .fill(CHIP_NEUTRAL_BOTTOM)
        .gradient(CHIP_NEUTRAL_TOP, CHIP_NEUTRAL_BOTTOM)
        .border(1.0, RIM_TOP)
        .center()
        .hit()
        .role("button")
        .label_static(label)
        .help(help)
        .focusable(true)
        .hover(HOVER)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .focus_ring(FOCUS_RING, 0.0, bar.accent)
        .child(icon(glyph, 16.0).color(ink));
    target = match kind {
        RoundKind::Gear => target.on_press(|s: &mut BarState| {
            request_shell(s, ShellAction::WindowsSettings);
        }),
        RoundKind::Power => target.on_press(|s: &mut BarState| {
            let event = if matches!(
                s.power_menu,
                super::super::super::power_menu::PowerMenuState::Closed
            ) {
                super::super::super::power_menu::PowerMenuEvent::Open
            } else {
                super::super::super::power_menu::PowerMenuEvent::Close
            };
            super::super::super::power_menu::apply(s, event);
        }),
    };
    if focused {
        target = target.border(FOCUS_RING, bar.accent);
    }
    target
}

/// The real single-line search field inside the footer pill.
fn search_pill(state: &BarState, _bar: &BarTokens, _panel: &PanelTokens, room: PanelRoom) -> El {
    let recipe = openotch_ui::glass::haze::glass();
    let pill = openotch_ui::glass::glass_surface(
        row()
            .key("start-search-row")
            .grow(1.0)
            .min_w(0.0)
            .h(SEARCH_PILL_H)
            .px(12.0)
            .gap(8.0)
            .items_center(),
        &recipe,
        state.native_glass_available(),
        state.fixture_glass(),
    )
    .radius(SEARCH_PILL_H / 2.0)
    .clip_rounded(SEARCH_PILL_H / 2.0)
    .child(openotch_ui::glass::sheen(SEARCH_PILL_H / 2.0, recipe.sheen))
    .child(icon(&icons::SEARCH, 15.0).color(WHITE_SOFT));
    pill.child(
        text_input(&state.panel_search_edit, FOOTER_FIELD)
            .key("start-search-field")
            .grow(1.0)
            .min_w(0.0)
            .single_line()
            .placeholder("Search", WHITE_SOFT)
            .label_static("Search apps")
            .autofocus()
            .on_edit(|s: &mut BarState| &mut s.panel_search_edit)
            .on_input_change(|s: &mut BarState, _tx| {
                let text = s.panel_search_edit.text.clone();
                s.search_text = text.clone();
                s.search_edit.replace_text(text.clone());
                s.start_focus = None;
                s.apply_search_event(crate::search::SearchUiEvent::EditQuery(text));
            })
            .on_input_key(move |s: &mut BarState, event: &KeyEvent, tx: &mut Tx| {
                if s.search.confirm_uninstall.is_some() {
                    if let Some(ui_event) = crate::search::confirm_event(event, &s.search) {
                        s.apply_search_event(ui_event);
                    }
                    return true;
                }
                if !s.search_text.trim().is_empty() {
                    super::super::super::input::search_key(s, event, tx)
                } else {
                    super::super::start_key(s, event, tx, room)
                }
            })
            .on_submit(move |s: &mut BarState, _tx| {
                if !s.search_text.trim().is_empty() {
                    s.apply_search_event(crate::search::SearchUiEvent::Activate);
                } else {
                    super::super::activate_focused(s, room);
                }
            }),
    )
}

/// The All apps card: the kept heading row with Back and the merged list.
pub(super) fn all_card(state: &BarState, bar: &BarTokens, panel: &PanelTokens, height: f32) -> El {
    let back = el()
        .size(panel.back_width, panel.back_height)
        .key("start-back")
        .radius(panel.back_height / 2.0)
        .fill(panel.field_fill)
        .center()
        .hit()
        .role("button")
        .label_static("Back to Start")
        .help("Back to Start")
        .focusable(true)
        .hover(panel.state_hover)
        .press_scale(tokens::PRESS_SCALE)
        .on_press(|s: &mut BarState| {
            s.start_page = StartPage::Home;
            s.start_focus = None;
            s.close_power_menu();
            s.close_account_menu();
        })
        .child(
            text(String::from("Back"))
                .font(panel.meta_text)
                .color(bar.text),
        );
    glass_card("start-all-card", 0.0, height)
        .padding(CARD_PAD)
        .gap(4.0)
        .child(
            row()
                .w_full()
                .h(ALL_HEADING_H)
                .items_center()
                .gap(panel.gap)
                .child(
                    text(String::from(panel.all_apps_title))
                        .font(panel.start_title_text)
                        .color(tokens::TEXT_PRIMARY)
                        .grow(1.0),
                )
                .child(back),
        )
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(super::super::all::all_apps(state, bar, panel)),
        )
}

/// The Start search card wrapping the shared search body.
pub(super) fn results_card(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    width: f32,
    height: f32,
) -> El {
    glass_card("start-search-card", width, height)
        .padding(CARD_PAD)
        .child(crate::search::search_body(
            state,
            bar,
            panel,
            (width - CARD_PAD * 2.0).max(0.0),
        ))
}
