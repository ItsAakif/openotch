//! Shared app-row helpers for Start's All apps page.
//!
//! The unified engine owns search result rows in `crate::search`; this module
//! keeps only the running-roster/catalog row helpers the All apps grid uses.

use openotch_ui::icons;
use openotch_ui::rune::{El, SurfaceFit, el, icon, text};
use openotch_ui::theme::{BarTokens, PanelTokens};

use super::super::view::{activate, program_icon_sized};
use super::super::{AppHit, BarState};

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

/// One catalog entry's artwork, or the neutral folder fallback.
pub(super) fn catalog_icon(state: &BarState, index: usize, bar: &BarTokens, size: f32) -> El {
    let frame = el().size(size, size).center();
    if let Some(pixels) = state.catalog.icon(index) {
        return frame.child(el().w_full().h_full().pixels_fit(pixels, SurfaceFit::Fit));
    }
    frame.child(icon(&icons::FOLDER, size).color(bar.text_secondary))
}

/// The icon for one app-grid hit: running artwork or catalog artwork.
pub(super) fn hit_icon(state: &BarState, hit: AppHit, bar: &BarTokens, size: f32) -> Option<El> {
    match hit {
        AppHit::Running(index) => state
            .apps
            .snapshot
            .apps
            .get(index)
            .map(|app| program_icon_sized(state, index, app, bar, size)),
        AppHit::Catalog(index) => state
            .catalog
            .entry(index)
            .map(|_| catalog_icon(state, index, bar, size)),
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
