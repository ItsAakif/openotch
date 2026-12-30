//! The Material flyout, preview and menu surfaces.

use openotch_platform::audio::AudioCommand;
use openotch_platform::notifications::NotificationAccess;
use openotch_ui::rune::{Env, Runtime};
use openotch_ui::theme::PanelTokens;
use openotch_ui::tokens;

use super::super::control_test_support::has_text;
use super::super::panels::PanelRoom;
use super::*;

/// A Material island state with a right-plate flyout open.
fn right_panel(kind: FlyoutKind) -> BarState {
    let mut state = material_islands();
    let frame = super::super::islands::frame(&state);
    state.flyout = FlyoutState::open(kind, frame.right);
    state
}

/// A Material state hovering File Explorer, so the preview proves the
/// minimized suffix and a second window row.
fn preview_state() -> (BarState, f32, usize) {
    let mut state = material_islands();
    let frame = super::super::islands::frame(&state);
    let visible = state.apps.ordered();
    let slot = visible
        .iter()
        .position(|&index| state.apps.snapshot.apps[index].name == "File Explorer")
        .expect("the fixture keeps File Explorer");
    state.hovered = visible.get(slot).copied();
    state.pointer_x = Some(super::super::islands::middle_slot_pointer(
        &state,
        slot,
        visible.len(),
    ));
    (state, frame.middle.y, slot)
}

/// A Material island state with the app jump menu open.
fn jump_state() -> BarState {
    let mut state = material_islands();
    let frame = super::super::islands::frame(&state);
    let index = *state
        .apps
        .ordered()
        .first()
        .expect("the fixture keeps apps");
    let app = state.apps.snapshot.apps.get(index).expect("the app exists");
    state.menu = Some(MenuState {
        x: frame.middle.center_x(),
        y: frame.middle.y,
        app: Some(app.id.clone()),
    });
    state
}

/// The size and weight one text element renders with.
fn font(rt: &Runtime<BarState>, label: &str) -> (f32, f32) {
    let element = rt
        .elements()
        .into_iter()
        .find(|element| element.text.as_deref() == Some(label))
        .unwrap_or_else(|| panic!("missing the text {label:?}"));
    let style = element
        .text_style
        .unwrap_or_else(|| panic!("{label:?} has no resolved style"));
    (style.size, style.weight)
}

/// The colour one text element renders with.
fn color(rt: &Runtime<BarState>, label: &str) -> openotch_ui::rune::Color {
    rt.elements()
        .into_iter()
        .find(|element| element.text.as_deref() == Some(label))
        .unwrap_or_else(|| panic!("missing the text {label:?}"))
        .text_color
        .unwrap_or_else(|| panic!("{label:?} has no text colour"))
}

#[test]
fn material_panel_sizes_match_the_spec() {
    let rt = runtime(super::material_panel(FlyoutKind::Start, ""));
    let panel = element(&rt, "island-panel-start");
    assert_eq!(
        (panel.rect[2], panel.rect[3]),
        (560.0, 440.0),
        "Start is 560 wide and fits two pinned and four recent rows"
    );
    assert_eq!(
        (panel.radius, panel.fill),
        (
            tokens::M3E_PANEL_GLASS_RADIUS,
            tokens::M3E_PANEL_GLASS_FALLBACK
        )
    );

    let rt = runtime(super::material_panel(FlyoutKind::Spotlight, "zzz"));
    let panel = element(&rt, "island-panel-search");
    assert_eq!((panel.rect[2], panel.rect[3]), (360.0, 272.0));

    let state = right_panel(FlyoutKind::QuickSettings);
    let control = state.tokens().panel();
    let material_room = PanelRoom {
        width: tokens::M3E_PANEL_WIDTH,
        height: tokens::M3E_PANEL_ROOM,
    };
    assert_eq!(
        super::super::control_centre::panel_height(&state, &control, material_room),
        460.0,
        "the compact Material card is 460 pt tall and fits the 472 room"
    );
    let ios_room = PanelRoom {
        width: tokens::BAR_PANEL_CONTROL_WIDTH,
        height: tokens::BAR_ISLAND_WINDOW_HEIGHT
            - tokens::BAR_ISLAND_MARGIN
            - tokens::BAR_ISLAND_HEIGHT
            - tokens::BAR_ISLAND_MARGIN,
    };
    assert_eq!(
        super::super::control_centre::panel_height(
            &state,
            &openotch_ui::theme::PanelTokens::ios(),
            ios_room
        ),
        476.0,
        "the parity iOS grid and root content clamp to the 476 room"
    );
    let rt = runtime(state);
    let panel = element(&rt, "island-panel-control");
    assert_eq!((panel.rect[2], panel.rect[3]), (360.0, 460.0));
    assert_eq!(panel.fill, tokens::M3E_CONTROL_GLASS);
    assert_eq!(panel.border_color, Some(tokens::M3E_CONTROL_RIM));

    let rt = runtime(right_panel(FlyoutKind::Notifications));
    let panel = element(&rt, "island-panel-notifications");
    assert_eq!(
        (panel.rect[2], panel.rect[3]),
        (360.0, 454.0),
        "the combined centre without a Clear-all command: 28 + 252 + 10 + 20 + 8 + 136"
    );

    let rt = runtime(right_panel(FlyoutKind::Calendar));
    let panel = element(&rt, "island-panel-calendar");
    assert_eq!((panel.rect[2], panel.rect[3]), (360.0, 454.0));

    let mut state = material_islands();
    // Fifteen apps at 1440 DIP overflow twelve resting slots by four rows.
    state.apps = BarApps::fixture_many(15);
    let frame = super::super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::Overflow, frame.middle);
    let rt = runtime(state);
    let panel = element(&rt, "island-panel-overflow");
    assert_eq!((panel.rect[2], panel.rect[3]), (360.0, 282.0));

    let (state, middle_y, _slot) = preview_state();
    let rt = runtime(state);
    let preview = element(&rt, "island-preview");
    assert_eq!((preview.rect[2], preview.rect[3]), (416.0, 154.25));
    assert!(
        rt.elements()
            .iter()
            .any(|card| card.fill == tokens::MATERIAL_SURFACE_CONTAINER_HIGH
                && card.radius == tokens::M3E_SHAPE_MD),
        "the preview card is surface-container-high at r12"
    );
    assert!(
        (preview.rect[1] + preview.rect[3] - (middle_y - tokens::BAR_PANEL_ANCHOR_GAP)).abs()
            <= 0.5
    );

    let rt = runtime(jump_state());
    let menu = element(&rt, "app-menu");
    assert_eq!(
        (menu.rect[2], menu.rect[3]),
        (200.0, 464.0),
        "the menu caps at the 464 pt room above the plate and scrolls its rows"
    );
    assert_eq!(
        (menu.radius, menu.fill),
        (
            tokens::M3E_MENU_RADIUS,
            tokens::MATERIAL_SURFACE_CONTAINER_LOW
        )
    );
    assert_eq!(menu.border_color, Some(tokens::M3E_PANEL_GLASS_RIM_TOP));

    let mut state = material_islands();
    state.islands = false;
    state.menu = Some(MenuState {
        x: 200.0,
        y: 100.0,
        app: None,
    });
    let mut rt = Runtime::new(
        state,
        super::super::view::view,
        (
            tokens::BAR_WIDTH,
            tokens::BAR_MAX_HEIGHT + tokens::BAR_THEME_BOTTOM_MARGIN,
        ),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    let menu = element(&rt, "bar-context-menu");
    assert_eq!((menu.rect[2], menu.rect[3]), (200.0, 116.0));
    assert_eq!(
        (menu.radius, menu.fill),
        (tokens::M3E_MENU_RADIUS, tokens::MATERIAL_MENU_SURFACE)
    );
    assert_eq!(menu.fill, tokens::MATERIAL_SURFACE_CONTAINER_LOW);
}

#[test]
fn material_open_targets_use_the_srgb_state_layer() {
    let mut state = material_islands();
    let focus = state.tokens().islands().state_focus;
    let frame = super::super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
    let rt = runtime(state);
    let start = element(&rt, "island-start");
    assert_eq!(start.fill, focus);
    assert_eq!(start.fill, tokens::M3E_DOCK_STATE_FOCUS);
    assert_eq!((start.fill.r, start.fill.g, start.fill.b), (1.0, 1.0, 1.0));
    assert!(
        rt.elements()
            .iter()
            .all(|element| element.fill.hex() != "#4d5353ff"),
        "no Material island element paints the old iOS grey layer"
    );

    let mut state = material_islands();
    let focus = state.tokens().islands().state_focus;
    let frame = super::super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::Calendar, frame.right);
    let rt = runtime(state);
    let clock = element(&rt, "island-clock");
    assert_eq!(clock.fill, focus);
    assert!(
        rt.elements()
            .iter()
            .all(|element| element.fill.hex() != "#4d5353ff")
    );
}

#[test]
fn material_dock_uses_the_glass_palette_and_neutral_chips() {
    let state = material_islands();
    let accent = state.tokens().islands().accent;
    let rt = runtime(state);
    for key in ["island-left", "island-middle", "island-right"] {
        let plate = element(&rt, key);
        assert_eq!(
            plate.fill,
            tokens::M3E_PANEL_GLASS_FALLBACK,
            "{key} dense glass fallback"
        );
        let radius = tokens::M3E_DOCK_RADIUS.min(tokens::M3E_ISLAND_HEIGHT / 2.0);
        assert_eq!(plate.radius, radius, "{key} uses the shared dock radius");
    }
    let start = element(&rt, "island-start");
    assert_eq!(start.fill, tokens::M3E_DOCK_CONTAINER, "Start tonal circle");
    assert_eq!(start.radius, tokens::M3E_DOCK_PILL_RADIUS);
    let search = element(&rt, "island-search");
    assert_eq!(search.fill, tokens::M3E_DOCK_FIELD, "search glass pill");
    assert_eq!(search.rect[3], tokens::M3E_DOCK_SEARCH_H);
    assert_eq!(search.radius, tokens::M3E_DOCK_SEARCH_RADIUS);
    let chip = element(&rt, "island-indicator-0");
    assert_eq!(chip.fill, tokens::M3E_DOCK_CHIP, "soft tonal app chip");
    assert_eq!(chip.radius, tokens::M3E_DOCK_CHIP_RADIUS);
    let underline = element(&rt, "island-underline-0");
    assert_eq!(underline.fill, accent, "the foreground underline is accent");
    assert_eq!(
        (underline.rect[2], underline.rect[3]),
        (tokens::M3E_DOCK_UNDERLINE_W, tokens::M3E_DOCK_UNDERLINE_H)
    );
    let dot = element(&rt, "island-unread-dot");
    assert_eq!(dot.fill, tokens::M3E_DOCK_BADGE);
    assert_eq!(dot.fill, tokens::ACCENT_RED, "the unread dot is alert red");
    assert_eq!(
        (dot.rect[2], dot.rect[3]),
        (tokens::M3E_DOCK_BADGE_SIZE, tokens::M3E_DOCK_BADGE_SIZE)
    );
    let clock = rt
        .elements()
        .into_iter()
        .find(|element| element.text.as_deref() == Some("9:41 AM"))
        .expect("the dock clock is painted");
    assert_eq!(clock.text_color, Some(tokens::M3E_DOCK_ON_SURFACE));
    let date = rt
        .elements()
        .into_iter()
        .find(|element| element.text.as_deref() == Some("SUN, DEC 6"))
        .expect("the dock date is painted");
    assert_eq!(
        date.text_color,
        Some(tokens::M3E_DOCK_MUTED),
        "the dock date uses neutral muted ink"
    );
}

#[test]
fn material_compact_control_pills_and_tiles_use_material_control_tokens() {
    let mut state = right_panel(FlyoutKind::QuickSettings);
    state.tray.radios.wifi = Some(true);
    state.tray.radios.bluetooth = Some(false);
    state.tray.audio.muted = true;
    let rt = runtime(state);
    let card = PanelTokens::material()
        .quick
        .card
        .expect("Material selects the compact card");
    let wifi = element(&rt, "control-wifi");
    assert_eq!((wifi.rect[3], wifi.radius), (56.0, 18.0));
    assert_eq!(wifi.fill, tokens::M3E_CONTROL_CONTAINER_HIGH);
    assert!(
        wifi.border_color.is_none(),
        "an active pill is filled, never outlined"
    );
    assert_eq!(color(&rt, "HomeNet"), tokens::M3E_CONTROL_ON_SURFACE_MUTED);
    let bluetooth = element(&rt, "control-bluetooth");
    assert_eq!(bluetooth.fill, tokens::M3E_CONTROL_CONTAINER);
    assert_eq!(color(&rt, "Bluetooth"), tokens::M3E_CONTROL_ON_SURFACE);
    assert_eq!(
        element(&rt, "control-sound").fill,
        tokens::M3E_CONTROL_CONTAINER,
        "a muted Sound pill rests on the tonal container"
    );
    assert_eq!(
        element(&rt, "control-power-mode").fill,
        tokens::M3E_CONTROL_CONTAINER
    );
    let pill_width = (360.0 - 28.0 - 10.0) / 2.0;
    for key in [
        "control-wifi",
        "control-bluetooth",
        "control-sound",
        "control-power-mode",
    ] {
        let pill = element(&rt, key);
        assert!((pill.rect[2] - pill_width).abs() <= 0.5, "{key} width");
        assert_eq!(pill.rect[3], 56.0, "{key} height");
    }
    assert!(
        (wifi.rect[2] * 2.0 + 10.0 - 332.0).abs() <= 0.1,
        "two pills and the 10 pt gap fill the 332 pt content width"
    );
    let tile_width = (332.0 - 30.0) / 4.0;
    let tiles = [
        "control-airplane",
        "control-night-light",
        "control-cast",
        "control-accessibility",
        "control-mute",
        "control-lock-tile",
        "control-task-manager",
        "control-show-desktop",
    ];
    for (index, key) in tiles.iter().enumerate() {
        let tile = element(&rt, key);
        assert!((tile.rect[2] - tile_width).abs() <= 0.5, "{key} width");
        assert_eq!((tile.rect[3], tile.radius), (72.0, 18.0), "{key}");
        if index == 4 {
            assert_eq!(
                tile.fill, card.accent,
                "the muted Mute tile is active accent"
            );
            assert_eq!(color(&rt, "Mute"), card.on_accent);
        } else {
            assert_eq!(
                tile.fill, card.container,
                "{key} rests on the tonal container"
            );
        }
    }
}

#[test]
fn material_slider_is_drag_only_with_a_44_pill() {
    let mut state = right_panel(FlyoutKind::QuickSettings);
    let (tx, _rx) = mpsc::channel();
    state.tray.audio_tx = Some(tx);
    let rt = runtime(state);
    let card = PanelTokens::material()
        .quick
        .card
        .expect("Material selects the compact card");
    assert_eq!(element(&rt, "control-volume-slider").rect[3], 44.0);
    assert_eq!(element(&rt, "control-volume-slider").radius, 22.0);
    let track = element(&rt, "control-volume-track");
    assert_eq!(track.role, "slider");
    assert_eq!((track.rect[2], track.rect[3]), (332.0, 44.0));
    assert_eq!(track.fill, card.track, "the pill track is the token track");
    assert_eq!(track.radius, 22.0);
    let fill = element(&rt, "control-volume-fill");
    assert_eq!(fill.fill, tokens::MATERIAL_PRIMARY);
    assert_eq!(fill.rect[3], 44.0);
    assert!(
        keyed(&rt, "control-volume-down").is_empty() && keyed(&rt, "control-volume-up").is_empty(),
        "Material has no step targets"
    );
    assert!(
        rt.find("control-volume-handle").is_none(),
        "the pill fill replaced the separate handle"
    );
    assert!(
        !has_text(&rt, "Volume"),
        "the compact pill has no label line"
    );
    assert!(
        !has_text(&rt, "62%"),
        "the compact pill has no percent line"
    );
}

#[test]
fn material_slider_drag_sends_one_command_per_changed_integer() {
    let mut state = right_panel(FlyoutKind::QuickSettings);
    let (tx, rx) = mpsc::channel();
    state.tray.audio_tx = Some(tx);
    let mut rt = runtime(state);
    let track = element(&rt, "control-volume-track").rect;
    let y = track[1] + track[3] / 2.0;
    let left = track[0] + track[2] * 0.2;
    let right = track[0] + track[2] * 0.8;
    rt.pointer_down(left, y);
    rt.frame(0.0);
    let moves = 60;
    for step in 1..=moves {
        let x = left + (right - left) * step as f32 / moves as f32;
        rt.pointer_move(x, y);
        rt.frame(0.0);
    }
    let mut sent = Vec::new();
    while let Ok(command) = rx.try_recv() {
        if let AudioCommand::SetPercent(percent) = command {
            sent.push(percent);
        }
    }
    assert!(
        sent.len() <= moves + 1,
        "a drag only sends when the integer changes: {} sends for {moves} moves",
        sent.len()
    );
    assert!(
        sent.windows(2).all(|pair| pair[0] < pair[1]),
        "one SetPercent per changed integer, never a duplicate: {sent:?}"
    );
    assert!(sent.iter().all(|&percent| percent <= 100));
    let last = *sent.last().expect("the drag sends a percentage");
    assert!(
        (70..=90).contains(&last),
        "the drag lands near 82%: {sent:?}"
    );
}

#[test]
fn material_slider_is_clamped_at_0_and_100() {
    use super::super::control_centre::drag_percent;
    let track = 328.0;
    let thumb = 20.0;
    assert_eq!(drag_percent(-50.0, track, thumb), 0);
    assert_eq!(drag_percent(0.0, track, thumb), 0);
    assert_eq!(drag_percent(5.0, track, thumb), 0);
    assert_eq!(drag_percent(10.0, track, thumb), 0);
    assert_eq!(drag_percent(164.0, track, thumb), 50);
    assert_eq!(drag_percent(328.0, track, thumb), 100);
    assert_eq!(drag_percent(1000.0, track, thumb), 100);
    assert_eq!(drag_percent(f32::NAN, track, thumb), 0);
    assert_eq!(
        drag_percent(164.0, 20.0, thumb),
        50,
        "a zero travel is honest"
    );
}

#[test]
fn material_menus_are_four_radius_with_48_items() {
    let rt = runtime(jump_state());
    let menu = element(&rt, "app-menu");
    assert_eq!((menu.rect[2], menu.radius), (200.0, 16.0));
    assert_eq!(menu.fill, tokens::MATERIAL_SURFACE_CONTAINER_LOW);
    assert!(
        rt.elements()
            .iter()
            .all(|element| element.key.as_deref() != Some("menu-separator")),
        "Material menus have no separators"
    );
    for key in [
        "app-menu-runas",
        "app-menu-location",
        "app-menu-pin-dock",
        "app-menu-pin-start",
        "app-menu-properties",
        "app-menu-fit",
        "app-menu-close",
        "app-menu-endtask",
    ] {
        let item = element(&rt, key);
        assert_eq!((item.rect[3], item.radius), (48.0, 16.0), "{key}");
    }
    assert_eq!(
        font(&rt, "Run as administrator").0,
        tokens::M3E_LABEL_LARGE.size
    );
}

#[test]
fn material_preview_uses_the_parity_grid_with_no_caret() {
    let (state, middle_y, slot) = preview_state();
    let rt = runtime(state);
    let preview = element(&rt, "island-preview");
    let tile = element(&rt, &format!("island-app-{slot}"));
    assert_eq!(preview.rect[2], 416.0);
    assert!(
        (preview.rect[0] + preview.rect[2] / 2.0 - (tile.rect[0] + tile.rect[2] / 2.0)).abs()
            <= 1.0,
        "the preview centres on the hovered slot: preview {preview:?}, slot {tile:?}"
    );
    assert!(
        (preview.rect[1] + preview.rect[3] - (middle_y - tokens::BAR_PANEL_ANCHOR_GAP)).abs()
            <= 0.5
    );
    assert_eq!(
        font(&rt, "Downloads (minimized)").0,
        tokens::M3E_LABEL_LARGE.size
    );
    assert!(
        rt.elements()
            .iter()
            .any(|element| element.text.as_deref() == Some("Downloads (minimized)"))
    );
    let rows = keyed(&rt, "preview-close-");
    assert_eq!(rows.len(), 2, "two window rows");
    for row in rows {
        assert_eq!((row.rect[2], row.rect[3]), (22.0, 22.0));
    }
}

#[test]
fn material_panels_anchor_8_above_their_plate() {
    let frame = super::super::islands::frame(&material_islands());
    let rt = runtime(right_panel(FlyoutKind::QuickSettings));
    let control = element(&rt, "island-panel-control").rect;
    assert!(
        (control[1] + control[3] - (frame.right.y - tokens::M3E_CONTROL_FLOAT_MARGIN)).abs() <= 0.5,
        "the compact control card floats 12 pt above its plate"
    );
    assert!(control[0] >= 0.0 && control[0] + control[2] <= TEST_WIDTH + 0.5);
    for (kind, key) in [
        (FlyoutKind::Notifications, "island-panel-notifications"),
        (FlyoutKind::Calendar, "island-panel-calendar"),
    ] {
        let rt = runtime(right_panel(kind));
        let panel = element(&rt, key).rect;
        assert!(
            (panel[1] + panel[3] - (frame.right.y - tokens::BAR_PANEL_ANCHOR_GAP)).abs() <= 0.5,
            "{key} sits 8 pt above its plate"
        );
        assert!(panel[0] >= 0.0 && panel[0] + panel[2] <= TEST_WIDTH + 0.5);
    }
    for kind in [FlyoutKind::Start, FlyoutKind::Spotlight] {
        let mut state = material_islands();
        state.flyout = FlyoutState::open(kind, frame.left);
        let rt = runtime(state);
        let key = if kind == FlyoutKind::Start {
            "island-panel-start"
        } else {
            "island-panel-search"
        };
        let panel = element(&rt, key).rect;
        assert!((panel[1] + panel[3] - (frame.left.y - tokens::BAR_PANEL_ANCHOR_GAP)).abs() <= 0.5);
    }
}

#[test]
fn material_notifications_are_tokenized_64_pt_rows() {
    let rt = runtime(right_panel(FlyoutKind::Notifications));
    let panel = element(&rt, "island-panel-notifications").rect;
    let rows: Vec<_> = keyed(&rt, "notification-")
        .into_iter()
        .filter(|row| row.role == "article")
        .collect();
    assert_eq!(rows.len(), 2, "the fixture carries two notifications");
    for row in &rows {
        assert_eq!(row.rect[3], 64.0);
    }
    let icon = element(&rt, "notification-icon-2");
    assert_eq!((icon.rect[2], icon.rect[3]), (24.0, 24.0));
    assert_eq!(
        icon.fill.a, 0.0,
        "the Material notification mark is a bare 24 pt glyph"
    );
    assert_eq!(
        font(&rt, "Weekly review starts in 10 minutes").0,
        tokens::M3E_LABEL_LARGE.size
    );
    assert_eq!(
        font(&rt, "Design review \u{00b7} 9:41 AM"),
        (
            tokens::M3E_LABEL_MEDIUM.size,
            tokens::M3E_LABEL_MEDIUM.weight
        )
    );
    assert!(
        rt.elements()
            .iter()
            .all(|element| element.key.as_deref() != Some("notification-time-2")),
        "the meta line replaces the right-aligned time"
    );
    assert!(
        rt.find("notifications-clear").is_none(),
        "no command, no Clear all footer"
    );
    assert_eq!(panel[3], 454.0);

    let mut state = right_panel(FlyoutKind::Notifications);
    let (tx, _rx) = mpsc::channel();
    state.tray.notifications_tx = Some(tx);
    let rt = runtime(state);
    assert_eq!(
        element(&rt, "island-panel-notifications").rect[3],
        472.0,
        "the combined centre clamps to the 472 pt room"
    );
    let clear = element(&rt, "notifications-clear");
    assert_eq!(
        (clear.rect[3], clear.fill, clear.radius),
        (40.0, tokens::TRANSPARENT, tokens::M3E_ROW_RADIUS)
    );
    assert_eq!(color(&rt, "Clear all"), tokens::MATERIAL_PRIMARY);
    assert_eq!(
        font(&rt, "Clear all"),
        (tokens::M3E_LABEL_LARGE.size, tokens::M3E_LABEL_LARGE.weight)
    );
}

#[test]
fn material_calendar_is_the_252_pt_combined_block() {
    let rt = runtime(right_panel(FlyoutKind::Calendar));
    let panel = element(&rt, "island-panel-calendar").rect;
    assert_eq!((panel[2], panel[3]), (360.0, 454.0));
    assert_eq!(element(&rt, "centre-calendar").rect[3], 252.0);
    assert_eq!(element(&rt, "centre-calendar-header").rect[3], 24.0);
    assert_eq!(element(&rt, "centre-calendar-weekdays").rect[3], 16.0);
    assert_eq!(element(&rt, "centre-calendar-grid").rect[3], 168.0);
    assert_eq!(element(&rt, "centre-calendar-events").rect[3], 36.0);
    assert_eq!(
        font(&rt, "December 2026"),
        (
            tokens::M3E_TITLE_MEDIUM.size,
            tokens::M3E_TITLE_MEDIUM.weight
        )
    );
    let today = element(&rt, "centre-today");
    assert_eq!(
        (today.rect[2], today.rect[3], today.radius, today.fill),
        (24.0, 24.0, 12.0, tokens::MATERIAL_PRIMARY_CONTAINER)
    );
    assert_eq!(color(&rt, "6"), tokens::MATERIAL_ON_PRIMARY_CONTAINER);
    assert_eq!(
        font(&rt, "No events today"),
        (
            tokens::M3E_LABEL_MEDIUM.size,
            tokens::M3E_LABEL_MEDIUM.weight
        )
    );
    assert_eq!(
        color(&rt, "No events today"),
        tokens::MATERIAL_ON_SURFACE_VARIANT
    );
    for key in [
        "centre-calendar-prev",
        "centre-calendar-next",
        "centre-calendar-today",
    ] {
        assert_eq!(element(&rt, key).rect[3], 28.0, "{key}");
    }
}

#[test]
fn material_overflow_sizes_to_whole_rows_and_reports_the_rest() {
    let panel_tokens = material_islands().tokens().panel();
    assert_eq!(
        super::super::panels::overflow_plan(4, &panel_tokens),
        (4, 0)
    );
    assert_eq!(
        super::super::panels::overflow_plan(6, &panel_tokens),
        (3, 3)
    );

    let mut state = material_islands();
    state.apps = BarApps::fixture_many(15);
    let frame = super::super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::Overflow, frame.middle);
    let rt = runtime(state);
    let panel = element(&rt, "island-panel-overflow").rect;
    assert_eq!(panel[3], 282.0);
    let rows = keyed(&rt, "overflow-app-");
    assert_eq!(rows.len(), 4, "four overflow rows are whole");
    for row in &rows {
        assert_eq!(row.rect[3], 48.0);
    }
    let elements = rt.elements();
    for (row, element) in elements.iter().enumerate() {
        if !element
            .key
            .as_deref()
            .is_some_and(|key| key.starts_with("overflow-app-"))
        {
            continue;
        }
        let texts: Vec<_> = elements
            .iter()
            .enumerate()
            .filter(|(index, candidate)| {
                candidate.text.is_some() && descends_from(&elements, *index, row)
            })
            .map(|(_, candidate)| candidate.text.as_deref().unwrap_or_default())
            .collect();
        assert!(
            texts.len() >= 2,
            "an overflow row draws its name and detail: {texts:?}"
        );
        assert_ne!(
            texts[0], texts[1],
            "a window titled like its app never duplicates the title: {texts:?}"
        );
    }
    let last = rows
        .iter()
        .map(|row| row.rect[1] + row.rect[3])
        .fold(0.0_f32, f32::max);
    assert_eq!(
        panel[1] + panel[3] - last,
        tokens::M3E_PANEL_PADDING + tokens::BAR_PANEL_OVERFLOW_BOTTOM
    );
}

/// Whether element `index` sits inside the subtree rooted at `ancestor`.
fn descends_from(
    elements: &[openotch_ui::rune::ElementInfo],
    index: usize,
    ancestor: usize,
) -> bool {
    let mut current = elements.get(index).and_then(|element| element.parent);
    while let Some(parent) = current {
        if parent == ancestor {
            return true;
        }
        current = elements.get(parent).and_then(|element| element.parent);
    }
    false
}

#[test]
fn material_control_centre_status_rows_are_honest() {
    let mut state = right_panel(FlyoutKind::QuickSettings);
    state.tray.system.snapshot.battery_percent = None;
    state.tray.system.snapshot.charging = None;
    let rt = runtime(state);
    assert!(rt.find("control-status-strip").is_none());
    let readout = element(&rt, "control-status-battery");
    assert_eq!(readout.role, "group");
    assert_eq!(
        readout.label.as_deref(),
        Some("Battery: Battery unavailable")
    );
    assert!(
        rt.elements()
            .iter()
            .any(|element| element.text.as_deref() == Some("Battery unavailable"))
    );
    assert!(
        rt.elements().iter().any(|element| {
            element.text.as_deref() == Some("Battery unavailable")
                && element.text_style.as_ref().is_some_and(|style| {
                    (style.size, style.weight)
                        == (
                            tokens::M3E_CONTROL_FOOTER_TEXT.size,
                            tokens::M3E_CONTROL_FOOTER_TEXT.weight,
                        )
                })
        }),
        "the footer battery text uses the 11.5 muted type"
    );
    let gear = element(&rt, "control-gear");
    assert_eq!((gear.rect[2], gear.rect[3]), (28.0, 28.0));
    assert_eq!(gear.label.as_deref(), Some("Settings: unavailable"));
    assert!(!gear.focusable);
}

#[test]
fn material_empty_states_are_one_detail_line() {
    let mut state = right_panel(FlyoutKind::Notifications);
    state.tray.notifications.access = NotificationAccess::Denied;
    state.tray.notifications.reason = Some(String::from("Notifications need permission"));
    let rt = runtime(state);
    assert_eq!(
        font(&rt, "Notifications need permission"),
        (
            tokens::M3E_LABEL_MEDIUM.size,
            tokens::M3E_LABEL_MEDIUM.weight
        )
    );
    assert_eq!(
        color(&rt, "Notifications need permission"),
        tokens::MATERIAL_ON_SURFACE_VARIANT
    );
    assert!(
        keyed(&rt, "notification-")
            .iter()
            .all(|row| row.role != "article")
    );
    assert_eq!(element(&rt, "island-panel-notifications").rect[3], 366.0);
}

#[test]
fn material_disabled_controls_use_the_disabled_tones() {
    let mut state = right_panel(FlyoutKind::QuickSettings);
    state.tray.radios.wifi = None;
    state.tray.radios.bluetooth = None;
    state.tray.wifi =
        openotch_platform::wifi::WifiSnapshot::unavailable("Access denied by Windows");
    state.tray.bluetooth =
        openotch_platform::bluetooth::BluetoothSnapshot::unavailable("Access denied by Windows");
    state.tray.audio = openotch_platform::audio::AudioSnapshot::unavailable();
    state.tray.brightness.supported = false;
    let rt = runtime(state);
    let card = PanelTokens::material()
        .quick
        .card
        .expect("Material selects the compact card");
    for key in ["control-wifi", "control-bluetooth", "control-sound"] {
        let pill = element(&rt, key);
        assert_eq!(pill.fill, card.container, "{key}");
        assert!(!pill.focusable, "{key} is not pressable");
        assert!(
            pill.label
                .as_deref()
                .is_some_and(|label| label.ends_with("unavailable"))
        );
    }
    assert_eq!(color(&rt, "Wi-Fi"), card.text_disabled);
    assert_eq!(
        element(&rt, "control-wifi").label.as_deref(),
        Some("Wi-Fi: unavailable")
    );
    assert!(
        keyed(&rt, "control-brightness-track")
            .iter()
            .all(|track| !track.focusable),
        "an unsupported brightness paints the track only"
    );
    assert!(
        rt.elements().iter().any(|element| {
            element.text.as_deref() == Some("Unavailable")
                && element.text_color == Some(card.text_disabled)
        }),
        "the unavailable pill subtitle stays visible disabled ink"
    );
}

#[test]
fn material_bar_context_menu_is_reachable_on_the_island_bar() {
    let mut state = material_islands();
    state.menu = Some(MenuState {
        x: 700.0,
        y: 500.0,
        app: None,
    });
    let rt = runtime(state);
    let menu = element(&rt, "bar-context-menu");
    assert_eq!((menu.rect[2], menu.rect[3]), (200.0, 116.0));
    assert_eq!(menu.radius, tokens::M3E_MENU_RADIUS);
    assert_eq!(menu.fill, tokens::MATERIAL_MENU_SURFACE);
    assert_eq!(menu.fill, tokens::MATERIAL_SURFACE_CONTAINER_LOW);
    let rt = runtime(jump_state());
    assert!(
        rt.elements()
            .iter()
            .all(|element| element.key.as_deref() != Some("bar-context-menu")),
        "an app jump menu never paints the bar context menu"
    );
}

/// An iOS island state with Start open, for the shared panel's motion.
fn ios_start_state() -> BarState {
    let mut state = islands();
    let frame = super::super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
    state
}

/// Open a Material panel from a pointer press, as a user does.
fn press_open(state: BarState, key: &str) -> Runtime<BarState> {
    let mut rt = runtime(state);
    press(&mut rt, key);
    rt
}

#[test]
fn material_panel_and_menu_curves_are_the_m3e_values() {
    use openotch_ui::rune::{Curve, Easing};

    // M3E emphasized decelerate and accelerate, timed like the design names
    // them. A view that swapped two of these would still compile, so the
    // numbers are pinned here.
    let decelerate = Easing::cubic(0.05, 0.7, 0.1, 1.0);
    let accelerate = Easing::cubic(0.3, 0.0, 0.8, 0.15);
    assert_eq!(tokens::M3E_PANEL_ENTER, Curve::tween(0.25, decelerate));
    assert_eq!(tokens::M3E_PANEL_EXIT, Curve::tween(0.18, accelerate));
    assert_eq!(tokens::M3E_MENU_ENTER, Curve::tween(0.15, decelerate));
    assert_eq!(tokens::M3E_MENU_EXIT, Curve::tween(0.10, accelerate));
}

#[test]
fn material_menu_lands_on_its_curve_before_the_panel() {
    // Both surfaces open from a pointer input, so both entrances play. At
    // 0.18 s the menu's 0.15 s curve has landed and the panel's 0.25 s curve
    // has not, so each one reads its own named token. Rune's element info has
    // no motion field, so this measures the presented opacity instead.
    let mut panel = press_open(material_islands(), "island-start");
    assert!(
        element(&panel, "island-panel-start").opacity < 1.0,
        "the panel starts its enter curve"
    );

    // Right-press the first visible slot, which opens that app's jump menu.
    let state = material_islands();
    let frame = super::super::islands::frame(&state);
    let visible = state.apps.ordered();
    let x = super::super::islands::middle_slot_center(&state, frame.middle, 0, visible.len());
    let y = frame.middle.y + frame.middle.height / 2.0;
    let mut menu = runtime(state);
    menu.secondary_down(x, y);
    menu.secondary_up(x, y);
    menu.frame(0.0);
    assert!(
        element(&menu, "app-menu").opacity < 1.0,
        "the menu starts its enter curve"
    );

    panel.frame(0.18);
    menu.frame(0.18);
    assert_eq!(
        element(&menu, "app-menu").opacity,
        1.0,
        "the 0.15 s menu enter has landed"
    );
    assert!(
        element(&panel, "island-panel-start").opacity < 1.0,
        "the 0.25 s panel enter is still running"
    );
    panel.frame(0.10);
    assert_eq!(
        element(&panel, "island-panel-start").opacity,
        1.0,
        "the panel enter lands at 0.25 s"
    );
}

#[test]
fn material_panel_rises_from_one_anchor_gap() {
    let settled = element(
        &runtime(material_panel(FlyoutKind::Start, "")),
        "island-panel-start",
    )
    .rect;
    let mut rt = press_open(material_islands(), "island-start");
    let opening = element(&rt, "island-panel-start").rect;
    assert!(
        (opening[1] - settled[1] - tokens::BAR_PANEL_ANCHOR_GAP).abs() <= 0.5,
        "the panel starts one anchor gap below its place: {} vs {}",
        opening[1],
        settled[1]
    );
    for _ in 0..20 {
        rt.frame(0.05);
    }
    let landed = element(&rt, "island-panel-start").rect;
    assert!(
        (landed[1] - settled[1]).abs() <= 0.5,
        "the panel settles on its anchor"
    );
}

#[test]
fn reduced_motion_lands_the_material_panel_at_once() {
    let settled = element(
        &runtime(material_panel(FlyoutKind::Start, "")),
        "island-panel-start",
    )
    .rect;
    let mut state = material_islands();
    state.reduce_motion = true;
    let mut rt = press_open(state, "island-start");
    assert_eq!(
        element(&rt, "island-panel-start").rect,
        settled,
        "no travel: the panel is at its final place on the first frame"
    );
    for _ in 0..10 {
        rt.frame(0.05);
        assert_eq!(
            element(&rt, "island-panel-start").rect,
            settled,
            "no overshoot: every later frame rests on the same place"
        );
    }
}

#[test]
fn ios_panel_keeps_its_motion_without_travel() {
    let settled = element(&runtime(ios_start_state()), "island-panel-start").rect;
    let mut rt = runtime(islands());
    press(&mut rt, "island-start");
    let opening = element(&rt, "island-panel-start");
    assert_eq!(
        opening.rect, settled,
        "the shared iOS panel still lands in place, as it always did"
    );
    assert!(opening.opacity < 1.0, "iOS keeps its own entrance fade");
}

#[test]
fn material_focus_ring_is_keyboard_only_and_three_dips() {
    assert_eq!(tokens::M3E_FOCUS_RING, 3.0);
    assert_eq!(
        material_islands().tokens().panel().focus_ring,
        tokens::M3E_FOCUS_RING,
        "the Material panel value carries the 3 pt ring"
    );

    // A pointer press moves focus into the bar but never rings it.
    let mut rt = runtime(material_islands());
    let (x, y) = rt.find("island-start").expect("Start is laid out");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(
        rt.elements().iter().any(|element| element.focused),
        "the press moves focus into the bar"
    );
    assert!(
        rt.elements().iter().all(|element| !element.focus_visible),
        "a click shows no focus ring"
    );

    // The keyboard path shows it: Tab lands on a focusable target.
    rt.key(KeyEvent {
        key: Key::Tab,
        mods: Mods::default(),
    });
    rt.frame(0.0);
    assert!(
        rt.elements()
            .iter()
            .any(|element| element.focusable && element.focus_visible),
        "Tab shows the keyboard focus ring"
    );
}

#[test]
fn material_glass_surfaces_request_host_glass_and_frost_the_fixture() {
    use openotch_ui::rune::WindowBackdrop;

    let mut state = material_islands();
    state.set_fixture_wallpaper(crate::glass::FIXTURE_GLASS_BLUR);
    let frame = super::super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
    let rt = runtime(state);
    assert!(rt.find("fixture-wallpaper").is_some());
    for key in ["island-left", "island-middle", "island-right"] {
        let plate = element(&rt, key);
        assert_eq!(
            plate.fill,
            tokens::M3E_PANEL_GLASS_FALLBACK,
            "{key} fixture dense fallback"
        );
        assert!(
            (plate.backdrop_blur - crate::glass::FIXTURE_GLASS_BLUR).abs() < 0.01,
            "{key} fixture blur reaches the plate"
        );
    }
    let panel = element(&rt, "island-panel-start");
    assert_eq!(panel.fill, tokens::M3E_PANEL_GLASS_FALLBACK);
    assert!((panel.backdrop_blur - crate::glass::FIXTURE_GLASS_BLUR).abs() < 0.01);
    assert!(
        rt.system_materials().is_empty(),
        "headless paints the dense fallback, not host glass"
    );

    let mut state = material_islands();
    let frame = super::super::islands::frame(&state);
    state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
    let mut rt = runtime(state);
    rt.set_window_backdrop_supported(WindowBackdrop::Acrylic, true);
    rt.frame(1.0);
    let plate = element(&rt, "island-left");
    assert_eq!(plate.fill, tokens::M3E_PANEL_GLASS);
    assert!((plate.fill.a - 0.88).abs() < 0.001, "translucent host tint");
    let panel = element(&rt, "island-panel-start");
    assert_eq!(panel.fill, tokens::M3E_PANEL_GLASS);
    let draws = rt.system_materials();
    assert!(!draws.is_empty(), "native Material requests host Glass");
    assert!(
        draws
            .iter()
            .all(|draw| draw.material == openotch_ui::rune::SystemMaterial::Glass),
        "every Material native draw is Glass"
    );
}
