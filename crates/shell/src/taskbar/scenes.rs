//! Deterministic headless scenes for the bar themes.
//!
//! Every scene paints the same fixture roster, the fixed `9:41` clock and a
//! fixed date, so a snapshot is stable across runs. The scenes place the bar
//! `BAR_BOTTOM_MARGIN` above the bottom edge inside the full-display headless
//! window; the live overlay gets that margin from `OverlayPlacement::Edge`.

use openotch_ui::rune::AppSpec;
use openotch_ui::theme::Theme;
use openotch_ui::tokens;

use super::flyout::{FlyoutKind, FlyoutState};
use super::model::{BarApps, BarTray, MenuState};
use super::state::State;
use super::{BarMode, BarState, DockSize, StartPage, TaskbarLayout, view};

/// The bar application specification, including every snapshot scene.
#[must_use]
pub fn app_spec() -> AppSpec<BarState> {
    AppSpec {
        scenes: &[
            ("taskbar-off", off_scene),
            ("taskbar-replace", replace_scene),
            ("taskbar-replace-split", replace_split_scene),
            ("taskbar-replace-unconfirmed", replace_unconfirmed_scene),
            ("taskbar-ios", |state| dock_scene(state, DockScene::Rest)),
            ("taskbar-ios-magnify", |state| {
                dock_scene(state, DockScene::HoverPeak)
            }),
            ("taskbar-ios-hover-edge", |state| {
                dock_scene(state, DockScene::HoverEdge)
            }),
            ("taskbar-ios-peek", |state| {
                dock_scene(state, DockScene::Peek)
            }),
            ("taskbar-ios-revealed", |state| {
                dock_scene(state, DockScene::Revealed)
            }),
            ("taskbar-ios-running", |state| {
                dock_scene(state, DockScene::Running)
            }),
            ("taskbar-ios-multi-window", |state| {
                dock_scene(state, DockScene::MultiWindow)
            }),
            ("taskbar-ios-minimized", |state| {
                dock_scene(state, DockScene::Minimized)
            }),
            ("taskbar-ios-launch", |state| {
                dock_scene(state, DockScene::Launch)
            }),
            ("taskbar-ios-small", |state| {
                dock_scene(state, DockScene::Small)
            }),
            ("taskbar-ios-large", |state| {
                dock_scene(state, DockScene::Large)
            }),
            ("taskbar-ios-tray", |state| {
                dock_scene(state, DockScene::Tray)
            }),
            ("taskbar-material", |state| scene(state, Theme::Material)),
            ("taskbar-haze", |state| scene(state, Theme::Haze)),
            ("taskbar-nothing", |state| scene(state, Theme::Nthing)),
            ("taskbar-overflow", overflow_scene),
        ],
        ..AppSpec::new(
            "Openotch Bar",
            (
                tokens::BAR_WIDTH,
                tokens::BAR_MAX_HEIGHT + tokens::BAR_THEME_BOTTOM_MARGIN,
            ),
            BarState::default,
            view,
        )
    }
}

/// The three-island application specification, with its own taller canvas so
/// the panels above the islands are inside the snapshot.
#[must_use]
pub fn island_app_spec() -> AppSpec<BarState> {
    AppSpec {
        scenes: &[
            ("taskbar-islands", |state| {
                islands_scene(state, IslandsScene::Rest)
            }),
            ("taskbar-islands-start", |state| {
                islands_scene(state, IslandsScene::Start)
            }),
            ("taskbar-islands-search", |state| {
                islands_scene(state, IslandsScene::Search)
            }),
            ("taskbar-islands-control", |state| {
                islands_scene(state, IslandsScene::Control)
            }),
            ("taskbar-islands-notifications", |state| {
                islands_scene(state, IslandsScene::Notifications)
            }),
            ("taskbar-islands-calendar", |state| {
                islands_scene(state, IslandsScene::Calendar)
            }),
            ("taskbar-islands-preview", |state| {
                islands_scene(state, IslandsScene::Preview)
            }),
            ("taskbar-islands-menu", |state| {
                islands_scene(state, IslandsScene::Menu)
            }),
            ("taskbar-islands-secondary", |state| {
                islands_scene(state, IslandsScene::Secondary)
            }),
            ("taskbar-islands-peek", |state| {
                islands_scene(state, IslandsScene::Peek)
            }),
            ("taskbar-islands-overflow", |state| {
                islands_scene(state, IslandsScene::Overflow)
            }),
        ],
        ..AppSpec::new(
            "Openotch Islands",
            (tokens::BAR_WIDTH, tokens::BAR_ISLAND_WINDOW_HEIGHT),
            BarState::default,
            view,
        )
    }
}

/// The island states that change the fixture, panel or pointer.
#[derive(Clone, Copy)]
enum IslandsScene {
    Rest,
    Start,
    Search,
    Control,
    Notifications,
    Calendar,
    Preview,
    Menu,
    Secondary,
    Peek,
    Overflow,
}

/// One deterministic three-island scene.
fn islands_scene(state: &mut BarState, kind: IslandsScene) {
    scene(state, Theme::Ios);
    state.islands = true;
    state.edge_inset = tokens::BAR_ISLAND_MARGIN;
    state.taskbar_tray = false;
    let frame = super::islands::frame(state);
    match kind {
        IslandsScene::Rest => {}
        IslandsScene::Start => {
            state.flyout = FlyoutState::open(FlyoutKind::Start, frame.left);
        }
        IslandsScene::Search => {
            state.set_search_text("note");
            state.flyout = FlyoutState::open(FlyoutKind::Spotlight, frame.left);
        }
        IslandsScene::Control => {
            state.flyout = FlyoutState::open(FlyoutKind::QuickSettings, frame.right);
        }
        IslandsScene::Notifications => {
            state.flyout = FlyoutState::open(FlyoutKind::Notifications, frame.right);
        }
        IslandsScene::Calendar => {
            state.flyout = FlyoutState::open(FlyoutKind::Calendar, frame.right);
        }
        IslandsScene::Preview => {
            // Hover and point at the same slot: the second app's window is
            // minimized, so the preview proves the suffix and the magnify label
            // names the app under the peak.
            let visible = state.apps.ordered();
            let slot = 1.min(visible.len().saturating_sub(1));
            state.hovered = visible.get(slot).copied();
            state.pointer_x = Some(super::islands::middle_slot_pointer(slot, visible.len()));
        }
        IslandsScene::Menu => {
            // Anchor the menu on the slot of the app it belongs to, not on the
            // island's centre: the fixture's first app is File Explorer, which
            // sits two slots into the visible order.
            let visible = state.apps.ordered();
            let index = 0;
            if let Some(app) = state.apps.snapshot.apps.get(index) {
                let slot = visible
                    .iter()
                    .position(|&candidate| candidate == index)
                    .unwrap_or(0);
                state.menu = Some(MenuState {
                    x: super::islands::middle_slot_center(frame.middle, slot, visible.len()),
                    y: frame.middle.y,
                    app: Some(app.id.clone()),
                });
            }
        }
        IslandsScene::Secondary => {
            state.is_primary = false;
        }
        IslandsScene::Peek => {
            state.auto_hide = true;
            state.visibility = State::Peek;
        }
        IslandsScene::Overflow => {
            state.apps = BarApps::fixture_overflow();
            let frame = super::islands::frame(state);
            state.flyout = FlyoutState::open(FlyoutKind::Overflow, frame.middle);
        }
    }
}

/// Configure one deterministic bar scene.
fn scene(state: &mut BarState, theme: Theme) {
    state.theme = theme;
    state.mode = BarMode::Takeover;
    state.layout = TaskbarLayout::Centered;
    state.dock_size = DockSize::Medium;
    state.taskbar_tray = false;
    state.visibility = State::Shown;
    state.auto_hide = false;
    state.accent = match theme {
        Theme::Nthing => tokens::NOTHING_ACCENT,
        Theme::Haze => tokens::HAZE_ACCENT,
        Theme::Material => tokens::MATERIAL_SECONDARY,
        Theme::Ios => tokens::ACCENT_CYAN,
    };
    state.apps = BarApps::fixture();
    state.tray = BarTray::fixture();
    state.menu = None;
    state.flyout = FlyoutState::None;
    state.edge_inset = theme_bottom_margin(theme);
    state.clock_label = String::from("9:41");
    state.clock_ampm = String::from("9:41 AM");
    state.date_label = String::from("Sunday, December 6");
    state.clock_hhmm = u16::MAX;
    state.hovered = None;
    state.pointer_x = None;
    state.dock_bounce = None;
    state.notice = None;
    state.start_page = StartPage::Home;
    state.start_focus = None;
    state.set_search_text("");
}

/// The dock states that need a different fixture, size or pointer.
#[derive(Clone, Copy)]
enum DockScene {
    Rest,
    HoverPeak,
    HoverEdge,
    Peek,
    Revealed,
    Running,
    MultiWindow,
    Minimized,
    Launch,
    Small,
    Large,
    Tray,
}

/// One deterministic iOS dock scene.
fn dock_scene(state: &mut BarState, kind: DockScene) {
    scene(state, Theme::Ios);
    let tile = state.dock_size.tile();
    let pitch = tile + tile * tokens::BAR_DOCK_GAP_FACTOR;
    match kind {
        DockScene::Rest => {}
        DockScene::HoverPeak => {
            // Point at the painted centre of the second tile so the hover label
            // is deterministic under the same warped layout the view paints.
            let metrics = super::view::dock_metrics(state);
            state.pointer_x = Some(
                super::geometry::dock_overflow_margin(&metrics)
                    + metrics.side_pad
                    + super::geometry::dock_painted_center(
                        &metrics,
                        pitch,
                        tile,
                        pitch + tile / 2.0,
                    ),
            );
        }
        DockScene::HoverEdge => {
            // The content's left edge, not the widened dock's outer margin.
            let metrics = super::view::dock_metrics(state);
            state.pointer_x =
                Some(super::geometry::dock_overflow_margin(&metrics) + metrics.side_pad);
        }
        DockScene::Peek => {
            // The auto-hidden resting state: the dock has slid below the edge
            // and only the bottom trigger is left.
            state.auto_hide = true;
            state.visibility = State::Peek;
        }
        DockScene::Revealed => {
            // The same auto-hide setting after the bottom-edge trigger brings
            // the dock back.
            state.auto_hide = true;
            state.visibility = State::Shown;
        }
        DockScene::Running => {
            for app in &mut state.apps.snapshot.apps {
                app.running = true;
                app.foreground = false;
            }
        }
        DockScene::MultiWindow => {
            if let Some(app) = state.apps.snapshot.apps.get_mut(1) {
                app.windows.push(openotch_platform::taskbar::AppWindow {
                    hwnd: 108,
                    title: String::from("Second Notepad"),
                    monitor: String::from("\\\\.\\display1"),
                    minimized: false,
                });
            }
        }
        DockScene::Minimized => {
            for app in &mut state.apps.snapshot.apps {
                for window in &mut app.windows {
                    window.minimized = true;
                }
            }
        }
        DockScene::Launch => {
            state.dock_bounce = Some((1, 0.5));
        }
        DockScene::Small => {
            state.dock_size = DockSize::Small;
        }
        DockScene::Large => {
            state.dock_size = DockSize::Large;
        }
        DockScene::Tray => {
            state.taskbar_tray = true;
        }
    }
}

/// The bottom margin a theme leaves below its body.
fn theme_bottom_margin(theme: Theme) -> f32 {
    match theme {
        // The dock is flush to the physical bottom edge.
        Theme::Ios => 0.0,
        Theme::Nthing => tokens::BAR_THEME_BOTTOM_MARGIN,
        Theme::Material | Theme::Haze => tokens::BAR_BOTTOM_MARGIN,
    }
}

/// The off scene: no surface, no workers, zero frames.
fn off_scene(state: &mut BarState) {
    state.visibility = State::Off;
    state.mode = BarMode::Off;
}

/// The Windows-baseline replacement scene: the default enabled mode.
fn replace_scene(state: &mut BarState) {
    scene(state, Theme::Material);
}

/// The replacement split scene: controls leading, apps centred, tray right.
fn replace_split_scene(state: &mut BarState) {
    scene(state, Theme::Material);
    state.layout = TaskbarLayout::Split;
}

/// The unconfirmed replacement scene: no hidden native bar without the gate.
fn replace_unconfirmed_scene(state: &mut BarState) {
    scene(state, Theme::Material);
    state.notice = Some(String::from(
        "Confirm replacing the Windows taskbar; the watchdog restores it if Openotch stops",
    ));
}

/// The overflow scene: more apps than the bar can draw, with the second-row
/// flyout open so a snapshot proves the `...` affordance.
fn overflow_scene(state: &mut BarState) {
    scene(state, Theme::Material);
    state.apps = BarApps::fixture_overflow();
    let bar = state.tokens().bar();
    let frame = super::view::frame(state, &bar);
    state.flyout = FlyoutState::Overflow {
        anchor: frame.overflow.unwrap_or(frame.apps),
    };
}
