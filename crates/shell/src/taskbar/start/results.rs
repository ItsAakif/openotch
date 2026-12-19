//! Shared app-row helpers for Start's All apps page.
//!
//! The unified engine owns search result rows in `crate::search`; this module
//! keeps only the running-roster/catalog row helpers the All apps grid uses.

use openotch_ui::rune::{El, el, text};
use openotch_ui::theme::{BarTokens, PanelTokens};

use super::super::view::{activate, program_icon_by_id, program_icon_sized};
use super::super::{AppHit, BarState};
use super::plan::{StartPin, StartPinSource};

/// The stable element key for one app-grid row.
pub(crate) fn hit_key(prefix: &str, hit: AppHit) -> String {
    match hit {
        AppHit::Running(index) => format!("{prefix}-{index}"),
        AppHit::Catalog(index) => format!("{prefix}-catalog-{index}"),
    }
}

/// Launch the app named by one app-grid hit.
pub(crate) fn activate_hit(state: &mut BarState, hit: AppHit) {
    match hit {
        AppHit::Running(index) => {
            let Some((id, hwnd)) = state.apps.snapshot.apps.get(index).map(|app| {
                (
                    app.id.clone(),
                    app.windows.first().map_or(0, |window| window.hwnd),
                )
            }) else {
                return;
            };
            activate(state, id, hwnd);
            state.start_focus = None;
        }
        AppHit::Catalog(index) => {
            let Some(id) = state.catalog.entry(index).map(|entry| entry.id.clone()) else {
                return;
            };
            if state.launch_catalog(&id) {
                state.flyout.close();
                state.close_power_menu();
                state.close_account_menu();
                state.start_focus = None;
            }
        }
    }
}

/// Launch one resolved Start pin: catalog entries close the panel, running
/// roster entries activate their first window.
pub(super) fn activate_pin(state: &mut BarState, pin: &StartPin) {
    match pin.source {
        StartPinSource::Catalog => {
            if state.launch_catalog(&pin.id) {
                state.flyout.close();
                state.close_power_menu();
                state.close_account_menu();
                state.start_focus = None;
            }
        }
        StartPinSource::Running(index) => {
            let Some((id, hwnd)) = state.apps.snapshot.apps.get(index).map(|app| {
                (
                    app.id.clone(),
                    app.windows.first().map_or(0, |window| window.hwnd),
                )
            }) else {
                return;
            };
            activate(state, id, hwnd);
            state.start_focus = None;
        }
    }
}

/// The icon for one app-grid hit, resolved by app id through the unified cache.
///
/// A catalog-only row and a running row with the same id resolve the same book
/// entry (the roster icon wins when both exist).
pub(super) fn hit_icon(state: &BarState, hit: AppHit, bar: &BarTokens, size: f32) -> Option<El> {
    match hit {
        AppHit::Running(index) => state
            .apps
            .snapshot
            .apps
            .get(index)
            .map(|app| program_icon_sized(state, app, bar, size)),
        AppHit::Catalog(index) => state
            .catalog
            .entry(index)
            .map(|entry| program_icon_by_id(state, &entry.id, false, bar, size)),
    }
}

/// A centred empty line inside an All apps list.
pub(super) fn empty_note(bar: &BarTokens, panel: &PanelTokens, note: String) -> El {
    el().w_full()
        .grow(1.0)
        .min_h(panel.empty)
        .center()
        .child(text(note).font(panel.empty_text).color(bar.text_secondary))
}
