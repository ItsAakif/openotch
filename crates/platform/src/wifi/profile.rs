//! WPA2-PSK and WPA3-SAE profile XML building for the inline Wi-Fi join.
//!
//! Pure string logic only: the worker validates the passphrase length, escapes
//! every XML text node, builds the profile with the requested auto/manual
//! connection mode and clears the secret buffers after the call. No function
//! logs, persists or returns a password in an error.

use super::model::{MAX_SSID_CHARS, sanitize_text};
use super::{MAX_WIFI_PASSWORD_CHARS, MIN_WIFI_PASSWORD_CHARS, WifiSecurity};

/// Whether a passphrase satisfies the WPA 8-63 character rule.
///
/// Control characters are refused because they cannot be represented safely
/// in a profile XML text node.
#[must_use]
pub(super) fn valid_password(password: &str) -> bool {
    let count = password.chars().count();
    (MIN_WIFI_PASSWORD_CHARS..=MAX_WIFI_PASSWORD_CHARS).contains(&count)
        && !password.chars().any(char::is_control)
}

/// Escape one text node for the profile XML.
#[must_use]
pub(super) fn xml_escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            // Control characters are refused by `valid_password` and stripped
            // from SSIDs before they reach this function; drop any remaining.
            character if character.is_control() => {}
            character => escaped.push(character),
        }
    }
    escaped
}

/// Build the profile XML for one unsaved WPA2-PSK or WPA3-SAE network.
///
/// Returns an empty string when the security category is not supported by the
/// inline join or the passphrase is invalid; callers refuse the join instead
/// of writing a malformed profile. SSID and passphrase are XML-escaped and the
/// SSID hex node carries the UTF-8 bytes as uppercase hex.
#[must_use]
pub(super) fn build_profile_xml(
    ssid: &str,
    security: WifiSecurity,
    password: &str,
    connect_automatically: bool,
) -> String {
    let authentication = match security {
        WifiSecurity::Wpa2Psk => "WPA2PSK",
        WifiSecurity::Wpa3Sae => "WPA3SAE",
        WifiSecurity::Open | WifiSecurity::Other => return String::new(),
    };
    if !valid_password(password) {
        return String::new();
    }
    let ssid = sanitize_text(ssid, MAX_SSID_CHARS);
    if ssid.is_empty() {
        return String::new();
    }
    let namespace = if security == WifiSecurity::Wpa3Sae {
        "http://www.microsoft.com/networking/WLAN/profile/v3"
    } else {
        "http://www.microsoft.com/networking/WLAN/profile/v1"
    };
    let connection_mode = if connect_automatically {
        "auto"
    } else {
        "manual"
    };
    let escaped_ssid = xml_escape(&ssid);
    let mut escaped_password = xml_escape(password);
    let mut hex = String::with_capacity(ssid.len() * 2);
    for byte in ssid.as_bytes() {
        use std::fmt::Write;
        // Writing into a String cannot fail.
        let _ = write!(hex, "{byte:02X}");
    }
    let xml = format!(
        concat!(
            "<?xml version=\"1.0\"?>",
            "<WLANProfile xmlns=\"{namespace}\">",
            "<name>{ssid}</name>",
            "<SSIDConfig><SSID><hex>{hex}</hex><name>{ssid}</name></SSID></SSIDConfig>",
            "<connectionType>ESS</connectionType>",
            "<connectionMode>{mode}</connectionMode>",
            "<MSM><security><authEncryption>",
            "<authentication>{auth}</authentication>",
            "<encryption>AES</encryption><useOneX>false</useOneX>",
            "</authEncryption><sharedKey>",
            "<keyType>passPhrase</keyType><protected>false</protected>",
            "<keyMaterial>{password}</keyMaterial>",
            "</sharedKey></security></MSM></WLANProfile>"
        ),
        namespace = namespace,
        ssid = escaped_ssid,
        hex = hex,
        mode = connection_mode,
        auth = authentication,
        password = escaped_password
    );
    // The escaped copy is only an attribute of the profile XML; wipe it once
    // the XML owns its own copy so only the caller-owned XML carries the secret.
    clear_secret(&mut escaped_password);
    xml
}

/// Overwrite a secret string's bytes with NULs and clear it.
pub(super) fn clear_secret(secret: &mut String) {
    if secret.is_empty() {
        return;
    }
    // SAFETY: NUL is valid UTF-8 and the length stays unchanged while every
    // initialized byte is overwritten, then `clear` resets the length to 0.
    // The spare capacity is zeroed too so no copy of the secret remains.
    // SAFETY: see above; the caller owns the string exclusively.
    unsafe {
        let bytes = secret.as_mut_vec();
        for byte in bytes.iter_mut() {
            *byte = 0;
        }
        let spare = bytes.as_mut_ptr().add(bytes.len());
        for index in 0..bytes.capacity().saturating_sub(bytes.len()) {
            *spare.add(index) = 0;
        }
    }
    secret.clear();
}
