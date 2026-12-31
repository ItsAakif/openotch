//! The gated Capture tab: Screenshot, honest disabled Snip and Record, six
//! quick-launch slots and the recent captures row.
//!
//! Shown only while `extras.capture_tools` is on. The state owns the last
//! recent captures with their uploaded thumbnails, the result notice and the
//! bounded worker channels. The view is pure: it reads the state and sends
//! commands on press. The platform worker grabs the screen, encodes the PNG and
//! scans the captures folder off the UI thread; `notch::poll` drains its events
//! non-blocking and arms a short wake only while a request is in flight, so an
//! idle panel schedules no timer of its own. Snip and Record stay visibly
//! disabled with their honest reasons because no snip overlay or recorder port
//! exists.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError};
use std::sync::{Arc, Mutex};

use openotch_platform::capture::{CaptureCommand, CaptureEvent, CaptureItem, CaptureThumb};
use openotch_ui::art::{Artwork, ArtworkCache};
use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{El, Icon, TextStyle, Tx, col, el, icon, row, text};
use openotch_ui::{icons_ios, icons_material, ios_tokens, tokens};

use crate::notch::{NotchState, PanelTab};

use super::{footer_hint, themed_glyph};

/// Quick-launch slots shown in the grid; the first six saved links fill them.
pub const QUICK_LAUNCH_SLOTS: usize = 6;
/// Recent capture chips drawn in the row.
pub const MAX_RECENT_CHIPS: usize = 4;
/// Notice shown when a request has no worker to answer it.
const SERVICE_NOT_RUNNING: &str = "Capture service is not running";
/// Gap between the capture rows.
const CAPTURE_GAP: f32 = 4.0;
/// Height of the Screenshot, Snip and Record pills.
const ACTION_HEIGHT: f32 = 32.0;
/// Corner radius of an action pill.
const ACTION_RADIUS: f32 = 16.0;
/// Gap between action pills.
const ACTION_GAP: f32 = 8.0;
/// Height of a quick-launch slot.
const SLOT_HEIGHT: f32 = 56.0;
/// Gap between quick-launch slots.
const SLOT_GAP: f32 = 8.0;
/// Corner radius of a quick-launch slot.
const SLOT_RADIUS: f32 = 14.0;
/// Size of the leading mark tile inside a filled quick-launch slot.
const SLOT_MARK_SIZE: f32 = 22.0;
/// Corner radius of a slot mark tile.
const SLOT_MARK_RADIUS: f32 = 7.0;
/// Height of a recent capture chip.
const CHIP_HEIGHT: f32 = 32.0;
/// Corner radius of a recent capture chip.
const CHIP_RADIUS: f32 = 10.0;
/// Thumbnail width inside a recent capture chip.
const CHIP_THUMB_WIDTH: f32 = 36.0;
/// Thumbnail height inside a recent capture chip.
const CHIP_THUMB_HEIGHT: f32 = 22.0;
/// Corner radius of a recent capture thumbnail.
const CHIP_THUMB_RADIUS: f32 = 6.0;
/// Diameter of the red Record dot.
const RECORD_DOT_SIZE: f32 = 8.0;
/// Action pill label style (13 pt semibold).
const ACTION_TEXT: TextStyle = TextStyle::new(13.0, 600.0);
/// Section caption style (12 pt medium).
const SECTION_TEXT: TextStyle = TextStyle::new(12.0, 500.0);
/// Slot caption style (11 pt medium).
const SLOT_TEXT: TextStyle = TextStyle::new(11.0, 500.0);
/// Recent capture name style (11 pt medium).
const CHIP_TEXT: TextStyle = TextStyle::new(11.0, 500.0);

/// An original Openotch scissors glyph for the disabled Snip pill.
const SNIP_ICON: Icon = Icon::svg(
    "openotch-snip",
    r#"<svg viewBox="0 0 24 24"><g fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><circle cx="6.5" cy="17.5" r="2.6"/><circle cx="17.5" cy="17.5" r="2.6"/><path d="M8.4 15.6 17 4M15.6 15.6 7 4"/></g></svg>"#,
);

/// Which capture request is still pending, if any.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CaptureBusy {
    /// No request is pending.
    #[default]
    Idle,
    /// A recent-captures scan is in flight.
    Refreshing,
    /// A screen capture is in flight.
    Capturing,
}

impl CaptureBusy {
    /// Whether any request is pending.
    #[must_use]
    pub const fn is_busy(self) -> bool {
        !matches!(self, Self::Idle)
    }
}

/// One recent capture shown in the Capture tab.
#[derive(Clone, Debug)]
pub struct RecentCapture {
    /// File name shown truncated on the chip.
    pub name: String,
    /// Full path opened on press.
    pub path: PathBuf,
    /// Uploaded thumbnail, when the worker decoded one.
    pub thumb: Option<Artwork>,
}

/// The Capture tab state carried on [`NotchState`].
///
/// The command sender and event receiver are `None` until the app attaches a
/// worker, and headless scenes leave them `None` and render fixture data. The
/// receiver is shared through an `Arc` so cloning [`NotchState`] keeps one
/// queue; only the UI thread drains it.
#[derive(Clone, Debug, Default)]
pub struct CapturePanelState {
    /// Recent captures, newest first.
    pub recent: Vec<RecentCapture>,
    /// Last result or error line, shown keyed `capture-notice`.
    pub notice: Option<String>,
    /// Whether [`Self::notice`] reports a failure.
    pub notice_error: bool,
    /// The request currently in flight, or [`CaptureBusy::Idle`].
    pub busy: CaptureBusy,
    /// Whether the open Capture tab already asked for its one refresh.
    pub refresh_requested: bool,
    /// Forwards commands to the capture worker; `None` when no worker runs.
    pub command_tx: Option<SyncSender<CaptureCommand>>,
    /// Bounded worker events, drained non-blocking in `notch::poll`.
    pub event_rx: Arc<Mutex<Option<Receiver<CaptureEvent>>>>,
    /// Why the worker could not start, so one failure is not retried forever.
    pub service_error: Option<String>,
}

impl CapturePanelState {
    /// Attach a started worker's command sender and event receiver.
    pub fn attach(
        &mut self,
        command_tx: SyncSender<CaptureCommand>,
        event_rx: Receiver<CaptureEvent>,
    ) {
        self.command_tx = Some(command_tx);
        *self
            .event_rx
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(event_rx);
        self.service_error = None;
        self.busy = CaptureBusy::Idle;
        self.refresh_requested = false;
    }

    /// Keep the worker attached exactly while `enabled` is true.
    ///
    /// With the gate off this spawns nothing and drops any attached channels so
    /// the worker exits; with the gate on and no worker attached it calls
    /// `start` once and remembers a failure instead of retrying every frame.
    /// Returns whether the attachment changed.
    pub fn ensure_service(
        &mut self,
        enabled: bool,
        start: impl FnOnce() -> Result<(SyncSender<CaptureCommand>, Receiver<CaptureEvent>), String>,
    ) -> bool {
        if !enabled {
            let had = self.command_tx.is_some();
            if had {
                self.command_tx = None;
                *self
                    .event_rx
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
            }
            self.service_error = None;
            self.busy = CaptureBusy::Idle;
            self.refresh_requested = false;
            return had;
        }
        if self.command_tx.is_some() || self.service_error.is_some() {
            return false;
        }
        match start() {
            Ok((tx, rx)) => {
                self.attach(tx, rx);
                true
            }
            Err(error) => {
                let message = format!("Capture service unavailable: {error}");
                self.service_error = Some(error);
                self.set_notice(message, true)
            }
        }
    }

    /// Queue one command on the attached worker; sets the pending label.
    ///
    /// Returns whether the visible state changed. Without a live worker the
    /// panel says so honestly instead of pretending the request ran.
    pub fn send(&mut self, command: CaptureCommand) -> bool {
        let failed = match &self.command_tx {
            Some(tx) => match tx.try_send(command) {
                Ok(()) => false,
                Err(std::sync::mpsc::TrySendError::Full(_)) => {
                    return self.set_notice(
                        String::from("The capture worker is busy; try again in a moment"),
                        true,
                    );
                }
                Err(std::sync::mpsc::TrySendError::Disconnected(_)) => true,
            },
            None => {
                self.busy = CaptureBusy::Idle;
                return self.set_notice(String::from(SERVICE_NOT_RUNNING), true);
            }
        };
        if failed {
            self.command_tx = None;
            self.busy = CaptureBusy::Idle;
            return self.set_notice(String::from(SERVICE_NOT_RUNNING), true);
        }
        self.busy = match command {
            CaptureCommand::Screenshot => CaptureBusy::Capturing,
            CaptureCommand::Refresh => CaptureBusy::Refreshing,
        };
        if command == CaptureCommand::Screenshot {
            self.notice = None;
            self.notice_error = false;
        }
        true
    }

    /// Ask the worker for one screen capture.
    pub fn request_screenshot(&mut self) -> bool {
        self.send(CaptureCommand::Screenshot)
    }

    /// Ask the worker for the latest captures.
    pub fn request_refresh(&mut self) -> bool {
        self.send(CaptureCommand::Refresh)
    }

    /// Drain every queued worker event without blocking.
    ///
    /// Uploads any new thumbnails into `art_cache`. Returns whether any event
    /// was applied. Callers run this from `notch::poll` only while the gate is
    /// on; a closed worker channel drops the dead receiver and clears the busy
    /// label.
    pub fn drain(&mut self, art_cache: &mut Option<ArtworkCache>) -> bool {
        let mut changed = false;
        let slot = Arc::clone(&self.event_rx);
        let mut guard = slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut disconnected = false;
        while let Some(rx) = guard.as_ref() {
            match rx.try_recv() {
                Ok(event) => {
                    self.apply(event, art_cache);
                    changed = true;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    disconnected = true;
                    break;
                }
            }
        }
        if disconnected {
            *guard = None;
            self.command_tx = None;
            self.busy = CaptureBusy::Idle;
            changed = true;
        }
        changed
    }

    /// Apply one worker event to the visible state.
    fn apply(&mut self, event: CaptureEvent, art_cache: &mut Option<ArtworkCache>) {
        match event {
            CaptureEvent::Recent(items) => {
                self.recent = upload_recent(items, art_cache);
                if self.busy == CaptureBusy::Refreshing {
                    self.busy = CaptureBusy::Idle;
                }
            }
            CaptureEvent::Saved { name, recent } => {
                self.recent = upload_recent(recent, art_cache);
                let _ = self.set_notice(format!("Saved {name}"), false);
                self.busy = CaptureBusy::Idle;
            }
            CaptureEvent::Failed { operation, message } => {
                let _ =
                    self.set_notice(format!("Could not {}: {message}", operation.label()), true);
                self.busy = CaptureBusy::Idle;
            }
        }
    }

    /// Replace the notice line and report whether the visible text changed.
    fn set_notice(&mut self, message: String, error: bool) -> bool {
        if self.notice.as_deref() == Some(message.as_str()) && self.notice_error == error {
            return false;
        }
        self.notice = Some(message);
        self.notice_error = error;
        true
    }

    /// A deterministic scene fixture: no OS call and no worker channel.
    ///
    /// Four recent captures with small gradient thumbnails, newest first.
    #[must_use]
    pub fn scene_fixture() -> Self {
        let cache = ArtworkCache::detached();
        let names = [
            "shot-20261230-094108.png",
            "shot-20261230-093512.png",
            "shot-20261229-184026.png",
            "shot-20261229-161530.png",
        ];
        let recent = names
            .iter()
            .enumerate()
            .map(|(index, name)| {
                let (width, height, rgba) = fixture_thumb(index);
                RecentCapture {
                    name: String::from(*name),
                    path: PathBuf::from(*name),
                    thumb: Some(cache.upload(width, height, Arc::from(rgba))),
                }
            })
            .collect();
        Self {
            recent,
            ..Self::default()
        }
    }
}

/// Upload the worker's decoded thumbnails into the shared artwork cache.
fn upload_recent(
    items: Vec<CaptureItem>,
    art_cache: &mut Option<ArtworkCache>,
) -> Vec<RecentCapture> {
    items
        .into_iter()
        .map(|item| {
            let thumb = match (item.thumb, art_cache.as_ref()) {
                (
                    Some(CaptureThumb {
                        width,
                        height,
                        rgba,
                    }),
                    Some(cache),
                ) => Some(cache.upload(width, height, rgba)),
                _ => None,
            };
            RecentCapture {
                name: item.name,
                path: item.path,
                thumb,
            }
        })
        .collect()
}

/// A 64 x 36 gradient fixture thumbnail with a warm band, seeded per chip.
fn fixture_thumb(seed: usize) -> (u32, u32, Vec<u8>) {
    const WIDTH: u32 = 64;
    const HEIGHT: u32 = 36;
    let tints = [
        (0x5B_u8, 0xD7_u8, 0xE8_u8),
        (0xF2, 0xB4, 0x4C),
        (0x7C, 0xC4, 0xFF),
        (0xB9, 0xB6, 0xAE),
    ];
    let (tint_r, tint_g, tint_b) = tints[seed % tints.len()];
    let mut rgba = Vec::with_capacity((WIDTH * HEIGHT * 4) as usize);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let across = x as f32 / (WIDTH - 1) as f32;
            let down = y as f32 / (HEIGHT - 1) as f32;
            let mix = (across * 0.6 + down * 0.4).clamp(0.0, 1.0);
            let r = 0x18 as f32 + (f32::from(tint_r) - 0x18 as f32) * mix * 0.8;
            let g = 0x18 as f32 + (f32::from(tint_g) - 0x18 as f32) * mix * 0.8;
            let b = 0x1C as f32 + (f32::from(tint_b) - 0x1C as f32) * mix * 0.8;
            rgba.extend_from_slice(&[r as u8, g as u8, b as u8, 255]);
        }
    }
    (WIDTH, HEIGHT, rgba)
}

/// The Capture tab body: the three action pills, the six quick-launch slots and
/// the recent captures row.
pub(super) fn panel(state: &NotchState) -> El {
    col()
        .key("capture-panel")
        .w_full()
        .gap(CAPTURE_GAP)
        .child(action_row(state))
        .child(slot_grid(state))
        .child(recent_section(state))
}

/// The top row: Screenshot, then the honestly disabled Snip and Record pills.
fn action_row(state: &NotchState) -> El {
    let palette = state.palette();
    let camera = themed_glyph(state, &icons_material::CAMERA, &icons_ios::CAMERA_ICON);
    let working = state.capture.busy == CaptureBusy::Capturing;
    let shot_ink = if working {
        palette.outline_secondary
    } else {
        palette.outline
    };
    let (fill, rim) = if palette.no_border {
        (palette.hover, tokens::CARD_BORDER)
    } else {
        (ios_tokens::IOS_CAPTURE_FILL, ios_tokens::IOS_CAPTURE_RIM)
    };
    let screenshot = el()
        .key("capture-shot")
        .grow(1.0)
        .min_w(0.0)
        .h(ACTION_HEIGHT)
        .px(tokens::BUTTON_PILL_PADDING)
        .gap(tokens::CHIP_LABEL_GAP)
        .radius(ACTION_RADIUS)
        .fill(fill)
        .border(tokens::CARD_BORDER_WIDTH, rim)
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .items_center()
        .justify_center()
        .role("button")
        .label_static(if working { "Capturing" } else { "Screenshot" })
        .focusable(true)
        .disabled(working)
        .on_press(|state: &mut NotchState| {
            let _ = state.capture.request_screenshot();
        })
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .child(icon(camera, tokens::ICON_CHIP_GLYPH).color(shot_ink))
        .child(
            text(if working { "Capturing" } else { "Screenshot" })
                .font(ACTION_TEXT)
                .color(shot_ink),
        );
    row()
        .key("capture-actions")
        .w_full()
        .gap(ACTION_GAP)
        .items_center()
        .child(screenshot)
        .child(disabled_pill(
            state,
            "capture-snip",
            Some(&SNIP_ICON),
            "Snip",
            "Snip is not available yet",
            palette.outline_faint,
        ))
        .child(disabled_pill(
            state,
            "capture-record",
            None,
            "Record",
            "Screen recording is not available yet",
            palette.outline_faint,
        ))
}

/// One honestly disabled action pill: Snip (scissors) or Record (red dot).
fn disabled_pill(
    state: &NotchState,
    key: &'static str,
    glyph: Option<&'static Icon>,
    label: &'static str,
    reason: &'static str,
    ink: openotch_ui::rune::Color,
) -> El {
    let palette = state.palette();
    let mut pill = el()
        .key(key)
        .grow(1.0)
        .min_w(0.0)
        .h(ACTION_HEIGHT)
        .px(tokens::BUTTON_PILL_PADDING)
        .gap(tokens::CHIP_LABEL_GAP)
        .radius(ACTION_RADIUS)
        .fill(palette.raised)
        .items_center()
        .justify_center()
        .role("button")
        .label_static(reason)
        .focusable(false)
        .disabled(true);
    if let Some(glyph) = glyph {
        pill = pill.child(icon(glyph, tokens::ICON_CHIP_GLYPH).color(ink));
    } else {
        pill = pill.child(
            el().size(RECORD_DOT_SIZE, RECORD_DOT_SIZE)
                .radius(RECORD_DOT_SIZE / 2.0)
                .fill(tokens::ACCENT_RED.alpha(0.55)),
        );
    }
    pill.child(text(label).font(ACTION_TEXT).color(ink))
}

/// The six quick-launch slots: saved links fill from the front, the rest stay
/// dashed `+ Add` targets that open the Links panel to add one.
fn slot_grid(state: &NotchState) -> El {
    let mut grid = row()
        .key("capture-slots")
        .w_full()
        .gap(SLOT_GAP)
        .items_center();
    for index in 0..QUICK_LAUNCH_SLOTS {
        grid = grid.child(match state.links.links.get(index) {
            Some(link) => filled_slot(state, index, &link.title, &link.mark, &link.url),
            None => empty_slot(state, index),
        });
    }
    grid
}

/// One filled quick-launch slot: neutral glass with a mark tile and the title.
fn filled_slot(state: &NotchState, index: usize, title: &str, mark: &str, url: &str) -> El {
    let palette = state.palette();
    let url = url.to_string();
    let (fill, rim) = if palette.no_border {
        (palette.hover, tokens::CARD_BORDER)
    } else {
        (ios_tokens::IOS_CAPTURE_FILL, ios_tokens::IOS_CAPTURE_RIM)
    };
    el().key(format!("capture-slot-{index}"))
        .grow(1.0)
        .min_w(0.0)
        .h(SLOT_HEIGHT)
        .px(6.0)
        .py(6.0)
        .radius(SLOT_RADIUS)
        .fill(fill)
        .border(tokens::CARD_BORDER_WIDTH, rim)
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
        .role("button")
        .label(format!("Open {title}"))
        .focusable(true)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .on_press_tx(move |_state: &mut NotchState, tx: &mut Tx| {
            // The saved address was validated as http/https on entry; a
            // rejection by Rune opens nothing and leaves the slot intact.
            let _ = tx.open_url(&url);
        })
        .child(
            col()
                .w_full()
                .items_center()
                .gap(3.0)
                .child(
                    el().size(SLOT_MARK_SIZE, SLOT_MARK_SIZE)
                        .radius(SLOT_MARK_RADIUS)
                        .fill(palette.raised)
                        .center()
                        .child(
                            text(mark.to_string())
                                .font(SLOT_TEXT)
                                .color(palette.outline),
                        ),
                )
                .child(
                    text(title.to_string())
                        .key(format!("capture-slot-title-{index}"))
                        .w_full()
                        .font(SLOT_TEXT)
                        .color(palette.outline_secondary)
                        .truncate(),
                ),
        )
}

/// One empty quick-launch slot: a dashed glass square with `+ Add`.
fn empty_slot(state: &NotchState, index: usize) -> El {
    let palette = state.palette();
    let dash = if palette.no_border {
        tokens::DASH_BORDER
    } else {
        ios_tokens::IOS_DASH_RIM
    };
    el().key(format!("capture-slot-{index}"))
        .grow(1.0)
        .min_w(0.0)
        .h(SLOT_HEIGHT)
        .radius(SLOT_RADIUS)
        .fill(palette.raised)
        .border(tokens::CARD_BORDER_WIDTH, dash)
        .border_dash(tokens::DASH_ON, tokens::DASH_OFF)
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .center()
        .role("button")
        .label_static("Add quick launch")
        .focusable(true)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .on_press_tx(|state: &mut NotchState, tx: &mut Tx| {
            state.panel = PanelTab::Links;
            state.links.begin();
            tx.focus_when_shown("links-input", true);
        })
        .child(
            col()
                .items_center()
                .justify_center()
                .gap(2.0)
                .child(
                    icon(&icons_material::PLUS, tokens::CHIP_LABEL_GLYPH)
                        .color(palette.outline_secondary),
                )
                .child(text("Add").font(SLOT_TEXT).color(palette.outline_secondary)),
        )
}

/// The recent captures caption and chip row.
fn recent_section(state: &NotchState) -> El {
    let palette = state.palette();
    let caption = if state.capture.busy == CaptureBusy::Refreshing {
        "Recent captures (refreshing)"
    } else {
        "Recent captures"
    };
    let body = if state.capture.recent.is_empty() {
        row()
            .key("capture-recent-empty")
            .w_full()
            .h(CHIP_HEIGHT)
            .px(tokens::CONTROL_PADDING)
            .radius(CHIP_RADIUS)
            .fill(palette.raised)
            .items_center()
            .child(
                text("No captures yet. Press Screenshot to take one.")
                    .font(SECTION_TEXT)
                    .color(palette.outline_secondary),
            )
    } else {
        let mut chips = row()
            .key("capture-recent-row")
            .w_full()
            .gap(CAPTURE_GAP)
            .items_center();
        for (index, item) in state
            .capture
            .recent
            .iter()
            .take(MAX_RECENT_CHIPS)
            .enumerate()
        {
            chips = chips.child(recent_chip(state, index, item));
        }
        chips
    };
    col()
        .key("capture-recent")
        .w_full()
        .gap(4.0)
        .child(
            text(caption)
                .font(SECTION_TEXT)
                .color(palette.outline_secondary),
        )
        .child(body)
}

/// One recent capture chip: a rounded thumbnail (or neutral file glyph) and the
/// truncated file name; pressing it opens the PNG in the default app.
fn recent_chip(state: &NotchState, index: usize, item: &RecentCapture) -> El {
    let palette = state.palette();
    let path = item.path.clone();
    let name = item.name.clone();
    let thumb = match &item.thumb {
        Some(art) => el()
            .key(format!("capture-thumb-{index}"))
            .size(CHIP_THUMB_WIDTH, CHIP_THUMB_HEIGHT)
            .radius(CHIP_THUMB_RADIUS)
            .clip_rounded(CHIP_THUMB_RADIUS)
            .child(art.el().w_full().h_full()),
        None => el()
            .key(format!("capture-thumb-{index}"))
            .size(CHIP_THUMB_WIDTH, CHIP_THUMB_HEIGHT)
            .radius(CHIP_THUMB_RADIUS)
            .clip_rounded(CHIP_THUMB_RADIUS)
            .fill(palette.hover)
            .center()
            .child(
                icon(
                    themed_glyph(state, &icons_material::FILE, &icons_ios::FILE_ICON),
                    tokens::CHIP_LABEL_GLYPH,
                )
                .color(palette.outline_secondary),
            ),
    };
    let (fill, rim) = if palette.no_border {
        (palette.hover, tokens::CARD_BORDER)
    } else {
        (ios_tokens::IOS_CAPTURE_FILL, ios_tokens::IOS_CAPTURE_RIM)
    };
    el().key(format!("capture-recent-{index}"))
        .grow(1.0)
        .min_w(0.0)
        .h(CHIP_HEIGHT)
        .px(6.0)
        .gap(6.0)
        .radius(CHIP_RADIUS)
        .fill(fill)
        .border(tokens::CARD_BORDER_WIDTH, rim)
        .hover(tokens::TILE_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .items_center()
        .role("button")
        .label(format!("Open {name}"))
        .focusable(true)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .on_press_tx(move |_state: &mut NotchState, tx: &mut Tx| {
            // A capture removed after the scan opens nothing; the list stands.
            let _ = tx.open_path(&path);
        })
        .child(thumb)
        .child(
            text(name)
                .key(format!("capture-name-{index}"))
                .grow(1.0)
                .min_w(0.0)
                .font(CHIP_TEXT)
                .color(palette.outline)
                .truncate(),
        )
}

/// The Capture footer: the last notice (or the default hint) on the left and
/// the honest unavailable line on the right.
pub(super) fn footer(state: &NotchState) -> El {
    let capture = &state.capture;
    let (line, color) = if let Some(notice) = &capture.notice {
        (
            notice.clone(),
            if capture.notice_error {
                tokens::ACCENT_RED
            } else {
                tokens::TEXT_SECONDARY
            },
        )
    } else if capture.busy == CaptureBusy::Capturing {
        (
            String::from("Capturing the screen..."),
            tokens::TEXT_SECONDARY,
        )
    } else {
        (
            String::from("Screenshots save to your captures folder"),
            tokens::TEXT_SECONDARY,
        )
    };
    footer_hint()
        .child(
            text(line)
                .key("capture-notice")
                .font(tokens::STATUS_TEXT)
                .color(color)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(
            text("Snip and recording unavailable")
                .font(tokens::CAPTION_TEXT)
                .color(tokens::TEXT_FAINT),
        )
}

/// The Haze shell around the Capture body: content band and bottom rail.
pub(super) fn haze_view(state: &NotchState) -> El {
    let body = col()
        .w_full()
        .h_full()
        .padding(tokens::HAZE_PANEL_PADDING)
        .pt(tokens::HAZE_PANEL_PADDING_TOP)
        .pb(tokens::HAZE_PANEL_PADDING)
        .gap(tokens::HAZE_SECTION_GAP)
        .child(panel(state).w_full().grow(1.0).min_h(0.0))
        .child(footer(state))
        .child(super::haze_rail(state));
    super::haze::with_sheet(state, body)
}

/// The Nothing shell around the Capture body: top rail, content and footer.
pub(super) fn nothing_view(state: &NotchState) -> El {
    col()
        .key("nothing-panel")
        .w_full()
        .h_full()
        .padding(tokens::NOTHING_PANEL_PADDING)
        .pt(tokens::NOTHING_PANEL_PADDING_TOP)
        .pb(tokens::NOTHING_PANEL_PADDING)
        .gap(tokens::NOTHING_PANEL_GAP)
        .transition_motion(tokens::NOTHING_FADE, tokens::NOTHING_FADE)
        .child(super::nothing_rail(state))
        .child(panel(state).w_full().grow(1.0).min_h(0.0))
        .child(footer(state))
}
