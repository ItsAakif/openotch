//! System shell integration: the tray icon, the global toggle hotkey and the
//! fullscreen foreground watcher.
//!
//! Live runs only. Headless snapshot runs create neither a tray icon nor a
//! shortcut and never start the watcher, so they never touch the desktop, the
//! notification area or the foreground window.
//!
//! Installation is best-effort: a tray failure is logged and the hotkey is
//! still registered; a hotkey failure is logged and the tray keeps working; a
//! watcher failure is logged and the notch simply never hides for fullscreen
//! apps. No path panics or takes the overlay down with it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

use openotch_platform::audio::AudioSnapshot;
use openotch_platform::brightness::BrightnessSnapshot;
use openotch_platform::media::MediaSnapshot;
use openotch_platform::radios::RadioSnapshot;
use openotch_platform::{appbar, clipboard, foreground};
use openotch_shell::{ClipboardCount, NotchState};
use openotch_ui::rune::{
    AppHandle, OverlayHandle, Shortcut, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec, WindowHandle,
};
use openotch_ui::tokens;

/// Stable tray identity and title.
const TRAY_ID: &str = "Openotch";
/// Tray tooltip while the notch is visible.
const TRAY_TOOLTIP_VISIBLE: &str = "Openotch - click to hide";
/// Tray tooltip while the notch is hidden.
const TRAY_TOOLTIP_HIDDEN: &str = "Openotch - click to show";
/// Menu id of the show/hide action.
const MENU_TOGGLE: &str = "toggle";
/// Menu id of the settings-window action.
const MENU_SETTINGS: &str = "settings";
/// Menu id of the quit action.
const MENU_QUIT: &str = "quit";
/// The global show/hide accelerator.
const TOGGLE_SHORTCUT: &str = "ctrl+alt+n";
/// Tray icon edge length in physical pixels.
const TRAY_ICON_SIZE: u32 = 16;

/// The two independent inputs to whether the notch should be on screen.
///
/// `user_visible` is the tray/hotkey intent; `fullscreen` is the foreground
/// policy. The overlay shows only when both allow it, so a fullscreen exit
/// restores a user-visible notch and never overrides an explicit hide.
struct Visibility {
    user_visible: AtomicBool,
    fullscreen: AtomicBool,
}

impl Visibility {
    /// Both states start at their visible value.
    fn new() -> Self {
        Self {
            user_visible: AtomicBool::new(true),
            fullscreen: AtomicBool::new(false),
        }
    }

    /// Flip the tray/hotkey intent and return the new user-visible value.
    fn toggle_user(&self) -> bool {
        // `fetch_xor` returns the previous value, so this flips exactly once.
        !self.user_visible.fetch_xor(true, Ordering::Relaxed)
    }

    /// Record the foreground fullscreen state.
    fn set_fullscreen(&self, fullscreen: bool) {
        self.fullscreen.store(fullscreen, Ordering::Relaxed);
    }

    /// The user's intent, ignoring fullscreen policy.
    fn user_visible(&self) -> bool {
        self.user_visible.load(Ordering::Relaxed)
    }

    /// Whether the overlay should currently be on screen.
    fn effective(&self) -> bool {
        self.user_visible() && !self.fullscreen.load(Ordering::Relaxed)
    }
}

/// Install the tray icon, the global show/hide shortcut and the fullscreen
/// watcher for a live app.
///
/// `overlay` must already be shown: the tracked visibility starts visible.
/// `settings` is the separate settings window, when one was created; the tray
/// gains a Settings item that shows and focuses it. The shortcut is registered
/// on the app thread after the window host starts, because Rune's shortcut host
/// attaches when the window starts running, after the window factory returns.
pub fn install(
    overlay: OverlayHandle<NotchState>,
    app: AppHandle<NotchState>,
    settings: Option<WindowHandle>,
    clipboard_count: ClipboardCount,
) {
    let visibility = Arc::new(Visibility::new());
    let has_settings = settings.is_some();
    // The tray callback captures `tray_slot`, which holds the tray that owns
    // that callback: a self-cycle on purpose, keeping the icon for the whole
    // process instead of dropping it when `install` returns.
    let tray_slot: Arc<Mutex<Option<Tray>>> = Arc::new(Mutex::new(None));

    install_tray(&overlay, &app, settings, &visibility, &tray_slot);
    install_shortcut(&overlay, &app, &visibility, &tray_slot, has_settings);
    install_fullscreen_watcher(&overlay, &visibility, &tray_slot, has_settings);
    install_clipboard_watcher(&overlay, clipboard_count);
}

/// Create the tray icon and wire its primary click and menu to `overlay`.
fn install_tray(
    overlay: &OverlayHandle<NotchState>,
    app: &AppHandle<NotchState>,
    settings: Option<WindowHandle>,
    visibility: &Arc<Visibility>,
    tray_slot: &Arc<Mutex<Option<Tray>>>,
) {
    let overlay = overlay.clone();
    let app = app.clone();
    let visibility = Arc::clone(visibility);
    let slot_for_callback = Arc::clone(tray_slot);
    let has_settings = settings.is_some();
    let spec = TraySpec::new(TRAY_ID, TRAY_ID, tray_icon())
        .tooltip(TRAY_TOOLTIP_VISIBLE)
        .menu(tray_menu(visibility.user_visible(), has_settings));

    let created = Tray::new(spec, move |event| match event {
        TrayEvent::Activate { .. } => {
            toggle(&overlay, &visibility, &slot_for_callback, has_settings)
        }
        TrayEvent::Menu(id) => match id.as_str() {
            MENU_SETTINGS => {
                if let Some(window) = &settings {
                    window.show();
                    window.focus();
                }
            }
            MENU_TOGGLE => toggle(&overlay, &visibility, &slot_for_callback, has_settings),
            MENU_QUIT => {
                // Release a reserved top strip so quitting never leaves the work
                // area shifted. A no-op when the setting was off.
                if let Err(error) = appbar::set_enabled(false, tokens::NOTCH_COLLAPSED_HEIGHT) {
                    eprintln!("openotch: could not release top space: {error}");
                }
                app.quit();
            }
            _ => {}
        },
        _ => {}
    });

    match created {
        Ok(tray) => match tray_slot.lock() {
            Ok(mut slot) => *slot = Some(tray),
            Err(_) => eprintln!("openotch: tray state lock poisoned; tray icon dropped"),
        },
        Err(error) => eprintln!("openotch: tray unavailable: {error}"),
    }
}

/// Register the global shortcut on the app thread, where Rune's host lives.
fn install_shortcut(
    overlay: &OverlayHandle<NotchState>,
    app: &AppHandle<NotchState>,
    visibility: &Arc<Visibility>,
    tray_slot: &Arc<Mutex<Option<Tray>>>,
    has_settings: bool,
) {
    let shortcut: Shortcut = match TOGGLE_SHORTCUT.parse() {
        Ok(shortcut) => shortcut,
        Err(error) => {
            eprintln!("openotch: invalid shortcut {TOGGLE_SHORTCUT}: {error}");
            return;
        }
    };
    let overlay = overlay.clone();
    let visibility = Arc::clone(visibility);
    let tray_slot = Arc::clone(tray_slot);
    let app_for_registration = app.clone();
    // Startup updates are drained once the host has attached its shortcut
    // guard, so this is the earliest point a runtime registration can succeed.
    app.update(move |_, _| {
        let registered = app_for_registration.register_shortcut(shortcut, move |_, _| {
            toggle(&overlay, &visibility, &tray_slot, has_settings);
        });
        if let Err(error) = registered {
            eprintln!("openotch: could not register {TOGGLE_SHORTCUT}: {error}");
        }
    });
}

/// Start the fullscreen watcher and pump its changes into the policy.
///
/// A failure leaves the tray and hotkey paths untouched: the notch just never
/// hides for a fullscreen foreground window.
fn install_fullscreen_watcher(
    overlay: &OverlayHandle<NotchState>,
    visibility: &Arc<Visibility>,
    tray_slot: &Arc<Mutex<Option<Tray>>>,
    has_settings: bool,
) {
    let (tx, rx) = mpsc::channel();
    if let Err(error) = foreground::watch(tx) {
        eprintln!("openotch: fullscreen watcher unavailable: {error}");
        return;
    }
    let overlay = overlay.clone();
    let visibility = Arc::clone(visibility);
    let tray_slot = Arc::clone(tray_slot);
    let spawned = std::thread::Builder::new()
        .name(String::from("openotch-fullscreen-apply"))
        .spawn(move || {
            for fullscreen in rx {
                visibility.set_fullscreen(fullscreen);
                apply(&overlay, &visibility);
                // The tray keeps representing the user's intent, so a
                // fullscreen hide never flips the menu label.
                update_tray(&tray_slot, visibility.user_visible(), has_settings);
            }
        });
    if let Err(error) = spawned {
        eprintln!("openotch: fullscreen apply thread unavailable: {error}");
    }
}

/// Start the clipboard watcher and push each capture into the panel history.
///
/// The watcher thread performs the Win32 clipboard I/O; this receiver thread
/// only hands the text or image to the overlay, so the UI thread never blocks on
/// the clipboard. An image is uploaded as a 128 px thumbnail when the live
/// artwork cache exists and keeps its original DIB bytes for the row press. A
/// failure leaves the panel's Clipboard tab empty and explains nothing on
/// screen, so it is logged once on stderr.
fn install_clipboard_watcher(overlay: &OverlayHandle<NotchState>, count: ClipboardCount) {
    let (tx, rx) = mpsc::channel();
    if let Err(error) = clipboard::watch(tx) {
        eprintln!("openotch: clipboard watcher unavailable: {error}");
        return;
    }
    let overlay = overlay.clone();
    let spawned = std::thread::Builder::new()
        .name(String::from("openotch-clipboard-apply"))
        .spawn(move || {
            for payload in rx {
                let count = count.clone();
                overlay.update(move |s, _| {
                    match payload {
                        clipboard::ClipboardPayload::Text(text) => s.clipboard.push(text),
                        clipboard::ClipboardPayload::Image(image) => {
                            let hash = s.clipboard.push_image(image.width, image.height, image.dib);
                            let thumb = s.art_cache.as_ref().map(|cache| {
                                cache.upload(image.thumb_width, image.thumb_height, image.thumb)
                            });
                            if let Some(thumb) = thumb {
                                s.clipboard.attach_thumb(hash, thumb);
                            }
                        }
                    }
                    count.set(s.clipboard.len());
                });
            }
        });
    if let Err(error) = spawned {
        eprintln!("openotch: clipboard apply thread unavailable: {error}");
    }
}

/// Forward now-playing snapshots from the media worker into the overlay.
///
/// The worker owns the blocking WinRT calls; this thread only hands each
/// snapshot to the overlay, so the UI thread never touches COM. `overlay.update`
/// wakes the view, and applying a repeated snapshot changes nothing visible.
pub fn install_media(overlay: OverlayHandle<NotchState>, snapshots: Receiver<MediaSnapshot>) {
    let spawned = std::thread::Builder::new()
        .name(String::from("openotch-media-apply"))
        .spawn(move || {
            for snapshot in snapshots {
                overlay.update(move |s, _| {
                    s.apply_media(snapshot);
                });
            }
        });
    if let Err(error) = spawned {
        eprintln!("openotch: media apply thread unavailable: {error}");
    }
}

/// Forward output mute snapshots from the audio worker into the overlay.
///
/// The worker owns the blocking COM calls; this thread only hands each snapshot
/// to the overlay, so the UI thread never touches COM. `overlay.update` wakes
/// the view, and applying a repeated snapshot changes nothing visible.
pub fn install_audio(overlay: OverlayHandle<NotchState>, snapshots: Receiver<AudioSnapshot>) {
    let spawned = std::thread::Builder::new()
        .name(String::from("openotch-audio-apply"))
        .spawn(move || {
            for snapshot in snapshots {
                overlay.update(move |s, _| {
                    s.audio.apply(snapshot);
                });
            }
        });
    if let Err(error) = spawned {
        eprintln!("openotch: audio apply thread unavailable: {error}");
    }
}

/// Forward display-brightness snapshots from the worker into the overlay.
///
/// The worker owns the physical-monitor handles and the blocking DDC/CI calls;
/// this thread only hands each snapshot to the overlay, so the UI thread never
/// touches them. `overlay.update` wakes the view, and applying a repeated
/// snapshot changes nothing visible.
pub fn install_brightness(
    overlay: OverlayHandle<NotchState>,
    snapshots: Receiver<BrightnessSnapshot>,
) {
    let spawned = std::thread::Builder::new()
        .name(String::from("openotch-brightness-apply"))
        .spawn(move || {
            for snapshot in snapshots {
                overlay.update(move |s, _| {
                    s.brightness = snapshot;
                });
            }
        });
    if let Err(error) = spawned {
        eprintln!("openotch: brightness apply thread unavailable: {error}");
    }
}

/// Forward Wi-Fi and Bluetooth radio snapshots from the worker into the overlay.
///
/// The worker owns the blocking WinRT calls; this thread only hands each
/// snapshot to the overlay, so the UI thread never touches WinRT. `overlay.update`
/// wakes the view, and applying a repeated snapshot changes nothing visible.
pub fn install_radios(overlay: OverlayHandle<NotchState>, snapshots: Receiver<RadioSnapshot>) {
    let spawned = std::thread::Builder::new()
        .name(String::from("openotch-radios-apply"))
        .spawn(move || {
            for snapshot in snapshots {
                overlay.update(move |s, _| {
                    s.radios = snapshot;
                });
            }
        });
    if let Err(error) = spawned {
        eprintln!("openotch: radios apply thread unavailable: {error}");
    }
}

/// Flip the user's visibility intent, apply the policy, and refresh the tray.
fn toggle(
    overlay: &OverlayHandle<NotchState>,
    visibility: &Visibility,
    tray_slot: &Mutex<Option<Tray>>,
    has_settings: bool,
) {
    let user_visible = visibility.toggle_user();
    apply(overlay, visibility);
    update_tray(tray_slot, user_visible, has_settings);
}

/// Show or hide the overlay from the current visibility policy.
fn apply(overlay: &OverlayHandle<NotchState>, visibility: &Visibility) {
    if visibility.effective() {
        overlay.show();
    } else {
        overlay.hide();
    }
}

/// Update the menu label and tooltip to match the user-visible intent, when the
/// tray exists.
fn update_tray(tray_slot: &Mutex<Option<Tray>>, visible: bool, has_settings: bool) {
    let slot = match tray_slot.lock() {
        Ok(slot) => slot,
        Err(_) => {
            eprintln!("openotch: tray state lock poisoned; menu not updated");
            return;
        }
    };
    let Some(tray) = slot.as_ref() else {
        return;
    };
    tray.set_menu(tray_menu(visible, has_settings));
    tray.set_tooltip(if visible {
        TRAY_TOOLTIP_VISIBLE
    } else {
        TRAY_TOOLTIP_HIDDEN
    });
}

/// The tray menu: settings when available, show/hide, and quit.
fn tray_menu(visible: bool, has_settings: bool) -> Vec<TrayItem> {
    let mut items = Vec::new();
    if has_settings {
        items.push(TrayItem::action(MENU_SETTINGS, "Settings"));
        items.push(TrayItem::Separator);
    }
    items.push(TrayItem::action(
        MENU_TOGGLE,
        if visible { "Hide" } else { "Show" },
    ));
    items.push(TrayItem::Separator);
    items.push(TrayItem::action(MENU_QUIT, "Quit"));
    items
}

/// A 16x16 straight-RGBA tray icon: the white notch bar, no asset file.
fn tray_icon() -> TrayIcon {
    TrayIcon::rgba(TRAY_ICON_SIZE, TRAY_ICON_SIZE, tray_icon_rgba())
}

/// Paint the notch silhouette into a 16x16 straight-RGBA buffer.
fn tray_icon_rgba() -> Vec<u8> {
    const BAR_X: u32 = 1;
    const BAR_Y: u32 = 3;
    const BAR_WIDTH: u32 = 14;
    const BAR_HEIGHT: u32 = 8;
    let mut rgba = vec![0u8; (TRAY_ICON_SIZE * TRAY_ICON_SIZE * 4) as usize];
    for y in BAR_Y..BAR_Y + BAR_HEIGHT {
        // Square top, rounded bottom: the last two rows step in by one pixel.
        let inset = match BAR_Y + BAR_HEIGHT - 1 - y {
            0 => 2,
            1 => 1,
            _ => 0,
        };
        for x in BAR_X + inset..BAR_X + BAR_WIDTH - inset {
            let index = ((y * TRAY_ICON_SIZE + x) * 4) as usize;
            rgba[index..index + 4].copy_from_slice(&tokens::TRAY_ICON_RGBA);
        }
    }
    rgba
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visibility_effective_is_user_visible_and_not_fullscreen() {
        let visibility = Visibility::new();
        assert!(visibility.effective(), "starts visible");

        visibility.set_fullscreen(true);
        assert!(!visibility.effective(), "fullscreen hides the notch");
        assert!(
            visibility.user_visible(),
            "fullscreen must not flip the user's intent"
        );

        assert!(!visibility.toggle_user(), "user hides the notch");
        assert!(!visibility.effective(), "hidden while fullscreen");

        visibility.set_fullscreen(false);
        assert!(
            !visibility.effective(),
            "a user-hidden notch stays hidden after fullscreen exit"
        );

        assert!(visibility.toggle_user(), "user shows the notch again");
        assert!(visibility.effective(), "visible when nothing hides it");
    }

    #[test]
    fn tray_icon_has_a_full_rgba_buffer_with_opaque_pixels() {
        let pixels = tray_icon_rgba();
        assert_eq!(
            pixels.len(),
            (TRAY_ICON_SIZE * TRAY_ICON_SIZE * 4) as usize,
            "the icon must be 16x16 straight RGBA"
        );
        assert!(
            pixels
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| pixel[3] == 255),
            "the white notch bar must be drawn"
        );
        assert_eq!(pixels[3], 0, "the icon's top-left corner stays transparent");
    }
}
