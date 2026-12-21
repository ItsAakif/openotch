//! Wi-Fi tile and row view helpers for the bar tray model.
//!
//! Pure helpers only: no OS call, no clock and no view. They are re-exported
//! from `model` so the Wi-Fi tile, the inline detail rows and the tests share
//! one source for labels, notes, signal bars, lock visibility, join
//! eligibility and the parity sort order.

use openotch_platform::wifi::{WifiCommand, WifiNetwork, WifiSecurity, WifiSnapshot};

use super::BarTray;

/// Longest SSID heading the Wi-Fi tile shows before truncation.
pub const WIFI_TILE_MAX_CHARS: usize = 16;
/// Longest SSID a Wi-Fi network row shows before truncation.
pub const WIFI_NETWORK_MAX_CHARS: usize = 28;

/// Truncate a display label to `max_chars` characters including `...`.
#[must_use]
pub fn truncate_wifi_label(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_owned();
    }
    let keep = max_chars.saturating_sub(3);
    let mut shortened: String = text.chars().take(keep).collect();
    let trimmed = shortened.trim_end().len();
    shortened.truncate(trimmed);
    shortened.push_str("...");
    shortened
}

/// What pressing one Wi-Fi network row does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WifiRowAction {
    /// Disconnect the active connection.
    Disconnect,
    /// Connect this saved profile.
    ConnectSaved {
        /// Saved profile name from the freshly validated snapshot.
        profile: String,
    },
    /// Connect this unsaved open network.
    ConnectOpen {
        /// Open network SSID.
        ssid: String,
    },
    /// Open the inline masked password editor for this unsaved network.
    JoinPassword {
        /// Network SSID the editor joins.
        ssid: String,
    },
    /// Join this network in Windows Settings (WPA/WEP/Enterprise or a malformed saved row).
    OpenSettings,
}

/// The visible title of one Wi-Fi network row (bounded SSID).
#[must_use]
pub fn wifi_network_label(network: &WifiNetwork) -> String {
    truncate_wifi_label(network.ssid.trim(), WIFI_NETWORK_MAX_CHARS)
}

/// The legacy detail line of one Wi-Fi network row.
#[must_use]
pub fn wifi_network_detail(network: &WifiNetwork) -> String {
    let secured = network.security.is_secured();
    match (network.connected, network.saved, secured) {
        (true, _, true) => String::from("Connected - Secured"),
        (true, _, false) => String::from("Connected - Open"),
        (false, true, true) => String::from("Saved - Secured"),
        (false, true, false) => String::from("Saved - Open"),
        (false, false, true) if network.security.supports_password_join() => {
            String::from("Password join")
        }
        (false, false, true) => String::from("Join in Windows Settings"),
        (false, false, false) => String::from("Open - not saved"),
    }
}

/// The short row note: `Connected`, `Connecting...`, `Saved` or empty.
#[must_use]
pub fn wifi_network_note(network: &WifiNetwork, connecting: bool) -> &'static str {
    if network.connected {
        "Connected"
    } else if connecting {
        "Connecting..."
    } else if network.saved {
        "Saved"
    } else {
        ""
    }
}

/// Whether one network row offers the saved-profile Connect action.
#[must_use]
pub fn wifi_network_connectable(network: &WifiNetwork) -> bool {
    !network.connected
        && network.saved
        && network
            .profile
            .as_deref()
            .is_some_and(|profile| !profile.trim().is_empty())
}

/// Whether one network is an unsaved WPA2-PSK/WPA3-SAE row that joins inline.
#[must_use]
pub fn wifi_network_password_join(network: &WifiNetwork) -> bool {
    !network.connected && !network.saved && network.security.supports_password_join()
}

/// Whether one unsaved secured row uses another auth and redirects to Settings.
#[must_use]
pub fn wifi_network_other_auth(network: &WifiNetwork) -> bool {
    !network.connected
        && !network.saved
        && network.security.is_secured()
        && !network.security.supports_password_join()
}

/// Whether one unsaved open row connects without a password.
#[must_use]
pub fn wifi_network_open_join(network: &WifiNetwork) -> bool {
    !network.connected && !network.saved && network.security == WifiSecurity::Open
}

/// Whether a row shows the lock glyph: only unsaved secured networks.
#[must_use]
pub fn wifi_network_show_lock(network: &WifiNetwork) -> bool {
    !network.saved && network.security.is_secured()
}

/// The saved profile name a row can forget, when it is saved and named.
#[must_use]
pub fn wifi_network_forgettable(network: &WifiNetwork) -> Option<&str> {
    if !network.saved {
        return None;
    }
    network
        .profile
        .as_deref()
        .map(str::trim)
        .filter(|profile| !profile.is_empty())
}

/// The action pressing one row runs; never inert.
#[must_use]
pub fn wifi_network_action(network: &WifiNetwork) -> WifiRowAction {
    if network.connected {
        return WifiRowAction::Disconnect;
    }
    if network.saved {
        return match wifi_network_forgettable(network) {
            Some(profile) => WifiRowAction::ConnectSaved {
                profile: profile.to_owned(),
            },
            None => WifiRowAction::OpenSettings,
        };
    }
    let ssid = network.ssid.trim();
    if ssid.is_empty() {
        return WifiRowAction::OpenSettings;
    }
    match network.security {
        WifiSecurity::Open => WifiRowAction::ConnectOpen {
            ssid: ssid.to_owned(),
        },
        WifiSecurity::Wpa2Psk | WifiSecurity::Wpa3Sae => WifiRowAction::JoinPassword {
            ssid: ssid.to_owned(),
        },
        WifiSecurity::Other => WifiRowAction::OpenSettings,
    }
}

/// How many of the four signal bars a reported percentage fills.
#[must_use]
pub const fn wifi_signal_bars(signal: Option<u8>) -> u8 {
    match signal {
        Some(value) if value >= 75 => 4,
        Some(value) if value >= 50 => 3,
        Some(value) if value >= 25 => 2,
        Some(value) if value > 0 => 1,
        _ => 0,
    }
}

/// The accessible label for one network row, including its security state.
#[must_use]
pub fn wifi_network_accessible_label(network: &WifiNetwork, connecting: bool) -> String {
    let ssid = network.ssid.trim();
    let state = if network.connected {
        "Connected"
    } else if connecting {
        "Connecting"
    } else if network.saved {
        "Saved"
    } else {
        "Available"
    };
    let security = if network.security.is_secured() {
        "Secured"
    } else {
        "Open"
    };
    let signal = network
        .signal
        .map(|signal| format!(", signal {signal}%"))
        .unwrap_or_default();
    let join = match wifi_network_action(network) {
        WifiRowAction::JoinPassword { .. } => ", join with password",
        WifiRowAction::OpenSettings => ", join in Windows Settings",
        _ => "",
    };
    format!("{ssid}: {state}, {security}{signal}{join}")
}

/// Sort networks by the parity order: connected, saved, best signal, alpha.
pub fn sort_wifi_networks(networks: &mut [WifiNetwork]) {
    networks.sort_by(|left, right| {
        (
            !left.connected,
            !left.saved,
            std::cmp::Reverse(left.signal.unwrap_or(0)),
            &left.ssid,
        )
            .cmp(&(
                !right.connected,
                !right.saved,
                std::cmp::Reverse(right.signal.unwrap_or(0)),
                &right.ssid,
            ))
    });
}

impl BarTray {
    /// Ask the Wi-Fi worker for one fresh snapshot.
    ///
    /// Sends [`WifiCommand::Refresh`] only when a worker channel exists. With
    /// no worker attached it changes nothing so headless fixtures stay put; a
    /// stopped worker resets the snapshot to the honest unavailable reason and
    /// reports whether that changed a visible value.
    pub fn request_wifi(&mut self) -> bool {
        let Some(tx) = &self.wifi_tx else {
            return false;
        };
        if tx.send(WifiCommand::Refresh).is_err() {
            let next = WifiSnapshot::unavailable("The Wi-Fi worker has stopped");
            let changed = self.wifi != next;
            self.wifi = next;
            return changed;
        }
        false
    }

    /// Whether the Wi-Fi device page can be opened from its tile.
    ///
    /// True when either the radio snapshot or the Wi-Fi worker snapshot
    /// reports a state; a headless default with neither stays disabled.
    #[must_use]
    pub fn wifi_available(&self) -> bool {
        self.radios.wifi.is_some()
            || self.wifi.available
            || self.wifi.connected.is_some()
            || !self.wifi.networks.is_empty()
    }

    /// The connected SSID when Wi-Fi is on and associated.
    fn wifi_connected_ssid(&self) -> Option<&str> {
        if self.radios.wifi == Some(false) {
            return None;
        }
        self.wifi
            .connected
            .as_ref()
            .map(|connection| connection.ssid.trim())
            .filter(|ssid| !ssid.is_empty())
    }

    /// The Wi-Fi tile heading; the parity tile keeps `Wi-Fi` as its title.
    #[must_use]
    pub fn wifi_tile_label(&self) -> String {
        String::from("Wi-Fi")
    }

    /// The Wi-Fi tile subtitle: the connected SSID (bounded) or honest state.
    #[must_use]
    pub fn wifi_tile_detail(&self) -> String {
        if let Some(ssid) = self.wifi_connected_ssid() {
            return truncate_wifi_label(ssid, WIFI_TILE_MAX_CHARS);
        }
        if self.radios.wifi == Some(false) {
            return String::from("Off");
        }
        if !self.wifi.available {
            return String::from("Unavailable");
        }
        match self.radios.wifi {
            Some(true) => String::from("On"),
            Some(false) => String::from("Off"),
            // A successful scan proves the adapter is on even when the radio
            // enumeration reported no state for it.
            None => String::from("On"),
        }
    }

    /// The connected SSID subtitle used by the tile's accessible name and scenes.
    #[must_use]
    pub fn wifi_tile_subtitle(&self) -> String {
        self.wifi_tile_detail()
    }

    /// The accessible Wi-Fi tile label joining the title and subtitle.
    #[must_use]
    pub fn wifi_tile_accessible_label(&self) -> String {
        let detail = self.wifi_tile_detail();
        if self.wifi_connected_ssid().is_some() {
            format!("Wi-Fi: {detail}, connected")
        } else {
            format!("Wi-Fi: {}", detail.to_ascii_lowercase())
        }
    }

    /// The connected card heading: the SSID when associated, or honest state.
    #[must_use]
    pub fn wifi_connection_label(&self) -> String {
        match self.wifi_connected_ssid() {
            Some(ssid) => truncate_wifi_label(ssid, WIFI_NETWORK_MAX_CHARS),
            None if self.radios.wifi == Some(false) => String::from("Wi-Fi is off"),
            None if !self.wifi.available => String::from("Wi-Fi unavailable"),
            None => String::from("Not connected"),
        }
    }

    /// The connected card detail: connection and signal, or honest state.
    #[must_use]
    pub fn wifi_connection_detail(&self) -> String {
        let Some(connection) = self
            .wifi
            .connected
            .as_ref()
            .filter(|_| self.radios.wifi != Some(false))
        else {
            if self.radios.wifi == Some(false) {
                return String::from("Turn Wi-Fi on to see networks");
            }
            if !self.wifi.available {
                return String::from("Windows could not read Wi-Fi networks");
            }
            return String::from("Not connected");
        };
        let mut detail = String::from("Connected");
        if let Some(signal) = connection.signal {
            detail.push_str(&format!(" - Signal {signal}%"));
        }
        detail
    }
}
