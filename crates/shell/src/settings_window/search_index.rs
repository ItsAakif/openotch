//! The Search index settings page: rows, checklist, exclusions and status.
//!
//! All controls mutate `SettingsWindowState` through its setters; workers are
//! reached only through the injected applier. The status copy is a pure
//! function of `IndexStatus` and the fast-index toggle so every phase reads
//! honestly.

use std::sync::OnceLock;

use openotch_platform::clock::format_unix_minute;
use openotch_platform::search::index::DEFAULT_EXCLUDED_COMPONENTS;
use openotch_platform::search::{FixedDrive, IndexPhase, IndexStatus};
use openotch_ui::rune::{El, col, el, row, text};
use openotch_ui::{components, tokens};

use super::SettingsWindowState;
use super::pages::{Page, RowSpec};
use super::rows::{row_with_key, section};

/// The searchable rows for the Search index page.
pub(super) const ROWS: &[RowSpec] = &[
    RowSpec {
        key: "fast-index",
        title: "Fast file search index",
        description: "Index file names from your folders for instant results",
        synonyms: &["filename index", "file index", "fast index", "indexing"],
        keywords: &["search", "index"],
    },
    RowSpec {
        key: "hard-drives",
        title: "Index local hard drives",
        description: "Also index selected fixed drives; off keeps only your folders",
        synonyms: &[
            "drives",
            "disk",
            "hard drive",
            "fixed drives",
            "local drives",
        ],
        keywords: &["search", "index", "drives"],
    },
    RowSpec {
        key: "drives",
        title: "Drives to index",
        description: "Fixed local drives detected on this PC",
        synonyms: &["c:", "d:", "drive list", "fixed drives", "detected drives"],
        keywords: &["search", "index", "drives"],
    },
    RowSpec {
        key: "windows-content",
        title: "Use Windows Search index for content and filters",
        description: "Not built in this round; only file names are indexed",
        synonyms: &[
            "windows search",
            "content search",
            "filters",
            "full text",
            "content",
        ],
        keywords: &["search", "index", "windows"],
    },
    RowSpec {
        key: "network-cloud",
        title: "Network and cloud folders",
        description: "Deferred: network, removable and cloud folders are not indexed yet",
        synonyms: &[
            "network",
            "cloud",
            "onedrive",
            "share",
            "deferred",
            "removable",
        ],
        keywords: &["search", "index", "folders"],
    },
    RowSpec {
        key: "excluded-names",
        title: "Excluded names",
        description: "Folder names skipped everywhere during indexing",
        synonyms: &[
            "exclusions",
            "excluded",
            "ignore",
            "skip",
            "appdata",
            "node_modules",
        ],
        keywords: &["search", "index", "exclusions"],
    },
    RowSpec {
        key: "excluded-folders",
        title: "Excluded folders",
        description: "Additional folders left out of the index with Add folder",
        synonyms: &[
            "add folder",
            "exclusions",
            "extra exclusions",
            "remove",
            "folder picker",
        ],
        keywords: &["search", "index", "exclusions"],
    },
    RowSpec {
        key: "index-status",
        title: "Index status",
        description: "Live state of the fast filename index",
        synonyms: &[
            "status", "building", "entries", "stale", "saved", "partial", "error",
        ],
        keywords: &["search", "index", "status"],
    },
    RowSpec {
        key: "rebuild",
        title: "Rebuild index",
        description: "Crawl the selected folders and drives again",
        synonyms: &["rebuild", "reindex", "rescan", "refresh"],
        keywords: &["search", "index"],
    },
];

/// One rendered status line: a short headline value and an explaining detail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct IndexStatusCopy {
    /// The right-aligned value, such as `Up to date` or `Indexing... 12 items`.
    pub headline: String,
    /// The sentence under the title with counts, reasons and last saved time.
    pub detail: String,
}

/// Why the index is partial, used whenever `partial` is set without a reason.
const PARTIAL_REASON: &str =
    "Limited: the index reached its entry or size budget; results may be incomplete.";

/// The default excluded folder names joined once for the read-only summary.
fn excluded_names_summary() -> &'static str {
    static SUMMARY: OnceLock<String> = OnceLock::new();
    SUMMARY.get_or_init(|| DEFAULT_EXCLUDED_COMPONENTS.join(" \u{00b7} "))
}

fn sentence(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.ends_with('.') || trimmed.ends_with('!') || trimmed.ends_with('?') {
        trimmed.to_owned()
    } else {
        format!("{trimmed}.")
    }
}

fn items(count: u32) -> String {
    if count == 1 {
        String::from("1 item")
    } else {
        format!("{count} items")
    }
}

/// Build the honest status copy for one `IndexStatus`.
///
/// Covers disabled, building with counts, partial budgets, stale/degraded
/// reasons, errors and the last saved timestamp.
#[must_use]
pub(super) fn index_status_copy(status: &IndexStatus, fast_file_index: bool) -> IndexStatusCopy {
    if !fast_file_index {
        return IndexStatusCopy {
            headline: String::from("No folders indexed"),
            detail: String::from("Turn on the fast file search index to index file names."),
        };
    }
    if matches!(status.phase, IndexPhase::Disabled) {
        return IndexStatusCopy {
            headline: String::from("No folders indexed"),
            detail: String::from("The index has not built yet."),
        };
    }
    let mut parts: Vec<String> = Vec::new();
    let headline = match &status.phase {
        IndexPhase::Disabled => String::from("No folders indexed"),
        IndexPhase::Idle => {
            parts.push(format!("{} indexed", items(status.entries)));
            String::from("Up to date")
        }
        IndexPhase::Building { entries, truncated } => {
            if *truncated || status.partial {
                parts.push(String::from(PARTIAL_REASON));
            } else {
                parts.push(String::from(
                    "You can keep using Openotch while the index builds.",
                ));
            }
            format!("Indexing\u{2026} {entries} items")
        }
        IndexPhase::Updating => {
            parts.push(format!("{} indexed", items(status.entries)));
            String::from("Updating")
        }
        IndexPhase::Degraded { reason } => {
            parts.push(format!(
                "Index is not updating: {} Rebuild the index to try again.",
                sentence(reason)
            ));
            String::from("Stale")
        }
        IndexPhase::Error { reason } => {
            parts.push(format!(
                "{} Rebuild the index to try again.",
                sentence(reason)
            ));
            String::from("Index unavailable")
        }
    };
    let explains_partial = matches!(
        status.phase,
        IndexPhase::Building {
            truncated: true,
            ..
        }
    ) || (matches!(status.phase, IndexPhase::Building { .. })
        && status.partial);
    if status.partial && !explains_partial && !parts.iter().any(|part| part == PARTIAL_REASON) {
        parts.push(String::from(PARTIAL_REASON));
    }
    let explains_stale = matches!(status.phase, IndexPhase::Degraded { .. });
    if status.stale && !explains_stale {
        if matches!(status.phase, IndexPhase::Error { .. }) {
            parts.push(String::from(
                "Index is not updating: changes are not being watched.",
            ));
        } else {
            parts.push(String::from(
                "Index is not updating: changes are not being watched. Rebuild the index to try again.",
            ));
        }
    }
    if let Some(saved) = status.last_saved_unix {
        let stamp = format_unix_minute(saved).unwrap_or_else(|| String::from("at an unknown time"));
        parts.push(format!("Last saved {stamp}."));
    }
    IndexStatusCopy {
        headline,
        detail: parts.join(" "),
    }
}

/// The Search index page body.
pub(super) fn view(state: &SettingsWindowState) -> El {
    col()
        .w_full()
        .gap(tokens::SETTINGS_SECTION_GAP)
        .child(super::pages::page_head(Page::SearchIndex))
        .child(section(
            "Filename index",
            vec![fast_index_row(state), hard_drives_row(state)],
        ))
        .child(drives_section(state))
        .child(section(
            "Index status",
            vec![index_status_row(state), rebuild_row(state)],
        ))
        .child(exclusions_section(state))
        .child(section(
            "Boundaries",
            vec![windows_content_row(), network_cloud_row()],
        ))
}

/// The fast filename index toggle.
fn fast_index_row(state: &SettingsWindowState) -> El {
    row_with_key(
        "fast-index",
        "Fast file search index",
        "Index file names from your folders for instant results",
        components::switch(
            "search-fast-index-toggle",
            "Fast file search index",
            state.search_settings.fast_file_index,
            |s: &mut SettingsWindowState, _tx| {
                let next = !s.search_settings.fast_file_index;
                s.set_fast_file_index(next);
            },
        ),
    )
}

/// The hard-drive indexing gate; disabled until the fast index is on.
fn hard_drives_row(state: &SettingsWindowState) -> El {
    let fast = state.search_settings.fast_file_index;
    let description = if !fast {
        "Turn on the fast file search index first"
    } else if state.search_settings.index_hard_drives {
        "Selected fixed drives are added to the fast file search index"
    } else {
        "Off keeps only your user folders; on adds selected fixed drives"
    };
    let mut control = components::switch(
        "search-hard-drives-toggle",
        "Index local hard drives",
        state.search_settings.index_hard_drives,
        |s: &mut SettingsWindowState, _tx| {
            let next = !s.search_settings.index_hard_drives;
            s.set_index_hard_drives(next);
        },
    );
    if !fast {
        control = control
            .disabled(true)
            .focusable(false)
            .opacity(tokens::SETTINGS_DISABLED_OPACITY);
    }
    row_with_key(
        "hard-drives",
        "Index local hard drives",
        description,
        control,
    )
}

/// The detected-drive section: summary row plus one checklist row per drive.
fn drives_section(state: &SettingsWindowState) -> El {
    let mut rows = vec![drives_summary_row(state)];
    for drive in &state.detected_drives {
        rows.push(drive_row(state, drive));
    }
    section("Local hard drives", rows)
}

fn drives_summary_row(state: &SettingsWindowState) -> El {
    let fast = state.search_settings.fast_file_index;
    let hard = state.search_settings.index_hard_drives;
    let description = if let Some(error) = &state.drives_error {
        format!("Could not list fixed drives: {error}")
    } else if state.drives_loading() || !state.drives_loaded {
        String::from("Reading fixed drives\u{2026}")
    } else if state.detected_drives.is_empty() {
        String::from("No fixed local drives found")
    } else if !fast {
        String::from("Turn on the fast file search index first")
    } else if !hard {
        String::from("Turn on Index local hard drives to choose drives")
    } else if !state
        .detected_drives
        .iter()
        .any(|drive| state.is_drive_indexed(&drive.root))
    {
        String::from("No drives selected; only your user folders are indexed")
    } else {
        String::from("Choose which fixed drives join the fast file search index")
    };
    let value = if state.drives_error.is_some() {
        String::from("Unavailable")
    } else if state.drives_loading() || !state.drives_loaded {
        String::from("Reading\u{2026}")
    } else {
        format!("{} detected", state.detected_drives.len())
    };
    row_with_key(
        "drives",
        "Drives to index",
        &description,
        text(value)
            .key("settings-value-drives")
            .font(tokens::SETTINGS_STATUS_TEXT)
            .color(tokens::TEXT_SECONDARY),
    )
}

fn drive_title(drive: &FixedDrive) -> String {
    let letter = drive.letter.to_ascii_uppercase();
    let label = if drive.label.is_empty() {
        "Local disk"
    } else {
        drive.label.as_str()
    };
    format!("{letter}: {label}")
}

fn drive_row(state: &SettingsWindowState, drive: &FixedDrive) -> El {
    let fast = state.search_settings.fast_file_index;
    let hard = state.search_settings.index_hard_drives;
    let selected = state.is_drive_indexed(&drive.root);
    let selectable = fast && hard && drive.available;
    let title = drive_title(drive);
    let description = if !drive.available {
        "Unavailable; this drive did not answer"
    } else if !fast || !hard {
        "Fixed local drive"
    } else if selected {
        "Indexed"
    } else {
        "Not indexed"
    };
    let mut checkbox = el()
        .key(format!("search-drive-box-{}", drive.letter))
        .size(
            tokens::SETTINGS_CHECKBOX_SIZE,
            tokens::SETTINGS_CHECKBOX_SIZE,
        )
        .radius(tokens::SETTINGS_CHECKBOX_RADIUS)
        .fill(if selected {
            tokens::PILL_BONE
        } else {
            tokens::TRANSPARENT
        })
        .border(
            tokens::CARD_BORDER_WIDTH,
            if selected {
                tokens::PILL_BONE
            } else {
                tokens::CARD_BORDER
            },
        )
        .center();
    if selected {
        checkbox = checkbox.child(
            el().key(format!("search-drive-check-{}", drive.letter))
                .size(
                    tokens::SETTINGS_CHECKBOX_MARK,
                    tokens::SETTINGS_CHECKBOX_MARK,
                )
                .radius(tokens::SETTINGS_CHECKBOX_MARK_RADIUS)
                .fill(tokens::PILL_INK),
        );
    }
    let root = drive.root.clone();
    let mut item = row()
        .key(format!("settings-row-drive-{}", drive.letter))
        .w_full()
        .min_h(tokens::SETTINGS_CHECK_ROW_HEIGHT)
        .gap(tokens::SETTINGS_ROW_CONTROL_GAP)
        .items_center()
        .role("checkbox")
        .label(format!("Index drive {title}"))
        .checked(selected)
        .focusable(selectable)
        .child(checkbox)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(tokens::SETTINGS_ROW_TEXT_GAP)
                .child(text(title).font(tokens::SETTINGS_ROW_TITLE_TEXT).color(
                    if selectable || selected {
                        tokens::TEXT_PRIMARY
                    } else {
                        tokens::TEXT_SECONDARY
                    },
                ))
                .child(
                    text(description)
                        .font(tokens::SETTINGS_ROW_DESCRIPTION_TEXT)
                        .color(tokens::TEXT_SECONDARY)
                        .wrap(),
                ),
        );
    if selectable {
        item = item
            .hover(tokens::RAIL_HOVER)
            .on_press(move |s: &mut SettingsWindowState| {
                s.toggle_indexed_drive(&root);
            });
    } else {
        item = item
            .disabled(true)
            .opacity(tokens::SETTINGS_DISABLED_OPACITY);
    }
    item
}

/// A disabled switch for a row that is not built in this round.
fn disabled_switch(key: &'static str, label: &'static str) -> El {
    components::switch(key, label, false, |_s: &mut SettingsWindowState, _tx| {})
        .disabled(true)
        .focusable(false)
        .opacity(tokens::SETTINGS_DISABLED_OPACITY)
}

fn windows_content_row() -> El {
    row_with_key(
        "windows-content",
        "Use Windows Search index for content and filters",
        "Not built in this round; only file names are indexed",
        disabled_switch(
            "search-windows-content-toggle",
            "Use Windows Search index for content and filters",
        ),
    )
}

fn network_cloud_row() -> El {
    row_with_key(
        "network-cloud",
        "Network and cloud folders",
        "Deferred: network, removable and cloud folders are not indexed yet",
        disabled_switch("search-network-cloud-toggle", "Network and cloud folders"),
    )
}

fn index_status_row(state: &SettingsWindowState) -> El {
    let copy = index_status_copy(&state.index_status, state.search_settings.fast_file_index);
    let failed = state.search_settings.fast_file_index
        && (state.index_status.stale
            || matches!(
                state.index_status.phase,
                IndexPhase::Degraded { .. } | IndexPhase::Error { .. }
            ));
    let color = if !state.search_settings.fast_file_index
        || matches!(state.index_status.phase, IndexPhase::Disabled)
    {
        tokens::TEXT_FAINT
    } else if failed {
        tokens::ACCENT_RED
    } else {
        tokens::TEXT_SECONDARY
    };
    row_with_key(
        "index-status",
        "Index status",
        &copy.detail,
        text(copy.headline)
            .key("settings-value-index-status")
            .font(tokens::SETTINGS_STATUS_TEXT)
            .color(color)
            .role("status"),
    )
}

fn rebuild_row(state: &SettingsWindowState) -> El {
    let fast = state.search_settings.fast_file_index;
    let live = state.search_applier.is_some();
    let enabled = fast && live;
    let description = if !fast {
        "Turn on the fast file search index to rebuild"
    } else if !live {
        "Not available in this build"
    } else if state.index_status.stale
        || matches!(
            state.index_status.phase,
            IndexPhase::Degraded { .. } | IndexPhase::Error { .. }
        )
    {
        "Rebuild the index after an error or stale state"
    } else {
        "Crawl the selected folders and drives again"
    };
    row_with_key(
        "rebuild",
        "Rebuild index",
        description,
        pill_action(
            String::from("search-rebuild-index"),
            String::from("Rebuild index"),
            "Rebuild",
            enabled,
            |s: &mut SettingsWindowState| {
                s.request_index_rebuild();
            },
        ),
    )
}

/// A secondary pill button, muted and unfocusable when disabled.
fn pill_action(
    key: String,
    label: String,
    caption: &'static str,
    enabled: bool,
    on_press: impl Fn(&mut SettingsWindowState) + 'static,
) -> El {
    let mut button = el()
        .key(key)
        .min_h(tokens::CONTROL_HEIGHT)
        .px(tokens::BUTTON_PILL_PADDING)
        .radius(tokens::BUTTON_PILL_RADIUS)
        .fill(if enabled {
            tokens::SURFACE_BASE
        } else {
            tokens::TRANSPARENT
        })
        .border(
            tokens::CARD_BORDER_WIDTH,
            if enabled {
                tokens::CARD_BORDER
            } else {
                tokens::HAIRLINE
            },
        )
        .role("button")
        .label(label)
        .focusable(enabled);
    if enabled {
        button = button.hover(tokens::RAIL_HOVER).on_press(on_press);
    } else {
        button = button.disabled(true);
    }
    button.child(text(caption).font(tokens::PILL_TEXT).color(if enabled {
        tokens::TEXT_PRIMARY
    } else {
        tokens::TEXT_FAINT
    }))
}

fn exclusions_section(state: &SettingsWindowState) -> El {
    let fast = state.search_settings.fast_file_index;
    let mut rows = vec![excluded_names_row(), excluded_folders_row(state)];
    for (index, path) in state.search_settings.extra_exclusions.iter().enumerate() {
        rows.push(exclusion_row(index, path, fast));
    }
    if let Some(error) = &state.pick_error {
        rows.push(note_row("search-index-pick-error", error));
    }
    section("Exclusions", rows)
}

fn excluded_names_row() -> El {
    row()
        .key("settings-row-excluded-names")
        .w_full()
        .min_h(tokens::SETTINGS_ROW_HEIGHT)
        .role("group")
        .label("Excluded names")
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(tokens::SETTINGS_ROW_TEXT_GAP)
                .child(
                    text("Excluded names")
                        .font(tokens::SETTINGS_ROW_TITLE_TEXT)
                        .color(tokens::TEXT_PRIMARY),
                )
                .child(
                    text("Folder names skipped everywhere during indexing")
                        .font(tokens::SETTINGS_ROW_DESCRIPTION_TEXT)
                        .color(tokens::TEXT_SECONDARY)
                        .wrap(),
                )
                .child(
                    text(excluded_names_summary())
                        .key("settings-value-excluded-names")
                        .font(tokens::SETTINGS_ROW_DESCRIPTION_TEXT)
                        .color(tokens::TEXT_PRIMARY)
                        .wrap(),
                ),
        )
}

fn excluded_folders_row(state: &SettingsWindowState) -> El {
    let fast = state.search_settings.fast_file_index;
    let live = state.search_applier.is_some();
    let pending = state.pick_pending.is_some();
    let enabled = fast && live && !pending;
    let description = if !fast {
        "Turn on the fast file search index to edit exclusions"
    } else if !live {
        "Not available in this build"
    } else if pending {
        "Waiting for the folder picker\u{2026}"
    } else if state.search_settings.extra_exclusions.is_empty() {
        "No extra folders excluded"
    } else {
        "Additional folders left out of the index"
    };
    row_with_key(
        "excluded-folders",
        "Excluded folders",
        description,
        pill_action(
            String::from("settings-add-folder"),
            String::from("Add folder"),
            "Add folder",
            enabled,
            |s: &mut SettingsWindowState| {
                s.begin_pick_folder();
            },
        ),
    )
}

fn exclusion_row(index: usize, path: &str, enabled: bool) -> El {
    row()
        .key(format!("settings-row-exclusion-{index}"))
        .w_full()
        .min_h(tokens::SETTINGS_ROW_HEIGHT)
        .gap(tokens::SETTINGS_ROW_CONTROL_GAP)
        .items_center()
        .justify_between()
        .role("group")
        .label(format!("Excluded folder {path}"))
        .child(
            text(path)
                .key(format!("settings-value-exclusion-{index}"))
                .font(tokens::SETTINGS_ROW_DESCRIPTION_TEXT)
                .color(tokens::TEXT_PRIMARY)
                .grow(1.0)
                .min_w(0.0)
                .wrap(),
        )
        .child(pill_action(
            format!("search-exclusion-remove-{index}"),
            format!("Remove {path}"),
            "Remove",
            enabled,
            move |s: &mut SettingsWindowState| {
                s.remove_exclusion(index);
            },
        ))
}

/// A muted single-line note row for errors that do not belong to a control.
fn note_row(key: &'static str, message: &str) -> El {
    row()
        .key(format!("settings-row-{key}"))
        .w_full()
        .min_h(tokens::SETTINGS_ROW_HEIGHT)
        .items_center()
        .role("status")
        .label(message)
        .child(
            text(message)
                .key(format!("settings-value-{key}"))
                .font(tokens::SETTINGS_ROW_DESCRIPTION_TEXT)
                .color(tokens::ACCENT_RED)
                .wrap(),
        )
}
