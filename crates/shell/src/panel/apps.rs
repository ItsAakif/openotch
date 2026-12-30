//! The Apps tab: running windows, their program icons and activation.
//!
//! The view is pure. It reads an immutable [`AppsSnapshot`] and never calls
//! Win32 or opens a file. A press sends a short [`AppsCommand`] to the one app
//! worker; the worker decides whether the press focuses or minimizes the
//! window and sends a fresh snapshot back. Headless scenes use [`AppsState::fixture`]
//! so all four themes render the same deterministic data.

use openotch_platform::taskbar::{
    AppEntry, AppId, AppsCommand, AppsEvent, AppsSnapshot, IconImage,
};
use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{El, Pixels, ScrollSpec, SurfaceFit, col, el, row, text};
use openotch_ui::theme::Theme;
use openotch_ui::{components, haze_tokens, icons, icons_material, ios_tokens, tokens};

use super::{footer_hint, themed_glyph};
use crate::notch::NotchState;

/// Longest app roster whose icons are kept as GPU handles. The platform caps
/// the roster at 48; icons beyond this limit fall back to monograms, so the
/// cache stays small even on a desktop with many windows.
const MAX_ICON_APPS: usize = 24;

/// The shell's view state for the Apps tab.
#[derive(Clone, Default)]
pub struct AppsState {
    /// The most recent roster.
    pub snapshot: AppsSnapshot,
    /// Whether the current open has already asked the worker for a refresh.
    pub requested: bool,
    /// The last failure, kept over the last good roster.
    pub error: Option<String>,
    /// Uploaded icons, aligned with the first [`MAX_ICON_APPS`] entries.
    icons: Vec<Option<Pixels>>,
}

impl AppsState {
    /// Replace the roster and upload its icons once.
    ///
    /// Runs on the UI thread when an event is applied; a 64 px RGBA upload is
    /// cheap and bounded to [`MAX_ICON_APPS`] entries.
    pub fn apply(&mut self, snapshot: AppsSnapshot) {
        self.error = snapshot.unavailable.clone();
        self.icons = snapshot
            .apps
            .iter()
            .take(MAX_ICON_APPS)
            .map(|app| app.icon.as_ref().and_then(upload))
            .collect();
        self.snapshot = snapshot;
    }

    /// Apply one worker event. A failure keeps the last good roster visible.
    pub fn apply_event(&mut self, event: AppsEvent) {
        match event {
            AppsEvent::Snapshot(snapshot) => self.apply(snapshot),
            AppsEvent::Activated(_) => self.error = None,
            AppsEvent::Failed(reason) => {
                let _ = self.set_unavailable(reason);
            }
        }
    }

    /// Record a failure under the last good roster; returns whether the visible
    /// reason changed.
    pub fn set_unavailable(&mut self, reason: impl Into<String>) -> bool {
        let reason = reason.into();
        if self.error.as_deref() == Some(reason.as_str()) {
            return false;
        }
        self.error = Some(reason.clone());
        self.snapshot.unavailable = Some(reason);
        true
    }

    /// The uploaded icon for the app at `index`.
    #[must_use]
    pub fn icon(&self, index: usize) -> Option<&Pixels> {
        self.icons.get(index).and_then(Option::as_ref)
    }

    /// The deterministic fixture shared by the four headless Apps scenes.
    ///
    /// It covers a pinned single-window app, a multi-window app with one
    /// minimized window, a packaged-style identity and an app with no icon so
    /// the monogram fallback is part of every baseline.
    #[must_use]
    pub fn fixture() -> Self {
        let mut state = Self::default();
        let apps = vec![
            fixture_entry(
                "notepad",
                "Notepad",
                true,
                &[(101, "Untitled - Notepad", false)],
                Some(fixture_icon([0x5B, 0xD7, 0xE8])),
            ),
            fixture_entry(
                "explorer",
                "File Explorer",
                false,
                &[(102, "Projects", false), (103, "Downloads", true)],
                Some(fixture_icon([0xF2, 0xB4, 0x4C])),
            ),
            fixture_entry(
                "shell:AppsFolder\\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App",
                "Calculator",
                false,
                &[(104, "Calculator", false)],
                Some(fixture_icon([0x7A, 0xD1, 0x7A])),
            ),
            fixture_entry(
                "terminal",
                "Terminal",
                false,
                &[(105, "Windows PowerShell", true)],
                Some(fixture_icon([0xB9, 0x8A, 0xF0])),
            ),
            fixture_entry(
                "design-review",
                "Design Review",
                false,
                &[(106, "Weekly review", false)],
                None,
            ),
        ];
        state.apply(AppsSnapshot {
            apps,
            generated_at: 0,
            unavailable: None,
        });
        state
    }
}

/// One fixture app.
fn fixture_entry(
    id: &str,
    name: &str,
    pinned: bool,
    windows: &[(i64, &str, bool)],
    icon: Option<IconImage>,
) -> AppEntry {
    AppEntry {
        id: AppId::new(id),
        name: String::from(name),
        pinned,
        running: true,
        foreground: false,
        windows: windows
            .iter()
            .map(
                |&(hwnd, title, minimized)| openotch_platform::taskbar::AppWindow {
                    hwnd,
                    title: String::from(title),
                    monitor: String::from(r"\\.\display1"),
                    minimized,
                },
            )
            .collect(),
        icon,
    }
}

/// A deterministic 32 px fixture icon: a rounded square with a lighter inset.
fn fixture_icon(rgb: [u8; 3]) -> IconImage {
    const SIZE: u32 = 32;
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as i32 - 16;
            let dy = y as i32 - 16;
            let inside = dx * dx + dy * dy <= 14 * 14;
            if !inside {
                continue;
            }
            let offset = ((y * SIZE + x) * 4) as usize;
            let inset = dx.abs() < 8 && dy.abs() < 4;
            rgba[offset] = rgb[0].saturating_add(if inset { 40 } else { 0 });
            rgba[offset + 1] = rgb[1].saturating_add(if inset { 40 } else { 0 });
            rgba[offset + 2] = rgb[2].saturating_add(if inset { 40 } else { 0 });
            rgba[offset + 3] = 255;
        }
    }
    IconImage::new(SIZE, SIZE, rgba).unwrap_or_default()
}

/// Upload one icon into a Rune pixel handle.
fn upload(image: &IconImage) -> Option<Pixels> {
    if image.width == 0 || image.height == 0 {
        return None;
    }
    let expected = (image.width as usize)
        .checked_mul(image.height as usize)?
        .checked_mul(4)?;
    if image.as_bytes().len() != expected {
        return None;
    }
    let pixels = Pixels::new();
    pixels.set(image.width, image.height, image.as_bytes().to_vec());
    Some(pixels)
}

/// The Apps tab: a two-column grid of running windows, or an honest empty state.
pub(super) fn panel(state: &NotchState) -> El {
    if state.apps.snapshot.apps.is_empty() {
        return empty(state);
    }
    grid(state)
}

/// The scrollable two-column app grid.
fn grid(state: &NotchState) -> El {
    let apps = &state.apps.snapshot.apps;
    let mut rows = col().w_full().gap(tokens::APP_TILE_GAP);
    let mut index = 0;
    while index < apps.len() {
        let mut line = row()
            .w_full()
            .h(tokens::APP_TILE_HEIGHT)
            .gap(tokens::APP_TILE_GAP);
        for offset in 0..tokens::APP_GRID_COLUMNS {
            if let Some(entry) = apps.get(index + offset) {
                line = line.child(app_tile(state, index + offset, entry));
            } else {
                // Keep the final row's column width stable.
                line = line.child(el().grow(1.0).min_w(0.0));
            }
        }
        rows = rows.child(line);
        index += tokens::APP_GRID_COLUMNS;
    }
    el().key("apps-panel").w_full().grow(1.0).min_h(0.0).child(
        rows.scroll(ScrollSpec::default())
            .scroll_edge_fade(tokens::PANEL_SCROLL_FADE),
    )
}

/// One app row: the program icon, the name and the window state.
fn app_tile(state: &NotchState, index: usize, entry: &AppEntry) -> El {
    let palette = state.palette();
    let haze = state.theme == Theme::Haze;
    let tile = if haze {
        el().radius(haze_tokens::CARD_RADIUS)
            .fill(haze_tokens::GLASS_ROW)
            .border(tokens::CARD_BORDER_WIDTH, haze_tokens::HAIRLINE)
    } else if palette.no_border {
        el().radius(palette.tile_radius).fill(palette.raised)
    } else {
        components::tile(state.surface.hover())
    };
    let name_ink = if haze {
        haze_tokens::TEXT_PRIMARY
    } else {
        palette.outline
    };
    let status_ink = if haze {
        haze_tokens::TEXT_SECONDARY
    } else {
        palette.outline_secondary
    };
    let hover_fill = if haze {
        haze_tokens::GLASS_ROW_HOVER
    } else {
        tokens::TILE_HOVER
    };
    let status = window_status(entry);
    let label = format!("{}: {status}", entry.name);
    let app = entry.id.clone();
    let hwnd = entry.windows.first().map_or(0, |window| window.hwnd);
    let name_font = if state.theme == Theme::Nthing {
        tokens::NOTHING_NAV_LABEL_TEXT
    } else {
        tokens::SETTINGS_ROW_TITLE_TEXT
    };
    let status_font = if state.theme == Theme::Nthing {
        tokens::NOTHING_CAPTION_TEXT
    } else {
        tokens::CAPTION_TEXT
    };
    tile.key(format!("app-{index}"))
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .padding(tokens::MORE_TILE_PADDING)
        .hover(hover_fill)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .role("button")
        .label(label)
        .focusable(true)
        .on_press(move |s: &mut NotchState| {
            if hwnd == 0 {
                s.apps.set_unavailable("This app has no window to activate");
                return;
            }
            match &s.apps_tx {
                Some(tx) => {
                    if tx
                        .send(AppsCommand::Activate {
                            app: app.clone(),
                            hwnd,
                        })
                        .is_err()
                    {
                        s.apps.set_unavailable("The app worker has stopped");
                    }
                }
                None => {
                    s.apps
                        .set_unavailable("App activation is unavailable in this run");
                }
            }
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(
            row()
                .w_full()
                .h_full()
                .items_center()
                .gap(tokens::CHIP_LABEL_GAP)
                .child(icon_slot(state, index, entry))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .justify_center()
                        .child(
                            text(entry.name.clone())
                                .font(name_font)
                                .color(name_ink)
                                .truncate(),
                        )
                        .child(text(status).font(status_font).color(status_ink).truncate()),
                ),
        )
}

/// The program icon, or a monogram when extraction found none.
fn icon_slot(state: &NotchState, index: usize, entry: &AppEntry) -> El {
    let palette = state.palette();
    let frame = el()
        .size(tokens::APP_ICON_SIZE, tokens::APP_ICON_SIZE)
        .center();
    if let Some(pixels) = state.apps.icon(index) {
        return frame.child(el().w_full().h_full().pixels_fit(pixels, SurfaceFit::Fit));
    }
    let initial = entry.name.chars().next().map_or_else(
        || String::from("?"),
        |letter| letter.to_uppercase().collect(),
    );
    frame
        .radius(tokens::APP_MONOGRAM_RADIUS)
        .fill(ios_tokens::chip_fill(state.theme, palette.accent))
        .child(
            text(initial)
                .font(tokens::SETTINGS_ROW_TITLE_TEXT)
                .color(ios_tokens::chip_glyph(
                    state.theme,
                    palette.accent,
                    palette.outline_secondary,
                )),
        )
}

/// A short, honest window state.
fn window_status(entry: &AppEntry) -> String {
    let count = entry.windows.len();
    let minimized = entry.windows.iter().any(|window| window.minimized);
    if count > 1 {
        if minimized {
            format!("{count} windows, one minimized")
        } else {
            format!("{count} windows")
        }
    } else if minimized {
        String::from("Minimized")
    } else if entry.running {
        String::from("Running")
    } else if entry.pinned {
        String::from("Pinned")
    } else {
        String::from("Not running")
    }
}

/// The empty or unavailable state.
fn empty(state: &NotchState) -> El {
    let palette = state.palette();
    let (title, hint) = match state.apps.error.as_deref() {
        Some(reason) => (String::from("Apps unavailable"), String::from(reason)),
        None => (
            String::from("No open apps"),
            String::from("Open a window, then reopen this tab."),
        ),
    };
    let mut card = if state.theme == Theme::Haze {
        el().radius(haze_tokens::CARD_RADIUS)
            .fill(haze_tokens::GLASS_CARD)
            .border(tokens::CARD_BORDER_WIDTH, tokens::DASH_BORDER)
            .border_dash(tokens::DASH_ON, tokens::DASH_OFF)
    } else if palette.no_border {
        el().radius(palette.card_radius).fill(palette.raised)
    } else {
        components::dashed_card()
    };
    card = card
        .key("apps-empty")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .center();
    let mut content = col()
        .items_center()
        .justify_center()
        .gap(tokens::CARD_GAP)
        .child(
            el().size(tokens::EMPTY_PLATE_SIZE, tokens::EMPTY_PLATE_SIZE)
                .radius(tokens::EMPTY_PLATE_SIZE / 2.0)
                .fill(ios_tokens::chip_fill(state.theme, palette.accent))
                .center()
                .child(
                    openotch_ui::rune::icon(
                        themed_glyph(state, &icons_material::MORE, &icons::MORE),
                        tokens::EMPTY_PLATE_GLYPH,
                    )
                    .color(ios_tokens::chip_glyph(
                        state.theme,
                        palette.accent,
                        palette.outline_secondary,
                    )),
                ),
        )
        .child(
            text(title)
                .font(tokens::PANEL_TITLE_TEXT)
                .color(palette.outline),
        )
        .child(
            text(hint)
                .font(tokens::CAPTION_TEXT)
                .color(palette.outline_secondary)
                .wrap(),
        );
    if state.apps.error.is_some() {
        content = content.child(retry_button(state));
    }
    card.child(content)
}

/// A compact retry pill for the unavailable state.
fn retry_button(state: &NotchState) -> El {
    let palette = state.palette();
    let enabled = state.apps_tx.is_some();
    let mut button = el()
        .key("apps-retry")
        .h(tokens::MATERIAL_CHIP_HEIGHT)
        .px(tokens::CONTROL_PADDING)
        .radius(tokens::MATERIAL_CHIP_RADIUS)
        .fill(palette.hover)
        .center()
        .role("button")
        .label_static(if enabled {
            "Retry app enumeration"
        } else {
            "Retry app enumeration (unavailable in this run)"
        })
        .focusable(enabled)
        .disabled(!enabled);
    if enabled {
        button = button.on_press(|s: &mut NotchState| {
            s.apps.requested = true;
            if let Some(tx) = &s.apps_tx
                && tx.send(AppsCommand::Refresh).is_err()
            {
                s.apps.set_unavailable("The app worker has stopped");
            }
        });
    }
    button.child(
        text("Retry")
            .font(tokens::MORE_TILE_LABEL_TEXT)
            .color(if enabled {
                palette.outline
            } else {
                palette.outline_faint
            }),
    )
}

/// The Apps footer: the drawer name and the roster summary or last failure.
pub(super) fn footer(state: &NotchState) -> El {
    let palette = state.palette();
    let summary = match state.apps.error.as_deref() {
        Some(reason) if !state.apps.snapshot.apps.is_empty() => String::from(reason),
        _ => format!(
            "{} open · {} pinned",
            state.apps.snapshot.running_count(),
            state.apps.snapshot.pinned_count()
        ),
    };
    footer_hint()
        .child(
            text("Apps")
                .font(tokens::STATUS_TEXT)
                .color(palette.outline_secondary),
        )
        .child(
            text(summary)
                .font(tokens::STATUS_TEXT)
                .color(if state.apps.error.is_some() {
                    palette.outline_faint
                } else {
                    palette.outline_secondary
                })
                .truncate(),
        )
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use openotch_ui::rune::{Env, Runtime};
    use openotch_ui::theme::Theme;

    use super::*;
    use crate::notch::{PanelTab, Visibility};

    fn runtime(state: NotchState) -> Runtime<NotchState> {
        Runtime::new(
            state,
            crate::notch::view,
            (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0),
            Env::new(true, 1.0),
        )
    }

    fn apps_state(theme: Theme) -> NotchState {
        NotchState {
            theme,
            visibility: Visibility::Open,
            panel: PanelTab::Apps,
            apps: AppsState::fixture(),
            ..NotchState::default()
        }
    }

    fn press(rt: &mut Runtime<NotchState>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
    }

    #[test]
    fn the_fixture_is_deterministic_and_keeps_one_monogram() {
        let first = AppsState::fixture();
        let second = AppsState::fixture();
        assert_eq!(first.snapshot, second.snapshot);
        assert_eq!(first.snapshot.apps.len(), 5);
        assert_eq!(first.snapshot.running_count(), 5);
        assert_eq!(first.snapshot.pinned_count(), 1);
        assert!(
            first.snapshot.apps.iter().any(|app| app.icon.is_none()),
            "one fixture app exercises the monogram fallback"
        );
        assert!(first.icons.len() <= MAX_ICON_APPS);
    }

    #[test]
    fn every_theme_draws_the_same_five_apps() {
        for theme in [Theme::Ios, Theme::Material, Theme::Haze, Theme::Nthing] {
            let mut rt = runtime(apps_state(theme));
            rt.frame(0.0);
            for index in 0..5 {
                let key = format!("app-{index}");
                let tile = rt
                    .elements()
                    .into_iter()
                    .find(|element| element.key.as_deref() == Some(key.as_str()))
                    .unwrap_or_else(|| panic!("{theme:?} must draw {key}"));
                assert_eq!(tile.role, "button", "{theme:?} {key} role");
                assert!(tile.focusable, "{theme:?} {key} focusable");
                assert!(
                    (tile.rect[3] - tokens::APP_TILE_HEIGHT).abs() < 0.6,
                    "{theme:?} {key} must stay one 40 pt row, got {:?}",
                    tile.rect
                );
            }
            assert!(
                rt.elements()
                    .iter()
                    .any(|element| element.text.as_deref() == Some("File Explorer")),
                "{theme:?} must draw the real app name"
            );
        }
    }

    #[test]
    fn pressing_an_app_sends_one_activation_command() {
        let (tx, rx) = mpsc::sync_channel(4);
        let mut state = apps_state(Theme::Ios);
        state.apps_tx = Some(tx);
        let mut rt = runtime(state);
        rt.frame(0.0);
        press(&mut rt, "app-0");
        assert_eq!(
            rx.try_recv(),
            Ok(AppsCommand::Activate {
                app: AppId::new("notepad"),
                hwnd: 101,
            })
        );
        assert!(
            rx.try_recv().is_err(),
            "one press sends exactly one activation"
        );
    }

    #[test]
    fn an_empty_roster_says_what_to_do() {
        let state = NotchState {
            visibility: Visibility::Open,
            panel: PanelTab::Apps,
            ..NotchState::default()
        };
        let mut rt = runtime(state);
        rt.frame(0.0);
        assert!(
            rt.elements()
                .iter()
                .any(|element| element.text.as_deref() == Some("No open apps"))
        );
        assert!(rt.find("apps-empty").is_some());
    }

    #[test]
    fn a_failure_reason_keeps_the_last_good_roster() {
        let mut state = apps_state(Theme::Material);
        let before = state.apps.snapshot.apps.len();
        state
            .apps
            .set_unavailable("Windows did not allow foreground");
        let mut rt = runtime(state);
        rt.frame(0.0);
        assert_eq!(rt.state.apps.snapshot.apps.len(), before);
        assert!(rt.find("apps-panel").is_some());
        assert!(
            rt.elements()
                .iter()
                .any(|element| element.text.as_deref() == Some("Windows did not allow foreground"))
        );
    }
}
