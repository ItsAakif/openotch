//! The shared panel host, shell and popovers.
//!
//! One host places and sizes every flyout panel above its anchor, paints the
//! shell from panel tokens and builds the shared Start, Search, Quick Settings,
//! notification, calendar and overflow bodies. The island view and later
//! non-island themes call the same panel entry point.

use openotch_ui::rune::tok::TextStyle;
use openotch_ui::rune::{Align, Color, El, el, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens};

use super::flyout::{FlyoutEvent, FlyoutKind, step as flyout_step};
use super::geometry::{Rect, Size};
use super::state::{Event, State, step as visibility_step};
use super::{BarMode, BarState, StartPage};

mod host;
mod overflow;
mod popovers;
mod shell;
mod tray_overflow;

pub(crate) use host::{
    PanelAlign, PanelHost, PanelRoom, anchor_for_kind, panel_display, panel_room, panel_size,
    start_panel_rect,
};
pub(crate) use overflow::notice_banner;
#[cfg(test)]
pub(crate) use overflow::overflow_plan;
#[cfg(test)]
pub(crate) use popovers::app_menu_geometry;
pub(crate) use popovers::{account_menu, context_menu, jump_menu, preview};
pub(crate) use shell::{PopoverClip, popover_surface};

/// The open flyout panel, placed above its host anchor.
pub(crate) fn panel(state: &BarState, bar: &BarTokens, host: &PanelHost) -> Option<El> {
    let kind = state.flyout.kind()?;
    let panel = state.tokens().panel();
    let safe_display = panel_display(host.display);
    let room = panel_room(host.anchor, safe_display);
    let (width, height) = panel_size(state, &panel, kind, host, room);
    let size = Size { width, height };
    let placed = anchor_for_kind(kind, safe_display, size, host);
    let body = match kind {
        FlyoutKind::Start => super::start::start_panel(state, bar, room),
        FlyoutKind::Spotlight => super::search::search_panel(state, bar, room),
        FlyoutKind::QuickSettings => super::control_centre::control_centre(state, bar, size.width),
        FlyoutKind::Notifications | FlyoutKind::Calendar => {
            super::notification_centre::centre_panel(state, bar, &panel, room)
        }
        FlyoutKind::Overflow => overflow::overflow_panel(state, bar, &panel, host.anchor.width),
        FlyoutKind::TrayOverflow => tray_overflow::tray_overflow_panel(state, bar, &panel),
        FlyoutKind::Clipboard => return None,
    };
    Some(shell::panel_shell(
        &panel,
        bar,
        placed,
        kind,
        body,
        state.native_glass_available(),
        state.fixture_glass(),
    ))
}

/// Open one of the panels, replacing any open flyout.
///
/// Opening Quick Settings asks the media, network, Wi-Fi and Bluetooth workers
/// for one fresh snapshot; no flyout arms a timer and the minute poll never
/// refreshes media.
pub(crate) fn open_panel(state: &mut BarState, kind: FlyoutKind, anchor: Rect) {
    state.arm_focus();
    // A panel owns the bar while it is open: a resting Peek bar must come back
    // on screen instead of closing the new flyout on the next poll. The existing
    // visibility machine keeps Off hidden and leaves a disabled bar untouched;
    // when the bar returns from Peek with auto-hide on, poll slides it back once
    // the flyout closes while the pointer is still gone.
    if state.mode != BarMode::Off {
        let (next, effects) =
            visibility_step(state.visibility, Event::Hover(true), state.auto_hide);
        if effects.changed {
            if state.visibility == State::Peek && state.auto_hide {
                state.flyout_deferred_peek = true;
            }
            state.visibility = next;
        }
    }
    let (next, _) = flyout_step(&state.flyout, FlyoutEvent::Open(kind, anchor));
    state.flyout = next;
    state.hovered = None;
    state.menu = None;
    state.start_focus = None;
    state.close_power_menu();
    state.close_account_menu();
    if state.wifi_watching || state.wifi_password.open || state.quick_page == super::QuickPage::Wifi
    {
        super::control_centre::stop_wifi_watch(state);
    }
    if state.bluetooth_watching || state.quick_page == super::QuickPage::Bluetooth {
        super::control_centre::stop_bluetooth_watch(state);
    }
    state.wifi_connecting = None;
    state.quick_page = super::QuickPage::Root;
    state.wifi_focus = None;
    state.bluetooth_focus = None;
    if kind == FlyoutKind::TrayOverflow {
        state.tray_overflow.open();
    } else if state.tray_overflow.clear_transient() {
        // The tray-overflow cursor and notice never linger under another panel.
    }
    if kind == FlyoutKind::Start {
        state.start_page = StartPage::Home;
        state.reset_search_for_start();
        state.load_panel_search();
        if !state.search_text.trim().is_empty() {
            let text = state.search_text.clone();
            state.apply_search_event(crate::search::SearchUiEvent::EditQuery(text));
        }
        let _ = state.ensure_surface_icons();
    }
    if kind == FlyoutKind::QuickSettings {
        state.tray.request_media();
        state.tray.request_network();
        state.tray.request_wifi();
        state.tray.request_bluetooth();
    }
    if kind == FlyoutKind::Notifications || kind == FlyoutKind::Calendar {
        state.centre_month = super::notification_centre::today_month(state.today_ymd);
    }
}

/// Toggle the hidden-icons tray-overflow flyout from any chevron.
///
/// Pressing a chevron while its own overflow flyout is open closes it with
/// the same cleanup as Escape: the flyout closes, the tray cursor and notices
/// clear, and the focus lease releases without requesting a worker refresh.
/// Any other flyout (or a closed bar) opens a fresh tray-overflow panel and
/// requests its one refresh through [`open_panel`].
pub(crate) fn toggle_tray_overflow(state: &mut BarState, anchor: Rect) {
    if state.flyout.kind() == Some(FlyoutKind::TrayOverflow) {
        state.flyout.close();
        state.tray_overflow.clear_transient();
        state.release_focus();
    } else {
        open_panel(state, FlyoutKind::TrayOverflow, anchor);
    }
}

/// A panel header with explicit height and title/meta type tokens.
///
/// The Start family, search, overflow and combined centre choose their own
/// height and display type through this entry point without matching a theme.
pub(crate) fn panel_header_styled(
    bar: &BarTokens,
    height: f32,
    gap: f32,
    title: &str,
    title_text: TextStyle,
    meta_text: TextStyle,
    meta: Option<String>,
) -> El {
    let mut header = row()
        .w_full()
        .h(height)
        .items_center()
        .gap(gap)
        .child(text(title.to_owned()).font(title_text).color(bar.text));
    if let Some(meta) = meta {
        header = header.child(
            text(meta)
                .font(meta_text)
                .color(bar.text_secondary)
                .grow(1.0)
                .align(Align::End)
                .truncate(),
        );
    }
    header
}

/// The ink of an explicit keyboard focus ring on a row or cell.
///
/// A theme with a focus-ring colour paints that colour; otherwise the theme's
/// live accent stays the measured focus ink.
pub(crate) fn focus_ink(bar: &BarTokens, panel: &PanelTokens) -> Color {
    panel.focus_ring_color.unwrap_or(bar.accent)
}

/// A centred empty or error line inside a panel.
pub(super) fn empty_note(bar: &BarTokens, panel: &PanelTokens, note: String) -> El {
    el().w_full()
        .h(panel.empty)
        .center()
        .child(text(note).font(panel.empty_text).color(bar.text_secondary))
}
