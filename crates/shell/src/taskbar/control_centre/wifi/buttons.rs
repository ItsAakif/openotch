//! Shared token-styled text and icon buttons for the Wi-Fi detail card.

use openotch_ui::rune::{El, Icon, icon, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens};
use openotch_ui::tokens;

use crate::taskbar::panels::focus_ink;

/// The copy of one token-styled text button.
pub(super) struct ButtonCopy {
    pub(super) key: String,
    pub(super) caption: &'static str,
    pub(super) accessible: String,
    pub(super) help: String,
}

/// The copy of one token-styled icon button.
pub(super) struct IconCopy {
    pub(super) key: String,
    pub(super) glyph: &'static Icon,
    pub(super) accessible: String,
    pub(super) help: String,
    pub(super) size: f32,
}

/// One button's visual state.
#[derive(Clone, Copy)]
pub(super) struct ActionStyle {
    pub(super) primary: bool,
    pub(super) focused: bool,
    pub(super) compact: bool,
}

/// One square token-styled icon button; callers attach the press handler.
pub(super) fn icon_action_button(
    bar: &BarTokens,
    panel: &PanelTokens,
    copy: IconCopy,
    style: ActionStyle,
) -> El {
    let device = &panel.device;
    let fill = if style.primary {
        device.button_fill
    } else {
        device.button_secondary_fill
    };
    let ink = if style.primary {
        device.button_ink
    } else {
        bar.text
    };
    let mut button = row()
        .size(copy.size, copy.size)
        .key(copy.key)
        .radius(copy.size / 2.0)
        .center()
        .role("button")
        .label(copy.accessible)
        .help(copy.help)
        .fill(fill)
        .focusable(true)
        .hit()
        .hover(panel.state_hover)
        .press_scale(tokens::PRESS_SCALE)
        .child(icon(copy.glyph, device.row_glyph).color(ink));
    if style.focused {
        button = button.border(panel.focus_ring, focus_ink(bar, panel));
    }
    button
}

/// One token-styled button of the requested height; callers attach the press handler.
pub(super) fn action_button(
    bar: &BarTokens,
    panel: &PanelTokens,
    copy: ButtonCopy,
    height: f32,
    style: ActionStyle,
) -> El {
    let device = &panel.device;
    let fill = if style.primary {
        device.button_fill
    } else {
        device.button_secondary_fill
    };
    let ink = if style.primary {
        device.button_ink
    } else {
        bar.text
    };
    let padding = if style.compact {
        tokens::DEVICE_ROW_BUTTON_PADDING
    } else {
        device.button_padding
    };
    let mut button = row()
        .h(height)
        .key(copy.key)
        .radius(device.button_radius.min(height / 2.0))
        .px(padding)
        .items_center()
        .justify_center()
        .role("button")
        .label(copy.accessible)
        .help(copy.help)
        .fill(fill)
        .focusable(true)
        .hit()
        .hover(panel.state_hover)
        .press_scale(tokens::PRESS_SCALE)
        .child(
            text(String::from(copy.caption))
                .font(device.button_text)
                .color(ink)
                .truncate(),
        );
    if style.focused {
        button = button.border(panel.focus_ring, focus_ink(bar, panel));
    }
    button
}
