//! The overflow app roster, its height planner and the bar notice banner.
//!
//! The roster is the apps that did not fit the middle island; the height and
//! row geometry read the panel list tokens, so the host only supplies the
//! display width the plate occupies.

use openotch_platform::taskbar::AppEntry;
use openotch_ui::rune::{El, col, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens};
use openotch_ui::tokens;

use super::super::BarState;
use super::super::view::{activate, app_label, entry, menu_fill};
use super::{PanelRoom, empty_note, panel_header_styled};

/// The visible and overflow app indices for one panel style.
///
/// The island themes split the roster around the middle plate width; a bar
/// whose own plan already hides apps (Nothing) lists exactly those hidden apps.
fn overflow_roster(state: &BarState, panel: &PanelTokens, middle_width: f32) -> Vec<usize> {
    if panel.overflow_bar_plan {
        super::super::view::app_plan(state).1
    } else {
        super::super::islands::island_split(state, middle_width).1
    }
}

/// The content-driven overflow height for one panel value.
pub(super) fn overflow_height(
    state: &BarState,
    panel: &PanelTokens,
    middle_width: f32,
    room: PanelRoom,
) -> f32 {
    let overflow = overflow_roster(state, panel, middle_width);
    let (visible, more) = overflow_plan(overflow.len(), panel);
    let gap = panel.list_gap;
    let pitch = panel.row + gap;
    let mut height =
        overflow_chrome(panel) + visible as f32 * pitch - if visible > 0 { gap } else { 0.0 };
    if more > 0 {
        height += panel.footer + tokens::BAR_LABEL_GAP;
    }
    height.min(panel.overflow_max_height).min(room.height)
}

/// The overflow roster's header, padding and bottom breathing room.
fn overflow_chrome(panel: &PanelTokens) -> f32 {
    panel.padding * 2.0 + panel.header + panel.gap + tokens::BAR_PANEL_OVERFLOW_BOTTOM
}

/// How many whole overflow rows fit, and how many the footer reports.
pub(crate) fn overflow_plan(count: usize, panel: &PanelTokens) -> (usize, usize) {
    let gap = panel.list_gap;
    let pitch = panel.row + gap;
    let room = (panel.overflow_max_height - overflow_chrome(panel)).max(pitch);
    let all = (room / pitch).floor().max(1.0) as usize;
    if count <= all {
        return (count, 0);
    }
    let footer = panel.footer + tokens::BAR_LABEL_GAP;
    let visible = (((room - footer) / pitch).floor().max(1.0) as usize).min(count);
    (visible, count - visible)
}

/// One app row in a list panel.
fn panel_app_row(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    index: usize,
    app: &AppEntry,
    key_prefix: &'static str,
) -> El {
    let hwnd = app.windows.first().map_or(0, |window| window.hwnd);
    let id = app.id.clone();
    // A deduplicating row uses the same honest window-title fallback as Start:
    // a window titled exactly like its app never repeats the name as a detail.
    let detail = if panel.row_dedup_detail {
        super::super::start::window_detail(app)
    } else {
        match app.windows.len() {
            0 => String::from("Not running"),
            1 => app.windows[0].title.clone(),
            count => format!("{count} windows"),
        }
    };
    let name_font = panel.row_label_text;
    let detail_font = panel.row_detail_text;
    let mut detail_column = col().grow(1.0).gap(tokens::BAR_LABEL_GAP).child(
        text(app.name.clone())
            .font(name_font)
            .color(bar.text)
            .truncate(),
    );
    detail_column = detail_column.child(
        text(detail)
            .font(detail_font)
            .color(bar.text_secondary)
            .truncate(),
    );
    row()
        .w_full()
        .h(panel.row)
        .key(format!("{key_prefix}-{index}"))
        .radius(panel.row_radius)
        .px(panel.row_padding)
        .gap(panel.gap)
        .items_center()
        .hit()
        .role("button")
        .label(app_label(app))
        .help(app_label(app))
        .focusable(true)
        .hover(panel.state_hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut BarState| activate(s, id.clone(), hwnd))
        .child(super::super::view::program_icon_sized(
            state,
            index,
            app,
            bar,
            panel.row_icon,
        ))
        .child(detail_column)
}

/// The overflow panel: the apps that did not fit the middle island.
///
/// The height planner clamps to the room; the body keeps its current rows until a
/// later slice reflows them.
pub(super) fn overflow_panel(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    middle_width: f32,
) -> El {
    let overflow = overflow_roster(state, panel, middle_width);
    let (visible, more) = overflow_plan(overflow.len(), panel);
    let mut list = col().w_full().grow(1.0).min_h(0.0).gap(panel.list_gap);
    if overflow.is_empty() {
        list = if panel.empty_note_stretched {
            list.child(empty_note(
                bar,
                panel,
                String::from("Every app is already on the dock"),
            ))
        } else {
            list.child(
                text(String::from("Every app is already on the dock"))
                    .font(panel.detail_text)
                    .color(bar.text_secondary),
            )
        };
    }
    for index in overflow.into_iter().take(visible) {
        if let Some(app) = entry(state, index) {
            list = list.child(panel_app_row(state, bar, panel, index, app, "overflow-app"));
        }
    }
    if more > 0 {
        list = list.child(
            row().w_full().h(panel.footer).items_center().child(
                text(format!("{more} more apps"))
                    .font(panel.meta_text)
                    .color(bar.text_secondary),
            ),
        );
    }
    col()
        .w_full()
        .h_full()
        .gap(panel.gap)
        .child(panel_header_styled(
            bar,
            panel.header,
            panel.gap,
            panel.more_apps_title,
            panel.overflow_title_text,
            panel.meta_text,
            None,
        ))
        .child(list)
}

/// The visible honest notice above the bar.
///
/// A mode or restore failure must be readable, not hidden in a tooltip. The
/// banner names the reason and sits above the body without becoming a target.
pub(crate) fn notice_banner(bar: &BarTokens, notice: &str) -> El {
    row()
        .key("bar-notice")
        .mb(tokens::BAR_OVERFLOW_GAP)
        .radius(tokens::BAR_OVERFLOW_RADIUS)
        .fill(menu_fill(bar))
        .border(tokens::BAR_GLASS_RIM_WIDTH, bar.rim)
        .padding(tokens::BAR_NESTED_PADDING)
        .role("alert")
        .label(notice.to_owned())
        .child(
            text(notice.to_owned())
                .font(bar.label_text)
                .color(bar.text_secondary),
        )
}
