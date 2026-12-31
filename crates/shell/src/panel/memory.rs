//! The gated Memory & storage System tab.
//!
//! Shown only while `extras.memory_panel` is on; with the gate off the System
//! tab keeps its original tiles and this module runs nothing. The state owns
//! the last status, top apps, storage report, result notice and the worker
//! command sender and bounded event receiver. The view is pure: it reads the
//! state and sends commands on press. Commands run on the platform worker;
//! events drain non-blocking from `notch::poll`, which wakes only when the
//! worker calls the overlay waker and adds no periodic timer of its own.

use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};

use openotch_platform::memory::{DeepCleanReport, MemoryStatus, ProcessMemory, TrimReport};
use openotch_platform::memory_service::{MemoryCommand, MemoryEvent, MemoryOperation};
use openotch_platform::storage::{CleanReport, StorageReport};
use openotch_ui::rune::tok::motion;
use openotch_ui::rune::{Color, El, col, el, icon, row, text};
use openotch_ui::{icons, tokens};

use crate::notch::NotchState;

/// Most app rows the compact list shows.
pub const MAX_APP_ROWS: usize = 5;

/// Bytes in one mebibyte for the panel's decimal labels.
const BYTES_PER_MIB: f64 = 1024.0 * 1024.0;
/// Bytes in one gibibyte for the panel's decimal labels.
const BYTES_PER_GIB: f64 = 1024.0 * 1024.0 * 1024.0;
/// Notice shown when a request has no worker to answer it.
const SERVICE_NOT_RUNNING: &str = "Memory service is not running";

/// Which worker request is still pending, if any.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MemoryBusy {
    /// No request is pending.
    #[default]
    Idle,
    /// A status and process refresh is in flight.
    Refreshing,
    /// A user-process trim is in flight.
    Trimming,
    /// A privileged deep clean is in flight.
    DeepCleaning,
    /// A storage scan is in flight.
    ScanningStorage,
    /// A storage clean is in flight.
    CleaningStorage,
}

impl MemoryBusy {
    /// Whether any request is pending.
    #[must_use]
    pub const fn is_busy(self) -> bool {
        !matches!(self, Self::Idle)
    }

    /// The pending state one command puts the panel in.
    const fn for_command(command: MemoryCommand) -> Self {
        match command {
            MemoryCommand::Refresh => Self::Refreshing,
            MemoryCommand::Trim => Self::Trimming,
            MemoryCommand::DeepClean => Self::DeepCleaning,
            MemoryCommand::ScanStorage => Self::ScanningStorage,
            MemoryCommand::CleanStorage => Self::CleaningStorage,
        }
    }
}

/// The Memory & storage panel state carried on [`NotchState`].
///
/// The command sender and event receiver are `None` until the app attaches a
/// worker, and headless scenes leave them `None` and render fixture data. The
/// receiver is shared through an `Arc` so cloning [`NotchState`] keeps one
/// queue; only the UI thread drains it.
#[derive(Clone, Debug, Default)]
pub struct MemoryPanelState {
    /// Last physical memory status, if any reading arrived.
    pub status: Option<MemoryStatus>,
    /// Top apps by working set, largest first, at most [`MAX_APP_ROWS`].
    pub apps: Vec<ProcessMemory>,
    /// Last storage scan report, if any scan ran.
    pub storage: Option<StorageReport>,
    /// Last result or error line, shown keyed `memory-notice`.
    pub notice: Option<String>,
    /// Whether [`Self::notice`] reports a failure (drawn in the danger colour).
    pub notice_error: bool,
    /// The request currently in flight, or [`MemoryBusy::Idle`].
    pub busy: MemoryBusy,
    /// Whether the open System tab already asked for its one refresh.
    pub refresh_requested: bool,
    /// Forwards commands to the memory worker; `None` when no worker runs.
    pub command_tx: Option<Sender<MemoryCommand>>,
    /// Bounded worker events, drained non-blocking in `notch::poll`.
    pub event_rx: Arc<Mutex<Option<Receiver<MemoryEvent>>>>,
    /// Why the worker could not start, so one failure is not retried forever.
    pub service_error: Option<String>,
}

impl MemoryPanelState {
    /// Attach a started worker's command sender and event receiver.
    pub fn attach(&mut self, command_tx: Sender<MemoryCommand>, event_rx: Receiver<MemoryEvent>) {
        self.command_tx = Some(command_tx);
        *self
            .event_rx
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(event_rx);
        self.service_error = None;
        self.busy = MemoryBusy::Idle;
        self.refresh_requested = false;
    }

    /// Keep the worker attached exactly while `enabled` is true.
    ///
    /// With the gate off this spawns nothing and drops any attached channels so
    /// the worker exits; with the gate on and no worker attached it calls
    /// `start` once and remembers a failure instead of retrying every frame.
    /// Returns whether the attachment changed.
    pub fn ensure_service(
        &mut self,
        enabled: bool,
        start: impl FnOnce() -> Result<(Sender<MemoryCommand>, Receiver<MemoryEvent>), String>,
    ) -> bool {
        if !enabled {
            let had = self.command_tx.is_some();
            if had {
                self.command_tx = None;
                *self
                    .event_rx
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
            }
            self.service_error = None;
            self.busy = MemoryBusy::Idle;
            self.refresh_requested = false;
            return had;
        }
        if self.command_tx.is_some() || self.service_error.is_some() {
            return false;
        }
        match start() {
            Ok((tx, rx)) => {
                self.attach(tx, rx);
                true
            }
            Err(error) => {
                let message = format!("Memory service unavailable: {error}");
                self.service_error = Some(error);
                self.set_notice(message, true)
            }
        }
    }

    /// Queue one command on the attached worker; sets the pending label.
    ///
    /// Returns whether the visible state changed. Without a live worker the
    /// panel says so honestly instead of pretending the request ran.
    pub fn send(&mut self, command: MemoryCommand) -> bool {
        let failed = match &self.command_tx {
            Some(tx) => tx.send(command).is_err(),
            None => {
                self.busy = MemoryBusy::Idle;
                return self.set_notice(String::from(SERVICE_NOT_RUNNING), true);
            }
        };
        if failed {
            self.command_tx = None;
            self.busy = MemoryBusy::Idle;
            return self.set_notice(String::from(SERVICE_NOT_RUNNING), true);
        }
        self.busy = MemoryBusy::for_command(command);
        if command != MemoryCommand::Refresh {
            self.notice = None;
            self.notice_error = false;
        }
        true
    }

    /// Drain every queued worker event without blocking.
    ///
    /// Returns whether any event was applied. Callers run this from
    /// `notch::poll` only while the gate is on; a closed worker channel drops
    /// the dead receiver and clears the busy label.
    pub fn drain(&mut self) -> bool {
        let mut changed = false;
        let slot = Arc::clone(&self.event_rx);
        let mut guard = slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut disconnected = false;
        while let Some(rx) = guard.as_ref() {
            match rx.try_recv() {
                Ok(event) => {
                    self.apply(event);
                    changed = true;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    disconnected = true;
                    break;
                }
            }
        }
        if disconnected {
            *guard = None;
            self.command_tx = None;
            self.busy = MemoryBusy::Idle;
            changed = true;
        }
        changed
    }

    /// Apply one worker event to the visible state.
    fn apply(&mut self, event: MemoryEvent) {
        match event {
            MemoryEvent::Status(status) => {
                self.status = Some(status);
            }
            MemoryEvent::Processes(mut apps) => {
                apps.truncate(MAX_APP_ROWS);
                self.apps = apps;
                if self.busy == MemoryBusy::Refreshing {
                    self.busy = MemoryBusy::Idle;
                }
            }
            MemoryEvent::Trimmed(report) => {
                let _ = self.set_notice(trim_notice(&report), false);
                if self.busy == MemoryBusy::Trimming {
                    self.busy = MemoryBusy::Idle;
                }
            }
            MemoryEvent::DeepCleaned(report) => {
                let _ = self.set_notice(deep_clean_notice(&report), false);
                if self.busy == MemoryBusy::DeepCleaning {
                    self.busy = MemoryBusy::Idle;
                }
            }
            MemoryEvent::Storage(report) => {
                self.storage = Some(report);
                if self.busy == MemoryBusy::ScanningStorage {
                    self.busy = MemoryBusy::Idle;
                }
            }
            MemoryEvent::StorageCleaned(report) => {
                let _ = self.set_notice(clean_storage_notice(&report), false);
                if self.busy == MemoryBusy::CleaningStorage {
                    self.busy = MemoryBusy::Idle;
                }
            }
            MemoryEvent::Failed { operation, message } => {
                let _ = self.set_notice(error_notice(operation, &message), true);
                self.busy = MemoryBusy::Idle;
            }
        }
    }

    /// Replace the notice line and report whether the visible text changed.
    fn set_notice(&mut self, message: String, error: bool) -> bool {
        if self.notice.as_deref() == Some(message.as_str()) && self.notice_error == error {
            return false;
        }
        self.notice = Some(message);
        self.notice_error = error;
        true
    }

    /// A deterministic scene fixture: no OS call and no worker channel.
    ///
    /// Shows 63% of 16 GB used, five fixture apps, 312.4 MB reclaimable over
    /// 48 files and a trim result line. Headless scenes only.
    #[must_use]
    pub fn scene_fixture() -> Self {
        let gib = 1024u64 * 1024 * 1024;
        let mib = 1024u64 * 1024;
        Self {
            status: Some(MemoryStatus {
                total_bytes: 16 * gib,
                available_bytes: 6 * gib,
                used_bytes: 10 * gib,
                load_percent: 63,
            }),
            apps: vec![
                ProcessMemory {
                    pid: 4100,
                    name: String::from("chrome.exe"),
                    working_set_bytes: 742 * mib + 200 * 1024,
                },
                ProcessMemory {
                    pid: 5212,
                    name: String::from("msedge.exe"),
                    working_set_bytes: 486 * mib + 200 * 1024,
                },
                ProcessMemory {
                    pid: 6304,
                    name: String::from("Code.exe"),
                    working_set_bytes: 392 * mib,
                },
                ProcessMemory {
                    pid: 1128,
                    name: String::from("explorer.exe"),
                    working_set_bytes: 148 * mib,
                },
                ProcessMemory {
                    pid: 8736,
                    name: String::from("Spotify.exe"),
                    working_set_bytes: 96 * mib,
                },
            ],
            storage: Some(StorageReport {
                reclaimable_bytes: 312 * mib + 409_600,
                files: 48,
                targets: Vec::new(),
            }),
            notice: Some(trim_notice(&TrimReport {
                processes: 32,
                processes_failed: 0,
                deep: DeepCleanReport::default(),
                freed_estimate_bytes: 1_300_000_000,
            })),
            notice_error: false,
            busy: MemoryBusy::Idle,
            refresh_requested: false,
            command_tx: None,
            event_rx: Arc::new(Mutex::new(None)),
            service_error: None,
        }
    }
}

/// Format bytes as gibibytes with one decimal place, without the unit.
fn format_gb_value(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / BYTES_PER_GIB)
}

/// Format bytes as mebibytes with one decimal place, e.g. `312.4 MB`.
pub(super) fn format_mb(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / BYTES_PER_MIB)
}

/// Format a freed amount: gibibytes at or above 1 GiB, mebibytes below.
pub(super) fn format_freed(bytes: u64) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.1} GB", bytes as f64 / BYTES_PER_GIB)
    } else {
        format_mb(bytes)
    }
}

/// Format a process working set in whole mebibytes, e.g. `742 MB`.
pub(super) fn format_app_mb(bytes: u64) -> String {
    let mb = (bytes as f64 / BYTES_PER_MIB).round();
    format!("{mb:.0} MB")
}

/// Format the RAM usage headline, e.g. `63% RAM`.
pub(super) fn format_ram_percent(percent: u8) -> String {
    format!("{}% RAM", percent.min(100))
}

/// Format the RAM detail line, e.g. `10.0 of 16.0 GB used - 6.0 GB free`.
pub(super) fn format_ram_detail(status: &MemoryStatus) -> String {
    format!(
        "{} of {} GB used - {} GB free",
        format_gb_value(status.used_bytes),
        format_gb_value(status.total_bytes),
        format_gb_value(status.available_bytes)
    )
}

/// The used fraction of physical memory, clamped to `0.0..=1.0`.
pub(super) fn usage_fraction(status: &MemoryStatus) -> f32 {
    if status.total_bytes == 0 {
        return 0.0;
    }
    let fraction = status.used_bytes as f64 / status.total_bytes as f64;
    if fraction.is_finite() {
        fraction.clamp(0.0, 1.0) as f32
    } else {
        0.0
    }
}

/// Plural-aware file word for notices.
fn files_word(count: usize) -> &'static str {
    if count == 1 { "file" } else { "files" }
}

/// The honest result line for a user-process trim.
pub(super) fn trim_notice(report: &TrimReport) -> String {
    let skipped = if report.processes_failed > 0 {
        format!(" ({} skipped)", report.processes_failed)
    } else {
        String::new()
    };
    format!(
        "Trimmed {} apps{skipped} - freed about {}",
        report.processes,
        format_freed(report.freed_estimate_bytes)
    )
}

/// The honest result line for a deep clean, including missing elevation.
pub(super) fn deep_clean_notice(report: &DeepCleanReport) -> String {
    let total = report.steps.len();
    let ok = report.steps.iter().filter(|step| step.ok).count();
    if total == 0 {
        return String::from("Deep clean ran no steps");
    }
    if report.elevated {
        format!("Deep clean: {ok} of {total} steps ok")
    } else {
        format!("Deep clean needs administrator ({ok} of {total} steps ok)")
    }
}

/// The honest result line for a temp clean.
pub(super) fn clean_storage_notice(report: &CleanReport) -> String {
    let mut line = format!(
        "Deleted {} {} - freed {}",
        report.deleted_files,
        files_word(report.deleted_files),
        format_freed(report.freed_bytes)
    );
    if report.skipped_locked > 0 {
        line.push_str(&format!(" ({} locked)", report.skipped_locked));
    }
    if report.skipped_recent > 0 {
        line.push_str(&format!(" ({} recent kept)", report.skipped_recent));
    }
    line
}

/// The honest error line for a failed command.
pub(super) fn error_notice(operation: MemoryOperation, message: &str) -> String {
    format!("Could not {}: {message}", operation.label())
}

/// The storage summary line, or the honest pre-scan hint.
fn storage_summary(report: Option<&StorageReport>) -> String {
    match report {
        Some(report) => format!(
            "{} reclaimable ({} {})",
            format_mb(report.reclaimable_bytes),
            report.files,
            files_word(report.files)
        ),
        None => String::from("Scan to see reclaimable space"),
    }
}

/// The read-only auto-clean status derived from `state.extras`.
fn auto_clean_line(state: &NotchState) -> String {
    if state.extras.memory_auto_clean {
        format!(
            "Auto-clean: On above {}%",
            state.extras.memory_auto_threshold
        )
    } else {
        String::from("Auto-clean: Off")
    }
}

/// The frosted card every Memory & storage section sits on.
fn card(state: &NotchState) -> El {
    let palette = state.palette();
    let base = col()
        .radius(palette.card_radius)
        .fill(palette.raised)
        .padding(tokens::MEMORY_CARD_PADDING);
    if palette.no_border {
        base
    } else {
        base.border(tokens::CARD_BORDER_WIDTH, tokens::CARD_BORDER)
    }
}

/// A small uppercase section caption.
fn section_label(label: &'static str, color: Color) -> El {
    text(label).font(tokens::MEMORY_SECTION_TEXT).color(color)
}

/// A compact 28 pt action pill: bone primary or hairline secondary.
fn action_pill(
    key: &'static str,
    label: &'static str,
    primary: bool,
    enabled: bool,
    command: MemoryCommand,
) -> El {
    let (fill, border, ink, hover) = if primary {
        (
            tokens::PILL_BONE,
            tokens::PILL_BONE,
            tokens::PILL_INK,
            tokens::PILL_INK.alpha(tokens::RAIL_HOVER.a),
        )
    } else {
        (
            tokens::TRANSPARENT,
            tokens::CARD_BORDER,
            tokens::TEXT_PRIMARY,
            tokens::RAIL_HOVER,
        )
    };
    let mut pill = row()
        .key(key)
        .h(tokens::MEMORY_ACTION_HEIGHT)
        .px(tokens::MEMORY_ACTION_PADDING)
        .radius(tokens::MEMORY_ACTION_RADIUS)
        .fill(fill)
        .border(tokens::CARD_BORDER_WIDTH, border)
        .center()
        .role("button")
        .label_static(label)
        .focusable(enabled)
        .disabled(!enabled);
    if enabled {
        pill = pill
            .hover(hover)
            .hover_motion(motion::SNAPPY, motion::SNAPPY)
            .press_motion(motion::SNAPPY, motion::SNAPPY)
            .press_scale(tokens::PRESS_SCALE)
            .on_press(move |state: &mut NotchState| {
                let _ = state.memory_panel.send(command);
            });
    } else {
        pill = pill.opacity(tokens::MEMORY_DISABLED_OPACITY);
    }
    pill.child(text(label).font(tokens::MEMORY_ACTION_TEXT).color(ink))
}

/// The 4 pt RAM usage track with a grow-only accent fill.
fn usage_bar(fraction: f32, accent: Color, track: Color) -> El {
    let f = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut bar = row()
        .w_full()
        .h(tokens::MEMORY_BAR_HEIGHT)
        .radius(tokens::MEMORY_BAR_RADIUS)
        .fill(track);
    if f > 0.0 {
        bar = bar.child(
            el().h_full()
                .grow(f)
                .min_w(0.0)
                .radius(tokens::MEMORY_BAR_RADIUS)
                .fill(accent)
                .frame_motion(motion::SNAPPY),
        );
    }
    if f < 1.0 {
        bar = bar.child(el().h_full().grow(1.0 - f).min_w(0.0));
    }
    bar
}

/// The RAM usage card: headline, detail, Clean RAM/Deep clean pills and bar.
fn usage_card(state: &NotchState) -> El {
    let palette = state.palette();
    let panel = &state.memory_panel;
    let busy = panel.busy.is_busy();
    let headline = panel.status.map_or_else(
        || String::from("--% RAM"),
        |s| format_ram_percent(s.load_percent),
    );
    let detail = panel.status.as_ref().map_or_else(
        || String::from("Waiting for a memory reading"),
        format_ram_detail,
    );
    let fraction = panel.status.as_ref().map_or(0.0, usage_fraction);
    let clean_label = if panel.busy == MemoryBusy::Trimming {
        "Cleaning..."
    } else {
        "Clean RAM"
    };
    let deep_label = if panel.busy == MemoryBusy::DeepCleaning {
        "Deep cleaning..."
    } else {
        "Deep clean"
    };
    card(state)
        .w_full()
        .gap(tokens::MEMORY_BAR_GAP)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(tokens::MEMORY_CARD_GAP)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(tokens::MEMORY_ROW_GAP)
                        .child(
                            row()
                                .gap(tokens::CHIP_LABEL_GAP)
                                .items_center()
                                .child(
                                    icon(&icons::MEMORY, tokens::ICON_CHIP_GLYPH)
                                        .color(palette.accent),
                                )
                                .child(
                                    text(headline)
                                        .key("memory-usage")
                                        .font(tokens::MEMORY_USAGE_TEXT)
                                        .color(palette.outline),
                                ),
                        )
                        .child(
                            text(detail)
                                .key("memory-usage-detail")
                                .font(tokens::CAPTION_TEXT)
                                .color(palette.outline_secondary)
                                .w_full()
                                .truncate(),
                        ),
                )
                .child(
                    row()
                        .gap(tokens::MEMORY_ACTION_GAP)
                        .items_center()
                        .child(action_pill(
                            "memory-clean",
                            clean_label,
                            true,
                            !busy,
                            MemoryCommand::Trim,
                        ))
                        .child(action_pill(
                            "memory-deep-clean",
                            deep_label,
                            false,
                            !busy,
                            MemoryCommand::DeepClean,
                        )),
                ),
        )
        .child(usage_bar(fraction, palette.accent, palette.track))
}

/// The compact top-apps list: up to five "name  NNN MB" rows.
fn apps_card(state: &NotchState) -> El {
    let palette = state.palette();
    let panel = &state.memory_panel;
    let mut list = col()
        .key("memory-apps")
        .w_full()
        .gap(tokens::MEMORY_ROW_GAP);
    if panel.apps.is_empty() {
        list = list.child(
            text("No app readings yet")
                .key("memory-apps-empty")
                .font(tokens::MEMORY_NOTICE_TEXT)
                .color(palette.outline_faint),
        );
    } else {
        for (index, app) in panel.apps.iter().take(MAX_APP_ROWS).enumerate() {
            list = list.child(
                row()
                    .key(format!("memory-app-{index}"))
                    .w_full()
                    .h(tokens::MEMORY_ROW_HEIGHT)
                    .items_center()
                    .justify_between()
                    .gap(tokens::CHIP_LABEL_GAP)
                    .child(
                        text(app.name.as_str())
                            .font(tokens::MEMORY_ROW_TEXT)
                            .color(palette.outline)
                            .grow(1.0)
                            .min_w(0.0)
                            .truncate(),
                    )
                    .child(
                        text(format_app_mb(app.working_set_bytes))
                            .font(tokens::MEMORY_ROW_VALUE_TEXT)
                            .color(palette.outline_secondary),
                    ),
            );
        }
    }
    card(state)
        .grow(1.0)
        .min_w(0.0)
        .gap(tokens::MEMORY_BAR_GAP)
        .child(section_label("TOP APPS", palette.outline_secondary))
        .child(list)
}

/// The storage card: reclaimable summary, Scan and Clean temp pills.
fn storage_card(state: &NotchState) -> El {
    let palette = state.palette();
    let panel = &state.memory_panel;
    let busy = panel.busy.is_busy();
    let scan_label = if panel.busy == MemoryBusy::ScanningStorage {
        "Scanning..."
    } else {
        "Scan"
    };
    let clean_label = if panel.busy == MemoryBusy::CleaningStorage {
        "Cleaning..."
    } else {
        "Clean temp"
    };
    card(state)
        .key("memory-storage")
        .w(tokens::MEMORY_STORAGE_WIDTH)
        .gap(tokens::MEMORY_ROW_GAP)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(tokens::CHIP_LABEL_GAP)
                .child(
                    icon(&icons::FOLDER, tokens::ICON_CHIP_GLYPH).color(palette.outline_secondary),
                )
                .child(
                    text(storage_summary(panel.storage.as_ref()))
                        .key("memory-storage-summary")
                        .font(tokens::MEMORY_NOTICE_TEXT)
                        .color(palette.outline_secondary)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                ),
        )
        .child(
            row()
                .gap(tokens::MEMORY_ACTION_GAP)
                .items_center()
                .child(action_pill(
                    "storage-scan",
                    scan_label,
                    false,
                    !busy,
                    MemoryCommand::ScanStorage,
                ))
                .child(action_pill(
                    "storage-clean",
                    clean_label,
                    false,
                    !busy,
                    MemoryCommand::CleanStorage,
                )),
        )
}

/// The System tab's Memory & storage content column.
///
/// The caller wraps this in `scroll_region` when the panel is shorter than the
/// cards, so the list stays reachable without growing the 500 x 250 notch.
pub(super) fn panel(state: &NotchState) -> El {
    let palette = state.palette();
    let mut content = col()
        .key("memory-panel")
        .w_full()
        .gap(tokens::MEMORY_CARD_GAP)
        .child(usage_card(state));
    if state.extras.storage_cleaner {
        content = content.child(
            row()
                .w_full()
                .items_start()
                .gap(tokens::MEMORY_CARD_GAP)
                .child(apps_card(state))
                .child(storage_card(state)),
        );
    } else {
        content = content
            .child(
                text("Enable Storage cleaner in Settings > Extras")
                    .key("memory-storage")
                    .font(tokens::MEMORY_NOTICE_TEXT)
                    .color(palette.outline_secondary)
                    .w_full(),
            )
            .child(apps_card(state));
    }
    content
}

/// The System footer: the last result notice on the left, auto-clean on the right.
///
/// The notice lives in the footer so it stays visible while the cards scroll.
pub(super) fn footer(state: &NotchState) -> El {
    let panel = &state.memory_panel;
    let working = panel.busy.is_busy();
    let palette = state.palette();
    let dot_color = if panel.notice_error {
        tokens::ACCENT_RED
    } else if working {
        tokens::ACCENT_AMBER
    } else {
        tokens::ACCENT_GREEN
    };
    let mut status = row()
        .grow(1.0)
        .min_w(0.0)
        .gap(tokens::CHIP_LABEL_GAP)
        .items_center()
        .child(
            el().size(tokens::TAB_DOT_SIZE, tokens::TAB_DOT_SIZE)
                .radius(tokens::TAB_DOT_SIZE / 2.0)
                .fill(dot_color),
        );
    if let Some(notice) = &panel.notice {
        status = status.child(
            text(notice.as_str())
                .key("memory-notice")
                .font(tokens::MEMORY_NOTICE_TEXT)
                .color(if panel.notice_error {
                    tokens::ACCENT_RED
                } else {
                    tokens::TEXT_SECONDARY
                })
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        );
    } else {
        status = status.child(
            text(if working { "Working" } else { "Live" })
                .font(tokens::STATUS_TEXT)
                .color(tokens::TEXT_SECONDARY),
        );
    }
    super::footer_tray(palette.raised)
        .justify_between()
        .gap(tokens::MEMORY_ACTION_GAP)
        .child(status)
        .child(
            text(auto_clean_line(state))
                .key("memory-auto-clean")
                .font(tokens::CAPTION_TEXT)
                .color(tokens::TEXT_FAINT),
        )
}

/// The Haze shell around the Memory & storage body: content band and bottom rail.
pub(super) fn haze_view(state: &NotchState) -> El {
    let body = col()
        .w_full()
        .h_full()
        .padding(tokens::HAZE_PANEL_PADDING)
        .pt(tokens::HAZE_PANEL_PADDING_TOP)
        .pb(tokens::HAZE_PANEL_PADDING)
        .gap(tokens::HAZE_SECTION_GAP)
        .child(
            super::scroll_region(state, "memory-panel", panel(state))
                .w_full()
                .grow(1.0)
                .min_h(0.0),
        )
        .child(footer(state))
        .child(super::haze_rail(state));
    super::haze::with_sheet(state, body)
}

/// The Nothing shell around the Memory & storage body: top rail and content.
pub(super) fn nothing_view(state: &NotchState) -> El {
    col()
        .key("nothing-panel")
        .w_full()
        .h_full()
        .padding(tokens::NOTHING_PANEL_PADDING)
        .pt(tokens::NOTHING_PANEL_PADDING_TOP)
        .pb(tokens::NOTHING_PANEL_PADDING)
        .gap(tokens::NOTHING_PANEL_GAP)
        .transition_motion(tokens::NOTHING_FADE, tokens::NOTHING_FADE)
        .child(super::nothing_rail(state))
        .child(
            super::scroll_region(state, "memory-panel", panel(state))
                .w_full()
                .grow(1.0)
                .min_h(0.0),
        )
        .child(footer(state))
}
