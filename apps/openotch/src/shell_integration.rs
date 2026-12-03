//! System shell integration: the tray icon and the global toggle hotkey.
//!
//! Live runs only. Headless snapshot runs create neither a tray icon nor a
//! shortcut, so they never touch the desktop or the notification area.
//!
//! Installation is best-effort: a tray failure is logged and the hotkey is
//! still registered; a hotkey failure is logged and the tray keeps working.
//! Neither path panics or takes the overlay down with it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use openotch_shell::NotchState;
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

/// Install the tray icon and the global show/hide shortcut for a live app.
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
) {
    let visible = Arc::new(AtomicBool::new(true));
    let has_settings = settings.is_some();
    // The tray callback captures `tray_slot`, which holds the tray that owns
    // that callback: a self-cycle on purpose, keeping the icon for the whole
    // process instead of dropping it when `install` returns.
    let tray_slot: Arc<Mutex<Option<Tray>>> = Arc::new(Mutex::new(None));

    install_tray(&overlay, &app, settings, &visible, &tray_slot);
    install_shortcut(&overlay, &app, &visible, &tray_slot, has_settings);
}

/// Create the tray icon and wire its primary click and menu to `overlay`.
fn install_tray(
    overlay: &OverlayHandle<NotchState>,
    app: &AppHandle<NotchState>,
    settings: Option<WindowHandle>,
    visible: &Arc<AtomicBool>,
    tray_slot: &Arc<Mutex<Option<Tray>>>,
) {
    let overlay = overlay.clone();
    let app = app.clone();
    let visible = Arc::clone(visible);
    let slot_for_callback = Arc::clone(tray_slot);
    let has_settings = settings.is_some();
    let spec = TraySpec::new(TRAY_ID, TRAY_ID, tray_icon())
        .tooltip(TRAY_TOOLTIP_VISIBLE)
        .menu(tray_menu(true, has_settings));

    let created = Tray::new(spec, move |event| match event {
        TrayEvent::Activate { .. } => toggle(&overlay, &visible, &slot_for_callback, has_settings),
        TrayEvent::Menu(id) => match id.as_str() {
            MENU_SETTINGS => {
                if let Some(window) = &settings {
                    window.show();
                    window.focus();
                }
            }
            MENU_TOGGLE => toggle(&overlay, &visible, &slot_for_callback, has_settings),
            MENU_QUIT => app.quit(),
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
    visible: &Arc<AtomicBool>,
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
    let visible = Arc::clone(visible);
    let tray_slot = Arc::clone(tray_slot);
    let app_for_registration = app.clone();
    // Startup updates are drained once the host has attached its shortcut
    // guard, so this is the earliest point a runtime registration can succeed.
    app.update(move |_, _| {
        let registered = app_for_registration.register_shortcut(shortcut, move |_, _| {
            toggle(&overlay, &visible, &tray_slot, has_settings);
        });
        if let Err(error) = registered {
            eprintln!("openotch: could not register {TOGGLE_SHORTCUT}: {error}");
        }
    });
}

/// Flip the tracked visibility, show or hide the overlay, and refresh the tray.
fn toggle(
    overlay: &OverlayHandle<NotchState>,
    visible: &AtomicBool,
    tray_slot: &Mutex<Option<Tray>>,
    has_settings: bool,
) {
    // `fetch_xor` returns the previous value, so this flips exactly once.
    let now_visible = !visible.fetch_xor(true, Ordering::Relaxed);
    if now_visible {
        overlay.show();
    } else {
        overlay.hide();
    }
    update_tray(tray_slot, now_visible, has_settings);
}

/// Update the menu label and tooltip to match the new visibility, when the tray exists.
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
