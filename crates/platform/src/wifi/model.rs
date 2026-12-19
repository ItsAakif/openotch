//! Pure Wi-Fi snapshot assembly, sanitizing and interface selection.
//!
//! These helpers contain no OS call: the production backend turns WLAN records
//! into [`RawNetwork`]/`[RawConnection]` values and the fake backend tests feed
//! the same shapes, so merging, sorting, sanitizing and interface selection are
//! exercised without a real adapter.

use windows_sys::Win32::NetworkManagement::WiFi::{
    DOT11_AUTH_ALGO_RSNA_PSK, DOT11_AUTH_ALGO_WPA3_SAE, DOT11_AUTH_ALGORITHM,
    wlan_interface_state_ad_hoc_network_formed, wlan_interface_state_connected,
    wlan_interface_state_not_ready,
};

use super::{WifiConnection, WifiNetwork, WifiSecurity, WifiSnapshot};

/// Longest SSID kept after sanitizing, in characters (a WLAN SSID is 32 bytes).
pub(super) const MAX_SSID_CHARS: usize = 32;
/// Longest saved-profile name kept after sanitizing, in characters.
pub(super) const MAX_PROFILE_CHARS: usize = 64;
/// Longest failure notice kept in a snapshot, in characters.
pub(super) const MAX_REASON_CHARS: usize = 160;
/// Upper bound on available rows read from Windows before dedupe.
pub(super) const MAX_AVAILABLE_READ: usize = 256;
/// Upper bound on saved profiles read from Windows.
pub(super) const MAX_PROFILE_ENTRIES: usize = 128;
/// Upper bound on WLAN interfaces inspected for selection.
pub(super) const MAX_INTERFACES: usize = 16;

/// Keep a bounded, trimmed, control-free display string.
pub(super) fn sanitize_text(raw: &str, max_chars: usize) -> String {
    raw.chars()
        .filter(|character| !character.is_control())
        .take(max_chars)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// Keep a bounded, trimmed, control-free failure notice.
pub(super) fn sanitize_reason(raw: &str) -> String {
    let reason = sanitize_text(raw, MAX_REASON_CHARS);
    if reason.is_empty() {
        String::from("Windows reported an unknown Wi-Fi error.")
    } else {
        reason
    }
}

/// One raw available-network row read from Windows, before merge and bounds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RawNetwork {
    /// Sanitized SSID text.
    pub(super) ssid: String,
    /// Whether Windows flagged a profile for this network.
    pub(super) has_profile: bool,
    /// Authentication capability derived from the default auth algorithm.
    pub(super) security: WifiSecurity,
    /// Whether Windows flagged this network as the active connection.
    pub(super) connected: bool,
    /// Raw signal quality in percent.
    pub(super) signal: Option<u32>,
    /// Raw saved profile name, when one is reported.
    pub(super) profile: Option<String>,
}

/// One raw active-connection record read from Windows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RawConnection {
    /// Sanitized SSID text.
    pub(super) ssid: String,
    /// Signal quality in percent.
    pub(super) signal: Option<u8>,
    /// Saved profile name reported with the connection.
    pub(super) profile: Option<String>,
    /// Authentication capability derived from the security attributes.
    pub(super) security: WifiSecurity,
}

/// Classify a WLAN security record into the parity join categories.
#[must_use]
pub(super) fn classify_security(secured: bool, auth: DOT11_AUTH_ALGORITHM) -> WifiSecurity {
    if !secured {
        WifiSecurity::Open
    } else if auth == DOT11_AUTH_ALGO_RSNA_PSK {
        WifiSecurity::Wpa2Psk
    } else if auth == DOT11_AUTH_ALGO_WPA3_SAE {
        WifiSecurity::Wpa3Sae
    } else {
        WifiSecurity::Other
    }
}

/// Whether every reported PHY has its software or hardware radio switched off.
///
/// An empty PHY list means Windows did not report radio state, which is not
/// treated as off. A PHY is off when its software radio or hardware radio is
/// off; the adapter is off when every PHY is off.
#[must_use]
pub(super) fn radio_is_off(phys: &[(i32, i32)]) -> bool {
    use windows_sys::Win32::NetworkManagement::WiFi::dot11_radio_state_off;
    !phys.is_empty()
        && phys.iter().all(|&(software, hardware)| {
            software == dot11_radio_state_off || hardware == dot11_radio_state_off
        })
}

/// Choose the interface index used for every WLAN call.
///
/// Prefer a connected or ad-hoc associated interface, otherwise the first
/// non-disabled interface in enumeration order, otherwise the first interface
/// so the caller can still check radio state; never assume index zero.
#[must_use]
pub(super) fn select_interface(states: &[i32]) -> Option<usize> {
    if states.is_empty() {
        return None;
    }
    states
        .iter()
        .position(|&state| {
            state == wlan_interface_state_connected
                || state == wlan_interface_state_ad_hoc_network_formed
        })
        .or_else(|| {
            states
                .iter()
                .position(|&state| state != wlan_interface_state_not_ready)
        })
        .or(Some(0))
}

/// Merge security capabilities of two rows for the same SSID, never downgrading.
fn merge_security(left: WifiSecurity, right: WifiSecurity) -> WifiSecurity {
    fn rank(security: WifiSecurity) -> u8 {
        match security {
            WifiSecurity::Wpa3Sae => 3,
            WifiSecurity::Wpa2Psk => 2,
            WifiSecurity::Other => 1,
            WifiSecurity::Open => 0,
        }
    }
    if rank(right) > rank(left) {
        right
    } else {
        left
    }
}

/// Resolve the saved profile name for one row, falling back to an SSID-named profile.
fn resolve_profile(
    raw_profile: Option<&str>,
    ssid: &str,
    saved_profiles: &[String],
) -> Option<String> {
    let from_row = raw_profile
        .map(|name| sanitize_text(name, MAX_PROFILE_CHARS))
        .filter(|name| !name.is_empty());
    if from_row.is_some() {
        return from_row;
    }
    saved_profiles
        .iter()
        .find(|profile| profile.as_str() == ssid)
        .cloned()
}

/// Build the bounded, merged snapshot from raw rows, profiles and connection.
///
/// Available rows are merged by SSID with the best signal and strongest
/// security, the connected network is merged in (and added if the available
/// list omitted it), saved is resolved against the profile list when it was
/// read or the row's profile flag when the profile list read failed, then rows
/// sort connected, saved, best signal, alphabetical and cap at 32.
#[must_use]
pub(super) fn build_snapshot(
    connected: Option<RawConnection>,
    rows: &[RawNetwork],
    saved_profiles: &[String],
    profiles_loaded: bool,
    mut reason: Option<String>,
) -> WifiSnapshot {
    let raw_connected = connected.and_then(|connection| {
        let ssid = sanitize_text(&connection.ssid, MAX_SSID_CHARS);
        if ssid.is_empty() {
            None
        } else {
            Some(RawConnection {
                ssid,
                signal: connection.signal.map(|signal| signal.min(100)),
                profile: resolve_profile(
                    connection.profile.as_deref(),
                    &sanitize_text(&connection.ssid, MAX_SSID_CHARS),
                    saved_profiles,
                ),
                security: connection.security,
            })
        }
    });
    let connected = raw_connected.as_ref().map(|connection| WifiConnection {
        ssid: connection.ssid.clone(),
        signal: connection.signal,
    });
    let mut networks: Vec<WifiNetwork> = Vec::new();
    for raw in rows {
        let ssid = sanitize_text(&raw.ssid, MAX_SSID_CHARS);
        if ssid.is_empty() {
            continue;
        }
        let profile = resolve_profile(raw.profile.as_deref(), &ssid, saved_profiles);
        let saved = raw.has_profile
            && profile.as_deref().is_some_and(|name| {
                !profiles_loaded
                    || raw.profile.is_none()
                    || saved_profiles.iter().any(|saved| saved == name)
            });
        let next = WifiNetwork {
            connected: raw.connected
                || connected.as_ref().is_some_and(|active| active.ssid == ssid),
            ssid,
            saved,
            security: raw.security,
            signal: raw.signal.map(|signal| signal.min(100) as u8),
            profile,
        };
        if let Some(existing) = networks
            .iter_mut()
            .find(|network| network.ssid == next.ssid)
        {
            existing.connected |= next.connected;
            existing.saved |= next.saved;
            existing.security = merge_security(existing.security, next.security);
            existing.signal = match (existing.signal, next.signal) {
                (Some(left), Some(right)) => Some(left.max(right)),
                (left, right) => left.or(right),
            };
            if existing.profile.is_none() {
                existing.profile = next.profile;
            }
        } else {
            networks.push(next);
        }
    }
    if let Some(connection) = &raw_connected
        && !networks
            .iter()
            .any(|network| network.ssid == connection.ssid)
    {
        let saved = connection.profile.is_some();
        networks.push(WifiNetwork {
            ssid: connection.ssid.clone(),
            saved,
            security: connection.security,
            connected: true,
            signal: connection.signal,
            profile: connection.profile.clone(),
        });
    }
    sort_networks(&mut networks);
    networks.truncate(super::MAX_WIFI_NETWORKS);
    // A command notice never outlives the read that follows it unless the
    // caller attaches a fresh one.
    reason = reason.map(|reason| sanitize_reason(&reason));
    WifiSnapshot {
        available: true,
        connected,
        networks,
        reason,
        issue: None,
        connecting: None,
    }
}

/// Sort networks by the parity order: connected, saved, best signal, alpha.
pub(super) fn sort_networks(networks: &mut [WifiNetwork]) {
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
