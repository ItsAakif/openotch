//! The compact floating Material control card.
//!
//! One glass card replaces the tall opaque scrolling form: a 2x2 grid of
//! connectivity pills, two full-width slider pills, a 2x4 grid of tonal
//! tiles, a media pill only while a session exists, and a footer with the
//! battery readout and lock, settings and power ghost actions. Every value is
//! a `ControlCardTokens` field; no theme match or raw design value lives here.

use openotch_platform::audio::AudioCommand;
use openotch_platform::media::MediaCommand;
use openotch_platform::power::PowerAction;
use openotch_ui::icons;
use openotch_ui::rune::{El, ScrollSpec, SurfaceFit, Tx, col, el, icon, row, text};
use openotch_ui::theme::{BarTokens, ControlCardTokens, PanelTokens};
use openotch_ui::{components, tokens};

use super::super::islands::request_audio;
use super::super::panels::PanelRoom;
use super::super::power_menu::{self, PowerMenuEvent, PowerMenuState};
use super::super::view::request_shell;
use super::super::{BarState, ShellAction};
use super::features::{self, QuickFeature};
use super::tiles::toggle_detail;
use super::{QuickPage, inline_card};

/// Build the compact Material control card body for one state.
pub(super) fn body(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    card: &ControlCardTokens,
) -> El {
    let mut body = col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .key("control-body")
        .gap(card.gap)
        .scroll(ScrollSpec::default());
    body = body.child(connectivity(state, bar, card));
    body = match state.quick_page {
        QuickPage::Root => body.child(root_content(state, bar, panel, card)),
        QuickPage::Wifi => body.child(inline_card(
            panel,
            "wifi-detail",
            super::wifi::card(state, bar, panel),
        )),
        QuickPage::Bluetooth => body.child(inline_card(
            panel,
            "bluetooth-detail",
            super::bluetooth::card(state, bar, panel),
        )),
    };
    body
}

/// The natural compact card height clamped to the runtime room.
pub(super) fn panel_height(
    state: &BarState,
    panel: &PanelTokens,
    card: &ControlCardTokens,
    room: PanelRoom,
) -> f32 {
    let natural = match state.quick_page {
        QuickPage::Root => {
            card.padding * 2.0
                + connectivity_height(card)
                + card.gap
                + root_content_height(state, card)
        }
        QuickPage::Wifi => {
            card.padding * 2.0
                + connectivity_height(card)
                + card.gap
                + super::wifi::card_height(state, panel)
        }
        QuickPage::Bluetooth => {
            card.padding * 2.0
                + connectivity_height(card)
                + card.gap
                + super::bluetooth::card_height(state, panel)
        }
    };
    natural.min(room.height.max(panel.start_min_height))
}

/// The 2x2 connectivity pill grid height.
fn connectivity_height(card: &ControlCardTokens) -> f32 {
    card.pill_h * 2.0 + card.pill_gap
}

/// The root content height: sliders, tiles, optional media pill and footer.
fn root_content_height(state: &BarState, card: &ControlCardTokens) -> f32 {
    let mut total = card.slider_h * 2.0 + card.gap;
    let mut blocks = 1usize;
    total += card.tile_h * 2.0 + card.tile_gap;
    blocks += 1;
    if media_present(state) {
        total += card.media_h;
        blocks += 1;
    }
    total += card.footer_h;
    blocks += 1;
    total + (blocks.saturating_sub(1)) as f32 * card.gap
}

/// Whether the playing-media pill is shown.
fn media_present(state: &BarState) -> bool {
    let media = &state.tray.media;
    media.available && !media.title.is_empty()
}

/// The connectivity pill grid: Wi-Fi, Bluetooth, Sound and Power.
fn connectivity(state: &BarState, bar: &BarTokens, card: &ControlCardTokens) -> El {
    col()
        .w_full()
        .key("control-pills")
        .gap(card.pill_gap)
        .child(
            row()
                .w_full()
                .gap(card.pill_gap)
                .child(feature_pill(state, bar, card, QuickFeature::Wifi))
                .child(feature_pill(state, bar, card, QuickFeature::Bluetooth)),
        )
        .child(
            row()
                .w_full()
                .gap(card.pill_gap)
                .child(sound_pill(state, bar, card))
                .child(power_pill(state, card)),
        )
}

/// One detail connectivity pill: Wi-Fi or Bluetooth.
fn feature_pill(
    state: &BarState,
    bar: &BarTokens,
    card: &ControlCardTokens,
    feature: QuickFeature,
) -> El {
    let info = features::feature_state(state, feature);
    let (off_glyph, on_glyph) = feature.glyphs();
    let glyph = if info.on { on_glyph } else { off_glyph };
    let fill = if info.available && info.on {
        card.container_high
    } else {
        card.container
    };
    let title_ink = if info.available {
        card.text
    } else {
        card.text_disabled
    };
    let sub_ink = if info.available {
        card.text_muted
    } else {
        card.text_disabled
    };
    let chip_fill = if info.icon_available {
        card.chip
    } else {
        card.container_high
    };
    let mut chip = el()
        .size(card.chip_size, card.chip_size)
        .radius(card.chip_size / 2.0)
        .key(feature.icon_key())
        .center()
        .role("button")
        .label(info.icon_label.clone())
        .help(info.icon_label.clone())
        .focusable(info.icon_available)
        .fill(chip_fill)
        .child(icon(glyph, card.chip_glyph).color(title_ink));
    if info.icon_available {
        chip = chip
            .hit()
            .hover(card.hover)
            .hover_motion(bar.hover_motion, bar.hover_motion)
            .press_scale(tokens::PRESS_SCALE)
            .press_motion(bar.press_motion, bar.press_motion);
        if let Some(kind) = feature.radio_kind() {
            chip = chip.on_press_tx(move |s: &mut BarState, tx: &mut Tx| {
                features::toggle_radio(s, kind, tx);
            });
        }
    }
    let labels = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(tokens::BAR_LABEL_GAP)
        .child(
            text(info.title)
                .font(card.title_text)
                .color(title_ink)
                .truncate(),
        )
        .child(
            text(info.detail)
                .font(card.subtitle_text)
                .color(sub_ink)
                .truncate(),
        );
    let chevron_key = feature.chevron_key();
    let mut pill = row()
        .grow(1.0)
        .min_w(0.0)
        .h(card.pill_h)
        .key(feature.key())
        .radius(card.pill_radius)
        .fill(fill)
        .px(card.pill_pad)
        .gap(card.pill_gap)
        .items_center()
        .role("button")
        .label(info.accessible.clone())
        .help(info.accessible.clone())
        .focusable(info.available)
        .child(chip)
        .child(labels);
    if let Some(key) = chevron_key {
        let mut chevron = icon(&icons::CHEVRON_DOWN, card.chevron)
            .key(key)
            .color(sub_ink);
        if info.expanded {
            chevron = chevron.rotate(std::f32::consts::PI);
        }
        pill = pill.child(chevron);
    }
    if info.available {
        pill = pill
            .hit()
            .hover(card.hover)
            .hover_motion(bar.hover_motion, bar.hover_motion)
            .press_scale(tokens::PRESS_SCALE)
            .press_motion(bar.press_motion, bar.press_motion)
            .on_press_tx(move |s: &mut BarState, tx: &mut Tx| {
                toggle_detail(s, feature, tx);
            });
    }
    pill
}

/// The Sound pill: the real audio output and mute state, press to toggle mute.
fn sound_pill(state: &BarState, bar: &BarTokens, card: &ControlCardTokens) -> El {
    let audio = &state.tray.audio;
    let available = audio.available;
    let muted = available && audio.muted;
    let percent = audio.volume_percent;
    let glyph: &'static openotch_ui::rune::Icon = if !available || muted {
        &icons::MUTE
    } else if percent < tokens::BAR_QS_VOLUME_LOW_BELOW {
        &icons::VOLUME_DOWN
    } else {
        &icons::VOLUME_UP
    };
    let subtitle = if !available {
        String::from("Unavailable")
    } else if muted {
        String::from("Muted")
    } else if let Some(name) = audio
        .output_name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
    {
        name.to_owned()
    } else {
        format!("{percent}%")
    };
    let active = available && !muted;
    let fill = if active {
        card.container_high
    } else {
        card.container
    };
    let ink = if available {
        card.text
    } else {
        card.text_disabled
    };
    let sub_ink = if available {
        card.text_muted
    } else {
        card.text_disabled
    };
    let label = if !available {
        String::from("Sound: unavailable")
    } else if muted {
        String::from("Sound: muted, unmute")
    } else {
        format!("Sound output: {subtitle}, mute")
    };
    let mut pill = row()
        .grow(1.0)
        .min_w(0.0)
        .h(card.pill_h)
        .key("control-sound")
        .radius(card.pill_radius)
        .fill(fill)
        .px(card.pill_pad)
        .gap(card.pill_gap)
        .items_center()
        .role("button")
        .label(label.clone())
        .help(label)
        .focusable(available)
        .child(icon_chip(
            glyph,
            if available {
                card.chip
            } else {
                card.container_high
            },
            ink,
            card,
        ))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(tokens::BAR_LABEL_GAP)
                .child(text("Sound").font(card.title_text).color(ink).truncate())
                .child(
                    text(subtitle)
                        .font(card.subtitle_text)
                        .color(sub_ink)
                        .truncate(),
                ),
        );
    if available {
        pill = pill
            .hit()
            .hover(card.hover)
            .hover_motion(bar.hover_motion, bar.hover_motion)
            .press_scale(tokens::PRESS_SCALE)
            .press_motion(bar.press_motion, bar.press_motion)
            .on_press(|s: &mut BarState| request_audio(s, AudioCommand::ToggleMute));
    }
    pill
}

/// The Power pill: honest battery state, read-only.
fn power_pill(state: &BarState, card: &ControlCardTokens) -> El {
    let snapshot = &state.tray.system.snapshot;
    let available = snapshot.battery_percent.is_some() || snapshot.charging.is_some();
    let charging = snapshot.charging == Some(true);
    let glyph: &'static openotch_ui::rune::Icon = if !available {
        &icons::BATTERY_UNKNOWN
    } else if charging {
        &icons::BATTERY_CHARGING
    } else {
        &icons::BATTERY
    };
    let subtitle = if available {
        state.tray.battery_status_label()
    } else {
        String::from("Unavailable")
    };
    let ink = if available {
        card.text
    } else {
        card.text_disabled
    };
    let sub_ink = if available {
        card.text_muted
    } else {
        card.text_disabled
    };
    let label = if available {
        format!("Power: {subtitle}")
    } else {
        String::from("Power: unavailable")
    };
    row()
        .grow(1.0)
        .min_w(0.0)
        .h(card.pill_h)
        .key("control-power-mode")
        .radius(card.pill_radius)
        .fill(card.container)
        .px(card.pill_pad)
        .gap(card.pill_gap)
        .items_center()
        .role("status")
        .label(label.clone())
        .help(label)
        .focusable(false)
        .child(icon_chip(
            glyph,
            if available {
                card.chip
            } else {
                card.container_high
            },
            ink,
            card,
        ))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(tokens::BAR_LABEL_GAP)
                .child(text("Power").font(card.title_text).color(ink).truncate())
                .child(
                    text(subtitle)
                        .font(card.subtitle_text)
                        .color(sub_ink)
                        .truncate(),
                ),
        )
}

/// One non-interactive circular icon chip inside a connectivity pill.
fn icon_chip(
    glyph: &'static openotch_ui::rune::Icon,
    fill: openotch_ui::rune::Color,
    ink: openotch_ui::rune::Color,
    card: &ControlCardTokens,
) -> El {
    el().size(card.chip_size, card.chip_size)
        .radius(card.chip_size / 2.0)
        .fill(fill)
        .center()
        .child(icon(glyph, card.chip_glyph).color(ink))
}

/// The sliders, tiles, optional media pill and footer under the pills.
fn root_content(
    state: &BarState,
    bar: &BarTokens,
    panel: &PanelTokens,
    card: &ControlCardTokens,
) -> El {
    let mut content = col()
        .w_full()
        .min_h(0.0)
        .key("control-root-content")
        .gap(card.gap)
        .child(slider_block(state, bar, card))
        .child(tile_block(state, bar, card));
    if media_present(state) {
        content = content.child(media_row(state, bar, card));
    }
    content.child(footer(state, bar, panel, card))
}

/// Block 2: the volume and brightness pills.
fn slider_block(state: &BarState, bar: &BarTokens, card: &ControlCardTokens) -> El {
    col()
        .w_full()
        .key("control-sliders")
        .gap(card.gap)
        .child(super::sliders::compact_volume_pill(state, bar, card))
        .child(super::sliders::compact_brightness_pill(state, bar, card))
}

/// Block 3: the 2x4 tonal tile grid.
fn tile_block(state: &BarState, bar: &BarTokens, card: &ControlCardTokens) -> El {
    let mut grid = col().w_full().key("control-tiles").gap(card.tile_gap);
    for row_index in 0..card.tile_rows {
        let mut line = row().w_full().gap(card.tile_gap);
        for column in 0..card.tile_columns {
            let index = row_index * card.tile_columns + column;
            if let Some(tile) = CompactTile::ALL.get(index) {
                line = line.child(compact_tile(state, bar, card, *tile));
            } else {
                line = line.child(el().grow(1.0));
            }
        }
        grid = grid.child(line);
    }
    grid
}

/// One real compact tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CompactTile {
    /// Airplane: sets the known Wi-Fi and Bluetooth radios.
    Airplane,
    /// Night light settings redirect.
    NightLight,
    /// Windows Cast (Win+K).
    Cast,
    /// Accessibility settings redirect.
    Accessibility,
    /// Audio mute toggle.
    Mute,
    /// Session lock.
    Lock,
    /// Windows Task Manager.
    TaskManager,
    /// Minimize every window.
    ShowDesktop,
}

impl CompactTile {
    /// The eight tiles in 2x4 grid order.
    const ALL: [Self; 8] = [
        Self::Airplane,
        Self::NightLight,
        Self::Cast,
        Self::Accessibility,
        Self::Mute,
        Self::Lock,
        Self::TaskManager,
        Self::ShowDesktop,
    ];

    /// Stable Rune key of the tile.
    const fn key(self) -> &'static str {
        match self {
            Self::Airplane => "control-airplane",
            Self::NightLight => "control-night-light",
            Self::Cast => "control-cast",
            Self::Accessibility => "control-accessibility",
            Self::Mute => "control-mute",
            Self::Lock => "control-lock-tile",
            Self::TaskManager => "control-task-manager",
            Self::ShowDesktop => "control-show-desktop",
        }
    }

    /// The short visible label under the glyph chip.
    const fn title(self) -> &'static str {
        match self {
            Self::Airplane => "Airplane",
            Self::NightLight => "Night light",
            Self::Cast => "Cast",
            Self::Accessibility => "Accessibility",
            Self::Mute => "Mute",
            Self::Lock => "Lock",
            Self::TaskManager => "Task manager",
            Self::ShowDesktop => "Desktop",
        }
    }

    /// The off and on glyphs.
    fn glyphs(
        self,
    ) -> (
        &'static openotch_ui::rune::Icon,
        &'static openotch_ui::rune::Icon,
    ) {
        match self {
            Self::Airplane => (&icons::AIRPLANE, &icons::AIRPLANE),
            Self::NightLight => (&icons::MOON, &icons::MOON),
            Self::Cast => (&icons::CAST, &icons::CAST),
            Self::Accessibility => (&icons::ACCESSIBILITY, &icons::ACCESSIBILITY),
            Self::Mute => (&icons::MUTE, &icons::MUTE_FILLED),
            Self::Lock => (&icons::LOCK, &icons::LOCK),
            Self::TaskManager => (&icons::ACTIVITY, &icons::ACTIVITY),
            Self::ShowDesktop => (&icons::GRID, &icons::GRID),
        }
    }

    /// The existing shared feature behind a tile, when it has one.
    const fn quick_feature(self) -> Option<QuickFeature> {
        match self {
            Self::Airplane => Some(QuickFeature::Airplane),
            Self::NightLight => Some(QuickFeature::NightLight),
            Self::Cast => Some(QuickFeature::Cast),
            Self::Accessibility => Some(QuickFeature::Accessibility),
            _ => None,
        }
    }
}

/// The resolved accessible label, state and enablement of one compact tile.
struct TileView {
    /// Accessible name and tooltip.
    accessible: String,
    /// Whether the tile paints its active accent state.
    on: bool,
    /// Whether the tile accepts hit and focus.
    available: bool,
}

/// Resolve one compact tile from the shared feature table or a real tray action.
fn tile_view(state: &BarState, tile: CompactTile) -> TileView {
    if let Some(feature) = tile.quick_feature() {
        let info = features::feature_state(state, feature);
        return TileView {
            accessible: info.accessible,
            on: info.on,
            available: info.available,
        };
    }
    match tile {
        CompactTile::Mute => {
            let available = state.tray.audio.available;
            let muted = available && state.tray.audio.muted;
            let accessible = if !available {
                String::from("Mute: unavailable")
            } else if muted {
                String::from("Mute: unmute sound")
            } else {
                String::from("Mute: mute sound")
            };
            TileView {
                accessible,
                on: muted,
                available,
            }
        }
        CompactTile::Lock => {
            let available = state.tray.power_available();
            TileView {
                accessible: if available {
                    String::from("Lock: lock this PC")
                } else {
                    String::from("Lock: unavailable")
                },
                on: false,
                available,
            }
        }
        CompactTile::TaskManager => TileView {
            accessible: String::from("Task manager: open Task Manager"),
            on: false,
            available: true,
        },
        CompactTile::ShowDesktop => TileView {
            accessible: String::from("Show desktop: minimize every window"),
            on: false,
            available: true,
        },
        CompactTile::Airplane
        | CompactTile::NightLight
        | CompactTile::Cast
        | CompactTile::Accessibility => TileView {
            accessible: format!("{}: unavailable", tile.title()),
            on: false,
            available: false,
        },
    }
}

impl CompactTile {
    /// Run the tile's existing real action.
    fn press(self, state: &mut BarState) {
        if let Some(feature) = self.quick_feature() {
            features::press_feature(state, feature);
            return;
        }
        match self {
            Self::Mute => request_audio(state, AudioCommand::ToggleMute),
            Self::Lock => {
                // The tray records an honest notice when the power worker is missing.
                let _ = state.send_power(PowerAction::Lock);
            }
            Self::TaskManager => request_shell(state, ShellAction::TaskManager),
            Self::ShowDesktop => request_shell(state, ShellAction::ShowDesktop),
            Self::Airplane | Self::NightLight | Self::Cast | Self::Accessibility => {}
        }
    }
}

/// One compact tonal tile with its centered chip and label.
fn compact_tile(
    state: &BarState,
    bar: &BarTokens,
    card: &ControlCardTokens,
    tile: CompactTile,
) -> El {
    let view = tile_view(state, tile);
    let available = view.available;
    let on = available && view.on;
    let fill = if !available {
        card.container
    } else if on {
        card.accent
    } else {
        card.container
    };
    let chip_fill = if !available {
        card.container_high
    } else if on {
        card.active_chip
    } else {
        card.chip
    };
    let ink = if !available {
        card.text_disabled
    } else if on {
        card.on_accent
    } else {
        card.text
    };
    let (off_glyph, on_glyph) = tile.glyphs();
    let glyph = if on { on_glyph } else { off_glyph };
    let label = if available {
        view.accessible
    } else {
        format!("{}: unavailable", tile.title())
    };
    let mut body = col()
        .grow(1.0)
        .min_w(0.0)
        .h(card.tile_h)
        .key(tile.key())
        .radius(card.tile_radius)
        .fill(fill)
        .gap(tokens::BAR_LABEL_GAP)
        .items_center()
        .justify_center()
        .role("button")
        .label(label.clone())
        .help(label)
        .focusable(available)
        .child(
            el().size(card.tile_chip, card.tile_chip)
                .radius(card.tile_chip / 2.0)
                .fill(chip_fill)
                .center()
                .child(icon(glyph, card.tile_glyph).color(ink)),
        )
        .child(
            text(tile.title())
                .font(card.tile_label_text)
                .color(ink)
                .truncate(),
        );
    if available {
        body = body
            .hit()
            .hover(if on { card.active_hover } else { card.hover })
            .hover_motion(bar.hover_motion, bar.hover_motion)
            .press_scale(tokens::PRESS_SCALE)
            .press_motion(bar.press_motion, bar.press_motion)
            .on_press(move |s: &mut BarState| tile.press(s));
    }
    body
}

/// The conditional 56 pt media pill: cover chip, title/subtitle, play and next.
fn media_row(state: &BarState, bar: &BarTokens, card: &ControlCardTokens) -> El {
    let media = &state.tray.media;
    let mut art = el()
        .size(card.media_art, card.media_art)
        .key("control-media-art")
        .radius(card.media_art_radius)
        .clip_rounded(card.media_art_radius);
    art = if let Some(pixels) = &state.tray.media_art {
        art.child(
            el().key("control-media-art-pixels")
                .w_full()
                .h_full()
                .pixels_fit(pixels, SurfaceFit::Fill),
        )
    } else {
        art.fill(card.container_high)
            .center()
            .child(icon(&icons::MUSIC, card.media_glyph).color(card.text_muted))
    };
    let info = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(tokens::BAR_LABEL_GAP)
        .justify_center()
        .child(
            text(media.title.clone())
                .font(card.title_text)
                .color(card.text)
                .truncate(),
        )
        .child(
            text(media.artist.clone())
                .font(card.subtitle_text)
                .color(card.text_muted)
                .truncate(),
        );
    let (play_glyph, play_label) = if media.playing {
        (&icons::PAUSE, "Pause")
    } else {
        (&icons::PLAY, "Play")
    };
    row()
        .w_full()
        .h(card.media_h)
        .key("control-media")
        .radius(card.pill_radius)
        .fill(card.container)
        .px(card.pill_pad)
        .gap(card.pill_gap)
        .items_center()
        .role("group")
        .label_static("Now playing")
        .child(art)
        .child(info)
        .child(
            row()
                .gap(0.0)
                .items_center()
                .child(media_button(
                    bar,
                    card,
                    "control-media-play",
                    play_label,
                    play_glyph,
                    MediaCommand::TogglePlayPause,
                ))
                .child(media_button(
                    bar,
                    card,
                    "control-media-next",
                    "Next track",
                    &icons::NEXT,
                    MediaCommand::Next,
                )),
        )
}

/// One media transport target; the media row only exists while a session is present.
fn media_button(
    bar: &BarTokens,
    card: &ControlCardTokens,
    key: &'static str,
    label: &'static str,
    glyph: &'static openotch_ui::rune::Icon,
    command: MediaCommand,
) -> El {
    el().size(card.media_action, card.media_action)
        .key(key)
        .radius(card.media_action / 2.0)
        .center()
        .role("button")
        .label_static(label)
        .help(label)
        .focusable(true)
        .hit()
        .hover(card.hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(move |s: &mut BarState| super::media::send_media(s, command))
        .child(icon(glyph, card.media_glyph).color(card.text))
}

/// The footer: battery readout left, lock, settings and power ghost buttons right.
fn footer(state: &BarState, bar: &BarTokens, _panel: &PanelTokens, card: &ControlCardTokens) -> El {
    let snapshot = &state.tray.system.snapshot;
    let battery = state.tray.battery_status_label();
    let available = snapshot.battery_percent.is_some() || snapshot.charging.is_some();
    let plugged = snapshot.charging == Some(true);
    let glyph_ink = if available {
        card.text_muted
    } else {
        card.text_disabled
    };
    let fill_ink = if plugged && available {
        card.accent
    } else {
        glyph_ink
    };
    let glyph = components::battery_icon(
        snapshot.battery_percent,
        plugged && available,
        card.battery_glyph,
        card.battery_glyph,
        glyph_ink,
        fill_ink,
        bar.on_accent,
    );
    let readout = row()
        .grow(1.0)
        .min_w(0.0)
        .key("control-status-battery")
        .gap(card.footer_gap)
        .items_center()
        .role("group")
        .label(format!("Battery: {battery}"))
        .child(glyph)
        .child(
            text(battery)
                .font(card.footer_text)
                .color(if available {
                    card.text_muted
                } else {
                    card.text_disabled
                })
                .truncate(),
        );
    row()
        .w_full()
        .h(card.footer_h)
        .key("control-footer")
        .gap(card.gap)
        .items_center()
        .child(readout)
        .child(
            row()
                .gap(card.footer_gap)
                .items_center()
                .child(lock_button(state, bar, card))
                .child(gear_button(state, bar, card))
                .child(power_button(state, bar, card)),
        )
}

/// The footer Lock ghost button, enabled only when the power worker exists.
fn lock_button(state: &BarState, bar: &BarTokens, card: &ControlCardTokens) -> El {
    let enabled = state.tray.power_available();
    let label = if enabled { "Lock" } else { "Lock: unavailable" };
    let mut target = el()
        .size(card.footer_target, card.footer_target)
        .key("control-lock")
        .radius(card.footer_target / 2.0)
        .center()
        .role("button")
        .label_static(label)
        .help(if enabled {
            "Lock this PC"
        } else {
            "Lock: unavailable"
        })
        .focusable(enabled)
        .child(icon(&icons::LOCK, card.footer_glyph).color(if enabled {
            card.text_muted
        } else {
            card.text_disabled
        }));
    if enabled {
        target = target
            .hit()
            .hover(card.hover)
            .hover_motion(bar.hover_motion, bar.hover_motion)
            .press_scale(tokens::PRESS_SCALE)
            .press_motion(bar.press_motion, bar.press_motion)
            .on_press(|s: &mut BarState| {
                // The tray records an honest notice when the power worker stops.
                let _ = s.send_power(PowerAction::Lock);
            });
    }
    target
}

/// The footer Settings ghost button, opening Windows Settings when available.
fn gear_button(state: &BarState, bar: &BarTokens, card: &ControlCardTokens) -> El {
    let enabled = state.settings_available;
    let label = if enabled {
        "Settings"
    } else {
        "Settings: unavailable"
    };
    let mut target = el()
        .size(card.footer_target, card.footer_target)
        .key("control-gear")
        .radius(card.footer_target / 2.0)
        .center()
        .role("button")
        .label_static(label)
        .help(if enabled {
            "Open Windows Settings"
        } else {
            "Settings: unavailable"
        })
        .focusable(enabled)
        .child(icon(&icons::GEAR, card.footer_glyph).color(if enabled {
            card.text_muted
        } else {
            card.text_disabled
        }));
    if enabled {
        target = target
            .hit()
            .hover(card.hover)
            .hover_motion(bar.hover_motion, bar.hover_motion)
            .press_scale(tokens::PRESS_SCALE)
            .press_motion(bar.press_motion, bar.press_motion)
            .on_press(|s: &mut BarState| request_shell(s, ShellAction::WindowsSettings));
    }
    target
}

/// The footer Power ghost button, toggling the shared power menu.
fn power_button(state: &BarState, bar: &BarTokens, card: &ControlCardTokens) -> El {
    let open = matches!(state.power_menu, PowerMenuState::Open { .. });
    el().size(card.footer_target, card.footer_target)
        .key("control-power")
        .radius(card.footer_target / 2.0)
        .center()
        .role("button")
        .label_static("Power")
        .help("Power menu")
        .focusable(true)
        .hit()
        .hover(card.hover)
        .hover_motion(bar.hover_motion, bar.hover_motion)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(bar.press_motion, bar.press_motion)
        .on_press(|s: &mut BarState| {
            let event = if matches!(s.power_menu, PowerMenuState::Closed) {
                PowerMenuEvent::Open
            } else {
                PowerMenuEvent::Close
            };
            power_menu::apply(s, event);
        })
        .child(icon(&icons::POWER, card.footer_glyph).color(if open {
            card.accent
        } else {
            card.text_muted
        }))
}
