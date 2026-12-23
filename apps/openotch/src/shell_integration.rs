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
use openotch_platform::notifications::NotificationSnapshot;
use openotch_platform::radios::RadioSnapshot;
use openotch_platform::taskbar::AppsEvent;
use openotch_platform::{appbar, clipboard, foreground};
use openotch_shell::settings_window::TaskbarWriter;
use openotch_shell::{ClipboardCount, NotchEvent, NotchState, collapse_unpinned, step};
use openotch_ui::rune::{
    AppHandle, OverlayHandle, Shortcut, ShortcutError, Tray, TrayEvent, TrayIcon, TrayItem,
    TraySpec,
};
use openotch_ui::tokens;

/// Stable tray identity and title.
const TRAY_ID: &str = "Openotch";
/// Tray tooltip while the notch is visible.
const TRAY_TOOLTIP_VISIBLE: &str = "Openotch - click to hide; ctrl+alt+n snoozes 35 s";
/// Tray tooltip while the notch is hidden.
const TRAY_TOOLTIP_HIDDEN: &str = "Openotch - click to show; ctrl+alt+n shows";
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

    /// Flip the tray intent and return the new user-visible value.
    ///
    /// Showing is an explicit user request, so it clears a stale fullscreen
    /// bit. The watcher only reports transitions; a missed transition must not
    /// leave the overlay hidden with no way back. The watcher reasserts itself
    /// on the next real foreground change.
    fn toggle_user(&self) -> bool {
        // `fetch_xor` returns the previous value, so this flips exactly once.
        let next = !self.user_visible.fetch_xor(true, Ordering::Relaxed);
        if next {
            self.fullscreen.store(false, Ordering::Relaxed);
        }
        next
    }

    /// Record an explicit show/hide intent, clearing a stale fullscreen hide on
    /// a show. Returns the stored user-visible value.
    fn set_user_visible(&self, visible: bool) -> bool {
        self.user_visible.store(visible, Ordering::Relaxed);
        if visible {
            self.fullscreen.store(false, Ordering::Relaxed);
        }
        visible
    }

    /// Record the foreground fullscreen state.
    ///
    /// `false` is either a live exit or the watcher's watchdog correction
    /// after a missed exit; both re-show a user-visible overlay.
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
/// `settings` is the separate settings-window factory; the tray gains a
/// Settings item that creates, shows and focuses it on first use. The shortcut
/// registers on an update turn, retrying while Rune's shortcut host has not
/// attached yet, so a startup race cannot silently drop the hotkey.
pub fn install(
    overlay: OverlayHandle<NotchState>,
    app: AppHandle<NotchState>,
    settings: Option<Arc<crate::SettingsOpener>>,
    clipboard_count: ClipboardCount,
    taskbar: Option<Arc<dyn TaskbarWriter>>,
) {
    let visibility = Arc::new(Visibility::new());
    let has_settings = settings.is_some();
    // The tray callback captures `tray_slot`, which holds the tray that owns
    // that callback: a self-cycle on purpose, keeping the icon for the whole
    // process instead of dropping it when `install` returns.
    let tray_slot: Arc<Mutex<Option<Tray>>> = Arc::new(Mutex::new(None));

    install_tray(
        &overlay,
        &app,
        settings,
        taskbar.clone(),
        &visibility,
        &tray_slot,
    );
    install_shortcut(&overlay, &app, &visibility, &tray_slot, has_settings);
    install_fullscreen_watcher(&overlay, &visibility, &tray_slot, has_settings, taskbar);
    install_clipboard_watcher(&overlay, clipboard_count);
}

/// Create the tray icon and wire its primary click and menu to `overlay`.
fn install_tray(
    overlay: &OverlayHandle<NotchState>,
    app: &AppHandle<NotchState>,
    settings: Option<Arc<crate::SettingsOpener>>,
    taskbar: Option<Arc<dyn TaskbarWriter>>,
    visibility: &Arc<Visibility>,
    tray_slot: &Arc<Mutex<Option<Tray>>>,
) {
    let overlay = overlay.clone();
    let app = app.clone();
    let taskbar = taskbar.clone();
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
                if let Some(opener) = &settings {
                    opener.show();
                }
            }
            MENU_TOGGLE => toggle(&overlay, &visibility, &slot_for_callback, has_settings),
            MENU_QUIT => {
                // Release the keyed strips so quitting never leaves the work
                // area shifted. Both are no-ops when the setting was off.
                if let Err(error) = appbar::set_enabled(false, tokens::NOTCH_COLLAPSED_HEIGHT) {
                    eprintln!("openotch: could not release top space: {error}");
                }
                if let Some(taskbar) = &taskbar {
                    taskbar.shutdown();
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

/// Number of update turns the shortcut registration retries while Rune's
/// shortcut host has not attached yet.
const SHORTCUT_REGISTER_ATTEMPTS: u8 = 8;

/// Register the global shortcut on the app thread, where Rune's host lives.
///
/// A startup update can run before the host's shortcut guard attaches and fail
/// with `NotRunning`; that is a race, not a real failure, so the registration
/// is retried on later update turns. A conflict or backend error is reported at
/// once on stderr and, when the tray exists, in its tooltip: the shortcut is
/// the only path that can recover a hidden notch, so it must never fail
/// silently.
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
    schedule_shortcut(
        overlay,
        app,
        visibility,
        tray_slot,
        has_settings,
        shortcut,
        SHORTCUT_REGISTER_ATTEMPTS,
    );
}

/// Queue one registration attempt, retrying the startup `NotRunning` race.
fn schedule_shortcut(
    overlay: &OverlayHandle<NotchState>,
    app: &AppHandle<NotchState>,
    visibility: &Arc<Visibility>,
    tray_slot: &Arc<Mutex<Option<Tray>>>,
    has_settings: bool,
    shortcut: Shortcut,
    attempts_left: u8,
) {
    let app_for_register = app.clone();
    let overlay_for_handler = overlay.clone();
    let visibility_for_handler = Arc::clone(visibility);
    let tray_for_handler = Arc::clone(tray_slot);
    let retry_overlay = overlay.clone();
    let retry_app = app.clone();
    let retry_visibility = Arc::clone(visibility);
    let retry_tray = Arc::clone(tray_slot);
    let retry_shortcut = shortcut.clone();
    let owner_shortcut = shortcut.clone();
    let report_tray = Arc::clone(tray_slot);
    app.update(move |_, _| {
        let registered = app_for_register.register_shortcut(shortcut, move |_, _| {
            hotkey(
                &overlay_for_handler,
                &visibility_for_handler,
                &tray_for_handler,
                has_settings,
            );
        });
        match registered {
            Ok(_) => {}
            Err(ShortcutError::NotRunning) if attempts_left > 1 => schedule_shortcut(
                &retry_overlay,
                &retry_app,
                &retry_visibility,
                &retry_tray,
                has_settings,
                retry_shortcut,
                attempts_left - 1,
            ),
            Err(error) => report_shortcut_failure(&retry_app, &report_tray, &owner_shortcut, error),
        }
    });
}

/// Record why the global shortcut is unavailable, on stderr and in the tray.
fn report_shortcut_failure(
    app: &AppHandle<NotchState>,
    tray_slot: &Mutex<Option<Tray>>,
    shortcut: &Shortcut,
    error: ShortcutError,
) {
    eprintln!("openotch: could not register {TOGGLE_SHORTCUT}: {error}");
    if let Some(owner) = app.shortcut_owner(shortcut) {
        eprintln!("openotch: {TOGGLE_SHORTCUT} is already held by {owner}");
    }
    if let Ok(slot) = tray_slot.lock()
        && let Some(tray) = slot.as_ref()
    {
        tray.set_tooltip(format!("Openotch - {TOGGLE_SHORTCUT} unavailable: {error}"));
    }
}

/// Start the fullscreen watcher and pump its changes into the policy.
///
/// The watcher self-heals a missed exit with its fullscreen-only watchdog, and
/// every value it sends is applied here. A watcher failure leaves the tray and
/// hotkey paths untouched: the notch just never hides for a fullscreen
/// foreground window.
fn install_fullscreen_watcher(
    overlay: &OverlayHandle<NotchState>,
    visibility: &Arc<Visibility>,
    tray_slot: &Arc<Mutex<Option<Tray>>>,
    has_settings: bool,
    taskbar: Option<Arc<dyn TaskbarWriter>>,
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
                if let Some(taskbar) = &taskbar {
                    taskbar.set_fullscreen(fullscreen);
                }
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

/// Forward app snapshots and activation results from the taskbar worker.
///
/// The worker owns every Win32 enumeration and Shell icon call; this thread
/// only hands immutable snapshots to the overlay, so the UI thread never
/// enumerates a window or loads an icon.
pub fn install_apps(overlay: OverlayHandle<NotchState>, events: Receiver<AppsEvent>) {
    let spawned = std::thread::Builder::new()
        .name(String::from("openotch-apps-apply"))
        .spawn(move || {
            for event in events {
                overlay.update(move |s, _| {
                    s.apps.apply_event(event);
                });
            }
        });
    if let Err(error) = spawned {
        eprintln!("openotch: app apply thread unavailable: {error}");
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

/// Forward toast-notification snapshots from the worker into the overlay.
///
/// The worker owns the blocking WinRT calls and the access request; this thread
/// only hands each snapshot to the overlay, so the UI thread never touches
/// WinRT. `overlay.update` wakes the view; the shell maps rows and icons.
pub fn install_notifications(
    overlay: OverlayHandle<NotchState>,
    snapshots: Receiver<NotificationSnapshot>,
) {
    let spawned = std::thread::Builder::new()
        .name(String::from("openotch-notifications-apply"))
        .spawn(move || {
            for snapshot in snapshots {
                overlay.update(move |s, _| {
                    s.apply_notifications(snapshot);
                });
            }
        });
    if let Err(error) = spawned {
        eprintln!("openotch: notification apply thread unavailable: {error}");
    }
}

/// Flip the tray's overlay-visibility intent, apply the policy, and refresh
/// the tray.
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

/// Toggle the notch itself from the global shortcut.
///
/// The shortcut never hides the whole overlay: a collapsed notch opens and an
/// open one collapses into a 35 s snooze, while a hidden overlay is explicitly
/// shown so the notch can always be reached again. While snoozed, the same
/// shortcut cancels the snooze and opens the notch. Clearing the stale
/// fullscreen bit makes that show robust when the watcher missed a transition;
/// the watcher reasserts itself on the next real foreground change.
fn hotkey(
    overlay: &OverlayHandle<NotchState>,
    visibility: &Visibility,
    tray_slot: &Mutex<Option<Tray>>,
    has_settings: bool,
) {
    visibility.set_user_visible(true);
    overlay.update(|state, tx| {
        if step(state, NotchEvent::Toggle) && !state.reduce_motion {
            tx.animated();
        }
    });
    apply(overlay, visibility);
    update_tray(tray_slot, true, has_settings);
}

/// Show or hide the overlay from the current visibility policy.
///
/// Hiding also collapses an unpinned notch: a hidden overlay hears no hover
/// leave, so leaving the notch open would strand it open the next time the
/// overlay appears. A pin still wins.
fn apply(overlay: &OverlayHandle<NotchState>, visibility: &Visibility) {
    if visibility.effective() {
        overlay.show();
    } else {
        overlay.update(|state, _| {
            let _ = collapse_unpinned(state);
        });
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
    fn explicit_show_recovers_from_a_stale_fullscreen_hide() {
        let visibility = Visibility::new();
        visibility.set_fullscreen(true);
        assert!(!visibility.effective(), "the watcher hides the overlay");

        assert!(
            visibility.set_user_visible(true),
            "the hotkey asks for the overlay"
        );
        assert!(
            visibility.effective(),
            "an explicit show must not stay hidden by a stale watcher bit"
        );

        // The watcher still owns the next real transition.
        visibility.set_fullscreen(true);
        assert!(!visibility.effective(), "a live fullscreen still hides");
    }

    #[test]
    fn tray_show_clears_a_stale_fullscreen_hide() {
        let visibility = Visibility::new();
        visibility.set_user_visible(false);
        visibility.set_fullscreen(true);

        assert!(
            visibility.toggle_user(),
            "the tray turns the overlay back on"
        );
        assert!(
            visibility.effective(),
            "turning the overlay on is an explicit show"
        );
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

    #[test]
    fn corrected_fullscreen_transition_restores_the_overlay() {
        let visibility = Visibility::new();
        visibility.set_fullscreen(true);
        assert!(
            !visibility.effective(),
            "a reported fullscreen hides the overlay"
        );

        visibility.set_fullscreen(false);
        assert!(
            visibility.effective(),
            "the watchdog correction must show the overlay again"
        );
        assert!(
            visibility.user_visible(),
            "the correction never flips the tray intent"
        );

        visibility.set_fullscreen(false);
        assert!(
            visibility.effective(),
            "a repeated false keeps the overlay visible"
        );
    }

    #[test]
    fn corrected_transition_never_overrides_a_user_hide() {
        let visibility = Visibility::new();
        visibility.set_user_visible(false);
        visibility.set_fullscreen(true);
        assert!(!visibility.effective());

        visibility.set_fullscreen(false);
        assert!(!visibility.user_visible(), "the user hide is preserved");
        assert!(
            !visibility.effective(),
            "fullscreen exit honours an explicit hide"
        );
    }

    #[test]
    fn hotkey_show_recovers_from_a_stale_fullscreen_hide_and_then_follows_the_watcher() {
        let visibility = Visibility::new();
        visibility.set_fullscreen(true);
        assert!(!visibility.effective(), "the stale watcher bit hides it");

        // The global shortcut calls set_user_visible(true) (see `hotkey`).
        assert!(
            visibility.set_user_visible(true),
            "the hotkey asks for the overlay"
        );
        assert!(
            visibility.effective(),
            "a stale fullscreen bit cannot block the hotkey"
        );
        assert!(visibility.user_visible());

        // The watcher still owns later real transitions.
        visibility.set_fullscreen(true);
        assert!(!visibility.effective(), "a live fullscreen hides again");
        visibility.set_fullscreen(false);
        assert!(
            visibility.effective(),
            "the corrected transition restores it after the hotkey show"
        );
    }

    #[test]
    fn tray_toggle_shows_the_overlay_after_a_stale_fullscreen_hide() {
        let visibility = Visibility::new();
        visibility.set_fullscreen(true);
        assert!(!visibility.effective());

        assert!(!visibility.toggle_user(), "first tray click hides intent");
        assert!(!visibility.effective());
        assert!(
            visibility.toggle_user(),
            "second tray click is an explicit show"
        );
        assert!(
            visibility.effective(),
            "the tray show clears the stale fullscreen bit"
        );
    }
}
