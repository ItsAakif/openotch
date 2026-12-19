//! Deterministic hover-preview fixtures for the headless bar scenes.
//!
//! Each scene builds its cards from non-live platform `PreviewWindow`
//! fixtures, mirrors the same titles and minimized flags onto the hovered
//! app's `AppWindow` list so the bar proxy and the overlay presentation
//! resolve one card list, and writes the matching pure `PreviewState::Shown`.
//! No host, worker, timer or native call runs here.

use openotch_platform::preview::{PreviewFallback, PreviewWindow};
use openotch_platform::taskbar::{AppId, AppWindow};
use openotch_ui::theme::Theme;
use openotch_ui::tokens;

use super::super::BarState;
use super::super::geometry::{Rect, dock_overflow_margin, dock_painted_center};
use super::super::preview::{
    self, PreviewHoverTarget, PreviewPointer, PreviewState, PreviewWindows, SCALE_DEFAULT_PERCENT,
};
use super::super::view;

/// Snapshot index of File Explorer in the shared fixture roster.
const EXPLORER: usize = 0;
/// Snapshot index of Notepad in the shared fixture roster.
const NOTEPAD: usize = 1;
/// Snapshot index of Media Player in the shared fixture roster.
const MEDIA_PLAYER: usize = 3;
/// Fixture window ids start here so they never collide with fixture hwnds.
const WINDOW_ID_BASE: i64 = 900;
/// Total synthetic windows in the multi-window overflow fixture.
const MANY_WINDOWS: usize = 26;

/// One synthetic card: title and minimized flag.
type Card = (String, bool);

fn card(title: &str, minimized: bool) -> Card {
    (title.to_owned(), minimized)
}

fn cards(spec: &[(&str, bool)]) -> Vec<Card> {
    spec.iter()
        .map(|&(title, minimized)| card(title, minimized))
        .collect()
}

/// Activate hover and return the app's id for the shared fixture app.
fn hover_app(state: &mut BarState, app_index: usize) -> Option<AppId> {
    let app = state.apps.snapshot.apps.get(app_index)?;
    state.hovered = Some(app_index);
    Some(app.id.clone())
}

/// Mirror `cards` into one app and show its preview as ready.
///
/// The proxy view reads the app's `AppWindow`s while `presentation_for`
/// reads the `PreviewWindow` fixtures; both lists carry the same titles,
/// ids and minimized flags. Returns `false` when the app is missing or the
/// list is empty.
fn show_ready(state: &mut BarState, app_index: usize, cards: &[Card], overflow: usize) -> bool {
    if cards.is_empty() {
        return false;
    }
    let Some(app_id) = hover_app(state, app_index) else {
        return false;
    };
    let all_windows: Vec<PreviewWindow> = cards
        .iter()
        .enumerate()
        .map(|(index, (title, minimized))| {
            let mut window = PreviewWindow::fixture(
                app_id.clone(),
                WINDOW_ID_BASE + index as i64,
                title.as_str(),
            );
            window.minimized = *minimized;
            if *minimized {
                window.fallback = PreviewFallback::Icon;
            }
            window
        })
        .collect();
    // Mirror every window so the bar proxy derives the same 18-card split and
    // overflow count the preview presentation reports.
    if let Some(app) = state.apps.snapshot.apps.get_mut(app_index) {
        app.windows = all_windows
            .iter()
            .enumerate()
            .map(|(index, window)| AppWindow {
                hwnd: WINDOW_ID_BASE + index as i64,
                title: window.title.clone(),
                monitor: String::from(r"\\.\display1"),
                minimized: window.minimized,
            })
            .collect();
    }
    let visible = all_windows.len().min(preview::MAX_VISIBLE_CARDS);
    let extra_overflow = all_windows.len().saturating_sub(visible);
    let mut windows = all_windows;
    windows.truncate(visible);
    state.preview_state = PreviewState::Shown {
        app: app_id.clone(),
        windows: PreviewWindows::Ready {
            windows,
            overflow: overflow.saturating_add(extra_overflow),
        },
        pointer: PreviewPointer::Icon,
        hover_target: Some(app_id.clone()),
        scale_percent: SCALE_DEFAULT_PERCENT,
    };
    anchor_hover(state, app_index, app_id);
    true
}

/// Show one preview status (loading, empty or unavailable) for an app.
fn show_status(state: &mut BarState, app_index: usize, windows: PreviewWindows) -> bool {
    let Some(app_id) = hover_app(state, app_index) else {
        return false;
    };
    state.preview_state = PreviewState::Shown {
        app: app_id.clone(),
        windows,
        pointer: PreviewPointer::Icon,
        hover_target: Some(app_id.clone()),
        scale_percent: SCALE_DEFAULT_PERCENT,
    };
    anchor_hover(state, app_index, app_id);
    true
}

/// Place the theme's hover pointer and record the presentation anchor.
fn anchor_hover(state: &mut BarState, app_index: usize, app_id: AppId) {
    place_pointer(state, app_index);
    if let Some(rect) = target_rect(state, app_index) {
        state.preview_hover = Some(PreviewHoverTarget { app: app_id, rect });
    }
}

/// Point the theme at the hovered slot so the preview anchors on it.
fn place_pointer(state: &mut BarState, app_index: usize) {
    if state.theme == Theme::Nthing {
        return;
    }
    if state.islands || state.theme == Theme::Haze {
        let visible = state.apps.ordered();
        if let Some(slot) = visible.iter().position(|&candidate| candidate == app_index) {
            state.pointer_x = Some(super::super::islands::middle_slot_pointer(
                state,
                slot,
                visible.len(),
            ));
        }
        return;
    }
    if state.theme == Theme::Ios {
        // The legacy dock fixture hovers Media Player, the second pinned
        // tile, so the measured HoverPeak pointer formula places the peak and
        // label on the hovered app.
        let tile = state.dock_size.tile();
        let pitch = tile + tile * tokens::BAR_DOCK_GAP_FACTOR;
        let metrics = view::dock_metrics(state);
        state.pointer_x = Some(
            dock_overflow_margin(&metrics)
                + metrics.side_pad
                + dock_painted_center(&metrics, pitch, tile, pitch + tile / 2.0),
        );
    }
}

/// The display-local target rectangle for the hovered app in its theme.
fn target_rect(state: &BarState, app_index: usize) -> Option<Rect> {
    let bar = state.tokens().bar();
    if state.theme == Theme::Nthing {
        return view::nothing::app_plate_rect(state, &bar, app_index);
    }
    if state.islands || state.theme == Theme::Haze {
        let frame = super::super::islands::frame(state);
        let visible = state.apps.ordered();
        return super::super::islands::preview_target_rect(
            state,
            frame.middle,
            app_index,
            visible.len(),
        );
    }
    view::legacy_preview_rect(state, &bar)
}

/// One island-theme hover preview: single, multi-card and minimized slots.
pub(super) fn islands_preview(state: &mut BarState, theme: Theme) {
    match theme {
        Theme::Haze => {
            // A single card proves the one-card Haze sheet and caret.
            let _ = show_ready(state, NOTEPAD, &cards(&[("Untitled - Notepad", false)]), 0);
        }
        Theme::Material => {
            let _ = show_ready(
                state,
                EXPLORER,
                &cards(&[
                    ("Projects", false),
                    ("Quarterly budget - Spreadsheet", false),
                    ("Downloads", true),
                    ("Meeting notes", false),
                ]),
                0,
            );
        }
        Theme::Ios | Theme::Nthing => {
            let _ = show_ready(
                state,
                EXPLORER,
                &cards(&[
                    ("Projects", false),
                    ("Quarterly budget - Spreadsheet", false),
                    ("Downloads", true),
                ]),
                0,
            );
        }
    }
}

/// The Nothing capsule preview: a multi-card grid with a minimized slot.
pub(super) fn nothing_preview(state: &mut BarState) {
    let _ = show_ready(
        state,
        EXPLORER,
        &cards(&[
            ("Projects", false),
            ("Downloads", true),
            ("Quarterly budget - Spreadsheet", false),
        ]),
        0,
    );
}

/// The legacy Material bar preview: three cards with a minimized slot.
pub(super) fn material_legacy(state: &mut BarState) {
    let _ = show_ready(
        state,
        EXPLORER,
        &cards(&[
            ("Projects", false),
            ("Quarterly budget - Spreadsheet", false),
            ("Downloads", true),
        ]),
        0,
    );
}

/// The legacy iOS dock preview above the hovered Media Player tile.
pub(super) fn ios_legacy(state: &mut BarState) {
    let _ = show_ready(
        state,
        MEDIA_PLAYER,
        &cards(&[
            ("Now playing", false),
            ("Play queue", false),
            ("Saved mix", true),
        ]),
        0,
    );
}

/// The 6x3 overflow preview: 18 shown cards plus "+8 more".
///
/// The logical canvas at 150% is 1280 DIP wide so the full 6-column grid fits;
/// the 100% 960 DIP canvas is narrower than the 1232 DIP popup.
pub(super) fn islands_many(state: &mut BarState) {
    let list: Vec<Card> = (1..=MANY_WINDOWS)
        .map(|number| {
            let title = match number {
                1 => String::from("Project plan"),
                2 => String::from("Quarterly budget - Spreadsheet"),
                3 => String::from("Detailed planning review notes"),
                _ => format!("Project window {number:02}"),
            };
            (title, number == 5 || number == 7 || number == 14)
        })
        .collect();
    let _ = show_ready(state, EXPLORER, &list, 0);
}

/// The unavailable preview status copy in the iOS island popup.
pub(super) fn islands_unavailable(state: &mut BarState) {
    let _ = show_status(
        state,
        EXPLORER,
        PreviewWindows::Unavailable {
            reason: String::from("The preview host did not answer"),
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use openotch_ui::rune::{App, Env, Runtime};
    use openotch_ui::theme::PreviewSkinKind;

    use crate::taskbar::preview::{self as pure_preview, PreviewStatus, platform_skin};
    use crate::taskbar::scenes::{
        BarSceneClass, app_spec, island_app_spec, nthing_app_spec, scene_class,
    };

    fn find_scene(name: &str) -> fn(&mut BarState) {
        for spec in [app_spec(), island_app_spec(), nthing_app_spec()] {
            if let Some((_, build)) = spec.scenes.iter().find(|(candidate, _)| *candidate == name) {
                return *build;
            }
        }
        panic!("missing scene {name}");
    }

    fn build(name: &str, width: f32, height: f32) -> BarState {
        let mut state = BarState {
            bar_width: width,
            bar_height: height,
            ..BarState::default()
        };
        find_scene(name)(&mut state);
        state
    }

    fn render(name: &str, width: f32, height: f32) -> Runtime<BarState> {
        let state = build(name, width, height);
        let spec = match scene_class(name) {
            BarSceneClass::Legacy => app_spec(),
            BarSceneClass::Islands => island_app_spec(),
            BarSceneClass::Nothing => nthing_app_spec(),
        };
        let mut rt = App::new(spec)
            .init(move || state.clone())
            .headless_runtime((width, height), Env::new(true, 1.0));
        rt.frame(0.0);
        rt
    }

    #[test]
    fn preview_scenes_build_deterministic_card_fixtures() {
        let cases = [
            (
                "taskbar-islands-preview",
                Theme::Ios,
                PreviewSkinKind::Ios,
                3,
                0,
            ),
            (
                "taskbar-material-islands-preview",
                Theme::Material,
                PreviewSkinKind::Material,
                4,
                0,
            ),
            (
                "taskbar-haze-islands-preview",
                Theme::Haze,
                PreviewSkinKind::Haze,
                1,
                0,
            ),
            (
                "taskbar-nothing-preview",
                Theme::Nthing,
                PreviewSkinKind::Nthing,
                3,
                0,
            ),
            (
                "taskbar-material-preview",
                Theme::Material,
                PreviewSkinKind::Material,
                3,
                0,
            ),
            (
                "taskbar-ios-preview",
                Theme::Ios,
                PreviewSkinKind::Ios,
                3,
                0,
            ),
        ];
        for (name, theme, skin, card_count, overflow) in cases {
            let state = build(name, 960.0, 540.0);
            assert_eq!(state.theme, theme, "{name}");
            assert!(
                state.preview_host_tx.is_none()
                    && state.preview_overlay.is_none()
                    && state.apps_tx.is_none(),
                "{name} starts no live host, overlay or worker"
            );
            let index = state
                .hovered
                .unwrap_or_else(|| panic!("{name} hovers an app"));
            let app = &state.apps.snapshot.apps[index];
            assert_eq!(app.windows.len(), card_count, "{name} mirrors cards");
            let presentation = pure_preview::presentation_for(&state)
                .unwrap_or_else(|| panic!("{name} resolves a presentation"));
            assert_eq!(presentation.app, app.id, "{name}");
            assert_eq!(
                presentation.tokens.panel().preview.skin,
                skin,
                "{name} skin"
            );
            assert_eq!(presentation.spec.skin, platform_skin(skin), "{name}");
            assert_eq!(presentation.spec.scale_percent, 100, "{name}");
            let PreviewWindows::Ready {
                windows,
                overflow: reported,
            } = &presentation.windows
            else {
                panic!("{name} is ready");
            };
            assert_eq!(windows.len(), card_count, "{name}");
            assert_eq!(*reported, overflow, "{name}");
            assert_eq!(presentation.spec.cards.len(), card_count, "{name}");
            for (window, mirrored) in windows.iter().zip(&app.windows) {
                assert!(!window.title.is_empty(), "{name} titles are never empty");
                assert_eq!(window.title, mirrored.title, "{name}");
                assert_eq!(window.minimized, mirrored.minimized, "{name}");
                if window.minimized {
                    assert_eq!(window.fallback, PreviewFallback::Icon, "{name}");
                } else {
                    assert_eq!(window.fallback, PreviewFallback::Thumbnail, "{name}");
                }
            }
            let layout = &presentation.layout;
            assert_eq!(layout.cards.len(), card_count, "{name}");
            assert_eq!(layout.overflow, overflow, "{name}");
            assert_eq!(layout.card_width, tokens::PREVIEW_CARD_WIDTH, "{name}");
            assert_eq!(layout.title_row_height, tokens::PREVIEW_TITLE_ROW, "{name}");
            assert_eq!(layout.icon, tokens::PREVIEW_ICON, "{name}");
            assert_eq!(layout.close, tokens::PREVIEW_CLOSE_TARGET, "{name}");

            let again = build(name, 960.0, 540.0);
            assert_eq!(again.apps.snapshot, state.apps.snapshot, "{name}");
            assert_eq!(again.pointer_x, state.pointer_x, "{name}");
            assert_eq!(again.preview_state, state.preview_state, "{name}");
            assert_eq!(again.preview_hover, state.preview_hover, "{name}");
        }
    }

    #[test]
    fn preview_scenes_show_cards_holes_close_targets_and_overflow() {
        for (name, expected) in [
            ("taskbar-islands-preview", 3usize),
            ("taskbar-material-islands-preview", 4),
            ("taskbar-haze-islands-preview", 1),
            ("taskbar-nothing-preview", 3),
            ("taskbar-material-preview", 3),
            ("taskbar-ios-preview", 3),
        ] {
            let rt = render(name, 960.0, 540.0);
            let elements = rt.elements();
            assert!(
                elements
                    .iter()
                    .any(|element| element.key.as_deref() == Some("island-preview")),
                "{name} draws the shared preview popup"
            );
            let cards = elements
                .iter()
                .filter(|element| {
                    element
                        .key
                        .as_deref()
                        .is_some_and(|key| key.starts_with("preview-card-"))
                })
                .count();
            let closes = elements
                .iter()
                .filter(|element| {
                    element
                        .key
                        .as_deref()
                        .is_some_and(|key| key.starts_with("preview-close-"))
                })
                .count();
            let holes = elements
                .iter()
                .filter(|element| {
                    element
                        .key
                        .as_deref()
                        .is_some_and(|key| key.starts_with("preview-hole-"))
                })
                .count();
            assert_eq!(cards, expected, "{name} cards");
            assert_eq!(closes, expected, "{name} close targets");
            assert_eq!(holes, expected, "{name} transparent holes");
        }

        let rt = render("taskbar-islands-preview-many", 1280.0, 720.0);
        let elements = rt.elements();
        assert_eq!(
            elements
                .iter()
                .filter(|element| {
                    element
                        .key
                        .as_deref()
                        .is_some_and(|key| key.starts_with("preview-card-"))
                })
                .count(),
            18,
            "the overflow scene shows the 6x3 card cap"
        );
        assert!(
            elements
                .iter()
                .any(|element| element.key.as_deref() == Some("island-preview-overflow")),
            "the overflow scene labels its hidden windows"
        );
        assert!(
            elements
                .iter()
                .any(|element| element.text.as_deref() == Some("+8 more")),
            "the overflow copy counts windows beyond 18"
        );

        let rt = render("taskbar-islands-preview-unavailable", 960.0, 540.0);
        let elements = rt.elements();
        assert!(
            elements
                .iter()
                .any(|element| { element.text.as_deref() == Some(pure_preview::UNAVAILABLE_COPY) }),
            "the unavailable scene shows the honest status copy"
        );
        assert_eq!(
            elements
                .iter()
                .filter(|element| {
                    element
                        .key
                        .as_deref()
                        .is_some_and(|key| key.starts_with("preview-card-"))
                })
                .count(),
            0,
            "an unavailable preview shows no cards"
        );
    }

    #[test]
    fn legacy_ios_preview_stacks_above_the_hover_label() {
        let rt = render("taskbar-ios-preview", 960.0, 540.0);
        let elements = rt.elements();
        let popup = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("island-preview"))
            .expect("the ios preview popup draws");
        let label = elements
            .iter()
            .find(|element| element.text.as_deref() == Some("Media Player"))
            .expect("the dock hover label draws");
        let popup_bottom = popup.rect[1] + popup.rect[3];
        assert!(
            popup_bottom <= label.rect[1],
            "the preview caret must not cover the hover label: popup bottom {popup_bottom}, label top {}",
            label.rect[1]
        );
    }

    #[test]
    fn many_preview_scene_fits_the_150_percent_canvas_with_overflow() {
        let state = build("taskbar-islands-preview-many", 1280.0, 720.0);
        assert_eq!(
            state.apps.snapshot.apps[EXPLORER].windows.len(),
            MANY_WINDOWS
        );
        let presentation =
            pure_preview::presentation_for(&state).expect("many preview presentation");
        let PreviewWindows::Ready { windows, overflow } = &presentation.windows else {
            panic!("many preview is ready");
        };
        assert_eq!(windows.len(), preview::MAX_VISIBLE_CARDS);
        assert_eq!(windows.len(), 18);
        assert_eq!(*overflow, 8);
        assert!(windows.iter().any(|window| window.minimized));
        assert_eq!(presentation.spec.cards.len(), 18);
        let layout = &presentation.layout;
        assert_eq!((layout.columns, layout.rows), (6, 3));
        assert_eq!(layout.overflow, 8);
        assert!(layout.overflow_rect.is_some());
        assert!(
            layout.popup.left_dip >= 0.0 && layout.popup.right_dip <= 1280.0,
            "the 6-column popup fits the 1280 DIP canvas: {:?}",
            layout.popup
        );
        assert!(
            layout.popup.top_dip >= 0.0 && layout.popup.bottom_dip <= 720.0,
            "the 3-row popup fits the 720 DIP canvas: {:?}",
            layout.popup
        );
        let again = build("taskbar-islands-preview-many", 1280.0, 720.0);
        assert_eq!(again.apps.snapshot, state.apps.snapshot);
        assert_eq!(again.preview_state, state.preview_state);
        assert_eq!(again.preview_hover, state.preview_hover);
        assert_eq!(again.pointer_x, state.pointer_x);
    }

    #[test]
    fn unavailable_and_loading_previews_report_their_status() {
        let state = build("taskbar-islands-preview-unavailable", 960.0, 540.0);
        assert!(
            state.preview_host_tx.is_none()
                && state.preview_overlay.is_none()
                && state.apps_tx.is_none(),
            "the unavailable scene starts no host, overlay or worker"
        );
        let again = build("taskbar-islands-preview-unavailable", 960.0, 540.0);
        assert_eq!(again.apps.snapshot, state.apps.snapshot);
        assert_eq!(again.preview_state, state.preview_state);
        let presentation =
            pure_preview::presentation_for(&state).expect("unavailable presentation");
        assert_eq!(
            presentation.windows.status(),
            Some(PreviewStatus::Unavailable)
        );
        assert!(presentation.spec.cards.is_empty());
        assert!(presentation.layout.empty);

        let mut loading = build("taskbar-islands-preview", 960.0, 540.0);
        assert!(show_status(&mut loading, EXPLORER, PreviewWindows::Loading));
        let presentation = pure_preview::presentation_for(&loading).expect("loading presentation");
        assert_eq!(presentation.windows.status(), Some(PreviewStatus::Loading));
        assert!(presentation.layout.empty);

        let mut empty = build("taskbar-islands-preview", 960.0, 540.0);
        assert!(show_status(
            &mut empty,
            EXPLORER,
            PreviewWindows::Ready {
                windows: Vec::new(),
                overflow: 0,
            }
        ));
        let presentation = pure_preview::presentation_for(&empty).expect("empty presentation");
        assert_eq!(presentation.windows.status(), Some(PreviewStatus::Empty));
    }
}
