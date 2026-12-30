//! The shared Quick Settings parity tile grid.
//!
//! Every theme paints the same two-column by three-row grid of six 64 DIP
//! feature tiles. Each tile has a 40 DIP round icon action: on Wi-Fi and
//! Bluetooth it toggles the radio (optimistic, four-second one-shot confirm or
//! rollback) and on the feature tiles it runs the feature command. Wi-Fi and
//! Bluetooth add a 14 DIP trailing chevron that flips up while their inline
//! detail card is expanded; pressing the tile body or chevron expands,
//! switches or collapses the inline detail card inside the same panel. No
//! theme matches and no dead placeholder slot exists.

use openotch_ui::haze_tokens;
use openotch_ui::icons;
use openotch_ui::rune::{El, Tx, col, el, icon, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens};
use openotch_ui::tokens;

use super::super::{BarState, QuickPage};
use super::collapse_detail;
use super::features::{self, QuickFeature};

/// The parity tile grid: two columns across three rows of feature tiles.
pub(super) fn tiles(state: &BarState, bar: &BarTokens, panel: &PanelTokens) -> El {
    let quick = &panel.quick;
    let columns = quick.columns.max(1);
    let mut grid = col().w_full().key("control-tiles").gap(quick.tile_gap);
    for row_index in 0..quick.grid_rows {
        let mut line = row().w_full().gap(quick.tile_gap);
        for column in 0..columns {
            let index = row_index * columns + column;
            if let Some(feature) = QuickFeature::ALL.get(index) {
                line = line.child(tile(state, bar, panel, *feature));
            } else {
                line = line.child(el().grow(1.0));
            }
        }
        grid = grid.child(line);
    }
    grid
}

/// Expand, switch or collapse the inline detail card for one detail tile.
pub(super) fn toggle_detail(state: &mut BarState, feature: QuickFeature, tx: &mut Tx) {
    let Some(page) = feature.detail_page() else {
        return;
    };
    if state.quick_page == page {
        collapse_detail(state, tx);
        return;
    }
    if state.quick_page == QuickPage::Wifi || state.wifi_watching {
        super::wifi::stop_watching(state);
    }
    if state.quick_page == QuickPage::Bluetooth || state.bluetooth_watching {
        super::bluetooth::stop_watching(state);
    }
    state.quick_page = page;
    state.wifi_focus = None;
    state.bluetooth_focus = None;
    tx.focus_when_shown(feature.key(), false);
    match page {
        QuickPage::Wifi => super::wifi::start_watching(state),
        QuickPage::Bluetooth => super::bluetooth::start_watching(state),
        QuickPage::Root => {}
    }
}

/// One feature tile built from the parity quick tokens.
fn tile(state: &BarState, bar: &BarTokens, panel: &PanelTokens, feature: QuickFeature) -> El {
    let quick = &panel.quick;
    let haze = super::haze::is_haze(panel);
    let info = features::feature_state(state, feature);
    let on_fill = if haze {
        bar.accent
    } else {
        quick.tile_on_fill.unwrap_or(quick.tile_off_fill)
    };
    let on_ink = if haze {
        tokens::PILL_INK
    } else {
        quick.tile_on_ink.unwrap_or(bar.text)
    };
    let fill = if !info.available {
        if haze {
            haze_tokens::GLASS_CARD
        } else {
            quick.tile_disabled_fill
        }
    } else if info.on {
        on_fill
    } else if haze {
        haze_tokens::GLASS_TILE
    } else {
        quick.tile_off_fill
    };
    let title_ink = if !info.available {
        if haze {
            haze_tokens::TEXT_FAINT
        } else {
            quick.tile_disabled_ink
        }
    } else if info.on {
        on_ink
    } else if haze {
        haze_tokens::TEXT_PRIMARY
    } else {
        quick.tile_off_ink
    };
    let detail_ink = if !info.available {
        if haze {
            haze_tokens::TEXT_FAINT
        } else {
            quick.tile_disabled_ink
        }
    } else if haze {
        if info.on {
            tokens::PILL_INK.alpha(0.75)
        } else {
            haze_tokens::TEXT_SECONDARY
        }
    } else if quick.tile_detail_secondary {
        bar.text_secondary
    } else {
        title_ink
    };
    let (icon_off, icon_on) = feature.glyphs();
    let glyph = if info.on { icon_on } else { icon_off };
    let glyph_ink = if !info.icon_available {
        if haze {
            haze_tokens::TEXT_FAINT
        } else {
            quick.tile_disabled_ink
        }
    } else {
        title_ink
    };
    let circle_fill = if haze {
        if info.on && info.available {
            tokens::PILL_INK.alpha(0.14)
        } else {
            haze_tokens::GLASS_CARD_STRONG
        }
    } else if info.on && info.available {
        quick.tile_circle_on_fill
    } else {
        panel.state_hover
    };

    let mut icon_action = el()
        .size(quick.tile_icon_action, quick.tile_icon_action)
        .radius(quick.tile_icon_action / 2.0)
        .key(feature.icon_key())
        .center()
        .role("button")
        .label(info.icon_label.clone())
        .help(info.icon_label.clone())
        .fill(circle_fill)
        .focusable(info.icon_available)
        .child(icon(glyph, quick.tile_icon).color(glyph_ink));
    if info.icon_available {
        icon_action = icon_action
            .hit()
            .hover(panel.state_hover)
            .hover_motion(bar.hover_motion, bar.hover_motion)
            .press_scale(tokens::PRESS_SCALE)
            .press_motion(bar.press_motion, bar.press_motion);
        if let Some(kind) = feature.radio_kind() {
            icon_action = icon_action.on_press_tx(move |s: &mut BarState, tx: &mut Tx| {
                features::toggle_radio(s, kind, tx);
            });
        } else {
            icon_action =
                icon_action.on_press(move |s: &mut BarState| features::press_feature(s, feature));
        }
    }

    let mut tile = row()
        .grow(1.0)
        .min_w(0.0)
        .h(quick.tile_h)
        .key(feature.key())
        .radius(if haze {
            super::haze::TILE_RADIUS
        } else {
            quick.tile_radius
        })
        .fill(fill);
    if haze {
        tile = tile.border(tokens::CARD_BORDER_WIDTH, haze_tokens::HAIRLINE);
    } else if quick.tile_border > 0.0 {
        tile = tile.border(quick.tile_border, quick.tile_border_color);
    }
    tile = tile
        .px(quick.tile_padding)
        .gap(quick.tile_inner_gap)
        .items_center()
        .role("button")
        .label(info.accessible.clone())
        .help(info.accessible.clone())
        .focusable(info.available);
    if info.available {
        tile = tile
            .hit()
            .hover(if haze {
                if info.on {
                    haze_tokens::accent_hover(bar.accent)
                } else {
                    haze_tokens::GLASS_TILE_HOVER
                }
            } else if info.on {
                quick.tile_hover_on
            } else {
                quick.tile_hover_off
            })
            .hover_motion(bar.hover_motion, bar.hover_motion)
            .press_scale(tokens::PRESS_SCALE)
            .press_motion(bar.press_motion, bar.press_motion);
        if feature.is_detail() {
            tile = tile.on_press_tx(move |s: &mut BarState, tx: &mut Tx| {
                toggle_detail(s, feature, tx);
            });
        } else {
            tile = tile.on_press(move |s: &mut BarState| features::press_feature(s, feature));
        }
    }

    let labels = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(tokens::BAR_LABEL_GAP)
        .child(
            text(info.title)
                .font(quick.tile_title_text)
                .color(title_ink)
                .truncate(),
        )
        .child(
            text(info.detail)
                .font(quick.tile_detail_text)
                .color(detail_ink)
                .truncate(),
        );
    tile = tile.child(icon_action).child(labels);
    if let Some(chevron_key) = feature.chevron_key() {
        let mut chevron = icon(&icons::CHEVRON_DOWN, quick.tile_chevron)
            .key(chevron_key)
            .color(detail_ink);
        if info.expanded {
            chevron = chevron.rotate(std::f32::consts::PI);
        }
        tile = tile.child(chevron);
    }
    tile
}
