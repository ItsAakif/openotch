//! Native Start and Search entry points.
//!
//! The floating bar does not build a Start menu or a search index. Its two
//! shell buttons simulate the same keyboard chords a user presses: the Windows
//! key opens Start and Win+S opens Search. Every key event goes through
//! `SendInput` with the `MapVirtualKeyW` scan code and
//! `KEYEVENTF_EXTENDEDKEY` on the Windows key, so the shell receives real
//! chords instead of scan-code-zero events; a refused injection returns a
//! typed failure. Typed search text is injected with `SendInput` Unicode
//! events after the Search surface has had a moment to appear. Every call runs
//! on the shell worker thread, never in the frame loop.

#![allow(unsafe_code)]

use std::mem::size_of;
use std::path::{Path, PathBuf};

use windows::Win32::UI::Shell::FOLDERID_Profile;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, MAPVK_VK_TO_VSC, MapVirtualKeyW, SendInput, VK_A, VK_D, VK_K, VK_LWIN, VK_N,
    VK_S,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};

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
/// Windows Task Manager executable opened by the tray overflow Manage action.
const TASK_MANAGER_PROGRAM: &str = "taskmgr.exe";
/// Disk Management console snap-in opened through ShellExecute.
const DISK_MANAGEMENT_CONSOLE: &str = "diskmgmt.msc";
/// The classic Safely Remove Hardware host executable.
const SAFE_REMOVAL_PROGRAM: &str = "rundll32.exe";
/// Arguments that open the Safely Remove Hardware applet in shell32.
const SAFE_REMOVAL_PARAMETERS: &str = "shell32.dll,Control_RunDLL hotplug.dll";

/// Open the real Windows Start menu by tapping the Windows key.
///
/// # Errors
///
/// Returns [`TaskbarError::Unavailable`] when the input injection request is
/// refused. The caller reports the failure; the bar never pretends Start opened.
pub fn open_start_menu() -> Result<(), TaskbarError> {
    tap(VK_LWIN)
}

/// Allow the Windows Search host to take the foreground for the Win+S chord.
///
/// Windows only lets the current foreground process hand activation rights to
/// another process. The bar overlay is foreground when its search entry is
/// clicked, so granting `ASFW_ANY` lets Windows Search come forward after the
/// injected chord instead of opening behind the bar.
fn allow_search_foreground() -> Result<(), TaskbarError> {
    // SAFETY: `ASFW_ANY` grants the foreground handoff to the next activating
    // process; the call takes no pointers and touches no memory.
    if unsafe { AllowSetForegroundWindow(ASFW_ANY) } == 0 {
        return Err(TaskbarError::unavailable(
            "Windows refused the foreground handoff for Search",
        ));
    }
    Ok(())
}

/// Hand foreground rights to Windows Search, then inject the Win+S chord.
fn run_open_search(
    allow_foreground: impl FnOnce() -> Result<(), TaskbarError>,
    chord: impl FnOnce() -> Result<(), TaskbarError>,
) -> Result<(), TaskbarError> {
    allow_foreground()?;
    chord()
}

/// Open the real Windows Search surface with Win+S.
///
/// The foreground handoff runs before the chord so Windows Search can take the
/// foreground when it appears.
///
/// # Errors
///
/// Returns [`TaskbarError::Unavailable`] when Windows refuses the foreground
/// handoff or the input injection request.
pub fn open_search() -> Result<(), TaskbarError> {
    run_open_search(allow_search_foreground, || chord(VK_LWIN, VK_S))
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
    chord(VK_LWIN, VK_A)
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
    chord(VK_LWIN, VK_N)
}

/// Minimize every window and show the desktop with Win+D.
///
/// # Errors
///
/// Returns [`TaskbarError::Unavailable`] when the input injection request is
/// refused.
pub fn show_desktop() -> Result<(), TaskbarError> {
    chord(VK_LWIN, VK_D)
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
    run_open_cast(chord)
}

/// Send the Cast chord through one injector so tests can record it.
fn run_open_cast(
    mut chord: impl FnMut(u16, u16) -> Result<(), TaskbarError>,
) -> Result<(), TaskbarError> {
    chord(VK_LWIN, VK_K)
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

/// Open Windows Task Manager on a worker.
///
/// # Errors
///
/// Returns [`TaskbarError::Unavailable`] when Windows refuses the Shell open.
pub fn open_task_manager() -> Result<(), TaskbarError> {
    let mut backend = RealShellOpenBackend;
    run_open_program(&mut backend, TASK_MANAGER_PROGRAM, None)
}

/// Open Windows Disk Management (`diskmgmt.msc`) on a worker.
///
/// # Errors
///
/// Returns [`TaskbarError::Unavailable`] when Windows refuses the Shell open.
pub fn open_disk_management() -> Result<(), TaskbarError> {
    let mut backend = RealShellOpenBackend;
    run_open_program(&mut backend, DISK_MANAGEMENT_CONSOLE, None)
}

/// Open the Windows Safely Remove Hardware dialog on a worker.
///
/// # Errors
///
/// Returns [`TaskbarError::Unavailable`] when Windows refuses the Shell open.
pub fn open_safely_remove_hardware() -> Result<(), TaskbarError> {
    let mut backend = RealShellOpenBackend;
    run_open_program(
        &mut backend,
        SAFE_REMOVAL_PROGRAM,
        Some(SAFE_REMOVAL_PARAMETERS),
    )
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
    /// Run one program with optional parameters through ShellExecute.
    fn run_program(&mut self, program: &str, parameters: Option<&str>) -> Result<(), String>;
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

    fn run_program(&mut self, program: &str, parameters: Option<&str>) -> Result<(), String> {
        let _com = ComGuard::new();
        super::shortcut::shell_execute(std::ffi::OsStr::new(program), "open", parameters)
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

/// Run one program with optional parameters through one backend.
fn run_open_program<B: ShellOpenBackend>(
    backend: &mut B,
    program: &str,
    parameters: Option<&str>,
) -> Result<(), TaskbarError> {
    backend
        .run_program(program, parameters)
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

/// Delay between the modifier key-down and the second key, in milliseconds.
const CHORD_SETTLE_MS: u64 = 20;

/// One keyboard stroke in virtual-key terms before it becomes a `SendInput` event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct KeyStroke {
    /// Virtual key code.
    vk: u16,
    /// Whether this is the key-up event.
    up: bool,
    /// Whether the key is extended; the Windows key is always extended.
    extended: bool,
}

impl KeyStroke {
    /// Build one stroke for `vk`, flagging the extended Windows key.
    const fn new(vk: u16, up: bool) -> Self {
        Self {
            vk,
            up,
            extended: vk == VK_LWIN,
        }
    }
}

/// The two strokes of one tap: key down then key up.
fn tap_strokes(key: u16) -> [KeyStroke; 2] {
    [KeyStroke::new(key, false), KeyStroke::new(key, true)]
}

/// The four strokes of a chord: modifier down, key down, key up, modifier up.
fn chord_strokes(modifier: u16, key: u16) -> [KeyStroke; 4] {
    [
        KeyStroke::new(modifier, false),
        KeyStroke::new(key, false),
        KeyStroke::new(key, true),
        KeyStroke::new(modifier, true),
    ]
}

/// Convert one stroke into a `SendInput` keyboard event.
///
/// The scan code comes from `MapVirtualKeyW(VK_TO_VSC)` and the Windows key
/// carries `KEYEVENTF_EXTENDEDKEY`, so the shell hook receives the real chord.
fn stroke_input(stroke: KeyStroke, scan_of: &mut impl FnMut(u16) -> u16) -> INPUT {
    let scan = scan_of(stroke.vk);
    let mut flags = 0u32;
    if stroke.up {
        flags |= KEYEVENTF_KEYUP;
    }
    if stroke.extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    // SAFETY: `INPUT` is a C union; zero is a valid all-zero value before the
    // keyboard variant is written.
    let mut input: INPUT = unsafe { std::mem::zeroed() };
    input.r#type = INPUT_KEYBOARD;
    input.Anonymous = INPUT_0 {
        ki: KEYBDINPUT {
            wVk: stroke.vk,
            wScan: scan,
            dwFlags: flags,
            time: 0,
            dwExtraInfo: 0,
        },
    };
    input
}

/// Inject one batch of strokes through a sender; typed failure when refused.
///
/// Returns [`TaskbarError::Unavailable`] when Windows accepted fewer events
/// than requested, which usually means another process owns the input desktop.
fn send_strokes(
    strokes: &[KeyStroke],
    mut scan_of: impl FnMut(u16) -> u16,
    mut send: impl FnMut(&[INPUT]) -> usize,
) -> Result<(), TaskbarError> {
    let inputs: Vec<INPUT> = strokes
        .iter()
        .map(|stroke| stroke_input(*stroke, &mut scan_of))
        .collect();
    if send(&inputs) == inputs.len() {
        Ok(())
    } else {
        Err(TaskbarError::unavailable(
            "Windows refused the keyboard shortcut",
        ))
    }
}

/// Map one virtual key to its scan code.
fn scan_code(vk: u16) -> u16 {
    // SAFETY: `MapVirtualKeyW` maps a virtual-key code to its scan code and
    // touches no memory.
    unsafe { MapVirtualKeyW(u32::from(vk), MAPVK_VK_TO_VSC) as u16 }
}

/// Send one batch of keyboard events through `SendInput`.
fn send_input(inputs: &[INPUT]) -> usize {
    // SAFETY: `inputs` is a contiguous slice of initialised `INPUT` values and
    // `size_of::<INPUT>()` is exactly the structure size Windows expects.
    let sent = unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            size_of::<INPUT>() as i32,
        )
    };
    sent as usize
}

/// Tap one virtual key down and up through `SendInput`.
fn tap(key: u16) -> Result<(), TaskbarError> {
    send_strokes(&tap_strokes(key), scan_code, send_input)
}

/// Hold the modifier, tap the second key, then release the modifier.
fn chord(modifier: u16, key: u16) -> Result<(), TaskbarError> {
    let strokes = chord_strokes(modifier, key);
    send_strokes(&strokes[..1], scan_code, send_input)?;
    std::thread::sleep(std::time::Duration::from_millis(CHORD_SETTLE_MS));
    send_strokes(&strokes[1..], scan_code, send_input)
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
        Program(String, Option<String>),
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

        fn run_program(&mut self, program: &str, parameters: Option<&str>) -> Result<(), String> {
            if let Some(reason) = &self.fail_open {
                return Err(reason.clone());
            }
            self.opened.push(FakeOpen::Program(
                program.to_owned(),
                parameters.map(str::to_owned),
            ));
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
        run_open_cast(|modifier, key| {
            chords.push((modifier, key));
            Ok(())
        })
        .expect("fake injector accepts the chord");
        assert_eq!(chords, vec![(VK_LWIN, VK_K)]);
    }

    #[test]
    fn cast_reports_a_refused_chord_honestly() {
        let error = run_open_cast(|_, _| Err(TaskbarError::unavailable("input desktop busy")))
            .expect_err("a refused chord must surface");
        assert_eq!(error.to_string(), "input desktop busy");
    }

    /// Record one batch the fake sender receives as `(vk, scan, flags)`.
    fn recorded_batch(
        strokes: &[KeyStroke],
        fake_scan: impl FnMut(u16) -> u16,
    ) -> Result<Vec<(u16, u16, u32)>, TaskbarError> {
        let mut recorded = Vec::new();
        send_strokes(strokes, fake_scan, |inputs| {
            recorded = inputs
                .iter()
                // SAFETY: each value was built as the keyboard variant above.
                .map(|input| unsafe {
                    (
                        input.Anonymous.ki.wVk,
                        input.Anonymous.ki.wScan,
                        input.Anonymous.ki.dwFlags,
                    )
                })
                .collect();
            inputs.len()
        })?;
        Ok(recorded)
    }

    #[test]
    fn chord_strokes_carry_the_mapped_scan_code_and_extended_windows_flag() {
        let fake_scan = |vk: u16| match vk {
            VK_LWIN => 0x5B,
            VK_S => 0x1F,
            other => other,
        };
        let recorded = recorded_batch(&chord_strokes(VK_LWIN, VK_S), fake_scan)
            .expect("the fake sender accepts every event");
        assert_eq!(
            recorded,
            vec![
                (VK_LWIN, 0x5Bu16, KEYEVENTF_EXTENDEDKEY),
                (VK_S, 0x1F, 0),
                (VK_S, 0x1F, KEYEVENTF_KEYUP),
                (VK_LWIN, 0x5B, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP),
            ],
            "Win down/up are extended, S carries its mapped scan code, and the order is chord order"
        );
        assert_ne!(
            recorded[0].1, 0,
            "the Windows key never injects a scan-code-zero event"
        );
        let tap = recorded_batch(&tap_strokes(VK_LWIN), fake_scan).expect("tap");
        assert_eq!(
            tap,
            vec![
                (VK_LWIN, 0x5B, KEYEVENTF_EXTENDEDKEY),
                (VK_LWIN, 0x5B, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP),
            ]
        );
        let letter = recorded_batch(&chord_strokes(VK_LWIN, VK_A), fake_scan).expect("chord");
        assert_eq!(letter[1].0, VK_A);
        assert_eq!(
            letter[1].2 & KEYEVENTF_EXTENDEDKEY,
            0,
            "letters stay non-extended"
        );
    }

    #[test]
    fn search_hands_foreground_to_windows_search_before_injecting_the_chord() {
        let steps = std::cell::RefCell::new(Vec::new());
        run_open_search(
            || {
                steps.borrow_mut().push("handoff");
                Ok(())
            },
            || {
                steps.borrow_mut().push("chord");
                Ok(())
            },
        )
        .expect("handoff then chord succeeds");
        assert_eq!(*steps.borrow(), vec!["handoff", "chord"]);

        let mut injected = 0;
        let error = run_open_search(
            || {
                Err(TaskbarError::unavailable(
                    "Windows refused the foreground handoff for Search",
                ))
            },
            || {
                injected += 1;
                Ok(())
            },
        )
        .expect_err("a refused foreground handoff surfaces");
        assert_eq!(
            error.to_string(),
            "Windows refused the foreground handoff for Search"
        );
        assert_eq!(
            injected, 0,
            "no chord is injected when the foreground handoff is refused"
        );

        let error = run_open_search(
            || Ok(()),
            || {
                Err(TaskbarError::unavailable(
                    "Windows refused the keyboard shortcut",
                ))
            },
        )
        .expect_err("a refused chord surfaces");
        assert_eq!(error.to_string(), "Windows refused the keyboard shortcut");
    }

    #[test]
    fn a_refused_send_input_batch_returns_a_typed_failure() {
        let error = send_strokes(
            &chord_strokes(VK_LWIN, VK_S),
            |vk| vk,
            |inputs| inputs.len().saturating_sub(1),
        )
        .expect_err("a short SendInput count is a failure");
        assert_eq!(error.to_string(), "Windows refused the keyboard shortcut");
        assert!(
            send_strokes(
                &chord_strokes(VK_LWIN, VK_S),
                |vk| vk,
                |inputs| inputs.len()
            )
            .is_ok(),
            "a full count succeeds"
        );
    }

    #[test]
    fn manage_actions_open_task_manager_disk_management_and_safely_remove() {
        let mut fake = FakeShellBackend {
            profile: Ok(PathBuf::from(r"C:\Profiles\Example")),
            fail_open: None,
            opened: Vec::new(),
        };
        assert!(run_open_program(&mut fake, TASK_MANAGER_PROGRAM, None).is_ok());
        assert!(run_open_program(&mut fake, DISK_MANAGEMENT_CONSOLE, None).is_ok());
        assert!(
            run_open_program(
                &mut fake,
                SAFE_REMOVAL_PROGRAM,
                Some(SAFE_REMOVAL_PARAMETERS)
            )
            .is_ok()
        );
        assert_eq!(
            fake.opened,
            vec![
                FakeOpen::Program(String::from("taskmgr.exe"), None),
                FakeOpen::Program(String::from("diskmgmt.msc"), None),
                FakeOpen::Program(
                    String::from("rundll32.exe"),
                    Some(String::from("shell32.dll,Control_RunDLL hotplug.dll")),
                ),
            ]
        );
        fake.fail_open = Some(String::from("ShellExecute returned code 2"));
        let error = run_open_program(&mut fake, DISK_MANAGEMENT_CONSOLE, None)
            .expect_err("a refused Shell open must surface");
        assert_eq!(error.to_string(), "ShellExecute returned code 2");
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
        tap(0x1B).expect("Escape closes Start"); // Escape closes Start.
        std::thread::sleep(std::time::Duration::from_millis(250));

        open_search_with_text("notepad").expect("Win+S and text must inject");
        std::thread::sleep(std::time::Duration::from_millis(900));
        println!("search-foreground={:?}", foreground_class());
        tap(0x1B).expect("Escape closes Search"); // Escape closes Search.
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
