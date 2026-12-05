//! The settings window's shared row grammar.
//!
//! Header, section wrapper and the individual rows the pages compose.

use std::time::Duration;

use openotch_ui::rune::{El, col, el, row, text};
use openotch_ui::{components, icons, tokens};

use crate::notch::{DisplayChoice, Shape, Surface};

use super::{RESERVE_POLL_MS, SettingsWindowState};

/// The window header: the wordmark tile, title and version line.
pub(super) fn header() -> El {
    row()
        .w_full()
        .gap(tokens::SETTINGS_ROW_CONTROL_GAP)
        .items_center()
        .child(components::brand_tile(&icons::WORDMARK))
        .child(
            col()
                .gap(tokens::SETTINGS_ROW_TEXT_GAP)
                .child(
                    text("Openotch")
                        .font(tokens::SETTINGS_HEADER_TEXT)
                        .color(tokens::TEXT_PRIMARY),
                )
                .child(
                    text("Settings · v0.1.0")
                        .font(tokens::CAPTION_TEXT)
                        .color(tokens::TEXT_SECONDARY),
                ),
        )
}

/// The gap between a section label and its first row.
pub(super) fn label_gap() -> El {
    el().h(tokens::SETTINGS_LABEL_GAP)
}

/// One section: an uppercase label, then rows separated by hairlines.
pub(super) fn section(label: &str, rows: Vec<El>) -> El {
    let mut column = col()
        .w_full()
        .child(components::section_label(label))
        .child(label_gap());
    for (index, row) in rows.into_iter().enumerate() {
        if index > 0 {
            column = column.child(components::hairline());
        }
        column = column.child(row);
    }
    column
}

/// The Shape row: two segmented silhouette choices.
pub(super) fn shape_row(state: &SettingsWindowState) -> El {
    components::settings_row(
        "Shape",
        "A bar at the top edge or a floating island",
        components::segmented(
            &[
                components::Segment {
                    key: "settings-shape-notch",
                    label: "Notch",
                    selected: state.shape == Shape::Notch,
                    enabled: true,
                },
                components::Segment {
                    key: "settings-shape-island",
                    label: "Island",
                    selected: state.shape == Shape::Island,
                    enabled: true,
                },
            ],
            |s: &mut SettingsWindowState, index| {
                s.set_shape(if index == 0 {
                    Shape::Notch
                } else {
                    Shape::Island
                });
            },
        ),
    )
}

/// The Surface row: three segmented body presets.
pub(super) fn surface_row(state: &SettingsWindowState) -> El {
    components::settings_row(
        "Surface",
        "The material of the notch body",
        components::segmented(
            &[
                components::Segment {
                    key: "surface-black",
                    label: "Black",
                    selected: state.surface == Surface::Black,
                    enabled: true,
                },
                components::Segment {
                    key: "surface-graphite",
                    label: "Graphite",
                    selected: state.surface == Surface::Graphite,
                    enabled: true,
                },
                components::Segment {
                    key: "surface-glass",
                    label: "Glass",
                    selected: state.surface == Surface::Glass,
                    enabled: true,
                },
            ],
            |s: &mut SettingsWindowState, index| {
                s.set_surface(match index {
                    0 => Surface::Black,
                    1 => Surface::Graphite,
                    _ => Surface::Glass,
                });
            },
        ),
    )
}

/// The Monitor row: three choices, with Secondary disabled when absent.
pub(super) fn monitor_row(state: &SettingsWindowState) -> El {
    components::settings_row(
        "Monitor",
        "Where the notch appears",
        components::segmented(
            &[
                components::Segment {
                    key: "monitor-primary",
                    label: "Primary",
                    selected: state.display == DisplayChoice::Primary,
                    enabled: true,
                },
                components::Segment {
                    key: "monitor-secondary",
                    label: "Secondary",
                    selected: state.display == DisplayChoice::Secondary,
                    enabled: state.monitors.has_secondary(),
                },
                components::Segment {
                    key: "monitor-cursor",
                    label: "Follow cursor",
                    selected: state.display == DisplayChoice::FollowCursor,
                    enabled: true,
                },
            ],
            |s: &mut SettingsWindowState, index| {
                s.set_display(match index {
                    0 => DisplayChoice::Primary,
                    1 => DisplayChoice::Secondary,
                    _ => DisplayChoice::FollowCursor,
                });
            },
        ),
    )
}

/// The launch-at-login row: an iOS switch that writes the Run entry.
pub(super) fn startup_row(state: &SettingsWindowState) -> El {
    components::settings_row(
        "Launch at login",
        "Start Openotch when you sign in",
        components::switch(
            "startup-toggle",
            "Launch at login",
            state.launch_at_startup,
            |s: &mut SettingsWindowState, _tx| {
                let next = s.toggle_startup();
                if let Some(writer) = s.startup {
                    writer.apply(next);
                }
            },
        ),
    )
}

/// The top-space row: spread the AppBar change onto a short worker.
pub(super) fn reserve_row(state: &SettingsWindowState) -> El {
    components::settings_row(
        "Reserve top space",
        "Maximized windows start below the notch",
        components::switch(
            "reserve-toggle",
            "Reserve top space",
            state.reserve_space,
            |s: &mut SettingsWindowState, tx| {
                if s.begin_toggle_reserve() {
                    tx.wake_after(Duration::from_millis(RESERVE_POLL_MS));
                }
            },
        ),
    )
}

/// The capture-exclusion row: Rune applies the display affinity itself.
pub(super) fn capture_row(state: &SettingsWindowState) -> El {
    components::settings_row(
        "Hide from screenshots",
        "Keep the notch out of screen captures and recordings",
        components::switch(
            "capture-toggle",
            "Hide from screenshots",
            state.exclude_from_capture,
            |s: &mut SettingsWindowState, _tx| {
                s.toggle_capture_exclusion();
            },
        ),
    )
}
