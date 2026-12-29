//! The settings window's shared row grammar.
//!
//! Rail header, search field, stepper and the individual rows the pages
//! compose. Geometry, type and colour come from `settings_tokens` and
//! `tokens`.

use std::rc::Rc;
use std::time::Duration;

use openotch_platform::hotkey::HotkeyRegistration;
use openotch_platform::search::{SearchEngine, UninstallMode};
use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{Align, El, Key, Spring, col, el, icon, row, text, text_input};
use openotch_ui::{components, icons, settings_tokens as st, tokens};

use crate::config::{
    AccentSource, BarTheme, DockSize, OpenTrigger, ProgressStyle, SearchAffordance, Theme,
};
use crate::notch::{CollapsedStyle, DisplayChoice, Shape};

use super::controls::{PillTone, pill_button, segmented, settings_row, switch, value_pill};
pub(super) use super::controls::{card, label_gap, section, section_label};
use super::state::parse_hex_color;
use super::{RESERVE_POLL_MS, ResetState, SettingsWindowState};

/// The version text in the rail's version pill.
const VERSION_LABEL: &str = concat!("v", env!("CARGO_PKG_VERSION"));

/// The rail header: accent brand mark, wordmark and version pill.
pub(super) fn header() -> El {
    row()
        .key("settings-header")
        .w_full()
        .h(st::RAIL_HEADER_HEIGHT)
        .px(st::RAIL_PADDING_X)
        .gap(st::RAIL_BRAND_GAP)
        .items_center()
        .child(
            el().key("settings-brand-mark")
                .size(st::RAIL_BRAND_MARK_SIZE, st::RAIL_BRAND_MARK_SIZE)
                .radius(st::RAIL_BRAND_MARK_RADIUS)
                .fill(st::NAV_ACCENT)
                .center()
                .child(icon(&icons::WORDMARK, st::RAIL_BRAND_GLYPH).color(tokens::PILL_INK)),
        )
        .child(
            text("Openotch")
                .font(st::RAIL_BRAND_TEXT)
                .color(tokens::TEXT_PRIMARY)
                .role("heading")
                .label_static("Openotch Settings"),
        )
        .child(
            el().key("settings-version-pill")
                .h(st::VERSION_PILL_HEIGHT)
                .px(st::VERSION_PILL_PADDING_X)
                .radius(st::VERSION_PILL_RADIUS)
                .fill(st::VERSION_PILL_FILL)
                .border(st::CARD_BORDER_WIDTH, st::CARD_BORDER)
                .center()
                .child(
                    text(VERSION_LABEL)
                        .font(st::VERSION_TEXT)
                        .color(tokens::TEXT_SECONDARY),
                ),
        )
}

/// The pill search field with its magnifier, placeholder and clear action.
pub(super) fn search_field(state: &SettingsWindowState) -> El {
    let mut field = row()
        .key("settings-search-shell")
        .w(st::SEARCH_FIELD_WIDTH)
        .h(st::SEARCH_HEIGHT)
        .radius(st::SEARCH_RADIUS)
        .fill(st::SEARCH_FILL)
        .border(st::CARD_BORDER_WIDTH, st::CARD_BORDER)
        .px(st::SEARCH_PADDING_X)
        .gap(st::SEARCH_GAP)
        .items_center()
        .child(icon(&icons::SEARCH, st::SEARCH_ICON_SIZE).color(tokens::TEXT_FAINT))
        .child(
            text_input(&state.search, st::SEARCH_TEXT)
                .key("settings-search")
                .grow(1.0)
                .min_w(0.0)
                .single_line()
                .align_y(Align::Center)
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
                }),
        );
    if !state.query().is_empty() {
        field = field.child(
            el().key("settings-search-clear-field")
                .size(st::SEARCH_CLEAR_SIZE, st::SEARCH_CLEAR_SIZE)
                .radius(st::SEARCH_CLEAR_RADIUS)
                .center()
                .hover(tokens::RAIL_HOVER)
                .role("button")
                .label_static("Clear search")
                .focusable(true)
                .on_press_tx(|s: &mut SettingsWindowState, tx| {
                    s.clear_search();
                    tx.focus("settings-search", true);
                })
                .child(
                    icon(&super::glyphs::CLOSE, st::SEARCH_CLEAR_GLYPH)
                        .color(tokens::TEXT_SECONDARY),
                ),
        );
    }
    el().w_full().px(st::RAIL_PADDING_X).child(field)
}

/// The key for a page's nav item.
pub(super) fn nav_key(page: super::pages::Page) -> String {
    format!("settings-nav-{}", page.key())
}

/// One settings row with its stable element key and accessibility name.
pub(super) fn row_with_key(key: &str, title: &str, description: &str, control: El) -> El {
    settings_row(title, description, control)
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
        segmented(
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

/// The Theme row: the four shells. Haze and Nothing share the Material layout
/// until their skins land.
pub(super) fn theme_row(state: &SettingsWindowState) -> El {
    row_with_key(
        "theme",
        "Theme",
        "The shell drawn by the open panel and collapsed bar",
        segmented(
            &[
                components::Segment {
                    key: "theme-ios",
                    label: "iOS",
                    selected: state.theme == Theme::Ios,
                    enabled: true,
                },
                components::Segment {
                    key: "theme-material",
                    label: "Material",
                    selected: state.theme == Theme::Material,
                    enabled: true,
                },
                components::Segment {
                    key: "theme-haze",
                    label: "Haze",
                    selected: state.theme == Theme::Haze,
                    enabled: true,
                },
                components::Segment {
                    key: "theme-nothing",
                    label: "Nthing",
                    selected: state.theme == Theme::Nthing,
                    enabled: true,
                },
            ],
            |s: &mut SettingsWindowState, index| {
                s.set_theme(match index {
                    0 => Theme::Ios,
                    1 => Theme::Material,
                    2 => Theme::Haze,
                    _ => Theme::Nthing,
                });
            },
        ),
    )
}

/// The collapsed-style row: the full bar or the minimal line.
///
/// The minimal line is a thin centred line at the top edge that keeps the
/// hover target and still opens on hover.
pub(super) fn collapsed_style_row(state: &SettingsWindowState) -> El {
    row_with_key(
        "collapsed-style",
        "Collapsed style",
        "The full bar, or a thin line that opens on hover",
        segmented(
            &[
                components::Segment {
                    key: "settings-collapsed-bar",
                    label: "Bar",
                    selected: state.collapsed_style == CollapsedStyle::Bar,
                    enabled: true,
                },
                components::Segment {
                    key: "settings-collapsed-minimal",
                    label: "Minimal line",
                    selected: state.collapsed_style == CollapsedStyle::MinimalLine,
                    enabled: true,
                },
            ],
            |s: &mut SettingsWindowState, index| {
                s.set_collapsed_style(if index == 0 {
                    CollapsedStyle::Bar
                } else {
                    CollapsedStyle::MinimalLine
                });
            },
        ),
    )
}

/// The accent preset swatch picker: six measured swatches, teal first.
///
/// A pick also selects the custom accent source, so the swatch and the live
/// notch agree. Every shell accepts the live accent.
pub(super) fn secondary_color_row(state: &SettingsWindowState) -> El {
    let mut swatches = row()
        .gap(st::SWATCH_GAP)
        .items_center()
        .key("secondary-swatches");
    for (index, preset) in tokens::SECONDARY_PRESETS.into_iter().enumerate() {
        let selected = state.material_secondary == preset;
        let swatch = el()
            .key(format!("secondary-{index}"))
            .size(st::SWATCH_SIZE, st::SWATCH_SIZE)
            .radius(st::SWATCH_RADIUS)
            .fill(openotch_ui::srgb8(preset[0], preset[1], preset[2]))
            .border(
                if selected {
                    st::SWATCH_SELECTED_BORDER_WIDTH
                } else {
                    st::SWATCH_BORDER_WIDTH
                },
                if selected {
                    st::SWATCH_SELECTED_BORDER
                } else {
                    st::CARD_BORDER
                },
            )
            .role("button")
            .label_static(SECONDARY_NAMES[index])
            .checked(selected)
            .focusable(true)
            .press_motion(motion::SNAPPY, motion::SNAPPY)
            .press_scale(tokens::PRESS_SCALE)
            .on_press(move |s: &mut SettingsWindowState| {
                s.set_material_secondary(preset);
            });
        swatches = swatches.child(swatch);
    }
    row_with_key(
        "secondary",
        "Accent colour",
        "Pick a preset accent; every shell follows it",
        swatches,
    )
}

/// The visible names of the six accent presets, in picker order.
const SECONDARY_NAMES: [&str; 6] = ["Teal", "Cyan", "Mint", "Blue", "Lilac", "Rose"];

/// The accent source row: Windows or a custom colour, then the swatch.
///
/// Every shell accepts the accent, so the controls are always enabled.
pub(super) fn accent_source_row(state: &SettingsWindowState) -> El {
    let control = row()
        .gap(st::ROW_GAP)
        .items_center()
        .child(segmented(
            &[
                components::Segment {
                    key: "accent-windows",
                    label: "Windows",
                    selected: state.accent_source == AccentSource::Windows,
                    enabled: true,
                },
                components::Segment {
                    key: "accent-custom",
                    label: "Custom",
                    selected: state.accent_source == AccentSource::Custom,
                    enabled: true,
                },
            ],
            |s: &mut SettingsWindowState, index| {
                s.set_accent_source(if index == 0 {
                    AccentSource::Windows
                } else {
                    AccentSource::Custom
                });
            },
        ))
        .child(
            el().key("accent-swatch")
                .size(st::SWATCH_SIZE, st::SWATCH_SIZE)
                .radius(st::SWATCH_RADIUS)
                .fill(state.accent_color())
                .border(st::SWATCH_BORDER_WIDTH, st::CARD_BORDER)
                .role("image")
                .label_static("Accent colour"),
        );
    row_with_key(
        "accent",
        "Accent source",
        "Follow Windows or use a custom colour",
        control,
    )
}

/// The custom accent hex row: live preview swatch, `#RRGGBB` field, Apply
/// button and inline error.
///
/// Enter or Apply parses the value; a valid colour selects the custom accent
/// source and applies live. An invalid value shows an inline error aligned with
/// the field and changes nothing. The swatch previews the typed colour, the
/// current accent while the field is empty, and neutral red-rimmed error state
/// when the text is not a colour.
pub(super) fn accent_hex_row(state: &SettingsWindowState) -> El {
    let typed = parse_hex_color(&state.accent_hex.text);
    let is_empty = state.accent_hex.text.trim().is_empty();
    let (preview_fill, preview_border, preview_label) = match typed {
        Some(rgb) => (
            openotch_ui::srgb8(rgb[0], rgb[1], rgb[2]),
            st::CARD_BORDER,
            "Typed accent colour",
        ),
        None if is_empty => (
            state.accent_color(),
            st::CARD_BORDER,
            "Current accent colour",
        ),
        None => (
            tokens::SURFACE_HOVER,
            tokens::ACCENT_RED,
            "Invalid accent colour",
        ),
    };
    let show_error = state.accent_hex_error.is_some() && typed.is_none();
    let input = text_input(&state.accent_hex, st::TEXT_INPUT_TEXT)
        .key("accent-hex-input")
        .size(st::ACCENT_HEX_INPUT_WIDTH, st::TEXT_INPUT_HEIGHT)
        .radius(st::TEXT_INPUT_RADIUS)
        .fill(st::TEXT_INPUT_FILL)
        .border(st::CARD_BORDER_WIDTH, st::CARD_BORDER)
        .px(st::TEXT_INPUT_PADDING_X)
        .single_line()
        .align_y(Align::Center)
        .placeholder("#RRGGBB", tokens::TEXT_FAINT)
        .label_static("Custom accent hex colour")
        .on_edit(|s: &mut SettingsWindowState| &mut s.accent_hex)
        .on_input_key(|s: &mut SettingsWindowState, event, _tx| {
            if event.key != Key::Enter {
                return false;
            }
            s.apply_accent_hex();
            true
        });
    let preview = el()
        .key("accent-hex-preview")
        .size(st::SWATCH_SIZE, st::SWATCH_SIZE)
        .radius(st::SWATCH_RADIUS)
        .fill(preview_fill)
        .border(st::CARD_BORDER_WIDTH, preview_border)
        // The live swatch must show the typed colour on the next frame, not midfield.
        .motion(Spring::NONE)
        .role("image")
        .label_static(preview_label);
    let apply = pill_button(
        "accent-hex-apply",
        "Apply",
        "Apply custom accent",
        true,
        PillTone::Neutral,
    )
    .on_press(|s: &mut SettingsWindowState| {
        s.apply_accent_hex();
    });
    let control = row()
        .gap(st::SWATCH_GAP)
        .items_center()
        .child(input)
        .child(preview)
        .child(apply);
    let mut stack = col().items_start().gap(st::SWATCH_GAP).child(control);
    if show_error {
        let message = state
            .accent_hex_error
            .as_deref()
            .unwrap_or("Enter a colour as #RRGGBB");
        stack = stack.child(
            text(message)
                .key("accent-hex-error")
                .font(tokens::CAPTION_TEXT)
                .color(tokens::ACCENT_RED)
                .role("status"),
        );
    }
    row_with_key(
        "accent-hex",
        "Custom accent hex",
        "Pick a custom accent from a #RRGGBB colour",
        stack,
    )
}

/// The dynamic colour row, enabled only on Material and Haze.
///
/// Turning it on blends a lighter secondary shade into the near-black body;
/// turning it off returns the measured `#060606` page. iOS and Nothing keep a
/// fixed identity, so the switch is disabled there.
pub(super) fn dynamic_color_row(state: &SettingsWindowState) -> El {
    let enabled = state.theme.uses_dynamic_color();
    let description = if enabled {
        "Lift the near-black body with a lighter secondary tint"
    } else {
        "Only the Material and Haze shells tint"
    };
    let mut control = switch(
        "material-dynamic-toggle",
        "Dynamic colour",
        state.material_dynamic,
        |s: &mut SettingsWindowState, _tx| {
            let next = !s.material_dynamic;
            s.set_material_dynamic(next);
        },
    );
    if !enabled {
        control = control.disabled(true).focusable(false).opacity(0.5);
    }
    row_with_key("dynamic", "Dynamic colour", description, control)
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
        segmented(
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
        switch(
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
        switch(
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
        switch(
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
        "Hover opens the notch; click opens it",
        segmented(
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

/// The Progress-style row: Line, Segments or Slim for the Media progress bar.
pub(super) fn media_progress_style_row(state: &SettingsWindowState) -> El {
    row_with_key(
        "media-progress",
        "Progress style",
        "How the media bar shows its position",
        segmented(
            &[
                components::Segment {
                    key: "media-progress-line",
                    label: "Line",
                    selected: state.media_progress == ProgressStyle::Line,
                    enabled: true,
                },
                components::Segment {
                    key: "media-progress-segments",
                    label: "Segments",
                    selected: state.media_progress == ProgressStyle::Segments,
                    enabled: true,
                },
                components::Segment {
                    key: "media-progress-slim",
                    label: "Slim",
                    selected: state.media_progress == ProgressStyle::Slim,
                    enabled: true,
                },
            ],
            |s: &mut SettingsWindowState, index| {
                s.set_media_progress(match index {
                    0 => ProgressStyle::Line,
                    1 => ProgressStyle::Segments,
                    _ => ProgressStyle::Slim,
                });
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
        switch(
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
            .font(st::STATUS_TEXT)
            .color(tokens::TEXT_SECONDARY),
    )
}

/// The Remember-last-tool switch.
pub(super) fn remember_last_tool_row(state: &SettingsWindowState) -> El {
    row_with_key(
        "remember-tool",
        "Remember last tool",
        "Open the panel on the tool you used last",
        switch(
            "remember-tool-toggle",
            "Remember last tool",
            state.remember_last_tool,
            |s: &mut SettingsWindowState, _tx| {
                let next = !s.remember_last_tool;
                s.set_remember_last_tool(next);
            },
        ),
    )
}

/// The clock-seconds switch. This is the explicit 1 s repaint opt-in.
pub(super) fn clock_seconds_row(state: &SettingsWindowState) -> El {
    row_with_key(
        "clock-seconds",
        "Clock seconds",
        "Show seconds; the notch repaints once a second",
        switch(
            "clock-seconds-toggle",
            "Clock seconds",
            state.clock_seconds,
            |s: &mut SettingsWindowState, _tx| {
                let next = !s.clock_seconds;
                s.set_clock_seconds(next);
            },
        ),
    )
}

/// The hover-previews switch on the Panels page.
pub(super) fn preview_enabled_row(state: &SettingsWindowState) -> El {
    row_with_key(
        "preview-enabled",
        "Hover window previews",
        "Hover a running app to show its open window cards",
        switch(
            "preview-enabled-toggle",
            "Hover window previews",
            state.preview_enabled,
            |s: &mut SettingsWindowState, _tx| {
                let next = !s.preview_enabled;
                s.set_preview_enabled(next);
            },
        ),
    )
}

/// The preview card scale stepper: 60 to 200 percent in 10% steps.
pub(super) fn preview_size_row(state: &SettingsWindowState) -> El {
    row_with_key(
        "preview-size",
        "Preview size",
        "Scale hover-preview cards from 60% to 200%",
        stepper_value(
            "preview-size",
            "Preview size, decrease",
            "Preview size, increase",
            format!("{}%", state.preview_size_percent),
            |s, delta| {
                s.step_preview_size(delta);
            },
        ),
    )
}

/// The middle-click close switch for preview cards.
pub(super) fn preview_middle_click_row(state: &SettingsWindowState) -> El {
    row_with_key(
        "preview-middle-click",
        "Close on middle click",
        "Middle-click a preview card to close its window",
        switch(
            "preview-middle-click-toggle",
            "Close on middle click",
            state.preview_middle_click_close,
            |s: &mut SettingsWindowState, _tx| {
                let next = !s.preview_middle_click_close;
                s.set_preview_middle_click(next);
            },
        ),
    )
}

/// The replacement row: one switch, On or Off, with the implicit takeover
/// acknowledgement.
pub(super) fn taskbar_mode_row(state: &SettingsWindowState) -> El {
    // A blocker is shown only when the replacement genuinely cannot run. The
    // switch itself is never disabled: pressing it acknowledges on and retries.
    let description = state
        .takeover_block_reason()
        .unwrap_or("Off keeps the Windows taskbar; On replaces it with the Openotch bar");
    row_with_key(
        "taskbar-mode",
        "Replace Windows taskbar",
        description,
        switch(
            "taskbar-mode-toggle",
            "Replace Windows taskbar",
            state.taskbar_on(),
            |s: &mut SettingsWindowState, _tx| {
                let next = if s.taskbar_on() {
                    crate::config::BarMode::Off
                } else {
                    crate::config::BarMode::Takeover
                };
                s.set_taskbar_mode(next);
            },
        ),
    )
}

/// The all-displays row: one bar per connected monitor.
pub(super) fn taskbar_all_displays_row(state: &SettingsWindowState) -> El {
    let replacement_needs_all = state.taskbar_on() && state.monitors.has_secondary();
    let description = if replacement_needs_all {
        if state.taskbar_all_displays {
            "Replacement needs a bar on every display; turn replacement off to narrow the bar"
        } else {
            "Turn All displays on to replace the Windows taskbar"
        }
    } else {
        "Draw one bar on every connected display"
    };
    let mut control = switch(
        "taskbar-all-displays-toggle",
        "All displays",
        state.taskbar_all_displays,
        |s: &mut SettingsWindowState, _tx| {
            let next = !s.taskbar_all_displays;
            s.set_taskbar_all_displays(next);
        },
    );
    // Only narrowing an active multi-display replacement is refused. Turning
    // All displays back on is always allowed, so the user can satisfy the rule.
    if replacement_needs_all && state.taskbar_all_displays {
        control = control.disabled(true).focusable(false).opacity(0.5);
    }
    row_with_key("taskbar-all-displays", "All displays", description, control)
}

/// The layout row: Windows centred or split.
pub(super) fn taskbar_layout_row(state: &SettingsWindowState) -> El {
    let enabled = state.taskbar_on();
    let description = if enabled {
        "Centre Start, Search and apps, or pin the controls left"
    } else {
        "Turn on the taskbar first"
    };
    let mut control = segmented(
        &[
            components::Segment {
                key: "taskbar-layout-centered",
                label: "Centered",
                selected: state.taskbar_layout == crate::config::TaskbarLayout::Centered,
                enabled,
            },
            components::Segment {
                key: "taskbar-layout-split",
                label: "Split",
                selected: state.taskbar_layout == crate::config::TaskbarLayout::Split,
                enabled,
            },
        ],
        |s: &mut SettingsWindowState, index| {
            s.set_taskbar_layout(if index == 0 {
                crate::config::TaskbarLayout::Centered
            } else {
                crate::config::TaskbarLayout::Split
            });
        },
    );
    if !enabled {
        control = control.opacity(0.5);
    }
    row_with_key("taskbar-layout", "Layout", description, control)
}

/// The Taskbar theme row: follow the notch or pick one of the four bar shells.
pub(super) fn taskbar_theme_row(state: &SettingsWindowState) -> El {
    row_with_key(
        "taskbar-theme",
        "Theme",
        "Which shell the replacing bar draws",
        segmented(
            &[
                components::Segment {
                    key: "taskbar-theme-follow",
                    label: "Follow notch",
                    selected: state.taskbar_theme == BarTheme::FollowNotch,
                    enabled: true,
                },
                components::Segment {
                    key: "taskbar-theme-ios",
                    label: "iOS",
                    selected: state.taskbar_theme == BarTheme::Ios,
                    enabled: true,
                },
                components::Segment {
                    key: "taskbar-theme-material",
                    label: "Material",
                    selected: state.taskbar_theme == BarTheme::Material,
                    enabled: true,
                },
                components::Segment {
                    key: "taskbar-theme-haze",
                    label: "Haze",
                    selected: state.taskbar_theme == BarTheme::Haze,
                    enabled: true,
                },
                components::Segment {
                    key: "taskbar-theme-nothing",
                    label: "Nthing",
                    selected: state.taskbar_theme == BarTheme::Nthing,
                    enabled: true,
                },
            ],
            |s: &mut SettingsWindowState, index| {
                s.set_taskbar_theme(match index {
                    0 => BarTheme::FollowNotch,
                    1 => BarTheme::Ios,
                    2 => BarTheme::Material,
                    3 => BarTheme::Haze,
                    _ => BarTheme::Nthing,
                });
            },
        ),
    )
}

/// The dock size row: small, medium or large resting tiles.
///
/// iOS, Haze and Nothing scale with the chosen size; Material scales its three
/// floating islands and keeps its legacy fixed-height bar.
pub(super) fn taskbar_dock_size_row(state: &SettingsWindowState) -> El {
    let theme = state.resolved_bar_theme();
    let enabled = theme != Theme::Material || state.taskbar_islands;
    let description = if enabled {
        "Small, Medium or Large dock tiles; the peak stays under 96 pt"
    } else {
        "Turn on Three floating islands to resize the Material dock plates"
    };
    let mut control = segmented(
        &[
            components::Segment {
                key: "taskbar-dock-small",
                label: "Small",
                selected: state.taskbar_dock_size == DockSize::Small,
                enabled,
            },
            components::Segment {
                key: "taskbar-dock-medium",
                label: "Medium",
                selected: state.taskbar_dock_size == DockSize::Medium,
                enabled,
            },
            components::Segment {
                key: "taskbar-dock-large",
                label: "Large",
                selected: state.taskbar_dock_size == DockSize::Large,
                enabled,
            },
        ],
        |s: &mut SettingsWindowState, index| {
            s.set_taskbar_dock_size(match index {
                0 => DockSize::Small,
                2 => DockSize::Large,
                _ => DockSize::Medium,
            });
        },
    );
    if !enabled {
        control = control.opacity(0.5);
    }
    row_with_key("taskbar-dock-size", "Dock size", description, control)
}

/// The three-island row: the split dock, or the legacy single pill.
///
/// iOS and Material honour the switch; Haze always draws the islands and
/// Nothing keeps its own split capsules, so those rows say so and stay inert.
pub(super) fn taskbar_islands_row(state: &SettingsWindowState) -> El {
    let theme = state.resolved_bar_theme();
    let enabled = matches!(theme, Theme::Ios | Theme::Material);
    let description = match theme {
        Theme::Ios | Theme::Material => {
            "Start and search, the apps and the tray as three floating islands"
        }
        Theme::Haze => "Haze always draws the three floating islands",
        Theme::Nthing => "Nothing keeps its split app and tray capsules",
    };
    let mut control = switch(
        "taskbar-islands-toggle",
        "Three floating islands",
        state.taskbar_islands,
        |s: &mut SettingsWindowState, _tx| {
            let next = !s.taskbar_islands;
            s.set_taskbar_islands(next);
        },
    );
    if !enabled {
        control = control.disabled(true).focusable(false).opacity(0.5);
    }
    row_with_key(
        "taskbar-islands",
        "Three floating islands",
        description,
        control,
    )
}

/// The Windows tray row: keep or drop the tray, clock and battery cluster.
///
/// iOS (dock and islands), Haze, Nothing and Material islands honour the
/// switch; the legacy Material bar has no tray cluster, so it says so.
pub(super) fn taskbar_tray_row(state: &SettingsWindowState) -> El {
    let theme = state.resolved_bar_theme();
    let enabled = theme != Theme::Material || state.taskbar_islands;
    let description = if enabled {
        "Keep Wi-Fi, volume, battery, clock and notifications beside the dock"
    } else {
        "Turn on Three floating islands to show the tray with the Material bar"
    };
    let mut control = switch(
        "taskbar-tray-toggle",
        "Windows tray",
        state.taskbar_tray,
        |s: &mut SettingsWindowState, _tx| {
            let next = !s.taskbar_tray;
            s.set_taskbar_tray(next);
        },
    );
    if !enabled {
        control = control.disabled(true).focusable(false).opacity(0.5);
    }
    row_with_key("taskbar-tray", "Windows tray", description, control)
}

/// The auto-hide row: the dock peeks, or stays static and reserves its height.
pub(super) fn taskbar_auto_hide_row(state: &SettingsWindowState) -> El {
    let description = if state.taskbar_auto_hide {
        "Slides below the edge on idle; turn off to reserve bottom space"
    } else {
        "Always visible and reserves its height so windows stop above it"
    };
    row_with_key(
        "taskbar-autohide",
        "Auto-hide dock",
        description,
        switch(
            "taskbar-autohide-toggle",
            "Auto-hide dock",
            state.taskbar_auto_hide,
            |s: &mut SettingsWindowState, _tx| {
                let next = !s.taskbar_auto_hide;
                s.set_taskbar_auto_hide(next);
            },
        ),
    )
}

/// The search-affordance row: inline field, compact icon or hidden.
pub(super) fn taskbar_search_affordance_row(state: &SettingsWindowState) -> El {
    row_with_key(
        "taskbar-search",
        "Search control",
        "Show a search field, a search icon, or hide search on the bar",
        segmented(
            &[
                components::Segment {
                    key: "settings-search-field",
                    label: "Field",
                    selected: state.taskbar_search_affordance == SearchAffordance::Field,
                    enabled: true,
                },
                components::Segment {
                    key: "settings-search-icon",
                    label: "Icon",
                    selected: state.taskbar_search_affordance == SearchAffordance::Icon,
                    enabled: true,
                },
                components::Segment {
                    key: "settings-search-hide",
                    label: "Hide",
                    selected: state.taskbar_search_affordance == SearchAffordance::Hide,
                    enabled: true,
                },
            ],
            |s: &mut SettingsWindowState, index| {
                s.set_taskbar_search_affordance(match index {
                    0 => SearchAffordance::Field,
                    1 => SearchAffordance::Icon,
                    _ => SearchAffordance::Hide,
                });
            },
        ),
    )
}

/// The beta acrylic row, with the honest fallback written into its description.
pub(super) fn taskbar_acrylic_row(state: &SettingsWindowState) -> El {
    row_with_key(
        "taskbar-acrylic",
        "Beta acrylic",
        "Uses Windows acrylic when supported; otherwise the glass tint",
        switch(
            "taskbar-acrylic-toggle",
            "Beta acrylic",
            state.taskbar_acrylic,
            |s: &mut SettingsWindowState, _tx| {
                let next = !s.taskbar_acrylic;
                s.set_taskbar_acrylic(next);
            },
        ),
    )
}

/// The Keep-entries stepper: 10 to 200 in steps of 10.
pub(super) fn clipboard_limit_row(state: &SettingsWindowState) -> El {
    row_with_key(
        "clipboard-limit",
        "Keep entries",
        "How much history stays in memory",
        count_stepper(
            "clipboard-limit",
            "Keep entries, decrease",
            "Keep entries, increase",
            state.clipboard_limit,
            |s, delta| {
                s.step_clipboard_limit(delta);
            },
        ),
    )
}

/// The HyperSearch switch row.
pub(super) fn search_hypersearch_row(state: &SettingsWindowState) -> El {
    row_with_key(
        "hypersearch",
        "HyperSearch",
        "Open a global search overlay over apps, files and the web",
        switch(
            "search-hypersearch-toggle",
            "HyperSearch",
            state.search_settings.hypersearch_enabled,
            |s: &mut SettingsWindowState, _tx| {
                let next = !s.search_settings.hypersearch_enabled;
                s.set_hypersearch_enabled(next);
            },
        ),
    )
}

/// The global shortcut row: Alt+Space, live registration status and retry.
pub(super) fn search_shortcut_row(state: &SettingsWindowState) -> El {
    let settings = &state.search_settings;
    let status = state.effective_hotkey_status();
    let description: String = if !settings.hypersearch_enabled {
        String::from("Alt+Space is inactive while HyperSearch is off")
    } else if !settings.global_shortcut_enabled {
        String::from("Alt+Space is off; HyperSearch stays available from its overlay entry")
    } else {
        match &status {
            HotkeyRegistration::Registered => {
                String::from("Alt+Space is registered and toggles HyperSearch")
            }
            HotkeyRegistration::Conflict => String::from(
                "Alt+Space is already used by another app; open HyperSearch from its overlay entry",
            ),
            HotkeyRegistration::Unavailable(reason) => {
                format!("Alt+Space could not be registered: {reason}")
            }
            HotkeyRegistration::Disabled => String::from("Alt+Space is not registered"),
        }
    };
    let failed =
        settings.hypersearch_enabled && settings.global_shortcut_enabled && status.is_failure();
    let mut control = row().gap(st::SWATCH_GAP).items_center().child(
        text(status.label().to_owned())
            .key("search-shortcut-status")
            .font(tokens::CAPTION_TEXT)
            .color(if failed {
                tokens::ACCENT_RED
            } else {
                tokens::TEXT_SECONDARY
            })
            .role("status"),
    );
    if failed {
        control = control.child(retry_hotkey_button());
    }
    control = control.child(switch(
        "search-shortcut-toggle",
        "Global shortcut",
        settings.global_shortcut_enabled,
        |s: &mut SettingsWindowState, _tx| {
            let next = !s.search_settings.global_shortcut_enabled;
            s.set_global_shortcut_enabled(next);
        },
    ));
    row_with_key("shortcut", "Global shortcut", &description, control)
}

/// A secondary Retry button shown when the shortcut registration failed.
fn retry_hotkey_button() -> El {
    pill_button(
        "search-shortcut-retry",
        "Retry",
        "Retry shortcut",
        true,
        PillTone::Neutral,
    )
    .on_press(|s: &mut SettingsWindowState| {
        s.retry_search_hotkey();
    })
}

/// The Files section limit stepper: 1 to 14 results.
pub(super) fn search_file_limit_row(state: &SettingsWindowState) -> El {
    row_with_key(
        "file-limit",
        "File result limit",
        "How many file results can appear in the Files section",
        count_stepper(
            "search-file-limit",
            "File result limit, decrease",
            "File result limit, increase",
            u16::from(state.search_settings.file_limit),
            |s, delta| {
                s.step_search_file_limit(delta);
            },
        ),
    )
}

/// The fixed web engine row: only Google ships in this round.
pub(super) fn search_web_engine_row() -> El {
    status_row(
        "web-engine",
        "Web search engine",
        "Only Google is supported in this version",
        "Google",
    )
}

/// Browser bookmarks in Global search.
pub(super) fn search_bookmarks_row(state: &SettingsWindowState) -> El {
    row_with_key(
        "bookmarks",
        "Search browser bookmarks",
        "Include Chrome and Edge bookmarks in Global results",
        switch(
            "search-bookmarks-toggle",
            "Search browser bookmarks",
            state.search_settings.search_bookmarks,
            |s: &mut SettingsWindowState, _tx| {
                let next = !s.search_settings.search_bookmarks;
                s.set_search_bookmarks(next);
            },
        ),
    )
}

/// Recent apps and files shown for an empty query.
pub(super) fn search_recent_row(state: &SettingsWindowState) -> El {
    row_with_key(
        "recent",
        "Show recent items when empty",
        "Show recent apps and files before you type",
        switch(
            "search-recent-toggle",
            "Show recent items when empty",
            state.search_settings.show_recent_when_empty,
            |s: &mut SettingsWindowState, _tx| {
                let next = !s.search_settings.show_recent_when_empty;
                s.set_search_show_recent(next);
            },
        ),
    )
}

/// Which engine the bar search entry opens.
///
/// HyperSearch is disabled while the overlay itself is off, with the reason
/// written in the row description instead of pretending it can open.
pub(super) fn search_engine_row(state: &SettingsWindowState) -> El {
    let hypersearch_on = state.search_settings.hypersearch_enabled;
    let description = if hypersearch_on {
        "Windows Search opens Win+S; HyperSearch opens the Openotch overlay"
    } else {
        "HyperSearch is off: turn on HyperSearch to use the overlay for bar search"
    };
    row_with_key(
        "search-engine",
        "Search engine",
        description,
        segmented(
            &[
                components::Segment {
                    key: "search-engine-windows",
                    label: "Windows Search",
                    selected: state.search_settings.bar_search_engine == SearchEngine::Windows,
                    enabled: true,
                },
                components::Segment {
                    key: "search-engine-hypersearch",
                    label: "HyperSearch",
                    selected: state.search_settings.bar_search_engine == SearchEngine::HyperSearch,
                    enabled: hypersearch_on,
                },
            ],
            |s: &mut SettingsWindowState, index| {
                s.set_search_engine(if index == 0 {
                    SearchEngine::Windows
                } else {
                    SearchEngine::HyperSearch
                });
            },
        ),
    )
}

/// How confirmed uninstall actions run: directly or through Apps settings.
pub(super) fn search_uninstall_mode_row(state: &SettingsWindowState) -> El {
    row_with_key(
        "uninstall-mode",
        "Uninstall mode",
        "Direct opens the app's uninstaller or MSI removal; Windows Settings opens Apps settings",
        segmented(
            &[
                components::Segment {
                    key: "search-uninstall-direct",
                    label: "Direct",
                    selected: state.search_settings.uninstall_mode == UninstallMode::Direct,
                    enabled: true,
                },
                components::Segment {
                    key: "search-uninstall-windows-settings",
                    label: "Windows Settings",
                    selected: state.search_settings.uninstall_mode
                        == UninstallMode::WindowsSettings,
                    enabled: true,
                },
            ],
            |s: &mut SettingsWindowState, index| {
                s.set_search_uninstall_mode(if index == 0 {
                    UninstallMode::Direct
                } else {
                    UninstallMode::WindowsSettings
                });
            },
        ),
    )
}

/// Capture the Windows key, Win+S and Win+Q while Openotch takeover is active.
///
/// The switch persists the preference; the hook only runs while Openotch
/// replaces the Windows taskbar, and a failed hook install is reported in the
/// row description instead of being hidden.
pub(super) fn search_capture_row(state: &SettingsWindowState) -> El {
    let description = if !state.capture_windows_key {
        String::from(
            "Works while Openotch replaces the Windows taskbar; captures Win, Win+S and Win+Q when on",
        )
    } else {
        match state.win_key_status() {
            HotkeyRegistration::Unavailable(reason) => format!(
                "Capture unavailable: {reason}. Works only while Openotch replaces the Windows taskbar"
            ),
            HotkeyRegistration::Conflict => String::from(
                "Capture unavailable: another app owns the keys. Works only while Openotch replaces the Windows taskbar",
            ),
            HotkeyRegistration::Registered => String::from(
                "Captures the Windows key, Win+S and Win+Q while Openotch replaces the Windows taskbar",
            ),
            HotkeyRegistration::Disabled => String::from(
                "Takes effect while Openotch replaces the Windows taskbar; turn on the taskbar takeover",
            ),
        }
    };
    row_with_key(
        "search-capture",
        "Capture Windows key and Win+S",
        &description,
        switch(
            "search-capture-toggle",
            "Capture Windows key and Win+S",
            state.capture_windows_key,
            |s: &mut SettingsWindowState, _tx| {
                let next = !s.capture_windows_key;
                s.set_capture_windows_key(next);
            },
        ),
    )
}

/// The Clear-history row. Empty history disables the button and says so.
pub(super) fn clipboard_clear_row(state: &SettingsWindowState) -> El {
    let enabled = state.clipboard_items() > 0;
    let description = if enabled {
        "Empty the in-memory clipboard history"
    } else {
        "Nothing copied yet"
    };
    row_with_key(
        "clipboard-clear",
        "Clear history",
        description,
        clear_history_button(enabled),
    )
}

/// A secondary Clear button, muted and unfocusable when there is nothing to
/// clear.
fn clear_history_button(enabled: bool) -> El {
    let mut button = pill_button(
        "settings-clear-history",
        "Clear",
        "Clear",
        enabled,
        PillTone::Neutral,
    );
    if enabled {
        button = button.on_press(|s: &mut SettingsWindowState| {
            s.clear_clipboard();
        });
    }
    button
}

/// The advanced-page diagnostics row. The copy worker decides availability; a
/// headless build has no worker and says so instead of offering a dead button.
pub(super) fn copy_diagnostics_row(state: &SettingsWindowState) -> El {
    let enabled = state.copy_tx.is_some();
    let description = if enabled {
        "Copy a short support block for bug reports"
    } else {
        "Not available in this build"
    };
    row_with_key(
        "copy-diagnostics",
        "Diagnostics",
        description,
        copy_diagnostics_button(enabled),
    )
}

/// The secondary Copy diagnostics button.
fn copy_diagnostics_button(enabled: bool) -> El {
    let mut button = pill_button(
        "settings-copy-diagnostics",
        "Copy diagnostics",
        "Copy diagnostics",
        enabled,
        PillTone::Neutral,
    );
    if enabled {
        button = button.on_press(|s: &mut SettingsWindowState| {
            s.copy_diagnostics();
        });
    }
    button
}

/// The advanced-page reset row. Its description is the state machine's visible
/// state, so the same row says reset, confirm, or done without a second control.
pub(super) fn reset_settings_row(state: &SettingsWindowState) -> El {
    let (description, label, armed) = match state.reset {
        ResetState::Idle => ("Restore every setting to its default", "Reset", false),
        ResetState::Armed { .. } => ("Press again to confirm", "Confirm reset", true),
        ResetState::Confirmed { .. } => ("Settings reset", "Reset", false),
    };
    row_with_key(
        "reset-settings",
        "Reset settings",
        description,
        reset_button(label, armed),
    )
}

/// A destructive secondary button; it turns red while armed.
fn reset_button(label: &'static str, armed: bool) -> El {
    let button = pill_button(
        "settings-reset-settings",
        label,
        label,
        true,
        PillTone::Danger,
    )
    .on_press_tx(|s: &mut SettingsWindowState, tx| {
        s.press_reset(tx);
    });
    if armed {
        button.fill(tokens::SURFACE_HOVER)
    } else {
        button
    }
}

/// One Extras row: a toggle switch bound to a single opt-in flag.
fn extras_toggle_row(
    key: &'static str,
    row_key: &'static str,
    title: &'static str,
    description: &'static str,
    checked: bool,
    on_toggle: impl Fn(&mut SettingsWindowState) + 'static,
) -> El {
    row_with_key(
        row_key,
        title,
        description,
        switch(
            key,
            title,
            checked,
            move |s: &mut SettingsWindowState, _tx| {
                on_toggle(s);
            },
        ),
    )
}

/// Extras: Memory panel gate.
pub(super) fn memory_panel_row(state: &SettingsWindowState) -> El {
    extras_toggle_row(
        "settings-extras-memory-panel",
        "memory-panel",
        "Memory panel",
        "Show the Memory & storage tab in the notch",
        state.extras.memory_panel,
        |s| {
            s.update_extras(|extras| extras.memory_panel = !extras.memory_panel);
        },
    )
}

/// Extras: auto-clean RAM gate.
pub(super) fn memory_auto_clean_row(state: &SettingsWindowState) -> El {
    extras_toggle_row(
        "settings-extras-memory-auto-clean",
        "memory-auto-clean",
        "Auto-clean RAM",
        "Trim memory when usage passes the threshold",
        state.extras.memory_auto_clean,
        |s| {
            s.update_extras(|extras| extras.memory_auto_clean = !extras.memory_auto_clean);
        },
    )
}

/// Extras: auto-clean threshold stepper, clamped to 50..=95 percent.
pub(super) fn memory_auto_threshold_row(state: &SettingsWindowState) -> El {
    row_with_key(
        "memory-auto-threshold",
        "Auto-clean threshold",
        "Memory usage that triggers auto-clean",
        stepper_value(
            "extras-memory-auto-threshold",
            "Auto-clean threshold, decrease",
            "Auto-clean threshold, increase",
            format!("{}%", state.extras.memory_auto_threshold),
            |s, delta| {
                s.step_memory_auto_threshold(delta);
            },
        ),
    )
}

/// Extras: storage cleaner gate.
pub(super) fn storage_cleaner_row(state: &SettingsWindowState) -> El {
    extras_toggle_row(
        "settings-extras-storage-cleaner",
        "storage-cleaner",
        "Storage cleaner",
        "Scan and clear temporary caches",
        state.extras.storage_cleaner,
        |s| {
            s.update_extras(|extras| extras.storage_cleaner = !extras.storage_cleaner);
        },
    )
}

/// Extras: Shelf tile view gate.
pub(super) fn shelf_tiles_row(state: &SettingsWindowState) -> El {
    extras_toggle_row(
        "settings-extras-shelf-tiles",
        "shelf-tiles",
        "Shelf tile view",
        "Show shelf files as a paged grid of tiles",
        state.extras.shelf_tiles,
        |s| {
            s.update_extras(|extras| extras.shelf_tiles = !extras.shelf_tiles);
        },
    )
}

/// Extras: clipboard categories gate.
pub(super) fn clipboard_categories_row(state: &SettingsWindowState) -> El {
    extras_toggle_row(
        "settings-extras-clipboard-categories",
        "clipboard-categories",
        "Clipboard categories",
        "Filter clipboard history by type and pinned items",
        state.extras.clipboard_categories,
        |s| {
            s.update_extras(|extras| extras.clipboard_categories = !extras.clipboard_categories);
        },
    )
}

/// Extras: clipboard manager shortcut gate.
pub(super) fn clipboard_manager_row(state: &SettingsWindowState) -> El {
    extras_toggle_row(
        "settings-extras-clipboard-manager",
        "clipboard-manager",
        "Clipboard manager shortcut",
        "Open clipboard history from a global shortcut",
        state.extras.clipboard_manager,
        |s| {
            s.update_extras(|extras| extras.clipboard_manager = !extras.clipboard_manager);
        },
    )
}

/// Extras: Quick Look previews gate.
pub(super) fn quick_look_row(state: &SettingsWindowState) -> El {
    extras_toggle_row(
        "settings-extras-quick-look",
        "quick-look",
        "Quick Look previews",
        "Preview files with Space without opening them",
        state.extras.quick_look,
        |s| {
            s.update_extras(|extras| extras.quick_look = !extras.quick_look);
        },
    )
}

/// Extras: wallpaper picker gate.
pub(super) fn wallpaper_picker_row(state: &SettingsWindowState) -> El {
    extras_toggle_row(
        "settings-extras-wallpaper-picker",
        "wallpaper-picker",
        "Wallpaper picker",
        "Choose desktop wallpapers from a thumbnail grid",
        state.extras.wallpaper_picker,
        |s| {
            s.update_extras(|extras| extras.wallpaper_picker = !extras.wallpaper_picker);
        },
    )
}

/// Extras: live video wallpaper gate.
pub(super) fn live_wallpaper_row(state: &SettingsWindowState) -> El {
    extras_toggle_row(
        "settings-extras-live-wallpaper",
        "live-wallpaper",
        "Live video wallpaper",
        "Play a video behind the desktop (paused when covered)",
        state.extras.live_wallpaper,
        |s| {
            s.update_extras(|extras| extras.live_wallpaper = !extras.live_wallpaper);
        },
    )
}

/// Extras: quick commands gate.
pub(super) fn quick_commands_row(state: &SettingsWindowState) -> El {
    extras_toggle_row(
        "settings-extras-quick-commands",
        "quick-commands",
        "Quick commands",
        "Math, units and commands in HyperSearch",
        state.extras.quick_commands,
        |s| {
            s.update_extras(|extras| extras.quick_commands = !extras.quick_commands);
        },
    )
}

/// Extras: system widgets gate.
pub(super) fn system_widgets_row(state: &SettingsWindowState) -> El {
    extras_toggle_row(
        "settings-extras-system-widgets",
        "system-widgets",
        "System widgets",
        "CPU, memory, disk and network widgets",
        state.extras.system_widgets,
        |s| {
            s.update_extras(|extras| extras.system_widgets = !extras.system_widgets);
        },
    )
}

/// Extras: weather widget gate.
pub(super) fn weather_row(state: &SettingsWindowState) -> El {
    extras_toggle_row(
        "settings-extras-weather",
        "weather",
        "Weather",
        "Show the weather widget in the notch",
        state.extras.weather,
        |s| {
            s.update_extras(|extras| extras.weather = !extras.weather);
        },
    )
}

/// Extras: weather city field, committed on Enter or blur.
pub(super) fn weather_city_row(state: &SettingsWindowState) -> El {
    let input = text_input(&state.weather_city_input, st::TEXT_INPUT_TEXT)
        .key("settings-extras-weather-city")
        .size(st::ACCENT_HEX_INPUT_WIDTH, st::TEXT_INPUT_HEIGHT)
        .radius(st::TEXT_INPUT_RADIUS)
        .fill(st::TEXT_INPUT_FILL)
        .border(st::CARD_BORDER_WIDTH, st::CARD_BORDER)
        .px(st::TEXT_INPUT_PADDING_X)
        .single_line()
        .align_y(Align::Center)
        .placeholder("City", tokens::TEXT_FAINT)
        .label_static("Weather city")
        .on_edit(|s: &mut SettingsWindowState| &mut s.weather_city_input)
        .on_input_key(|s: &mut SettingsWindowState, event, _tx| {
            if event.key != Key::Enter {
                return false;
            }
            s.commit_weather_city();
            true
        })
        .on_focus_change(|s: &mut SettingsWindowState, focused, _tx| {
            if !focused {
                s.commit_weather_city();
            }
        });
    row_with_key(
        "weather-city",
        "Weather city",
        "City for the weather widget; empty uses your location",
        input,
    )
}

/// Extras: GitHub contributions gate.
pub(super) fn github_row(state: &SettingsWindowState) -> El {
    extras_toggle_row(
        "settings-extras-github",
        "github",
        "GitHub contributions",
        "Show your GitHub contribution graph",
        state.extras.github,
        |s| {
            s.update_extras(|extras| extras.github = !extras.github);
        },
    )
}

/// Extras: GitHub user field, committed on Enter or blur.
pub(super) fn github_user_row(state: &SettingsWindowState) -> El {
    let input = text_input(&state.github_user_input, st::TEXT_INPUT_TEXT)
        .key("settings-extras-github-user")
        .size(st::ACCENT_HEX_INPUT_WIDTH, st::TEXT_INPUT_HEIGHT)
        .radius(st::TEXT_INPUT_RADIUS)
        .fill(st::TEXT_INPUT_FILL)
        .border(st::CARD_BORDER_WIDTH, st::CARD_BORDER)
        .px(st::TEXT_INPUT_PADDING_X)
        .single_line()
        .align_y(Align::Center)
        .placeholder("GitHub username", tokens::TEXT_FAINT)
        .label_static("GitHub user")
        .on_edit(|s: &mut SettingsWindowState| &mut s.github_user_input)
        .on_input_key(|s: &mut SettingsWindowState, event, _tx| {
            if event.key != Key::Enter {
                return false;
            }
            s.commit_github_user();
            true
        })
        .on_focus_change(|s: &mut SettingsWindowState, focused, _tx| {
            if !focused {
                s.commit_github_user();
            }
        });
    row_with_key(
        "github-user",
        "GitHub user",
        "GitHub username for the contributions graph",
        input,
    )
}

/// Extras: AI usage monitor gate.
pub(super) fn ai_usage_row(state: &SettingsWindowState) -> El {
    extras_toggle_row(
        "settings-extras-ai-usage",
        "ai-usage",
        "AI usage monitor",
        "Show local AI token usage in the notch",
        state.extras.ai_usage,
        |s| {
            s.update_extras(|extras| extras.ai_usage = !extras.ai_usage);
        },
    )
}

/// Extras: media lyrics gate.
pub(super) fn media_lyrics_row(state: &SettingsWindowState) -> El {
    extras_toggle_row(
        "settings-extras-media-lyrics",
        "media-lyrics",
        "Media lyrics",
        "Fetch synced lyrics for the playing track",
        state.extras.media_lyrics,
        |s| {
            s.update_extras(|extras| extras.media_lyrics = !extras.media_lyrics);
        },
    )
}

/// Extras: to-do and reminders gate.
pub(super) fn todo_row(state: &SettingsWindowState) -> El {
    extras_toggle_row(
        "settings-extras-todo",
        "todo",
        "To-do & reminders",
        "Keep a local to-do list and reminders",
        state.extras.todo,
        |s| {
            s.update_extras(|extras| extras.todo = !extras.todo);
        },
    )
}

/// Extras: screenshot and colour picker gate.
pub(super) fn capture_tools_row(state: &SettingsWindowState) -> El {
    extras_toggle_row(
        "settings-extras-capture-tools",
        "capture-tools",
        "Screenshot & colour picker",
        "Take screenshots, pick colours and annotate",
        state.extras.capture_tools,
        |s| {
            s.update_extras(|extras| extras.capture_tools = !extras.capture_tools);
        },
    )
}

/// Extras: dock extras gate.
pub(super) fn dock_extras_row(state: &SettingsWindowState) -> El {
    extras_toggle_row(
        "settings-extras-dock-extras",
        "dock-extras",
        "Dock extras",
        "Add dock magnification, Recycle Bin and window hotkeys",
        state.extras.dock_extras,
        |s| {
            s.update_extras(|extras| extras.dock_extras = !extras.dock_extras);
        },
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
    stepper_value(
        key,
        decrease_label,
        increase_label,
        format!("{value} ms"),
        on_step,
    )
}

/// A `- value +` stepper with a mono count readout sized to its digits.
fn count_stepper(
    key: &'static str,
    decrease_label: &'static str,
    increase_label: &'static str,
    value: u16,
    on_step: impl Fn(&mut SettingsWindowState, i32) + 'static,
) -> El {
    stepper_value(
        key,
        decrease_label,
        increase_label,
        value.to_string(),
        on_step,
    )
}

/// A `- value +` stepper with a mono readout in a compact value pill.
fn stepper_value(
    key: &'static str,
    decrease_label: &'static str,
    increase_label: &'static str,
    value: String,
    on_step: impl Fn(&mut SettingsWindowState, i32) + 'static,
) -> El {
    let on_step: Rc<StepFn> = Rc::new(on_step);
    let on_decrease = Rc::clone(&on_step);
    let on_increase = Rc::clone(&on_step);
    row()
        .key(format!("settings-{key}-stepper"))
        .gap(st::STEPPER_GAP)
        .items_center()
        .child(
            el().key(format!("settings-{key}-decrease"))
                .size(st::STEPPER_BUTTON_SIZE, st::STEPPER_BUTTON_SIZE)
                .radius(st::STEPPER_BUTTON_RADIUS)
                .fill(st::BUTTON_FILL)
                .border(st::CARD_BORDER_WIDTH, st::CARD_BORDER)
                .hover(tokens::RAIL_HOVER)
                .role("button")
                .label_static(decrease_label)
                .focusable(true)
                .on_press(move |s: &mut SettingsWindowState| on_decrease(s, -1))
                .center()
                .child(
                    text("-")
                        .font(st::ROW_TITLE_TEXT)
                        .color(tokens::TEXT_PRIMARY),
                ),
        )
        .child(value_pill(
            format!("settings-{key}-value-pill"),
            Some(format!("settings-{key}-value")),
            &value,
            tokens::TEXT_PRIMARY,
        ))
        .child(
            el().key(format!("settings-{key}-increase"))
                .size(st::STEPPER_BUTTON_SIZE, st::STEPPER_BUTTON_SIZE)
                .radius(st::STEPPER_BUTTON_RADIUS)
                .fill(st::BUTTON_FILL)
                .border(st::CARD_BORDER_WIDTH, st::CARD_BORDER)
                .hover(tokens::RAIL_HOVER)
                .role("button")
                .label_static(increase_label)
                .focusable(true)
                .on_press(move |s: &mut SettingsWindowState| on_increase(s, 1))
                .center()
                .child(
                    text("+")
                        .font(st::ROW_TITLE_TEXT)
                        .color(tokens::TEXT_PRIMARY),
                ),
        )
}
