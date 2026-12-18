//! Static settings search corpus built from the settings page registry.

use openotch_platform::search::SettingsEntry;

use crate::settings_window::pages;

/// Build the static settings search entries from every mounted page row.
///
/// Titles and keywords are unique per entry; the shared row registry is the
/// single source so the index can never drift from the Settings window.
#[must_use]
pub fn search_entries() -> Vec<SettingsEntry> {
    pages::search_entries()
}
