//! The settings window's shared row grammar.
//!
//! Header, search field, section wrapper, stepper and the individual rows the
//! pages compose. Geometry, type and colour all come from `tokens`.

use std::rc::Rc;
use std::time::Duration;

use openotch_ui::rune::{El, Key, col, el, row, text, text_input};
use openotch_ui::{components, icons, tokens};

use crate::config::OpenTrigger;
use crate::notch::{DisplayChoice, Shape, Surface};

use super::{RESERVE_POLL_MS, SettingsWindowState};

/// The window header: wordmark, title and the search field.
pub(super) fn header(state: &SettingsWindowState) -> El {
    row()
        .key("settings-header")
        .w_full()
        .h(tokens::SETTINGS_HEADER_HEIGHT)
        .px(tokens::SETTINGS_HEADER_PADDING_X)
        .gap(tokens::SETTINGS_HEADER_GAP)
        .items_center()
        .child(components::brand_tile(&icons::WORDMARK))
        .child(
            col()
                .gap(tokens::SETTINGS_ROW_TEXT_GAP)
                .child(
                    text("Openotch")
                        .font(tokens::SETTINGS_HEADER_TEXT)
                        .color(tokens::TEXT_PRIMARY)
                        .role("heading")
                        .label_static("Openotch Settings"),
                )
                .child(
                    text("Settings · v0.1.0")
                        .font(tokens::CAPTION_TEXT)
                        .color(tokens::TEXT_SECONDARY),
                ),
        )
        .child(el().grow(1.0))
        .child(search_field(state))
}

/// The 240 x 32 search field.
fn search_field(state: &SettingsWindowState) -> El {
    text_input(&state.search, tokens::SETTINGS_SEARCH_TEXT)
        .key("settings-search")
        .size(
            tokens::SETTINGS_SEARCH_WIDTH,
            tokens::SETTINGS_SEARCH_HEIGHT,
        )
        .radius(tokens::SETTINGS_SEARCH_RADIUS)
        .fill(tokens::SURFACE_RAISED)
        .px(tokens::SETTINGS_SEARCH_PADDING)
        .single_line()
        .placeholder("Search settings", tokens::TEXT_FAINT)
        .label_static("Search settings")
        .on_edit(|s: &mut SettingsWindowState| &mut s.search)
        .on_input_key(|s: &mut SettingsWindowState, event, tx| {
            if event.key != Key::Escape {
                return false;
            }
            if s.query().is_empty() {
                tx.blur();
            } else {
                s.clear_search();
                tx.focus(nav_key(s.page), true);
            }
            true
        })
}

/// The key for a page's nav item.
pub(super) fn nav_key(page: super::pages::Page) -> String {
    format!("settings-nav-{}", page.key())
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

/// One settings row with its stable element key and accessibility name.
fn row_with_key(key: &str, title: &str, description: &str, control: El) -> El {
    components::settings_row(title, description, control)
        .key(format!("settings-row-{key}"))
        .role("group")
        .label(title)
}

/// The Shape row: two segmented silhouette choices.
pub(super) fn shape_row(state: &SettingsWindowState) -> El {
    row_with_key(
        "shape",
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
    row_with_key(
        "surface",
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
    let description = if state.monitors.has_secondary() {
        "Where the notch appears"
    } else {
        "No second display is connected"
    };
    row_with_key(
        "display",
        "Display",
        description,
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
    row_with_key(
        "startup",
        "Run at login",
        "Start Openotch when you sign in",
        components::switch(
            "startup-toggle",
            "Run at login",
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
    row_with_key(
        "reserve",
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
    row_with_key(
        "capture",
        "Exclude from capture",
        "Keep the notch out of screenshots and recordings",
        components::switch(
            "capture-toggle",
            "Exclude from capture",
            state.exclude_from_capture,
            |s: &mut SettingsWindowState, _tx| {
                s.toggle_capture_exclusion();
            },
        ),
    )
}

/// The Open-on row: hover or click.
pub(super) fn open_on_row(state: &SettingsWindowState) -> El {
    row_with_key(
        "open-on",
        "Open on",
        "Hover opens the notch; click pins it",
        components::segmented(
            &[
                components::Segment {
                    key: "settings-open-hover",
                    label: "Hover",
                    selected: state.open_on == OpenTrigger::Hover,
                    enabled: true,
                },
                components::Segment {
                    key: "settings-open-click",
                    label: "Click",
                    selected: state.open_on == OpenTrigger::Click,
                    enabled: true,
                },
            ],
            |s: &mut SettingsWindowState, index| {
                s.set_open_on(if index == 0 {
                    OpenTrigger::Hover
                } else {
                    OpenTrigger::Click
                });
            },
        ),
    )
}

/// The Open delay row: a 20 ms stepper capped at 500 ms.
pub(super) fn open_delay_row(state: &SettingsWindowState) -> El {
    row_with_key(
        "open-delay",
        "Open delay",
        "How long the pointer rests before the notch opens",
        stepper(
            "open-delay",
            "Open delay, decrease",
            "Open delay, increase",
            state.hover_open_delay_ms,
            |s, delta| {
                s.step_open_delay(delta);
            },
        ),
    )
}

/// The Close delay row: a 20 ms stepper capped at 800 ms.
pub(super) fn close_delay_row(state: &SettingsWindowState) -> El {
    row_with_key(
        "close-delay",
        "Close delay",
        "How long the notch waits after the pointer leaves",
        stepper(
            "close-delay",
            "Close delay, decrease",
            "Close delay, increase",
            state.hover_leave_delay_ms,
            |s, delta| {
                s.step_close_delay(delta);
            },
        ),
    )
}

/// The Reduce motion row.
pub(super) fn reduce_motion_row(state: &SettingsWindowState) -> El {
    row_with_key(
        "reduce-motion",
        "Reduce motion",
        "Remove the opening spring",
        components::switch(
            "reduce-motion-toggle",
            "Reduce motion",
            state.reduce_motion,
            |s: &mut SettingsWindowState, _tx| {
                let next = !s.reduce_motion;
                s.set_reduce_motion(next);
            },
        ),
    )
}

/// A read-only row with a right-aligned value.
pub(super) fn status_row(key: &str, title: &str, description: &str, value: &str) -> El {
    row_with_key(
        key,
        title,
        description,
        text(value)
            .key(format!("settings-value-{key}"))
            .font(tokens::SETTINGS_STATUS_TEXT)
            .color(tokens::TEXT_SECONDARY),
    )
}

/// The handler one stepper button calls with its direction.
type StepFn = dyn Fn(&mut SettingsWindowState, i32);

/// A `- value +` stepper with a mono millisecond readout.
fn stepper(
    key: &'static str,
    decrease_label: &'static str,
    increase_label: &'static str,
    value: u32,
    on_step: impl Fn(&mut SettingsWindowState, i32) + 'static,
) -> El {
    let on_step: Rc<StepFn> = Rc::new(on_step);
    let on_decrease = Rc::clone(&on_step);
    let on_increase = Rc::clone(&on_step);
    row()
        .key(format!("settings-{key}-stepper"))
        .gap(tokens::SETTINGS_STEPPER_GAP)
        .items_center()
        .child(
            el().key(format!("settings-{key}-decrease"))
                .size(tokens::CONTROL_HEIGHT, tokens::CONTROL_HEIGHT)
                .radius(tokens::CONTROL_RADIUS)
                .fill(tokens::SURFACE_RAISED)
                .hover(tokens::RAIL_HOVER)
                .role("button")
                .label_static(decrease_label)
                .focusable(true)
                .on_press(move |s: &mut SettingsWindowState| on_decrease(s, -1))
                .child(
                    text("-")
                        .font(tokens::SETTINGS_ROW_TITLE_TEXT)
                        .color(tokens::TEXT_PRIMARY),
                ),
        )
        .child(
            el().w(tokens::SETTINGS_STEPPER_VALUE_WIDTH)
                .justify_end()
                .child(
                    text(format!("{value} ms"))
                        .key(format!("settings-{key}-value"))
                        .font(tokens::SETTINGS_MONO_VALUE_TEXT)
                        .color(tokens::TEXT_SECONDARY),
                ),
        )
        .child(
            el().key(format!("settings-{key}-increase"))
                .size(tokens::CONTROL_HEIGHT, tokens::CONTROL_HEIGHT)
                .radius(tokens::CONTROL_RADIUS)
                .fill(tokens::SURFACE_RAISED)
                .hover(tokens::RAIL_HOVER)
                .role("button")
                .label_static(increase_label)
                .focusable(true)
                .on_press(move |s: &mut SettingsWindowState| on_increase(s, 1))
                .child(
                    text("+")
                        .font(tokens::SETTINGS_ROW_TITLE_TEXT)
                        .color(tokens::TEXT_PRIMARY),
                ),
        )
}
