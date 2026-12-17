//! The account menu popover above Start's footer avatar.
//!
//! The menu is an independent layer like the power menu: it reads the account
//! menu tokens, anchors above the footer avatar and paints through the shared
//! popover surface so every theme keeps its rim style. Rows dispatch through
//! the pure account-menu state machine; no row signs out.

use openotch_ui::rune::{El, col, icon, row, text};
use openotch_ui::theme::{AccountMenuTokens, BarTokens, PanelTokens};
use openotch_ui::tokens;

use super::super::super::BarState;
use super::super::super::account_menu::{
    ACCOUNT_ACTIONS, AccountAction, AccountMenuEvent, AccountMenuState, apply,
};
use super::super::super::flyout::{FlyoutKind, FlyoutState};
use super::super::super::geometry::{Rect, Size};
use super::super::super::view;
use super::super::{
    PanelHost, PopoverClip, focus_ink, panel_display, popover_surface, start_panel_rect,
};

/// The account menu element, anchored above Start's footer avatar.
pub(crate) fn account_menu(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    host: &PanelHost,
) -> Option<El> {
    let AccountMenuState::Open { focus } = state.account_menu else {
        return None;
    };
    if state.flyout.kind() != Some(FlyoutKind::Start) {
        return None;
    }
    let menu = panel.account_menu;
    let rows = ACCOUNT_ACTIONS.len() as f32;
    let height = menu.padding * 2.0 + menu.header + menu.item * rows + menu.item_gap * rows;
    let panel_rect = start_panel_rect(state, panel, host);
    let target = footer_avatar_target(panel_rect, panel);
    let safe = panel_display(host.display);
    let placed = FlyoutState::anchor_for(
        safe,
        Size {
            width: menu.width,
            height,
        },
        target,
        tokens::BAR_PANEL_ANCHOR_GAP,
    );
    let header = format!("Account: {}", state.user_name);
    let mut row_list = col().w_full().gap(menu.item_gap);
    for action in ACCOUNT_ACTIONS {
        row_list = row_list.child(action_row(bar, panel, &menu, action, focus));
    }
    let body = col()
        .w_full()
        .padding(menu.padding)
        .gap(menu.item_gap)
        .child(
            row()
                .w_full()
                .h(menu.header)
                .px(panel.padding)
                .items_center()
                .key("account-header")
                .child(
                    text(header)
                        .font(menu.header_text)
                        .color(bar.text_secondary)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                ),
        )
        .child(row_list);
    let fill = menu.surface.unwrap_or_else(|| view::menu_fill(bar));
    Some(
        popover_surface(panel, bar, fill, menu.radius, PopoverClip::Unclipped, body)
            .absolute(placed.x, placed.y)
            .w(menu.width)
            .h(height)
            .key("island-account-menu")
            .role("menu")
            .label_static("Account menu")
            .on_press(|_: &mut BarState| {}),
    )
}

/// Start footer's avatar target rectangle in display coordinates.
fn footer_avatar_target(panel_rect: Rect, panel: &PanelTokens) -> Rect {
    let footer_top = panel_rect.bottom() - panel.padding - panel.start_footer;
    let size = panel.avatar;
    Rect::new(
        panel_rect.x + panel.padding,
        footer_top + (panel.start_footer - size) / 2.0,
        size,
        size,
    )
}

/// One account action row.
fn action_row(
    bar: &BarTokens,
    panel: &PanelTokens,
    menu: &AccountMenuTokens,
    action: AccountAction,
    focus: Option<AccountAction>,
) -> El {
    let label = action.label();
    let focused = focus == Some(action);
    let mut row = row()
        .w_full()
        .h(menu.item)
        .key(action.key())
        .radius(menu.item_radius)
        .px(panel.padding)
        .gap(panel.gap)
        .items_center()
        .fill(if focused {
            panel.state_hover
        } else {
            tokens::TRANSPARENT
        })
        .hit()
        .role("button")
        .label_static(label)
        .help(label)
        .focusable(true)
        .hover(panel.state_hover)
        .press_scale(tokens::PRESS_SCALE)
        .on_press(move |s: &mut BarState| {
            apply(s, AccountMenuEvent::Press(action));
        })
        .child(icon(action.glyph(), menu.glyph).color(bar.text))
        .child(
            text(String::from(label))
                .font(menu.text)
                .color(bar.text)
                .truncate(),
        );
    if focused {
        row = row.border(panel.focus_ring, focus_ink(bar, panel));
    }
    row
}
