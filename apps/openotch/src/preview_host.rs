//! Live hover-preview overlay host and platform event bridge.
//!
//! The native `thumbHost` worker hosts DWM thumbnails behind a dedicated
//! non-activating Rune overlay that draws the parity cards from the pure shell
//! layout and `PreviewTokens`. Thumbnail holes stay transparent so the native
//! host shows through; only card bodies and close targets are hit regions, and
//! the overlay never takes keys (`KeyPolicy::None`). The live host starts only
//! in `cfg(not(test))`; tests drive the pure state, mapping, pump and fake
//! controllers without creating a window, HWND, DWM registration or activation.

use std::sync::Arc;
#[cfg(not(test))]
use std::sync::Mutex;
use std::sync::mpsc::Receiver;

#[cfg(not(test))]
use openotch_platform::preview::PreviewCommand;
#[cfg(test)]
use openotch_platform::preview::PreviewRect;
use openotch_platform::preview::{
    PreviewCardSpec, PreviewEvent as HostPreviewEvent, PreviewFallback, PreviewWindowId,
};
use openotch_platform::taskbar::AppId;
use openotch_shell::taskbar::preview::{
    self as bar_preview, PreviewEvent as ShellPreviewEvent, PreviewPresentation, PreviewWindows,
    overflow_copy, window_title,
};
use openotch_shell::taskbar::{AppIconCache, SharedAppIconBook};
use openotch_ui::rune::{Color, Cx, El, SurfaceFit, el, icon, text};
use openotch_ui::theme::{PreviewSkinKind, ThemeTokens};
use openotch_ui::{icons, icons_material, icons_nothing, tokens};

/// One press delivered by the Rune preview overlay's card or close target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OverlayAction {
    /// Card body pressed: activate that window through the host pipeline.
    Activate(PreviewWindowId),
    /// Close target pressed: ask the host to verify and close that window.
    Close(PreviewWindowId),
    /// Card middle-pressed: the shell closes only when the setting allows it.
    Middle(PreviewWindowId),
}

/// Map one overlay press action to the pure shell preview event.
#[must_use]
pub(crate) fn overlay_action_event(action: OverlayAction) -> ShellPreviewEvent {
    match action {
        OverlayAction::Activate(hwnd) => ShellPreviewEvent::WindowClicked { hwnd },
        OverlayAction::Close(hwnd) => ShellPreviewEvent::WindowCloseRequested { hwnd },
        OverlayAction::Middle(hwnd) => ShellPreviewEvent::WindowMiddleClicked { hwnd },
    }
}

/// Map one platform preview host event to the pure shell preview event.
#[must_use]
pub(crate) fn map_host_event(event: HostPreviewEvent) -> ShellPreviewEvent {
    match event {
        HostPreviewEvent::Windows {
            app,
            windows,
            overflow,
        } => ShellPreviewEvent::Windows {
            app,
            windows,
            overflow,
        },
        HostPreviewEvent::PointerEnteredPopup => ShellPreviewEvent::PointerEnterOverlay,
        HostPreviewEvent::PointerLeftPopup => ShellPreviewEvent::PointerLeaveOverlay,
        HostPreviewEvent::PointerRecheck {
            over_app,
            over_popup,
        } => ShellPreviewEvent::PointerRecheck {
            over_app,
            over_popup,
        },
        HostPreviewEvent::WindowClicked { hwnd } => ShellPreviewEvent::WindowClicked { hwnd },
        HostPreviewEvent::WindowCloseRequested { hwnd } => {
            ShellPreviewEvent::WindowCloseRequested { hwnd }
        }
        HostPreviewEvent::WindowMiddleClicked { hwnd } => {
            ShellPreviewEvent::WindowMiddleClicked { hwnd }
        }
        HostPreviewEvent::ActionFailed { reason } => ShellPreviewEvent::ActionFailed { reason },
        HostPreviewEvent::HostUnavailable { reason } => {
            ShellPreviewEvent::HostUnavailable { reason }
        }
    }
}

/// Spawn the blocking pump from the host event channel onto `on_event`.
///
/// Tests drive this with fake channels; no worker, window or OS call starts.
pub(crate) fn spawn_preview_pump(
    events: Receiver<HostPreviewEvent>,
    on_event: impl Fn(ShellPreviewEvent) + Send + 'static,
) -> bool {
    let spawned = std::thread::Builder::new()
        .name(String::from("openotch-preview-events"))
        .spawn(move || {
            for event in events {
                on_event(map_host_event(event));
            }
        });
    if let Err(error) = spawned {
        eprintln!("openotch: preview event pump unavailable: {error}");
        return false;
    }
    true
}

/// The non-activating overlay options for one popup card specification.
///
/// The overlay sits at the layout's display-local popup rect, takes regions
/// only, never requests keys and never follows the pointer. It targets the
/// primary display because the native worker owns one `thumbHost` popup, so
/// previews on secondary displays are a documented single-popup limitation
/// (multi-display live placement is not verified).
#[must_use]
pub(crate) fn overlay_options(spec: &PreviewCardSpec) -> openotch_ui::rune::OverlayOptions {
    use openotch_ui::rune::{
        DisplayTarget, KeyPolicy, OverlayInput, OverlayOptions, OverlayPlacement,
    };
    OverlayOptions {
        placement: Some(OverlayPlacement::Rect {
            x: spec.origin.x_dip,
            y: spec.origin.y_dip,
            width: spec.size.width_dip,
            height: spec.size.height_dip,
        }),
        display: DisplayTarget::Primary,
        follow_pointer: false,
        input: OverlayInput::Regions,
        keys: KeyPolicy::None,
        ..OverlayOptions::default()
    }
}

/// The overlay's interactive input regions for one presentation, in popup-local DIPs.
///
/// Only visible card bodies and their close targets intercept the pointer;
/// thumbnail holes, overflow copy and the popup chrome stay click-through.
#[cfg(test)]
#[must_use]
pub(crate) fn interactive_regions(presentation: &PreviewPresentation) -> Vec<PreviewRect> {
    if !matches!(presentation.windows, PreviewWindows::Ready { .. }) {
        return Vec::new();
    }
    let mut regions = Vec::new();
    for card in &presentation.layout.cards {
        regions.push(card.card);
        regions.push(card.close);
    }
    regions
}

/// State of the dedicated Rune preview overlay window.
pub(crate) struct PreviewOverlayState {
    /// Whether the overlay currently draws its presentation.
    visible: bool,
    /// The current resolved presentation, if any.
    presentation: Option<PreviewPresentation>,
    /// Surface-local uploaded app icons resolved from the shared book.
    icons: AppIconCache,
    /// Shared raw app icons fed by the roster and catalog workers.
    book: SharedAppIconBook,
    /// Callback receiving card and close presses from the view.
    sink: Arc<dyn Fn(OverlayAction) + Send + Sync>,
}

impl PreviewOverlayState {
    /// Build a live overlay state around one presentation, icon book and sink.
    pub(crate) fn new(
        presentation: PreviewPresentation,
        book: SharedAppIconBook,
        sink: Arc<dyn Fn(OverlayAction) + Send + Sync>,
    ) -> Self {
        let mut state = Self {
            visible: false,
            presentation: None,
            icons: AppIconCache::default(),
            book,
            sink,
        };
        state.set_presentation(presentation);
        state
    }

    /// Build an inert scene/fixture state with a no-op press sink.
    #[cfg(test)]
    pub(crate) fn headless(presentation: PreviewPresentation, book: SharedAppIconBook) -> Self {
        Self::new(presentation, book, Arc::new(|_| {}))
    }

    /// Replace the presentation, upload its app icon and mark the overlay visible.
    pub(crate) fn set_presentation(&mut self, presentation: PreviewPresentation) {
        {
            let book = crate::bar_set::lock(&self.book);
            let app = presentation.app.clone();
            self.icons.ensure(&book, std::iter::once(&app));
        }
        self.presentation = Some(presentation);
        self.visible = true;
    }

    /// Hide the overlay and drop its presentation; the next show rebuilds it.
    pub(crate) fn hide(&mut self) {
        self.visible = false;
        self.presentation = None;
        self.icons.clear();
    }

    /// Deliver one card or close press to the configured sink.
    pub(crate) fn emit(&self, action: OverlayAction) {
        (self.sink)(action);
    }

    /// The uploaded pixels for one app id, when cached.
    fn app_icon(&self, id: &AppId) -> Option<&openotch_ui::rune::Pixels> {
        self.icons.get(id)
    }
}

impl std::fmt::Debug for PreviewOverlayState {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PreviewOverlayState")
            .field("visible", &self.visible)
            .field("has_presentation", &self.presentation.is_some())
            .finish()
    }
}

/// One card's app icon: uploaded artwork or the neutral folder glyph.
fn app_icon_el(
    state: &PreviewOverlayState,
    presentation: &PreviewPresentation,
    app: &AppId,
    size: f32,
    color: Color,
) -> El {
    let frame = el().size(size, size).center();
    if let Some(pixels) = state.app_icon(app) {
        return frame.child(el().w_full().h_full().pixels_fit(pixels, SurfaceFit::Fit));
    }
    let preview_tokens = presentation.tokens.panel().preview;
    let glyph = if preview_tokens.skin == PreviewSkinKind::Nthing {
        &icons_nothing::FOLDER
    } else {
        &icons_material::FOLDER
    };
    frame.child(icon(glyph, size).color(color))
}

/// The pure Rune view for the preview overlay window.
///
/// Coordinates are popup-local because the window is placed at the layout's
/// origin. Thumbnail holes stay transparent for the native `thumbHost` behind;
/// only card bodies and close targets carry `hit()`, and no root or hole takes
/// keys.
pub(crate) fn preview_overlay_view(
    state: &PreviewOverlayState,
    _cx: &mut Cx<PreviewOverlayState>,
) -> El {
    let root = el().w_full().h_full().key("preview-overlay-root");
    if !state.visible {
        return root;
    }
    let Some(presentation) = state.presentation.as_ref() else {
        return root;
    };
    let layout = &presentation.layout;
    let panel: ThemeTokens = presentation.tokens;
    let preview_tokens = panel.panel().preview;
    let bar = panel.bar();
    let scale = if preview_tokens.width > 0.0 {
        layout.card_width / preview_tokens.width
    } else {
        1.0
    };
    let fill = bar_preview::preview_fill(&bar, &preview_tokens);
    if let Some(status) = presentation.windows.status() {
        return root.child(
            el().absolute(0.0, 0.0)
                .w(layout.size.width_dip)
                .h(layout.size.height_dip)
                .radius(preview_tokens.radius)
                .fill(fill)
                .border(tokens::CARD_BORDER_WIDTH, preview_tokens.rim)
                .center()
                .child(
                    text(status.copy())
                        .font(preview_tokens.body_text)
                        .color(bar.text_secondary)
                        .truncate(),
                ),
        );
    }
    let PreviewWindows::Ready { windows, .. } = &presentation.windows else {
        return root;
    };
    let mut body = el().w_full().h_full();
    for (index, (window, card_layout)) in windows.iter().zip(layout.cards.iter()).enumerate() {
        let card = card_layout.card;
        let width = (card.right_dip - card.left_dip).max(0.0);
        let height = (card.bottom_dip - card.top_dip).max(0.0);
        let title_row = card_layout.title_row;
        let title_height = (title_row.bottom_dip - title_row.top_dip).max(0.0);
        let radius = preview_tokens.radius;
        let title = window_title(&window.title, window.minimized);
        let id = window.id;
        let icon_x = card_layout.icon.left_dip - card.left_dip;
        let icon_y = card_layout.icon.top_dip - card.top_dip;
        let title_x = card_layout.title.left_dip - card.left_dip;
        let title_y = card_layout.title.top_dip - card.top_dip;
        let title_width = (card_layout.title.right_dip - card_layout.title.left_dip).max(0.0);
        let close_x = card_layout.close.left_dip - card.left_dip;
        let close_y = card_layout.close.top_dip - card.top_dip;
        let close_size = (card_layout.close.right_dip - card_layout.close.left_dip).max(0.0);
        let hole = card_layout.hole;
        let hole_x = hole.left_dip - card.left_dip;
        let hole_y = hole.top_dip - card.top_dip;
        let hole_width = (hole.right_dip - hole.left_dip).max(0.0);
        let hole_height = (hole.bottom_dip - hole.top_dip).max(0.0);
        let fallback_active = window.fallback == PreviewFallback::Icon;
        let mut card_el = el()
            .absolute(card.left_dip, card.top_dip)
            .w(width)
            .h(height)
            .radius(radius)
            .border(tokens::CARD_BORDER_WIDTH, preview_tokens.rim)
            .key(format!("preview-card-{index}"))
            .hit()
            .role("button")
            .label(title.clone())
            .help(title.clone())
            .on_press(move |s: &mut PreviewOverlayState| s.emit(OverlayAction::Activate(id)))
            .on_middle_press(move |s: &mut PreviewOverlayState, _tx| {
                s.emit(OverlayAction::Middle(id));
            })
            .child(
                el().absolute(0.0, 0.0)
                    .w(width)
                    .h(title_height)
                    .fill(fill)
                    .corners([radius, radius, 0.0, 0.0]),
            )
            .child(
                el().absolute(icon_x, icon_y)
                    .w(layout.icon)
                    .h(layout.icon)
                    .center()
                    .child(app_icon_el(
                        state,
                        presentation,
                        &presentation.app,
                        layout.icon,
                        bar.text_secondary,
                    )),
            )
            .child(
                el().absolute(title_x, title_y)
                    .w(title_width)
                    .h(title_height)
                    .items_center()
                    .child(
                        text(title.clone())
                            .font(preview_tokens.title_text)
                            .color(bar.text)
                            .truncate()
                            .grow(1.0),
                    ),
            )
            .child(
                el().absolute(close_x, close_y)
                    .size(close_size, close_size)
                    .key(format!("preview-close-{index}"))
                    .radius(radius)
                    .center()
                    .hit()
                    .role("button")
                    .label_static("Close window")
                    .help("Close window")
                    .focusable(true)
                    .hover(preview_tokens.focus)
                    .press_scale(tokens::PRESS_SCALE)
                    .on_press(move |s: &mut PreviewOverlayState| s.emit(OverlayAction::Close(id)))
                    .child(
                        icon(&icons::PLUS, preview_tokens.close_glyph * scale)
                            .color(bar.text_secondary)
                            .rotate(std::f32::consts::FRAC_PI_4),
                    ),
            );
        if fallback_active {
            // Icon fallback cards paint the hole with the card surface so the
            // native thumbHost behind can never leave a transparent dark hole.
            card_el = card_el.child(
                el().absolute(hole_x, hole_y)
                    .w(hole_width)
                    .h(hole_height)
                    .fill(fill)
                    .corners([0.0, 0.0, radius, radius])
                    .key(format!("preview-fallback-bg-{index}")),
            );
            let fallback = tokens::PREVIEW_FALLBACK_ICON * scale;
            let x = hole_x + (hole_width - fallback).max(0.0) * 0.5;
            let y = hole_y + (hole_height - fallback).max(0.0) * 0.5;
            card_el = card_el.child(
                el().absolute(x, y)
                    .w(fallback)
                    .h(fallback)
                    .center()
                    .key(format!("preview-fallback-{index}"))
                    .child(app_icon_el(
                        state,
                        presentation,
                        &presentation.app,
                        fallback,
                        bar.text_secondary,
                    )),
            );
        }
        body = body.child(card_el);
    }
    if let Some(overflow_rect) = layout.overflow_rect {
        let width = (overflow_rect.right_dip - overflow_rect.left_dip).max(0.0);
        let height = (overflow_rect.bottom_dip - overflow_rect.top_dip).max(0.0);
        body = body.child(
            el().absolute(overflow_rect.left_dip, overflow_rect.top_dip)
                .w(width)
                .h(height)
                .center()
                .child(
                    text(overflow_copy(layout.overflow))
                        .key("preview-overlay-overflow")
                        .font(preview_tokens.body_text)
                        .color(bar.text_secondary)
                        .truncate(),
                ),
        );
    }
    root.child(body)
}

/// Live runtime handles installed on the bar surfaces.
#[cfg(not(test))]
pub(crate) struct LivePreviewRuntime {
    /// Bounded command channel to the native preview worker.
    pub(crate) command_tx: std::sync::mpsc::SyncSender<PreviewCommand>,
    /// Shared Rune preview overlay controller.
    pub(crate) overlay: Arc<dyn bar_preview::PreviewOverlayController>,
}

/// Queue one shell preview event on every open bar surface for its next poll.
#[cfg(not(test))]
fn queue_to_surfaces(
    surfaces: &Arc<Mutex<Vec<crate::bar_set::SurfaceEntry>>>,
    event: ShellPreviewEvent,
) {
    for entry in crate::bar_set::lock(surfaces).iter() {
        let event = event.clone();
        entry.update_state(Box::new(
            move |state: &mut openotch_shell::taskbar::BarState| {
                bar_preview::push_preview_event(state, event);
            },
        ));
    }
}

/// The live Rune preview overlay controller.
#[cfg(not(test))]
struct LivePreviewOverlay {
    /// App handle used to create the overlay window lazily on first show.
    app: openotch_ui::rune::AppHandle<openotch_shell::NotchState>,
    /// The overlay handle once created; hidden while no preview is open.
    handle: Mutex<Option<openotch_ui::rune::OverlayHandle<PreviewOverlayState>>>,
    /// Press sink forwarding card and close actions into every bar surface.
    sink: Arc<dyn Fn(OverlayAction) + Send + Sync>,
    /// Shared app icon book cloned into the overlay state.
    book: SharedAppIconBook,
}

#[cfg(not(test))]
impl LivePreviewOverlay {
    fn placement(spec: &PreviewCardSpec) -> openotch_ui::rune::OverlayPlacement {
        openotch_ui::rune::OverlayPlacement::Rect {
            x: spec.origin.x_dip,
            y: spec.origin.y_dip,
            width: spec.size.width_dip,
            height: spec.size.height_dip,
        }
    }

    fn show_or_update(&self, presentation: &PreviewPresentation, show: bool) {
        use openotch_ui::rune::OverlaySpec;
        let placement = Self::placement(&presentation.spec);
        let mut slot = crate::bar_set::lock(&self.handle);
        if let Some(handle) = slot.as_ref() {
            handle.set_placement(Some(placement));
            let next = presentation.clone();
            handle.update(move |state, _tx| state.set_presentation(next));
            if show {
                handle.show();
            }
            return;
        }
        let initial = presentation.clone();
        let spec = presentation.spec.clone();
        let options = overlay_options(&spec);
        let size = (spec.size.width_dip.max(1.0), spec.size.height_dip.max(1.0));
        let state =
            PreviewOverlayState::new(initial, Arc::clone(&self.book), Arc::clone(&self.sink));
        let app = self.app.clone();
        let handle = app.overlay(move || {
            let configured = OverlaySpec::new("OpenotchPreview", size, preview_overlay_view)
                .options(options)
                .release_gpu_when_hidden();
            (configured, state)
        });
        handle.show();
        *slot = Some(handle);
    }
}

#[cfg(not(test))]
impl bar_preview::PreviewOverlayController for LivePreviewOverlay {
    fn show(&self, presentation: &PreviewPresentation) {
        self.show_or_update(presentation, true);
    }

    fn relayout(&self, presentation: &PreviewPresentation) {
        self.show_or_update(presentation, true);
    }

    fn hide(&self) {
        let slot = crate::bar_set::lock(&self.handle);
        if let Some(handle) = slot.as_ref() {
            handle.update(|state, _tx| state.hide());
            handle.hide();
        }
    }

    fn close(&self) {
        let mut slot = crate::bar_set::lock(&self.handle);
        if let Some(handle) = slot.take() {
            handle.update(|state, _tx| state.hide());
            handle.hide();
            handle.close();
        }
    }
}

/// Start the live preview worker, overlay controller and event pump.
///
/// Live only: creates the native worker thread and lazily creates the Rune
/// overlay window on first show. Tests never call this.
#[cfg(not(test))]
pub(crate) fn start_live(
    app: openotch_ui::rune::AppHandle<openotch_shell::NotchState>,
    surfaces: Arc<Mutex<Vec<crate::bar_set::SurfaceEntry>>>,
    icon_book: SharedAppIconBook,
) -> Option<LivePreviewRuntime> {
    let (command_tx, events) = match openotch_platform::preview::spawn_channels() {
        Ok(channels) => channels,
        Err(error) => {
            eprintln!("openotch: preview host unavailable: {error}");
            return None;
        }
    };
    let sink_surfaces = Arc::clone(&surfaces);
    let sink: Arc<dyn Fn(OverlayAction) + Send + Sync> = Arc::new(move |action| {
        queue_to_surfaces(&sink_surfaces, overlay_action_event(action));
    });
    let overlay: Arc<dyn bar_preview::PreviewOverlayController> = Arc::new(LivePreviewOverlay {
        app,
        handle: Mutex::new(None),
        sink,
        book: icon_book,
    });
    let pump_surfaces = Arc::clone(&surfaces);
    let started = spawn_preview_pump(events, move |event| {
        queue_to_surfaces(&pump_surfaces, event);
    });
    if !started {
        // Best-effort cleanup: without the pump no window or action result can reach the bar.
        let _ = command_tx.try_send(PreviewCommand::Shutdown);
        return None;
    }
    Some(LivePreviewRuntime {
        command_tx,
        overlay,
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::time::Duration;

    use openotch_platform::preview::{
        PreviewCardSpec, PreviewPoint, PreviewSize, PreviewSkin, PreviewWindow,
    };
    use openotch_shell::taskbar::preview::{
        PreviewEvent as ShellPreviewEvent, PreviewHoverTarget, PreviewPointer, PreviewSettings,
        PreviewState, PreviewWindows, presentation_for,
    };
    use openotch_shell::taskbar::{BarState, State, geometry::Rect};

    use super::*;

    fn sample_presentation() -> PreviewPresentation {
        let app = AppId::new("fixture-app");
        let window = PreviewWindow::fixture(app.clone(), 21, "Document");
        let state = BarState {
            visibility: State::Shown,
            bar_width: 960.0,
            bar_height: 540.0,
            preview_hover: Some(PreviewHoverTarget {
                app: app.clone(),
                rect: Rect::new(300.0, 320.0, 40.0, 40.0),
            }),
            preview_state: PreviewState::Shown {
                app: app.clone(),
                windows: PreviewWindows::Ready {
                    windows: vec![window],
                    overflow: 2,
                },
                pointer: PreviewPointer::Icon,
                hover_target: Some(app),
                scale_percent: 100,
            },
            preview_settings: PreviewSettings::default(),
            ..BarState::default()
        };
        presentation_for(&state).expect("fixture presentation resolves")
    }

    #[test]
    fn host_events_map_to_shell_preview_events() {
        let app = AppId::new("fixture-app");
        let window = PreviewWindow::fixture(app.clone(), 5, "Window");
        let id = window.id;
        assert_eq!(
            map_host_event(HostPreviewEvent::Windows {
                app: app.clone(),
                windows: vec![window.clone()],
                overflow: 3,
            }),
            ShellPreviewEvent::Windows {
                app: app.clone(),
                windows: vec![window],
                overflow: 3,
            }
        );
        assert_eq!(
            map_host_event(HostPreviewEvent::PointerEnteredPopup),
            ShellPreviewEvent::PointerEnterOverlay
        );
        assert_eq!(
            map_host_event(HostPreviewEvent::PointerLeftPopup),
            ShellPreviewEvent::PointerLeaveOverlay
        );
        assert_eq!(
            map_host_event(HostPreviewEvent::PointerRecheck {
                over_app: Some(app.clone()),
                over_popup: true,
            }),
            ShellPreviewEvent::PointerRecheck {
                over_app: Some(app),
                over_popup: true,
            }
        );
        assert_eq!(
            map_host_event(HostPreviewEvent::WindowClicked { hwnd: id }),
            ShellPreviewEvent::WindowClicked { hwnd: id }
        );
        assert_eq!(
            map_host_event(HostPreviewEvent::WindowCloseRequested { hwnd: id }),
            ShellPreviewEvent::WindowCloseRequested { hwnd: id }
        );
        assert_eq!(
            map_host_event(HostPreviewEvent::WindowMiddleClicked { hwnd: id }),
            ShellPreviewEvent::WindowMiddleClicked { hwnd: id }
        );
        assert_eq!(
            map_host_event(HostPreviewEvent::ActionFailed {
                reason: String::from("close refused"),
            }),
            ShellPreviewEvent::ActionFailed {
                reason: String::from("close refused"),
            }
        );
        assert_eq!(
            map_host_event(HostPreviewEvent::HostUnavailable {
                reason: String::from("stopped"),
            }),
            ShellPreviewEvent::HostUnavailable {
                reason: String::from("stopped"),
            }
        );
        assert_eq!(
            overlay_action_event(OverlayAction::Activate(id)),
            ShellPreviewEvent::WindowClicked { hwnd: id }
        );
        assert_eq!(
            overlay_action_event(OverlayAction::Close(id)),
            ShellPreviewEvent::WindowCloseRequested { hwnd: id }
        );
        assert_eq!(
            overlay_action_event(OverlayAction::Middle(id)),
            ShellPreviewEvent::WindowMiddleClicked { hwnd: id }
        );
    }

    #[test]
    fn preview_pump_forwards_mapped_events_over_fake_channels() {
        let (tx, rx) = std::sync::mpsc::channel::<HostPreviewEvent>();
        let (out_tx, out_rx) = std::sync::mpsc::channel::<ShellPreviewEvent>();
        assert!(spawn_preview_pump(rx, move |event| {
            let _ = out_tx.send(event);
        }));
        let app = AppId::new("fixture-app");
        let window = PreviewWindow::fixture(app.clone(), 8, "Window");
        let id = window.id;
        tx.send(HostPreviewEvent::Windows {
            app: app.clone(),
            windows: vec![window.clone()],
            overflow: 0,
        })
        .expect("event queued");
        tx.send(HostPreviewEvent::PointerEnteredPopup)
            .expect("event queued");
        tx.send(HostPreviewEvent::WindowClicked { hwnd: id })
            .expect("event queued");
        tx.send(HostPreviewEvent::PointerLeftPopup)
            .expect("event queued");
        drop(tx);
        let mut mapped = Vec::new();
        while let Ok(event) = out_rx.recv_timeout(Duration::from_secs(2)) {
            mapped.push(event);
        }
        assert_eq!(
            mapped,
            vec![
                ShellPreviewEvent::Windows {
                    app: app.clone(),
                    windows: vec![window],
                    overflow: 0,
                },
                ShellPreviewEvent::PointerEnterOverlay,
                ShellPreviewEvent::WindowClicked { hwnd: id },
                ShellPreviewEvent::PointerLeaveOverlay,
            ]
        );
    }

    #[test]
    fn overlay_options_are_regions_only_without_keys() {
        use openotch_ui::rune::{KeyPolicy, OverlayInput, OverlayPlacement};
        let spec = PreviewCardSpec {
            origin: PreviewPoint {
                x_dip: 12.5,
                y_dip: 34.0,
            },
            size: PreviewSize {
                width_dip: 400.0,
                height_dip: 200.0,
            },
            cards: Vec::new(),
            scale_percent: 100,
            skin: PreviewSkin::Ios,
        };
        let options = overlay_options(&spec);
        assert_eq!(options.keys, KeyPolicy::None);
        assert!(
            !options.keys.takes_keys(),
            "the overlay never captures keys"
        );
        assert_eq!(options.input, OverlayInput::Regions);
        assert!(!options.follow_pointer);
        assert_eq!(
            options.placement,
            Some(OverlayPlacement::Rect {
                x: 12.5,
                y: 34.0,
                width: 400.0,
                height: 200.0,
            })
        );
    }

    fn presentation_with(window: PreviewWindow, overflow: usize) -> PreviewPresentation {
        let app = window.app.clone();
        let state = BarState {
            visibility: State::Shown,
            bar_width: 960.0,
            bar_height: 540.0,
            preview_hover: Some(PreviewHoverTarget {
                app: app.clone(),
                rect: Rect::new(300.0, 320.0, 40.0, 40.0),
            }),
            preview_state: PreviewState::Shown {
                app,
                windows: PreviewWindows::Ready {
                    windows: vec![window],
                    overflow,
                },
                pointer: PreviewPointer::Icon,
                hover_target: None,
                scale_percent: 100,
            },
            preview_settings: PreviewSettings::default(),
            ..BarState::default()
        };
        presentation_for(&state).expect("fixture presentation resolves")
    }

    #[test]
    fn overlay_fallback_only_paints_surface_and_icon_for_icon_fallback() {
        use openotch_platform::taskbar::IconImage;
        use openotch_ui::rune::{Env, Runtime};

        let app = AppId::new("fixture-app");
        let book = SharedAppIconBook::default();
        let icon = IconImage::new(1, 1, vec![255, 128, 0, 255]).expect("valid 1x1 fixture icon");
        book.lock()
            .expect("icon book lock")
            .set_roster([(app.clone(), icon)]);
        for (minimized, fallback, expect_fallback) in [
            (false, PreviewFallback::Icon, true),
            (true, PreviewFallback::Thumbnail, false),
        ] {
            let mut window = PreviewWindow::fixture(app.clone(), 21, "MausBot");
            window.minimized = minimized;
            window.fallback = fallback;
            let presentation = presentation_with(window, 2);
            let hole = presentation.layout.cards[0].hole;
            let size = (
                presentation.layout.size.width_dip,
                presentation.layout.size.height_dip,
            );
            let state = PreviewOverlayState::headless(presentation.clone(), Arc::clone(&book));
            assert!(
                state.icons.contains(&presentation.app),
                "the overlay uploads the presentation app icon"
            );
            let mut rt = Runtime::new(state, preview_overlay_view, size, Env::new(true, 1.0));
            rt.frame(0.0);
            let elements = rt.elements();
            let icon_node = elements
                .iter()
                .find(|element| element.key.as_deref() == Some("preview-fallback-0"));
            let bg_node = elements
                .iter()
                .find(|element| element.key.as_deref() == Some("preview-fallback-bg-0"));
            if expect_fallback {
                let icon_node = icon_node.expect("fallback icon node");
                let bg_node = bg_node.expect("fallback surface node");
                let hole_w = hole.right_dip - hole.left_dip;
                let hole_h = hole.bottom_dip - hole.top_dip;
                assert!(
                    (bg_node.rect[0] - hole.left_dip).abs() < 0.5
                        && (bg_node.rect[1] - hole.top_dip).abs() < 0.5
                        && (bg_node.rect[2] - hole_w).abs() < 0.5
                        && (bg_node.rect[3] - hole_h).abs() < 0.5,
                    "the fallback surface fills the hole: {:?} vs {:?}",
                    bg_node.rect,
                    hole
                );
                let theme = presentation.tokens;
                let fill = bar_preview::preview_fill(&theme.bar(), &theme.panel().preview);
                assert_eq!(
                    bg_node.fill, fill,
                    "the fallback surface uses the card surface token"
                );
                let icon_x = icon_node.rect[0] + icon_node.rect[2] * 0.5;
                let icon_y = icon_node.rect[1] + icon_node.rect[3] * 0.5;
                assert!(
                    (icon_x - (hole.left_dip + hole_w * 0.5)).abs() < 0.5
                        && (icon_y - (hole.top_dip + hole_h * 0.5)).abs() < 0.5,
                    "the fallback icon is centered in the hole: {:?} vs {:?}",
                    icon_node.rect,
                    hole
                );
            } else {
                assert!(
                    icon_node.is_none(),
                    "a live minimized thumbnail must not paint the fallback icon"
                );
                assert!(
                    bg_node.is_none(),
                    "a live thumbnail hole must stay transparent"
                );
            }
            assert!(
                elements
                    .iter()
                    .any(|element| element.key.as_deref() == Some("preview-card-0"))
            );
            assert!(
                elements
                    .iter()
                    .any(|element| element.key.as_deref() == Some("preview-close-0"))
            );
            assert!(
                elements
                    .iter()
                    .any(|element| element.key.as_deref() == Some("preview-overlay-overflow"))
            );
            let expected_title = if minimized {
                "MausBot (minimized)"
            } else {
                "MausBot"
            };
            assert!(
                elements
                    .iter()
                    .any(|element| element.text.as_deref() == Some(expected_title)),
                "title kept for minimized={minimized} fallback={fallback:?}"
            );
        }
    }

    #[test]
    fn overlay_fixture_has_cards_holes_regions_and_hidden_state() {
        let presentation = sample_presentation();
        assert_eq!(presentation.spec.cards.len(), 1);
        assert!(
            presentation.layout.overflow_rect.is_some(),
            "overflow copy laid out"
        );
        let regions = interactive_regions(&presentation);
        assert_eq!(regions.len(), 2, "one card body and one close target");
        assert_eq!(regions[0], presentation.layout.cards[0].card);
        assert_eq!(regions[1], presentation.layout.cards[0].close);
        let overflow = presentation.layout.overflow_rect.expect("overflow rect");
        assert!(
            !regions.contains(&overflow),
            "overflow copy is not an input region"
        );
        // The headless fixture builds the overlay view state without any
        // window, HWND or DWM call.
        let view: fn(&PreviewOverlayState, &mut Cx<PreviewOverlayState>) -> El =
            preview_overlay_view;
        let _ = view;
        let mut state =
            PreviewOverlayState::headless(presentation.clone(), SharedAppIconBook::default());
        assert!(state.visible);
        assert!(state.presentation.is_some());
        state.emit(OverlayAction::Activate(presentation.spec.cards[0].window));
        state.hide();
        assert!(!state.visible);
        assert!(state.presentation.is_none());
        state.hide();
        assert!(
            !state.visible && state.presentation.is_none(),
            "repeated hide is idempotent"
        );
        state.set_presentation(presentation.clone());
        assert!(state.visible);
        state.set_presentation(presentation.clone());
        assert!(state.visible && state.presentation.is_some());
    }

    #[test]
    fn overlay_state_forwards_card_presses_to_its_sink() {
        let presentation = sample_presentation();
        let recorded = Arc::new(Mutex::new(Vec::new()));
        let sink_slot = Arc::clone(&recorded);
        let sink: Arc<dyn Fn(OverlayAction) + Send + Sync> = Arc::new(move |action| {
            sink_slot.lock().expect("action lock").push(action);
        });
        let state =
            PreviewOverlayState::new(presentation.clone(), SharedAppIconBook::default(), sink);
        let id = presentation.spec.cards[0].window;
        state.emit(OverlayAction::Activate(id));
        state.emit(OverlayAction::Close(id));
        state.emit(OverlayAction::Middle(id));
        assert_eq!(
            *recorded.lock().expect("action lock"),
            vec![
                OverlayAction::Activate(id),
                OverlayAction::Close(id),
                OverlayAction::Middle(id),
            ]
        );
    }
}
