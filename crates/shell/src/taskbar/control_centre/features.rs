//! Quick Settings feature tiles, feature commands and optimistic radio state.
//!
//! Every theme shares one feature table: Wi-Fi and Bluetooth are detail tiles
//! whose round icon toggles the radio and whose body expands an inline detail
//! card; Airplane sets the known Wi-Fi and Bluetooth radios (Windows has no
//! public airplane switch, so a machine with one known radio toggles only that
//! one and a machine with none shows the tile disabled); Night light, Cast and
//! Accessibility open a typed shell redirect. The optimistic radio toggle is a
//! pure one-shot state machine: the optimistic target is held for four seconds,
//! confirmed by the next matching radio snapshot, and rolled back with an
//! honest notice when the snapshot disagrees or the deadline passes.

use openotch_platform::radios::{RadioCommand, RadioSnapshot};
use openotch_ui::icons;
use openotch_ui::rune::{Icon, Tx};

use super::super::islands::request_radio;
use super::super::model::{BLUETOOTH_TILE_MAX_CHARS, WIFI_TILE_MAX_CHARS, truncate_wifi_label};
use super::super::view::request_shell;
use super::super::{BarState, QuickPage, ShellAction};

/// Seconds the optimistic radio target is held before rolling back.
pub const RADIO_PENDING_SECS: f64 = 4.0;

/// Which radio an optimistic toggle or tile targets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RadioKind {
    /// The Wi-Fi radio.
    Wifi,
    /// The Bluetooth radio.
    Bluetooth,
}

impl RadioKind {
    /// The human-readable radio name used in labels and notices.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Wifi => "Wi-Fi",
            Self::Bluetooth => "Bluetooth",
        }
    }

    /// The radio snapshot value for this kind.
    fn snapshot_value(self, snapshot: &RadioSnapshot) -> Option<bool> {
        match self {
            Self::Wifi => snapshot.wifi,
            Self::Bluetooth => snapshot.bluetooth,
        }
    }

    /// The platform radio command target flag (true for Wi-Fi, false for Bluetooth).
    const fn wifi_flag(self) -> bool {
        matches!(self, Self::Wifi)
    }
}

/// The optimistic target of one radio toggle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RadioTarget {
    /// Which radio changes.
    pub kind: RadioKind,
    /// The optimistic state held until the snapshot confirms or rolls back.
    pub on: bool,
}

/// An optimistic radio toggle waiting for its confirming snapshot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RadioPending {
    /// The radio and state the user asked for.
    pub target: RadioTarget,
    /// The logical clock deadline when the optimistic state rolls back.
    pub deadline: f64,
}

/// One input to the optimistic radio state machine.
#[derive(Clone, Debug, PartialEq)]
pub enum RadioPendingEvent {
    /// Begin holding an optimistic target at the given logical clock.
    Begin {
        /// The target radio and state.
        target: RadioTarget,
        /// The logical clock in seconds.
        now: f64,
    },
    /// Apply a radio snapshot; a matching state confirms, anything else rolls back.
    Snapshot {
        /// Wi-Fi radio state.
        wifi: Option<bool>,
        /// Bluetooth radio state.
        bluetooth: Option<bool>,
        /// The worker reason, when a change was refused.
        reason: Option<String>,
    },
    /// The four-second deadline elapsed without a confirming snapshot.
    Timeout,
}

/// The effects one optimistic radio step asks the caller to perform.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RadioEffects {
    /// The one-shot deadline the caller arms with Tx::wake_at.
    pub wake_at: Option<f64>,
    /// An honest notice shown when the optimistic state rolls back.
    pub notice: Option<String>,
}

/// Step the optimistic radio state machine.
///
/// Begin stores the target with a four-second deadline and asks for one
/// wake_at. A matching snapshot confirms and clears the pending target with
/// no notice; a disagreeing or unavailable snapshot rolls back immediately
/// with the worker reason or an honest fallback. Timeout rolls back with a
/// notice only when a pending target is still held. With no pending target
/// every event is inert and asks for no wake.
#[must_use]
pub fn step_radio_pending(
    pending: Option<RadioPending>,
    event: RadioPendingEvent,
) -> (Option<RadioPending>, RadioEffects) {
    match event {
        RadioPendingEvent::Begin { target, now } => {
            let deadline = if now.is_finite() {
                now + RADIO_PENDING_SECS
            } else {
                RADIO_PENDING_SECS
            };
            (
                Some(RadioPending { target, deadline }),
                RadioEffects {
                    wake_at: Some(deadline),
                    notice: None,
                },
            )
        }
        RadioPendingEvent::Snapshot {
            wifi,
            bluetooth,
            reason,
        } => {
            let Some(current) = pending else {
                return (None, RadioEffects::default());
            };
            let observed = match current.target.kind {
                RadioKind::Wifi => wifi,
                RadioKind::Bluetooth => bluetooth,
            };
            if observed == Some(current.target.on) {
                return (None, RadioEffects::default());
            }
            let label = current.target.kind.label();
            let notice = reason
                .map(|reason| reason.trim().to_owned())
                .filter(|reason| !reason.is_empty())
                .unwrap_or_else(|| match observed {
                    Some(_) => format!(
                        "{label} stayed {}",
                        if current.target.on { "off" } else { "on" }
                    ),
                    None => format!("{label} radio is unavailable"),
                });
            (
                None,
                RadioEffects {
                    wake_at: None,
                    notice: Some(notice),
                },
            )
        }
        RadioPendingEvent::Timeout => {
            let Some(current) = pending else {
                return (None, RadioEffects::default());
            };
            let label = current.target.kind.label();
            (
                None,
                RadioEffects {
                    wake_at: None,
                    notice: Some(format!(
                        "{label} did not respond. Check Windows radio access."
                    )),
                },
            )
        }
    }
}

/// The six-tile Quick Settings parity feature table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickFeature {
    /// Wi-Fi detail tile.
    Wifi,
    /// Bluetooth detail tile.
    Bluetooth,
    /// Airplane mode: sets the known Wi-Fi and Bluetooth radios.
    Airplane,
    /// Night light settings redirect.
    NightLight,
    /// Windows Cast (Win+K).
    Cast,
    /// Accessibility settings redirect.
    Accessibility,
}

impl QuickFeature {
    /// The six feature tiles in grid order: two columns across three rows.
    pub const ALL: [Self; 6] = [
        Self::Wifi,
        Self::Bluetooth,
        Self::Airplane,
        Self::NightLight,
        Self::Cast,
        Self::Accessibility,
    ];

    /// Stable Rune key of the tile body and chevron target.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Wifi => "control-wifi",
            Self::Bluetooth => "control-bluetooth",
            Self::Airplane => "control-airplane",
            Self::NightLight => "control-night-light",
            Self::Cast => "control-cast",
            Self::Accessibility => "control-accessibility",
        }
    }

    /// Stable Rune key of the 40 DIP round icon action target.
    #[must_use]
    pub const fn icon_key(self) -> &'static str {
        match self {
            Self::Wifi => "control-wifi-icon",
            Self::Bluetooth => "control-bluetooth-icon",
            Self::Airplane => "control-airplane-icon",
            Self::NightLight => "control-night-light-icon",
            Self::Cast => "control-cast-icon",
            Self::Accessibility => "control-accessibility-icon",
        }
    }

    /// Stable Rune key of the 14 DIP chevron; detail tiles only.
    #[must_use]
    pub const fn chevron_key(self) -> Option<&'static str> {
        match self {
            Self::Wifi => Some("control-wifi-chevron"),
            Self::Bluetooth => Some("control-bluetooth-chevron"),
            _ => None,
        }
    }

    /// The visible tile title.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Wifi => "Wi-Fi",
            Self::Bluetooth => "Bluetooth",
            Self::Airplane => "Airplane",
            Self::NightLight => "Night light",
            Self::Cast => "Cast",
            Self::Accessibility => "Accessibility",
        }
    }

    /// Whether this tile is one of the two inline-detail tiles.
    #[must_use]
    pub const fn is_detail(self) -> bool {
        matches!(self, Self::Wifi | Self::Bluetooth)
    }

    /// The radio kind for a radio-backed tile, when it has one.
    #[must_use]
    pub const fn radio_kind(self) -> Option<RadioKind> {
        match self {
            Self::Wifi => Some(RadioKind::Wifi),
            Self::Bluetooth => Some(RadioKind::Bluetooth),
            _ => None,
        }
    }

    /// The detail page this tile expands, when it is a detail tile.
    #[must_use]
    pub const fn detail_page(self) -> Option<QuickPage> {
        match self {
            Self::Wifi => Some(QuickPage::Wifi),
            Self::Bluetooth => Some(QuickPage::Bluetooth),
            _ => None,
        }
    }

    /// The off/on glyph pair for the round icon action.
    #[must_use]
    pub fn glyphs(self) -> (&'static Icon, &'static Icon) {
        match self {
            Self::Wifi => (&icons::WIFI, &icons::WIFI_FILLED),
            Self::Bluetooth => (&icons::BLUETOOTH, &icons::BLUETOOTH_FILLED),
            Self::Airplane => (&icons::AIRPLANE, &icons::AIRPLANE),
            Self::NightLight => (&icons::MOON, &icons::MOON),
            Self::Cast => (&icons::CAST, &icons::CAST),
            Self::Accessibility => (&icons::ACCESSIBILITY, &icons::ACCESSIBILITY),
        }
    }

    /// The typed shell redirect for a non-detail feature tile.
    #[must_use]
    pub const fn shell_action(self) -> Option<ShellAction> {
        match self {
            Self::NightLight => Some(ShellAction::NightLightSettings),
            Self::Cast => Some(ShellAction::Cast),
            Self::Accessibility => Some(ShellAction::AccessibilitySettings),
            _ => None,
        }
    }
}

/// The visible copy and state of one feature tile.
#[derive(Clone, Debug, PartialEq)]
pub struct FeatureTileState {
    /// Tile heading.
    pub title: String,
    /// Tile secondary state line.
    pub detail: String,
    /// Accessible label of the tile body.
    pub accessible: String,
    /// Accessible label of the round icon action.
    pub icon_label: String,
    /// Whether the tile paints its on state.
    pub on: bool,
    /// Whether the tile body accepts hit and focus.
    pub available: bool,
    /// Whether the round icon action accepts hit and focus.
    pub icon_available: bool,
    /// Whether this detail tile's inline card is expanded.
    pub expanded: bool,
}

/// The optimistic radio value for one kind, falling back to the snapshot.
#[must_use]
pub(super) fn optimistic_radio(
    state: &BarState,
    kind: RadioKind,
    snapshot: Option<bool>,
) -> Option<bool> {
    match state.radio_pending {
        Some(pending) if pending.target.kind == kind => Some(pending.target.on),
        _ => snapshot,
    }
}

/// The copy and state for one feature tile, including the optimistic radio view.
#[must_use]
pub(super) fn feature_state(state: &BarState, feature: QuickFeature) -> FeatureTileState {
    match feature {
        QuickFeature::Wifi => {
            let pending = state
                .radio_pending
                .filter(|pending| pending.target.kind == RadioKind::Wifi);
            let available = state.tray.wifi_available();
            let (title, detail) = match pending {
                Some(pending) => {
                    let detail = if pending.target.on {
                        state
                            .tray
                            .wifi
                            .connected
                            .as_ref()
                            .map(|connection| connection.ssid.trim())
                            .filter(|ssid| !ssid.is_empty())
                            .map_or_else(
                                || String::from("On"),
                                |ssid| truncate_wifi_label(ssid, WIFI_TILE_MAX_CHARS),
                            )
                    } else {
                        String::from("Off")
                    };
                    (String::from("Wi-Fi"), detail)
                }
                None => (state.tray.wifi_tile_label(), state.tray.wifi_tile_detail()),
            };
            let detail_lower = detail.to_ascii_lowercase();
            let state_word = matches!(detail.as_str(), "On" | "Off" | "Unavailable");
            let accessible = if state_word {
                format!("Wi-Fi: {detail_lower}")
            } else {
                format!("Wi-Fi: {detail}, connected")
            };
            let snapshot = state.tray.radios.wifi;
            let radio_on = optimistic_radio(state, RadioKind::Wifi, snapshot);
            let on = radio_on == Some(true)
                || (radio_on != Some(false) && state.tray.wifi.connected.is_some());
            let icon_available = snapshot.is_some();
            let icon_label = radio_label(RadioKind::Wifi, radio_on, icon_available);
            FeatureTileState {
                title,
                detail,
                accessible,
                icon_label,
                on,
                available,
                icon_available,
                expanded: state.quick_page == QuickPage::Wifi,
            }
        }
        QuickFeature::Bluetooth => {
            let pending = state
                .radio_pending
                .filter(|pending| pending.target.kind == RadioKind::Bluetooth);
            let available = state.tray.bluetooth_available();
            let (title, detail) = match pending {
                Some(pending) => {
                    let detail = if pending.target.on { "On" } else { "Off" };
                    let title = if pending.target.on {
                        match state
                            .tray
                            .bluetooth
                            .devices
                            .iter()
                            .find(|device| device.connected)
                        {
                            Some(device) if !device.name.trim().is_empty() => {
                                truncate_wifi_label(device.name.trim(), BLUETOOTH_TILE_MAX_CHARS)
                            }
                            _ => String::from("Bluetooth"),
                        }
                    } else {
                        String::from("Bluetooth")
                    };
                    (title, String::from(detail))
                }
                None => (
                    state.tray.bluetooth_tile_label(),
                    state.tray.bluetooth_tile_detail(),
                ),
            };
            let detail_lower = detail.to_ascii_lowercase();
            let accessible = if title == "Bluetooth" {
                format!("Bluetooth: {detail_lower}")
            } else {
                format!("Bluetooth: {title}, {detail_lower}")
            };
            let snapshot = state.tray.radios.bluetooth;
            let radio_on = optimistic_radio(state, RadioKind::Bluetooth, snapshot);
            let on = radio_on == Some(true)
                || (radio_on != Some(false) && state.tray.bluetooth_connected_device().is_some());
            let icon_available = snapshot.is_some();
            let icon_label = radio_label(RadioKind::Bluetooth, radio_on, icon_available);
            FeatureTileState {
                title,
                detail,
                accessible,
                icon_label,
                on,
                available,
                icon_available,
                expanded: state.quick_page == QuickPage::Bluetooth,
            }
        }
        QuickFeature::Airplane => {
            let wifi_known = state.tray.radios.wifi.is_some();
            let bluetooth_known = state.tray.radios.bluetooth.is_some();
            let available = wifi_known || bluetooth_known;
            let wifi_on = optimistic_radio(state, RadioKind::Wifi, state.tray.radios.wifi);
            let bluetooth_on =
                optimistic_radio(state, RadioKind::Bluetooth, state.tray.radios.bluetooth);
            let all_off = wifi_on != Some(true) && bluetooth_on != Some(true);
            let on = available && all_off;
            let (detail, accessible, icon_label) = if !available {
                (
                    String::from("Unavailable"),
                    String::from("Airplane: unavailable"),
                    String::from("Airplane: unavailable"),
                )
            } else if on {
                (
                    String::from("Wi-Fi + BT off"),
                    String::from("Airplane: turns Wi-Fi and Bluetooth off"),
                    String::from("Airplane: turn Wi-Fi and Bluetooth on"),
                )
            } else {
                (
                    String::from("Wi-Fi + BT on"),
                    String::from("Airplane: turns Wi-Fi and Bluetooth on"),
                    String::from("Airplane: turn Wi-Fi and Bluetooth off"),
                )
            };
            FeatureTileState {
                title: String::from("Airplane"),
                detail,
                accessible,
                icon_label,
                on,
                available,
                icon_available: available,
                expanded: false,
            }
        }
        QuickFeature::NightLight => {
            redirect_state("Night light", "Settings", "Night light: open Settings")
        }
        QuickFeature::Cast => redirect_state("Cast", "Win+K", "Cast: open Windows Cast (Win+K)"),
        QuickFeature::Accessibility => {
            redirect_state("Accessibility", "Settings", "Accessibility: open Settings")
        }
    }
}

/// One non-detail feature tile state: always available, never an on state.
fn redirect_state(title: &str, detail: &str, accessible: &str) -> FeatureTileState {
    FeatureTileState {
        title: title.to_owned(),
        detail: detail.to_owned(),
        accessible: accessible.to_owned(),
        icon_label: accessible.to_owned(),
        on: false,
        available: true,
        icon_available: true,
        expanded: false,
    }
}

/// The round icon action label for a radio tile.
fn radio_label(kind: RadioKind, on: Option<bool>, available: bool) -> String {
    let name = kind.label();
    if !available {
        return format!("{name} radio: unavailable");
    }
    match on {
        Some(true) => format!("{name} radio: turn off"),
        Some(false) => format!("{name} radio: turn on"),
        None => format!("{name} radio: unavailable"),
    }
}

/// Toggle one radio optimistically: send Set, hold the target for four seconds
/// and arm the one-shot wake. A stopped or missing worker sends nothing and
/// leaves no pending state.
pub(super) fn toggle_radio(state: &mut BarState, kind: RadioKind, tx: &mut Tx) {
    let snapshot = kind.snapshot_value(&state.tray.radios);
    let Some(current) = optimistic_radio(state, kind, snapshot) else {
        state.notice = Some(format!(
            "The {} radio is unavailable in this run",
            kind.label()
        ));
        return;
    };
    let target = RadioTarget { kind, on: !current };
    let (pending, effects) = step_radio_pending(
        state.radio_pending,
        RadioPendingEvent::Begin {
            target,
            now: tx.clock(),
        },
    );
    let Some(radio_tx) = &state.tray.radios_tx else {
        state.notice = Some(String::from("Radio control is unavailable in this run"));
        return;
    };
    if radio_tx
        .send(RadioCommand::Set {
            wifi: kind.wifi_flag(),
            on: target.on,
        })
        .is_err()
    {
        state.notice = Some(String::from("The radio worker has stopped"));
        return;
    }
    state.radio_pending = pending;
    if let Some(deadline) = effects.wake_at {
        tx.wake_at(deadline);
    }
}

/// Run the airplane feature: send one Set per known radio, or nothing when
/// neither radio is known. Returns whether at least one command was requested.
pub(super) fn press_airplane(state: &mut BarState) -> bool {
    let wifi_known = state.tray.radios.wifi.is_some();
    let bluetooth_known = state.tray.radios.bluetooth.is_some();
    if !wifi_known && !bluetooth_known {
        return false;
    }
    let wifi_on = optimistic_radio(state, RadioKind::Wifi, state.tray.radios.wifi);
    let bluetooth_on = optimistic_radio(state, RadioKind::Bluetooth, state.tray.radios.bluetooth);
    let on =
        (wifi_known && wifi_on == Some(true)) || (bluetooth_known && bluetooth_on == Some(true));
    let target = !on;
    if wifi_known {
        request_radio(
            state,
            RadioCommand::Set {
                wifi: true,
                on: target,
            },
        );
    }
    if bluetooth_known {
        request_radio(
            state,
            RadioCommand::Set {
                wifi: false,
                on: target,
            },
        );
    }
    true
}

/// Execute one non-detail feature tile's command.
pub(super) fn press_feature(state: &mut BarState, feature: QuickFeature) {
    match feature {
        QuickFeature::Airplane => {
            let _ = press_airplane(state);
        }
        QuickFeature::NightLight | QuickFeature::Cast | QuickFeature::Accessibility => {
            if let Some(action) = feature.shell_action() {
                request_shell(state, action);
            }
        }
        QuickFeature::Wifi | QuickFeature::Bluetooth => {}
    }
}

/// Roll back a pending optimistic radio when the logical clock reaches its
/// one-shot deadline. Returns whether visible state changed; no new wake is
/// armed, so an idle panel schedules nothing.
pub(super) fn poll_radio_pending(state: &mut BarState, now: f64) -> bool {
    let Some(pending) = state.radio_pending else {
        return false;
    };
    if !now.is_finite() || now < pending.deadline {
        return false;
    }
    let (next, effects) = step_radio_pending(Some(pending), RadioPendingEvent::Timeout);
    state.radio_pending = next;
    if let Some(notice) = effects.notice {
        state.notice = Some(notice);
    }
    true
}

/// Apply one radio snapshot: update the tray, confirm or roll back a pending
/// optimistic target, and return whether visible state changed.
pub(super) fn apply_radio_snapshot(state: &mut BarState, snapshot: RadioSnapshot) -> bool {
    let mut changed = state.tray.radios != snapshot;
    let (pending, effects) = step_radio_pending(
        state.radio_pending,
        RadioPendingEvent::Snapshot {
            wifi: snapshot.wifi,
            bluetooth: snapshot.bluetooth,
            reason: snapshot.reason.clone(),
        },
    );
    if pending != state.radio_pending {
        state.radio_pending = pending;
        changed = true;
    }
    if let Some(notice) = effects.notice {
        state.notice = Some(notice);
        changed = true;
    }
    state.tray.radios = snapshot;
    changed
}
