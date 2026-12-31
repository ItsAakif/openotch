//! The Haze three-island sheet: geometry, slots, tray and panel shell.

use openotch_ui::rune::WindowBackdrop;

use super::*;

/// A deterministic Haze three-island state wide enough for the full fixture.
fn haze_islands() -> BarState {
    BarState {
        theme: Theme::Haze,
        accent: tokens::HAZE_ACCENT,
        visibility: State::Shown,
        islands: true,
        apps: BarApps::fixture(),
        tray: BarTray::fixture(),
        taskbar_tray: true,
        edge_inset: tokens::BAR_ISLAND_MARGIN,
        bar_width: TEST_WIDTH,
        ..BarState::default()
    }
}

/// A runtime for one Haze state at a chosen display width.
fn haze_runtime(state: BarState, width: f32) -> Runtime<BarState> {
    runtime_sized(state, width, tokens::BAR_ISLAND_WINDOW_HEIGHT)
}

#[test]
fn haze_is_three_48_plates_on_one_baseline_with_8_pt_margins() {
    let rt = runtime(haze_islands());
    let left = element(&rt, "island-left");
    let middle = element(&rt, "island-middle");
    let right = element(&rt, "island-right");
    for (name, plate) in [("left", &left), ("middle", &middle), ("right", &right)] {
        assert_eq!(plate.rect[3], 48.0, "{name} plate is 48 high");
        assert_eq!(plate.radius, 16.0, "{name} plate radius is 16");
        assert_eq!(
            plate.fill,
            openotch_ui::haze_tokens::HAZE_GLASS_FALLBACK,
            "{name} plate fill is the dense neutral glass fallback"
        );
        let bottom = plate.rect[1] + plate.rect[3];
        assert!(
            (bottom - (tokens::BAR_ISLAND_WINDOW_HEIGHT - 8.0)).abs() <= 0.5,
            "{name} plate keeps the 8 pt bottom margin: {bottom}"
        );
    }
    assert_eq!(left.rect[0], 8.0);
    assert_eq!(left.rect[2], tokens::HAZE_ISLAND_LEFT_WIDTH);
    assert_eq!(right.rect[2], tokens::HAZE_ISLAND_RIGHT_WIDTH_OVERFLOW);
    assert!(
        (right.rect[0] + right.rect[2] - (TEST_WIDTH - 8.0)).abs() <= 0.5,
        "the right plate keeps the 8 pt trailing margin"
    );
    assert!(left.rect[0] + left.rect[2] < middle.rect[0]);
    assert!(middle.rect[0] + middle.rect[2] < right.rect[0]);
    assert!(
        (middle.rect[0] + middle.rect[2] / 2.0 - TEST_WIDTH / 2.0).abs() <= 1.0,
        "the middle plate is centred"
    );
    assert!(
        rt.system_materials().is_empty(),
        "headless paints the dense fallback, not the native material"
    );
}

#[test]
fn haze_fixture_blur_frosts_the_scene_wallpaper() {
    let mut state = haze_islands();
    state.set_fixture_wallpaper(crate::glass::FIXTURE_GLASS_BLUR);
    let rt = runtime(state);
    let plate = element(&rt, "island-left");
    assert_eq!(
        plate.fill,
        openotch_ui::haze_tokens::HAZE_GLASS_FALLBACK,
        "the fixture keeps the dense fallback tint"
    );
    assert!(
        (plate.backdrop_blur - crate::glass::FIXTURE_GLASS_BLUR).abs() < 0.01,
        "the fixture blur reaches the glass plate: {}",
        plate.backdrop_blur
    );
    assert!(rt.find("fixture-wallpaper").is_some());
}

#[test]
fn haze_full_and_narrow_thresholds_are_796_and_460() {
    let full = haze_runtime(haze_islands(), tokens::HAZE_ISLAND_FULL_DISPLAY_OVERFLOW);
    assert_eq!(
        element(&full, "island-left").rect[2],
        tokens::HAZE_ISLAND_LEFT_WIDTH
    );
    assert_eq!(
        element(&full, "island-right").rect[2],
        tokens::HAZE_ISLAND_RIGHT_WIDTH_OVERFLOW
    );
    assert!(full.find("island-search").is_some());
    assert!(full.find("island-wifi").is_some());
    assert!(full.find("bar-tray-overflow").is_some());
    assert!(element(&full, "island-middle").rect[2] > 0.0);

    let mut narrow_state = haze_islands();
    narrow_state.bar_width = tokens::HAZE_ISLAND_FULL_DISPLAY_OVERFLOW - 1.0;
    let narrow = haze_runtime(
        narrow_state,
        tokens::HAZE_ISLAND_FULL_DISPLAY_OVERFLOW - 1.0,
    );
    assert!(
        narrow.find("bar-tray-overflow").is_none(),
        "the narrow right plate hides the overflow chevron"
    );
    assert_eq!(element(&narrow, "island-left").rect[2], 56.0);
    assert_eq!(
        element(&narrow, "island-right").rect[2],
        tokens::HAZE_ISLAND_RIGHT_SECONDARY_WIDTH
    );
    assert!(narrow.find("island-start").is_some());
    assert!(
        narrow.find("island-search").is_none(),
        "the narrow left plate drops the search field"
    );
    assert!(
        narrow.find("island-wifi").is_none(),
        "the narrow right plate drops the status symbols"
    );
    assert!(
        narrow.find("island-bell").is_none(),
        "the narrow primary plate keeps battery + clock only"
    );
    assert!(
        narrow.find("island-battery").is_some(),
        "the narrow primary plate keeps the battery glyph"
    );
    assert!(narrow.find("island-clock").is_some());
    assert!(narrow.find("island-middle").is_some());

    let mut middle_state = haze_islands();
    middle_state.bar_width = tokens::HAZE_ISLAND_NARROW_DISPLAY;
    let middle = haze_runtime(middle_state, tokens::HAZE_ISLAND_NARROW_DISPLAY);
    assert!(
        middle.find("island-middle").is_some(),
        "460 pt still keeps the middle plate"
    );
    assert_eq!(element(&middle, "island-left").rect[2], 56.0);
    assert_eq!(element(&middle, "island-right").rect[2], 140.0);

    let mut tiny_state = haze_islands();
    tiny_state.bar_width = tokens::HAZE_ISLAND_NARROW_DISPLAY - 1.0;
    let tiny = haze_runtime(tiny_state, tokens::HAZE_ISLAND_NARROW_DISPLAY - 1.0);
    assert!(
        tiny.find("island-middle").is_none(),
        "below 460 pt the middle plate drops"
    );
    assert_eq!(element(&tiny, "island-left").rect[2], 56.0);
    assert_eq!(element(&tiny, "island-right").rect[2], 140.0);
}

#[test]
fn haze_panel_rooms_and_start_fit_476_656_680() {
    for (overlay_h, room_h) in [(540.0, 476.0), (720.0, 656.0), (744.0, 680.0)] {
        let mut state = haze_islands();
        state.bar_height = overlay_h;
        let frame = super::super::islands::frame(&state);
        let room = room_for(&state, frame.left);
        assert_eq!(room.height, room_h, "Haze room at {overlay_h}");
        let panel_tokens = state.tokens().panel();
        assert_eq!(panel_tokens.control_height, 556.0);
        assert_eq!(panel_tokens.start_max_height, 680.0);
        assert!(panel_tokens.start_min_height <= room_h);
        state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
        let rt = runtime_sized(state, TEST_WIDTH, overlay_h);
        let panel = element(&rt, "island-panel-start").rect;
        assert!(
            panel[3] > 0.0 && panel[3] <= room_h,
            "the Haze Start fits the {room_h} room at {overlay_h}: {panel:?}"
        );
        assert!(panel[1] >= 0.0, "the Haze Start stays below the top");
        assert!(
            (panel[1] + panel[3] - (frame.left.y - tokens::BAR_PANEL_ANCHOR_GAP)).abs() <= 0.5,
            "the Haze Start anchors 8 pt above its plate at {overlay_h}"
        );
    }
}

#[test]
fn haze_left_island_has_start_and_a_220_by_40_search_field() {
    let rt = runtime(haze_islands());
    let start = element(&rt, "island-start");
    assert_eq!(start.role, "button");
    assert_eq!((start.rect[2], start.rect[3]), (40.0, 40.0));
    assert_eq!(start.radius, 12.0);
    let search = element(&rt, "island-search");
    assert_eq!((search.rect[2], search.rect[3]), (220.0, 40.0));
    assert_eq!(search.radius, 12.0);
    assert_eq!(search.fill, openotch_ui::haze_tokens::ISLAND_FIELD);
    assert!(
        search.fill.a < 0.5,
        "the Haze search field is translucent glass, not an opaque raised block"
    );
    assert_eq!(search.border_color, Some(tokens::HAZE_BORDER));
    assert_eq!(element(&rt, "island-search-input").role, "textbox");
    assert!(
        start.rect[0] + start.rect[2] <= search.rect[0],
        "Start precedes the search field"
    );
}

#[test]
fn haze_start_opens_the_sheet_panel_anchored_above_the_plate() {
    let mut rt = runtime(haze_islands());
    let plate = element(&rt, "island-left").rect;
    press(&mut rt, "island-start");
    assert_eq!(rt.state.flyout.kind(), Some(FlyoutKind::Start));
    // Land the 200 ms Rise entrance before measuring the panel geometry.
    rt.frame(1.0);
    let panel = element(&rt, "island-panel-start");
    assert_eq!(panel.rect[2], tokens::HAZE_PANEL_START_WIDTH);
    assert!(panel.rect[3] <= tokens::HAZE_PANEL_ROOM);
    assert_eq!(panel.radius, 16.0);
    assert_eq!(
        panel.fill,
        openotch_ui::rune::Color::TRANSPARENT,
        "the shared shell paints no second surface around the Start sheet"
    );
    let sheet = element(&rt, "start-haze-body");
    assert_eq!(sheet.fill, openotch_ui::haze_tokens::HAZE_GLASS_FALLBACK);
    assert_eq!(sheet.rect, panel.rect);
    assert_eq!(sheet.radius, 16.0);
    assert!(
        (panel.rect[1] + panel.rect[3] - (plate[1] - tokens::BAR_PANEL_ANCHOR_GAP)).abs() <= 0.5,
        "the sheet panel sits one 8 pt anchor gap above the left plate"
    );
    assert!(rt.find("start-search-field").is_some());
}

#[test]
fn haze_slots_use_teal_foreground_underline_and_untinted_artwork() {
    let state = haze_islands();
    let order = state.apps.ordered();
    let rt = runtime(state);
    let foreground = element(&rt, "island-app-0");
    assert_eq!((foreground.rect[2], foreground.rect[3]), (40.0, 40.0));
    assert_eq!(foreground.radius, 12.0);
    assert_eq!(
        foreground.fill,
        tokens::HAZE_TEAL.alpha(openotch_ui::haze_tokens::ISLAND_FOCUS_ALPHA)
    );
    assert!(
        foreground.fill.a < 0.5,
        "the foreground slot paints a translucent accent wash, not opaque teal"
    );
    let underline = element(&rt, "island-underline-0");
    assert_eq!(
        (underline.rect[2], underline.rect[3]),
        (14.0, 2.0),
        "the foreground underline is 14 x 2"
    );
    assert_eq!(underline.fill, tokens::HAZE_ACCENT);
    assert!(
        (underline.rect[1] + underline.rect[3] - (foreground.rect[1] + 40.0 - 3.0)).abs() <= 0.5,
        "the underline sits 3 pt above the slot bottom"
    );
    assert!(rt.find("island-artwork-0").is_some());

    let running = element(&rt, "island-running-1");
    assert_eq!(
        (running.rect[2], running.rect[3]),
        (6.0, 3.0),
        "the running state pill is 6 x 3"
    );
    assert_eq!(running.fill, tokens::TEXT_SECONDARY);
    let background = element(&rt, "island-app-1");
    assert_eq!(background.fill, tokens::TRANSPARENT);
    let expected_label = super::super::view::app_label(&rt.state.apps.snapshot.apps[order[1]]);
    assert_eq!(background.label.as_deref(), Some(expected_label.as_str()));

    // No slot paints a tinted hue tile or raised slab behind the artwork.
    for (slot, _) in order.iter().enumerate().take(6) {
        let tile = element(&rt, &format!("island-app-{slot}"));
        assert!(
            tile.fill == tokens::TRANSPARENT
                || tile.fill == foreground.fill
                || tile.fill == openotch_ui::haze_tokens::ISLAND_HOVER,
            "slot {slot} paints only a translucent sheet state, got {}",
            tile.fill.hex()
        );
        assert!(
            tile.fill.a < 0.5,
            "slot {slot} stays translucent, got alpha {}",
            tile.fill.a
        );
    }
    assert!(
        rt.elements()
            .iter()
            .all(|element| element.text.as_deref() != Some("D")),
        "the missing-icon fixture app falls back to a neutral glyph, not a monogram"
    );
}

#[test]
fn haze_hover_paints_the_sheet_hover_wash() {
    let mut state = haze_islands();
    let order = state.apps.ordered();
    state.hovered = Some(order[1]);
    let rt = runtime(state);
    assert_eq!(
        element(&rt, "island-app-1").fill,
        openotch_ui::haze_tokens::ISLAND_HOVER
    );
}

#[test]
fn haze_right_island_has_status_bell_and_clock_with_no_divider() {
    let mut rt = runtime(haze_islands());
    for key in [
        "island-wifi",
        "island-bluetooth",
        "island-volume",
        "island-battery",
        "island-bell",
        "island-clock",
    ] {
        assert!(rt.find(key).is_some(), "the full Haze tray draws {key}");
    }
    assert!(
        rt.find("island-separator").is_none(),
        "the Haze right plate has no divider"
    );
    let wifi = element(&rt, "island-wifi");
    assert_eq!((wifi.rect[2], wifi.rect[3]), (32.0, 40.0));
    assert_eq!(wifi.label.as_deref(), Some("Wi-Fi on"));
    assert!(wifi.focusable);
    let bell = element(&rt, "island-bell");
    assert_eq!(bell.label.as_deref(), Some("2 unread notifications"));
    let clock = element(&rt, "island-clock");
    assert_eq!((clock.rect[2], clock.rect[3]), (84.0, 40.0));
    assert_eq!(clock.label.as_deref(), Some("Open calendar"));
    let time = rt
        .elements()
        .into_iter()
        .find(|element| element.text.as_deref() == Some("9:41 AM"))
        .expect("the Haze clock shows the fixture time");
    let style = time.text_style.expect("the clock text has a style");
    assert_eq!(
        (style.size, style.weight),
        (
            tokens::HAZE_ISLAND_CLOCK_TEXT.size,
            tokens::HAZE_ISLAND_CLOCK_TEXT.weight
        )
    );
    assert!(
        rt.elements()
            .iter()
            .any(|element| element.text.as_deref() == Some("Sun, Dec 6")),
        "the Haze clock shows the compact date"
    );

    press(&mut rt, "island-wifi");
    assert_eq!(rt.state.flyout.kind(), Some(FlyoutKind::QuickSettings));
    press(&mut rt, "island-bell");
    assert_eq!(rt.state.flyout.kind(), Some(FlyoutKind::Notifications));
}

#[test]
fn haze_clock_aligns_with_its_content_column() {
    let state = haze_islands();
    let island = state.tokens().islands();
    let rt = runtime(state);
    let clock = element(&rt, "island-clock").rect;
    assert_eq!(clock[2], island.clock_width);
    assert_eq!(clock[2], 84.0);
    let time = text_element(&rt, "9:41 AM");
    let date = text_element(&rt, "Sun, Dec 6");
    assert!(
        (time.rect[0] - clock[0]).abs() <= 0.5,
        "the Haze time starts at the column start: {:?} vs {clock:?}",
        time.rect
    );
    assert!(
        (date.rect[0] - clock[0]).abs() <= 0.5,
        "the Haze date starts at the column start: {:?} vs {clock:?}",
        date.rect
    );
    for (name, text) in [("time", &time), ("date", &date)] {
        assert!(
            text.rect[0] >= clock[0] - 0.5
                && text.rect[0] + text.rect[2] <= clock[0] + clock[2] + 0.5,
            "the Haze {name} stays inside the clock: {:?} vs {clock:?}",
            text.rect
        );
    }
    let right = element(&rt, "island-right").rect;
    assert!(
        (clock[0] + clock[2] - (right[0] + right[2] - tokens::HAZE_ISLAND_PAD)).abs() <= 0.5,
        "the Haze clock ends at the plate padding: clock {clock:?}, plate {right:?}"
    );
}

#[test]
fn haze_secondary_and_narrow_keep_only_bell_and_clock() {
    let mut state = haze_islands();
    state.is_primary = false;
    let rt = runtime(state);
    assert_eq!(
        element(&rt, "island-right").rect[2],
        tokens::HAZE_ISLAND_RIGHT_SECONDARY_WIDTH
    );
    assert!(rt.find("island-bell").is_some());
    assert!(rt.find("island-clock").is_some());
    for key in [
        "island-wifi",
        "island-bluetooth",
        "island-volume",
        "island-battery",
    ] {
        assert!(rt.find(key).is_none(), "the secondary plate omits {key}");
    }
}

#[test]
fn haze_peek_leaves_only_the_edge_trigger() {
    let mut state = haze_islands();
    state.auto_hide = true;
    state.visibility = State::Peek;
    let rt = runtime(state);
    assert!(rt.find("island-edge").is_some());
    assert!(rt.find("island-left").is_none());
    assert!(rt.find("island-middle").is_none());
    assert!(rt.find("island-right").is_none());
}

#[test]
fn haze_is_forced_through_the_islands_even_when_the_flag_is_off() {
    let mut state = haze_islands();
    state.islands = false;
    state.edge_inset = 0.0;
    let rt = runtime(state);
    assert!(rt.find("island-left").is_some());
    assert!(rt.find("island-middle").is_some());
    assert!(rt.find("island-right").is_some());
    assert!(rt.find("bar-body").is_none());
    assert_eq!(element(&rt, "island-left").rect[3], 48.0);
}

#[test]
fn haze_glass_never_requests_a_host_material_even_when_acrylic_is_available() {
    let mut state = haze_islands();
    state.acrylic = false;
    let mut rt = runtime(state);
    assert_eq!(
        element(&rt, "island-left").fill,
        openotch_ui::haze_tokens::HAZE_GLASS_FALLBACK,
        "the authored Haze plate fill is always the translucent neutral tint"
    );
    assert!(rt.system_materials().is_empty());

    rt.set_window_backdrop_supported(WindowBackdrop::Acrylic, true);
    rt.frame(1.0);
    let plate = element(&rt, "island-left");
    assert_eq!(plate.fill, openotch_ui::haze_tokens::HAZE_GLASS_FALLBACK);
    assert!((plate.fill.a - 0.60).abs() < 1e-3);
    assert_eq!(
        plate.radius, 16.0,
        "the authored plate keeps its pill radius"
    );
    assert!(
        rt.system_materials().is_empty(),
        "Haze never requests host Acrylic, so no rectangular native visual can appear"
    );
}

#[test]
fn haze_island_controls_paint_only_translucent_fills() {
    let mut state = haze_islands();
    state.flyout = FlyoutState::open(FlyoutKind::Start, Rect::new(8.0, 0.0, 100.0, 48.0));
    let rt = runtime(state);
    let islands = rt.state.tokens().islands();
    let start = element(&rt, "island-start");
    assert_eq!(
        start.fill, islands.state_focus,
        "the open Start target uses the translucent accent wash"
    );
    assert!(start.fill.a < 0.5, "Start stays translucent");
    let search = element(&rt, "island-search");
    assert!(search.fill.a < 0.5, "the search field stays translucent");
    let clock = element(&rt, "island-clock");
    assert!(
        clock.fill == tokens::TRANSPARENT || clock.fill.a < 0.5,
        "the clock stays translucent"
    );
    for key in [
        "island-wifi",
        "island-bluetooth",
        "island-volume",
        "island-battery",
        "island-bell",
        "bar-tray-overflow",
    ] {
        assert_eq!(
            element(&rt, key).fill,
            tokens::TRANSPARENT,
            "{key} rests with no opaque fill"
        );
    }
    for element in rt.elements() {
        assert_ne!(
            element.fill,
            tokens::HAZE_RAISED,
            "no Haze island control paints the opaque raised block: {:?}",
            element.key
        );
    }
    let slots = rt
        .elements()
        .into_iter()
        .filter(|element| {
            element
                .key
                .as_deref()
                .is_some_and(|key| key.starts_with("island-app-"))
        })
        .collect::<Vec<_>>();
    assert!(!slots.is_empty(), "the Haze islands draw app slots");
    for slot in slots {
        assert!(
            slot.fill.a < 0.5,
            "slot {:?} fill stays translucent, got alpha {}",
            slot.key,
            slot.fill.a
        );
    }
}

#[test]
fn haze_context_menu_uses_the_sheet_surface() {
    let mut state = haze_islands();
    state.menu = Some(MenuState {
        x: 700.0,
        y: 500.0,
        app: None,
    });
    let rt = runtime(state);
    let menu = element(&rt, "bar-context-menu");
    assert_eq!(menu.rect[2], tokens::HAZE_BAR_MENU_WIDTH);
    assert_eq!(menu.radius, tokens::HAZE_MENU_RADIUS);
    assert_eq!(menu.fill, tokens::HAZE_PAGE);
    assert!(rt.find("bar-menu-taskmgr").is_some());
    assert!(rt.find("bar-menu-taskbar").is_some());
}
