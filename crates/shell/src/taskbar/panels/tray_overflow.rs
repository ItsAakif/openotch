//! The tray-overflow flyout body: hidden icons, removable drives and Manage actions.
//!
//! Every theme paints the same token-driven structure: a header, the hidden-icon
//! grid (real extracted pixels or a neutral monogram plate), a removable-drive
//! list with per-drive Eject buttons, and the always-present Manage rows (Task
//! Manager, Disk Management, Safely Remove Hardware). The Manage rows stay
//! visible even when the stock icon probe or drive enumeration is unavailable,
//! so the flyout is never a dead end. The view performs no OS call; pressing a
//! target only emits a typed worker command through the bar state.

use openotch_platform::tray_overflow::{RemovableDrive, TrayIcon, TrayManageAction};
use openotch_ui::rune::{Align, El, ScrollSpec, SurfaceFit, col, el, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens, RimStyle};
use openotch_ui::tokens;

use super::super::BarState;
use super::super::tray_overflow::{TrayOverflowPhase, monogram_label};
use super::{PanelRoom, focus_ink, panel_header_styled};

/// Empty-state title copy.
const EMPTY_TITLE: &str = "No hidden tray icons";
/// Empty-state supporting copy.
const EMPTY_DETAIL: &str = "There are no hidden icons in the notification area.";
/// Loading-state title copy.
const LOADING_TITLE: &str = "Reading tray icons...";
/// Loading-state supporting copy.
const LOADING_DETAIL: &str = "Checking the Windows notification area.";
/// Unavailable-state title copy.
const UNAVAILABLE_TITLE: &str = "Tray icons are not available";
/// Fallback unavailable detail when the worker gave no reason.
const UNAVAILABLE_DETAIL: &str = "The hidden tray icons could not be read.";
/// Removable-drive section heading.
const DRIVES_TITLE: &str = "Removable drives";
/// Removable-drive loading copy.
const DRIVES_LOADING: &str = "Checking removable drives...";
/// Removable-drive empty copy.
const DRIVES_EMPTY: &str = "No removable drives detected";
/// Fallback unavailable copy for the removable-drive section.
const DRIVES_UNAVAILABLE: &str = "Removable drives are unavailable";
/// Manage section heading.
const MANAGE_TITLE: &str = "Manage";
/// Number of always-present Manage rows: two lines (two half-width, one full).
const MANAGE_ROWS: f32 = 2.0;

/// The content-driven flyout height before clamping to the runtime room.
pub(super) fn tray_overflow_height(state: &BarState, panel: &PanelTokens, room: PanelRoom) -> f32 {
    let overflow = &panel.tray_overflow;
    let rim = if matches!(panel.rim_style, RimStyle::FilledPlate) {
        panel.rim * 2.0
    } else {
        0.0
    };
    let probe = if state.tray_overflow.phase == TrayOverflowPhase::Ready
        && !state.tray_overflow.items.is_empty()
    {
        let count = state.tray_overflow.items.len() as f32;
        let columns = overflow.columns.max(1) as f32;
        let rows = (count / columns).ceil().max(1.0);
        rows * overflow.row + (rows - 1.0).max(0.0) * panel.gap
    } else {
        tokens::TRAY_OVERFLOW_STATE_H
    };
    let mut drives = tokens::TRAY_OVERFLOW_SECTION_H + panel.gap;
    drives += if state.tray_overflow.removable_phase == TrayOverflowPhase::Ready
        && !state.tray_overflow.drives.is_empty()
    {
        let count = state.tray_overflow.drives.len() as f32;
        count * tokens::TRAY_OVERFLOW_DRIVE_ROW + (count - 1.0).max(0.0) * panel.gap
    } else {
        tokens::TRAY_OVERFLOW_NOTE_H
    };
    if state.tray_overflow.drive_notice.is_some() {
        drives += panel.gap + panel.device.notice_h;
    }
    let manage = tokens::TRAY_OVERFLOW_SECTION_H
        + MANAGE_ROWS * panel.gap
        + MANAGE_ROWS * tokens::TRAY_OVERFLOW_ACTION_H;
    let mut content = probe + panel.gap + drives + panel.gap + manage;
    if state.tray_overflow.notice.is_some() {
        content += panel.device.notice_h + panel.gap;
    }
    let natural = panel.padding * 2.0 + rim + panel.header + panel.gap + content;
    // The theme token bounds the icon grid; with Manage and drive rows the
    // additive actions cap lets the flyout grow until the runtime room clamps.
    natural
        .min(
            overflow
                .max_height
                .max(tokens::TRAY_OVERFLOW_ACTIONS_MAX_HEIGHT),
        )
        .min(room.height)
}

/// The tray-overflow flyout body for one panel value.
pub(super) fn tray_overflow_panel(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let overflow = &panel.tray_overflow;
    let mut body = col().w_full().h_full().min_h(0.0).gap(panel.gap).child(
        panel_header_styled(
            bar,
            panel.header,
            panel.gap,
            overflow.title,
            overflow.header_text,
            overflow.label_text,
            None,
        )
        .key("tray-overflow-header"),
    );
    if state.tray_overflow.notice.is_some() {
        body = body.child(notice_row(state, bar, panel));
    }
    let mut content = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(panel.gap)
        .key("tray-overflow-content")
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(tokens::TRAY_OVERFLOW_SCROLL_FADE)
        .child(probe_section(state, bar, panel, overflow));
    content = content.child(manage_section(bar, panel));
    content = content.child(drives_section(state, bar, panel));
    body.child(content)
}

/// The hidden-icon probe section: grid or written loading/empty/unavailable.
fn probe_section(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    overflow: &openotch_ui::theme::TrayOverflowTokens,
) -> El {
    match &state.tray_overflow.phase {
        TrayOverflowPhase::Loading => state_block(
            bar,
            panel,
            LOADING_TITLE,
            LOADING_DETAIL,
            "tray-overflow-loading",
        ),
        TrayOverflowPhase::Unavailable(reason) => {
            let detail = reason.trim();
            let detail = if detail.is_empty() {
                UNAVAILABLE_DETAIL
            } else {
                detail
            };
            state_block(
                bar,
                panel,
                UNAVAILABLE_TITLE,
                detail,
                "tray-overflow-unavailable",
            )
        }
        TrayOverflowPhase::Ready if state.tray_overflow.items.is_empty() => {
            state_block(bar, panel, EMPTY_TITLE, EMPTY_DETAIL, "tray-overflow-empty")
        }
        TrayOverflowPhase::Ready => item_grid(state, bar, panel, overflow),
    }
}

/// A written loading, empty or unavailable block.
fn state_block(
    bar: &BarTokens,
    panel: &PanelTokens,
    title: &str,
    detail: &str,
    key: &'static str,
) -> El {
    let overflow = &panel.tray_overflow;
    col()
        .w_full()
        .h(tokens::TRAY_OVERFLOW_STATE_H)
        .min_h(0.0)
        .key(key)
        .justify_center()
        .items_center()
        .gap(tokens::BAR_LABEL_GAP)
        .role("status")
        .label(format!("{title}: {detail}"))
        .child(
            text(title.to_owned())
                .font(panel.label_text)
                .color(bar.text)
                .w_full()
                .align(Align::Center)
                .wrap(),
        )
        .child(
            text(detail.to_owned())
                .font(overflow.label_text)
                .color(bar.text_secondary)
                .w_full()
                .align(Align::Center)
                .wrap(),
        )
}

/// The invoke or Manage failure notice inside the open flyout.
fn notice_row(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let overflow = &panel.tray_overflow;
    let notice = state.tray_overflow.notice.clone().unwrap_or_default();
    row()
        .w_full()
        .h(panel.device.notice_h)
        .key("tray-overflow-notice")
        .items_center()
        .role("alert")
        .label(notice.clone())
        .help(notice.clone())
        .child(
            text(notice)
                .font(overflow.label_text)
                .color(bar.text_secondary)
                .w_full()
                .truncate(),
        )
}

/// The eject failure notice inside the removable-drive section.
fn drive_notice_row(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let overflow = &panel.tray_overflow;
    let notice = state.tray_overflow.drive_notice.clone().unwrap_or_default();
    row()
        .w_full()
        .h(panel.device.notice_h)
        .key("tray-overflow-drive-notice")
        .items_center()
        .role("alert")
        .label(notice.clone())
        .help(notice.clone())
        .child(
            text(notice)
                .font(overflow.label_text)
                .color(bar.text_secondary)
                .w_full()
                .truncate(),
        )
}

/// The grid of hidden icons; the outer body scrolls when the panel is clamped.
fn item_grid(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    overflow: &openotch_ui::theme::TrayOverflowTokens,
) -> El {
    let inner = panel.content_width(overflow.width);
    let columns = overflow.columns.max(1);
    let gaps = panel.gap * (columns.saturating_sub(1)) as f32;
    let cell_width = ((inner - gaps) / columns as f32).max(1.0);
    let mut list = col().w_full().key("tray-overflow-list").gap(panel.gap);
    for (row_index, chunk) in state.tray_overflow.items.chunks(columns).enumerate() {
        let mut line = row().w_full().gap(panel.gap).items_start();
        for (column_index, item) in chunk.iter().enumerate() {
            let index = row_index * columns + column_index;
            line = line.child(item_cell(state, bar, panel, index, item, cell_width));
        }
        for _ in chunk.len()..columns {
            line = line.child(el().w(cell_width));
        }
        list = list.child(line);
    }
    list
}

/// One target: real icon pixels or a neutral monogram plate plus its name.
fn item_cell(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    index: usize,
    item: &TrayIcon,
    cell_width: f32,
) -> El {
    let overflow = &panel.tray_overflow;
    let focused = state.tray_overflow.focus == Some(index);
    let label = item.name.clone();
    let help = item
        .tooltip
        .clone()
        .filter(|tooltip| !tooltip.trim().is_empty())
        .unwrap_or_else(|| label.clone());
    let mut plate = el()
        .size(overflow.target, overflow.target)
        .radius(overflow.plate_radius)
        .fill(overflow.plate_fill)
        .center()
        .clip_rounded(overflow.plate_radius);
    if let Some(pixels) = state.tray_overflow.icon_pixels(index) {
        plate = plate.child(
            el().size(overflow.glyph, overflow.glyph)
                .child(el().w_full().h_full().pixels_fit(pixels, SurfaceFit::Fit)),
        );
    } else {
        plate = plate.child(
            text(monogram_label(&item.name))
                .key(format!("tray-overflow-monogram-{index}"))
                .font(overflow.monogram_text)
                .color(bar.text),
        );
    }
    if focused {
        plate = plate.border(panel.focus_ring, focus_ink(bar, panel));
    }
    col()
        .w(cell_width)
        .h(overflow.row)
        .key(format!("tray-overflow-icon-{index}"))
        .gap(tokens::BAR_LABEL_GAP)
        .items_center()
        .justify_center()
        .radius(overflow.plate_radius)
        .hit()
        .role("button")
        .label(label.clone())
        .help(help)
        .focusable(true)
        .hover(panel.state_hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut BarState| {
            s.tray_overflow.focus = Some(index);
            s.tray_overflow.invoke(index);
        })
        .child(plate)
        .child(
            text(label)
                .font(overflow.label_text)
                .color(bar.text)
                .w(cell_width)
                .align(Align::Center)
                .truncate(),
        )
}

/// One section heading row.
fn section_heading(bar: &BarTokens, panel: &PanelTokens, title: &str, key: &'static str) -> El {
    row()
        .w_full()
        .h(tokens::TRAY_OVERFLOW_SECTION_H)
        .key(key)
        .items_center()
        .child(
            text(title.to_owned())
                .font(panel.tray_overflow.label_text)
                .color(bar.text_secondary)
                .truncate(),
        )
}

/// The removable-drive section: heading, drives with Eject, and honest states.
fn drives_section(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let mut section = col()
        .w_full()
        .key("tray-overflow-drives")
        .gap(panel.gap)
        .child(section_heading(
            bar,
            panel,
            DRIVES_TITLE,
            "tray-overflow-drives-title",
        ));
    match &state.tray_overflow.removable_phase {
        TrayOverflowPhase::Loading => {
            section = section.child(drive_note(
                bar,
                panel,
                String::from(DRIVES_LOADING),
                "tray-overflow-drives-loading",
            ));
        }
        TrayOverflowPhase::Unavailable(reason) => {
            let reason = reason.trim();
            let copy = if reason.is_empty() {
                String::from(DRIVES_UNAVAILABLE)
            } else {
                format!("{DRIVES_UNAVAILABLE}: {reason}")
            };
            section = section.child(drive_note(
                bar,
                panel,
                copy,
                "tray-overflow-drives-unavailable",
            ));
        }
        TrayOverflowPhase::Ready if state.tray_overflow.drives.is_empty() => {
            section = section.child(drive_note(
                bar,
                panel,
                String::from(DRIVES_EMPTY),
                "tray-overflow-drives-empty",
            ));
        }
        TrayOverflowPhase::Ready => {
            for (index, drive) in state.tray_overflow.drives.iter().enumerate() {
                section = section.child(drive_row(bar, panel, index, drive));
            }
        }
    }
    if state.tray_overflow.drive_notice.is_some() {
        section = section.child(drive_notice_row(state, bar, panel));
    }
    section
}

/// A compact written state for the removable-drive list.
fn drive_note(bar: &BarTokens, panel: &PanelTokens, copy: String, key: &'static str) -> El {
    let label = copy.clone();
    row()
        .w_full()
        .h(tokens::TRAY_OVERFLOW_NOTE_H)
        .key(key)
        .items_center()
        .role("status")
        .label(label.clone())
        .help(label)
        .child(
            text(copy)
                .font(panel.tray_overflow.label_text)
                .color(bar.text_secondary)
                .w_full()
                .truncate(),
        )
}

/// One removable drive: label and mount beside its Eject button.
fn drive_row(bar: &BarTokens, panel: &PanelTokens, index: usize, drive: &RemovableDrive) -> El {
    let quick = &panel.quick;
    let accessible = format!("Removable drive {}: {}", drive.mount, drive.label);
    row()
        .w_full()
        .h(tokens::TRAY_OVERFLOW_DRIVE_ROW)
        .key(format!("tray-overflow-drive-{index}"))
        .gap(panel.gap)
        .items_center()
        .role("group")
        .label(accessible)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(0.0)
                .justify_center()
                .child(
                    text(drive.label.clone())
                        .font(quick.tile_title_text)
                        .color(bar.text)
                        .truncate(),
                )
                .child(
                    text(drive.mount.clone())
                        .font(quick.tile_detail_text)
                        .color(bar.text_secondary)
                        .truncate(),
                ),
        )
        .child(
            row()
                .h(tokens::TRAY_OVERFLOW_EJECT_H)
                .min_w(tokens::TRAY_OVERFLOW_EJECT_W)
                .px(quick.tile_padding)
                .radius(quick.tile_radius)
                .fill(quick.tile_off_fill)
                .center()
                .hit()
                .key(format!("tray-overflow-eject-{index}"))
                .role("button")
                .label(format!("Eject {}", drive.mount))
                .help(format!("Safely eject {}", drive.mount))
                .focusable(true)
                .hover(quick.tile_hover_off)
                .hover_motion(bar.hover_motion, bar.hover_motion)
                .press_scale(tokens::PRESS_SCALE)
                .press_motion(bar.press_motion, bar.press_motion)
                .on_press(move |s: &mut BarState| {
                    let _ = s.tray_overflow.eject(index);
                })
                .child(
                    text(String::from("Eject"))
                        .font(quick.tile_title_text)
                        .color(quick.tile_off_ink),
                ),
        )
}

/// The always-present Manage section: two compact rows of honest actions.
fn manage_section(bar: &BarTokens, panel: &PanelTokens) -> El {
    col()
        .w_full()
        .key("tray-overflow-manage")
        .gap(panel.gap)
        .child(section_heading(
            bar,
            panel,
            MANAGE_TITLE,
            "tray-overflow-manage-title",
        ))
        .child(
            row()
                .w_full()
                .gap(tokens::TRAY_OVERFLOW_ACTION_GAP)
                .child(manage_row(
                    bar,
                    panel,
                    "tray-overflow-manage-taskmgr",
                    "Task Manager",
                    ManageAction::TaskManager,
                    Some(0.85),
                ))
                .child(manage_row(
                    bar,
                    panel,
                    "tray-overflow-manage-diskmgmt",
                    "Disk Management",
                    ManageAction::DiskManagement,
                    Some(1.15),
                )),
        )
        .child(manage_row(
            bar,
            panel,
            "tray-overflow-manage-safely-remove",
            "Safely Remove Hardware",
            ManageAction::SafelyRemoveHardware,
            None,
        ))
}

/// Which action one Manage row runs.
#[derive(Clone, Copy)]
enum ManageAction {
    TaskManager,
    DiskManagement,
    SafelyRemoveHardware,
}

/// One Manage action row: a weighted first-line share, or full width below.
fn manage_row(
    bar: &BarTokens,
    panel: &PanelTokens,
    key: &'static str,
    label: &'static str,
    action: ManageAction,
    grow: Option<f32>,
) -> El {
    let quick = &panel.quick;
    let mut target = row()
        .h(tokens::TRAY_OVERFLOW_ACTION_H)
        .key(key)
        .px(tokens::TRAY_OVERFLOW_ACTION_PAD)
        .gap(panel.gap)
        .items_center()
        .radius(quick.tile_radius)
        .fill(quick.tile_off_fill)
        .hit()
        .role("button")
        .label_static(label)
        .help(label)
        .focusable(true)
        .hover(quick.tile_hover_off)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut BarState| match action {
            ManageAction::TaskManager => {
                super::super::view::request_shell(s, super::super::ShellAction::TaskManager)
            }
            ManageAction::DiskManagement => {
                let _ = s
                    .tray_overflow
                    .send_manage(TrayManageAction::DiskManagement);
            }
            ManageAction::SafelyRemoveHardware => {
                let _ = s
                    .tray_overflow
                    .send_manage(TrayManageAction::SafelyRemoveHardware);
            }
        });
    target = match grow {
        Some(weight) => target.grow(weight).min_w(0.0),
        None => target.w_full(),
    };
    target.child(
        text(label.to_owned())
            .font(quick.tile_title_text)
            .color(quick.tile_off_ink)
            .truncate(),
    )
}
