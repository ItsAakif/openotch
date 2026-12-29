//! The Shelf tab: real dropped files, the drop target, the disabled phone
//! handoff and the clipboard history section.
//!
//! Dropping files reads each existing file's name and size once, keeps at most
//! [`MAX_SHELF_FILES`] paths and never moves or copies the file itself. Rows
//! open through Rune's `open_path`, reveal in Explorer through `reveal_path`,
//! drag out through Rune's `drag_out` (files carried as `CF_HDROP` for
//! Explorer and other apps) and can be removed one by one. The `Send to phone`
//! pill stays visibly disabled with its honest reason because this build has
//! no phone handoff. The clipboard history shares the same bounded scroll
//! region so the separate Clipboard rail tab is gone; both sections stay
//! reachable in one page.

use std::path::{Path, PathBuf};

use openotch_ui::rune::tok::{motion, type_};
use openotch_ui::rune::{DragItem, El, col, el, icon, row, text};
use openotch_ui::{components, icons_ios, icons_material, tokens};

use crate::notch::{NotchState, ShelfSection};

use super::{clipboard, footer_hint, themed_glyph};

/// Most files the Shelf keeps at once.
pub const MAX_SHELF_FILES: usize = 64;

/// Read one dropped path's file name and size, or reject missing paths and
/// directories.
///
/// This is the single bounded metadata read performed when files are dropped
/// or restored, never in the frame loop.
#[must_use]
pub fn inspect_file(path: &Path) -> Option<(PathBuf, String, u64)> {
    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file() {
        return None;
    }
    let name = path.file_name()?.to_string_lossy().into_owned();
    if name.is_empty() {
        return None;
    }
    Some((path.to_path_buf(), name, metadata.len()))
}

/// Format a byte count for a Shelf row, e.g. `12.4 KB` or `3.0 MB`.
#[must_use]
pub fn format_file_size(bytes: u64) -> String {
    const KIB: u64 = 1024;
    const MIB: u64 = KIB * 1024;
    const GIB: u64 = MIB * 1024;
    if bytes < KIB {
        return format!("{bytes} B");
    }
    let (value, unit) = if bytes < MIB {
        (bytes as f64 / KIB as f64, "KB")
    } else if bytes < GIB {
        (bytes as f64 / MIB as f64, "MB")
    } else {
        (bytes as f64 / GIB as f64, "GB")
    };
    format!("{value:.1} {unit}")
}

/// The file name shown on a row, falling back to the full path.
#[must_use]
pub(super) fn display_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

/// Number of pages needed for `files` Shelf files in the tile layout.
#[must_use]
pub(crate) fn tile_page_count(files: usize) -> usize {
    files.div_ceil(tokens::SHELF_TILES_PER_PAGE).max(1)
}

/// Clamp `page` to the last valid tile page for `files` files.
#[must_use]
pub(crate) fn clamp_shelf_page(page: usize, files: usize) -> usize {
    page.min(tile_page_count(files) - 1)
}

/// The file index range shown on `page` for `files` files.
#[must_use]
pub(crate) fn tile_page_range(page: usize, files: usize) -> std::ops::Range<usize> {
    let page = clamp_shelf_page(page, files);
    let start = page * tokens::SHELF_TILES_PER_PAGE;
    let end = (start + tokens::SHELF_TILES_PER_PAGE).min(files);
    debug_assert_eq!(tile_page_for_index(start), page);
    start..end
}

/// The tile page that contains the file at `index`.
#[must_use]
pub(crate) fn tile_page_for_index(index: usize) -> usize {
    index / tokens::SHELF_TILES_PER_PAGE
}

/// Upper-case extension badge text for a file path, or `FILE` when absent.
fn file_badge(path: &Path) -> String {
    let Some(ext) = path.extension().and_then(|ext| ext.to_str()) else {
        return String::from("FILE");
    };
    let badge: String = ext
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .take(4)
        .map(|ch| ch.to_ascii_uppercase())
        .collect();
    if badge.is_empty() {
        String::from("FILE")
    } else {
        badge
    }
}

/// Whether a file path looks like an image by extension.
fn is_image_path(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|ext| ext.to_str()) else {
        return false;
    };
    [
        "png", "jpg", "jpeg", "gif", "bmp", "webp", "svg", "tif", "tiff", "ico",
    ]
    .iter()
    .any(|candidate| ext.eq_ignore_ascii_case(candidate))
}

/// Attach the Rune file-drop contract and native hit region to a Shelf surface.
///
/// Only existing files are accepted by the drop handler; `accepts_drag` lets
/// any non-empty drag reach it so the drop hover can highlight the zone and an
/// unsupported drop is rejected silently by the file inspection. `.hit()`
/// publishes the drop surface as an overlay input region, and each zone's
/// resting fill carries at least `1/255` alpha ([`tokens::HIT_TARGET_FILL`])
/// so the Windows layered window is hit over the whole drop interior while the
/// Shelf's Files section is showing.
pub(super) fn drop_target(zone: El) -> El {
    zone.hit()
        .accepts_drag(|_: &NotchState, paths| !paths.is_empty())
        .on_drop_files(|state: &mut NotchState, files, _tx| {
            state.shelf_hover = false;
            // The added count is not shown; the list and dirty flag carry the result.
            let _ = state.add_shelf_files(files);
        })
        .on_drop_hover(|state: &mut NotchState, over, _tx| {
            state.shelf_hover = over;
        })
}

/// The Shelf tab: the Files/Clipboard segment row above the active section,
/// both inside the shared bounded scroll region. Files is the default section
/// so the drop target is always one press away.
pub(super) fn panel(state: &NotchState) -> El {
    let palette = state.palette();
    let body = match state.shelf_section {
        ShelfSection::Files => files_section(state),
        ShelfSection::Clipboard => clipboard::panel(state),
    };
    col()
        .key("shelf-panel")
        .w_full()
        .gap(if palette.no_border {
            tokens::MATERIAL_PANEL_GAP
        } else {
            tokens::CARD_GAP
        })
        .child(section_row(state))
        .child(body)
}

/// The shared Files/Clipboard segment row inside the Shelf tab.
///
/// Every theme draws the same two neutral chips: the active section uses the
/// palette's selected fill (raised for themes whose selection is transparent),
/// the idle section a plain raised chip. Both chips are keyboard focusable.
pub(super) fn section_row(state: &NotchState) -> El {
    let palette = state.palette();
    let height = if palette.no_border {
        tokens::MATERIAL_CHIP_HEIGHT
    } else {
        tokens::CHIP_LABEL_HEIGHT
    };
    let radius = if palette.no_border {
        height / 2.0
    } else {
        palette.chip_radius
    };
    let chip = |key: &'static str, label: &'static str, section: ShelfSection, selected: bool| {
        let (fill, color) = if selected {
            if palette.selected == tokens::TRANSPARENT {
                (palette.hover, palette.outline)
            } else {
                (palette.selected, palette.on_selected)
            }
        } else if palette.selected == tokens::TRANSPARENT {
            (tokens::TRANSPARENT, palette.outline_secondary)
        } else {
            (palette.hover, palette.outline_secondary)
        };
        el().key(key)
            .min_h(height)
            .px(tokens::CONTROL_PADDING)
            .radius(radius)
            .fill(fill)
            .hover(tokens::TILE_HOVER)
            .hover_motion(motion::SNAPPY, motion::SNAPPY)
            .center()
            .role("button")
            .label_static(label)
            .checked(selected)
            .focusable(true)
            .on_press(move |state: &mut NotchState| state.shelf_section = section)
            .press_motion(motion::SNAPPY, motion::SNAPPY)
            .press_scale(tokens::PRESS_SCALE)
            .child(text(label).font(tokens::PILL_TEXT).color(color))
    };
    let mut sections = row()
        .key("shelf-sections")
        .w_full()
        .gap(tokens::CHIP_LABEL_GAP)
        .items_center()
        .child(chip(
            "shelf-section-files",
            "Files",
            ShelfSection::Files,
            state.shelf_section == ShelfSection::Files,
        ))
        .child(chip(
            "shelf-section-clipboard",
            "Clipboard",
            ShelfSection::Clipboard,
            state.shelf_section == ShelfSection::Clipboard,
        ));
    if state.shelf_section == ShelfSection::Files
        && state.extras.shelf_tiles
        && !state.shelf_files.is_empty()
    {
        sections = sections.child(el().grow(1.0));
        let pages = tile_page_count(state.shelf_files.len());
        if pages > 1 {
            sections = sections.child(pager_row(state, pages));
        }
        sections = sections.child(clear_button(state));
    }
    sections
}

/// The tile pager: previous/next chevrons around the page dots. Only rendered
/// when the files span more than one page.
fn pager_row(state: &NotchState, pages: usize) -> El {
    let palette = state.palette();
    let current = clamp_shelf_page(state.shelf_page, state.shelf_files.len());
    let mut dots = row()
        .key("shelf-page-dots")
        .gap(tokens::SHELF_PAGER_DOT_GAP)
        .items_center();
    for page in 0..pages {
        let active = page == current;
        dots = dots.child(
            el().key(format!("shelf-page-dot-{page}"))
                .size(tokens::SHELF_PAGER_DOT_SIZE, tokens::SHELF_PAGER_DOT_SIZE)
                .radius(tokens::SHELF_PAGER_DOT_SIZE / 2.0)
                .fill(if active {
                    palette.accent
                } else {
                    palette.outline_faint.alpha(0.45)
                }),
        );
    }
    row()
        .key("shelf-pager")
        .gap(tokens::SHELF_PAGER_DOT_GAP)
        .items_center()
        .child(pager_button(state, "shelf-page-prev", true, current == 0))
        .child(dots)
        .child(pager_button(
            state,
            "shelf-page-next",
            false,
            current + 1 >= pages,
        ))
}

/// One 28 pt pager chevron; disabled at the first and last page.
fn pager_button(state: &NotchState, key: &'static str, previous: bool, disabled: bool) -> El {
    let palette = state.palette();
    let glyph = if previous {
        themed_glyph(
            state,
            &icons_material::CHEVRON_LEFT,
            &icons_ios::CHEVRON_LEFT_ICON,
        )
    } else {
        themed_glyph(
            state,
            &icons_material::CHEVRON_RIGHT,
            &icons_ios::CHEVRON_RIGHT_ICON,
        )
    };
    let ink = if disabled {
        palette.outline_faint
    } else {
        palette.outline_secondary
    };
    el().key(key)
        .size(
            tokens::SHELF_PAGER_BUTTON_SIZE,
            tokens::SHELF_PAGER_BUTTON_SIZE,
        )
        .radius(tokens::SHELF_PAGER_BUTTON_SIZE / 2.0)
        .fill(palette.hover)
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
        .role("button")
        .label_static(if previous {
            "Previous page"
        } else {
            "Next page"
        })
        .focusable(!disabled)
        .disabled(disabled)
        .on_press(move |s: &mut NotchState| {
            let files = s.shelf_files.len();
            s.shelf_page = if previous {
                clamp_shelf_page(s.shelf_page.saturating_sub(1), files)
            } else {
                clamp_shelf_page(s.shelf_page.saturating_add(1), files)
            };
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(icon(glyph, tokens::CHIP_LABEL_GLYPH).color(ink))
}

/// The dropped-file section: its title and honest handoff above the compact
/// drop zone or the bounded file list.
fn files_section(state: &NotchState) -> El {
    let palette = state.palette();
    let empty = state.shelf_files.is_empty();
    let header = row()
        .w_full()
        .min_h(tokens::BUTTON_PILL_HEIGHT)
        .items_center()
        .justify_between()
        .child(
            row()
                .gap(tokens::CARD_GAP)
                .items_center()
                .child(
                    text("Shelf")
                        .font(tokens::PANEL_TITLE_TEXT)
                        .color(palette.outline),
                )
                .child(
                    text(format!(
                        "{} {}",
                        state.shelf_files.len(),
                        if state.shelf_files.len() == 1 {
                            "file"
                        } else {
                            "files"
                        }
                    ))
                    .font(tokens::CAPTION_TEXT)
                    .color(palette.outline_faint),
                ),
        )
        .child(
            row()
                .gap(tokens::CARD_GAP)
                .items_center()
                .child(if empty { el() } else { clear_button(state) })
                .child(send_to_phone(state)),
        );
    let body = if empty {
        drop_zone(state)
    } else if state.extras.shelf_tiles {
        tile_list(state)
    } else {
        file_list(state)
    };
    let section = col()
        .key("shelf-files-section")
        .w_full()
        .gap(if palette.no_border {
            tokens::MATERIAL_PANEL_GAP
        } else {
            tokens::CARD_GAP
        });
    if empty || !state.extras.shelf_tiles {
        return section.child(header).child(body);
    }
    section.child(body)
}

/// The small Clear chip shown when the Shelf holds files.
fn clear_button(state: &NotchState) -> El {
    let palette = state.palette();
    el().key("shelf-clear")
        .h(tokens::CONTROL_HEIGHT)
        .px(tokens::CONTROL_PADDING)
        .radius(if palette.no_border {
            tokens::MATERIAL_CHIP_RADIUS
        } else {
            palette.chip_radius
        })
        .fill(palette.hover)
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
        .role("button")
        .label_static("Clear shelf")
        .focusable(true)
        .on_press(|state: &mut NotchState| {
            state.clear_shelf_files();
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(
            text("Clear")
                .font(tokens::CAPTION_TEXT)
                .color(palette.outline_secondary),
        )
}

/// The disabled `Send to phone` pill. The visible label stays exact; the
/// accessible name carries the unavailable handoff reason.
fn send_to_phone(state: &NotchState) -> El {
    let palette = state.palette();
    row()
        .key("shelf-send")
        .min_h(if palette.no_border {
            tokens::MATERIAL_CHIP_HEIGHT
        } else {
            tokens::BUTTON_PILL_HEIGHT
        })
        .px(tokens::BUTTON_PILL_PADDING)
        .gap(tokens::CHIP_LABEL_GAP)
        .radius(if palette.no_border {
            tokens::MATERIAL_CHIP_RADIUS
        } else {
            tokens::BUTTON_PILL_RADIUS
        })
        .fill(palette.hover)
        .center()
        .role("button")
        .label_static("Send to phone (unavailable)")
        .focusable(false)
        .disabled(true)
        .child(
            icon(
                themed_glyph(state, &icons_material::PHONE, &icons_ios::PHONE_ICON),
                tokens::ICON_SIZE,
            )
            .color(palette.outline_faint),
        )
        .child(
            text("Send to phone")
                .font(tokens::PILL_TEXT)
                .color(palette.outline_faint),
        )
}

/// The compact drop target with the folder illustration and the reference
/// copy. It keeps a fixed minimum height so the clipboard section below stays
/// visible in the same viewport.
fn drop_zone(state: &NotchState) -> El {
    let palette = state.palette();
    let hovered = state.shelf_hover;
    let zone = if !palette.no_border {
        let fill = if hovered {
            palette.accent.alpha(tokens::CHIP_TINT_ALPHA)
        } else {
            tokens::HIT_TARGET_FILL
        };
        components::dashed_card()
            .fill(fill)
            .w_full()
            .min_h(tokens::SHELF_DROP_HEIGHT)
            .center()
            .child(
                row()
                    .gap(tokens::CARD_GAP)
                    .items_center()
                    .child(components::empty_plate(
                        &icons_ios::FOLDER_ICON,
                        tokens::ACCENT_BLUE,
                    ))
                    .child(
                        icon(&icons_ios::DOWNLOAD_ICON, tokens::ICON_CHIP_GLYPH)
                            .color(tokens::TEXT_FAINT),
                    )
                    .child(
                        col()
                            .gap(tokens::TAB_DOT_GAP)
                            .child(
                                text("Drop files here")
                                    .font(tokens::TITLE_TEXT)
                                    .color(tokens::TEXT_PRIMARY),
                            )
                            .child(
                                text("They wait here until you need them")
                                    .font(type_::BODY)
                                    .color(tokens::TEXT_SECONDARY),
                            ),
                    ),
            )
    } else {
        let fill = if hovered {
            palette.accent.alpha(tokens::CHIP_TINT_ALPHA)
        } else {
            palette.raised
        };
        el().radius(tokens::MATERIAL_CARD_RADIUS)
            .fill(fill)
            .w_full()
            .min_h(tokens::SHELF_DROP_HEIGHT)
            .padding(tokens::CARD_PADDING)
            .center()
            .child(
                row()
                    .gap(tokens::CARD_GAP)
                    .items_center()
                    .child(
                        el().size(tokens::EMPTY_PLATE_SIZE, tokens::EMPTY_PLATE_SIZE)
                            .radius(tokens::EMPTY_PLATE_SIZE / 2.0)
                            .fill(tokens::ACCENT_BLUE.alpha(tokens::CHIP_TINT_ALPHA))
                            .center()
                            .child(
                                icon(&icons_material::FOLDER, tokens::EMPTY_PLATE_GLYPH)
                                    .color(tokens::ACCENT_BLUE),
                            ),
                    )
                    .child(
                        col()
                            .gap(tokens::TAB_DOT_GAP)
                            .child(
                                text("Drop files here")
                                    .font(tokens::TITLE_TEXT)
                                    .color(palette.outline),
                            )
                            .child(
                                text("They wait here until you need them")
                                    .font(type_::BODY)
                                    .color(palette.outline_secondary),
                            ),
                    ),
            )
    };
    drop_target(zone.key("shelf-drop"))
}

/// The dropped-file list, itself a drop target so more files can be added.
/// It sizes to its rows; the shared Shelf scroll region bounds the viewport.
fn file_list(state: &NotchState) -> El {
    let palette = state.palette();
    let fill = if state.shelf_hover {
        palette.accent.alpha(tokens::CHIP_TINT_ALPHA)
    } else if palette.no_border {
        palette.raised
    } else {
        tokens::HIT_TARGET_FILL
    };
    let radius = if palette.no_border {
        tokens::MATERIAL_CARD_RADIUS
    } else {
        tokens::TILE_RADIUS
    };
    let mut list = col()
        .w_full()
        .gap(tokens::LIST_ROW_GAP)
        .padding(tokens::LIST_ROW_INSET);
    for index in 0..state.shelf_files.len() {
        list = list.child(file_row(state, index));
    }
    let card = el()
        .radius(radius)
        .fill(fill)
        .w_full()
        .padding(tokens::LIST_ROW_INSET);
    let card = if palette.no_border {
        card
    } else {
        card.border(tokens::CARD_BORDER_WIDTH, tokens::HAIRLINE)
    };
    drop_target(card.key("shelf-drop-list").child(list))
}

/// The gated tile card: a fixed-height drop target holding one row of tiles.
fn tile_list(state: &NotchState) -> El {
    let palette = state.palette();
    let fill = if state.shelf_hover {
        palette.accent.alpha(tokens::CHIP_TINT_ALPHA)
    } else if palette.no_border {
        palette.raised
    } else {
        tokens::HIT_TARGET_FILL
    };
    let radius = if palette.no_border {
        tokens::MATERIAL_CARD_RADIUS
    } else {
        tokens::TILE_RADIUS
    };
    let card = el()
        .radius(radius)
        .fill(fill)
        .w_full()
        .h(tokens::SHELF_TILE_CARD_HEIGHT);
    let card = if palette.no_border {
        card
    } else {
        card.border(tokens::CARD_BORDER_WIDTH, tokens::HAIRLINE)
    };
    drop_target(card.key("shelf-drop-list").child(tile_strip(state)))
}

/// The fixed-height tile strip shared by the iOS, Haze and Nothing shelves.
pub(super) fn tile_strip(state: &NotchState) -> El {
    col()
        .w_full()
        .h(tokens::SHELF_TILE_CARD_HEIGHT)
        .padding(tokens::CONTROL_PADDING)
        .items_center()
        .child(tile_row(state))
}

/// One row of up to five file tiles for the current page, without the fixed
/// card wrapper, so Haze and Nothing can place it in their own drop zones.
pub(super) fn tile_row(state: &NotchState) -> El {
    let range = tile_page_range(state.shelf_page, state.shelf_files.len());
    let mut tiles = row()
        .w_full()
        .gap(tokens::SHELF_TILE_GAP)
        .items_start()
        .justify_center();
    for index in range {
        tiles = tiles.child(file_tile(state, index));
    }
    tiles
}

/// One Shelf file tile: 76 pt square, extension badge, name and overlaid
/// Reveal/Remove actions. The square keeps the `shelf-file-{index}` key so
/// drag-out, open and highlight tests keep their target; the outer column is
/// keyed `shelf-tile-{index}`.
fn file_tile(state: &NotchState, index: usize) -> El {
    let palette = state.palette();
    let Some(path) = state.shelf_files.get(index) else {
        return el();
    };
    let name = display_name(path);
    // The drag closure is `'static`, so it owns the path instead of borrowing state.
    let drag_path = path.clone();
    let dragging = state.shelf_dragging == Some(index);
    let glyph = if is_image_path(path) {
        themed_glyph(state, &icons_material::CAMERA, &icons_ios::CAMERA_ICON)
    } else {
        themed_glyph(state, &icons_material::FILE, &icons_ios::FILE_ICON)
    };
    let badge = el()
        .pin(
            Some(tokens::SHELF_TILE_BADGE_INSET),
            Some(tokens::SHELF_TILE_BADGE_INSET),
            None,
            None,
        )
        .h(tokens::SHELF_TILE_BADGE_HEIGHT)
        .px(tokens::SHELF_TILE_BADGE_PADDING)
        .radius(tokens::CHIP_RADIUS)
        .fill(palette.raised)
        .center()
        .child(
            text(file_badge(path))
                .font(tokens::SHELF_TILE_BADGE_TEXT)
                .color(palette.outline_secondary),
        );
    let reveal = tile_action(
        state,
        format!("shelf-reveal-{index}"),
        "Reveal in Explorer",
        icon(
            themed_glyph(state, &icons_material::FOLDER, &icons_ios::FOLDER_ICON),
            tokens::SHELF_TILE_ACTION_GLYPH,
        )
        .color(palette.outline_secondary),
        move |state: &mut NotchState, tx: &mut openotch_ui::rune::Tx| {
            reveal_file(state, index, tx);
        },
    );
    let remove = tile_action(
        state,
        format!("shelf-remove-{index}"),
        "Remove from Shelf",
        text("x")
            .font(tokens::CAPTION_TEXT)
            .color(palette.outline_secondary),
        move |state: &mut NotchState, _tx: &mut openotch_ui::rune::Tx| {
            // A stale tile index after a newer edit removes nothing; the list stands.
            let _ = state.remove_shelf_file(index);
        },
    );
    let actions = row()
        .pin(
            None,
            None,
            Some(tokens::SHELF_TILE_ACTION_INSET),
            Some(tokens::SHELF_TILE_ACTION_INSET),
        )
        .gap(tokens::SHELF_TILE_ACTION_GAP)
        .items_center()
        .child(reveal)
        .child(remove);
    let square = el()
        .key(format!("shelf-file-{index}"))
        .size(tokens::SHELF_TILE_SIZE, tokens::SHELF_TILE_SIZE)
        .radius(tokens::SHELF_TILE_RADIUS)
        .fill(if dragging {
            palette.accent.alpha(tokens::CHIP_TINT_ALPHA)
        } else {
            palette.hover
        })
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .role("button")
        .label(format!("Open {name}"))
        .focusable(true)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .on_press_tx(move |state: &mut NotchState, tx| {
            open_file(state, index, tx);
        })
        .drag_out(move |_state: &NotchState| Some(DragItem::new().file(drag_path.clone())))
        .on_drag_start(move |s: &mut NotchState, _tx| drag_started(s, index))
        .on_drag_end(move |s: &mut NotchState, _outcome, _tx| drag_ended(s, index))
        .center()
        .child(icon(glyph, tokens::SHELF_TILE_GLYPH).color(tokens::ACCENT_BLUE))
        .child(badge)
        .child(actions);
    col()
        .key(format!("shelf-tile-{index}"))
        .w(tokens::SHELF_TILE_SIZE)
        .min_w(0.0)
        .items_center()
        .gap(tokens::SHELF_TILE_NAME_GAP)
        .child(square)
        .child(
            text(name)
                .key(format!("shelf-name-{index}"))
                .w_full()
                .font(tokens::SHELF_TILE_NAME_TEXT)
                .color(palette.outline)
                .truncate(),
        )
}

/// One overlaid tile action button: Reveal or Remove.
fn tile_action(
    state: &NotchState,
    key: String,
    accessible: &'static str,
    content: El,
    action: impl Fn(&mut NotchState, &mut openotch_ui::rune::Tx) + 'static,
) -> El {
    let palette = state.palette();
    el().key(key)
        .size(
            tokens::SHELF_TILE_ACTION_SIZE,
            tokens::SHELF_TILE_ACTION_SIZE,
        )
        .radius(tokens::SHELF_TILE_ACTION_SIZE / 2.0)
        .fill(palette.raised)
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
        .role("button")
        .label_static(accessible)
        .focusable(true)
        .on_press_tx(action)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(content)
}

/// One dropped file: glyph, name, size, Reveal and Remove actions.
fn file_row(state: &NotchState, index: usize) -> El {
    let palette = state.palette();
    let Some(path) = state.shelf_files.get(index) else {
        return el();
    };
    let name = display_name(path);
    // The drag closure is `'static`, so it owns the path instead of borrowing state.
    let drag_path = path.clone();
    let dragging = state.shelf_dragging == Some(index);
    let size = state
        .shelf_sizes
        .get(index)
        .copied()
        .map_or_else(|| String::from("File"), format_file_size);
    let radius = if palette.no_border {
        tokens::MATERIAL_CHIP_RADIUS
    } else {
        tokens::LIST_ROW_RADIUS
    };
    row()
        .key(format!("shelf-file-{index}"))
        .w_full()
        .min_h(tokens::LIST_ROW_HEIGHT + tokens::CONTROL_PADDING)
        .px(tokens::CONTROL_PADDING)
        .gap(tokens::CARD_GAP)
        .radius(radius)
        .fill(if dragging {
            palette.accent.alpha(tokens::CHIP_TINT_ALPHA)
        } else {
            palette.hover
        })
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .items_center()
        .role("button")
        .label(format!("Open {name}"))
        .focusable(true)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .on_press_tx(move |state: &mut NotchState, tx| {
            open_file(state, index, tx);
        })
        .drag_out(move |_state: &NotchState| Some(DragItem::new().file(drag_path.clone())))
        .on_drag_start(move |s: &mut NotchState, _tx| drag_started(s, index))
        .on_drag_end(move |s: &mut NotchState, _outcome, _tx| drag_ended(s, index))
        .child(components::small_icon_chip(
            themed_glyph(state, &icons_material::FILE, &icons_ios::FILE_ICON),
            tokens::ACCENT_BLUE,
        ))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(tokens::SETTINGS_ROW_TEXT_GAP)
                .child(
                    text(name)
                        .key(format!("shelf-name-{index}"))
                        .font(tokens::CARD_TITLE_TEXT)
                        .color(palette.outline)
                        .truncate(),
                )
                .child(
                    text(size)
                        .key(format!("shelf-size-{index}"))
                        .font(tokens::CAPTION_TEXT)
                        .color(palette.outline_secondary),
                ),
        )
        .child(row_action(
            state,
            format!("shelf-reveal-{index}"),
            "Reveal",
            "Reveal in Explorer",
            move |state: &mut NotchState, tx: &mut openotch_ui::rune::Tx| {
                reveal_file(state, index, tx);
            },
        ))
        .child(row_action(
            state,
            format!("shelf-remove-{index}"),
            "Remove",
            "Remove from Shelf",
            move |state: &mut NotchState, _tx: &mut openotch_ui::rune::Tx| {
                // A stale row index after a newer edit removes nothing; the list stands.
                let _ = state.remove_shelf_file(index);
            },
        ))
}

/// Mark the Shelf file row at `index` as the active drag source.
fn drag_started(state: &mut NotchState, index: usize) {
    state.shelf_dragging = Some(index);
}

/// Clear the drag source marker once its session ends.
fn drag_ended(state: &mut NotchState, index: usize) {
    if state.shelf_dragging == Some(index) {
        state.shelf_dragging = None;
    }
}

/// Open the saved file at `index` in its default application.
pub(super) fn open_file(state: &NotchState, index: usize, tx: &mut openotch_ui::rune::Tx) {
    let Some(path) = state.shelf_files.get(index) else {
        return;
    };
    // The file was inspected when added; a path rejected by Rune opens nothing.
    let _ = tx.open_path(path);
}

/// Reveal the saved file at `index` selected in Explorer.
pub(super) fn reveal_file(state: &NotchState, index: usize, tx: &mut openotch_ui::rune::Tx) {
    let Some(path) = state.shelf_files.get(index) else {
        return;
    };
    // The file was inspected when added; a rejection by Rune reveals nothing.
    let _ = tx.reveal_path(path);
}

/// One compact trailing action chip on a Shelf row.
fn row_action(
    state: &NotchState,
    key: String,
    label: &'static str,
    accessible: &'static str,
    action: impl Fn(&mut NotchState, &mut openotch_ui::rune::Tx) + 'static,
) -> El {
    let palette = state.palette();
    el().key(key)
        .h(tokens::CONTROL_HEIGHT)
        .px(tokens::CONTROL_PADDING)
        .radius(if palette.no_border {
            tokens::MATERIAL_CHIP_RADIUS
        } else {
            palette.chip_radius
        })
        .fill(palette.raised)
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
        .role("button")
        .label_static(accessible)
        .focusable(true)
        .on_press_tx(action)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(
            text(label)
                .font(tokens::CAPTION_TEXT)
                .color(palette.outline_secondary),
        )
}

/// The Shelf footer: honest hints for the active section.
pub(super) fn footer(state: &NotchState) -> El {
    match state.shelf_section {
        ShelfSection::Files => footer_hint()
            .child(
                text("Files stay until you remove them")
                    .font(tokens::STATUS_TEXT)
                    .color(tokens::TEXT_SECONDARY),
            )
            .child(
                text("Send to phone unavailable")
                    .font(tokens::CAPTION_TEXT)
                    .color(tokens::TEXT_FAINT),
            ),
        ShelfSection::Clipboard => footer_hint()
            .child(
                text("Click a row to copy")
                    .font(tokens::STATUS_TEXT)
                    .color(tokens::TEXT_SECONDARY),
            )
            .child(
                text("Drag a row out to another app")
                    .font(tokens::CAPTION_TEXT)
                    .color(tokens::TEXT_FAINT),
            ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_sizes_are_formatted_with_binary_units() {
        assert_eq!(format_file_size(0), "0 B");
        assert_eq!(format_file_size(999), "999 B");
        assert_eq!(format_file_size(1024), "1.0 KB");
        assert_eq!(format_file_size(12_800), "12.5 KB");
        assert_eq!(format_file_size(3 * 1024 * 1024), "3.0 MB");
        assert_eq!(format_file_size(2 * 1024 * 1024 * 1024), "2.0 GB");
    }

    #[test]
    fn inspect_file_requires_an_existing_regular_file() {
        let missing = std::env::temp_dir().join("openotch-shelf-missing-file.tmp");
        assert!(inspect_file(&missing).is_none());
        assert!(inspect_file(&std::env::temp_dir()).is_none());
    }

    #[test]
    fn drag_start_and_end_track_the_source_row_once() {
        let mut state = NotchState::default();
        assert_eq!(state.shelf_dragging, None);
        drag_started(&mut state, 7);
        assert_eq!(state.shelf_dragging, Some(7));
        drag_ended(&mut state, 8);
        assert_eq!(state.shelf_dragging, Some(7), "a stale end is ignored");
        drag_ended(&mut state, 7);
        assert_eq!(state.shelf_dragging, None);
    }

    #[test]
    fn removing_or_clearing_shelf_files_keeps_the_drag_index_valid() {
        let mut state = NotchState {
            shelf_files: vec![
                PathBuf::from("first.txt"),
                PathBuf::from("second.txt"),
                PathBuf::from("third.txt"),
            ],
            shelf_sizes: vec![1, 2, 3],
            shelf_dragging: Some(2),
            ..Default::default()
        };
        assert!(state.remove_shelf_file(0));
        assert_eq!(
            state.shelf_dragging,
            Some(1),
            "a later dragged row shifts down"
        );
        assert!(state.remove_shelf_file(1));
        assert_eq!(
            state.shelf_dragging, None,
            "removing the dragged row clears it"
        );

        state.shelf_files = vec![PathBuf::from("first.txt"), PathBuf::from("second.txt")];
        state.shelf_sizes = vec![1, 2];
        state.shelf_dragging = Some(0);
        assert!(state.remove_shelf_file(1));
        assert_eq!(
            state.shelf_dragging,
            Some(0),
            "removing a later row keeps the source"
        );
        assert!(state.clear_shelf_files());
        assert_eq!(
            state.shelf_dragging, None,
            "clearing the shelf clears the source"
        );
    }

    #[test]
    fn shelf_tile_paging_helpers_cover_five_files_per_page() {
        assert_eq!(tile_page_count(0), 1);
        assert_eq!(tile_page_count(1), 1);
        assert_eq!(tile_page_count(5), 1);
        assert_eq!(tile_page_count(6), 2);
        assert_eq!(tile_page_count(64), 13);

        assert_eq!(clamp_shelf_page(0, 0), 0);
        assert_eq!(clamp_shelf_page(5, 0), 0);
        assert_eq!(clamp_shelf_page(1, 6), 1);
        assert_eq!(clamp_shelf_page(9, 11), 2);
        assert_eq!(clamp_shelf_page(9, 64), 9);
        assert_eq!(clamp_shelf_page(20, 64), 12);

        assert_eq!(tile_page_range(0, 7), 0..5);
        assert_eq!(tile_page_range(1, 7), 5..7);
        assert_eq!(tile_page_range(9, 7), 5..7);
        assert_eq!(tile_page_range(0, 0), 0..0);
        assert_eq!(tile_page_for_index(0), 0);
        assert_eq!(tile_page_for_index(4), 0);
        assert_eq!(tile_page_for_index(5), 1);
        assert_eq!(tile_page_for_index(14), 2);
    }

    #[test]
    fn tile_badges_and_image_detection_follow_the_extension() {
        assert_eq!(file_badge(Path::new("Design brief.pdf")), "PDF");
        assert_eq!(file_badge(Path::new("Budget FY27.xlsx")), "XLSX");
        assert_eq!(file_badge(Path::new("notes")), "FILE");
        assert_eq!(file_badge(Path::new("archive.tar.gz")), "GZ");
        assert_eq!(file_badge(Path::new("odd.abcdef")), "ABCD");
        assert!(is_image_path(Path::new("team-photo.png")));
        assert!(is_image_path(Path::new("PHOTO.JPG")));
        assert!(!is_image_path(Path::new("Design brief.pdf")));
        assert!(!is_image_path(Path::new("notes")));
    }
}
