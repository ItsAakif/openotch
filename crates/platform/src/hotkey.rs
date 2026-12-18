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

use std::collections::VecDeque;
use std::fmt;
use std::ops::BitOr;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

use windows_sys::Win32::Foundation::{
    ERROR_CLASS_ALREADY_EXISTS, ERROR_HOTKEY_ALREADY_REGISTERED, GetLastError, HWND, LPARAM,
    LRESULT, WPARAM,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey, UnregisterHotKey,
    VK_SPACE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, HWND_MESSAGE,
    MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, RegisterClassW, TranslateMessage, WM_APP,
    WM_HOTKEY, WNDCLASSW,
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
}
