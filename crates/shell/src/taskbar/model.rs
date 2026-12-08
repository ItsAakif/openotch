//! The bar's app model: an immutable snapshot plus pinned-first ordering.
//!
//! The view never enumerates a window or reads a file. It reads the last good
//! roster, uploads each program icon once and draws the deterministic order the
//! model returns: pinned apps first, then running apps in snapshot order.

use openotch_platform::taskbar::{AppEntry, AppId, AppWindow, AppsEvent, AppsSnapshot, IconImage};
use openotch_ui::rune::Pixels;

/// Longest roster whose program icons are uploaded once. The platform caps the
/// roster at 48; later entries fall back to a monogram, so the GPU cache stays
/// bounded even on a desktop with many windows.
pub const MAX_BAR_ICONS: usize = 16;

/// The bar's view state for the app worker.
#[derive(Clone, Default)]
pub struct BarApps {
    /// The most recent roster.
    pub snapshot: AppsSnapshot,
    /// Whether this showing has already asked the worker for a refresh.
    pub requested: bool,
    /// The last failure, kept over the last good roster.
    pub error: Option<String>,
    /// Uploaded icons, aligned with the first [`MAX_BAR_ICONS`] snapshot entries.
    icons: Vec<Option<Pixels>>,
}

impl BarApps {
    /// Replace the roster and upload its icons once on the UI thread.
    pub fn apply(&mut self, snapshot: AppsSnapshot) {
        self.error = snapshot.unavailable.clone();
        self.icons = snapshot
            .apps
            .iter()
            .take(MAX_BAR_ICONS)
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

    /// The uploaded icon for the app at snapshot `index`.
    #[must_use]
    pub fn icon(&self, index: usize) -> Option<&Pixels> {
        self.icons.get(index).and_then(Option::as_ref)
    }

    /// Snapshot indices in draw order: pinned apps first, then running apps.
    ///
    /// The order inside each group is the snapshot's own z-order, so it is
    /// stable between renders and a refresh never shuffles equal apps.
    #[must_use]
    pub fn ordered(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.snapshot.apps.len()).collect();
        order.sort_by_key(|&index| !self.snapshot.apps[index].pinned);
        order
    }

    /// The deterministic fixture shared by the four headless bar scenes.
    ///
    /// It covers two pinned apps (one written after a running app so the view
    /// proves the regrouping), a multi-window app with one minimized window, a
    /// packaged identity, a long name and an app without an icon.
    #[must_use]
    pub fn fixture() -> Self {
        let mut state = Self::default();
        let apps = vec![
            fixture_entry(
                "explorer",
                "File Explorer",
                false,
                &[(102, "Projects", false), (103, "Downloads", true)],
                Some(fixture_icon([0xF2, 0xB4, 0x4C])),
            ),
            fixture_entry(
                "notepad",
                "Notepad",
                true,
                &[(101, "Untitled - Notepad", false)],
                Some(fixture_icon([0x5B, 0xD7, 0xE8])),
            ),
            fixture_entry(
                "shell:AppsFolder\\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App",
                "Calculator",
                false,
                &[(104, "Calculator", false)],
                Some(fixture_icon([0x7A, 0xD1, 0x7A])),
            ),
            fixture_entry(
                "media-player",
                "Media Player",
                true,
                &[(105, "Now playing", false)],
                Some(fixture_icon([0xB9, 0x8A, 0xF0])),
            ),
            fixture_entry(
                "terminal",
                "Windows Terminal",
                false,
                &[(106, "Windows PowerShell", true)],
                Some(fixture_icon([0x8F, 0xB4, 0xF2])),
            ),
            fixture_entry(
                "design-review",
                "Design Review Studio",
                false,
                &[(107, "Weekly review", false)],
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
        windows: windows
            .iter()
            .map(|&(hwnd, title, minimized)| AppWindow {
                hwnd,
                title: String::from(title),
                monitor: String::from(r"\\.\display1"),
                minimized,
            })
            .collect(),
        icon,
    }
}

/// A deterministic 32 px fixture icon: a rounded disc with a lighter inset.
fn fixture_icon(rgb: [u8; 3]) -> IconImage {
    const SIZE: u32 = 32;
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as i32 - 16;
            let dy = y as i32 - 16;
            if dx * dx + dy * dy > 14 * 14 {
                continue;
            }
            let offset = ((y * SIZE + x) * 4) as usize;
            let inset = dx.abs() < 8 && dy.abs() < 4;
            let lift = if inset { 40 } else { 0 };
            rgba[offset] = rgb[0].saturating_add(lift);
            rgba[offset + 1] = rgb[1].saturating_add(lift);
            rgba[offset + 2] = rgb[2].saturating_add(lift);
            rgba[offset + 3] = 255;
        }
    }
    IconImage::new(SIZE, SIZE, rgba).unwrap_or_default()
}

/// Upload one icon into a Rune pixel handle; a malformed image is ignored.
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
