//! The shared bar view and the four theme bodies.
//!
//! The view is pure: it reads `BarState` and returns an element tree. Only the
//! app targets, the system targets and the bar body are hit regions; the rest
//! of the display stays click-through because the overlay uses
//! `OverlayInput::Regions`. The bar never requests keys and never takes focus.

use openotch_platform::taskbar::AppEntry;
use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{Cx, El, Icon, SurfaceFit, WindowBackdrop, col, el, icon, text};
use openotch_ui::theme::{BarTokens, Theme};
use openotch_ui::{icons_haze, icons_ios, icons_material, icons_nothing, tokens};

use super::state::{Event, State, step};
use super::{BarState, ShellAction};

mod haze;
mod ios;
mod material;
mod nothing;

/// Build the bar view for the full overlay canvas.
pub fn view(state: &BarState, cx: &mut Cx<BarState>) -> El {
    cx.reduced_motion(state.reduce_motion);
    let bar = state.tokens().bar();
    // Acrylic is an explicit beta opt-in and only when DWM reports support;
    // otherwise the theme's measured tint-and-rim glass is the fallback.
    let acrylic = state.acrylic && cx.window_backdrop_supported(WindowBackdrop::Acrylic);
    let body = match state.theme {
        Theme::Ios => ios::body(state, &bar, acrylic),
        Theme::Material => material::body(state, &bar),
        Theme::Haze => haze::body(state, &bar),
        Theme::Nothing => nothing::body(state, &bar),
    };
    let mut body = body
        .key("bar-body")
        .hit()
        .opacity(if state.visibility == State::Peek {
            tokens::BAR_PEEK_OPACITY
        } else {
            1.0
        })
        .on_hover_change(move |s: &mut BarState, inside, tx| {
            let (next, effects) = step(s.visibility, Event::Hover(inside), s.auto_hide);
            if effects.changed {
                s.visibility = next;
                s.hovered = None;
                if !s.reduce_motion {
                    tx.animated();
                }
            }
        });
    if let Some(notice) = &state.notice {
        body = body.help(notice.clone());
    }
    col()
        .w_full()
        .h_full()
        .items_center()
        .justify_end()
        .pb(state.edge_inset)
        .child(body)
}

/// The body fill for a glass theme, switching to the thinner acrylic tint when
/// DWM can blur behind it.
pub(super) fn glass_body(bar: &BarTokens, acrylic: bool) -> openotch_ui::rune::Color {
    if bar.glass && acrylic {
        tokens::BAR_ACRYLIC_BODY
    } else {
        bar.body
    }
}

/// The Start and Search glyphs for the bar's theme.
pub(super) fn system_glyphs(theme: Theme) -> (&'static Icon, &'static Icon) {
    match theme {
        Theme::Ios => (&icons_ios::GRID_ICON, &icons_ios::GLOBE_ICON),
        Theme::Material => (&icons_material::MORE, &icons_material::GLOBE),
        Theme::Haze => (&icons_haze::MORE, &icons_haze::GLOBE),
        Theme::Nothing => (&icons_nothing::MORE, &icons_nothing::GLOBE),
    }
}

/// A short, honest window state for the accessible label.
pub(super) fn app_label(entry: &AppEntry) -> String {
    let count = entry.windows.len();
    let minimized = entry.windows.iter().any(|window| window.minimized);
    let status = if count > 1 {
        if minimized {
            format!("{count} windows, one minimized")
        } else {
            format!("{count} windows")
        }
    } else if minimized {
        String::from("Minimized")
    } else if entry.running {
        String::from("Running")
    } else if entry.pinned {
        String::from("Pinned")
    } else {
        String::from("Not running")
    };
    format!("{}: {status}", entry.name)
}

/// One program icon, or the monogram fallback for a missing or monochrome slot.
pub(super) fn program_icon(
    state: &BarState,
    index: usize,
    entry: &AppEntry,
    bar: &BarTokens,
) -> El {
    let size = bar.icon_size;
    let frame = el().size(size, size).center();
    if bar.monochrome {
        return frame.child(
            text(initial(entry))
                .font(tokens::BAR_NOTHING_LABEL_TEXT)
                .color(bar.text),
        );
    }
    if let Some(pixels) = state.apps.icon(index) {
        return frame.child(el().w_full().h_full().pixels_fit(pixels, SurfaceFit::Fit));
    }
    frame
        .radius(size * tokens::BAR_MONOGRAM_RADIUS_FACTOR)
        .fill(bar.accent.alpha(tokens::CHIP_TINT_ALPHA))
        .center()
        .child(
            text(initial(entry))
                .font(tokens::BAR_LABEL_TEXT)
                .color(bar.accent),
        )
}

/// The uppercase first letter of an app name.
fn initial(entry: &AppEntry) -> String {
    entry.name.chars().next().map_or_else(
        || String::from("?"),
        |letter| letter.to_uppercase().collect(),
    )
}

/// Make one app target pressable, focusable and magnifying.
pub(super) fn app_button(
    state: &BarState,
    index: usize,
    entry: &AppEntry,
    bar: &BarTokens,
    target: El,
) -> El {
    let hwnd = entry.windows.first().map_or(0, |window| window.hwnd);
    let app = entry.id.clone();
    target
        .key(format!("bar-app-{index}"))
        .hit()
        .role("button")
        .label(app_label(entry))
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .scale(if state.hovered == Some(index) {
            tokens::BAR_MAGNIFY
        } else {
            1.0
        })
        .scale_motion(motion::POP)
        .on_press(move |s: &mut BarState| activate(s, app.clone(), hwnd))
        .on_hover_change(move |s: &mut BarState, inside, _tx| {
            if inside {
                s.hovered = Some(index);
            } else if s.hovered == Some(index) {
                s.hovered = None;
            }
        })
}

/// Send one activation command to the app worker.
fn activate(state: &mut BarState, app: openotch_platform::taskbar::AppId, hwnd: i64) {
    if hwnd == 0 {
        state.notice = Some(String::from("This app has no window to activate"));
        return;
    }
    match &state.apps_tx {
        Some(apps_tx) => {
            if apps_tx
                .send(openotch_platform::taskbar::AppsCommand::Activate { app, hwnd })
                .is_err()
            {
                state.notice = Some(String::from("The app worker has stopped"));
            }
        }
        None => state.notice = Some(String::from("App activation is unavailable in this run")),
    }
}

/// A square Start or Search target.
pub(super) fn system_target(
    bar: &BarTokens,
    surface: openotch_ui::rune::Color,
    glyph: &'static Icon,
    label: &'static str,
    action: ShellAction,
) -> El {
    el().size(tokens::BAR_SYSTEM_TARGET, tokens::BAR_SYSTEM_TARGET)
        .key(if action == ShellAction::Start {
            "bar-start"
        } else {
            "bar-search"
        })
        .radius(bar.tile_radius)
        .fill(surface)
        .hit()
        .center()
        .role("button")
        .label_static(label)
        .focusable(true)
        .hover(bar.hover)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .on_press(move |s: &mut BarState| request_shell(s, action))
        .child(icon(glyph, tokens::BAR_SYSTEM_GLYPH).color(bar.text))
}

/// Ask the native shell worker for one action, or name why it is unavailable.
fn request_shell(state: &mut BarState, action: ShellAction) {
    match &state.shell_tx {
        Some(shell_tx) => {
            if shell_tx.send(action).is_err() {
                state.notice = Some(String::from("The shell action worker has stopped"));
            }
        }
        None => {
            state.notice = Some(String::from(
                "The native shell action is unavailable in this run",
            ));
        }
    }
}

/// The clock plus date column used by every tray.
pub(super) fn clock_column(state: &BarState, bar: &BarTokens, ampm: bool) -> El {
    let time = if ampm {
        state.clock_ampm.clone()
    } else {
        state.clock_label.clone()
    };
    col()
        .items_start()
        .justify_center()
        .gap(tokens::BAR_LABEL_GAP)
        .child(
            text(time)
                .key("bar-clock")
                .font(bar.clock_text)
                .color(bar.text),
        )
        .child(
            text(state.date_label.clone())
                .key("bar-date")
                .font(tokens::BAR_DATE_TEXT)
                .color(bar.text_secondary)
                .truncate(),
        )
}

/// A running-state dot; Nothing keeps the only red.
pub(super) fn live_dot(bar: &BarTokens) -> El {
    el().size(tokens::BAR_DOT, tokens::BAR_DOT)
        .radius(tokens::BAR_DOT / 2.0)
        .fill(bar.live)
}

/// A short accent underline under the focused or running app.
pub(super) fn underline(fill: openotch_ui::rune::Color) -> El {
    el().w(tokens::BAR_UNDERLINE_WIDTH)
        .h(tokens::BAR_UNDERLINE_HEIGHT)
        .radius(tokens::BAR_UNDERLINE_HEIGHT / 2.0)
        .fill(fill)
}

/// The app roster summary for an empty or unavailable bar.
pub(super) fn roster_note(state: &BarState) -> String {
    if let Some(reason) = state.apps.error.as_deref() {
        return String::from(reason);
    }
    String::from("No open apps")
}

/// Whether the bar should draw its honest note instead of app targets.
pub(super) fn roster_empty(state: &BarState) -> bool {
    state.apps.snapshot.apps.is_empty()
}

/// The snapshot index of the active app: the first entry with a window.
///
/// Stage A sorts entries by first-seen z-order and each app's windows by
/// foreground order, so the first app with a window is the most recently
/// focused one. The bar draws a short accent underline under it.
pub(super) fn active(state: &BarState) -> Option<usize> {
    state
        .apps
        .snapshot
        .apps
        .iter()
        .position(|app| !app.windows.is_empty())
}

/// The snapshot indices the bar draws, in pinned-first order.
pub(super) fn ordered(state: &BarState) -> Vec<usize> {
    state.apps.ordered()
}

/// The app entry at a snapshot index.
pub(super) fn entry(state: &BarState, index: usize) -> Option<&AppEntry> {
    state.apps.snapshot.apps.get(index)
}
