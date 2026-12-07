//! The iOS Calls tab: the 88 pt mic orb and the device checks.
//!
//! The mic orb is a local test control: no microphone endpoint is exposed by
//! this build, so pressing it only flips the test label and never claims to mute
//! the operating system. The output row reads the real [`AudioState`] the
//! Controls tab already refreshes. The sound test and the camera stay disabled
//! with their missing-port reasons visible.

use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{Color, El, col, el, icon, row, text};
use openotch_ui::{icons_ios, tokens};

use crate::notch::NotchState;

/// The local mic-test state. There is no capture port yet, so this only drives
/// the orb label and never touches the operating system.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CallsState {
    /// Whether the test orb is showing its muted face.
    pub muted: bool,
}

/// The Calls tab: the orb on the left, the ready state and device checks on the
/// right.
pub(super) fn panel(state: &NotchState) -> El {
    row()
        .key("calls-panel")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(tokens::PANEL_GAP)
        .items_center()
        .child(mic_orb(state))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(tokens::CARD_GAP)
                .child(
                    text("Ready for calls")
                        .font(tokens::PANEL_TITLE_TEXT)
                        .color(tokens::TEXT_PRIMARY),
                )
                .child(
                    text("Test your mic and speaker before you join.")
                        .font(tokens::CAPTION_TEXT)
                        .color(tokens::TEXT_SECONDARY),
                )
                .child(output_row(state))
                .child(microphone_row())
                .child(camera_row()),
        )
}

/// The 88 pt mic orb and its two-line state.
fn mic_orb(state: &NotchState) -> El {
    let (label, hint) = if state.calls.muted {
        ("Mic off", "Click to unmute")
    } else {
        ("Mic on", "Click to mute")
    };
    let glyph_color = if state.calls.muted {
        tokens::ACCENT_RED
    } else {
        tokens::TEXT_PRIMARY
    };
    col()
        .w(tokens::PANEL_WIDTH * 0.25)
        .items_center()
        .gap(tokens::TAB_DOT_GAP)
        .child(
            el().key("calls-mic")
                .size(tokens::TIMER_RING_SIZE, tokens::TIMER_RING_SIZE)
                .radius(tokens::TIMER_RING_SIZE / 2.0)
                .fill(state.surface.raised())
                .hover(tokens::TILE_HOVER)
                .hover_motion(motion::SNAPPY, motion::SNAPPY)
                .center()
                .role("button")
                .label_static(if state.calls.muted {
                    "Microphone test off"
                } else {
                    "Microphone test on"
                })
                .checked(state.calls.muted)
                .focusable(true)
                .on_press(|state: &mut NotchState| state.calls.muted = !state.calls.muted)
                .press_motion(motion::SNAPPY, motion::SNAPPY)
                .press_scale(tokens::PRESS_SCALE)
                .child(
                    icon(&icons_ios::MIC_ICON, tokens::CONTROL_TILE_ICON_SIZE).color(glyph_color),
                ),
        )
        .child(
            text(label)
                .key("calls-mic-label")
                .font(tokens::TITLE_TEXT)
                .color(tokens::TEXT_PRIMARY),
        )
        .child(
            text(hint)
                .key("calls-mic-hint")
                .font(tokens::CAPTION_TEXT)
                .color(tokens::TEXT_SECONDARY),
        )
}

/// The real output endpoint row: its volume and mute state, with a disabled
/// sound test because no test-sound port exists.
fn output_row(state: &NotchState) -> El {
    let status = if state.audio.available {
        format!(
            "{} · {} · test not built",
            state.audio.volume_label(),
            state.audio.state_label()
        )
    } else {
        String::from("Unavailable · test not built")
    };
    device_row(
        "calls-output",
        &icons_ios::HEADPHONES_ICON,
        tokens::ACCENT_BLUE,
        "System output",
        &status,
        "calls-test-output",
    )
}

/// The microphone row. No input endpoint exists, so it always says so.
fn microphone_row() -> El {
    device_row(
        "calls-input",
        &icons_ios::MIC_ICON,
        tokens::ACCENT_GREEN,
        "Default microphone",
        "Input port not built",
        "calls-test-input",
    )
}

/// One device row: an icon, a name and status, and a disabled Test chip.
fn device_row(
    key: &'static str,
    glyph: &'static openotch_ui::rune::Icon,
    tint: Color,
    name: &'static str,
    status: &str,
    test_key: &'static str,
) -> El {
    row()
        .key(key)
        .w_full()
        .h(tokens::CONTROL_HEIGHT)
        .gap(tokens::CHIP_LABEL_GAP)
        .items_center()
        .child(icon(glyph, tokens::ICON_CHIP_GLYPH).color(tint))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(
                    text(name)
                        .font(tokens::SETTINGS_ROW_TITLE_TEXT)
                        .color(tokens::TEXT_PRIMARY)
                        .truncate(),
                )
                .child(
                    text(status.to_string())
                        .font(tokens::CAPTION_TEXT)
                        .color(tokens::TEXT_FAINT)
                        .truncate(),
                ),
        )
        .child(disabled_test(test_key))
}

/// A compact disabled Test chip with the missing-port reason in its name.
fn disabled_test(key: &'static str) -> El {
    el().key(key)
        .h(tokens::CHIP_LABEL_HEIGHT)
        .px(tokens::CONTROL_PADDING)
        .radius(tokens::CHIP_LABEL_RADIUS)
        .fill(tokens::SURFACE_HOVER)
        .center()
        .role("button")
        .label_static("Test · sound test not built")
        .focusable(false)
        .disabled(true)
        .child(
            text("Test")
                .font(tokens::PILL_TEXT)
                .color(tokens::TEXT_FAINT),
        )
}

/// The camera check: no camera port exists, so it is disabled and says why.
fn camera_row() -> El {
    row()
        .key("calls-camera-row")
        .w_full()
        .h(tokens::CONTROL_HEIGHT)
        .gap(tokens::CARD_GAP)
        .items_center()
        .child(
            row()
                .key("calls-camera")
                .h(tokens::CONTROL_HEIGHT)
                .px(tokens::CONTROL_PADDING)
                .gap(tokens::CHIP_LABEL_GAP)
                .radius(tokens::BUTTON_PILL_RADIUS)
                .border(tokens::CARD_BORDER_WIDTH, tokens::CARD_BORDER)
                .center()
                .role("button")
                .label_static("Check camera · camera port not built")
                .focusable(false)
                .disabled(true)
                .child(
                    icon(&icons_ios::CAMERA_ICON, tokens::ICON_CHIP_GLYPH)
                        .color(tokens::TEXT_FAINT),
                )
                .child(
                    text("Check camera")
                        .font(tokens::PILL_TEXT)
                        .color(tokens::TEXT_FAINT),
                ),
        )
        .child(
            text("Camera port not built")
                .font(tokens::CAPTION_TEXT)
                .color(tokens::TEXT_FAINT),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mic_test_starts_on_and_is_only_a_local_toggle() {
        let state = CallsState::default();
        assert!(!state.muted, "the test orb starts on");
    }
}
