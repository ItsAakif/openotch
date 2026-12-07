//! The iOS Shelf tab: the dashed drop zone and the disabled phone handoff.
//!
//! There is no file-transfer or LAN port in this build, so the shelf cannot
//! receive a drop yet. It says that plainly instead of showing fake files. The
//! `Send to phone` pill keeps its reference position but is disabled with the
//! missing-port reason.

use openotch_ui::rune::tok::type_;
use openotch_ui::rune::{El, col, icon, row, text};
use openotch_ui::{components, icons_ios, tokens};

use super::footer_hint;

/// The Shelf tab: its title and disabled handoff above the drop zone.
pub(super) fn panel() -> El {
    col()
        .key("shelf-panel")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::CARD_GAP)
        .child(
            row()
                .w_full()
                .min_h(tokens::BUTTON_PILL_HEIGHT)
                .items_center()
                .justify_between()
                .child(
                    text("Shelf")
                        .font(tokens::PANEL_TITLE_TEXT)
                        .color(tokens::TEXT_PRIMARY),
                )
                .child(send_to_phone()),
        )
        .child(drop_zone())
}

/// The disabled `Send to phone` pill. The visible label stays exact; the
/// accessible name carries the LAN reason.
fn send_to_phone() -> El {
    row()
        .key("shelf-send")
        .min_h(tokens::BUTTON_PILL_HEIGHT)
        .px(tokens::BUTTON_PILL_PADDING)
        .gap(tokens::CHIP_LABEL_GAP)
        .radius(tokens::BUTTON_PILL_RADIUS)
        .fill(tokens::SURFACE_HOVER)
        .center()
        .role("button")
        .label_static("Send to phone · LAN not built")
        .focusable(false)
        .disabled(true)
        .child(icon(&icons_ios::PHONE_ICON, tokens::ICON_SIZE).color(tokens::TEXT_FAINT))
        .child(
            text("Send to phone")
                .font(tokens::PILL_TEXT)
                .color(tokens::TEXT_FAINT),
        )
}

/// The dashed drop target with the folder illustration and the reference copy.
fn drop_zone() -> El {
    components::dashed_card()
        .key("shelf-drop")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .padding(tokens::CONTROL_PADDING)
        .center()
        .child(
            col()
                .items_center()
                .justify_center()
                .gap(tokens::CARD_GAP)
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
                        ),
                )
                .child(
                    text("Drop files here")
                        .font(tokens::PANEL_TITLE_TEXT)
                        .color(tokens::TEXT_PRIMARY),
                )
                .child(
                    text("They wait here until you need them")
                        .font(type_::BODY)
                        .color(tokens::TEXT_SECONDARY),
                ),
        )
}

/// The Shelf footer: the honest handoff and lifetime note.
pub(super) fn footer() -> El {
    footer_hint().child(
        text("File and LAN ports not built · Files clear on quit")
            .font(tokens::STATUS_TEXT)
            .color(tokens::TEXT_SECONDARY),
    )
}
