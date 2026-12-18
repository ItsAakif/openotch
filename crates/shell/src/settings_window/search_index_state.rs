//! Search index state transitions: drives, picker, rebuild and status watch.
//!
//! The fields live on `SettingsWindowState`; these methods keep the Search
//! index page logic out of the main state file and touch workers only through
//! the injected applier callbacks.

use std::sync::mpsc::{self, TryRecvError};
use std::time::Duration;

use openotch_platform::search::{
    FolderPick, IndexStatus, MAX_EXTRA_EXCLUSIONS, MAX_INDEXED_DRIVES, normalize_drives,
    normalize_exclusions,
};
use openotch_ui::rune::Tx;

use super::pages::Page;
use super::state::{RESERVE_POLL_MS, SettingsWindowState};

impl SettingsWindowState {
    /// Show or hide the settings window.
    ///
    /// Hiding stops index-status watching and drops pending worker replies so
    /// a closed window never wakes for index progress or arms a timer.
    pub fn set_window_visible(&mut self, visible: bool) -> bool {
        if self.window_visible == visible {
            return false;
        }
        self.window_visible = visible;
        self.sync_index_page();
        true
    }

    /// Synchronize the mounted Search index page with the live applier.
    ///
    /// Status watching is on only while the page is mounted and the window is
    /// visible; leaving the page drops pending replies and stops the wake.
    pub(super) fn sync_index_page(&mut self) -> bool {
        let active = self.window_visible && self.page == Page::SearchIndex;
        if self.index_page_active == active {
            return false;
        }
        self.index_page_active = active;
        let mut changed = false;
        let mut fetched = None;
        if let Some(applier) = &self.search_applier {
            applier.watch_index_status(active);
            if active {
                applier.refresh_index_status();
                fetched = applier.index_status();
            }
        }
        if let Some(status) = fetched {
            changed |= self.set_index_status(status);
        }
        if active {
            if !self.drives_loaded {
                self.begin_list_drives();
            }
        } else {
            if self.drives_pending.take().is_some() {
                // The reply is dropped with the page; ask again on the next mount
                // instead of treating an unanswered request as an empty drive list.
                self.drives_loaded = false;
            }
            self.pick_pending = None;
        }
        changed
    }

    /// Poll pending drive and picker replies while the page is mounted.
    ///
    /// Arms the shared worker-settle wake only while a reply is outstanding,
    /// matching the top-space worker pattern; an idle page arms no wake.
    pub(super) fn poll_index_page(&mut self, tx: &mut Tx) -> bool {
        let mut changed = self.sync_index_page();
        if !self.index_page_active {
            return changed;
        }
        if self.drives_pending.is_some() {
            changed |= self.settle_drives();
            if self.drives_pending.is_some() {
                tx.wake_after(Duration::from_millis(RESERVE_POLL_MS));
            }
        }
        if self.pick_pending.is_some() {
            changed |= self.settle_pick();
            if self.pick_pending.is_some() {
                tx.wake_after(Duration::from_millis(RESERVE_POLL_MS));
            }
        }
        changed
    }

    /// Turn the fast filename index on or off and apply it through the writer.
    pub fn set_fast_file_index(&mut self, enabled: bool) -> bool {
        if self.search_settings.fast_file_index == enabled {
            return false;
        }
        self.search_settings.fast_file_index = enabled;
        if !enabled {
            self.pending_default_drives = false;
            self.pick_error = None;
        }
        self.hotkey_status = self.apply_search_settings();
        true
    }

    /// Turn fixed-drive indexing on or off.
    ///
    /// The first enable with no saved selection selects every available
    /// detected drive; if the drive list has not arrived yet, the default is
    /// applied once it settles. Off keeps the saved selection for next time.
    pub fn set_index_hard_drives(&mut self, enabled: bool) -> bool {
        if !self.search_settings.fast_file_index {
            return false;
        }
        if self.search_settings.index_hard_drives == enabled {
            return false;
        }
        self.search_settings.index_hard_drives = enabled;
        if enabled && self.search_settings.indexed_drives.is_empty() {
            if self.detected_drives.is_empty() {
                self.pending_default_drives = true;
                if !self.drives_loaded {
                    self.begin_list_drives();
                }
            } else {
                let roots = self.available_drive_roots();
                self.search_settings.indexed_drives = normalize_drives(&roots);
            }
        } else if !enabled {
            self.pending_default_drives = false;
        }
        self.hotkey_status = self.apply_search_settings();
        true
    }

    fn available_drive_roots(&self) -> Vec<String> {
        self.detected_drives
            .iter()
            .filter(|drive| drive.available)
            .map(|drive| drive.root.clone())
            .collect()
    }

    /// Whether `root` is selected in `indexed_drives`.
    #[must_use]
    pub fn is_drive_indexed(&self, root: &str) -> bool {
        let Some(letter) = drive_letter(root) else {
            return false;
        };
        self.search_settings
            .indexed_drives
            .iter()
            .any(|drive| drive_letter(drive) == Some(letter))
    }

    /// Toggle one detected available drive in `indexed_drives`.
    pub fn toggle_indexed_drive(&mut self, root: &str) -> bool {
        if !self.search_settings.fast_file_index || !self.search_settings.index_hard_drives {
            return false;
        }
        let Some(normalized) = normalize_drives(&[root.to_owned()]).into_iter().next() else {
            return false;
        };
        if !self
            .detected_drives
            .iter()
            .any(|drive| drive.available && drive.root.eq_ignore_ascii_case(&normalized))
        {
            return false;
        }
        if self.is_drive_indexed(&normalized) {
            self.search_settings
                .indexed_drives
                .retain(|drive| !drive.eq_ignore_ascii_case(&normalized));
        } else {
            if self.search_settings.indexed_drives.len() >= MAX_INDEXED_DRIVES {
                return false;
            }
            self.search_settings.indexed_drives.push(normalized);
            self.search_settings.indexed_drives =
                normalize_drives(&self.search_settings.indexed_drives);
        }
        self.pending_default_drives = false;
        self.hotkey_status = self.apply_search_settings();
        true
    }

    /// Whether a drive-list request is still waiting for its worker reply.
    #[must_use]
    pub(super) fn drives_loading(&self) -> bool {
        self.drives_pending.is_some()
    }

    /// Start the drive-list request when the page first needs detected drives.
    pub(super) fn begin_list_drives(&mut self) -> bool {
        if self.drives_loaded || self.drives_pending.is_some() {
            return false;
        }
        let Some(applier) = &self.search_applier else {
            return false;
        };
        self.drives_error = None;
        let (tx, rx) = mpsc::channel();
        applier.list_drives(tx);
        self.drives_pending = Some(rx);
        self.drives_loaded = true;
        true
    }

    /// Apply a drive-list reply that has arrived; returns whether UI changed.
    pub(super) fn settle_drives(&mut self) -> bool {
        let Some(pending) = self.drives_pending.as_ref() else {
            return false;
        };
        let result = match pending.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err(String::from("The drive list is not available")),
        };
        self.drives_pending = None;
        match result {
            Ok(drives) => {
                self.detected_drives = openotch_platform::search::sanitize_fixed_drives(drives);
                self.drives_error = None;
                if self.pending_default_drives {
                    self.pending_default_drives = false;
                    if self.search_settings.fast_file_index
                        && self.search_settings.index_hard_drives
                        && self.search_settings.indexed_drives.is_empty()
                    {
                        let roots = self.available_drive_roots();
                        self.search_settings.indexed_drives = normalize_drives(&roots);
                        self.hotkey_status = self.apply_search_settings();
                    }
                }
                true
            }
            Err(reason) => {
                self.drives_error = Some(reason);
                self.drives_loaded = false;
                true
            }
        }
    }

    /// Start the folder picker for Add folder through the injected applier.
    pub(super) fn begin_pick_folder(&mut self) -> bool {
        if !self.search_settings.fast_file_index || self.pick_pending.is_some() {
            return false;
        }
        let Some(applier) = &self.search_applier else {
            return false;
        };
        let (tx, rx) = mpsc::channel();
        applier.pick_folder(tx);
        self.pick_pending = Some(rx);
        self.pick_error = None;
        true
    }

    /// Apply a folder-picker reply; cancel leaves the list untouched.
    pub(super) fn settle_pick(&mut self) -> bool {
        let Some(pending) = self.pick_pending.as_ref() else {
            return false;
        };
        let result = match pending.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {
                Err(String::from("The folder picker is not available"))
            }
        };
        self.pick_pending = None;
        match result {
            // Consuming any reply clears the pending state, which re-enables Add
            // folder and changes its description, so every outcome needs a frame.
            Ok(FolderPick::Cancelled) => true,
            Ok(FolderPick::Picked(path)) => {
                self.add_exclusion_path(&path);
                true
            }
            Err(reason) => {
                self.pick_error = Some(format!("Could not add folder: {reason}"));
                true
            }
        }
    }

    /// Validate, sanitize and append one picked exclusion folder.
    ///
    /// The picker worker already checks that the folder exists; this pure step
    /// rejects relative, dot-segment, control-character, overlong, duplicate
    /// and over-cap paths and persists through the single writer and applier.
    pub(super) fn add_exclusion_path(&mut self, path: &str) -> bool {
        if !self.search_settings.fast_file_index {
            return false;
        }
        if self.search_settings.extra_exclusions.len() >= MAX_EXTRA_EXCLUSIONS {
            self.pick_error = Some(format!(
                "You can exclude at most {MAX_EXTRA_EXCLUSIONS} folders"
            ));
            return true;
        }
        let Some(normalized) = normalize_exclusions(&[path.to_owned()]).into_iter().next() else {
            self.pick_error = Some(String::from(
                "Only absolute folders without relative segments can be excluded",
            ));
            return true;
        };
        if self
            .search_settings
            .extra_exclusions
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(&normalized))
        {
            self.pick_error = Some(String::from("That folder is already excluded"));
            return true;
        }
        self.search_settings.extra_exclusions.push(normalized);
        self.pick_error = None;
        self.hotkey_status = self.apply_search_settings();
        true
    }

    /// Remove one extra excluded folder by list position.
    pub fn remove_exclusion(&mut self, index: usize) -> bool {
        if !self.search_settings.fast_file_index
            || index >= self.search_settings.extra_exclusions.len()
        {
            return false;
        }
        self.search_settings.extra_exclusions.remove(index);
        self.pick_error = None;
        self.hotkey_status = self.apply_search_settings();
        true
    }

    /// Ask the applier to rebuild the filename index with current settings.
    pub fn request_index_rebuild(&mut self) -> bool {
        if !self.search_settings.fast_file_index {
            return false;
        }
        let Some(applier) = &self.search_applier else {
            return false;
        };
        applier.rebuild_index(&self.search_settings);
        true
    }

    /// Replace the displayed index status and report whether it changed.
    pub fn set_index_status(&mut self, status: IndexStatus) -> bool {
        if self.index_status == status {
            return false;
        }
        self.index_status = status;
        true
    }

    /// Apply one status pushed from the live index worker.
    ///
    /// Status is accepted only while the Search index page is mounted and the
    /// window is visible, so a closed or other page never repaints for index
    /// progress.
    pub fn receive_index_status(&mut self, status: IndexStatus) -> bool {
        if !self.index_page_active {
            return false;
        }
        self.set_index_status(status)
    }
}

/// The lower-case drive letter of a `x:\` root, when present.
fn drive_letter(root: &str) -> Option<char> {
    let mut chars = root.trim().chars();
    let letter = chars.next()?;
    if !letter.is_ascii_alphabetic() || chars.next()? != ':' {
        return None;
    }
    Some(letter.to_ascii_lowercase())
}
