//! Global hotkey worker and pure chord helpers.
//!
//! One worker thread creates a message-only window and blocks in
//! `GetMessageW`. A tiny relay thread posts a thread message when a command
//! arrives; `Set` registers or unregisters the chord with `RegisterHotKey`
//! and `MOD_NOREPEAT`, and each `WM_HOTKEY` becomes one [`HotkeyEvent::Pressed`].
//! Conflicts and other Win32 failures come back as typed [`HotkeyError`] values
//! on the command's reply channel. The worker is not started live in this
//! slice; tests cover the pure chord/error mapping and [`fake::FakeHotkey`]
//! only and never call `RegisterHotKey`.
#![allow(unsafe_code)]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::fmt;
use std::mem::size_of;
use std::ops::BitOr;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use windows_sys::Win32::Foundation::{
    ERROR_CLASS_ALREADY_EXISTS, ERROR_HOTKEY_ALREADY_REGISTERED, GetLastError, HWND, LPARAM,
    LRESULT, WPARAM,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MOD_ALT,
    MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey, SendInput, UnregisterHotKey,
    VK_SPACE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    HWND_MESSAGE, KBDLLHOOKSTRUCT, LLKHF_EXTENDED, LLKHF_INJECTED, LLKHF_LOWER_IL_INJECTED, MSG,
    PM_NOREMOVE, PeekMessageW, PostThreadMessageW, RegisterClassW, SetWindowsHookExW,
    TranslateMessage, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_APP, WM_HOTKEY, WM_KEYUP,
    WM_SYSKEYUP, WNDCLASSW,
};

/// Message posted by the relay when hotkey commands are queued.
const WM_HOTKEY_COMMAND: u32 = WM_APP + 0x61;
/// Message posted by the relay when the command channel closed.
const WM_HOTKEY_STOP: u32 = WM_APP + 0x62;
/// The one registration id owned by the worker window.
const HOTKEY_ID: i32 = 1;
/// Window class name of the worker's message-only window.
const CLASS_NAME: &str = "OpenotchHotkeyWorker";

/// A set of modifier keys held with a global hotkey.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct HotkeyModifiers(u32);

impl HotkeyModifiers {
    /// No modifier keys.
    pub const NONE: Self = Self(0);
    /// The Alt modifier.
    pub const ALT: Self = Self(MOD_ALT);
    /// The Ctrl modifier.
    pub const CONTROL: Self = Self(MOD_CONTROL);
    /// The Shift modifier.
    pub const SHIFT: Self = Self(MOD_SHIFT);
    /// The Windows key modifier.
    pub const WIN: Self = Self(MOD_WIN);

    /// The raw Win32 `MOD_*` bits.
    #[must_use]
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Whether no modifier is set.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Whether every modifier in `other` is set.
    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// Combine two modifier sets.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl BitOr for HotkeyModifiers {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        self.union(other)
    }
}

/// A non-modifier key in a global hotkey chord.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum HotkeyKey {
    /// The Space bar.
    Space,
}

impl HotkeyKey {
    /// The key's display label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Space => "Space",
        }
    }

    /// The Win32 virtual-key code.
    #[must_use]
    pub const fn virtual_key(self) -> u32 {
        match self {
            Self::Space => VK_SPACE as u32,
        }
    }
}

/// A modifier set plus one key, formatted as a user-facing chord.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HotkeyChord {
    /// Held modifier keys.
    pub modifiers: HotkeyModifiers,
    /// The main key.
    pub key: HotkeyKey,
}

impl HotkeyChord {
    /// The HyperSearch default chord, Alt+Space.
    #[must_use]
    pub const fn alt_space() -> Self {
        Self {
            modifiers: HotkeyModifiers::ALT,
            key: HotkeyKey::Space,
        }
    }
}

impl fmt::Display for HotkeyChord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut first = true;
        for (flag, label) in [
            (HotkeyModifiers::CONTROL, "Ctrl"),
            (HotkeyModifiers::ALT, "Alt"),
            (HotkeyModifiers::SHIFT, "Shift"),
            (HotkeyModifiers::WIN, "Win"),
        ] {
            if self.modifiers.contains(flag) {
                if !first {
                    f.write_str("+")?;
                }
                f.write_str(label)?;
                first = false;
            }
        }
        if !first {
            f.write_str("+")?;
        }
        f.write_str(self.key.label())
    }
}

/// Why a hotkey registration could not be applied.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum HotkeyError {
    /// Another application already registered the same chord.
    Conflict,
    /// Windows rejected the chord for another reason.
    Unavailable(String),
    /// The worker thread could not be started.
    Spawn,
}

impl HotkeyError {
    /// Map a Win32 error code to the typed registration failure.
    #[must_use]
    pub fn from_win32_code(code: u32) -> Self {
        if code == ERROR_HOTKEY_ALREADY_REGISTERED {
            Self::Conflict
        } else {
            Self::Unavailable(format!("Windows error {code}"))
        }
    }
}

impl fmt::Display for HotkeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Conflict => f.write_str("hotkey is already registered by another application"),
            Self::Unavailable(reason) => write!(f, "hotkey unavailable: {reason}"),
            Self::Spawn => f.write_str("hotkey worker thread could not start"),
        }
    }
}

impl std::error::Error for HotkeyError {}

/// The UI-facing registration status of one global shortcut.
///
/// Stored by the live search host and shown on the Search settings page; it
/// never claims a chord is active when Windows refused it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum HotkeyRegistration {
    /// No shortcut is active (HyperSearch or the global shortcut is off).
    #[default]
    Disabled,
    /// The chord is registered and the worker reports presses.
    Registered,
    /// Another application already owns the chord.
    Conflict,
    /// Windows rejected the chord for another reason.
    Unavailable(String),
}

impl HotkeyRegistration {
    /// Map one worker registration reply into the display status.
    #[must_use]
    pub fn from_result(result: Result<(), HotkeyError>) -> Self {
        match result {
            Ok(()) => Self::Registered,
            Err(HotkeyError::Conflict) => Self::Conflict,
            Err(HotkeyError::Unavailable(reason)) => Self::Unavailable(reason),
            Err(HotkeyError::Spawn) => {
                Self::Unavailable(String::from("the hotkey worker thread could not start"))
            }
        }
    }

    /// The short label shown beside the Search page shortcut switch.
    #[must_use]
    pub const fn label(&self) -> &'static str {
        match self {
            Self::Disabled => "Disabled",
            Self::Registered => "Registered",
            Self::Conflict => "Conflict",
            Self::Unavailable(_) => "Unavailable",
        }
    }

    /// Whether registration failed and a retry can be attempted.
    #[must_use]
    pub const fn is_failure(&self) -> bool {
        matches!(self, Self::Conflict | Self::Unavailable(_))
    }
}

/// One command sent to the hotkey worker.
#[derive(Debug)]
pub enum HotkeyCommand {
    /// Register the chord when `enabled`, otherwise unregister it.
    Set {
        /// The chord to register or unregister.
        chord: HotkeyChord,
        /// Whether the chord should be active afterwards.
        enabled: bool,
        /// One-shot reply carrying the typed registration result.
        reply: Sender<Result<(), HotkeyError>>,
    },
}

/// One event sent from the hotkey worker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotkeyEvent {
    /// The registered chord was pressed once.
    Pressed {
        /// The chord that fired.
        chord: HotkeyChord,
    },
}

/// Starts the global hotkey worker.
#[derive(Clone, Copy, Debug, Default)]
pub struct HotkeyService;

impl HotkeyService {
    /// Start the worker thread and return its command and event channels.
    ///
    /// Each [`HotkeyCommand::Set`] receives exactly one reply. The worker stops
    /// when the command sender is dropped.
    ///
    /// # Errors
    ///
    /// Returns [`HotkeyError::Spawn`] when the worker thread cannot start.
    pub fn start() -> Result<(Sender<HotkeyCommand>, Receiver<HotkeyEvent>), HotkeyError> {
        let (command_tx, command_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();
        let spawned = thread::Builder::new()
            .name(String::from("openotch-hotkey"))
            .spawn(move || run(command_rx, event_tx));
        if spawned.is_err() {
            return Err(HotkeyError::Spawn);
        }
        // The join handle is dropped on purpose: the worker lives for the
        // process and stops when the command sender is dropped.
        Ok((command_tx, event_rx))
    }
}

/// Fake hotkey channels for tests: records requests and injects presses.
pub mod fake {
    use super::{HotkeyChord, HotkeyCommand, HotkeyError, HotkeyEvent};
    use std::sync::mpsc::{self, Receiver, Sender};

    /// A Win32-free hotkey worker double.
    ///
    /// The bar receives [`Self::sender`]; tests call [`Self::pump`] to record
    /// queued `Set` requests and answer them with the configured reply, then
    /// read [`Self::recorded`]. [`Self::inject`] sends a press to the receiver
    /// returned by [`Self::take_events`].
    pub struct FakeHotkey {
        sender: Sender<HotkeyCommand>,
        receiver: Receiver<HotkeyCommand>,
        event_tx: Sender<HotkeyEvent>,
        event_rx: Option<Receiver<HotkeyEvent>>,
        recorded: Vec<(HotkeyChord, bool)>,
        reply: Result<(), HotkeyError>,
    }

    impl Default for FakeHotkey {
        fn default() -> Self {
            Self::new()
        }
    }

    impl FakeHotkey {
        /// Create a fake that replies `Ok(())` to every request.
        #[must_use]
        pub fn new() -> Self {
            let (sender, receiver) = mpsc::channel();
            let (event_tx, event_rx) = mpsc::channel();
            Self {
                sender,
                receiver,
                event_tx,
                event_rx: Some(event_rx),
                recorded: Vec::new(),
                reply: Ok(()),
            }
        }

        /// A clone of the command sender to attach to a settings surface.
        #[must_use]
        pub fn sender(&self) -> Sender<HotkeyCommand> {
            self.sender.clone()
        }

        /// Take the event receiver the UI should consume.
        pub fn take_events(&mut self) -> Option<Receiver<HotkeyEvent>> {
            self.event_rx.take()
        }

        /// Choose the reply every later `Set` request receives.
        pub fn set_reply(&mut self, reply: Result<(), HotkeyError>) {
            self.reply = reply;
        }

        /// Record every queued request and send its configured reply.
        pub fn pump(&mut self) {
            while let Ok(HotkeyCommand::Set {
                chord,
                enabled,
                reply,
            }) = self.receiver.try_recv()
            {
                self.recorded.push((chord, enabled));
                // The caller may have dropped its one-shot receiver; the
                // recorded request is still the evidence.
                let _ = reply.send(self.reply.clone());
            }
        }

        /// Every `Set` request received so far, in order.
        pub fn recorded(&mut self) -> &[(HotkeyChord, bool)] {
            self.pump();
            &self.recorded
        }

        /// Inject one press as if the worker had received `WM_HOTKEY`.
        ///
        /// Returns false when the event receiver was dropped.
        pub fn inject(&self, event: HotkeyEvent) -> bool {
            self.event_tx.send(event).is_ok()
        }
    }
}

/// One Openotch action requested by the Win-key hook.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WinKeyAction {
    /// The lone Windows key was released: open Openotch Start.
    WindowsKey,
    /// Win+S or Win+Q: open Openotch's own search route.
    SystemSearch,
}

/// Virtual-key codes the Win-key hook state machine observes.
const VK_LWIN_CODE: u32 = 0x5B;
const VK_RWIN_CODE: u32 = 0x5C;
const VK_S_CODE: u32 = 0x53;
const VK_Q_CODE: u32 = 0x51;
const VK_LSHIFT_CODE: u32 = 0xA0;
const VK_RSHIFT_CODE: u32 = 0xA1;
const VK_LCONTROL_CODE: u32 = 0xA2;
const VK_RCONTROL_CODE: u32 = 0xA3;
const VK_LMENU_CODE: u32 = 0xA4;
const VK_RMENU_CODE: u32 = 0xA5;
/// Message posted to the hook worker thread to stop and uninstall the hook.
const WM_WIN_KEY_STOP: u32 = WM_APP + 0x71;
/// Most time `start` waits for the worker to report hook installation.
const INSTALL_TIMEOUT: Duration = Duration::from_secs(2);
/// Extra info value stamped on injected Win keys.
const INJECTED_WIN_EXTRA: usize = 0x4F54_574B;
/// Extra info value stamped on replayed combo key-downs.
const INJECTED_KEY_EXTRA: usize = 0x4F54_4B59;

/// One raw keyboard event observed by the low-level hook.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WinKeyInput {
    /// Virtual-key code from KBDLLHOOKSTRUCT.
    pub virtual_key: u32,
    /// Hardware scan code from KBDLLHOOKSTRUCT.
    pub scan_code: u32,
    /// Whether the event carried the extended-key flag.
    pub extended: bool,
    /// Whether this is a key-up event.
    pub up: bool,
    /// Whether Windows flagged the event as injected or lower-integrity.
    pub injected: bool,
}

/// One synthetic event the hook injects back into the input stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WinKeyInjection {
    /// Synthetic left-Windows key down.
    WinDown,
    /// Synthetic left-Windows key up.
    WinUp,
    /// Replay of the first combo key-down, after the synthetic Win-down.
    KeyDown(WinKeyInput),
}

/// What the hook does with one event and any synthetic events to inject.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WinKeyEffects {
    /// Swallow the event instead of passing it to the next hook.
    pub suppress: bool,
    /// Inject a synthetic Win key down (true) or up (false).
    pub inject_win: Option<bool>,
    /// Replay the original combo key-down after the synthetic Win-down.
    pub replay_key: Option<WinKeyInput>,
    /// Openotch action to emit for this event.
    pub action: Option<WinKeyAction>,
}

/// Pure Win-key hook state machine.
///
/// The real Win key is swallowed; a pass-through combo queues a synthetic
/// Win-down followed by a replay of its first key-down, then releases the
/// synthetic Win on the physical Win-up. The machine trusts only observed
/// events, never async key state (a swallowed Win-down never updates it).
/// Injected events never reach the machine; a repeated Win-down, reset or
/// stop releases a stale synthetic Win-down.
#[derive(Clone, Debug, Default)]
pub struct WinKeyMachine {
    /// Physical Win key whose down event was swallowed.
    win_down: Option<u32>,
    /// Whether a synthetic Win-down was injected for a passed-through combo.
    synthetic_down: bool,
    /// Whether Win+S or Win+Q was consumed for this Win press.
    consumed: bool,
    /// Physical modifier keys currently held.
    shift: bool,
    control: bool,
    alt: bool,
}

impl WinKeyMachine {
    /// A machine with no Win key held.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether any Win key state is currently held.
    #[must_use]
    pub fn is_holding_win(&self) -> bool {
        self.win_down.is_some()
    }

    /// Release any held Win state, returning a synthetic Win-up when needed.
    #[must_use]
    pub fn reset(&mut self) -> WinKeyEffects {
        let inject_win = self.synthetic_down.then_some(false);
        *self = Self::new();
        WinKeyEffects {
            inject_win,
            ..WinKeyEffects::default()
        }
    }

    /// Apply one non-injected key event in observed order.
    pub fn handle(&mut self, input: WinKeyInput) -> WinKeyEffects {
        if input.injected {
            return WinKeyEffects::default();
        }
        let key = input.virtual_key;
        match key {
            VK_LSHIFT_CODE | VK_RSHIFT_CODE => self.shift = !input.up,
            VK_LCONTROL_CODE | VK_RCONTROL_CODE => self.control = !input.up,
            VK_LMENU_CODE | VK_RMENU_CODE => self.alt = !input.up,
            _ => {}
        }
        if is_win_key(key) {
            return self.handle_win(key, input.up);
        }
        if self.win_down.is_none() {
            return WinKeyEffects::default();
        }
        let is_search_key = matches!(key, VK_S_CODE | VK_Q_CODE);
        if is_search_key && !self.shift && !self.control && !self.alt {
            if input.up {
                return WinKeyEffects {
                    suppress: self.consumed,
                    ..WinKeyEffects::default()
                };
            }
            if self.consumed {
                return WinKeyEffects {
                    suppress: true,
                    ..WinKeyEffects::default()
                };
            }
            self.consumed = true;
            return WinKeyEffects {
                suppress: true,
                action: Some(WinKeyAction::SystemSearch),
                ..WinKeyEffects::default()
            };
        }
        if input.up || self.consumed || self.synthetic_down {
            return WinKeyEffects::default();
        }
        // First non-search combo key-down: swallow it, inject Win-down and
        // replay this key-down after it so Win+E, Win+Shift+S and every other
        // native combo reaches the OS in order with Win held.
        self.synthetic_down = true;
        WinKeyEffects {
            suppress: true,
            inject_win: Some(true),
            replay_key: Some(input),
            action: None,
        }
    }

    fn handle_win(&mut self, key: u32, up: bool) -> WinKeyEffects {
        if up {
            if self.win_down.is_none() {
                // A release for a Win key we never swallowed: pass it through.
                return WinKeyEffects::default();
            }
            let synthetic = self.synthetic_down;
            let action = if synthetic || self.consumed {
                None
            } else {
                Some(WinKeyAction::WindowsKey)
            };
            let inject_win = synthetic.then_some(false);
            let held = Self {
                shift: self.shift,
                control: self.control,
                alt: self.alt,
                ..Self::default()
            };
            *self = held;
            return WinKeyEffects {
                suppress: true,
                inject_win,
                action,
                ..WinKeyEffects::default()
            };
        }
        // Win-down is always swallowed. A repeated down starts a fresh press
        // and releases a stale synthetic Win-down from a lost release, so a
        // stuck modifier recovers on explicit reset, a new Win press or stop.
        let inject_win = (self.win_down.is_some() && self.synthetic_down).then_some(false);
        self.win_down = Some(key);
        self.synthetic_down = false;
        self.consumed = false;
        WinKeyEffects {
            suppress: true,
            inject_win,
            ..WinKeyEffects::default()
        }
    }
}

fn is_win_key(key: u32) -> bool {
    matches!(key, VK_LWIN_CODE | VK_RWIN_CODE)
}

/// Apply one hook input through the machine, performing injections and actions.
///
/// Injected events pass through untouched. A pass-through combo queues the
/// synthetic Win-down before the replayed key-down, in that order.
pub fn apply_win_key_event(
    machine: &mut WinKeyMachine,
    input: WinKeyInput,
    inject: &mut dyn FnMut(WinKeyInjection),
    emit: &mut dyn FnMut(WinKeyAction),
) -> bool {
    if input.injected {
        return false;
    }
    let effects = machine.handle(input);
    if let Some(down) = effects.inject_win {
        inject(if down {
            WinKeyInjection::WinDown
        } else {
            WinKeyInjection::WinUp
        });
    }
    if let Some(replay) = effects.replay_key {
        inject(WinKeyInjection::KeyDown(replay));
    }
    if let Some(action) = effects.action {
        emit(action);
    }
    effects.suppress
}

/// Handle to a running Win-key hook worker.
///
/// Dropping the handle uninstalls the low-level hook. If a synthetic Win-down
/// was injected for a pass-through combo, the worker resets its machine and
/// injects the matching Win release before it exits, so the Windows key can
/// never stick.
pub struct WinKeyHook {
    thread_id: Option<u32>,
}

impl WinKeyHook {
    /// Stop the hook worker now; idempotent and also done on drop.
    pub fn stop(mut self) {
        self.stop_inner();
    }

    fn stop_inner(&mut self) {
        if let Some(thread_id) = self.thread_id.take() {
            // SAFETY: the id belongs to our hook worker thread whose message
            // queue exists; a failed post means the worker already exited.
            let _ = unsafe { PostThreadMessageW(thread_id, WM_WIN_KEY_STOP, 0, 0) };
        }
    }
}

impl Drop for WinKeyHook {
    fn drop(&mut self) {
        self.stop_inner();
    }
}

impl fmt::Debug for WinKeyHook {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("WinKeyHook")
            .field("running", &self.thread_id.is_some())
            .finish()
    }
}

/// Starts the global Win / Win+S low-level keyboard hook worker.
#[derive(Clone, Copy, Debug, Default)]
pub struct WinKeyHookService;

impl WinKeyHookService {
    /// Install the WH_KEYBOARD_LL hook on a dedicated message-loop thread.
    ///
    /// `on_action` runs on the hook worker thread for each Openotch action
    /// (lone Win, Win+S/Win+Q) and should only marshal a cheap command to the
    /// UI thread. Win+E, Win+Shift+S and every other Win combo pass through
    /// with a synthesized Win-down followed by a replayed combo key-down. A
    /// hook that cannot be installed returns a typed error and leaves the
    /// system keyboard untouched.
    ///
    /// # Errors
    ///
    /// Returns [`HotkeyError::Spawn`] when the worker thread cannot start and
    /// [`HotkeyError::Unavailable`] with the Win32 reason when the hook fails
    /// to install.
    pub fn start(
        on_action: impl Fn(WinKeyAction) + Send + 'static,
    ) -> Result<WinKeyHook, HotkeyError> {
        let (installed_tx, installed_rx) = mpsc::channel();
        let spawned = thread::Builder::new()
            .name(String::from("openotch-winkey-hook"))
            .spawn(move || run_win_key_hook(Box::new(on_action), installed_tx));
        if spawned.is_err() {
            return Err(HotkeyError::Spawn);
        }
        match installed_rx.recv_timeout(INSTALL_TIMEOUT) {
            Ok(Ok(thread_id)) => Ok(WinKeyHook {
                thread_id: Some(thread_id),
            }),
            Ok(Err(error)) => Err(error),
            Err(_) => Err(HotkeyError::Unavailable(String::from(
                "the Win-key hook worker did not report installation",
            ))),
        }
    }
}

/// Worker-thread state read by the low-level hook callback.
struct WinKeyRuntime {
    machine: WinKeyMachine,
    actions: Box<dyn Fn(WinKeyAction) + Send>,
}

thread_local! {
    /// Hook worker state; only the worker thread's hook callback reads it.
    static WIN_KEY_RUNTIME: RefCell<Option<WinKeyRuntime>> = const { RefCell::new(None) };
}

/// Build the INPUT for one synthetic hook injection.
fn injection_input(injection: WinKeyInjection) -> INPUT {
    let (virtual_key, scan_code, flags, extra_info) = match injection {
        WinKeyInjection::WinDown => (VK_LWIN_CODE as u16, 0, 0, INJECTED_WIN_EXTRA),
        WinKeyInjection::WinUp => (VK_LWIN_CODE as u16, 0, KEYEVENTF_KEYUP, INJECTED_WIN_EXTRA),
        WinKeyInjection::KeyDown(replay) => (
            replay.virtual_key as u16,
            replay.scan_code as u16,
            if replay.extended {
                KEYEVENTF_EXTENDEDKEY
            } else {
                0
            },
            INJECTED_KEY_EXTRA,
        ),
    };
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: windows_sys::Win32::UI::Input::KeyboardAndMouse::INPUT_0 {
            ki: KEYBDINPUT {
                wVk: virtual_key,
                wScan: scan_code,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: extra_info,
            },
        },
    }
}

/// Queue one ordered keyboard-input batch through SendInput.
fn send_keyboard_inputs(inputs: &[INPUT]) {
    if inputs.is_empty() {
        return;
    }
    // SAFETY: `inputs` is live for the call and SendInput copies every INPUT.
    unsafe {
        let _ = SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            size_of::<INPUT>() as i32,
        );
    }
}

/// Swallow the real Win key and keep it from reaching Windows.
unsafe extern "system" fn win_key_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && lparam != 0 {
        // SAFETY: for HC_ACTION the OS passes a valid KBDLLHOOKSTRUCT pointer
        // that lives for the duration of this callback; only fields are read.
        let info = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        let injected = info.flags & (LLKHF_INJECTED | LLKHF_LOWER_IL_INJECTED) != 0;
        if !injected {
            let up = matches!(u32::try_from(wparam).unwrap_or(0), WM_KEYUP | WM_SYSKEYUP);
            let extended = info.flags & LLKHF_EXTENDED != 0;
            let suppress = WIN_KEY_RUNTIME.with(|cell| {
                let Ok(mut slot) = cell.try_borrow_mut() else {
                    return false;
                };
                let Some(runtime) = slot.as_mut() else {
                    return false;
                };
                let WinKeyRuntime { machine, actions } = runtime;
                // A pass-through combo needs at most Win-down plus one
                // replayed key-down, queued in one ordered SendInput batch.
                let mut inputs = [injection_input(WinKeyInjection::WinUp); 2];
                let mut count = 0usize;
                let suppress = apply_win_key_event(
                    machine,
                    WinKeyInput {
                        virtual_key: info.vkCode,
                        scan_code: info.scanCode,
                        extended,
                        up,
                        injected: false,
                    },
                    &mut |injection| {
                        if let Some(slot) = inputs.get_mut(count) {
                            *slot = injection_input(injection);
                            count += 1;
                        }
                    },
                    &mut |action| actions(action),
                );
                if count > 0 {
                    send_keyboard_inputs(&inputs[..count]);
                }
                suppress
            });
            if suppress {
                return 1;
            }
        }
    }
    // SAFETY: every argument is supplied by the OS for this hook callback.
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

/// Hook worker: install the low-level hook, pump messages, clean up on stop.
fn run_win_key_hook(
    actions: Box<dyn Fn(WinKeyAction) + Send>,
    installed: Sender<Result<u32, HotkeyError>>,
) {
    let mut message = MSG::default();
    // SAFETY: `message` is writable and PM_NOREMOVE only creates this
    // thread's message queue for the hook and the stop post.
    unsafe {
        let _ = PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
    }
    // SAFETY: no arguments; returns the calling thread's id.
    let thread_id = unsafe { GetCurrentThreadId() };
    WIN_KEY_RUNTIME.with(|cell| {
        *cell.borrow_mut() = Some(WinKeyRuntime {
            machine: WinKeyMachine::new(),
            actions,
        });
    });
    // SAFETY: null requests this process's module handle.
    let module = unsafe { GetModuleHandleW(std::ptr::null()) };
    if module.is_null() {
        WIN_KEY_RUNTIME.with(|cell| {
            let _ = cell.borrow_mut().take();
        });
        let _ = installed.send(Err(HotkeyError::Unavailable(String::from(
            "the keyboard hook module handle is unavailable",
        ))));
        return;
    }
    // SAFETY: the module handle is live, `win_key_proc` is a valid callback
    // and thread id zero installs a global low-level keyboard hook.
    let hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(win_key_proc), module, 0) };
    if hook.is_null() {
        // SAFETY: reads this thread's last error set by the failed call above.
        let code = unsafe { GetLastError() };
        WIN_KEY_RUNTIME.with(|cell| {
            let _ = cell.borrow_mut().take();
        });
        let _ = installed.send(Err(HotkeyError::from_win32_code(code)));
        return;
    }
    let _ = installed.send(Ok(thread_id));
    loop {
        // SAFETY: `message` is writable; a null window requests this thread's
        // queue, where the hook callback and the stop post arrive.
        let result = unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) };
        if result <= 0 || message.message == WM_WIN_KEY_STOP {
            break;
        }
        // SAFETY: GetMessageW filled `message` for this thread.
        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    WIN_KEY_RUNTIME.with(|cell| {
        if let Some(mut runtime) = cell.borrow_mut().take() {
            let effects = runtime.machine.reset();
            if effects.inject_win == Some(false) {
                send_keyboard_inputs(&[injection_input(WinKeyInjection::WinUp)]);
            }
        }
    });
    // SAFETY: `hook` was installed by this thread; best-effort removal as the
    // worker exits, and the OS also drops the hook when the thread ends.
    unsafe {
        let _ = UnhookWindowsHookEx(hook);
    }
}

/// The Win32 registration flags for one chord: modifiers plus `MOD_NOREPEAT`.
#[must_use]
fn register_flags(chord: HotkeyChord) -> u32 {
    chord.modifiers.bits() | MOD_NOREPEAT
}

/// Create the queue, window and relay, then pump messages.
fn run(commands: Receiver<HotkeyCommand>, events: Sender<HotkeyEvent>) {
    let mut message = MSG::default();
    // SAFETY: `message` is writable and `PM_NOREMOVE` only creates this
    // thread's message queue for the relay's thread messages.
    unsafe {
        let _ = PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
    }
    // SAFETY: no arguments; returns the calling thread's id.
    let thread_id = unsafe { GetCurrentThreadId() };
    let queue = Arc::new(Mutex::new(VecDeque::new()));
    let Some(window) = create_message_window() else {
        run_degraded(
            commands,
            events,
            thread_id,
            String::from("the hotkey message window could not be created"),
        );
        return;
    };
    if !spawn_relay(commands, thread_id, Arc::clone(&queue)) {
        // SAFETY: `window` was created by this thread and is not in use.
        unsafe {
            let _ = DestroyWindow(window);
        }
        return;
    }
    let mut registered: Option<HotkeyChord> = None;
    loop {
        // SAFETY: `message` is writable and a null window handle requests this
        // thread's queue, where the relay and `WM_HOTKEY` arrive.
        let result = unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) };
        if result <= 0 {
            break;
        }
        if message.message == WM_HOTKEY_STOP {
            break;
        }
        if message.message == WM_HOTKEY_COMMAND {
            let Some(batch) = drain_queue(&queue) else {
                break;
            };
            for command in batch {
                handle_set(window, &mut registered, command);
            }
            continue;
        }
        if message.message == WM_HOTKEY
            && i32::try_from(message.wParam).ok() == Some(HOTKEY_ID)
            && let Some(chord) = registered
        {
            // Ignored on purpose: a dropped receiver only means the UI closed;
            // the registration stays valid until the worker stops.
            let _ = events.send(HotkeyEvent::Pressed { chord });
        }
        // SAFETY: `GetMessageW` filled `message` for this thread; translation
        // is best-effort and unused.
        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    if registered.is_some() {
        // SAFETY: `window` is live and `HOTKEY_ID` was registered on it.
        // Cleanup is best effort as the worker thread exits.
        let _ = unsafe { UnregisterHotKey(window, HOTKEY_ID) };
    }
    // SAFETY: `window` was created by this thread and is not in use. Cleanup
    // is best effort as the worker thread exits.
    unsafe {
        let _ = DestroyWindow(window);
    }
}

/// Apply one `Set` command on the worker thread and reply exactly once.
fn handle_set(window: HWND, registered: &mut Option<HotkeyChord>, command: HotkeyCommand) {
    let HotkeyCommand::Set {
        chord,
        enabled,
        reply,
    } = command;
    let result = if enabled {
        register_chord(window, registered, chord)
    } else {
        unregister_chord(window, registered)
    };
    // The caller may have dropped its one-shot reply receiver; the worker keeps
    // the registration state it last applied.
    let _ = reply.send(result);
}

/// Register one chord, replacing any previous registration.
fn register_chord(
    window: HWND,
    registered: &mut Option<HotkeyChord>,
    chord: HotkeyChord,
) -> Result<(), HotkeyError> {
    if *registered == Some(chord) {
        return Ok(());
    }
    if registered.take().is_some() {
        // SAFETY: `window` is live and `HOTKEY_ID` was registered on it. A
        // failed unregister is ignored because the replacement registration
        // below overwrites the same id or reports its own error.
        let _ = unsafe { UnregisterHotKey(window, HOTKEY_ID) };
    }
    // SAFETY: `window` is the live message-only window owned by this thread;
    // `register_flags` includes `MOD_NOREPEAT` and the virtual key is valid.
    let ok = unsafe {
        RegisterHotKey(
            window,
            HOTKEY_ID,
            register_flags(chord),
            chord.key.virtual_key(),
        )
    };
    if ok != 0 {
        *registered = Some(chord);
        Ok(())
    } else {
        // SAFETY: `GetLastError` reads this thread's last error set by the
        // failed `RegisterHotKey` call above.
        let code = unsafe { GetLastError() };
        Err(HotkeyError::from_win32_code(code))
    }
}

/// Unregister the active chord, if any.
fn unregister_chord(window: HWND, registered: &mut Option<HotkeyChord>) -> Result<(), HotkeyError> {
    if registered.take().is_none() {
        return Ok(());
    }
    // SAFETY: `window` is live and `HOTKEY_ID` was registered on it.
    if unsafe { UnregisterHotKey(window, HOTKEY_ID) } == 0 {
        // SAFETY: `GetLastError` reads this thread's last error set above.
        let code = unsafe { GetLastError() };
        Err(HotkeyError::from_win32_code(code))
    } else {
        Ok(())
    }
}

/// Keep replying honestly when the message window could not be created.
fn run_degraded(
    commands: Receiver<HotkeyCommand>,
    _events: Sender<HotkeyEvent>,
    thread_id: u32,
    reason: String,
) {
    let queue = Arc::new(Mutex::new(VecDeque::new()));
    if !spawn_relay(commands, thread_id, Arc::clone(&queue)) {
        return;
    }
    let mut message = MSG::default();
    loop {
        // SAFETY: `message` is writable and a null window handle requests this
        // thread's queue, where the relay posts commands.
        let result = unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) };
        if result <= 0 || message.message == WM_HOTKEY_STOP {
            break;
        }
        if message.message != WM_HOTKEY_COMMAND {
            continue;
        }
        let Some(batch) = drain_queue(&queue) else {
            break;
        };
        for command in batch {
            let HotkeyCommand::Set { reply, .. } = command;
            // The caller may have dropped its one-shot reply receiver.
            let _ = reply.send(Err(HotkeyError::Unavailable(reason.clone())));
        }
    }
}

/// Post a thread message whenever the command channel has work.
fn spawn_relay(
    commands: Receiver<HotkeyCommand>,
    thread_id: u32,
    queue: Arc<Mutex<VecDeque<HotkeyCommand>>>,
) -> bool {
    let spawned = thread::Builder::new()
        .name(String::from("openotch-hotkey-relay"))
        .spawn(move || {
            for command in commands {
                match queue.lock() {
                    Ok(mut queue) => queue.push_back(command),
                    Err(_) => return,
                }
                // SAFETY: `thread_id` belongs to the worker thread whose queue
                // was created before the relay started; the payload is unused.
                let posted = unsafe { PostThreadMessageW(thread_id, WM_HOTKEY_COMMAND, 0, 0) };
                if posted == 0 {
                    return;
                }
            }
            // SAFETY: same worker thread queue as above; waking it ends the
            // pump once the command sender is dropped.
            let _ = unsafe { PostThreadMessageW(thread_id, WM_HOTKEY_STOP, 0, 0) };
        });
    spawned.is_ok()
}

/// Drain every queued command; `None` when the shared queue was poisoned.
fn drain_queue(queue: &Arc<Mutex<VecDeque<HotkeyCommand>>>) -> Option<Vec<HotkeyCommand>> {
    let mut queue = queue.lock().ok()?;
    Some(queue.drain(..).collect())
}

/// Create this thread's message-only window.
fn create_message_window() -> Option<HWND> {
    let class_name = wide(CLASS_NAME);
    let window_name = wide("Openotch Hotkey Worker");
    // SAFETY: no parameters; returns this process's module handle.
    let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
    if instance.is_null() {
        return None;
    }
    let class = WNDCLASSW {
        lpfnWndProc: Some(wndproc),
        hInstance: instance,
        lpszClassName: class_name.as_ptr(),
        ..WNDCLASSW::default()
    };
    // SAFETY: `class` is live for the call, its class name lives until the
    // function returns, and `wndproc` is a valid callback.
    let atom = unsafe { RegisterClassW(&class) };
    if atom == 0 {
        // SAFETY: `GetLastError` reads this thread's last error set by the
        // failed `RegisterClassW` call above.
        let code = unsafe { GetLastError() };
        // A previous worker in this process registered the same class with
        // this `wndproc` and left it registered when it exited; reuse it.
        if code != ERROR_CLASS_ALREADY_EXISTS {
            return None;
        }
    }
    // SAFETY: the class is registered, both names are null-terminated and live
    // for the call, and `HWND_MESSAGE` creates a message-only window.
    let window = unsafe {
        CreateWindowExW(
            0,
            class_name.as_ptr(),
            window_name.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        )
    };
    (!window.is_null()).then_some(window)
}

/// Default window procedure: `WM_HOTKEY` is handled in the message loop.
unsafe extern "system" fn wndproc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: every argument is supplied by the OS for this window; default
    // processing owns the message.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

/// Encode a string as a NUL-terminated UTF-16 buffer for Win32 calls.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chords_format_modifiers_in_canonical_order() {
        assert_eq!(HotkeyChord::alt_space().to_string(), "Alt+Space");
        let all = HotkeyChord {
            modifiers: HotkeyModifiers::WIN
                | HotkeyModifiers::SHIFT
                | HotkeyModifiers::ALT
                | HotkeyModifiers::CONTROL,
            key: HotkeyKey::Space,
        };
        assert_eq!(all.to_string(), "Ctrl+Alt+Shift+Win+Space");
        assert!(HotkeyModifiers::ALT.contains(HotkeyModifiers::ALT));
        assert!(!HotkeyModifiers::ALT.contains(HotkeyModifiers::CONTROL));
        assert!(HotkeyModifiers::NONE.is_empty());
    }

    #[test]
    fn registration_flags_always_include_norepeat() {
        let flags = register_flags(HotkeyChord::alt_space());
        assert_eq!(flags, MOD_ALT | MOD_NOREPEAT);
        assert_eq!(flags & MOD_NOREPEAT, MOD_NOREPEAT);
        assert_eq!(flags & MOD_CONTROL, 0);
        assert_eq!(HotkeyKey::Space.virtual_key(), u32::from(VK_SPACE));
    }

    #[test]
    fn win32_codes_map_conflict_and_unavailable() {
        assert_eq!(
            HotkeyError::from_win32_code(ERROR_HOTKEY_ALREADY_REGISTERED),
            HotkeyError::Conflict
        );
        let other = HotkeyError::from_win32_code(5);
        assert_eq!(
            other,
            HotkeyError::Unavailable(String::from("Windows error 5"))
        );
        assert!(other.to_string().contains("hotkey unavailable"));
        assert!(
            HotkeyError::Conflict
                .to_string()
                .contains("already registered")
        );
        assert!(HotkeyError::Spawn.to_string().contains("thread"));
    }

    #[test]
    fn registration_status_maps_every_reply_to_a_honest_label() {
        assert_eq!(
            HotkeyRegistration::from_result(Ok(())),
            HotkeyRegistration::Registered
        );
        assert_eq!(
            HotkeyRegistration::from_result(Err(HotkeyError::Conflict)),
            HotkeyRegistration::Conflict
        );
        assert_eq!(
            HotkeyRegistration::from_result(Err(HotkeyError::Unavailable(String::from(
                "Windows error 5"
            )))),
            HotkeyRegistration::Unavailable(String::from("Windows error 5"))
        );
        assert!(matches!(
            HotkeyRegistration::from_result(Err(HotkeyError::Spawn)),
            HotkeyRegistration::Unavailable(_)
        ));
        assert_eq!(HotkeyRegistration::default(), HotkeyRegistration::Disabled);
        assert_eq!(HotkeyRegistration::Disabled.label(), "Disabled");
        assert_eq!(HotkeyRegistration::Registered.label(), "Registered");
        assert_eq!(HotkeyRegistration::Conflict.label(), "Conflict");
        assert_eq!(
            HotkeyRegistration::Unavailable(String::from("x")).label(),
            "Unavailable"
        );
        assert!(!HotkeyRegistration::Disabled.is_failure());
        assert!(!HotkeyRegistration::Registered.is_failure());
        assert!(HotkeyRegistration::Conflict.is_failure());
        assert!(HotkeyRegistration::Unavailable(String::from("x")).is_failure());
    }

    #[test]
    fn fake_hotkey_records_requests_replies_and_injects_presses() {
        let mut fake = fake::FakeHotkey::new();
        let sender = fake.sender();
        let events = fake.take_events().expect("events receiver");
        let (reply_tx, reply_rx) = mpsc::channel();
        sender
            .send(HotkeyCommand::Set {
                chord: HotkeyChord::alt_space(),
                enabled: true,
                reply: reply_tx,
            })
            .expect("set queued");
        fake.pump();
        assert_eq!(fake.recorded(), &[(HotkeyChord::alt_space(), true)]);
        assert_eq!(reply_rx.try_recv(), Ok(Ok(())));

        fake.set_reply(Err(HotkeyError::Conflict));
        let (reply_tx, reply_rx) = mpsc::channel();
        sender
            .send(HotkeyCommand::Set {
                chord: HotkeyChord::alt_space(),
                enabled: false,
                reply: reply_tx,
            })
            .expect("set queued");
        fake.pump();
        assert_eq!(
            fake.recorded(),
            &[
                (HotkeyChord::alt_space(), true),
                (HotkeyChord::alt_space(), false),
            ]
        );
        assert_eq!(reply_rx.try_recv(), Ok(Err(HotkeyError::Conflict)));

        assert!(fake.inject(HotkeyEvent::Pressed {
            chord: HotkeyChord::alt_space(),
        }));
        assert_eq!(
            events.try_recv(),
            Ok(HotkeyEvent::Pressed {
                chord: HotkeyChord::alt_space(),
            })
        );
        assert!(fake.take_events().is_none(), "the receiver is taken once");
    }

    fn key(vk: u32, up: bool) -> WinKeyInput {
        WinKeyInput {
            virtual_key: vk,
            scan_code: 0x001E,
            extended: false,
            up,
            injected: false,
        }
    }

    fn drive(
        machine: &mut WinKeyMachine,
        vk: u32,
        up: bool,
        injections: &mut Vec<WinKeyInjection>,
        actions: &mut Vec<WinKeyAction>,
    ) -> bool {
        apply_win_key_event(
            machine,
            key(vk, up),
            &mut |injection| injections.push(injection),
            &mut |action| actions.push(action),
        )
    }

    #[test]
    fn winkey_machine_lone_windows_key_opens_start_without_injection() {
        let mut machine = WinKeyMachine::new();
        let mut injections = Vec::new();
        let mut actions = Vec::new();
        assert!(drive(
            &mut machine,
            VK_LWIN_CODE,
            false,
            &mut injections,
            &mut actions
        ));
        assert!(machine.is_holding_win());
        assert!(actions.is_empty());
        assert!(drive(
            &mut machine,
            VK_LWIN_CODE,
            true,
            &mut injections,
            &mut actions
        ));
        assert_eq!(actions, vec![WinKeyAction::WindowsKey]);
        assert!(injections.is_empty(), "lone Win never reaches the OS");
        assert!(!machine.is_holding_win());
    }

    #[test]
    fn winkey_machine_intercepts_win_s_and_win_q_once() {
        for search_key in [VK_S_CODE, VK_Q_CODE] {
            let mut machine = WinKeyMachine::new();
            let mut injections = Vec::new();
            let mut actions = Vec::new();
            drive(
                &mut machine,
                VK_LWIN_CODE,
                false,
                &mut injections,
                &mut actions,
            );
            assert!(drive(
                &mut machine,
                search_key,
                false,
                &mut injections,
                &mut actions,
            ));
            assert_eq!(actions, vec![WinKeyAction::SystemSearch]);
            // Auto-repeat is swallowed without a second action.
            assert!(drive(
                &mut machine,
                search_key,
                false,
                &mut injections,
                &mut actions,
            ));
            assert_eq!(actions, vec![WinKeyAction::SystemSearch]);
            assert!(drive(
                &mut machine,
                search_key,
                true,
                &mut injections,
                &mut actions,
            ));
            assert!(drive(
                &mut machine,
                VK_LWIN_CODE,
                true,
                &mut injections,
                &mut actions,
            ));
            assert_eq!(actions, vec![WinKeyAction::SystemSearch]);
            assert!(injections.is_empty(), "Win+S/Q leaves native search shut");
            assert!(!machine.is_holding_win());
        }
    }

    #[test]
    fn winkey_machine_win_shift_s_orders_win_before_shift_and_stays_snipping() {
        let mut machine = WinKeyMachine::new();
        let mut injections = Vec::new();
        let mut actions = Vec::new();
        assert!(drive(
            &mut machine,
            VK_LWIN_CODE,
            false,
            &mut injections,
            &mut actions,
        ));
        assert!(
            drive(
                &mut machine,
                VK_LSHIFT_CODE,
                false,
                &mut injections,
                &mut actions,
            ),
            "the first combo key-down is suppressed and replayed"
        );
        assert_eq!(
            injections,
            vec![
                WinKeyInjection::WinDown,
                WinKeyInjection::KeyDown(key(VK_LSHIFT_CODE, false)),
            ],
            "Win-down is queued before the replayed Shift-down"
        );
        assert!(!drive(
            &mut machine,
            VK_S_CODE,
            false,
            &mut injections,
            &mut actions,
        ));
        assert!(!drive(
            &mut machine,
            VK_S_CODE,
            true,
            &mut injections,
            &mut actions,
        ));
        assert!(!drive(
            &mut machine,
            VK_LSHIFT_CODE,
            true,
            &mut injections,
            &mut actions,
        ));
        assert!(drive(
            &mut machine,
            VK_LWIN_CODE,
            true,
            &mut injections,
            &mut actions,
        ));
        assert!(
            actions.is_empty(),
            "Win+Shift+S never opens Openotch search"
        );
        assert_eq!(
            injections,
            vec![
                WinKeyInjection::WinDown,
                WinKeyInjection::KeyDown(key(VK_LSHIFT_CODE, false)),
                WinKeyInjection::WinUp,
            ],
            "the synthesized Win is released on Win-up"
        );
    }

    #[test]
    fn winkey_machine_shift_before_win_shift_s_still_passes_through() {
        let mut machine = WinKeyMachine::new();
        let mut injections = Vec::new();
        let mut actions = Vec::new();
        assert!(!drive(
            &mut machine,
            VK_LSHIFT_CODE,
            false,
            &mut injections,
            &mut actions,
        ));
        assert!(drive(
            &mut machine,
            VK_LWIN_CODE,
            false,
            &mut injections,
            &mut actions,
        ));
        assert!(
            drive(
                &mut machine,
                VK_S_CODE,
                false,
                &mut injections,
                &mut actions,
            ),
            "the first combo key after Win is replayed"
        );
        assert_eq!(
            injections,
            vec![
                WinKeyInjection::WinDown,
                WinKeyInjection::KeyDown(key(VK_S_CODE, false)),
            ]
        );
        assert!(!drive(
            &mut machine,
            VK_S_CODE,
            true,
            &mut injections,
            &mut actions,
        ));
        assert!(!drive(
            &mut machine,
            VK_LSHIFT_CODE,
            true,
            &mut injections,
            &mut actions,
        ));
        assert!(drive(
            &mut machine,
            VK_LWIN_CODE,
            true,
            &mut injections,
            &mut actions,
        ));
        assert!(actions.is_empty());
        assert_eq!(
            injections.last(),
            Some(&WinKeyInjection::WinUp),
            "the synthetic Win is released cleanly"
        );
    }

    #[test]
    fn winkey_machine_win_e_queues_win_down_before_replayed_e() {
        const VK_E: u32 = 0x45;
        let mut machine = WinKeyMachine::new();
        let mut injections = Vec::new();
        let mut actions = Vec::new();
        drive(
            &mut machine,
            VK_LWIN_CODE,
            false,
            &mut injections,
            &mut actions,
        );
        assert!(drive(
            &mut machine,
            VK_E,
            false,
            &mut injections,
            &mut actions,
        ));
        assert_eq!(
            injections,
            vec![
                WinKeyInjection::WinDown,
                WinKeyInjection::KeyDown(key(VK_E, false)),
            ],
            "the original E is suppressed until Win-down and the replay are queued"
        );
        assert!(!drive(
            &mut machine,
            VK_E,
            true,
            &mut injections,
            &mut actions,
        ));
        assert!(drive(
            &mut machine,
            VK_LWIN_CODE,
            true,
            &mut injections,
            &mut actions,
        ));
        assert!(actions.is_empty());
        assert_eq!(
            injections,
            vec![
                WinKeyInjection::WinDown,
                WinKeyInjection::KeyDown(key(VK_E, false)),
                WinKeyInjection::WinUp,
            ]
        );
    }

    #[test]
    fn winkey_machine_replays_scan_code_and_extended_flag() {
        let mut machine = WinKeyMachine::new();
        let mut injections = Vec::new();
        let mut actions = Vec::new();
        drive(
            &mut machine,
            VK_LWIN_CODE,
            false,
            &mut injections,
            &mut actions,
        );
        let right = WinKeyInput {
            virtual_key: 0x27,
            scan_code: 0x004D,
            extended: true,
            up: false,
            injected: false,
        };
        assert!(apply_win_key_event(
            &mut machine,
            right,
            &mut |injection| injections.push(injection),
            &mut |action| actions.push(action),
        ));
        assert_eq!(
            injections,
            vec![
                WinKeyInjection::WinDown,
                WinKeyInjection::KeyDown(WinKeyInput {
                    virtual_key: 0x27,
                    scan_code: 0x004D,
                    extended: true,
                    up: false,
                    injected: false,
                }),
            ]
        );
    }

    #[test]
    fn winkey_machine_ignores_injected_events() {
        let mut machine = WinKeyMachine::new();
        let mut injections = Vec::new();
        let mut actions = Vec::new();
        for up in [false, true] {
            let injected = WinKeyInput {
                injected: true,
                ..key(VK_LWIN_CODE, up)
            };
            assert!(!apply_win_key_event(
                &mut machine,
                injected,
                &mut |injection| injections.push(injection),
                &mut |action| actions.push(action),
            ));
            assert_eq!(machine.handle(injected), WinKeyEffects::default());
        }
        for vk in [VK_LWIN_CODE, VK_LSHIFT_CODE, VK_S_CODE] {
            for up in [false, true] {
                assert!(!apply_win_key_event(
                    &mut machine,
                    WinKeyInput {
                        injected: true,
                        ..key(vk, up)
                    },
                    &mut |injection| injections.push(injection),
                    &mut |action| actions.push(action),
                ));
            }
        }
        assert!(!machine.is_holding_win());
        assert!(injections.is_empty() && actions.is_empty());
    }

    #[test]
    fn winkey_machine_unrelated_keys_pass_straight_through() {
        const VK_SNAPSHOT: u32 = 0x2C;
        const VK_F10: u32 = 0x79;
        let mut machine = WinKeyMachine::new();
        let mut injections = Vec::new();
        let mut actions = Vec::new();
        for vk in [VK_LSHIFT_CODE, VK_SNAPSHOT, VK_F10] {
            for up in [false, true] {
                assert!(!drive(&mut machine, vk, up, &mut injections, &mut actions,));
            }
        }
        assert!(!machine.is_holding_win());
        assert!(injections.is_empty() && actions.is_empty());
    }

    #[test]
    fn winkey_machine_stuck_win_recovers_only_on_reset_or_new_win() {
        const VK_E: u32 = 0x45;
        const VK_A: u32 = 0x41;
        let mut machine = WinKeyMachine::new();
        let mut injections = Vec::new();
        let mut actions = Vec::new();
        drive(
            &mut machine,
            VK_LWIN_CODE,
            false,
            &mut injections,
            &mut actions,
        );
        drive(&mut machine, VK_E, false, &mut injections, &mut actions);
        assert!(machine.is_holding_win());
        let before = injections.len();

        // Later key events do not consult async key state or reset the Win.
        assert!(!drive(
            &mut machine,
            VK_A,
            false,
            &mut injections,
            &mut actions,
        ));
        assert!(!drive(
            &mut machine,
            VK_A,
            true,
            &mut injections,
            &mut actions,
        ));
        assert!(machine.is_holding_win());
        assert_eq!(injections.len(), before);

        let effects = machine.reset();
        assert_eq!(effects.inject_win, Some(false));
        assert_eq!(effects.replay_key, None);
        assert_eq!(effects.action, None);
        assert!(!effects.suppress);
        assert!(!machine.is_holding_win());
        assert_eq!(machine.reset().inject_win, None, "reset is idempotent");

        // A new Win-down after a lost release clears the stale synthetic Win
        // and starts a fresh press; its release opens Openotch Start again.
        let mut fresh_injections = Vec::new();
        let mut fresh_actions = Vec::new();
        drive(
            &mut machine,
            VK_LWIN_CODE,
            false,
            &mut fresh_injections,
            &mut fresh_actions,
        );
        drive(
            &mut machine,
            VK_E,
            false,
            &mut fresh_injections,
            &mut fresh_actions,
        );
        assert!(drive(
            &mut machine,
            VK_LWIN_CODE,
            false,
            &mut fresh_injections,
            &mut fresh_actions,
        ));
        assert_eq!(
            fresh_injections,
            vec![
                WinKeyInjection::WinDown,
                WinKeyInjection::KeyDown(key(VK_E, false)),
                WinKeyInjection::WinUp,
            ],
            "a new Win press releases the stale synthetic Win-down"
        );
        assert!(drive(
            &mut machine,
            VK_LWIN_CODE,
            true,
            &mut fresh_injections,
            &mut fresh_actions,
        ));
        assert_eq!(fresh_actions, vec![WinKeyAction::WindowsKey]);
        assert!(!machine.is_holding_win());
    }

    #[test]
    fn winkey_machine_reset_releases_synthetic_win_on_stop() {
        let mut machine = WinKeyMachine::new();
        let mut injections = Vec::new();
        let mut actions = Vec::new();
        drive(
            &mut machine,
            VK_LWIN_CODE,
            false,
            &mut injections,
            &mut actions,
        );
        drive(
            &mut machine,
            VK_LSHIFT_CODE,
            false,
            &mut injections,
            &mut actions,
        );
        assert_eq!(
            injections,
            vec![
                WinKeyInjection::WinDown,
                WinKeyInjection::KeyDown(key(VK_LSHIFT_CODE, false)),
            ]
        );
        let effects = machine.reset();
        assert_eq!(effects.inject_win, Some(false));
        assert!(!effects.suppress);
        assert_eq!(effects.action, None);
        assert_eq!(effects.replay_key, None);
        assert!(!machine.is_holding_win());
        assert_eq!(machine.reset().inject_win, None, "reset is idempotent");
    }
}
