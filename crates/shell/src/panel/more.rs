//! The More drawer: shipped tool tiles above the honest planned set.

use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{El, Icon, col, icon, row, text};
use openotch_ui::{components, icons, tokens};

use crate::notch::{NotchState, PanelTab};

use super::footer_hint;

/// The More drawer: a 3 x 3 grid of tool tiles filling the content band.
///
/// Rows 1-2 are shipped, pressable tools; row 3 is the honest planned set. The
/// grid uses fixed 40 pt rows and 10 pt gaps, so three rows plus two gaps total
/// 140 pt inside the 142 pt band above the 18 pt footer hint.
pub(super) fn panel(state: &NotchState) -> El {
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::PANEL_GAP)
        .child(more_tool_row(
            state,
            &[
                ("more-timer", &icons::TIMER, "Timer", PanelTab::Timer),
                (
                    "more-clipboard",
                    &icons::CLIPBOARD,
                    "Clipboard",
                    PanelTab::Clipboard,
                ),
                ("more-media", &icons::MUSIC, "Media", PanelTab::Media),
            ],
        ))
        .child(more_tool_row(
            state,
            &[
                ("more-system", &icons::ACTIVITY, "System", PanelTab::System),
                (
                    "more-controls",
                    &icons::SLIDERS,
                    "Controls",
                    PanelTab::Controls,
                ),
                (
                    "more-calculator",
                    &icons::CALCULATOR,
                    "Calculator",
                    PanelTab::Calculator,
                ),
            ],
        ))
        .child(more_planned_row(state))
}

/// One row of three pressable More tiles.
fn more_tool_row(
    state: &NotchState,
    tiles: &[(&'static str, &'static Icon, &'static str, PanelTab)],
) -> El {
    let mut row = row()
        .w_full()
        .h(tokens::MORE_TILE_HEIGHT)
        .gap(tokens::PANEL_GAP);
    for &(key, glyph, label, tab) in tiles {
        row = row.child(more_tile(state, key, glyph, label, tab));
    }
    row
}

/// One shipped tool tile: an 18 pt glyph and a 13/600 label, pressed to switch.
fn more_tile(
    state: &NotchState,
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
    tab: PanelTab,
) -> El {
    components::tile(state.surface.hover())
        .key(key)
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .padding(tokens::CONTROL_TILE_PADDING)
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .role("button")
        .label_static(label)
        .focusable(true)
        .on_press(move |s: &mut NotchState| s.panel = tab)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(
            row()
                .w_full()
                .h_full()
                .gap(tokens::CHIP_LABEL_GAP)
                .items_center()
                .child(icon(glyph, tokens::MORE_TILE_GLYPH).color(tokens::TEXT_PRIMARY))
                .child(
                    text(label)
                        .font(tokens::MORE_TILE_LABEL_TEXT)
                        .color(tokens::TEXT_PRIMARY)
                        .truncate(),
                ),
        )
}

/// The planned row: Files, Calendar and Notifications, muted and inert.
fn more_planned_row(state: &NotchState) -> El {
    let mut row = row()
        .w_full()
        .h(tokens::MORE_TILE_HEIGHT)
        .gap(tokens::PANEL_GAP);
    for (key, glyph, label, reason) in [
        (
            "more-files",
            &icons::FILES,
            "Files",
            "Storage port not built",
        ),
        (
            "more-calendar",
            &icons::CALENDAR,
            "Calendar",
            "Calendar port not built",
        ),
        (
            "more-notifications",
            &icons::NOTIFICATIONS,
            "Notifications",
            "Session port not built",
        ),
    ] {
        row = row.child(more_unavailable_tile(state, key, glyph, label, reason));
    }
    row
}

/// One planned tool tile: muted, not focusable, and a press does nothing.
fn more_unavailable_tile(
    state: &NotchState,
    key: &'static str,
    glyph: &'static Icon,
    label: &'static str,
    reason: &'static str,
) -> El {
    components::tile(state.surface.raised())
        .key(key)
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .padding(tokens::MORE_TILE_PADDING)
        // Consume the press so a muted tile never bubbles to the notch pin,
        // while it keeps its non-button role and stays out of the tab order.
        .on_background_press(|_s: &mut NotchState| {})
        .child(
            col()
                .w_full()
                .h_full()
                .justify_center()
                .gap(tokens::TAB_DOT_GAP)
                .child(
                    row()
                        .gap(tokens::CHIP_LABEL_GAP)
                        .items_center()
                        .child(icon(glyph, tokens::MORE_TILE_GLYPH).color(tokens::TEXT_FAINT))
                        .child(
                            text(label)
                                .font(tokens::MORE_TILE_LABEL_TEXT)
                                .color(tokens::TEXT_FAINT)
                                .truncate(),
                        ),
                )
                .child(
                    text(reason)
                        .font(tokens::MORE_TILE_REASON_TEXT)
                        .color(tokens::TEXT_FAINT)
                        .truncate(),
                ),
        )
}

/// The More footer hint: the drawer name on the left, the honest tool count on
/// the right.
pub(super) fn footer() -> El {
    footer_hint()
        .child(
            text("Tools")
                .font(tokens::STATUS_TEXT)
                .color(tokens::TEXT_SECONDARY),
        )
        .child(
            text("6 available · 3 planned")
                .font(tokens::STATUS_TEXT)
                .color(tokens::TEXT_FAINT),
        )
}
