//! Unit and headless tests for the settings window.

use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use openotch_platform::appbar::AppBarError;
use openotch_platform::clipboard::ClipboardWrite;
use openotch_platform::wallpaper::{Thumbnail, WallpaperError, WallpaperFit};
use openotch_ui::rune::{
    DisplayTarget, ElementInfo, Env, Key, KeyEvent, Mods, NativeDisplayId, Runtime, TextEdit,
};
use openotch_ui::settings_tokens as st;

use super::*;
use crate::clipboard::ClipboardCount;
use crate::config::{
    AccentSource, BarTheme, DockSize, Extras, OpenTrigger, ProgressStyle, SearchAffordance,
    Settings, Theme,
};
use crate::notch::{CollapsedStyle, DisplayChoice, LastTool, PanelTab, Shape, Surface, Visibility};

/// One recorded live accent call: source, custom bytes, dynamic flag, Windows
/// bytes and the resolved bar theme.
type AccentCall = (AccentSource, [u8; 3], bool, [u8; 3], Theme);

/// Both iOS shapes, both collapsed styles and their visible preview captions.
/// iOS always renders glass, so the caption never names Black or Graphite.
const PREVIEW_COMBOS: [(Shape, CollapsedStyle, &str); 4] = [
    (Shape::Notch, CollapsedStyle::Bar, "Notch · Glass"),
    (Shape::Island, CollapsedStyle::Bar, "Island · Glass"),
    (
        Shape::Notch,
        CollapsedStyle::MinimalLine,
        "Minimal line · Notch · Glass",
    ),
    (
        Shape::Island,
        CollapsedStyle::MinimalLine,
        "Minimal line · Island · Glass",
    ),
];

/// A stand-in secondary target; only equality and routing are asserted here.
fn fake_secondary() -> DisplayTarget {
    DisplayTarget::Native(NativeDisplayId::Windows(42))
}

fn element(rt: &Runtime<SettingsWindowState>, key: &str) -> ElementInfo {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("{key} lays out"))
}

fn has_text(rt: &Runtime<SettingsWindowState>, wanted: &str) -> bool {
    rt.elements()
        .iter()
        .any(|element| element.text.as_deref() == Some(wanted))
}

fn search_entry_exists(page: &str, row: &str) -> bool {
    super::pages::search_entries()
        .iter()
        .any(|entry| entry.page == page && entry.row == row)
}

fn render(state: SettingsWindowState) -> Runtime<SettingsWindowState> {
    render_scaled(state, 1.0)
}

/// Render at an explicit DPI scale so text rounding is exercised.
fn render_scaled(state: SettingsWindowState, scale: f32) -> Runtime<SettingsWindowState> {
    render_scaled_sized(state, scale, st::WINDOW_WIDTH, st::WINDOW_HEIGHT)
}

/// Render at an explicit size and 1x scale, for short-work-area tests.
fn render_sized(
    state: SettingsWindowState,
    width: f32,
    height: f32,
) -> Runtime<SettingsWindowState> {
    render_scaled_sized(state, 1.0, width, height)
}

/// Render at an explicit size and DPI scale.
fn render_scaled_sized(
    state: SettingsWindowState,
    scale: f32,
    width: f32,
    height: f32,
) -> Runtime<SettingsWindowState> {
    let mut rt = Runtime::new(state, view, (width, height), Env::new(true, scale));
    rt.frame(0.0);
    rt
}

/// A runtime attached to the real app spec, so `on_key` and `poll` run.
fn app_render(state: SettingsWindowState) -> Runtime<SettingsWindowState> {
    let mut rt = openotch_ui::rune::App::new(app_spec())
        .init(move || state)
        .headless_runtime((st::WINDOW_WIDTH, st::WINDOW_HEIGHT), Env::new(true, 1.0));
    rt.frame(0.0);
    rt
}

#[test]
fn set_shape_updates_state_and_sends_one_settings() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut state = SettingsWindowState {
        settings_tx: Some(tx),
        launch_at_startup: true,
        ..SettingsWindowState::default()
    };

    assert!(state.set_shape(Shape::Island));
    assert_eq!(state.shape, Shape::Island);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            shape: Shape::Island,
            launch_at_startup: true,
            ..Settings::default()
        }),
        "a shape change carries the current launch flag"
    );
    assert!(rx.try_recv().is_err(), "exactly one settings message");

    assert!(!state.set_shape(Shape::Island));
    assert!(rx.try_recv().is_err(), "no message for a no-op");
}

#[test]
fn toggle_startup_flips_state_and_sends_one_settings() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut state = SettingsWindowState {
        settings_tx: Some(tx),
        ..SettingsWindowState::default()
    };

    assert!(!state.launch_at_startup, "launch at login starts off");
    assert!(state.toggle_startup(), "the first press turns it on");
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            launch_at_startup: true,
            ..Settings::default()
        })
    );
    assert!(rx.try_recv().is_err(), "exactly one settings message");

    assert!(!state.toggle_startup(), "the second press turns it off");
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            launch_at_startup: false,
            ..Settings::default()
        })
    );
    assert!(rx.try_recv().is_err(), "exactly one settings message");
}

#[test]
fn view_has_the_header_nav_and_search_frame() {
    let rt = render(SettingsWindowState::default());

    let header = element(&rt, "settings-header");
    assert!((header.rect[3] - st::RAIL_HEADER_HEIGHT).abs() < 0.5);
    let nav = element(&rt, "settings-nav");
    assert!((nav.rect[2] - st::RAIL_WIDTH).abs() < 0.5);
    let shell = element(&rt, "settings-search-shell");
    assert!((shell.rect[2] - st::SEARCH_FIELD_WIDTH).abs() < 0.5);
    assert!((shell.rect[3] - st::SEARCH_HEIGHT).abs() < 0.5);
    let search = element(&rt, "settings-search");
    assert_eq!(search.role, "textbox");
    assert_eq!(search.label.as_deref(), Some("Search settings"));
    assert_eq!(nav.role, "tablist");

    assert!(has_text(&rt, "Openotch"));
    assert!(
        !has_text(&rt, "v0.1.0"),
        "the rail header has no version text"
    );
    assert!(rt.find("settings-version-pill").is_none());
    assert!(rt.find("settings-brand-mark").is_some());
    assert_eq!(
        element(&rt, "settings-page-eyebrow").text.as_deref(),
        Some("SETTINGS")
    );
    assert!(has_text(&rt, "Search settings") || rt.find("settings-search").is_some());
}

#[test]
fn nav_mounts_the_thirteen_shipped_pages_in_order() {
    let rt = render(SettingsWindowState::default());
    for (key, title) in [
        ("settings-nav-general", "General"),
        ("settings-nav-appearance", "Appearance"),
        ("settings-nav-motion", "Motion"),
        ("settings-nav-media", "Media"),
        ("settings-nav-panels", "Panels"),
        ("settings-nav-taskbar", "Taskbar"),
        ("settings-nav-search", "Search"),
        ("settings-nav-search-index", "Search index"),
        ("settings-nav-clipboard", "Clipboard"),
        ("settings-nav-extras", "Extras"),
        ("settings-nav-accessibility", "Accessibility"),
        ("settings-nav-advanced", "Advanced"),
        ("settings-nav-about", "About"),
    ] {
        let item = element(&rt, key);
        assert_eq!(item.role, "tab", "{key}");
        assert_eq!(item.label.as_deref(), Some(title));
        assert!((item.rect[3] - st::NAV_ROW_HEIGHT).abs() < 0.5);
    }
    let general = element(&rt, "settings-nav-general");
    assert_eq!(
        general.fill,
        st::NAV_SELECTED_FILL,
        "the selected nav row uses the raised pill fill"
    );
    assert_eq!(
        element(&rt, "settings-nav-marker-general").fill,
        st::NAV_ACCENT,
        "the selected nav row carries the accent dot"
    );
    assert_eq!(
        element(&rt, "settings-nav-icon-general").text_color,
        Some(st::NAV_ACCENT),
        "the selected nav icon uses the accent"
    );
    assert_eq!(
        element(&rt, "settings-nav-appearance").fill,
        tokens::TRANSPARENT,
        "an unselected nav row stays flat"
    );
    assert!(
        rt.elements()
            .iter()
            .any(|element| element.text.as_deref() == Some("General")),
        "the selected nav label is visible"
    );

    let nav = element(&rt, "settings-nav");
    let taskbar = element(&rt, "settings-nav-taskbar");
    assert!(
        taskbar.rect[1] + taskbar.rect[3] <= nav.rect[1] + nav.rect[3] + 0.5,
        "the new Taskbar row is visible without scrolling"
    );
    let search = element(&rt, "settings-nav-search");
    assert!(
        search.rect[1] + search.rect[3] <= nav.rect[1] + nav.rect[3] + 0.5,
        "the Search row is visible without scrolling"
    );
    let search_index = element(&rt, "settings-nav-search-index");
    assert!(
        search_index.rect[1] + search_index.rect[3] <= nav.rect[1] + nav.rect[3] + 0.5,
        "the Search index row is visible without scrolling"
    );
    assert!(
        rt.find("settings-nav-shortcuts").is_none(),
        "the static Shortcuts page is removed"
    );
    assert!(
        nav.scroll_axes[1],
        "the nav remains a vertical scroll viewport for short windows"
    );
}

#[test]
fn general_page_keeps_the_real_controls() {
    let rt = render(SettingsWindowState::default());
    assert!(has_text(&rt, "General"));
    for key in [
        "monitor-primary",
        "monitor-secondary",
        "monitor-cursor",
        "startup-toggle",
        "reserve-toggle",
        "capture-toggle",
    ] {
        assert!(rt.find(key).is_some(), "General has {key}");
    }
    assert_eq!(
        element(&rt, "startup-toggle").label.as_deref(),
        Some("Run at login")
    );
    assert_eq!(
        element(&rt, "reserve-toggle").label.as_deref(),
        Some("Reserve top space")
    );
    assert!(has_text(&rt, "Maximized windows start below the notch"));
}

#[test]
fn appearance_page_has_four_themes_and_the_accent_source() {
    let rt = render(SettingsWindowState {
        page: Page::Appearance,
        ..SettingsWindowState::default()
    });
    assert!(has_text(&rt, "Appearance"));
    for key in [
        "settings-shape-notch",
        "settings-shape-island",
        "theme-ios",
        "theme-material",
        "theme-haze",
        "theme-nothing",
        "settings-collapsed-bar",
        "settings-collapsed-minimal",
        "secondary-0",
        "accent-windows",
        "accent-custom",
        "accent-swatch",
        "accent-hex-input",
        "accent-hex-preview",
        "accent-hex-apply",
        "material-dynamic-toggle",
    ] {
        assert!(rt.find(key).is_some(), "Appearance has {key}");
    }
    for key in ["surface-black", "surface-graphite", "surface-glass"] {
        assert!(
            rt.find(key).is_none(),
            "iOS removes the surface picker: {key} must be gone"
        );
    }
    assert!(has_text(
        &rt,
        "The full bar, or a thin line that opens on hover"
    ));
    assert!(has_text(
        &rt,
        "The shell drawn by the open panel and collapsed bar"
    ));
    assert!(has_text(&rt, "Pick a custom accent from a #RRGGBB colour"));
    assert!(has_text(&rt, "Accent colour"));
    assert!(has_text(&rt, "Custom accent hex"));
    assert_eq!(
        element(&rt, "settings-shape-notch").fill,
        st::SEGMENTED_SELECTED_FILL,
        "the selected segment uses the raised fill"
    );
}

#[test]
fn accent_controls_are_enabled_for_every_shell() {
    for theme in [Theme::Ios, Theme::Material, Theme::Haze, Theme::Nthing] {
        let rt = render(SettingsWindowState {
            page: Page::Appearance,
            theme,
            ..SettingsWindowState::default()
        });
        for key in [
            "secondary-0",
            "accent-windows",
            "accent-custom",
            "accent-hex-input",
            "accent-hex-apply",
        ] {
            assert!(
                element(&rt, key).focusable,
                "{theme:?}: {key} is focusable for every shell"
            );
        }
        assert_eq!(
            element(&rt, "material-dynamic-toggle").focusable,
            theme.uses_dynamic_color(),
            "{theme:?}: dynamic colour focusable state"
        );
    }
}

#[test]
fn accent_source_press_persists_and_follows_the_shell() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut rt = render(SettingsWindowState {
        page: Page::Appearance,
        theme: Theme::Material,
        settings_tx: Some(tx),
        ..SettingsWindowState::default()
    });

    rt.update(|_state, tx| {
        tx.scroll_into_view("accent-custom");
    });
    rt.frame(1.0);
    let (x, y) = rt.find("accent-custom").expect("custom accent choice");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(rt.state.accent_source, AccentSource::Custom);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            theme: Theme::Material,
            accent_source: AccentSource::Custom,
            ..Settings::default()
        })
    );
    assert!(rx.try_recv().is_err(), "one press sends one Settings");

    rt.update(|_state, tx| {
        tx.scroll_into_view("material-dynamic-toggle");
    });
    rt.frame(0.5);
    let (x, y) = rt
        .find("material-dynamic-toggle")
        .expect("dynamic colour switch");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(rt.state.material_dynamic);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            theme: Theme::Material,
            accent_source: AccentSource::Custom,
            material_dynamic: true,
            ..Settings::default()
        })
    );
    assert!(rx.try_recv().is_err(), "one press sends one Settings");

    rt.state.theme = Theme::Ios;
    assert!(
        rt.state.set_accent_source(AccentSource::Windows),
        "iOS accepts an accent source change"
    );
    assert_eq!(rt.state.accent_source, AccentSource::Windows);
    assert!(
        !rt.state.set_material_dynamic(false),
        "iOS does not accept a dynamic tint"
    );
}

#[test]
fn secondary_swatch_pick_persists_the_colour_and_selects_custom() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut rt = render(SettingsWindowState {
        page: Page::Appearance,
        theme: Theme::Material,
        settings_tx: Some(tx),
        ..SettingsWindowState::default()
    });

    rt.update(|_state, tx| {
        tx.scroll_into_view("secondary-3");
    });
    rt.frame(1.0);
    let content = element(&rt, "settings-content");
    let swatch = element(&rt, "secondary-3");
    assert!(
        swatch.rect[1] >= content.rect[1]
            && swatch.rect[1] + swatch.rect[3] <= content.rect[1] + content.rect[3],
        "the accent presets are reachable by scrolling: {:?} in {:?}",
        swatch.rect,
        content.rect
    );
    let (x, y) = rt.find("secondary-3").expect("the blue secondary swatch");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(rt.state.material_secondary, tokens::SECONDARY_PRESETS[3]);
    assert_eq!(rt.state.accent_source, AccentSource::Custom);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            theme: Theme::Material,
            accent_source: AccentSource::Custom,
            material_secondary: tokens::SECONDARY_PRESETS[3],
            ..Settings::default()
        })
    );
    assert!(rx.try_recv().is_err(), "one press sends one Settings");

    rt.state.theme = Theme::Ios;
    assert!(
        rt.state
            .set_material_secondary(tokens::SECONDARY_PRESETS[0]),
        "iOS accepts a custom accent"
    );
    assert_eq!(rt.state.accent_source, AccentSource::Custom);
}

#[test]
fn appearance_preview_exists_for_every_shape_and_style() {
    for (shape, style, caption) in PREVIEW_COMBOS {
        let rt = render(SettingsWindowState {
            page: Page::Appearance,
            shape,
            collapsed_style: style,
            ..SettingsWindowState::default()
        });
        let preview = element(&rt, "settings-preview");
        assert_eq!(
            preview.fill,
            tokens::SURFACE_HOVER,
            "{caption}: the stage uses a neutral token fill"
        );
        assert_eq!(
            element(&rt, "preview-caption").text.as_deref(),
            Some(caption),
            "{caption}: the caption names the combination"
        );
        assert!(
            !element(&rt, "preview-caption").text_cut,
            "{caption}: caption is cut"
        );
        match style {
            CollapsedStyle::Bar => {
                let silhouette = element(&rt, "preview-notch");
                let metrics = crate::notch::metrics(shape, Visibility::Collapsed);
                assert!(
                    (silhouette.rect[2] - metrics.width).abs() < 0.5,
                    "{caption}: preview width {} vs {}",
                    silhouette.rect[2],
                    metrics.width
                );
                assert!(
                    (silhouette.rect[3] - metrics.height).abs() < 0.5,
                    "{caption}: preview height {} vs {}",
                    silhouette.rect[3],
                    metrics.height
                );
                assert!(
                    !element(&rt, "preview-clock").text_cut,
                    "{caption}: clock is cut"
                );
                assert!(
                    silhouette.rect[0] >= preview.rect[0] - 0.5
                        && silhouette.rect[1] >= preview.rect[1] - 0.5
                        && silhouette.rect[0] + silhouette.rect[2]
                            <= preview.rect[0] + preview.rect[2] + 0.5
                        && silhouette.rect[1] + silhouette.rect[3]
                            <= preview.rect[1] + preview.rect[3] + 0.5,
                    "{caption}: the silhouette sits inside the stage: {silhouette:?} vs {preview:?}"
                );
                assert!(
                    rt.find("preview-minimal-line").is_none(),
                    "{caption}: the bar never draws the minimal line"
                );
            }
            CollapsedStyle::MinimalLine => {
                assert!(
                    rt.find("preview-notch").is_none(),
                    "{caption}: no rounded silhouette in minimal-line mode"
                );
                assert!(
                    rt.find("preview-clock").is_none(),
                    "{caption}: no clock in minimal-line mode"
                );
                assert!(
                    rt.find("settings-preview-screen").is_none(),
                    "{caption}: no screen background behind the minimal line"
                );
                let line = element(&rt, "preview-minimal-line");
                let edge = element(&rt, "settings-preview-top-edge");
                let metrics = crate::notch::metrics_for_style(
                    CollapsedStyle::MinimalLine,
                    shape,
                    Visibility::Collapsed,
                );
                assert_eq!(
                    line.rect[2],
                    tokens::HAZE_ISLAND_INDICATOR_WIDTH,
                    "{caption}: minimal line width"
                );
                assert_eq!(
                    line.rect[3],
                    tokens::HAZE_ISLAND_INDICATOR_HEIGHT,
                    "{caption}: minimal line height"
                );
                assert!(
                    (line.radius - tokens::HAZE_ISLAND_INDICATOR_HEIGHT / 2.0).abs() < 0.01,
                    "{caption}: minimal line radius {}",
                    line.radius
                );
                assert_eq!(
                    line.fill,
                    tokens::TEXT_SECONDARY,
                    "{caption}: minimal line colour"
                );
                assert_eq!(
                    line.border_color, None,
                    "{caption}: the minimal line has no rim"
                );
                let line_cx = line.rect[0] + line.rect[2] * 0.5;
                let preview_cx = preview.rect[0] + preview.rect[2] * 0.5;
                assert!(
                    (line_cx - preview_cx).abs() <= 0.75,
                    "{caption}: the minimal line is centred: {line_cx} vs {preview_cx}"
                );
                assert!(
                    (line.rect[1] - (edge.rect[1] + metrics.top_gap)).abs() < 0.5,
                    "{caption}: minimal line top gap {} vs {}",
                    line.rect[1] - edge.rect[1],
                    metrics.top_gap
                );
                assert!(
                    line.rect[0] >= preview.rect[0] - 0.5
                        && line.rect[1] >= preview.rect[1] - 0.5
                        && line.rect[0] + line.rect[2] <= preview.rect[0] + preview.rect[2] + 0.5
                        && line.rect[1] + line.rect[3] <= preview.rect[1] + preview.rect[3] + 0.5,
                    "{caption}: the minimal line sits inside the stage: {line:?} vs {preview:?}"
                );
            }
        }
    }
}

#[test]
fn appearance_preview_follows_shape_and_style_presses_and_stays_glass() {
    let mut rt = render(SettingsWindowState {
        page: Page::Appearance,
        ..SettingsWindowState::default()
    });
    assert!(
        (element(&rt, "preview-notch").rect[2] - tokens::NOTCH_COLLAPSED_WIDTH).abs() < 0.5,
        "the preview starts on the Notch metrics"
    );
    assert_eq!(
        element(&rt, "preview-caption").text.as_deref(),
        Some("Notch · Glass")
    );

    let (x, y) = rt.find("settings-shape-island").expect("island choice");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(
        (element(&rt, "preview-notch").rect[2] - tokens::PILL_WIDTH).abs() < 0.5,
        "the preview follows the Island choice without a second state"
    );
    assert_eq!(
        element(&rt, "preview-caption").text.as_deref(),
        Some("Island · Glass"),
        "the iOS preview stays glass"
    );

    rt.update(|_state, tx| {
        tx.scroll_into_view("settings-collapsed-minimal");
    });
    rt.frame(1.0);
    let (x, y) = rt
        .find("settings-collapsed-minimal")
        .expect("minimal line choice");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(rt.state.collapsed_style, CollapsedStyle::MinimalLine);
    assert!(
        rt.find("preview-notch").is_none(),
        "choosing Minimal line replaces the rounded silhouette"
    );
    assert!(
        rt.find("preview-clock").is_none(),
        "the minimal-line preview has no clock"
    );
    let line = element(&rt, "preview-minimal-line");
    assert_eq!(line.rect[2], tokens::HAZE_ISLAND_INDICATOR_WIDTH);
    assert_eq!(line.rect[3], tokens::HAZE_ISLAND_INDICATOR_HEIGHT);
    assert_eq!(line.radius, tokens::HAZE_ISLAND_INDICATOR_HEIGHT / 2.0);
    assert_eq!(line.fill, tokens::TEXT_SECONDARY);
    assert_eq!(
        element(&rt, "preview-caption").text.as_deref(),
        Some("Minimal line · Island · Glass")
    );

    rt.update(|_state, tx| {
        tx.scroll_into_view("settings-collapsed-bar");
    });
    rt.frame(1.0);
    let (x, y) = rt.find("settings-collapsed-bar").expect("bar choice");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(rt.state.collapsed_style, CollapsedStyle::Bar);
    assert!(
        (element(&rt, "preview-notch").rect[2] - tokens::PILL_WIDTH).abs() < 0.5,
        "the bar preview returns after choosing Bar"
    );
    assert!(rt.find("preview-minimal-line").is_none());
    assert_eq!(
        element(&rt, "preview-caption").text.as_deref(),
        Some("Island · Glass")
    );
}

#[test]
fn appearance_minimal_scene_selects_the_minimal_line_preview() {
    let names: Vec<&str> = SCENES.iter().map(|(name, _)| *name).collect();
    assert!(
        names.contains(&"settings-appearance-minimal"),
        "the minimal-line appearance scene is registered"
    );
    let scene = SCENES
        .iter()
        .find(|(name, _)| *name == "settings-appearance-minimal")
        .map(|(_, scene)| *scene)
        .expect("minimal appearance scene");
    let mut state = SettingsWindowState::default();
    scene(&mut state);
    assert_eq!(state.page, Page::Appearance);
    assert_eq!(state.collapsed_style, CollapsedStyle::MinimalLine);
    let rt = render(state);
    assert!(
        rt.find("preview-notch").is_none(),
        "the scene shows the minimal line, not the rounded silhouette"
    );
    assert!(
        rt.find("preview-clock").is_none(),
        "the minimal-line scene has no clock"
    );
    let line = element(&rt, "preview-minimal-line");
    assert_eq!(line.rect[2], tokens::HAZE_ISLAND_INDICATOR_WIDTH);
    assert_eq!(line.rect[3], tokens::HAZE_ISLAND_INDICATOR_HEIGHT);
    assert_eq!(line.fill, tokens::TEXT_SECONDARY);
}

#[test]
fn appearance_preview_is_visible_without_scrolling_and_controls_stay_reachable_at_100_and_150() {
    for scale in [1.0, 1.5] {
        for (shape, style, caption) in PREVIEW_COMBOS {
            let mut rt = render_scaled(
                SettingsWindowState {
                    page: Page::Appearance,
                    shape,
                    collapsed_style: style,
                    ..SettingsWindowState::default()
                },
                scale,
            );
            let content = element(&rt, "settings-content");
            let viewport_bottom = content.rect[1] + content.rect[3];
            let section = element(&rt, "settings-preview-section");
            let preview = element(&rt, "settings-preview");
            let preview_caption = element(&rt, "preview-caption");
            assert!(
                section.rect[1] >= content.rect[1] - 0.5,
                "{caption} at {scale}x: the preview section starts above the viewport"
            );
            assert!(
                preview.rect[0] >= content.rect[0] - 0.5
                    && preview.rect[0] + preview.rect[2] <= content.rect[0] + content.rect[2] + 0.5,
                "{caption} at {scale}x overflows the content: {:?} vs {:?}",
                preview.rect,
                content.rect
            );
            assert!(
                preview.rect[1] >= content.rect[1] - 0.5
                    && preview.rect[1] + preview.rect[3] <= viewport_bottom + 0.5,
                "{caption} at {scale}x: the live preview needs scrolling: {:?} vs {viewport_bottom}",
                preview.rect
            );
            assert!(
                preview_caption.rect[1] + preview_caption.rect[3] <= viewport_bottom + 0.5,
                "{caption} at {scale}x: the preview caption needs scrolling: {:?} vs {viewport_bottom}",
                preview_caption.rect
            );
            let expected_height =
                tokens::SETTINGS_PREVIEW_SCREEN_HEIGHT + 2.0 * tokens::SETTINGS_LABEL_GAP;
            assert!(
                (preview.rect[3] - expected_height).abs() <= 1.0,
                "{caption} at {scale}x: the compact stage is {} high, expected {expected_height}",
                preview.rect[3]
            );
            assert!(
                !preview_caption.text_cut,
                "{caption} at {scale}x: the caption is cut"
            );
            if style == CollapsedStyle::Bar {
                assert!(
                    !element(&rt, "preview-clock").text_cut,
                    "{caption} at {scale}x: the clock is cut"
                );
            }

            for key in [
                "settings-row-shape",
                "settings-row-theme",
                "settings-row-collapsed-style",
                "settings-row-accent",
                "secondary-0",
                "secondary-5",
                "settings-row-secondary",
                "accent-hex-input",
                "accent-hex-preview",
                "accent-hex-apply",
                "settings-row-accent-hex",
                "material-dynamic-toggle",
                "settings-row-dynamic",
            ] {
                rt.update(|_state, tx| {
                    tx.scroll_into_view(key);
                });
                rt.frame(1.0);
                let item = element(&rt, key);
                assert!(
                    item.rect[0] >= content.rect[0] - 0.5
                        && item.rect[0] + item.rect[2] <= content.rect[0] + content.rect[2] + 0.5,
                    "{caption} at {scale}x: {key} overflows horizontally after scrolling: {:?}",
                    item.rect
                );
                assert!(
                    item.rect[1] >= content.rect[1] - 0.5
                        && item.rect[1] + item.rect[3] <= viewport_bottom + 0.5,
                    "{caption} at {scale}x: {key} is unreachable after scrolling: {:?} vs {:?}",
                    item.rect,
                    content.rect
                );
            }
        }
    }
}

#[test]
fn motion_page_has_open_trigger_and_delays() {
    let rt = render(SettingsWindowState {
        page: Page::Motion,
        ..SettingsWindowState::default()
    });
    for key in [
        "settings-open-hover",
        "settings-open-click",
        "settings-open-delay-decrease",
        "settings-open-delay-increase",
        "settings-close-delay-decrease",
        "settings-close-delay-increase",
    ] {
        assert!(rt.find(key).is_some(), "Motion has {key}");
    }
    assert!(has_text(&rt, "120 ms"));
    assert!(has_text(&rt, "250 ms"));
    assert!(
        rt.find("reduce-motion-toggle").is_none(),
        "Reduce motion moved to Accessibility"
    );
}

#[test]
fn open_on_copy_says_click_opens_without_pinning() {
    let rt = render(SettingsWindowState {
        page: Page::Motion,
        ..SettingsWindowState::default()
    });
    assert!(has_text(&rt, "Hover opens the notch; click opens it"));
    assert!(!has_text(&rt, "Hover opens the notch; click pins it"));

    let motion = super::pages::PAGE_SPECS
        .iter()
        .find(|spec| spec.page == Page::Motion)
        .expect("the Motion page is registered");
    let row = motion
        .rows
        .iter()
        .find(|row| row.key == "open-on")
        .expect("the Motion page indexes Open on");
    assert_eq!(row.description, "Hover opens the notch; click opens it");

    let index = SearchIndex::default();
    let opens = search("click opens", &index);
    assert!(
        opens
            .iter()
            .any(|hit| hit.page == Page::Motion && hit.row == "open-on"),
        "the Motion Open on row stays searchable: {opens:?}"
    );
    assert!(
        !search("pins", &index)
            .iter()
            .any(|hit| hit.page == Page::Motion && hit.row == "open-on"),
        "the old click-pins copy is no longer indexed"
    );
    let rt = render(SettingsWindowState {
        search: TextEdit::new("click opens"),
        ..SettingsWindowState::default()
    });
    assert!(
        rt.find("settings-result-open-on").is_some(),
        "the search UI shows the Open on row for click opens"
    );
}

#[test]
fn media_page_has_the_progress_style_without_dead_rows() {
    let rt = render(SettingsWindowState {
        page: Page::Media,
        ..SettingsWindowState::default()
    });
    for key in [
        "media-progress-line",
        "media-progress-segments",
        "media-progress-slim",
    ] {
        assert!(rt.find(key).is_some(), "Media has {key}");
    }
    assert_eq!(
        element(&rt, "media-progress-line").fill,
        st::SEGMENTED_SELECTED_FILL,
        "Line is selected by default"
    );
    assert_eq!(
        element(&rt, "media-progress-segments").label.as_deref(),
        Some("Segments")
    );
    assert!(has_text(&rt, "Progress style"));
    for removed in ["settings-row-media-source", "settings-row-media-volume"] {
        assert!(rt.find(removed).is_none(), "Media no longer has {removed}");
    }
    assert!(!has_text(&rt, "Source allow list"));
    assert!(!has_text(&rt, "Volume in the media card"));
    assert!(!has_text(&rt, "Per-app media filter not built"));
    assert!(!has_text(&rt, "Lives in Controls"));
    assert!(!has_text(&rt, "Unavailable"));
}

#[test]
fn media_progress_segment_press_persists_one_settings() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut rt = render(SettingsWindowState {
        page: Page::Media,
        settings_tx: Some(tx),
        ..SettingsWindowState::default()
    });
    let (x, y) = rt
        .find("media-progress-segments")
        .expect("the Segments segment");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(rt.state.media_progress, ProgressStyle::Segments);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            media_progress: ProgressStyle::Segments,
            ..Settings::default()
        })
    );
    assert!(rx.try_recv().is_err(), "one press sends one Settings");

    let mut state = SettingsWindowState {
        media_progress: ProgressStyle::Segments,
        ..SettingsWindowState::default()
    };
    assert!(!state.set_media_progress(ProgressStyle::Segments));
}

#[test]
fn search_finds_the_media_progress_rows_only() {
    let index = SearchIndex::default();
    for query in ["progress", "style", "line", "segments", "slim", "media"] {
        let hits = search(query, &index);
        assert!(
            hits.iter()
                .any(|hit| hit.page == Page::Media && hit.row == "media-progress"),
            "{query} ranked {hits:?}, expected the Media progress row"
        );
    }
    for removed in ["media-source", "media-volume"] {
        assert!(
            !search_entry_exists("media", removed),
            "removed Media row {removed} is not indexed"
        );
    }
}

#[test]
fn search_finds_the_taskbar_rows_and_their_theme_words() {
    let index = SearchIndex::default();
    for (query, title) in [
        ("taskbar", "Replace Windows taskbar"),
        ("acrylic", "Beta acrylic"),
        ("hide", "Auto-hide dock"),
        ("nthing", "Theme"),
        ("nothing", "Theme"),
        ("dock", "Dock size"),
        ("tray", "Windows tray"),
    ] {
        let hits = search(query, &index);
        assert!(!hits.is_empty(), "{query} must return a hit");
        assert!(
            hits.iter()
                .any(|hit| hit.page == Page::Taskbar && hit.title == title),
            "{query} ranked {hits:?}, expected the Taskbar {title} row"
        );
    }
}

#[test]
fn panels_page_has_remember_clock_and_preview_rows_without_the_files_row() {
    let rt = render(SettingsWindowState {
        page: Page::Panels,
        ..SettingsWindowState::default()
    });
    for key in ["remember-tool-toggle", "clock-seconds-toggle"] {
        let control = element(&rt, key);
        assert_eq!(control.role, "switch", "{key} is a switch");
        assert!(control.focusable, "{key} is focusable");
    }
    assert_eq!(
        element(&rt, "remember-tool-toggle").label.as_deref(),
        Some("Remember last tool")
    );
    assert_eq!(
        element(&rt, "clock-seconds-toggle").label.as_deref(),
        Some("Clock seconds")
    );
    assert!(
        rt.find("settings-row-files").is_none(),
        "the static Files tab row is removed"
    );
    assert!(!has_text(&rt, "Files tab"));
    assert!(!has_text(&rt, "File shelf port not built"));
    assert!(!has_text(&rt, "Unavailable"));
}

#[test]
fn taskbar_page_has_the_replace_rows() {
    let rt = render(SettingsWindowState {
        page: Page::Taskbar,
        ..SettingsWindowState::default()
    });
    for key in [
        "taskbar-mode-toggle",
        "taskbar-all-displays-toggle",
        "taskbar-layout-centered",
        "taskbar-layout-split",
        "taskbar-theme-follow",
        "taskbar-theme-ios",
        "taskbar-theme-material",
        "taskbar-theme-haze",
        "taskbar-theme-nothing",
        "taskbar-dock-small",
        "taskbar-dock-medium",
        "taskbar-dock-large",
        "taskbar-tray-toggle",
        "taskbar-autohide-toggle",
        "settings-search-field",
        "settings-search-icon",
        "settings-search-hide",
        "taskbar-acrylic-toggle",
    ] {
        assert!(rt.find(key).is_some(), "Taskbar has {key}");
    }
    assert!(
        rt.find("settings-row-taskbar-search").is_some(),
        "the hidden search control row uses the stable taskbar-search key"
    );
    assert_eq!(
        element(&rt, "settings-search-field").label.as_deref(),
        Some("Field")
    );
    assert_eq!(
        element(&rt, "settings-search-icon").label.as_deref(),
        Some("Icon")
    );
    assert_eq!(
        element(&rt, "settings-search-hide").label.as_deref(),
        Some("Hide")
    );
    assert_eq!(
        element(&rt, "settings-search-field").fill,
        st::SEGMENTED_SELECTED_FILL,
        "Field is the fresh default"
    );
    assert!(
        rt.find("taskbar-reserve-toggle").is_none(),
        "reservation is automatic from auto-hide, not a second switch"
    );
    assert!(
        rt.find("taskbar-mode-augment").is_none(),
        "the second-bar mode is removed from the normal UI"
    );
    assert!(
        rt.find("taskbar-mode-off").is_none() && rt.find("taskbar-mode-takeover").is_none(),
        "the replacement is one switch, not a segmented control"
    );
    assert!(
        rt.find("takeover-ack-toggle").is_none(),
        "turning the switch on is the acknowledgement; no separate row"
    );
    let mode = element(&rt, "taskbar-mode-toggle");
    assert_eq!(mode.role, "switch");
    assert_eq!(mode.label.as_deref(), Some("Replace Windows taskbar"));
    assert!(
        mode.focusable,
        "the replacement switch must never be greyed out"
    );
    assert_eq!(
        mode.fill,
        st::TOGGLE_OFF_FILL,
        "a default file has not acknowledged takeover, so the switch starts off"
    );
    assert_eq!(
        element(&rt, "taskbar-theme-follow").label.as_deref(),
        Some("Follow notch")
    );
    assert_eq!(
        element(&rt, "taskbar-theme-follow").fill,
        st::SEGMENTED_SELECTED_FILL,
        "Follow notch is selected by default"
    );
    assert_eq!(
        element(&rt, "taskbar-dock-medium").fill,
        st::SEGMENTED_SELECTED_FILL,
        "Medium is the default dock size"
    );
    assert_eq!(
        element(&rt, "taskbar-tray-toggle").role,
        "switch",
        "the Windows tray is a switch"
    );
    let auto_hide = element(&rt, "taskbar-autohide-toggle");
    assert_eq!(auto_hide.role, "switch");
    assert_eq!(auto_hide.label.as_deref(), Some("Auto-hide dock"));
    assert_eq!(
        element(&rt, "taskbar-autohide-toggle").fill,
        st::TOGGLE_ON_FILL,
        "the dock auto-hides on a default file"
    );
    assert_eq!(
        rt.state.taskbar_mode,
        crate::config::BarMode::Takeover,
        "the replacement is the default enabled mode"
    );
    assert!(
        !rt.state.taskbar_on(),
        "a default file has not activated the replacement"
    );
    assert_eq!(
        rt.state.takeover_block_reason(),
        None,
        "an inactive default is not a blocked takeover"
    );
    assert!(has_text(&rt, "Replace Windows taskbar"));
    assert!(has_text(
        &rt,
        "Off keeps the Windows taskbar; On replaces it with the Openotch bar"
    ));
    assert!(
        !has_text(&rt, "Confirm replacing the Windows taskbar first"),
        "the old confirmation reason is gone"
    );
    assert!(has_text(
        &rt,
        "Uses Windows acrylic when supported; otherwise the glass tint"
    ));
    assert!(has_text(&rt, "Beta acrylic"));
}

#[test]
fn clipboard_page_has_a_ten_to_two_hundred_stepper_and_disabled_clear() {
    let rt = render(SettingsWindowState {
        page: Page::Clipboard,
        ..SettingsWindowState::default()
    });
    for key in [
        "settings-clipboard-limit-decrease",
        "settings-clipboard-limit-increase",
        "settings-clear-history",
    ] {
        assert!(rt.find(key).is_some(), "Clipboard has {key}");
    }
    assert!(has_text(&rt, "50"), "the default limit is 50 entries");
    assert!(has_text(&rt, "Nothing copied yet"));
    let clear = element(&rt, "settings-clear-history");
    assert_eq!(clear.label.as_deref(), Some("Clear"));
    assert!(has_text(&rt, "Clear history"), "the row title stays");
    let decrease = element(&rt, "settings-clipboard-limit-decrease");
    let value = element(&rt, "settings-clipboard-limit-value");
    let value_pill = element(&rt, "settings-clipboard-limit-value-pill");
    let increase = element(&rt, "settings-clipboard-limit-increase");
    let gap = tokens::SETTINGS_STEPPER_GAP + 1.0;
    assert!(
        value_pill.rect[0] - (decrease.rect[0] + decrease.rect[2]) <= gap,
        "the count pill sits beside minus: {value_pill:?} vs {decrease:?}"
    );
    assert!(
        increase.rect[0] - (value_pill.rect[0] + value_pill.rect[2]) <= gap,
        "the count pill sits beside plus: {value_pill:?} vs {increase:?}"
    );
    assert_eq!(value.text.as_deref(), Some("50"), "the count readout stays");
    assert!(
        !element(&rt, "settings-clear-history").focusable,
        "Clear is disabled while the history is empty"
    );
    for removed in [
        "settings-row-clipboard-images",
        "settings-row-clipboard-pins",
    ] {
        assert!(
            rt.find(removed).is_none(),
            "Clipboard no longer has the static {removed} row"
        );
    }
    assert!(!has_text(&rt, "Images"));
    assert!(!has_text(&rt, "Pinned snippets"));
    assert!(!has_text(&rt, "Available"));
    assert!(!has_text(
        &rt,
        "Captured with bounded thumbnails; copy keeps the original pixels"
    ));
    assert!(!has_text(&rt, "Kept in memory until the app exits"));
}

#[test]
fn clipboard_clear_enables_with_entries_and_empties_them() {
    let count = ClipboardCount::new();
    count.set(2);
    let mut state = SettingsWindowState {
        page: Page::Clipboard,
        clipboard_count: Some(count.clone()),
        ..SettingsWindowState::default()
    };
    let rt = render(state);
    assert!(element(&rt, "settings-clear-history").focusable);
    assert!(has_text(&rt, "Empty the in-memory clipboard history"));

    state = SettingsWindowState {
        page: Page::Clipboard,
        clipboard_count: Some(count.clone()),
        ..SettingsWindowState::default()
    };
    assert!(state.clear_clipboard());
    assert_eq!(count.get(), 0);
    assert!(
        !state.clear_clipboard(),
        "clearing an empty history is a no-op"
    );
}

#[test]
fn accessibility_page_has_only_the_reduce_motion_switch() {
    let rt = render(SettingsWindowState {
        page: Page::Accessibility,
        ..SettingsWindowState::default()
    });
    let reduce = element(&rt, "reduce-motion-toggle");
    assert_eq!(reduce.role, "switch");
    assert_eq!(reduce.label.as_deref(), Some("Reduce motion"));
    for removed in ["settings-row-contrast", "settings-row-text-size"] {
        assert!(
            rt.find(removed).is_none(),
            "Accessibility no longer has the static {removed} row"
        );
    }
    assert!(!has_text(&rt, "Higher contrast"));
    assert!(!has_text(&rt, "Larger text"));
    assert!(!has_text(&rt, "High-contrast token set not built"));
    assert!(!has_text(&rt, "Density setting not built"));
    assert!(!has_text(&rt, "Unavailable"));
}

#[test]
fn search_indexes_the_panels_clipboard_and_motion_rows_without_removed_rows() {
    let index = SearchIndex::default();
    for (query, pages) in [
        ("tab", &[Page::Panels][..]),
        ("seconds", &[Page::Panels][..]),
        ("clipboard", &[Page::Clipboard, Page::Extras][..]),
        ("history", &[Page::Clipboard][..]),
        ("reduce", &[Page::Accessibility][..]),
        ("motion", &[Page::Motion, Page::Accessibility][..]),
    ] {
        let hits = search(query, &index);
        assert!(!hits.is_empty(), "{query} must return a hit");
        assert!(
            pages.contains(&hits[0].page),
            "{query} ranked {:?}, expected one of {pages:?}",
            hits[0].page
        );
    }
    for query in ["contrast", "text size", "larger text", "font scale"] {
        let hits = search(query, &index);
        assert!(
            hits.iter()
                .all(|hit| hit.row != "contrast" && hit.row != "text-size"),
            "{query} does not rank a removed Accessibility row: {hits:?}"
        );
    }
}

#[test]
fn removed_static_rows_and_the_shortcuts_page_stay_out_of_the_registry() {
    let entries = super::pages::search_entries();
    assert!(
        entries.iter().all(|entry| entry.page != "shortcuts"),
        "the removed Shortcuts page is not indexed"
    );
    for (page, row) in [
        ("shortcuts", "toggle-notch"),
        ("shortcuts", "change-shortcut"),
        ("media", "media-source"),
        ("media", "media-volume"),
        ("panels", "files"),
        ("clipboard", "clipboard-images"),
        ("clipboard", "clipboard-pins"),
        ("accessibility", "contrast"),
        ("accessibility", "text-size"),
    ] {
        assert!(
            !search_entry_exists(page, row),
            "removed row {page}/{row} is not indexed"
        );
    }
    let names: Vec<&str> = SCENES.iter().map(|(name, _)| *name).collect();
    assert!(
        !names.contains(&"settings-shortcuts"),
        "the removed Shortcuts scene is not registered"
    );
    let index = SearchIndex::default();
    for query in ["rebind", "allow list", "high-contrast", "density"] {
        let hits = search(query, &index);
        assert!(
            hits.iter().all(|hit| hit.row != "change-shortcut"
                && hit.row != "media-source"
                && hit.row != "contrast"
                && hit.row != "text-size"),
            "{query} does not rank a removed static row: {hits:?}"
        );
    }
}

#[test]
fn advanced_page_has_the_settings_file_copy_and_reset_rows() {
    let rt = render(SettingsWindowState {
        page: Page::Advanced,
        ..SettingsWindowState::default()
    });
    for key in [
        "settings-row-settings-file",
        "settings-row-copy-diagnostics",
        "settings-row-reset-settings",
    ] {
        assert!(rt.find(key).is_some(), "Advanced has {key}");
    }
    assert!(has_text(&rt, "Settings file"));
    let schema = format!("Schema {}", crate::config::CURRENT_SCHEMA);
    let schema_description = format!(
        "Schema {}, stored in the app data folder",
        crate::config::CURRENT_SCHEMA
    );
    assert!(
        has_text(&rt, &schema_description),
        "the settings file row names the live schema"
    );
    assert!(
        has_text(&rt, &schema),
        "the settings file value shows the live schema"
    );
    assert!(
        !has_text(&rt, "Schema 5") && !has_text(&rt, "Schema 5, stored in the app data folder"),
        "the stale hard-coded Schema 5 copy is gone"
    );
    assert!(has_text(&rt, "Reset settings"));
    assert!(has_text(&rt, "Restore every setting to its default"));
    let copy = element(&rt, "settings-copy-diagnostics");
    assert_eq!(copy.label.as_deref(), Some("Copy diagnostics"));
    assert!(!copy.focusable, "headless has no copy worker");
    assert!(has_text(&rt, "Not available in this build"));
    assert!(rt.find("settings-reset-settings").is_some());
}

#[test]
fn advanced_copy_sends_the_block_through_the_live_worker() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut rt = render(SettingsWindowState {
        page: Page::Advanced,
        copy_tx: Some(tx),
        ..SettingsWindowState::default()
    });
    assert!(element(&rt, "settings-copy-diagnostics").focusable);
    assert!(has_text(&rt, "Copy a short support block for bug reports"));

    let (x, y) = rt
        .find("settings-copy-diagnostics")
        .expect("the copy button");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    match rx.try_recv() {
        Ok(ClipboardWrite::Text(text)) => {
            assert_eq!(text, rt.state.diagnostics_text());
        }
        other => panic!("Copy diagnostics must send text, got {other:?}"),
    }
}

#[test]
fn diagnostics_text_is_a_short_plain_block_without_a_path() {
    let state = SettingsWindowState {
        shape: Shape::Island,
        surface: Surface::Glass,
        display: DisplayChoice::FollowCursor,
        media_progress: ProgressStyle::Slim,
        ..SettingsWindowState::default()
    };
    assert_eq!(
        state.diagnostics_text(),
        format!(
            "Openotch diagnostics\nVersion: {}\nSchema: {}\nShape: island\nSurface: glass\nDisplay: followcursor\nMedia progress: slim\nPlatform: windows",
            env!("CARGO_PKG_VERSION"),
            crate::config::CURRENT_SCHEMA,
        )
    );
    assert!(
        !state.diagnostics_text().contains("\\"),
        "no personal path is included"
    );
}

#[test]
fn reset_arms_cancels_and_confirms_with_one_settings_write() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut state = SettingsWindowState {
        page: Page::Advanced,
        shape: Shape::Island,
        surface: Surface::Glass,
        reduce_motion: true,
        settings_tx: Some(tx),
        ..SettingsWindowState::default()
    };

    assert_eq!(state.reset, ResetState::Idle);
    assert_eq!(
        state.press_reset_at(5.0),
        std::time::Duration::from_millis(super::state::RESET_CONFIRM_MS)
    );
    assert_eq!(
        state.reset,
        ResetState::Armed { deadline: 8.0 },
        "the first press only arms"
    );
    assert!(rx.try_recv().is_err(), "arming writes nothing");

    assert!(state.cancel_reset());
    assert_eq!(state.reset, ResetState::Idle);
    assert!(!state.cancel_reset(), "cancelling twice is a no-op");

    state.press_reset_at(9.0);
    state.select_page(Page::General);
    assert_eq!(state.reset, ResetState::Idle, "leaving Advanced cancels");

    state.page = Page::Advanced;
    state.press_reset_at(10.0);
    assert_eq!(
        state.press_reset_at(11.0),
        std::time::Duration::from_millis(super::state::RESET_NOTICE_MS)
    );
    assert_eq!(
        state.reset,
        ResetState::Confirmed { until: 13.0 },
        "a second press inside the deadline confirms"
    );
    assert_eq!(state.shape, Shape::Notch);
    assert_eq!(
        state.surface,
        Surface::Glass,
        "the iOS default reset renders glass"
    );
    assert!(!state.reduce_motion);
    assert_eq!(
        state.hover_open_delay_ms,
        crate::config::default_hover_open_delay_ms()
    );
    assert_eq!(
        rx.try_recv(),
        Ok(Settings::default().normalize()),
        "the reset persists the normalized default through the normal writer"
    );
    assert!(rx.try_recv().is_err(), "confirm writes exactly once");
}

#[test]
fn reset_deadline_and_notice_expire_at_their_clock() {
    let mut state = SettingsWindowState::default();
    state.press_reset_at(2.0);
    assert!(!state.poll_reset(4.999), "the arm is still live");
    assert_eq!(state.reset, ResetState::Armed { deadline: 5.0 });
    assert!(state.poll_reset(5.0), "the deadline cancels the arm");
    assert_eq!(state.reset, ResetState::Idle);

    state.press_reset_at(10.0);
    state.press_reset_at(11.0);
    assert!(matches!(state.reset, ResetState::Confirmed { .. }));
    assert!(!state.poll_reset(12.999));
    assert!(state.poll_reset(13.0), "the notice clears itself");
    assert_eq!(state.reset, ResetState::Idle);
}

#[test]
fn advanced_reset_button_needs_two_presses() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut rt = app_render(SettingsWindowState {
        page: Page::Advanced,
        settings_tx: Some(tx),
        ..SettingsWindowState::default()
    });

    let (x, y) = rt
        .find("settings-reset-settings")
        .expect("the reset button");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(matches!(rt.state.reset, ResetState::Armed { .. }));
    assert!(has_text(&rt, "Press again to confirm"));
    assert!(rx.try_recv().is_err(), "arming writes nothing");

    let (x, y) = rt
        .find("settings-reset-settings")
        .expect("the armed reset button");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(matches!(rt.state.reset, ResetState::Confirmed { .. }));
    assert!(has_text(&rt, "Settings reset"));
    assert_eq!(rx.try_recv(), Ok(Settings::default().normalize()));
}

#[test]
fn escape_cancels_an_armed_reset() {
    let mut rt = app_render(SettingsWindowState {
        page: Page::Advanced,
        ..SettingsWindowState::default()
    });
    let (x, y) = rt
        .find("settings-reset-settings")
        .expect("the reset button");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(matches!(rt.state.reset, ResetState::Armed { .. }));

    rt.key(KeyEvent {
        key: Key::Escape,
        mods: Mods::default(),
    });
    rt.frame(0.0);
    assert_eq!(rt.state.reset, ResetState::Idle);
}

#[test]
fn search_finds_the_live_shortcut_diagnostics_and_reset_keywords() {
    let index = SearchIndex::default();
    for (query, page) in [
        ("shortcut", Page::Search),
        ("hotkey", Page::Search),
        ("diagnostics", Page::Advanced),
        ("reset", Page::Advanced),
        ("schema", Page::Advanced),
    ] {
        let hits = search(query, &index);
        assert!(!hits.is_empty(), "{query} must return a hit");
        assert!(
            hits.iter().any(|hit| hit.page == page),
            "{query} ranked {hits:?}, expected {page:?}"
        );
    }
    assert!(
        search("rebind", &index).is_empty(),
        "the removed rebind row is not searchable"
    );
}

#[test]
fn persisted_settings_read_the_liveness_shared_last_tool() {
    let shared = LastTool::from_name("timer");
    let state = SettingsWindowState {
        last_tool: shared.clone(),
        ..SettingsWindowState::default()
    };
    assert_eq!(state.current_settings().last_tool, "timer");

    // The notch records a committed tab change after the window was built.
    shared.set(PanelTab::Media);
    assert_eq!(
        state.current_settings().last_tool,
        "media",
        "an unrelated settings write must not clobber a newer tab"
    );
}

#[test]
fn about_page_keeps_the_version_licence_and_local_only_copy() {
    let rt = render(SettingsWindowState {
        page: Page::About,
        ..SettingsWindowState::default()
    });
    assert!(has_text(&rt, "0.1.0"));
    assert!(has_text(&rt, "Installed app version"));
    assert!(
        !has_text(&rt, "Openotch 0.1.0"),
        "the About page never versions the app name"
    );
    assert!(has_text(&rt, "MIT"));
    assert!(has_text(&rt, "github.com/ItsAakif/openotch"));
    assert!(has_text(
        &rt,
        "No account. No telemetry. Settings stay on this PC."
    ));
}

#[test]
fn settings_column_fits_the_fixed_window() {
    let rt = render(SettingsWindowState::default());

    let content = element(&rt, "settings-content");
    assert!(
        content.rect[0] + content.rect[2] <= st::WINDOW_WIDTH + 0.5,
        "content overflows the window: {:?}",
        content.rect
    );

    let capture = element(&rt, "capture-toggle");
    assert!(capture.rect[0] > st::RAIL_WIDTH);
    assert!(capture.rect[1] < st::WINDOW_HEIGHT);
}

#[test]
fn startup_toggle_press_flips_state_and_sends_one_settings() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut rt = render(SettingsWindowState {
        settings_tx: Some(tx),
        ..SettingsWindowState::default()
    });

    let (x, y) = rt.find("startup-toggle").expect("startup toggle");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);

    assert!(rt.state.launch_at_startup);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            launch_at_startup: true,
            ..Settings::default()
        })
    );
    assert!(rx.try_recv().is_err(), "exactly one settings message");
}

#[test]
fn capture_toggle_flips_state_and_sends_one_settings() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut rt = render(SettingsWindowState {
        settings_tx: Some(tx),
        ..SettingsWindowState::default()
    });

    let (x, y) = rt.find("capture-toggle").expect("capture toggle");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);

    assert!(rt.state.exclude_from_capture);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            exclude_from_capture: true,
            ..Settings::default()
        })
    );
    assert!(rx.try_recv().is_err(), "exactly one settings message");
}

#[test]
fn theme_button_press_keeps_ios_on_glass() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut rt = render(SettingsWindowState {
        page: Page::Appearance,
        settings_tx: Some(tx),
        ..SettingsWindowState::default()
    });

    assert_eq!(rt.state.theme, Theme::Ios, "the theme starts on iOS");
    assert_eq!(
        rt.state.effective_surface(),
        Surface::Glass,
        "the iOS shell renders glass even though the legacy field defaults to black"
    );
    rt.update(|_state, tx| {
        tx.scroll_into_view("theme-material");
    });
    rt.frame(1.0);
    let (x, y) = rt.find("theme-material").expect("material choice");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(rt.state.theme, Theme::Material);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            theme: Theme::Material,
            ..Settings::default()
        })
    );
    assert!(rx.try_recv().is_err(), "one press sends one Settings");

    let (x, y) = rt.find("theme-ios").expect("ios choice");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(rt.state.theme, Theme::Ios);
    assert_eq!(rt.state.surface, Surface::Glass);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            surface: Surface::Glass,
            ..Settings::default()
        }),
        "choosing iOS persists glass"
    );
    assert!(rx.try_recv().is_err(), "one press sends one Settings");

    let (x, y) = rt.find("theme-ios").expect("ios choice");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(rx.try_recv().is_err(), "no message for a no-op");
}

/// Fake taskbar writer that records every live request without a GPU or OS.
struct FakeTaskbar {
    modes: std::sync::Mutex<Vec<crate::config::BarMode>>,
    themes: std::sync::Mutex<Vec<(BarTheme, Theme)>>,
    auto_hide: std::sync::Mutex<Vec<bool>>,
    search_affordances: std::sync::Mutex<Vec<SearchAffordance>>,
    acrylic: std::sync::Mutex<Vec<bool>>,
    dock_sizes: std::sync::Mutex<Vec<DockSize>>,
    trays: std::sync::Mutex<Vec<bool>>,
    accents: std::sync::Mutex<Vec<AccentCall>>,
    captures: std::sync::Mutex<Vec<bool>>,
    pins: std::sync::Mutex<Vec<Vec<String>>>,
    preview_enabled: std::sync::Mutex<Vec<bool>>,
    preview_sizes: std::sync::Mutex<Vec<u8>>,
    preview_middle: std::sync::Mutex<Vec<bool>>,
    mode_error: Option<String>,
}

impl FakeTaskbar {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            modes: std::sync::Mutex::new(Vec::new()),
            themes: std::sync::Mutex::new(Vec::new()),
            auto_hide: std::sync::Mutex::new(Vec::new()),
            search_affordances: std::sync::Mutex::new(Vec::new()),
            acrylic: std::sync::Mutex::new(Vec::new()),
            dock_sizes: std::sync::Mutex::new(Vec::new()),
            trays: std::sync::Mutex::new(Vec::new()),
            accents: std::sync::Mutex::new(Vec::new()),
            captures: std::sync::Mutex::new(Vec::new()),
            pins: std::sync::Mutex::new(Vec::new()),
            preview_enabled: std::sync::Mutex::new(Vec::new()),
            preview_sizes: std::sync::Mutex::new(Vec::new()),
            preview_middle: std::sync::Mutex::new(Vec::new()),
            mode_error: None,
        })
    }

    fn with_mode_error(reason: &str) -> Arc<Self> {
        Arc::new(Self {
            modes: std::sync::Mutex::new(Vec::new()),
            themes: std::sync::Mutex::new(Vec::new()),
            auto_hide: std::sync::Mutex::new(Vec::new()),
            search_affordances: std::sync::Mutex::new(Vec::new()),
            acrylic: std::sync::Mutex::new(Vec::new()),
            dock_sizes: std::sync::Mutex::new(Vec::new()),
            trays: std::sync::Mutex::new(Vec::new()),
            accents: std::sync::Mutex::new(Vec::new()),
            captures: std::sync::Mutex::new(Vec::new()),
            pins: std::sync::Mutex::new(Vec::new()),
            preview_enabled: std::sync::Mutex::new(Vec::new()),
            preview_sizes: std::sync::Mutex::new(Vec::new()),
            preview_middle: std::sync::Mutex::new(Vec::new()),
            mode_error: Some(String::from(reason)),
        })
    }

    fn mode_calls(&self) -> Vec<crate::config::BarMode> {
        self.modes
            .lock()
            .map(|calls| calls.clone())
            .unwrap_or_default()
    }

    fn theme_calls(&self) -> Vec<(BarTheme, Theme)> {
        self.themes
            .lock()
            .map(|calls| calls.clone())
            .unwrap_or_default()
    }

    fn auto_hide_calls(&self) -> Vec<bool> {
        self.auto_hide
            .lock()
            .map(|calls| calls.clone())
            .unwrap_or_default()
    }

    fn search_affordance_calls(&self) -> Vec<SearchAffordance> {
        self.search_affordances
            .lock()
            .map(|calls| calls.clone())
            .unwrap_or_default()
    }

    fn dock_size_calls(&self) -> Vec<DockSize> {
        self.dock_sizes
            .lock()
            .map(|calls| calls.clone())
            .unwrap_or_default()
    }

    fn tray_calls(&self) -> Vec<bool> {
        self.trays
            .lock()
            .map(|calls| calls.clone())
            .unwrap_or_default()
    }

    fn accent_calls(&self) -> Vec<AccentCall> {
        self.accents
            .lock()
            .map(|calls| calls.clone())
            .unwrap_or_default()
    }

    fn capture_calls(&self) -> Vec<bool> {
        self.captures
            .lock()
            .map(|calls| calls.clone())
            .unwrap_or_default()
    }

    fn pins_calls(&self) -> Vec<Vec<String>> {
        self.pins
            .lock()
            .map(|calls| calls.clone())
            .unwrap_or_default()
    }

    fn preview_enabled_calls(&self) -> Vec<bool> {
        self.preview_enabled
            .lock()
            .map(|calls| calls.clone())
            .unwrap_or_default()
    }

    fn preview_size_calls(&self) -> Vec<u8> {
        self.preview_sizes
            .lock()
            .map(|calls| calls.clone())
            .unwrap_or_default()
    }

    fn preview_middle_calls(&self) -> Vec<bool> {
        self.preview_middle
            .lock()
            .map(|calls| calls.clone())
            .unwrap_or_default()
    }
}

impl TaskbarWriter for FakeTaskbar {
    fn set_mode(&self, mode: crate::config::BarMode) -> Result<(), String> {
        if let Ok(mut calls) = self.modes.lock() {
            calls.push(mode);
        }
        match &self.mode_error {
            Some(reason) => Err(reason.clone()),
            None => Ok(()),
        }
    }

    fn set_theme(&self, theme: BarTheme, resolved: Theme) {
        if let Ok(mut calls) = self.themes.lock() {
            calls.push((theme, resolved));
        }
    }

    fn set_auto_hide(&self, enabled: bool) {
        if let Ok(mut calls) = self.auto_hide.lock() {
            calls.push(enabled);
        }
    }

    fn set_search_affordance(&self, affordance: SearchAffordance) {
        if let Ok(mut calls) = self.search_affordances.lock() {
            calls.push(affordance);
        }
    }

    fn set_acrylic(&self, enabled: bool) {
        if let Ok(mut calls) = self.acrylic.lock() {
            calls.push(enabled);
        }
    }

    fn set_accent(
        &self,
        source: AccentSource,
        secondary: [u8; 3],
        dynamic: bool,
        windows: [u8; 3],
        resolved: Theme,
    ) {
        if let Ok(mut calls) = self.accents.lock() {
            calls.push((source, secondary, dynamic, windows, resolved));
        }
    }

    fn set_capture_windows_key(&self, enabled: bool) {
        if let Ok(mut calls) = self.captures.lock() {
            calls.push(enabled);
        }
    }

    fn set_layout(&self, _layout: crate::config::TaskbarLayout) {}

    fn set_dock_size(&self, size: DockSize) {
        if let Ok(mut calls) = self.dock_sizes.lock() {
            calls.push(size);
        }
    }

    fn set_islands(&self, _enabled: bool) {}

    fn set_tray(&self, enabled: bool) {
        if let Ok(mut calls) = self.trays.lock() {
            calls.push(enabled);
        }
    }

    fn set_all_displays(&self, _enabled: bool) {}

    fn set_takeover_ack(&self, _ack: bool) {}

    fn set_taskbar_pins(&self, pins: &[String]) {
        if let Ok(mut calls) = self.pins.lock() {
            calls.push(pins.to_vec());
        }
    }

    fn set_preview_enabled(&self, enabled: bool) {
        if let Ok(mut calls) = self.preview_enabled.lock() {
            calls.push(enabled);
        }
    }

    fn set_preview_size_percent(&self, percent: u8) {
        if let Ok(mut calls) = self.preview_sizes.lock() {
            calls.push(percent);
        }
    }

    fn set_preview_middle_click(&self, enabled: bool) {
        if let Ok(mut calls) = self.preview_middle.lock() {
            calls.push(enabled);
        }
    }
}

#[test]
fn taskbar_mode_persists_and_drives_the_live_bar_once() {
    use crate::config::BarMode;
    let (tx, rx) = std::sync::mpsc::channel();
    let fake = FakeTaskbar::new();
    let writer: Arc<dyn TaskbarWriter> = fake.clone();
    let mut state = SettingsWindowState {
        taskbar_mode: BarMode::Off,
        takeover_ack: true,
        settings_tx: Some(tx),
        taskbar: Some(writer),
        ..SettingsWindowState::default()
    };

    assert!(state.set_taskbar_mode(BarMode::Takeover));
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            taskbar_mode: BarMode::Takeover,
            takeover_ack: true,
            ..Settings::default()
        })
    );
    assert!(
        rx.try_recv().is_err(),
        "one mode change writes one Settings"
    );
    assert_eq!(fake.mode_calls(), vec![BarMode::Takeover]);

    assert!(
        !state.set_taskbar_mode(BarMode::Takeover),
        "a repeated mode is a no-op"
    );
    assert_eq!(fake.mode_calls(), vec![BarMode::Takeover]);
    assert!(state.set_taskbar_mode(BarMode::Off));
    assert!(
        !state.takeover_ack,
        "turning it off withdraws the implicit ack"
    );
    assert_eq!(fake.mode_calls(), vec![BarMode::Takeover, BarMode::Off]);
}

#[test]
fn taskbar_theme_and_peek_switches_live_apply_and_persist() {
    let (tx, rx) = std::sync::mpsc::channel();
    let fake = FakeTaskbar::new();
    let writer: Arc<dyn TaskbarWriter> = fake.clone();
    let mut state = SettingsWindowState {
        theme: Theme::Ios,
        settings_tx: Some(tx),
        taskbar: Some(writer),
        ..SettingsWindowState::default()
    };

    assert!(state.set_taskbar_theme(BarTheme::Material));
    assert_eq!(
        fake.theme_calls(),
        vec![(BarTheme::Material, Theme::Material)]
    );
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            taskbar_theme: BarTheme::Material,
            ..Settings::default()
        })
    );

    assert!(state.set_taskbar_theme(BarTheme::FollowNotch));
    assert_eq!(
        fake.theme_calls(),
        vec![
            (BarTheme::Material, Theme::Material),
            (BarTheme::FollowNotch, Theme::Ios),
        ],
        "Follow notch resolves against the current shell"
    );
    assert!(rx.try_recv().is_ok());

    assert!(state.set_taskbar_auto_hide(false));
    assert!(state.set_taskbar_acrylic(true));
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            taskbar_theme: BarTheme::FollowNotch,
            taskbar_auto_hide: false,
            taskbar_reserve_space: true,
            ..Settings::default()
        })
    );
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            taskbar_theme: BarTheme::FollowNotch,
            taskbar_auto_hide: false,
            taskbar_reserve_space: true,
            taskbar_acrylic: true,
            ..Settings::default()
        })
    );
    assert!(rx.try_recv().is_err(), "one write per real change");
}

#[test]
fn taskbar_dock_size_and_tray_live_apply_and_persist_once() {
    let (tx, rx) = std::sync::mpsc::channel();
    let fake = FakeTaskbar::new();
    let writer: Arc<dyn TaskbarWriter> = fake.clone();
    let mut state = SettingsWindowState {
        theme: Theme::Ios,
        taskbar_tray: false,
        settings_tx: Some(tx),
        taskbar: Some(writer),
        ..SettingsWindowState::default()
    };

    assert!(state.set_taskbar_dock_size(DockSize::Large));
    assert_eq!(fake.dock_size_calls(), vec![DockSize::Large]);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            taskbar_dock_size: DockSize::Large,
            taskbar_tray: false,
            ..Settings::default()
        })
    );

    assert!(state.set_taskbar_tray(true));
    assert_eq!(fake.tray_calls(), vec![true]);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            taskbar_dock_size: DockSize::Large,
            taskbar_tray: true,
            ..Settings::default()
        })
    );
    assert!(rx.try_recv().is_err(), "one write per real change");

    assert!(
        !state.set_taskbar_dock_size(DockSize::Large),
        "a repeated size is a no-op"
    );
    assert!(!state.set_taskbar_tray(true), "a repeated tray is a no-op");
    assert!(rx.try_recv().is_err(), "no-op presses persist nothing");
}

#[test]
fn three_islands_toggle_persists_once() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut state = SettingsWindowState {
        settings_tx: Some(tx),
        ..SettingsWindowState::default()
    };
    assert!(state.taskbar_islands, "the split dock is the default");
    assert!(state.set_taskbar_islands(false));
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            taskbar_islands: false,
            ..Settings::default()
        })
    );
    assert!(
        !state.set_taskbar_islands(false),
        "a repeated toggle is a no-op"
    );
    assert!(rx.try_recv().is_err(), "a no-op persists nothing");
}

#[test]
fn taskbar_search_affordance_live_applies_and_persists_once() {
    let (tx, rx) = std::sync::mpsc::channel();
    let fake = FakeTaskbar::new();
    let writer: Arc<dyn TaskbarWriter> = fake.clone();
    let mut state = SettingsWindowState {
        settings_tx: Some(tx),
        taskbar: Some(writer),
        ..SettingsWindowState::default()
    };

    assert_eq!(
        state.taskbar_search_affordance,
        SearchAffordance::Field,
        "the field is the fresh default"
    );
    assert!(state.set_taskbar_search_affordance(SearchAffordance::Icon));
    assert_eq!(fake.search_affordance_calls(), vec![SearchAffordance::Icon]);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            taskbar_search_affordance: SearchAffordance::Icon,
            taskbar_search_bar: false,
            ..Settings::default()
        })
    );
    assert!(state.set_taskbar_search_affordance(SearchAffordance::Hide));
    assert_eq!(
        fake.search_affordance_calls(),
        vec![SearchAffordance::Icon, SearchAffordance::Hide]
    );
    assert!(rx.try_recv().is_ok());
    assert!(
        !state.set_taskbar_search_affordance(SearchAffordance::Hide),
        "a repeated affordance is a no-op"
    );
    assert!(rx.try_recv().is_err(), "a no-op persists nothing");
}

#[test]
fn auto_hide_toggle_derives_the_reservation_and_calls_the_writer_once() {
    let (tx, rx) = std::sync::mpsc::channel();
    let fake = FakeTaskbar::new();
    let writer: Arc<dyn TaskbarWriter> = fake.clone();
    let mut state = SettingsWindowState {
        settings_tx: Some(tx),
        taskbar: Some(writer),
        ..SettingsWindowState::default()
    };

    assert!(state.taskbar_auto_hide, "auto-hide starts on");
    assert!(
        !state.taskbar_reserve_space,
        "an auto-hidden dock reserves nothing"
    );

    assert!(state.set_taskbar_auto_hide(false));
    assert!(!state.taskbar_auto_hide);
    assert!(
        state.taskbar_reserve_space,
        "a static dock reserves its height"
    );
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            taskbar_auto_hide: false,
            taskbar_reserve_space: true,
            ..Settings::default()
        })
    );
    assert_eq!(
        fake.auto_hide_calls(),
        vec![false],
        "the live writer applies the change once"
    );
    assert!(
        !state.set_taskbar_auto_hide(false),
        "a repeated switch is a no-op"
    );

    assert!(state.set_taskbar_auto_hide(true));
    assert!(!state.taskbar_reserve_space);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            taskbar_auto_hide: true,
            taskbar_reserve_space: false,
            ..Settings::default()
        })
    );
    assert_eq!(fake.auto_hide_calls(), vec![false, true]);
    assert!(rx.try_recv().is_err(), "one write per real change");
}

/// Fake writer that records each requested value and reports a fixed result.
struct FakeAppBar {
    calls: std::sync::Mutex<Vec<bool>>,
    result: Result<(), AppBarError>,
}

impl FakeAppBar {
    fn new(result: Result<(), AppBarError>) -> Arc<Self> {
        Arc::new(Self {
            calls: std::sync::Mutex::new(Vec::new()),
            result,
        })
    }

    fn calls(&self) -> Vec<bool> {
        self.calls
            .lock()
            .map(|calls| calls.clone())
            .unwrap_or_default()
    }
}

impl AppBarWriter for FakeAppBar {
    fn apply(&self, enabled: bool, reply: Sender<Result<(), AppBarError>>) {
        if let Ok(mut calls) = self.calls.lock() {
            calls.push(enabled);
        }
        let _ = reply.send(self.result);
    }
}

#[test]
fn reserve_toggle_applies_on_success_and_sends_one_settings() {
    let (tx, rx) = std::sync::mpsc::channel();
    let appbar = FakeAppBar::new(Ok(()));
    let writer: Arc<dyn AppBarWriter> = appbar.clone();
    let mut state = SettingsWindowState {
        settings_tx: Some(tx),
        appbar: Some(writer),
        ..SettingsWindowState::default()
    };

    assert!(!state.reserve_space, "reservation starts off");
    assert!(state.begin_toggle_reserve());
    assert!(!state.reserve_space);
    assert!(rx.try_recv().is_err(), "nothing persists before the result");

    assert!(state.settle_reserve(), "a success reply flips the setting");
    assert!(state.reserve_space);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            reserve_space: true,
            ..Settings::default()
        })
    );
    assert!(rx.try_recv().is_err(), "exactly one settings message");
    assert_eq!(appbar.calls(), vec![true]);
}

#[test]
fn reserve_toggle_failure_keeps_the_setting_off() {
    let (tx, rx) = std::sync::mpsc::channel();
    let appbar = FakeAppBar::new(Err(AppBarError::SetPos));
    let writer: Arc<dyn AppBarWriter> = appbar.clone();
    let mut state = SettingsWindowState {
        settings_tx: Some(tx),
        appbar: Some(writer),
        ..SettingsWindowState::default()
    };

    assert!(state.begin_toggle_reserve());
    assert!(!state.settle_reserve());
    assert!(!state.reserve_space, "the setting stays off");
    assert!(rx.try_recv().is_err(), "a failed request persists nothing");
    assert_eq!(appbar.calls(), vec![true]);
}

#[test]
fn reserve_toggle_press_settles_and_persists_one_settings() {
    let (tx, rx) = std::sync::mpsc::channel();
    let appbar = FakeAppBar::new(Ok(()));
    let writer: Arc<dyn AppBarWriter> = appbar.clone();
    let mut rt = openotch_ui::rune::App::new(app_spec())
        .init(move || SettingsWindowState {
            settings_tx: Some(tx),
            appbar: Some(writer),
            ..SettingsWindowState::default()
        })
        .headless_runtime((st::WINDOW_WIDTH, st::WINDOW_HEIGHT), Env::new(true, 1.0));
    rt.frame(0.0);

    let (x, y) = rt.find("reserve-toggle").expect("reserve toggle");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);

    assert!(rt.state.reserve_space);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            reserve_space: true,
            ..Settings::default()
        })
    );
    assert!(rx.try_recv().is_err(), "exactly one settings message");
    assert_eq!(appbar.calls(), vec![true]);
}

#[test]
fn monitor_targets_map_each_choice_with_primary_fallback() {
    let targets = MonitorTargets {
        primary: DisplayTarget::Primary,
        secondary: Some(fake_secondary()),
        follow: DisplayTarget::UnderPointer,
    };
    assert_eq!(
        targets.target_for(DisplayChoice::Primary),
        DisplayTarget::Primary
    );
    assert_eq!(
        targets.target_for(DisplayChoice::Secondary),
        fake_secondary()
    );
    assert_eq!(
        targets.target_for(DisplayChoice::FollowCursor),
        DisplayTarget::UnderPointer
    );
    assert!(targets.has_secondary());

    let single = MonitorTargets::default();
    assert!(!single.has_secondary());
    assert_eq!(
        single.target_for(DisplayChoice::Secondary),
        DisplayTarget::Primary,
        "Secondary falls back to Primary when no second display exists"
    );
    assert_eq!(
        single.target_for(DisplayChoice::FollowCursor),
        DisplayTarget::UnderPointer
    );
}

#[test]
fn monitor_buttons_send_one_settings_per_real_change() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut rt = render(SettingsWindowState {
        monitors: MonitorTargets {
            secondary: Some(fake_secondary()),
            ..MonitorTargets::default()
        },
        settings_tx: Some(tx),
        ..SettingsWindowState::default()
    });
    assert_eq!(rt.state.display, DisplayChoice::Primary);

    let (x, y) = rt.find("monitor-cursor").expect("follow cursor button");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            display: DisplayChoice::FollowCursor,
            ..Settings::default()
        })
    );
    assert!(rx.try_recv().is_err());

    let (x, y) = rt.find("monitor-secondary").expect("secondary button");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            display: DisplayChoice::Secondary,
            ..Settings::default()
        })
    );
    assert!(rx.try_recv().is_err());
}

#[test]
fn secondary_monitor_button_is_disabled_without_a_secondary_target() {
    let rt = render(SettingsWindowState::default());
    let element = element(&rt, "monitor-secondary");
    assert_eq!(element.label.as_deref(), Some("Secondary"));
    assert!(!element.focusable, "a disabled choice is not focusable");
    assert!(
        has_text(&rt, "No second display is connected"),
        "the disabled choice explains why"
    );
}

#[test]
fn motion_setters_persist_one_settings_each() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut state = SettingsWindowState {
        settings_tx: Some(tx),
        ..SettingsWindowState::default()
    };

    assert!(state.set_open_on(OpenTrigger::Click));
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            open_on: OpenTrigger::Click,
            ..Settings::default()
        })
    );

    assert!(state.set_hover_open_delay_ms(400));
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            open_on: OpenTrigger::Click,
            hover_open_delay_ms: 400,
            ..Settings::default()
        })
    );

    assert!(state.set_hover_leave_delay_ms(600));
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            open_on: OpenTrigger::Click,
            hover_open_delay_ms: 400,
            hover_leave_delay_ms: 600,
            ..Settings::default()
        })
    );

    assert!(state.set_reduce_motion(true));
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            open_on: OpenTrigger::Click,
            hover_open_delay_ms: 400,
            hover_leave_delay_ms: 600,
            reduce_motion: true,
            ..Settings::default()
        })
    );
    assert!(rx.try_recv().is_err(), "one write per real change");
}

#[test]
fn delay_steppers_step_by_twenty_and_stop_at_their_ui_bounds() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut state = SettingsWindowState {
        settings_tx: Some(tx),
        ..SettingsWindowState::default()
    };

    assert!(state.step_open_delay(1));
    assert_eq!(state.hover_open_delay_ms, 140);
    assert!(rx.try_recv().is_ok());

    assert!(state.set_hover_open_delay_ms(tokens::SETTINGS_STEPPER_OPEN_MAX_MS));
    assert!(rx.try_recv().is_ok());
    assert!(!state.step_open_delay(1), "the open delay caps at 500");
    assert!(rx.try_recv().is_err(), "a capped step writes nothing");

    assert!(state.set_hover_leave_delay_ms(tokens::SETTINGS_STEPPER_CLOSE_MAX_MS));
    assert!(rx.try_recv().is_ok());
    assert!(!state.step_close_delay(1), "the close delay caps at 800");
    assert!(rx.try_recv().is_err());
}

#[test]
fn search_is_case_insensitive_and_ranks_exact_titles_first() {
    let index = SearchIndex::default();
    let hits = search("SHAPE", &index);
    assert!(!hits.is_empty());
    assert_eq!(hits[0].title, "Shape");
    assert_eq!(hits[0].page, Page::Appearance);
}

#[test]
fn search_finds_rows_through_synonyms_and_descriptions() {
    let index = SearchIndex::default();

    let startup = search("startup", &index);
    assert_eq!(startup[0].title, "Run at login");
    assert_eq!(startup[0].page, Page::General);

    let delay = search("delay", &index);
    assert!(
        delay.iter().any(|hit| hit.page == Page::Motion),
        "delay opens Motion rows: {delay:?}"
    );

    let maximized = search("maximized", &index);
    assert_eq!(maximized[0].title, "Reserve top space");

    let monitor = search("monitor", &index);
    assert!(
        monitor
            .iter()
            .any(|hit| hit.page == Page::General && hit.title == "Display"),
        "monitor opens the Display row: {monitor:?}"
    );

    let theme = search("theme", &index);
    assert!(
        theme.iter().any(|hit| hit.title == "Theme"),
        "theme opens the Appearance row: {theme:?}"
    );
    assert!(
        !search("graphite", &index)
            .iter()
            .any(|hit| hit.title == "Surface"),
        "the removed surface picker is not indexed"
    );
}

#[test]
fn search_empty_and_no_result_are_honest() {
    let index = SearchIndex::default();
    assert!(search("", &index).is_empty());
    assert!(search("   ", &index).is_empty());
    assert!(search("zzzz", &index).is_empty());

    let rt = render(SettingsWindowState {
        search: TextEdit::new("zzzz"),
        ..SettingsWindowState::default()
    });
    assert!(has_text(&rt, "No settings match \"zzzz\"."));
    assert!(rt.find("settings-search-clear").is_some());
    assert!(has_text(&rt, "Try \"startup\", \"capture\", or \"delay\"."));
}

#[test]
fn search_results_show_a_page_breadcrumb_and_navigate() {
    let rt = render(SettingsWindowState {
        search: TextEdit::new("delay"),
        ..SettingsWindowState::default()
    });
    assert!(rt.find("settings-result-open-delay").is_some());
    assert!(has_text(&rt, "Motion"), "the result shows its page");

    let mut rt = rt;
    let (x, y) = rt.find("settings-result-open-delay").expect("result row");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);

    assert_eq!(rt.state.page, Page::Motion);
    assert_eq!(rt.state.query(), "");
    assert_eq!(rt.state.highlight, Some("open-delay"));
}

#[test]
fn ctrl_f_focuses_search_and_esc_clears_it() {
    let mut rt = app_render(SettingsWindowState::default());
    rt.key(KeyEvent {
        key: Key::Command('f'),
        mods: Mods::default(),
    });
    rt.frame(0.0);
    assert!(
        element(&rt, "settings-search").focused,
        "Ctrl+F focuses the search field"
    );

    rt.update(|state, _| {
        state.search = TextEdit::new("delay");
    });
    rt.frame(0.0);
    rt.key(KeyEvent {
        key: Key::Escape,
        mods: Mods::default(),
    });
    rt.frame(0.0);
    assert_eq!(rt.state.query(), "");
    assert_eq!(rt.state.page, Page::General);
}

#[test]
fn open_hit_clears_search_and_sets_the_highlight() {
    let mut state = SettingsWindowState {
        search: TextEdit::new("delay"),
        ..SettingsWindowState::default()
    };
    let mut tx = Tx::default();
    let hit = Hit {
        page: Page::Motion,
        row: "open-delay",
        title: "Open delay",
        score: 1000,
    };
    assert!(state.open_hit(hit, &mut tx));
    assert_eq!(state.page, Page::Motion);
    assert_eq!(state.query(), "");
    assert_eq!(state.highlight, Some("open-delay"));
}

#[test]
fn clamped_size_respects_the_work_area_and_the_floor() {
    assert_eq!(clamped_size(1920.0, 1040.0), (1080.0, 720.0));
    assert_eq!(
        clamped_size(911.0, 512.0),
        (879.0, 480.0),
        "150% on 1366 x 768 clamps the width and height"
    );
    let tiny = clamped_size(600.0, 400.0);
    assert_eq!(tiny, (568.0, 368.0), "a tiny work area wins over the floor");
}

/// Every mounted page, in navigation order.
const ALL_PAGES: [Page; 14] = [
    Page::General,
    Page::Appearance,
    Page::Motion,
    Page::Media,
    Page::Panels,
    Page::Taskbar,
    Page::Search,
    Page::SearchIndex,
    Page::Clipboard,
    Page::Extras,
    Page::Wallpaper,
    Page::Accessibility,
    Page::Advanced,
    Page::About,
];

/// A state showing `page`, with the Wallpaper gate on for its own page.
fn page_state(page: Page) -> SettingsWindowState {
    SettingsWindowState {
        page,
        extras: Extras {
            wallpaper_picker: page == Page::Wallpaper,
            ..Extras::default()
        },
        ..SettingsWindowState::default()
    }
}

#[test]
fn every_page_content_is_a_scrolling_bounded_column() {
    for (page, last_row) in [
        (Page::General, "settings-row-capture"),
        (Page::Appearance, "settings-row-dynamic"),
        (Page::Motion, "settings-row-close-delay"),
        (Page::Media, "settings-row-media-progress"),
        (Page::Panels, "settings-row-preview-middle-click"),
        (Page::Taskbar, "settings-row-taskbar-acrylic"),
        (Page::Search, "settings-row-search-capture"),
        (Page::SearchIndex, "settings-row-excluded-folders"),
        (Page::Clipboard, "settings-row-clipboard-clear"),
        (Page::Extras, "settings-row-dock-extras"),
        (Page::Wallpaper, "settings-row-fit"),
        (Page::Accessibility, "settings-row-reduce-motion"),
        (Page::Advanced, "settings-row-reset-settings"),
        (Page::About, "settings-row-local-only"),
    ] {
        let mut rt = render_sized(page_state(page), st::WINDOW_WIDTH, 380.0);
        let content = element(&rt, "settings-content");
        assert!(
            content.scroll_axes[1],
            "{page:?}: the content column is a vertical viewport"
        );
        let body_height = element(&rt, "settings-body").rect[3];
        let viewport_height = content.rect[3];
        let overflows = body_height > viewport_height + 0.5;

        rt.update(|_state, tx| {
            tx.scroll_into_view(last_row);
        });
        rt.frame(1.0);
        // ElementInfo::scrolled is the accumulated ancestor scroll offset, so the
        // body reports its viewport's movement while the viewport itself reports 0.
        let body_scrolled = element(&rt, "settings-body").scrolled[1];
        if overflows {
            assert!(
                body_scrolled > 0.5,
                "{page:?}: body {body_height} over viewport {viewport_height} must scroll to {last_row}"
            );
        } else {
            assert!(
                body_scrolled.abs() < 0.5,
                "{page:?}: a fitting page must stay at the top"
            );
        }
    }
}

#[test]
fn every_page_row_stays_inside_the_bounded_content_column() {
    for page in ALL_PAGES {
        for scale in [1.0, 1.5] {
            let rt =
                render_scaled_sized(page_state(page), scale, st::WINDOW_WIDTH, st::WINDOW_HEIGHT);
            let content = element(&rt, "settings-content");
            let left = content.rect[0];
            let right = content.rect[0] + content.rect[2];
            for row in rt.elements().into_iter().filter(|element| {
                element
                    .key
                    .as_deref()
                    .is_some_and(|key| key.starts_with("settings-row-"))
            }) {
                assert!(
                    row.rect[0] >= left - 0.5 && row.rect[0] + row.rect[2] <= right + 0.5,
                    "{page:?} at {scale}x: {:?} leaves the content column {:?}",
                    row.rect,
                    content.rect
                );
            }
        }
    }
}

#[test]
fn section_rows_are_grouped_in_neutral_cards() {
    let rt = render(SettingsWindowState::default());
    let card = element(&rt, "settings-card-startup");
    assert_eq!(card.role, "group");
    assert_eq!(card.fill, st::CARD_FILL);
    assert_eq!(card.radius, st::CARD_RADIUS);
    assert!(
        card.rect[3] >= st::ROW_MIN_HEIGHT,
        "the card holds its 58 pt row"
    );
}

#[test]
fn nav_selection_moves_between_pages_without_persisting() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut rt = render(SettingsWindowState {
        settings_tx: Some(tx),
        ..SettingsWindowState::default()
    });

    let (x, y) = rt.find("settings-nav-appearance").expect("appearance nav");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    rt.frame(1.0);

    assert_eq!(rt.state.page, Page::Appearance);
    assert_eq!(
        element(&rt, "settings-nav-appearance").fill,
        st::NAV_SELECTED_FILL
    );
    assert_eq!(
        element(&rt, "settings-nav-general").fill,
        tokens::TRANSPARENT
    );
    assert_eq!(
        element(&rt, "settings-nav-marker-appearance").fill,
        st::NAV_ACCENT,
        "the new page carries the accent dot"
    );
    assert_eq!(
        element(&rt, "settings-nav-marker-general").fill,
        tokens::TRANSPARENT,
        "the old page clears its bone square"
    );
    assert!(
        rx.try_recv().is_err(),
        "page selection is window state only"
    );
}

#[test]
fn panels_page_has_preview_rows_and_search_keywords() {
    let rt = render(SettingsWindowState {
        page: Page::Panels,
        ..SettingsWindowState::default()
    });
    for key in ["preview-enabled-toggle", "preview-middle-click-toggle"] {
        let control = element(&rt, key);
        assert_eq!(control.role, "switch", "{key} is a switch");
        assert!(control.focusable, "{key} is focusable");
    }
    assert_eq!(
        element(&rt, "preview-enabled-toggle").label.as_deref(),
        Some("Hover window previews")
    );
    assert_eq!(
        element(&rt, "preview-middle-click-toggle").label.as_deref(),
        Some("Close on middle click")
    );
    assert!(rt.find("settings-preview-size-decrease").is_some());
    assert!(rt.find("settings-preview-size-increase").is_some());
    assert_eq!(
        element(&rt, "settings-preview-size-value").text.as_deref(),
        Some("100%")
    );
    let index = SearchIndex::default();
    for (query, row) in [
        ("preview", "preview-enabled"),
        ("thumbnail", "preview-enabled"),
        ("preview size", "preview-size"),
        ("middle click", "preview-middle-click"),
    ] {
        let hits = search(query, &index);
        assert!(
            hits.iter()
                .any(|hit| hit.page == Page::Panels && hit.row == row),
            "{query} must find {row}: {hits:?}"
        );
    }
}

#[test]
fn preview_rows_press_persist_clamp_and_notify_the_writer_once() {
    let (tx, rx) = std::sync::mpsc::channel();
    let fake = FakeTaskbar::new();
    let writer: Arc<dyn TaskbarWriter> = fake.clone();
    let mut rt = render(SettingsWindowState {
        page: Page::Panels,
        settings_tx: Some(tx),
        taskbar: Some(writer),
        ..SettingsWindowState::default()
    });
    let (x, y) = rt.find("preview-enabled-toggle").expect("preview toggle");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(!rt.state.preview_enabled);
    assert_eq!(fake.preview_enabled_calls(), vec![false]);
    assert_eq!(
        rx.try_recv().map(|settings| settings.preview_enabled),
        Ok(false)
    );
    assert!(rx.try_recv().is_err(), "one write per press");

    let (x, y) = rt
        .find("settings-preview-size-increase")
        .expect("size increase");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(rt.state.preview_size_percent, 110);
    assert_eq!(fake.preview_size_calls(), vec![110]);
    assert_eq!(
        element(&rt, "settings-preview-size-value").text.as_deref(),
        Some("110%")
    );
    assert_eq!(
        rx.try_recv().map(|settings| settings.preview_size_percent),
        Ok(110)
    );

    let (x, y) = rt
        .find("preview-middle-click-toggle")
        .expect("middle click toggle");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(rt.state.preview_middle_click_close);
    assert_eq!(fake.preview_middle_calls(), vec![true]);
    assert_eq!(
        rx.try_recv()
            .map(|settings| settings.preview_middle_click_close),
        Ok(true)
    );
    assert!(rx.try_recv().is_err(), "one write per change");
}

#[test]
fn preview_setters_clamp_noop_and_step_at_bounds() {
    let (tx, rx) = std::sync::mpsc::channel();
    let fake = FakeTaskbar::new();
    let writer: Arc<dyn TaskbarWriter> = fake.clone();
    let mut state = SettingsWindowState {
        page: Page::Panels,
        settings_tx: Some(tx),
        taskbar: Some(writer),
        ..SettingsWindowState::default()
    };
    assert!(!state.set_preview_enabled(true));
    assert!(state.set_preview_enabled(false));
    assert!(!state.set_preview_enabled(false));
    assert_eq!(fake.preview_enabled_calls(), vec![false]);
    let written: Settings = rx.try_recv().expect("toggle write");
    assert!(!written.preview_enabled);
    assert!(rx.try_recv().is_err());

    assert!(state.set_preview_size_percent(240));
    assert_eq!(state.preview_size_percent, 200);
    assert!(!state.step_preview_size(1), "step clamps at 200");
    assert!(state.set_preview_size_percent(20));
    assert_eq!(state.preview_size_percent, 60);
    assert!(!state.step_preview_size(-1), "step clamps at 60");
    assert_eq!(fake.preview_size_calls(), vec![200, 60]);
    let _ = rx.try_recv();
    let _ = rx.try_recv();

    assert!(state.set_preview_middle_click(true));
    assert!(!state.set_preview_middle_click(true));
    assert_eq!(fake.preview_middle_calls(), vec![true]);
    let written: Settings = rx.try_recv().expect("middle write");
    assert!(written.preview_middle_click_close);
    assert!(written.preview_enabled == state.preview_enabled);
    assert_eq!(written.preview_size_percent, 60);
    assert!(rx.try_recv().is_err());
}

#[test]
fn reset_restores_preview_defaults_and_notifies_the_writer() {
    let (tx, rx) = std::sync::mpsc::channel();
    let fake = FakeTaskbar::new();
    let writer: Arc<dyn TaskbarWriter> = fake.clone();
    let mut state = SettingsWindowState {
        page: Page::Advanced,
        settings_tx: Some(tx),
        taskbar: Some(writer),
        preview_enabled: false,
        preview_size_percent: 150,
        preview_middle_click_close: true,
        ..SettingsWindowState::default()
    };
    state.press_reset_at(1.0);
    state.press_reset_at(1.1);
    assert!(state.preview_enabled);
    assert_eq!(state.preview_size_percent, 100);
    assert!(!state.preview_middle_click_close);
    assert_eq!(fake.preview_enabled_calls(), vec![true]);
    assert_eq!(fake.preview_size_calls(), vec![100]);
    assert_eq!(fake.preview_middle_calls(), vec![false]);
    let written: Settings = rx.try_recv().expect("reset write");
    assert!(written.preview_enabled);
    assert_eq!(written.preview_size_percent, 100);
    assert!(!written.preview_middle_click_close);
}

#[test]
fn panels_toggles_persist_through_the_writer() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut rt = render(SettingsWindowState {
        page: Page::Panels,
        settings_tx: Some(tx),
        ..SettingsWindowState::default()
    });

    let (x, y) = rt.find("remember-tool-toggle").expect("remember toggle");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(!rt.state.remember_last_tool);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            remember_last_tool: false,
            ..Settings::default()
        })
    );

    let (x, y) = rt.find("clock-seconds-toggle").expect("clock toggle");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(rt.state.clock_seconds);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            remember_last_tool: false,
            clock_seconds: true,
            ..Settings::default()
        })
    );
    assert!(rx.try_recv().is_err(), "one write per press");
}

#[test]
fn accessibility_reduce_motion_press_persists() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut rt = render(SettingsWindowState {
        page: Page::Accessibility,
        settings_tx: Some(tx),
        ..SettingsWindowState::default()
    });

    let (x, y) = rt.find("reduce-motion-toggle").expect("reduce motion");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(rt.state.reduce_motion);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            reduce_motion: true,
            ..Settings::default()
        })
    );
    assert!(rx.try_recv().is_err(), "one write per press");
}

#[test]
fn clipboard_limit_steppers_persist_and_clear_button_empties_the_live_history() {
    let (tx, rx) = std::sync::mpsc::channel();
    let count = ClipboardCount::new();
    count.set(3);
    let mut rt = render(SettingsWindowState {
        page: Page::Clipboard,
        clipboard_count: Some(count.clone()),
        settings_tx: Some(tx),
        ..SettingsWindowState::default()
    });

    let (x, y) = rt
        .find("settings-clipboard-limit-increase")
        .expect("increase");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(rt.state.clipboard_limit, 60);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            clipboard_limit: 60,
            ..Settings::default()
        })
    );

    let (x, y) = rt
        .find("settings-clipboard-limit-decrease")
        .expect("decrease");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(rt.state.clipboard_limit, 50);
    assert!(rx.try_recv().is_ok(), "the decrease persists");

    let (x, y) = rt.find("settings-clear-history").expect("clear");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(count.get(), 0, "Clear empties the shared live history");
}

#[test]
fn search_results_are_grouped_in_a_card() {
    let rt = render(SettingsWindowState {
        search: TextEdit::new("delay"),
        ..SettingsWindowState::default()
    });
    let card = element(&rt, "settings-card-search-results");
    assert_eq!(card.role, "group");
    assert_eq!(card.fill, st::CARD_FILL);
    assert!(rt.find("settings-result-open-delay").is_some());
}

#[test]
fn no_results_clear_button_restores_the_page_and_focuses_search() {
    let mut rt = app_render(SettingsWindowState {
        search: TextEdit::new("zzzz"),
        ..SettingsWindowState::default()
    });
    assert!(has_text(&rt, "No settings match \"zzzz\"."));

    let (x, y) = rt
        .find("settings-search-clear")
        .expect("the clear-search button");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    rt.frame(1.0);

    assert_eq!(rt.state.query(), "");
    assert_eq!(rt.state.page, Page::General);
    assert!(rt.find("settings-search-clear").is_none());
    assert!(
        element(&rt, "settings-search").focused,
        "clearing the query returns focus to search"
    );
}

#[test]
fn taskbar_switch_turns_replacement_on_with_implicit_ack_and_off_restores() {
    use crate::config::BarMode;
    let (tx, rx) = std::sync::mpsc::channel();
    let fake = FakeTaskbar::new();
    let writer: Arc<dyn TaskbarWriter> = fake.clone();
    let mut rt = render(SettingsWindowState {
        page: Page::Taskbar,
        settings_tx: Some(tx),
        taskbar: Some(writer),
        ..SettingsWindowState::default()
    });
    assert_eq!(rt.state.taskbar_mode, BarMode::Takeover);
    assert!(!rt.state.taskbar_on(), "the switch starts off");

    let (x, y) = rt
        .find("taskbar-mode-toggle")
        .expect("the replacement switch");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(rt.state.taskbar_on());
    assert!(
        rt.state.takeover_ack,
        "turning the switch on acknowledges takeover implicitly"
    );
    assert_eq!(
        fake.mode_calls(),
        vec![BarMode::Takeover],
        "one press starts the live replacement once"
    );
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            takeover_ack: true,
            ..Settings::default()
        }),
        "the implicit acknowledgement persists with the mode"
    );
    assert!(rx.try_recv().is_err(), "one press writes one Settings");
    rt.frame(1.0);
    assert_eq!(
        element(&rt, "taskbar-mode-toggle").fill,
        st::TOGGLE_ON_FILL,
        "the switch now reads On"
    );

    let (x, y) = rt
        .find("taskbar-mode-toggle")
        .expect("the replacement switch");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(!rt.state.taskbar_on());
    assert_eq!(rt.state.taskbar_mode, BarMode::Off);
    assert!(!rt.state.takeover_ack);
    assert_eq!(
        fake.mode_calls(),
        vec![BarMode::Takeover, BarMode::Off],
        "turning it off restores the native taskbar"
    );
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            taskbar_enabled: false,
            taskbar_mode: BarMode::Off,
            ..Settings::default()
        })
    );
}

#[test]
fn taskbar_switch_reports_a_live_guard_failure_and_stays_off() {
    let fake = FakeTaskbar::with_mode_error(
        "taskbar takeover unavailable: the takeover watchdog failed: denied",
    );
    let writer: Arc<dyn TaskbarWriter> = fake.clone();
    let mut rt = render(SettingsWindowState {
        page: Page::Taskbar,
        taskbar: Some(writer),
        ..SettingsWindowState::default()
    });

    let (x, y) = rt
        .find("taskbar-mode-toggle")
        .expect("the replacement switch");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);

    assert!(!rt.state.taskbar_on(), "a failed takeover stays off");
    assert_eq!(rt.state.taskbar_mode, crate::config::BarMode::Off);
    assert!(!rt.state.takeover_ack);
    assert_eq!(
        rt.state.takeover_block_reason(),
        Some("taskbar takeover unavailable: the takeover watchdog failed: denied")
    );
    assert!(has_text(
        &rt,
        "taskbar takeover unavailable: the takeover watchdog failed: denied"
    ));
    let mode = element(&rt, "taskbar-mode-toggle");
    assert_eq!(mode.fill, st::TOGGLE_OFF_FILL);
    assert!(mode.focusable, "a failure leaves the switch retryable");
    assert_eq!(fake.mode_calls(), vec![crate::config::BarMode::Takeover]);
}

#[test]
fn taskbar_switch_stays_enabled_when_a_display_is_uncovered() {
    let rt = render(SettingsWindowState {
        page: Page::Taskbar,
        monitors: MonitorTargets {
            secondary: Some(fake_secondary()),
            ..MonitorTargets::default()
        },
        taskbar_all_displays: false,
        ..SettingsWindowState::default()
    });
    let mode = element(&rt, "taskbar-mode-toggle");
    assert!(
        mode.focusable,
        "a blocked takeover does not grey the switch"
    );
    assert_eq!(mode.fill, st::TOGGLE_OFF_FILL);
    assert_eq!(
        rt.state.takeover_block_reason(),
        Some("Replacement needs a bar on every connected display")
    );
    assert!(has_text(
        &rt,
        "Replacement needs a bar on every connected display"
    ));
}

#[test]
fn replacement_needs_a_bar_on_every_display() {
    use crate::config::BarMode;
    let mut state = SettingsWindowState {
        takeover_ack: true,
        monitors: MonitorTargets {
            secondary: Some(fake_secondary()),
            ..MonitorTargets::default()
        },
        ..SettingsWindowState::default()
    };
    assert_eq!(state.taskbar_mode, BarMode::Takeover);
    assert!(state.takeover_selectable());
    assert!(
        !state.set_taskbar_all_displays(false),
        "the replacement may not leave a display without a bar"
    );
    assert!(state.taskbar_all_displays);
    state.taskbar_all_displays = false;
    assert_eq!(
        state.takeover_block_reason(),
        Some("Replacement needs a bar on every connected display")
    );
    assert!(
        state.set_taskbar_all_displays(true),
        "turning All displays back on must be allowed"
    );
    assert!(state.takeover_selectable());

    state.taskbar_mode = BarMode::Off;
    state.taskbar_all_displays = true;
    assert!(
        state.set_taskbar_all_displays(false),
        "off may narrow the bar to one display"
    );
}

#[test]
fn all_displays_and_layout_rows_persist_and_apply_once() {
    use crate::config::TaskbarLayout;
    let (tx, rx) = std::sync::mpsc::channel();
    let fake = FakeTaskbar::new();
    let writer: Arc<dyn TaskbarWriter> = fake.clone();
    let mut state = SettingsWindowState {
        settings_tx: Some(tx),
        taskbar: Some(writer),
        ..SettingsWindowState::default()
    };
    assert!(state.taskbar_all_displays);
    assert!(state.set_taskbar_all_displays(false));
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            taskbar_all_displays: false,
            ..Settings::default()
        })
    );
    assert!(
        !state.set_taskbar_all_displays(false),
        "a repeat is a no-op"
    );
    assert!(state.set_taskbar_layout(TaskbarLayout::Split));
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            taskbar_all_displays: false,
            taskbar_layout: TaskbarLayout::Split,
            ..Settings::default()
        })
    );
    assert_eq!(state.taskbar_layout, TaskbarLayout::Split);
}

#[test]
fn ctrl_k_also_focuses_search() {
    let mut rt = app_render(SettingsWindowState::default());
    rt.key(KeyEvent {
        key: Key::Command('k'),
        mods: Mods::default(),
    });
    rt.frame(0.0);
    assert!(
        element(&rt, "settings-search").focused,
        "Ctrl+K focuses the search field"
    );
}

#[test]
fn current_settings_preserves_taskbar_pins() {
    let state = SettingsWindowState {
        taskbar_pins: vec![String::from("notepad"), String::from("unknown-app")],
        ..SettingsWindowState::default()
    };
    assert_eq!(
        state.current_settings().taskbar_pins,
        vec![String::from("notepad"), String::from("unknown-app")]
    );
}

#[test]
fn taskbar_writer_reset_clears_pins() {
    let fake = FakeTaskbar::new();
    fake.set_taskbar_pins(&[String::from("notepad")]);
    assert_eq!(
        fake.pins_calls(),
        vec![vec![String::from("notepad")]],
        "the writer records the non-empty list"
    );
    TaskbarWriter::reset(fake.as_ref());
    assert_eq!(
        fake.pins_calls().last(),
        Some(&Vec::<String>::new()),
        "reset clears pins through the writer"
    );
}

#[test]
fn settings_reset_clears_taskbar_pins_and_persists_defaults() {
    let fake = FakeTaskbar::new();
    let writer: Arc<dyn TaskbarWriter> = fake.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    let mut state = SettingsWindowState {
        taskbar_pins: vec![String::from("notepad")],
        settings_tx: Some(tx),
        taskbar: Some(writer),
        ..SettingsWindowState::default()
    };
    let _ = state.press_reset_at(1.0);
    assert!(!state.taskbar_pins.is_empty(), "the first press only arms");
    let _ = state.press_reset_at(2.0);
    assert!(state.taskbar_pins.is_empty());
    let persisted = rx.try_recv().expect("reset persists default settings");
    assert!(persisted.taskbar_pins.is_empty());
    assert_eq!(
        fake.pins_calls().last(),
        Some(&Vec::<String>::new()),
        "reset clears pins through the live writer"
    );
}

#[test]
fn collapsed_style_press_persists_and_mirrors() {
    use crate::notch::CollapsedStyle;
    let (tx, rx) = std::sync::mpsc::channel();
    let mut rt = render(SettingsWindowState {
        page: Page::Appearance,
        settings_tx: Some(tx),
        ..SettingsWindowState::default()
    });
    rt.update(|_state, tx| {
        tx.scroll_into_view("settings-collapsed-minimal");
    });
    rt.frame(1.0);
    let (x, y) = rt.find("settings-collapsed-minimal").expect("minimal line");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(rt.state.collapsed_style, CollapsedStyle::MinimalLine);
    assert_eq!(
        rx.try_recv(),
        Ok(Settings {
            collapsed_style: CollapsedStyle::MinimalLine,
            ..Settings::default()
        })
    );
    assert!(rx.try_recv().is_err(), "one press writes one Settings");
    assert!(rt.state.set_collapsed_style(CollapsedStyle::Bar));
    let _ = rx.try_recv();
    assert!(!rt.state.set_collapsed_style(CollapsedStyle::Bar));
    assert!(rx.try_recv().is_err());
}

#[test]
fn accent_hex_accepts_hash_and_bare_forms_and_rejects_invalid() {
    let (tx, rx) = std::sync::mpsc::channel();
    let fake = FakeTaskbar::new();
    let writer: Arc<dyn TaskbarWriter> = fake.clone();
    let mut rt = render(SettingsWindowState {
        page: Page::Appearance,
        theme: Theme::Ios,
        settings_tx: Some(tx),
        taskbar: Some(writer),
        ..SettingsWindowState::default()
    });
    rt.update(|state, tx| {
        state.set_accent_hex_input(String::from("12ab34"));
        tx.scroll_into_view("accent-hex-apply");
    });
    rt.frame(1.0);
    let (x, y) = rt.find("accent-hex-apply").expect("apply button");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(rt.state.material_secondary, [0x12, 0xAB, 0x34]);
    assert_eq!(rt.state.accent_source, AccentSource::Custom);
    assert!(rt.state.accent_hex_error.is_none());
    let written: Settings = rx.try_recv().expect("valid hex persists");
    assert_eq!(written.material_secondary, [0x12, 0xAB, 0x34]);
    assert_eq!(written.accent_source, AccentSource::Custom);
    assert_eq!(
        fake.accent_calls().last().copied(),
        Some((
            AccentSource::Custom,
            [0x12, 0xAB, 0x34],
            false,
            tokens::ACCENT_CYAN_RGB,
            Theme::Ios,
        )),
        "iOS hex accents reach the taskbar writer live"
    );

    rt.update(|state, _| {
        state.set_accent_hex_input(String::from("#F2B44C"));
    });
    rt.frame(0.0);
    assert!(rt.state.apply_accent_hex());
    assert_eq!(rt.state.material_secondary, [0xF2, 0xB4, 0x4C]);

    rt.update(|state, _| {
        state.set_accent_hex_input(String::from("nope"));
    });
    rt.frame(0.0);
    rt.update(|state, _| {
        assert!(!state.apply_accent_hex());
    });
    rt.frame(0.0);
    assert_eq!(rt.state.material_secondary, [0xF2, 0xB4, 0x4C]);
    assert!(rt.state.accent_hex_error.is_some());
    assert!(rt.find("accent-hex-error").is_some());
    assert!(has_text(&rt, "Enter a colour as #RRGGBB"));
}

#[test]
fn appearance_preview_leads_ordered_rows_and_hex_controls_stay_reachable() {
    for scale in [1.0, 1.5] {
        let mut rt = render_scaled(
            SettingsWindowState {
                page: Page::Appearance,
                ..SettingsWindowState::default()
            },
            scale,
        );
        let viewport = element(&rt, "settings-content");
        let viewport_bottom = viewport.rect[1] + viewport.rect[3];
        let preview = element(&rt, "settings-preview-section");
        let stage = element(&rt, "settings-preview");
        let shape = element(&rt, "settings-row-shape");
        assert!(
            preview.rect[1] + preview.rect[3] <= shape.rect[1] + 0.5,
            "{scale}x: the live preview must come before the Appearance rows: {:?} vs {:?}",
            preview.rect,
            shape.rect
        );
        assert!(
            stage.rect[1] + stage.rect[3] <= shape.rect[1] + 0.5,
            "{scale}x: the preview stage must come before the Appearance rows: {:?} vs {:?}",
            stage.rect,
            shape.rect
        );
        assert!(
            preview.rect[1] >= viewport.rect[1] - 0.5
                && preview.rect[1] + preview.rect[3] <= viewport_bottom + 0.5,
            "{scale}x: the live preview must be visible without scrolling: {:?} in {:?}",
            preview.rect,
            viewport.rect
        );
        let mut previous_bottom = f32::NEG_INFINITY;
        for key in [
            "settings-row-shape",
            "settings-row-theme",
            "settings-row-collapsed-style",
            "settings-row-accent",
            "settings-row-secondary",
            "settings-row-accent-hex",
            "settings-row-dynamic",
        ] {
            let row = element(&rt, key);
            assert!(
                row.rect[1] >= previous_bottom - 0.5,
                "{scale}x: {key} must follow the previous row: {:?}",
                row.rect
            );
            previous_bottom = row.rect[1] + row.rect[3];
        }
        for key in [
            "settings-row-shape",
            "settings-row-theme",
            "settings-row-collapsed-style",
            "settings-row-accent",
            "secondary-0",
            "secondary-5",
            "settings-row-secondary",
            "accent-hex-input",
            "accent-hex-preview",
            "accent-hex-apply",
            "settings-row-accent-hex",
            "material-dynamic-toggle",
            "settings-row-dynamic",
        ] {
            rt.update(|_state, tx| {
                tx.scroll_into_view(key);
            });
            rt.frame(1.0);
            let item = element(&rt, key);
            assert!(
                item.rect[0] >= viewport.rect[0] - 0.5
                    && item.rect[0] + item.rect[2] <= viewport.rect[0] + viewport.rect[2] + 0.5,
                "{scale}x: {key} overflows the content horizontally: {:?} vs {:?}",
                item.rect,
                viewport.rect
            );
            assert!(
                item.rect[1] >= viewport.rect[1] - 0.5
                    && item.rect[1] + item.rect[3] <= viewport_bottom + 0.5,
                "{scale}x: {key} must be reachable by scrolling: {:?} in {:?}",
                item.rect,
                viewport.rect
            );
        }
    }
}

#[test]
fn accent_hex_controls_share_one_height_centre_and_centered_apply_label() {
    for scale in [1.0, 1.5] {
        let rt = render_scaled(
            SettingsWindowState {
                page: Page::Appearance,
                ..SettingsWindowState::default()
            },
            scale,
        );
        let input = element(&rt, "accent-hex-input");
        let preview = element(&rt, "accent-hex-preview");
        let apply = element(&rt, "accent-hex-apply");
        for (name, control) in [("input", &input), ("apply", &apply)] {
            assert!(
                (control.rect[3] - st::BUTTON_HEIGHT).abs() <= 0.5,
                "{scale}x: {name} is {} high, expected {}",
                control.rect[3],
                st::BUTTON_HEIGHT
            );
        }
        assert!(
            input.rect[2] > tokens::SETTINGS_ACCENT_INPUT_WIDTH,
            "{scale}x: the hex field is wider than the old {} pt field: {}",
            tokens::SETTINGS_ACCENT_INPUT_WIDTH,
            input.rect[2]
        );
        let input_cy = input.rect[1] + input.rect[3] * 0.5;
        let preview_cy = preview.rect[1] + preview.rect[3] * 0.5;
        let apply_cy = apply.rect[1] + apply.rect[3] * 0.5;
        assert!(
            (input_cy - apply_cy).abs() <= 0.75,
            "{scale}x: input centre {input_cy} vs Apply centre {apply_cy}"
        );
        assert!(
            (input_cy - preview_cy).abs() <= 0.75,
            "{scale}x: input centre {input_cy} vs preview centre {preview_cy}"
        );
        assert_eq!(preview.rect[2], st::SWATCH_SIZE);
        assert_eq!(preview.rect[3], st::SWATCH_SIZE);
        let label = rt
            .elements()
            .into_iter()
            .find(|element| element.text.as_deref() == Some("Apply"))
            .expect("Apply label lays out");
        let apply_cx = apply.rect[0] + apply.rect[2] * 0.5;
        let label_cx = label.rect[0] + label.rect[2] * 0.5;
        let label_cy = label.rect[1] + label.rect[3] * 0.5;
        assert!(
            (label_cx - apply_cx).abs() <= 1.0,
            "{scale}x: Apply label centre {label_cx} vs button centre {apply_cx}"
        );
        assert!(
            (label_cy - apply_cy).abs() <= 1.0,
            "{scale}x: Apply label centre {label_cy} vs button centre {apply_cy}"
        );
        assert!(
            label.rect[0] >= apply.rect[0]
                && label.rect[0] + label.rect[2] <= apply.rect[0] + apply.rect[2]
                && label.rect[1] >= apply.rect[1]
                && label.rect[1] + label.rect[3] <= apply.rect[1] + apply.rect[3],
            "{scale}x: Apply label {:?} stays inside the button {:?}",
            label.rect,
            apply.rect
        );
    }
}

#[test]
fn accent_hex_preview_tracks_input_and_error_sits_below_the_field() {
    let mut rt = render(SettingsWindowState {
        page: Page::Appearance,
        windows_accent: [0x22, 0xD3, 0xEE],
        ..SettingsWindowState::default()
    });
    let preview = element(&rt, "accent-hex-preview");
    assert_eq!(preview.role, "image");
    assert_eq!(preview.fill, rt.state.accent_color());
    assert_eq!(preview.border_color, Some(tokens::CARD_BORDER));
    assert_eq!(preview.label.as_deref(), Some("Current accent colour"));

    rt.update(|state, _| {
        state.set_accent_hex_input(String::from("#F2B44C"));
    });
    rt.frame(0.016);
    let preview = element(&rt, "accent-hex-preview");
    assert_eq!(preview.fill, openotch_ui::srgb8(0xF2, 0xB4, 0x4C));
    assert_eq!(preview.border_color, Some(tokens::CARD_BORDER));
    assert_eq!(preview.label.as_deref(), Some("Typed accent colour"));
    assert!(rt.find("accent-hex-error").is_none());

    rt.update(|state, _| {
        state.set_accent_hex_input(String::from("nope"));
    });
    rt.frame(0.016);
    let preview = element(&rt, "accent-hex-preview");
    assert_eq!(preview.fill, tokens::SURFACE_HOVER);
    assert_eq!(preview.border_color, Some(tokens::ACCENT_RED));
    assert_eq!(preview.label.as_deref(), Some("Invalid accent colour"));

    rt.update(|_state, tx| {
        tx.scroll_into_view("accent-hex-apply");
    });
    rt.frame(1.0);
    let (x, y) = rt.find("accent-hex-apply").expect("apply button");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(
        rt.state.material_secondary,
        crate::config::default_material_secondary(),
        "an invalid Apply changes nothing"
    );
    assert_eq!(rt.state.accent_source, AccentSource::default());
    rt.update(|_state, tx| {
        tx.scroll_into_view("accent-hex-error");
    });
    rt.frame(1.0);
    let content = element(&rt, "settings-content");
    let input = element(&rt, "accent-hex-input");
    let error = element(&rt, "accent-hex-error");
    assert_eq!(error.role, "status");
    assert!(
        (error.rect[0] - input.rect[0]).abs() <= 0.5,
        "error left {} aligns with input left {}",
        error.rect[0],
        input.rect[0]
    );
    let input_bottom = input.rect[1] + input.rect[3];
    assert!(
        error.rect[1] >= input_bottom - 0.5,
        "error top {} sits below input bottom {input_bottom}",
        error.rect[1]
    );
    assert!(
        error.rect[1] - input_bottom <= st::SWATCH_GAP + 1.0,
        "error sits directly below the field: {:?} vs {:?}",
        error.rect,
        input.rect
    );
    assert!(
        error.rect[1] >= content.rect[1] - 0.5
            && error.rect[1] + error.rect[3] <= content.rect[1] + content.rect[3] + 0.5,
        "the inline error is reachable by scrolling: {:?} in {:?}",
        error.rect,
        content.rect
    );
}

#[test]
fn accent_hex_enter_applies_live_and_invalid_enter_changes_nothing() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut rt = render(SettingsWindowState {
        page: Page::Appearance,
        theme: Theme::Material,
        settings_tx: Some(tx),
        ..SettingsWindowState::default()
    });
    rt.update(|state, tx| {
        state.set_accent_hex_input(String::from("#12ab34"));
        tx.focus("accent-hex-input", true);
    });
    rt.frame(0.0);
    assert!(
        element(&rt, "accent-hex-input").focused,
        "the hex field takes focus"
    );
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::default(),
    });
    rt.frame(0.0);
    assert_eq!(rt.state.material_secondary, [0x12, 0xAB, 0x34]);
    assert_eq!(rt.state.accent_source, AccentSource::Custom);
    assert!(rt.state.accent_hex_error.is_none());
    let written: Settings = rx.try_recv().expect("Enter persists the accent once");
    assert_eq!(written.material_secondary, [0x12, 0xAB, 0x34]);
    assert_eq!(written.accent_source, AccentSource::Custom);
    assert!(rx.try_recv().is_err(), "one Enter press sends one Settings");

    rt.update(|state, tx| {
        state.set_accent_hex_input(String::from("zzz"));
        tx.focus("accent-hex-input", true);
    });
    rt.frame(0.0);
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::default(),
    });
    rt.frame(0.0);
    assert_eq!(rt.state.material_secondary, [0x12, 0xAB, 0x34]);
    assert_eq!(rt.state.accent_source, AccentSource::Custom);
    assert!(rt.state.accent_hex_error.is_some());
    assert!(rt.find("accent-hex-error").is_some());
    assert!(has_text(&rt, "Enter a colour as #RRGGBB"));
    assert!(rx.try_recv().is_err(), "invalid Enter never persists");
}

#[test]
fn windows_accent_drives_the_swatch_when_following_windows() {
    let state = SettingsWindowState {
        accent_source: AccentSource::Windows,
        windows_accent: [0x11, 0x22, 0x33],
        ..SettingsWindowState::default()
    };
    assert_eq!(state.accent_color(), openotch_ui::srgb8(0x11, 0x22, 0x33));
    let custom = SettingsWindowState {
        accent_source: AccentSource::Custom,
        material_secondary: [0xAA, 0xBB, 0xCC],
        windows_accent: [0x11, 0x22, 0x33],
        ..SettingsWindowState::default()
    };
    assert_eq!(custom.accent_color(), openotch_ui::srgb8(0xAA, 0xBB, 0xCC));
}

#[test]
fn accent_setters_reach_the_taskbar_writer_and_every_shell_accepts_them() {
    let (tx, rx) = std::sync::mpsc::channel();
    let fake = FakeTaskbar::new();
    let writer: Arc<dyn TaskbarWriter> = fake.clone();
    let mut state = SettingsWindowState {
        theme: Theme::Material,
        windows_accent: [0x10, 0x20, 0x30],
        settings_tx: Some(tx),
        taskbar: Some(writer),
        ..SettingsWindowState::default()
    };
    assert!(state.set_accent_source(AccentSource::Custom));
    assert_eq!(
        fake.accent_calls().last().copied(),
        Some((
            AccentSource::Custom,
            tokens::MATERIAL_SECONDARY_RGB,
            false,
            [0x10, 0x20, 0x30],
            Theme::Material,
        ))
    );
    assert!(state.set_material_secondary([0xAA, 0xBB, 0xCC]));
    assert!(state.set_material_dynamic(true));
    assert_eq!(
        fake.accent_calls().last().copied(),
        Some((
            AccentSource::Custom,
            [0xAA, 0xBB, 0xCC],
            true,
            [0x10, 0x20, 0x30],
            Theme::Material,
        ))
    );
    let _ = rx.try_recv();
    let _ = rx.try_recv();
    let written: Settings = rx.try_recv().expect("each accent change persists");
    assert!(written.material_dynamic);

    state.theme = Theme::Ios;
    state.taskbar_theme = BarTheme::FollowNotch;
    assert!(state.set_accent_source(AccentSource::Windows));
    assert_eq!(
        fake.accent_calls().last().copied().map(|call| call.4),
        Some(Theme::Ios),
        "an iOS notch passes its resolved bar theme"
    );
    assert!(
        !state.set_material_dynamic(false),
        "iOS ignores dynamic tint"
    );
    state.theme = Theme::Nthing;
    assert!(state.set_material_secondary([0x44, 0x55, 0x66]));
}

#[test]
fn capture_windows_key_toggle_persists_mirrors_and_notifies_writer() {
    let (tx, rx) = std::sync::mpsc::channel();
    let fake = FakeTaskbar::new();
    let writer: Arc<dyn TaskbarWriter> = fake.clone();
    let mut rt = render(SettingsWindowState {
        page: Page::Search,
        settings_tx: Some(tx),
        taskbar: Some(writer),
        ..SettingsWindowState::default()
    });
    assert!(rt.state.capture_windows_key, "capture ships on");
    rt.update(|_state, tx| {
        tx.scroll_into_view("search-capture-toggle");
    });
    rt.frame(0.5);
    let (x, y) = rt.find("search-capture-toggle").expect("capture switch");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(!rt.state.capture_windows_key);
    assert_eq!(fake.capture_calls(), vec![false]);
    assert_eq!(
        rx.try_recv().map(|settings| settings.capture_windows_key),
        Ok(false)
    );
    assert!(rx.try_recv().is_err(), "one write per toggle");
    assert_eq!(
        element(&rt, "settings-row-search-capture").label.as_deref(),
        Some("Capture Windows key and Win+S")
    );
    assert_eq!(element(&rt, "search-capture-toggle").role, "switch");
    assert!(element(&rt, "search-capture-toggle").focusable);
    assert!(has_text(
        &rt,
        "Works while Openotch replaces the Windows taskbar; captures Win, Win+S and Win+Q when on"
    ));
}

#[test]
fn taskbar_dock_tray_and_island_rows_reflect_theme_capability() {
    for (theme, dock, islands, tray) in [
        (Theme::Ios, true, true, true),
        (Theme::Material, true, true, true),
        (Theme::Haze, true, false, true),
        (Theme::Nthing, true, false, true),
    ] {
        let rt = render(SettingsWindowState {
            page: Page::Taskbar,
            theme,
            taskbar_mode: crate::config::BarMode::Takeover,
            takeover_ack: true,
            taskbar_islands: true,
            ..SettingsWindowState::default()
        });
        assert_eq!(
            element(&rt, "taskbar-dock-large").focusable,
            dock,
            "{theme:?}: dock size"
        );
        assert_eq!(
            element(&rt, "taskbar-islands-toggle").focusable,
            islands,
            "{theme:?}: islands"
        );
        assert_eq!(
            element(&rt, "taskbar-tray-toggle").focusable,
            tray,
            "{theme:?}: tray"
        );
    }
    let legacy = render(SettingsWindowState {
        page: Page::Taskbar,
        theme: Theme::Material,
        taskbar_mode: crate::config::BarMode::Takeover,
        takeover_ack: true,
        taskbar_islands: false,
        ..SettingsWindowState::default()
    });
    assert!(
        !element(&legacy, "taskbar-dock-large").focusable,
        "the legacy Material bar keeps its fixed height"
    );
    assert!(!element(&legacy, "taskbar-tray-toggle").focusable);
    assert!(element(&legacy, "taskbar-islands-toggle").focusable);
    assert!(has_text(
        &legacy,
        "Turn on Three floating islands to resize the Material dock plates"
    ));
}

#[test]
fn openpixel_settings_chrome_uses_the_new_tokens() {
    let rt = render(SettingsWindowState::default());
    let rail = element(&rt, "settings-rail");
    assert!(
        (rail.rect[2] - st::RAIL_WIDTH).abs() <= 0.5,
        "rail is 220 pt"
    );
    let header = element(&rt, "settings-header");
    assert!((header.rect[2] - st::RAIL_WIDTH).abs() <= 0.5);
    assert!((header.rect[3] - st::RAIL_HEADER_HEIGHT).abs() <= 0.5);
    let titlebar = element(&rt, "settings-titlebar");
    assert!((titlebar.rect[3] - st::TITLE_BAR_HEIGHT).abs() <= 0.5);
    let close = element(&rt, "settings-close");
    assert!((close.rect[2] - st::CLOSE_BUTTON_SIZE).abs() <= 0.5);
    assert_eq!(close.role, "button");
    assert_eq!(close.label.as_deref(), Some("Close settings"));
    assert!(
        rt.find("settings-version-pill").is_none(),
        "the rail has no version pill"
    );
    assert!(!has_text(&rt, "v0.1.0"), "the app name carries no version");

    let brand = element(&rt, "settings-brand-mark");
    assert!((brand.rect[2] - st::RAIL_BRAND_MARK_SIZE).abs() <= 0.5);
    assert!((brand.rect[3] - st::RAIL_BRAND_MARK_SIZE).abs() <= 0.5);
    assert_eq!(brand.fill, st::BRAND_WHITE, "the rim is flat white");
    assert_eq!(
        element(&rt, "settings-brand-tile").fill,
        st::BRAND_BLACK,
        "the tile is flat black"
    );
    assert_eq!(
        element(&rt, "settings-brand-notch").fill,
        st::BRAND_WHITE,
        "the hanging notch is flat white"
    );
    assert_eq!(
        element(&rt, "settings-brand-camera").fill,
        st::BRAND_BLACK,
        "the camera dot is flat black"
    );
    assert_eq!(
        element(&rt, "settings-brand-ring").border_color,
        Some(st::BRAND_WHITE),
        "the O ring is a white stroke"
    );
    assert_eq!(
        element(&rt, "settings-brand-bar").fill,
        st::BRAND_WHITE,
        "the bar under the O is flat white"
    );

    let page_header = element(&rt, "settings-page-header");
    assert!((page_header.rect[3] - st::PAGE_HEADER_HEIGHT).abs() <= 0.5);
    assert_eq!(
        element(&rt, "settings-page-eyebrow").text.as_deref(),
        Some("SETTINGS")
    );
    assert_eq!(
        element(&rt, "settings-page-title").text.as_deref(),
        Some("General")
    );
    assert_eq!(
        element(&rt, "settings-page-subtitle").text.as_deref(),
        Some("Startup, display and window behaviour.")
    );

    let shell = element(&rt, "settings-search-shell");
    assert!((shell.rect[2] - st::SEARCH_FIELD_WIDTH).abs() <= 0.5);
    assert!((shell.rect[3] - st::SEARCH_HEIGHT).abs() <= 0.5);
    assert_eq!(shell.radius, st::SEARCH_RADIUS);
    assert_eq!(element(&rt, "settings-search").role, "textbox");

    let card = element(&rt, "settings-card-display");
    assert_eq!(card.fill, st::CARD_FILL);
    assert_eq!(card.radius, st::CARD_RADIUS);
    assert_eq!(card.border_color, Some(st::CARD_BORDER));
    let row = element(&rt, "settings-row-display");
    assert!(
        row.rect[3] >= st::ROW_MIN_HEIGHT - 0.5,
        "rows are at least 58 pt high: {:?}",
        row.rect
    );

    let toggle = element(&rt, "startup-toggle");
    assert_eq!(toggle.role, "switch");
    assert!((toggle.rect[2] - st::TOGGLE_WIDTH).abs() <= 0.5);
    assert!((toggle.rect[3] - st::TOGGLE_HEIGHT).abs() <= 0.5);
    assert_eq!(toggle.fill, st::TOGGLE_OFF_FILL);
    let mut rt = rt;
    let (x, y) = rt.find("startup-toggle").expect("startup toggle");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0);
    let toggle = element(&rt, "startup-toggle");
    assert_eq!(
        toggle.fill,
        st::TOGGLE_ON_FILL,
        "the checked switch uses the accent track"
    );
    assert!(rt.state.launch_at_startup);

    let hits = search("taskbar", &SearchIndex::default());
    assert!(
        hits.iter().any(|hit| hit.page == Page::Taskbar),
        "search still filters across the catalog"
    );
}

/// One Extras toggle: element key and the flag it flips.
type ExtrasToggle = (&'static str, fn(&Extras) -> bool);

/// Every enabled Extras toggle key and the flag it flips.
const EXTRAS_TOGGLES: [ExtrasToggle; 8] = [
    ("settings-extras-memory-panel", |extras| extras.memory_panel),
    ("settings-extras-memory-auto-clean", |extras| {
        extras.memory_auto_clean
    }),
    ("settings-extras-storage-cleaner", |extras| {
        extras.storage_cleaner
    }),
    ("settings-extras-shelf-tiles", |extras| extras.shelf_tiles),
    ("settings-extras-clipboard-categories", |extras| {
        extras.clipboard_categories
    }),
    ("settings-extras-wallpaper-picker", |extras| {
        extras.wallpaper_picker
    }),
    ("settings-extras-quick-commands", |extras| {
        extras.quick_commands
    }),
    ("settings-extras-capture-tools", |extras| {
        extras.capture_tools
    }),
];

/// A coming-soon Extras row: element key, label and the flag it never sets.
type ExtrasComingSoon = (&'static str, &'static str, fn(&Extras) -> bool);

/// Extras rows that ship disabled as "coming soon".
const EXTRAS_COMING_SOON: [ExtrasComingSoon; 10] = [
    (
        "settings-extras-clipboard-manager",
        "Clipboard manager shortcut",
        |extras| extras.clipboard_manager,
    ),
    (
        "settings-extras-quick-look",
        "Quick Look previews",
        |extras| extras.quick_look,
    ),
    (
        "settings-extras-live-wallpaper",
        "Live video wallpaper",
        |extras| extras.live_wallpaper,
    ),
    (
        "settings-extras-system-widgets",
        "System widgets",
        |extras| extras.system_widgets,
    ),
    ("settings-extras-weather", "Weather", |extras| {
        extras.weather
    }),
    ("settings-extras-github", "GitHub contributions", |extras| {
        extras.github
    }),
    ("settings-extras-ai-usage", "AI usage monitor", |extras| {
        extras.ai_usage
    }),
    ("settings-extras-media-lyrics", "Media lyrics", |extras| {
        extras.media_lyrics
    }),
    ("settings-extras-todo", "To-do & reminders", |extras| {
        extras.todo
    }),
    ("settings-extras-dock-extras", "Dock extras", |extras| {
        extras.dock_extras
    }),
];

/// Text appended to a coming-soon row's description.
const COMING_SOON_SUFFIX: &str = " \u{2014} coming soon";

#[test]
fn extras_page_renders_every_row_toggle_and_caption() {
    let rt = render(SettingsWindowState {
        page: Page::Extras,
        ..SettingsWindowState::default()
    });
    assert_eq!(
        element(&rt, "settings-page-title").text.as_deref(),
        Some("Extras")
    );
    assert_eq!(
        element(&rt, "settings-page-subtitle").text.as_deref(),
        Some("Optional tools you choose to turn on")
    );
    for caption in [
        "MEMORY & STORAGE",
        "SHELF & CLIPBOARD",
        "WALLPAPER",
        "TOOLS & WIDGETS",
    ] {
        assert!(has_text(&rt, caption), "Extras caption {caption}");
    }
    for (key, label) in [
        ("settings-extras-memory-panel", "Memory panel"),
        ("settings-extras-memory-auto-clean", "Auto-clean RAM"),
        ("settings-extras-storage-cleaner", "Storage cleaner"),
        ("settings-extras-shelf-tiles", "Shelf tile view"),
        (
            "settings-extras-clipboard-categories",
            "Clipboard categories",
        ),
        (
            "settings-extras-clipboard-manager",
            "Clipboard manager shortcut",
        ),
        ("settings-extras-quick-look", "Quick Look previews"),
        ("settings-extras-wallpaper-picker", "Wallpaper picker"),
        ("settings-extras-live-wallpaper", "Live video wallpaper"),
        ("settings-extras-quick-commands", "Quick commands"),
        ("settings-extras-system-widgets", "System widgets"),
        ("settings-extras-weather", "Weather"),
        ("settings-extras-github", "GitHub contributions"),
        ("settings-extras-ai-usage", "AI usage monitor"),
        ("settings-extras-media-lyrics", "Media lyrics"),
        ("settings-extras-todo", "To-do & reminders"),
        (
            "settings-extras-capture-tools",
            "Screenshot & colour picker",
        ),
        ("settings-extras-dock-extras", "Dock extras"),
    ] {
        let control = element(&rt, key);
        let coming_soon = EXTRAS_COMING_SOON.iter().any(|(k, _, _)| *k == key);
        assert_eq!(control.role, "switch", "{key} is a switch");
        assert_eq!(control.label.as_deref(), Some(label), "{key} label");
        assert_eq!(
            control.focusable, !coming_soon,
            "{key} focusability matches enabled vs coming soon"
        );
        assert_eq!(control.fill, st::TOGGLE_OFF_FILL, "{key} starts off");
        if coming_soon {
            assert!(
                (control.opacity - st::DISABLED_OPACITY).abs() < 0.01,
                "{key} is dimmed"
            );
        }
    }
    let coming_soon_texts = rt
        .elements()
        .iter()
        .filter(|element| {
            element
                .text
                .as_deref()
                .is_some_and(|text| text.ends_with(COMING_SOON_SUFFIX))
        })
        .count();
    assert_eq!(
        coming_soon_texts,
        EXTRAS_COMING_SOON.len(),
        "every coming-soon row says so in its description"
    );
    for row in [
        "memory-panel",
        "memory-auto-clean",
        "memory-auto-threshold",
        "storage-cleaner",
        "shelf-tiles",
        "clipboard-categories",
        "clipboard-manager",
        "quick-look",
        "wallpaper-picker",
        "live-wallpaper",
        "quick-commands",
        "system-widgets",
        "weather",
        "weather-city",
        "github",
        "github-user",
        "ai-usage",
        "media-lyrics",
        "todo",
        "capture-tools",
        "dock-extras",
    ] {
        assert!(
            rt.find(&format!("settings-row-{row}")).is_some(),
            "Extras has row {row}"
        );
    }
    for key in [
        "settings-extras-weather-city",
        "settings-extras-github-user",
    ] {
        let input = element(&rt, key);
        assert_eq!(input.role, "textbox", "{key} is a text box");
        assert!(input.focusable, "{key} is focusable");
    }
    assert_eq!(
        element(&rt, "settings-extras-weather-city")
            .label
            .as_deref(),
        Some("Weather city")
    );
    assert_eq!(
        element(&rt, "settings-extras-github-user").label.as_deref(),
        Some("GitHub user")
    );
    assert_eq!(
        element(&rt, "settings-extras-memory-auto-threshold-value")
            .text
            .as_deref(),
        Some("82%")
    );
    assert!(
        rt.find("settings-extras-memory-auto-threshold-decrease")
            .is_some()
    );
    assert!(
        rt.find("settings-extras-memory-auto-threshold-increase")
            .is_some()
    );
    assert!(has_text(&rt, "Show the Memory & storage tab in the notch"));
    assert!(has_text(
        &rt,
        "Play a video behind the desktop (paused when covered) \u{2014} coming soon"
    ));
    assert!(
        SCENES.iter().any(|(name, _)| *name == "settings-extras"),
        "the Extras page has a headless scene baseline"
    );
}

#[test]
fn extras_nav_switches_to_the_extras_page() {
    let rt_state = SettingsWindowState::default();
    let mut rt = render(rt_state);
    let (x, y) = rt.find("settings-nav-extras").expect("extras nav");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    rt.frame(1.0);
    assert_eq!(rt.state.page, Page::Extras);
    assert_eq!(
        element(&rt, "settings-nav-extras").fill,
        st::NAV_SELECTED_FILL
    );
    assert_eq!(
        element(&rt, "settings-nav-marker-extras").fill,
        st::NAV_ACCENT
    );
    assert_eq!(
        element(&rt, "settings-page-title").text.as_deref(),
        Some("Extras")
    );
}

#[test]
fn extras_toggle_presses_flip_each_flag_and_persist_one_snapshot() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut rt = render(SettingsWindowState {
        page: Page::Extras,
        settings_tx: Some(tx),
        ..SettingsWindowState::default()
    });
    for (key, read) in EXTRAS_TOGGLES {
        press(&mut rt, key);
        assert!(read(&rt.state.extras), "{key} flips its flag on");
        let snapshot = rx.try_recv().unwrap_or_else(|_| panic!("{key} persists"));
        assert!(read(&snapshot.extras), "{key} snapshot carries the flag");
        assert!(rx.try_recv().is_err(), "{key} sends one snapshot");
    }
    // The first enabled toggle also flips back off and persists that direction.
    let (first_key, first_read) = EXTRAS_TOGGLES[0];
    press(&mut rt, first_key);
    assert!(
        !first_read(&rt.state.extras),
        "the first toggle flips back off"
    );
    let snapshot = rx.try_recv().expect("the off direction persists");
    assert!(
        !first_read(&snapshot.extras),
        "off snapshot carries the flag"
    );
    assert!(rx.try_recv().is_err(), "the off press sends one snapshot");
}

#[test]
fn extras_coming_soon_rows_are_disabled_off_and_inert() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut rt = render(SettingsWindowState {
        page: Page::Extras,
        settings_tx: Some(tx),
        ..SettingsWindowState::default()
    });
    for (key, title, read) in EXTRAS_COMING_SOON {
        let control = element(&rt, key);
        assert_eq!(control.role, "switch", "{key} keeps its switch role");
        assert_eq!(control.label.as_deref(), Some(title), "{key} label");
        assert!(!control.focusable, "{key} is not focusable");
        assert_eq!(control.fill, st::TOGGLE_OFF_FILL, "{key} stays off");
        assert!(
            (control.opacity - st::DISABLED_OPACITY).abs() < 0.01,
            "{key} is dimmed"
        );
        assert!(
            search_entry_exists("extras", key.trim_start_matches("settings-extras-")),
            "{key} stays in the search index"
        );
        let target = key.to_owned();
        rt.update(move |_state, tx| {
            tx.scroll_into_view(&target);
        });
        rt.frame(0.5);
        if let Some((x, y)) = rt.find(key) {
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(0.5);
        }
        assert!(!read(&rt.state.extras), "{key} cannot turn on");
        assert!(rx.try_recv().is_err(), "{key} never persists a change");
    }

    // A stale file that stored any coming-soon flag on is normalized off at
    // the write boundary and never persisted again.
    let mut state = SettingsWindowState {
        page: Page::Extras,
        ..SettingsWindowState::default()
    };
    let stale = Extras {
        clipboard_manager: true,
        quick_look: true,
        live_wallpaper: true,
        system_widgets: true,
        weather: true,
        github: true,
        ai_usage: true,
        media_lyrics: true,
        todo: true,
        dock_extras: true,
        ..Extras::default()
    };
    assert!(
        !state.set_extras(stale.clone()),
        "normalized flags are unchanged defaults"
    );
    assert!(!state.update_extras(|extras| {
        *extras = stale.clone();
    }));
    for (_, _, read) in EXTRAS_COMING_SOON {
        assert!(!read(&state.extras), "coming-soon flags stay off in state");
        assert!(
            !read(&state.current_settings().extras),
            "coming-soon flags never persist"
        );
    }

    // A state that somehow holds a stale flag on still snapshots it off.
    state.extras.live_wallpaper = true;
    state.extras.ai_usage = true;
    let snapshot = state.current_settings();
    for (_, _, read) in EXTRAS_COMING_SOON {
        assert!(
            !read(&snapshot.extras),
            "a stale coming-soon flag snapshots off"
        );
    }
}

#[test]
fn extras_threshold_clamps_steps_and_persists() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut state = SettingsWindowState {
        page: Page::Extras,
        settings_tx: Some(tx),
        ..SettingsWindowState::default()
    };
    assert_eq!(state.extras.memory_auto_threshold, 82);
    assert!(state.set_memory_auto_threshold(10));
    assert_eq!(state.extras.memory_auto_threshold, 50);
    assert!(state.set_memory_auto_threshold(120));
    assert_eq!(state.extras.memory_auto_threshold, 95);
    assert!(!state.set_memory_auto_threshold(95));
    assert!(state.step_memory_auto_threshold(-1));
    assert_eq!(state.extras.memory_auto_threshold, 94);
    assert!(state.step_memory_auto_threshold(1000));
    assert_eq!(state.extras.memory_auto_threshold, 95);
    assert!(!state.step_memory_auto_threshold(1), "step clamps at 95");
    assert!(state.step_memory_auto_threshold(-1000));
    assert_eq!(state.extras.memory_auto_threshold, 50);
    assert!(!state.step_memory_auto_threshold(-1), "step clamps at 50");
    let written: Settings = rx.try_recv().expect("threshold persists");
    assert_eq!(written.extras.memory_auto_threshold, 50);
    assert!(rx.try_recv().is_ok(), "the sweep persisted each change");
    while rx.try_recv().is_ok() {}

    let mut rt = render(SettingsWindowState {
        page: Page::Extras,
        ..SettingsWindowState::default()
    });
    rt.update(|_state, tx| {
        tx.scroll_into_view("settings-extras-memory-auto-threshold-increase");
    });
    rt.frame(0.5);
    let (x, y) = rt
        .find("settings-extras-memory-auto-threshold-increase")
        .expect("threshold increase");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(rt.state.extras.memory_auto_threshold, 83);
    assert_eq!(
        element(&rt, "settings-extras-memory-auto-threshold-value")
            .text
            .as_deref(),
        Some("83%")
    );
}

#[test]
fn extras_text_fields_sanitize_cap_and_persist_on_commit() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut state = SettingsWindowState {
        page: Page::Extras,
        settings_tx: Some(tx),
        ..SettingsWindowState::default()
    };
    state.set_weather_city_input("  New\nYork\u{0007}  ");
    assert!(state.commit_weather_city());
    assert_eq!(state.extras.weather_city, "NewYork");
    assert_eq!(state.weather_city_input.text, "NewYork");
    let written: Settings = rx.try_recv().expect("city commit persists");
    assert_eq!(written.extras.weather_city, "NewYork");
    assert!(
        !state.commit_weather_city(),
        "an unchanged commit is a no-op"
    );

    state.set_github_user_input("  octo\u{0000}cat  ");
    assert!(state.commit_github_user());
    assert_eq!(state.extras.github_user, "octocat");
    assert_eq!(state.github_user_input.text, "octocat");
    let written: Settings = rx.try_recv().expect("user commit persists");
    assert_eq!(written.extras.github_user, "octocat");
    assert!(rx.try_recv().is_err(), "one snapshot per commit");

    state.set_weather_city_input("c".repeat(80));
    assert!(state.commit_weather_city());
    assert_eq!(state.extras.weather_city.chars().count(), 64);
    assert_eq!(state.weather_city_input.text.chars().count(), 64);

    // A direct set also normalizes the threshold, text and field models.
    let mut direct = SettingsWindowState::default();
    assert!(direct.set_extras(Extras {
        memory_auto_threshold: 5,
        weather_city: String::from("  Berlin\u{0001}  "),
        github_user: String::from("  octo\u{0002}cat  "),
        ..Extras::default()
    }));
    assert_eq!(direct.extras.memory_auto_threshold, 50);
    assert_eq!(direct.extras.weather_city, "Berlin");
    assert_eq!(direct.extras.github_user, "octocat");
    assert_eq!(direct.weather_city_input.text, "Berlin");
    assert_eq!(direct.github_user_input.text, "octocat");
}

#[test]
fn extras_rows_are_searchable_for_every_feature_area() {
    let index = SearchIndex::default();
    for query in [
        "memory",
        "ram",
        "storage",
        "temp",
        "shelf",
        "clipboard",
        "wallpaper",
        "video",
        "commands",
        "widgets",
        "weather",
        "github",
        "ai",
        "lyrics",
        "todo",
        "screenshot",
        "dock",
    ] {
        let hits = search(query, &index);
        assert!(
            hits.iter().any(|hit| hit.page == Page::Extras),
            "{query} must find an Extras row: {hits:?}"
        );
    }
    for (query, row) in [
        ("memory", "memory-panel"),
        ("wallpaper", "wallpaper-picker"),
        ("weather", "weather"),
    ] {
        let hits = search(query, &index);
        assert!(
            hits.iter()
                .any(|hit| hit.page == Page::Extras && hit.row == row),
            "{query} must find Extras/{row}: {hits:?}"
        );
    }
    let entries = super::pages::search_entries();
    let extras: Vec<_> = entries
        .iter()
        .filter(|entry| entry.page == "extras")
        .collect();
    assert_eq!(extras.len(), 21, "every Extras row is indexed");
    assert!(
        extras.iter().any(|entry| entry.row == "github-user"),
        "the GitHub user field is indexed"
    );
    assert!(
        search_entry_exists("extras", "dock-extras"),
        "dock extras is in the static corpus"
    );
    let coming_soon: Vec<_> = search("coming soon", &index)
        .into_iter()
        .filter(|hit| hit.page == Page::Extras)
        .collect();
    assert_eq!(
        coming_soon.len(),
        EXTRAS_COMING_SOON.len(),
        "every coming-soon row is still searchable"
    );
}

/// Recording wallpaper backend: replies are deferred so tests drive both
/// channels without touching the real desktop wallpaper.
#[derive(Clone, Default)]
struct FakeWallpaperBackend {
    inner: Arc<Mutex<FakeWallpaper>>,
}

#[derive(Default)]
struct FakeWallpaper {
    loads: Vec<PathBuf>,
    sets: Vec<(PathBuf, WallpaperFit)>,
    fits: Vec<WallpaperFit>,
    load_replies: Vec<Sender<WallpaperLoadReply>>,
    set_replies: Vec<Sender<WallpaperWriteReply>>,
    fit_replies: Vec<Sender<WallpaperWriteReply>>,
    current: Option<PathBuf>,
    default_folder: Option<PathBuf>,
}

impl FakeWallpaperBackend {
    fn new() -> Self {
        Self::default()
    }

    fn with_current(self, path: Option<&str>) -> Self {
        self.inner.lock().expect("fake wallpaper lock").current = path.map(PathBuf::from);
        self
    }

    fn with_default_folder(self, folder: &str) -> Self {
        self.inner
            .lock()
            .expect("fake wallpaper lock")
            .default_folder = Some(PathBuf::from(folder));
        self
    }

    fn loads(&self) -> Vec<PathBuf> {
        self.inner
            .lock()
            .expect("fake wallpaper lock")
            .loads
            .clone()
    }

    fn sets(&self) -> Vec<(PathBuf, WallpaperFit)> {
        self.inner.lock().expect("fake wallpaper lock").sets.clone()
    }

    fn fits(&self) -> Vec<WallpaperFit> {
        self.inner.lock().expect("fake wallpaper lock").fits.clone()
    }

    fn release_load(&self, result: WallpaperLoadReply) {
        let sender = self
            .inner
            .lock()
            .expect("fake wallpaper lock")
            .load_replies
            .pop()
            .expect("pending load reply");
        let _ = sender.send(result);
    }

    fn release_set(&self, result: WallpaperWriteReply) {
        let sender = self
            .inner
            .lock()
            .expect("fake wallpaper lock")
            .set_replies
            .pop()
            .expect("pending set reply");
        let _ = sender.send(result);
    }

    fn release_fit(&self, result: WallpaperWriteReply) {
        let sender = self
            .inner
            .lock()
            .expect("fake wallpaper lock")
            .fit_replies
            .pop()
            .expect("pending fit reply");
        let _ = sender.send(result);
    }
}

impl WallpaperBackend for FakeWallpaperBackend {
    fn load(&self, folder: PathBuf, reply: Sender<WallpaperLoadReply>) {
        let mut inner = self.inner.lock().expect("fake wallpaper lock");
        inner.loads.push(folder);
        inner.load_replies.push(reply);
    }

    fn set(&self, path: PathBuf, fit: WallpaperFit, reply: Sender<WallpaperWriteReply>) {
        let mut inner = self.inner.lock().expect("fake wallpaper lock");
        inner.sets.push((path, fit));
        inner.set_replies.push(reply);
    }

    fn apply_fit(&self, fit: WallpaperFit, reply: Sender<WallpaperWriteReply>) {
        let mut inner = self.inner.lock().expect("fake wallpaper lock");
        inner.fits.push(fit);
        inner.fit_replies.push(reply);
    }

    fn current(&self) -> Option<PathBuf> {
        self.inner
            .lock()
            .expect("fake wallpaper lock")
            .current
            .clone()
    }

    fn default_folder(&self) -> PathBuf {
        self.inner
            .lock()
            .expect("fake wallpaper lock")
            .default_folder
            .clone()
            .unwrap_or_else(|| PathBuf::from(r"C:\Pictures\Wallpapers"))
    }
}

fn press(rt: &mut Runtime<SettingsWindowState>, key: &str) {
    let target = key.to_owned();
    rt.update(move |_state, tx| {
        tx.scroll_into_view(&target);
    });
    rt.frame(0.5);
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.5);
}

fn fixture_thumbnail() -> Thumbnail {
    Thumbnail {
        width: 2,
        height: 1,
        rgba: vec![10, 20, 30, 255, 40, 50, 60, 255],
    }
}

fn wallpaper_state(fake: &FakeWallpaperBackend) -> SettingsWindowState {
    SettingsWindowState {
        page: Page::Wallpaper,
        extras: Extras {
            wallpaper_picker: true,
            ..Extras::default()
        },
        wallpaper_backend: Some(Arc::new(fake.clone())),
        ..SettingsWindowState::default()
    }
}

#[test]
fn wallpaper_gate_off_hides_nav_and_falls_back_to_extras() {
    let rt = render(SettingsWindowState::default());
    assert!(
        rt.find("settings-nav-wallpaper").is_none(),
        "the gate-off rail omits the Wallpaper row"
    );
    assert_eq!(element(&rt, "settings-nav-extras").role, "tab");

    let mut state = SettingsWindowState::default();
    assert!(state.select_page(Page::Wallpaper));
    assert_eq!(
        state.page,
        Page::Extras,
        "selecting the gated page falls back to Extras"
    );

    let mut gated = SettingsWindowState {
        extras: Extras {
            wallpaper_picker: true,
            ..Extras::default()
        },
        ..SettingsWindowState::default()
    };
    assert!(gated.select_page(Page::Wallpaper));
    assert_eq!(gated.page, Page::Wallpaper);
    assert!(gated.update_extras(|extras| extras.wallpaper_picker = false));
    assert_eq!(
        gated.page,
        Page::Extras,
        "turning the gate off while on Wallpaper falls back to Extras"
    );
}

#[test]
fn wallpaper_gate_on_shows_nav_and_page() {
    let state = SettingsWindowState {
        extras: Extras {
            wallpaper_picker: true,
            ..Extras::default()
        },
        wallpaper_backend: None,
        ..SettingsWindowState::default()
    };
    let mut rt = render(state);
    let nav = element(&rt, "settings-nav-wallpaper");
    assert_eq!(nav.role, "tab");
    assert_eq!(nav.label.as_deref(), Some("Wallpaper"));
    rt.update(|_state, tx| {
        tx.scroll_into_view("settings-nav-wallpaper");
    });
    rt.frame(0.5);
    let (x, y) = rt.find("settings-nav-wallpaper").expect("wallpaper nav");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    rt.frame(1.0);
    assert_eq!(rt.state.page, Page::Wallpaper);
    assert_eq!(
        element(&rt, "settings-page-title").text.as_deref(),
        Some("Wallpaper")
    );
    assert_eq!(
        element(&rt, "settings-page-subtitle").text.as_deref(),
        Some("Choose a desktop wallpaper from your own pictures")
    );
    for key in [
        "settings-row-pictures-folder",
        "settings-wallpaper-folder",
        "settings-wallpaper-refresh",
        "settings-wallpaper-status",
        "settings-row-fit",
        "settings-wallpaper-fit-fill",
        "settings-wallpaper-fit-fit",
        "settings-wallpaper-fit-stretch",
        "settings-wallpaper-fit-center",
        "settings-wallpaper-fit-span",
    ] {
        assert!(rt.find(key).is_some(), "Wallpaper page has {key}");
    }
    let input = element(&rt, "settings-wallpaper-folder");
    assert_eq!(input.role, "textbox");
    assert_eq!(input.label.as_deref(), Some("Pictures folder"));
    assert_eq!(
        element(&rt, "settings-wallpaper-refresh").label.as_deref(),
        Some("Refresh pictures")
    );
}

#[test]
fn wallpaper_default_folder_uses_current_parent_or_windir_fallback() {
    let exe = std::env::current_exe().expect("current exe path");
    let parent = exe.parent().expect("exe parent").to_path_buf();
    assert_eq!(
        super::wallpaper::default_wallpaper_folder(Some(&exe)),
        parent
    );
    let missing = std::env::temp_dir()
        .join(format!("openotch-wallpaper-missing-{}", std::process::id()))
        .join("pic.png");
    let windir =
        std::env::var_os("WINDIR").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    let fallback = windir.join("Web").join("Wallpaper");
    assert_eq!(
        super::wallpaper::default_wallpaper_folder(Some(&missing)),
        fallback
    );
    assert_eq!(super::wallpaper::default_wallpaper_folder(None), fallback);
}

#[test]
fn wallpaper_folder_commit_loads_a_changed_folder_and_refresh_reloads() {
    let fake = FakeWallpaperBackend::new();
    let mut state = wallpaper_state(&fake);
    state.wallpaper_folder_input = TextEdit::new(r"  C:\Pictures\Harbor  ");
    assert!(state.commit_wallpaper_folder());
    assert_eq!(state.wallpaper_folder_input.text, r"C:\Pictures\Harbor");
    assert_eq!(fake.loads(), vec![PathBuf::from(r"C:\Pictures\Harbor")]);
    assert_eq!(
        state.wallpaper_load,
        WallpaperLoad::Loading {
            folder: PathBuf::from(r"C:\Pictures\Harbor")
        }
    );
    assert!(state.wallpaper_load_pending.is_some());
    assert!(
        !state.commit_wallpaper_folder(),
        "the same folder commit is a no-op"
    );
    assert_eq!(fake.loads().len(), 1);

    state.wallpaper_folder_input = TextEdit::new(r"C:\Pictures\Meadow");
    assert!(state.commit_wallpaper_folder());
    assert_eq!(fake.loads().len(), 2);
    assert_eq!(
        state.wallpaper_load,
        WallpaperLoad::Loading {
            folder: PathBuf::from(r"C:\Pictures\Meadow")
        }
    );
    assert!(state.refresh_wallpaper());
    assert_eq!(fake.loads().len(), 3, "Refresh reloads the current folder");
    assert_eq!(fake.loads()[2], PathBuf::from(r"C:\Pictures\Meadow"));
}

#[test]
fn wallpaper_loader_reply_populates_cards_with_thumbnail_and_placeholder() {
    let fake = FakeWallpaperBackend::new()
        .with_default_folder(r"C:\Pictures\Walls")
        .with_current(Some(r"C:\Pictures\Walls\Aurora.png"));
    let state = wallpaper_state(&fake);
    let mut rt = app_render(state);
    assert_eq!(
        fake.loads(),
        vec![PathBuf::from(r"C:\Pictures\Walls")],
        "page entry starts one load"
    );
    assert_eq!(rt.state.wallpaper_folder_input.text, r"C:\Pictures\Walls");
    assert_eq!(
        rt.state.wallpaper_current,
        Some(PathBuf::from(r"C:\Pictures\Walls\Aurora.png"))
    );
    assert_eq!(
        element(&rt, "settings-wallpaper-status").text.as_deref(),
        Some("Loading pictures...")
    );
    rt.frame(1.0);
    assert_eq!(fake.loads().len(), 1, "poll starts the load once only");

    fake.release_load(Ok(vec![
        LoadedWallpaper {
            path: PathBuf::from(r"C:\Pictures\Walls\Aurora.png"),
            name: String::from("Aurora.png"),
            thumbnail: Some(fixture_thumbnail()),
        },
        LoadedWallpaper {
            path: PathBuf::from(r"C:\Pictures\Walls\Broken.jpg"),
            name: String::from("Broken.jpg"),
            thumbnail: None,
        },
    ]));
    rt.frame(1.0);
    assert_eq!(rt.state.wallpaper_cards.len(), 2);
    assert!(rt.state.wallpaper_cards[0].thumbnail.is_some());
    assert!(rt.state.wallpaper_cards[1].thumbnail.is_none());
    assert_eq!(
        rt.state.wallpaper_load,
        WallpaperLoad::Loaded {
            folder: PathBuf::from(r"C:\Pictures\Walls")
        }
    );
    assert_eq!(
        element(&rt, "settings-wallpaper-status").text.as_deref(),
        Some("2 pictures")
    );
    assert!(rt.find("settings-wallpaper-card-0").is_some());
    assert!(rt.find("settings-wallpaper-thumb-0").is_some());
    assert!(rt.find("settings-wallpaper-card-1").is_some());
    assert!(rt.find("settings-wallpaper-placeholder-1").is_some());
    assert_eq!(
        element(&rt, "settings-wallpaper-card-0").border_color,
        Some(tokens::ACCENT_CYAN)
    );
    assert_eq!(
        element(&rt, "settings-wallpaper-card-1").border_color,
        Some(st::CARD_BORDER)
    );

    press(&mut rt, "settings-wallpaper-card-1");
    assert_eq!(
        fake.sets(),
        vec![(
            PathBuf::from(r"C:\Pictures\Walls\Broken.jpg"),
            WallpaperFit::Fill
        )],
        "a decode-failed placeholder card stays selectable for set"
    );
}

#[test]
fn wallpaper_fit_segment_applies_and_card_click_sets_with_selected_fit() {
    let fake = FakeWallpaperBackend::new();
    let folder = PathBuf::from(r"C:\Pictures\Walls");
    let state = SettingsWindowState {
        page: Page::Wallpaper,
        extras: Extras {
            wallpaper_picker: true,
            ..Extras::default()
        },
        wallpaper_backend: Some(Arc::new(fake.clone())),
        wallpaper_folder_input: TextEdit::new(r"C:\Pictures\Walls"),
        wallpaper_load: WallpaperLoad::Loaded {
            folder: folder.clone(),
        },
        wallpaper_cards: vec![
            WallpaperCard {
                path: folder.join("Aurora.png"),
                name: String::from("Aurora.png"),
                thumbnail: None,
            },
            WallpaperCard {
                path: folder.join("Harbor.jpg"),
                name: String::from("Harbor.jpg"),
                thumbnail: None,
            },
        ],
        ..SettingsWindowState::default()
    };
    let mut rt = app_render(state);
    assert_eq!(rt.state.wallpaper_fit, WallpaperFit::Fill);
    assert!(
        fake.loads().is_empty(),
        "a loaded page starts no further loader"
    );

    press(&mut rt, "settings-wallpaper-fit-stretch");
    assert_eq!(rt.state.wallpaper_fit, WallpaperFit::Stretch);
    assert_eq!(fake.fits(), vec![WallpaperFit::Stretch]);
    assert!(rt.state.wallpaper_fit_pending.is_some());
    assert_eq!(
        element(&rt, "settings-wallpaper-fit-stretch").fill,
        st::SEGMENTED_SELECTED_FILL
    );
    assert_eq!(
        element(&rt, "settings-wallpaper-fit-fill").fill,
        tokens::TRANSPARENT
    );
    fake.release_fit(Ok(()));
    rt.frame(1.0);
    assert!(rt.state.wallpaper_fit_pending.is_none());
    assert!(rt.state.wallpaper_notice.is_none());

    press(&mut rt, "settings-wallpaper-card-1");
    assert_eq!(
        fake.sets(),
        vec![(folder.join("Harbor.jpg"), WallpaperFit::Stretch)]
    );
    assert!(rt.state.wallpaper_set_pending.is_some());
    press(&mut rt, "settings-wallpaper-card-0");
    assert_eq!(
        fake.sets().len(),
        1,
        "a pending set ignores another card click"
    );
    fake.release_set(Ok(()));
    rt.frame(1.0);
    assert_eq!(rt.state.wallpaper_current, Some(folder.join("Harbor.jpg")));
    assert_eq!(rt.state.wallpaper_notice, Some(WallpaperNotice::Set));
    assert!(rt.state.wallpaper_set_pending.is_none());
    assert_eq!(
        element(&rt, "settings-wallpaper-notice").text.as_deref(),
        Some("Wallpaper set")
    );
    assert_eq!(
        element(&rt, "settings-wallpaper-card-1").border_color,
        Some(tokens::ACCENT_CYAN)
    );
    assert_eq!(
        element(&rt, "settings-wallpaper-card-0").border_color,
        Some(st::CARD_BORDER)
    );
}

#[test]
fn wallpaper_set_and_fit_failures_show_the_typed_error_notice() {
    let fake = FakeWallpaperBackend::new();
    let folder = PathBuf::from(r"C:\Pictures\Walls");
    let state = SettingsWindowState {
        page: Page::Wallpaper,
        extras: Extras {
            wallpaper_picker: true,
            ..Extras::default()
        },
        wallpaper_backend: Some(Arc::new(fake.clone())),
        wallpaper_folder_input: TextEdit::new(r"C:\Pictures\Walls"),
        wallpaper_load: WallpaperLoad::Loaded {
            folder: folder.clone(),
        },
        wallpaper_cards: vec![WallpaperCard {
            path: folder.join("Aurora.png"),
            name: String::from("Aurora.png"),
            thumbnail: None,
        }],
        ..SettingsWindowState::default()
    };
    let mut rt = app_render(state);
    press(&mut rt, "settings-wallpaper-card-0");
    let failure = WallpaperError::Io {
        path: folder.join("Aurora.png"),
        message: String::from("access denied"),
    };
    let failure_text = failure.to_string();
    fake.release_set(Err(failure));
    rt.frame(1.0);
    assert_eq!(
        rt.state.wallpaper_notice,
        Some(WallpaperNotice::Error(failure_text.clone()))
    );
    assert!(rt.state.wallpaper_current.is_none());
    assert!(has_text(&rt, &failure_text));
    assert_eq!(
        element(&rt, "settings-wallpaper-notice").text.as_deref(),
        Some(failure_text.as_str())
    );

    press(&mut rt, "settings-wallpaper-fit-center");
    assert_eq!(rt.state.wallpaper_fit, WallpaperFit::Center);
    let fit_error = WallpaperError::Registry {
        call: "RegSetValueExW",
        code: 5,
    };
    let fit_text = fit_error.to_string();
    fake.release_fit(Err(fit_error));
    rt.frame(1.0);
    assert_eq!(
        rt.state.wallpaper_notice,
        Some(WallpaperNotice::Error(fit_text.clone()))
    );
    assert_eq!(
        element(&rt, "settings-wallpaper-notice").text.as_deref(),
        Some(fit_text.as_str())
    );
}

#[test]
fn wallpaper_loading_empty_failed_and_notice_states_render() {
    let base = || SettingsWindowState {
        page: Page::Wallpaper,
        extras: Extras {
            wallpaper_picker: true,
            ..Extras::default()
        },
        wallpaper_backend: None,
        ..SettingsWindowState::default()
    };

    let mut loading = base();
    loading.wallpaper_load = WallpaperLoad::Loading {
        folder: PathBuf::from(r"C:\Pictures\Walls"),
    };
    let rt = render(loading);
    assert_eq!(
        element(&rt, "settings-wallpaper-status").text.as_deref(),
        Some("Loading pictures...")
    );
    assert!(rt.find("settings-wallpaper-folder").is_some());
    assert!(rt.find("settings-wallpaper-refresh").is_some());

    let mut empty = base();
    empty.wallpaper_load = WallpaperLoad::Empty {
        folder: PathBuf::from(r"C:\Pictures\Walls"),
    };
    let rt = render(empty);
    assert_eq!(
        element(&rt, "settings-wallpaper-status").text.as_deref(),
        Some("No pictures in this folder")
    );
    assert!(
        rt.find("settings-wallpaper-grid").is_none(),
        "an empty folder shows no grid"
    );

    let mut failed = base();
    let reason = WallpaperError::Io {
        path: PathBuf::from(r"C:\Pictures\Missing"),
        message: String::from("the system cannot find the file specified"),
    }
    .to_string();
    failed.wallpaper_load = WallpaperLoad::Failed {
        folder: PathBuf::from(r"C:\Pictures\Missing"),
        reason: reason.clone(),
    };
    let rt = render(failed);
    assert_eq!(
        element(&rt, "settings-wallpaper-status").text.as_deref(),
        Some(reason.as_str())
    );

    let mut loaded = base();
    loaded.wallpaper_load = WallpaperLoad::Loaded {
        folder: PathBuf::from(r"C:\Pictures\Walls"),
    };
    loaded.wallpaper_cards = vec![WallpaperCard {
        path: PathBuf::from(r"C:\Pictures\Walls\One.png"),
        name: String::from("One.png"),
        thumbnail: None,
    }];
    loaded.wallpaper_notice = Some(WallpaperNotice::Set);
    let rt = render(loaded);
    assert_eq!(
        element(&rt, "settings-wallpaper-status").text.as_deref(),
        Some("1 picture")
    );
    assert_eq!(
        element(&rt, "settings-wallpaper-notice").text.as_deref(),
        Some("Wallpaper set")
    );
    assert!(rt.find("settings-wallpaper-placeholder-0").is_some());

    let mut error_notice = base();
    error_notice.wallpaper_notice = Some(WallpaperNotice::Error(
        WallpaperError::Unavailable.to_string(),
    ));
    let rt = render(error_notice);
    assert_eq!(
        element(&rt, "settings-wallpaper-notice").text.as_deref(),
        Some("wallpaper is only available on Windows")
    );

    let mut unavailable = base();
    assert!(unavailable.choose_wallpaper(PathBuf::from(r"C:\Pictures\Walls\One.png")));
    assert_eq!(
        unavailable.wallpaper_notice,
        Some(WallpaperNotice::Error(
            WallpaperError::Unavailable.to_string()
        ))
    );
}

#[test]
fn wallpaper_scene_registers_fixture_cards_and_notice() {
    let names: Vec<&str> = SCENES.iter().map(|(name, _)| *name).collect();
    assert!(names.contains(&"settings-wallpaper"));
    let mut state = SettingsWindowState::default();
    for (name, scene) in SCENES {
        if *name == "settings-wallpaper" {
            scene(&mut state);
        }
    }
    assert_eq!(state.page, Page::Wallpaper);
    assert!(state.extras.wallpaper_picker);
    assert_eq!(state.wallpaper_cards.len(), 6);
    let rt = render(state);
    assert_eq!(
        element(&rt, "settings-page-title").text.as_deref(),
        Some("Wallpaper")
    );
    assert_eq!(
        element(&rt, "settings-page-subtitle").text.as_deref(),
        Some("Choose a desktop wallpaper from your own pictures")
    );
    assert!(rt.find("settings-nav-wallpaper").is_some());
    for index in 0..6 {
        assert!(
            rt.find(&format!("settings-wallpaper-card-{index}"))
                .is_some(),
            "scene card {index}"
        );
    }
    assert!(rt.find("settings-wallpaper-thumb-0").is_some());
    assert_eq!(
        element(&rt, "settings-wallpaper-status").text.as_deref(),
        Some("6 pictures")
    );
    assert_eq!(
        element(&rt, "settings-wallpaper-notice").text.as_deref(),
        Some("Wallpaper set")
    );
    assert_eq!(
        element(&rt, "settings-wallpaper-card-0").border_color,
        Some(tokens::ACCENT_CYAN)
    );
    assert_eq!(
        element(&rt, "settings-wallpaper-fit-fill").fill,
        st::SEGMENTED_SELECTED_FILL
    );
}
