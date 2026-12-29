//! The gated Wallpaper settings page: folder, thumbnail grid, fit and set.
//!
//! Folder listing and thumbnail decoding run on a background loader thread;
//! setting the desktop picture and writing the fit registry run on background
//! setter threads. The state polls both reply channels only while a request is
//! outstanding, so a settled page arms no wake. The page is visible only while
//! `extras.wallpaper_picker` is on; the rail and page fall back to Extras when
//! the gate is off.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::Duration;

use openotch_platform::wallpaper::{self, Thumbnail, WallpaperError, WallpaperFit};
use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{
    Align, El, Key, Pixels, SurfaceFit, TextEdit, TextStyle, Tx, col, el, icon, row, text,
    text_input,
};
use openotch_ui::{components, icons, settings_tokens as st, tokens};

use super::SettingsWindowState;
use super::controls::{PillTone, label_gap, pill_button, section, section_label, segmented};
use super::pages::Page;
use super::rows::row_with_key;
use super::state::RESERVE_POLL_MS;

/// Maximum pictures listed from one folder.
const FOLDER_LIMIT: usize = 12;
/// Longest thumbnail edge requested from the platform decoder, in pixels.
const THUMBNAIL_EDGE: u32 = 256;
/// Thumbnail grid columns.
const GRID_COLUMNS: usize = 3;
/// Gap between thumbnail grid cards, in points.
const GRID_GAP: f32 = 12.0;
/// Width of one wallpaper card, in points.
const CARD_WIDTH: f32 = 150.0;
/// Height of one wallpaper card, in points.
const CARD_HEIGHT: f32 = 100.0;
/// Corner radius of one wallpaper card, in points.
const CARD_RADIUS: f32 = 12.0;
/// Horizontal padding inside one wallpaper card, in points.
const CARD_PADDING_X: f32 = 5.0;
/// Vertical padding inside one wallpaper card, in points.
const CARD_PADDING_Y: f32 = 4.0;
/// Gap between a card thumbnail and its filename, in points.
const CARD_GAP: f32 = 2.0;
/// Width of the thumbnail area inside a card, in points.
const CARD_IMAGE_WIDTH: f32 = 140.0;
/// Height of the thumbnail area inside a card, in points.
const CARD_IMAGE_HEIGHT: f32 = 76.0;
/// Corner radius of the thumbnail area, in points.
const CARD_IMAGE_RADIUS: f32 = 8.0;
/// Width of the accent border on the current wallpaper card, in points.
const CARD_CURRENT_BORDER: f32 = 2.0;
/// Box of the placeholder glyph shown when a thumbnail cannot decode.
const CARD_PLACEHOLDER_GLYPH: f32 = 20.0;
/// Filename type inside a card: caption scale, 11 / 500.
const CARD_NAME_TEXT: TextStyle = TextStyle::new(11.0, 500.0);
/// Width of the folder input field, in points.
const FOLDER_INPUT_WIDTH: f32 = 300.0;
/// Gap between the folder input and the Refresh button, in points.
const FOLDER_CONTROL_GAP: f32 = 8.0;

/// One decoded picture on the Wallpaper grid.
#[derive(Clone, Debug)]
pub struct WallpaperCard {
    /// Full path to the picture file.
    pub path: PathBuf,
    /// File name shown under the thumbnail.
    pub name: String,
    /// Decoded RGBA thumbnail; `None` draws a selectable placeholder card.
    pub thumbnail: Option<Pixels>,
}

/// What the Wallpaper page currently knows about its folder.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum WallpaperLoad {
    /// No folder load has started yet for this window.
    #[default]
    Idle,
    /// A loader worker is listing and decoding the folder.
    Loading {
        /// The folder being loaded.
        folder: PathBuf,
    },
    /// The folder finished loading and holds pictures.
    Loaded {
        /// The loaded folder.
        folder: PathBuf,
    },
    /// The folder finished loading and holds no supported pictures.
    Empty {
        /// The loaded folder.
        folder: PathBuf,
    },
    /// The folder could not be read.
    Failed {
        /// The folder that failed.
        folder: PathBuf,
        /// The typed error text shown on the page.
        reason: String,
    },
}

/// The status notice line: the set confirmation or a typed error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WallpaperNotice {
    /// The desktop wallpaper was set.
    Set,
    /// The wallpaper or fit write failed with this text.
    Error(String),
}

impl WallpaperNotice {
    /// The visible status line for this notice.
    #[must_use]
    pub fn text(&self) -> &str {
        match self {
            Self::Set => "Wallpaper set",
            Self::Error(reason) => reason,
        }
    }
}

/// Reply from a folder load: decoded pictures or a typed folder error.
pub type WallpaperLoadReply = Result<Vec<LoadedWallpaper>, WallpaperError>;
/// Reply from a wallpaper set or fit write: success or a typed error.
pub type WallpaperWriteReply = Result<(), WallpaperError>;

/// One picture listed from a folder with its decoded thumbnail when available.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadedWallpaper {
    /// Full path to the picture file.
    pub path: PathBuf,
    /// File name shown under the thumbnail.
    pub name: String,
    /// Decoded RGBA thumbnail; `None` when the file could not decode.
    pub thumbnail: Option<Thumbnail>,
}

/// A folder load handed to a worker whose reply has not arrived yet.
pub struct WallpaperLoadPending {
    /// The folder being loaded.
    pub folder: PathBuf,
    /// The worker's reply, settled by `poll_wallpaper`.
    pub reply: Receiver<WallpaperLoadReply>,
}

/// A wallpaper set handed to a worker whose reply has not arrived yet.
pub struct WallpaperSetPending {
    /// The picture being set.
    pub path: PathBuf,
    /// The worker's reply, settled by `poll_wallpaper`.
    pub reply: Receiver<WallpaperWriteReply>,
}

/// Runs wallpaper folder loads and desktop writes away from the UI thread.
///
/// The live implementation spawns short workers around the platform calls;
/// tests inject a fake that records requests and replies on the same channel.
pub trait WallpaperBackend: Send + Sync {
    /// List `folder`, decode one thumbnail per picture and deliver one reply.
    fn load(&self, folder: PathBuf, reply: Sender<WallpaperLoadReply>);
    /// Set `path` as the desktop wallpaper with `fit` and deliver the result.
    fn set(&self, path: PathBuf, fit: WallpaperFit, reply: Sender<WallpaperWriteReply>);
    /// Write the desktop fit registry value and deliver the result.
    fn apply_fit(&self, fit: WallpaperFit, reply: Sender<WallpaperWriteReply>);
    /// The current desktop wallpaper path, when the platform can read it.
    fn current(&self) -> Option<PathBuf> {
        None
    }
    /// The folder shown before the user chooses one.
    fn default_folder(&self) -> PathBuf {
        default_wallpaper_folder(self.current().as_deref())
    }
}

/// Live backend: spawns one named worker per request around the platform calls.
#[derive(Clone, Copy, Debug, Default)]
pub struct LiveWallpaperBackend;

impl WallpaperBackend for LiveWallpaperBackend {
    fn load(&self, folder: PathBuf, reply: Sender<WallpaperLoadReply>) {
        let fallback_reply = reply.clone();
        let fallback_folder = folder.clone();
        let spawned = std::thread::Builder::new()
            .name(String::from("openotch-wallpaper-load"))
            .spawn(move || {
                let result = load_folder(&folder);
                // The settings window may have closed or changed folder; the reply is dropped.
                let _ = reply.send(result);
            });
        if let Err(error) = spawned {
            eprintln!("openotch: wallpaper loader unavailable: {error}");
            // The page reports the typed failure in its status line.
            let _ = fallback_reply.send(Err(WallpaperError::Io {
                path: fallback_folder,
                message: format!("worker unavailable: {error}"),
            }));
        }
    }

    fn set(&self, path: PathBuf, fit: WallpaperFit, reply: Sender<WallpaperWriteReply>) {
        let fallback_reply = reply.clone();
        let fallback_path = path.clone();
        let spawned = std::thread::Builder::new()
            .name(String::from("openotch-wallpaper-set"))
            .spawn(move || {
                let result =
                    wallpaper::apply_fit(fit).and_then(|()| wallpaper::set_wallpaper(&path, fit));
                // The settings window may have closed; the desktop change still stands.
                let _ = reply.send(result);
            });
        if let Err(error) = spawned {
            eprintln!("openotch: wallpaper setter unavailable: {error}");
            let _ = fallback_reply.send(Err(WallpaperError::Io {
                path: fallback_path,
                message: format!("worker unavailable: {error}"),
            }));
        }
    }

    fn apply_fit(&self, fit: WallpaperFit, reply: Sender<WallpaperWriteReply>) {
        let fallback_reply = reply.clone();
        let spawned = std::thread::Builder::new()
            .name(String::from("openotch-wallpaper-fit"))
            .spawn(move || {
                let result = wallpaper::apply_fit(fit);
                // The settings window may have closed; the registry write still stands.
                let _ = reply.send(result);
            });
        if let Err(error) = spawned {
            eprintln!("openotch: wallpaper fit writer unavailable: {error}");
            let _ = fallback_reply.send(Err(WallpaperError::Io {
                path: PathBuf::from("wallpaper fit"),
                message: format!("worker unavailable: {error}"),
            }));
        }
    }

    fn current(&self) -> Option<PathBuf> {
        wallpaper::current()
    }
}

/// List and decode one folder on the caller's worker thread.
fn load_folder(folder: &Path) -> WallpaperLoadReply {
    let images = wallpaper::list_images(folder, FOLDER_LIMIT)?;
    let mut loaded = Vec::with_capacity(images.len());
    for image in images {
        // A decode failure leaves a selectable placeholder card with the filename.
        let thumbnail = wallpaper::thumbnail(&image.path, THUMBNAIL_EDGE).ok();
        loaded.push(LoadedWallpaper {
            path: image.path,
            name: image.name,
            thumbnail,
        });
    }
    Ok(loaded)
}

/// The backend for a new settings window.
///
/// Live runs get the platform worker; headless snapshots leave it unset so a
/// scene render never spawns a loader thread.
pub(super) fn default_wallpaper_backend() -> Option<Arc<dyn WallpaperBackend>> {
    if openotch_ui::rune::is_headless() {
        None
    } else {
        Some(Arc::new(LiveWallpaperBackend))
    }
}

/// The default picture folder: the current wallpaper's parent when it exists,
/// otherwise `%WINDIR%\Web\Wallpaper`.
pub(super) fn default_wallpaper_folder(current: Option<&Path>) -> PathBuf {
    if let Some(parent) = current
        .and_then(Path::parent)
        .filter(|parent| parent.is_dir())
    {
        return parent.to_path_buf();
    }
    let windows =
        std::env::var_os("WINDIR").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    windows.join("Web").join("Wallpaper")
}

/// Compare two paths as Windows does: case-insensitive ASCII.
fn same_path(left: &Path, right: &Path) -> bool {
    left.to_string_lossy()
        .eq_ignore_ascii_case(&right.to_string_lossy())
}

/// Convert a loaded picture to a grid card, uploading its RGBA thumbnail.
fn card_from_loaded(loaded: LoadedWallpaper) -> WallpaperCard {
    let thumbnail = loaded.thumbnail.map(|thumb| {
        let pixels = Pixels::new();
        pixels.set(thumb.width, thumb.height, thumb.rgba);
        pixels
    });
    WallpaperCard {
        path: loaded.path,
        name: loaded.name,
        thumbnail,
    }
}

impl SettingsWindowState {
    /// Poll the wallpaper loader and writer channels while the page is active.
    ///
    /// Arms the shared worker-settle wake only while a reply is outstanding, so
    /// a settled page arms nothing. Leaving the page or turning the gate off
    /// drops pending replies and returns a loading folder to `Idle`.
    pub(super) fn poll_wallpaper(&mut self, tx: &mut Tx) -> bool {
        let active =
            self.window_visible && self.extras.wallpaper_picker && self.page == Page::Wallpaper;
        if !active {
            return self.cancel_wallpaper_work();
        }
        let mut changed = self.ensure_wallpaper_started();
        if self.wallpaper_load_pending.is_some() {
            changed |= self.settle_wallpaper_load();
            if self.wallpaper_load_pending.is_some() {
                tx.wake_after(Duration::from_millis(RESERVE_POLL_MS));
            }
        }
        if self.wallpaper_set_pending.is_some() {
            changed |= self.settle_wallpaper_set();
            if self.wallpaper_set_pending.is_some() {
                tx.wake_after(Duration::from_millis(RESERVE_POLL_MS));
            }
        }
        if self.wallpaper_fit_pending.is_some() {
            changed |= self.settle_wallpaper_fit();
            if self.wallpaper_fit_pending.is_some() {
                tx.wake_after(Duration::from_millis(RESERVE_POLL_MS));
            }
        }
        changed
    }

    /// Drop pending wallpaper replies when the page or window is no longer active.
    pub(super) fn cancel_wallpaper_work(&mut self) -> bool {
        let mut changed = false;
        if self.wallpaper_load_pending.take().is_some() {
            changed = true;
        }
        if matches!(self.wallpaper_load, WallpaperLoad::Loading { .. }) {
            self.wallpaper_load = WallpaperLoad::Idle;
            changed = true;
        }
        if self.wallpaper_set_pending.take().is_some() {
            changed = true;
        }
        if self.wallpaper_fit_pending.take().is_some() {
            changed = true;
        }
        changed
    }

    /// Start the first folder load once when the gated page is entered.
    fn ensure_wallpaper_started(&mut self) -> bool {
        if self.wallpaper_load != WallpaperLoad::Idle {
            return false;
        }
        let current = self
            .wallpaper_backend
            .as_ref()
            .and_then(|backend| backend.current());
        if let Some(current) = current {
            self.wallpaper_current = Some(current);
        }
        let folder = self.wallpaper_folder_or_default();
        self.begin_wallpaper_load(folder)
    }

    /// The typed folder, or the backend's default with the field filled in.
    fn wallpaper_folder_or_default(&mut self) -> PathBuf {
        let typed = self.wallpaper_folder_input.text.trim().to_owned();
        if !typed.is_empty() {
            if self.wallpaper_folder_input.text != typed {
                self.wallpaper_folder_input = TextEdit::new(typed.as_str());
            }
            return PathBuf::from(typed);
        }
        let folder = self.wallpaper_backend.as_ref().map_or_else(
            || default_wallpaper_folder(None),
            |backend| backend.default_folder(),
        );
        let text = folder.display().to_string();
        if self.wallpaper_folder_input.text != text {
            self.wallpaper_folder_input = TextEdit::new(text);
        }
        folder
    }

    /// Start one loader request for `folder`, replacing any older request.
    pub(super) fn begin_wallpaper_load(&mut self, folder: PathBuf) -> bool {
        self.wallpaper_load_pending = None;
        self.wallpaper_cards.clear();
        self.wallpaper_notice = None;
        let Some(backend) = self.wallpaper_backend.clone() else {
            self.wallpaper_load = WallpaperLoad::Failed {
                folder,
                reason: WallpaperError::Unavailable.to_string(),
            };
            return true;
        };
        let (tx, rx) = mpsc::channel();
        self.wallpaper_load_pending = Some(WallpaperLoadPending {
            folder: folder.clone(),
            reply: rx,
        });
        self.wallpaper_load = WallpaperLoad::Loading {
            folder: folder.clone(),
        };
        backend.load(folder, tx);
        true
    }

    /// Reload the current folder, or the default folder when the field is empty.
    pub fn refresh_wallpaper(&mut self) -> bool {
        let folder = self.wallpaper_folder_or_default();
        self.begin_wallpaper_load(folder)
    }

    /// Commit the folder field: load the typed folder when it changed.
    pub fn commit_wallpaper_folder(&mut self) -> bool {
        let folder = self.wallpaper_folder_or_default();
        let already_shown = match &self.wallpaper_load {
            WallpaperLoad::Loading { folder: active }
            | WallpaperLoad::Loaded { folder: active }
            | WallpaperLoad::Empty { folder: active } => same_path(active, &folder),
            WallpaperLoad::Idle | WallpaperLoad::Failed { .. } => false,
        };
        if already_shown {
            return false;
        }
        self.begin_wallpaper_load(folder)
    }

    /// Select the wallpaper fit; writes the desktop registry through the backend.
    pub fn set_wallpaper_fit(&mut self, fit: WallpaperFit) -> bool {
        if self.wallpaper_fit == fit {
            return false;
        }
        self.wallpaper_fit = fit;
        self.wallpaper_fit_pending = None;
        if let Some(backend) = self.wallpaper_backend.clone() {
            let (tx, rx) = mpsc::channel();
            self.wallpaper_fit_pending = Some(rx);
            backend.apply_fit(fit, tx);
        }
        true
    }

    /// Set `path` as the desktop wallpaper with the selected fit.
    pub fn choose_wallpaper(&mut self, path: PathBuf) -> bool {
        if self.wallpaper_set_pending.is_some() {
            return false;
        }
        let Some(backend) = self.wallpaper_backend.clone() else {
            self.wallpaper_notice = Some(WallpaperNotice::Error(
                WallpaperError::Unavailable.to_string(),
            ));
            return true;
        };
        let fit = self.wallpaper_fit;
        let (tx, rx) = mpsc::channel();
        self.wallpaper_set_pending = Some(WallpaperSetPending {
            path: path.clone(),
            reply: rx,
        });
        self.wallpaper_notice = None;
        backend.set(path, fit, tx);
        true
    }

    /// Reset the Wallpaper page fields for a full settings reset.
    pub(super) fn reset_wallpaper(&mut self) {
        self.wallpaper_fit = WallpaperFit::Fill;
        self.wallpaper_folder_input = TextEdit::default();
        self.wallpaper_load = WallpaperLoad::Idle;
        self.wallpaper_cards.clear();
        self.wallpaper_current = None;
        self.wallpaper_notice = None;
        self.wallpaper_load_pending = None;
        self.wallpaper_set_pending = None;
        self.wallpaper_fit_pending = None;
    }

    /// Apply a loader reply that has arrived; returns whether UI changed.
    fn settle_wallpaper_load(&mut self) -> bool {
        let Some(pending) = self.wallpaper_load_pending.as_ref() else {
            return false;
        };
        let folder = pending.folder.clone();
        let result = match pending.reply.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err(WallpaperError::Io {
                path: folder.clone(),
                message: String::from("the loader stopped"),
            }),
        };
        self.wallpaper_load_pending = None;
        match result {
            Ok(loaded) => {
                let cards: Vec<WallpaperCard> = loaded.into_iter().map(card_from_loaded).collect();
                let empty = cards.is_empty();
                self.wallpaper_cards = cards;
                self.wallpaper_load = if empty {
                    WallpaperLoad::Empty { folder }
                } else {
                    WallpaperLoad::Loaded { folder }
                };
            }
            Err(error) => {
                self.wallpaper_cards.clear();
                self.wallpaper_load = WallpaperLoad::Failed {
                    folder,
                    reason: error.to_string(),
                };
            }
        }
        true
    }

    /// Apply a setter reply that has arrived; returns whether UI changed.
    fn settle_wallpaper_set(&mut self) -> bool {
        let Some(pending) = self.wallpaper_set_pending.as_ref() else {
            return false;
        };
        let path = pending.path.clone();
        let result = match pending.reply.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err(WallpaperError::Io {
                path: path.clone(),
                message: String::from("the setter stopped"),
            }),
        };
        self.wallpaper_set_pending = None;
        match result {
            Ok(()) => {
                self.wallpaper_current = Some(path);
                self.wallpaper_notice = Some(WallpaperNotice::Set);
            }
            Err(error) => {
                self.wallpaper_notice = Some(WallpaperNotice::Error(error.to_string()));
            }
        }
        true
    }

    /// Apply a fit-registry reply that has arrived; returns whether UI changed.
    fn settle_wallpaper_fit(&mut self) -> bool {
        let Some(reply) = self.wallpaper_fit_pending.as_ref() else {
            return false;
        };
        let result = match reply.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err(WallpaperError::Io {
                path: PathBuf::from("wallpaper fit"),
                message: String::from("the fit writer stopped"),
            }),
        };
        self.wallpaper_fit_pending = None;
        if let Err(error) = result {
            self.wallpaper_notice = Some(WallpaperNotice::Error(error.to_string()));
        }
        true
    }
}

/// The Wallpaper page body: folder card, thumbnail grid, fit control, notice.
pub(super) fn view(state: &SettingsWindowState) -> El {
    let mut page = col()
        .key("settings-wallpaper-page")
        .w_full()
        .gap(st::SECTION_GAP)
        .child(section(
            "Pictures",
            vec![folder_row(state), status_row(state)],
        ));
    if let Some(grid) = grid_section(state) {
        page = page.child(grid);
    }
    page = page.child(section("Fit", vec![fit_row(state)]));
    if let Some(notice) = notice_line(state) {
        page = page.child(notice);
    }
    page
}

/// The Pictures folder row: a single-line path input and the Refresh button.
fn folder_row(state: &SettingsWindowState) -> El {
    let input = text_input(&state.wallpaper_folder_input, st::TEXT_INPUT_TEXT)
        .key("settings-wallpaper-folder")
        .size(FOLDER_INPUT_WIDTH, st::TEXT_INPUT_HEIGHT)
        .radius(st::TEXT_INPUT_RADIUS)
        .fill(st::TEXT_INPUT_FILL)
        .border(st::CARD_BORDER_WIDTH, st::CARD_BORDER)
        .px(st::TEXT_INPUT_PADDING_X)
        .single_line()
        .align_y(Align::Center)
        .placeholder("Pictures folder", tokens::TEXT_FAINT)
        .label_static("Pictures folder")
        .on_edit(|s: &mut SettingsWindowState| &mut s.wallpaper_folder_input)
        .on_input_key(|s: &mut SettingsWindowState, event, _tx| {
            if event.key != Key::Enter {
                return false;
            }
            s.commit_wallpaper_folder();
            true
        })
        .on_focus_change(|s: &mut SettingsWindowState, focused, _tx| {
            if !focused {
                s.commit_wallpaper_folder();
            }
        });
    let refresh = pill_button(
        "settings-wallpaper-refresh",
        "Refresh",
        "Refresh pictures",
        true,
        PillTone::Neutral,
    )
    .on_press(|s: &mut SettingsWindowState| {
        s.refresh_wallpaper();
    });
    row_with_key(
        "pictures-folder",
        "Pictures folder",
        "Choose a folder of your own pictures",
        row()
            .gap(FOLDER_CONTROL_GAP)
            .items_center()
            .child(input)
            .child(refresh),
    )
}

/// The loading, count, empty or error line under the folder row.
fn status_row(state: &SettingsWindowState) -> El {
    let (message, is_error) = status_line(state);
    row().w_full().py(st::ROW_PADDING_Y).items_center().child(
        text(message)
            .key("settings-wallpaper-status")
            .font(st::ROW_DESCRIPTION_TEXT)
            .color(if is_error {
                tokens::ACCENT_RED
            } else {
                tokens::TEXT_SECONDARY
            })
            .wrap(),
    )
}

/// The status line text and whether it is an error.
fn status_line(state: &SettingsWindowState) -> (String, bool) {
    match &state.wallpaper_load {
        WallpaperLoad::Idle | WallpaperLoad::Loading { .. } => {
            (String::from("Loading pictures..."), false)
        }
        WallpaperLoad::Empty { .. } => (String::from("No pictures in this folder"), false),
        WallpaperLoad::Failed { reason, .. } => (reason.clone(), true),
        WallpaperLoad::Loaded { .. } => {
            let count = state.wallpaper_cards.len();
            if count == 1 {
                (String::from("1 picture"), false)
            } else {
                (format!("{count} pictures"), false)
            }
        }
    }
}

/// The three-column thumbnail grid section, or `None` when no cards are loaded.
fn grid_section(state: &SettingsWindowState) -> Option<El> {
    if state.wallpaper_cards.is_empty() {
        return None;
    }
    let mut rows = col().w_full().gap(GRID_GAP);
    for (row_index, chunk) in state.wallpaper_cards.chunks(GRID_COLUMNS).enumerate() {
        let mut cards = row().w_full().gap(GRID_GAP);
        for (column_index, entry) in chunk.iter().enumerate() {
            let index = row_index * GRID_COLUMNS + column_index;
            cards = cards.child(card(state, index, entry));
        }
        rows = rows.child(cards);
    }
    Some(
        col()
            .key("settings-wallpaper-grid-section")
            .w_full()
            .child(section_label("Choose a picture"))
            .child(label_gap())
            .child(
                col()
                    .key("settings-wallpaper-grid")
                    .w_full()
                    .role("group")
                    .label_static("Wallpaper pictures")
                    .child(rows),
            ),
    )
}

/// One thumbnail card: preview or placeholder, filename and current accent ring.
fn card(state: &SettingsWindowState, index: usize, entry: &WallpaperCard) -> El {
    let current = state
        .wallpaper_current
        .as_deref()
        .is_some_and(|path| same_path(path, &entry.path));
    let preview = match &entry.thumbnail {
        Some(pixels) => el()
            .key(format!("settings-wallpaper-thumb-{index}"))
            .w(CARD_IMAGE_WIDTH)
            .h(CARD_IMAGE_HEIGHT)
            .radius(CARD_IMAGE_RADIUS)
            .clip_rounded(CARD_IMAGE_RADIUS)
            .child(el().w_full().h_full().pixels_fit(pixels, SurfaceFit::Fill)),
        None => el()
            .key(format!("settings-wallpaper-placeholder-{index}"))
            .w(CARD_IMAGE_WIDTH)
            .h(CARD_IMAGE_HEIGHT)
            .radius(CARD_IMAGE_RADIUS)
            .fill(tokens::SURFACE_HOVER)
            .center()
            .child(icon(&icons::FILE, CARD_PLACEHOLDER_GLYPH).color(tokens::TEXT_FAINT)),
    };
    let path = entry.path.clone();
    col()
        .key(format!("settings-wallpaper-card-{index}"))
        .w(CARD_WIDTH)
        .h(CARD_HEIGHT)
        .px(CARD_PADDING_X)
        .py(CARD_PADDING_Y)
        .gap(CARD_GAP)
        .radius(CARD_RADIUS)
        .fill(st::CARD_FILL)
        .border(
            if current {
                CARD_CURRENT_BORDER
            } else {
                st::CARD_BORDER_WIDTH
            },
            if current {
                tokens::ACCENT_CYAN
            } else {
                st::CARD_BORDER
            },
        )
        .hover(tokens::RAIL_HOVER)
        .hover_motion(motion::SNAPPY, motion::SNAPPY)
        .press_scale(tokens::PRESS_SCALE)
        .press_motion(motion::SNAPPY, motion::SNAPPY)
        .role("button")
        .label(format!("Set wallpaper to {}", entry.name))
        .checked(current)
        .focusable(true)
        .on_press(move |s: &mut SettingsWindowState| {
            s.choose_wallpaper(path.clone());
        })
        .child(preview)
        .child(
            text(entry.name.as_str())
                .key(format!("settings-wallpaper-name-{index}"))
                .w_full()
                .font(CARD_NAME_TEXT)
                .color(tokens::TEXT_PRIMARY)
                .truncate(),
        )
}

/// The Fit row: Fill, Fit, Stretch, Center and Span mapped to `WallpaperFit`.
fn fit_row(state: &SettingsWindowState) -> El {
    row_with_key(
        "fit",
        "Fit",
        "How Windows scales the picture on your desktop",
        segmented(
            &[
                components::Segment {
                    key: "settings-wallpaper-fit-fill",
                    label: "Fill",
                    selected: state.wallpaper_fit == WallpaperFit::Fill,
                    enabled: true,
                },
                components::Segment {
                    key: "settings-wallpaper-fit-fit",
                    label: "Fit",
                    selected: state.wallpaper_fit == WallpaperFit::Fit,
                    enabled: true,
                },
                components::Segment {
                    key: "settings-wallpaper-fit-stretch",
                    label: "Stretch",
                    selected: state.wallpaper_fit == WallpaperFit::Stretch,
                    enabled: true,
                },
                components::Segment {
                    key: "settings-wallpaper-fit-center",
                    label: "Center",
                    selected: state.wallpaper_fit == WallpaperFit::Center,
                    enabled: true,
                },
                components::Segment {
                    key: "settings-wallpaper-fit-span",
                    label: "Span",
                    selected: state.wallpaper_fit == WallpaperFit::Span,
                    enabled: true,
                },
            ],
            |s: &mut SettingsWindowState, index| {
                s.set_wallpaper_fit(match index {
                    0 => WallpaperFit::Fill,
                    1 => WallpaperFit::Fit,
                    2 => WallpaperFit::Stretch,
                    3 => WallpaperFit::Center,
                    _ => WallpaperFit::Span,
                });
            },
        ),
    )
}

/// The status notice line, when a set or fit write has reported a result.
fn notice_line(state: &SettingsWindowState) -> Option<El> {
    let notice = state.wallpaper_notice.as_ref()?;
    let color = match notice {
        WallpaperNotice::Set => tokens::TEXT_SECONDARY,
        WallpaperNotice::Error(_) => tokens::ACCENT_RED,
    };
    Some(
        text(notice.text())
            .key("settings-wallpaper-notice")
            .font(st::ROW_DESCRIPTION_TEXT)
            .color(color),
    )
}
