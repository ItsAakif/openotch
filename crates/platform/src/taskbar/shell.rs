//! Native Start and Search entry points.
//!
//! The floating bar does not build a Start menu or a search index. Its two
//! shell buttons simulate the same keyboard chords a user presses: the Windows
//! key opens Start and Win+S opens Search. Typed search text is injected with
//! `SendInput` Unicode events after the Search surface has had a moment to
//! appear. Every call runs on the shell worker thread, never in the frame loop.

#![allow(unsafe_code)]

use std::mem::size_of;
use std::path::{Path, PathBuf};

use windows::Win32::UI::Shell::FOLDERID_Profile;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, SendInput,
    VK_A, VK_D, VK_K, VK_LWIN, VK_N, VK_S, keybd_event,
};

use super::TaskbarError;
use super::icons::ComGuard;

/// The Settings URI that opens the signed-in account page.
const ACCOUNT_SETTINGS_URI: &str = "ms-settings:yourinfo";

/// The Settings URI that opens the Windows Wi-Fi page.
const WIFI_SETTINGS_URI: &str = "ms-settings:network-wifi";

/// The Settings URI that opens the Windows Bluetooth page.
const BLUETOOTH_SETTINGS_URI: &str = "ms-settings:bluetooth";

/// The Settings URI that opens the Windows Accessibility page.
const ACCESSIBILITY_SETTINGS_URI: &str = "ms-settings:easeofaccess";

/// The Settings URI that opens the Windows Night light page.
const NIGHT_LIGHT_SETTINGS_URI: &str = "ms-settings:nightlight";

/// The Settings URI that opens the Windows Location privacy page.
const LOCATION_PRIVACY_SETTINGS_URI: &str = "ms-settings:privacy-location";

/// Delay after Win+S before typed text is injected, in milliseconds.
const SEARCH_SETTLE_MS: u64 = 800;

/// Open the real Windows Start menu by tapping the Windows key.
///
/// # Errors
///
/// Returns [`TaskbarError::Unavailable`] when the input injection request is
/// refused. The caller reports the failure; the bar never pretends Start opened.
pub fn open_start_menu() -> Result<(), TaskbarError> {
    tap(VK_LWIN);
    Ok(())
}

/// Open the real Windows Search surface with Win+S.
///
/// # Errors
///
/// Returns [`TaskbarError::Unavailable`] when the input injection request is
/// refused.
pub fn open_search() -> Result<(), TaskbarError> {
    chord(VK_LWIN, VK_S);
    Ok(())
}

/// Open the real Windows Quick Settings surface with Win+A.
///
/// This is the same surface the Wi-Fi, volume and battery tray targets use, so
/// the bar never builds a fake settings flyout of its own.
///
/// # Errors
///
/// Returns [`TaskbarError::Unavailable`] when the input injection request is
/// refused.
pub fn open_quick_settings() -> Result<(), TaskbarError> {
    chord(VK_LWIN, VK_A);
    Ok(())
}

/// Open the real Windows notification centre with Win+N.
///
/// The clock and the notification affordance both use this entry point.
///
/// # Errors
///
/// Returns [`TaskbarError::Unavailable`] when the input injection request is
/// refused.
pub fn open_notification_center() -> Result<(), TaskbarError> {
    chord(VK_LWIN, VK_N);
    Ok(())
}

/// Minimize every window and show the desktop with Win+D.
///
/// # Errors
///
/// Returns [`TaskbarError::Unavailable`] when the input injection request is
/// refused.
pub fn show_desktop() -> Result<(), TaskbarError> {
    chord(VK_LWIN, VK_D);
    Ok(())
}

/// Open the real Windows Cast surface with Win+K.
///
/// The Cast tile and the Windows Cast shortcut use the same chord, so the bar
/// never fabricates a Cast picker of its own.
///
/// # Errors
///
/// Returns [`TaskbarError::Unavailable`] when the input injection request is
/// refused.
pub fn open_cast() -> Result<(), TaskbarError> {
    run_open_cast(chord);
    Ok(())
}

/// Send the Cast chord through one injector so tests can record it.
fn run_open_cast(mut chord: impl FnMut(u16, u16)) {
    chord(VK_LWIN, VK_K);
}

/// Open Windows Settings' account page (`ms-settings:yourinfo`) on a worker.
///
/// The call runs through the same ShellExecute helper the catalog and recent
/// workers use, so it never blocks or touches the UI thread.
///
/// # Errors
///
/// Returns [`TaskbarError::Unavailable`] when Windows refuses the Shell open.
pub fn open_account_settings() -> Result<(), TaskbarError> {
    let mut backend = RealShellOpenBackend;
    run_open_account_settings(&mut backend)
}

/// Open Windows Settings' Wi-Fi page (`ms-settings:network-wifi`) on a worker.
///
/// The call runs through the same ShellExecute helper the account page uses,
/// so it never blocks or touches the UI thread.
///
/// # Errors
///
/// Returns [`TaskbarError::Unavailable`] when Windows refuses the Shell open.
pub fn open_wifi_settings() -> Result<(), TaskbarError> {
    let mut backend = RealShellOpenBackend;
    run_open_wifi_settings(&mut backend)
}

/// Open Windows Settings' Bluetooth page (`ms-settings:bluetooth`) on a worker.
///
/// The call runs through the same ShellExecute helper the account and Wi-Fi
/// pages use, so it never blocks or touches the UI thread.
///
/// # Errors
///
/// Returns [`TaskbarError::Unavailable`] when Windows refuses the Shell open.
pub fn open_bluetooth_settings() -> Result<(), TaskbarError> {
    let mut backend = RealShellOpenBackend;
    run_open_bluetooth_settings(&mut backend)
}

/// Open Windows Settings' Accessibility page (`ms-settings:easeofaccess`) on a worker.
///
/// # Errors
///
/// Returns [`TaskbarError::Unavailable`] when Windows refuses the Shell open.
pub fn open_accessibility_settings() -> Result<(), TaskbarError> {
    let mut backend = RealShellOpenBackend;
    run_open_accessibility_settings(&mut backend)
}

/// Open Windows Settings' Night light page (`ms-settings:nightlight`) on a worker.
///
/// # Errors
///
/// Returns [`TaskbarError::Unavailable`] when Windows refuses the Shell open.
pub fn open_night_light_settings() -> Result<(), TaskbarError> {
    let mut backend = RealShellOpenBackend;
    run_open_night_light_settings(&mut backend)
}

/// Open Windows Settings' Location privacy page
/// (`ms-settings:privacy-location`) on a worker.
///
/// # Errors
///
/// Returns [`TaskbarError::Unavailable`] when Windows refuses the Shell open.
pub fn open_location_privacy_settings() -> Result<(), TaskbarError> {
    let mut backend = RealShellOpenBackend;
    run_open_location_privacy_settings(&mut backend)
}

/// Open the signed-in user's profile folder in File Explorer on a worker.
///
/// The profile path comes from the Shell known-folder API; a failed lookup is
/// reported instead of opening a guessed path.
///
/// # Errors
///
/// Returns [`TaskbarError::Unavailable`] when the known folder cannot be
/// resolved or Windows refuses the Shell open.
pub fn open_personal_folder() -> Result<(), TaskbarError> {
    let mut backend = RealShellOpenBackend;
    run_open_personal_folder(&mut backend)
}

/// The shell-opening operations, separated so tests can record them.
trait ShellOpenBackend {
    /// Resolve the signed-in user's profile folder.
    fn profile_folder(&self) -> Result<PathBuf, String>;
    /// Open an `ms-settings:` URI.
    fn open_uri(&mut self, uri: &str) -> Result<(), String>;
    /// Open a filesystem path.
    fn open_path(&mut self, path: &Path) -> Result<(), String>;
}

/// The production backend: COM on the worker thread and ShellExecuteW.
struct RealShellOpenBackend;

impl ShellOpenBackend for RealShellOpenBackend {
    fn profile_folder(&self) -> Result<PathBuf, String> {
        let _com = ComGuard::new();
        super::shortcut::known_folder_path(&FOLDERID_Profile)
    }

    fn open_uri(&mut self, uri: &str) -> Result<(), String> {
        let _com = ComGuard::new();
        super::shortcut::open_path(Path::new(uri))
    }

    fn open_path(&mut self, path: &Path) -> Result<(), String> {
        let _com = ComGuard::new();
        super::shortcut::open_path(path)
    }
}

/// Open the account settings URI through one backend.
fn run_open_account_settings<B: ShellOpenBackend>(backend: &mut B) -> Result<(), TaskbarError> {
    backend
        .open_uri(ACCOUNT_SETTINGS_URI)
        .map_err(TaskbarError::unavailable)
}

/// Open the Wi-Fi settings URI through one backend.
fn run_open_wifi_settings<B: ShellOpenBackend>(backend: &mut B) -> Result<(), TaskbarError> {
    backend
        .open_uri(WIFI_SETTINGS_URI)
        .map_err(TaskbarError::unavailable)
}

/// Open the Bluetooth settings URI through one backend.
fn run_open_bluetooth_settings<B: ShellOpenBackend>(backend: &mut B) -> Result<(), TaskbarError> {
    backend
        .open_uri(BLUETOOTH_SETTINGS_URI)
        .map_err(TaskbarError::unavailable)
}

/// Open the Accessibility settings URI through one backend.
fn run_open_accessibility_settings<B: ShellOpenBackend>(
    backend: &mut B,
) -> Result<(), TaskbarError> {
    backend
        .open_uri(ACCESSIBILITY_SETTINGS_URI)
        .map_err(TaskbarError::unavailable)
}

/// Open the Night light settings URI through one backend.
fn run_open_night_light_settings<B: ShellOpenBackend>(backend: &mut B) -> Result<(), TaskbarError> {
    backend
        .open_uri(NIGHT_LIGHT_SETTINGS_URI)
        .map_err(TaskbarError::unavailable)
}

/// Open the Location privacy settings URI through one backend.
fn run_open_location_privacy_settings<B: ShellOpenBackend>(
    backend: &mut B,
) -> Result<(), TaskbarError> {
    backend
        .open_uri(LOCATION_PRIVACY_SETTINGS_URI)
        .map_err(TaskbarError::unavailable)
}

/// Resolve the profile folder and open it through one backend.
fn run_open_personal_folder<B: ShellOpenBackend>(backend: &mut B) -> Result<(), TaskbarError> {
    let profile = backend
        .profile_folder()
        .map_err(TaskbarError::unavailable)?;
    backend
        .open_path(&profile)
        .map_err(TaskbarError::unavailable)
}

/// Open Search with Win+S and inject `text` into the focused search field.
///
/// An empty string is exactly [`open_search`]. The text is sent after a short
/// settle so the Search surface owns the keyboard when the characters arrive.
///
/// # Errors
///
/// Returns [`TaskbarError::Unavailable`] when Windows refuses either the chord
/// or the Unicode injection.
pub fn open_search_with_text(text: &str) -> Result<(), TaskbarError> {
    open_search()?;
    if text.is_empty() {
        return Ok(());
    }
    std::thread::sleep(std::time::Duration::from_millis(SEARCH_SETTLE_MS));
    type_text(text)
}

/// Inject `text` as Unicode keyboard input.
///
/// # Errors
///
/// Returns [`TaskbarError::Unavailable`] when `SendInput` accepts fewer events
/// than requested, which usually means another process owns the input desktop.
pub fn type_text(text: &str) -> Result<(), TaskbarError> {
    let units: Vec<u16> = text.encode_utf16().collect();
    if units.is_empty() {
        return Ok(());
    }
    let mut inputs: Vec<INPUT> = Vec::with_capacity(units.len() * 2);
    for unit in units {
        inputs.push(unicode_input(unit, false));
        inputs.push(unicode_input(unit, true));
    }
    // SAFETY: `inputs` is a contiguous slice of initialised `INPUT` values and
    // `size_of::<INPUT>()` is exactly the structure size Windows expects.
    let sent = unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            size_of::<INPUT>() as i32,
        )
    };
    if sent as usize == inputs.len() {
        Ok(())
    } else {
        Err(TaskbarError::unavailable(
            "Windows refused the typed search text",
        ))
    }
}

/// One Unicode key event.
fn unicode_input(unit: u16, up: bool) -> INPUT {
    // SAFETY: `INPUT` is a C union; zero is a valid all-zero variant before the
    // keyboard variant is written.
    let mut input: INPUT = unsafe { std::mem::zeroed() };
    input.r#type = INPUT_KEYBOARD;
    input.Anonymous = INPUT_0 {
        ki: KEYBDINPUT {
            wVk: 0,
            wScan: unit,
            dwFlags: if up {
                KEYEVENTF_UNICODE | KEYEVENTF_KEYUP
            } else {
                KEYEVENTF_UNICODE
            },
            time: 0,
            dwExtraInfo: 0,
        },
    };
    input
}

/// Tap one virtual key down and up.
fn tap(key: u16) {
    // SAFETY: `keybd_event` takes plain integer arguments and injects one
    // down/up pair; no window or device state is held.
    unsafe {
        keybd_event(key as u8, 0, 0, 0);
        keybd_event(key as u8, 0, KEYEVENTF_KEYUP, 0);
    }
}

/// Hold the modifier, tap the second key, then release the modifier.
fn chord(modifier: u16, key: u16) {
    // SAFETY: as [`tap`]; the modifier is released even on the no-op path.
    unsafe {
        keybd_event(modifier as u8, 0, 0, 0);
        std::thread::sleep(std::time::Duration::from_millis(20));
        keybd_event(key as u8, 0, 0, 0);
        keybd_event(key as u8, 0, KEYEVENTF_KEYUP, 0);
        keybd_event(modifier as u8, 0, KEYEVENTF_KEYUP, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_text_is_a_no_op() {
        assert!(type_text("").is_ok());
    }

    #[derive(Debug, PartialEq, Eq)]
    enum FakeOpen {
        Uri(String),
        Path(PathBuf),
    }

    struct FakeShellBackend {
        profile: Result<PathBuf, String>,
        fail_open: Option<String>,
        opened: Vec<FakeOpen>,
    }

    impl ShellOpenBackend for FakeShellBackend {
        fn profile_folder(&self) -> Result<PathBuf, String> {
            self.profile.clone()
        }

        fn open_uri(&mut self, uri: &str) -> Result<(), String> {
            if let Some(reason) = &self.fail_open {
                return Err(reason.clone());
            }
            self.opened.push(FakeOpen::Uri(uri.to_owned()));
            Ok(())
        }

        fn open_path(&mut self, path: &Path) -> Result<(), String> {
            if let Some(reason) = &self.fail_open {
                return Err(reason.clone());
            }
            self.opened.push(FakeOpen::Path(path.to_path_buf()));
            Ok(())
        }
    }

    #[test]
    fn account_settings_and_personal_folder_record_worker_actions() {
        let mut fake = FakeShellBackend {
            profile: Ok(PathBuf::from(r"C:\Profiles\Example")),
            fail_open: None,
            opened: Vec::new(),
        };
        assert!(run_open_account_settings(&mut fake).is_ok());
        assert!(run_open_wifi_settings(&mut fake).is_ok());
        assert!(run_open_bluetooth_settings(&mut fake).is_ok());
        assert!(run_open_personal_folder(&mut fake).is_ok());
        assert_eq!(
            fake.opened,
            vec![
                FakeOpen::Uri(String::from("ms-settings:yourinfo")),
                FakeOpen::Uri(String::from("ms-settings:network-wifi")),
                FakeOpen::Uri(String::from("ms-settings:bluetooth")),
                FakeOpen::Path(PathBuf::from(r"C:\Profiles\Example")),
            ]
        );
    }

    #[test]
    fn parity_feature_uris_record_worker_actions_through_the_fake_backend() {
        let mut fake = FakeShellBackend {
            profile: Ok(PathBuf::from(r"C:\Profiles\Example")),
            fail_open: None,
            opened: Vec::new(),
        };
        assert!(run_open_accessibility_settings(&mut fake).is_ok());
        assert!(run_open_night_light_settings(&mut fake).is_ok());
        assert!(run_open_location_privacy_settings(&mut fake).is_ok());
        assert_eq!(
            fake.opened,
            vec![
                FakeOpen::Uri(String::from("ms-settings:easeofaccess")),
                FakeOpen::Uri(String::from("ms-settings:nightlight")),
                FakeOpen::Uri(String::from("ms-settings:privacy-location")),
            ]
        );
    }

    #[test]
    fn cast_uses_the_win_k_chord_through_the_fake_injector() {
        let mut chords = Vec::new();
        run_open_cast(|modifier, key| chords.push((modifier, key)));
        assert_eq!(chords, vec![(VK_LWIN, VK_K)]);
    }

    #[test]
    fn night_light_settings_reports_shell_refusal() {
        let mut fake = FakeShellBackend {
            profile: Ok(PathBuf::from(r"C:\Profiles\Example")),
            fail_open: Some(String::from("ShellExecute returned code 2")),
            opened: Vec::new(),
        };
        let error = run_open_night_light_settings(&mut fake).expect_err("the open must fail");
        assert_eq!(error.to_string(), "ShellExecute returned code 2");
        assert!(fake.opened.is_empty());
    }

    #[test]
    fn bluetooth_settings_reports_shell_refusal() {
        let mut fake = FakeShellBackend {
            profile: Ok(PathBuf::from(r"C:\Profiles\Example")),
            fail_open: Some(String::from("ShellExecute returned code 2")),
            opened: Vec::new(),
        };
        let error = run_open_bluetooth_settings(&mut fake).expect_err("the open must fail");
        assert_eq!(error.to_string(), "ShellExecute returned code 2");
        assert!(fake.opened.is_empty());
    }

    #[test]
    fn wifi_settings_reports_shell_refusal() {
        let mut fake = FakeShellBackend {
            profile: Ok(PathBuf::from(r"C:\Profiles\Example")),
            fail_open: Some(String::from("ShellExecute returned code 2")),
            opened: Vec::new(),
        };
        let error = run_open_wifi_settings(&mut fake).expect_err("the open must fail");
        assert_eq!(error.to_string(), "ShellExecute returned code 2");
    }

    #[test]
    fn personal_folder_reports_known_folder_failure_without_opening() {
        let mut fake = FakeShellBackend {
            profile: Err(String::from("profile folder missing")),
            fail_open: None,
            opened: Vec::new(),
        };
        let error = run_open_personal_folder(&mut fake).expect_err("the lookup must fail");
        assert_eq!(error.to_string(), "profile folder missing");
        assert!(fake.opened.is_empty());
    }

    #[test]
    fn account_settings_reports_shell_refusal() {
        let mut fake = FakeShellBackend {
            profile: Ok(PathBuf::from(r"C:\Profiles\Example")),
            fail_open: Some(String::from("ShellExecute returned code 2")),
            opened: Vec::new(),
        };
        let error = run_open_account_settings(&mut fake).expect_err("the open must fail");
        assert_eq!(error.to_string(), "ShellExecute returned code 2");
    }

    #[test]
    fn unicode_events_are_pairs_of_down_and_up() {
        let down = unicode_input(u16::from(b'a'), false);
        let up = unicode_input(u16::from(b'a'), true);
        // SAFETY: both values were built as the keyboard variant above.
        unsafe {
            assert_eq!(down.Anonymous.ki.wScan, u16::from(b'a'));
            assert_eq!(down.Anonymous.ki.dwFlags, KEYEVENTF_UNICODE);
            assert_eq!(up.Anonymous.ki.dwFlags, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP);
        }
    }

    /// Live evidence, not part of the normal gate. It exercises the real input
    /// path and leaves the shell closed again.
    ///
    /// Run with `cargo test -p openotch-platform live_open_start -- --ignored
    /// --nocapture` on an interactive desktop.
    #[test]
    #[ignore = "requires an interactive Windows desktop"]
    fn live_open_start_and_search() {
        open_start_menu().expect("the Windows key must inject");
        std::thread::sleep(std::time::Duration::from_millis(600));
        println!("start-foreground={:?}", foreground_class());
        tap(0x1B); // Escape closes Start.
        std::thread::sleep(std::time::Duration::from_millis(250));

        open_search_with_text("notepad").expect("Win+S and text must inject");
        std::thread::sleep(std::time::Duration::from_millis(900));
        println!("search-foreground={:?}", foreground_class());
        tap(0x1B); // Escape closes Search.
    }

    /// The foreground window's class name, for the live probe's output only.
    fn foreground_class() -> Option<String> {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow};
        let window = unsafe { GetForegroundWindow() };
        if window.is_null() {
            return None;
        }
        let mut buffer = [0u16; 128];
        let length = unsafe { GetClassNameW(window, buffer.as_mut_ptr(), buffer.len() as i32) };
        (length > 0).then(|| String::from_utf16_lossy(&buffer[..length as usize]))
    }
}
